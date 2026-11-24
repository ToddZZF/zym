#!/usr/bin/env python3
"""Focused zym-vs-Symbolica comparison and post-fix performance impact.

Symbolica runs single-threaded in this harness, so the fair kernel column is
``zym-1t``; ``zym`` (16 threads) shows what the parallel paths buy.

Usage:
    python3 zym_vs_symbolica.py \
        --pre-full benchmarks/compare/results-p5ab \
        --pre-iso benchmarks/compare/results-p5ab-isolated \
        --post-full benchmarks/compare/results-zv1 \
        --post-iso benchmarks/compare/results-zv1-isolated \
        --out benchmarks/compare/results-zv1/zym_vs_symbolica.md
"""

from __future__ import annotations

import argparse
import glob
import json
import math
import os
import sys

NEW_CASES = {
    "factor_fp", "factor_z", "factor_mpoly", "resultant_z", "discriminant_z",
    "isolate_real_roots", "numerical_roots", "solve_poly_higher",
    "solve_inequality", "rules_factor_expr", "rules_apart", "rules_collect",
    "rules_together", "rules_refine", "calc_series",
}

TOL_EXACT = {"n_factors", "unit", "sign", "bits", "modp", "res", "disc", "deg",
             "eval5", "n", "n_real", "m", "nb", "nsqrt", "nabs", "nlog", "nexp",
             "fx7", "hits"}
TOL_STR = {"sig", "evals", "lead", "top"}
INFO = {"terms", "nodes", "ngroups", "n_terms", "maxres", "ops", "backend",
        "inputs", "outputs", "slots", "instrs"}


def load_dir(path: str) -> dict[str, dict[tuple[str, str], dict]]:
    """tag -> (case, params) -> record with the minimum min_ms."""
    out: dict[str, dict[tuple[str, str], dict]] = {}
    for fp in sorted(glob.glob(os.path.join(path, "*.jsonl"))):
        for raw in open(fp, encoding="utf-8", errors="replace"):
            raw = raw.strip()
            if not raw.startswith("{"):
                continue
            try:
                d = json.loads(raw)
            except json.JSONDecodeError:
                continue
            if "min_ms" not in d or "case" not in d:
                continue
            key = (d["case"], json.dumps(d.get("params", {}), sort_keys=True,
                                         separators=(",", ":")))
            tag = d.get("lib", "?")
            prev = out.setdefault(tag, {}).get(key)
            if prev is None or d["min_ms"] < prev["min_ms"]:
                out[tag][key] = d
    return out


def checksum(text: str) -> dict[str, str]:
    kv: dict[str, str] = {}
    for part in text.split(";"):
        if "=" in part:
            k, v = part.split("=", 1)
            kv[k.strip()] = v.strip()
    return kv


def num_eq(a: str, b: str) -> bool:
    try:
        x, y = float(a), float(b)
    except ValueError:
        return a == b
    if math.isnan(x) and math.isnan(y):
        return True
    return abs(x - y) <= 1e-9 * max(1.0, abs(x), abs(y))


def checksum_diff(zym: dict[str, str], ref: dict[str, str]) -> list[str]:
    diffs: list[str] = []
    for k in sorted(set(zym) | set(ref)):
        if k in INFO:
            continue
        a, b = zym.get(k, "na"), ref.get(k, "na")
        if k in TOL_STR or k in TOL_EXACT:
            ok = a == b
        elif k.startswith("m") or k.startswith("b"):
            try:
                ok = abs(float(a) - float(b)) <= 1e-6
            except ValueError:
                ok = a == b
        else:
            ok = num_eq(a, b)
        if not ok:
            diffs.append(f"{k}: zym={a} symbolica={b}")
    return diffs


def fmt_ms(v: float) -> str:
    if v is None:
        return "—"
    if v < 0.01:
        return f"{v * 1000:.3f} µs"
    if v < 1.0:
        return f"{v * 1000:.1f} µs"
    return f"{v:.2f} ms"


def ratio(a: float | None, b: float | None) -> float | None:
    if a is None or b is None or b == 0:
        return None
    return a / b


