# `zym-wasm` size & runtime baseline (2026-12)

Read-only profiling baseline for `crates/zym-wasm`, measured on 2026-12-02.
Every number below was produced from a clean `wasm32-unknown-unknown` release
build of this tree; no source file, manifest, lockfile or test was modified.
Raw artifacts and scripts live in `$HOME/.cache/zym_wasm_prof/`.

- `rustc 1.100.0` / `cargo 1.100.0`
- Node.js `v22.20.0`
- `wasm-bindgen 0.2.130` (matches `=0.2.130` in `crates/zym-wasm/Cargo.toml`)
- Binaryen `wasm-opt version 123`, `twiggy 0.8.0`, `wasm-tools 1.263.0`

## 0. Build matrix and methodology

| variant | build | post-processing |
|---|---|---|
| `baseline-raw` | `--release`, `wasm32-unknown-unknown` | none (this **is** the shipped artifact) |
| `baseline-O3` | same | `wasm-opt -O3 --strip-debug` |
| `baseline-Oz` | same | `wasm-opt -Oz --strip-debug` |
| `simd128-raw` | `RUSTFLAGS=-C target-feature=+simd128` | none |
| `simd128-O3` | same | `wasm-opt -O3 --strip-debug --enable-simd` |
| `simd128-Oz` | same | `wasm-opt -Oz --strip-debug --enable-simd` |
| `symbols` | `+simd128` + `CARGO_PROFILE_RELEASE_DEBUG=true`, `wasm-bindgen --keep-debug` | `wasm-tools strip` (drops DWARF, keeps the `name` section) for profiling only |
| `*-O3-names`, `*-Oz-names` | as `-O3` / `-Oz`, plus `wasm-opt -g` | keeps function names for the per-crate cross-checks and instruction audit; **not** used for size numbers |

Commands (all paths outside the git tree):

```bash
export PATH="$HOME/.local/node/bin:$PATH"
export TMPDIR="$HOME/.cache/zym_wasm_prof"
export CARGO_TARGET_DIR="$HOME/.cache/zym_wasm_prof/target-<variant>"
cargo build --target wasm32-unknown-unknown --release -p zym-wasm
wasm-bindgen --target nodejs --out-dir "$OUT/<variant>/pkg" \
  "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/zym_wasm.wasm"
wasm-opt -O3| -Oz ... "$OUT/<variant>/pkg/zym_wasm_bg.wasm" -o ...
```

`baseline-raw/pkg/zym_wasm_bg.wasm` is byte-identical to the checked-in
`crates/zym-wasm/pkg/zym_wasm_bg.wasm` (md5 `2465a6693ca6fdc6bd0adf1630c06411`,
5,170,301 bytes), so this baseline describes the artifact users actually get.

Measurement notes:

- Tooling inventory: `wasm-bindgen 0.2.130` was already present; `wasm-opt`
  (Binaryen 123) was unpacked under `$HOME/.cache/zym_wasm_prof/tools/`,
  `twiggy 0.8.0` and `wasm-tools 1.263.0` were installed into `~/.cargo/bin`.
  `wasm-objdump` was **not** available; section and instruction audits use
  `wasm-tools print` plus a direct parser of the `name` + `code` sections, so
  every function byte count is exact.
- Function/byte attribution parses the `name` + `code` sections directly; body
  bytes are the exact per-function payload (locals + instructions), cross-checked
  against `twiggy top` (differences are the 1–4 byte size-prefix LEBs).
- `wasm-opt` runs *after* `wasm-bindgen`, i.e. on the same file the JS glue loads.
- Timing: warm-up + median; 40 iterations for sweep kernels, 20 for one-shot,
  5–30 for short symbolic kernels. Sub-0.1 ms kernels are noisy (±20–40%) and
  are reported for completeness only.
- `memory.buffer.byteLength` is exact; `memory.grow()` executed *inside* Wasm is
  not observable from JS (it is the `memory.grow` instruction, not the JS
  `WebAssembly.Memory.prototype.grow` method), so growth is reported as the
  exact size trajectory plus the static grow-site count.

## 1. Dimension A — binary size and composition

### 1.1 Artifact sizes (bytes)

| variant | wasm | gzip -9 | brotli q11 | JS glue | `.d.ts` |
|---|---:|---:|---:|---:|---:|
| `baseline-raw` (shipped) | 5,170,301 | 1,817,321 | 1,215,132 | 70,285 | 18,002 |
| `baseline-O3` | 4,045,220 | 1,723,647 | 1,180,021 | 70,285 | 18,002 |
| `baseline-Oz` | 4,006,154 | 1,725,445 | 1,182,369 | 70,285 | 18,002 |
| `simd128-raw` | 5,220,816 | 1,812,759 | 1,218,293 | 70,285 | 18,002 |
| `simd128-O3` | 4,110,443 | 1,719,787 | **1,177,668** | 70,285 | 18,002 |
| `simd128-Oz` | 4,071,543 | 1,720,550 | 1,181,328 | 70,285 | 18,002 |

Cargo's own pre-bindgen output is 5,860,182 (`baseline`) / 5,909,236 (`simd128`).

Observations:

- `wasm-opt` removes 1,125,081 bytes (21.7%) from the raw file. Of that,
  541,725 bytes is the `name` custom section alone — the current shipped build
  carries full function names.
- `-Oz` is 39,066 bytes (1.0%) smaller than `-O3` raw, but under gzip the two
  are within 2 KB and under brotli `-Oz` is 2,348 bytes *larger*. **`-Oz` buys
  effectively nothing over `-O3` here.**
- `+simd128` costs **+50,515 bytes raw (+1.0%)** and +3,161 bytes brotli
  (+0.3%); the gzip size is actually 4,562 bytes *smaller*. It is almost
  entirely autovectorized Malachite FFT code (§3.3): 34,193 of the module's
  34,768 `f64x2.*` instructions live in `malachite_nz`.
- Best compressed size is `simd128-O3` (1,177,668 brotli), 2,353 bytes smaller
  than `baseline-O3` despite a larger raw file.

### 1.2 Section breakdown (bytes)

