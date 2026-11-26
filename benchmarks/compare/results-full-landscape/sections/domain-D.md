# Domain D — Linear algebra and integer normal forms

Families: `det_z`, `solve_q`, `sym_matrix`, `int_forms` — 17 timed `(case, params)` pairs
(7 `det_z`, 4 `solve_q`, 3 `sym_matrix`, 3 `int_forms`), and all 17 are timed for both zym tags.
The scored references are the five the contract assigns to this domain — flint, giac, symengine,
ginacsym, sympy (`landscape_report.py:109`) — and no other library enters the table.
Ratio = `zym min_ms / reference min_ms`, so **below 1 means zym is faster**. `zym-1t` is the
single-thread build (`RAYON_NUM_THREADS=1`, `run_full_landscape.sh:407`); `zym` is the 16-thread
build and appears in the detail tables as `ratio_16t`. Every leg is measured in fresh processes:
five campaign runs per pair, one untimed warm-up and then `reps` timed calls inside each process;
the reported number is the minimum `min_ms` over the five runs (`merge_full_landscape.py:285-288`).

## Aggregate by reference library

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| flint | 14 | 2.608 | 1/14 | 14 | 1.753 | 3/14 |
| sympy | 17 | 0.012 | 17/17 | 17 | 0.009 | 17/17 |
| symengine | 14 | 0.111 | 12/14 | 14 | 0.075 | 12/14 |
| ginacsym | 14 | 0.044 | 13/14 | 14 | 0.030 | 13/14 |
| giac | 11 | 0.576 | 7/11 | 11 | 0.348 | 8/11 |

`intersection` is the number of `(case, params)` pairs the library and zym-1t both timed;
`gm_ratio` is the geometric mean of those ratios and `gm_ratio_16t` the same for the 16-thread
build. `zym_wins` counts ratios strictly below 1. The intersection is smaller than 17 for four
libraries because they skip some families (see **Not measured**); no missing pair is imputed.

## What the domain shows

FLINT is the library to beat and zym does not beat it: the single-thread geometric mean is
**2.608x** with 1 win in 14 (`solve_q n=16`, 0.052259 ms vs 0.053921 ms, ratio 0.969), and 16
threads improve that only to **1.753x** with 3 wins in 14. The biggest loss to FLINT is integer HNF:
`int_forms/hnf_8x8` costs zym-1t 0.087464 ms against FLINT's 0.007534 ms (**11.609x**), and 16
threads barely move it (0.085592 ms, 11.361x); SNF is 4.806x (0.008857 vs 0.001843 ms) and LLL is
2.251x (0.027422 vs 0.012183 ms). Determinants span 0.002364 ms (n=8) to 23.570 ms (n=128)
single-threaded; 16 threads take n=128 to 6.595 ms and n=96 to 1.613 ms, enough to beat FLINT at
n=48 (0.387712 vs 0.451792) and n=96 (1.613503 vs 2.451074) while FLINT keeps n=8, 16, 32 and 64.
GIAC owns one absolute point: `det_z n=128` at 5.038022 ms, ahead of FLINT (5.282003) and zym-16t
(6.595328, ratio 1.309x).

Against the interpreted/CAS legs the sign reverses: geometric means are **0.0119** vs SymPy
(17/17), **0.0440** vs ginacsym (13/14), **0.111** vs SymEngine (12/14) and **0.576** vs GIAC
(7/11). The SymPy margin is large in absolute terms — `det_z n=128` is 23.570 ms for zym-1t against
8,237.858 ms (0.002861x), and 6.595 ms with 16 threads (0.000801x) — yet across the 70 scored pairs
zym loses **20** of them (flint 13, symengine 2, ginacsym 1, giac 4), every one listed
with its ratio in the next section.

## Where zym loses

All 20 pairs with ratio >= 1, largest loss first (ratio = zym-1t / reference; `ratio_16t`
is the 16-thread build against the same reference):

