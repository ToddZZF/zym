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
| cases_flagged | 1 |
| max_regression_ratio | 1.3413 |
| drift_ratio_end_over_start | 0.9506 |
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
| version_source | benchmarks/compare/results-p5d2/verification.md, benchmarks/compare/results-p5d2/workspace.md |
| full_suite_records | 1056 |
| full_suite_records_zym | 216 |
| full_suite_records_zym-1t | 216 |
| full_suite_records_flint | 117 |
| full_suite_records_sympy | 142 |
| full_suite_records_symengine | 117 |
| full_suite_records_numpy | 72 |
| full_suite_records_gmpy2 | 69 |
| full_suite_records_symbolica | 107 |
| full_suite_skipped_records | 280 |
| isolated_records | 4620 |
| isolated_records_zym | 600 |
| isolated_records_zym-1t | 600 |
| isolated_records_flint | 615 |
| isolated_records_sympy | 0 |
| isolated_records_symengine | 655 |
| isolated_records_numpy | 495 |
| isolated_records_gmpy2 | 0 |
| isolated_records_symbolica | 1655 |
| isolated_skipped_records | 2600 |
| memory_jsonl_records | 62 |
| memory_time_files | 8 |
| drift_rows | 2 |
| p42_full_suite_records | 407 |
| p42_isolated_records | 112 |
| p42_baseline_files_present | 9 |
| checksum_records | 1056 |
| checksum_payload_records | 776 |
| checksum_groups | 216 |
| checksum_mismatch_legs | 0 |
| checksum_mismatch_keys | 0 |
| checksum_unverified_groups | 0 |
| checksum_skipped_records | 280 |
| checksum_informational_diffs | 39 |
| checksum_unclassified_keys | base_after, base_before, base_big, base_big_after, base_big_delta, base_ext_after, base_ext_before, cp, den_deg, den_terms, det, detb, detu, h, hits, im0, iml, imm, j0, j1, j10, j11, j12, j13, j14, j15, j16, j17, j18, j19, j2, j20, j21, j22, j23, j24, j3, j4, j5, j6, j7, j8, j9, lovasz, magsum, max, min, num_deg, num_terms, rank, re0, rel, rem, s, scratch_after, scratch_before, scratch_big, scratch_big_after, scratch_ext_after, scratch_ext_before, size, sol, ua, val, vlast, w |
| isolated_checksum_records | 4620 |
| isolated_checksum_groups | 120 |
| isolated_checksum_mismatches | 0 |
| isolated_checksum_unverified_groups | 0 |
| memory_checksums_not_cross_verified | 62 |
| maxres_checked_legs | 22 |
| maxres_violations | 0 |
| maxres_limits | deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7) |
| spec_defect_maxres | SPEC_DEFECT numerical_roots maxres: deg10 < 1e-10 is unchanged; deg20 < 1e-8 (nearest-double legs) and < 1e-7 (numpy). p(x)=x^20-55x^16+1023x^12-7645x^8+21076x^4-14400 = (u-1)(u-4)(u-9)(u-16)(u-25), u=x^4; roots are +-1, +-sqrt2, +-sqrt3, +-2, +-sqrt5. At the nearest double to sqrt5 (2.23606797749979), exact \|p\| = 3.52620042851536e-10 > 1e-10; p'(sqrt5) = 3.24569739070049e6 and ulp = 4.440892098500626e-16, so a half-ulp root perturbation is ~7.2069e-10, and the adjacent doubles give \|p\| = 1.08875914679705e-9 and 1.79399923250014e-9, so no f64 root can reach 1e-10. Observed floors: zym/zym-1t 8.94942786545e-10, flint/sympy 4.58385329694e-10, symbolica 3.52620042852e-10, numpy np.roots 6.18874764768e-8. No benchmark value was changed; only this per-case threshold was calibrated. |
| isolated_groups | 600 |
| isolated_measured_groups | 404 |
| isolated_groups_below_5 | 0 |
| case_rows | 432 |
| cases_new_without_baseline | 186 |
| cases_without_current | 0 |
| mcase_rows | 90 |
| mcase_new_without_baseline | 150 |
| leak_rows | 92 |
| kernel_files_checked | 178 |
| kernel_edits | 0 |
| logical_cores | 16 |
| threads_zym | host default (count not recorded) |
| threads_zym-1t | 1 (tag contract: RAYON_NUM_THREADS=1) |
| threads_source | tag contract only |
| drift_start_ms | 3.206053 |
| drift_mid_ms | missing |
| drift_end_ms | 3.047628 |
| drift_ratio_end_over_start | 0.9506 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002385 | flint | 0.001513 | 1.5763 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.039293 | flint | 0.024275 | 1.6187 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.172400 | flint | 0.123129 | 1.4002 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.409722 | flint | 0.475605 | 0.8615 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005330 | flint | 0.005039 | 1.0577 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.113231 | flint | 0.115485 | 0.9805 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.323121 | flint | 0.415223 | 0.7782 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.058960 | symengine | 0.071864 | 0.8204 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.147113 | symengine | 0.188711 | 0.7796 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009718 | symbolica | 0.008616 | 1.1279 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002705 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.314324 | numpy | 2.710692 | 0.1160 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.531589 | numpy | 70.467408 | 0.0643 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.774781 | numpy | 2.710692 | 1.0236 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.303765 | symbolica | 4.509798 | 0.9543 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.017012 | flint | 0.014648 | 1.1614 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.068958 | flint | 0.084147 | 0.8195 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.225009 | flint | 0.188651 | 1.1927 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.481967 | 0.920456 | 0.5236 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000031 | 0.000060 | 0.5167 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.667862 | 1.198796 | 0.5571 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.785050 | 1.445184 | 0.5432 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 178.620696 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 339.903961 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.973932 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 175.004510 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 338.138657 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 6.556648 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 34.504751 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 256.829359 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 4.532631 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1497.424626 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 80.555018 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 33.554204 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 260.360778 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 5.376451 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1726.350523 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 80.947136 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"charpoly","vary":true}` | 3.757239 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"det","vary":true}` | 2.518825 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"groebner_expr","vary":true}` | 4.911745 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"inv","vary":true}` | 11.532211 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve","vary":true}` | 5.937564 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve_expr","vary":true}` | 10.392031 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 21.943159 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.334945 | 39.465728 | 0.1859 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 10.018137 | 44.349432 | 0.2259 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.761477 | 5.638337 | 0.4898 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 6.024898 | 6.555475 | 0.9191 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 22.769316 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 188.169397 | 413.239721 | 0.4554 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 247.844286 | 562.590981 | 0.4405 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.718888 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 565.343741 | 1293.111299 | 0.4372 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 741.668556 | 1777.623229 | 0.4172 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 16.822383 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 26.298601 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.571264 | 37.110669 | 0.2040 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 10.407390 | 52.926556 | 0.1966 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 4.383554 | 6.570371 | 0.6672 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.861474 | 9.085348 | 0.6452 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 23.615571 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 186.714262 | 424.929806 | 0.4394 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 254.344237 | 605.917504 | 0.4198 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.119342 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 580.161278 | 1306.972661 | 0.4439 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 740.375601 | 1755.652466 | 0.4217 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 17.515122 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003436 | 0.006823 | 0.5036 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.014337 | 0.028543 | 0.5023 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.269241 | 0.499057 | 0.5395 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.020057 | 0.037850 | 0.5299 | ok | zym |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.020959 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.027160 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.032110 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.029154 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_x4"}` | 0.025417 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"euler_e"}` | 0.012223 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.047779 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"sin_over_x"}` | 0.013035 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.028103 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"x_log_x"}` | 0.001022 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"exp_sin_12"}` | 0.010740 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.010219 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"log_cos_12"}` | 0.007454 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.010409 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.023483 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"tan_16"}` | 0.013615 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.040205 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.034524 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"poly_k3"}` | 0.014377 | n/a | n/a | ok | zym |
| det_z | `{"n":128}` | 7.028666 | 11.198666 | 0.6276 | ok | zym |
| det_z | `{"n":16}` | 0.040996 | 0.081111 | 0.5054 | ok | zym |
| det_z | `{"n":32}` | 0.225790 | 0.326055 | 0.6925 | ok | zym |
| det_z | `{"n":48}` | 0.374486 | 0.848336 | 0.4414 | ok | zym |
| det_z | `{"n":64}` | 2.457933 | 4.719003 | 0.5209 | ok | zym |
| det_z | `{"n":8}` | 0.002414 | 0.004609 | 0.5238 | ok | zym |
| det_z | `{"n":96}` | 2.012654 | 3.222826 | 0.6245 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 102.699752 | 195.527901 | 0.5252 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.267708 | 0.572102 | 0.4679 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 2.110456 | 3.937674 | 0.5360 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 13.964811 | 25.383420 | 0.5502 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.036558 | 0.070791 | 0.5164 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002614 | 0.008426 | 0.3102 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.010059 | 0.017934 | 0.5609 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000792 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001042 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.169035 | 0.334842 | 0.5048 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.018865 | 0.038100 | 0.4951 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.811961 | 1.699225 | 0.4778 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.074809 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.408801 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.201404 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.505841 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.058068 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.038813 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.173763 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.053750 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.041598 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.186517 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.290481 | 0.600124 | 0.4840 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.658525 | 1.271281 | 0.5180 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.326227 | 2.676771 | 0.4955 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.097561 | 0.249183 | 0.3915 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.959064 | 2.809358 | 0.3414 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.804188 | 9.262320 | 0.3028 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.616465 | 47.243276 | 0.2882 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007864 | 0.038982 | 0.2017 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.017222 | 0.090598 | 0.1901 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.012864 | 0.042329 | 0.3039 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.030006 | 0.104514 | 0.2871 | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.013826 | n/a | n/a | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.175377 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.013064 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"katsura3_q"}` | 0.039493 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"hnf_8x8"}` | 0.093905 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"lll_10x10"}` | 0.028112 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"snf_6x6"}` | 0.009217 | n/a | n/a | ok | zym |
| inv_z | `{"n":16}` | 0.168163 | 0.336395 | 0.4999 | ok | zym |
| inv_z | `{"n":32}` | 3.975948 | 6.002112 | 0.6624 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.171910 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005330 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024044 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.035886 | 0.065752 | 0.5458 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 21.370600 | 34.599224 | 0.6177 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.412677 | 3.830954 | 0.6298 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.044373 | 0.093494 | 0.4746 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 17.198971 | 34.369525 | 0.5004 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.627216 | 1.115590 | 0.5622 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.142325 | 5.260148 | 0.4073 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.120765 | 0.287286 | 0.4204 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.050394 | 0.104825 | 0.4807 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.123690 | 0.257020 | 0.4812 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037780 | 0.105617 | 0.3577 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 5.471081 | 8.526177 | 0.6417 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 9.903090 | 19.055201 | 0.5197 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.044011 | 0.082735 | 0.5320 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.373345 | 1.871550 | 0.1995 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.457040 | 2.685137 | 0.9151 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004719 | 0.009938 | 0.4748 | ok | zym |
| mna_ladder | `{"nodes":100}` | 83.800992 | 146.461172 | 0.5722 | ok | zym |
| mna_ladder | `{"nodes":200}` | 629.921345 | 1130.571678 | 0.5572 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.766067 | 3.450757 | 0.5118 | ok | zym |
| mna_ladder | `{"nodes":50}` | 17.885466 | 32.900477 | 0.5436 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027851 | 0.057397 | 0.4852 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.121799 | 6.161814 | 0.5066 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.266305 | 0.515688 | 0.5164 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 1.062657 | 2.047147 | 0.5191 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 2.119353 | 5.932564 | 0.3572 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006282 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.030347 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 1.018414 | 1.999198 | 0.5094 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 4.858390 | 10.596596 | 0.4585 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022281 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001242 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.010169 | 0.020258 | 0.5020 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 1.024696 | 1.997446 | 0.5130 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.032160 | 0.054431 | 0.5908 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.026850 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.016921 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.015799 | 0.297524 | 0.0531 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.066474 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.168834 | 0.623272 | 0.2709 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.062677 | 0.196036 | 0.3197 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.063939 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.011492 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001453 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001593 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001263 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.023223 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.345753 | 0.558491 | 0.6191 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.462752 | 2.660550 | 0.5498 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.022361 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.005810 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.015919 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.150269 | 0.246309 | 0.6101 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.121156 | 0.229529 | 0.5278 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.013224 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.012523 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.029906 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052728 | 0.105296 | 0.5008 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.404282 | 0.796060 | 0.5079 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.795380 | 3.337829 | 0.5379 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005781 | 0.011402 | 0.5070 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.168794 | 0.327890 | 0.5148 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 3.636897 | 6.506380 | 0.5590 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 6.694226 | 16.866780 | 0.3969 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.012453 | 0.016330 | 0.7626 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.028624 | 0.064530 | 0.4436 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.005610 | 0.024827 | 0.2260 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.786060 | 24.733583 | 0.6787 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 217.673649 | 375.526195 | 0.5796 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.009918 | 0.034203 | 0.2900 | ok | zym |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.046145 | n/a | n/a | ok | zym |
| sym_matrix | `{"variant":"det_4x4"}` | 0.047990 | n/a | n/a | ok | zym |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.410624 | n/a | n/a | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.429228 | 2.677692 | 0.5338 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.282275 | 4.300069 | 0.5308 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.188280 | 0.325036 | 0.5793 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.385547 | 0.665080 | 0.5797 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.462250 | 0.795995 | 0.5807 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.497465 | 0.833304 | 0.5970 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.619362 | 1.131569 | 0.5473 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002755 | 0.006271 | 0.4393 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.070211 | 0.142244 | 0.4936 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017132 | 0.034704 | 0.4937 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.036258 | 0.072645 | 0.4991 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.180697 | 7.630679 | 0.5479 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.342087 | 0.672539 | 0.5087 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.463462 | 1.058870 | 0.4377 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000050 | 0.000060 | 0.8333 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.583345 | 1.133418 | 0.5147 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.726431 | 1.482498 | 0.4900 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 173.098374 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 339.394295 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.349392 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 174.701868 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 369.520137 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 3.757741 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 34.184249 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 284.892093 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 4.567406 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1621.072480 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 82.237017 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 34.693797 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 293.539049 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 5.054612 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1589.396501 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 83.887719 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"charpoly","vary":true}` | 3.816680 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"det","vary":true}` | 2.642295 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"groebner_expr","vary":true}` | 4.715891 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"inv","vary":true}` | 12.152325 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve","vary":true}` | 5.565183 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve_expr","vary":true}` | 10.033976 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 20.028917 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.413841 | 26.142860 | 0.2836 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 9.219830 | 35.889929 | 0.2569 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.688672 | 5.706500 | 0.4712 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 3.676379 | 6.543156 | 0.5619 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 21.415618 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 185.063032 | 417.217996 | 0.4436 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 240.854956 | 591.292750 | 0.4073 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.421213 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 578.362685 | 1340.621536 | 0.4314 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 750.120365 | 1817.855306 | 0.4126 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 14.957294 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 21.835587 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.557769 | 29.787834 | 0.2537 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 9.970387 | 38.078027 | 0.2618 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.827089 | 6.414630 | 0.5966 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.084789 | 8.406452 | 0.6049 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 21.176893 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 182.407172 | 442.474632 | 0.4122 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 253.930078 | 627.660655 | 0.4046 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 2.845884 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 575.762385 | 1289.844521 | 0.4464 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 737.272604 | 1765.721784 | 0.4175 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 15.958296 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003446 | 0.006742 | 0.5111 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014267 | 0.028473 | 0.5011 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.436282 | 0.844901 | 0.5164 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.019216 | 0.037270 | 0.5156 | ok | zym-1t |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.020448 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.030146 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.051136 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.033573 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_x4"}` | 0.026759 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"euler_e"}` | 0.014206 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.051155 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"sin_over_x"}` | 0.012022 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.027551 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"x_log_x"}` | 0.001022 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"exp_sin_12"}` | 0.010680 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.010289 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"log_cos_12"}` | 0.007233 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.010239 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.030266 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"tan_16"}` | 0.013665 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.043882 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.037039 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"poly_k3"}` | 0.015639 | n/a | n/a | ok | zym-1t |
| det_z | `{"n":128}` | 24.371686 | 47.032317 | 0.5182 | ok | zym-1t |
| det_z | `{"n":16}` | 0.040585 | 0.080539 | 0.5039 | ok | zym-1t |
| det_z | `{"n":32}` | 0.459014 | 0.917156 | 0.5005 | ok | zym-1t |
| det_z | `{"n":48}` | 1.431383 | 2.762618 | 0.5181 | ok | zym-1t |
| det_z | `{"n":64}` | 2.416666 | 4.767146 | 0.5069 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002414 | 0.004999 | 0.4829 | ok | zym-1t |
| det_z | `{"n":96}` | 11.783340 | 25.082508 | 0.4698 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 97.185105 | 186.311236 | 0.5216 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.268779 | 0.544563 | 0.4936 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 2.150380 | 3.973360 | 0.5412 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 14.617782 | 26.891561 | 0.5436 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.036629 | 0.071202 | 0.5144 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002725 | 0.007795 | 0.3496 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009257 | 0.018074 | 0.5122 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000792 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001122 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.167822 | 0.335775 | 0.4998 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.019015 | 0.038021 | 0.5001 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.817471 | 1.621326 | 0.5042 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.072685 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.398111 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.203910 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.519386 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.061064 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.040446 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.147826 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.050795 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.045094 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.197888 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.728645 | 1.954095 | 0.3729 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.194171 | 6.403404 | 0.3427 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.713519 | 13.142998 | 0.4347 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.216122 | 0.631084 | 0.3425 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.910693 | 3.652916 | 0.2493 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 11.954981 | 46.440665 | 0.2574 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 84.903992 | 344.937715 | 0.2461 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007724 | 0.039443 | 0.1958 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.017412 | 0.092081 | 0.1891 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.012503 | 0.045334 | 0.2758 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.029294 | 0.104174 | 0.2812 | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.013555 | n/a | n/a | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.168784 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.015078 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"katsura3_q"}` | 0.037660 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"hnf_8x8"}` | 0.094896 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"lll_10x10"}` | 0.028543 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"snf_6x6"}` | 0.008886 | n/a | n/a | ok | zym-1t |
| inv_z | `{"n":16}` | 0.169385 | 0.325946 | 0.5197 | ok | zym-1t |
| inv_z | `{"n":32}` | 2.263391 | 3.564451 | 0.6350 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.155289 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005160 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024245 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.035666 | 0.064160 | 0.5559 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 27.687420 | 42.613456 | 0.6497 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 3.631876 | 7.102112 | 0.5114 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.053730 | 0.079358 | 0.6771 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 19.249090 | 34.750978 | 0.5539 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.209791 | 8.288901 | 0.5079 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.074640 | 3.731922 | 0.5559 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.126556 | 0.228695 | 0.5534 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.045775 | 0.098704 | 0.4638 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.114703 | 0.229477 | 0.4998 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035837 | 0.072485 | 0.4944 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 44.230145 | 92.257919 | 0.4794 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.723509 | 10.260749 | 0.6553 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042830 | 0.083705 | 0.5117 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.781204 | 5.533524 | 0.5026 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.729487 | 2.568248 | 0.6734 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004588 | 0.009628 | 0.4765 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 132.363030 | 243.379934 | 0.5439 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1120.171062 | 2118.835717 | 0.5287 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.776113 | 3.443345 | 0.5158 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 20.100933 | 33.312608 | 0.6034 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027791 | 0.057036 | 0.4873 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.222184 | 6.214338 | 0.5185 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.263670 | 0.525287 | 0.5020 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 1.040936 | 2.052738 | 0.5071 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 1.701746 | 3.191856 | 0.5332 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006221 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.030006 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 1.014578 | 1.984572 | 0.5112 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 12.546249 | 23.919042 | 0.5245 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022562 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001352 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010499 | 0.021960 | 0.4781 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 1.029986 | 1.975946 | 0.5213 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.027922 | 0.098122 | 0.2846 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.030146 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.018264 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.012353 | 0.162893 | 0.0758 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.067024 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.162682 | 0.362444 | 0.4488 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.061855 | 0.128740 | 0.4805 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.101529 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.022171 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001503 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001483 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001182 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.029294 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.332288 | 0.543812 | 0.6110 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.441512 | 2.637327 | 0.5466 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.021951 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.006211 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.015388 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.321217 | 0.239476 | 1.3413 | flag | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.160308 | 0.218958 | 0.7321 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.013325 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.017122 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.027892 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052147 | 0.105427 | 0.4946 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.401467 | 0.796993 | 0.5037 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.706705 | 3.385137 | 0.5042 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005831 | 0.011372 | 0.5128 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.168754 | 0.321317 | 0.5252 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.761687 | 3.441862 | 0.5118 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 19.557041 | 33.137759 | 0.5902 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.006803 | 0.013895 | 0.4896 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.021460 | 0.060984 | 0.3519 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.006362 | 0.024496 | 0.2597 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 50.154198 | 87.436406 | 0.5736 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 601.350772 | 1077.107977 | 0.5583 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.009378 | 0.033903 | 0.2766 | ok | zym-1t |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.047258 | n/a | n/a | ok | zym-1t |
| sym_matrix | `{"variant":"det_4x4"}` | 0.047789 | n/a | n/a | ok | zym-1t |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.381881 | n/a | n/a | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.308314 | 2.764093 | 0.4733 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.085750 | 4.462762 | 0.4674 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.169405 | 0.327769 | 0.5168 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.343178 | 0.668333 | 0.5135 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.403070 | 0.806249 | 0.4999 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.423328 | 0.918178 | 0.4611 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.561635 | 1.138748 | 0.4932 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002766 | 0.006371 | 0.4342 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.068838 | 0.140161 | 0.4911 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.017061 | 0.034725 | 0.4913 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.036167 | 0.072485 | 0.4990 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.217296 | 8.035828 | 0.5248 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.342527 | 0.674485 | 0.5078 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.225009 | 0.469013 | 0.4798 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019226 | 0.037830 | 0.5082 | ok | zym |
| det_z | `{"n":128}` | 6.959544 | 12.909911 | 0.5391 | ok | zym |
| det_z | `{"n":16}` | 0.039293 | 0.080771 | 0.4865 | ok | zym |
| det_z | `{"n":32}` | 0.172400 | 0.395978 | 0.4354 | ok | zym |
| det_z | `{"n":48}` | 0.409722 | 1.058394 | 0.3871 | ok | zym |
| det_z | `{"n":64}` | 2.394644 | 4.721993 | 0.5071 | ok | zym |
| det_z | `{"n":8}` | 0.002385 | 0.004598 | 0.5187 | ok | zym |
| det_z | `{"n":96}` | 1.658305 | 4.277518 | 0.3877 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002755 | 0.006783 | 0.4062 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009718 | 0.018133 | 0.5359 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.323121 | 0.641394 | 0.5038 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.715872 | 1.557399 | 0.4597 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.299657 | 3.138120 | 0.4142 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.113231 | 0.254063 | 0.4457 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.943244 | 3.329426 | 0.2833 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 3.048030 | 10.627287 | 0.2868 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.179455 | 48.248528 | 0.2732 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.451960 | 1.307783 | 0.3456 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.678763 | 4.468215 | 0.3757 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.110736 | 0.223927 | 0.4945 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.044713 | 0.092873 | 0.4814 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.104284 | 0.303374 | 0.3437 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035536 | 0.071964 | 0.4938 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.531589 | 9.428766 | 0.4806 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.359158 | 10.459255 | 0.7036 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042098 | 0.082874 | 0.5080 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.314324 | 1.145953 | 0.2743 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.470254 | 1.947054 | 0.7551 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003957 | 0.007624 | 0.5190 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.147113 | 0.355972 | 0.4133 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.058960 | 0.123059 | 0.4791 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.104004 | 0.206604 | 0.5034 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.094505 | 0.191467 | 0.4936 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.051546 | 0.108783 | 0.4738 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.388282 | 0.900385 | 0.4312 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.698740 | 4.347569 | 0.3907 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005330 | 0.010740 | 0.4963 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.005440 | 0.011301 | 0.4814 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.019226 | 0.045845 | 0.4194 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.004759 | 0.013866 | 0.3432 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002725 | 0.006392 | 0.4263 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.068958 | 0.141354 | 0.4878 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017012 | 0.034724 | 0.4899 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.434699 | 0.851074 | 0.5108 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.019036 | 0.037690 | 0.5051 | ok | zym-1t |
| det_z | `{"n":128}` | 23.675990 | 46.696379 | 0.5070 | ok | zym-1t |
| det_z | `{"n":16}` | 0.039684 | 0.078126 | 0.5079 | ok | zym-1t |
| det_z | `{"n":32}` | 0.449957 | 0.963082 | 0.4672 | ok | zym-1t |
| det_z | `{"n":48}` | 1.404772 | 3.032182 | 0.4633 | ok | zym-1t |
| det_z | `{"n":64}` | 2.381049 | 5.147477 | 0.4626 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002375 | 0.004538 | 0.5234 | ok | zym-1t |
| det_z | `{"n":96}` | 11.706555 | 22.708968 | 0.5155 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002705 | 0.005059 | 0.5347 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009728 | 0.018284 | 0.5320 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.703148 | 1.921145 | 0.3660 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.206524 | 5.192413 | 0.4250 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.981996 | 13.114877 | 0.4561 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.228565 | 0.631395 | 0.3620 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.937584 | 3.949750 | 0.2374 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 11.221844 | 47.478274 | 0.2364 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 78.183248 | 331.849434 | 0.2356 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.303765 | 8.179803 | 0.5261 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.842597 | 5.625641 | 0.3275 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.111648 | 0.221412 | 0.5043 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.047438 | 0.091390 | 0.5191 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.104644 | 0.206805 | 0.5060 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035316 | 0.073136 | 0.4829 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.522371 | 93.161041 | 0.4672 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.348397 | 19.116457 | 0.3844 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042128 | 0.082644 | 0.5098 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.774781 | 5.511476 | 0.5035 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.542570 | 2.504681 | 0.6159 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004007 | 0.007904 | 0.5070 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.150089 | 0.347988 | 0.4313 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.058659 | 0.123139 | 0.4764 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.104184 | 0.215321 | 0.4839 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.095217 | 0.194613 | 0.4893 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052137 | 0.105797 | 0.4928 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.393462 | 0.781734 | 0.5033 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.701555 | 3.416799 | 0.4980 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005350 | 0.010730 | 0.4986 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.005400 | 0.011271 | 0.4791 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.019296 | 0.046116 | 0.4184 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.004659 | 0.014187 | 0.3284 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002685 | 0.006542 | 0.4104 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.068508 | 0.145180 | 0.4719 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016841 | 0.034704 | 0.4853 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.54 | 128 | pass | path=benchmarks/compare/results-p5d2/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_calculus_leak | 17.26 | 64 | pass | path=benchmarks/compare/results-p5d2/memory/audit_calculus_leak.time; tag=mem-audit_calculus_leak; peak_source=/usr/bin/time -v; jsonl_records=10; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_calculus_leak --reps-scale 0.2 --only-case audit_calculus_leak |
| audit_groebner_linalg_leak | 7.18 | 64 | pass | path=benchmarks/compare/results-p5d2/memory/audit_groebner_linalg_leak.time; tag=mem-audit_groebner_linalg_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_groebner_linalg_leak --reps-scale 0.2 --only-case audit_groebner_linalg_leak |
| audit_rules_leak | 10.84 | 64 | pass | path=benchmarks/compare/results-p5d2/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.84 | none | info | path=benchmarks/compare/results-p5d2/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.43 | none | info | path=benchmarks/compare/results-p5d2/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 5.94 | none | info | path=benchmarks/compare/results-p5d2/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 32.57 | 45 | pass | path=benchmarks/compare/results-p5d2/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

