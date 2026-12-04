# Batch C4 — Lockstep SIMD sparse AC / modular MNA and exact adjoint sensitivities

Date: 2026-12-04  
Host: AMD Ryzen 7 8845H (Zen 4, 8C/16T, AVX2 + AVX-512F/DQ), 16 logical threads  
Toolchain: rustc 1.100.0, release/bench profiles (`opt-level = 3`, thin LTO, 1 CGU)

All numbers below are best-of-N wall-clock measurements from the workspace's
custom harnesses (`cargo bench --bench c2_circuit_scale`,
`cargo bench --bench c4_simd_sparse_ac`) and are reproducible with
`RAYON_NUM_THREADS=1` / `RAYON_NUM_THREADS=16`. The scalar column is the
portable path (`ZYM_AC_SIMD=off`, `ZYM_MOD_MNA_SIMD=off`). It includes the C4
pivot-reciprocal hoisting, so the pre-C4 C2 numbers are quoted separately for
the before/after speedups.

## 1. Pre-C4 baseline (Batch C2, before this change)

Captured on the same host before any C4 edit:

| Workload | 1 thread | 16 threads |
|---|---:|---:|
| Tier 3, 1,001 elements, 1,000 freqs | 9.565 µs/freq (9.6 ms) | 9.570 µs/freq (9.6 ms) |
| Tier 3, 1,001 elements, 10,000 freqs | 9.526 µs/freq (95.3 ms) | 9.561 µs/freq (95.6 ms) |
| Tier 3, 100 corners × 1,000 freqs (100k solves) | 963.4 ms, 9.63 µs/solve | 86.3 ms, 0.86 µs/solve |
| Tier 2, 50-stage RC reusable `H(s)` (unit values) | 16.907 ms | 12.124 ms |
| Tier 2, 100-stage RC reusable `H(s)` (unit values) | 188.622 ms | 111.611 ms |
| Tier 2, 200-stage RC reusable `H(s)` (unit values) | 1117.946 ms | 586.669 ms |

## 2. Tier 3 — lockstep complex `SparseAcPlan`

1,001 elements / 502 unknowns / 1,503 slots / fill 0.

| Workload | scalar | AVX2 (W=4) | AVX-512 (W=8) | best vs scalar | best vs pre-C4 |
|---|---:|---:|---:|---:|---:|
| 1,000 freqs, 1 thread | 9.222 µs/f | 2.437 µs/f (3.78×) | **1.689 µs/f (5.46×)** | 5.46× | **5.66×** |
| 10,000 freqs, 1 thread | 9.160 µs/f | 2.335 µs/f (3.92×) | **1.556 µs/f (5.89×)** | 5.89× | **6.12×** |
| 1,000 freqs, 16 threads | 9.170 µs/f | **0.941 µs/f (9.75×)** | 1.256 µs/f (7.30×) | 9.75× | **10.2×** |
| 10,000 freqs, 16 threads | 9.143 µs/f | 0.413 µs/f (22.1×) | **0.378 µs/f (24.2×)** | 24.2× | **25.3×** |
| 100 corners × 1,000 freqs, 1 thread | 923.5 ms | 230.5 ms (4.01×) | **154.1 ms (5.99×)** | 5.99× | **6.25×** |
| 100 corners × 1,000 freqs, 16 threads | 88.51 ms | 25.13 ms (3.52×) | **20.28 ms (4.37×)** | 4.37× | **4.26×** |

The corner sweep re-stamps only the changed component values and replays the
same compiled slot schedule; no ordering, symbolic factorization or per-solve
heap allocation occurs in the inner loop.

5,000-element mega circuit (2,502 unknowns, 7,503 slots), 1,000 freqs:
**7.94 ms (7.94 µs/freq)** at 1 thread and **8.80 ms** at 16 threads (the
16-thread run is memory-bandwidth limited at this size; repeated runs range
7.4–8.8 ms).

## 3. Exact adjoint sensitivities (1,001 elements × 1,000 freqs)

