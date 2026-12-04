"""Unit tests for the in-place COFF archive bitcode stripper.

The tests build synthetic MSVC archives with duplicate member names and an
import-library-style member, so a rewrite that re-archives (and collapses names)
or drops import members fails here without a Windows toolchain.
"""

from __future__ import annotations

import struct
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import strip_coff_bitcode as coff


def _coff(sections: list[bytes]) -> bytes:
    header = struct.pack("<HHIIIHH", 0x8664, len(sections), 0, 0, 0, 0, 0)
    headers = b"".join(name[:8].ljust(8, b"\0") + b"\0" * 32 + struct.pack("<I", 0x4000_0040) for name in sections)
    return header + headers


def _archive(members: list[tuple[bytes, bytes]]) -> bytes:
    archive = bytearray(b"!<arch>\n")
    for name, data in members:
        header = (
            name.ljust(16)
            + b"0".ljust(12)
            + b"0".ljust(6)
            + b"0".ljust(6)
            + b"644".ljust(8)
            + str(len(data)).encode().ljust(10)
            + b"`\n"
        )
        assert len(header) == coff.HEADER_SIZE
        archive += header + data
        if len(data) % 2:
            archive += b"\n"
    return bytes(archive)


def _member_headers(data: bytes) -> list[tuple[bytes, int]]:
    headers = []
    position = len(coff.ARCHIVE_MAGIC)
    while position + coff.HEADER_SIZE <= len(data):
        header = data[position : position + coff.HEADER_SIZE]
        size = int(header[48:58].strip())
        headers.append((header[:16].rstrip(b" "), size))
        position += coff.HEADER_SIZE + size + (size % 2)
    return headers


def _sample_archive() -> bytes:
    return _archive(
        [
            (b"object.obj/", _coff([b".llvmbc", b".text"])),
            (b"object.obj/", _coff([b".llvmbc", b".drectve"])),
            (b"kernel32.dll/", _coff([b".drectve"])),
        ]
    )


def test_scan_finds_every_llvmbc_member() -> None:
    found = coff.scan_archive(_sample_archive())
    assert len(found) == 2
    assert all(names == [".llvmbc"] for names in found.values())


def test_strip_renames_sections_without_moving_bytes_or_members() -> None:
    original = _sample_archive()
    stripped, patched, leftovers = coff.strip_archive(original)

    assert patched == 2
    assert leftovers == {}
    assert len(stripped) == len(original)
    assert _member_headers(stripped) == _member_headers(original)
    assert coff.scan_archive(stripped) == {}

    # The first object's first section is now discarded and renamed.
    header_offset = len(coff.ARCHIVE_MAGIC) + coff.HEADER_SIZE
    section_offset = header_offset + coff.COFF_HEADER_SIZE
    assert stripped[section_offset : section_offset + 8] == coff.REPLACEMENT_NAME
    assert int.from_bytes(stripped[section_offset + 36 : section_offset + 40], "little") & coff.IMAGE_SCN_LNK_REMOVE


def test_strip_is_idempotent() -> None:
    original = _sample_archive()
    once, _, _ = coff.strip_archive(original)
    twice, patched, leftovers = coff.strip_archive(once)
    assert patched == 0
    assert leftovers == {}
    assert twice == once


def test_check_mode_fails_before_and_passes_after_stripping(tmp_path: Path) -> None:
    archive = tmp_path / "ts_pack_core_ffi.lib"
    archive.write_bytes(_sample_archive())

    assert coff.main(["--check", str(archive)]) == 1
    assert coff.main([str(archive)]) == 0
    assert coff.main(["--check", str(archive)]) == 0


def test_ignores_a_member_without_lto_sections(tmp_path: Path) -> None:
    archive = tmp_path / "plain.lib"
    archive.write_bytes(_archive([(b"plain.obj/", _coff([b".text", b".data"]))]))
    assert coff.main(["--check", str(archive)]) == 0
    before = archive.read_bytes()
    assert coff.main([str(archive)]) == 0
    assert archive.read_bytes() == before


def test_rejects_a_truncated_archive(tmp_path: Path) -> None:
    archive = tmp_path / "broken.lib"
    archive.write_bytes(b"!<arch>\n" + b"x" * 10)
    with pytest.raises(coff.ArchiveError):
        coff.scan_archive(archive.read_bytes())


def test_release_strips_and_verifies_the_windows_library() -> None:
    workflow = (Path(__file__).resolve().parents[2] / ".github/workflows/publish.yaml").read_text()
    assert "-name 'ts_pack_core_ffi.lib'" in workflow
    assert "which is not stripped" not in workflow
    assert "which is not verified" not in workflow
