# Cross-library benchmark tables

Libraries: zym, zym-1t, flint, symbolica, symengine, sympy, gmpy2, numpy

## Big-integer multiplication

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| bits=1024 | 0.20 µs | 0.21 µs | 0.19 µs | — | 0.46 µs | 0.96 µs | 0.17 µs | — |
| bits=16384 | 0.018 ms | 0.019 ms | 0.010 ms | — | 0.011 ms | 0.063 ms | 0.0099 ms | — |
| bits=131072 | 0.228 ms | 0.426 ms | 0.183 ms | — | 0.191 ms | 1.81 ms | 0.179 ms | — |

## Big-integer GCD

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| bits=1024 | 0.55 µs | 0.58 µs | 0.59 µs | — | n/a | 0.22 µs | 0.55 µs | — |
| bits=16384 | 0.0033 ms | 0.0034 ms | 0.0029 ms | — | — | 0.0011 ms | 0.0028 ms | — |
| bits=65536 | 0.014 ms | 0.014 ms | 0.010 ms | — | — | 0.0036 ms | 0.010 ms | — |

## Expression construction (flatten/canonicalise a sum)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| terms=256 | 0.018 ms | 0.019 ms | — | — | 0.050 ms | 0.589 ms | — | — |
| terms=2048 | 0.158 ms | 0.168 ms | — | — | 0.404 ms | 4.69 ms | — | — |
| terms=8192 | 0.774 ms | 0.816 ms | — | — | 1.66 ms | 32.30 ms | — | — |

## Expression operation count (cached metadata)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| terms=256 | 0.01 µs | 0.01 µs | — | — | — | 1.55 ms | — | — |
| terms=2048 | 0.01 µs | 0.01 µs | — | — | — | 110 ms | — | — |
| terms=8192 | 0.01 µs | 0.01 µs | — | — | — | 450 ms | — | — |

## Dense univariate multiplication over F_p (p = 998244353)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| len=1024, p=998244353 | 0.034 ms | 0.036 ms | 0.063 ms | — | — | 0.065 ms | — | — |
| len=8192, p=998244353 | 0.319 ms | 0.343 ms | 1.06 ms | — | — | 1.07 ms | — | — |
| len=65536, p=998244353 | 3.59 ms | 3.76 ms | 10.65 ms | — | — | — | — | — |

## Dense univariate multiplication over Z

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| len=100 | 0.0026 ms | 0.0027 ms | 0.0024 ms | 0.0057 ms | — | 0.0041 ms | — | — |
| len=500 | 0.016 ms | 0.017 ms | 0.014 ms | 0.076 ms | — | 0.016 ms | — | — |
| len=2000 | 0.065 ms | 0.067 ms | 0.081 ms | 1.16 ms | — | 0.088 ms | — | — |

## NTT convolution (zym explicit; FLINT auto in univar_mul_zp)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| len=1024, p=998244353 | 0.026 ms | 0.028 ms | — | — | — | — | — | — |
| len=8192, p=998244353 | 0.249 ms | 0.258 ms | — | — | — | — | — | — |
| len=65536, p=998244353 | 2.98 ms | 3.04 ms | — | — | — | — | — | — |

## Sparse multivariate multiplication over F_p (200-term exponents)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| terms=1000, vars=3, p=998244353 | 16.34 ms | 42.08 ms | 50.59 ms | 107 ms | — | — | — | — |
| terms=4000, vars=3, p=998244353 | 199 ms | 440 ms | 984 ms | — | — | — | — | — |

## Fateman f*(f+1) over F_p, f=(1+x+y+z+t)^d

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| d=10, p=998244353, in_terms=1001 | 0.950 ms | 0.851 ms | 0.941 ms | 0.788 ms | — | 160 ms | — | — |
| d=15, p=998244353, in_terms=3876 | 2.70 ms | 10.41 ms | 13.49 ms | 10.66 ms | — | 1840 ms | — | — |
| d=20, p=998244353, in_terms=10626 | 12.39 ms | 73.92 ms | 101 ms | 667 ms | — | 11507 ms | — | — |

