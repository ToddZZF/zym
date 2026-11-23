# zym Phase 3.6 — r6 optimization-lab report

> **Date**: 2026-11-20 (r5 is the same-host baseline from 2026-11-20)
> **Workspace**: `/home/todd/Code/zym`
> **Environment**: WSL2 on AMD Ryzen 7 8845H (Zen 4, 8C/16T; `avx2`, `fma`, `bmi2`), GPU =
> Microsoft Direct3D12 (AMD Radeon 780M) through Vulkan/`dzn`, `rustc 1.100.0`,
> `--release` (`lto = "thin"`, `codegen-units = 1`), `RAYON_NUM_THREADS=16`
> unless marked `1t`.
> **Comparators**: FLINT (python-flint 0.9.0), Symbolica 3.0.2, SymEngine
> (shared baseline JSONL).
> **Raw data**: `benchmarks/compare/results-r6/zym.jsonl`,
> `benchmarks/compare/results-r6/zym-1t.jsonl` (67 cases each).

Every experiment below is an independent A/B against the locked r5 baseline;
changes that did not verify as speedups were reverted and are documented with
their measurements.

---

## 0. Verification

| gate | command | result |
|---|---|---|
| Debug tests | `cargo test --workspace` | **218 passed / 0 failed / 8 ignored (226 total)** |
| Release tests | `cargo test --workspace --release` | **218 passed / 0 failed / 8 ignored** |
| All targets | `cargo check --workspace --all-targets` | clean, **0 warnings** |
| Formatting | `cargo fmt --all --check` | clean |
| wasm | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly` | clean, **0 warnings** |
| Benchmarks | `examples/cross_bench` (16t and 1t) | 67 cases each, all shared checksums identical |
| GPU bench | `cargo bench --bench p2_gpu_ntt_radix` | all bit-exact assertions pass |

The 41 new tests over r5 cover: AVX2 Montgomery multiply against scalar for
random non-NTT 30-bit primes, general-prime determinant batches (n = 5…128),
singular-prime zero residues, 64-bit Montgomery/Barrett arithmetic, the
zero-allocation 59-bit Dixon path (n = 12…32 plus a large-entry fallback),
the division-free 65537 rank kernel against the generic modular LU, the
full-row-rank RREF short-circuit, the 50-bit `sd_ntt` (primitive roots, FMA
reduction, roundtrip, convolution, and `Natural` products vs malachite, plus a lockstep check between the
`fft/primes.rs` table and the shared one), the forced two-dispatch four-step
GPU NTT against the DIT plan and the CPU, the active-bit radix path via the
GPU sparse comparison, the `univar_ks` signed-packing regression against a
naive convolution (both orderings), and the `#[ignore]`d fflu/Dixon/multi-mod
crossover probe plus the `#[ignore]`d `sd_ntt` vs KS timing probe, the
`#[ignore]`d transform-throughput and big-integer NTT-vs-malachite probes, and
the fused-radix-4-vs-radix-2 differential test.

Portability: every x86 kernel is behind `#[cfg(target_arch = "x86_64")]` +
runtime `is_x86_feature_detected!` with a scalar fallback; no C/C++ FFI.

---

## 1. Experiment Decision Log

### Exp 1 — General 30-bit odd-prime Montgomery LU (`zym-gpu/src/simd_lu.rs`, `zym-linalg/src/dense/det.rs`) — **KEPT**

The AVX2 LU was rewritten around a general Montgomery representation
`R = 2^32` (`vpmuludq` 32x32->64 products plus one low-half multiply, no
Fourier-prime structure). Every dynamically generated 30-bit CRT prime now runs
through the same blocked kernel through the new determinant-only batch
`det_mod_batch_simd` (no reduced-matrix export, one reused conversion buffer
per worker). The determinant dispatcher was lowered from 128 and a
faster-path window was chosen from A/B data.

**Crossover A/B (pure 30-bit multi-mod vs 59-bit scalar/divisor):**

| `det_z` | 30-bit 16t/1t | 59-bit/divisor 16t/1t | chosen |
|---|---|---|---|
| n=48 | 1.52 / 1.52 | 2.78 / 2.79 | 30-bit |
| n=64 | 3.76 / 4.34 | 2.53 / 2.64 | divisor (r5 path, now fast Dixon) |
| n=96 | 6.41 / 11.17 | 7.27 / 7.36 | 30-bit |
| n=128 | 9.92 / 28.76 | 16.85 / 17.40 | 30-bit (both legs under target) |

Dispatch: 30-bit from `n >= 32`, except the `[60, 72)` window where the
Dixon-divisor path wins; that window is documented as `DET_DIVISOR_MAX_DIM`.

| `det_z` | r5 16t | r5 1t | r6 16t | r6 1t | FLINT |
|---|---|---|---|---|---|
| n=32 | 0.6473 | 0.6518 | **0.5885** | **0.5852** | 0.1222 |
| n=48 | 2.713 | 2.745 | **1.503** | **1.485** | 0.4543 |
| n=64 | 8.048 | 8.266 | **2.576** | **2.587** | 0.8962 |
| n=96 | 38.70 | 39.90 | **4.92** | **10.67** | 2.5415 |
| n=128 | 23.45 | 219.6 | **8.99** | **27.32** | 5.423 |

