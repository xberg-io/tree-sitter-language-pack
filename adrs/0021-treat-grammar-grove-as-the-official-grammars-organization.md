---
status: accepted
date: 2026-12-28
decision-makers: ["Na'aman Hirschfeld"]
consulted: []
informed: []
---

# Treat Grammar Grove as the official grammars organization

## Context and Problem Statement

[ADR 0019](0019-carry-grammar-fixes-in-grammar-grove-forks-instead-of-patches.md) put grammar fixes in
[Grammar Grove](https://github.com/grammar-grove) forks. It did not say where a grammar starts from when its
upstream is stale or deprecated, so the pack kept pinning such upstreams.

## Considered Options

* Treat Grammar Grove as the official grammars organization and start stale or deprecated grammars there
* Fork into Grammar Grove only when a fix is needed

## Decision Outcome

Chosen option: "Treat Grammar Grove as the official grammars organization", because a maintained fork exists
before the pack needs a fix.

The pack pins the Grove repository whenever Grove has the grammar. A grammar whose upstream is unmaintained or
deprecated is forked into Grove, requested with an issue in
[grammar-grove/polyrepo](https://github.com/grammar-grove/polyrepo/issues), and the pack takes it from there,
not from the stale upstream. A maintained upstream that Grove does not carry may be pinned directly.

### Consequences

* Good, because every stale grammar has one place for fixes and releases.
* Bad, because adding a stale grammar waits for the fork to be published.

### Confirmation

Review of changes to `sources/language_definitions.json`, following the rule in
`.ai-rulez/domains/language-management/rules/language-management.md`.
