# Phase 6C.1 — Multi-output fusion, scalar `params`, L1-tiled `complex128` and spin-pool dispatch (`crates/zym-jit`)

- **Report date:** 2026-11-26
- **Scope:** `crates/zym-jit/` only (`ir.rs`, `simd_eval.rs`, `interp.rs`, `wgsl_codegen.rs`, `gpu_eval.rs`, `lib.rs`), plus `crates/zym-jit/tests/multi_output_jit.rs` and the new `benches/p6c_multi_eval.rs`. `crates/zym-core`, `crates/zym-rules` and `crates/zym-syntax` are untouched; the only other edit is the `[[bench]]` entry in the root `Cargo.toml`.
- **Host:** AMD Ryzen 7 8845H (8 cores / 16 threads), WSL2 Linux 6.18.58.1. rustc/cargo 1.100.0, release profile `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`.

---

## 1. What was added

### 1.1 `Opcode::LoadParam` (discriminant 30) — 8-byte layout unchanged

Scalar `params` are a new instruction operand domain, not a new instruction
shape:

```text
Instr8 { op: u8, aux: u8, dst: u16, src0: u16, src1: u16 }
size_of::<Instr8>() == 8     // unchanged, compile-time asserted
```

`LoadInput` keeps addressing the per-point vector columns (`0..n_vars`),
`LoadParam` addresses the per-sweep scalars (`0..n_params`). A `LoadParam`
executes once per evaluation tile and splats into a dedicated scratch slot, so
changing a component value never recompiles anything. `FlatProgram` stays fully
immutable (`Send + Sync`, asserted by a test) and gained `n_params`, plus
`n_vars()`, `n_params()`, `n_outputs()` and `has_params()` accessors.

### 1.2 Multi-output compilation with `vars` / `params` separation

```rust
pub fn compile_multi(
    arena: &Arena,
    outputs: &[ExprId],
    vars: &[SymbolId],
    params: &[SymbolId],
) -> Result<FlatProgram, JitError>;

impl Compiler {
    pub fn compile_multi(&self, arena, outputs, vars, params) -> Result<FlatProgram, JitError>;
}
```

All `outputs` are lowered in **one** topological pass over the hash-consed DAG,
so a shared `ExtKind::Parallel` impedance (or any shared subexpression) is
emitted once. `Compiler::compile(arena, inputs, outputs)` is now literally
`Lowering::new(arena, inputs, &[], outputs, opts)` and produces bit-identical
programmes (covered by `legacy_compile_is_unchanged`). `Vars`/`params` are
resolved by `ExprId` with a `SymbolId`-identity fallback, so a DAG interned in
another region still binds; listing a symbol in both lists is
`DuplicateInput`.

### 1.3 Output-slot liveness pin (the correctness invariant)

The linear-scan allocator pins every output slot through the end of the
program (`last_use[output] = instrs.len()`), so the instruction stream
computing output `j` can never overwrite the slot still holding output
`i < j`. Two further invariants are now enforced/documented:

- an `FmaAcc` accumulator can never be an output (the existing
  `"fused accumulator is still live"` guard);
- `finish` has a debug assertion that distinct output SSA values own distinct
  slots (aliased outputs may legitimately share one).

`multi_output_cse_reduces_instructions` checks the pin operationally: for each
output, no instruction *after* its defining instruction writes its slot.

### 1.4 Zero-allocation evaluation kernels

```rust
impl FlatProgram {
    // real, K outputs, scalar params
    pub fn eval_multi_real_into(&self, vars: &[&[f64]], params: &[f64],
                                outs: &mut [&mut [f64]]) -> Result<(), JitError>;
    // complex SoA, complex params
    pub fn eval_multi_complex_soa_into(&self, vars_re: &[&[f64]], vars_im: &[&[f64]],
                                       params_re: &[f64], params_im: &[f64],
                                       outs_re: &mut [&mut [f64]],
                                       outs_im: &mut [&mut [f64]]) -> Result<(), JitError>;
    // complex SoA, real params (imag = 0)
    pub fn eval_multi_complex_soa_real_params_into(&self, vars_re, vars_im, params,
                                                   outs_re, outs_im) -> Result<(), JitError>;
    // AoS complex128, real params
    pub fn eval_multi_complex_aos_into(&self, vars: &[&[[f64; 2]]], params: &[f64],
                                       outs: &mut [&mut [[f64; 2]]]) -> Result<(), JitError>;
}
// plus single-point helpers
pub fn eval_scalar_with_params / eval_complex_with_params  (&self, ..)
```

