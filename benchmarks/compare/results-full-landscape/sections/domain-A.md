## Domain A — big integers and polynomial arithmetic

families: bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp

zym-1t timed pairs in this domain: 15; zym timed pairs: 15

| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| flint | 15 | 1.157 | 5/15 | 15 | 0.606 | 9/15 |
| symbolica | 15 | 0.521 | 8/15 | 15 | 0.273 | 12/15 |
| gmpy2 | 3 | 1.699 | 0/3 | 3 | 1.357 | 0/3 |
| sympy | 12 | 0.181 | 9/12 | 12 | 0.107 | 10/12 |
| symengine | 10 | 0.007 | 8/10 | 10 | 0.005 | 8/10 |
| ginacsym | 10 | 0.042 | 8/10 | 10 | 0.026 | 8/10 |
| giac | 15 | 3.529 | 3/15 | 15 | 1.848 | 3/15 |

### flint — per-pair detail (15 intersecting pairs)

| case | params | zym-1t ms | flint ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| bigint_mul | `{"bits":1024}` | 0.0002 | 0.00019 | 1.05263 | 0.0002 | 1.05263 |
| bigint_mul | `{"bits":131072}` | 0.409661 | 0.177953 | 2.30207 | 0.206819 | 1.16221 |
| bigint_mul | `{"bits":16384}` | 0.018025 | 0.010079 | 1.78837 | 0.018215 | 1.80722 |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.679281 | 0.396866 | 1.71161 | 0.328093 | 0.82671 |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.10516 | 1.27921 | 1.64568 | 0.63154 | 0.493696 |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.38794 | 4.14205 | 1.30079 | 1.36635 | 0.329873 |
| fateman_z | `{"d":8,"in_terms":495}` | 0.229633 | 0.110684 | 2.07467 | 0.11917 | 1.07667 |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.975602 | 0.971873 | 1.00384 | 0.963331 | 0.991211 |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 11.2943 | 14.6642 | 0.770195 | 3.14528 | 0.214487 |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 81.0884 | 108.371 | 0.748251 | 13.2676 | 0.122428 |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 46.4129 | 54.7176 | 0.848225 | 15.7683 | 0.288175 |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 536.261 | 1067.23 | 0.502479 | 211.779 | 0.198438 |
| univar_mul_z | `{"len":100}` | 0.002545 | 0.002374 | 1.07203 | 0.002575 | 1.08467 |
| univar_mul_z | `{"len":2000}` | 0.068282 | 0.079754 | 0.856158 | 0.068893 | 0.863819 |
| univar_mul_z | `{"len":500}` | 0.016702 | 0.013937 | 1.19839 | 0.016953 | 1.2164 |

### symbolica — per-pair detail (15 intersecting pairs)

| case | params | zym-1t ms | symbolica ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| bigint_mul | `{"bits":1024}` | 0.0002 | 0.00018 | 1.11111 | 0.0002 | 1.11111 |
| bigint_mul | `{"bits":131072}` | 0.409661 | 2.7656 | 0.148127 | 0.206819 | 0.0747827 |
| bigint_mul | `{"bits":16384}` | 0.018025 | 0.016372 | 1.10097 | 0.018215 | 1.11257 |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.679281 | 0.484215 | 1.40285 | 0.328093 | 0.677577 |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.10516 | 1.6522 | 1.27416 | 0.63154 | 0.382242 |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.38794 | 4.05172 | 1.32979 | 1.36635 | 0.337226 |
| fateman_z | `{"d":8,"in_terms":495}` | 0.229633 | 0.146753 | 1.56476 | 0.11917 | 0.812045 |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.975602 | 0.812412 | 1.20087 | 0.963331 | 1.18577 |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 11.2943 | 13.068 | 0.864272 | 3.14528 | 0.240686 |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 81.0884 | 708.681 | 0.114422 | 13.2676 | 0.0187215 |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 46.4129 | 113.985 | 0.407185 | 15.7683 | 0.138337 |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 536.261 | 1909.45 | 0.280846 | 211.779 | 0.110911 |
| univar_mul_z | `{"len":100}` | 0.002545 | 0.00548 | 0.464416 | 0.002575 | 0.469891 |
| univar_mul_z | `{"len":2000}` | 0.068282 | 1.14202 | 0.0597908 | 0.068893 | 0.0603258 |
| univar_mul_z | `{"len":500}` | 0.016702 | 0.075636 | 0.220821 | 0.016953 | 0.224139 |

### gmpy2 — per-pair detail (3 intersecting pairs)

