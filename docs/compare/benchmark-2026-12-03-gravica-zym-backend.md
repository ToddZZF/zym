# Replacing Gravica's Symbolica backend with Zym

Date: 2026-12-03 (revision 2)  
Host: AMD Ryzen 7 8845H (8C/16T, Zen 4), 19 GiB RAM, Linux 6.18.58.1 (WSL2)  
Gravica: [`jijinbei/gravica`](https://github.com/jijinbei/gravica), commit `333eec1` (2026-03-15), cloned to `~/Code/gravica`  
Zym: 0.1.0, commit `b80fc4f` (includes the R1 opaque-atom rational engine, `f1fafd0`); cp314 wheel built from that tree at 2026-12-03 19:24  
Python 3.14.4 · SymPy 1.14.0 · EinsteinPy 0.5.0 · Symbolica 1.4.0 (the version pinned by Gravica's `uv.lock`)

> **Revision 2.** Revision 1 of this report used the pre-R1 Zym build and a
> Python lifting adapter; Zym was 6–17× slower than Symbolica on FLRW.  The
> R1 engine made function-atom cancellation native and much faster.  This
> revision rebuilds Zym from HEAD, updates the adapter to use the native path,
> and reruns the same benchmark.  Revision-1 numbers are retained in §3.4 for
> comparison.

## 摘要 (Summary)

* 用**上层 Python 适配器**把 Gravica 的 `symbolica` 后端替换为 Zym，**没有修改任何 Zym 源码**。
* 本次使用 Zym HEAD `b80fc4f`（包含 R1 opaque-atom 有理引擎）重新构建 wheel；同一个 `benchmarks/run_benchmarks.py` 在相同 Python 3.14 环境下分别跑 Symbolica 与 Zym 各 6 次。
* **Zym 现在整体更快**：21 个 stage/metric 组合的几何平均加速比为 **1.47×**（`Symbolica / Zym`）；Minkowski **2.04×**，Schwarzschild **1.47×**，FLRW **1.07×**。
* 只有 4 个组合略慢：FLRW `metric_inverse`（0.93×）、Schwarzschild `ricci`（0.84×）、FLRW `ricci_scalar`（0.60×）、FLRW `einstein`（0.88×），都是亚毫秒级 stage。
* 相比 revision 1，Zym 在 FLRW 上的绝对耗时从 **100.3 ms 降到 7.0 ms**（约 **14×**）；FLRW Weyl 从 **74.1 ms 降到 4.2 ms**（约 **17.7×**）。
* 正确性：三个 benchmark 度规共 **1827 个张量分量**在 3 组随机有理数点与 Symbolica 比较，最大相对误差 **0.0**；Gravica 全部 **77 个测试通过**（包括之前超时的 Kerr / Reissner–Nordström）。
* Zym 的 R1 引擎已原生支持函数原子（`sin(θ)`、`a(t)`、`Derivative(...)`）参与有理式约分；适配器检测到该能力后不再执行 Python lifting，只保留一个针对“分母中嵌套分式”的清理 pass。

## 1. What was done in revision 2

Revision 1 established the adapter and measured the pre-R1 engine.  Revision 2:

1. Built a fresh cp314 wheel from Zym HEAD `b80fc4f` (the tree was clean;
   the R1 engine commit is `f1fafd0`).
2. Updated the adapter to detect native opaque-atom cancellation and skip the
   Python lifting pass when it is available.
3. Added one remaining upper-layer workaround: the R1 factored-denominator
   engine can leave a fraction inside a denominator
   (`(l^2+r^2)/((r^2/l^2+1)*l^2)`); the adapter detects that shape and runs
   `rat_normal()` on the affected result.
4. Reran the same benchmark six times per backend with the same interpreter,
   and re-ran the 1827-component correctness check and the full Gravica test
   suite.

No Zym source file was changed.  The adapter lives in the Gravica checkout:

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
  `~/Code/gravica/bench-runs/r2c-{symbolica,zym}*/benchmarks/results.json`.

Baseline command:

```bash
cd ~/Code/gravica
.venv-bench/bin/python benchmarks/run_benchmarks.py
```

Zym command (optimized wheel installed in `.venv-bench`):

```bash
cd ~/Code/gravica
PYTHONPATH="$PWD/backends/zym_backend" \
  .venv-bench/bin/python benchmarks/run_benchmarks.py
```

Both runs used the same `.venv-bench` (Python 3.14.4) containing Gravica,
SymPy, EinsteinPy and the optimized Zym wheel.  The Symbolica run imports the
real `symbolica` 1.4.0; the Zym run shadows that import with the adapter.

### Baseline sanity check (Gravica/Symbolica vs EinsteinPy)

The upstream benchmark also times EinsteinPy.  Our Symbolica baseline
reproduces the README's orders of magnitude (median speedups over six
invocations):

| Stage | Minkowski | Schwarzschild | FLRW |
|---|---:|---:|---:|
| metric_inverse | 0.6× | 0.3× | 0.3× |
| christoffel | 27.3× | 18.9× | 20.6× |
| riemann | 85.2× | 132.3× | 118.7× |
| ricci | 76.1× | 36.7× | 260.3× |
| ricci_scalar | 542.4× | 1787.6× | 572.8× |
| einstein | 1211.1× | 4435.2× | 1024.0× |
| weyl | N/A | N/A | N/A |

The metric inverse is the one stage where SymPy/EinsteinPy wins (Symbolica
pays for its symbolic cofactor expansion); everything downstream is roughly
19×–4400× faster.  EinsteinPy has no Weyl tensor, so that row is not
comparable.

## 3. Results

All times are milliseconds; lower is better.  `ratio` is `Zym / Symbolica`
(below 1 means Zym is faster).  `speedup` is `Symbolica / Zym`.

| Stage | Metric | Symbolica | Zym | ratio | speedup |
|---|---:|---:|---:|---:|---:|
| metric_inverse | minkowski | 0.172 | **0.071** | 0.41 | 2.41× |
| metric_inverse | schwarzschild | 0.361 | **0.324** | 0.90 | 1.12× |
| metric_inverse | flrw | **0.406** | 0.437 | 1.08 | 0.93× |
| christoffel | minkowski | 0.259 | **0.113** | 0.44 | 2.29× |
| christoffel | schwarzschild | 0.601 | **0.372** | 0.62 | 1.62× |
| christoffel | flrw | 0.643 | **0.483** | 0.75 | 1.33× |
| riemann | minkowski | 0.540 | **0.264** | 0.49 | 2.05× |
| riemann | schwarzschild | 1.597 | **1.024** | 0.64 | 1.56× |
| riemann | flrw | 1.814 | **1.253** | 0.69 | 1.45× |
| ricci | minkowski | 0.021 | **0.013** | 0.61 | 1.63× |
| ricci | schwarzschild | **0.065** | 0.077 | 1.19 | 0.84× |
| ricci | flrw | 0.154 | **0.120** | 0.78 | 1.28× |
| ricci_scalar | minkowski | 0.005 | **0.004** | 0.79 | 1.26× |
| ricci_scalar | schwarzschild | 0.009 | **0.007** | 0.71 | 1.40× |
| ricci_scalar | flrw | **0.099** | 0.165 | 1.67 | 0.60× |
| einstein | minkowski | 0.046 | **0.020** | 0.43 | 2.35× |
| einstein | schwarzschild | 0.047 | **0.024** | 0.52 | 1.94× |
| einstein | flrw | **0.309** | 0.351 | 1.14 | 0.88× |
| weyl | minkowski | 3.391 | **1.278** | 0.38 | 2.65× |
| weyl | schwarzschild | 4.587 | **2.021** | 0.44 | 2.27× |
| weyl | flrw | 5.673 | **4.190** | 0.74 | 1.35× |

### Geometric means

| Scope | Symbolica / Zym |
|---|---:|
| all 21 rows | **1.47×** |
| Minkowski (7 rows) | **2.04×** |
| Schwarzschild (7 rows) | **1.47×** |
| FLRW (7 rows) | **1.07×** |
| all stages except `metric_inverse` | **1.50×** |

Per-stage geometric mean over the three metrics: inverse 1.36×, Christoffel
1.70×, Riemann 1.67×, Ricci 1.21×, Ricci scalar 1.02×, Einstein 1.59×, Weyl
2.01×.

### Observations

1. **Zym is faster in 17 of 21 rows.**  The four slower rows are all small,
   sub-millisecond stages: FLRW `metric_inverse` (0.93×), Schwarzschild
   `ricci` (0.84×), FLRW `ricci_scalar` (0.60×) and FLRW `einstein` (0.88×).
2. **The Weyl tensor is Zym's biggest win**: 2.65× on Minkowski, 2.27× on
   Schwarzschild and 1.35× on FLRW.  Weyl repeatedly calls
   `fully_covariant()` and simplifies every component, so it amplifies the
   per-expression advantage.
3. **Christoffel and Riemann are 1.3–2.3× faster with Zym** for every metric.
4. **FLRW is now at parity overall** (1.07× geomean).  In revision 1 it was
   0.14×; the R1 engine removed the function-atom and factored-denominator
   bottlenecks.  The remaining FLRW losses are the scalar and Einstein stages,
   which are dominated by a few `simplify()` calls rather than the bulk
   Christoffel/Riemann/Weyl work.
5. **The absolute FLRW chain is much shorter**: summing the seven stage
   medians gives 9.10 ms for Symbolica and 7.00 ms for Zym (1.30×).

### Variance

WSL2 timing is noisy.  Per-invocation medians span:

| Stage | Symbolica range | Zym range |
|---|---:|---:|
| metric_inverse | 0.37–0.68 ms | 0.43–0.55 ms |
| christoffel | 0.63–0.97 ms | 0.44–0.52 ms |
| riemann | 1.69–3.14 ms | 1.21–1.28 ms |
| ricci | 0.15–0.26 ms | 0.12–0.14 ms |
| ricci_scalar | 0.10–0.19 ms | 0.16–0.17 ms |
| einstein | 0.27–0.41 ms | 0.33–0.39 ms |
| weyl | 5.40–9.24 ms | 4.06–4.46 ms |

The medians are stable; the first invocation of each process tends to be
slower (cold caches / CPU frequency).  No CPU pinning was used; Symbolica's
restricted license runs one thread, while Zym is free to use its internal
worker pool.

### 3.4 Revision history (pre-R1 vs R1 engine)

Revision 1 used the pre-R1 in-tree build (`52afd37`, extension dated 14:22)
and the Python lifting adapter.  The R1 column is this report.

| FLRW stage | Rev 1 Zym (ms) | Rev 2 Zym (ms) | improvement |
|---|---:|---:|---:|
| metric_inverse | 8.955 | 0.437 | **20.5×** |
| christoffel | 6.064 | 0.483 | **12.6×** |
| riemann | 14.372 | 1.253 | **11.5×** |
| ricci | 1.536 | 0.120 | **12.8×** |
| ricci_scalar | 0.216 | 0.165 | 1.3× |
| einstein | 3.021 | 0.351 | **8.6×** |
| weyl | 74.111 | 4.190 | **17.7×** |
| **sum** | **100.27** | **7.00** | **14.3×** |

Zym-vs-Symbolica geomean speedups moved from **0.46×** (all rows) and
**0.14×** (FLRW) in revision 1 to **1.47×** and **1.07×** here.  The
improvement is larger than the R1 engine's standalone 854-call benchmark
(68×) because the full Gravica chain also spends time on differentiation,
loop overhead and the adapter's cleanup check.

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

With the optimized backend and the final adapter, **all 77 tests pass**:

```
77 passed in 0.74s
```

This includes `test_reissner_nordstrom.py`, `test_kerr.py` and
`test_stress_energy.py`, which timed out with the pre-R1 build.  The Kerr and
Reissner–Nordström speedups from the R1 engine (the optimization report cites
RN Christoffel 513 ms → 0.21 ms and Kerr inverse >90 s → 4.9 ms) are therefore
visible end-to-end in the test suite.

### 4.4 Native opaque atoms vs the old lifting adapter

The adapter probes native cancellation at import.  On this build it detects
that `(sin(t)^2-1)/(sin(t)-1)` cancels to `sin(t)+1`, so it leaves
`together()` untouched and only wraps `cancel()` for the nested-denominator
cleanup described in §5.2.  A single-process A/B on FLRW:

| Operation | Native opaque atoms | Forced Python lifting |
|---|---:|---:|
| FLRW metric inverse | **0.513 ms** | 0.661 ms |
| FLRW Christoffel 2nd kind | **0.335 ms** | 0.660 ms |
| Component strings | identical | identical |

The native path is both faster and simpler; the lifting code is retained only
as a compatibility fallback for pre-R1 Zym builds.

## 5. Feature gaps and upper-layer fixes

| Symbolica API / behaviour | Zym status | Upper-layer fix |
|---|---|---|
| `Expression.num(n)` | no static constructor on `Expr` | adapter attaches `Expression.num` → `zym.Integer` / `Rational` / `Float` |
| `expr.derivative(var)` | method is named `diff(var)` | adapter aliases `derivative` → `diff` |
| `expr.replace(old, new)` | `subs()` only accepts symbols | adapter aliases `replace` → `xreplace` (structural replacement); `_FunctionSymbol` proxies are unwrapped |
| `S("t")` returns an expression usable in arithmetic | `zym.Symbol("t")` | direct mapping |
| `S("sin")(θ)`, `S("exp")(x)`, `S("a")(t)` | no callable symbols; builtins are module functions and undefined functions need `custom_fun` | adapter returns a small callable proxy for the names Gravica uses as functions (builtins plus `a`, the FLRW scale factor / Kerr spin parameter); other names remain plain symbols |
| `PrintMode`, `S(name, custom_print=...)` | no per-symbol printer | accepted and ignored (display-only; algebra unaffected) |
| Rational cancellation with function atoms | **native since `f1fafd0`**: `together/cancel/rat_normal` lift `sin(...)`, `a(t)`, `Derivative(...)` directly into the polynomial generators | adapter probes this and skips the Python lifting pass; pre-R1 builds fall back to temporary-symbol lifting |
| Nested fraction inside a factored denominator | `together().cancel()` can leave `(l^2+r^2)/((r^2/l^2+1)*l^2)` (equal to 1) | adapter detects denominator bases containing a negative power and runs `rat_normal()` on the result |
| `der(n, a(t))` derivative notation | nested `Derivative(Derivative(a(t),t),t)` | mathematically equivalent; the validation maps both to SymPy `Derivative` |

### 5.1 From Python lifting to native opaque atoms

Revision 1 documented the main gap: Zym's rational kernel treated
`sin(θ)`, `a(t)` and `Derivative(a(t),t)` as non-polynomial, so
`together().cancel()` expanded instead of cancelling.  The adapter worked
around it by replacing maximal `Fun` nodes with temporary symbols, cancelling,
and substituting back.

Zym's R1 engine (`f1fafd0`) closes that gap natively.  `atom_generators` walks
the DAG once and assigns a polynomial generator index to every real symbol and
every maximal opaque atom (`Op::Fun`, extension leaves, non-integer powers).
No temporary symbols are interned and no `xreplace` runs.  The adapter's
import-time probe

```python
((sin(t)**2 - 1) / (sin(t) - 1)).together().cancel() == sin(t) + 1
```

returns true on this build, so the lifting fallback is not installed.  The
fallback remains for older wheels; the A/B in §4.4 force-enables it and
confirms identical component strings.

### 5.2 The remaining upper-layer pass: nested denominators

The R1 engine deliberately keeps factored denominators in place.  That is a
large win for Kerr/RN/FLRW, but it has one edge case: a fraction nested inside
another denominator is not flattened.  For the anti-de Sitter metric inverse,
Gravica produces

```text
(l^2 + r^2) / ((r^2/l^2 + 1) * l^2)
```

which is exactly 1, but `together().cancel()` returns it unchanged.  Symbolica
cancels it.  The adapter now:

1. Collects the bases of negative-power factors at the top level
   (`Mul`/`Add`/`Pow` structure only).
2. If any base itself contains a negative power, runs `rat_normal()` on the
   cancelled result.
3. Otherwise returns the native result unchanged.

This keeps the extra pass off the hot path: on the FLRW chain the AST check
adds roughly 0.9 ms across 854 `simplify()` calls, and `rat_normal()` is only
invoked when the nested shape is actually present.  The check is included in
all Zym numbers above.

## 6. Reproduction

```bash
# 1. Clone upstream
git clone https://github.com/jijinbei/gravica.git ~/Code/gravica
cd ~/Code/gravica

# 2. Python 3.14 environment (same interpreter for both backends)
uv venv --python 3.14 .venv-bench
uv pip install --python .venv-bench/bin/python -e . sympy einsteinpy \
    "symbolica==1.4.0" pytest

# 3. Build an optimized Zym wheel from HEAD (the checked-in
#    crates/zym-py/dist wheel may predate the R1 engine)
(cd /home/todd/Code/zym/crates/zym-py && \
  /home/todd/zym-py-venv/bin/maturin build --release \
    --out /tmp/zym-wheel --interpreter python3.14)
uv pip install --python .venv-bench/bin/python \
    /tmp/zym-wheel/zym-0.1.0-cp314-cp314-manylinux_2_35_x86_64.whl

# 4. Baseline (Symbolica)
mkdir -p bench-runs/symbolica/benchmarks
(cd bench-runs/symbolica && \
  ../../.venv-bench/bin/python ../../benchmarks/run_benchmarks.py)

# 5. Zym backend (adapter + optimized wheel)
mkdir -p bench-runs/zym/benchmarks
(cd bench-runs/zym && \
  PYTHONPATH="$PWD/../../backends/zym_backend" \
  ../../.venv-bench/bin/python ../../benchmarks/run_benchmarks.py)

# 6. Correctness cross-check
./backends/zym/run_validation.sh
```

The upstream benchmark writes `benchmarks/results.json` relative to the
current working directory, which is why the two runs use separate directories.

## 7. Caveats

* **Benchmark scope.**  Only the three metrics covered by upstream
  `run_benchmarks.py` are measured.  Kerr and Reissner–Nordström now pass their
  tests quickly, but they are not part of the timed benchmark; the headline
  numbers should not be extrapolated to them without a dedicated run.
* **Symbolica licensing.**  The installed Symbolica is the restricted
  one-thread edition.  Zym is not restricted.  The comparison therefore
  measures the configurations as they would run on this machine, not an
  artificially equalised thread budget.
* **Adapter cost.**  The adapter is Python-level.  The nested-denominator AST
  check and the (unused on this build) lifting fallback are included in the Zym
  numbers, which is the fair comparison for "Gravica on Zym" but means the
  numbers are not a pure Rust-engine comparison.
* **Timing noise.**  WSL2 scheduling and CPU frequency variation are visible in
  the per-invocation ranges (especially FLRW Weyl).  Medians over six fresh
  processes are reported; the raw JSON files are retained for inspection.
* **Zym build.**  This report uses a wheel built from clean HEAD `b80fc4f` at
  2026-12-03 19:24.  The checked-in `crates/zym-py/dist/` cp314 wheel dated
  18:43 predates the R1 engine (`f1fafd0`, 19:13) and reproduced the slow
  revision-1 numbers; do not use it for these measurements.  No Zym source
  file was modified by this report.
* **Display.**  `custom_print` is ignored, so `θ`/`φ` keep their ASCII names in
  Zym output instead of the LaTeX Greek glyphs.  This affects display only.
* **Revision 1 data.**  The old rows in `bench-runs/{symbolica*,zym*}` were
  measured with a different Zym build and adapter; they are retained only for
  the historical comparison in §3.4 and should not be mixed with the revision-2
  tables.

## 8. Conclusion

The optimized Zym backend is now faster than Symbolica on the Gravica
benchmark overall: **1.47× geometric-mean speedup** across the 21
stage/metric rows, with Minkowski at 2.04×, Schwarzschild at 1.47× and FLRW at
1.07×.  Zym wins 17 of 21 rows; the four remaining losses are sub-millisecond
stages.  The largest wins are the Weyl tensor (2.01× geomean) and the
Christoffel/Riemann chain (1.7×).

Correctness is unchanged: all 1827 tensor components match Symbolica
numerically, and the complete Gravica test suite (77 tests, including Kerr and
Reissner–Nordström) passes.  The R1 opaque-atom engine eliminated the function
atom cancellation gap that dominated revision 1; the adapter now only keeps a
small compatibility fallback and a nested-denominator cleanup.

No Zym source changes were made for this report.
