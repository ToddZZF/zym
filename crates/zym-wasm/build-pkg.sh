#!/usr/bin/env bash
# Rebuild the release packages with the W3 pipeline:
#
#   cargo build --profile wasm-release
#     -> wasm-bindgen --target nodejs
#     -> wasm-opt -O3 --strip-debug
#
# Two feature profiles:
#   full          default features; every export (Groebner + calculus included)
#   circuit-lite  --no-default-features; groebner/solveSystem/series/limit/
#                 integrate/summation are compiled out
#
# Two targets:
#   baseline      no target features
#   simd          -C target-feature=+simd128
#
# The Micro-JIT emits its own `f64x2` kernel at runtime and retries scalar if
# the host rejects SIMD, so both artifacts get the SIMD JIT on modern engines.
#
# Requirements: rustup wasm32-unknown-unknown target, wasm-bindgen 0.2.130
# (must match the crate's `=0.2.130` pin), and Binaryen's `wasm-opt` (v116+).
#
# Usage:
#   ./build-pkg.sh                              # full baseline + full simd
#   ./build-pkg.sh --profile circuit-lite       # lite baseline + lite simd
#   ./build-pkg.sh --profile full --simd        # only full simd
#   ./build-pkg.sh --out /tmp/pkg --profile circuit-lite --baseline
#
# Output names: pkg / pkg-simd (full), pkg-lite / pkg-lite-simd (circuit-lite).
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WASM_OPT="${WASM_OPT:-wasm-opt}"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
OUT=""
PROFILES=()
TARGETS=()

usage() {
  cat <<'USAGE'
Usage:
  ./build-pkg.sh                              # full baseline + full simd
  ./build-pkg.sh --profile circuit-lite       # lite baseline + lite simd
  ./build-pkg.sh --profile full --simd        # only full simd
  ./build-pkg.sh --out /tmp/pkg --profile circuit-lite --baseline

Output names: pkg / pkg-simd (full), pkg-lite / pkg-lite-simd (circuit-lite).
USAGE
}

while [ $# -gt 0 ]; do
  case "$1" in
    --profile)
      case "${2:-}" in
        full|circuit-lite) PROFILES+=("$2") ;;
        *) echo "error: --profile must be full or circuit-lite" >&2; exit 2 ;;
      esac
      shift 2
      ;;
    --simd) TARGETS+=(simd); shift ;;
    --baseline) TARGETS+=(baseline); shift ;;
    --out)
      OUT="${2:-}"
      [ -n "$OUT" ] || { echo "error: --out needs a path" >&2; exit 2; }
      shift 2
      ;;
    -h|--help) usage; exit 0 ;;
    -*)
      echo "error: unknown option $1" >&2
      usage >&2
      exit 2
      ;;
    *)
      # Backwards compatibility: the first positional argument was the out dir.
      if [ -z "$OUT" ]; then
        OUT="$1"
      else
        echo "error: unexpected argument $1" >&2
        exit 2
      fi
      shift
      ;;
  esac
done
[ -n "$OUT" ] || OUT="$HERE"
[ ${#PROFILES[@]} -gt 0 ] || PROFILES=(full)
[ ${#TARGETS[@]} -gt 0 ] || TARGETS=(baseline simd)

WASM_OPT_FLAGS=(
  -O3
  --strip-debug
  --enable-simd
  --enable-bulk-memory
  --enable-mutable-globals
  --enable-nontrapping-float-to-int
  --enable-reference-types
  --enable-sign-ext
  --enable-multivalue
  --enable-extended-const
  --enable-relaxed-simd
)

if ! command -v "$WASM_OPT" >/dev/null 2>&1; then
  echo "error: wasm-opt not found (install Binaryen or set WASM_OPT=...)" >&2
  exit 1
fi

build() {
  local profile="$1" target="$2"
  local outdir rustflags features
  case "$profile:$target" in
    full:baseline) outdir="$OUT/pkg" rustflags="" features=(--features full) ;;
    full:simd) outdir="$OUT/pkg-simd" rustflags="-C target-feature=+simd128" features=(--features full) ;;
    circuit-lite:baseline) outdir="$OUT/pkg-lite" rustflags="" features=() ;;
    circuit-lite:simd) outdir="$OUT/pkg-lite-simd" rustflags="-C target-feature=+simd128" features=() ;;
  esac
  echo "== building $profile/$target -> $outdir"
  RUSTFLAGS="$rustflags" cargo build --manifest-path "$ROOT/Cargo.toml" \
    --profile wasm-release --target wasm32-unknown-unknown \
    --no-default-features "${features[@]}" -p zym-wasm
  mkdir -p "$outdir"
  wasm-bindgen --target nodejs --out-dir "$outdir" \
    "$TARGET/wasm32-unknown-unknown/wasm-release/zym_wasm.wasm"
  cp "$outdir/zym_wasm_bg.wasm" "$outdir/zym_wasm_bg.raw.wasm"
  "$WASM_OPT" "${WASM_OPT_FLAGS[@]}" \
    "$outdir/zym_wasm_bg.wasm" -o "$outdir/zym_wasm_bg.wasm.opt"
  mv "$outdir/zym_wasm_bg.wasm.opt" "$outdir/zym_wasm_bg.wasm"
  printf '   %s: raw %s B -> opt %s B\n' "$outdir/zym_wasm_bg.wasm" \
    "$(stat -c%s "$outdir/zym_wasm_bg.raw.wasm")" \
    "$(stat -c%s "$outdir/zym_wasm_bg.wasm")"
}

for profile in "${PROFILES[@]}"; do
  for target in "${TARGETS[@]}"; do
    build "$profile" "$target"
  done
done

echo "done"
