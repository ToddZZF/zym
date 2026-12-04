# `benchmarks/` vs `benches/`

Two directories, two jobs — they are deliberately not merged.

- **`benches/`** — Criterion micro-benchmarks owned by the crate workspace.
  Every file is registered as a `[[bench]]` in the root `Cargo.toml` and run
  with `cargo bench --bench <name>`. These are the regression gates the CI
  discipline depends on (`arena_intern` must stay at 0 allocations, the
  nonlinear DC/transient benches are compared against the previous release).
- **`benchmarks/`** — cross-language studies and harnesses that shell out to
  other ecosystems: `compare/` (SymPy, SymEngine, python-flint, gmpy2,
  Symbolica), `native_control/`, `symbolica_bench/`, `p45_simplipy/`, and
  `python/` (Python-side batch harnesses). Results under `*/results-*` are
  historical captures; do not rewrite them when code changes.

Rule of thumb: if it runs under `cargo bench` and guards a Rust hot path, it
belongs in `benches/`; if it compares Zym against another language or records
a published report, it belongs in `benchmarks/`.

`examples/cross_bench.rs` deliberately stays in `examples/`: the
`benchmarks/compare/` harnesses and the published `results-*` captures invoke
it by that exact path (`cargo run --release --example cross_bench`).