| case | params | zym-1t ms | gmpy2 ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| bigint_mul | `{"bits":1024}` | 0.0002 | 0.00017 | 1.17647 | 0.0002 | 1.17647 |
| bigint_mul | `{"bits":131072}` | 0.409661 | 0.177563 | 2.30713 | 0.206819 | 1.16476 |
| bigint_mul | `{"bits":16384}` | 0.018025 | 0.00998 | 1.80611 | 0.018215 | 1.82515 |

### sympy — per-pair detail (12 intersecting pairs)

| case | params | zym-1t ms | sympy ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| bigint_mul | `{"bits":1024}` | 0.0002 | 0.000962 | 0.2079 | 0.0002 | 0.2079 |
| bigint_mul | `{"bits":131072}` | 0.409661 | 1.82258 | 0.22477 | 0.206819 | 0.113476 |
| bigint_mul | `{"bits":16384}` | 0.018025 | 0.063122 | 0.285558 | 0.018215 | 0.288568 |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.679281 | 0.315489 | 2.15311 | 0.328093 | 1.03995 |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.10516 | 7.476 | 0.281589 | 0.63154 | 0.0844756 |
| fateman_z | `{"d":8,"in_terms":495}` | 0.229633 | 0.163857 | 1.40142 | 0.11917 | 0.72728 |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.975602 | 166.976 | 0.00584276 | 0.963331 | 0.00576927 |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 11.2943 | 1991.05 | 0.00567254 | 3.14528 | 0.00157971 |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 81.0884 | 12782.9 | 0.00634353 | 13.2676 | 0.00103792 |
| univar_mul_z | `{"len":100}` | 0.002545 | 0.003957 | 0.643164 | 0.002575 | 0.650746 |
| univar_mul_z | `{"len":2000}` | 0.068282 | 0.088431 | 0.77215 | 0.068893 | 0.779059 |
| univar_mul_z | `{"len":500}` | 0.016702 | 0.01591 | 1.04978 | 0.016953 | 1.06556 |

### symengine — per-pair detail (10 intersecting pairs)

| case | params | zym-1t ms | symengine ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| bigint_mul | `{"bits":1024}` | 0.0002 | 0.000461 | 0.433839 | 0.0002 | 0.433839 |
| bigint_mul | `{"bits":131072}` | 0.409661 | 0.182993 | 2.23867 | 0.206819 | 1.1302 |
| bigint_mul | `{"bits":16384}` | 0.018025 | 0.01046 | 1.72323 | 0.018215 | 1.7414 |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.679281 | 276.711 | 0.00245484 | 0.328093 | 0.00118569 |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.10516 | 1197.2 | 0.00175841 | 0.63154 | 0.000527515 |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.38794 | 4657.83 | 0.00115675 | 1.36635 | 0.000293344 |
| fateman_z | `{"d":8,"in_terms":495}` | 0.229633 | 61.3987 | 0.00374003 | 0.11917 | 0.00194092 |
| univar_mul_z | `{"len":100}` | 0.002545 | 2.47851 | 0.00102683 | 0.002575 | 0.00103893 |
| univar_mul_z | `{"len":2000}` | 0.068282 | 1116.08 | 6.11802e-05 | 0.068893 | 6.17277e-05 |
| univar_mul_z | `{"len":500}` | 0.016702 | 63.801 | 0.000261783 | 0.016953 | 0.000265717 |

### ginacsym — per-pair detail (10 intersecting pairs)

| case | params | zym-1t ms | ginacsym ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| bigint_mul | `{"bits":1024}` | 0.0002 | 0.00028 | 0.714286 | 0.0002 | 0.714286 |
| bigint_mul | `{"bits":131072}` | 0.409661 | 0.186751 | 2.19362 | 0.206819 | 1.10746 |
| bigint_mul | `{"bits":16384}` | 0.018025 | 0.010189 | 1.76906 | 0.018215 | 1.78771 |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.679281 | 28.3785 | 0.0239365 | 0.328093 | 0.0115613 |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.10516 | 53.5396 | 0.0393198 | 0.63154 | 0.0117958 |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.38794 | 109.95 | 0.0490034 | 1.36635 | 0.0124269 |
| fateman_z | `{"d":8,"in_terms":495}` | 0.229633 | 11.4538 | 0.0200486 | 0.11917 | 0.0104044 |
| univar_mul_z | `{"len":100}` | 0.002545 | 0.769676 | 0.00330659 | 0.002575 | 0.00334556 |
| univar_mul_z | `{"len":2000}` | 0.068282 | 87.6528 | 0.000779006 | 0.068893 | 0.000785976 |
| univar_mul_z | `{"len":500}` | 0.016702 | 6.86073 | 0.00243444 | 0.016953 | 0.00247102 |

