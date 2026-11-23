#!/usr/bin/env python3
"""Function-level callgrind counting runs for cross_bench legs.

For selected (case, params) pairs, runs the harness binary under
`valgrind --tool=callgrind` at two reps scales and solves, per function,

    per_call(fn) = (Ir_B(fn) - Ir_A(fn)) / (calls_B - calls_A)
    calls/rep(fn) = (calls_B(fn) - calls_A(fn)) / (calls_B - calls_A)

which cancels process startup / harness init / input construction exactly
like benchmarks/compare/perf_pairs.py, but additionally yields *who* the
instructions belong to and how many times each function is called per
benchmark call.

Parses `callgrind.out.<pid>` directly (fn/cfn records + `calls=` lines), so
both self-Ir and call counts per function are exact.

Usage:
  python3 benchmarks/compare/callgrind_pairs.py --bin <binary> --tag <tag> \
      --pairs-file <jsonl> --cases case1,case2 --out <dir> [--env K=V ...]
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import pathlib
import re
import subprocess
import sys
import time

MAX_SCALE_SECS = 40.0  # valgrind is ~30-60x slower; keep one run bounded


def parse_args() -> argparse.Namespace:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--tag", required=True)
    ap.add_argument("--env", action="append", default=[])
    ap.add_argument("--pairs-file", required=True)
    ap.add_argument("--cases", required=True, help="comma-separated case names")
    ap.add_argument("--params", default=None, help="comma-separated params strings, aligned with --cases; empty = all params of the case")
    ap.add_argument("--out", required=True)
    ap.add_argument("--target-ms", type=float, default=120.0)
    ap.add_argument("--min-calls", type=int, default=3)
    return ap.parse_args()


def parse_callgrind_counts(path: pathlib.Path) -> tuple[dict[str, int], dict[str, int]]:
    """-> (self_ir per function, call_count per callee function).

    Self Ir comes from `callgrind_annotate` (it correctly separates function
    self costs from caller-side call records, which would otherwise inflate
    totals ~14x on deep call chains).  Call counts are parsed from the raw
    `cfn=`/`calls=` records, which are unambiguous.
    """
    ann = subprocess.run(["callgrind_annotate", "--threshold=100", str(path)],
                         capture_output=True, text=True)
    self_ir: dict[str, int] = {}
    for line in ann.stdout.splitlines():
        m = re.match(r"^\s*([\d,]+) \(\s*[\d.]+%\)  (.*?) \[[^\]]*\]\s*$", line)
        if not m:
            continue
        try:
            ir = int(m.group(1).replace(",", ""))
        except ValueError:
            continue
        self_ir[m.group(2)] = self_ir.get(m.group(2), 0) + ir

    text = path.read_text()
    fn_names: dict[str, str] = {}
    for m in re.finditer(r"^fn=\((\d+)\)[ \t]+([^\n]+)$", text, re.M):
        fn_names[m.group(1)] = m.group(2)
    call_cnt: dict[str, int] = {}
    pending_callee: str | None = None
    for raw in text.splitlines():
        line = raw.strip()
        if line.startswith("fn=("):
            m = re.match(r"fn=\((\d+)\)[ \t]*(.*)$", line)
            if m and m.group(2):
                fn_names.setdefault(m.group(1), m.group(2))
            pending_callee = None
        elif line.startswith("cfn="):
            m = re.match(r"cfn=\((\d+)\)[ \t]*(.*)$", line)
            if not m:
                pending_callee = None
                continue
            if m.group(2):
                # first inline occurrence defines the id's name
                fn_names.setdefault(m.group(1), m.group(2))
            pending_callee = m.group(2) or fn_names.get(m.group(1), f"id:{m.group(1)}")
        elif line.startswith("calls="):
            try:
                cnt = int(line.split("=", 1)[1].split()[0])
            except (ValueError, IndexError):
                cnt = 0
            if pending_callee:
                call_cnt[pending_callee] = call_cnt.get(pending_callee, 0) + cnt
        elif line.startswith(("fn=", "cfn=")):
            pending_callee = None
    return self_ir, call_cnt


def load_pairs(path: pathlib.Path) -> dict[str, list[str]]:
    by_case: dict[str, list[str]] = {}
    for line in path.read_text().splitlines():
        try:
            row = json.loads(line)
        except json.JSONDecodeError:
            continue
        if "case" in row and "params" in row and "min_ms" in row:
            by_case.setdefault(row["case"], []).append(json.dumps(row["params"], separators=(",", ":")))
    return by_case


def main() -> int:
    args = parse_args()
    env = dict(os.environ)
    for kv in args.env:
        k, _, v = kv.partition("=")
        env[k] = v
    outdir = pathlib.Path(args.out)
    outdir.mkdir(parents=True, exist_ok=True)
    pairs_by_case = load_pairs(pathlib.Path(args.pairs_file))
    cases = [c.strip() for c in args.cases.split(",") if c.strip()]
    params_filter = [p.strip() for p in args.params.split("||")] if args.params else None

    summary_rows = []
    for case in cases:
        params_list = pairs_by_case.get(case, [])
        if params_filter and params_filter != [""]:
            keep = params_filter
            params_list = [p for p in params_list if any(k in p for k in keep)]
        for params in params_list:
            label = f"{case}_{re.sub(r'[^A-Za-z0-9]+', '-', params)[:36]}"
            print(f"== {case} {params}")
            # scale probe (no valgrind)
            cmd = [args.bin, "--tag", args.tag, "--only-case", case,
                   "--only-param", params, "--reps-scale", "1"]
            t0 = time.monotonic()
            probe = subprocess.run(cmd, capture_output=True, text=True, env=env)
            probe_ms = None
            try:
                jlines = [l for l in probe.stdout.splitlines() if l.startswith("{")]
                row = json.loads(jlines[0])
                probe_ms = row["min_ms"] * max(row["reps"], 1)  # rough per-run cost
                base_reps = row["reps"]
            except Exception as exc:
                print(f"  !! probe failed: {exc}; stderr={probe.stderr[:200]}")
                continue
            est_call_ms = probe_ms / max(base_reps, 1)
            n_target = args.target_ms / max(est_call_ms, 1e-6)
            n_a = max(args.min_calls, min(int(round(n_target)), 400))
            n_b = n_a * 4
            while n_b * est_call_ms * 50 > MAX_SCALE_SECS * 1000 and n_b > n_a + 2:
                n_b = max(n_a + 2, n_b // 2)
            print(f"   est/call={est_call_ms:.3f}ms nA={n_a} nB={n_b}")

            def run_cg(scale: float, sfx: str):
                cg_out = outdir / f"{label}.{sfx}.callgrind"
                if cg_out.exists():
                    cg_out.unlink()
                subprocess.run(["valgrind", "--tool=callgrind",
                                f"--callgrind-out-file={cg_out}", "--quiet",
                                args.bin, "--tag", args.tag, "--only-case", case,
                                "--only-param", params, "--reps-scale", f"{scale:.6f}"],
                               capture_output=True, text=True, env=env)
                if not cg_out.exists():
                    raise RuntimeError(f"no callgrind output for {label}{sfx}")
                return parse_callgrind_counts(cg_out)

            ir_a, cc_a = run_cg(n_a / base_reps, "a")
            ir_b, cc_b = run_cg(n_b / base_reps, "b")
            denom = max((n_b + 2) - (n_a + 2), 1)
            # join call counts (raw symbol names) to self-Ir names
            # (annotate emits "file:function"; raw names are the suffix)
            ann_keys = list(ir_a.keys() | ir_b.keys())
            def join_calls(raw_name: str) -> float:
                for k in ann_keys:
                    if k.endswith(":" + raw_name):
                        return k
                return ""
            call_counts_by_ann: dict[str, float] = {}
            raw_only_calls: list[tuple[str, float]] = []
            for fn in set(cc_a) | set(cc_b):
                calls = (cc_b.get(fn, 0) - cc_a.get(fn, 0)) / denom
                if calls <= 0:
                    continue
                k = join_calls(fn)
                if k:
                    call_counts_by_ann[k] = call_counts_by_ann.get(k, 0) + calls
                else:
                    raw_only_calls.append((fn, calls))
            fns = set(ir_a) | set(ir_b)
            agg = {}
            for fn in fns:
                per = (ir_b.get(fn, 0) - ir_a.get(fn, 0)) / denom
                calls = call_counts_by_ann.get(fn, 0.0)
                if per > 0 or calls > 0:
                    agg[fn] = (per, calls)
            total_per = (sum(ir_b.values()) - sum(ir_a.values())) / denom
            top = sorted(agg.items(), key=lambda kv: -kv[1][0])[:40]
            raw_only_calls.sort(key=lambda kv: -kv[1])
            with (outdir / f"{label}.tsv").open("w", newline="") as fh:
                w = csv.writer(fh, delimiter="\t")
                w.writerow(["function", "ir_per_call", "calls_per_call", "share"])
                for fn, (per, calls) in top:
                    w.writerow([fn, f"{per:.0f}", f"{calls:.2f}", f"{per / total_per:.3f}" if total_per else ""])
                for fn, calls in raw_only_calls[:15]:
                    w.writerow([f"[calls-only] {fn}", "", f"{calls:.2f}", ""])
            summary_rows.append({
                "case": case, "params": params, "nA": n_a, "nB": n_b,
                "ir_per_call_total": total_per,
                "top_fn": top[0][0] if top else "", "top_ir": top[0][1][0] if top else 0,
            })
            print(f"   total Ir/call={total_per:,.0f}; top: {[(f, round(v[0])) for f, v in top[:5]]}")

    with (outdir / "summary.tsv").open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=["case", "params", "nA", "nB", "ir_per_call_total", "top_fn", "top_ir"])
        w.writeheader()
        for r in summary_rows:
            w.writerow(r)
    print(f"wrote {outdir}/summary.tsv")
    return 0


if __name__ == "__main__":
    sys.exit(main())
