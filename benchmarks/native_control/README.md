# Native C++ control for the Python bindings

Measures how much of the Python-binding numbers in the main comparison is
wrapper overhead. The same inputs are replayed through native C++ drivers for
FLINT and GinacSym, and compared with the `python-flint` / `ginacsympy` rows.

## Build (no root, ~10–15 min first time)

```bash
bash build.sh
```

`build.sh` downloads the distro `libflint-dev 3.4.0`, `libcln-dev 1.3.7`,
`libgmp-dev`, `libmpfr-dev` packages into a local sysroot under
`/tmp/ginac_native`, builds GinacSym 1.0.7 from `~/Code/ginacsym` against it,
and compiles:

- `flint_bench.cpp` — nmod_poly / fmpz_poly / fmpz_mat / nmod_mat / nmod_mpoly
- `ginacsym_bench.cpp` — expand / gcd / det / lsolve / inverse / rank

Use `NATIVE_WORK=/some/dir` and `GINACSYM_SRC=/path/to/ginacsym` to override
paths.

## Run

```bash
python3 run.py --runs 3
```

It runs each driver three times, takes the median of the per-case minima,
writes `results/flint_cpp.jsonl` and `results/ginacsym_cpp.jsonl`, and prints
`py/cpp` ratios against `../compare/results/{flint,ginacsym}.jsonl`.

## Result summary (2026-11-20)

- GinacSym: median `py/cpp = 0.98`, range 0.88–1.37. The only visible wrapper
  cost is medium GCD (+154 µs absolute); everything ≥1 ms is within ±12%.
- FLINT: median `py/cpp = 0.97`, range 0.82–1.54. Python is often *faster*
  because the python-flint wheel bundles its own optimized FLINT build, while
  the native driver links the distro FLINT 3.4.0. Small medium GCD shows about
  +19 µs of Python wrapper cost.
- GinacSym API trap: the binding uses `expandflint()`, not GiNaC's generic
  `ex::expand()`; the latter is ~100× slower on Fateman d=14. The native
  driver must call `expandflint()` for an apples-to-apples comparison.
