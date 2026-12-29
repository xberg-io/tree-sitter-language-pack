"""Clone, generate and vendor the pinned upstream tree-sitter grammars.

Trust model — read before running this against a grammar entry you have not reviewed.

Every `rev` in `sources/language_definitions.json` is validated as a full 40-hex commit SHA
against an allowlist of `github.com`/`gitlab.com`/`codeberg.org`/`git.sr.ht` (`_vendor_sources.validate_rev` and
`validate_repo_url`), enforced both at load time and again in `clone_repository`. That makes a
refresh *reproducible*: the same pins fetch the same bytes. It does not make it *safe*. A commit
pinned by SHA can contain anything, and pinning is not review.

For entries with `generate: true`, `tree-sitter generate` evaluates the upstream repository's
`grammar.js` as JavaScript under Node, with the full privileges of whoever ran this script, and
that `grammar.js` may `require()` anything present in `node_modules`. `--ignore-scripts` on the
npm step blocks install-time lifecycle scripts, which is a different and narrower vector; it does
not constrain `grammar.js` itself.

The highest-privilege context this runs in is therefore a maintainer's own machine during a pin
bump — CI jobs that invoke this script hold only `contents: read` and reference no secrets. Treat
adding or bumping a grammar as running that project's build tooling, because that is what it is:
review the diff of `grammar.js` and any new dependency, or run the refresh in a disposable
sandbox.
"""

import asyncio
import hashlib
import os
import platform
import re
import signal
import sys
from contextlib import suppress
from functools import partial
from json import dumps, loads
from pathlib import Path
from shutil import copyfile, copytree, move, rmtree, which
from typing import NotRequired, TypedDict

from _vendor_lfs import (
    LFS_FALLBACK_URL,
    _download_lfs_fallback_bundle,
    _extract_lfs_objects,
    _find_lfs_pointers,
    _write_verified_lfs_object,
)
from _vendor_licenses import has_license_file, retain_licenses
from _vendor_queries import (
    QUERY_TYPES,
    _collect_query_candidates,
    _has_own_queries_dir,
    _scoped_query_subdirs,
    _select_best_query,
)
from _vendor_sources import (
    validate_branch,
    validate_language_definitions,
    validate_repo_url,
    validate_rev,
)

try:
    from anyio import Path as AsyncPath
    from anyio import run_process
    from anyio.to_thread import run_sync
    from git import GitCommandError, Repo
except ModuleNotFoundError as error:
    # ~keep build.rs falls back to a bare `python3` after `uv run` fails. A traceback there reads as
    # ~keep the cause of the failure, when the cause is whatever stopped the `uv run` above it.
    raise SystemExit(
        f"{sys.executable} lacks this script's dependencies ({error}); run it with `uv run scripts/clone_vendors.py`"
    ) from None

_project_root = Path(__file__).parent.parent

# ~keep The repository-location subset of `git rev-parse --local-env-vars` (the GIT_CONFIG*
# ones are left alone so injected config such as auth or insteadOf survives). A git hook
# exports these for the committing repo; inherited by vendor clones they redirect every `git`
# call there, so the pre-commit hook's build overwrote the committing repo's index.
_REPO_LOCAL_GIT_ENV = (
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
)


def _abort_stalled_transfers() -> None:
    """Make git give up on a silent HTTP transfer, so the clone retry can run."""
    # ~keep git has no transfer timeout of its own: one stalled clone held a job until its 30 minute limit.
    os.environ.setdefault("GIT_HTTP_LOW_SPEED_LIMIT", "1000")
    os.environ.setdefault("GIT_HTTP_LOW_SPEED_TIME", "120")


def _scrub_repo_local_git_env() -> None:
    for name in _REPO_LOCAL_GIT_ENV:
        os.environ.pop(name, None)


vendor_directory = Path(os.environ.get("TSLP_VENDOR_DIR", _project_root / "vendor"))
parsers_directory = Path(os.environ.get("TSLP_CACHE_DIR", _project_root / "parsers"))

CLONE_CONCURRENCY = int(os.environ.get("TSLP_CLONE_CONCURRENCY", "16"))
GENERATE_CONCURRENCY = int(os.environ.get("TSLP_GENERATE_CONCURRENCY", "3"))

LANGUAGES_FILTER = set(os.environ.get("TSLP_LANGUAGES", "").split(",")) if os.environ.get("TSLP_LANGUAGES") else set()
GENERATE_TIMEOUT = int(os.environ.get("TSLP_GENERATE_TIMEOUT", "480"))
GENERATE_STDERR_BYTES = 8192
# ~keep The ABI `tree-sitter generate` targets when an entry sets no `abi_version` (ADR 0020).
DEFAULT_ABI_VERSION = 15
MIN_COMPATIBLE_ABI = int(os.environ.get("TSLP_MIN_COMPATIBLE_ABI", "13"))
# ~keep Ceiling on what the vendored `tree-sitter` crate can *load*, independent of any
# grammar's requested generation target (`abi_version`, which defaults to DEFAULT_ABI_VERSION). Grammars
# exempted from regeneration ship whatever ABI upstream already committed, not a
# regenerated one, so their compatibility bound is the runtime's load ceiling, not the
# generation target. 15 matches tree-sitter 0.26's supported LANGUAGE_VERSION range.
MAX_COMPATIBLE_ABI = int(os.environ.get("TSLP_MAX_COMPATIBLE_ABI", "15"))
ABI_EXEMPT_PARSER_BYTES = int(os.environ.get("TSLP_ABI_EXEMPT_PARSER_BYTES", str(24 * 1024 * 1024)))

CACHE_MANIFEST_FILE = parsers_directory / ".cache_manifest.json"
ATTRIBUTIONS_FILE = "ATTRIBUTIONS.md"

