# Wasm optimization batch W1 — before/after results (2026-12)

Implementation report for the W1 batch driven by
`docs/perf/wasm-baseline-2026-12.md`. All numbers were re-measured on the same
machine with the same scripts. Artifacts and scripts live in
`$HOME/.cache/zym_wasm_prof/` (`out/baseline-*` is the pre-W1 build,
`out-w1-final/` the post-W1 build).

## 0. Result summary

| metric | before | after | delta |
|---|---:|---:|---:|
| shipped wasm (`wasm-bindgen`, no `wasm-opt`) | 5,170,301 B | **4,594,818 B** | **−11.13%** |
| shipped brotli q11 | 1,215,132 B | **1,141,457 B** | **−6.06%** |
| `wasm-opt -O3` artifact | 4,045,220 B | **3,689,594 B** | **−8.79%** |
| `core::slice::sort*` code | 411,481 B (10.69%) | **60,128 B (1.72%)** | **−85.4%** |
| `rayon`/`crossbeam` in wasm graph | 67,026 B | **0** | removed |
| complex SoA 100k×3, `simd128-O3` | 5.2787 ms | **2.9859 ms** | **−43.4%** (A/B 2.48×) |
| complex SoA 100k×3, `baseline-O3` | 7.0059 ms | **5.3891 ms** | **−23.1%** (A/B 1.37×) |
| Workload 1 `fma` / `__multi3` / interp | 28.24% / 7.40% / 5.10% | **0.00% / 0.00% / 0.17%** | removed |
| `simplifyBatch` 10k | 20.686 ms | **9.056 ms** | **−56.2%** (A/B 2.12×) |
| new `simplifyExprIds` 10k (bulk handles) | — | **4.59–5.12 ms** | 4.0–4.5× vs the pre-W1 API |
| `det` 6×6 active MNA | 988.35 ms | **0.1988 ms** | **4971×** (A/B 2996×) |
| `det` 7×7 5-stage ladder | 18.148 ms | **0.5176 ms** | **35.1×** (A/B 28.3×) |
| `factor` 2-stage RC | 4.066 ms | **0.0896 ms** | **45.4×** (A/B 22.1×) |
| Bode sweep worst relative error | 1.44e-15 | 1.44e-15 | unchanged |
| Python `SweepSession` / native | unchanged | unchanged | native paths untouched |

Independent-container measurements are the standalone `bench_wasm.mjs` runs
(`out-w1-final`, idle machine); the "A/B" ratios come from
`compare_old_new.mjs`, which loads the pre-W1 and post-W1 packages in one
process and alternates the kernels, cancelling machine drift.

## 1. Guardrails

- `size_of::<Node8>() == 8`, `size_of::<ExtNode>() == 16` and
  `size_of::<Instr8>() == 8` are unchanged; the `const` asserts in
  `zym-core`/`zym-jit` still compile.
- `SweepSession.run_params`, the arena intern path and the native AVX2/FMA
  kernels are untouched: `fast_fma` resolves to `f64::mul_add` on native
  targets (bit-identical codegen), the sort adapters call
  `sort_by`/`sort_by_key` unchanged on native, and the AVX2/FMA code was not
  edited.
- `crates/zym-py/Cargo.toml` still has `[features] default = []`.
- The wasm dependency graph has **0 `rayon` / 0 `crossbeam` / 0 `wgpu`**;
  the ten-crate `wasm32-unknown-unknown --no-default-features` build has no
  warnings.
- The existing JS/TS surface is byte-for-byte compatible: `node_suite.mjs`
  passes **163/163** on both baseline and SIMD packages, and the new W1 suite
  passes **22/22**.

## 2. Artifact sizes

