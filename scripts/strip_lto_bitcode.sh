#!/usr/bin/env bash
# Remove LLVM LTO bitcode from static archives that Go links through cgo, or check that
# an archive carries none.
#
# Go's cgo flag validator rejects an archive carrying LTO sections (`.llvmbc` on ELF,
# `__LLVM,__bitcode` on Mach-O) because the archive can inject arbitrary objects into the
# linked Go binary. A Rust staticlib always contains bitcode for precompiled `std`, even
# with `lto = false` and `-C embed-bitcode=no`, so the sections must be removed after the
# archive is built. See ADR-0012.
#
# Windows/COFF archives are mixed MSVC archives, which neither LLVM nor GNU objcopy can
# rewrite in place. `strip_coff_bitcode.py` renames each object's bitcode sections and
# marks them `IMAGE_SCN_LNK_REMOVE` in place, so member offsets and the archive symbol
# table stay valid while no `.llvmbc` section remains.
#
# Usage:
#   strip_lto_bitcode.sh <archive> [archive...]   strip, then verify
#   strip_lto_bitcode.sh --check <archive> [...]  verify only
set -euo pipefail

SCRIPT_DIR="$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

mode="strip"
if [ "${1:-}" = "--check" ]; then
  mode=check
  shift
fi
if [ "$#" -eq 0 ]; then
  echo "usage: strip_lto_bitcode.sh [--check] <archive> [archive...]" >&2
  exit 2
fi

fail() {
  echo "ERROR: $*" >&2
  exit 1
}

find_objcopy() {
  for candidate in llvm-objcopy objcopy; do
    if command -v "$candidate" >/dev/null 2>&1; then
      command -v "$candidate"
      return 0
    fi
  done
  # ~keep macOS ships llvm-objcopy in the Command Line Tools but not on PATH,
  # ~keep and Homebrew's LLVM is keg-only. Probe both before giving up.
  if command -v xcrun >/dev/null 2>&1; then
    local found
    found="$(xcrun --find llvm-objcopy 2>/dev/null || true)"
    if [ -n "$found" ] && [ -x "$found" ]; then
      echo "$found"
      return 0
    fi
  fi
  for candidate in \
    /opt/homebrew/opt/llvm/bin/llvm-objcopy \
    /usr/local/opt/llvm/bin/llvm-objcopy; do
    if [ -x "$candidate" ]; then
      echo "$candidate"
      return 0
    fi
  done
  if command -v brew >/dev/null 2>&1; then
    local prefix
    prefix="$(brew --prefix llvm 2>/dev/null || true)"
    if [ -n "$prefix" ] && [ -x "$prefix/bin/llvm-objcopy" ]; then
      echo "$prefix/bin/llvm-objcopy"
      return 0
    fi
  fi
  if command -v rustc >/dev/null 2>&1; then
    local sysroot host
    sysroot="$(rustc --print sysroot 2>/dev/null || true)"
    host="$(rustc -vV 2>/dev/null | sed -n 's/^host: //p')"
    if [ -n "$sysroot" ] && [ -n "$host" ]; then
      for candidate in llvm-objcopy llvm-objcopy.exe; do
        if [ -x "$sysroot/lib/rustlib/$host/bin/$candidate" ]; then
          echo "$sysroot/lib/rustlib/$host/bin/$candidate"
          return 0
        fi
      done
    fi
  fi
  return 1
}

# Print the inspector invocation that can read this archive, one word per argument.
find_python() {
  for candidate in python3 python; do
    if command -v "$candidate" >/dev/null 2>&1; then
      command -v "$candidate"
      return 0
    fi
  done
  return 1
}

find_inspector() {
  local archive="$1"
  if command -v otool >/dev/null 2>&1 && otool -l "$archive" >/dev/null 2>&1; then
    echo "otool -l"
    return 0
  fi
  if command -v llvm-objdump >/dev/null 2>&1; then
    echo "llvm-objdump --section-headers"
    return 0
  fi
  if command -v objdump >/dev/null 2>&1; then
    echo "objdump -h"
    return 0
  fi
  return 1
}

objcopy=""
python=""

for archive in "$@"; do
  [ -f "$archive" ] || fail "$archive does not exist"
  case "$archive" in
  *.lib)
    if [ -z "$python" ]; then
      python="$(find_python)" || fail "python3 or python is required to strip an MSVC archive"
    fi
    if [ "$mode" = strip ]; then
      "$python" "${SCRIPT_DIR}/strip_coff_bitcode.py" "$archive"
    else
      "$python" "${SCRIPT_DIR}/strip_coff_bitcode.py" --check "$archive"
    fi
    continue
    ;;
  esac

  inspector="$(find_inspector "$archive")" || fail "no section inspector (otool, llvm-objdump or objdump) can read ${archive}"

  if [ "$mode" = strip ]; then
    if [ -z "$objcopy" ]; then
      objcopy="$(find_objcopy)" || fail "neither llvm-objcopy nor objcopy is available; cannot strip LTO bitcode"
    fi
    "$objcopy" \
      --remove-section=.llvmbc \
      --remove-section=.llvmcmd \
      --remove-section=.llvm.lto \
      --remove-section=.llvm.cmdline \
      --remove-section=__LLVM,__bitcode \
      --remove-section=__LLVM,__cmdline \
      --remove-section=__LLVM,__lto \
      "$archive"
  fi

  # shellcheck disable=SC2086 # the inspector is an intentional word list
  sections="$($inspector "$archive")" || fail "cannot read sections from ${archive}"
  if grep -Eq "__bitcode|__cmdline|__lto|\.llvmbc|\.llvmcmd|\.llvm\.lto|\.llvm\.cmdline" <<<"$sections"; then
    fail "${archive} still carries LLVM bitcode sections"
  fi
  if [ "$mode" = strip ]; then
    echo "stripped LTO bitcode from ${archive}"
  else
    echo "${archive} carries no LTO bitcode"
  fi
done
