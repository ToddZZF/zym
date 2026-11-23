# Phase 5B.2 — zym vs Symbolica after the S1–S7 optimization plan (zv2)

- **Report date:** 2026-11-23
- **Benchmark window:** 2026-11-23T04:41:56Z → 2026-11-23T05:07:51Z (`benchmarks/compare/results-zv2/drift.tsv`)
- **Baseline window:** zv1, 2026-11-22 (`benchmarks/compare/results-zv1/`, `results-zv1-isolated/`)
- **Artifacts:** `benchmarks/compare/results-zv2/` (full suite, isolated suite, memory runs, gate reports)

This report documents the execution of the verified S1–S7 optimization plan and the
re-benchmarking that followed it in the same session. It compares the zv2 window against the
zv1 baseline on an identical basis.

---

## Protocol

**Host.** AMD Ryzen 7 8845H, 8 cores / 16 threads (`lscpu` on this host), WSL2 Linux
6.18.58.1-microsoft-standard-WSL2 (`benchmarks/compare/results-zv2/workspace.md:5`); the same
report records `rustc`/`cargo` at `:6-7` and `nproc: 16` at `:8`.

**Toolchain.** rustc 1.100.0, cargo 1.100.0, python 3.14.4; release profile `opt-level = 3`,
`lto = "thin"`, `codegen-units = 1` (`Cargo.toml`).

**Reference libraries.** flint 0.9.0, sympy 1.14.0, symengine 0.15.0, numpy 2.3.5, gmpy2 2.3.2,
symbolica 3.0.2 (`benchmarks/compare/results-zv2/scorecard.md`, Metadata block).

**Pair set — 61 timed pairs out of 78 Symbolica keys, 17 excluded.**
`benchmarks/compare/results-zv2/symbolica.jsonl` holds 78 records with 78 unique
`(case, params)` keys: **61 carry a `min_ms` and 17 carry a `skipped` field with no timing.**
Those 17 are excluded from every ratio, geomean and win count in this report, because Symbolica
produced no timing for them. All 17 do have `zym` and `zym-1t` records, so the exclusion is
caused by the reference library, not by zym:

| excluded key | reason recorded in symbolica.jsonl |
|---|---|
| `trig_morrie {"func":"fu"}`, `trig_morrie {"func":"trigsimp"}` | Symbolica has no Fu/trigsimp/simplify front end |
| `trig_nested {"func":"fu"}`, `{"func":"trigsimp"}`, `{"func":"simplify"}` | same |
| `trig_identities_batch {"func":"fu","n":10}`, `{"func":"trigsimp","n":10}` | same |
| `simplify_nontrig_fastskip {"func":"fu","terms":500}`, `{"func":"trigsimp","terms":500}` | same |
| `jit_bode_50stage {"n_freq":100000,"phase":"sweep"}` | Symbolica path does not expose an MNA transfer function or complex batch evaluator |
| `solve_univar {"eq":"exp_log"}` | Symbolica `Atom::solve` returns no branches for transcendental isolation |
| `solve_inequality {"p":0,"variant":"quad_x2_lt_4"}`, `{"variant":"product"}`, `{"variant":"quintic"}` | Symbolica 3.0.2 has no inequality solver API (`AtomCore::solve` handles equations only) |
| `rules_refine {"p":0,"variant":"pos"}`, `{"variant":"neg_x"}`, `{"variant":"neg_y"}` | Symbolica 3.0.2 exposes no assumption-aware refine API |

Six of the 17 are Phase 5A/5B cases, so **the Phase 5A/5B set used here is 28 of the 34
Phase 5A/5B keys Symbolica was asked to run** (the 6 excluded are the 3 `solve_inequality` and 3
`rules_refine` keys above). The zv1 window has the identical 61/17 split, so the before/after
pair set is consistent. `scorecard.md:50-51` records `full_suite_records_symbolica | 78` and
`full_suite_skipped_records | 151` (across all libraries).

Of the 61 timed pairs, every one also has a `zym-1t` record and a `zym` record in the same
window (checked: 0 timed symbolica keys missing from `zym-1t`, 0 missing from `zym`), so no
timed pair is dropped for lack of a zym leg.

**Timing basis.** Isolated best-of-five: `benchmarks/compare/results-zv2-isolated/` holds
805 files (`<tag>.<family>.run1..5.jsonl` = 7 tags × 23 families × 5 fresh-process runs). For each
pair the minimum `min_ms` over the five isolated runs is used, for all three legs
(`zym`, `zym-1t`, `symbolica`) alike. 45 of the 61 pairs resolve on that basis; 16 have no
isolated family (`rules_cancel`, `fateman_zp`, `gcd_zp`, `gcd_z`, `jacobian_5var`,
`solve_lin_sys_16` ×2, `solve_univar` ×2, `sparse_mul_zp`, `ac_replace_sum` ×4) and fall back to
the full-suite minimum for all three legs, so the ratio stays like-for-like. The basis is
identical in zv1 and zv2 for every pair (checked: 0 of 61 pairs change basis between the two
windows), so each before/after comparison in §3 is on the same basis.

The basis rules are implemented in `benchmarks/compare/zym_vs_symbolica.py:40-60` (per-tag
`(case, params)` → lowest `min_ms`) and `:153-199` (pair basis, geomean
`exp(mean(ln r))`, win = `r < 1.0`).

**Like-for-like column.** Symbolica runs single-threaded in this harness under its licence
(`docs/compare/benchmark-2026-11-22-zym-vs-symbolica.md:37,242,263`); `zym-1t` is therefore the
fair column (`RAYON_NUM_THREADS=1`, `benchmarks/compare/run_all.sh:44-45`). The `zym` 16-thread
column is reported as the parallel-path benefit, not as a same-core comparison.

**Ratio convention.** ratio = zym ms / Symbolica ms. Lower is better; a "win" is ratio < 1.0.

**Numbers in this report.** Every ratio, geomean, win count, row count and RSS figure below was
recomputed from the raw JSONL by an independent script written for this report
(`/tmp/zym_report_audit/audit.py`, run as `cd /tmp/zym_report_audit && python3 -I audit.py`),
which re-implements the pair basis, the geomean and the win rule from scratch rather than
reading `results-zv2/zym_vs_symbolica.md`. The repository script was run once as a cross-check
(`python3 benchmarks/compare/zym_vs_symbolica.py --pre-full benchmarks/compare/results-zv1
--pre-iso benchmarks/compare/results-zv1-isolated --post-full benchmarks/compare/results-zv2
--post-iso benchmarks/compare/results-zv2-isolated --out /tmp/zym_report_audit/regen_zv2.md` →
`cases compared: 61 / zym-1t/Symbolica: geomean 0.544x (36/61 faster) / zym 16t/Symbolica:
geomean 0.436x (41/61 faster)`); it agreed exactly with the independent recomputation. The
repository file `benchmarks/compare/results-zv2/zym_vs_symbolica.md` was not modified.

