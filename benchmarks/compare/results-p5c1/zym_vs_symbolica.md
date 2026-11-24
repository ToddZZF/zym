# zym vs Symbolica — post-fix re-measurement

Symbolica is single-threaded here; `zym-1t` is the like-for-like column.
Ratios are zym / Symbolica (lower is better); `win` means zym is faster.

## Phase 5A/5B workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 9.958 µs | 9.988 µs | 3.31 ms | 0.00× | 0.00× | verified |
| calc_series | `{"variant":"exp_sin_12"}` | 10.4 µs | 10.6 µs | 2.69 ms | 0.00× | 0.00× | verified |
| calc_series | `{"variant":"tan_16"}` | 13.2 µs | 13.3 µs | 689.4 µs | 0.02× | 0.02× | verified |
| calc_series | `{"variant":"log_cos_12"}` | 7.023 µs | 7.093 µs | 328.8 µs | 0.02× | 0.02× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 25.8 µs | 25.8 µs | 699.6 µs | 0.04× | 0.04× | verified |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 10.1 µs | 10.2 µs | 265.2 µs | 0.04× | 0.04× | verified |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 12.4 µs | 12.3 µs | 265.2 µs | 0.05× | 0.05× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 9.368 µs | 9.457 µs | 48.5 µs | 0.20× | 0.19× | verified |
| rules_apart | `{"p":0,"variant":"a2"}` | 14.1 µs | 14.1 µs | 59.5 µs | 0.24× | 0.24× | verified |
| calc_series | `{"variant":"symbolic_param_8"}` | 19.9 µs | 20.2 µs | 77.0 µs | 0.26× | 0.26× | verified |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 200.4 µs | 197.5 µs | 729.8 µs | 0.27× | 0.27× | verified |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 5.059 µs | 5.019 µs | 16.7 µs | 0.30× | 0.30× | verified |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 499.8 µs | 490.8 µs | 1.44 ms | 0.34× | 0.35× | verified |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 72.0 µs | 73.2 µs | 176.2 µs | 0.42× | 0.41× | verified |
| rules_apart | `{"p":0,"variant":"a1"}` | 22.1 µs | 22.2 µs | 48.1 µs | 0.46× | 0.46× | verified |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 397.0 µs | 397.6 µs | 840.5 µs | 0.47× | 0.47× | verified |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 109.2 µs | 110.3 µs | 229.6 µs | 0.48× | 0.48× | verified |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 66.4 µs | 66.9 µs | 122.6 µs | 0.55× | 0.54× | verified |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 23.3 µs | 23.2 µs | 41.9 µs | 0.55× | 0.56× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 168.9 µs | 169.1 µs | 287.9 µs | 0.59× | 0.59× | verified |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 8.266 µs | 8.175 µs | 10.1 µs | 0.81× | 0.82× | verified |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 1.282 µs | 1.252 µs | 1.533 µs | 0.82× | 0.84× | verified |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 29.7 µs | 29.7 µs | 31.7 µs | 0.94× | 0.94× | verified |
| rules_together | `{"p":0,"variant":"four_terms"}` | 19.5 µs | 19.4 µs | 20.4 µs | 0.95× | 0.96× | verified |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 6.151 µs | 6.131 µs | 6.071 µs | 1.01× | 1.01× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 33.7 µs | 33.9 µs | 33.4 µs | 1.01× | 1.01× | verified |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 1.032 µs | 1.052 µs | 0.972 µs | 1.08× | 1.06× | verified |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 36.7 µs | 36.6 µs | 30.9 µs | 1.19× | 1.19× | verified |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 22.2 µs | 22.2 µs | 18.1 µs | 1.23× | 1.22× | verified |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.721 µs | 0.751 µs | 0.601 µs | 1.25× | 1.20× | verified |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 51.3 µs | 50.8 µs | 38.0 µs | 1.34× | 1.35× | verified |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 126.1 µs | 127.5 µs | 80.6 µs | 1.58× | 1.57× | verified |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 37.7 µs | 38.0 µs | 23.4 µs | 1.62× | 1.61× | verified |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 35.2 µs | 35.0 µs | 19.0 µs | 1.84× | 1.85× | verified |

