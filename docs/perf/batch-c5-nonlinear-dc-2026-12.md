# Batch C5 — compiled lockstep AVX-512/AVX2 nonlinear DC / PVT Newton + DC→AC

**Date:** 2026-12-04  
**Host:** AMD Ryzen 7 8845H (16 threads, AVX2 + FMA + AVX-512F/DQ), WSL2,
Linux 6.18, `--release` (`bench` profile, LTO, `target-cpu` defaults)  
**Crates:** `zym-circuit` (`dc_nonlinear`, `dc_simd`), `zym-jit`,
`zym-rules`, `zym-linalg`, `zym` facade, `zym-py`, `zym-wasm`.

## 1. What was built

- `NonlinearNetlist` wraps the unchanged linear `Netlist` and adds arbitrary
  `zym-core` expression currents (plus diode / smooth NMOS+PMOS / Ebers–Moll
  helpers). Every device is differentiated **exactly** with
  `zym-rules::diff` + `simplify_fast` at plan-compile time.
- All device currents and all non-zero partials are fused into **one**
  multi-output `FlatProgram`, so `exp(V/Vt)` is evaluated once per device per
  Newton step and shared by the current and its conductance (CSE).
- The linear DC MNA pattern is merged with every structural Jacobian entry and
  ordered/factored **once** (`markowitz_order` + `SparseLuPlan`). The diagonal
  `gmin` is part of the compiled structure.
- Batch Newton replays that plan lockstep over `W = 8` (AVX-512) or `W = 4`
  (AVX2) cases. Values are plain `[f64; W]` slot-major (`1×` the scalar
  memory), one FMA per elimination multiply-add, one hoisted reciprocal per
  pivot row. A cold zero-pivot guard masks the failing lanes.
- Converged lanes freeze immediately; the block exits when `active_mask == 0`.
  Stubborn lanes are rescued **after** the block by a cold scalar
  `gmin`-stepping → source-stepping continuation, so the lockstep path never
  pays for robustness.
- `solve_dc_sweep_into` marches contiguous blocks with warm starts (the next
  block starts from the last converged point, broadcast to all lanes) inside
  parallel chunks; a tighter `max_step_v` clamp on warm blocks avoids
  overshooting steep transfer-curve segments.
- `compile_ac_template` compiles one `SparseAcPlan` from the linear netlist
  plus one placeholder VCCS per device port; `dc_then_ac_corners` fills the
  per-corner conductances into that single plan (0 re-ordering) and runs C4's
  lockstep AC corner sweep.
- `ZYM_DC_SIMD=off|avx2|avx512|auto` (default `auto`) plus the explicit
  `DcSimdMode` enum drive exact A/B runs.

Each Newton iteration performs **zero heap allocations**: per-thread
64-byte-aligned buffers are grown once, the JIT entry point takes caller-owned
pointer tables (`eval_multi_real_ptrs_into`), and the native AVX-512/AVX2
kernels are compiled once at plan build. `tests/c5_zero_alloc.rs` proves this
with a counting global allocator (0 allocations for scalar/AVX2/AVX-512 legs).

## 2. CMOS inverter 1,000-point DC transfer sweep (5 unknowns, 11 slots)

| mode | cold total | cold µs/pt | cold iters | warm total | warm µs/pt | warm iters | warm speedup |
|---|---:|---:|---:|---:|---:|---:|---:|
| scalar | 4.428 ms | 4.428 | 7.35 | 1.619 ms | 1.619 | 2.65 | 1.00× |
| AVX2 (W=4) | 0.321 ms | 0.321 | 7.35 | 0.156 ms | 0.156 | 2.92 | 10.40× |
| AVX-512 (W=8) | **0.247 ms** | **0.247** | 7.35 | **0.126 ms** | **0.126** | 3.15 | **12.87×** |

1-thread (`RAYON_NUM_THREADS=1`). Cold AVX-512 is **17.95×** faster than
scalar; warm starting cuts Newton iterations from 7.35 to ≈3 and another
1.9× of wall time.

16 threads:

| mode | cold total | cold µs/pt | warm total | warm µs/pt |
|---|---:|---:|---:|---:|
| scalar | 0.458 ms | 0.458 | 0.257 ms | 0.257 |
| AVX2 | 0.083 ms | 0.083 | 0.067 ms | 0.067 |
| AVX-512 | **0.069 ms** | **0.069** | **0.065 ms** | **0.065** |

## 3. 10-stage CMOS analog chain × 1,000 PVT corners (14 unknowns, 46 slots)

| mode | 1t total | 1t µs/corner | speedup | 16t total | 16t µs/corner | speedup |
|---|---:|---:|---:|---:|---:|---:|
| scalar | 25.440 ms | 25.440 | 1.00× | 2.499 ms | 2.499 | 1.00× |
| AVX2 | 1.399 ms | 1.399 | 18.18× | 0.168 ms | 0.168 | 14.88× |
| AVX-512 | **1.052 ms** | **1.052** | **24.18×** | **0.129 ms** | **0.129** | **19.34×** |

