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
| cases_flagged | 4 |
| max_regression_ratio | 1.7783 |
| drift_ratio_end_over_start | 1.3448 |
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
| version_source | benchmarks/compare/results-zv3/verification.md, benchmarks/compare/results-zv3/workspace.md |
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
| kernel_files_checked | 146 |
| kernel_edits | 0 |
| logical_cores | 16 |
| threads_zym | host default (count not recorded) |
| threads_zym-1t | 1 (tag contract: RAYON_NUM_THREADS=1) |
| threads_source | tag contract only |
| drift_start_ms | 3.058789 |
| drift_mid_ms | 3.513406 |
| drift_end_ms | 4.113398 |
| drift_ratio_end_over_start | 1.3448 |

## Gates

| gate | case | params | zym_ms | ref | ref_ms | ratio | target | status | note |
|---|---|---|---|---|---|---|---|---|---|
| G01 | det_z | `{"n":8}` | 0.002344 | flint | 0.001502 | 1.5606 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G02 | det_z | `{"n":16}` | 0.038933 | flint | 0.023915 | 1.6280 | <=2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G03 | det_z | `{"n":32}` | 0.165388 | flint | 0.122939 | 1.3453 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G04 | det_z | `{"n":48}` | 0.409742 | flint | 0.452532 | 0.9054 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005360 | flint | 0.004979 | 1.0765 | <=1.2x | pass | best-of-5 isolated zym; best-of-5 flint |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.113561 | flint | 0.113581 | 0.9998 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.310077 | flint | 0.439227 | 0.7060 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.061044 | symengine | 0.065792 | 0.9278 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.151071 | symengine | 0.172972 | 0.8734 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 symengine |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.010039 | symbolica | 0.008486 | 1.1830 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 symbolica |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002625 | none | n/a | n/a | <=0.0045ms | pass | best-of-5 isolated zym-1t; absolute target; no reference |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.282776 | numpy | 2.689823 | 0.1051 | <=1ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.328451 | numpy | 63.712614 | 0.0679 | <=6.5ms | pass | best-of-5 isolated zym; best-of-5 numpy; absolute target; ratio shown for context |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.751057 | numpy | 2.689823 | 1.0228 | <=3.8ms | pass | best-of-5 isolated zym-1t; best-of-5 numpy; absolute target; ratio shown for context |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.364750 | symbolica | 4.475525 | 0.9752 | <=8ms | pass | best-of-5 isolated zym-1t; best-of-5 symbolica; absolute target; ratio shown for context |
| G16 | univar_mul_z | `{"len":500}` | 0.016822 | flint | 0.014497 | 1.1604 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G17 | univar_mul_z | `{"len":2000}` | 0.068277 | flint | 0.083385 | 0.8188 | <=1.3x | pass | best-of-5 isolated zym; best-of-5 flint |
| G18 | bigint_mul | `{"bits":131072}` | 0.215410 | flint | 0.188701 | 1.1415 | <=1.5x | pass | best-of-5 isolated zym; best-of-5 flint |

## Case timing: full suite vs Phase 4.2

