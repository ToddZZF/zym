# Wasm optimization batch W2 — zero-dependency micro-JIT results (2026-12)

Implementation report for the W2 batch: a pure-Rust Wasm bytecode emitter that
turns a hot `FlatProgram` into a real `.wasm` module at runtime, plus the
transparent `ZymSweepSession` integration. Artifacts and scripts live in
`$HOME/.cache/zym_wasm_prof/` (`out/` = pre-W1, `out-w1-final/` = W1,
`out-w2/` = W2).

## 0. Result summary

| metric | target | W2 |
|---|---:|---:|
| complex SoA 100k×3, `simd128-O3` | < 1.0 ms | **0.702 ms** |
| complex AoS 100k×3, `simd128-O3` | < 1.1 ms | **0.808 ms** |
| real rational 100k, `simd128-O3` | < 0.55 ms | **0.052 ms** |
| real transcendental 100k JIT / interpreter | faster | **4.515 / 6.517 ms** (1.44×) |
| pure-JS 6-plane reference | — | 0.989 ms (JIT is **1.41× faster**) |
| emitter overhead, shipped raw artifact | < 30 KB | **+28.9 KB** (+0.63%) |
| emitter overhead, `wasm-opt -O3` artifact | — | +23.1 KB (+0.63%) |
| compile latency, 500-op DAG | — | 0.17 ms emit + 0.012 ms `WebAssembly.Module` |
| emitted kernel, RLC 3-output SoA SIMD | — | 3,258 B |
| JS surface | unchanged + additive | 163/163, 22/22, 212/212 checks |

The JIT is transparent: algebraic real complex programmes with `n_pts >= 64`
evaluate through the emitted kernel by default, and every unsupported shape
(complex transcendentals, tiny sweeps, strict CSP, missing SIMD) falls back to
the existing interpreter without an API error.

## 1. Guardrails

- **No new dependency.** `Cargo.lock` is unchanged; the emitter writes the
  Wasm binary format by hand (LEB128, section layout, opcodes).
- `size_of::<Node8>() == 8`, `size_of::<ExtNode>() == 16` and
  `size_of::<Instr8>() == 8` are untouched; the const asserts still compile.
- The native AVX2/FMA kernels, the arena intern path, `SweepSession.run_params`
  and the one-shot `evalReal`/`evalComplex` paths are untouched.
- `crates/zym-py/Cargo.toml` still has `[features] default = []`.
- Existing JS/TS API is byte-for-byte compatible; all additions (`emitWasm`,
  `jitActive`, `setJitEnabled`) are additive.
- The wasm dependency graph still has **0 `rayon` / 0 `crossbeam` / 0 `wgpu`**.

## 2. Emitter design

### 2.1 Public API

```rust
pub enum WasmKernelMode { Real, ComplexSoa, ComplexAos }

pub struct WasmEmitConfig { pub mode: WasmKernelMode, pub simd128: bool }

pub struct EmittedWasm {
    pub bytes: Vec<u8>,
    pub math_imports: Vec<&'static str>,
}

pub fn emit_wasm_module(
    prog: &FlatProgram,
    cfg: WasmEmitConfig,
) -> Result<Option<EmittedWasm>, JitError>;
```

`Ok(None)` means “this mode/opcode is not emitted; keep the interpreter”.
`bytes` always starts with `\0asm\x01\0\0\0`; `math_imports` lists exactly the
`Math.*` helpers the module imports.

### 2.2 ABI

The module imports the host linear memory as `("e","m")`, imports only the
needed `Math.*` helpers as `("m", name)`, and exports one function:

```
run(n_pts        : i32,
    vars_ptr     : i32,
    vars_im_ptr  : i32,
    params_ptr   : i32,
    outs_ptr     : i32,
    outs_im_ptr  : i32,
    plane_bytes  : i32,
    params_complex: i32)
```

All pointers are fresh byte addresses read from the session's `Vec`s on every
run, so a `memory.grow()` between sweeps cannot leave a stale address behind.
`params_ptr` points at an interleaved `[re, im, ...]` buffer when
`params_complex != 0` (`runComplexParams`/`runComplex`); otherwise it points at
a real `f64` array.

### 2.3 Code shape

- **Loop-invariant hoisting.** Constants, parameters and pure chains of them
  are emitted once before the loop into immutable locals. A forward analysis
  tracks slot invariance with slot reuse; `LoadInput` breaks invariance.
- **Flat register mapping.** Every `FlatProgram` slot/component maps to a Wasm
  local: `f64` in scalar mode, `v128` in SIMD mode. Five scratch locals cover
  temporary arithmetic.
