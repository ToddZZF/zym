# zym vs Symbolica — post-fix re-measurement

Symbolica is single-threaded here; `zym-1t` is the like-for-like column.
Ratios are zym / Symbolica (lower is better); `win` means zym is faster.

## Phase 5A/5B workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 28.4 µs | 28.4 µs | 688.7 µs | 0.04× | 0.04× | verified |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 14.4 µs | 14.4 µs | 266.6 µs | 0.05× | 0.05× | verified |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 111.2 µs | 113.8 µs | 479.1 µs | 0.24× | 0.23× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 12.3 µs | 12.2 µs | 50.8 µs | 0.24× | 0.24× | verified |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 213.0 µs | 212.4 µs | 820.0 µs | 0.26× | 0.26× | verified |
| rules_apart | `{"p":0,"variant":"a2"}` | 16.1 µs | 15.9 µs | 58.3 µs | 0.27× | 0.28× | verified |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 5.019 µs | 4.959 µs | 17.2 µs | 0.29× | 0.29× | verified |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 530.4 µs | 514.8 µs | 1.41 ms | 0.37× | 0.38× | verified |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 82.3 µs | 79.8 µs | 170.1 µs | 0.47× | 0.48× | verified |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 421.7 µs | 426.4 µs | 842.1 µs | 0.51× | 0.50× | verified |
| rules_apart | `{"p":0,"variant":"a1"}` | 24.8 µs | 24.6 µs | 47.9 µs | 0.51× | 0.52× | verified |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 23.2 µs | 23.2 µs | 40.8 µs | 0.57× | 0.57× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 171.2 µs | 170.8 µs | 283.3 µs | 0.60× | 0.60× | verified |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 77.1 µs | 75.7 µs | 119.0 µs | 0.64× | 0.65× | verified |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 1.273 µs | 1.303 µs | 1.603 µs | 0.81× | 0.79× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 33.7 µs | 33.8 µs | 38.3 µs | 0.88× | 0.88× | verified |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 29.8 µs | 29.8 µs | 31.8 µs | 0.94× | 0.94× | verified |
| rules_together | `{"p":0,"variant":"four_terms"}` | 20.7 µs | 20.8 µs | 21.6 µs | 0.96× | 0.96× | verified |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 6.192 µs | 6.171 µs | 6.092 µs | 1.01× | 1.02× | verified |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 21.7 µs | 21.6 µs | 19.3 µs | 1.12× | 1.12× | verified |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 1.042 µs | 1.072 µs | 0.951 µs | 1.13× | 1.10× | verified |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.732 µs | 0.761 µs | 0.592 µs | 1.29× | 1.24× | verified |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 126.8 µs | 126.7 µs | 87.0 µs | 1.46× | 1.46× | verified |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 44.0 µs | 45.1 µs | 28.6 µs | 1.57× | 1.54× | verified |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 39.5 µs | 39.2 µs | 24.5 µs | 1.60× | 1.61× | verified |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 130.0 µs | 129.1 µs | 38.3 µs | 3.37× | 3.39× | verified |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 36.7 µs | 37.4 µs | 10.3 µs | 3.64× | 3.57× | verified |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 137.6 µs | 135.9 µs | 19.3 µs | 7.06× | 7.15× | verified |

- zym-1t: 18/28 cases faster; geomean 0.659×; best 0.041×; worst 7.06×.
- zym 16t: 18/28 cases faster; geomean 0.659×; best 0.041×; worst 7.15×.