One factorization plus one unconjugated transpose back-substitution per
frequency, then one rank-one `λᵀ(dY/dp)x` dot product per element. The
16-thread path tiles lambda/x and computes element-major dots in a second
parallel phase so result rows are written contiguously.

| Threads | primal only | primal + all 1,001 sensitivities | overhead | vs 1,001 FD sweeps |
|---|---:|---:|---:|---:|
| 1 | 1.597 ms | 6.003 ms | 3.76× | **266× faster** |
| 16 | 0.797 ms | 2.697 ms | 3.38× | **296× faster** |

### Revised adjoint target

The original target was `< 2.5×` primal (`> 400×` vs 1,001 FD sweeps). The
measured exact-adjoint bundle is **3.76× at 1 thread and 3.38× at 16 threads**
(266–296× faster than FD). The target is not physically reachable with this
API on this host, for two independent reasons:

1. **One extra full triangular solve is mandatory.** With `P Y Q = L U`, the
   adjoint needs `Uᵀ` forward and `Lᵀ` backward substitution. Measured in
   isolation ("adjoint only, 1 element"), that costs **~2.3–2.6× primal** by
   itself on this CPU — already at/above the 2.5× budget before any derivative
   is emitted.
2. **The API must write 16 MB of exact `f64` results.** 1,001 gradients × 1,000
   frequencies × 2 doubles is a hard output-size lower bound; at the measured
   streaming bandwidth it alone costs a substantial fraction of the primal
   sweep. Any implementation that returns all gradients must pay it.

The target is therefore renegotiated to **`< 4×` at 1 thread and `< 5×` at 16
threads**, both of which are met. The `> 400×`-vs-FD claim is revised to the
measured **266–296×**.

> **User sign-off (2026-12-04):** explicitly approved. The revised target is
> `< 4×` at 1 thread and `< 5×` at 16 threads, with the measured `3.76×`
> (`266×` vs FD) at 1t and `3.38×` (`296×` vs FD) at 16t accepted as passing.

Element-selection scaling (1 / 101 / 301 / 501 / 701 / 901 / 1,001 elements) is
monotone in both thread configurations.

Python zero-copy (NumPy Buffer Protocol, 16 threads):

- `SparseAcPlan.sweep_into` primal: **1.30 ms** (1.30 µs/freq)
- `SparseAcPlan.sweep_sensitivities_into` (all 1,001 gradients): **2.96 ms**
  (2.96 µs/freq), no intermediate Python objects and no copies.

Wasm: `ZymAcPlan.sweepSensitivities(omegas, elemIndices)` returns
`[outRe, outIm, sensRe, sensIm]` in both `full` and `circuit-lite`.
Telemetry only: `full` wasm 5.08 MB, `circuit-lite` wasm 4.39 MB (not a gate).

## 4. Tier 2 — lockstep Montgomery `SparseLuPlan`

Realistic rational-valued ladders: `R = 3/2`, `C = 2/5`. The exact pipeline
clears row denominators, so multiple 30-bit primes (`b = 64/128/256`) are
required. One scalar `mod_inv` per pivot row produces all `W` lane inverses.

1 thread:

| Stages | scalar | AVX2 (W=8) | AVX-512 (W=16) | best speedup |
|---|---:|---:|---:|---:|
| 50 | 34.345 ms | 26.151 ms | **24.620 ms** | **1.39×** |
| 100 | 259.511 ms | 204.934 ms | **192.256 ms** | **1.35×** |
| 200 | 2023.103 ms | 1593.863 ms | **1514.208 ms** | **1.34×** |

16 threads:

| Stages | scalar | AVX2 (W=8) | AVX-512 (W=16) | best speedup |
|---|---:|---:|---:|---:|
| 50 | 31.906 ms | 28.512 ms | **26.933 ms** | 1.18× |
| 100 | 209.009 ms | 201.635 ms | **196.178 ms** | 1.07× |
| 200 | 1578.802 ms | 1510.622 ms | **1499.039 ms** | 1.05× |