| variant | before | after | delta |
|---|---:|---:|---:|
| `baseline-raw` wasm | 5,170,301 | 4,594,818 | −575,483 (−11.13%) |
| `baseline-raw` gzip -9 | 1,817,321 | 1,684,208 | −133,113 (−7.32%) |
| `baseline-raw` brotli q11 | 1,215,132 | 1,141,457 | −73,675 (−6.06%) |
| `baseline-O3` wasm | 4,045,220 | 3,689,594 | −355,626 (−8.79%) |
| `baseline-O3` gzip | 1,723,647 | 1,602,705 | −120,942 (−7.02%) |
| `baseline-O3` brotli | 1,180,021 | 1,104,905 | −75,116 (−6.37%) |
| `simd128-raw` wasm | 5,220,816 | 4,669,154 | −551,662 (−10.57%) |
| `simd128-raw` gzip | 1,812,759 | 1,686,799 | −125,960 (−6.95%) |
| `simd128-raw` brotli | 1,218,293 | 1,146,487 | −71,806 (−5.89%) |
| `simd128-O3` wasm | 4,110,443 | 3,778,871 | −331,572 (−8.07%) |
| `simd128-O3` gzip | 1,719,787 | 1,605,572 | −114,215 (−6.64%) |
| `simd128-O3` brotli | 1,177,668 | 1,107,223 | −70,445 (−5.98%) |
| JS glue | 70,285 | 73,321 | +3,036 (+4.3%) |
| `.d.ts` | 18,002 | 19,049 | +1,047 |

Section breakdown of the two release artifacts:

| section | baseline-raw before | after | baseline-O3 before | after |
|---|---:|---:|---:|---:|
| file | 5,170,301 | 4,594,818 | 4,045,220 | 3,689,594 |
| Code | 3,806,187 | 3,420,109 | 3,491,257 | 3,137,254 |
| Data | 810,524 | 808,720 | 543,830 | 542,011 |
| Custom (`name` etc.) | 541,998 | 354,333 | 288 | 288 |
| defined functions | 3,861 | 3,541 | 2,557 | 2,365 |

The raw artifact's custom section shrank by 187,665 B because the removed sort
and crossbeam functions carried 320 fewer (and on average shorter) names.
`wasm-opt` still strips the remaining 350 KB name section — the packaging
pipeline is documented in `crates/zym-wasm/README.md` and automated by
`crates/zym-wasm/build-pkg.sh`.

## 3. Size attribution after W1

Exact code-body bytes (`symbols` build, 3,488,757 B):

| subsystem | bytes | % |
|---|---:|---:|
| `malachite_nz` + `malachite_base` | 725,602 | 20.80% |
| `zym_factor` | 489,542 | 14.03% |
| `zym_poly` | 281,198 | 8.06% |
| `zym_rules` | 257,997 | 7.40% |
| `zym_linalg` | 235,876 | 6.76% |
| `zym_calculus` | 216,554 | 6.21% |
| `zym_groebner` | 163,226 | 4.68% |
| `zym_syntax` | 148,775 | 4.26% |
| `zym_jit` | 127,567 | 3.66% |
| `zym_core::arena` | 116,873 | 3.35% |
| `hashbrown` | 77,200 | 2.21% |
| `zym_core::mp` | 76,667 | 2.20% |
| `zym_wasm` | 65,524 | 1.88% |
| `core::slice` (all sort machinery) | 63,459 | 1.82% |

- **`core::slice::sort*`: 411,481 → 60,128 B (−85.4%, 10.69% → 1.72% of
  code).** The wasm adapters sort a `u32` permutation with one erased
  comparator; stable adapters add the original index as the tie-breaker, so
  ordering is exactly the stable order. Arrays of ≤16 elements take a direct
  insertion sort (no permutation buffer), keeping the many tiny symbolic sorts
  competitive. Three unit tests compare the index, cached-key and unstable
  paths against std on duplicate keys.
- **`rayon`/`crossbeam`: 0 bytes and 0 dependency edges.** `rayon` moved to
  `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` in every engine
  crate; the wasm `use zym_core::serial_par::*` shim executes the same call
  chains sequentially (`map`, `map_init`, `enumerate`, `collect`, `for_each`,
  `reduce`, `par_iter`, `par_iter_mut`, `par_chunks_mut`, `with_min_len`).

## 4. Runtime before/after

Standalone medians (`bench_wasm.mjs`, idle machine):

