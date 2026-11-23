# Phase 5A/5B - Full-Stack Regression and Cross-Library Benchmark Audit

**Date:** 2026-11-21. Evidence collection runs from the first drift probe at 2026-11-21T16:06:24Z to the workspace gate report at 2026-11-22T08:25:01+08:00; the campaign date is 2026-11-21.

**Host:** AMD Ryzen 7 8845H, 16 logical cores, 16 GiB RAM, WSL2 (`Linux 6.18.58.1-microsoft-standard-WSL2 x86_64 GNU/Linux`, `benchmarks/compare/results-p5ab/workspace.md:5`).

**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09); cargo 1.100.0 (3acc79c0c 2026-11-05) (`benchmarks/compare/results-p5ab/workspace.md:6-7`).

**Reference versions:** Symbolica 3.0.2 and SymEngine 0.15.0 are recorded. FLINT, SymPy, NumPy and gmpy2 have no version recorded in this run (`benchmarks/compare/results-p5ab/scorecard.tsv` META rows `version_symbolica`, `version_symengine`, `reference_versions`, `reference_versions_missing`; also `benchmarks/compare/results-p5ab/scorecard.md:32-35`).

**Data locations:** `benchmarks/compare/results-p5ab/` (full-suite JSONL, `scorecard.md`, `scorecard.tsv`, `verification.md`, `flags.tsv`, `drift.tsv`, `memory/` and the kernel hash manifests); `benchmarks/compare/results-p5ab-isolated/` (five fresh-process runs per tag and family); `benchmarks/compare/results-p5ab-parity/` (reduced-reps one-process-per-tag parity artifacts). All paths are relative to the repository root.

**Verdict:** **FAIL** — 17 of 18 gates pass and G03 fails; the checksum, leak-audit and formatting health rows are also red (`benchmarks/compare/results-p5ab/scorecard.md:1-3`, `:630-649`).

## Executive summary

Seventeen of the eighteen Phase 4.2 gates pass; the only gate failure is G03 (`det_z` n=32, 1.7191× FLINT against a ≤1.5× target), the overall verdict is FAIL, no full-suite case regressed above the 1.15× band, and only G07 (`fateman_z` d=10, 1.3507× its mixed Phase 4.2 baseline) carries the scorer's >15% gate-regression flag, in a way that is not measurement-stable across fresh-process windows. zym and the references agree on 33 of the 34 Phase 5B groups; the sole disagreement is `solve_poly_higher {"variant":"quartic_irreducible"}`, where zym returns two non-roots and two `nan` while Symbolica, SymEngine and SymPy agree on four valid roots, and the remaining 82 of the 85 full-suite mismatch legs are comparison-policy artifacts (formatting, schema or unclassified keys). Peak memory is clean for the one capped case (`fateman_zp` 35.09 MB against 45 MB), but the leak audit is not: 10 of 60 rows (all managed) fail across five operations, `isolate_real_roots` alone retains 19,347,081 BigArena entries and 3,419,108 kB of RSS per 1,000 calls, and the algebra audit process peaks at 6.79 GB.

## Host Drift Probe Log

`benchmarks/compare/results-p5ab/drift.tsv` contains four rows: an initial `probe` calibration plus the three campaign probes `start`, `mid` and `end`.

| Label | Probe time (ms) | Timestamp (UTC) |
|---|---:|---|
| `probe` | 2.959606 | 2026-11-21T16:06:24Z |
| `start` | 2.944538 | 2026-11-22T00:01:04Z |
| `mid` | 2.983300 | 2026-11-22T00:08:12Z |
| `end` | 3.472220 | 2026-11-22T00:25:00Z |

End/start = 3.472220 / 2.944538 = **1.179207**, i.e. the host was 17.92% slower at the end of the collection than at the start. That is below the scorer's hard drift flag (`DRIFT_FLAG_RATIO = 1.5`, `benchmarks/compare/score_p5ab.py:79`) but above the 1.15× band used for case and gate regression flags (`REG_RATIO = 1.15`, `score_p5ab.py:78`). The absolute gates are not drift-normalized: G13 and G14 sit at 70.5% and 73.2% of their 6.5 ms and 3.8 ms targets, leaving only 29.5% and 26.8% headroom, so a 17.9% host slowdown consumes most of that margin (`scorecard.md:117-120`). Absolute-gate pass/fail must therefore be read as measured inside this window; the same-session zym/reference ratios are the drift-robust signal. The `start = mid = end = -1 ms` sentinel supplied in the run brief is contradicted by these four recorded samples and is treated as unusable.

## Method

The campaign used one protocol across all four artifacts.

- **Full suite.** `benchmarks/compare/run_p5ab.sh` built `target/release/examples/cross_bench` and the Symbolica harness and then ran one process per tag — `zym`, `zym-1t` (`RAYON_NUM_THREADS=1`), `flint`, `sympy`, `symengine`, `numpy`, `gmpy2` and `symbolica` — writing `results-p5ab/<tag>.jsonl` only after a successful exit (`run_p5ab.sh:68-123`). The canonical `zym` tag uses host-default threads; the scorecard records the thread count as not recorded even though the host has 16 logical cores (`scorecard.md:92-95` and the host line above).
- **Isolated best-of-five.** `run_p5ab_isolated.sh` launched a fresh process five times for every `(tag, family)` pair with the exact `--only-case <family>` filter, for seven tags (gmpy2 has no isolated arm) and 23 families — the nine Phase 4.2 gate families plus the 14 Phase 5B families (`run_p5ab_isolated.sh:21-46,108-131`). Every gate and cross-library current value in this report uses the minimum `min_ms` across the five runs per tag. Reference arms were collected in the same campaign window but sequentially rather than interleaved; §4 P2-1 records the limitation this creates.
- **Peak memory.** Six `/usr/bin/time -v` runs, one fresh process per case, for `fateman_zp`, `det_z`, `factor_z`, `factor_mpoly`, `audit_rules_leak` and `audit_algebra_leak`, each under `--reps-scale 0.2 --only-case <case>`; the report uses the `Maximum resident set size (kbytes)` line from each `memory/<case>.time` (`run_p5ab_memory.sh:18-25,40-62`).
- **1,000-call arena audits.** The two audit cases execute a hard-coded 1,000-call loop independent of `--reps-scale`; `managed=true` calls `arena.reset_scratch()` before each call and `managed=false` does not. The algebra audit varies coefficient-shifted copies of the degree-8 sd3, f8, g8 and Wilkinson-8 inputs; the rules audit varies trig, rational, `diff`, `refine`, `factor_expr`, `apart` and inequality expressions (`examples/cross_bench.rs:3863-3988`, `:3990-3998`, `:4054-4105`). The recorded deltas are `base_big`, base/scratch node and ext counts, and a `VmRSS` point-to-point difference.
- **Kernel manifest.** Before the session, 135 `.rs` and `.wgsl` files under `crates/` were SHA-256 hashed into `results-p5ab/kernel-hashes-before.txt`; the post-session hashes are in `results-p5ab/logs/kernel-hashes-current.txt`. During this assembly I ran `sha256sum -c benchmarks/compare/results-p5ab/kernel-hashes-before.txt` (135 `OK`, 0 `FAILED`, exit 0) and `diff -q` between the two 135-line manifests (exit 0, no output).
- **Drift.** Scalar probes were taken at the four timestamps in the table above (`run_p5ab_drift.sh`; `drift.tsv:1-4`).

**Parity gate.** Before the long timing runs, `run_p5ab_parity.sh` ran the 14 Phase 5B cases (34 groups) once per tag with `--reps-scale 0.1` — a reduced-repetition cross-library correctness check, not a timing source — over seven tags (gmpy2 absent), producing 238 records (`run_p5ab_parity.sh:1-8,16-18,56-75`). The parity directory contains only the seven per-tag JSONLs and the final `verification.md`; the brief's statement that the gate was abandoned after three rounds has no round log in the directory and could not be corroborated.

**Verification and scoring.** `verify_p5ab.py` treats each `zym` record as the baseline and compares every other leg's ordered `key=value` checksum to it; integer keys and `sig`/`evals` are exact, `m*` uses 1e-6 absolute tolerance, `r*` 1e-12, and `v*`/`sre`/`sim`/`sabs`/`sabsim` 1e-9, while `terms`, `nodes`, `ngroups`, `n_terms` and `maxres` are informational (`verify_p5ab.py:6-7,51,85-87`). `score_p5ab.py` selects each gate's current value from the isolated best-of-five and each Phase 4.2 baseline from the `results-p42*` records using the documented fallback (`score_p5ab.py:1490-1517`).

## Phase 5B workload sizes

The 14 Phase 5B cases contribute 34 `(case, params)` groups. The sizes below are taken from the case constructors (`examples/cross_bench.rs:3068-3830`) and the observed factor/output counts from the zym checksums (`benchmarks/compare/results-p5ab/zym.jsonl`). Variant names are catalog labels, not always degree statements: both `factor_mpoly` inputs, for example, factor with signatures implying total degree 5 despite the `bivar_deg6` label. Reference coverage counts only libraries that returned a measured (non-skip) record; zym and zym-1t are excluded.

| Case (groups) | Variants measured | Degree / terms of the input | Observed factors / output | References |
|---|---|---|---|---|
| `factor_fp` (4) | deg20 and deg40 at p=65537 and p=998244353 | Dense degree-20 (21 coefficients) and degree-40 (41 coefficients) inputs | 8 (deg20/p65537), 11 (deg20/p998244353), 12 (deg40/p65537) and 18 (deg40/p998244353) irreducible factors, all multiplicity 1 | 3: FLINT, SymPy, Symbolica |
| `factor_z` (4) | cyclotomic_24, non_monic_prod, swinnerton_dyer_s3, swinnerton_dyer_s4 | Degree 24 (`x^24-1`), degree 7, degree 8, degree 16 | 8 factors (degrees 1,1,2,2,2,4,4,8); 5 factors (1,1,1,2,2); 1 irreducible degree 8; 1 irreducible degree 16 | 3 |
| `factor_mpoly` (2) | bivar_deg6, trivar_lcc | Products of three dense factors; observed signatures imply total degree 5 in both the bivariate and the 3-variable case | 3 factors each: degrees 1,1,2 with multiplicities 1,2,1, and degrees 1,2,2 with multiplicities 1,1,1 | 3 |
| `resultant_z` (2) | univar_deg8, bivar_deg5 | Degree-8/degree-8 dense pair (9+9 coefficients); degree-5 bivariate pair (7 and 6 terms) | 40-bit resultant `644821329943`; degree-25 resultant in y with 26 terms and 12-bit maximum coefficient | 3 |
| `discriminant_z` (2) | deg6, deg8 | Degree 6 (7 coefficients); degree 8 (9 coefficients) | 26-bit discriminant `44006581`; 43-bit discriminant `5073587599585` | 3 |
| `isolate_real_roots` (3) | wilkinson_8, quintic, deg12_mixed | Degree 8; degree 5 (`x^5-x-1`); degree 12 | 8 real roots; 1 real root; 6 real roots | 3 |
| `numerical_roots` (2) | deg10, deg20 | Degree 10; sparse degree 20 (`x^20-55x^16+1023x^12-7645x^8+21076x^4-14400`) | 10 roots; 20 roots | 4: FLINT, SymPy, NumPy, Symbolica |
| `solve_poly_higher` (3) | cubic, quartic_factorable, quartic_irreducible | `x^3-3x-1`; `x^4-5x^2+4`; `x^4+x^3-4x^2-4x+1` | 3 roots; 4 roots; 4 roots expected, but zym returns 2 finite non-roots plus 2 `nan` (finding F1) | 3: SymPy, SymEngine, Symbolica |
| `solve_inequality` (3) | quad_x2_lt_4, product, quintic | `x^2<4`; `(x^2-2)(x-3)<0`; `x^5-x-1<0` | 2 boundaries; 3 boundaries; 1 boundary | 1: SymPy |
| `rules_factor_expr` (2) | x12_minus_1, xy_squared_diff | `x^12-1` (degree 12); `(x+y)^2(x-y)` (degree 3) | 6 factors; 2 factors | 2: SymPy, Symbolica |
| `rules_apart` (2) | a1, a2 | `(2x^2+3x+4)/((x-1)^2(x^2+1))`; `1/(x^4-1)` | 3 partial-fraction terms each | 2 |
| `rules_collect` (1) | three_var_50 | 50-term sum over `x^(i mod 4) y^(i mod 3) z^(i mod 5)`, i=0..49 | 4 collected degree groups | 2 |
| `rules_together` (1) | four_terms | 4 rational terms, denominator degree up to 2 | 1 combined fraction | 2 |
| `rules_refine` (3) | pos, neg_x, neg_y | `sqrt(x^2)+abs(y)+log(exp(z))` under three assumption assignments | 3 input terms; outputs report surviving sqrt/abs/log/exp nodes | 1: SymPy |

All 34 groups have zym and zym-1t records. gmpy2 skips all 34; the other reference skips are API-absence skips listed in §2.5, not lost measurements.

## Verification

**Checksum counts.**

| Pass | Records | Groups | Mismatch legs | Unverified groups | Evidence |
|---|---:|---:|---:|---:|---|
| Full suite | 776 | 181 | 85 | 10 | `benchmarks/compare/results-p5ab/verification.md:5-7` |
| Isolated (last run per tag) | 2,055 | 72 | 32 | 1 | `scorecard.md:633` |
| Parity (reduced reps) | 238 | 34 | 3 | 0 | `benchmarks/compare/results-p5ab-parity/verification.md:5-7` |

The parity count is 34 groups × 7 tags; gmpy2 is not in that run.

**Workspace health gates.**

| Check | Result | Evidence |
|---|---|---|
| `cargo test --workspace --release` | PASS (exit 0) | `workspace.md:15` |
| `cargo check --workspace --all-targets` | PASS, 0 warnings | `workspace.md:67-68` |
| `cargo fmt --all --check` | **FAIL** (exit 1) | `workspace.md:82` |
| wasm32 no-default-features check | PASS | `workspace.md:134` |
| `cargo bench --bench p0_arena_intern` | PASS (zero-allocation assertions did not panic) | `workspace.md:147` |
| Kernel integrity | PASS, 135 checked, 0 changed, 0 added, 0 removed | `scorecard.md:637` |
| Leak audit | **FAIL**, 60 rows, 10 managed failures | `scorecard.md:638` |
| `fateman_zp` memory cap | PASS, 35.09 MB against 45 MB | `scorecard.md:641`; `memory/fateman_zp.time:10` |
| `maxres` threshold | PASS, 24 legs, 0 violations | `scorecard.md:639` |
| Overall | **FAIL** | `scorecard.md:1-3` |

**No library kernel was modified.** The workspace gate report records, verbatim:

```text
KERNEL_EDITS: none
```

(`benchmarks/compare/results-p5ab/workspace.md:207`). The scorecard's kernel-integrity row is `checked=135 changed=0 added=0 removed=0` (`scorecard.md:637`). I re-verified the manifest during this assembly: `sha256sum -c benchmarks/compare/results-p5ab/kernel-hashes-before.txt` printed 135 `OK` and 0 `FAILED` (exit 0), and `diff -q` between the before and current manifests exited 0 with no output. The measured `target/release/examples/cross_bench` binary is timestamped 2026-11-22 08:00:20, after the last hashed source mtime.

## Findings

| ID | Severity | Finding | Evidence | Verification status |
|---|---|---|---|---|
| F1 | **Critical** | `solve_poly_higher` `quartic_irreducible` returns two non-roots and two `nan` for `x^4+x^3-4x^2-4x+1`. | zym `n=4;r0=0.534334339661;r1=1.849973556594;r2=nan;r3=nan`; Symbolica, SymEngine and SymPy all return `-1.827090915285, -1.338261212718, 0.209056926535, 1.956295201468` (`verification.md:281-283`; parity `verification.md:56-58`; `scorecard.md:977-979`). | **Reproduced in an ad hoc replay (not filed under `results-p5ab*`).** The recorded binary printed the exact zym checksum with `--only-case solve_poly_higher --reps-scale 0.2 --tag assembler-quartic-check`; my residual check gives `p(0.534334339661) = -2.045312825124` and `p(1.849973556594) = -2.045312825117`, while the four reference values give residuals between `-7.6e-13` and `8.5e-12` and sum to `-1.0`. |
| F2 | **Critical** | `isolate_real_roots` (Sturm) leaks 19,347,081 `base_big` entries per 1,000 calls and +3,419,108 kB RSS, driving the audit process to a 6,957,284 kB peak. | `scorecard.md:568` (`base_big_delta=19347081`, `rss_delta=3419108`); zym-1t `:574`; `memory/audit_algebra_leak.time:10`; `flags.tsv:6,11`. | Artifact-confirmed: leak row and `.time` maximum re-read; the audit was not re-run during this assembly. |
| F3 | **High** | `factor_univariate_z` leaks 92,612 `base_big` entries per 1,000 calls and +16,284 kB RSS. | `scorecard.md:566`; zym-1t `:572`; `flags.tsv:5,10`. | Artifact-confirmed: leak row re-read; not re-run here. |
| F4 | **High** | `resultant` leaks 275,294 `base_big` entries per 1,000 calls and +44,244 kB RSS. | `scorecard.md:570`; zym-1t `:576`; `flags.tsv:7,12`. | Artifact-confirmed: leak row re-read; not re-run here. |
| F5 | **High** | `factor_expr` leaks 35,235 `base_big` entries per 1,000 calls and +2,708 kB RSS. | `scorecard.md:588`; zym-1t `:612`; `flags.tsv:4,9`. | Artifact-confirmed: leak row re-read; not re-run here. |
| F6 | **Medium** | `apart` leaks 2,232 `base_big` entries per 1,000 calls and +2,044 kB RSS. | `scorecard.md:578`; zym-1t `:602`; `flags.tsv:3,8`. | Artifact-confirmed: leak row re-read; not re-run here. |
| F7 | **High** | G03 `det_z` n=32 is recorded as a gate failure at 1.7191× FLINT against a ≤1.5× target, but the ratio is not measurement-stable: five isolated minima span 0.214098–0.446961 ms, while the recorded full-suite rows give 1.3892×. | `scorecard.md:107`; `scorecard.tsv` G03 row; `results-p5ab-isolated/zym.det_z.run{1..5}.jsonl` for the five minima; `results-p5ab/{zym,flint}.jsonl` for 0.173363 / 0.124792 ms. | Recorded fail, five minima and full-suite values re-read; no ad hoc figure is used in this finding. |
| F8 | **Medium** | Checksum verification is red at 85 mismatch legs across 56 of 181 groups, with 10 unverified groups; 82 of the 85 are formatting/schema/unclassified-key artifacts and 3 are the F1 quartic legs. | `verification.md:7,199-288`; `scorecard.md:632`; `flags.tsv` checksum rows; classification in §4 P2-2. | Counts re-read and confirmed; the 82/3 split follows §4 P2-2 and was not independently recomputed here. |
| F9 | **Medium** | Baseline provenance is inconsistent: the Phase 4.2 report, the Phase 4.2 filed records and the scorer's fallback yield different gate baselines; G07's 1.3507× flag becomes +1.78% like-for-like, and G04/G12 classifications also flip with the baseline source. | `flags.tsv:2`; `docs/compare/benchmark-2026-11-21-p42.md:13-36`; `score_p5ab.py:1494-1497`; §4 P2-3. | Artifact-confirmed from the flag and documents; no re-measurement was performed. |
| F10 | **Medium** | Coverage gaps: 10 unverified groups, 96 of 342 full-suite case rows without a Phase 4.2 baseline, gmpy2 absent from the isolated pass, and 75 zero-byte isolated JSONL files. | `scorecard.tsv` META rows (`checksum_unverified_groups`, `cases_new_without_baseline`, `isolated_records_gmpy2`); `flags.tsv` checksum-unverified rows; my `find` counts: 0 `gmpy2.*` files and 75 zero-byte `*.jsonl` under `results-p5ab-isolated/`. | Counts re-read or re-run with `find`; no further measurement. |
| F11 | **Medium** | End/start drift is 1.1792 (17.92% slower), above the 1.15× regression band, and the absolute gates are not drift-normalized; the brief's `-1/-1/-1` drift values are contradicted by the four recorded probes. | `drift.tsv:1-4`; `score_p5ab.py:78-79`; §1.5 and §3.5. | Drift rows re-read; the ratio was recomputed here as 3.472220/2.944538 = 1.179207. |
| F12 | **Low** | `cargo fmt --all --check` fails (exit 1) with 13 diffs, all in `examples/cross_bench.rs`, so the overall workspace gate is FAIL. | `workspace.md:82`; `scorecard.md:646`; §4 P2-8 lists the diff locations. | Recorded fail re-read; `cargo fmt` was not re-run during this assembly. |

