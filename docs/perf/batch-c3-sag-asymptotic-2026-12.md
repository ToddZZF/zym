# Batch C3 — Error-bounded SAG, `fold_parallel` recovery and Phase 7B JIT certification

Date: 2026-12
Scope: `crates/zym-circuit/src/{sag.rs, asymptotic.rs}`, supporting shared-arena
entry points in `crates/zym-rules/src/circuit.rs`, one `cancel_flat_pair` fast
path in `crates/zym-rules/src/algebra.rs`, facade/Python/Wasm bindings, new
suite `crates/zym-circuit/tests/circuit_sag.rs`, new benchmark
`benches/c3_sag_asymptotic.rs`.

Environment: AMD Ryzen 7 8845H (16 threads), WSL2 Linux 6.18, rustc 1.100.0,
release profile (`opt-level = 3`, thin LTO, `codegen-units = 1`), native ISA
detected as **AVX-512**.

```bash
cargo bench --bench c3_sag_asymptotic
```

All numbers below are best-of-N wall-clock samples from that command.

## 1. Implementation

### 1.1 SAG (`sag_simplify`)

`crates/zym-circuit/src/sag.rs` implements the four-stage pipeline:

1. **Polynomial decomposition.** `as_numer_denom_flat` followed by
   `poly_coeffs` splits `H(s, p) = N / D` into `a_k(p)` / `b_k(p)`; each
   coefficient is decomposed into its top-level additive monomials. A
   numerator/denominator-pair term estimator rejects pathological expansions
   with `CapacityExceeded` before `expand` runs (it keeps `N * D^-1` at
   `N + D` terms instead of `N * D`, unlike a naive product estimate).
2. **Scalar term table.** Every monomial is evaluated once per corner into a
   flat `f64` array. Powers `(j*omega)^k` and the reference `N(jw)`, `D(jw)`,
   `H(jw)` tables are precomputed for the whole grid.
3. **Ranking + incremental pruning.** Terms are ranked by
   `max |t(p_c)| * omega^k / |P_c(jw)|`. A binary search on the low-rank prefix
   bulk-drops the negligible tail in `O(log T)` trials, then one greedy sweep
   tests the remaining low/medium-score terms. A trial mutates flat coefficient
   sums and evaluates two degree-`d` complex Horner polynomials per corner;
   there is no Arena call, no AST rebuild and no JIT recompilation. Magnitude
   and wrapped phase are compared with branch-free `|H|^2` / `dot` / `cross`
   tests, so the loop contains no `log10` or `atan2`.
4. **Reconstruction + independent certification.** Surviving monomials are
   rebuilt once, normalized with `rat_normal`, optionally rewritten with
   `fold_parallel`, and certified by one fused `[H_orig, H_simp]` `FlatProgram`
   sweep at `s = j*omega` over every corner (Phase 7B AVX-512 when available).
   Folded candidates are certified through their equivalent
   `expand_parallel` form (the JIT has no `Parallel` opcode); post-cancel/fold
   verification may fall back to the pre-fold or pre-cancel form, and if none
   passes the exact input is returned rather than an uncertified
   simplification.

`SagReport` additionally exposes `drop_trials` and `prune_us` so the µs/trial
figure is measured inside the engine (Stage 3 only). Wasm builds report
`prune_us = 0` because `Instant` is unavailable on `wasm32`.

### 1.2 Asymptotic dominant terms (`asymptotic_dominant`)

`crates/zym-circuit/src/asymptotic.rs` splits `H = N / D`, converts both sides
to `MPoly` with the atom-aware generator list, and computes the exact weighted
degree of every monomial in one pass:
`w(t) = sum_i w_i * deg_{p_i}(t)`. `order_keep = 0` keeps the minimum-weight
terms of each side; `order_keep = k` keeps `w(t) <= w_min + k`. The result is
`rat_normal`-normalized and optionally `fold_parallel`-rewritten. No `series`
expansion and no per-term symbol walk is performed.

### 1.3 Supporting changes

* `zym_rules::fold_parallel_ref` / `expand_parallel_ref` accept `&Arena`, so
  SAG and asymptotic can run from a shared lane without a write guard.
