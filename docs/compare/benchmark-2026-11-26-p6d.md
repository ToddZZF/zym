# Phase 6D — Zero-Copy WebAssembly + WebGPU bindings (`crates/zym-wasm`)

Date: 2026-11-26 · Host: WSL2 x86_64 (linux 6.18.58.1) · Branch: `p5d1-p5d2`

## 1. Headline

* **`crates/zym-wasm`** ships the full symbolic/circuit/calculus/Gröbner/matrix
  API as `wasm-bindgen` classes plus **zero-copy `Float64Array` sweeps** over
  Wasm linear memory and a **`emitWgsl()` / `wgslDescriptor()`** export for
  direct WebGPU use — with **no `wgpu` in the Wasm dependency graph**.
* **150/150** end-to-end Node.js checks (148 functional + 2 benchmark
  guards) pass on both the baseline and the `+simd128` package (plus 8 native `native_core` tests in `cargo test`).
* **Zero-copy proof:** 1,000 parameter updates on a pinned 10,000-point session
  produce **0 `memory.grow()` events** (`memory.buffer.byteLength` unchanged,
  no cached view detached) and `outView()` matches the JS closed form to
  **< 1e-13 relative** (worst observed 1.2e-15; worst absolute 4.8e-7 on a
  `dH/dC` value of ≈ 5e8).
* **`simd128`:** `wide::f64x4` has no `simd128` backend, so `+simd128` alone
  gave only ~7–8%. A new **`wasm_simd2` two-lane `f64x2` complex kernel** in
  `zym-jit` lifts the 100k fused 3-output Bode sweep to **1.36× (AoS)** and
  **1.37× (SoA)** over baseline. A 2-lane *real* kernel measured slower and was
  **not** wired in (see §6).
* **Bundle:** 4.07 MB `.wasm` before / **3.24 MB after `wasm-opt -Oz`**
  (−20.4%); the optimized binaries were re-run through the whole Node suite
  (148/148 checks without benchmarks) and still pass.
* All workspace gates are green with **0 warnings**, and `crates/zym-core/` is
  untouched (`git status` empty for that directory).

## 2. Toolchain audit

| tool | version | note |
|------|---------|------|
| rustc / cargo | 1.100.0 (0ef1bc386, 2026-11-09) | `wasm32-unknown-unknown` target installed |
| `wasm-bindgen` CLI | **0.2.130** | not installed initially; prebuilt `x86_64-unknown-linux-musl` release (matches the cached `wasm-bindgen 0.2.130` / `js-sys 0.3.107` crates) |
| `wasm-pack` | absent | used the allowed alternative: `cargo build --target wasm32-unknown-unknown --release` + `wasm-bindgen --target nodejs` |
| `wasm-opt` | absent → **binaryen 132** | GitHub release asset download stalled; installed from the `binaryen` npm tarball (`registry.npmjs.org`), runs under the Linux Node below |
| Node.js | **v22.20.0** (linux-x64) | no `node` in the WSL image; installed to `~/.local/node` (Windows `node.exe` is only reachable via interop) |
| cached crates used | `wasm-bindgen 0.2.130`, `js-sys 0.3.107` | exact `=` pins: the CLI and crate ABI releases must match; no `serde` / `serde-wasm-bindgen` needed (descriptors are built with `js_sys::Object` + `Reflect`) |

## 3. Crate & JS package layout

```text
crates/zym-wasm/
├── Cargo.toml            # cdylib + rlib; no zym-gpu / wgpu dependency
├── src/
│   ├── lib.rs        (395)  # exports + default-context helpers + native compile core
│   ├── context.rs    (386)  # ZymContext, assumptions, process-wide context
│   ├── expr.rs       (803)  # ZymExpr: operators/simplifiers/circuit/calculus
│   ├── matrix.rs     (553)  # ZymMatrix, ZymIntMatrix
│   ├── compiled.rs   (898)  # ZymProgram, ZymSweepSession, WGSL descriptor
│   └── error.rs      (71)   # categorised JsError mapping
├── js/webgpu_bode.mjs (333) # zero-dependency browser WebGPU sweep/render helper
└── tests/
    ├── native_core.rs (490) # 8 native tests (symbolic, layouts, WGSL, zero-leak)
    └── node_suite.mjs (719) # 148 functional E2E checks (+2 in the bench section)
```

