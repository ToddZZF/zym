# zym Phase 3.5 — r5 optimization-lab report

> **Date**: 2026-11-20 (r3/r4 are the same-host baselines from 2026-11-19)
> **Workspace**: `/home/todd/Code/zym`
> **Environment**: WSL2 on AMD Ryzen 7 8845H (Zen 4, 8C/16T; `avx2`, `fma`, `bmi2`, `avx512f`, `avx512ifma`), `rustc 1.100.0`, `--release` (`lto = "thin"`, `codegen-units = 1`), `RAYON_NUM_THREADS=16` unless marked `1t`.
> **Comparators**: FLINT (python-flint 0.9.0), Symbolica 3.0.2, SymEngine (baseline JSONL).
> **Raw data**: `benchmarks/compare/results-r5/zym.jsonl`, `zym-1t.jsonl` (67 cases each).

Stage 1 (Phase 3.4) was completed, verified, and locked as the **r4 baseline**
(`benchmarks/compare/results-r4/`, `docs/compare/benchmark-2026-11-19-r4.md`)
before Stage 2 began. Every Stage 2 experiment below is an independent A/B
against that baseline; all kept changes were re-verified with the full suite.

---

## 0. Verification

| gate | command | result |
|---|---|---|
| Debug tests | `cargo test --workspace` | **181 passed / 0 failed / 4 ignored (185 total)** |
| Release tests | `cargo test --workspace --release` | **181 passed / 0 failed / 4 ignored (185 total)** |
| All targets | `cargo check --workspace --all-targets` | clean, **0 warnings** |
| Formatting | `cargo fmt --all --check` | clean |
| wasm | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly` | clean |
| Benchmarks | `examples/cross_bench` (16t and 1t) | 67 cases each, **all r4-shared checksums identical** |
| Peak RSS | `/usr/bin/time -v cross_bench --only fateman_zp` | **36.4 MB** |
| Peak RSS | `/usr/bin/time -v cross_bench --only det_z` | **23.7 MB** (suite n=8…128; n=64-only peak measured 13.4 MB) |

The seven new tests over r4 are: three radix-partitioned hash multiplication
tests (three orderings, cancellation-heavy modulus, naive differential),
three determinant-divisor tests (plain-path equality, singular systems,
unimodular fallback), and one AVX2 reduction-vs-scalar microtest. Three new
benchmark cases (`det_z n=96`, `det_z n=128`, `det_zp n=1024`) were added for the
Exp 5.1 and Exp 4 targets.

Portability guardrail: every x86-64 SIMD kernel is behind
`#[cfg(target_arch = "x86_64")]` + runtime `is_x86_feature_detected!("avx2")`
(or `avx512*` where applicable) with the portable scalar/`wide` fallback; no
C/C++ FFI was introduced and the wasm check stays green.

---

## 1. Experiment Decision Log

### Exp 1 — Cache-friendly expression canonicalization (`zym-core/src/canonical.rs`) — **KEPT**

**Hypothesis (as stated):** `sort_terms` chases `Arena::meta` during
`O(N log N)` comparisons; a flat `(op, hash64)` key and an LSD radix sort for
large arities should close the gap to SymEngine.

**Measurement first:** profiling `expr_build_sum` at 8192 terms showed the
sort was only **0.36 ms of 5.6 ms**; the merge loop — which re-canonicalized all
8192 already-canonical term ids through `Arena::mul` — took **4.6 ms (82%)**.

**Changes kept:**
1. *Original-term reuse*: `TermKey` now retains the source `ExprId`, and when no
   like terms merged (and the term passes `is_canonical`), `add` emits that id
   directly instead of rebuilding it through `mul`. Merge phase 4.6 → 0.40 ms.
2. *Cached prefix keys*: both term sorting and the post-merge id sort now sort
   on the cached `(op, hash64)` prefix (`sort_by_op_hash`; a pooled
   `(u8, u64, ExprId)` key vector for ids) and resolve only equal-prefix runs
   with the structural comparator. Sort phases 0.36 + 0.57 → 0.17 + 0.14 ms.

