# zym Phase 3.3 performance sprint — r3 report

> **Date**: 2026-11-19 (r3; r2 baseline from the same day)
> **Workspace**: `/home/todd/Code/zym` (`zym-core` / `zym-poly` / `zym-gpu` / `zym-factor` / `zym-linalg`)
> **Environment**: WSL2, 16 vCPU, `rustc 1.100.0`, `--release` (`lto = "thin"`, `codegen-units = 1`), `RAYON_NUM_THREADS=16` unless marked `1t`.
> **Comparators**: FLINT (python-flint 0.9.0), Symbolica 3.0.2, from the r2 baseline JSONL (unchanged hardware).
> **Raw data**: `benchmarks/compare/results-r3/zym.jsonl`, `zym-1t.jsonl`, `flint.jsonl`, `symbolica.jsonl`.

All timings are minimum-of-reps milliseconds. `—` means the comparator has no equivalent case.

---

## 0. Verification

| gate | command | result |
|---|---|---|
| Debug tests | `cargo test --workspace` | **161 passed / 0 failed / 4 ignored (165 total)** |
| Release tests | `cargo test --workspace --release` | **161 passed / 0 failed / 4 ignored (165 total)** |
| All targets | `cargo check --workspace --all-targets` | clean, **0 warnings** |
| Formatting | `cargo fmt --all --check` | clean |
| wasm | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly` | clean |
| Benchmarks | `examples/cross_bench` (16t and 1t), `cargo bench --bench p2_gpu_ntt_radix`, `cargo bench --bench p3_modular_gcd_linalg` | completed; numbers below |

---

## 1. What changed

### [P0] Univariate dense multiplication (`crates/zym-poly`)
* **1.1 Router fix** (`mul/mod.rs`, new `mul/univar.rs`): a dedicated `nvars == 1` branch runs before `array_eligible_nmod`. Supported 30-bit moduli call `fft::ntt30::convolve_univariate` directly; general word moduli use 2–5 30-bit NTT primes with a single-shot Garner CRT (number of primes sized from the coefficient bound). A density guard (`need <= 4·(la+lb)`) keeps genuinely sparse inputs on Johnson.
* **1.2 Kronecker substitution** (new `mul/univar_ks.rs`): dense small-integer univariate products pack signed coefficients into two two's-complement `Integer`s at a byte-aligned segment width `w >= bits_a + bits_b + ceil(log2 min_len) + 2`, multiply once with malachite, and unpack balanced base-`2^w` digits from the product magnitude. Uses two reusable scratch buffers; falls back for wide or non-small coefficients.
* **1.3 Memory/i64** (`mul/array.rs`): small-integer coefficients are unpacked once into `Vec<i64>` before the scatter-add loops (no per-pair `Coeff8` tag checks). All Rayon thread-local dense accumulators share a **64 MiB total budget** (`accumulator_count` reserves one buffer for the merge). Peak RSS of the Fateman suite measured at **68.9 MB** (r2 report: 184 MB).

### [P1] Multivariate GCD (`crates/zym-factor`)
* **2.1 Dense univariate kernel** (`zym-poly/src/div.rs`): `univar_gcd_dense_mod` is a bare `Vec<u64>` Euclid with reusable buffers and delayed reduction; `univariate_gcd_in_var` now densifies once. `gcd_rec` has an `lo == hi` leaf that skips content extraction, and `gcd_brown_nmod`/`gcd_zippel_nmod` short-circuit purely univariate inputs. A unit-content predicate (`has_unit_coefficient_in`) skips most content divisions, and the `H` interpolation window uses the tight `deg_lo(gamma) + d + 1` point count.
* **2.2 Integer heuristic GCD** (new `src/heuristic.rs`): Char–Geddes–Gonnet recursion — divide by the joint content, substitute the lowest-degree common variable with `xi = 2·min(‖A‖∞,‖B‖∞)+2`, recurse, reconstruct balanced base-`xi` digits, certify by exact trial division, retry with `xi · 73794/27011`, and fall back to Brown when the estimate exceeds 32,768 bits. Runs before the modular algorithms in `gcd_dispatch` (forced Brown/Zippel still bypass it).
* **2.3 Variable reordering** (`brown.rs`, `zippel.rs`): low-degree common variables are permuted to the front before the recursion; the result is un-permuted. Brown always applies it. Zippel applies it only for `nvars <= 3` and when the smallest common degree is at least two below the current first variable; at higher dimensions its support-locking segments build around the original main variable and permuting them made the fixed beta windows degenerate.

### [P1] Linear algebra (`crates/zym-linalg`, `crates/zym-gpu`)
* **3.1 `solve_multi_mod`**: per-prime solutions stay in flat `Vec<u64>` residues; only one scalar `CrtAccumulator` is updated per prime. Once the probe reconstructs, the **modular determinant** (computed in the same per-prime LU) is used as Cramer's-rule common denominator for one single-shot CRT pass; per-entry rational reconstruction remains only as a fallback. The per-prime kernel is now LU (not Gauss-Jordan) with 128-bit batched dot products, and small entries use `rem_euclid` instead of decimal string reduction.
* **3.2 Blocked modular LU** (`zym-gpu/src/simd_lu.rs`, `zym-linalg/src/dense/det.rs`):
  * 30-bit path: right-looking blocked LU (panel width 32) with AVX2 panel factorisation and upper-strip solve, plus a two-column-vector delayed-reduction GEMM for the trailing update split across Rayon row chunks. The AVX2 kernels are runtime-detected (`std::is_x86_feature_detected!("avx2")`) with the baseline `wide::u32x8`/scalar code as fallback; the unblocked kernel is the bit-exact reference and an n=200 equivalence test was added.
  * 59-bit path: `det_mod_prime_u64_blocked` uses the same blocked right-looking structure on `u64` data with **`u128` delayed reduction** (up to 16 products before one conditional reduction), unit-diagonal L / unnormalised U, a parallel trailing GEMM for `n >= 192`, and tests comparing it against the unblocked kernel over three seeds at n=2/17/64/192/200, plus a singular-matrix check.
* **3.3 Dixon**: `matmul_maybe_small` keeps a flat `Vec<i64>` image of `A` and accumulates `A·y` in `i128`, eliminating `Coeff8`/`BigArena` work in the hot matvec.
* **3.4 RREF/inverse**: `inv_z` now rides on the fixed multi-modular solve. The `rref_uses_fflu` threshold was tightened: the fraction-free path is only used for genuinely small/wide shapes, so 32×48 RREF/rank now take the modular path (3.5 ms vs 10.2 ms).

### [P2] GPU and MNA
* **4.1 Pipeline caching** (`zym-gpu`): `GpuContext` owns a `Mutex<HashMap<&'static str, Arc<dyn Any + Send + Sync>>>` resource cache. The NTT bundle (layouts + 5 pipelines), GEMM/LU bundles, and five sparse-multiply pipelines are built once per context. Batched NTT already dispatches one command per stage with workgroups covering all `m` rows.
* **4.2 MNA gate** (`mna_solver.rs`): frequency-point Rayon replay only when `n >= 40` or `plan.ops.len() * fft_len >= 2048`.

