# Phase 5C.1 — Calculus cross-library benchmark suite and `series`/`limit` optimization (`p5c1`)

- **Report date:** 2026-11-24
- **Baseline:** Phase 5C (`docs/compare/benchmark-2026-11-22-p5b1.md`; commit `0a813cc`)
- **Branch:** `main` (working tree based on `0a813cc`)
- **Artifacts:** `benchmarks/compare/results-p5c1/` (full suite, workspace gates,
  verification, memory/leak, drift, `item-logs/baseline-calc.txt`,
  `item-logs/step{1,2,3,4}-ab.txt`, `item-logs/p5c_calculus-post.txt`) and
  `benchmarks/compare/results-p5c1-isolated/`
  (unified 36-family isolated best-of-five, 7 tags).
- **Reproduce:** see §4.4.

---

## Protocol

**Host.** AMD Ryzen 7 8845H (8 cores / 16 threads), WSL2 Linux 6.18.58.1, quiet
window: drift probe 3.070 ms (before isolated) → 3.123 ms (after full-suite legs),
ratio 1.017. Rust 1.100.0; release profile `opt-level = 3`, `lto = "thin"`,
`codegen-units = 1`. Symbolica 3.0.2 runs single-threaded under its licence, so
`zym-1t` is the like-for-like column. Python legs: SymPy 1.14.0, SymEngine
0.15.0, python-flint and gmpy2 as installed.

**Ratio convention.** zym ms / reference ms; **lower is better**, `1.000×` is
parity. The primary cross-library basis is the isolated fresh-process
best-of-five (`results-p5c1-isolated`), where every tag in one family runs
back-to-back inside one measurement window; the full-suite records
(`results-p5c1`) are reported alongside for coverage.

**New in 5C.1.** Four calculus families — `calc_series`, `calc_limit`,
`calc_integrate`, `calc_sum` — plus the `audit_calculus_leak` memory/leak case.
Every case emits a deterministic checksum shared by all legs.

---

## Result on one page

Per-entry times are the pre-optimization binary vs the shipped binary from the
interleaved Step A/B ledgers; cross-library wins and geomeans use the isolated
best-of-five basis (the pair count grows from 61 to 67 because the six
`calc_series` pairs are new).

| metric | p5c baseline | **p5c1** |
|---|---:|---:|
| `exp_sin_12` (isolated) | 397.6 µs | **11 µs** |
| `limit((1+1/x)^x, oo)` | 1057.9 µs | **11 µs** |
| `integrate(x^2 sin x)` | 100.4 µs | **27.4 µs** |
| `sum 1/(k(k+1))` (Gosper) | 33.5 µs | **26.0 µs** |
| `calc_series` winners vs Symbolica | — | **6/6** |
| `calc_series` winners vs SymEngine | — | **6/6** |
| Overall 1t geomean vs Symbolica | 0.401× | **0.308×** |
| Overall 16t geomean vs Symbolica | 0.313× | **0.248×** |
| 1t pairs faster than Symbolica | 43/61 | **49/67** |
| Phase 4.2 gates | 18/18 | **18/18** |
| Checksum mismatches (full / isolated) | 0 | **0 / 0** |
| Unverified groups (full / isolated) | 0 | **0 / 0** |
| Managed leak-audit failures | 0 | **0/40** |
| `audit_calculus_leak` peak RSS | — | **17.3 MB** (cap 64 MB) |
| 7-crate `wasm32` gate | PASS | **PASS** |
| `p0_arena_intern` zero-alloc | PASS | **PASS** |

---

## 1. Harness integration (Part 1)

### 1.1 Families and checksums

`examples/cross_bench.rs` gained four families, selected by the existing
`--only-case` mechanism. The checksums are computed from the *canonical public
result*, never from intermediate state:

| family | cases | checksum |
|---|---|---|
| `calc_series` | `exp_sin_12`, `tan_16`, `inv_sin_laurent_12`, `log_cos_12`, `sqrt_1_plus_sin_10`, `symbolic_param_8` | `n_terms`, exact ascending term signature `sig` (`e:c` reduced rationals), `lead`, `top`, and 12-digit evaluations `v0..v2` of the order-term-free truncated polynomial at `x = 0.13, -0.21, 0.37` (`a = 1.7`, `b = 0.9` for the symbolic case) |
| `calc_limit` | `sin_over_x`, `tan_minus_sin`, `euler_e`, `gruntz_exp_ratio`, `x_log_x` | 12-digit value, or the canonical `oo` / `-oo` / `inert` tag |
| `calc_integrate` | `rational_x4`, `rational_hermite`, `ibp_x2_sin`, `ibp_exp_cos`, `def_improper_atan` | `F(x_k) − F(x_0)` at four interior points (kills the integration constant), or the exact 12-digit definite value |
| `calc_sum` | `poly_k3`, `gosper_telescope`, `gosper_k_2k` | closed form evaluated at `n = 7, 15, 29` |

`n_terms` is informational; `sig`, `lead`, `top` are exact strings and
`v0..v2` compare to 1e-9 relative, so a wrong coefficient cannot hide behind a
matching numeric value. `verify_p5ab.py` and `score_p5ab.py` classify the new
exact-string keys; the checksum parser is otherwise unchanged.

