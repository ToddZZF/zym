#!/usr/bin/env bash
# Rebuild crates/zym-wasm/pkg (baseline) and pkg-simd (+simd128) with the
# release pipeline used by the 2026-12 baseline:
#
#   cargo build --release  ->  wasm-bindgen  ->  wasm-opt -O3 --strip-debug
#
# `--strip-debug` removes the ~541 KB `name` custom section (and DWARF, when
# present); `wasm-opt`'s memory packing also shrinks the 810 KB Data section to
# ~544 KB. Both numbers were measured in docs/perf/wasm-baseline-2026-12.md.
#
# Requirements: rustup wasm32-unknown-unknown target, wasm-bindgen 0.2.130
# (must match the crate's `=0.2.130` pin), and Binaryen's `wasm-opt` (v116+).
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WASM_OPT="${WASM_OPT:-wasm-opt}"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
OUT="${1:-}"
FEATURES=(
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
  local name="$1" rustflags="$2" outdir="$3"
  echo "== building $name ($outdir)"
  RUSTFLAGS="$rustflags" \
    cargo build --manifest-path "$ROOT/Cargo.toml" --release \
      --target wasm32-unknown-unknown -p zym-wasm
  mkdir -p "$outdir"
  wasm-bindgen --target nodejs --out-dir "$outdir" \
    "$TARGET/wasm32-unknown-unknown/release/zym_wasm.wasm"
  "$WASM_OPT" -O3 "${FEATURES[@]}" \
    "$outdir/zym_wasm_bg.wasm" -o "$outdir/zym_wasm_bg.wasm.opt"
  mv "$outdir/zym_wasm_bg.wasm.opt" "$outdir/zym_wasm_bg.wasm"
  printf '   %s: %s bytes\n' "$outdir/zym_wasm_bg.wasm" \
    "$(stat -c%s "$outdir/zym_wasm_bg.wasm")"
}

if [ -n "$OUT" ]; then
  build baseline "" "$OUT/pkg"
  build simd128 "-C target-feature=+simd128" "$OUT/pkg-simd"
else
  build baseline "" "$HERE/pkg"
  build simd128 "-C target-feature=+simd128" "$HERE/pkg-simd"
fi

echo "done"