| case | params | current_ms | baseline_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.976306 | 0.920456 | 1.0607 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.739385 | 1.198796 | 0.6168 | ok | zym |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.882982 | 1.445184 | 0.6110 | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 175.709276 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 330.662282 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 4.213743 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 175.779924 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 330.765564 | n/a | n/a | ok | zym |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.391844 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 25.358664 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 10.799823 | 39.465728 | 0.2737 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 15.596362 | 44.349432 | 0.3517 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 3.134110 | 5.638337 | 0.5559 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.423291 | 6.555475 | 0.6747 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 141.971336 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 221.366987 | 413.239721 | 0.5357 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 306.705045 | 562.590981 | 0.5452 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.629710 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 700.014126 | 1293.111299 | 0.5413 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 814.493344 | 1777.623229 | 0.4582 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 18.484927 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 27.176062 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 11.397630 | 37.110669 | 0.3071 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 15.966063 | 52.926556 | 0.3017 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.504831 | 6.570371 | 0.5334 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.455166 | 9.085348 | 0.6004 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 144.645320 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 218.933291 | 424.929806 | 0.5152 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 297.305775 | 605.917504 | 0.4907 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.062065 | n/a | n/a | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 683.289178 | 1306.972661 | 0.5228 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 845.507668 | 1755.652466 | 0.4816 | ok | zym |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 18.741994 | n/a | n/a | ok | zym |
| bigint_gcd | `{"bits":1024}` | 0.000581 | 0.001122 | 0.5178 | ok | zym |
| bigint_gcd | `{"bits":16384}` | 0.003566 | 0.006823 | 0.5226 | ok | zym |
| bigint_gcd | `{"bits":65536}` | 0.014186 | 0.028543 | 0.4970 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000421 | 0.000410 | 1.0268 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.280222 | 0.499057 | 0.5615 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019587 | 0.037850 | 0.5175 | ok | zym |
| det_z | `{"n":128}` | 7.100309 | 11.198666 | 0.6340 | ok | zym |
| det_z | `{"n":16}` | 0.042660 | 0.081111 | 0.5259 | ok | zym |
| det_z | `{"n":32}` | 0.170848 | 0.326055 | 0.5240 | ok | zym |
| det_z | `{"n":48}` | 0.352576 | 0.848336 | 0.4156 | ok | zym |
| det_z | `{"n":64}` | 2.398753 | 4.719003 | 0.5083 | ok | zym |
| det_z | `{"n":8}` | 0.002444 | 0.004609 | 0.5303 | ok | zym |
| det_z | `{"n":96}` | 1.776434 | 3.222826 | 0.5512 | ok | zym |
| det_zp | `{"n":1024,"p":998244353}` | 92.922935 | 195.527901 | 0.4752 | ok | zym |
| det_zp | `{"n":128,"p":998244353}` | 0.270814 | 0.572102 | 0.4734 | ok | zym |
| det_zp | `{"n":256,"p":998244353}` | 2.029015 | 3.937674 | 0.5153 | ok | zym |
| det_zp | `{"n":512,"p":998244353}` | 13.396868 | 25.383420 | 0.5278 | ok | zym |
| det_zp | `{"n":64,"p":998244353}` | 0.036468 | 0.070791 | 0.5152 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.003026 | 0.008426 | 0.3591 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.010379 | 0.017934 | 0.5787 | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000761 | n/a | n/a | ok | zym |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001072 | n/a | n/a | ok | zym |
| expr_build_sum | `{"terms":2048}` | 0.168043 | 0.334842 | 0.5019 | ok | zym |
| expr_build_sum | `{"terms":256}` | 0.019005 | 0.038100 | 0.4988 | ok | zym |
| expr_build_sum | `{"terms":8192}` | 0.815056 | 1.699225 | 0.4797 | ok | zym |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.087553 | n/a | n/a | ok | zym |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.437614 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.579531 | n/a | n/a | ok | zym |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.544844 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.230920 | n/a | n/a | ok | zym |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.184082 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.416104 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.071533 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.049102 | n/a | n/a | ok | zym |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.219228 | n/a | n/a | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.252901 | 0.600124 | 0.4214 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.577986 | 1.271281 | 0.4546 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.226362 | 2.676771 | 0.4581 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.109474 | 0.249183 | 0.4393 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.023504 | 2.809358 | 0.3643 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.937407 | 9.262320 | 0.3171 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.835066 | 47.243276 | 0.2928 | ok | zym |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.013615 | 0.038982 | 0.3493 | ok | zym |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.026369 | 0.090598 | 0.2911 | ok | zym |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.018284 | 0.042329 | 0.4319 | ok | zym |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.038031 | 0.104514 | 0.3639 | ok | zym |
| inv_z | `{"n":16}` | 0.179193 | 0.336395 | 0.5327 | ok | zym |
| inv_z | `{"n":32}` | 2.438115 | 6.002112 | 0.4062 | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.133308 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.005110 | n/a | n/a | ok | zym |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023994 | n/a | n/a | ok | zym |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.040725 | 0.065752 | 0.6194 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 20.376399 | 34.599224 | 0.5889 | ok | zym |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.268540 | 3.830954 | 0.5922 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.044332 | 0.093494 | 0.4742 | ok | zym |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 14.961702 | 34.369525 | 0.4353 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.486224 | 1.115590 | 0.4358 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.471816 | 5.260148 | 0.4699 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.129300 | 0.287286 | 0.4501 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.046737 | 0.104825 | 0.4459 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.116767 | 0.257020 | 0.4543 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.041748 | 0.105617 | 0.3953 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.576572 | 8.526177 | 0.5368 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 8.121181 | 19.055201 | 0.4262 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042439 | 0.082735 | 0.5130 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.592382 | 1.871550 | 0.3165 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.082563 | 2.685137 | 0.7756 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.005460 | 0.009938 | 0.5494 | ok | zym |
| mna_ladder | `{"nodes":100}` | 76.875077 | 146.461172 | 0.5249 | ok | zym |
| mna_ladder | `{"nodes":200}` | 651.249738 | 1130.571678 | 0.5760 | ok | zym |
| mna_ladder | `{"nodes":20}` | 1.733995 | 3.450757 | 0.5025 | ok | zym |
| mna_ladder | `{"nodes":50}` | 15.558607 | 32.900477 | 0.4729 | ok | zym |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027581 | 0.057397 | 0.4805 | ok | zym |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.138910 | 6.161814 | 0.5094 | ok | zym |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.263510 | 0.515688 | 0.5110 | ok | zym |
| nullspace_z | `{"cols":48,"rows":32}` | 1.090067 | 2.047147 | 0.5325 | ok | zym |
| nullspace_z | `{"cols":64,"rows":32}` | 2.218791 | 5.932564 | 0.3740 | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006191 | n/a | n/a | ok | zym |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.029716 | n/a | n/a | ok | zym |
| rank_z | `{"cols":48,"rows":32}` | 1.009487 | 1.999198 | 0.5049 | ok | zym |
| rank_z | `{"cols":96,"rows":64}` | 5.921554 | 10.596596 | 0.5588 | ok | zym |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.021800 | n/a | n/a | ok | zym |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001262 | n/a | n/a | ok | zym |
| rref_z | `{"cols":32,"rows":32}` | 0.011101 | 0.020258 | 0.5480 | ok | zym |
| rref_z | `{"cols":48,"rows":32}` | 1.023053 | 1.997446 | 0.5122 | ok | zym |
| rref_z | `{"cols":48,"rows":48}` | 0.028242 | 0.054431 | 0.5189 | ok | zym |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.026108 | n/a | n/a | ok | zym |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.016381 | n/a | n/a | ok | zym |
| rules_cancel | `{"deg":6,"vars":3}` | 0.084698 | 0.297524 | 0.2847 | ok | zym |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.137716 | n/a | n/a | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.265174 | 0.623272 | 0.4255 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.080760 | 0.196036 | 0.4120 | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.047228 | n/a | n/a | ok | zym |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.039103 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001473 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001583 | n/a | n/a | ok | zym |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001212 | n/a | n/a | ok | zym |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.030677 | n/a | n/a | ok | zym |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.344010 | 0.558491 | 0.6160 | ok | zym |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.445719 | 2.660550 | 0.5434 | ok | zym |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.019806 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.004950 | n/a | n/a | ok | zym |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.014016 | n/a | n/a | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.112800 | 0.246309 | 0.4580 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.113111 | 0.229529 | 0.4928 | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.016171 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.013305 | n/a | n/a | ok | zym |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.030506 | n/a | n/a | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.053920 | 0.105296 | 0.5121 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.392820 | 0.796060 | 0.4935 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.688581 | 3.337829 | 0.5059 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005690 | 0.011402 | 0.4990 | ok | zym |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.172711 | 0.327890 | 0.5267 | ok | zym |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 3.157734 | 6.506380 | 0.4853 | ok | zym |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 3.338139 | 16.866780 | 0.1979 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.008466 | 0.016330 | 0.5184 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.044593 | 0.064530 | 0.6910 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.023784 | 0.024827 | 0.9580 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 17.110999 | 24.733583 | 0.6918 | ok | zym |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 212.546658 | 375.526195 | 0.5660 | ok | zym |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.021810 | 0.034203 | 0.6377 | ok | zym |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.517773 | 2.677692 | 0.5668 | ok | zym |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.355840 | 4.300069 | 0.5479 | ok | zym |
| trig_morrie | `{"func":"fu"}` | 0.175867 | 0.325036 | 0.5411 | ok | zym |
| trig_morrie | `{"func":"trigsimp"}` | 0.358516 | 0.665080 | 0.5391 | ok | zym |
| trig_nested | `{"func":"fu"}` | 0.450007 | 0.795995 | 0.5653 | ok | zym |
| trig_nested | `{"func":"simplify"}` | 0.529084 | 0.833304 | 0.6349 | ok | zym |
| trig_nested | `{"func":"trigsimp"}` | 0.621536 | 1.131569 | 0.5493 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002766 | 0.006271 | 0.4411 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.068888 | 0.142244 | 0.4843 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.017021 | 0.034704 | 0.4905 | ok | zym |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.035616 | 0.072645 | 0.4903 | ok | zym |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 4.463704 | 7.630679 | 0.5850 | ok | zym |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.339071 | 0.672539 | 0.5042 | ok | zym |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 0.484816 | 1.058870 | 0.4579 | ok | zym-1t |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.000030 | 0.000060 | 0.5000 | ok | zym-1t |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.614759 | 1.133418 | 0.5424 | ok | zym-1t |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 0.759670 | 1.482498 | 0.5124 | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"factor_univariate_z","vary":true}` | 175.511999 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"isolate_real_roots","vary":true}` | 327.943880 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":false,"op":"resultant","vary":true}` | 3.901809 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"factor_univariate_z","vary":true}` | 174.299653 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"isolate_real_roots","vary":true}` | 327.449174 | n/a | n/a | ok | zym-1t |
| audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.351177 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 25.580200 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 10.834988 | 26.142860 | 0.4145 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 15.499698 | 35.889929 | 0.4319 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 3.017363 | 5.706500 | 0.5288 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.543774 | 6.543156 | 0.6944 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"factor_expr","vary":true}` | 148.030871 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 230.014418 | 417.217996 | 0.5513 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 314.482086 | 591.292750 | 0.5319 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 2.575070 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 614.988779 | 1340.621536 | 0.4587 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 817.430460 | 1817.855306 | 0.4497 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 19.080808 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 27.224591 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 11.528107 | 29.787834 | 0.3870 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 15.853735 | 38.078027 | 0.4163 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.506022 | 6.414630 | 0.5466 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.812764 | 8.406452 | 0.6915 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 149.161957 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 231.058000 | 442.474632 | 0.5222 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 304.487499 | 627.660655 | 0.4851 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.179115 | n/a | n/a | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 621.148778 | 1289.844521 | 0.4816 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 807.702891 | 1765.721784 | 0.4574 | ok | zym-1t |
| audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 19.410472 | n/a | n/a | ok | zym-1t |
| bigint_gcd | `{"bits":1024}` | 0.000571 | 0.001122 | 0.5089 | ok | zym-1t |
| bigint_gcd | `{"bits":16384}` | 0.003396 | 0.006742 | 0.5037 | ok | zym-1t |
| bigint_gcd | `{"bits":65536}` | 0.014086 | 0.028473 | 0.4947 | ok | zym-1t |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.429210 | 0.844901 | 0.5080 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018875 | 0.037270 | 0.5064 | ok | zym-1t |
| det_z | `{"n":128}` | 23.029403 | 47.032317 | 0.4897 | ok | zym-1t |
| det_z | `{"n":16}` | 0.040124 | 0.080539 | 0.4982 | ok | zym-1t |
| det_z | `{"n":32}` | 0.456430 | 0.917156 | 0.4977 | ok | zym-1t |
| det_z | `{"n":48}` | 1.397384 | 2.762618 | 0.5058 | ok | zym-1t |
| det_z | `{"n":64}` | 2.377941 | 4.767146 | 0.4988 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002405 | 0.004999 | 0.4811 | ok | zym-1t |
| det_z | `{"n":96}` | 11.484659 | 25.082508 | 0.4579 | ok | zym-1t |
| det_zp | `{"n":1024,"p":998244353}` | 92.762475 | 186.311236 | 0.4979 | ok | zym-1t |
| det_zp | `{"n":128,"p":998244353}` | 0.280824 | 0.544563 | 0.5157 | ok | zym-1t |
| det_zp | `{"n":256,"p":998244353}` | 2.000448 | 3.973360 | 0.5035 | ok | zym-1t |
| det_zp | `{"n":512,"p":998244353}` | 13.380151 | 26.891561 | 0.4976 | ok | zym-1t |
| det_zp | `{"n":64,"p":998244353}` | 0.036418 | 0.071202 | 0.5115 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002825 | 0.007795 | 0.3624 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.010018 | 0.018074 | 0.5543 | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000731 | n/a | n/a | ok | zym-1t |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001021 | n/a | n/a | ok | zym-1t |
| expr_build_sum | `{"terms":2048}` | 0.167963 | 0.335775 | 0.5002 | ok | zym-1t |
| expr_build_sum | `{"terms":256}` | 0.019036 | 0.038021 | 0.5007 | ok | zym-1t |
| expr_build_sum | `{"terms":8192}` | 0.822963 | 1.621326 | 0.5076 | ok | zym-1t |
| expr_count_ops | `{"terms":2048}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":256}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| expr_count_ops | `{"terms":8192}` | 0.000010 | 0.000030 | 0.3333 | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.091320 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.434548 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.230979 | n/a | n/a | ok | zym-1t |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.539534 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.500191 | n/a | n/a | ok | zym-1t |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.279830 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.167051 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.087293 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.043551 | n/a | n/a | ok | zym-1t |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.205923 | n/a | n/a | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.731873 | 1.954095 | 0.3745 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.066150 | 6.403404 | 0.3227 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.657133 | 13.142998 | 0.4304 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.213969 | 0.631084 | 0.3390 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.923761 | 3.652916 | 0.2529 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.796450 | 46.440665 | 0.2325 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 77.905823 | 344.937715 | 0.2259 | ok | zym-1t |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.013175 | 0.039443 | 0.3340 | ok | zym-1t |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.026158 | 0.092081 | 0.2841 | ok | zym-1t |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.018214 | 0.045334 | 0.4018 | ok | zym-1t |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.035637 | 0.104174 | 0.3421 | ok | zym-1t |
| inv_z | `{"n":16}` | 0.169946 | 0.325946 | 0.5214 | ok | zym-1t |
| inv_z | `{"n":32}` | 1.601939 | 3.564451 | 0.4494 | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.151923 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.004989 | n/a | n/a | ok | zym-1t |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023383 | n/a | n/a | ok | zym-1t |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.039714 | 0.064160 | 0.6190 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 33.315947 | 42.613456 | 0.7818 | ok | zym-1t |
| jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 4.326609 | 7.102112 | 0.6092 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 0.052848 | 0.079358 | 0.6659 | ok | zym-1t |
| jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 20.435810 | 34.750978 | 0.5881 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.241511 | 8.288901 | 0.5117 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 3.821199 | 3.731922 | 1.0239 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.151783 | 0.228695 | 0.6637 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.052588 | 0.098704 | 0.5328 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.179053 | 0.229477 | 0.7803 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.092822 | 0.072485 | 1.2806 | flag | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.239707 | 92.257919 | 0.4687 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 18.246746 | 10.260749 | 1.7783 | flag | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042410 | 0.083705 | 0.5067 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.778453 | 5.533524 | 0.5021 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.702612 | 2.568248 | 0.6629 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.005320 | 0.009628 | 0.5526 | ok | zym-1t |
| mna_ladder | `{"nodes":100}` | 131.811856 | 243.379934 | 0.5416 | ok | zym-1t |
| mna_ladder | `{"nodes":200}` | 1077.799162 | 2118.835717 | 0.5087 | ok | zym-1t |
| mna_ladder | `{"nodes":20}` | 1.733804 | 3.443345 | 0.5035 | ok | zym-1t |
| mna_ladder | `{"nodes":50}` | 16.231460 | 33.312608 | 0.4872 | ok | zym-1t |
| ntt_conv | `{"len":1024,"p":998244353}` | 0.027992 | 0.057036 | 0.4908 | ok | zym-1t |
| ntt_conv | `{"len":65536,"p":998244353}` | 3.114833 | 6.214338 | 0.5012 | ok | zym-1t |
| ntt_conv | `{"len":8192,"p":998244353}` | 0.262429 | 0.525287 | 0.4996 | ok | zym-1t |
| nullspace_z | `{"cols":48,"rows":32}` | 1.030798 | 2.052738 | 0.5022 | ok | zym-1t |
| nullspace_z | `{"cols":64,"rows":32}` | 2.285350 | 3.191856 | 0.7160 | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006181 | n/a | n/a | ok | zym-1t |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.029746 | n/a | n/a | ok | zym-1t |
| rank_z | `{"cols":48,"rows":32}` | 1.010790 | 1.984572 | 0.5093 | ok | zym-1t |
| rank_z | `{"cols":96,"rows":64}` | 12.442182 | 23.919042 | 0.5202 | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022001 | n/a | n/a | ok | zym-1t |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001222 | n/a | n/a | ok | zym-1t |
| rref_z | `{"cols":32,"rows":32}` | 0.010570 | 0.021960 | 0.4813 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":32}` | 1.014307 | 1.975946 | 0.5133 | ok | zym-1t |
| rref_z | `{"cols":48,"rows":48}` | 0.029134 | 0.098122 | 0.2969 | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.027662 | n/a | n/a | ok | zym-1t |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.016962 | n/a | n/a | ok | zym-1t |
| rules_cancel | `{"deg":6,"vars":3}` | 0.065282 | 0.162893 | 0.4008 | ok | zym-1t |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 0.093034 | n/a | n/a | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.173243 | 0.362444 | 0.4780 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.066825 | 0.128740 | 0.5191 | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.049783 | n/a | n/a | ok | zym-1t |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.042098 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_x"}` | 0.001453 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"neg_y"}` | 0.001573 | n/a | n/a | ok | zym-1t |
| rules_refine | `{"p":0,"variant":"pos"}` | 0.001272 | n/a | n/a | ok | zym-1t |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.021971 | n/a | n/a | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"fu","terms":500}` | 0.338031 | 0.543812 | 0.6216 | ok | zym-1t |
| simplify_nontrig_fastskip | `{"func":"trigsimp","terms":500}` | 1.447295 | 2.637327 | 0.5488 | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"product"}` | 0.021330 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 0.006993 | n/a | n/a | ok | zym-1t |
| solve_inequality | `{"p":0,"variant":"quintic"}` | 0.015509 | n/a | n/a | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.180576 | 0.239476 | 0.7540 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.162783 | 0.218958 | 0.7434 | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.024926 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.020548 | n/a | n/a | ok | zym-1t |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.047067 | n/a | n/a | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.054772 | 0.105427 | 0.5195 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.397680 | 0.796993 | 0.4990 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.712435 | 3.385137 | 0.5059 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005810 | 0.011372 | 0.5109 | ok | zym-1t |
| solve_q_multi | `{"n":16,"rhs_cols":16}` | 0.167251 | 0.321317 | 0.5205 | ok | zym-1t |
| solve_q_multi | `{"n":32,"rhs_cols":32}` | 2.203609 | 3.441862 | 0.6402 | ok | zym-1t |
| solve_q_multi | `{"n":64,"rhs_cols":64}` | 18.600807 | 33.137759 | 0.5613 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.011161 | 0.013895 | 0.8032 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.089196 | 0.060984 | 1.4626 | flag | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.030617 | 0.024496 | 1.2499 | flag | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 46.261745 | 87.436406 | 0.5291 | ok | zym-1t |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 467.792838 | 1077.107977 | 0.4343 | ok | zym-1t |
| squarefree_z | `{"repeat":2,"vars":2}` | 0.010720 | 0.033903 | 0.3162 | ok | zym-1t |
| trig_identities_batch | `{"func":"fu","n":10}` | 1.358158 | 2.764093 | 0.4914 | ok | zym-1t |
| trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.204360 | 4.462762 | 0.4939 | ok | zym-1t |
| trig_morrie | `{"func":"fu"}` | 0.187290 | 0.327769 | 0.5714 | ok | zym-1t |
| trig_morrie | `{"func":"trigsimp"}` | 0.358080 | 0.668333 | 0.5358 | ok | zym-1t |
| trig_nested | `{"func":"fu"}` | 0.419013 | 0.806249 | 0.5197 | ok | zym-1t |
| trig_nested | `{"func":"simplify"}` | 0.461322 | 0.918178 | 0.5024 | ok | zym-1t |
| trig_nested | `{"func":"trigsimp"}` | 0.597797 | 1.138748 | 0.5250 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002815 | 0.006371 | 0.4418 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.069169 | 0.140161 | 0.4935 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.017001 | 0.034725 | 0.4896 | ok | zym-1t |
| univar_mul_zp | `{"len":1024,"p":998244353}` | 0.036017 | 0.072485 | 0.4969 | ok | zym-1t |
| univar_mul_zp | `{"len":65536,"p":998244353}` | 3.781797 | 8.035828 | 0.4706 | ok | zym-1t |
| univar_mul_zp | `{"len":8192,"p":998244353}` | 0.341676 | 0.674485 | 0.5066 | ok | zym-1t |

