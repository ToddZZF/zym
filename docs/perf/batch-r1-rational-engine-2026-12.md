# Batch R1 — Native opaque-atom rational engine & factored-denominator LCM

Date: 2026-12
Scope: `crates/zym-rules/src/algebra.rs`, one supporting constructor in
`crates/zym-poly/src/mpoly.rs`, new benchmark `benches/r1_rational_perf.rs`,
new regression gate `crates/zym-rules/tests/r1_rational_perf.rs`.

## 1. What was slow (measured before editing)

The gravitational-physics benchmark (`Gravica` + Zym adapter) runs every
algebraic stage through `simplify(e) = cancel(together(e))`. Two problems
dominated:

1. `together` expanded every denominator and then ran the multivariate
   factorizer once per distinct denominator. For FLRW this was 91 % of the
   stage budget; for Kerr/RN the expanded denominators made the polynomial
   conversion and GCD effectively hang.
2. `cancel` / `rat_normal` / `together` treated function applications
   (`sin(t)`, `a(t)`, `Derivative(a(t), t)`, `exp(x)`) as non-polynomial. They
   fell back to expansion and never cancelled the common factor.

`benches/r1_rational_perf.rs` reproduces the Gravica pipeline (metric inverse,
Christoffel first/second kind, Ricci, and the 854-call FLRW simplify loop) in
Rust. Baseline on the pre-batch tree (`HEAD` = `52afd37`), release build:

| Workload | Before |
|---|---:|
| FLRW 854-call `together+cancel` loop | **85.8 ms** (≈ 97 µs/call) |
| FLRW `christoffel` first kind (40 calls) | 3.90 ms |
| FLRW 4×4 `metric_inverse` | 12.77 ms |
| Schwarzschild first / second kind | 0.324 / 0.386 ms |
| RN first / inverse / second kind | 0.688 / 0.797 / **513.3 ms** |
| RN Ricci `R_tt + R_rr` | 1.051 ms |
| Kerr `A/(Σ²Δ) + B/(ΣΔ²)` simplify | **258.3 ms** |
| Kerr metric inverse / Christoffel | **> 90 s (timeout)** |
| `cancel((sin(t)^2-1)/(sin(t)-1))` | 8.47 µs |
| `cancel((a(t)^2-1)/(a(t)-1))` | 11.32 µs |
| `cancel` derivative ratio | 23.87 µs |
| `rat_normal` FLRW `a''/a` | 6.18 µs |
| `together` tiny polynomial | 2.99 µs |
| `cancel` tiny polynomial | 3.79 µs |
| `together` single monomial fraction | 38.45 µs |

Stage trace (`ZYM_STAGE_TRACE=1`) for the FLRW loop: 64.6 ms of the 71.5 ms
was `together`, of which **58.7 ms was `factor_multivariate_z`** (≈ 970 µs per
denominator), plus 8.1 ms of full expression expansion. The Kerr case put
188 ms/call into `cancel`'s `MPoly`/fallback expansion of the factored
denominator.

## 2. Implementation

### 2.1 Native opaque atoms (zero symbols, zero `xreplace`)

`atom_generators` walks the DAG once and produces a dense generator list:

* every real symbol (sorted by name), then
* every maximal opaque atom: `Op::Fun` (built-in and `0xF` custom functions),
  `Op::Ext` (π, e, i, RootOf, Parallel, floats, ...) and any `Op::Pow` whose
  exponent is not an integer (sorted by `ExprId`).

The new `MPoly::from_dag_atoms_in` (in `zym-poly`) matches symbol generators by
symbol identity and atom generators by their hash-consed `ExprId`. Atom
subtrees are treated as one indeterminate and never inspected; a node inside
an atom that is also reachable outside is still converted when rational, and
otherwise skips only that parent. `MPoly::to_dag` already accepts arbitrary
generator expressions, so the round trip emits the original `ExprId` directly.
No temporary symbol is interned and no `xreplace` runs.

### 2.2 `together`: factored-denominator structural LCM

* **Fast exits**: one budgeted, allocation-free shape scan (`poly_shape`)
  answers “no denominator”, “already flat”, “has rational coefficient”,
  “has negative power” in a single pass. A flat polynomial or a single flat
  quotient returns the input; a 45-term polynomial costs ~0.29 µs and a tiny
  polynomial ~66 ns.
