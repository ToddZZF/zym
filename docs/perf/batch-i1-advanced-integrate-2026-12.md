# Batch I1 — Advanced Symbolic Integration (December 2026)

## Summary

`crates/zym-calculus` was upgraded from the Phase 5C four-tier integrator to a
bounded, verification-gated symbolic engine. The public API is unchanged:

```rust
integrate(arena, expr, var) -> ExprId
definite_integrate(arena, expr, var, lo, hi) -> ExprId
```

All solvable corpus entries return exact closed forms; non-elementary inputs
return the canonical inert `ExtKind::Integral` node. No new external crates were
added (`Cargo.lock` unchanged).

## Architecture

`src/integrate/` is split into focused modules:

| Module | Responsibility |
|---|---|
| `mod.rs` | pipeline, work/deadline budgets, depth caps, panic guard |
| `table.rs` | elementary table and dense polynomial primitives |
| `rational.rs` | Hermite + square-free + Rothstein–Trager; real biquadratic quartics over `Q(sqrt(d))` |
| `substitute.rs` | literal `u`-substitution + bounded kernel inversion (`x = phi(u)`) |
| `radical.rs` | Möbius radicals (single and split `sqrt(N)/sqrt(D)`), Euler 1/2/3, Chebyshev binomials, direct `P sqrt(q)` / `P/sqrt(q)` / `P/q^(3/2)` reductions |
| `trig.rs` | product-to-sum, odd/even powers, sec/csc/tan/cot reductions, Weierstrass + `t = exp(u)` rationals |
| `ibp.rs` | generalized LIATE with arbitrary integrable `dv`, cyclic `P e^(ax) sin(bx)`, hyperbolic cyclic forms |
| `risch.rs` | exponential RDE `y' + u' y = R`, logarithmic derivative search, bounded algebraic-tower derivative matching |
| `verify.rs` | exact certification, real-domain radical normalisation, multi-radical normal forms, 5-point numeric fallback |
| `definite.rs` | pole guard and termwise endpoint limits |

## Correctness gate

Every non-trivial candidate must pass one of:

1. `rat_normal(simplify(diff(F) - f)) == 0` (with trig Fu/trigsimp and
   `radsimp`/`powdenest`);
2. an exact multivariate normal form modulo `sigma_i^2 = q_i` for up to three
   radicals (used for nested radicals, split radicals and the real quartic);
3. a Weierstrass/exponential pullback that turns the identity into a rational
   one in `t`;
4. for split-radical Möbius and real biquadratic outputs, five interior-point
   numerical parity checks at `1e-9` relative tolerance.

Adversarial inputs are bounded by a deterministic step budget (`15_000`), an
expression-size ceiling (`3_000` ops) and a 300 ms wall-clock deadline per
public call. Pure exponential RDEs with no rational solution are rejected
immediately (Risch structure theorem), so `exp(-x^2)`, `exp(x)/x`, `exp(x^3)`
return inert in microseconds.

## Real-domain radical normalisation

Inside integration/verification only (the global simplifier keeps its
conservative branch behaviour):

* `sqrt(1/u) -> 1/sqrt(u)`;
* `sqrt(N/D) -> sqrt(N)/sqrt(D)`;
* `q^(n/2) -> sqrt(q)^n`;
* `q^a * sqrt(q)^b -> sqrt(q)^(2a+b)` within a product;
* `sqrt(q)^2 -> q`.

This is what lets `asin(sqrt(x-1)/sqrt(x))` differentiate and certify cleanly.

## Split-radical Möbius

`sqrt(a x + b)/sqrt(c x + d)` is recognised as a single kernel `u`; squaring
gives `u^2 (c x + d) = a x + b`, hence the same inverse
`x = (b - d u^2)/(c u^2 - a)`. For the addendum target this transforms

```text
asin(sqrt(x-1)/sqrt(x)) dx  ->  asin(t) * 2t/(1-t^2)^2 dt
```

which the generalized IBP and the `q^(-3/2)` reduction close as
`x asin(sqrt(x-1)/sqrt(x)) - sqrt(x-1)`.