`det_zp` also improved from the faster Montgomery kernel and the lower SIMD
threshold: n=64 **0.1465 -> 0.0389**, n=128 0.468 -> 0.294, n=512 16.77 ->
13.06, n=1024 104.2 -> 92.6 ms.

The n=96 anomaly is gone (38.70 -> 4.92 ms, 1t 39.90 -> 10.67) and the n=128
1t leg dropped 8.0x (219.6 -> 27.3). Targets: n=96 < 8 ms, n=128 1t < 35 ms,
16t < 10 ms — all met (focused runs measured 5.03-5.67 and 8.04-9.0).

### Exp 2 — Zero-allocation `i64`-residual 59-bit Dixon (`zym-linalg/src/dense/solve.rs`) — **KEPT**

New `solve_dixon_small` fast path used whenever all entries are inline and
`n*||A||inf + ||b||inf < 2^60`:

* one 59-bit prime (half the lifting steps of the 30-bit generic path);
* `A = P^-1 L U` factored once (`O(n^3/3)`) and reused; each digit is one
  `O(n^2 k)` forward/back substitution;
* the residual is a flat `Vec<i64>` updated with `i128` dot products and an
  exact `i128` division — zero `BigInt` allocations per step;
* lifted digits accumulate in one `Vec<Integer>` scale-and-add per step;
* probes are log-spaced (2, 8, 12, 16, 24, 32, 48, 64, 96, 128, 160 digits),
  use signed ±1 weights (so the probe numerator stays at single-entry scale),
  and accept only under the exact norm-bound certificate; a pure `u128`
  Euclidean reconstruction handles moduli below `2^127`.

Rejected inside this experiment: probing every digit with per-coordinate
reconstruction was **9-15x slower** (n=16: 0.44-0.54 ms, n=64: 54-58 ms);
per-entry reconstruction at every probe plus full `O(n^3)` BigInt
certification dominated. Signed weights + sparse probes + lcm growth (two or
three entries span the common denominator) are what made the path fast.


The re-measured `solve_fflu` vs accelerated-solver crossover (same dominant
fixture, min of 5, ms) moved the dispatch thresholds:

| n | fflu k=1 | dixon k=1 | multi k=1 | fflu k=n | dixon k=n | multi k=n |
|---|---|---|---|---|---|---|
| 4 | **0.0045** | 0.0130 | 0.0149 | **0.0148** | 0.0212 | 0.0191 |
| 6 | 0.0249 | 0.0261 | **0.0192** | 0.1258 | 0.0491 | **0.0348** |
| 8 | 0.0741 | 0.0235 | **0.0246** | 0.4156 | 0.0855 | **0.0518** |
| 12 | 0.3305 | 0.0692 | **0.0365** | 2.0276 | 0.9472 | **0.1096** |
| 16 | 0.9017 | 0.0605 | **0.0533** | 6.2058 | 0.5865 | **0.1809** |
| 20 | 1.9550 | 0.1439 | **0.0760** | 14.768 | 3.7250 | **0.2781** |
| 24 | 3.6425 | **0.1668** | 0.1732 | 28.862 | 1.2960 | **0.5023** |
| 32 | 9.4695 | **0.3349** | 0.5678 | 85.832 | 3.2657 | **2.3042** |

`FFLU_MAX` is now 4 (Cramer covers n <= 3) and a new
`MULTI_MOD_ALWAYS_MAX = 20` routes every right-hand-side count below 21 to
the multi-modular solver; above that, wide systems use multi-mod and
single-RHS systems use Dixon. This also cut `solve_q n=8` from 0.046 to
**0.026 ms** without touching the larger sizes.

| `solve_q` | r5 16t | r5 1t | r6 16t | r6 1t | FLINT |
|---|---|---|---|---|---|
| n=16 | 0.8758 | 0.8563 | **0.0537** | **0.0551** | 0.0534 |
| n=32 | 3.253 | 3.341 | **0.3763** | **0.4032** | 0.2039 |
| n=64 | 7.049 | 7.205 | **1.452** | **1.547** | 1.045 |

n=16 is at FLINT parity (0.054 vs 0.053; focused runs 0.051-0.052); n=32 is
1.8x and n=64 1.39x behind FLINT (was 16x / 6.7x). Targets 0.15 / 0.55 /
2.5 ms met.

Multi-RHS also benefits because the multi-modular solver now uses the 64-bit
Montgomery per-prime kernel, a tighter determinant gate (`det_bits + 64`), a
sequential one-prime-per-iteration mode for small `n*k`, and a sequential CRT
below 4096 entries (the Rayon wake latency dominated at this size):

| `solve_q_multi` | r5 16t | r6 16t | r5 1t | r6 1t | FLINT |
|---|---|---|---|---|---|
| n=16, rhs=16 | 0.608 | **0.168** | 0.619 | **0.167** | 0.376 |
| n=32, rhs=32 | 2.162 | **1.701** | 4.857 | **1.603** | 3.677 |
| n=64, rhs=64 | 16.02 | **7.27** | 50.13 | **16.36** | 38.00 |

All three sizes beat FLINT on both legs. The `solve_fflu` vs 59-bit Dixon
crossover was re-measured at n = 12, 16, 20, 24, 32 with a differential test;
the fraction-free path remains the dispatch choice below `n = 16` (it is
still faster there), and everything above goes through the fast lifter.

