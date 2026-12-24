"""Generation targets ABI 15, and query dependencies are part of the cache key."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import clone_vendors as vendor


def test_generation_targets_abi_15_by_default() -> None:
    definition = {"repo": "https://github.com/example/grammar", "generate": True}

    assert vendor._language_cache_key(definition) == vendor._language_cache_key({**definition, "abi_version": 15})
    assert vendor._language_cache_key(definition) != vendor._language_cache_key({**definition, "abi_version": 14})


def test_query_dependencies_change_the_cache_key() -> None:
    definition = {"repo": "https://github.com/example/grammar"}

    assert vendor._language_cache_key(definition) != vendor._language_cache_key(
        {**definition, "query_dependencies": True}
    )
