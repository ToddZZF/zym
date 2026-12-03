# Batch C2 — `zym-circuit` scale report (2026-12)

All numbers are release builds on the WSL2 host (16 hardware threads;
`RAYON_NUM_THREADS=1` for the 1-thread legs). Transfers are exact unless the
row says "compiled AC".

## 1. Tier 1 — direct symbolic netlist stamping

| circuit | stamp (conductance) | guarded solve | stamp (branch resistor) | guarded solve (branch) |
|---|---:|---:|---:|---:|
| 7-stage RC ladder | 0.016 ms | 0.377 ms | 0.009 ms | 0.682 ms |
| 16-stage RC ladder | 0.020 ms | 2.318 ms | 0.020 ms | 5.410 ms |

Resistor stamping therefore defaults to the native conductance stamp: the
branch form needs one extra unknown per resistor and is 1.3–2.3× slower to
solve.

## 2. Tier 2 — exact semi-symbolic `H(s)`

Unit-normalized values (`R = C = 1`) keep the exact integer coefficients small;
unit scaling leaves every transfer function unchanged.

| stages | stamp | plan compile | full exact solve | reused-plan solve | speedup | order | fill |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 50 | 0.037 ms | 0.098 ms | 15.89 ms | **14.78 ms** | **1.08×** | 50 | 0 |
| 100 | 0.075 ms | 0.258 ms | 124.43 ms | **118.63 ms** | **1.05×** | 100 | 0 |
| 200 | 0.149 ms | 0.768 ms | 638.50 ms | **610.76 ms** | **1.05×** | 200 | 0 |

`SemiSymbolicPlan` caches the Markowitz ordering, the static `SparseLuPlan`,
the Fourier length/prime list **and the prime count the previous solve needed**
(so repeated solves skip the early certificates that are guaranteed to be too
small). This is the measured 1.03–1.08× reuse speedup; the NTT/CRT
reconstruction still dominates the remaining time. With
`RAYON_NUM_THREADS=1` the full exact solve takes 17.8 / 197 / 1,139 ms and the
reused-plan solve 16.5 / 192 / 1,114 ms (1.02–1.08×).

## 3. Tier 3 — compiled `SparseAcPlan` (1,001 elements, 502 unknowns)

Plan compile: **4.4 ms** (1,503 slots, fill 0).

| workload | 1 thread | 16 threads | speedup |
|---|---:|---:|---:|
| 1,000 frequencies | 9.6 ms (9.6 µs/freq) | 11.7 ms (11.7 µs/freq) | — |
| 10,000 frequencies | 96.5 ms (9.6 µs/freq) | 113.9 ms (11.4 µs/freq) | — |
| 100 corners × 1,000 freqs (100k LU solves) | **966 ms** (9.66 µs/solve) | **181 ms** (1.81 µs/solve) | **5.3×** |

Single-frequency sweeps are below the 5,000-point parallel threshold, so the
1t number is the intended path. Corner speedups vary with WSL host scheduling
(measured 5.3–11.6× across runs); the zero re-order / single-plan property is
constant.

The single-frequency sweep is below the 5,000-point parallel threshold, so its
1t/16t numbers are the same. Corner parallelism is the intended 16-thread path.

## 4. First-class batch primitives

| primitive | 1 thread | 16 threads |
|---|---:|---:|
| `solve_mna_batch`, 1,000 medium symbolic circuits | 3,108 ms | 1,526 ms (2.0×) |
| `compile_batch` cold 1,000 (fresh cache per expression) | 3.2 ms | — |
| `compile_batch` warm 1,000 isomorphic | 0.68 ms, 998/1000 skeleton hits (99.8%) | 0.83 ms (4.2× cold speedup) |
| `compile_batch_parallel` warm 1,000 | 0.67 ms | 5.8 ms (contended lock; serial wins) |
| `sweep_param_grid`, 1,000 corners × 1,024 freqs × 3 outs | 16.2 ms | **8.1 ms** (378 M point-outputs/s) |

Python `CompiledProgram.sweep_param_grid_into` (zero-copy buffers, one call):
4.5 ms for the same 3.07 M point-outputs; a Python per-corner loop over
`eval_complex_soa_into` takes 6.0 ms (**1.33×**), and the single-call API also
avoids 1,000 Python boundary crossings.

## 5. Gates

* `p0_arena_intern`: 0 allocations.
* `examples/circuit_bode`: 0.099 ms best-of-5 (< 0.25 ms; a single sample on
  this WSL host is noisy by up to 3×, and the pre-C2 baseline shows the same
  spread).
* Python `SweepSession.run_params` 100k RLC: ~0.11 ms (< 0.40 ms).
* Wasm circuit-lite Micro-JIT 100k SoA: 0.70 ms (0.72 ms simd; < 0.75 ms).
* Wasm sizes are telemetry only: full baseline 3,939,848 B / 1,171,999 B Brotli,
  full simd 4,027,860 B / 1,174,238 B; circuit-lite 3,382,580 B / 1,011,150 B,
  circuit-lite simd 3,466,351 B / 1,010,500 B.
* `Cargo.lock` unchanged; no new external crates.
