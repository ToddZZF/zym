#!/usr/bin/env python3
"""Cross-library benchmark runner for the reference CAS libraries.

Emits one JSON object per line with the same schema as
``cargo run --release --example cross_bench`` so the two streams can be merged
by ``report.py``.

Usage:
    python3 run_python.py --lib sympy [--only fateman] [--reps-scale 0.5]
    python3 run_python.py --lib sympy --only-case factor_z,isolate_real_roots
    python3 run_python.py --lib all
"""

import argparse
import json
import math
import os
import statistics
import sys
import time

import sympy as sp
from fractions import Fraction
from typing import Any, Callable

P = 998_244_353
M64 = (1 << 64) - 1

# Exact case-name filter set by --only-case; consulted by enabled().
P5_ONLY_CASE: set[str] | None = None


# ----------------------------------------------------------------------
# Deterministic data (identical to examples/cross_bench.rs)
# ----------------------------------------------------------------------

def big_int(bits: int, seed: int) -> int:
    words = (bits + 63) // 64
    v = 0
    for i in range(words):
        w = ((seed * (i + 1) + 0x9E3779B97F4A7C15) & M64) | 1
        v = (v << 64) | w
    return v


class Lcg:
    def __init__(self, seed: int):
        self.state = seed & M64

    def next(self) -> int:
        self.state = (self.state * 6364136223846793005 + 1442695040888963407) & M64
        return self.state


def dense_matrix(n: int, seed: int, dominant: bool):
    rng = Lcg(seed)
    vals = []
    for i in range(n):
        for _ in range(n):
            vals.append((rng.next() >> 33) % 101 - 50)
        if dominant:
            vals[i * n + i] = 10000 + i
    return vals


def nmod_matrix(n: int, seed: int):
    rng = Lcg(seed)
    return [(rng.next() % (P - 1)) + 1 for _ in range(n * n)]


def rhs(n: int, seed: int):
    rng = Lcg(seed)
    return [((rng.next() >> 34) % 37) - 18 for _ in range(n)]


def matrix_rect(rows: int, cols: int, seed: int, dominant: bool):
    rng = Lcg(seed)
    vals = []
    for i in range(rows):
        for _ in range(cols):
            vals.append((rng.next() >> 33) % 101 - 50)
        if dominant and i < cols:
            vals[i * cols + i] = 10000 + i
    return vals


def rhs_matrix(rows: int, cols: int, seed: int):
    rng = Lcg(seed)
    return [((rng.next() >> 34) % 37) - 18 for _ in range(rows * cols)]


def poly_coeffs(length: int, seed: int):
    rng = Lcg(seed)
    return [(rng.next() % (P - 1)) + 1 for _ in range(length)]


def fateman_base(vars_):
    return 1 + sum(vars_)


def sparse_terms(n: int, seed: int, max_exp: int = 200):
    rng = Lcg(seed)
    out = []
    for _ in range(n):
        e = (rng.next() % (max_exp + 1),
             rng.next() % (max_exp + 1),
             rng.next() % (max_exp + 1))
        c = (rng.next() % (P - 3)) + 2
        out.append((e, c))
    return out


G_SMALL = [((1, 0, 0), 1), ((0, 1, 0), 1), ((0, 0, 1), 1), ((0, 0, 0), 1)]
P_SMALL = [((2, 1, 0), 1), ((0, 1, 2), 1), ((0, 0, 0), 3)]
Q_SMALL = [((1, 1, 1), 1), ((0, 0, 2), 1), ((0, 0, 0), 5)]

G_MEDIUM = [
    ((2, 1, 0), 1), ((0, 2, 1), 1), ((1, 0, 2), 1), ((1, 1, 1), 1),
    ((1, 0, 0), 1), ((0, 1, 0), 1), ((0, 0, 1), 1), ((0, 0, 0), 1),
]
P_MEDIUM = [
    ((2, 0, 1), 1), ((1, 2, 0), 1), ((0, 0, 2), 1), ((1, 1, 0), 1),
    ((0, 0, 0), 3),
]
Q_MEDIUM = [
    ((1, 2, 0), 1), ((0, 1, 2), 1), ((1, 0, 1), 1), ((0, 1, 0), 1),
    ((0, 0, 0), 5),
]


# ----------------------------------------------------------------------
# Phase 5A/5B fixtures (catalog C1-C14, Phase-5 catalog)
#
# Coefficient lists are ascending (c0 + c1*x + ...). Nothing here is
# generated; every fixture is copied from the catalog verbatim.
# ----------------------------------------------------------------------

P5_P = 998_244_353

# C1 factor_fp -- irreducible factorization over F_p
P5_FACTOR_FP = [
    ("deg20_p998244353", 998_244_353, [
        249964945, 668811272, 635716658, 300684202, 852387096, 23165217,
        985920411, 288240712, 135891660, 550722938, 811684686, 700310243,
        660492823, 914903503, 827348088, 258127141, 800162840, 287824407,
        931622020, 809351723, 1]),
    ("deg40_p998244353", 998_244_353, [
        534099514, 769667083, 266553322, 162798068, 938666405, 829591444,
        923542682, 43684076, 326733940, 490887197, 169525620, 108754817,
        957355555, 388022525, 437521037, 747266647, 145046641, 116097140,
        416615662, 601499422, 890324958, 252892918, 89069592, 728480576,
        536678695, 845966686, 550501891, 986753506, 237419715, 892484050,
        228353367, 333297162, 123115287, 434984486, 194409225, 498941584,
        703209758, 862658768, 452093202, 269939587, 1]),
    ("deg20_p65537", 65537, [
        65203, 38826, 5422, 50803, 61034, 17028, 44114, 29139, 50551, 52165,
        44727, 44220, 24446, 29794, 21211, 63522, 53976, 31795, 37488, 47497,
        1]),
    ("deg40_p65537", 65537, [
        15145, 15520, 15816, 43689, 35188, 40931, 51322, 25928, 52809, 17659,
        23392, 34430, 64730, 50576, 57014, 4360, 20948, 18740, 53241, 23084,
        21623, 39428, 5879, 19768, 10160, 17356, 47466, 31386, 28820, 13784,
        33306, 18790, 4378, 22880, 63176, 35259, 21443, 33446, 62969, 4204,
        1]),
]

# C2 factor_z -- irreducible factorization over Z[x]
P5_FACTOR_Z = [
    ("cyclotomic_24", [-1] + [0] * 23 + [1]),
    ("non_monic_prod", [-60, 284, -255, -368, 459, -102, 36, 216]),
    ("swinnerton_dyer_s3", [576, 0, -960, 0, 352, 0, -40, 0, 1]),
    ("swinnerton_dyer_s4", [
        46225, 0, -5596840, 0, 13950764, 0, -7453176, 0, 1513334, 0,
        -141912, 0, 6476, 0, -136, 0, 1]),
]

# C4 resultant_z (univariate pair, eliminate x)
P5_RESULTANT_F = [3, -5, 2, 4, -7, 1, -3, 2, 1]
P5_RESULTANT_G = [-7, 2, -3, 6, 1, -2, 4, -1, 3]

# C5 discriminant_z
P5_DISCRIMINANT_Z = [
    ("deg6", [-3, 1, 4, 0, -5, 0, 1]),
    ("deg8", [7, 1, -1, 0, 2, 0, -3, 0, 1]),
]

# C6 isolate_real_roots
P5_ISOLATE = [
    ("wilkinson_8",
     [40320, -109584, 118124, -67284, 22449, -4536, 546, -36, 1]),
    ("quintic", [-1, -1, 0, 0, 0, 1]),
    ("deg12_mixed",
     [600, -110, 435, -743, -41, -452, 156, 166, 16, -14, -15, 1, 1]),
]

# C7 numerical_roots
P5_NUMERICAL_ROOTS = [
    ("deg10", [31, -29, 23, -19, 17, -13, 11, -7, 5, -3, 1]),
    ("deg20", [-14400, 0, 0, 0, 21076, 0, 0, 0, -7645, 0, 0, 0, 1023, 0,
               0, 0, -55, 0, 0, 0, 1]),
]

# Variant lists used for honest skip records on legs that cannot
# express a case. Same params objects as the implementing legs.
P5_SOLVE_VARIANTS = ("cubic", "quartic_factorable", "quartic_irreducible")
P5_INEQUALITY_VARIANTS = ("quad_x2_lt_4", "product", "quintic")
P5_FACTOR_EXPR_VARIANTS = ("x12_minus_1", "xy_squared_diff")
P5_APART_VARIANTS = ("a1", "a2")
P5_COLLECT_VARIANTS = ("three_var_50",)
P5_TOGETHER_VARIANTS = ("four_terms",)
P5_REFINE_VARIANTS = ("pos", "neg_x", "neg_y")
P5_FACTOR_MPOLY_VARIANTS = ("bivar_deg6", "trivar_lcc")
P5_RESULTANT_VARIANTS = ("univar_deg8", "bivar_deg5")


# ----------------------------------------------------------------------
# Phase 5D.1 fixtures and canonical signatures
# ----------------------------------------------------------------------

P51_VARIANTS = {
    # katsura5_fp is in the matrix because zym's F4 solves it in 3.4 ms
    # (basis_len=22), far inside the 5 s gate.
    "groebner_fp": ["katsura4_fp", "cyclic4_fp", "katsura5_fp"],
    "groebner_q": ["katsura3_q", "cyclic4_q", "katsura4_q"],
    "sym_matrix": ["det_4x4", "solve_4x4", "charpoly_4x4"],
    "int_forms": ["hnf_8x8", "snf_6x6", "lll_10x10"],
}



def p51_katsura_q(n: int):
    nv = n + 1
    out = []
    terms = [(tuple([0] * nv), -1)]
    for i in range(nv):
        ex = [0] * nv
        ex[i] = 1
        terms.append((tuple(ex), 1 if i == 0 else 2))
    out.append(terms)
    for i in range(n):
        acc = {}
        for j in range(-n, n + 1):
            a = abs(j)
            b = abs(i - j)
            if a > n or b > n:
                continue
            ex = [0] * nv
            ex[a] += 1
            ex[b] += 1
            acc[tuple(ex)] = acc.get(tuple(ex), 0) + 1
        ex = [0] * nv
        ex[i] = 1
        acc[tuple(ex)] = acc.get(tuple(ex), 0) - 1
        out.append(list(acc.items()))
    return out


def p51_cyclic_q(n: int):
    out = []
    for d in range(1, n + 1):
        terms = []
        for start in range(n):
            ex = [0] * n
            for k in range(d):
                ex[(start + k) % n] = 1
            terms.append((tuple(ex), 1))
        if d == n:
            terms = [(tuple([1] * n), 1), (tuple([0] * n), -1)]
        out.append(terms)
    return out


def p51_mono(exp) -> str:
    return ",".join(str(int(x)) for x in exp)


def p51_coeff(c) -> str:
    r = sp.Rational(c)
    return str(r.p) if r.q == 1 else f"{r.p}/{r.q}"


def p51_grevlex_key(exp):
    return (sum(exp), tuple(-int(e) for e in reversed(exp)))


def p51_poly_sig(terms, modulus: int | None = None) -> str:
    items = []
    for exp, c in terms:
        if modulus is None:
            r = sp.Rational(c)
            if r == 0:
                continue
            cs = p51_coeff(r)
        else:
            v = int(c) % modulus
            if v == 0:
                continue
            cs = str(v)
        items.append((tuple(int(x) for x in exp), cs))
    items.sort(key=lambda kv: kv[0])
    return "+".join(f"{c}@{p51_mono(e)}" for e, c in items)


def p51_basis_sig(basis, modulus: int | None = None) -> str:
    rows = []
    for p in basis:
        terms = [(e, c) for e, c in zip(p.monoms(), p.coeffs())
                 if (sp.Rational(c) != 0 if modulus is None else int(c) % modulus != 0)]
        lm_exp = max((tuple(int(x) for x in e) for e, _ in terms),
                     key=p51_grevlex_key)
        lc = next(sp.Rational(c) for e, c in terms
                  if tuple(int(x) for x in e) == lm_exp)
        norm = [(e, sp.Rational(c) / lc) for e, c in terms]
        rows.append((lm_exp, p51_poly_sig(norm, modulus)))
    rows.sort(key=lambda r: r[0])
    return "|".join(sig for _, sig in rows)


def p51_rational_sig(expr, vars_) -> str:
    expr = sp.cancel(sp.together(expr))
    num, den = sp.fraction(expr)
    if num == 0:
        pnum = sp.Poly(0, *vars_)
        pden = sp.Poly(1, *vars_)
    else:
        pnum = sp.Poly(num, *vars_)
        pden = sp.Poly(den, *vars_)
        lc = pden.LC()
        pnum = sp.Poly(sp.expand(num / lc), *vars_)
        pden = sp.Poly(sp.expand(den / lc), *vars_)
    def sig(poly):
        items = []
        for mon, c in zip(poly.monoms(), poly.coeffs()):
            items.append((tuple(int(x) for x in mon), p51_coeff(c)))
        items.sort(key=lambda kv: kv[0])
        return "+".join(f"{c}@{p51_mono(e)}" for e, c in items) or "0"
    return f"{sig(pnum)}/{sig(pden)}"


def p51_row_hnf(a):
    m = len(a)
    n = len(a[0]) if m else 0
    h = [row[:] for row in a]
    u = [[1 if i == j else 0 for j in range(m)] for i in range(m)]
    row = 0
    for col in range(n):
        if row >= m:
            break
        pivot_row = None
        for i in range(row, m):
            if h[i][col] != 0:
                pivot_row = i
                break
        if pivot_row is None:
            continue
        h[row], h[pivot_row] = h[pivot_row], h[row]
        u[row], u[pivot_row] = u[pivot_row], u[row]
        while True:
            if h[row][col] < 0:
                h[row] = [-v for v in h[row]]
                u[row] = [-v for v in u[row]]
            pivot = h[row][col]
            restart = False
            for i in range(row + 1, m):
                v = h[i][col]
                if v == 0:
                    continue
                q, r = divmod(v, pivot)
                h[i] = [x - q * y for x, y in zip(h[i], h[row])]
                u[i] = [x - q * y for x, y in zip(u[i], u[row])]
                if r != 0:
                    h[row], h[i] = h[i], h[row]
                    u[row], u[i] = u[i], u[row]
                    restart = True
                    break
            if restart:
                continue
            if h[row][col] < 0:
                h[row] = [-v for v in h[row]]
                u[row] = [-v for v in u[row]]
            pivot = h[row][col]
            for i in range(row):
                v = h[i][col]
                if v == 0:
                    continue
                q, _ = divmod(v, pivot)
                h[i] = [x - q * y for x, y in zip(h[i], h[row])]
                u[i] = [x - q * y for x, y in zip(u[i], u[row])]
            break
        row += 1
    return h, u


def p51_matrix_sig(h) -> str:
    return ";".join(",".join(str(int(v)) for v in row) for row in h)


def p51_lll_invariants(b, bprime):
    n = b.shape[0]
    inv = b.inv()
    u = bprime * inv
    detu = abs(int(u.det()))
    detb = abs(int(bprime.det()))
    # Exact Gram–Schmidt.
    bs = []
    mu = [[sp.Rational(0)] * n for _ in range(n)]
    norms = [sp.Rational(0)] * n
    for i in range(n):
        star = [sp.Rational(int(v)) for v in bprime.row(i)]
        for j in range(i):
            m = sum(star[k] * bs[j][k] for k in range(n)) / norms[j]
            mu[i][j] = m
            star = [star[k] - m * bs[j][k] for k in range(n)]
        norms[i] = sum(x * x for x in star)
        bs.append(star)
    size_ok = all(abs(mu[i][j]) <= sp.Rational(1, 2)
                  for i in range(n) for j in range(i))
    delta = sp.Rational(3, 4)
    lovasz_ok = all(norms[k] >= (delta - mu[k][k - 1] ** 2) * norms[k - 1]
                    for k in range(1, n))
    return {
        "detu": detu,
        "detb": detb,
        "size": 1 if size_ok else 0,
        "lovasz": 1 if lovasz_ok else 0,
        "rank": n,
    }


def p51_skip_all(lib: str, args, reason: str) -> None:
    params = {
        "groebner_fp": [{"variant": v, "p": P} for v in P51_VARIANTS["groebner_fp"]],
        "groebner_q": [{"variant": v} for v in P51_VARIANTS["groebner_q"]],
        "sym_matrix": [{"variant": v} for v in P51_VARIANTS["sym_matrix"]],
        "int_forms": [{"variant": v} for v in P51_VARIANTS["int_forms"]],
    }
    for case, plist in params.items():
        if not enabled(args.only, case):
            continue
        for p in plist:
            emit_skip(lib, case, p, reason)


def p51_skip_one(lib: str, args, case: str, variants, reason: str) -> None:
    """One skip per variant, with exactly the implementing legs' params."""
    if not enabled(args.only, case):
        return
    for variant in variants:
        params = {"variant": variant}
        if case == "groebner_fp":
            params["p"] = P
        emit_skip(lib, case, params, reason)


# ----------------------------------------------------------------------
# Phase 5D.2 fixtures: polynomial systems and the simplify_fast corpus
#
# Both contracts are fixed by examples/cross_bench.rs (g_katsura_std_q,
# g_circle_hyperbola_q, solve_poly_system_sig, load_simplify_corpus).
# ----------------------------------------------------------------------

P52_SYSTEM_VARIANTS = ("katsura3", "circle_hyperbola")


def p52_katsura_std_terms(n: int):
    """`katsura(n)` exactly as the solve_poly_system contract states it.

    f0 = u0 + 2*u1 + ... + 2*un - 1 and, for i = 1..=n,
    f_i = sum_{j=-n..n} u_|j| * u_|i-j| - u_i with u_k = 0 for k > n.
    Note the index range starts at 1 (g_katsura_std_q), unlike the older
    `g_katsura_q` fixture used by the groebner_* families.
    """
    nv = n + 1
    out = []
    terms = [(tuple([0] * nv), -1)]
    for i in range(nv):
        ex = [0] * nv
        ex[i] = 1
        terms.append((tuple(ex), 1 if i == 0 else 2))
    out.append(terms)
    for i in range(1, n + 1):
        acc = {}
        for j in range(-n, n + 1):
            a = abs(j)
            b = abs(i - j)
            if a > n or b > n:
                continue
            ex = [0] * nv
            ex[a] += 1
            ex[b] += 1
            acc[tuple(ex)] = acc.get(tuple(ex), 0) + 1
        ex = [0] * nv
        ex[i] = 1
        acc[tuple(ex)] = acc.get(tuple(ex), 0) - 1
        out.append(list(acc.items()))
    return out


P52_CIRCLE_HYPERBOLA = [
    [((2, 0), 1), ((0, 2), 1), ((0, 0), -1)],
    [((1, 1), 1), ((0, 0), -1)],
]


def p52_terms_expr(sp, terms, syms):
    return sp.expand(sum(c * sp.prod([syms[i] ** e[i] for i in range(len(e))])
                         for e, c in terms))


def p52_sig15(v: float) -> str:
    """15 significant digits in zym's `{:.14e}` form (0 stays exact)."""
    if v == 0.0:
        return "0"
    mant, exp = ("%.14e" % v).split("e")
    sign = "-" if exp.startswith("-") else ""
    return f"{mant}e{sign}{exp.lstrip('+-').lstrip('0') or '0'}"


def p52_relative_residual(terms, coords) -> float:
    """|sum a_i x^e| / sum |a_i x^e| in double, as in cross_bench.rs."""
    total = 0.0
    scale = 0.0
    for exp, c in terms:
        term = float(c)
        for j, e in enumerate(exp):
            for _ in range(int(e)):
                term *= coords[j]
        total += term
        scale += abs(term)
    return 0.0 if scale == 0.0 else abs(total) / scale


def p52_solution_checksum(raw, polys) -> str:
    """Vet, sort and print solutions exactly like solve_poly_system_sig.

    `raw` is a list of solutions, each a list of complex coordinates (one
    per variable, in contract variable order); `polys` are the contract's
    term lists, used for the residual gate.
    """
    nv = len(polys[0][0][0])
    points = []
    for sol in raw:
        if len(sol) != nv:
            raise ValueError(f"solution has {len(sol)} coordinates, want {nv}")
        coords = []
        real = True
        for z in sol:
            re, im = float(z.real), float(z.imag)
            if not math.isfinite(re) or not math.isfinite(im):
                raise ValueError("non-finite solution coordinate")
            if abs(im) > 1e-9 * (1.0 + abs(re)):
                real = False
                break
            coords.append(re)
        if not real:
            continue
        residual = max(p52_relative_residual(p, coords) for p in polys)
        if not residual <= 1e-6:
            continue
        points.append(coords)
    points.sort()
    distinct = []
    for p in points:
        if distinct and all(abs(a - b) <= 1e-9 * (1.0 + max(abs(a), abs(b)))
                            for a, b in zip(distinct[-1], p)):
            continue
        distinct.append(p)
    parts = [f"n_real={len(distinct)}"]
    index = 0
    for p in distinct:
        for v in p:
            parts.append(f"r{index}={p52_sig15(v)}")
            index += 1
    return ";".join(parts)


def p52_skip_systems(lib: str, args, reason: str) -> None:
    """One skip per solve_poly_system variant, with the measured params."""
    if not enabled(args.only, "solve_poly_system"):
        return
    for variant in P52_SYSTEM_VARIANTS:
        emit_skip(lib, "solve_poly_system", {"variant": variant}, reason)


P52_CORPUS_REL = "benchmarks/compare/harnesses/corpus/simplify_10k.txt"
P52_CORPUS_PARAMS = {"variant": "splitmix64_d6"}
P52_FNV_OFFSET = 0xCBF2_9CE4_8422_2325
P52_FNV_PRIME = 0x0000_0100_0000_01B3
P52_FUN_TOKENS = ("sin", "cos", "tan", "exp", "log", "abs", "sinh", "cosh",
                  "tanh", "asin", "atan")


def p52_corpus_path():
    here = os.path.dirname(os.path.abspath(__file__))
    root = os.path.dirname(os.path.dirname(here))
    return os.path.join(root, P52_CORPUS_REL)


def p52_load_corpus():
    """The shared token-per-line corpus, its FNV-1a digest and parsed ASTs."""
    path = p52_corpus_path()
    if not os.path.exists(path):
        raise FileNotFoundError(f"corpus not found: {path}")
    with open(path, "rb") as fh:
        content = fh.read()
    digest = P52_FNV_OFFSET
    for byte in content:
        digest = ((digest ^ byte) * P52_FNV_PRIME) & M64
    text = content.decode("utf-8")
    if not text.endswith("\n") or "\r" in text:
        raise ValueError("corpus must be LF-terminated lines with a trailing "
                         "newline")
    tokens = text.split("\n")[:-1]
    exprs = []
    i = 0
    while i < len(tokens):
        ast, i = p52_parse_prefix(tokens, i)
        exprs.append(ast)
    return tokens, digest, exprs


def p52_parse_prefix(tokens, i):
    tok = tokens[i]
    if tok in ("+", "*", "pow"):
        left, i = p52_parse_prefix(tokens, i + 1)
        right, i = p52_parse_prefix(tokens, i)
        return ({"+": "add", "*": "mul", "pow": "pow"}[tok], left, right), i
    if tok in P52_FUN_TOKENS:
        arg, i = p52_parse_prefix(tokens, i + 1)
        return ("fun", tok, arg), i
    if len(tok) > 1 and tok[0] == "x" and tok[1:].isdigit():
        return ("var", int(tok[1:])), i + 1
    if "/" in tok:
        num, den = tok.split("/", 1)
        return ("rat", int(num), int(den)), i + 1
    return ("int", int(tok)), i + 1


