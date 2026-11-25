#!/usr/bin/env bash
# Peak-memory runs for the Phase 5A/5B heavy cases and leak audits.
#
# Each run is wrapped in /usr/bin/time -v.  Outputs:
#   benchmarks/compare/results-p5ab/memory/<name>.jsonl  (harness stdout)
#   benchmarks/compare/results-p5ab/memory/<name>.time   (time -v stderr)
#
# The two leak audits are run separately (one process each) so every file is
# named after its exact --only-case name.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
MEM="${P5AB_OUT:-$HERE/results-p5ab}/memory"
ZYM_BIN="$ROOT/target/release/examples/cross_bench"
TIME_BIN="/usr/bin/time"

NAMES=(
    fateman_zp
    det_z
    factor_z
    factor_mpoly
    audit_rules_leak
    audit_algebra_leak
    audit_calculus_leak
    audit_groebner_linalg_leak
)

cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
mkdir -p "$MEM"

if [ ! -x "$TIME_BIN" ]; then
    echo "ERROR: $TIME_BIN not found; install GNU time" >&2
    exit 1
fi
if [ ! -x "$ZYM_BIN" ]; then
    echo "ERROR: missing $ZYM_BIN; run '$HERE/run_p5ab.sh' build-zym" >&2
    exit 1
fi

for name in "${NAMES[@]}"; do
    out="$MEM/$name.jsonl"
    time_file="$MEM/$name.time"
    tmp_out="$(mktemp "$MEM/.${name}.stdout.XXXXXX")"
    tmp_time="$(mktemp "$MEM/.${name}.time.XXXXXX")"
    tmp_err="$(mktemp "$MEM/.${name}.stderr.XXXXXX")"
    echo "== memory: $name =="
    rc=0
    "$TIME_BIN" -v -o "$tmp_time" "$ZYM_BIN" \
        --tag "mem-$name" --reps-scale 0.2 --only-case "$name" \
        >"$tmp_out" 2>"$tmp_err" || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "ERROR: memory run '$name' failed with exit $rc" >&2
        sed -n '1,40p' "$tmp_err" >&2 || true
        rm -f "$tmp_out" "$tmp_time" "$tmp_err"
        exit "$rc"
    fi
    mv "$tmp_out" "$out"
    mv "$tmp_time" "$time_file"
    chmod 0644 "$out" "$time_file"
    rm -f "$tmp_err"
    echo "wrote $out ($(wc -l < "$out") records) and $time_file"
done
