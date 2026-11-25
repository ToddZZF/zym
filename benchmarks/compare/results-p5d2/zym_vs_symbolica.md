# zym vs Symbolica — post-fix re-measurement

Symbolica is single-threaded here; `zym-1t` is the like-for-like column.
Ratios are zym / Symbolica (lower is better); `win` means zym is faster.

## Phase 5A/5B workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 10.0 µs | 10.0 µs | 3.27 ms | 0.00× | 0.00× | verified |
| calc_series | `{"variant":"exp_sin_12"}` | 10.3 µs | 10.3 µs | 2.71 ms | 0.00× | 0.00× | verified |
| calc_series | `{"variant":"tan_16"}` | 13.2 µs | 13.3 µs | 688.5 µs | 0.02× | 0.02× | verified |
| calc_series | `{"variant":"log_cos_12"}` | 7.083 µs | 7.033 µs | 327.4 µs | 0.02× | 0.02× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 25.9 µs | 25.5 µs | 731.3 µs | 0.03× | 0.04× | verified |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 10.2 µs | 10.0 µs | 258.1 µs | 0.04× | 0.04× | verified |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 12.0 µs | 12.3 µs | 263.1 µs | 0.05× | 0.05× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 9.467 µs | 9.417 µs | 48.5 µs | 0.19× | 0.20× | verified |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 201.5 µs | 198.4 µs | 810.4 µs | 0.24× | 0.25× | verified |
| rules_apart | `{"p":0,"variant":"a2"}` | 14.5 µs | 14.3 µs | 56.8 µs | 0.25× | 0.26× | verified |
| calc_series | `{"variant":"symbolic_param_8"}` | 19.9 µs | 20.2 µs | 76.3 µs | 0.27× | 0.26× | verified |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 5.010 µs | 5.050 µs | 16.8 µs | 0.30× | 0.30× | verified |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 491.3 µs | 491.4 µs | 1.41 ms | 0.35× | 0.35× | verified |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 109.2 µs | 109.3 µs | 278.6 µs | 0.39× | 0.39× | verified |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 73.5 µs | 73.0 µs | 178.3 µs | 0.41× | 0.41× | verified |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 397.6 µs | 399.2 µs | 941.8 µs | 0.42× | 0.42× | verified |
| rules_apart | `{"p":0,"variant":"a1"}` | 22.1 µs | 22.2 µs | 48.1 µs | 0.46× | 0.46× | verified |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 23.3 µs | 23.2 µs | 42.6 µs | 0.54× | 0.55× | verified |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 66.9 µs | 66.1 µs | 119.1 µs | 0.56× | 0.56× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 168.0 µs | 168.6 µs | 284.8 µs | 0.59× | 0.59× | verified |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 1.243 µs | 1.202 µs | 1.523 µs | 0.79× | 0.82× | verified |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 8.085 µs | 8.185 µs | 10.1 µs | 0.81× | 0.80× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 33.2 µs | 33.5 µs | 38.0 µs | 0.88× | 0.87× | verified |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 29.9 µs | 29.9 µs | 31.7 µs | 0.94× | 0.94× | verified |
| rules_together | `{"p":0,"variant":"four_terms"}` | 19.6 µs | 19.2 µs | 20.0 µs | 0.96× | 0.98× | verified |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 6.171 µs | 6.171 µs | 6.061 µs | 1.02× | 1.02× | verified |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 125.4 µs | 128.3 µs | 122.2 µs | 1.05× | 1.03× | verified |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 1.042 µs | 1.041 µs | 0.961 µs | 1.08× | 1.08× | verified |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.712 µs | 0.721 µs | 0.601 µs | 1.20× | 1.18× | verified |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 22.3 µs | 22.6 µs | 18.7 µs | 1.21× | 1.20× | verified |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 36.3 µs | 36.6 µs | 29.9 µs | 1.23× | 1.21× | verified |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 51.5 µs | 50.9 µs | 38.2 µs | 1.33× | 1.35× | verified |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 37.9 µs | 38.0 µs | 23.6 µs | 1.61× | 1.60× | verified |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 35.0 µs | 34.7 µs | 19.2 µs | 1.80× | 1.82× | verified |