## Performance (release, `cargo bench --bench advanced_integrate`)

| Case | µs / iter |
|---|---:|
| nested `exp(2x) atan(sqrt(e^x-1))` | 643 |
| `1/(1+sqrt x)` | 31 |
| `sqrt(x^2+1)` | 104 |
| `1/(x^4+1)` | 42 |
| `x^3 sqrt(1+x^2)` | 144 |
| `1/(1+sin x)` | 896 |
| `1/(2+cos x)` | 786 |
| `1/(sin x cos x)` | 1056 |
| real quartic `1/(x^4+1)` (rational tier) | 41 |
| `x^2 atan(x)` | 81 |
| `x exp(x)/(x+1)^2` | 51 |
| `asin(sqrt(x-1)/sqrt(x))` | 939 |
| non-elementary `exp(-x^2)` rejection | 20 |

The full advanced corpus (38 solvable + 7 non-elementary) completes in a few
milliseconds in release.

## Definite integrals

Verified values:

| Integral | Value |
|---|---|
| `int_0^ln2 exp(2x) atan(sqrt(e^x-1)) dx` | `pi/2 - 2/3` (≈ 0.90413) |
| `int_0^(pi/2) 1/(2+cos x) dx` | `pi/(3 sqrt 3)` |
| `int_0^1 sqrt(1-x^2) dx` | `pi/4` |
| `int_0^oo 1/(x^4+1) dx` | `pi/(2 sqrt 2)` |
| `int_1^2 asin(sqrt(x-1)/sqrt(x)) dx` | `pi/2 - 1` |

Note: the batch specification quoted `pi - 2/3` for the first integral; direct
numerical quadrature and the certified primitive both give `pi/2 - 2/3`
(the `1/2` factor in front of `exp(2x) atan(...)` is easy to drop). The test
suite encodes the mathematically correct value.

## Workspace gates

* `cargo fmt --all --check`
* `cargo check --workspace --all-targets` — 0 warnings
* `cargo test --workspace` (debug & release)
* `cargo test --doc -p zym` — 9/9
* 11-crate `wasm32-unknown-unknown --no-default-features` builds with 0 warnings
* `zym-wasm` feature matrix; `circuit-lite` has no `zym-calculus`/`zym-groebner`
* `cargo bench --bench arena_intern` — 0 allocations on the cache-hit path
* `cargo run --release -p zym --example circuit_bode`
* `cargo test -p zym-calculus` zero-leak audit: scratch nodes/exts 0, base BigVals and symbols unchanged after 200 advanced calls.

## Gate results (this run)

* `cargo fmt --all --check` — clean.
* `cargo check --workspace --all-targets` — 0 warnings.
* `cargo check -p zym-circuit --target aarch64-unknown-linux-gnu` — 0 warnings.
* `cargo test --workspace` (debug) and `--release` — 0 failures.
* `cargo test --doc -p zym` — 9/9.
* 11-crate `wasm32-unknown-unknown --no-default-features` — pass, 0 warnings, 0 `wgpu`/`rayon` in the normal dependency graph.
* `zym-wasm` full baseline/simd: **163/163** checks each; circuit-lite baseline/simd: **65/65** each; Micro-JIT 100k×3 SoA **0.691 / 0.694 ms** (< 0.75 ms).
* Facade smoke test: `zym-py` and `zym-wasm` both return
  `exp(x)^2*atan(sqrt(exp(x)-1))/2 - sqrt(exp(x)-1)/3 - sqrt(exp(x)-1)*exp(x)/6`
  for the target integrand (equivalent to the certified closed form).
* `zym-py` release wheel rebuilt; `pytest crates/zym-py/tests/` — **170 passed**, no `sympy`/`mpmath` runtime imports; `SweepSession.run_params` 100k — **0.115 ms** (< 0.40 ms).
* `cargo bench --bench arena_intern` — zero-allocation checks pass.
* `cargo run --release -p zym --example circuit_bode` — 100k×3 sweep **0.097 ms** (< 0.25 ms).
* `Cargo.lock` unchanged.