* **Denominator-preserving expansion** (`expand_for_together`): numerators
  distribute normally, but the base of a negative power is a denominator
  factor and keeps its shape. `Σ = r² + a²cos²θ` and `Δ = r² - r_s r + a²`
  stay `Σ`, `Σ²`, `Δ`, instead of being expanded into large polynomials.
* **Factor maps**: each term is split into a numerator, a numeric denominator
  and a `SmallVec<[(ExprId, u32); 8]>` of hash-consed factor bases with
  multiplicities. The common denominator is the factor-wise maximum; identical
  denominators merge with one `u32` comparison; each numerator is multiplied
  only by the missing powers. The denominator product is never expanded and no
  multivariate factorization or GCD runs on the hot path.
* **Sign normalization**: `1 - x` and `x - 1` map to the same positive-leading
  key with a sign flip on the numerator (`-1 - k r²` vs `1 + k r²` likewise).
  The structural negation distributes over sums, so the key is canonical.
* The only factorization is the exact `a² - b² = (a - b)(a + b)` rewrite,
  which keeps `1/(x-1) + 1/(x²-1)` exact without invoking the factorizer.
* The old polynomial-factorization path is retained as a correctness fallback
  for shapes the splitter rejects.

### 2.3 `cancel` / `cancel_flat_pair`

* Zero-cost polynomial exit (`poly_shape → flat`): no `ScratchScope`, no
  `MPoly`, no GCD.
* Pre-scratch exact pass in the input’s own region:
  * **monomial denominator** (`a(t)^2 r^2 sin(θ)^2`, `x y z`): every numerator
    term is flattened into a monomial factor map; the exact common monomial is
    subtracted in one linear scan. No `MPoly`, no `zym_factor::gcd`.
  * **difference of squares**: `(sin(t)² - 1)/(sin(t) - 1)` and
    `(x² - 1)/(x - 1)` factor structurally and cancel by `ExprId`.
* **Factored-denominator trial division**: for a product denominator each
  distinct factor is tested individually with `MPoly::divides`; a match
  decrements that factor’s exponent and keeps the denominator factored. Only
  a small pair falls through to the exact GCD; a large pair keeps the
  factored denominator (never expands it).
* Small single-sum denominators also try one exact trial division before the
  GCD, so the legacy guard behaviour (`SkippedOpsLimit`, `SkippedTermsLimit`)
  is preserved for large inputs.
* `rat_normal` / `as_numer_denom_flat` use the same atom generators, a flat
  quotient split without the recursive memo, and the same monomial /
  factored cancellation. `denominator_is_negative` avoids MPoly for
  leaf/product/power shapes.

### 2.4 `factor_expr` and expansion

`factor_expr` now uses the same atom generators instead of creating
`__zym_aux_*` symbols and running `substitute_nodes`; `factor_squarefree_expr`
is unchanged. `expand` gained a flat fast exit and a single memoised
bottom-up pass in the scratch region (the old path allocated a `RuleDb` and
re-ran the rewriter up to five times).

## 3. Results (release, same benchmark)

Representative numbers; the machine is shared, so ±10–20 % run-to-run is
normal. “After” is the median of two low-load runs.

| Workload | Before | After | Speedup |
|---|---:|---:|---:|
| FLRW 854-call loop | 85.8 ms | **1.26 ms** | **68×** |
| FLRW first / second kind | 3.90 / 2.22 ms | 0.183 / 0.096 ms | 21× / 23× |
| FLRW 4×4 metric inverse | 12.77 ms | **0.243 ms** | **53×** |
| Schwarzschild first / second | 0.324 / 0.386 ms | 0.081 / 0.084 ms | 4.0× / 4.6× |
| RN first / inverse / second | 0.688 / 0.797 / 513.3 ms | 0.176 / 0.208 / 0.213 ms | 3.9× / 3.8× / **2400×** |
| RN Ricci `R_tt + R_rr` | 1.051 ms | 0.099 ms | 10.6× |
| Kerr `A/(Σ²Δ)+B/(ΣΔ²)` | 258.3 ms | **0.31 ms** | **~830×** |
| Kerr first / inverse / second | 10.0 ms / >90 s / >90 s | 3.31 / 4.94 / 12.52 ms | ≥3× / **no hang** |
| `cancel` sin / a(t) / exp | 8.47 / 11.32 / 8.40 µs | 0.63 / 0.63 / 0.70 µs | 13× / 18× / 12× |
| `cancel` derivative ratio | 23.87 µs | 5.18 µs | 4.6× |
| `rat_normal` FLRW `a''/a` | 6.18 µs | 0.70 µs | 8.8× |
| `together` tiny polynomial | 2.99 µs | **66 ns** | 45× |
| `cancel` tiny polynomial | 3.79 µs | **67 ns** | 57× |
| `together` 45-term polynomial | 13.57 µs | 0.29 µs | 47× |
| `together` monomial fraction | 38.45 µs | **0.15 µs** | 263× |
| `cancel` monomial fraction | 19.90 µs | 0.67 µs | 30× |
| `rat_normal` idempotent | 17.66 µs | 2.0 µs | 8.8× |

