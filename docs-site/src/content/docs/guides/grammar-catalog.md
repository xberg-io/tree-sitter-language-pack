---
title: Grammar catalog
description: "Resolve a language to the grammar, commit, hashes and license the pack ships, without cloning this repository."
---

The pack publishes a read-only, schema-versioned catalog of every grammar and language
it ships. It is data, not a service, and nothing in the pack fetches it at runtime.

## URLs

* Latest schema-v1 index: `https://docs.tree-sitter-language-pack.xberg.io/catalog/v1/index.json`
* Full catalog document: `https://docs.tree-sitter-language-pack.xberg.io/catalog/v1/catalog.json`
* JSON Schema: `https://docs.tree-sitter-language-pack.xberg.io/catalog/v1/schema.json`
* Per-language and per-grammar documents are linked from the index.

Each release also attaches `catalog-v1-<version>.json` and
`catalog-v1-<version>.schema.json` to the GitHub release for an immutable snapshot.

## Grammars and languages are separate

A **grammar** is source: repository, revision, source hash, query-independent metadata,
license, ABI, and patches. A **language** is a name, its aliases and extensions, the
query hash and query kinds it bundles, and a reference to the grammar that parses it.

The split is visible in the real data:

* `apex`, `sflog`, `soql` and `sosl` are four languages from four grammar directories in
  `aheber/tree-sitter-sfapex`.
* `typescript` and `tsx` are two languages from two directories in
  `tree-sitter/tree-sitter-typescript`.
* A single language can have more than one grammar variant when patches differ; the
  grammar id includes a patch-set suffix so the variants cannot be confused.

## Resolving a file extension

1. Read `index.json` and its `languages` map.
2. Read the language document and match the extension in `extensions`.
3. Read `grammar` (the id), then the grammar document it points at.
4. Use `source_hash`, `queries_hash`, `rev`, `license` and `abi` from those two documents.

The language document carries `status` (`maintained`, `archived`, `pinned-only` or
`replaced-by`) and `replaced_by` when it was replaced. Status is declared by the
maintainers, never inferred from a score.

`catalog.json` also carries a top-level `removed` array, present only when a grammar has
been withdrawn from the curated set; each entry names the source, reason, date and any
replacement.
The release catalog adds an `attestation` object naming the parser-sources bundle it was
built from and the bundle's SHA-256; GitHub stores the signed provenance for that subject,
so a catalog entry can be tied to the bytes that were built. See
[Grammar submissions](/contributing/grammar-submissions/) for the acceptance and removal
process.