## Fateman f*(f+1) over Z, f=(1+x+y+z+t)^d

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| d=8, in_terms=495 | 0.127 ms | 0.205 ms | 0.110 ms | 0.149 ms | 56.63 ms | 0.160 ms | — | — |
| d=10, in_terms=1001 | 0.327 ms | 0.703 ms | 0.406 ms | 0.468 ms | 279 ms | 0.350 ms | — | — |
| d=12, in_terms=1820 | 0.582 ms | 2.04 ms | 1.28 ms | 1.61 ms | 1882 ms | 7.39 ms | — | — |
| d=14, in_terms=3060 | 1.27 ms | 5.33 ms | 3.53 ms | 4.09 ms | — | — | — | — |

## Multivariate GCD over F_p: gcd(G*P, G*Q)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| vars=3, p=998244353, a_terms=12, b_terms=12, size=small | 0.013 ms | 0.012 ms | 0.015 ms | — | — | 0.811 ms | — | — |
| vars=3, p=998244353, a_terms=34, b_terms=33, size=medium | 0.030 ms | 0.028 ms | 0.034 ms | 0.029 ms | — | 2.84 ms | — | — |

## Multivariate GCD over Z: gcd(G*P, G*Q)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| vars=3, a_terms=12, b_terms=12, size=small | 0.0079 ms | 0.0075 ms | 0.073 ms | — | — | 0.181 ms | — | — |
| vars=3, a_terms=34, b_terms=33, size=medium | 0.018 ms | 0.016 ms | 0.159 ms | 0.042 ms | — | 0.353 ms | — | — |

## Exact dense determinant over Z

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| n=8 | 0.0025 ms | 0.0023 ms | 0.0015 ms | — | 0.044 ms | 1.09 ms | — | — |
| n=16 | 0.038 ms | 0.038 ms | 0.024 ms | — | 0.516 ms | 11.24 ms | — | — |
| n=32 | 0.164 ms | 0.431 ms | 0.119 ms | — | 5.38 ms | 94.35 ms | — | — |
| n=48 | 0.408 ms | 1.31 ms | 0.452 ms | — | 21.53 ms | 328 ms | — | — |
| n=64 | 2.31 ms | 2.33 ms | 0.843 ms | — | 57.27 ms | 784 ms | — | — |
| n=96 | 1.63 ms | 10.94 ms | 2.29 ms | — | 217 ms | 3229 ms | — | — |
| n=128 | 6.31 ms | 21.92 ms | 4.87 ms | — | 581 ms | 8052 ms | — | — |

## Dense determinant over F_p

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| n=64, p=998244353 | 0.036 ms | 0.035 ms | 0.051 ms | — | — | — | — | — |
| n=128, p=998244353 | 0.283 ms | 0.260 ms | 0.338 ms | — | — | — | — | — |
| n=256, p=998244353 | 1.95 ms | 1.93 ms | 2.28 ms | — | — | — | — | — |
| n=512, p=998244353 | 12.82 ms | 12.25 ms | 16.63 ms | — | — | — | — | — |
| n=1024, p=998244353 | 91.15 ms | 87.00 ms | 114 ms | — | — | — | — | — |

## Exact rational linear solve A x = b

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| n=8, rhs_cols=1 | 0.0054 ms | 0.0053 ms | 0.0046 ms | — | 0.094 ms | 0.620 ms | — | — |
| n=16, rhs_cols=1 | 0.049 ms | 0.050 ms | 0.050 ms | — | 0.969 ms | 1.68 ms | — | — |
| n=32, rhs_cols=1 | 0.372 ms | 0.387 ms | 0.191 ms | — | 13.33 ms | 6.83 ms | — | — |
| n=64, rhs_cols=1 | 1.65 ms | 1.69 ms | 0.961 ms | — | 197 ms | — | — | — |