## Case timing: isolated vs Phase 4.2 isolated

| case | params | current_best_ms | baseline_best_ms | ratio | flag | tag |
|---|---|---|---|---|---|---|
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000410 | 0.5122 | ok | zym |
| bigint_mul | `{"bits":131072}` | 0.215410 | 0.469013 | 0.4593 | ok | zym |
| bigint_mul | `{"bits":16384}` | 0.019165 | 0.037830 | 0.5066 | ok | zym |
| det_z | `{"n":128}` | 6.247390 | 12.909911 | 0.4839 | ok | zym |
| det_z | `{"n":16}` | 0.038933 | 0.080771 | 0.4820 | ok | zym |
| det_z | `{"n":32}` | 0.165388 | 0.395978 | 0.4177 | ok | zym |
| det_z | `{"n":48}` | 0.409742 | 1.058394 | 0.3871 | ok | zym |
| det_z | `{"n":64}` | 2.377742 | 4.721993 | 0.5035 | ok | zym |
| det_z | `{"n":8}` | 0.002344 | 0.004598 | 0.5098 | ok | zym |
| det_z | `{"n":96}` | 1.589517 | 4.277518 | 0.3716 | ok | zym |
| diff_nested | `{"order":1,"var":"x"}` | 0.002766 | 0.006783 | 0.4078 | ok | zym |
| diff_nested | `{"order":2,"var":"x"}` | 0.010039 | 0.018133 | 0.5536 | ok | zym |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.310077 | 0.641394 | 0.4834 | ok | zym |
| fateman_z | `{"d":12,"in_terms":1820}` | 0.698930 | 1.557399 | 0.4488 | ok | zym |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.372894 | 3.138120 | 0.4375 | ok | zym |
| fateman_z | `{"d":8,"in_terms":495}` | 0.113561 | 0.254063 | 0.4470 | ok | zym |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.961478 | 3.329426 | 0.2888 | ok | zym |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.795299 | 10.627287 | 0.2630 | ok | zym |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.523518 | 48.248528 | 0.2803 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.472890 | 1.307783 | 0.3616 | ok | zym |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 3.160318 | 4.468215 | 0.7073 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.110957 | 0.223927 | 0.4955 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.047348 | 0.092873 | 0.5098 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.104935 | 0.303374 | 0.3459 | ok | zym |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.035576 | 0.071964 | 0.4944 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.328451 | 9.428766 | 0.4591 | ok | zym |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.861910 | 10.459255 | 0.7517 | ok | zym |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041648 | 0.082874 | 0.5025 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.282776 | 1.145953 | 0.2468 | ok | zym |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.911656 | 1.947054 | 0.9818 | ok | zym |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003937 | 0.007624 | 0.5164 | ok | zym |
| rules_expand | `{"d":12,"vars":4}` | 0.151071 | 0.355972 | 0.4244 | ok | zym |
| rules_expand | `{"d":8,"vars":4}` | 0.061044 | 0.123059 | 0.4961 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.102591 | 0.206604 | 0.4966 | ok | zym |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.093675 | 0.191467 | 0.4892 | ok | zym |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052729 | 0.108783 | 0.4847 | ok | zym |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.395746 | 0.900385 | 0.4395 | ok | zym |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.687661 | 4.347569 | 0.3882 | ok | zym |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005360 | 0.010740 | 0.4991 | ok | zym |
| solve_univar | `{"eq":"exp_log"}` | 0.005580 | 0.011301 | 0.4938 | ok | zym |
| solve_univar | `{"eq":"factored5"}` | 0.024125 | 0.045845 | 0.5262 | ok | zym |
| solve_univar | `{"eq":"quad"}` | 0.006502 | 0.013866 | 0.4689 | ok | zym |
| univar_mul_z | `{"len":100}` | 0.002715 | 0.006392 | 0.4247 | ok | zym |
| univar_mul_z | `{"len":2000}` | 0.068277 | 0.141354 | 0.4830 | ok | zym |
| univar_mul_z | `{"len":500}` | 0.016822 | 0.034724 | 0.4844 | ok | zym |
| bigint_mul | `{"bits":1024}` | 0.000210 | 0.000411 | 0.5109 | ok | zym-1t |
| bigint_mul | `{"bits":131072}` | 0.430631 | 0.851074 | 0.5060 | ok | zym-1t |
| bigint_mul | `{"bits":16384}` | 0.018975 | 0.037690 | 0.5034 | ok | zym-1t |
| det_z | `{"n":128}` | 23.402469 | 46.696379 | 0.5012 | ok | zym-1t |
| det_z | `{"n":16}` | 0.039213 | 0.078126 | 0.5019 | ok | zym-1t |
| det_z | `{"n":32}` | 0.446811 | 0.963082 | 0.4639 | ok | zym-1t |
| det_z | `{"n":48}` | 1.378313 | 3.032182 | 0.4546 | ok | zym-1t |
| det_z | `{"n":64}` | 2.375739 | 5.147477 | 0.4615 | ok | zym-1t |
| det_z | `{"n":8}` | 0.002374 | 0.004538 | 0.5231 | ok | zym-1t |
| det_z | `{"n":96}` | 11.442904 | 22.708968 | 0.5039 | ok | zym-1t |
| diff_nested | `{"order":1,"var":"x"}` | 0.002625 | 0.005059 | 0.5189 | ok | zym-1t |
| diff_nested | `{"order":2,"var":"x"}` | 0.009748 | 0.018284 | 0.5331 | ok | zym-1t |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.693089 | 1.921145 | 0.3608 | ok | zym-1t |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.206084 | 5.192413 | 0.4249 | ok | zym-1t |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.619985 | 13.114877 | 0.4285 | ok | zym-1t |
| fateman_z | `{"d":8,"in_terms":495}` | 0.246769 | 0.631395 | 0.3908 | ok | zym-1t |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.937794 | 3.949750 | 0.2374 | ok | zym-1t |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10.993100 | 47.478274 | 0.2315 | ok | zym-1t |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 77.481892 | 331.849434 | 0.2335 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.364750 | 8.179803 | 0.5336 | ok | zym-1t |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.273991 | 5.625641 | 0.4042 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.110916 | 0.221412 | 0.5009 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 0.047068 | 0.091390 | 0.5150 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 0.102391 | 0.206805 | 0.4951 | ok | zym-1t |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.036138 | 0.073136 | 0.4941 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.826950 | 93.161041 | 0.4704 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.352475 | 19.116457 | 0.3846 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.041858 | 0.082644 | 0.5065 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.751057 | 5.511476 | 0.4992 | ok | zym-1t |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.771995 | 2.504681 | 0.7075 | ok | zym-1t |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003867 | 0.007904 | 0.4892 | ok | zym-1t |
| rules_expand | `{"d":12,"vars":4}` | 0.153245 | 0.347988 | 0.4404 | ok | zym-1t |
| rules_expand | `{"d":8,"vars":4}` | 0.060473 | 0.123139 | 0.4911 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 0.103342 | 0.215321 | 0.4799 | ok | zym-1t |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 0.093094 | 0.194613 | 0.4784 | ok | zym-1t |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052357 | 0.105797 | 0.4949 | ok | zym-1t |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.389865 | 0.781734 | 0.4987 | ok | zym-1t |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.704691 | 3.416799 | 0.4989 | ok | zym-1t |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.005350 | 0.010730 | 0.4986 | ok | zym-1t |
| solve_univar | `{"eq":"exp_log"}` | 0.005671 | 0.011271 | 0.5031 | ok | zym-1t |
| solve_univar | `{"eq":"factored5"}` | 0.024636 | 0.046116 | 0.5342 | ok | zym-1t |
| solve_univar | `{"eq":"quad"}` | 0.006602 | 0.014187 | 0.4654 | ok | zym-1t |
| univar_mul_z | `{"len":100}` | 0.002725 | 0.006542 | 0.4165 | ok | zym-1t |
| univar_mul_z | `{"len":2000}` | 0.068637 | 0.145180 | 0.4728 | ok | zym-1t |
| univar_mul_z | `{"len":500}` | 0.016912 | 0.034704 | 0.4873 | ok | zym-1t |