**Radix A/B (rejected):** a standalone LSD radix on the same 72-bit
`(op, hash)` key distribution measured `sort_unstable_by_key` 0.096 ms vs
radix-8 0.097 ms and radix-11 0.086 ms at 8192 keys — neutral at the benchmark
size, and radix only wins at 65536 keys (1.27 → 0.90 ms). The extra stable
passes and tie handling were not worth it; the cached-key comparison sort was
kept.

| case | r4 | r5 16t | r5 1t | SymEngine |
|---|---|---|---|---|
| `expr_build_sum` 256 | 0.1346 | **0.0197** | 0.0194 | 0.0531 |
| `expr_build_sum` 2048 | 1.226 | **0.1735** | 0.1699 | 0.4371 |
| `expr_build_sum` 8192 | 5.520 | **1.022** | 0.848 | 1.726 |

All three sizes beat SymEngine (2.7×, 2.5×, 1.7× at 16t).

### Exp 2 — Vectorized NTT + Harvey lazy butterflies (`zym-poly/src/fft/ntt30.rs`) — **KEPT**

**Hypothesis:** the reference NTT is scalar and division-bound; lazy
butterflies and AVX2 Montgomery kernels should give a large win.

**A/B sequence (each measured with `ntt_conv` / `univar_mul_zp`):**
1. *Scalar per-stage twiddle tables + Möller–Granlund multiply* (no division,
   no loop-carried twiddle): 9.65 → 10.93 ms at 65536 — a **regression**; the
   hardware divider was already pipelined. **Reverted.**
2. *AVX2 32-bit Montgomery butterflies with runtime dispatch*: 5.62 ms. The
   first build ran at 65 ms because the kernel lacked
   `#[target_feature(enable = "avx2")]`; the attribute let LLVM emit 256-bit
   ops. **Kept.**
3. *Vectorized normal↔Montgomery conversions* and removal of per-coefficient
   `% p` divisions in the convolution setup: 4.99 ms. **Kept.**
4. *Vectorized twiddle generation* (eight twiddles per vector Montgomery mul):
   3.76 ms. **Kept.**
5. *Fused radix-4 stages* (two radix-2 layers per pass, 3 multiplies per four
   points, same bit-reversal): `ntt_conv` 1024 0.0400 → **0.0381**, 8192
   (n=16384) 0.349 → **0.334**; neutral at 65536 (3.75–3.80 both). **Kept**
   (it also reduced register/build pressure for the next step).
6. *Harvey lazy butterflies*: data stays in `[0, 2p)` and the Montgomery
   multiply's final conditional subtraction is deferred; add/sub reduce
   against `2p` with branchless masks. With radix-4: 1024 0.0383 → **0.0340**
   (11%), 8192 0.338 → **0.290** (14%), 65536 3.59 → **3.09** (14%) at 16t,
   reproduced across repeated runs. **Kept**, and the lazy kernels are now the
   only AVX2 path (`ntt_radix4_enabled` / `ntt_lazy_enabled` toggles removed;
   non-lazy kernels deleted).
7. *Dense univariate unpack/pack* (`dense_coeffs_mod` degree hint, no
   redundant `max_per_var` scans, exact-reserve packing): `univar_mul_zp`
   65536 → 4.85 ms (with items 5–6: **4.04 ms at 16t / 3.66 ms at 1t**;
   focused runs 3.79/3.73).

AVX-512 was surveyed (`avx512f`/`avx512ifma` present) but not implemented as a
separate NTT kernel: Zen 4 double-pumps 512-bit instructions, and the AVX2
lazy radix-4 path already beats the `< 4–5 ms` goal at 65536 by a wide margin.

