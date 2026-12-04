---
title: Grammar manifest and lock
description: "How the hand-edited grammar manifest, the generated lock, and grammar source hashes fit together."
---

The pack has two grammar records with different edit rules.

## Manifest

`sources/language_definitions.json` is the hand-edited manifest. It records the intent for
each language: repository, pinned revision, subdirectory or local path, extensions, C symbol
overrides, and an SPDX license where the repository does not declare one.

Edit this file when adding a grammar, bumping a pin, or changing a query overlay.

## Lock

`sources/grammars.lock.json` is generated and never hand-edited. For each grammar build unit
it records the resolved revision, the `blake3` hash of the compiled source after patches, the
`blake3` hash of the effective query set, the SPDX license, the parser ABI, the pinned
tree-sitter generator version, and each patch's path, hash and base revision.

`crates/ts-pack-core/grammars.lock.json` is the committed copy shipped in the published
crate. Both copies must be identical.

## Update procedure

```bash
mise run clone-vendors        # populate parsers/ from the pinned revisions
cargo run -p ts-pack-xtask -- lock --update
```

Commit the manifest and both lock copies together. To verify without writing:

```bash
cargo run -p ts-pack-xtask -- lock
```

CI runs the check after downloading the parser artifact. A changed parser source, patch, or
query overlay fails the check until the lock is regenerated.

## What the hashes cover

`source_hash` covers every `src/**` and `common/**` C, C++ and header file after patches,
sorted by normalized relative path and framed with its name and length. Line endings are
normalized to LF, so the value is identical on Linux, macOS and Windows. It includes the
generated `src/tree_sitter/*.h` runtime headers because they participate in compilation.

`queries_hash` covers the effective query files in a fixed kind order. A file under
`query-overlays/<language>/` overrides the vendored `parsers/<language>/queries/` file.

Both values are tagged `blake3:<64 hex>`. They do not change with the pack version or the
tree-sitter runtime version.

## Maintenance status

`sources/grammar_status.json` records one status for every language: `maintained`,
`archived`, `pinned-only`, or `replaced-by` with a `replaced_by` language. The catalog
requires an entry for every manifest language; a missing entry is an error, not a default.
A grammar shared by several languages must have the same status on each.

## Patches

Every patch under `patches/<language>/` must begin with the pin it was authored against:

```diff
# tslp-base-rev: 0caa50726a3006eba419eabc30892d0d7944cd86
--- a/src/scanner.c
+++ b/src/scanner.c
```

The build ignores the header; the lock generator requires it and fails when it does not
match the language's manifest pin. A revision bump therefore cannot carry an old patch
forward by accident.

## Reading the identity from code

`language_source(name)` returns the embedded `GrammarSource` for a language, and
`language_sources()` returns every entry sorted by name. The values come from the lock at
build time, so a downloaded grammar and a cached one report the same identity.
