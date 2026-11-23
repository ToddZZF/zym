# zym vs Symbolica — post-fix re-measurement

Symbolica is single-threaded here; `zym-1t` is the like-for-like column.
Ratios are zym / Symbolica (lower is better); `win` means zym is faster.

## Phase 5A/5B workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 29.4 µs | 29.1 µs | 674.3 µs | 0.04× | 0.04× | verified |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 14.9 µs | 14.5 µs | 261.3 µs | 0.06× | 0.06× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 12.5 µs | 12.7 µs | 50.5 µs | 0.25× | 0.25× | verified |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 217.8 µs | 214.1 µs | 802.2 µs | 0.27× | 0.27× | verified |
| rules_apart | `{"p":0,"variant":"a2"}` | 16.6 µs | 16.7 µs | 59.4 µs | 0.28× | 0.28× | verified |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 4.999 µs | 5.070 µs | 16.7 µs | 0.30× | 0.30× | verified |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 516.0 µs | 521.5 µs | 1.40 ms | 0.37× | 0.37× | verified |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 80.2 µs | 80.3 µs | 175.8 µs | 0.46× | 0.46× | verified |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 425.3 µs | 424.7 µs | 896.0 µs | 0.47× | 0.47× | verified |
| rules_apart | `{"p":0,"variant":"a1"}` | 26.3 µs | 26.4 µs | 47.4 µs | 0.56× | 0.55× | verified |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 23.3 µs | 23.3 µs | 41.2 µs | 0.57× | 0.56× | verified |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 81.8 µs | 81.1 µs | 117.6 µs | 0.69× | 0.70× | verified |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 1.463 µs | 1.433 µs | 1.543 µs | 0.93× | 0.95× | verified |
| rules_together | `{"p":0,"variant":"four_terms"}` | 21.0 µs | 21.0 µs | 20.2 µs | 1.04× | 1.04× | verified |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 22.1 µs | 21.9 µs | 20.0 µs | 1.10× | 1.10× | verified |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 37.6 µs | 37.6 µs | 31.6 µs | 1.19× | 1.19× | verified |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 7.705 µs | 7.714 µs | 6.072 µs | 1.27× | 1.27× | verified |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 1.232 µs | 1.243 µs | 0.972 µs | 1.28× | 1.27× | verified |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.841 µs | 0.911 µs | 0.611 µs | 1.49× | 1.38× | verified |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 125.7 µs | 127.8 µs | 78.1 µs | 1.64× | 1.61× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 77.9 µs | 78.2 µs | 37.3 µs | 2.09× | 2.08× | verified |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 54.6 µs | 56.2 µs | 23.1 µs | 2.43× | 2.37× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 809.9 µs | 816.6 µs | 260.7 µs | 3.13× | 3.11× | verified |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 132.3 µs | 130.2 µs | 37.5 µs | 3.47× | 3.52× | verified |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 36.9 µs | 36.1 µs | 10.1 µs | 3.59× | 3.67× | verified |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 732.0 µs | 727.1 µs | 197.0 µs | 3.69× | 3.72× | verified |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 118.6 µs | 118.4 µs | 31.9 µs | 3.71× | 3.72× | verified |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 135.9 µs | 137.6 µs | 18.6 µs | 7.38× | 7.29× | verified |

- zym-1t: 13/28 cases faster; geomean 0.876×; best 0.043×; worst 7.38×.
- zym 16t: 13/28 cases faster; geomean 0.873×; best 0.044×; worst 7.29×.

