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
| max_regression_ratio | 0.8968 |
| drift_ratio_end_over_start | 1.0257 |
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
| version_source | benchmarks/compare/results-zv2/verification.md, benchmarks/compare/results-zv2/workspace.md |
| full_suite_records | 792 |
| full_suite_records_zym | 171 |
| full_suite_records_zym-1t | 171 |
| full_suite_records_flint | 88 |
| full_suite_records_sympy | 113 |
| full_suite_records_symengine | 88 |
| full_suite_records_numpy | 43 |
| full_suite_records_gmpy2 | 40 |
| full_suite_records_symbolica | 78 |
| full_suite_skipped_records | 151 |
| isolated_records | 2060 |
| isolated_records_zym | 355 |
| isolated_records_zym-1t | 355 |
| isolated_records_flint | 275 |
| isolated_records_sympy | 315 |
| isolated_records_symengine | 305 |
| isolated_records_numpy | 200 |
| isolated_records_gmpy2 | 0 |
| isolated_records_symbolica | 255 |
| isolated_skipped_records | 435 |
| memory_jsonl_records | 46 |
| memory_time_files | 6 |
| drift_rows | 2 |
| p42_full_suite_records | 407 |
| p42_isolated_records | 112 |
| p42_baseline_files_present | 9 |
| checksum_records | 792 |
| checksum_payload_records | 641 |
| checksum_groups | 171 |
| checksum_mismatch_legs | 0 |
| checksum_mismatch_keys | 0 |
| checksum_unverified_groups | 0 |
| checksum_skipped_records | 151 |
| checksum_informational_diffs | 39 |
| checksum_unclassified_keys | base_after, base_before, base_big, base_big_after, base_ext_after, base_ext_before, den_deg, den_terms, hits, im0, iml, imm, j0, j1, j10, j11, j12, j13, j14, j15, j16, j17, j18, j19, j2, j20, j21, j22, j23, j24, j3, j4, j5, j6, j7, j8, j9, magsum, max, min, num_deg, num_terms, re0, rel, rem, s, scratch_after, scratch_before, scratch_big, scratch_big_after, scratch_ext_after, scratch_ext_before, val, vlast, w |
| isolated_checksum_records | 2060 |
| isolated_checksum_groups | 71 |
| isolated_checksum_mismatches | 0 |
| isolated_checksum_unverified_groups | 0 |
| memory_checksums_not_cross_verified | 46 |
| maxres_checked_legs | 24 |
| maxres_violations | 0 |
| maxres_limits | deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7) |
| spec_defect_maxres | SPEC_DEFECT numerical_roots maxres: deg10 < 1e-10 is unchanged; deg20 < 1e-8 (nearest-double legs) and < 1e-7 (numpy). p(x)=x^20-55x^16+1023x^12-7645x^8+21076x^4-14400 = (u-1)(u-4)(u-9)(u-16)(u-25), u=x^4; roots are +-1, +-sqrt2, +-sqrt3, +-2, +-sqrt5. At the nearest double to sqrt5 (2.23606797749979), exact \|p\| = 3.52620042851536e-10 > 1e-10; p'(sqrt5) = 3.24569739070049e6 and ulp = 4.440892098500626e-16, so a half-ulp root perturbation is ~7.2069e-10, and the adjacent doubles give \|p\| = 1.08875914679705e-9 and 1.79399923250014e-9, so no f64 root can reach 1e-10. Observed floors: zym/zym-1t 8.94942786545e-10, flint/sympy 4.58385329694e-10, symbolica 3.52620042852e-10, numpy np.roots 6.18874764768e-8. No benchmark value was changed; only this per-case threshold was calibrated. |
| isolated_groups | 412 |
| isolated_measured_groups | 325 |
| isolated_groups_below_5 | 0 |
| case_rows | 342 |
| cases_new_without_baseline | 96 |
| cases_without_current | 0 |
| mcase_rows | 74 |
| mcase_new_without_baseline | 68 |
| leak_rows | 60 |
| kernel_files_checked | 146 |
| kernel_edits | 0 |
| logical_cores | 16 |
| threads_zym | host default (count not recorded) |
| threads_zym-1t | 1 (tag contract: RAYON_NUM_THREADS=1) |
| threads_source | tag contract only |
| drift_start_ms | 3.530407 |
| drift_mid_ms | missing |
| drift_end_ms | 3.621187 |
| drift_ratio_end_over_start | 1.0257 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002364 | flint | 0.001512 | 1.5635 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.039494 | flint | 0.023965 | 1.6480 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.166459 | flint | 0.122858 | 1.3549 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.378134 | flint | 0.450899 | 0.8386 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005310 | flint | 0.004909 | 1.0817 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.110816 | flint | 0.113511 | 0.9763 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.428356 | flint | 0.416996 | 1.0272 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.061795 | symengine | 0.066905 | 0.9236 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.150440 | symengine | 0.172110 | 0.8741 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009568 | symbolica | 0.008505 | 1.1250 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002645 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.323592 | numpy | 2.710474 | 0.1194 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.593484 | numpy | 68.439035 | 0.0671 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.788608 | numpy | 2.710474 | 1.0288 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.396657 | symbolica | 4.459410 | 0.9859 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.017813 | flint | 0.014477 | 1.2304 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.072284 | flint | 0.083645 | 0.8642 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.227673 | flint | 0.186898 | 1.2182 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.477980 | 0.920456 | 0.5193 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000040 | 0.000060 | 0.6667 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.833550 | 1.198796 | 0.6953 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.740378 | 1.445184 | 0.5123 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 189.910026 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 329.390805 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.943895 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 190.158815 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 329.061053 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 5.515770 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 27.535940 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 12.107641 | 39.465728 | 0.3068 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 17.223639 | 44.349432 | 0.3884 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.679273 | 5.638337 | 0.4752 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 5.752241 | 6.555475 | 0.8775 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 146.170704 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 199.329616 | 413.239721 | 0.4824 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 269.046277 | 562.590981 | 0.4782 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 5.281433 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 626.727576 | 1293.111299 | 0.4847 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 885.549132 | 1777.623229 | 0.4982 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 16.627539 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 29.476199 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 12.690316 | 37.110669 | 0.3420 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 18.149701 | 52.926556 | 0.3429 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.179664 | 6.570371 | 0.4839 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 8.147666 | 9.085348 | 0.8968 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 155.842837 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 224.162487 | 424.929806 | 0.5275 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 266.015650 | 605.917504 | 0.4390 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 4.013154 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 599.143937 | 1306.972661 | 0.4584 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 844.528471 | 1755.652466 | 0.4810 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 17.169578 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000571 | 0.001122 | 0.5089 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003486 | 0.006823 | 0.5109 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.014657 | 0.028543 | 0.5135 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.242752 | 0.499057 | 0.4864 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019075 | 0.037850 | 0.5040 | ok | zym |
| det_z | `{"n":128}` | 7.165138 | 11.198666 | 0.6398 | ok | zym |
| det_z | `{"n":16}` | 0.041296 | 0.081111 | 0.5091 | ok | zym |
| det_z | `{"n":32}` | 0.171118 | 0.326055 | 0.5248 | ok | zym |
| det_z | `{"n":48}` | 0.385537 | 0.848336 | 0.4545 | ok | zym |
| det_z | `{"n":64}` | 2.434329 | 4.719003 | 0.5159 | ok | zym |
| det_z | `{"n":8}` | 0.002444 | 0.004609 | 0.5303 | ok | zym |
| det_z | `{"n":96}` | 1.554532 | 3.222826 | 0.4824 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 96.565223 | 195.527901 | 0.4939 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.278387 | 0.572102 | 0.4866 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 2.058710 | 3.937674 | 0.5228 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 13.094305 | 25.383420 | 0.5159 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.036708 | 0.070791 | 0.5185 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002645 | 0.008426 | 0.3139 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009558 | 0.017934 | 0.5330 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.001132 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001523 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.168804 | 0.334842 | 0.5041 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.019245 | 0.038100 | 0.5051 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.845863 | 1.699225 | 0.4978 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.086541 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.441401 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.217254 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.545014 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.192418 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.189151 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.962580 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.102080 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.083726 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.826597 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.271605 | 0.600124 | 0.4526 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.605346 | 1.271281 | 0.4762 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.401787 | 2.676771 | 0.5237 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.098293 | 0.249183 | 0.3945 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.955317 | 2.809358 | 0.3400 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 3.243923 | 9.262320 | 0.3502 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.982627 | 47.243276 | 0.2960 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.013285 | 0.038982 | 0.3408 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.027572 | 0.090598 | 0.3043 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.017804 | 0.042329 | 0.4206 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.037189 | 0.104514 | 0.3558 | ok | zym |
| inv_z | `{"n":16}` | 0.171909 | 0.336395 | 0.5110 | ok | zym |
| inv_z | `{"n":32}` | 3.393101 | 6.002112 | 0.5653 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.140411 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005420 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024345 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.037880 | 0.065752 | 0.5761 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 24.635405 | 34.599224 | 0.7120 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.118360 | 3.830954 | 0.5530 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.055554 | 0.093494 | 0.5942 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 17.729671 | 34.369525 | 0.5159 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.444086 | 1.115590 | 0.3981 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.901017 | 5.260148 | 0.3614 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.137585 | 0.287286 | 0.4789 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.049773 | 0.104825 | 0.4748 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.117318 | 0.257020 | 0.4565 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037520 | 0.105617 | 0.3552 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.488800 | 8.526177 | 0.5265 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 9.356325 | 19.055201 | 0.4910 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042469 | 0.082735 | 0.5133 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.280441 | 1.871550 | 0.1498 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.406627 | 2.685137 | 0.5239 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.005660 | 0.009938 | 0.5695 | ok | zym |
| mna_ladder | `{"nodes":100}` | 83.538844 | 146.461172 | 0.5704 | ok | zym |
| mna_ladder | `{"nodes":200}` | 643.718579 | 1130.571678 | 0.5694 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.794648 | 3.450757 | 0.5201 | ok | zym |
| mna_ladder | `{"nodes":50}` | 17.098995 | 32.900477 | 0.5197 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.029475 | 0.057397 | 0.5135 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.183752 | 6.161814 | 0.5167 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.270823 | 0.515688 | 0.5252 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 1.051336 | 2.047147 | 0.5136 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 2.144939 | 5.932564 | 0.3616 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.007884 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.038431 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 1.023725 | 1.999198 | 0.5121 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 4.622467 | 10.596596 | 0.4362 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.028102 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001573 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.011050 | 0.020258 | 0.5455 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 1.020027 | 1.997446 | 0.5107 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.029886 | 0.054431 | 0.5491 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.033542 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.018825 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.097862 | 0.297524 | 0.3289 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.103733 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.205051 | 0.623272 | 0.3290 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.072354 | 0.196036 | 0.3691 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.166119 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.066554 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001502 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001593 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001212 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.024285 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.345483 | 0.558491 | 0.6186 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.456349 | 2.660550 | 0.5474 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.021640 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.007023 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.016340 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.136243 | 0.246309 | 0.5531 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.119352 | 0.229529 | 0.5200 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.017343 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.018495 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.053860 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.053169 | 0.105296 | 0.5049 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.403591 | 0.796060 | 0.5070 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.717826 | 3.337829 | 0.5147 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005731 | 0.011402 | 0.5026 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.168754 | 0.327890 | 0.5147 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 3.064501 | 6.506380 | 0.4710 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 10.254082 | 16.866780 | 0.6079 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.008756 | 0.016330 | 0.5362 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.043551 | 0.064530 | 0.6749 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.018304 | 0.024827 | 0.7373 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.023416 | 24.733583 | 0.6478 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 202.922308 | 375.526195 | 0.5404 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.011040 | 0.034203 | 0.3228 | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.297463 | 2.677692 | 0.4845 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.202115 | 4.300069 | 0.5121 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.180676 | 0.325036 | 0.5559 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.372703 | 0.665080 | 0.5604 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.388202 | 0.795995 | 0.4877 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.470725 | 0.833304 | 0.5649 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.566975 | 1.131569 | 0.5011 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002865 | 0.006271 | 0.4569 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.072485 | 0.142244 | 0.5096 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017963 | 0.034704 | 0.5176 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.037781 | 0.072645 | 0.5201 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.346885 | 7.630679 | 0.5697 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.353307 | 0.672539 | 0.5253 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.475835 | 1.058870 | 0.4494 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.594946 | 1.133418 | 0.5249 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.765124 | 1.482498 | 0.5161 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 185.952593 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 332.742793 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 4.434520 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 186.472332 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 336.812711 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.512515 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 33.542554 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 11.411888 | 26.142860 | 0.4365 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 16.351868 | 35.889929 | 0.4556 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 3.077143 | 5.706500 | 0.5392 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 3.926654 | 6.543156 | 0.6001 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 147.069738 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 211.798951 | 417.217996 | 0.5076 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 299.096266 | 591.292750 | 0.5058 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 3.151902 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 676.654579 | 1340.621536 | 0.5047 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 835.201235 | 1817.855306 | 0.4594 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 17.936074 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 29.475437 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 14.691829 | 29.787834 | 0.4932 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 16.721643 | 38.078027 | 0.4391 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.489300 | 6.414630 | 0.5440 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.572407 | 8.406452 | 0.6629 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 149.748851 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 216.064956 | 442.474632 | 0.4883 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 279.720194 | 627.660655 | 0.4457 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.259413 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 683.769977 | 1289.844521 | 0.5301 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 874.182905 | 1765.721784 | 0.4951 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 19.025198 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003466 | 0.006742 | 0.5141 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014617 | 0.028473 | 0.5134 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.428617 | 0.844901 | 0.5073 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.019025 | 0.037270 | 0.5105 | ok | zym-1t |
| det_z | `{"n":128}` | 23.471419 | 47.032317 | 0.4990 | ok | zym-1t |
| det_z | `{"n":16}` | 0.040435 | 0.080539 | 0.5021 | ok | zym-1t |
| det_z | `{"n":32}` | 0.448875 | 0.917156 | 0.4894 | ok | zym-1t |
| det_z | `{"n":48}` | 1.394013 | 2.762618 | 0.5046 | ok | zym-1t |
| det_z | `{"n":64}` | 2.387571 | 4.767146 | 0.5008 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002414 | 0.004999 | 0.4829 | ok | zym-1t |
| det_z | `{"n":96}` | 11.824678 | 25.082508 | 0.4714 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 93.516723 | 186.311236 | 0.5019 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.275542 | 0.544563 | 0.5060 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 2.001913 | 3.973360 | 0.5038 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 16.934040 | 26.891561 | 0.6297 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.036377 | 0.071202 | 0.5109 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002936 | 0.007795 | 0.3767 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.010720 | 0.018074 | 0.5931 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000872 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001232 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.168283 | 0.335775 | 0.5012 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.019176 | 0.038021 | 0.5044 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.809455 | 1.621326 | 0.4993 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.087132 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.452842 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.227724 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.544553 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.252439 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.289659 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.777376 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.063157 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.080249 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.879636 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.728315 | 1.954095 | 0.3727 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.127989 | 6.403404 | 0.3323 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.616397 | 13.142998 | 0.4273 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.214600 | 0.631084 | 0.3400 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.913469 | 3.652916 | 0.2501 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 11.186949 | 46.440665 | 0.2409 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 79.728994 | 344.937715 | 0.2311 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.013765 | 0.039443 | 0.3490 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.028243 | 0.092081 | 0.3067 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.018575 | 0.045334 | 0.4097 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.036428 | 0.104174 | 0.3497 | ok | zym-1t |
| inv_z | `{"n":16}` | 0.164816 | 0.325946 | 0.5057 | ok | zym-1t |
| inv_z | `{"n":32}` | 1.684995 | 3.564451 | 0.4727 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.143707 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005170 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023714 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.044152 | 0.064160 | 0.6882 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 27.090852 | 42.613456 | 0.6357 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 3.856292 | 7.102112 | 0.5430 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.046627 | 0.079358 | 0.5876 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 19.828203 | 34.750978 | 0.5706 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.277115 | 8.288901 | 0.5160 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.049442 | 3.731922 | 0.5492 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.141383 | 0.228695 | 0.6182 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.048670 | 0.098704 | 0.4931 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.114794 | 0.229477 | 0.5002 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.038732 | 0.072485 | 0.5343 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.660996 | 92.257919 | 0.4732 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.016754 | 10.260749 | 0.6838 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042669 | 0.083705 | 0.5098 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.791852 | 5.533524 | 0.5045 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.459676 | 2.568248 | 0.5684 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.007594 | 0.009628 | 0.7887 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 134.527498 | 243.379934 | 0.5527 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1074.371632 | 2118.835717 | 0.5071 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.746408 | 3.443345 | 0.5072 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 17.635453 | 33.312608 | 0.5294 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.029245 | 0.057036 | 0.5127 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.135542 | 6.214338 | 0.5046 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.262137 | 0.525287 | 0.4990 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 1.041998 | 2.052738 | 0.5076 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 1.799648 | 3.191856 | 0.5638 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.007784 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.038041 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 1.032861 | 1.984572 | 0.5204 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 12.605790 | 23.919042 | 0.5270 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022612 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001493 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010390 | 0.021960 | 0.4731 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 1.045575 | 1.975946 | 0.5292 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.028834 | 0.098122 | 0.2939 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.029675 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.018574 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.059421 | 0.162893 | 0.3648 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.093003 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.179694 | 0.362444 | 0.4958 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.065652 | 0.128740 | 0.5100 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.119633 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.040526 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001443 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001532 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001222 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.022853 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.345032 | 0.543812 | 0.6345 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.458784 | 2.637327 | 0.5531 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.020128 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.006392 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.014978 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.155008 | 0.239476 | 0.6473 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.122468 | 0.218958 | 0.5593 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.024916 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.018555 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.042469 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.055563 | 0.105427 | 0.5270 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.393362 | 0.796993 | 0.4936 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.739175 | 3.385137 | 0.5138 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005731 | 0.011372 | 0.5040 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.169786 | 0.321317 | 0.5284 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 2.183681 | 3.441862 | 0.6344 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 17.320158 | 33.137759 | 0.5227 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.008075 | 0.013895 | 0.5811 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.043842 | 0.060984 | 0.7189 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.013886 | 0.024496 | 0.5669 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 47.944773 | 87.436406 | 0.5483 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 497.314804 | 1077.107977 | 0.4617 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.011201 | 0.033903 | 0.3304 | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.387992 | 2.764093 | 0.5022 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.361022 | 4.462762 | 0.5290 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.180095 | 0.327769 | 0.5495 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.401556 | 0.668333 | 0.6008 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.433306 | 0.806249 | 0.5374 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.512583 | 0.918178 | 0.5583 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.643657 | 1.138748 | 0.5652 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002906 | 0.006371 | 0.4561 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.108461 | 0.140161 | 0.7738 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.017993 | 0.034725 | 0.5182 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.037640 | 0.072485 | 0.5193 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 3.946822 | 8.035828 | 0.4912 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.338088 | 0.674485 | 0.5013 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.227673 | 0.469013 | 0.4854 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019356 | 0.037830 | 0.5117 | ok | zym |
| det_z | `{"n":128}` | 6.828393 | 12.909911 | 0.5289 | ok | zym |
| det_z | `{"n":16}` | 0.039494 | 0.080771 | 0.4890 | ok | zym |
| det_z | `{"n":32}` | 0.166459 | 0.395978 | 0.4204 | ok | zym |
| det_z | `{"n":48}` | 0.378134 | 1.058394 | 0.3573 | ok | zym |
| det_z | `{"n":64}` | 2.397600 | 4.721993 | 0.5078 | ok | zym |
| det_z | `{"n":8}` | 0.002364 | 0.004598 | 0.5141 | ok | zym |
| det_z | `{"n":96}` | 1.605447 | 4.277518 | 0.3753 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002675 | 0.006783 | 0.3944 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009568 | 0.018133 | 0.5277 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.428356 | 0.641394 | 0.6679 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.712826 | 1.557399 | 0.4577 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.358186 | 3.138120 | 0.4328 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.110816 | 0.254063 | 0.4362 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.449407 | 1.307783 | 0.3436 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.841428 | 4.468215 | 0.4121 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.114703 | 0.223927 | 0.5122 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.047459 | 0.092873 | 0.5110 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.104084 | 0.303374 | 0.3431 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035897 | 0.071964 | 0.4988 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.593484 | 9.428766 | 0.4872 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.623239 | 10.459255 | 0.6332 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041918 | 0.082874 | 0.5058 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.323592 | 1.145953 | 0.2824 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.329343 | 1.947054 | 0.6827 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004038 | 0.007624 | 0.5296 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.150440 | 0.355972 | 0.4226 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.061795 | 0.123059 | 0.5022 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052939 | 0.108783 | 0.4866 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.394143 | 0.900385 | 0.4377 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.690325 | 4.347569 | 0.3888 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005310 | 0.010740 | 0.4944 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002755 | 0.006392 | 0.4310 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.072284 | 0.141354 | 0.5114 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017813 | 0.034724 | 0.5130 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000201 | 0.000411 | 0.4891 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.427755 | 0.851074 | 0.5026 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018865 | 0.037690 | 0.5005 | ok | zym-1t |
| det_z | `{"n":128}` | 23.554165 | 46.696379 | 0.5044 | ok | zym-1t |
| det_z | `{"n":16}` | 0.039413 | 0.078126 | 0.5045 | ok | zym-1t |
| det_z | `{"n":32}` | 0.451199 | 0.963082 | 0.4685 | ok | zym-1t |
| det_z | `{"n":48}` | 1.409922 | 3.032182 | 0.4650 | ok | zym-1t |
| det_z | `{"n":64}` | 2.409452 | 5.147477 | 0.4681 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002364 | 0.004538 | 0.5209 | ok | zym-1t |
| det_z | `{"n":96}` | 11.536771 | 22.708968 | 0.5080 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002645 | 0.005059 | 0.5228 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009628 | 0.018284 | 0.5266 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.712205 | 1.921145 | 0.3707 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.157424 | 5.192413 | 0.4155 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.672054 | 13.114877 | 0.4325 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.240026 | 0.631395 | 0.3802 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.396657 | 8.179803 | 0.5375 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.921965 | 5.625641 | 0.3416 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.112779 | 0.221412 | 0.5094 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.048180 | 0.091390 | 0.5272 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.106718 | 0.206805 | 0.5160 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.036408 | 0.073136 | 0.4978 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.585082 | 93.161041 | 0.4678 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 5.886470 | 19.116457 | 0.3079 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041878 | 0.082644 | 0.5067 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.788608 | 5.511476 | 0.5060 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.390015 | 2.504681 | 0.5550 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003877 | 0.007904 | 0.4905 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.153737 | 0.347988 | 0.4418 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.060383 | 0.123139 | 0.4904 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052287 | 0.105797 | 0.4942 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.392831 | 0.781734 | 0.5025 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.689573 | 3.416799 | 0.4945 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005350 | 0.010730 | 0.4986 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002705 | 0.006542 | 0.4135 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.071343 | 0.145180 | 0.4914 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.017572 | 0.034704 | 0.5063 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.94 | 128 | pass | path=benchmarks/compare/results-zv2/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_rules_leak | 10.69 | 64 | pass | path=benchmarks/compare/results-zv2/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.36 | none | info | path=benchmarks/compare/results-zv2/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.08 | none | info | path=benchmarks/compare/results-zv2/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 5.62 | none | info | path=benchmarks/compare/results-zv2/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 32.10 | 45 | pass | path=benchmarks/compare/results-zv2/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

