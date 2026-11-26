# Full-landscape report

source: `benchmarks/compare/results-full-landscape/pairs.tsv`

reference legs present: flint, symbolica, gmpy2, sympy, symengine, ginacsym, numpy, giac, msolve, alkahest, simplipy

## Domain B — factorisation, GCD, resultants and real roots

families: factor_fp, factor_z, factor_mpoly, gcd_z, gcd_zp, resultant_z, discriminant_z, isolate_real_roots, numerical_roots, solve_poly_higher

zym-1t timed pairs in this domain: 26; zym timed pairs: 26

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| flint | 23 | 0.465 | 15/23 | 23 | 0.467 | 15/23 |
| symbolica | 26 | 0.582 | 16/26 | 26 | 0.583 | 17/26 |
| sympy | 26 | 0.058 | 22/26 | 26 | 0.058 | 22/26 |
| ginacsym | 2 | 0.006 | 2/2 | 2 | 0.006 | 2/2 |
| giac | 19 | 0.113 | 18/19 | 19 | 0.113 | 18/19 |

### flint — per-pair detail (23 intersecting pairs)

| case | params | zym-1t ms | flint ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000742 | 0.000701 | 1.05849 | 0.000721 | 1.02853 |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001092 | 0.000992 | 1.10081 | 0.001042 | 1.0504 |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.072908 | 0.039595 | 1.84134 | 0.07371 | 1.8616 |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.397274 | 0.132762 | 2.99238 | 0.401691 | 3.02565 |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.198105 | 0.111511 | 1.77655 | 0.198045 | 1.77601 |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.492534 | 0.254001 | 1.9391 | 0.491723 | 1.93591 |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.051478 | 0.060936 | 0.844788 | 0.05807 | 0.952967 |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.034245 | 0.043753 | 0.782689 | 0.035047 | 0.801019 |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.112714 | 0.337731 | 0.333739 | 0.112132 | 0.332016 |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.037942 | 0.029315 | 1.29429 | 0.037591 | 1.28231 |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.033353 | 0.051528 | 0.647279 | 0.033864 | 0.657196 |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.168088 | 0.20072 | 0.837425 | 0.167758 | 0.835781 |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007294 | 0.078199 | 0.0932749 | 0.007334 | 0.0937864 |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016592 | 0.16332 | 0.101592 | 0.016752 | 0.102572 |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.011983 | 0.018465 | 0.648957 | 0.012032 | 0.651611 |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.028825 | 0.033744 | 0.854226 | 0.028254 | 0.837304 |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.127372 | 0.841736 | 0.151321 | 0.125448 | 0.149035 |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.004989 | 0.270352 | 0.0184537 | 0.004969 | 0.0183797 |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023274 | 0.342028 | 0.0680471 | 0.023164 | 0.0677254 |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006151 | 0.21607 | 0.0284676 | 0.006202 | 0.0287037 |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.029716 | 0.109447 | 0.27151 | 0.029727 | 0.271611 |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022031 | 0.02619 | 0.841199 | 0.022092 | 0.843528 |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001222 | 0.001212 | 1.00825 | 0.001232 | 1.0165 |

### symbolica — per-pair detail (26 intersecting pairs)

| case | params | zym-1t ms | symbolica ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000742 | 0.000601 | 1.23461 | 0.000721 | 1.19967 |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001092 | 0.000972 | 1.12346 | 0.001042 | 1.07202 |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.072908 | 0.186794 | 0.390312 | 0.07371 | 0.394606 |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.397274 | 0.863788 | 0.459921 | 0.401691 | 0.465034 |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.198105 | 0.764239 | 0.259219 | 0.198045 | 0.25914 |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.492534 | 1.54646 | 0.318491 | 0.491723 | 0.317966 |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.051478 | 0.039525 | 1.30242 | 0.05807 | 1.4692 |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.034245 | 0.019116 | 1.79143 | 0.035047 | 1.83339 |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.112714 | 0.175132 | 0.643595 | 0.112132 | 0.640271 |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.037942 | 0.024376 | 1.55653 | 0.037591 | 1.54213 |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.033353 | 0.038854 | 0.858419 | 0.033864 | 0.87157 |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.168088 | 0.286673 | 0.586341 | 0.167758 | 0.585189 |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007294 | 0.005159 | 1.41384 | 0.007334 | 1.42159 |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016592 | 0.042921 | 0.386571 | 0.016752 | 0.390298 |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.011983 | 0.014287 | 0.838735 | 0.012032 | 0.842164 |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.028825 | 0.028754 | 1.00247 | 0.028254 | 0.982611 |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.127372 | 0.0788 | 1.6164 | 0.125448 | 1.59198 |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.004989 | 0.016711 | 0.298546 | 0.004969 | 0.297349 |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023274 | 0.04212 | 0.552564 | 0.023164 | 0.549953 |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006151 | 0.006091 | 1.00985 | 0.006202 | 1.01822 |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.029716 | 0.03166 | 0.938598 | 0.029727 | 0.938945 |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022031 | 0.019908 | 1.10664 | 0.022092 | 1.1097 |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001222 | 0.001513 | 0.807667 | 0.001232 | 0.814276 |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.012604 | 0.27417 | 0.0459715 | 0.012564 | 0.0458256 |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.009488 | 0.050205 | 0.188985 | 0.009378 | 0.186794 |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.025849 | 0.730535 | 0.0353837 | 0.025859 | 0.0353973 |

