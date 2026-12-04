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
| `integrate/definite/contour.rs` | Fourier-rational residues, Dirichlet sinc, Frullani |
| `integrate/special_values.rs` | canonical `Special`/`Const` construction and exact value reduction |

## Special functions

`zym-core` already had `SpecialId::{Gamma, Beta, Digamma, PolyGamma, Zeta,
Polylog, ...}` and `ConstId::{EulerGamma, Catalan}`; no layout change was made
(`Node8 == 8 B`, `ExtNode == 16 B`, `Instr8 == 8 B` assertions still hold).

* Exact reductions: `zeta(2n)` via Bernoulli numbers, `Gamma` at positive
  integers/half-integers, `digamma`/`polygamma` at integers, halves, quarters
  and thirds (including `psi^(1)(1/4) = pi^2 + 8G`), and Dirichlet beta at odd
  integers.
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
   `x = tan(theta)` King on `[0,1]`, reciprocal `x -> 1/x` on `[0, oo)`, and
   the log-sine/beta reductions.
2. **Beta/Gamma** — trig Beta with `(ln sin)^j (ln cos)^k`, Gaussian kernel
   `x^(p-1) e^(-a x^b) (ln x)^k`, and Type-II algebraic Beta
   `x^(p-1)(ln x)^k/(1+a x^b)^q`. Derivatives are taken exactly with a
   polynomial representation in polygamma atoms.
3. **Series/Euler** — `int_0^1 x^(a-1)(ln x)^k/(1 ± x^b)`, Bose–Einstein and
   Fermi–Dirac integrals, and the Vălean/log-product Euler-sum table.
4. **Contour/Fourier** — `cos/sin` over rational quadratics, repeated poles,
   sinc and Frullani.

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

## Tests

`crates/zym-calculus/tests/advanced_definite.rs` covers the full Batch I2
corpus: user targets, symmetry/King, Beta/Gamma, series/Euler, contour/sinc/
Frullani, divergence honesty, parametric assumptions and a 200-call zero-leak
audit. Non-oscillatory families are additionally cross-checked against an
independent double-exponential (tanh–sinh) quadrature at `1e-10`; the
Fourier/sinc cases are compared against their exact analytic values because a
plain DE rule aliases the phase of a conditionally convergent oscillatory
integrand. `special_values.rs` has exact-reduction unit tests to 12 digits.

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
| `ln(sin x)` on `[0, pi/2]` | 169 |
| `1/2 ln^2 x/(1-x)` (zeta(3)) | 265 |
| `(ln sin)^2` Beta | 271 |
| Gaussian full line | 134 |
| `ln x/(1-x)` | 165 |
| `atan(x)/x` | 196 |
| `x^3/(e^x-1)` | 288 |
| `cos(2x)/(x^2+9)` | 3596 |
| Frullani exponential | 160 |

## Gate results

* `cargo fmt --all --check` — clean.
* `cargo check --workspace --all-targets` — 0 warnings.
* `cargo test --workspace` debug/release — 0 failures.
* `cargo test --doc -p zym` — 9/9.
* 11-crate `wasm32-unknown-unknown --no-default-features` — 0 warnings,
  0 `wgpu`/`rayon` in the normal graph.
* `zym-wasm` full/simd and circuit-lite/simd Node suites pass; Micro-JIT
  unchanged below `0.75 ms`.
* `cargo bench --bench arena_intern` zero-allocation checks pass.
* `cargo run --release -p zym --example circuit_bode` < 0.25 ms.
* `zym-py` wheel rebuilt; pytest suite and `SweepSession.run_params` unchanged.
* `Cargo.lock` unchanged.