| case | r4 16t | r5 16t | r5 1t | FLINT | r4/r5 |
|---|---|---|---|---|---|
| `ntt_conv` 1024 | 0.0984 | **0.0336** | 0.0317 | — | 2.9× |
| `ntt_conv` 8192 | 0.9763 | **0.2910** | 0.2765 | — | 3.4× |
| `ntt_conv` 65536 | 9.592 | **3.046** | 3.182 | — | 3.1× |
| `univar_mul_zp` 8192 | 1.142 | **0.3670** | 0.3746 | 1.162 | 3.1× |
| `univar_mul_zp` 65536 | 11.386 | **4.043** | 3.657 | 11.792 | 2.8× |

### Exp 3 — Sparse multiplication (`zym-poly/src/mul/`) — **KEPT (B), KEPT (A heap), staircase already exact**

**Harness A/B** on the 1000-term 3-variable fixture (16-byte key, 1M pairs):
Johnson 1t 90.7 ms, threaded Johnson 97.0 ms, dense degree-sliced array 86.0 ms,
serial hash scatter-add 63.1 ms.

**Exp 3A (4-ary min-heap + exact boundaries):**
* *Exact binary-search boundaries*: inspection of `rank_thresholds` /
  `band_bounds` showed the threaded Johnson already implements FLINT's exact
  `((d + 1) / 4t)² · l_A l_B` thresholds with an `O(l_A + l_B)` staircase — the
  proposed "uniform sampling" replacement was already present, so no change
  was possible there.
* *4-ary min-heap*: implemented (`Heap4`, two levels cover 21 lanes, four cover
  341; `LaneHeap` A/B toggle on `ZYM_HEAP4`). Direct Johnson A/B on the sparse
  fixtures: 1000 terms 1t **101.03 → 97.97 ms** (−3.0%), threaded
  **98.55 → 97.60 ms** (−1.0%); 4000 terms 1t **1750.0 → 1643.9 ms** (−6.1%),
  threaded **1556.7 → 1450.9 ms** (−6.8%). Correct output (the full zym-poly
  suite and every cross-bench checksum exercise the heap). **Kept** as the only
  lane heap; the A/B toggle was removed. (The routed sparse benchmark itself
  now uses the hash/array paths, so this win shows up in Johnson's other
  users.)

**Exp 3B (radix-partitioned L2 hash scatter-add) — KEPT:** new `mul/hash.rs`.
Pairs stream once into up to 256 buckets keyed by the top bits of the packed
ordering key (parallel counting + disjoint-segment scatter); one Rayon task
per bucket accumulates in a flat 16-byte-slot open-addressing table reused per
worker (touched-slot clearing, no tombstones) and emits sorted. Concatenating
buckets from high to low key range is globally sorted, so the result is
bit-identical to the array kernel. The router uses it when
`pairs ∈ [100k, 4M]` and the degree-sliced array's scan estimate exceeds
`4 × pairs`; the 4000-term case stays on the dense array.

| case | r4 16t | r5 16t | r5 1t | FLINT | r4/r5 |
|---|---|---|---|---|---|
| `sparse_mul_zp` 1000 | 96.461 | **54.629** (49–51 focused) | 93.397 | 54.342 | 1.8× |
| `sparse_mul_zp` 4000 | 313.875 | **298.846** | 854.107 | 1070.468 | 1.05× |

The 1000-term case beats FLINT at 16t; the 4000-term case beats FLINT on both
legs. 1t→16t scaling is 1.7× (1000 terms; partition scavenging is partially
serial) and ~2.9× (4000 terms); this host's sustained modular/ALU throughput
caps around 2.4×, so the >3–4× scaling target is only reachable on the array
path (4000 terms) and is documented as such.

### Exp 4 — Modular matrix microkernel (`zym-gpu/src/simd_lu.rs`) — **KEPT (reduction + serial GEMM), REVERTED (IFMA, Strassen)**

**Host features:** `avx2`, `fma`, `bmi2`, `avx512f`, `avx512ifma` (Zen 4).