| section | raw | `-O3` | `-Oz` | simd raw | simd `-O3` | simd `-Oz` |
|---|---:|---:|---:|---:|---:|---:|
| file | 5,170,301 | 4,045,220 | 4,006,154 | 5,220,816 | 4,110,443 | 4,071,543 |
| Type | 1,732 | 1,483 | 1,528 | 1,740 | 1,491 | 1,536 |
| Import | 1,437 | 1,420 | 1,420 | 1,437 | 1,420 | 1,420 |
| Function | 4,079 | 2,599 | 2,674 | 4,078 | 2,600 | 2,674 |
| Table | 11 | 11 | 11 | 11 | 11 | 11 |
| Memory | 3 | 3 | 3 | 3 | 3 | 3 |
| Global | 31 | 31 | 31 | 31 | 31 | 31 |
| Export | 3,517 | 3,517 | 3,517 | 3,517 | 3,517 | 3,517 |
| Element | 735 | 734 | 734 | 731 | 730 | 730 |
| **Code** | 3,806,187 | 3,491,257 | 3,452,071 | 3,856,933 | 3,556,603 | 3,517,584 |
| Code body bytes | 3,799,409 | 3,486,580 | 3,447,391 | 3,850,161 | 3,551,925 | 3,512,903 |
| **Data** | **810,524** | **543,830** | **543,830** | 810,396 | 543,702 | 543,702 |
| Custom (all) | 541,998 | 288 | 288 | 541,892 | 288 | 288 |
| defined funcs | 3,861 | 2,557 | 2,627 | 3,859 | 2,557 | 2,626 |

Custom sections in the raw build: `name` 541,725 + `producers` 125 +
`target_features` 148. The `-O3`/`-Oz` builds keep only `producers` +
`target_features`.

### 1.3 Data section audit

- Raw: **810,524 bytes = 15.7% of the file**, in 2 data segments with payloads
  808,936 + 1,568 bytes (the remaining 20 bytes are segment headers).
- The 808,936-byte `.rodata` blob is **43.4% zero bytes** (351,259) and only
  25.3% printable (204,993). Directly identified contents: a `u64` prime table
  (the consecutive primes 2, 3, 5 … 47 appear as little-endian `u64` at blob
  offset 62,904), 16 zero runs ≥ 1 KiB totalling 262,218 bytes (seven runs of
  16,390 — large zero-initialised tables/buffers), and the strings below.
- 1,402 printable runs ≥ 8 chars totalling 67,969 bytes. Largest: 961 bytes of
  concatenated error/identifier text (`grevlex`, `solveSystem() equations`, …),
  749 bytes of the embedded WGSL evaluator template, 703 bytes of API-name
  strings, 630 bytes of `std::io` error names, 339/296/293 bytes of WGSL
  helpers and parser errors, 267 bytes of trig-rule strings.
- `wasm-opt` drops the encoded Data section to **543,830 bytes (−32.9%)** and
  emits 389 data segments instead of 2. The shrink is consistent with
  zero-run packing (the main segment is 43.4% zeros); because the removed bytes
  are zeros, the compressed saving is much smaller (gzip 1,817,321 → 1,723,647,
  −5.2% for the whole raw→`-O3` delta, which also removes the compressible
  541 KB name section).

### 1.4 Crate / subsystem breakdown

Exact code-body bytes from the `symbols` build (3,848,693 bytes of code body;
percentages are of that total). The `-Oz` column is the names-retained
**baseline** `-Oz` cross-check (code body 3,447,391 bytes). The SIMD `-Oz` build
is 65,512 bytes larger in total: +60,716 in Malachite and the other crates net
+4,796, so the distribution is materially the same. Inlining moves code into
callers, so this is "where the bytes physically live", not "who asked for
them".

| subsystem | symbols bytes | % | `-Oz` bytes | `-Oz` % |
|---|---:|---:|---:|---:|
| `malachite_nz` + `malachite_base` | 725,602 | 18.85% | 602,664 | 17.48% |
| `zym_factor` | 480,556 | 12.49% | 465,176 | 13.49% |
| `core::slice` (sort machinery) | 414,526 | 10.77% | 372,661 | 10.81% |
| `zym_poly` | 280,673 | 7.29% | 235,980 | 6.85% |
| `zym_rules` | 256,209 | 6.66% | 191,926 | 5.57% |
| `zym_linalg` | 228,312 | 5.93% | 88,561 | 2.57% |
| `zym_calculus` | 215,362 | 5.60% | 237,120 | 6.88% |
| `zym_groebner` | 154,810 | 4.02% | 91,411 | 2.65% |
| `zym_syntax` | 146,630 | 3.81% | 127,177 | 3.69% |
| `zym_jit` | 126,301 | 3.28% | 105,606 | 3.06% |
| `zym_core::arena` | 113,715 | 2.95% | 100,042 | 2.90% |
| `hashbrown` | 77,198 | 2.01% | 41,804 | 1.21% |
| `zym_core::mp` (BigFloat/evalf) | 76,667 | 1.99% | 53,079 | 1.54% |
| `rayon` / `crossbeam` | 67,026 | 1.74% | 67,526 | 1.96% |
| `zym_wasm` | 63,522 | 1.65% | 122,077 | 3.54% |
| `wasm_bindgen`/`js_sys` + export shims | 10,510 | 0.27% | 277,908 | 8.06% |
| `core::ptr` | 54,941 | 1.43% | 23,397 | 0.68% |
| `alloc::collections` | 39,364 | 1.02% | 26,807 | 0.78% |
| `zym_core::coeff` | 37,473 | 0.97% | 30,761 | 0.89% |
| `alloc::vec` | 25,506 | 0.66% | — | — |
| `core::num` | 21,668 | 0.56% | 17,216 | 0.50% |
| `compiler_builtins` | 21,526 | 0.56% | 15,009 | 0.44% |
| `core::fmt` | 19,506 | 0.51% | 16,225 | 0.47% |
| `smallvec` | 18,990 | 0.49% | 12,293 | 0.36% |
| `alloc::raw_vec` | 16,520 | 0.43% | — | — |
| `core::iter` | 11,361 | 0.30% | — | — |
| `zym_core::canonical` | 9,406 | 0.24% | — | — |
| `zym_core::parallel` | 7,609 | 0.20% | — | — |
| `parking_lot` | 7,411 | 0.19% | — | — |
| `dlmalloc` (allocator) | 7,394 | 0.19% | — | — |
| `core::str` | 6,092 | 0.16% | — | — |
| `std::sync` | 4,970 | 0.13% | — | — |
| `wasm_bindgen` / `js_sys` | 4,683 | 0.12% | — | — |
| `std::panicking` + `core::panicking` | 2,529 | 0.07% | — | — |
| `alloc::fmt` | 705 | 0.02% | — | — |