### sympy — per-pair detail (26 intersecting pairs)

| case | params | zym-1t ms | sympy ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000742 | 0.021901 | 0.0338797 | 0.000721 | 0.0329209 |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001092 | 0.027713 | 0.0394039 | 0.001042 | 0.0375997 |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 0.072908 | 0.056427 | 1.29208 | 0.07371 | 1.30629 |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 0.397274 | 0.160775 | 2.47099 | 0.401691 | 2.49847 |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 0.198105 | 0.135968 | 1.457 | 0.198045 | 1.45656 |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 0.492534 | 0.29054 | 1.69524 | 0.491723 | 1.69245 |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.051478 | 1.07731 | 0.0477837 | 0.05807 | 0.0539026 |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.034245 | 1.50205 | 0.0227989 | 0.035047 | 0.0233328 |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.112714 | 0.367247 | 0.306916 | 0.112132 | 0.305331 |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.037942 | 0.040456 | 0.937858 | 0.037591 | 0.929182 |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.033353 | 0.057339 | 0.581681 | 0.033864 | 0.590593 |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.168088 | 0.209557 | 0.802111 | 0.167758 | 0.800536 |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007294 | 0.177807 | 0.041022 | 0.007334 | 0.041247 |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016592 | 0.343021 | 0.0483702 | 0.016752 | 0.0488367 |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.011983 | 0.807381 | 0.0148418 | 0.012032 | 0.0149025 |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.028825 | 2.95837 | 0.00974354 | 0.028254 | 0.00955053 |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.127372 | 1.58631 | 0.0802946 | 0.125448 | 0.0790817 |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.004989 | 0.500579 | 0.00996646 | 0.004969 | 0.00992651 |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023274 | 0.141899 | 0.164018 | 0.023164 | 0.163243 |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006151 | 7.75204 | 0.000793469 | 0.006202 | 0.000800047 |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.029716 | 44.9927 | 0.000660462 | 0.029727 | 0.000660707 |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022031 | 1.83199 | 0.0120257 | 0.022092 | 0.012059 |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001222 | 0.049383 | 0.0247454 | 0.001232 | 0.0249479 |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 0.012604 | 1.75899 | 0.0071655 | 0.012564 | 0.00714276 |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 0.009488 | 0.874368 | 0.0108513 | 0.009378 | 0.0107255 |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 0.025849 | 3.12368 | 0.00827517 | 0.025859 | 0.00827837 |

### ginacsym — per-pair detail (2 intersecting pairs)

| case | params | zym-1t ms | ginacsym ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022031 | 4.14705 | 0.00531245 | 0.022092 | 0.00532716 |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001222 | 0.161977 | 0.00754428 | 0.001232 | 0.00760602 |

### giac — per-pair detail (19 intersecting pairs)

