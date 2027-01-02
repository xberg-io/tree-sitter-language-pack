"""Value types that compare by value must hash by value, so they work in sets and as dict keys."""

from __future__ import annotations

from collections.abc import Callable

import pytest

from tree_sitter_language_pack import _native

_FACTORIES: dict[str, Callable[[], object]] = {
    "ByteRange": lambda: _native.ByteRange(start=0, end=1),
    "Diagnostic": lambda: _native.Diagnostic(message="missing )"),
    "DocstringInfo": lambda: _native.DocstringInfo(text="Greet."),
    "GrammarSource": lambda: _native.GrammarSource(
        language="python", grammar_id="python", source_hash="blake3:00", queries_hash="blake3:11"
    ),
    "InputEdit": lambda: _native.InputEdit(
        start_byte=0,
        old_end_byte=1,
        new_end_byte=2,
        start_position=_native.Point(0, 0),
        old_end_position=_native.Point(0, 1),
        new_end_position=_native.Point(0, 2),
    ),
    "Point": lambda: _native.Point(row=0, column=1),
    "StructureItem": lambda: _native.StructureItem(name="greet"),
    "SymbolInfo": lambda: _native.SymbolInfo(name="greet"),
}


@pytest.mark.parametrize("name", sorted(_FACTORIES))
def test_equal_values_share_one_set_entry(name: str) -> None:
    first, second = _FACTORIES[name](), _FACTORIES[name]()

    assert first == second
    assert hash(first) == hash(second)
    assert len({first, second}) == 1