**Checks executed in this session** (everything else in this report is read from artifacts or
from the task material, as marked):

| check | command | result |
|---|---|---|
| ratio/geomean/win recomputation | `cd /tmp/zym_report_audit && python3 -I audit.py` | 61 pairs; 0.544065 / 36-61 (1t), 0.436451 / 41-61 (16t), 0.875668 / 13-28 (5A/5B 1t) |
| repository cross-check | `python3 benchmarks/compare/zym_vs_symbolica.py … --out /tmp/zym_report_audit/regen_zv2.md` | 0.544x (36/61), 0.436x (41/61) — agrees |
| checksum parity | `python3 benchmarks/compare/verify_p5ab.py /home/todd/Code/zym/benchmarks/compare/results-zv2` | `SUMMARY records=792 groups=171 mismatches=0 unverified_groups=0`; `verification.md` byte-identical after the run |
| leak rows | scan of `results-zv2/*.jsonl` for `audit_algebra_leak`/`audit_rules_leak` | 60 rows (30 zym-1t, 30 zym; 30 managed, 30 unmanaged), delta histogram `{0: 60}` |
| peak RSS | `Maximum resident set size` in `results-zv2/memory/*.time` | 6 files, values in §Verification |
| correctness bug | `cd /tmp/zym_repro && cargo run --release --offline` (path deps on the workspace crates) | monic `x²−200x−100` mis-split: factors `x`, `x−200`, does not reconstruct |
| Zippel proper-divisor scan | `cd /tmp/zym_repro && cargo run --release --offline --bin gcd_scan` | 5227 sparse 3-variable fixtures scanned, 0 disagreements |

**Not run in this session:** the benchmark suite itself (no timing was re-measured) and the five
cargo gates (`cargo test --workspace --release`, `cargo check --workspace --all-targets`,
`cargo fmt --all --check`, the wasm32 check, `cargo bench --bench p0_arena_intern`). Their
results are read from `results-zv2/workspace.md`.

---

## Result on one page

| Metric (zym / Symbolica) | zv1 | zv2 | Direction |
|---|---:|---:|---|
| Overall, 1 thread — geomean | 0.772 | **0.544** | better |
| Overall, 1 thread — wins | 32/61 | **36/61** | better |
| Overall, 16 threads — geomean | 0.605 | **0.436** | better |
| Overall, 16 threads — wins | 36/61 | **41/61** | better |
| Phase 5A/5B set, 1 thread — geomean | 1.522 | **0.876** | better |
| Phase 5A/5B set, 1 thread — wins | 10/28 | **13/28** | better |
| Phase 5A/5B set, 16 threads — geomean | 1.524 | **0.873** | better |
| Phase 5A/5B set, 16 threads — wins | 10/28 | **13/28** | better |
| Pairs at ≥ 1.5× slower than Symbolica (1t) | 23 | **11** | better |
| Pairs slower than Symbolica (1t) | 29 | **25** | better |
| Pairs faster than Symbolica (1t) | 32 | **36** | better |

Exact values (independent recomputation, 6 dp): overall 1t geomean 0.772152 → 0.544065; overall 16t
geomean 0.604508 → 0.436451; Phase 5A/5B 1t geomean 1.521860 → 0.875668; Phase 5A/5B 16t geomean
1.524293 → 0.873326.

Coverage: the "Overall" rows cover the 61 `(case, params)` pairs Symbolica could time (78 keys
were requested; 17 have no Symbolica timing and are excluded — see Protocol). The "Phase 5A/5B"
rows cover 28 of the 34 Phase 5A/5B keys; the 6 excluded are 3 `solve_inequality` and 3
`rules_refine` variants that Symbolica 3.0.2 cannot run.

### Headline targets

| Target | Threshold | Measured (zv2) | Verdict |
|---|---|---|---|
| Overall 1-thread geomean | < 0.50 | 0.544065 | **MISSED** |
| Overall 1-thread wins | ≥ 48/61 | 36/61 | **MISSED** |
| Phase 5A/5B 1-thread geomean | < 0.85 | 0.875668 | **MISSED** |
| Sprint gates | 18/18 | 18/18 | MET |
| Checksum parity | 0 mismatches | 0 of 792 records / 171 groups | MET |
| Leak audit | 0 failures | 0 of 60 rows | MET |

**Conclusion.** The sprint is green on correctness (gates, checksums, leaks) and clearly better
than zv1 on every aggregate, but **both performance targets are missed — three of the six target
rows**: the overall 1-thread geomean is 0.544 against a < 0.50 target with 36/61 wins against a
≥ 48 target, and the Phase 5A/5B geomean is 0.876 against a < 0.85 target. The zv1 → zv2
movement is a large improvement (overall 1t 0.772 → 0.544; Phase 5A/5B 1t 1.522 → 0.876) but
not enough to close the target.

---

## The 23 previously lagging pairs

Criterion for this set is the one used in the zv1 report: the `(case, params)` pairs with
`zym-1t/Symbolica ≥ 1.5×` in zv1 (`docs/compare/benchmark-2026-11-22-zym-vs-symbolica.md:260`).
An independent recomputation of the zv1 window reproduces exactly 23 pairs at ≥ 1.5×, and the
same 23 pairs with the same zv1 ratios — so the set and the "before" column are reproduced here,
not copied.

`iso` = isolated best-of-five basis; `full` = full-suite minimum (no isolated family exists).