- **SIMD main loop + scalar tail.** `f64x2` processes two points per iteration;
  the odd point (if any) runs through the scalar tail. AoS input/output uses
  `i8x16.shuffle` masks to de-interleave/interleave `[re, im]` lanes.
- **Complex division.** Hot path is the direct formula. A guard on
  `m = max(|br|, |bi|)` (`m > 1e150 || m < 1e-150`) takes a cold path that
  scales numerator and denominator by `1/m`, so huge and tiny denominators do
  not overflow/underflow. Complex reciprocal uses the same scaled form.
- **Complex multiplication/FMA** use separate real/imaginary products (no
  software `fma`; Wasm has no FMA instruction).
- **Transcendentals (real only)** call the imported `Math.*` helpers; `cot`,
  `sec`, `csc` are emitted as `1/tan`, `1/cos`, `1/sin`.
- **Scalar fallback.** `simd128=false` emits the same program with `f64` locals
  and a one-point loop.
- **Complex gate.** Algebraic complex ops only (`LoadInput`, `LoadConst`,
  `LoadComplexConst`, `LoadParam`, `Add`, `Sub`, `Mul`, `Div`, `FmaAcc`,
  `Neg`, `Recip`, `Square`, `Powi`). Complex `sin`/`cos`/… and complex
  `Hypot2`/`LogSumExp2` return `Ok(None)`; the session keeps the interpreter.
- **Real gate.** All opcodes except `LoadComplexConst`, including
  `Hypot2`/`LogSumExp2` (emitted as scalar kernels even when SIMD is requested,
  because the imported call dominates).

### 2.4 Session integration

- `ZymProgram.emitWasm(mode, simd?)` accepts `"real"`, `"complex_soa"`,
  `"complex_aos"` and returns the module bytes; unsupported programmes throw a
  JS error.
- `ZymSweepSession` builds the kernel at creation when `n_pts >= 64`. The
  helper `zymCompileKernel` compiles and instantiates the module in JS with
  `wasm_bindgen::memory()` and the requested `Math` imports inside `try/catch`.
  A SIMD module that the host rejects is retried as scalar.
- `run_real_params` / `run_complex_params_inner` call the kernel directly with
  freshly-read pointers. `jitActive` reports whether the kernel is live;
  `setJitEnabled(bool)` toggles it without recreating the session.
- `close()` drops the kernel and every buffer; subsequent runs still return the
  existing “session is closed” error.
- The interleaved parameter buffer is preallocated at session creation, so the
  complex-parameter hot loop does not allocate.

## 3. Size delta

W1 → W2 artifact sizes (`sizes.mjs`, same wasm-bindgen/toolchain):

| variant | W1 | W2 | delta |
|---|---:|---:|---:|
| `baseline-raw` wasm | 4,594,818 | 4,623,735 | **+28,917 (+0.63%)** |
| `baseline-O3` wasm | 3,689,594 | 3,712,729 | **+23,135 (+0.63%)** |
| `simd128-raw` wasm | 4,669,154 | 4,698,063 | **+28,909 (+0.62%)** |
| `simd128-O3` wasm | 3,778,871 | 3,801,986 | **+23,115 (+0.61%)** |
| `symbols` wasm | 4,669,099 | 4,698,036 | +28,937 |
| `baseline-O3` gzip -9 | 1,602,705 | 1,612,289 | +9,584 |
| `baseline-O3` brotli q11 | 1,104,905 | 1,111,733 | +6,828 |
| `simd128-O3` gzip -9 | 1,605,572 | 1,614,779 | +9,207 |
| `simd128-O3` brotli q11 | 1,107,223 | 1,113,580 | +6,357 |
| JS glue | 73,321 | 75,479 | +2,158 |
| `.d.ts` | 19,049 | 19,708 | +659 |

The shipped raw artifact delta is **28.9 KB**, inside the 30 KB budget;
`wasm-opt -O3` removes 5.8 KB of it, and brotli pays only ~6.8 KB.

Exact code attribution (`symbols` build, 3,512,262 B code):

| component | bytes |
|---|---:|
| `wasm_codegen` (53 functions) | **20,360** |
| — `emit_wasm_module` (incl. analysis) | 5,751 |
| — `build_module` | 3,455 |
| — all opcode emitters | 11,154 |
| new `zym_wasm` JIT functions | 1,522 |
| remaining delta | ~7 KB of wasm-bindgen export/import glue |

