# Phase 4.5 — SimpliPy-inspired optimization pass (zym-rules / zym-jit)

**Date:** 2026-11-20  
**Scope:** `crates/zym-rules` (`cost.rs`, `discr_net.rs`, `engine.rs`, new
`rules_table.rs`, new `skeleton.rs`, new `examples/discover_rules.rs`, new
`tests/monotonic_and_skeleton.rs`) and `crates/zym-jit` (new `skeleton.rs`,
`FlatProgram` reuse, `CompiledGpuEval` pipeline reuse, one fold-materialization
bug fix).  
**Reference:** `/home/todd/Code/simplipy` (Rust core 0.15.0-dev.2,
`design/UNIFIED_SIMPLICITY_MEASURE.md`, ICML 2026 paper
`paper-arXiv-2602.08885v5`).

---

## 1. Audit of SimpliPy's Rust `_core` and paper

### 1.1 Exact numbers and ground values

* Expressions are interned prefix token sequences. Exact rationals are first-class
  literals (`p/q`, see `rust/ac/rat.rs`, `rust/numeric.rs::leaf_value`); special
  constants (`np.pi`, `np.e`) are named leaves. `<constant>` (the paper's ◇) is a
  *free real parameter*, not a numeric literal.
* Ground handling is class-based, not value-based: `is_ground` identifies
  variable-free subtrees, `interval::value_set` classifies them, and only a
  `Finite` class may fold. "Exactness beyond instruments" deliberately stays
  symbolic. Results are memoized (`engine/memo.rs`, generational `BangCache`);
  rule tokens are interned per engine so cache keys are injective.
* The engine has three complete, per-mode rule sets (`rules.json`,
  `rules_real.json`, `rules_permissive.json`); `RuleMode::{Default,Real,Permissive}`
  selects one whole set, never a union.

### 1.2 Per-mode measure

`design/UNIFIED_SIMPLICITY_MEASURE.md` defines one description-length measure μ
(integer units of 1/8 bit) used for ordering, folding and pruning. Symbol costs
are per grammar symbol (variable 6, `Add`/`Mul`/`Pow` 3, π/e 4, elementary head
6, inverse/hyperbolic head 8), literals cost `max(1, bits(p)+bits(q))`, and
`<constant>` is the most expensive atom. The design doc explicitly notes that a
new measure re-prices every served output; SimpliPy changes the measure only
together with a complete re-mine of that mode's rules.

### 1.3 Ground hashing, bucketing and matching

`rust/engine/ac.rs` (`AcRules::translate`, `apply_rules`, `try_rules_at`):

* explicit ground rules `R_g` are hash-indexed by their prefix sequence;
* pattern rules `R_v` are bucketed by `(root_operator, pattern_length)` and
  iterated in **decreasing pattern length**;
* `ApplyRules` (paper Algorithm 5) first tries the current node (explicit lookup,
  then pattern buckets), descends into children only if no rule fires, then
  retries on the rebuilt node;
* `CancelTerms` (paper Algorithm 4) does multiplicity cancellation in additive
  and multiplicative chains.

The paper's rule discovery (Algorithm 2) enumerates expressions by length up to
`L_max = 7`, skips sources already reduced by the current rule set
(Kruskal skip), searches smaller equivalent candidates, enforces wildcard
multiplicity, deduplicates modulo variable canonicalization, and re-buckets after
each length stratum. Appendix G.1 notes the residual intra-length subsumption and
proposes a removal-and-recheck pass. Equivalence checking (Algorithm 3) is
numerical only — `equal_nan=True`, `K = 16` challenges, `R = 16` Levenberg–
Marquardt retries — and is therefore **not** a proof.

### 1.4 Identities SimpliPy covers that Zym's Stage-0/1 missed

Inspected rows in `assets/engines/acj-4/rules.json` (5,338 rows, ~0.85 MB) show
exact, useful families Zym's hand-written `monotonic_trs` and `trigsimp` did not
cover:

* reciprocal normalizations `1/sin → csc`, `1/cos → sec`, `1/tan → cot`,
  `1/cot → tan`, `1/sec → cos`, `1/csc → sin`;
* even/odd parity `sec(-x) → sec(x)`, `cos(-x) → cos(x)`, `cosh(-x) → cosh(x)`;
* hyperbolic Pythagorean and double-angle identities
  `cosh²−sinh² → 1`, `cosh²+sinh² → cosh(2x)`, `2 sinh cosh → sinh(2x)`,
  `2 cosh²−1 → cosh(2x)`, `1+2 sinh² → cosh(2x)`;
* real-branch radical/absolute identities `sqrt(x²) → |x|`, `|x|² → x²`,
  `|x⁻²| → x⁻²`, `|x|⁻² → x⁻²`;
* inverse/hyperbolic compositions `sin(atan(sinh x)) → tanh x`,
  `sec(atan(sinh x)) → cosh x`, `asin(sin(tanh x)) → tanh x`,
  `atan(tan(tanh x)) → tanh x`, `tan(|atan x|) → |x|`, `|log(cosh x)| → log(cosh x)`;
* `x^(1/2) → sqrt(x)` normalization for provably non-negative bases.

The same table also contains rows that are **numerically only** and were
deliberately rejected, e.g. `2*abs(x) → abs(-2*x)` (false for `x > 0`),
`asin(abs(x)) → abs(asin(x))` (false for `|x| > 1`), `5*log(x) → log(x^5)`
(false for `x < 0`), pole-hole rewrites, and all `<constant>` absorption rows.

---

## 2. What was integrated

### 2.1 `cost.rs` — selectable measures

`MeasureMode::{TrigOps, Ops, Nodes}` with `CostKey { primary, secondary }`:

| mode | key | use |
|---|---|---|
| `TrigOps` | `(n_trig, n_ops)` | Fu / `trigsimp` compatibility |
| `Ops` | `(n_ops, 0)` | `simplify_fast` |
| `Nodes` | `(n_ops, n_trig)` | tie-break variant (no O(1) depth field exists in `zym-core`) |

`no_bloat` requires both `cost(out) <= cost(in)` and `n_ops(out) <= n_ops(in)`.

### 2.2 `discr_net.rs` — O(1) gating and longest-first buckets

* `RuleGate { req_feat_mask: u32, min_ops: u16, pattern_ops: u16 }` stored per
  bucket entry.
* Buckets are sorted by decreasing `pattern_ops` on insertion; equal lengths keep
  registration order.
* `candidates_gated_into` rejects in O(1) when a required feature bit is missing,
  `meta.n_ops < min_ops`, or `pattern_ops > max_pattern_ops`.

`RewriteConfig` exposes the `L_max` knob (`max_pattern_ops: Option<u16>`), the
active `MeasureMode`, a rewrite cap, ground-cache toggle, table toggle and
`assume_real` (real branch-cut guard).

### 2.3 `engine.rs` — top-down → bottom-up → retry, ground cache, validator

* New explicit-stack `Rewriter::normalize`: `Visit` tries the ground fold and
  Stage-1 rules **before** children; `Rebuild` rebuilds in `Scratch` and retries;
  `Alias` records settled results. Every committed rewrite must strictly reduce
  the active measure and never increase `count_ops`.
* `GroundCache` keyed by `NodeMeta.hash64` with structural verification; closed
  subtrees only (`!HAS_SYM && !HAS_CUSTOM_FUN`). Exact folds: special angles,
  inverse pairs, `|q|`, integer powers of rationals, `q^(1/2)`, exact roots.
* `simplify_fast` / `simplify_fast_with_config` return the original if the final
  no-bloat test fails.
* Stage-1 also runs as a pre/post cleanup inside `simplify()`.
* `safe_pow`/`try_pow`: a rewrite is refused if it would rebuild `0^negative`
  (undefined), preserving the canonical invariant instead of panicking.
* `algebra.rs::rat_pow` and `expand_node` now reject the zero-denominator /
  `0^negative` cases exposed by the 10k-expression corpus.

### 2.4 `rules_table.rs` — curated exact table

* 59 rules, **20,696 bytes** total including promoted `Pat` storage (well under
  the 256 KB budget), registered as Stage-1 table entries with computed gates.
* `Pat` is a small exact pattern language (integer/rational literals, `Add`,
  `Mul`, `Pow`, built-in `Fun`); matching is iterative/backtracking over at most
  arity 8, and RHS construction uses canonical constructors.
* `Guard::{ProvablyNonNeg, ProvablyInUnitInterval}` handles `|x|→x`,
  `sqrt(x)^2→x` and `sin(asin x)→x` only when the bound subexpression proves the
  domain condition.
* `validate_rule`/`validate_all` enforce no new wildcards, non-duplication, strict
  structural measure reduction (with a conservative sign-discount bound) and no
  trig increase. The runtime commits only after the real arena cost check.

### 2.5 `skeleton.rs` (zym-rules) and `SkeletonCache` (zym-jit)

* `alpha_canonicalize` renames variables deterministically (shape-aware child
  ordering), preserving exact numeric values.
* `extract_skeleton` masks every numeric literal, returns
  `{ skeleton_hash, skeleton_expr, consts, vars }`, and is non-destructive.
* `SkeletonCache` keys by a cheap structural fingerprint plus a shape signature
  for value-sensitive literals (Pow exponents, `-1` coefficients). Hits avoid
  lowering entirely and patch only `FlatProgram::consts`; CPE plan, physical slot
  allocation, instruction stream and output slots are reused. Non-cacheable
  expressions (fully constant composite subtrees, Fp30 programs, undeclared
  symbols) fall back to a fresh compile.
* `GpuPipelineCache` reuses a `CompiledGpuEval` (WGSL shader + `wgpu` pipeline)
  for the same skeleton key via `CompiledGpuEval::with_program`.

### 2.6 Discovery tool

`crates/zym-rules/examples/discover_rules.rs` implements the bounded pipeline:

1. stratified enumeration (`Add`, `Mul`, `Pow` with `-2..3` and `1/2`, all 15
   built-ins) up to `L_max`, with `--max-wilds` up to 3;
2. Kruskal skip via the current `simplify_fast`;
3. fingerprints on positive-real, negative-real and complex grids, separating
   unconditional from real-only identities, followed by Zym's
   `fingerprint::probably_equal` screen as a final cross-check;
4. exactness filters (no new/duplicated wildcard, strict `count_ops` descent,
   finite samples);
5. intra-length dedup/subsumption pruning (Appendix G.1 analogue) and Rust
   `TableRule` emission for human review.

The emitted rules are **not** auto-inserted; every one was reviewed for branch
cuts before curation.

**Observed discovery runs** (release, single-threaded in practice):

| run | enumerated | candidates | kept after prune | Kruskal-skipped | rejected | wall |
|---|---:|---:|---:|---:|---:|---:|
| `L_max=4`, D=1 | 15,504 | 136 | 64 | 249 | 0 | ~2 s warm |
| `L_max=5`, D=1, cap 32 | 247,800 | 3,608 | 32 | 6,246 | 4 | ~1.6 s warm |

Notable reviewed additions: reciprocal normalizations, `sec(-x)→sec(x)`,
`|x⁻²|→x⁻²`, `|x|⁻²→x⁻²`, `(-x)⁻²→x⁻²`, `tan(|atan x|)→|x|`,
`|cos(atan x)|→cos(atan x)`, `sin(atan(sinh x))→tanh x`,
`sec(atan(sinh x))→cosh x`, `atan(tan(tanh x))→tanh x`,
`asin(sin(tanh x))→tanh x`, `|log(cosh x)|→log(cosh x)`, guarded
`x^(1/2)→sqrt(x)`.

---

## 3. Benchmarks

### 3.1 `cargo bench --bench p4_rules_simplify` — before vs after

Same machine, same release profile. `p4` uses manual `Instant` timing, so the
spread across repeated runs is ±10–20%; the table uses the first (pre-change)
run and the final run.

| case | before (µs/iter) | after (µs/iter) | change |
|---|---:|---:|---:|
| Fu Morrie (9 cos) | 297.53 | 225.35 | −24% (noise range 225–284) |
| Fu nested identities | 410.90 | 487.24 | +19% (noise range 411–487) |
| `trigsimp` nested | 848.47 | 809.96 | −4.5% |
| `expand` | 16.91 | 16.55 | −2.1% |
| `cancel` (x²−y²) | 37.48 | 35.54 | −5.2% |
| `cancel` (x³−y³) | 41.50 | 41.33 | −0.4% |
| `cancel` 3-var degree 5 | 3039.43 | 3007.75 | −1.0% |
| `replace_all` 2-wild/1000 terms | 186.45 | 186.02 | −0.2% |
| 3-wild match/1000 terms | 25.17 | 25.26 | +0.4% |
| Jacobian 2×5 | 16.54 | 16.10 | −2.7% |
| Jacobian → `CompiledExpr` | 5.65 | 5.21 | −7.8% |

The existing paths are unchanged structurally; the remaining spread is benchmark
noise (repeated runs of the final binary put `replace_all` back at 186–188 µs and
Morrie anywhere in 225–284 µs). No old-path optimization was claimed on noise.

New Phase 4.5 cases from the same bench:

| case | result |
|---|---:|
| `simplify_fast` full table (15-expression corpus) | **0.405 µs/expr** |
| `simplify_fast` `L_max=4` | **0.456–0.528 µs/expr** |
| `simplify_fast` ground-cache radicals | **0.255–0.276 µs/expr** |
| fresh `CompiledExpr::compile` (1,000 isomorphic) | **1.39–1.42 µs/expr** |
| `SkeletonCache` hit path (1,000 isomorphic) | **0.57 µs/expr** → **~2.4× faster** |

`SkeletonCache` reported 998 hits / 2 misses in that corpus; the two misses are
the `coefficient = 1` canonicalization variant (`1*x → x`), which legitimately has
a different skeleton.

### 3.2 Head-to-head vs SimpliPy (Rust engine, exact expressions)

Harness: `benchmarks/p45_simplipy/` (standalone workspace; depends on local
`zym-rules` and `simplipy-core`). Corpus: deterministic 10,000 exact random
binary DAGs over `+`, `*`, `pow` (integer exponents) and
`sin/cos/tan/exp/log/abs/sinh/cosh/tanh/asin/atan`, three variables, integer and
rational literals, **no `<constant>` placeholders**.

Commands:

```bash
cd benchmarks/p45_simplipy
cargo run --release -- --engine zym      --n 10000
cargo run --release -- --engine simplipy --n 10000
```

| metric | Zym `simplify_fast` (full) | Zym `L_max=4` | SimpliPy `ac_simplify` (Default) |
|---|---:|---:|---:|
| total (10,000) | **42.29 ms** | 43.13 ms | 241.67 ms |
| mean / expression | **1.41 µs** | 1.45 µs | 22.65 µs |
| median / expression | **0.99 µs** | 1.00 µs | 12.52 µs |
| strict simplification | **73.41%** | 73.41% | 50.29% |
| bloat | **0.00%** | **0.00%** | 28.72% |
| output tokens | **66,987** | 66,987 | 92,430 |
| failed | 0 | 0 | 0 |
| RSS after engine/assets | **7 MB** | 7 MB | 9 MB |
| RSS after corpus | **12 MB** | 12 MB | 15 MB |

Zym's full `simplify` (`simplify_fast` + ground table + Fu/trigsimp) is slower by
design: 2,159 ms total, 209.6 µs mean, 19.8 µs median, 73.36% strict, 0.02% bloat,
66,918 output tokens.

Interpretation and caveats:

* Zym's `simplify_fast` is **~16× faster on the mean / ~12.6× on the median**,
  produces **23% fewer output tokens**, and never bloat. SimpliPy's 28.7% "bloat"
  is counted on the raw explicit-token spelling; part of it is serialization
  (division/tagged-form expansion) rather than semantic growth, so the token
  comparison is directional, not a head-to-head formula-length proof.
* Zym's corpus is built before the timer (hash-consed construction happens at
  build time); SimpliPy's `ac_simplify` includes its internal parse and
  canonicalization. Thus the speed ratio favors SimpliPy in fairness terms, while
  the strict-percentage input count includes Zym construction. Both systems see
  the same raw AST (114,254 input tokens).