## Exact rational multi-RHS solve A X = B

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| n=16, rhs_cols=16 | 0.168 ms | 0.171 ms | 0.344 ms | — | — | 5.35 ms | — | — |
| n=32, rhs_cols=32 | 2.64 ms | 1.44 ms | 3.21 ms | — | — | 31.83 ms | — | — |
| n=64, rhs_cols=64 | 3.27 ms | 16.14 ms | 34.63 ms | — | — | — | — | — |

## Exact reduced row echelon form over Z

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| cols=32, rows=32 | 0.0095 ms | 0.010 ms | 0.0096 ms | — | — | 3.53 ms | — | — |
| cols=48, rows=48 | 0.027 ms | 0.027 ms | 0.025 ms | — | — | — | — | — |
| cols=48, rows=32 | 0.958 ms | 0.970 ms | 0.983 ms | — | — | 9.59 ms | — | — |

## Exact rank over Z

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| cols=48, rows=32 | 0.949 ms | 0.966 ms | 0.909 ms | — | — | 9.57 ms | — | — |
| cols=96, rows=64 | 3.69 ms | 11.46 ms | 19.53 ms | — | — | — | — | — |

## Exact integer inverse A X = den I

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| n=16 | 0.167 ms | 0.158 ms | 0.466 ms | — | 4.90 ms | 2.35 ms | — | — |
| n=32 | 1.82 ms | 2.04 ms | 4.61 ms | — | 79.35 ms | 17.09 ms | — | — |

## Exact integer nullspace basis

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| cols=48, rows=32 | 0.969 ms | 0.969 ms | 1.01 ms | — | — | 12.18 ms | — | — |
| cols=64, rows=32 | 1.92 ms | 2.09 ms | 1.67 ms | — | — | — | — | — |

## Squarefree decomposition of 2*(x+y)^2*(y+1)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| vars=2, repeat=2 | 0.0089 ms | 0.015 ms | 0.0071 ms | — | — | 0.726 ms | — | — |

## Sparse symbolic MNA RC ladder (zym only)

| params | zym | zym-1t | flint | symbolica | symengine | sympy | gmpy2 | numpy |
|---|---|---|---|---|---|---|---|---|
| nodes=20 | 1.66 ms | 1.65 ms | — | — | — | — | — | — |
| nodes=50 | 13.68 ms | 17.94 ms | — | — | — | — | — | — |
| nodes=100 | 68.60 ms | 115 ms | — | — | — | — | — | — |
| nodes=200 | 530 ms | 972 ms | — | — | — | — | — | — |

## Skipped cases