### giac — per-pair detail (15 intersecting pairs)

| case | params | zym-1t ms | giac ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| bigint_mul | `{"bits":1024}` | 0.0002 | 0.00015 | 1.33333 | 0.0002 | 1.33333 |
| bigint_mul | `{"bits":131072}` | 0.409661 | 0.184587 | 2.21934 | 0.206819 | 1.12044 |
| bigint_mul | `{"bits":16384}` | 0.018025 | 0.009869 | 1.82643 | 0.018215 | 1.84568 |
| fateman_z | `{"d":10,"in_terms":1001}` | 0.679281 | 0.114842 | 5.91492 | 0.328093 | 2.85691 |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.10516 | 0.224553 | 9.37491 | 0.63154 | 2.81243 |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.38794 | 0.43948 | 12.2598 | 1.36635 | 3.10901 |
| fateman_z | `{"d":8,"in_terms":495}` | 0.229633 | 0.053473 | 4.29437 | 0.11917 | 2.2286 |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 0.975602 | 0.062098 | 15.7107 | 0.963331 | 15.5131 |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 11.2943 | 0.298951 | 37.7798 | 3.14528 | 10.5211 |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 81.0884 | 0.930615 | 87.1342 | 13.2676 | 14.2568 |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 46.4129 | 96.757 | 0.479685 | 15.7683 | 0.162968 |
| sparse_mul_zp | `{"p":998244353,"terms":4000,"vars":3}` | 536.261 | 1393.16 | 0.384925 | 211.779 | 0.152014 |
| univar_mul_z | `{"len":100}` | 0.002545 | 0.002875 | 0.885217 | 0.002575 | 0.895652 |
| univar_mul_z | `{"len":2000}` | 0.068282 | 0.065005 | 1.05041 | 0.068893 | 1.05981 |
| univar_mul_z | `{"len":500}` | 0.016702 | 0.014247 | 1.17232 | 0.016953 | 1.18993 |

### What the domain shows

All ratios below are `zym-1t min_ms / reference min_ms`, so a value below 1
means zym was faster; `zym` is the 16-thread build and is reported separately.
The domain splits sharply by workload. zym-1t wins `sparse_mul_zp` outright —
46.4129 ms against FLINT's 54.7176 ms and giac's 96.757 ms at 1,000 terms
(0.848× and 0.480×), and 536.261 ms against FLINT's 1067.23 ms and Symbolica's
1909.45 ms at 4,000 terms (0.502× and 0.281×) — and its geometric mean is ahead
of Symbolica (0.521×, 8 wins/15), SymPy (0.181×, 9/12), SymEngine (0.00743×,
8/10) and GinacSym (0.0417×, 8/10). It is behind giac (3.529×, 3 wins/15),
gmpy2 (1.699× on its three `bigint_mul` pairs, 0 wins) and FLINT (1.157×,
5 wins/15): giac is 4.29×–12.26× faster on every `fateman_z` size and
15.71×–87.13× faster on every `fateman_zp` size, while 128-Kbit `bigint_mul`
takes 0.409661 ms in zym-1t against 0.177563–0.186751 ms in gmpy2, FLINT,
giac, SymEngine and GinacSym (2.19×–2.31×). The 16-thread run is up to 6.11×
faster than zym-1t on `fateman_zp` d=20 (81.0884 → 13.2676 ms) and moves the
geometric mean to 0.606× against FLINT and 0.273× against Symbolica, but it
still trails giac (1.848×) and gmpy2 (1.357×) and takes no `bigint_mul` or
`univar_mul_z` pair from the leader.

### Fastest per case

Winner = smallest `min_ms` among zym-1t and the seven in-scope reference
libraries, each on the families it is scored on; the 16-thread zym result is
noted where it is fastest overall.

- **bigint_mul** — giac at 1,024 bits (0.00015 ms) and 16,384 bits
  (0.009869 ms); gmpy2 at 131,072 bits (0.177563 ms). zym-1t is 1.33×, 1.83×
  and 2.31× behind those leaders.
- **univar_mul_z** — FLINT at 100 coefficients (0.002374 ms) and 500
  coefficients (0.013937 ms); giac at 2,000 coefficients (0.065005 ms).
  zym-1t is 1.07×, 1.20× and 1.05× behind.
- **fateman_z** — giac at all four sizes: 0.053473 ms (d=8), 0.114842 ms
  (d=10), 0.224553 ms (d=12) and 0.43948 ms (d=14).
