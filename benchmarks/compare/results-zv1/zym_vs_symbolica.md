# zym vs Symbolica — post-fix re-measurement

Symbolica is single-threaded here; `zym-1t` is the like-for-like column.
Ratios are zym / Symbolica (lower is better); `win` means zym is faster.

## Phase 5A/5B workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 31.2 µs | 30.7 µs | 718.9 µs | 0.04× | 0.04× | verified |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 15.1 µs | 15.2 µs | 282.8 µs | 0.05× | 0.05× | verified |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 209.0 µs | 209.3 µs | 771.4 µs | 0.27× | 0.27× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 13.6 µs | 13.4 µs | 46.8 µs | 0.29× | 0.29× | verified |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 4.709 µs | 4.859 µs | 16.5 µs | 0.29× | 0.29× | verified |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 513.7 µs | 507.3 µs | 1.42 ms | 0.36× | 0.36× | verified |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 79.2 µs | 79.7 µs | 172.0 µs | 0.46× | 0.46× | verified |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 421.5 µs | 408.6 µs | 842.9 µs | 0.48× | 0.50× | verified |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 22.5 µs | 22.9 µs | 42.0 µs | 0.55× | 0.54× | verified |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 87.4 µs | 87.2 µs | 120.5 µs | 0.72× | 0.73× | verified |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 36.7 µs | 37.6 µs | 31.5 µs | 1.19× | 1.17× | verified |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 7.534 µs | 7.685 µs | 6.052 µs | 1.27× | 1.24× | verified |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 122.6 µs | 125.4 µs | 89.1 µs | 1.41× | 1.38× | verified |
| rules_apart | `{"p":0,"variant":"a2"}` | 132.2 µs | 133.5 µs | 57.8 µs | 2.31× | 2.29× | verified |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 4.438 µs | 4.418 µs | 1.453 µs | 3.04× | 3.05× | verified |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 2.074 µs | 2.014 µs | 0.581 µs | 3.47× | 3.57× | verified |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 3.296 µs | 3.216 µs | 0.922 µs | 3.49× | 3.57× | verified |
| rules_together | `{"p":0,"variant":"four_terms"}` | 71.7 µs | 71.4 µs | 20.2 µs | 3.53× | 3.54× | verified |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 138.4 µs | 135.3 µs | 35.9 µs | 3.77× | 3.85× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 170.7 µs | 169.3 µs | 37.1 µs | 4.56× | 4.60× | verified |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 815.6 µs | 830.2 µs | 162.3 µs | 5.12× | 5.03× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 1.43 ms | 1.40 ms | 272.6 µs | 5.12× | 5.24× | verified |
| rules_apart | `{"p":0,"variant":"a1"}` | 316.3 µs | 314.5 µs | 46.8 µs | 6.72× | 6.76× | verified |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 161.1 µs | 162.5 µs | 23.6 µs | 6.87× | 6.81× | verified |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 262.5 µs | 260.2 µs | 35.0 µs | 7.44× | 7.51× | verified |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 163.1 µs | 159.5 µs | 18.0 µs | 8.86× | 9.05× | verified |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 89.5 µs | 91.7 µs | 9.888 µs | 9.27× | 9.05× | verified |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 177.4 µs | 176.3 µs | 18.6 µs | 9.46× | 9.51× | verified |

- zym-1t: 10/28 cases faster; geomean 1.522×; best 0.043×; worst 9.46×.
- zym 16t: 10/28 cases faster; geomean 1.524×; best 0.043×; worst 9.51×.

## Legacy and Phase 4 workloads

| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |
|---|---|---:|---:|---:|---:|---:|---|
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.030 µs | 0.030 µs | 126.4 µs | 0.00× | 0.00× | verified |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 109.8 µs | 113.2 µs | 2.77 ms | 0.04× | 0.04× | verified |
| univar_mul_z | `{"len":2000}` | 68.3 µs | 68.2 µs | 1.09 ms | 0.06× | 0.06× | verified |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 520.1 µs | 530.6 µs | 6.59 ms | 0.08× | 0.08× | verified |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 4.117 µs | 3.998 µs | 48.2 µs | 0.08× | 0.09× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 150.7 µs | 182.1 µs | 1.69 ms | 0.11× | 0.09× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 151.4 µs | 155.5 µs | 1.44 ms | 0.11× | 0.10× | verified |
| univar_mul_z | `{"len":500}` | 16.9 µs | 16.9 µs | 75.8 µs | 0.22× | 0.22× | verified |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 739.9 µs | 730.1 µs | 3.26 ms | 0.22× | 0.23× | verified |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 31.26 ms | 165.68 ms | 699.59 ms | 0.24× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 261.6 µs | 2.72 ms | 6.98 ms | 0.39× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.24 ms | 42.20 ms | 107.68 ms | 0.39× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 41.6 µs | 41.7 µs | 102.9 µs | 0.40× | 0.40× | verified |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.91 ms | 49.30 ms | 114.44 ms | 0.43× | 0.15× | verified |
| univar_mul_z | `{"len":100}` | 3.196 µs | 3.206 µs | 5.720 µs | 0.56× | 0.56× | verified |
| solve_univar | `{"eq":"quad"}` | 26.6 µs | 18.3 µs | 30.1 µs | 0.61× | 0.88× | verified |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 655.7 µs | 711.6 µs | 1.04 ms | 0.69× | 0.63× | verified |
| solve_univar | `{"eq":"factored5"}` | 57.2 µs | 54.8 µs | 78.5 µs | 0.70× | 0.73× | verified |
| rules_expand | `{"d":12,"vars":4}` | 171.0 µs | 172.3 µs | 236.9 µs | 0.73× | 0.72× | verified |
| jacobian_5var | `{"entries":25,"vars":5}` | 37.3 µs | 33.6 µs | 41.7 µs | 0.80× | 0.89× | verified |
| rules_expand | `{"d":8,"vars":4}` | 61.3 µs | 61.1 µs | 75.0 µs | 0.81× | 0.82× | verified |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 450.4 µs | 4.09 ms | 4.92 ms | 0.83× | 0.09× | verified |
| diff_nested | `{"order":2,"var":"x"}` | 9.478 µs | 9.267 µs | 8.516 µs | 1.09× | 1.11× | verified |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 49.7 µs | 48.3 µs | 43.0 µs | 1.12× | 1.16× | verified |
| diff_nested | `{"order":1,"var":"x"}` | 2.745 µs | 2.685 µs | 2.314 µs | 1.16× | 1.19× | verified |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.57 ms | 6.47 ms | 3.99 ms | 1.62× | 0.39× | verified |
| fateman_z | `{"d":12,"in_terms":1820}` | 832.3 µs | 2.69 ms | 1.60 ms | 1.68× | 0.52× | verified |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 54.8 µs | 52.4 µs | 29.2 µs | 1.79× | 1.87× | verified |
| fateman_z | `{"d":10,"in_terms":1001}` | 365.8 µs | 950.3 µs | 445.1 µs | 2.14× | 0.82× | verified |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 5.70 ms | 25.12 ms | 11.28 ms | 2.23× | 0.50× | verified |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.22 ms | 1.89 ms | 791.9 µs | 2.39× | 1.54× | verified |
| fateman_z | `{"d":8,"in_terms":495}` | 148.6 µs | 341.4 µs | 135.2 µs | 2.52× | 1.10× | verified |
| rules_cancel | `{"deg":6,"vars":3}` | 129.3 µs | 72.7 µs | 12.6 µs | 5.78× | 10.28× | verified |

- zym-1t: 22/33 cases faster; geomean 0.434×; best 0.000×; worst 5.78×.
- zym 16t: 26/33 cases faster; geomean 0.276×; best 0.000×; worst 10.28×.

## Post-fix vs pre-fix performance (same harness, same host)