| lib | case | params | zym-1t ms | ref ms | ratio | ratio_16t |
|---|---|---:|---:|---:|---:|---:|
| symengine | sym_matrix | `{"variant":"solve_4x4"}` | 0.347957 | 0.012915 | 26.942083 | 26.829501 |
| flint | int_forms | `{"variant":"hnf_8x8"}` | 0.087464 | 0.007534 | 11.609238 | 11.360765 |
| symengine | sym_matrix | `{"variant":"det_4x4"}` | 0.045887 | 0.005511 | 8.326438 | 8.348213 |
| flint | int_forms | `{"variant":"snf_6x6"}` | 0.008857 | 0.001843 | 4.805751 | 4.794900 |
| flint | det_z | `{"n":96}` | 11.598621 | 2.451074 | 4.732057 | 0.658284 |
| giac | det_z | `{"n":96}` | 11.598621 | 2.470898 | 4.694091 | 0.653003 |
| giac | det_z | `{"n":128}` | 23.570044 | 5.038022 | 4.678432 | 1.309111 |
| flint | det_z | `{"n":128}` | 23.570044 | 5.282003 | 4.462331 | 1.248641 |
| ginacsym | sym_matrix | `{"variant":"det_4x4"}` | 0.045887 | 0.010349 | 4.433955 | 4.445550 |
| flint | det_z | `{"n":32}` | 0.459286 | 0.123263 | 3.726065 | 1.356741 |
| flint | det_z | `{"n":48}` | 1.383764 | 0.451792 | 3.062834 | 0.858165 |
| flint | det_z | `{"n":64}` | 2.392873 | 0.873157 | 2.740484 | 2.763028 |
| giac | det_z | `{"n":64}` | 2.392873 | 1.053116 | 2.272184 | 2.290875 |
| flint | int_forms | `{"variant":"lll_10x10"}` | 0.027422 | 0.012183 | 2.250841 | 2.256587 |
| flint | solve_q | `{"n":32,"rhs_cols":1}` | 0.396899 | 0.202832 | 1.956787 | 1.919687 |
| flint | solve_q | `{"n":64,"rhs_cols":1}` | 1.701981 | 1.051684 | 1.618339 | 1.656138 |
| flint | det_z | `{"n":16}` | 0.039184 | 0.024797 | 1.580191 | 1.561600 |
| flint | det_z | `{"n":8}` | 0.002364 | 0.001512 | 1.563492 | 1.557540 |
| giac | solve_q | `{"n":64,"rhs_cols":1}` | 1.701981 | 1.255949 | 1.355135 | 1.386787 |
| flint | solve_q | `{"n":8,"rhs_cols":1}` | 0.005310 | 0.004949 | 1.072944 | 1.074965 |

16 threads turn 3 of these into wins (flint det_z n=96 0.658x, giac det_z n=96 0.653x, flint det_z n=48 0.858x);
the remaining 17 stay above 1. The losses are not marginal: 18 of the
20 are at least 1.5x and 14 are at least 2x.

## Per-pair detail

Generated by `landscape_report.py`'s `detail_table`; `ratio` is zym-1t/reference, `ratio_16t` is
zym-16t/reference.

### flint — per-pair detail (14 intersecting pairs)

| case | params | zym-1t ms | flint ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| det_z | `{"n":128}` | 23.57 | 5.282 | 4.46233 | 6.59533 | 1.24864 |
| det_z | `{"n":16}` | 0.039184 | 0.024797 | 1.58019 | 0.038723 | 1.5616 |
| det_z | `{"n":32}` | 0.459286 | 0.123263 | 3.72607 | 0.167236 | 1.35674 |
| det_z | `{"n":48}` | 1.38376 | 0.451792 | 3.06283 | 0.387712 | 0.858165 |
| det_z | `{"n":64}` | 2.39287 | 0.873157 | 2.74048 | 2.41256 | 2.76303 |
| det_z | `{"n":8}` | 0.002364 | 0.001512 | 1.56349 | 0.002355 | 1.55754 |
| det_z | `{"n":96}` | 11.5986 | 2.45107 | 4.73206 | 1.6135 | 0.658284 |
| int_forms | `{"variant":"hnf_8x8"}` | 0.087464 | 0.007534 | 11.6092 | 0.085592 | 11.3608 |
| int_forms | `{"variant":"lll_10x10"}` | 0.027422 | 0.012183 | 2.25084 | 0.027492 | 2.25659 |
| int_forms | `{"variant":"snf_6x6"}` | 0.008857 | 0.001843 | 4.80575 | 0.008837 | 4.7949 |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052259 | 0.053921 | 0.969177 | 0.051698 | 0.958773 |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.396899 | 0.202832 | 1.95679 | 0.389374 | 1.91969 |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.70198 | 1.05168 | 1.61834 | 1.74173 | 1.65614 |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.00531 | 0.004949 | 1.07294 | 0.00532 | 1.07496 |