- zym-1t: 24/34 cases faster; geomean 0.312×; best 0.003×; worst 1.84×.
- zym 16t: 24/34 cases faster; geomean 0.311×; best 0.003×; worst 1.85×.

## Legacy and Phase 4 workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.030 µs | 0.030 µs | 127.1 µs | 0.00× | 0.00× | verified |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 114.4 µs | 114.0 µs | 2.85 ms | 0.04× | 0.04× | verified |
| univar_mul_z | `{"len":2000}` | 68.8 µs | 68.4 µs | 1.14 ms | 0.06× | 0.06× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 104.3 µs | 103.8 µs | 1.66 ms | 0.06× | 0.06× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 95.0 µs | 93.0 µs | 1.44 ms | 0.06× | 0.07× | verified |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 489.9 µs | 487.5 µs | 6.65 ms | 0.07× | 0.07× | verified |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 3.887 µs | 3.757 µs | 48.3 µs | 0.08× | 0.08× | verified |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 12.69 ms | 78.23 ms | 695.54 ms | 0.11× | 0.02× | verified |
| solve_univar | `{"eq":"quad"}` | 4.729 µs | 4.658 µs | 28.9 µs | 0.16× | 0.16× | verified |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 726.5 µs | 726.8 µs | 3.35 ms | 0.22× | 0.22× | verified |
| univar_mul_z | `{"len":500}` | 17.0 µs | 16.8 µs | 76.7 µs | 0.22× | 0.22× | verified |
| solve_univar | `{"eq":"factored5"}` | 19.3 µs | 19.2 µs | 78.1 µs | 0.25× | 0.25× | verified |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 16.5 µs | 16.7 µs | 56.2 µs | 0.30× | 0.29× | verified |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 286.0 µs | 2.78 ms | 7.05 ms | 0.39× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 42.1 µs | 41.9 µs | 105.8 µs | 0.40× | 0.40× | verified |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.62 ms | 43.52 ms | 107.62 ms | 0.40× | 0.04× | verified |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 15.99 ms | 45.52 ms | 111.91 ms | 0.41× | 0.14× | verified |
| univar_mul_z | `{"len":100}` | 2.705 µs | 2.665 µs | 5.751 µs | 0.46× | 0.47× | verified |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 494.7 µs | 492.1 µs | 1.03 ms | 0.48× | 0.48× | verified |
| rules_expand | `{"d":12,"vars":4}` | 148.5 µs | 151.1 µs | 242.3 µs | 0.62× | 0.61× | verified |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 28.4 µs | 28.5 µs | 40.7 µs | 0.70× | 0.70× | verified |
| jacobian_5var | `{"entries":25,"vars":5}` | 31.3 µs | 31.5 µs | 40.8 µs | 0.77× | 0.77× | verified |
| rules_expand | `{"d":8,"vars":4}` | 59.1 µs | 59.3 µs | 75.6 µs | 0.78× | 0.78× | verified |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 3.11 ms | 10.92 ms | 11.52 ms | 0.95× | 0.27× | verified |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 466.7 µs | 4.34 ms | 4.47 ms | 0.97× | 0.10× | verified |
| diff_nested | `{"order":2,"var":"x"}` | 9.918 µs | 9.537 µs | 8.737 µs | 1.09× | 1.14× | verified |
| diff_nested | `{"order":1,"var":"x"}` | 2.715 µs | 2.665 µs | 2.324 µs | 1.15× | 1.17× | verified |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 992.0 µs | 949.3 µs | 809.8 µs | 1.17× | 1.22× | verified |
| rules_cancel | `{"deg":6,"vars":3}` | 12.7 µs | 12.6 µs | 10.5 µs | 1.20× | 1.21× | verified |
| fateman_z | `{"d":12,"in_terms":1820}` | 646.7 µs | 2.23 ms | 1.67 ms | 1.33× | 0.39× | verified |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.51 ms | 5.86 ms | 4.33 ms | 1.35× | 0.35× | verified |
| fateman_z | `{"d":10,"in_terms":1001}` | 342.5 µs | 698.4 µs | 446.3 µs | 1.56× | 0.77× | verified |
| fateman_z | `{"d":8,"in_terms":495}` | 123.0 µs | 232.5 µs | 139.1 µs | 1.67× | 0.88× | verified |