| # | case | params | zv1 ratio | zv2 ratio | change | basis | Fix that explains it |
|---|---|---|---:|---:|---:|---|---|
| 1 | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 9.458 | 7.379 | −2.079 | iso | S2 (quadratic split, LCC screening, content peel) + S4-arena (univariate fast path, arena directory) + S5-entry (`from_dag` memoisation) |
| 2 | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 9.273 | 3.591 | −5.682 | iso | S4-S5 (apart/together/cancel rework) + S4-arena + S5-entry |
| 3 | resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 8.857 | 1.095 | −7.762 | iso | S3 (bivariate modular image + symmetric Garner CRT lift) |
| 4 | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 7.439 | 3.712 | −3.727 | iso | S1 (DDF-only prime counting, LLL threshold 8) + S2 + S4-arena + S5-entry |
| 5 | factor_z | `{"p":0,"variant":"non_monic_prod"}` | 6.875 | 2.433 | −4.442 | iso | S1 (Landau–Mignotte digit bound, `lc^(n-1)` monicisation removed) |
| 6 | rules_apart | `{"p":0,"variant":"a1"}` | 6.721 | 0.557 | −6.164 | iso | S4-S5 (`apart_impl` no longer calls `together`) |
| 7 | rules_cancel | `{"deg":6,"vars":3}` | 5.782 | 5.492 | −0.290 | full | S4-S5 (cancel cancels top-level `Mul` factors first) + S5-entry (`from_dag` memoisation) |
| 8 | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 5.122 | 3.132 | −1.990 | iso | S1 (complement-product rebuild removed from `Search::divides`/LLL) |
| 9 | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 5.116 | 3.691 | −1.425 | iso | S1 (DDF-only irreducibility counting, one `factor_dense` on the chosen prime) |
| 10 | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 4.562 | 2.095 | −2.467 | iso | S1 (DDF-only irreducibility counting) |
| 11 | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 3.767 | 3.467 | −0.299 | iso | S2 (exact square root + `try_quadratic_split`, content peel) + S4-arena + S5-entry |
| 12 | rules_together | `{"p":0,"variant":"four_terms"}` | 3.528 | 1.041 | −2.487 | iso | S4-S5 (each distinct denominator converted/factored once; degree-1 irreducibility shortcut) |
| 13 | discriminant_z | `{"p":0,"variant":"deg8"}` | 3.488 | 1.279 | −2.209 | iso | S3 (Lazard–Ducos adjacent-degree subresultant chain, stack-only i128 kernel) |
| 14 | discriminant_z | `{"p":0,"variant":"deg6"}` | 3.466 | 1.491 | −1.975 | iso | S3 (same) |
| 15 | resultant_z | `{"p":0,"variant":"univar_deg8"}` | 3.041 | 0.929 | −2.112 | iso | S3 (same) |
| 16 | fateman_z | `{"d":8,"in_terms":495}` | 2.525 | 1.538 | −0.987 | iso | S6 (dense kernel: cold emit, unchecked modular inner loop, single-word pack/unpack, true-degree bit budget) |
| 17 | fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 2.387 | 1.118 | −1.269 | full | S6 (same; modular inner loop 23 → 10 instructions/pair) |
| 18 | rules_apart | `{"p":0,"variant":"a2"}` | 2.312 | 0.281 | −2.031 | iso | S4-S5 (same as row 6) |
| 19 | fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.226 | 0.965 | −1.261 | full | S6 (same) |
| 20 | fateman_z | `{"d":10,"in_terms":1001}` | 2.135 | 1.471 | −0.664 | iso | S6 (same) |
| 21 | gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 1.791 | 1.218 | −0.574 | full | S7 (evaluation plan hoisted out of the point loop, allocation-free column reads, batch inversion, degree probe shrinking the window 5 → 4) |
| 22 | fateman_z | `{"d":12,"in_terms":1820}` | 1.683 | 1.237 | −0.446 | iso | S6 (same) |
| 23 | fateman_z | `{"d":14,"in_terms":3060}` | 1.622 | 1.316 | −0.306 | iso | S6 (same) |

All 23 pairs improved. **Four are now below parity** (rules_apart a1 0.557, rules_apart a2 0.281,
resultant_z univar_deg8 0.929, fateman_zp d=15 0.965); 19 remain slower than Symbolica. The
smallest improvement is `rules_cancel` (5.782 → 5.492, −0.290); the worst remaining gap is
`factor_mpoly trivar_lcc` (9.458 → 7.379).

### Pairs that were not in the zv1 lagging set but are slower than Symbolica in zv2

