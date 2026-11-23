#!/usr/bin/env python3
"""Per-pair perf-stat counting runs (instructions, cycles) for cross_bench legs.

For every (case, params) pair the harness binary is run under
`perf stat -e instructions,cycles` at two repetition scales.  Within one
process the total instruction count is

    total(scale) = fixed + n(scale) * per_call,   n = reps + 2

(1 untimed warm-up + 1 untimed priming call + n timed calls, see
`report`/`timed` in the harnesses).  Solving from two scales eliminates the
fixed part (process startup, harness init, input construction) without a
separate tare run:

    per_call = (total_B - total_A) / (n_B - n_A)

Instructions are deterministic (median over R runs); cycles are reported as
median with min/max spread.  A single-scale timing pass also records a fresh
isolated min_ms per pair for reference.

Usage:
  python3 benchmarks/compare/perf_pairs.py \
      --bin target/release/examples/cross_bench --tag zym-1t \
      --env RAYON_NUM_THREADS=1 \
      --pairs-file benchmarks/compare/results-zv1/zym-1t.jsonl \
      --out benchmarks/compare/results-perf/zym-1t \
      [--cases fateman_zp,... | substring] [--runs 2] [--target-ms 150]

`--pairs-file` is any harness JSONL; pairs are (case, params) rows that
carried a timing (skipped rows are ignored).  Output: `<out>.tsv` plus the
raw perf files under `<out>/`.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import pathlib
import re
import statistics
import subprocess
import sys
import time

PERF_FIELDS = ["value", "unit", "event", "runtime", "pct"]
MAX_REPS = 4000
MAX_SCALE_SECS = 3.0  # never let one perf run exceed ~3 s of measured work


def parse_args() -> argparse.Namespace:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--tag", required=True)
    ap.add_argument("--env", action="append", default=[], help="K=V, repeatable")
    ap.add_argument("--pairs-file", required=True, help="harness JSONL defining pairs")
    ap.add_argument("--out", required=True, help="output prefix; writes <out>.tsv and <out>/")
    ap.add_argument("--cases", default=None, help="comma-separated case names or one substring")
    ap.add_argument("--runs", type=int, default=2, help="perf runs per scale point")
    ap.add_argument("--target-ms", type=float, default=150.0, help="approx measured work per scale-A run")
    ap.add_argument("--scale-ratio", type=float, default=4.0, help="scale B / scale A")
    ap.add_argument("--min-ms", type=float, default=50.0, help="min measured work (ms) per run")
    return ap.parse_args()


def load_pairs(path: pathlib.Path) -> list[dict]:
    pairs: list[dict] = []
    seen = set()
    for line in path.read_text().splitlines():
        try:
            row = json.loads(line)
        except json.JSONDecodeError:
            continue
        if "case" not in row or "params" not in row or "min_ms" not in row:
            continue
        params_str = json.dumps(row["params"], separators=(",", ":"))
        key = (row["case"], params_str)
        if key in seen:
            continue
        seen.add(key)
        pairs.append({"case": row["case"], "params": params_str, "zv1_min_ms": row["min_ms"]})
    return pairs


def select_cases(pairs: list[dict], selector: str | None) -> list[dict]:
    if not selector:
        return pairs
    names = [s.strip() for s in selector.split(",") if s.strip()]
    return [p for p in pairs if p["case"] in names] if len(names) > 1 else [
        p for p in pairs if names[0] in p["case"]
    ]


def run_cmd(cmd: list[str], env: dict[str, str]) -> tuple[str, str]:
    proc = subprocess.run(cmd, capture_output=True, text=True, env=env)
    return proc.stdout, proc.stderr


def harness_once(
    binary: str, tag: str, env: dict[str, str], case: str, params: str, scale: float
) -> tuple[dict | None, float]:
    """One harness run (no perf).  Returns (json row, wall seconds)."""
    cmd = [binary, "--tag", tag, "--only-case", case, "--only-param", params,
           "--reps-scale", f"{scale:.6f}"]
    t0 = time.monotonic()
    out, err = run_cmd(cmd, env)
    wall = time.monotonic() - t0
    rows = [json.loads(l) for l in out.splitlines() if l.startswith("{")]
    row = rows[0] if rows else None
    if row is None:
        print(f"  !! no JSON row for {case} {params}: {err.splitlines()[:2]}", file=sys.stderr)
    return row, wall


def parse_perf_csv(text: str) -> dict[str, float]:
    vals: dict[str, float] = {}
    for line in text.splitlines():
        parts = line.split(",")
        if len(parts) < 3:
            continue
        # perf -x, : value,unit,event,counter-runtime,percentage[,...]
        value_s, unit_s, event = parts[0], parts[1], parts[2]
        if event not in ("instructions", "cycles", "instructions:u", "cycles:u"):
            continue
        try:
            val = float(value_s.replace(",", ""))
        except ValueError:
            continue
        if unit_s in ("k", "M", "G"):
            val *= {"k": 1e3, "M": 1e6, "G": 1e9}[unit_s]
        vals[event.split(":")[0]] = val
    return vals


def perf_once(
    binary: str, tag: str, env: dict[str, str], case: str, params: str,
    scale: float, rawdir: pathlib.Path, label: str,
) -> dict[str, float]:
    rawfile = rawdir / f"{label}.perf"
    cmd = ["perf", "stat", "-x", ",", "-e", "instructions,cycles",
           "-o", str(rawfile), "--",
           binary, "--tag", tag, "--only-case", case, "--only-param", params,
           "--reps-scale", f"{scale:.6f}"]
    out, err = run_cmd(cmd, env)
    if out.strip():
        # keep the harness stdout row for checksum sanity checks
        (rawdir / f"{label}.json").write_text(out)
    vals = parse_perf_csv(rawfile.read_text())
    if not vals:
        raise RuntimeError(f"perf produced no counters ({label}): {err[:400]}")
    return vals


def choose_scales(est_ms: float, target_ms: float, min_work_ms: float, ratio: float) -> tuple[float, float, int, int]:
    """Pick (scaleA, scaleB, nA, nB) given a per-call ms estimate."""
    n_target = target_ms / max(est_ms, 1e-6)
    n_a = max(3, min(int(round(n_target)), MAX_REPS // 2))
    n_b = min(int(n_a * ratio), MAX_REPS)
    # keep each run under the wall budget
    while n_a * est_ms > MAX_SCALE_SECS * 1000 and n_a > 2:
        n_a //= 2
    while n_b * est_ms > MAX_SCALE_SECS * 1000 and n_b > n_a + 2:
        n_b = max(n_a + 2, n_b // 2)
    if n_b <= n_a + 1:
        n_b = n_a + max(2, n_a // 2)
    # symbolica has no reps-scale rounding control beyond base reps; harness
    # rounds to nearest int, so scale = n / base is approximate — nA/nB here
    # are *targets*, the realized n comes from the JSON row of each run.
    return n_a, n_b


def median(vals: list[float]) -> float:
    return statistics.median(vals)


def main() -> int:
    args = parse_args()
    env = dict(os.environ)
    for kv in args.env:
        k, _, v = kv.partition("=")
        env[k] = v

    out = pathlib.Path(args.out)
    rawdir = out.with_suffix("") if out.suffix == ".tsv" else out
    out_tsv = pathlib.Path(str(rawdir) + ".tsv")
    rawdir.mkdir(parents=True, exist_ok=True)
    out_tsv.parent.mkdir(parents=True, exist_ok=True)

    pairs = load_pairs(pathlib.Path(args.pairs_file))
    pairs = select_cases(pairs, args.cases)
    print(f"{len(pairs)} pairs for tag {args.tag}")

    rows: list[dict] = []
    for idx, pair in enumerate(pairs, 1):
        case, params = pair["case"], pair["params"]
        label_base = f"{idx:02d}_{case}"
        safe_params = re.sub(r"[^A-Za-z0-9]+", "-", params)[:40]
        print(f"[{idx}/{len(pairs)}] {case} {params}")

        # 1) fresh timing pass at base reps (also validates checksum row)
        row1, _ = harness_once(args.bin, args.tag, env, case, params, 1.0)
        if row1 is None:
            rows.append({"tag": args.tag, "case": case, "params": params, "error": "no_row"})
            continue
        base_reps = row1["reps"]
        est_ms = max(row1["min_ms"], 1e-6)
        print(f"    base reps={base_reps} min_ms={est_ms:.4f}")

        n_a, n_b = choose_scales(est_ms, args.target_ms, args.min_ms, args.scale_ratio)
        scale_a = n_a / base_reps
        scale_b = n_b / base_reps

        # 2) perf runs at both scales; realized n from each run's JSON row
        def measure(scale: float, sfx: str) -> tuple[float, float, float, int]:
            instrs, cyc, mins, ns = [], [], [], []
            for r in range(args.runs):
                label = f"{label_base}{sfx}_r{r}"
                vals = perf_once(args.bin, args.tag, env, case, params, scale, rawdir, label)
                jf = rawdir / f"{label}.json"
                n = None
                if jf.exists():
                    jrows = [json.loads(l) for l in jf.read_text().splitlines() if l.startswith("{")]
                    if jrows:
                        n = jrows[0]["reps"]
                        mins.append(jrows[0]["min_ms"])
                ns.append(n if n is not None else -1)
                instrs.append(vals["instructions"])
                cyc.append(vals["cycles"])
            return median(instrs), median(cyc), min(mins) if mins else float("nan"), ns[-1]

        instr_a, cyc_a, min_a, nA_real = measure(scale_a, "a")
        instr_b, cyc_b, min_b, nB_real = measure(scale_b, "b")

        nA_eff = nA_real if nA_real and nA_real > 0 else n_a
        nB_eff = nB_real if nB_real and nB_real > 0 else n_b
        calls_a, calls_b = nA_eff + 2, nB_eff + 2

        per_call_instr = (instr_b - instr_a) / max(calls_b - calls_a, 1)
        per_call_cycles = (cyc_b - cyc_a) / max(calls_b - calls_a, 1)
        ipc = per_call_instr / per_call_cycles if per_call_cycles else float("nan")
        instr_min_a = min(instr_a, instr_b) / calls_b  # crude lower bound only

        rec = {
            "tag": args.tag, "case": case, "params": params,
            "base_reps": base_reps, "est_min_ms": est_ms,
            "nA": calls_a, "nB": calls_b,
            "instr_total_A": instr_a, "instr_total_B": instr_b,
            "cycles_total_A": cyc_a, "cycles_total_B": cyc_b,
            "instr_per_call": per_call_instr,
            "cycles_per_call": per_call_cycles,
            "ipc": ipc,
            "fresh_min_ms_A": min_a, "fresh_min_ms_B": min_b,
            "checks": "OK" if instr_b > instr_a else "DEGENERATE",
        }
        rows.append(rec)
        print(
            f"    nA={calls_a} nB={calls_b} instr/call={per_call_instr:,.0f} "
            f"cyc/call={per_call_cycles:,.0f} IPC={ipc:.2f} [{rec['checks']}]"
        )

    fields = ["tag", "case", "params", "base_reps", "est_min_ms", "nA", "nB",
              "instr_total_A", "instr_total_B", "cycles_total_A", "cycles_total_B",
              "instr_per_call", "cycles_per_call", "ipc", "fresh_min_ms_A",
              "fresh_min_ms_B", "checks", "error"]
    with out_tsv.open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=fields, extrasaction="ignore", delimiter="\t")
        w.writeheader()
        for r in rows:
            w.writerow({k: r.get(k, "") for k in fields})
    print(f"wrote {out_tsv}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
