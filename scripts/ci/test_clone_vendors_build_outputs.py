"""Vendoring drops compiled objects that some upstream grammars commit in src/."""

from __future__ import annotations

import asyncio
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import clone_vendors as vendor
import pytest

BUILD_OUTPUTS = ["parser.o", "scanner.obj", "libx.a", "x.lib", "x.so", "x.dylib", "x.dll"]


def test_move_src_folder_drops_upstream_build_outputs(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(vendor, "vendor_directory", tmp_path / "vendor")
    monkeypatch.setattr(vendor, "parsers_directory", tmp_path / "parsers")
    repo = tmp_path / "vendor" / "bitbake"
    (repo / "src" / "tree_sitter").mkdir(parents=True)
    (repo / "common").mkdir()
    (repo / "LICENSE").write_text("MIT\n")
    (repo / "src" / "parser.c").write_text("int x;\n")
    (repo / "src" / "tree_sitter" / "parser.h").write_text("\n")
    for name in BUILD_OUTPUTS:
        (repo / "src" / name).write_bytes(b"\0")
    (repo / "common" / "helper.o").write_bytes(b"\0")

    asyncio.run(vendor.move_src_folder("bitbake", None, language_definition={"repo": "https://github.com/x/y"}))

    target = tmp_path / "parsers" / "bitbake"
    remaining = sorted(path.relative_to(target).as_posix() for path in target.rglob("*") if path.is_file())
    assert remaining == ["LICENSE", "src/parser.c", "src/tree_sitter/parser.h"]


def test_manifest_without_metadata_is_set_aside_during_generate(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(vendor, "vendor_directory", tmp_path)
    grammar = tmp_path / "quint"
    grammar.mkdir()
    manifest = grammar / "tree-sitter.json"
    manifest.write_text('{"grammars": [{"scope": "source.quint"}]}\n')
    observed: dict[str, bool] = {}

    async def fake_install(*_args: object, **_kwargs: object) -> None:
        return None

    async def fake_generate(_cmd: list[str], cwd: str) -> None:
        observed["manifest_present"] = (Path(cwd) / "tree-sitter.json").exists()
        observed["stash_present"] = (Path(cwd) / "tree-sitter.json.tslp-stash").exists()

    monkeypatch.setattr(vendor, "_npm_install_for_generate", fake_install)
    monkeypatch.setattr(vendor, "_run_generate_with_timeout", fake_generate)

    asyncio.run(vendor.handle_generate("quint", None, 14, asyncio.Semaphore(1), Path("/bin/true")))

    assert observed == {"manifest_present": False, "stash_present": True}
    assert manifest.read_text() == '{"grammars": [{"scope": "source.quint"}]}\n'
    assert not (grammar / "tree-sitter.json.tslp-stash").exists()


def test_manifest_is_restored_when_generate_fails(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(vendor, "vendor_directory", tmp_path)
    grammar = tmp_path / "quint"
    grammar.mkdir()
    manifest = grammar / "tree-sitter.json"
    body = '{"grammars": [{"scope": "source.quint"}]}\n'
    manifest.write_text(body)

    async def fake_install(*_args: object, **_kwargs: object) -> None:
        return None

    async def failing_generate(_cmd: list[str], _cwd: str) -> None:
        raise RuntimeError("generation failed")

    monkeypatch.setattr(vendor, "_npm_install_for_generate", fake_install)
    monkeypatch.setattr(vendor, "_run_generate_with_timeout", failing_generate)

    with pytest.raises(RuntimeError, match="generation failed"):
        asyncio.run(vendor.handle_generate("quint", None, 14, asyncio.Semaphore(1), Path("/bin/true")))

    assert manifest.read_text() == body


def test_manifest_metadata_detection(tmp_path: Path) -> None:
    assert vendor._tree_sitter_manifest_lacks_metadata(tmp_path) is False
    manifest = tmp_path / "tree-sitter.json"
    manifest.write_text('{"metadata": {}}\n')
    assert vendor._tree_sitter_manifest_lacks_metadata(tmp_path) is False
    manifest.write_text('{"grammars": []}\n')
    assert vendor._tree_sitter_manifest_lacks_metadata(tmp_path) is True
    manifest.write_text("not json")
    assert vendor._tree_sitter_manifest_lacks_metadata(tmp_path) is True


def test_move_src_folder_vendors_the_root_sources_a_dialect_includes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(vendor, "vendor_directory", tmp_path / "vendor")
    monkeypatch.setattr(vendor, "parsers_directory", tmp_path / "parsers")
    repo = tmp_path / "vendor" / "rstml"
    (repo / "rstml" / "src").mkdir(parents=True)
    (repo / "src" / "rust").mkdir(parents=True)
    (repo / "LICENSE").write_text("MIT\n")
    (repo / "rstml" / "src" / "scanner.c").write_text('#include "../../src/rust/scanner.c"\n')
    (repo / "src" / "rust" / "scanner.c").write_text("int x;\n")

    asyncio.run(vendor.move_src_folder("rstml", "rstml", language_definition={"repo": "https://github.com/x/y"}))

    target = tmp_path / "parsers" / "rstml"
    assert (target / "src" / "scanner.c").read_text() == '#include "../common/rust/scanner.c"\n'
    assert (target / "common" / "rust" / "scanner.c").read_text() == "int x;\n"


def test_move_src_folder_keeps_shared_sources_beside_the_repository_common(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(vendor, "vendor_directory", tmp_path / "vendor")
    monkeypatch.setattr(vendor, "parsers_directory", tmp_path / "parsers")
    repo = tmp_path / "vendor" / "pandoc_markdown"
    (repo / "dialect" / "src").mkdir(parents=True)
    (repo / "src" / "markdown").mkdir(parents=True)
    (repo / "common").mkdir()
    (repo / "LICENSE").write_text("MIT\n")
    (repo / "dialect" / "src" / "scanner.c").write_text('#include "../../src/markdown/scanner.c"\n')
    (repo / "src" / "markdown" / "scanner.c").write_text("int x;\n")
    (repo / "common" / "common.js").write_text("\n")

    asyncio.run(
        vendor.move_src_folder("pandoc_markdown", "dialect", language_definition={"repo": "https://github.com/x/y"})
    )

    common = tmp_path / "parsers" / "pandoc_markdown" / "common"
    assert (common / "markdown" / "scanner.c").read_text() == "int x;\n"
    assert (common / "common.js").is_file()


def test_move_src_folder_rejects_an_include_of_a_file_it_did_not_vendor(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(vendor, "vendor_directory", tmp_path / "vendor")
    monkeypatch.setattr(vendor, "parsers_directory", tmp_path / "parsers")
    repo = tmp_path / "vendor" / "broken"
    (repo / "src").mkdir(parents=True)
    (repo / "LICENSE").write_text("MIT\n")
    (repo / "src" / "scanner.c").write_text('#include "../missing/scanner.c"\n')

    with pytest.raises(RuntimeError, match="broken vendors sources with unresolved includes"):
        asyncio.run(vendor.move_src_folder("broken", None, language_definition={"repo": "https://github.com/x/y"}))


def test_move_src_folder_refuses_to_merge_common_through_a_symlink(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(vendor, "vendor_directory", tmp_path / "vendor")
    monkeypatch.setattr(vendor, "parsers_directory", tmp_path / "parsers")
    repo = tmp_path / "vendor" / "evil"
    (repo / "dialect" / "src").mkdir(parents=True)
    (repo / "src").mkdir()
    (repo / "common").mkdir()
    (repo / "LICENSE").write_text("MIT\n")
    (repo / "dialect" / "src" / "scanner.c").write_text('#include "../../src/scanner.c"\n')
    (repo / "src" / "scanner.c").write_text("int x;\n")
    (repo / "notes").write_text("untouched\n")
    (repo / "src" / "payload").symlink_to(repo / "notes")
    (repo / "common" / "payload").write_text("overwritten\n")

    with pytest.raises(RuntimeError, match="evil has symlinks"):
        asyncio.run(vendor.move_src_folder("evil", "dialect", language_definition={"repo": "https://github.com/x/y"}))

    assert (repo / "notes").read_text() == "untouched\n"


@pytest.mark.parametrize("link", ["src/scanner.c", "common", "queries/highlights.scm", "LICENSE-EXTRA"])
def test_move_src_folder_refuses_a_symlink_that_leaves_the_grammar_tree(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, link: str
) -> None:
    monkeypatch.setattr(vendor, "vendor_directory", tmp_path / "vendor")
    monkeypatch.setattr(vendor, "parsers_directory", tmp_path / "parsers")
    secret = tmp_path / "secret"
    secret.mkdir()
    repo = tmp_path / "vendor" / "evil"
    (repo / "src").mkdir(parents=True)
    (repo / "queries").mkdir()
    (repo / "LICENSE").write_text("MIT\n")
    (repo / "src" / "parser.c").write_text("int x;\n")
    (repo / link).symlink_to(os.path.relpath(secret, (repo / link).parent))

    with pytest.raises(RuntimeError, match=f"evil has symlinks leaving its grammar tree: {link}"):
        asyncio.run(vendor.move_src_folder("evil", None, language_definition={"repo": "https://github.com/x/y"}))

    assert not (tmp_path / "parsers").exists()
