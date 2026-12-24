"""The docs ABI column reports what each shipped parser.c declares."""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from generate_grammar_table import _grammar_abi


def test_small_parser_reports_its_own_abi() -> None:
    with tempfile.TemporaryDirectory() as root:
        for language, abi in (("old", 14), ("new", 15)):
            source = Path(root) / "parsers" / language / "src"
            source.mkdir(parents=True)
            (source / "parser.c").write_text(f"#define LANGUAGE_VERSION {abi}\n", encoding="utf-8")

        assert _grammar_abi(Path(root), "old") == 14
        assert _grammar_abi(Path(root), "new") == 15