SHARD_INDEX = int(os.environ.get("TSLP_SHARD_INDEX", "0"))
SHARD_COUNT = int(os.environ.get("TSLP_SHARD_COUNT", "1"))

BUILD_OUTPUT_SUFFIXES = (".o", ".obj", ".a", ".lib", ".so", ".dylib", ".dll")
"""Compiled objects and libraries some upstream grammars commit next to their sources."""

COMMON_RE_PATTERN = re.compile(r"\.\.[/\\](?:\.\.[/\\])*common[/\\]")

RELATIVE_INCLUDE = re.compile(r'^[ \t]*#[ \t]*include[ \t]+"(\.\.?/[^"]+)"', re.MULTILINE)
C_SOURCE_SUFFIXES = (".c", ".cc", ".cpp", ".h", ".hpp")

SHARED_SOURCE_INCLUDE = re.compile(r'(#include\s+")\.\./\.\./src/')
"""An include that reaches from a dialect's ``src`` into the ``src`` at the repository root."""

_lfs_bundle_lock = asyncio.Lock()


def _no_cache() -> bool:
    """Check if caching is disabled via environment variable."""
    val = os.environ.get("TSLP_NO_CACHE", "").lower()
    return val in ("1", "true", "yes")


class LanguageDict(TypedDict):
    """Language configuration for tree-sitter repositories."""

    repo: NotRequired[str]
    rev: NotRequired[str]
    local: NotRequired[str]
    branch: NotRequired[str]
    directory: NotRequired[str]
    generate: NotRequired[bool]
    force_generate: NotRequired[bool]
    query_dependencies: NotRequired[bool]
    rewrite_targets: NotRequired[bool]
    abi_version: NotRequired[int]


def _load_cache_manifest() -> dict[str, str]:
    """Load the cache manifest mapping language names to their cached revisions.

    Returns an empty dict if no manifest exists or caching is disabled.
    """
    if _no_cache():
        return {}

    if CACHE_MANIFEST_FILE.exists():
        try:
            return loads(CACHE_MANIFEST_FILE.read_text())
        except (ValueError, OSError):
            return {}
    return {}


def _save_cache_manifest(manifest: dict[str, str]) -> None:
    """Persist the cache manifest to disk."""
    CACHE_MANIFEST_FILE.parent.mkdir(parents=True, exist_ok=True)
    CACHE_MANIFEST_FILE.write_text(dumps(manifest, indent=2, sort_keys=True) + "\n")


def _vendoring_scripts_hash() -> str:
    """Hash the scripts that decide what a vendored grammar contains."""
    scripts = Path(__file__).resolve().parent
    digest = hashlib.sha256()
    for path in sorted([scripts / "clone_vendors.py", *scripts.glob("_vendor_*.py")]):
        digest.update(path.read_bytes())
    return digest.hexdigest()


def _language_cache_key(language_definition: LanguageDict) -> str:
    """Produce a deterministic cache key for a language definition.

    Includes repo URL, rev, local path, branch, directory, generate flag, and
    ABI version so that any configuration change invalidates the cache entry.
    For local grammars (no upstream rev), the grammar source content is hashed
    so that editing the in-repo grammar invalidates the cache.
    """
    local = language_definition.get("local", "")
    parts = [
        language_definition.get("repo", ""),
        language_definition.get("rev", ""),
        local,
        language_definition.get("branch", ""),
        language_definition.get("directory", ""),
        str(language_definition.get("generate", False)),
        str(language_definition.get("abi_version", DEFAULT_ABI_VERSION)),
        _local_grammar_content_hash(local) if local else "",
        _vendoring_scripts_hash(),
    ]
    if language_definition.get("force_generate", False):
        parts.append("force_generate")
    if language_definition.get("query_dependencies", False):
        parts.append("query_dependencies")
    return hashlib.sha256("|".join(parts).encode()).hexdigest()[:16]


def _local_grammar_content_hash(local: str) -> str:
    """Hash the source files of an in-repo grammar so edits invalidate the cache.

    Hashes every tracked source file under the local grammar directory except
    the generated ``src/`` tree, which is reproduced from ``grammar.js`` anyway.
    """
    grammar_dir = (_project_root / local).resolve()
    hasher = hashlib.sha256()
    for path in sorted(grammar_dir.rglob("*")):
        if not path.is_file() or "src" in path.relative_to(grammar_dir).parts:
            continue
        hasher.update(path.relative_to(grammar_dir).as_posix().encode())
        hasher.update(path.read_bytes())
    return hasher.hexdigest()[:16]


def _is_language_cached(language_name: str, language_definition: LanguageDict, manifest: dict[str, str]) -> bool:
    """Check whether a language's parser files are already cached and up-to-date."""
    if _no_cache():
        return False

    cached_key = manifest.get(language_name)
    if not cached_key:
        return False

    expected_key = _language_cache_key(language_definition)
    if cached_key != expected_key:
        return False

    target_dir = parsers_directory / language_name
    local = language_definition.get("local")
    target_attribution = target_dir / ATTRIBUTIONS_FILE
    if local:
        attribution = _project_root / local / ATTRIBUTIONS_FILE
        if attribution.is_file() and not (
            target_attribution.is_file() and target_attribution.read_bytes() == attribution.read_bytes()
        ):
            return False

    parser_dir = target_dir / "src"
    return parser_dir.exists() and any(parser_dir.iterdir()) and has_license_file(target_dir)


def get_language_definitions() -> tuple[dict[str, LanguageDict], list[str]]:
    """Get the language definitions.

    If TSLP_LANGUAGES is set, only return definitions for those languages.
    """
    print("Loading language definitions")
    language_definitions: dict[str, LanguageDict] = loads(
        (_project_root / "sources" / "language_definitions.json").read_text()
    )
    validate_language_definitions(language_definitions)

    language_names = list(language_definitions.keys())

    if LANGUAGES_FILTER:
        language_names = [name for name in language_names if name in LANGUAGES_FILTER]
        if not language_names:
            print(f"WARNING: TSLP_LANGUAGES={os.environ.get('TSLP_LANGUAGES')} matched no languages")

    return language_definitions, language_names


