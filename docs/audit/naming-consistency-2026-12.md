# Naming Consistency Audit — `zym` (2026-12)

- **Repository:** `/home/todd/Code/zym`
- **Baseline:** `2b8e310` (`merge: Batch C4+C5+C6 lockstep SIMD AC, nonlinear DC and nonlinear transient`)
- **Mode:** read-only. No source, test, benchmark or config file was modified; this report is the only added file.
- **Scope:** all 14 workspace members (`zym`, `zym-core`, `zym-poly`, `zym-gpu`, `zym-factor`,
  `zym-linalg`, `zym-jit`, `zym-rules`, `zym-circuit`, `zym-calculus`, `zym-groebner`,
  `zym-syntax`, `zym-py`, `zym-wasm`), plus `benches/`, `examples/`, `crates/*/examples/`,
  `crates/*/tests/` and `benchmarks/`.
- **Evidence base:** 152,923 lines of `src/` Rust; 105 Rust integration tests; 20 Cargo benches;
  11 Wasm `.mjs` tests; 18 Python tests; generated `crates/zym-wasm/pkg/zym_wasm.d.ts` used to
  confirm actual JS export names.

## 1. Executive summary

The Rust public surface is largely coherent: `*Plan`, `*SweepSession`, `*Error`, `*Mode` and
`*Config/*Options` families exist and are used consistently; `_into` is the established
output-buffer convention (34 public functions) with no `_in_place`; `is_*`/`has_*` predicates are
consistent; production code names every `Arena` parameter `arena`.

The drift is concentrated in four places:

1. **Binding class names drop distinguishing words.** Rust `NonlinearDcPlan` → Python/Wasm
   `DcPlan`/`ZymDcPlan`; `NonlinearTransientPlan` → `TransientPlan`/`ZymTransientPlan`;
   `SparseAcPlan` → `ZymAcPlan`; `CompiledProgram`/`CompiledExpr` → `ZymProgram`.
2. **Two Rust verbs disagree with both bindings.** `linearize_to_ac` (Rust) vs
   `linearize_ac_plan` (Python/Wasm); `sweep_with_sensitivities` (Rust) vs
   `sweep_sensitivities` (Python/Wasm).
3. **Python's zero-copy API uses its own vocabulary.** `eval` instead of `eval_real`, and
   `bind_*` instead of `create_*_session`; the Python `.pyi` also omits the AC sensitivity
   methods that the Rust/Python runtime actually exposes.
4. **Five Wasm exports remain `snake_case`** (`get_text`, `det_text`, `hnf_parts`, `snf_parts`,
   `lll_parts`) while the other 159 exported methods/accessors are `camelCase` or single-word.

Finding counts: **Tier A = 10**, **Tier B = 12**, **Tier C = 8** (30 total). Recommended
before a public `v1.0`: A1–A6, A9 and the A10 stub fixes; A7/A8 and the binding aliases can
follow.

## 2. Method and coverage

- Extracted every `pub fn`, `pub struct`, `pub enum`, `pub type` and `pub use` from
  `crates/*/src/**/*.rs`.
- Extracted every `#[pyclass]`, `#[pymethods]`, `#[pyfunction]`, `#[pyo3(name = …)]` from
  `crates/zym-py/src/`, and cross-checked against `crates/zym-py/python/zym/__init__.pyi`.
- Extracted every `#[wasm_bindgen]`, `#[wasm_bindgen(js_name = …)]`, `#[wasm_bindgen(getter)]`
  from `crates/zym-wasm/src/`, and cross-checked against the generated
  `crates/zym-wasm/pkg/zym_wasm.d.ts`.
- Grepped every `std::env::var`, `std::env::var_os`, `option_env!`, `env!` and every
  `cfg(feature = "…")`; read every `[features]` section.
- Counted suffix/prefix conventions: `_into` 34, `_in_place` 0, `_batch` 9, `_ref` 7, `_in` 13,
  `_with_arena` 0, `as_*` 8, `to_*` 25, `into_*` 0, `is_*` 42, `has_*` 3, `solve_*` 51.
- Counted `Arena` parameter spellings: `arena` 1,294 + 23 qualified + 10 `&mut`; `a: &Arena`
  24, all in tests only.
- No functional tests were run for this audit; it is a static naming review. Generated `pkg/`
  typings were treated as build output and may lag `src/` by one build.

## 3. Tier A — Public API / cross-language naming drift

### A1 — `CompiledExpr` vs `CompiledProgram` vs `ZymProgram`

**Found**
- `crates/zym-jit/src/lib.rs:553` — `pub struct CompiledExpr` (jit-level compiled programme).
- `crates/zym/src/compiled.rs:85` — `pub struct CompiledProgram` (facade wrapper).
- `crates/zym-wasm/src/compiled.rs:318` — `pub struct ZymProgram`.
- `crates/zym-py/src/compiled.rs:632` — `#[pyclass(name = "CompiledProgram")]`.
- `crates/zym-circuit/src/symbolic.rs:34` — public field `program: zym_jit::CompiledExpr`.

**Canonical:** `CompiledProgram` for the compiled numeric programme at every layer; keep the
`Zym` prefix only as the Wasm decoration (`ZymCompiledProgram`).

**Breakage / alias**
- Renaming `zym-jit::CompiledExpr` → `CompiledProgram`: **breaks `zym-circuit`** (public
  `CompiledSensitivity.program` field type) and **`zym`** (`zym::raw` users), with no Python/Wasm
  public change. Add
  `#[deprecated(note = "use CompiledProgram")] pub type CompiledExpr = CompiledProgram;`.
- Renaming Wasm `ZymProgram` → `ZymCompiledProgram`: **breaks `zym-wasm`**. Provide a JS wrapper
  alias or keep `ZymProgram` and document the mapping; do not rename before a major.

### A2 — Bindings drop `Nonlinear` from DC/transient plan names

**Found**
- `crates/zym-circuit/src/dc_nonlinear.rs:843` — `pub struct NonlinearDcPlan`.
- `crates/zym-circuit/src/transient.rs:741` — `pub struct NonlinearTransientPlan`.
- `crates/zym-py/src/circuit.rs:1283` — `#[pyclass(name = "DcPlan")]`; `.pyi:775` `class DcPlan`.
- `crates/zym-py/src/circuit.rs:1614` — `#[pyclass(name = "TransientPlan")]`; `.pyi:820`.
- `crates/zym-wasm/src/circuit.rs:860` — `pub struct ZymDcPlan`; `:1124` `ZymTransientPlan`.
- Both bindings *do* keep `NonlinearNetlist` (`PyNonlinearNetlist`, `ZymNonlinearNetlist`), so the
  omission is internally inconsistent.

**Canonical:** `NonlinearDcPlan`, `NonlinearTransientPlan`.

**Breakage / alias**
- Renaming the Python/Wasm classes: **breaks `zym-py` and `zym-wasm`**.
- Recommended non-breaking sequence: add Python aliases
  `NonlinearDcPlan = DcPlan`, `NonlinearTransientPlan = TransientPlan` in
  `crates/zym-py/python/zym/__init__.py`; add Wasm wrapper aliases (or document the mapping)
  and revisit the rename at the next major.

### A3 — Wasm drops `Sparse` from `SparseAcPlan`

**Found**
- `crates/zym-circuit/src/ac_plan.rs:556` — `pub struct SparseAcPlan`.
- `crates/zym-py/src/circuit.rs:434` — `#[pyclass(name = "SparseAcPlan")]`; `.pyi:641`.
- `crates/zym-wasm/src/circuit.rs:271` — `pub struct ZymAcPlan`.

**Canonical:** `ZymSparseAcPlan` (keep the Rust/Python stem).

**Breakage / alias:** renaming **breaks `zym-wasm`** only. Add a `ZymAcPlan` wrapper/alias for one
release, then deprecate it; `zym` and `zym-py` are unaffected.

### A4 — `linearize_to_ac` vs `linearize_ac_plan`

**Found**
- `crates/zym-circuit/src/dc_nonlinear.rs:2261` — `NonlinearDcPlan::linearize_to_ac`.
- `crates/zym-py/src/circuit.rs:1418` — `DcPlan.linearize_ac_plan`; `.pyi:809`.
- `crates/zym-wasm/src/circuit.rs:993` — `linearizeAcPlan` (calls `linearize_to_ac`).
- Related but distinct: `crates/zym-circuit/src/dc_nonlinear.rs:2233` —
  `compile_ac_template` returning `NonlinearAcTemplate` (do not rename; different object).

**Canonical:** `linearize_ac_plan` (names the returned object; already used by two of three
surfaces).

**Breakage / alias**
- Rename `linearize_to_ac` → `linearize_ac_plan`: **breaks `zym`** unless an alias is kept.
  Add `#[deprecated(note = "use linearize_ac_plan")] pub fn linearize_to_ac(...)` forwarding to
  the new method. **No change** required in `zym-py`/`zym-wasm`.
- Choosing `linearize_to_ac` as canonical instead would break both bindings; not recommended.

### A5 — `sweep_with_sensitivities` vs `sweep_sensitivities`

**Found**
- `crates/zym-circuit/src/ac_plan.rs:1858` — `SparseAcPlan::sweep_with_sensitivities`.
- `:1901` — `sweep_with_sensitivities_into`; `:1923` — `sweep_with_sensitivities_into_mode`.
- `crates/zym-py/src/circuit.rs:550` — `SparseAcPlan.sweep_sensitivities`;
  `:585` — `sweep_sensitivities_into`; `.pyi:641–658` lists neither method.
- `crates/zym-wasm/src/circuit.rs:345` — `sweepSensitivities`.

**Canonical:** `sweep_sensitivities`, `sweep_sensitivities_into`,
`sweep_sensitivities_into_with_mode` (fix the missing `_with_` in A5/B10).