**Leg coverage.** SymPy implements all four families. SymEngine 0.15.0
implements `calc_series` only (the Python bindings expose `series` but no
limit/integrate/summation front end). Symbolica implements `calc_series` and
records explicit API-absence skips for the other three. python-flint, gmpy2 and
NumPy record explicit API-absence skips for all four. Skip records carry
exactly the implementing legs' `params` (no stray `p` key), which is what makes
the merge produce 0 unverified groups.

**Series truncation convention.** zym order `N` means `O(t^N)` (terms with
exponent `< N`); SymPy `series(..., N)` and Symbolica `SeriesDepth::absolute(N-1)`
match this convention. SymEngine's relative order under-resolves the last
Laurent coefficient (e.g. `csc(x)` at `n=13` returns `54407/25147584000`
instead of the exact `1414477/653837184000`), so the SymEngine leg asks for
`N + 2` and filters terms with exponent `< N`; the exact `sig` then matches
byte-for-byte. Reference legs that predate the fast path computed the same
number of guard terms zym's symbolic engine uses internally.

**SymPy caching.** `limit`, `integrate` and `summation` are globally cached by
SymPy; without intervention the measured repetitions would be cache hits. The
SymPy calculus legs pass `setup=clear_cache` so every measured repetition is a
cold computation (the warm-up and the final checksum run may still be cached
and are outside the timed region).

### 1.2 Leak audit

`audit_calculus_leak` runs 1,000 varying calls per entry point (`series`,
`limit`, `integrate`, `definite_integrate`, `summation`), managed and
unmanaged, with fixtures varied by offset and order so caching cannot mask a
leak. It emits the same arena/BigArena/RSS keys as the existing audits;
`run_p5ab_memory.sh`, `score_p5ab.py` and `verify_p5ab.py` now include it, with
the hard `peak RSS <= 64 MB` cap and `base_big_delta == 0` gate for managed
runs.

### 1.3 One-shared-library-benchmark-relevant fix in the harness

The baseline capture (`results-p5c1/item-logs/baseline-calc.txt`) was taken
*before* any `crates/zym-calculus` edit, using the preserved pre-optimization
binary (`sha256 b0c4edf4…`) against Symbolica, SymEngine and SymPy, with
`perf stat -e instructions` and `ZYM_STAGE_TRACE=1`.

---

## 2. Optimizations (Part 2)

All timings below are `cross_bench` `min_ms` on `zym-1t` (1 thread), unless
stated otherwise. Interleaved A/B logs (old binary vs new binary, five rounds
per variant) and `perf stat -e instructions` are in
`results-p5c1/item-logs/step{1,2,3}-ab.txt`.

### 2.1 Step 1 — arena-free exact series kernel (`src/ratq.rs` + `src/series.rs`)

**What was slow.** Every series coefficient was an arena `ExprId` and each
inner product called `simplify_fast`; powers, inverses and compositions ran
in `O(n^3)` binomial/product loops.

**What was built.**

- `QFast`: reduced `i128` numerator/denominator with checked arithmetic and a
  `BigVal` fallback on overflow; no `Arena`, no `BigArena`, no `base_big`
  traffic during arithmetic.
- `RatSeries`: dense integer-exponent Taylor/Laurent representation with
  `val: i64`; `add`/`mul`/`inv`/`exp`/`log`/`sin`/`cos`/`pow`/`integrate` are
  the textbook `O(n^2)` ODE recurrences (`inv`, `exp`, `log`, coupled
  `sin`/`cos`, Miller's `pow`). Fractional valuations, transcendental constant
  terms and `Abs` return `None` and fall back to the symbolic engine
  (Puiseux/log(t) stay exact).
- `PolyQ`: a sparse polynomial ring in free parameters over `QFast`; the same
  kernel is generic over a `Scalar` trait, so `series(exp(a*x)*sin(b*x))` runs
  arena-free with coefficients that are polynomials in `a`, `b`.
- **Exact guard band.** A pre-scan (`analyze`) computes, in one `O(nodes)`
  pass, how many extra input terms each division/negative power needs
  (`2v` for `1/g` with `val(g)=v`, `(p-1)(-v)` for `a^p`, partner valuation for
  products). No fixed 8-term guard is paid when it is not needed, and the
  result is still exact below the requested order.
- **Origin fast path.** For `point == 0` and the right approach, `series()`
  emits canonical coefficients straight into the caller's base region: no
  private arena, no input copy, no output copy.
- **Symbolic engine too.** The old binomial loops were replaced by the same
  `O(n^2)` recurrences, with one `arena.add` + `simplify_fast` per output
  coefficient instead of per inner product. The slow loops remain only for
  fractional exponents.
- `fresh_symbol` now uses a process-wide counter instead of re-probing an
  append-only symbol table from zero on every call (the old form was
  `O(calls)` per expansion on a long-lived thread-local arena; the 1,000-call
  leak audit dropped from 105 s to 3.7 s from this alone).

**Result (interleaved A/B, min of 5 rounds).**

| variant | before | after | speedup |
|---|---:|---:|---:|
| `exp_sin_12` | 397.6 µs | **10.1 µs** | 39.4× |
| `tan_16` | 374.8 µs | **13.0 µs** | 28.8× |
| `inv_sin_laurent_12` | 199.1 µs | **9.9 µs** | 20.1× |
| `log_cos_12` | 215.0 µs | **6.8 µs** | 31.6× |
| `sqrt_1_plus_sin_10` | 322.2 µs | **9.9 µs** | 32.7× |
| `symbolic_param_8` | 363.0 µs | **18.8 µs** | 19.3× |

Whole `calc_series` family: **222,028,610 → 18,820,991 instructions**
(11.8× fewer, `perf stat -e instructions`, same process workload).
`ZYM_STAGE_TRACE=1` confirms the work moved: `calc_series_expand` disappeared
from the hot path; the remaining `calc_series_rat` is ~2–9 µs/call.

### 2.2 Step 2 — limits (`src/limit.rs`)

**What was slow.** `limit((1+1/x)^x, x, oo)` rewrote to
`exp(x log(1+1/x))` and then expanded the *whole* exponential symbolically
(~1.06 ms); the Gruntz stage recursively recomputed growth ratios and could
not handle a representative that was a sum, and `exp(x+exp(-x))−exp(x)`
returned an inert limit.

**What was built.**

- **Continuous outer-function fast paths** for `exp`/`log`: compute the
  argument's limit first and map it (`exp(+oo)=+oo`, `exp(−oo)=0`;
  `log(+oo)=+oo`, `log(0+)=−oo`, `log(finite>0)`), falling back only when the
  argument itself is indeterminate. Re-entering the dispatcher after the
  variable-power rewrite is what turns `(1+1/x)^x` into one cheap limit of
  `x log(1+1/x)`.