## Legacy and Phase 4 workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.030 µs | 0.030 µs | 121.0 µs | 0.00× | 0.00× | verified |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 111.0 µs | 110.9 µs | 2.81 ms | 0.04× | 0.04× | verified |
| univar_mul_z | `{"len":2000}` | 68.3 µs | 68.6 µs | 1.17 ms | 0.06× | 0.06× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 102.6 µs | 103.3 µs | 1.63 ms | 0.06× | 0.06× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 93.7 µs | 93.1 µs | 1.43 ms | 0.07× | 0.07× | verified |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 471.1 µs | 472.6 µs | 5.88 ms | 0.08× | 0.08× | verified |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 3.937 µs | 3.867 µs | 48.0 µs | 0.08× | 0.08× | verified |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.52 ms | 77.48 ms | 692.60 ms | 0.11× | 0.02× | verified |
| univar_mul_z | `{"len":500}` | 16.8 µs | 16.9 µs | 78.3 µs | 0.22× | 0.21× | verified |
| solve_univar | `{"eq":"quad"}` | 6.502 µs | 6.602 µs | 29.2 µs | 0.23× | 0.22× | verified |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 697.7 µs | 704.9 µs | 3.01 ms | 0.23× | 0.23× | verified |
| solve_univar | `{"eq":"factored5"}` | 24.1 µs | 24.6 µs | 79.9 µs | 0.31× | 0.30× | verified |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 282.8 µs | 2.75 ms | 7.01 ms | 0.39× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 41.6 µs | 41.9 µs | 106.5 µs | 0.39× | 0.39× | verified |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.33 ms | 43.83 ms | 107.96 ms | 0.41× | 0.04× | verified |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 15.93 ms | 43.57 ms | 106.05 ms | 0.41× | 0.15× | verified |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 25.6 µs | 25.5 µs | 58.2 µs | 0.44× | 0.44× | verified |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 458.3 µs | 457.9 µs | 993.0 µs | 0.46× | 0.46× | verified |
| univar_mul_z | `{"len":100}` | 2.715 µs | 2.725 µs | 5.691 µs | 0.48× | 0.48× | verified |
| rules_expand | `{"d":12,"vars":4}` | 151.1 µs | 153.2 µs | 236.5 µs | 0.65× | 0.64× | verified |
| jacobian_5var | `{"entries":25,"vars":5}` | 31.2 µs | 31.0 µs | 40.4 µs | 0.77× | 0.77× | verified |
| rules_expand | `{"d":8,"vars":4}` | 61.0 µs | 60.5 µs | 74.8 µs | 0.81× | 0.82× | verified |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 34.7 µs | 34.4 µs | 40.6 µs | 0.85× | 0.85× | verified |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.80 ms | 10.99 ms | 11.43 ms | 0.96× | 0.24× | verified |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 472.9 µs | 4.36 ms | 4.48 ms | 0.98× | 0.11× | verified |
| diff_nested | `{"order":2,"var":"x"}` | 10.0 µs | 9.748 µs | 8.486 µs | 1.15× | 1.18× | verified |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 961.5 µs | 937.8 µs | 806.3 µs | 1.16× | 1.19× | verified |
| diff_nested | `{"order":1,"var":"x"}` | 2.766 µs | 2.625 µs | 2.254 µs | 1.16× | 1.23× | verified |
| fateman_z | `{"d":12,"in_terms":1820}` | 698.9 µs | 2.21 ms | 1.72 ms | 1.28× | 0.41× | verified |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.37 ms | 5.62 ms | 4.25 ms | 1.32× | 0.32× | verified |
| fateman_z | `{"d":10,"in_terms":1001}` | 310.1 µs | 693.1 µs | 489.4 µs | 1.42× | 0.63× | verified |
| fateman_z | `{"d":8,"in_terms":495}` | 113.6 µs | 246.8 µs | 158.2 µs | 1.56× | 0.72× | verified |
| rules_cancel | `{"deg":6,"vars":3}` | 18.4 µs | 18.2 µs | 10.9 µs | 1.67× | 1.69× | verified |

- zym-1t: 25/33 cases faster; geomean 0.320×; best 0.000×; worst 1.67×.
- zym 16t: 29/33 cases faster; geomean 0.203×; best 0.000×; worst 1.69×.

## Post-fix vs pre-fix performance (same harness, same host)

Ratio = post-fix / pre-fix min_ms from the full suite (lower is faster). Rows above 1.15× are possible fix costs; rows below 0.87× are wins.

| lib | case | params | pre | post | post/pre |
|---|---|---|---:|---:|---:|
| zym | factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 217.3 µs | 579.5 µs | 2.67× |
| zym-1t | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 7.02 ms | 18.25 ms | 2.60× |
| zym-1t | jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 38.7 µs | 92.8 µs | 2.40× |
| zym-1t | solve_univar | `{"eq":"quad"}` | 13.9 µs | 30.6 µs | 2.20× |
| zym | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 280.4 µs | 592.4 µs | 2.11× |
| zym | ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 478.0 µs | 976.3 µs | 2.04× |
| zym-1t | solve_univar | `{"eq":"factored5"}` | 43.8 µs | 89.2 µs | 2.03× |
| zym | bigint_mul | `{"bits":1024}` | 0.210 µs | 0.421 µs | 2.00× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 252.4 µs | 500.2 µs | 1.98× |
| zym | squarefree_z | `{"repeat":2,"vars":2}` | 11.0 µs | 21.8 µs | 1.98× |
| zym-1t | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.05 ms | 3.82 ms | 1.86× |
| zym-1t | jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 114.8 µs | 179.1 µs | 1.56× |
| zym | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.41 ms | 2.08 ms | 1.48× |
| zym-1t | solve_univar | `{"eq":"exp_log"}` | 8.075 µs | 11.2 µs | 1.38× |
| zym-1t | factor_z | `{"p":0,"variant":"non_monic_prod"}` | 63.2 µs | 87.3 µs | 1.38× |
| zym-1t | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 122.5 µs | 162.8 µs | 1.33× |
| zym | rules_collect | `{"p":0,"variant":"three_var_50"}` | 103.7 µs | 137.7 µs | 1.33× |
| zym | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.90 ms | 2.47 ms | 1.30× |
| zym | solve_univar | `{"eq":"quad"}` | 18.3 µs | 23.8 µs | 1.30× |
| zym | rules_expand | `{"d":12,"vars":4}` | 205.1 µs | 265.2 µs | 1.29× |
| zym | rank_z | `{"cols":96,"rows":64}` | 4.62 ms | 5.92 ms | 1.28× |
| zym-1t | nullspace_z | `{"cols":64,"rows":32}` | 1.80 ms | 2.29 ms | 1.27× |
| zym | rules_together | `{"p":0,"variant":"four_terms"}` | 24.3 µs | 30.7 µs | 1.26× |
| zym-1t | jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 27.09 ms | 33.32 ms | 1.23× |
| zym | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 192.4 µs | 230.9 µs | 1.20× |
| zym | ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 740.4 µs | 883.0 µs | 1.19× |
| zym | trig_identities_batch | `{"func":"fu","n":10}` | 1.30 ms | 1.52 ms | 1.17× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":false}` | 2.68 ms | 3.13 ms | 1.17× |
| zym-1t | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.46 ms | 1.70 ms | 1.17× |
| zym-1t | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 155.0 µs | 180.6 µs | 1.16× |
| zym | trig_nested | `{"func":"fu"}` | 388.2 µs | 450.0 µs | 1.16× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 3.93 ms | 4.54 ms | 1.16× |
| zym | bigint_mul | `{"bits":131072}` | 242.8 µs | 280.2 µs | 1.15× |
| zym | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 9.36 ms | 8.12 ms | 0.87× |
| zym | rules_cancel | `{"deg":6,"vars":3}` | 97.9 µs | 84.7 µs | 0.87× |
| zym | solve_inequality | `{"p":0,"variant":"quintic"}` | 16.3 µs | 14.0 µs | 0.86× |
| zym | jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 17.73 ms | 14.96 ms | 0.84× |
| zym-1t | discriminant_z | `{"p":0,"variant":"deg6"}` | 0.872 µs | 0.731 µs | 0.84× |
| zym-1t | discriminant_z | `{"p":0,"variant":"deg8"}` | 1.232 µs | 1.021 µs | 0.83× |
| zym | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 136.2 µs | 112.8 µs | 0.83× |

