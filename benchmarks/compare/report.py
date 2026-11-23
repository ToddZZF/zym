#!/usr/bin/env python3
"""Merge the zym and reference-library JSONL streams into markdown tables."""

import glob
import json
import os
import sys

LIB_ORDER = ["zym", "zym-1t", "flint", "symbolica", "ginacsym", "symengine", "sympy", "gmpy2"]
CASE_ORDER = [
    ("bigint_mul", "Big-integer multiplication"),
    ("bigint_gcd", "Big-integer GCD"),
    ("expr_build_sum", "Expression construction (flatten/canonicalise a sum)"),
    ("expr_count_ops", "Expression operation count (cached metadata)"),
    ("univar_mul_zp", "Dense univariate multiplication over F_p (p = 998244353)"),
    ("univar_mul_z", "Dense univariate multiplication over Z"),
    ("ntt_conv", "NTT convolution (zym explicit; FLINT auto in univar_mul_zp)"),
    ("sparse_mul_zp", "Sparse multivariate multiplication over F_p (200-term exponents)"),
    ("fateman_zp", "Fateman f*(f+1) over F_p, f=(1+x+y+z+t)^d"),
    ("fateman_z", "Fateman f*(f+1) over Z, f=(1+x+y+z+t)^d"),
    ("gcd_zp", "Multivariate GCD over F_p: gcd(G*P, G*Q)"),
    ("gcd_z", "Multivariate GCD over Z: gcd(G*P, G*Q)"),
    ("det_z", "Exact dense determinant over Z"),
    ("det_zp", "Dense determinant over F_p"),
    ("solve_q", "Exact rational linear solve A x = b"),
    ("solve_q_multi", "Exact rational multi-RHS solve A X = B"),
    ("rref_z", "Exact reduced row echelon form over Z"),
    ("rank_z", "Exact rank over Z"),
    ("inv_z", "Exact integer inverse A X = den I"),
    ("nullspace_z", "Exact integer nullspace basis"),
    ("squarefree_z", "Squarefree decomposition of 2*(x+y)^2*(y+1)"),
    ("mna_ladder", "Sparse symbolic MNA RC ladder (zym only)"),
]
PARAM_ORDER = ["bits", "terms", "len", "d", "n", "nodes", "vars", "p", "in_terms",
               "rhs_cols", "repeat", "a_terms", "b_terms"]


def load(results_dir):
    records = []
    for path in glob.glob(os.path.join(results_dir, "*.jsonl")):
        with open(path, "r", encoding="utf-8") as fh:
            for line in fh:
                line = line.strip()
                if line.startswith("{"):
                    records.append(json.loads(line))
    return records


def param_key(params):
    return tuple(sorted(params.items()))


def param_sort_key(params):
    key = []
    for name in PARAM_ORDER:
        if name in params:
            key.append((PARAM_ORDER.index(name), params[name]))
    return key


def fmt_ms(value):
    if value is None:
        return "n/a"
    if value < 0.001:
        return f"{value * 1000:.2f} µs"
    if value < 0.01:
        return f"{value:.4f} ms"
    if value < 1:
        return f"{value:.3f} ms"
    if value < 100:
        return f"{value:.2f} ms"
    return f"{value:.0f} ms"


def fmt_params(params):
    parts = []
    for name in PARAM_ORDER:
        if name in params:
            parts.append(f"{name}={params[name]}")
    for name, value in sorted(params.items()):
        if name not in PARAM_ORDER:
            parts.append(f"{name}={value}")
    return ", ".join(parts) if parts else "—"


def main():
    results_dir = sys.argv[1] if len(sys.argv) > 1 else "benchmarks/compare/results"
    records = load(results_dir)
    if not records:
        print("no records", file=sys.stderr)
        return 1

    libs = [lib for lib in LIB_ORDER if any(r["lib"] == lib for r in records)]
    for lib in sorted({r["lib"] for r in records}):
        if lib not in libs:
            libs.append(lib)

    by_case = {}
    for r in records:
        by_case.setdefault(r["case"], []).append(r)

    print("# Cross-library benchmark tables\n")
    print(f"Libraries: {', '.join(libs)}\n")

    for case, title in CASE_ORDER:
        if case not in by_case:
            continue
        rows = by_case[case]
        param_map = {}
        for r in rows:
            param_map.setdefault(param_key(r["params"]), r["params"])
        if not param_map:
            continue
        print(f"## {title}\n")
        header = "| params | " + " | ".join(libs) + " |"
        sep = "|---|" + "|".join(["---"] * len(libs)) + "|"
        print(header)
        print(sep)
        for pkey in sorted(param_map.values(), key=param_sort_key):
            cells = []
            for lib in libs:
                match = [
                    r for r in rows
                    if r["lib"] == lib and param_key(r["params"]) == param_key(pkey)
                ]
                if not match:
                    cells.append("—")
                elif "skipped" in match[0]:
                    cells.append("n/a")
                else:
                    cells.append(fmt_ms(match[0]["min_ms"]))
            print(f"| {fmt_params(pkey)} | " + " | ".join(cells) + " |")
        print()

    skipped = [r for r in records if "skipped" in r]
    if skipped:
        print("## Skipped cases\n")
        print("| lib | case | params | reason |")
        print("|---|---|---|---|")
        for r in skipped:
            print(f"| {r['lib']} | {r['case']} | {fmt_params(r['params'])} | {r['skipped']} |")
        print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
