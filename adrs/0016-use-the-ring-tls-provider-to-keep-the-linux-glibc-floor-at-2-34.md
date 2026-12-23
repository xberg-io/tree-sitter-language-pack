---
status: proposed
date: 2026-12-23
decision-makers: ["Na'aman Hirschfeld"]
consulted: []
informed: []
---

# Use the ring TLS provider to keep the Linux glibc floor at 2.34

## Context and Problem Statement

`ureq` 3.6 made `aws-lc-rs` its default rustls provider. The C code of `aws-lc-sys`, compiled on the Ubuntu
24.04 release runners, references `__isoc23_strtol` and `__isoc23_sscanf`, so every Linux artifact since
2.1.0 needs glibc 2.38 instead of 2.34 ([issue 266](https://github.com/xberg-io/tree-sitter-language-pack/issues/266)).

## Decision Drivers

* The artifacts install on Debian 12, Ubuntu 22.04 and RHEL 9.
* The fix covers every binding, the CLI and source builds, not only the jobs someone remembers to change.
* The downloads are public release assets whose digests are checked against hashes built into the crate.

## Considered Options

* Build `ureq` without a default provider and hand it `ring`.
* Keep `aws-lc-rs` and build every Linux artifact against an older glibc (older runners, manylinux
  containers or zig).

## Decision Outcome

Chosen option: "Build `ureq` without a default provider and hand it `ring`", because one dependency change
restores the floor for every artifact.

### Consequences

* Good, because source builds no longer compile `aws-lc-sys`.
* Bad, because downloads lose the hybrid post-quantum key exchange. It protects the confidentiality of
  public files.
* Bad, because rustls marks its `ring` provider deprecated, so a later rustls release can force this
  decision to be revisited.
* Bad, because the provider is passed through an API `ureq` calls unversioned, which a minor release may
  change.

### Confirmation

`deny.toml` bans `aws-lc-sys`. The publish workflow builds the Linux Python wheels with
`--compatibility manylinux_2_34`, which fails on a newer glibc symbol.

## Pros and Cons of the Options

### `ring`, passed to each agent

* Good, because it is the provider 2.0.0 shipped with.
* Bad, for the consequences listed above.

### `aws-lc-rs` with an older build environment

* Good, because it keeps the post-quantum key exchange and ureq's default.
* Bad, because a dozen publish jobs need their own change, and runner images move.

## More Information

* [MADR](https://adr.github.io/madr/)