**Breakage / alias**
- Renaming Rust: **breaks `zym`**; add deprecated forwarding aliases
  `sweep_with_sensitivities*` for one release. **`zym-py` and `zym-wasm` need no change** except
  the `.pyi` additions (A10, non-breaking).
- See B10 for the suffix-ordering sub-issue.

### A6 — Python eval/session vocabulary differs from Rust and Wasm

**Found**

| Concept | Rust (`zym`) | Python (`zym-py`) | Wasm (`zym-wasm`) |
|---|---|---|---|
| real evaluation | `CompiledProgram::eval_real` (`compiled.rs:165`) | `CompiledProgram.eval` (`compiled.rs:997`) | `evalReal` |
| complex evaluation | `eval_complex` (`:270`) | `eval_complex` (`:1016`) | `evalComplex` |
| real session | `create_real_session` (`:306`) | `bind_real` (`:1033`) | `createRealSession` |
| complex session | `create_complex_session` (`:318`) | `bind_complex` (`:1048`) | `createComplexSession` |
| complex SoA session | `create_complex_soa_session` (`:330`) | `bind_complex_soa` (`:1063`) | `createComplexSoaSession` |
| session type | `RealSweepSession` / `ComplexSweepSession` / `ComplexSoaSweepSession` (`:371`, `:498`, `:625`) | one `SweepSession` (`:1158`) | one `ZymSweepSession` (`:741`) |

**Canonical:** `eval_real`/`eval_complex`, `create_*_session`; the unified binding
`SweepSession` is acceptable but must be documented as the sum of the three Rust session types.

**Breakage / alias**
- Renaming Python `eval`/`bind_*`: **breaks `zym-py`**. Add aliases instead:
  `eval_real = eval`, `create_real_session = bind_real`, etc., and deprecate the old names in
  docs. `zym`/`zym-wasm` need no change. Alias is non-breaking.

### A7 — `AssumptionGuard` vs `Assuming` vs Wasm ad-hoc methods

**Found**
- `crates/zym/src/context.rs:173` — `pub struct AssumptionGuard`; `:594`
  `assumptions_guard`; `:610` `with_assumptions`.
- `crates/zym-py/src/context.rs:218` — `#[pyclass(name = "Assuming")]`; `.pyi:256`.
- `crates/zym-wasm/src/context.rs:511/517/523` — `assumePositive`, `assumeReal`,
  `clearAssumptions`; no scoped guard class.

**Canonical:** `AssumptionGuard` / `with_assumptions`.

**Breakage / alias:** renaming Python **breaks `zym-py`**; add `AssumptionGuard = Assuming` in
`python/zym/__init__.py` (non-breaking) and document. Wasm can add a new `withAssumptions`
export without breaking anything.

### A8 — `parallel` vs `parallel_with`/`parallelWith`

**Found**
- `crates/zym/src/expr.rs:146` — `Expr::parallel`; `crates/zym/src/context.rs:457` —
  `Context::parallel`.
- `crates/zym-py/src/expr.rs:1447` — `Expr.parallel`; module-level `parallel` in `lib.rs`.
- `crates/zym-wasm/src/expr.rs:503–504` — `#[wasm_bindgen(js_name = parallelWith)] pub fn
  parallel_with`; module-level `parallel` exists in `crates/zym-wasm/src/lib.rs:91`.

**Canonical:** `parallel` for the expression method; `parallelWith` may remain as the documented
binary form, but the same concept should not change verb across languages.

**Breakage / alias:** renaming Wasm **breaks `zym-wasm`**. Add a `parallel` method alias or keep
`parallelWith` and document it as the Wasm binary operator; no change for `zym`/`zym-py`.

### A9 — Five Wasm methods exported in `snake_case`

**Found** (all in `crates/zym-wasm/src/matrix.rs`, all inside `#[wasm_bindgen] impl ZymIntMatrix`):
- `:486` `get_text`, `:538` `det_text`, `:552` `hnf_parts`, `:559` `snf_parts`,
  `:570` `lll_parts`.
- Generated `crates/zym-wasm/pkg/zym_wasm.d.ts:495–532` exports these five names as-is; the other
  159 exported methods/accessors are `camelCase` or single-word (`sweepSensitivities`,
  `linearizeAcPlan`, `add`, `mul`, …).

**Canonical:** `getText`, `detText`, `hnfParts`, `snfParts`, `lllParts`.

**Breakage / alias:** renaming **breaks `zym-wasm`**. Add `#[wasm_bindgen(js_name = …)]` and keep
the old snake_case exports as duplicate forwarding methods for one release; then remove them.

### A10 — Python stub omissions and Wasm export gaps exposed by the parity matrix

**Found**
- `crates/zym-py/python/zym/__init__.pyi:641–658` — `SparseAcPlan` lacks
  `sweep_sensitivities` and `sweep_sensitivities_into`, although the runtime methods exist
  (`crates/zym-py/src/circuit.rs:550/585`) and tests call them
  (`crates/zym-py/tests/test_c4_adjoint.py:60/91/106`).
- Python `.pyi:775–817` (`DcPlan`) lacks `solve_batch_into_status` and
  `solve_batch_into_with_initial`; neither name is exposed by the Python class either, while Rust
  has both (`crates/zym-circuit/src/dc_nonlinear.rs:1841/1886`).
- Wasm has no equivalent of `Context::compile_batch` (`crates/zym-py/src/context.rs:339`;
  Rust `crates/zym/src/context.rs:870`), no plain `solve_symbolic`
  (`crates/zym-circuit/src/symbolic.rs:67`; Wasm exports only `solveSymbolicGuarded` at
  `crates/zym-wasm/src/circuit.rs:199`), no plain `solve_parametric`
  (`crates/zym-py/src/context.rs:402/461`; Wasm only `solveParametricGuarded` at
  `crates/zym-wasm/src/context.rs:395`), and no `add_cccs`/`add_ccvs`
  (`crates/zym-py/src/circuit.rs:252/266`; Rust `crates/zym-circuit/src/netlist.rs:571/596`;
  absent from Wasm `ZymNetlist`).
- These are parity/coverage gaps, not renames.

**Canonical:** expose the missing names with the Rust/Python spelling (`compile_batch`,
`solve_symbolic`, `solve_parametric`, `add_cccs`, `add_ccvs`).

**Breakage / alias:** purely additive, so non-breaking for all three surfaces.

### Cross-language parity matrix (consolidated)

| Concept | Rust | Python | Wasm | Verdict |
|---|---|---|---|---|
| Compiled numeric programme | `CompiledProgram` (facade), `CompiledExpr` (jit) | `CompiledProgram` | `ZymProgram` | A1: unify `CompiledProgram`; Wasm prefix-only, drops `Compiled` |
| Sweep session | `RealSweepSession`, `ComplexSweepSession`, `ComplexSoaSweepSession` | `SweepSession` | `ZymSweepSession` | A6: Python/Wasm unify; document sum type |
| DC plan | `NonlinearDcPlan` | `DcPlan` | `ZymDcPlan` | A2: `Nonlinear` dropped by both bindings |
| Transient plan | `NonlinearTransientPlan` | `TransientPlan` | `ZymTransientPlan` | A2: same |
| Sparse AC plan | `SparseAcPlan` | `SparseAcPlan` | `ZymAcPlan` | A3: Wasm drops `Sparse` |
| DC → AC | `linearize_to_ac` | `linearize_ac_plan` | `linearizeAcPlan` | A4: canonical `linearize_ac_plan` |
| AC sensitivities | `sweep_with_sensitivities` | `sweep_sensitivities` | `sweepSensitivities` | A5: canonical `sweep_sensitivities` |
| Real eval | `eval_real` | `eval` | `evalReal` | A6: Python drops `_real` |
| Session creation | `create_*_session` | `bind_*` | `create*Session` | A6: Python uses `bind_` |
| Assumption scope | `AssumptionGuard` / `with_assumptions` | `Assuming` | `assumePositive` / `assumeReal` | A7: Python/Wasm diverge |
| Parallel expression | `Expr::parallel` | `Expr.parallel` | `parallelWith` | A8: Wasm adds `With` |
| Compile batch | `Context::compile_batch` | `Context.compile_batch` | — | A10: Wasm gap |
| Parametric solve | `solve_parametric` / `_guarded` | both | `solveParametricGuarded` only | A10: Wasm gap |
| Netlist CCCS/CCVS | `add_cccs` / `add_ccvs` | both | — | A10: Wasm gap |
| Batch simplify | `simplify_batch` | `simplify_batch` | `simplifyBatch` | consistent |
| SAG simplify | `sag_simplify` | `sag_simplify` | `sagSimplify` | consistent |
| Solve system | `Context::solve_system` | `solve_system` | `solveSystem` | consistent |
| Groebner | `Context::groebner` | `groebner` | `groebner` | consistent |

## 4. Tier B — Internal types, env vars and feature flags

### B1 — `as_*` conversions allocate and should be `to_*` (Rust API Guidelines C-CONV)

**Found**
- `crates/zym/src/expr.rs:575` `as_numer_denom` returns an owned `(Expr, Expr)`.
- `crates/zym/src/expr.rs:584` `as_rational` returns owned `Option<(String, String)>`.
- `crates/zym/src/expr.rs:614` `as_numer_denom_flat` returns an owned pair.
- `crates/zym/src/expr.rs:760` `as_real_imag` returns an owned pair.
- `crates/zym-circuit/src/netlist.rs:57` `ElemValue::as_f64` copies an `Option<f64>`.
- The same repo already uses the guideline-correct spelling: `ConstId::to_f64`
  (`crates/zym-core/src/node.rs:253`) and `BigFloat::to_f64`
  (`crates/zym-core/src/mp/float.rs:379`).

