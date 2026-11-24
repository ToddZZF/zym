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
| max_regression_ratio | 0.8333 |
| drift_ratio_end_over_start | 1.0136 |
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
| version_source | benchmarks/compare/results-zv4/verification.md, benchmarks/compare/results-zv4/workspace.md |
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
| isolated_records | 2535 |
| isolated_records_zym | 455 |
| isolated_records_zym-1t | 455 |
| isolated_records_flint | 320 |
| isolated_records_sympy | 405 |
| isolated_records_symengine | 360 |
| isolated_records_numpy | 200 |
| isolated_records_gmpy2 | 0 |
| isolated_records_symbolica | 340 |
| isolated_skipped_records | 480 |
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
| isolated_checksum_records | 2535 |
| isolated_checksum_groups | 91 |
| isolated_checksum_mismatches | 0 |
| isolated_checksum_unverified_groups | 0 |
| memory_checksums_not_cross_verified | 46 |
| maxres_checked_legs | 24 |
| maxres_violations | 0 |
| maxres_limits | deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7) |
| spec_defect_maxres | SPEC_DEFECT numerical_roots maxres: deg10 < 1e-10 is unchanged; deg20 < 1e-8 (nearest-double legs) and < 1e-7 (numpy). p(x)=x^20-55x^16+1023x^12-7645x^8+21076x^4-14400 = (u-1)(u-4)(u-9)(u-16)(u-25), u=x^4; roots are +-1, +-sqrt2, +-sqrt3, +-2, +-sqrt5. At the nearest double to sqrt5 (2.23606797749979), exact \|p\| = 3.52620042851536e-10 > 1e-10; p'(sqrt5) = 3.24569739070049e6 and ulp = 4.440892098500626e-16, so a half-ulp root perturbation is ~7.2069e-10, and the adjacent doubles give \|p\| = 1.08875914679705e-9 and 1.79399923250014e-9, so no f64 root can reach 1e-10. Observed floors: zym/zym-1t 8.94942786545e-10, flint/sympy 4.58385329694e-10, symbolica 3.52620042852e-10, numpy np.roots 6.18874764768e-8. No benchmark value was changed; only this per-case threshold was calibrated. |
| isolated_groups | 507 |
| isolated_measured_groups | 411 |
| isolated_groups_below_5 | 0 |
| case_rows | 342 |
| cases_new_without_baseline | 96 |
| cases_without_current | 0 |
| mcase_rows | 90 |
| mcase_new_without_baseline | 92 |
| leak_rows | 60 |
| kernel_files_checked | 150 |
| kernel_edits | 0 |
| logical_cores | 16 |
| threads_zym | host default (count not recorded) |
| threads_zym-1t | 1 (tag contract: RAYON_NUM_THREADS=1) |
| threads_source | tag contract only |
| drift_start_ms | 2.853108 |
| drift_mid_ms | missing |
| drift_end_ms | 2.892009 |
| drift_ratio_end_over_start | 1.0136 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002245 | flint | 0.001432 | 1.5677 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.037650 | flint | 0.023003 | 1.6367 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.162823 | flint | 0.117158 | 1.3898 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.384726 | flint | 0.436422 | 0.8815 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005079 | flint | 0.004729 | 1.0740 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.129932 | flint | 0.108101 | 1.2020 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.332739 | flint | 0.404131 | 0.8233 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.055593 | symengine | 0.061895 | 0.8982 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.138197 | symengine | 0.163634 | 0.8445 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009338 | symbolica | 0.008246 | 1.1324 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002555 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.273830 | numpy | 2.514628 | 0.1089 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.271333 | numpy | 57.982485 | 0.0737 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.755193 | numpy | 2.514628 | 1.0957 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.330636 | symbolica | 4.313443 | 1.0040 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.016200 | flint | 0.013786 | 1.1751 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.065752 | flint | 0.079248 | 0.8297 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.207576 | flint | 0.179314 | 1.1576 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.467991 | 0.920456 | 0.5084 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.573377 | 1.198796 | 0.4783 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.716674 | 1.445184 | 0.4959 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 160.654062 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 307.791036 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.379687 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 162.670634 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 309.747827 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.127098 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 20.125251 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.308784 | 39.465728 | 0.1852 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 9.501034 | 44.349432 | 0.2142 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.623871 | 5.638337 | 0.4654 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 3.028334 | 6.555475 | 0.4620 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 21.424435 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 183.806993 | 413.239721 | 0.4448 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 239.833047 | 562.590981 | 0.4263 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.336066 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 561.212842 | 1293.111299 | 0.4340 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 728.728300 | 1777.623229 | 0.4099 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 14.859252 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 20.940044 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.595881 | 37.110669 | 0.2047 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 9.996067 | 52.926556 | 0.1889 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 2.940590 | 6.570371 | 0.4476 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 3.971449 | 9.085348 | 0.4371 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 21.492201 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 183.540697 | 424.929806 | 0.4319 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 245.795898 | 605.917504 | 0.4057 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 2.700183 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 565.118369 | 1306.972661 | 0.4324 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 728.666063 | 1755.652466 | 0.4150 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 16.076645 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000551 | 0.001122 | 0.4911 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003276 | 0.006823 | 0.4801 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.013805 | 0.028543 | 0.4837 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000410 | 0.4878 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.228335 | 0.499057 | 0.4575 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.018243 | 0.037850 | 0.4820 | ok | zym |
| det_z | `{"n":128}` | 6.309268 | 11.198666 | 0.5634 | ok | zym |
| det_z | `{"n":16}` | 0.038452 | 0.081111 | 0.4741 | ok | zym |
| det_z | `{"n":32}` | 0.164035 | 0.326055 | 0.5031 | ok | zym |
| det_z | `{"n":48}` | 0.407738 | 0.848336 | 0.4806 | ok | zym |
| det_z | `{"n":64}` | 2.313223 | 4.719003 | 0.4902 | ok | zym |
| det_z | `{"n":8}` | 0.002504 | 0.004609 | 0.5433 | ok | zym |
| det_z | `{"n":96}` | 1.633599 | 3.222826 | 0.5069 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 91.149309 | 195.527901 | 0.4662 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.282876 | 0.572102 | 0.4945 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 1.953012 | 3.937674 | 0.4960 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 12.823216 | 25.383420 | 0.5052 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.035586 | 0.070791 | 0.5027 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002605 | 0.008426 | 0.3092 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.008667 | 0.017934 | 0.4833 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000752 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001002 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.157544 | 0.334842 | 0.4705 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.017954 | 0.038100 | 0.4712 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.773549 | 1.699225 | 0.4552 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.069379 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.391639 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.192248 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.470636 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.049703 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.033492 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.128719 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.042148 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.035005 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.168333 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.326818 | 0.600124 | 0.5446 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.582113 | 1.271281 | 0.4579 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.268510 | 2.676771 | 0.4739 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.127497 | 0.249183 | 0.5117 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.949526 | 2.809358 | 0.3380 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.698871 | 9.262320 | 0.2914 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 12.393407 | 47.243276 | 0.2623 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007864 | 0.038982 | 0.2017 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.017663 | 0.090598 | 0.1950 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.012844 | 0.042329 | 0.3034 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.030187 | 0.104514 | 0.2888 | ok | zym |
| inv_z | `{"n":16}` | 0.167091 | 0.336395 | 0.4967 | ok | zym |
| inv_z | `{"n":32}` | 1.815497 | 6.002112 | 0.3025 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.123389 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.004899 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.022812 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.031879 | 0.065752 | 0.4848 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 17.240551 | 34.599224 | 0.4983 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.075622 | 3.830954 | 0.5418 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.037450 | 0.093494 | 0.4006 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 14.995925 | 34.369525 | 0.4363 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.445930 | 1.115590 | 0.3997 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.802353 | 5.260148 | 0.3426 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.132767 | 0.287286 | 0.4621 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.065962 | 0.104825 | 0.6293 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.116146 | 0.257020 | 0.4519 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037200 | 0.105617 | 0.3522 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.301308 | 8.526177 | 0.5045 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.881323 | 19.055201 | 0.3611 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.040555 | 0.082735 | 0.4902 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.285602 | 1.871550 | 0.1526 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.705292 | 2.685137 | 0.6351 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004419 | 0.009938 | 0.4447 | ok | zym |
| mna_ladder | `{"nodes":100}` | 68.603201 | 146.461172 | 0.4684 | ok | zym |
| mna_ladder | `{"nodes":200}` | 530.041346 | 1130.571678 | 0.4688 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.660951 | 3.450757 | 0.4813 | ok | zym |
| mna_ladder | `{"nodes":50}` | 13.678585 | 32.900477 | 0.4158 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.026339 | 0.057397 | 0.4589 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 2.978981 | 6.161814 | 0.4835 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.249364 | 0.515688 | 0.4836 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 0.969473 | 2.047147 | 0.4736 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 1.923077 | 5.932564 | 0.3242 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006062 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.029945 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 0.949155 | 1.999198 | 0.4748 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 3.686156 | 10.596596 | 0.3479 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.028083 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001232 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.009548 | 0.020258 | 0.4713 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 0.957681 | 1.997446 | 0.4795 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.026600 | 0.054431 | 0.4887 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.022962 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.014247 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.013154 | 0.297524 | 0.0442 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.065693 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.152423 | 0.623272 | 0.2446 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.060182 | 0.196036 | 0.3070 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.040164 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.008996 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001322 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001473 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001183 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.019777 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.334553 | 0.558491 | 0.5990 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.431002 | 2.660550 | 0.5379 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.016892 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.004549 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.013535 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.105236 | 0.246309 | 0.4273 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.103463 | 0.229529 | 0.4508 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.012333 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.009928 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.024706 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.049101 | 0.105296 | 0.4663 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.372182 | 0.796060 | 0.4675 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.647495 | 3.337829 | 0.4936 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005430 | 0.011402 | 0.4762 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.168033 | 0.327890 | 0.5125 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 2.637506 | 6.506380 | 0.4054 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 3.267237 | 16.866780 | 0.1937 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.007103 | 0.016330 | 0.4350 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.019837 | 0.064530 | 0.3074 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.005100 | 0.024827 | 0.2054 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.344956 | 24.733583 | 0.6608 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 198.799191 | 375.526195 | 0.5294 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.008947 | 0.034203 | 0.2616 | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.271805 | 2.677692 | 0.4750 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.043181 | 4.300069 | 0.4752 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.161060 | 0.325036 | 0.4955 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.336817 | 0.665080 | 0.5064 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.391518 | 0.795995 | 0.4919 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.402769 | 0.833304 | 0.4833 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.548341 | 1.131569 | 0.4846 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002584 | 0.006271 | 0.4121 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.065282 | 0.142244 | 0.4589 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016010 | 0.034704 | 0.4613 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.033984 | 0.072645 | 0.4678 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 3.586903 | 7.630679 | 0.4701 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.318663 | 0.672539 | 0.4738 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.456248 | 1.058870 | 0.4309 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000050 | 0.000060 | 0.8333 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.554782 | 1.133418 | 0.4895 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.733514 | 1.482498 | 0.4948 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 160.522702 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 309.725340 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.578095 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 160.434218 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 308.034587 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.043110 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 19.972186 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 7.400364 | 26.142860 | 0.2831 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 9.452181 | 35.889929 | 0.2634 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.934318 | 5.706500 | 0.5142 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 3.540255 | 6.543156 | 0.5411 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 21.325915 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 184.525849 | 417.217996 | 0.4423 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 241.206590 | 591.292750 | 0.4079 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.406667 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 559.055339 | 1340.621536 | 0.4170 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 732.931869 | 1817.855306 | 0.4032 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 15.298986 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 20.741989 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 7.713827 | 29.787834 | 0.2590 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 10.113511 | 38.078027 | 0.2656 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.243202 | 6.414630 | 0.5056 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 4.456219 | 8.406452 | 0.5301 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 21.125782 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 189.792566 | 442.474632 | 0.4289 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 241.155867 | 627.660655 | 0.3842 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 2.757048 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 563.919978 | 1289.844521 | 0.4372 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 725.648983 | 1765.721784 | 0.4110 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 16.400965 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003426 | 0.006742 | 0.5082 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014216 | 0.028473 | 0.4993 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.426453 | 0.844901 | 0.5047 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.019115 | 0.037270 | 0.5129 | ok | zym-1t |
| det_z | `{"n":128}` | 21.917762 | 47.032317 | 0.4660 | ok | zym-1t |
| det_z | `{"n":16}` | 0.037991 | 0.080539 | 0.4717 | ok | zym-1t |
| det_z | `{"n":32}` | 0.430882 | 0.917156 | 0.4698 | ok | zym-1t |
| det_z | `{"n":48}` | 1.313483 | 2.762618 | 0.4754 | ok | zym-1t |
| det_z | `{"n":64}` | 2.334613 | 4.767146 | 0.4897 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002345 | 0.004999 | 0.4691 | ok | zym-1t |
| det_z | `{"n":96}` | 10.941632 | 25.082508 | 0.4362 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 86.995420 | 186.311236 | 0.4669 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.259593 | 0.544563 | 0.4767 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 1.928557 | 3.973360 | 0.4854 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 12.254599 | 26.891561 | 0.4557 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.034725 | 0.071202 | 0.4877 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002915 | 0.007795 | 0.3740 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009498 | 0.018074 | 0.5255 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000682 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.000971 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.168152 | 0.335775 | 0.5008 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.019115 | 0.038021 | 0.5027 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.815517 | 1.621326 | 0.5030 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.073457 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.382922 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.190425 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.473591 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.057317 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.045495 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.110144 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.037119 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.034654 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.164716 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.703298 | 1.954095 | 0.3599 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.040084 | 6.403404 | 0.3186 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.330236 | 13.142998 | 0.4056 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.205162 | 0.631084 | 0.3251 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.851203 | 3.652916 | 0.2330 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.413782 | 46.440665 | 0.2242 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 73.916031 | 344.937715 | 0.2143 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007483 | 0.039443 | 0.1897 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016491 | 0.092081 | 0.1791 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.012142 | 0.045334 | 0.2678 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.027932 | 0.104174 | 0.2681 | ok | zym-1t |
| inv_z | `{"n":16}` | 0.157523 | 0.325946 | 0.4833 | ok | zym-1t |
| inv_z | `{"n":32}` | 2.035466 | 3.564451 | 0.5710 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.133147 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.045765 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.022532 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.034854 | 0.064160 | 0.5432 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 20.425865 | 42.613456 | 0.4793 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 3.075271 | 7.102112 | 0.4330 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.037580 | 0.079358 | 0.4736 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 16.719811 | 34.750978 | 0.4811 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.270695 | 8.288901 | 0.5152 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.191357 | 3.731922 | 0.5872 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.128949 | 0.228695 | 0.5638 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.077524 | 0.098704 | 0.7854 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.112599 | 0.229477 | 0.4907 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.037089 | 0.072485 | 0.5117 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 41.901896 | 92.257919 | 0.4542 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.492806 | 10.260749 | 0.7302 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041587 | 0.083705 | 0.4968 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.689452 | 5.533524 | 0.4860 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.347346 | 2.568248 | 0.5246 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.004248 | 0.009628 | 0.4412 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 114.937466 | 243.379934 | 0.4723 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 971.666651 | 2118.835717 | 0.4586 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.646884 | 3.443345 | 0.4783 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 17.944128 | 33.312608 | 0.5387 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027511 | 0.057036 | 0.4823 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.043973 | 6.214338 | 0.4898 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.257850 | 0.525287 | 0.4909 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 0.968892 | 2.052738 | 0.4720 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 2.085720 | 3.191856 | 0.6535 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006342 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.031729 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 0.965586 | 1.984572 | 0.4865 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 11.460568 | 23.919042 | 0.4791 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.034684 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001302 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010058 | 0.021960 | 0.4580 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 0.970205 | 1.975946 | 0.4910 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.026690 | 0.098122 | 0.2720 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.023854 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.014847 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.011752 | 0.162893 | 0.0721 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.069309 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.152093 | 0.362444 | 0.4196 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.059000 | 0.128740 | 0.4583 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.051506 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.010420 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001442 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001563 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001213 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.021279 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.320737 | 0.543812 | 0.5898 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.388272 | 2.637327 | 0.5264 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.019436 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.006543 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.015068 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.124301 | 0.239476 | 0.5191 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.098573 | 0.218958 | 0.4502 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.013575 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.011291 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.029755 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.049913 | 0.105427 | 0.4734 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.387431 | 0.796993 | 0.4861 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.685776 | 3.385137 | 0.4980 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005320 | 0.011372 | 0.4678 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.171098 | 0.321317 | 0.5325 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.442533 | 3.441862 | 0.4191 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 16.135046 | 33.137759 | 0.4869 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.005760 | 0.013895 | 0.4145 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.019056 | 0.060984 | 0.3125 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.004999 | 0.024496 | 0.2041 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 42.077104 | 87.436406 | 0.4812 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 439.924204 | 1077.107977 | 0.4084 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.014998 | 0.033903 | 0.4424 | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.221422 | 2.764093 | 0.4419 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 1.962831 | 4.462762 | 0.4398 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.160398 | 0.327769 | 0.4894 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.325155 | 0.668333 | 0.4865 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.385367 | 0.806249 | 0.4780 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.398641 | 0.918178 | 0.4342 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.546677 | 1.138748 | 0.4801 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002665 | 0.006371 | 0.4183 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.067145 | 0.140161 | 0.4791 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016561 | 0.034725 | 0.4769 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.035957 | 0.072485 | 0.4961 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 3.763872 | 8.035828 | 0.4684 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.342707 | 0.674485 | 0.5081 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000410 | 0.4878 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.207576 | 0.469013 | 0.4426 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.018184 | 0.037830 | 0.4807 | ok | zym |
| det_z | `{"n":128}` | 6.029783 | 12.909911 | 0.4671 | ok | zym |
| det_z | `{"n":16}` | 0.037650 | 0.080771 | 0.4661 | ok | zym |
| det_z | `{"n":32}` | 0.162823 | 0.395978 | 0.4112 | ok | zym |
| det_z | `{"n":48}` | 0.384726 | 1.058394 | 0.3635 | ok | zym |
| det_z | `{"n":64}` | 2.246239 | 4.721993 | 0.4757 | ok | zym |
| det_z | `{"n":8}` | 0.002245 | 0.004598 | 0.4883 | ok | zym |
| det_z | `{"n":96}` | 1.625133 | 4.277518 | 0.3799 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002505 | 0.006783 | 0.3693 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.009338 | 0.018133 | 0.5150 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.332739 | 0.641394 | 0.5188 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.628890 | 1.557399 | 0.4038 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.220510 | 3.138120 | 0.3889 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.129932 | 0.254063 | 0.5114 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.869577 | 3.329426 | 0.2612 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.652523 | 10.627287 | 0.2496 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 12.792243 | 48.248528 | 0.2651 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.446541 | 1.307783 | 0.3414 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.818673 | 4.468215 | 0.4070 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.111698 | 0.223927 | 0.4988 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.046226 | 0.092873 | 0.4977 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.104674 | 0.303374 | 0.3450 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.034845 | 0.071964 | 0.4842 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.271333 | 9.428766 | 0.4530 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.652230 | 10.459255 | 0.6360 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.040234 | 0.082874 | 0.4855 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.273830 | 1.145953 | 0.2390 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.471927 | 1.947054 | 0.7560 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003857 | 0.007624 | 0.5059 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.138197 | 0.355972 | 0.3882 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.055593 | 0.123059 | 0.4518 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.097511 | 0.206604 | 0.4720 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.087683 | 0.191467 | 0.4580 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.049633 | 0.108783 | 0.4563 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.375638 | 0.900385 | 0.4172 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.609823 | 4.347569 | 0.3703 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005079 | 0.010740 | 0.4729 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.005199 | 0.011301 | 0.4600 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.018294 | 0.045845 | 0.3990 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.004418 | 0.013866 | 0.3186 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002585 | 0.006392 | 0.4044 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.065752 | 0.141354 | 0.4652 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016200 | 0.034724 | 0.4665 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000200 | 0.000411 | 0.4866 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.407147 | 0.851074 | 0.4784 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018074 | 0.037690 | 0.4795 | ok | zym-1t |
| det_z | `{"n":128}` | 21.941481 | 46.696379 | 0.4699 | ok | zym-1t |
| det_z | `{"n":16}` | 0.037389 | 0.078126 | 0.4786 | ok | zym-1t |
| det_z | `{"n":32}` | 0.424089 | 0.963082 | 0.4403 | ok | zym-1t |
| det_z | `{"n":48}` | 1.312891 | 3.032182 | 0.4330 | ok | zym-1t |
| det_z | `{"n":64}` | 2.279338 | 5.147477 | 0.4428 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002254 | 0.004538 | 0.4967 | ok | zym-1t |
| det_z | `{"n":96}` | 10.845578 | 22.708968 | 0.4776 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002555 | 0.005059 | 0.5050 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009228 | 0.018284 | 0.5047 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.657633 | 1.921145 | 0.3423 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.105285 | 5.192413 | 0.4055 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.508613 | 13.114877 | 0.4200 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.217424 | 0.631395 | 0.3444 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.881259 | 3.949750 | 0.2231 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.278278 | 47.478274 | 0.2165 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 73.349739 | 331.849434 | 0.2210 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.330636 | 8.179803 | 0.5294 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.694121 | 5.625641 | 0.3011 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.110094 | 0.221412 | 0.4972 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.046937 | 0.091390 | 0.5136 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.104394 | 0.206805 | 0.5048 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035716 | 0.073136 | 0.4884 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 40.862725 | 93.161041 | 0.4386 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.235705 | 19.116457 | 0.3785 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041797 | 0.082644 | 0.5057 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.755193 | 5.511476 | 0.4999 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.081791 | 2.504681 | 0.4319 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003907 | 0.007904 | 0.4943 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.140161 | 0.347988 | 0.4028 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.055693 | 0.123139 | 0.4523 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.098173 | 0.215321 | 0.4559 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.087493 | 0.194613 | 0.4496 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.049963 | 0.105797 | 0.4723 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.377652 | 0.781734 | 0.4831 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.615895 | 3.416799 | 0.4729 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005089 | 0.010730 | 0.4743 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.005290 | 0.011271 | 0.4693 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.018204 | 0.046116 | 0.3947 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.004448 | 0.014187 | 0.3135 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002545 | 0.006542 | 0.3890 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.066023 | 0.145180 | 0.4548 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016230 | 0.034704 | 0.4677 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.46 | 128 | pass | path=benchmarks/compare/results-zv4/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_rules_leak | 10.73 | 64 | pass | path=benchmarks/compare/results-zv4/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.32 | none | info | path=benchmarks/compare/results-zv4/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.09 | none | info | path=benchmarks/compare/results-zv4/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 5.96 | none | info | path=benchmarks/compare/results-zv4/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 32.54 | 45 | pass | path=benchmarks/compare/results-zv4/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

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
| apart | true | 0 | 7467 | 0 | n/a | 60 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 88 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 16 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| solve_inequality | true | 0 | 4879 | 0 | n/a | 44 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| apart | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| apart | true | 0 | 7467 | 0 | n/a | 60 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| cancel | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| cancel | true | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=False; calls=1000; unmanaged (reported only) |
| diff | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| diff | true | 0 | 6 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=False; calls=1000; base_big_delta=0 |
| diff | true | 0 | 8991 | 0 | n/a | 88 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
| factor_expr | false | 0 | 0 | 0 | n/a | 0 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=false; vary=True; calls=1000; unmanaged (reported only) |
| factor_expr | true | 0 | 1995 | 0 | n/a | 16 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| solve_inequality | true | 0 | 4879 | 0 | n/a | 44 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |

## Health

| check | status | detail |
|---|---|---|
| baseline_p42 | pass | 9 baseline files present |
| case_coverage | pass | every Phase 4.2 full-suite case for zym/zym-1t is present |
| checksum_verification | pass | records=792 groups=171 mismatches=0 mismatch_keys=0 unverified=0 skipped=151 isolated_mismatches=0 |
| isolated_checksum_verification | pass | records=2535 groups=91 mismatches=0 unverified=0 skipped=96; last run per tag wins |
| drift_evidence | pass | rows=2 start=2.853108 end=2.892009 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=5; attempt_groups=507 measured_groups=411 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=150 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=60 managed=30 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=24 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=6 jsonl_files=6 rows=6 |
| memory_fateman_zp | pass | peaks=8.46 MB, 10.73 MB, 32.54 MB limit=45 MB |
| verification_md | pass | reported_records=792 reported_groups=171 reported_mismatches=0 reported_unverified=0 computed_records=792 computed_groups=171 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-zv4/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| start | 2.853108 |
| end | 2.892009 |

end/start = 1.0136 (start=start, end=end)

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
| 2535 | 91 | 0 | 0 | 96 |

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
| `benchmarks/compare/results-zv4/*.jsonl` | found | 8 file(s): benchmarks/compare/results-zv4/flint.jsonl, benchmarks/compare/results-zv4/gmpy2.jsonl, benchmarks/compare/results-zv4/numpy.jsonl, benchmarks/compare/results-zv4/symbolica.jsonl, benchmarks/compare/results-zv4/symengine.jsonl, benchmarks/compare/results-zv4/sympy.jsonl, benchmarks/compare/results-zv4/zym-1t.jsonl, benchmarks/compare/results-zv4/zym.jsonl; records=792 |
| `benchmarks/compare/results-zv4-isolated/*.jsonl` | found | 1120 file(s): benchmarks/compare/results-zv4-isolated/flint.ac_replace_sum.run1.jsonl, benchmarks/compare/results-zv4-isolated/flint.ac_replace_sum.run2.jsonl, benchmarks/compare/results-zv4-isolated/flint.ac_replace_sum.run3.jsonl, benchmarks/compare/results-zv4-isolated/flint.ac_replace_sum.run4.jsonl, benchmarks/compare/results-zv4-isolated/flint.ac_replace_sum.run5.jsonl, benchmarks/compare/results-zv4-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-zv4-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-zv4-isolated/flint.bigint_mul.run3.jsonl ...; records=2535 |
| `benchmarks/compare/results-zv4/memory/*.jsonl` | found | 6 file(s): benchmarks/compare/results-zv4/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-zv4/memory/audit_rules_leak.jsonl, benchmarks/compare/results-zv4/memory/det_z.jsonl, benchmarks/compare/results-zv4/memory/factor_mpoly.jsonl, benchmarks/compare/results-zv4/memory/factor_z.jsonl, benchmarks/compare/results-zv4/memory/fateman_zp.jsonl; records=46 |
| `benchmarks/compare/results-zv4/memory/*.time` | found | 6 file(s): benchmarks/compare/results-zv4/memory/audit_algebra_leak.time, benchmarks/compare/results-zv4/memory/audit_rules_leak.time, benchmarks/compare/results-zv4/memory/det_z.time, benchmarks/compare/results-zv4/memory/factor_mpoly.time, benchmarks/compare/results-zv4/memory/factor_z.time, benchmarks/compare/results-zv4/memory/fateman_zp.time |
| `benchmarks/compare/results-zv4/drift.tsv` | found | file present |
| `benchmarks/compare/results-zv4/workspace.md` | found | file present |
| `benchmarks/compare/results-zv4/verification.md` | found | file present |
| `benchmarks/compare/results-zv4/kernel-hashes-before.txt` | found | file present |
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