- **fateman_zp** — giac at all three sizes: 0.062098 ms (d=10), 0.298951 ms
  (d=15) and 0.930615 ms (d=20).
- **sparse_mul_zp** — zym-1t at both sizes (46.4129 ms at 1,000 terms,
  536.261 ms at 4,000 terms); zym-16t is fastest overall on both
  (15.7683 ms and 211.779 ms).

### Measurement basis

zym-1t and Symbolica are timed as in-process library calls from their own Rust
benchmark binaries (`target/release/examples/cross_bench` and
`symbolica-bench`), one fresh process per `(tag, family)` repetition; FLINT,
gmpy2, SymPy, SymEngine and GinacSym are timed as in-process Python calls from
`benchmarks/compare/run_python.py` (`:707`, one `fn()` warm-up at `:712` then
per-rep timing), likewise one fresh process per `(tag, family)` repetition
(dispatch table in `benchmarks/compare/run_full_landscape.sh:81-82`). giac is
the only domain-A leg with a fresh process per `(case, params)`:
`benchmarks/compare/harnesses/giac/run:77` launches `build/giac-bench --one
<spec>` under a 120 s timeout for each spec, and each such process makes one
untimed warm-up and its timed reps of libgiac's C++ API — a per-case
subprocess, not a text CLI. Every leg ran in five fresh processes
per `(tag, family)` and the reported `min_ms` is the minimum over those five;
`reps` per pair are recorded in `pairs.tsv`. No domain-A number comes from a
command-line query interface: msolve, the campaign's CLI-only leg, has no pair
in domain A, so `--overhead msolve=1.7239369917660952` produced no net columns
here.

### Not measured

No library assigned to domain A lacks a timed pair: all seven (FLINT, gmpy2,
Symbolica, giac, SymEngine, GinacSym, SymPy) have at least one. Coverage is
partial for four of them, and every gap has an explicit skip record:

| library | timed / possible pairs | gaps and recorded reason |
|---|---:|---|
| FLINT | 15 / 15 | — |
| Symbolica | 15 / 15 | — |
| giac | 15 / 15 | — |
| gmpy2 | 3 / 3 in scope | the 12 polynomial pairs (`univar_mul_z`, `fateman_z`, `fateman_zp`, `sparse_mul_zp`) carry raw records but are out of scope by the report contract: a hand-written GMP-primitive convolution is not a gmpy2 polynomial API |
| SymPy | 12 / 15 | `fateman_z` d=14: SymPy expand of the 35,960-term product exceeds the 300 s budget; `sparse_mul_zp` 1,000 and 4,000 terms: dense DMP plus pure-Python rings, measured at 434 s and ~6,643 s, out of budget |
| SymEngine | 10 / 15 | 5× `fateman_zp`/`sparse_mul_zp`: the SymEngine 0.15.0 Python wheel exposes no GF(p) coefficient domain |
| GinacSym | 10 / 15 | 5× `fateman_zp`/`sparse_mul_zp`: `ginacsympy` has no GF(p) coefficient domain; only exact integer/rational arithmetic is exposed |

No other reference leg is assigned to domain A. msolve (CLI-only) measures only
Groebner/system cases, and NumPy, alkahest and simplipy are assigned to other
domains; they have no domain-A pairs and are not scored here.

### Caveats

- The 1,024-bit `bigint_mul` times (0.00015–0.000962 ms) are close to timer
  resolution; the 1.05–1.33× deficits against the native big-integer legs
  there should be treated as indicative, while the 1.7–2.31× gaps at 16 Kbit
  and 128 Kbit and the 4.3–87× gaps against giac on the `fateman_*` cases are
  well outside that noise.
- Every reference library was measured single-threaded; only the `zym` column
  is multi-threaded, so `gm_ratio_16t` compares zym on 16 threads against
  single-threaded references and is not a like-for-like kernel comparison.
- gmpy2 has 15 timed records in `pairs.tsv`, but the report's `LIB_CASE_SCOPE`
  scores only its 3 `bigint_mul` pairs; the table's 3-pair row is intentional.
- Nine ratios were recomputed from the raw records in `merged/` and agree with
  the tool to its 6-significant-figure display precision; no discrepancy was
  found.

*Generated with `python3 benchmarks/compare/landscape_report.py --domain A
--pairs benchmarks/compare/results-full-landscape/pairs.tsv --overhead
msolve=1.7239369917660952`; the `families:` line is exactly
`bigint_mul, univar_mul_z, fateman_z, fateman_zp, sparse_mul_zp`. The table and
detail rows above are that tool's markdown output, unedited.*