## Leak audit

| op | managed | base_big_delta | base_node_delta | scratch_node_delta | scratch_ext_delta | rss_delta_kb | status | detail |
|---|---|---|---|---|---|---|---|---|
| factor_univariate_z | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_univariate_z | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| isolate_real_roots | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| resultant | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| resultant | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_univariate_z | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_univariate_z | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| isolate_real_roots | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| isolate_real_roots | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| resultant | false | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| resultant | true | 0 | 0 | 0 | 0 | 0 | pass | lib=zym-1t; case=audit_algebra_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 7467 | 0 | n/a | 64 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 88 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 999 | 0 | n/a | 12 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 96 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 28 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| solve_inequality | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| solve_inequality | true | 0 | 2404 | 0 | n/a | 20 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 7467 | 0 | n/a | 64 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 336 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 88 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 999 | 0 | n/a | 12 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| fu | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| fu | true | 0 | 7 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| fu | true | 0 | 9985 | 0 | n/a | 96 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| refine | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| refine | true | 0 | 2998 | 0 | n/a | 28 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| simplify | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| simplify | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| solve_inequality | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| solve_inequality | true | 0 | 2404 | 0 | n/a | 20 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |

## Health

| check | status | detail |
|---|---|---|
| baseline_p42 | pass | 9 baseline files present |
| case_coverage | pass | every Phase 4.2 full-suite case for zym/zym-1t is present |
| checksum_verification | pass | records=792 groups=171 mismatches=0 mismatch_keys=0 unverified=0 skipped=151 isolated_mismatches=0 |
| isolated_checksum_verification | pass | records=2060 groups=71 mismatches=0 unverified=0 skipped=87; last run per tag wins |
| drift_evidence | pass | rows=2 start=3.530407 end=3.621187 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=5; attempt_groups=412 measured_groups=325 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=146 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=60 managed=30 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=24 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=6 jsonl_files=6 rows=6 |
| memory_fateman_zp | pass | peaks=8.94 MB, 10.69 MB, 32.10 MB limit=45 MB |
| verification_md | pass | reported_records=792 reported_groups=171 reported_mismatches=0 reported_unverified=0 computed_records=792 computed_groups=171 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-zv2/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| zv2-bench-start | 3.530407 |
| zv2-bench-end | 3.621187 |