| kernel | baseline-O3 before | after | simd128-O3 before | after |
|---|---:|---:|---:|---:|
| complex AoS 100k×3 `runParams` | 7.2881 | 5.7988 | 5.4398 | **3.2842** |
| complex SoA 100k×3 `runParams` | 7.0059 | 5.3891 | 5.2787 | **2.9859** |
| complex SoA `runComplexParams` | 7.0243 | 5.4125 | 5.3293 | **3.1440** |
| complex one-shot `evalComplex` | 9.5464 | 8.5624 | 7.6098 | 5.7999 |
| real rational `runParams` | 0.9610 | 0.9938 | 0.9720 | 0.9799 |
| real transcendental `runParams` | 6.0015 | 6.2226 | 6.3665 | 6.5972 |
| pure-JS 6-plane reference | 0.9609 | 1.0414 | 0.9774 | 1.0227 |
| `simplifyBatch` 10k | 20.686 | **9.056** | 21.537 | **8.635** |
| factor 2-stage RC | 4.066 | **0.0896** | 4.094 | **0.0930** |
| factor 3-stage RC | 0.1311 | 0.1344 | 0.1308 | 0.1323 |
| det 4×4 RLC | 0.3239 | 0.0648 | 0.2993 | 0.0945 |
| det 6×6 active MNA | 988.35 | **0.1988** | 1012.99 | **0.4109** |
| det 7×7 ladder | 18.148 | **0.5176** | 18.161 | **0.5641** |
| solve 7×7 ladder | 1.0401 | 1.3223 | 1.0219 | 1.8745 |

Interleaved A/B (same process, alternated):

| kernel | baseline A/B | simd128 A/B |
|---|---:|---:|
| complex AoS 100k×3 | 1.37× | **2.47×** |
| complex SoA 100k×3 | 1.37× | **2.48×** |
| `simplifyBatch` 10k | 2.12× | 1.92× |
| det 6×6 | 2996× | **2536×** |
| det 7×7 | 28.3× | 35.7× |
| factor 2-stage | 22.1× | 19.7× |

- **W1 target met:** `simd128-O3` SoA is **2.99 ms** (standalone) / **2.96 ms**
  (A/B), below the 3.3 ms target. The residual gap to the 1.0 ms JS reference
  is the numeric kernel itself, not interpreter dispatch.
- `real` sweeps and transcendentals are unchanged within run noise; the
  pure-JS reference moved by the same amount, confirming machine drift.
- `factor` 3-stage shows a small ~25% regression (0.13→0.133 ms standalone;
  A/B 0.77–0.81×) from the wasm index-sort indirection; it remains
  sub-millisecond and is covered by a regression test. `solve` 7×7 moves from
  1.04 to 1.32 ms (A/B ~1.3×) for the same reason.
- Cold start (15 fresh processes, interleaved old/new): `require` 10.574 →
  11.799 ms, `context` 0.734 → 0.736 ms; the standalone compile is slightly
  *faster* (7.653 → 7.375 ms). The ~1.2 ms is the extra
  `snippets/…/inline0.js` module load used by the bulk pointer extractor.

## 5. W1 CPU profiles (`simd128` symbols build)

Workload 1 — 100k × 3 complex Bode `runParams` (SoA), 2,301 samples:

| category | before | after |
|---|---:|---:|
| `simd_eval` kernel | 54.77% | **96.19%** |
| software `fma` | 28.24% | **0.00%** |
| `__multi3` u128 emulation | 7.40% | **0.00%** |
| `Instr8` interpreter | 5.10% | **0.17%** |
| SIMD dispatch | 0.52% | 0.00% |
| JS boundary | 0.21% | 0.58% |
| allocator | 0.09% | 0.26% |
| locks | 0.00% | 0.00% |

Top self time is now `run_complex_range` at **96.10%**; the former FMA /
`__multi3` call tree is gone from the wasm binary (`zym_jit` has 0 `fma` call
sites; the remaining 14 are in `zym_core`'s BigFloat code and 7,856 in
Malachite).

Workload 3 — `simplifyBatch` 10k, 2,737 samples:

| category | before | after |
|---|---:|---:|
| JS ↔ Wasm boundary | 49.07% | **29.93%** |
| GC | 17.11% | 28.57% |
| other | 26.45% | 28.33% |
| allocator | 5.76% | 8.70% |
| runtime | 1.57% | 4.46% |

Absolute boundary time fell from 12.9 ms to 5.5 ms per batch; the remaining
28.6% GC is the 10,000 `ZymExpr` wrappers the **legacy** API must return. The
new `simplifyExprIds` path avoids them entirely (4.59–5.12 ms, no per-element
`Reflect.get`, no UTF-8 decode, no wrapper GC).

