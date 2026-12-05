# Batch R2-Fast / R2-Fast+ — probe-first hidden-zero engine

Date: 2026-12
Scope: `crates/zym-core/src/node.rs` + `arena.rs` (feature bits, uid /
scratch-epoch hook), `crates/zym-rules/src/algebra/hidden_zero.rs` (new),
`crates/zym-rules/src/fxhash.rs` (new), wiring in
`crates/zym-rules/src/algebra.rs`, `crates/zym/src/expr.rs`
(`is_zero_symbolic`), benchmarks in `benches/rational_perf.rs`, regression
tests in `crates/zym-rules/tests/rational_algebra.rs` and
`crates/zym/tests/algebra_facade.rs`.

## 1. Why

`1dffeac` collapsed hidden zeros by expanding every non-flat numerator of at
most 512 operations. That left two problems:

1. a hard scale cliff at 512 ops: symmetry-style `(X - X) / c` entries with a
   larger `X` were still misclassified as coprime (wrong answer, not slow);
2. a blind `expand` on normal non-zero coprimes (`((a+b+c)^3*(d+e))/(f*g)`),
   which paid the distribution cost even though nothing could cancel.

Batch R2 replaces the patch with a probe-first engine. A non-zero `F_p` image
is an exact proof (ring homomorphism); a zero image only gates exact
certification. Normal coprime rationals perform no arena writes.

R2-Fast+ then removes the remaining wall-clock cost on large hidden zeros and
shared-DAG matrices:

1. an O(1) denominator-free bypass in `as_numer_denom_flat`, driven by two
   propagated `FeatFlags` (`HAS_RAT`, `HAS_NON_POS_INT_POW`) plus
   `HAS_UNEXPANDED`, and a scratch-free read-only split for `num * den^-1`;
2. depth-ordered top-down shell peeling in the linear stage, so shared
   subexpressions cancel at their outermost `Add` node;
3. FxHash in the hot `ExprId` maps, narrowed active lanes, one-pass flat-`Add`
   evaluation, and TLS caches for proven-zero linear outcomes and the Stage 0
   flag.

## 2. Design

| Stage | Work | Arena allocation |
|---|---|---|
| 0 | `has_unexpanded_terms`: propagated `HAS_UNEXPANDED` flag, TLS-cached | 0 |
| 1 | single-pass `F_p` probe (7 denominator atoms + base lane, only active lanes evaluated), 61-bit Mersenne modulus, Bloom-gated 4K-slot TLS subgraph cache | 0 |
| 2a | top-down shell peeling over strictly decreasing `n_ops` (TLS max-heap), exact `i128` rationals, proven-zero TLS cache | 0 |
| 2b | structural monomial power / division through `Add`/`Mul`/`Pow` | scratch only when reducing |
| 3 | on-demand `MPoly` conversion + min-exponent + exact content-GCD division | scratch, on zero-gated path |

Cache keys are `(arena.uid(), epoch, expr_id, prime)` with `epoch = 0` for
immutable base nodes and the arena's scratch generation for scratch nodes.
Scratch resets bump the epoch; the private-arena reset assigns a fresh uid
(its base region is cleared), so scratch/base id reuse can never alias a stale
fingerprint.

`HAS_RAT` is set on `Op::Rat`; `HAS_NON_POS_INT_POW` on any `Pow` whose exponent
is not a positive integer constant; `HAS_UNEXPANDED` on a `Mul` over an `Add`
and on a positive `Pow` whose base is an `Add`/`Mul`/`Pow`. All three propagate
through the existing bottom-up `feat_mask` OR. `as_numer_denom_flat` returns
`(expr, 1)` in O(1) only when the subtree is denominator-free and already
distributed; otherwise it still expands once or enters the rational split.
The `num * den^-1` fast split calls a read-only probe that may return only
`Coprime` (non-zero image) or `Zero` (after exact linear/MPoly gating), so it
never interns a scratch node on the normal path.

## 3. A/B benchmark

Same `benches/rational_perf.rs` section (`-- r2`) run on three trees:

- Before: `1dffeac` (the `<= 512 ops` expand patch), worktree `/tmp/zym-r1`;
- R2-Fast: commit `e1c0840`;
- R2-Fast+: this batch.

Environment: AMD Ryzen 7 255, rustc 1.102.0-nightly, `cargo bench` release
profile, `auto_iters` targeting ~0.15 s per case (mean of the timed run).