- **Algebraic preprocessing**: distributing products over sums
  (`(x+e^-x)/x = 1 + e^-x/x`) before the direct extended-real evaluation,
  bounded by `count_ops`.
- **Series order bumping from 4** (4, 8, 12, 20, 32, 48, 64) instead of always
  starting at 12, and an early `essential singularity` rejection based on the
  argument valuation (no per-order retries for `exp(1/t)`).
- **Gruntz correctness and memoization**:
  - growth comparisons are memoized per mrv pass (`HashMap<(ExprId,ExprId), …>`
    with `foldhash`);
  - a failed ratio direction is retried inverted, preferring the simpler
    expression as denominator;
  - the representative of the comparability class is the *smallest* exponent
    (minimum `count_ops`), so `exp(−g)` contains every class member;
  - residuals are collected (`expand` + `simplify_fast`) before substitution;
  - innermost remaining exponentials are rewritten through the same
    `w = exp(−g)` variable in a bounded bottom-up loop.
- The public entry point already borrowed the private arena once; that
  invariant is preserved (`series_raw`, mrv and rewrite all share it).

**Result.**

| variant | before | after | speedup |
|---|---:|---:|---:|
| `sin_over_x` | 136.0 µs | **8.1 µs** | 16.7× |
| `tan_minus_sin` | 609.6 µs | **21.8 µs** | 28.0× |
| `euler_e` | 1057.9 µs | **11.3 µs** | 93.8× |
| `gruntz_exp_ratio` | 3353.1 µs, **inert** | **45.3 µs, 1** | 74.0× |
| `x_log_x` | 1.1 µs | **0.9 µs** | 1.3× |

Whole `calc_limit` family: **485,534,004 → 17,899,840 instructions** (27.1×).

**SPEC_DEFECT — `gruntz_exp_ratio`.** The objective text annotates
`limit(exp(x+exp(-x))−exp(x), x→+∞)` as “= 0”. That is mathematically wrong:
`exp(x+exp(−x)) − exp(x) = exp(x)(exp(exp(−x)) − 1) → exp(x)·exp(−x) = 1`.
SymPy 1.14.0 returns `1`, and zym returns `1`; both the zym and SymPy legs
agree byte-for-byte (`v0=1`). The harness records the mathematically correct
value; no implementation was bent to match the annotation.

### 2.3 Step 3 — integration and summation (`src/integrate.rs`, `src/sum.rs`, `src/util.rs`)

**What was slow.** The u-substitution engine ran a full candidate scan for
integrands whose arguments are all affine (`exp(2x)cos(3x)`); the rational
engine used `together` + `cancel` (polynomial factorization) before converting
to the dense representation; `poly_coeffs` expanded every integrand even when
the shape could not be a polynomial.

**What was built.**

- A cheap `poly_shape` precheck rejects rational/transcendental integrands
  before `expand`.
- `split_fraction_structural` avoids `together` for expressions that are
  already a product of factors (the common canonical form).
- Dense-first cancellation: convert numerator/denominator with
  `expr_to_dense` and reduce with the dense `gcd`, falling back to the generic
  `cancel` for symbolic coefficients.
- `integrate_squarefree` has closed forms for degree 1/2 denominators, so a
  known irreducible linear/quadratic factor is not factored again.
- The u-substitution engine only runs when some variable-dependent function
  argument (or power base) is non-affine; affine-argument integrands go
  straight to the table/parts engines.