def _apply_shard(language_names: list[str]) -> list[str]:
    """Return the subset of language names assigned to this shard.

    Partitioning is deterministic: names are sorted, then a strided slice
    ``sorted_names[SHARD_INDEX::SHARD_COUNT]`` is taken. The union of all shards
    equals the full set and shards are pairwise disjoint.

    Raises:
        ValueError: If the shard configuration is invalid.
    """
    if SHARD_COUNT < 1:
        raise ValueError(f"TSLP_SHARD_COUNT must be >= 1, got {SHARD_COUNT}")
    if not 0 <= SHARD_INDEX < SHARD_COUNT:
        raise ValueError(f"TSLP_SHARD_INDEX must be in [0, {SHARD_COUNT}), got {SHARD_INDEX}")
    if SHARD_COUNT == 1:
        return language_names
    shard = sorted(language_names)[SHARD_INDEX::SHARD_COUNT]
    print(f"Shard {SHARD_INDEX + 1}/{SHARD_COUNT}: {len(shard)} of {len(language_names)} language(s)")
    return shard


def _is_transient_git_error(error_str: str) -> bool:
    """Check if a git error looks transient and retryable."""
    transient_patterns = [
        r"Connection reset",
        r"early EOF",
        r"RPC failed",
        r"sideband",
        r"invalid index-pack",
        r"exit code\(128\)",
    ]
    return any(re.search(pattern, error_str, re.IGNORECASE) for pattern in transient_patterns)


def _is_lfs_smudge_error(error_str: str) -> bool:
    """Check if a git error came from Git LFS failing to fetch object content.

    Matches the smudge/transfer signatures rather than any one upstream reason: an exhausted
    LFS budget, a rate limit and a plain outage all reach git through the same failing smudge
    filter and differ only in the message the server returned. ~keep

    Args:
        error_str: The stringified git error.

    Returns:
        True if the failure is an LFS content download failure.
    """
    lfs_patterns = [
        r"smudge filter",
        r"smudge error",
        r"git-lfs",
        r"error downloading object",
        r"batch response",
    ]
    return any(re.search(pattern, error_str, re.IGNORECASE) for pattern in lfs_patterns)


async def _hydrate_lfs_pointers(clone_target: Path, language_name: str) -> None:
    """Replace the LFS pointer files in a checkout with verified object content.

    Args:
        clone_target: The checkout made with ``GIT_LFS_SKIP_SMUDGE=1``.
        language_name: The grammar being restored.

    Raises:
        RuntimeError: If the fallback bundle holds no object matching a pointer's oid.
    """
    pointers = await run_sync(_find_lfs_pointers, clone_target)
    if not pointers:
        print(f"[clone_vendors] {language_name}: no LFS pointer files in the checkout", flush=True)
        return

    wanted = dict(pointers.values())
    print(f"[clone_vendors] {language_name}: recovering {len(pointers)} LFS object(s)", flush=True)
    async with _lfs_bundle_lock:
        archive = await run_sync(_download_lfs_fallback_bundle)
    objects = await run_sync(partial(_extract_lfs_objects, archive, wanted))

    for path, (oid, size) in pointers.items():
        content = objects.get(oid)
        if content is None:
            raise RuntimeError(
                f"{language_name}: the LFS fallback bundle {LFS_FALLBACK_URL} contains no object "
                f"with sha256 {oid} ({size} bytes) for {path.relative_to(clone_target)} — refusing "
                "to continue with a pointer file standing in for the real content"
            )
        await run_sync(partial(_write_verified_lfs_object, path, content, oid, size, language_name))


async def _checkout_rev(repo: Repo, rev: str, language_name: str) -> None:
    """Check out a pinned revision, fetching it by id when no branch or tag still reaches it.

    Upstream force-pushes leave a pinned commit outside every ref (tree-sitter-abl, 2026-11-03),
    so a full clone does not carry it and a plain checkout fails; GitHub still serves it by id.

    Args:
        repo: The fresh clone.
        rev: The pinned revision.
        language_name: The grammar being cloned.

    Raises:
        GitCommandError: If the revision cannot be fetched or checked out.
    """
    try:
        await run_sync(lambda: repo.git.checkout(rev))
    except GitCommandError:
        print(f"[clone_vendors] {language_name}: {rev} is on no upstream ref; fetching it by id", flush=True)
        await run_sync(lambda: repo.git.fetch("origin", rev))
        await run_sync(lambda: repo.git.checkout(rev))


def _fetch_rev(repo_url: str, rev: str, clone_target: Path) -> Repo:
    """Check out one pinned revision without the repository's history.

    Fetching by id also reaches a commit that a force-push left outside every ref.
    """
    repo = Repo.init(clone_target)
    repo.git.remote("add", "origin", repo_url)
    repo.git.fetch("--depth", "1", "origin", rev)
    repo.git.checkout(rev)
    return repo


async def _clone_with_lfs_fallback(
    clone_kwargs: dict[str, object],
    rev: str | None,
    language_name: str,
    clone_target: Path,
) -> None:
    """Re-clone with LFS smudging disabled and restore the object content ourselves.

    Args:
        clone_kwargs: The ``Repo.clone_from`` keyword arguments the failed attempt used.
        rev: The revision to check out, if the definition pins one.
        language_name: The grammar being cloned.
        clone_target: The working-tree path of the clone.

    Raises:
        RuntimeError: If the pointer-only clone fails, or an object cannot be recovered.
    """
    if clone_target.exists():
        await run_sync(rmtree, clone_target)

    skip_smudge = {"GIT_LFS_SKIP_SMUDGE": "1"}
    try:
        repo = await run_sync(partial(Repo.clone_from, env=skip_smudge, **clone_kwargs))  # type: ignore[arg-type]
        repo.git.update_environment(**skip_smudge)
        if rev:
            await _checkout_rev(repo, rev, language_name)
    except Exception as e:
        raise RuntimeError(f"failed to clone {language_name} with LFS smudging disabled: {e}") from e

    await _hydrate_lfs_pointers(clone_target, language_name)