def p52_sympy_build(sp, ast, xs, fnmap):
    kind = ast[0]
    if kind == "var":
        return xs[ast[1]]
    if kind == "int":
        return sp.Integer(ast[1])
    if kind == "rat":
        return sp.Rational(ast[1], ast[2])
    if kind == "add":
        return p52_sympy_build(sp, ast[1], xs, fnmap) \
            + p52_sympy_build(sp, ast[2], xs, fnmap)
    if kind == "mul":
        return p52_sympy_build(sp, ast[1], xs, fnmap) \
            * p52_sympy_build(sp, ast[2], xs, fnmap)
    if kind == "pow":
        return p52_sympy_build(sp, ast[1], xs, fnmap) \
            ** p52_sympy_build(sp, ast[2], xs, fnmap)
    return fnmap[ast[1]](p52_sympy_build(sp, ast[2], xs, fnmap))


def p52_sympy_simplify_checksum(sp, fn) -> str:
    """n/ok/corpus/nodes over the shared corpus.

    `fn` maps a SymPy expression to the library's fast-simplify result; it is
    called once per expression and counts as processed only when it returns.
    """
    _tokens, digest, asts = p52_load_corpus()
    n = len(asts)
    xs = sp.symbols("x0 x1 x2")
    fnmap = {name: getattr(sp, "Abs" if name == "abs" else name)
             for name in P52_FUN_TOKENS}
    ok = 0
    nodes = 0
    for ast in asts:
        try:
            out = fn(p52_sympy_build(sp, ast, xs, fnmap))
            nodes += sp.count_ops(out)
            ok += 1
        except Exception:  # noqa: BLE001 - counted as not processed
            continue
    return f"n={n};ok={ok};corpus={digest:016x};nodes={nodes}"


# ----------------------------------------------------------------------
# Timing / reporting
# ----------------------------------------------------------------------

def emit(lib: str, case: str, params: dict, reps: int, times: list, checksum: Any,
         note: str) -> None:
    rec = {
        "lib": lib,
        "case": case,
        "params": params,
        "reps": reps,
        "min_ms": round(min(times), 6),
        "median_ms": round(statistics.median(times), 6),
        "max_ms": round(max(times), 6),
        "checksum": str(checksum),
        "note": note,
    }
    print(json.dumps(rec, sort_keys=False), flush=True)


def emit_skip(lib: str, case: str, params: dict, reason: str) -> None:
    print(json.dumps({"lib": lib, "case": case, "params": params,
                      "skipped": reason}, sort_keys=False), flush=True)


def measure(lib: str, case: str, params: dict, base_reps: int, scale: float,
            fn: Callable[[], Any], checksum: Callable[[Any], Any], note: str,
            setup: Callable[[], None] | None = None) -> None:
    reps = max(1, round(base_reps * scale))
    try:
        fn()
        times = []
        last = None
        for _ in range(reps):
            if setup is not None:
                setup()
            t0 = time.perf_counter()
            last = fn()
            times.append((time.perf_counter() - t0) * 1000.0)
        emit(lib, case, params, reps, times, checksum(last), note)
    except Exception as exc:  # noqa: BLE001 - report, do not abort the suite
        emit_skip(lib, case, params, f"{type(exc).__name__}: {exc}")


# ----------------------------------------------------------------------
# Phase 5A/5B shared helpers
#
# Checksums are plain "key=value" lists in the catalog's key order; ints
# are exact decimal, floats use %.12g (and %.9f / %.12f where the catalog
# fixes the format for root midpoints / solved roots).
# ----------------------------------------------------------------------

def p5_eval_int(asc: list, t: int) -> int:
    v = 0
    for c in reversed(asc):
        v = v * t + c
    return v


def p5_sig(pairs) -> str:
    return ",".join(f"{d}:{m}" for d, m in sorted(pairs))


def p5_sign(v: int) -> int:
    return (v > 0) - (v < 0)


def p5_fmt(x: float) -> str:
    return "%.12g" % x


def p5_int_list(values) -> str:
    return ",".join(str(int(v)) for v in values)


def p5_skip_params(lib: str, args, case: str, params_list, reason: str) -> None:
    """One honest skip per params object, value for value, so the skip
    records group with the legs that do implement the case."""
    if not enabled(args.only, case):
        return
    for params in params_list:
        emit_skip(lib, case, params, reason)


def p5_skip_case(lib: str, args, case: str, variants, reason: str) -> None:
    p5_skip_params(lib, args, case,
                   [{"variant": variant, "p": 0} for variant in variants],
                   reason)


def p5c_skip_case(lib: str, args, case: str, variants, reason: str) -> None:
    """Skip records use exactly the implementing legs' params (no `p` key)."""
    if not enabled(args.only, case):
        return
    for variant in variants:
        emit_skip(lib, case, {"variant": variant}, reason)


def p5c_skip_all(lib: str, args, reason: str) -> None:
    """Honest API-absence records for all four Phase 5C.1 families."""
    p5c_skip_case(lib, args, "calc_series", P5C_SERIES_VARIANTS, reason)
    p5c_skip_case(lib, args, "calc_limit", P5C_LIMIT_VARIANTS, reason)
    p5c_skip_case(lib, args, "calc_integrate", P5C_INTEGRATE_VARIANTS, reason)
    p5c_skip_case(lib, args, "calc_sum", P5C_SUM_VARIANTS, reason)


# ----------------------------------------------------------------------
# Phase 5C.1 calculus fixtures and checksums
#
# Series checksums are shared with examples/cross_bench.rs and the Symbolica
# leg: exact rational term signature + 12-digit evaluations of the truncated
# polynomial (order term removed) at x = 0.13, -0.21, 0.37.
# ----------------------------------------------------------------------

P5C_SERIES_POINTS = (Fraction(13, 100), Fraction(-21, 100), Fraction(37, 100))
P5C_SERIES_VARIANTS = (
    "exp_sin_12", "tan_16", "inv_sin_laurent_12", "log_cos_12",
    "sqrt_1_plus_sin_10", "symbolic_param_8",
)
P5C_LIMIT_VARIANTS = (
    "sin_over_x", "tan_minus_sin", "euler_e", "gruntz_exp_ratio", "x_log_x",
)
P5C_INTEGRATE_VARIANTS = (
    "rational_x4", "rational_hermite", "ibp_x2_sin", "ibp_exp_cos",
    "def_improper_atan",
)
P5C_SUM_VARIANTS = ("poly_k3", "gosper_telescope", "gosper_k_2k")

P5C_INTEGRATE_POINTS = {
    "rational_x4": (Fraction(2), Fraction(5, 2), Fraction(3), Fraction(4)),
    "rational_hermite": (Fraction(2), Fraction(5, 2), Fraction(3),
                         Fraction(4)),
    "ibp_x2_sin": (Fraction(1, 2), Fraction(13, 10), Fraction(21, 10),
                   Fraction(37, 10)),
    "ibp_exp_cos": (Fraction(1, 5), Fraction(7, 10), Fraction(7, 5),
                    Fraction(23, 10)),
}


def p5c_fmt(x: float) -> str:
    return "%.12g" % x


def p5c_rat_str(c) -> str:
    """Canonical `n` or `n/d` for an exact sympy Rational."""
    return str(c.p) if c.q == 1 else f"{c.p}/{c.q}"


def p5c_series_terms(sp, trunc, x, subs):
    """Ascending `(exponent, coefficient)` list of a truncated series."""
    if subs:
        trunc = trunc.subs(subs)
    trunc = sp.expand(trunc)
    terms = []
    for t in sp.Add.make_args(trunc):
        if t == 0:
            continue
        c, e = t.as_coeff_exponent(x)
        c = sp.Rational(c)
        e = sp.Rational(e)
        if c == 0:
            continue
        terms.append((e, c))
    terms.sort(key=lambda pair: pair[0])
    return terms


def p5c_series_checksum(sp, trunc, x, subs, points, order=None) -> str:
    terms = p5c_series_terms(sp, trunc, x, subs)
    if order is not None:
        # Reference legs may compute one guard term past the requested
        # absolute order; only terms strictly below it are compared.
        terms = [pair for pair in terms if pair[0] < order]
    sig = [f"{p5c_rat_str(e)}:{p5c_rat_str(c)}" for e, c in terms]
    vals = []
    for p in points:
        pr = sp.Rational(p.numerator, p.denominator)
        vals.append(float(sum(c * pr ** e for e, c in terms)))
    lead = sig[0] if sig else "na"
    top = sig[-1] if sig else "na"
    sig_text = ",".join(sig) if sig else "na"
    return (f"n_terms={len(terms)};sig={sig_text};lead={lead};top={top};"
            + ";".join(f"v{i}={p5c_fmt(v)}" for i, v in enumerate(vals)))


def p5c_limit_checksum(sp, res) -> str:
    if res is sp.oo:
        return "v0=oo"
    if res is -sp.oo:
        return "v0=-oo"
    if isinstance(res, sp.Limit) or res.has(sp.oo, -sp.oo, sp.zoo, sp.nan):
        return "v0=inert"
    return "v0=" + p5c_fmt(float(res.evalf(30)))


def p5c_se_series_checksum(se, expr, x, variant: str, order: int) -> str:
    """SymEngine result converted to SymPy for the shared exact checksum."""
    import sympy as sp

    out = sp.sympify(expr)
    subs = None
    if variant == "symbolic_param_8":
        subs = {
            sp.Symbol("a"): sp.Rational(17, 10),
            sp.Symbol("b"): sp.Rational(9, 10),
        }
    return p5c_series_checksum(sp, out, sp.Symbol(str(x)), subs,
                               P5C_SERIES_POINTS, order)


def p5c_integrate_checksum(sp, antiderivative, x, points) -> str:
    vals = []
    for p in points:
        pr = sp.Rational(p.numerator, p.denominator)
        vals.append(float(antiderivative.subs(x, pr).evalf(30)))
    base = vals[0]
    return ";".join(f"v{i}={p5c_fmt(v - base)}" for i, v in enumerate(vals))


def p5c_sum_checksum(sp, closed_form, n) -> str:
    return ";".join(
        f"v{i}={p5c_fmt(float(closed_form.subs(n, k).evalf(30)))}"
        for i, k in enumerate((7, 15, 29))
    )


# --- exact real-root isolation (C6) ------------------------------------
#
# The catalog fixes the checksum as "each isolating interval refined to
# width <= 1e-7 before the midpoint is taken". To keep the reference legs
# byte-identical the refinement here is canonical: exact rational roots
# are reported exactly, every other root is bisected (exact integer
# polynomial arithmetic on Fractions) into its 2^-24 cell, whose width
# 5.96e-8 is <= 1e-7. The cell grid makes the midpoint independent of the
# library's own starting enclosure.

P5_CELL_SCALE = 1 << 24
P5_CELL_WIDTH = Fraction(1, P5_CELL_SCALE)


def p5_eval_rational(asc: list, t: Fraction) -> Fraction:
    v = Fraction(0)
    for c in reversed(asc):
        v = v * t + c
    return v


def p5_exact_rational_root(asc: list, lo: Fraction,
                           hi: Fraction, max_den: int = 64):
    """A rational root of p inside [lo, hi] with denominator <= max_den."""
    for q in range(1, max_den + 1):
        for k in range((lo * q).__floor__(), (hi * q).__ceil__() + 1):
            cand = Fraction(k, q)
            if lo <= cand <= hi and p5_eval_rational(asc, cand) == 0:
                return cand
    return None


def p5_refine_cell(asc: list, lo: Fraction, hi: Fraction) -> Fraction:
    """Bisect a bracketing interval into one 2^-24 cell; return its midpoint."""
    flo = p5_eval_rational(asc, lo)
    fhi = p5_eval_rational(asc, hi)
    if flo == 0:
        return lo
    if fhi == 0:
        return hi
    if (flo > 0) == (fhi > 0):
        raise ValueError("interval does not bracket a sign change")
    while True:
        mid = (lo + hi) / 2
        fm = p5_eval_rational(asc, mid)
        if fm == 0:
            return mid
        if (fm > 0) == (flo > 0):
            lo, flo = mid, fm
        else:
            hi, fhi = mid, fm
        if hi - lo <= P5_CELL_WIDTH:
            k = (lo * P5_CELL_SCALE).__floor__()
            if (hi * P5_CELL_SCALE).__floor__() == k:
                return Fraction(2 * k + 1, 2 * P5_CELL_SCALE)


def p5_midpoints(asc: list, spans) -> list:
    """Canonical midpoints for a list of rational isolating spans."""
    mids = []
    for lo, hi in spans:
        lo, hi = Fraction(lo), Fraction(hi)
        if lo == hi:
            mids.append(lo)
            continue
        exact = p5_exact_rational_root(asc, lo, hi)
        mids.append(exact if exact is not None else p5_refine_cell(asc, lo, hi))
    mids.sort()
    return mids


def p5_root_checksum(mids) -> str:
    parts = [f"n_real={len(mids)}"]
    parts += [f"m{i}={'%.9f' % float(v)}" for i, v in enumerate(mids)]
    return ";".join(parts)


# --- numerical roots (C7) ----------------------------------------------

def p5_eval_complex(asc: list, w: complex) -> complex:
    v = 0j
    for c in reversed(asc):
        v = v * w + c
    return v


def p5_numerical_checksum(asc: list, roots) -> str:
    """n/sre/sabs/sim/sabsim/maxres from the roots the library returned.

    Roots are sorted by (real, imag) and summed with math.fsum so every leg
    aggregates the same multiset in the same order. maxres is |p(root)|
    evaluated in double precision from the returned f64 roots; on the
    deg20 fixture that floors at ~3.5e-10 because p'(sqrt(5)) ~ 3.2e6, so
    the catalog's "< 1e-10" gate is unreachable for any f64-root API.
    """
    ws = sorted((complex(r) for r in roots), key=lambda w: (w.real, w.imag))
    re = [w.real for w in ws]
    im = [w.imag for w in ws]
    maxres = max(abs(p5_eval_complex(asc, w)) for w in ws)
    return ";".join([
        f"n={len(asc) - 1}",
        "sre=" + p5_fmt(math.fsum(re)),
        "sabs=" + p5_fmt(math.fsum(abs(v) for v in re)),
        "sim=" + p5_fmt(math.fsum(im)),
        "sabsim=" + p5_fmt(math.fsum(abs(v) for v in im)),
        "maxres=" + p5_fmt(maxres),
    ])


# ----------------------------------------------------------------------
# gmpy2
# ----------------------------------------------------------------------

def run_gmpy2(args) -> None:
    import gmpy2

    lib = "gmpy2"
    if enabled(args.only, "bigint_mul"):
        for bits, base in ((1024, 20), (16384, 10), (131072, 5)):
            a = gmpy2.mpz(big_int(bits, 0x1234_5678))
            b = gmpy2.mpz(big_int(bits, 0x9ABC_DEF0))
            measure(lib, "bigint_mul", {"bits": bits}, base, args.reps_scale,
                    lambda a=a, b=b: a * b,
                    lambda c: int(c).bit_length(),
                    "GMP mpz multiply")
    if enabled(args.only, "bigint_gcd"):
        for bits, base in ((1024, 20), (16384, 10), (65536, 5)):
            a = gmpy2.mpz(big_int(bits, 0x1234_5678))
            b = gmpy2.mpz(big_int(bits, 0x9ABC_DEF0))
            measure(lib, "bigint_gcd", {"bits": bits}, base, args.reps_scale,
                    lambda a=a, b=b: gmpy2.gcd(a, b),
                    lambda c: int(c).bit_length(),
                    "GMP gcd")

    # ---- Phase 5D.2 D-A: exact polynomial multiplication with mpz
    # coefficients.  gmpy2 exposes no polynomial type, so the convolution
    # itself is harness code and every coefficient operation is GMP's
    # arbitrary-precision integer.  The operands and the reported checksums
    # are the cross_bench fixtures: f*(f+1) for (1+x+y+z)^d, the LCG
    # coefficient streams for univar_mul_z, and the seeded sparse_terms
    # polynomials for sparse_mul_zp (duplicate exponents are summed, as
    # cross_bench's normalize() does).
    def gmul(a, b, modulus=None):
        out = {}
        get = out.get
        if not a or not b:
            return out
        if len(next(iter(a))) == 3:
            for (x1, y1, z1), c1 in a.items():
                for (x2, y2, z2), c2 in b.items():
                    e = (x1 + x2, y1 + y2, z1 + z2)
                    out[e] = get(e, 0) + c1 * c2
        else:
            for (w1, x1, y1, z1), c1 in a.items():
                for (w2, x2, y2, z2), c2 in b.items():
                    e = (w1 + w2, x1 + x2, y1 + y2, z1 + z2)
                    out[e] = get(e, 0) + c1 * c2
        if modulus is not None:
            out = {e: c % modulus for e, c in out.items() if c % modulus}
        return out

    def fateman_pow(d, modulus=None):
        step = {(0, 0, 0, 0): gmpy2.mpz(1), (1, 0, 0, 0): gmpy2.mpz(1),
                (0, 1, 0, 0): gmpy2.mpz(1), (0, 0, 1, 0): gmpy2.mpz(1),
                (0, 0, 0, 1): gmpy2.mpz(1)}
        f = {(0, 0, 0, 0): gmpy2.mpz(1)}
        for _ in range(d):
            f = gmul(f, step, modulus)
        return f

    def sparse_poly(terms, seed):
        poly = {}
        for e, c in sparse_terms(terms, seed):
            poly[e] = (poly.get(e, gmpy2.mpz(0)) + c) % P
        return {e: c for e, c in poly.items() if c}

    if enabled(args.only, "univar_mul_z"):
        for length, base in ((100, 10), (500, 5), (2000, 1)):
            rng = Lcg(0xC0FF_EE00)
            vals = [gmpy2.mpz((rng.next() >> 33) % 101 - 50)
                    for _ in range(2 * length)]
            a, b = vals[0::2], vals[1::2]

            def umul(a=a, b=b):
                out = [gmpy2.mpz(0)] * (len(a) + len(b) - 1)
                for i, ai in enumerate(a):
                    if not ai:
                        continue
                    for j, bj in enumerate(b):
                        if bj:
                            out[i + j] = out[i + j] + ai * bj
                return out

            measure(lib, "univar_mul_z", {"len": length}, base,
                    args.reps_scale, umul,
                    lambda c: sum(1 for x in c if x),
                    "GMP mpz dense coefficient convolution (same LCG stream "
                    "as cross_bench.rs)")

    if enabled(args.only, "fateman_z"):
        for d, base in ((8, 3), (10, 2), (12, 1), (14, 1)):
            f = fateman_pow(d)
            fp1 = dict(f)
            fp1[(0, 0, 0, 0)] = fp1[(0, 0, 0, 0)] + 1
            measure(lib, "fateman_z", {"d": d, "in_terms": len(f)}, base,
                    args.reps_scale, lambda f=f, fp1=fp1: gmul(f, fp1),
                    lambda c: len(c),
                    "GMP mpz coefficient convolution, (1+x+y+z)^d times f+1")

    if enabled(args.only, "fateman_zp"):
        for d, base in ((10, 2), (15, 1), (20, 1)):
            f = fateman_pow(d, P)
            fp1 = dict(f)
            fp1[(0, 0, 0, 0)] = (fp1[(0, 0, 0, 0)] + 1) % P
            measure(lib, "fateman_zp", {"d": d, "p": P, "in_terms": len(f)},
                    base, args.reps_scale,
                    lambda f=f, fp1=fp1: gmul(f, fp1, P),
                    lambda c: len(c),
                    "GMP mpz coefficient convolution over F_p, "
                    "(1+x+y+z)^d times f+1")

    if enabled(args.only, "sparse_mul_zp"):
        for terms, sa, sb, base in ((1000, 0xA1, 0xB2, 2),
                                    (4000, 0xC3, 0xD4, 1)):
            a = sparse_poly(terms, sa)
            b = sparse_poly(terms, sb)
            measure(lib, "sparse_mul_zp",
                    {"vars": 3, "terms": terms, "p": P}, base,
                    args.reps_scale, lambda a=a, b=b: gmul(a, b, P),
                    lambda c: len(c),
                    "GMP mpz coefficient sparse convolution over F_p")

    # ---- Phase 5A/5B: gmpy2 is a bignum library, no polynomial or
    # expression API exists for any catalog case.
    p5_skip_params(lib, args, "factor_fp",
                   [{"variant": v, "p": p} for v, p, _ in P5_FACTOR_FP],
                   "gmpy2 is bignum-only: no polynomial factorisation over "
                   "GF(p)")
    p5_skip_case(lib, args, "factor_z", [f[0] for f in P5_FACTOR_Z],
                 "gmpy2 is bignum-only: no polynomial factorisation over Z")
    p5_skip_case(lib, args, "factor_mpoly", P5_FACTOR_MPOLY_VARIANTS,
                 "gmpy2 is bignum-only: no multivariate polynomial "
                 "factorisation")
    p5_skip_case(lib, args, "resultant_z", P5_RESULTANT_VARIANTS,
                 "gmpy2 is bignum-only: no polynomial resultant (an exact "
                 "Sylvester determinant would be hand-written linear "
                 "algebra, not a gmpy2 operation)")
    p5_skip_case(lib, args, "discriminant_z",
                 [d[0] for d in P5_DISCRIMINANT_Z],
                 "gmpy2 is bignum-only: no polynomial discriminant")
    p5_skip_case(lib, args, "isolate_real_roots",
                 [f[0] for f in P5_ISOLATE],
                 "gmpy2 is bignum-only: no real-root isolation")
    p5_skip_case(lib, args, "numerical_roots",
                 [f[0] for f in P5_NUMERICAL_ROOTS],
                 "gmpy2 is bignum-only: no numerical root finder")
    p5_skip_case(lib, args, "solve_poly_higher", P5_SOLVE_VARIANTS,
                 "gmpy2 is bignum-only: no symbolic root solver")
    p5_skip_case(lib, args, "solve_inequality", P5_INEQUALITY_VARIANTS,
                 "gmpy2 is bignum-only: no inequality solver")
    p5_skip_case(lib, args, "rules_factor_expr", P5_FACTOR_EXPR_VARIANTS,
                 "gmpy2 is bignum-only: no expression factor()")
    p5_skip_case(lib, args, "rules_apart", P5_APART_VARIANTS,
                 "gmpy2 is bignum-only: no partial fractions")
    p5_skip_case(lib, args, "rules_collect", P5_COLLECT_VARIANTS,
                 "gmpy2 is bignum-only: no expression collector")
    p5_skip_case(lib, args, "rules_together", P5_TOGETHER_VARIANTS,
                 "gmpy2 is bignum-only: no rational-function rewriting")
    p5_skip_case(lib, args, "rules_refine", P5_REFINE_VARIANTS,
                 "gmpy2 is bignum-only: no assumptions/refine layer")
    p52_skip_systems(lib, args, "gmpy2 is bignum-only: no polynomial-system "
                                "solver")
    if enabled(args.only, "simplify_fast_10k"):
        emit_skip(lib, "simplify_fast_10k", dict(P52_CORPUS_PARAMS),
                  "gmpy2 is bignum-only: no expression simplifier")
    p5c_skip_all(lib, args,
                 "gmpy2 is bignum-only: no symbolic calculus API")


# ----------------------------------------------------------------------
# python-flint (FLINT)
# ----------------------------------------------------------------------

