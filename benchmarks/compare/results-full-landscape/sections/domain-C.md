# Full-landscape report

source: `benchmarks/compare/results-full-landscape/pairs.tsv`

reference legs present: flint, symbolica, gmpy2, sympy, symengine, ginacsym, numpy, giac, msolve, alkahest, simplipy

## Domain C — Groebner bases and polynomial systems

families: groebner_fp, groebner_q, solve_poly_system

zym-1t timed pairs in this domain: 8; zym timed pairs: 8

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins | gm_ratio_net | n_net |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| symbolica | 8 | 0.422 | 7/8 | 8 | 0.423 | 7/8 | — | 0 |
| sympy | 8 | 0.004 | 8/8 | 8 | 0.004 | 8/8 | — | 0 |
| giac | 8 | 0.064 | 8/8 | 8 | 0.064 | 8/8 | — | 0 |
| msolve | 8 | 0.026 | 7/8 | 8 | 0.026 | 8/8 | 0.054 | 8 |

### symbolica — per-pair detail (8 intersecting pairs)

| case | params | zym-1t ms | symbolica ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.011091 | 0.030748 | 0.360706 | 0.011121 | 0.361682 |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.159202 | 0.193908 | 0.821018 | 0.160565 | 0.828047 |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | 3.15057 | 0.815366 | 3.864 | 3.08992 | 3.78961 |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.012233 | 0.034265 | 0.357012 | 0.012253 | 0.357595 |
| groebner_q | `{"variant":"katsura3_q"}` | 0.038303 | 0.09479 | 0.404083 | 0.038783 | 0.409147 |
| groebner_q | `{"variant":"katsura4_q"}` | 1.14778 | 1.47874 | 0.776184 | 1.15607 | 0.781793 |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | 0.030037 | 0.435025 | 0.0690466 | 0.029356 | 0.0674812 |
| solve_poly_system | `{"variant":"katsura3"}` | 0.51693 | 4.53235 | 0.114053 | 0.530376 | 0.11702 |

### sympy — per-pair detail (8 intersecting pairs)

| case | params | zym-1t ms | sympy ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.011091 | 2.37196 | 0.00467588 | 0.011121 | 0.00468853 |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.159202 | 38.6374 | 0.00412041 | 0.160565 | 0.00415568 |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | 3.15057 | 360.109 | 0.00874895 | 3.08992 | 0.00858052 |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.012233 | 2.42538 | 0.00504375 | 0.012253 | 0.005052 |
| groebner_q | `{"variant":"katsura3_q"}` | 0.038303 | 4.93143 | 0.00776712 | 0.038783 | 0.00786445 |
| groebner_q | `{"variant":"katsura4_q"}` | 1.14778 | 40.1311 | 0.0286007 | 1.15607 | 0.0288074 |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | 0.030037 | 28.4291 | 0.00105656 | 0.029356 | 0.0010326 |
| solve_poly_system | `{"variant":"katsura3"}` | 0.51693 | 1267.9 | 0.000407706 | 0.530376 | 0.00041831 |

### giac — per-pair detail (8 intersecting pairs)

| case | params | zym-1t ms | giac ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.011091 | 1.1027 | 0.010058 | 0.011121 | 0.0100852 |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.159202 | 3.05344 | 0.0521386 | 0.160565 | 0.052585 |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | 3.15057 | 20.0726 | 0.156959 | 3.08992 | 0.153937 |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.012233 | 1.11135 | 0.0110074 | 0.012253 | 0.0110254 |
| groebner_q | `{"variant":"katsura3_q"}` | 0.038303 | 1.24153 | 0.0308514 | 0.038783 | 0.031238 |
| groebner_q | `{"variant":"katsura4_q"}` | 1.14778 | 2.85279 | 0.402335 | 1.15607 | 0.405243 |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | 0.030037 | 0.18449 | 0.162811 | 0.029356 | 0.15912 |
| solve_poly_system | `{"variant":"katsura3"}` | 0.51693 | 3.46921 | 0.149005 | 0.530376 | 0.152881 |

### msolve — per-pair detail (8 intersecting pairs)

