# Cross-library benchmark tables

Libraries: zym, zym-1t, flint, symbolica, ginacsym, symengine, sympy, gmpy2

## Big-integer multiplication

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| bits=1024 | 0.40 µs | 0.31 µs | 0.20 µs | — | — | 0.52 µs | 0.0013 ms | 0.18 µs |
| bits=16384 | 0.026 ms | 0.020 ms | 0.013 ms | — | — | 0.011 ms | 0.071 ms | 0.012 ms |
| bits=131072 | 0.418 ms | 0.429 ms | 0.187 ms | — | — | 0.220 ms | 2.06 ms | 0.190 ms |

## Big-integer GCD

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| bits=1024 | 0.55 µs | 0.56 µs | 0.62 µs | — | — | n/a | 0.25 µs | 0.56 µs |
| bits=16384 | 0.0041 ms | 0.0034 ms | 0.0030 ms | — | — | — | 0.0012 ms | 0.0029 ms |
| bits=65536 | 0.017 ms | 0.014 ms | 0.011 ms | — | — | — | 0.0044 ms | 0.011 ms |

## Expression construction (flatten/canonicalise a sum)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| terms=256 | 0.019 ms | 0.020 ms | — | — | 0.323 ms | 0.053 ms | 0.645 ms | — |
| terms=2048 | 0.165 ms | 0.171 ms | — | — | 19.59 ms | 0.437 ms | 9.44 ms | — |
| terms=8192 | 0.812 ms | 0.833 ms | — | — | 367 ms | 1.73 ms | 37.93 ms | — |

## Expression operation count (cached metadata)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| terms=256 | 0.01 µs | 0.01 µs | — | — | — | — | 1.73 ms | — |
| terms=2048 | 0.01 µs | 0.01 µs | — | — | — | — | 127 ms | — |
| terms=8192 | 0.01 µs | 0.01 µs | — | — | — | — | 508 ms | — |

## Dense univariate multiplication over F_p (p = 998244353)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| len=1024, p=998244353 | 0.040 ms | 0.041 ms | 0.065 ms | — | — | — | 0.073 ms | — |
| len=8192, p=998244353 | 0.346 ms | 0.344 ms | 1.16 ms | — | — | — | 1.19 ms | — |
| len=65536, p=998244353 | 3.90 ms | 4.02 ms | 11.79 ms | — | — | — | — | — |

## Dense univariate multiplication over Z

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| len=100 | 0.0053 ms | 0.0035 ms | 0.0025 ms | 0.0050 ms | 0.540 ms | — | 0.0048 ms | — |
| len=500 | 0.023 ms | 0.024 ms | 0.015 ms | 0.071 ms | 2.59 ms | — | 0.021 ms | — |
| len=2000 | 0.176 ms | 0.178 ms | 0.085 ms | 1.10 ms | 12.29 ms | — | 0.094 ms | — |

## NTT convolution (zym explicit; FLINT auto in univar_mul_zp)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| len=1024, p=998244353 | 0.033 ms | 0.034 ms | — | — | — | — | — | — |
| len=8192, p=998244353 | 0.276 ms | 0.286 ms | — | — | — | — | — | — |
| len=65536, p=998244353 | 3.08 ms | 3.19 ms | — | — | — | — | — | — |

## Sparse multivariate multiplication over F_p (200-term exponents)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| terms=1000, vars=3, p=998244353 | 52.77 ms | 83.66 ms | 54.34 ms | 114 ms | — | — | — | — |
| terms=4000, vars=3, p=998244353 | 281 ms | 791 ms | 1070 ms | — | — | — | — | — |

## Fateman f*(f+1) over F_p, f=(1+x+y+z+t)^d

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| d=8, p=998244353, in_terms=495 | — | — | — | — | — | — | 53.85 ms | — |
| d=10, p=998244353, in_terms=1001 | 1.01 ms | 1.97 ms | 1.03 ms | 0.795 ms | — | — | 176 ms | — |
| d=12, p=998244353, in_terms=1820 | — | — | — | — | — | — | 491 ms | — |
| d=15, p=998244353, in_terms=3876 | 5.15 ms | 23.17 ms | 14.30 ms | 11.12 ms | — | — | — | — |
| d=20, p=998244353, in_terms=10626 | 29.65 ms | 164 ms | 108 ms | 699 ms | — | — | — | — |

## Fateman f*(f+1) over Z, f=(1+x+y+z+t)^d

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| d=8, in_terms=495 | 0.657 ms | 0.667 ms | 0.128 ms | 0.138 ms | 12.18 ms | 63.96 ms | 2.61 ms | — |
| d=10, in_terms=1001 | 0.989 ms | 2.19 ms | 0.427 ms | 0.457 ms | 33.21 ms | 445 ms | 4.82 ms | — |
| d=12, in_terms=1820 | 2.05 ms | 6.74 ms | 1.45 ms | 2.09 ms | 67.47 ms | 2257 ms | 8.11 ms | — |
| d=14, in_terms=3060 | 4.49 ms | 17.52 ms | 3.87 ms | 4.06 ms | 128 ms | — | — | — |

## Multivariate GCD over F_p: gcd(G*P, G*Q)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| vars=3, p=998244353, a_terms=12, b_terms=12, size=small | 0.034 ms | 0.022 ms | 0.025 ms | — | — | — | 0.890 ms | — |
| vars=3, p=998244353, a_terms=34, b_terms=33, size=medium | 0.053 ms | 0.054 ms | 0.054 ms | 0.031 ms | — | — | 4.57 ms | — |