def run_flint(args) -> None:
    import flint

    lib = "flint"
    if enabled(args.only, "bigint_mul"):
        for bits, base in ((1024, 20), (16384, 10), (131072, 5)):
            a = flint.fmpz(big_int(bits, 0x1234_5678))
            b = flint.fmpz(big_int(bits, 0x9ABC_DEF0))
            measure(lib, "bigint_mul", {"bits": bits}, base, args.reps_scale,
                    lambda a=a, b=b: a * b,
                    lambda c: int(c).bit_length(),
                    "FLINT fmpz multiply")
    if enabled(args.only, "bigint_gcd"):
        for bits, base in ((1024, 20), (16384, 10), (65536, 5)):
            a = flint.fmpz(big_int(bits, 0x1234_5678))
            b = flint.fmpz(big_int(bits, 0x9ABC_DEF0))
            measure(lib, "bigint_gcd", {"bits": bits}, base, args.reps_scale,
                    lambda a=a, b=b: a.gcd(b),
                    lambda c: int(c).bit_length(),
                    "FLINT fmpz gcd")

    if enabled(args.only, "univar_mul_zp"):
        for length, base in ((1024, 20), (8192, 10), (65536, 5)):
            a = flint.nmod_poly(poly_coeffs(length, 0xDEAD_BEEF), P)
            b = flint.nmod_poly(
                poly_coeffs(length, 0xDEAD_BEEF ^ 0xFFFF), P)
            measure(lib, "univar_mul_zp", {"len": length, "p": P}, base,
                    args.reps_scale, lambda a=a, b=b: a * b,
                    lambda c: c.degree() + 1,
                    "FLINT nmod_poly auto (KS/FFT)")

    if enabled(args.only, "univar_mul_z"):
        for length, base in ((100, 20), (500, 10), (2000, 5)):
            a = flint.fmpz_poly([(i * 37 + 11) % 201 - 100 for i in range(length)])
            b = flint.fmpz_poly([(i * 91 + 7) % 201 - 100 for i in range(length)])
            measure(lib, "univar_mul_z", {"len": length}, base, args.reps_scale,
                    lambda a=a, b=b: a * b,
                    lambda c: c.degree() + 1, "FLINT fmpz_poly multiply")

    if enabled(args.only, "sparse_mul_zp"):
        ctx = flint.nmod_mpoly_ctx.get(["x", "y", "z"], P, "degrevlex")
        for terms, sa, sb, base in ((1000, 0xA1, 0xB2, 5), (4000, 0xC3, 0xD4, 2)):
            a = ctx.from_dict(dict(sparse_terms(terms, sa)))
            b = ctx.from_dict(dict(sparse_terms(terms, sb)))
            measure(lib, "sparse_mul_zp",
                    {"vars": 3, "terms": terms, "p": P}, base,
                    args.reps_scale, lambda a=a, b=b: a * b,
                    lambda c: len(c.coeffs()), "FLINT nmod_mpoly sparse multiply")

    if enabled(args.only, "fateman_zp"):
        ctx = flint.nmod_mpoly_ctx.get(["x", "y", "z", "t"], P, "degrevlex")
        gens = ctx.gens()
        for d, base in ((10, 5), (15, 3), (20, 2)):
            f = fateman_base(gens) ** d
            fp1 = f + 1
            measure(lib, "fateman_zp", {"d": d, "p": P,
                                        "in_terms": len(f.coeffs())},
                    base, args.reps_scale, lambda f=f, fp1=fp1: f * fp1,
                    lambda c: len(c.coeffs()),
                    "FLINT nmod_mpoly multiply")

    if enabled(args.only, "fateman_z"):
        ctx = flint.fmpz_mpoly_ctx.get(["x", "y", "z", "t"], "degrevlex")
        gens = ctx.gens()
        for d, base in ((8, 5), (10, 3), (12, 2), (14, 1)):
            f = fateman_base(gens) ** d
            fp1 = f + 1
            measure(lib, "fateman_z", {"d": d, "in_terms": len(f.coeffs())},
                    base, args.reps_scale, lambda f=f, fp1=fp1: f * fp1,
                    lambda c: len(c.coeffs()),
                    "FLINT fmpz_mpoly multiply")

    if enabled(args.only, "gcd_zp"):
        ctx = flint.nmod_mpoly_ctx.get(["x", "y", "z"], P, "degrevlex")
        for label, gt, pt, qt, base in (
            ("small", G_SMALL, P_SMALL, Q_SMALL, 10),
            ("medium", G_MEDIUM, P_MEDIUM, Q_MEDIUM, 5),
        ):
            g = ctx.from_dict(dict(gt))
            a = g * ctx.from_dict(dict(pt))
            b = g * ctx.from_dict(dict(qt))
            measure(lib, "gcd_zp", {"size": label, "vars": 3, "p": P,
                                    "a_terms": len(a.coeffs()),
                                    "b_terms": len(b.coeffs())},
                    base, args.reps_scale, lambda a=a, b=b: a.gcd(b),
                    lambda c: len(c.coeffs()), "FLINT nmod_mpoly gcd")

    if enabled(args.only, "gcd_z"):
        ctx = flint.fmpz_mpoly_ctx.get(["x", "y", "z"], "degrevlex")
        for label, gt, pt, qt, base in (
            ("small", G_SMALL, P_SMALL, Q_SMALL, 10),
            ("medium", G_MEDIUM, P_MEDIUM, Q_MEDIUM, 5),
        ):
            g = ctx.from_dict(dict(gt))
            a = g * ctx.from_dict(dict(pt))
            b = g * ctx.from_dict(dict(qt))
            measure(lib, "gcd_z", {"size": label, "vars": 3,
                                   "a_terms": len(a.coeffs()),
                                   "b_terms": len(b.coeffs())},
                    base, args.reps_scale, lambda a=a, b=b: a.gcd(b),
                    lambda c: len(c.coeffs()), "FLINT fmpz_mpoly gcd")

    if enabled(args.only, "det_z"):
        for n, base in ((8, 20), (16, 10), (32, 5), (48, 3), (64, 2), (96, 1), (128, 1)):
            vals = dense_matrix(n, 0x5EED + n, True)
            m = flint.fmpz_mat([vals[i * n:(i + 1) * n] for i in range(n)])
            measure(lib, "det_z", {"n": n}, base, args.reps_scale,
                    lambda m=m: m.det(),
                    lambda c: len(str(c)), "FLINT fmpz_mat det")

    if enabled(args.only, "det_zp"):
        for n, base in ((64, 10), (128, 5), (256, 2), (512, 1), (1024, 1)):
            vals = nmod_matrix(n, 0xF00D + n)
            m = flint.nmod_mat([vals[i * n:(i + 1) * n] for i in range(n)], P)
            measure(lib, "det_zp", {"n": n, "p": P}, base, args.reps_scale,
                    lambda m=m: m.det(),
                    lambda c: int(c), "FLINT nmod_mat det")

    if enabled(args.only, "solve_q"):
        for n, base in ((8, 5), (16, 5), (32, 3), (64, 1)):
            vals = dense_matrix(n, 0xA11CE + n, True)
            a = flint.fmpz_mat([vals[i * n:(i + 1) * n] for i in range(n)])
            r = rhs(n, 0xB0B + n)
            b = flint.fmpz_mat([[v] for v in r])
            measure(lib, "solve_q", {"n": n, "rhs_cols": 1}, base,
                    args.reps_scale, lambda a=a, b=b: a.solve(b),
                    lambda x: f"true:{len(str(x[0, 0]))}",
                    "FLINT fmpz_mat solve (fmpq)")

    if enabled(args.only, "squarefree_z"):
        ctx = flint.fmpz_mpoly_ctx.get(["x", "y"], "degrevlex")
        x, y = ctx.gens()
        f = 2 * (x + y) ** 2 * (y + 1)
        measure(lib, "squarefree_z", {"vars": 2, "repeat": 2}, 10,
                args.reps_scale, lambda f=f: f.factor_squarefree(),
                lambda r: f"{r[0]}:{len(r[1])}", "FLINT factor_squarefree")

    if enabled(args.only, "solve_q_multi"):
        for n, base in ((16, 5), (32, 3), (64, 1)):
            a = flint.fmpz_mat([dense_matrix(n, 0xA11CE + n, True)[i * n:(i + 1) * n]
                                for i in range(n)])
            vals = rhs_matrix(n, n, 0xB0B + n)
            b = flint.fmpz_mat([vals[i * n:(i + 1) * n] for i in range(n)])
            measure(lib, "solve_q_multi", {"n": n, "rhs_cols": n}, base,
                    args.reps_scale, lambda a=a, b=b: a.solve(b),
                    lambda x: "true:" + str(sum(len(str(x[0, j])) for j in range(n))),
                    "FLINT fmpz_mat multi-RHS solve (fmpq)")

    if enabled(args.only, "rref_z"):
        for rows, cols, base in ((32, 32, 5), (48, 48, 3), (32, 48, 3)):
            vals = matrix_rect(rows, cols, 0x5EED + rows * 100 + cols, True)
            m = flint.fmpz_mat([vals[i * cols:(i + 1) * cols] for i in range(rows)])
            measure(lib, "rref_z", {"rows": rows, "cols": cols}, base,
                    args.reps_scale, lambda m=m: m.rref(),
                    lambda r: f"{r[2]}:{len(str(r[1]))}", "FLINT fmpz_mat rref")

    if enabled(args.only, "rank_z"):
        for rows, cols, base in ((32, 48, 5), (64, 96, 3)):
            vals = matrix_rect(rows, cols, 0xBEEF + rows, True)
            m = flint.fmpz_mat([vals[i * cols:(i + 1) * cols] for i in range(rows)])
            measure(lib, "rank_z", {"rows": rows, "cols": cols}, base,
                    args.reps_scale, lambda m=m: m.rank(),
                    lambda r: str(r), "FLINT fmpz_mat rank")

    if enabled(args.only, "inv_z"):
        for n, base in ((16, 5), (32, 2)):
            vals = dense_matrix(n, 0x1A5 + n, True)
            m = flint.fmpz_mat([vals[i * n:(i + 1) * n] for i in range(n)])
            measure(lib, "inv_z", {"n": n}, base, args.reps_scale,
                    lambda m=m: m.inv(),
                    lambda x: str(sum(len(str(x[0, j])) for j in range(n))),
                    "FLINT fmpz_mat inv (fmpq)")

    if enabled(args.only, "nullspace_z"):
        for rows, cols in ((32, 48), (32, 64)):
            vals = matrix_rect(rows, cols, 0x0A11 + rows, True)
            m = flint.fmpz_mat([vals[i * cols:(i + 1) * cols] for i in range(rows)])
            measure(lib, "nullspace_z", {"rows": rows, "cols": cols}, 5,
                    args.reps_scale, lambda m=m: m.nullspace(),
                    lambda r: f"{r[1]}:"
                              f"{sum(1 for row in r[0].tolist() for v in row if v != 0)}",
                    "FLINT fmpz_mat nullspace")

    # ---- Phase 5D.1: integer normal forms -----------------------------
    if enabled(args.only, "int_forms"):
        hnf_vals = []
        for i in range(8):
            for j in range(8):
                hnf_vals.append(10000 + i * 37 if i == j
                                else ((i * 17 + j * 31 + 5) % 97) - 48)
        A = flint.fmpz_mat([hnf_vals[i * 8:(i + 1) * 8] for i in range(8)])

        def cs_hnf(H):
            # python-flint's hnf() returns H only; recover U = H * A^-1 with
            # flint's own fmpq linear algebra and verify U A == H.
            U = H * A.inv()
            detu = abs(int(U.det()))
            ua = 1 if U * A == flint.fmpq_mat(H.tolist()) else 0
            return f"h={p51_matrix_sig(H.tolist())};detu={detu};ua={ua}"

        measure(lib, "int_forms", {"variant": "hnf_8x8"}, 3,
                args.reps_scale, lambda: A.hnf(), cs_hnf,
                "FLINT fmpz_mat hnf; U recovered as H*A^-1 and checked")

        snf_vals = []
        for i in range(6):
            for j in range(6):
                snf_vals.append(((i * 53 + j * 29 + 11) % 211) - 105)
        S = flint.fmpz_mat([snf_vals[i * 6:(i + 1) * 6] for i in range(6)])

        measure(lib, "int_forms", {"variant": "snf_6x6"}, 3,
                args.reps_scale, lambda: S.snf(),
                lambda s: "s=" + ",".join(
                    str(s[i, i]) for i in range(min(s.nrows(), s.ncols()))) +
                f";rank={min(s.nrows(), s.ncols())}",
                "FLINT fmpz_mat snf diagonal")

        lll_vals = []
        for i in range(10):
            for j in range(10):
                lll_vals.append(0 if j > i else
                                (1_000_000 + i * 1237 if i == j
                                 else ((i * 37 + j * 11) % 17) - 8))
        L = flint.fmpz_mat([lll_vals[i * 10:(i + 1) * 10]
                            for i in range(10)])
        basis = sp.Matrix(10, 10, lll_vals)

        def run_lll():
            return L.lll(transform=True, delta=0.75, eta=0.5)

        def cs_lll(result):
            B, T = result
            reduced = sp.Matrix(B.tolist())
            inv = p51_lll_invariants(basis, reduced)
            inv["detu"] = abs(int(T.det()))
            return ";".join(f"{k}={inv[k]}" for k in
                            ("detu", "detb", "size", "lovasz", "rank"))

        measure(lib, "int_forms", {"variant": "lll_10x10"}, 3,
                args.reps_scale, run_lll, cs_lll,
                "FLINT fmpz_mat lll(transform=True, delta=3/4, eta=1/2); "
                "invariants from the returned basis and transform")

    p51_skip_one(lib, args, "sym_matrix", P51_VARIANTS["sym_matrix"],
                 "python-flint has no symbolic ring: fmpz_mat/fmpq_mat "
                 "entries are concrete integers/rationals")
    p51_skip_one(lib, args, "groebner_fp", P51_VARIANTS["groebner_fp"],
                 "python-flint exposes no Gröbner basis engine")
    p51_skip_one(lib, args, "groebner_q", P51_VARIANTS["groebner_q"],
                 "python-flint exposes no Gröbner basis engine")
    p52_skip_systems(lib, args, "python-flint exposes no polynomial-system "
                                "solver")
    if enabled(args.only, "simplify_fast_10k"):
        emit_skip(lib, "simplify_fast_10k", dict(P52_CORPUS_PARAMS),
                  "python-flint has no expression simplifier (FLINT kernels "
                  "only)")

    # ---- Phase 5A/5B (catalog C1-C7) --------------------------------
    if enabled(args.only, "factor_fp"):
        for variant, p, coeffs in P5_FACTOR_FP:
            poly = flint.nmod_poly(coeffs, p)

            def cs_factor_fp(result, p=p, coeffs=coeffs):
                _, factors = result
                return (f"n_factors={len(factors)};"
                        f"sig={p5_sig((q.degree(), e) for q, e in factors)};"
                        f"fx7={p5_eval_int(coeffs, 7) % p}")

            measure(lib, "factor_fp", {"variant": variant, "p": p}, 3,
                    args.reps_scale, lambda poly=poly: poly.factor(),
                    cs_factor_fp, "FLINT nmod_poly factor")

    if enabled(args.only, "factor_z"):
        for variant, coeffs in P5_FACTOR_Z:
            poly = flint.fmpz_poly(coeffs)

            def cs_factor_z(result):
                unit, factors = result
                return (f"unit={int(unit)};n_factors={len(factors)};"
                        f"sig={p5_sig((q.degree(), e) for q, e in factors)};"
                        f"evals={p5_int_list(sorted(int(q(13)) for q, e in factors))}")

            measure(lib, "factor_z", {"variant": variant, "p": 0}, 3,
                    args.reps_scale, lambda poly=poly: poly.factor(),
                    cs_factor_z, "FLINT fmpz_poly factor")

    if enabled(args.only, "factor_mpoly"):
        ctx2 = flint.fmpz_mpoly_ctx.get(["x", "y"], "degrevlex")
        mx, my = ctx2.gens()
        bivar = (mx ** 2 + my ** 2 - 1) * (mx + 2 * my + 3) ** 2 \
            * (2 * mx - my + 1)
        ctx3 = flint.fmpz_mpoly_ctx.get(["x", "y", "z"], "degrevlex")
        tx, ty, tz = ctx3.gens()
        trivar = (2 * tx * ty - tz ** 2 + 3) * (tx ** 2 + ty * tz + 1) \
            * (ty + tz - 2)
        for variant, poly, point in (("bivar_deg6", bivar, (3, 5)),
                                     ("trivar_lcc", trivar, (3, 5, 7))):

            def cs_factor_mpoly(result, point=point):
                unit, factors = result
                sig = p5_sig((q.total_degree(), e) for q, e in factors)
                evals = p5_int_list(sorted(int(q(*point)) for q, e in factors))
                return (f"unit={int(unit)};n_factors={len(factors)};"
                        f"sig={sig};evals={evals}")

            measure(lib, "factor_mpoly", {"variant": variant, "p": 0}, 3,
                    args.reps_scale, lambda poly=poly: poly.factor(),
                    cs_factor_mpoly, "FLINT fmpz_mpoly factor")

    if enabled(args.only, "resultant_z"):
        uf = flint.fmpz_poly(P5_RESULTANT_F)
        ug = flint.fmpz_poly(P5_RESULTANT_G)

        def cs_resultant_univar(res):
            res = int(res)
            return (f"sign={p5_sign(res)};bits={abs(res).bit_length()};"
                    f"modp={res % P5_P};res={res}")

        measure(lib, "resultant_z", {"variant": "univar_deg8", "p": 0}, 3,
                args.reps_scale, lambda: uf.resultant(ug),
                cs_resultant_univar, "FLINT fmpz_poly resultant")

        rctx = flint.fmpz_mpoly_ctx.get(["x", "y"], "degrevlex")
        rx, ry = rctx.gens()
        bf = rx ** 5 + rx ** 3 * ry ** 2 - 2 * rx * ry ** 4 + ry ** 5 \
            + rx ** 2 + 3 * ry - 1
        bg = rx ** 4 * ry + 2 * rx ** 3 - rx * ry ** 3 + ry ** 4 \
            + rx * ry - 2

        def cs_resultant_bivar(poly):
            terms = poly.to_dict()
            deg = max((exp[1] for exp in terms), default=0)
            bits = max((abs(int(c)).bit_length() for c in terms.values()),
                       default=0)
            return (f"deg={deg};bits={bits};eval5={int(poly(0, 5))};"
                    f"n_terms={len(terms)}")

        measure(lib, "resultant_z", {"variant": "bivar_deg5", "p": 0}, 3,
                args.reps_scale, lambda: bf.resultant(bg, "x"),
                cs_resultant_bivar, "FLINT fmpz_mpoly resultant")

    if enabled(args.only, "discriminant_z"):
        for variant, coeffs in P5_DISCRIMINANT_Z:
            poly = flint.fmpz_poly(coeffs)

            def cs_disc(disc):
                disc = int(disc)
                return (f"sign={p5_sign(disc)};bits={abs(disc).bit_length()};"
                        f"modp={disc % P5_P};disc={disc}")

            measure(lib, "discriminant_z", {"variant": variant, "p": 0}, 3,
                    args.reps_scale, lambda poly=poly: poly.discriminant(),
                    cs_disc, "FLINT fmpz_poly discriminant")

    if enabled(args.only, "isolate_real_roots"):
        # python-flint 0.9.0 raises NotImplementedError from
        # fmpz_poly.real_roots(); the certified arb enclosures from
        # complex_roots() are filtered to imag == 0 and bisected exactly.
        flint.ctx.prec = 53
        for variant, coeffs in P5_ISOLATE:
            poly = flint.fmpz_poly(coeffs)

            def isolate(poly=poly, coeffs=coeffs):
                spans = []
                for c, _mult in poly.complex_roots():
                    if c.imag == 0:
                        mid = float(c.real.mid())
                        rad = float(c.real.rad())
                        spans.append((Fraction(mid - rad - 1e-9),
                                      Fraction(mid + rad + 1e-9)))
                return p5_midpoints(coeffs, spans)

            measure(lib, "isolate_real_roots", {"variant": variant, "p": 0},
                    5, args.reps_scale, isolate, p5_root_checksum,
                    "FLINT complex_roots (certified acb) + exact bisection "
                    "to width<=1e-7")

    if enabled(args.only, "numerical_roots"):
        flint.ctx.prec = 53
        for variant, coeffs in P5_NUMERICAL_ROOTS:
            poly = flint.fmpz_poly(coeffs)

            def roots(poly=poly):
                return [complex(float(c.real.mid()), float(c.imag.mid()))
                        for c, _mult in poly.complex_roots()]

            def cs_roots(rs, coeffs=coeffs):
                return p5_numerical_checksum(coeffs, rs)

            note = ("FLINT fmpz_poly complex_roots (arb 53-bit midpoints); "
                    "maxres in double")
            if variant == "deg20":
                note += ("; the catalog's <1e-10 gate is unreachable in f64 "
                         "on this fixture (p'(sqrt5)~3.2e6)")
            measure(lib, "numerical_roots", {"variant": variant, "p": 0}, 5,
                    args.reps_scale, roots, cs_roots, note)

    # Cases the FLINT leg cannot express (no expression-level rules, no
    # symbolic solver, no inequality solver).
    p5_skip_case(lib, args, "solve_poly_higher", P5_SOLVE_VARIANTS,
                 "FLINT has no symbolic root solver (fmpz_poly.roots() only "
                 "returns integer roots)")
    p5_skip_case(lib, args, "solve_inequality", P5_INEQUALITY_VARIANTS,
                 "FLINT has no inequality/set solver")
    p5_skip_case(lib, args, "rules_factor_expr", P5_FACTOR_EXPR_VARIANTS,
                 "FLINT has no expression-level factor over Expr trees "
                 "(polynomial factorization is covered by factor_z/"
                 "factor_mpoly)")
    p5_skip_case(lib, args, "rules_apart", P5_APART_VARIANTS,
                 "FLINT has no partial-fraction / rational-function API")
    p5_skip_case(lib, args, "rules_collect", P5_COLLECT_VARIANTS,
                 "FLINT has no expression collector (mpoly kernels only)")
    p5_skip_case(lib, args, "rules_together", P5_TOGETHER_VARIANTS,
                 "FLINT has no rational-function rewriting API")
    p5_skip_case(lib, args, "rules_refine", P5_REFINE_VARIANTS,
                 "FLINT has no assumptions/refine layer")
    p5c_skip_all(lib, args,
                 "python-flint has no symbolic series/limit/integrate/"
                 "summation API")


# ----------------------------------------------------------------------
# SymPy
# ----------------------------------------------------------------------