def geomean(values: list[float]) -> float:
    if not values:
        return float("nan")
    return math.exp(sum(math.log(v) for v in values) / len(values))


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--pre-full", required=True)
    ap.add_argument("--pre-iso", default=None)
    ap.add_argument("--post-full", required=True)
    ap.add_argument("--post-iso", default=None)
    ap.add_argument("--out", required=True)
    args = ap.parse_args(argv[1:])

    pre = load_dir(args.pre_full)
    post = load_dir(args.post_full)
    pre_iso = load_dir(args.pre_iso) if args.pre_iso else {}
    post_iso = load_dir(args.post_iso) if args.post_iso else {}

    sym = post.get("symbolica", {})
    if not sym:
        print("no symbolica records in the post-fix directory", file=sys.stderr)
        return 1

    lines: list[str] = []
    w = lines.append
    w("# zym vs Symbolica — post-fix re-measurement")
    w("")
    w("Symbolica is single-threaded here; `zym-1t` is the like-for-like column.")
    w("Ratios are zym / Symbolica (lower is better); `win` means zym is faster.")
    w("")

    # ---- per-case table -------------------------------------------------
    rows = []
    for key, s in sym.items():
        case, params = key
        z16 = post.get("zym", {}).get(key)
        z1 = post.get("zym-1t", {}).get(key)
        i16 = post_iso.get("zym", {}).get(key)
        i1 = post_iso.get("zym-1t", {}).get(key)
        isym = post_iso.get("symbolica", {}).get(key)
        base_sym = (isym or {}).get("min_ms", s["min_ms"])
        base16 = (i16 or z16 or {}).get("min_ms")
        base1 = (i1 or z1 or {}).get("min_ms")
        r16 = ratio(base16, base_sym)
        r1 = ratio(base1, base_sym)
        diffs = checksum_diff(checksum((z1 or z16 or {}).get("checksum", "")),
                              checksum(s.get("checksum", "")))
        rows.append({
            "case": case,
            "params": params,
            "zym16": base16,
            "zym1": base1,
            "sym": base_sym,
            "r16": r16,
            "r1": r1,
            "diffs": diffs,
        })

    def table(selected: list[dict], title: str) -> None:
        w(f"## {title}")
        w("")
        w("| case | params | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | checksum |")
        w("|---|---|---:|---:|---:|---:|---:|---|")
        for r in sorted(selected, key=lambda x: (x["r1"] if x["r1"] is not None else 9e9)):
            verdict = "verified" if not r["diffs"] else "**DIFF**: " + "; ".join(r["diffs"][:2])
            r1 = "—" if r["r1"] is None else f"{r['r1']:.2f}×"
            r16 = "—" if r["r16"] is None else f"{r['r16']:.2f}×"
            w(f"| {r['case']} | `{r['params']}` | {fmt_ms(r['zym16'])} | {fmt_ms(r['zym1'])} | "
              f"{fmt_ms(r['sym'])} | {r1} | {r16} | {verdict} |")
        w("")

        if selected:
            v1 = [r["r1"] for r in selected if r["r1"] is not None]
            v16 = [r["r16"] for r in selected if r["r16"] is not None]
            wins1 = sum(1 for v in v1 if v < 1.0)
            wins16 = sum(1 for v in v16 if v < 1.0)
            w(f"- zym-1t: {wins1}/{len(v1)} cases faster; geomean {geomean(v1):.3f}×; "
              f"best {min(v1):.3f}×; worst {max(v1):.2f}×.")
            w(f"- zym 16t: {wins16}/{len(v16)} cases faster; geomean {geomean(v16):.3f}×; "
              f"best {min(v16):.3f}×; worst {max(v16):.2f}×.")
            w("")

    new_rows = [r for r in rows if r["case"] in NEW_CASES]
    legacy_rows = [r for r in rows if r["case"] not in NEW_CASES]
    table(new_rows, "Phase 5A/5B workloads")
    table(legacy_rows, "Legacy and Phase 4 workloads")

    # ---- fix impact -----------------------------------------------------
    w("## Post-fix vs pre-fix performance (same harness, same host)")
    w("")
    w("Ratio = post-fix / pre-fix min_ms from the full suite (lower is faster). "
      "Rows above 1.15× are possible fix costs; rows below 0.87× are wins.")
    w("")
    w("| lib | case | params | pre | post | post/pre |")
    w("|---|---|---|---:|---:|---:|")
    impact = []
    for tag in ("zym", "zym-1t"):
        a = pre.get(tag, {})
        b = post.get(tag, {})
        for key in sorted(set(a) & set(b)):
            p = a[key]["min_ms"]
            q = b[key]["min_ms"]
            if p <= 0:
                continue
            impact.append((tag, key[0], key[1], p, q, q / p))
    impact.sort(key=lambda t: t[5], reverse=True)
    flagged = [t for t in impact if t[5] > 1.15 or t[5] < 0.87]
    for tag, case, params, p, q, r in flagged[:40]:
        w(f"| {tag} | {case} | `{params}` | {fmt_ms(p)} | {fmt_ms(q)} | {r:.2f}× |")
    w("")
    if impact:
        allr = [t[5] for t in impact]
        w(f"- {len(impact)} (lib, case, params) pairs compared; "
          f"geomean {geomean(allr):.3f}×; {len(flagged)} rows outside [0.87, 1.15].")
        w("")

    # ---- fix cost, drift-normalised -------------------------------------
    w("## Fix cost, drift-normalised (ratio-to-Symbolica, isolated best-of-five)")
    w("")
    w("Ratio-of-ratios = (zym/Symbolica post) / (zym/Symbolica pre). This cancels host "
      "drift because both sides are measured against Symbolica in the same window. "
      "1.00 means the fix cost nothing relative to the reference; >1.15 is a measurable "
      "slowdown, <0.87 a win.")
    w("")
    w("| lib | case | params | pre zym/Sym | post zym/Sym | ratio-of-ratios |")
    w("|---|---|---|---:|---:|---:|")
    ror_rows = []
    for tag in ("zym", "zym-1t"):
        for key in sorted(set(pre_iso.get(tag, {})) & set(post_iso.get(tag, {}))):
            pre_z = pre_iso[tag].get(key)
            post_z = post_iso[tag].get(key)
            pre_s = pre_iso.get("symbolica", {}).get(key)
            post_s = post_iso.get("symbolica", {}).get(key)
            if not all((pre_z, post_z, pre_s, post_s)):
                continue
            rp = pre_z["min_ms"] / pre_s["min_ms"]
            rq = post_z["min_ms"] / post_s["min_ms"]
            if rp <= 0:
                continue
            ror_rows.append((tag, key[0], key[1], rp, rq, rq / rp))
    ror_rows.sort(key=lambda t: abs(math.log(t[5])), reverse=True)
    for tag, case, params, rp, rq, ror in ror_rows[:25]:
        w(f"| {tag} | {case} | `{params}` | {rp:.2f}× | {rq:.2f}× | {ror:.2f}× |")
    w("")
    if ror_rows:
        vals = [t[5] for t in ror_rows]
        w(f"- {len(vals)} cases; geomean {geomean(vals):.3f}×; "
          f"{sum(1 for v in vals if v > 1.15)} slower than 1.15×, "
          f"{sum(1 for v in vals if v < 0.87)} better than 0.87×.")
        w("")

    # ---- leaks / memory -------------------------------------------------
    w("## Post-fix leak and memory checks")
    w("")
    leaks = []
    for tag, recs in post.items():
        for key, d in recs.items():
            if key[0] not in ("audit_rules_leak", "audit_algebra_leak"):
                continue
            c = checksum(d.get("checksum", ""))
            try:
                delta = int(c.get("base_big_after", 0)) - int(c.get("base_big", 0))
            except ValueError:
                continue
            p = json.loads(key[1])
            if p.get("managed"):
                leaks.append((p.get("op"), tag, delta, d.get("min_ms", 0.0)))
    if leaks:
        worst = max(leaks, key=lambda t: t[2])
        bad = [t for t in leaks if t[2] != 0]
        w(f"- {len(leaks)} managed leak-audit rows; {len(bad)} with a non-zero "
          f"`base_big` delta; worst `{worst[0]}` delta={worst[2]}.")
        for op, tag, delta, ms in sorted(bad)[:10]:
            w(f"  - FAIL {op} ({tag}): base_big_delta={delta}")
    else:
        w("- no leak-audit rows found")
    mem = os.path.join(args.post_full, "memory")
    for fp in sorted(glob.glob(os.path.join(mem, "*.time"))):
        name = os.path.basename(fp)[:-5]
        peak = None
        for raw in open(fp, encoding="utf-8", errors="replace"):
            if "Maximum resident set size" in raw:
                try:
                    peak = int(raw.split(":")[-1].strip()) / 1024.0
                except ValueError:
                    pass
        if peak is not None:
            w(f"- peak RSS `{name}`: {peak:.2f} MB")
    w("")

    text = "\n".join(lines) + "\n"
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    with open(args.out, "w", encoding="utf-8") as fh:
        fh.write(text)

    # console summary
    v1 = [r["r1"] for r in rows if r["r1"] is not None]
    v16 = [r["r16"] for r in rows if r["r16"] is not None]
    print(f"cases compared: {len(rows)}")
    print(f"zym-1t/Symbolica: geomean {geomean(v1):.3f}x  "
          f"({sum(1 for v in v1 if v < 1)}/{len(v1)} faster)")
    print(f"zym 16t/Symbolica: geomean {geomean(v16):.3f}x  "
          f"({sum(1 for v in v16 if v < 1)}/{len(v16)} faster)")
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
