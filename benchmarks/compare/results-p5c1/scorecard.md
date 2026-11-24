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
| max_regression_ratio | 1.0427 |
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
| version_source | benchmarks/compare/results-p5c1/verification.md, benchmarks/compare/results-p5c1/workspace.md |
| full_suite_records | 964 |
| full_suite_records_zym | 200 |
| full_suite_records_zym-1t | 200 |
| full_suite_records_flint | 107 |
| full_suite_records_sympy | 132 |
| full_suite_records_symengine | 107 |
| full_suite_records_numpy | 62 |
| full_suite_records_gmpy2 | 59 |
| full_suite_records_symbolica | 97 |
| full_suite_skipped_records | 234 |
| isolated_records | 3200 |
| isolated_records_zym | 550 |
| isolated_records_zym-1t | 550 |
| isolated_records_flint | 415 |
| isolated_records_sympy | 500 |
| isolated_records_symengine | 455 |
| isolated_records_numpy | 295 |
| isolated_records_gmpy2 | 0 |
| isolated_records_symbolica | 435 |
| isolated_skipped_records | 800 |
| memory_jsonl_records | 56 |
| memory_time_files | 7 |
| drift_rows | 3 |
| p42_full_suite_records | 407 |
| p42_isolated_records | 112 |
| p42_baseline_files_present | 9 |
| checksum_records | 964 |
| checksum_payload_records | 730 |
| checksum_groups | 200 |
| checksum_mismatch_legs | 0 |
| checksum_mismatch_keys | 0 |
| checksum_unverified_groups | 0 |
| checksum_skipped_records | 234 |
| checksum_informational_diffs | 39 |
| checksum_unclassified_keys | base_after, base_before, base_big, base_big_after, base_ext_after, base_ext_before, den_deg, den_terms, hits, im0, iml, imm, j0, j1, j10, j11, j12, j13, j14, j15, j16, j17, j18, j19, j2, j20, j21, j22, j23, j24, j3, j4, j5, j6, j7, j8, j9, magsum, max, min, num_deg, num_terms, re0, rel, rem, s, scratch_after, scratch_before, scratch_big, scratch_big_after, scratch_ext_after, scratch_ext_before, val, vlast, w |
| isolated_checksum_records | 3200 |
| isolated_checksum_groups | 110 |
| isolated_checksum_mismatches | 0 |
| isolated_checksum_unverified_groups | 0 |
| memory_checksums_not_cross_verified | 56 |
| maxres_checked_legs | 24 |
| maxres_violations | 0 |
| maxres_limits | deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7) |
| spec_defect_maxres | SPEC_DEFECT numerical_roots maxres: deg10 < 1e-10 is unchanged; deg20 < 1e-8 (nearest-double legs) and < 1e-7 (numpy). p(x)=x^20-55x^16+1023x^12-7645x^8+21076x^4-14400 = (u-1)(u-4)(u-9)(u-16)(u-25), u=x^4; roots are +-1, +-sqrt2, +-sqrt3, +-2, +-sqrt5. At the nearest double to sqrt5 (2.23606797749979), exact \|p\| = 3.52620042851536e-10 > 1e-10; p'(sqrt5) = 3.24569739070049e6 and ulp = 4.440892098500626e-16, so a half-ulp root perturbation is ~7.2069e-10, and the adjacent doubles give \|p\| = 1.08875914679705e-9 and 1.79399923250014e-9, so no f64 root can reach 1e-10. Observed floors: zym/zym-1t 8.94942786545e-10, flint/sympy 4.58385329694e-10, symbolica 3.52620042852e-10, numpy np.roots 6.18874764768e-8. No benchmark value was changed; only this per-case threshold was calibrated. |
| isolated_groups | 640 |
| isolated_measured_groups | 480 |
| isolated_groups_below_5 | 0 |
| case_rows | 400 |
| cases_new_without_baseline | 154 |
| cases_without_current | 0 |
| mcase_rows | 90 |
| mcase_new_without_baseline | 130 |
| leak_rows | 80 |
| kernel_files_checked | 161 |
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
| G01 | det_z | `{"n":8}` | 0.002364 | flint | 0.001503 | 1.5729 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.039053 | flint | 0.024305 | 1.6068 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.165368 | flint | 0.123240 | 1.3418 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.417006 | flint | 0.450929 | 0.9248 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005310 | flint | 0.004929 | 1.0773 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.122979 | flint | 0.115575 | 1.0641 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.342537 | flint | 0.420903 | 0.8138 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.059130 | symengine | 0.065882 | 0.8975 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.148486 | symengine | 0.172150 | 0.8625 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009918 | symbolica | 0.008737 | 1.1352 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002665 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.285952 | numpy | 2.698450 | 0.1060 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.615375 | numpy | 62.903324 | 0.0734 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.776927 | numpy | 2.698450 | 1.0291 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.344391 | symbolica | 4.465746 | 0.9728 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.016951 | flint | 0.014497 | 1.1693 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.068838 | flint | 0.083605 | 0.8234 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.206895 | flint | 0.188350 | 1.0985 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.475455 | 0.920456 | 0.5165 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.629992 | 1.198796 | 0.5255 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.762319 | 1.445184 | 0.5275 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 174.912352 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 337.219272 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.425631 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 174.774725 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 342.026355 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.001442 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 34.706468 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 278.177526 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 5.123080 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1553.295495 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 83.987228 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 34.179239 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 264.813478 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 5.608333 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1520.209212 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 81.778918 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 22.941232 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.465057 | 39.465728 | 0.1892 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 9.780924 | 44.349432 | 0.2205 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.822570 | 5.638337 | 0.5006 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.419271 | 6.555475 | 0.6741 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 22.783991 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 187.859195 | 413.239721 | 0.4546 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 252.159050 | 562.590981 | 0.4482 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.983599 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 572.912051 | 1293.111299 | 0.4430 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 759.353999 | 1777.623229 | 0.4272 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 16.578779 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 26.807956 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.538522 | 37.110669 | 0.2031 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 10.095688 | 52.926556 | 0.1907 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.690115 | 6.570371 | 0.5616 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 9.473221 | 9.085348 | 1.0427 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 23.388226 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 191.074082 | 424.929806 | 0.4497 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 250.407439 | 605.917504 | 0.4133 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.025958 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 577.268977 | 1306.972661 | 0.4417 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 753.544943 | 1755.652466 | 0.4292 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 17.372495 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003466 | 0.006823 | 0.5080 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.014637 | 0.028543 | 0.5128 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.236380 | 0.499057 | 0.4737 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019156 | 0.037850 | 0.5061 | ok | zym |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.020178 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.032500 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.039724 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.032260 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_x4"}` | 0.028553 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"euler_e"}` | 0.016050 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.055353 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"sin_over_x"}` | 0.012774 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.026099 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"x_log_x"}` | 0.001012 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"exp_sin_12"}` | 0.010780 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.010239 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"log_cos_12"}` | 0.007213 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.010219 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.030096 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"tan_16"}` | 0.013114 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.043180 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.032711 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"poly_k3"}` | 0.015469 | n/a | n/a | ok | zym |
| det_z | `{"n":128}` | 6.514258 | 11.198666 | 0.5817 | ok | zym |
| det_z | `{"n":16}` | 0.041658 | 0.081111 | 0.5136 | ok | zym |
| det_z | `{"n":32}` | 0.216503 | 0.326055 | 0.6640 | ok | zym |
| det_z | `{"n":48}` | 0.445689 | 0.848336 | 0.5254 | ok | zym |
| det_z | `{"n":64}` | 2.405345 | 4.719003 | 0.5097 | ok | zym |
| det_z | `{"n":8}` | 0.002454 | 0.004609 | 0.5324 | ok | zym |
| det_z | `{"n":96}` | 1.919771 | 3.222826 | 0.5957 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 92.961280 | 195.527901 | 0.4754 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.274951 | 0.572102 | 0.4806 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 2.014557 | 3.937674 | 0.5116 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 12.820247 | 25.383420 | 0.5051 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.036478 | 0.070791 | 0.5153 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002765 | 0.008426 | 0.3282 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009438 | 0.017934 | 0.5263 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000851 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001152 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.166920 | 0.334842 | 0.4985 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.018875 | 0.038100 | 0.4954 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.824123 | 1.699225 | 0.4850 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.073386 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.409822 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.204450 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.500331 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.062988 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.046577 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.223346 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.070631 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.053930 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.238043 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.273479 | 0.600124 | 0.4557 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.643957 | 1.271281 | 0.5065 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.287264 | 2.676771 | 0.4809 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.161420 | 0.249183 | 0.6478 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.972519 | 2.809358 | 0.3462 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.994500 | 9.262320 | 0.3233 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 12.496596 | 47.243276 | 0.2645 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007824 | 0.038982 | 0.2007 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.017262 | 0.090598 | 0.1905 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.012844 | 0.042329 | 0.3034 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.030206 | 0.104514 | 0.2890 | ok | zym |
| inv_z | `{"n":16}` | 0.169335 | 0.336395 | 0.5034 | ok | zym |
| inv_z | `{"n":32}` | 2.016090 | 6.002112 | 0.3359 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.185505 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005280 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024285 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.034014 | 0.065752 | 0.5173 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 22.594180 | 34.599224 | 0.6530 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.235258 | 3.830954 | 0.5835 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.062086 | 0.093494 | 0.6641 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 16.147266 | 34.369525 | 0.4698 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.570211 | 1.115590 | 0.5111 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.372082 | 5.260148 | 0.4510 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.134310 | 0.287286 | 0.4675 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.050123 | 0.104825 | 0.4782 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.128629 | 0.257020 | 0.5005 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037690 | 0.105617 | 0.3569 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.456890 | 8.526177 | 0.5227 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.708618 | 19.055201 | 0.3521 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042379 | 0.082735 | 0.5122 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.290651 | 1.871550 | 0.1553 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.528854 | 2.685137 | 0.5694 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004568 | 0.009938 | 0.4596 | ok | zym |
| mna_ladder | `{"nodes":100}` | 81.381530 | 146.461172 | 0.5557 | ok | zym |
| mna_ladder | `{"nodes":200}` | 619.323364 | 1130.571678 | 0.5478 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.754774 | 3.450757 | 0.5085 | ok | zym |
| mna_ladder | `{"nodes":50}` | 15.135893 | 32.900477 | 0.4601 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027892 | 0.057397 | 0.4859 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.143027 | 6.161814 | 0.5101 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.261216 | 0.515688 | 0.5065 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 1.028863 | 2.047147 | 0.5026 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 2.108982 | 5.932564 | 0.3555 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006251 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.030737 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 1.003496 | 1.999198 | 0.5019 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 4.545264 | 10.596596 | 0.4289 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022712 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001373 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.011080 | 0.020258 | 0.5469 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 1.030607 | 1.997446 | 0.5160 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.029225 | 0.054431 | 0.5369 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.034054 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.022993 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.015078 | 0.297524 | 0.0507 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.067075 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.178542 | 0.623272 | 0.2865 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.063548 | 0.196036 | 0.3242 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.096750 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.014387 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001392 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001492 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001242 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.038602 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.371892 | 0.558491 | 0.6659 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.514768 | 2.660550 | 0.5693 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.018805 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.005250 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.016200 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.164215 | 0.246309 | 0.6667 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.146061 | 0.229529 | 0.6364 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.013014 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.010891 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.026770 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052658 | 0.105296 | 0.5001 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.389805 | 0.796060 | 0.4897 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.754583 | 3.337829 | 0.5257 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005581 | 0.011402 | 0.4895 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.167722 | 0.327890 | 0.5115 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 3.558049 | 6.506380 | 0.5469 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 6.733938 | 16.866780 | 0.3992 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.015108 | 0.016330 | 0.9252 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.024335 | 0.064530 | 0.3771 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.016591 | 0.024827 | 0.6683 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 15.577897 | 24.733583 | 0.6298 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 218.518894 | 375.526195 | 0.5819 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.009828 | 0.034203 | 0.2873 | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.368536 | 2.677692 | 0.5111 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.294909 | 4.300069 | 0.5337 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.176709 | 0.325036 | 0.5437 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.352736 | 0.665080 | 0.5304 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.419059 | 0.795995 | 0.5265 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.428427 | 0.833304 | 0.5141 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.573917 | 1.131569 | 0.5072 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002725 | 0.006271 | 0.4345 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.069579 | 0.142244 | 0.4892 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017242 | 0.034704 | 0.4968 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.036618 | 0.072645 | 0.5041 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.243484 | 7.630679 | 0.5561 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.346374 | 0.672539 | 0.5150 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.480584 | 1.058870 | 0.4539 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.686046 | 1.133418 | 0.6053 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.766626 | 1.482498 | 0.5171 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 173.618944 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 324.528746 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 4.987056 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 171.927249 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 327.913013 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.063159 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 34.187334 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 257.178075 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 5.930441 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1519.997263 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 81.913701 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 35.272452 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 266.667268 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 6.245356 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1532.496754 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 80.449356 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 22.364210 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.469976 | 26.142860 | 0.2857 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 9.899875 | 35.889929 | 0.2758 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.993128 | 5.706500 | 0.5245 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.628109 | 6.543156 | 0.7073 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 23.163758 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 195.454032 | 417.217996 | 0.4685 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 256.317014 | 591.292750 | 0.4335 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.524808 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 598.883234 | 1340.621536 | 0.4467 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 782.539180 | 1817.855306 | 0.4305 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 16.623292 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 23.248145 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.724077 | 29.787834 | 0.2593 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 10.197750 | 38.078027 | 0.2678 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 4.064971 | 6.414630 | 0.6337 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 6.120304 | 8.406452 | 0.7280 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 23.681860 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 200.622336 | 442.474632 | 0.4534 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 260.237318 | 627.660655 | 0.4146 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 2.965828 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 599.717175 | 1289.844521 | 0.4650 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 770.050051 | 1765.721784 | 0.4361 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 17.075853 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000572 | 0.001122 | 0.5098 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003456 | 0.006742 | 0.5126 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014637 | 0.028473 | 0.5141 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.435370 | 0.844901 | 0.5153 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018946 | 0.037270 | 0.5083 | ok | zym-1t |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.021510 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.029054 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.041417 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.030296 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_x4"}` | 0.026048 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"euler_e"}` | 0.012123 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.051736 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"sin_over_x"}` | 0.012052 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.023584 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"x_log_x"}` | 0.001062 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"exp_sin_12"}` | 0.011361 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.010590 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"log_cos_12"}` | 0.007574 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.011231 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.022873 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"tan_16"}` | 0.014016 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.039573 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.037039 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"poly_k3"}` | 0.015539 | n/a | n/a | ok | zym-1t |
| det_z | `{"n":128}` | 23.329537 | 47.032317 | 0.4960 | ok | zym-1t |
| det_z | `{"n":16}` | 0.039864 | 0.080539 | 0.4950 | ok | zym-1t |
| det_z | `{"n":32}` | 0.460687 | 0.917156 | 0.5023 | ok | zym-1t |
| det_z | `{"n":48}` | 1.485273 | 2.762618 | 0.5376 | ok | zym-1t |
| det_z | `{"n":64}` | 2.414160 | 4.767146 | 0.5064 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002405 | 0.004999 | 0.4811 | ok | zym-1t |
| det_z | `{"n":96}` | 11.560995 | 25.082508 | 0.4609 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 99.306182 | 186.311236 | 0.5330 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.273869 | 0.544563 | 0.5029 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 2.011581 | 3.973360 | 0.5063 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 14.154798 | 26.891561 | 0.5264 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.036247 | 0.071202 | 0.5091 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002845 | 0.007795 | 0.3650 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.010619 | 0.018074 | 0.5875 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000821 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001152 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.168924 | 0.335775 | 0.5031 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.018805 | 0.038021 | 0.4946 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.825977 | 1.621326 | 0.5094 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.073487 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.409522 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.205062 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.500621 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.057597 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.041978 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.236600 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.071884 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.057126 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.192148 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.728715 | 1.954095 | 0.3729 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.095899 | 6.403404 | 0.3273 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.552629 | 13.142998 | 0.4225 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.212214 | 0.631084 | 0.3363 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.893743 | 3.652916 | 0.2447 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.785133 | 46.440665 | 0.2322 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 77.483411 | 344.937715 | 0.2246 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007815 | 0.039443 | 0.1981 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016931 | 0.092081 | 0.1839 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.012784 | 0.045334 | 0.2820 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.029645 | 0.104174 | 0.2846 | ok | zym-1t |
| inv_z | `{"n":16}` | 0.176378 | 0.325946 | 0.5411 | ok | zym-1t |
| inv_z | `{"n":32}` | 2.131766 | 3.564451 | 0.5981 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.145851 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005179 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023995 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.036287 | 0.064160 | 0.5656 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 25.665833 | 42.613456 | 0.6023 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 3.589737 | 7.102112 | 0.5054 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.044192 | 0.079358 | 0.5569 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 19.243754 | 34.750978 | 0.5538 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.244757 | 8.288901 | 0.5121 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.366673 | 3.731922 | 0.6342 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.146202 | 0.228695 | 0.6393 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.073026 | 0.098704 | 0.7398 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.112058 | 0.229477 | 0.4883 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035947 | 0.072485 | 0.4959 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.564876 | 92.257919 | 0.4722 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.698723 | 10.260749 | 0.6528 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042539 | 0.083705 | 0.5082 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.775022 | 5.533524 | 0.5015 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.458534 | 2.568248 | 0.5679 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004669 | 0.009628 | 0.4849 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 123.129319 | 243.379934 | 0.5059 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1050.408412 | 2118.835717 | 0.4957 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.757770 | 3.443345 | 0.5105 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 17.689816 | 33.312608 | 0.5310 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027661 | 0.057036 | 0.4850 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.177692 | 6.214338 | 0.5113 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.260685 | 0.525287 | 0.4963 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 1.046707 | 2.052738 | 0.5099 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 1.943866 | 3.191856 | 0.6090 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006221 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.029996 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 1.006191 | 1.984572 | 0.5070 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 12.699943 | 23.919042 | 0.5310 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.021830 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001413 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010620 | 0.021960 | 0.4836 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 1.031588 | 1.975946 | 0.5221 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.028554 | 0.098122 | 0.2910 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.023935 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.014938 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.022161 | 0.162893 | 0.1360 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.070661 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.174976 | 0.362444 | 0.4828 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.063588 | 0.128740 | 0.4939 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.046346 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.010299 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001423 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001483 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001172 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.020959 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.339081 | 0.543812 | 0.6235 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.456319 | 2.637327 | 0.5522 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.019907 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.006733 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.015629 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.151612 | 0.239476 | 0.6331 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.119342 | 0.218958 | 0.5450 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.013785 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.014406 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.029916 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.063999 | 0.105427 | 0.6070 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.396358 | 0.796993 | 0.4973 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.701485 | 3.385137 | 0.5026 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005871 | 0.011372 | 0.5163 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.166350 | 0.321317 | 0.5177 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.566103 | 3.441862 | 0.4550 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 16.971891 | 33.137759 | 0.5122 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.006121 | 0.013895 | 0.4405 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.020789 | 0.060984 | 0.3409 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.005911 | 0.024496 | 0.2413 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 45.322124 | 87.436406 | 0.5183 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 480.832975 | 1077.107977 | 0.4464 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.009327 | 0.033903 | 0.2751 | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.365811 | 2.764093 | 0.4941 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.234146 | 4.462762 | 0.5006 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.172712 | 0.327769 | 0.5269 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.349029 | 0.668333 | 0.5222 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.431061 | 0.806249 | 0.5346 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.443505 | 0.918178 | 0.4830 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.586791 | 1.138748 | 0.5153 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002805 | 0.006371 | 0.4403 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.068818 | 0.140161 | 0.4910 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016892 | 0.034725 | 0.4865 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.051966 | 0.072485 | 0.7169 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.034444 | 8.035828 | 0.5021 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.341576 | 0.674485 | 0.5064 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.206895 | 0.469013 | 0.4411 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019256 | 0.037830 | 0.5090 | ok | zym |
| det_z | `{"n":128}` | 6.931183 | 12.909911 | 0.5369 | ok | zym |
| det_z | `{"n":16}` | 0.039053 | 0.080771 | 0.4835 | ok | zym |
| det_z | `{"n":32}` | 0.165368 | 0.395978 | 0.4176 | ok | zym |
| det_z | `{"n":48}` | 0.417006 | 1.058394 | 0.3940 | ok | zym |
| det_z | `{"n":64}` | 2.387721 | 4.721993 | 0.5057 | ok | zym |
| det_z | `{"n":8}` | 0.002364 | 0.004598 | 0.5141 | ok | zym |
| det_z | `{"n":96}` | 1.617228 | 4.277518 | 0.3781 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002715 | 0.006783 | 0.4003 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009918 | 0.018133 | 0.5470 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.342537 | 0.641394 | 0.5341 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.646733 | 1.557399 | 0.4153 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.510980 | 3.138120 | 0.4815 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.122979 | 0.254063 | 0.4840 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.991985 | 3.329426 | 0.2979 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 3.108995 | 10.627287 | 0.2925 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 12.686480 | 48.248528 | 0.2629 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.466738 | 1.307783 | 0.3569 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.951681 | 4.468215 | 0.4368 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.114373 | 0.223927 | 0.5108 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.045866 | 0.092873 | 0.4939 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.102861 | 0.303374 | 0.3391 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.034815 | 0.071964 | 0.4838 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.615375 | 9.428766 | 0.4895 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.728126 | 10.459255 | 0.6433 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042088 | 0.082874 | 0.5079 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.285952 | 1.145953 | 0.2495 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.427696 | 1.947054 | 0.7333 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003887 | 0.007624 | 0.5098 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.148486 | 0.355972 | 0.4171 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.059130 | 0.123059 | 0.4805 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.104284 | 0.206604 | 0.5048 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.094977 | 0.191467 | 0.4960 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.051907 | 0.108783 | 0.4772 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.391839 | 0.900385 | 0.4352 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.690454 | 4.347569 | 0.3888 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005310 | 0.010740 | 0.4944 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.005450 | 0.011301 | 0.4823 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.019336 | 0.045845 | 0.4218 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.004729 | 0.013866 | 0.3411 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002705 | 0.006392 | 0.4232 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.068838 | 0.141354 | 0.4870 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016951 | 0.034724 | 0.4882 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.428056 | 0.851074 | 0.5030 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018945 | 0.037690 | 0.5027 | ok | zym-1t |
| det_z | `{"n":128}` | 23.694325 | 46.696379 | 0.5074 | ok | zym-1t |
| det_z | `{"n":16}` | 0.039684 | 0.078126 | 0.5079 | ok | zym-1t |
| det_z | `{"n":32}` | 0.449767 | 0.963082 | 0.4670 | ok | zym-1t |
| det_z | `{"n":48}` | 1.404883 | 3.032182 | 0.4633 | ok | zym-1t |
| det_z | `{"n":64}` | 2.369628 | 5.147477 | 0.4603 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002384 | 0.004538 | 0.5253 | ok | zym-1t |
| det_z | `{"n":96}` | 11.592283 | 22.708968 | 0.5105 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002665 | 0.005059 | 0.5268 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009537 | 0.018284 | 0.5216 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.698369 | 1.921145 | 0.3635 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.230649 | 5.192413 | 0.4296 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.857806 | 13.114877 | 0.4467 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.232503 | 0.631395 | 0.3682 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.949306 | 3.949750 | 0.2403 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.921838 | 47.478274 | 0.2300 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 78.228908 | 331.849434 | 0.2357 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.344391 | 8.179803 | 0.5311 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.668644 | 5.625641 | 0.2966 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.113952 | 0.221412 | 0.5147 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.045194 | 0.091390 | 0.4945 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.104224 | 0.206805 | 0.5040 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035336 | 0.073136 | 0.4832 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.517320 | 93.161041 | 0.4671 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.122349 | 19.116457 | 0.3203 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041868 | 0.082644 | 0.5066 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.776927 | 5.511476 | 0.5038 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.473310 | 2.504681 | 0.5882 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003757 | 0.007904 | 0.4753 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.151121 | 0.347988 | 0.4343 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.059260 | 0.123139 | 0.4812 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.103763 | 0.215321 | 0.4819 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.092993 | 0.194613 | 0.4778 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.053009 | 0.105797 | 0.5010 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.393882 | 0.781734 | 0.5039 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.697096 | 3.416799 | 0.4967 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005360 | 0.010730 | 0.4995 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.005550 | 0.011271 | 0.4924 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.019196 | 0.046116 | 0.4163 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.004658 | 0.014187 | 0.3283 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002665 | 0.006542 | 0.4074 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.068388 | 0.145180 | 0.4711 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016821 | 0.034704 | 0.4847 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.45 | 128 | pass | path=benchmarks/compare/results-p5c1/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_calculus_leak | 17.34 | 64 | pass | path=benchmarks/compare/results-p5c1/memory/audit_calculus_leak.time; tag=mem-audit_calculus_leak; peak_source=/usr/bin/time -v; jsonl_records=10; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_calculus_leak --reps-scale 0.2 --only-case audit_calculus_leak |
| audit_rules_leak | 10.55 | 64 | pass | path=benchmarks/compare/results-p5c1/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.52 | none | info | path=benchmarks/compare/results-p5c1/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.27 | none | info | path=benchmarks/compare/results-p5c1/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 6.02 | none | info | path=benchmarks/compare/results-p5c1/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 32.54 | 45 | pass | path=benchmarks/compare/results-p5c1/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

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
| factor_univariate_z | true | 0 | 0 | 0 | 0 | 12 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| isolate_real_roots | true | 0 | 0 | 0 | 0 | 16 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| resultant | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| resultant | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 3080 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 2000 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 36 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 168 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2684 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 3108 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 2068 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 24 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 132 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2380 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 7458 | 0 | n/a | 176 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 1448 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 376 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 48 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 324 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 100 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| solve_inequality | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| solve_inequality | true | 0 | 4879 | 0 | n/a | 120 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 7458 | 0 | n/a | 176 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 1448 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 280 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 40 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 236 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 68 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| checksum_verification | pass | records=964 groups=200 mismatches=0 mismatch_keys=0 unverified=0 skipped=234 isolated_mismatches=0 |
| isolated_checksum_verification | pass | records=3200 groups=110 mismatches=0 unverified=0 skipped=160; last run per tag wins |
| drift_evidence | pass | rows=3 start=3.070371 end=2.867826 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=5; attempt_groups=640 measured_groups=480 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=161 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=80 managed=40 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=24 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=7 jsonl_files=7 rows=7 |
| memory_fateman_zp | pass | peaks=8.45 MB, 17.34 MB, 10.55 MB, 32.54 MB limit=45 MB |
| verification_md | pass | reported_records=964 reported_groups=200 reported_mismatches=0 reported_unverified=0 computed_records=964 computed_groups=200 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-p5c1/workspace.md: 6 status row(s) |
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
| 3200 | 110 | 0 | 0 | 160 |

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
| `benchmarks/compare/results-p5c1/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5c1/flint.jsonl, benchmarks/compare/results-p5c1/gmpy2.jsonl, benchmarks/compare/results-p5c1/numpy.jsonl, benchmarks/compare/results-p5c1/symbolica.jsonl, benchmarks/compare/results-p5c1/symengine.jsonl, benchmarks/compare/results-p5c1/sympy.jsonl, benchmarks/compare/results-p5c1/zym-1t.jsonl, benchmarks/compare/results-p5c1/zym.jsonl; records=964 |
| `benchmarks/compare/results-p5c1-isolated/*.jsonl` | found | 1260 file(s): benchmarks/compare/results-p5c1-isolated/flint.ac_replace_sum.run1.jsonl, benchmarks/compare/results-p5c1-isolated/flint.ac_replace_sum.run2.jsonl, benchmarks/compare/results-p5c1-isolated/flint.ac_replace_sum.run3.jsonl, benchmarks/compare/results-p5c1-isolated/flint.ac_replace_sum.run4.jsonl, benchmarks/compare/results-p5c1-isolated/flint.ac_replace_sum.run5.jsonl, benchmarks/compare/results-p5c1-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-p5c1-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-p5c1-isolated/flint.bigint_mul.run3.jsonl ...; records=3200 |
| `benchmarks/compare/results-p5c1/memory/*.jsonl` | found | 7 file(s): benchmarks/compare/results-p5c1/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-p5c1/memory/audit_calculus_leak.jsonl, benchmarks/compare/results-p5c1/memory/audit_rules_leak.jsonl, benchmarks/compare/results-p5c1/memory/det_z.jsonl, benchmarks/compare/results-p5c1/memory/factor_mpoly.jsonl, benchmarks/compare/results-p5c1/memory/factor_z.jsonl, benchmarks/compare/results-p5c1/memory/fateman_zp.jsonl; records=56 |
| `benchmarks/compare/results-p5c1/memory/*.time` | found | 7 file(s): benchmarks/compare/results-p5c1/memory/audit_algebra_leak.time, benchmarks/compare/results-p5c1/memory/audit_calculus_leak.time, benchmarks/compare/results-p5c1/memory/audit_rules_leak.time, benchmarks/compare/results-p5c1/memory/det_z.time, benchmarks/compare/results-p5c1/memory/factor_mpoly.time, benchmarks/compare/results-p5c1/memory/factor_z.time, benchmarks/compare/results-p5c1/memory/fateman_zp.time |
| `benchmarks/compare/results-p5c1/drift.tsv` | found | file present |
| `benchmarks/compare/results-p5c1/workspace.md` | found | file present |
| `benchmarks/compare/results-p5c1/verification.md` | found | file present |
| `benchmarks/compare/results-p5c1/kernel-hashes-before.txt` | found | file present |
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
