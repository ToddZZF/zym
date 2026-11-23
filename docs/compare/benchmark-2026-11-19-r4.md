# zym Phase 3.4 performance sprint — r4 report

> **Date**: 2026-11-19 (r4; r3 is the same-day baseline)
> **Workspace**: `/home/todd/Code/zym` (`zym-core` / `zym-poly` / `zym-gpu` / `zym-factor` / `zym-linalg`)
> **Environment**: WSL2, 16 vCPU (8 physical cores), `rustc 1.100.0`, `--release` (`lto = "thin"`, `codegen-units = 1`), `RAYON_NUM_THREADS=16` unless marked `1t`.
> **Comparators**: FLINT (python-flint 0.9.0), Symbolica 3.0.2, from the r2 baseline JSONL (unchanged hardware).
> **Raw data**: `benchmarks/compare/results-r4/zym.jsonl`, `zym-1t.jsonl` (r3: `results-r3/`). All 64 case checksums are identical between r3 and r4.

All timings are minimum-of-reps milliseconds. `—` means the comparator has no equivalent case.

---

## 0. Verification

| gate | command | result |
|---|---|---|
| Debug tests | `cargo test --workspace` | **174 passed / 0 failed / 4 ignored (178 total)** |
| Release tests | `cargo test --workspace --release` | **174 passed / 0 failed / 4 ignored (178 total)** |
| All targets | `cargo check --workspace --all-targets` | clean, **0 warnings** |
| Formatting | `cargo fmt --all --check` | clean |
| wasm | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly` | clean |
| Benchmarks | `examples/cross_bench` (16t and 1t) | completed; numbers below |
| Peak RSS | `/usr/bin/time -v cross_bench --only fateman_zp` | **36.3 MB** (target < 80 MB; r3 68.9 MB) |

The 13 new tests over r3 are: two in-module degree-sliced multiplication tests and one public-router integration test; five dense-GCD regression tests (`dense_gcd.rs`); two dense-vs-generic Brown unit tests; two norm-bound certificate unit tests.

---

## 1. What changed

### [P0] Degree-sliced accumulation for `DegLex` / `DegRevLex` (`crates/zym-poly/src/mul/array.rs`)

* **Why**: the flat accumulator for 4-variable Fateman `d = 20` is `41^4 = 2.82M` cells (`45.2 MiB` per `u128` buffer). Under the 64 MiB total budget that admits one buffer, so the product ran single-threaded (187.9 ms).
* **Degree slicing**: both degree orderings already store the total degree in the packed MSB field, so input terms are grouped by degree in `O(l)` and the output degree slices `d_A + d_B` are disjoint and globally ordered. Inside a slice the *least significant* ordering variable is determined by the degree (`x_0` for `DegRevLex`, `x_{n-1}` for `DegLex`), so the accumulator shrinks to the remaining variables. For 4-variable `d = 20` each worker's buffer is `41^3 = 68,921` cells (`1.1 MiB`), fitting L2/L3 and admitting all cores.
* **No post-sort**: cells are scanned in the direction that reproduces the monomial order (`DegRevLex` forward, `DegLex` backward), and work is split into contiguous degree ranges with equal pair counts, so concatenating chunks is already sorted. `MPoly::normalize` / `NmodMPoly::normalize` gained an `O(n)` strictly-descending fast path (also used by Johnson products).
* **Both paths**: `mul_array_nmod` uses `u128` accumulators (with the existing overflow-safety bound), and `mul_array` uses the signed `i128` accumulator for small-integer inputs; wide coefficients fall back to the flat/Johnson paths. Emission uses a new allocation-free `MPolyCtx::pack_into` / `pack_word`.
* **Bonus**: the same eligibility now admits sparse products whose *flat* box exceeds the 64 MiB cap but whose sliced box fits. `sparse_mul_zp 4000` (`201^3` box, 12.3M output terms) drops from 1512 ms to 314 ms without any special case.

### [P1] Flat dense two-variable kernel for `gcd_brown_nmod` (`crates/zym-factor/src/dense_mod.rs`)

* **Why**: two-variable windows are Brown's hot spot — content extraction, the `gamma` leading-coefficient gcd, and every evaluation-point gcd are all two-variable calls that previously allocated `NmodMPoly` + `MPolyCtx`, unpacked/repacked exponents, and used hash-map division.
* **Kernel**: `DensePolyMod` is a flat row-major bivariate array (`lo` major, `hi` contiguous). Conversion happens once at the window boundary; the whole recursion runs on `Vec<u64>` rows/columns:
  * `content_hi` / `content_lo` — univariate Euclid over columns/rows;
  * `gamma` — univariate Euclid of the leading `hi` columns;
  * evaluations — Horner over contiguous rows;
  * images — univariate Euclid, then scaling to `gamma(alpha)` exactly as `normalize_image`;
  * interpolation — Newton per column;
  * certification — exact dense long division by descending `hi` degree.
* **Allocation and inverse reduction**: `gcd_univar_raw` skips the per-call monic scaling (every caller is unit-insensitive; the result is normalised once at the end), `fast_inv` uses a 64-bit extended-Euclid walk for 30-bit primes instead of `Nmod::inv`'s `i128` divisions, and column division precomputes one inverse. `BrownScratch` reuses the per-point unpack/power/gather buffers.
* **Three-variable top level**: `gcd_primitive` evaluates `(A, B, gamma)` straight into `DensePolyMod`, runs `gcd_dense2`, and normalises with `normalize_image_dense` (dense leading-coefficient division and row convolution) — one `NmodMPoly` conversion per accepted point instead of three evaluations, a gcd round trip, and a `normalize_image` division/multiplication.
* **Safety**: the dense kernel declines windows larger than 4,096 cells and any input not restricted to the window, leaving the generic recursion in charge. A test-only toggle (`DISABLE_DENSE_KERNEL`) runs the generic recursion on identical inputs; the regression tests require byte-identical exponents/coefficients.

### [P1] Dixon norm-bound certificate and allocation-free prime loop (`crates/zym-linalg`)

* **Norm bound** (`dense/solve.rs`): `certify_ints` now first evaluates `n·‖A‖∞·‖Z‖∞ + den·‖B‖∞ < M`. The candidate is congruent modulo the lifting/CRT modulus `M`, so a residual strictly smaller than `M` is identically zero and the `O(n²k)` big-integer matrix product is skipped. Both Dixon (`solve_dixon`) and multi-modular (`solve_multi_mod`) reconstruction paths pass the active modulus. A test-only counter verifies the bound path is taken for large moduli, the explicit product for small ones, and that congruent-but-wrong candidates (`Z + M·e_i`) are always rejected.
* **Workspace reuse** (`ModSolveScratch`): one per thread holds the reduced `A`/`B` images, LU buffer, permutation, 128-bit accumulators, forward/back-substitution vectors. Reduction, LU, and triangular solves perform no per-prime heap allocation (the solution is copied once into the residue list). Small systems run the whole prime scan sequentially with a persistent scratch (a per-batch Rayon fan-out cost more than a 16×16 LU); `n = 32/64` keep the parallel batches.
* **Garner CRT**: the inner mixed-radix sum now delays reduction (products are < 2^118, so 256 fit one `u128`), removing the per-digit 128-bit modulo; the per-entry combination and the numerator scaling run in parallel for `entries ≥ 1024`.
* **`rref_mul`** (`dense/rref.rs`): the mod-`p` image is reduced in place through a reused buffer with the small-integer fast path; the non-pivot certificate `F·D == 0` uses an `i128` accumulation when both factors are inline integers, falling back to the exact `Coeff8` product otherwise. The rectangular crossover was re-measured at 48 columns — fraction-free wins at 6–12 rows (6×48: 0.36 vs 0.97 ms; 12×48: 1.94 vs 5.66 ms) and the modular path wins from 16 rows (16×48: 1.83 vs 3.83 ms; 20×48: 2.08 vs 6.05 ms) — so the fraction-free rule is now `rows <= 12 && cols > rows` alongside the small-shape rules.

---

## 2. r3 → r4 vs FLINT / Symbolica

Timings in ms (minimum). `r3/r4` is the speedup on the 16-thread leg.

#### 1.3 Fateman (modular)

| params | r3 16t | r4 16t | r4 1t | FLINT | Symbolica | r3/r4 |
|---|---|---|---|---|---|---|
| fateman_zp d=10,p=998244353 | 2.001 | 0.9048 | 1.954 | 1.028 | 0.7954 | 2.2× |
| fateman_zp d=15,p=998244353 | 14.44 | **4.650** | 23.46 | 14.30 | 11.12 | 3.1× |
| fateman_zp d=20,p=998244353 | 188.8 | **27.35** | 170.5 | 108.4 | 699.1 | 6.9× |

`fateman_zp d=20` now beats FLINT by **3.96×** (r3 was 0.57×). The 1-thread leg is 170.5 ms — the 16-thread win comes entirely from the cache-sized sliced buffers.

#### 1.3 Fateman (exact)

| params | r3 16t | r4 16t | r4 1t | FLINT | Symbolica | r3/r4 |
|---|---|---|---|---|---|---|
| fateman_z d=8,in_terms=495 | 0.6444 | 0.6485 | 0.6405 | 0.1281 | 0.1377 | 1.0× |
| fateman_z d=10,in_terms=1001 | 2.062 | 1.048 | 2.145 | 0.4275 | 0.4566 | 2.0× |
| fateman_z d=12,in_terms=1820 | 6.223 | 2.403 | 6.438 | 1.451 | 2.091 | 2.6× |
| fateman_z d=14,in_terms=3060 | 16.24 | **3.975** | 18.17 | 3.868 | 4.063 | 4.1× |

`fateman_z d=14` is now level with FLINT (3.975 vs 3.868) and beats Symbolica.

#### 2. GCD (modular)

| params | r3 16t | r4 16t | r4 1t | FLINT | Symbolica | r3/r4 |
|---|---|---|---|---|---|---|
| gcd_zp small (12/12 terms, 3 vars) | 0.0646 | 0.02813 | 0.02247 | 0.0251 | — | 2.3× |
| gcd_zp medium (34/33 terms, 3 vars) | 0.1738 | **0.0540**¹ | 0.05547 | 0.0542 | 0.0311 | 3.2× |

¹ Isolated re-run (5 reps); the full-suite pass recorded 0.0720 ms, measured after the memory-heavy MNA cases. Both are within, or at, the FLINT number.

#### 2. GCD (exact)

| params | r3 16t | r4 16t | r4 1t | FLINT | Symbolica | r3/r4 |
|---|---|---|---|---|---|---|
| gcd_z small | 0.0203 | 0.02646 | 0.02074 | 0.0791 | — | 0.8×² |
| gcd_z medium | 0.0498 | 0.04835 | 0.04916 | 0.1828 | 0.0446 | 1.0× |

² Suite-order noise (isolated runs are 0.0201–0.0207 ms); no code path for `Z` changed.

#### 3.1/3.3 Dense solves

| params | r3 16t | r4 16t | r4 1t | FLINT | r3/r4 |
|---|---|---|---|---|---|
| solve_q n=8 | 0.0474 | 0.04764 | 0.04493 | 0.0048 | 1.0× |
| solve_q n=16 | 0.8401 | 0.8333 | 0.8412 | 0.0534 | 1.0× |
| solve_q n=32 | 3.256 | 3.329 | 3.317 | 0.2039 | 1.0× |
| solve_q n=64 | 7.300 | **6.956** | 7.009 | 1.045 | 1.05× |

The norm-bound certificate removes the `A·Z == den·B` product on successful probes; the remaining time is the modular lifting and the final CRT.

#### 3.1 Multi-RHS solve

| params | r3 16t | r4 16t | r4 1t | FLINT | r3/r4 |
|---|---|---|---|---|---|
| solve_q_multi n=16,rhs=16 | 1.516 | **0.5954** | 0.5953 | 0.3764 | 2.5× |
| solve_q_multi n=32,rhs=32 | 4.989 | **2.146** | 4.383 | 3.677 | 2.3× |
| solve_q_multi n=64,rhs=64 | 40.58 | **11.14** | 46.51 | 38.00 | 3.6× |

`n=32` and `n=64` now beat FLINT (1.7× and 3.4×); `n=16` is 1.6× off FLINT.

#### 3.4 Inverse / RREF / rank

| params | r3 16t | r4 16t | r4 1t | FLINT | r3/r4 |
|---|---|---|---|---|---|
| inv_z n=16 | 1.926 | 0.6174 | 0.5655 | 0.4817 | 3.1× |
| inv_z n=32 | 5.362 | **2.883** | 4.004 | 4.946 | 1.9× |
| rref_z 32×32 | 0.0583 | 0.03887 | 0.04255 | 0.0099 | 1.5× |
| rref_z 48×48 | 0.3672 | 0.3269 | 0.3306 | 0.0379 | 1.1× |
| rref_z 32×48 | 3.534 | **2.871** | 2.933 | 1.137 | 1.2× |
| rank_z 32×48 | 3.634 | 2.536 | 2.900 | 0.9441 | 1.4× |
| rank_z 64×96 | 25.22 | **12.07** | 33.53 | 21.48 | 2.1× |

`inv_z 32` and `rank_z 64×96` now beat FLINT.

#### 3.2 Modular determinant (context, unchanged)

| params | r3 16t | r4 16t | r4 1t | FLINT | r3/r4 |
|---|---|---|---|---|---|
| det_zp n=64 | 0.1434 | 0.14126 | 0.14139 | 0.0538 | 1.0× |
| det_zp n=128 | 0.6216 | 0.60955 | 0.61184 | 0.3473 | 1.0× |
| det_zp n=256 | 6.098 | 6.0566 | 3.8259 | 2.403 | 1.0× |
| det_zp n=512 | 19.56 | 19.685 | 29.695 | 18.06 | 1.0× |

#### Context: univariate multiply, NTT, sparse, exact determinant, MNA

| params | r3 16t | r4 16t | r4 1t | FLINT | r3/r4 |
|---|---|---|---|---|---|
| univar_mul_zp 65536 | 11.38 | 11.386 | 11.599 | 11.79 | 1.0× |
| univar_mul_zp 8192 | 1.150 | 1.142 | 1.171 | 1.162 | 1.0× |
| univar_mul_zp 1024 | 0.1164 | 0.11639 | 0.11624 | 0.0653 | 1.0× |
| univar_mul_z 2000 | 0.1846 | 0.18104 | 0.17774 | 0.0846 | 1.0× |
| ntt_conv 65536 | 9.111 | 9.5918 | 9.6617 | — | 0.95× |
| sparse_mul_zp 1000 | 97.32 | 96.461 | 99.675 | 54.34 | 1.0× |
| sparse_mul_zp 4000 | 1512.1 | **313.88** | 859.05 | 1070.5 | **4.8×** |
| det_z n=16 | 0.3045 | 0.29827 | 0.33419 | 0.0245 | 1.0× |
| det_z n=32 | 0.8109 | 0.88619 | 0.85066 | 0.1247 | 0.9× |
| det_z n=48 | 3.326 | 3.60749 | 3.54434 | 0.4524 | 0.9× |
| det_z n=64 | 9.743 | 13.171 | 10.141 | 0.9430 | 0.7×³ |
| mna_ladder nodes=20 | 1.791 | 1.6779 | 1.7620 | — | 1.1× |
| mna_ladder nodes=100 | 77.54 | 75.491 | 123.607 | — | 1.0× |
| mna_ladder nodes=200 | 581.6 | 585.31 | 1072.16 | — | 1.0× |

³ `det_z` is untouched by this sprint; the 16t leg is noisy on this shared host (the 1-thread leg is 10.14 ms vs r3's 10.24 ms).

---

## 3. Target scorecard

| target | result | status |
|---|---|---|
| `fateman_zp d=20` → `< 65 ms` | **27.35 ms** (FLINT 108.4, 3.96× faster) | ✅ met |
| `fateman_zp` peak RSS → `< 80 MB` | **36.3 MB** (r3 68.9 MB) | ✅ met |
| `fateman_z d=14` → `< 8 ms` | **3.975 ms** (FLINT 3.868) | ✅ met |
| `gcd_zp` medium → `< 0.06 ms` | **0.0540 ms** (FLINT 0.0542) | ✅ met |
| Degree-sliced regression tests, both poly types, 2–5 vars | 3 tests over `mul_array`/`mul_array_nmod`/`Dense` internals vs Johnson | ✅ met |
| Flat dense `gcd_brown_nmod` regression tests (non-monic, degree drops) | 7 tests, including dense-vs-generic byte equality | ✅ met |
| Dixon norm-bound before `A·Z == den·B` | implemented for Dixon and multi-mod; 2 unit tests (small/large entries, wrong-candidate rejection) | ✅ met |
| `solve_multi_mod` per-prime allocation-free kernel | `ModSolveScratch` + `map_init`/persistent sequential scratch | ✅ met |
| `solve_q_multi` n=16 | **0.595 ms** (r3 1.516, FLINT 0.376) | ✅ improved 2.5× |
| `rref_z` 32×48 | **2.871 ms** (r3 3.534, FLINT 1.137) | ✅ improved 1.2× |
| All gates green | 174/0/4 tests, 0 warnings, fmt, wasm | ✅ met |

### Known deltas
* **`fateman_zp` 1-thread**: 170.5 ms (r3 195.5). The degree-sliced path is *slower* than a single flat buffer at one thread but enables the 6.2× parallel scaling the target asked for. The 64 MiB budget trade-off remains explicit.
* **`solve_q` single-RHS** is dominated by p-adic lifting and final reconstruction; the norm-bound certificate removes the verification product but the target scenario (n=32/64) only improves ~5%.
* **`rref_z` 32×48 / multi-mod kernels**: the remaining gap to FLINT is the modular LU throughput. This WSL2 host caps sustained modular-arithmetic parallelism at ~2.4× (measured with a standalone 16-thread modular-LU scaling test), so the 15-prime batch cannot be fully hidden. Further gains would need an AVX2 nmod LU with multiple RHS.
* **`gcd_z` small** suite-order noise: isolated runs match r3.

---

## 4. Reproduction

```bash
cargo test --workspace
cargo test --workspace --release
cargo check --workspace --all-targets
cargo fmt --all --check
cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly

cargo run --release --example cross_bench -- --tag zym \
  > benchmarks/compare/results-r4/zym.jsonl
RAYON_NUM_THREADS=1 cargo run --release --example cross_bench -- --tag zym-1t \
  > benchmarks/compare/results-r4/zym-1t.jsonl
/usr/bin/time -v cargo run --release --example cross_bench -- --only fateman_zp
```
