---
title: Grammar submissions
description: "How a third-party grammar reaches the curated set: submission format, verification, acceptance, attestation and removal."
---

A grammar submission is a pull request that adds one language to the curated set. The
pull request contains declarations and a smoke fixture, not prebuilt binaries: the pack
fetches the pinned source, verifies it, and ships the grammar in the next release like
every other grammar. Nothing is installed outside the bundle.

The policy and the trust boundary are recorded in
[ADR-0013](https://github.com/xberg-io/tree-sitter-language-pack/blob/main/adrs/0013-verify-curated-grammar-submissions-in-a-pull-request-workflow.md).

## Where grammars come from

[Grammar Grove](https://github.com/grammar-grove) is the official grammars organization of this project.
If Grammar Grove has the grammar, submit the Grove repository. A stale or deprecated grammar starts from
Grammar Grove: ask for a fork in [grammar-grove/polyrepo](https://github.com/grammar-grove/polyrepo/issues)
and submit that fork.

## What a submission contains

Exactly two kinds of file may change:

1. **One added entry in `sources/language_definitions.json`.** Nothing else in that file
   may be edited, and no language may be removed.
2. **One smoke fixture at `sources/submissions/<language>.<extension>`**, where the
   extension is one of the entry's declared `extensions`.

The entry records the same fields a maintainer would use to vendor a grammar:

```json
{
  "example": {
    "repo": "https://github.com/owner/tree-sitter-example",
    "rev": "0123456789abcdef0123456789abcdef01234567",
    "extensions": ["example"],
    "license": "MIT",
    "c_symbol": "example"
  }
}
```

- `repo` must be an `https` URL on `github.com`, `gitlab.com`, `codeberg.org` or
  `git.sr.ht`, at a full 40-character commit SHA in `rev`.
- `generate` is not accepted: a submission must commit `src/parser.c`, so the pull
  request never executes `grammar.js` or any other repository script.
- `branch` is not accepted; a moving ref is not a pin.
- `license` must be an SPDX identifier from the pack's redistributable set. The
  verifier also reads the actual license text at the pinned revision and refuses a
  declaration that does not match a real grant.
- `directory` names a subdirectory when the grammar lives inside a larger repository.
- `c_symbol` is only needed when the exported C symbol differs from the language name.

The pull request must also refresh the crate-local copy of the manifest, which the build
script keeps byte-identical to `sources/language_definitions.json`; committing it keeps a
`cargo publish` from shipping a stale definition set.

It must regenerate `sources/grammar_notices.json` as well, because the new grammar adds
its license text and updates the manifest digest:

```sh
python scripts/build_grammar_notices.py --update
```

A submission that leaves the notices record stale is rejected before the grammar is
compiled.

## What CI checks

`submission-verification.yaml` is the only Actions workflow that runs on a pull request.
A maintainer applies the `grammar-submission` label, so an ordinary manifest edit does not
start it; authors cannot label their own pull request. It is path-filtered to the
submission paths, holds no secrets, and has read-only permissions. The workflow and the
verifier both run from the trusted base branch; the pull request head is checked out as
data and passed to the verifier with `--head-root`, so an author cannot weaken the check.
It runs `scripts/ci/verify_submission.py`, which:

1. reads the diff and rejects any file outside the two allowed kinds;
2. validates the entry with the vendoring rules above and refuses a grammar listed in
   `sources/removed_grammars.json`, including the same repository, revision and
   directory written with an equivalent spelling;
3. requires the smoke fixture to be newly added, not an existing file modified, and
   named for the submitted language;
4. fetches the pinned commit and compiles only `src/parser.c` and an optional
   `scanner.c`/`scanner.cc` with the system compiler;
5. resolves the license through the notices machinery, requires redistributable text,
   and validates the committed `sources/grammar_notices.json` against the new manifest;
6. requires `queries/highlights.scm` and reports the bundled query set;
7. checks the parser ABI against the range the linked runtime accepts;
8. loads the compiled grammar with the pack's own loader and parses the smoke fixture;
9. computes the source and query hashes with the lock's algorithm, so the report shows
   exactly what the catalog and lock will record.

The run summary is the review artifact. A maintainer reviews the pinned source, the
license, the fixture and the hashes; approval is a normal pull request review.

## Acceptance and promotion

A submission is accepted when the verifier passes and a maintainer approves it. Merging
is the acceptance decision: the next release runs the normal vendoring, lock, catalog and
binding pipeline, so the grammar ships with an entry in `grammars.lock.json` and the
catalog after `xtask lock --update` and `xtask catalog --update` run. There is no separate
upload step and no runtime installation path.

The release attests the parser-sources bundle that carries the accepted grammar. The
catalog records the bundle's SHA-256 under `attestation`, and GitHub stores the
provenance; the digest binds the catalog entry to the bytes that were built.

## Removal

Withdrawing a grammar is a maintainer decision. Add its language name to
`sources/removed_grammars.json` with the source it was vendored from, a reason, the date
and, when there is one, the language that replaces it:

```json
{
  "example": {
    "repo": "https://github.com/owner/tree-sitter-example",
    "rev": "0123456789abcdef0123456789abcdef01234567",
    "replaced_by": "example_next",
    "reason": "upstream archived; the fork is maintained",
    "since": "2026-12-04"
  }
}
```

Removing the entry from the manifest stops future builds and the pin updater, which only
walks the manifest. `xtask lock` and `xtask catalog` refuse a manifest that still names a
removed language or pins the same repository and revision again, so the automated updater
cannot reintroduce it. The catalog lists every removal with its replacement. Packs that
were already published are unaffected.

## Trust boundary

The verifier and the maintainer review the pinned source, not a binary: a submission
cannot provide compiled artifacts, a build script, or a network step during the build.
The compilation runs the declared C sources only. The pack then signs the released
parser-sources bundle, so a consumer can check that the grammar in a catalog entry is the
one that was built. The catalog is the public record of what shipped, and the lock is the
record of the exact source and query bytes.