- zym-1t: 25/34 cases faster; geomean 0.303×; best 0.003×; worst 1.80×.
- zym 16t: 25/34 cases faster; geomean 0.303×; best 0.003×; worst 1.82×.

## Legacy and Phase 4 workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.030 µs | 0.030 µs | 127.6 µs | 0.00× | 0.00× | verified |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 110.7 µs | 111.6 µs | 2.81 ms | 0.04× | 0.04× | verified |
| univar_mul_z | `{"len":2000}` | 69.0 µs | 68.5 µs | 1.15 ms | 0.06× | 0.06× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 104.0 µs | 104.2 µs | 1.71 ms | 0.06× | 0.06× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 94.5 µs | 95.2 µs | 1.48 ms | 0.06× | 0.06× | verified |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 480.4 µs | 484.1 µs | 6.73 ms | 0.07× | 0.07× | verified |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 3.957 µs | 4.007 µs | 48.2 µs | 0.08× | 0.08× | verified |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.18 ms | 78.18 ms | 707.74 ms | 0.11× | 0.02× | verified |
| solve_univar | `{"eq":"quad"}` | 4.759 µs | 4.659 µs | 28.0 µs | 0.17× | 0.17× | verified |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 716.0 µs | 721.3 µs | 3.30 ms | 0.22× | 0.22× | verified |
| univar_mul_z | `{"len":500}` | 17.0 µs | 16.8 µs | 76.7 µs | 0.22× | 0.22× | verified |
| solve_univar | `{"eq":"factored5"}` | 19.2 µs | 19.3 µs | 78.3 µs | 0.25× | 0.25× | verified |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 16.8 µs | 16.8 µs | 57.6 µs | 0.29× | 0.29× | verified |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 11.0 µs | 10.9 µs | 31.4 µs | 0.35× | 0.35× | verified |
| groebner_q | `{"variant":"cyclic4_q"}` | 12.6 µs | 12.7 µs | 36.2 µs | 0.35× | 0.35× | verified |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 314.3 µs | 2.77 ms | 7.18 ms | 0.39× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 42.1 µs | 42.1 µs | 106.5 µs | 0.40× | 0.40× | verified |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.53 ms | 43.52 ms | 109.65 ms | 0.40× | 0.04× | verified |
| groebner_q | `{"variant":"katsura3_q"}` | 38.0 µs | 37.8 µs | 92.9 µs | 0.41× | 0.41× | verified |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.09 ms | 45.67 ms | 112.14 ms | 0.41× | 0.14× | verified |
| univar_mul_z | `{"len":100}` | 2.725 µs | 2.685 µs | 5.731 µs | 0.47× | 0.48× | verified |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 490.4 µs | 492.5 µs | 1.05 ms | 0.47× | 0.47× | verified |
| rules_expand | `{"d":12,"vars":4}` | 147.1 µs | 150.1 µs | 248.8 µs | 0.60× | 0.59× | verified |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 28.2 µs | 28.6 µs | 40.1 µs | 0.71× | 0.70× | verified |
| rules_expand | `{"d":8,"vars":4}` | 59.0 µs | 58.7 µs | 77.1 µs | 0.76× | 0.76× | verified |
| jacobian_5var | `{"entries":25,"vars":5}` | 31.3 µs | 31.5 µs | 40.7 µs | 0.77× | 0.77× | verified |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 161.4 µs | 164.2 µs | 192.8 µs | 0.85× | 0.84× | verified |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 3.05 ms | 11.22 ms | 12.07 ms | 0.93× | 0.25× | verified |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 452.0 µs | 4.30 ms | 4.51 ms | 0.95× | 0.10× | verified |
| diff_nested | `{"order":2,"var":"x"}` | 9.718 µs | 9.728 µs | 8.616 µs | 1.13× | 1.13× | verified |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 943.2 µs | 937.6 µs | 816.3 µs | 1.15× | 1.16× | verified |
| diff_nested | `{"order":1,"var":"x"}` | 2.755 µs | 2.705 µs | 2.324 µs | 1.16× | 1.19× | verified |
| rules_cancel | `{"deg":6,"vars":3}` | 13.0 µs | 12.8 µs | 10.3 µs | 1.24× | 1.26× | verified |
| fateman_z | `{"d":12,"in_terms":1820}` | 715.9 µs | 2.21 ms | 1.64 ms | 1.34× | 0.44× | verified |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.30 ms | 5.98 ms | 4.39 ms | 1.36× | 0.30× | verified |
| fateman_z | `{"d":10,"in_terms":1001}` | 323.1 µs | 703.1 µs | 451.4 µs | 1.56× | 0.72× | verified |
| fateman_z | `{"d":8,"in_terms":495}` | 113.2 µs | 228.6 µs | 139.0 µs | 1.64× | 0.81× | verified |

