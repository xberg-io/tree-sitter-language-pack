"""Verify a grammar submission before a maintainer reviews it.

A submission is a pull request that adds exactly one entry to
``sources/language_definitions.json`` plus a smoke fixture under
``sources/submissions/``. Nothing else may change: the grammar itself stays at the
pinned upstream commit, so a submission can never carry build scripts of its own.

The verifier:

1. validates the added entry with the same rules the vendor clone applies
   (allowlisted forge, full commit SHA, no build-time code generation, SPDX
   identifier), and refuses a grammar listed in ``sources/removed_grammars.json``;
2. fetches the pinned commit, then compiles only ``src/parser.c`` and an optional
   scanner with the system C compiler -- no repository script ever runs;
3. resolves the license through the notices machinery and requires a
   redistributable identifier and real license text;
4. requires a highlights query, reports the bundled query set, and checks the
   parser ABI against the runtime's range;
5. runs the pack's own loader and a smoke parse through ``ts-pack-xtask smoke``;
6. computes the source and query hashes with the lock's algorithm.

Usage::

    scripts/ci/verify_submission.py --base <base-sha> [--report submission.json]
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

import _vendor_sources as vendor  # noqa: E402
import build_grammar_notices as notices  # noqa: E402
import lint_grammar_licenses as licenses  # noqa: E402

DEFINITIONS = "sources/language_definitions.json"
REMOVED = "sources/removed_grammars.json"
SUBMISSIONS = "sources/submissions"
NAME_PATTERN = re.compile(r"^[a-z][a-z0-9_]*$")
# The range the linked tree-sitter runtime accepts. Kept in step with
# `tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION..=tree_sitter::LANGUAGE_VERSION`;
# bump it together with the runtime dependency.
ABI_RANGE = range(13, 16)
CRATE_COPY = "crates/ts-pack-core/language_definitions.json"
NOTICES = "sources/grammar_notices.json"
ALLOWED_EXTRA_PATHS = re.compile(rf"^{SUBMISSIONS}/[a-z][a-z0-9_]*\.[A-Za-z0-9]+$")


class SubmissionError(ValueError):
    """A submission failed verification."""


def _load_json(path: Path) -> dict[str, Any]:
    try:
        document = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise SubmissionError(f"{path}: {error}") from error
    if not isinstance(document, dict):
        raise SubmissionError(f"{path}: expected a JSON object")
    return document


def _git(root: Path, *arguments: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "-C", str(root), *arguments],
        capture_output=True,
        text=True,
        check=check,
    )


def _diff_paths(base: str, head_root: Path, *arguments: str) -> list[str]:
    result = _git(head_root, "diff", "--name-only", *arguments, f"{base}...HEAD", check=False)
    if result.returncode != 0:
        raise SubmissionError(f"git diff against {base} failed: {result.stderr.strip()}")
    return [line for line in result.stdout.splitlines() if line.strip()]


def changed_paths(base: str, head_root: Path) -> list[str]:
    return _diff_paths(base, head_root)


def added_paths(base: str, head_root: Path) -> set[str]:
    return set(_diff_paths(base, head_root, "--diff-filter=A"))


def added_language(base: str, head_root: Path) -> tuple[str, dict[str, Any], Path]:
    """Return the single added language, its definition and its smoke fixture."""
    paths = changed_paths(base, head_root)
    added = added_paths(base, head_root)
    unexpected = [
        path for path in paths if path not in (DEFINITIONS, CRATE_COPY, NOTICES) and not ALLOWED_EXTRA_PATHS.match(path)
    ]
    if unexpected:
        raise SubmissionError(
            "a submission may only add one language definition and a smoke fixture; "
            f"unexpected path(s): {', '.join(unexpected)}"
        )
    if DEFINITIONS not in paths:
        raise SubmissionError(f"the pull request does not modify {DEFINITIONS}")

    merge_base = _git(head_root, "merge-base", base, "HEAD", check=False)
    if merge_base.returncode != 0 or not merge_base.stdout.strip():
        raise SubmissionError(f"cannot find the merge base of {base} and HEAD: {merge_base.stderr.strip()}")
    base_manifest = json.loads(_git(head_root, "show", f"{merge_base.stdout.strip()}:{DEFINITIONS}").stdout)
    head_manifest = _load_json(head_root / DEFINITIONS)
    new_languages = set(head_manifest) - set(base_manifest)
    removed = set(base_manifest) - set(head_manifest)
    if removed:
        raise SubmissionError(f"a submission must not remove languages: {', '.join(sorted(removed))}")
    if len(new_languages) != 1:
        raise SubmissionError(
            f"expected exactly one added language, found {len(new_languages)}: {sorted(new_languages)}"
        )
    name = new_languages.pop()
    if any(base_manifest.get(other) != head_manifest.get(other) for other in base_manifest):
        raise SubmissionError("a submission must not modify existing language definitions")

    if CRATE_COPY in paths and (head_root / CRATE_COPY).read_bytes() != (head_root / DEFINITIONS).read_bytes():
        raise SubmissionError(f"{CRATE_COPY} must be a byte-identical copy of {DEFINITIONS}")
    if NOTICES not in paths:
        raise SubmissionError(
            f"a submission adds a language, so {NOTICES} must be regenerated; "
            "run `python scripts/build_grammar_notices.py --update`"
        )

    fixtures = [Path(path) for path in paths if path.startswith(f"{SUBMISSIONS}/")]
    if len(fixtures) != 1:
        raise SubmissionError(f"a submission must include exactly one smoke fixture under {SUBMISSIONS}/")
    fixture = fixtures[0]
    if fixture.as_posix() not in added:
        raise SubmissionError(
            f"the smoke fixture {fixture.as_posix()} must be newly added, not an existing file modified"
        )
    if fixture.stem != name:
        raise SubmissionError(
            f"the smoke fixture must be named {SUBMISSIONS}/{name}.<extension>, found {fixture.as_posix()}"
        )
    return name, head_manifest[name], head_root / fixture


def _normalize_directory(directory: Any) -> str:
    """Match the lock's source identity: `.` and empty segments carry no identity."""
    if not isinstance(directory, str):
        return ""
    parts = [part for part in directory.split("/") if part and part != "."]
    return "/".join(parts)


