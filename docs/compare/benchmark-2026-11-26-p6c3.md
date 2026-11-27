# Phase 6C.3 — `zym.sympy_compat`, AST introspection, `Matrix.eigenvals()` and the SymPy bridge

Date: 2026-11-27 · Host: WSL2 x86_64 (linux 6.18.58.1) · Branch: `p5d1-p5d2`

## 1. Headline

* `crates/zym-py` is now a **Maturin mixed Rust/Python package**: the engine is
  the private `zym._zym` extension and `python/zym/` is the public package. The
  native `#[pyclass]` types (`Expr`, `CompiledProgram`, `SweepSession`, …) are
  re-exported **unchanged** — no Python subclasses — so operator dispatch and
  the zero-copy sweep path keep their Phase 6C.2 speed.
* **Read-only AST introspection** on `Expr`: `op_kind`, `args`, `func`
  (`e.func(*e.args) == e`), the fast `is_Add`/`is_Mul`/`is_Pow`/`is_Number`/
  `is_Integer`/`is_Rational`/`is_Symbol`/`is_Function`/`is_Parallel`/`is_Equality`
  predicates, `as_numer_denom()`, `evalf(subs=None)`, polymorphic `subs`
  (dict / two-argument / list of pairs / simultaneous lists), `to_sympy()`, and
  O(1) leaf getters (`as_int_str`, `as_rat_strs`, `as_float`, `sym_name`,
  `fun_name`, `const_name`).
* **`Matrix.eigenvals()`** returns `{eigenvalue: algebraic_multiplicity}` exactly
  like SymPy: exact characteristic polynomial → rational factorization →
  per-factor closed-form roots (with a quadratic fallback for symbolic
  coefficients) → multiplicity accumulation. Irreducible factors of degree ≥ 5
  raise `NotImplementedError("irreducible characteristic factor of degree >= 5;
  use charpoly() or to_sympy()")`. Matrices gained `M[i, j]` with negative
  indices, `M.T`, `+`, `-`, `*`/`@`, `simplify`, `subs`, `applyfunc`, the
  `Matrix([a, b])` column-vector and `Matrix(r, c, flat)` forms, and 0×0 support.
* **`zym.sympy_compat`** is a complete, isolated drop-in layer
  (`import zym.sympy_compat as sp`) covering symbols/assumptions and range
  syntax, `S`, `sympify`, `Eq`, `Function`, `Parallel`, all 15 elementary
  functions, the simplifier/calculus/Gröbner free functions, inert
  `Sum`/`Integral`/`Derivative`/`Limit`, matrix helpers, and a NumPy-aware
  `lambdify` that fuses array arguments into `vars` and scalar arguments into
  per-sweep `params`.
* **Lazy SymPy bridge & comparators**: `to_sympy` / `from_sympy` (explicit-stack
  walks, no recursion limit, `Parallel` both expanded and as
  `Function("Parallel")`), and `verify_with_sympy` → `VerifyResult` (exact
  algebraic tier, numeric tier) plus `bench_vs_sympy` → `BenchResult`.
* **Importing `zym` or `zym.sympy_compat` never imports `sympy`** (subprocess
  assertions in both new test modules).
* Tests: **41 existing pytest tests pass unchanged** plus **24 new** (65 total,
  source tree and installed wheel); **7 Rust unit tests** pass.
* Benchmarks (`bench_vs_sympy`, medians of 5 trials): **2.41×** on the
  100k-point fused `lambdify` Bode sweep (2.32–3.44×), **12.34×** on a symbolic
  transfer-function `diff`+`cancel` workload (12.21–13.41×), **5.18×** on 3×3
  symbolic `eigenvals()`+`inv()` (4.72–6.64×). `SweepSession.run_params` on the
  100k complex Bode sweep: **0.311 ms min / 0.362 ms median** (no regression vs
  the ~0.335 ms Phase 6C.2 figure).
* `examples/python/zym_vs_sympy_demo.py` loads `zym.sympy_compat` and real SymPy in one
  process, runs the same symbolic / calculus / circuit / linear-algebra /
  numeric tasks through both, prints the outputs side by side, asserts
  equivalence, and finishes with `bench_vs_sympy` timings.

## 2. Audit & toolchain

