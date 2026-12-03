#!/usr/bin/env python3
"""Fail a release unless the commit's main-branch CI is green.

Pull requests are reviewed by CodeRabbit only; Actions runs on ``main`` and is the
release gate. This script is that gate: it finds every push workflow run for a
commit, waits for queued or in-progress runs, and fails on any non-success
conclusion. It also requires a core set of workflows that every release commit
must actually exercise, so a path filter cannot make the gate vacuous.

Release workflows are ignored: they are the callers of this gate, not evidence
about the commit. Everything else that ran for the commit is required to pass.

Usage::

    scripts/ci/require_main_ci.py --sha <commit>
    scripts/ci/require_main_ci.py --sha <commit> --required ci.yaml,ci-rust.yaml

Exit status is 0 only when every selected run completed successfully and every
required workflow has a successful push run for the commit.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from dataclasses import dataclass
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from collections.abc import Callable

DEFAULT_REQUIRED: tuple[str, ...] = ("ci.yaml", "ci-rust.yaml", "ci-e2e.yaml")

# ~keep These are the release entry points themselves. A release run's own
# ~keep conclusion is not evidence about the commit it is releasing, and counting
# ~keep it would make the gate depend on the gate.
IGNORED_WORKFLOWS = frozenset(
    {
        "prepare-swift-release.yaml",
        "publish.yaml",
        "publish-docker.yaml",
        "publish-pubdev.yaml",
        "plugin-artifacts.yaml",
    }
)

FAILED_CONCLUSIONS = frozenset(
    {
        "action_required",
        "cancelled",
        "failure",
        "startup_failure",
        "stale",
        "timed_out",
    }
)

SUCCESS_CONCLUSIONS = frozenset({"neutral", "skipped", "success"})

PENDING_STATUSES = frozenset({"pending", "queued", "requested", "waiting", "in_progress"})

# ~keep Bounds a pathological response; 100 runs per page is far more than one SHA
# ~keep receives in practice.
MAX_PAGES = 20


@dataclass(frozen=True)
class Run:
    """One Actions workflow run, reduced to the fields the gate decides on."""

    workflow: str
    status: str
    conclusion: str | None
    event: str
    branch: str
    url: str


def _workflow_name(path: str) -> str:
    # ~keep GitHub can decorate a run's path with the ref, e.g. `ci.yaml@main`.
    return path.rsplit("/", 1)[-1].split("@", 1)[0]


def parse_runs(payload: dict) -> list[Run]:
    """Convert an Actions runs response into gate runs."""
    return [
        Run(
            workflow=_workflow_name(item.get("path", "")),
            status=item.get("status", ""),
            conclusion=item.get("conclusion"),
            event=item.get("event", ""),
            branch=item.get("head_branch") or "",
            url=item.get("html_url", ""),
        )
        for item in payload.get("workflow_runs", [])
    ]


def select_runs(runs: list[Run]) -> list[Run]:
    """Keep main push runs that are evidence about the commit, in deterministic order."""
    selected = [
        run
        for run in runs
        if run.event == "push" and run.branch == "main" and run.workflow and run.workflow not in IGNORED_WORKFLOWS
    ]
    return sorted(selected, key=lambda run: (run.workflow, run.url))


def evaluate(runs: list[Run], required: tuple[str, ...]) -> tuple[list[str], list[Run]]:
    """Return ``(problems, pending_runs)`` for the selected runs.

    Required workflows are judged only once none of their runs is pending, so a
    still-queued required workflow reports as pending rather than missing.
    """
    pending = [run for run in runs if run.status != "completed"]
    problems: list[str] = []

    for run in runs:
        if run.status != "completed":
            continue
        if run.conclusion not in SUCCESS_CONCLUSIONS:
            conclusion = run.conclusion or "unknown"
            problems.append(f"{run.workflow}: {conclusion} ({run.url})")

    if pending:
        return problems, pending

    for workflow in required:
        workflow_runs = [run for run in runs if run.workflow == workflow]
        if not workflow_runs:
            problems.append(f"{workflow}: no successful main push run for this commit")
            continue
        if any(run.conclusion == "success" for run in workflow_runs):
            continue
        # A failed run already produced a problem above. Only a skipped or neutral
        # required workflow needs the explicit "required" message.
        if not any(run.conclusion in FAILED_CONCLUSIONS for run in workflow_runs):
            problems.append(f"{workflow}: no successful main push run for this commit")

    return problems, pending


def _gh_api(path: str, token: str | None) -> dict:
    env = os.environ.copy()
    if token:
        env["GH_TOKEN"] = token
    result = subprocess.run(
        ["gh", "api", path],
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )
    if result.returncode != 0:
        detail = result.stderr.strip() or result.stdout.strip() or "no output"
        raise RuntimeError(f"gh api {path} failed: {detail}")
    return json.loads(result.stdout)


def fetch_runs(
    repo: str,
    sha: str,
    token: str | None,
    api: Callable[[str, str | None], dict] = _gh_api,
) -> list[Run]:
    runs: list[Run] = []
    page = 1
    while page <= MAX_PAGES:
        payload = api(f"repos/{repo}/actions/runs?head_sha={sha}&per_page=100&page={page}", token)
        page_runs = payload.get("workflow_runs", [])
        runs.extend(parse_runs(payload))
        if len(page_runs) < 100:
            break
        page += 1
    return select_runs(runs)


def _print_runs(runs: list[Run]) -> None:
    if not runs:
        print("no main push workflow runs found for this commit", file=sys.stderr)
        return
    for run in runs:
        conclusion = run.conclusion or run.status
        print(f"  {run.workflow}: {conclusion}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--sha", required=True, help="commit SHA the release will tag")
    parser.add_argument(
        "--repo",
        default=os.environ.get("GITHUB_REPOSITORY", ""),
        help="owner/repo; defaults to GITHUB_REPOSITORY",
    )
    parser.add_argument(
        "--required",
        default=",".join(DEFAULT_REQUIRED),
        help=f"comma-separated workflows that must have a successful run (default: {','.join(DEFAULT_REQUIRED)})",
    )
    parser.add_argument("--timeout-seconds", type=int, default=7200, help="total wait budget (default: 7200)")
    parser.add_argument("--poll-seconds", type=int, default=60, help="poll interval (default: 60)")
    parser.add_argument(
        "--token",
        default=os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN"),
        help="token passed to gh; defaults to GH_TOKEN/GITHUB_TOKEN",
    )
    args = parser.parse_args(argv)

    if not args.repo:
        parser.error("--repo is required when GITHUB_REPOSITORY is unset")
    if args.timeout_seconds <= 0 or args.poll_seconds <= 0:
        parser.error("--timeout-seconds and --poll-seconds must be positive")

    required = tuple(item.strip() for item in args.required.split(",") if item.strip())
    if not required:
        parser.error("--required must name at least one workflow")

    deadline = time.monotonic() + args.timeout_seconds
    while True:
        try:
            runs = fetch_runs(args.repo, args.sha, args.token)
        except RuntimeError as error:
            print(f"error: {error}", file=sys.stderr)
            return 1

        problems, pending = evaluate(runs, required)
        if pending:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                print(f"error: timed out waiting for CI on {args.sha}", file=sys.stderr)
                _print_runs(pending)
                return 1
            print(f"waiting on {len(pending)} run(s); {int(remaining)}s left")
            time.sleep(min(args.poll_seconds, remaining))
            continue

        if problems:
            print(f"error: main CI is not green for {args.sha}", file=sys.stderr)
            for problem in problems:
                print(f"  {problem}", file=sys.stderr)
            _print_runs(runs)
            return 1

        print(f"main CI is green for {args.sha}")
        _print_runs(runs)
        return 0


if __name__ == "__main__":
    raise SystemExit(main())
