#!/usr/bin/env python3
"""Verify Phase-4 cross-library checksums.

Every Phase-4 benchmark record carries a ``checksum`` string of ``key=value``
pairs. This script groups records by ``(case, params)``, treats the ``zym``
record as the baseline and compares every numeric key against each reference
library. ``hits`` and ``n`` must match exactly; all floats must agree to
``1e-9`` (absolute or relative), except ``tier == "gpu-f32"`` records where the
shader's single-precision arithmetic uses a ``2e-3`` tolerance.

Usage:
    python3 verify_p4.py benchmarks/compare/results-p4
"""

from __future__ import annotations

import glob
import json
import math
import os
import sys

# Keys that are informational, not semantic values.
NON_NUMERIC = {
    "ops", "terms", "instrs", "slots", "inputs", "outputs", "backend",
    "num_terms", "den_terms", "primes", "num_deg", "den_deg", "calls",
    "base_before", "base_after", "scratch_before", "scratch_after",
    "base_big", "scratch_big", "base_big_after", "scratch_big_after",
    "rss_before_kb", "rss_after_kb",
}

EXACT_KEYS = {"n", "hits"}


def parse_checksum(text: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for part in text.split(";"):
        part = part.strip()
        if not part or "=" not in part:
            continue
        key, value = part.split("=", 1)
        out[key.strip()] = value.strip()
    return out


def is_numeric_key(key: str) -> bool:
    if key in NON_NUMERIC:
        return False
    if key in EXACT_KEYS:
        return True
    if key in {"s", "w", "min", "max", "magsum", "rem", "imm", "rel", "iml"}:
        return True
    if key.startswith("v") and key[1:].isdigit():
        return True
    if key.startswith("j") and key[1:].isdigit():
        return True
    if key.startswith("re") or key.startswith("im"):
        return key[2:].isdigit() or key in {"rem", "imm", "rel", "iml", "re0", "im0"}
    return False


def tolerance(params: dict, key: str) -> float:
    tier = params.get("tier", "")
    if "gpu" in str(tier) and "f32" in str(tier):
        return 2e-3
    return 1e-9


def same(a: float, b: float, tol: float) -> bool:
    if math.isnan(a) or math.isnan(b):
        return math.isnan(a) and math.isnan(b)
    if math.isinf(a) or math.isinf(b):
        return a == b
    return abs(a - b) <= tol * max(1.0, abs(a), abs(b))


def main() -> int:
    results_dir = sys.argv[1] if len(sys.argv) > 1 else "benchmarks/compare/results-p4"
    records = []
    for path in sorted(glob.glob(os.path.join(results_dir, "*.jsonl"))):
        with open(path, "r", encoding="utf-8") as fh:
            for line in fh:
                line = line.strip()
                if line.startswith("{"):
                    records.append(json.loads(line))

    groups: dict[tuple, dict[str, dict]] = {}
    for rec in records:
        lib = rec.get("lib", "?")
        key = (rec.get("case"), json.dumps(rec.get("params", {}), sort_keys=True))
        groups.setdefault(key, {})[lib] = rec

    rows: list[tuple[str, str, str, int, float, float, str]] = []
    mismatches = 0
    missing_baseline = 0

    for (case, params_json), by_lib in sorted(groups.items()):
        params = json.loads(params_json)
        baseline_rec = by_lib.get("zym")
        if baseline_rec is None or "checksum" not in baseline_rec:
            missing_baseline += 1
            rows.append((case, params_json, "*", 0, 0.0, 0.0, "no zym baseline"))
            continue
        base = parse_checksum(baseline_rec["checksum"])
        for lib, rec in sorted(by_lib.items()):
            if lib in {"zym", "zym-1t"}:
                continue
            if "checksum" not in rec:
                rows.append((case, params_json, lib, 0, 0.0, 0.0,
                             f"skipped: {rec.get('skipped', '?')}"))
                continue
            other = parse_checksum(rec["checksum"])
            compared = 0
            max_abs = 0.0
            max_rel = 0.0
            bad: list[str] = []
            for key in sorted(set(base) & set(other)):
                if not is_numeric_key(key):
                    continue
                tol = tolerance(params, key)
                if key in EXACT_KEYS:
                    compared += 1
                    try:
                        if int(base[key]) != int(other[key]):
                            bad.append(f"{key}:{base[key]}!={other[key]}")
                    except ValueError:
                        if base[key] != other[key]:
                            bad.append(f"{key}:{base[key]}!={other[key]}")
                    continue
                try:
                    a = float(base[key])
                    b = float(other[key])
                except ValueError:
                    continue
                compared += 1
                if math.isnan(a) and math.isnan(b):
                    continue
                diff = abs(a - b)
                scale = max(1.0, abs(a), abs(b))
                rel = diff / scale
                max_abs = max(max_abs, diff)
                max_rel = max(max_rel, rel)
                if not same(a, b, tol):
                    bad.append(f"{key}:{a:.6e}!={b:.6e}")
            status = "PASS" if not bad else "FAIL " + ", ".join(bad[:4])
            if bad:
                mismatches += 1
            rows.append((case, params_json, lib, compared, max_abs, max_rel, status))

    print("# Phase 4 checksum verification\n")
    print(f"Raw records: {len(records)}; groups: {len(groups)}; "
          f"mismatches: {mismatches}; groups without zym baseline: {missing_baseline}\n")
    print("| Case | Params | Ref | Keys | max abs | max rel | Status |")
    print("|---|---|---|---:|---:|---:|---|")
    for case, params_json, lib, n, max_abs, max_rel, status in rows:
        print(f"| `{case}` | `{params_json}` | {lib} | {n} | "
              f"{max_abs:.3e} | {max_rel:.3e} | {status} |")

    return 1 if mismatches else 0


if __name__ == "__main__":
    sys.exit(main())
