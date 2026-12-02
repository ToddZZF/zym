# `zym-wasm` release packaging

The Node/browser packages under `pkg/` (baseline) and `pkg-simd/`
(`wasm32` `simd128`) are produced by `build-pkg.sh`:

```bash
# requires: rustup target add wasm32-unknown-unknown
#           cargo install wasm-bindgen --version 0.2.130
#           Binaryen's wasm-opt on PATH (or WASM_OPT=/path/to/wasm-opt)
./crates/zym-wasm/build-pkg.sh
```

The script runs the full release pipeline:

```text
cargo build --release -p zym-wasm
  -> wasm-bindgen --target nodejs
  -> wasm-opt -O3 --strip-debug --enable-simd ...
```

## Why every release must run `wasm-opt`

Measured on the 2026-12 baseline (`docs/perf/wasm-baseline-2026-12.md`):

| artifact | bytes |
|---|---:|
| wasm-bindgen output (no `wasm-opt`) | 5,170,301 |
| `wasm-opt -O3 --strip-debug` | 4,045,220 |
| … of the difference: `name` custom section | 541,725 |
| … Data section before / after memory packing | 810,524 / 543,830 |

A release that skips `wasm-opt` ships ~541 KB of function names and leaves the
Data section 267 KB larger than necessary. `-O3` and `-Oz` are equivalent here:
after brotli, `-Oz` was 2.3 KB *larger*, so the script uses `-O3`.

The wasm-bindgen version must stay in lockstep with the `=0.2.130` dependency
pin in `Cargo.toml`; a different CLI release changes the JS/Rust ABI.

## Tests

The public Node suite is `tests/node_suite.mjs`; the W1 boundary/bulk-handle
regressions are in `tests/w1_optimizations.mjs`:

```bash
ZYM_PKG=crates/zym-wasm/pkg node crates/zym-wasm/tests/node_suite.mjs
ZYM_PKG=crates/zym-wasm/pkg node crates/zym-wasm/tests/w1_optimizations.mjs
```
