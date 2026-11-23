#!/usr/bin/env bash
# Phase 5A/5B cross-library benchmark runner: one leg per invocation.
#
# Usage:
#   benchmarks/compare/run_p5ab.sh build-zym
#   benchmarks/compare/run_p5ab.sh build-symbolica
#   benchmarks/compare/run_p5ab.sh build-python
#   benchmarks/compare/run_p5ab.sh zym
#   benchmarks/compare/run_p5ab.sh zym-1t
#   benchmarks/compare/run_p5ab.sh refs
#
# Every leg writes to benchmarks/compare/results-p5ab/<leg>.jsonl.  Output is
# first written to a temporary file and only moved into place when the leg
# exits successfully, so a failure never leaves a truncated result behind.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${P5AB_OUT:-$HERE/results-p5ab}"
ZYM_BIN="$ROOT/target/release/examples/cross_bench"
SYMBOLICA_BIN="$HERE/../symbolica_bench/target/release/symbolica-bench"

cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
mkdir -p "$OUT"

usage() {
    sed -n '2,15p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

build_zym() {
    echo "== building zym harness =="
    cargo build --release --example cross_bench
}

build_symbolica() {
    echo "== building Symbolica harness =="
    cargo build --release --manifest-path "$HERE/../symbolica_bench/Cargo.toml"
}

build_python() {
    echo "== checking Python harness and reference libraries =="
    python3 - "$HERE/run_python.py" <<'PY'
import importlib
import sys

path = sys.argv[1]
with open(path, "r", encoding="utf-8") as fh:
    compile(fh.read(), path, "exec")
print(f"compiled: {path}")

missing = []
for name in ("sympy", "symengine", "flint", "gmpy2", "numpy"):
    try:
        mod = importlib.import_module(name)
    except Exception as exc:  # noqa: BLE001
        missing.append(f"{name}: {type(exc).__name__}: {exc}")
        continue
    print(f"{name}: {getattr(mod, '__version__', 'unknown')}")
if missing:
    print("missing Python legs:", file=sys.stderr)
    for item in missing:
        print(f"  {item}", file=sys.stderr)
    sys.exit(1)
PY
}

# run_leg <label> <destination> <plain|json> <command...>
run_leg() {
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
        # Symbolica prints a restricted-license banner before its records.
        grep '^{' "$tmp" > "$tmp.filtered" || true
        mv "$tmp.filtered" "$dest"
        rm -f "$tmp"
    else
        mv "$tmp" "$dest"
    fi
    rm -f "$err"
    chmod 0644 "$dest"
    echo "wrote $dest ($(wc -l < "$dest") lines)"
}

run_zym() {
    build_zym
    run_leg "zym" "$OUT/zym.jsonl" plain \
        "$ZYM_BIN" --tag zym
}

run_zym_1t() {
    build_zym
    run_leg "zym-1t" "$OUT/zym-1t.jsonl" plain \
        env RAYON_NUM_THREADS=1 "$ZYM_BIN" --tag zym-1t
}

run_refs() {
    if [ ! -f "$HERE/run_python.py" ]; then
        echo "ERROR: missing $HERE/run_python.py" >&2
        exit 1
    fi
    if [ ! -x "$SYMBOLICA_BIN" ]; then
        echo "ERROR: missing $SYMBOLICA_BIN; run '$0 build-symbolica' first" >&2
        exit 1
    fi
    local lib
    for lib in flint sympy symengine numpy gmpy2; do
        run_leg "$lib" "$OUT/$lib.jsonl" plain \
            python3 "$HERE/run_python.py" --lib "$lib"
    done
    run_leg "symbolica" "$OUT/symbolica.jsonl" json "$SYMBOLICA_BIN"
}

case "${1:-}" in
    build-zym)
        build_zym
        ;;
    build-symbolica)
        build_symbolica
        ;;
    build-python)
        build_python
        ;;
    zym)
        run_zym
        ;;
    zym-1t)
        run_zym_1t
        ;;
    refs)
        run_refs
        ;;
    *)
        usage >&2
        exit 2
        ;;
esac