| case | params | zym-1t ms | giac ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.000742 | 0.019477 | 0.0380962 | 0.000721 | 0.037018 |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 0.001092 | 0.02629 | 0.0415367 | 0.001042 | 0.0396348 |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 0.051478 | 0.623763 | 0.0825281 | 0.05807 | 0.0930963 |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 0.034245 | 0.490921 | 0.0697566 | 0.035047 | 0.0713903 |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 0.112714 | 0.019908 | 5.66174 | 0.112132 | 5.63251 |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 0.037942 | 0.081565 | 0.465175 | 0.037591 | 0.460872 |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 0.033353 | 0.138212 | 0.241318 | 0.033864 | 0.245015 |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 0.168088 | 0.56433 | 0.297854 | 0.167758 | 0.297269 |
| gcd_z | `{"a_terms":12,"b_terms":12,"size":"small","vars":3}` | 0.007294 | 0.226871 | 0.0321504 | 0.007334 | 0.0323267 |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 0.016592 | 0.295641 | 0.0561221 | 0.016752 | 0.0566633 |
| gcd_zp | `{"a_terms":12,"b_terms":12,"p":998244353,"size":"small","vars":3}` | 0.011983 | 0.17882 | 0.0670115 | 0.012032 | 0.0672855 |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 0.028825 | 0.295711 | 0.0974769 | 0.028254 | 0.095546 |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 0.127372 | 0.228383 | 0.557712 | 0.125448 | 0.549288 |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.004989 | 0.051006 | 0.097812 | 0.004969 | 0.0974199 |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.023274 | 0.124517 | 0.186914 | 0.023164 | 0.186031 |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 0.006151 | 1.02019 | 0.00602925 | 0.006202 | 0.00607924 |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 0.029716 | 0.104338 | 0.284805 | 0.029727 | 0.284911 |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 0.022031 | 0.371795 | 0.0592558 | 0.022092 | 0.0594198 |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 0.001222 | 0.026991 | 0.0452744 | 0.001232 | 0.0456448 |


### What the domain shows

zym is ahead of every scored library on geometric mean: `gm_ratio` 0.465 against flint over 23 timed pairs (zym strictly faster on 15), 0.582 against symbolica over 26 (16), 0.113 against giac over 19 (18), 0.058 against sympy over 26 (22) and 0.006 against ginacsym over 2 (2). The 16-thread zym leg changes these by at most 0.002 (0.467, 0.583, 0.113, 0.058, 0.006), so these kernels gain essentially nothing from threads. Absolute times are small — zym's domain-B records run from 0.000742 ms (`discriminant_z` deg6) to 0.493 ms (`factor_fp` deg40 mod 998244353) — but the gaps to the references are large: 45.0 ms for sympy on `numerical_roots` deg20 versus zym's 0.0297 ms (about 1500x), and 4.15 ms for ginacsym on `resultant_z` bivar_deg5 versus 0.0220 ms (about 188x).

It is not a clean sweep. Of 26 case variants zym is fastest on 10, symbolica on 10, flint on 5 and giac on 1. zym loses all four `factor_fp` variants to flint (1.84x at deg20/p65537, 1.78x at deg20/p998244353, 2.99x at deg40/p65537, 1.94x at deg40/p998244353; 0.397 ms versus 0.133 ms on the worst) and all four to sympy too (1.29x–2.47x). It loses `factor_mpoly` to symbolica (1.30x on bivar_deg6, 1.79x on trivar_lcc), `factor_z` non_monic_prod to symbolica (1.56x) and flint (1.29x), `gcd_z` small to symbolica (1.41x), `isolate_real_roots` deg12_mixed to symbolica (1.62x), `discriminant_z` to symbolica (1.23x and 1.12x), and the largest single defeat in the domain is `factor_z` cyclotomic_24 to giac: 0.1127 ms versus 0.0199 ms, 5.66x. Against flint it also loses `discriminant_z` (1.06x and 1.10x) and `resultant_z` univar_deg8 (1.008x, 10 ns). ginacsym never beats zym. Where zym is far ahead: GCD over Z (0.093x flint on small, 0.102x on medium), real-root isolation (0.018x flint on quintic, 0.068x on wilkinson_8), numerical roots (0.00066x sympy at deg20) and all three `solve_poly_higher` variants (0.035x–0.189x symbolica).

### Fastest per case

**Fastest per case:** `factor_fp` — flint on all four variants (0.0396 / 0.1328 / 0.1115 / 0.2540 ms); `factor_z` — giac on cyclotomic_24 (0.0199 ms), symbolica on non_monic_prod (0.0244 ms), zym on swinnerton_dyer_s3 (0.0334 ms) and swinnerton_dyer_s4 (0.1681 ms); `factor_mpoly` — symbolica on both (0.0395 / 0.0191 ms); `gcd_z` — symbolica on small (0.00516 ms), zym on medium (0.01659 ms); `gcd_zp` — zym on small (0.01198 ms), symbolica on medium (0.02875 versus zym 0.02883 ms); `resultant_z` — symbolica on bivar_deg5 (0.01991 ms), flint on univar_deg8 (0.001212 versus zym 0.001222 ms); `discriminant_z` — symbolica on both (0.000601 / 0.000972 ms); `isolate_real_roots` — symbolica on deg12_mixed (0.0788 ms), zym on quintic (0.00499 ms) and wilkinson_8 (0.02327 ms); `numerical_roots` — symbolica on deg10 (0.006091 versus zym 0.006151 ms), zym on deg20 (0.02972 ms); `solve_poly_higher` — zym on all three (0.01260 / 0.00949 / 0.02585 ms).