def run_sympy(args) -> None:
    import sympy as sp
    from sympy.core.cache import clear_cache

    lib = "sympy"
    if enabled(args.only, "bigint_mul"):
        for bits, base in ((1024, 20), (16384, 10), (131072, 5)):
            a = sp.Integer(big_int(bits, 0x1234_5678))
            b = sp.Integer(big_int(bits, 0x9ABC_DEF0))
            measure(lib, "bigint_mul", {"bits": bits}, base, args.reps_scale,
                    lambda a=a, b=b: a * b,
                    lambda c: int(c).bit_length(),
                    "SymPy Integer (Python int backing)")
    if enabled(args.only, "bigint_gcd"):
        for bits, base in ((1024, 20), (16384, 10), (65536, 5)):
            a = sp.Integer(big_int(bits, 0x1234_5678))
            b = sp.Integer(big_int(bits, 0x9ABC_DEF0))
            measure(lib, "bigint_gcd", {"bits": bits}, base, args.reps_scale,
                    lambda a=a, b=b: sp.igcd(a, b),
                    lambda c: int(c).bit_length(),
                    "SymPy igcd")

    if enabled(args.only, "expr_build_sum"):
        x, y = sp.symbols("x y")
        for n, base in ((256, 20), (2048, 5), (8192, 1)):
            terms = [sp.Integer(i) * x ** i * y ** i for i in range(1, n + 1)]
            root = sp.Add(*terms)
            ops = root.count_ops()
            measure(lib, "expr_build_sum", {"terms": n}, base,
                    args.reps_scale, lambda terms=terms: sp.Add(*terms),
                    lambda e: f"{n}:{ops}",
                    "SymPy Add over prebuilt terms (cache cleared per rep)",
                    setup=clear_cache)
            measure(lib, "expr_count_ops", {"terms": n}, 200,
                    args.reps_scale, lambda root=root: root.count_ops(),
                    lambda v: v, "SymPy count_ops")

    if enabled(args.only, "univar_mul_zp"):
        x = sp.Symbol("x")
        for length, base in ((1024, 10), (8192, 3)):
            a = sp.Poly(poly_coeffs(length, 0xDEAD_BEEF), x, modulus=P)
            b = sp.Poly(poly_coeffs(length, 0xDEAD_BEEF ^ 0xFFFF), x, modulus=P)
            measure(lib, "univar_mul_zp", {"len": length, "p": P}, base,
                    args.reps_scale, lambda a=a, b=b: a * b,
                    lambda c: c.degree() + 1, "SymPy Poly mod p multiply")

    if enabled(args.only, "univar_mul_z"):
        x = sp.Symbol("x")
        for length, base in ((100, 20), (500, 5), (2000, 1)):
            a = sp.Poly([(i * 37 + 11) % 201 - 100 for i in range(length)], x)
            b = sp.Poly([(i * 91 + 7) % 201 - 100 for i in range(length)], x)
            measure(lib, "univar_mul_z", {"len": length}, base,
                    args.reps_scale, lambda a=a, b=b: a * b,
                    lambda c: c.degree() + 1, "SymPy Poly over Z multiply")

    if enabled(args.only, "sparse_mul_zp"):
        # SymPy has no sparse multivariate representation: Poly is a dense
        # DMP (201**3 coefficients for this fixture) and sympy.polys.rings
        # is pure Python. Measured here: 434 s for the 1000-term product
        # (136,985 terms) and ~6,643 s for the 4000-term one.
        for terms in (1000, 4000):
            emit_skip(lib, "sparse_mul_zp",
                      {"vars": 3, "terms": terms, "p": P},
                      "SymPy's Poly is dense (DMP) and sympy.polys.rings is "
                      "pure Python: the 1000-term sparse product takes 434 s "
                      "and the 4000-term one ~6,643 s, out of budget")

    if enabled(args.only, "fateman_zp"):
        x, y, z, t = sp.symbols("x y z t")
        # Match the zym/FLINT/Symbolica variant set (d = 10, 15, 20) so the
        # legs compare the same workload; the previous (8, 10, 12) list made
        # the d=8/d=12 groups unverifiable.
        for d, base in ((10, 5), (15, 3), (20, 2)):
            f = sp.expand((1 + x + y + z + t) ** d)
            terms = len(f.args) if f.is_Add else 1
            a = sp.Poly(f, x, y, z, t, modulus=P)
            b = sp.Poly(f + 1, x, y, z, t, modulus=P)
            measure(lib, "fateman_zp", {"d": d, "p": P, "in_terms": terms},
                    base, args.reps_scale,
                    lambda a=a, b=b: a * b,
                    lambda e: len(e.terms()),
                    "SymPy Poly mod p multiply")
    if enabled(args.only, "fateman_z"):
        x, y, z, t = sp.symbols("x y z t")
        for d, base in ((8, 3), (10, 2), (12, 1)):
            f = sp.expand((1 + x + y + z + t) ** d)
            terms = len(f.args) if f.is_Add else 1
            measure(lib, "fateman_z", {"d": d, "in_terms": terms},
                    base, args.reps_scale,
                    lambda f=f: sp.expand(f * (f + 1)),
                    lambda e: len(e.args) if e.is_Add else 1,
                    "SymPy expand")
        # d = 14 is in zym's/FLINT's variant set, but SymPy's expand of the
        # 35,960-term product ran for more than 300 s without finishing.
        emit_skip(lib, "fateman_z", {"d": 14, "in_terms": 3060},
                  "SymPy expand of the 35,960-term (1+x+y+z+t)^14 product "
                  "exceeds the budget (>300 s for one pass)")

    if enabled(args.only, "gcd_zp") or enabled(args.only, "gcd_z"):
        x, y, z = sp.symbols("x y z")
        syms = (x, y, z)

        def expr_from_terms(terms):
            return sum(c * x ** e[0] * y ** e[1] * z ** e[2] for e, c in terms)

        for label, gt, pt, qt, base in (
            ("small", G_SMALL, P_SMALL, Q_SMALL, 5),
            ("medium", G_MEDIUM, P_MEDIUM, Q_MEDIUM, 3),
        ):
            g = expr_from_terms(gt)
            a_expr = sp.expand(g * expr_from_terms(pt))
            b_expr = sp.expand(g * expr_from_terms(qt))
            if enabled(args.only, "gcd_zp"):
                a = sp.Poly(a_expr, *syms, modulus=P)
                b = sp.Poly(b_expr, *syms, modulus=P)
                measure(lib, "gcd_zp", {"size": label, "vars": 3, "p": P,
                                        "a_terms": len(a.terms()),
                                        "b_terms": len(b.terms())},
                        base, args.reps_scale, lambda a=a, b=b: sp.gcd(a, b),
                        lambda c: len(c.terms()), "SymPy Poly gcd mod p")
            if enabled(args.only, "gcd_z"):
                a = sp.Poly(a_expr, *syms)
                b = sp.Poly(b_expr, *syms)
                measure(lib, "gcd_z", {"size": label, "vars": 3,
                                       "a_terms": len(a.terms()),
                                       "b_terms": len(b.terms())},
                        base, args.reps_scale, lambda a=a, b=b: sp.gcd(a, b),
                        lambda c: len(c.terms()), "SymPy Poly gcd over Z")

    if enabled(args.only, "det_z"):
        for n, base in ((8, 10), (16, 5), (32, 2), (48, 1), (64, 1), (96, 1), (128, 1)):
            vals = dense_matrix(n, 0x5EED + n, True)
            m = sp.Matrix(n, n, vals)
            measure(lib, "det_z", {"n": n}, base, args.reps_scale,
                    lambda m=m: m.det(),
                    lambda c: len(str(c)), "SymPy Matrix.det (Berkowitz)")

    if enabled(args.only, "solve_q"):
        for n, base in ((8, 5), (16, 3), (32, 1), (64, 1)):
            vals = dense_matrix(n, 0xA11CE + n, True)
            a = sp.Matrix(n, n, vals)
            b = sp.Matrix(n, 1, rhs(n, 0xB0B + n))
            measure(lib, "solve_q", {"n": n, "rhs_cols": 1}, base,
                    args.reps_scale, lambda a=a, b=b: a.solve(b),
                    lambda x: f"true:{len(str(x[0]))}", "SymPy A.solve(B)")

    if enabled(args.only, "squarefree_z"):
        x, y = sp.symbols("x y")
        f = sp.expand(2 * (x + y) ** 2 * (y + 1))
        measure(lib, "squarefree_z", {"vars": 2, "repeat": 2}, 5,
                args.reps_scale, lambda f=f: sp.sqf_list(f),
                lambda r: f"{r[0]}:{len(r[1])}", "SymPy sqf_list")

    if enabled(args.only, "solve_q_multi"):
        for n, base in ((16, 2), (32, 1)):
            vals = dense_matrix(n, 0xA11CE + n, True)
            a = sp.Matrix(n, n, vals)
            r = rhs_matrix(n, n, 0xB0B + n)
            b = sp.Matrix(n, n, r)
            measure(lib, "solve_q_multi", {"n": n, "rhs_cols": n}, base,
                    args.reps_scale, lambda a=a, b=b: a.solve(b),
                    lambda x: "true:" + str(sum(len(str(x[0, j])) for j in range(n))),
                    "SymPy multi-RHS solve")

    if enabled(args.only, "rref_z"):
        for rows, cols, base in ((32, 32, 3), (32, 48, 1)):
            vals = matrix_rect(rows, cols, 0x5EED + rows * 100 + cols, True)
            m = sp.Matrix(rows, cols, vals)

            def rref_checksum(r):
                mat, pivots = r
                den = 1
                for v in mat:
                    den = sp.ilcm(den, sp.denom(v))
                return f"{len(pivots)}:{len(str(den))}"

            measure(lib, "rref_z", {"rows": rows, "cols": cols}, base,
                    args.reps_scale, lambda m=m: m.rref(),
                    rref_checksum, "SymPy rref")

    if enabled(args.only, "rank_z"):
        # SymPy's Matrix.rank() is intractable on this input (>180 s), so use
        # the pivot count of rref(), which is the same rank computation that
        # zym's rank() performs for min(rows, cols) >= 25.
        for rows, cols, base in ((32, 48, 2),):
            vals = matrix_rect(rows, cols, 0xBEEF + rows, True)
            m = sp.Matrix(rows, cols, vals)
            measure(lib, "rank_z", {"rows": rows, "cols": cols}, base,
                    args.reps_scale, lambda m=m: len(m.rref()[1]),
                    lambda r: str(r), "SymPy rank via rref pivots")

    if enabled(args.only, "inv_z"):
        for n, base in ((16, 2), (32, 1)):
            vals = dense_matrix(n, 0x1A5 + n, True)
            m = sp.Matrix(n, n, vals)
            measure(lib, "inv_z", {"n": n}, base, args.reps_scale,
                    lambda m=m: m.inv(),
                    lambda x: str(sum(len(str(x[0, j])) for j in range(n))),
                    "SymPy exact inverse")

    if enabled(args.only, "nullspace_z"):
        for rows, cols in ((32, 48),):
            vals = matrix_rect(rows, cols, 0x0A11 + rows, True)
            m = sp.Matrix(rows, cols, vals)
            measure(lib, "nullspace_z", {"rows": rows, "cols": cols}, 1,
                    args.reps_scale, lambda m=m: m.nullspace(),
                    lambda r: f"{len(r)}:" +
                              f"{sum(1 for vec in r for x in vec if x != 0)}",
                    "SymPy nullspace")

    # ---- Phase 5A/5B (catalog C1-C14) -------------------------------
    x, y, z = sp.symbols("x y z")

    if enabled(args.only, "factor_fp"):
        # SymPy 1.14 constructs GF(p) polys with the DUP_Flint
        # representation (python-flint ground type) and factor_list(modulus=p)
        # works; this leg therefore measures the SymPy API over FLINT
        # arithmetic, not SymPy's own nmod code.
        for variant, p, coeffs in P5_FACTOR_FP:
            poly = sp.Poly(list(reversed(coeffs)), x, modulus=p)

            def cs_factor_fp(result, p=p, coeffs=coeffs):
                _, factors = result
                return (f"n_factors={len(factors)};"
                        f"sig={p5_sig((q.degree(), e) for q, e in factors)};"
                        f"fx7={p5_eval_int(coeffs, 7) % p}")

            measure(lib, "factor_fp", {"variant": variant, "p": p}, 3,
                    args.reps_scale, lambda poly=poly: poly.factor_list(),
                    cs_factor_fp,
                    "SymPy Poly.factor_list(modulus=p), GF(p) DUP_Flint")

    if enabled(args.only, "factor_z"):
        for variant, coeffs in P5_FACTOR_Z:
            poly = sp.Poly(list(reversed(coeffs)), x)

            def cs_factor_z(result):
                unit, factors = result
                return (f"unit={int(unit)};n_factors={len(factors)};"
                        f"sig={p5_sig((q.degree(), e) for q, e in factors)};"
                        f"evals={p5_int_list(sorted(int(q.eval(13))
                                                   for q, e in factors))}")

            measure(lib, "factor_z", {"variant": variant, "p": 0}, 3,
                    args.reps_scale, lambda poly=poly: poly.factor_list(),
                    cs_factor_z, "SymPy Poly.factor_list over ZZ")

    if enabled(args.only, "factor_mpoly"):
        mpoly_cases = (
            ("bivar_deg6",
             (x ** 2 + y ** 2 - 1) * (x + 2 * y + 3) ** 2
             * (2 * x - y + 1), (x, y)),
            ("trivar_lcc",
             (2 * x * y - z ** 2 + 3) * (x ** 2 + y * z + 1)
             * (y + z - 2), (x, y, z)),
        )
        for variant, expr, gens in mpoly_cases:

            def cs_factor_mpoly(result, gens=gens):
                unit, factors = result
                point = {x: 3, y: 5, z: 7}
                return (f"unit={int(unit)};n_factors={len(factors)};"
                        f"sig={p5_sig((sp.Poly(q, *gens).total_degree(), e)
                                      for q, e in factors)};"
                        f"evals={p5_int_list(sorted(int(q.subs(point))
                                                   for q, e in factors))}")

            measure(lib, "factor_mpoly", {"variant": variant, "p": 0}, 3,
                    args.reps_scale,
                    lambda expr=expr, gens=gens: sp.factor_list(expr, *gens),
                    cs_factor_mpoly, "SymPy factor_list over ZZ[x,...]")

    if enabled(args.only, "resultant_z"):
        uf = sp.Poly(list(reversed(P5_RESULTANT_F)), x)
        ug = sp.Poly(list(reversed(P5_RESULTANT_G)), x)

        def cs_resultant_univar(res):
            res = int(res)
            return (f"sign={p5_sign(res)};bits={abs(res).bit_length()};"
                    f"modp={res % P5_P};res={res}")

        measure(lib, "resultant_z", {"variant": "univar_deg8", "p": 0}, 3,
                args.reps_scale, lambda: sp.resultant(uf, ug, x),
                cs_resultant_univar, "SymPy resultant (univariate ZZ)")

        bf = sp.Poly(x ** 5 + x ** 3 * y ** 2 - 2 * x * y ** 4 + y ** 5
                     + x ** 2 + 3 * y - 1, x, y)
        bg = sp.Poly(x ** 4 * y + 2 * x ** 3 - x * y ** 3 + y ** 4
                     + x * y - 2, x, y)

        def cs_resultant_bivar(res):
            poly_y = sp.Poly(res, y)
            bits = max((abs(int(c)).bit_length()
                        for c in poly_y.all_coeffs()), default=0)
            return (f"deg={poly_y.degree(y)};bits={bits};"
                    f"eval5={int(poly_y.eval(5))};"
                    f"n_terms={len(poly_y.terms())}")

        measure(lib, "resultant_z", {"variant": "bivar_deg5", "p": 0}, 3,
                args.reps_scale, lambda: sp.resultant(bf, bg, x),
                cs_resultant_bivar, "SymPy resultant (bivariate ZZ)")

    if enabled(args.only, "discriminant_z"):
        for variant, coeffs in P5_DISCRIMINANT_Z:
            poly = sp.Poly(list(reversed(coeffs)), x)

            def cs_disc(disc):
                disc = int(disc)
                return (f"sign={p5_sign(disc)};bits={abs(disc).bit_length()};"
                        f"modp={disc % P5_P};disc={disc}")

            measure(lib, "discriminant_z", {"variant": variant, "p": 0}, 3,
                    args.reps_scale, lambda poly=poly: poly.discriminant(),
                    cs_disc, "SymPy Poly.discriminant")

    if enabled(args.only, "isolate_real_roots"):
        for variant, coeffs in P5_ISOLATE:
            poly = sp.Poly(list(reversed(coeffs)), x)

            def isolate(poly=poly, coeffs=coeffs):
                spans = []
                for (a, b), _mult in poly.intervals(
                        eps=sp.Rational(1, 10 ** 7)):
                    an, ad = a.as_numer_denom()
                    bn, bd = b.as_numer_denom()
                    spans.append((Fraction(int(an), int(ad)),
                                  Fraction(int(bn), int(bd))))
                return p5_midpoints(coeffs, spans)

            measure(lib, "isolate_real_roots", {"variant": variant, "p": 0},
                    5, args.reps_scale, isolate, p5_root_checksum,
                    "SymPy Poly.intervals(eps=1e-7) + exact bisection "
                    "to width<=1e-7")

    if enabled(args.only, "numerical_roots"):
        for variant, coeffs in P5_NUMERICAL_ROOTS:
            poly = sp.Poly(list(reversed(coeffs)), x)

            def roots(poly=poly):
                return [complex(r) for r in poly.nroots(n=50, maxsteps=200)]

            def cs_roots(rs, coeffs=coeffs):
                return p5_numerical_checksum(coeffs, rs)

            note = ("SymPy Poly.nroots(n=50) midpoints; maxres evaluated in "
                    "double from the f64 roots")
            if variant == "deg20":
                note += ("; the catalog's <1e-10 gate is unreachable in f64 "
                         "on this fixture (p'(sqrt5)~3.2e6)")
            measure(lib, "numerical_roots", {"variant": variant, "p": 0}, 5,
                    args.reps_scale, roots, cs_roots, note)

    if enabled(args.only, "solve_poly_higher"):
        solve_cases = (
            ("cubic", x ** 3 - 3 * x - 1),
            ("quartic_factorable", x ** 4 - 5 * x ** 2 + 4),
            ("quartic_irreducible", x ** 4 + x ** 3 - 4 * x ** 2 - 4 * x + 1),
        )
        for variant, expr in solve_cases:

            def solve_real_roots(expr=expr):
                vals = []
                for r in sp.solve(expr, x):
                    c = complex(sp.N(r, 20))
                    if abs(c.imag) > 1e-8:
                        raise ValueError(f"non-real root {r}")
                    vals.append(c.real)
                return sorted(vals)

            def cs_solve(vals):
                return ";".join([f"n={len(vals)}"]
                                + [f"r{i}={'%.12f' % v}"
                                   for i, v in enumerate(vals)])

            measure(lib, "solve_poly_higher", {"variant": variant, "p": 0},
                    5, args.reps_scale, solve_real_roots, cs_solve,
                    "SymPy solve + N(...,20), roots sorted ascending")

    if enabled(args.only, "solve_inequality"):
        samples = (-10, -3, -2, -1.5, -0.5, 0, 0.5, 1.5, 2.5, 4)
        ineq_cases = (
            ("quad_x2_lt_4", x ** 2 - 4),
            ("product", (x ** 2 - 2) * (x - 3)),
            ("quintic", x ** 5 - x - 1),
        )

        def set_boundaries(sol):
            out = []
            if isinstance(sol, (sp.Union, sp.Intersection)):
                for arg in sol.args:
                    out += set_boundaries(arg)
            elif isinstance(sol, sp.Interval):
                if sol.start is not sp.S.NegativeInfinity:
                    out.append(sol.start)
                if sol.end is not sp.S.Infinity:
                    out.append(sol.end)
            elif isinstance(sol, sp.FiniteSet):
                out += list(sol.args)
            elif isinstance(sol, sp.Complement):
                out += set_boundaries(sol.args[0])
            return out

        for variant, expr in ineq_cases:

            def solve_set(expr=expr):
                return sp.solve_univariate_inequality(
                    sp.Lt(expr, 0), x, relational=False)

            def cs_ineq(sol):
                bounds = sorted(float(sp.N(b, 20))
                                for b in set_boundaries(sol))
                mask = 0
                for i, v in enumerate(samples):
                    if bool(sol.contains(sp.Rational(str(v)))):
                        mask |= 1 << i
                parts = [f"nb={len(bounds)}"]
                parts += [f"b{i}={'%.9f' % b}"
                          for i, b in enumerate(bounds)]
                parts.append(f"m={mask}")
                return ";".join(parts)

            measure(lib, "solve_inequality", {"variant": variant, "p": 0},
                    5, args.reps_scale, solve_set, cs_ineq,
                    "SymPy solve_univariate_inequality; boundaries and "
                    "membership from the returned Set")

    if enabled(args.only, "rules_factor_expr"):
        factor_cases = (
            ("x12_minus_1", x ** 12 - 1),
            ("xy_squared_diff", (x + y) ** 2 * (x - y)),
        )
        for variant, expr in factor_cases:

            def cs_factor_expr(res):
                pairs = []
                for f in sp.Mul.make_args(res):
                    if f.is_Number:  # numeric unit, dropped like zym does
                        continue
                    if f.is_Pow and f.exp.is_Integer and f.exp > 0:
                        base, mult = f.base, int(f.exp)
                    else:
                        base, mult = f, 1
                    pairs.append((sp.Poly(base, x, y).total_degree(), mult))
                return (f"n_factors={len(pairs)};sig={p5_sig(pairs)};"
                        f"val={int(res.subs({x: 2, y: 3}))};"
                        f"terms={len(sp.Add.make_args(res))}")

            measure(lib, "rules_factor_expr", {"variant": variant, "p": 0},
                    5, args.reps_scale, lambda expr=expr: sp.factor(expr),
                    cs_factor_expr,
                    "SymPy factor; sig from the returned Mul/Pow structure")

    if enabled(args.only, "rules_apart"):
        apart_cases = (
            ("a1", (2 * x ** 2 + 3 * x + 4)
             / ((x - 1) ** 2 * (x ** 2 + 1))),
            ("a2", 1 / (x ** 4 - 1)),
        )
        for variant, expr in apart_cases:

            def cs_apart(res):
                terms = len(sp.Add.make_args(res))
                vals = [p5_fmt(float(res.subs(x, v)))
                        for v in (sp.Rational(1, 2), 3, -2)]
                return (f"terms={terms};v0={vals[0]};v1={vals[1]};"
                        f"v2={vals[2]}")

            measure(lib, "rules_apart", {"variant": variant, "p": 0}, 5,
                    args.reps_scale, lambda expr=expr: sp.apart(expr, x),
                    cs_apart, "SymPy apart")

    if enabled(args.only, "rules_collect"):
        def build_collect_sum():
            total = sp.Integer(0)
            for i in range(50):
                c = (7 * i % 11) - 5
                total += c * x ** (i % 4) * y ** (i % 3) * z ** (i % 5)
            return total

        collect_expr = build_collect_sum()

        def cs_collect(res):
            powers = {sp.Poly(t, x, y, z).degree(x)
                      for t in sp.Add.make_args(res)}
            return (f"ngroups={len(powers)};"
                    f"v0={int(res.subs({x: 2, y: 3, z: 5}))};"
                    f"v1={int(res.subs({x: -1, y: 2, z: -3}))}")

        measure(lib, "rules_collect", {"variant": "three_var_50", "p": 0},
                5, args.reps_scale,
                lambda: sp.collect(collect_expr, x), cs_collect,
                "SymPy collect in x")

    if enabled(args.only, "rules_together"):
        together_expr = 1 / (x - 1) + 1 / (x + 1) + 1 / (x - 2) \
            + x / (x ** 2 + 3)

        def cs_together(res):
            terms = len(sp.Add.make_args(res))
            vals = [p5_fmt(float(res.subs(x, sp.Rational(str(v)))))
                    for v in (0.5, 1.5, 3.0)]
            return (f"terms={terms};v0={vals[0]};v1={vals[1]};v2={vals[2]}")

        measure(lib, "rules_together", {"variant": "four_terms", "p": 0},
                5, args.reps_scale,
                lambda: sp.together(together_expr), cs_together,
                "SymPy together")

    if enabled(args.only, "rules_refine"):
        # C14 mirrors zym's arena.symbol_with_assumptions(...) followed by
        # refine: the symbols themselves carry the catalog's assumptions
        # (SymPy's assumption-aware constructors then reduce sqrt(x^2) and
        # log(exp(z)) while the expression is built), and refine is given
        # the matching Q conjunction. Construction is inside the timed
        # region because for SymPy the assumption work happens at build
        # time, not in refine.
        refine_cases = (
            ("pos", {"positive": True}, {"positive": True},
             {"positive": True}, (3, 2, sp.Rational(3, 2))),
            ("neg_x", {"negative": True}, {"real": True}, {"real": True},
             (-3, 2, sp.Rational(3, 2))),
            ("neg_y", {"real": True}, {"negative": True}, {"real": True},
             (3, -2, sp.Rational(3, 2))),
        )

        def build_refined(ax, ay, az):
            xs = sp.Symbol("x", **ax)
            ys = sp.Symbol("y", **ay)
            zs = sp.Symbol("z", **az)
            expr = sp.sqrt(xs ** 2) + sp.Abs(ys) + sp.log(sp.exp(zs))

            def pred(assumptions, sym):
                if assumptions.get("positive"):
                    return sp.Q.positive(sym)
                if assumptions.get("negative"):
                    return sp.Q.negative(sym)
                return sp.Q.real(sym)

            asm = pred(ax, xs) & pred(ay, ys) & pred(az, zs)
            return sp.refine(expr, asm), (xs, ys, zs)

        for variant, ax, ay, az, sample in refine_cases:

            def run_refine(ax=ax, ay=ay, az=az, sample=sample):
                refined, syms = build_refined(ax, ay, az)
                return refined, dict(zip(syms, sample))

            def cs_refine(result):
                res, point = result
                nsqrt = sum(1 for pw in res.atoms(sp.Pow)
                            if pw.exp == sp.Rational(1, 2))
                val = res.subs(point)
                return (f"v={p5_fmt(float(val))};nsqrt={nsqrt};"
                        f"nabs={len(res.atoms(sp.Abs))};"
                        f"nlog={len(res.atoms(sp.log))};"
                        f"nexp={len(res.atoms(sp.exp))}")

            measure(lib, "rules_refine", {"variant": variant, "p": 0}, 5,
                    args.reps_scale, run_refine, cs_refine,
                    "SymPy symbols carry the catalog's assumptions (as zym's "
                    "symbol_with_assumptions) + refine with the matching Q "
                    "conjunction; construction is timed")

    # ---- Phase 5C.1: calculus -------------------------------------
    if enabled(args.only, "calc_series"):
        x = sp.Symbol("x")
        a, b = sp.symbols("a b")
        series_cases = (
            ("exp_sin_12", 12, sp.exp(sp.sin(x)), None),
            ("tan_16", 16, sp.tan(x), None),
            ("inv_sin_laurent_12", 12, 1 / sp.sin(x), None),
            ("log_cos_12", 12, sp.log(sp.cos(x)), None),
            ("sqrt_1_plus_sin_10", 10, sp.sqrt(1 + sp.sin(x)), None),
            ("symbolic_param_8", 8, sp.exp(a * x) * sp.sin(b * x),
             {a: sp.Rational(17, 10), b: sp.Rational(9, 10)}),
        )
        for variant, order, expr, subs in series_cases:

            def run_series(expr=expr, order=order, subs=subs):
                trunc = sp.series(expr, x, 0, order).removeO()
                return trunc

            measure(lib, "calc_series", {"variant": variant}, 1,
                    args.reps_scale, run_series,
                    lambda out, subs=subs, order=order: p5c_series_checksum(
                        sp, out, x, subs, P5C_SERIES_POINTS, order),
                    "SymPy series + removeO; exact coefficients and 3-point "
                    "evaluations", setup=clear_cache)

    if enabled(args.only, "calc_limit"):
        x = sp.Symbol("x")
        limit_cases = (
            ("sin_over_x", sp.sin(x) / x, sp.Integer(0), "+-"),
            ("tan_minus_sin", (sp.tan(x) - sp.sin(x)) / x ** 3,
             sp.Integer(0), "+-"),
            ("euler_e", (1 + 1 / x) ** x, sp.oo, "+-"),
            ("gruntz_exp_ratio", sp.exp(x + sp.exp(-x)) - sp.exp(x),
             sp.oo, "+-"),
            ("x_log_x", x * sp.log(x), sp.Integer(0), "+"),
        )
        for variant, expr, point, direction in limit_cases:
            measure(lib, "calc_limit", {"variant": variant}, 1,
                    args.reps_scale,
                    lambda expr=expr, point=point, direction=direction:
                    sp.limit(expr, x, point, dir=direction),
                    lambda out: p5c_limit_checksum(sp, out),
                    "SymPy limit (gruntz); 12-digit value or oo/-oo/inert",
                    setup=clear_cache)

    if enabled(args.only, "calc_integrate"):
        x = sp.Symbol("x")
        integrate_cases = (
            ("rational_x4", (x ** 4 + 1) / (x ** 4 - 1)),
            ("rational_hermite",
             (2 * x ** 2 + 3 * x + 4) / ((x - 1) ** 2 * (x ** 2 + 1))),
            ("ibp_x2_sin", x ** 2 * sp.sin(x)),
            ("ibp_exp_cos", sp.exp(2 * x) * sp.cos(3 * x)),
        )
        for variant, expr in integrate_cases:
            points = P5C_INTEGRATE_POINTS[variant]
            measure(lib, "calc_integrate", {"variant": variant}, 1,
                    args.reps_scale, lambda expr=expr: sp.integrate(expr, x),
                    lambda out, points=points: p5c_integrate_checksum(
                        sp, out, x, points),
                    "SymPy integrate; F(x_k)-F(x_0) at 4 interior points",
                    setup=clear_cache)

        def run_definite():
            return sp.integrate(1 / (1 + x ** 2), (x, 0, sp.oo))

        measure(lib, "calc_integrate", {"variant": "def_improper_atan"}, 1,
                args.reps_scale, run_definite,
                lambda out: "v0=" + p5c_fmt(float(out.evalf(30))),
                "SymPy definite integral 1/(1+x^2) on [0, oo] = pi/2",
                setup=clear_cache)

    if enabled(args.only, "calc_sum"):
        k, n = sp.symbols("k n")
        sum_cases = (
            ("poly_k3", k ** 3),
            ("gosper_telescope", 1 / (k * (k + 1))),
            ("gosper_k_2k", k * 2 ** k),
        )
        for variant, expr in sum_cases:
            measure(lib, "calc_sum", {"variant": variant}, 1,
                    args.reps_scale,
                    lambda expr=expr: sp.summation(expr, (k, 1, n)),
                    lambda out: p5c_sum_checksum(sp, out, n),
                    "SymPy summation evaluated at n = 7, 15, 29",
                    setup=clear_cache)

    run_p4_sympy(args)


