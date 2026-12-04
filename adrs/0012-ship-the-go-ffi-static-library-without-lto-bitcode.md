---
status: accepted
date: 2026-12-04
decision-makers: ["Na'aman Hirschfeld"]
---

# Ship the Go FFI static library without LTO bitcode

## Context and Problem Statement

`packages/go` links `libts_pack_core_ffi.a` through cgo. The workspace release profile
enables thin LTO, which leaves `.llvmbc` LLVM bitcode sections in the static library, and a
Rust staticlib also carries bitcode for precompiled `std` even when LTO is off. Go's cgo
flag validator rejects an archive containing LTO sections, so `go test` and any consumer
building the Go package fails with `disallowed LTO section ".llvmbc"`. The archive is
produced by `go:build:ffi` for tests and by `build-go-ffi` for the published Go
distribution, so both must agree.

## Decision Drivers

* The Go package must link with the current Go toolchain, not a pinned older one.
* The published Go artifact must not depend on the consumer's linker understanding
  bitcode; cgo invokes the system C linker, which does not.
* LTO is worth keeping for the Rust and C libraries, so the change must be scoped.

## Considered Options

* Build the Go static library with LTO off and strip residual bitcode.
* Keep LTO and document a Go version ceiling.
* Ship only the shared library and stop linking the static archive.

## Decision Outcome

Chosen option: "Build the Go static library with LTO off and strip residual bitcode",
because cgo always performs the final link with a non-LTO linker, so the bitcode in this
artifact is unusable there anyway. `CARGO_PROFILE_RELEASE_LTO=false` is set only where the
Go artifact is built (`scripts/build_go_ffi.sh`, used by `go:build:ffi`, and the
`build-go-ffi` job), and `scripts/strip_lto_bitcode.sh` removes `.llvmbc` and
`__LLVM,__bitcode` from every ELF and Mach-O archive before it is staged or uploaded.
Windows ships a mixed MSVC archive that neither objcopy implementation can rewrite in
place; that gap is tracked in #254. Shipping only the shared library changes the
installation model and what existing Go consumers load, which is out of proportion to the
defect.

### Consequences

* Good, because the artifact links with the current Go toolchain on Linux and macOS.
* Good, because the Rust, C, Python, Ruby and other artifacts keep thin LTO.
* Bad, because the Go static library loses cross-crate inlining that LTO would have done;
  cgo's non-LTO final link discarded that benefit before this decision too.
* Bad, because packaging now runs an `objcopy` pass, which must fail loudly when the
  sections survive.
* Bad, because the Windows archive is unchanged until #254 lands.

### Confirmation

* `mise run go:build:ffi` and the `build-go-ffi` job both set
  `CARGO_PROFILE_RELEASE_LTO=false`.
* `scripts/strip_lto_bitcode.sh` verifies with `otool -l`, `objdump -h` or
  `llvm-objdump --section-headers` that no bitcode sections remain, and exits non-zero
  when they do; `--check` verifies a packaged archive without rewriting it.
* `ci-e2e-go` runs `go build`/`go test` against the stripped archive on main.
* The release extracts each Go tarball and checks the archives inside it, so a repackage
  after stripping cannot slip through.

## Pros and Cons of the Options

### Build without LTO and strip residual bitcode

* Good, because the artifact is self-contained and links with the system C linker.
* Bad, because the Go build profile diverges from the rest of the workspace and needs an
  extra packaging step.

### Keep LTO and document a Go version ceiling

* Good, because no build change is needed.
* Bad, because it makes the published package unusable on the current Go release and every
  release after it.

### Ship only the shared library

* Good, because it sidesteps archive inspection entirely.
* Bad, because it changes installation, rpath handling and the platform packaging contract
  for every existing Go consumer.
