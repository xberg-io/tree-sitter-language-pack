---
status: accepted
date: 2026-12-04
decision-makers: ["Na'aman Hirschfeld"]
amends: ["0012"]
---

# Strip COFF LLVM bitcode in place in the Windows Go archive

## Context and Problem Statement

ADR-0012 ships the Go FFI static library without LTO bitcode so cgo accepts it, but it
left the Windows archive unchanged: `ts_pack_core_ffi.lib` is a mixed MSVC archive of
regular COFF objects and import-library members, and both LLVM and GNU objcopy reject it.
Re-archiving with `llvm-ar` collapses the repeated import-member names and drops the
linker members, so the published Windows artifact still carries `.llvmbc` and current Go
on Windows cannot link it (#254).

## Decision Drivers

* The shipped Windows `.lib` must contain no `.llvmbc` section for cgo's validator.
* The archive must keep every member, including repeated import-library names and the
  linker members, so the Go link still resolves Win32 imports.
* The fix must run in the existing Windows release job, with no Windows toolchain beyond
  what that job already has.
* Linux and macOS keep the `objcopy` path from ADR-0012.

## Considered Options

* Rename and discard each COFF object's bitcode section in place.
* Re-archive with `llvm-lib` or `lib.exe`, preserving the original member set.
* Ship a DLL plus an import library instead of the static archive.

## Decision Outcome

Chosen option: "Rename and discard each COFF object's bitcode section in place", because
it changes no member offsets, member names or archive symbol table. `scripts/strip_coff_bitcode.py`
walks the archive, reads each COFF object's section headers, renames every `.llvmbc`,
`.llvm.lto` and `.llvm.cmdline` section to `.tslpbc`, and sets
`IMAGE_SCN_LNK_REMOVE`, so the linker discards the payload. `scripts/strip_lto_bitcode.sh`
dispatches `.lib` archives to it, and the release strips and then verifies the packaged
Windows archive like the ELF and Mach-O ones.

Re-archiving risks losing the repeated import members and the linker members, which is
the defect that blocked the obvious tooling; shipping a DLL changes the Go installation
model and runtime lookup for every consumer.

### Consequences

* Good, because the Windows artifact links with current Go while staying a self-contained
  static archive.
* Good, because the in-place rewrite preserves every member and the symbol table.
* Good, because the release now checks the packaged Windows archive instead of warning
  and skipping it.
* Bad, because the bitcode payload remains in the file under a discarded section name;
  the artifact is not smaller.
* Bad, because the patcher parses COFF headers itself, so it needs the archive-format
  tests that a stock tool would not.

### Confirmation

* `scripts/ci/test_strip_coff_bitcode.py` builds archives with duplicate member names and
  an import-style member, and asserts the rewrite preserves member order, names and sizes,
  removes every `.llvmbc`, and is idempotent.
* `scripts/strip_lto_bitcode.sh --check` fails on the unstripped Windows archive and passes
  after the rewrite.
* `build-go-ffi` runs the stripper on the staged `.lib`, and the release extracts each Go
  tarball and verifies the `.lib` inside it.

## Pros and Cons of the Options

### Rename and discard in place

* Good, because no member moves, so the archive and its symbol table stay valid.
* Bad, because it relies on the COFF section-header layout rather than a librarian.

### Re-archive with `llvm-lib` or `lib.exe`

* Good, because it uses a supported librarian.
* Bad, because repeated import-member names and linker members are exactly what the
  re-archive path loses.

### Ship a DLL plus an import library

* Good, because it avoids archive inspection entirely.
* Bad, because it changes installation, runtime lookup and the packaging contract for
  every existing Go consumer.

## More Information

* Amends ADR-0012, which deferred this case to #254.
