# zym vs eleven reference libraries — full-landscape benchmark, 2026-11-25

This report assembles the full-landscape campaign run on 2026-11-25 on the host described in
§4.1: 37 benchmark families across seven domains (A–G), thirteen library tags, five fresh-process
repetitions per `(library, case, params)` pair. It merges the seven domain section files under
`benchmarks/compare/results-full-landscape/sections/`, the cross-domain aggregation in
`benchmarks/compare/results-full-landscape/pairs.tsv` (820 pairs: 653 timed, 167 skip-only), the
environment survey `results-full-landscape/env.md`, the campaign log `campaign.md`, the checksum
gate `merged/verification.md`, and the one-repetition parity pass in
`results-full-landscape-parity/parity-notes.md`.

Reference legs present in the campaign: flint, symbolica, gmpy2, sympy, symengine, ginacsym,
numpy, giac, msolve, alkahest, simplipy. cumodp is not one of them: it is unusable on this host
(`no_cuda`; §5.13).

---

## 1. Executive summary

### 1.1 Convention

Every ratio in this report is

> **ratio = zym-1t `min_ms` / reference `min_ms`** (the 16-thread column is zym `min_ms` /
> reference `min_ms`),

so a value **below 1 means zym is faster** and a value above 1 means zym is slower. `zym-1t` is the
measured binary with `RAYON_NUM_THREADS=1`; `zym` is the same binary with the default 16-thread
pool. A geometric mean is taken over the **intersection**: the pairs that both the reference
library and zym-1t timed in the domains the report contract assigns to that library. The
underlying times are milliseconds and each is the **minimum over five fresh-process runs**, with
one untimed warm-up inside each process and `reps` timed calls per process. `zym_wins` counts
pairs whose ratio is strictly below 1.

### 1.2 Cross-domain summary

**Table 1. Cross-domain leaderboard, domains A–G (37 families aggregated).** Ratios are
dimensionless geometric means of `zym-1t min_ms / reference min_ms` (the 16-thread column is
`zym min_ms / reference min_ms`); the underlying times are in ms and each is the minimum over five
fresh-process runs. `pairs` is the intersection size. Values are shown to three decimals; the
full-precision values are those of the summary JSON in the campaign output (`pairs.tsv` source).

| lib | pairs | zym-1t gm ratio | zym-16t gm ratio | zym-1t wins | zym-16t wins |
|---|---:|---:|---:|---:|---:|
| flint | 52 | 0.962 | 0.719 | 21/52 | 27/52 |
| symbolica | 73 | 0.400 | 0.321 | 50/73 | 56/73 |
| gmpy2 | 3 | 1.699 | 1.357 | 0/3 | 0/3 |
| sympy | 96 | 0.012 | 0.011 | 89/96 | 90/96 |
| symengine | 35 | 0.085 | 0.064 | 30/35 | 30/35 |
| ginacsym | 42 | 0.060 | 0.047 | 39/42 | 39/42 |
| numpy | 6 | 0.109 | 0.036 | 5/6 | 6/6 |
| giac | 83 | 0.249 | 0.207 | 65/83 | 66/83 |
| msolve[^msolve] | 8 | 0.026 | 0.026 | 7/8 | 8/8 |
| alkahest | 20 | 0.327 | 0.237 | 19/20 | 19/20 |
| simplipy | 1 | 0.078 | 0.077 | 1/1 | 1/1 |

[^msolve]: msolve is the only leg timed as a fresh command-line process per repetition, so its raw
    0.026 includes a fixed invocation cost. Net of the measured floor of **1.7239 ms** (exact value
    1.7239369917660952 ms in `results-full-landscape/msolve-overhead.json`) its Domain C geometric
    mean is **0.054** (Domain C `gm_ratio_net`, 8 pairs, 0 pairs excluded as inside the floor).
    See §3.1.

**gmpy2 is a bignum library.** It exposes no polynomial type. The 3 pairs scored above are all
`bigint_mul`; gmpy2 has 15 timed records in `pairs.tsv` across all five Domain A families, but the
12 polynomial records come from a hand-written GMP-primitive convolution in the harness (the
coefficients are `gmpy2.mpz`, the polynomial loop is harness code), not from a gmpy2 polynomial
API. Those records exist in the raw JSONL and are **excluded from every table in this report and
from the summary**, by the report contract's per-library case scope.

### 1.3 What Table 1 says

- zym-1t is ahead of ten of the eleven reference libraries on geometric mean. Only FLINT is close
  (0.962) and only gmpy2 is ahead (1.699, on three big-integer pairs).
- The 16-thread build improves every ratio except msolve's (0.026 → 0.026) and leaves the
  gmpy2 deficit (1.357). Because the references are single-threaded, the 16-thread column is a
  multi-thread-versus-single-thread comparison, not a like-for-like kernel comparison (§5.1).
- The win counts are not the geometric means: FLINT's 0.962 geometric mean sits alongside only
  21/52 zym wins, while Symbolica's 0.400 sits alongside 50/73. The mean is taken over log ratios,
  so the two columns can point in different directions and neither alone describes a library's
  position.
- The domains are not uniform: Domain D is a FLINT loss (§2.4, gm 2.608 over 14 pairs) and Domain A
  is split (§2.1), while Domains B, C, E, F and G are ahead of every scored reference on geometric
  mean.

---

## 2. Per-domain leaderboards

Each subsection below carries that domain's leaderboard table and the domain section's analysis.
The per-pair detail tables for every library are in the section file named at the head of each
subsection and are not duplicated here; the deep-dives in §3 quote the absolute times that matter
for the headline claims.

### 2.1 Domain A — big integers and polynomial arithmetic

Source: `benchmarks/compare/results-full-landscape/sections/domain-A.md`. Families:
`bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp`. 15 zym-1t timed pairs.

**Table A1. Domain A leaderboard.** Dimensionless geometric-mean ratios (`zym-1t min_ms /
reference min_ms`), with the underlying times in ms taken as the minimum over five fresh-process
runs. `pairs` is the intersection.

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| flint | 15 | 1.157 | 5/15 | 15 | 0.606 | 9/15 |
| symbolica | 15 | 0.521 | 8/15 | 15 | 0.273 | 12/15 |
| gmpy2 | 3 | 1.699 | 0/3 | 3 | 1.357 | 0/3 |
| sympy | 12 | 0.181 | 9/12 | 12 | 0.107 | 10/12 |
| symengine | 10 | 0.007 | 8/10 | 10 | 0.005 | 8/10 |
| ginacsym | 10 | 0.042 | 8/10 | 10 | 0.026 | 8/10 |
| giac | 15 | 3.529 | 3/15 | 15 | 1.848 | 3/15 |

**Analysis (Domain A section).** The domain splits sharply by workload. zym-1t wins
`sparse_mul_zp` outright — 46.4129 ms against FLINT's 54.7176 ms and giac's 96.757 ms at 1,000
terms (0.848× and 0.480×), and 536.261 ms against FLINT's 1067.23 ms and Symbolica's 1909.45 ms at
4,000 terms (0.502× and 0.281×) — and its geometric mean is ahead of Symbolica (0.521×, 8 wins/15),
SymPy (0.181×, 9/12), SymEngine (0.00743×, 8/10) and GinacSym (0.0417×, 8/10). It is behind giac
(3.529×, 3 wins/15), gmpy2 (1.699× on its three `bigint_mul` pairs, 0 wins) and FLINT (1.157×,
5 wins/15): giac is 4.29×–12.26× faster on every `fateman_z` size and 15.71×–87.13× faster on every
`fateman_zp` size, while 128-Kbit `bigint_mul` takes 0.409661 ms in zym-1t against
0.177563–0.186751 ms in gmpy2, FLINT, giac, SymEngine and GinacSym (2.19×–2.31×). The 16-thread
run is up to 6.11× faster than zym-1t on `fateman_zp` d=20 (81.0884 → 13.2676 ms) and moves the
geometric mean to 0.606× against FLINT and 0.273× against Symbolica, but it still trails giac
(1.848×) and gmpy2 (1.357×) and takes no `bigint_mul` or `univar_mul_z` pair from the leader.

**Caveats recorded by the Domain A section.**

- The 1,024-bit `bigint_mul` times (0.00015–0.000962 ms) are close to timer resolution; the
  1.05–1.33× deficits against the native big-integer legs there are noise-prone, unlike the
  1.7–2.31× gaps at 16 Kbit and 128 Kbit and the 4.3–87× gaps against giac on `fateman_*`.
- Every reference library was measured single-threaded; only the `zym` column is multi-threaded, so
  `gm_ratio_16t` is not a like-for-like kernel comparison.
- gmpy2 has 15 timed records in `pairs.tsv`, but the report's `LIB_CASE_SCOPE` scores only its 3
  `bigint_mul` pairs; the table's 3-pair row is intentional.
- Nine ratios were recomputed from the raw records in `merged/` and agree with the tool to its
  6-significant-figure display precision; no discrepancy was found (section author's check).
- No domain-A leg is a text CLI. giac is a per-`(case, params)` subprocess that calls libgiac's C++
  API in-process; msolve, the campaign's CLI-only leg, has no domain-A pair, so the
  `--overhead msolve=1.7239369917660952` argument produced no net-of-overhead columns here.
- The pre-existing `sections/domain-A.tool.txt` capture differs from the current tool output (it
  shows gmpy2 with 15 pairs and zero rows for unassigned libraries); `domain-A.md` uses only the
  fresh run of the exact command named in the domain ask.

### 2.2 Domain B — factorisation, GCD, resultants and real roots

Source: `sections/domain-B.md`. Families: `factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp,
resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher`. 26 zym-1t
timed pairs.

**Table B1. Domain B leaderboard.** Dimensionless geometric-mean ratios (`zym-1t min_ms /
reference min_ms`); underlying times in ms, minimum over five fresh-process runs.

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| flint | 23 | 0.465 | 15/23 | 23 | 0.467 | 15/23 |
| symbolica | 26 | 0.582 | 16/26 | 26 | 0.583 | 17/26 |
| sympy | 26 | 0.058 | 22/26 | 26 | 0.058 | 22/26 |
| ginacsym | 2 | 0.006 | 2/2 | 2 | 0.006 | 2/2 |
| giac | 19 | 0.113 | 18/19 | 19 | 0.113 | 18/19 |

**Analysis (Domain B section).** zym is ahead of every scored library on geometric mean: `gm_ratio`
0.465 against flint over 23 timed pairs (zym strictly faster on 15), 0.582 against symbolica over
26 (16), 0.113 against giac over 19 (18), 0.058 against sympy over 26 (22) and 0.006 against
ginacsym over 2 (2). The 16-thread zym leg changes these by at most 0.002 (0.467, 0.583, 0.113,
0.058, 0.006), so these kernels gain essentially nothing from threads. Absolute times are small —
zym's domain-B records run from 0.000742 ms (`discriminant_z` deg6) to 0.493 ms (`factor_fp` deg40
mod 998244353) — but the gaps are large: 45.0 ms for sympy on `numerical_roots` deg20 versus zym's
0.0297 ms (about 1500x), and 4.15 ms for ginacsym on `resultant_z` bivar_deg5 versus 0.0220 ms
(about 188x).