* **L1 tiles of 64 points** (`L1_TILE_PTS`): two 32-point AVX2 real strides and
  eight 8-lane complex groups, so a full tile never falls into the scalar tail.
  Inputs are read once per tile and every output is stored while the tile is
  still in L1.
* **AoS `complex128`** is deinterleaved into thread-local SoA plane scratch,
  evaluated by the *same* AVX2/`wide` complex kernel and interleaved back — no
  full-array temporary and no heap allocation in steady state (verified by a
  counting global allocator: 0 allocations for all four entry points).
* **Persistent spin pool** (`zym_core::for_each`): batches above
  `MULTI_WORK_THRESHOLD = 1 << 16` (`n_pts * instrs`) are split into
  cache-line-aligned chunks — `MULTI_CHUNK_PTS = 2048` (a multiple of 32 and of
  the 64-point tile), shrunk to one tile-aligned range per worker when that
  leaves a worker idle. Below the threshold the call runs on the calling thread
  with no dispatch at all. `RAYON_NUM_THREADS` is honoured through a cached
  `worker_width()` (one atomic load per call, no `env::var` allocation on the
  hot path). `eval_complex_batch_soa` moved from cold Rayon `par_iter` to the
  same pool.
* **`wasm32` fallback:** `multi_chunk_pts` returns `0` and `dispatch_multi` runs
  a straight sequential loop; `worker_width` is `#[cfg(not(target_arch = "wasm32"))]`.

### 1.5 WGSL

`emit_wgsl` binds `@group(0) @binding(3) var<storage, read> param_vals:
array<T>;` **only** when `n_params > 0` and emits `s{d} = param_vals[{i}u]`,
while the existing K-output store loop already writes `outputs[k * n + p]`.
Programmes without params produce byte-identical shaders (asserted), so the
`gpu_eval` binding layout (0..=2) is untouched; `CompiledGpuEval::new` now
rejects parameterised programmes with `UnsupportedOp` instead of silently
reading an unbound buffer. Multi-output + params shaders are `naga`-validated
in the `F32` and `F64` profiles.

### 1.6 New error surface

`JitError::ParamMismatch { expected, got }` (additive). The existing evaluators
(`eval_batch`, `eval_complex_batch_soa`, `eval_batch_f32_reference`,
`eval_scalar`, `eval_complex`, `eval_fp30`) reject a parameterised programme
with `ParamMismatch` rather than silently evaluating with an empty param slice.
No public signature changed; no new dependency was added (`smallvec` was
already in the manifest).

---

## 2. Multi-output CSE reduction

Parallel RLC tank, `D = 1/R1 + 1/(sL) + sC`, `H = 1/D`, `dH/dR1 = R1^-2 D^-2`,
`dH/dC = -s D^-2`, compiled with `vars = [s]`, `params = [R1, L, C]`:

| programme | `Instr8` count |
|---|---:|
| `H` alone | 11 |
| `dH/dR1` alone | 13 |
| `dH/dC` alone | 14 |
| **sum of the three separate compiles** | **38** |
| **one fused multi-output compile** | **17** |
| saved | 21 (**55 %**) |

The fused programme uses 5 physical slots (`num_slots = 5`) for 17 instructions
and 3 pinned output slots; the three outputs are pairwise distinct slots whose
live ranges all reach the end of the stream.

---

## 3. Benchmark — `cargo bench --bench p6c_multi_eval` (100k-point Bode sweep)

`[H, dH/dR1, dH/dC]`, 100 000 points, `s = jω` on a log grid, kernel
`avx2-fma-8lane`, best of 3×20 iterations.

| leg | 3 separate single-output evals | 1 fused multi-output (SoA) | speedup |
|---|---:|---:|---:|
| `RAYON_NUM_THREADS=1` | 1.487 ms | **0.724 ms** | 2.05× |
| `RAYON_NUM_THREADS=16` | 0.276 ms | **0.120 ms** | 2.31× |
| auto (16 workers) | 0.243 ms | **0.128 ms** | 1.89× |

