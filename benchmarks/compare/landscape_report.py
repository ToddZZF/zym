#!/usr/bin/env python3
"""Per-domain landscape tables from a merged pairs.tsv.

Reads ``pairs.tsv`` (written by ``merge_full_landscape.py``) and prints
markdown tables plus one JSON block.

Definitions (fixed by the campaign contract):

    ratio        = zym-1t min_ms / reference min_ms
    gm_ratio     = geometric mean of ratio over the pairs the library and
                   zym-1t BOTH timed
    zym_wins     = number of those pairs with ratio < 1
    gm_ratio_16t = the same with tag zym instead of zym-1t
    zym_16t_wins = number of those pairs with ratio < 1

A missing pair is never imputed.  Each intersection is computed separately and
its size is printed next to the aggregate.  A timed record with a non-positive
min_ms cannot produce a ratio; it is excluded and counted, never replaced.

Domains (case families, exact names; fixed by the campaign contract):

    A  big integers and polynomial arithmetic
    B  factorisation, GCD, resultants and real roots
    C  Groebner bases and polynomial systems
    D  linear algebra and integer normal forms
    E  rewriting, differentiation and simplification
    F  symbolic calculus
    G  numerical JIT and batch evaluation

Each domain scores only the reference libraries the contract assigns to it
(``DOMAIN_LIBS``).  ``LIB_CASE_SCOPE`` narrows a library further where its
API covers only part of a domain: gmpy2 is a bignum library, so its only
scored case is ``bigint_mul``.  Polynomial records for gmpy2 may exist in the
raw JSONL (a hand-written GMP-primitive convolution is not a library
polynomial API); they are out of scope and never enter a table or the
summary.

The zym-only ``audit_*`` leak cases belong to no domain; they are listed as
unassigned and only appear under ``--all``'s JSON if they are present.

Note: a campaign family is an ``--only-case`` filter token, which usually
equals the emitted case name but not always -- cross_bench runs ``expr_`` to
emit ``expr_build_sum`` and ``expr_count_ops``.  This report is keyed on the
emitted case names in pairs.tsv, so those two cases are listed individually.

Usage:
    python3 benchmarks/compare/landscape_report.py --domain A
    python3 benchmarks/compare/landscape_report.py --domain A,C --summary
    python3 benchmarks/compare/landscape_report.py --all
    python3 benchmarks/compare/landscape_report.py --summary
    python3 benchmarks/compare/landscape_report.py --pairs /tmp/fl/pairs.tsv --all
    FL_OUT=/tmp/fl python3 benchmarks/compare/landscape_report.py --domain A

``--all`` prints one aggregate table per domain; a single ``--domain`` also
prints the per-pair detail for each reference library.  ``--summary``
aggregates across domains A-G.  The JSON block always mirrors what was printed.
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import os
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
DEFAULT_PAIRS = HERE / "results-full-landscape" / "pairs.tsv"

DOMAINS = {
    "A": ("big integers and polynomial arithmetic", (
        "bigint_mul", "univar_mul_z", "fateman_z", "fateman_zp",
        "sparse_mul_zp",
    )),
    "B": ("factorisation, GCD, resultants and real roots", (
        "factor_fp", "factor_z", "factor_mpoly", "gcd_z", "gcd_zp",
        "resultant_z", "discriminant_z", "isolate_real_roots",
        "numerical_roots", "solve_poly_higher",
    )),
    "C": ("Groebner bases and polynomial systems", (
        "groebner_fp", "groebner_q", "solve_poly_system",
    )),
    "D": ("linear algebra and integer normal forms", (
        "det_z", "solve_q", "sym_matrix", "int_forms",
    )),
    "E": ("rewriting, differentiation and simplification", (
        "rules_expand", "rules_cancel", "rules_apart", "rules_together",
        "rules_factor_expr", "diff_nested", "jacobian_5var", "trig_morrie",
        "simplify_fast_10k",
    )),
    "F": ("symbolic calculus", (
        "calc_series", "calc_limit", "calc_integrate", "calc_sum",
    )),
    "G": ("numerical JIT and batch evaluation", (
        "jit_eval_medium", "jit_eval_large_dag",
    )),
}

# Reference libraries the contract assigns to each domain.  zym and zym-1t
# are always in scope and are not listed here.
DOMAIN_LIBS = {
    "A": ("flint", "gmpy2", "symbolica", "giac", "symengine", "ginacsym",
          "sympy"),
    "B": ("flint", "symbolica", "giac", "ginacsym", "sympy"),
    "C": ("msolve", "giac", "symbolica", "sympy"),
    "D": ("flint", "giac", "symengine", "ginacsym", "sympy"),
    "E": ("symbolica", "alkahest", "symengine", "ginacsym", "giac",
          "simplipy", "sympy"),
    "F": ("giac", "ginacsym", "symbolica", "symengine", "sympy"),
    "G": ("symbolica", "alkahest", "numpy"),
}

# A library whose API covers only part of its domains is narrowed here.
LIB_CASE_SCOPE = {
    "gmpy2": ("bigint_mul",),
}

FAMILY_TO_DOMAIN = {}
for _letter, (_title, _families) in DOMAINS.items():
    for _family in _families:
        if _family in FAMILY_TO_DOMAIN:
            raise SystemExit(f"duplicate domain mapping for {_family!r}")
        FAMILY_TO_DOMAIN[_family] = _letter

LIB_ORDER = [
    "flint", "symbolica", "gmpy2", "sympy", "symengine", "ginacsym",
    "numpy", "giac", "msolve", "alkahest", "simplipy",
]
ZYM_TAGS = ("zym", "zym-1t")


def fmt_ms(value):
    if value is None:
        return "—"
    return f"{value:.6g}"


def fmt_gm(value):
    if value is None:
        return "—"
    return f"{value:.3f}"


def fmt_wins(wins, total):
    if total == 0:
        return "—"
    return f"{wins}/{total}"


def order_lib(lib):
    if lib in LIB_ORDER:
        return (LIB_ORDER.index(lib), lib)
    return (len(LIB_ORDER), lib)


def load_pairs(path):
    """Parse pairs.tsv -> (timed, seen_libs, case_set, warnings)."""
    timed = defaultdict(dict)
    seen_libs = set()
    cases = set()
    warnings = []
    with path.open(encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh, delimiter="\t", quoting=csv.QUOTE_NONE)
        required = {"case", "params", "lib", "min_ms", "median_ms", "reps",
                    "checksum", "skipped"}
        missing = required - set(reader.fieldnames or [])
        if missing:
            raise SystemExit(f"{path}: missing columns {sorted(missing)}")
        for lineno, row in enumerate(reader, 2):
            lib = row.get("lib") or ""
            case = row.get("case") or ""
            params = row.get("params") or ""
            if not lib or not case or not params:
                warnings.append(f"{path}:{lineno}: empty lib/case/params; ignored")
                continue
            seen_libs.add(lib)
            cases.add(case)
            raw = (row.get("min_ms") or "").strip()
            if not raw:
                continue  # skip-only pair; not a measurement
            try:
                value = float(raw)
            except ValueError:
                warnings.append(f"{path}:{lineno}: invalid min_ms {raw!r}; ignored")
                continue
            if not math.isfinite(value) or value <= 0:
                warnings.append(f"{path}:{lineno}: non-positive min_ms {raw!r}; "
                                f"excluded from ratios")
                continue
            key = (case, params)
            previous = timed[lib].get(key)
            if previous is not None:
                warnings.append(f"{path}:{lineno}: duplicate pair {lib}/{case} "
                                f"{params}; keeping the smaller value")
                value = min(previous, value)
            timed[lib][key] = value
    return timed, seen_libs, cases, warnings


def domain_stats(timed, families, lib, overhead_ms=None):
    """Aggregate one reference library over a family set.

    ``overhead_ms`` is the measured fixed cost of one invocation of a CLI-only
    library (msolve).  It is never subtracted from the reported time: it adds a
    separately labelled net-of-overhead view, and a case whose whole runtime is
    inside the floor is excluded from that view and counted.
    """
    family_set = set(families)
    zym_1t = {key: value for key, value in timed.get("zym-1t", {}).items()
              if key[0] in family_set}
    zym = {key: value for key, value in timed.get("zym", {}).items()
           if key[0] in family_set}
    ref = {key: value for key, value in timed.get(lib, {}).items()
           if key[0] in family_set}

    inter = set(zym_1t) & set(ref)
    ratios = []
    net_ratios = []
    net_excluded = 0
    excluded = 0
    for key in inter:
        if ref[key] > 0 and zym_1t[key] > 0:
            ratios.append(zym_1t[key] / ref[key])
            if overhead_ms is not None:
                if ref[key] > overhead_ms:
                    net_ratios.append(zym_1t[key] / (ref[key] - overhead_ms))
                else:
                    net_excluded += 1
        else:
            excluded += 1
    wins = sum(1 for ratio in ratios if ratio < 1.0)
    gm = (math.exp(sum(math.log(ratio) for ratio in ratios) / len(ratios))
          if ratios else None)
    gm_net = (math.exp(sum(math.log(ratio) for ratio in net_ratios)
                       / len(net_ratios)) if net_ratios else None)

    inter_16t = set(zym) & set(ref)
    ratios_16t = []
    excluded_16t = 0
    for key in inter_16t:
        if ref[key] > 0 and zym[key] > 0:
            ratios_16t.append(zym[key] / ref[key])
        else:
            excluded_16t += 1
    wins_16t = sum(1 for ratio in ratios_16t if ratio < 1.0)
    gm_16t = (math.exp(sum(math.log(ratio) for ratio in ratios_16t)
                       / len(ratios_16t)) if ratios_16t else None)

    pair_rows = []
    for key in sorted(inter):
        zym_1t_ms = zym_1t[key]
        ref_ms = ref[key]
        zym_ms = zym.get(key)
        has_net = overhead_ms is not None and ref_ms > overhead_ms
        pair_rows.append({
            "case": key[0],
            "params": key[1],
            "zym_1t_ms": zym_1t_ms,
            "ref_ms": ref_ms,
            "zym_ms": zym_ms,
            "ratio": (zym_1t_ms / ref_ms
                      if ref_ms > 0 and zym_1t_ms > 0 else None),
            "ratio_16t": (zym_ms / ref_ms
                          if zym_ms is not None and ref_ms > 0 and zym_ms > 0
                          else None),
            "net_ref_ms": (ref_ms - overhead_ms) if has_net else None,
            "net_ratio": (zym_1t_ms / (ref_ms - overhead_ms)
                          if has_net and zym_1t_ms > 0 else None),
        })

    return {
        "intersection": len(inter),
        "n_ratios": len(ratios),
        "gm_ratio": gm,
        "zym_wins": wins,
        "excluded_nonpositive": excluded,
        "intersection_16t": len(inter_16t),
        "n_ratios_16t": len(ratios_16t),
        "gm_ratio_16t": gm_16t,
        "zym_16t_wins": wins_16t,
        "excluded_nonpositive_16t": excluded_16t,
        "overhead_ms": overhead_ms,
        "n_ratios_net": len(net_ratios),
        "gm_ratio_net": gm_net,
        "net_excluded_within_floor": net_excluded,
        "zym_1t_pairs": len(zym_1t),
        "zym_pairs": len(zym),
        "ref_pairs": len(ref),
        "pair_rows": pair_rows,
    }


def scope_families(letter, lib):
    """Families of one domain this library is scored on; empty means out of scope."""
    if lib not in DOMAIN_LIBS.get(letter, ()):
        return []
    families = DOMAINS[letter][1]
    narrow = LIB_CASE_SCOPE.get(lib)
    if narrow is None:
        return list(families)
    return [family for family in families if family in narrow]


def lib_families(lib, letters=None):
    """Every family this library is scored on across the requested domains."""
    out = []
    for letter in (letters if letters is not None else sorted(DOMAINS)):
        out.extend(scope_families(letter, lib))
    return out


def scoped_stats(timed, ref_libs, letter=None, overheads=None):
    """{lib: stats} for the libraries in scope, each over its own family set."""
    overheads = overheads or {}
    out = {}
    for lib in ref_libs:
        families = (scope_families(letter, lib) if letter is not None
                    else lib_families(lib))
        if families:
            out[lib] = domain_stats(timed, families, lib,
                                    overheads.get(lib))
    return out


def scoped_libs(letter, ref_libs):
    return [lib for lib in ref_libs if scope_families(letter, lib)]


def summary_table(stats_by_lib):
    """Markdown aggregate table from {lib: stats}."""
    has_overhead = any(stats.get("overhead_ms") is not None
                       for stats in stats_by_lib.values())
    head = ("| lib | intersection | gm_ratio | zym_wins | intersection_16t "
            "| gm_ratio_16t | zym_16t_wins |")
    sep = "|---|---:|---:|---:|---:|---:|---:|"
    if has_overhead:
        head += " gm_ratio_net | n_net |"
        sep += "---:|---:|"
    lines = [head, sep]
    for lib, stats in stats_by_lib.items():
        row = (f"| {lib} | {stats['intersection']} | {fmt_gm(stats['gm_ratio'])} "
               f"| {fmt_wins(stats['zym_wins'], stats['n_ratios'])} "
               f"| {stats['intersection_16t']} | {fmt_gm(stats['gm_ratio_16t'])} "
               f"| {fmt_wins(stats['zym_16t_wins'], stats['n_ratios_16t'])} |")
        if has_overhead:
            row += (f" {fmt_gm(stats.get('gm_ratio_net'))} "
                    f"| {stats.get('n_ratios_net') or 0} |")
        lines.append(row)
    return lines


def detail_table(lib, stats):
    has_net = stats.get("overhead_ms") is not None
    head = ("| case | params | zym-1t ms | " + lib
            + " ms | ratio | zym ms | ratio_16t |")
    sep = "|---|---:|---:|---:|---:|---:|---:|"
    if has_net:
        head += " " + lib + " net ms | net ratio |"
        sep += "---:|---:|"
    lines = [
        f"### {lib} — per-pair detail ({stats['intersection']} intersecting pairs)",
        "",
        head,
        sep,
    ]
    for row in stats["pair_rows"]:
        line = (f"| {row['case']} | `{row['params']}` | {fmt_ms(row['zym_1t_ms'])} "
                f"| {fmt_ms(row['ref_ms'])} | {fmt_ms(row['ratio'])} "
                f"| {fmt_ms(row['zym_ms'])} | {fmt_ms(row['ratio_16t'])} |")
        if has_net:
            line += (f" {fmt_ms(row.get('net_ref_ms'))} "
                     f"| {fmt_ms(row.get('net_ratio'))} |")
        lines.append(line)
    if has_net:
        lines.append("")
        lines.append(
            f"net columns subtract the measured {fmt_ms(stats['overhead_ms'])} ms "
            f"fixed CLI overhead of {lib}; {stats.get('net_excluded_within_floor') or 0} "
            f"pair(s) whose whole runtime is inside that floor are excluded from the "
            f"net geometric mean, never from the raw one.")
    lines.append("")
    return lines


def stats_json(stats):
    """JSON-safe subset of a stats dict (no per-pair payload)."""
    keys = (
        "intersection", "n_ratios", "gm_ratio", "zym_wins",
        "excluded_nonpositive", "intersection_16t", "n_ratios_16t",
        "gm_ratio_16t", "zym_16t_wins", "excluded_nonpositive_16t",
        "overhead_ms", "n_ratios_net", "gm_ratio_net",
        "net_excluded_within_floor",
        "zym_1t_pairs", "zym_pairs", "ref_pairs",
    )
    return {key: stats.get(key) for key in keys}


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Per-domain landscape tables from pairs.tsv.")
    parser.add_argument("--pairs", default=None,
                        help="pairs.tsv path (default: FL_OUT/pairs.tsv or "
                             "benchmarks/compare/results-full-landscape/pairs.tsv)")
    parser.add_argument("--domain", action="append", default=None,
                        help="domain letter A-G; repeatable or comma separated")
    parser.add_argument("--all", action="store_true",
                        help="aggregate table for every domain A-G")
    parser.add_argument("--summary", action="store_true",
                        help="aggregate across domains A-G")
    parser.add_argument("--overhead", action="append", default=None,
                        metavar="LIB=MS",
                        help="measured fixed CLI overhead of one library in ms; "
                             "adds a labelled net-of-overhead view, never "
                             "changes the raw numbers")
    args = parser.parse_args()

    overheads = {}
    for chunk in args.overhead or []:
        name, _, value = chunk.partition("=")
        try:
            overheads[name.strip()] = float(value)
        except ValueError:
            print(f"ERROR: --overhead expects LIB=MS, got {chunk!r}",
                  file=sys.stderr)
            return 2

    pairs_path = Path(args.pairs or (
        Path(os.environ["FL_OUT"]) / "pairs.tsv"
        if os.environ.get("FL_OUT") else DEFAULT_PAIRS))
    if not pairs_path.is_file():
        print(f"ERROR: pairs file not found: {pairs_path}", file=sys.stderr)
        return 1

    selected = []
    if args.domain:
        for chunk in args.domain:
            for letter in chunk.split(","):
                letter = letter.strip().upper()
                if not letter:
                    continue
                if letter not in DOMAINS:
                    print(f"ERROR: unknown domain {letter!r} (A-G)",
                          file=sys.stderr)
                    return 2
                if letter not in selected:
                    selected.append(letter)
    if args.all or (not selected and not args.summary):
        selected = list(DOMAINS)
    selected.sort()

    timed, seen_libs, cases, warnings = load_pairs(pairs_path)
    for warning in warnings:
        print(f"WARN: {warning}", file=sys.stderr)

    ref_libs = sorted((lib for lib in seen_libs if lib not in ZYM_TAGS),
                      key=order_lib)
    if not ref_libs:
        print("WARN: no reference libraries in pairs.tsv", file=sys.stderr)

    print("# Full-landscape report")
    print()
    print(f"source: `{pairs_path}`")
    print()
    print(f"reference legs present: {', '.join(ref_libs) if ref_libs else '—'}")
    print()

    document = {
        "pairs_tsv": str(pairs_path),
        "reference_libraries": ref_libs,
        "domains": {},
        "summary": None,
        "unassigned_cases": sorted(cases - set(FAMILY_TO_DOMAIN)),
    }

    detailed = len(selected) == 1 and not args.all

    for letter in selected:
        title, families = DOMAINS[letter]
        domain_libs = scoped_libs(letter, ref_libs)
        stats_by_lib = scoped_stats(timed, ref_libs, letter, overheads)
        zym_1t_total = len({key for key in timed.get("zym-1t", {})
                            if key[0] in set(families)})
        zym_total = len({key for key in timed.get("zym", {})
                         if key[0] in set(families)})
        document["domains"][letter] = {
            "letter": letter,
            "title": title,
            "families": list(families),
            "libraries": {lib: stats_json(stats)
                          for lib, stats in stats_by_lib.items()},
        }

        print(f"## Domain {letter} — {title}")
        print()
        print(f"families: {', '.join(families)}")
        print()
        print(f"zym-1t timed pairs in this domain: {zym_1t_total}; "
              f"zym timed pairs: {zym_total}")
        print()
        print("\n".join(summary_table(stats_by_lib)))
        print()
        if any(stats["excluded_nonpositive"]
               or stats["excluded_nonpositive_16t"]
               for stats in stats_by_lib.values()):
            print("Pairs with a non-positive min_ms are excluded from the "
                  "geometric mean, never imputed.")
            print()
        if detailed:
            for lib in domain_libs:
                print("\n".join(detail_table(lib, stats_by_lib[lib])))

    if args.summary:
        all_families = []
        for letter in sorted(DOMAINS):
            all_families.extend(DOMAINS[letter][1])
        stats_by_lib = scoped_stats(timed, ref_libs, None, overheads)
        print("## Summary (domains A–G)")
        print()
        print(f"families aggregated: {len(all_families)}")
        print("each library is aggregated only over the domains and cases the "
              "contract assigns to it")
        print()
        print("\n".join(summary_table(stats_by_lib)))
        print()
        document["summary"] = {
            "domains": sorted(DOMAINS),
            "families": all_families,
            "libraries": {lib: stats_json(stats)
                          for lib, stats in stats_by_lib.items()},
        }

    if document["unassigned_cases"]:
        print(f"unassigned cases (not in domains A-G): "
              f"{', '.join(document['unassigned_cases'])}")
        print()

    print("```json")
    print(json.dumps(document, indent=2, ensure_ascii=False, allow_nan=False))
    print("```")
    return 0


if __name__ == "__main__":
    sys.exit(main())