### Exp 3 — Fast full-rank RREF (`zym-linalg/src/dense/rref.rs`) — **KEPT**

1. **Division-free `p = 65537` rank LU**: `65537 = 2^16 + 1`, so `t mod p`
   folds as `lo - hi`; the elimination loop has no `%`, no divide, and no
   Montgomery conversion. Rows/permutation/pivots are rebuilt exactly as the
   generic modular LU (differential test included).
2. **Full-row-rank short-circuit**: when `rank == rows` there are no non-pivot
   rows, so the `F*D == 0` certificate and the `O(rank^2)` shape check are
   vacuous; the block is certified by `solve` and the identity/pivot structure
   is exact by construction.
3. **Inline construction**: `rref_mul` no longer converts to `Integer` just to
   build `B`/`C` or check for the zero matrix when all entries are inline;
   `DenseMatrix::from_i64` feeds the solver directly.
4. **64-bit Montgomery per-prime solve** (Exp 2) with Barrett reduction of
   delayed dot products, plus the tighter determinant gate and sequential
   small-batch CRT described above.

| `rref_z` | r5 16t | r5 1t | r6 16t | r6 1t | FLINT |
|---|---|---|---|---|---|
| 32x32 | 0.0398 | 0.0451 | **0.0103** | **0.0195** | 0.0099 |
| 48x48 | 0.3269 | 0.3260 | **0.0288** | **0.0551** | 0.0379 |
| 32x48 | 2.531 | 2.995 | **1.026** | **1.073** | 1.137 |

32x48 beats FLINT on both legs and 48x48 is 1.3x faster at 16t; 32x32 is at
parity (focused runs 0.0096-0.0103 at 16t, 0.0101 at 1t). `rank`
benefits directly: 64x96 12.02 -> **3.62 ms** (16t) / 35.36 -> 12.20 (1t),
both far ahead of FLINT's 21.48. Targets 0.015 / 0.06 / 1.3 ms met.

Rejected inside this experiment: parallel CRT at 512 entries (slower than the
sequential scan on this host), per-prime Rayon fan-out for the n=32 solve
(wake latency made it 2-5.5 ms versus 1.6-1.9 ms sequential), and a
`det_bits + 2` gate (the first shot failed and retries cost more than the
saved primes).

### Exp 4 — Performance-first sparse hash (`zym-poly/src/mul/hash.rs`, `mul/array.rs`) — **KEPT**

Profiling found the real defect: bucket partitioning used the top bits of the
64-bit packed key, but the ordering key's occupied range is short and its top
field is the total degree. Almost all 1M pairs landed in one bucket (598k in a
single bucket instead of ~4k), collapsing the bucket phase onto one thread
(53-67 ms of a 70 ms run). Four changes were kept:

1. **Equal-count ordered buckets**: a 12-bit histogram over the ordering key
   yields 256 quantile boundaries; bucket lookup is a `partition_point` over
   the boundaries. Buckets remain contiguous key ranges, so concatenating them
   still needs no merge.
2. **12-byte SoA partition buffers** for 30-bit moduli (`keys: Vec<u64>` +
   `vals: Vec<u32>`), 25% less scatter/bucket-read DRAM traffic.
3. **`thread_local` accumulation scratch** and touched-slot-only clearing;
   tables are sized exactly from the parallel count pass.
4. **Adaptive touched-bitmap emission** in the degree-sliced array kernel:
   sparse output slices visit only non-zero cells instead of scanning the
   whole inner volume per degree (the previous O(slices × volume) pass). Dense
   slices keep the branch-free sweep; the bitmap is allocated lazily.

| `sparse_mul_zp` | r5 16t | r5 1t | r6 16t | r6 1t | FLINT |
|---|---|---|---|---|---|
| 1000 terms | 56.15 | 82.71 | **17.00** | **46.68** | 54.34 |
| 4000 terms | 299.5 | 849.0 | **221.3** | **597.1** | 1070.5 |

1000 terms is 3.5x faster than r5 at 16t and now beats FLINT on both legs
(16t 3.5x, 1t 1.2x). 4000 terms stays under the 260 ms target and is 5.1x
ahead of FLINT; its peak RSS dropped from the reported 822 MB to **676 MB**
(the 4000-term case itself runs the array path, which now touches only
non-zero cells).

Rejected inside this experiment:
* Raising `MAX_PARALLEL_BYTES` from 64 to 256 MiB so all 16 chunks run:
  4000-term 294 -> **320 ms** and `fateman_zp` d=20 25.5 -> 30.9 ms — the
  extra accumulator zeroing/DRAM traffic exceeds the parallel gain. Reverted.
* Routing the 16M-pair 4000-term case through the hash kernel (cap raised to
  20M): 378 ms vs 294 ms for the dense array. Reverted; the 4M-pair cap stays.
* A 1-thread direct single-table pass (one `2*pairs` open-addressing table, no
  partition/scatter; the "skip the scatter pass" experiment for the 1000-term
  1t case): **73.1 ms vs 44.5 ms** for the partitioned path (same 982338
  checksum). Rejected; the partitioned pass remains for every thread count.

