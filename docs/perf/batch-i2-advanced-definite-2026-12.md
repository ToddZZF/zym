# Batch I2 — Advanced Definite Integration & Special Functions (December 2026)

## Summary

`definite_integrate` now closes the non-elementary definite integrals from the
Batch I2 corpus exactly, while keeping divergence and non-closed-form cases
honest. The public API is unchanged.

New modules:

| Path | Responsibility |
|---|---|
| `integrate/definite/mod.rs` | bounds normalization, pole guard, engine dispatch, FTC |
| `integrate/definite/symmetry.rs` | parity, King's property, tangent-map King, reciprocal inversion, self-similar log-sine reduction |
| `integrate/definite/beta_gamma.rs` | Beta/Gamma kernels with parametric log differentiation, Gaussian and algebraic half-line templates |
| `integrate/definite/series_euler.rs` | geometric log-rational series, Bose–Fermi integrals, Euler-sum table |
| `integrate/definite/contour.rs` | general Fourier-rational residues over real quadratic factors, Dirichlet sinc, Frullani |
| `integrate/special_values.rs` | canonical `Special`/`Const` construction and exact value reduction |

## Special functions

`zym-core` already had `SpecialId::{Gamma, Beta, Digamma, PolyGamma, Zeta,
Polylog, ...}` and `ConstId::{EulerGamma, Catalan}`; no layout change was made
(`Node8 == 8 B`, `ExtNode == 16 B`, `Instr8 == 8 B` assertions still hold).

* Exact reductions: `zeta(2n)` via Bernoulli numbers, `Gamma` at positive
  integers/half-integers, the reflection `Gamma(p) Gamma(1-p) = pi/sin(pi p)`
  (unit-tested on `Gamma(1/3) Gamma(2/3) = 2 pi/sqrt(3)`),
  `digamma`/`polygamma` at integers, halves, quarters and thirds (including
  `psi^(1)(1/4) = pi^2 + 8G`), and Dirichlet beta at odd integers.
* LaTeX accepts `\gamma` for Euler's constant, `G`/`\catalan` for Catalan's
  constant, and bare `\zeta`, `\digamma`, `\polygamma` special calls.
* `evalf_mp` now evaluates `EulerGamma`, `Catalan`, `Gamma`, `Zeta`,
  `Digamma`, `PolyGamma` and `Beta` at arbitrary precision:
  - Gamma: recurrence + Stirling series;
  - Zeta: Euler–Maclaurin;
  - Digamma/Polygamma: asymptotic expansion + recurrence;
  - Catalan: `(psi^(1)(1/4) - pi^2)/8`;
  - EulerGamma: `-psi(1)`.
* Verified examples: `zeta(3) = 1.20205690315959428539973816151...`,
  `G = 0.91596559417721901505460351493...`,
  `Gamma(1/2) = sqrt(pi)`.

## Four definite engines

1. **Symmetry** — odd/even on symmetric intervals, King's `f(x)+f(a+b-x)`,
   `x = tan(theta)` King on `[0,1]`, reciprocal `x -> 1/x` on `[0, oo)`, the
   self-similar log-sine reduction, and the log-sine/beta reductions.
2. **Beta/Gamma** — trig Beta with `(ln sin)^j (ln cos)^k`, Gaussian kernel
   `x^(p-1) e^(-a x^b) (ln x)^k`, and Type-II algebraic Beta
   `x^(p-1)(ln x)^k/(1+a x^b)^q`. Derivatives are taken exactly with a
   polynomial representation in polygamma atoms.
3. **Series/Euler** — `int_0^1 x^(a-1)(ln x)^k/(1 ± x^b)`, Bose–Einstein and
   Fermi–Dirac integrals, and the Vălean/log-product Euler-sum table.
4. **Contour/Fourier** — general rational Fourier transforms
   `e^(i a x) P(x)/Q(x)` on the full line, and their even halves on
   `[0, oo)`. `Q` is factored over `Z`; every factor must be a real quadratic
   with negative discriminant, and multiplicities up to 3 are supported.
   Residues are evaluated with exact truncated Taylor series in
   `Q(sqrt(disc))`, including the `(i a)^k/k!` terms from the exponential for
   repeated poles. Dirichlet sinc and Frullani remain dedicated templates.

