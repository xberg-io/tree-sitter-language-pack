"""Unit tests for the submission verifier's declaration checks.

The end-to-end fetch/build/smoke path runs in ``submission-verification.yaml``; these
tests pin the rules a submission can fail without a network round trip.
"""

from __future__ import annotations

import json
import runpy
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
MODULE = runpy.run_path(str(ROOT / "scripts/ci/verify_submission.py"), run_name="verify_submission")
VALIDATE = MODULE["validate_entry"]
ERROR = MODULE["SubmissionError"]

VALID = {
    "repo": "https://github.com/tree-sitter/tree-sitter-json",
    "rev": "254c42a6476413b776221e03982ac8ae159eeb72",
    "extensions": ["json"],
    "license": "MIT",
}


def rejects(entry: dict, message: str, root: Path | None = None) -> None:
    with pytest.raises(ERROR, match=message):
        VALIDATE("example", entry, root=root or ROOT)


def test_accepts_a_pinned_permissive_entry() -> None:
    VALIDATE("example", dict(VALID))


@pytest.mark.parametrize(
    ("change", "message"),
    [
        ({"generate": True}, "grammar.js"),
        ({"local": "grammars/example"}, "maintainer-only"),
        ({"branch": "main"}, "moving `branch`"),
        ({"repo": "https://example.com/owner/repo"}, "invalid repo URL"),
        ({"rev": "main"}, "40-character"),
        ({"rev": "0" * 39}, "40-character"),
        ({"license": "GPL-3.0-only"}, "not redistributable"),
        ({"license": None}, "not redistributable"),
        ({"extensions": []}, "non-empty"),
        ({"extensions": [".json"]}, "bare suffix"),
        ({"extensions": ["dir/json"]}, "bare suffix"),
        ({"directory": "../escape"}, "safe relative path"),
    ],
)
def test_rejects_a_declaration_that_cannot_be_vendored(change: dict, message: str) -> None:
    entry = dict(VALID)
    entry.update(change)
    rejects(entry, message)


def test_rejects_a_removed_language(tmp_path: Path) -> None:
    (tmp_path / "sources").mkdir()
    (tmp_path / "sources/removed_grammars.json").write_text(
        json.dumps(
            {
                "example": {
                    "repo": VALID["repo"],
                    "rev": VALID["rev"],
                    "reason": "archived",
                    "since": "2026-12-04",
                }
            }
        )
    )
    rejects(dict(VALID), "may not be reintroduced", root=tmp_path)


def test_rejects_a_removed_source_under_another_name(tmp_path: Path) -> None:
    (tmp_path / "sources").mkdir()
    (tmp_path / "sources/removed_grammars.json").write_text(
        json.dumps(
            {
                "old_name": {
                    "repo": VALID["repo"],
                    "rev": VALID["rev"],
                    "directory": None,
                    "reason": "archived",
                    "since": "2026-12-04",
                }
            }
        )
    )
    rejects(dict(VALID), "pins the source of removed grammar 'old_name'", root=tmp_path)


def test_rejects_a_removed_source_through_a_dot_git_url(tmp_path: Path) -> None:
    (tmp_path / "sources").mkdir()
    (tmp_path / "sources/removed_grammars.json").write_text(
        json.dumps(
            {
                "old_name": {
                    "repo": VALID["repo"] + ".git",
                    "rev": VALID["rev"],
                    "reason": "archived",
                    "since": "2026-12-04",
                }
            }
        )
    )
    rejects(dict(VALID), "pins the source of removed grammar 'old_name'", root=tmp_path)


def test_rejects_a_removed_source_through_an_equivalent_directory(tmp_path: Path) -> None:
    (tmp_path / "sources").mkdir()
    (tmp_path / "sources/removed_grammars.json").write_text(
        json.dumps(
            {
                "old_name": {
                    "repo": VALID["repo"],
                    "rev": VALID["rev"],
                    "directory": "./main/.",
                    "reason": "archived",
                    "since": "2026-12-04",
                }
            }
        )
    )
    rejects(
        {**VALID, "directory": "main"},
        "pins the source of removed grammar 'old_name'",
        root=tmp_path,
    )


def _git(repo: Path, *arguments: str) -> str:
    result = subprocess.run(
        ["git", "-C", str(repo), *arguments],
        capture_output=True,
        text=True,
        check=True,
    )
    return result.stdout.strip()


def _commit(repo: Path, message: str) -> str:
    _git(repo, "add", "-A")
    _git(repo, "-c", "user.email=ci@example.com", "-c", "user.name=ci", "commit", "-q", "-m", message)
    return _git(repo, "rev-parse", "HEAD")


