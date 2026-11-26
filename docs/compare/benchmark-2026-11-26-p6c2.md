# Phase 6C.2 — Zero-copy Python bindings (`crates/zym-py`)

- **Report date:** 2026-11-26
- **Host:** AMD Ryzen 7 8845H (8 cores / 16 threads), WSL2 Linux 6.18.58.1
- **Toolchain (verified on this host):** CPython **3.14.4**, `pyo3` **0.29.3** (cached in the registry), `maturin` **1.16.0**, `pytest` **9.2.0**, `numpy` **2.5.5** (venv; 2.3.5 system), `sympy` **1.14.0**, `rustc`/`cargo` **1.100.0**, `libpython3.14-dev` present (required to link the non-`extension-module` test binaries)
- **Scope:** new `crates/zym-py/` plus its workspace registration (`Cargo.toml`, `Cargo.lock`) and a README crate-table row. `crates/zym-core/`, `zym-jit/`, `zym-rules/`, `zym-syntax/`, `zym-calculus/`, `zym-groebner/` and `zym-linalg/` are **untouched**.

---

## 1. `extension-module` isolation (the link-safety invariant)

```toml
# crates/zym-py/Cargo.toml
[lib]
name = "zym"
crate-type = ["cdylib", "rlib"]

[features]
default = []
extension-module = ["pyo3/extension-module"]
```

```toml
# crates/zym-py/pyproject.toml
[tool.maturin]
features = ["extension-module"]
```

`extension-module` is enabled **only** by maturin. Consequently
`cargo test --workspace` (default features) links `libpython3.14.so` and runs the
crate's unit tests, while `cargo check --target wasm32-unknown-unknown …` never
sees `zym-py` at all: the 9-crate gate command is unchanged and does **not**
include `-p zym-py`.

---

## 2. Python API surface

| area | API |
|---|---|
| contexts | `zym.Context()` (`with`-able, isolated arena), default process-wide context, `ctx.symbols`, `ctx.symbol`, `ctx.parse`, `ctx.parse_latex`, `ctx.import_expr`, `ctx.stats()`, `with ctx.assuming(positive=True, …)` |
| expressions | `+ - * / **`, unary `-`/`+`, `==`/`!=` (hash-consed structural, numbers coerced), `__hash__` (`NodeMeta::hash64`), `__str__`/`__repr__`, `_repr_latex_` |
| numbers | Python `int` of any size (`10**40+7` exact), `float`, `fractions.Fraction`, `zym.Rational`, `zym.Float`, `zym.Integer` |
| syntax | `zym.parse(text, circuit=, implicit_mul=)`, `zym.parse_latex(text, split_multichar_vars=)`, `expr.to_infix(circuit=, canonical=)`, `expr.to_latex(canonical=)` |
| algebra | `simplify`, `simplify_fast`, `zym.simplify_batch`, `expand`, `cancel`, `factor`, `apart`, `together`, `collect`, `trigsimp`, `fu`, `powsimp`, `powdenest`, `logcombine`, `expand_log`, `radsimp`, `sqrtdenest`, `nsimplify`, `subs`, `refine` |
| circuits | `zym.parallel(*a)` / `expr.parallel(other)`, `fold_parallel`, `expand_parallel(cancel=)`, `||`/`\parallel` parsing and printing |
| calculus | `diff(var, order=)`, `series(var, x0=, order=)`, `limit(var, x0, dir=)`, `integrate(var, lo=, hi=)`, `summation(var, lo, hi)`, `solve(var)` |
| algebra systems | `zym.groebner(polys, vars, order=, mod_p=)`, `zym.solve_system(polys, vars)` |
| matrices | `zym.Matrix` (`det`, `rref`, `solve`, `inv`, `charpoly`, `to_latex`, `_repr_latex_`), `zym.IntMatrix` (`det`, `hnf`, `snf`, `lll`) |
| numerics | `zym.compile(outputs, vars, params=None)` → `CompiledProgram`; `eval_into`, `eval_complex_into`, `eval_complex_soa_into(params_im=)`, `eval`, `eval_complex`, `bind_real`, `bind_complex`, `bind_complex_soa`, `emit_wgsl(precision=)`; `SweepSession.run_params`, `close`, `with`-able |