Dependencies are exactly the nine engine crates (`zym-core`, `zym-poly`,
`zym-factor`, `zym-linalg`, `zym-jit`, `zym-rules`, `zym-calculus`,
`zym-groebner`, `zym-syntax`) plus `wasm-bindgen`, `js-sys`, `smallvec` and
`malachite-nz`. The latter two are already transitive dependencies of the
engine crates and are needed for stack-allocated plane tables (zero-allocation
sweeps) and exact integer/rational interning (the same approach as `zym-py`);
they add no new build cost. `zym-jit` is taken with `default-features = false`
(no `gpu` feature, no wgpu); `zym-linalg` transitively carries `zym-gpu`, which
`cfg`-compiles out `wgpu` on `wasm32`. `cargo tree --target
wasm32-unknown-unknown -p zym-wasm` contains **0** `wgpu` entries.

## 4. JavaScript API (parity with `zym-py`, camelCase)

| class | surface |
|-------|---------|
| `ZymContext` | `symbol`, `symbols`, `parse`, `parseLatex`, `importExpr`, `integer` (number/BigInt/string), `rational`, `floatVal`, `parallel`, `stats`, `assumePositive`, `assumeReal`, `clearAssumptions`, `toString` |
| `ZymExpr` | `add/sub/mul/div/pow/neg/parallelWith/equals/hash64(BigInt)/toInfix/toLatex/toString`, `context`, `freeSymbols`, `simplify/simplifyFast/expand/cancel/factor/together/trigsimp/fu/radsimp/sqrtdenest/refine/apart/collect/powsimp/powdenest/logcombine/expandLog/nsimplify/subs`, `foldParallel/expandParallel`, `diff/series/limit/integrate/summation/solve` |
| `ZymMatrix` | `get`, `rows/cols/shape`, `tolist`, `det`, `rref` → `[matrix, pivots]`, `solve`, `inv`, `charpoly`, `toLatex` |
| `ZymIntMatrix` | `get` (BigInt), `rows/cols/shape`, `tolist`, `det` (BigInt/null), `hnf` → `[h,u]`, `snf` → `[s,u,v]`, `lll` → `[basis, transform]` |
| `ZymProgram` | getters `numOutputs/numVars/numParams/hasParams/numInstructions`, `evalReal`, `evalComplex`, `createRealSession`, `createComplexSession`, `createComplexSoaSession`, `emitWgsl`, `wgslDescriptor` |
| `ZymSweepSession` | getters `numPoints/numOutputs/numVars/numParams/closed`; `varPtr/varLen/outPtr/outLen`, SoA `varRePtr/varImPtr/outRePtr/outImPtr`, fresh `varView/outView/varReView/varImView/outReView/outImView`, pinned `paramsView/paramsImView`, `runParams/runComplexParams/run/runComplex`, `close` |
| free functions | `defaultContext`, `parse`, `parseLatex`, `symbols`, `parallel`, `simplifyBatch`, `compile`, `groebner`, `solveSystem`, `pi`, `e`, `i`, `oo` |

### Ownership redlines

* Every binary operation is `fn op(&self, other: &ZymExpr)`: a JS operand is
  **borrowed**, never moved out of and freed.
* Array-taking helpers (`subs`, `parallel`, `compile`, `groebner`,
  `solveSystem`, `simplifyBatch`, matrix constructors) read elements through
  their live wrapper. **Finding:** `wasm-bindgen 0.2.130` exports a class
  instance as `Rc<WasmRefCell<T>>`, so `__wbg_ptr` is an `Rc` pointer, *not*
  the address of the Rust value (a naive `*(ptr as *const T)` read the `Rc`
  strong count and produced a false "different ZymContext" error). The helper
  therefore rebuilds the official
  `RefFromWasmAbi` ABI (`WasmPtr<WasmRefCell<ZymExpr>>`), bumps/drops the `Rc`
  guard around the call, and additionally checks the object's generated class
  name so passing a `ZymMatrix`/`ZymContext` is a clean `JsError`.