## Memory (/usr/bin/time -v peak RSS)

| case | peak_rss_mb | limit_mb | status | detail |
|---|---|---|---|---|
| audit_algebra_leak | 8.88 | 128 | pass | path=benchmarks/compare/results-zv3/memory/audit_algebra_leak.time; tag=mem-audit_algebra_leak; peak_source=/usr/bin/time -v; jsonl_records=6; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_algebra_leak --reps-scale 0.2 --only-case audit_algebra_leak |
| audit_rules_leak | 10.97 | 64 | pass | path=benchmarks/compare/results-zv3/memory/audit_rules_leak.time; tag=mem-audit_rules_leak; peak_source=/usr/bin/time -v; jsonl_records=24; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-audit_rules_leak --reps-scale 0.2 --only-case audit_rules_leak |
| det_z | 9.53 | none | info | path=benchmarks/compare/results-zv3/memory/det_z.time; tag=mem-det_z; peak_source=/usr/bin/time -v; jsonl_records=7; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-det_z --reps-scale 0.2 --only-case det_z |
| factor_mpoly | 6.20 | none | info | path=benchmarks/compare/results-zv3/memory/factor_mpoly.time; tag=mem-factor_mpoly; peak_source=/usr/bin/time -v; jsonl_records=2; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_mpoly --reps-scale 0.2 --only-case factor_mpoly |
| factor_z | 5.69 | none | info | path=benchmarks/compare/results-zv3/memory/factor_z.time; tag=mem-factor_z; peak_source=/usr/bin/time -v; jsonl_records=4; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-factor_z --reps-scale 0.2 --only-case factor_z |
| fateman_zp | 32.63 | 45 | pass | path=benchmarks/compare/results-zv3/memory/fateman_zp.time; tag=mem-fateman_zp; peak_source=/usr/bin/time -v; jsonl_records=3; command=/home/todd/Code/zym/target/release/examples/cross_bench --tag mem-fateman_zp --reps-scale 0.2 --only-case fateman_zp |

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
| solve_inequality | true | 0 | 4879 | 0 | n/a | 40 | pass | lib=zym; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |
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
| solve_inequality | true | 0 | 4879 | 0 | n/a | 40 | pass | lib=zym-1t; case=audit_rules_leak; source=full; managed=true; vary=True; calls=1000; base_big_delta=0 |