### sympy — per-pair detail (17 intersecting pairs)

| case | params | zym-1t ms | sympy ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| det_z | `{"n":128}` | 23.57 | 8237.86 | 0.00286119 | 6.59533 | 0.000800612 |
| det_z | `{"n":16}` | 0.039184 | 11.6303 | 0.00336913 | 0.038723 | 0.00332949 |
| det_z | `{"n":32}` | 0.459286 | 104.33 | 0.00440224 | 0.167236 | 0.00160295 |
| det_z | `{"n":48}` | 1.38376 | 377.935 | 0.00366138 | 0.387712 | 0.00102587 |
| det_z | `{"n":64}` | 2.39287 | 890.714 | 0.00268647 | 2.41256 | 0.00270856 |
| det_z | `{"n":8}` | 0.002364 | 1.08004 | 0.00218881 | 0.002355 | 0.00218047 |
| det_z | `{"n":96}` | 11.5986 | 3245.57 | 0.00357367 | 1.6135 | 0.00049714 |
| int_forms | `{"variant":"hnf_8x8"}` | 0.087464 | 5.07174 | 0.0172453 | 0.085592 | 0.0168762 |
| int_forms | `{"variant":"lll_10x10"}` | 0.027422 | 0.048091 | 0.570211 | 0.027492 | 0.571666 |
| int_forms | `{"variant":"snf_6x6"}` | 0.008857 | 0.162667 | 0.0544487 | 0.008837 | 0.0543257 |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052259 | 1.71517 | 0.0304686 | 0.051698 | 0.0301415 |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.396899 | 7.03738 | 0.0563987 | 0.389374 | 0.0553294 |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.70198 | 45.5257 | 0.037385 | 1.74173 | 0.0382582 |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.00531 | 0.62575 | 0.00848582 | 0.00532 | 0.0085018 |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.044404 | 1.67914 | 0.0264445 | 0.044294 | 0.026379 |
| sym_matrix | `{"variant":"det_4x4"}` | 0.045887 | 12.4018 | 0.00370004 | 0.046007 | 0.00370972 |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.347957 | 16.7747 | 0.020743 | 0.346503 | 0.0206563 |

### symengine — per-pair detail (14 intersecting pairs)

| case | params | zym-1t ms | symengine ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| det_z | `{"n":128}` | 23.57 | 731.608 | 0.0322168 | 6.59533 | 0.00901484 |
| det_z | `{"n":16}` | 0.039184 | 0.547203 | 0.0716078 | 0.038723 | 0.0707653 |
| det_z | `{"n":32}` | 0.459286 | 5.95963 | 0.0770662 | 0.167236 | 0.0280615 |
| det_z | `{"n":48}` | 1.38376 | 22.6597 | 0.0610673 | 0.387712 | 0.0171102 |
| det_z | `{"n":64}` | 2.39287 | 58.9608 | 0.0405841 | 2.41256 | 0.040918 |
| det_z | `{"n":8}` | 0.002364 | 0.046538 | 0.0507972 | 0.002355 | 0.0506038 |
| det_z | `{"n":96}` | 11.5986 | 235.491 | 0.049253 | 1.6135 | 0.00685166 |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052259 | 0.99725 | 0.0524031 | 0.051698 | 0.0518406 |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.396899 | 13.6625 | 0.0290502 | 0.389374 | 0.0284994 |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.70198 | 209.09 | 0.00813996 | 1.74173 | 0.00833008 |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.00531 | 0.085141 | 0.0623671 | 0.00532 | 0.0624846 |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.044404 | 0.197813 | 0.224475 | 0.044294 | 0.223919 |
| sym_matrix | `{"variant":"det_4x4"}` | 0.045887 | 0.005511 | 8.32644 | 0.046007 | 8.34821 |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.347957 | 0.012915 | 26.9421 | 0.346503 | 26.8295 |

### ginacsym — per-pair detail (14 intersecting pairs)