`zym.compile` calls **`zym_jit::compile_multi(arena, &outputs, &var_syms,
&param_syms)`** (Phase 6C.1), so one fused programme serves all outputs and a
parameter sweep never recompiles. `CompiledProgram` / `SweepSession` hold only
`Arc<FlatProgram>` — no `Arena`, no `RwLock<Arena>`.

A self-checking end-to-end tour lives in
[`examples/zym_python_demo.py`](../../examples/zym_python_demo.py) (symbols →
LaTeX → circuit folding → calculus → fused compile → real/`complex128`/SoA
zero-copy eval → pinned sweep → aliasing guards → timings); `python
examples/zym_python_demo.py` runs green.

---

## 3. Byte-range validator (`src/buffer_check.rs`)

Every `*_into` call, every `bind_*` and every `run_params` goes through the same
rules:

1. **Byte range** `[start, start + len)` with `checked_add` overflow detection.
2. **Alignment**: non-empty buffers must be 8-byte aligned; empty (`N == 0`)
   buffers never reach `slice::from_raw_parts` and skip the check.
3. **Format/itemsize**: `"d"`/8 for `f64`, `"Zd"`/16 for `complex128`.
4. **Contiguity**: C-contiguous only (strided and Fortran-order views rejected).
5. **Writability**: outputs must not be read-only.
6. **Shape**: inputs `(N,)`; outputs `(N,)` for `K == 1` or `(K, N)` with
   `K == n_outputs`; a list of `K` separate `(N,)` planes is also accepted.
7. **Disjointness**: two non-empty ranges overlap iff
   `a_start < b_end && b_start < a_end`. Checked **output × input** and
   **output × output** (SoA `out_re`/`out_im`). Read-only inputs may alias
   (`[x, x]` succeeds).

Rust unit tests (`cargo test -p zym-py`, 7 tests) pin the exact boundary
behaviour: `[0,16)` vs `[8,24)` rejected, `[0,16)` vs `[16,32)` allowed,
identical and one-element overlaps rejected, zero-length ranges ignored,
unaligned addresses rejected, overflow rejected, format/itemsize/contiguity/
read-only/shape combinations rejected.

### GIL and `SweepSession` discipline

* `py.detach(…)` around every batch evaluation, `simplify_batch`, Gröbner basis
  and heavy rewrite. The detached closure owns an `Arc<CtxState>` (symbolic) or a
  plain-pointer `Send` snapshot (numeric) and takes the arena lock inside.
* `run_params(&mut self, py, …)` / `close(&mut self, py)` take `&mut self`, so a
  concurrent call from another Python thread is rejected by PyO3's borrow flag
  instead of racing; the class is `#[pyclass(unsendable)]`.
* `close()` drains the pinned `Py_buffer` views and calls `release(py)` with the
  GIL held.
* `run_params` copies `params` into a `SmallVec<[f64; 32]>` **before** releasing
  the GIL — a caller may pass `out[:n_params]` itself.

---

## 4. pytest results — `pytest crates/zym-py/tests/` (release extension)

**41 passed, 0 failed** (`maturin develop --release`; CPython 3.14.4).

