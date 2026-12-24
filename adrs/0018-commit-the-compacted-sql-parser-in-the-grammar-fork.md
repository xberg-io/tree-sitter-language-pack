---
status: accepted
date: 2026-12-24
decision-makers: ["Na'aman Hirschfeld"]
supersedes: "0008"
---

# Commit the compacted SQL parser in the grammar fork

## Context and Problem Statement

[ADR 0008](0008-compact-sql-parser-tables-during-vendoring.md) compacts the SQL parser tables while vendoring,
so the generated C stays under the 48 MiB guard of
[ADR 0003](0003-curated-static-grammar-subset-for-webassembly.md). The pack now sources SQL from
[grammar-grove/tree-sitter-sql](https://github.com/grammar-grove/tree-sitter-sql), which commits the compacted
`parser.c`.

## Considered Options

* Use the parser the fork commits
* Keep regenerating and compacting it during vendoring

## Decision Outcome

Chosen option: "Use the parser the fork commits", because the fork's release already checks its own output,
and vendoring then needs no SQL special case and runs no SQL grammar code.

### Consequences

* Good, because `scripts/clone_vendors.py` treats SQL like every other grammar.
* Bad, because a pin that commits an uncompacted parser exceeds the size guard and must be rejected.

### Confirmation

The WebAssembly build fails on a generated C file above the 48 MiB cutoff.