* `cancel_flat_pair` returns immediately when the numerator is a nonzero
  numeric constant (a unit over Q). This removes the exact-GCD pipeline from
  `1/D` and `c/D`, which is the shape of every ladder transfer function.

## 2. End-to-end SAG latency

Configurations: 256 log-spaced frequencies; nominal + 8 random ±10 % corners
except the synthetic case (nominal only). `us/trial` is `prune_us /
drop_trials`; the total column is the full pipeline including decomposition,
`rat_normal`, `fold_parallel` and JIT certification.

| Workload | Terms | Kept | Ops | µs/trial × trials (prune) | Total | Certified |
|---|---:|---:|---:|---:|---:|---|
| CMOS Miller (14 terms, 9 corners) | 14 | 3 (21.4 %) | 26 → 9 | 16.0 × 7 (112 µs) | **0.49 ms** | 0.3845 dB / 0.6205° |
| RC ladder 4-stage (154 terms, 9 corners) | 154 | 35 (22.7 %) | 175 → 58 | 29.7 × 39 (1.16 ms) | **3.90 ms** | 0.0000 dB / 0.0001° |
| RC ladder 5-stage (572 terms, 9 corners) | 572 | 90 (15.7 %) | 598 → 119 | 44.3 × 97 (4.30 ms) | **21.2 ms** | 0.0000 dB / 0.0001° |
| Synthetic 504-term, degree 8 (1 corner) | 504 | 252 (50.0 %) | 301 → 188 | 2.6 × 260 (666 µs) | **5.81 ms** | 0.0000 dB / 0.0000° |

Observations:

* The pruning loop is **2–45 µs per drop trial** depending on corner count and
  polynomial degree; the number of trials stays `O(log T)` for the bulk drop
  plus at most one pass over the remaining terms.
* The two ladders prune 77.3 % / 84.3 % of additive terms with *zero*
  measurable Bode error because the removed `Cp` products are ~10⁶ smaller
  than the main terms.
* The 14-term MOSFET is the adversarial case for the reported budget: the
  accepted 0.3845 dB approximation is close to the 0.5 dB limit and therefore
  keeps more of the pruning work in the certificate.

## 3. Asymptotic dominant-term latency

| Expression | Terms | Time / iter | Output terms |
|---|---:|---:|---:|
| RC ladder 4-stage, nested transfer | 154 | **757 µs** | 35 |
| RC ladder 4-stage, pre-flattened `N/D` | 154 | **762 µs** | 35 |
| RC ladder 4-stage, `order_keep = 1` | 154 | 1.74 ms | 154 |
| Synthetic rational, degree 8 | 504 | 3.39 ms | 252 |

The 50–500 term target is met for the 154-term general rational (sub-ms). The
504-term synthetic is slightly above the target band and is reported as a
stress case: after filtering, the non-constant numerator forces the exact
`rat_normal` GCD, which dominates the 3.4 ms. With `order_keep = 1` on the
ladder every term is retained and the full 154-term normalization runs.

## 4. Post-SAG 100k-point Bode sweep

The 5-stage ladder is pruned from 598 to 119 DAG ops. Both the original and the
SAG-simplified expression are compiled once and swept over 100,000 complex
points with the Phase 7B AVX-512 kernel:

| Program | Ops | 100k-point sweep | Speedup |
|---|---:|---:|---:|
| Original `H(s)` | 598 | 6.913 ms | — |
| SAG-simplified `H'(s)` | 119 | **0.181 ms** | **38.1×** |

Run-to-run spread on this WSL2 host is a few percent; the figures above are
one best-of-N run of the command at the top of this document. The speedup
exceeds the op-count ratio because the simplified expression is a
shallow 35-term ratio that the native kernel evaluates with less scratch
pressure and better lane utilization.

## 5. Correctness evidence

`crates/zym-circuit/tests/circuit_sag.rs` (11 tests, all pass in debug and
release):

* **Common-source MOSFET** with `R_s`, `g_m`, `r_o`, `R_L`, Miller `C_gd`,
  `C_gs`, `C_L`: 14 → 3 terms, certified 0.3407 dB / 0.4124°, and an
  independent 20-corner ±10 % Monte Carlo sweep at 0.3841 dB / 0.6276°.