end/start = 1.0257 (start=zv2-bench-start, end=zv2-bench-end)

## Flags

| id | kind | detail |
|---|---|---|
| gate-regression-g07 | gate_regression | G07 fateman_z {"d":10,"in_terms":1001}: current ratio 1.0272 vs p42 0.7516 (p42 isolated zym + p42 full ref); >15% slower but still passing |

## Skipped checksum records

| case | params | lib | reason |
|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | symengine | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| bigint_gcd | `{"bits":1024}` | symengine | SymEngine Python bindings do not expose gcd |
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
| 2060 | 71 | 0 | 0 | 87 |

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
| numerical_roots | `{"p":0,"variant":"deg20"}` | numpy | maxres: 7.1304384619e-10 !~ 6.18874764768e-08 |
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
| `benchmarks/compare/results-zv2/*.jsonl` | found | 8 file(s): benchmarks/compare/results-zv2/flint.jsonl, benchmarks/compare/results-zv2/gmpy2.jsonl, benchmarks/compare/results-zv2/numpy.jsonl, benchmarks/compare/results-zv2/symbolica.jsonl, benchmarks/compare/results-zv2/symengine.jsonl, benchmarks/compare/results-zv2/sympy.jsonl, benchmarks/compare/results-zv2/zym-1t.jsonl, benchmarks/compare/results-zv2/zym.jsonl; records=792 |
| `benchmarks/compare/results-zv2-isolated/*.jsonl` | found | 805 file(s): benchmarks/compare/results-zv2-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-zv2-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-zv2-isolated/flint.bigint_mul.run3.jsonl, benchmarks/compare/results-zv2-isolated/flint.bigint_mul.run4.jsonl, benchmarks/compare/results-zv2-isolated/flint.bigint_mul.run5.jsonl, benchmarks/compare/results-zv2-isolated/flint.det_z.run1.jsonl, benchmarks/compare/results-zv2-isolated/flint.det_z.run2.jsonl, benchmarks/compare/results-zv2-isolated/flint.det_z.run3.jsonl ...; records=2060 |
| `benchmarks/compare/results-zv2/memory/*.jsonl` | found | 6 file(s): benchmarks/compare/results-zv2/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-zv2/memory/audit_rules_leak.jsonl, benchmarks/compare/results-zv2/memory/det_z.jsonl, benchmarks/compare/results-zv2/memory/factor_mpoly.jsonl, benchmarks/compare/results-zv2/memory/factor_z.jsonl, benchmarks/compare/results-zv2/memory/fateman_zp.jsonl; records=46 |
| `benchmarks/compare/results-zv2/memory/*.time` | found | 6 file(s): benchmarks/compare/results-zv2/memory/audit_algebra_leak.time, benchmarks/compare/results-zv2/memory/audit_rules_leak.time, benchmarks/compare/results-zv2/memory/det_z.time, benchmarks/compare/results-zv2/memory/factor_mpoly.time, benchmarks/compare/results-zv2/memory/factor_z.time, benchmarks/compare/results-zv2/memory/fateman_zp.time |
| `benchmarks/compare/results-zv2/drift.tsv` | found | file present |
| `benchmarks/compare/results-zv2/workspace.md` | found | file present |
| `benchmarks/compare/results-zv2/verification.md` | found | file present |
| `benchmarks/compare/results-zv2/kernel-hashes-before.txt` | found | file present |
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
