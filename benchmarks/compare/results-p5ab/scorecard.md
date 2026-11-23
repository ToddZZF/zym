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
| cases_flagged | 2 |
| max_regression_ratio | 1.3168 |
| drift_ratio_end_over_start | 1.1792 |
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
| version_source | benchmarks/compare/results-p5ab/verification.md, benchmarks/compare/results-p5ab/workspace.md |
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
| drift_rows | 4 |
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
| kernel_files_checked | 136 |
| kernel_edits | 0 |
| logical_cores | 16 |
| threads_zym | host default (count not recorded) |
| threads_zym-1t | 1 (tag contract: RAYON_NUM_THREADS=1) |
| threads_source | tag contract only |
| drift_start_ms | 2.944538 |
| drift_mid_ms | 2.983300 |
| drift_end_ms | 3.472220 |
| drift_ratio_end_over_start | 1.1792 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002885 | flint | 0.001844 | 1.5645 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.047801 | flint | 0.029667 | 1.6113 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.208079 | flint | 0.149617 | 1.3907 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.504408 | flint | 0.554515 | 0.9096 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.006483 | flint | 0.006102 | 1.0624 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.180727 | flint | 0.139208 | 1.2983 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.477378 | flint | 0.502336 | 0.9503 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.075573 | symengine | 0.081224 | 0.9304 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.212963 | symengine | 0.211783 | 1.0056 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.011511 | symbolica | 0.010971 | 1.0492 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.003366 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.394230 | numpy | 3.246078 | 0.1214 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 5.433029 | numpy | 75.950024 | 0.0715 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 3.384762 | numpy | 3.246078 | 1.0427 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 5.231947 | symbolica | 5.133200 | 1.0192 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.021461 | flint | 0.017684 | 1.2136 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.087747 | flint | 0.101553 | 0.8641 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.250767 | flint | 0.226922 | 1.1051 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.491875 | 0.920456 | 0.5344 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000040 | 0.000060 | 0.6667 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.662031 | 1.198796 | 0.5522 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.839883 | 1.445184 | 0.5812 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 284.692138 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 339.991985 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 6.937713 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 284.324655 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 336.549412 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 7.434749 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 197.030666 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 13.762359 | 39.465728 | 0.3487 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 19.186239 | 44.349432 | 0.4326 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 3.026690 | 5.638337 | 0.5368 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.627898 | 6.555475 | 0.7060 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 169.169753 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 251.919266 | 413.239721 | 0.6096 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 341.700552 | 562.590981 | 0.6074 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 3.298777 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 739.203727 | 1293.111299 | 0.5716 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 916.858118 | 1777.623229 | 0.5158 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 15.263170 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 204.587873 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 14.501175 | 37.110669 | 0.3908 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 18.987499 | 52.926556 | 0.3588 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.322281 | 6.570371 | 0.5056 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.399653 | 9.085348 | 0.5943 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 156.692508 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 244.829218 | 424.929806 | 0.5762 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 343.105374 | 605.917504 | 0.5663 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.861995 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 769.835756 | 1306.972661 | 0.5890 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 1022.766805 | 1755.652466 | 0.5826 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 16.551357 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003526 | 0.006823 | 0.5168 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.014627 | 0.028543 | 0.5125 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.260855 | 0.499057 | 0.5227 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019887 | 0.037850 | 0.5254 | ok | zym |
| det_z | `{"n":128}` | 7.462490 | 11.198666 | 0.6664 | ok | zym |
| det_z | `{"n":16}` | 0.041707 | 0.081111 | 0.5142 | ok | zym |
| det_z | `{"n":32}` | 0.216262 | 0.326055 | 0.6633 | ok | zym |
| det_z | `{"n":48}` | 0.366172 | 0.848336 | 0.4316 | ok | zym |
| det_z | `{"n":64}` | 2.422807 | 4.719003 | 0.5134 | ok | zym |
| det_z | `{"n":8}` | 0.002545 | 0.004609 | 0.5522 | ok | zym |
| det_z | `{"n":96}` | 1.901328 | 3.222826 | 0.5900 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 97.474319 | 195.527901 | 0.4985 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.299087 | 0.572102 | 0.5228 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 2.056755 | 3.937674 | 0.5223 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 13.083037 | 25.383420 | 0.5154 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.037390 | 0.070791 | 0.5282 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.003226 | 0.008426 | 0.3829 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009918 | 0.017934 | 0.5530 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.002414 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.003346 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.170567 | 0.334842 | 0.5094 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.019296 | 0.038100 | 0.5065 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.837758 | 1.699225 | 0.4930 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.087704 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.466888 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.230489 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.549582 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.333060 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.268519 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 1.014908 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.186496 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.181337 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 1.584888 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.313804 | 0.600124 | 0.5229 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.751638 | 1.271281 | 0.5912 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.526739 | 2.676771 | 0.5704 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.122388 | 0.249183 | 0.4912 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.255466 | 2.809358 | 0.4469 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 4.727124 | 9.262320 | 0.5104 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 25.347382 | 47.243276 | 0.5365 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.020558 | 0.038982 | 0.5274 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.050214 | 0.090598 | 0.5543 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.023234 | 0.042329 | 0.5489 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.060031 | 0.104514 | 0.5744 | ok | zym |
| inv_z | `{"n":16}` | 0.169495 | 0.336395 | 0.5039 | ok | zym |
| inv_z | `{"n":32}` | 2.635573 | 6.002112 | 0.4391 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.152233 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.006011 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.027130 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.036608 | 0.065752 | 0.5568 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 24.004581 | 34.599224 | 0.6938 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 1.977920 | 3.830954 | 0.5163 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.055834 | 0.093494 | 0.5972 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 18.056718 | 34.369525 | 0.5254 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.467199 | 1.115590 | 0.4188 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.486967 | 5.260148 | 0.4728 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.132957 | 0.287286 | 0.4628 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.048571 | 0.104825 | 0.4634 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.123600 | 0.257020 | 0.4809 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.038722 | 0.105617 | 0.3666 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 5.326418 | 8.526177 | 0.6247 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.840485 | 19.055201 | 0.3590 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.043250 | 0.082735 | 0.5228 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.290169 | 1.871550 | 0.1550 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.048201 | 2.685137 | 0.7628 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.005721 | 0.009938 | 0.5757 | ok | zym |
| mna_ladder | `{"nodes":100}` | 81.458285 | 146.461172 | 0.5562 | ok | zym |
| mna_ladder | `{"nodes":200}` | 638.985288 | 1130.571678 | 0.5652 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.768700 | 3.450757 | 0.5126 | ok | zym |
| mna_ladder | `{"nodes":50}` | 15.739048 | 32.900477 | 0.4784 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.028092 | 0.057397 | 0.4894 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.109683 | 6.161814 | 0.5047 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.259232 | 0.515688 | 0.5027 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 1.053100 | 2.047147 | 0.5144 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 2.383874 | 5.932564 | 0.4018 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.007965 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.038622 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 1.023594 | 1.999198 | 0.5120 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 4.294790 | 10.596596 | 0.4053 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.258812 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.004728 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.011551 | 0.020258 | 0.5702 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 1.025056 | 1.997446 | 0.5132 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.028603 | 0.054431 | 0.5255 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.268510 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.078486 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.100918 | 0.297524 | 0.3392 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.098804 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.317961 | 0.623272 | 0.5101 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.072986 | 0.196036 | 0.3723 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.264082 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.077103 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001493 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001593 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001282 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.081061 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.356844 | 0.558491 | 0.6389 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.507825 | 2.660550 | 0.5667 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.022021 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.005840 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.015038 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.181668 | 0.246309 | 0.7376 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.125794 | 0.229529 | 0.5481 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.018745 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.025728 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.039514 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052668 | 0.105296 | 0.5002 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.402078 | 0.796060 | 0.5051 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.751869 | 3.337829 | 0.5249 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005860 | 0.011402 | 0.5139 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.173863 | 0.327890 | 0.5302 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 3.255294 | 6.506380 | 0.5003 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 4.029645 | 16.866780 | 0.2389 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.006753 | 0.016330 | 0.4135 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.032400 | 0.064530 | 0.5021 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.014888 | 0.024827 | 0.5997 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.507507 | 24.733583 | 0.6674 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 211.014053 | 375.526195 | 0.5619 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.017543 | 0.034203 | 0.5129 | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.471717 | 2.677692 | 0.5496 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.632367 | 4.300069 | 0.6122 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.172921 | 0.325036 | 0.5320 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.368075 | 0.665080 | 0.5534 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.448033 | 0.795995 | 0.5629 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.566003 | 0.833304 | 0.6792 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.699812 | 1.131569 | 0.6184 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.003236 | 0.006271 | 0.5160 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.070180 | 0.142244 | 0.4934 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017283 | 0.034704 | 0.4980 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.036468 | 0.072645 | 0.5020 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.068668 | 7.630679 | 0.5332 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.341525 | 0.672539 | 0.5078 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.483820 | 1.058870 | 0.4569 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.662632 | 1.133418 | 0.5846 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.737181 | 1.482498 | 0.4973 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 287.278028 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 333.231591 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 6.797353 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 286.379717 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 338.959774 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 7.169729 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 216.048442 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 14.014149 | 26.142860 | 0.5361 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 23.443046 | 35.889929 | 0.6532 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.958825 | 5.706500 | 0.5185 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 5.006572 | 6.543156 | 0.7652 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 171.267113 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 219.005231 | 417.217996 | 0.5249 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 314.031074 | 591.292750 | 0.5311 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 4.338521 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 706.976599 | 1340.621536 | 0.5273 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 945.564458 | 1817.855306 | 0.5202 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 17.699002 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 220.766087 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 14.978040 | 29.787834 | 0.5028 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 20.876523 | 38.078027 | 0.5483 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.300530 | 6.414630 | 0.5145 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 8.306692 | 8.406452 | 0.9881 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 175.234560 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 226.798959 | 442.474632 | 0.5126 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 313.008991 | 627.660655 | 0.4987 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.743534 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 702.981509 | 1289.844521 | 0.5450 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 928.006227 | 1765.721784 | 0.5256 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 18.060375 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003486 | 0.006742 | 0.5171 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014597 | 0.028473 | 0.5127 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.438035 | 0.844901 | 0.5184 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.019376 | 0.037270 | 0.5199 | ok | zym-1t |
| det_z | `{"n":128}` | 22.032463 | 47.032317 | 0.4685 | ok | zym-1t |
| det_z | `{"n":16}` | 0.040705 | 0.080539 | 0.5054 | ok | zym-1t |
| det_z | `{"n":32}` | 0.479642 | 0.917156 | 0.5230 | ok | zym-1t |
| det_z | `{"n":48}` | 1.427786 | 2.762618 | 0.5168 | ok | zym-1t |
| det_z | `{"n":64}` | 2.417477 | 4.767146 | 0.5071 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002424 | 0.004999 | 0.4849 | ok | zym-1t |
| det_z | `{"n":96}` | 11.643359 | 25.082508 | 0.4642 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 93.649854 | 186.311236 | 0.5027 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.270824 | 0.544563 | 0.4973 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 2.023554 | 3.973360 | 0.5093 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 12.879659 | 26.891561 | 0.4789 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.036858 | 0.071202 | 0.5177 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002705 | 0.007795 | 0.3470 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009588 | 0.018074 | 0.5305 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.002134 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.003367 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.171760 | 0.335775 | 0.5115 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.019265 | 0.038021 | 0.5067 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.909272 | 1.621326 | 0.5608 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.089286 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.447713 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.230780 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.541788 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.545715 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.242491 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.923879 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.168944 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.176058 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 1.548982 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.961619 | 1.954095 | 0.4921 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.843911 | 6.403404 | 0.4441 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 6.679515 | 13.142998 | 0.5082 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.328922 | 0.631084 | 0.5212 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.894395 | 3.652916 | 0.5186 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 24.052662 | 46.440665 | 0.5179 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 170.562753 | 344.937715 | 0.4945 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.020238 | 0.039443 | 0.5131 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.048400 | 0.092081 | 0.5256 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.023574 | 0.045334 | 0.5200 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.055142 | 0.104174 | 0.5293 | ok | zym-1t |
| inv_z | `{"n":16}` | 0.169685 | 0.325946 | 0.5206 | ok | zym-1t |
| inv_z | `{"n":32}` | 1.513997 | 3.564451 | 0.4247 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.153496 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005120 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023634 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.037990 | 0.064160 | 0.5921 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 26.091444 | 42.613456 | 0.6123 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 3.585851 | 7.102112 | 0.5049 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.044393 | 0.079358 | 0.5594 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 18.083288 | 34.750978 | 0.5204 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.211896 | 8.288901 | 0.5081 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.184724 | 3.731922 | 0.5854 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.127377 | 0.228695 | 0.5570 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.129972 | 0.098704 | 1.3168 | flag | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.132115 | 0.229477 | 0.5757 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037350 | 0.072485 | 0.5153 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 46.072080 | 92.257919 | 0.4994 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.530186 | 10.260749 | 0.7339 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.043050 | 0.083705 | 0.5143 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.804006 | 5.533524 | 0.5067 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.159257 | 2.568248 | 0.8408 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.005971 | 0.009628 | 0.6202 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 131.904962 | 243.379934 | 0.5420 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1111.588856 | 2118.835717 | 0.5246 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.767719 | 3.443345 | 0.5134 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 18.273021 | 33.312608 | 0.5485 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.028423 | 0.057036 | 0.4983 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.161742 | 6.214338 | 0.5088 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.266365 | 0.525287 | 0.5071 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 1.037630 | 2.052738 | 0.5055 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 1.838370 | 3.191856 | 0.5760 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.007865 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.038201 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 1.021650 | 1.984572 | 0.5148 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 12.950551 | 23.919042 | 0.5414 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.223957 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.004499 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.011171 | 0.021960 | 0.5087 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 1.019827 | 1.975946 | 0.5161 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.028473 | 0.098122 | 0.2902 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.233845 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.068517 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.079698 | 0.162893 | 0.4893 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.095889 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.202947 | 0.362444 | 0.5599 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.068337 | 0.128740 | 0.5308 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.256146 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.064139 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001532 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.002184 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001253 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.082012 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.358837 | 0.543812 | 0.6599 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.525097 | 2.637327 | 0.5783 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.019376 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.004919 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.014267 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.147104 | 0.239476 | 0.6143 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.127097 | 0.218958 | 0.5805 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.017542 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.022411 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.038772 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.056165 | 0.105427 | 0.5327 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.400996 | 0.796993 | 0.5031 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.767749 | 3.385137 | 0.5222 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005660 | 0.011372 | 0.4977 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.168623 | 0.321317 | 0.5248 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.563890 | 3.441862 | 0.4544 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 16.737505 | 33.137759 | 0.5051 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.008436 | 0.013895 | 0.6071 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.036688 | 0.060984 | 0.6016 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.013546 | 0.024496 | 0.5530 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 51.940635 | 87.436406 | 0.5940 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 593.907643 | 1077.107977 | 0.5514 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.018384 | 0.033903 | 0.5423 | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.421764 | 2.764093 | 0.5144 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.502535 | 4.462762 | 0.5608 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.169225 | 0.327769 | 0.5163 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.356864 | 0.668333 | 0.5340 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.431643 | 0.806249 | 0.5354 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.557267 | 0.918178 | 0.6069 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.618701 | 1.138748 | 0.5433 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.003266 | 0.006371 | 0.5126 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.069930 | 0.140161 | 0.4989 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.017232 | 0.034725 | 0.4962 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.036097 | 0.072485 | 0.4980 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.012364 | 8.035828 | 0.4993 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.341265 | 0.674485 | 0.5060 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000250 | 0.000410 | 0.6098 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.250767 | 0.469013 | 0.5347 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.023244 | 0.037830 | 0.6144 | ok | zym |
| det_z | `{"n":128}` | 7.888728 | 12.909911 | 0.6111 | ok | zym |
| det_z | `{"n":16}` | 0.047801 | 0.080771 | 0.5918 | ok | zym |
| det_z | `{"n":32}` | 0.208079 | 0.395978 | 0.5255 | ok | zym |
| det_z | `{"n":48}` | 0.504408 | 1.058394 | 0.4766 | ok | zym |
| det_z | `{"n":64}` | 2.920557 | 4.721993 | 0.6185 | ok | zym |
| det_z | `{"n":8}` | 0.002885 | 0.004598 | 0.6274 | ok | zym |
| det_z | `{"n":96}` | 2.160749 | 4.277518 | 0.5051 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.003376 | 0.006783 | 0.4977 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.011511 | 0.018133 | 0.6348 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.477378 | 0.641394 | 0.7443 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 1.052902 | 1.557399 | 0.6761 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.835023 | 3.138120 | 0.5848 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.180727 | 0.254063 | 0.7113 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.536161 | 1.307783 | 0.4100 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 3.032652 | 4.468215 | 0.6787 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.136300 | 0.223927 | 0.6087 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.058000 | 0.092873 | 0.6245 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.127683 | 0.303374 | 0.4209 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.043663 | 0.071964 | 0.6067 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 5.433029 | 9.428766 | 0.5762 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 9.055130 | 10.459255 | 0.8658 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.051218 | 0.082874 | 0.6180 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.394230 | 1.145953 | 0.3440 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.403854 | 1.947054 | 1.2346 | flag | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004869 | 0.007624 | 0.6386 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.212963 | 0.355972 | 0.5983 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.075573 | 0.123059 | 0.6141 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.065275 | 0.108783 | 0.6000 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.481675 | 0.900385 | 0.5350 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 2.067200 | 4.347569 | 0.4755 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.006483 | 0.010740 | 0.6036 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.003907 | 0.006392 | 0.6112 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.087747 | 0.141354 | 0.6208 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.021461 | 0.034724 | 0.6180 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000250 | 0.000411 | 0.6083 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.522765 | 0.851074 | 0.6142 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.023214 | 0.037690 | 0.6159 | ok | zym-1t |
| det_z | `{"n":128}` | 28.455774 | 46.696379 | 0.6094 | ok | zym-1t |
| det_z | `{"n":16}` | 0.047852 | 0.078126 | 0.6125 | ok | zym-1t |
| det_z | `{"n":32}` | 0.549375 | 0.963082 | 0.5704 | ok | zym-1t |
| det_z | `{"n":48}` | 1.683212 | 3.032182 | 0.5551 | ok | zym-1t |
| det_z | `{"n":64}` | 2.884919 | 5.147477 | 0.5605 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002876 | 0.004538 | 0.6338 | ok | zym-1t |
| det_z | `{"n":96}` | 13.960138 | 22.708968 | 0.6147 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.003366 | 0.005059 | 0.6653 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.011461 | 0.018284 | 0.6268 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 1.150309 | 1.921145 | 0.5988 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 3.267117 | 5.192413 | 0.6292 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 7.944365 | 13.114877 | 0.6058 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.424696 | 0.631395 | 0.6726 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 5.231947 | 8.179803 | 0.6396 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.646887 | 5.625641 | 0.4705 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.141189 | 0.221412 | 0.6377 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.058591 | 0.091390 | 0.6411 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.129957 | 0.206805 | 0.6284 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.044104 | 0.073136 | 0.6030 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 54.193157 | 93.161041 | 0.5817 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 8.238280 | 19.116457 | 0.4310 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.051288 | 0.082644 | 0.6206 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 3.384762 | 5.511476 | 0.6141 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.817580 | 2.504681 | 0.7257 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004909 | 0.007904 | 0.6211 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.213023 | 0.347988 | 0.6122 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.075543 | 0.123139 | 0.6135 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.065015 | 0.105797 | 0.6145 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.482777 | 0.781734 | 0.6176 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 2.059145 | 3.416799 | 0.6027 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.006472 | 0.010730 | 0.6032 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.003898 | 0.006542 | 0.5958 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.087848 | 0.145180 | 0.6051 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.021531 | 0.034704 | 0.6204 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.65 | 128 | pass | path=benchmarks/compare/results-p5ab/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_rules_leak | 12.36 | 64 | pass | path=benchmarks/compare/results-p5ab/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.25 | none | info | path=benchmarks/compare/results-p5ab/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.66 | none | info | path=benchmarks/compare/results-p5ab/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 6.04 | none | info | path=benchmarks/compare/results-p5ab/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 35.23 | 45 | pass | path=benchmarks/compare/results-p5ab/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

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
| apart | true | 0 | 7467 | 0 | n/a | 124 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| apart | true | 0 | 7467 | 0 | n/a | 80 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| drift_evidence | pass | rows=4 start=2.944538 end=3.472220 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=5; attempt_groups=412 measured_groups=325 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=136 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=60 managed=30 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=24 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=6 jsonl_files=6 rows=6 |
| memory_fateman_zp | pass | peaks=8.65 MB, 12.36 MB, 35.23 MB limit=45 MB |
| verification_md | pass | reported_records=792 reported_groups=171 reported_mismatches=0 reported_unverified=0 computed_records=792 computed_groups=171 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-p5ab/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| probe | 2.959606 |
| start | 2.944538 |
| mid | 2.983300 |
| end | 3.472220 |