## Legacy and Phase 4 workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.040 µs | 0.030 µs | 131.7 µs | 0.00× | 0.00× | verified |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 114.7 µs | 112.8 µs | 2.82 ms | 0.04× | 0.04× | verified |
| univar_mul_z | `{"len":2000}` | 72.3 µs | 71.3 µs | 1.20 ms | 0.06× | 0.06× | verified |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 478.0 µs | 475.8 µs | 6.26 ms | 0.08× | 0.08× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 119.4 µs | 122.5 µs | 1.54 ms | 0.08× | 0.08× | verified |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 4.038 µs | 3.877 µs | 47.8 µs | 0.08× | 0.08× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 136.2 µs | 155.0 µs | 1.72 ms | 0.09× | 0.08× | verified |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.98 ms | 79.73 ms | 703.81 ms | 0.11× | 0.02× | verified |
| univar_mul_z | `{"len":500}` | 17.8 µs | 17.6 µs | 79.7 µs | 0.22× | 0.22× | verified |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 740.4 µs | 765.1 µs | 3.19 ms | 0.24× | 0.23× | verified |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 323.6 µs | 2.79 ms | 7.13 ms | 0.39× | 0.05× | verified |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 41.9 µs | 41.9 µs | 105.8 µs | 0.40× | 0.40× | verified |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.59 ms | 43.59 ms | 108.91 ms | 0.40× | 0.04× | verified |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.02 ms | 47.94 ms | 114.61 ms | 0.42× | 0.14× | verified |
| solve_univar | `{"eq":"quad"}` | 18.3 µs | 13.9 µs | 29.8 µs | 0.47× | 0.61× | verified |
| univar_mul_z | `{"len":100}` | 2.755 µs | 2.705 µs | 5.701 µs | 0.47× | 0.48× | verified |
| solve_univar | `{"eq":"factored5"}` | 43.6 µs | 43.8 µs | 79.3 µs | 0.55× | 0.55× | verified |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 833.6 µs | 594.9 µs | 1.05 ms | 0.56× | 0.79× | verified |
| rules_expand | `{"d":12,"vars":4}` | 150.4 µs | 153.7 µs | 242.7 µs | 0.63× | 0.62× | verified |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 27.6 µs | 28.2 µs | 44.4 µs | 0.64× | 0.62× | verified |
| rules_expand | `{"d":8,"vars":4}` | 61.8 µs | 60.4 µs | 75.9 µs | 0.80× | 0.81× | verified |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 3.24 ms | 11.19 ms | 11.59 ms | 0.97× | 0.28× | verified |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 449.4 µs | 4.40 ms | 4.46 ms | 0.99× | 0.10× | verified |
| jacobian_5var | `{"entries":25,"vars":5}` | 37.9 µs | 44.2 µs | 40.5 µs | 1.09× | 0.94× | verified |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 955.3 µs | 913.5 µs | 817.3 µs | 1.12× | 1.17× | verified |
| diff_nested | `{"order":2,"var":"x"}` | 9.568 µs | 9.628 µs | 8.505 µs | 1.13× | 1.12× | verified |
| diff_nested | `{"order":1,"var":"x"}` | 2.675 µs | 2.645 µs | 2.294 µs | 1.15× | 1.17× | verified |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 37.2 µs | 36.4 µs | 29.9 µs | 1.22× | 1.24× | verified |
| fateman_z | `{"d":12,"in_terms":1820}` | 712.8 µs | 2.16 ms | 1.74 ms | 1.24× | 0.41× | verified |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.36 ms | 5.67 ms | 4.31 ms | 1.32× | 0.32× | verified |
| fateman_z | `{"d":10,"in_terms":1001}` | 428.4 µs | 712.2 µs | 484.0 µs | 1.47× | 0.88× | verified |
| fateman_z | `{"d":8,"in_terms":495}` | 110.8 µs | 240.0 µs | 156.1 µs | 1.54× | 0.71× | verified |
| rules_cancel | `{"deg":6,"vars":3}` | 97.9 µs | 59.4 µs | 10.8 µs | 5.49× | 9.04× | verified |

- zym-1t: 23/33 cases faster; geomean 0.363×; best 0.000×; worst 5.49×.
- zym 16t: 28/33 cases faster; geomean 0.242×; best 0.000×; worst 9.04×.

## Post-fix vs pre-fix performance (same harness, same host)

Ratio = post-fix / pre-fix min_ms from the full suite (lower is faster). Rows above 1.15× are possible fix costs; rows below 0.87× are wins.

| lib | case | params | pre | post | post/pre |
|---|---|---|---:|---:|---:|
| zym-1t | jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 4.920 µs | 7.594 µs | 1.54× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"refine","vary":true}` | 3.44 ms | 5.28 ms | 1.53× |
| zym-1t | univar_mul_z | `{"len":2000}` | 73.5 µs | 108.5 µs | 1.48× |
| zym | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 6.36 ms | 9.36 ms | 1.47× |
| zym-1t | solve_q_multi | `{"n":32,"rhs_cols":32}` | 1.53 ms | 2.18 ms | 1.43× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":true}` | 6.08 ms | 8.15 ms | 1.34× |
| zym | ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.030 µs | 0.040 µs | 1.33× |
| zym-1t | solve_poly_higher | `{"p":0,"variant":"cubic"}` | 18.9 µs | 24.9 µs | 1.32× |
| zym-1t | jacobian_5var | `{"entries":25,"vars":5}` | 33.6 µs | 44.2 µs | 1.32× |
| zym-1t | det_zp | `{"n":512,"p":998244353}` | 13.21 ms | 16.93 ms | 1.28× |
| zym | ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 655.7 µs | 833.6 µs | 1.27× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.39 ms | 4.01 ms | 1.19× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 245.1 µs | 289.7 µs | 1.18× |
| zym-1t | jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 121.1 µs | 141.4 µs | 1.17× |
| zym | solve_q_multi | `{"n":64,"rhs_cols":64}` | 8.83 ms | 10.25 ms | 1.16× |
| zym-1t | solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 36.8 µs | 42.5 µs | 1.15× |
| zym | jit_bode_50stage | `{"n_freq":100000,"phase":"end2end"}` | 21.41 ms | 24.64 ms | 1.15× |
| zym | solve_q_multi | `{"n":16,"rhs_cols":16}` | 194.9 µs | 168.8 µs | 0.87× |
| zym | jit_eval_large_dag | `{"phase":"compile","variant":"noreuse"}` | 136.4 µs | 117.3 µs | 0.86× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 231.82 ms | 199.33 ms | 0.86× |
| zym-1t | solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 21.6 µs | 18.6 µs | 0.86× |
| zym | trig_nested | `{"func":"fu"}` | 452.9 µs | 388.2 µs | 0.86× |
| zym-1t | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 182.1 µs | 155.0 µs | 0.85× |
| zym-1t | fateman_z | `{"d":14,"in_terms":3060}` | 6.60 ms | 5.62 ms | 0.85× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 183.21 ms | 155.84 ms | 0.85× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":true}` | 993.47 ms | 844.53 ms | 0.85× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 738.63 ms | 626.73 ms | 0.85× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":true}` | 320.34 ms | 269.05 ms | 0.84× |
| zym-1t | ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 711.6 µs | 594.9 µs | 0.84× |
| zym | sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 242.70 ms | 202.92 ms | 0.84× |
| zym | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.28 ms | 1.90 ms | 0.83× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"factor_expr","vary":true}` | 180.22 ms | 149.75 ms | 0.83× |
| zym | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 227.9 µs | 189.2 µs | 0.83× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 4.25 ms | 3.49 ms | 0.82× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 729.98 ms | 599.14 ms | 0.82× |
| zym | det_z | `{"n":48}` | 470.6 µs | 385.5 µs | 0.82× |
| zym | det_zp | `{"n":1024,"p":998244353}` | 117.91 ms | 96.57 ms | 0.82× |
| zym | univar_mul_zp | `{"len":1024,"p":998244353}` | 46.2 µs | 37.8 µs | 0.82× |
| zym-1t | rules_cancel | `{"deg":6,"vars":3}` | 72.7 µs | 59.4 µs | 0.82× |
| zym | inv_z | `{"n":32}` | 4.16 ms | 3.39 ms | 0.81× |