- zym-1t: 25/33 cases faster; geomean 0.305×; best 0.000×; worst 1.67×.
- zym 16t: 29/33 cases faster; geomean 0.196×; best 0.000×; worst 1.22×.

## Post-fix vs pre-fix performance (same harness, same host)

Ratio = post-fix / pre-fix min_ms from the full suite (lower is faster). Rows above 1.15× are possible fix costs; rows below 0.87× are wins.

| lib | case | params | pre | post | post/pre |
|---|---|---|---:|---:|---:|
| zym | solve_univar | `{"eq":"exp_log"}` | 6.753 µs | 15.1 µs | 2.24× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 5.40 ms | 9.47 ms | 1.75× |
| zym | solve_q_multi | `{"n":64,"rhs_cols":64}` | 4.03 ms | 6.73 ms | 1.67× |
| zym-1t | univar_mul_zp | `{"len":1024,"p":998244353}` | 36.1 µs | 52.0 µs | 1.44× |
| zym-1t | inv_z | `{"n":32}` | 1.51 ms | 2.13 ms | 1.41× |
| zym-1t | solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 4.919 µs | 6.733 µs | 1.37× |
| zym | fateman_z | `{"d":8,"in_terms":495}` | 122.4 µs | 161.4 µs | 1.32× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.30 ms | 4.06 ms | 1.23× |
| zym | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 467.2 µs | 570.2 µs | 1.22× |
| zym | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 152.2 µs | 185.5 µs | 1.22× |
| zym | det_z | `{"n":48}` | 366.2 µs | 445.7 µs | 1.22× |
| zym | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 125.8 µs | 146.1 µs | 1.16× |
| zym-1t | rules_expand | `{"d":12,"vars":4}` | 202.9 µs | 175.0 µs | 0.86× |
| zym-1t | univar_mul_z | `{"len":100}` | 3.266 µs | 2.805 µs | 0.86× |
| zym | diff_nested | `{"order":1,"var":"x"}` | 3.226 µs | 2.765 µs | 0.86× |
| zym | fateman_z | `{"d":12,"in_terms":1820}` | 751.6 µs | 644.0 µs | 0.86× |
| zym | solve_inequality | `{"p":0,"variant":"product"}` | 22.0 µs | 18.8 µs | 0.85× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 702.98 ms | 599.72 ms | 0.85× |
| zym-1t | jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 132.1 µs | 112.1 µs | 0.85× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 706.98 ms | 598.88 ms | 0.85× |
| zym | fateman_z | `{"d":14,"in_terms":3060}` | 1.53 ms | 1.29 ms | 0.84× |
| zym | univar_mul_z | `{"len":100}` | 3.236 µs | 2.725 µs | 0.84× |
| zym | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 5.33 ms | 4.46 ms | 0.84× |
| zym | factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 87.7 µs | 73.4 µs | 0.84× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 313.01 ms | 260.24 ms | 0.83× |
| zym-1t | fateman_z | `{"d":14,"in_terms":3060}` | 6.68 ms | 5.55 ms | 0.83× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 928.01 ms | 770.05 ms | 0.83× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 916.86 ms | 759.35 ms | 0.83× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":true}` | 945.56 ms | 782.54 ms | 0.83× |
| zym-1t | factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 89.3 µs | 73.5 µs | 0.82× |
| zym | trig_nested | `{"func":"trigsimp"}` | 699.8 µs | 573.9 µs | 0.82× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 314.03 ms | 256.32 ms | 0.82× |
| zym-1t | sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 593.91 ms | 480.83 ms | 0.81× |
| zym | jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 5.721 µs | 4.568 µs | 0.80× |
| zym-1t | trig_nested | `{"func":"simplify"}` | 557.3 µs | 443.5 µs | 0.80× |
| zym | numerical_roots | `{"p":0,"variant":"deg20"}` | 38.6 µs | 30.7 µs | 0.80× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.74 ms | 2.97 ms | 0.79× |
| zym-1t | numerical_roots | `{"p":0,"variant":"deg10"}` | 7.865 µs | 6.221 µs | 0.79× |
| zym-1t | solve_poly_higher | `{"p":0,"variant":"cubic"}` | 17.5 µs | 13.8 µs | 0.79× |
| zym-1t | numerical_roots | `{"p":0,"variant":"deg20"}` | 38.2 µs | 30.0 µs | 0.79× |