* A `JsError` can only be constructed on a Wasm target (on native it calls an
  imported JS function and panics), so every code path that must be
  native-testable has a `#[doc(hidden)]` pure-Rust core (`compile_exprs`,
  `diff_native`, `series_native`, `subs_native`, `rref_parts`, …). Error paths
  (foreign context, closed session) are asserted in the Node suite instead.
* Bug found and fixed during E2E: `runParams` on a `close()`d session copied
  into the already-dropped parameter plane and aborted the Wasm instance with
  an unrecoverable panic; it now rejects the closed session *before* the copy
  and returns a `JsError` (verified by the suite).

## 5. Zero-copy sweeps & view detachment

`ZymSweepSession` allocates every plane once (`Vec<f64>`): inputs
`numVars × plane`, outputs `numOutputs × plane`, plus a small pinned parameter
plane. `plane` is `nPts` for real/SoA and `2·nPts` for interleaved AoS.

* Raw `*Ptr()` getters return **byte offsets** into Wasm linear memory;
  `varLen()`/`outLen()` return f64 element counts, so
  `new Float64Array(wasm.memory.buffer, ptr, len)` is the contract.
* `*View()` getters always build a **fresh** `Float64Array` over the *current*
  `memory.buffer`; nothing is cached, so a `memory.grow()` can never leave a
  caller with a detached view.
* `runParams` / `runComplexParams` / `run` / `runComplex` dispatch straight into
  Phase 6C.1's `eval_multi_*_into` kernels with pre-built inline plane tables
  and the thread-local scratch resized at session creation; `paramsView()` +
  `run()` avoids even the tiny argument-marshalling copy.
* `close()` drops all pinned planes deterministically; every later `run*` call
  throws `invalid argument: ZymSweepSession is closed`.

Verification (Node, both builds): a 10,000-point AoS session is warmed up, the
current `memory.buffer.byteLength` is recorded, a view is retained, then 1,000
sweeps with varying `R1` run: the retained view is still live and the byte
length is identical. A fresh `outView()` afterwards still spans `6·N` values.

## 6. `wasm32` `simd128` audit & kernel boost

Audit of `crates/zym-jit/src/simd_eval.rs`:

* The real and complex SoA kernels use `wide::f64x4` plus an AVX2+FMA kernel
  that is `#[cfg(target_arch = "x86_64")]`.
* `wide 0.7.33`'s `f64x4` has **no `simd128` implementation** (only `f32x4` and
  `f64x2` do), so on `wasm32` the 4-lane kernel is a scalar four-lane loop and
  `+simd128` alone changed little (AoS 7.23 → 6.68 ms, SoA 6.92 → 6.39 ms).
* Added `mod wasm_simd2` — `#[cfg(all(target_arch = "wasm32", target_feature =
  "simd128"))]` — a **two-lane `f64x2` complex kernel** using
  `core::arch::wasm32::{f64x2_add, f64x2_sub, f64x2_mul, f64x2_div,
  f64x2_splat, f64x2_extract_lane, f64x2_replace_lane, v128_load, v128_store}`.
  It is dispatched from `run_complex_range`; the scratch stride stays
  `CSTRIDE = 8`, the scalar tail is the existing `eval_point_complex_soa`, and
  transcendental opcodes route through the same per-lane helpers (bit-identical
  results, except `Mul`/`FmaAcc` which use two roundings because Wasm SIMD has
  no FMA). `Mul`, `Div` (with Smith fallback), `Recip`, `Powi` are vectorized.
* A real-valued 2-lane variant was implemented and **rejected**: 1.65 → 2.13 ms
  (2 points/visit) and 5.11 ms (two groups per visit), because the real
  programme is only 22 instructions and four-point scalar dispatch wins. The
  real path therefore remains `eval_range_wide4` on every target; the portable
  complex 4-lane functions are `cfg`-gated out only when the new kernel
  replaces them, so native and non-`simd128` builds are byte-for-byte
  unchanged (all native tests pass untouched).

Complex Bode sweep, 100k points, 3 outputs (`[H, dH/dR1, dH/dC]`), median of 40
iterations (one-shot/JS: 20):