These were below 1.5× in zv1 and are not part of the 23. Four of the six moved the wrong way
(the `numerical_roots` deg10 move is +0.0006, i.e. +0.001 at the table's 3-dp precision):

| case | params | zv1 ratio | zv2 ratio | change | basis |
|---|---|---:|---:|---:|---|
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 1.408 | 1.637 | +0.229 | iso |
| diff_nested | `{"order":2,"var":"x"}` | 1.088 | 1.132 | +0.044 | iso |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.805 | 1.091 | +0.286 | full |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 1.270 | 1.270 | +0.001 | iso |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 1.194 | 1.190 | −0.004 | iso |
| diff_nested | `{"order":1,"var":"x"}` | 1.160 | 1.153 | −0.007 | iso |

Exact deltas: deg12_mixed +0.228868, diff_nested order 2 +0.043853, jacobian_5var +0.286279,
numerical_roots deg10 +0.000593, deg20 −0.004062, diff_nested order 1 −0.007321.

### Spot check

`factor_mpoly {"p":0,"variant":"trivar_lcc"}`, isolated best-of-five minima
(`benchmarks/compare/results-zv2-isolated/`): zym-1t 0.137576, 0.149598, 0.150570, 0.139249,
0.140411 ms; symbolica 0.018835, 0.020658, 0.018645, 0.018915, 0.019125 ms. Ratio
0.137576 / 0.018645 = 7.3787, matching the 7.379 in the table above.

---

## What changed: S1–S7

**Evidence status of this section — read before using the numbers.** The code changes below are
verifiable in the tree (each item's file list and new tests exist). The *measurement* numbers in
this section are **not** verifiable in the repository: they come from the sprint's item result
records (callgrind instruction counts, interleaved min-of-3 wall clock with
`RAYON_NUM_THREADS=1` and `--reps-scale 0.2`), which the task supplied as task material. No
callgrind log, min-of-3 log or per-item result file for these figures exists under
`benchmarks/compare/results-zv1*`, `benchmarks/compare/results-zv2*` or `.zcode/`, and none was
re-measured for this report. The same applies to the statement that all eight work items returned
status `done` with no blockers: it is the item-status field of the task material and was not
independently confirmed here. Treat every "Measured:" line below as *reported by the item, not
re-verified*.

The one §4 claim that **was** checked independently in this session is the open correctness issue
in S4-arena, which was reproduced by running the shipped crate (see that subsection).

### S1 — univariate Z factorization (`crates/zym-factor/src/{factor_z,factor_fp,hensel}.rs`)

Four changes: (1) `factor_fp::factor_count_dense` counts irreducibles from DDF blocks with no
EDF; both `factor_z` prime screens use it, accept one valid squarefree prime for degree < 32,
run a bounded 8-prime DDF-only scout only for degree ≥ 32 or coefficients > 32 bits, keep the
`count == 1` irreducibility exit, and call `factor_dense` exactly once on the chosen prime;
(2) the complement-product rebuild and complement trace filter are gone from `Search::divides` and
the LLL stage — candidates use the incremental product, an exact constant-term prefilter and
early-abort `int_divrem`, the LLL proposals moved into a shared `recombine_zassenhaus`, and the
LLL threshold A/B kept 8 (r > 6: 72,026,333 Ir; r > 8: 70,005,728 Ir);
(3) `digits_for`/`digits_for_z` use the rounded-up Landau–Mignotte bound with a modulus above
twice that bound, and the `lc^(n-1)` monicisation is removed — `non_monic_prod` falls from 18
digits to 8 (11^8) while factors stay primitive and the ordered signatures are byte-identical;
(4) `int_mod_u64` uses malachite's native `Integer::mod_op` remainder instead of the
decimal-string loop. A latent F2 `edf_trace` panic (missing linear base case) was also fixed.

Measured: `factor_z` 106,373,205 → 59,021,888 Ir (−44.5%); `rules_factor_expr` 18,317,730 →
11,748,718 Ir (−35.9%); wall clock cyclotomic_24 1.038 → 0.978 ms, non_monic_prod 0.214 →
0.073 ms, s3 0.218 → 0.096 ms, s4 1.761 → 0.999 ms, x12_minus_1 0.355 → 0.186 ms.

Partial / not done: with the complement rebuild gone, LLL setup is a net cost on these fixtures —
threshold 12 measured 65,858,312 Ir against 70,005,728 Ir at threshold 8 — but 8 was kept because
the mandated A/B was 6-vs-8. Single-prime screening changes the chosen prime for cyclotomic_24
(11 → 5) and x12_minus_1 (11 → 5); the ordered signatures and all cross_bench checksums are
byte-identical and the historical modular counts are unchanged.

### S2 — multivariate Z factorization (`crates/zym-factor/src/{factor_mpoly,factor,heuristic}.rs`, `crates/zym-poly/src/mpoly.rs`)

Five changes: exact polynomial square root and `try_quadratic_split` dispatched before Wang LCC
when `d == 2`; `i128::try_from` instead of six `to_string().parse::<i128>()` round-trips; LCC
candidate screening (exact-duplicate target vectors dropped, plus a provably sound
specialization-division screen between the Hensel lift and the 2^n recombination);
`factor_squarefree` peels `content_var` in the lowest-degree active variable and merges the
recursively decomposed content by multiplicity; `MPoly::max_per_var_into` writes into a caller
buffer without allocating and the factor sort uses a cached key with one reused buffer.

Measured: `factor_mpoly` 4,761,874 → 4,012,843 Ir/rep (−15.7%); `rules_factor_expr` 1,928,449 →
1,880,408 Ir/rep (−2.5%); wall bivar_deg6 0.150520 → 0.134169 ms, trivar_lcc 0.179514 →
0.146733 ms.

Partial / not done: the specialization-division screen runs *after* the Hensel lift, not before
it — no sound assignment-dependent necessary condition exists before lifting, because the
first-order Hensel correction system is always consistent. The heuristic gcd now certifies by
trial division only at the outermost recursion level (inner levels use a degree screen), so an
unlucky inner evaluation can make the whole heuristic return `None` and fall back.

### S3 — resultants and discriminants (`crates/zym-poly/src/resultant.rs`)

Three changes: the bivariate integral path runs one 30/31-bit modular image (u64 F_p
pseudo-remainder resultant + F_p Newton interpolation with batched factorial inversion) and lifts
with a local symmetric Garner CRT, using the certified bound `B = 2·||f||₁^deg_x(g)·||g||₁^deg_x(f)`
and a deterministic Sylvester max-weight-assignment (Newton-polytope) degree bound that is
exactly 25 on bivar_deg5 against a naive 40; `zresultant_univariate` is dispatched to a
Lazard–Ducos adjacent-degree subresultant chain in front of a stack-only i128 kernel
(`SmallVec<[i128;17]>`) that returns Overflow/Gap to the arbitrary-precision paths;
`coeff_from_integer` uses `i128::try_from`.

Measured: resultant_z bivar_deg5 169.605 → 27.682 µs (6.13×), univar_deg8 5.289 → 1.653 µs
(3.20×), discriminant deg8 3.516 → 1.393 µs (2.52×), discriminant deg6 2.124 → 1.182 µs (1.80×);
per-rep instruction counts 2.409M → 0.426M (resultant_z) and 74.8k → 35.1k (discriminant_z).

Partial / not done: the fused Lazard–Ducos chain is used only when the subresultant degree
sequence is regular; a degree gap falls back to the retained primitive pseudo-remainder PRS, so
the old content-GCD/`zpow` code still exists as the general exact path. The modular path still
only triggers for the existing `bound <= 256` bivariate branch. The public `discriminant()` call
still makes about 10 allocations for the returned `MPoly`/`MPolyCtx` (down from ~229 per deg-8
discriminant).

### S4-arena — arena directory and univariate fast path (`crates/zym-core/src/arena.rs`, `crates/zym-factor/src/factor_mpoly.rs`)

Two changes: `factor_multivariate_z` scans the packed exponents once and, when exactly one
variable has positive degree, dispatches straight to `factor_univariate_z` before any private
Arena exists (the multivariate path is byte-for-byte untouched); `ChunkedVec`'s chunk directory
is now a 16-slot table that doubles on demand, selected by shard count in `RegionStorage::new`,
so `Arena::new(1..=8)` allocates no 8 KiB directory while `Arena::new(16)` keeps the eager
1024-slot table.

Measured: `factor_mpoly` 15,909,063 → 15,291,422 Ir; `rules_factor_expr` 18,332,175 →
16,187,541 Ir; `audit_algebra_leak` instruction-neutral (16,878,926,540 → 16,878,820,064 Ir,
−0.0006%); wall factor_mpoly bivar_deg6 0.1895 → 0.1709 ms, trivar_lcc 0.2221 → 0.2179 ms,
rules_factor_expr x12_minus_1 0.3274 → 0.2773 ms, xy_squared_diff 0.1127 → 0.0805 ms.

Partial / not done: no reusable thread-local private-arena pool was written (conditional in the
plan). Constant (zero-active-variable) inputs keep the private-arena path. A pre-existing bug
found outside the allowed files was **not fixed**: `factor_primitive_squarefree_z`
(`crates/zym-factor/src/factor_z.rs:1110`) takes the quadratic shortcut at `:1118` — gated on a
monic leading coefficient (`h[2] == zzone()`) — and, at `:1124-1127`, accepts `isqrt_i128`'s
floor root after a parity check but **without testing `sqrt_disc² == disc`**. A monic quadratic
whose discriminant is not a perfect square can therefore be mis-split. This was reproduced in
this session against the shipped tree (see caveat 9); the benchmark cases are unaffected
because their univariate specializations are re-verified by exact division.

### S4-S5 — rational function transforms and cancellation (`crates/zym-rules/src/algebra.rs`)

Five changes: `apart_impl` no longer calls `together()` — it takes one `(num, den)` split via a
new `num_den_combined`, so a1 enters the dense path as degree 2 over degree 4 and the denominator
is factored exactly once; `together` converts and factors each distinct denominator once, builds
the numerator directly as `sum(n_i·(L/d_i))` with unit handling and a single outer `Pow(L,−1)`,
and recognises a primitive total-degree-1 denominator as irreducible (this is what removes 3 of
the 4 factorizations in `rules_together`); `ddivrem` takes exact quotients with `div_exact` first
and `dgcd` uses a fraction-free primitive PRS for integral inputs with the rational Euclid as
fallback; `cancel` cancels top-level `Mul` factors first (grouped by hash-consed `ExprId` base,
exponents added, only the uncancelled remainder reaches `num_den`/`from_dag`/`gcd`);
`num_den` returns `(id, ONE)` without cross-multiplying when every child denominator is already
ONE.

Measured: rules_apart a1 0.6823 → 0.1100 ms (6.20×), a2 0.2606 → 0.0765 ms (3.41×); rules_cancel
0.1079 → 0.0409 ms (2.64×); rules_together 0.3015 → 0.0994 ms (3.03×); rules_factor_expr
xy_squared_diff 0.1953 → 0.1868 ms (untouched path). Instruction counts: rules_apart
13,788,641 → 3,575,027 Ir; rules_cancel 3,359,355 → 1,840,097 Ir; rules_together 4,227,532 →
2,389,230 Ir; `factor_multivariate_z` inclusive 2,237,920 → 585,134 Ir. All six cross_bench
checksums for the four key cases are byte-identical to the baseline binary.

Partial / not done: the plan's suggestion to replace apart's private Arena with a ScratchScope
was not implemented (outside the five numbered changes, and it would require routing dense
`Coeff8` arithmetic away from `arena.base_big`, which the hard invariants forbid). The
single-variable fast path inside `factor_multivariate_z` lives in `factor_mpoly.rs`, which this
item may not edit; the algebra-side substitute is the degree-1 irreducibility shortcut in
`together`. Output shape changes: `together` now returns the factored-LCM denominator, and
`cancel` returns the reduced but unexpanded fraction — mathematically equal and canonical, but a
consumer that pinned the old composite DAG shape would see a difference.

### S5-entry — `MPoly::from_dag` memoisation and packed `divides` (`crates/zym-poly/src/{mpoly,div}.rs`)

`from_dag` memoises into a dense first-visit post-order `Vec<Option<MPoly>>` addressed by a small
`ExprId → u32` index, threads the one `MPolyCtx` it builds through every node as `&ctx`, moves
the Add accumulator's context instead of cloning it, and starts Mul/Add from the first child
instead of one/zero. Pow over a single-term base is answered by scaling the packed exponents and
exponentiating the coefficient (`pow_monomial`), declining to the unchanged `pow_poly` whenever
the exponent would leave the guarded field or the base is not a monomial, so values and packing
widths are identical. `divides` keeps its SmallVec fallback but runs it on a `hashbrown::HashMap`
(`crates/zym-poly/src/div.rs:16`) and dispatches to a packed-u64 remainder/heap loop whenever
`words_per_exp == 1`, for both `MPoly` and `NmodMPoly`.

Measured: rules_cancel 3,389,318 → 2,760,676 Ir; factor_mpoly bivar 7,567,300 → 6,979,386 Ir;
trivar 9,360,956 → 8,697,159 Ir; gcd_zp medium 5,363,368 → 4,611,636 Ir; wall rules_cancel
64.41 → 48.37 µs, gcd_zp medium 70.53 → 55.04 µs (host shared with other work, load avg 14–19,
so Ir is the reliable figure).

Partial / not done: `NmodMPoly::from_dag` still uses its `HashMap<ExprId, NmodMPoly>` memo (the
plan named `MPoly::from_dag` only). Literal sharing of one `MPolyCtx` across all memo entries is
impossible without changing the public layout, because `MPoly` owns its `MPolyCtx` and every
mul/add kernel returns a fresh owned context. `max_per_var` was left untouched as instructed.
The id→slot index is a `std::collections::HashMap<ExprId, u32>`
(`crates/zym-poly/src/mpoly.rs:3`, `:292`) rather than a dense per-region `u32` table, because a
dense table regressed `from_dag` on long-lived arenas (rules_expand +29–39%, rules_apart a2 +87%
wall — reported by the item, not re-measured here). zym-poly contains no `foldhash` use.

### S6 — dense kernel (`crates/zym-poly/src/{ctx.rs,mul/array.rs,mul/mod.rs}`)

Four changes: `ctx.rs` precomputes `var_word`/`var_shift`/`deg_word`/`deg_shift` and gives
`pack_into`/`unpack` a `words_per_exp == 1` fast path using only shifts and masks; the bit
budget is split into a true-degree bound plus a maxima-only wrapper, so d ≥ 16 Fateman no longer
repacks to 16-bit fields; the degree-sliced exact and modular scans keep only the zero test
inline and call `#[cold] SliceEmitter::emit_exact`/`emit_nmod` for survivors; the modular inner
loop became unchecked with a const-generic narrow path, and `max_per_var` is computed once per
multiply and threaded as `&[u64]`.

Measured (whole family, callgrind): fateman_z 530,689,594 → 440,718,408 Ir (0.830×); fateman_zp
9,673,925,211 → 3,726,414,698 Ir (0.385×), with identical cross_bench checksums. Out-of-line emit
calls fell 2,950,328 → 222,578 (exact) and 9,007,323 → 599,421 (modular); modular `unpack`
642,356 → 214,025; `MPolyCtx::pack` 63,771 → 15. The modular inner loop is 10 instructions/pair
(`imulq`, no bounds/overflow branch) against 23 instructions/pair with `mulq` and three panic
branches in the baseline binary. Wall clock: fateman_z d8 0.4043 → 0.2760 ms, d10 1.1761 →
0.8713 ms, d12 3.2247 → 2.5756 ms, d14 8.3694 → 7.5571 ms; fateman_zp d10 2.4646 → 1.2340 ms,
d15 30.9612 → 14.1892 ms, d20 216.2613 → 107.0009 ms.

Partial / not done: the cross-architecture advantage against Symbolica was not measured (no
reference implementation is available in this environment and reading Symbolica sources is out of
scope) — only the baseline-zym comparison was made. No whole-kernel Ir/pair figure was derived;
only the static inner-loop instruction count. The plan's doc proposal 6 (output-density bitmap
instead of `pair_count*4`) was not implemented. Clippy was not run (not a named gate). Risk:
degree-ordered products with d ≥ 16 now stay at 8-bit single-word fields instead of being
repacked to 16 bits — the integers are unchanged (proved bit-identical for d = 16 by a dedicated
test) but downstream code keying off `bits == 16` would observe a different width.

### S7 — modular GCD (`crates/zym-factor/src/{brown,dense_mod,nmod_ops}.rs`)

Five changes: evaluation plans (dense box, gather list, max eval exponent, leading-coefficient
operands) are built once per polynomial in `dense_mod::plan_window2` and reused from
`BrownScratch`; `DensePolyMod::column` became `column_into(&mut Vec<u64>)` and a `DenseScratch`
of column buffers is threaded through the content/divide/primitive/gcd helpers, so column reads
stop allocating after warm-up (proved by a counting-allocator unit test);
`nmod_ops::interpolate` inverts all divided-difference denominators with one Montgomery batch
inversion; `gcd_primitive` and `dense primitive2` take one deterministic pseudo-random univariate
degree probe, verified to shrink the gcd_zp medium window from 5 to 4 points, and grow it back
one point after repeated certification failures; the interpolant skips `content_var` +
`h.divides` when `has_unit_coefficient_in(h, hi)` holds, and the two `divide_dense2` calls are
gated by degree and leading-column shape pre-checks while every candidate still passes the exact
divisions.

Measured: gcd_zp medium wall 0.044793 → 0.035276 ms; whole-program Ir 27,356,835 → 21,527,209
at `--reps-scale 2` and 6,849,722 → 5,461,503 at `--reps-scale 0.2`; zym_factor + zym_poly self
Ir 15,312,341 → 11,151,926.

Partial / not done: the plan's §8.9 item 8 second half (zippel `need` change, density-gate
replacement) was not implemented, and §8.9 items 2 and 5 are outside the five changes; change 5's
leading-column pre-check is the shape form rather than an exact divisibility walk (measured
21,527,209 Ir for the shape form against 21,643,765 Ir for the exact form, so the exact walk was
not adopted). Risk: the probe-based window is a heuristic — if the probe point kills the gcd's
leading lo-coefficient the window starts too small and is grown back one point at a time; every
returned candidate is still certified by exact trial division of both operands, but a short window
is not a proof of greatestness (underestimation probability ≈ deg/p per gcd, ~1e-8 at p ≈ 2^30).
Separately, the item reported that the untouched Zippel path can return a proper divisor on
sparse inputs; that was **not reproduced** in this session (see caveat 9).