**Canonical:** `to_numer_denom`, `to_rational`, `to_numer_denom_flat`, `to_real_imag`,
`ElemValue::to_f64`.

**Breakage / alias**
- **`zym` yes** if the old names are removed; add `#[deprecated]` forwarding methods and keep the
  old names for one release (non-breaking).
- **`zym-py` no**: Python intentionally mirrors SymPy (`as_numer_denom`), so keep the Python
  spelling. **`zym-wasm` no**: JS uses `asNumerDenomFlat`, `asRational`, `asRealImag`.
- If strict guideline compliance is desired, document the SymPy exception rather than renaming the
  bindings.

### B2 — `_ref` and `_in` suffixes have overloaded meanings

**Found**
- Borrow-operand arithmetic returning owned values:
  `crates/zym-core/src/coeff/bigint.rs:196/206/217/232` — `add_ref`, `sub_ref`, `mul_ref`,
  `div_exact_ref`.
- Shared-`&Arena` variants:
  `crates/zym-rules/src/circuit.rs:132` `expand_parallel_ref`; `:216` `fold_parallel_ref`.
- `fold_parallel` (`:207`) and `expand_parallel` (`:126`) still take `&mut Arena`, although the
  implementation only needs `&Arena` (the `_ref` variants already prove this).
- `_in` is used for two unrelated things. Region-explicit variants (`RegionKind` parameter):
  `crates/zym-rules/src/diff.rs:361` `diff_in`; `crates/zym-rules/src/refine.rs:23` `refine_in`;
  `crates/zym-core/src/canonical.rs:2062/2320/2330` `const_in`, `empty_set_in`,
  `universal_set_in`; `crates/zym-poly/src/ctx.rs:87/92` `new_in`, `with_bits_in`;
  `crates/zym-poly/src/mpoly.rs:323/445` `from_dag_in`, `from_dag_atoms_in`.
  Mathematical "in variable/basis/ideal" (no region parameter):
  `crates/zym-groebner/src/buchberger.rs:186/202` `normal_form_in`, `ideal_membership_in`;
  `crates/zym-poly/src/roots.rs:40/1059` `dense_coeffs_in`, `closed_form_roots_in`.

**Canonical:** reserve `_ref` for the shared-reference variant and rename the arithmetic helpers
to `add_borrowed`/`sub_borrowed`/`mul_borrowed`/`div_exact_borrowed` (or implement
`Add<&Self>`); make `fold_parallel`/`expand_parallel` take `&Arena` and deprecate the `_ref`
duplicates. Reserve `_in` for the mathematical "in variable/basis/ideal" meaning and rename the
nine region-explicit variants to `_in_region` (e.g. `diff_in_region`, `refine_in_region`,
`const_in_region`, `new_in_region`, `from_dag_in_region`).

**Breakage / alias**
- **`zym`/`zym-core`/`zym-rules`/`zym-poly` yes** if removed; provide deprecated aliases for one
  release.
- **`zym-py`/`zym-wasm` no** public change (they call these internally; only internal call sites
  update).

### B3 — `*Config` vs `*Options` is not used as a distinction

**Found**
- `*Options`: `AcPlanOptions` (`crates/zym-circuit/src/ac_plan.rs:30`),
  `SymbolicSolveOptions` (`crates/zym-circuit/src/symbolic.rs:17`),
  `CompileOptions` (`crates/zym-jit/src/ir.rs:252`).
- `*Config`: `DcSolveConfig` (`crates/zym-circuit/src/dc_nonlinear.rs:108`),
  `TransientConfig` (`crates/zym-circuit/src/transient.rs:379`),
  `SagConfig` (`crates/zym-circuit/src/sag.rs:47`),
  `WasmEmitConfig` (`crates/zym-jit/src/wasm_codegen.rs:32`),
  `BranchConfig` (`crates/zym-linalg/src/symbolic.rs:68`),
  `ParallelConfig` (`crates/zym-rules/src/circuit.rs:26`),
  `RewriteConfig` (`crates/zym-rules/src/engine.rs:242`).
- There is no consistent semantic split today: `TransientConfig` is stored inside
  `NonlinearTransientPlan` (`crates/zym-circuit/src/transient.rs:746`, accessor at `:1234`), while
  `DcSolveConfig` is passed to each solve call, and `SagConfig`, `BranchConfig`,
  `ParallelConfig`, `RewriteConfig` and `WasmEmitConfig` are all per-call arguments. Conversely
  `AcPlanOptions`, `SymbolicSolveOptions` and `CompileOptions` are also per-call.

**Canonical rule:** `*Options` = per-call argument bag; `*Config` = persistent plan/engine
configuration. Under that rule `DcSolveConfig`, `SagConfig`, `BranchConfig`, `ParallelConfig`,
`RewriteConfig`, `WasmEmitConfig` → `*Options`; `TransientConfig` stays `*Config`. If churn is not
worth it before `v1.0`, document the two names as synonyms and use `*Options` for all new
per-call types.

**Breakage / alias**
- **`zym` yes** if renamed; add deprecated type aliases.
- **`zym-py`/`zym-wasm` no** public change: both expose keyword arguments / strings, not these
  types.

### B4 — Result-type families mix `Result`, `Report`, `Stats`, `Solution`, `Transfer`, `Sweep`

**Found**
- `SagReport` (`crates/zym-circuit/src/sag.rs:91`) and `SagResult` (`:119`) coexist.
- `GuardedSolution` (`crates/zym/src/matrix.rs:27`), `GuardedSolveResult`
  (`crates/zym-linalg/src/symbolic.rs:34`), `GuardedTransfer`
  (`crates/zym-circuit/src/symbolic.rs:23`).
- `AcSensitivitySweep` (`crates/zym-circuit/src/ac_plan.rs:113`) vs `CompiledSensitivity`
  (`crates/zym-circuit/src/symbolic.rs:33`).
- `BatchCompileStats` (`crates/zym-circuit/src/batch.rs:19`), `ContextStats`
  (`crates/zym/src/context.rs:161`), `ArenaStats` (`crates/zym-wasm/src/context.rs:30`),
  `MnaReport` (`crates/zym-linalg/src/sparse/mna_solver.rs:99`).
- `DcBatchResult` (`dc_nonlinear.rs:134`), `TransientBatchResult` (`transient.rs:452`),
  `AdaptiveTransientResult` (`:473`), `AdaptiveBatchResult` (`:484`),
  `DcAcCornersResult` (`dc_nonlinear.rs:2481`).

**Canonical:** `*Result` = solve output; `*Report` = diagnostics; `*Stats` = counters.
`GuardedSolveResult` should be `GuardedSolution` at the linalg layer (the facade already uses
that name); `AcSensitivitySweep` is a result and could be `AcSensitivityResult`, but the current
name is descriptive enough. `SagResult`/`SagReport` are a legitimate wrapper/report pair; document
that relationship instead of renaming both.

**Breakage / alias**
- Renaming `GuardedSolveResult` → `GuardedSolution`: **breaks `zym`/`zym-linalg`**; add a
  deprecated type alias. **`zym-py`/`zym-wasm` are unaffected** (they do not expose these types).
- Renaming `SagResult`/`SagReport` is not recommended; **no breakage** if left.

### B5 — Error enum and variant conventions are uneven

**Found**
- `CircuitError` (`crates/zym-circuit/src/lib.rs:44`): `Empty`, `Shape`, `NonNumericValue`,
  `SymbolicValue`, `Singular`, `SingularAtFreq`, `CapacityExceeded`, `Unsupported`, `Linalg`,
  `Jit`, `BadValue`.
- `MnaError` (`crates/zym-linalg/src/sparse/mna_solver.rs:35`): `StructurallySingular`,
  `SingularAllPoints`, `DegreeTooLarge`, ….
- `AcSweepError` (`crates/zym-circuit/src/ac_plan.rs:126`): `Singular`, `SingularAtFreq`,
  `Circuit`.
- Budget variants elsewhere: `JitError::TooLarge { what, count }`
  (`crates/zym-jit/src/lib.rs:163`), `GpuError::TransformTooLarge`
  (`crates/zym-gpu/src/lib.rs:70`), `GpuError::TooManyExponentWords` (`:72`),
  `PolyError::ExponentTooLarge` (`crates/zym-poly/src/mpoly.rs:16`),
  `CalculusError::Depth` (`crates/zym-calculus/src/error.rs:18`).
- `CalculusError::{Copy, Depth}` are terse and `Copy` collides conceptually with the `Copy` trait
  (`crates/zym-calculus/src/error.rs:16/18`).
- `HliftError` (`crates/zym-factor/src/hensel.rs:21`) abbreviates "Hensel lift".

**Canonical:** a single budget shape (`CapacityExceeded { what, limit }` or
`LimitExceeded { what, limit }`) across `CircuitError`/`JitError`/`GpuError`/`PolyError`;
`StructurallySingular` for structural singularity and `Singular` for numeric/zero pivot;
`CircuitError::BadValue` → `NonRationalValue`; `CalculusError::Depth` → `DepthExceeded` and
`Copy` → `CopyFailed`; `HliftError` → `HenselLiftError`.

**Breakage / alias**
- Renaming variants: **breaks `zym`/engine crates** (variant names are public); add deprecated
  variants or a `From` mapping where possible. **`zym-py`/`zym-wasm` no** public breakage: they
  map errors to exception classes/messages, not to variant names.
- Lowest-risk subset: `BadValue`, `CalculusError::{Copy, Depth}`, `HliftError` (few external
  matches).

### B6 — Environment variables: mostly `ZYM_`, but abbreviations and styles diverge

**Found**