**AoS `complex128` tiled adapter vs SoA direct** (same fused programme):

| leg | SoA | AoS adapter | overhead | parity |
|---|---:|---:|---:|---|
| 1t | 0.724 ms | 0.881 ms | 1.22× | bit-identical |
| 16t | 0.120 ms | 0.130 ms | 1.09× | bit-identical |
| auto | 0.128 ms | 0.136 ms | 1.06× | bit-identical |

**1t vs 16t / serial vs persistent spin pool** (AoS adapter, full batch):

| leg | serial chunks (no dispatch) | full batch | scaling |
|---|---:|---:|---:|
| 1t | 0.900 ms | 0.881 ms | 1.02× (pool inactive, as designed) |
| 16t | 0.843 ms | **0.130 ms** | 6.48× |
| auto | 0.841 ms | **0.136 ms** | 6.18× |

Fused SoA scaling 1t → 16t: 0.724 → 0.120 ms = **6.03×**; the AoS adapter
0.881 → 0.130 ms = 6.78×. At 100k×17 instructions the batch is well above
`MULTI_WORK_THRESHOLD`, so the pool is used; forcing 640-point sub-calls
(below the threshold) reproduces the serial column exactly.

Correctness: fused vs separate max relative error `0.00e0`, AoS vs SoA max
absolute difference `0.0` (the bench asserts both).

---

## 4. Tests (`crates/zym-jit/tests/multi_output_jit.rs`, 10 tests)

| test | what it proves |
|---|---|
| `multi_output_cse_reduces_instructions` | 17 < 38 instructions; per-output slot pin checked instruction by instruction; pairwise distinct output slots |
| `multi_output_matches_independent_single_output_evals` | fused vs three single-output programmes at `n = 0, 1, 7, 31, 32, 33, 64, 65, 1000, 10000`, rel err < 1e-13 |
| `params_sweep_reuses_one_program` | one immutable programme, 10 parameter vectors, real + complex SoA + AoS, cross-checked against independent reference programmes; instruction count unchanged afterwards |
| `params_are_lock_free_across_threads` | 4 threads × different params on the same `&FlatProgram`, bit-identical to the serial sweep |
| `aos_complex_matches_soa_bit_for_bit` | 20 001 points: AoS ≡ SoA ≡ untiled `eval_complex_batch_soa` bit for bit; 640-point serial sub-calls ≡ full parallel batch (`1t == 16t`) |
| `wgsl_multi_output_with_params_validates` | `naga` validates F32/F64 multi-output + params shaders, 3 output stores, `binding(3)` only when params exist; Fp30 rejects |
| `multi_output_evaluation_is_allocation_free` | counting `#[global_allocator]`: 0 allocations for all four `_into` entry points |
| `multi_output_argument_validation` | `InputMismatch` / `ParamMismatch` / `OutputMismatch` / `ColumnLength`, `n == 0` no-op, param-less evaluators reject param programmes |
| `flat_program_is_send_and_sync` | `FlatProgram`/`Instr8` are `Send + Sync` |
| `legacy_compile_is_unchanged` | `compile(..)` ≡ `compile_multi(.., params = &[])` instruction for instruction |

---

## 5. Gates

| gate | command | status |
|---|---|---|
| format | `cargo fmt --all --check` | **PASS** |
| workspace check | `cargo check --workspace --all-targets` | **PASS, 0 warnings** |
| debug tests | `cargo test --workspace` | **PASS — 670 passed, 0 failed, 8 ignored** |
| release tests | `cargo test --workspace --release` | **PASS — 670 passed, 0 failed, 8 ignored** |
| wasm32 (9 crates) | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus -p zym-groebner -p zym-syntax --no-default-features` | **PASS, 0 warnings** |
| zero-allocation bench | `cargo bench --bench p0_arena_intern` | **PASS (exit 0, no allocation assertion fired)** |
| layout | `size_of::<Instr8>() == 8` | **compile-time asserted** |

Baseline was 660 tests; the 10 new tests bring the workspace to 670.