The FLRW 854-call target (<5 ms) is met with a ~4× margin; the Kerr/RN
targets (“milliseconds, no hang”) are met by a wide margin.

After the overhaul the same stage trace shows `together` at 0.34 µs/call
(0.327 ms for 960 calls) and **zero `factor_multivariate_z` calls** from the
854-call loop. The remaining 60 exact-GCD calls are the small unfactored
single-sum denominators that genuinely need the polynomial GCD; they total
0.32 ms.

## 4. Correctness

`crates/zym-rules/tests/r1_rational_perf.rs` covers:

* native opaque-atom cancellation for `sin(t)`, `a(t)`, `Derivative(a(t), t)`
  and `exp(x)` (exact DAG results, plus a symbol-table-length assertion
  proving no temporary symbols were registered);
* `1/(1-x) + 1/(x-1) = 0` with zero GCD calls;
* the Kerr factored denominator staying `Σ² Δ²` (structural assertions) and
  `(Σ Δ P)/(Σ³ Δ²) = P/(Σ² Δ)` cancelling by trial division;
* the FLRW Ricci component reducing to `-3 a''/a` natively and
  `rat_normal(rat_normal(e)) == rat_normal(e)` on all opaque/nested cases;
* independent f64 evaluation at deterministic points for Schwarzschild, FLRW,
  RN and Kerr expressions (original vs rewritten), and a scratch-promotion /
  zero-symbol-pollution check.

All existing `zym-rules`, `zym-poly`, `zym-linalg`, `zym-calculus`, `zym`,
`zym-wasm` and `zym-py` gates pass (see §5).

### Direct Gravica A/B (`~/Code/gravica`)

The adapter’s Python lifting hack (`together/cancel` wrap, temporary symbols,
`xreplace`) was compared against native Zym on the same metrics. Timings are
the Gravica `m.inverse` and `ChristoffelSymbols(m).second_kind` properties:

| Metric | Adapter (lift) | Native (no lift) | Strings equal |
|---|---:|---:|---|
| FLRW metric inverse | 0.812 ms | **0.293 ms** | yes |
| RN metric inverse | 0.486 ms | **0.267 ms** | yes |
| Kerr metric inverse | 3.944 ms | **2.897 ms** | yes |
| FLRW Christoffel 2nd | 1.096 ms | **0.581 ms** | yes |
| RN Christoffel 2nd | 1.036 ms | **0.641 ms** | yes |
| Kerr Christoffel 2nd | 13.459 ms | **8.599 ms** | yes |

Every one of the 16 inverse components and 64 Christoffel components is
string-identical between the two modes, so dropping the adapter’s lifting is
safe. (One Gravica test, `test_kerr_reduces_to_schwarzschild`, still fails in
the adapter’s `Expression.replace` shim because `S("a")` is a callable proxy;
that limitation is in the Python adapter, independent of the rational
engine.)

## 5. Guardrails

Unchanged: `size_of::<Node8>() == 8`, `size_of::<ExtNode>() == 16`,
`size_of::<Instr8>() == 8`; no new external crates (`Cargo.lock` unchanged);
`p0_arena_intern` 0 allocations; `examples/circuit_bode` < 0.25 ms;
Python `SweepSession.run_params` 100k RLC < 0.40 ms; wasm32
`--no-default-features` has `wgpu == 0` / `rayon == 0` and 0 warnings;
`cargo fmt --all --check`, `cargo check --workspace --all-targets` and
`cargo test --workspace` (debug + release) are clean.

The only non-`zym-rules` production change is the additive
`MPoly::from_dag_atoms_in` constructor, which reuses the existing conversion
machinery and leaves `from_dag_in`’s error semantics untouched.