---

## Verification

### Sprint gate scorecard — 18/18 pass

`benchmarks/compare/results-zv2/scorecard.md:3` — "All 18 gates pass, checksums verify, and no
health check fails." Summary rows: `gates_pass 18` (`:11`), `gates_total 18` (`:12`),
`gates_fail 0` (`:13`), `gates_missing 0` (`:14`), `mismatches 0` (`:15`),
`unverified_groups 0` (`:16`), `leaks 0` (`:20`), `kernel_edits 0` (`:21`), `memory_pass pass`
(`:22`), `verdict PASS` (`:23`). The gate table at `:106-127` contains 18 rows G01–G18 and every
row's status is `pass`; the same rows appear in `benchmarks/compare/results-zv2/scorecard.tsv`
with status `pass`. **No gate failed.**

One flag is recorded: `benchmarks/compare/results-zv2/flags.tsv` holds a single `FLAG` row,
`gate-regression-g07` — G07 `fateman_z {"d":10,"in_terms":1001}` current ratio 1.0272 against the
p42 baseline 0.7516, i.e. >15% slower but still passing its ≤ 1.5× gate. The scorecard summary
reports `cases_flagged 0` (`:17`) because that counter covers case-timing flags, not
gate-regression flags.

### Checksum parity — 0 mismatches