It is not a clean sweep. Of 26 case variants zym is fastest on 10, symbolica on 10, flint on 5 and
giac on 1. zym loses all four `factor_fp` variants to flint (1.84x at deg20/p65537, 1.78x at
deg20/p998244353, 2.99x at deg40/p65537, 1.94x at deg40/p998244353; 0.397 ms versus 0.133 ms on the
worst) and all four to sympy too (1.29x–2.47x). It loses `factor_mpoly` to symbolica (1.30x on
bivar_deg6, 1.79x on trivar_lcc), `factor_z` non_monic_prod to symbolica (1.56x) and flint (1.29x),
`gcd_z` small to symbolica (1.41x), `isolate_real_roots` deg12_mixed to symbolica (1.62x),
`discriminant_z` to symbolica (1.23x and 1.12x), and the largest single defeat in the domain is
`factor_z` cyclotomic_24 to giac: 0.1127 ms versus 0.0199 ms, 5.66x. Against flint it also loses
`discriminant_z` (1.06x and 1.10x) and `resultant_z` univar_deg8 (1.008x, 10 ns). ginacsym never
beats zym. Where zym is far ahead: GCD over Z (0.093x flint on small, 0.102x on medium), real-root
isolation (0.018x flint on quintic, 0.068x on wilkinson_8), numerical roots (0.00066x sympy at
deg20) and all three `solve_poly_higher` variants (0.035x–0.189x symbolica).

**Caveats recorded by the Domain B section.**

- ginacsym's 0.0063 geometric mean rests on 2 of 26 variants (both `resultant_z`); the other 24 are
  skips. One reason (`ginacsympy.gcd` returning 1 for gcd(G\*P, G\*Q)) may indicate an API-usage
  limitation rather than an absent capability; it is recorded as skipped, not investigated.
- giac 2.1.0 was built `--disable-ntl --disable-pari`, so all four `factor_fp` variants are
  unmeasurable (120 s timeout) and the `factor_z` numbers — including giac's 5.66x win on
  cyclotomic_24 — come from this reduced-feature build.
- sympy's `factor_fp` record note says `GF(p) DUP_Flint`; its 1.29x–2.47x wins there are FLINT's
  kernel behind `Poly.factor_list(modulus=p)`, not an independent SymPy implementation.
- Three results are within noise and are read as ties rather than wins: symbolica on gcd_zp medium
  (1.00247, 0.07 us), symbolica on numerical_roots deg10 (1.00985, 0.06 us) and flint on
  resultant_z univar_deg8 (1.00825, 10 ns).
- Coverage is uneven within legs: flint has no symbolic root solver (3 `solve_poly_higher` skipped);
  giac skips all 4 `factor_fp` and all 3 `solve_poly_higher` (1 canonicalisation, 2 no equivalent
  API).
- msolve was passed as `--overhead` but has no domain-B pair (it is assigned to domain C per
  `landscape_report.py:104-114`), so the overhead option affects nothing in this section.
- The tool's `families:` line matched the required list exactly, and the generated markdown portion
  of the section file is byte-identical to the tool's stdout before the JSON block.

### 2.3 Domain C — Groebner bases and polynomial systems

Source: `sections/domain-C.md`. Families: `groebner_fp, groebner_q, solve_poly_system`. 8 zym-1t
timed pairs.

**Table C1. Domain C leaderboard, including msolve's net-of-overhead column.** Dimensionless
geometric-mean ratios (`zym-1t min_ms / reference min_ms`); underlying times in ms, minimum over
five fresh-process runs. The `gm_ratio_net` column subtracts the measured 1.7239 ms fixed CLI
invocation cost from each msolve time before dividing; 0 pairs lie wholly inside that floor, so the
raw and net columns cover the same 8 pairs.

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins | gm_ratio_net | n_net |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| symbolica | 8 | 0.422 | 7/8 | 8 | 0.423 | 7/8 | — | 0 |
| sympy | 8 | 0.004 | 8/8 | 8 | 0.004 | 8/8 | — | 0 |
| giac | 8 | 0.064 | 8/8 | 8 | 0.064 | 8/8 | — | 0 |
| msolve | 8 | 0.026 | 7/8 | 8 | 0.026 | 8/8 | 0.054 | 8 |

**Analysis (Domain C section).** Domain C is one of zym's strongest domains in this campaign.
Across the eight `(case, params)` pairs zym-1t's geometric-mean ratio is 0.422 against Symbolica,
0.064 against Giac, 0.026 against msolve on the raw CLI numbers (0.054 net of msolve's 1.724 ms
invocation floor), and 0.004 against SymPy; below 1 means zym is faster. In absolute terms zym-1t
runs the eight pairs in 0.011091–3.15057 ms, Symbolica in 0.030748–1.47874 ms on the six Groebner
pairs and 0.435025–4.53235 ms on the two solve pairs, Giac in 0.18449–20.0726 ms, msolve in
1.90049–9.65652 ms raw (0.176557–7.93258 ms net), and SymPy in 2.37196–1267.9 ms. Seven of the
eight pairs are won by a zym leg; the exception is `groebner_fp` `katsura5_fp`, where Symbolica's
0.815366 ms beats zym-1t's 3.15057 ms (ratio 3.864), and msolve is also ahead on that pair net of
its CLI floor (net 1.36632 ms, net ratio 2.30588) even though the raw 3.09026 ms is a near-tie with
zym-1t's 3.15057 ms (ratio 1.01952).

**Caveats recorded by the Domain C section.**

- msolve is the only leg whose timing includes a per-invocation CLI cost. Its raw geometric mean
  0.026 becomes 0.054 net of the 1.724 ms floor, and on `katsura5_fp` the raw ratio 1.01952 is a
  near-tie while the net ratio 2.30588 is a clear zym-1t loss. The 1.7239 ms overhead
  (1.7239369917660952 ms, the value supplied to `landscape_report.py --overhead`) was not
  re-measured for that section.
- The `katsura5_fp` loss to Symbolica persists at 16 threads (zym 3.08992 ms vs Symbolica 0.815366
  ms, ratio_16t 3.78961), so it is not a single-thread artifact. Symbolica ran single-threaded
  because its build is unlicensed (`env.md:244-245`), so zym-1t vs Symbolica is a like-for-like
  one-thread comparison but not Symbolica's best configuration.
- zym's 8/8 16-thread win count against msolve includes `katsura5_fp` at ratio_16t 0.99989
  (3.08992 vs 3.09026 ms), a 0.01% margin that is a tie in practice rather than a win.
- Giac's timed region is the `_gbasis`/`_solve` API call only; the harness interreduces Giac's raw
  gbasis output and computes checksums after timing, and checksum construction is untimed for every
  leg.
- The `katsura3` solve checksum strings differ in the last digits across legs (Giac also prints
  `e-01` rather than `e-1`); `merged/verification.md` records all eight domain C groups as PASS
  under the fixed tolerances.
- The campaign ran on a shared host with other agents active; `campaign.md:72` records the final
  `end2/start` drift ratio of 1.060942 (`end/start = 1.287081`), which the
  minimum-over-five-processes rule mitigates but does not eliminate.

### 2.4 Domain D — linear algebra and integer normal forms

Source: `sections/domain-D.md`. Families: `det_z, solve_q, sym_matrix, int_forms`. 17 timed
`(case, params)` pairs (7 `det_z`, 4 `solve_q`, 3 `sym_matrix`, 3 `int_forms`), all timed for both
zym tags.

**Table D1. Domain D leaderboard.** Dimensionless geometric-mean ratios (`zym-1t min_ms /
reference min_ms`); underlying times in ms, minimum over five fresh-process runs.

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| flint | 14 | 2.608 | 1/14 | 14 | 1.753 | 3/14 |
| sympy | 17 | 0.012 | 17/17 | 17 | 0.009 | 17/17 |
| symengine | 14 | 0.111 | 12/14 | 14 | 0.075 | 12/14 |
| ginacsym | 14 | 0.044 | 13/14 | 14 | 0.030 | 13/14 |
| giac | 11 | 0.576 | 7/11 | 11 | 0.348 | 8/11 |

**Analysis (Domain D section).** FLINT is the library to beat and zym does not beat it: the
single-thread geometric mean is **2.608x** with 1 win in 14 (`solve_q n=16`, 0.052259 ms vs 0.053921
ms, ratio 0.969), and 16 threads improve that only to **1.753x** with 3 wins in 14. The biggest
loss to FLINT is integer HNF: `int_forms/hnf_8x8` costs zym-1t 0.087464 ms against FLINT's
0.007534 ms (**11.609x**), and 16 threads barely move it (0.085592 ms, 11.361x); SNF is 4.806x
(0.008857 vs 0.001843 ms) and LLL is 2.251x (0.027422 vs 0.012183 ms). Determinants span 0.002364 ms
(n=8) to 23.570 ms (n=128) single-threaded; 16 threads take n=128 to 6.595 ms and n=96 to 1.613 ms,
enough to beat FLINT at n=48 (0.387712 vs 0.451792) and n=96 (1.613503 vs 2.451074) while FLINT
keeps n=8, 16, 32 and 64. GIAC owns one absolute point: `det_z n=128` at 5.038022 ms, ahead of FLINT
(5.282003) and zym-16t (6.595328, ratio 1.309x).

Against the interpreted/CAS legs the sign reverses: geometric means are **0.0119** vs SymPy
(17/17), **0.0440** vs ginacsym (13/14), **0.111** vs SymEngine (12/14) and **0.576** vs GIAC
(7/11). The SymPy margin is large in absolute terms — `det_z n=128` is 23.570 ms for zym-1t against
8,237.858 ms (0.002861x), and 6.595 ms with 16 threads (0.000801x) — yet across the 70 scored pairs
zym loses **20** of them (flint 13, symengine 2, ginacsym 1, giac 4).

**Table D2. Every Domain D pair where zym-1t loses (ratio ≥ 1), largest loss first.** Times in ms,
minimum over five fresh-process runs; ratios are dimensionless.

| lib | case | params | zym-1t ms | ref ms | ratio | ratio_16t |
|---|---|---|---:|---:|---:|---:|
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

16 threads turn 3 of these into wins (flint det_z n=96 0.658x, giac det_z n=96 0.653x, flint det_z
n=48 0.858x); the remaining 17 stay above 1. The losses are not marginal: 18 of the 20 are at least
1.5x and 14 are at least 2x. Across both zym tags and the five scored references, FLINT is fastest
on 10 of the 17 cases, zym-16t on 4, SymEngine on 2 and GIAC on 1 (`det_z n=128`, 5.038022 ms);
zym-1t is fastest on none and runner-up in 4.

**Caveats recorded by the Domain D section.**

- Host load was rising during the domain-D window (`campaign.md:335-338` puts the four families at
  20:12:22–20:16:40 local / 12:12–12:16Z; `drift.tsv` brackets it with 1.073x at 12:11:45Z and
  1.388x at 12:17:28Z), and zym/zym-1t run before the references inside each repetition
  (`run_full_landscape.sh:195-198,508-512`), so ratios are biased slightly in zym's favour and the
  FLINT losses are conservative.
- Run-to-run spread across the five fresh processes is material: max/min of `min_ms` has median
  1.064, p90 1.206 and maximum 1.761, so differences under roughly 5–10% are not resolved. The
  0.969x solve_q n=16 win survives (non-overlapping five-run ranges), but GIAC solve_q n=32 at
  0.999371 is counted as a zym win while its five-run ranges overlap — a tie within noise.
- Repetition counts differ per case (reps 1–20): `solve_q n=64` is reps=1 on every leg and
  `det_z n=128` is reps=1 for flint/sympy/symengine (2 for zym/ginacsym/giac), so the largest
  determinants rest on five single-shot process minima and the 5.038 (GIAC) vs 5.282 ms (FLINT)
  ordering at n=128 is within noise.
- zym-16t `det_z` is non-monotonic: 0.387712 ms at n=48, 2.412557 ms at n=64, 1.613503 ms at n=96,
  reproducible across all five runs. Reported as measured, no cause asserted.
