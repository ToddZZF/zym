# Batch C6 — compiled lockstep AVX-512/AVX2 nonlinear transient (BDF-1 / TR / BDF-2)

**Date:** 2026-12-04  
**Host:** AMD Ryzen 7 8845H (16 threads, AVX2 + FMA + AVX-512F/DQ), WSL2,
Linux 6.18, `--release` (`bench` profile, LTO, `target-cpu` defaults)  
**Crates:** `zym-circuit` (`transient`, shared `dc_nonlinear` / `dc_simd`),
`zym-jit`, `zym-rules`, `zym-linalg`, `zym` facade, `zym-py`, `zym-wasm`.

## 1. What was built

- `Waveform` adds SPICE `PULSE` / `SIN` / `PWL` / `DC` and symbolic
  `Expr { expr, time_sym }` sources to `NonlinearNetlist` through
  `add_vsrc_waveform` / `add_isrc_waveform` (plus `add_vsrc_pulse` /
  `add_vsrc_sine` conveniences). At `t = 0` the netlist element holds the exact
  `Waveform::eval(0.0)` value, so C5 `compile_dc_plan` keeps working on the same
  netlist. `Waveform::breakpoints(t0, t1)` returns exact corner times.
- `NonlinearTransientPlan::compile` merges the static linear MNA pattern with
  the capacitor companion terms `α₀C`, the inductor branch diagonal `−α₀L`,
  every nonlinear Jacobian entry and `gmin`, then runs `markowitz_order` +
  `SparseLuPlan` **once**. All nonlinear currents, all Jacobian partials and
  every symbolic waveform expression are fused into **one** `FlatProgram`
  (device currents/derivatives share their CSE'd `exp` / `sqrt`; waveform
  expressions take the interned time symbol as a third input kind).
- Companion models never change the topology:
  - BDF-1: `α₀ = 1/h`, `h_C = −C v_{n-1}/h`
  - Trapezoidal: `α₀ = 2/h`, `h_C = −2C v_{n-1}/h − i_{C,n-1}`
  - variable-step BDF-2: `α₀ = (1+2r)/(h(1+r))`,
    `α₁ = −(1+r)/h`, `α₂ = r²/(h(1+r))`, `h_C = C(α₁v_{n-1} + α₂v_{n-2})`;
  inductors reuse the same coefficients with `v ↔ I_L` and `C ↔ L`, with the
  trapezoidal branch storing the previous inductor voltage.
- Every method bootstraps its first step with L-stable BDF-1 so the trapezoidal
  rule does not inherit an `O(h)` start-up error from a discontinuous source;
  all three then show their nominal convergence order (verified in
  `tests/c6_nonlinear_transient.rs`).
- Fixed-step batch engine (`solve_fixed_step_into`): `W = 8` (AVX-512) /
  `W = 4` (AVX2) / scalar lanes in lockstep, linear predictor
  `2x_{n-1} − x_{n-2}`, one matrix stamp per step (only nonlinear Jacobian
  deltas inside Newton), converged-lane freezing, and a cold per-lane
  `h/4` sub-stepping rescue that never slows the fast block. Probe waveforms
  are written straight into the caller buffer as
  `out[corner·n_probes·(n_steps+1) + probe·(n_steps+1) + step]` with step 0 =
  the initial condition.
- Adaptive LTE engine (`solve_adaptive` / `solve_adaptive_corners_into`):
  quadratic divided-difference predictor, Milne (TR) / Gear (BDF-2) LTE
  formulas, WRMS-style scaled max error, accept/reject with 0.25–2× step
  control, exact breakpoint clamping (Pulse corners, PWL knots, sine zero
  crossings), and a `period/20` cap from the fastest sine so the controller
  cannot alias a smooth state over a fast forcing. The multi-corner entry point
  runs each corner on the persistent `zym-core` pool and eagerly interpolates
  the accepted trajectory onto a caller grid.
- `ZYM_TRAN_SIMD=off|avx2|avx512|auto` (default `auto`) and the explicit
  `DcSimdMode` drive exact A/B runs.