### Measurement basis

zym and zym-1t are in-process library calls inside the native `target/release/examples/cross_bench` binary, with zym-1t pinned by `RAYON_NUM_THREADS=1` (`benchmarks/compare/run_full_landscape.sh:37` and `:407`). flint, sympy and ginacsym are in-process library calls inside a fresh CPython process per family and repetition (`python3 benchmarks/compare/run_python.py --lib <tag>`, i.e. python-flint, SymPy `Poly`, ginacsympy). symbolica is an in-process call inside the native `benchmarks/symbolica_bench/target/release/symbolica-bench` binary. giac is the only per-case separate-process leg: `benchmarks/compare/harnesses/giac/run` starts `build/giac-bench --one <idx>` once per (family, params) spec under a 120 s timeout, and that driver links libgiac and times its API calls in-process, so process startup is outside the timed region. Every leg follows the campaign protocol: five fresh processes per (library, case, params), one untimed warm-up inside each, minimum over the five reported (dispatch per `benchmarks/compare/run_full_landscape.sh:36-42,405-416`; giac process model per `benchmarks/compare/harnesses/giac/README.md`).

### Not measured

No library assigned to domain B lacks a timed pair: flint 23, symbolica 26, sympy 26, giac 19, ginacsym 2. Coverage inside those legs is uneven and is recorded as explicit skips, never imputed. ginacsym timed only the two `resultant_z` variants; its other 24 were skipped with API-level reasons (no GF(p) coefficient domain, no polynomial discriminant, no real-root isolation, `solve` returning empty lists, and `gcd(G*P, G*Q)` returning 1 on both fixtures). flint has no symbolic root solver, so its three `solve_poly_higher` variants are skipped. giac skips all four `factor_fp` variants (modular `factor(poly % p)` does not terminate in this build) and all three `solve_poly_higher` variants. gmpy2, symengine, numpy, msolve, alkahest and simplipy are not domain-B libraries per `benchmarks/compare/landscape_report.py:104-114` and have no row here; msolve has no domain-B pair, so the `--overhead msolve=...` argument passed to the report tool affects nothing in this section.

### Reproduction check

Six ratios recomputed from the merged records match the tool: flint `factor_z` cyclotomic_24 0.333739 (tool 0.333739), giac `factor_z` cyclotomic_24 5.661744 (5.66174), sympy `numerical_roots` deg20 0.000660 (0.000660462), ginacsym `resultant_z` bivar_deg5 0.005312 (0.00531245), symbolica `gcd_z` medium 0.386571 (0.386571) and flint `factor_fp` deg40/p65537 2.992377 (2.99238). Independently, all 148 domain-B `pairs.tsv` rows equal the minimum of their five `*.run*.jsonl` files (0 mismatches), and the five geometric means recomputed from `merged/*.jsonl` reproduce the JSON block's values (e.g. flint 0.464950189998091 versus 0.4649501899980906).

### Caveats

- ginacsym's 0.0063 geometric mean rests on 2 of 26 variants; the other 24 are skipped. One skip reason (`ginacsympy.gcd` returning 1 for gcd(G*P, G*Q)) may indicate an API-usage limitation rather than an absent capability; it is recorded as skipped and was not investigated further.
- giac 2.1.0 was configured `--disable-ntl --disable-pari` (see `benchmarks/compare/harnesses/giac/README.md`). `factor_fp` is therefore unmeasurable (120 s timeout) and the `factor_z` numbers — including giac's 5.66x win on cyclotomic_24 — come from this reduced-feature build; a full giac build is not represented.
- sympy's `factor_fp` record note says `GF(p) DUP_Flint`; sympy's 1.29x–2.47x wins there are FLINT's kernel behind `Poly.factor_list(modulus=p)`, not an independent SymPy implementation.
- Three results are within noise and should be read as ties: symbolica on gcd_zp medium (1.00247, 0.07 us), symbolica on numerical_roots deg10 (1.00985, 0.06 us) and flint on resultant_z univar_deg8 (1.00825, 10 ns).
- The 16-thread zym leg is within 0.6% of the 1-thread leg for every library (0.467 versus 0.465 for flint, 0.583 versus 0.582 for symbolica, 0.113 versus 0.113 for giac, 0.058 versus 0.058 for sympy, 0.006 versus 0.006 for ginacsym): these kernels do not scale with threads.