def _repo_identity(repo: Any) -> str:
    """Match the lock's repository identity across scheme, trailing slash and `.git`."""
    if not isinstance(repo, str):
        return ""
    repo = repo.strip()
    if repo.startswith("git@") and ":" in repo:
        host, path = repo[4:].split(":", 1)
        repo = f"{host}/{path}"
    for prefix in ("https://", "http://"):
        if repo.startswith(prefix):
            repo = repo[len(prefix) :]
            break
    repo = repo.rstrip("/")
    return repo.removesuffix(".git")


def validate_entry(name: str, entry: dict[str, Any], root: Path = ROOT) -> None:
    if not NAME_PATTERN.match(name):
        raise SubmissionError(f"language name '{name}' must match [a-z][a-z0-9_]*")
    if entry.get("local"):
        raise SubmissionError("in-repo grammars are maintainer-only; a submission must name a pinned repository")
    if entry.get("generate"):
        raise SubmissionError("`generate: true` executes grammar.js; a submission must commit src/parser.c instead")
    if entry.get("branch"):
        raise SubmissionError("a submission must pin `rev`, not a moving `branch`")
    try:
        vendor.validate_language_definition(name, entry)
    except vendor.InvalidLanguageSourceError as error:
        raise SubmissionError(str(error)) from error

    rev = entry.get("rev")
    if not isinstance(rev, str):
        raise SubmissionError("missing `rev`")
    if rev and any(part in rev for part in ("..", "/")):
        raise SubmissionError(f"rev {rev!r} is not a plain commit SHA")
    directory = entry.get("directory")
    if directory is not None and (
        not isinstance(directory, str)
        or directory.startswith(("/", "-"))
        or ".." in directory.split("/")
        or not directory
    ):
        raise SubmissionError(f"directory {directory!r} is not a safe relative path")

    extensions = entry.get("extensions")
    if not isinstance(extensions, list) or not extensions or not all(isinstance(ext, str) for ext in extensions):
        raise SubmissionError("`extensions` must be a non-empty list of strings")
    for extension in extensions:
        if not extension or extension.startswith(".") or "/" in extension or "\\" in extension:
            raise SubmissionError(f"extension {extension!r} must be a bare suffix such as 'example'")

    spdx = entry.get("license")
    if not isinstance(spdx, str) or spdx not in licenses.PERMISSIVE_LICENSES:
        raise SubmissionError(
            f"license {spdx!r} is missing or not redistributable; allowed: {sorted(licenses.PERMISSIVE_LICENSES)}"
        )

    removed = _load_json(root / REMOVED) if (root / REMOVED).is_file() else {}
    if name in removed:
        raise SubmissionError(f"language '{name}' was removed and may not be reintroduced")
    entry_directory = _normalize_directory(entry.get("directory"))
    entry_repo = _repo_identity(entry.get("repo"))
    for removed_language, record in removed.items():
        if (
            _repo_identity(record.get("repo")) == entry_repo
            and record.get("rev") == entry.get("rev")
            and _normalize_directory(record.get("directory")) == entry_directory
        ):
            raise SubmissionError(
                f"'{name}' pins the source of removed grammar '{removed_language}'; "
                f"a removal may only be reversed by deleting it from {REMOVED}"
            )


