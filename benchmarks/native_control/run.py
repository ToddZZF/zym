#!/usr/bin/env python3
"""Run the native C++ control drivers and compare them with the Python bindings."""

import argparse
import json
import os
import statistics
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PY_RESULTS = os.path.join(HERE, "..", "compare", "results")
OUT = os.path.join(HERE, "results")


def load_jsonl(path):
    out = {}
    with open(path) as fh:
        for line in fh:
            line = line.strip()
            if not line.startswith("{"):
                continue
            r = json.loads(line)
            if "skipped" in r:
                continue
            out[(r["case"], json.dumps(r["params"], sort_keys=True))] = r
    return out


def run_median(exe, runs):
    records = []
    for _ in range(runs):
        out = subprocess.check_output([exe], text=True)
        rec = {}
        for line in out.splitlines():
            if line.startswith("{"):
                r = json.loads(line)
                rec[(r["case"], json.dumps(r["params"], sort_keys=True))] = r
        records.append(rec)
    merged = {}
    for key in records[0]:
        vals = [records[i][key]["min_ms"] for i in range(runs)]
        r = dict(records[0][key])
        r["min_ms"] = statistics.median(vals)
        r["note"] = r["note"] + f" (median of {runs} process runs)"
        merged[key] = r
    return merged


def fmt(v):
    if v < 0.001:
        return f"{v * 1000:.2f} µs"
    if v < 1:
        return f"{v * 1000:.1f} µs"
    return f"{v:.2f} ms"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--work", default="/tmp/ginac_native")
    ap.add_argument("--runs", type=int, default=3)
    args = ap.parse_args()
    os.makedirs(OUT, exist_ok=True)

    pairs = [
        ("flint_cpp", os.path.join(args.work, "flint_bench"), "flint"),
        ("ginacsym_cpp", os.path.join(args.work, "ginacsym_bench"), "ginacsym"),
    ]
    for name, exe, pylib in pairs:
        native = run_median(exe, args.runs)
        with open(os.path.join(OUT, name + ".jsonl"), "w") as fh:
            for key in native:
                fh.write(json.dumps(native[key]) + "\n")
        py = load_jsonl(os.path.join(PY_RESULTS, pylib + ".jsonl"))

        print(f"\n## {pylib}: C++ vs Python binding\n")
        print("| case | params | C++ | Python | py/cpp |")
        print("|---|---|---|---|---|")
        ratios = []
        for key, r in sorted(native.items()):
            if key not in py:
                continue
            p = py[key]["min_ms"]
            ratios.append(p / r["min_ms"])
            params = json.dumps(r["params"], sort_keys=True)
            print(f"| {r['case']} | {params} | {fmt(r['min_ms'])} | {fmt(p)} | "
                  f"{p / r['min_ms']:.2f} |")
        if ratios:
            print(f"\nmedian py/cpp = {statistics.median(ratios):.2f}, "
                  f"range {min(ratios):.2f}-{max(ratios):.2f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