| case | params | zym-1t ms | ginacsym ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| det_z | `{"n":128}` | 23.57 | 3157.32 | 0.00746522 | 6.59533 | 0.0020889 |
| det_z | `{"n":16}` | 0.039184 | 1.00643 | 0.0389337 | 0.038723 | 0.0384757 |
| det_z | `{"n":32}` | 0.459286 | 12.2908 | 0.0373683 | 0.167236 | 0.0136066 |
| det_z | `{"n":48}` | 1.38376 | 58.6435 | 0.0235962 | 0.387712 | 0.00661133 |
| det_z | `{"n":64}` | 2.39287 | 171.28 | 0.0139706 | 2.41256 | 0.0140855 |
| det_z | `{"n":8}` | 0.002364 | 0.066385 | 0.0356105 | 0.002355 | 0.0354749 |
| det_z | `{"n":96}` | 11.5986 | 934.66 | 0.0124094 | 1.6135 | 0.0017263 |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052259 | 1.79045 | 0.0291877 | 0.051698 | 0.0288744 |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.396899 | 17.0193 | 0.0233206 | 0.389374 | 0.0228784 |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.70198 | 200.166 | 0.00850286 | 1.74173 | 0.00870146 |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.00531 | 0.177635 | 0.0298928 | 0.00532 | 0.0299491 |
| sym_matrix | `{"variant":"charpoly_4x4"}` | 0.044404 | 0.058531 | 0.758641 | 0.044294 | 0.756761 |
| sym_matrix | `{"variant":"det_4x4"}` | 0.045887 | 0.010349 | 4.43395 | 0.046007 | 4.44555 |
| sym_matrix | `{"variant":"solve_4x4"}` | 0.347957 | 3.17647 | 0.109542 | 0.346503 | 0.109084 |

### giac — per-pair detail (11 intersecting pairs)

| case | params | zym-1t ms | giac ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| det_z | `{"n":128}` | 23.57 | 5.03802 | 4.67843 | 6.59533 | 1.30911 |
| det_z | `{"n":16}` | 0.039184 | 0.18042 | 0.217182 | 0.038723 | 0.214627 |
| det_z | `{"n":32}` | 0.459286 | 1.22532 | 0.374829 | 0.167236 | 0.136483 |
| det_z | `{"n":48}` | 1.38376 | 2.46668 | 0.560982 | 0.387712 | 0.15718 |
| det_z | `{"n":64}` | 2.39287 | 1.05312 | 2.27218 | 2.41256 | 2.29087 |
| det_z | `{"n":8}` | 0.002364 | 0.034946 | 0.0676472 | 0.002355 | 0.0673897 |
| det_z | `{"n":96}` | 11.5986 | 2.4709 | 4.69409 | 1.6135 | 0.653003 |
| solve_q | `{"n":16,"rhs_cols":1}` | 0.052259 | 0.374877 | 0.139403 | 0.051698 | 0.137907 |
| solve_q | `{"n":32,"rhs_cols":1}` | 0.396899 | 0.397149 | 0.999371 | 0.389374 | 0.980423 |
| solve_q | `{"n":64,"rhs_cols":1}` | 1.70198 | 1.25595 | 1.35514 | 1.74173 | 1.38679 |
| solve_q | `{"n":8,"rhs_cols":1}` | 0.00531 | 0.066546 | 0.0797944 | 0.00532 | 0.0799447 |

## Fastest per case

Winner over both zym tags and the five scored references for each of the 17 pairs:

| case | params | fastest | fastest min_ms | zym-1t min_ms | zym-16t min_ms |
|---|---|---:|---:|---:|---:|
| det_z | `{"n":8}` | flint | 0.001512 | 0.002364 | 0.002355 |
| det_z | `{"n":16}` | flint | 0.024797 | 0.039184 | 0.038723 |
| det_z | `{"n":32}` | flint | 0.123263 | 0.459286 | 0.167236 |
| det_z | `{"n":48}` | zym | 0.387712 | 1.383764 | 0.387712 |
| det_z | `{"n":64}` | flint | 0.873157 | 2.392873 | 2.412557 |
| det_z | `{"n":96}` | zym | 1.613503 | 11.598621 | 1.613503 |
| det_z | `{"n":128}` | giac | 5.038022 | 23.570044 | 6.595328 |
| solve_q | `{"n":8,"rhs_cols":1}` | flint | 0.004949 | 0.005310 | 0.005320 |
| solve_q | `{"n":16,"rhs_cols":1}` | zym | 0.051698 | 0.052259 | 0.051698 |
| solve_q | `{"n":32,"rhs_cols":1}` | flint | 0.202832 | 0.396899 | 0.389374 |
| solve_q | `{"n":64,"rhs_cols":1}` | flint | 1.051684 | 1.701981 | 1.741734 |
| sym_matrix | `{"variant":"det_4x4"}` | symengine | 0.005511 | 0.045887 | 0.046007 |
| sym_matrix | `{"variant":"solve_4x4"}` | symengine | 0.012915 | 0.347957 | 0.346503 |
| sym_matrix | `{"variant":"charpoly_4x4"}` | zym | 0.044294 | 0.044404 | 0.044294 |
| int_forms | `{"variant":"hnf_8x8"}` | flint | 0.007534 | 0.087464 | 0.085592 |
| int_forms | `{"variant":"snf_6x6"}` | flint | 0.001843 | 0.008857 | 0.008837 |
| int_forms | `{"variant":"lll_10x10"}` | flint | 0.012183 | 0.027422 | 0.027492 |