def fetch_grammar(name: str, entry: dict[str, Any], workdir: Path) -> Path:
    checkout = workdir / "checkout"
    checkout.mkdir(parents=True)
    commands = [
        ["git", "init", "-q", str(checkout)],
        ["git", "-C", str(checkout), "remote", "add", "origin", entry["repo"]],
        ["git", "-C", str(checkout), "fetch", "-q", "--depth", "1", "origin", entry["rev"]],
        ["git", "-C", str(checkout), "checkout", "-q", "FETCH_HEAD"],
    ]
    for command in commands:
        result = subprocess.run(command, capture_output=True, text=True, check=False)
        if result.returncode != 0:
            raise SubmissionError(f"{name}: {' '.join(command)} failed: {result.stderr.strip()}")
    root = checkout / entry["directory"] if entry.get("directory") else checkout
    if not root.is_dir():
        raise SubmissionError(f"{name}: directory {entry.get('directory')!r} does not exist at {entry['rev']}")
    return root


def compile_grammar(name: str, entry: dict[str, Any], root: Path, workdir: Path) -> tuple[Path, int]:
    parser_c = root / "src" / "parser.c"
    if not parser_c.is_file():
        raise SubmissionError(f"{name}: src/parser.c is missing; a submission must commit generated parser sources")
    text = parser_c.read_text(encoding="utf-8", errors="replace")[:4096]
    match = re.search(r"^#define\s+LANGUAGE_VERSION\s+(\d+)", text, re.MULTILINE)
    if match is None:
        raise SubmissionError(f"{name}: src/parser.c declares no LANGUAGE_VERSION")
    abi = int(match.group(1))
    if abi not in ABI_RANGE:
        raise SubmissionError(
            f"{name}: parser ABI {abi} is outside the runtime range {ABI_RANGE.start}..={ABI_RANGE.stop - 1}"
        )

    scanner_c = root / "src" / "scanner.c"
    scanner_cc = root / "src" / "scanner.cc"
    if scanner_c.is_file() and scanner_cc.is_file():
        raise SubmissionError(f"{name}: both scanner.c and scanner.cc exist; only one scanner is allowed")

    c_symbol = entry.get("c_symbol") or name
    output = workdir / "lib"
    output.mkdir()
    if platform.system() == "Darwin":
        prefix, extension = "lib", "dylib"
    elif platform.system() == "Windows":
        prefix, extension = "", "dll"
    else:
        prefix, extension = "lib", "so"
    library = output / f"{prefix}tree_sitter_{c_symbol}.{extension}"

    compiler = os.environ.get("CC", "cc")
    command = [compiler, "-shared", "-fPIC", "-O1", "-I", str(root / "src"), "-o", str(library), str(parser_c)]
    if scanner_c.is_file():
        command.append(str(scanner_c))
    elif scanner_cc.is_file():
        command = [os.environ.get("CXX", "c++"), *command[1:]]
        command.insert(len(command) - 1, str(scanner_cc))
    result = subprocess.run(
        command,
        capture_output=True,
        text=True,
        check=False,
        env=_credential_free_environment(),
    )
    if result.returncode != 0:
        raise SubmissionError(f"{name}: compiling the grammar failed: {result.stderr.strip()}")
    return library, abi


def check_license(name: str, entry: dict[str, Any]) -> dict[str, Any]:
    try:
        result = notices.resolve_language(name, entry, None)
    except notices.NoticesError as error:
        raise SubmissionError(f"{name}: license resolution failed: {error}") from error
    if result.error is not None:
        raise SubmissionError(f"{name}: license resolution failed: {result.error}")
    assert result.entry is not None
    spdx = result.entry["spdx"]
    if licenses.classify_license(spdx) != "permissive":
        raise SubmissionError(f"{name}: license {spdx!r} is not redistributable")
    if not result.texts:
        raise SubmissionError(f"{name}: the pinned source has no license text to redistribute")
    return {
        "spdx": spdx,
        "resolution": result.entry["resolution"],
        "files": [item["path"] for item in result.entry["license_files"]],
    }