## What this audit did not cover

- **Phase 5A cross-library.** No record under `results-p5ab/` is tagged as a Phase 5A cross-library leg; 5A is the p0 hot-path A/B (`docs/phase5a-hotpath-ab.md:1-6`). The cross-library comparison in §2 is therefore 5B only.
- **gmpy2.** gmpy2 has no isolated leg at all (`isolated_records_gmpy2 = 0`; zero `gmpy2.*` files under `results-p5ab-isolated/`) and is absent from the seven-tag parity run. Its 34 full-suite 5B records are all skips, so in isolated mode its "skip" is indistinguishable from a missing measurement.
- **Unverified groups.** Ten full-suite groups have a reference value but no zym record and are excluded from agreement claims: `ac_replace_sum {}`, `rules_cancel {}`, `solve_univar {}`, `simplify_nontrig_fastskip {}`, `trig_identities_batch {}`, `trig_morrie {}`, `trig_nested {}`, `fateman_zp` at d=8 and d=12, and `jit_eval_large_dag` eval at 65,536 points (`flags.tsv`; `verification.md:429-440`).
- **API-absent families and single-reference rows.** There are 135 full-suite and 430 isolated skip records (`scorecard.tsv` META). FLINT, SymEngine, NumPy and Symbolica skip entire families where the corresponding API is absent, so `solve_inequality` and `rules_refine` have only SymPy as a reference and their ratios are single-library comparisons, not rankings. FLINT backs SymPy's `factor_fp` leg, so that comparison is not independent.
- **No Phase 4.2 baseline for new cases.** 96 of 342 full-suite CASE rows and 68 isolated zym/zym-1t case/params entries (the 34 Phase 5B groups × 2 tags) have no Phase 4.2 baseline; those 68 are omitted from MCASE, and all 74 MCASE rows have a baseline. No regression claim is made for the 14 Phase 5B cases.
- **Memory coverage.** `results-p42/` contains zero `.time` files and the Phase 4.2 report has no memory section, so there is no earlier peak-RSS baseline. The six memory runs use `--reps-scale 0.2`; the 46 memory JSONL checksums are explicitly not cross-verified. The leak audit is a 1,000-call loop, not a long-running soak.
- **Parity provenance.** The parity directory has only seven JSONLs and `verification.md`; the brief's "abandoned after three rounds" has no round log, so the round count could not be corroborated. The parity gate is correctness-only because it runs `--reps-scale 0.1`.
- **Root-cause depth.** The audit localized the quartic failure to the `ferrari_roots`/numeric-extraction path but did not bisect formula versus evaluator, and did not implement or re-measure any fix. The five leak findings are diagnosed as `base_big` usage; the P0/P1/P2 items in §4 are proposals, not verified repairs.
- **Metadata and drift granularity.** `threads_zym` is recorded as "host default (count not recorded)", `logical_cores` is "missing" in the scorecard, and the physical core count is not recorded in the scorecard metadata. FLINT, SymPy, NumPy and gmpy2 versions are missing. The absolute gates have no per-gate drift normalization; one drift series covers the whole campaign.
- **Formatting.** `cargo fmt --all --check` remains failing and was not fixed here.

---

## 1. Phase 1–4.2 Full Regression Scorecard

Scope: the 18 Phase 4.2 gates, then every Phase 2–4.2 family that is re-run in the Phase 5 full suite. All values below are read from the run artifacts named in each caption; nothing is carried over from an earlier report. Two measurement modes are used: **full suite** (canonical `cross_bench`, one process, `results-p5ab/*.jsonl`) and **isolated** (one case family per fresh process, five runs, best-of-five, `results-p5ab-isolated/*.run{1..5}.jsonl`). The overall run verdict is **FAIL** (`benchmarks/compare/results-p5ab/scorecard.md:1`).

### 1.1 Evidence base

| Check | Result | Source |
|---|---|---|
| Phase 4.2 gates | 17 pass / 1 fail / 0 missing | `results-p5ab/scorecard.md:3` |
| Full-suite checksums | 776 records, 181 groups, 85 mismatch legs, 10 unverified groups | `results-p5ab/verification.md:7` |
| Isolated checksums | 2055 records, 72 groups, 32 mismatches, 1 unverified | `results-p5ab/scorecard.md:633` |
| Phase 5A/5B parity subset | 238 records, 34 groups, 3 mismatches, 0 unverified; run abandoned after 3 rounds (per run brief — the parity artifacts record only the final SUMMARY) | `results-p5ab-parity/verification.md:7` |
| Leak audit | 60 rows, 10 managed failures (`base_big_delta != 0`) | `results-p5ab/scorecard.md:638` |
| Kernel integrity | 135 files hashed, 0 changed/added/removed | `results-p5ab/scorecard.md:637` |
| Tests / check (release) | `cargo test --workspace --release` PASS; `cargo check --workspace --all-targets` PASS, 0 warnings | `results-p5ab/scorecard.md:644-645` |
| Formatting | `cargo fmt --all --check` **FAIL** (exit 1) | `results-p5ab/workspace.md:82` |
| wasm32 no-default-features; `p0_arena_intern` bench | PASS; PASS (zero-allocation assertions did not panic) | `results-p5ab/scorecard.md:647-648` |
| Memory | `fateman_zp` 35.09 MiB vs 45 MiB limit PASS; `audit_algebra_leak` 6794.22 MiB peak (no limit set) | `results-p5ab/scorecard.md:554,559` |
| Timing regressions, full suite | 0 cases flagged; max CASE ratio 0.8792 | `results-p5ab/scorecard.md:17-18` |

The 85 checksum mismatch legs are not 85 distinct defects. They are dominated by exact-text differences that are not numerical — decimal-exponent formatting (`2.414667578355e0` vs `2.414667578355e+00`), reference keys a backend does not publish (`ops`/`terms` = `na`), and JIT backend-field presence (`inputs`/`outputs`/`backend`). The substantive exception is `solve_poly_higher {"variant":"quartic_irreducible"}`: zym reports `0.534334, 1.849974, nan, nan` against a four-real-root reference set, on all three comparison legs (symbolica/symengine/sympy) — the same case that produces all 3 parity mismatches (`results-p5ab/scorecard.md:768-770`; `results-p5ab-parity/verification.md:50`). The 10 unverified groups are groups with no zym record at all (backend-only legs).

### 1.2 Phase 4.2 gate scorecard (18 gates)

**Sources.** *Current* = minimum `min_ms` over the five fresh-process isolated runs in `results-p5ab-isolated/*.run{1..5}.jsonl`, divided by the minimum over the five isolated runs of the named reference tag (same directory); this is the same construction as `results-p5ab/scorecard.md:103-122`. *P4.2 baseline ms* = the single record per case in `results-p42-isolated/{zym,zym-1t}.jsonl` (those files hold one record per case, not a five-run best — `scorecard.md:1017`). *P4.2 baseline ratio* = that ms ÷ the P4.2 full-suite reference `min_ms` from `results-p42/<ref>.jsonl`, because `results-p42-isolated/` contains no reference legs (only `zym.jsonl`, `zym-1t.jsonl`); this reproduces the scorer's fallback `score_p5ab.py:1491-1497`. Targets are `score_p5ab.py:120-162`, carried from `docs/compare/benchmark-2026-11-21-p42.md:15-34`. "Change" = current ratio ÷ P4.2 ratio − 1 for ratio gates, current ms ÷ P4.2 ms − 1 for absolute gates; **positive is worse**.

| Gate | Case / params | Target | P4.2 baseline: zym ms; ratio | Current: zym ms; ratio | Change vs P4.2 | Status | Verdict |
|---|---|---|---|---|---|---|---|
| G01 | `det_z {"n":8}` | ≤2× FLINT | 0.004598; 1.4342 | 0.002365; 1.5841 | ratio +10.5% | pass | Pass; 21% inside target |
| G02 | `det_z {"n":16}` | ≤2× FLINT | 0.080771; 1.7019 | 0.040355; 1.6638 | ratio −2.2% | pass | Pass; 17% inside target |
| G03 | `det_z {"n":32}` | ≤1.5× FLINT | 0.395978; 1.6418 | 0.214098; 1.7191 | ratio +4.7% | **fail** | **FAIL; 14.6% over target — only failing gate** |
| G04 | `det_z {"n":48}` | ≤1.5× FLINT | 1.058394; 1.1368 | 0.469664; 1.0400 | ratio −8.5% | pass | Pass on file baseline; +16.9% vs published 0.89 (see note) |
| G05 | `solve_q {"n":8,"rhs_cols":1}` | ≤1.2× FLINT | 0.010740; 1.1380 | 0.005390; 1.0891 | ratio −4.3% | pass | Pass; 9% inside target |
| G06 | `fateman_z {"d":8,"in_terms":495}` | ≤1.5× FLINT | 0.254063; 1.1334 | 0.140542; 1.2217 | ratio +7.8% | pass | Pass; 19% inside target |
| G07 | `fateman_z {"d":10,"in_terms":1001}` | ≤1.5× FLINT | 0.641394; 0.7516 | 0.425631; 1.0152 | ratio +35.1% | pass | Pass; only gate past the 15% band on the file baseline, still 32% inside target |
| G08 | `rules_expand {"d":8,"vars":4}` | ≤1.3× SymEngine | 0.123059; 0.9065 | 0.059691; 0.8967 | ratio −1.1% | pass | Pass; 31% inside target |
| G09 | `rules_expand {"d":12,"vars":4}` | ≤1.3× SymEngine | 0.355972; 1.0534 | 0.164796; 0.9642 | ratio −8.5% | pass | Pass; 26% inside target |
| G10 | `diff_nested {"order":2,"var":"x"}` | ≤1.5× Symbolica | 0.018133; 1.0016 | 0.008887; 0.9878 | ratio −1.4% | pass | Pass; 34% inside target |
| G11 | `diff_nested {"order":1,"var":"x"}` | ≤0.0045 ms (abs) | 0.005059; — | 0.002695; — | ms −46.7% | pass | Pass; 2.695 µs vs 4.5 µs (40% inside) |
| G12 | `jit_eval_medium {"n_pts":65536,"phase":"eval","tier":"cpu"}` | ≤1.0 ms (abs) | 1.145953; 0.2099 | 0.325837; 0.1244 | ms −71.6% | pass | Pass; 0.326 ms (67% inside); ratio is context only |
| G13 | `jit_eval_medium {"n_pts":1000000,"phase":"eval","tier":"cpu"}` | ≤6.5 ms (abs) | 9.428766; 0.0823 | 4.585479; 0.0742 | ms −51.4% | pass | Pass; 4.585 ms (29% inside) |
| G14 | `jit_eval_medium {"n_pts":65536,"phase":"eval","tier":"cpu"}` | ≤3.8 ms (abs) | 5.511476; 1.0093 | 2.781034; 1.0622 | ms −49.5% | pass | Pass; 2.781 ms (27% inside) |
| G15 | `jit_eval_large_dag {"n_pts":65536,"phase":"eval","tier":"cpu"}` | ≤8 ms (abs) | 8.179803; 0.9025 | 4.124593; 0.9995 | ms −49.6% | pass | Pass; 4.125 ms (48% inside) |
| G16 | `univar_mul_z {"len":500}` | ≤1.3× FLINT | 0.034724; 1.2170 | 0.017433; 1.2084 | ratio −0.7% | pass | Pass; tightest margin (7% inside) |
| G17 | `univar_mul_z {"len":2000}` | ≤1.3× FLINT | 0.141354; 0.8648 | 0.071122; 0.8577 | ratio −0.8% | pass | Pass; 34% inside target |
| G18 | `bigint_mul {"bits":131072}` | ≤1.5× FLINT | 0.469013; 1.1913 | 0.226321; 1.2124 | ratio +1.8% | pass | Pass; 19% inside target |

**Baseline provenance note.** The P4.2 file record is a single run; the Phase 4.2 report publishes a best-of-five for the same gates (`docs/compare/benchmark-2026-11-21-p42.md:15-34`). The two agree within a few percent for G01, G02, G05, G06, G08–G10 and G16–G18, but diverge where the file record is visibly throttled or otherwise different: G11 (`diff_nested` order-1) is 2.69 µs published vs 5.059 µs in the file — above the 4.5 µs target and consistent with the P4.2 report's 5.17 µs throttled figure (`:136`); det_z n=32 (0.336 → 0.395978 ms), det_z n=48 (0.830 → 1.058394 ms) and fateman_z d=10 (0.550 → 0.641394 ms) are throttled; and the four JIT gates diverge from ~2× to 4.4× (G12 is 3.5–4.4×: 0.26–0.33 → 1.145953 ms; G13 4.295 → 9.428766 ms; G14 2.771 → 5.511476 ms; G15 4.219 → 8.179803 ms). For G03/G04/G07 that changes the regression classification:

| Gate | P4.2 published (ms; ratio) | P4.2 file record (ms; ratio) | Current (ms; ratio) | Change vs published | Change vs file |
|---|---|---|---|---|---|
| G03 `det_z n=32` | 0.336; 1.39 | 0.395978; 1.6418 | 0.214098; 1.7191 | ratio +23.7% | ratio +4.7% |
| G04 `det_z n=48` | 0.830; 0.89 | 1.058394; 1.1368 | 0.469664; 1.0400 | ratio +16.9% | ratio −8.5% |
| G07 `fateman_z d=10` | 0.550; 0.64 | 0.641394; 0.7516 | 0.425631; 1.0152 | ratio +58.6% | ratio +35.1% |