## Leak audit

| op | managed | base_big_delta | base_node_delta | scratch_node_delta | scratch_ext_delta | rss_delta_kb | status | detail |
|---|---|---|---|---|---|---|---|---|
| factor_univariate_z | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_univariate_z | true | 0 | 0 | 0 | 0 | 12 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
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
| integrate | false | 0 | 0 | 0 | 0 | 3108 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 2032 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 24 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 164 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2380 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 3108 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 2044 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 24 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 132 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2524 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| charpoly | true | 0 | n/a | n/a | n/a | 12 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| det | true | 0 | n/a | n/a | n/a | 80 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| groebner_expr | true | 0 | n/a | n/a | n/a | 364 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| inv | true | 0 | n/a | n/a | n/a | 52 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve | true | 0 | n/a | n/a | n/a | 36 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve_expr | true | 0 | n/a | n/a | n/a | 0 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| charpoly | true | 0 | n/a | n/a | n/a | 8 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| det | true | 0 | n/a | n/a | n/a | 80 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| groebner_expr | true | 0 | n/a | n/a | n/a | 296 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| inv | true | 0 | n/a | n/a | n/a | 56 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve | true | 0 | n/a | n/a | n/a | 36 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve_expr | true | 0 | n/a | n/a | n/a | 0 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 6678 | 0 | n/a | 160 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 1504 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 244 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 40 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 236 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 64 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| solve_inequality | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| solve_inequality | true | 0 | 4879 | 0 | n/a | 124 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 6678 | 0 | n/a | 156 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 1504 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 264 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 48 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 232 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 76 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| checksum_verification | pass | records=1056 groups=216 mismatches=0 mismatch_keys=0 unverified=0 skipped=280 isolated_mismatches=0 |
| isolated_checksum_verification | pass | records=4620 groups=120 mismatches=0 unverified=0 skipped=196; last run per tag wins |
| drift_evidence | pass | rows=2 start=3.206053 end=3.047628 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=200; attempt_groups=600 measured_groups=404 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=178 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=92 managed=52 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=22 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=8 jsonl_files=8 rows=8 |
| memory_fateman_zp | pass | peaks=8.54 MB, 17.26 MB, 7.18 MB, 10.84 MB, 32.57 MB limit=45 MB |
| verification_md | pass | reported_records=1056 reported_groups=216 reported_mismatches=0 reported_unverified=0 computed_records=1056 computed_groups=216 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-p5d2/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| start | 3.206053 |
| end | 3.047628 |

