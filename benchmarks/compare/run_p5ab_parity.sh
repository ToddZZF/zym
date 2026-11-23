#!/usr/bin/env bash
# One-process-per-tag parity run for the 14 new Phase 5A/5B cases.
#
# Builds all three legs, then runs each tag once with the exact case list and
# a reduced --reps-scale.  Outputs:
#   benchmarks/compare/results-p5ab-parity/<tag>.jsonl
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="$HERE/results-p5ab-parity"
ZYM_BIN="$ROOT/target/release/examples/cross_bench"
SYMBOLICA_BIN="$HERE/../symbolica_bench/target/release/symbolica-bench"
PYTHON_RUNNER="$HERE/run_python.py"

CASES="factor_fp,factor_z,factor_mpoly,resultant_z,discriminant_z,isolate_real_roots,numerical_roots,solve_poly_higher,solve_inequality,rules_factor_expr,rules_apart,rules_collect,rules_together,rules_refine"
TAGS=(zym zym-1t flint sympy symengine numpy symbolica)
SCALE="0.1"

cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
mkdir -p "$OUT"

echo "== building all three legs =="
bash "$HERE/run_p5ab.sh" build-zym
bash "$HERE/run_p5ab.sh" build-symbolica
bash "$HERE/run_p5ab.sh" build-python

# run_case <label> <destination> <plain|json> <command...>
run_case() {
    local label="$1" dest="$2" filter="$3"
    shift 3
    local tmp err rc=0
    tmp="$(mktemp "$OUT/.${label}.stdout.XXXXXX")"
    err="$(mktemp "$OUT/.${label}.stderr.XXXXXX")"
    echo "== $label =="
    "$@" >"$tmp" 2>"$err" || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "ERROR: $label failed with exit $rc" >&2
        sed -n '1,40p' "$err" >&2 || true
        rm -f "$tmp" "$err"
        return "$rc"
    fi
    if [ "$filter" = "json" ]; then
        grep '^{' "$tmp" > "$tmp.filtered" || true
        mv "$tmp.filtered" "$dest"
        rm -f "$tmp"
    else
        mv "$tmp" "$dest"
    fi
    rm -f "$err"
    chmod 0644 "$dest"
    echo "wrote $dest ($(wc -l < "$dest") records)"
}

for tag in "${TAGS[@]}"; do
    dest="$OUT/$tag.jsonl"
    if [ "$tag" = "zym" ]; then
        cmd=("$ZYM_BIN" --only-case "$CASES" --reps-scale "$SCALE" --tag zym)
        filter=plain
    elif [ "$tag" = "zym-1t" ]; then
        cmd=(env RAYON_NUM_THREADS=1 "$ZYM_BIN" \
             --only-case "$CASES" --reps-scale "$SCALE" --tag zym-1t)
        filter=plain
    elif [ "$tag" = "symbolica" ]; then
        cmd=("$SYMBOLICA_BIN" --only-case "$CASES" \
             --reps-scale "$SCALE" --tag symbolica)
        filter=json
    else
        cmd=(python3 "$PYTHON_RUNNER" --lib "$tag" \
             --only-case "$CASES" --reps-scale "$SCALE")
        filter=plain
    fi
    run_case "$tag" "$dest" "$filter" "${cmd[@]}"
done