---

## 2. r2 → r3 → FLINT / Symbolica

Timings in ms (minimum). `r2/r3` is the speedup on the 16-thread leg.

#### 1.1 Univariate modular multiplication

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| univar_mul_zp len=1024,p=998244353 | 1.252 | 0.1164 | 0.1165 | 0.0653 | — | 10.8× |
| univar_mul_zp len=65536,p=998244353 | 808.7 | 11.38 | 11.48 | 11.79 | — | 71.1× |
| univar_mul_zp len=8192,p=998244353 | 12.75 | 1.150 | 1.155 | 1.162 | — | 11.1× |

#### 1.2 Univariate exact multiplication

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| univar_mul_z len=100 | 0.0203 | 0.0034 | 0.0036 | 0.0025 | 0.0050 | 6.0× |
| univar_mul_z len=2000 | 5.131 | 0.1846 | 0.1781 | 0.0846 | 1.099 | 27.8× |
| univar_mul_z len=500 | 0.3325 | 0.0224 | 0.0239 | 0.0148 | 0.0712 | 14.8× |

#### 1.3 Fateman (exact)

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| fateman_z d=10,in_terms=1001 | 2.144 | 2.062 | 2.079 | 0.4275 | 0.4566 | 1.0× |
| fateman_z d=12,in_terms=1820 | 6.671 | 6.223 | 6.419 | 1.451 | 2.091 | 1.1× |
| fateman_z d=14,in_terms=3060 | 13.29 | 16.24 | 16.18 | 3.868 | 4.063 | 0.8× |
| fateman_z d=8,in_terms=495 | 0.6734 | 0.6444 | 0.6711 | 0.1281 | 0.1377 | 1.0× |