No `option_env!`/`env!` feature switches were found. The table below covers every `ZYM_*` name
in scope (`ZYM_PKG` is test-runner-only, not a Rust read); the non-`ZYM_` reads
(`RAYON_NUM_THREADS`, test-only `N`/`MODE`) are listed separately after it.

| Variable | Read at | Accepted values / default | Finding |
|---|---|---|---|
| `ZYM_AC_SIMD` | `crates/zym-circuit/src/ac_plan.rs:70` | `off`, `0`, `avx2`, `avx512`, `avx-512`, default auto | OK |
| `ZYM_DC_SIMD` | `crates/zym-circuit/src/dc_nonlinear.rs:59` | same | OK |
| `ZYM_TRAN_SIMD` | `crates/zym-circuit/src/transient.rs:725`; also `benches/c6_nonlinear_transient.rs:215` | `off`, `0`, `scalar`, `avx2`, `avx512`, `avx-512`, default auto | Rename `ZYM_TRANSIENT_SIMD`; extra `scalar` value not accepted by AC/DC |
| `ZYM_MOD_MNA_SIMD` | `crates/zym-linalg/src/sparse/mna_simd.rs:75` | `off`, `0`, `avx2`, `avx512`, `avx-512`, default auto | Rename `ZYM_MNA_SIMD`; `MOD` is an internal abbreviation |
| `ZYM_NATIVE_JIT` | `crates/zym-jit/src/x86_exec.rs:61` | `off`, `0`, `false`, `no`, `avx2`, `avx512`, default auto | OK; consider `ZYM_NATIVE_ISA` for symmetry with `NativeIsa` |
| `ZYM_STAGE_TRACE` | `crates/zym-core/src/stage.rs:25` | presence / `1` | OK |
| `ZYM_CERT_TRACE` | `crates/zym-factor/src/factor.rs:212` | presence | OK |
| `ZYM_FMP_TRACE` | `crates/zym-factor/src/factor_mpoly.rs:1096/1329` | presence | OK (FMP = factor multivariate polynomial) |
| `ZYM_F4_DEBUG` | `crates/zym-groebner/src/f4.rs:180` | presence | `_DEBUG` style; `ZYM_F4F_DEBUG` (`f4_fast.rs:488`) is an abbreviation |
| `ZYM_QFAST_TRACE` | `crates/zym-groebner/src/f4_q_fast.rs:927/934` | presence | Two vars for one subsystem |
| `ZYM_QFAST_TRACER` | `crates/zym-groebner/src/f4_q_fast.rs:914` | `0` disables | Duplicate of `ZYM_QFAST_TRACE`; canonicalize to one |
| `ZYM_SF_CERT` | `crates/zym-factor/src/factor.rs:264` | `0` disables, default on | Bare feature switch |
| `ZYM_BGCD` | `crates/zym-factor/src/factor.rs:281` | `0` disables, default on | Bare feature switch |
| `ZYM_FLAT_LIFT` | `crates/zym-factor/src/hensel.rs:1595` | presence / `0` | Bare feature switch |
| `ZYM_U64_HENSEL` | `crates/zym-factor/src/hensel.rs:514` | `0` disables | Bare feature switch |
| `ZYM_MODULAR_FACTOR` | `crates/zym-factor/src/modular_factor.rs:40` | presence | Bare feature switch |
| `ZYM_MAIN_DEGREE_FIRST` | `crates/zym-factor/src/factor_mpoly.rs:1238` | presence | Bare feature switch |
| `ZYM_SOLVE_DEBUG` | `examples/cross_bench.rs:2247` | presence | Example-only |
| `ZYM_SIMPLIFY_CORPUS` | `examples/cross_bench.rs:2374` | path | Example-only |
| `ZYM_PKG` | `crates/zym-wasm/README.md:130–136` | path | Test-runner only |

**Non-`ZYM_` reads**

- `RAYON_NUM_THREADS` is the de facto thread-count override and uses the external Rayon name, so
  no `ZYM_` prefix is expected. It is read in production at
  `crates/zym-core/src/parallel.rs:352`, `crates/zym-circuit/src/ac_plan.rs:2303`,
  `crates/zym-circuit/src/batch.rs:141`, `crates/zym-circuit/src/dc_nonlinear.rs:2344`,
  `crates/zym-groebner/src/f4_fast.rs:438` and `crates/zym-jit/src/simd_eval.rs:2281`, and in
  benches at `benches/c2_circuit_scale.rs:67`, `benches/c4_simd_sparse_ac.rs:73`,
  `benches/c5_nonlinear_dc.rs:176`, `benches/c6_nonlinear_transient.rs:214`,
  `benches/p6c_multi_eval.rs:177` and `benches/p7b_native_jit.rs:347`. Parsing is broadly
  consistent (parse as `usize`, otherwise host parallelism), with minor differences: `dc_nonlinear`,
  `zym-core`, `f4_fast` and `simd_eval` require a value `> 0`; `ac_plan`/`batch` accept `0` and
  clamp to `1..=work`; `zym-core` clamps to `MAX_WORKERS`, `ac_plan`/`batch` clamp to the work
  size, while `f4_fast`/`simd_eval` do not clamp. `crates/zym-core/tests/work_pool_panic.rs:22`
  also sets it for a test.
- `N` and `MODE` are unprefixed, test-only reads in
  `crates/zym-linalg/tests/dixon_memory.rs:30/34`; defaults are `N = 48` and `MODE = "dixon"`.
  They are not part of any library API.
- **Bench fallback-label drift:** `benches/c2_circuit_scale.rs:67`,
  `benches/c4_simd_sparse_ac.rs:73`, `benches/c5_nonlinear_dc.rs:176` and
  `benches/c6_nonlinear_transient.rs:214` label an unset `RAYON_NUM_THREADS` as `"default"`,
  while `benches/p6c_multi_eval.rs:177` and `benches/p7b_native_jit.rs:347` label it `"auto"`.
  The engines actually fall back to `std::thread::available_parallelism()`, so both labels
  misreport the effective count.

False positives excluded from the switch list: `ZYM_CAS0`, `ZYM_SYM0`, `ZYM_EXT0`, `ZYM_BFLT`
are hash seeds in comments/constants (`crates/zym-core/src/arena.rs:705`,
`symbol.rs:102`, `node.rs:520`, `mp/float.rs:214`), `ZYM_MATH` is a JS-shim constant
(`crates/zym-wasm/src/compiled.rs:49`), and `ZYM_HEAP4` appears only in a historical benchmark
note (`docs/compare/benchmark-2026-11-20-r5.md:137`).

Separate third-party harnesses under `benchmarks/` use their own prefixes and are outside the
workspace's `ZYM_*` contract: `ALKAHEST_PREFIX`
(`benchmarks/compare/harnesses/alkahest/build.rs:7`), `SIMPLIPY_ENGINE_DIR`
(`benchmarks/compare/harnesses/simplipy/src/main.rs:537`) and `SIMPLIFY_10K_CORPUS`
(`benchmarks/symbolica_bench/src/main.rs:1240`).

**Canonical:** `ZYM_<SUBSYSTEM>_<TRACE|DEBUG>` for diagnostics; `ZYM_<DOMAIN>_SIMD` for SIMD
overrides (`ZYM_AC_SIMD`, `ZYM_DC_SIMD`, `ZYM_TRANSIENT_SIMD`, `ZYM_MNA_SIMD`); one boolean
switch per subsystem (`ZYM_SF_CERT`, `ZYM_BGCD`, … are acceptable names but should all follow the
same `ZYM_<SUBSYSTEM>_<SWITCH>` shape). Keep `RAYON_NUM_THREADS` as-is (external Rayon contract)
and route every reader through one shared parser; if the ignored Dixon probe becomes a supported
harness, prefix its knobs as `ZYM_DIXON_N`/`ZYM_DIXON_MODE`. Standardize the bench label on
`"auto"` (matching `p6c`/`p7b`) or print the actual `available_parallelism()` count; do not use
`"default"` for one group and `"auto"` for the other.

**Breakage / alias:** runtime contract, not compile-time. Changing names breaks scripts and
reproducer docs. Read the new name first and fall back to the old one for one release; mark the
old name deprecated in the comment. No `zym`/`zym-py`/`zym-wasm` API breakage. Renaming
`RAYON_NUM_THREADS` is not recommended (it would break external Rayon/benchmark tooling); `N`/
`MODE` are test-only, so prefixing them would only change the ignored-probe invocation; bench
labels are output-only.

### B7 — Feature-flag names are consistent in style, but some flags are dead/redundant

**Found**
- `crates/zym-jit/Cargo.toml:13–19` — `default = ["gpu", "linalg"]`, `gpu`, `linalg`,
  `cranelift = []`.
- `crates/zym/Cargo.toml:10–18` — `default = ["linalg"]`, `linalg`, `gpu`.
- `crates/zym-rules/Cargo.toml:9–18` — `default = ["linalg", "coupled"]`, `linalg`, `coupled`.
- `crates/zym-wasm/Cargo.toml:15–22` — `default = ["full"]`, `full = ["calculus", "groebner"]`,
  `calculus`, `groebner`.
- `crates/zym-py/Cargo.toml:17–22` — `default = []`, `extension-module`.
- `cfg(feature = "cranelift")` appears once at `crates/zym-jit/src/lib.rs:61`; no parent crate
  forwards it.
- `cfg(feature = "coupled")` appears 16 times in `zym-rules`, but the manifest comment says every
  consumer enables it and it is on by default.

**Canonical:** keep lowercase snake_case (already done); rename `full` to an explicit
`calculus`+`groebner` default or add a named `circuit-lite` feature for the inverse bundle;
remove or rename `cranelift` to `native-cranelift` and forward it from the facade if it is meant
to be usable; remove `coupled` or turn it into a non-default `coupled-nonlinear` option.