Tally: FLINT 10, zym 4, SymEngine 2,
GIAC 1. zym-1t is fastest on none of the 17 and is runner-up in 4:
`sym_matrix/charpoly_4x4` (0.044404 vs zym-16t 0.044294 ms, 1.0025x), `solve_q n=16` (0.052259 vs
zym-16t 0.051698 ms, 1.0109x), `solve_q n=8` (0.005310 vs FLINT 0.004949 ms, 1.073x) and
`int_forms/lll_10x10` (0.027422 vs FLINT 0.012183 ms, 2.251x).

## Measurement basis

* **In-process library calls.** flint (`python-flint`), sympy, symengine (the `symengine` wheel) and
  ginacsym (`ginacsympy`) are timed by `run_python.py`, which imports the library and calls its API
  on pre-built inputs in the same Python process (`run_python.py:707-721`: one untimed `fn()` then
  `reps` timed calls). flint is `fmpz_mat.det()`/`solve()` (`run_python.py:1192,1293-1318`),
  SymEngine `DenseMatrix.det` (`run_python.py:2527-2532`), GinacSym
  `matrix(...).determinant()` (`run_python.py:2934-2941`). One process times every case of a family
  per run.
* **zym / zym-1t.** The native `target/release/examples/cross_bench` binary, one process per family
  per run, in-process calls with one untimed warm-up and `reps` timed calls
  (`examples/cross_bench.rs:165-185`).
* **Per-case native process, not a text CLI.** giac is the only harness leg in this domain:
  `harnesses/giac/run:77-78` starts a fresh `build/giac-bench --one <idx>` process for every
  `(family, params)` spec, and inside it `driver.cc` calls libgiac's public C++ API directly —
  `mdet` for `det_z`, `linsolve` for `solve_q` (`harnesses/giac/driver.cc:1259-1329`) — with one
  untimed warm-up and `reps` timed calls. Process start-up is outside the measured region, and no
  CLI overhead is added or subtracted.
* **No CLI-process leg in D.** The campaign's CLI-process leg is msolve, the library named by the
  `--overhead msolve=1.7239369917660952` argument, and msolve has no record in any of these four
  families. `overhead_ms` is null for all five scored libraries, the table carries no
  net-of-overhead columns, and the argument changed nothing here.

## Not measured

All five scored libraries have at least one timed pair, so none is wholly unmeasured in D. The gaps
are per family, and each is an explicit skip record in `merged/<lib>.jsonl`, never an imputation:

* **flint — 14/17.** 3 `sym_matrix` pairs skipped: "python-flint has no symbolic ring:
  fmpz_mat/fmpq_mat entries are concrete integers/rationals".
* **giac — 11/17.** 3 `sym_matrix` and 3 `int_forms` pairs skipped. `charpoly_4x4`, `solve_4x4`,
  `lll_10x10` and `snf_6x6`: "the giac 2.1.0 public API/CLI exposes no equivalent operation";
  `det_4x4`: "attempted but the canonical rational-function signature ... has no direct giac public
  representation"; `hnf_8x8`: `hermite()` returns the normal form "without the unimodular transform
  cross_bench certifies (detu/ua), and no public API returns the pair".
* **symengine — 14/17.** 3 `int_forms` pairs skipped: "SymEngine 0.15.0 Python wheel exposes no
  integer HNF/SNF/LLL normal forms".
* **ginacsym — 14/17.** 3 `int_forms` pairs skipped: "ginacsympy exposes no integer HNF/SNF/LLL
  normal forms".
* **sympy — 17/17**, the only reference that covers the whole domain.