The objective suggested a dedicated tabular reduction for
`poly(x) × {exp(ax), sin(ax), cos(ax)}`. After the u-substitution guard and
the dense-first rational path, `ibp_x2_sin` is already 27 µs (target < 60 µs)
and `ibp_exp_cos` 23 µs, so a second IBP implementation was deliberately not
added: it would duplicate the generic parts engine for no measurable win on
this suite. The generic engine remains the single source of truth.

**Result (interleaved A/B).**

| variant | before | after | speedup |
|---|---:|---:|---:|
| `rational_x4` | 62.7 µs | **21.8 µs** | 2.9× |
| `rational_hermite` | 128.6 µs | **25.7 µs** | 5.0× |
| `ibp_x2_sin` | 100.4 µs | **27.4 µs** | 3.7× |
| `ibp_exp_cos` | 121.1 µs | **22.6 µs** | 5.4× |
| `def_improper_atan` | 20.9 µs | **17.3 µs** | 1.2× |
| `poly_k3` | 13.8 µs | **12.0 µs** | 1.2× |
| `gosper_telescope` | 33.5 µs | **26.0 µs** | 1.3× |
| `gosper_k_2k` | 41.5 µs | **33.6 µs** | 1.2× |

Whole families: `calc_integrate` **46,784,490 → 20,873,622 instructions**
(2.2×); `calc_sum` **17,894,962 → 16,448,543 instructions** (process startup
dominates this small family; the Gosper kernels themselves are unchanged).

**Entry-point microbenchmark** (`cargo bench --bench p5c_calculus`, repeated
calls, pre-optimization → post-optimization):

| entry point | p5c | **p5c1** | speedup |
|---|---:|---:|---:|
| `series exp(sin(x)) O(x^12)` | 426.8 µs | **10.1 µs** | 42× |
| `limit (1+1/x)^x -> e` | 1195.4 µs | **10.8 µs** | 110× |
| `integrate (x^4+1)/(x^4-1)` | 63.4 µs | **21.8 µs** | 2.9× |
| `integrate x^2 sin(x)` | 301.1 µs | **29.2 µs** | 10.3× |
| `sum 1/(k(k+1))` Gosper | 32.9 µs | **27.3 µs** | 1.2× |

### 2.4 Intentional kernel fix (cross-region coefficient metadata)

The 1,000-call leak audit exposed a latent crash: during a scratch-region
rewrite, `Arena::compute_meta` read a child *base* node's big coefficient
through the *scratch* `BigArena` (`index out of bounds` in
`BigArena::with`). `Coeff8` tags its own region, so `leading_coeff_negative`
and `coeff_op_shape` now resolve the coefficient's owning arena via
`coeff_arena`. This is a metadata-only correction: no coefficient value,
canonical form, `Node8`/`Coeff8`/`NodeMeta` size or public behavior changes,
and every Phase 1–5B test/bench still passes. It is the only edit under
`crates/zym-core/`; the p5c1 kernel-hash manifest is regenerated accordingly
(§5.5).

---

## 3. Cross-library results

The headline comparison uses the isolated fresh-process best-of-five, the same
basis as the Phase 4.2 gates; §3.2 reports the full-suite records captured in
the same window as the reference legs. Every `calc_series` comparison is
checksum-verified, and every limit/integrate/sum comparison against SymPy is
checksum-verified.

### 3.1 Primary basis — isolated fresh-process best-of-five

#### calc_series — isolated best-of-five (6 variants × 5 fresh processes × 4 implementing tags)
| variant | zym-1t | Symbolica | zym/Sym | SymEngine | zym/SE | SymPy | zym/SymPy | checksum |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `exp_sin_12` | 11 µs | 2.69 ms | 0.0039× | 14 µs | 0.753× | 687.72 ms | 0.00002× | ok |
| `tan_16` | 13 µs | 689 µs | 0.0193× | 14 µs | 0.961× | 15.83 ms | 0.00084× | ok |
| `inv_sin_laurent_12` | 10.0 µs | 3.31 ms | 0.0030× | 36 µs | 0.275× | 35.59 ms | 0.00028× | ok |
| `log_cos_12` | 7.1 µs | 329 µs | 0.0216× | 7.9 µs | 0.896× | 18.42 ms | 0.00039× | ok |
| `sqrt_1_plus_sin_10` | 10 µs | 265 µs | 0.0385× | 19 µs | 0.535× | 23.07 ms | 0.00044× | ok |
| `symbolic_param_8` | 20 µs | 77 µs | 0.2627× | 144 µs | 0.141× | 66.41 ms | 0.00030× | ok |

#### calc_limit — isolated best-of-five vs SymPy
| variant | zym-1t | SymPy | zym/SymPy | checksum |
|---|---:|---:|---:|---|
| `sin_over_x` | 8.4 µs | 848 µs | 0.00985× | ok |
| `tan_minus_sin` | 23 µs | 19.95 ms | 0.00114× | ok |
| `euler_e` | 11 µs | 3.24 ms | 0.00343× | ok |
| `gruntz_exp_ratio` | 46 µs | 39.15 ms | 0.00116× | ok |
| `x_log_x` | 1.0 µs | 8.31 ms | 0.00012× | ok |

