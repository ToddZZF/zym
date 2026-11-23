# Phase 4 checksum verification

Raw records: 347; groups: 131; mismatches: 0; groups without zym baseline: 8

| Case | Params | Ref | Keys | max abs | max rel | Status |
|---|---|---|---:|---:|---:|---|
| `ac_replace_sum` | `{"hits": 0, "rule": "pair", "terms": 1000}` | symbolica | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `ac_replace_sum` | `{"hits": 0, "rule": "pair", "terms": 1000}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `ac_replace_sum` | `{"hits": 0, "rule": "pow", "terms": 1000}` | symbolica | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `ac_replace_sum` | `{"hits": 0, "rule": "pow", "terms": 1000}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `ac_replace_sum` | `{"hits": 1000, "rule": "pow", "terms": 1000}` | symbolica | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `ac_replace_sum` | `{"hits": 1000, "rule": "pow", "terms": 1000}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `ac_replace_sum` | `{"hits": 500, "rule": "pair", "terms": 1000}` | symbolica | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `ac_replace_sum` | `{"hits": 500, "rule": "pair", "terms": 1000}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `ac_replace_sum` | `{}` | * | 0 | 0.000e+00 | 0.000e+00 | no zym baseline |
| `diff_nested` | `{"order": 1, "var": "x"}` | symbolica | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `diff_nested` | `{"order": 1, "var": "x"}` | symengine | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `diff_nested` | `{"order": 1, "var": "x"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `diff_nested` | `{"order": 2, "var": "x"}` | symbolica | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `diff_nested` | `{"order": 2, "var": "x"}` | symengine | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `diff_nested` | `{"order": 2, "var": "x"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `fateman_z` | `{"d": 10, "in_terms": 1001}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `fateman_z` | `{"d": 12, "in_terms": 1820}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `fateman_z` | `{"d": 14, "in_terms": 3060}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `fateman_z` | `{"d": 8, "in_terms": 495}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `fateman_zp` | `{"d": 10, "in_terms": 1001, "p": 998244353}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `fateman_zp` | `{"d": 15, "in_terms": 3876, "p": 998244353}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `fateman_zp` | `{"d": 20, "in_terms": 10626, "p": 998244353}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `gcd_z` | `{"a_terms": 34, "b_terms": 33, "size": "medium", "vars": 3}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `gcd_zp` | `{"a_terms": 34, "b_terms": 33, "p": 998244353, "size": "medium", "vars": 3}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `jacobian_5var` | `{"entries": 25, "vars": 5}` | symbolica | 25 | 0.000e+00 | 0.000e+00 | PASS |
| `jacobian_5var` | `{"entries": 25, "vars": 5}` | symengine | 25 | 0.000e+00 | 0.000e+00 | PASS |
| `jacobian_5var` | `{"entries": 25, "vars": 5}` | sympy | 25 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_bode_50stage` | `{"n_freq": 100000, "phase": "end2end"}` | numpy | 7 | 1.233e-290 | 1.233e-290 | PASS |
| `jit_bode_50stage` | `{"n_freq": 100000, "phase": "end2end"}` | sympy | 7 | 1.233e-290 | 1.233e-290 | PASS |
| `jit_bode_50stage` | `{"n_freq": 100000, "phase": "sweep"}` | numpy | 7 | 1.233e-290 | 1.233e-290 | PASS |
| `jit_bode_50stage` | `{"n_freq": 100000, "phase": "sweep"}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | skipped: Symbolica path does not expose an MNA transfer function or complex batch evaluator |
| `jit_bode_50stage` | `{"n_freq": 100000, "phase": "sweep"}` | symengine | 0 | 0.000e+00 | 0.000e+00 | skipped: SymEngine wheel has no complex batch evaluator |
| `jit_bode_50stage` | `{"n_freq": 100000, "phase": "sweep"}` | sympy | 7 | 1.233e-290 | 1.233e-290 | PASS |
| `jit_bode_50stage` | `{"nodes": 50, "phase": "solve"}` | numpy | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_bode_50stage` | `{"nodes": 50, "phase": "solve"}` | sympy | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_large_dag` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | numpy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_large_dag` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | symbolica | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_large_dag` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_large_dag` | `{"n_pts": 65536, "phase": "eval"}` | * | 0 | 0.000e+00 | 0.000e+00 | no zym baseline |
| `jit_eval_large_dag` | `{"phase": "compile", "variant": "default"}` | numpy | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_large_dag` | `{"phase": "compile", "variant": "default"}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_large_dag` | `{"phase": "compile", "variant": "default"}` | sympy | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 1000000, "phase": "eval", "tier": "cpu"}` | numpy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 1000000, "phase": "eval", "tier": "cpu"}` | symbolica | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 1000000, "phase": "eval", "tier": "cpu"}` | symengine | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 1000000, "phase": "eval", "tier": "cpu"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 1024, "phase": "eval", "tier": "cpu"}` | numpy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 1024, "phase": "eval", "tier": "cpu"}` | symbolica | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 1024, "phase": "eval", "tier": "cpu"}` | symengine | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 1024, "phase": "eval", "tier": "cpu"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | numpy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | symbolica | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | symengine | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"phase": "compile", "tier": "cpu"}` | numpy | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"phase": "compile", "tier": "cpu"}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `jit_eval_medium` | `{"phase": "compile", "tier": "cpu"}` | symengine | 0 | 0.000e+00 | 0.000e+00 | skipped: SymEngine Python wheel has no Lambdify; LLVM backend not exposed |
| `jit_eval_medium` | `{"phase": "compile", "tier": "cpu"}` | sympy | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `rules_cancel` | `{"deg": 6, "vars": 3}` | symbolica | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `rules_cancel` | `{"deg": 6, "vars": 3}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `rules_cancel` | `{}` | * | 0 | 0.000e+00 | 0.000e+00 | no zym baseline |
| `rules_expand` | `{"d": 12, "vars": 4}` | symbolica | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `rules_expand` | `{"d": 12, "vars": 4}` | symengine | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `rules_expand` | `{"d": 12, "vars": 4}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `rules_expand` | `{"d": 8, "vars": 4}` | symbolica | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `rules_expand` | `{"d": 8, "vars": 4}` | symengine | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `rules_expand` | `{"d": 8, "vars": 4}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `simplify_nontrig_fastskip` | `{"func": "fu", "terms": 500}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `simplify_nontrig_fastskip` | `{"func": "trigsimp", "terms": 500}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `simplify_nontrig_fastskip` | `{}` | * | 0 | 0.000e+00 | 0.000e+00 | no zym baseline |
| `solve_lin_sys_16` | `{"component_size": 8, "components": 2, "regime": "large", "vars": 16}` | symbolica | 7 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_lin_sys_16` | `{"component_size": 8, "components": 2, "regime": "large", "vars": 16}` | symengine | 7 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_lin_sys_16` | `{"component_size": 8, "components": 2, "regime": "large", "vars": 16}` | sympy | 7 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_lin_sys_16` | `{"component_size": 8, "components": 2, "regime": "small", "vars": 16}` | symbolica | 7 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_lin_sys_16` | `{"component_size": 8, "components": 2, "regime": "small", "vars": 16}` | symengine | 7 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_lin_sys_16` | `{"component_size": 8, "components": 2, "regime": "small", "vars": 16}` | sympy | 7 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_univar` | `{"eq": "exp_log"}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | skipped: Symbolica Atom::solve returns no branches for transcendental isolation |
| `solve_univar` | `{"eq": "exp_log"}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_univar` | `{"eq": "factored5"}` | symbolica | 6 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_univar` | `{"eq": "factored5"}` | sympy | 6 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_univar` | `{"eq": "quad"}` | symbolica | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_univar` | `{"eq": "quad"}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `solve_univar` | `{}` | * | 0 | 0.000e+00 | 0.000e+00 | no zym baseline |
| `sparse_mul_zp` | `{"p": 998244353, "terms": 1000, "vars": 3}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `trig_identities_batch` | `{"func": "fu", "n": 10}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `trig_identities_batch` | `{"func": "trigsimp", "n": 10}` | sympy | 3 | 0.000e+00 | 0.000e+00 | PASS |
| `trig_identities_batch` | `{}` | * | 0 | 0.000e+00 | 0.000e+00 | no zym baseline |
| `trig_morrie` | `{"func": "fu"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `trig_morrie` | `{"func": "trigsimp"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `trig_morrie` | `{}` | * | 0 | 0.000e+00 | 0.000e+00 | no zym baseline |
| `trig_nested` | `{"func": "fu"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `trig_nested` | `{"func": "simplify"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `trig_nested` | `{"func": "trigsimp"}` | sympy | 2 | 0.000e+00 | 0.000e+00 | PASS |
| `trig_nested` | `{}` | * | 0 | 0.000e+00 | 0.000e+00 | no zym baseline |
| `univar_mul_z` | `{"len": 100}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `univar_mul_z` | `{"len": 2000}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
| `univar_mul_z` | `{"len": 500}` | symbolica | 0 | 0.000e+00 | 0.000e+00 | PASS |