- `det_z` and `solve_q` checksums are digit counts (`det_z n=128` → `513`, `solve_q n=64` →
  `true:512`), so identical checksums across legs certify output scale rather than the exact
  determinant/solution; `sym_matrix` and `int_forms` checksums encode the actual
  matrices/expressions. `pairs.tsv`'s `skipped` column is also a count, not a reason
  (`merge_full_landscape.py:346-355`).
- The pre-existing `sections/domain-D.md` was stale (written before `landscape_report.py` was
  updated and using an older domain partition); it was regenerated from the current tool, whose
  `families:` line is exactly `det_z, solve_q, sym_matrix, int_forms` and whose table contains only
  flint, giac, symengine, ginacsym, sympy.

### 2.5 Domain E — rewriting, differentiation and simplification

Source: `sections/domain-E.md`. Families: `rules_expand, rules_cancel, rules_apart, rules_together,
rules_factor_expr, diff_nested, jacobian_5var, trig_morrie, simplify_fast_10k`. 14 zym-1t timed
pairs.

**Table E1. Domain E leaderboard.** Dimensionless geometric-mean ratios (`zym-1t min_ms /
reference min_ms`); underlying times in ms, minimum over five fresh-process runs.

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| symbolica | 12 | 0.722 | 8/12 | 12 | 0.730 | 8/12 |
| sympy | 14 | 0.005 | 14/14 | 14 | 0.005 | 14/14 |
| symengine | 5 | 0.625 | 5/5 | 5 | 0.632 | 5/5 |
| ginacsym | 9 | 0.261 | 9/9 | 9 | 0.264 | 9/9 |
| giac | 11 | 0.193 | 10/11 | 11 | 0.196 | 10/11 |
| alkahest | 13 | 0.508 | 12/13 | 13 | 0.514 | 12/13 |
| simplipy | 1 | 0.078 | 1/1 | 1 | 0.077 | 1/1 |

**Analysis (Domain E section).** zym-1t is faster than every scored reference library on geometric
mean: symbolica 0.722 over 12 pairs with 8 zym wins, symengine 0.625 (5/5), alkahest 0.508 (12/13),
ginacsym 0.261 (9/9), giac 0.193 (10/11), simplipy 0.078 (1/1) and sympy 0.005 (14/14). The zym
engine is the fastest measured leg on 9 of the 14 case/param pairs, and the margin grows with the
size of the workload: `simplify_fast_10k` costs 36.2387 ms against symbolica's 101.758 ms
(0.356126), alkahest's 69.4656 ms (0.521679), simplipy's 467.125 ms (0.0775782) and sympy's
106744 ms (0.000339491); `jacobian_5var` costs 0.0321 ms against symbolica's 0.040616 ms (0.790329),
symengine's 0.065673 ms (0.488785) and sympy's 27.0059 ms (0.00118863). The domain is not a clean
sweep: five of the 14 pairs go the other way — symbolica wins both `diff_nested` orders, where zym
costs 1.16254x symbolica's time (0.002725 ms vs 0.002344 ms) and 1.11664x (0.009688 ms vs 0.008676
ms), and `rules_cancel`, where zym costs 1.16394x (0.012524 ms vs 0.01076 ms); giac wins x^12-1
factorisation, where zym costs 2.66799x (0.036218 ms vs 0.013575 ms); and alkahest wins trigsimp by
two orders of magnitude, where zym costs 103.889x (0.343456 ms vs 0.003306 ms). The narrowest zym-1t
win is `rules_together`, 0.019317 ms against symbolica's 0.020349 ms (0.949285). The 16-thread zym
leg tracks the single-thread leg within about 2% (symbolica gm_ratio_16t 0.730 vs gm_ratio 0.722),
so threading does not change any conclusion.

**Caveats recorded by the Domain E section.**

- No spot-check disagreement: the 5 named ratios recomputed from `merged/*.jsonl` (symbolica
  simplify 0.356126, giac factor 2.66799, alkahest trigsimp 103.889, symengine expand d=8 0.83943,
  sympy jacobian 0.00118863) and a row-for-row comparison of all 126 Domain E `pairs.tsv` rows
  against `merged/*.jsonl` matched the tool (section author's check).
- The generated table's "reference legs present" line is the global 11-leg `pairs.tsv` roster, not a
  Domain E roster: flint, gmpy2, numpy and msolve have zero records in these nine families
  (`plan.json` does not schedule them there), so they have no timed pair and are not scored.
- ginacsym's `jacobian_5var` record carries a `checksum_conflict` in its note; the only differing
  key is the informational `ops` counter (128 vs 130), all `j*` values are identical, so no gated
  value is affected.
- 11 of the 93 timed domain records used reps=1 inside each process (six of the seven `rules_cancel`
  legs, five `simplify_fast_10k` legs) and 8 used reps=2 (`diff_nested` order 2); the reported
  figure is still the minimum over five fresh processes, but within-process variance is unmeasured
  for those pairs.
- `--overhead msolve=1.7239369917660952` is inert in Domain E: msolve has no pair here, so
  `n_ratios_net` is 0 and the tool printed no net-ratio column.
- `run_full_landscape.sh`'s header comment still labels domain E as Groebner bases and domain F as
  rewriting; `landscape_report.py:89` defines the canonical partition (E = the nine families above)
  and the section follows the reporter.

### 2.6 Domain F — symbolic calculus

Source: `sections/domain-F.md`. Families: `calc_series, calc_limit, calc_integrate, calc_sum`. 19
zym-1t timed pairs.

**Table F1. Domain F leaderboard.** Dimensionless geometric-mean ratios (`zym-1t min_ms /
reference min_ms`); underlying times in ms, minimum over five fresh-process runs.

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| symbolica | 6 | 0.020 | 6/6 | 6 | 0.020 | 6/6 |
| sympy | 19 | 0.001 | 19/19 | 19 | 0.001 | 19/19 |
| symengine | 6 | 0.511 | 5/6 | 6 | 0.511 | 5/6 |
| ginacsym | 7 | 0.054 | 7/7 | 7 | 0.055 | 7/7 |
| giac | 19 | 0.086 | 19/19 | 19 | 0.085 | 19/19 |

**Analysis (Domain F section).** zym-1t wins 56 of the 57 timed head-to-head pairs. The single loss
is `calc_series`/`tan_16`, where SymEngine returns in 0.012663 ms against zym-1t's 0.013345 ms
(ratio **1.0539**, so zym is 5.4% slower); the 16-thread zym leg is 0.013416 ms (ratio 1.0595).
Against the two libraries that cover all 19 pairs, the single-thread geometric-mean ratio is 0.0856
for GiAC (about 11.7x in zym's favour) and 0.000858 for SymPy (about 1,166x). Symbolica (0.0196 over
6 series pairs, about 51x), GinacSym (0.0545 over 7 pairs, about 18.4x) and SymEngine (0.511 over 6
series pairs, about 1.96x) cover only part of the domain, so their aggregates are not like-for-like
with GiAC and SymPy.

Every zym-1t pair finishes below 0.05 ms: the fastest is `calc_limit`/`x_log_x` at 0.001052 ms
(GiAC 0.023053 ms, SymPy 8.678418 ms) and the slowest is `calc_limit`/`gruntz_exp_ratio` at
0.047048 ms (GiAC 0.220203 ms, SymPy 41.291886 ms). GiAC's own span is 0.016942–0.685484 ms and
SymPy's is 0.806841–715.968651 ms. The widest margin is SymPy series `exp_sin_12`: 0.010550 vs
715.968651 ms, ratio 1.47353e-05 (about 67,900x); among integrations, `ibp_exp_cos` is 0.024125 vs
50.960568 ms, ratio 4.73405e-04 (about 2,112x). Series is where the references come closest:
SymEngine is 6.7% behind on `log_cos_12` (0.007674 vs 0.007193 ms, ratio 0.9373) and ahead on
`tan_16`, while GiAC's narrowest margin is `calc_limit`/`sin_over_x` at ratio 0.5003 (0.016942 vs
0.008476 ms).

The 16-thread leg changes each aggregate by less than 0.32% (GiAC 0.08559 to 0.08532, SymPy 0.000858
to 0.000855, Symbolica 0.019578 to 0.019574, SymEngine 0.51094 to 0.51084, GinacSym 0.054494 to
0.054532), and SymEngine's win count stays 5/6 at both thread counts. On individual sub-0.05 ms
pairs it moves both ways: `calc_sum`/`poly_k3` is 0.012253 ms at 16 threads vs 0.012934 ms
single-threaded, while `calc_series`/`tan_16` is 0.013416 vs 0.013345 ms. Both zym tags are the same
binary with different `RAYON_NUM_THREADS`, so these small gaps are not a parallel-speedup result.

**Caveats recorded by the Domain F section.**

- One reference win is reported, not smoothed: SymEngine `calc_series/tan_16` is 0.012663 ms vs
  zym-1t 0.013345 ms (ratio 1.0539) and zym 0.013416 ms (ratio 1.0595).
- Coverage is uneven: Symbolica and SymEngine time only the 6 series pairs (13 explicit skips each:
  5 integration, 5 limit, 3 summation), and GinacSym times 7 pairs (6 series plus
  `calc_limit/euler_e`; 12 skips) because its integrate is not an antiderivative and its limit is
  substitution-based. Their gm ratios are therefore not like-for-like with GiAC/SymPy's 19 pairs.
- reps are not uniform: 5 for zym, zym-1t, GiAC and GinacSym, 3 for Symbolica, 1 for SymPy and
  SymEngine. Every leg still uses the minimum over five fresh processes, but single-rep legs have no
  within-process minimum.
- The aggregate table in the section is the tool's markdown, which rounds `gm_ratio` to three
  decimals; the per-library rows carry the tool's full-precision JSON values.
- `--overhead msolve=1.7239369917660952` has no effect in Domain F: there is no msolve `calc_*` pair
  and the JSON reports `overhead_ms` null for all five libraries.
- Seven ratios were recomputed from merged raw records and agree with the tool (symbolica
  exp_sin_12 0.00399340, symengine tan_16 1.0538577, sympy x_log_x 0.000121220, giac
  def_improper_atan 0.022785360, ginacsym euler_e 0.0070766894, sympy exp_sin_12 1.4735282e-05,
  giac poly_k3 0.10347697); no discrepancy was found (section author's check).
- The section drops the tool's report-level preamble (`# Full-landscape report`, `source:`,
  `reference legs present:`); the families line, aggregate table and per-pair detail tables are
  unedited tool output.

### 2.7 Domain G — numerical JIT and batch evaluation

Source: `sections/domain-G.md`. Families: `jit_eval_medium, jit_eval_large_dag`. 12 measured
`(case, params)` pairs, of which 9 are shared with at least one reference.

**Table G1. Domain G leaderboard.** Dimensionless geometric-mean ratios (`zym-1t min_ms /
reference min_ms`, and the 16-thread build against the same reference); underlying times in ms,
minimum over five fresh-process runs.

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| symbolica | 6 | 0.238 | 5/6 | 6 | 0.079 | 6/6 |
| numpy | 6 | 0.109 | 5/6 | 6 | 0.036 | 6/6 |
| alkahest | 7 | 0.144 | 7/7 | 7 | 0.056 | 7/7 |