- 342 (lib, case, params) pairs compared; geomean 0.739×; 146 rows outside [0.87, 1.15].

## Fix cost, drift-normalised (ratio-to-Symbolica, isolated best-of-five)

Ratio-of-ratios = (zym/Symbolica post) / (zym/Symbolica pre). This cancels host drift because both sides are measured against Symbolica in the same window. 1.00 means the fix cost nothing relative to the reference; >1.15 is a measurable slowdown, <0.87 a win.

| lib | case | params | pre zym/Sym | post zym/Sym | ratio-of-ratios |
|---|---|---|---:|---:|---:|
| zym | rules_apart | `{"p":0,"variant":"a1"}` | 5.21× | 0.46× | 0.09× |
| zym-1t | rules_apart | `{"p":0,"variant":"a1"}` | 4.88× | 0.46× | 0.09× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 6.15× | 0.81× | 0.13× |
| zym | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 6.20× | 0.82× | 0.13× |
| zym | resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 8.62× | 1.22× | 0.14× |
| zym-1t | resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 8.49× | 1.23× | 0.14× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 3.93× | 0.59× | 0.15× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 3.91× | 0.59× | 0.15× |
| zym-1t | rules_apart | `{"p":0,"variant":"a2"}` | 1.56× | 0.24× | 0.15× |
| zym | rules_apart | `{"p":0,"variant":"a2"}` | 1.52× | 0.24× | 0.16× |
| zym | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 7.24× | 1.19× | 0.16× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 6.97× | 1.19× | 0.17× |
| zym | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 7.62× | 1.85× | 0.24× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 7.44× | 1.84× | 0.25× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 3.76× | 1.01× | 0.27× |
| zym | factor_z | `{"p":0,"variant":"non_monic_prod"}` | 5.93× | 1.61× | 0.27× |
| zym-1t | resultant_z | `{"p":0,"variant":"univar_deg8"}` | 2.94× | 0.82× | 0.28× |
| zym-1t | factor_z | `{"p":0,"variant":"non_monic_prod"}` | 5.85× | 1.62× | 0.28× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 3.62× | 1.01× | 0.28× |
| zym | resultant_z | `{"p":0,"variant":"univar_deg8"}` | 2.97× | 0.84× | 0.28× |
| zym-1t | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 1.57× | 0.48× | 0.31× |
| zym | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 1.55× | 0.48× | 0.31× |
| zym | discriminant_z | `{"p":0,"variant":"deg8"}` | 3.43× | 1.06× | 0.31× |
| zym-1t | discriminant_z | `{"p":0,"variant":"deg8"}` | 3.41× | 1.08× | 0.32× |
| zym | discriminant_z | `{"p":0,"variant":"deg6"}` | 3.46× | 1.20× | 0.35× |

- 90 cases; geomean 0.558×; 0 slower than 1.15×, 54 better than 0.87×.

## Post-fix leak and memory checks

- 30 managed leak-audit rows; 0 with a non-zero `base_big` delta; worst `fu` delta=0.
- peak RSS `audit_algebra_leak`: 8.45 MB
- peak RSS `audit_calculus_leak`: 17.34 MB
- peak RSS `audit_rules_leak`: 10.55 MB
- peak RSS `det_z`: 9.52 MB
- peak RSS `factor_mpoly`: 6.27 MB
- peak RSS `factor_z`: 6.02 MB
- peak RSS `fateman_zp`: 32.54 MB