| item | version / result |
|------|------------------|
| rustc / cargo | 1.100.0 (0ef1bc386, 2026-11-09) |
| Python | 3.14.4 |
| pyo3 | 0.29.3 (workspace `0.29`) |
| maturin | 1.16.0 (installed into an isolated `pip --target` dir; no venv needed) |
| pytest / NumPy / SymPy | 9.2.0 / 2.3.5 / 1.14.0 |
| baseline before changes | **41 pytest passed**, **7 Rust unit tests passed** |
| `crates/zym-core` | untouched (`git status` shows no change) |
| engine crates | untouched; all changes are inside `crates/zym-py/` |

Audited before implementing: `crates/zym-py/src/{context,expr,matrix,compiled}.rs`,
`crates/zym-linalg/src/symbolic.rs` (`charpoly`), `crates/zym-rules/src/solve.rs`
(`solve_expr`), and `crates/zym-core/src/{node,canonical}.rs` (`FunKind`,
`ConstId`, `ExtKind::Relation`, `intern_custom_fun` / `0xF`).

## 3. Package layout

```text
crates/zym-py/
├── Cargo.toml                   # [lib] name = "_zym", crate-type cdylib+rlib
├── pyproject.toml               # python-source = "python", module-name = "zym._zym"
├── src/                         # compiled as zym._zym
├── python/zym/
│   ├── __init__.py              # re-exports ._zym + bridge/comparators
│   ├── __init__.pyi             # updated PEP 484 stubs
│   ├── py.typed
│   ├── sympy_compat.py / .pyi   # isolated drop-in layer
│   ├── sympy_bridge.py          # lazy bidirectional converter
│   └── compare.py               # VerifyResult / BenchResult
└── tests/                       # 4 existing + 2 new files
```

Wheel `zym-0.1.0-cp314-cp314-manylinux_2_35_x86_64.whl` contains
`zym/{__init__.py,__init__.pyi,py.typed,_zym.cpython-314-…so,sympy_bridge.py,
sympy_compat.py,sympy_compat.pyi,compare.py}` — verified by installing it into a
clean `--target` directory and running the whole suite against it.

`[features] default = []` / `extension-module = ["pyo3/extension-module"]` is
preserved: `extension-module` is enabled only by `[tool.maturin] features`, so
`cargo test --workspace` links without Python symbols.

## 4. Rust API additions

* **constructors** (`_zym`): `sin`, `cos`, `tan`, `cot`, `sec`, `csc`, `exp`,
  `log`, `ln`, `sqrt`, `Abs`, `abs_`, `sinh`, `cosh`, `tanh`, `asin`, `atan`,
  `Add`, `Mul`, `Pow`, `Symbol(name, **assumptions)`, `Eq`, `custom_fun`,
  `Integral`, `Sum`, `Product`, `Limit`, `Order`; constants `neg_oo`, `nan`
  added next to `pi`/`E`/`I`/`oo`. Functions use the operand's `Context` (or the
  default one) and go straight to the arena — no parsing.
* **`Expr`**: the introspection surface above, plus `__float__`, `__complex__`,
  `__int__`, `__abs__` and `limit_dir`. `to_sympy(expand_parallel=True)` imports
  `zym.sympy_bridge` lazily.
* **`Matrix`**: context inference from the first entry (enables matrices of an
  isolated `Context`), 0×0 / column / `(rows, cols, flat)` constructors,
  negative indexing, transpose and operators, `simplify`/`subs`/`applyfunc`,
  and `eigenvals()`:
  1. square check, `0×0 → {}`, `1×1 → {entry: 1}`;
  2. a fresh internal `lambda`, `lambda_1`, … not present in the matrix;
  3. `SymMatrix::charpoly` → `factor_expr` → `(factor, multiplicity)` walk;
  4. `solve_expr` per factor, with derivative-at-zero coefficient extraction and
     the closed-form quadratic `(-b ± √(b²−4ac)) / (2a)` for symbolic factors;
  5. degree ≥ 5 → `NotImplementedError` with the exact message above;
  6. `base_big` delta **0** and `scratch_nodes == 0` over repeated calls
     (asserted in `test_eigenvals_zero_big_leak`).
* **`Context`**: `symbol_with_bits` factored out so `Symbol(**assumptions)` and
  `Context.symbol` share the assumption-closure path.

## 5. `zym.sympy_compat` surface

