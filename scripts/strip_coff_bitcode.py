#!/usr/bin/env python3
"""Remove LLVM LTO sections from COFF objects inside an MSVC archive, in place.

The Windows Rust staticlib is a mixed MSVC archive: regular COFF objects plus
import-library members. Re-archiving it with `llvm-ar` collapses repeated import
member names and drops the linker members, and both LLVM and GNU objcopy reject the
mixed archive. This script instead rewrites each COFF object's section headers in
place: the archive size, every member offset and the archive symbol table stay
valid, while no `.llvmbc` section remains for Go's cgo validator to reject.

The bitcode payload is left in place but renamed to `.tslpbc` and marked
`IMAGE_SCN_LNK_REMOVE`, so the linker discards it. Keeping the member bytes the
same length is what makes in-place editing safe.

Usage::

    scripts/strip_coff_bitcode.py <archive> [archive...]
    scripts/strip_coff_bitcode.py --check <archive> [...]
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from collections.abc import Iterator

ARCHIVE_MAGIC = b"!<arch>\n"
HEADER_SIZE = 60
COFF_HEADER_SIZE = 20
SECTION_HEADER_SIZE = 40
IMAGE_SCN_LNK_REMOVE = 0x0000_0800
REPLACEMENT_NAME = b".tslpbc\0"
LTO_PREFIXES = (
    ".llvmbc",
    ".llvmcmd",
    ".llvm.lto",
    ".llvm.cmdline",
    ".gnu.lto_",
    ".gnu.debuglto_",
)
# Machine values a COFF object may carry. Anything else is a linker member, a
# long-name table or an import-library header that must not be read as object code.
COFF_MACHINES = {
    0x014C,  # i386
    0x0162,  # R3000
    0x0166,  # R4000
    0x0168,  # R10000
    0x0169,  # WCEMIPSV2
    0x0184,  # Alpha
    0x01A2,  # SH3
    0x01A3,  # SH3DSP
    0x01A6,  # SH4
    0x01A8,  # SH5
    0x01C0,  # ARM
    0x01C2,  # Thumb
    0x01C4,  # ARMNT
    0x01D3,  # AM33
    0x01F0,  # PowerPC
    0x01F1,  # PowerPCFP
    0x0200,  # IA64
    0x0266,  # MIPS16
    0x0284,  # Alpha64
    0x0366,  # MIPSFPU
    0x0466,  # MIPSFPU16
    0x0EBC,  # EBC
    0x5032,  # RISC-V 32
    0x5064,  # RISC-V 64
    0x5128,  # RISC-V 128
    0x6232,  # LoongArch 32
    0x6264,  # LoongArch 64
    0x8664,  # AMD64
    0xAA64,  # ARM64
}


class ArchiveError(ValueError):
    """The archive or one of its COFF members is malformed."""


def _u16(data: bytes | bytearray, offset: int) -> int:
    return int.from_bytes(data[offset : offset + 2], "little")


def _u32(data: bytes | bytearray, offset: int) -> int:
    return int.from_bytes(data[offset : offset + 4], "little")


def _members(data: bytes | bytearray) -> Iterator[tuple[int, int]]:
    """Yield ``(data_offset, data_size)`` for every archive member."""
    if not data.startswith(ARCHIVE_MAGIC):
        raise ArchiveError("not an ar archive")
    position = len(ARCHIVE_MAGIC)
    while position + HEADER_SIZE <= len(data):
        header = data[position : position + HEADER_SIZE]
        if header[58:60] != b"`\n":
            raise ArchiveError(f"bad member header at offset {position}")
        size_text = header[48:58].strip()
        try:
            size = int(size_text or b"0")
        except ValueError as error:
            raise ArchiveError(f"bad member size {size_text!r} at offset {position}") from error
        start = position + HEADER_SIZE
        end = start + size
        if end > len(data):
            raise ArchiveError(f"member at offset {position} runs past the archive end")
        yield start, size
        position = end + (size % 2)
    if position != len(data):
        raise ArchiveError(f"trailing bytes at offset {position}")


def _section_name(data: bytes | bytearray, base: int, header: int) -> str:
    raw = bytes(data[header : header + 8])
    if raw.startswith(b"/") and raw[1:].strip().isdigit():
        symbol_table = _u32(data, base + 8)
        symbol_count = _u32(data, base + 12)
        string_table = base + symbol_table + symbol_count * 18
        if string_table + 4 > len(data):
            return ""
        index = int(raw[1:].strip())
        start = string_table + index
        end = data.find(b"\0", start)
        if end < 0:
            return ""
        return bytes(data[start:end]).decode("utf-8", "replace")
    return raw.rstrip(b"\0").decode("utf-8", "replace")


def _section_headers(data: bytes | bytearray, base: int, size: int) -> list[int]:
    machine = _u16(data, base)
    if machine not in COFF_MACHINES:
        return []
    sections = _u16(data, base + 2)
    optional = _u16(data, base + 16)
    start = base + COFF_HEADER_SIZE + optional
    if sections == 0 or start + sections * SECTION_HEADER_SIZE > base + size:
        return []
    return [start + index * SECTION_HEADER_SIZE for index in range(sections)]


def lto_sections(data: bytes | bytearray, base: int, size: int) -> list[str]:
    """Return the LLVM bitcode section names carried by one COFF object."""
    found = []
    for header in _section_headers(data, base, size):
        name = _section_name(data, base, header)
        if name.startswith(LTO_PREFIXES):
            found.append(name)
    return found


def scan_archive(data: bytes | bytearray) -> dict[int, list[str]]:
    """Map each archive member's data offset to the LTO sections it carries."""
    found: dict[int, list[str]] = {}
    for start, size in _members(data):
        names = lto_sections(data, start, size)
        if names:
            found[start] = names
    return found


def strip_archive(data: bytes) -> tuple[bytes, int, dict[int, list[str]]]:
    """Rename and discard LTO sections; return the bytes, patch count and leftovers."""
    archive = bytearray(data)
    patched = 0
    for start, size in _members(archive):
        for header in _section_headers(archive, start, size):
            name = _section_name(archive, start, header)
            if not name.startswith(LTO_PREFIXES):
                continue
            archive[header : header + 8] = REPLACEMENT_NAME
            characteristics = _u32(archive, header + 36) | IMAGE_SCN_LNK_REMOVE
            struct.pack_into("<I", archive, header + 36, characteristics)
            patched += 1
    return bytes(archive), patched, scan_archive(archive)


def _format_leftovers(leftovers: dict[int, list[str]]) -> str:
    return ", ".join(f"offset {offset}: {'/'.join(names)}" for offset, names in sorted(leftovers.items()))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="verify only; do not rewrite")
    parser.add_argument("archives", nargs="+", type=Path)
    args = parser.parse_args(argv)

    failed = False
    for path in args.archives:
        try:
            data = path.read_bytes()
            if args.check:
                leftovers = scan_archive(data)
                if leftovers:
                    print(f"{path}: still carries LLVM bitcode ({_format_leftovers(leftovers)})", file=sys.stderr)
                    failed = True
                else:
                    print(f"{path}: carries no LLVM bitcode sections")
                continue
            stripped, patched, leftovers = strip_archive(data)
            if leftovers:
                print(f"{path}: LLVM bitcode survived the rewrite ({_format_leftovers(leftovers)})", file=sys.stderr)
                failed = True
                continue
            if patched:
                path.write_bytes(stripped)
                print(f"stripped {patched} LLVM bitcode section(s) from {path}")
            else:
                print(f"{path}: carried no LLVM bitcode sections")
        except (OSError, ArchiveError) as error:
            print(f"{path}: {error}", file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