Notes:

- **Formatting and panic bloat is negligible**: `core::fmt` 0.51%, panicking
  0.07%, `alloc::fmt` 0.02%. Panic strings live in Data, not code.
- `malachite_q` is **not** in the Wasm graph: the workspace depends only on
  `malachite-nz` 0.15 (+ `malachite-base` as its dependency), so all 725,602
  bytes of Malachite code are `malachite_nz` integer arithmetic and its
  `malachite_base` helpers.
- `rayon`/`crossbeam` (67,026 bytes, 1.74%) is dead weight in a single-threaded
  Wasm build; it is linked but never spawns.
- `-Oz` shifts ~275 KB into the export-shim bucket because wasm-bindgen export
  shims are outlined and renamed (`solveSystem externref shim …`,
  `zymexpr_evalfMp …`); `wasm-opt`'s function merging/dedup then attributes the
  merged code to one surviving name. `zym_linalg` drops 61%
  (228,312→88,561 bytes) through that merging, while `zym_factor` barely moves
  (480,556→465,176 bytes, −3.2%).

### 1.5 Top 30 largest functions (`symbols` build)

| # | bytes | function |
|---:|---:|---|
| 1 | 41,440 | `malachite_nz::natural::arithmetic::mul::fft::baseline::body::sd_fft_moth_trunc_block` |
| 2 | 27,852 | `zym_groebner::fglm::fglm_q_matrices` |
| 3 | 27,123 | `malachite_nz::…::radix_4_moth_inv_trunc_block` |
| 4 | 22,386 | `zym_poly::roots::isolate_real_roots` |
| 5 | 21,250 | `zym_factor::modular_factor::try_one_prime` |
| 6 | 20,091 | `zym_factor::factor_z::factor_univariate_z` |
| 7 | 19,075 | `<zym_jit::ir::Lowering>::run` |
| 8 | 18,369 | `malachite_nz::…::apply_mpn_to_fft_func_5_116` |
| 9 | 17,327 | `zym_calculus::integrate::integrate_local` |
| 10 | 17,128 | `malachite_nz::…::apply_mpn_to_fft_func_6_140` |
| 11 | 16,857 | `zym_syntax::latex_fmt::expand_into` |
| 12 | 16,593 | `zym_syntax::infix_fmt::expand_into` |
| 13 | 16,511 | `zym_linalg::symbolic::solve_rat_sparse` |
| 14 | 16,327 | `malachite_nz::…::apply_mpn_to_fft_func_8_188` |
| 15 | 15,800 | `malachite_nz::…::apply_mpn_to_fft_func_7_164` |
| 16 | 15,090 | `<zym_core::arena::Arena>::facts_of` |
| 17 | 14,938 | `zym_calculus::sum::gosper_local` |
| 18 | 14,628 | `zym_core::mp::evalf::eval_pass` |
| 19 | 14,416 | `core::slice::sort::stable::quicksort::…<usize, sort_by_key<(u64,usize), zym_factor::factor_mpoly::…>>` |
| 20 | 13,781 | `zym_linalg::int_forms::snf` |
| 21 | 13,434 | `zym_poly::resultant::zresultant_bivariate_modular` |
| 22 | 13,218 | `<zym_jit::wgsl_codegen::Emitter>::emit_body` |
| 23 | 12,869 | `zym_factor::hensel::hensel_lift_multivariate_flat` |
| 24 | 12,644 | `<zym_poly::mpoly::NmodMPoly>::divides` |
| 25 | 12,359 | `zym_poly::mul::array::mul_array_with_max` |
| 26 | 12,292 | `zym_linalg::dense::solve::solve_fflu` |
| 27 | 12,128 | `zym_jit::cpe::plan` |
| 28 | 12,066 | `zym_rules::solve::solve_expr_inner` |
| 29 | 11,930 | `zym_linalg::symbolic::charpoly_coeffs` |
| 30 | 11,886 | `zym_linalg::symbolic::det` |

Malachite FFT accounts for 6 of the top 20 functions; `zym_jit`'s largest
single functions are the lowering pass (`Lowering::run`, 19,075) and WGSL
emission (`emit_body`, 13,218), i.e. compile-time/string work, not the numeric
kernel.

### 1.6 Top 15 monomorphization bloaters (`symbols` build)

| bytes | % of code | instantiations | base symbol |
|---:|---:|---:|---|
| 155,607 | 4.04% | 36 | `core::slice::sort::stable::quicksort::quicksort::` |
| 68,877 | 1.79% | 19 | `core::slice::sort::unstable::quicksort::quicksort::` |
| 66,957 | 1.74% | 36 | `core::slice::sort::stable::drift::sort::` |
| 49,573 | 1.29% | 39 | `::reserve_rehash::` (hashbrown) |
| 41,440 | 1.08% | 1 | `malachite_nz::…::sd_fft_moth_trunc_block` |
| 33,491 | 0.87% | 167 | `core::ptr::drop_glue::` |
| 32,268 | 0.84% | 30 | `::insert` (hashbrown) |
| 27,852 | 0.72% | 1 | `zym_groebner::fglm::fglm_q_matrices` |
| 27,123 | 0.70% | 1 | `malachite_nz::…::radix_4_moth_inv_trunc_block` |
| 23,920 | 0.62% | 4 | `::run` (`Lowering`/WGSL) |
| 22,386 | 0.58% | 1 | `zym_poly::roots::isolate_real_roots` |
| 21,250 | 0.55% | 1 | `zym_factor::modular_factor::try_one_prime` |
| 20,795 | 0.54% | 13 | `::add` |
| 20,718 | 0.54% | 2 | `::divides` |
| 20,091 | 0.52% | 1 | `zym_factor::factor_z::factor_univariate_z` |

Aggregated families (exact, by symbol prefix):

