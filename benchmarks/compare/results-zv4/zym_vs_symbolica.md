# zym vs Symbolica — post-fix re-measurement

Symbolica is single-threaded here; `zym-1t` is the like-for-like column.
Ratios are zym / Symbolica (lower is better); `win` means zym is faster.

## Phase 5A/5B workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 27.3 µs | 27.4 µs | 651.3 µs | 0.04× | 0.04× | verified |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 13.7 µs | 13.6 µs | 252.9 µs | 0.05× | 0.05× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 11.6 µs | 11.6 µs | 46.6 µs | 0.25× | 0.25× | verified |
| rules_apart | `{"p":0,"variant":"a2"}` | 14.3 µs | 14.4 µs | 55.8 µs | 0.26× | 0.26× | verified |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 108.3 µs | 106.7 µs | 388.9 µs | 0.27× | 0.28× | verified |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 206.2 µs | 205.4 µs | 690.0 µs | 0.30× | 0.30× | verified |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 4.689 µs | 4.818 µs | 16.2 µs | 0.30× | 0.29× | verified |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 496.3 µs | 497.3 µs | 1.36 ms | 0.37× | 0.37× | verified |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 76.5 µs | 76.2 µs | 161.0 µs | 0.47× | 0.48× | verified |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 400.3 µs | 406.9 µs | 821.9 µs | 0.50× | 0.49× | verified |
| rules_apart | `{"p":0,"variant":"a1"}` | 23.5 µs | 23.2 µs | 46.7 µs | 0.50× | 0.50× | verified |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 22.2 µs | 22.3 µs | 39.7 µs | 0.56× | 0.56× | verified |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 72.3 µs | 71.4 µs | 113.7 µs | 0.63× | 0.64× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 161.3 µs | 161.0 µs | 241.5 µs | 0.67× | 0.67× | verified |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 1.182 µs | 1.192 µs | 1.452 µs | 0.82× | 0.81× | verified |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 28.4 µs | 28.4 µs | 31.0 µs | 0.92× | 0.91× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 32.4 µs | 32.6 µs | 34.7 µs | 0.94× | 0.93× | verified |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 5.941 µs | 5.971 µs | 5.831 µs | 1.02× | 1.02× | verified |
| rules_together | `{"p":0,"variant":"four_terms"}` | 19.6 µs | 20.0 µs | 19.2 µs | 1.04× | 1.02× | verified |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.992 µs | 1.002 µs | 0.932 µs | 1.08× | 1.06× | verified |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.701 µs | 0.701 µs | 0.591 µs | 1.19× | 1.19× | verified |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 20.6 µs | 20.6 µs | 17.3 µs | 1.19× | 1.19× | verified |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 35.2 µs | 35.8 µs | 28.8 µs | 1.24× | 1.22× | verified |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 120.5 µs | 121.1 µs | 86.1 µs | 1.41× | 1.40× | verified |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 37.6 µs | 36.7 µs | 22.6 µs | 1.62× | 1.66× | verified |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 23.5 µs | 23.8 µs | 9.578 µs | 2.48× | 2.45× | verified |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 93.7 µs | 91.7 µs | 35.5 µs | 2.59× | 2.64× | verified |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 117.1 µs | 116.0 µs | 17.3 µs | 6.72× | 6.78× | verified |

- zym-1t: 17/28 cases faster; geomean 0.646×; best 0.042×; worst 6.72×.
- zym 16t: 17/28 cases faster; geomean 0.646×; best 0.042×; worst 6.78×.