**Breakage / alias:** Cargo feature names are build-time public API; renaming **breaks
`zym`/`zym-py`/`zym-wasm` builds that pass `--features …`**. Keep alias features
(`cranelift = ["native-cranelift"]`, `full = ["calculus", "groebner"]`) for one release.

### B8 — `batch_*`, `batched_*`, `*_batch`, and `multi` are used for different axes

**Found**
- Prefix `batch_`: `batch_ntt`, `batch_convolution`
  (`crates/zym-gpu/src/batch_ntt.rs:109/863`).
- Prefix `batched_`: `batched_lu` (`crates/zym-gpu/src/mat_mod.rs:158`), `batched_matmul`
  (`:75`).
- Suffix `_batch`: `solve_batch`, `compile_batch`, `eval_batch`, `simplify_batch`,
  `linearize_values_batch` (`crates/zym-circuit/src/batch.rs`,
  `crates/zym-jit/src/simd_eval.rs:256`, `crates/zym-rules/src/engine.rs:876`, …).
- `multi` for multiple outputs: `eval_multi_real_into` (`crates/zym-jit/src/simd_eval.rs:2411`)
  vs `eval_batch` for multiple points; `eval_outputs_into`
  (`crates/zym-circuit/src/dc_nonlinear.rs:1352`) is a third spelling.
- `compile_batch_parallel` vs `compile_batch` is consistent.

**Canonical:** choose one axis name: `*_batch` for "many independent cases", `*_outputs` for
"multiple fused outputs"; use `batch_*` or `*_batch`, not both. Proposed canonical suffix:
`ntt_batch`, `convolution_batch`, `lu_batch`, `matmul_batch`, `eval_outputs_into`.

**Breakage / alias:** **`zym-gpu`/`zym-jit` yes** if renamed; add deprecated forwarding wrappers.
**`zym-py`/`zym-wasm` no** public change (their methods are already `batch`/`multi` at the
binding layer).

### B9 — SIMD mode types are per-module, and transient reuses the DC mode

**Found**
- `AcSimdMode` (`crates/zym-circuit/src/ac_plan.rs:59`), `DcSimdMode`
  (`crates/zym-circuit/src/dc_nonlinear.rs:48`), `ModMnaSimdMode`
  (`crates/zym-linalg/src/sparse/mna_simd.rs:25`).
- `NonlinearTransientPlan` uses `DcSimdMode` in `transient_mode`
  (`crates/zym-circuit/src/transient.rs:718–727`), with its own `ZYM_TRAN_SIMD` env var.
- JIT side: `NativeIsa` (`crates/zym-jit/src/x86_exec.rs:23`), `NativeMode`
  (`crates/zym-jit/src/x86_codegen.rs:45`), `WasmKernelMode`
  (`crates/zym-jit/src/wasm_codegen.rs:24`), `WgslProfile`
  (`crates/zym-jit/src/wgsl_codegen.rs:62`).

**Canonical:** one shared `SimdMode` enum (`Auto`, `Off`, `Avx2`, `Avx512`) in a common module,
re-exported by AC/DC/transient; `NativeIsa` stays distinct from codegen `NativeMode`.

**Breakage / alias:** renaming `DcSimdMode`/`AcSimdMode` **breaks `zym-circuit`/`zym`**; add type
aliases. **`zym-py`/`zym-wasm` no** public change (they pass mode strings).

### B10 — `_into` is usually terminal, but not always

**Found**
- Terminal `_into`: `sweep_into`, `sweep_corners_into`, `sweep_complex_into`,
  `solve_batch_into`, `solve_fixed_step_into`, etc.
- Qualified after `_into`: `sweep_into_with_mode` (`ac_plan.rs:1518`),
  `sweep_corners_into_with_mode` (`:1731`), `solve_batch_into_with_initial`
  (`dc_nonlinear.rs:1841`).
- Missing `with`: `sweep_with_sensitivities_into_mode` (`ac_plan.rs:1923`),
  `solve_batch_into_status` (`dc_nonlinear.rs:1886`).
- Word order: `sweep_corners_complex_into` (`ac_plan.rs:1576`) vs `sweep_complex_into`
  (`:1449`).

**Canonical:** keep the existing `…_into_with_<qualifier>` pattern (terminal qualifier after
`_into`) and fix the two outliers: `sweep_sensitivities_into_with_mode`,
`solve_batch_into_with_status`. Rename `sweep_corners_complex_into` →
`sweep_complex_corners_into` for consistency with `sweep_complex_into`.

**Breakage / alias:** **`zym`/`zym-circuit` yes** if renamed; keep deprecated forwarding
aliases. **`zym-py`/`zym-wasm` no** public change (their method names are independent and already
`…_into`/`…Into`).

### B11 — Internal handle naming is mostly consistent; two ambiguous families remain

**Found**
- `ExprId` (`crates/zym-core/src/node.rs:25`), `SymbolId` (`crates/zym-core/src/symbol.rs:30`),
  `NodeId`/`BranchId` (`crates/zym-circuit/src/netlist.rs:19/24`),
  `BigId` (`crates/zym-core/src/coeff/bigint.rs:23`), `RuleId`
  (`crates/zym-rules/src/engine.rs:30`).
- No `SymId` alias exists anywhere; `SymbolId` is the single spelling.
- `NodeId` (circuit netlist node) and `ExprId` (arena DAG node) are both 4-byte newtypes over
  `u32` but address different graphs.
- Parameter spelling: `id: ExprId` 319 occurrences; `sym: SymbolId` 13; `id: SymbolId` 8.
- Arena parameters are `arena` in production (1,294 occurrences, 23 qualified, 10 `&mut`); the
  24 `a: &Arena` occurrences are all test helpers
  (`crates/zym-rules/tests/r1_rational_perf.rs`, `crates/zym-linalg/tests/symbolic_suite.rs`,
  `crates/zym-circuit/tests/circuit_sag.rs`).

**Canonical:** keep `SymbolId`; document `NodeId` as the netlist handle and `ExprId` as the arena
handle; prefer `expr: ExprId` and `symbol: SymbolId` in new signatures. No renames recommended.

**Breakage / alias:** none if documentation-only; renaming `NodeId`/`ExprId` would be breaking for
`zym`/`zym-circuit`/`zym-core` and is not worth it.

### B12 — Scratch/workspace naming has one opaque abbreviation

**Found**
- Consistent `*Scratch` types: `AcScratch` (`crates/zym-circuit/src/ac_plan.rs:155`),
  `KernelScratch` (`ac_simd.rs:81`), `DenseScratch`/`BrownScratch`
  (`crates/zym-factor/src/dense_mod.rs:173/874`), `AosScratch`
  (`crates/zym-jit/src/simd_eval.rs:2544`), `ModSolveScratch`
  (`crates/zym-linalg/src/dense/solve.rs:2120`), `ModScratch`
  (`crates/zym-linalg/src/sparse/mna_simd.rs:156`), `SparseSolveScratch`
  (`crates/zym-linalg/src/sparse/etree.rs:63`), `PromoteScratch`
  (`crates/zym-core/src/arena.rs:639`), `HashScratch` (`crates/zym-poly/src/mul/hash.rs:94`).
- `RegionKind::{Base, Scratch}` (`crates/zym-core/src/arena.rs:568`) and `ScratchScope`
  (`:2118`) are clear.
- `struct Tw` (`crates/zym-circuit/src/transient.rs:696`) is an opaque two-letter scratch type;
  `StepBufs` (`:690`) is descriptive.

**Canonical:** `TransientWorkerScratch` (or `TransientWorker`) instead of `Tw`; keep the
`*Scratch` / `ScratchScope` convention.

**Breakage / alias:** `Tw` is private, so **no breakage** for `zym`, `zym-py` or `zym-wasm`;
rename freely. No public alias needed.

### Verified consistent conventions (no finding)

- **`solve_*` family (51 public functions):** `Matrix::{solve, solve_guarded, solve_branched}`,
  `Context::{solve_system, solve_parametric, solve_parametric_guarded}`,
  `zym-circuit::{solve_symbolic, solve_symbolic_default, solve_symbolic_guarded,
  solve_symbolic_branched}`, `NonlinearDcPlan::solve_*`, `NonlinearTransientPlan::solve_*`,
  `SparseAcPlan::solve_at/solve_omega/solve_values_at`. The `_guarded` and `_branched`
  qualifications are applied consistently; there is no `solve_system_*` variant family.
- **`_into` (34 public functions) is the sole output-buffer suffix; `_in_place` is unused (0).**
  B10 covers only the two/three suffix-ordering outliers.
- **`*_ref` (7) vs `*_in` (13) vs `*_with_arena` (0):** the facade exposes
  `Context::{with_arena, with_arena_mut}`; B2 covers both suffix ambiguities.
- **`is_*` (42) / `has_*` (3):** predicates are consistently `is_<state>` / `has_<component>`
  (`has_params`, `has_headroom`, `has_candidates`); no `has_*` was found acting as a
  non-boolean.
- **`as_*` (8) / `to_*` (25) / `into_*` (0):** only the allocating `as_*` conversions in B1
  violate the guideline; the rest (`as_bytes`, `as_ptr`, `as_f64`-style views, `to_infix`,
  `to_latex`, `to_rows`) are correctly classified. `From` impls are used instead of `into_*`,
  which is acceptable.
- **Error enums:** every error type ends in `*Error`; `ParseErrorKind` is a discriminator, not an
  error type, and is correctly named. Variant conventions are the B5 issue.
- **`*Plan`:** `SparseAcPlan`, `MnaPlan`, `SemiSymbolicPlan`, `SparseLuPlan`,
  `NonlinearDcPlan`, `NonlinearTransientPlan`, `CpePlan`, `FourierPlan` consistently use the
  `*Plan` suffix for reusable compiled topology/order objects.