| family | bytes | % of code |
|---|---:|---:|
| `core::slice::sort*` (all sort instantiations) | **411,481** | **10.69%** |
| — of which `sort::stable` | 228,958 | 5.95% |
| — of which `sort::unstable` | 92,696 | 2.41% |
| `reserve_rehash` | 51,286 | 1.33% |
| `drop_glue` | 51,930 | 1.35% |
| `malachite` (all) | 725,602 | 18.85% |
| — Malachite FFT | **395,031** | **10.26%** |

`twiggy monos` agrees with the grouping within its size-prefix/name accounting
(stable quicksort 155,715 vs 155,607 B; driftsort 67,065 vs 66,957 B).

### 1.7 Dominators and feature-gating estimate

`twiggy dominators -r 30` top 15 rows (symbols build; indentation shows nested
retained subtrees), plus the trailing unreachable-data row:

```
 Retained Bytes │ Retained % │ Dominator Tree
       540,584 │     10.36% │ "function names" subsection
       360,447 │      6.91% │ malachite_nz::…::mpn_ctx_mpn_mul
        93,908 │      1.80% │   ⤷ …::sd_fft_trunc
        64,576 │      1.24% │       ⤷ …::sd_fft_trunc_internal
        44,316 │      0.85% │           ⤷ …::sd_fft_trunc_block
        41,456 │      0.79% │               ⤷ …::sd_fft_moth_trunc_block
            12 │      0.00% │                   ⤷ type[66]: (9 params) -> nil
         8,628 │      0.17% │           ⤷ …::sd_fft_no_trunc_internal
         2,910 │      0.06% │               ⤷ …::sd_fft_basecase_7_0
         7,558 │      0.14% │           ⤷ …::sd_fft_no_trunc_block
         2,919 │      0.06% │               ⤷ …::sd_fft_basecase_8_0
         7,410 │      0.14% │       ⤷ …::sd_fft_basecase_5_0
         5,792 │      0.11% │       ⤷ …::sd_fft_basecase_5_1
         2,994 │      0.06% │       ⤷ …::sd_fft_basecase_4_0
         2,920 │      0.06% │       ⤷ …::sd_fft_basecase_6_0
       809,001 │     15.50% │ [14 Unreachable Items]  ← the .rodata data segment
```

The single largest code dominator is `mpn_ctx_mpn_mul`: **360,447 bytes
(6.91% of the whole file)** are reachable only through Malachite's FFT big-int
multiplication.

Exact call-graph savings (direct `call` edges; 3,889 reachable nodes = 3,864
defined functions + 25 imported stubs; element-table targets treated
conservatively as roots; 2 unreachable defined functions totalling 72 bytes):

| gated feature | own functions | direct bytes | exclusive saved bytes | % of code |
|---|---:|---:|---:|---:|
| `zym_groebner` (groebner + solveSystem) | 68 | 154,810 | 296,058 | 7.69% |
| `zym_calculus` (diff/series/limit/integrate) | 151 | 215,362 | 458,347 | 11.91% |
| both (mp kept) | 219 | 370,172 | **754,405** | **19.60%** |
| `zym_core::mp` | 67 | 77,559 | 2,591,509 | 67.33% |
| all three | 286 | 447,731 | 2,591,744 | 67.34% |

- **A `circuit-lite` build without Gröbner and calculus saves 754 KB of code
  (19.6%)**, with 621 functions removed. The groebner subtree is
  `fglm_q_matrices` (27.8 KB) + `solve_poly_system_expr` retaining 124,402
  bytes; calculus pulls in `zym_poly::resultant`, `zym_linalg::dense`, `roots`
  and `series` helpers that are otherwise unused. Data savings are not
  attributed per feature (the `.rodata` blob is shared and only 67,969 bytes of
  it are printable strings), so the 19.6% is a code-only lower bound.
- The `mp` row is **not** a realistic feature gate: static reachability says
  93 of the entry roots (exports + element-table closures) transitively reach
  `zym_core::mp` because numeric constant folding goes through
  `mp::float::normalize` (`Arena::fold_numeric` → `mp::float::normalize` on the
  `parse` and `simplifyBatch` paths, and `mp::float::round_shift` on the
  `compile` path). Deleting `mp` would require replacing float normalisation
  first, so treat 67% as an upper bound, not a backlog item.

## 2. Dimension B — runtime performance (Node.js v22)

### 2.1 Cold start (fresh subprocess, median of 5)

The wasm-bindgen `nodejs` glue performs `fs.readFileSync` + `new
WebAssembly.Module` + `new WebAssembly.Instance` inside `require()`, so the
`require` column is the realistic module load. The standalone async
`WebAssembly.compile` column measures the compile step independently on the same
bytes; adding all columns would double-count read+compile.

| variant | `readFileSync` | standalone `WebAssembly.compile` | `require` (read+sync compile+instantiate) | `new ZymContext()` | **cold load = require + context** |
|---|---:|---:|---:|---:|---:|
| `baseline-O3` | 2.211 ms | 6.671 ms | 6.848 ms | 0.693 ms | **7.541 ms** |
| `baseline-Oz` | 2.104 ms | 6.527 ms | 6.587 ms | 0.681 ms | **7.268 ms** |
| `simd128-O3` | 2.339 ms | 6.972 ms | 7.065 ms | 0.696 ms | **7.761 ms** |
| `simd128-Oz` | 2.012 ms | 7.128 ms | 7.003 ms | 0.688 ms | **7.691 ms** |

Module compilation dominates the load (the synchronous `new WebAssembly.Module`
inside `require` costs ~4.5–5 ms on top of the ~2.1 ms read);
`new ZymContext()` adds only ~0.7 ms. The 4.0 MB module compiles in
~6.5–7.1 ms via the standalone async API.

### 2.2 Numeric kernels (100k points, median ms)

| kernel | `baseline-O3` | `baseline-Oz` | `simd128-O3` | `simd128-Oz` | SIMD Δ |
|---|---:|---:|---:|---:|---:|
| complex AoS `runParams` (3 outputs) | 7.288 | 7.340 | **5.440** | 5.654 | **−25.4%** |
| complex SoA `runParams` | 7.006 | 7.031 | **5.279** | 5.669 | **−24.7%** |
| complex SoA `runComplexParams` | 7.024 | 7.056 | **5.329** | 5.641 | −24.1% |
| complex AoS one-shot `evalComplex` | 9.546 | 9.364 | **7.610** | 7.893 | −20.3% |
| real `runParams`, rational | 0.961 | 0.959 | 0.972 | 0.960 | +1.1% |
| real `runParams`, transcendental | **6.002** | 6.042 | 6.367 | 6.365 | +6.1% |
| **pure-JS V8 reference** (same 6 planes) | **0.961** | 0.967 | 0.977 | 0.942 | +1.7% |

