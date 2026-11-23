#!/usr/bin/env bash
# Interleaved A/B measurement for individual optimization items.
#
# For each case, run zym-1t, zym and symbolica back-to-back in a fresh process
# five times (tag loop innermost so host drift hits every leg equally) and
# persist the raw JSONL under $AB_OUT.  A summary TSV with the per-pair
# min-of-five ratio is written next to the raw logs.
#
# Usage:
#   benchmarks/compare/ab_item.sh <label> <case>[,<case>...] [out-dir]
#
# `out-dir` defaults to benchmarks/compare/results-zv3/item-logs.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
LABEL="${1:?usage: ab_item.sh <label> <case[,case...]> [out-dir]}"
CASES="${2:?usage: ab_item.sh <label> <case[,case...]> [out-dir]}"
OUT="${3:-$HERE/results-zv3/item-logs}"
ZYM_BIN="$ROOT/target/release/examples/cross_bench"
SYM_BIN="$HERE/../symbolica_bench/target/release/symbolica-bench"

cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
mkdir -p "$OUT"

[ -x "$ZYM_BIN" ] || { echo "ERROR: missing $ZYM_BIN" >&2; exit 1; }
[ -x "$SYM_BIN" ] || { echo "ERROR: missing $SYM_BIN" >&2; exit 1; }

IFS=',' read -r -a case_list <<< "$CASES"

raw="$OUT/$LABEL.raw.jsonl"
: > "$raw"
for case in "${case_list[@]}"; do
    for i in 1 2 3 4 5; do
        RAYON_NUM_THREADS=1 "$ZYM_BIN" --only-case "$case" --tag zym-1t >> "$raw"
        "$ZYM_BIN" --only-case "$case" --tag zym >> "$raw"
        "$SYM_BIN" --only-case "$case" --tag symbolica | grep '^{' >> "$raw" || true
    done
done

summary="$OUT/$LABEL.summary.tsv"

# Keep only records that carry a timing; the minimum over the five runs is the
# measured value for every leg (same basis as results-*-isolated).
python3 - "$raw" "$summary" "$LABEL" <<'PY'
import json, math, sys
raw, summary, label = sys.argv[1], sys.argv[2], sys.argv[3]
best = {}
for line in open(raw, encoding="utf-8", errors="replace"):
    line = line.strip()
    if not line.startswith("{"):
        continue
    d = json.loads(line)
    if "min_ms" not in d:
        continue
    key = (d["case"], json.dumps(d.get("params", {}), sort_keys=True,
                                separators=(",", ":")))
    tag = d.get("lib", "?")
    slot = best.setdefault(key, {})
    if tag not in slot or d["min_ms"] < slot[tag]["min_ms"]:
        slot[tag] = d
with open(summary, "w", encoding="utf-8") as fh:
    fh.write(f"# {label}: interleaved fresh-process min-of-5\n")
    fh.write("case\tparams\tzym1t_ms\tzym16t_ms\tsymbolica_ms\tr1t\tr16t\n")
    r1s, r16s = [], []
    for (case, params), tags in sorted(best.items()):
        z1 = tags.get("zym-1t", {}).get("min_ms")
        z16 = tags.get("zym", {}).get("min_ms")
        sym = tags.get("symbolica", {}).get("min_ms")
        r1 = z1 / sym if z1 and sym else float("nan")
        r16 = z16 / sym if z16 and sym else float("nan")
        if not math.isnan(r1):
            r1s.append(r1)
        if not math.isnan(r16):
            r16s.append(r16)
        fh.write(f"{case}\t{params}\t{z1}\t{z16}\t{sym}\t{r1:.4f}\t{r16:.4f}\n")
    if r1s:
        g1 = math.exp(sum(map(math.log, r1s)) / len(r1s))
        g16 = math.exp(sum(map(math.log, r16s)) / len(r16s))
        wins1 = sum(1 for v in r1s if v < 1.0)
        wins16 = sum(1 for v in r16s if v < 1.0)
        fh.write(f"# geomean 1t {g1:.4f} ({wins1}/{len(r1s)} wins); "
                 f"16t {g16:.4f} ({wins16}/{len(r16s)} wins)\n")
        print(f"{label}: 1t geomean {g1:.4f} ({wins1}/{len(r1s)} wins); "
              f"16t {g16:.4f} ({wins16}/{len(r16s)} wins)")
PY
echo "wrote $raw and $summary"