- `tests/c6_zero_alloc.rs` proves with a counting global allocator that
  `solve_fixed_step_into` performs **0 heap allocations** for scalar / AVX2 /
  AVX-512 after warm-up (including the `Copy` result; the status aggregates are
  lock-free atomics, not `Vec`s).

## 2. Fixed-step A/B — 1 thread (`RAYON_NUM_THREADS=1`)

`ns/corner-step = wall time / (n_corners × n_steps)`; the scalar leg is the
portable interpreted kernel, AVX2/AVX-512 use the native codegen backends, so
the speedup combines native lowering and vector width.

### 2.1 CMOS inverter — 256 PVT corners × 1,000 steps (5 unknowns, 11 slots)

| mode | total | ns/corner-step | Newton iters/step | speedup | failed | fallbacks |
|---|---:|---:|---:|---:|---:|---:|
| scalar | 233.030 ms | 910.3 | 1.43 | 1.00× | 0 | 0 |
| AVX2 (W=4) | 25.825 ms | 100.9 | 1.43 | 9.02× | 0 | 0 |
| AVX-512 (W=8) | **19.992 ms** | **78.1** | 1.43 | **11.66×** | 0 | 0 |

### 2.2 Five-stage CMOS ring oscillator — 256 corners × 1,000 steps (7 unknowns, 26 slots)

| mode | total | ns/corner-step | Newton iters/step | speedup | failed |
|---|---:|---:|---:|---:|---:|
| scalar | 2,182.497 ms | 8,525.4 | 3.11 | 1.00× | 0 |
| AVX2 (W=4) | 101.863 ms | 397.9 | 3.11 | 21.43× | 0 |
| AVX-512 (W=8) | **75.872 ms** | **296.4** | 3.11 | **28.77×** | 0 |

### 2.3 Diode rectifier + RC filter — 256 corners × 1,000 fixed steps

| mode | total | ns/corner-step | Newton iters/step | speedup | failed |
|---|---:|---:|---:|---:|---:|
| scalar | 143.149 ms | 559.2 | 2.23 | 1.00× | 0 |
| AVX2 (W=4) | 24.708 ms | 96.5 | 2.23 | 5.79× | 0 |
| AVX-512 (W=8) | **17.801 ms** | **69.5** | 2.23 | **8.04×** | 0 |

Adaptive LTE (32 corners, uniform 501-point output grid, `lte_rel_tol=1e-5`,
`lte_abs_tol=1e-9`):

| engine | wall time | steps/corner | rejected | max error vs 20,000-step fixed | step ratio |
|---|---:|---:|---:|---:|---:|
| adaptive | 13.662 ms | 554 | 2,278 | 2.04e-3 | **36× fewer** than 20,000 |

### 2.4 100-node / 500-device RC-diode line — 64 corners × 500 steps (102 unknowns, 303 slots)

| mode | total | µs/corner-step | Newton iters/step | speedup | failed |
|---|---:|---:|---:|---:|---:|
| scalar | 1,325.088 ms | 41.41 | 2.13 | 1.00× | 0 |
| AVX2 (W=4) | 123.895 ms | 3.87 | 2.13 | 10.70× | 0 |
| AVX-512 (W=8) | **107.646 ms** | **3.36** | 2.13 | **12.31×** | 0 |

## 3. Fixed-step A/B — 16 threads (`RAYON_NUM_THREADS=16`)

| case | scalar | AVX2 | AVX-512 | AVX-512 vs scalar |
|---|---:|---:|---:|---:|
| inverter, 256×1,000 | 28.220 ms | 3.192 ms | **2.645 ms** | 10.67× |
| ring oscillator, 256×1,000 | 270.796 ms | 13.946 ms | **11.491 ms** | 23.57× |
| rectifier, 256×1,000 | 20.494 ms | 3.535 ms | **2.809 ms** | 7.30× |
| RC-diode line, 64×500 | 152.963 ms | **16.228 ms** | 17.981 ms | 9.43× (AVX2) |