## Legacy and Phase 4 workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.020 µs | 0.030 µs | 121.6 µs | 0.00× | 0.00× | verified |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 107.0 µs | 111.0 µs | 2.62 ms | 0.04× | 0.04× | verified |
| univar_mul_z | `{"len":2000}` | 68.0 µs | 67.9 µs | 1.13 ms | 0.06× | 0.06× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 99.3 µs | 98.8 µs | 1.53 ms | 0.06× | 0.07× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 89.8 µs | 89.4 µs | 1.34 ms | 0.07× | 0.07× | verified |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 465.4 µs | 472.0 µs | 5.95 ms | 0.08× | 0.08× | verified |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 3.807 µs | 3.947 µs | 47.0 µs | 0.08× | 0.08× | verified |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 12.58 ms | 73.40 ms | 648.08 ms | 0.11× | 0.02× | verified |
| univar_mul_z | `{"len":500}` | 16.7 µs | 16.8 µs | 75.7 µs | 0.22× | 0.22× | verified |
| solve_univar | `{"eq":"quad"}` | 6.322 µs | 6.232 µs | 27.3 µs | 0.23× | 0.23× | verified |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 697.9 µs | 699.5 µs | 3.05 ms | 0.23× | 0.23× | verified |
| solve_univar | `{"eq":"factored5"}` | 23.6 µs | 23.3 µs | 74.7 µs | 0.31× | 0.32× | verified |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.31 ms | 40.67 ms | 103.36 ms | 0.39× | 0.04× | verified |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 15.03 ms | 42.30 ms | 104.98 ms | 0.40× | 0.14× | verified |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 266.7 µs | 2.75 ms | 6.76 ms | 0.41× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 40.1 µs | 41.9 µs | 101.5 µs | 0.41× | 0.39× | verified |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 22.9 µs | 22.6 µs | 53.1 µs | 0.43× | 0.43× | verified |
| univar_mul_z | `{"len":100}` | 2.585 µs | 2.594 µs | 5.440 µs | 0.48× | 0.48× | verified |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 458.5 µs | 468.7 µs | 947.4 µs | 0.49× | 0.48× | verified |
| rules_expand | `{"d":12,"vars":4}` | 145.5 µs | 143.7 µs | 224.5 µs | 0.64× | 0.65× | verified |
| jacobian_5var | `{"entries":25,"vars":5}` | 29.6 µs | 29.8 µs | 38.9 µs | 0.77× | 0.76× | verified |
| rules_expand | `{"d":8,"vars":4}` | 57.9 µs | 58.2 µs | 73.2 µs | 0.80× | 0.79× | verified |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 32.9 µs | 32.8 µs | 39.0 µs | 0.84× | 0.84× | verified |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 2.69 ms | 10.41 ms | 10.51 ms | 0.99× | 0.26× | verified |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 440.3 µs | 4.32 ms | 4.31 ms | 1.00× | 0.10× | verified |
| diff_nested | `{"order":2,"var":"x"}` | 9.107 µs | 9.297 µs | 8.246 µs | 1.13× | 1.10× | verified |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 817.1 µs | 878.8 µs | 767.8 µs | 1.14× | 1.06× | verified |
| diff_nested | `{"order":1,"var":"x"}` | 2.544 µs | 2.534 µs | 2.184 µs | 1.16× | 1.16× | verified |
| fateman_z | `{"d":12,"in_terms":1820}` | 662.2 µs | 2.11 ms | 1.57 ms | 1.34× | 0.42× | verified |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.18 ms | 5.27 ms | 3.89 ms | 1.36× | 0.30× | verified |
| fateman_z | `{"d":10,"in_terms":1001}` | 338.8 µs | 659.4 µs | 459.6 µs | 1.43× | 0.74× | verified |
| fateman_z | `{"d":8,"in_terms":495}` | 115.7 µs | 221.2 µs | 147.3 µs | 1.50× | 0.79× | verified |
| rules_cancel | `{"deg":6,"vars":3}` | 17.4 µs | 17.0 µs | 10.3 µs | 1.65× | 1.69× | verified |

- zym-1t: 24/33 cases faster; geomean 0.323×; best 0.000×; worst 1.65×.
- zym 16t: 29/33 cases faster; geomean 0.201×; best 0.000×; worst 1.69×.

## Post-fix vs pre-fix performance (same harness, same host)

Ratio = post-fix / pre-fix min_ms from the full suite (lower is faster). Rows above 1.15× are possible fix costs; rows below 0.87× are wins.

| lib | case | params | pre | post | post/pre |
|---|---|---|---:|---:|---:|
| zym | jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 129.3 µs | 159.3 µs | 1.23× |
| zym | nullspace_z | `{"cols":64,"rows":32}` | 2.22 ms | 2.64 ms | 1.19× |
| zym | det_z | `{"n":48}` | 352.6 µs | 416.5 µs | 1.18× |
| zym | diff_nested | `{"order":2,"var":"x"}` | 10.4 µs | 9.006 µs | 0.87× |
| zym | sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 17.11 ms | 14.81 ms | 0.87× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 27.18 ms | 23.49 ms | 0.86× |
| zym-1t | jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 151.8 µs | 130.7 µs | 0.86× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 15.97 ms | 13.74 ms | 0.86× |
| zym | solve_univar | `{"eq":"exp_log"}` | 8.466 µs | 7.283 µs | 0.86× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 25.58 ms | 22.00 ms | 0.86× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":false}` | 11.53 ms | 9.90 ms | 0.86× |
| zym-1t | factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 91.3 µs | 78.0 µs | 0.85× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"fu","vary":false}` | 221.37 ms | 188.86 ms | 0.85× |
| zym-1t | trig_morrie | `{"func":"fu"}` | 187.3 µs | 159.5 µs | 0.85× |
| zym | trig_identities_batch | `{"func":"trigsimp","n":10}` | 2.36 ms | 2.01 ms | 0.85× |
| zym | diff_nested | `{"order":1,"var":"x"}` | 3.026 µs | 2.574 µs | 0.85× |
| zym | trig_nested | `{"func":"fu"}` | 450.0 µs | 382.7 µs | 0.85× |
| zym | fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 13.84 ms | 11.72 ms | 0.85× |
| zym-1t | jit_bode_50stage | `{"nodes":50,"phase":"solve"}` | 20.44 ms | 17.31 ms | 0.85× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"cancel","vary":true}` | 15.85 ms | 13.42 ms | 0.85× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 27.22 ms | 23.00 ms | 0.84× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"simplify","vary":false}` | 683.29 ms | 576.22 ms | 0.84× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"solve_inequality","vary":true}` | 19.41 ms | 16.37 ms | 0.84× |
| zym | jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 2.27 ms | 1.91 ms | 0.84× |
| zym-1t | trig_nested | `{"func":"simplify"}` | 461.3 µs | 387.9 µs | 0.84× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":false}` | 218.93 ms | 183.98 ms | 0.84× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"fu","vary":true}` | 297.31 ms | 248.67 ms | 0.84× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 18.48 ms | 15.45 ms | 0.84× |
| zym | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"gpu-f32"}` | 8.12 ms | 6.78 ms | 0.83× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.18 ms | 2.64 ms | 0.83× |
| zym | trig_identities_batch | `{"func":"fu","n":10}` | 1.52 ms | 1.26 ms | 0.83× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 15.60 ms | 12.86 ms | 0.82× |
| zym | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.47 ms | 2.04 ms | 0.82× |
| zym-1t | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 1.70 ms | 1.40 ms | 0.82× |
| zym | univar_mul_zp | `{"len":65536,"p":998244353}` | 4.46 ms | 3.66 ms | 0.82× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 151.9 µs | 124.3 µs | 0.82× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"simplify","vary":false}` | 700.01 ms | 571.14 ms | 0.82× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":true}` | 15.50 ms | 12.65 ms | 0.82× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 49.8 µs | 40.5 µs | 0.81× |
| zym-1t | jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 5.320 µs | 4.318 µs | 0.81× |

