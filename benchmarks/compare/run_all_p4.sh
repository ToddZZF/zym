#!/usr/bin/env bash
# Reproduce the Phase 4 zym-rules / zym-jit cross-library benchmark.
#
# Requires: cargo, python3 with sympy 1.14, symengine 0.15, numpy (the
# system python3-numpy package is sufficient), and the local Symbolica 3.0.2
# checkout used by benchmarks/symbolica_bench/Cargo.toml.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="$HERE/results-p4"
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
for name in ("sympy", "symengine", "numpy"):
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

echo "== SymPy =="
python3 "$HERE/run_python.py" --lib sympy --p4-only --reps-scale 1.0 > "$OUT/sympy.jsonl"

echo "== SymEngine =="
python3 "$HERE/run_python.py" --lib symengine --p4-only --reps-scale 1.0 > "$OUT/symengine.jsonl"

echo "== NumPy (SymPy lambdify + np.polyval) =="
python3 "$HERE/run_python.py" --lib numpy --p4-only > "$OUT/numpy.jsonl"

echo "== Symbolica (standalone workspace; single thread) =="
cargo build --release --manifest-path "$HERE/../symbolica_bench/Cargo.toml" >/dev/null
"$HERE/../symbolica_bench/target/release/symbolica-bench" | grep '^{' > "$OUT/symbolica.jsonl"

echo "== verifying checksums =="
python3 "$HERE/verify_p4.py" "$OUT" > "$OUT/verification.md"
echo "wrote $OUT/verification.md"
