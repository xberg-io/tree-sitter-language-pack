"""`Pack.process` takes the public `ProcessConfig` and returns the public `ProcessResult` (issue #268)."""

from __future__ import annotations

import pytest

import tree_sitter_language_pack as pack

_SOURCE = "def greet():\n    return 1\n"


def _language() -> str:
    instance = pack.Pack.new()
    if "python" not in instance.available_languages():
        pytest.skip("python is not statically linked or cached in this build")
    return "python"


def test_pack_process_accepts_the_public_config() -> None:
    config = pack.ProcessConfig(language=_language())

    result = pack.Pack.new().process(_SOURCE, config)

    assert isinstance(result, pack.ProcessResult)
    assert result.language == "python"
    assert [item.name for item in result.structure] == ["greet"]


def test_pack_process_applies_the_config_features() -> None:
    config = pack.ProcessConfig(language=_language(), features=[])

    result = pack.Pack.new().process(_SOURCE, config)

    assert result.structure == []