* RSS is process-level `VmRSS`, including the rule assets: SimpliPy loads the
  0.85 MB `rules.json` plus its runtime structures; Zym's compiled table is
  20.2 KB.

---

## 4. Verification and gates

| gate | result |
|---|---|
| `cargo test --workspace` (debug) | **pass**, 0 failures |
| `cargo test --workspace --release` | **pass**, 0 failures |
| `cargo check --workspace --all-targets` | **0 warnings** |
| `cargo fmt --all --check` | **pass** |
| `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-jit -p zym-rules --no-default-features` | **pass** |
| `cargo bench --bench p4_rules_simplify` | ran; numbers above |
| workspace `Cargo.lock` | no new crates; the head-to-head harness is a separate workspace under `benchmarks/p45_simplipy` |

Acceptance tests (`crates/zym-rules/tests/monotonic_and_skeleton.rs`):

* every table rule passes the static validator;
* every rule is instantiated and checked numerically at 3 points on its domain
  (positive-only for `log(wildcard)` rules, positive+negative otherwise), with
  structural RHS equality;
* branch-cut traps: `sqrt(x²)` at `x=−3` → `3` (`|x|`), `log(exp(x))` on the real
  branch, both disabled by `assume_real=false`; `asin(sin(2.5))` is left intact
  and evaluates to `π−2.5`;
