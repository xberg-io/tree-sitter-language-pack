#!/usr/bin/env bash
# Build the FFI static library Go links against and stage it where binding.go looks.
#
# binding.go resolves the library from `packages/go/.lib/<os>-<arch>`, and that directory
# is gitignored. Building into `target/release` alone leaves `go test` linking whatever
# stale archive happens to be in `.lib`, which is how an LTO-built archive survived a
# rebuild that had disabled LTO. Build and stage in one step so the tested library is
# always the one this task produced.
#
# Go's cgo link step rejects archives carrying LTO bitcode (`.llvmbc`), so this build
# disables LTO for the staticlib and strips the bitcode precompiled `std` still embeds;
# see ADR-0012.
set -euo pipefail

ROOT="$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"

case "$(uname -s)" in
Linux) os_label=linux ;;
Darwin) os_label=macos ;;
MINGW* | MSYS* | CYGWIN*) os_label=windows ;;
*)
  echo "ERROR: unsupported OS $(uname -s); stage the library manually" >&2
  exit 1
  ;;
esac

case "$(uname -m)" in
x86_64 | amd64) arch_label=x86_64 ;;
arm64 | aarch64) arch_label=$([ "$os_label" = macos ] && echo arm64 || echo aarch64) ;;
*)
  echo "ERROR: unsupported architecture $(uname -m); stage the library manually" >&2
  exit 1
  ;;
esac

DEST="${ROOT}/packages/go/.lib/${os_label}-${arch_label}"

# Cargo reads CARGO_TARGET_DIR from the environment and resolves a relative value
# against the invocation directory, which is ROOT here. Honour it, otherwise this
# script copies artifacts from an older default-directory build.
TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT}/target}"
case "$TARGET_DIR" in
/*) ;;
*) TARGET_DIR="${ROOT}/${TARGET_DIR}" ;;
esac
RELEASE_DIR="${TARGET_DIR}/release"

(
  cd "$ROOT"
  PROJECT_ROOT="$ROOT" \
    TSLP_LINK_MODE="${TSLP_LINK_MODE:-static}" \
    CARGO_PROFILE_RELEASE_LTO=false \
    cargo build --locked --release -p ts-pack-core-ffi
)

# MSVC names the artifacts without a `lib` prefix; the GNU targets keep it.
mkdir -p "$DEST"
staged=0
for stem in libts_pack_core_ffi ts_pack_core_ffi; do
  for extension in a so dylib dll lib; do
    built="${RELEASE_DIR}/${stem}.${extension}"
    if [ -f "$built" ]; then
      cp "$built" "$DEST/"
      staged=$((staged + 1))
    fi
  done
done

if [ "$staged" -eq 0 ]; then
  echo "ERROR: cargo reported success but no ts-pack-core-ffi artifact exists in ${RELEASE_DIR}" >&2
  exit 1
fi

# ~keep A Rust staticlib always carries std's LTO bitcode, and cgo refuses such an
# ~keep archive; strip it from the staged copy Go actually links. MSVC names the
# ~keep archive `.lib`; the COFF path rewrites section headers in place.
for archive in "$DEST"/*.a "$DEST"/*.lib; do
  [ -f "$archive" ] && "${ROOT}/scripts/strip_lto_bitcode.sh" "$archive"
done

echo "staged ts-pack-core-ffi into packages/go/.lib/${os_label}-${arch_label}"
