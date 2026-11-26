# Full-landscape report

source: `benchmarks/compare/results-full-landscape/pairs.tsv`

reference legs present: flint, symbolica, gmpy2, sympy, symengine, ginacsym, numpy, giac, msolve, alkahest, simplipy

## Domain E — rewriting, differentiation and simplification

families: rules_expand, rules_cancel, rules_apart, rules_together, rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k

zym-1t timed pairs in this domain: 14; zym timed pairs: 14

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| symbolica | 12 | 0.722 | 8/12 | 12 | 0.730 | 8/12 |
| sympy | 14 | 0.005 | 14/14 | 14 | 0.005 | 14/14 |
| symengine | 5 | 0.625 | 5/5 | 5 | 0.632 | 5/5 |
| ginacsym | 9 | 0.261 | 9/9 | 9 | 0.264 | 9/9 |
| giac | 11 | 0.193 | 10/11 | 11 | 0.196 | 10/11 |
| alkahest | 13 | 0.508 | 12/13 | 13 | 0.514 | 12/13 |
| simplipy | 1 | 0.078 | 1/1 | 1 | 0.077 | 1/1 |

### symbolica — per-pair detail (12 intersecting pairs)

| case | params | zym-1t ms | symbolica ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| diff_nested | `{"order":1,"var":"x"}` | 0.002725 | 0.002344 | 1.16254 | 0.002735 | 1.16681 |
| diff_nested | `{"order":2,"var":"x"}` | 0.009688 | 0.008676 | 1.11664 | 0.009909 | 1.14212 |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.0321 | 0.040616 | 0.790329 | 0.03219 | 0.792545 |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.021541 | 0.046438 | 0.463866 | 0.022232 | 0.478746 |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.013706 | 0.058059 | 0.23607 | 0.013876 | 0.238998 |
| rules_cancel | `{"deg":6,"vars":3}` | 0.012524 | 0.01076 | 1.16394 | 0.012754 | 1.18532 |
| rules_expand | `{"d":12,"vars":4}` | 0.146617 | 0.239692 | 0.611689 | 0.148801 | 0.620801 |
| rules_expand | `{"d":8,"vars":4}` | 0.0584 | 0.076124 | 0.767169 | 0.059011 | 0.775196 |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.036218 | 0.030768 | 1.17713 | 0.03711 | 1.20612 |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.008235 | 0.010039 | 0.820301 | 0.008205 | 0.817312 |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.019317 | 0.020349 | 0.949285 | 0.019417 | 0.954199 |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | 36.2387 | 101.758 | 0.356126 | 35.8903 | 0.352703 |

### sympy — per-pair detail (14 intersecting pairs)

| case | params | zym-1t ms | sympy ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| diff_nested | `{"order":1,"var":"x"}` | 0.002725 | 2.12974 | 0.0012795 | 0.002735 | 0.00128419 |
| diff_nested | `{"order":2,"var":"x"}` | 0.009688 | 8.81281 | 0.00109931 | 0.009909 | 0.00112439 |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.0321 | 27.0059 | 0.00118863 | 0.03219 | 0.00119196 |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.021541 | 3.51644 | 0.0061258 | 0.022232 | 0.00632231 |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.013706 | 3.1765 | 0.00431482 | 0.013876 | 0.00436833 |
| rules_cancel | `{"deg":6,"vars":3}` | 0.012524 | 2.50494 | 0.00499973 | 0.012754 | 0.00509155 |
| rules_expand | `{"d":12,"vars":4}` | 0.146617 | 35.7691 | 0.00409898 | 0.148801 | 0.00416004 |
| rules_expand | `{"d":8,"vars":4}` | 0.0584 | 12.1202 | 0.0048184 | 0.059011 | 0.00486881 |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.036218 | 0.286789 | 0.126288 | 0.03711 | 0.129398 |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.008235 | 0.470554 | 0.0175006 | 0.008205 | 0.0174369 |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.019317 | 0.789133 | 0.0244788 | 0.019417 | 0.0246055 |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | 36.2387 | 106744 | 0.000339491 | 35.8903 | 0.000336228 |
| trig_morrie | `{"func":"fu"}` | 0.164449 | 49.1101 | 0.00334858 | 0.167935 | 0.00341956 |
| trig_morrie | `{"func":"trigsimp"}` | 0.343456 | 58.8459 | 0.00583653 | 0.347143 | 0.00589918 |

