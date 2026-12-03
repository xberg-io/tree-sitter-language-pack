"""Tests for scripts/ci/require_main_ci.py."""

from __future__ import annotations

import sys
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import require_main_ci as gate

REPO = "xberg-io/tree-sitter-language-pack"
SHA = "a" * 40


def _run(
    workflow: str,
    *,
    status: str = "completed",
    conclusion: str | None = "success",
    event: str = "push",
    branch: str = "main",
) -> gate.Run:
    return gate.Run(
        workflow=workflow,
        status=status,
        conclusion=conclusion,
        event=event,
        branch=branch,
        url=f"https://example.test/{workflow}",
    )


def test_parse_and_select_only_main_push_evidence() -> None:
    payload = {
        "workflow_runs": [
            {
                "path": ".github/workflows/ci.yaml",
                "status": "completed",
                "conclusion": "success",
                "event": "push",
                "head_branch": "main",
                "html_url": "u1",
            },
            {
                "path": ".github/workflows/ci-rust.yaml",
                "status": "completed",
                "conclusion": "success",
                "event": "pull_request",
                "head_branch": "topic",
                "html_url": "u2",
            },
            {
                "path": ".github/workflows/publish.yaml",
                "status": "completed",
                "conclusion": "failure",
                "event": "push",
                "head_branch": "main",
                "html_url": "u3",
            },
        ]
    }

    selected = gate.select_runs(gate.parse_runs(payload))

    assert [run.workflow for run in selected] == ["ci.yaml"]


def test_workflow_name_strips_ref_suffix() -> None:
    assert gate._workflow_name(".github/workflows/ci.yaml@main") == "ci.yaml"
    assert gate._workflow_name(".github/workflows/ci-rust.yaml") == "ci-rust.yaml"


def test_fetch_runs_follows_pagination() -> None:
    def payload(count: int, offset: int) -> dict:
        return {
            "workflow_runs": [
                {
                    "path": ".github/workflows/ci.yaml",
                    "status": "completed",
                    "conclusion": "success",
                    "event": "push",
                    "head_branch": "main",
                    "html_url": f"u{offset + index}",
                }
                for index in range(count)
            ]
        }

    pages = iter([payload(100, 0), payload(1, 100)])
    requested: list[str] = []

    def api(path: str, _token: str | None) -> dict:
        requested.append(path)
        return next(pages)

    runs = gate.fetch_runs(REPO, SHA, None, api)

    assert len(runs) == 101
    assert "page=1" in requested[0]
    assert "page=2" in requested[1]


def test_all_success_passes() -> None:
    runs = [_run("ci.yaml"), _run("ci-rust.yaml"), _run("ci-e2e.yaml")]
    problems, pending = gate.evaluate(runs, gate.DEFAULT_REQUIRED)
    assert problems == []
    assert pending == []


def test_failed_run_blocks() -> None:
    runs = [_run("ci.yaml", conclusion="failure"), _run("ci-rust.yaml"), _run("ci-e2e.yaml")]
    problems, pending = gate.evaluate(runs, gate.DEFAULT_REQUIRED)
    assert pending == []
    assert problems == ["ci.yaml: failure (https://example.test/ci.yaml)"]


def test_pending_run_waits_before_judging_required() -> None:
    runs = [_run("ci.yaml", status="in_progress", conclusion=None), _run("ci-rust.yaml"), _run("ci-e2e.yaml")]
    problems, pending = gate.evaluate(runs, gate.DEFAULT_REQUIRED)
    assert problems == []
    assert [run.workflow for run in pending] == ["ci.yaml"]


def test_missing_required_workflow_blocks() -> None:
    runs = [_run("ci.yaml"), _run("ci-rust.yaml")]
    problems, pending = gate.evaluate(runs, gate.DEFAULT_REQUIRED)
    assert pending == []
    assert problems == ["ci-e2e.yaml: no successful main push run for this commit"]


def test_ignored_release_workflow_does_not_count() -> None:
    payload = {
        "workflow_runs": [
            {
                "path": ".github/workflows/publish.yaml",
                "status": "completed",
                "conclusion": "failure",
                "event": "push",
                "head_branch": "main",
                "html_url": "u",
            }
        ]
    }
    assert gate.select_runs(gate.parse_runs(payload)) == []


def test_main_returns_zero_when_green(monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]) -> None:
    runs = [_run("ci.yaml"), _run("ci-rust.yaml"), _run("ci-e2e.yaml")]
    monkeypatch.setattr(gate, "fetch_runs", lambda *_args: runs)

    assert gate.main(["--sha", SHA, "--repo", REPO]) == 0
    assert "main CI is green" in capsys.readouterr().out


def test_main_returns_one_on_failure(monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]) -> None:
    runs = [_run("ci.yaml", conclusion="failure"), _run("ci-rust.yaml"), _run("ci-e2e.yaml")]
    monkeypatch.setattr(gate, "fetch_runs", lambda *_args: runs)

    assert gate.main(["--sha", SHA, "--repo", REPO]) == 1
    assert "main CI is not green" in capsys.readouterr().err


def test_main_polls_until_pending_run_finishes(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    pending = [_run("ci.yaml", status="queued", conclusion=None), _run("ci-rust.yaml"), _run("ci-e2e.yaml")]
    green = [_run("ci.yaml"), _run("ci-rust.yaml"), _run("ci-e2e.yaml")]
    responses = iter([pending, green])
    monkeypatch.setattr(gate, "fetch_runs", lambda *_args: next(responses))
    monkeypatch.setattr(gate.time, "sleep", lambda *_args: None)

    assert gate.main(["--sha", SHA, "--repo", REPO, "--poll-seconds", "1"]) == 0
    assert "main CI is green" in capsys.readouterr().out