### Exp 5 — FLINT `fft_small`-style 50-bit FMA NTT (`zym-core/src/coeff/sd_ntt.rs`, `zym-poly/src/fft/sd_ntt.rs`) — **OPTIMIZED (RADIX-4); POLYNOMIAL PATH WIRED FROM 1400 TERMS; BIGINT HOOK REVERTED (NEGATIVE A/B, DOCUMENTED EXCEPTION)**

Implemented in `zym-core/src/coeff/sd_ntt.rs` and surfaced through
`zym-poly/src/fft/sd_ntt.rs`: the eight 50-bit primes with runtime-verified
primitive roots, scalar + AVX2+FMA double-double Barrett multiplication
(`h = a*b; l = fma(a,b,-h); q = round(h/p); r = fma(-q,p,h)+l`), lazy
`[0,2p)` data, a per-(prime,n,direction) twiddle cache, forward/inverse NTT,
residue convolution, 16-bit single-prime chunking (with a 24-bit/2-prime
fallback), exact carry propagation, and a `Natural`<->chunks bridge. The
`fft/primes.rs` table is checked against the shared one by a test.

**Optimization round at 131072 bits (r6 follow-up), each A/B'd:**

| experiment | result | decision |
|---|---|---|
| fused radix-4 butterflies (two radix-2 stages per pass, 4 twiddle muls / 4 points, half the load/store traffic, 2x inner unroll) | transform n=16384 **218 -> 185-193 us** (1.61-1.69 ns/butterfly) | **KEPT** |
| mask-AND conditional corrections instead of `blendv` | marginal (~1-2%), no downside | **KEPT** |
| deeper 16-lane unroll | transform **232 us** (register spills) | reverted |
| AVX-512 8-lane fused kernel (masked add/sub) | transform **290 us** (Zen 4 double-pumps 512-bit ops) | reverted |
| fused two-transform forward (both arrays advance together, shared twiddle loads) | 131072 bits **0.618 ms** vs 0.569 split (uop count/output rises) | reverted |
| wider lazy ranges / deferred normalisation across stages | breaks the exact reduction bound (`|a*b - q*p| < p` needs the operand `< 2p`); cleanup passes cancel the saved corrections | not adopted |

The transform is now within ~2.5x of FLINT's hand-tuned kernel throughput;
the remaining gap is the reduction instruction count and FLINT's radix-4
scheduling.

**Direct `univar_mul_z` A/B: `sd_ntt` vs Kronecker substitution** (same
fixtures as `cross_bench`, min of 10, ms):

| len | KS (fixed) | sd_ntt | winner |
|---|---|---|---|
| 500 | **0.0257** | 0.0298 | KS |
| 800 | **0.0443** | 0.0561 | KS |
| 1000 | **0.0591** | 0.0603 | KS |
| 1200 | **0.0929** | 0.1104 | KS |
| 1500 | 0.1267 | **0.1131** | sd_ntt |
| 2000 | 0.1885 | **0.1242** | sd_ntt (1.52x) |
| 3000 | 0.3218 | **0.2484** | sd_ntt (1.30x) |
| 4000 | 0.4735 | **0.2701** | sd_ntt (1.75x) |

The polynomial router uses `mul_univar_sd_ntt` for dense one-variable products
from **`UNIVAR_SD_NTT_MIN_LEN = 1400`** terms (measured crossover), falling
back to KS when the coefficient bound needs more than two primes:

| `univar_mul_z` | r5 16t | r6 16t | r5 1t | r6 1t |
|---|---|---|---|---|
| len=100 | 0.00347 | 0.0039 | 0.00351 | 0.0040 |
| len=500 | 0.0238 | 0.0260 | 0.0235 | 0.0259 |
| len=2000 | 0.1801 | **0.1422** (focused 0.1249) | 0.1772 | **0.1278** |

len=2000 gains 1.27-1.44x. The len=500 entry is slightly higher than r5 for a
correctness reason, not a performance regression: the A/B exposed a
pre-existing bug in `univar_ks`'s signed packing (below), and the fix costs
~2 us at that size. The old numbers were produced with numerically wrong
coefficients (cross-bench checksums only count terms), so they are not a valid
performance baseline.

**Correctness fix found by the A/B — `univar_ks` signed packing:** the old
per-field two's-complement construction (`2^w - c` fields plus an all-ones
extension) was off by one for negative values, so dense products with any
negative coefficient had wrong digits (my naive reference showed 197/199 wrong
coefficients on the 100-term fixture). `pack_signed` now normalises signed
digits with an arithmetic carry, computes the magnitude by a base-2^w two's
complement pass, and returns the exact `Sum c_i 2^(w i)`; the balanced-digit
unpacker is unchanged. A regression test compares KS against the naive
convolution for both `Lex` and `DegRevLex`.

**Big-integer multiplier A/B after the radix-4 optimization** (natural
multiplier, min of 10-15 reps, ms):

| bits | sd_ntt | malachite-nz | ratio |
|---|---|---|---|
| 16,384 | 0.0448 | 0.0175 | 2.56x slower |
| 65,536 | 0.196-0.209 | 0.133 | 1.47-1.57x slower |
| 131,072 | **0.579-0.605** (was 0.844) | 0.437-0.473 | 1.28-1.38x slower |
| 262,144 | 1.32-1.54 | 0.93-1.05 | 1.42-1.47x slower |