- zym-1t: 29/37 cases faster; geomean 0.318×; best 0.000×; worst 1.64×.
- zym 16t: 33/37 cases faster; geomean 0.212×; best 0.000×; worst 1.26×.

## Post-fix vs pre-fix performance (same harness, same host)

Ratio = post-fix / pre-fix min_ms from the full suite (lower is faster). Rows above 1.15× are possible fix costs; rows below 0.87× are wins.

| lib | case | params | pre | post | post/pre |
|---|---|---|---:|---:|---:|
| zym | inv_z | `{"n":32}` | 1.94 ms | 3.98 ms | 2.05× |
| zym-1t | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 158.4 µs | 321.2 µs | 2.03× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 52.5 µs | 101.5 µs | 1.93× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 11.8 µs | 22.2 µs | 1.89× |
| zym | solve_q_multi | `{"n":64,"rhs_cols":64}` | 3.60 ms | 6.69 ms | 1.86× |
| zym | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.01 ms | 9.90 ms | 1.65× |
| zym | audit_algebra_leak | `{"calls":1000,"managed":true,"op":"resultant","vary":true}` | 4.07 ms | 6.56 ms | 1.61× |
| zym | solve_univar | `{"eq":"exp_log"}` | 7.734 µs | 12.5 µs | 1.61× |
| zym | solve_q_multi | `{"n":32,"rhs_cols":32}` | 2.32 ms | 3.64 ms | 1.57× |
| zym-1t | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 114.2 µs | 160.3 µs | 1.40× |
| zym-1t | calc_integrate | `{"variant":"ibp_x2_sin"}` | 36.6 µs | 51.1 µs | 1.40× |
| zym | solve_univar | `{"eq":"factored5"}` | 21.3 µs | 28.6 µs | 1.34× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.52 ms | 6.02 ms | 1.33× |
| zym | det_z | `{"n":32}` | 170.5 µs | 225.8 µs | 1.32× |
| zym-1t | sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 455.04 ms | 601.35 ms | 1.32× |
| zym | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 479.7 µs | 627.2 µs | 1.31× |
| zym-1t | solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 13.1 µs | 17.1 µs | 1.30× |
| zym | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.93 ms | 2.46 ms | 1.27× |
| zym | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.39 ms | 5.47 ms | 1.25× |
| zym-1t | jit_bode_50stage | `{"nodes":50,"phase":"compile"}` | 43.5 µs | 53.7 µs | 1.24× |
| zym | det_z | `{"n":96}` | 1.65 ms | 2.01 ms | 1.22× |
| zym-1t | calc_series | `{"variant":"symbolic_param_8"}` | 24.8 µs | 30.3 µs | 1.22× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 37.1 µs | 45.1 µs | 1.21× |
| zym-1t | solve_univar | `{"eq":"exp_log"}` | 5.811 µs | 6.803 µs | 1.17× |
| zym | rules_cancel | `{"deg":6,"vars":3}` | 13.5 µs | 15.8 µs | 1.17× |
| zym | rank_z | `{"cols":96,"rows":64}` | 4.17 ms | 4.86 ms | 1.17× |
| zym-1t | mna_ladder | `{"nodes":50}` | 17.34 ms | 20.10 ms | 1.16× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 22.74 ms | 26.30 ms | 1.16× |
| zym | calc_limit | `{"variant":"gruntz_exp_ratio"}` | 54.9 µs | 47.8 µs | 0.87× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 71.1 µs | 61.1 µs | 0.86× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.93 ms | 5.08 ms | 0.86× |
| zym | rules_apart | `{"p":0,"variant":"a1"}` | 31.7 µs | 26.8 µs | 0.85× |
| zym-1t | diff_nested | `{"order":1,"var":"x"}` | 3.226 µs | 2.725 µs | 0.84× |
| zym-1t | audit_calculus_leak | `{"calls":1000,"managed":true,"op":"limit","vary":true}` | 6.02 ms | 5.05 ms | 0.84× |
| zym | nullspace_z | `{"cols":64,"rows":32}` | 2.54 ms | 2.12 ms | 0.84× |
| zym | solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 6.993 µs | 5.810 µs | 0.83× |
| zym-1t | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.52 ms | 2.07 ms | 0.82× |
| zym | audit_calculus_leak | `{"calls":1000,"managed":false,"op":"limit","vary":true}` | 5.51 ms | 4.53 ms | 0.82× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 227.3 µs | 186.5 µs | 0.82× |
| zym | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 47.3 µs | 38.8 µs | 0.82× |