# ----------------------------------------------------------------------
# SymEngine
# ----------------------------------------------------------------------

    # ---- Phase 5D.1: Gröbner, symbolic matrices, integer forms ----
    if enabled(args.only, "groebner_fp"):
        fields = {
            "katsura4_fp": (p51_katsura_q(4), sp.symbols("x0:5"), 3),
            "cyclic4_fp": (p51_cyclic_q(4), sp.symbols("x0:4"), 3),
            "katsura5_fp": (p51_katsura_q(5), sp.symbols("x0:6"), 1),
        }
        for variant, (terms, x, base) in fields.items():
            polys = [
                sp.expand(sum(c * sp.prod([x[i] ** e[i] for i in range(len(e))])
                              for e, c in poly))
                for poly in terms
            ]
            def run_gb(polys=polys, x=x):
                return sp.groebner(polys, *x, order="grevlex", modulus=P)
            measure(lib, "groebner_fp", {"variant": variant, "p": P}, base,
                    args.reps_scale, run_gb,
                    lambda G: f"sig={p51_basis_sig(G.polys, modulus=P)}",
                    "SymPy groebner over GF(p); canonical term signature",
                    setup=clear_cache)

    if enabled(args.only, "groebner_q"):
        fields = {
            "katsura3_q": (p51_katsura_q(3), sp.symbols("x0:4"), 2),
            "cyclic4_q": (p51_cyclic_q(4), sp.symbols("x0:4"), 2),
            "katsura4_q": (p51_katsura_q(4), sp.symbols("x0:5"), 1),
        }
        for variant, (terms, xs, base) in fields.items():
            polys = [
                sp.expand(sum(c * sp.prod([xs[i] ** e[i] for i in range(len(e))])
                              for e, c in poly))
                for poly in terms
            ]
            def run_gb(polys=polys, xs=xs):
                return sp.groebner(polys, *xs, order="grevlex", domain=sp.QQ)
            measure(lib, "groebner_q", {"variant": variant}, base,
                    args.reps_scale, run_gb,
                    lambda G: f"sig={p51_basis_sig(G.polys)}",
                    "SymPy groebner over QQ; canonical rational signature",
                    setup=clear_cache)

    # ---- Phase 5D.2: polynomial systems and the shared simplify corpus ----
    if enabled(args.only, "solve_poly_system"):
        x, y = sp.symbols("x y")
        us = sp.symbols("u0:4")
        system_cases = (
            ("katsura3",
             [p52_terms_expr(sp, t, us) for t in p52_katsura_std_terms(3)],
             us, p52_katsura_std_terms(3)),
            ("circle_hyperbola",
             [p52_terms_expr(sp, t, (x, y)) for t in P52_CIRCLE_HYPERBOLA],
             (x, y), P52_CIRCLE_HYPERBOLA),
        )
        for variant, polys, syms, terms in system_cases:

            def solve_system(polys=polys, syms=syms):
                sols = sp.solve(polys, list(syms), dict=True)
                raw = []
                for sol in sols:
                    coords = []
                    for v in syms:
                        if v not in sol:
                            raise ValueError(f"free variable {v} in solution")
                        coords.append(complex(sp.N(sol[v], 30)))
                    raw.append(coords)
                return raw

            measure(lib, "solve_poly_system", {"variant": variant}, 1,
                    args.reps_scale, solve_system,
                    lambda raw, terms=terms: p52_solution_checksum(raw, terms),
                    "SymPy solve over Q; n_real and flattened real "
                    "coordinates, 15 significant digits", setup=clear_cache)

    if enabled(args.only, "simplify_fast_10k"):
        def fast_simplify(e):
            # SymPy's generic simplify() is not a fast path: it costs
            # ~0.19 s per expression on this corpus (>30 min per pass).
            # expand+cancel is SymPy's bounded rational normal form.
            return sp.cancel(sp.expand(e))

        measure(lib, "simplify_fast_10k", dict(P52_CORPUS_PARAMS), 1,
                args.reps_scale,
                lambda: p52_sympy_simplify_checksum(sp, fast_simplify),
                lambda out: out,
                "SymPy expand+cancel over the shared SplitMix64 d6 corpus; "
                "corpus = FNV-1a 64 of the corpus file, nodes informational",
                setup=clear_cache)

    if enabled(args.only, "sym_matrix"):
        a, b, c, d, lam = sp.symbols("a b c d lambda")
        M = sp.Matrix([[a, 1, 0, 2], [1, b, 3, 0],
                       [0, 2, c, 1], [3, 0, 1, d]])
        rhs_vec = [a, 1, b, 2]
        vars4 = [a, b, c, d]
        vars5 = [a, b, c, d, lam]
        measure(lib, "sym_matrix", {"variant": "det_4x4"}, 5,
                args.reps_scale, lambda: M.det(),
                lambda out: f"det={p51_rational_sig(out, vars4)}",
                "SymPy exact determinant signature", setup=clear_cache)
        measure(lib, "sym_matrix", {"variant": "solve_4x4"}, 3,
                args.reps_scale,
                lambda: list(M.inv() * sp.Matrix(rhs_vec)),
                lambda out: "sol=" + "|".join(
                    p51_rational_sig(v, vars4) for v in out),
                "SymPy exact symbolic solve signature", setup=clear_cache)
        measure(lib, "sym_matrix", {"variant": "charpoly_4x4"}, 3,
                args.reps_scale, lambda: M.charpoly(lam).as_expr(),
                lambda out: f"cp={p51_rational_sig(out, vars5)}",
                "SymPy exact characteristic polynomial signature",
                setup=clear_cache)

    if enabled(args.only, "int_forms"):
        hnf_vals = []
        for i in range(8):
            for j in range(8):
                hnf_vals.append(10000 + i * 37 if i == j
                                else ((i * 17 + j * 31 + 5) % 97) - 48)
        A = sp.Matrix(8, 8, hnf_vals)
        def run_hnf(a=A):
            return p51_row_hnf([list(a.row(i)) for i in range(a.rows)])
        def cs_hnf(res):
            h, u = res
            detu = abs(sp.Matrix(u).det())
            ua = 1 if sp.Matrix(u) * A == sp.Matrix(h) else 0
            return f"h={p51_matrix_sig(h)};detu={detu};ua={ua}"
        measure(lib, "int_forms", {"variant": "hnf_8x8"}, 3,
                args.reps_scale, run_hnf, cs_hnf,
                "row HNF, U A = H, |det U| = 1")

        snf_vals = []
        for i in range(6):
            for j in range(6):
                snf_vals.append(((i * 53 + j * 29 + 11) % 211) - 105)
        S = sp.Matrix(6, 6, snf_vals)
        from sympy.matrices.normalforms import smith_normal_form as _snf
        def run_snf(a=S):
            return _snf(a)
        measure(lib, "int_forms", {"variant": "snf_6x6"}, 3,
                args.reps_scale, run_snf,
                lambda s: "s=" + ",".join(
                    str(s[i, i]) for i in range(min(s.rows, s.cols))) +
                f";rank={min(s.rows, s.cols)}",
                "SymPy Smith normal form diagonal")

        lll_vals = []
        for i in range(10):
            for j in range(10):
                lll_vals.append(0 if j > i else
                                (1_000_000 + i * 1237 if i == j
                                 else ((i * 37 + j * 11) % 17) - 8))
        B = sp.Matrix(10, 10, lll_vals)
        def run_lll(b=B):
            return b.lll(delta=sp.Rational(3, 4))
        def cs_lll(bp):
            inv = p51_lll_invariants(B, bp)
            return ";".join(f"{k}={v}" for k, v in inv.items())
        measure(lib, "int_forms", {"variant": "lll_10x10"}, 3,
                args.reps_scale, run_lll, cs_lll,
                "LLL invariants: determinant preserved, size-reduced, Lovász")

def run_symengine(args) -> None:
    import symengine as se

    def se_terms(e):
        return len(e.args) if type(e).__name__ == "Add" else 1

    lib = "symengine"
    if enabled(args.only, "bigint_mul"):
        for bits, base in ((1024, 20), (16384, 10), (131072, 5)):
            a = se.Integer(big_int(bits, 0x1234_5678))
            b = se.Integer(big_int(bits, 0x9ABC_DEF0))
            measure(lib, "bigint_mul", {"bits": bits}, base, args.reps_scale,
                    lambda a=a, b=b: a * b,
                    lambda c: int(c).bit_length(), "SymEngine Integer")
    if enabled(args.only, "bigint_gcd"):
        emit_skip(lib, "bigint_gcd", {"bits": 1024},
                  "SymEngine Python bindings do not expose gcd")
    if enabled(args.only, "expr_build_sum"):
        x, y = se.symbols("x y")
        for n, base in ((256, 20), (2048, 5), (8192, 1)):
            terms = [se.Integer(i) * x ** i * y ** i for i in range(1, n + 1)]
            measure(lib, "expr_build_sum", {"terms": n}, base,
                    args.reps_scale, lambda terms=terms: se.Add(*terms),
                    lambda e: f"{n}", "SymEngine Add over prebuilt terms")
    if enabled(args.only, "fateman_z"):
        x, y, z, t = se.symbols("x y z t")
        for d, base in ((8, 5), (10, 5), (12, 2), (14, 2)):
            f = se.expand((1 + x + y + z + t) ** d)
            terms = se_terms(f)
            measure(lib, "fateman_z", {"d": d, "in_terms": terms},
                    base, args.reps_scale,
                    lambda f=f: se.expand(f * (f + 1)),
                    se_terms, "SymEngine expand")
    if enabled(args.only, "univar_mul_z"):

        def lcg(state):
            return (state * 6364136223846793005
                    + 1442695040888963407) & M64

        x = se.Symbol("x")
        for length, base in ((100, 20), (500, 20), (2000, 5)):
            state = 0xC0FF_EE00
            ca, cb = [], []
            for _ in range(length):
                state = lcg(state)
                ca.append(((state >> 33) % 101) - 50)
                state = lcg(state)
                cb.append(((state >> 33) % 101) - 50)
            a = se.Integer(0)
            for c in reversed(ca):
                a = a * x + se.Integer(c)
            b = se.Integer(0)
            for c in reversed(cb):
                b = b * x + se.Integer(c)
            measure(lib, "univar_mul_z", {"len": length}, base,
                    args.reps_scale, lambda a=a, b=b: se.expand(a * b),
                    se_terms,
                    "SymEngine expand; same LCG coefficients as cross_bench.rs")

    if enabled(args.only, "fateman_zp"):
        fx, fy, fz, ft = se.symbols("x y z t")
        for d in (10, 15, 20):
            f = se.expand((1 + fx + fy + fz + ft) ** d)
            emit_skip(lib, "fateman_zp",
                      {"d": d, "p": P, "in_terms": se_terms(f)},
                      "SymEngine 0.15.0 Python wheel exposes no GF(p) "
                      "coefficient domain")
    if enabled(args.only, "sparse_mul_zp"):
        for terms in (1000, 4000):
            emit_skip(lib, "sparse_mul_zp",
                      {"vars": 3, "terms": terms, "p": P},
                      "SymEngine 0.15.0 Python wheel exposes no GF(p) "
                      "coefficient domain")
    if enabled(args.only, "gcd_zp"):
        gx, gy, gz = se.symbols("x y z")

        def gexpr(terms):
            return sum(c * gx ** e[0] * gy ** e[1] * gz ** e[2]
                       for e, c in terms)

        for label, gt, pt, qt in (
            ("small", G_SMALL, P_SMALL, Q_SMALL),
            ("medium", G_MEDIUM, P_MEDIUM, Q_MEDIUM),
        ):
            g = gexpr(gt)
            a = se.expand(g * gexpr(pt))
            b = se.expand(g * gexpr(qt))
            emit_skip(lib, "gcd_zp",
                      {"size": label, "vars": 3, "p": P,
                       "a_terms": se_terms(a), "b_terms": se_terms(b)},
                      "SymEngine 0.15.0 Python wheel exposes no GF(p) "
                      "coefficient domain")

    if enabled(args.only, "det_z"):
        for n, base in ((8, 10), (16, 5), (32, 2), (48, 1), (64, 1), (96, 1), (128, 1)):
            vals = dense_matrix(n, 0x5EED + n, True)
            m = se.DenseMatrix(n, n, vals)
            measure(lib, "det_z", {"n": n}, base, args.reps_scale,
                    lambda m=m: m.det(), lambda c: len(str(c)),
                    "SymEngine DenseMatrix.det")
    if enabled(args.only, "solve_q"):
        for n, base in ((8, 5), (16, 3), (32, 1), (64, 1)):
            vals = dense_matrix(n, 0xA11CE + n, True)
            a = se.DenseMatrix(n, n, vals)
            b = se.DenseMatrix(n, 1, rhs(n, 0xB0B + n))
            measure(lib, "solve_q", {"n": n, "rhs_cols": 1}, base,
                    args.reps_scale, lambda a=a, b=b: a.solve(b),
                    lambda x: f"true:{len(str(x[0]))}", "SymEngine solve")

    if enabled(args.only, "inv_z"):
        for n, base in ((16, 2), (32, 1)):
            vals = dense_matrix(n, 0x1A5 + n, True)
            m = se.DenseMatrix(n, n, vals)
            measure(lib, "inv_z", {"n": n}, base, args.reps_scale,
                    lambda m=m: m.inv(),
                    lambda x: str(sum(len(str(x[0, j])) for j in range(n))),
                    "SymEngine inverse")

    if enabled(args.only, "sym_matrix"):
        a, b, c, d, lam = se.symbols("a b c d lambda")
        M = se.DenseMatrix(4, 4, [a, 1, 0, 2, 1, b, 3, 0,
                                  0, 2, c, 1, 3, 0, 1, d])
        vars4 = (sp.Symbol("a"), sp.Symbol("b"), sp.Symbol("c"),
                 sp.Symbol("d"))
        vars5 = vars4 + (sp.Symbol("lambda"),)

        measure(lib, "sym_matrix", {"variant": "det_4x4"}, 5,
                args.reps_scale, lambda: M.det(),
                lambda out: f"det={p51_rational_sig(sp.sympify(out), vars4)}",
                "SymEngine exact determinant signature")

        rhs_gs = se.DenseMatrix(4, 1, [a, 1, b, 2])

        def cs_sym_solve(sol):
            return "sol=" + "|".join(
                p51_rational_sig(sp.sympify(v), vars4) for v in sol)

        measure(lib, "sym_matrix", {"variant": "solve_4x4"}, 3,
                args.reps_scale, lambda: M.solve(rhs_gs), cs_sym_solve,
                "SymEngine exact symbolic solve signature")

        eye = [[1 if i == j else 0 for j in range(4)] for i in range(4)]
        Ml = se.DenseMatrix(4, 4, [M[i, j] - lam * eye[i][j]
                                   for i in range(4) for j in range(4)])

        measure(lib, "sym_matrix", {"variant": "charpoly_4x4"}, 3,
                args.reps_scale, lambda: se.expand(Ml.det()),
                lambda out: f"cp={p51_rational_sig(sp.sympify(out), vars5)}",
                "SymEngine det(M - lambda I) signature (no charpoly API)")

    p51_skip_one(lib, args, "int_forms", P51_VARIANTS["int_forms"],
                 "SymEngine 0.15.0 Python wheel exposes no integer "
                 "HNF/SNF/LLL normal forms")
    p51_skip_one(lib, args, "groebner_fp", P51_VARIANTS["groebner_fp"],
                 "SymEngine 0.15.0 Python wheel exposes no Gröbner basis "
                 "engine")
    p51_skip_one(lib, args, "groebner_q", P51_VARIANTS["groebner_q"],
                 "SymEngine 0.15.0 Python wheel exposes no Gröbner basis "
                 "engine")
    p52_skip_systems(lib, args,
                     "SymEngine 0.15.0 solve() handles one univariate "
                     "equation; there is no multivariate polynomial-system "
                     "solver")

    # ---- Phase 5A/5B (catalog C8 only) ------------------------------
    if enabled(args.only, "solve_poly_higher"):
        # solve() exists only in symengine.lib.symengine_wrapper in 0.15
        # (not re-exported from symengine/__init__.py).
        from symengine.lib import symengine_wrapper as se_wrapper
        xs = se.Symbol("x")
        solve_cases = (
            ("cubic", xs ** 3 - 3 * xs - 1),
            ("quartic_factorable", xs ** 4 - 5 * xs ** 2 + 4),
            ("quartic_irreducible",
             xs ** 4 + xs ** 3 - 4 * xs ** 2 - 4 * xs + 1),
        )
        for variant, expr in solve_cases:

            def solve_real_roots(expr=expr):
                vals = []
                for r in se_wrapper.solve(expr, xs).args:
                    c = complex(r.evalf(30))
                    if abs(c.imag) > 1e-8:
                        raise ValueError(f"non-real root {r}")
                    vals.append(c.real)
                return sorted(vals)

            def cs_solve(vals):
                return ";".join([f"n={len(vals)}"]
                                + [f"r{i}={'%.12f' % v}"
                                   for i, v in enumerate(vals)])

            measure(lib, "solve_poly_higher", {"variant": variant, "p": 0},
                    5, args.reps_scale, solve_real_roots, cs_solve,
                    "SymEngine solve (0.15 wrapper) + evalf(30), roots "
                    "sorted ascending")

    p5_skip_params(lib, args, "factor_fp",
                   [{"variant": v, "p": p} for v, p, _ in P5_FACTOR_FP],
                   "SymEngine 0.15.0 Python bindings expose no polynomial "
                   "factorisation over GF(p)")
    p5_skip_case(lib, args, "factor_z", [f[0] for f in P5_FACTOR_Z],
                 "SymEngine 0.15.0 Python bindings expose no polynomial "
                 "factorisation over Z")
    p5_skip_case(lib, args, "factor_mpoly", P5_FACTOR_MPOLY_VARIANTS,
                 "SymEngine 0.15.0 Python bindings expose no multivariate "
                 "polynomial factorisation")
    p5_skip_case(lib, args, "resultant_z", P5_RESULTANT_VARIANTS,
                 "SymEngine 0.15.0 Python bindings expose no resultant")
    p5_skip_case(lib, args, "discriminant_z",
                 [d[0] for d in P5_DISCRIMINANT_Z],
                 "SymEngine 0.15.0 Python bindings expose no polynomial "
                 "discriminant")
    p5_skip_case(lib, args, "isolate_real_roots",
                 [f[0] for f in P5_ISOLATE],
                 "SymEngine 0.15.0 Python bindings expose no real-root "
                 "isolation")
    p5_skip_case(lib, args, "numerical_roots",
                 [f[0] for f in P5_NUMERICAL_ROOTS],
                 "SymEngine 0.15.0 Python bindings expose no numerical "
                 "root finder")
    p5_skip_case(lib, args, "solve_inequality", P5_INEQUALITY_VARIANTS,
                 "SymEngine 0.15.0 Python bindings expose no inequality "
                 "solver")
    p5_skip_case(lib, args, "rules_factor_expr", P5_FACTOR_EXPR_VARIANTS,
                 "SymEngine 0.15.0 factor() factorises integers, not "
                 "expressions (it raises \"Integer required\")")
    p5_skip_case(lib, args, "rules_apart", P5_APART_VARIANTS,
                 "SymEngine 0.15.0 Python bindings expose no apart()")
    p5_skip_case(lib, args, "rules_collect", P5_COLLECT_VARIANTS,
                 "SymEngine 0.15.0 Python bindings expose no collect()")
    p5_skip_case(lib, args, "rules_together", P5_TOGETHER_VARIANTS,
                 "SymEngine 0.15.0 Python bindings expose no together()")
    p5_skip_case(lib, args, "rules_refine", P5_REFINE_VARIANTS,
                 "SymEngine 0.15.0 Python bindings expose no assumptions/"
                 "refine layer")
    if enabled(args.only, "simplify_fast_10k"):
        emit_skip(lib, "simplify_fast_10k", dict(P52_CORPUS_PARAMS),
                  "SymEngine 0.15.0 Python wheel exposes no simplify()/"
                  "rewrite engine")

    # ---- Phase 5C.1: series only (SymEngine has no limit/integrate/
    # summation front end in the Python bindings).
    if enabled(args.only, "calc_series"):
        x = se.Symbol("x")
        a, b = se.symbols("a b")
        series_cases = (
            ("exp_sin_12", 12, se.exp(se.sin(x)), None),
            ("tan_16", 16, se.tan(x), None),
            ("inv_sin_laurent_12", 12, 1 / se.sin(x), None),
            ("log_cos_12", 12, se.log(se.cos(x)), None),
            ("sqrt_1_plus_sin_10", 10, se.sqrt(1 + se.sin(x)), None),
            ("symbolic_param_8", 8, se.exp(a * x) * se.sin(b * x),
             None),
        )
        for variant, order, expr, _subs in series_cases:

            def run_series(expr=expr, order=order):
                # Two guard orders: the last relative-order coefficient is
                # otherwise computed from an under-resolved remainder (e.g.
                # csc x^11 at n=13 differs from the exact 1414477/653837184000).
                return se.series(expr, x, 0, order + 2)

            measure(lib, "calc_series", {"variant": variant}, 1,
                    args.reps_scale, run_series,
                    lambda out, order=order, variant=variant:
                    p5c_se_series_checksum(se, out, x, variant, order),
                    "SymEngine series at order+2; terms below the requested "
                    "order; exact coefficients and 3-point evaluations")

    p5c_skip_case(lib, args, "calc_limit", P5C_LIMIT_VARIANTS,
                 "SymEngine Python bindings expose no limit/gruntz API")
    p5c_skip_case(lib, args, "calc_integrate", P5C_INTEGRATE_VARIANTS,
                 "SymEngine Python bindings expose no symbolic integrate API")
    p5c_skip_case(lib, args, "calc_sum", P5C_SUM_VARIANTS,
                 "SymEngine Python bindings expose no summation/Gosper API")

    run_p4_symengine(args)


