---
status: accepted
date: 2026-12-24
decision-makers: ["Na'aman Hirschfeld"]
amends: ["0010"]
---

# Carry grammar fixes in Grammar Grove forks instead of patches

## Context and Problem Statement

The pack kept ten grammars in `grammars/` and patched eleven upstream grammars with `patches/<language>/`.
Each needed its own build layer, attribution handling and rebasing, and none could be used or tested outside
the pack. [Grammar Grove](https://github.com/grammar-grove) maintains a fork for each of them.

## Considered Options

* Pin Grammar Grove forks and remove vendored grammars and patches
* Keep vendoring and patching inside the pack

## Decision Outcome

Chosen option: "Pin Grammar Grove forks and remove vendored grammars and patches", because a fork has its own
CI, releases and license notices, and every consumer of the grammar gets the fix.

A fork is pinned by commit SHA, at a released commit, or at a newer commit only when its CI passed and it fixes
something the pack needs. This amends [ADR 0010](0010-separate-the-grammar-manifest-from-the-generated-lock.md):
the build applies no source patches and the lock hashes no patch contents. The `v1` lock and catalog schemas
keep an empty `patches` list.

### Consequences

* Good, because the compiled sources are exactly the pinned sources, apart from the MSVC compatibility rewrite.
* Good, because grammar tests and reviews live with the grammar.
* Bad, because a grammar fix needs a fork release before the pack can ship it.

### Confirmation

`sources/language_definitions.json` pins each fork by commit SHA, and `lock --check` fails on drift.
`.github/workflows/ci-sanitize.yaml` runs the sanitizer corpus over every Grammar Grove grammar.
