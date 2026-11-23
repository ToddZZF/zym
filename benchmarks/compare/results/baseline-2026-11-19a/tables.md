# Cross-library benchmark tables

Libraries: zym, zym-1t, flint, symbolica, symengine, sympy, gmpy2

## Big-integer multiplication

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| bits=1024 | 0.40 µs | 0.31 µs | 0.20 µs | — | 0.52 µs | 0.0013 ms | 0.18 µs |
| bits=16384 | 0.020 ms | 0.020 ms | 0.013 ms | — | 0.011 ms | 0.071 ms | 0.012 ms |
| bits=131072 | 0.431 ms | 0.444 ms | 0.187 ms | — | 0.220 ms | 2.06 ms | 0.190 ms |

## Big-integer GCD

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| bits=1024 | 0.57 µs | 0.58 µs | 0.62 µs | — | n/a | 0.25 µs | 0.56 µs |
| bits=16384 | 0.0034 ms | 0.0035 ms | 0.0030 ms | — | — | 0.0012 ms | 0.0029 ms |
| bits=65536 | 0.014 ms | 0.015 ms | 0.011 ms | — | — | 0.0044 ms | 0.011 ms |

## Expression construction (flatten/canonicalise a sum)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| terms=256 | 0.143 ms | 0.146 ms | — | — | 0.053 ms | 0.645 ms | — |
| terms=2048 | 1.24 ms | 1.27 ms | — | — | 0.437 ms | 9.44 ms | — |
| terms=8192 | 5.55 ms | 5.56 ms | — | — | 1.73 ms | 37.93 ms | — |

## Expression operation count (cached metadata)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| terms=256 | 0.01 µs | 0.01 µs | — | — | — | 1.73 ms | — |
| terms=2048 | 0.01 µs | 0.01 µs | — | — | — | 127 ms | — |
| terms=8192 | 0.01 µs | 0.01 µs | — | — | — | 508 ms | — |

## Dense univariate multiplication over F_p (p = 998244353)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| len=1024, p=998244353 | 1.21 ms | 1.24 ms | 0.065 ms | — | — | 0.073 ms | — |
| len=8192, p=998244353 | 11.57 ms | 76.51 ms | 1.16 ms | — | — | 1.19 ms | — |
| len=65536, p=998244353 | 793 ms | 4997 ms | 11.79 ms | — | — | — | — |

## Dense univariate multiplication over Z

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| len=100 | 0.021 ms | 0.020 ms | 0.0025 ms | 0.0050 ms | — | 0.0048 ms | — |
| len=500 | 0.357 ms | 0.355 ms | 0.015 ms | 0.071 ms | — | 0.021 ms | — |
| len=2000 | 5.12 ms | 5.07 ms | 0.085 ms | 1.10 ms | — | 0.094 ms | — |

## NTT convolution (zym explicit; FLINT auto in univar_mul_zp)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| len=1024, p=998244353 | 0.102 ms | 0.100 ms | — | — | — | — | — |
| len=8192, p=998244353 | 0.946 ms | 0.990 ms | — | — | — | — | — |
| len=65536, p=998244353 | 9.50 ms | 9.74 ms | — | — | — | — | — |

## Sparse multivariate multiplication over F_p (200-term exponents)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| terms=1000, vars=3, p=998244353 | 93.78 ms | 101 ms | 54.34 ms | 114 ms | — | — | — |
| terms=4000, vars=3, p=998244353 | 1483 ms | 1883 ms | 1070 ms | — | — | — | — |

## Fateman f*(f+1) over F_p, f=(1+x+y+z+t)^d

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| d=8, p=998244353, in_terms=495 | — | — | — | — | — | 53.85 ms | — |
| d=10, p=998244353, in_terms=1001 | 2.03 ms | 2.11 ms | 1.03 ms | 0.795 ms | — | 176 ms | — |
| d=12, p=998244353, in_terms=1820 | — | — | — | — | — | 491 ms | — |
| d=15, p=998244353, in_terms=3876 | 14.44 ms | 26.40 ms | 14.30 ms | 11.12 ms | — | — | — |
| d=20, p=998244353, in_terms=10626 | 83.86 ms | 198 ms | 108 ms | 699 ms | — | — | — |