Ratio = post-fix / pre-fix min_ms from the full suite (lower is faster). Rows above 1.15× are possible fix costs; rows below 0.87× are wins.

| lib | case | params | pre | post | post/pre |
|---|---|---|---:|---:|---:|
| zym | solve_q_multi | `{"n":64,"rhs_cols":64}` | 4.03 ms | 8.83 ms | 2.19× |
| zym | solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 39.5 µs | 75.7 µs | 1.92× |
| zym | solve_univar | `{"eq":"quad"}` | 14.9 µs | 26.6 µs | 1.79× |
| zym | solve_univar | `{"eq":"factored5"}` | 32.4 µs | 57.2 µs | 1.77× |
| zym | fateman_z | `{"d":8,"in_terms":495}` | 122.4 µs | 210.8 µs | 1.72× |
| zym-1t | squarefree_z | `{"repeat":2,"vars":2}` | 18.4 µs | 31.2 µs | 1.70× |
| zym | jit_eval_large_dag | `{"phase":"compile","variant":"nocpe"}` | 48.6 µs | 79.0 µs | 1.63× |
| zym | inv_z | `{"n":32}` | 2.64 ms | 4.16 ms | 1.58× |
| zym-1t | solve_univar | `{"eq":"exp_log"}` | 8.436 µs | 13.1 µs | 1.55× |
| zym | fateman_z | `{"d":10,"in_terms":1001}` | 313.8 µs | 470.3 µs | 1.50× |
| zym-1t | rules_apart | `{"p":0,"variant":"a2"}` | 68.5 µs | 102.6 µs | 1.50× |
| zym-1t | solve_univar | `{"eq":"factored5"}` | 36.7 µs | 54.8 µs | 1.49× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"solve_inequality","vary":true}` | 15.26 ms | 22.29 ms | 1.46× |
| zym | expr_build_sum | `{"terms":8192}` | 837.8 µs | 1.22 ms | 1.46× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"refine","vary":true}` | 3.74 ms | 5.31 ms | 1.42× |
| zym | nullspace_z | `{"cols":64,"rows":32}` | 2.38 ms | 3.36 ms | 1.41× |
| zym-1t | rules_collect | `{"p":0,"variant":"three_var_50"}` | 95.9 µs | 132.6 µs | 1.38× |
| zym-1t | solve_univar | `{"eq":"quad"}` | 13.5 µs | 18.3 µs | 1.35× |
| zym | solve_poly_higher | `{"p":0,"variant":"cubic"}` | 18.7 µs | 25.2 µs | 1.34× |
| zym | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 290.2 µs | 383.9 µs | 1.32× |
| zym | solve_univar | `{"eq":"exp_log"}` | 6.753 µs | 8.866 µs | 1.31× |
| zym-1t | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"gpu-f32"}` | 2.18 ms | 2.85 ms | 1.30× |
| zym | solve_inequality | `{"p":0,"variant":"quad_x2_lt_4"}` | 5.840 µs | 7.604 µs | 1.30× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":true,"op":"diff","vary":false}` | 3.30 ms | 4.25 ms | 1.29× |
| zym | det_z | `{"n":48}` | 366.2 µs | 470.6 µs | 1.29× |
| zym | rules_cancel | `{"deg":6,"vars":3}` | 100.9 µs | 129.3 µs | 1.28× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"diff","vary":true}` | 4.63 ms | 5.92 ms | 1.28× |
| zym | univar_mul_zp | `{"len":1024,"p":998244353}` | 36.5 µs | 46.2 µs | 1.27× |
| zym | solve_q | `{"n":8,"rhs_cols":1}` | 5.860 µs | 7.313 µs | 1.25× |
| zym-1t | rules_apart | `{"p":0,"variant":"a1"}` | 233.8 µs | 290.5 µs | 1.24× |
| zym | fateman_z | `{"d":12,"in_terms":1820}` | 751.6 µs | 931.4 µs | 1.24× |
| zym-1t | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 147.1 µs | 182.1 µs | 1.24× |
| zym | audit_rules_leak | `{"calls":1000,"managed":true,"op":"apart","vary":true}` | 204.59 ms | 252.79 ms | 1.24× |
| zym | rank_z | `{"cols":96,"rows":64}` | 4.29 ms | 5.30 ms | 1.23× |
| zym | fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 25.35 ms | 31.26 ms | 1.23× |
| zym | jit_bode_50stage | `{"n_freq":100000,"phase":"sweep"}` | 1.98 ms | 2.42 ms | 1.23× |
| zym-1t | solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 127.1 µs | 155.5 µs | 1.22× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 64.1 µs | 78.5 µs | 1.22× |
| zym | audit_rules_leak | `{"calls":1000,"managed":false,"op":"apart","vary":true}` | 197.03 ms | 240.86 ms | 1.22× |
| zym-1t | audit_rules_leak | `{"calls":1000,"managed":false,"op":"cancel","vary":false}` | 14.01 ms | 17.08 ms | 1.22× |

- 342 (lib, case, params) pairs compared; geomean 1.027×; 69 rows outside [0.87, 1.15].

## Fix cost, drift-normalised (ratio-to-Symbolica, isolated best-of-five)

Ratio-of-ratios = (zym/Symbolica post) / (zym/Symbolica pre). This cancels host drift because both sides are measured against Symbolica in the same window. 1.00 means the fix cost nothing relative to the reference; >1.15 is a measurable slowdown, <0.87 a win.

| lib | case | params | pre zym/Sym | post zym/Sym | ratio-of-ratios |
|---|---|---|---:|---:|---:|
| zym-1t | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 1.57× | 5.12× | 3.26× |
| zym | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 1.55× | 5.03× | 3.25× |
| zym | isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.94× | 0.54× | 0.57× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.94× | 0.55× | 0.58× |
| zym | isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.48× | 0.29× | 0.59× |
| zym | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 2.30× | 1.38× | 0.60× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 2.33× | 1.41× | 0.60× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.48× | 0.29× | 0.61× |
| zym-1t | rules_together | `{"p":0,"variant":"four_terms"}` | 2.19× | 3.53× | 1.61× |
| zym | rules_together | `{"p":0,"variant":"four_terms"}` | 2.24× | 3.54× | 1.58× |
| zym | rules_apart | `{"p":0,"variant":"a2"}` | 1.52× | 2.29× | 1.51× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 6.15× | 9.27× | 1.51× |
| zym-1t | rules_apart | `{"p":0,"variant":"a2"}` | 1.56× | 2.31× | 1.48× |
| zym | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 6.20× | 9.05× | 1.46× |
| zym | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 2.70× | 3.85× | 1.43× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 2.70× | 3.77× | 1.40× |
| zym-1t | rules_apart | `{"p":0,"variant":"a1"}` | 4.88× | 6.72× | 1.38× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 3.91× | 5.24× | 1.34× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 3.93× | 5.12× | 1.30× |
| zym | rules_apart | `{"p":0,"variant":"a1"}` | 5.21× | 6.76× | 1.30× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 3.62× | 4.60× | 1.27× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 7.44× | 9.46× | 1.27× |
| zym | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 7.62× | 9.51× | 1.25× |
| zym-1t | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 1.02× | 0.83× | 0.82× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 3.76× | 4.56× | 1.21× |

- 90 cases; geomean 1.059×; 19 slower than 1.15×, 8 better than 0.87×.

## Post-fix leak and memory checks

- 30 managed leak-audit rows; 0 with a non-zero `base_big` delta; worst `fu` delta=0.
- peak RSS `audit_algebra_leak`: 8.59 MB
- peak RSS `audit_rules_leak`: 12.29 MB
- peak RSS `det_z`: 9.58 MB
- peak RSS `factor_mpoly`: 6.44 MB
- peak RSS `factor_z`: 5.88 MB
- peak RSS `fateman_zp`: 35.48 MB