The line case packs 8 AVX-512 blocks for 64 corners, so at 16 threads only
8 workers run: AVX2 (16 blocks) wins there. Parallel scaling is ≈8× on the
inverter/ring (256 single-lane blocks over 16 threads) and ≈9–10× on the line.

Adaptive rectifier at 16 threads: 2.127 ms, 554 steps/corner, max error
2.04e-3 vs the 20,000-step reference (36× fewer steps).

## 4. Python zero-copy (`crates/zym-py/tests/bench_c6_transient.py`)

Ring oscillator, 256 PVT corners × 1,000 fixed steps, `solve_fixed_step_into`
on a preallocated NumPy buffer vs a per-corner Python loop calling the same
entry point one corner at a time.

| path | wall time | ns/corner-step |
|---|---:|---:|
| zero-copy batch (`solve_fixed_step_into`) | **10.582 ms** | **41.34** |
| per-corner Python loop | 498.316 ms | 1,946.55 |
| speedup | **47.09×** | 47.09× |

## 5. Verification

- `crates/zym-circuit/tests/c6_nonlinear_transient.rs` (11 tests):
  RC `O(h)` vs `O(h²)` ratios for BDF-1 / TR / BDF-2 and `<1e-6` at
  20,000 steps for the second-order methods; analytical damped RLC tank driven
  by a step (both `V_C` and `I_L`) **and** an unforced tank started from
  `InitialCondition::Explicit([V_C(0)=1, I_L(0)=0])`; diode half-wave rectifier
  steady-state peak/ripple plus adaptive-vs-fine-fixed agreement `<1e-3` at
  36× fewer steps; CMOS inverter `DcOp` start, switching, delay and `<1e-10`
  scalar/AVX2/AVX-512 parity on `/1/3/4/7/8/9/17/64/` corners; 5-stage ring
  oscillator with measurable `f_osc` and distinct 64-corner frequencies;
  100-node RC-diode line (64 corners × 500 steps, 0 NaNs, `<1e-10` SIMD
  parity); symbolic `Expr` waveform against the closed form; multi-corner
  adaptive interpolation.
- `crates/zym-circuit/tests/c6_zero_alloc.rs`: 0 allocations in
  `solve_fixed_step_into` for scalar/AVX2/AVX-512, 0 fallbacks, 0 NaNs.
- `crates/zym-py/tests/test_c6_transient.py` (7 tests): zero-copy batch,
  convergence orders, rectifier, inverter/ring, PWL + symbolic waveform,
  inductor branch companion model and explicit IC, multi-corner adaptive.
- `crates/zym-wasm/tests/c6_transient.mjs`: RC / rectifier / ring oscillator in
  both the `full` and `circuit-lite` bundles.

## 6. Workspace gates

| gate | result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo check --workspace --all-targets` | pass, 0 warnings |
| `cargo check -p zym-circuit --target aarch64-unknown-linux-gnu` | pass, 0 warnings |
| `cargo test --workspace` (debug) | 133 test binaries, 0 failures |
| `cargo test --workspace --release` | 133 test binaries, 0 failures |
| `cargo test --doc -p zym` | 9/9 pass |
| 11-crate `wasm32-unknown-unknown --no-default-features` | pass, 0 warnings |
| `zym-wasm` 4 feature combos | pass, 0 warnings |
| `circuit-lite` (`zym-groebner == 0`, `zym-calculus == 0`, Micro-JIT 100k×3 SoA) | 72/72 checks, 0.677 ms |
| `cargo bench --bench p0_arena_intern` | 0 allocations (internal assert, exit 0) |
| `cargo run --release -p zym --example circuit_bode` | 0.104 ms best-of-5 (< 0.25 ms) |
| rebuilt `zym-py` `pytest tests/` (incl. zero-dependency subprocess) | 166 passed, `sympy`/`mpmath` not imported |
| `SweepSession.run_params` 100k Bode | 0.127 ms (< 0.40 ms) |
| `Cargo.lock` | unchanged |

Bundle sizes (telemetry only): `full` 4,261,613 B, `circuit-lite` 3,704,707 B
(`wasm-bindgen --target nodejs` + `wasm-opt -O3 --strip-debug`).