## Health

| check | status | detail |
|---|---|---|
| baseline_p42 | pass | 9 baseline files present |
| case_coverage | pass | every Phase 4.2 full-suite case for zym/zym-1t is present |
| checksum_verification | pass | records=792 groups=171 mismatches=0 mismatch_keys=0 unverified=0 skipped=151 isolated_mismatches=0 |
| isolated_checksum_verification | pass | records=2535 groups=91 mismatches=0 unverified=0 skipped=96; last run per tag wins |
| drift_evidence | pass | rows=4 start=3.058789 end=4.113398 |
| evidence_parse | pass | no malformed JSONL/TSV rows |
| isolated_run_coverage | pass | min_attempts=5 max_attempts=5; attempt_groups=507 measured_groups=411 gate_sides=34/34 with >= 5 measured runs |
| kernel_integrity | pass | checked=146 changed=0 added=0 removed=0 |
| leak_audit | pass | rows=60 managed=30 all managed base_big_delta=0 |
| maxres_threshold | pass | checked_legs=24 all within per-case limits (deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)) |
| memory_evidence | pass | time_files=6 jsonl_files=6 rows=6 |
| memory_fateman_zp | pass | peaks=8.88 MB, 10.97 MB, 32.63 MB limit=45 MB |
| verification_md | pass | reported_records=792 reported_groups=171 reported_mismatches=0 reported_unverified=0 computed_records=792 computed_groups=171 computed_mismatches=0 computed_unverified=0 |
| workspace_md | pass | benchmarks/compare/results-zv3/workspace.md: 6 status row(s) |
| cargo-test-workspace-release | pass | cargo test --workspace --release: **PASS** (exit 0) |
| cargo-check-workspace-all-targets | pass | cargo check --workspace --all-targets: **PASS** (exit 0); warnings=**0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0) |
| cargo-fmt-all-check | pass | cargo fmt --all --check: **PASS** (exit 0) |
| wasm32-no-default-features-check | pass | wasm32 no-default-features check: **PASS** (exit 0) |
| cargo-bench-bench-p0-arena-intern | pass | cargo bench --bench p0_arena_intern: **PASS** (exit 0; zero-allocation assertions did not panic) |
| overall | pass | overall: **PASS** — every gate succeeded. |