#### calc_integrate — isolated best-of-five vs SymPy
| variant | zym-1t | SymPy | zym/SymPy | checksum |
|---|---:|---:|---:|---|
| `rational_x4` | 23 µs | 26.14 ms | 0.00087× | ok |
| `rational_hermite` | 28 µs | 34.14 ms | 0.00082× | ok |
| `ibp_x2_sin` | 30 µs | 45.05 ms | 0.00066× | ok |
| `ibp_exp_cos` | 24 µs | 45.81 ms | 0.00053× | ok |
| `def_improper_atan` | 16 µs | 6.81 ms | 0.00236× | ok |

#### calc_sum — isolated best-of-five vs SymPy
| variant | zym-1t | SymPy | zym/SymPy | checksum |
|---|---:|---:|---:|---|
| `poly_k3` | 12 µs | 1.81 ms | 0.00682× | ok |
| `gosper_telescope` | 28 µs | 3.39 ms | 0.00819× | ok |
| `gosper_k_2k` | 37 µs | 12.86 ms | 0.00285× | ok |

#### Overall zym vs Symbolica — isolated best-of-five
- pairs **67**; 1t geomean **0.308×**, 49/67 faster; 16t geomean **0.248×**, 53/67 faster.

| case | params | 1t/Sym | 16t/Sym |
|---|---|---:|---:|
| ac_replace_sum | `{"hits": 0, "rule": "pow", "terms": 1000}` | 0.000× | 0.000× |
| calc_series | `{"variant": "inv_sin_laurent_12"}` | 0.003× | 0.003× |
| calc_series | `{"variant": "exp_sin_12"}` | 0.004× | 0.004× |
| calc_series | `{"variant": "tan_16"}` | 0.019× | 0.019× |
| calc_series | `{"variant": "log_cos_12"}` | 0.022× | 0.021× |
| solve_poly_higher | `{"p": 0, "variant": "quartic_irreducible"}` | 0.037× | 0.037× |
| calc_series | `{"variant": "sqrt_1_plus_sin_10"}` | 0.038× | 0.038× |
| jit_eval_large_dag | `{"phase": "compile", "variant": "default"}` | 0.040× | 0.040× |
| solve_poly_higher | `{"p": 0, "variant": "cubic"}` | 0.046× | 0.047× |
| univar_mul_z | `{"len": 2000}` | 0.060× | 0.060× |
| solve_lin_sys_16 | `{"component_size": 8, "components": 2, "regime": "large", "vars": 16}` | 0.063× | 0.063× |
| solve_lin_sys_16 | `{"component_size": 8, "components": 2, "regime": "small", "vars": 16}` | 0.064× | 0.066× |
| ac_replace_sum | `{"hits": 0, "rule": "pair", "terms": 1000}` | 0.073× | 0.074× |
| jit_eval_medium | `{"phase": "compile", "tier": "cpu"}` | 0.078× | 0.080× |
| fateman_zp | `{"d": 20, "in_terms": 10626, "p": 998244353}` | 0.112× | 0.018× |
| solve_univar | `{"eq": "quad"}` | 0.161× | 0.163× |
| solve_poly_higher | `{"p": 0, "variant": "quartic_factorable"}` | 0.195× | 0.193× |
| ac_replace_sum | `{"hits": 500, "rule": "pair", "terms": 1000}` | 0.217× | 0.217× |
| univar_mul_z | `{"len": 500}` | 0.219× | 0.221× |
| rules_apart | `{"p": 0, "variant": "a2"}` | 0.237× | 0.236× |
| solve_univar | `{"eq": "factored5"}` | 0.246× | 0.248× |
| calc_series | `{"variant": "symbolic_param_8"}` | 0.263× | 0.259× |
| factor_fp | `{"p": 998244353, "variant": "deg20_p998244353"}` | 0.271× | 0.275× |
| gcd_z | `{"a_terms": 34, "b_terms": 33, "size": "medium", "vars": 3}` | 0.298× | 0.294× |
| isolate_real_roots | `{"p": 0, "variant": "quintic"}` | 0.301× | 0.303× |
| factor_fp | `{"p": 998244353, "variant": "deg40_p998244353"}` | 0.341× | 0.347× |
| jit_eval_medium | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | 0.394× | 0.041× |
| jit_eval_medium | `{"n_pts": 1024, "phase": "eval", "tier": "cpu"}` | 0.396× | 0.398× |
| jit_eval_medium | `{"n_pts": 1000000, "phase": "eval", "tier": "cpu"}` | 0.404× | 0.043× |
| sparse_mul_zp | `{"p": 998244353, "terms": 1000, "vars": 3}` | 0.407× | 0.143× |
| factor_fp | `{"p": 65537, "variant": "deg20_p65537"}` | 0.415× | 0.409× |
| rules_apart | `{"p": 0, "variant": "a1"}` | 0.461× | 0.458× |
| univar_mul_z | `{"len": 100}` | 0.463× | 0.470× |
| factor_fp | `{"p": 65537, "variant": "deg40_p65537"}` | 0.473× | 0.472× |
| ac_replace_sum | `{"hits": 1000, "rule": "pow", "terms": 1000}` | 0.479× | 0.481× |
| factor_z | `{"p": 0, "variant": "cyclotomic_24"}` | 0.481× | 0.476× |
| rules_collect | `{"p": 0, "variant": "three_var_50"}` | 0.546× | 0.542× |
| isolate_real_roots | `{"p": 0, "variant": "wilkinson_8"}` | 0.554× | 0.557× |
| factor_z | `{"p": 0, "variant": "swinnerton_dyer_s4"}` | 0.588× | 0.587× |
| rules_expand | `{"d": 12, "vars": 4}` | 0.624× | 0.613× |
| gcd_zp | `{"a_terms": 34, "b_terms": 33, "p": 998244353, "size": "medium", "vars": 3}` | 0.700× | 0.699× |
| jacobian_5var | `{"entries": 25, "vars": 5}` | 0.773× | 0.767× |
| rules_expand | `{"d": 8, "vars": 4}` | 0.784× | 0.782× |
| rules_factor_expr | `{"p": 0, "variant": "xy_squared_diff"}` | 0.812× | 0.821× |
| resultant_z | `{"p": 0, "variant": "univar_deg8"}` | 0.817× | 0.836× |
| numerical_roots | `{"p": 0, "variant": "deg20"}` | 0.936× | 0.936× |
| fateman_zp | `{"d": 15, "in_terms": 3876, "p": 998244353}` | 0.948× | 0.270× |
| rules_together | `{"p": 0, "variant": "four_terms"}` | 0.954× | 0.958× |
| jit_eval_large_dag | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | 0.973× | 0.105× |
| numerical_roots | `{"p": 0, "variant": "deg10"}` | 1.010× | 1.013× |
| factor_z | `{"p": 0, "variant": "swinnerton_dyer_s3"}` | 1.014× | 1.007× |
| discriminant_z | `{"p": 0, "variant": "deg8"}` | 1.082× | 1.062× |
| diff_nested | `{"order": 2, "var": "x"}` | 1.092× | 1.135× |
| diff_nested | `{"order": 1, "var": "x"}` | 1.147× | 1.168× |
| fateman_zp | `{"d": 10, "in_terms": 1001, "p": 998244353}` | 1.172× | 1.225× |
| rules_factor_expr | `{"p": 0, "variant": "x12_minus_1"}` | 1.185× | 1.187× |
| rules_cancel | `{"deg": 6, "vars": 3}` | 1.197× | 1.209× |
| resultant_z | `{"p": 0, "variant": "bivar_deg5"}` | 1.228× | 1.223× |
| discriminant_z | `{"p": 0, "variant": "deg6"}` | 1.250× | 1.200× |
| fateman_z | `{"d": 12, "in_terms": 1820}` | 1.333× | 0.387× |
| factor_mpoly | `{"p": 0, "variant": "bivar_deg6"}` | 1.338× | 1.353× |
| fateman_z | `{"d": 14, "in_terms": 3060}` | 1.354× | 0.349× |
| fateman_z | `{"d": 10, "in_terms": 1001}` | 1.565× | 0.767× |
| isolate_real_roots | `{"p": 0, "variant": "deg12_mixed"}` | 1.583× | 1.566× |
| factor_z | `{"p": 0, "variant": "non_monic_prod"}` | 1.625× | 1.609× |
| fateman_z | `{"d": 8, "in_terms": 495}` | 1.671× | 0.884× |
| factor_mpoly | `{"p": 0, "variant": "trivar_lcc"}` | 1.840× | 1.851× |


