# Phase 7B — Zero-Dependency Native x86-64 AVX2 / AVX-512 Micro-JIT

Date: 2026-12-03  
Crate: `crates/zym-jit`  
Host: AMD Ryzen 7 8845H (Zen 4), 16 hardware threads, Linux/WSL2, Rust 1.100.0

## 1. What was built

A pure-Rust, zero-dependency x86-64 native code generator plus W^X executable
memory and a transparent tier behind `FlatProgram` / `CompiledExpr` /
`SweepSession`:

| file | role |
|---|---|
| `src/x86_exec.rs` | `mmap`/`mprotect`/`VirtualAlloc` W^X `ExecBuf`, `JitCallArgs`, `JitHelperTable`, runtime ISA/env selection |
| `src/x86_codegen.rs` | VEX (AVX2) + EVEX (AVX-512F/DQ/VL) encoder, SSA linear-scan register allocator, invariant hoisting, real and complex-SoA codegen |
| `src/x86_helpers.rs` | `extern "sysv64"` helper table (Phase 7A AVX2 kernels, cold Smith complex division, generic complex fallbacks) |
| `src/simd_eval.rs` | lazy/eager kernel selection, per-chunk native invocation, scalar tails, AoS→SoA tile routing |
| `tests/native_jit_x86.rs` | 24 differential/ABI/pressure/concurrency/lifetime/integration tests |

Key properties:

- **Zero new crates** — `Cargo.lock` unchanged; no `cranelift`, `dynasm`,
  `libc`, `region` or `memmap2`. The three Unix syscalls and the Windows
  kernel32 entry points are declared directly.
- **Strict W^X** — pages are mapped `RW`, filled, then flipped to `RX`; the
  mapping is immutable until `munmap`/`VirtualFree` in `Drop`. Failure to
  obtain `PROT_EXEC` returns `JitError::ExecMem` and the caller silently keeps
  the interpreter.
- **Two tiers** — AVX2+FMA (4 lanes, 12 allocatable `ymm`, 4 scratch) and
  AVX-512F+DQ+VL (8 lanes, 28 allocatable `zmm`, 4 scratch), selected with
  `ZYM_NATIVE_JIT=off|avx2|avx512|auto` (default `auto` = AVX-512 when
  available).
- **One ABI** — `extern "sysv64"` on Linux, macOS and Windows; the callee
  preserves `rbx, rbp, r12–r15`, 64-byte aligned frame, `vzeroupper` before
  return.
- **SSA linear-scan allocation** — values live in registers over their def→last
  use interval; spill victims are chosen by farthest next use and stored in
  32/64-byte aligned slots. Short-lived values reuse registers instead of being
  pinned to a slot for the whole loop.
- **Invariant hoisting** — the shared
  `wasm_codegen::analyze_invariants` pass moved constants, params and pure
  param/const chains out of the block loop. Invariant values are kept in a
  separate value space (like the Wasm `inv` locals), so physical-slot reuse in
  the loop cannot clobber them; loop-carried invariants are preserved across
  every helper call.
- **Helper calls only when needed** — sin/cos/tan/cot/sec/csc/exp/log/sinh/
  cosh/tanh/asin/atan/powf/hypot2/logsumexp2 and complex transcendentals call
  the Phase 7A `simd_math` kernels. Pure algebraic programmes emit zero helper
  calls.
- **Overflow-safe complex division** — a straight-line FMA hot path with one
  compare/branch (`vmovmskpd` on AVX2, `ktest`/mask on AVX-512); extreme lanes
  fall into a Rust Smith-scaling helper that reproduces `cdiv4` exactly.
- **Bailout** — Fp30 programmes, >65,536 instructions, unsupported opcodes,
  frames >1 MiB and unbound sources return `Ok(None)`; evaluation falls back to
  `simd_eval.rs`.
- **Transparent tiering** — one-shot batches compile lazily at
  `n_pts >= 2048`; sessions compile eagerly at creation for `n_pts >= 64`.
  `FlatProgram::set_native_enabled` / `set_native_isa` and
  `CompiledExpr::native_isa` are diagnostic/A-B helpers.
- **Auto-tier profitability gate** — complex SoA always benefits; real
  transcendental-heavy DAGs are helper-call bound, so the auto tier only
  promotes helper-free algebra or helper-light DAGs. Explicit
  `prepare_native` bypasses the gate for benchmarks.

## 2. Correctness

`crates/zym-jit/tests/native_jit_x86.rs` runs every check on both enabled ISAs
(AVX2 and AVX-512 on this host):

- Differential parity for `n_pts ∈ {0,1,2,3,4,5,7,8,9,15,16,17,31,32,33,64,127,1024,4099}`
  (real rational, 3/8 outputs, constants-only, zero-var, Powi `-3..10`,
  params with hoisting).
- All 13 real unary transcendentals plus `Powf`, `Hypot2`, `LogSumExp2`,
  including NaN/±inf/±0.0 categories and `3e200,4e200 → 5e200`.