| Workload | Before `1dffeac` | R2-Fast | R2-Fast+ | Note |
|---|---:|---:|---:|---|
| flat rational `(a*x^2+b*x+c)/d` | 2.218 µs | 2.082 µs | **0.506 µs** | O(1) bypass, no scratch scope |
| medium `((a+b+c)^3*(d+e))/(f*g)` | 35.742 µs | 3.768 µs | **1.832 µs** | probe proves coprime |
| large `((a+b+c+d+e)^12)/(f*g*h)` | 20 521.9 µs | 3.106 µs | **0.652 µs** | probe proves coprime |
| 2 500-op hidden zero `(X-X)/c` | 515.6 µs | 1 149.3 µs | **0.169 µs** | Before **wrong** (`NOT cancelled`); both later trees exact 0 |
| 16×16 shared-DAG scan (256 entries) | 23 658.9 µs | 32 039.6 µs | **2 118.9 µs** | Before `zero=0/128` (**wrong**); later `zero=128/128` |
| `2*S - 2*S` / `c` | — | — | **0.004 µs** | folds structurally; exact 0 |
| `(1/2)*S - (1/2)*S` / `c` | — | — | **0.004 µs** | folds structurally; exact 0 |
| `2*(X+Y) - 2*X - 2*Y` / `c` | — | — | **0.174 µs** | one-level shell peel; exact 0 (first call ~1.2 ms, warm average shown) |

R2-Fast+ versus R2-Fast: hidden zero **≈6 800×**, shared-DAG scan **≈15.1×**
(≈11.2× versus the wrong `1dffeac` answer), flat rational **4.1×**, medium
coprime **2.1×**, large coprime **4.8×**. The 2 500-op case is O(1) after the
first call thanks to the proven-zero TLS cache; the scan is dominated by the
one-pass flat-`Add` probe over 500 terms (≈11 µs per non-zero entry, ≈6 µs per
zero entry).

### Zero-explosion stress cases (cold `is_zero_symbolic`, release)

| Case | Measured | Gate |
|---|---:|---|
| `((a+b+c+d+e)^50)/(f*g*h)` | **71.6 µs** | < 1 ms |
| `((a+b)^20*(c+d)^20)/(e*f)` | **57.9 µs** | < 1 ms |

Measured with `cargo test -p zym-rules --release --test rational_algebra --
--nocapture --test-threads=1` on the final tree. Unoptimized test builds are
roughly 60× slower; the test enforces the 1 ms budget in release builds and a
50 ms sanity bound under `cfg(debug_assertions)` so the mandatory debug test
run stays green.

## 4. Correctness gates

`crates/zym-rules/tests/rational_algebra.rs` (28 tests):

- original bug and variants: `(a+b-(a+b))/c`, exact `1/3` coefficients,
  `sin/cos/exp` lexical cancellation;
- 3 000-op linear hidden zero; `((a+b+c+d)^4 - expanded)/(R1*C1)` via MPoly;
- 256-entry shared-DAG 16×16 pattern (128 zero / 128 non-zero);
- `(c*(a+b)^8 - c*d)/c` structural division; `((a+c)^4-a^4)/c` exact
  certification + multiply-back check; `+1` coprime stays unexpanded;
- 10-symbol denominator (8-lane chunking, cancels `v9` only);
- `(a+b+c+d+e)^50/(f*g*h)` and `(a+b)^20*(c+d)^20/(e*f)` non-zero fast;
- bad-prime retry (`1/(2^61-1)` coefficient);
- TLS cache ABA across `reset_scratch` and across arenas, both directions;
- 200 mixed calls leave `scratch_node_count == 0` / `scratch_ext_count == 0`;
- nested shared shells `2*(X+Y)-2*X-2*Y` and `(1/2)*(X+Y)-...` with 2 500-op
  `X, Y` cancel exactly;
- mixed linear + non-linear zero `(X-X+(a+b)^2-a^2-2ab-b^2)/c` hands off to
  Stage 3 and returns 0;
- negative powers `(1/x+1/y-(1/x+1/y))/c` and `(1/x+a)/c` prove the
  `HAS_NON_POS_INT_POW` bypass never skips a real nested denominator.

`crates/zym/tests/algebra_facade.rs`:

- `(sin(x)^2+cos(x)^2-1)/c` and
  `(sin(x)+cos(x)-(sin(x)+cos(x)))/exp(x)` remain symbolic zeros (the
  transcendental fallback runs `simplify`, not just `rat_normal`);
- `(a+b-(a+b))/c` is zero; `+1` is not.

Both test files pass in debug and release.