async def clone_repository(repo_url: str, branch: str | None, language_name: str, rev: str | None = None) -> None:
    """Clone a repository with retry on transient network errors.

    A clone that fails because Git LFS could not supply object content falls back to a
    pointer-only clone plus content-addressed recovery — see ``_clone_with_lfs_fallback``.
    Nothing about the successful path changes.

    Args:
        repo_url: The repository URL.
        branch: The branch to clone.
        language_name: The name of the repository.
        rev: The revision to check out.  If passed, only that revision is fetched.

    Raises:
        InvalidLanguageSourceError: If the URL, branch or revision is not allowlisted.
        RuntimeError: If cloning fails

    Returns:
        Repo: The cloned repository.
    """
    # ~keep Re-validate at the boundary: these three values are handed to git verbatim,
    # and git parses a leading '-' as an option rather than as a URL/ref.
    validate_repo_url(language_name, repo_url)
    if branch is not None:
        validate_branch(language_name, branch)
    if rev is not None:
        validate_rev(language_name, rev)

    print(f"Cloning {repo_url}")
    clone_target = vendor_directory / language_name

    if clone_target.exists():
        await run_sync(rmtree, clone_target)

    kwargs: dict[str, object] = {"url": repo_url, "to_path": clone_target}
    if branch:
        kwargs["branch"] = branch
    if not rev:
        kwargs["depth"] = 1

    backoff_delays = [2, 4, 8, 16]
    max_attempts = len(backoff_delays) + 1

    for attempt in range(max_attempts):
        try:
            if rev:
                await run_sync(_fetch_rev, repo_url, rev, clone_target)
                print(f"Cloned {repo_url} successfully")
                print(f"Checked out {rev}")
            else:
                await run_sync(partial(Repo.clone_from, **kwargs))  # type: ignore[arg-type]
                print(f"Cloned {repo_url} successfully")
            return
        except Exception as e:  # noqa: PERF203
            error_str = str(e)
            # ~keep An LFS smudge failure is not transient — the object is unavailable to
            # ~keep everyone until upstream fixes their account — so recover instead of
            # ~keep retrying. It has to be tested before the transient check, which its
            # ~keep `exit code(128)` would otherwise match and burn two more full clones on.
            if _is_lfs_smudge_error(error_str):
                print(
                    f"[clone_vendors] {language_name}: Git LFS could not supply object content "
                    f"({e}); re-cloning with pointer files and restoring from the fallback bundle",
                    flush=True,
                )
                await _clone_with_lfs_fallback(kwargs, rev, language_name, clone_target)
                return
            if _is_transient_git_error(error_str) and attempt < max_attempts - 1:
                delay = backoff_delays[attempt]
                print(
                    f"[clone_vendors] retry {attempt + 1}/{max_attempts} for {repo_url} after error: {e}",
                    flush=True,
                )
                await asyncio.sleep(delay)
                if clone_target.exists():
                    await run_sync(rmtree, clone_target)
            else:
                raise RuntimeError(f"failed to clone repo {repo_url} error: {e}") from e


def _committed_parser_abi(target_dir: Path) -> int | None:
    """Read the `LANGUAGE_VERSION` (ABI) from a grammar's committed src/parser.c.

    Args:
        target_dir: The grammar directory containing `src/parser.c`.

    Returns:
        The ABI version, or None if the file is absent or has no version marker.
    """
    parser_c = target_dir / "src" / "parser.c"
    try:
        head = parser_c.read_text(encoding="utf-8", errors="replace")[:4000]
    except OSError:
        return None
    match = re.search(r"LANGUAGE_VERSION\s+(\d+)", head)
    return int(match.group(1)) if match else None


def _should_regenerate(language_name: str, directory: str | None, *, force: bool = False) -> bool:
    """Whether a `generate: true` grammar should actually be regenerated.

    Monster grammars whose freshly-cloned parser.c exceeds ABI_EXEMPT_PARSER_BYTES are
    exempt: regenerating them needs infeasible RAM/time on CI, so they ship that
    parser.c as-is — but only when its own committed ABI still falls within
    `[MIN_COMPATIBLE_ABI, MAX_COMPATIBLE_ABI]`, the range the vendored `tree-sitter`
    crate can actually load. A grammar bump can land a new upstream rev whose
    parser.c both crosses the size threshold AND carries an ABI the runtime cannot
    load, in the same change; without this check the size branch alone decided the
    outcome and shipped that unloadable parser.c unregenerated and unvalidated —
    silently mixing ABI versions into the pack, so the bump would appear to succeed
    while producing a broken or stale parser. Raise instead of exempting so the bump
    fails loudly and needs a human, the same contract `handle_generate`'s timeout
    fallback already enforces for its own ABI check. ~keep

    Args:
        language_name: The grammar name.
        directory: Optional subdirectory within the cloned repo.
        force: Regenerate a known-stale parser even when its committed output exceeds the size limit.

    Returns:
        True to regenerate, False to keep the already-cloned parser.c.

    Raises:
        RuntimeError: The parser.c is too large to regenerate and its own ABI falls
            outside the range the runtime can load, so neither path can produce a
            valid parser.
    """
    if force or ABI_EXEMPT_PARSER_BYTES <= 0:
        return True
    target_dir = (
        (vendor_directory / language_name / directory).resolve()
        if directory
        else (vendor_directory / language_name).resolve()
    )
    try:
        size = (target_dir / "src" / "parser.c").stat().st_size
    except OSError:
        return True
    if size <= ABI_EXEMPT_PARSER_BYTES:
        return True

    abi = _committed_parser_abi(target_dir)
    if abi is None or not (MIN_COMPATIBLE_ABI <= abi <= MAX_COMPATIBLE_ABI):
        raise RuntimeError(
            f"{language_name}: parser.c is {size / 1_000_000:.0f} MB — too large to regenerate "
            f"on standard runners — and its own ABI ({abi}) is outside the range "
            f"[{MIN_COMPATIBLE_ABI}, {MAX_COMPATIBLE_ABI}] the runtime can load, so it cannot ship "
            "as-is either. Raise TSLP_ABI_EXEMPT_PARSER_BYTES to force regeneration, or pin this "
            "grammar to a revision whose committed parser.c is within the loadable ABI range."
        )
    print(
        f"Skipping regeneration of {language_name}: committed parser.c is "
        f"{size / 1_000_000:.0f} MB (ABI {abi}) — too large to regenerate on standard runners; "
        "shipping committed parser.c as-is.",
        flush=True,
    )
    return False