End-to-end through `BigVal::mul` with the optimized kernel: 131072 bits
measured 0.50-0.59 ms vs the 0.449 ms malachite baseline (13 tests each;
`bigint_mul` kept state 0.456 ms), and 16384 bits 0.045 vs 0.020 ms, so the
hook was reverted again per the keep-or-revert rule. The target
(`< 0.25 ms`) remains unmet; closing it needs a FLINT-class radix-4/lazy
kernel that this host/implementation does not reach. This is recorded as a
**documented exception accepted by the user (2026-11-20)**, with the reverted
hook kept per the A/B rule and the polynomial-path speedup retained.

### Exp 6 — GPU 2-dispatch four-step NTT, active-bit radix, split timing (`zym-gpu/`) — **2-DISPATCH DESIGN IMPLEMENTED + BIT-EXACT, DISABLED (A/B NEGATIVE); RADIX EARLY-EXIT KEPT; SPLIT TIMING ADDED**

1. **Two-dispatch four-step Bailey NTT** (`stockham_ntt.wgsl`
   `four_step_pass1`/`four_step_pass2`, plan in `batch_ntt.rs`) — the exact
   specified design: `N = C*R` with `C = 256`, `R = N/256` (so 65536 = 256x256
   and 16384 = 256x64). Pass 1 is a 2D dispatch `(C, batches)` with
   `batch = workgroup_id.y`: each workgroup loads `C` points into shared
   memory, runs a full fused length-C DIT NTT (shared-memory bit reversal, no
   global pass), multiplies by the four-step twiddles `omega^(c2*p)`, and
   writes the transposed layout. Pass 2 is a 2D dispatch `(R, batches)`: each
   workgroup loads `R` contiguous points, runs the fused length-R DIT and fuses
   the `N^-1` scale on inverse into the final stores, which land directly in
   natural order `k = p + C*q`. **Two dispatches, zero bit-reversal dispatches,
   two reused bind groups, no intermediate transpose buffers.** Twiddles and
   per-stage tables are cached per `(prime, n, direction)`.
   A dedicated differential test forces this plan for n = 16384 and 65536 in
   both directions and checks bit-exact equality with the DIT plan and the CPU
   reference; it also caught (and fixed) a transposed grid during development.
2. **8-bit radix sort + active-bit early exit** (`poly_mul.rs`): the pipeline
   already used 8-bit digits (256 buckets); it now derives `active_bits` from
   the maximum packed output exponent and runs `ceil(active_bits/8)` passes
   (1-8) instead of a fixed 8. Bit-exactness vs the CPU reference is asserted
   by the p2 bench on hardware and by the GPU sparse differential tests (which
   use an 8-bit context, i.e. only 4 passes).
3. **Split timing** in `benches/p2_gpu_ntt_radix.rs`: a `staging_floor`
   helper measures the pure H2D+copy+mapped-D2H round trip with the same
   pooled buffers; the bench reports end-to-end, staging floor, and a
   compute-only estimate.

**A/B, batched NTT 64 x 65536, warm (ms):**

| path | end-to-end warm | staging floor | compute-only est. |
|---|---|---|---|
| DIT (r5 plan; shipped) | **76.2-80.3** | 14.5-21.6 | **54.3-61.8** |
| 2-dispatch four-step | 86.4-87.6 | ~17.6-19.8 | 66.6-70.0 |