# ----------------------------------------------------------------------
# GinacSym (GiNaC + FLINT; Cython bindings)
# ----------------------------------------------------------------------

def ginac_asc(gs, var, coeffs):
    """Ex for the ascending coefficient list `coeffs` (c0 + c1*x + ...)."""
    out = gs.Ex(0)
    for c in reversed(coeffs):
        out = out * var + gs.Ex(int(c))
    return out


def ginac_sp(gs, value):
    """SymPy view of a ginacsympy Ex.

    Checksums are read off the object the library returned (its printed
    form), then canonicalised with SymPy exactly like the SymEngine series
    leg does through ``p5c_se_series_checksum``. No mathematics is redone
    here: factor multiplicities, degrees and evaluations all come from
    ginac's own result tree. ``gs.expand`` returns an expression sequence
    (``lst``); its SymPy view is the sum of that sequence.
    """
    if type(value).__name__ == "lst":
        value = sum(value)
    return sp.sympify(str(value))


def ginac_factors(gs, factored):
    """(unit, [(base, multiplicity)]) of a ginac factor() result."""
    parsed = ginac_sp(gs, factored)
    unit = sp.Integer(1)
    factors = []
    for f in sp.Mul.make_args(parsed):
        if f.is_Number:
            unit = unit * f
            continue
        if f.is_Pow and f.exp.is_Integer and f.exp > 0:
            factors.append((f.base, int(f.exp)))
        else:
            factors.append((f, 1))
    return unit, factors


def run_ginacsym(args) -> None:
    import ginacsympy as gs

    lib = "ginacsym"
    if hasattr(sys, "set_int_max_str_digits"):
        # ginac bignums are constructed from decimal strings.
        sys.set_int_max_str_digits(0)

    # ---- Phase 4: expression building and matrix ops -------------------
    if enabled(args.only, "expr_build_sum"):
        x, y = gs.symbol("x"), gs.symbol("y")
        for n, base in ((256, 10), (2048, 3), (8192, 1)):
            terms = [gs.Ex(i) * x ** i * y ** i for i in range(1, n + 1)]
            measure(lib, "expr_build_sum", {"terms": n}, base,
                    args.reps_scale, lambda terms=terms: sum(terms),
                    lambda e: f"{n}:{e.nops()}",
                    "GinacSym Add over prebuilt terms")

    # ---- Phase 5D.2 D-A: big-integer and polynomial multiplication -----
    if enabled(args.only, "bigint_mul"):
        for bits, base in ((1024, 20), (16384, 10), (131072, 5)):
            a = gs.Ex(str(big_int(bits, 0x1234_5678)))
            b = gs.Ex(str(big_int(bits, 0x9ABC_DEF0)))
            measure(lib, "bigint_mul", {"bits": bits}, base, args.reps_scale,
                    lambda a=a, b=b: a * b,
                    lambda c: len(str(c)),
                    "Ginac numeric bignum (CLN); decimal digit count as in "
                    "cross_bench.rs")

    if enabled(args.only, "univar_mul_z"):

        def lcg(state):
            return (state * 6364136223846793005
                    + 1442695040888963407) & M64

        x = gs.symbol("x")
        for length, base in ((100, 20), (500, 20), (2000, 5)):
            state = 0xC0FF_EE00
            ca, cb = [], []
            for _ in range(length):
                state = lcg(state)
                ca.append(((state >> 33) % 101) - 50)
                state = lcg(state)
                cb.append(((state >> 33) % 101) - 50)
            a = ginac_asc(gs, x, ca)
            b = ginac_asc(gs, x, cb)
            measure(lib, "univar_mul_z", {"len": length}, base,
                    args.reps_scale, lambda a=a, b=b: gs.expand(a * b),
                    lambda h: str(h.nops()),
                    "GinacSym expand; same LCG coefficients as cross_bench.rs")

    if enabled(args.only, "fateman_z"):
        x, y, z, t = (gs.symbol(n) for n in ("x", "y", "z", "t"))
        for d, base in ((8, 5), (10, 5), (12, 2), (14, 2)):
            f = gs.expand((1 + x + y + z + t) ** d)
            fp1 = f + 1
            measure(lib, "fateman_z", {"d": d, "in_terms": f.nops()},
                    base, args.reps_scale,
                    lambda f=f, fp1=fp1: gs.expand(f * fp1),
                    lambda h: str(h.nops()), "GinacSym expand")

    if enabled(args.only, "fateman_zp"):
        fx, fy, fz, ft = (gs.symbol(n) for n in ("x", "y", "z", "t"))
        for d in (10, 15, 20):
            f = gs.expand((1 + fx + fy + fz + ft) ** d)
            emit_skip(lib, "fateman_zp",
                      {"d": d, "p": P, "in_terms": f.nops()},
                      "ginacsympy has no GF(p) coefficient domain; only exact "
                      "integer/rational arithmetic is exposed")
    if enabled(args.only, "sparse_mul_zp"):
        for terms in (1000, 4000):
            emit_skip(lib, "sparse_mul_zp",
                      {"vars": 3, "terms": terms, "p": P},
                      "ginacsympy has no GF(p) coefficient domain; only exact "
                      "integer/rational arithmetic is exposed")

    # ---- Phase 5D.2 D-B: polynomial algorithms -------------------------
    p5_skip_params(lib, args, "factor_fp",
                   [{"variant": v, "p": p} for v, p, _ in P5_FACTOR_FP],
                   "ginacsympy factor() is GiNaC's integer/rational "
                   "factorisation; there is no GF(p) domain")

    x = gs.symbol("x")
    # ginac's factor() picks the sign distribution of its factors from an
    # iteration over hash-ordered containers, so `unit` and the per-factor
    # evaluations differ between processes on the same input (observed for
    # non_monic_prod: unit=1 with evals=25,29,37,486,1051 and unit=-1 with
    # evals=-486,-29,25,37,1051; both products are exact). No reproducible
    # checksum exists, so factor_z/factor_mpoly are skipped with the
    # evidence instead of recording a coin flip.
    p5_skip_case(lib, args, "factor_z", [f[0] for f in P5_FACTOR_Z],
                 "ginac's factor() sign distribution is nondeterministic "
                 "across processes (unit=1 evals=25,29,37,486,1051 vs "
                 "unit=-1 evals=-486,-29,25,37,1051 for non_monic_prod); "
                 "the products are exact but no reproducible unit/evals "
                 "checksum exists")
    p5_skip_case(lib, args, "factor_mpoly", P5_FACTOR_MPOLY_VARIANTS,
                 "ginac's factor() sign distribution is nondeterministic "
                 "across processes (the leading sign and the negated factor "
                 "swap for bivar_deg6/trivar_lcc); the products are exact "
                 "but no reproducible unit/evals checksum exists")

    if enabled(args.only, "gcd_z") or enabled(args.only, "gcd_zp"):
        gx, gy, gz = (gs.symbol(n) for n in ("x", "y", "z"))

        def gexpr(terms):
            return sum(c * gx ** e[0] * gy ** e[1] * gz ** e[2]
                       for e, c in terms)

        for label, gt, pt, qt in (
            ("small", G_SMALL, P_SMALL, Q_SMALL),
            ("medium", G_MEDIUM, P_MEDIUM, Q_MEDIUM),
        ):
            g = gexpr(gt)
            a = sum(gs.expand(g * gexpr(pt)))
            b = sum(gs.expand(g * gexpr(qt)))
            a_terms, b_terms = a.nops(), b.nops()
            reason = ("ginacsympy.gcd returns 1 for gcd(G*P, G*Q) on both "
                      "fixtures while gcd(X, X) = X, so no gcd value can be "
                      "read from the library")
            if enabled(args.only, "gcd_z"):
                emit_skip(lib, "gcd_z",
                          {"size": label, "vars": 3, "a_terms": a_terms,
                           "b_terms": b_terms}, reason)
            if enabled(args.only, "gcd_zp"):
                emit_skip(lib, "gcd_zp",
                          {"size": label, "vars": 3, "p": P,
                           "a_terms": a_terms, "b_terms": b_terms},
                          "ginacsympy has no GF(p) coefficient domain")

    if enabled(args.only, "resultant_z"):
        uf = ginac_asc(gs, x, P5_RESULTANT_F)
        ug = ginac_asc(gs, x, P5_RESULTANT_G)

        def cs_resultant_univar(res):
            res = int(str(res))
            return (f"sign={p5_sign(res)};bits={abs(res).bit_length()};"
                    f"modp={res % P5_P};res={res}")

        measure(lib, "resultant_z", {"variant": "univar_deg8", "p": 0}, 3,
                args.reps_scale, lambda: gs.resultant(uf, ug, x),
                cs_resultant_univar, "GinacSym resultant (univariate Z)")

        rx, ry = gs.symbol("x"), gs.symbol("y")
        bf = rx ** 5 + rx ** 3 * ry ** 2 - 2 * rx * ry ** 4 + ry ** 5 \
            + rx ** 2 + 3 * ry - 1
        bg = rx ** 4 * ry + 2 * rx ** 3 - rx * ry ** 3 + ry ** 4 \
            + rx * ry - 2

        def cs_resultant_bivar(res):
            poly_y = sp.Poly(sp.expand(ginac_sp(gs, res)), sp.Symbol("y"))
            bits = max((abs(int(c)).bit_length()
                        for c in poly_y.all_coeffs()), default=0)
            return (f"deg={poly_y.degree()};bits={bits};"
                    f"eval5={int(poly_y.eval(5))};"
                    f"n_terms={len(poly_y.terms())}")

        measure(lib, "resultant_z", {"variant": "bivar_deg5", "p": 0}, 3,
                args.reps_scale, lambda: gs.resultant(bf, bg, rx),
                cs_resultant_bivar, "GinacSym resultant (bivariate Z, elim x)")

    p5_skip_case(lib, args, "discriminant_z",
                 [d[0] for d in P5_DISCRIMINANT_Z],
                 "ginacsympy exposes no polynomial discriminant")
    p5_skip_case(lib, args, "isolate_real_roots",
                 [f[0] for f in P5_ISOLATE],
                 "ginacsympy exposes no real-root isolation")
    p5_skip_case(lib, args, "numerical_roots",
                 [f[0] for f in P5_NUMERICAL_ROOTS],
                 "ginacsympy exposes fsolve (one root in a numeric bracket) "
                 "but no all-roots numerical solver")
    p5_skip_case(lib, args, "solve_poly_higher", P5_SOLVE_VARIANTS,
                 "ginacsympy.solve returns an empty solution list for every "
                 "input tested (2*x-6, x^2-1, x^4-5x^2+4 and the Katsura "
                 "system); only the linear lsolve front end works")

    # ---- Phase 5D.1/5D.2 D-D: exact matrices ---------------------------
    if enabled(args.only, "det_z"):
        for n, base in ((8, 20), (16, 10), (32, 5), (48, 3), (64, 2),
                        (96, 2), (128, 2)):
            vals = dense_matrix(n, 0x5EED + n, True)
            m = gs.matrix([vals[i * n:(i + 1) * n] for i in range(n)])
            measure(lib, "det_z", {"n": n}, base, args.reps_scale,
                    lambda m=m: m.determinant(),
                    lambda d: str(len(str(d))), "GinacSym matrix determinant")

    if enabled(args.only, "solve_q"):
        for n, base in ((8, 5), (16, 5), (32, 3), (64, 1)):
            vals = dense_matrix(n, 0xA11CE + n, True)
            m = gs.matrix([vals[i * n:(i + 1) * n] for i in range(n)])
            b = rhs(n, 0xB0B + n)
            vs = [gs.symbol(f"v{i}") for i in range(n)]
            eqs = []
            for i in range(n):
                e = gs.Ex(0)
                for j in range(n):
                    e = e + m[i, j] * vs[j]
                eqs.append(e - gs.Ex(b[i]))
            measure(lib, "solve_q", {"n": n, "rhs_cols": 1}, base,
                    args.reps_scale, lambda eqs=eqs, vs=vs: gs.lsolve(eqs, vs),
                    lambda r: "true:" + str(len(str(r[0].rhs()))),
                    "GinacSym lsolve")

    if enabled(args.only, "sym_matrix"):
        a, b, c, d = (gs.symbol(n) for n in ("a", "b", "c", "d"))
        # `lambda` is a Python keyword, so the ginac symbol is called `lam`;
        # p51_rational_sig only depends on the variable positions.
        lam = gs.symbol("lam")
        M = gs.matrix([[a, 1, 0, 2], [1, b, 3, 0],
                       [0, 2, c, 1], [3, 0, 1, d]])
        vars4 = (sp.Symbol("a"), sp.Symbol("b"), sp.Symbol("c"),
                 sp.Symbol("d"))
        vars5 = vars4 + (sp.Symbol("lam"),)

        measure(lib, "sym_matrix", {"variant": "det_4x4"}, 5,
                args.reps_scale, lambda: M.determinant(),
                lambda out: f"det={p51_rational_sig(ginac_sp(gs, out), vars4)}",
                "GinacSym exact determinant signature")

        rhs_gs = gs.matrix([[a], [1], [b], [2]])

        def sym_solve():
            # ginac's matrix `*` builds a symbolic Mul, so accumulate the
            # inverse-times-rhs product from the returned matrix entries.
            inv = M.inverse()
            return [sum(inv[i, j] * rhs_gs[j, 0] for j in range(4))
                    for i in range(4)]

        def cs_sym_solve(sol):
            return "sol=" + "|".join(p51_rational_sig(ginac_sp(gs, v), vars4)
                                     for v in sol)

        measure(lib, "sym_matrix", {"variant": "solve_4x4"}, 3,
                args.reps_scale, sym_solve, cs_sym_solve,
                "GinacSym exact symbolic solve (inverse, then a 4x4 entry "
                "accumulation) signature")

        eye = [[1 if i == j else 0 for j in range(4)] for i in range(4)]
        Ml = gs.matrix([[M[i, j] - lam * eye[i][j] for j in range(4)]
                        for i in range(4)])

        measure(lib, "sym_matrix", {"variant": "charpoly_4x4"}, 3,
                args.reps_scale, lambda: Ml.determinant(),
                lambda out: f"cp={p51_rational_sig(ginac_sp(gs, out), vars5)}",
                "GinacSym det(M - lambda I) signature (no charpoly API)")

    p51_skip_one(lib, args, "int_forms", P51_VARIANTS["int_forms"],
                 "ginacsympy exposes no integer HNF/SNF/LLL normal forms")

    # ---- Phase 5D.2 D-E: expression rules ------------------------------
    if enabled(args.only, "rules_expand"):
        rx, ry, rz = (gs.symbol(n) for n in ("x", "y", "z"))
        base_expr = 1 + rx + ry + rz
        for d, base in ((8, 10), (12, 3)):
            expr = base_expr ** d

            def cs_expand(out):
                parsed = ginac_sp(gs, out)
                return (f"{p4_sympy_checksum(sp, parsed, P4_POINTS_3)}"
                        f";ops={sp.count_ops(parsed)}"
                        f";terms={p4_sympy_terms(parsed)}")

            measure(lib, "rules_expand", {"d": d, "vars": 4}, base,
                    args.reps_scale, lambda expr=expr: gs.expand(expr),
                    cs_expand, "GinacSym expand")

    if enabled(args.only, "rules_cancel"):
        rx, ry, rz = (gs.symbol(n) for n in ("x", "y", "z"))
        g = rx ** 3 + ry ** 3 + rz ** 3 + 1
        p = rx ** 2 * ry + rz ** 2 + 3
        q = rx * ry ** 2 + rz ** 3 + 5
        expr = (p * g) / (q * g)

        def cs_cancel(out):
            parsed = ginac_sp(gs, out)
            return (f"{p4_sympy_checksum(sp, parsed, P4_POINTS_3)}"
                    f";ops={sp.count_ops(parsed)}"
                    f";terms={p4_sympy_terms(parsed)}")

        measure(lib, "rules_cancel", {"vars": 3, "deg": 6}, 1,
                args.reps_scale, lambda: expr.normal(), cs_cancel,
                "GinacSym normal() (cancels the common factor)")

    p5_skip_case(lib, args, "rules_apart", P5_APART_VARIANTS,
                 "ginacsympy.apart returns the input unchanged for both "
                 "fixtures (no partial-fraction decomposition)")

    if enabled(args.only, "rules_together"):
        rx = gs.symbol("x")
        expr = 1 / (rx - 1) + 1 / (rx + 1) + 1 / (rx - 2) \
            + rx / (rx ** 2 + 3)
        points = ({"x": 0.5}, {"x": 1.5}, {"x": 3.0})

        def cs_together(out):
            parsed = ginac_sp(gs, out)
            return (f"terms={p4_sympy_terms(parsed)};"
                    f"{p4_sympy_checksum(sp, parsed, points)}")

        measure(lib, "rules_together", {"variant": "four_terms", "p": 0}, 5,
                args.reps_scale, lambda: expr.normal(), cs_together,
                "GinacSym normal() over the four-term sum")

    if enabled(args.only, "rules_factor_expr"):
        rx, ry = gs.symbol("x"), gs.symbol("y")
        factor_cases = (
            ("x12_minus_1", rx ** 12 - 1),
            ("xy_squared_diff", (rx + ry) ** 2 * (rx - ry)),
        )
        for variant, expr in factor_cases:

            def cs_factor_expr(out):
                unit, factors = ginac_factors(gs, out)
                pairs = [(sp.Poly(b, sp.Symbol("x"), sp.Symbol("y"))
                          .total_degree(), m) for b, m in factors]
                val = int(ginac_sp(gs, out).subs({sp.Symbol("x"): 2,
                                                  sp.Symbol("y"): 3}))
                return (f"n_factors={len(pairs)};sig={p5_sig(sorted(pairs))};"
                        f"val={val};terms={p4_sympy_terms(ginac_sp(gs, out))}")

            measure(lib, "rules_factor_expr", {"variant": variant, "p": 0}, 5,
                    args.reps_scale, lambda expr=expr: gs.factor(expr),
                    cs_factor_expr, "GinacSym factor over the expression tree")

    if enabled(args.only, "trig_morrie"):
        for func in ("fu", "trigsimp"):
            emit_skip(lib, "trig_morrie", {"func": func},
                      "ginacsympy exposes no canonicaliser/trigsimp rule "
                      "engine (Simplify is a different algorithm, not "
                      "fu/trigsimp)")

    if enabled(args.only, "diff_nested"):
        rx, ry, rz = (gs.symbol(n) for n in ("x", "y", "z"))
        inner = gs.sin(rx * ry) + gs.log(1 + rx ** 2 + rz ** 2)
        expr = gs.exp(inner) / gs.sqrt(1 + gs.cos(ry * rz) ** 2)
        points = ({"x": 0.31, "y": 0.47, "z": 0.29},
                  {"x": 0.13, "y": -0.27, "z": 0.62})
        for order, base in ((1, 5), (2, 2)):

            def cs_diff(out, points=points):
                parsed = ginac_sp(gs, out)
                return (f"{p4_sympy_checksum(sp, parsed, points)}"
                        f";ops={sp.count_ops(parsed)}")

            measure(lib, "diff_nested", {"order": order, "var": "x"}, base,
                    args.reps_scale,
                    lambda order=order: gs.diff(expr, rx, order), cs_diff,
                    "GinacSym diff")

    if enabled(args.only, "jacobian_5var"):
        u, v, w, p, q = (gs.symbol(n) for n in ("u", "v", "w", "p", "q"))
        fs = [
            u * v + gs.sin(u * w) + gs.exp(gs.Ex(3) / 10 * p)
            - gs.log(q + 3) + w ** 3 + gs.tanh(u + q),
            gs.cos(u * v) + gs.sinh(w) + p ** 2 * q + 1 / (1 + q ** 2),
            gs.exp(-u ** 2) * gs.cos(p * q) + gs.log(2 + v ** 2),
            gs.sqrt(1 + u ** 2 + v ** 2) + gs.arctan(w * p) + q ** 3,
            gs.tanh(u * v * w) + gs.sin(p + q) + gs.exp(q / 5) + u ** 2,
        ]
        vars_ = (u, v, w, p, q)
        point = {"u": 0.37, "v": 0.83, "w": 1.21, "p": 0.64, "q": 0.52}

        def jac():
            return [[gs.diff(f, var) for var in vars_] for f in fs]

        def cs_jac(jac_entries):
            vals = []
            ops = 0
            for row in jac_entries:
                for entry in row:
                    parsed = ginac_sp(gs, entry)
                    vals.append(float(sp.N(parsed.subs(point), 20)))
                    ops += sp.count_ops(parsed)
            body = ";".join(f"j{i}={v:.12e}" for i, v in enumerate(vals))
            return f"{body};ops={ops}"

        measure(lib, "jacobian_5var", {"vars": 5, "entries": 25}, 5,
                args.reps_scale, jac, cs_jac, "GinacSym entrywise diff")

    if enabled(args.only, "simplify_fast_10k"):
        emit_skip(lib, "simplify_fast_10k", dict(P52_CORPUS_PARAMS),
                  "ginacsympy.simplify segfaults (SIGSEGV) partway through "
                  "the 10,000-expression corpus; the crash point is not "
                  "deterministic (observed between expressions 400 and 600, "
                  "single-expression replays of the same inputs succeed), so "
                  "no full-corpus timing can be produced")

    # ---- Phase 5D.2 D-F: calculus --------------------------------------
    if enabled(args.only, "calc_series"):
        rx = gs.symbol("x")
        a, b = gs.symbol("a"), gs.symbol("b")
        series_cases = (
            ("exp_sin_12", 12, gs.exp(gs.sin(rx)), None),
            ("tan_16", 16, gs.tan(rx), None),
            ("inv_sin_laurent_12", 12, 1 / gs.sin(rx), None),
            ("log_cos_12", 12, gs.log(gs.cos(rx)), None),
            ("sqrt_1_plus_sin_10", 10, gs.sqrt(1 + gs.sin(rx)), None),
            ("symbolic_param_8", 8, gs.exp(a * rx) * gs.sin(b * rx),
             {sp.Symbol("a"): sp.Rational(17, 10),
              sp.Symbol("b"): sp.Rational(9, 10)}),
        )
        for variant, order, expr, subs in series_cases:

            def cs_series(out, subs=subs, order=order):
                parsed = ginac_sp(gs, out)
                trunc = parsed.removeO() if parsed.has(sp.Order) else parsed
                return p5c_series_checksum(sp, trunc, sp.Symbol("x"), subs,
                                           P5C_SERIES_POINTS, order)

            measure(lib, "calc_series", {"variant": variant}, 5,
                    args.reps_scale,
                    lambda expr=expr, order=order: gs.series(expr, rx, order),
                    cs_series,
                    "GinacSym series; exact coefficients and 3-point evals")

    if enabled(args.only, "calc_limit"):
        rx = gs.symbol("x")
        limit_cases = (
            ("sin_over_x", gs.sin(rx) / rx, gs.Ex(0)),
            ("tan_minus_sin", (gs.tan(rx) - gs.sin(rx)) / rx ** 3, gs.Ex(0)),
            ("euler_e", (1 + 1 / rx) ** rx, gs.Infinity),
            ("gruntz_exp_ratio",
             gs.exp(rx + gs.exp(-rx)) - gs.exp(rx), gs.Infinity),
            ("x_log_x", rx * gs.log(rx), gs.Ex(0)),
        )
        def cs_limit(out):
            parsed = ginac_sp(gs, out)
            try:
                return p5c_limit_checksum(sp, parsed)
            except (TypeError, ValueError):
                return "v0=inert"

        for variant, expr, point in limit_cases:
            if variant != "euler_e":
                # GinacSym's limit() is a substitution-based front end: for
                # the 0/0 cases it returns 0 instead of the series/L'Hopital
                # value, and it leaves the exp/log cases unevaluated.  Probed
                # directly against ginacsympy for dir="+-", "+" and "-":
                #   sin(x)/x              -> 0  (true limit 1)
                #   (tan(x)-sin(x))/x^3   -> 0  (true limit 1/2)
                #   exp(x+exp(-x))-exp(x) -> unevaluated Limit at oo (true 0)
                #   x*log(x) at 0         -> x*-Infinity                (true 0)
                # Only (1+1/x)^x at oo is computed (exp(1)).  An exact skip is
                # recorded instead of a wrong measurement.
                emit_skip(lib, "calc_limit", {"variant": variant},
                          "ginacsympy.limit is substitution-based: it returns "
                          "0 for sin(x)/x and (tan(x)-sin(x))/x^3 at x=0 in "
                          "all directions dir=+-/+/- (true limits 1 and 1/2), "
                          "leaves exp(x+exp(-x))-exp(x) an unevaluated Limit "
                          "at oo and returns -Infinity*x for x*log(x) at 0 "
                          "(true limits are 0 and 0); no series-based limit "
                          "entry point is exposed")
                continue
            measure(lib, "calc_limit", {"variant": variant}, 5,
                    args.reps_scale,
                    lambda expr=expr, point=point: gs.limit(expr, rx, point),
                    cs_limit,
                    "ginacsympy limit (substitution front end; unevaluated "
                    "limits are reported as inert)")

    p5c_skip_case(lib, args, "calc_integrate", P5C_INTEGRATE_VARIANTS,
                  "ginacsympy.integrate is not an antiderivative: x^2 maps to "
                  "x^3 (the 1/(n+1) factor is missing) and products keep only "
                  "the boundary term, so no integral checksum can be formed")
    p5c_skip_case(lib, args, "calc_sum", P5C_SUM_VARIANTS,
                  "ginacsympy exposes no summation/Gosper API")

    p51_skip_one(lib, args, "groebner_fp", P51_VARIANTS["groebner_fp"],
                 "ginacsympy exposes no Gröbner basis engine")
    p51_skip_one(lib, args, "groebner_q", P51_VARIANTS["groebner_q"],
                 "ginacsympy exposes no Gröbner basis engine")
    p52_skip_systems(lib, args,
                     "ginacsympy.solve returns an empty solution list for "
                     "every input tested, including the Katsura system")

    if enabled(args.only, "inv_z"):
        for n, base in ((16, 3), (32, 1)):
            vals = dense_matrix(n, 0x1A5 + n, True)
            m = gs.matrix([vals[i * n:(i + 1) * n] for i in range(n)])
            measure(lib, "inv_z", {"n": n}, base, args.reps_scale,
                    lambda m=m: m.inverse(),
                    lambda x: str(sum(len(str(x[0, j])) for j in range(n))),
                    "GinacSym inverse")

    if enabled(args.only, "rank_z"):
        rows, cols = 32, 48
        vals = matrix_rect(rows, cols, 0xBEEF + rows, True)
        m = gs.matrix([vals[i * cols:(i + 1) * cols] for i in range(rows)])
        measure(lib, "rank_z", {"rows": rows, "cols": cols}, 2,
                args.reps_scale, lambda m=m: m.rank(),
                lambda r: str(r), "GinacSym rank")