### symengine — per-pair detail (5 intersecting pairs)

| case | params | zym-1t ms | symengine ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| diff_nested | `{"order":1,"var":"x"}` | 0.002725 | 0.005551 | 0.490903 | 0.002735 | 0.492704 |
| diff_nested | `{"order":2,"var":"x"}` | 0.009688 | 0.01566 | 0.618646 | 0.009909 | 0.632759 |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.0321 | 0.065673 | 0.488785 | 0.03219 | 0.490156 |
| rules_expand | `{"d":12,"vars":4}` | 0.146617 | 0.191351 | 0.76622 | 0.148801 | 0.777634 |
| rules_expand | `{"d":8,"vars":4}` | 0.0584 | 0.069571 | 0.83943 | 0.059011 | 0.848213 |

### ginacsym — per-pair detail (9 intersecting pairs)

| case | params | zym-1t ms | ginacsym ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| diff_nested | `{"order":1,"var":"x"}` | 0.002725 | 0.011502 | 0.236915 | 0.002735 | 0.237785 |
| diff_nested | `{"order":2,"var":"x"}` | 0.009688 | 0.038723 | 0.250187 | 0.009909 | 0.255894 |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.0321 | 0.156244 | 0.205448 | 0.03219 | 0.206024 |
| rules_cancel | `{"deg":6,"vars":3}` | 0.012524 | 0.027592 | 0.4539 | 0.012754 | 0.462235 |
| rules_expand | `{"d":12,"vars":4}` | 0.146617 | 0.772477 | 0.189801 | 0.148801 | 0.192628 |
| rules_expand | `{"d":8,"vars":4}` | 0.0584 | 0.262946 | 0.222099 | 0.059011 | 0.224423 |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.036218 | 0.083287 | 0.434858 | 0.03711 | 0.445568 |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.008235 | 0.035556 | 0.231606 | 0.008205 | 0.230763 |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.019317 | 0.080371 | 0.240348 | 0.019417 | 0.241592 |

### giac — per-pair detail (11 intersecting pairs)

| case | params | zym-1t ms | giac ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| diff_nested | `{"order":1,"var":"x"}` | 0.002725 | 0.035737 | 0.0762515 | 0.002735 | 0.0765313 |
| diff_nested | `{"order":2,"var":"x"}` | 0.009688 | 0.25013 | 0.0387319 | 0.009909 | 0.0396154 |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.0321 | 0.217909 | 0.147309 | 0.03219 | 0.147722 |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.021541 | 0.061977 | 0.347564 | 0.022232 | 0.358714 |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.013706 | 0.042319 | 0.323873 | 0.013876 | 0.327891 |
| rules_cancel | `{"deg":6,"vars":3}` | 0.012524 | 0.090761 | 0.137989 | 0.012754 | 0.140523 |
| rules_expand | `{"d":12,"vars":4}` | 0.146617 | 5.09648 | 0.0287683 | 0.148801 | 0.0291968 |
| rules_expand | `{"d":8,"vars":4}` | 0.0584 | 0.893214 | 0.0653819 | 0.059011 | 0.0660659 |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.036218 | 0.013575 | 2.66799 | 0.03711 | 2.7337 |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.008235 | 0.0159 | 0.517925 | 0.008205 | 0.516038 |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.019317 | 0.023894 | 0.808446 | 0.019417 | 0.812631 |

### alkahest — per-pair detail (13 intersecting pairs)

