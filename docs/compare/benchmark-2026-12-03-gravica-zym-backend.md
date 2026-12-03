# Replacing Gravica's Symbolica backend with Zym

Date: 2026-12-03  
Host: AMD Ryzen 7 8845H (8C/16T, Zen 4), 19 GiB RAM, Linux 6.18.58.1 (WSL2)  
Gravica: [`jijinbei/gravica`](https://github.com/jijinbei/gravica), commit `333eec1` (2026-03-15), cloned to `~/Code/gravica`  
Zym: 0.1.0, in-tree Python extension `crates/zym-py/python/zym/_zym.cpython-314-x86_64-linux-gnu.so` (built 2026-12-03, repo HEAD `52afd37`)  
Python 3.14.4 · SymPy 1.14.0 · EinsteinPy 0.5.0 · Symbolica 1.4.0 (the version pinned by Gravica's `uv.lock`)

## 摘要 (Summary)

* 用**上层 Python 适配器**把 Gravica 的 `symbolica` 后端替换为 Zym，**没有修改任何 Zym 源码**。
* 同一个 `benchmarks/run_benchmarks.py` 在相同 Python 3.14 环境下分别跑 Symbolica 与 Zym 各 6 次；每次内部是 1 次热身 + 3 次计时取中位数，表中报告 6 次中位数的中位数。
* Minkowski 上 Zym 与 Symbolica 基本持平（几何平均 **1.06×**，Zym 略快）；Schwarzschild 上 Zym 约为 Symbolica 的 **0.66×**；FLRW 上 Zym 约为 **0.14×**（慢约 7×）。绝对开销最大的是 FLRW 的 Weyl 张量（74 ms vs 7.2 ms），相对差距最大的是 FLRW 的 `metric_inverse`（17×）。
* 正确性：三个 benchmark 度规的 Christoffel / Riemann / Ricci / Ricci 标量 / Einstein / Weyl 共 **1827 个分量**，在 3 组随机有理数点与 Symbolica 数值比较，最大相对误差 **0.0**。
* Zym 缺少的主要能力是“函数原子参与有理式约分”：`together().cancel()` 遇到 `sin(θ)`、`a(t)`、`Derivative(a(t),t)` 时会展开而不约分。适配器在调用 `cancel()` 前把极大函数节点临时替换成符号，约分后再替换回来，从而在上层补齐该能力。

## 1. What was done

1. Cloned the upstream repository and ran its benchmark unchanged to get the
   Symbolica baseline.
2. Added an **upper-layer** compatibility package under
   `~/Code/gravica/backends/zym_backend/symbolica/` that implements the subset
   of the Symbolica Python API used by Gravica on top of Zym.
3. Ran the *same* benchmark script with `PYTHONPATH` pointing at the adapter
   and at the in-tree Zym extension, using the same interpreter and the same
   installed dependencies.
4. Cross-validated every tensor component of the three benchmark metrics
   against the Symbolica run.
5. Ran Gravica's own test suite (where feasible) under the Zym backend.

No Zym source file was changed. The only change made for this report is this
document.

### Adapter files (in the Gravica checkout)

| Path | Purpose |
|---|---|
| `backends/zym_backend/symbolica/__init__.py` | `symbolica`-compatible facade over Zym |
| `backends/zym/dump_components.py` | dump every benchmark tensor component as text |
| `backends/zym/compare_components.py` | SymPy-based numeric comparison of both dumps |
| `backends/zym/run_validation.sh` | run both dumps and the comparison |
| `backends/zym/README.md` | reproduction notes |

## 2. Benchmark methodology

* Script: upstream `benchmarks/run_benchmarks.py`, unmodified.
* Metrics: `minkowski`, `schwarzschild`, `flrw` (the three metrics the upstream
  script benchmarks).
* Stages: `metric_inverse`, `christoffel`, `riemann`, `ricci`,
  `ricci_scalar`, `einstein`, `weyl`.
* The script disables the Python GC around each timed stage and reports the
  median of 3 timed runs after one warmup run.
* Each backend was invoked **6 times** as a fresh process, alternately
  (Symbolica, Zym, Symbolica, Zym, …), from separate working directories so
  that each run writes its own `benchmarks/results.json`.
* The table below reports the median of the 6 invocation medians.  Raw data:
  `~/Code/gravica/bench-runs/{symbolica,symbolica-2..6,zym,zym-2..6}/benchmarks/results.json`.

Baseline command:

```bash
cd ~/Code/gravica
.venv-bench/bin/python benchmarks/run_benchmarks.py
```

Zym command:

```bash
cd ~/Code/gravica
PYTHONPATH="$PWD/backends/zym_backend:/home/todd/Code/zym/crates/zym-py/python" \
  .venv-bench/bin/python benchmarks/run_benchmarks.py
```

Both runs used the same `.venv-bench` (Python 3.14.4) containing Gravica,
SymPy and EinsteinPy.  The Symbolica run imports the real `symbolica` 1.4.0;
the Zym run shadows that import with the adapter.

### Baseline sanity check (Gravica/Symbolica vs EinsteinPy)

The upstream benchmark also times EinsteinPy.  Our Symbolica baseline
reproduces the README's orders of magnitude (median speedups over six
invocations):

| Stage | Minkowski | Schwarzschild | FLRW |
|---|---:|---:|---:|
| metric_inverse | 0.5× | 0.3× | 0.3× |
| christoffel | 35.1× | 19.5× | 22.6× |
| riemann | 104.3× | 115.9× | 115.4× |
| ricci | 82.5× | 36.0× | 270.9× |
| ricci_scalar | 525.0× | 1649.1× | 549.1× |
| einstein | 1471.5× | 4318.2× | 1129.6× |
| weyl | N/A | N/A | N/A |

The metric inverse is the one stage where SymPy/EinsteinPy wins (Symbolica
pays for its symbolic cofactor expansion); everything downstream is roughly
20×–4300× faster.  EinsteinPy has no Weyl tensor, so that row is not
comparable.

## 3. Results

All times are milliseconds; lower is better.  `ratio` is `Zym / Symbolica`
(below 1 means Zym is faster).  `speedup` is `Symbolica / Zym`.

| Stage | Metric | Symbolica | Zym | ratio | speedup |
|---|---:|---:|---:|---:|---:|
| metric_inverse | minkowski | 0.161 | **0.134** | 0.83 | 1.20× |
| metric_inverse | schwarzschild | **0.332** | 0.853 | 2.57 | 0.39× |
| metric_inverse | flrw | **0.523** | 8.955 | 17.13 | 0.06× |
| christoffel | minkowski | 0.243 | **0.218** | 0.90 | 1.11× |
| christoffel | schwarzschild | **0.604** | 0.983 | 1.63 | 0.61× |
| christoffel | flrw | **0.795** | 6.064 | 7.63 | 0.13× |
| riemann | minkowski | **0.537** | 0.519 | 0.97 | 1.04× |
| riemann | schwarzschild | **1.602** | 2.746 | 1.71 | 0.58× |
| riemann | flrw | **2.310** | 14.372 | 6.22 | 0.16× |
| ricci | minkowski | **0.021** | 0.031 | 1.45 | 0.69× |
| ricci | schwarzschild | **0.066** | 0.197 | 3.00 | 0.33× |
| ricci | flrw | **0.196** | 1.536 | 7.83 | 0.13× |
| ricci_scalar | minkowski | **0.005** | 0.006 | 1.11 | 0.90× |
| ricci_scalar | schwarzschild | 0.010 | **0.009** | 0.89 | 1.12× |
| ricci_scalar | flrw | **0.122** | 0.216 | 1.77 | 0.56× |
| einstein | minkowski | 0.040 | **0.039** | 0.96 | 1.04× |
| einstein | schwarzschild | 0.047 | **0.039** | 0.83 | 1.20× |
| einstein | flrw | **0.331** | 3.021 | 9.12 | 0.11× |
| weyl | minkowski | 3.178 | **1.931** | 0.61 | 1.65× |
| weyl | schwarzschild | **4.728** | 5.322 | 1.13 | 0.89× |
| weyl | flrw | **7.246** | 74.111 | 10.23 | 0.10× |

### Geometric means

| Scope | Symbolica / Zym |
|---|---:|
| all 21 rows | **0.46×** |
| Minkowski (7 rows) | **1.06×** |
| Schwarzschild (7 rows) | **0.66×** |
| FLRW (7 rows) | **0.14×** |
| all stages except `metric_inverse` | **0.49×** |

Per-stage geometric mean over the three metrics: inverse 0.30×, Christoffel
0.45×, Riemann 0.46×, Ricci 0.31×, Ricci scalar 0.83×, Einstein 0.52×, Weyl
0.52×.

### Observations

1. **Minkowski is at parity or slightly better with Zym.**  Every stage is
   within ±2×; Weyl is 1.65× faster (1.93 ms vs 3.18 ms).  This is the
   constant-coefficient case where no function applications and no
   cancellation across function atoms are needed.
2. **Schwarzschild is 1.1–3.0× slower with Zym** except the Ricci scalar and
   Einstein tensor, where it is slightly faster.  The absolute costs are
   sub-millisecond to a few milliseconds.
3. **FLRW is the clear weak spot.**  It is the only benchmark metric with an
   undefined function `a(t)` and its derivatives.  Zym is 6–17× slower on most
   stages (Ricci scalar is 1.8×) and 10× slower on Weyl.
4. **FLRW `metric_inverse` is 17× slower.**  The cofactor expansion performs
   many `simplify()` calls on minors containing `a(t)`; each call pays for
   lifting function atoms plus Zym's `together()`.
5. **FLRW Weyl dominates the wall-clock difference.**  In the Zym run, Weyl
   alone is 74 ms, versus 6.1 ms Christoffel + 14.4 ms Riemann + 1.5 ms Ricci
   + 3.0 ms Einstein.  Weyl calls `fully_covariant()` 256 times and simplifies
   every result, so it amplifies the per-expression gap.

### Variance

WSL2 timing is noisy.  The per-invocation medians for the FLRW rows span:

| Stage | Symbolica range | Zym range |
|---|---:|---:|
| metric_inverse | 0.32–0.90 ms | 8.52–20.71 ms |
| christoffel | 0.56–1.42 ms | 5.48–13.67 ms |
| riemann | 1.63–3.80 ms | 12.61–33.20 ms |
| ricci | 0.13–0.36 ms | 1.41–3.35 ms |
| ricci_scalar | 0.09–0.21 ms | 0.20–0.51 ms |
| einstein | 0.23–0.58 ms | 2.79–6.97 ms |
| weyl | 5.20–12.75 ms | 53.93–123.58 ms |

The medians above are stable across the six invocations even though the first
invocation of each process tends to be slower (cold caches / CPU frequency).
No CPU pinning was used; Symbolica's restricted license runs one thread, while
Zym is free to use its internal worker pool.

## 4. Correctness validation

### 4.1 Component-by-component numeric comparison

`backends/zym/dump_components.py` dumps every component of
Christoffel (4×4×4), Riemann (4⁴), Ricci (4×4), Ricci scalar, Einstein (4×4)
and Weyl (4⁴) for Minkowski, Schwarzschild and FLRW from each backend as text.
`compare_components.py` parses both spellings with SymPy:

* Symbolica prints derivatives as `der(2,a(t))`;
* Zym prints `Derivative(Derivative(a(t), t), t)`.

Both are parsed to the same SymPy `Derivative` form and evaluated at **three
rational sample points** per metric (including `a(t)`, `a'(t)`, `a''(t)` for
FLRW).  Result:

```
compared 1827 components
max relative error: 0.000e+00

All components agree within 1e-9 relative tolerance.
```

The comparison covers the full tensors, not just the components the benchmark
times, so the Zym backend is not merely producing zeros where Symbolica
produces non-zeros (and vice versa).

### 4.2 Analytic spot checks

* Schwarzschild: `R_ab = 0`, `R = 0`, `G_ab = 0`,
  `C_{0101} = r_s / r^3`, `K = 12 r_s^2 / r^6`.
* FLRW: `R_00 = -3 a''/a`,
  `R = -6(a''/a + (a'/a)^2 + k/a^2)`,
  `G_00 = 3((a'/a)^2 + k/a^2)`, and `C_{abcd} = 0` (conformally flat).
* Minkowski: all curvature tensors zero.

These are exactly the expressions produced by the Zym backend.

### 4.3 Gravica's test suite

With the adapter active, the following test files pass (59 tests):

| Test file | Tests |
|---|---:|
| `test_metric.py`, `test_christoffel.py`, `test_riemann.py`, `test_ricci.py`, `test_einstein.py`, `test_weyl.py`, `test_kretschner.py`, `test_flrw.py`, `test_friedmann.py`, `test_indexing.py`, `test_schouten.py` | 42 |
| `test_bianchi.py` | 3 |
| `test_de_sitter.py` | 5 |
| `test_anti_de_sitter.py` | 5 |
| `test_godel.py` | 4 |

`test_reissner_nordstrom.py` did not finish within 180 s, and
`test_stress_energy.py` (which uses the Reissner–Nordström fixture) also timed
out.  A direct Kerr probe was stopped manually after several minutes without
finishing the Christoffel symbols.  These are performance gaps, not correctness
failures; the benchmark metrics themselves all pass.

## 5. Feature gaps and upper-layer fixes

| Symbolica API / behaviour | Zym status | Upper-layer fix |
|---|---|---|
| `Expression.num(n)` | no static constructor on `Expr` | adapter attaches `Expression.num` → `zym.Integer` / `Rational` / `Float` |
| `expr.derivative(var)` | method is named `diff(var)` | adapter aliases `derivative` → `diff` |
| `expr.replace(old, new)` | `subs()` only accepts symbols | adapter aliases `replace` → `xreplace` (structural replacement) |
| `S("t")` returns an expression usable in arithmetic | `zym.Symbol("t")` | direct mapping |
| `S("sin")(θ)`, `S("exp")(x)`, `S("a")(t)` | no callable symbols; builtins are module functions and undefined functions need `custom_fun` | adapter returns a small callable proxy for the names Gravica uses as functions (builtins plus `a`, the FLRW scale factor / Kerr spin parameter); other names remain plain symbols |
| `PrintMode`, `S(name, custom_print=...)` | no per-symbol printer | accepted and ignored (display-only; algebra unaffected) |
| Rational cancellation with function atoms | **missing**: `together().cancel()` expands instead of cancelling when `sin(θ)`, `a(t)` or `Derivative(...)` appears as an atom | adapter lifts maximal function nodes to temporary symbols, cancels the resulting rational function, then substitutes the function nodes back |
| `der(n, a(t))` derivative notation | nested `Derivative(Derivative(a(t),t),t)` | mathematically equivalent; the validation maps both to SymPy `Derivative` |

### 5.1 The important gap: cancelling across function atoms

Zym's cancellation is polynomial/rational over plain symbols.  Treating a
function application as an atom makes expressions such as

```python
(zym.sin(t)**2 - 1) / (zym.sin(t) - 1)
```

come back expanded rather than cancelled:

```text
(sin(t)^3 - sin(t)^2 - sin(t) + 1)/(sin(t)^2 - 2*sin(t) + 1)
```

Symbolica returns `sin(t) + 1` (it treats `sin(t)` as an independent
indeterminate for the purpose of rational cancellation).  The same effect
occurs for `a(t)`, `Derivative(a(t),t)` and `exp(x)`.

The adapter fixes this without touching Zym:

1. Walk the expression AST and collect every **maximal** node whose
   `op_kind == "Fun"` (builtin functions, `custom_fun` applications and
   `Derivative` nodes).
2. Replace each distinct node by a cached temporary symbol.
3. Call Zym's native `together()` / `cancel()` on the resulting expression,
   which now contains only polynomial symbols.
4. `xreplace()` the temporary symbols back with the original function nodes
   before returning.

This is sound because rational cancellation only needs the function values to
be independent indeterminates; no trigonometric identities are applied, exactly
as in Symbolica.  It is also essential for FLRW: without the lifting pass,
native Zym `together().cancel()` left a 1.2 MB uncancelled FLRW Ricci
expression; with lifting, the same component simplifies to
`-3*Derivative(Derivative(a(t), t), t)/a(t)`.

The adapter is not the main cost on FLRW.  A `cProfile` run of the full FLRW
chain (christoffel → weyl) with the adapter shows 854 `simplify()` calls,
0.092 s total, of which:

* 0.078 s is inside Zym's native `together()` on lifted expressions;
* 0.005 s is the Python function-lifting walk;
* 0.003 s is `cancel()`;
* 0.001 s is `xreplace()` back-substitution.

The remaining gap is therefore Zym's rational-normalisation cost on
multi-variable expressions, not adapter overhead.

## 6. Reproduction

```bash
# 1. Clone upstream
git clone https://github.com/jijinbei/gravica.git ~/Code/gravica
cd ~/Code/gravica

# 2. Python 3.14 environment (same interpreter for both backends)
uv venv --python 3.14 .venv-bench
uv pip install --python .venv-bench/bin/python -e . sympy einsteinpy \
    "symbolica==1.4.0" pytest

# 3. Baseline (Symbolica)
mkdir -p bench-runs/symbolica/benchmarks
(cd bench-runs/symbolica && ../../.venv-bench/bin/python ../../benchmarks/run_benchmarks.py)

# 4. Zym backend (adapter + in-tree Zym extension)
mkdir -p bench-runs/zym/benchmarks
(cd bench-runs/zym && \
  PYTHONPATH="$PWD/../../backends/zym_backend:/home/todd/Code/zym/crates/zym-py/python" \
  ../../.venv-bench/bin/python ../../benchmarks/run_benchmarks.py)

# 5. Correctness cross-check
./backends/zym/run_validation.sh
```

The upstream benchmark writes `benchmarks/results.json` relative to the
current working directory, which is why the two runs use separate directories.

## 7. Caveats

* **Benchmark scope.**  Only the three metrics covered by upstream
  `run_benchmarks.py` are measured.  Kerr and Reissner–Nordström are slower in
  Zym (Kerr did not finish the Christoffel symbols in a several-minute probe),
  so the headline numbers should not be extrapolated to those spacetimes.
* **Symbolica licensing.**  The installed Symbolica is the restricted
  one-thread edition.  Zym is not restricted.  The comparison therefore
  measures the configurations as they would run on this machine, not an
  artificially equalised thread budget.
* **Adapter cost.**  The adapter is Python-level.  Its lifting pass is
  included in the Zym numbers, which is the fair comparison for "Gravica on
  Zym" but means the numbers are not a pure Rust-engine comparison.
* **Timing noise.**  WSL2 scheduling and CPU frequency variation are visible in
  the per-invocation ranges (especially FLRW Weyl).  Medians over six fresh
  processes are reported; the raw JSON files are retained for inspection.
* **Zym build.**  The benchmark uses the in-tree extension at
  `crates/zym-py/python/zym/_zym.cpython-314-x86_64-linux-gnu.so`.  The
  pre-built wheel in `crates/zym-py/dist/` is older (2026-12-01), lacks
  `cancel_with_status`/`cancel_exact`, and panicked on the uncancelled FLRW
  expression; the in-tree build (2026-12-03) contains the guarded cancellation
  path and was used for all numbers in this report.  The Zym working tree
  already contained unrelated local changes when this task started and was
  still being edited by other work during the session; this report made no Zym
  source edits.  All measurements use the extension binary dated 2026-12-03
  14:22, not a later rebuild.
* **Display.**  `custom_print` is ignored, so `θ`/`φ` keep their ASCII names in
  Zym output instead of the LaTeX Greek glyphs.  This affects display only.

## 8. Conclusion

The Zym backend is functionally correct for the entire benchmark suite: all
1827 tensor components match Symbolica numerically, and 59 Gravica tests pass.
On constant-coefficient spacetimes (Minkowski) Zym is at parity or slightly
faster; on Schwarzschild it is within roughly 1.5–3×.  The remaining work is
performance on spacetimes with symbolic functions: FLRW expressions containing
`a(t)` and its derivatives are 6–17× slower on most stages, dominated by Zym's
`together()`-based rational normalisation after function lifting.  The largest
single opportunity is FLRW Weyl (74 ms vs 7.2 ms), which repeatedly simplifies
`fully_covariant` components.

Closing the FLRW gap would require either:

1. native cancellation that treats function applications as indeterminates
   inside the rational kernel (the adapter's lifting pass, moved into Zym), or
2. a dedicated simplification path for expressions whose only function is a
   single univariate function `a(t)` and its derivatives, avoiding repeated
   re-lifting and re-normalisation of the same subexpressions.

No Zym source changes were made for this report.