**Analysis (Domain G section).** Batch evaluation is one of zym's widest margins in this campaign.
Aggregated over the pairs each reference shares with zym-1t, the geometric-mean ratio is 0.238
against symbolica (4.2x faster), 0.109 against numpy (9.2x) and 0.144 against alkahest (6.9x); at 16
threads the same ratios are 0.079, 0.036 and 0.056 (12.6x, 27.7x and 17.8x). The gap is in absolute
time, not a ratio artefact: on `jit_eval_medium` at 1,000,000 points zym takes 4.391848 ms against
alkahest 50.897481 ms (11.6x), numpy 68.097283 ms (15.5x) and symbolica 111.675933 ms (25.4x); at
65,536 points it is 0.309139 ms against 3.278712 / 2.729934 / 7.278915 ms (10.6x / 8.8x / 23.5x).
The margin collapses as the batch shrinks — at 1,024 points zym is 0.04222 ms versus alkahest
0.050084 ms (1.19x), numpy 0.055724 ms (1.32x) and symbolica 0.108453 ms (2.57x) — the signature of
fixed per-call cost dominating a sub-millisecond computation.

On the 65,536-point shared DAG the picture changes: zym is 0.53888 ms against symbolica 4.328529 ms
(8.0x), numpy 29.992788 ms (55.7x) and alkahest 45.059095 ms (83.6x). symbolica's scalar evaluator,
the slowest reference on the medium expression at large batches, is the closest reference here, so
shared-subexpression reuse buys more than vector width on this shape — the DAG is a degree-5
polynomial in six variables with 252 shared monomials plus 300 occurrences of one shared pair
(`examples/cross_bench.rs:662-664`), which zym compiles to 525 instructions in 216 slots.

Two single-thread losses are reported as measured, not smoothed over: **numpy is 3.59% faster at
65,536 points on `jit_eval_medium`** (2.729934 vs 2.831544 ms, ratio 1.03722) and **symbolica is
1.06% faster on the DAG eval** (4.328529 vs 4.374976 ms, ratio 1.01073). Both deficits disappear at
16 threads (ratios 0.11324 and 0.124495), so they describe the single-thread leg, not the default
build.

Compile legs favour zym by large factors — 0.003837 ms for the medium program against symbolica
0.049042 ms (12.8x), alkahest 0.554168 ms (144x) and numpy 1.873921 ms (488x); 0.11201 ms for the
DAG against 2.888522 / 6.727253 / 10.345812 ms (25.8x / 60.1x / 92.4x) — but each library's
"compile" is a different operation, so these compare preparation cost as each API charges it, not
compiler quality.

Scaling from one to sixteen threads on the eval legs is 8.12x (DAG, 65,536 points), 9.16x (65,536
points) and 9.96x (1,000,000 points), 1.005x at 1,024 points, and neutral-to-slightly-negative on
the compile legs (0.989x and 0.998x for the two default variants). The GPU legs show no thread
scaling (the GPU path does not use the Rayon pool, so these are repeat-to-repeat differences): 16
threads are 1.10x slower than one thread on the DAG GPU pair and 1.02x slower at 1,000,000 points,
though 1.29x faster at 65,536 points. Across all three GPU pairs the WGSL F32 path is 1.64x–3.88x
slower than the 16-thread CPU path at the same point count but 2.09x–6.06x faster than the
single-thread CPU path, so the GPU tier only wins against one thread.

**Caveats recorded by the Domain G section.**

- Three of the twelve timed pairs are the `gpu-f32` tier, which no reference implements (all three
  references skip it). Those pairs enter no intersection and their "fastest per case" entries are
  zym self-comparisons; this is why the geometric means cover 6/6/7 pairs. The GPU path does not use
  the Rayon pool, so 16-thread GPU numbers are not thread scaling (16t is 1.10x slower than 1t on
  the DAG GPU pair).
- `pairs.tsv`'s `skipped` column is a run count, not a reason: skip-only pairs hold `5` and the
  reason strings live only in `merged/<lib>.jsonl` (`merge_full_landscape.py:319, 341-344, 354`).
  In-process sample counts also differ per pair (2 at 1,000,000 points, 3 for the DAG GPU pair and
  some compiles, up to 50 at 1,024 points).
- Compile legs are not like-for-like: zym instruction selection, alkahest Cranelift JIT, numpy SymPy
  lambdify and symbolica ExpressionEvaluator are different operations, and alkahest's `scalar`
  variant forces its interpreter while zym's `scalar_only()` still emits native code
  (`cross_bench.rs:3724`).
- The eight other reference legs (flint, gmpy2, sympy, symengine, ginacsym, giac, msolve, simplipy)
  have zero records in these two families in merged output, so no comparison exists; `run_python.py`
  does contain sympy/symengine JIT lanes (`:3622`, `:3898`) that were outside this run's matrix.
- `sections/domain-G.md` already existed with a different partition (it reported domain G as
  "symbolic calculus", derived from a `--domain F` run on a subset). It was replaced in full by the
  current section; no file outside `sections/` was modified.

---

## 3. Headline deep-dives

### 3.1 Groebner bases against msolve and giac (Domain C)

The eight Domain C pairs are the whole of that domain: `groebner_fp` (cyclic4_fp, katsura4_fp,
katsura5_fp), `groebner_q` (cyclic4_q, katsura3_q, katsura4_q) and `solve_poly_system` (katsura3,
circle_hyperbola). msolve is the only leg in the campaign timed as a **fresh command-line process
per repetition** — `benchmarks/compare/harnesses/msolve/run:526` launches `-g 2` for the Groebner
pairs and `:524` launches `-f` for the solve pairs, timed by wall clock at `run:459` — so its raw
numbers include process exec, dynamic loading, input parsing and output-file write. The measured
floor is **1.7239 ms** (exact value 1.7239369917660952 ms in `msolve-overhead.json`): the minimum of
65 fresh-process samples of the minimal F_p input `x / 998244353 / x-1` in the `-g 2` invocation
shape (pooled median 2.944866 ms, max 4.251037 ms).

**Table C2. Absolute Domain C times.** All values are ms, minimum over five fresh-process runs.
`msolve net` is the raw msolve time minus the 1.7239 ms floor; it is not a measurement
of msolve's compute time (see the caveat below the table).

| case | variant | zym-1t | symbolica | giac | msolve raw | msolve net |
|---|---|---:|---:|---:|---:|---:|
| groebner_fp | cyclic4_fp | 0.011091 | 0.030748 | 1.1027 | 1.90049 | 0.176557 |
| groebner_fp | katsura4_fp | 0.159202 | 0.193908 | 3.05344 | 2.30755 | 0.583618 |
| groebner_fp | katsura5_fp | 3.15057 | 0.815366 | 20.0726 | 3.09026 | 1.36632 |
| groebner_q | cyclic4_q | 0.012233 | 0.034265 | 1.11135 | 6.35701 | 4.63308 |
| groebner_q | katsura3_q | 0.038303 | 0.09479 | 1.24153 | 6.29276 | 4.56883 |
| groebner_q | katsura4_q | 1.14778 | 1.47874 | 2.85279 | 8.1181 | 6.39417 |
| solve_poly_system | circle_hyperbola | 0.030037 | 0.435025 | 0.18449 | 6.11296 | 4.38902 |
| solve_poly_system | katsura3 | 0.51693 | 4.53235 | 3.46921 | 9.65652 | 7.93258 |

**Table C3. Domain C ratios.** Dimensionless `zym-1t min_ms / reference min_ms`; the msolve raw and
net columns are the same quotient computed before and after subtracting the fixed floor. Below 1
means zym-1t is faster; all times behind the ratios are ms and are the minimum over five
fresh-process runs.

| case | variant | zym/symbolica | zym/giac | zym/msolve raw | zym/msolve net |
|---|---|---:|---:|---:|---:|
| groebner_fp | cyclic4_fp | 0.360706 | 0.010058 | 0.00583585 | 0.0628182 |
| groebner_fp | katsura4_fp | 0.821018 | 0.0521386 | 0.0689916 | 0.272785 |
| groebner_fp | katsura5_fp | 3.864 | 0.156959 | 1.01952 | 2.30588 |
| groebner_q | cyclic4_q | 0.357012 | 0.0110074 | 0.00192433 | 0.00264036 |
| groebner_q | katsura3_q | 0.404083 | 0.0308514 | 0.00608683 | 0.00838356 |
| groebner_q | katsura4_q | 0.776184 | 0.402335 | 0.141385 | 0.179504 |
| solve_poly_system | circle_hyperbola | 0.0690466 | 0.162811 | 0.00491366 | 0.00684366 |
| solve_poly_system | katsura3 | 0.114053 | 0.149005 | 0.0535317 | 0.0651654 |

**Which cases are dominated by the CLI floor.** The floor is 90.7% of msolve's raw `cyclic4_fp`
time (1.723937 / 1.900494), 74.7% of `katsura4_fp` (1.723937 / 2.307555) and 55.8% of `katsura5_fp`
(1.723937 / 3.090260); those three `groebner_fp` cases are the ones whose raw ratio is a statement
about process startup as much as about the Groebner kernel. On the five `groebner_q` and
`solve_poly_system` cases the floor is 17.9%–28.2% of the raw time (lowest `katsura3`, highest
`circle_hyperbola`), so the raw ratios there (0.00192433–0.141385, largest on `katsura4_q`) are less
distorted.

**Reading the two msolve columns.**

- Raw (Table C3, "msolve raw"): msolve is faster than zym-1t on exactly one of the eight pairs,
  `katsura5_fp`, where 3.09026 ms raw beats zym-1t's 3.15057 ms by 1.9% (ratio 1.01952). The other
  seven range from 0.00192433 (`cyclic4_q`) to 0.0689916 (`katsura4_fp`).
- Net (Table C3, "msolve net"): `katsura5_fp` becomes a clear zym loss at 2.30588 (msolve net
  1.36632 ms vs zym-1t 3.15057 ms); `katsura4_fp` remains a zym win but narrows from 0.0689916 to
  0.272785; `cyclic4_fp` narrows from 0.00583585 to 0.0628182. The net geometric mean over the eight
  pairs is **0.054** (0.0537838 before rounding — recomputed here from `merged/msolve.jsonl` and
  `merged/zym-1t.jsonl`).
- The net column understates msolve on the rational cases: the floor was measured in the F_p
  invocation shape, and the same minimal input in characteristic 0 measured a minimum of
  **5.145270 ms** over 65 fresh processes (and 4.936250 ms for the default-mode shape used by
  `solve_poly_system`). Subtracting 1.723937 from a Q case therefore leaves roughly 3.4 ms of
  invocation cost in the "net" figure, making those five net times upper bounds on msolve's compute
  time and their net ratios conservative against msolve.

**giac.** zym-1t beats giac on all eight pairs (gm 0.064 — 0.0637508 before rounding). The margins
are 0.010058–0.402335 on the six Groebner pairs (widest on `cyclic4_fp`, narrowest on `katsura4_q`)
and 0.149005/0.162811 on the two solve systems; giac's times run 0.18449–20.0726 ms against
zym-1t's 0.011091–3.15057 ms. The giac harness times only the `_gbasis`/`_solve` API call, with its
raw basis interreduced and checksums computed outside the timed region.

**Symbolica.** Symbolica is the only reference that clearly beats zym-1t on a Domain C pair outside
the msolve CLI floor: `katsura5_fp` at 0.815366 ms against zym-1t's 3.15057 ms (ratio 3.864);
msolve's raw 3.09026 ms also edges zym-1t's 3.150573 ms on that pair (ratio 1.01952), but the
0.060 ms difference is far inside the 1.7239 ms invocation floor. Its `groebner_fp` margins on the
other two pairs are 0.360706 (`cyclic4_fp`) and 0.821018 (`katsura4_fp`), and it loses every
`groebner_q` pair (0.357012–0.776184) and both solve systems (0.0690466 and 0.114053). The
`katsura5_fp` loss is not a threading artifact: zym at 16 threads reaches 3.08992 ms (ratio_16t
3.78961); Symbolica ran single-threaded because its unlicensed build clamps itself to one thread
(`env.md:244-245`), so the comparison is one thread against one thread but not Symbolica's best
configuration.