end/start = 0.9506 (start=start, end=end)

## Flags

| id | kind | detail |
|---|---|---|
| case-regression-solve-lin-sys-16-component-size-8-components-2-regime-large-vars-16-zym-1t | case_regression | full-suite zym-1t solve_lin_sys_16 {"component_size":8,"components":2,"regime":"large","vars":16}: current=0.321217 ms baseline=0.239476 ms ratio=1.3413 > 1.15 |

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
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | symbolica | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | symbolica | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | symbolica | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | gmpy2 | gmpy2 is bignum-only: no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | numpy | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | symengine | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | gmpy2 | gmpy2 is bignum-only: no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | numpy | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | symengine | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | gmpy2 | gmpy2 is bignum-only: no real-root isolation |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | numpy | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | symengine | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | symbolica | Symbolica path does not expose an MNA transfer function or complex batch evaluator |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | symengine | SymEngine wheel has no complex batch evaluator |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | symengine | SymEngine wheel has no compiled evaluator; 65k subs/evalf is out of budget |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | symengine | SymEngine wheel has no compiled evaluator; 65k subs/evalf is out of budget |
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
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | symengine | SymEngine 0.15.0 Python bindings expose no expression factor() |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | flint | FLINT has no expression-level factor over Expr trees (polynomial factorization is covered by factor_z/factor_mpoly) |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | gmpy2 | gmpy2 is bignum-only: no expression factor() |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | numpy | NumPy has no expression factor() |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | symengine | SymEngine 0.15.0 Python bindings expose no expression factor() |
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
| solve_univar | `{"eq":"exp_log"}` | symbolica | Symbolica Atom::solve returns no branches for transcendental isolation |
| solve_univar | `{"eq":"exp_log"}` | symengine | SymEngine Python wheel exposes no univariate solve |
| solve_univar | `{"eq":"factored5"}` | symengine | SymEngine Python wheel exposes no univariate solve |
| solve_univar | `{"eq":"quad"}` | symengine | SymEngine Python wheel exposes no univariate solve |
| sym_matrix | `{"variant":"charpoly_4x4"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | symbolica | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | symbolica | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | symbolica | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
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
| 4620 | 120 | 0 | 0 | 196 |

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
| trig_identities_batch | `{"func":"fu","n":10}` | sympy | ops: 50 !~ 11 |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | sympy | ops: 19 !~ 17 |
| trig_morrie | `{"func":"fu"}` | sympy | ops: 10 !~ 5 |
| trig_nested | `{"func":"fu"}` | sympy | ops: 10 !~ 5 |
| trig_nested | `{"func":"fu"}` | sympy | terms: 4 !~ 3 |

## Evidence inventory

| path | status | detail |
|---|---|---|
| `benchmarks/compare/results-p5d2/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5d2/flint.jsonl, benchmarks/compare/results-p5d2/gmpy2.jsonl, benchmarks/compare/results-p5d2/numpy.jsonl, benchmarks/compare/results-p5d2/symbolica.jsonl, benchmarks/compare/results-p5d2/symengine.jsonl, benchmarks/compare/results-p5d2/sympy.jsonl, benchmarks/compare/results-p5d2/zym-1t.jsonl, benchmarks/compare/results-p5d2/zym.jsonl; records=1056 |
| `benchmarks/compare/results-p5d2-isolated/*.jsonl` | found | 1200 file(s): benchmarks/compare/results-p5d2-isolated/flint.ac_replace_sum.run1.jsonl, benchmarks/compare/results-p5d2-isolated/flint.ac_replace_sum.run2.jsonl, benchmarks/compare/results-p5d2-isolated/flint.ac_replace_sum.run3.jsonl, benchmarks/compare/results-p5d2-isolated/flint.ac_replace_sum.run4.jsonl, benchmarks/compare/results-p5d2-isolated/flint.ac_replace_sum.run5.jsonl, benchmarks/compare/results-p5d2-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-p5d2-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-p5d2-isolated/flint.bigint_mul.run3.jsonl ...; records=4620 |
| `benchmarks/compare/results-p5d2/memory/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5d2/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-p5d2/memory/audit_calculus_leak.jsonl, benchmarks/compare/results-p5d2/memory/audit_groebner_linalg_leak.jsonl, benchmarks/compare/results-p5d2/memory/audit_rules_leak.jsonl, benchmarks/compare/results-p5d2/memory/det_z.jsonl, benchmarks/compare/results-p5d2/memory/factor_mpoly.jsonl, benchmarks/compare/results-p5d2/memory/factor_z.jsonl, benchmarks/compare/results-p5d2/memory/fateman_zp.jsonl; records=62 |
| `benchmarks/compare/results-p5d2/memory/*.time` | found | 8 file(s): benchmarks/compare/results-p5d2/memory/audit_algebra_leak.time, benchmarks/compare/results-p5d2/memory/audit_calculus_leak.time, benchmarks/compare/results-p5d2/memory/audit_groebner_linalg_leak.time, benchmarks/compare/results-p5d2/memory/audit_rules_leak.time, benchmarks/compare/results-p5d2/memory/det_z.time, benchmarks/compare/results-p5d2/memory/factor_mpoly.time, benchmarks/compare/results-p5d2/memory/factor_z.time, benchmarks/compare/results-p5d2/memory/fateman_zp.time |
| `benchmarks/compare/results-p5d2/drift.tsv` | found | file present |
| `benchmarks/compare/results-p5d2/workspace.md` | found | file present |
| `benchmarks/compare/results-p5d2/verification.md` | found | file present |
| `benchmarks/compare/results-p5d2/kernel-hashes-before.txt` | found | file present |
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