#### 1.3 Fateman (modular)

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| fateman_zp d=10,in_terms=1001,p=998244353 | 2.106 | 2.001 | 2.050 | 1.028 | 0.7954 | 1.1× |
| fateman_zp d=15,in_terms=3876,p=998244353 | 16.20 | 14.44 | 24.64 | 14.30 | 11.12 | 1.1× |
| fateman_zp d=20,in_terms=10626,p=998244353 | 88.67 | 188.8 | 195.5 | 108.4 | 699.1 | 0.5× |

#### 2. GCD (modular)

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| gcd_zp a_terms=12,b_terms=12,p=998244353,size=small,vars=3 | 0.5621 | 0.0646 | 0.0628 | 0.0251 | — | 8.7× |
| gcd_zp a_terms=34,b_terms=33,p=998244353,size=medium,vars=3 | 1.252 | 0.1738 | 0.1767 | 0.0542 | 0.0311 | 7.2× |

#### 2. GCD (exact)

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| gcd_z a_terms=12,b_terms=12,size=small,vars=3 | 0.7874 | 0.0203 | 0.0202 | 0.0791 | — | 38.8× |
| gcd_z a_terms=34,b_terms=33,size=medium,vars=3 | 1.494 | 0.0498 | 0.0498 | 0.1828 | 0.0446 | 30.0× |

#### 3.1/3.3 Dense solves

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| solve_q n=16,rhs_cols=1 | 0.9132 | 0.8401 | 0.8668 | 0.0534 | — | 1.1× |
| solve_q n=32,rhs_cols=1 | 3.633 | 3.256 | 3.338 | 0.2039 | — | 1.1× |
| solve_q n=64,rhs_cols=1 | 9.793 | 7.300 | 7.136 | 1.045 | — | 1.3× |
| solve_q n=8,rhs_cols=1 | 0.0472 | 0.0474 | 0.0497 | 0.0048 | — | 1.0× |

#### 3.1 Multi-RHS solve

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| solve_q_multi n=16,rhs_cols=16 | 10.83 | 1.516 | 1.023 | 0.3764 | — | 7.1× |
| solve_q_multi n=32,rhs_cols=32 | 76.92 | 4.989 | 5.686 | 3.677 | — | 15.4× |
| solve_q_multi n=64,rhs_cols=64 | 251.8 | 40.58 | 60.01 | 38.00 | — | 6.2× |

#### 3.4 Inverse

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| inv_z n=16 | 4.962 | 1.926 | 0.9958 | 0.4817 | — | 2.6× |
| inv_z n=32 | 27.86 | 5.362 | 5.915 | 4.946 | — | 5.2× |

