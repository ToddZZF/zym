#!/usr/bin/env bash
# Reproduce the cross-library benchmark.
#
# Requires:
#   - cargo (release build of zym)
#   - python3 with gmpy2, python-flint, symengine, sympy installed
#
# Results land in benchmarks/compare/results/*.jsonl and tables.md.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="$HERE/results"
mkdir -p "$OUT"

export PATH="${HOME}/.cargo/bin:${PATH}"
cd "$ROOT"

{
  echo "date: $(date -Is)"
  echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
  echo "logical_cores: $(nproc)"
  echo "memory: $(free -h | awk '/^Mem:/{print $2}')"
  echo "kernel: $(uname -srmo)"
  echo "rustc: $(rustc --version)"
  echo "python: $(python3 --version)"
  python3 - <<'PY'
import importlib
for name in ("sympy", "symengine", "flint", "gmpy2"):
    try:
        mod = importlib.import_module(name)
        print(f"{name}: {getattr(mod, '__version__', 'unknown')}")
    except Exception as exc:  # noqa: BLE001
        print(f"{name}: unavailable ({exc})")
PY
} > "$OUT/env.txt" 2>&1

echo "== building zym harness =="
cargo build --release --example cross_bench

echo "== zym (default Rayon threads: $(nproc)) =="
./target/release/examples/cross_bench --tag zym > "$OUT/zym.jsonl"

echo "== zym (RAYON_NUM_THREADS=1) =="
RAYON_NUM_THREADS=1 ./target/release/examples/cross_bench --tag zym-1t > "$OUT/zym-1t.jsonl"

echo "== FLINT (python-flint) =="
python3 "$HERE/run_python.py" --lib flint --reps-scale 1.0 > "$OUT/flint.jsonl"

echo "== gmpy2 =="
python3 "$HERE/run_python.py" --lib gmpy2 --reps-scale 1.0 > "$OUT/gmpy2.jsonl"

echo "== SymEngine =="
python3 "$HERE/run_python.py" --lib symengine --reps-scale 0.5 > "$OUT/symengine.jsonl"

echo "== SymPy (reduced repetitions) =="
python3 "$HERE/run_python.py" --lib sympy --reps-scale 0.2 > "$OUT/sympy.jsonl"

if python3 -c "import ginacsympy" >/dev/null 2>&1; then
  echo "== GinacSym =="
  python3 "$HERE/run_python.py" --lib ginacsym --reps-scale 0.5 > "$OUT/ginacsym.jsonl"
else
  echo "== GinacSym skipped (ginacsympy not installed) =="
fi

if [ -f "$HERE/../symbolica_bench/Cargo.toml" ]; then
  echo "== Symbolica (standalone workspace; single thread) =="
  cargo build --release --manifest-path "$HERE/../symbolica_bench/Cargo.toml" >/dev/null
  "$HERE/../symbolica_bench/target/release/symbolica-bench" | grep '^{' > "$OUT/symbolica.jsonl" || true
else
  echo "== Symbolica skipped (benchmarks/symbolica_bench missing) =="
fi

echo "== merging tables =="
python3 "$HERE/report.py" "$OUT" > "$OUT/tables.md"
echo "wrote $OUT/tables.md"
