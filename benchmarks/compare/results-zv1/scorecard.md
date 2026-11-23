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
| max_regression_ratio | 1.0710 |
| drift_ratio_end_over_start | 0.7026 |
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
| version_source | benchmarks/compare/results-zv1/verification.md, benchmarks/compare/results-zv1/workspace.md |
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
| drift_rows | 3 |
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
| drift_start_ms | 5.251315 |
| drift_mid_ms | 4.582255 |
| drift_end_ms | 3.689393 |
| drift_ratio_end_over_start | 0.7026 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002304 | flint | 0.001483 | 1.5536 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.038852 | flint | 0.023885 | 1.6266 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.163755 | flint | 0.122128 | 1.3408 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.408520 | flint | 0.456810 | 0.8943 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005230 | flint | 0.004909 | 1.0654 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.148596 | flint | 0.112369 | 1.3224 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.365810 | flint | 0.422236 | 0.8664 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.061294 | symengine | 0.066263 | 0.9250 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.170988 | symengine | 0.173192 | 0.9873 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009478 | symbolica | 0.008516 | 1.1130 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002685 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.261647 | numpy | 2.597311 | 0.1007 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.239005 | numpy | 61.250300 | 0.0692 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.722595 | numpy | 2.597311 | 1.0482 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.094167 | symbolica | 4.916867 | 0.8327 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.016941 | flint | 0.014237 | 1.1899 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.068347 | flint | 0.082383 | 0.8296 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.232603 | flint | 0.184072 | 1.2637 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.520147 | 0.920456 | 0.5651 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.655700 | 1.198796 | 0.5470 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.739896 | 1.445184 | 0.5120 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 286.959953 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 328.994174 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 7.098256 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 278.827394 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 328.218451 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 7.196485 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 240.864788 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 15.487069 | 39.465728 | 0.3924 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 18.573409 | 44.349432 | 0.4188 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.915172 | 5.638337 | 0.5170 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 5.919612 | 6.555475 | 0.9030 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 181.364907 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 231.817886 | 413.239721 | 0.5610 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 320.344834 | 562.590981 | 0.5694 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 3.442253 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 738.634202 | 1293.111299 | 0.5712 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 978.499076 | 1777.623229 | 0.5505 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 22.292037 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 252.793795 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 15.801112 | 37.110669 | 0.4258 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 18.486806 | 52.926556 | 0.3493 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.102029 | 6.570371 | 0.4721 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 6.080782 | 9.085348 | 0.6693 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 183.212203 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 240.917962 | 424.929806 | 0.5670 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 334.740610 | 605.917504 | 0.5525 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.385256 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 729.982905 | 1306.972661 | 0.5585 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 993.469296 | 1755.652466 | 0.5659 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 19.005052 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000571 | 0.001122 | 0.5089 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003516 | 0.006823 | 0.5153 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.014537 | 0.028543 | 0.5093 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.249975 | 0.499057 | 0.5009 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019546 | 0.037850 | 0.5164 | ok | zym |
| det_z | `{"n":128}` | 7.924806 | 11.198666 | 0.7077 | ok | zym |
| det_z | `{"n":16}` | 0.040396 | 0.081111 | 0.4980 | ok | zym |
| det_z | `{"n":32}` | 0.227733 | 0.326055 | 0.6984 | ok | zym |
| det_z | `{"n":48}` | 0.470555 | 0.848336 | 0.5547 | ok | zym |
| det_z | `{"n":64}` | 2.732932 | 4.719003 | 0.5791 | ok | zym |
| det_z | `{"n":8}` | 0.002434 | 0.004609 | 0.5281 | ok | zym |
| det_z | `{"n":96}` | 2.279849 | 3.222826 | 0.7074 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 117.914244 | 195.527901 | 0.6031 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.281233 | 0.572102 | 0.4916 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 2.094646 | 3.937674 | 0.5320 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 14.885433 | 25.383420 | 0.5864 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.036548 | 0.070791 | 0.5163 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002815 | 0.008426 | 0.3341 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009357 | 0.017934 | 0.5217 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.002064 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.003346 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.168494 | 0.334842 | 0.5032 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.019156 | 0.038100 | 0.5028 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 1.220119 | 1.699225 | 0.7180 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.084788 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.452862 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.215651 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.553109 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.277636 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.227934 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.899022 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.171889 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.192508 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 1.549453 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.470294 | 0.600124 | 0.7837 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.931445 | 1.271281 | 0.7327 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.825144 | 2.676771 | 0.6818 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.210842 | 0.249183 | 0.8461 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.218516 | 2.809358 | 0.4337 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 5.695272 | 9.262320 | 0.6149 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 31.258662 | 47.243276 | 0.6617 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.021901 | 0.038982 | 0.5618 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.049702 | 0.090598 | 0.5486 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.023013 | 0.042329 | 0.5437 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.054792 | 0.104514 | 0.5243 | ok | zym |
| inv_z | `{"n":16}` | 0.174765 | 0.336395 | 0.5195 | ok | zym |
| inv_z | `{"n":32}` | 4.163733 | 6.002112 | 0.6937 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.143877 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005350 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.024235 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.037339 | 0.065752 | 0.5679 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 21.411057 | 34.599224 | 0.6188 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.424719 | 3.830954 | 0.6329 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.052117 | 0.093494 | 0.5574 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 15.973453 | 34.369525 | 0.4648 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.468842 | 1.115590 | 0.4203 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.283538 | 5.260148 | 0.4341 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.134450 | 0.287286 | 0.4680 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.079017 | 0.104825 | 0.7538 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.136434 | 0.257020 | 0.5308 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.038481 | 0.105617 | 0.3643 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.700544 | 8.526177 | 0.5513 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.361986 | 19.055201 | 0.3339 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.044843 | 0.082735 | 0.5420 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.383914 | 1.871550 | 0.2051 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.529896 | 2.685137 | 0.5698 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.005861 | 0.009938 | 0.5898 | ok | zym |
| mna_ladder | `{"nodes":100}` | 83.643702 | 146.461172 | 0.5711 | ok | zym |
| mna_ladder | `{"nodes":200}` | 629.916760 | 1130.571678 | 0.5572 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.782245 | 3.450757 | 0.5165 | ok | zym |
| mna_ladder | `{"nodes":50}` | 15.781127 | 32.900477 | 0.4797 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027751 | 0.057397 | 0.4835 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.153775 | 6.161814 | 0.5118 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.259523 | 0.515688 | 0.5033 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 1.042970 | 2.047147 | 0.5095 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 3.363394 | 5.932564 | 0.5669 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.007865 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.038242 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 1.015469 | 1.999198 | 0.5079 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 5.297840 | 10.596596 | 0.5000 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.208438 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.004619 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.010550 | 0.020258 | 0.5208 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 1.018634 | 1.997446 | 0.5100 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.029154 | 0.054431 | 0.5356 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.281894 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.082053 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.129310 | 0.297524 | 0.4346 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.099094 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.265413 | 0.623272 | 0.4258 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.073647 | 0.196036 | 0.3757 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.255485 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.075611 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001412 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001543 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001222 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.080820 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.350042 | 0.558491 | 0.6268 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.468271 | 2.660550 | 0.5519 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.022943 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.007604 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.015950 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.150690 | 0.246309 | 0.6118 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.151362 | 0.229529 | 0.6594 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.025157 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.030607 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.075680 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.057757 | 0.105296 | 0.5485 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.399202 | 0.796060 | 0.5015 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.879445 | 3.337829 | 0.5631 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.007313 | 0.011402 | 0.6414 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.194902 | 0.327890 | 0.5944 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 3.193389 | 6.506380 | 0.4908 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 8.833716 | 16.866780 | 0.5237 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.008866 | 0.016330 | 0.5429 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.057237 | 0.064530 | 0.8870 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.026590 | 0.024827 | 1.0710 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.914216 | 24.733583 | 0.6839 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 242.699366 | 375.526195 | 0.6463 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.017563 | 0.034203 | 0.5135 | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.471457 | 2.677692 | 0.5495 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.353858 | 4.300069 | 0.5474 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.174485 | 0.325036 | 0.5368 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.359759 | 0.665080 | 0.5409 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.452863 | 0.795995 | 0.5689 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.506332 | 0.833304 | 0.6076 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.603843 | 1.131569 | 0.5336 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.003216 | 0.006271 | 0.5128 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.069479 | 0.142244 | 0.4884 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017002 | 0.034704 | 0.4899 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.046206 | 0.072645 | 0.6361 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.074629 | 7.630679 | 0.5340 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.337408 | 0.672539 | 0.5017 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.530597 | 1.058870 | 0.5011 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.711554 | 1.133418 | 0.6278 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.730088 | 1.482498 | 0.4925 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 294.545298 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 333.075843 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 7.302603 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 285.642789 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 332.559971 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 8.516574 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 243.818120 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 17.077286 | 26.142860 | 0.6532 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 24.702141 | 35.889929 | 0.6883 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 3.033724 | 5.706500 | 0.5316 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 3.904122 | 6.543156 | 0.5967 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 166.476822 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 226.194627 | 417.217996 | 0.5421 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 313.329299 | 591.292750 | 0.5299 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 4.240117 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 736.867989 | 1340.621536 | 0.5496 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 952.295374 | 1817.855306 | 0.5239 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 18.113552 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 239.059518 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 16.413631 | 29.787834 | 0.5510 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 23.485155 | 38.078027 | 0.6168 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 4.249063 | 6.414630 | 0.6624 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.185697 | 8.406452 | 0.6169 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 180.223714 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 231.689818 | 442.474632 | 0.5236 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 301.801297 | 627.660655 | 0.4808 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 5.309235 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 734.096722 | 1289.844521 | 0.5691 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 989.555964 | 1765.721784 | 0.5604 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 20.001497 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000571 | 0.001122 | 0.5089 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003456 | 0.006742 | 0.5126 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014517 | 0.028473 | 0.5099 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.491995 | 0.844901 | 0.5823 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018995 | 0.037270 | 0.5097 | ok | zym-1t |
| det_z | `{"n":128}` | 23.817275 | 47.032317 | 0.5064 | ok | zym-1t |
| det_z | `{"n":16}` | 0.039904 | 0.080539 | 0.4955 | ok | zym-1t |
| det_z | `{"n":32}` | 0.485814 | 0.917156 | 0.5297 | ok | zym-1t |
| det_z | `{"n":48}` | 1.412477 | 2.762618 | 0.5113 | ok | zym-1t |
| det_z | `{"n":64}` | 2.372764 | 4.767146 | 0.4977 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002414 | 0.004999 | 0.4829 | ok | zym-1t |
| det_z | `{"n":96}` | 11.588075 | 25.082508 | 0.4620 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 92.924558 | 186.311236 | 0.4988 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.271525 | 0.544563 | 0.4986 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 2.015860 | 3.973360 | 0.5073 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 13.206988 | 26.891561 | 0.4911 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.036628 | 0.071202 | 0.5144 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002835 | 0.007795 | 0.3637 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009367 | 0.018074 | 0.5183 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.002144 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.003376 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.169785 | 0.335775 | 0.5057 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.019075 | 0.038021 | 0.5017 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.814986 | 1.621326 | 0.5027 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.092202 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.453393 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.227082 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.571524 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.232853 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.245147 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.869728 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.183511 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.181347 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 1.637586 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.968331 | 1.954095 | 0.4955 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.758482 | 6.403404 | 0.4308 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 6.598386 | 13.142998 | 0.5020 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.321678 | 0.631084 | 0.5097 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.889836 | 3.652916 | 0.5173 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 25.116242 | 46.440665 | 0.5408 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 165.677992 | 344.937715 | 0.4803 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.020227 | 0.039443 | 0.5128 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.048290 | 0.092081 | 0.5244 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.023103 | 0.045334 | 0.5096 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.052387 | 0.104174 | 0.5029 | ok | zym-1t |
| inv_z | `{"n":16}` | 0.177660 | 0.325946 | 0.5451 | ok | zym-1t |
| inv_z | `{"n":32}` | 1.676238 | 3.564451 | 0.4703 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.142285 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005230 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023864 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.033573 | 0.064160 | 0.5233 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 27.389317 | 42.613456 | 0.6427 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 4.156582 | 7.102112 | 0.5853 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.047338 | 0.079358 | 0.5965 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 20.201087 | 34.750978 | 0.5813 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.277516 | 8.288901 | 0.5161 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.846225 | 3.731922 | 0.7627 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.121075 | 0.228695 | 0.5294 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.048991 | 0.098704 | 0.4963 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.119282 | 0.229477 | 0.5198 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037730 | 0.072485 | 0.5205 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.855549 | 92.257919 | 0.4754 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.183264 | 10.260749 | 0.6026 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042238 | 0.083705 | 0.5046 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.774631 | 5.533524 | 0.5014 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.433758 | 2.568248 | 0.5583 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004920 | 0.009628 | 0.5110 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 128.303840 | 243.379934 | 0.5272 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1075.895249 | 2118.835717 | 0.5078 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.764652 | 3.443345 | 0.5125 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 18.378307 | 33.312608 | 0.5517 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.028212 | 0.057036 | 0.4946 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.121857 | 6.214338 | 0.5024 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.264913 | 0.525287 | 0.5043 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 1.108863 | 2.052738 | 0.5402 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 1.688221 | 3.191856 | 0.5289 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.007864 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.037870 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 1.058780 | 1.984572 | 0.5335 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 13.807194 | 23.919042 | 0.5772 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.219439 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.004539 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010810 | 0.021960 | 0.4923 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 1.042419 | 1.975946 | 0.5276 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.029395 | 0.098122 | 0.2996 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.290461 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.102621 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.072695 | 0.162893 | 0.4463 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.132557 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.189202 | 0.362444 | 0.5220 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.065231 | 0.128740 | 0.5067 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.270964 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.078456 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001423 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001493 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001202 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.094866 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.350893 | 0.543812 | 0.6452 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.472379 | 2.637327 | 0.5583 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.020087 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.005630 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.016891 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.182069 | 0.239476 | 0.7603 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.155520 | 0.218958 | 0.7103 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.018895 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.021620 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.036839 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052387 | 0.105427 | 0.4969 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.400044 | 0.796993 | 0.5019 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.708909 | 3.385137 | 0.5048 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005731 | 0.011372 | 0.5040 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.173272 | 0.321317 | 0.5393 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.526089 | 3.441862 | 0.4434 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 17.716074 | 33.137759 | 0.5346 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.013054 | 0.013895 | 0.9395 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.054842 | 0.060984 | 0.8993 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.018324 | 0.024496 | 0.7480 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 49.298014 | 87.436406 | 0.5638 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 541.810015 | 1077.107977 | 0.5030 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.031168 | 0.033903 | 0.9193 | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.356383 | 2.764093 | 0.4907 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.180366 | 4.462762 | 0.4886 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.173783 | 0.327769 | 0.5302 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.354099 | 0.668333 | 0.5298 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.417367 | 0.806249 | 0.5177 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.487968 | 0.918178 | 0.5315 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.587774 | 1.138748 | 0.5162 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.003296 | 0.006371 | 0.5173 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.073476 | 0.140161 | 0.5242 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.017262 | 0.034725 | 0.4971 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.036187 | 0.072485 | 0.4992 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.098285 | 8.035828 | 0.5100 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.337758 | 0.674485 | 0.5008 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.232603 | 0.469013 | 0.4959 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019075 | 0.037830 | 0.5042 | ok | zym |
| det_z | `{"n":128}` | 6.287371 | 12.909911 | 0.4870 | ok | zym |
| det_z | `{"n":16}` | 0.038852 | 0.080771 | 0.4810 | ok | zym |
| det_z | `{"n":32}` | 0.163755 | 0.395978 | 0.4135 | ok | zym |
| det_z | `{"n":48}` | 0.408520 | 1.058394 | 0.3860 | ok | zym |
| det_z | `{"n":64}` | 2.364688 | 4.721993 | 0.5008 | ok | zym |
| det_z | `{"n":8}` | 0.002304 | 0.004598 | 0.5011 | ok | zym |
| det_z | `{"n":96}` | 1.579077 | 4.277518 | 0.3692 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002745 | 0.006783 | 0.4047 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009478 | 0.018133 | 0.5227 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.365810 | 0.641394 | 0.5703 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.832298 | 1.557399 | 0.5344 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.568948 | 3.138120 | 0.5000 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.148596 | 0.254063 | 0.5849 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.450388 | 1.307783 | 0.3444 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.718767 | 4.468215 | 0.3847 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.109794 | 0.223927 | 0.4903 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.046647 | 0.092873 | 0.5023 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.107390 | 0.303374 | 0.3540 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.036207 | 0.071964 | 0.5031 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.239005 | 9.428766 | 0.4496 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.839665 | 10.459255 | 0.6539 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041637 | 0.082874 | 0.5024 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.261647 | 1.145953 | 0.2283 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.379225 | 1.947054 | 0.7084 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004117 | 0.007624 | 0.5400 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.170988 | 0.355972 | 0.4803 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.061294 | 0.123059 | 0.4981 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.053219 | 0.108783 | 0.4892 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.388323 | 0.900385 | 0.4313 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.658966 | 4.347569 | 0.3816 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005230 | 0.010740 | 0.4870 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.003196 | 0.006392 | 0.5000 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.068347 | 0.141354 | 0.4835 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016941 | 0.034724 | 0.4879 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.426954 | 0.851074 | 0.5017 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018885 | 0.037690 | 0.5011 | ok | zym-1t |
| det_z | `{"n":128}` | 22.796150 | 46.696379 | 0.4882 | ok | zym-1t |
| det_z | `{"n":16}` | 0.038502 | 0.078126 | 0.4928 | ok | zym-1t |
| det_z | `{"n":32}` | 0.444857 | 0.963082 | 0.4619 | ok | zym-1t |
| det_z | `{"n":48}` | 1.335945 | 3.032182 | 0.4406 | ok | zym-1t |
| det_z | `{"n":64}` | 2.274761 | 5.147477 | 0.4419 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002314 | 0.004538 | 0.5099 | ok | zym-1t |
| det_z | `{"n":96}` | 11.380274 | 22.708968 | 0.5011 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002685 | 0.005059 | 0.5307 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009267 | 0.018284 | 0.5068 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.950307 | 1.921145 | 0.4947 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.693090 | 5.192413 | 0.5187 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 6.468942 | 13.114877 | 0.4933 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.341396 | 0.631395 | 0.5407 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.094167 | 8.179803 | 0.5005 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.443446 | 5.625641 | 0.2566 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.113180 | 0.221412 | 0.5112 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.046276 | 0.091390 | 0.5064 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.104525 | 0.206805 | 0.5054 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.036188 | 0.073136 | 0.4948 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 42.199200 | 93.161041 | 0.4530 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.379606 | 19.116457 | 0.3337 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041677 | 0.082644 | 0.5043 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.722595 | 5.511476 | 0.4940 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.441702 | 2.504681 | 0.5756 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003998 | 0.007904 | 0.5058 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.172251 | 0.347988 | 0.4950 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.061053 | 0.123139 | 0.4958 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.051787 | 0.105797 | 0.4895 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.384174 | 0.781734 | 0.4914 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.706915 | 3.416799 | 0.4996 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005280 | 0.010730 | 0.4921 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.003206 | 0.006542 | 0.4901 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.068217 | 0.145180 | 0.4699 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016851 | 0.034704 | 0.4856 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.59 | 128 | pass | path=benchmarks/compare/results-zv1/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_rules_leak | 12.29 | 64 | pass | path=benchmarks/compare/results-zv1/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.58 | none | info | path=benchmarks/compare/results-zv1/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.44 | none | info | path=benchmarks/compare/results-zv1/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 5.88 | none | info | path=benchmarks/compare/results-zv1/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 35.48 | 45 | pass | path=benchmarks/compare/results-zv1/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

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
| apart | true | 0 | 7467 | 0 | n/a | 88 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| drift_evidence | pass | rows=3 start=5.251315 end=3.689393 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=5; attempt_groups=412 measured_groups=325 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=136 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=60 managed=30 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=24 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=6 jsonl_files=6 rows=6 |
| memory_fateman_zp | pass | peaks=8.59 MB, 12.29 MB, 35.48 MB limit=45 MB |
| verification_md | pass | reported_records=792 reported_groups=171 reported_mismatches=0 reported_unverified=0 computed_records=792 computed_groups=171 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-zv1/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| start | 5.251315 |
| mid | 4.582255 |
| end | 3.689393 |