Engines run before the indefinite FTC search so a non-elementary antiderivative
cannot consume the shared 300 ms deadline before a cheap template fires. The
existing deterministic step budget, expression ceiling and per-call deadline
still bound every call.

## Soundness / divergence

Strict guards reject non-convergent exponent ranges:

* `int_0^1 1/(1-x)`, `int_0^oo 1/x`, `int_-1^1 1/x^2`,
  `int_0^1 ln(x)/x`, `int_0^oo 1/(e^x - 1)` return `Infinity`/`NegInfinity`
  or stay inert — never a finite value.
* `int_0^1 e^(-x^2)` and `int_0^1 x^x` stay inert.
* Parametric `int_-oo^oo e^(-a x^2)` closes only when `a` is assumed positive;
  without the assumption it stays inert.
* The residue engine refuses (rather than guesses) real-axis poles,
  irreducible factors of degree other than 2, multiplicities above 3, and
  numerator degree `>=` denominator degree. On `[0, oo)` it fires only when
  the integrand is genuinely even, which is checked by an exact polynomial
  parity identity.

## Tests

`crates/zym-calculus/tests/advanced_definite.rs` covers the full Batch I2
corpus: user targets, symmetry/King, Beta/Gamma, series/Euler, contour/sinc/
Frullani, general shifted/product/order-3/non-monic residues, divergence
honesty, parametric assumptions and a 200-call zero-leak audit. Every numerical
case is cross-checked at `1e-10` against an independent double-exponential
(tanh–sinh) quadrature. Oscillatory cases use a finite DE part plus the exact
asymptotic Fourier tail; the test harness splits full-line cases into two
half-lines with their own tails. `special_values.rs` has exact-reduction unit
tests to 12 digits, including the Gamma reflection identity.

Cross-language parity (rebuilt `zym-py` wheel and `zym-wasm` full bundle):

```text
int_0^(pi/2) log(sin x) dx  ->  -log(2)*pi/2
                            ->  -1.08879304515180106525034444912
1/2 int_0^1 log(x)^2/(1-x)  ->  zeta(3)
                            ->  1.20205690315959428539973816151
```

Both facades return the exact forms and evaluate `zeta(3)` to 30 digits.

## Performance (release, `cargo bench --bench advanced_integrate`)

| Definite case | µs / iter |
|---|---:|
| `ln(sin x)` on `[0, pi/2]` | 6 |
| `1/2 ln^2 x/(1-x)` (zeta(3)) | 243 |
| `(ln sin)^2` Beta | 237 |
| Gaussian full line | 110 |
| `ln x/(1-x)` | 148 |
| `atan(x)/x` | 176 |
| `x^3/(e^x-1)` | 248 |
| `cos(2x)/(x^2+9)` | 3452 |
| `cos(2x)/(x^2+2x+5)` full line | 7407 |
| `cos(2x)/(x^2+1)^3` full line | 28789 |
| Frullani exponential | 139 |

## Gate results

* `cargo fmt --all --check` — clean.
* `cargo check --workspace --all-targets` — 0 warnings.
* `cargo test --workspace` debug/release — 0 failures. (The untracked local
  `crates/zym/tests/corpus_runner.rs` was skipped: it requires a
  `crates/zym/tests/corpus_data/` directory that is not present in this
  checkout.)
* `cargo test -p zym-calculus --test advanced_definite` — **9/9**, including
  full-line shifted/product/order-3/non-monic residues and the two refusal
  cases above.
* `cargo test --doc -p zym` — 9/9.
* 11-crate `wasm32-unknown-unknown --no-default-features` — 0 warnings,
  0 `wgpu`/`rayon` in the normal graph.
* `zym-wasm` full baseline/simd — **163/163** each; circuit-lite baseline/simd
  — **72/72** each; Micro-JIT 100k×3 SoA **0.6407 / 0.6396 ms** (< 0.75).
* `cargo bench --bench arena_intern` zero-allocation checks pass.
* `cargo run --release -p zym --example circuit_bode` — **0.116 ms**
  (< 0.25).
* `zym-py` 0.2.0 wheel rebuilt; pytest **170 passed**;
  `SweepSession.run_params` 100k — **0.099 ms** (< 0.40).
* `Cargo.lock` unchanged.
