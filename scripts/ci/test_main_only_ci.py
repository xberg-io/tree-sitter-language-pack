"""Enforce the main-only Actions policy.

Pull requests are reviewed by CodeRabbit only. Every Actions workflow must run on
``main`` (or be dispatch-only), never on ``pull_request`` or ``pull_request_target``.
The only permitted exception is the curated-submission verifier, which must run on the
submission PR by design. It uses ``pull_request_target`` so the workflow and verifier
come from the trusted base branch, is path-filtered, and holds no secrets.

CI on main is the release gate; ``scripts/ci/require_main_ci.py`` consumes these
runs. This test keeps a future workflow edit from quietly reintroducing PR runs.
"""

from __future__ import annotations

from pathlib import Path

import pytest
import yaml

WORKFLOWS = sorted(Path(__file__).resolve().parents[2].joinpath(".github/workflows").glob("*.y*ml"))

# ~keep The curated-submission verifier is the one legitimate PR workflow: it must
# ~keep validate a submission before acceptance. It is path-filtered and read-only.
ALLOWED_PR_WORKFLOWS = {"submission-verification.yaml"}


def _triggers(document: dict) -> set[str]:
    # BaseLoader keeps the YAML 1.1 `on` key as the string "on" rather than True.
    value = document.get("on")
    if isinstance(value, str):
        return {value}
    if isinstance(value, list):
        return {item for item in value if isinstance(item, str)}
    if isinstance(value, dict):
        return set(value)
    return set()


def _push_branches(document: dict) -> list[str]:
    value = document.get("on")
    if not isinstance(value, dict):
        return []
    push = value.get("push")
    if not isinstance(push, dict):
        return []
    branches = push.get("branches", [])
    return branches if isinstance(branches, list) else []


@pytest.mark.parametrize("workflow", WORKFLOWS, ids=lambda path: path.name)
def test_no_workflow_runs_on_pull_requests(workflow: Path) -> None:
    document = yaml.load(workflow.read_text(), Loader=yaml.BaseLoader)
    triggers = _triggers(document)

    if workflow.name in ALLOWED_PR_WORKFLOWS:
        return
    assert not triggers & {"pull_request", "pull_request_target"}, (
        f"{workflow.name} runs on pull_request; PRs are reviewed by CodeRabbit only"
    )


def test_submission_verifier_is_read_only_and_runs_from_the_base() -> None:
    workflow = Path(__file__).resolve().parents[2] / ".github/workflows/submission-verification.yaml"
    text = workflow.read_text()
    document = yaml.load(text, Loader=yaml.BaseLoader)

    triggers = _triggers(document)
    assert "pull_request_target" in triggers
    assert "pull_request" not in triggers
    assert document.get("permissions") == {"contents": "read"}
    assert "secrets." not in text
    assert "persist-credentials: false" in text
    assert "--head-root head" in text


@pytest.mark.parametrize("workflow", WORKFLOWS, ids=lambda path: path.name)
def test_every_push_workflow_is_main_only(workflow: Path) -> None:
    document = yaml.load(workflow.read_text(), Loader=yaml.BaseLoader)
    triggers = _triggers(document)
    if "push" not in triggers:
        return

    assert _push_branches(document) == ["main"], f"{workflow.name} must filter push to branches: [main]"