| case | params | zym-1t ms | alkahest ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| diff_nested | `{"order":1,"var":"x"}` | 0.002725 | 0.012243 | 0.222576 | 0.002735 | 0.223393 |
| diff_nested | `{"order":2,"var":"x"}` | 0.009688 | 0.03218 | 0.301057 | 0.009909 | 0.307924 |
| jacobian_5var | `{"entries":25,"vars":5}` | 0.0321 | 0.199194 | 0.161149 | 0.03219 | 0.161601 |
| rules_apart | `{"p":0,"variant":"a1"}` | 0.021541 | 0.041217 | 0.522624 | 0.022232 | 0.539389 |
| rules_apart | `{"p":0,"variant":"a2"}` | 0.013706 | 0.033172 | 0.41318 | 0.013876 | 0.418305 |
| rules_cancel | `{"deg":6,"vars":3}` | 0.012524 | 0.285298 | 0.043898 | 0.012754 | 0.0447041 |
| rules_expand | `{"d":12,"vars":4}` | 0.146617 | 0.317199 | 0.462224 | 0.148801 | 0.469109 |
| rules_expand | `{"d":8,"vars":4}` | 0.0584 | 0.107363 | 0.543949 | 0.059011 | 0.54964 |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 0.036218 | 0.05859 | 0.61816 | 0.03711 | 0.633385 |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 0.008235 | 0.014577 | 0.564931 | 0.008205 | 0.562873 |
| rules_together | `{"p":0,"variant":"four_terms"}` | 0.019317 | 0.062748 | 0.30785 | 0.019417 | 0.309444 |
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | 36.2387 | 69.4656 | 0.521679 | 35.8903 | 0.516663 |
| trig_morrie | `{"func":"trigsimp"}` | 0.343456 | 0.003306 | 103.889 | 0.347143 | 105.004 |

### simplipy — per-pair detail (1 intersecting pairs)

| case | params | zym-1t ms | simplipy ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| simplify_fast_10k | `{"variant":"splitmix64_d6"}` | 36.2387 | 467.125 | 0.0775782 | 35.8903 | 0.0768324 |

## What Domain E shows

Domain E scores seven reference libraries — symbolica, alkahest, symengine, ginacsym, giac, simplipy and sympy — over 14 case/param pairs. zym-1t is faster than every scored reference library on geometric mean (ratio = zym-1t min_ms / reference min_ms, so below 1 means zym is faster): symbolica 0.722 over 12 pairs with 8 zym wins, symengine 0.625 (5/5), alkahest 0.508 (12/13), ginacsym 0.261 (9/9), giac 0.193 (10/11), simplipy 0.078 (1/1) and sympy 0.005 (14/14). The zym engine is the fastest measured leg on 9 of the 14 case/param pairs, and the margin grows with the size of the workload: simplify_fast_10k costs 36.2387 ms against symbolica's 101.758 ms (0.356126), alkahest's 69.4656 ms (0.521679), simplipy's 467.125 ms (0.0775782) and sympy's 106744 ms (0.000339491); jacobian_5var costs 0.0321 ms against symbolica's 0.040616 ms (0.790329), symengine's 0.065673 ms (0.488785) and sympy's 27.0059 ms (0.00118863). The domain is not a clean sweep: five of the 14 pairs go the other way — symbolica wins both diff_nested orders, where zym costs 1.16254x symbolica's time (0.002725 ms vs 0.002344 ms) and 1.11664x (0.009688 ms vs 0.008676 ms), and rules_cancel, where zym costs 1.16394x (0.012524 ms vs 0.01076 ms); giac wins x^12-1 factorisation, where zym costs 2.66799x (0.036218 ms vs 0.013575 ms); and alkahest wins trigsimp by two orders of magnitude, where zym costs 103.889x (0.343456 ms vs 0.003306 ms). The narrowest zym-1t win is rules_together, 0.019317 ms against symbolica's 0.020349 ms (0.949285). The 16-thread zym leg tracks the single-thread leg within about 2% (symbolica gm_ratio_16t 0.730 vs gm_ratio 0.722), so threading does not change any conclusion.

## Fastest per case

Fastest measured leg for every case/params, including both zym legs (the same engine at 1 and 16 threads): rules_expand d=8 — zym-1t 0.0584 ms; rules_expand d=12 — zym-1t 0.146617 ms; rules_cancel — symbolica 0.01076 ms; rules_apart a1 — zym-1t 0.021541 ms; rules_apart a2 — zym-1t 0.013706 ms; rules_together — zym-1t 0.019317 ms; rules_factor_expr x12_minus_1 — giac 0.013575 ms; rules_factor_expr xy_squared_diff — zym 0.008205 ms (zym-1t 0.008235 ms); diff_nested order 1 — symbolica 0.002344 ms; diff_nested order 2 — symbolica 0.008676 ms; jacobian_5var — zym-1t 0.0321 ms; trig_morrie fu — zym-1t 0.164449 ms; trig_morrie trigsimp — alkahest 0.003306 ms; simplify_fast_10k — zym 35.8903 ms (zym-1t 36.2387 ms).