Run in this session: `cd /home/todd/Code/zym && python3 benchmarks/compare/verify_p5ab.py
/home/todd/Code/zym/benchmarks/compare/results-zv2` → `SUMMARY records=792 groups=171
mismatches=0 unverified_groups=0` (exit 0). The script rewrites
`benchmarks/compare/results-zv2/verification.md`; the file was byte-identical before and after
(md5 `b72710acd3c859ab3dfa69fb057aeb55`, 86008 bytes), so the artifact in the repository is
unchanged. The report itself reads `SUMMARY records=792 groups=171 mismatches=0
unverified_groups=0` at `benchmarks/compare/results-zv2/verification.md:7` and "## Mismatches —
None." at `:189-191`.

`scorecard.md` metadata records `checksum_records 792`, `checksum_groups 171`,
`checksum_mismatch_legs 0`, `checksum_mismatch_keys 0`, `checksum_unverified_groups 0`, plus
`isolated_checksum_records 2060` / `isolated_checksum_groups 71` with 0 mismatches.

One spec defect is recorded in the same artifact and left in place: the `numerical_roots` deg20
`maxres` threshold was calibrated to < 1e-8 for the nearest-double legs (numpy < 1e-7), because
no f64 root of that polynomial can reach 1e-10 (`verification.md:10`, under the `## SPEC_DEFECT`
heading at `:9`). No benchmark value was changed, only this per-case threshold.

### Leak audit — 60 rows, 0 failures

Scan run in this session over the top-level `benchmarks/compare/results-zv2/*.jsonl` for
`audit_algebra_leak` and `audit_rules_leak`:

- 60 leak rows total — `zym` 30 and `zym-1t` 30 (each contributes 24 `audit_rules_leak` + 6
  `audit_algebra_leak` rows);
- 30 managed and 30 unmanaged rows;
- `base_big_after − base_big` histogram = `{0: 60}` — **every row has delta 0, so 0 failures**
  (0 managed, 0 unmanaged).