def check_notices(head_root: Path) -> None:
    """Validate the regenerated notices record offline, including its manifest digest."""
    result = subprocess.run(
        [sys.executable, str(ROOT / "scripts/build_grammar_notices.py"), "--check", "--root", str(head_root)],
        cwd=ROOT,
        env=_credential_free_environment(),
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise SubmissionError(
            "the regenerated grammar notices failed their check; "
            f"run `python scripts/build_grammar_notices.py --update`: {result.stderr.strip()}"
        )


def check_queries(root: Path) -> list[str]:
    queries = root / "queries"
    if not (queries / "highlights.scm").is_file():
        raise SubmissionError("queries/highlights.scm is required")
    return sorted(path.name for path in queries.glob("*.scm"))


def _credential_free_environment() -> dict[str, str]:
    """Drop the read-only GitHub token before any submitted code is loaded.

    The verifier authenticates its license fetch with ``GH_TOKEN``. `ts-pack-xtask smoke`
    loads and calls the submitted grammar in a child process, so that child must not
    inherit the token even though it is read-only.
    """
    return {key: value for key, value in os.environ.items() if key not in {"GH_TOKEN", "GITHUB_TOKEN"}}


def run_xtask(*arguments: str) -> str:
    result = subprocess.run(
        ["cargo", "run", "-q", "-p", "ts-pack-xtask", "--", *arguments],
        cwd=ROOT,
        env=_credential_free_environment(),
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise SubmissionError(f"ts-pack-xtask {' '.join(arguments)} failed: {result.stderr.strip()}")
    return result.stdout


def hashes(name: str, root: Path) -> dict[str, str]:
    output = run_xtask("hash", "--directory", str(root), "--language", name)
    return json.loads(output)


def smoke(symbol: str, library: Path, fixture: Path) -> str:
    return run_xtask(
        "smoke",
        "--library",
        str(library),
        "--symbol",
        f"tree_sitter_{symbol}",
        "--fixture",
        str(fixture),
    ).strip()


def verify(base: str, head_root: Path = ROOT) -> dict[str, Any]:
    name, entry, fixture = added_language(base, head_root)
    validate_entry(name, entry, head_root)

    fixture_suffix = fixture.suffix.lstrip(".")
    if fixture_suffix not in entry["extensions"]:
        raise SubmissionError(
            f"smoke fixture {fixture.name} has extension '{fixture_suffix}', "
            f"which is not declared in extensions {entry['extensions']}"
        )

    with tempfile.TemporaryDirectory(prefix=f"tslp-submission-{name}-") as temporary:
        workdir = Path(temporary)
        grammar_root = fetch_grammar(name, entry, workdir)
        license_report = check_license(name, entry)
        check_notices(head_root)
        queries = check_queries(grammar_root)
        library, abi = compile_grammar(name, entry, grammar_root, workdir)
        source_hashes = hashes(name, grammar_root)
        smoke_report = smoke(entry.get("c_symbol") or name, library, fixture)

    return {
        "language": name,
        "repo": entry["repo"],
        "rev": entry["rev"],
        "directory": entry.get("directory"),
        "abi": abi,
        "license": license_report,
        "queries": queries,
        "hashes": source_hashes,
        "smoke": smoke_report,
        "fixture": str(fixture.relative_to(head_root)),
    }


def markdown(report: dict[str, Any]) -> str:
    license_report = report["license"]
    hashes_report = report["hashes"]
    return "\n".join(
        [
            f"## Grammar submission: `{report['language']}`",
            "",
            "| Check | Result |",
            "| --- | --- |",
            f"| Repository | `{report['repo']}` at `{report['rev']}` |",
            f"| License | `{license_report['spdx']}` ({license_report['resolution']}: {', '.join(license_report['files'])}) |",
            f"| ABI | {report['abi']} |",
            f"| Queries | {', '.join(report['queries'])} |",
            f"| Source hash | `{hashes_report['source_hash']}` |",
            f"| Query hash | `{hashes_report['queries_hash']}` |",
            f"| Smoke | {report['smoke']} |",
            "",
            f"Fixture: `{report['fixture']}`",
            "",
        ]
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--base", required=True, help="base commit SHA the pull request targets")
    parser.add_argument(
        "--head-root",
        type=Path,
        default=ROOT,
        help="checkout of the pull request head (default: this checkout)",
    )
    parser.add_argument("--report", type=Path, help="write the machine-readable report here")
    args = parser.parse_args(argv)
    head_root = args.head_root.resolve()

    try:
        if not head_root.is_dir():
            raise SubmissionError(f"--head-root {head_root} is not a directory")
        report = verify(args.base, head_root)
    except SubmissionError as error:
        message = f"## Grammar submission: rejected\n\n{error}\n"
        print(message)
        summary = os.environ.get("GITHUB_STEP_SUMMARY")
        if summary:
            Path(summary).write_text(message, encoding="utf-8")
        return 1

    rendered = markdown(report)
    print(rendered)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        Path(summary).write_text(rendered, encoding="utf-8")
    if args.report:
        args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