The byte-builder methods (`uleb`, `local_get`, …) are `#[inline(never)]`: at
`opt-level=3` their inlined LEB128 loops were duplicated across ~300 call
sites and cost **+52 KB**. Outlining them brought the emitter body to 20.4 KB
without changing the emitted module or compile latency (the builder runs once
per session).

## 4. Runtime

Standalone medians (`bench_wasm.mjs`, 100k points, idle machine). W2 numbers
include the micro-JIT; `runParams` uses real parameters.

| kernel | pre-W1 scalar | W1 scalar | W2 scalar | pre-W1 simd | W1 simd | W2 simd |
|---|---:|---:|---:|---:|---:|---:|
| complex AoS 100k×3 | 7.6249 | 5.9758 | **1.3800** | 5.7448 | 2.9410 | **0.8083** |
| complex SoA 100k×3 | 7.2806 | 5.4077 | **1.3736** | 5.4885 | 2.7617 | **0.7022** |
| real rational 100k | 0.9676 | 0.9791 | **0.1038** | 0.9743 | 0.9696 | **0.0521** |
| real transcendental 100k | 5.9929 | 6.1383 | **4.4643** | 6.5702 | 6.5166 | **4.5147** |
| pure-JS 6-plane reference | 1.0871 | 1.0577 | 0.9441 | 1.0326 | 1.0006 | 0.9886 |

In-process JIT on/off (`bench_w2_jit.mjs`, same session, alternating the
toggle so machine drift cancels):

| kernel | W2 scalar JIT | scalar interp | speedup | W2 SIMD JIT | SIMD interp | speedup |
|---|---:|---:|---:|---:|---:|---:|
| complex SoA 100k×3 | 1.4308 | 5.3322 | 3.73× | **0.7087** | 2.7357 | **3.86×** |
| complex AoS 100k×3 | 1.4095 | 5.8029 | 4.12× | **0.8112** | 3.0683 | **3.78×** |
| complex SoA runComplexParams | 1.4028 | 5.3375 | 3.80× | **0.7191** | 2.7691 | **3.85×** |
| real rational 100k | 0.1050 | 0.9814 | 9.35× | **0.0520** | 0.9720 | **18.68×** |
| real transcendental 100k | 4.5036 | 5.9967 | 1.33× | **4.6749** | 6.4616 | **1.38×** |
| pure-JS reference | 0.9512 | — | — | 0.9421 | — | — |

- The SIMD JIT is **1.41× faster than the hand-written JS reference** on the
  same 6-plane Bode arithmetic (0.702 vs 0.989 ms).
- Scalar JIT already beats the W1 interpreter by 3.7–4.1×; SIMD adds another
  ~1.9× on the complex kernels. The real rational kernel gains most because
  the interpreter’s per-instruction dispatch disappears.
- Transcendentals are dominated by `Math.*` calls; the JIT removes the
  interpreter loop and the W1 lane extract/insert, for 1.33–1.44×.
- Cold start is unchanged within noise (`simd128`: require 11.50 ms, context
  0.68 ms, total 21.05 ms).

## 5. Compile latency

`bench_w2_jit.mjs`, SIMD build, session at 1,000 points:

| DAG | SSA instrs | kernel bytes | `emitWasm` | `WebAssembly.Module` | `createRealSession` |
|---|---:|---:|---:|---:|---:|
| 10 inputs | 15 | 720 | 0.006 ms | 0.002 ms | 0.035 ms |
| 50 inputs | 75 | 3,095 | 0.019 ms | 0.002 ms | 0.048 ms |
| 500 inputs | 750 | 31,921 | 0.168 ms | 0.012 ms | 0.242 ms |

Emission and compilation are linear in the instruction count and remain
sub-millisecond at 500 inputs. The RLC 3-output SoA kernel is 3,258 B.

## 6. Parity and edge cases

`crates/zym-wasm/tests/w2_micro_jit.mjs` passes **212/212** checks on both the
scalar and SIMD packages:

- **Differential parity.** JIT vs interpreter for `Real`, `ComplexSoa`,
  `ComplexAos` at `n_pts ∈ {1, 2, 3, 31, 63, 64, 65, 127, 128, 129, 255, 1000}`.
  On the RLC programme the worst absolute difference is **0** across
  `n ∈ {64, 65, 127, 128, 129, 255, 1000}` in all three modes. The rest of the
  boundary matrix stays below `5e-14` mixed relative/absolute error.
- **Complex parameters.** `runComplexParams`/`runComplex` with nonzero
  imaginary parameters match the interpreter; `runParams` on a complex session
  uses real parameters, not stale imaginary ones.
