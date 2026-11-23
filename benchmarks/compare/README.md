# Cross-library benchmark harness

Compares zym against FLINT (python-flint), SymEngine, SymPy and gmpy2 on
identical workloads. The generated report is
[`docs/compare/benchmark-2026-11-19.md`](../../docs/compare/benchmark-2026-11-19.md).

## Requirements

- Rust toolchain (workspace release profile)
- Python 3 with `sympy`, `symengine`, `python-flint`, `gmpy2`, and
  optionally `ginacsympy` (GinacSym; a cp314 manylinux wheel is available).
- Symbolica checkout at `~/Code/symbolica` (optional; `benchmarks/symbolica_bench`
  builds against it with `integer-malachite`, single-threaded). First build is
  ~5 minutes, later runs are seconds.

## Run

```bash
cd /home/todd/Code/zym
bash benchmarks/compare/run_all.sh
```

Individual pieces:

```bash
# zym, default Rayon threads
cargo run --release --example cross_bench

# zym, single-thread baseline
RAYON_NUM_THREADS=1 cargo run --release --example cross_bench -- --tag zym-1t

# one library / one case family
python3 benchmarks/compare/run_python.py --lib flint --only fateman_zp
python3 benchmarks/compare/run_python.py --lib sympy --reps-scale 0.2

# merge JSONL into markdown
python3 benchmarks/compare/report.py benchmarks/compare/results
```

## Layout

| Path | Purpose |
|---|---|
| `examples/cross_bench.rs` | zym workloads, one JSON object per line |
| `run_python.py` | reference-library workloads (SymPy, SymEngine, FLINT, gmpy2, GinacSym), same JSON schema |
| `../symbolica_bench/` | Symbolica leg (separate workspace) |
| `report.py` | merges `results/*.jsonl` into `results/tables.md` |
| `run_all.sh` | full reproducible run + environment capture |
| `results/` | generated JSONL, `tables.md`, `env.txt` |

## Method

- One untimed warm-up, then `reps` timed runs; JSON carries min/median/max.
- Deterministic 64-bit LCG shared by all languages, so the same `params`
  denote the same input in every library.
- A checksum per case (term count, bit length, determinant, RREF rank/den
  digits, solution length, nullity/nonzeros, factor count, ...) verifies the
  libraries computed the same object.
- `zym` and `zym-1t` are separate rows; all reference libraries are
  single-threaded Python calls.
- SymPy's global cache is cleared before each timed expression-construction
  call; other SymPy rows are not cache-cleared (documented limitation).
- New r2/r3 cases: `solve_q_multi`, `rref_z`, `rank_z`, `inv_z`,
  `nullspace_z`; det now runs to n=128 (Z) and n=1024 (F_p).
- GPU (`p2`) reports a cold call and a warm call; both include the library's
  per-call pipeline creation, so the warm number is not steady-state compute.

## Caveats

- No hardware GPU on this machine: `cargo bench --bench p2_gpu_ntt_radix`
  runs on llvmpipe software Vulkan and only validates the pipeline.
- python-flint adds FFI overhead; sub-10 µs cases are upper bounds on the
  FLINT kernel.
- Symbolica is built without a license, so the library restricts itself to one
  thread; compare it with `zym-1t`. Its startup banner is printed to stdout, so
  `run_all.sh` filters lines that do not start with `{`.
- alkahest and CUMODP are not built here.