### 3.2 Calculus and factorization against giac and ginacsym (Domains B and F)

**Factorization, GCD, resultants and roots vs giac (Domain B).** giac wins exactly one of its 19
Domain B pairs: `factor_z/cyclotomic_24` at 5.66174×. Every other giac pair in the domain is a zym
win, from 0.00602925 (`numerical_roots` deg10) to 0.557712 (`isolate_real_roots` deg12_mixed).
giac's Domain B aggregate is 0.113 over 19 pairs, 18 wins; the 16-thread aggregate is also 0.113.

**Table B2. All 19 giac pairs in Domain B.** Times in ms, minimum over five fresh-process runs;
`ratio` is the dimensionless zym-1t/reference quotient.

| case | variant | zym-1t ms | giac ms | ratio |
|---|---|---:|---:|---:|
| factor_z | cyclotomic_24 | 0.112714 | 0.019908 | 5.66174 |
| factor_z | non_monic_prod | 0.037942 | 0.081565 | 0.465175 |
| factor_z | swinnerton_dyer_s3 | 0.033353 | 0.138212 | 0.241318 |
| factor_z | swinnerton_dyer_s4 | 0.168088 | 0.56433 | 0.297854 |
| factor_mpoly | bivar_deg6 | 0.051478 | 0.623763 | 0.0825281 |
| factor_mpoly | trivar_lcc | 0.034245 | 0.490921 | 0.0697566 |
| gcd_z | small | 0.007294 | 0.226871 | 0.0321504 |
| gcd_z | medium | 0.016592 | 0.295641 | 0.0561221 |
| gcd_zp | small | 0.011983 | 0.17882 | 0.0670115 |
| gcd_zp | medium | 0.028825 | 0.295711 | 0.0974769 |
| resultant_z | bivar_deg5 | 0.022031 | 0.371795 | 0.0592558 |
| resultant_z | univar_deg8 | 0.001222 | 0.026991 | 0.0452744 |
| discriminant_z | deg6 | 0.000742 | 0.019477 | 0.0380962 |
| discriminant_z | deg8 | 0.001092 | 0.02629 | 0.0415367 |
| isolate_real_roots | deg12_mixed | 0.127372 | 0.228383 | 0.557712 |
| isolate_real_roots | quintic | 0.004989 | 0.051006 | 0.097812 |
| isolate_real_roots | wilkinson_8 | 0.023274 | 0.124517 | 0.186914 |
| numerical_roots | deg10 | 0.006151 | 1.02019 | 0.00602925 |
| numerical_roots | deg20 | 0.029716 | 0.104338 | 0.284805 |

giac does not time the four `factor_fp` variants in this build: `factor(poly % p)` does not
terminate without NTL/PARI and each case hits the harness's 120 s timeout. Its three
`solve_poly_higher` variants are also skipped (one for lack of a stable canonical representation of
the returned radicals/rootof objects; two recorded as no equivalent public operation). The
`factor_z` numbers above — including the 5.66× `cyclotomic_24` loss — therefore come from a
`--disable-ntl --disable-pari` build; a full giac build is not represented.

**Resultants vs ginacsym (Domain B).** ginacsym has only two timed Domain B pairs, both
`resultant_z`, and loses both:

**Table B3. ginacsym's two Domain B pairs.** Times in ms, minimum over five fresh-process runs;
`ratio` is dimensionless.

| case | variant | zym-1t ms | ginacsym ms | ratio |
|---|---|---:|---:|---:|
| resultant_z | bivar_deg5 | 0.022031 | 4.14705 | 0.00531245 |
| resultant_z | univar_deg8 | 0.001222 | 0.161977 | 0.00754428 |

