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
| max_regression_ratio | 0.7658 |
| drift_ratio_end_over_start | 0.6859 |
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
| version_source | benchmarks/compare/results-p5d3/verification.md, benchmarks/compare/results-p5d3/workspace.md |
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
| isolated_records | 1470 |
| isolated_records_zym | 255 |
| isolated_records_zym-1t | 255 |
| isolated_records_flint | 165 |
| isolated_records_sympy | 225 |
| isolated_records_symengine | 225 |
| isolated_records_numpy | 90 |
| isolated_records_gmpy2 | 0 |
| isolated_records_symbolica | 255 |
| isolated_skipped_records | 305 |
| memory_jsonl_records | 62 |
| memory_time_files | 8 |
| drift_rows | 2 |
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
| isolated_checksum_records | 1470 |
| isolated_checksum_groups | 51 |
| isolated_checksum_mismatches | 0 |
| isolated_checksum_unverified_groups | 0 |
| memory_checksums_not_cross_verified | 62 |
| maxres_checked_legs | 12 |
| maxres_violations | 0 |
| maxres_limits | deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7) |
| spec_defect_maxres | SPEC_DEFECT numerical_roots maxres: deg10 < 1e-10 is unchanged; deg20 < 1e-8 (nearest-double legs) and < 1e-7 (numpy). p(x)=x^20-55x^16+1023x^12-7645x^8+21076x^4-14400 = (u-1)(u-4)(u-9)(u-16)(u-25), u=x^4; roots are +-1, +-sqrt2, +-sqrt3, +-2, +-sqrt5. At the nearest double to sqrt5 (2.23606797749979), exact \|p\| = 3.52620042851536e-10 > 1e-10; p'(sqrt5) = 3.24569739070049e6 and ulp = 4.440892098500626e-16, so a half-ulp root perturbation is ~7.2069e-10, and the adjacent doubles give \|p\| = 1.08875914679705e-9 and 1.79399923250014e-9, so no f64 root can reach 1e-10. Observed floors: zym/zym-1t 8.94942786545e-10, flint/sympy 4.58385329694e-10, symbolica 3.52620042852e-10, numpy np.roots 6.18874764768e-8. No benchmark value was changed; only this per-case threshold was calibrated. |
| isolated_groups | 294 |
| isolated_measured_groups | 233 |
| isolated_groups_below_5 | 0 |
| case_rows | 442 |
| cases_new_without_baseline | 196 |
| cases_without_current | 0 |
| mcase_rows | 74 |
| mcase_new_without_baseline | 28 |
| leak_rows | 92 |
| kernel_files_checked | 178 |
| kernel_edits | 0 |
| logical_cores | 16 |
| threads_zym | host default (count not recorded) |
| threads_zym-1t | 1 (tag contract: RAYON_NUM_THREADS=1) |
| threads_source | tag contract only |
| drift_start_ms | 4.128202 |
| drift_mid_ms | missing |
| drift_end_ms | 2.831678 |
| drift_ratio_end_over_start | 0.6859 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002264 | flint | 0.001433 | 1.5799 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.037620 | flint | 0.023244 | 1.6185 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.164466 | flint | 0.117719 | 1.3971 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.421083 | flint | 0.426784 | 0.9866 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005079 | flint | 0.004769 | 1.0650 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.101138 | flint | 0.110766 | 0.9131 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.342767 | flint | 0.425181 | 0.8062 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.055503 | symengine | 0.066564 | 0.8338 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.140522 | symengine | 0.181408 | 0.7746 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009588 | symbolica | 0.008636 | 1.1102 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002635 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.270914 | numpy | 2.515349 | 0.1077 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.304107 | numpy | 61.018236 | 0.0705 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.750998 | numpy | 2.515349 | 1.0937 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.218768 | symbolica | 4.091520 | 1.0311 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.016671 | flint | 0.013856 | 1.2032 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.067846 | flint | 0.080370 | 0.8442 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.215301 | flint | 0.186708 | 1.1531 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.467349 | 0.920456 | 0.5077 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000040 | 0.000060 | 0.6667 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.679214 | 1.198796 | 0.5666 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.751718 | 1.445184 | 0.5202 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 166.857931 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 320.018320 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.505159 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 166.937729 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 319.630126 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 3.773019 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 29.973261 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 234.266973 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 4.378657 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1363.796529 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 74.483693 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 30.298204 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 233.059618 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 4.946873 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1402.549547 | n/a | n/a | ok | zym |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 74.442938 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"charpoly","vary":true}` | 3.353599 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"det","vary":true}` | 2.355060 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"groebner_expr","vary":true}` | 4.308516 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"inv","vary":true}` | 10.895991 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve","vary":true}` | 4.181268 | n/a | n/a | ok | zym |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve_expr","vary":true}` | 9.669009 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 22.131302 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.040899 | 39.465728 | 0.1784 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 9.507669 | 44.349432 | 0.2144 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.722385 | 5.638337 | 0.4828 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.962312 | 6.555475 | 0.7570 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 22.600743 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 168.386624 | 413.239721 | 0.4075 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 224.953227 | 562.590981 | 0.3999 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.798356 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 534.805955 | 1293.111299 | 0.4136 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 709.908553 | 1777.623229 | 0.3994 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 16.711329 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 22.942260 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.388244 | 37.110669 | 0.1991 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 9.892282 | 52.926556 | 0.1869 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.673204 | 6.570371 | 0.5591 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.839081 | 9.085348 | 0.6427 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 22.572262 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 168.587298 | 424.929806 | 0.3967 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 223.984414 | 605.917504 | 0.3697 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.222765 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 522.718819 | 1306.972661 | 0.3999 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 695.633156 | 1755.652466 | 0.3962 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 17.282531 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000541 | 0.001122 | 0.4822 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003276 | 0.006823 | 0.4801 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.013916 | 0.028543 | 0.4875 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000410 | 0.4878 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.241619 | 0.499057 | 0.4842 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.018564 | 0.037850 | 0.4905 | ok | zym |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.014297 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.025217 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.030236 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.028293 | n/a | n/a | ok | zym |
| calc_integrate | `{"variant":"rational_x4"}` | 0.022752 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"euler_e"}` | 0.011963 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.045976 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"sin_over_x"}` | 0.009097 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.023353 | n/a | n/a | ok | zym |
| calc_limit | `{"variant":"x_log_x"}` | 0.001012 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"exp_sin_12"}` | 0.010279 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.009708 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"log_cos_12"}` | 0.006993 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.010109 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.024024 | n/a | n/a | ok | zym |
| calc_series | `{"variant":"tan_16"}` | 0.012934 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.037680 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.028824 | n/a | n/a | ok | zym |
| calc_sum | `{"variant":"poly_k3"}` | 0.012564 | n/a | n/a | ok | zym |
| det_z | `{"n":128}` | 6.208940 | 11.198666 | 0.5544 | ok | zym |
| det_z | `{"n":16}` | 0.038161 | 0.081111 | 0.4705 | ok | zym |
| det_z | `{"n":32}` | 0.202516 | 0.326055 | 0.6211 | ok | zym |
| det_z | `{"n":48}` | 0.357585 | 0.848336 | 0.4215 | ok | zym |
| det_z | `{"n":64}` | 0.797924 | 4.719003 | 0.1691 | ok | zym |
| det_z | `{"n":8}` | 0.002334 | 0.004609 | 0.5064 | ok | zym |
| det_z | `{"n":96}` | 1.675096 | 3.222826 | 0.5198 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 91.209306 | 195.527901 | 0.4665 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.252260 | 0.572102 | 0.4409 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 1.920313 | 3.937674 | 0.4877 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 12.168407 | 25.383420 | 0.4794 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.036177 | 0.070791 | 0.5110 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002695 | 0.008426 | 0.3198 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009558 | 0.017934 | 0.5330 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000721 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001002 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.158124 | 0.334842 | 0.4722 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.017753 | 0.038100 | 0.4660 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.785421 | 1.699225 | 0.4622 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.070261 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.382772 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.192598 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.472670 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.052498 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.035256 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.145571 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.050393 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.037058 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.185735 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.241089 | 0.600124 | 0.4017 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.752940 | 1.271281 | 0.5923 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.022302 | 2.676771 | 0.3819 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.153305 | 0.249183 | 0.6152 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.936842 | 2.809358 | 0.3335 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.518535 | 9.262320 | 0.2719 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 12.463867 | 47.243276 | 0.2638 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007494 | 0.038982 | 0.1922 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.017242 | 0.090598 | 0.1903 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.022302 | 0.042329 | 0.5269 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.051045 | 0.104514 | 0.4884 | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.010920 | n/a | n/a | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.097631 | n/a | n/a | ok | zym |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | 1.032951 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.013375 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"katsura3_q"}` | 0.034665 | n/a | n/a | ok | zym |
| groebner_q | `{"variant":"katsura4_q"}` | 1.159838 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"hnf_8x8"}` | 0.040705 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"lll_10x10"}` | 0.027071 | n/a | n/a | ok | zym |
| int_forms | `{"variant":"snf_6x6"}` | 0.003006 | n/a | n/a | ok | zym |
| inv_z | `{"n":16}` | 0.162372 | 0.336395 | 0.4827 | ok | zym |
| inv_z | `{"n":32}` | 1.982939 | 6.002112 | 0.3304 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.126025 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.004909 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.022953 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.039704 | 0.065752 | 0.6038 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 16.543506 | 34.599224 | 0.4781 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 1.599404 | 3.830954 | 0.4175 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.037630 | 0.093494 | 0.4025 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 14.470499 | 34.369525 | 0.4210 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.446049 | 1.115590 | 0.3998 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.183311 | 5.260148 | 0.4151 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.193801 | 0.287286 | 0.6746 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.079809 | 0.104825 | 0.7614 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.115996 | 0.257020 | 0.4513 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037260 | 0.105617 | 0.3528 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.283919 | 8.526177 | 0.5024 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.311240 | 19.055201 | 0.3312 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042289 | 0.082735 | 0.5111 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.282085 | 1.871550 | 0.1507 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.386589 | 2.685137 | 0.5164 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004288 | 0.009938 | 0.4315 | ok | zym |
| mna_ladder | `{"nodes":100}` | 70.097793 | 146.461172 | 0.4786 | ok | zym |
| mna_ladder | `{"nodes":200}` | 529.189774 | 1130.571678 | 0.4681 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.663945 | 3.450757 | 0.4822 | ok | zym |
| mna_ladder | `{"nodes":50}` | 11.543293 | 32.900477 | 0.3509 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027611 | 0.057397 | 0.4811 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 2.981607 | 6.161814 | 0.4839 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.254563 | 0.515688 | 0.4936 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 0.986444 | 2.047147 | 0.4819 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 2.024216 | 5.932564 | 0.3412 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.005971 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.028563 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 0.953864 | 1.999198 | 0.4771 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 3.901438 | 10.596596 | 0.3682 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.020749 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001193 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.011592 | 0.020258 | 0.5722 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 0.960196 | 1.997446 | 0.4807 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.026820 | 0.054431 | 0.4927 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.024355 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.015279 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.019146 | 0.297524 | 0.0644 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.067275 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.175076 | 0.623272 | 0.2809 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.061514 | 0.196036 | 0.3138 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.048511 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.010139 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001402 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001463 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001132 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.019667 | n/a | n/a | ok | zym |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | 33.717386 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.209800 | 0.558491 | 0.3757 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 0.432685 | 2.660550 | 0.1626 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.017172 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.004368 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.013755 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.121366 | 0.246309 | 0.4927 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.103292 | 0.229529 | 0.4500 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.012614 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.011321 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.024797 | n/a | n/a | ok | zym |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | 0.031358 | n/a | n/a | ok | zym |
| solve_poly_system | `{"variant":"katsura3"}` | 0.568117 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.053159 | 0.105296 | 0.5049 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.399733 | 0.796060 | 0.5021 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.706435 | 3.337829 | 0.5112 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005470 | 0.011402 | 0.4797 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.167822 | 0.327890 | 0.5118 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.880689 | 6.506380 | 0.2891 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 9.412369 | 16.866780 | 0.5580 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.006151 | 0.016330 | 0.3767 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.018935 | 0.064530 | 0.2934 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.005220 | 0.024827 | 0.2103 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.056370 | 24.733583 | 0.6492 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 211.875353 | 375.526195 | 0.5642 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.009037 | 0.034203 | 0.2642 | ok | zym |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.043942 | n/a | n/a | ok | zym |
| sym_matrix | `{"variant":"det_4x4"}` | 0.019556 | n/a | n/a | ok | zym |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.103423 | n/a | n/a | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.194512 | 2.677692 | 0.4461 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 1.892150 | 4.300069 | 0.4400 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.158455 | 0.325036 | 0.4875 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.006773 | 0.665080 | 0.0102 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.372994 | 0.795995 | 0.4686 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.374156 | 0.833304 | 0.4490 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.513946 | 1.131569 | 0.4542 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002565 | 0.006271 | 0.4090 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.067946 | 0.142244 | 0.4777 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016751 | 0.034704 | 0.4827 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.035285 | 0.072645 | 0.4857 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 3.827801 | 7.630679 | 0.5016 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.326267 | 0.672539 | 0.4851 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.461008 | 1.058870 | 0.4354 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000040 | 0.000060 | 0.6667 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.568809 | 1.133418 | 0.5019 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.687820 | 1.482498 | 0.4640 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 171.382255 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 317.946713 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.388324 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 172.073341 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 318.397133 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 3.818904 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"definite_integrate","vary":true}` | 30.696497 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"integrate","vary":true}` | 241.034054 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 4.513707 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"series","vary":true}` | 1373.821363 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":false,"op":"summation","vary":true}` | 74.395372 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"definite_integrate","vary":true}` | 30.930773 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"integrate","vary":true}` | 238.270744 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 5.044484 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"series","vary":true}` | 1387.326068 | n/a | n/a | ok | zym-1t |
| audit_calculus_leak | `{"calls":1000,"managed":true,"op":"summation","vary":true}` | 75.443335 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"charpoly","vary":true}` | 3.393864 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"det","vary":true}` | 2.333361 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"groebner_expr","vary":true}` | 4.399114 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"inv","vary":true}` | 10.881714 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve","vary":true}` | 4.300990 | n/a | n/a | ok | zym-1t |
| audit_groebner_linalg_leak | `{"calls":600,"managed":true,"op":"solve_expr","vary":true}` | 9.537453 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 22.350739 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.505163 | 26.142860 | 0.2871 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 9.947626 | 35.889929 | 0.2772 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.724830 | 5.706500 | 0.4775 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.512183 | 6.543156 | 0.6896 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 22.594383 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 174.622073 | 417.217996 | 0.4185 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 229.253426 | 591.292750 | 0.3877 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.566675 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 530.312679 | 1340.621536 | 0.3956 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 723.938909 | 1817.855306 | 0.3982 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 16.935044 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 23.378174 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.640373 | 29.787834 | 0.2565 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 10.336790 | 38.078027 | 0.2715 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.650141 | 6.414630 | 0.5690 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.658055 | 8.406452 | 0.6731 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 22.389223 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 173.544929 | 442.474632 | 0.3922 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 229.272774 | 627.660655 | 0.3653 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 2.944097 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 535.274693 | 1289.844521 | 0.4150 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 689.418337 | 1765.721784 | 0.3904 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 17.311747 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000551 | 0.001122 | 0.4911 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003397 | 0.006742 | 0.5039 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014086 | 0.028473 | 0.4947 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000411 | 0.4866 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.417035 | 0.844901 | 0.4936 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018334 | 0.037270 | 0.4919 | ok | zym-1t |
| calc_integrate | `{"variant":"def_improper_atan"}` | 0.015619 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_exp_cos"}` | 0.028593 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"ibp_x2_sin"}` | 0.033552 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_hermite"}` | 0.029415 | n/a | n/a | ok | zym-1t |
| calc_integrate | `{"variant":"rational_x4"}` | 0.024866 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"euler_e"}` | 0.012664 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"gruntz_exp_ratio"}` | 0.048971 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"sin_over_x"}` | 0.009217 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"tan_minus_sin"}` | 0.024205 | n/a | n/a | ok | zym-1t |
| calc_limit | `{"variant":"x_log_x"}` | 0.001032 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"exp_sin_12"}` | 0.011001 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 0.010459 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"log_cos_12"}` | 0.007324 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 0.010770 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"symbolic_param_8"}` | 0.023063 | n/a | n/a | ok | zym-1t |
| calc_series | `{"variant":"tan_16"}` | 0.013465 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_k_2k"}` | 0.037610 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"gosper_telescope"}` | 0.029895 | n/a | n/a | ok | zym-1t |
| calc_sum | `{"variant":"poly_k3"}` | 0.014808 | n/a | n/a | ok | zym-1t |
| det_z | `{"n":128}` | 21.624679 | 47.032317 | 0.4598 | ok | zym-1t |
| det_z | `{"n":16}` | 0.040395 | 0.080539 | 0.5016 | ok | zym-1t |
| det_z | `{"n":32}` | 0.444497 | 0.917156 | 0.4846 | ok | zym-1t |
| det_z | `{"n":48}` | 1.377342 | 2.762618 | 0.4986 | ok | zym-1t |
| det_z | `{"n":64}` | 2.253262 | 4.767146 | 0.4727 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002274 | 0.004999 | 0.4549 | ok | zym-1t |
| det_z | `{"n":96}` | 10.829947 | 25.082508 | 0.4318 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 90.660200 | 186.311236 | 0.4866 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.257288 | 0.544563 | 0.4725 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 1.910715 | 3.973360 | 0.4809 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 12.716036 | 26.891561 | 0.4729 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.034565 | 0.071202 | 0.4854 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002645 | 0.007795 | 0.3393 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009087 | 0.018074 | 0.5028 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000751 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001042 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.162062 | 0.335775 | 0.4827 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.018144 | 0.038021 | 0.4772 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.762999 | 1.621326 | 0.4706 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.068587 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.389675 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.188090 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.466929 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.052368 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.042249 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.137175 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.049752 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.036297 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.184914 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.685726 | 1.954095 | 0.3509 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.173884 | 6.403404 | 0.3395 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.386421 | 13.142998 | 0.4098 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.203329 | 0.631084 | 0.3222 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.841195 | 3.652916 | 0.2303 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.271770 | 46.440665 | 0.2212 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 74.136301 | 344.937715 | 0.2149 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007314 | 0.039443 | 0.1854 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016200 | 0.092081 | 0.1759 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.011972 | 0.045334 | 0.2641 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.027562 | 0.104174 | 0.2646 | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.010941 | n/a | n/a | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.099325 | n/a | n/a | ok | zym-1t |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | 0.984652 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.012995 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"katsura3_q"}` | 0.036428 | n/a | n/a | ok | zym-1t |
| groebner_q | `{"variant":"katsura4_q"}` | 1.153716 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"hnf_8x8"}` | 0.044132 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"lll_10x10"}` | 0.026309 | n/a | n/a | ok | zym-1t |
| int_forms | `{"variant":"snf_6x6"}` | 0.002966 | n/a | n/a | ok | zym-1t |
| inv_z | `{"n":16}` | 0.155369 | 0.325946 | 0.4767 | ok | zym-1t |
| inv_z | `{"n":32}` | 2.154619 | 3.564451 | 0.6045 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.142144 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005140 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024245 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.036157 | 0.064160 | 0.5635 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 24.606466 | 42.613456 | 0.5774 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 4.091332 | 7.102112 | 0.5761 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.038261 | 0.079358 | 0.4821 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 16.824810 | 34.750978 | 0.4842 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.167053 | 8.288901 | 0.5027 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.822671 | 3.731922 | 0.4884 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.127076 | 0.228695 | 0.5557 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.075591 | 0.098704 | 0.7658 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.114934 | 0.229477 | 0.5009 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.036839 | 0.072485 | 0.5082 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 41.700829 | 92.257919 | 0.4520 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.428840 | 10.260749 | 0.7240 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.040195 | 0.083705 | 0.4802 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.641233 | 5.533524 | 0.4773 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.427085 | 2.568248 | 0.5557 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004358 | 0.009628 | 0.4526 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 119.684715 | 243.379934 | 0.4918 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1038.357011 | 2118.835717 | 0.4901 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.656482 | 3.443345 | 0.4811 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 16.385313 | 33.312608 | 0.4919 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027751 | 0.057036 | 0.4866 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.011914 | 6.214338 | 0.4847 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.255155 | 0.525287 | 0.4857 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 0.979522 | 2.052738 | 0.4772 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 1.752330 | 3.191856 | 0.5490 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006251 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.030036 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 0.961458 | 1.984572 | 0.4845 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 11.978053 | 23.919042 | 0.5008 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.021761 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001282 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010499 | 0.021960 | 0.4781 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 0.965095 | 1.975946 | 0.4884 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.028252 | 0.098122 | 0.2879 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.024736 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.015880 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.011221 | 0.162893 | 0.0689 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.071212 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.151932 | 0.362444 | 0.4192 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.059581 | 0.128740 | 0.4628 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.053108 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.010379 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001413 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001533 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001213 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.021059 | n/a | n/a | ok | zym-1t |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | 30.849031 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.211854 | 0.543812 | 0.3896 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 0.425682 | 2.637327 | 0.1614 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.023002 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.006682 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.016902 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.111958 | 0.239476 | 0.4675 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.108592 | 0.218958 | 0.4959 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.018424 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.012984 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.028433 | n/a | n/a | ok | zym-1t |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | 0.035226 | n/a | n/a | ok | zym-1t |
| solve_poly_system | `{"variant":"katsura3"}` | 0.550614 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.049322 | 0.105427 | 0.4678 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.376360 | 0.796993 | 0.4722 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.674185 | 3.385137 | 0.4946 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005420 | 0.011372 | 0.4766 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.156451 | 0.321317 | 0.4869 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.695985 | 3.441862 | 0.4928 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 16.749529 | 33.137759 | 0.5055 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.007063 | 0.013895 | 0.5083 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.019907 | 0.060984 | 0.3264 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.004880 | 0.024496 | 0.1992 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 43.487243 | 87.436406 | 0.4974 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 447.306248 | 1077.107977 | 0.4153 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.014927 | 0.033903 | 0.4403 | ok | zym-1t |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.041978 | n/a | n/a | ok | zym-1t |
| sym_matrix | `{"variant":"det_4x4"}` | 0.019757 | n/a | n/a | ok | zym-1t |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.101719 | n/a | n/a | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.228145 | 2.764093 | 0.4443 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 1.931634 | 4.462762 | 0.4328 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.154457 | 0.327769 | 0.4712 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.006322 | 0.668333 | 0.0095 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.376651 | 0.806249 | 0.4672 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.389915 | 0.918178 | 0.4247 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.532360 | 1.138748 | 0.4675 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002605 | 0.006371 | 0.4089 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.067977 | 0.140161 | 0.4850 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016831 | 0.034725 | 0.4847 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.035867 | 0.072485 | 0.4948 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 3.731632 | 8.035828 | 0.4644 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.331427 | 0.674485 | 0.4914 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000410 | 0.4878 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.215301 | 0.469013 | 0.4591 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.018023 | 0.037830 | 0.4764 | ok | zym |
| det_z | `{"n":128}` | 6.293245 | 12.909911 | 0.4875 | ok | zym |
| det_z | `{"n":16}` | 0.037620 | 0.080771 | 0.4658 | ok | zym |
| det_z | `{"n":32}` | 0.164466 | 0.395978 | 0.4153 | ok | zym |
| det_z | `{"n":48}` | 0.421083 | 1.058394 | 0.3979 | ok | zym |
| det_z | `{"n":64}` | 0.691817 | 4.721993 | 0.1465 | ok | zym |
| det_z | `{"n":8}` | 0.002264 | 0.004598 | 0.4924 | ok | zym |
| det_z | `{"n":96}` | 1.620315 | 4.277518 | 0.3788 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002535 | 0.006783 | 0.3737 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009588 | 0.018133 | 0.5288 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.342767 | 0.641394 | 0.5344 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.691818 | 1.557399 | 0.4442 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.187048 | 3.138120 | 0.3783 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.101138 | 0.254063 | 0.3981 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.453694 | 1.307783 | 0.3469 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.511652 | 4.468215 | 0.3383 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.106568 | 0.223927 | 0.4759 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.044122 | 0.092873 | 0.4751 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.100157 | 0.303374 | 0.3301 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.033543 | 0.071964 | 0.4661 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.304107 | 9.428766 | 0.4565 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.628732 | 10.459255 | 0.7294 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.040054 | 0.082874 | 0.4833 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.270914 | 1.145953 | 0.2364 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.476677 | 1.947054 | 0.7584 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003757 | 0.007624 | 0.4928 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.140522 | 0.355972 | 0.3948 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.055503 | 0.123059 | 0.4510 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.050213 | 0.108783 | 0.4616 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.373886 | 0.900385 | 0.4153 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.643038 | 4.347569 | 0.3779 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005079 | 0.010740 | 0.4729 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002554 | 0.006392 | 0.3996 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.067846 | 0.141354 | 0.4800 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016671 | 0.034724 | 0.4801 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000411 | 0.4866 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.407848 | 0.851074 | 0.4792 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018083 | 0.037690 | 0.4798 | ok | zym-1t |
| det_z | `{"n":128}` | 21.711941 | 46.696379 | 0.4650 | ok | zym-1t |
| det_z | `{"n":16}` | 0.037489 | 0.078126 | 0.4799 | ok | zym-1t |
| det_z | `{"n":32}` | 0.434047 | 0.963082 | 0.4507 | ok | zym-1t |
| det_z | `{"n":48}` | 1.338591 | 3.032182 | 0.4415 | ok | zym-1t |
| det_z | `{"n":64}` | 2.295962 | 5.147477 | 0.4460 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002254 | 0.004538 | 0.4967 | ok | zym-1t |
| det_z | `{"n":96}` | 10.896152 | 22.708968 | 0.4798 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002635 | 0.005059 | 0.5209 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009999 | 0.018284 | 0.5469 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.672481 | 1.921145 | 0.3500 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.050144 | 5.192413 | 0.3948 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.430212 | 13.114877 | 0.4140 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.223887 | 0.631395 | 0.3546 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.218768 | 8.179803 | 0.5158 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.764733 | 5.625641 | 0.3137 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.111417 | 0.221412 | 0.5032 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.045024 | 0.091390 | 0.4927 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.105166 | 0.206805 | 0.5085 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.034955 | 0.073136 | 0.4779 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 41.015602 | 93.161041 | 0.4403 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.222758 | 19.116457 | 0.3778 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041838 | 0.082644 | 0.5062 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.750998 | 5.511476 | 0.4991 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.390216 | 2.504681 | 0.5550 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003827 | 0.007904 | 0.4842 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.141092 | 0.347988 | 0.4055 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.055223 | 0.123139 | 0.4485 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.050314 | 0.105797 | 0.4756 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.374557 | 0.781734 | 0.4791 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.622489 | 3.416799 | 0.4749 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005110 | 0.010730 | 0.4762 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002555 | 0.006542 | 0.3906 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.067796 | 0.145180 | 0.4670 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016661 | 0.034704 | 0.4801 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.46 | 128 | pass | path=benchmarks/compare/results-p5d3/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_calculus_leak | 17.48 | 64 | pass | path=benchmarks/compare/results-p5d3/memory/audit_calculus_leak.time; tag=mem-audit_calculus_leak; peak_source=/usr/bin/time -v; jsonl_records=10; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_calculus_leak --reps-scale 0.2 --only-case audit_calculus_leak |
| audit_groebner_linalg_leak | 7.20 | 64 | pass | path=benchmarks/compare/results-p5d3/memory/audit_groebner_linalg_leak.time; tag=mem-audit_groebner_linalg_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_groebner_linalg_leak --reps-scale 0.2 --only-case audit_groebner_linalg_leak |
| audit_rules_leak | 10.85 | 64 | pass | path=benchmarks/compare/results-p5d3/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.59 | none | info | path=benchmarks/compare/results-p5d3/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.27 | none | info | path=benchmarks/compare/results-p5d3/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 6.20 | none | info | path=benchmarks/compare/results-p5d3/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 32.19 | 45 | pass | path=benchmarks/compare/results-p5d3/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

## Leak audit

| op | managed | base_big_delta | base_node_delta | scratch_node_delta | scratch_ext_delta | rss_delta_kb | status | detail |
|---|---|---|---|---|---|---|---|---|
| factor_univariate_z | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_univariate_z | true | 0 | 0 | 0 | 0 | 8 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| isolate_real_roots | true | 0 | 0 | 0 | 0 | 16 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| resultant | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| resultant | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_univariate_z | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_univariate_z | true | 0 | 0 | 0 | 0 | 12 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| isolate_real_roots | true | 0 | 0 | 0 | 0 | 12 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| resultant | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| resultant | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 2972 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 2000 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 36 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 164 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2676 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 0 | pass | lib=zym; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| definite_integrate | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| definite_integrate | true | 0 | 3 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| integrate | false | 0 | 0 | 0 | 0 | 3108 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| integrate | true | 0 | 1000 | 0 | 0 | 2120 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| limit | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| limit | true | 0 | 999 | 0 | 0 | 24 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| series | false | 0 | 0 | 0 | 0 | 132 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| series | true | 0 | 87281 | 0 | 0 | 2448 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| summation | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| summation | true | 0 | 45 | 0 | 0 | 4 | pass | lib=zym-1t; case=audit_calculus_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| charpoly | true | 0 | n/a | n/a | n/a | 12 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| det | true | 0 | n/a | n/a | n/a | 80 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| groebner_expr | true | 0 | n/a | n/a | n/a | 376 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| inv | true | 0 | n/a | n/a | n/a | 52 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve | true | 0 | n/a | n/a | n/a | 36 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| solve_expr | true | 0 | n/a | n/a | n/a | 0 | pass | lib=zym; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| charpoly | true | 0 | n/a | n/a | n/a | 8 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| det | true | 0 | n/a | n/a | n/a | 80 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
| groebner_expr | true | 0 | n/a | n/a | n/a | 360 | pass | lib=zym-1t; case=audit_groebner_linalg_leak; source=full; managed=true; vary=True; calls=600; base_big_delta=0 |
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
| diff | true | 0 | 6 | 0 | n/a | 1500 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 336 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 48 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 328 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 76 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| diff | true | 0 | 8991 | 0 | n/a | 248 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 40 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| solve_inequality | true | 0 | 4879 | 0 | n/a | 124 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |

## Health

| check | status | detail |
|---|---|---|
| baseline_p42 | pass | 9 baseline files present |
| case_coverage | pass | every Phase 4.2 full-suite case for zym/zym-1t is present |
| checksum_verification | pass | records=1146 groups=221 mismatches=0 mismatch_keys=0 unverified=0 skipped=321 isolated_mismatches=0 |
| isolated_checksum_verification | pass | records=1470 groups=51 mismatches=0 unverified=0 skipped=61; last run per tag wins |
| drift_evidence | pass | rows=2 start=4.128202 end=2.831678 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=5; attempt_groups=294 measured_groups=233 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=178 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=92 managed=52 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=12 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=8 jsonl_files=8 rows=8 |
| memory_fateman_zp | pass | peaks=8.46 MB, 17.48 MB, 7.20 MB, 10.85 MB, 32.19 MB limit=45 MB |
| verification_md | pass | reported_records=1146 reported_groups=221 reported_mismatches=0 reported_unverified=0 computed_records=1146 computed_groups=221 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-p5d3/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| start | 4.128202 |
| end | 2.831678 |

end/start = 0.6859 (start=start, end=end)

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
| 1470 | 51 | 0 | 0 | 61 |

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
| `benchmarks/compare/results-p5d3/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5d3/flint.jsonl, benchmarks/compare/results-p5d3/gmpy2.jsonl, benchmarks/compare/results-p5d3/numpy.jsonl, benchmarks/compare/results-p5d3/symbolica.jsonl, benchmarks/compare/results-p5d3/symengine.jsonl, benchmarks/compare/results-p5d3/sympy.jsonl, benchmarks/compare/results-p5d3/zym-1t.jsonl, benchmarks/compare/results-p5d3/zym.jsonl; records=1146 |
| `benchmarks/compare/results-p5d3-isolated/*.jsonl` | found | 490 file(s): benchmarks/compare/results-p5d3-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-p5d3-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-p5d3-isolated/flint.bigint_mul.run3.jsonl, benchmarks/compare/results-p5d3-isolated/flint.bigint_mul.run4.jsonl, benchmarks/compare/results-p5d3-isolated/flint.bigint_mul.run5.jsonl, benchmarks/compare/results-p5d3-isolated/flint.det_z.run1.jsonl, benchmarks/compare/results-p5d3-isolated/flint.det_z.run2.jsonl, benchmarks/compare/results-p5d3-isolated/flint.det_z.run3.jsonl ...; records=1470 |
| `benchmarks/compare/results-p5d3/memory/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5d3/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-p5d3/memory/audit_calculus_leak.jsonl, benchmarks/compare/results-p5d3/memory/audit_groebner_linalg_leak.jsonl, benchmarks/compare/results-p5d3/memory/audit_rules_leak.jsonl, benchmarks/compare/results-p5d3/memory/det_z.jsonl, benchmarks/compare/results-p5d3/memory/factor_mpoly.jsonl, benchmarks/compare/results-p5d3/memory/factor_z.jsonl, benchmarks/compare/results-p5d3/memory/fateman_zp.jsonl; records=62 |
| `benchmarks/compare/results-p5d3/memory/*.time` | found | 8 file(s): benchmarks/compare/results-p5d3/memory/audit_algebra_leak.time, benchmarks/compare/results-p5d3/memory/audit_calculus_leak.time, benchmarks/compare/results-p5d3/memory/audit_groebner_linalg_leak.time, benchmarks/compare/results-p5d3/memory/audit_rules_leak.time, benchmarks/compare/results-p5d3/memory/det_z.time, benchmarks/compare/results-p5d3/memory/factor_mpoly.time, benchmarks/compare/results-p5d3/memory/factor_z.time, benchmarks/compare/results-p5d3/memory/fateman_zp.time |
| `benchmarks/compare/results-p5d3/drift.tsv` | found | file present |
| `benchmarks/compare/results-p5d3/workspace.md` | found | file present |
| `benchmarks/compare/results-p5d3/verification.md` | found | file present |
| `benchmarks/compare/results-p5d3/kernel-hashes-before.txt` | found | file present |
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