- 432 (lib, case, params) pairs compared; geomean 0.981×; 71 rows outside [0.87, 1.15].

## Fix cost, drift-normalised (ratio-to-Symbolica, isolated best-of-five)

Ratio-of-ratios = (zym/Symbolica post) / (zym/Symbolica pre). This cancels host drift because both sides are measured against Symbolica in the same window. 1.00 means the fix cost nothing relative to the reference; >1.15 is a measurable slowdown, <0.87 a win.

| lib | case | params | pre zym/Sym | post zym/Sym | ratio-of-ratios |
|---|---|---|---:|---:|---:|
| zym-1t | groebner_q | `{"variant":"katsura3_q"}` | 2.24× | 0.41× | 0.18× |
| zym | groebner_q | `{"variant":"katsura3_q"}` | 2.25× | 0.41× | 0.18× |
| zym | groebner_q | `{"variant":"cyclic4_q"}` | 1.41× | 0.35× | 0.25× |
| zym-1t | groebner_q | `{"variant":"cyclic4_q"}` | 1.41× | 0.35× | 0.25× |
| zym | groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.67× | 0.35× | 0.52× |
| zym-1t | groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.66× | 0.35× | 0.52× |
| zym | groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 1.51× | 0.84× | 0.56× |
| zym-1t | groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 1.51× | 0.85× | 0.56× |
| zym | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.24× | 0.39× | 1.66× |
| zym-1t | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.24× | 0.39× | 1.65× |
| zym | ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.00× | 0.00× | 1.44× |
| zym | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 1.41× | 1.03× | 0.73× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 1.40× | 1.05× | 0.75× |
| zym | fateman_z | `{"d":14,"in_terms":3060}` | 0.35× | 0.30× | 0.86× |
| zym | rules_apart | `{"p":0,"variant":"a2"}` | 0.23× | 0.26× | 1.12× |
| zym-1t | fateman_z | `{"d":14,"in_terms":3060}` | 1.52× | 1.36× | 0.90× |
| zym | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.04× | 0.04× | 1.11× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.65× | 0.59× | 0.91× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.65× | 0.59× | 0.91× |
| zym | fateman_z | `{"d":10,"in_terms":1001}` | 0.79× | 0.72× | 0.91× |
| zym | factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.46× | 0.42× | 0.91× |
| zym-1t | rules_apart | `{"p":0,"variant":"a2"}` | 0.23× | 0.25× | 1.09× |
| zym | fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.06× | 1.16× | 1.09× |
| zym-1t | factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.46× | 0.42× | 0.92× |
| zym | fateman_z | `{"d":8,"in_terms":495}` | 0.88× | 0.81× | 0.93× |

- 142 cases; geomean 0.938×; 3 slower than 1.15×, 11 better than 0.87×.

## Post-fix leak and memory checks

- 30 managed leak-audit rows; 0 with a non-zero `base_big` delta; worst `fu` delta=0.
- peak RSS `audit_algebra_leak`: 8.54 MB
- peak RSS `audit_calculus_leak`: 17.26 MB
- peak RSS `audit_groebner_linalg_leak`: 7.18 MB
- peak RSS `audit_rules_leak`: 10.84 MB
- peak RSS `det_z`: 9.84 MB
- peak RSS `factor_mpoly`: 6.43 MB
- peak RSS `factor_z`: 5.94 MB
- peak RSS `fateman_zp`: 32.57 MB

