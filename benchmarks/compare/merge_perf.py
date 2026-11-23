#!/usr/bin/env python3
"""Merge per-pair perf counters with fresh wall-clock into one table.

Inputs (under benchmarks/compare/results-perf/):
  perf/zym-1t.tsv, perf/symbolica.tsv   from perf_pairs.py
  zym-1t.jsonl, symbolica.jsonl         full-suite legs
  ../results-zv1-isolated/*.jsonl       prior-session isolated timings (reference only)

Output: perf/pairs.tsv (machine) and perf/pairs.md (markdown), sorted by
instruction ratio zym/symbolica descending.
"""

from __future__ import annotations

import csv
import json
import math
import pathlib
import statistics
import sys

ROOT = pathlib.Path(__file__).resolve().parent
BASE = ROOT / "results-perf"


def load_perf(path: pathlib.Path) -> dict[tuple[str, str], dict]:
    out = {}
    if not path.exists():
        return out
    with path.open() as fh:
        for row in csv.DictReader(fh, delimiter="\t"):
            key = (row["case"], row["params"])
            out[key] = row
    return out


def load_jsonl(path: pathlib.Path) -> dict[tuple[str, str], dict]:
    out = {}
    if not path.exists():
        return out
    for line in path.read_text().splitlines():
        try:
            r = json.loads(line)
        except json.JSONDecodeError:
            continue
        if "case" in r and "min_ms" in r:
            key = (r["case"], json.dumps(r["params"], separators=(",", ":")))
            out[key] = r
    return out


def fnum(x: str) -> float:
    try:
        return float(x)
    except (TypeError, ValueError):
        return float("nan")


def main() -> int:
    pz = load_perf(BASE / "perf" / "zym-1t.tsv")
    ps = load_perf(BASE / "perf" / "symbolica.tsv")
    jz = load_jsonl(BASE / "zym-1t.jsonl")
    js = load_jsonl(BASE / "symbolica.jsonl")
    jz_iso = load_jsonl(ROOT / "results-zv1-isolated" / "zym-1t.jsonl")
    js_iso = load_jsonl(ROOT / "results-zv1-isolated" / "symbolica.jsonl")

    keys = sorted(set(pz) & set(ps))
    rows = []
    for case, params in keys:
        z, s = pz[(case, params)], ps[(case, params)]
        zi, si = fnum(z.get("instr_per_call")), fnum(s.get("instr_per_call"))
        zc, sc = fnum(z.get("cycles_per_call")), fnum(s.get("cycles_per_call"))
        wall_z = jz.get((case, params), {}).get("min_ms")
        wall_s = js.get((case, params), {}).get("min_ms")
        iso_z = jz_iso.get((case, params), {}).get("min_ms")
        iso_s = js_iso.get((case, params), {}).get("min_ms")
        rows.append({
            "case": case,
            "params": params,
            "zym_instr": zi,
            "sym_instr": si,
            "instr_ratio": zi / si if si and si > 0 else float("nan"),
            "zym_ipc": zi / zc if zc and zc > 0 else float("nan"),
            "sym_ipc": si / sc if sc and sc > 0 else float("nan"),
            "wall_ms_z": wall_z,
            "wall_ms_s": wall_s,
            "wall_ratio": (wall_z / wall_s) if (wall_z and wall_s) else float("nan"),
            "iso_ratio": (iso_z / iso_s) if (iso_z and iso_s) else float("nan"),
        })
    rows.sort(key=lambda r: -(r["instr_ratio"] if r["instr_ratio"] == r["instr_ratio"] else -1))

    out_tsv = BASE / "perf" / "pairs.tsv"
    fields = list(rows[0].keys()) if rows else ["case", "params"]
    with out_tsv.open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=fields, delimiter="\t")
        w.writeheader()
        for r in rows:
            w.writerow(r)

    def fmt(x, nd=2):
        return f"{x:.{nd}f}" if x == x else "-"

    md = BASE / "perf" / "pairs.md"
    with md.open("w") as fh:
        fh.write("| case | params | zym Ir/call | Sym Ir/call | Ir 比 | zym IPC | Sym IPC | 墙钟比(fresh) | 墙钟比(iso, 参照) |\n")
        fh.write("|---|---|---:|---:|---:|---:|---:|---:|---:|\n")
        for r in rows:
            fh.write(
                f"| {r['case']} | `{r['params']}` | {r['zym_instr']:,.0f} | {r['sym_instr']:,.0f} | "
                f"{fmt(r['instr_ratio'])}× | {fmt(r['zym_ipc'])} | {fmt(r['sym_ipc'])} | "
                f"{fmt(r['wall_ratio'])}× | {fmt(r['iso_ratio'])}× |\n")
        slow = [r for r in rows if r["instr_ratio"] > 1.5]
        slow_wall = [r for r in rows if r["wall_ratio"] > 1.5]
        fh.write(f"\npairs={len(rows)}; Ir比>1.5: {len(slow)}; 墙钟比>1.5: {len(slow_wall)}\n")

    print(f"wrote {out_tsv} and {md}")
    for r in rows[:25]:
        print(f"{r['case']:22} {r['params'][:40]:40} Ir {fmt(r['instr_ratio'])}x wall {fmt(r['wall_ratio'])}x")
    return 0


if __name__ == "__main__":
    sys.exit(main())