The reference side is the same number in both baselines (P4.2 FLINT = 241.189 / 930.992 / 853.368 µs in `results-p42/flint.jsonl`, matching the report's 241 / 931 / 853 µs), so the divergence is entirely the zym baseline record. The JIT file-vs-published gap changes no pass/fail status (all four are absolute gates and pass either way).

### 1.3 Full-suite families vs Phase 4.2

**Sources.** Current = full-suite `min_ms` in `results-p5ab/{zym,zym-1t}.jsonl`; baseline = full-suite `min_ms` for the same tag, case and params in `results-p42/{zym,zym-1t}.jsonl` (like-with-like, as in `scorecard.md:5`). 96 of the 342 CASE rows (16 of 52 case names) have no P4.2 baseline; the other 246 do. Ratios above 1.15× would be bold — **none is**: the maximum over all 246 rows is 0.8792 (`jit_eval_large_dag {"phase":"compile","variant":"nocpe"}`, zym-1t), and over the 74 isolated rows also present in `results-p42-isolated/` the maximum is 0.7741 (`jit_eval_medium` 65k GPU, zym).

| Family | Case names | Rows with P4.2 baseline | Median ratio | Worst case (ratio) | >1.15× | What the family covers |
|---|---|---:|---:|---|---:|---|
| core/BigInt | 4 | 24/24 | 0.493 | `bigint_mul` bits=1024 (0.5366) | 0 | BigInt multiply/gcd on malachite-nz through `Coeff8::BigVal`, canonical Add construction, cached `NodeMeta` reads |
| polynomials | 17 | 46/96 | 0.510 | `sparse_mul_zp` terms=1000 (0.6842) | 0 | Dense/sparse univariate and multivariate products (array/NTT/KS router), gcd, squarefree and factorisation over Z, F_p and Z[x,y,z], discriminants, resultants, real-root isolation, numeric roots |
| linear algebra/MNA | 10 | 66/66 | 0.498 | `solve_q_multi` n=32 (0.6068) | 0 | Exact determinants over Z and F_p, inverses, rational solves single/multi-RHS, rank/RREF/nullspace, Jacobians, sparse symbolic MNA ladder |
| rules/JIT | 17 | 100/134 | 0.492 | `jit_eval_large_dag` compile/nocpe (0.8792) | 0 | Rewrite rules (expand/cancel/collect/apart/together/factor/refine), trig simplification, differentiation, arena-leak audits, FlatProgram compile and batch eval, Bode/MNA end-to-end |
| solver | 4 | 10/22 | 0.513 | `solve_univar` eq=factored5 (0.8400) | 0 | Univariate equation solving, higher-degree closed forms, inequalities, two-component linear systems |
| **Total** | **52** | **246/342** | **0.500** | `jit_eval_large_dag` (0.8792) | **0** | — |

Case-level detail (worst variant across both tags; `n/a` = no P4.2 baseline; "Measures" paraphrases the per-case `note` in `results-p5ab/zym.jsonl`):

| Family | Case | Worst ratio (cur/P4.2) | Worst variant (tag) | Measures |
|---|---|---|---:|---|
| **core/BigInt** | `bigint_mul` | 0.5366 | bits=1024 (zym) | BigInt multiply, 1k/16k/131k bits, malachite-nz via `Coeff8::BigVal` |
| | `bigint_gcd` | 0.5178 | bits=1024 (zym) | BigInt gcd, 1k/16k/65k bits |
| | `expr_build_sum` | 0.5052 | terms=8192 (zym-1t) | Build one canonical Add over prebuilt term ids |
| | `expr_count_ops` | 0.3333 | terms=256 (zym-1t) | Read cached `NodeMeta` `n_ops` |
| **polynomials** | `univar_mul_z` | 0.5095 | len=100 (zym-1t) | Exact Coeff8 univariate multiply, len 100/500/2000 |
| | `univar_mul_zp` | 0.5289 | len=65536,p=998244353 (zym) | F_p univariate multiply through the array/NTT/Johnson router |
| | `ntt_conv` | 0.5164 | len=8192,p=998244353 (zym) | Radix-2 Stockham NTT convolution, len 1k/8k/65k |
| | `sparse_mul_zp` | 0.6842 | terms=1000,vars=3 (zym) | Sparse 3-variable F_p product, heap/threaded route |
| | `fateman_z` | 0.5928 | d=12,in_terms=1820 (zym) | Fateman f·(f+1) over Z, Coeff8 exact, d=8..14 |
| | `fateman_zp` | 0.5220 | d=20,in_terms=10626 (zym) | Fateman f·(f+1) over F_p, f=(1+x+y+z+t)^d |
| | `gcd_z` | 0.5339 | vars=3,size=medium (zym) | gcd(G·P, G·Q) over Q |
| | `gcd_zp` | 0.5337 | p=998244353,size=small (zym) | Same GCD over F_p |
| | `squarefree_z` | 0.5618 | vars=2,repeat=2 (zym) | Squarefree decomposition of 2(x+y)²(y+1) |
| | `factor_z` | n/a | — | Z factorisation of x^24−1 plus cyclotomic, non-monic and Swinnerton–Dyer fixtures |
| | `factor_fp` | n/a | — | Dense F_p factorisation (squarefree → DDF → Cantor–Zassenhaus), deg 20/40 at two primes |
| | `factor_mpoly` | n/a | — | Multivariate Z[x,y,z] factorisation |
| | `discriminant_z` | n/a | — | disc(a) = (−1)^(n(n−1)/2)·res(a,a′)/lc(a), deg 6/8 |
| | `resultant_z` | n/a | — | Eliminate x from a bivariate deg-5 pair and a univariate deg-8 pair |
| | `isolate_real_roots` | n/a | — | Sturm isolation (timed; interval refinement to 2^−24 untimed) |
| | `numerical_roots` | n/a | — | Aberth–Ehrlich roots, deg 10/20; `maxres` = max abs(p(root)) |
| | `audit_algebra_leak` | n/a | — | Arena/BigArena/RSS deltas over 1000 varying algebra calls |
| **linear algebra/MNA** | `det_z` | 0.5867 | n=128 (zym) | Exact integer determinant, n=8..128 |
| | `det_zp` | 0.5259 | n=512 (zym) | Single-prime LU determinant (SIMD for n≥128), n=64..1024 |
| | `inv_z` | 0.5162 | n=16 (zym-1t) | Exact inverse A·X = den·I, n=16/32 |
| | `solve_q` | 0.5026 | n=64,rhs_cols=1 (zym-1t) | Exact rational solve plus certificate, n=8..64 |
| | `solve_q_multi` | 0.6068 | n=32,rhs_cols=32 (zym-1t) | Exact rational multi-RHS solve (multi-mod path) |
| | `rank_z` | 0.5039 | rows=32,cols=48 (zym-1t) | Exact rank (fraction-free below min<25, RREF above) |
| | `nullspace_z` | 0.5054 | rows=32,cols=48 (zym-1t) | Exact integer nullspace basis |
| | `rref_z` | 0.5020 | rows=32,cols=48 (zym-1t) | Exact RREF returning den and rank |
| | `jacobian_5var` | 0.5478 | vars=5,entries=25 (zym) | Full 5×5 Jacobian, 25 entries |
| | `mna_ladder` | 0.5308 | nodes=50 (zym-1t) | Sparse symbolic MNA ladder, 20–200 nodes |
| **rules/JIT** | `ac_replace_sum` | 0.6833 | terms=1000,hits=0,rule=pow (zym) | AC pattern replace c·sin a·cos b + c·cos a·sin b → c·sin(a+b) |
| | `rules_apart` | n/a | — | Partial fractions of (2x²+3x+4)/((x−1)²(x²+1)) |
| | `rules_cancel` | 0.4317 | vars=3,deg=6 (zym) | cancel((P·G)/(Q·G)) → P/Q |
| | `rules_collect` | n/a | — | Collect a 50-term sum over x^(i mod 4) y^(i mod 3) z^(i mod 5) |
| | `rules_expand` | 0.5377 | d=12,vars=4 (zym-1t) | (1+x+y+z)^d, d=8/12 |
| | `rules_factor_expr` | n/a | — | Expression-level factor of x^12−1 (6 cyclotomic factors) |
| | `rules_refine` | n/a | — | refine sqrt(x²)+abs(y)+log(exp(z)) under sign assumptions |
| | `rules_together` | n/a | — | Combine four rational terms into one fraction |
| | `simplify_nontrig_fastskip` | 0.6508 | terms=500,func=fu (zym-1t) | 500-term non-trig simplify through the `FeatFlags` fast skip |
| | `trig_identities_batch` | 0.4893 | n=10,func=fu (zym-1t) | 10 Fu/trigsimp identities in one timed batch |
| | `trig_morrie` | 0.5212 | func=trigsimp (zym) | Morrie's product cos x·cos 2x·cos 4x·cos 8x |
| | `trig_nested` | 0.5195 | func=simplify (zym) | (sin²+cos²)³ + cos(x+y) + sin 2x/(2 cos x) |
| | `audit_rules_leak` | 0.6139 | calls=1000,managed=true,op=diff (zym-1t) | Arena-node/BigArena/RSS deltas over 1000 rewrite calls (16 of 24 rows have a P4.2 baseline) |
| | `jit_bode_50stage` | 0.6085 | phase=end2end,n_freq=100000 (zym) | 50-stage Bode: compile, symbolic MNA solve, sweep, end-to-end |
| | `jit_eval_large_dag` | **0.8792** | phase=compile,variant=nocpe (zym-1t) | Large-DAG FlatProgram compile variants (default/nocpe/noreuse/scalar) and 65k-point eval (CPU/GPU) |
| | `jit_eval_medium` | 0.7018 | n_pts=1000000,tier=gpu-f32 (zym-1t) | FlatProgram compile and batch eval at 1k/65k/1M points (CPU/GPU) |
| | `diff_nested` | 0.5399 | order=2,var=x (zym-1t) | Differentiate exp(sin(xy)+log(1+x²+z²))/sqrt(1+cos(yz)²) |
| **solver** | `solve_univar` | 0.8400 | eq=factored5 (zym-1t) | Univariate solve: quadratic, factored quintic, exp/log equation |
| | `solve_poly_higher` | n/a | — | Closed-form cubic/quartic roots (Cardano; irreducible quartic) |
| | `solve_inequality` | n/a | — | x²<4 and product/quintic inequalities, boundaries from the returned interval |
| | `solve_lin_sys_16` | 0.5744 | vars=16,regime=large (zym-1t) | Two disconnected 8×8 components, 16 vars |

### 1.4 Regressions and failures since Phase 4.2

**Gates that now fail their target: one — G03.** `det_z {"n":32}` measures 1.7191× FLINT against a ≤1.5× target, 14.6% over (current 0.214098 ms vs FLINT 0.124542 ms, best-of-five isolated). All 17 other gates pass; the narrowest margins are G16 (7% inside) and G05 (9% inside). This is the sole contributor to the `gates_fail = 1` / overall FAIL verdict at `scorecard.md:13-23`.

**Gates that regressed since Phase 4.2: three by ratio, none by absolute time.** On the scorecard's own baseline (p42 isolated-record zym ÷ p42 full-suite reference) only **G07** exceeds the 15% band: `fateman_z d=10` moves from 0.7516× to 1.0152× (+35.1%), still 32% inside its 1.5× target. Against the Phase 4.2 *published* best-of-five ratios (`docs/compare/benchmark-2026-11-21-p42.md:19-23`) two more cross it: **G03** (1.39 → 1.7191, +23.7%) and **G04** (0.89 → 1.0400, +16.9%). In all three the shift is relative, not absolute: zym's own time fell 22.6% (G07: 550 → 425.6 µs), 36.3% (G03: 336 → 214.1 µs) and 43.4% (G04: 830 → 469.7 µs) versus the published P4.2 values, while FLINT's fell 48–52% (G07 853 → 419.3, G03 241 → 124.5, G04 931 → 451.6 µs). G03 is therefore both a regression of the gate metric and a target miss; G04 is a regression of the gate metric only under the published baseline and passes under the file baseline; G07 is a regression under both but still passes. Two further gates moved in the worse direction inside the 15% band: G01 (+10.5%) and G06 (+7.8%); G18 (+1.8%) and G14 (+5.2%) are flat by that standard. No gate name in this paragraph other than G03 fails today.

**Full-suite families: no case regressed.** 0 of the 246 baseline-bearing full-suite rows exceed 1.15×, and 0 of the 342 rows are flagged (`cases_flagged = 0`, `scorecard.md:17`); the isolated MCASE set is likewise clean (0/74 above 1.15×). The highest ratios are 0.8792 (`jit_eval_large_dag` compile/nocpe, zym-1t) and 0.8400 (`solve_univar` factored5, zym-1t). The 96 Phase 5 rows without a P4.2 baseline cannot be ratio-scored and are reported only as present (`cases_without_current = 0`).

**Other hard failures in the same verdict** (outside the 18 gates, but part of this scorecard's FAIL): full-suite checksum verification (85 legs, 10 unverified), the leak audit (10 managed failures, e.g. `isolate_real_roots` `base_big_delta = 19,347,081` with a 3.42 GB RSS delta), and `cargo fmt --all --check` (`scorecard.md:632,638,646`). Kernel integrity is clean: 135 files, 0 edits.

### 1.5 Drift caveat

The run brief records the drift probes as unavailable, with `start = mid = end = −1 ms`. The run's own `benchmarks/compare/results-p5ab/drift.tsv` nonetheless carries four measured samples: probe 2.959606, start 2.944538, mid 2.983300, end 3.472220 ms — **end/start = 1.1792**, above the 1.15 threshold (`scorecard.md:19,99`). Under the measured series the host was ~18% slower at the end of the collection than at the start; under the −1 sentinel the drift is unmeasured rather than absent. Either reading has the same consequence: **absolute current-vs-P4.2 ratios in this run are confounded** and must not be read as kernel improvements. The confounding is visible in the data — the 246 full-suite ratios cluster at a median of 0.500 with p10–p90 of 0.416–0.562 across families as unrelated as BigInt, MNA and trig, and the P4.2 records for the JIT gates sit ~2× above the same report's unthrottled measurements. A uniform ~2× across independent kernels is a session-level scale factor, not 246 separate wins. Additionally, each current value is a best-of-five while each P4.2 file baseline is a single record, which biases every "change" column downward. **The trustworthy signals are the same-session ratios: zym against the reference measured in the same isolated window (the gate "ratio" column), and zym against zym within one process.** Those are what G03's failure, G07's regression flag and the no-case-above-1.15× conclusion rest on; the ms and ratio deltas against Phase 4.2 are reported for provenance, not as speedup claims.

## 2. Phase 5A and 5B Cross-Library Comparison

**Scope.** The 5B catalog contributes 14 cases in 34 `(case, params)` groups: `factor_fp` (4), `factor_z` (4), `factor_mpoly` (2), `resultant_z` (2), `discriminant_z` (2), `isolate_real_roots` (3), `numerical_roots` (2), `solve_poly_higher` (3), `solve_inequality` (3), `rules_factor_expr` (2), `rules_apart` (2), `rules_collect` (1), `rules_together` (1), `rules_refine` (3). The "Phase 5A" half of the section title has no cross-library records in this results directory: 5A is the p0 hot-path A/B (`docs/phase5a-hotpath-ab.md:1-6`), and nothing under `results-p5ab/` is tagged as a 5A cross-library leg. Everything below is therefore 5B.

**How the numbers were taken.** Each timing cell is the minimum `min_ms` over the five fresh-process files `results-p5ab-isolated/<lib>.<case>.run1.jsonl` … `.run5.jsonl` (the scorecard's stated isolation rule, `scorecard.md:5`; Phase 4.2 called the isolated mode "the fair kernel measure", `docs/compare/benchmark-2026-11-21-p42.md:9`). Ratios are the 16t cell divided by the smallest reference cell in the same row; the winning library is named. The `16t` header is the run's tag name, not a measured thread count: the scorecard records `threads_zym: host default (count not recorded)` and `threads_zym-1t: 1 (tag contract: RAYON_NUM_THREADS=1)` (`scorecard.md:93-95`); the host is documented in the Phase 4.2 report as 16 logical / 8 physical cores. Reference versions are recorded only for Symbolica 3.0.2 and SymEngine 0.15.0; `reference_versions_missing = flint, sympy, numpy, gmpy2` (`scorecard.md:30-35`), so the FLINT/SymPy/NumPy/gmpy2 versions used for these legs are not attested by this run.

**Evidence base.** Full suite: 776 records / 181 groups, of which these 34 groups are 272 records (34 × 8 legs, 118 skip records). Isolated: 1,190 records for these groups (34 × 7 legs × 5 runs; 770 checksum-bearing, 420 skip records), because gmpy2 has no isolated leg at all. Parity: 238 records / 34 groups (34 × 7; gmpy2 absent), a reduced-reps (`--reps-scale 0.1`) one-process-per-tag check (`benchmarks/compare/run_p5ab_parity.sh:1-8`), not a timing source.

**Verification basis.** `verify_p5ab.py` takes the `zym` record as the baseline and compares every other leg's ordered `key=value` checksum to it (`verify_p5ab.py:6-7`). Integer keys and `sig`/`evals` are exact; `m0..` has absolute tolerance 1e-6, `r0..` 1e-12, and `v*`/`sre`/`sim`/`sabs`/`sabsim` 1e-9; `terms`, `nodes`, `ngroups`, `n_terms` and `maxres` are informational and never gated as equality (`verify_p5ab.py:51, 85-87`). `maxres` is additionally checked against a calibrated per-leg bound (`scorecard.md:639`). A "verified" checksum below means the group has a non-skipped zym record and at least one non-skipped reference record and is absent from the Unverified-groups table; it does not mean the values are independently oracle-checked.

**Baseline and host caveats.** None of the 34 variants has a Phase 4.2 baseline: all 68 `CASE` rows for zym and zym-1t carry `baseline_ms = n/a` in `scorecard.tsv`, and `results-p42/zym.jsonl` contains none of the 14 cases. This section therefore makes no regression claim. The campaign verdict is FAIL on G03 (`det_z` n=32, 1.7191× vs ≤1.5×; `scorecard.md:107`), which is outside 5B; `cargo test` and `cargo check` pass, `cargo fmt --all --check` fails (`workspace.md:82`, `scorecard.md:646`), and kernel hashes show zero edits (`scorecard.md:637`). Host drift: `drift.tsv:2-4` records start 2.944538 ms, mid 2.983300 ms, end 3.472220 ms (end/start 1.1792; below the 1.5 flag threshold, `scorecard.md:634, 1023`). The brief supplied `start=-1, mid=-1, end=-1` for the drift probes; those values contradict `drift.tsv` and `scorecard.md:96-99`, so I report the file values and treat the `-1`s as unusable placeholders.

**Table construction note.** Times are ms, rounded to five significant digits from the six-decimal JSONL; ratios are computed from unrounded values. `skip` means the library emitted a skip record in both directories (see §2.5), not that a measurement was lost. Full-suite zym times differ from the isolated values used here by more than 15% in only two rows: `isolate_real_roots` wilkinson_8 (0.607410 full vs 0.810358 isolated) and `discriminant_z` deg6 (0.069299 vs 0.056786) (`scorecard.md:182-183, 196-198`).

### 2.1 Table 5B-1 — factorization (`factor_fp`, `factor_z`, `factor_mpoly`)

| case | variant | zym 16t | zym 1t | flint | sympy | symengine | numpy | symbolica | 16t ÷ best ref | checksum |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| `factor_fp` | deg20 (p=65537) | 0.28695 | 0.27985 | 0.039063 | 0.053810 | skip | skip | 0.17008 | 7.35× (flint) | verified · `n_factors,sig,fx7` · 3 refs |
| `factor_fp` | deg40 (p=65537) | 1.8741 | 1.8689 | 0.13088 | 0.15677 | skip | skip | 0.85074 | 14.3× (flint) | verified · `n_factors,sig,fx7` · 3 refs |
| `factor_fp` | deg20 (p=998244353) | 0.52570 | 0.52366 | 0.10835 | 0.13410 | skip | skip | 0.68968 | 4.85× (flint) | verified · `n_factors,sig,fx7` · 3 refs |
| `factor_fp` | deg40 (p=998244353) | 1.6243 | 1.6140 | 0.24496 | 0.28586 | skip | skip | 1.3593 | 6.63× (flint) | verified · `n_factors,sig,fx7` · 3 refs |
| `factor_z` | cyclotomic_24 | 1.2299 | 1.2298 | 0.32377 | 0.35642 | skip | skip | 0.16036 | 7.67× (symbolica) | verified · `unit,n_factors,sig,evals` · 3 refs |
| `factor_z` | non_monic_prod | 0.21054 | 0.21387 | 0.028393 | 0.037831 | skip | skip | 0.023213 | 9.07× (symbolica) | verified · `unit,n_factors,sig,evals` · 3 refs |
| `factor_z` | swinnerton_dyer_s3 | 0.20293 | 0.21075 | 0.050063 | 0.055914 | skip | skip | 0.037670 | 5.39× (symbolica) | verified · `unit,n_factors,sig,evals` · 3 refs |
| `factor_z` | swinnerton_dyer_s4 | 1.8328 | 1.8204 | 0.19480 | 0.20507 | skip | skip | 0.30694 | 9.41× (flint) | verified · `unit,n_factors,sig,evals` · 3 refs |
| `factor_mpoly` | bivar_deg6 | 0.13840 | 0.12972 | 0.058950 | 1.0559 | skip | skip | 0.036388 | 3.80× (symbolica) | verified · `unit,n_factors,sig,evals` · 3 refs |
| `factor_mpoly` | trivar_lcc | 0.18245 | 0.17131 | 0.044954 | 1.4075 | skip | skip | 0.018574 | 9.82× (symbolica) | verified · `unit,n_factors,sig,evals` · 3 refs |

Observation: 5B-1 is a FLINT/Symbolica story. FLINT wins all four `factor_fp` rows and `swinnerton_dyer_s4`; Symbolica wins the remaining five. zym is 3.80× (smallest gap) to 14.3× (largest) the best reference. Against SymPy, zym is 7.6×/7.7× faster on the two `factor_mpoly` cases, but SymPy's `factor_fp` leg is explicitly `Poly.factor_list(modulus=p), GF(p) DUP_Flint` (record note in `results-p5ab/sympy.jsonl`), i.e. FLINT underneath, so it is not an independent GF(p) implementation. All ten groups' checksum strings are byte-identical across every participating leg (no differences at all in `results-p5ab/*.jsonl`).

### 2.2 Table 5B-2 — resultant and discriminant (`resultant_z`, `discriminant_z`)

| case | variant | zym 16t | zym 1t | flint | sympy | symengine | numpy | symbolica | 16t ÷ best ref | checksum |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| `resultant_z` | bivar_deg5 | 0.32850 | 0.32917 | 0.027501 | 1.7600 | skip | skip | 0.018114 | 18.1× (symbolica) | verified · `deg,bits,eval5,n_terms` · 3 refs |
| `resultant_z` | univar_deg8 | 0.14053 | 0.13510 | 0.0011920 | 0.049261 | skip | skip | 0.0015930 | 118× (flint) | verified · `sign,bits,modp,res` · 3 refs |
| `discriminant_z` | deg6 | 0.056786 | 0.057547 | 0.00071200 | 0.020428 | skip | skip | 0.00060100 | 94.5× (symbolica) | verified · `sign,bits,modp,disc` · 3 refs |
| `discriminant_z` | deg8 | 0.10685 | 0.10982 | 0.00098200 | 0.026629 | skip | skip | 0.00096200 | 111× (symbolica) | verified · `sign,bits,modp,disc` · 3 refs |

Observation: this is the widest gap of the four suites — every row is 18–118× the best reference. The single largest is `resultant_z` univar_deg8: zym 140.53 µs vs FLINT 1.192 µs (118×) and Symbolica 1.593 µs (88.2×). `bivar_deg5` is 328.50 µs vs Symbolica 18.114 µs (18.1×) and FLINT 27.501 µs (11.9×), although zym is 5.36× faster than SymPy (1.760 ms). Both discriminant rows are ~95–111× FLINT/Symbolica: the two references are not equivalent, because FLINT calls its native `fmpz_poly discriminant` while Symbolica has no discriminant API and computes `(-1)^(n(n-1)/2) res(f,f')/lc(f)` (record notes in `results-p5ab/symbolica.jsonl`), the same formula zym uses. Against SymPy, zym is 2.78×/4.01× slower on deg6/deg8. All four groups' checksums are identical on every participating leg.

### 2.3 Table 5B-3 — roots and inequalities (`isolate_real_roots`, `numerical_roots`, `solve_poly_higher`, `solve_inequality`)

| case | variant | zym 16t | zym 1t | flint | sympy | symengine | numpy | symbolica | 16t ÷ best ref | checksum |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| `isolate_real_roots` | deg12_mixed | 4.9671 | 5.0786 | 0.83762 | 1.5641 | skip | skip | 0.10009 | 49.6× (symbolica) | verified · `n_real,m0..m5` · 3 refs |
| `isolate_real_roots` | quintic | 0.0019940 | 0.0020440 | 0.26076 | 0.49339 | skip | skip | 0.016862 | 0.118× (symbolica) | verified · `n_real,m0` · 3 refs |
| `isolate_real_roots` | wilkinson_8 | 0.81036 | 0.86153 | 0.34602 | 0.13855 | skip | skip | 0.040575 | 20.0× (symbolica) | verified · `n_real,m0..m7` · 3 refs |
| `numerical_roots` | deg10 | 0.010330 | 0.010209 | 0.21133 | 7.4212 | skip | 0.028753 | 0.0060110 | 1.72× (symbolica) | verified · `n,sre,sabs,sim,sabsim,maxres` · 4 refs |
| `numerical_roots` | deg20 | 1.1120 | 1.1123 | 0.10900 | 43.864 | skip | 0.072465 | 0.031188 | 35.7× (symbolica) | verified · `n,sre,sabs,sim,sabsim,maxres` · 4 refs |
| `solve_poly_higher` | cubic | 0.019997 | 0.019437 | skip | 1.6769 | 0.027161 | skip | 0.27138 | 0.736× (symengine) | verified · `n,r0..r2` · 3 refs |
| `solve_poly_higher` | quartic_factorable | 0.016912 | 0.017242 | skip | 0.83430 | 0.011161 | skip | 0.049212 | 1.52× (symengine) | verified · `n,r0..r3` · 3 refs |
| `solve_poly_higher` | quartic_irreducible | 0.036147 | 0.036057 | skip | 2.9215 | 0.089616 | skip | 0.69956 | 0.403× (symengine) | verified · **FAIL** · `n,r0..r3` · 3 refs |
| `solve_inequality` | product | 0.017583 | 0.017292 | skip | 15.100 | skip | skip | skip | 0.00116× (sympy) | verified · `nb,b0..b2,m` · 1 ref |
| `solve_inequality` | quad_x2_lt_4 | 0.0075240 | 0.0074630 | skip | 5.9051 | skip | skip | skip | 0.00127× (sympy) | verified · `nb,b0,b1,m` · 1 ref |
| `solve_inequality` | quintic | 0.014026 | 0.013816 | skip | 15.235 | skip | skip | skip | 0.000921× (sympy) | verified · `nb,b0,m` · 1 ref |

Observation: the `isolate_real_roots` ratios are not like-for-like. zym's note says "Sturm isolation is timed; intervals are refined to width <= 2^-24 (untimed) for the midpoints", while FLINT and SymPy include "exact bisection to width<=1e-7" and Symbolica includes "exact rational bisection to width 2^-24" (record notes, `results-p5ab/{zym,flint,sympy,symbolica}.jsonl`). The 49.6× deg12 and 20.0× wilkinson_8 gaps therefore include work the references do and zym's timer excludes; the quintic row (zym 1.994 µs vs Symbolica 16.862 µs, 0.118×; FLINT 260.76 µs; SymPy 493.39 µs) shows zym's isolation is fast on a small input. `numerical_roots` splits by degree: 1.72× behind Symbolica at deg10 (and 20× faster than FLINT, 718× faster than SymPy), but 35.7× behind Symbolica at deg20, 10.2× behind FLINT, 15.3× behind NumPy, while still 39.4× faster than SymPy (43.864 ms). `solve_inequality` has a single reference: SymPy; zym is 0.000921–0.00127× its time (≈787–1086× faster), but that is one slow reference, not a field. `solve_poly_higher`'s `quartic_irreducible` row is the one 5B correctness failure — its timing should not be read as a win (see §2.6).

### 2.4 Table 5B-4 — expression transforms and assumptions (`rules_factor_expr`, `rules_apart`, `rules_collect`, `rules_together`, `rules_refine`)

| case | variant | zym 16t | zym 1t | flint | sympy | symengine | numpy | symbolica | 16t ÷ best ref | checksum |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| `rules_factor_expr` | x12_minus_1 | 0.22764 | 0.20012 | skip | 0.28752 | skip | skip | 0.029485 | 7.72× (symbolica) | verified · `n_factors,sig,val,terms` · 2 refs |
| `rules_factor_expr` | xy_squared_diff | 0.031409 | 0.031679 | skip | 0.46111 | skip | skip | 0.0097280 | 3.23× (symbolica) | verified · `n_factors,sig,val,terms` · 2 refs |
| `rules_apart` | a1 | 0.21277 | 0.21324 | skip | 3.6897 | skip | skip | 0.047048 | 4.52× (symbolica) | verified · `terms,v0..v2` · 2 refs |
| `rules_apart` | a2 | 0.051576 | 0.051145 | skip | 3.2577 | skip | skip | 0.056385 | 0.915× (symbolica) | verified · `terms,v0..v2` · 2 refs |
| `rules_collect` | three_var_50 | 0.089206 | 0.090258 | skip | 1.9196 | skip | skip | 0.11745 | 0.760× (symbolica) | verified · `ngroups,v0,v1` · 2 refs |
| `rules_together` | four_terms | 0.055383 | 0.055053 | skip | 0.77435 | skip | skip | 0.019947 | 2.78× (symbolica) | verified · `terms,v0..v2` · 2 refs |
| `rules_refine` | neg_x | 0.0014720 | 0.0014630 | skip | 4.8105 | skip | skip | skip | 0.000306× (sympy) | verified · `v,nsqrt,nabs,nlog,nexp` · 1 ref |
| `rules_refine` | neg_y | 0.0016430 | 0.0015230 | skip | 4.6881 | skip | skip | skip | 0.000350× (sympy) | verified · `v,nsqrt,nabs,nlog,nexp` · 1 ref |
| `rules_refine` | pos | 0.0012320 | 0.0012020 | skip | 0.052147 | skip | skip | skip | 0.0236× (sympy) | verified · `v,nsqrt,nabs,nlog,nexp` · 1 ref |

Observation: Symbolica is the best reference on six of the nine rows; SymPy is the only reference on the three `rules_refine` rows. zym is faster than Symbolica on `rules_apart` a2 (0.915×) and `rules_collect` (0.760×), and 2.78–7.72× slower on `rules_together`, `rules_apart` a1 and both `rules_factor_expr` variants. Against SymPy, zym is faster on every row: 1.26× on `x12_minus_1`, 14.7× on `xy_squared_diff`, 17.3×/63.2× on `rules_apart` a1/a2, 21.5× on `rules_collect`, 14.0× on `rules_together`, and 42.3–3268× on `rules_refine` (the `pos` case is only 42.3× because SymPy needs just 52.1 µs when the assumption removes `abs`). All nine groups' checksums are identical on every participating leg.

### 2.5 Skips: which library skipped which case, and why

118 of the 272 full-suite records for these 34 groups are skip records: FLINT 15, SymEngine 31, NumPy 32, gmpy2 34, Symbolica 6. zym, zym-1t and SymPy have none. The same skip set and the same reason strings appear in the isolated directory for FLINT/SymEngine/NumPy/Symbolica; **gmpy2 has no isolated leg at all** (0 files; `isolated_records_gmpy2 = 0`, `scorecard.md:54`), so in isolated mode its skip is indistinguishable from a missing measurement.

| library | cases skipped (variants) | records | reason emitted (verbatim) |
|---|---|---:|---|
| flint | `solve_poly_higher` ×3 | 3 | FLINT has no symbolic root solver (fmpz_poly.roots() only returns integer roots) |
| flint | `solve_inequality` ×3 | 3 | FLINT has no inequality/set solver |
| flint | `rules_factor_expr` ×2 | 2 | FLINT has no expression-level factor over Expr trees (polynomial factorization is covered by factor_z/factor_mpoly) |
| flint | `rules_apart` ×2 | 2 | FLINT has no partial-fraction / rational-function API |
| flint | `rules_collect` ×1 | 1 | FLINT has no expression collector (mpoly kernels only) |
| flint | `rules_together` ×1 | 1 | FLINT has no rational-function rewriting API |
| flint | `rules_refine` ×3 | 3 | FLINT has no assumptions/refine layer |
| symengine | `factor_fp` ×4 | 4 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| symengine | `factor_z` ×4 | 4 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| symengine | `factor_mpoly` ×2 | 2 | SymEngine 0.15.0 Python bindings expose no multivariate polynomial factorisation |
| symengine | `resultant_z` ×2 | 2 | SymEngine 0.15.0 Python bindings expose no resultant |
| symengine | `discriminant_z` ×2 | 2 | SymEngine 0.15.0 Python bindings expose no polynomial discriminant |
| symengine | `isolate_real_roots` ×3 | 3 | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| symengine | `numerical_roots` ×2 | 2 | SymEngine 0.15.0 Python bindings expose no numerical root finder |
| symengine | `solve_inequality` ×3 | 3 | SymEngine 0.15.0 Python bindings expose no inequality solver |
| symengine | `rules_factor_expr` ×2 | 2 | SymEngine 0.15.0 Python bindings expose no expression factor() |
| symengine | `rules_apart` ×2 | 2 | SymEngine 0.15.0 Python bindings expose no apart() |
| symengine | `rules_collect` ×1 | 1 | SymEngine 0.15.0 Python bindings expose no collect() |
| symengine | `rules_together` ×1 | 1 | SymEngine 0.15.0 Python bindings expose no together() |
| symengine | `rules_refine` ×3 | 3 | SymEngine 0.15.0 Python bindings expose no assumptions/refine layer |
| numpy | `factor_fp` ×4 | 4 | NumPy has no exact polynomial factorisation over GF(p) |
| numpy | `factor_z` ×4 | 4 | NumPy has no exact polynomial factorisation over Z |
| numpy | `factor_mpoly` ×2 | 2 | NumPy has no exact multivariate polynomial factorisation |
| numpy | `resultant_z` ×2 | 2 | NumPy has no exact polynomial resultant (floating-point linear algebra cannot produce the exact integer checksum) |
| numpy | `discriminant_z` ×2 | 2 | NumPy has no exact polynomial discriminant |
| numpy | `isolate_real_roots` ×3 | 3 | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| numpy | `solve_poly_higher` ×3 | 3 | NumPy has no symbolic solver (np.roots is numeric only) |
| numpy | `solve_inequality` ×3 | 3 | NumPy has no inequality/set solver |
| numpy | `rules_factor_expr` ×2 | 2 | NumPy has no expression factor() |
| numpy | `rules_apart` ×2 | 2 | NumPy has no partial-fraction API |
| numpy | `rules_collect` ×1 | 1 | NumPy has no expression collector |
| numpy | `rules_together` ×1 | 1 | NumPy has no rational-function rewriting API |
| numpy | `rules_refine` ×3 | 3 | NumPy has no assumptions/refine layer |
| gmpy2 | `factor_fp` ×4 | 4 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| gmpy2 | `factor_z` ×4 | 4 | gmpy2 is bignum-only: no polynomial factorisation over Z |
| gmpy2 | `factor_mpoly` ×2 | 2 | gmpy2 is bignum-only: no multivariate polynomial factorisation |
| gmpy2 | `resultant_z` ×2 | 2 | gmpy2 is bignum-only: no polynomial resultant (an exact Sylvester determinant would be hand-written linear algebra, not a gmpy2 operation) |
| gmpy2 | `discriminant_z` ×2 | 2 | gmpy2 is bignum-only: no polynomial discriminant |
| gmpy2 | `isolate_real_roots` ×3 | 3 | gmpy2 is bignum-only: no real-root isolation |
| gmpy2 | `numerical_roots` ×2 | 2 | gmpy2 is bignum-only: no numerical root finder |
| gmpy2 | `solve_poly_higher` ×3 | 3 | gmpy2 is bignum-only: no symbolic root solver |
| gmpy2 | `solve_inequality` ×3 | 3 | gmpy2 is bignum-only: no inequality solver |
| gmpy2 | `rules_factor_expr` ×2 | 2 | gmpy2 is bignum-only: no expression factor() |
| gmpy2 | `rules_apart` ×2 | 2 | gmpy2 is bignum-only: no partial fractions |
| gmpy2 | `rules_collect` ×1 | 1 | gmpy2 is bignum-only: no expression collector |
| gmpy2 | `rules_together` ×1 | 1 | gmpy2 is bignum-only: no rational-function rewriting |
| gmpy2 | `rules_refine` ×3 | 3 | gmpy2 is bignum-only: no assumptions/refine layer |
| symbolica | `solve_inequality` ×3 | 3 | Symbolica 3.0.2 has no inequality solver API (AtomCore::solve handles equations only) |
| symbolica | `rules_refine` ×3 | 3 | Symbolica 3.0.2 exposes no assumption-aware refine API (no AtomCore::refine with POSITIVE/NEGATIVE/REAL assumptions) |

What the skips cost the comparison: 5B-2 has only FLINT, SymPy and Symbolica on every row; 5B-3 `solve_inequality` and 5B-4 `rules_refine` have exactly one reference (SymPy), so their ratios are single-library comparisons, not cross-library rankings. 5B-1's `factor_mpoly` comparison loses SymEngine, NumPy and gmpy2, and 5B-1's `factor_fp` comparison loses the same three, leaving FLINT, SymPy (FLINT-backed) and Symbolica.

### 2.6 Checksum disagreements the verifier reported

**Full verification: 776 records / 181 groups / 85 mismatch legs / 10 unverified groups** (`verification.md:7`; `scorecard.md:632`). Of the 85 mismatch legs, exactly **three** belong to this section, all on the same group, `solve_poly_higher {"p":0,"variant":"quartic_irreducible"}`, one leg each for `symbolica`, `symengine` and `sympy` (`verification.md:281-283`). Both values, verbatim:

- zym and zym-1t: `n=4;r0=0.534334339661;r1=1.849973556594;r2=nan;r3=nan`
- symbolica, symengine and sympy (all three identical): `n=4;r0=-1.827090915285;r1=-1.338261212718;r2=0.209056926535;r3=1.956295201468`

The verifier's FAIL is directional and must not be misread: it compares every leg against the zym baseline (`verify_p5ab.py:6-7`), so the three analytic references are marked FAIL for disagreeing with zym. The three references agree with each other, and zym is the outlier. I checked this numerically against the catalog polynomial `x^4+x^3-4x^2-4x+1` (`examples/cross_bench.rs:3515`): `p(0.534334339661) = p(1.849973556594) = -2.045313`, while the residuals at the three references' four values are `-1e-12, -1e-12, 2e-12, 8e-12` (computed with plain f64 arithmetic in this session). I also re-ran the case with the recorded binary, `./target/release/examples/cross_bench --only-case solve_poly_higher --reps-scale 0.2 --tag check-s2`, and it reproduced `n=4;r0=0.534334339661;r1=1.849973556594;r2=nan;r3=nan` exactly. The code path is the degree-4 branch: `solve_poly_factored` calls `closed_form_roots` (`crates/zym-rules/src/solve.rs:327-328`) and `closed_form_roots` dispatches degree 4 to `ferrari_roots` (`crates/zym-poly/src/roots.rs:665`). I did not debug `ferrari_roots`; the evidence above establishes only that its returned expressions evaluate to two non-roots and two `nan` for this input. For the other **33** groups in this section: **zero mismatches**.

**Parity gate: 238 records / 34 groups / 3 mismatch legs / 0 unverified groups** (`results-p5ab-parity/verification.md:7`; the same three `quartic_irreducible` legs, `:56-58`). The parity run is 34 groups × 7 tags = 238; gmpy2 is not in it. The brief says the parity gate was abandoned after three rounds; `results-p5ab-parity/` contains only the seven per-tag JSONLs and `verification.md`, with no round log, so I can report the 238/34/3/0 result but cannot corroborate the round count. The full-suite 272 records = the parity 238 plus the 34 gmpy2 skip records.

**Isolated-directory verification: 2,055 records / 72 groups / 32 mismatch legs / 1 unverified group** (`scorecard.md:633`). I re-ran the scorecard's own `verify_records` over `results-p5ab-isolated/` (all five runs, last run per tag wins) and got the same totals; filtering to this section leaves only the same three `quartic_irreducible` legs (3 of the 32). The 32 are otherwise `diff_nested` 6, `jit_eval_medium` 12, `jit_eval_large_dag` 5 and `rules_expand` 6; the one unverified group is `jit_eval_large_dag {"n_pts":65536,"phase":"eval"}` (`no zym record`). None of the 10 unverified full-suite groups is one of the 14 cases (`verification.md:429-440`).

**Differences the verifier accepted (not reported as mismatches).** Three 5B groups have checksum strings that are not byte-identical but pass. (1) `isolate_real_roots` deg12_mixed: zym has `m1=m4=-2.236067994`; FLINT/SymPy/Symbolica have `m1=m4=-2.236067981` — a 1.3e-8 difference on the `m*` keys, which are compared with absolute tolerance 1e-6 (`verify_p5ab.py:85`), and a direct consequence of zym refining to 2^-24 while the references bisect to 1e-7/2^-24. (2) `numerical_roots` deg10: zym `sim=0; maxres=1.9860273226e-14`; Symbolica `sim=-3.33066907388e-16; maxres=2.21126417415e-14`; NumPy `maxres=4.12313813155e-13`. (3) `numerical_roots` deg20: zym `sre=2.22044604925e-15; sim=2.44249065418e-15; maxres=8.94942786545e-10`; FLINT and SymPy `sre=0; sim=0; maxres=4.58385329694e-10`; Symbolica `sre=-4.4408920985e-16; sim=-2.22044604925e-16; maxres=3.52620042852e-10`; NumPy `sre=2.47024622979e-15; sim=0; maxres=6.18874764768e-08`. `sre`/`sim` are within 1e-9, and `maxres` is an informational key that is separately threshold-checked (24 legs, 0 violations, `scorecard.md:639`); the `maxres` spread is documented as a `SPEC_DEFECT` calibration, not a value change: the catalog's original `<1e-10` bound is unreachable for this fixture in f64, and the bound was recalibrated to `<1e-8` (numpy `<1e-7`) without touching benchmark values (`verification.md:11`, `scorecard.md:80`). No other 5B group differs in any checksum key.

### 2.7 Where 16t and 1t differ, and whether these cases should be parallel

Five of the 34 variants differ by more than 5%, and only one by more than 10%; the six largest differences are tabulated below:

| case | variant | 16t | 1t | 16t/1t | absolute delta |
|---|---|---:|---:|---:|---:|
| `rules_factor_expr` | x12_minus_1 | 0.22764 | 0.20012 | 1.138 (1t faster) | 27.5 µs |
| `rules_refine` | neg_y | 0.0016430 | 0.0015230 | 1.079 | 0.12 µs |
| `factor_mpoly` | bivar_deg6 | 0.13840 | 0.12972 | 1.067 (1t faster) | 8.7 µs |
| `factor_mpoly` | trivar_lcc | 0.18245 | 0.17131 | 1.065 (1t faster) | 11.1 µs |
| `isolate_real_roots` | wilkinson_8 | 0.81036 | 0.86153 | 0.941 (16t faster) | 51.2 µs |
| `resultant_z` | univar_deg8 | 0.140532 | 0.135101 | 1.040 (16t slower) | 5.43 µs |

All other rows are within 3.9%, and roughly a third have 1t marginally faster. **No 5B case is expected to scale with threads.** In the tree I read, the only Rayon use in `zym-factor` is the modular-GCD image loop in `crates/zym-factor/src/brown.rs:470-480`, gated at `PARALLEL_GCD_MIN_TERMS = 1024`; the `factor_mpoly` operands are three 3-term factors (bivar) and three 3-term factors (trivar) (`examples/cross_bench.rs:3208-3237`), far below that gate. `crates/zym-poly/src/resultant.rs`, `crates/zym-factor/src/roots.rs` and the `zym-rules` sources contain no `rayon`/`par_iter`/`par_chunks`/`current_num_threads` references (`grep` over those files returned no lines in this session). The `rules_factor_expr` x12 row is therefore not a parallel-scaling result: 1t being 13.8% faster with no parallel work to schedule is thread-pool/allocator noise, and the absolute difference is 27.5 µs. The `rules_refine` 7.9% difference is a 0.12 µs difference. The 16t/1t agreement elsewhere is the expected check that the 1t tag contract (`RAYON_NUM_THREADS=1`) does not change the algorithmic path.

### 2.8 Memory and the leak audit for these operations

The memory runs (6 `/usr/bin/time -v` files, 46 JSONL records) put `factor_z` at 6.10 MB peak RSS (6,244 kB) and `factor_mpoly` at 6.04 MB (6,184 kB) — these fixed cases are not memory-heavy. The `audit_algebra_leak` process peaks at 6,794.22 MB (6,957,284 kB, 25.56 s wall), driven by the `isolate_real_roots` audit; the memory JSONL checksums are explicitly not cross-verified (`memory_checksums_not_cross_verified = 46`, `scorecard.md:76`).

The leak audit fails 10 of 60 rows, and **all ten are 5B operations**, under `managed=true` with `base_big_delta != 0` (`leak_audit: rows=60 fails=10`, `scorecard.md:638`):

| op | base_big Δ (B) | RSS Δ zym (kB) | RSS Δ zym-1t (kB) |
|---|---:|---:|---:|
| `factor_univariate_z` | 92,612 | 16,284 | 16,848 |
| `isolate_real_roots` | 19,347,081 | 3,419,108 | 3,419,116 |
| `resultant` | 275,294 | 44,244 | 44,244 |
| `apart` | 2,232 | 2,044 | 2,060 |
| `factor_expr` | 35,235 | 2,708 | 2,980 |

These are cumulative-retention measurements over 1,000 varying calls, not the per-case peaks: the `isolate_real_roots` audit grows RSS by ~3.42 GB over 1,000 calls and ends near 7.4 GB. No peak-RSS measurement exists for the fixed `isolate_real_roots` variants, so no comparison with their per-case peak is made here. I report the deltas as the gate labels them (leak/`base_big_delta`); I did not establish whether the retention is intended arena reuse or an unbounded table, and nothing in this section's timing numbers depends on that question.

**Bottom line.** For the fixed 5B workloads, zym is competitive or ahead in 5B-4 (ahead of SymPy on all nine rows, ahead of Symbolica on `rules_apart` a2 and `rules_collect`) and in `solve_poly_higher`/`solve_inequality` (though the inequality comparison has only SymPy), but it is behind FLINT by 4.85–14.3× on 5B-1, behind FLINT/Symbolica by 18.1–118× on 5B-2, and mixed on 5B-3 (1.72× at `numerical_roots` deg10, 35.7× at deg20, 49.6× on `isolate_real_roots` deg12 with the refinement-timing caveat, and faster than every reference on the quintic). The one hard defect in these suites is `solve_poly_higher` `quartic_irreducible`, where zym returns two non-roots and two `nan` and the three analytic references agree on four valid roots.

## 3. Memory Model and Leak Audit

**Bottom line.** The `fateman_zp` memory cap still passes: the `/usr/bin/time -v` maximum is **35,932 KB = 35.089844 MB** against the 45 MB cap, i.e. **9.910156 MB of headroom** and **1.31 MB below the 36.4 MB r5 reference**. The Phase 5B leak audit does not pass. Five operations allocate big integers into the arena's base-region `base_big` BigArena and leave every added entry unreclaimed after the 1,000-call loop: **factor_univariate_z, resultant, isolate_real_roots (Sturm), factor_expr and apart**. All ten managed audit rows for those five operations fail with `base_big_delta != 0` (`scorecard.md:638`). `isolate_real_roots` alone adds **19,347,081 BigArena entries** and **3,419,108 KB** of RSS per 1,000 calls, and the `audit_algebra_leak` process peaks at **6,957,284 KB (6,794.222656 MB = 6.634983 GiB)**. The scratch region and `scratch_big` do reclaim correctly (0 deltas in every audit row), and the `p0_arena_intern` cache-hit path performs exactly **0** heap allocations per 1,000,000 `add`/`mul` calls; neither result covers the leaking `base_big` path.

**Evidence base.** Six peak-RSS runs, one process each, under `--reps-scale 0.2` (`benchmarks/compare/run_p5ab_memory.sh:40-50`); 46 memory JSONL records (`memory_checksums_not_cross_verified=46`, `scorecard.md:76`); the 60 full-suite leak rows in `results-p5ab/zym.jsonl` and `zym-1t.jsonl`, which are the source of the scorecard's Leak audit table (`scorecard.md:561-624`); and `results-p42` as the Phase 4.2 baseline. The isolated directory contains timing runs only (no `/usr/bin/time -v`, no audit records), so it contributes no memory evidence.

### 3.1 Peak process RSS (`/usr/bin/time -v`)

| case | `Maximum resident set size (kbytes)` | MB (KB / 1024) | cap | headroom / over cap | prior reference | vs prior reference | verdict |
|---|---:|---:|---:|---:|---:|---:|---|
| `fateman_zp` | 35,932 | 35.089844 | 45 MB | 9.910156 MB under (77.98% of cap) | 36.4 MB (r5, 1 d.p.) | 1.31 MB under | **PASS** |
| `det_z` | 9,564 | 9.339844 | none | — | 23.7 MB (r5, 1 d.p.) | 14.36 MB under | info, ungated |
| `factor_z` (all 4 variants, incl. `swinnerton_dyer_s4`) | 6,244 | 6.097656 | none | — | none | — | info, ungated |
| `factor_mpoly` (both variants) | 6,184 | 6.039062 | none | — | none | — | info, ungated |
| `audit_rules_leak` | 18,500 | 18.066406 | none | — | none | — | info, ungated |
| `audit_algebra_leak` | **6,957,284** | **6,794.222656** | none | — | none | — | info, ungated (6.634983 GiB) |

All maxima are the line-10 `Maximum resident set size (kbytes)` values in `memory/*.time`, read verbatim: `fateman_zp.time:10`, `det_z.time:10`, `factor_z.time:10`, `factor_mpoly.time:10`, `audit_rules_leak.time:10`, `audit_algebra_leak.time:10`. MB is `KB / 1024`, the same conversion as `parse_time_file` (`benchmarks/compare/score_p5ab.py:949`). The command form is `/usr/bin/time -v -o <file> target/release/examples/cross_bench --tag mem-<case> --reps-scale 0.2 --only-case <case>` (`run_p5ab_memory.sh:48-50`).

The pass is narrow. `FATEMAN_ZP_MEM_LIMIT_MB = 45.0` is the only memory cap (`score_p5ab.py:81`); every other case gets `limit = None` and status `info` (`score_p5ab.py:989-998`). `memory_pass` is computed over the capped rows only (`score_p5ab.py:1046-1056`), so `memory_pass=pass` (`scorecard.md:22`, `:641`) certifies `fateman_zp` alone — it says nothing about the 6.79 GB audit peak. The audit rows are `limit=none` in the scorecard's memory table (`scorecard.md:554-555`).

Two reference notes. The r5 Phase 3.5 report records 36.4 MB for `fateman_zp` and elsewhere calls the cap 80 MB (`docs/compare/benchmark-2026-11-20-r5.md:26`, `:470`); the 45 MB cap is this run's scorer constant (`score_p5ab.py:81`). The measured 35.089844 MB passes either cap. r5's `det_z` figure is 23.7 MB for the same n=8…128 family (`benchmark-2026-11-20-r5.md:27`); this run's 9.339844 MB is given as context only, not as a gate.

Each `.time` file wraps one process that runs every variant of its case (`run_p5ab_memory.sh:40-50`), so the maximum is process-wide, not a per-variant figure. In particular, the `factor_z` 6.097656 MB (6,244 KB) peak covers `cyclotomic_24`, `non_monic_prod`, `swinnerton_dyer_s3` and `swinnerton_dyer_s4`; the SD s4 record itself is 2.176308 ms with the reference checksum (`unit=1;n_factors=1;sig=16:1;evals=262446941165877504`, `memory/factor_z.jsonl:4`), and the parity gate has it PASS against FLINT/SymPy/Symbolica (`results-p5ab-parity/verification.md:28`). `fateman_zp` covers d=10/15/20, with d=20 at 29.510513 ms (`memory/fateman_zp.jsonl:3`); `det_z` covers n=8…128; `factor_mpoly` covers both variants.

The 6.79 GB figure deserves one precision note: the `/usr/bin/time -v` high-water mark is 6,957,284 KB, while the last audit record's own `VmRSS` after the second `isolate_real_roots` pass is 6,957,444 KB (`memory/audit_algebra_leak.jsonl:6`) — a 160 KB difference between the two samplers. The table uses the `/usr/bin/time -v` maximum, as required; nothing in the verdict depends on the 160 KB.

### 3.2 The model and the 1,000-call audits

The arena has two regions, each with node/children/meta/coeff/ext storage and its own BigArena: `base_big` for base-region coefficients and `scratch_big` for scratch-region coefficients (`crates/zym-core/src/arena.rs:402-410`). `BigArena` is `RwLock<Vec<Arc<BigVal>>>` (`crates/zym-core/src/coeff/bigint.rs:325-328`). Its `push` **always appends and never dedups** (`bigint.rs:376-384`); the only bulk removal is `clear()`, which drops every value and invalidates every outstanding `Coeff8` reference (`bigint.rs:412-417`). `reset_scratch_shared` resets the scratch `RegionStorage` and calls `scratch_big.clear()`, but does not touch `base` or `base_big` (`arena.rs:1565-1568`). There is no per-call or per-value base-BigArena reclamation path.

I recomputed every delta below from the raw `zym.jsonl`/`zym-1t.jsonl` and `memory/*.jsonl` records; the values match the `LEAK` rows in `scorecard.tsv:512-571` line for line. The audits measure exactly this. `arena_counts` returns `[base_node_count, scratch_node_count, base_big.len, scratch_big.len]` (`examples/cross_bench.rs:795-802`); the algebra audit additionally records `base_ext_count` and `scratch_ext_count` (`cross_bench.rs:4098-4099`, `:4121-4122`). The loops are hard-coded to 1,000 calls (`cross_bench.rs:3995`, `:4102`), independent of `--reps-scale`. `managed=true` executes `arena.reset_scratch()` before every call; `managed=false` does not (`cross_bench.rs:3990-3998`, `:4096-4105`). The reported `base_big` delta is therefore the number of non-inlineable BigArena values materialised over 1,000 calls, not bytes. The RSS delta is a `VmRSS` point-to-point difference from `/proc/self/status` (`cross_bench.rs:783-793`), not a peak.

| structure | reclamation path | observed audit result |
|---|---|---|
| scratch nodes | `ScratchScope` drop or `reset_scratch` (`arena.rs:1663-1672`, `:1565-1568`) | delta **0** in all 60 leak rows |
| `scratch_big` | `reset_scratch` (`arena.rs:1567`) | 0 → 0 in all 60 rows |
| scratch ext side table | `reset_scratch`/`reset_shared` (`arena.rs:355-362`) | delta **0** in all 12 algebra rows; `n/a` for rules |
| base nodes | not touched by `reset_scratch`; promotion to Base is session-lifetime (`arena.rs:1449`) | 0 for algebra; 0–14,973 per 1,000 rules calls |
| `base_big` | not touched by `reset_scratch`; only all-or-nothing `clear()` | **+2,232 to +19,347,081**; five ops fail |
| base ext side table | not touched by `reset_scratch` | delta **0** in all 12 algebra rows |

The algebra audit uses 1,000 coefficient-shifted copies each of the degree-8 `sd3`, `f8`, `g8` and Wilkinson-8 vectors, prebuilt in Base before the timed loop (`cross_bench.rs:4054-4090`); the rules audit uses 1,000 varying trig, rational, `diff`, `refine`, `factor_expr`, `apart` and inequality expressions (`cross_bench.rs:3863-3988`).

#### Algebra audit: `factor_univariate_z`, `resultant`, `isolate_real_roots`

All six algebra rows use `vary=true` and `calls=1000`. Values are the `zym` full-suite rows (`scorecard.md:566-571`); the `zym-1t` rows have identical non-RSS values (`scorecard.md:572-577`).

| op | managed | `base_big` Δ | base node Δ | scratch node Δ | scratch ext Δ | RSS Δ (KB) | LEAK gate |
|---|---|---:|---:|---:|---:|---:|---|
| `factor_univariate_z` | true | **92,612** | 0 | 0 | 0 | 16,284 | **FAIL** |
| `factor_univariate_z` | false | 92,612 | 0 | 0 | 0 | 4,940 | reported, not gated |
| `resultant` | true | **275,294** | 0 | 0 | 0 | 44,244 | **FAIL** |
| `resultant` | false | 275,294 | 0 | 0 | 0 | 44,224 | reported, not gated |
| `isolate_real_roots` | true | **19,347,081** | 0 | 0 | 0 | 3,419,108 | **FAIL** |
| `isolate_real_roots` | false | 19,347,081 | 0 | 0 | 0 | 3,419,148 | reported, not gated |

#### Rules audit: the eight Phase 4/5B rewrite entry points

Values are the `zym` full-suite rows (`scorecard.md:578-601`); `zym-1t` is identical on every non-RSS field. `vary=true` walks the 1,000 distinct inputs, `vary=false` repeats one. `scratch ext Δ` is `n/a` because the rules checksum does not record the ext counters (`cross_bench.rs:4039`); the algebra checksum does (`:4133`).

| op | vary | managed | `base_big` Δ | base node Δ | scratch node Δ | scratch ext Δ | RSS Δ (KB) | LEAK gate |
|---|---:|---|---:|---:|---:|---:|---:|---|
| `fu` | false | true | 0 | 7 | 0 | n/a | 0 | pass |
| `fu` | false | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `fu` | true | true | 0 | 9,985 | 0 | n/a | 332 | pass |
| `fu` | true | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `simplify` | false | true | 0 | 0 | 0 | n/a | 0 | pass |
| `simplify` | false | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `simplify` | true | true | 0 | 0 | 0 | n/a | 0 | pass |
| `simplify` | true | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `cancel` | false | true | 0 | 0 | 0 | n/a | 0 | pass |
| `cancel` | false | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `cancel` | true | true | 0 | 0 | 0 | n/a | 0 | pass |
| `cancel` | true | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `diff` | false | true | 0 | 6 | 0 | n/a | 0 | pass |
| `diff` | false | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `diff` | true | true | 0 | 8,991 | 0 | n/a | 1,072 | pass |
| `diff` | true | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `refine` | true | true | 0 | 2,998 | 0 | n/a | 100 | pass |
| `refine` | true | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |
| `factor_expr` | true | true | **35,235** | 5,969 | 0 | n/a | 2,708 | **FAIL** |
| `factor_expr` | true | false | 35,235 | 0 | 0 | n/a | 3,320 | reported, not gated |
| `apart` | true | true | **2,232** | 14,973 | 0 | n/a | 2,044 | **FAIL** |
| `apart` | true | false | 2,232 | 0 | 0 | n/a | 68 | reported, not gated |
| `solve_inequality` | true | true | 0 | 4,879 | 0 | n/a | 172 | pass |
| `solve_inequality` | true | false | 0 | 0 | 0 | n/a | 0 | reported, not gated |

#### What the deltas mean

* **`base_big` is the leak signal, and it is mode-independent.** `BigArena::push` has no dedup, so the unmanaged pass over the same 1,000 inputs reproduces the managed delta exactly for all six algebra rows and for `factor_expr`/`apart` (e.g. `factor_univariate_z` 92,612 both modes; `resultant` 275,294; `isolate_real_roots` 19,347,081; `factor_expr` 35,235; `apart` 2,232). The unmanaged "pass" in the scorecard is a reporting status, not a clean bill: the scoring note is explicit that unmanaged deltas are reported but not gated (`score_p5ab.py:2529-2531`).
* **The unmanaged base-node delta of 0 is a dedup artifact, not a second measurement.** The unmanaged row runs second, in the same arena, over the same expressions; base-region interning dedups every node the managed pass already created. The `base_big` delta is unaffected because `BigArena` has no interning index. The base-node delta is not the leak measure.
* **`zym` and `zym-1t` are identical on every non-RSS field.** Across all 30 op/mode groups, `base_big`, base-node, scratch-node and scratch-ext deltas match exactly; the largest RSS difference between legs is 564 KB (`factor_univariate_z`, managed: 16,284 vs 16,848 KB). This is a strong internal reproducibility check.
* **The fresh-process memory audit reproduces every `base_big` delta exactly.** `memory/audit_algebra_leak.jsonl` and `memory/audit_rules_leak.jsonl` give 92,612 / 275,294 / 19,347,081 / 35,235 / 2,232 / 0 for the same op/mode pairs. Base-node deltas differ on 6 of the 15 managed rows by +2 to +741 nodes (`fu` 7→9, `fu` vary 9,985→9,988, `diff` 6→8, `factor_expr` 5,969→5,998, `apart` 14,973→14,999, `solve_inequality` 4,879→5,620) because the full-suite arena already holds more interned nodes. Scratch deltas remain 0 everywhere. RSS deltas are allocator/process-state dependent: `factor_univariate_z` managed is +16,284 KB full-suite vs +12,060 KB fresh; `factor_expr` +2,708 vs +4,676; `apart` +2,044 vs +772. The entry counts are the stable measure; RSS is directional.
* **`base node` growth is real but out of the gate.** `reset_scratch` does not touch Base, and the public rewrite entry points deliberately promote their final result to Base (`crates/zym-rules/src/engine.rs:16`, `:791`, `:1361`, `:1370`), so a unique result is permanently interned. The Phase 4 report classed this as expected promoted-result growth rather than a leak (`benchmark-2026-11-20-p4.md:230`); it is nevertheless session-lifetime growth (0–14,973 nodes per 1,000 calls here), and the LEAK gate only tests `base_big`. The distinction matters for the algebra rows: their base-node delta is 0, so no promoted node references the new BigArena values.

**Verdict by op.**

* **`factor_univariate_z` — LEAKS.** 92,612 BigArena entries per 1,000 calls (92.612/call), 0 reclaimed; managed RSS +16,284 KB (15.902344 MB). **FAIL.**
* **`resultant` (`resultant_univariate`) — LEAKS.** 275,294 entries per 1,000 calls (275.294/call), 0 reclaimed; managed RSS +44,244 KB (43.207031 MB). **FAIL.**
* **`isolate_real_roots` (Sturm) — LEAKS.** 19,347,081 entries per 1,000 calls (19,347.081/call), 0 reclaimed; managed RSS +3,419,108 KB (3,338.972656 MB = 3.260715 GiB), which is why the two-pass audit process peaks at 6.63 GiB. **FAIL.**
* **`factor_expr` — LEAKS.** 35,235 entries per 1,000 calls; it reaches a factor kernel through `poly.factor(arena)` (`crates/zym-rules/src/algebra.rs:573`), which uses the same base BigArena; managed RSS +2,708 KB. **FAIL.**
* **`apart` — LEAKS.** 2,232 entries per 1,000 calls via `factor_univariate_z` (`crates/zym-rules/src/algebra.rs:1001`); managed RSS +2,044 KB. **FAIL.**
* **`fu`, `simplify`, `cancel`, `diff`, `refine`, `solve_inequality` — no BigArena growth.** `base_big` delta is 0 in every mode; `scratch` delta is 0 everywhere. `fu`/`diff`/`refine`/`solve_inequality` do grow Base nodes (7–9,985; 6–8,991; 2,998; 4,879), which is the expected promoted-result path, not `base_big` leakage.

**Why the three kernels leak.** Each binds the base BigArena explicitly and never uses the scratch one: `factor_z.rs:790` (`let big: &BigArena = &arena.base_big`), `roots.rs:367` (same, followed by `sturm_sequence` at `:378`), and `resultant.rs`'s subresultant/PRS path (`:44`, `:227`, `:335`). A `grep -c` over the three files returns **0** occurrences of `scratch_big` in each (7, 11 and 7 `base_big` occurrences respectively). Every non-inlineable coefficient, intermediate pseudo-remainder, Sturm evaluation and rational bound therefore calls `BigArena::push` on the append-only base pool. `factor_expr` reaches a factor kernel on the same base BigArena through `poly.factor(arena)` (`algebra.rs:573`); `apart` calls `factor_univariate_z` directly (`algebra.rs:1001`). The audit discards every return value (`std::hint::black_box`, `cross_bench.rs:4107-4117`); for these three kernels, because base-node and base-ext deltas are 0, none of the new entries is reachable from a promoted node at the end of the loop. The arena's `Vec` keeps its own `Arc` clone, so dropping the returned `Coeff8` does not free the slot. They are orphaned temporary state, not retained output. This is a memory-model gap: the only reclamation path these APIs could use is `scratch_big`/`scratch` via `reset_scratch`, and they never opt into it; `base_big.clear()` is all-or-nothing and invalidates every live base coefficient (`bigint.rs:412-417`). Making them use `scratch_big` naively would invalidate the returned `Coeff8` values when the scope exits; the model needs either owned return values or a region-scoped BigArena with a promotion step for the final result.

### 3.3 Scratch/ext reclamation and the `p0_arena_intern` zero-allocation proof

* **Scratch reclamation holds at audit scale.** `scratch node Δ = 0` in **all 60** leak rows, managed and unmanaged, `zym` and `zym-1t` (the 48 rules rows exercise scratch; the 12 algebra rows return Rust-owned values and show no scratch-node growth); `scratch_big` is 0 before and after all 60 rows; `scratch ext Δ = 0` in all 12 algebra rows; `base ext Δ = 0` in all 12 algebra rows. The rules rows do not record ext counters (`n/a`). The algebra ops show no ext-side-table growth and the three leaking kernels never allocate in `scratch_big`, so their zero ext/scratch-big values are non-growth checks; the reclamation exercise is the `refine`/generic ext test and the dedicated `scratch_big` reset test below.
* **The named tests pass.** `logs/cargo-test.log:64` `ext_scratch_entries_are_reclaimed ... ok` (asserts `scratch_ext_count() == 0` after 1,000 iterations, `crates/zym-core/tests/ext_and_assumptions.rs:515`); `:76` `scratch_big_arena_is_reclaimed_on_reset ... ok` (asserts `scratch_big.len() == 0` and `base_big.len()` unchanged after reset, `crates/zym-core/tests/layout_and_reproducibility.rs:424-425`); `:643` `refine_reclaims_scratch_ext_nodes ... ok`; `:679` `public_entry_points_reclaim_scratch ... ok`; `:626` `repeated_calls_do_not_accumulate_scratch_nodes ... ok`. These are green (`workspace.md:15`, cargo test exit 0).
* **The tests do not assert the property that fails.** `public_entry_points_reclaim_scratch` asserts `scratch_node_count() == 0` after every call (`crates/zym-rules/tests/rules_and_fu.rs:766`, `:768`, `:770`, `:778`, `:788`); it never inspects `base_big`. `scratch_big_arena_is_reclaimed_on_reset` explicitly asserts that `base_big` is *unchanged* by `reset_scratch` (`layout_and_reproducibility.rs:425`), which is the complement of the leak. No test asserts that `base_big` does not grow across rewrite calls. The green suite is therefore fully compatible with the measured base-BigArena leak.
* **`workspace.md` does not contain a separate scratch/ext reclamation row.** Its relevant entries are the release test suite PASS (`workspace.md:15`) and the `p0_arena_intern` PASS (`workspace.md:147`). The bench-scale scratch/ext numbers above come from the audit counters and the test log, not from a workspace.md line; I am not attributing a number to `workspace.md` that it does not contain.

**The zero-allocation proof.** `benches/p0_arena_intern.rs` installs a counting global allocator and, for each 1,000,000-iteration loop, resets the counter, enables tracking, runs `arena.add(Base, &[x, y])` or `arena.mul(Base, &[x, y])` on warmed cache hits, then loads `n` and asserts `assert_eq!(n, 0, "cache-hit add allocated {n} times")` (`benches/p0_arena_intern.rs:73-84`) and `assert_eq!(n, 0, "cache-hit mul allocated {n} times")` (`:87-99`). The exact allocation count is therefore **0 tracked heap allocations per 1,000,000 cache-hit calls**, for both `add` and `mul`. The bench does not print `n`; it panics if `n != 0`, so the recorded `workspace.md:147` result — **PASS (exit 0; zero-allocation assertions did not panic)** — is the proof, with criterion point estimates 229.72 ms (`add`) and 239.86 ms (`mul`) in `workspace.md:162`, `:175`. An ad hoc rerun of `cargo bench --bench p0_arena_intern` during this audit (not filed under `results-p5ab*`) exited 0, both `*_zero_alloc` cases completed without an assertion panic (point estimates 275.83 ms and 292.23 ms on the now-slower host, i.e. the allocation result reproduced even though the host was ~20% slower). The proof is narrow: it covers only the cache-hit `add`/`mul` interning path. It does not bound `factor_univariate_z`/`resultant`/`isolate_real_roots`, which push into `base_big` rather than taking the cache-hit path.

### 3.4 Phase 4.2 baseline

There is no Phase 4.2 peak-RSS baseline: `results-p42/` contains eight `.jsonl` files and **zero** `.time` files (I counted `find results-p42 -name '*.time' | wc -l` → 0), and `benchmark-2026-11-21-p42.md` has no memory section. The only prior reference values used here are the Phase 3.5 r5 figures for `fateman_zp` (36.4 MB) and `det_z` (23.7 MB), used in §3.1.

The Phase 4.2 leak audit is much narrower than the Phase 5B one. `results-p42/zym.jsonl` and `zym-1t.jsonl` contain **16 `audit_rules_leak` records per leg**, covering only `fu`, `simplify`, `cancel` and `diff` (4 ops × varying/non-varying × managed/unmanaged). Every one of those 32 records has `base_big` delta **0**. `results-p42` contains **no `audit_algebra_leak` records at all**, and no `refine`, `factor_expr`, `apart` or `solve_inequality` audit rows. The Phase 4.2 report reports `verify_p4.py` 407 records / 131 groups / **0 mismatches** (`benchmark-2026-11-21-p42.md:7`, `:124`) and never mentions the leak audit (`grep -ci leak` → 0). The earlier Phase 4 robustness audit is the same four ops and records `BigArena` constant at 810,031 (`benchmark-2026-11-20-p4.md:219-230`). Absolute BigArena sizes are not comparable across phases — the p42 rules audit starts at `base_big=772,053`, the p5ab full-suite rules audit at `894,212`, because the process history differs — so the comparison below is on deltas only.

The comparison is therefore clean but limited:

* The four ops Phase 4.2 did audit still pass: `fu`, `simplify`, `cancel`, `diff` all have `base_big` delta 0 in Phase 5B. Their base-node deltas are essentially unchanged (`fu` managed non-varying 7→7; `fu` varying 9,986→9,985; `diff` 6→6 and 8,991→8,991). No regression in the covered set.
* **All ten Phase 5B leak failures are on ops with no Phase 4.2 audit row**: `factor_univariate_z`, `resultant`, `isolate_real_roots`, `factor_expr`, `apart` (two libs each). They are newly detected coverage, not regressions against a previously passing identical audit. Whether the three algebra kernels already leaked in Phase 4.2 is **not determinable** from `results-p42`: there is no algebra-audit row and no Phase 4.2 source snapshot to hash against the Phase 5B manifest. Do not read the Phase 4.2 "0 mismatches" as a memory-safety result; it is checksum parity only.

### 3.5 Verification quality, kernel integrity, and run-window drift

**Checksum verification.** Full suite: `SUMMARY records=776 groups=181 mismatches=85 unverified_groups=10` (`results-p5ab/verification.md:5-7`). Parity gate: `SUMMARY records=238 groups=34 mismatches=3 unverified_groups=0` (`results-p5ab-parity/verification.md:5-7`); the brief adds that the parity verifier gave up after 3 rounds, and `unverified_groups=0` confirms the three mismatches are value differences, not missing legs. All three parity mismatches are the same `solve_poly_higher` / `quartic_irreducible` group, where the two zym legs agree with each other (`n=4;r0=0.534334339661;r1=1.849973556594;r2=nan;r3=nan`) and the symbolica/symengine/sympy legs produce the same different four-root set (`-1.827090915285`, `-1.338261212718`, `0.209056926535`, `1.956295201468`) (`results-p5ab-parity/verification.md:50-58`); no memory or leak case is involved. The parity gate covers `factor_z` including `swinnerton_dyer_s4` (`:28`), `factor_mpoly` (`:23-24`), `isolate_real_roots` (`:29-31`) and `resultant_z` (`:34-35`), all PASS.

**What the 85 mismatches do and do not mean for Section 3.** Exactly **30 of the 85** mismatch rows are `audit_*` rows, and every one of those is only an `rss_before_kb` / `rss_after_kb` text difference on the `zym-1t` leg (`results-p5ab/verification.md:207-236`). No `base_big`, base-node, scratch-node or scratch-ext value differs between `zym` and `zym-1t`. The other 55 mismatches are unrelated cases (`ops`, numeric roots, etc.). The memory JSONL's 46 records are explicitly **not** cross-leg verified — "used for peak-RSS context only" because each memory run is a separate single-process invocation (`score_p5ab.py:2537-2539`, `scorecard.md:76`) — but the arithmetic check in §3.2 shows their `base_big` deltas reproduce the full-suite deltas exactly, which is the useful cross-check.

**Kernel integrity: PASS — no `crates/**` file changed after the pre-session manifest.** I ran the named check:

```text
$ find crates -type f \( -name "*.rs" -o -name "*.wgsl" \) | sort | xargs sha256sum > /tmp/sec3/kernel-hashes-current.txt
$ diff -u benchmarks/compare/results-p5ab/kernel-hashes-before.txt /tmp/sec3/kernel-hashes-current.txt
$ echo $?
0
$ wc -l benchmarks/compare/results-p5ab/kernel-hashes-before.txt /tmp/sec3/kernel-hashes-current.txt
  135 benchmarks/compare/results-p5ab/kernel-hashes-before.txt
  135 /tmp/sec3/kernel-hashes-current.txt
  270 total
```

The `diff` exited 0 with 135 hash lines on both sides and no changed, added or removed entries. A second check over **all** files under `crates/`, `find crates -type f -newer benchmarks/compare/results-p5ab/kernel-hashes-before.txt | wc -l`, printed **0** (142 files: 130 `.rs`, 5 `.wgsl`, 7 `Cargo.toml`; the `.rs`/`.wgsl` subset is the 135 hashed files); the newest `crates/**` source mtime is 2026-11-21 21:31:50 (+0800) (`crates/zym-factor/src/factor_mpoly.rs`), 71 minutes before the manifest's 22:43:17. This agrees with `scorecard.md:637` (`kernel_integrity pass checked=135 changed=0 added=0 removed=0`, `kernel_edits=0` at `:91`) and `workspace.md:207` (`KERNEL_EDITS: none`). The measured `cross_bench` binary has mtime 2026-11-22 08:00:20, after the last source mtime and before the 08:24–08:25 memory runs, so the audit binary was not stale relative to the hashed sources.

**Run-window drift: the brief's `-1 / -1 / -1` values are not in the artifacts.** The brief supplies `start=-1, mid=-1, end=-1` ms. No drift artifact under `results-p5ab` contains those values. `drift.tsv` records `probe 2.959606`, `start 2.944538`, `mid 2.983300`, `end 3.472220` ms (timestamps 2026-11-21T16:06:24Z through 2026-11-22T00:25:00Z); `scorecard.md:655-660` reports the same four rows. End/start is `3.472220 / 2.944538 = 1.179207` (17.92% slower), below the 1.5 drift-flag threshold (`score_p5ab.py:79`). I used the file values. If the `-1`s were intended as a sentinel for "probe not measured", that sentinel is contradicted by the four recorded samples; no artifact supports `-1`.

**Net finding for the memory model.** Peak RSS is bounded where the run gates it (`fateman_zp` at 35.089844 MB), scratch and scratch-big reclamation work (0 deltas, named tests green), and the cache-hit interning path is allocation-free (0 allocations per 1M `add`/`mul`). The base-region `BigArena`, however, has no reclamation for values allocated by exact algebra kernels. `factor_univariate_z`, `resultant` and `isolate_real_roots` (Sturm) each retain net +92,612 / +275,294 / +19,347,081 BigArena entries per 1,000 calls and never route them through `scratch_big`; `factor_expr` and `apart` inherit the same path. `isolate_real_roots` alone adds 3.26 GiB of RSS per 1,000 calls and drives the audit process to a 6.63 GiB peak. The Phase 5B gate records ten managed-row failures; it does not gate the 6.79 GB process peak because only `fateman_zp` has a cap. The gate gap is structural: `memory_pass` only considers capped rows, and the LEAK gate only considers `base_big` on managed rows, so neither sees the `audit_algebra_leak` peak or the 0–14,973-node Base growth. An absolute cap on `audit_algebra_leak` RSS, or a per-op `base_big` budget, would turn the 6.79 GB result into a failed gate rather than an informational row.

## 4. Prioritized Optimization and Fix Backlog (P0/P1/P2) before Phase 5C (zym-calculus)

**How this list was derived.** The Phase 5A/5B scorecard is **FAIL**: 17 of 18 gates pass, one fails (G03), none is missing; `leak_audit` fails 10 of 60 rows and `checksum_verification` reports 85 mismatch legs across 56 of 181 groups, plus 10 unverified groups (`scorecard.md:1-3`, `:632`, `:638`; `verification.md:199-288`). Full verification reports `records=776 groups=181 mismatches=85 unverified_groups=10` (`verification.md:7`); the isolated pass reports `2055/72/32/1`; the one-process-per-tag parity pass reports `238/34/3/0` (`results-p5ab-parity/verification.md:5-7`). Drift is 2.944538 → 2.983300 → 3.472220 ms, end/start 1.1792, below the 1.5 flag (`drift.tsv:2-4`; `score_p5ab.py:79`). The kernel tree is unchanged: `KERNEL_EDITS: none` (`workspace.md:207`), `checked=135 changed=0 added=0 removed=0` (`scorecard.tsv` kernel_integrity row). I re-derived all 18 gate ratios against the Phase 4.2 records the scorer actually uses (read-only Python over `results-p42-isolated/{zym,zym-1t}.jsonl` plus `results-p42/*.jsonl`, applying the selector and fallback rules at `score_p5ab.py:1490-1517`); **only G07 exceeds 1.15× its Phase 4.2 baseline (1.3507×)**; the next is G01 at 1.1045×.

P0 contains one wrong answer and five leaking operations (10 managed leak rows). There is **no genuine performance-gate P0**: the sole scored gate failure, G03, is not measurement-stable and is handled as P2-1, not as kernel work. Of the 85 full-suite checksum mismatch legs, 82 are comparison-policy artifacts and 3 are the one wrong answer (P0-1); the breakdown is given in P2-2.

---

### P0 — must be closed before Phase 5C

#### P0-1 · `solve_poly_higher` returns non-roots for the irreducible quartic (wrong answer)

- **What.** For `x^4+x^3-4x^2-4x+1`, zym reports `n=4;r0=0.534334339661;r1=1.849973556594;r2=nan;r3=nan`. Symbolica, SymEngine and SymPy all report `n=4;r0=-1.827090915285;r1=-1.338261212718;r2=0.209056926535;r3=1.956295201468`. The two zym values are not roots: `p(0.534334339661) = -2.045312825124` and `p(1.849973556594) = -2.045312825117`, while the reference roots give `|p| ≤ 8.5e-12` and sum to exactly −1.0 (my recomputation from the polynomial coefficients). The case note itself says "four distinct real roots" (`examples/cross_bench.rs:3515`), so the two NaNs are also wrong.
- **Why (the number).** This single case produces 3 of the 85 full-suite mismatch legs (`flags.tsv:103-105`), the same 3 legs in the isolated pass (`scorecard.md` isolated checksum table), and **all 3 of the parity gate's mismatches** (`results-p5ab-parity/verification.md:50,56-58`) — parity is 238/34/3/0 only because of it. In an ad hoc fresh-process replay outside the filed evidence, `./target/release/examples/cross_bench --only-case solve_poly_higher --tag section4-quartic-check` reproduced the exact checksum (the quartic row printed the same four values).
- **Where.** Case construction `examples/cross_bench.rs:3491-3526`; quartic closed form `crates/zym-poly/src/roots.rs:801` (`ferrari_roots`, `let big: &BigArena = &arena.base_big` at `:802`); numeric extraction `examples/cross_bench.rs:1156-1173` (`root_numeric_value`) and the NaN encoding in `roots_checksum_fixed` at `:1178`. The audit localized the failure to this path but did **not** bisect formula vs evaluator.
- **Expected effect.** The 3 full-suite and 3 isolated quartic legs go green and the parity gate moves from 3 mismatches to 0; full checksum mismatches drop 85 → 82 immediately, and this case stops being the only genuine numeric disagreement in the suite.
- **Effort.** M — add a Ferrari/resolvent regression test that asserts all four roots at 1e-10 before touching the path.

#### P0-2 · `isolate_real_roots` appends 19,347,081 unreachable BigVals per 1,000 calls (3.42 GB)

- **What.** Every non-inline big intermediate in `isolate_real_roots` is routed through the append-only `arena.base_big` (`roots.rs:367`; `dense_coeffs_in` also binds it at `:125-126`) and never touches `scratch_big`. `reset_scratch` clears only the scratch region and `scratch_big` (`arena.rs:1565-1568`); `BigArena::push` appends unconditionally (`bigint.rs:376-385`). A managed pass of 1,000 calls therefore appends 19,347,081 entries; the immediately following unmanaged pass appends exactly another 19,347,081 while base nodes stay at 127,648 (`zym.jsonl:170-171`), which proves both batches are unreachable garbage rather than interned results.
- **Why (the number).** `scorecard.tsv:514-515` (zym) and `:520-521` (zym-1t) record `base_big_delta=19347081` with managed RSS deltas of +3,419,108 and +3,419,116 kB; `flags.tsv:6,11`. The fresh memory run `memory/audit_algebra_leak.jsonl:5-6` moves 742,793 → 20,089,874 → 39,436,955 with `scratch_big` 0 throughout and +19,347,081 each time; `memory/audit_algebra_leak.time` peaks at 6,957,284 kB (6,794.22 MiB in `scorecard.md`). The per-call count is identical from a different starting offset (~181 B/entry), so it is deterministic, not host drift; the leak metric is an arena length, not a timing.
- **Where.** `crates/zym-poly/src/roots.rs:367`; push/reset as above; gate `score_p5ab.py:1105-1107,1123-1125`.
- **Expected effect.** Managed `base_big_delta` becomes 0, closing 2 of the 10 leak rows; the 3.42 GB per 1,000 calls disappears and the audit run's 6.79 GB peak falls to the per-call working set. Timing should stay neutral (the op costs 10.9–12.3 s per 1,000 calls; the leak is allocation, not compute) — confirm with the same audit case.
- **Effort.** M — route the intermediates through `scratch_big` and promote only returned interval coefficients into base.

#### P0-3 · `resultant` appends 275,294 unreachable BigVals per 1,000 calls (44 MB)

- **What.** `resultant_univariate` → `resultant` → `mul` → `mul_johnson` does its coefficient accumulation with `&arena.base_big` (`johnson.rs:217`; also `:230-231`, `:234`), again with no scratch scope; 1,000 managed calls retain 275,294 non-inline `Coeff8` values (275.294/call).
- **Why (the number).** `scorecard.tsv:516-517` (zym) and `:522-523` (zym-1t) record `base_big_delta=275294` with managed RSS +44,244 kB; `flags.tsv:7,12`. The fresh memory run moves 192,205 → 467,499 → 742,793 (`memory/audit_algebra_leak.jsonl:3-4`), the same 275,294 twice from a different offset. An ad hoc in-session `--only-case audit_algebra_leak` run (not filed under `results-p5ab*`) gave the same 275,294 from `base_big=192205`, and the resultant itself is 40 bits (inside the 62-bit inline range), so no retained value is a result.
- **Where.** `crates/zym-poly/src/mul/johnson.rs:217,230-234`; call chain `resultant.rs:305,335 → :70/:81 → mul_johnson` (`johnson.rs:170`); harness loop `examples/cross_bench.rs:4096-4119`.
- **Expected effect.** Managed delta 0 and 2 leak rows close; ~44 MB per 1,000 resultants removed. Like P0-2, this is a scratch-arena fix, not a change to the Johnson algorithm.
- **Effort.** M — thread a scratch `&BigArena` through the Johnson accumulation and promote the final coefficients.

#### P0-4 · The factorization path leaks 92,612 (`factor_univariate_z`) and 35,235 (`factor_expr`) BigVals per 1,000 calls — one plumbing fix closes both

- **What.** Both entry points descend into `zym-factor`, which takes `&arena.base_big` at every big-coefficient step (`factor_z.rs:789-790` for `factor_univariate_z`; `factor_mpoly.rs:966-967` for the multivariate path reached from `algebra.rs:537-573`). Managed mode's `reset_scratch` clears only `scratch_big`, so the per-call appends are permanent. A second identical pass adds exactly 92,612 / 35,235 again with zero new base nodes (`zym.jsonl:166-167`; `zym-1t.jsonl:166-167`; `memory/audit_algebra_leak.jsonl:1-2`; `memory/audit_rules_leak.jsonl:19-20`), proving unreachability.
- **Why (the number).** `factor_univariate_z`: 92,612 per 1,000 calls (92.6/call), managed RSS +16,284 kB (zym) / +16,848 kB (zym-1t); `factor_expr`: 35,235 per 1,000 calls (35.2/call), managed RSS +2,708 / +2,980 kB (`scorecard.tsv:512-513,518-519` and `:534-535,558-559`; `flags.tsv:4,5,9,10`). The same fix covers both because the whole exact-factor layer has **100 `arena.base_big` uses and 0 `scratch_big` uses** in `crates/zym-factor/src` + `crates/zym-poly/src` (I ran the count: 100 and 0). No p42 record exists for either op, so this is a new Phase 5B call path, not a regression.
- **Where.** `crates/zym-rules/src/algebra.rs:537-573`; `crates/zym-factor/src/factor_z.rs:789-790`; `crates/zym-factor/src/factor_mpoly.rs:966-967`; arena reset `crates/zym-core/src/arena.rs:1565-1568`.
- **Expected effect.** Four leak rows close; ~16–17 MB plus ~2.7–3.0 MB per 1,000 calls of each op removed. Because Phase 5C will call factorization repeatedly in long-lived sessions, this is the item that stops memory growing monotonically across a calculus workload.
- **Effort.** L — introduce a scratch `BigArena` parameter through the factorization API and promote only the surviving factor coefficients; the 100 call sites are mechanical but broad.

#### P0-5 · `apart` appends 2,232 unreachable BigVals per 1,000 calls

- **What.** `apart` binds `let big = &arena.base_big` (`algebra.rs:941`) and runs the dense-polynomial/GCD/factorization intermediates in the Base region (`base_region()` at `:943`, `intern_int` at `:896`, result at `:1056`) with no `ScratchScope`. A managed pass appends 2,232 entries; the following unmanaged pass appends another 2,232 with **zero new base nodes**, which is what makes them demonstrably unreachable.
- **Why (the number).** `scorecard.tsv:524-525` (zym) and `:548-549` (zym-1t) record `base_big_delta=2232` with managed RSS +2,044 / +2,060 kB; `flags.tsv:3,8`. The fresh memory run moves 70,470 → 72,702 → 74,934 (`memory/audit_rules_leak.jsonl:21-22`), with base nodes 62,008 → 77,007 → 77,007. The managed row also interns 14,973 base nodes; the leak gate is the 2,232 base_big entries, and those are the ones that repeat identically with no new nodes.
- **Where.** `crates/zym-rules/src/algebra.rs:896,940-943,1056`.
- **Expected effect.** Two leak rows close; the managed delta becomes 0. This is the smallest leak by volume but the same gate, so it is required for `leak_audit` to pass.
- **Effort.** S–M — the smallest of the five fixes, but it still needs a scratch arena plus promotion at the return path.

**P0 exit criterion.** With P0-1 through P0-5 closed, the leak gate moves from `rows=60 fails=10` to `fails=0`, the parity gate moves to 0 mismatches, and the only remaining full-suite checksum legs are the 82 comparison-policy artifacts of P2-2. No P0 item requires changing a numerical algorithm; four are arena plumbing and one is a quartic closed-form/evaluator bug.

---

### P1 — gates that pass but are worse than the Phase 4.2 baseline, and reference ratios that moved the wrong way

The following table uses the Phase 4.2 records the scorer selects (`results-p42-isolated/zym.jsonl`, with `results-p42/{flint,symengine,numpy,symbolica}.jsonl` as the fallback for reference legs, exactly as `score_p5ab.py:1494-1497` does). "Rel" is current ratio ÷ p42 baseline ratio.

| Gate | Case | Current | Phase 4.2 baseline | Rel | Target | Verdict |
|---|---|---:|---:|---:|---:|---|
| G07 | `fateman_z` d=10 | 1.0152 | 0.7516 | **1.3507** | ≤1.5 | pass, but the only gate >1.15× |
| G01 | `det_z` n=8 | 1.5841 | 1.4342 | 1.1045 | ≤2.0 | pass, reference ratio 1.5841 vs p42 scorecard 1.41 |
| G02 | `det_z` n=16 | 1.6638 | 1.7019 | 0.9776 | ≤2.0 | pass, reference ratio 1.6638 vs 1.62 |
| G06 | `fateman_z` d=8 | 1.2217 | 1.1334 | 1.0779 | ≤1.5 | pass, reference ratio 1.2217 vs 1.19 |
| G10 | `diff_nested` order-2 | 0.9878 | 1.0016 | 0.9862 | ≤1.5 | pass, reference ratio 0.9878 vs 0.98 |
| G18 | `bigint_mul` 131072 | 1.2124 | 1.1913 | 1.0177 | ≤1.5 | pass, reference ratio 1.2124 vs 1.15 |

The five absolute gates are all faster than their p42 records, so none is a P1 item: rel = 0.533 (G11), 0.284 (G12), 0.486 (G13), 0.505 (G14) and 0.504 (G15).

#### P1-1 · G07 `fateman_z` d=10 is the only gate above 1.15× its Phase 4.2 baseline (1.3507×)

- **What.** The gate itself passes: 0.425631 / 0.419270 = 1.0152 against the ≤1.5 target (`scorecard.tsv:78`). The scorer's `gate-regression-g07` flag compares that 1.0152 with a mixed Phase 4.2 baseline of 0.7516 (p42 isolated zym 0.641394 ÷ p42 **full-suite** flint 0.853368), producing 1.3507 (`flags.tsv:2`, `score_p5ab.py:1490-1517`).
- **Why (the number).** The flag is a baseline-comparability artifact, not a kernel regression: (i) P5AB's isolated zym d=10 is **0.6636×** the p42 isolated zym record (0.425631 / 0.641394), i.e. 33.6% faster; (ii) like-for-like full/full is 0.7157 (0.309586 / 0.432555) vs p42's 0.7032 (0.600124 / 0.853368) = **+1.78%**, well inside the 15% band; (iii) the claimed cold-pool cause (isolated `--only-case fateman_z` omitting `fateman_zp`) did not reproduce: a follow-up ad hoc measurement outside the filed evidence measured `fateman_z` alone at d=10 0.379466 ms and `fateman_zp,fateman_z` at 0.385608 ms — the prefix was 1.6% **slower**, not ~30% faster — and the ad hoc 0.379466 vs the recorded full-suite 0.309586 is 1.226, matching the drift-scaled 1.215. What remains is an arm-wide transient: the recorded isolated zym arm's five d=10 minima are 0.425631–0.473491 (the worst is 11.2% above the best) and the whole arm ran 08:08:12–08:08:19, while flint's best file is timestamped 08:08:29, about 16 s after zym's 08:08:13 best file.
- **Where.** `score_p5ab.py:1490-1517` (fallback plus `REG_RATIO=1.15`), `run_p5ab_isolated.sh:22-46` (`FAMILIES` has no `fateman_zp`), `results-p5ab-isolated/zym.fateman_z.run{1..5}.jsonl`, `results-p5ab-isolated/flint.fateman_z.run{1..5}.jsonl`, `results-p5ab/zym.jsonl` (full-suite 0.309586 ms).
- **Expected effect.** Re-run the zym and flint arms interleaved in one window and score the regression like-for-like; the flag should clear at ≤1.15× (the full/full residual is +1.78%) with no kernel change. If the isolated zym arm still sits at ~0.4256 after interleaving, the residual is a ~12% isolated-only cost worth one targeted investigation; if it returns to ~0.38, retire the flag.
- **Effort.** S–M.

#### P1-2 · Five reference ratios moved 0.8–12.4% against the p42 scorecard; none is actionable as kernel work

- **What.** Compared with the p42 §1 gate table, G01 1.5841 vs 1.41 (+12.4%), G02 1.6638 vs 1.62 (+2.7%), G06 1.2217 vs 1.19 (+2.7%), G18 1.2124 vs 1.15 (+5.4%), and G10 0.9878 vs 0.98 (+0.8%). All still pass, and against the p42 **records** the relative moves are 1.1045×, 0.9776×, 1.0779×, 1.0177× and 0.9862× — i.e. every one is below 1.15×.
- **Why (the number).** The p42 doc's two-decimal gate values are rounded and, for several gates, not reproducible from the filed p42 runs (see P2-3). The current ratios are measured on a host whose scalar probe moved 2.944538 → 3.472220 ms (+17.9%) during the run, so 0.8–12.4% is within the demonstrated window noise. No kernel path is implicated: the same cases are 0.48–0.55× the p42 isolated zym times in the isolated table (`scorecard.md:471-550`, e.g. det n=8 0.5144×, n=16 0.4996×, fateman d=8 0.5532×).
- **Where.** `scorecard.tsv` GATE rows; `docs/compare/benchmark-2026-11-21-p42.md:13-36`; p42 records under `benchmarks/compare/results-p42*/`.
- **Expected effect.** A same-window re-measure (one drift probe on each side) either confirms noise or exposes one real cost; either way it freezes the Phase 5B exit numbers that Phase 5C will be compared against. No kernel change unless a ratio reproduces above 1.15×.
- **Effort.** S.

**Why G03, G04 and G12 are not P1 items.** G03's recorded 1.7191 is worse than the p42 doc's 1.39, but the p42 record itself gives 1.6418 for the same gate (0.395978 / 0.241189), and G03's clean-window values are 1.3892 (full suite, recorded) and 1.4066 (ad hoc fresh process, not filed) — the recorded fail is a window artifact (P2-1). G04's 1.0400 is 1.169× the p42 doc's 0.89 but 0.915× the p42 record's 1.1368 (1.058394 / 0.930992). G12's 0.325837 is 1.253× the p42 doc's 0.26 ms but 0.284× the p42 isolated record (1.145953) and 0.174× the p42 full record (1.87155). Those are baseline-provenance problems (P2-3), not kernel regressions, and they do not justify a P1 code item.

---

### P2 — coverage, measurement hygiene and harness gaps

#### P2-1 · G03 and the isolated gate protocol are not measurement-stable

- **What.** G03 is scored from the minimum of five fresh-process isolated runs: zym `det_z` n=32 minima are 0.219318, 0.214098, 0.283477, 0.446961 and 0.251728 ms (2.0876× spread), while flint is 1.0105× and zym-1t 1.0604×. The minimum, 0.214098, against flint's 0.124542 gives 1.7191 and fails the 1.5 target (`scorecard.tsv:74`). The same binary measures 1.3892 in the full suite (0.173363 / 0.124792, checksum 129 in both legs); an ad hoc fresh-process run outside the filed evidence measured 1.4066 (0.175186 / 0.124542). I also ran an ad hoc `./target/release/examples/cross_bench --only-case det_z --tag section4-g03-check` (not filed under `results-p5ab*`): n=32 gave min 0.269582, median 0.317891, max 0.839802 (3.1× max/min) → 2.1647 against the gate's flint reference, while n=8 and n=16 were 52% and 25% slower than the recorded full-suite rows and n=96/n=128 were 10%/4% faster — a size-dependent slow window, not a uniform kernel slowdown. Checksum 129 matched in every case.
- **Why (the number).** Across the recorded full-suite and isolated measurements plus two ad hoc fresh runs outside the filed evidence, the same n=32 ratio spans 1.39–2.16; the 1.5 target sits inside that range. A gate whose verdict changes with the window cannot be used either to pass or to fail the kernel, and it is one of the reasons the report is FAIL, alongside the real leak-audit failure.
- **Where.** `run_p5ab_isolated.sh:22-46` (sequential arms, five runs, no interleaving); `score_p5ab.py:80` (`MIN_ISOLATED_RUNS=5`), gate selection at `:1382`; `scorecard.tsv:74`; `results-p5ab/{zym,flint}.jsonl` (full-suite 0.173363 / 0.124792 ms).
- **Expected effect.** Interleave zym and reference launches in the same window, raise the run count for parallel-prime gates (n=32 `det_z` is parallel above `SIMD_LU_MIN_DIM=24`, `det.rs:284,308,479`), and use a median of per-run ratios or reject windows whose within-arm spread exceeds 1.25×. Then G03 either lands at its stable 1.39–1.41 (pass, and the false FAIL disappears) or consistently exceeds 1.5 and becomes a real P0/P1 item with a reproducible number.
- **Effort.** S.

#### P2-2 · 82 of the 85 checksum mismatch legs compare things that are not answers

- **What.** Parsing `flags.tsv` and normalizing numeric pairs to float at 1e-9 relative, the 85 full-suite legs break down as: 30 `rss_*`-only (e.g. `rss_before_kb: '479664' != '406172'`), 21 metric-count keys (`ops`, `instrs`, `primes`; e.g. `ops: '6997' != 'na'`), 17 float-formatting-only (e.g. `j0: '2.414667578355e0' != '2.414667578355e+00'`; same value), 10 schema-key differences (`v2: missing from zym`; `inputs`/`outputs: missing from reference`; `backend: missing from zym`), 4 `jit_bode_50stage` rows whose only substantive difference is a denormal `iml` (`-0.000000000000e0` vs `-1.942951260672e-294`) plus e-notation on other keys, and 3 genuine quartic legs (P0-1). The counts sum to 85; the 86th `checksum_mismatch` flag is the isolated summary. `mismatch_keys=236`; the isolated pass has 32 mismatches over 72 groups with the same classes.
- **Why (the number).** Phase 4.2 reported 407 records / 131 groups / **0** mismatches (`docs/compare/benchmark-2026-11-21-p42.md:124`), while P5AB reports 776/181/**85**. The jump is a policy change, not 85 new correctness failures: `rss_*` is recorded as unclassified (the key sets at `score_p5ab.py:110-116` omit it) and compared as exact text at `:505-509`, floats are compared as strings, and reference-only keys are counted. Only the quartic legs contain a value disagreement.
- **Where.** `score_p5ab.py:110-116,505-509,568`; `verify_p5ab.py`; `flags.tsv`.
- **Expected effect.** Declare a per-case answer-key whitelist (roots, coefficients, discriminants, intervals), normalize floats before comparison, treat `rss_*` as memory metadata, and mark `ops`/`instrs`/`slots`/`primes`/`inputs`/`outputs`/`backend` informational. Then 82 legs stop being counted; after P0-1 the `checksum_verification` health row can pass on substance instead of staying red on formatting.
- **Effort.** S–M.

#### P2-3 · Baseline provenance: the Phase 4.2 doc, the Phase 4.2 records and the scorer disagree

- **What.** `results-p42-isolated/` contains only `zym.jsonl` and `zym-1t.jsonl` (112 records; I listed the directory), so `score_p5ab.py:1494-1497` silently falls back to p42 **full-suite** reference legs. Every ratio baseline is therefore isolated zym ÷ full reference — exactly the G07 problem. The p42 doc's gate numbers are also not reproducible from the filed records: `det_z` n=32 336 µs vs p42 isolated 395.978 µs / full 326.055 µs; n=48 830 µs vs 1,058.394 / 848.336; `fateman_z` d=10 550 µs vs 641.394 / 600.124; JIT 65k 0.26 ms vs isolated 1.145953 / full 1.87155. Current gates are best-of-five while the p42 isolated baseline is a single record — the scorer documents this asymmetry at `score_p5ab.py:2525-2527`. The p42-isolated producer script is also absent: I listed the eight `benchmarks/compare/*.sh` files and none generates `results-p42-isolated/`.
- **Why (the number).** These mismatches directly create or hide gate results: G07's 1.3507 becomes +1.78% like-for-like; G04's 1.169 against the doc becomes 0.915 against the record; G12's 1.253 against the doc's 0.26 becomes 0.284 against the isolated record. Without pinning the baseline, the same gate can be called a regression or an improvement depending on which p42 artifact is consulted.
- **Where.** `score_p5ab.py:1345,1494-1497,2525-2527`; `results-p42-isolated/`; `docs/compare/benchmark-2026-11-21-p42.md:13-36,88-113`; `benchmarks/compare/*.sh`.
- **Expected effect.** Record, per gate, the exact p42 file/tag/params/min used, label mixed-mode baselines explicitly, and either collect p42 isolated reference arms or compare like-for-like (full/full). Then G07's flag resolves without kernel work, and Phase 5C gets a reproducible comparison point.
- **Effort.** M.

#### P2-4 · Coverage: 10 unverified groups, 96 new cases without baseline, gmpy2 absent from the isolated leg

- **What.** The 10 unverified checksum groups are all "no zym record": `ac_replace_sum {}`, `rules_cancel {}`, `solve_univar {}` and several `trig_*`/`simplify` defaults on SymEngine, `fateman_zp` d=8 and d=12 (only SymPy ran those sizes; zym ran d=10/15/20), `jit_eval_large_dag` eval on SymEngine, and `simplify_nontrig_fastskip`. There are 135 full-suite skipped records and 430 isolated skipped records (`scorecard.md` metadata), `isolated_records_gmpy2=0`, 96 `cases_new_without_baseline`, 68 `mcase_new_without_baseline`, and 75 zero-byte isolated JSONL files (I counted with `find results-p5ab-isolated -name '*.jsonl' -size 0 | wc -l`).
- **Why (the number).** Ten cases therefore have a reference value but no zym value to compare; 96 new cases have no p42 ratio guard (most rely on checksums, and only the leak cases have a hard gate). The new Phase 5B kernels (factor, resultant, roots, apart) are exactly the ones Phase 5C will build on, so the absence of baseline gates is a coverage hole, not just bookkeeping.
- **Where.** `scorecard.md` "Unverified checksum groups" and metadata rows; `run_p5ab_isolated.sh:22-46`; `flags.tsv` checksum-unverified rows.
- **Expected effect.** Align the case matrices (either add the zym arms or mark the reference-only variants out of scope), add a gmpy2 isolated leg or drop it from the tag contract, and promote 2–3 new cases (`factor_z`, `isolate_real_roots`, `resultant`, `solve_poly_higher`, `apart`) to gates with thresholds. The 10 unverified groups go to 0 and the new kernels get a regression guard.
- **Effort.** M.

#### P2-5 · Drift reporting and absolute-gate fragility

- **What.** The run's drift series is probe 2.959606, start 2.944538, mid 2.983300, end 3.472220 ms; end/start 1.1792, below the 1.5 flag (`drift.tsv:2-4`, `score_p5ab.py:79`). The absolute gates have no per-gate drift normalization: G13 is at 70.5% of its 6.5 ms target and G14 at 73.2% of its 3.8 ms target (only 29.5% and 26.8% headroom), so a drift of the same order as the measured 17.9% consumes much of the margin. The task summary supplied with this section records `start=-1, mid=-1, end=-1`; no `-1` drift value appears in `drift.tsv` or `scorecard.tsv`, and `run_p5ab_drift.sh:49-52` rejects non-numeric probe output. Either the summary is stale or a separate path emits a sentinel that would silently disable drift checking.
- **Why (the number).** A 1.1792 host ratio is below the current flag but is large compared with G13/G14's ~27–30% headroom; the report cannot distinguish a kernel regression from host drift at that margin. Carrying two different drift values (the files' 2.94/2.98/3.47 and the summary's −1/−1/−1) makes the absolute verdicts unauditable.
- **Where.** `drift.tsv`; `run_p5ab_drift.sh`; `score_p5ab.py:79`; `scorecard.md:651-659`; gate rows G11–G15.
- **Expected effect.** Record a probe immediately before and after each absolute gate, normalize by the probe or lower the flag threshold for absolute runs (e.g. 1.10), and make a missing/negative probe a hard error. Then absolute-gate verdicts survive host drift and the report has one drift number.
- **Effort.** S.

#### P2-6 · Thread-count and reference-version metadata are incomplete

- **What.** The scorecard metadata says `logical_cores | missing`, `threads_zym | host default (count not recorded)`, and `threads_source | tag contract only` (`scorecard.md:92-95`); `reference_versions_missing` lists flint, sympy, numpy and gmpy2 (`scorecard.md:35`). I confirmed the host is 16 logical cores with `RAYON_NUM_THREADS` unset (`nproc` → 16; `echo ${RAYON_NUM_THREADS:-<unset>}` → `<unset>`).
- **Why (the number).** G03's variance is on the parallel-prime `det_z` path, whose pool width is `available_parallelism`/`RAYON_NUM_THREADS` (`crates/zym-core/src/parallel.rs:278-290`); a run on 16 threads and a run on 8 are indistinguishable in the current metadata, and an unpinned Rayon version could change the width. Missing reference versions make a future ratio change unattributable to a reference upgrade.
- **Where.** `scorecard.md:35,92-95`; `workspace.md`; `crates/zym-core/src/parallel.rs:278-290`.
- **Expected effect.** Record `nproc`, `RAYON_NUM_THREADS`, logical/physical cores and every reference version in `workspace.md` and the scorecard metadata; Phase 5C runs become reproducible and G03-class variance becomes attributable.
- **Effort.** XS.

#### P2-7 · Memory gates: the leak audit has no limit and the memory checksums are not cross-verified

- **What.** `audit_algebra_leak` peaks at 6,794.22 MB with `limit_mb = none`; `audit_rules_leak` is 18.07 MB with no limit; `fateman_zp` is 35.09 MB against a 45 MB limit (78% used, 9.91 MB headroom); `memory_checksums_not_cross_verified=46` (`scorecard.md` memory table and metadata).
- **Why (the number).** The 6.79 GB peak is the symptom of the P0 leaks; with no limit, a future leak can grow until the process or the host fails instead of failing a gate. The 46 memory records are used for peak-RSS context only, so a memory run that produced different answers from the full suite would not be caught.
- **Where.** `scorecard.md` "Memory" section; `results-p5ab/memory/*.time`; `score_p5ab.py` memory handling.
- **Expected effect.** Set a post-fix peak-RSS limit for the two audit cases (derived from the measured post-fix peak, not "none") and cross-check the 46 memory checksums against the full-suite values. Then leaks fail early and the memory evidence is verified, not just correlated.
- **Effort.** S.

#### P2-8 · `cargo fmt --all --check` fails, entirely in the benchmark harness

- **What.** The workspace gate records `cargo fmt --all --check` as **FAIL** (exit 1) (`workspace.md:76-82`); the log contains 13 diffs, all in `examples/cross_bench.rs` (`:837,977,1443,3164,3208,3231,3372,3415,3610,3663,3744,3980,4088`). The corresponding health row is `cargo-fmt-all-check | fail` (`scorecard.md` Health).
- **Why (the number).** It is a recorded health fail in the verdict, and none of it touches a library kernel — it is formatting in the Phase 5B harness additions.
- **Where.** `examples/cross_bench.rs`; `logs/cargo-fmt-check.log`.
- **Expected effect.** Running `cargo fmt --all` clears one health fail with no timing, checksum or memory effect; it removes a red row that currently competes for attention with the real P0s.
- **Effort.** XS.

#### P2-9 · The `numerical_roots` deg20 maxres calibration is still a scorer override rather than a spec value

- **What.** The scorecard carries a `SPEC_DEFECT` note: `deg20 < 1e-8` (numpy `< 1e-7`) is necessary because no f64 root of `x^20−55x^16+…` can reach 1e-10 at the nearest double to √5; observed floors are 8.95e-10 (zym), 4.58e-10 (flint/sympy), 3.53e-10 (symbolica), 6.19e-8 (numpy). The limits are encoded in `score_p5ab.py:86-99` (`MAXRES_LIMITS`, `MAXRES_LEG_LIMITS`), and `maxres_threshold` passes 24/24 legs.
- **Why (the number).** The override is a permanent caveat attached to every scorecard; 24 legs pass only because the scorer silently relaxes the published threshold. A Phase 5C reader comparing maxres across phases needs the calibrated value in the spec, not in a per-run exception.
- **Where.** `score_p5ab.py:86-99`; `scorecard.md` metadata `spec_defect_maxres`; `examples/cross_bench.rs` numerical_roots case.
- **Expected effect.** Move the calibrated limits into the benchmark spec (deg10 < 1e-10; deg20 < 1e-8, numpy < 1e-7) and keep the SPEC_DEFECT text as provenance. No measurement changes; the recurring caveat disappears.
- **Effort.** XS.

---

### Kernel integrity and change surface

This audit changed **no library kernel**. The before/after manifests are identical: I ran `diff -q benchmarks/compare/results-p5ab/kernel-hashes-before.txt benchmarks/compare/results-p5ab/logs/kernel-hashes-current.txt` (exit 0, no output) and `sha256sum -c benchmarks/compare/results-p5ab/kernel-hashes-before.txt` (135 × `OK`, 0 `FAILED`); `workspace.md:207` records `KERNEL_EDITS: none`, and the scorecard's `kernel_integrity` row is `checked=135 changed=0 added=0 removed=0`. The audit's changes are confined to the measurement layer: `examples/cross_bench.rs` (the Phase 5B cases and the `audit_algebra_leak`/`audit_rules_leak` harness; its 13 pending formatting diffs are P2-8), the Phase 5A/5B runners `benchmarks/compare/run_p5ab.sh`, `run_p5ab_isolated.sh`, `run_p5ab_drift.sh`, `run_p5ab_memory.sh` and `run_p5ab_parity.sh`, the scoring/verification scripts `score_p5ab.py`, `verify_p5ab.py`, `check_workspace.sh` and `run_python.py`, plus the generated evidence under `benchmarks/compare/results-p5ab/`, `results-p5ab-isolated/` and `results-p5ab-parity/` and this report. The only threshold calibration recorded in the scorecard is the documented `numerical_roots` deg20 maxres value (P2-9); no timing value was edited. The P0 fixes above are proposed work for the next phase — they are the first changes that would touch `crates/`, and each must keep the recorded checksums byte-identical while making the leak-gate deltas zero.