| lib | case | params | reason |
|---|---|---|---|
| flint | solve_poly_higher | p=0, variant=cubic | FLINT has no symbolic root solver (fmpz_poly.roots() only returns integer roots) |
| flint | solve_poly_higher | p=0, variant=quartic_factorable | FLINT has no symbolic root solver (fmpz_poly.roots() only returns integer roots) |
| flint | solve_poly_higher | p=0, variant=quartic_irreducible | FLINT has no symbolic root solver (fmpz_poly.roots() only returns integer roots) |
| flint | solve_inequality | p=0, variant=quad_x2_lt_4 | FLINT has no inequality/set solver |
| flint | solve_inequality | p=0, variant=product | FLINT has no inequality/set solver |
| flint | solve_inequality | p=0, variant=quintic | FLINT has no inequality/set solver |
| flint | rules_factor_expr | p=0, variant=x12_minus_1 | FLINT has no expression-level factor over Expr trees (polynomial factorization is covered by factor_z/factor_mpoly) |
| flint | rules_factor_expr | p=0, variant=xy_squared_diff | FLINT has no expression-level factor over Expr trees (polynomial factorization is covered by factor_z/factor_mpoly) |
| flint | rules_apart | p=0, variant=a1 | FLINT has no partial-fraction / rational-function API |
| flint | rules_apart | p=0, variant=a2 | FLINT has no partial-fraction / rational-function API |
| flint | rules_collect | p=0, variant=three_var_50 | FLINT has no expression collector (mpoly kernels only) |
| flint | rules_together | p=0, variant=four_terms | FLINT has no rational-function rewriting API |
| flint | rules_refine | p=0, variant=pos | FLINT has no assumptions/refine layer |
| flint | rules_refine | p=0, variant=neg_x | FLINT has no assumptions/refine layer |
| flint | rules_refine | p=0, variant=neg_y | FLINT has no assumptions/refine layer |
| gmpy2 | factor_fp | p=998244353, variant=deg20_p998244353 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| gmpy2 | factor_fp | p=998244353, variant=deg40_p998244353 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| gmpy2 | factor_fp | p=65537, variant=deg20_p65537 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| gmpy2 | factor_fp | p=65537, variant=deg40_p65537 | gmpy2 is bignum-only: no polynomial factorisation over GF(p) |
| gmpy2 | factor_z | p=0, variant=cyclotomic_24 | gmpy2 is bignum-only: no polynomial factorisation over Z |
| gmpy2 | factor_z | p=0, variant=non_monic_prod | gmpy2 is bignum-only: no polynomial factorisation over Z |
| gmpy2 | factor_z | p=0, variant=swinnerton_dyer_s3 | gmpy2 is bignum-only: no polynomial factorisation over Z |
| gmpy2 | factor_z | p=0, variant=swinnerton_dyer_s4 | gmpy2 is bignum-only: no polynomial factorisation over Z |
| gmpy2 | factor_mpoly | p=0, variant=bivar_deg6 | gmpy2 is bignum-only: no multivariate polynomial factorisation |
| gmpy2 | factor_mpoly | p=0, variant=trivar_lcc | gmpy2 is bignum-only: no multivariate polynomial factorisation |
| gmpy2 | resultant_z | p=0, variant=univar_deg8 | gmpy2 is bignum-only: no polynomial resultant (an exact Sylvester determinant would be hand-written linear algebra, not a gmpy2 operation) |
| gmpy2 | resultant_z | p=0, variant=bivar_deg5 | gmpy2 is bignum-only: no polynomial resultant (an exact Sylvester determinant would be hand-written linear algebra, not a gmpy2 operation) |
| gmpy2 | discriminant_z | p=0, variant=deg6 | gmpy2 is bignum-only: no polynomial discriminant |
| gmpy2 | discriminant_z | p=0, variant=deg8 | gmpy2 is bignum-only: no polynomial discriminant |
| gmpy2 | isolate_real_roots | p=0, variant=wilkinson_8 | gmpy2 is bignum-only: no real-root isolation |
| gmpy2 | isolate_real_roots | p=0, variant=quintic | gmpy2 is bignum-only: no real-root isolation |
| gmpy2 | isolate_real_roots | p=0, variant=deg12_mixed | gmpy2 is bignum-only: no real-root isolation |
| gmpy2 | numerical_roots | p=0, variant=deg10 | gmpy2 is bignum-only: no numerical root finder |
| gmpy2 | numerical_roots | p=0, variant=deg20 | gmpy2 is bignum-only: no numerical root finder |
| gmpy2 | solve_poly_higher | p=0, variant=cubic | gmpy2 is bignum-only: no symbolic root solver |
| gmpy2 | solve_poly_higher | p=0, variant=quartic_factorable | gmpy2 is bignum-only: no symbolic root solver |
| gmpy2 | solve_poly_higher | p=0, variant=quartic_irreducible | gmpy2 is bignum-only: no symbolic root solver |
| gmpy2 | solve_inequality | p=0, variant=quad_x2_lt_4 | gmpy2 is bignum-only: no inequality solver |
| gmpy2 | solve_inequality | p=0, variant=product | gmpy2 is bignum-only: no inequality solver |
| gmpy2 | solve_inequality | p=0, variant=quintic | gmpy2 is bignum-only: no inequality solver |
| gmpy2 | rules_factor_expr | p=0, variant=x12_minus_1 | gmpy2 is bignum-only: no expression factor() |
| gmpy2 | rules_factor_expr | p=0, variant=xy_squared_diff | gmpy2 is bignum-only: no expression factor() |
| gmpy2 | rules_apart | p=0, variant=a1 | gmpy2 is bignum-only: no partial fractions |
| gmpy2 | rules_apart | p=0, variant=a2 | gmpy2 is bignum-only: no partial fractions |
| gmpy2 | rules_collect | p=0, variant=three_var_50 | gmpy2 is bignum-only: no expression collector |
| gmpy2 | rules_together | p=0, variant=four_terms | gmpy2 is bignum-only: no rational-function rewriting |
| gmpy2 | rules_refine | p=0, variant=pos | gmpy2 is bignum-only: no assumptions/refine layer |
| gmpy2 | rules_refine | p=0, variant=neg_x | gmpy2 is bignum-only: no assumptions/refine layer |
| gmpy2 | rules_refine | p=0, variant=neg_y | gmpy2 is bignum-only: no assumptions/refine layer |
| numpy | factor_fp | p=998244353, variant=deg20_p998244353 | NumPy has no exact polynomial factorisation over GF(p) |
| numpy | factor_fp | p=998244353, variant=deg40_p998244353 | NumPy has no exact polynomial factorisation over GF(p) |
| numpy | factor_fp | p=65537, variant=deg20_p65537 | NumPy has no exact polynomial factorisation over GF(p) |
| numpy | factor_fp | p=65537, variant=deg40_p65537 | NumPy has no exact polynomial factorisation over GF(p) |
| numpy | factor_z | p=0, variant=cyclotomic_24 | NumPy has no exact polynomial factorisation over Z |
| numpy | factor_z | p=0, variant=non_monic_prod | NumPy has no exact polynomial factorisation over Z |
| numpy | factor_z | p=0, variant=swinnerton_dyer_s3 | NumPy has no exact polynomial factorisation over Z |
| numpy | factor_z | p=0, variant=swinnerton_dyer_s4 | NumPy has no exact polynomial factorisation over Z |
| numpy | factor_mpoly | p=0, variant=bivar_deg6 | NumPy has no exact multivariate polynomial factorisation |
| numpy | factor_mpoly | p=0, variant=trivar_lcc | NumPy has no exact multivariate polynomial factorisation |
| numpy | resultant_z | p=0, variant=univar_deg8 | NumPy has no exact polynomial resultant (floating-point linear algebra cannot produce the exact integer checksum) |
| numpy | resultant_z | p=0, variant=bivar_deg5 | NumPy has no exact polynomial resultant (floating-point linear algebra cannot produce the exact integer checksum) |
| numpy | discriminant_z | p=0, variant=deg6 | NumPy has no exact polynomial discriminant |
| numpy | discriminant_z | p=0, variant=deg8 | NumPy has no exact polynomial discriminant |
| numpy | isolate_real_roots | p=0, variant=wilkinson_8 | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| numpy | isolate_real_roots | p=0, variant=quintic | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| numpy | isolate_real_roots | p=0, variant=deg12_mixed | NumPy has no isolating real-root API (np.roots returns approximate complex roots without intervals) |
| numpy | solve_poly_higher | p=0, variant=cubic | NumPy has no symbolic solver (np.roots is numeric only) |
| numpy | solve_poly_higher | p=0, variant=quartic_factorable | NumPy has no symbolic solver (np.roots is numeric only) |
| numpy | solve_poly_higher | p=0, variant=quartic_irreducible | NumPy has no symbolic solver (np.roots is numeric only) |
| numpy | solve_inequality | p=0, variant=quad_x2_lt_4 | NumPy has no inequality/set solver |
| numpy | solve_inequality | p=0, variant=product | NumPy has no inequality/set solver |
| numpy | solve_inequality | p=0, variant=quintic | NumPy has no inequality/set solver |
| numpy | rules_factor_expr | p=0, variant=x12_minus_1 | NumPy has no expression factor() |
| numpy | rules_factor_expr | p=0, variant=xy_squared_diff | NumPy has no expression factor() |
| numpy | rules_apart | p=0, variant=a1 | NumPy has no partial-fraction API |
| numpy | rules_apart | p=0, variant=a2 | NumPy has no partial-fraction API |
| numpy | rules_collect | p=0, variant=three_var_50 | NumPy has no expression collector |
| numpy | rules_together | p=0, variant=four_terms | NumPy has no rational-function rewriting API |
| numpy | rules_refine | p=0, variant=pos | NumPy has no assumptions/refine layer |
| numpy | rules_refine | p=0, variant=neg_x | NumPy has no assumptions/refine layer |
| numpy | rules_refine | p=0, variant=neg_y | NumPy has no assumptions/refine layer |
| symengine | bigint_gcd | bits=1024 | SymEngine Python bindings do not expose gcd |
| symengine | factor_fp | p=998244353, variant=deg20_p998244353 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| symengine | factor_fp | p=998244353, variant=deg40_p998244353 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| symengine | factor_fp | p=65537, variant=deg20_p65537 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| symengine | factor_fp | p=65537, variant=deg40_p65537 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over GF(p) |
| symengine | factor_z | p=0, variant=cyclotomic_24 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| symengine | factor_z | p=0, variant=non_monic_prod | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| symengine | factor_z | p=0, variant=swinnerton_dyer_s3 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| symengine | factor_z | p=0, variant=swinnerton_dyer_s4 | SymEngine 0.15.0 Python bindings expose no polynomial factorisation over Z |
| symengine | factor_mpoly | p=0, variant=bivar_deg6 | SymEngine 0.15.0 Python bindings expose no multivariate polynomial factorisation |
| symengine | factor_mpoly | p=0, variant=trivar_lcc | SymEngine 0.15.0 Python bindings expose no multivariate polynomial factorisation |
| symengine | resultant_z | p=0, variant=univar_deg8 | SymEngine 0.15.0 Python bindings expose no resultant |
| symengine | resultant_z | p=0, variant=bivar_deg5 | SymEngine 0.15.0 Python bindings expose no resultant |
| symengine | discriminant_z | p=0, variant=deg6 | SymEngine 0.15.0 Python bindings expose no polynomial discriminant |
| symengine | discriminant_z | p=0, variant=deg8 | SymEngine 0.15.0 Python bindings expose no polynomial discriminant |
| symengine | isolate_real_roots | p=0, variant=wilkinson_8 | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| symengine | isolate_real_roots | p=0, variant=quintic | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| symengine | isolate_real_roots | p=0, variant=deg12_mixed | SymEngine 0.15.0 Python bindings expose no real-root isolation |
| symengine | numerical_roots | p=0, variant=deg10 | SymEngine 0.15.0 Python bindings expose no numerical root finder |
| symengine | numerical_roots | p=0, variant=deg20 | SymEngine 0.15.0 Python bindings expose no numerical root finder |
| symengine | solve_inequality | p=0, variant=quad_x2_lt_4 | SymEngine 0.15.0 Python bindings expose no inequality solver |
| symengine | solve_inequality | p=0, variant=product | SymEngine 0.15.0 Python bindings expose no inequality solver |
| symengine | solve_inequality | p=0, variant=quintic | SymEngine 0.15.0 Python bindings expose no inequality solver |
| symengine | rules_factor_expr | p=0, variant=x12_minus_1 | SymEngine 0.15.0 Python bindings expose no expression factor() |
| symengine | rules_factor_expr | p=0, variant=xy_squared_diff | SymEngine 0.15.0 Python bindings expose no expression factor() |
| symengine | rules_apart | p=0, variant=a1 | SymEngine 0.15.0 Python bindings expose no apart() |
| symengine | rules_apart | p=0, variant=a2 | SymEngine 0.15.0 Python bindings expose no apart() |
| symengine | rules_collect | p=0, variant=three_var_50 | SymEngine 0.15.0 Python bindings expose no collect() |
| symengine | rules_together | p=0, variant=four_terms | SymEngine 0.15.0 Python bindings expose no together() |
| symengine | rules_refine | p=0, variant=pos | SymEngine 0.15.0 Python bindings expose no assumptions/refine layer |
| symengine | rules_refine | p=0, variant=neg_x | SymEngine 0.15.0 Python bindings expose no assumptions/refine layer |
| symengine | rules_refine | p=0, variant=neg_y | SymEngine 0.15.0 Python bindings expose no assumptions/refine layer |
| symengine | trig_morrie | func=fu | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | trig_morrie | func=trigsimp | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | trig_nested | func=fu | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | trig_nested | func=trigsimp | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | trig_nested | func=simplify | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | trig_identities_batch | n=10, func=fu | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | trig_identities_batch | n=10, func=trigsimp | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | simplify_nontrig_fastskip | terms=500, func=fu | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | simplify_nontrig_fastskip | terms=500, func=trigsimp | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | rules_cancel | vars=3, deg=6 | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | ac_replace_sum | terms=1000, hits=500, rule=pair | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | ac_replace_sum | terms=1000, hits=0, rule=pair | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | ac_replace_sum | terms=1000, hits=1000, rule=pow | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | ac_replace_sum | terms=1000, hits=0, rule=pow | SymEngine Python wheel exposes no fu/trigsimp/simplify/cancel/pattern matching |
| symengine | jit_eval_medium | phase=compile, tier=cpu | SymEngine Python wheel has no Lambdify; LLVM backend not exposed |
| symengine | jit_eval_large_dag | n_pts=65536, phase=eval, tier=cpu | SymEngine wheel has no compiled evaluator; 65k subs/evalf is out of budget |
| symengine | jit_eval_large_dag | n_pts=65536, phase=eval, tier=gpu-f32 | SymEngine wheel has no compiled evaluator; 65k subs/evalf is out of budget |
| symengine | jit_bode_50stage | n_freq=100000, phase=sweep | SymEngine wheel has no complex batch evaluator |
| symengine | solve_univar | eq=quad | SymEngine Python wheel exposes no univariate solve |
| symengine | solve_univar | eq=factored5 | SymEngine Python wheel exposes no univariate solve |
| symengine | solve_univar | eq=exp_log | SymEngine Python wheel exposes no univariate solve |
| symbolica | trig_morrie | func=fu | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | trig_morrie | func=trigsimp | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | trig_nested | func=fu | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | trig_nested | func=trigsimp | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | trig_nested | func=simplify | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | trig_identities_batch | n=10, func=fu | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | trig_identities_batch | n=10, func=trigsimp | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | simplify_nontrig_fastskip | terms=500, func=fu | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | simplify_nontrig_fastskip | terms=500, func=trigsimp | Symbolica has no Fu/trigsimp/simplify front end |
| symbolica | jit_bode_50stage | n_freq=100000, phase=sweep | Symbolica path does not expose an MNA transfer function or complex batch evaluator |
| symbolica | solve_univar | eq=exp_log | Symbolica Atom::solve returns no branches for transcendental isolation |
| symbolica | solve_inequality | p=0, variant=quad_x2_lt_4 | Symbolica 3.0.2 has no inequality solver API (AtomCore::solve handles equations only) |
| symbolica | solve_inequality | p=0, variant=product | Symbolica 3.0.2 has no inequality solver API (AtomCore::solve handles equations only) |
| symbolica | solve_inequality | p=0, variant=quintic | Symbolica 3.0.2 has no inequality solver API (AtomCore::solve handles equations only) |
| symbolica | rules_refine | p=0, variant=pos | Symbolica 3.0.2 exposes no assumption-aware refine API (no AtomCore::refine with POSITIVE/NEGATIVE/REAL assumptions) |
| symbolica | rules_refine | p=0, variant=neg_x | Symbolica 3.0.2 exposes no assumption-aware refine API (no AtomCore::refine with POSITIVE/NEGATIVE/REAL assumptions) |
| symbolica | rules_refine | p=0, variant=neg_y | Symbolica 3.0.2 exposes no assumption-aware refine API (no AtomCore::refine with POSITIVE/NEGATIVE/REAL assumptions) |