- **Wasm vs V8 gap on the complex RLC sweep: 7.6× (AoS) / 7.3× (SoA) for
  `baseline-O3`; 5.6× / 5.4× with SIMD** (each variant against its own pure-JS
  reference). The pure-JS loop is the exact same `Float64Array` arithmetic,
  writing all six output planes, so this is a fair interpreter-vs-JIT
  comparison.
- The real rational sweep is at parity with V8 (0.96 ms), which isolates the
  gap to the complex-division path, not to generic interpretation overhead.
- Transcendentals are *slower* with `+simd128` (+6.1%) — LLVM autovectorises
  the Malachite FFT but the libm `sin/cos/exp/log` calls stay scalar and the
  larger code perturbs inlining.
- `-Oz` is performance-neutral to slightly worse than `-O3` everywhere; the
  only meaningful axis is SIMD.

### 2.3 `compile()` latency

| DAG size | `baseline-O3` | `baseline-Oz` | `simd128-O3` | `simd128-Oz` |
|---|---:|---:|---:|---:|
| 10 ops | 0.0286 | 0.0297 | 0.0267 | 0.0263 |
| 50 ops | 0.0875 | 0.0854 | 0.0680 | 0.0718 |
| 500 ops | 0.5002 | 0.5159 | 0.4608 | 0.4939 |

Compilation is linear (~1 µs/op at 500 ops) and negligible against any sweep.

### 2.4 Symbolic / MNA kernels (median ms)

| kernel | `baseline-O3` | `baseline-Oz` | `simd128-O3` | `simd128-Oz` |
|---|---:|---:|---:|---:|
| `simplifyBatch` 10k expressions | 20.686 | 22.125 | 21.537 | 20.600 |
| expand 3-stage RC denominator | 0.0131 | 0.0135 | 0.0132 | 0.0137 |
| expand 4-stage RC denominator | 0.0190 | 0.0198 | 0.0191 | 0.0201 |
| cancel 4-stage / 2-stage | 0.0017 | 0.0018 | 0.0016 | 0.0017 |
| factor expanded 2-stage RC | 4.066 | 4.038 | 4.094 | 4.009 |
| factor expanded 3-stage RC | 0.131 | 0.126 | 0.131 | 0.129 |
| det 3×3 RC | 0.064 | 0.062 | 0.064 | 0.065 |
| solve 3×3 RC | 0.121 | 0.100 | 0.128 | 0.103 |
| det 4×4 RLC | 0.324 | 0.322 | 0.299 | 0.286 |
| solve 4×4 RLC | 0.138 | 0.142 | 0.155 | 0.139 |
| **det 6×6 2-stage active** | **988.4** | **1007.6** | **1013.0** | **1011.2** |
| solve 6×6 2-stage active | 0.324 | 0.339 | 0.307 | 0.308 |
| det 7×7 5-stage RC ladder | 18.15 | 18.67 | 18.16 | 20.10 |
| solve 7×7 5-stage RC ladder | 1.040 | 1.080 | 1.022 | 1.053 |
| `evalfMp(40)` π | 0.0053 | 0.0056 | 0.0059 | 0.0065 |
| `evalfMp(40)` `sqrt(1e40+1)-1e20` | 0.0084 | 0.0080 | 0.0082 | 0.0082 |
| `evalfMp(40)` 20-term Bode dB | 0.066 | 0.060 | 0.062 | 0.061 |
| diff rational | 0.0060 | 0.0061 | 0.0058 | 0.0066 |
| series `sin(x)` order 5 | 0.0101 | 0.0124 | 0.0127 | 0.0139 |
| limit `A→∞` rational | 0.053 | 0.031 | 0.032 | 0.063 |
| groebner lex `x²+y²−1, x−y` | 0.038 | 0.049 | 0.048 | 0.082 |

Highlights:

- **`det` on the 6×6 symbolic MNA matrix is a 1-second outlier** (55× the
  7×7 det). A dedicated profile (3 iterations, 3,911 samples) shows it is not
  linear algebra: 38.9% inclusive in `zym_factor::zippel::zippel_primitive`,
  27.4% allocator, 7.5% `u128` emulation, with `NmodMPoly::divides`,
  `MPolyCtx::pack/unpack` and `memcmp` filling the rest. The determinant of
  this particular rational-function matrix is factored via Zippel over a finite
  field.
- `factor` on the expanded 2-stage RC polynomial (4.07 ms) is 31× slower than
  the 3-stage one (0.13 ms) — a second algorithmic cliff worth a look.
- Sub-0.1 ms rows (series/limit/groebner) vary ±40% run-to-run; use them only
  as order-of-magnitude.

### 2.5 Wasm linear memory

| measurement | bytes |
|---|---:|
| after `require` + `new ZymContext()` | 11,010,048 (10.50 MiB) |
| after creating the 100k sweep sessions | 19,922,944 (19.00 MiB) |
| peak during the symbolic suite | 40,304,640 (38.44 MiB) |
| final | 40,304,640 (38.44 MiB) |

The trajectory is monotone with no shrinkage and no final trim. The symbolic
suite grew memory from 19.0 to 38.4 MiB, but the growth executes inside Wasm's
`memory.grow` instruction, which is not observable as JS
`WebAssembly.Memory.prototype.grow` calls; the sampled grow count is therefore
0 and the exact number of growth steps cannot be recovered from JS. There is
exactly **1 static `memory.grow` site** in the module, inside
`<dlmalloc::sys::System as dlmalloc::Allocator>::alloc`. Budget 40 MiB of
linear memory for this workload mix.

## 3. Dimension C — V8 CPU profiles and instruction audit

Profiles were taken with `node --cpu-prof` (1 kHz, default interval) against the
`symbols` build (`+simd128`, names retained), 2.5 s per workload:
2,304 / 2,286 / 2,536 samples for workloads 1/2/3 respectively.

### 3.1 Workload 1 — 100k × 3 complex Bode `runParams` (SoA)

Category shares of 2.559 s total:

| category | self time | share |
|---|---:|---:|
| `zym_jit::simd_eval` kernel | 1.402 s | **54.77%** |
| software `fma` (`compiler_builtins::math::libm_math::fma::fma`) | 0.723 s | **28.24%** |
| `__multi3` u128 emulation (all inside `fma`) | 0.189 s | 7.40% |
| `Instr8` interpreter (`interp::eval_unary_complex`) | 0.130 s | 5.10% |
| SIMD dispatch (`dispatch_multi`) | 0.013 s | 0.52% |
| JS ↔ Wasm boundary | 0.005 s | 0.21% |
| allocator | 0.002 s | 0.09% |
| other (non-Wasm housekeeping) | 0.086 s | 3.37% |
| Node runtime startup | 0.008 s | 0.30% |
| locks / atomics | 0 | 0.00% |

Top 20 self-time frames (row 8 is the `workload1.mjs` top-level setup; rows
11–20 are Node process startup / loader noise outside the 2.5 s loop, ~1.1%
combined):

| self % | total % | frame |
|---:|---:|---|
| 54.77 | 97.11 | `zym_jit::simd_eval::run_complex_range` |
| 27.94 | 35.21 | `compiler_builtins::math::libm_math::fma::fma` |
| 7.27 | 7.27 | `__multi3` |
| 4.75 | 41.95 | `zym_jit::interp::eval_unary_complex` |
| 1.55 | 36.89 | `fma` (second instantiation) |
| 0.52 | 97.97 | `simd_eval::dispatch_multi::<…eval_multi_complex_soa_into…>` |
| 0.39 | 0.39 | `fma` |
| 0.35 | 99.44 | `(anonymous)` (`workload1.mjs` top-level setup) |
| 0.34 | 0.34 | `interp::eval_unary_complex` (second instance) |
| 0.30 | 0.30 | `compiler_builtins::…::fma::fma` |
| 0.26 | 0.26 | `(program)` |
| 0.24 | 0.24 | `Module` |
| 0.13 | 0.13 | `__multi3` (second instance) |
| 0.11 | 0.11 | `read` |
| 0.09 | 0.09 | `__rustc::__rdl_alloc_zeroed` |
| 0.09 | 99.52 | `evaluate` |
| 0.05 | 0.05 | `initializeDeprecations` |
| 0.04 | 0.04 | `forceLoadHooks` |
| 0.04 | 0.04 | `js-to-wasm` |
| 0.04 | 0.09 | `compileForInternalLoader` |

`__multi3` callers: 100% from `fma` (7.27% + 0.13%). **The software FMA path,
including its u128 emulation, is 35.6% of the complex sweep.**

### 3.2 Workload 2 — symbolic circuit MNA (`solve` 6×6 & 7×7 + `cancel` + `factor`)

Category shares of 2.546 s total:

| category | self time | share |
|---|---:|---:|
| all other Wasm math/arena/poly work | 2.093 s | 82.18% |
| allocator (`dlmalloc`, `raw_vec`, `reserve`) | 0.294 s | **11.55%** |
| `u128` emulation (`__multi3`, `__udivti3`, `__umodti3`, `__divti3`) | 0.079 s | 3.11% |
| JS ↔ Wasm boundary | 0.060 s | 2.35% |
| GC | 0.013 s | 0.50% |
| Node runtime startup | 0.008 s | 0.31% |
| locks / atomics | 0 | 0.00% |

The profile is deliberately flat — the largest single function is only 3.65%
self. Instr8 interpreter and SIMD-eval frames are both **0%** here (this
workload is all symbolic/polynomial code, no sweep kernel), and locks/atomics
are **0%** as named frames:

| self % | total % | frame |
|---:|---:|---|
| 3.65 | 7.91 | `zym_core::canonical::with_ids::<ExprId, <Arena>::mul_impl::{closure}>` |
| 1.75 | 2.88 | `<zym_core::coeff::Coeff8>::mul` |
| 1.46 | 3.86 | `canonical::with_ids::<…mul_impl…>` (second instance) |
| 1.42 | 3.02 | `canonical::with_ids::<…mul_impl…>` (third instance) |
| 1.21 | 6.49 | `<zym_poly::mpoly::MPoly>::to_dag` |
| 1.01 | 5.26 | `zym_factor::zpoly::eval_rational_at_point` |
| 0.92 | 1.48 | `<zym_core::coeff::Coeff8>::mul` (second instance) |
| 0.89 | 1.19 | `<zym_poly::mpoly::MPoly>::divides_small_wide` |
| 0.88 | 2.80 | `<zym_core::arena::Arena>::add` |
| 0.87 | 4.00 | `zym_poly::mul::johnson::johnson_rows` |
| 0.79 | 1.75 | `zym_factor::modular_factor::eval_mod` |
| 0.79 | 1.13 | `<zym_poly::mpoly::MPoly>::divides_small_wide` (second instance) |
| 0.78 | 1.51 | `zym_poly::mul::johnson::push_lane` |
| 0.78 | 1.39 | `canonical::with_ids::<…mul_impl…>` (fourth instance) |
| 0.74 | 10.47 | `<zym_core::arena::Arena>::copy_expr_inner` |
| 0.73 | 0.73 | `<zym_core::arena::Arena>::flatten_into` |
| 0.73 | 6.75 | `zym_linalg::symbolic::ratfun_from_expr_mapped` |
| 0.69 | 0.69 | `<SmallVec<[u64; 4]> as Clone>::clone` |
| 0.69 | 0.96 | `<zym_core::arena::Arena>::intern_raw` |
| 0.69 | 1.42 | `<zym_core::arena::Arena>::pow_impl` |

Symbolic MNA cost is spread across arena interning, `Coeff8` arithmetic and
polynomial conversion; **allocator traffic (11.6%) is the largest identifiable
overhead**. `__multi3` callers are `Coeff8::mul`, `modular_factor::eval_mod`,
`factor_fp::rem`, `johnson_rows`, `NmodMPoly::divides`.

### 3.3 Workload 3 — `simplifyBatch` 10k expressions

Category shares of 2.813 s total:

| category | self time | share |
|---|---:|---:|
| JS ↔ Wasm boundary (incl. `Reflect.get` shim) | 1.380 s | **49.07%** |
| all other | 0.744 s | 26.45% |
| GC | 0.481 s | **17.11%** |
| allocator | 0.162 s | 5.76% |
| runtime | 0.044 s | 1.57% |
| formatting | 0.001 s | 0.04% |

Within Wasm frames only: 55.67% other, 29.11% boundary, 15.11% allocator.
**Only ~38% of wall time is Wasm self time, and ~56% of that self time is real
symbolic work** (the rest is boundary/allocator). u128 emulation, Instr8
interpreter and locks/atomics are **0%** in this workload — it is a pure
boundary/allocation workload.

| self % | total % | frame |
|---:|---:|---|
| 17.11 | 17.11 | `(garbage collector)` |
| 12.10 | 12.10 | `__wbg_get_…` closure in `zym_wasm.js` (`Reflect.get`) |
| 11.12 | 11.12 | `__wrap` (zym_wasm.js) |
| 4.63 | 16.19 | `<zym_rules::engine::Rewriter>::normalize` |
| 4.61 | 4.61 | `decodeUTF8` |
| 3.23 | 7.84 | `decode` (node:internal/encoding) |
| 2.70 | 39.57 | `zym_wasm::expr::live_ptr` |
| 2.61 | 10.45 | `getStringFromWasm0` |
| 2.56 | 15.81 | `wasm-to-js` |
| 1.72 | 2.47 | `RawTable<(ExprId, (ExprId, …))>` |
| 1.58 | 5.98 | `<Rewriter>::try_rewrite` |
| 1.42 | 2.52 | `__wbg___wbindgen_string_get_…` |
| 1.33 | 2.60 | `DiscriminationNet::candidates_gated_into` |
| 1.27 | 1.27 | `RawTable<(NetKey, SmallVec<…>)>` |
| 1.06 | 17.46 | `js_sys::Reflect::get` |
| 1.02 | 1.02 | `get` |
| 0.98 | 3.16 | `__wbg_zymexpr_free` |
| 0.97 | 11.42 | `__wbindgen_generic_…` |
| 0.82 | 1.67 | `dlmalloc::Dlmalloc::free` |

The `Reflect.get`/`__wrap`/`live_ptr`/`getStringFromWasm0` cluster is the
per-`ZymExpr` JS wrapper traffic for a 10,000-element `js_sys::Array`; it plus
GC is more than half of the benchmark.

### 3.4 Instruction histogram (`simd128-O3` build, `wasm-tools print`)

Names were retained for this scan with a separate `wasm-opt -O3 -g` copy (code
body 3,551,925 bytes — identical to `simd128-O3`; only the `name` section
differs). Whole module: **34,768 `f64x2.*`, 18,139 `v128.*`, 6,515 scalar
`f64.*`**.

| crate | `f64x2.*` | `v128.*` | `f64.*` |
|---|---:|---:|---:|
| `malachite_nz` | 34,193 | 3,510 | 2,496 |
| `core` | 0 | 4,086 | 229 |
| `zym_factor` | 0 | 1,916 | 253 |
| `zym_poly` | 318 | 1,246 | 482 |
| `compiler_builtins` | 0 | 0 | 1,535 |
| **`zym_jit`** | **142** | **334** | **897** |
| `zym_core` | 35 | 780 | 196 |
| `zym_calculus` | 0 | 969 | 0 |
| `zym_groebner` | 0 | 957 | 4 |
| `zym_wasm` | 0 | 788 | 61 |
| `zym_syntax` | 80 | 619 | 27 |
| `zym_linalg` | 0 | 478 | 0 |
| `rayon_core` | 0 | 506 | 0 |
| `zym_rules` | 0 | 325 | 0 |
| `hashbrown` | 0 | 231 | 4 |

- **34,193 of 34,768 `f64x2` instructions (98.4%) are autovectorized Malachite
  FFT code** — that is why `+simd128` grows the binary.
- In `zym_jit`, only **142 `f64x2.*` vs 897 scalar `f64.*` (13.7% of all
  FP-related instructions)**. Only 96 of the 142 SIMD ones are arithmetic
  (39 `mul`, 20 `add`, 13 `sub`, 11 `div`, 4 `abs`, 3 `neg`, 2 `sqrt`,
  2 `pmin`, 2 `pmax`); the rest are lane shuffles (34 `extract_lane`,
  3 `replace_lane`, 3 `splat`). On the scalar side, 172 are `f64.load`,
  139 `f64.store`, 131 `f64.const` and 139 `f64.mul`. The vector work is
  concentrated in two functions: `simd_eval::run_complex_range`
  (91 `f64x2` / 77 `v128` / 294 `f64`), `simd_eval::eval_multi_real_into`
  (50 / 78 / 222), then `interp::eval_unary_complex` (1 / 4 / 184).
- Most `v128.*` outside Malachite are `v128.load/store` bulk memory operations,
  not vector math. (Before `-O3` the `zym_jit` mix is 142 `f64x2` / 452 `v128`
  / 1,012 `f64`; the conclusions are unchanged.)

### 3.5 `u128`/libcall call sites by caller crate (`simd128-O3`, exact `call` counts)

| crate | `__multi3` | `__udivti3` | `__umodti3` | `__divti3` | `__muloti4` |
|---|---:|---:|---:|---:|---:|
| `malachite_nz` | 514 | 59 | 0 | 0 | 0 |
| `zym_factor` | 236 | 9 | 79 | 47 | 49 |
| `zym_linalg` | 132 | 5 | 19 | 2 | 2 |
| `zym_poly` | 85 | 8 | 13 | 6 | 18 |
| `zym_calculus` | 43 | 2 | 24 | 49 | 24 |
| `zym_core` | 41 | 5 | 21 | 25 | 35 |
| `zym_wasm` | 27 | 0 | 15 | 2 | 7 |
| `zym_rules` | 23 | 15 | 15 | 29 | 50 |
| `zym_syntax` | 14 | 0 | 0 | 0 | 3 |
| `zym_jit` | 9 | 0 | 9 | 0 | 0 |
| `zym_groebner` | 8 | 0 | 6 | 1 | 1 |
| module total (incl. shims) | **1,221** | **103** | **228** | **165** | **195** |