async def _resolve_tree_sitter_cli() -> Path:
    try:
        result = await run_process(["mise", "which", "tree-sitter"], cwd=str(_project_root), check=False)
    except OSError as exc:
        raise RuntimeError("cannot resolve canonical tree-sitter; run mise install tree-sitter in the project") from exc
    lines = result.stdout.decode().strip().splitlines()
    if result.returncode or len(lines) != 1:
        raise RuntimeError("cannot resolve canonical tree-sitter; run mise install tree-sitter in the project")
    path = Path(lines[0])
    if not path.is_absolute() or not path.is_file() or not os.access(path, os.X_OK):
        raise RuntimeError("canonical tree-sitter resolution must name an absolute executable file")
    return path.resolve()


async def _generation_stderr_tail(stream: asyncio.StreamReader) -> bytes:
    tail = b""
    while chunk := await stream.read(GENERATE_STDERR_BYTES):
        tail = (tail + chunk)[-GENERATE_STDERR_BYTES:]
    return tail


async def _wait_generation(proc: asyncio.subprocess.Process, stderr_task: asyncio.Task[bytes]) -> tuple[int, bytes]:
    return await proc.wait(), await stderr_task


def _generation_failed(returncode: int, cwd: str, stderr: bytes | None) -> None:
    diagnostic = (stderr or b"")[-GENERATE_STDERR_BYTES:].decode(errors="replace").strip()
    raise RuntimeError(f"grammar generation exited with status {returncode} in {cwd}: {diagnostic or '(no stderr)'}")


async def _run_generate_with_timeout(cmd: list[str], cwd: str) -> None:
    """Run `tree-sitter generate`, hard-killing its process group on timeout.

    Monster grammars (notably lean, whose committed parser.c is ~44 MB) make the
    parse-table build thrash for many minutes and balloon past runner RAM. The
    previous ``anyio.run_process`` + ``asyncio.wait_for`` combo raised
    ``TimeoutError`` but left the generate subprocess alive: it kept eating memory
    as an orphan while the next grammar started, defeating
    ``GENERATE_CONCURRENCY=1`` and OOM-killing the runner (exit 143). Own the
    process group so the timeout reaps every child before we fall back to the
    committed parser.c.

    Args:
        cmd: The ``tree-sitter generate`` command to run.
        cwd: Working directory for the generate.

    Raises:
        TimeoutError: If generation exceeds ``GENERATE_TIMEOUT`` seconds.
    """
    if platform.system() == "Windows":
        run = run_process(cmd, cwd=cwd, check=False)
        if GENERATE_TIMEOUT > 0:
            result = await asyncio.wait_for(run, timeout=GENERATE_TIMEOUT)
        else:
            result = await run
        if result.returncode != 0:
            _generation_failed(result.returncode, cwd, result.stderr)
        return

    proc = await asyncio.create_subprocess_exec(
        *cmd,
        cwd=cwd,
        stdout=asyncio.subprocess.DEVNULL,
        stderr=asyncio.subprocess.PIPE,
        start_new_session=True,
    )
    # ~keep The session leader may be reaped while a descendant still holds stderr open.
    process_group = proc.pid
    stderr_task = asyncio.create_task(_generation_stderr_tail(proc.stderr))
    try:
        wait = _wait_generation(proc, stderr_task)
        if GENERATE_TIMEOUT > 0:
            returncode, stderr = await asyncio.wait_for(wait, timeout=GENERATE_TIMEOUT)
        else:
            returncode, stderr = await wait
    except (TimeoutError, asyncio.CancelledError):
        with suppress(ProcessLookupError):
            os.killpg(process_group, signal.SIGKILL)
        with suppress(ProcessLookupError):
            await proc.wait()
        raise
    finally:
        if not stderr_task.done():
            stderr_task.cancel()
    if returncode != 0:
        _generation_failed(returncode, cwd, stderr)


