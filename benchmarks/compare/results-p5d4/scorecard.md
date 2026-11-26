# Verdict: PASS

All 18 gates pass, checksums verify, and no health check fails. Case regressions above the 15% band are listed as flags but do not change the verdict.

Produced by `benchmarks/compare/score_p5ab.py` from `/home/todd/Code/zym`. Gate isolation: best of the five fresh-process isolated runs per tag; regression rows compare like with like (full suite vs Phase 4.2 full suite, isolated vs Phase 4.2 isolated).

## Summary

| key | value |
|---|---|
| gates_pass | 18 |
| gates_total | 18 |
| gates_fail | 0 |
| gates_missing | 0 |
| mismatches | 0 |
| unverified_groups | 0 |
| cases_flagged | 0 |
| max_regression_ratio | 0.9767 |
| drift_ratio_end_over_start | 0.9709 |
| leaks | 0 |
| kernel_edits | 0 |
| memory_pass | pass |
| verdict | PASS |

## Metadata

| key | value |
|---|---|
| versions | present |
| version_cargo | 1.100.0 |
| version_flint | 0.9.0 |
| version_gmpy2 | 2.3.2 |
| version_numpy | 2.3.5 |
| version_python | 3.14.4 |
| version_rustc | 1.100.0 |
| version_symbolica | 3.0.2 |
| version_symengine | 0.15.0 |
| version_sympy | 1.14.0 |
| reference_versions | flint=0.9.0, sympy=1.14.0, symengine=0.15.0, numpy=2.3.5, gmpy2=2.3.2, symbolica=3.0.2 |
| reference_versions_missing | none |
| version_source | benchmarks/compare/results-p5d4/verification.md, benchmarks/compare/results-p5d4/workspace.md |
| full_suite_records | 1146 |
| full_suite_records_zym | 221 |
| full_suite_records_zym-1t | 221 |
| full_suite_records_flint | 122 |
| full_suite_records_sympy | 151 |
| full_suite_records_symengine | 133 |
| full_suite_records_numpy | 74 |
| full_suite_records_gmpy2 | 86 |
| full_suite_records_symbolica | 138 |
| full_suite_skipped_records | 321 |
| isolated_records | 1135 |
| isolated_records_zym | 205 |
| isolated_records_zym-1t | 205 |
| isolated_records_flint | 125 |
| isolated_records_sympy | 175 |
| isolated_records_symengine | 175 |
| isolated_records_numpy | 45 |
| isolated_records_gmpy2 | 0 |
| isolated_records_symbolica | 205 |
| isolated_skipped_records | 160 |
| memory_jsonl_records | 62 |
| memory_time_files | 8 |
| drift_rows | 4 |
| p42_full_suite_records | 407 |
| p42_isolated_records | 112 |
| p42_baseline_files_present | 9 |
| checksum_records | 1146 |
| checksum_payload_records | 825 |
| checksum_groups | 221 |
| checksum_mismatch_legs | 0 |
| checksum_mismatch_keys | 0 |
| checksum_unverified_groups | 0 |
| checksum_skipped_records | 321 |
| checksum_informational_diffs | 41 |
| checksum_unclassified_keys | base_after, base_before, base_big, base_big_after, base_big_delta, base_ext_after, base_ext_before, corpus, cp, den_deg, den_terms, det, detb, detu, h, hits, im0, iml, imm, j0, j1, j10, j11, j12, j13, j14, j15, j16, j17, j18, j19, j2, j20, j21, j22, j23, j24, j3, j4, j5, j6, j7, j8, j9, lovasz, magsum, max, min, num_deg, num_terms, ok, rank, re0, rel, rem, s, scratch_after, scratch_before, scratch_big, scratch_big_after, scratch_ext_after, scratch_ext_before, size, sol, ua, val, vlast, w |
| isolated_checksum_records | 1135 |
| isolated_checksum_groups | 41 |
| isolated_checksum_mismatches | 0 |
| isolated_checksum_unverified_groups | 0 |
| memory_checksums_not_cross_verified | 62 |
| maxres_checked_legs | 12 |
| maxres_violations | 0 |
| maxres_limits | deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7) |
| spec_defect_maxres | SPEC_DEFECT numerical_roots maxres: deg10 < 1e-10 is unchanged; deg20 < 1e-8 (nearest-double legs) and < 1e-7 (numpy). p(x)=x^20-55x^16+1023x^12-7645x^8+21076x^4-14400 = (u-1)(u-4)(u-9)(u-16)(u-25), u=x^4; roots are +-1, +-sqrt2, +-sqrt3, +-2, +-sqrt5. At the nearest double to sqrt5 (2.23606797749979), exact \|p\| = 3.52620042851536e-10 > 1e-10; p'(sqrt5) = 3.24569739070049e6 and ulp = 4.440892098500626e-16, so a half-ulp root perturbation is ~7.2069e-10, and the adjacent doubles give \|p\| = 1.08875914679705e-9 and 1.79399923250014e-9, so no f64 root can reach 1e-10. Observed floors: zym/zym-1t 8.94942786545e-10, flint/sympy 4.58385329694e-10, symbolica 3.52620042852e-10, numpy np.roots 6.18874764768e-8. No benchmark value was changed; only this per-case threshold was calibrated. |
| isolated_groups | 227 |
| isolated_measured_groups | 195 |
| isolated_groups_below_5 | 0 |
| case_rows | 442 |
| cases_new_without_baseline | 196 |
| cases_without_current | 0 |
| mcase_rows | 74 |
| mcase_new_without_baseline | 8 |
| leak_rows | 92 |
| kernel_files_checked | 178 |
| kernel_edits | 0 |
| logical_cores | 16 |
| threads_zym | host default (count not recorded) |
| threads_zym-1t | 1 (tag contract: RAYON_NUM_THREADS=1) |
| threads_source | tag contract only |
| drift_start_ms | 3.102651 |
| drift_mid_ms | 2.888443 |
| drift_end_ms | 3.012263 |
| drift_ratio_end_over_start | 0.9709 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002264 | flint | 0.001462 | 1.5486 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.037761 | flint | 0.023484 | 1.6079 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.164106 | flint | 0.117940 | 1.3914 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.399183 | flint | 0.447693 | 0.8916 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005120 | flint | 0.004819 | 1.0625 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.110666 | flint | 0.115465 | 0.9584 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.326006 | flint | 0.407498 | 0.8000 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.055273 | symengine | 0.065693 | 0.8414 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.145300 | symengine | 0.180686 | 0.8042 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009248 | symbolica | 0.008746 | 1.0574 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002515 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.256016 | numpy | 2.521341 | 0.1015 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.314596 | numpy | 62.313260 | 0.0692 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.766157 | numpy | 2.521341 | 1.0971 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.210633 | symbolica | 4.129050 | 1.0198 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.016681 | flint | 0.013916 | 1.1987 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.067806 | flint | 0.080059 | 0.8470 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.201135 | flint | 0.183471 | 1.0963 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.545505 | 0.920456 | 0.5926 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.710712 | 1.198796 | 0.5929 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.767898 | 1.445184 | 0.5313 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 189.661545 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 343.489489 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 4.241060 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 174.628894 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 356.402337 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.635201 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 33.467722 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 266.738529 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 6.464365 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1606.332475 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 84.092269 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 34.131308 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 272.669682 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 6.206394 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1536.726511 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 82.465615 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"charpoly","vary":true}` | 4.292175 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"det","vary":true}` | 2.707797 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"groebner_expr","vary":true}` | 5.479874 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"inv","vary":true}` | 12.430292 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve","vary":true}` | 5.400705 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve_expr","vary":true}` | 10.521812 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 22.205214 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.299366 | 39.465728 | 0.1850 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 10.260354 | 44.349432 | 0.2314 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.839131 | 5.638337 | 0.5035 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 3.748332 | 6.555475 | 0.5718 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 24.423320 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 193.454533 | 413.239721 | 0.4681 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 259.239828 | 562.590981 | 0.4608 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.578486 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 570.152620 | 1293.111299 | 0.4409 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 765.788227 | 1777.623229 | 0.4308 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 17.973462 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 23.488249 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.539786 | 37.110669 | 0.2032 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 10.230581 | 52.926556 | 0.1933 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.856916 | 6.570371 | 0.5870 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.694181 | 9.085348 | 0.6267 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 23.597462 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 202.623149 | 424.929806 | 0.4768 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 251.600245 | 605.917504 | 0.4152 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 2.961349 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 575.310754 | 1306.972661 | 0.4402 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 752.866481 | 1755.652466 | 0.4288 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 17.131326 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000571 | 0.001122 | 0.5089 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003446 | 0.006823 | 0.5051 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.014346 | 0.028543 | 0.5026 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.237372 | 0.499057 | 0.4756 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019326 | 0.037850 | 0.5106 | ok | zym |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.020067 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.035576 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.044924 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.035856 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_x4"}` | 0.029224 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"euler_e"}` | 0.015479 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.054742 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"sin_over_x"}` | 0.014597 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.026910 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"x_log_x"}` | 0.001112 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"exp_sin_12"}` | 0.010640 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.010239 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"log_cos_12"}` | 0.007364 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.010890 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.029885 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"tan_16"}` | 0.013966 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.044032 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.035976 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"poly_k3"}` | 0.015579 | n/a | n/a | ok | zym |
| det_z | `{"n":128}` | 5.795319 | 11.198666 | 0.5175 | ok | zym |
| det_z | `{"n":16}` | 0.056895 | 0.081111 | 0.7014 | ok | zym |
| det_z | `{"n":32}` | 0.238564 | 0.326055 | 0.7317 | ok | zym |
| det_z | `{"n":48}` | 0.615204 | 0.848336 | 0.7252 | ok | zym |
| det_z | `{"n":64}` | 0.941251 | 4.719003 | 0.1995 | ok | zym |
| det_z | `{"n":8}` | 0.003487 | 0.004609 | 0.7566 | ok | zym |
| det_z | `{"n":96}` | 2.576682 | 3.222826 | 0.7995 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 101.509139 | 195.527901 | 0.5192 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.433396 | 0.572102 | 0.7576 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 2.605426 | 3.937674 | 0.6617 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 13.852415 | 25.383420 | 0.5457 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.056525 | 0.070791 | 0.7985 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002795 | 0.008426 | 0.3317 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.010158 | 0.017934 | 0.5664 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000801 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001092 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.167481 | 0.334842 | 0.5002 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.018815 | 0.038100 | 0.4938 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.817861 | 1.699225 | 0.4813 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.134750 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.404051 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.208458 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.514016 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.060182 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.045715 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.217995 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.066143 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.041447 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.203689 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.333090 | 0.600124 | 0.5550 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.950658 | 1.271281 | 0.7478 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.806160 | 2.676771 | 0.6748 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.167291 | 0.249183 | 0.6714 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.984101 | 2.809358 | 0.3503 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 3.373856 | 9.262320 | 0.3643 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 19.558550 | 47.243276 | 0.4140 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.012162 | 0.038982 | 0.3120 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.025097 | 0.090598 | 0.2770 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.020609 | 0.042329 | 0.4869 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.063739 | 0.104514 | 0.6099 | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.012753 | n/a | n/a | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.120805 | n/a | n/a | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | 1.285270 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.015820 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"katsura3_q"}` | 0.041427 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"katsura4_q"}` | 1.330415 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"hnf_8x8"}` | 0.058428 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"lll_10x10"}` | 0.033512 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"snf_6x6"}` | 0.003617 | n/a | n/a | ok | zym |
| inv_z | `{"n":16}` | 0.171750 | 0.336395 | 0.5106 | ok | zym |
| inv_z | `{"n":32}` | 2.956960 | 6.002112 | 0.4927 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.138077 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005129 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024996 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.040094 | 0.065752 | 0.6098 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 21.705966 | 34.599224 | 0.6274 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.394083 | 3.830954 | 0.6249 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.055012 | 0.093494 | 0.5884 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 16.508497 | 34.369525 | 0.4803 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.484742 | 1.115590 | 0.4345 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.572452 | 5.260148 | 0.4890 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.135382 | 0.287286 | 0.4712 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.048100 | 0.104825 | 0.4589 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.122167 | 0.257020 | 0.4753 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037290 | 0.105617 | 0.3531 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 5.431774 | 8.526177 | 0.6371 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.746429 | 19.055201 | 0.3540 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042108 | 0.082735 | 0.5090 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.336076 | 1.871550 | 0.1796 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.652573 | 2.685137 | 0.6155 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.005400 | 0.009938 | 0.5434 | ok | zym |
| mna_ladder | `{"nodes":100}` | 89.083014 | 146.461172 | 0.6082 | ok | zym |
| mna_ladder | `{"nodes":200}` | 675.956895 | 1130.571678 | 0.5979 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.756788 | 3.450757 | 0.5091 | ok | zym |
| mna_ladder | `{"nodes":50}` | 17.859711 | 32.900477 | 0.5428 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.029235 | 0.057397 | 0.5093 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.120144 | 6.161814 | 0.5064 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.269081 | 0.515688 | 0.5218 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 1.100026 | 2.047147 | 0.5373 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 2.876731 | 5.932564 | 0.4849 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006262 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.030076 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 1.023965 | 1.999198 | 0.5122 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 5.175566 | 10.596596 | 0.4884 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.021229 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001233 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.011381 | 0.020258 | 0.5618 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 1.067766 | 1.997446 | 0.5346 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.028643 | 0.054431 | 0.5262 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.026009 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.015990 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.017653 | 0.297524 | 0.0593 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.066563 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.186046 | 0.623272 | 0.2985 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.064620 | 0.196036 | 0.3296 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.057347 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.011011 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001402 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001513 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001363 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.022482 | n/a | n/a | ok | zym |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | 13.272208 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.222634 | 0.558491 | 0.3986 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 0.456348 | 2.660550 | 0.1715 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.018384 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.005470 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.014928 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.141413 | 0.246309 | 0.5741 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.153977 | 0.229529 | 0.6708 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.013906 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.013385 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.028804 | n/a | n/a | ok | zym |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | 0.037891 | n/a | n/a | ok | zym |
| solve_poly_system | `{"variant":"katsura3"}` | 0.676989 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.056886 | 0.105296 | 0.5402 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.408399 | 0.796060 | 0.5130 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.783798 | 3.337829 | 0.5344 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005801 | 0.011402 | 0.5088 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.171770 | 0.327890 | 0.5239 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 3.567766 | 6.506380 | 0.5483 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 5.914060 | 16.866780 | 0.3506 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.010259 | 0.016330 | 0.6282 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.022242 | 0.064530 | 0.3447 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.012884 | 0.024827 | 0.5190 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.223916 | 24.733583 | 0.6559 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 246.645355 | 375.526195 | 0.6568 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.010249 | 0.034203 | 0.2997 | ok | zym |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.055803 | n/a | n/a | ok | zym |
| sym_matrix | `{"variant":"det_4x4"}` | 0.025137 | n/a | n/a | ok | zym |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.130413 | n/a | n/a | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.341545 | 2.677692 | 0.5010 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.277096 | 4.300069 | 0.5295 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.169756 | 0.325036 | 0.5223 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.006582 | 0.665080 | 0.0099 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.415813 | 0.795995 | 0.5224 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.496453 | 0.833304 | 0.5958 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.587172 | 1.131569 | 0.5189 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002705 | 0.006271 | 0.4314 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.072665 | 0.142244 | 0.5108 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017773 | 0.034704 | 0.5121 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.037730 | 0.072645 | 0.5194 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.113050 | 7.630679 | 0.5390 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.347908 | 0.672539 | 0.5173 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.481926 | 1.058870 | 0.4551 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000040 | 0.000060 | 0.6667 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.599295 | 1.133418 | 0.5288 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.857224 | 1.482498 | 0.5782 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 174.029633 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 329.633844 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.577795 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 175.742790 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 330.213623 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 3.952983 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 36.153869 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 276.175997 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 7.942955 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1681.525706 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 85.344972 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 37.742847 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 296.590420 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 7.322912 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1562.199395 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 87.324934 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"charpoly","vary":true}` | 3.911576 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"det","vary":true}` | 2.839192 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"groebner_expr","vary":true}` | 5.191888 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"inv","vary":true}` | 12.354250 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve","vary":true}` | 4.827069 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve_expr","vary":true}` | 10.732001 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 22.987550 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 8.120626 | 26.142860 | 0.3106 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 11.006092 | 35.889929 | 0.3067 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 3.773449 | 5.706500 | 0.6613 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.346143 | 6.543156 | 0.6642 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 26.796453 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 212.648950 | 417.217996 | 0.5097 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 288.788939 | 591.292750 | 0.4884 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 3.175899 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 648.609083 | 1340.621536 | 0.4838 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 828.758631 | 1817.855306 | 0.4559 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 17.074390 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 25.214812 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 8.257800 | 29.787834 | 0.2772 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 11.389566 | 38.078027 | 0.2991 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 4.525066 | 6.414630 | 0.7054 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 6.530328 | 8.406452 | 0.7768 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 24.020491 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 222.741132 | 442.474632 | 0.5034 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 289.637846 | 627.660655 | 0.4615 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.225730 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 661.864630 | 1289.844521 | 0.5131 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 884.871896 | 1765.721784 | 0.5011 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 17.642757 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003546 | 0.006742 | 0.5260 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014697 | 0.028473 | 0.5162 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000230 | 0.000411 | 0.5596 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.460738 | 0.844901 | 0.5453 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.020899 | 0.037270 | 0.5607 | ok | zym-1t |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.019266 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.033842 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.042328 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.035376 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_x4"}` | 0.025928 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"euler_e"}` | 0.014267 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.056966 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"sin_over_x"}` | 0.011832 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.027131 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"x_log_x"}` | 0.001072 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"exp_sin_12"}` | 0.012353 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.011361 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"log_cos_12"}` | 0.008205 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.011732 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.026700 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"tan_16"}` | 0.014738 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.045123 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.039774 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"poly_k3"}` | 0.016871 | n/a | n/a | ok | zym-1t |
| det_z | `{"n":128}` | 22.792988 | 47.032317 | 0.4846 | ok | zym-1t |
| det_z | `{"n":16}` | 0.040615 | 0.080539 | 0.5043 | ok | zym-1t |
| det_z | `{"n":32}` | 0.451008 | 0.917156 | 0.4917 | ok | zym-1t |
| det_z | `{"n":48}` | 1.396457 | 2.762618 | 0.5055 | ok | zym-1t |
| det_z | `{"n":64}` | 2.414461 | 4.767146 | 0.5065 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002395 | 0.004999 | 0.4791 | ok | zym-1t |
| det_z | `{"n":96}` | 11.461900 | 25.082508 | 0.4570 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 98.983499 | 186.311236 | 0.5313 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.274110 | 0.544563 | 0.5034 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 2.042791 | 3.973360 | 0.5141 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 14.427175 | 26.891561 | 0.5365 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.038511 | 0.071202 | 0.5409 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.003637 | 0.007795 | 0.4666 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.012313 | 0.018074 | 0.6813 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000741 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001032 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.168413 | 0.335775 | 0.5016 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.018855 | 0.038021 | 0.4959 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.837037 | 1.621326 | 0.5163 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.135162 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.414842 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.201144 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.510750 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.061043 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.040405 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.268630 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.055423 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.044683 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.215712 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.716132 | 1.954095 | 0.3665 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.115856 | 6.403404 | 0.3304 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.544483 | 13.142998 | 0.4219 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.215751 | 0.631084 | 0.3419 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.916806 | 3.652916 | 0.2510 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 11.223587 | 46.440665 | 0.2417 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 79.406273 | 344.937715 | 0.2302 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007904 | 0.039443 | 0.2004 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.017202 | 0.092081 | 0.1868 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.013205 | 0.045334 | 0.2913 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.032210 | 0.104174 | 0.3092 | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.012964 | n/a | n/a | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.134972 | n/a | n/a | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | 1.191657 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.021300 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"katsura3_q"}` | 0.038000 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"katsura4_q"}` | 1.377843 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"hnf_8x8"}` | 0.045615 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"lll_10x10"}` | 0.027962 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"snf_6x6"}` | 0.003646 | n/a | n/a | ok | zym-1t |
| inv_z | `{"n":16}` | 0.167431 | 0.325946 | 0.5137 | ok | zym-1t |
| inv_z | `{"n":32}` | 2.265796 | 3.564451 | 0.6357 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.137025 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005140 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024185 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.048279 | 0.064160 | 0.7525 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 26.198042 | 42.613456 | 0.6148 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 3.691586 | 7.102112 | 0.5198 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.053430 | 0.079358 | 0.6733 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 18.779421 | 34.750978 | 0.5404 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.285441 | 8.288901 | 0.5170 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 3.645091 | 3.731922 | 0.9767 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.134951 | 0.228695 | 0.5901 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.047438 | 0.098704 | 0.4806 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.119272 | 0.229477 | 0.5198 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.036287 | 0.072485 | 0.5006 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 44.598568 | 92.257919 | 0.4834 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.562016 | 10.260749 | 0.7370 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042459 | 0.083705 | 0.5072 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.773149 | 5.533524 | 0.5012 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.790169 | 2.568248 | 0.6970 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.005340 | 0.009628 | 0.5546 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 128.148456 | 243.379934 | 0.5265 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1139.938193 | 2118.835717 | 0.5380 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.752700 | 3.443345 | 0.5090 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 18.032732 | 33.312608 | 0.5413 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.029234 | 0.057036 | 0.5126 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.207005 | 6.214338 | 0.5161 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.264512 | 0.525287 | 0.5036 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 1.048220 | 2.052738 | 0.5106 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 1.605536 | 3.191856 | 0.5030 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.007063 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.030036 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 1.042058 | 1.984572 | 0.5251 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 12.917287 | 23.919042 | 0.5400 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.021780 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001272 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010289 | 0.021960 | 0.4685 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 1.044393 | 1.975946 | 0.5286 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.029504 | 0.098122 | 0.3007 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.026309 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.018163 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.014818 | 0.162893 | 0.0910 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.073797 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.171058 | 0.362444 | 0.4720 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.063448 | 0.128740 | 0.4928 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.055393 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.012914 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001473 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001603 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001323 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.026039 | n/a | n/a | ok | zym-1t |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | 48.449522 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.221402 | 0.543812 | 0.4071 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 0.444277 | 2.637327 | 0.1685 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.019727 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.005811 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.014587 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.133438 | 0.239476 | 0.5572 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.122478 | 0.218958 | 0.5594 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.014197 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.011130 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.029455 | n/a | n/a | ok | zym-1t |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | 0.036738 | n/a | n/a | ok | zym-1t |
| solve_poly_system | `{"variant":"katsura3"}` | 0.663264 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052818 | 0.105427 | 0.5010 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.399944 | 0.796993 | 0.5018 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.700193 | 3.385137 | 0.5023 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.007404 | 0.011372 | 0.6511 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.176969 | 0.321317 | 0.5508 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 2.163304 | 3.441862 | 0.6285 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 18.616489 | 33.137759 | 0.5618 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.006602 | 0.013895 | 0.4751 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.021129 | 0.060984 | 0.3465 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.007103 | 0.024496 | 0.2900 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 50.954830 | 87.436406 | 0.5828 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 554.496817 | 1077.107977 | 0.5148 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.009638 | 0.033903 | 0.2843 | ok | zym-1t |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.048120 | n/a | n/a | ok | zym-1t |
| sym_matrix | `{"variant":"det_4x4"}` | 0.019957 | n/a | n/a | ok | zym-1t |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.112559 | n/a | n/a | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.521340 | 2.764093 | 0.5504 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.542539 | 4.462762 | 0.5697 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.182259 | 0.327769 | 0.5561 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.008576 | 0.668333 | 0.0128 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.463823 | 0.806249 | 0.5753 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.481085 | 0.918178 | 0.5240 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.677139 | 1.138748 | 0.5946 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002725 | 0.006371 | 0.4277 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.071683 | 0.140161 | 0.5114 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.017713 | 0.034725 | 0.5101 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.038482 | 0.072485 | 0.5309 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.546888 | 8.035828 | 0.5658 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.352124 | 0.674485 | 0.5221 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000410 | 0.4878 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.201135 | 0.469013 | 0.4288 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.018244 | 0.037830 | 0.4823 | ok | zym |
| det_z | `{"n":128}` | 3.032560 | 12.909911 | 0.2349 | ok | zym |
| det_z | `{"n":16}` | 0.037761 | 0.080771 | 0.4675 | ok | zym |
| det_z | `{"n":32}` | 0.164106 | 0.395978 | 0.4144 | ok | zym |
| det_z | `{"n":48}` | 0.399183 | 1.058394 | 0.3772 | ok | zym |
| det_z | `{"n":64}` | 0.680756 | 4.721993 | 0.1442 | ok | zym |
| det_z | `{"n":8}` | 0.002264 | 0.004598 | 0.4924 | ok | zym |
| det_z | `{"n":96}` | 1.565371 | 4.277518 | 0.3660 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002525 | 0.006783 | 0.3723 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009248 | 0.018133 | 0.5100 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.326006 | 0.641394 | 0.5083 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.680235 | 1.557399 | 0.4368 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.261547 | 3.138120 | 0.4020 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.110666 | 0.254063 | 0.4356 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.456008 | 1.307783 | 0.3487 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.760925 | 4.468215 | 0.3941 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.109514 | 0.223927 | 0.4891 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.046316 | 0.092873 | 0.4987 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.099575 | 0.303374 | 0.3282 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.033963 | 0.071964 | 0.4719 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.314596 | 9.428766 | 0.4576 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 8.398113 | 10.459255 | 0.8029 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041236 | 0.082874 | 0.4976 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.256016 | 1.145953 | 0.2234 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.465818 | 1.947054 | 0.7528 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003847 | 0.007624 | 0.5046 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.145300 | 0.355972 | 0.4082 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.055273 | 0.123059 | 0.4492 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.050264 | 0.108783 | 0.4621 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.381289 | 0.900385 | 0.4235 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.613290 | 4.347569 | 0.3711 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005120 | 0.010740 | 0.4767 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002564 | 0.006392 | 0.4011 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.067806 | 0.141354 | 0.4797 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016681 | 0.034724 | 0.4804 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000411 | 0.4866 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.409602 | 0.851074 | 0.4813 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018023 | 0.037690 | 0.4782 | ok | zym-1t |
| det_z | `{"n":128}` | 21.434940 | 46.696379 | 0.4590 | ok | zym-1t |
| det_z | `{"n":16}` | 0.037881 | 0.078126 | 0.4849 | ok | zym-1t |
| det_z | `{"n":32}` | 0.420222 | 0.963082 | 0.4363 | ok | zym-1t |
| det_z | `{"n":48}` | 1.304205 | 3.032182 | 0.4301 | ok | zym-1t |
| det_z | `{"n":64}` | 2.277015 | 5.147477 | 0.4424 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002235 | 0.004538 | 0.4925 | ok | zym-1t |
| det_z | `{"n":96}` | 10.821752 | 22.708968 | 0.4765 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002515 | 0.005059 | 0.4971 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009538 | 0.018284 | 0.5217 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.659847 | 1.921145 | 0.3435 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.101709 | 5.192413 | 0.4048 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.499861 | 13.114877 | 0.4194 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.221903 | 0.631395 | 0.3514 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.210633 | 8.179803 | 0.5148 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.787616 | 5.625641 | 0.3178 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.116116 | 0.221412 | 0.5244 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.047798 | 0.091390 | 0.5230 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.103152 | 0.206805 | 0.4988 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035256 | 0.073136 | 0.4821 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 41.169413 | 93.161041 | 0.4419 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.385940 | 19.116457 | 0.3864 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041908 | 0.082644 | 0.5071 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.766157 | 5.511476 | 0.5019 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.689272 | 2.504681 | 0.6744 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003927 | 0.007904 | 0.4968 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.139439 | 0.347988 | 0.4007 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.055624 | 0.123139 | 0.4517 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.049853 | 0.105797 | 0.4712 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.374095 | 0.781734 | 0.4785 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.602551 | 3.416799 | 0.4690 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005119 | 0.010730 | 0.4771 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002564 | 0.006542 | 0.3919 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.067686 | 0.145180 | 0.4662 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016661 | 0.034704 | 0.4801 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.30 | 128 | pass | path=benchmarks/compare/results-p5d4/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_calculus_leak | 17.48 | 64 | pass | path=benchmarks/compare/results-p5d4/memory/audit_calculus_leak.time; tag=mem-audit_calculus_leak; peak_source=/usr/bin/time -v; jsonl_records=10; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_calculus_leak --reps-scale 0.2 --only-case audit_calculus_leak |
| audit_groebner_linalg_leak | 7.29 | 64 | pass | path=benchmarks/compare/results-p5d4/memory/audit_groebner_linalg_leak.time; tag=mem-audit_groebner_linalg_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_groebner_linalg_leak --reps-scale 0.2 --only-case audit_groebner_linalg_leak |
| audit_rules_leak | 10.70 | 64 | pass | path=benchmarks/compare/results-p5d4/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 8.04 | none | info | path=benchmarks/compare/results-p5d4/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.40 | none | info | path=benchmarks/compare/results-p5d4/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 6.02 | none | info | path=benchmarks/compare/results-p5d4/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 32.82 | 45 | pass | path=benchmarks/compare/results-p5d4/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

