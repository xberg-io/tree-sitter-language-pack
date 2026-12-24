"""A grammar forge's short outage must not fail the whole vendor clone.

codeberg.org answered 504 for a few grammars during CI run 51496830896. Three attempts six
seconds apart were not enough, and the failure then surfaced as a `ModuleNotFoundError` from
build.rs probing a bare `python3` that lacks the script's dependencies.
"""

from __future__ import annotations

import asyncio
import subprocess
import sys
from pathlib import Path
from typing import Any

import pytest

SCRIPTS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(SCRIPTS))

import clone_vendors  # noqa: E402

REPO_URL = "https://codeberg.org/kpbaks/tree-sitter-lua-format-string"
OUTAGE = "Cmd('git') failed due to: exit code(128): The requested URL returned error: 504"


def _clone_against_outage(monkeypatch: pytest.MonkeyPatch, tmp_path: Path, failures: int) -> list[float]:
    attempts = 0
    delays: list[float] = []

    def clone_from(**_kwargs: Any) -> None:
        nonlocal attempts
        attempts += 1
        if attempts <= failures:
            raise RuntimeError(OUTAGE)

    async def sleep(delay: float) -> None:
        delays.append(delay)

    monkeypatch.setattr(clone_vendors, "vendor_directory", tmp_path)
    monkeypatch.setattr(clone_vendors.Repo, "clone_from", clone_from)
    monkeypatch.setattr(clone_vendors.asyncio, "sleep", sleep)
    asyncio.run(clone_vendors.clone_repository(REPO_URL, None, "lua_format_string"))
    return delays


def test_clone_outlasts_four_transient_failures(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    assert _clone_against_outage(monkeypatch, tmp_path, failures=4) == [2, 4, 8, 16]


def test_clone_gives_up_after_the_fifth_failure(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    with pytest.raises(RuntimeError, match="failed to clone repo"):
        _clone_against_outage(monkeypatch, tmp_path, failures=5)


def test_missing_dependencies_are_reported_without_a_traceback() -> None:
    # -S leaves site-packages off sys.path, which is what a bare system `python3` looks like.
    result = subprocess.run(
        [sys.executable, "-S", str(SCRIPTS / "clone_vendors.py")], capture_output=True, text=True, check=False
    )

    assert result.returncode == 1
    assert "lacks this script's dependencies (No module named 'anyio')" in result.stderr
    assert "Traceback" not in result.stderr