# ----------------------------------------------------------------------
# Phase 4: zym-rules / zym-jit parity suites
#
# Every case emits the same deterministic checksum keys as
# ``examples/cross_bench.rs`` (``v0=...``, ``re0=...``, ``j0=...``) so
# ``verify_p4.py`` can compare the libraries numerically.
# ----------------------------------------------------------------------

P4_POINTS_2 = ({"x": 0.37, "y": 0.83}, {"x": 1.11, "y": -0.41})
P4_POINTS_3 = (
    {"x": 0.21, "y": 0.34, "z": 0.47},
    {"x": -0.53, "y": 0.17, "z": 0.61},
    {"x": 1.3, "y": 0.9, "z": -0.7},
)


def _p4_fmt(values):
    return ";".join(f"v{i}={float(v):.12e}" for i, v in enumerate(values))


def p4_sympy_eval(sp, expr, subs):
    return float(sp.N(expr.subs(subs), 20))


def p4_sympy_checksum(sp, expr, points):
    return _p4_fmt(p4_sympy_eval(sp, expr, p) for p in points)


def p4_sympy_terms(expr):
    return len(expr.args) if getattr(expr, "is_Add", False) else 1


def p4_sympy_roots_checksum(sp, roots):
    vals = []
    for root in roots:
        try:
            vals.append(float(sp.N(root, 20)))
        except Exception:  # noqa: BLE001 - non-numeric root
            continue
    vals.sort()
    return f"n={len(vals)};" + ";".join(f"v{i}={v:.12e}" for i, v in enumerate(vals))


def p4_se_checksum(expr, points):
    vals = []
    for p in points:
        vals.append(float(expr.subs(p)))
    return _p4_fmt(vals)


def p4_se_roots_checksum(roots):
    vals = []
    for root in roots:
        try:
            vals.append(float(root))
        except Exception:  # noqa: BLE001
            continue
    vals.sort()
    return f"n={len(vals)};" + ";".join(f"v{i}={v:.12e}" for i, v in enumerate(vals))