| benchmark | baseline wasm32 | wasm32 + `simd128` | speedup |
|-----------|-----------------|--------------------|---------|
| complex AoS `session.runParams` | 7.242 ms | **5.321 ms** | **1.36×** |
| complex AoS one-shot `evalComplex` | 9.055 ms | **6.953 ms** | **1.30×** |
| complex SoA `session.runParams` | 6.970 ms | **5.098 ms** | **1.37×** |
| real `session.runParams` (unchanged kernel) | 1.632 ms | 1.755 ms | 0.93× (noise) |
| `simplifyBatch` 10k expressions | 20.20 ms | 19.00 ms | 1.06× (noise) |

Run-to-run variance across full repetitions is ~2–7% (three complete pairs
measured AoS 1.31×/1.33×/1.36× and SoA 1.34×/1.34×/1.37×). The complex kernel is
the only place the A/B proved a measurable win, so it is the only
`wasm_simd2` path kept; the real kernel still reads 1.63 ms / 1.75 ms within
noise because it is byte-for-byte unchanged.

Reference notes on the JS column: a hand-written closed-form
`Float64Array` loop is 0.68 ms (complex) / 0.095 ms (real) because V8 compiles a
fixed ~20-flop expression, whereas the Wasm engine walks a 22-instruction SSA
program (with per-opcode dispatch, bounds-checked loads and tile bookkeeping)
for a *compiled arbitrary DAG*. The meaningful Wasm comparisons are session vs
one-shot (the session avoids all allocation and copies: 1.25× faster at
baseline, 1.31× with SIMD) and baseline vs `simd128`.

## 7. Gate status

| gate | command | result |
|------|---------|--------|
| format | `cargo fmt --all --check` | **PASS** |
| workspace check | `cargo check --workspace --all-targets` | **PASS, 0 warnings** |
| tests (debug) | `cargo test --workspace` | **PASS** (exit 0; incl. 8 `native_core` tests) |
| tests (release) | `cargo test --workspace --release` | **PASS** (exit 0) |
| 9-crate wasm gate | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus -p zym-groebner -p zym-syntax --no-default-features` | **PASS, 0 warnings** |
| zym-wasm wasm32 | `cargo check --target wasm32-unknown-unknown -p zym-wasm` | **PASS, 0 warnings** |
| zym-wasm wasm32 + simd | `RUSTFLAGS="-C target-feature=+simd128" cargo check --target wasm32-unknown-unknown -p zym-wasm` | **PASS, 0 warnings** |
| zero-allocation bench | `cargo bench --bench p0_arena_intern` | **PASS** (exit 0 with the counting allocator armed; 549 ms / 1M cache hits) |
| Node suite (baseline) | `node crates/zym-wasm/tests/node_suite.mjs` | **150/150 checks** (148 without benchmarks) |
| Node suite (`simd128`) | `ZYM_PKG=crates/zym-wasm/pkg-simd node …` | **150/150 checks** (148 without benchmarks) |
| Node suite (wasm-opt `-Oz`) | baseline + simd packages | **148/148 checks** (bench section skipped) |

## 8. Bundle size

| artifact | baseline | `+simd128` |
|----------|----------|-----------|
| `cargo build --release` `.wasm` | 4,712,930 B (4.49 MiB) | 4,706,931 B (4.49 MiB) |
| `wasm-bindgen` package `.wasm` | 4,071,837 B (3.88 MiB) | 4,066,332 B (3.88 MiB) |
| `wasm-opt -Oz` | **3,240,543 B (3.09 MiB, −20.4%)** | **3,247,360 B (3.10 MiB, −20.1%)** |
| gzip −9 (bindgen) | 1,360,708 B (1.30 MiB) | 1,369,084 B (1.31 MiB) |
| gzip −9 (`-Oz`) | 1,281,481 B (1.22 MiB) | 1,290,021 B (1.23 MiB) |
| JS glue | 68,107 B (`zym_wasm.js`) + 17,439 B (`.d.ts`) | same glue |

## 9. Node suite coverage (148 functional checks + 2 benchmark guards)

1. **Symbolic workflow** — `parse("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 *
   R_2)", true)` → `foldParallel()` → `toLatex()` contains `\parallel` →
   `compile([H, H.diff(R1), H.diff(C)], [s], [R1, R2, C, gm])`; operands remain
   usable after every call (`equals`, `hash64` BigInt, `diff`, second
   derivative); `parseLatex(toLatex())` round-trips; cross-context mixing throws;
   `integer`/`rational`/`floatVal` (incl. BigInt input); `subs`; `parallel`.