end/start = 0.7026 (start=start, end=end)

## Flags

| id | kind | detail |
|---|---|---|
| gate-regression-g06 | gate_regression | G06 fateman_z {"d":8,"in_terms":495}: current ratio 1.3224 vs p42 1.1334 (p42 isolated zym + p42 full ref); >15% slower but still passing |
| gate-regression-g07 | gate_regression | G07 fateman_z {"d":10,"in_terms":1001}: current ratio 0.8664 vs p42 0.7516 (p42 isolated zym + p42 full ref); >15% slower but still passing |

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
| `benchmarks/compare/results-zv1/*.jsonl` | found | 8 file(s): benchmarks/compare/results-zv1/flint.jsonl, benchmarks/compare/results-zv1/gmpy2.jsonl, benchmarks/compare/results-zv1/numpy.jsonl, benchmarks/compare/results-zv1/symbolica.jsonl, benchmarks/compare/results-zv1/symengine.jsonl, benchmarks/compare/results-zv1/sympy.jsonl, benchmarks/compare/results-zv1/zym-1t.jsonl, benchmarks/compare/results-zv1/zym.jsonl; records=792 |
| `benchmarks/compare/results-zv1-isolated/*.jsonl` | found | 805 file(s): benchmarks/compare/results-zv1-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-zv1-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-zv1-isolated/flint.bigint_mul.run3.jsonl, benchmarks/compare/results-zv1-isolated/flint.bigint_mul.run4.jsonl, benchmarks/compare/results-zv1-isolated/flint.bigint_mul.run5.jsonl, benchmarks/compare/results-zv1-isolated/flint.det_z.run1.jsonl, benchmarks/compare/results-zv1-isolated/flint.det_z.run2.jsonl, benchmarks/compare/results-zv1-isolated/flint.det_z.run3.jsonl ...; records=2060 |
| `benchmarks/compare/results-zv1/memory/*.jsonl` | found | 6 file(s): benchmarks/compare/results-zv1/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-zv1/memory/audit_rules_leak.jsonl, benchmarks/compare/results-zv1/memory/det_z.jsonl, benchmarks/compare/results-zv1/memory/factor_mpoly.jsonl, benchmarks/compare/results-zv1/memory/factor_z.jsonl, benchmarks/compare/results-zv1/memory/fateman_zp.jsonl; records=46 |
| `benchmarks/compare/results-zv1/memory/*.time` | found | 6 file(s): benchmarks/compare/results-zv1/memory/audit_algebra_leak.time, benchmarks/compare/results-zv1/memory/audit_rules_leak.time, benchmarks/compare/results-zv1/memory/det_z.time, benchmarks/compare/results-zv1/memory/factor_mpoly.time, benchmarks/compare/results-zv1/memory/factor_z.time, benchmarks/compare/results-zv1/memory/fateman_zp.time |
| `benchmarks/compare/results-zv1/drift.tsv` | found | file present |
| `benchmarks/compare/results-zv1/workspace.md` | found | file present |
| `benchmarks/compare/results-zv1/verification.md` | found | file present |
| `benchmarks/compare/results-zv1/kernel-hashes-before.txt` | found | file present |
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