- **Extreme complex division.** `1/s` at `|z|` spanning `1e-300`…`1e308`,
  including mixed `(1e-200, 1e200)` and zeros. The JIT matches a stable
  reference within `1e-12`, stays finite where finite is expected, and gives
  identical results at the head, an even index and the odd SIMD tail index.
  (The W1 evaluator’s unscaled complex reciprocal overflows on the same
  inputs; normal points still match the JIT to `1e-15`.)
- **Stable primitives.** `Hypot2` (`sqrt(a²+b²)`) at `1e±200`, `1e±308`, zero
  and `LogSumExp2` at `±1000` against `Math.hypot` / the max-shifted form;
  `Powi` for `k = -3, 0, 1, 5, 10` and `Powf` for `x^0.5/1.5/2.5`.
- **Transcendentals.** 15 real built-ins (including `cot`/`sec`/`csc`) match
  the interpreter within `1e-12`; `emitWasm` lists exactly the `Math` imports
  it needs.
- **Fallback.** Complex `sin(z)` returns `Ok(None)`, `emitWasm` throws, and a
  session reports `jitActive === false` while the interpreter still evaluates.
- **Memory growth.** After growing linear memory from 11 MB to 172 MB with
  transient sessions, the original session produces bit-identical outputs.
- **Zero-allocation hot loop.** 5,000 consecutive `runParams` calls leave the
  Wasm `ArrayBuffer` identity and byte length unchanged.
- **Close/toggle.** `close()` is idempotent, makes `jitActive` false, and every
  later `run*` throws; `setJitEnabled` is idempotent and does not rebuild the
  kernel when re-enabled.

Structural validation (`crates/zym-jit/tests/wasm_codegen.rs`, 7 tests) runs
`wasm-tools validate --features all` on every emitted module when the tool is
available: real scalar/SIMD, complex SoA/AoS scalar/SIMD, transcendental
imports, `Powi`, `Hypot2`, `LogSumExp2`, constant-only programmes and the
complex fallback. A misplaced `if` block type (`0x40` instead of `f64`) was
caught here for `Hypot2`/`LogSumExp2` and fixed.

## 7. Gates

| gate | result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo check --workspace --all-targets` | pass, 0 warnings |
| `cargo test --workspace` (debug) | 109 test binaries, 0 failures |
| `cargo test --release --workspace` | 109 test binaries, 0 failures |
| `cargo test --doc -p zym` | 9/9 pass |
| 10-crate wasm `--no-default-features` | pass, 0 warnings |
| `cargo tree … \| grep rayon/crossbeam/wgpu` | 0 |
| `Cargo.lock` | unchanged (no new dependency) |
| `node_suite.mjs` baseline / SIMD | 163/163 both |
| `w1_optimizations.mjs` baseline / SIMD | 22/22 both |
| `w2_micro_jit.mjs` baseline / SIMD | 212/212 both |
| `cargo bench --bench p0_arena_intern` | 0 allocations (assertions pass) |
| `zym-py` pytest | 122 passed |
| `SweepSession.run_params` 100k Bode | 0.342 ms (gate < 0.40) |
| `~/Code/Symbolic-Circuit-Rust` `cargo test --release` | 306/306, 0 failed, 0 ignored |

## 8. Changes by area

- `crates/zym-jit`: new `wasm_codegen.rs` (emitter, analysis, module assembly,
  Math imports) and re-exports in `lib.rs`.
- `crates/zym-jit/tests`: new `wasm_codegen.rs` structural suite.
- `crates/zym-wasm`: `compiled.rs` gains the inline JS compile/run helpers,
  `JsKernel`, `build_js_kernel`/`init_jit`/`run_jit`, the interleaved
  `jit_params` buffer, `emitWasm`, `jitActive`, `setJitEnabled`, and JIT hooks
  in the two parameter kernels; `close()` releases the kernel.
- `crates/zym-wasm/tests`: new `w2_micro_jit.mjs` (212 checks).

## 9. Limitations

- Complex transcendentals and complex `Hypot2`/`LogSumExp2` fall back to the
  interpreter by design; `jitActive` reports this.
- Sessions below 64 points keep the interpreter (module compilation would not
  amortise).
- The SIMD kernel needs a host with Wasm SIMD; `build_js_kernel` retries the
  scalar module automatically, and all failures fall back silently.
- Real transcendental results come from `Math.*` rather than Rust’s libm and
  can differ in the last few ulps (measured ≤ `1e-12` relative).
- The raw shipped artifact grows by 28.9 KB; `wasm-opt -O3` (the packaging
  pipeline in `crates/zym-wasm/build-pkg.sh`) reduces that to 23.1 KB.