def _tree_sitter_manifest_lacks_metadata(target_dir: Path) -> bool:
    """Whether a grammar's `tree-sitter.json` fails the pinned CLI's schema.

    The 0.27 CLI rejects a `tree-sitter.json` with no top-level `metadata` object, which older
    grammars and several Codeberg/Sourcehut projects still ship. Without the manifest the CLI
    falls back to `grammar.js`, so the file is set aside for the duration of `generate` and
    restored afterwards: the cloned tree stays byte-identical and only the parser is kept.
    """
    manifest = target_dir / "tree-sitter.json"
    if not manifest.is_file():
        return False
    try:
        data = loads(manifest.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return True
    return not isinstance(data, dict) or "metadata" not in data


async def _npm_install_for_generate(language_name: str, npm_root: Path) -> None:
    """Install a grammar's npm dependencies, without running their install scripts.

    `npm ci` installs exactly the committed lock file; `npm install` re-resolves semver
    ranges, so the same pinned grammar rev could pull different transitive dependencies on
    different days. Fall back only when upstream ships no lock file, where `ci` refuses to
    run at all.
    """
    if not which("npm") or not (npm_root / "package.json").exists():
        return
    npm_subcommand = "ci" if (npm_root / "package-lock.json").exists() else "install"
    npm_args = [npm_subcommand, "--no-audit", "--no-fund", "--ignore-scripts"]
    npm_cmd = ["cmd", "/c", "npm", *npm_args] if platform.system() == "Windows" else ["npm", *npm_args]
    try:
        await run_process(npm_cmd, cwd=str(npm_root), check=False)
    except Exception as e:
        print(f"npm install for {language_name} failed (continuing): {e}")


async def handle_generate(
    language_name: str,
    directory: str | None,
    abi_version: int,
    generate_semaphore: asyncio.Semaphore,
    tree_sitter_cli: Path,
    *,
    force: bool = False,
) -> None:
    """Handle the generation of a language.

    Args:
        language_name: The name of the language.
        directory: The directory to generate the language in.
        abi_version: The ABI version to use.
        generate_semaphore: Caps concurrent generation to bound peak memory.
        force: Refuse the committed-parser fallback if regeneration times out.

    Raises:
        RuntimeError: if generate fails.
    """
    target_dir = (
        (vendor_directory / language_name / directory).resolve()
        if directory
        else (vendor_directory / language_name).resolve()
    )

    async with generate_semaphore:
        print(f"Generating {language_name} using tree-sitter-cli")
        await _npm_install_for_generate(language_name, vendor_directory / language_name)

        if platform.system() == "Windows":
            cmd = ["cmd", "/c", str(tree_sitter_cli), "generate", "--abi", str(abi_version)]
        else:
            cmd = [str(tree_sitter_cli), "generate", "--abi", str(abi_version)]

        manifest = target_dir / "tree-sitter.json"
        stashed_manifest: Path | None = None
        if _tree_sitter_manifest_lacks_metadata(target_dir):
            stashed_manifest = manifest.with_name("tree-sitter.json.tslp-stash")
            manifest.rename(stashed_manifest)

        try:
            await _run_generate_with_timeout(cmd, str(target_dir))
            print(f"Generated {language_name} parser successfully")
        except TimeoutError:
            with suppress(Exception):
                await run_process(
                    ["git", "checkout", "HEAD", "--", "."],
                    cwd=str(vendor_directory / language_name),
                    check=False,
                )
            committed_abi = _committed_parser_abi(target_dir)
            if force:
                raise RuntimeError(
                    f"tree-sitter forced regeneration for {language_name} timed out after {GENERATE_TIMEOUT}s; "
                    "refusing to use its known-stale committed parser.c"
                ) from None
            if committed_abi is not None and MIN_COMPATIBLE_ABI <= committed_abi <= abi_version:
                print(
                    f"WARNING: tree-sitter generate for {language_name} timed out after "
                    f"{GENERATE_TIMEOUT}s; using committed parser.c "
                    f"(ABI {committed_abi}, within [{MIN_COMPATIBLE_ABI}, {abi_version}])",
                    flush=True,
                )
            else:
                raise RuntimeError(
                    f"tree-sitter generate for {language_name} timed out after {GENERATE_TIMEOUT}s "
                    f"and its committed parser.c ABI ({committed_abi}) is outside the target "
                    f"[{MIN_COMPATIBLE_ABI}, {abi_version}] — cannot honor the ABI-{abi_version} "
                    f"contract. Raise TSLP_GENERATE_TIMEOUT or use a larger runner so generation completes."
                ) from None
        except Exception as e:
            raise RuntimeError(f"failed to generate {language_name} due to an exception: {e}") from e
        finally:
            if stashed_manifest is not None and stashed_manifest.exists():
                with suppress(OSError):
                    manifest.unlink()
                stashed_manifest.rename(manifest)


async def _discover_and_copy_queries(
    language_name: str,
    directory: str | None,
    vendor_repo: Path,
    target_queries_dir: Path,
) -> None:
    """Discover and copy query files from the vendor repo with priority-based selection.

    For each standard query type (highlights.scm, injections.scm, locals.scm,
    indents.scm, folds.scm, tags.scm), finds the best candidate file in the
    vendor repo and copies it to target_queries_dir.

    Args:
        language_name: The name of the language.
        directory: The subdirectory within the vendor repo (if any).
        vendor_repo: The path to the cloned vendor repository.
        target_queries_dir: The target directory to copy queries to.
    """
    all_scm_files = _collect_query_candidates(vendor_repo)
    scoped_subdirs = _scoped_query_subdirs(all_scm_files, vendor_repo)
    has_own_queries_dir = _has_own_queries_dir(all_scm_files, vendor_repo, directory)

    for query_type in QUERY_TYPES:
        candidates = all_scm_files[query_type]
        if not candidates:
            continue

        best_candidate = _select_best_query(
            candidates,
            query_type,
            language_name=language_name,
            directory=directory,
            vendor_repo=vendor_repo,
            scoped_subdirs=scoped_subdirs,
            has_own_queries_dir=has_own_queries_dir,
        )
        if best_candidate is None:
            continue

        target_file = target_queries_dir / query_type
        try:
            print(f"Copying {language_name} {query_type} from {best_candidate.relative_to(vendor_repo)}")
            await AsyncPath(target_queries_dir).mkdir(parents=True, exist_ok=True)
            await AsyncPath(target_file).write_text(await AsyncPath(best_candidate).read_text())
        except Exception as e:
            print(f"Warning: failed to copy {language_name} {query_type}: {e}")


def _remove_build_outputs(target_dir: Path) -> list[str]:
    """Delete compiled objects and libraries from a vendored grammar; return their relative paths."""
    removed = sorted(
        path for path in target_dir.rglob("*") if path.is_file() and path.suffix.lower() in BUILD_OUTPUT_SUFFIXES
    )
    for path in removed:
        path.unlink()
    return [path.relative_to(target_dir).as_posix() for path in removed]


def _check_relative_includes(language_name: str, target_dir: Path) -> None:
    """Raise when a vendored source includes a file the vendored grammar does not hold."""
    # ~keep The compiler looks beside the including file, then in the `src` and `common` include directories.
    search = (target_dir / "src", target_dir / "common")
    missing = [
        f"{path.relative_to(target_dir).as_posix()} includes {include}"
        for path in sorted(target_dir.rglob("*"))
        if path.is_file() and path.suffix in C_SOURCE_SUFFIXES
        for include in RELATIVE_INCLUDE.findall(path.read_text(errors="replace"))
        if not any(
            (directory / include).is_file() and (directory / include).resolve().is_relative_to(target_dir.resolve())
            for directory in (path.parent, *search)
        )
    ]
    if missing:
        raise RuntimeError(f"{language_name} vendors sources with unresolved includes: {'; '.join(missing)}")


def _check_symlinks(language_name: str, tree: Path) -> None:
    """Raise when a cloned grammar holds a symlink that leaves its own tree."""
    # ~keep Vendoring copies and rewrites through links, so an outbound one would read or write build-host files.
    root = tree.resolve()
    outbound = sorted(
        path.relative_to(tree).as_posix()
        for path in tree.rglob("*")
        if path.is_symlink() and not path.resolve().is_relative_to(root)
    )
    if tree.is_symlink() or outbound:
        raise RuntimeError(f"{language_name} has symlinks leaving its grammar tree: {', '.join(outbound)}")


def _merge_common(language_name: str, source: Path, target: Path) -> None:
    """Copy the repository's ``common`` into the vendored one, which may already hold shared sources."""
    if target.exists():
        # ~keep Copying onto an existing tree follows its symlinks, so upstream links could redirect the write.
        if any(path.is_symlink() for root in (source, target) for path in (root, *root.rglob("*"))):
            raise RuntimeError(f"{language_name} has symlinks in the sources to merge into common/")
        for path in source.rglob("*"):
            existing = target / path.relative_to(source)
            if path.is_file() and existing.is_file() and existing.read_bytes() != path.read_bytes():
                raise RuntimeError(f"{language_name} has two different files for common/{path.relative_to(source)}")
    copytree(source, target, dirs_exist_ok=True)


def _move_shared_sources(language_name: str, target_source_dir: Path) -> None:
    """Vendor the repository's root ``src`` as ``common`` when a dialect's sources include from it."""
    sources = list((target_source_dir / "src").glob("**/*.c"))
    if not any(SHARED_SOURCE_INCLUDE.search(file.read_text()) for file in sources):
        return
    target_common = target_source_dir / "common"
    move(vendor_directory / language_name / "src", target_common)
    for file in sources:
        relative = os.path.relpath(target_common, file.parent).replace("\\", "/")
        file.write_text(SHARED_SOURCE_INCLUDE.sub(rf"\g<1>{relative}/", file.read_text()))


async def move_src_folder(language_name: str, directory: str | None, language_definition: LanguageDict) -> None:
    """Move the src folder to the parsers directory, copy its licences and discover/copy queries.

    Args:
        language_name: The name of the language.
        directory: The directory to move the src folder from.
        language_definition: The language definition, for the licence notice fallback.

    Returns:
        None
    """
    print(f"Moving {language_name} parser files")
    await run_sync(_check_symlinks, language_name, vendor_directory / language_name)
    source_dir = (
        (vendor_directory / language_name / directory / "src").resolve()
        if directory
        else (vendor_directory / language_name / "src").resolve()
    )
    target_source_dir = (parsers_directory / language_name).resolve()
    target_src = target_source_dir / "src"
    if target_src.exists():
        await run_sync(rmtree, target_src)
    await AsyncPath(target_source_dir).mkdir(parents=True, exist_ok=True)
    await run_sync(move, source_dir, target_source_dir)
    print(f"Moved {language_name} parser files successfully")

    # ~keep Drop an earlier run's copy before the shared sources and the repository's `common` are merged into it.
    target_common = target_source_dir / "common"
    if target_common.exists():
        await run_sync(rmtree, target_common)

    if directory:
        await run_sync(_move_shared_sources, language_name, target_source_dir)

    common_source_dir = vendor_directory / language_name / "common"

    if await AsyncPath(common_source_dir).exists():
        print(f"Moving {language_name} common files")
        await run_sync(_merge_common, language_name, common_source_dir, target_common)
        print(f"Moved {language_name} common files successfully")

        for file in target_source_dir.glob("**/*.c"):
            file_contents = await AsyncPath(file).read_text()

            replacement_path = os.path.relpath(target_source_dir / "common", file.parent)

            replacement_path = replacement_path.replace("\\", "/") + "/"

            file_contents = COMMON_RE_PATTERN.sub(replacement_path, file_contents)
            await AsyncPath(file).write_text(file_contents)

    vendor_repo = vendor_directory / language_name
    target_queries = target_source_dir / "queries"
    if target_queries.exists():
        await run_sync(rmtree, target_queries)

    await _discover_and_copy_queries(language_name, directory, vendor_repo, target_queries)

    removed = await run_sync(_remove_build_outputs, target_source_dir)
    if removed:
        print(f"Removed {language_name} upstream build outputs: {', '.join(removed)}")

    await run_sync(_check_relative_includes, language_name, target_source_dir)

    kept = await run_sync(retain_licenses, language_name, dict(language_definition), vendor_repo, target_source_dir)
    print(f"Retained {language_name} licence files: {', '.join(kept)}")


async def copy_local_grammar(local_path: str, language_name: str) -> None:
    """Stage an in-repo grammar into the vendor working directory.

    Local grammars are maintained in-tree instead of
    being cloned from an upstream repo. Copying them into ``vendor/<lang>`` lets
    the existing generate / move-src / query-discovery pipeline run unchanged.

    Args:
        local_path: Grammar directory relative to the project root.
        language_name: The name of the language.

    Raises:
        RuntimeError: If the local grammar directory does not exist.
    """
    source_dir = (_project_root / local_path).resolve()
    if not source_dir.is_dir():
        raise RuntimeError(f"local grammar directory not found for {language_name}: {source_dir}")
    clone_target = vendor_directory / language_name
    if clone_target.exists():
        await run_sync(rmtree, clone_target)
    print(f"Staging local grammar {local_path} for {language_name}")
    await run_sync(partial(copytree, source_dir, clone_target))


async def process_repo(
    language_name: str,
    language_definition: LanguageDict,
    generate_semaphore: asyncio.Semaphore,
    tree_sitter_cli: Path,
) -> None:
    """Process a repository.

    Args:
        language_name: The name of the language.
        language_definition: The language definition.
        generate_semaphore: Caps concurrent generation to bound peak memory.

    Returns:
        None
    """
    local = language_definition.get("local")
    if local:
        await copy_local_grammar(local_path=local, language_name=language_name)
    else:
        await clone_repository(
            repo_url=language_definition["repo"],
            branch=language_definition.get("branch"),
            language_name=language_name,
            rev=language_definition.get("rev"),
        )
    # ~keep Before generation too, which writes into the tree.
    await run_sync(_check_symlinks, language_name, vendor_directory / language_name)
    directory = language_definition.get("directory")
    abi_version = language_definition.get("abi_version", DEFAULT_ABI_VERSION)
    force = language_definition.get("force_generate", False)
    if language_definition.get("generate", False) and _should_regenerate(language_name, directory, force=force):
        await handle_generate(
            language_name=language_name,
            directory=directory,
            abi_version=abi_version,
            generate_semaphore=generate_semaphore,
            tree_sitter_cli=tree_sitter_cli,
            force=force,
        )
    elif language_definition.get("query_dependencies", False):
        # ~keep The queries to ship come from a base grammar's npm package (`; inherits:`).
        await _npm_install_for_generate(language_name, vendor_directory / language_name)
    await move_src_folder(language_name=language_name, directory=directory, language_definition=language_definition)

    clone_dir = vendor_directory / language_name
    attribution = clone_dir / ATTRIBUTIONS_FILE
    target_attribution = parsers_directory / language_name / ATTRIBUTIONS_FILE
    if local and attribution.is_file():
        await run_sync(copyfile, attribution, target_attribution)
    else:
        target_attribution.unlink(missing_ok=True)

    if await AsyncPath(clone_dir).exists():
        await run_sync(partial(rmtree, ignore_errors=True), clone_dir)


async def main() -> None:
    """Main function."""
    sys.stdout.reconfigure(line_buffering=True)
    _scrub_repo_local_git_env()
    _abort_stalled_transfers()

    parsers_directory.mkdir(exist_ok=True, parents=True)

    language_definitions, language_names = get_language_definitions()
    language_names = _apply_shard(language_names)
    manifest = _load_cache_manifest()

    to_process: list[str] = []
    cached_count = 0
    for name in language_names:
        if _is_language_cached(name, language_definitions[name], manifest):
            cached_count += 1
        else:
            to_process.append(name)

    if cached_count > 0:
        print(f"Cache hit: {cached_count} language(s) already up-to-date, skipping")
    if not to_process:
        print("All languages cached — nothing to do")
        return

    print(f"Processing {len(to_process)} language(s)...")
    tree_sitter_cli = await _resolve_tree_sitter_cli()

    semaphore = asyncio.Semaphore(CLONE_CONCURRENCY)
    generate_semaphore = asyncio.Semaphore(GENERATE_CONCURRENCY)
    print(f"Concurrency: clone={CLONE_CONCURRENCY}, generate={GENERATE_CONCURRENCY}")

    async def bounded_process(name: str, defn: LanguageDict) -> None:
        async with semaphore:
            await process_repo(
                language_name=name,
                language_definition=defn,
                generate_semaphore=generate_semaphore,
                tree_sitter_cli=tree_sitter_cli,
            )

    await asyncio.gather(
        *[
            bounded_process(
                name=language_name,
                defn=language_definitions[language_name],
            )
            for language_name in to_process
        ]
    )

    for name in to_process:
        manifest[name] = _language_cache_key(language_definitions[name])

    # The stale sweep compares the manifest against the languages this run resolved, which only
    # describes the whole tree on an unfiltered run. Under TSLP_LANGUAGES that set is a subset,
    # so sweeping against it deletes every grammar outside the filter: refreshing three grammars
    # pruned a populated tree from 371 entries down to 3. A filtered run owns only its own
    # entries and leaves the rest of the manifest alone. ~keep
    if not LANGUAGES_FILTER:
        for stale in set(manifest) - set(language_names):
            del manifest[stale]
            stale_dir = parsers_directory / stale
            if stale_dir.exists():
                rmtree(stale_dir)
                print(f"Removed stale parser: {stale}")

    _save_cache_manifest(manifest)
    print(f"Cache manifest updated ({len(manifest)} entries)")


if __name__ == "__main__":
    if _no_cache():
        print("Caching disabled (TSLP_NO_CACHE=1) — performing full clone")
        if vendor_directory.exists():
            rmtree(vendor_directory)
        if parsers_directory.exists():
            rmtree(parsers_directory)
    elif vendor_directory.exists():
        print("Cleaning vendor directory")
        rmtree(vendor_directory)

    asyncio.run(main())
