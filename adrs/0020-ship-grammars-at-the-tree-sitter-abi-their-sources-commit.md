---
status: accepted
date: 2026-12-24
decision-makers: ["Na'aman Hirschfeld"]
supersedes: "0004"
---

# Ship grammars at the tree-sitter ABI their sources commit

## Context and Problem Statement

[ADR 0004](0004-generate-grammars-at-tree-sitter-abi-14.md) regenerated grammars at ABI 14 because
`go-tree-sitter` v0.24.0 could not load ABI 15. The Go binding now requires v0.25.0, and most sources,
including the Grammar Grove forks, commit an ABI 15 `parser.c`.

## Considered Options

* Ship the committed `parser.c`, and generate at ABI 15 only where a source commits none that can ship
* Keep regenerating at ABI 14
* Publish parser bundles for both ABI 14 and ABI 15

## Decision Outcome

Chosen option: "Ship the committed `parser.c`", because it is the parser each source tests and releases, and
refreshing a pin then runs no grammar JavaScript for it. ABI 15 is the target. A source that commits ABI 14
ships as it is.

A grammar is generated (`generate: true`) only when its source commits no `parser.c` or one below ABI 14.
Two sets of artifacts would double the parser builds and downloads for hosts that can upgrade their runtime.

### Consequences

* Good, because far fewer grammars run upstream `grammar.js` when a pin changes.
* Good, because the pack ships the bytes the grammar repository released.
* Bad, because a host that loads an ABI 15 grammar needs a tree-sitter 0.25 or later runtime.
* Bad, because a source whose committed `parser.c` lags its `grammar.js` ships the lagging parser.

### Confirmation

`scripts/clone_vendors.py` defaults `abi_version` to 15, and the registry refuses to load a grammar outside ABI 13 to 15.
The capsule passthrough tests load an ABI 15 grammar through the host tree-sitter runtime.