- 342 (lib, case, params) pairs compared; geomean 0.859×; 108 rows outside [0.87, 1.15].

## Fix cost, drift-normalised (ratio-to-Symbolica, isolated best-of-five)

Ratio-of-ratios = (zym/Symbolica post) / (zym/Symbolica pre). This cancels host drift because both sides are measured against Symbolica in the same window. 1.00 means the fix cost nothing relative to the reference; >1.15 is a measurable slowdown, <0.87 a win.

| lib | case | params | pre zym/Sym | post zym/Sym | ratio-of-ratios |
|---|---|---|---:|---:|---:|
| zym | ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.00× | 0.00× | 0.66× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 3.64× | 2.48× | 0.68× |
| zym | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 3.57× | 2.45× | 0.69× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 3.37× | 2.59× | 0.77× |
| zym | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 3.39× | 2.64× | 0.78× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 1.57× | 1.24× | 0.79× |
| zym | rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 1.54× | 1.22× | 0.80× |
| zym | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.23× | 0.28× | 1.20× |
| zym | fateman_z | `{"d":10,"in_terms":1001}` | 0.63× | 0.74× | 1.16× |
| zym-1t | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.24× | 0.27× | 1.16× |
| zym | factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.26× | 0.30× | 1.15× |
| zym-1t | factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.26× | 0.30× | 1.15× |
| zym | fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.19× | 1.06× | 0.89× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.60× | 0.67× | 1.11× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.60× | 0.67× | 1.11× |
| zym | fateman_z | `{"d":8,"in_terms":495}` | 0.72× | 0.79× | 1.09× |
| zym-1t | discriminant_z | `{"p":0,"variant":"deg6"}` | 1.29× | 1.19× | 0.92× |
| zym-1t | rules_together | `{"p":0,"variant":"four_terms"}` | 0.96× | 1.04× | 1.08× |
| zym-1t | jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.04× | 0.04× | 1.07× |
| zym | rules_apart | `{"p":0,"variant":"a2"}` | 0.28× | 0.26× | 0.93× |
| zym-1t | ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 0.46× | 0.49× | 1.07× |
| zym | diff_nested | `{"order":2,"var":"x"}` | 1.18× | 1.10× | 0.93× |
| zym-1t | resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 1.12× | 1.19× | 1.07× |
| zym | fateman_z | `{"d":14,"in_terms":3060}` | 0.32× | 0.30× | 0.94× |
| zym | rules_together | `{"p":0,"variant":"four_terms"}` | 0.96× | 1.02× | 1.07× |

- 122 cases; geomean 0.991×; 4 slower than 1.15×, 7 better than 0.87×.

## Post-fix leak and memory checks

- 30 managed leak-audit rows; 0 with a non-zero `base_big` delta; worst `fu` delta=0.
- peak RSS `audit_algebra_leak`: 9.08 MB
- peak RSS `audit_rules_leak`: 10.89 MB
- peak RSS `det_z`: 9.52 MB
- peak RSS `factor_mpoly`: 6.31 MB
- peak RSS `factor_z`: 5.82 MB
- peak RSS `fateman_zp`: 32.89 MB