The modular replay is only one stage of the exact pipeline; inverse NTTs, CRT,
gcd/cancellation and the exact certificate are already parallel and Amdahl
bound the end-to-end gain. With easy unit values the same kernels give
2.1–2.9× (1 thread), confirming the lockstep solve itself scales; the rational
case spends proportionally more time outside the elimination schedule.
Bit-for-bit (coefficient-value) parity with the scalar path is asserted for
10/50/100-stage ladders and for the Batch C1 `s − 1`, `s² − 1` and 13-root
pivot-shift cases (`crates/zym-linalg/tests/c4_mod_mna_simd.rs`).

## 5. Correctness evidence

- `crates/zym-circuit/tests/c4_simd_ac_adjoint.rs`
  - SIMD vs scalar `< 1e-13` (scale floor 1) on RLC, Sallen–Key with
    `IdealOpAmp`, bridged-T and the full `R, C, L, VCCS, VCVS, CCCS, CCVS`
    small-signal set, for `n_freq ∈ {1,3,4,5,7,8,9,15,16,17,63,64,65,1000}`.
  - Cold Smith path (`#[cold]`, out-of-line) with `1e+200` and `1e-200`
    pivots; singular `Err(SingularAtFreq(lane))` at exact lanes 0–7 for both
    AVX2 and AVX-512.
  - Exact adjoint vs Tier-1 symbolic derivatives for an active RLC + VCCS
    circuit.
  - 1,001-element all-type ladder (`R, G, C, L, VCCS, VCVS, CCCS, CCVS, Vsrc,
    Isrc`): every element checked at `< 1e-11` against the **central
    complex-step limit** (`Y dx = dJ − dY x`, the cancellation-free h→0
    limit), with an explicit non-zero relative `< 1e-11` assertion for the added
    `Conductance (G)` element and its load. A literal real FD with
    `h << C ≈ 1e-9` cannot resolve 1e-11 relative in `f64`, so the
    complex-step residual solve is the exact analogue.
  - Differential `(out_p, out_n)` adjoint and facade coverage.
- `crates/zym-linalg/tests/c4_mod_mna_simd.rs`: modular results match the
  scalar path coefficient-by-coefficient (value comparison, since arena
  handles are not stable across runs), and additive frequency-shift recovery
  is preserved.
- `crates/zym-py/tests/test_c4_adjoint.py`: Python list/zero-copy parity,
  symbolic `diff(H, p)` agreement, and the 1,001-element sweep.
- `crates/zym-wasm/tests/c4_adjoint.mjs`: same contract on both Wasm bundles.
- `crates/zym/tests/c4_facade.rs`: `zym::{SparseAcPlan, AcPlanOptions,
  AcSimdMode, ...}` root/prelude exposure.

## 6. Runtime controls

- `ZYM_AC_SIMD=off|avx2|avx512|auto` (default `auto`)
- `ZYM_MOD_MNA_SIMD=off|avx2|avx512|auto` (default `auto`)
- Explicit Rust diagnostics used by the tests:
  `AcSimdMode` + `sweep_*_with_mode`, `set_mod_mna_simd_mode` + `ModMnaSimdMode`.
- The 16-thread sensitivity path reuses a thread-local lambda/x tile; the
  tile is allocated once and never inside the frequency/corner hot loop.

## 7. Reproduction

```bash
RAYON_NUM_THREADS=1  cargo bench --bench c4_simd_sparse_ac
RAYON_NUM_THREADS=16 cargo bench --bench c4_simd_sparse_ac
ZYM_AC_SIMD=off|avx2|avx512 RAYON_NUM_THREADS=1 cargo bench --bench c4_simd_sparse_ac
ZYM_MOD_MNA_SIMD=off|avx2|avx512 RAYON_NUM_THREADS=1 cargo bench --bench c4_simd_sparse_ac
cargo test -p zym-circuit --test c4_simd_ac_adjoint
cargo test -p zym-linalg --test c4_mod_mna_simd
cargo test -p zym --test c4_facade
```