## Measurement basis

Every leg times in-process library calls; none times a shell round-trip. zym and zym-1t are release builds of examples/cross_bench.rs (zym-1t runs with RAYON_NUM_THREADS=1). symbolica is the standalone Rust binary benchmarks/symbolica_bench/target/release/symbolica-bench calling Symbolica's public API. sympy, symengine and ginacsym are driven by python3 benchmarks/compare/run_python.py --lib <tag>, which calls the Python API in-process. alkahest and simplipy are standalone Rust harnesses under benchmarks/compare/harnesses/. giac is the only per-case CLI process: benchmarks/compare/harnesses/giac/run launches build/giac-bench --one <idx> under timeout once per (case, params) spec, and driver.cc runs the warm-up plus timed reps inside that process, so the process launch is outside the timed region but every case gets a fresh process. In all legs a process does one untimed warm-up and then its timed reps; run_full_landscape.sh starts five fresh processes per (library, case, params) and merge_full_landscape.py reports the minimum min_ms over those five.

## Not measured

No library assigned to this domain lacks a timed pair: all seven (symbolica, alkahest, symengine, ginacsym, giac, simplipy, sympy) appear in the table with at least one pair. flint, gmpy2, numpy and msolve have no record at all in these nine families — results-full-landscape/plan.json schedules gmpy2 only for bigint/polynomial cases, flint only for numeric/polynomial cases, msolve only for groebner_fp/groebner_q/solve_poly_system and numpy only for the JIT families — so they have no timed pair in Domain E and are not scored here; the tool's "reference legs present" line is the global pairs.tsv roster, not a Domain E roster. At case level, 33 of the 126 (library, case, params) rows are explicit skips:

- simplipy (13 of 14): no diff/Jacobian, apart, cancel, expand, factor, together, fu or trigsimp entry point — its public API is ac_simplify plus notation conversion, so only simplify_fast_10k is measurable.
- symengine (9 of 14): 0.15.0 bindings expose no apart, cancel, together or simplify/rewrite engine; factor() is integer-only; no fu/trigsimp.
- ginacsym (5 of 14): apart returns the input unchanged on both fixtures, Simplify is not a fu/trigsimp engine, and ginacsympy.simplify segfaults partway through the 10,000-expression corpus at a non-deterministic point, so simplify_fast_10k has no timing.
- giac (3 of 14): no fu engine, no trigsimp entry point matching the fingerprint, and its renderer is not byte-identical to the zym canonical printer required for the simplify_fast_10k corpus digest.
- symbolica (2 of 14): no Fu/trigsimp/simplify front end, so both trig_morrie variants are skipped.
- alkahest (1 of 14): no Fu algorithm, so trig_morrie/fu is skipped; trigsimp is measured.
- sympy: none skipped.

## Data notes

- Spot-checks: five named ratios recomputed from merged/*.jsonl (symbolica simplify 0.356126, giac factor 2.66799, alkahest trigsimp 103.889, symengine expand d=8 0.83943, sympy jacobian 0.00118863) agree with the table; a row-for-row comparison of all 126 Domain E pairs.tsv rows against merged/*.jsonl found no mismatch, and merged/verification.md reports 0 checksum mismatches over the 820-record merged set.
- The only cross-run checksum conflict in Domain E is ginacsym's jacobian_5var, and it is confined to the informational ops counter (128 vs 130); all j* values are identical (merged/ginacsym.jsonl note).
- 11 of the 93 timed records use reps=1 inside each process (six of the seven rules_cancel legs — all but sympy's — and five simplify_fast_10k legs — all but simplipy's) and 8 use reps=2 (diff_nested order 2); the reported number is still the minimum over five fresh processes, but within-process variance is not measured for those pairs.
- The --overhead msolve=1.7239369917660952 argument has no effect on Domain E: msolve has no pair here, so n_ratios_net is 0 and no net column is printed.