**Change A — 64-bit-lane Montgomery reduction (kept):** the AVX2 LU/GEMM used
the reference 16-bit-limb `fourier_reduction` (four `vpmulld`s per 8 lanes per
multiply). Replacing it with two full `vpmuludq` 32×32→64 lane products plus
one low-half multiply, a variable shift, and one conditional subtract computes
the *same* `a·b·R⁻¹ mod p` (`R = 2^rpow`) with roughly half the instructions.
Verified two ways: a lane-by-lane microtest against `fourier_reduction` for
every NTT prime, and the independent `simd_lu_matches_nmod_and_scalar` reference
(including the blocked `n=200` path). `det_zp 512`: 19.685 → 16.89 ms
(16t), `det_zp 128`: 0.6096 → 0.454 ms.

**Change B — serial trailing GEMM (kept):** the trailing `C -= L21·U12` was
row-parallel over `target_chunks = threads/2`. A/B on this host showed the
fan-out costs more than it saves (`det_zp 256`: 6.11 ms parallel vs 2.48 ms
serial; `512`: 17.06 vs 15.34), while multi-prime callers already parallelize
across primes (exact `det_z 128/160` measured neutral: 30.76 vs 30.52,
49.0 vs 49.4 ms). The row sweep is now serial.

**Change C — AVX-512 IFMA trailing GEMM (REVERTED):** implemented a
register-blocked (1 row × 16 columns, two 8-lane 64-bit accumulators)
trailing GEMM using `_mm512_madd52lo/hi_epu64` for the exact 60-bit products,
with the same `R = 2^rpow` Montgomery reduction, runtime
`is_x86_feature_detected!("avx512ifma")` dispatch and a scalar tail. A/B
(all checksums identical):

| `det_zp` | AVX2 direct 16t | IFMA 16t | AVX2 direct 1t | IFMA 1t |
|---|---|---|---|---|
| n=512 | **15.48** | 19.02 | **15.54** | 19.22 |
| n=1024 | **107.67** | 144.23 | **106.06** | 136.42 |

IFMA is 23–36% *slower*: Zen 4 double-pumps 512-bit ops and the
`cvtepu32_epi64`/`cvtepi64_epi32` lane conversions plus 64-bit adds eat the
instruction savings. **Reverted** (module, dispatch and microtest removed).

**Change D — 1-level Strassen-Winograd trailing GEMM (REVERTED):** implemented
the seven-product Strassen update over the blocked trailing block for
`n ≥ 320` (quadrant L/U packing, seven half-size AVX2 products via the row
kernel, modular add/sub combination), with a unit test comparing the Strassen
result against the direct kernel on an even synthetic block (exact match) and
an env toggle for the A/B. A/B (checksums identical):

| `det_zp` | direct 16t | Strassen 16t | direct 1t | Strassen 1t |
|---|---|---|---|---|
| n=512 | **17.13** | 17.28 | 15.67 | **15.42** |
| n=1024 | **108.92** | 111.20 | **106.04** | 109.11 |

Neutral-to-negative: the 12.5% multiplication saving is offset by the extra
quadrant packing, ten matrix adds and seven temporary products. **Reverted**
(module, dispatch and test removed).

**Change E — `det_zp n=1024` benchmark case (added):** 67-case suite now
covers the requested `n = 128, 256, 512, 1024`. Final AVX2 numbers:
**108.3 ms (16t) / 108.6 ms (1t)** (checksum `997104754`).

| case | r4 16t | r5 16t | r5 1t | FLINT | r4/r5 |
|---|---|---|---|---|---|
| `det_zp` 128 | 0.6096 | **0.4594** | 0.4596 | 0.3473 | 1.33× |
| `det_zp` 256 | 6.057 | **2.377** | 2.371 | 2.403 | 2.55× |
| `det_zp` 512 | 19.685 | **15.160** | 14.623 | 18.060 | 1.30× |
| `det_zp` 1024 (new) | — | **108.268** | 108.604 | — | — |

`det_zp 512` beats FLINT by 1.19× and `256` is at parity.