| case | params | zym-1t ms | msolve ms | ratio | zym ms | ratio_16t | msolve net ms | net ratio |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 0.011091 | 1.90049 | 0.00583585 | 0.011121 | 0.00585164 | 0.176557 | 0.0628182 |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 0.159202 | 2.30755 | 0.0689916 | 0.160565 | 0.0695823 | 0.583618 | 0.272785 |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | 3.15057 | 3.09026 | 1.01952 | 3.08992 | 0.99989 | 1.36632 | 2.30588 |
| groebner_q | `{"variant":"cyclic4_q"}` | 0.012233 | 6.35701 | 0.00192433 | 0.012253 | 0.00192748 | 4.63308 | 0.00264036 |
| groebner_q | `{"variant":"katsura3_q"}` | 0.038303 | 6.29276 | 0.00608683 | 0.038783 | 0.00616311 | 4.56883 | 0.00838356 |
| groebner_q | `{"variant":"katsura4_q"}` | 1.14778 | 8.1181 | 0.141385 | 1.15607 | 0.142407 | 6.39417 | 0.179504 |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | 0.030037 | 6.11296 | 0.00491366 | 0.029356 | 0.00480226 | 4.38902 | 0.00684366 |
| solve_poly_system | `{"variant":"katsura3"}` | 0.51693 | 9.65652 | 0.0535317 | 0.530376 | 0.0549241 | 7.93258 | 0.0651654 |

net columns subtract the measured 1.72394 ms fixed CLI overhead of msolve; 0 pair(s) whose whole runtime is inside that floor are excluded from the net geometric mean, never from the raw one.

## What this domain shows

