#!/usr/bin/env bash
# Record one host-drift probe sample.
#
# Usage:
#   benchmarks/compare/run_p5ab_drift.sh <label>
#
# Runs `cross_bench --drift-probe` and appends
#   <label>\t<drift_probe_ms>\t<iso-8601 UTC timestamp>
# to benchmarks/compare/results-p5ab/drift.tsv.  Appending is the point of a
# drift series, so rerunning intentionally adds a new sample rather than
# overwriting the file.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${P5AB_OUT:-$HERE/results-p5ab}"
DRIFT="$OUT/drift.tsv"
ZYM_BIN="$ROOT/target/release/examples/cross_bench"

if [ "$#" -ne 1 ] || [ -z "$1" ]; then
    echo "usage: $0 <label>" >&2
    exit 2
fi
label="$1"
case "$label" in
    *$'\t'*|*$'\n'*)
        echo "ERROR: label must not contain tabs or newlines" >&2
        exit 2
        ;;
esac

cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
mkdir -p "$OUT"

if [ ! -x "$ZYM_BIN" ]; then
    echo "ERROR: missing $ZYM_BIN; run '$HERE/run_p5ab.sh' build-zym" >&2
    exit 1
fi

output="$("$ZYM_BIN" --drift-probe)"
line="$(printf '%s\n' "$output" | grep -m1 '^drift_probe_ms=' || true)"
if [ -z "$line" ]; then
    echo "ERROR: --drift-probe produced no drift_probe_ms line" >&2
    printf '%s\n' "$output" >&2
    exit 1
fi
ms="${line#drift_probe_ms=}"
if [[ ! "$ms" =~ ^[0-9]+([.][0-9]+)?([eE][-+]?[0-9]+)?$ ]]; then
    echo "ERROR: non-numeric drift_probe_ms value: '$ms'" >&2
    exit 1
fi

timestamp="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
printf '%s\t%s\t%s\n' "$label" "$ms" "$timestamp" >> "$DRIFT"
echo "drift: label=$label ms=$ms timestamp=$timestamp -> $DRIFT"