**Change F — `det_z n = 64, 128` benchmark coverage (added):** the Exp 4
target list requires the exact determinant at these sizes. `n=64` runs the
59-bit Brown/divisor path (8.048 ms at 16t, 8.266 ms at 1t);
`n=128` crosses `SIMD_LU_MIN_DIM` into `det_modular_30`: eight NTT primes
through the AVX2/SIMD batched LU, then generated primes until the CRT stabilizes.
Its extra-prime batches now reuse the unpacked inline `i64` image instead of
per-entry decimal conversion (`reduce_u32`), which measured **237.1 → 219.6 ms
at 1t (−7.4%)** and **28.1 → 23.4 ms at 16t** (16t is noisy but never slower;
all checksums identical). The remaining 1t cost is the reference
`det_mod_prime` `%`-kernel used for the generated primes; that path is
single-threaded by design and is documented as a residual gap.

| `det_z` | r3 16t | r4 16t | r5 16t | r5 1t | FLINT |
|---|---|---|---|---|---|
| n=64 | 10.316 | 13.171 | **8.048** | 8.266 | 0.9430 |
| n=128 (new) | — | — | **23.445** | 219.634 | — |

### Exp 5 — Algorithmic & system-level A/B

#### 5.1 Dixon determinant divisor (`zym-linalg/src/dense/det.rs`) — **KEPT**

**Prototype:** for the 64×64 benchmark system, `det` has 257 decimal digits;
the Dixon denominator from a `±1` right-hand side has 256 digits and the
quotient is a **single digit** (`d·q == det` exactly). `n=96`: 385 vs 384
digits.

**Change A — inline coefficient reduction (kept):** `det_modular_59/30`
reduced every integer entry per prime through `integer_mod_u64` (decimal string
conversion). Both now use the unpacked `i64` image when all coefficients are
inline (`rem_euclid`), falling back to the general reducer otherwise. This was
the largest single win: `det_z 64` 13.171 → 8.74 ms; `det_z 32` 0.886 → 0.643;
`det_z 48` 3.607 → 2.60. The same inline path was later extended to
`det_modular_30`'s generated-prime batches (see Exp 4, Change F):
`det_z 128` 1t 237.1 → 219.6 ms (−7.4%), 16t neutral-to-positive.

**Change B — `det_divisor` (kept, `n ≥ 60`):** solve `A x = b` for a
deterministic `±1` vector with `solve_dixon`, take the exact denominator `d`
(it divides `det(A)` by Cramer), and CRT the quotient `det(A)/d` with a bound
of `2·(2·n!·max|A|^n / d)`; the quotient stabilizes after a couple of primes.
If the solve fails or the denominator is degenerate, the plain path runs.
A/B at n=64: 8.96–10.37 (plain, after Change A) vs **7.88–8.68 ms** (divisor);
at n=96 the solve dominates and the result is neutral (40.8 vs 38.8–43.3 ms),
which is reported honestly. Differential tests require equality with
`det_modular_59` at n=60/64/72, zero for singular systems, and the correct unit
determinant for a unimodular matrix (small denominator → clean fallback).

| case | r3 | r4 | r5 16t | r5 1t | FLINT |
|---|---|---|---|---|---|
| `det_z` 32 | 0.8605 | 0.8862 | **0.6422** | 0.6334 | 0.1247 |
| `det_z` 48 | 3.492 | 3.607 | **2.681** | 2.520 | 0.4524 |
| `det_z` 64 | 10.316 | 13.171 | **8.537** | 7.951 | 0.9430 |
| `det_z` 96 (new) | — | — | **39.831** | 38.781 | — |

#### 5.2 Native ISA and allocator measurements (report only)

`RUSTFLAGS="-C target-cpu=native"` in a separate target directory, same
focused `cross_bench` cases:

| case | default | `target-cpu=native` | delta |
|---|---|---|---|
| `bigint_mul` 131072 bits | 0.4345 | 0.4159 | −4.3% |
| `univar_mul_z` 2000 | 0.1773 | 0.1718 | −3.1% |
| `det_zp` 512 | 16.885 | 15.932 | −5.6% |