- **`Arena` parameters:** production code uses `arena` exclusively (see B11); the only `a`/`_a`
  spellings are in test helpers.

## 5. Tier C — Test, benchmark and example file organization

None of the Tier C renames changes a `zym`, `zym-py` or `zym-wasm` library symbol. Breakage is
limited to Cargo target names, test/benchmark invocations, CI scripts and documentation; each
finding states the tooling impact.

### C1 — All 20 Cargo benches are phase-coded

**Found** (`benches/`): `p0_arena_intern.rs`, `p1_mpoly_mul.rs`, `p2_gpu_ntt_radix.rs`,
`p3_modular_gcd_linalg.rs`, `p4_jit_eval.rs`, `p4_rules_simplify.rs`, `p5_circuit_mna.rs`,
`p5c_calculus.rs`, `p5d_groebner_linalg.rs`, `p6_circuit_simp.rs`, `p6_syntax.rs`,
`p6c_multi_eval.rs`, `p7a_simd_math.rs`, `p7b_native_jit.rs`, `c2_circuit_scale.rs`,
`c3_sag_asymptotic.rs`, `c4_simd_sparse_ac.rs`, `c5_nonlinear_dc.rs`,
`c6_nonlinear_transient.rs`, `r1_rational_perf.rs`.

**Canonical:** domain names, e.g. `arena_intern`, `mpoly_mul`, `gpu_ntt_radix`,
`modular_gcd_linalg`, `jit_eval`, `rules_simplify`, `circuit_mna`, `calculus`,
`groebner_linalg`, `circuit_simp`, `syntax`, `multi_eval`, `simd_math`, `native_jit`,
`circuit_scale`, `sag_asymptotic`, `simd_sparse_ac`, `nonlinear_dc`,
`nonlinear_transient`, `rational_perf`. Update the `[[bench]]` names/paths in the root
`Cargo.toml`.

**Breakage / alias:** `cargo bench --bench <name>` invocations and CI/scripts **break**; library
APIs do not. Cargo has no bench-target alias, so do this in a single documented change (or keep
the old target names as thin wrappers).

### C2 — 26 of 105 Rust integration tests are phase/batch-coded

**Found**
- `zym-circuit`: `c4_simd_ac_adjoint`, `c5_nonlinear_dc`, `c5_zero_alloc`,
  `c6_nonlinear_transient`, `c6_zero_alloc`.
- `zym-core`: `w1arena_dir`, `w1arena_dir_alloc`.
- `zym-factor`: `s1_factor_z`, `s2_quadratic_split`, `s7_gcd_zp`.
- `zym-linalg`: `c1_guarded_and_singularity`, `c4_mod_mna_simd`.
- `zym-poly`: `s3_resultant_paths`, `s6_dense_kernel`, `w1poly_divides`, `w1poly_from_dag`.
- `zym-rules`: `c1_dm_parametric`, `p0_soundness`, `r1_rational_perf`, `w1alg_rational`.
- `zym-syntax`: `e1_syntax_hooks`.
- `zym`: `c1_facade`, `c2_facade`, `c3_facade`, `c4_facade`, `e1_algebra_facade`.
- Also batch-coded but not matching the strict prefix pattern: `zym-jit/tests/parity_batch3.rs`.
- Python tests embed the same codes: `test_c1_parametric.py`, `test_c2_circuit.py`,
  `test_c3_sag.py`, `test_c4_adjoint.py`, `test_c5_nonlinear_dc.py`,
  `test_c6_transient.py`, `bench_c5_nonlinear_dc.py`, `bench_c6_transient.py`; version suffixes
  `test_sympy_compat_e2.py`, `_step2`, `_step3`, `_v2`.

**Canonical:** domain names, e.g. `ac_simd_adjoint.rs`, `nonlinear_dc.rs`,
`nonlinear_transient.rs`, `zero_alloc.rs`, `arena_dir.rs`, `factor_z.rs`,
`quadratic_split.rs`, `gcd_zp.rs`, `guarded_and_singularity.rs`, `mod_mna_simd.rs`,
`resultant_paths.rs`, `dense_kernel.rs`, `poly_divides.rs`, `poly_from_dag.rs`,
`dm_parametric.rs`, `soundness.rs`, `rational_perf.rs`, `rational_algebra.rs`,
`syntax_hooks.rs`, `facade.rs`, `algebra_facade.rs`.

**Breakage / alias:** test target names are not a stability contract, but CI filters and docs
that use `--test c5_nonlinear_dc` **break**. No library breakage.

### C3 — 10 of 11 Wasm `.mjs` tests are phase-coded

**Found** (`crates/zym-wasm/tests/`): `c1_guarded.mjs`, `c2_circuit.mjs`, `c3_sag.mjs`,
`c4_adjoint.mjs`, `c5_nonlinear_dc.mjs`, `c6_transient.mjs`, `e1_wasm_api.mjs`,
`w1_optimizations.mjs`, `w2_micro_jit.mjs`, `w3_circuit_lite.mjs`; only `node_suite.mjs` is
domain-named.

**Canonical:** `guarded.mjs`, `circuit.mjs`, `sag.mjs`, `adjoint.mjs`, `nonlinear_dc.mjs`,
`transient.mjs`, `wasm_api.mjs`, `optimizations.mjs`, `micro_jit.mjs`, `circuit_lite.mjs`.

**Breakage / alias:** Node test invocations in `crates/zym-wasm/README.md:130–136` and CI
**break**; no library breakage.

### C4 — Benchmarks live in `examples/` and `tests/`

**Found**
- `examples/c1_mna_bench.rs` — a timing harness (`Instant` loop), run via
  `cargo run --release --example c1_mna_bench`; not an example.
- `examples/cross_bench.rs` — 5,809-line cross-library JSON benchmark harness; not an example.
- `crates/zym-gpu/tests/mod_kernel_bench.rs` — `#[ignore]` timing harness (`cargo test … --test
  mod_kernel_bench`).
- `crates/zym-linalg/tests/kernel_bench.rs` — header says "Temporary: compare …" and times
  kernels.
- `crates/zym-py/tests/bench_c5_nonlinear_dc.py`, `bench_c6_transient.py` — benchmark scripts in
  the pytest tree.
- Legitimate examples: `crates/zym/examples/circuit_bode.rs`,
  `crates/zym-rules/examples/discover_rules.rs`, `examples/python/*.py`.

**Canonical:** move the harnesses to `benches/` (`mna_bench.rs`, `cross_bench.rs`) or
`benchmarks/compare/` for the cross-library harness; move `mod_kernel_bench.rs` and
`kernel_bench.rs` to `benches/` (feature-gated); move the Python benches to
`benchmarks/python/`.

**Breakage / alias:** **`cargo run --example …` / `--test …` commands break**; no library API
breakage. Keep a thin re-export/example shim for one release if docs depend on the old path.

### C5 — Phase-coded scripts in `benchmarks/compare/`

**Found**

`run_all_p4.sh`, `run_p5ab.sh`, `run_p5ab_drift.sh`, `run_p5ab_isolated.sh`,
`run_p5ab_memory.sh`, `run_p5ab_parity.sh`, `score_p5ab.py`, `verify_p5ab.py`, `verify_p4.py`.

**Canonical:** `run_rules_simplify.sh`, `run_circuit_sweep.sh`, `run_circuit_sweep_drift.sh`,
`run_circuit_sweep_isolated.sh`, `run_circuit_sweep_memory.sh`, `run_circuit_sweep_parity.sh`,
`score_circuit_sweep.py`, `verify_circuit_sweep.py`, `verify_rules_simplify.py` (or move the
historical harness under `benchmarks/archive/`).
**Breakage / alias:** shell/CI callers **break**; no Rust API impact.

### C6 — Public module names with unexplained abbreviations

**Found** (`pub mod`, so part of the `raw` surface): `crates/zym-groebner/src/fglm.rs` (FGLM),
`crates/zym-jit/src/cpe.rs` (Common Pair Elimination), `crates/zym-rules/src/dm.rs`
(Dulmage–Mendelsohn), `crates/zym-groebner/src/f4.rs` (F4 is standard), `crates/zym-core/src/mp/`
(multi-precision), `crates/zym-linalg/src/crt.rs` (Chinese Remainder Theorem),
`crates/zym-poly/src/ctx.rs`, and the abbreviated coefficient modules
`crates/zym-core/src/coeff/fp30.rs`, `coeff/sd_ntt.rs`, `crates/zym-poly/src/fft/ntt30.rs`,
`fft/sd_ntt.rs`, `crates/zym-factor/src/zpoly.rs`.
Private modules with abbreviations (safe to rename): `zym-calculus/src/dpoly.rs`, `ratq.rs`;
`zym-factor/src/bgcd.rs`; `zym-jit/src/fma.rs`, `norm.rs`, `x86_helpers.rs`.
**Canonical:** expand only the opaque ones: `cpe` → `common_pair_elimination`, `dm` →
`dulmage_mendelsohn`, `bgcd` → `bivariate_gcd` (private), `dpoly` → `dense_poly` (private),
`ratq` → `rational_series` (private), `zpoly` → `integer_poly`, `sd_ntt` → `fused_ntt`,
`ntt30` → `ntt_prime30`, `fp30` → `fp30` (established field name; keep). Keep `fglm` (FGLM is
the established name) and `f4` (standard Gröbner algorithm name).
**Breakage / alias:** renaming `pub mod` items **breaks `zym::raw` users**; add `#[deprecated]`
re-export modules for one release. Private module renames are internal only and do not affect
`zym-py`/`zym-wasm`.