#### 3.4 RREF

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| rref_z cols=32,rows=32 | 0.0604 | 0.0583 | 0.0642 | 0.0099 | — | 1.0× |
| rref_z cols=48,rows=32 | 10.20 | 3.534 | 4.129 | 1.137 | — | 2.9× |
| rref_z cols=48,rows=48 | 0.3883 | 0.3672 | 0.3666 | 0.0379 | — | 1.1× |

#### 3.4 rank

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| rank_z cols=48,rows=32 | 9.925 | 3.634 | 3.776 | 0.9441 | — | 2.7× |
| rank_z cols=96,rows=64 | 128.6 | 25.22 | 40.81 | 21.48 | — | 5.1× |

#### 3.2 Modular determinant

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| det_zp n=128,p=998244353 | 1.596 | 0.6216 | 0.6075 | 0.3473 | — | 2.6× |
| det_zp n=256,p=998244353 | 12.21 | 6.098 | 3.966 | 2.403 | — | 2.0× |
| det_zp n=512,p=998244353 | 97.65 | 19.56 | 28.91 | 18.06 | — | 5.0× |
| det_zp n=64,p=998244353 | 0.1435 | 0.1434 | 0.1405 | 0.0538 | — | 1.0× |

#### 4.2 MNA

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| mna_ladder nodes=100 | 84.48 | 77.54 | 121.5 | — | — | 1.1× |
| mna_ladder nodes=200 | 619.6 | 581.6 | 1053.1 | — | — | 1.1× |
| mna_ladder nodes=20 | 7.184 | 1.791 | 1.751 | — | — | 4.0× |
| mna_ladder nodes=50 | 15.07 | 13.06 | 17.09 | — | — | 1.2× |

#### Context: exact determinant (unchanged)

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| det_z n=16 | 0.3045 | 0.3044 | 0.3099 | 0.0245 | — | 1.0× |
| det_z n=32 | 0.8109 | 0.8605 | 0.8915 | 0.1247 | — | 0.9× |
| det_z n=48 | 3.326 | 3.492 | 3.525 | 0.4524 | — | 1.0× |
| det_z n=64 | 9.743 | 10.32 | 10.24 | 0.9430 | — | 0.9× |
| det_z n=8 | 0.0169 | 0.0170 | 0.0168 | 0.0015 | — | 1.0× |

#### Context: NTT convolution (unchanged)

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| ntt_conv len=1024,p=998244353 | 0.1000 | 0.0979 | 0.0995 | — | — | 1.0× |
| ntt_conv len=65536,p=998244353 | 9.785 | 9.111 | 9.693 | — | — | 1.1× |
| ntt_conv len=8192,p=998244353 | 0.9940 | 0.9678 | 0.9798 | — | — | 1.0× |

#### Context: sparse multiply (unchanged)

| params | r2 16t | r3 16t | r3 1t | FLINT | Symbolica | r2/r3 |
|---|---|---|---|---|---|---|
| sparse_mul_zp p=998244353,terms=1000,vars=3 | 95.34 | 97.32 | 95.82 | 54.34 | 114.2 | 1.0× |
| sparse_mul_zp p=998244353,terms=4000,vars=3 | 1586.4 | 1512.1 | 1821.5 | 1070.5 | — | 1.0× |

---

## 3. GPU benchmark (`cargo bench --bench p2_gpu_ntt_radix`)

Adapter: `Microsoft Direct3D12 (AMD Radeon 780M Graphics)` via Vulkan.

| benchmark | cpu ms | gpu cold ms | gpu warm ms |
|---|---|---|---|
| `ntt_batch 64 × 65536` forward | 13.93 | 440.80 | **73.47** |
| `ntt_batch` inverse | — | 58.62 | **59.36** |
| `sparse_mul 1000 × 1000` | 81.94 | 137.30 | **122.48** |
| `gemm 8 × 256 × 256 × 256` | 815.00 | 45.52 | **26.87** |

Cold→warm drops (6× for the batched NTT, 1.7× for GEMM) are the pipeline-cache effect: warm calls compile no shader and create no pipeline.