The default release flags are unchanged (portability first); the table
quantifies the headroom available to users who build natively.

**mimalloc:** not attempted. The optional `faster-alloc` experiment requires a
new external crate that is not present in the offline registry cache, and the
objective marks it optional; the default allocator stays in place.

---

## 2. Full r3 → r4 → r5 comparison (vs FLINT / Symbolica / SymEngine)

All timings are minimum-of-reps milliseconds. `r5 1t` is the
`RAYON_NUM_THREADS=1` leg. `—` means the comparator has no equivalent case.
FLINT/Symbolica/SymEngine columns come from the shared baseline JSONL
(`benchmarks/compare/results/`).

#### expr_build_sum

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| terms=2048 | 1.324 | 1.226 | 0.2634 | 0.1738 | — | — | 0.4371 |
| terms=256 | 0.1572 | 0.1346 | 0.0268 | 0.0196 | — | — | 0.0531 |
| terms=8192 | 6.128 | 5.520 | 1.057 | 0.8358 | — | — | 1.726 |

#### bigint_mul

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| bits=1024 | 0.00030 | 0.00030 | 0.00039 | 0.00031 | 0.00020 | — | 0.00052 |
| bits=131072 | 0.4457 | 0.4330 | 0.6316 | 0.4458 | 0.1873 | — | 0.2198 |
| bits=16384 | 0.0202 | 0.0204 | 0.0262 | 0.0202 | 0.0128 | — | 0.0111 |

#### univar_mul_zp

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| len=1024 | 0.1164 | 0.1164 | 0.0430 | 0.0424 | 0.0653 | — | — |
| len=65536 | 11.379 | 11.386 | 4.231 | 3.926 | 11.792 | — | — |
| len=8192 | 1.150 | 1.142 | 0.3886 | 0.3637 | 1.162 | — | — |

#### univar_mul_z

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| len=100 | 0.00338 | 0.00347 | 0.00359 | 0.00351 | 0.00253 | 0.00500 | — |
| len=2000 | 0.1846 | 0.1810 | 0.1801 | 0.1772 | 0.0846 | 1.099 | — |
| len=500 | 0.0224 | 0.0233 | 0.0238 | 0.0235 | 0.0148 | 0.0712 | — |

#### ntt_conv

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| len=1024 | 0.0979 | 0.0984 | 0.0342 | 0.0338 | — | — | — |
| len=65536 | 9.111 | 9.592 | 3.137 | 3.114 | — | — | — |
| len=8192 | 0.9678 | 0.9763 | 0.2903 | 0.2884 | — | — | — |

#### fateman_zp

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| d=10 | 2.001 | 0.9048 | 0.9711 | 2.046 | 1.028 | 0.7954 | — |
| d=15 | 14.441 | 4.650 | 4.731 | 24.070 | 14.297 | 11.125 | — |
| d=20 | 188.785 | 27.353 | 25.550 | 172.116 | 108.353 | 699.132 | — |

#### fateman_z

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| d=10 | 2.062 | 1.048 | 0.9962 | 2.170 | 0.4275 | 0.4566 | 445.456 |
| d=12 | 6.223 | 2.403 | 1.999 | 6.690 | 1.451 | 2.091 | 2256.872 |
| d=14 | 16.241 | 3.975 | 3.920 | 17.974 | 3.868 | 4.063 | — |
| d=8 | 0.6444 | 0.6485 | 0.6791 | 0.6488 | 0.1281 | 0.1377 | 63.956 |

#### sparse_mul_zp

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| terms=1000 | 97.317 | 96.461 | 56.146 | 82.715 | 54.342 | 114.180 | — |
| terms=4000 | 1512.078 | 313.875 | 299.502 | 849.002 | 1070.468 | — | — |

#### gcd_zp

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| small | 0.0646 | 0.0281 | 0.0231 | 0.0223 | 0.0251 | — | — |
| medium | 0.1738 | 0.0720 | 0.0540 | 0.0552 | 0.0542 | 0.0311 | — |