`__multi3` is by far the dominant emulated operation (1,221 sites); `zym_jit`
itself contains only 18 integer-division sites (9 `__umodti3` + 9 `__multi3`).
The pre-`-O3` build has 1,242 / 103 / 228 / 167 / 197 sites respectively, so
inlining shifts a few dozen sites between crates but not the ranking.

## 4. Evidence-ranked optimization backlog

Ranked by measured ROI. Every expected number is derived from the counts above,
not from a generic rule of thumb.

### 1. Remove software `fma` from the complex sweep (speed) — measured 35.6% of Workload 1

- Evidence: `compiler_builtins::math::libm_math::fma::fma` is 28.24% self plus
  7.40% `__multi3` inside it; 100% of `__multi3` samples have an `fma` caller.
  The scalar real sweep (no complex divide) is already at V8 parity (0.96 ms),
  so the gap is localised to complex division/reciprocal.
- Action: replace `f64::mul_add` with `a*b + c` in the complex
  divide/reciprocal path (`simd_eval::run_complex_range` and the
  `interp::eval_unary_complex` fallback), or implement Smith's complex
  division; keep `mul_add` only where double-rounding accuracy is required.
- Expected: up to **1.55× on the complex Bode sweep** (7.01 → ~4.5 ms SoA
  `baseline-O3`, or 5.28 → ~3.4 ms with SIMD, if the 35.6% is removed
  linearly). This is the single largest numeric win available.

### 2. Kill the per-expression JS boundary in `simplifyBatch` (speed) — measured ~66% non-Wasm

- Evidence: 49.07% JS boundary + 17.11% GC + 5.76% allocator; `__wrap` 11.12%,
  `Reflect.get` closure 12.10%, `live_ptr` 2.70%, `getStringFromWasm0` 2.61%,
  `decodeUTF8` 4.61%. Actual Wasm self time is 38% of the benchmark.
- Action: add a bulk entry point that takes a single packed `Uint32Array` of
  expression handles (or `Float64Array`) and returns ids, avoiding one JS object
  per expression; reuse a scratch `js_sys::Array` instead of allocating 10k
  wrappers; avoid string conversion entirely on the hot path.
- Expected: **up to 2× on `simplifyBatch`** (20.7 → ~10–12 ms for 10k
  expressions), with a proportional cut in GC pressure.

### 3. Consolidate sort monomorphizations (size) — measured 411,481 bytes / 10.69% of code

- Evidence: `core::slice::sort*` = 411,481 bytes (stable 228,958 + unstable
  92,696 + shared smallsort); 36 stable-quicksort + 36 drift-sort + 19
  unstable-quicksort instantiations. Plus `reserve_rehash` 51,286 bytes / 39
  instantiations and `drop_glue` 51,930 bytes / 167 instantiations.
- Action: route the many `sort_by*`/`sort_unstable_by*` call sites through a
  small number of concrete comparators (e.g. sort `usize` indices with a shared
  key enum, or use one `sort_unstable_by` with a `fn` pointer per family);
  deduplicate `HashMap` instantiations where the value type is identical.
- Expected: **~250–350 KB of code (6–9%)** removed. Even halving the sort
  family saves 200 KB, more than the entire `zym_groebner` crate.

### 4. Feature-gate `zym_groebner` + `zym_calculus` for a circuit build (size) — measured 754,405 bytes / 19.60%

- Evidence: exact call-graph removal of both crates (mp kept) makes 621
  functions unreachable: 754,405 bytes = 19.6% of code. Individually:
  groebner 296,058 bytes (7.69%), calculus 458,347 bytes (11.91%). Malachite
  FFT is a separate 360,447-byte dominator (6.91% of the file) if big-int
  FFT multiplication can be feature-disabled.
- Action: introduce `circuit-lite` features for `zym-wasm` that drop
  `groebner`/`solveSystem` and `diff`/`series`/`limit`/`integrate` exports
  (and their transitive helpers); measure the Data-section share separately.
- Expected: **−754 KB code (−19.6%)**, before Data and name-section savings;
  optionally another −360 KB by disabling Malachite's FFT multiplication for
  a build that never touches huge integers.

### 5. Complete SIMD coverage of the JIT complex kernels (speed) — measured 13.7% vectorization, −25% already

- Evidence: `+simd128` gives −25.4% / −24.7% on the complex sweeps (7.29→5.44,
  7.01→5.28 ms) but only 142 `f64x2` instructions (96 arithmetic) exist in
  `zym_jit` against 897 scalar `f64`; 5.10% of Workload 1 is still the scalar
  interpreter fallback `eval_unary_complex` (called from `run_complex_range`),
  and the complex divide inside it is scalar. The SIMD build costs +50,515
  bytes (+1.0%), almost all in autovectorized Malachite code, and is 6.1%
  *slower* on transcendental real sweeps.
- Action: implement complex division natively in `run_complex_range`
  (no interpreter call, no `fma`), and consider enabling `+simd128` only for
  the JIT kernel crate rather than the whole dependency graph to avoid the
  Malachite size/slowdown side effects.
- Expected: combine with item 1 for **~3.1 ms per 100k×3 SIMD sweep** (5.28 ms
  × (1 − 0.356 − 0.051)), i.e. 3.2× the V8 reference instead of today's 5.5×;
  without the Malachite autovectorization the size delta should turn negative.

## 5. Reproducibility & non-invasiveness

- All scripts and artifacts: `$HOME/.cache/zym_wasm_prof/`
  (`build_all.sh`, `postprocess.sh`, `bench_wasm.mjs`, `workload{1,2,3}.mjs`,
  `workload_det6.mjs`, `wasm_analyze.py`, `group_crates.py`, `callgraph.py`,
  `instr_hist.py`, `data_audit.py`, `parse_profiles.py`, `sizes.mjs`, `out/`,
  `prof/`, `wat/`, `twiggy/`).
- No production source, `Cargo.toml`, `Cargo.lock`, test or checked-in `pkg/`
  file was modified. `git status --short` after the run:

  ```
  ?? docs/perf/
  ```

  and `git diff --stat` is empty; the only untracked file is this report.
- The benchmark script is self-contained (Node builtins + the built package
  directory); `crates/zym-wasm/tests/node_suite.mjs` was not touched.
- The `baseline-raw` wasm is bit-identical to the checked-in
  `crates/zym-wasm/pkg/zym_wasm_bg.wasm`, so these numbers describe the current
  shipped artifact.