Domain C is zym's strongest domain in this campaign. Across the eight `(case, params)` pairs zym-1t's geometric-mean ratio is 0.422 against Symbolica, 0.064 against Giac, 0.026 against msolve on the raw CLI numbers (0.054 net of msolve's 1.724 ms invocation floor), and 0.004 against SymPy; below 1 means zym is faster. In absolute terms zym-1t runs the eight pairs in 0.011091–3.15057 ms, Symbolica in 0.030748–1.47874 ms on the six Groebner pairs and 0.435025–4.53235 ms on the two solve pairs, Giac in 0.18449–20.0726 ms, msolve in 1.90049–9.65652 ms raw (0.176557–7.93258 ms net), and SymPy in 2.37196–1267.9 ms. Seven of the eight pairs are won by a zym leg; the exception is `groebner_fp` `katsura5_fp`, where Symbolica's 0.815366 ms beats zym-1t's 3.15057 ms (ratio 3.864), and msolve is also ahead on that pair net of its CLI floor (net 1.36632 ms, net ratio 2.30588) even though the raw 3.09026 ms is a near-tie with zym-1t's 3.15057 ms (ratio 1.01952).

## Fastest per case

Winner is the smallest `min_ms` among both zym legs (zym-1t and zym) and the four scored reference libraries; the scored comparison in the tables above is zym-1t.

| case | params | fastest leg | fastest ms | runner-up |
|---|---|---|---:|---|
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | zym-1t | 0.011091 | zym 0.011121 |
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | zym-1t | 0.159202 | zym 0.160565 |
| groebner_fp | `{"p":998244353,"variant":"katsura5_fp"}` | symbolica | 0.815366 | zym 3.08992 (zym-1t 3.15057, ratio 3.864) |
| groebner_q | `{"variant":"cyclic4_q"}` | zym-1t | 0.012233 | zym 0.012253 |
| groebner_q | `{"variant":"katsura3_q"}` | zym-1t | 0.038303 | zym 0.038783 |
| groebner_q | `{"variant":"katsura4_q"}` | zym-1t | 1.14778 | zym 1.15607 |
| solve_poly_system | `{"variant":"circle_hyperbola"}` | zym | 0.029356 | zym-1t 0.030037 |
| solve_poly_system | `{"variant":"katsura3"}` | zym-1t | 0.51693 | zym 0.530376 |

## Measurement basis

* **In-process library calls.** zym/zym-1t run inside `target/release/examples/cross_bench` (zym-1t with `RAYON_NUM_THREADS=1`); Symbolica runs inside `benchmarks/symbolica_bench/target/release/symbolica-bench` through its public Rust API (`GroebnerBasis::new`, exact system solve; `timed` at `benchmarks/symbolica_bench/src/main.rs:103`); SymPy runs in CPython through `sp.groebner`/`sp.solve` in `benchmarks/compare/run_python.py:2288` and `:2308`, with `clear_cache` before each timed rep (`run_python.py:2345`); Giac runs through its C++ API in the driver at `benchmarks/compare/harnesses/giac/driver.cc:2337` (`_gbasis`) and `:2399` (`_solve`). Every leg uses one untimed warm-up followed by the case's `reps` timed runs in a fresh process; the reported value is the minimum over the campaign's five fresh processes.
* **Per-case CLI processes.** msolve is the only CLI-timed leg: each repetition launches a fresh `msolve` process (`-g 2` at `benchmarks/compare/harnesses/msolve/run:526` for the Groebner pairs, `-f` at `:524` for the solve pairs) and is timed by wall clock (`run:459`), so its numbers include process startup and input/output file I/O. The `msolve net ms` and `net ratio` columns subtract the 1.7239369917660952 ms fixed invocation cost supplied to the report tool; the raw columns never do.
* **Untimed work.** Giac's raw `gbasis` output is interreduced by the harness and all checksums are computed after the timed region, for every leg.

## Not measured

None of the four libraries assigned to domain C — msolve, Giac, Symbolica and SymPy (`DOMAIN_LIBS["C"]` at `benchmarks/compare/landscape_report.py:108`) — lacks a timed pair. Each has 8 timed pairs, 0 skipped records in this domain in both `pairs.tsv` and `merged/*.jsonl`, and 0 excluded non-positive times. No other reference leg emitted a domain C record at all, so there is nothing further to name here.

## Checks

Eight per-pair ratios were re-derived from the raw `merged/` records and agree with the tool at its displayed precision: Symbolica `katsura5_fp` 3.150573/0.815366 = 3.864 (tool 3.864), msolve `cyclic4_q` 0.012233/6.357014 = 0.00192433 (tool 0.00192433), Giac `katsura4_q` 1.147777/2.852789 = 0.402335 (tool 0.402335), SymPy `katsura3` 0.51693/1267.900394 = 0.000407706 (tool 0.000407706), and Symbolica `circle_hyperbola` 0.030037/0.435025 = 0.0690466 (tool 0.0690466). Recomputing the geometric means from the raw minima reproduces the table's 0.422/0.004/0.064/0.026 (0.422171/0.004110/0.063751/0.025500 before rounding).

## Caveats

* msolve is the only leg whose timing includes a per-invocation CLI cost. Its raw geometric mean 0.026 becomes 0.054 net of the 1.724 ms floor, and on `katsura5_fp` the raw ratio 1.01952 is a near-tie while the net ratio 2.30588 is a clear zym loss. The 1.7239369917660952 ms overhead was supplied to `landscape_report.py --overhead` and was not re-measured for this section.
* The `katsura5_fp` loss to Symbolica is not a single-thread artifact: zym with all 16 threads reaches 3.08992 ms against Symbolica's 0.815366 ms (ratio_16t 3.78961). Symbolica ran restricted to one thread because the build is unlicensed (`benchmarks/compare/results-full-landscape/env.md:244-245`), so zym-1t versus Symbolica is a fair one-thread comparison but not Symbolica's best available configuration.
* The 16-thread zym leg's 8/8 win count against msolve includes `katsura5_fp` at ratio_16t 0.99989 (3.08992 vs 3.09026 ms), a 0.01% margin best read as a tie rather than a win.
* The `katsura3` solve checksum strings are not byte-identical across legs (last-digit differences, and Giac prints `e-01` rather than `e-1`); `merged/verification.md` records all eight domain C groups as PASS under the fixed tolerances.
* The campaign ran on a shared host with other agents active; `benchmarks/compare/results-full-landscape/campaign.md:72` records an end/start drift ratio of 1.060942, mitigated but not eliminated by the minimum-over-five-processes rule.