| file | coverage |
|---|---|
| `test_symbolic.py` (13) | operators/coercion (incl. `Fraction`, `10**40`), structural equality + hashing, infix/LaTeX round-trip, every simplifier, substitution, calculus, Gröbner + `solve_system`, matrices (det/rref/solve/inv/charpoly/to_latex, HNF/SNF/LLL), context isolation, assumptions, public API surface, zero-leak accounting |
| `test_circuit.py` (6) | `parallel`, `||`/`\parallel` round-trip, fold/expand with numeric equivalence through the kernels, `diff(Parallel)` vs closed form, full RLC workflow (parse → fold → `_repr_latex_` → compile → 100k sweep < 1e-13), WGSL emission |
| `test_eval_safety.py` (18) | `buf[:-1]` vs `buf[1:]` (both directions), `buf` vs `buf`, `out_re` vs `out_im` one-element overlap, overlapping 2-D rows, unaligned `memoryview(bytearray(100))[1:81].cast('d')`, read-only output, `buf[::2]`, Fortran-order `(2,n)`, `float32`/`int64`/`complex128` mismatch, shape/params/points mismatches, `N == 0` no-ops, `[x, x]` success, session bind-time rejection, closed-session `ValueError`, `params` aliasing the output buffer, 1000 in-place updates ≡ fresh `eval_complex_into` (bit-equal), SoA `params_im` |
| `test_eval_perf.py` (4) | real batch vs closed form, 100k `complex128` Bode vs NumPy (< 1e-13), AoS ≡ SoA bit-for-bit, printed benchmark |

Zero-leak check: 1000 iterations of `parse` + `simplify` + `fold_parallel` +
`integrate` + `to_latex` leave `base_big` delta **0** and `scratch_nodes` **0**.

---

## 5. Python benchmarks — 100k-point fused 3-output complex Bode sweep

`H = gm·R1·R2 / (R1 + R2 + s·C·R1·R2)`, outputs `[H, dH/dR1, dH/dC]`,
`vars=[s]`, `params=[R1, R2, C, gm]`, `complex128`, best of 5.

| metric | 16 threads (default) | `RAYON_NUM_THREADS=1` |
|---|---:|---:|
| `eval_complex_into` (fresh zero-copy call) | **0.486 ms** | 3.063 ms |
| `eval_complex` (allocating, NumPy out) | 1.186 ms | 5.260 ms |
| `SweepSession.run_params` (pinned buffers) | **0.335 ms** | 2.287 ms |
| NumPy closed form (1 output) | 1.692 ms | 1.558 ms |
| `zym.simplify_batch` 10k expressions | 5.32 ms (**1.88 M expr/s**) | 8.51 ms (1.18 M expr/s) |

The programme produces **three** outputs; per output the fused sweep costs
0.162 ms (16t) / 1.02 ms (1t) against NumPy's 1.69 ms for one output, i.e.
≈10× faster per output on 16 threads and ≈1.7× on a single thread. Pinning the
buffers (`SweepSession`) removes validation and buffer acquisition from the hot
path: **0.486 → 0.335 ms per sweep (1.45×)**. 1t → 16t scaling of the same
kernel is 6.3× (`eval_complex_into` 3.06 → 0.49 ms), confirming the Phase 6C.1
persistent spin pool is reached from Python with the GIL released.

---

## 6. Gates

| gate | command | status |
|---|---|---|
| format | `cargo fmt --all --check` | **PASS** |
| workspace check | `cargo check --workspace --all-targets` | **PASS, 0 warnings** |
| debug tests | `cargo test --workspace` | **PASS — 677 passed, 0 failed, 8 ignored** |
| release tests | `cargo test --workspace --release` | **PASS — 677 passed, 0 failed, 8 ignored** |
| wasm32 (9 crates, no `zym-py`) | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus -p zym-groebner -p zym-syntax --no-default-features` | **PASS, 0 warnings** |
| zero-allocation bench | `cargo bench --bench p0_arena_intern` | **PASS (exit 0, no assertion fired)** |
| Python suite | `pytest crates/zym-py/tests/` (release extension) | **PASS — 41 passed** |
| extension build | `maturin develop --release` (features from `pyproject.toml`) | **PASS** |

Phase 6C.1 left the workspace at 670 Rust tests; the 7 `buffer_check` unit tests
bring it to 677.