8.58 Newton iterations/corner, 0 failed corners in every leg.

## 4. 200-node / 401-element diode–resistor mesh × 256 corners

202 unknowns, 603 static slots, fill 0.

| mode | 1t total | 1t µs/corner | speedup | 16t total | 16t µs/corner | speedup |
|---|---:|---:|---:|---:|---:|---:|
| scalar | 313.088 ms | 1223.001 | 1.00× | 31.450 ms | 122.851 | 1.00× |
| AVX2 | 24.476 ms | 95.609 | 12.79× | 2.754 ms | 10.759 | 11.42× |
| AVX-512 | **20.517 ms** | **80.143** | **15.26×** | **2.744 ms** | **10.719** | **11.46×** |

32.88 iterations/corner (long ladder), 0 failed corners.

## 5. End-to-end `dc_then_ac_corners`: 256 corners × 256 frequencies

| threads | total | µs/corner | Bode points |
|---|---:|---:|---:|
| 1 | **0.695 ms** | 2.714 | 65,536 |
| 16 | 0.851 ms | 3.322 | 65,536 |

The 16-thread run is slower than 1 thread: at this size the DC solve is only a
few hundred µs and the AC corner sweep already uses its own lockstep tiling,
so the extra dispatch dominates. The pipeline is correctness-checked against a
manually linearized `Netlist` to `< 1e-12` and its exact adjoint against
`direct_sensitivities_at` in `tests/c5_nonlinear_dc.rs`.

## 6. Python zero-copy batch (10-stage chain, 1,000 PVT corners)

Release wheel, CPython 3.12, `numpy.float64` buffers:

| path | total | µs/corner |
|---|---:|---:|
| `solve_batch_into` (zero-copy buffer input/output) | **0.194 ms** | **0.194** |
| Python `solve_single` loop | 8.309 ms | 8.309 |
| speedup | **42.86×** | |

Batch and per-corner solutions agree bit-for-bit on this workload. The script
is `crates/zym-py/tests/bench_c5_nonlinear_dc.py`.

## 7. Correctness evidence

- Diode + resistor: exact Shockley KCL at `-5 V … +10 V` (overflow knee hit).
- Purely linear DC plan: capacitors are open and inductors are exact shorts.
- CMOS inverter 100-point warm sweep: < 10 iterations/point, `< 1e-11` KCL
  residual, monotone transfer curve, sane switching threshold.
- BJT common-emitter and MOSFET common-source with Miller `Cgd` + `CL`:
  `linearize_to_ac` gain matches a five-point DC perturbation to `< 1e-8`.
- `dc_then_ac_corners` Bode values match a manually linearized netlist to
  `< 1e-12` for both the diode-loaded RC amplifier and the MOSFET
  common-source stage with Miller `Cgd` + `CL` (8 PVT corners per stage); the
  MOSFET analytic `gm`/`gds` also match the fused symbolic derivatives. Exact
  adjoint matches the direct sensitivity solve to `< 1e-11` relative.
- SIMD parity: scalar/AVX2/AVX-512 agree to `< 1e-11` for
  `n_cases ∈ {1, 3, 4, 7, 8, 9, 17, 100}` including a stiff first corner.
- A deliberately tight `max_iters=6` batch exercises the cold continuation
  fallback for the stiff corner while its neighbours converge on the fast
  lockstep path.
- 200-node diode ladder and a 120-stage / 240-transistor CMOS chain converge
  with `< 1e-10` residual.
- Python: 6 C5 tests pass; full suite 159 passed.
- Wasm: C5 suite 31/31 in both `full` and `circuit-lite`; `circuit-lite` still
  has 0 `zym-groebner` / 0 `zym-calculus`.

### Portability

`cargo check -p zym-circuit --target aarch64-unknown-linux-gnu` passes with 0
warnings (the scalar fallback path), and the x86-64 SIMD paths are behind both
`#[cfg(target_arch = "x86_64")]` and runtime feature detection.

## 8. Wasm telemetry (not a gate)

Raw `wasm-bindgen --target nodejs` artifacts: `full` ≈ 5.19 MB,
`circuit-lite` ≈ 4.50 MB (build-to-build spread is tens of bytes). Both C5
bindings compile into `circuit-lite`; the bundle still has 0 `zym-groebner`,
0 `zym-calculus`, 0 `wgpu`, 0 `rayon`.

## 9. Reproduction

```bash
cargo bench --bench c5_nonlinear_dc
RAYON_NUM_THREADS=1 cargo bench --bench c5_nonlinear_dc
ZYM_DC_SIMD=avx2 cargo bench --bench c5_nonlinear_dc
cargo test -p zym-circuit --test c5_nonlinear_dc
cargo test -p zym-circuit --test c5_zero_alloc
/tmp/zym-py-venv/bin/python -m pytest crates/zym-py/tests/test_c5_nonlinear_dc.py
node crates/zym-wasm/tests/c5_nonlinear_dc.mjs <pkg-dir>
```