`Symbol`, `symbols` (space/comma lists, `"R1:5"`, `"x0:3"`, `"a:d"`,
`"y1:7:2"`, `seq=True`, trailing comma, `cls=`), `S` (including `S(value)`),
`sympify`, `Integer`, `Rational`, `Float`, `Add`, `Mul`, `Pow`, `Eq`,
`Parallel`, `Function` (subclasses raise `NotImplementedError`), constants
`pi`/`E`/`I`/`oo`/`neg_oo`/`nan`, all elementary functions, `simplify`,
`simplify_fast`, `expand`, `cancel`, `factor`, `together`, `apart`, `collect`,
`trigsimp`, `fu`, `powsimp`, `powdenest`, `logcombine`, `expand_log`, `radsimp`,
`sqrtdenest`, `nsimplify`, `refine`, `fold_parallel`, `expand_parallel`,
`diff` (`(e, x)`, `(e, x, 2)`, `(e, x, 2, y)`, `(e, (x, 2))`), `integrate`
(including iterated limits), `limit` (default `dir='+'`), `series` (infers the
sole free symbol), `summation`, `solve`, `groebner`, `Sum`/`Integral`/
`Derivative`/`Limit` with `.doit()`, `Matrix`, `eye`, `zeros`, `ones`, `diag`,
`latex`, `sstr`, `pprint`, `init_printing`, `N`, and `lambdify`.

`lambdify` accepts a symbol or symbol tuple and one expression, a list/tuple, or
a `Matrix`; it caches one `CompiledProgram` per boolean array/ scalar signature,
splits NumPy arrays into fused per-point `vars` and Python scalars into per-sweep
`params`, supports `float64`/`complex128` arrays, all-scalar calls, complex
scalars, `out=` in-place writes, and raises `NotImplementedError` for custom
module dicts. Real arrays use `eval_into` directly and complex arrays with real
parameters use the fused interleaved `eval_complex_into` kernel (no re/im
deinterleave scratch); the SoA entry point is reserved for complex scalar
parameters.

## 6. Lazy bridge & comparators

* `to_sympy(obj, expand_parallel=True)` and `from_sympy(obj, ctx=None)` use an
  explicit post-order stack (no Python recursion), the O(1) leaf getters (no
  text re-parsing), convert arbitrary-precision integers exactly, and handle
  `Add`/`Mul`/`Pow` (with `Pow(…, 1/2)` restored as `sqrt`), all built-ins,
  constants, `Eq`, `Integral`/`Limit`/`Sum`/`Product`/`Order`, custom
  `AppliedUndef` functions and matrices. `Parallel` becomes the exact rational
  impedance by default, or `sympy.Function("Parallel")(...)` so it round-trips
  back to a `Parallel` node.
* `verify_with_sympy(zym_expr, sympy_expr, *, n_samples=16, rtol=1e-11,
  atol=1e-12)` → `VerifyResult(equivalent, method, max_rel_err)`: Tier 1 imports
  the SymPy expression into an isolated `Context`, compares ASTs and cancels
  `expand_parallel(a − b)` with Zym's GCD; Tier 2 evaluates both sides on
  deterministic complex points off the real axis. Negative comparisons return
  `equivalent=False` instead of raising.
* `bench_vs_sympy(fn, *, name=None, repeats=3, verify=True)` →
  `BenchResult(name, zym_ms, sympy_ms, speedup, verified, verify_method)` with a
  formatted `__str__`; it times one workload written against both modules
  (median of `repeats` after warm-up) and verifies the returned expressions,
  matrices, tuples or arrays.

## 7. Verified against SymPy

* `test_eigenvals_matches_sympy`: symbolic 2×2 `[[a, b], [c, d]]` eigenvalues
  match SymPy numerically at six random rational points (both roots); integer
  3×3 triangular / symmetric / defective matrices match `{value: multiplicity}`
  exactly (`{2: 2, 3: 1}`, `{1: 1, 3: 2}`, `{2: 3}`); 1×1 and 0×0 handled; the
  companion matrix of `x⁵ − x + 1` raises the specified `NotImplementedError`.
* `test_identical_calculus_script` / `test_identical_equation_matrix_script`
  execute the same expand/diff/integrate/solve/Eq/matrix script through
  `zym.sympy_compat` and real SymPy and compare with `verify_with_sympy`.
* `test_bidirectional_round_trip` covers a 50-digit integer, rationals, floats,
  symbols, trig/exp/log, `Abs`, `Eq`, custom functions, indefinite/definite
  `Integral`, `Limit` (`+`/`-`), `Sum`, `Product`, `Order`, constants
  (`pi`/`E`/`I`/`oo`/`-oo`/`nan`) and matrices.