2. **Simplifiers & calculus** — `factor`, `trigsimp`, `cancel`, `expand`,
   `together`, `powsimp`, `radsimp`, `sqrtdenest`, `collect`, `apart`,
   `expandLog`, `logcombine`, `powdenest`, `fu`, `nsimplify`, `refine`,
   `simplify`, `simplifyFast`, `series`, `limit`, `integrate` (indefinite and
   definite), `summation`, `solve`, `expandParallel`, assumptions
   (`assumePositive` → `refine(sqrt(u²)) = u`, `clearAssumptions`, idempotent
   re-assume).
3. **Gröbner/linalg** — `groebner` (`lex`/`grevlex`, with and without `modP`),
   `solveSystem` (two roots), `ZymMatrix` (`det`, `rref`+pivots, `inv`,
   `charpoly`, `solve`, `toLatex`, `get`), `ZymIntMatrix` (`det` BigInt,
   `hnf`, `snf`, `lll`, `get`).
4. **Zero-copy sweeps** — real, complex AoS, complex SoA sessions: fresh
   `outView()` vs closed form (`H`, `dH/dR1 = gm R2²/D²`, `dH/dC = −gm·s·R1²R2²/D²`)
   < 1e-13 relative; pointer alignment; `varLen`/`outLen` shape invariants;
   `runComplexParams(real params)` is bit-identical to `runParams`; one-shot
   `evalComplex`/`evalReal` agree with the sessions; `close()` rejects further
   runs and is idempotent.
5. **WGSL** — `@binding(0/1/2/3)` layout, `@workgroup_size(256)`, three
   `outputs[k * n + p]` stores, no `f64` in the f32 shader, `f64` profile uses
   `array<f64>`, descriptor fields (`precision`, `workgroupSize`, counts,
   `hasParams`, `bindings.params === 3`), and a parameter-free programme reports
   `bindings.params === null` with no `@binding(3)`. `js/webgpu_bode.mjs` is
   imported and fails cleanly without `navigator.gpu`.
6. **Zero-leak** — 1,000 × (`parse` + `simplify` + `foldParallel` +
   `integrate` + `toLatex`): `stats().baseBig` delta **0**,
   `stats().scratchNodes` **0**, arena node count unchanged.

## 10. Design decisions & deviations

* **`wasm-pack` absent**, so the package is built with
  `cargo build --target wasm32-unknown-unknown --release` +
  `wasm-bindgen --target nodejs` (the alternative the task explicitly allows).
* `wasm-bindgen` 0.2.130 does not support `Option<&T>` / `Option<&[f64]>`
  parameters; optional expression bounds (`series`'s `x0`, `integrate`'s
  bounds) are therefore `JsValue`s (`undefined` = absent, otherwise a `ZymExpr`
  or number), and `evalReal`/`evalComplex` take `Option<Vec<f64>>` params.
* The 1e-13 sweep comparison is **relative** (`|Δ| / max(1, |ref|)`):
  `dH/dC` reaches ≈ 5e8 in this sweep, where absolute 1e-13 is below one f64
  ULP. The |H| ≈ 1 channels match to ~1e-16 absolute.
* `python`-style tuples become JS arrays (`rref`, `hnf`, `snf`, `lll`), and
  `symbols()` always returns an array.
* `zym-gpu` is present in the Wasm graph transitively through `zym-linalg` (as
  it already is in the 9-crate gate), but `zym-gpu`'s `wgpu` dependency is
  `cfg(not(target_arch = "wasm32"))`; `cargo tree --target wasm32` shows zero
  `wgpu` entries. `zym-wasm` itself depends on neither directly.
* `crates/zym-core/` is untouched; the only engine change is the
  `wasm32 + simd128`-gated complex kernel + dispatch in
  `crates/zym-jit/src/simd_eval.rs`.