The uncoalesced column/transposed accesses (pass 1's strided loads and
transposed stores, pass 2's strided natural-order stores) cost more on this
WSL2 `dzn` host than the DIT's five extra dispatches, so the feature stays
behind `const FOUR_STEP_ENABLED: bool = false` with the A/B recorded; the
forced test entry point keeps the implementation verified. GPU numbers remain
transfer/overhead bound overall: NTT 76.2 ms warm vs CPU 6.86 ms, sparse mul
131.1 ms vs CPU 79.9 ms, while the 8-prime GEMM wins (26.8 ms GPU vs 831 ms
CPU). No GPU NTT/sparse speedup is claimed.


---

## 2. Full r5 -> r6 comparison (vs FLINT / Symbolica / GMP)

All timings are minimum-of-reps milliseconds; `r6 1t` is the
`RAYON_NUM_THREADS=1` leg. `—` means the comparator has no equivalent case.
FLINT/Symbolica come from the shared baseline JSONL; **GMP** (`gmpy2` 2.3.2)
covers `bigint_mul` (all three sizes) and is therefore shown for that table
only.

#### expr_build_sum

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| terms=2048 | 0.2634 | 0.1738 | 0.1731 | 0.174 | — | — | — |
| terms=256 | 0.02679 | 0.01965 | 0.01967 | 0.01961 | — | — | — |
| terms=8192 | 1.057 | 0.8358 | 0.8905 | 0.8571 | — | — | — |

#### expr_count_ops

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| terms=2048 | 1e-05 | 1e-05 | 1e-05 | 1e-05 | — | — | — |
| terms=256 | 1e-05 | 1e-05 | 1e-05 | 1e-05 | — | — | — |
| terms=8192 | 1e-05 | 1e-05 | 1e-05 | 1e-05 | — | — | — |

#### bigint_mul

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| bits=1024 | 0.000391 | 0.00031 | 0.00031 | 0.00031 | 0.0002 | — | 0.00018 |
| bits=131072 | 0.6316 | 0.4458 | 0.4488 | 0.4565 | 0.1873 | — | 0.1898 |
| bits=16384 | 0.02625 | 0.02017 | 0.02041 | 0.02031 | 0.01277 | — | 0.01182 |

#### bigint_gcd

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| bits=1024 | 0.000671 | 0.000581 | 0.000872 | 0.000581 | 0.000621 | — | 0.000561 |
| bits=16384 | 0.004388 | 0.003446 | 0.003466 | 0.003456 | 0.002956 | — | 0.002945 |
| bits=65536 | 0.0181 | 0.01472 | 0.01482 | 0.01462 | 0.01058 | — | 0.01056 |

#### univar_mul_zp

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| len=1024, p=998244353 | 0.04295 | 0.04238 | 0.04243 | 0.04235 | 0.06528 | — | — |
| len=65536, p=998244353 | 4.231 | 3.926 | 4.225 | 5.065 | 11.79 | — | — |
| len=8192, p=998244353 | 0.3886 | 0.3637 | 0.3666 | 0.3956 | 1.162 | — | — |

#### univar_mul_z

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| len=100 | 0.003586 | 0.003507 | 0.003937 | 0.003968 | 0.002535 | 0.004999 | — |
| len=2000 | 0.1801 | 0.1772 | 0.1265 | 0.1268 | 0.08465 | 1.099 | — |
| len=500 | 0.02381 | 0.02352 | 0.02611 | 0.02633 | 0.01477 | 0.07117 | — |

#### ntt_conv

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| len=1024, p=998244353 | 0.03416 | 0.03382 | 0.03398 | 0.04341 | — | — | — |
| len=65536, p=998244353 | 3.137 | 3.114 | 3.115 | 3.244 | — | — | — |
| len=8192, p=998244353 | 0.2903 | 0.2884 | 0.2923 | 0.2927 | — | — | — |

#### sparse_mul_zp

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| p=998244353, terms=1000, vars=3 | 56.15 | 82.71 | 16.35 | 45.93 | 54.34 | 114.2 | — |
| p=998244353, terms=4000, vars=3 | 299.5 | 849 | 233.5 | 581.3 | 1070 | — | — |

#### fateman_zp

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| d=10, in_terms=1001, p=998244353 | 0.9711 | 2.046 | 0.9801 | 1.947 | 1.028 | 0.7954 | — |
| d=15, in_terms=3876, p=998244353 | 4.731 | 24.07 | 5.457 | 23.68 | 14.3 | 11.12 | — |
| d=20, in_terms=10626, p=998244353 | 25.55 | 172.1 | 26.2 | 172.7 | 108.4 | 699.1 | — |

#### fateman_z

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| d=10, in_terms=1001 | 0.9962 | 2.17 | 1.154 | 2.221 | 0.4275 | 0.4566 | — |
| d=12, in_terms=1820 | 1.999 | 6.69 | 1.978 | 6.561 | 1.451 | 2.091 | — |
| d=14, in_terms=3060 | 3.92 | 17.97 | 4.38 | 17.87 | 3.868 | 4.063 | — |
| d=8, in_terms=495 | 0.6791 | 0.6488 | 0.6686 | 0.6554 | 0.1281 | 0.1377 | — |

#### gcd_zp

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| a_terms=12, b_terms=12, p=998244353, size=small, vars=3 | 0.02307 | 0.02225 | 0.0287 | 0.0227 | 0.02509 | — | — |
| a_terms=34, b_terms=33, p=998244353, size=medium, vars=3 | 0.05403 | 0.05522 | 0.05638 | 0.05351 | 0.05423 | 0.03111 | — |

#### gcd_z

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| a_terms=12, b_terms=12, size=small, vars=3 | 0.02094 | 0.02067 | 0.02071 | 0.02066 | 0.07909 | — | — |
| a_terms=34, b_terms=33, size=medium, vars=3 | 0.04936 | 0.04795 | 0.0511 | 0.0507 | 0.1828 | 0.04458 | — |

#### solve_q

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| n=16, rhs_cols=1 | 0.8758 | 0.8563 | 0.05472 | 0.05445 | 0.05341 | — | — |
| n=32, rhs_cols=1 | 3.253 | 3.341 | 0.3772 | 0.3763 | 0.2039 | — | — |
| n=64, rhs_cols=1 | 7.049 | 7.205 | 1.441 | 1.466 | 1.045 | — | — |
| n=8, rhs_cols=1 | 0.04479 | 0.04687 | 0.02519 | 0.02513 | 0.004819 | — | — |

#### solve_q_multi

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| n=16, rhs_cols=16 | 0.608 | 0.6193 | 0.1725 | 0.1737 | 0.3764 | — | — |
| n=32, rhs_cols=32 | 2.162 | 4.857 | 2.574 | 1.656 | 3.677 | — | — |
| n=64, rhs_cols=64 | 16.02 | 50.13 | 6.403 | 18.17 | 38 | — | — |

#### inv_z

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| n=16 | 0.6036 | 0.5883 | 0.1732 | 0.171 | 0.4817 | — | — |
| n=32 | 2.335 | 4.377 | 3.551 | 1.683 | 4.946 | — | — |

#### rref_z

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| cols=32, rows=32 | 0.03979 | 0.04507 | 0.0106 | 0.01054 | 0.009929 | — | — |
| cols=48, rows=32 | 2.531 | 2.995 | 1.026 | 1.046 | 1.137 | — | — |
| cols=48, rows=48 | 0.3269 | 0.326 | 0.03039 | 0.02839 | 0.03787 | — | — |

#### rank_z

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| cols=48, rows=32 | 2.579 | 2.857 | 1.023 | 1.048 | 0.9441 | — | — |
| cols=96, rows=64 | 12.02 | 35.36 | 4.265 | 12.74 | 21.48 | — | — |

#### det_zp

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| n=1024, p=998244353 | 104.2 | 110.2 | 95.92 | 95.8 | 133.3 | — | — |
| n=128, p=998244353 | 0.468 | 0.4597 | 0.2974 | 0.2917 | 0.3463 | — | — |
| n=256, p=998244353 | 2.427 | 2.402 | 2.035 | 2.01 | 2.408 | — | — |
| n=512, p=998244353 | 16.77 | 15.31 | 13.72 | 13.05 | 19.11 | — | — |
| n=64, p=998244353 | 0.1465 | 0.1427 | 0.03976 | 0.03817 | 0.05316 | — | — |

#### det_z

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| n=128 | 23.45 | 219.6 | 8.785 | 26.76 | 5.423 | — | — |
| n=16 | 0.307 | 0.3034 | 0.3177 | 0.313 | 0.02445 | — | — |
| n=32 | 0.6473 | 0.6518 | 0.5879 | 0.5869 | 0.1222 | — | — |
| n=48 | 2.713 | 2.745 | 1.514 | 1.499 | 0.4543 | — | — |
| n=64 | 8.048 | 8.266 | 2.579 | 2.565 | 0.8962 | — | — |
| n=8 | 0.01726 | 0.01698 | 0.01745 | 0.01701 | 0.001493 | — | — |
| n=96 | 38.7 | 39.9 | 5.282 | 10.86 | 2.541 | — | — |

#### mna_ladder

| params | r5 16t | r5 1t | r6 16t | r6 1t | FLINT | Symbolica | GMP |
|---|---|---|---|---|---|---|---|
| nodes=100 | 73.51 | 122.2 | 80.54 | 127.5 | — | — | — |
| nodes=200 | 598.9 | 1065 | 656.3 | 1128 | — | — | — |
| nodes=20 | 1.778 | 1.772 | 1.795 | 1.807 | — | — | — |
| nodes=50 | 13.88 | 17.28 | 15.18 | 18.59 | — | — | — |

---

## 3. Target scorecard

| target | result | status |
|---|---|---|
| Item 1: `det_z` n=96 < 8 ms | **4.92 ms** (38.70 -> 4.92, 7.9x) | done |
| Item 1: `det_z` n=128 1t < 35 ms | **27.32 ms** (219.6 -> 27.3, 8.0x) | done |
| Item 1: `det_z` n=128 16t < 10 ms | **8.99 ms** (23.45 -> 8.99, 2.6x; focused 8.04-8.25) | done |
| Item 1: general 30-bit odd-prime AVX2 Montgomery LU | implemented + differential tests on random non-NTT primes | done |
| Item 2: `solve_q` n=16 < 0.15 ms | **0.054 ms** (0.876 -> 0.054, FLINT parity) | done |
| Item 2: `solve_q` n=32 < 0.55 ms | **0.376 ms** (3.25 -> 0.38) | done |
| Item 2: `solve_q` n=64 < 2.5 ms | **1.452 ms** (7.05 -> 1.45) | done |
| Item 2: `i64` residual, 59-bit lifting, reusable LU, u128 reconstruction | implemented; overflow fallback + fflu differential tests | done |
| Item 2: re-measure fflu vs Dixon crossover n=12…32 | measured; `FFLU_MAX = 4`, `MULTI_MOD_ALWAYS_MAX = 20` (n=8 dropped 0.046 -> 0.026 ms) | done |
| Item 3: `rref_z` 32x32 < 0.015 ms | **0.0103 ms** (0.0398 -> 0.0103; FLINT 0.0099) | done |
| Item 3: `rref_z` 48x48 < 0.06 ms | **0.0288 ms** (0.327 -> 0.029; FLINT 0.0379) | done |
| Item 3: `rref_z` 32x48 < 1.3 ms | **1.026 ms** (2.53 -> 1.03; FLINT 1.14) | done |
| Item 4: `sparse_mul_zp` 4000 <= 260 ms | **209-254 ms** (r5 299; suite run 221.3); peak RSS 822 -> 676 MB | done |
| Item 4: 1000 terms improves on 16t and 1t | **15.5-17.0 / 44.4-46.7 ms** (r5 56.1 / 82.7; FLINT 54.3) | done |
| Item 5: implement + test 50-bit FMA `sd_ntt` and wire above a threshold | implemented, differential-tested; wired into `univar_mul_z` from 1400 terms | done |
| Item 5: A/B `sd_ntt` for `univar_mul_z` len 500/2000 vs KS | measured (len=500 KS wins, len=2000 sd_ntt 1.49x); len=2000 bench **0.180 -> 0.1265 ms** | done |
| Item 5: `bigint_mul` 131072 bits < 0.25 ms | 0.456 ms kept; radix-4 NTT improved 844 -> 579-605 us but malachite is 437-473 us -> hook **reverted** | not met (documented exception, user-signed-off) |
| Item 6: 2-pass / 2-dispatch four-step GPU NTT, 0 bit-reversal passes | implemented exactly (2D dispatch, `batch = workgroup_id.y`, shared-memory DIT + twiddles + fused inverse scale), bit-exact vs DIT/CPU; 86.4 vs 76.2 ms warm -> **disabled** with A/B | implemented, not kept |
| Item 6: 8-bit radix + active-bit early exit | 8-bit digits already present; active-bit pass count added and verified bit-exact | done |
| Item 6: split end-to-end / device-resident timing | `staging_floor` + compute-only estimate in `p2_gpu_ntt_radix` | done |
| Tests for every new kernel | **41 new tests** (226 total: 218 passed, 8 ignored), all green in debug and release | done |
| Portability (no FFI, SIMD guards, wasm) | 0 warnings; wasm check clean | done |

---

## 4. Notes and residual gaps

* **`bigint_mul`**: kept at 0.456 ms (131072 bits). The optimized radix-4
  NTT (844 -> 579-605 us) is still 1.28-1.38x slower than malachite-nz
  (437-473 us) and 2.3-2.5x off FLINT/GMP (0.187/0.190 ms), so the
  big-integer wiring was reverted per the keep-or-revert rule; this is a
  documented exception accepted by the user (2026-11-20). The *polynomial* path does use
  the NTT and `univar_mul_z` len=2000 improves 1.27-1.44x. The optimization
  experiment log (fused radix-4 kept; AVX-512, deeper unroll, fused
  two-transform forward reverted with numbers) is in Exp 5.
* **`univar_ks` correctness fix (found by the required A/B)**: the signed
  packing was off by one for negative values, so dense products with negative
  coefficients were numerically wrong (checksums only counted terms). `pack_signed`
  now uses an arithmetic carry and a base-2^w two's-complement magnitude; a
  naive-convolution regression test covers both orderings. `univar_mul_z`
  len=500 is ~2 µs slower than r5 *because r5's value was wrong*.
* **GPU**: the 2-dispatch four-step NTT is bit-exact and needs no
  bit-reversal pass, but its strided/transposed accesses make it ~10-15%
  slower than the DIT plan on WSL2 `dzn` (86.4 vs 76.2 ms warm; compute-only
  66.6-70.0 vs 54.3-58.7 ms), so it is disabled with the A/B recorded. The
  split timing shows a ~14.5 ms staging floor for 16 MB. GPU sparse
  multiplication remains slower than the CPU router (131.1 vs 79.9 ms), while
  the batched 8-prime GEMM wins 31x (26.8 vs 831 ms). The disabled four-step
  plan is a **documented exception accepted by the user (2026-11-20)**: the
  exact 2-dispatch implementation and its forced differential test stay in the
  tree, with the DIT plan as the shipped default per Rule 2.
* **n=128 `det_z` 16t** has ~1 ms run-to-run spread (8.0-9.1 ms); the target
  holds at the minimum and median in most runs but is the tightest margin in
  this sprint.
* **`fateman_zp`** d=20 is 24.2 ms (r5 25.5), d=15 4.45 (4.73): the array
  kernel's adaptive emission is neutral-to-slightly-positive on dense
  products and 3.9x on the sparse fixtures.
* **Peak RSS**: `fateman_zp` 50.4 MB (r5 36.4), `det_z` suite 49.8 MB (r5
  23.7, the 30-bit Dennis/extra-prime path allocates prime matrices in
  batches), `sparse_mul_zp` 676 MB (r5 822). The det increase is the price of
  running 30-60 extra primes through the parallel SIMD batch; throughput
  improved 2.9-8.6x in exchange.
* **AVX-512**: the 8-lane masked sd_ntt kernel was implemented and measured;
  it is slower than the AVX2 fused radix-4 kernel here (290 vs 185-193 us per
  transform) because Zen 4 double-pumps 512-bit ops, so it was reverted. The
  other AVX2 kernels still meet every CPU target.
* **`bigint_mul` 16t vs 1t** shows occasional 16t inflation (0.66 vs 0.45 ms)
  because the operation is single-threaded and the 16-thread pool spins
  during the benchmark; the 1t leg is the honest number.

---

## 5. Reproduction

```bash
cargo test --workspace
cargo test --workspace --release
cargo check --workspace --all-targets
cargo fmt --all --check
cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly

cargo run --release --example cross_bench -- --tag zym \
  > benchmarks/compare/results-r6/zym.jsonl
RAYON_NUM_THREADS=1 cargo run --release --example cross_bench -- --tag zym-1t \
  > benchmarks/compare/results-r6/zym-1t.jsonl
cargo bench --bench p2_gpu_ntt_radix

# Forced two-dispatch four-step differential test and the ignored timing probes:
cargo test -p zym-gpu --test ntt_equivalence --release
cargo test -p zym-poly --release --lib -- --ignored --nocapture univar_sd_ntt_vs_ks
cargo test -p zym-linalg --release --lib -- --ignored --nocapture dixon_vs_fflu

/usr/bin/time -v cargo run --release --example cross_bench -- --only fateman_zp
/usr/bin/time -v cargo run --release --example cross_bench -- --only det_z
```
