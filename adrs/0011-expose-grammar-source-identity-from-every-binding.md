---
status: accepted
date: 2026-12-03
decision-makers: ["Na'aman Hirschfeld"]
---

# Expose grammar source identity from every binding

## Context and Problem Statement

`get_language(name)` returns only a parser handle. A consumer caching syntax trees,
chunks or embeddings cannot tell which grammar bytes produced them, so a grammar update
silently reuses derived data built from different source. The hash must be available from
every binding, not just Rust or Python, and it must be the same whether the grammar was
just downloaded or was already cached.

Computing the hash at load time would cost a full read of the parser sources, which are
not present in a downloaded binary package, and could disagree across platforms because of
line endings. The lock from ADR-0010 already records the identity at vendoring time.

## Considered Options

* Change `get_language` to return a richer object carrying the identity
* Add an adjacent lookup that returns the identity, leaving `get_language` unchanged
* Compute the hash at load time from the loaded library or parser sources

## Decision Outcome

Chosen option: "Add an adjacent lookup that returns the identity", because it is additive,
keeps the hot `get_language` path unchanged, and works in builds that ship only parser
libraries. The hash is embedded at build time from `sources/grammars.lock.json` into
`registry_generated.rs`; no load-time hashing or file I/O is involved.

The public Rust surface is:

```rust
pub struct GrammarSource {
    pub language: String,
    pub grammar_id: String,
    pub source_hash: String,   // "blake3:<64 hex>"
    pub queries_hash: String,  // "blake3:<64 hex>"
    pub repo: Option<String>,
    pub rev: Option<String>,
    pub directory: Option<String>,
    pub license: Option<String>,
    pub abi_version: Option<u32>,
}

pub fn language_source(name: &str) -> Result<GrammarSource, Error>;
pub fn language_sources() -> Vec<GrammarSource>;
```

`LanguageRegistry` carries the same pair as methods. Aliases resolve to the canonical name.
Local grammars have a source hash and `local:` grammar id but no repo, revision or
directory. The identity is tagged with `blake3:` so a future algorithm change cannot be
compared against an untagged digest.

The value changes when the compiled source, the patch set, or the generator's `parser.c`
output changes; it does not change with the tree-sitter runtime or the pack version. The
correct cache key is `source_hash + queries_hash + tree-sitter ABI/runtime + pack version`.

`[crates.include]` lists `GrammarSource`, `language_source` and `language_sources`, so
alef generates the type and both accessors in every binding. A `language_source` e2e
fixture exercises the DTO path in Python, Node, Ruby, PHP, Go, Java, C#, Elixir, WASM,
Dart, Kotlin Android, Swift, Zig, C FFI, JNI and Rust.

### Consequences

* Good, because a cache key can name the exact grammar source on every platform, without
  reading parser sources or the loaded library.
* Good, because the API is additive: existing `get_language` callers pay nothing and see
  no change.
* Good, because a downloaded grammar and a cached one are identical by construction, not
  by a test that has to reproduce both paths.
* Bad, because the identity cannot prove the loaded binary is intact; that is the separate
  bundle-verification problem.
* Bad, because every new binding must carry the DTO and the two accessors, which is
  generated work but still review surface.

### Confirmation

* `crates/ts-pack-core/tests/grammar_source.rs` checks a git grammar, a local grammar, an
  alias, an unknown name, sorted coverage of every manifest entry, and repeat stability.
* `e2e/<language>/.../registry_test.*` (generated from `fixtures/registry/language_source.json`)
  asserts the fields in every binding.
* `cargo run -p ts-pack-xtask -- lock` verifies the hashes the API reports.