- 342 (lib, case, params) pairs compared; geomean 0.976×; 79 rows outside [0.87, 1.15].

## Fix cost, drift-normalised (ratio-to-Symbolica, isolated best-of-five)

Ratio-of-ratios = (zym/Symbolica post) / (zym/Symbolica pre). This cancels host drift because both sides are measured against Symbolica in the same window. 1.00 means the fix cost nothing relative to the reference; >1.15 is a measurable slowdown, <0.87 a win.

| lib | case | params | pre zym/Sym | post zym/Sym | ratio-of-ratios |
|---|---|---|---:|---:|---:|
| zym | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 3.72× | 0.23× | 0.06× |
| zym-1t | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 3.69× | 0.24× | 0.06× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 3.13× | 0.60× | 0.19× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 3.11× | 0.60× | 0.19× |
| zym | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 3.72× | 1.54× | 0.41× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 2.09× | 0.88× | 0.42× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 2.08× | 0.88× | 0.42× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 3.71× | 1.57× | 0.42× |
| zym-1t | factor_z | `{"p":0,"variant":"non_monic_prod"}` | 2.43× | 1.60× | 0.66× |
| zym | factor_z | `{"p":0,"variant":"non_monic_prod"}` | 2.37× | 1.61× | 0.68× |
| zym | fateman_z | `{"d":10,"in_terms":1001}` | 0.88× | 0.63× | 0.72× |
| zym-1t | numerical_roots | `{"p":0,"variant":"deg20"}` | 1.19× | 0.94× | 0.79× |
| zym | numerical_roots | `{"p":0,"variant":"deg20"}` | 1.19× | 0.94× | 0.79× |
| zym-1t | numerical_roots | `{"p":0,"variant":"deg10"}` | 1.27× | 1.01× | 0.80× |
| zym | numerical_roots | `{"p":0,"variant":"deg10"}` | 1.27× | 1.02× | 0.80× |
| zym | resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.95× | 0.79× | 0.84× |
| zym-1t | discriminant_z | `{"p":0,"variant":"deg6"}` | 1.49× | 1.29× | 0.86× |
| zym | discriminant_z | `{"p":0,"variant":"deg8"}` | 1.27× | 1.10× | 0.86× |
| zym-1t | resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.93× | 0.81× | 0.88× |
| zym-1t | discriminant_z | `{"p":0,"variant":"deg8"}` | 1.28× | 1.13× | 0.88× |
| zym | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.05× | 0.04× | 0.89× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 1.64× | 1.46× | 0.89× |
| zym | discriminant_z | `{"p":0,"variant":"deg6"}` | 1.38× | 1.24× | 0.90× |
| zym | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 1.61× | 1.46× | 0.91× |
| zym | rules_together | `{"p":0,"variant":"four_terms"}` | 1.04× | 0.96× | 0.92× |

- 90 cases; geomean 0.835×; 0 slower than 1.15×, 18 better than 0.87×.

## Post-fix leak and memory checks

- 30 managed leak-audit rows; 0 with a non-zero `base_big` delta; worst `fu` delta=0.
- peak RSS `audit_algebra_leak`: 8.88 MB
- peak RSS `audit_rules_leak`: 10.97 MB
- peak RSS `det_z`: 9.53 MB
- peak RSS `factor_mpoly`: 6.20 MB
- peak RSS `factor_z`: 5.69 MB
- peak RSS `fateman_zp`: 32.63 MB