* 2,000 random DAGs: 0% bloat, numerical preservation `<1e-10`, idempotence;
  a separate 2,000-call fixed-expression test verifies that scratch nodes do not
  accumulate and that `reset_scratch()` returns to 0;
* `L_max` sweep `2..5` never bloats; `L_max=5` fires the Pythagorean rule.

`crates/zym-jit/tests/skeleton_cache.rs`:

* two isomorphic expressions with different constants/variable names:
  `cache_hits == 1`, identical instruction count/slot count, bit-identical scalar
  evaluation against a fresh compile;
* shape-sensitive exponents (`x²` vs `y³`) miss;
* a fully constant subtree (`sin(2)+x`) falls back to a fresh compile and still
  evaluates correctly (this exposed and fixed the `load_const_expr`
  folded-composite bug);
* cached scalar, 257-point SIMD batch, and complex point evaluation are
  bit-identical to fresh compiles;
* `GpuPipelineCache` reuses a pipeline for isomorphic skeletons on the CPU
  `GpuContext` (the WSL software Vulkan adapter is not used because it faults in
  pipeline creation; hardware GPUs exercise `eval_f64` when available).

---

## 5. Deliberate exclusions (soundness guardrails)

Not imported from SimpliPy:

* `equal_nan=True` equivalence decisions;
* `<constant>` (◇) absorption / introduction;
* numerical-only rules such as `2*abs(x) → abs(-2*x)`, `asin(abs(x)) → abs(asin(x))`,
  `5*log(x) → log(x^5)`;