end/start = 1.1792 (start=start, end=end)

## Flags

| id | kind | detail |
|---|---|---|
| gate-regression-g07 | gate_regression | G07 fateman_z {"d":10,"in_terms":1001}: current ratio 0.9503 vs p42 0.7516 (p42 isolated zym + p42 full ref); >15% slower but still passing |
| case-regression-jit-eval-large-dag-phase-compile-variant-nocpe-zym-1t | case_regression | full-suite zym-1t jit_eval_large_dag {"phase":"compile","variant":"nocpe"}: current=0.129972 ms baseline=0.098704 ms ratio=1.3168 > 1.15 |
| mcase-regression-jit-eval-medium-n-pts-65536-phase-eval-tier-gpu-f32-zym | case_regression | isolated zym jit_eval_medium {"n_pts":65536,"phase":"eval","tier":"gpu-f32"}: current=2.403854 ms (best of 5) baseline=1.947054 ms ratio=1.2346 > 1.15 |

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
| `benchmarks/compare/results-p5ab/*.jsonl` | found | 8 file(s): benchmarks/compare/results-p5ab/flint.jsonl, benchmarks/compare/results-p5ab/gmpy2.jsonl, benchmarks/compare/results-p5ab/numpy.jsonl, benchmarks/compare/results-p5ab/symbolica.jsonl, benchmarks/compare/results-p5ab/symengine.jsonl, benchmarks/compare/results-p5ab/sympy.jsonl, benchmarks/compare/results-p5ab/zym-1t.jsonl, benchmarks/compare/results-p5ab/zym.jsonl; records=792 |
| `benchmarks/compare/results-p5ab-isolated/*.jsonl` | found | 805 file(s): benchmarks/compare/results-p5ab-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-p5ab-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-p5ab-isolated/flint.bigint_mul.run3.jsonl, benchmarks/compare/results-p5ab-isolated/flint.bigint_mul.run4.jsonl, benchmarks/compare/results-p5ab-isolated/flint.bigint_mul.run5.jsonl, benchmarks/compare/results-p5ab-isolated/flint.det_z.run1.jsonl, benchmarks/compare/results-p5ab-isolated/flint.det_z.run2.jsonl, benchmarks/compare/results-p5ab-isolated/flint.det_z.run3.jsonl ...; records=2060 |
| `benchmarks/compare/results-p5ab/memory/*.jsonl` | found | 6 file(s): benchmarks/compare/results-p5ab/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-p5ab/memory/audit_rules_leak.jsonl, benchmarks/compare/results-p5ab/memory/det_z.jsonl, benchmarks/compare/results-p5ab/memory/factor_mpoly.jsonl, benchmarks/compare/results-p5ab/memory/factor_z.jsonl, benchmarks/compare/results-p5ab/memory/fateman_zp.jsonl; records=46 |
| `benchmarks/compare/results-p5ab/memory/*.time` | found | 6 file(s): benchmarks/compare/results-p5ab/memory/audit_algebra_leak.time, benchmarks/compare/results-p5ab/memory/audit_rules_leak.time, benchmarks/compare/results-p5ab/memory/det_z.time, benchmarks/compare/results-p5ab/memory/factor_mpoly.time, benchmarks/compare/results-p5ab/memory/factor_z.time, benchmarks/compare/results-p5ab/memory/fateman_zp.time |
| `benchmarks/compare/results-p5ab/drift.tsv` | found | file present |
| `benchmarks/compare/results-p5ab/workspace.md` | found | file present |
| `benchmarks/compare/results-p5ab/verification.md` | found | file present |
| `benchmarks/compare/results-p5ab/kernel-hashes-before.txt` | found | file present |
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