* **Eight PVT corners** passed in `extra_corners`: 9 certified corners,
  14 → 3 terms, 0.4616 dB / 0.8499°.
* **Five-stage parasitic RC ladder**: 572 → 90 terms (84.3 % dropped) at
  0.2 dB / 1.0° bounds, 21 ms in the release test path, zero scratch leak.
* **`fold_parallel` synergy**: pruning removes the parasitic term, the
  remaining `R1*R2/(R1+R2)` is folded to an `ExtKind::Parallel` node; the
  folded and unfolded forms agree to < 1e-9 dB / deg.
* **Asymptotic truncation**: finite-gain op-amp returns exactly `-R_f/R_in`
  for `order_keep = 0` and the exact first-order correction for
  `order_keep = 1`; common-source dominant-pole and RLC parasitic cases are
  compared numerically against the ideal expression; all runs leave the
  scratch region empty.
* **Pathological expansion** `(1 + (x0+...+x7)^32)^-1` is rejected with
  `CapacityExceeded` by both entry points.

Facade:

* `crates/zym/tests/c3_facade.rs` verifies that
  `zym::circuit::{sag_simplify, asymptotic_dominant, SagConfig, SagReport,
  SagResult}` are re-exported and run end-to-end through a `zym::Context`.

Bindings:

* `crates/zym-py/tests/test_c3_sag.py`: 6 tests pass.
  Full Python suite: **151 passed**.
* `crates/zym-wasm/tests/c3_sag.mjs`: **19/19 checks pass** in both the `full`
  and `circuit-lite` packages.

## 6. Workspace / Wasm gates

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo check --workspace --all-targets` | pass, **0 warnings** |
| `cargo test --workspace` (debug) | pass, 0 failures |
| `cargo test --workspace --release` | pass, 0 failures |
| `cargo test --doc -p zym` | **9/9** |
| 11-crate wasm `--no-default-features` | pass, 0 warnings |
| `cargo tree -p zym --no-default-features` (wasm32) | `wgpu == 0`, `rayon == 0` |
| `zym-wasm` 4 feature combos | pass, 0 warnings |
| `circuit-lite` `zym-groebner` / `zym-calculus` | 0 each |
| `circuit-lite` Micro-JIT 100k×3 SoA | **0.64 ms** (< 0.75 ms) |
| Wasm Node suites | full: 7/7; lite: 4/4 pass |
| `cargo bench --bench p0_arena_intern` | 0-allocation assertions pass |
| `cargo run --release -p zym --example circuit_bode` | **0.086 ms** (< 0.25 ms) |
| Python `SweepSession.run_params` 100k RLC | **0.115 ms** (< 0.40 ms) |
| Python zero-dependency subprocess (`sympy`/`mpmath` absent) | pass (in suite) |
| `Cargo.lock` | unchanged |

All latency gates use best-of-N sampling. This WSL2 host interleaves Windows
work, so individual samples occasionally spike: a 50-iteration
`SweepSession.run_params` probe measured min 0.0995 ms, median 0.2355 ms,
p90 0.5026 ms, while the repository's best-of-5 test reports 0.11–0.16 ms in
quiet runs.

Wasm artifact sizes (telemetry only, no cap): `full` ≈ 5.07 MB, `circuit-lite` ≈ 4.37 MB (raw
`wasm-bindgen --target nodejs` output; build-to-build size spread is tens of
bytes).
`size_of::<Node8>() == 8`, `size_of::<ExtNode>() == 16`,
`size_of::<Instr8>() == 8` are asserted by `core_layout_unchanged`.

## 7. Reproduction

```bash
cargo bench --bench c3_sag_asymptotic
cargo test -p zym-circuit --test circuit_sag
cargo test --workspace --release
cargo check --target wasm32-unknown-unknown --no-default-features -p zym
```

Python and Wasm binding tests follow the standard repository commands
(`maturin develop --release` in `crates/zym-py`; `wasm-bindgen` +
`node tests/c3_sag.mjs` for `crates/zym-wasm`).