## Multivariate GCD over Z: gcd(G*P, G*Q)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| vars=3, a_terms=12, b_terms=12, size=small | 0.020 ms | 0.020 ms | 0.079 ms | — | — | — | 0.210 ms | — |
| vars=3, a_terms=34, b_terms=33, size=medium | 0.049 ms | 0.048 ms | 0.183 ms | 0.045 ms | 0.570 ms | — | 0.374 ms | — |

## Exact dense determinant over Z

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| n=8 | 0.017 ms | 0.017 ms | 0.0015 ms | — | 0.066 ms | 0.044 ms | 1.10 ms | — |
| n=16 | 0.306 ms | 0.300 ms | 0.024 ms | — | 1.01 ms | 0.521 ms | 13.32 ms | — |
| n=32 | 0.642 ms | 0.638 ms | 0.122 ms | — | 12.33 ms | 5.40 ms | 116 ms | — |
| n=48 | 2.66 ms | 2.67 ms | 0.454 ms | — | 57.70 ms | 20.95 ms | 398 ms | — |
| n=64 | 7.99 ms | 8.24 ms | 0.896 ms | — | — | 65.03 ms | 902 ms | — |
| n=96 | 38.63 ms | 38.96 ms | 2.54 ms | — | — | 235 ms | 3374 ms | — |
| n=128 | 23.98 ms | 204 ms | 5.42 ms | — | — | 626 ms | 8317 ms | — |

## Dense determinant over F_p

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| n=64, p=998244353 | 0.135 ms | 0.134 ms | 0.053 ms | — | — | — | — | — |
| n=128, p=998244353 | 0.434 ms | 0.433 ms | 0.346 ms | — | — | — | — | — |
| n=256, p=998244353 | 2.28 ms | 2.26 ms | 2.41 ms | — | — | — | — | — |
| n=512, p=998244353 | 14.19 ms | 13.91 ms | 19.11 ms | — | — | — | — | — |
| n=1024, p=998244353 | 98.44 ms | 101 ms | 133 ms | — | — | — | — | — |

## Exact rational linear solve A x = b

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| n=8, rhs_cols=1 | 0.044 ms | 0.045 ms | 0.0048 ms | — | 0.183 ms | 0.090 ms | 0.745 ms | — |
| n=16, rhs_cols=1 | 0.839 ms | 0.883 ms | 0.053 ms | — | 1.78 ms | 1.01 ms | 1.81 ms | — |
| n=32, rhs_cols=1 | 3.34 ms | 3.40 ms | 0.204 ms | — | 16.98 ms | 13.91 ms | 6.91 ms | — |
| n=64, rhs_cols=1 | 6.96 ms | 6.99 ms | 1.05 ms | — | — | 229 ms | — | — |

## Exact rational multi-RHS solve A X = B

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| n=16, rhs_cols=16 | 0.602 ms | 0.597 ms | 0.376 ms | — | — | — | 6.09 ms | — |
| n=32, rhs_cols=32 | 3.96 ms | 4.42 ms | 3.68 ms | — | — | — | 34.47 ms | — |
| n=64, rhs_cols=64 | 11.00 ms | 45.91 ms | 38.00 ms | — | — | — | — | — |

## Exact reduced row echelon form over Z

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| cols=32, rows=32 | 0.040 ms | 0.041 ms | 0.0099 ms | — | — | — | 3.60 ms | — |
| cols=48, rows=48 | 0.336 ms | 0.310 ms | 0.038 ms | — | — | — | — | — |
| cols=48, rows=32 | 2.55 ms | 2.87 ms | 1.14 ms | — | — | — | 10.32 ms | — |

## Exact rank over Z

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| cols=48, rows=32 | 2.83 ms | 2.87 ms | 0.944 ms | — | 23.55 ms | — | 10.01 ms | — |
| cols=96, rows=64 | 9.98 ms | 35.13 ms | 21.48 ms | — | — | — | — | — |

## Exact integer inverse A X = den I

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| n=16 | 0.620 ms | 0.630 ms | 0.482 ms | — | 7.60 ms | 5.25 ms | 2.55 ms | — |
| n=32 | 2.45 ms | 4.64 ms | 4.95 ms | — | 103 ms | 84.99 ms | 23.61 ms | — |

## Exact integer nullspace basis

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| cols=48, rows=32 | 2.68 ms | 3.02 ms | 1.08 ms | — | — | — | 12.64 ms | — |
| cols=64, rows=32 | 3.08 ms | 4.50 ms | 1.72 ms | — | — | — | — | — |

## Squarefree decomposition of 2*(x+y)^2*(y+1)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| vars=2, repeat=2 | 0.026 ms | 0.017 ms | 0.0073 ms | — | — | — | 2.56 ms | — |

## Sparse symbolic MNA RC ladder (zym only)

| params | zym | zym-1t | flint | symbolica | ginacsym | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|---|
| nodes=20 | 1.79 ms | 1.78 ms | — | — | — | — | — | — |
| nodes=50 | 11.68 ms | 16.81 ms | — | — | — | — | — | — |
| nodes=100 | 82.16 ms | 121 ms | — | — | — | — | — | — |
| nodes=200 | 585 ms | 994 ms | — | — | — | — | — | — |

## Skipped cases

| lib | case | params | reason |
|---|---|---|---|
| symengine | bigint_gcd | bits=1024 | SymEngine Python bindings do not expose gcd |