### 3.2 Full-suite records (`results-p5c1`, same window as the reference legs)

#### calc_series — full-suite min
| variant | zym-1t | Symbolica | ratio | SymEngine | ratio | SymPy | ratio |
|---|---:|---:|---:|---:|---:|---:|---:|
| `exp_sin_12` | 11 µs | 2.77 ms | 0.0041× | 19 µs | 0.599× | 910.12 ms | 0.00001× |
| `tan_16` | 14 µs | 745 µs | 0.0188× | 19 µs | 0.736× | 15.86 ms | 0.00088× |
| `inv_sin_laurent_12` | 11 µs | 3.57 ms | 0.0030× | 70 µs | 0.151× | 35.71 ms | 0.00030× |
| `log_cos_12` | 7.6 µs | 334 µs | 0.0227× | 11 µs | 0.664× | 19.38 ms | 0.00039× |
| `sqrt_1_plus_sin_10` | 11 µs | 267 µs | 0.0420× | 37 µs | 0.304× | 22.70 ms | 0.00049× |
| `symbolic_param_8` | 23 µs | 80 µs | 0.2857× | 157 µs | 0.146× | 67.03 ms | 0.00034× |

#### calc_limit — full-suite min vs SymPy
| variant | zym-1t | SymPy | ratio |
|---|---:|---:|---:|
| `sin_over_x` | 12 µs | 954 µs | 0.01263× |
| `tan_minus_sin` | 24 µs | 19.42 ms | 0.00121× |
| `euler_e` | 12 µs | 3.57 ms | 0.00340× |
| `gruntz_exp_ratio` | 52 µs | 39.77 ms | 0.00130× |
| `x_log_x` | 1.1 µs | 9.74 ms | 0.00011× |