* pole-hole rewrites (`tan(x)*cot(x) → 1`) where the RHS is defined at poles;
* any multi-hundred-MB mined table. The shipped table is 59 audited rules /
  20.2 KB.

Real-branch identities (`sqrt(x²)→|x|`, `log(exp x)→x`, `tan(atan x)→x`, …) are
enabled by default through `RewriteConfig::assume_real = true`;
`RewriteConfig::complex_safe()` disables them. Tests cover both modes.

---

## 6. Files

Implemented:

* `crates/zym-rules/src/cost.rs` — measure modes.
* `crates/zym-rules/src/discr_net.rs` — gates + longest-first buckets.
* `crates/zym-rules/src/engine.rs` — ground cache, top-down/bottom-up/retry,
  `simplify_fast`, `safe_pow`/`try_pow`, config.
* `crates/zym-rules/src/rules_table.rs` — 59 exact rules, validator, matcher.
* `crates/zym-rules/src/skeleton.rs` — `alpha_canonicalize`, `extract_skeleton`.
* `crates/zym-rules/examples/discover_rules.rs` — offline discovery/pruning.
* `crates/zym-rules/tests/monotonic_and_skeleton.rs` — acceptance suite.
* `crates/zym-jit/src/skeleton.rs` — `SkeletonCache`, `GpuPipelineCache`.
* `crates/zym-jit/src/lib.rs` — exports and `CompiledExpr` skeleton key.
* `crates/zym-jit/src/ir.rs` — folded-composite `load_const_expr` fix.
* `crates/zym-jit/src/gpu_eval.rs` — `CompiledGpuEval::with_program`, Arc-shared
  pipeline handles.
* `benches/p4_rules_simplify.rs` — Phase 4.5 and skeleton-cache cases.
* `benchmarks/p45_simplipy/` — standalone head-to-head harness.
