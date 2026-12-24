import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _vendor_queries import _collect_query_candidates, _scoped_query_subdirs, _select_best_query


def _write(root: Path, relative: str, content: str = "(source_file) @x\n") -> Path:
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content)
    return path


def _select(root: Path, language: str) -> Path | None:
    candidates = _collect_query_candidates(root)
    return _select_best_query(
        candidates["highlights.scm"],
        "highlights.scm",
        language_name=language,
        directory=None,
        vendor_repo=root,
        scoped_subdirs=_scoped_query_subdirs(candidates, root),
        has_own_queries_dir=False,
    )


class DependencyQueryTests(unittest.TestCase):
    def test_own_query_outranks_the_same_type_from_a_dependency(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            own = _write(root, "queries/snakemake/highlights.scm")
            _write(root, "node_modules/tree-sitter-python/queries/highlights.scm")

            assert _select(root, "snakemake") == own

    def test_dependency_query_is_kept_when_the_grammar_ships_none(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            inherited = _write(root, "node_modules/tree-sitter-c/queries/highlights.scm")

            assert _select(root, "cpp") == inherited

    def test_own_query_that_only_extends_its_base_does_not_displace_it(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            _write(root, "queries/vue/highlights.scm", "; inherits: html\n")
            base = _write(root, "node_modules/tree-sitter-html/queries/highlights.scm")

            assert _select(root, "vue") == base

    def test_capitalised_editor_directory_supplies_the_queries(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            neovim = _write(root, "queries/Neovim/highlights.scm")
            _write(root, "queries/Helix/highlights.scm")

            assert _select(root, "vhdl") == neovim


if __name__ == "__main__":
    unittest.main()