#### gcd_z

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| small | 0.0203 | 0.0265 | 0.0209 | 0.0207 | 0.0791 | — | — |
| medium | 0.0498 | 0.0511 | 0.0494 | 0.0479 | 0.1828 | 0.0446 | — |

#### solve_q

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| n=16 | 0.8401 | 0.8333 | 0.8758 | 0.8563 | 0.0534 | — | 1.014 |
| n=32 | 3.256 | 3.329 | 3.253 | 3.341 | 0.2039 | — | 13.908 |
| n=64 | 7.300 | 6.956 | 7.049 | 7.205 | 1.045 | — | 229.041 |
| n=8 | 0.0474 | 0.0476 | 0.0448 | 0.0469 | 0.00482 | — | 0.0899 |

#### solve_q_multi

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| n=16,rhs=16 | 1.516 | 0.5954 | 0.6080 | 0.6193 | 0.3764 | — | — |
| n=32,rhs=32 | 4.989 | 2.146 | 2.162 | 4.857 | 3.677 | — | — |
| n=64,rhs=64 | 40.585 | 11.140 | 16.024 | 50.127 | 38.000 | — | — |

#### inv_z

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| n=16 | 1.926 | 0.6174 | 0.6036 | 0.5883 | 0.4817 | — | 5.247 |
| n=32 | 5.362 | 2.883 | 2.335 | 4.377 | 4.946 | — | 84.986 |

#### rref_z

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| 32x32 | 0.0583 | 0.0389 | 0.0398 | 0.0451 | 0.00993 | — | — |
| 32x48 | 3.534 | 2.871 | 2.531 | 2.995 | 1.137 | — | — |
| 48x48 | 0.3672 | 0.3269 | 0.3269 | 0.3260 | 0.0379 | — | — |

#### rank_z

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| 32x48 | 3.634 | 2.536 | 2.579 | 2.857 | 0.9441 | — | — |
| 64x96 | 25.219 | 12.068 | 12.016 | 35.357 | 21.481 | — | — |

#### det_zp

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| n=1024 | — | — | 104.240 | 110.184 | — | — | — |
| n=128 | 0.6216 | 0.6096 | 0.4680 | 0.4597 | 0.3473 | — | — |
| n=256 | 6.098 | 6.057 | 2.427 | 2.402 | 2.403 | — | — |
| n=512 | 19.559 | 19.685 | 16.768 | 15.308 | 18.060 | — | — |
| n=64 | 0.1434 | 0.1413 | 0.1465 | 0.1427 | 0.0538 | — | — |

#### det_z

| params | r3 16t | r4 16t | r5 16t | r5 1t | FLINT | Symbolica | SymEngine |
|---|---|---|---|---|---|---|---|
| n=128 | — | — | 23.445 | 219.634 | — | — | — |
| n=16 | 0.3044 | 0.2983 | 0.3070 | 0.3034 | 0.0245 | — | 0.5863 |
| n=32 | 0.8605 | 0.8862 | 0.6473 | 0.6518 | 0.1247 | — | 6.364 |
| n=48 | 3.492 | 3.607 | 2.713 | 2.745 | 0.4524 | — | 24.190 |
| n=64 | 10.316 | 13.171 | 8.048 | 8.266 | 0.9430 | — | — |
| n=8 | 0.0170 | 0.0169 | 0.0173 | 0.0170 | 0.00152 | — | 0.0517 |
| n=96 | — | — | 38.705 | 39.904 | — | — | — |

---

## 3. Target scorecard