- 342 (lib, case, params) pairs compared; geomean 0.832×; 130 rows outside [0.87, 1.15].

## Fix cost, drift-normalised (ratio-to-Symbolica, isolated best-of-five)

Ratio-of-ratios = (zym/Symbolica post) / (zym/Symbolica pre). This cancels host drift because both sides are measured against Symbolica in the same window. 1.00 means the fix cost nothing relative to the reference; >1.15 is a measurable slowdown, <0.87 a win.

| lib | case | params | pre zym/Sym | post zym/Sym | ratio-of-ratios |
|---|---|---|---:|---:|---:|
| zym | rules_apart | `{"p":0,"variant":"a1"}` | 6.76× | 0.55× | 0.08× |
| zym-1t | rules_apart | `{"p":0,"variant":"a1"}` | 6.72× | 0.56× | 0.08× |
| zym-1t | rules_apart | `{"p":0,"variant":"a2"}` | 2.31× | 0.28× | 0.12× |
| zym | rules_apart | `{"p":0,"variant":"a2"}` | 2.29× | 0.28× | 0.12× |
| zym | resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 9.05× | 1.10× | 0.12× |
| zym-1t | resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 8.86× | 1.10× | 0.12× |
| zym | rules_together | `{"p":0,"variant":"four_terms"}` | 3.54× | 1.04× | 0.29× |
| zym-1t | rules_together | `{"p":0,"variant":"four_terms"}` | 3.53× | 1.04× | 0.30× |
| zym-1t | resultant_z | `{"p":0,"variant":"univar_deg8"}` | 3.04× | 0.93× | 0.31× |
| zym | resultant_z | `{"p":0,"variant":"univar_deg8"}` | 3.05× | 0.95× | 0.31× |
| zym | factor_z | `{"p":0,"variant":"non_monic_prod"}` | 6.81× | 2.37× | 0.35× |
| zym-1t | factor_z | `{"p":0,"variant":"non_monic_prod"}` | 6.87× | 2.43× | 0.35× |
| zym | discriminant_z | `{"p":0,"variant":"deg8"}` | 3.57× | 1.27× | 0.35× |
| zym-1t | discriminant_z | `{"p":0,"variant":"deg8"}` | 3.49× | 1.28× | 0.37× |
| zym | discriminant_z | `{"p":0,"variant":"deg6"}` | 3.57× | 1.38× | 0.39× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 9.27× | 3.59× | 0.39× |
| zym | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 9.05× | 3.67× | 0.41× |
| zym-1t | discriminant_z | `{"p":0,"variant":"deg6"}` | 3.47× | 1.49× | 0.43× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 4.60× | 2.08× | 0.45× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 4.56× | 2.09× | 0.46× |
| zym | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 7.51× | 3.72× | 0.50× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 7.44× | 3.71× | 0.50× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 5.24× | 3.11× | 0.59× |
| zym-1t | fateman_z | `{"d":8,"in_terms":495}` | 2.52× | 1.54× | 0.61× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 5.12× | 3.13× | 0.61× |

- 90 cases; geomean 0.689×; 4 slower than 1.15×, 39 better than 0.87×.

## Post-fix leak and memory checks

- 30 managed leak-audit rows; 0 with a non-zero `base_big` delta; worst `fu` delta=0.
- peak RSS `audit_algebra_leak`: 8.94 MB
- peak RSS `audit_rules_leak`: 10.69 MB
- peak RSS `det_z`: 9.36 MB
- peak RSS `factor_mpoly`: 6.08 MB
- peak RSS `factor_z`: 5.62 MB
- peak RSS `fateman_zp`: 32.10 MB