### C7 — Stale names in documentation

**Found**
- `README.md:69` says the Python binding exposes `compile_multi`, but the actual Python entry
  point is `compile` (`crates/zym-py/src/compiled.rs:1371`) and `Context.compile_batch`
  (`crates/zym-py/src/context.rs:339`).
- `docs/compare/benchmark-2026-11-20-r5.md:137` mentions `ZYM_HEAP4`; no such switch exists in
  `crates/`.
- `docs/compare/benchmark-2026-11-26-p6c1.md` discusses `compile_multi` as the historical JIT
  name; that is a historical report, so mark it as historical rather than rewrite.
**Canonical:** `compile` / `compile_batch`; remove the `ZYM_HEAP4` reference from current docs
(or label it historical).
**Breakage / alias:** documentation-only; no `zym`/`zym-py`/`zym-wasm` API breakage.

### C8 — `benches/` vs `benchmarks/` is ambiguous

**Found**

`benches/` contains Cargo/Criterion targets; `benchmarks/` contains the cross-library shell/Python
harness (`benchmarks/compare/`), native control programs (`benchmarks/native_control/`), and
separate crates (`benchmarks/p45_simplipy/`, `benchmarks/symbolica_bench/`).

**Canonical:** `benches/` = Cargo targets; `benchmarks/` = external comparison harness. Add a
`benchmarks/README.md` explaining the split; consider `tools/bench-compare/` if the directory is
meant to be outside the workspace.
**Breakage / alias:** path-only; no `zym`/`zym-py`/`zym-wasm` API breakage. Update CI/docs.

## 6. Type-family inventory

| Family | Members found | Verdict |
|---|---|---|
| `*Id` | `ExprId`, `SymbolId`, `NodeId`, `BranchId`, `BigId`, `RuleId`, `FunctionId` (enum handle) | Consistent; `NodeId` vs `ExprId` need a doc distinction; no `SymId` |
| `*Plan` | `SparseAcPlan`, `MnaPlan`, `SemiSymbolicPlan`, `SparseLuPlan`, `NonlinearDcPlan`, `NonlinearTransientPlan`, `CpePlan`, `FourierPlan` | Consistent |
| `*Config` | `DcSolveConfig`, `TransientConfig`, `SagConfig`, `WasmEmitConfig`, `BranchConfig`, `ParallelConfig`, `RewriteConfig`, `ParseConfig`, `LatexConfig`, `FormatConfig` | Overlaps `*Options` (B3) |
| `*Options` | `AcPlanOptions`, `SymbolicSolveOptions`, `CompileOptions` | Overlaps `*Config` (B3) |
| `*Result` | `DcBatchResult`, `TransientBatchResult`, `AdaptiveTransientResult`, `AdaptiveBatchResult`, `DcAcCornersResult`, `LllResult`, `LuResult`, `SagResult`, `GuardedSolveResult` | Mostly consistent; B4 |
| `*Report` | `SagReport`, `MnaReport` | Consistent |
| `*Stats` | `BatchCompileStats`, `ContextStats`, `ArenaStats` | Consistent |
| `*Error` | `CircuitError`, `AcSweepError`, `LinalgError`, `MnaError`, `JitError`, `GpuError`, `PolyError`, `CalculusError`, `GroebnerError`, `FglmError`, `HliftError`, `RootOfError`, `MpError`, `VisitError`, `AssumptionError`, `IntFormsError`, `GaussJordanError`, `ParametricSolveError`, `ParseError`, `ZymError` | Consistent naming; variant conventions uneven (B5); `HliftError` abbreviation |
| `*Mode` | `AcSimdMode`, `DcSimdMode`, `ModMnaSimdMode`, `NativeMode`, `WasmKernelMode`, `MeasureMode`, `TransientMethod`, `InitialCondition` | Per-module duplication (B9) |
| `*Isa` | `NativeIsa` | Single, good |
| `Compiled*` | `CompiledExpr`, `CompiledProgram`, `CompiledSensitivity`, `CompiledGpuEval` | A1 |
| `*Session` | `RealSweepSession`, `ComplexSweepSession`, `ComplexSoaSweepSession`, `SweepSession` (Py), `ZymSweepSession` (Wasm) | A6 |

## 7. Feature and environment quick reference

### 7.1 Feature flags

| Crate | Features | Default | Note |
|---|---|---|---|
| `zym-jit` | `gpu`, `linalg`, `cranelift` | `gpu`, `linalg` | `cranelift` is a stub, not forwarded |
| `zym` | `linalg`, `gpu` | `linalg` | intentionally no default `gpu` (wasm-safe) |
| `zym-rules` | `linalg`, `coupled` | both | `coupled` is always enabled by consumers |
| `zym-wasm` | `full`, `calculus`, `groebner` | `full` | `full` is opaque; no named `circuit-lite` |
| `zym-py` | `extension-module` | none | correctly opt-in |
| all other crates | none | — | — |

### 7.2 Environment switches

See B6 for the full table. Canonical families: `ZYM_{AC,DC,TRANSIENT,MNA}_SIMD`,
`ZYM_*_TRACE`/`ZYM_*_DEBUG` for diagnostics, and `ZYM_*_CERT` for certification toggles.

## 8. File inventory

### 8.1 `crates/*/src/`

- **zym-calculus:** `dpoly.rs`, `error.rs`, `inert.rs`, `integrate.rs`, `lib.rs`, `limit.rs`,
  `ratq.rs`, `series.rs`, `sum.rs`, `util.rs`
- **zym-circuit:** `ac_plan.rs`, `ac_simd.rs`, `asymptotic.rs`, `batch.rs`, `dc_nonlinear.rs`,
  `dc_simd.rs`, `lib.rs`, `netlist.rs`, `sag.rs`, `semi_symbolic.rs`, `stamp.rs`, `symbolic.rs`,
  `transient.rs`
- **zym-core:** `arena.rs`, `assumptions.rs`, `canonical.rs`, `coeff/bigint.rs`, `coeff/fp30.rs`,
  `coeff/mod.rs`, `coeff/nmod.rs`, `coeff/sd_ntt.rs`, `intern.rs`, `lib.rs`, `mp/complex.rs`,
  `mp/evalf.rs`, `mp/float.rs`, `mp/mod.rs`, `mp/transcendental.rs`, `node.rs`, `parallel.rs`,
  `primes.rs`, `serial_par.rs`, `sort.rs`, `stage.rs`, `symbol.rs`, `visitor.rs`
- **zym-factor:** `bgcd.rs`, `brown.rs`, `dense_mod.rs`, `factor.rs`, `factor_fp.rs`,
  `factor_mpoly.rs`, `factor_z.rs`, `gcd_dispatch.rs`, `gcd_info.rs`, `hensel.rs`, `heuristic.rs`,
  `lib.rs`, `modular_factor.rs`, `nmod_lift.rs`, `nmod_ops.rs`, `roots.rs`, `zippel.rs`,
  `zpoly.rs`
- **zym-gpu:** `batch_ntt.rs`, `buffer_pool.rs`, `context.rs`, `lib.rs`, `mat_mod.rs`,
  `poly_mul.rs`, `simd_lu.rs`
- **zym-groebner:** `buchberger.rs`, `expr.rs`, `f4.rs`, `f4_fast.rs`, `f4_q_fast.rs`, `fglm.rs`,
  `lib.rs`, `monomial.rs`, `poly.rs`, `solve.rs`
- **zym-jit:** `bridge.rs`, `cpe.rs`, `cranelift_backend.rs`, `fma.rs`, `gpu_eval.rs`, `interp.rs`,
  `ir.rs`, `lib.rs`, `norm.rs`, `simd_eval.rs`, `simd_math.rs`, `skeleton.rs`, `wasm_codegen.rs`,
  `wgsl_codegen.rs`, `x86_codegen.rs`, `x86_exec.rs`, `x86_helpers.rs`
- **zym-linalg:** `crt.rs`, `dense/det.rs`, `dense/matrix.rs`, `dense/mod.rs`, `dense/rref.rs`,
  `dense/solve.rs`, `int_forms.rs`, `lib.rs`, `modular_sparse.rs`, `sparse/csr.rs`,
  `sparse/etree.rs`, `sparse/mna_simd.rs`, `sparse/mna_solver.rs`, `sparse/mod.rs`,
  `sparse/ordering.rs`, `sparse/spoly.rs`, `symbolic.rs`
- **zym-poly:** `ctx.rs`, `div.rs`, `evalf.rs`, `fft/mod.rs`, `fft/ntt30.rs`, `fft/primes.rs`,
  `fft/sd_ntt.rs`, `lib.rs`, `monomial.rs`, `mpoly.rs`, `mul/array.rs`, `mul/hash.rs`,
  `mul/johnson.rs`, `mul/mod.rs`, `mul/univar.rs`, `mul/univar_ks.rs`, `resultant.rs`, `roots.rs`,
  `roots_mp.rs`
- **zym-py:** `buffer_check.rs`, `circuit.rs`, `compiled.rs`, `context.rs`, `error.rs`, `expr.rs`,
  `lib.rs`, `matrix.rs`, `poly.rs`
- **zym-rules:** `ac_matcher.rs`, `algebra.rs`, `api.rs`, `circuit.rs`, `complex.rs`, `cost.rs`,
  `diff.rs`, `discr_net.rs`, `dm.rs`, `engine.rs`, `fingerprint.rs`, `lib.rs`, `refine.rs`,
  `rules_table.rs`, `simp_extra.rs`, `skeleton.rs`, `solve.rs`, `trig/fu.rs`, `trig/mod.rs`,
  `trig/trigsimp.rs`
