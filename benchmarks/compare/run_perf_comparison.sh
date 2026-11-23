#!/usr/bin/env bash
# Full perf-counting comparison run: wall-clock suite + per-pair perf stat.
#
# Writes everything under benchmarks/compare/results-perf/:
#   <leg>.jsonl              fresh full-suite timings (zym, zym-1t, symbolica, refs)
#   drift.tsv                host drift probes (start/mid/end)
#   perf/<tag>.tsv           per-pair instructions/cycles (two-scale regression)
#   perf/<tag>/              raw perf output per run
#
# Usage: bash benchmarks/compare/run_perf_comparison.sh
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="$HERE/results-perf"
ZYM_BIN="$ROOT/target/release/examples/cross_bench"
SYM_BIN="$HERE/../symbolica_bench/target/release/symbolica-bench"

cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
mkdir -p "$OUT/perf"

echo "== rebuild =="
cargo build --release --example cross_bench
cargo build --release --manifest-path "$HERE/../symbolica_bench/Cargo.toml"

# ---- drift probes ----
drift() {
    local label="$1"
    local line ms
    line="$("$ZYM_BIN" --drift-probe)"
    ms="$(printf '%s\n' "$line" | grep -m1 '^drift_probe_ms=' | cut -d= -f2)"
    printf '%s\t%s\t%s\n' "$label" "$ms" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$OUT/drift.tsv"
    echo "drift $label: $ms ms"
}
: > "$OUT/drift.tsv"
drift start

# ---- wall-clock legs (isolated processes, one leg at a time) ----
leg() {
    local name="$1" dest="$OUT/$1.jsonl"
    shift
    local tmp err rc=0
    tmp="$(mktemp)"
    err="$(mktemp)"
    echo "== leg $name =="
    "$@" >"$tmp" 2>"$err" || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "ERROR: leg $name failed (rc=$rc)" >&2
        head -40 "$err" >&2
        rm -f "$tmp" "$err"
        exit "$rc"
    fi
    grep '^{' "$tmp" > "$dest" || true
    rm -f "$tmp" "$err"
    echo "wrote $dest ($(wc -l < "$dest") rows)"
}

leg zym-1t   env RAYON_NUM_THREADS=1 "$ZYM_BIN" --tag zym-1t
drift mid
leg zym      "$ZYM_BIN" --tag zym
leg symbolica "$SYM_BIN" --tag symbolica

# ---- per-pair perf stat: instructions, cycles (single-threaded fair legs) ----
python3 "$HERE/perf_pairs.py" \
    --bin "$ZYM_BIN" --tag zym-1t --env RAYON_NUM_THREADS=1 \
    --pairs-file "$OUT/zym-1t.jsonl" \
    --out "$OUT/perf/zym-1t"

python3 "$HERE/perf_pairs.py" \
    --bin "$SYM_BIN" --tag symbolica \
    --pairs-file "$OUT/symbolica.jsonl" \
    --out "$OUT/perf/symbolica"

drift end
echo "== done; results under $OUT =="