`scorecard.md:20` records `leaks 0` and `:94` records `leak_rows 60`. Separately,
`benchmarks/compare/results-zv2/memory/*.jsonl` holds 46 more records under `mem-*` tags (30 leak
audits + 16 other memory-run records); all 46 have `base_big` delta 0. They are not zym/zym-1t
records, so they are not counted in the 60.

### Peak RSS

From `Maximum resident set size (kbytes)` in the six `benchmarks/compare/results-zv2/memory/*.time`
files, divided by 1024:

| case | kB | MB |
|---|---:|---:|
| audit_algebra_leak | 9156 | 8.9414 |
| audit_rules_leak | 10948 | 10.6914 |
| det_z | 9588 | 9.3633 |
| factor_mpoly | 6228 | 6.0820 |
| factor_z | 5756 | 5.6211 |
| fateman_zp | 32868 | 32.0977 |

`fateman_zp` is the largest at 32.10 MB. These runs use `--reps-scale 0.2`
(`benchmarks/compare/run_p5ab_memory.sh:49`), so they are smoke-test RSS figures, not
full-size workload peaks.

### Workspace gate report

`benchmarks/compare/results-zv2/workspace.md` reports PASS (exit 0) for
`cargo test --workspace --release`, `cargo check --workspace --all-targets`,
`cargo fmt --all --check`, the wasm32 `--no-default-features` check and
`cargo bench --bench p0_arena_intern` (zero-allocation assertions did not panic), and records
`KERNEL_EDITS: none` over 146 kernel files.

**The wasm32 gate covers 4 crates, not 6.** The command actually executed and logged is
`cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-jit -p zym-rules
--no-default-features` (`results-zv2/workspace.md:97`, and the same command in
`benchmarks/compare/check_workspace.sh:156-157`). **`zym-factor` and `zym-linalg` are not in
that check.** The 6-crate form (adding `-p zym-factor -p zym-linalg`) appears only in the sprint
plan draft, not in any executed gate artifact. Two of the crates this sprint changed most
(`zym-factor`, and `zym-linalg` whose test instrumentation was repaired) are therefore not
covered by the recorded wasm32 gate.

**These cargo gates were not re-run in this session** — no timing was re-measured and no source
was rebuilt. The results above are read from `results-zv2/workspace.md` as produced by the
benchmark run, and its logs are in `benchmarks/compare/results-zv2/logs/`.

The sprint's own final merged-tree gate runs (recorded in the task material, **not persisted in
any file under `benchmarks/compare/` or `.zcode/`**) report the same five commands at exit 0 with
`cargo check --workspace --all-targets` at 0 warnings, and a leak audit of `records=30
managed=15 non_zero_delta=0 rss_algebra=13.60MB rss_rules=10.75MB` (13.71MB / 10.79MB on a
second run). Those two numbers have no artifact in the repository and could not be re-checked
here.

---

## Caveats and limits

1. **The "before" column is an archived window, not a same-session baseline.** The zv1 ratios come
   from `benchmarks/compare/results-zv1/` and `results-zv1-isolated/` (measured 2026-11-22); the
   "after" ratios come from the zv2 window (2026-11-23). Within each window the ratio is a
   like-for-like comparison of zym against Symbolica measured in the same window, but the two
   windows are not interchangeable.
2. **Host drift differs between the two windows.** zv1 drift probe: 5.251 → 4.582 → 3.689 ms
   (`benchmarks/compare/results-zv1/drift.tsv`); zv2 drift probe: 3.530 → 3.621 ms, a 1.0257×
   end/start ratio (`benchmarks/compare/results-zv2/drift.tsv`), below the 1.5× drift-flag
   threshold. The sprint's repair investigation reported that the same pre-Wave-1 binary
   re-measured in the zv2 window ran 1.19–1.31× faster in absolute time than its archived zv1
   numbers on four families it never touched (bigint_mul 1.23–1.24, solve_q 1.24–1.31,
   univar_mul_z 1.23–1.26, rules_refine 1.19–1.22). **That measurement exists only in the task
   material**: no log or result file for it is present under `benchmarks/compare/results-zv1*`,
   `results-zv2*` or `.zcode/`, and it was not repeated here. The effect of that absolute-time
   drift on the *ratio* is **not measured** — the numbers in this report should be read as
   zym-vs-Symbolica ratios from two different windows, not as a drift-normalised improvement.
3. **The basis matters.** For the 16 pairs without an isolated family the ratio is computed from
   full-suite minima, and the full-suite and isolated bases give materially different ratios for
   the same pair (e.g. `discriminant_z deg6`: 3.466 isolated vs 2.254 full in zv1; 1.491 vs 1.382
   in zv2). The 23-pair set is reproduced on the same mixed basis the zv1 report used, so the
   set membership is consistent, but a reader comparing against a full-suite-only number will see
   a different value.
4. **The 16-thread column is not a same-core comparison.** Symbolica runs single-threaded under
   its licence, so `zym` 16t measures parallel-path benefit, not per-core efficiency.
5. **16 of 61 pairs have no isolated measurement** (no fresh-process best-of-five): `rules_cancel`,
   `fateman_zp` (3), `gcd_z`, `gcd_zp`, `jacobian_5var`, `solve_lin_sys_16` (2), `solve_univar`
   (2), `sparse_mul_zp`, `ac_replace_sum` (4). They use full-suite minima, which include
   process-level effects that the isolated protocol removes.
6. **Instruction counts and wall-clock figures in §4 were not re-measured here and have no
   persisted artifact.** They are the per-item gate measurements (callgrind and interleaved
   min-of-3) reported in the task material, on a host the items themselves describe as noisy
   (4–20% cycle noise; load average 14–19 during some of the runs). No callgrind or min-of-3 log
   for them exists in the repository, so none of them could be checked. The same applies to the
   item status (`done`, no blockers).
7. **The `p0_arena_intern` criterion reading that is persisted shows improvement on all three
   groups except a wash on `add_like_terms`.** The one criterion run kept for zv2
   (`results-zv2/workspace.md:129,142,155`) reports `add_cache_hit_1m_zero_alloc`
   −5.7987% / −5.5845% / −5.3765%, `mul_cache_hit_1m_zero_alloc` −7.4718% / −7.2583% / −7.0371%,
   and `add_like_terms_1m` −0.0988% / +0.1443% / +0.3948% (p = 0.23, "no change detected"). The
   criterion deltas quoted in the sprint's in-memory gate history (−51.4% / −53.6% / −53.8%, then
   −2.0% / **+11.2%** / +1.0%) are **not recorded in any artifact** in this repository and could
   not be verified; no `+11.2%` mul regression exists in the persisted record, which shows mul
   improved 7.26%. The zero-allocation invariant held in the persisted run (exit 0, no panic).