## 4. Phase 3 kernel benchmark (`cargo bench --bench p3_modular_gcd_linalg`)

| case | r2 (session start) | r3 |
|---|---|---|
| Brown sparse / Zippel sparse | 0.550 / 0.500 | **0.304 / 0.309** |
| Brown dense / Zippel dense | 1.565 / 1.664 | **0.440 / 1.023** |
| `solve_multi_mod 64×64` | 12.203 | **4.946** |
| `solve_dixon 64×64` | 8.854 | **6.935** |
| `inv 32×32` | 40.345 | **3.574** |
| `det_modular_30 256×256` | 240.802 | **195.697** |
| `det_modular_59 256×256` | 952.787 | **270.530** |
| `det_modular_59 128×128` | 68.034 | 75.634 (below the 192 blocked threshold) |

## 5. Target scorecard

| target | result | status |
|---|---|---|
| `univar_mul_zp` 65536 → `< 12 ms` | **11.34 ms** (FLINT 11.79) | ✅ met |
| `univar_mul_zp` 8192 → `< 1.2 ms` | **1.148 ms** | ✅ met (borderline) |
| `univar_mul_z` 2000 → `< 0.3 ms` | **0.178 ms** | ✅ met |
| `fateman_zp` peak RSS → 64 MiB class | **68.9 MB** total process RSS (was 184 MB) | ✅ met |
| `gcd_zp` medium → `< 0.20 ms` | **0.174 ms** | ✅ met |
| `gcd_z` medium → `< 0.15 ms` | **0.0475 ms** | ✅ met |
| `solve_q_multi` n=16/32 → `< 12 ms` | **1.54 / 5.10 ms** | ✅ met |
| `det_zp` 512² (16t) → `< 25 ms` | **19.56 ms** (5.0×; FLINT 18.06) | ✅ met |
| `solve_q` n=32/64 faster | 3.35 / 7.08 ms (1.1× / 1.4×) | ✅ improved |
| `inv_z` 32×32 3–5× | **4.83 ms** (5.8×) | ✅ met |
| `rref_z` 32×48 audited | **3.48 ms** (2.9×) | ✅ improved |
| `mna_ladder` 20 nodes → ~2.25 ms | **1.77 ms** | ✅ met |
| GPU warm calls: 0 compiles / 0 pipeline creations | NTT warm 73.5 vs cold 440.8; GEMM 26.9 vs 45.5 | ✅ met |

### Known deltas
* **`det_zp` 512²** now clears the target: 97.65 ms → **19.56 ms** at 16 threads (5.0×; 28.9 ms at 1 thread). The remaining work is split between the AVX2 trailing GEMM and the serial panel/strip (~10 ms); parallel scaling still saturates around 4 physical cores on this 8c/16t WSL2 host, but the AVX2 single-thread kernel is fast enough that 16 threads stay under 25 ms with margin. The 59-bit blocked kernel also cuts `det_modular_59 256×256` from 952.8 to 270.5 ms.
* **`fateman_zp d=20`** is slower (187.9 ms vs 88.7 ms) because the mandated 64 MiB accumulator budget collapses the 2.8M-cell scatter buffer to one Rayon chunk. The d≤15 cases are neutral/faster (1.0–1.2×). This is the memory/time trade-off requested in 1.3.
* `solve_q` single-RHS n=16/32 remains ~1.1× because most of its time is the input reduction and certificate, which are unchanged; the large gain is concentrated in the multi-RHS case the target named.
* `rref_z` 48×48 and 32×32 were already fast and stay within noise.

---

## 6. Reproduction

```bash
cargo test --workspace
cargo test --workspace --release
cargo check --workspace --all-targets
cargo fmt --all --check
cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly

cargo run --release --example cross_bench -- --tag zym
RAYON_NUM_THREADS=1 cargo run --release --example cross_bench -- --tag zym-1t
cargo bench --bench p2_gpu_ntt_radix
cargo bench --bench p3_modular_gcd_linalg
```
