# Full-landscape timed campaign — 2026-11-25

Five fresh-process repetitions of the parity plan's 13 tags x 37 families
(284 `(tag, family)` legs, 1420 processes), run serially with one timing
process alive at a time, then merged to one record per `(lib, case, params)`.

## 1. Measured state

| Item | Value |
|---|---|
| zym binary | `target/release/examples/cross_bench` |
| sha256 | `5792ffc926e1fbf70937e894a9ecc357fa90dac6fb216515a70b4655e5c17e26` |
| size / mtime | 12,843,464 bytes / 2026-11-25 14:37:18 +0800 |
| build check | `cargo build -j2 --release --example cross_bench` -> `Finished release profile [optimized] target(s) in 0.53s` (no recompile; binary already current) |
| HEAD | `3159cbf6476f62317ee03246f1fcbfe37bef04a9` perf(p5d2): surpass Symbolica on the Groebner pairs (2026-11-25 14:25:44 +0800), branch `p5d1-p5d2` |

`git status --porcelain` during the campaign (identical before and after):

```
M benchmarks/compare/run_python.py
 M benchmarks/symbolica_bench/src/main.rs
 M examples/cross_bench.rs
?? benchmarks/compare/harnesses/
?? benchmarks/compare/landscape_report.py
?? benchmarks/compare/make_skips.py
?? benchmarks/compare/merge_full_landscape.py
?? benchmarks/compare/results-full-landscape-parity/
?? benchmarks/compare/results-full-landscape/
?? benchmarks/compare/run_full_landscape.sh
?? session.tex
```

The binary hash and mtime were re-checked after the last leg: unchanged, so all
1420 processes measured the same binary.  `env.md`'s snapshot was HEAD `1301eb1`;
the p5d2 commit landed before this campaign, and no file under `crates/` is
modified in the working tree.

## 2. Protocol

```
FL_OUT=benchmarks/compare/results-full-landscape FL_RUNS=5 \
  FL_PLAN=benchmarks/compare/results-full-landscape/plan.json \
  benchmarks/compare/run_full_landscape.sh
```

The plan is byte-identical to the parity phase's `plan.json` (13 tags, 37
families, 284 legs); nothing in the parity notes made a `(tag, family)` leg
unusable.  Every leg ran in a fresh process with its own untimed warm-up and
`reps` timed runs; the pair's reported `min_ms`/`median_ms`/`max_ms`/`reps` come
from the single fastest of the five fresh-process records (merge rule in
`merge_full_landscape.py`).

## 3. Drift series

`P5AB_OUT=benchmarks/compare/results-full-landscape bash benchmarks/compare/run_p5ab_drift.sh <label>`;
`drift.tsv` is append-only and was never edited by hand.

| label | drift_probe_ms | UTC timestamp | ratio vs start |
|---|---|---|---|
| start | 2.793123 | 2026-11-25T11:31:47Z | 1.0000 |
| mid1 | 2.997174 | 2026-11-25T12:11:45Z | 1.0731 |
| mid2 | 3.877653 | 2026-11-25T12:17:28Z | 1.3883 |
| end | 3.594975 | 2026-11-25T12:37:51Z | 1.2871 |
| end2 | 2.963341 | 2026-11-25T13:01:53Z | 1.0609 |

`end/start = 1.287081` (>= 1.25), so per the protocol the last
third of the families was re-run after a pause and the drift re-probed: the 13
families `rules_apart`, `rules_together`, `rules_factor_expr`, `diff_nested`,
`jacobian_5var`, `trig_morrie`, `simplify_fast_10k`, `calc_series`, `calc_limit`,
`calc_integrate`, `calc_sum`, `jit_eval_medium`, `jit_eval_large_dag` (the families
that ran after 20:17 in the 66-minute first window).  The re-run overwrote their
`run1..5` files with the same five-run protocol; `end2/start = 1.060942`,
and that is the final ratio.  First-window copies of those 13 families' files
are kept under `logs/pre-rerun/`.

## 4. Wall clock