8. **Correctness was checked by checksum parity on the benchmark corpus, not by a proof.** 0
   mismatches over 792 records / 171 groups, and 0 unverified groups.
9. **One open correctness issue was reproduced in this session; the other was not.** The
   `factor_primitive_squarefree_z` quadratic shortcut (`crates/zym-factor/src/factor_z.rs:1110`,
   shortcut at `:1118`, `isqrt_i128` at `:1124`, parity checks at `:1126-1127`) accepts a floor
   square root without testing `sqrt_disc² == disc`. It is gated on a **monic** leading
   coefficient, so the previously reported non-monic reproducer `factor_multivariate_z(2x²−3)`
   does not reach it and is not a mis-split. A monic reproducer was run against the shipped tree
   in this session: a standalone crate in `/tmp/zym_repro` with path dependencies on the
   workspace crates, built with `cargo run --release --offline`, factoring `x² − 200x − 100`
   returned the factors `x` and `x − 200` (product `x² − 200x`), which **does not reconstruct**
   the input. The same run showed `x² − 3x − 2` (disc 17) and the non-monic `2x² − 3` factoring
   correctly, and `x² − 5x + 6` correctly as `(x−2)(x−3)`. The `gcd_nmod` proper-divisor claim
   (S7, on the untouched Zippel path) was **not reproduced**: a scan in this session over 5227
   sparse 3-variable fixtures (density < 0.25, the `gcd_dispatch.rs:285-286` dispatch
   condition) found 0 disagreements between `gcd_zippel_nmod` and `gcd_brown_nmod`. The code path
   would admit a proper divisor if one were returned — `gcd_dispatch.rs:288-291` accepts the
   Zippel result whenever it divides both operands, and a proper divisor of the true gcd does
   divide both — so the risk is structural, but the specific fixture is not reproducible here.
10. **A pre-existing test-instrumentation race was repaired during the sprint** (a process-global
    `NORM_BOUND_HITS` counter in `crates/zym-linalg/src/dense/solve.rs` and a counting allocator in
    `crates/zym-core/tests/w1arena_dir_alloc.rs`). No production logic was changed, no test was
    deleted or weakened, but the gate suite was intermittently red before that repair. This is
    reported from the task material; the repair's diff was not reviewed here.
11. **The sprint's 23-pair attribution is a source-level argument, not a measurement.** The
    "Fix that explains it" column in §3 maps each pair to the item(s) that edited the
    corresponding code path; it is not an isolated A/B measurement of that item against the pair.
12. **Four of the six non-23 pairs that are slower than Symbolica in zv2 moved up** between the
    two windows: `isolate_real_roots` deg12_mixed 1.408 → 1.637, `jacobian_5var` 0.805 → 1.091,
    `diff_nested` order 2 1.088 → 1.132, `numerical_roots` deg10 1.2698 → 1.2704. No item in
    S1–S7 touches those code paths, so the cause is not identified here.
13. **17 of the 78 Symbolica keys are excluded from every number in this report** (Protocol
    table): 6 Phase 5A/5B keys and 11 others. The Phase 5A/5B figures therefore cover 28 of 34
    Phase 5A/5B keys, and the "overall" figures cover the 61 keys Symbolica could time.
14. **The wasm32 gate artifact covers 4 crates, not 6** (`results-zv2/workspace.md:97`), and does
    not include `zym-factor` or `zym-linalg`.

---

## Next steps

Supported by the data above:

1. **Close the overall-1t target gap.** The target needs geomean < 0.50 and ≥ 48/61 wins; zv2
   is at 0.544 and 36/61. The remaining gap is concentrated: 11 pairs are still ≥ 1.5× slower
   than Symbolica (table in §3 and the ≥1.5× list), and the four worst — `factor_mpoly`
    trivar_lcc 7.379, `rules_cancel` 5.492, `rules_factor_expr` x12_minus_1 3.712,
    `factor_z` cyclotomic_24 3.691 — are in the S1/S2/S4-S5 code paths that already moved
   measurably but not enough. No further items are proposed here because no new source work was
   analysed.
2. **Measure the drift-normalised zv1 → zv2 delta.** Caveat 2 shows the archived zv1 window ran a
   slower host than zv2; an interleaved same-session A/B against the pre-Wave-1 baseline binary
   (as the sprint's repair investigation used) would separate code improvement from host speed.
   The repository already ships the pre-Wave-1 binary and `--drift-probe` for this.
3. **Investigate the four pairs that moved up** (`isolate_real_roots` deg12_mixed +0.229,
   `jacobian_5var` +0.286, `diff_nested` order 2 +0.044, `numerical_roots` deg10 +0.001) before
   the next sprint scores against zv2. No `p0_arena_intern` regression is outstanding: the
   persisted criterion run shows `mul` improved 7.26% and `add` improved 5.58%, with
   `add_like_terms` unchanged (caveat 7).
4. **Fix the confirmed correctness bug** — add the `sqrt_disc² == disc` test to the quadratic
   shortcut in `factor_primitive_squarefree_z`
   (`crates/zym-factor/src/factor_z.rs:1124-1127`), which mis-splits a monic quadratic such as
   `x² − 200x − 100` (caveat 9). It sits in a code path this sprint made hotter. The
   Zippel-path greatestness concern is not reproducible (0 disagreements over 5227 sparse
   fixtures) and is not proposed as a fix on this evidence.
5. **Extend the isolated protocol** to the 16 pairs that currently fall back to full-suite
   minima (`rules_cancel`, `fateman_zp`, `gcd_z`, `gcd_zp`, `jacobian_5var`,
   `solve_lin_sys_16`, `solve_univar`, `sparse_mul_zp`, `ac_replace_sum`), so the next window
   is comparable on one basis rather than two.
6. **Re-run the wasm32 gate with the 6-crate command** the plan calls for, so `zym-factor` and
   `zym-linalg` are covered like the other four crates; the persisted artifact covers 4.
7. **Persist the per-item measurements.** Every "Measured:" figure in §4 currently exists only in
   the sprint's in-memory item results (caveat 6); the callgrind and min-of-3 logs should be
   written next to the results directory so the next window's comparison is auditable.