def _write_submission(repo: Path, fixture: str, fixture_body: str) -> None:
    sources = repo / "sources"
    sources.mkdir(exist_ok=True)
    (sources / "language_definitions.json").write_text(
        json.dumps({"example": VALID}, indent=2) + "\n", encoding="utf-8"
    )
    (repo / "crates/ts-pack-core").mkdir(parents=True, exist_ok=True)
    (repo / "crates/ts-pack-core/language_definitions.json").write_bytes(
        (sources / "language_definitions.json").read_bytes()
    )
    (sources / "grammar_notices.json").write_text(json.dumps({"schema": "changed"}), encoding="utf-8")
    (sources / "submissions").mkdir(exist_ok=True)
    (sources / "submissions" / fixture).write_text(fixture_body, encoding="utf-8")


def test_accepts_a_newly_added_fixture(tmp_path: Path) -> None:
    repo = tmp_path / "repo"
    repo.mkdir()
    _git(repo, "init", "-q")
    (repo / "sources").mkdir()
    (repo / "sources/language_definitions.json").write_text("{}", encoding="utf-8")
    (repo / "sources/grammar_notices.json").write_text("{}", encoding="utf-8")
    (repo / "crates/ts-pack-core").mkdir(parents=True)
    (repo / "crates/ts-pack-core/language_definitions.json").write_text("{}", encoding="utf-8")
    base = _commit(repo, "base")
    _write_submission(repo, "example.json", "{}\n")
    _commit(repo, "submission")

    name, entry, fixture = MODULE["added_language"](base, repo)
    assert name == "example"
    assert entry == VALID
    assert fixture == repo / "sources/submissions/example.json"


def test_rejects_a_modified_fixture_instead_of_a_new_one(tmp_path: Path) -> None:
    repo = tmp_path / "repo"
    repo.mkdir()
    _git(repo, "init", "-q")
    (repo / "sources/submissions").mkdir(parents=True)
    (repo / "sources/language_definitions.json").write_text("{}", encoding="utf-8")
    (repo / "sources/grammar_notices.json").write_text("{}", encoding="utf-8")
    (repo / "sources/submissions/example.json").write_text("{}\n", encoding="utf-8")
    (repo / "crates/ts-pack-core").mkdir(parents=True)
    (repo / "crates/ts-pack-core/language_definitions.json").write_text("{}", encoding="utf-8")
    base = _commit(repo, "base")
    _write_submission(repo, "example.json", '{"changed": true}\n')
    _commit(repo, "submission")

    with pytest.raises(ERROR, match="must be newly added"):
        MODULE["added_language"](base, repo)


def test_ignores_a_language_added_to_the_target_after_the_fork(tmp_path: Path) -> None:
    repo = tmp_path / "repo"
    repo.mkdir()
    _git(repo, "init", "-q")
    (repo / "sources").mkdir()
    (repo / "sources/language_definitions.json").write_text("{}", encoding="utf-8")
    (repo / "sources/grammar_notices.json").write_text("{}", encoding="utf-8")
    (repo / "crates/ts-pack-core").mkdir(parents=True)
    (repo / "crates/ts-pack-core/language_definitions.json").write_text("{}", encoding="utf-8")
    fork = _commit(repo, "fork point")

    # The target branch moves on and adds a language the submission branch never had.
    _git(repo, "checkout", "-q", "-b", "target")
    (repo / "sources/language_definitions.json").write_text(
        json.dumps({"other": VALID}, indent=2) + "\n", encoding="utf-8"
    )
    (repo / "crates/ts-pack-core/language_definitions.json").write_bytes(
        (repo / "sources/language_definitions.json").read_bytes()
    )
    _commit(repo, "target adds other")

    # The submission branches from the fork point, not from the target tip.
    _git(repo, "checkout", "-q", "-b", "submission", fork)
    _write_submission(repo, "example.json", "{}\n")
    _commit(repo, "submission adds example")

    name, entry, fixture = MODULE["added_language"]("target", repo)
    assert name == "example"
    assert entry == VALID
    assert fixture == repo / "sources/submissions/example.json"


def test_rejects_a_fixture_named_for_another_language(tmp_path: Path) -> None:
    repo = tmp_path / "repo"
    repo.mkdir()
    _git(repo, "init", "-q")
    (repo / "sources").mkdir()
    (repo / "sources/language_definitions.json").write_text("{}", encoding="utf-8")
    (repo / "sources/grammar_notices.json").write_text("{}", encoding="utf-8")
    (repo / "crates/ts-pack-core").mkdir(parents=True)
    (repo / "crates/ts-pack-core/language_definitions.json").write_text("{}", encoding="utf-8")
    base = _commit(repo, "base")
    _write_submission(repo, "other.json", "{}\n")
    _commit(repo, "submission")

    with pytest.raises(ERROR, match="must be named sources/submissions/example"):
        MODULE["added_language"](base, repo)