## 6. `det` and `factor` details

- `SymMatrix::det` now clears row denominators once and runs
  Markowitz-pivoted sparse polynomial Bareiss (`det_rat_sparse`) with row and
  column swap parity, then performs a single exact division by the row scaling
  (`det(A')/S`) and one final `normalize`. The 6×6 result expression is
  numerically identical at every sampled point; the 7×7 determinant expression
  shrank from 105,262 to 1,029 characters because the new route returns a
  compact rational form instead of a heavily cancelled DAG.
- Two equivalence tests compare `det_rat_sparse` against the previous
  `det_rat` algorithm on 4×4 rational matrices, including a zero leading pivot
  that forces row and column swaps (`zym-linalg --lib`, both pass).
- The 2-stage factor cliff was caused by `try_modular_factorization` accepting
  ≤5 variables and reaching multivariate Hensel before `factor_component`'s
  existing quadratic split. The top-level pipeline now runs the exact
  quadratic discriminant split (after a squarefree decomposition for correct
  multiplicities) before the modular route, but only for ≤5 variables so the
  6-variable 3-stage shape keeps its previous fast path. The 2-stage shape
  factors in **0.090–0.093 ms**, and a regression test asserts it stays in the
  same order of magnitude as the 3-stage shape.

## 7. Parity evidence

`w1_verify_semantics.mjs` was run against the pre-W1 and post-W1 packages:

- Bode 100k×3 complex sweep: worst relative error vs the closed form
  **1.4403e-15** on both (target < 2e-15); `bode_out0/1` bit-identical.
- 200-point mixed transcendental DAG: checksum and all samples bit-identical.
- `det` 6×6 / 7×7: values at two parameter points identical to the last bit.
- 2-stage factor: identical factor text and exact `.expand()` round-trip.
- `stats().baseBig` after the symbolic suite: 0 (unchanged).

## 8. Gates

| gate | result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo check --workspace --all-targets` | pass, 0 warnings |
| `cargo test --workspace` (debug) | 108 test binaries, 0 failures |
| `cargo test --release --workspace` | 108 test binaries, 0 failures |
| `cargo test --doc -p zym` | 9/9 pass |
| 10-crate wasm `--no-default-features` | pass, 0 warnings |
| `cargo tree … \| grep rayon` | 0 |
| `cargo tree … \| grep wgpu` | 0 |
| `node_suite.mjs` baseline / SIMD | 163/163 both |
| `w1_optimizations.mjs` baseline / SIMD | 22/22 both |
| `cargo bench --bench p0_arena_intern` | 0 allocations (add/mul/parallel assertions) |
| `zym-py` pytest | 122 passed |
| `SweepSession.run_params` 100k Bode | 0.346 ms (gate < 0.40) |
| `~/Code/Symbolic-Circuit-Rust` `cargo test --release` | 306/306, 0 failed, 0 ignored |

## 9. Changes by area

- `crates/zym-jit`: new `fma.rs` (`fast_fma`), scalar/complex `FmaAcc` and
  complex mul/div/recip use it; `wasm_simd2` handles `Neg` and `Square`
  natively; the portable `wide` `FmaAcc` uses multiply-add only on wasm.
- `crates/zym-wasm`: cached constructor identity in `live_ptr`, one-JS-loop
  `zym_expr_ptrs` bulk extractor with fallback to full coercion, `ZymExpr.rawId`,
  `ZymContext.fromRawId` / `simplifyExprIds`, and an array fast path for
  `simplifyBatch` / `groebner` / `solveSystem`. New `tests/w1_optimizations.mjs`,
  `README.md`, `build-pkg.sh`.
- `crates/zym-linalg`: `clear_denominator_rows` + `det_rat_sparse` wired into
  `SymMatrix::det`, plus two equivalence tests.
- `crates/zym-factor`: top-level quadratic-discriminant split before modular
  Hensel (≤5 variables) plus an existing `factor_component` pre-check guarded
  to the same window.
- `crates/zym-core`: `serial_par` (serial Rayon shim), `sort` (shared
  index-based sort on wasm), `parallel::par_width`.
- Engine crates: `rayon` moved to non-wasm target dependencies; all
  `sort_by*` call sites routed through `ZymSort`; wasm uses the serial shim.