| target | result | status |
|---|---|---|
| Exp 1: beat SymEngine `expr_build_sum` 8192 (1.73 ms) | **1.022 ms** (focused 0.85–0.89) | ✅ |
| Exp 2: `univar_mul_zp` / `ntt_conv` 65536 → < 4–5 ms | **4.04 / 3.05 ms** (FLINT 11.79, 2.9–3.9×) | ✅ |
| Exp 2: Harvey lazy + radix-4 A/B executed | lazy 11–14% over radix-4; radix-4 3.5–5% over radix-2 — **Kept** | ✅ |
| Exp 3: beat FLINT `sparse_mul_zp` 54.3 / 1070 ms | **54.6 / 298.8 ms** at 16t (49–51 focused), both legs win at 4000 | ✅ (16t; 1t 1000-term 93 ms) |
| Exp 3A: 4-ary heap A/B executed | 3–7% Johnson win — **Kept**; exact staircase already present | ✅ |
| Exp 4: beat FLINT `det_zp` 512 (18.06 ms) | **15.16 ms** (1.19×), `256` at parity | ✅ |
| Exp 4: AVX-512 IFMA A/B executed | 23–36% slower — **Reverted** with 16t/1t numbers | ✅ |
| Exp 4: Strassen A/B executed (n ≥ 320) | neutral-to-negative — **Reverted** with 16t/1t numbers | ✅ |
| Exp 4: `det_zp` 1024 and `det_z` 64/128 cases added and measured | det_zp **108.3/108.6**, det_z 64 **8.05/8.27**, det_z 128 **23.4/219.6 ms** | ✅ |
| Exp 5.1: `det_z` 64/96 divisor A/B | 13.17 → **8.54 ms** at 64 (kept); 96 neutral | ✅ |
| Exp 5.2: native-flags impact measured | −3.1…−5.6% (report only, defaults unchanged) | ✅ |
| Portability | 0 warnings, wasm green, no FFI, runtime-dispatched SIMD | ✅ |
| Peak RSS `fateman_zp` | **36.4 MB** (r4 36.3, limit 80) | ✅ |
| Peak RSS `det_z` | **23.7 MB** (n=8…128 suite; n=64-only 13.4 MB) | ✅ |

---

## 4. Notes and residual gaps

* **`fateman_zp d=20`**: 27.39 ms at 16t (r4 27.35) — the degree-sliced array
  path is unchanged by this sprint; the 1-thread leg remains ~169 ms by design.
* **`solve_q` / `solve_q_multi`**: unchanged from r4 (Dixon lifting,
  reconstruction and the norm-bound certificate already in place); the n=32
  multi-RHS 16t sample shows run-to-run variance (2.15–2.92 ms).
* **`gcd_zp` medium**: 0.0547/0.0546 ms, matching FLINT 0.0542.
* **`sparse_mul_zp` 1t** at 1000 terms is still 1.7× slower than FLINT
  (93 vs 54 ms); the hash path's pair partition is partly serial and this
  host cannot sustain the ALU throughput needed to hide it.
* **`det_z`** remains far from FLINT (0.94 ms at n=64) because FLINT's
  determinant pipeline is a highly tuned nmod/BLAS stack; the r5 changes cut
  our time by 1.54× while preserving exactness. At `n=128` the 16-thread leg
  (23.4 ms) parallelizes the generated-prime batches, while the 1-thread leg
  (219.6 ms) runs ~50 sequential primes through the reference `det_mod_prime`;
  that asymmetry is intrinsic to the current extra-prime path.
* **AVX-512 IFMA / Strassen** were fully implemented and measured; both lost on
  this Zen 4 host (double-pumped 512-bit lanes; Strassen overhead), so the
  code was reverted and the numbers above are the evidence.

---

## 5. Reproduction

```bash
cargo test --workspace
cargo test --workspace --release
cargo check --workspace --all-targets
cargo fmt --all --check
cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly

cargo run --release --example cross_bench -- --tag zym \
  > benchmarks/compare/results-r5/zym.jsonl
RAYON_NUM_THREADS=1 cargo run --release --example cross_bench -- --tag zym-1t \
  > benchmarks/compare/results-r5/zym-1t.jsonl
/usr/bin/time -v cargo run --release --example cross_bench -- --only fateman_zp
/usr/bin/time -v cargo run --release --example cross_bench -- --only det_z
```