| Window | Start | End | Elapsed |
|---|---|---|---|
| campaign, phase 1 (all 37 families, 5 runs) | 19:32:05 | 20:37:39 | 65 min 34 s |
| pause + drift probe (`end`, 20:37:51) | 20:37:39 | 20:41:09 | 3 min 30 s |
| phase 2: re-run of the last 13 families | 20:41:09 | 21:01:45 | 20 min 36 s |
| whole campaign (start probe to last leg) | 19:31:47 | 21:01:45 | 89 min 59 s |

The last leg of the campaign was `alkahest.jit_eval_large_dag.run5`; the ten
numpy `jit_eval_*` files carry a later mtime because `make_skips.py` appended
their explicit skip records after the campaign (their timed records were kept
byte for byte), so those ten mtimes are excluded from every mtime-derived figure
in this report.

## 5. Per tag

`leg time` is the sum of the serial per-leg completion deltas (each leg's
elapsed = its run-file completion time minus the previous leg's), excluding the
3.5-minute pause between the two windows.  It is a derived wall-clock share, not
a benchmark number.  Because the last 13 families were measured twice, the column
covers the final measurement set (families 1-24 from phase 1 plus the 13 re-run
families from phase 2), so its total (3933 s) is smaller than the 89 min 59 s
campaign span.

| tag | families | run files | raw JSON records (5 runs) | merged timed | merged skip-only | leg time (s) |
|---|---:|---:|---:|---:|---:|---:|
| zym | 37 | 185 | 555 | 111 | 0 | 17 |
| zym-1t | 37 | 185 | 555 | 111 | 0 | 28 |
| flint | 19 | 95 | 290 | 52 | 6 | 60 |
| gmpy2 | 5 | 25 | 75 | 15 | 0 | 970 |
| sympy | 35 | 175 | 495 | 96 | 3 | 2254 |
| symengine | 22 | 110 | 325 | 35 | 30 | 289 |
| ginacsym | 32 | 160 | 455 | 42 | 49 | 150 |
| symbolica | 37 | 185 | 555 | 73 | 38 | 69 |
| giac | 35 | 175 | 500 | 83 | 16 | 66 |
| msolve | 3 | 15 | 40 | 8 | 0 | 2 |
| alkahest | 11 | 55 | 130 | 20 | 6 | 17 |
| simplipy | 9 | 45 | 70 | 1 | 13 | 12 |
| numpy | 2 | 10 | 60 | 6 | 6 | n/a |
| **total** | **284** | **1420** | **4105** | **653** | **167** | **3933** |

Footnotes on the two derived columns:

* **numpy**: its ten `jit_eval_medium`/`jit_eval_large_dag` run files were
  rewritten in place by the post-campaign `make_skips.py` append, so their
  completion times no longer measure the leg; numpy's leg time is not reported.
  The two numpy legs that sit between the symbolica and alkahest legs of those
  families are therefore counted inside alkahest's row; the total is unaffected.
* The driver is family-major and interleaves tags inside every family, so the
  tag-attributable shares are the only per-tag wall clock the timeline supports.

## 6. Record counts

* 1420 run files (`<tag>.<family>.run1..5.jsonl`), 4105 raw JSON records.  The
  raw count includes skip lines and therefore includes the 30 explicit numpy skip
  lines appended after the campaign (6 pairs x 5 runs); the files before that
  append held 4075.
* merged: **820 pairs = 653 timed + 167 skip-only**
  (`pairs.tsv`, one row per `(lib, case, params)`).
* every skip-only pair was skipped in all five runs (`skipped` column = 5); no
  pair is a mix of timed and skipped runs.
* zym and zym-1t: 111 timed pairs each, 0 skips (they are the checksum baseline).
* 64 distinct skip-reason strings; the full text of every pair's reason is in
  `merged/verification.md` (section "Skips") and in the `skipped` key of the
  merged records.

## 7. Gaps and their reasons

No `(tag, family)` leg failed: `failures.tsv` was not created and both driver
runs ended with `0 failed/missing legs`.  Gaps are therefore pair-level, not
leg-level.  Skip-only pairs per tag, with every distinct reason (count x text,
long strings truncated here; full text in `merged/verification.md`):

**flint** — 6 skip-only pairs

* 3x FLINT has no symbolic root solver (fmpz_poly.roots() only returns integer roots)
* 3x python-flint has no symbolic ring: fmpz_mat/fmpq_mat entries are concrete integers/rationals

**sympy** — 3 skip-only pairs

* 2x SymPy's Poly is dense (DMP) and sympy.polys.rings is pure Python: the 1000-term sparse product takes 434 s and the 4000-term one ~6,643 s, out of budget
* 1x SymPy expand of the 35,960-term (1+x+y+z+t)^14 product exceeds the budget (>300 s for one pass)

**symengine** — 30 skip-only pairs

* 5x SymEngine Python bindings expose no symbolic integrate API
* 5x SymEngine Python bindings expose no limit/gruntz API
* 5x SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain
* 3x SymEngine Python bindings expose no summation/Gosper API
* 3x SymEngine 0.15.0 Python wheel exposes no integer HNF/SNF/LLL normal forms
* 3x SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching
* 2x SymEngine 0.15.0 Python bindings expose no apart()
* 2x SymEngine 0.15.0 factor() factorises integers, not expressions (it raises "Integer required")
* 1x SymEngine 0.15.0 Python bindings expose no together()
* 1x SymEngine 0.15.0 Python wheel exposes no simplify()/rewrite engine

**ginacsym** — 49 skip-only pairs

* 5x ginacsympy.integrate is not an antiderivative: x^2 maps to x^3 (the 1/(n+1) factor is missing) and products keep only the boundary term, so no integral check...
* 5x ginacsympy has no GF(p) coefficient domain; only exact integer/rational arithmetic is exposed
* 4x ginacsympy.limit is substitution-based: it returns 0 for sin(x)/x and (tan(x)-sin(x))/x^3 at x=0 in all directions dir=+-/+/- (true limits 1 and 1/2), leaves...
* 4x ginacsympy factor() is GiNaC's integer/rational factorisation; there is no GF(p) domain
* 4x ginac's factor() sign distribution is nondeterministic across processes (unit=1 evals=25,29,37,486,1051 vs unit=-1 evals=-486,-29,25,37,1051 for non_monic_pr...
* 3x ginacsympy exposes no summation/Gosper API
* 3x ginacsympy exposes no integer HNF/SNF/LLL normal forms
* 3x ginacsympy exposes no real-root isolation
* 3x ginacsympy.solve returns an empty solution list for every input tested (2*x-6, x^2-1, x^4-5x^2+4 and the Katsura system); only the linear lsolve front end works
* 2x ginacsympy exposes no polynomial discriminant
* 2x ginac's factor() sign distribution is nondeterministic across processes (the leading sign and the negated factor swap for bivar_deg6/trivar_lcc); the product...
* 2x ginacsympy.gcd returns 1 for gcd(G*P, G*Q) on both fixtures while gcd(X, X) = X, so no gcd value can be read from the library
* 2x ginacsympy has no GF(p) coefficient domain
* 2x ginacsympy exposes fsolve (one root in a numeric bracket) but no all-roots numerical solver
* 2x ginacsympy.apart returns the input unchanged for both fixtures (no partial-fraction decomposition)
* 2x ginacsympy exposes no canonicaliser/trigsimp rule engine (Simplify is a different algorithm, not fu/trigsimp)
* 1x ginacsympy.simplify segfaults (SIGSEGV) partway through the 10,000-expression corpus; the crash point is not deterministic (observed between expressions 400 ...

**symbolica** — 38 skip-only pairs

* 7x Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; Atom::solve is an equation solver, not a d...
* 5x Symbolica 3.0.2 has no symbolic integration API
* 5x Symbolica 3.0.2 has no limit/gruntz API
* 4x Symbolica 3.0.2 exposes no matrix solve/LU API and no exact rational solution certificate; Atom::solve is a symbolic equation solver, not the matrix kernel t...
* 3x Symbolica 3.0.2 has no Gosper/summation API
* 3x Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness
* 3x Symbolica 3.0.2 exposes no GPU/WebGPU batch evaluator; only the CPU ExpressionEvaluator is available
* 3x Symbolica's ExpressionEvaluator has a single compile path; no CPE/reuse/scalar variants exist to measure
* 3x Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness
* 2x Symbolica has no Fu/trigsimp/simplify front end

**giac** — 16 skip-only pairs

* 6x the giac 2.1.0 public API/CLI exposes no equivalent operation: the family is a zym-internal kernel (bit/integer or expression-DAG machinery) with no giac ent...
* 4x giac 2.1.0 built without NTL/PARI: factor(poly % p) does not terminate (measured: a 120 s per-case timeout on the deg-20 fixture, and x^20+x+1 mod 998244353 ...
* 1x giac's hermite()/smith()/lll() return the normal form without the unimodular transform cross_bench certifies (detu/ua), and no public API returns the pair
* 1x cross_bench's corpus digest requires byte-identical rendered output for 10,000 expressions; giac's renderer is not a drop-in for the zym canonical printer (n...
* 1x giac solve() returns radicals/rootof objects, but cross_bench's roots_checksum_fixed canonicalisation of the returned roots has no stable giac representation
* 1x attempted but the canonical rational-function signature (numerator+denominator normalised by the denominator LC) has no direct giac public representation; sk...
* 1x giac has trigexpand/trigsimplify but no fu() rewrite engine; the cross_bench fingerprint is produced by zym's fu rule set
* 1x giac has no trigsimp entry point with cross_bench's fingerprint (simplify(...,trig) is a different rule set)

**alkahest** — 6 skip-only pairs

* 3x alkahest's batch GPU path needs the cuda feature (LLVM 21 + CUDA driver); this host has neither, so the leg is a CPU-only build
* 1x alkahest CompileConfig has no common-pair-elimination toggle (only expected_evals/force_tier)
* 1x alkahest CompileConfig has no slot-reuse toggle (only expected_evals/force_tier)
* 1x alkahest public API has no Fu algorithm; simplify_trig is rule-based trig simplification, not Fu

**simplipy** — 13 skip-only pairs

* 2x simplipy-core has no differentiation entry point
* 2x simplipy-core has no apart()/partial-fraction entry point
* 2x simplipy-core has no expand() entry point; its public API is ac_simplify plus notation conversion
* 2x simplipy-core has no factor() entry point; its public API is ac_simplify plus notation conversion
* 1x simplipy-core has no differentiation/Jacobian entry point
* 1x simplipy-core has no cancel() entry point; its public API is ac_simplify plus notation conversion
* 1x simplipy-core has no together() entry point; its public API is ac_simplify plus notation conversion
* 1x simplipy-core has no fu entry point; the Engine only runs its learned AC rewrite set
* 1x simplipy-core has no trigsimp entry point; the Engine only runs its learned AC rewrite set

**numpy** — 6 skip-only pairs

* 4x NumPy has no compile phase (lambdify returns a closure: there is no instruction-selection variant nocpe/noreuse/scalar to measure) and this harness measures ...
* 2x numpy leg measures the cpu tier only: the gpu-f32 tier is zym's single-precision (f32) emulation path and has no NumPy implementation in this harness

### Pairs filled in explicitly by `make_skips.py`

Every `(tag, family)` leg produced records, so no family-level skip was needed.
Six numpy pairs inside two measured families had no harness record and would
otherwise have been silently absent; they now carry explicit skip records in
all five run files (identical reasoning to the parity pass):

* `jit_eval_medium` 2 pairs (`phase=eval`, `tier=gpu-f32`, n_pts 65536 and
  1000000): *numpy leg measures the cpu tier only: the gpu-f32 tier is zym's
  single-precision (f32) emulation path and has no NumPy implementation in this
  harness*.
* `jit_eval_large_dag` 4 pairs (1 x `tier=gpu-f32`, and the 3 `phase=compile`
  variants `nocpe`/`noreuse`/`scalar`): *NumPy has no compile phase (lambdify
  returns a closure: there is no instruction-selection variant
  nocpe/noreuse/scalar to measure) and this harness measures the cpu tier only
  (gpu-f32 is zym's single-precision emulation path)*.

### Out of reach, not in the plan

* **cumodp** is not one of the plan's 13 tags.  Per `env.md` section 6.1 it is
  unusable on this host: no `nvcc`, no `nvidia-smi`, no `/dev/nvidia*`, no
  CUDA toolkit, no NVIDIA kernel module (only the Radeon 780M iGPU).  No
  cumodp number exists and none is reported.

## 8. Gate

```
$ python3 benchmarks/compare/verify_p5ab.py benchmarks/compare/results-full-landscape/merged
SUMMARY records=820 groups=111 mismatches=0 unverified_groups=0
$ echo $?
0
```

`merged/verification.md` was written by that run.  No tolerance was changed and
no verifier code was modified in this campaign.

## 9. Notes and anomalies

* `merge_full_landscape.py` reported one checksum conflict:
  `ginacsym/jacobian_5var {"entries":25,"vars":5}` with `ops=128` in some runs
  and `ops=130` in others.  `ops` is an informational key that is never gated;
  all 25 `j*` values are identical across runs and the verifier reports 0
  mismatches.  The winning record's `note` carries the conflict.
* giac's `--only-case discriminant_z` leg also emits `resultant_z`
  (`bivar_deg5`), so that giac pair is measured in two families' run files
  (10 timed records instead of 5).  Same case, same params, identical
  checksum; the merge rule takes the minimum, 0.371795 ms from the
  `resultant_z` family (the `discriminant_z` emissions start at 0.4323 ms).
* `groebner_fp` variant `katsura5_fp` is included because the inclusion
  condition held: zym measured 3.08992 ms (< 5 s).  It is measured with
  `reps=1` in every leg.
* `groebner_fp` `cyclic4_fp`/`katsura4_fp`, `groebner_q`
  `cyclic4_q`/`katsura3_q`/`katsura4_q`, `solve_poly_system`
  `katsura3`/`circle_hyperbola`, and `simplify_fast_10k`
  (`corpus=e4bae59bbc36d9c1`, `ok=10000`) are all present and verified.

## 10. Artifacts

| Path | Contents |
|---|---|
| `<tag>.<family>.run1..5.jsonl` | raw per-process JSONL (fresh process per file) |
| `pairs.tsv` | one row per `(lib, case, params)`; empty `min_ms` = skip-only |
| `merged/<tag>.jsonl` | one record per pair, minimum over the five runs |
| `merged/verification.md` | verifier report, including every skip text |
| `drift.tsv` | the five drift samples (start, mid1, mid2, end, end2) |
| `logs/pre-rerun/` | first-window copies of the 13 re-run families' run files |
| `logs/` | per-leg stderr, `skips.log` (no failures.tsv: no leg failed) |
| `plan.json` | the tag -> families plan this campaign ran |

## Appendix: per-family measurement windows

Computed from run-file completion times, excluding the ten numpy jit files
whose mtime was changed by the post-campaign skip append.

| family | first leg | last leg | span |
|---|---|---|---|
| bigint_mul | 19:32:05 | 19:32:14 | 8.9 s |
| univar_mul_z | 19:32:14 | 19:33:14 | 59.3 s |
| fateman_z | 19:33:14 | 19:47:43 | 869.3 s |
| fateman_zp | 19:47:43 | 20:02:58 | 915.3 s |
| sparse_mul_zp | 20:02:59 | 20:10:40 | 460.8 s |
| factor_fp | 20:10:40 | 20:10:47 | 7.0 s |
| factor_z | 20:10:47 | 20:10:54 | 6.6 s |
| factor_mpoly | 20:10:54 | 20:11:01 | 6.8 s |
| gcd_z | 20:11:01 | 20:11:07 | 6.7 s |
| gcd_zp | 20:11:07 | 20:11:14 | 6.8 s |
| resultant_z | 20:11:14 | 20:11:21 | 7.2 s |
| discriminant_z | 20:11:22 | 20:11:28 | 6.8 s |
| isolate_real_roots | 20:11:28 | 20:11:35 | 6.8 s |
| numerical_roots | 20:11:35 | 20:11:44 | 8.5 s |
| solve_poly_higher | 20:11:44 | 20:11:51 | 7.4 s |
| groebner_fp | 20:11:51 | 20:12:00 | 8.4 s |
| groebner_q | 20:12:00 | 20:12:04 | 4.4 s |
| solve_poly_system | 20:12:04 | 20:12:21 | 17.4 s |
| det_z | 20:12:22 | 20:16:04 | 222.5 s |
| solve_q | 20:16:04 | 20:16:19 | 14.6 s |
| sym_matrix | 20:16:19 | 20:16:31 | 12.3 s |
| int_forms | 20:16:31 | 20:16:40 | 9.3 s |
| rules_expand | 20:16:40 | 20:16:55 | 14.4 s |
| rules_cancel | 20:16:55 | 20:17:02 | 7.6 s |
| rules_apart | 20:41:09 | 20:41:16 | 7.5 s |
| rules_together | 20:41:16 | 20:41:24 | 7.9 s |
| rules_factor_expr | 20:41:24 | 20:41:32 | 7.8 s |
| diff_nested | 20:41:32 | 20:41:40 | 8.2 s |
| jacobian_5var | 20:41:40 | 20:41:49 | 9.2 s |
| trig_morrie | 20:41:50 | 20:42:09 | 19.9 s |
| simplify_fast_10k | 20:42:10 | 21:00:36 | 1105.9 s |
| calc_series | 21:00:36 | 21:00:54 | 18.1 s |
| calc_limit | 21:00:54 | 21:01:02 | 8.2 s |
| calc_integrate | 21:01:02 | 21:01:11 | 9.5 s |
| calc_sum | 21:01:11 | 21:01:20 | 8.1 s |
| jit_eval_medium | 21:01:20 | 21:01:35 | 14.9 s |
| jit_eval_large_dag | 21:01:36 | 21:01:45 | 9.7 s |

## Appendix B: families run per tag

Every listed family has exactly five run files for the tag; the list is
identical to `plan.json`'s entry for that tag.

* **zym** (37): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp, factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp, resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher, groebner_fp, groebner_q, solve_poly_system, det_z, solve_q, sym_matrix, int_forms, rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k, calc_series, calc_limit, calc_integrate, calc_sum, jit_eval_medium, jit_eval_large_dag
* **zym-1t** (37): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp, factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp, resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher, groebner_fp, groebner_q, solve_poly_system, det_z, solve_q, sym_matrix, int_forms, rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k, calc_series, calc_limit, calc_integrate, calc_sum, jit_eval_medium, jit_eval_large_dag
* **flint** (19): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp, factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp, resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher, det_z, solve_q, sym_matrix, int_forms
* **gmpy2** (5): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp
* **sympy** (35): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp, factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp, resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher, groebner_fp, groebner_q, solve_poly_system, det_z, solve_q, sym_matrix, int_forms, rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k, calc_series, calc_limit, calc_integrate, calc_sum
* **symengine** (22): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp, det_z, solve_q, sym_matrix, int_forms, rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k, calc_series, calc_limit, calc_integrate, calc_sum
* **ginacsym** (32): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp, factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp, resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher, det_z, solve_q, sym_matrix, int_forms, rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k, calc_series, calc_limit, calc_integrate, calc_sum
* **symbolica** (37): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp, factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp, resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher, groebner_fp, groebner_q, solve_poly_system, det_z, solve_q, sym_matrix, int_forms, rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k, calc_series, calc_limit, calc_integrate, calc_sum, jit_eval_medium, jit_eval_large_dag
* **giac** (35): bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp, factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp, resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher, groebner_fp, groebner_q, solve_poly_system, det_z, solve_q, sym_matrix, int_forms, rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k, calc_series, calc_limit, calc_integrate, calc_sum
* **msolve** (3): groebner_fp, groebner_q, solve_poly_system
* **alkahest** (11): rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k, jit_eval_medium, jit_eval_large_dag
* **simplipy** (9): rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k
* **numpy** (2): jit_eval_medium, jit_eval_large_dag