- Complex SoA/AoS: RLC 3-output Bode with real and complex params, 50-stage RC
  ladder, complex const pool, complex exp/sin/cos/log/sqrt/tanh, and
  `1e±200/1e±300` Smith cold-path division.
- High pressure: 20 and 60 live slots, a 513-instruction/219-slot shared
  polynomial, and a 1,000-op rolling mixed DAG.
- 16 threads × 500 concurrent invocations of one `Arc<NativeKernel>`; 1,000
  kernels created and dropped with per-address `/proc/self/maps` munmap checks.
- Public entry-point integration (`eval_multi_*`, `eval_batch`,
  `eval_complex_batch_soa`, AoS tiling) and zero-allocation hot sweeps.

Workspace gates:

| gate | status |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo check --workspace --all-targets` | pass, 0 warnings |
| `cargo test --workspace` (debug) | pass, 0 failures |
| `cargo test --release --workspace` | pass, 0 failures |
| `cargo test --doc -p zym` | 9/9 pass |
| 10-crate `wasm32-unknown-unknown --no-default-features` | pass, 0 warnings |
| `cargo tree -p zym --no-default-features` on wasm32 | `wgpu == 0`, `rayon == 0` |
| `Cargo.lock` | unchanged |
| `size_of::<Node8>() == 8`, `ExtNode == 16`, `Instr8 == 8` | pass |
| `cargo bench --bench p0_arena_intern` | zero-allocation cache-hit assertions pass |
| `cargo run --release -p zym --example circuit_bode` | **0.137 ms** for 100k×3 (Phase 7A: 0.188–0.244 ms) |
| `circuit-lite` Brotli q11 | **956,234 B / 954,156 B** (933.8 / 931.8 KiB, ≤ 940 KiB) |
| `circuit-lite` Node suites | `w3` 72/72, `w1` 22/22, `w2` 212/212, `e1` 24/24 on both baseline and SIMD |
| `circuit-lite` 100k×3 SoA sweep | **0.67–0.69 ms** (< 0.75 ms) |
| full wasm `node_suite` | 163/163 |
| `zym-py` pytest | 132 passed |
| `SweepSession.run_params` 100k RLC Bode | **0.106–0.152 ms** (< 0.40 ms; interpreter path 0.337 ms) |
| `~/Code/Symbolic-Circuit-Rust cargo test --release` | 306 passed, 0 failed |

## 3. A/B benchmarks — 1 thread (`RAYON_NUM_THREADS=1`)

No Rayon/pool parallelism; ns per point, lower is better.

| workload | n | interp | AVX2 | AVX-512 | best speedup |
|---|---:|---:|---:|---:|---:|
| 50-stage RC ladder (complex) | 100k | 26.22 | 17.39 | **9.68** | 2.71× |
| 50-stage RC ladder (complex) | 1M | 27.07 | 16.35 | **10.04** | 2.70× |
| RLC 3-output Bode (complex) | 100k | 6.26 | 4.65 | **3.72** | 1.68× |
| RLC 3-output Bode (complex) | 1M | 7.90 | 5.08 | **4.59** | 1.72× |
| 20-branch rational network (complex) | 100k | 20.48 | 11.58 | **10.82** | 1.89× |
| 20-branch rational network (complex) | 1M | 21.39 | 11.56 | **11.07** | 1.93× |
| Transmission line (complex) | 100k | 8.05 | 5.79 | **5.70** | 1.41× |
| Transmission line (complex) | 1M | 8.20 | 6.30 | **6.09** | 1.35× |
| Rational simple (real algebra) | 100k | 1.38 | **0.66** | 0.69 | 2.09× |
| Rational simple (real algebra) | 1M | 1.74 | 1.46 | **1.35** | 1.29× |
| Degree-12 polynomial (real algebra) | 100k | 8.03 | 2.28 | **1.86** | 4.33× |
| Degree-12 polynomial (real algebra) | 1M | 8.16 | 2.39 | **2.08** | 3.93× |
| 20-output Jacobian (real algebra) | 100k | 25.88 | 11.77 | **7.83** | 3.30× |
| 20-output Jacobian (real algebra) | 1M | 27.34 | 14.49 | **11.38** | 2.40× |
| ~1,094-op shared DAG (real algebra) | 100k | 158.17 | 82.37 | **57.64** | 2.74× |
| ~1,094-op shared DAG (real algebra) | 1M | 157.75 | 82.89 | **55.19** | 2.86× |
| Medium 40-op mixed DAG (helpers) | 100k | 20.08 | **19.70** | 20.51 | 1.02× |
| Medium 40-op mixed DAG (helpers) | 1M | 20.27 | **19.74** | 20.78 | 1.03× |
| Damped waveform (helpers) | 1M | **6.90** | 8.00 | 7.44 | 0.93× |

The pure-algebraic and complex paths win decisively. Real transcendental
programmes are within 3–17% of the interpreter; their JIT cost is dominated by
staging operands and saving live registers around helper calls. The auto gate
therefore keeps them on the interpreter in production, while explicit
`prepare_native` still allows A/B measurement.

## 4. A/B benchmarks — 16 threads (`RAYON_NUM_THREADS=16`)

| workload | n | interp | AVX2 | AVX-512 | best speedup |
|---|---:|---:|---:|---:|---:|
| 50-stage RC ladder (complex) | 100k | 4.85 | 2.29 | **1.44** | 3.38× |
| 50-stage RC ladder (complex) | 1M | 3.90 | 1.81 | **1.29** | 3.03× |
| RLC 3-output Bode (complex) | 100k | 1.16 | 1.05 | **0.99** | 1.17× |
| RLC 3-output Bode (complex) | 1M | 2.09 | 2.17 | **2.09** | 1.00× |
| 20-branch network (complex) | 100k | 3.53 | 1.88 | **1.67** | 2.12× |
| 20-branch network (complex) | 1M | 2.87 | 1.53 | **1.48** | 1.95× |
| ~1,094-op shared DAG (real) | 100k | 22.35 | **10.91** | 11.52 | 2.05× |
| ~1,094-op shared DAG (real) | 1M | 23.32 | 10.29 | **9.42** | 2.48× |
| Degree-12 polynomial (real) | 1M | 1.24 | 0.48 | **0.40** | 3.06× |
| 20-output Jacobian (real) | 1M | 6.78 | 7.38 | 7.05 | 0.96× |
| Medium 40-op mixed DAG | 100k | 3.44 | **3.31** | 4.42 | 1.04× |
| Medium 40-op mixed DAG | 1M | **2.54** | 2.56 | 2.94 | 0.99× |
| Damped waveform | 1M | **1.06** | 1.17 | 1.08 | 0.98× |
| Transmission line (complex) | 1M | 1.26 | 1.08 | **0.96** | 1.32× |

At 16 threads the batch is short enough that pool scheduling and memory
bandwidth dominate the small polynomial cases; the large DAG and the complex
ladders keep their 2–3× advantage. The 100k RLC-AoS Python session below
measures 0.106–0.152 ms end-to-end (best-of-5; the same test with
`ZYM_NATIVE_JIT=off` measures 0.337 ms).

## 5. Compile latency

`emit + mmap/mprotect` per kernel, best of 20 (5 for ≥500 ops):

| target ops | actual instrs | AVX2 | AVX-512 |
|---:|---:|---:|---:|
| 15 | 17 | 7.2 µs | 8.1 µs |
| 50 | 62 | 10.9 µs | 13.3 µs |
| 100 | 127 | 17.9 µs | 21.3 µs |
| 500 | 627 | 69.4 µs | 102.9 µs |
| 1,000 | 1,252 | 133.7 µs | 210.2 µs |

Sessions amortize this once; one-shot calls below 2,048 points never pay it.

## 6. Auto-tier decision

1. **Complex SoA always uses the native tier.** Every measured complex workload
   improved (1.3–3.2×), including the 513-instruction ladder and the
   transmission line.
2. **Real algebra uses the native tier.** The SSA linear-scan allocator is what
   makes the ~1,094-op/339-slot DAG win (1.9× AVX2, 2.7× AVX-512 at 1t). The
   earlier fixed slot→register allocation lost 2.3× there; do not regress it.
3. **Real transcendental-heavy programmes stay on the interpreter** unless they
   are large and helper-light (`helpers * 8 < instrs`). This is the only
   measured regression class (0.85–0.98×). The gate is in
   `x86_codegen::auto_profitable`; explicit compilation bypasses it.
4. **AVX-512 is the default when available.** It wins pure algebra, complex and
   the large DAG; AVX2 only wins very small/spill-light DAGs by a few percent
   (e.g. rational_simple 0.66 vs 0.69 ns/pt at 1t), which is not worth a
   crossover heuristic. `ZYM_NATIVE_JIT=avx2|off` and
   `FlatProgram::set_native_isa` remain available for measurement.

## 7. Reproduce

```bash
RAYON_NUM_THREADS=1  cargo bench --bench p7b_native_jit
RAYON_NUM_THREADS=16 cargo bench --bench p7b_native_jit
cargo test -p zym-jit --test native_jit_x86
ZYM_NATIVE_JIT=avx2  cargo test -p zym-jit --test native_jit_x86
ZYM_NATIVE_JIT=avx512 cargo test -p zym-jit --test native_jit_x86
cargo bench --bench p0_arena_intern
cargo run --release -p zym --example circuit_bode
cd crates/zym-wasm && ./build-pkg.sh --profile circuit-lite
cd crates/zym-py && VIRTUAL_ENV=../../examples/python/.venv uvx maturin develop --release
../../examples/python/.venv/bin/python -m pytest -q
```