Libraries outside the table: **symbolica** has 17 domain-D records and every one is a skip ("no
matrix type or integer determinant API", "no matrix solve/LU API", "no general symbolic-matrix
det/solve/charpoly API", "no integer HNF/SNF/LLL API"); it is not assigned to D by the contract
(`landscape_report.py:109`), so it is not scored and contributes no ratio. **gmpy2, msolve, numpy,
alkahest and simplipy** have no record in these four families at all — `plan.json` gives gmpy2 only
big-integer/polynomial families, msolve only Groebner families, numpy only the JIT families, and
alkahest/simplipy only rewriting (plus JIT for alkahest) — so no measurement exists or is claimed.

## Verification

* Command run (exact): `python3 benchmarks/compare/landscape_report.py --domain D --pairs
  benchmarks/compare/results-full-landscape/pairs.tsv --overhead msolve=1.7239369917660952`. Its
  `families:` line is `families: det_z, solve_q, sym_matrix, int_forms`, exactly the contract list,
  and its table contains only the five assigned libraries.
* All 70 per-pair ratios in the detail tables (14 flint + 17 sympy + 14 symengine + 14 ginacsym + 11
  giac) were recomputed from `merged/<lib>.jsonl` and agree with the generated values; all five
  aggregates (`intersection`, `gm_ratio`, `zym_wins`, `gm_ratio_16t`, `zym_16t_wins`) agree exactly
  as well. Nothing was adjusted by hand.
* The min-over-five-processes rule was traced on raw run files: flint `det_z n=128` run1..run5 =
  5.333964, 5.640907, 6.241564, 5.295235, 5.282003 -> merged 5.282003; SymPy `det_z n=128` =
  8686.179011, 8411.052105, 8349.256554, 8401.125740, 8237.857911 -> merged 8237.857911.

## Caveats

* **Host load during the domain-D window.** The four families ran 20:12:22–20:16:40 local
  (12:12–12:16Z), between the drift probes at 12:11:45Z (2.997 ms, 1.073x the campaign-start probe)
  and 12:17:28Z (3.878 ms, 1.388x) (`drift.tsv`; `campaign.md:335-338`). Within each repetition zym
  and zym-1t run first and the references after them (`run_full_landscape.sh:195-198,508-512`), so
  a load rise inside a repetition inflates reference times more than zym's. That bias favours zym:
  the FLINT losses above are therefore conservative, and the small zym win on `solve_q n=16` (3.1%)
  is the result most exposed to it — though its five-run ranges do not overlap (zym-1t
  0.052259–0.052860 ms vs flint 0.053921–0.055635 ms).
* **Run-to-run spread.** Over the five fresh processes for each of the 104 timed (library, pair)
  cells, max/min of `min_ms` has median 1.064, p90 1.206 and maximum 1.761 (zym
  `sym_matrix/det_4x4`, 0.046007–0.081023 ms). Differences below roughly 5–10% are not resolved.
  Concretely, GIAC `solve_q n=32` is counted as a zym win at 0.999371, but the five-run ranges
  overlap (zym-1t 0.396899–0.407178 vs giac 0.397149–0.442004 ms): it is a tie within noise.
* **Repetition counts differ.** `reps` per process ranges from 1 to 20. `solve_q n=64` is `reps=1`
  on every leg, and `det_z n=128` is `reps=1` for flint/sympy/symengine and 2 for
  zym/ginacsym/giac, so the largest determinants rest on five single-shot process minima; the 5.038
  (GIAC) vs 5.282 ms (FLINT) ordering at n=128 is within that noise.
* **`det_z n=64` is non-monotonic for zym-16t:** 0.387712 ms at n=48 -> 2.412557 ms at n=64 ->
  1.613503 ms at n=96, reproducible across all five runs (n=64: 2.412557–2.566336; n=96:
  1.613503–1.893497). Reported as measured; no cause is asserted.
* **Checksums agree, but some are weak certificates.** Each of the 17 pairs has a single distinct
  checksum across all legs that timed it (0 conflicts). For `det_z` and `solve_q` the signature is
  a digit count (`det_z n=128` -> `513`, `solve_q n=64` -> `true:512`), so equality certifies output
  scale rather than the exact determinant/solution; `int_forms` and `sym_matrix` signatures encode
  the actual normal-form matrices and rational expressions.
* **`pairs.tsv`'s `skipped` column is a count, not a reason** (`merge_full_landscape.py:346-355`);
  the reasons quoted above come from `merged/<lib>.jsonl`.