* `test_lambdify_bode_100k_and_sweep_regression`: the fused 3-output complex
  `lambdify` matches SymPy+NumPy to **< 1e-13** relative over 100k points, and
  the pinned `SweepSession` matches the same reference while running in
  0.311 ms (min) / 0.362 ms (median).

## 8. Benchmarks (`bench_vs_sympy`, median of 3, verified)

Medians of five `bench_vs_sympy` trials (three timed repeats each, one warm-up;
ranges across the trials in brackets):

| workload | Zym | SymPy | speedup | verification |
|----------|-----|-------|---------|--------------|
| `lambdify` fused 3-output 100k complex Bode sweep | **2.431 ms** [1.73–2.84] | 5.920 ms [5.17–6.62] | **2.41×** [2.32–3.44] | numeric (arrays) |
| transfer-function `expand`+`diff`+`cancel` | **0.417 ms** [0.35–0.55] | 5.149 ms [4.25–6.77] | **12.34×** [12.21–13.41] | exact |
| 3×3 symbolic `eigenvals()` + `inv()` | **0.412 ms** [0.30–0.43] | 2.017 ms [1.89–2.13] | **5.18×** [4.72–6.64] | numeric |

`SweepSession.run_params`, 100k complex points, 3 outputs (20 runs):
**min 0.311 ms, median 0.362 ms** — the Phase 6C.2 ~0.335 ms figure is retained
within run-to-run noise, confirming the Python package adds no overhead to the
native class.

## 9. Gate status

| gate | command | result |
|------|---------|--------|
| format | `cargo fmt --all --check` | **PASS** |
| workspace check | `cargo check --workspace --all-targets` | **PASS, 0 warnings** |
| tests (debug) | `cargo test --workspace` | **PASS** (exit 0; incl. 7 `zym-py` unit tests) |
| tests (release) | `cargo test --workspace --release` | **PASS** (exit 0) |
| 9-crate wasm gate | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus -p zym-groebner -p zym-syntax --no-default-features` | **PASS, 0 warnings** |
| zero-allocation bench | `cargo bench --bench p0_arena_intern` | **PASS** (counting allocator armed) |
| Maturin wheel | `maturin build --release` (`python-source = "python"`, `module-name = "zym._zym"`) | **PASS** |
| pytest (dev tree) | `cargo build --features extension-module`, copy `lib_zym.so` into `python/zym/` (gitignored), `pytest crates/zym-py/tests` | **65 passed** (41 existing unchanged + 24 new) |
| pytest (wheel) | install the built wheel into a clean `--target`, run the same suite | **65 passed** |
| lazy import | subprocess `import zym; import zym.sympy_compat` then `"sympy" not in sys.modules` | **PASS** |

## 10. Design notes & limitations

* Matrices infer their `Context` from the first expression entry; the default
  context is used for plain numeric literals. This is what lets
  `verify_with_sympy` import into an isolated context.
* `Matrix.eigenvals()` solves factors through `zym-rules::solve`, with a
  closed-form linear/quadratic fallback for symbolic coefficients. An
  irreducible symbolic cubic/quartic that the engine cannot solve is reported as
  a `ValueError`; irreducible degree ≥ 5 raises the specified
  `NotImplementedError`. Numeric cubics/quartics are solved by `solve_expr`.
* `to_sympy` maps `Fun(Sqrt, x)` to `sympy.sqrt(x)`, which SymPy canonicalises to
  `Pow(x, 1/2)`; `from_sympy` maps `Pow(…, 1/2)` back to `sqrt`, so square roots
  round-trip structurally.
* `sympy.zoo` (complex infinity) has no `zym-core` counterpart and is not
  supported; `EulerGamma`/`Catalan`/`GoldenRatio` convert zym→SymPy but are not
  re-imported (the module exposes the six constants required by the task).
* `evalf(subs=None)` evaluates ground expressions in `f64` through the fused
  complex kernel and returns a Python `float`/`complex`; when free symbols
  remain it returns the (optionally substituted) expression, matching SymPy.
* `Expr.func` resolves constructors from `zym.sympy_compat` (`Add`, `Mul`,
  `Pow`, `Symbol`, numbers, `sin`…, `Parallel`, `Eq`, `Function(name)`), so
  `e.func(*e.args) == e` holds for composite nodes; constants return a bound
  `_const_from_id` partial.
