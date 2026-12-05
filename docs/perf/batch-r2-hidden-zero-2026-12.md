# Batch R2-Fast — probe-first hidden-zero engine

Date: 2026-12
Scope: `crates/zym-core/src/arena.rs` (uid / scratch-epoch hook),
`crates/zym-rules/src/algebra/hidden_zero.rs` (new), wiring in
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

## 2. Design

| Stage | Work | Arena allocation |
|---|---|---|
| 0 | `has_unexpanded_terms`: one bounded scan over top-level terms | 0 |
| 1 | single-pass 8-lane `F_p` probe (7 denominator atoms + base lane), 61-bit Mersenne modulus, Bloom-gated 4K-slot TLS subgraph cache | 0 |
| 2a | exact linear accumulator (`Mul(const, Add)` distribution, `i128` rationals) | 0 |
| 2b | structural monomial power / division through `Add`/`Mul`/`Pow` | scratch only when reducing |
| 3 | on-demand `MPoly` conversion + min-exponent division | scratch, on zero-gated path |

Cache keys are `(arena.uid(), epoch, expr_id, prime)` with `epoch = 0` for
immutable base nodes and the arena's scratch generation for scratch nodes.
Scratch resets bump the epoch; the private-arena reset assigns a fresh uid
(its base region is cleared), so scratch/base id reuse can never alias a stale
fingerprint.

## 3. A/B benchmark

Same `benches/rational_perf.rs` section (`-- r2`) run on two trees:

- Before: `1dffeac` (the `<= 512 ops` expand patch), worktree `/tmp/zym-r1`;
- After: the R2-Fast working tree.

Environment: AMD Ryzen 7 255, rustc 1.102.0-nightly, `cargo bench` release
profile, `auto_iters` targeting ~0.15 s per case (mean of the timed run).

| Workload | Before `1dffeac` | After R2-Fast | Note |
|---|---:|---:|---|
| flat rational `(a*x^2+b*x+c)/d` | 2.218 µs | **2.082 µs** | Stage 0 gate: no regression |
| medium `((a+b+c)^3*(d+e))/(f*g)` | 35.742 µs | **3.768 µs** (9.5×) | probe proves coprime, no expand |
| large `((a+b+c+d+e)^12)/(f*g*h)` | 20 521.9 µs | **3.106 µs** (≈6 610×) | probe proves coprime |
| 2 500-op hidden zero `(X-X)/c` | 515.6 µs | 1 149.3 µs | Before **does not cancel** (`NOT cancelled`); After returns exact 0 |
| 16×16 shared-DAG scan (256 entries) | 23 658.9 µs | 32 039.6 µs | Before `zero=0/128` (**wrong**); After `zero=128/128` |

The two hidden-zero rows are not like-for-like: the pre-batch tree returns a
non-zero (wrong) answer quickly because the 512-op patch is bypassed. The
after-timings are the price of exactness. The 2 500-op case spends about
0.46 ms in `as_numer_denom_flat` (shared with every rational call), plus the
probe and the 5 000-visit linear accumulator; no expansion occurs.

### Zero-explosion stress cases (cold `is_zero_symbolic`, release)

| Case | Measured | Gate |
|---|---:|---|
| `((a+b+c+d+e)^50)/(f*g*h)` | **86.2 µs** | < 1 ms |
| `((a+b)^20*(c+d)^20)/(e*f)` | **8.8 µs** | < 1 ms |

Measured with `cargo test -p zym-rules --release --test rational_algebra --
--nocapture --test-threads=1` on the final tree. Unoptimized test builds are
roughly 60× slower (5.2 ms for the first case); the test enforces the 1 ms
budget in release builds and a 50 ms sanity bound under `cfg(debug_assertions)`
so the mandatory debug test run stays green.

## 4. Correctness gates

`crates/zym-rules/tests/rational_algebra.rs`:

- original bug and variants: `(a+b-(a+b))/c`, exact `1/3` coefficients,
  `sin/cos/exp` lexical cancellation;
- 3 000-op linear hidden zero; `((a+b+c+d)^4 - expanded)/(R1*C1)` via MPoly;
- 256-entry shared-DAG 16×16 pattern (128 zero / 128 non-zero);
- `(c*(a+b)^8 - c*d)/c` structural division; `((a+c)^4-a^4)/c` exact
  certification + multiply-back check; `+1` coprime stays unexpanded;
- 10-symbol denominator (8-lane chunking, cancels `v9` only);
- `(a+b+c+d+e)^50/(f*g*h)` and `(a+b)^20*(c+d)^20/(e*f)` non-zero fast;
- bad-prime retry (`1/(2^61-1)` coefficient);
- TLS cache ABA across `reset_scratch` and across arenas;
- 200 mixed calls leave `scratch_node_count == 0` / `scratch_ext_count == 0`.

`crates/zym/tests/algebra_facade.rs`:

- `(sin(x)^2+cos(x)^2-1)/c` and
  `(sin(x)+cos(x)-(sin(x)+cos(x)))/exp(x)` remain symbolic zeros (the
  transcendental fallback runs `simplify`, not just `rat_normal`);
- `(a+b-(a+b))/c` is zero; `+1` is not.

Both test files pass in debug and release.