The 0.006 geometric mean rests on those two pairs only; the other 24 Domain B variants are skips
(no GF(p) domain, no polynomial discriminant, no real-root isolation, `solve` returning empty lists,
`gcd(G*P, G*Q)` returning 1, and giac's nondeterministic factor() sign distribution).

**Calculus vs giac and ginacsym (Domain F).** giac covers all 19 pairs and loses all 19
(gm 0.086, or 0.085586 before rounding); ginacsym covers 7 and loses all 7 (gm 0.054). The table
below is the whole domain, so the giac column is complete and the ginacsym column is empty where
ginacsym's integrate/limit/sum front ends cannot produce a verifiable result.

**Table F2. All 19 Domain F pairs against giac, with ginacsym where it has a timed pair.** Times
in ms, minimum over five fresh-process runs; ratios are dimensionless `zym-1t / reference`.

| case | variant | zym-1t ms | giac ms | ratio (giac) | ginacsym ms | ratio (ginacsym) |
|---|---|---:|---:|---:|---:|---:|
| calc_integrate | def_improper_atan | 0.015619 | 0.685484 | 0.0227854 | — | — |
| calc_integrate | ibp_exp_cos | 0.024125 | 0.449022 | 0.0537279 | — | — |
| calc_integrate | ibp_x2_sin | 0.029625 | 0.155482 | 0.190537 | — | — |
| calc_integrate | rational_hermite | 0.02681 | 0.514153 | 0.052144 | — | — |
| calc_integrate | rational_x4 | 0.023174 | 0.465893 | 0.049741 | — | — |
| calc_limit | euler_e | 0.011472 | 0.205916 | 0.055712 | 1.6211 | 0.00707669 |
| calc_limit | gruntz_exp_ratio | 0.047048 | 0.220203 | 0.213657 | — | — |
| calc_limit | sin_over_x | 0.008476 | 0.016942 | 0.500295 | — | — |
| calc_limit | tan_minus_sin | 0.022903 | 0.150302 | 0.15238 | — | — |
| calc_limit | x_log_x | 0.001052 | 0.023053 | 0.045634 | — | — |
| calc_series | exp_sin_12 | 0.01055 | 0.163386 | 0.064571 | 0.938809 | 0.0112376 |
| calc_series | inv_sin_laurent_12 | 0.010109 | 0.075462 | 0.133961 | 0.055774 | 0.181249 |
| calc_series | log_cos_12 | 0.007193 | 0.113192 | 0.0635469 | 0.221916 | 0.0324132 |
| calc_series | sqrt_1_plus_sin_10 | 0.010299 | 0.569667 | 0.018079 | 0.040256 | 0.255838 |
| calc_series | symbolic_param_8 | 0.020529 | 0.084047 | 0.244256 | 0.09092 | 0.225792 |
| calc_series | tan_16 | 0.013345 | 0.119965 | 0.111241 | 0.252373 | 0.0528781 |
| calc_sum | gosper_k_2k | 0.036248 | 0.453229 | 0.0799772 | — | — |
| calc_sum | gosper_telescope | 0.027612 | 0.297548 | 0.0927985 | — | — |
| calc_sum | poly_k3 | 0.012934 | 0.124994 | 0.103477 | — | — |

The gaps are large in absolute terms: giac's fastest calculus result is 0.016942 ms
(`sin_over_x`, the closest pair at ratio 0.500295) and its slowest is 0.685484 ms; ginacsym's are
0.040256 ms (`sqrt_1_plus_sin_10`) to 1.6211 ms (`euler_e`). zym-1t's whole span is
0.001052–0.047048 ms. ginacsym's 12 skipped pairs are API-level: its `integrate` is not an
antiderivative (`x^2` maps to `x^3`, products keep only the boundary term), its `limit` is
substitution-based (returns 0 for `sin(x)/x` and `(tan(x)-sin(x))/x^3`, leaves
`exp(x+exp(-x))-exp(x)` unevaluated at infinity, returns `-Infinity*x` for `x*log(x)` at 0), and it
exposes no summation/Gosper API.

### 3.3 Arena, differentiation and JIT against alkahest (Domains E and G)

alkahest is one of two reference legs that appear in both rewriting (Domain E) and batch evaluation
(Domain G); symbolica, with 12 Domain E pairs and 6 Domain G pairs, is the other. Its aggregate is
0.508 in Domain E over 13 pairs (12 wins) and 0.144 in Domain G over 7 pairs (7 wins; 0.056 at 16
threads, 7/7). In both domains its `min_ms` is an in-process library call inside a standalone Rust
harness (`benchmarks/compare/harnesses/alkahest/run`) with one untimed warm-up and `reps` timed
calls per process, five fresh processes per pair.

**Table E2. All 13 alkahest pairs in Domain E (rewriting and differentiation).** Times in ms,
minimum over five fresh-process runs; `ratio` is dimensionless.

| case | variant | zym-1t ms | alkahest ms | ratio |
|---|---|---:|---:|---:|
| diff_nested | order 1 | 0.002725 | 0.012243 | 0.222576 |
| diff_nested | order 2 | 0.009688 | 0.03218 | 0.301057 |
| jacobian_5var | entries 25, vars 5 | 0.0321 | 0.199194 | 0.161149 |
| rules_apart | a1 | 0.021541 | 0.041217 | 0.522624 |
| rules_apart | a2 | 0.013706 | 0.033172 | 0.41318 |
| rules_cancel | deg 6, vars 3 | 0.012524 | 0.285298 | 0.043898 |
| rules_expand | d=12 | 0.146617 | 0.317199 | 0.462224 |
| rules_expand | d=8 | 0.0584 | 0.107363 | 0.543949 |
| rules_factor_expr | x12_minus_1 | 0.036218 | 0.05859 | 0.61816 |
| rules_factor_expr | xy_squared_diff | 0.008235 | 0.014577 | 0.564931 |
| rules_together | four_terms | 0.019317 | 0.062748 | 0.30785 |
| simplify_fast_10k | splitmix64_d6 | 36.2387 | 69.4656 | 0.521679 |
| trig_morrie | trigsimp | 0.343456 | 0.003306 | 103.889 |

The single alkahest win is decisive: `trig_morrie/trigsimp` at 0.003306 ms against zym-1t's
0.343456 ms, a 103.889× margin (105.004× at 16 threads). alkahest has no Fu algorithm, so the
`trig_morrie/fu` pair is a skip rather than a measurement.

**Table G2. All 7 alkahest pairs in Domain G (batch evaluation).** Times in ms, minimum over five
fresh-process runs; `ratio` is dimensionless `zym-1t / alkahest`; `ratio_16t` is the 16-thread zym
against the same alkahest time.

| case | params | zym-1t ms | alkahest ms | ratio | ratio_16t |
|---|---|---|---:|---:|---:|
| jit_eval_medium | eval cpu, n_pts=1024 | 0.042419 | 0.050084 | 0.846957 | 0.842984 |
| jit_eval_medium | eval cpu, n_pts=65536 | 2.83154 | 3.27871 | 0.863615 | 0.0942867 |
| jit_eval_medium | eval cpu, n_pts=1000000 | 43.7326 | 50.8975 | 0.85923 | 0.0862881 |
| jit_eval_medium | compile cpu | 0.003837 | 0.554168 | 0.00692389 | 0.00699788 |
| jit_eval_large_dag | eval cpu, n_pts=65536 | 4.37498 | 45.0591 | 0.0970942 | 0.0119594 |
| jit_eval_large_dag | compile default | 0.11201 | 6.72725 | 0.0166502 | 0.0166784 |
| jit_eval_large_dag | compile scalar | 0.036609 | 0.197039 | 0.185796 | 0.182543 |

The differentiation pairs (`diff_nested` at 0.222576 and 0.301057, `jacobian_5var` at 0.161149) and
the rewriting pairs (0.043898–0.61816) are zym wins with zym-1t times of 0.002725–0.146617 ms
(2.7–147 µs), which is where the five-process minimum matters most. The batch pairs separate by data
size: at 1,024 points zym-1t is only 1.18× ahead (0.042419 vs 0.050084 ms), at 65,536 points 1.16×
on the medium expression and 10.3× on the DAG (4.37498 vs 45.0591 ms), and at 1,000,000 points 1.16×
on the medium expression (43.7326 vs 50.8975 ms) — that last pair is alkahest's closest large-batch
result, while the DAG's shared-subexpression structure is where alkahest falls 10.3× behind at one
thread and 83.6× behind at 16 (0.53888 vs 45.059095 ms). The `compile scalar` pair is not an
interpreter-to-interpreter comparison: alkahest forces its interpreter tier, while zym's
`scalar_only()` still emits native code.

### 3.4 The 10k exact simplification corpus against simplipy (Domain E)

`simplify_fast_10k` is the only pair simplipy can time. It is a corpus benchmark: 10,000
expressions generated by a SplitMix64 stream at degree 6, rendered to a canonical token form, and
simplified end to end.

**Table E3. The 10,000-expression corpus, all legs that timed it.** Times in ms, minimum over five
fresh-process runs (the `median`/`max` columns are the merged record's own in-process statistics);
`ratio` is the dimensionless `zym-1t min_ms / reference min_ms`.

| leg | min_ms | median_ms | max_ms | reps | ratio vs zym-1t |
|---|---:|---:|---:|---:|---:|
| zym-1t | 36.238712 | 36.238712 | 36.238712 | 1 | 1 |
| zym | 35.890329 | 35.890329 | 35.890329 | 1 | — (0.0768324 vs simplipy) |
| symbolica | 101.757997 | 101.757997 | 101.757997 | 1 | 0.356126 |
| alkahest | 69.465596 | 69.465596 | 69.465596 | 1 | 0.521679 |
| simplipy | 467.125111 | 482.897899 | 495.088459 | 3 | 0.0775782 |
| sympy | 106744.165129 | 106744.165129 | 106744.165129 | 1 | 0.000339491 |

**Corpus digest.** Every leg's checksum carries the same digest,
`corpus=e4bae59bbc36d9c1`, and the same counts, `n=10000;ok=10000`. The zym record's note describes
that digest as the FNV-1a 64-bit hash of the rendered corpus token lines; the sympy record's note
calls it the FNV-1a 64 of the corpus file. zym-1t finishes the corpus in 36.2387 ms; simplipy's
`ac_simplify` (engine `acj-4`, `RuleMode::Default`, `AcForm::Explicit`) takes 467.125 ms (median
482.897899, max 495.088459), a ratio of **0.0775782** (16-thread zym: 35.8903 ms, 0.0768324). For
scale, symbolica is 101.758 ms, alkahest 69.4656 ms and sympy 106744 ms on the same corpus.

**What the checksum proves, and what it does not.** The `corpus=` key is an exact string under the
verifier's rules (`verify_p5ab.py:24-25,45-54`), so its equality across zym, zym-1t, symbolica,
alkahest, sympy and simplipy proves that **all six legs consumed the same 10,000-expression input**
and that the digest was computed over the same rendering. The `ok=10000` and `n=10000` counts prove
that every leg reported all 10,000 expressions processed without an error. It does **not** prove
that the outputs are equal: there is no per-expression output comparison, and the `nodes` field —
informational and never gated (`verify_p5ab.py:18-19,51-54`) — differs by leg (zym 140833,
symbolica 143671, alkahest 125982, simplipy 182122, sympy 592923). `nodes` measures each library's
own simplified output size, so the differing values are consistent with different normal forms from
different rewriting engines. The checksum certifies a common input and a complete run; output
equivalence between zym and simplipy is not established by this benchmark and is not claimed.

simplipy's ratio is a single-pair aggregate. Its other 13 Domain E pairs are explicit skips, all
API-level: no differentiation/Jacobian, apart, cancel, expand, factor, together, fu or trigsimp
entry point — its public API is `ac_simplify` plus notation conversion.

---

## 4. Verification and environment

### 4.1 Commits, versions and build flags

**Measured tree.** The timed campaign ran at
HEAD `3159cbf6476f62317ee03246f1fcbfe37bef04a9` ("perf(p5d2): surpass Symbolica on the Groebner
pairs", 2026-11-25 14:25:44 +0800), branch `p5d1-p5d2` (`campaign.md:15`). The measured binary is
`target/release/examples/cross_bench`, sha256
`5792ffc926e1fbf70937e894a9ecc357fa90dac6fb216515a70b4655e5c17e26`, 12,843,464 bytes, mtime
2026-11-25 14:37:18 +0800; the hash and mtime were re-checked after the last leg and are unchanged,
and I re-checked them for this report (`sha256sum` and `ls -l` reproduce the same digest and size).
The build command was `cargo build -j2 --release --example cross_bench`, which reported
`Finished release profile [optimized] target(s) in 0.53s` with no recompile. The release profile is
`opt-level = 3`, `lto = "thin"`, `codegen-units = 1` (`Cargo.toml:102-105`).

**The uncommitted p5d2 change set.** The environment survey (`env.md:8,43-76`) was taken at HEAD
`1301eb1ffd6ca969bb6dc307664009372846b45c` with five modified files under `crates/` and `Cargo.lock`
plus an untracked `crates/zym-groebner/src/f4_q_fast.rs` — the p5d2 work (foldhash and
hashbrown 0.15.5 dependencies plus 1274 lines of a new F4 kernel). That work was **committed before
the timed campaign**: `campaign.md:33-36` records that the p5d2 commit landed before the campaign
and that no file under `crates/` was modified in the working tree during it. The campaign's own
`git status --porcelain` (identical before and after) lists only
`benchmarks/compare/run_python.py`, `benchmarks/symbolica_bench/src/main.rs`,
`examples/cross_bench.rs` as modified and the harness/report files as untracked. The measured
binary therefore contains the p5d2 changes **as committed**, and the harness files were uncommitted
working-tree versions. This report-writing session confirmed the same HEAD and the same status.

**Table 4.1. Reference library versions.** No timing values in this table — versions and provenance
only. Read from each distribution or checkout by the environment survey (`env.md:80-99`); none of
these was re-derived for this report.

| lib | version reported | provenance | status |
|---|---|---|---|
| gmpy2 | 2.3.2 (GMP 6.3.0, MPFR 4.2.2, MPC 1.4.1) | PyPI wheel in `~/.local`; `/home/todd/Code/gmpy2` is `v2.4.0a1-30-g48d73e8`, **not** what is installed | ready |
| flint | python-flint 0.9.0 over FLINT 3.6.0 | PyPI wheel; `/home/todd/Code/flint` is FLINT 3.7.0-dev at `0fc4cb181`, unused by the wheel | ready |
| sympy | 1.14.0 | `/home/todd/Code/sympy` at `89ca05a` (clone has no tags) | ready |
| symbolica | 3.0.2 | `/home/todd/Code/symbolica` `238dc6136f8d8bce9e638c16ac63189ddc600911` | built |
| alkahest | 3.14.0 | `/home/todd/Code/alkahest` `343b98600b7aae3c8e7b65178cb6bf17c67ace66` | built |
| symengine | 0.15.0 | PyPI wheel; `/home/todd/Code/symengine` at `b0921c4` | ready |
| ginacsym | ginacsympy 1.0.7 | PyPI wheel; `/home/todd/Code/ginacsym` at `44a79cb` | ready |
| simplipy | 0.15.0.dev2 | `/home/todd/Code/simplipy` `441125dba2d774d1b716ef4313ffbf3b97d17afd` | built |
| msolve | 0.11.0 | `/home/todd/Code/msolve-0.11.0` (tarball, no `.git`) | built |
| giac | 2.1.0 | `/home/todd/Code/giac-2.1.0` (tarball, no `.git`) | built |
| numpy | 2.3.5 (Debian `1:2.3.5+ds-3ubuntu1`) | none | ready |
| cumodp | — | `/home/todd/Code/cumodp-2.0` (2.0, tarball, no `.git`) | **skipped: no_cuda** |

**Build flags.** zym: release profile as above, `cargo -j2`. msolve 0.11.0:
`./configure --disable-openmp && make -j4` (32.02 s). giac 2.1.0: the campaign harness build is the
configure line in `benchmarks/compare/harnesses/giac/README.md:20-24` —
`--disable-pari --disable-ntl --disable-gc --disable-ao --disable-lapack --disable-ecm
--disable-bernmm --disable-cocoa --disable-glpk --disable-samplerate --disable-curl --disable-fltk
--disable-gettext --disable-nls --disable-micropy --disable-quickjs --disable-debug`, with
`CXXFLAGS="-g -O2 -U_GLIBCXX_ASSERTIONS -include libintl.h"` and `make -j4`. (The survey's §5 line,
`env.md:219`, records the earlier `--disable-fltk --disable-ao` configure; the campaign numbers are
from the harness build with NTL and PARI disabled, which is what makes `factor_fp` unmeasurable.)
alkahest 3.14.0: `cargo build --release -j2` with `features=["system-gmp"]`, linking the sysroot's
FLINT 3.4.0 (`env.md:220`). simplipy: `maturin build --release` (52.89 s). symbolica:
`cargo build --release -j2` with its two `[patch.crates-io]` paths. All builds were out-of-tree
under `/tmp/full_landscape`; no reference checkout was modified. Two FLINTs are in play and must not
be conflated: FLINT 3.6.0 inside the python-flint wheel, and FLINT 3.4.0 in the sysroot used by
msolve, giac and alkahest.

Host toolchain: rustc/cargo 1.100.0, python3 3.14.4, gcc/g++ 15.2.0, GNU ld 2.46, GNU Make 4.4.1
(`env.md:25-35`).

### 4.2 Drift

The drift probe is the same timed workload run before, between and after the campaign windows
(`drift.tsv`, append-only, never hand-edited). Values are ms.

**Table 4.2. Host drift series.** `drift_probe_ms` is a wall-clock probe in ms (the campaign's own
probe, not a benchmark pair); each value is a single sample per label — these are not five-process
minima — and the ratio column is dimensionless against the `start` sample.

| label | drift_probe_ms | UTC timestamp | ratio vs start |
|---|---:|---|---:|
| start | 2.793123 | 2026-11-25T11:31:47Z | 1.0000 |
| mid1 | 2.997174 | 2026-11-25T12:11:45Z | 1.0731 |
| mid2 | 3.877653 | 2026-11-25T12:17:28Z | 1.3883 |
| end | 3.594975 | 2026-11-25T12:37:51Z | 1.2871 |
| end2 | 2.963341 | 2026-11-25T13:01:53Z | 1.0609 |

**`end/start = 1.287081`** — at or above the 1.25 threshold, so the last third of the families
(the 13 families that ran after 20:17 local in the first window: `rules_apart`, `rules_together`,
`rules_factor_expr`, `diff_nested`, `jacobian_5var`, `trig_morrie`, `simplify_fast_10k`,
`calc_series`, `calc_limit`, `calc_integrate`, `calc_sum`, `jit_eval_medium`, `jit_eval_large_dag`)
was re-run after a pause with the same five-run protocol. **The final drift ratio is
`end2/start = 1.060942`** (`campaign.md:66-74`). The first-window copies of those 13 families' run
files are kept under `logs/pre-rerun/`.

### 4.3 Checksum gate

The gate command, run exactly as the campaign ran it, and re-run by me for this report:

```
$ python3 benchmarks/compare/verify_p5ab.py benchmarks/compare/results-full-landscape/merged
SUMMARY records=820 groups=111 mismatches=0 unverified_groups=0
$ echo $?
0
```

**`SUMMARY records=820 groups=111 mismatches=0 unverified_groups=0`** — zero checksum mismatches
and zero unverified groups across all 820 merged pairs, exit status 0. The comparison semantics are
the fixed ones from `verify_p5ab.py:10-30`: exact-integer keys (`n`, `n_factors`, `bits`, `deg`,
…), exact-string keys (`sig`, `evals`, `lead`, `top`), float keys with fixed absolute or
relative-or-absolute tolerances, and a set of informational keys (`terms`, `nodes`, `ngroups`,
`n_terms`, `maxres`, `ops`, `instrs`, `slots`, `primes`, `inputs`, `outputs`, `backend`) that are
compared for information and **never gated**. The `numerical_roots` deg20 threshold is a documented
SPEC_DEFECT calibration (no f64 root can reach 1e-10 on that fixture); no benchmark value was
changed and no tolerance was loosened.

What this gate does **not** certify: (a) checksums that are bare integers (`univar_mul_z`,
`fateman_z`, `det_z`, …) parse to no `key=value` pair and are therefore compared vacuously — they
were checked by hand against the zym records in the parity pass (`parity-notes.md:136-139`); (b)
`det_z` and `solve_q` signatures are digit counts, so equality certifies output scale, not the
exact determinant or solution (Domain D caveats); (c) the informational keys above never participate
in a mismatch.

### 4.4 Parity pass

Before the timed campaign, a one-repetition correctness pass over the same plan ran with
`FL_RUNS=1`:

```sh
FL_OUT=benchmarks/compare/results-full-landscape-parity FL_RUNS=1 \
  FL_PLAN=benchmarks/compare/results-full-landscape-parity/plan.json \
  benchmarks/compare/run_full_landscape.sh
```

Its gate (recorded in `parity-notes.md:19-23`, not re-run here) is
`SUMMARY records=820 groups=111 mismatches=0 unverified_groups=0` (exit 0). The first pass, before
the harness fixes, reported `records=814 groups=111 mismatches=9 unverified_groups=0`. The nine
mismatches were harness bugs, and the fixes are worth naming because they determine what the timed
numbers compare:

1. **giac's `gbasis` order argument was silently ignored** — a bare symbol is not a
   `_INT_GROEBNER` subtype, so the call ran in a different order; the fix passes
   `change_subtype(gen(_REVLEX_ORDER), _INT_GROEBNER)`, after which giac's basis matches zym
   byte-for-byte on all six variants.
2. **giac used the wrong katsura fixture for `groebner_*`** — the square/standard katsura
   (`g_katsura_std_q`, used by `solve_poly_system`) instead of `g_katsura_q`; they are different
   ideals.
3. **giac `sparse_mul_zp` was unimplemented**; it now sums duplicate exponents and produces the
   same `982338`/`12341353` term counts.
4. **giac `numerical_roots` deg20 failed the residual gate** at 5.77e-08 because `proot` takes a
   composition shortcut with double-precision `pow()`; the leg now uses `proot(p, 30)` plus up to
   eight untimed Newton steps, reaching 4.58385329694e-10.
5. **ginacsym `--only-case gcd_zp` emitted nothing** (the block was gated on `gcd_z` only).
6. **ginacsym `calc_limit` recorded wrong values** — its `limit()` is a substitution front end;
   four variants now carry explicit skips with the verified reason.
7. **gmpy2 had no implementation for the Domain A additions**; the harness performs the
   convolution with `gmpy2.mpz` coefficients (this is the hand-written convolution that keeps its
   polynomial records out of the scored tables).
8. **numpy had no records for the gpu-f32 / compile-variant pairs**; six explicit skip records were
   added.

Two fixture facts that matter for reading Domain B/C numbers: two distinct katsura fixtures exist
(`g_katsura_q` for `groebner_*`, `g_katsura_std_q` for `solve_poly_system`), and the 4,000-term
`sparse_terms` operands contain one repeated exponent (3,999 unique after summing), which the gmpy2
and giac implementations both normalise.

### 4.5 Every skip, with its reason

The campaign has **167 skip-only pairs** and **64 distinct reason strings**; every skip-only pair
was skipped in all five runs (no pair is a mix of timed and skipped runs). The table below lists
every distinct (library, reason) combination, with the number of pairs carrying it; the counts sum
to 167. The pair-by-pair enumeration is in `merged/verification.md:133-307` (section "Skips") and
the reason text is also in the `skipped` key of each merged record. A skipped pair is not a
mismatch and is never imputed.

**Table 4.3. All skip reasons by library.** Values are counts of skip-only `(case, params)` pairs;
there is no timing unit. Pair counts per library: ginacsym 49, symbolica 38, symengine 30, giac 16,
simplipy 13, alkahest 6, numpy 6, flint 6, sympy 3.

| lib | pairs | recorded reason |
|---|---:|---|
| flint | 3 | FLINT has no symbolic root solver (`fmpz_poly.roots()` only returns integer roots) |
| flint | 3 | python-flint has no symbolic ring: `fmpz_mat`/`fmpq_mat` entries are concrete integers/rationals |
| sympy | 2 | SymPy's `Poly` is dense (DMP) and `sympy.polys.rings` is pure Python: the 1000-term sparse product takes 434 s and the 4000-term one ~6,643 s, out of budget |
| sympy | 1 | SymPy expand of the 35,960-term `(1+x+y+z+t)^14` product exceeds the budget (>300 s for one pass) |
| symengine | 5 | SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| symengine | 5 | SymEngine Python bindings expose no limit/gruntz API |
| symengine | 5 | SymEngine Python bindings expose no symbolic integrate API |
| symengine | 3 | SymEngine 0.15.0 Python wheel exposes no integer HNF/SNF/LLL normal forms |
| symengine | 3 | SymEngine Python bindings expose no summation/Gosper API |
| symengine | 3 | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | 2 | SymEngine 0.15.0 Python bindings expose no `apart()` |
| symengine | 2 | SymEngine 0.15.0 `factor()` factorises integers, not expressions (it raises "Integer required") |
| symengine | 1 | SymEngine 0.15.0 Python bindings expose no `together()` |
| symengine | 1 | SymEngine 0.15.0 Python wheel exposes no `simplify()`/rewrite engine |
| ginacsym | 5 | ginacsympy has no GF(p) coefficient domain; only exact integer/rational arithmetic is exposed |
| ginacsym | 5 | ginacsympy.integrate is not an antiderivative: x^2 maps to x^3 (the 1/(n+1) factor is missing) and products keep only the boundary term, so no integral checksum can be formed |
| ginacsym | 4 | ginac's factor() sign distribution is nondeterministic across processes (unit=1 evals=25,29,37,486,1051 vs unit=-1 evals=-486,-29,25,37,1051 for non_monic_prod); the products are exact but no reproducible unit/evals checksum exists |
| ginacsym | 4 | ginacsympy factor() is GiNaC's integer/rational factorisation; there is no GF(p) domain |
| ginacsym | 4 | ginacsympy.limit is substitution-based: it returns 0 for sin(x)/x and (tan(x)-sin(x))/x^3 at x=0 in all directions dir=+-/+/- (true limits 1 and 1/2), leaves exp(x+exp(-x))-exp(x) an unevaluated Limit at oo and returns -Infinity*x for x*log(x) at 0 (true limits are 0 and 0); no series-based limit entry point is exposed |
| ginacsym | 3 | ginacsympy exposes no integer HNF/SNF/LLL normal forms |
| ginacsym | 3 | ginacsympy exposes no real-root isolation |
| ginacsym | 3 | ginacsympy exposes no summation/Gosper API |
| ginacsym | 3 | ginacsympy.solve returns an empty solution list for every input tested (2*x-6, x^2-1, x^4-5x^2+4 and the Katsura system); only the linear lsolve front end works |
| ginacsym | 2 | ginac's factor() sign distribution is nondeterministic across processes (the leading sign and the negated factor swap for bivar_deg6/trivar_lcc); the products are exact but no reproducible unit/evals checksum exists |
| ginacsym | 2 | ginacsympy exposes fsolve (one root in a numeric bracket) but no all-roots numerical solver |
| ginacsym | 2 | ginacsympy exposes no canonicaliser/trigsimp rule engine (Simplify is a different algorithm, not fu/trigsimp) |
| ginacsym | 2 | ginacsympy exposes no polynomial discriminant |
| ginacsym | 2 | ginacsympy has no GF(p) coefficient domain |
| ginacsym | 2 | ginacsympy.apart returns the input unchanged for both fixtures (no partial-fraction decomposition) |
| ginacsym | 2 | ginacsympy.gcd returns 1 for gcd(G\*P, G\*Q) on both fixtures while gcd(X, X) = X, so no gcd value can be read from the library |
| ginacsym | 1 | ginacsympy.simplify segfaults (SIGSEGV) partway through the 10,000-expression corpus; the crash point is not deterministic (observed between expressions 400 and 600, single-expression replays of the same inputs succeed), so no full-corpus timing can be produced |
| symbolica | 7 | Symbolica 3.0.2 exposes no matrix type or integer determinant API (its public surface has no dense linear algebra; `Atom::solve` is an equation solver, not a determinant kernel) |
| symbolica | 5 | Symbolica 3.0.2 has no limit/gruntz API |
| symbolica | 5 | Symbolica 3.0.2 has no symbolic integration API |
| symbolica | 4 | Symbolica 3.0.2 exposes no matrix solve/LU API and no exact rational solution certificate; `Atom::solve` is a symbolic equation solver, not the matrix kernel this case measures |
| symbolica | 3 | Symbolica 3.0.2 exposes no GPU/WebGPU batch evaluator; only the CPU `ExpressionEvaluator` is available |
| symbolica | 3 | Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness |
| symbolica | 3 | Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness |
| symbolica | 3 | Symbolica 3.0.2 has no Gosper/summation API |
| symbolica | 3 | Symbolica's `ExpressionEvaluator` has a single compile path; no CPE/reuse/scalar variants exist to measure |
| symbolica | 2 | Symbolica has no Fu/trigsimp/simplify front end |
| giac | 6 | the giac 2.1.0 public API/CLI exposes no equivalent operation: the family is a zym-internal kernel (bit/integer or expression-DAG machinery) with no giac entry point |
| giac | 4 | giac 2.1.0 built without NTL/PARI: factor(poly % p) does not terminate (measured: a 120 s per-case timeout on the deg-20 fixture, and x^20+x+1 mod 998244353 hangs interactively); no public modular factorization entry point is exposed |
| giac | 1 | attempted but the canonical rational-function signature (numerator+denominator normalised by the denominator LC) has no direct giac public representation; skipped rather than emitting an unverifiable checksum |
| giac | 1 | cross_bench's corpus digest requires byte-identical rendered output for 10,000 expressions; giac's renderer is not a drop-in for the zym canonical printer (nodes is informational but corpus is exact) |
| giac | 1 | giac has no trigsimp entry point with cross_bench's fingerprint (simplify(...,trig) is a different rule set) |
| giac | 1 | giac has trigexpand/trigsimplify but no fu() rewrite engine; the cross_bench fingerprint is produced by zym's fu rule set |
| giac | 1 | giac solve() returns radicals/rootof objects, but cross_bench's roots_checksum_fixed canonicalisation of the returned roots has no stable giac representation |
| giac | 1 | giac's hermite()/smith()/lll() return the normal form without the unimodular transform cross_bench certifies (detu/ua), and no public API returns the pair |
| alkahest | 3 | alkahest's batch GPU path needs the cuda feature (LLVM 21 + CUDA driver); this host has neither, so the leg is a CPU-only build |
| alkahest | 1 | alkahest `CompileConfig` has no common-pair-elimination toggle (only expected_evals/force_tier) |
| alkahest | 1 | alkahest `CompileConfig` has no slot-reuse toggle (only expected_evals/force_tier) |
| alkahest | 1 | alkahest public API has no Fu algorithm; `simplify_trig` is rule-based trig simplification, not Fu |
| simplipy | 2 | simplipy-core has no `apart()`/partial-fraction entry point |
| simplipy | 2 | simplipy-core has no differentiation entry point |
| simplipy | 2 | simplipy-core has no `expand()` entry point; its public API is `ac_simplify` plus notation conversion |
| simplipy | 2 | simplipy-core has no `factor()` entry point; its public API is `ac_simplify` plus notation conversion |
| simplipy | 1 | simplipy-core has no `cancel()` entry point; its public API is `ac_simplify` plus notation conversion |
| simplipy | 1 | simplipy-core has no differentiation/Jacobian entry point |
| simplipy | 1 | simplipy-core has no fu entry point; the Engine only runs its learned AC rewrite set |
| simplipy | 1 | simplipy-core has no `together()` entry point; its public API is `ac_simplify` plus notation conversion |
| simplipy | 1 | simplipy-core has no trigsimp entry point; the Engine only runs its learned AC rewrite set |
| numpy | 4 | NumPy has no compile phase (lambdify returns a closure: there is no instruction-selection variant nocpe/noreuse/scalar to measure) and this harness measures the cpu tier only (gpu-f32 is zym's single-precision emulation path) |
| numpy | 2 | numpy leg measures the cpu tier only: the gpu-f32 tier is zym's single-precision (f32) emulation path and has no NumPy implementation in this harness |

### 4.6 What was run for this report, and what was not

Run by me in this session:

- `python3 benchmarks/compare/verify_p5ab.py benchmarks/compare/results-full-landscape/merged`
  → `SUMMARY records=820 groups=111 mismatches=0 unverified_groups=0`, exit 0 (§4.3).
- `sha256sum` and `ls -l` on `target/release/examples/cross_bench` → the campaign's digest and size
  (§4.1).
- `git rev-parse HEAD` and `git status --porcelain` → HEAD `3159cbf…` and the campaign's status
  lines (§4.1).
- An independent recomputation, from `merged/*.jsonl`, of all eight Domain C ratios and the four
  Domain C geometric means (symbolica 0.422171, sympy 0.00410959, giac 0.0637508, msolve 0.0255005;
  msolve net 0.0537838), the simplipy pair ratio (0.0775782), and the Domain E/F/G aggregates quoted
  in §2.5–§2.7 and §3 (e.g. Domain G alkahest 1t 0.144368 / 16t 0.056094, giac Domain F 0.085586,
  ginacsym Domain B 0.006331). All matched the values printed in the tables and the domain sections'
  JSON blocks; the simplipy ratio agrees with the summary JSON's value to within floating-point
  last-digit rounding.
- An extraction and count of the skip table from `merged/verification.md`: 167 skip-only pairs, 64
  distinct `(library, reason)` strings, per-library counts as in §4.5.

Not re-run here, and reported as the section author's checks: the per-domain ratio spot-checks, the
row-for-row `pairs.tsv`-vs-`merged/` comparisons, the min-over-five trace on raw run files, and the
parity-pass gate. Three of the domain sections also record that they regenerated a stale section
file (`domain-A.tool.txt`, `domain-D.md`, `domain-G.md`); the numbers used here are from the
regenerated files named at the head of each subsection.

---

## 5. Caveats

1. **Single-threaded references, multi-threaded zym.** Every reference library was measured
   single-threaded. Only the `zym` column uses 16 threads, so every `gm_ratio_16t` value compares
   multi-threaded zym against single-threaded references and is **not a like-for-like kernel
   comparison**. Symbolica is additionally restricted to one thread by its unlicensed build.
2. **Python-binding overhead.** FLINT (python-flint), SymPy, SymEngine, GinacSym and NumPy are timed
   as in-process calls from CPython (`run_python.py:707-721`: one untimed warm-up, then `reps` timed
   calls). Their numbers include the binding's per-call overhead, which the native zym, symbolica,
   alkahest and giac legs do not pay. Two FLINT versions are also in play: python-flint carries
   FLINT 3.6.0, while msolve, giac and alkahest link FLINT 3.4.0 from the sysroot — cross-library
   "flint" comparisons are comparisons of different FLINT builds.
3. **Measured tree state.** The timed campaign ran at HEAD `3159cbf` with no modifications under
   `crates/`; the p5d2 change set (foldhash/hashbrown plus the new `f4_q_fast.rs`) was uncommitted at
   the environment survey (`env.md`, HEAD `1301eb1`) and was committed before the campaign, so the
   measured binary contains it as committed. The only uncommitted files during the campaign were
   benchmark harness code outside `crates/` (`benchmarks/compare/run_python.py`,
   `benchmarks/symbolica_bench/src/main.rs`, `examples/cross_bench.rs`). The binary's sha256 and size
   match `campaign.md` and were re-checked for this report.
4. **The msolve CLI floor.** msolve is the only leg timed as a fresh CLI process per repetition, so
   its raw numbers include exec, dynamic loading, input parsing and output write. The floor used
   here, 1.7239 ms (1.7239369917660952 ms as measured in `msolve-overhead.json`), is the minimum of
   65 fresh F_p samples; the rational-input shape measured 5.145270 ms and the default-mode solve
   shape 4.936250 ms, so the net column understates msolve on the five Q/solve cases (its net times
   there are upper bounds). Raw msolve times are 90.7% floor on `cyclic4_fp`, 74.7% on `katsura4_fp`
   and 55.8% on `katsura5_fp`.
5. **gmpy2 is a bignum library.** It has no polynomial API. The 3 scored pairs are `bigint_mul`; the
   12 polynomial records in the raw JSONL come from a hand-written GMP-primitive convolution in the
   harness (`gmpy2.mpz` coefficients, harness loop), are not a gmpy2 polynomial result, and are
   excluded from every table and from the summary. Its 1.699 ratio is a bignum-to-bignum comparison
   on three sizes, one of which (1,024 bits) is near timer resolution.
6. **Host drift and a shared host.** Other agents ran throughout; the drift series rose from
   2.793123 ms to 3.877653 ms at its peak (1.3883×), giving `end/start = 1.287081`, which triggered a
   re-run of the last 13 families and a final `end2/start = 1.060942`. The minimum-over-five rule
   mitigates but does not eliminate this; within each repetition zym and zym-1t run before the
   references (`run_full_landscape.sh:195-198,508-512`), which biases ratios slightly in zym's
   favour (Domain D's FLINT losses are therefore conservative).
7. **Heterogeneous repetition counts and coverage.** `reps` per process ranges from 1 to 50 by case
   and leg (e.g. `solve_q n=64` reps=1 everywhere; `det_z n=128` reps=1 for flint/sympy/symengine;
   1,000,000-point JIT eval legs 2–3 samples; SymPy and SymEngine 1 rep in Domain F). Every leg is
   still the minimum over five fresh processes, but single-rep legs have no within-process minimum
   and are noisier. Coverage is uneven across legs and is always stated as explicit skips, never
   imputed.
8. **Ties and noise.** Domain D reports a median five-run max/min spread of 1.064 (p90 1.206, max
   1.761), so differences below roughly 5–10% are not resolved there. Results best read as ties:
   symbolica gcd_zp medium (1.00247), symbolica numerical_roots deg10 (1.00985), flint resultant_z
   univar_deg8 (1.00825), msolve katsura5_fp at 16 threads (0.99989), GIAC solve_q n=32 (0.999371,
   overlapping five-run ranges), and the two Domain G single-thread losses (numpy 1.03722, symbolica
   1.01073), which are reported as measured but are 1–4%. The 1,024-bit bigint times
   (0.00015–0.000962 ms) are near timer resolution.
9. **Weak checksums.** A zero-mismatch gate is only as strong as the signature. Bare-integer
   checksums (`univar_mul_z`, `fateman_z`, `det_z`, …) are compared vacuously; `det_z` and `solve_q`
   signatures are digit counts, so they certify output scale, not the exact value; informational
   keys (`nodes`, `ops`, `terms`, `maxres`, …) are never gated. On the 10k simplification corpus the
   shared `corpus=e4bae59bbc36d9c1` digest proves a common input and `ok=10000` proves a complete
   run, but the `nodes` values differ by leg and no per-expression output comparison was made, so no
   output-equivalence claim is made.
10. **giac is a reduced build.** `--disable-ntl --disable-pari` makes all four `factor_fp` variants
    unmeasurable (120 s timeout) and means the `factor_z` results — including giac's 5.66× win on
    cyclotomic_24 — come from that reduced build. A full giac build is not represented. (The
    environment survey records an earlier, different giac configure line; the campaign numbers come
    from the harness build.)
11. **Per-domain caveats that qualify the numbers above.** Domain A: sub-microsecond noise and no CLI
    leg. Domain B: ginacsym's aggregate rests on 2 of 26 variants; SymPy's `factor_fp` wins are
    FLINT's kernel behind `Poly.factor_list(modulus=p)`. Domain C: the `katsura5_fp` loss persists at
    16 threads; the 16t msolve win count includes a 0.01% margin. Domain D: load was rising during
    the window, zym runs first within each repetition, and `det_z`/`solve_q` checksums are digit
    counts. Domain E: `simplify_fast_10k` is one pair for simplipy and `nodes` is informational.
    Domain F: Symbolica/SymEngine cover only 6 series pairs and GinacSym 7, so those aggregates are
    not like-for-like with giac/SymPy's 19. Domain G: three of the twelve pairs are zym-only
    `gpu-f32`, compile legs are not like-for-like, and eight reference legs have no record at all.
12. **`pairs.tsv`'s `skipped` column is a count, not a reason.** Skip-only pairs hold `5` (or the
    run count), and the reason text lives only in `merged/<lib>.jsonl` and
    `merged/verification.md` (`merge_full_landscape.py:319,341-355`).
13. **cumodp has no numbers.** It is unusable on this host: no `nvcc`, no `nvidia-smi`, no
    `/dev/nvidia*`, no CUDA toolkit, no NVIDIA kernel module (only a Radeon 780M iGPU). The skip
    reason is `no_cuda`, a host limitation rather than a missing build recipe. No cumodp number
    exists and none is reported.

---

## Artifacts

| Path | Contents |
|---|---|
| `benchmarks/compare/results-full-landscape/pairs.tsv` | one row per `(lib, case, params)`, 820 rows |
| `benchmarks/compare/results-full-landscape/merged/<tag>.jsonl` | one merged record per pair (minimum over five runs) |
| `benchmarks/compare/results-full-landscape/merged/verification.md` | verifier report, including every skip text |
| `benchmarks/compare/results-full-landscape/<tag>.<family>.run1..5.jsonl` | raw per-process JSONL |
| `benchmarks/compare/results-full-landscape/drift.tsv` | the five drift samples |
| `benchmarks/compare/results-full-landscape/campaign.md` | protocol, wall clock, record counts, gaps |
| `benchmarks/compare/results-full-landscape/env.md` | host, toolchain, library versions, builds, blockers |
| `benchmarks/compare/results-full-landscape/msolve-overhead.json` | the 65-sample msolve floor measurement |
| `benchmarks/compare/results-full-landscape/sections/domain-{A,B,C,D,E,F,G}.md` | the seven domain sections merged here |
| `benchmarks/compare/results-full-landscape-parity/parity-notes.md` | one-repetition parity pass, harness fixes, gate |