def p4_complex_checksum(vals):
    n = len(vals)
    first = vals[0] if n else 0j
    mid = vals[n // 2] if n else 0j
    last = vals[-1] if n else 0j
    magsum = sum(abs(z) for z in vals)
    return (
        f"re0={first.real:.12e};im0={first.imag:.12e};"
        f"rem={mid.real:.12e};imm={mid.imag:.12e};"
        f"rel={last.real:.12e};iml={last.imag:.12e};"
        f"magsum={magsum:.12e}"
    )


def p4_medium_expr_sympy(sp, x, y):
    x2, x3, y2 = x ** 2, x ** 3, y ** 2
    poly = 3 * x3 - 2 * x2 + 5 * x + 7 * y2 + 11
    trig = sp.sin(x)
    trig2 = sp.cos(x * y)
    trig3 = sp.tan(sp.sin(x))
    e = sp.exp(-y2)
    l = sp.log(1 + x2)
    sq = sp.sqrt(1 + y2)
    at = sp.atan(x * y)
    th = sp.tanh(x + y ** 3)
    ab = sp.Abs(x * y2)
    quad = trig * trig2 + trig3 * e + l * sq
    extra = at * th + ab * 2 + trig ** 2
    return poly + quad + extra


def p4_large_dag_sympy(sp):
    vars_ = sp.symbols("v0:6")
    monomials = []

    def walk(i, remaining, factors):
        if i == len(vars_) - 1:
            fs = factors + [vars_[i]] * remaining
            if fs:
                monomials.append(sp.Mul(*fs))
            return
        for e in range(remaining + 1):
            walk(i + 1, remaining - e, factors + [vars_[i]] * e)

    walk(0, 5, [])
    poly = sp.Add(*monomials)
    shared = vars_[0] + vars_[1]
    parts = [poly] + [
        shared + sp.Integer(i + 2) * vars_[i % 6] for i in range(300)
    ]
    return vars_, sp.Add(*parts)


def p4_pair_scan_sympy(sp, expr, x, y):
    """Same hash-pair algorithm as zym's ``ac_pair_scan``."""
    c_, a_, b_ = sp.Wild("c"), sp.Wild("a"), sp.Wild("b")
    pat = c_ * sp.sin(a_) * sp.cos(b_)
    terms = list(expr.args) if expr.is_Add else [expr]
    keys = [None] * len(terms)
    by_key = {}
    for i, term in enumerate(terms):
        m = term.match(pat)
        if m:
            key = (m[c_], m[a_], m[b_])
            keys[i] = key
            by_key.setdefault(key, []).append(i)
    used = [False] * len(terms)
    out = []
    hits = 0
    for i, term in enumerate(terms):
        if used[i]:
            continue
        key = keys[i]
        if key is not None:
            c, a, b = key
            partner = next(
                (j for j in by_key.get((c, b, a), []) if j != i and not used[j]),
                None,
            )
            if partner is not None:
                used[i] = used[partner] = True
                hits += 1
                out.append(c * sp.sin(a + b))
                continue
        used[i] = True
        out.append(term)
    return sp.Add(*out), hits


def p4_bode_den_sympy(sp, n):
    s = sp.Symbol("s")
    d = [sp.Integer(1), s + 1]
    for _ in range(2, n + 1):
        d.append(sp.expand((s + 2) * d[-1] - d[-2]))
    return d[n]


def run_p4_sympy(args) -> None:
    import math

    import sympy as sp
    from sympy.core.cache import clear_cache
    from sympy.simplify.fu import fu

    lib = "sympy"

    if enabled(args.only, "trig_morrie"):
        x, y = sp.symbols("x y")
        expr = sp.cos(x) * sp.cos(2 * x) * sp.cos(4 * x) * sp.cos(8 * x)
        points = ({"x": 0.37}, {"x": 1.11})
        for name, fn, base in (("fu", fu, 30), ("trigsimp", sp.trigsimp, 10)):
            measure(
                lib, "trig_morrie", {"func": name}, base, args.reps_scale,
                lambda fn=fn: fn(expr),
                lambda r: f"{p4_sympy_checksum(sp, r, points)}"
                          f";ops={sp.count_ops(r)};terms={p4_sympy_terms(r)}",
                f"SymPy {name}", setup=clear_cache,
            )

    if enabled(args.only, "trig_nested"):
        x, y = sp.symbols("x y")
        nested = (
            (sp.sin(x) ** 2 + sp.cos(x) ** 2) ** 3
            + (sp.cos(x) * sp.cos(y) - sp.sin(x) * sp.sin(y))
            + sp.sin(2 * x) / (2 * sp.cos(x))
        )
        for name, fn, base in (
            ("fu", fu, 20), ("trigsimp", sp.trigsimp, 10),
            ("simplify", sp.simplify, 3),
        ):
            measure(
                lib, "trig_nested", {"func": name}, base, args.reps_scale,
                lambda fn=fn: fn(nested),
                lambda r: f"{p4_sympy_checksum(sp, r, P4_POINTS_2)}"
                          f";ops={sp.count_ops(r)};terms={p4_sympy_terms(r)}",
                f"SymPy {name}", setup=clear_cache,
            )

    if enabled(args.only, "trig_identities_batch"):
        x, y = sp.symbols("x y")
        idents = [
            sp.sin(x) ** 2 + sp.cos(x) ** 2,
            sp.sec(x) ** 2 - sp.tan(x) ** 2,
            sp.csc(x) ** 2 - sp.cot(x) ** 2,
            (sp.cos(x) - 1) * (sp.cos(x) + 1),
            sp.cos(x) * sp.cos(y) - sp.sin(x) * sp.sin(y),
            sp.sin(x) * sp.cos(y) + sp.cos(x) * sp.sin(y),
            sp.sin(2 * x) / (2 * sp.cos(x)),
            (sp.tan(x) + sp.tan(y)) / (1 - sp.tan(x) * sp.tan(y)),
            sp.sec(x) * sp.cos(x),
            sp.sin(sp.pi / 6),
        ]
        p1, p2 = P4_POINTS_2

        for name, fn, base in (("fu", fu, 20), ("trigsimp", sp.trigsimp, 5)):
            def batch(fn=fn):
                return [fn(e) for e in idents]

            def batch_checksum(outs):
                s1 = sum(p4_sympy_eval(sp, r, p1) for r in outs)
                s2 = sum(p4_sympy_eval(sp, r, p2) for r in outs)
                ops = sum(sp.count_ops(r) for r in outs)
                return f"v0={s1:.12e};v1={s2:.12e};ops={ops};n=10"

            measure(lib, "trig_identities_batch", {"func": name, "n": 10},
                    base, args.reps_scale, batch, batch_checksum,
                    f"SymPy {name} over 10 identities", setup=clear_cache)

    if enabled(args.only, "simplify_nontrig_fastskip"):
        x, y, z = sp.symbols("x y z")
        poly = sp.Add(*[
            sp.Integer(i + 1) * x ** i * y ** (i % 17) * z ** (i % 13)
            for i in range(500)
        ])
        points = (
            {"x": 0.5, "y": 0.3, "z": 0.7},
            {"x": -0.4, "y": 0.2, "z": 0.6},
        )
        for name, fn, base in (("fu", fu, 20), ("trigsimp", sp.trigsimp, 5)):
            measure(
                lib, "simplify_nontrig_fastskip",
                {"func": name, "terms": 500}, base, args.reps_scale,
                lambda fn=fn: fn(poly),
                lambda r: f"{p4_sympy_checksum(sp, r, points)}"
                          f";ops={sp.count_ops(r)};terms={p4_sympy_terms(r)}",
                f"SymPy {name} on 500 nontrig terms", setup=clear_cache,
            )

    if enabled(args.only, "rules_expand"):
        x, y, z = sp.symbols("x y z")
        for d, base in ((8, 10), (12, 3)):
            expr = (1 + x + y + z) ** d
            measure(
                lib, "rules_expand", {"d": d, "vars": 4}, base, args.reps_scale,
                lambda expr=expr: sp.expand(expr),
                lambda r: f"{p4_sympy_checksum(sp, r, P4_POINTS_3)}"
                          f";ops={sp.count_ops(r)};terms={p4_sympy_terms(r)}",
                "SymPy expand", setup=clear_cache,
            )

    if enabled(args.only, "rules_cancel"):
        x, y, z = sp.symbols("x y z")
        g = x ** 3 + y ** 3 + z ** 3 + 1
        p = x ** 2 * y + z ** 2 + 3
        q = x * y ** 2 + z ** 3 + 5
        expr = (p * g) / (q * g)
        measure(
            lib, "rules_cancel", {"vars": 3, "deg": 6}, 3, args.reps_scale,
            lambda: sp.cancel(expr),
            lambda r: f"{p4_sympy_checksum(sp, r, P4_POINTS_3)}"
                      f";ops={sp.count_ops(r)};terms={p4_sympy_terms(r)}",
            "SymPy cancel", setup=clear_cache,
        )

    if enabled(args.only, "ac_replace_sum"):
        x, y = sp.symbols("x y")
        hit_terms = []
        for i in range(500):
            a = x + sp.Rational(i + 1, 1000)
            c = sp.Integer(i + 2)
            hit_terms.append(c * sp.sin(a) * sp.cos(y))
            hit_terms.append(c * sp.cos(a) * sp.sin(y))
        hit_sum = sp.Add(*hit_terms)
        miss_sum = sp.Add(*[
            sp.Integer(i + 1) * sp.sin(x + sp.Rational(i + 1, 1000)) * sp.cos(y)
            for i in range(1000)
        ])
        for label, expr, expected, base in (
            ("hit", hit_sum, 500, 5), ("miss", miss_sum, 0, 3),
        ):
            measure(
                lib, "ac_replace_sum",
                {"rule": "pair", "terms": 1000, "hits": expected},
                base, args.reps_scale,
                lambda expr=expr: p4_pair_scan_sympy(sp, expr, x, y),
                lambda r: f"hits={r[1]};"
                          f"{p4_sympy_checksum(sp, r[0], P4_POINTS_2)}"
                          f";ops={sp.count_ops(r[0])}",
                "SymPy Wild c_*sin(a_)*cos(b_) scan",
                setup=clear_cache,
            )
        x_ = sp.Wild("x_")
        pow_pat_hit = sp.Add(*[
            sp.sin(x + sp.Rational(i + 1, 1000)) ** 2 for i in range(1000)
        ])
        pow_pat_miss = sp.Add(*[
            sp.cos(x + sp.Rational(i + 1, 1000)) ** 2 for i in range(1000)
        ])
        for expected, expr in ((1000, pow_pat_hit), (0, pow_pat_miss)):
            pow_points = ({"x": 0.37}, {"x": 1.11})
            measure(
                lib, "ac_replace_sum",
                {"rule": "pow", "terms": 1000, "hits": expected},
                3, args.reps_scale,
                lambda expr=expr: expr.replace(
                    sp.sin(x_) ** 2, 1 - sp.cos(x_) ** 2
                ),
                lambda r, expected=expected, pts=pow_points: (
                    f"hits={expected};{p4_sympy_checksum(sp, r, pts)}"
                    f";ops={sp.count_ops(r)}"
                ),
                "SymPy sin(x_)^2 -> 1 - cos(x_)^2",
                setup=clear_cache,
            )

    if enabled(args.only, "diff_nested"):
        x, y, z = sp.symbols("x y z")
        inner = sp.sin(x * y) + sp.log(1 + x ** 2 + z ** 2)
        expr = sp.exp(inner) / sp.sqrt(1 + sp.cos(y * z) ** 2)
        points = (
            {"x": 0.31, "y": 0.47, "z": 0.29},
            {"x": 0.13, "y": -0.27, "z": 0.62},
        )
        for order, base in ((1, 5), (2, 2)):
            measure(
                lib, "diff_nested", {"order": order, "var": "x"},
                base, args.reps_scale,
                lambda order=order: sp.diff(expr, x, order),
                lambda r: f"{p4_sympy_checksum(sp, r, points)}"
                          f";ops={sp.count_ops(r)}",
                "SymPy diff", setup=clear_cache,
            )

    if enabled(args.only, "jacobian_5var"):
        u, v, w, p, q = sp.symbols("u v w p q")
        fs = [
            u * v + sp.sin(u * w) + sp.exp(sp.Rational(3, 10) * p)
            - sp.log(q + 3) + w ** 3 + sp.tanh(u + q),
            sp.cos(u * v) + sp.sinh(w) + p ** 2 * q + 1 / (1 + q ** 2),
            sp.exp(-u ** 2) * sp.cos(p * q) + sp.log(2 + v ** 2),
            sp.sqrt(1 + u ** 2 + v ** 2) + sp.atan(w * p) + q ** 3,
            sp.tanh(u * v * w) + sp.sin(p + q) + sp.exp(q / 5) + u ** 2,
        ]
        vars_ = (u, v, w, p, q)
        point = dict(zip(("u", "v", "w", "p", "q"), (0.37, 0.83, 1.21, 0.64, 0.52)))

        def jac_checksum(jac):
            vals = [
                float(sp.N(jac[i, j].subs(point), 20))
                for i in range(5) for j in range(5)
            ]
            ops = sum(sp.count_ops(jac[i, j]) for i in range(5) for j in range(5))
            body = ";".join(f"j{i}={v:.12e}" for i, v in enumerate(vals))
            return f"{body};ops={ops}"

        measure(
            lib, "jacobian_5var", {"vars": 5, "entries": 25}, 5,
            args.reps_scale,
            lambda: sp.Matrix(fs).jacobian(sp.Matrix(vars_)),
            jac_checksum, "SymPy Matrix.jacobian", setup=clear_cache,
        )

    if enabled(args.only, "jit_eval_medium"):
        x, y = sp.symbols("x y")
        expr = p4_medium_expr_sympy(sp, x, y)
        measure(
            lib, "jit_eval_medium",
            {"phase": "compile", "tier": "cpu"}, 5, args.reps_scale,
            lambda: sp.lambdify([x, y], expr, modules="math"),
            lambda _: "instrs=na;slots=na;backend=python-math",
            "SymPy scalar lambdify(modules='math'); vectorized NumPy lane is in numpy.jsonl",
            setup=clear_cache,
        )
        fn = sp.lambdify([x, y], expr, modules="math")
        for n_pts, base in ((1024, 10), (65536, 2), (1_000_000, 1)):
            xs = [0.2 + 0.5 * ((i % 97) / 97.0) for i in range(n_pts)]
            ys = [0.3 + 0.4 * ((i % 89) / 89.0) for i in range(n_pts)]
            out = [0.0] * n_pts

            def loop(fn=fn, xs=xs, ys=ys, out=out, n_pts=n_pts):
                for i in range(n_pts):
                    out[i] = fn(xs[i], ys[i])
                return out

            measure(
                lib, "jit_eval_medium",
                {"phase": "eval", "n_pts": n_pts, "tier": "cpu"},
                base, args.reps_scale, loop,
                lambda o: f"s={sum(o):.12e};v0={o[0]:.12e};vlast={o[-1]:.12e}",
                "SymPy lambdify scalar loop",
            )

    if enabled(args.only, "jit_eval_large_dag"):
        vars_, expr = p4_large_dag_sympy(sp)
        measure(
            lib, "jit_eval_large_dag",
            {"phase": "compile", "variant": "default"}, 3, args.reps_scale,
            lambda: sp.lambdify(list(vars_), expr, modules="math"),
            lambda _: "instrs=na;slots=na;backend=python-math",
            "SymPy lambdify of the shared-pair DAG",
            setup=clear_cache,
        )
        fn = sp.lambdify(list(vars_), expr, modules="math")
        n_pts = 65_536
        data = []
        for j in range(6):
            period = 89 + 7 * j
            data.append([
                0.1 * (j + 1) + 0.3 * ((i % period) / period)
                for i in range(n_pts)
            ])
        out = [0.0] * n_pts

        def loop_large(fn=fn, data=data, out=out, n_pts=n_pts):
            for i in range(n_pts):
                out[i] = fn(*(col[i] for col in data))
            return out

        measure(
            lib, "jit_eval_large_dag",
            {"phase": "eval", "n_pts": n_pts, "tier": "cpu"},
            2, args.reps_scale, loop_large,
            lambda o: f"s={sum(o):.12e};v0={o[0]:.12e};vlast={o[-1]:.12e}",
            "SymPy lambdify scalar loop on ~1,000 ops",
        )

    if enabled(args.only, "jit_bode_50stage"):
        n = 50
        n_freq = 100_000

        def recurrence():
            return p4_bode_den_sympy(sp, n)

        measure(
            lib, "jit_bode_50stage", {"phase": "solve", "nodes": n},
            3, args.reps_scale, recurrence,
            lambda den: f"num_terms=1;den_terms={len(sp.Poly(den, sp.Symbol('s')).all_coeffs())};primes=na",
            "SymPy tridiagonal determinant recurrence", setup=clear_cache,
        )
        den = p4_bode_den_sympy(sp, n)
        coeffs = [float(c) for c in sp.Poly(den, sp.Symbol("s")).all_coeffs()]
        freqs = [10.0 ** (-2.0 + 7.0 * i / (n_freq - 1)) for i in range(n_freq)]
        omegas = [2.0 * math.pi * f for f in freqs]
        out = [0j] * n_freq

        def sweep(coeffs=coeffs, omegas=omegas, out=out):
            for idx, w in enumerate(omegas):
                z = 1j * w
                acc = 0j
                for c in coeffs:
                    acc = acc * z + c
                out[idx] = 1.0 / acc
            return out

        measure(
            lib, "jit_bode_50stage", {"phase": "sweep", "n_freq": n_freq},
            1, args.reps_scale, sweep, p4_complex_checksum,
            "scalar Python complex Horner over complex128 (NumPy lane in numpy.jsonl)",
        )

        def end2end():
            d = p4_bode_den_sympy(sp, n)
            cs = [float(c) for c in sp.Poly(d, sp.Symbol("s")).all_coeffs()]
            res = [0j] * n_freq
            for idx, w in enumerate(omegas):
                z = 1j * w
                acc = 0j
                for c in cs:
                    acc = acc * z + c
                res[idx] = 1.0 / acc
            return res

        measure(
            lib, "jit_bode_50stage", {"phase": "end2end", "n_freq": n_freq},
            1, args.reps_scale, end2end, p4_complex_checksum,
            "SymPy recurrence + scalar Python Horner (NumPy lane in numpy.jsonl)",
        )

    if enabled(args.only, "solve_univar"):
        x = sp.Symbol("x")
        for label in ("quad", "factored5"):
            if label == "quad":
                eq = x ** 2 - 5 * x + 6
            else:
                eq = sp.prod([x - k for k in range(1, 6)])
            measure(
                lib, "solve_univar", {"eq": label}, 10, args.reps_scale,
                lambda eq=eq: sp.solve(eq, x),
                lambda r: p4_sympy_roots_checksum(sp, r),
                "SymPy solve", setup=clear_cache,
            )
        eq_exp = sp.exp(x) - 3
        eq_log = sp.log(x) - 5

        def exp_log():
            return sp.solve(eq_exp, x) + sp.solve(eq_log, x)

        measure(
            lib, "solve_univar", {"eq": "exp_log"}, 10, args.reps_scale,
            exp_log, lambda r: p4_sympy_roots_checksum(sp, r),
            "SymPy exp/log isolation", setup=clear_cache,
        )

    if enabled(args.only, "solve_lin_sys_16"):
        n = 16
        vars_ = sp.symbols("v0:16")

        def build(diag_base):
            eqs = []
            for i in range(n):
                comp, local = i // 8, i % 8
                e = sp.Integer(diag_base + i) * vars_[i]
                if local + 1 < 8:
                    e += vars_[i + 1] + 2 * vars_[i]
                if local + 3 < 8:
                    e -= vars_[i + 3]
                b = ((comp * 8 + local) * 7 + 3) % 11 - 5
                eqs.append(e - b)
            return eqs

        def sol_checksum(solution):
            vals = [float(sp.N(v, 20)) for v in solution]
            s = sum(vals)
            w = sum((i + 1) * v for i, v in enumerate(vals))
            return (
                f"n={len(vals)};s={s:.12e};w={w:.12e};"
                f"min={min(vals):.12e};max={max(vals):.12e};"
                f"v0={vals[0]:.12e};v15={vals[-1]:.12e}"
            )

        for regime, diag_base, base in (
            ("small", 10, 5), ("large", 10_000, 1),
        ):
            eqs = build(diag_base)

            def solve(eqs=eqs):
                sol = sp.linsolve(eqs, vars_)
                return tuple(next(iter(sol)))

            measure(
                lib, "solve_lin_sys_16",
                {"vars": 16, "components": 2, "component_size": 8,
                 "regime": regime},
                base, args.reps_scale, solve, sol_checksum,
                "SymPy linsolve", setup=clear_cache,
            )


def run_p4_symengine(args) -> None:
    import symengine as se

    lib = "symengine"

    # Skip records carry the same params as the measuring legs so the
    # verifier groups them with the zym/FLINT/SymPy records instead of
    # reporting a phantom unverified group.
    skip_params = {
        "trig_morrie": [{"func": "fu"}, {"func": "trigsimp"}],
        "trig_nested": [
            {"func": "fu"}, {"func": "trigsimp"}, {"func": "simplify"}
        ],
        "trig_identities_batch": [
            {"func": "fu", "n": 10}, {"func": "trigsimp", "n": 10}
        ],
        "simplify_nontrig_fastskip": [
            {"func": "fu", "terms": 500}, {"func": "trigsimp", "terms": 500}
        ],
        "rules_cancel": [{"vars": 3, "deg": 6}],
        "ac_replace_sum": [
            {"rule": "pair", "terms": 1000, "hits": 500},
            {"rule": "pair", "terms": 1000, "hits": 0},
            {"rule": "pow", "terms": 1000, "hits": 1000},
            {"rule": "pow", "terms": 1000, "hits": 0},
        ],
    }
    for case, params_list in skip_params.items():
        if enabled(args.only, case):
            for params in params_list:
                emit_skip(lib, case, params,
                          "SymEngine Python wheel exposes no "
                          "fu/trigsimp/simplify/cancel/pattern matching")

    if enabled(args.only, "rules_expand"):
        x, y, z = se.symbols("x y z")
        for d, base in ((8, 10), (12, 3)):
            expr = (1 + x + y + z) ** d
            measure(
                lib, "rules_expand", {"d": d, "vars": 4}, base,
                args.reps_scale, lambda expr=expr: se.expand(expr),
                lambda r: f"{p4_se_checksum(r, P4_POINTS_3)};ops=na;"
                          f"terms={str(r).count('+') + 1}",
                "SymEngine expand",
            )

    if enabled(args.only, "diff_nested"):
        x, y, z = se.symbols("x y z")
        inner = se.sin(x * y) + se.log(1 + x ** 2 + z ** 2)
        expr = se.exp(inner) / se.sqrt(1 + se.cos(y * z) ** 2)
        diff_points = (
            {"x": 0.31, "y": 0.47, "z": 0.29},
            {"x": 0.13, "y": -0.27, "z": 0.62},
        )
        for order, base in ((1, 5), (2, 2)):
            measure(
                lib, "diff_nested", {"order": order, "var": "x"}, base,
                args.reps_scale, lambda order=order: se.diff(expr, x, order),
                lambda r, pts=diff_points: f"{p4_se_checksum(r, pts)};ops=na",
                "SymEngine diff",
            )

    if enabled(args.only, "jacobian_5var"):
        u, v, w, p, q = se.symbols("u v w p q")
        fs = [
            u * v + se.sin(u * w) + se.exp(se.Rational(3, 10) * p)
            - se.log(q + 3) + w ** 3 + se.tanh(u + q),
            se.cos(u * v) + se.sinh(w) + p ** 2 * q + 1 / (1 + q ** 2),
            se.exp(-u ** 2) * se.cos(p * q) + se.log(2 + v ** 2),
            se.sqrt(1 + u ** 2 + v ** 2) + se.atan(w * p) + q ** 3,
            se.tanh(u * v * w) + se.sin(p + q) + se.exp(q / 5) + u ** 2,
        ]
        vars_ = [u, v, w, p, q]
        point = {"u": 0.37, "v": 0.83, "w": 1.21, "p": 0.64, "q": 0.52}

        def jac():
            m = se.DenseMatrix(5, 1, fs)
            vm = se.DenseMatrix(5, 1, vars_)
            return m.jacobian(vm)

        def jac_checksum(j):
            vals = [float(j[i, k].subs(point)) for i in range(5) for k in range(5)]
            body = ";".join(f"j{i}={v:.12e}" for i, v in enumerate(vals))
            return f"{body};ops=na"

        measure(
            lib, "jacobian_5var", {"vars": 5, "entries": 25}, 5,
            args.reps_scale, jac, jac_checksum, "SymEngine DenseMatrix.jacobian",
        )

    if enabled(args.only, "jit_eval_medium"):
        import math
        x, y = se.symbols("x y")
        x2, x3, y2 = x ** 2, x ** 3, y ** 2
        poly = 3 * x3 - 2 * x2 + 5 * x + 7 * y2 + 11
        trig = se.sin(x)
        trig2 = se.cos(x * y)
        trig3 = se.tan(se.sin(x))
        e = se.exp(-y2)
        l = se.log(1 + x2)
        sq = se.sqrt(1 + y2)
        at = se.atan(x * y)
        th = se.tanh(x + y ** 3)
        ab = se.Abs(x * y2)
        expr = poly + trig * trig2 + trig3 * e + l * sq + at * th + ab * 2 + trig ** 2
        emit_skip(lib, "jit_eval_medium",
                  {"phase": "compile", "tier": "cpu"},
                  "SymEngine Python wheel has no Lambdify; LLVM backend not exposed")
        for n_pts, base in ((1024, 3), (65536, 1), (1_000_000, 1)):
            xs = [0.2 + 0.5 * ((i % 97) / 97.0) for i in range(n_pts)]
            ys = [0.3 + 0.4 * ((i % 89) / 89.0) for i in range(n_pts)]
            out = [0.0] * n_pts

            def loop(xs=xs, ys=ys, out=out, n_pts=n_pts):
                for i in range(n_pts):
                    out[i] = float(expr.subs({x: xs[i], y: ys[i]}))
                return out

            measure(
                lib, "jit_eval_medium",
                {"phase": "eval", "n_pts": n_pts, "tier": "cpu"},
                base, args.reps_scale, loop,
                lambda o: f"s={sum(o):.12e};v0={o[0]:.12e};vlast={o[-1]:.12e}",
                "SymEngine subs()+float() fallback (no Lambdify)",
            )

    if enabled(args.only, "jit_eval_large_dag"):
        for tier in ("cpu", "gpu-f32"):
            emit_skip(lib, "jit_eval_large_dag",
                      {"phase": "eval", "n_pts": 65536, "tier": tier},
                      "SymEngine wheel has no compiled evaluator; 65k "
                      "subs/evalf is out of budget")

    if enabled(args.only, "jit_bode_50stage"):
        emit_skip(lib, "jit_bode_50stage", {"phase": "sweep", "n_freq": 100000},
                  "SymEngine wheel has no complex batch evaluator")

    if enabled(args.only, "solve_univar"):
        for eq in ("quad", "factored5", "exp_log"):
            emit_skip(lib, "solve_univar", {"eq": eq},
                      "SymEngine Python wheel exposes no univariate solve")

    if enabled(args.only, "solve_lin_sys_16"):
        n = 16
        vars_ = se.symbols(" ".join(f"v{i}" for i in range(n)))

        def build(diag_base):
            eqs = []
            for i in range(n):
                comp, local = i // 8, i % 8
                e = se.Integer(diag_base + i) * vars_[i]
                if local + 1 < 8:
                    e += vars_[i + 1] + 2 * vars_[i]
                if local + 3 < 8:
                    e -= vars_[i + 3]
                b = ((comp * 8 + local) * 7 + 3) % 11 - 5
                eqs.append(e - b)
            return eqs

        def sol_checksum(sol):
            vals = [float(v) for v in sol]
            s = sum(vals)
            w = sum((i + 1) * v for i, v in enumerate(vals))
            return (
                f"n={len(vals)};s={s:.12e};w={w:.12e};"
                f"min={min(vals):.12e};max={max(vals):.12e};"
                f"v0={vals[0]:.12e};v15={vals[-1]:.12e}"
            )

        for regime, diag_base, base in (
            ("small", 10, 5), ("large", 10_000, 1),
        ):
            eqs = build(diag_base)
            measure(
                lib, "solve_lin_sys_16",
                {"vars": 16, "components": 2, "component_size": 8,
                 "regime": regime},
                base, args.reps_scale,
                lambda eqs=eqs: se.linsolve(eqs, list(vars_)),
                sol_checksum, "SymEngine linsolve",
            )


def run_numpy(args) -> None:
    import math

    import numpy as np
    import sympy as sp
    from sympy.core.cache import clear_cache

    lib = "numpy"

    if enabled(args.only, "jit_eval_medium"):
        x, y = sp.symbols("x y")
        expr = p4_medium_expr_sympy(sp, x, y)
        measure(
            lib, "jit_eval_medium",
            {"phase": "compile", "tier": "cpu"}, 5, args.reps_scale,
            lambda: sp.lambdify([x, y], expr, modules="numpy"),
            lambda _: "instrs=na;slots=na;backend=sympy-lambdify-numpy",
            "SymPy lambdify(modules='numpy') + NumPy",
            setup=clear_cache,
        )
        fn = sp.lambdify([x, y], expr, modules="numpy")
        for n_pts, base in ((1024, 20), (65536, 10), (1_000_000, 3)):
            xs = np.array([0.2 + 0.5 * ((i % 97) / 97.0) for i in range(n_pts)])
            ys = np.array([0.3 + 0.4 * ((i % 89) / 89.0) for i in range(n_pts)])

            def run(fn=fn, xs=xs, ys=ys):
                return fn(xs, ys)

            measure(
                lib, "jit_eval_medium",
                {"phase": "eval", "n_pts": n_pts, "tier": "cpu"},
                base, args.reps_scale, run,
                lambda o: f"s={float(np.sum(o)):.12e};v0={float(o[0]):.12e};"
                          f"vlast={float(o[-1]):.12e}",
                "NumPy vectorized lambdify evaluation",
            )

    if enabled(args.only, "jit_eval_large_dag"):
        vars_, expr = p4_large_dag_sympy(sp)
        measure(
            lib, "jit_eval_large_dag",
            {"phase": "compile", "variant": "default"}, 3, args.reps_scale,
            lambda: sp.lambdify(list(vars_), expr, modules="numpy"),
            lambda _: "instrs=na;slots=na;backend=sympy-lambdify-numpy",
            "SymPy lambdify(modules='numpy') of the shared-pair DAG",
            setup=clear_cache,
        )
        fn = sp.lambdify(list(vars_), expr, modules="numpy")
        n_pts = 65_536
        cols = []
        for j in range(6):
            period = 89 + 7 * j
            cols.append(np.array([
                0.1 * (j + 1) + 0.3 * ((i % period) / period)
                for i in range(n_pts)
            ]))

        def run_large(fn=fn, cols=cols):
            return fn(*cols)

        measure(
            lib, "jit_eval_large_dag",
            {"phase": "eval", "n_pts": n_pts, "tier": "cpu"},
            5, args.reps_scale, run_large,
            lambda o: f"s={float(np.sum(o)):.12e};v0={float(o[0]):.12e};"
                      f"vlast={float(o[-1]):.12e}",
            "NumPy vectorized lambdify on ~1,000 ops",
        )

    if enabled(args.only, "jit_bode_50stage"):
        n = 50
        n_freq = 100_000

        def recurrence():
            return p4_bode_den_sympy(sp, n)

        measure(
            lib, "jit_bode_50stage", {"phase": "solve", "nodes": n},
            3, args.reps_scale, recurrence,
            lambda den: f"num_terms=1;"
                        f"den_terms={len(sp.Poly(den, sp.Symbol('s')).all_coeffs())};"
                        f"primes=na",
            "SymPy tridiagonal determinant recurrence", setup=clear_cache,
        )
        den = p4_bode_den_sympy(sp, n)
        coeffs = np.array(
            [float(c) for c in sp.Poly(den, sp.Symbol("s")).all_coeffs()]
        )
        freqs = 10.0 ** (-2.0 + 7.0 * np.arange(n_freq) / (n_freq - 1))
        z = 2j * math.pi * freqs

        def sweep(coeffs=coeffs, z=z):
            return 1.0 / np.polyval(coeffs, z)

        measure(
            lib, "jit_bode_50stage", {"phase": "sweep", "n_freq": n_freq},
            5, args.reps_scale, sweep, p4_complex_checksum,
            "NumPy np.polyval over complex128 (Horner)",
        )

        def end2end():
            d = p4_bode_den_sympy(sp, n)
            cs = np.array(
                [float(c) for c in sp.Poly(d, sp.Symbol("s")).all_coeffs()]
            )
            return 1.0 / np.polyval(cs, z)

        measure(
            lib, "jit_bode_50stage", {"phase": "end2end", "n_freq": n_freq},
            1, args.reps_scale, end2end, p4_complex_checksum,
            "SymPy recurrence + NumPy np.polyval",
        )

    # ---- Phase 5A/5B: NumPy can only express C7 numerical_roots.
    # run_numpy doubles as the --p4-only numpy runner, so Phase-5 cases
    # must not leak into a --p4-only stream.
    if args.p4_only:
        return

    if enabled(args.only, "numerical_roots"):
        for variant, coeffs in P5_NUMERICAL_ROOTS:

            def roots(coeffs=coeffs):
                return [complex(v) for v in np.roots(list(reversed(coeffs)))]

            def cs_roots(rs, coeffs=coeffs):
                return p5_numerical_checksum(coeffs, rs)

            note = ("NumPy np.roots (companion eigenvalues); maxres in "
                    "double")
            if variant == "deg20":
                note += ("; the catalog's <1e-10 gate is unreachable in f64 "
                         "on this fixture (p'(sqrt5)~3.2e6)")
            measure(lib, "numerical_roots", {"variant": variant, "p": 0}, 5,
                    args.reps_scale, roots, cs_roots, note)

    p5_skip_params(lib, args, "factor_fp",
                   [{"variant": v, "p": p} for v, p, _ in P5_FACTOR_FP],
                   "NumPy has no exact polynomial factorisation over GF(p)")
    p5_skip_case(lib, args, "factor_z", [f[0] for f in P5_FACTOR_Z],
                 "NumPy has no exact polynomial factorisation over Z")
    p5_skip_case(lib, args, "factor_mpoly", P5_FACTOR_MPOLY_VARIANTS,
                 "NumPy has no exact multivariate polynomial factorisation")
    p5_skip_case(lib, args, "resultant_z", P5_RESULTANT_VARIANTS,
                 "NumPy has no exact polynomial resultant (floating-point "
                 "linear algebra cannot produce the exact integer checksum)")
    p5_skip_case(lib, args, "discriminant_z",
                 [d[0] for d in P5_DISCRIMINANT_Z],
                 "NumPy has no exact polynomial discriminant")
    p5_skip_case(lib, args, "isolate_real_roots",
                 [f[0] for f in P5_ISOLATE],
                 "NumPy has no isolating real-root API (np.roots returns "
                 "approximate complex roots without intervals)")
    p5_skip_case(lib, args, "solve_poly_higher", P5_SOLVE_VARIANTS,
                 "NumPy has no symbolic solver (np.roots is numeric only)")
    p5_skip_case(lib, args, "solve_inequality", P5_INEQUALITY_VARIANTS,
                 "NumPy has no inequality/set solver")
    p5_skip_case(lib, args, "rules_factor_expr", P5_FACTOR_EXPR_VARIANTS,
                 "NumPy has no expression factor()")
    p5_skip_case(lib, args, "rules_apart", P5_APART_VARIANTS,
                 "NumPy has no partial-fraction API")
    p5_skip_case(lib, args, "rules_collect", P5_COLLECT_VARIANTS,
                 "NumPy has no expression collector")
    p5_skip_case(lib, args, "rules_together", P5_TOGETHER_VARIANTS,
                 "NumPy has no rational-function rewriting API")
    p5_skip_case(lib, args, "rules_refine", P5_REFINE_VARIANTS,
                 "NumPy has no assumptions/refine layer")
    p5c_skip_all(lib, args,
                 "NumPy has no symbolic calculus API")


# ----------------------------------------------------------------------

def enabled(only: str | None, case: str) -> bool:
    if P5_ONLY_CASE is not None:
        return case in P5_ONLY_CASE
    return only is None or only in case


def main() -> int:
    global P5_ONLY_CASE
    ap = argparse.ArgumentParser()
    ap.add_argument("--lib", default="all",
                    choices=["all", "sympy", "symengine", "flint", "gmpy2",
                             "ginacsym", "numpy"])
    ap.add_argument("--only", default=None,
                    help="substring case filter (legacy)")
    ap.add_argument("--only-case", default=None,
                    help="exact case-name filter, comma separated; "
                         "takes precedence over --only")
    ap.add_argument("--reps-scale", type=float, default=1.0)
    ap.add_argument("--tag", default=None,
                    help="accepted for harness compatibility; this runner's "
                         "JSONL records carry no tag field")
    ap.add_argument("--p4-only", action="store_true",
                    help="run only the Phase 4 zym-rules/zym-jit parity cases")
    args = ap.parse_args()

    P5_ONLY_CASE = None
    if args.only_case:
        P5_ONLY_CASE = {name.strip() for name in args.only_case.split(",")
                        if name.strip()}

    if args.p4_only:
        p4_runners = {
            "sympy": run_p4_sympy,
            "symengine": run_p4_symengine,
            "numpy": run_numpy,
        }
        if args.lib not in p4_runners:
            emit_skip(args.lib, "*", {}, "no Phase 4 runner for this library")
            return 0
        try:
            p4_runners[args.lib](args)
        except Exception as exc:  # noqa: BLE001
            emit_skip(args.lib, "*", {},
                      f"runner failed: {type(exc).__name__}: {exc}")
            return 1
        return 0

    runners = {
        "sympy": run_sympy,
        "symengine": run_symengine,
        "flint": run_flint,
        "gmpy2": run_gmpy2,
        "ginacsym": run_ginacsym,
        "numpy": run_numpy,
    }
    # Libraries that emit their own Phase 5D.1 records (measurements or
    # per-case skips) must not also get the generic fallback skips.
    p51_own = {"sympy", "symengine", "flint", "ginacsym"}
    if args.lib == "all":
        for name, fn in runners.items():
            try:
                fn(args)
            except Exception as exc:  # noqa: BLE001
                emit_skip(name, "*", {}, f"runner failed: {type(exc).__name__}: {exc}")
            if name not in p51_own:
                p51_skip_all(name, args,
                             f"{name} has no exact Gröbner/symbolic-matrix/"
                             "integer-normal-form API in this harness")
    else:
        try:
            runners[args.lib](args)
        except Exception as exc:  # noqa: BLE001
            emit_skip(args.lib, "*", {}, f"runner failed: {type(exc).__name__}: {exc}")
            return 1
        if args.lib not in p51_own:
            p51_skip_all(args.lib, args,
                         f"{args.lib} has no exact Gröbner/symbolic-matrix/"
                         "integer-normal-form API in this harness")
    return 0


if __name__ == "__main__":
    sys.exit(main())