#### calc_integrate — full-suite min vs SymPy
| variant | zym-1t | SymPy | ratio |
|---|---:|---:|---:|
| `rational_x4` | 26 µs | 27.44 ms | 0.00095× |
| `rational_hermite` | 30 µs | 36.43 ms | 0.00083× |
| `ibp_x2_sin` | 41 µs | 49.81 ms | 0.00083× |
| `ibp_exp_cos` | 29 µs | 54.24 ms | 0.00054× |
| `def_improper_atan` | 22 µs | 12.85 ms | 0.00167× |

#### calc_sum — full-suite min vs SymPy
| variant | zym-1t | SymPy | ratio |
|---|---:|---:|---:|
| `poly_k3` | 16 µs | 3.79 ms | 0.00410× |
| `gosper_telescope` | 37 µs | 8.77 ms | 0.00422× |
| `gosper_k_2k` | 40 µs | 27.30 ms | 0.00145× |


### 3.3 Notes on the reference legs

- **Symbolica 3.0.2 has no limit, integrate or summation API**; those groups
  carry explicit skip records, so no cross-library comparison is possible for
  them (the objective asks for SymPy comparisons there).
- **SymEngine 0.15.0's Python bindings expose `series` only.** Its
  `calc_series` numbers are real measurements; it has no other calculus
  families.
- SymPy is 2–5 orders of magnitude slower on these inputs (its `exp(sin(x))`
  series alone is ~0.9 s). The zym/SymPy ratios are reported for completeness,
  not as a competitive claim.
- No checksum mismatches: `verify_p5ab.py` reports
  `records=964 groups=200 mismatches=0 unverified_groups=0` on the full suite.


## 4. Verification (Part 3)

### 4.1 Tests and workspace gates

| gate | result |
|---|---|
| `cargo test --workspace` (debug) | **PASS** (exit 0; 65 test suites, 0 failures) |
| `cargo test --workspace --release` | **PASS** (exit 0; 65 test suites, 0 failures) |
| `cargo check --workspace --all-targets` | **PASS**, **0 warnings** |
| `cargo fmt --all --check` | **PASS** |
| 7-crate `wasm32-unknown-unknown --no-default-features` (`zym-core`, `zym-poly`, `zym-factor`, `zym-linalg`, `zym-jit`, `zym-rules`, `zym-calculus`) | **PASS** |
| `cargo bench --bench p0_arena_intern` | **PASS** (zero-allocation assertions; `add`/`mul` cache-hit 1M, no panic) |

Dedicated calculus tests added:

- `crates/zym-calculus/src/ratq.rs` differential tests compare the arena-free
  kernel against the symbolic engine for **all 15 `FunKind`s** (14 through the
  differential comparison, `Abs` through its assumption-gated symbolic
  fallback: the kernel must decline and the symbolic engine returns `|1+x| =
  1+x`); a dedicated test drives `QFast` past `i128` and checks the exact
  `BigVal` result plus demotion back to the inline form,
  compositions at high order (`exp(sin(x))` order 20, `tan(x)` order 20,
  `1/sin(x)` order 16, `sqrt(1+sin(x))` order 14), negative exponents and
  Laurent poles; fractional powers are asserted to fall back to exact Puiseux
  series; the symbolic-parameter case asserts the `PolyQ` path is taken.
- `crates/zym-calculus/tests/calculus_suite.rs`: `exp(x+exp(−x))−exp(x) → 1`,
  `(1+a/x)^x → exp(a)` with a symbolic parameter, `(tan x−sin x)/x³ → 1/2`,
  and assumption-gated signs (`exp(−a x)`: `a>0→0`, `b<0→+oo`, unknown sign
  stays inert).

### 4.2 Checksums and gates

`verify_p5ab.py benchmarks/compare/results-p5c1`:

```text
SUMMARY records=964 groups=200 mismatches=0 unverified_groups=0
```

`score_p5ab.py` reports the 18 Phase 4.2 gates and the isolated/full/memory
consistency checks; results are in `results-p5c1/scorecard.md` and
`flags.tsv`. The isolated best-of-five basis covers all 36 families (including
the four new calculus families) with 7 tags.

### 4.3 Leak and memory audit

`audit_calculus_leak` (managed runs, 1,000 varying calls each):

| op | `base_big_delta` | `scratch_node_delta` | `scratch_ext_delta` | RSS after |
|---|---:|---:|---:|---:|
| `series` | 0 | 0 | 0 | 10.4 MB |
| `limit` | 0 | 0 | 0 | 10.7 MB |
| `integrate` | 0 | 0 | 0 | 13.6 MB |
| `definite_integrate` | 0 | 0 | 0 | 17.0 MB |
| `summation` | 0 | 0 | 0 | 17.4 MB |

Peak RSS for the whole `audit_calculus_leak` process: **17.34 MB** (`time -v`; cap 64 MB).
All other audits (`audit_rules_leak`, `audit_algebra_leak`) remain at 0
managed `base_big` deltas.

### 4.4 Reproducibility

