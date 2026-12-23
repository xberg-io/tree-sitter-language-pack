---
status: proposed
date: 2026-12-23
decision-makers: ["Na'aman Hirschfeld"]
consulted: []
informed: []
amends: ["0015"]
---

# Share one default Pack behind the free functions

## Context and Problem Statement

[ADR 0015](0015-replace-the-global-api-with-an-explicit-pack-handle.md) kept `process` and `get_language` as
free compatibility functions, each building a default `Pack`. A new pack has an empty registry, so every call
verified the cached parser's digest and loaded the grammar again
([issue 267](https://github.com/xberg-io/tree-sitter-language-pack/issues/267)).

## Decision Drivers

* A grammar loads once per process in the common case.
* Explicit packs keep their isolation.
* The free functions keep following the environment's cache and parser directories.

## Considered Options

* Share one default pack, replaced when the default directories change.
* Keep a process-wide map of verified grammars that every pack consults.
* Keep one pack per call and only skip the digest check for a library already mapped.

## Decision Outcome

Chosen option: "Share one default pack, replaced when the default directories change", because it changes
nothing for an explicit `Pack`.

### Consequences

* Good, because repeated calls reuse the loaded grammar.
* Bad, because this is a fourth piece of process-global state.
* Bad, because a cached parser altered after its first load is not re-checked by the same process. The
  process keeps the library it verified and mapped, which it did before this decision too.

### Confirmation

`crates/ts-pack-core/tests/default_pack_reuse.rs`.

## Pros and Cons of the Options

### Shared default pack

* Good, because the caching is the same as on a `Pack` the caller holds.
* Bad, because a call compares the default directories with the cached ones.

### Process-wide map of verified grammars

* Bad, because it lets one pack's cache answer for another, which ADR 0015 removed.

### Skip only the digest check

* Bad, because each call still builds a registry and searches the cache directory.

## More Information

* [MADR](https://adr.github.io/madr/)
