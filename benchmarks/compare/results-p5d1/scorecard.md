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
| max_regression_ratio | 0.9024 |
| drift_ratio_end_over_start | 0.9340 |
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
| version_source | benchmarks/compare/results-p5d1/verification.md, benchmarks/compare/results-p5d1/workspace.md |
| full_suite_records | 1066 |
| full_suite_records_zym | 216 |
| full_suite_records_zym-1t | 216 |
| full_suite_records_flint | 117 |
| full_suite_records_sympy | 142 |
| full_suite_records_symengine | 117 |
| full_suite_records_numpy | 72 |
| full_suite_records_gmpy2 | 69 |
| full_suite_records_symbolica | 107 |
| full_suite_records_ginacsym | 10 |
| full_suite_skipped_records | 290 |
| isolated_records | 5170 |
| isolated_records_zym | 600 |
| isolated_records_zym-1t | 600 |
| isolated_records_flint | 615 |
| isolated_records_sympy | 550 |
| isolated_records_symengine | 655 |
| isolated_records_numpy | 495 |
| isolated_records_gmpy2 | 0 |
| isolated_records_symbolica | 1655 |
| isolated_skipped_records | 2600 |
| memory_jsonl_records | 62 |
| memory_time_files | 8 |
| drift_rows | 3 |
| p42_full_suite_records | 407 |
| p42_isolated_records | 112 |
| p42_baseline_files_present | 9 |
| checksum_records | 1066 |
| checksum_payload_records | 776 |
| checksum_groups | 216 |
| checksum_mismatch_legs | 0 |
| checksum_mismatch_keys | 0 |
| checksum_unverified_groups | 0 |
| checksum_skipped_records | 290 |
| checksum_informational_diffs | 39 |
| checksum_unclassified_keys | base_after, base_before, base_big, base_big_after, base_big_delta, base_ext_after, base_ext_before, cp, den_deg, den_terms, det, detb, detu, h, hits, im0, iml, imm, j0, j1, j10, j11, j12, j13, j14, j15, j16, j17, j18, j19, j2, j20, j21, j22, j23, j24, j3, j4, j5, j6, j7, j8, j9, lovasz, magsum, max, min, num_deg, num_terms, rank, re0, rel, rem, s, scratch_after, scratch_before, scratch_big, scratch_big_after, scratch_ext_after, scratch_ext_before, size, sol, ua, val, vlast, w |
| isolated_checksum_records | 5170 |
| isolated_checksum_groups | 120 |
| isolated_checksum_mismatches | 0 |
| isolated_checksum_unverified_groups | 0 |
| memory_checksums_not_cross_verified | 62 |
| maxres_checked_legs | 24 |
| maxres_violations | 0 |
| maxres_limits | deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7) |
| spec_defect_maxres | SPEC_DEFECT numerical_roots maxres: deg10 < 1e-10 is unchanged; deg20 < 1e-8 (nearest-double legs) and < 1e-7 (numpy). p(x)=x^20-55x^16+1023x^12-7645x^8+21076x^4-14400 = (u-1)(u-4)(u-9)(u-16)(u-25), u=x^4; roots are +-1, +-sqrt2, +-sqrt3, +-2, +-sqrt5. At the nearest double to sqrt5 (2.23606797749979), exact \|p\| = 3.52620042851536e-10 > 1e-10; p'(sqrt5) = 3.24569739070049e6 and ulp = 4.440892098500626e-16, so a half-ulp root perturbation is ~7.2069e-10, and the adjacent doubles give \|p\| = 1.08875914679705e-9 and 1.79399923250014e-9, so no f64 root can reach 1e-10. Observed floors: zym/zym-1t 8.94942786545e-10, flint/sympy 4.58385329694e-10, symbolica 3.52620042852e-10, numpy np.roots 6.18874764768e-8. No benchmark value was changed; only this per-case threshold was calibrated. |
| isolated_groups | 710 |
| isolated_measured_groups | 514 |
| isolated_groups_below_5 | 0 |
| case_rows | 432 |
| cases_new_without_baseline | 186 |
| cases_without_current | 0 |
| mcase_rows | 90 |
| mcase_new_without_baseline | 150 |
| leak_rows | 92 |
| kernel_files_checked | 177 |
| kernel_edits | 0 |
| logical_cores | 16 |
| threads_zym | host default (count not recorded) |
| threads_zym-1t | 1 (tag contract: RAYON_NUM_THREADS=1) |
| threads_source | tag contract only |
| drift_start_ms | 3.070371 |
| drift_mid_ms | 3.123129 |
| drift_end_ms | 2.867826 |
| drift_ratio_end_over_start | 0.9340 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002354 | flint | 0.001503 | 1.5662 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.039383 | flint | 0.024295 | 1.6210 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.167702 | flint | 0.123460 | 1.3584 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.421624 | flint | 0.447473 | 0.9422 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005370 | flint | 0.005039 | 1.0657 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.118811 | flint | 0.108782 | 1.0922 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.334632 | flint | 0.408400 | 0.8194 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.055744 | symengine | 0.067917 | 0.8208 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.140170 | symengine | 0.180295 | 0.7774 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009077 | symbolica | 0.008436 | 1.0760 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002594 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.266085 | numpy | 2.518855 | 0.1056 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.284751 | numpy | 57.532698 | 0.0745 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.755126 | numpy | 2.518855 | 1.0938 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.213016 | symbolica | 4.302852 | 0.9791 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.016010 | flint | 0.013906 | 1.1513 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.065261 | flint | 0.079237 | 0.8236 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.175797 | flint | 0.183532 | 0.9579 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.452541 | 0.920456 | 0.4916 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.594195 | 1.198796 | 0.4957 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.729137 | 1.445184 | 0.5045 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 177.573177 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 341.255924 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.572957 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 171.890638 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 339.014295 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.067127 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 34.575448 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 264.279648 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 5.505603 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1511.027160 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 81.202571 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 34.129480 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 269.908228 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 5.764191 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1526.533982 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 81.958958 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"charpoly","vary":true}` | 3.575402 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"det","vary":true}` | 2.497946 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"groebner_expr","vary":true}` | 5.008138 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"inv","vary":true}` | 11.859233 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve","vary":true}` | 5.616739 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve_expr","vary":true}` | 10.184335 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 21.837526 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.463495 | 39.465728 | 0.1891 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 10.857616 | 44.349432 | 0.2448 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.922637 | 5.638337 | 0.5184 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.520789 | 6.555475 | 0.6896 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 23.031727 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 190.942990 | 413.239721 | 0.4621 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 244.723447 | 562.590981 | 0.4350 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 3.571824 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 571.361521 | 1293.111299 | 0.4419 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 746.020775 | 1777.623229 | 0.4197 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 16.683205 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 22.743688 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.591070 | 37.110669 | 0.2046 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 11.361517 | 52.926556 | 0.2147 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 4.197830 | 6.570371 | 0.6389 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 6.043483 | 9.085348 | 0.6652 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 23.926301 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 184.031782 | 424.929806 | 0.4331 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 251.466580 | 605.917504 | 0.4150 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.515399 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 569.394838 | 1306.972661 | 0.4357 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 743.378819 | 1755.652466 | 0.4234 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 16.828335 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000571 | 0.001122 | 0.5089 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003446 | 0.006823 | 0.5051 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.014607 | 0.028543 | 0.5118 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000370 | 0.000410 | 0.9024 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.271896 | 0.499057 | 0.5448 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.026900 | 0.037850 | 0.7107 | ok | zym |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.020298 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.027932 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.036889 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.030346 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_x4"}` | 0.026770 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"euler_e"}` | 0.016391 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.054942 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"sin_over_x"}` | 0.012133 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.026299 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"x_log_x"}` | 0.001012 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"exp_sin_12"}` | 0.010830 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.010580 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"log_cos_12"}` | 0.007444 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.010430 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.029074 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"tan_16"}` | 0.013465 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.041117 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.034344 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"poly_k3"}` | 0.015258 | n/a | n/a | ok | zym |
| det_z | `{"n":128}` | 7.085831 | 11.198666 | 0.6327 | ok | zym |
| det_z | `{"n":16}` | 0.041086 | 0.081111 | 0.5065 | ok | zym |
| det_z | `{"n":32}` | 0.170517 | 0.326055 | 0.5230 | ok | zym |
| det_z | `{"n":48}` | 0.417637 | 0.848336 | 0.4923 | ok | zym |
| det_z | `{"n":64}` | 2.417877 | 4.719003 | 0.5124 | ok | zym |
| det_z | `{"n":8}` | 0.002735 | 0.004609 | 0.5934 | ok | zym |
| det_z | `{"n":96}` | 1.647664 | 3.222826 | 0.5112 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 98.134241 | 195.527901 | 0.5019 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.272637 | 0.572102 | 0.4766 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 2.130623 | 3.937674 | 0.5411 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 13.515481 | 25.383420 | 0.5325 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.036618 | 0.070791 | 0.5173 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002835 | 0.008426 | 0.3365 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009317 | 0.017934 | 0.5195 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000812 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001062 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.168113 | 0.334842 | 0.5021 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.018875 | 0.038100 | 0.4954 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.812211 | 1.699225 | 0.4780 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.074549 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.411816 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.207696 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.511692 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.064600 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.047328 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.232893 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.069780 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.056285 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.227282 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.260244 | 0.600124 | 0.4337 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.642374 | 1.271281 | 0.5053 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.393301 | 2.676771 | 0.5205 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.121756 | 0.249183 | 0.4886 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.909101 | 2.809358 | 0.3236 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 3.107231 | 9.262320 | 0.3355 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 14.222607 | 47.243276 | 0.3011 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007835 | 0.038982 | 0.2010 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016951 | 0.090598 | 0.1871 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.012714 | 0.042329 | 0.3004 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.030547 | 0.104514 | 0.2923 | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.022972 | n/a | n/a | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.298215 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.054171 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"katsura3_q"}` | 0.233174 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"hnf_8x8"}` | 0.091030 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"lll_10x10"}` | 0.028002 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"snf_6x6"}` | 0.008966 | n/a | n/a | ok | zym |
| inv_z | `{"n":16}` | 0.167962 | 0.336395 | 0.4993 | ok | zym |
| inv_z | `{"n":32}` | 1.935551 | 6.002112 | 0.3225 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.150189 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005491 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.025086 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.034704 | 0.065752 | 0.5278 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 22.392523 | 34.599224 | 0.6472 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.106204 | 3.830954 | 0.5498 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.063819 | 0.093494 | 0.6826 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 17.418741 | 34.369525 | 0.5068 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.479692 | 1.115590 | 0.4300 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.639760 | 5.260148 | 0.5018 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.128089 | 0.287286 | 0.4459 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.081972 | 0.104825 | 0.7820 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.125032 | 0.257020 | 0.4865 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.036278 | 0.105617 | 0.3435 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.390989 | 8.526177 | 0.5150 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.005252 | 19.055201 | 0.3152 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042419 | 0.082735 | 0.5127 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.327339 | 1.871550 | 0.1749 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.929910 | 2.685137 | 0.7187 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004418 | 0.009938 | 0.4446 | ok | zym |
| mna_ladder | `{"nodes":100}` | 79.300028 | 146.461172 | 0.5414 | ok | zym |
| mna_ladder | `{"nodes":200}` | 604.746792 | 1130.571678 | 0.5349 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.746450 | 3.450757 | 0.5061 | ok | zym |
| mna_ladder | `{"nodes":50}` | 16.828302 | 32.900477 | 0.5115 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027752 | 0.057397 | 0.4835 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.112188 | 6.161814 | 0.5051 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.263290 | 0.515688 | 0.5106 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 1.032952 | 2.047147 | 0.5046 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 2.535146 | 5.932564 | 0.4273 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006242 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.030036 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 1.010450 | 1.999198 | 0.5054 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 4.167432 | 10.596596 | 0.3933 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.021971 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001303 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.010790 | 0.020258 | 0.5326 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 1.028183 | 1.997446 | 0.5147 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.028082 | 0.054431 | 0.5159 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.031659 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.024445 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.013505 | 0.297524 | 0.0454 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.067345 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.182679 | 0.623272 | 0.2931 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.064700 | 0.196036 | 0.3300 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.091820 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.014798 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001422 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001473 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001192 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.029384 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.340623 | 0.558491 | 0.6099 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.444406 | 2.660550 | 0.5429 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.021440 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.006993 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.017522 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.133198 | 0.246309 | 0.5408 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.113742 | 0.229529 | 0.4955 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.013485 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.013506 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.027201 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.051997 | 0.105296 | 0.4938 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.402077 | 0.796060 | 0.5051 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.698009 | 3.337829 | 0.5087 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005600 | 0.011402 | 0.4911 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.168193 | 0.327890 | 0.5130 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 2.320376 | 6.506380 | 0.3566 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 3.598494 | 16.866780 | 0.2133 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.007734 | 0.016330 | 0.4736 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.021299 | 0.064530 | 0.3301 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.006122 | 0.024827 | 0.2466 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.333263 | 24.733583 | 0.6604 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 191.682203 | 375.526195 | 0.5104 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.012233 | 0.034203 | 0.3577 | ok | zym |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.046637 | n/a | n/a | ok | zym |
| sym_matrix | `{"variant":"det_4x4"}` | 0.048831 | n/a | n/a | ok | zym |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.424179 | n/a | n/a | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.374276 | 2.677692 | 0.5132 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.192749 | 4.300069 | 0.5099 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.181688 | 0.325036 | 0.5590 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.364077 | 0.665080 | 0.5474 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.411295 | 0.795995 | 0.5167 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.447392 | 0.833304 | 0.5369 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.601018 | 1.131569 | 0.5311 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002695 | 0.006271 | 0.4298 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.069099 | 0.142244 | 0.4858 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016821 | 0.034704 | 0.4847 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.035967 | 0.072645 | 0.4951 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 3.872232 | 7.630679 | 0.5075 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.341435 | 0.672539 | 0.5077 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.477588 | 1.058870 | 0.4510 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000050 | 0.000060 | 0.8333 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.602601 | 1.133418 | 0.5317 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.759943 | 1.482498 | 0.5126 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 174.000616 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 323.944240 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.591450 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 173.242216 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 325.427597 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 3.963694 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 34.702260 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 258.227308 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 5.183301 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1505.848584 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 79.373922 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 36.400868 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 268.926118 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 6.016042 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1505.116432 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 81.448202 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"charpoly","vary":true}` | 3.688952 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"det","vary":true}` | 2.484471 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"groebner_expr","vary":true}` | 5.143800 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"inv","vary":true}` | 11.691820 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve","vary":true}` | 5.641353 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve_expr","vary":true}` | 9.951630 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 22.340362 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.637016 | 26.142860 | 0.2921 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 10.021602 | 35.889929 | 0.2792 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.999861 | 5.706500 | 0.5257 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 5.067528 | 6.543156 | 0.7745 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 21.972895 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 187.285128 | 417.217996 | 0.4489 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 248.742792 | 591.292750 | 0.4207 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.601630 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 583.924576 | 1340.621536 | 0.4356 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 758.485753 | 1817.855306 | 0.4172 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 16.385863 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 23.276851 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.724671 | 29.787834 | 0.2593 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 10.457214 | 38.078027 | 0.2746 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.785852 | 6.414630 | 0.5902 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.934641 | 8.406452 | 0.7060 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 22.495389 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 188.856232 | 442.474632 | 0.4268 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 250.136348 | 627.660655 | 0.3985 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.037140 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 577.478780 | 1289.844521 | 0.4477 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 750.485449 | 1765.721784 | 0.4250 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 16.905600 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000571 | 0.001122 | 0.5089 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003456 | 0.006742 | 0.5126 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014537 | 0.028473 | 0.5106 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.434227 | 0.844901 | 0.5139 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.019175 | 0.037270 | 0.5145 | ok | zym-1t |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.020539 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.030356 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.036598 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.031629 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_x4"}` | 0.025728 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"euler_e"}` | 0.013385 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.055744 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"sin_over_x"}` | 0.011522 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.026179 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"x_log_x"}` | 0.001032 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"exp_sin_12"}` | 0.011481 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.010660 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"log_cos_12"}` | 0.007504 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.010710 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.024796 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"tan_16"}` | 0.013796 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.043761 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.038672 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"poly_k3"}` | 0.014968 | n/a | n/a | ok | zym-1t |
| det_z | `{"n":128}` | 23.078452 | 47.032317 | 0.4907 | ok | zym-1t |
| det_z | `{"n":16}` | 0.040175 | 0.080539 | 0.4988 | ok | zym-1t |
| det_z | `{"n":32}` | 0.456729 | 0.917156 | 0.4980 | ok | zym-1t |
| det_z | `{"n":48}` | 1.395275 | 2.762618 | 0.5051 | ok | zym-1t |
| det_z | `{"n":64}` | 2.384545 | 4.767146 | 0.5002 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002444 | 0.004999 | 0.4889 | ok | zym-1t |
| det_z | `{"n":96}` | 11.519273 | 25.082508 | 0.4593 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 96.090555 | 186.311236 | 0.5158 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.269532 | 0.544563 | 0.4950 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 2.015167 | 3.973360 | 0.5072 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 13.387918 | 26.891561 | 0.4978 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.036487 | 0.071202 | 0.5124 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.003226 | 0.007795 | 0.4139 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.010098 | 0.018074 | 0.5587 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000791 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001152 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.167712 | 0.335775 | 0.4995 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.018845 | 0.038021 | 0.4956 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.858626 | 1.621326 | 0.5296 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.072515 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.408761 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.203839 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.493318 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.071142 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.040365 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.153405 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.055303 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.037119 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.213297 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.742891 | 1.954095 | 0.3802 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.183211 | 6.403404 | 0.3409 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.482798 | 13.142998 | 0.4172 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.213057 | 0.631084 | 0.3376 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.888973 | 3.652916 | 0.2434 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.743851 | 46.440665 | 0.2313 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 77.986947 | 344.937715 | 0.2261 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007785 | 0.039443 | 0.1974 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016801 | 0.092081 | 0.1825 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.012504 | 0.045334 | 0.2758 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.029685 | 0.104174 | 0.2850 | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.022081 | n/a | n/a | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.305017 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.058649 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"katsura3_q"}` | 0.242742 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"hnf_8x8"}` | 0.090469 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"lll_10x10"}` | 0.027982 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"snf_6x6"}` | 0.009017 | n/a | n/a | ok | zym-1t |
| inv_z | `{"n":16}` | 0.189602 | 0.325946 | 0.5817 | ok | zym-1t |
| inv_z | `{"n":32}` | 2.187759 | 3.564451 | 0.6138 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.161310 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005149 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024305 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.039043 | 0.064160 | 0.6085 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 24.772901 | 42.613456 | 0.5813 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 6.305560 | 7.102112 | 0.8878 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.043491 | 0.079358 | 0.5480 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 20.073911 | 34.750978 | 0.5777 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.313523 | 8.288901 | 0.5204 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.519416 | 3.731922 | 0.6751 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.125062 | 0.228695 | 0.5469 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.046326 | 0.098704 | 0.4693 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.120564 | 0.229477 | 0.5254 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037399 | 0.072485 | 0.5160 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.276496 | 92.257919 | 0.4691 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.792213 | 10.260749 | 0.6620 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042539 | 0.083705 | 0.5082 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.796843 | 5.533524 | 0.5054 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.765564 | 2.568248 | 0.6875 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004829 | 0.009628 | 0.5016 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 122.334653 | 243.379934 | 0.5026 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1061.585322 | 2118.835717 | 0.5010 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.740026 | 3.443345 | 0.5053 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 17.340651 | 33.312608 | 0.5205 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027691 | 0.057036 | 0.4855 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.098544 | 6.214338 | 0.4986 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.252119 | 0.525287 | 0.4800 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 1.036156 | 2.052738 | 0.5048 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 1.845413 | 3.191856 | 0.5782 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006232 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.030116 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 1.017762 | 1.984572 | 0.5128 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 12.595383 | 23.919042 | 0.5266 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.021841 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001322 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010359 | 0.021960 | 0.4717 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 1.027130 | 1.975946 | 0.5198 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.028613 | 0.098122 | 0.2916 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.026489 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.015900 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.012834 | 0.162893 | 0.0788 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.070010 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.174866 | 0.362444 | 0.4825 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.062486 | 0.128740 | 0.4854 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.052498 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.011752 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001413 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001563 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001282 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.027882 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.337417 | 0.543812 | 0.6205 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.445248 | 2.637327 | 0.5480 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.021029 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.008436 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.015579 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.158365 | 0.239476 | 0.6613 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.114243 | 0.218958 | 0.5218 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.014497 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.013124 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.031369 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.051385 | 0.105427 | 0.4874 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.404091 | 0.796993 | 0.5070 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.745967 | 3.385137 | 0.5158 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005661 | 0.011372 | 0.4978 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.162793 | 0.321317 | 0.5066 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.613550 | 3.441862 | 0.4688 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 17.407996 | 33.137759 | 0.5253 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.005811 | 0.013895 | 0.4182 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.035706 | 0.060984 | 0.5855 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.011501 | 0.024496 | 0.4695 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 44.964562 | 87.436406 | 0.5143 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 455.043270 | 1077.107977 | 0.4225 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.015309 | 0.033903 | 0.4516 | ok | zym-1t |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.047789 | n/a | n/a | ok | zym-1t |
| sym_matrix | `{"variant":"det_4x4"}` | 0.048340 | n/a | n/a | ok | zym-1t |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.411826 | n/a | n/a | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.327779 | 2.764093 | 0.4804 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.119804 | 4.462762 | 0.4750 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.167251 | 0.327769 | 0.5103 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.350412 | 0.668333 | 0.5243 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.415243 | 0.806249 | 0.5150 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.427295 | 0.918178 | 0.4654 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.587512 | 1.138748 | 0.5159 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002776 | 0.006371 | 0.4357 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.069118 | 0.140161 | 0.4931 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.017142 | 0.034725 | 0.4937 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.035866 | 0.072485 | 0.4948 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 3.872633 | 8.035828 | 0.4819 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.326377 | 0.674485 | 0.4839 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000410 | 0.4878 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.175797 | 0.469013 | 0.3748 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.018124 | 0.037830 | 0.4791 | ok | zym |
| det_z | `{"n":128}` | 6.626034 | 12.909911 | 0.5133 | ok | zym |
| det_z | `{"n":16}` | 0.039383 | 0.080771 | 0.4876 | ok | zym |
| det_z | `{"n":32}` | 0.167702 | 0.395978 | 0.4235 | ok | zym |
| det_z | `{"n":48}` | 0.421624 | 1.058394 | 0.3984 | ok | zym |
| det_z | `{"n":64}` | 2.419370 | 4.721993 | 0.5124 | ok | zym |
| det_z | `{"n":8}` | 0.002354 | 0.004598 | 0.5120 | ok | zym |
| det_z | `{"n":96}` | 1.567146 | 4.277518 | 0.3664 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002525 | 0.006783 | 0.3723 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009077 | 0.018133 | 0.5006 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.334632 | 0.641394 | 0.5217 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.687589 | 1.557399 | 0.4415 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.304206 | 3.138120 | 0.4156 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.118811 | 0.254063 | 0.4676 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.816108 | 3.329426 | 0.2451 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.695665 | 10.627287 | 0.2537 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 12.575815 | 48.248528 | 0.2606 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.457351 | 1.307783 | 0.3497 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.749265 | 4.468215 | 0.3915 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.107660 | 0.223927 | 0.4808 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.043911 | 0.092873 | 0.4728 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.097221 | 0.303374 | 0.3205 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.033292 | 0.071964 | 0.4626 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.284751 | 9.428766 | 0.4544 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.555703 | 10.459255 | 0.6268 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.040065 | 0.082874 | 0.4834 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.266085 | 1.145953 | 0.2322 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.365780 | 1.947054 | 0.7015 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003647 | 0.007624 | 0.4784 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.140170 | 0.355972 | 0.3938 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.055744 | 0.123059 | 0.4530 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.097181 | 0.206604 | 0.4704 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.088514 | 0.191467 | 0.4623 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052287 | 0.108783 | 0.4807 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.392380 | 0.900385 | 0.4358 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.696396 | 4.347569 | 0.3902 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005370 | 0.010740 | 0.5000 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.005250 | 0.011301 | 0.4646 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.018244 | 0.045845 | 0.3979 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.004408 | 0.013866 | 0.3179 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002555 | 0.006392 | 0.3997 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.065261 | 0.141354 | 0.4617 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016010 | 0.034724 | 0.4611 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000190 | 0.000411 | 0.4623 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.408560 | 0.851074 | 0.4801 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018023 | 0.037690 | 0.4782 | ok | zym-1t |
| det_z | `{"n":128}` | 23.391781 | 46.696379 | 0.5009 | ok | zym-1t |
| det_z | `{"n":16}` | 0.039133 | 0.078126 | 0.5009 | ok | zym-1t |
| det_z | `{"n":32}` | 0.444858 | 0.963082 | 0.4619 | ok | zym-1t |
| det_z | `{"n":48}` | 1.391439 | 3.032182 | 0.4589 | ok | zym-1t |
| det_z | `{"n":64}` | 2.371312 | 5.147477 | 0.4607 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002374 | 0.004538 | 0.5231 | ok | zym-1t |
| det_z | `{"n":96}` | 11.641443 | 22.708968 | 0.5126 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002594 | 0.005059 | 0.5127 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009097 | 0.018284 | 0.4975 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.687750 | 1.921145 | 0.3580 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.104925 | 5.192413 | 0.4054 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.716302 | 13.114877 | 0.4359 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.220240 | 0.631395 | 0.3488 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.870288 | 3.949750 | 0.2203 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.223026 | 47.478274 | 0.2153 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 73.306159 | 331.849434 | 0.2209 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.213016 | 8.179803 | 0.5151 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.778016 | 5.625641 | 0.3161 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.112129 | 0.221412 | 0.5064 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.046556 | 0.091390 | 0.5094 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.106098 | 0.206805 | 0.5130 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035737 | 0.073136 | 0.4886 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 40.893726 | 93.161041 | 0.4390 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.405552 | 19.116457 | 0.3351 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042099 | 0.082644 | 0.5094 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.755126 | 5.511476 | 0.4999 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.460636 | 2.504681 | 0.5832 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003817 | 0.007904 | 0.4829 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.142355 | 0.347988 | 0.4091 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.055554 | 0.123139 | 0.4511 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.097751 | 0.215321 | 0.4540 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.088735 | 0.194613 | 0.4560 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052377 | 0.105797 | 0.4951 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.390957 | 0.781734 | 0.5001 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.696495 | 3.416799 | 0.4965 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005350 | 0.010730 | 0.4986 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.005199 | 0.011271 | 0.4613 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.018364 | 0.046116 | 0.3982 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.004468 | 0.014187 | 0.3149 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002534 | 0.006542 | 0.3873 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.065442 | 0.145180 | 0.4508 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.015980 | 0.034704 | 0.4605 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.62 | 128 | pass | path=benchmarks/compare/results-p5d1/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_calculus_leak | 17.30 | 64 | pass | path=benchmarks/compare/results-p5d1/memory/audit_calculus_leak.time; tag=mem-audit_calculus_leak; peak_source=/usr/bin/time -v; jsonl_records=10; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_calculus_leak --reps-scale 0.2 --only-case audit_calculus_leak |
| audit_groebner_linalg_leak | 6.96 | 64 | pass | path=benchmarks/compare/results-p5d1/memory/audit_groebner_linalg_leak.time; tag=mem-audit_groebner_linalg_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_groebner_linalg_leak --reps-scale 0.2 --only-case audit_groebner_linalg_leak |
| audit_rules_leak | 10.79 | 64 | pass | path=benchmarks/compare/results-p5d1/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.25 | none | info | path=benchmarks/compare/results-p5d1/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.36 | none | info | path=benchmarks/compare/results-p5d1/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 5.98 | none | info | path=benchmarks/compare/results-p5d1/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 32.25 | 45 | pass | path=benchmarks/compare/results-p5d1/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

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
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 4 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| isolate_real_roots | true | 0 | 0 | 0 | 0 | 12 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| resultant | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| resultant | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 3108 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 1996 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 32 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 164 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2680 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 8 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 3108 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 2096 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 24 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 132 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2312 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| charpoly | true | 0 | n/a | n/a | n/a | 8 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| det | true | 0 | n/a | n/a | n/a | 80 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| groebner_expr | true | 0 | n/a | n/a | n/a | 316 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| inv | true | 0 | n/a | n/a | n/a | 56 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve | true | 0 | n/a | n/a | n/a | 36 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve_expr | true | 0 | n/a | n/a | n/a | 0 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| charpoly | true | 0 | n/a | n/a | n/a | 16 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| det | true | 0 | n/a | n/a | n/a | 16 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| groebner_expr | true | 0 | n/a | n/a | n/a | 292 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| inv | true | 0 | n/a | n/a | n/a | 52 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve | true | 0 | n/a | n/a | n/a | 96 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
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
| diff | true | 0 | 8991 | 0 | n/a | 336 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 48 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 332 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 72 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| solve_inequality | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| solve_inequality | true | 0 | 4879 | 0 | n/a | 116 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 6678 | 0 | n/a | 160 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 1504 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 244 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 48 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 232 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 56 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| solve_inequality | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| solve_inequality | true | 0 | 4879 | 0 | n/a | 116 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |

## Health

| check | status | detail |
|---|---|---|
| baseline_p42 | pass | 9 baseline files present |
| case_coverage | pass | every Phase 4.2 full-suite case for zym/zym-1t is present |
| checksum_verification | pass | records=1066 groups=216 mismatches=0 mismatch_keys=0 unverified=0 skipped=290 isolated_mismatches=0 |
| isolated_checksum_verification | pass | records=5170 groups=120 mismatches=0 unverified=0 skipped=196; last run per tag wins |
| drift_evidence | pass | rows=3 start=3.070371 end=2.867826 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=200; attempt_groups=710 measured_groups=514 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=177 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=92 managed=52 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=24 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=8 jsonl_files=8 rows=8 |
| memory_fateman_zp | pass | peaks=8.62 MB, 17.30 MB, 6.96 MB, 10.79 MB, 32.25 MB limit=45 MB |
| verification_md | pass | reported_records=1066 reported_groups=216 reported_mismatches=0 reported_unverified=0 computed_records=1066 computed_groups=216 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-p5d1/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| before-isolated | 3.070371 |
| after-full | 3.123129 |
| after-isolated | 2.867826 |

end/start = 0.9340 (start=before-isolated, end=after-isolated)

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
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"cyclic4_q"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| groebner_q | `{"variant":"katsura3_q"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | symbolica | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| int_forms | `{"variant":"hnf_8x8"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | symbolica | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| int_forms | `{"variant":"lll_10x10"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| int_forms | `{"variant":"snf_6x6"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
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
| sym_matrix | `{"variant":"charpoly_4x4"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | symbolica | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| sym_matrix | `{"variant":"charpoly_4x4"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | gmpy2 | gmpy2 has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | numpy | numpy has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | symbolica | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| sym_matrix | `{"variant":"det_4x4"}` | symengine | symengine has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | flint | flint has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
| sym_matrix | `{"variant":"solve_4x4"}` | ginacsym | ginacsym has no exact Gröbner/symbolic-matrix/integer-normal-form API in this harness |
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
| 5170 | 120 | 0 | 0 | 196 |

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
| `benchmarks/compare/results-p5d1/*.jsonl` | found | 9 file(s): benchmarks/compare/results-p5d1/flint.jsonl, benchmarks/compare/results-p5d1/ginacsym.jsonl, benchmarks/compare/results-p5d1/gmpy2.jsonl, benchmarks/compare/results-p5d1/numpy.jsonl, benchmarks/compare/results-p5d1/symbolica.jsonl, benchmarks/compare/results-p5d1/symengine.jsonl, benchmarks/compare/results-p5d1/sympy.jsonl, benchmarks/compare/results-p5d1/zym-1t.jsonl ...; records=1066 |
| `benchmarks/compare/results-p5d1-isolated/*.jsonl` | found | 1400 file(s): benchmarks/compare/results-p5d1-isolated/flint.ac_replace_sum.run1.jsonl, benchmarks/compare/results-p5d1-isolated/flint.ac_replace_sum.run2.jsonl, benchmarks/compare/results-p5d1-isolated/flint.ac_replace_sum.run3.jsonl, benchmarks/compare/results-p5d1-isolated/flint.ac_replace_sum.run4.jsonl, benchmarks/compare/results-p5d1-isolated/flint.ac_replace_sum.run5.jsonl, benchmarks/compare/results-p5d1-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-p5d1-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-p5d1-isolated/flint.bigint_mul.run3.jsonl ...; records=5170 |
| `benchmarks/compare/results-p5d1/memory/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5d1/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-p5d1/memory/audit_calculus_leak.jsonl, benchmarks/compare/results-p5d1/memory/audit_groebner_linalg_leak.jsonl, benchmarks/compare/results-p5d1/memory/audit_rules_leak.jsonl, benchmarks/compare/results-p5d1/memory/det_z.jsonl, benchmarks/compare/results-p5d1/memory/factor_mpoly.jsonl, benchmarks/compare/results-p5d1/memory/factor_z.jsonl, benchmarks/compare/results-p5d1/memory/fateman_zp.jsonl; records=62 |
| `benchmarks/compare/results-p5d1/memory/*.time` | found | 8 file(s): benchmarks/compare/results-p5d1/memory/audit_algebra_leak.time, benchmarks/compare/results-p5d1/memory/audit_calculus_leak.time, benchmarks/compare/results-p5d1/memory/audit_groebner_linalg_leak.time, benchmarks/compare/results-p5d1/memory/audit_rules_leak.time, benchmarks/compare/results-p5d1/memory/det_z.time, benchmarks/compare/results-p5d1/memory/factor_mpoly.time, benchmarks/compare/results-p5d1/memory/factor_z.time, benchmarks/compare/results-p5d1/memory/fateman_zp.time |
| `benchmarks/compare/results-p5d1/drift.tsv` | found | file present |
| `benchmarks/compare/results-p5d1/workspace.md` | found | file present |
| `benchmarks/compare/results-p5d1/verification.md` | found | file present |
| `benchmarks/compare/results-p5d1/kernel-hashes-before.txt` | found | file present |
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