## Leak audit

| op | managed | base_big_delta | base_node_delta | scratch_node_delta | scratch_ext_delta | rss_delta_kb | status | detail |
|---|---|---|---|---|---|---|---|---|
| factor_univariate_z | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_univariate_z | true | 0 | 0 | 0 | 0 | 12 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 4 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| isolate_real_roots | true | 0 | 0 | 0 | 0 | 16 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| resultant | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| resultant | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_univariate_z | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_univariate_z | true | 0 | 0 | 0 | 0 | 8 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| isolate_real_roots | true | 0 | 0 | 0 | 0 | 16 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| resultant | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| resultant | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 3064 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 1988 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 24 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 164 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2600 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 4 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 3108 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 2136 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 24 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 132 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2308 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| charpoly | true | 0 | n/a | n/a | n/a | 12 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| det | true | 0 | n/a | n/a | n/a | 80 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| groebner_expr | true | 0 | n/a | n/a | n/a | 368 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| inv | true | 0 | n/a | n/a | n/a | 52 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve | true | 0 | n/a | n/a | n/a | 40 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve_expr | true | 0 | n/a | n/a | n/a | 0 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| charpoly | true | 0 | n/a | n/a | n/a | 12 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| det | true | 0 | n/a | n/a | n/a | 80 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| groebner_expr | true | 0 | n/a | n/a | n/a | 428 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| inv | true | 0 | n/a | n/a | n/a | 56 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve | true | 0 | n/a | n/a | n/a | 100 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve_expr | true | 0 | n/a | n/a | n/a | 0 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 6678 | 0 | n/a | 160 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 1500 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 248 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 48 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 4 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 236 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 60 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| solve_inequality | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| solve_inequality | true | 0 | 4879 | 0 | n/a | 116 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 6678 | 0 | n/a | 156 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 1504 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 248 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 48 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 236 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 60 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| solve_inequality | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| solve_inequality | true | 0 | 4879 | 0 | n/a | 120 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |

## Health

| check | status | detail |
|---|---|---|
| baseline_p42 | pass | 9 baseline files present |
| case_coverage | pass | every Phase 4.2 full-suite case for zym/zym-1t is present |
| checksum_verification | pass | records=1146 groups=221 mismatches=0 mismatch_keys=0 unverified=0 skipped=321 isolated_mismatches=0 |
| isolated_checksum_verification | pass | records=1135 groups=41 mismatches=0 unverified=0 skipped=32; last run per tag wins |
| drift_evidence | pass | rows=4 start=3.102651 end=3.012263 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=5; attempt_groups=227 measured_groups=195 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=178 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=92 managed=52 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=12 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=8 jsonl_files=8 rows=8 |
| memory_fateman_zp | pass | peaks=8.30 MB, 17.48 MB, 7.29 MB, 10.70 MB, 32.82 MB limit=45 MB |
| verification_md | pass | reported_records=1146 reported_groups=221 reported_mismatches=0 reported_unverified=0 computed_records=1146 computed_groups=221 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-p5d4/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| start | 3.102651 |
| full-suite | 2.866733 |
| memory | 2.888443 |
| isolated | 3.012263 |

end/start = 0.9709 (start=start, end=isolated)

## Flags

No flags.

## Skipped checksum records

| case | params | lib | reason |
|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| bigint_gcd | `{"bits":1024}` | symengine | SymEngine Python bindings do not expose gcd |
| calc_integrate | `{"variant":"def_improper_atan"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_integrate | `{"variant":"def_improper_atan"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_integrate | `{"variant":"def_improper_atan"}` | numpy | NumPy has no symbolic calculus API |
| calc_integrate | `{"variant":"def_improper_atan"}` | symbolica | Symbolica 3.0.2 has no symbolic integration API |
| calc_integrate | `{"variant":"def_improper_atan"}` | symengine | SymEngine Python bindings expose no symbolic integrate API |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | numpy | NumPy has no symbolic calculus API |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | symbolica | Symbolica 3.0.2 has no symbolic integration API |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | symengine | SymEngine Python bindings expose no symbolic integrate API |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | numpy | NumPy has no symbolic calculus API |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | symbolica | Symbolica 3.0.2 has no symbolic integration API |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | symengine | SymEngine Python bindings expose no symbolic integrate API |
| calc_integrate | `{"variant":"rational_hermite"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_integrate | `{"variant":"rational_hermite"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_integrate | `{"variant":"rational_hermite"}` | numpy | NumPy has no symbolic calculus API |
| calc_integrate | `{"variant":"rational_hermite"}` | symbolica | Symbolica 3.0.2 has no symbolic integration API |
| calc_integrate | `{"variant":"rational_hermite"}` | symengine | SymEngine Python bindings expose no symbolic integrate API |
| calc_integrate | `{"variant":"rational_x4"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_integrate | `{"variant":"rational_x4"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_integrate | `{"variant":"rational_x4"}` | numpy | NumPy has no symbolic calculus API |
| calc_integrate | `{"variant":"rational_x4"}` | symbolica | Symbolica 3.0.2 has no symbolic integration API |
| calc_integrate | `{"variant":"rational_x4"}` | symengine | SymEngine Python bindings expose no symbolic integrate API |
| calc_limit | `{"variant":"euler_e"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_limit | `{"variant":"euler_e"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_limit | `{"variant":"euler_e"}` | numpy | NumPy has no symbolic calculus API |
| calc_limit | `{"variant":"euler_e"}` | symbolica | Symbolica 3.0.2 has no limit/gruntz API |
| calc_limit | `{"variant":"euler_e"}` | symengine | SymEngine Python bindings expose no limit/gruntz API |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | numpy | NumPy has no symbolic calculus API |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | symbolica | Symbolica 3.0.2 has no limit/gruntz API |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | symengine | SymEngine Python bindings expose no limit/gruntz API |
| calc_limit | `{"variant":"sin_over_x"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_limit | `{"variant":"sin_over_x"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_limit | `{"variant":"sin_over_x"}` | numpy | NumPy has no symbolic calculus API |
| calc_limit | `{"variant":"sin_over_x"}` | symbolica | Symbolica 3.0.2 has no limit/gruntz API |
| calc_limit | `{"variant":"sin_over_x"}` | symengine | SymEngine Python bindings expose no limit/gruntz API |
| calc_limit | `{"variant":"tan_minus_sin"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_limit | `{"variant":"tan_minus_sin"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_limit | `{"variant":"tan_minus_sin"}` | numpy | NumPy has no symbolic calculus API |
| calc_limit | `{"variant":"tan_minus_sin"}` | symbolica | Symbolica 3.0.2 has no limit/gruntz API |
| calc_limit | `{"variant":"tan_minus_sin"}` | symengine | SymEngine Python bindings expose no limit/gruntz API |
| calc_limit | `{"variant":"x_log_x"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_limit | `{"variant":"x_log_x"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_limit | `{"variant":"x_log_x"}` | numpy | NumPy has no symbolic calculus API |
| calc_limit | `{"variant":"x_log_x"}` | symbolica | Symbolica 3.0.2 has no limit/gruntz API |
| calc_limit | `{"variant":"x_log_x"}` | symengine | SymEngine Python bindings expose no limit/gruntz API |
| calc_series | `{"variant":"exp_sin_12"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_series | `{"variant":"exp_sin_12"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_series | `{"variant":"exp_sin_12"}` | numpy | NumPy has no symbolic calculus API |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | numpy | NumPy has no symbolic calculus API |
| calc_series | `{"variant":"log_cos_12"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_series | `{"variant":"log_cos_12"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_series | `{"variant":"log_cos_12"}` | numpy | NumPy has no symbolic calculus API |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | numpy | NumPy has no symbolic calculus API |
| calc_series | `{"variant":"symbolic_param_8"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_series | `{"variant":"symbolic_param_8"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_series | `{"variant":"symbolic_param_8"}` | numpy | NumPy has no symbolic calculus API |
| calc_series | `{"variant":"tan_16"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_series | `{"variant":"tan_16"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_series | `{"variant":"tan_16"}` | numpy | NumPy has no symbolic calculus API |
| calc_sum | `{"variant":"gosper_k_2k"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_sum | `{"variant":"gosper_k_2k"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_sum | `{"variant":"gosper_k_2k"}` | numpy | NumPy has no symbolic calculus API |
| calc_sum | `{"variant":"gosper_k_2k"}` | symbolica | Symbolica 3.0.2 has no Gosper/summation API |
| calc_sum | `{"variant":"gosper_k_2k"}` | symengine | SymEngine Python bindings expose no summation/Gosper API |
| calc_sum | `{"variant":"gosper_telescope"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_sum | `{"variant":"gosper_telescope"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_sum | `{"variant":"gosper_telescope"}` | numpy | NumPy has no symbolic calculus API |
| calc_sum | `{"variant":"gosper_telescope"}` | symbolica | Symbolica 3.0.2 has no Gosper/summation API |
| calc_sum | `{"variant":"gosper_telescope"}` | symengine | SymEngine Python bindings expose no summation/Gosper API |
| calc_sum | `{"variant":"poly_k3"}` | flint | python-flint has no symbolic series/limit/integrate/summation API |
| calc_sum | `{"variant":"poly_k3"}` | gmpy2 | gmpy2 is bignum-only: no symbolic calculus API |
| calc_sum | `{"variant":"poly_k3"}` | numpy | NumPy has no symbolic calculus API |
| calc_sum | `{"variant":"poly_k3"}` | symbolica | Symbolica 3.0.2 has no Gosper/summation API |
| calc_sum | `{"variant":"poly_k3"}` | symengine | SymEngine Python bindings expose no summation/Gosper API |
| det_z | `{"n":128}` | symbolica | Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; Atom::solve is an equation solver, not a determinant kernel) |
| det_z | `{"n":16}` | symbolica | Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; Atom::solve is an equation solver, not a determinant kernel) |
| det_z | `{"n":32}` | symbolica | Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; Atom::solve is an equation solver, not a determinant kernel) |
| det_z | `{"n":48}` | symbolica | Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; Atom::solve is an equation solver, not a determinant kernel) |
| det_z | `{"n":64}` | symbolica | Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; Atom::solve is an equation solver, not a determinant kernel) |
| det_z | `{"n":8}` | symbolica | Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; Atom::solve is an equation solver, not a determinant kernel) |
| det_z | `{"n":96}` | symbolica | Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; Atom::solve is an equation solver, not a determinant kernel) |
| discriminant_z | `{"p":0,"variant":"deg6"}` | gmpy2 | gmpy2 is bignum-only: no polynomial discriminant |
| discriminant_z | `{"p":0,"variant":"deg6"}` | numpy | NumPy has no exact polynomial discriminant |
| discriminant_z | `{"p":0,"variant":"deg6"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial discriminant |
| discriminant_z | `{"p":0,"variant":"deg8"}` | gmpy2 | gmpy2 is bignum-only: no polynomial discriminant |
| discriminant_z | `{"p":0,"variant":"deg8"}` | numpy | NumPy has no exact polynomial discriminant |
| discriminant_z | `{"p":0,"variant":"deg8"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial discriminant |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | gmpy2 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | numpy | NumPy has no exact polynomial factorisation over GF(p) |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | gmpy2 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | numpy | NumPy has no exact polynomial factorisation over GF(p) |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | gmpy2 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | numpy | NumPy has no exact polynomial factorisation over GF(p) |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | gmpy2 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | numpy | NumPy has no exact polynomial factorisation over GF(p) |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | gmpy2 | gmpy2 is bignum-only: no multivariate polynomial factorisation |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | numpy | NumPy has no exact multivariate polynomial factorisation |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | symengine | SymEngine 0.15.0 Python bindings expose no multivariate polynomial factorisation |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | gmpy2 | gmpy2 is bignum-only: no multivariate polynomial factorisation |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | numpy | NumPy has no exact multivariate polynomial factorisation |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | symengine | SymEngine 0.15.0 Python bindings expose no multivariate polynomial factorisation |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | gmpy2 | gmpy2 is bignum-only: no polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | numpy | NumPy has no exact polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | gmpy2 | gmpy2 is bignum-only: no polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | numpy | NumPy has no exact polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | gmpy2 | gmpy2 is bignum-only: no polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | numpy | NumPy has no exact polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | gmpy2 | gmpy2 is bignum-only: no polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | numpy | NumPy has no exact polynomial factorisation over Z |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | symengine | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| fateman_z | `{"d":14,"in_terms":3060}` | sympy | SymPy expand of the 35,960-term (1+x+y+z+t)^14 product exceeds the budget (>300 s for one pass) |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | symengine | SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | symengine | SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | symengine | SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | symengine | SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | symengine | SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | flint | python-flint exposes no Gröbner basis engine |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | symengine | SymEngine 0.15.0 Python wheel exposes no Gröbner basis engine |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | flint | python-flint exposes no Gröbner basis engine |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | symengine | SymEngine 0.15.0 Python wheel exposes no Gröbner basis engine |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | flint | python-flint exposes no Gröbner basis engine |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | symengine | SymEngine 0.15.0 Python wheel exposes no Gröbner basis engine |
| groebner_q | `{"variant":"cyclic4_q"}` | flint | python-flint exposes no Gröbner basis engine |
| groebner_q | `{"variant":"cyclic4_q"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | symengine | SymEngine 0.15.0 Python wheel exposes no Gröbner basis engine |
| groebner_q | `{"variant":"katsura3_q"}` | flint | python-flint exposes no Gröbner basis engine |
| groebner_q | `{"variant":"katsura3_q"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | symengine | SymEngine 0.15.0 Python wheel exposes no Gröbner basis engine |
| groebner_q | `{"variant":"katsura4_q"}` | flint | python-flint exposes no Gröbner basis engine |
| groebner_q | `{"variant":"katsura4_q"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura4_q"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura4_q"}` | symengine | SymEngine 0.15.0 Python wheel exposes no Gröbner basis engine |
| int_forms | `{"variant":"hnf_8x8"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | symbolica | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | symengine | SymEngine 0.15.0 Python wheel exposes no integer HNF/SNF/LLL normal forms |
| int_forms | `{"variant":"lll_10x10"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | symbolica | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | symengine | SymEngine 0.15.0 Python wheel exposes no integer HNF/SNF/LLL normal forms |
| int_forms | `{"variant":"snf_6x6"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | symbolica | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | symengine | SymEngine 0.15.0 Python wheel exposes no integer HNF/SNF/LLL normal forms |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | gmpy2 | gmpy2 is bignum-only: no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | numpy | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | symengine | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | gmpy2 | gmpy2 is bignum-only: no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | numpy | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | symengine | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | gmpy2 | gmpy2 is bignum-only: no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | numpy | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | symengine | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | symbolica | Symbolica path does not expose an MNA ladder builder, a transfer-function compiler or a complex batch evaluator |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | symbolica | Symbolica path does not expose an MNA ladder builder, a transfer-function compiler or a complex batch evaluator |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | symengine | SymEngine wheel has no complex batch evaluator |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | symbolica | Symbolica path does not expose an MNA ladder builder, a transfer-function compiler or a complex batch evaluator |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | symbolica | Symbolica path does not expose an MNA ladder builder, a transfer-function compiler or a complex batch evaluator |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | symengine | SymEngine wheel has no compiled evaluator; 65k subs/evalf is out of budget |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | symbolica | Symbolica 3.0.2 exposes no GPU/WebGPU batch evaluator; only the CPU ExpressionEvaluator is available |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | symengine | SymEngine wheel has no compiled evaluator; 65k subs/evalf is out of budget |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | symbolica | Symbolica's ExpressionEvaluator has a single compile path; no CPE/reuse/scalar variants exist to measure |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | symbolica | Symbolica's ExpressionEvaluator has a single compile path; no CPE/reuse/scalar variants exist to measure |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | symbolica | Symbolica's ExpressionEvaluator has a single compile path; no CPE/reuse/scalar variants exist to measure |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | symbolica | Symbolica 3.0.2 exposes no GPU/WebGPU batch evaluator; only the CPU ExpressionEvaluator is available |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | symbolica | Symbolica 3.0.2 exposes no GPU/WebGPU batch evaluator; only the CPU ExpressionEvaluator is available |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | symengine | SymEngine Python wheel has no Lambdify; LLVM backend not exposed |
| numerical_roots | `{"p":0,"variant":"deg10"}` | gmpy2 | gmpy2 is bignum-only: no numerical root finder |
| numerical_roots | `{"p":0,"variant":"deg10"}` | symengine | SymEngine 0.15.0 Python bindings expose no numerical root finder |
| numerical_roots | `{"p":0,"variant":"deg20"}` | gmpy2 | gmpy2 is bignum-only: no numerical root finder |
| numerical_roots | `{"p":0,"variant":"deg20"}` | symengine | SymEngine 0.15.0 Python bindings expose no numerical root finder |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | gmpy2 | gmpy2 is bignum-only: no polynomial resultant (an exact Sylvester determinant would be hand-written linear algebra, not a gmpy2 operation) |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | numpy | NumPy has no exact polynomial resultant (floating-point linear algebra cannot produce the exact integer checksum) |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | symengine | SymEngine 0.15.0 Python bindings expose no resultant |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | gmpy2 | gmpy2 is bignum-only: no polynomial resultant (an exact Sylvester determinant would be hand-written linear algebra, not a gmpy2 operation) |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | numpy | NumPy has no exact polynomial resultant (floating-point linear algebra cannot produce the exact integer checksum) |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | symengine | SymEngine 0.15.0 Python bindings expose no resultant |
| rules_apart | `{"p":0,"variant":"a1"}` | flint | FLINT has no partial-fraction / rational-function API |
| rules_apart | `{"p":0,"variant":"a1"}` | gmpy2 | gmpy2 is bignum-only: no partial fractions |
| rules_apart | `{"p":0,"variant":"a1"}` | numpy | NumPy has no partial-fraction API |
| rules_apart | `{"p":0,"variant":"a1"}` | symengine | SymEngine 0.15.0 Python bindings expose no apart() |
| rules_apart | `{"p":0,"variant":"a2"}` | flint | FLINT has no partial-fraction / rational-function API |
| rules_apart | `{"p":0,"variant":"a2"}` | gmpy2 | gmpy2 is bignum-only: no partial fractions |
| rules_apart | `{"p":0,"variant":"a2"}` | numpy | NumPy has no partial-fraction API |
| rules_apart | `{"p":0,"variant":"a2"}` | symengine | SymEngine 0.15.0 Python bindings expose no apart() |
| rules_cancel | `{"deg":6,"vars":3}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | flint | FLINT has no expression collector (mpoly kernels only) |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | gmpy2 | gmpy2 is bignum-only: no expression collector |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | numpy | NumPy has no expression collector |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | symengine | SymEngine 0.15.0 Python bindings expose no collect() |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | flint | FLINT has no expression-level factor over Expr trees (polynomial factorization is covered by factor_z/factor_mpoly) |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | gmpy2 | gmpy2 is bignum-only: no expression factor() |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | numpy | NumPy has no expression factor() |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | symengine | SymEngine 0.15.0 factor() factorises integers, not expressions (it raises "Integer required") |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | flint | FLINT has no expression-level factor over Expr trees (polynomial factorization is covered by factor_z/factor_mpoly) |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | gmpy2 | gmpy2 is bignum-only: no expression factor() |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | numpy | NumPy has no expression factor() |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | symengine | SymEngine 0.15.0 factor() factorises integers, not expressions (it raises "Integer required") |
| rules_refine | `{"p":0,"variant":"neg_x"}` | flint | FLINT has no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"neg_x"}` | gmpy2 | gmpy2 is bignum-only: no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"neg_x"}` | numpy | NumPy has no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"neg_x"}` | symbolica | Symbolica 3.0.2 exposes no assumption-aware refine API (no AtomCore::refine with POSITIVE/NEGATIVE/REAL assumptions) |
| rules_refine | `{"p":0,"variant":"neg_x"}` | symengine | SymEngine 0.15.0 Python bindings expose no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"neg_y"}` | flint | FLINT has no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"neg_y"}` | gmpy2 | gmpy2 is bignum-only: no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"neg_y"}` | numpy | NumPy has no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"neg_y"}` | symbolica | Symbolica 3.0.2 exposes no assumption-aware refine API (no AtomCore::refine with POSITIVE/NEGATIVE/REAL assumptions) |
| rules_refine | `{"p":0,"variant":"neg_y"}` | symengine | SymEngine 0.15.0 Python bindings expose no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"pos"}` | flint | FLINT has no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"pos"}` | gmpy2 | gmpy2 is bignum-only: no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"pos"}` | numpy | NumPy has no assumptions/refine layer |
| rules_refine | `{"p":0,"variant":"pos"}` | symbolica | Symbolica 3.0.2 exposes no assumption-aware refine API (no AtomCore::refine with POSITIVE/NEGATIVE/REAL assumptions) |
| rules_refine | `{"p":0,"variant":"pos"}` | symengine | SymEngine 0.15.0 Python bindings expose no assumptions/refine layer |
| rules_together | `{"p":0,"variant":"four_terms"}` | flint | FLINT has no rational-function rewriting API |
| rules_together | `{"p":0,"variant":"four_terms"}` | gmpy2 | gmpy2 is bignum-only: no rational-function rewriting |
| rules_together | `{"p":0,"variant":"four_terms"}` | numpy | NumPy has no rational-function rewriting API |
| rules_together | `{"p":0,"variant":"four_terms"}` | symengine | SymEngine 0.15.0 Python bindings expose no together() |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | flint | python-flint has no expression simplifier (FLINT kernels only) |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | gmpy2 | gmpy2 is bignum-only: no expression simplifier |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | symengine | SymEngine 0.15.0 Python wheel exposes no simplify()/rewrite engine |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| solve_inequality | `{"p":0,"variant":"product"}` | flint | FLINT has no inequality/set solver |
| solve_inequality | `{"p":0,"variant":"product"}` | gmpy2 | gmpy2 is bignum-only: no inequality solver |
| solve_inequality | `{"p":0,"variant":"product"}` | numpy | NumPy has no inequality/set solver |
| solve_inequality | `{"p":0,"variant":"product"}` | symbolica | Symbolica 3.0.2 has no inequality solver API (AtomCore::solve handles equations only) |
| solve_inequality | `{"p":0,"variant":"product"}` | symengine | SymEngine 0.15.0 Python bindings expose no inequality solver |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | flint | FLINT has no inequality/set solver |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | gmpy2 | gmpy2 is bignum-only: no inequality solver |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | numpy | NumPy has no inequality/set solver |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | symbolica | Symbolica 3.0.2 has no inequality solver API (AtomCore::solve handles equations only) |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | symengine | SymEngine 0.15.0 Python bindings expose no inequality solver |
| solve_inequality | `{"p":0,"variant":"quintic"}` | flint | FLINT has no inequality/set solver |
| solve_inequality | `{"p":0,"variant":"quintic"}` | gmpy2 | gmpy2 is bignum-only: no inequality solver |
| solve_inequality | `{"p":0,"variant":"quintic"}` | numpy | NumPy has no inequality/set solver |
| solve_inequality | `{"p":0,"variant":"quintic"}` | symbolica | Symbolica 3.0.2 has no inequality solver API (AtomCore::solve handles equations only) |
| solve_inequality | `{"p":0,"variant":"quintic"}` | symengine | SymEngine 0.15.0 Python bindings expose no inequality solver |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | flint | FLINT has no symbolic root solver (fmpz_poly.roots() only returns integer roots) |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | gmpy2 | gmpy2 is bignum-only: no symbolic root solver |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | numpy | NumPy has no symbolic solver (np.roots is numeric only) |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | flint | FLINT has no symbolic root solver (fmpz_poly.roots() only returns integer roots) |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | gmpy2 | gmpy2 is bignum-only: no symbolic root solver |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | numpy | NumPy has no symbolic solver (np.roots is numeric only) |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | flint | FLINT has no symbolic root solver (fmpz_poly.roots() only returns integer roots) |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | gmpy2 | gmpy2 is bignum-only: no symbolic root solver |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | numpy | NumPy has no symbolic solver (np.roots is numeric only) |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | flint | python-flint exposes no polynomial-system solver |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | gmpy2 | gmpy2 is bignum-only: no polynomial-system solver |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | symengine | SymEngine 0.15.0 solve() handles one univariate equation; there is no multivariate polynomial-system solver |
| solve_poly_system | `{"variant":"katsura3"}` | flint | python-flint exposes no polynomial-system solver |
| solve_poly_system | `{"variant":"katsura3"}` | gmpy2 | gmpy2 is bignum-only: no polynomial-system solver |
| solve_poly_system | `{"variant":"katsura3"}` | symengine | SymEngine 0.15.0 solve() handles one univariate equation; there is no multivariate polynomial-system solver |
| solve_q | `{"n":16,"rhs_cols":1}` | symbolica | Symbolica 3.0.2 exposes no matrix solve/LU API and no exact rational solution certificate; Atom::solve is a symbolic equation solver, not the matrix kernel this case measures |
| solve_q | `{"n":32,"rhs_cols":1}` | symbolica | Symbolica 3.0.2 exposes no matrix solve/LU API and no exact rational solution certificate; Atom::solve is a symbolic equation solver, not the matrix kernel this case measures |
| solve_q | `{"n":64,"rhs_cols":1}` | symbolica | Symbolica 3.0.2 exposes no matrix solve/LU API and no exact rational solution certificate; Atom::solve is a symbolic equation solver, not the matrix kernel this case measures |
| solve_q | `{"n":8,"rhs_cols":1}` | symbolica | Symbolica 3.0.2 exposes no matrix solve/LU API and no exact rational solution certificate; Atom::solve is a symbolic equation solver, not the matrix kernel this case measures |
| solve_univar | `{"eq":"exp_log"}` | symbolica | Symbolica Atom::solve returns no branches for transcendental isolation |
| solve_univar | `{"eq":"exp_log"}` | symengine | SymEngine Python wheel exposes no univariate solve |
| solve_univar | `{"eq":"factored5"}` | symengine | SymEngine Python wheel exposes no univariate solve |
| solve_univar | `{"eq":"quad"}` | symengine | SymEngine Python wheel exposes no univariate solve |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | symengine | SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | sympy | SymPy's Poly is dense (DMP) and sympy.polys.rings is pure Python: the 1000-term sparse product takes 434 s and the 4000-term one ~6,643 s, out of budget |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | symengine | SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | sympy | SymPy's Poly is dense (DMP) and sympy.polys.rings is pure Python: the 1000-term sparse product takes 434 s and the 4000-term one ~6,643 s, out of budget |
| sym_matrix | `{"variant":"charpoly_4x4"}` | flint | python-flint has no symbolic ring: fmpz_mat/fmpq_mat entries are concrete integers/rationals |
| sym_matrix | `{"variant":"charpoly_4x4"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | symbolica | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | flint | python-flint has no symbolic ring: fmpz_mat/fmpq_mat entries are concrete integers/rationals |
| sym_matrix | `{"variant":"det_4x4"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | symbolica | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | flint | python-flint has no symbolic ring: fmpz_mat/fmpq_mat entries are concrete integers/rationals |
| sym_matrix | `{"variant":"solve_4x4"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | symbolica | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| trig_identities_batch | `{"func":"fu","n":10}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| trig_identities_batch | `{"func":"fu","n":10}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| trig_morrie | `{"func":"fu"}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| trig_morrie | `{"func":"fu"}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| trig_morrie | `{"func":"trigsimp"}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| trig_morrie | `{"func":"trigsimp"}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| trig_nested | `{"func":"fu"}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| trig_nested | `{"func":"fu"}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| trig_nested | `{"func":"simplify"}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| trig_nested | `{"func":"simplify"}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| trig_nested | `{"func":"trigsimp"}` | symbolica | Symbolica has no Fu/trigsimp/simplify front end |
| trig_nested | `{"func":"trigsimp"}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |

## Unverified checksum groups

None.

## Isolated-directory checksum verification

The full-suite pass above is the `verification.md` scope. The same semantics are applied independently to the isolated directory, where the last run for each tag wins.

| records | groups | mismatches | unverified | skipped |
|---|---|---|---|---|
| 1135 | 41 | 0 | 0 | 32 |

## Informational checksum differences

Keys `terms`, `nodes`, `ngroups`, `n_terms` and `maxres` are compared but never gated; `maxres` has a separate per-leg threshold in Health.

| case | params | leg | difference |
|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | symbolica | ops: '6997' != 'na' |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | symbolica | ops: '4998' != 'na' |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | symbolica | ops: '4999' != 'na' |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | symbolica | ops: '2999' != 'na' |
| diff_nested | `{"order":1,"var":"x"}` | symbolica | ops: '30' != 'na' |
| diff_nested | `{"order":1,"var":"x"}` | symengine | ops: '30' != 'na' |
| diff_nested | `{"order":1,"var":"x"}` | sympy | ops: 30 !~ 32 |
| diff_nested | `{"order":2,"var":"x"}` | symbolica | ops: '72' != 'na' |
| diff_nested | `{"order":2,"var":"x"}` | symengine | ops: '72' != 'na' |
| diff_nested | `{"order":2,"var":"x"}` | sympy | ops: 72 !~ 31 |
| jacobian_5var | `{"entries":25,"vars":5}` | symbolica | ops: '139' != 'na' |
| jacobian_5var | `{"entries":25,"vars":5}` | symengine | ops: '139' != 'na' |
| jacobian_5var | `{"entries":25,"vars":5}` | sympy | ops: 139 !~ 128 |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | numpy | primes: '3' != 'na' |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | sympy | primes: '3' != 'na' |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | numpy | instrs: '525' != 'na' |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | numpy | slots: '216' != 'na' |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | symbolica | instrs: '525' != 'na' |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | symbolica | slots: '216' != 'na' |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | sympy | instrs: '525' != 'na' |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | sympy | slots: '216' != 'na' |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | numpy | instrs: '40' != 'na' |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | numpy | slots: '15' != 'na' |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | symbolica | instrs: '40' != 'na' |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | symbolica | slots: '15' != 'na' |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | sympy | instrs: '40' != 'na' |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | sympy | slots: '15' != 'na' |
| numerical_roots | `{"p":0,"variant":"deg20"}` | numpy | maxres: 1.09139364213e-09 !~ 6.18874764768e-08 |
| rules_cancel | `{"deg":6,"vars":3}` | symbolica | ops: '13' != 'na' |
| rules_cancel | `{"deg":6,"vars":3}` | sympy | ops: 13 !~ 11 |
| rules_expand | `{"d":12,"vars":4}` | symbolica | ops: '2401' != 'na' |
| rules_expand | `{"d":12,"vars":4}` | symengine | ops: '2401' != 'na' |
| rules_expand | `{"d":8,"vars":4}` | symbolica | ops: '773' != 'na' |
| rules_expand | `{"d":8,"vars":4}` | symengine | ops: '773' != 'na' |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | symbolica | nodes: 140833 !~ 143671 |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | sympy | nodes: 140833 !~ 592923 |
| trig_identities_batch | `{"func":"fu","n":10}` | sympy | ops: 50 !~ 11 |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | sympy | ops: 19 !~ 17 |
| trig_morrie | `{"func":"fu"}` | sympy | ops: 10 !~ 5 |
| trig_nested | `{"func":"fu"}` | sympy | ops: 10 !~ 5 |
| trig_nested | `{"func":"fu"}` | sympy | terms: 4 !~ 3 |

## Evidence inventory

| path | status | detail |
|---|---|---|
| `benchmarks/compare/results-p5d4/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5d4/flint.jsonl, benchmarks/compare/results-p5d4/gmpy2.jsonl, benchmarks/compare/results-p5d4/numpy.jsonl, benchmarks/compare/results-p5d4/symbolica.jsonl, benchmarks/compare/results-p5d4/symengine.jsonl, benchmarks/compare/results-p5d4/sympy.jsonl, benchmarks/compare/results-p5d4/zym-1t.jsonl, benchmarks/compare/results-p5d4/zym.jsonl; records=1146 |
| `benchmarks/compare/results-p5d4-isolated/*.jsonl` | found | 385 file(s): benchmarks/compare/results-p5d4-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-p5d4-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-p5d4-isolated/flint.bigint_mul.run3.jsonl, benchmarks/compare/results-p5d4-isolated/flint.bigint_mul.run4.jsonl, benchmarks/compare/results-p5d4-isolated/flint.bigint_mul.run5.jsonl, benchmarks/compare/results-p5d4-isolated/flint.det_z.run1.jsonl, benchmarks/compare/results-p5d4-isolated/flint.det_z.run2.jsonl, benchmarks/compare/results-p5d4-isolated/flint.det_z.run3.jsonl ...; records=1135 |
| `benchmarks/compare/results-p5d4/memory/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5d4/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-p5d4/memory/audit_calculus_leak.jsonl, benchmarks/compare/results-p5d4/memory/audit_groebner_linalg_leak.jsonl, benchmarks/compare/results-p5d4/memory/audit_rules_leak.jsonl, benchmarks/compare/results-p5d4/memory/det_z.jsonl, benchmarks/compare/results-p5d4/memory/factor_mpoly.jsonl, benchmarks/compare/results-p5d4/memory/factor_z.jsonl, benchmarks/compare/results-p5d4/memory/fateman_zp.jsonl; records=62 |
| `benchmarks/compare/results-p5d4/memory/*.time` | found | 8 file(s): benchmarks/compare/results-p5d4/memory/audit_algebra_leak.time, benchmarks/compare/results-p5d4/memory/audit_calculus_leak.time, benchmarks/compare/results-p5d4/memory/audit_groebner_linalg_leak.time, benchmarks/compare/results-p5d4/memory/audit_rules_leak.time, benchmarks/compare/results-p5d4/memory/det_z.time, benchmarks/compare/results-p5d4/memory/factor_mpoly.time, benchmarks/compare/results-p5d4/memory/factor_z.time, benchmarks/compare/results-p5d4/memory/fateman_zp.time |
| `benchmarks/compare/results-p5d4/drift.tsv` | found | file present |
| `benchmarks/compare/results-p5d4/workspace.md` | found | file present |
| `benchmarks/compare/results-p5d4/verification.md` | found | file present |
| `benchmarks/compare/results-p5d4/kernel-hashes-before.txt` | found | file present |
| `benchmarks/compare/results-p42/zym.jsonl` | found | file present |
| `benchmarks/compare/results-p42/zym-1t.jsonl` | found | file present |
| `benchmarks/compare/results-p42/flint.jsonl` | found | file present |
| `benchmarks/compare/results-p42/sympy.jsonl` | found | file present |
| `benchmarks/compare/results-p42/symengine.jsonl` | found | file present |
| `benchmarks/compare/results-p42/numpy.jsonl` | found | file present |
| `benchmarks/compare/results-p42/symbolica.jsonl` | found | file present |
| `benchmarks/compare/results-p42-isolated/zym.jsonl` | found | file present |
| `benchmarks/compare/results-p42-isolated/zym-1t.jsonl` | found | file present |

Evidence rows present: 17; missing: 0.

## Method notes

- Gate times are the minimum `min_ms` among the five isolated fresh-process records for the tag and family. A gate is `missing` when either side has no record or fewer than five non-skipped runs; a ratio gate never passes without its reference record.
- `CASE` compares full-suite `min_ms` against `results-p42/*.jsonl`; `MCASE` compares the current isolated best against `results-p42-isolated/*.jsonl` (those Phase 4.2 files hold one record per case, not a five-run best). Both flag above 1.15x.
- `LEAK` passes a managed run only when `base_big_after - base_big == 0`; unmanaged deltas are reported but not gated. All deltas are printed.
- Checksums: the full-suite pass uses exactly the `verify_p5ab.py` grouping and semantics (zym baseline, last record per leg, exact integer/string keys, declared float tolerances, unclassified keys exact-text, `maxres` < 1e-10 per leg). The isolated pass applies the same rules separately.
- Memory JSONL is used for peak-RSS context only; its process-local arena/RSS counters are not cross-leg verified (each memory run is a separate single-process invocation).
- Kernel integrity recomputes SHA-256 over every `crates/**/*.rs` and `crates/**/*.wgsl` and compares with `kernel-hashes-before.txt`.
- Informational keys are never gated: value differences are listed for information only; a one-sided informational key is still a key-presence mismatch under the verifier rules.
- Host drift is reported as end/start; a ratio of 1.5x or more raises a `drift` flag because absolute-gate timings may then be throttled.
- Thread counts: `zym-1t` is the tag contract (`RAYON_NUM_THREADS=1` in `benchmarks/compare/run_p5ab.sh`); `zym` uses the host default, which is reported only when the evidence records it.