- **zym-syntax:** `build.rs`, `error.rs`, `infix_fmt.rs`, `infix_parse.rs`, `latex_fmt.rs`,
  `latex_parse.rs`, `lib.rs`, `num.rs`, `registry.rs`, `view.rs`
- **zym-wasm:** `circuit.rs`, `compiled.rs`, `context.rs`, `error.rs`, `expr.rs`, `lib.rs`,
  `matrix.rs`
- **zym:** `compiled.rs`, `context.rs`, `error.rs`, `expr.rs`, `lib.rs`, `matrix.rs`

### 8.2 `crates/*/tests/` (105 Rust files; phase-coded marked `*`)

- **zym-calculus (4):** `calculus_suite.rs`, `ext_order_limit.rs`,
  `limit_abs_and_symbol_growth.rs`, `rational_limit_fast_path.rs`
- **zym-circuit (10):** `c4_simd_ac_adjoint.rs`*, `c5_nonlinear_dc.rs`*, `c5_zero_alloc.rs`*,
  `c6_nonlinear_transient.rs`*, `c6_zero_alloc.rs`*, `circuit_batch.rs`, `circuit_core.rs`,
  `circuit_sag.rs`, `circuit_scale.rs`, `circuit_tiers.rs`
- **zym-core (12):** `coeff_and_mod_arith.rs`, `ext_and_assumptions.rs`,
  `layout_and_reproducibility.rs`, `mp_accuracy.rs`, `ntt_contract.rs`, `parallel_suite.rs`,
  `promote_alloc.rs`, `semantic_edge_cases.rs`, `symbol_concurrency.rs`, `w1arena_dir.rs`*,
  `w1arena_dir_alloc.rs`*, `work_pool_panic.rs`
- **zym-factor (12):** `content_reconstruction.rs`, `coprime_screen.rs`, `dense_gcd.rs`,
  `edge_cases.rs`, `factor_irreducible.rs`, `factor_rc_products.rs`, `gcd_and_factor.rs`,
  `gcd_laws.rs`, `leak_regressions.rs`, `s1_factor_z.rs`*, `s2_quadratic_split.rs`*,
  `s7_gcd_zp.rs`*
- **zym-gpu (9):** `buffer_pool.rs`, `convolution.rs`, `error_paths.rs`, `mat_mod.rs`,
  `mod_kernel_bench.rs`, `ntt_equivalence.rs`, `shaders_validate.rs`, `simd_lu_contract.rs`,
  `sparse_mul.rs`
- **zym-groebner (1):** `groebner_suite.rs`
- **zym-jit (9):** `jit_correctness.rs`, `multi_output_jit.rs`, `native_jit_x86.rs`,
  `parallel_jit.rs`, `parity_batch3.rs` (batch-coded), `simd_transcendentals.rs`,
  `skeleton_cache.rs`, `stable_ops_jit.rs`, `wasm_codegen.rs`
- **zym-linalg (11):** `c1_guarded_and_singularity.rs`*, `c4_mod_mna_simd.rs`*,
  `dense_and_sparse_mna.rs`, `determinant_divisor.rs`, `dixon_memory.rs`, `int_forms_suite.rs`,
  `kernel_bench.rs`, `matrix_edge_cases.rs`, `mna_pivots.rs`, `modular_sparse_suite.rs`,
  `symbolic_suite.rs`
- **zym-poly (13):** `degenerate_polys.rs`, `div_edge_cases.rs`, `mpoly_mul.rs`,
  `mpoly_region_ownership.rs`, `ntt30.rs`, `resultant_and_roots.rs`, `roots_mp.rs`,
  `s3_resultant_paths.rs`*, `s6_dense_kernel.rs`*, `sparse_hash.rs`, `univar_ntt_garner.rs`,
  `w1poly_divides.rs`*, `w1poly_from_dag.rs`*
- **zym-rules (12):** `algebra_tower.rs`, `audit_invariants.rs`, `c1_dm_parametric.rs`*,
  `circuit_suite.rs`, `custom_fun_regression.rs`, `monotonic_and_skeleton.rs`, `p0_soundness.rs`*,
  `r1_rational_perf.rs`*, `refine_and_ineq.rs`, `rules_and_fu.rs`, `simp_extra_suite.rs`,
  `w1alg_rational.rs`*
- **zym-syntax (5):** `bigfloat_syntax.rs`, `depth_suite.rs`, `e1_syntax_hooks.rs`*,
  `parallel_syntax_suite.rs`, `syntax_suite.rs`
- **zym-wasm (1):** `native_core.rs`
- **zym (6):** `c1_facade.rs`*, `c2_facade.rs`*, `c3_facade.rs`*, `c4_facade.rs`*,
  `e1_algebra_facade.rs`*, `facade_suite.rs`

### 8.3 `benches/` (20, all phase-coded)

`c2_circuit_scale.rs`, `c3_sag_asymptotic.rs`, `c4_simd_sparse_ac.rs`, `c5_nonlinear_dc.rs`,
`c6_nonlinear_transient.rs`, `p0_arena_intern.rs`, `p1_mpoly_mul.rs`, `p2_gpu_ntt_radix.rs`,
`p3_modular_gcd_linalg.rs`, `p4_jit_eval.rs`, `p4_rules_simplify.rs`, `p5_circuit_mna.rs`,
`p5c_calculus.rs`, `p5d_groebner_linalg.rs`, `p6_circuit_simp.rs`, `p6_syntax.rs`,
`p6c_multi_eval.rs`, `p7a_simd_math.rs`, `p7b_native_jit.rs`, `r1_rational_perf.rs`.

### 8.4 `examples/` and `crates/*/examples/`

- `examples/c1_mna_bench.rs` (benchmark, not an example)
- `examples/cross_bench.rs` (benchmark harness, not an example)
- `examples/python/` (`README.md`, `pyproject.toml`, `uv.lock`, `zym_python_demo.py`,
  `zym_vs_sympy_demo.py`)
- `crates/zym/examples/circuit_bode.rs` (example)
- `crates/zym-rules/examples/discover_rules.rs` (tool/example)

### 8.5 Wasm and Python test names

- **`crates/zym-wasm/tests/`:** `c1_guarded.mjs`*, `c2_circuit.mjs`*, `c3_sag.mjs`*,
  `c4_adjoint.mjs`*, `c5_nonlinear_dc.mjs`*, `c6_transient.mjs`*, `e1_wasm_api.mjs`*,
  `node_suite.mjs`, `w1_optimizations.mjs`*, `w2_micro_jit.mjs`*, `w3_circuit_lite.mjs`*,
  `native_core.rs`
- **`crates/zym-py/tests/`:** `bench_c5_nonlinear_dc.py`*, `bench_c6_transient.py`*,
  `test_c1_parametric.py`*, `test_c2_circuit.py`*, `test_c3_sag.py`*, `test_c4_adjoint.py`*,
  `test_c5_nonlinear_dc.py`*, `test_c6_transient.py`*, `test_circuit.py`,
  `test_eval_perf.py`, `test_eval_safety.py`, `test_symbolic.py`, `test_sympy_bridge.py`,
  `test_sympy_compat.py`, `test_sympy_compat_e2.py`, `test_sympy_compat_step2.py`,
  `test_sympy_compat_step3.py`, `test_sympy_compat_v2.py`

## 9. Recommended sequencing

1. **Before v1.0 (Tier A, binding-breaking but aliasable):**
   - Land Rust aliases first: `CompiledExpr` → `CompiledProgram`, `linearize_to_ac` →
     `linearize_ac_plan`, `sweep_with_sensitivities*` → `sweep_sensitivities*`, with
     `#[deprecated]` wrappers.
   - Add Python non-breaking aliases (`eval_real`, `create_*_session`, `NonlinearDcPlan`,
     `NonlinearTransientPlan`, `AssumptionGuard`) and fill the `.pyi` gaps.
   - Add Wasm camelCase aliases for the five snake_case methods and decide whether
     `ZymProgram`/`ZymAcPlan`/`ZymDcPlan`/`ZymTransientPlan` get `Compiled`/`Sparse`/`Nonlinear`
     aliases before the next major.
2. **Tier B cleanup (non-breaking with compatibility shims):** unify budget-error variants,
   `*Options`/`*Config`, batch multisets, SIMD mode enums, and the two `_into` outliers. Add
   dual-read env var aliases (`ZYM_TRANSIENT_SIMD`, `ZYM_MNA_SIMD`, single `ZYM_QFAST_TRACE`).
3. **Tier C (churn, no API risk):** rename benches/tests/examples/scripts to domain names and
   move misplaced benchmarks; update `Cargo.toml` `[[bench]]` entries and CI in the same change.

### Alias policy used in this report

- **Rust:** `#[deprecated(note = "use …")]` forwarding `pub fn`/`pub type`; keep aliases for one
  minor release.
- **Python:** module-level aliases in `crates/zym-py/python/zym/__init__.py` for class renames;
  wrapper methods that call the old/new PyO3 method for method renames.
- **Wasm:** add a second `#[wasm_bindgen(js_name = …)]` forwarding method or a JS-side alias;
  do not remove the old export until the next major.
- **Env vars:** read the canonical name first, then the legacy name; document the legacy name as
  deprecated.
- **Cargo features:** keep the old feature as an alias that enables the new one for one release.

## 10. Completion evidence for this audit

- Read-only check: `git status --short` shows only this report (no `src/`, `tests/`, or
  `Cargo.toml` changes).
- All findings cite a concrete `file:line` or an exact generated-typing line.
- Every Tier A finding includes the three-surface breakage answer and an alias recommendation.
- Every scope item from the request is represented: public Rust types/verbs (Sections 3, 6),
  cross-language matrix (Section 3), env/features (Section 4/B6–B7), file organization
  (Section 5), internal IDs/arena/scratch (Section 4/B11–B12).
