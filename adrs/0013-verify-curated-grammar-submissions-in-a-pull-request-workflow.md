---
status: accepted
date: 2026-12-04
decision-makers: ["Na'aman Hirschfeld"]
---

# Verify curated grammar submissions in a pull-request workflow

## Context and Problem Statement

The pack curates every grammar in `sources/language_definitions.json` by hand. Letting a
third party propose an entry through a pull request needs an automated check that the
pinned source is redistributable, builds hermetically, still passes a smoke parse and
matches the lock's hashing, without giving a pull request write access, secrets, or a way
to ship prebuilt binaries. The project otherwise runs Actions only on `main`, with
CodeRabbit as the pull-request gate.

## Decision Drivers

* A submission must be verifiable before a maintainer spends review time on it.
* A pull request must not be able to run arbitrary build scripts or upload artifacts.
* The verification must use the same hashing, license and manifest rules as the release.
* The main-only Actions policy must stay intact, with one named, path-filtered exception.

## Considered Options

* One path-filtered, read-only pull-request workflow that runs the verifier.
* Verify submissions on `main` after merge, and revert a bad one.
* A separate service or bot with its own credentials.

## Decision Outcome

Chosen option: "One path-filtered, read-only pull-request workflow that runs the
verifier", because it is the smallest change that gives an author a real answer before
review. `submission-verification.yaml` uses `pull_request_target`, not `pull_request`, so
the workflow and the verifier are taken from the trusted base branch. It checks the head
out into a separate path, passes that path to the verifier as data, and runs the base copy
of `scripts/ci/verify_submission.py` against it. An author therefore cannot weaken the
check by editing the verifier in the same pull request.

It triggers only on `sources/language_definitions.json`,
`sources/removed_grammars.json` and `sources/submissions/**`, holds `contents: read` and no
secrets, and is the single documented exception to the main-only policy (enforced by
`scripts/ci/test_main_only_ci.py`). The verifier compiles only the declared C sources and
never executes a repository script; the smoke check does load and run the compiled parser,
which is why the job is read-only, secretless and drops its token before that step. Merging
remains the acceptance decision, and the normal release pipeline produces the lock, catalog,
bundle and attestation.

### Consequences

* Good, because a submission gets a license, ABI, query, hash and smoke result in the PR.
* Good, because the workflow cannot write to the repository or read a secret.
* Good, because the verifier and the workflow file come from the base branch, so the head
  can change them without changing the gate.
* Bad, because the exception must be kept narrow as workflows evolve; the policy test and
  the path filter are the guard.
* Bad, because the smoke check loads and runs the submitted parser in the pull-request job.
  The read-only token and the absence of secrets bound what that code can reach; the parser is
  not sandboxed.
* Bad, because the full build only runs at release time; a merge can still surface a
  platform-specific build failure that the single-platform smoke check cannot.

### Confirmation

* `scripts/ci/test_main_only_ci.py` allows only `submission-verification.yaml` to use a
  pull-request trigger, requires that trigger to be `pull_request_target`, and requires
  `contents: read` with no `secrets` reference.
* `scripts/ci/test_verify_submission.py` pins the declaration and diff rules without a
  network.
* The workflow's run summary on a submission PR is the review artifact.

## Pros and Cons of the Options

### Verify in a path-filtered pull-request workflow

* Good, because feedback arrives before review and the trust boundary is explicit.
* Bad, because it is an exception to the otherwise uniform main-only policy.

### Verify after merge and revert

* Good, because the policy stays uniform.
* Bad, because a broken or non-redistributable grammar reaches `main` and can ship.

### A separate service or bot

* Good, because it could verify more platforms and sign at submission time.
* Bad, because it adds credentials, hosting and another moving part for a problem the
  release pipeline already solves.