## Drift

| label | ms |
|---|---|
| start | 3.058789 |
| end | 3.062947 |
| final-start | 3.513406 |
| final-end | 4.113398 |

end/start = 1.3448 (start=start, end=final-end)

## Flags

| id | kind | detail |
|---|---|---|
| gate-regression-g10 | gate_regression | G10 diff_nested {"order":2,"var":"x"}: current ratio 1.1830 vs p42 1.0016 (p42 isolated zym + p42 full ref); >15% slower but still passing |
| case-regression-jit-eval-large-dag-phase-compile-variant-scalar-zym-1t | case_regression | full-suite zym-1t jit_eval_large_dag {"phase":"compile","variant":"scalar"}: current=0.092822 ms baseline=0.072485 ms ratio=1.2806 > 1.15 |
| case-regression-jit-eval-medium-n-pts-1000000-phase-eval-tier-gpu-f32-zym-1t | case_regression | full-suite zym-1t jit_eval_medium {"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}: current=18.246746 ms baseline=10.260749 ms ratio=1.7783 > 1.15 |
| case-regression-solve-univar-eq-factored5-zym-1t | case_regression | full-suite zym-1t solve_univar {"eq":"factored5"}: current=0.089196 ms baseline=0.060984 ms ratio=1.4626 > 1.15 |
| case-regression-solve-univar-eq-quad-zym-1t | case_regression | full-suite zym-1t solve_univar {"eq":"quad"}: current=0.030617 ms baseline=0.024496 ms ratio=1.2499 > 1.15 |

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
| `benchmarks/compare/results-zv3/*.jsonl` | found | 8 file(s): benchmarks/compare/results-zv3/flint.jsonl, benchmarks/compare/results-zv3/gmpy2.jsonl, benchmarks/compare/results-zv3/numpy.jsonl, benchmarks/compare/results-zv3/symbolica.jsonl, benchmarks/compare/results-zv3/symengine.jsonl, benchmarks/compare/results-zv3/sympy.jsonl, benchmarks/compare/results-zv3/zym-1t.jsonl, benchmarks/compare/results-zv3/zym.jsonl; records=792 |
| `benchmarks/compare/results-zv3-isolated/*.jsonl` | found | 1120 file(s): benchmarks/compare/results-zv3-isolated/flint.ac_replace_sum.run1.jsonl, benchmarks/compare/results-zv3-isolated/flint.ac_replace_sum.run2.jsonl, benchmarks/compare/results-zv3-isolated/flint.ac_replace_sum.run3.jsonl, benchmarks/compare/results-zv3-isolated/flint.ac_replace_sum.run4.jsonl, benchmarks/compare/results-zv3-isolated/flint.ac_replace_sum.run5.jsonl, benchmarks/compare/results-zv3-isolated/flint.bigint_mul.run1.jsonl, benchmarks/compare/results-zv3-isolated/flint.bigint_mul.run2.jsonl, benchmarks/compare/results-zv3-isolated/flint.bigint_mul.run3.jsonl ...; records=2535 |
| `benchmarks/compare/results-zv3/memory/*.jsonl` | found | 6 file(s): benchmarks/compare/results-zv3/memory/audit_algebra_leak.jsonl, benchmarks/compare/results-zv3/memory/audit_rules_leak.jsonl, benchmarks/compare/results-zv3/memory/det_z.jsonl, benchmarks/compare/results-zv3/memory/factor_mpoly.jsonl, benchmarks/compare/results-zv3/memory/factor_z.jsonl, benchmarks/compare/results-zv3/memory/fateman_zp.jsonl; records=46 |
| `benchmarks/compare/results-zv3/memory/*.time` | found | 6 file(s): benchmarks/compare/results-zv3/memory/audit_algebra_leak.time, benchmarks/compare/results-zv3/memory/audit_rules_leak.time, benchmarks/compare/results-zv3/memory/det_z.time, benchmarks/compare/results-zv3/memory/factor_mpoly.time, benchmarks/compare/results-zv3/memory/factor_z.time, benchmarks/compare/results-zv3/memory/fateman_zp.time |
| `benchmarks/compare/results-zv3/drift.tsv` | found | file present |
| `benchmarks/compare/results-zv3/workspace.md` | found | file present |
| `benchmarks/compare/results-zv3/verification.md` | found | file present |
| `benchmarks/compare/results-zv3/kernel-hashes-before.txt` | found | file present |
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