## Fateman f*(f+1) over Z, f=(1+x+y+z+t)^d

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| d=8, in_terms=495 | 0.668 ms | 0.682 ms | 0.128 ms | 0.138 ms | 63.96 ms | 2.61 ms | — |
| d=10, in_terms=1001 | 2.12 ms | 2.11 ms | 0.427 ms | 0.457 ms | 445 ms | 4.82 ms | — |
| d=12, in_terms=1820 | 6.41 ms | 6.59 ms | 1.45 ms | 2.09 ms | 2257 ms | 8.11 ms | — |
| d=14, in_terms=3060 | 13.57 ms | 17.70 ms | 3.87 ms | 4.06 ms | — | — | — |

## Multivariate GCD over F_p: gcd(G*P, G*Q)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| vars=3, p=998244353, a_terms=12, b_terms=12, size=small | 0.561 ms | 0.566 ms | 0.025 ms | — | — | 0.890 ms | — |
| vars=3, p=998244353, a_terms=34, b_terms=33, size=medium | 1.21 ms | 1.23 ms | 0.054 ms | 0.031 ms | — | 4.57 ms | — |

## Multivariate GCD over Z: gcd(G*P, G*Q)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| vars=3, a_terms=12, b_terms=12, size=small | 0.784 ms | 0.791 ms | 0.079 ms | — | — | 0.210 ms | — |
| vars=3, a_terms=34, b_terms=33, size=medium | 1.49 ms | 1.50 ms | 0.183 ms | 0.045 ms | — | 0.374 ms | — |

## Exact dense determinant over Z

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| n=8 | 0.017 ms | 0.017 ms | 0.0015 ms | — | 0.052 ms | 1.25 ms | — |
| n=16 | 0.304 ms | 0.310 ms | 0.024 ms | — | 0.586 ms | 11.94 ms | — |
| n=32 | 1.48 ms | 1.48 ms | 0.125 ms | — | 6.36 ms | 103 ms | — |
| n=48 | 5.89 ms | 5.89 ms | 0.452 ms | — | 24.19 ms | 536 ms | — |
| n=64 | 16.87 ms | 17.00 ms | 0.943 ms | — | — | — | — |

## Dense determinant over F_p

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| n=64, p=998244353 | 0.142 ms | 0.143 ms | 0.054 ms | — | — | — | — |
| n=128, p=998244353 | 1.59 ms | 1.60 ms | 0.347 ms | — | — | — | — |
| n=256, p=998244353 | 12.03 ms | 12.19 ms | 2.40 ms | — | — | — | — |
| n=512, p=998244353 | 95.45 ms | 96.15 ms | 18.06 ms | — | — | — | — |

## Exact rational linear solve A x = b

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| n=8, rhs_cols=1 | 0.049 ms | 0.048 ms | 0.0048 ms | — | 0.090 ms | 0.745 ms | — |
| n=16, rhs_cols=1 | 0.882 ms | 0.902 ms | 0.053 ms | — | 1.01 ms | 1.81 ms | — |
| n=32, rhs_cols=1 | 3.61 ms | 3.59 ms | 0.204 ms | — | 13.91 ms | 6.91 ms | — |
| n=64, rhs_cols=1 | 9.17 ms | 9.65 ms | 1.05 ms | — | 229 ms | — | — |

## Squarefree decomposition of 2*(x+y)^2*(y+1)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| vars=2, repeat=2 | 0.223 ms | 0.235 ms | 0.0073 ms | — | — | 2.56 ms | — |

## Sparse symbolic MNA RC ladder (zym only)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 |
|---|---|---|---|---|---|---|---|
| nodes=20 | 7.00 ms | 2.07 ms | — | — | — | — | — |
| nodes=50 | 13.77 ms | 17.99 ms | — | — | — | — | — |
| nodes=100 | 78.35 ms | 128 ms | — | — | — | — | — |
| nodes=200 | 591 ms | 1087 ms | — | — | — | — | — |

## Skipped cases

| lib | case | params | reason |
|---|---|---|---|
| symengine | bigint_gcd | bits=1024 | SymEngine Python bindings do not expose gcd |