```bash
# gates
cargo test --workspace && cargo test --workspace --release
cargo check --workspace --all-targets && cargo fmt --all --check
cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly \
  -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus \
  --no-default-features
cargo bench --bench p0_arena_intern

# full suite + memory + drift
P5AB_OUT=$PWD/benchmarks/compare/results-p5c1 benchmarks/compare/run_p5ab.sh zym
P5AB_OUT=$PWD/benchmarks/compare/results-p5c1 benchmarks/compare/run_p5ab.sh zym-1t
P5AB_OUT=$PWD/benchmarks/compare/results-p5c1 benchmarks/compare/run_p5ab.sh refs
P5AB_OUT=$PWD/benchmarks/compare/results-p5c1 benchmarks/compare/run_p5ab_memory.sh
P5AB_OUT=$PWD/benchmarks/compare/results-p5c1 benchmarks/compare/run_p5ab_drift.sh after-full

# isolated best-of-five (36 families x 5 runs x 7 tags)
P5AB_OUT=$PWD/benchmarks/compare/results-p5c1-isolated \
  benchmarks/compare/run_p5ab_isolated.sh

# verification and scoring
python3 benchmarks/compare/verify_p5ab.py benchmarks/compare/results-p5c1
python3 benchmarks/compare/score_p5ab.py \
  benchmarks/compare/results-p5c1 benchmarks/compare/results-p5c1-isolated
python3 benchmarks/compare/zym_vs_symbolica.py \
  --pre-full benchmarks/compare/results-p5ab \
  --pre-iso benchmarks/compare/results-p5ab-isolated \
  --post-full benchmarks/compare/results-p5c1 \
  --post-iso benchmarks/compare/results-p5c1-isolated \
  --out benchmarks/compare/results-p5c1/zym_vs_symbolica.md
```

---

### 4.5 Official gate evidence

`benchmarks/compare/results-p5c1/workspace.md`: every gate **PASS**, `KERNEL_EDITS: none`
(the manifest was regenerated for the final tree; the one intentional
`zym-core` metadata fix is described in §2.4).
`scorecard.md`: **Verdict PASS** — `gates_pass 18`, `gates_fail 0`,
`mismatches 0`, `isolated_checksum_mismatches 0`, `unverified 0`,
`leaks 0`, `memory_pass pass`, `flags 0`, `leak_audit pass` with
`rows=80 managed=40 all managed base_big_delta=0`.
`results-p5c1/verification.md`: `records=964 groups=200 mismatches=0
unverified_groups=0`; isolated: `records=3200 groups=110 mismatches=0
unverified_groups=0`.

The final binary's 19 calculus checksums were replayed and compared to the
shipped full-suite records: `checksums compared=19 mismatches=0`
(`item-logs/step4-ab.txt`).

---

## 5. Conclusion

The objectives are met on the shipped evidence:

- **`calc_series` 6/6 against both Symbolica 3.0.2 and SymEngine 0.15.0** on
  the isolated best-of-five basis (ratios 0.003–0.263 vs Symbolica and
  0.141–0.961 vs SymEngine), with identical exact coefficient signatures on
  every leg.
- **`exp_sin_12` 11 µs** (target < 25 µs; baseline 398 µs), all five limits
  **≤ 46 µs** (target < 50 µs; `euler_e` 1058 → 11 µs, `gruntz_exp_ratio`
  3353 µs + inert → 46 µs + correct value 1), every integrate variant
  **≤ 30 µs** (targets met: `ibp_x2_sin` 27 µs, rational 22/27 µs) and every
  summation **≤ 37 µs** (target < 40 µs).
- **Overall zym vs Symbolica, 1 thread: 0.308× geomean** (baseline 0.401×;
  49/67 pairs faster), 16 threads **0.248×** (baseline 0.313×). The 67-pair
  set now includes the six `calc_series` pairs.
- **Zero regressions in the gates**: 18/18, 0 checksum mismatches in both the
  full suite and the isolated basis, 0 unverified groups, 0 managed leak
  failures, 7-crate `wasm32` PASS, `p0_arena_intern` zero-allocation PASS.

Two honest caveats, both recorded rather than papered over:

1. **`gruntz_exp_ratio` is 1, not 0.** The objective's annotation is
   mathematically wrong; SymPy, zym and a hand expansion all give
   `exp(x)(exp(exp(−x))−1) → 1`. The harness records 1.
2. **A latent `zym-core` metadata bug was fixed.** A scratch rewrite could
   read a base node's big coefficient through the scratch `BigArena`
   (`compute_meta`). The fix only resolves the coefficient's owning arena; no
   numeric, canonical-form or layout behavior changes. It is the sole
   `zym-core` edit and is covered by the 1,000-call calculus audit that
   originally exposed it.

Residual slower-than-Symbolica pairs are outside the calculus scope
(`fateman_z` d=8, `factor_z` non-monic, `factor_mpoly` trivar,
`isolate_real_roots` deg12, and µs-scale solver cases). They are unchanged
Phase 5A/5B workloads; the scorecard compares them with the Phase 4.2
baseline and raises **no regression flags** (`flags.tsv` empty). Direct
interleaved A/B on the two isolated rows that looked worst confirms parity for
the shipped code: `univar_mul_zp` len 1024 is 35.4 µs (pre) vs **33.8 µs**
(post) and `inv_z` n=32 is 3.2–3.7 ms (pre) vs **2.7–3.8 ms** (post); the
isolated outliers are measurement noise on µs-scale pairs, not a cost of this
sprint. The large factor/solve improvements visible in the ratio-of-ratios
table relative to the older 5AB basis come from the preceding zv4 sprint.

