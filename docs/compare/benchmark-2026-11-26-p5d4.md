# Phase 5D.4 — Multi-core parallel paths (`simplify_fast_batch`, `det_z n>=128`, parallel F4 C-block) (`p5d4`)

- **Report date:** 2026-11-26
- **Benchmark window:** drift probes `2026-11-26T01:42:13Z` → `2026-11-26T02:28:10Z` (3.103 → 2.867 → 2.888 → 3.012 ms, `results-p5d4/drift.tsv`), bracketing the full-suite, memory and isolated campaigns
- **Baseline:** p5d3 (`842110d`, `docs/compare/benchmark-2026-11-25-p5d3.md`) and the 11-library full-landscape campaign (`docs/compare/benchmark-2026-11-25-full-landscape.md`)
- **Artifacts:** `benchmarks/compare/results-p5d4/` (full suite, workspace gates, memory/leak audit, `verification.md`, `scorecard.md`, `item-logs/`), `benchmarks/compare/results-p5d4-isolated/` (11 families: the three affected families plus the nine Phase 4.2 gate families; five fresh-process runs per leg, 385 files)

The sprint targeted the three parallelizable workloads that p5d3 left single-threaded or
core-starved:

1. **`simplify_fast_10k`** — 10,000 independent expressions normalised serially (36.2 ms at 1t, 35.9 ms at 16t).
2. **`det_z` n=128** — the first size above the `n <= 96` single-batch reducer, so it fell into an eight-prime first batch plus tail waves of 32 primes while the 16-thread host idled (21.7 ms 1t, 6.29 ms 16t; FLINT 5.28 ms, GIAC 5.04 ms).
3. **F4 C-block elimination** — AVX2 but single-threaded (49-63% of the F4 time); `katsura6_fp` had no benchmark at all and ran fully serial.

---

## Protocol

**Host.** AMD Ryzen 7 8845H, 8 cores / 16 threads, WSL2 Linux 6.18.58.1, 13 GB RAM. One timing process at a time. The host carries background desktop load (VS Code extension host, agent server); every reported time is a minimum over fresh processes and the drift probes bracket the window. The drift series above (2.87-3.10 ms) is the calmest of the sprint; earlier exploratory runs during heavier desktop load measured the same code 20-40% slower, which is why every scored number is a fresh-process minimum.

**Toolchain.** rustc/cargo 1.100.0; release profile `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`.

**Ratio convention.** `ratio = zym ms / reference ms`; below 1.0 means zym is faster. `zym-1t` is the like-for-like column against single-threaded references; `zym` is the 16-thread build. Reference minima come from the p5d4 isolated pass for FLINT, Symbolica, SymPy, SymEngine and NumPy (same host, same window), and from the full-landscape campaign for GIAC, msolve, Alkahest and SimpliPy, which are not part of the p5ab reference roster.

**A/B protocol.** Every item was gated by interleaved p5d3-vs-p5d4 fresh-process runs (five per leg, tag loop innermost: `p5d3-1t`, `p5d3-16t`, `p5d4-1t`, `p5d4-16t`) plus the standalone `p5d_groebner_linalg` bench at one and sixteen threads of both trees. A parallel path was kept only where the interleaved minimum improved. Raw logs: `results-p5d4/item-logs/ab-p5d3-vs-p5d4.{raw.jsonl,summary.tsv}`, `bench-p5d[34]-groebner-linalg-{1,16}.txt`.

**Hard invariants.** `crates/zym-core/` is untouched (`git status` shows no change under that directory). The 8-crate `wasm32-unknown-unknown --no-default-features` check passes with 0 warnings (`benchmarks/compare/check_workspace.sh` now includes `-p zym-groebner`). Every parallel path falls back to the exact sequential code below its work threshold, and `RAYON_NUM_THREADS=1` and the default 16-thread run produce the identical checksums listed in this report.

---

## Result on one page

| target | before (p5d3) | after (isolated best-of-five) | target | verdict |
|---|---:|---:|---:|---|
| `simplify_fast_10k` 16t | 35.9 ms | **5.81 ms** | < 8.0 ms | **met** (4.85× multi-core scaling; 6.2× faster than the p5d3 ledger number) |
| `det_z` n=128 16t | 6.29 ms | **3.03 ms** | < 4.5 ms | **met** (2.07×; 1.63× faster than FLINT, 1.66× faster than GIAC) |
| `katsura5_fp` 16t | 1.033 ms | **1.084 ms** | < 0.85 ms | miss (the parallel C block is a net loss at its batch sizes; A/B rejected, see Item 3) |
| `katsura6_fp` 16t | not measured (new fixture; 1t 20.66 ms) | **14.72 ms** (1t 20.66 ms) | ≥ 3.5× speedup | miss (1.40×; Amdahl-bound by the serial build/interreduce stages on an 8-core SMT host) |

**Multi-core scaling.**

| workload | 1t | 16t | speedup |
|---|---:|---:|---:|
| `simplify_fast_10k` | 28.169 ms | 5.809 ms | 4.85× |
| `det_z` n=48 | 1.304 ms | 0.399 ms | 3.27× |
| `det_z` n=64 | 2.277 ms | 0.681 ms | 3.35× |
| `det_z` n=96 | 10.822 ms | 1.565 ms | 6.91× |
| `det_z` n=128 | 21.435 ms | 3.033 ms | 7.07× |
| `katsura4_fp` | 0.1036 ms | 0.1066 ms | 0.97× (no parallel path applies) |
| `katsura5_fp` | 1.0658 ms | 1.0844 ms | 0.98× (C block below the parallel gate) |
| `katsura6_fp` (p5d bench) | 20.656 ms | 14.717 ms | 1.40× |

**Reference ratios (16t; before → after).**

| workload | reference | p5d3 | p5d4 |
|---|---|---:|---:|
| `simplify_fast_10k` | Symbolica 95.541 ms | 0.376 | **0.061** |
| `simplify_fast_10k` | Alkahest 69.466 ms | 0.517 | **0.084** |
| `det_z` n=128 | FLINT 4.954 ms | 1.270 | **0.612** |
| `det_z` n=128 | GIAC 5.038 ms | 1.249 | **0.602** |
| `groebner_fp/katsura5_fp` | Symbolica 0.81898 ms | 1.261 | **1.324** |
| `groebner_fp/katsura5_fp` | msolve net 1.36632 ms | 0.756 | **0.794** |
| `groebner_fp/katsura4_fp` | Symbolica 0.19771 ms | 0.540 | **0.539** |
| `groebner_fp/cyclic4_fp` | Symbolica 0.03171 ms | 0.302 | **0.313** |

The before column is the p5d3 timing divided by the same p5d4 isolated reference minimum, so both
columns share one denominator. p5d3 numbers: `simplify_fast_10k` 35.89 ms (p5d3 ledger), `det_z`
n=128 6.293 ms, `katsura5_fp` 1.0326 ms, `katsura4_fp` 0.1067 ms, `cyclic4_fp` 0.00958 ms (all p5d3
isolated best-of-five, `results-p5d3-isolated/`).

---

## Item 1 — Batch parallel symbolic simplification (`crates/zym-rules`)

**Diagnosis.** `simplify_fast_10k` mapped `simplify_fast` over the corpus one expression at a
time. Each call enters the arena's `ScratchScope` (a mutex that serialises concurrent rewrites on
the same arena), rewrites in the scratch region and promotes the result to base, so one shared
arena can never be driven from several threads.

**Design (`engine.rs`).**

- New public API `simplify_fast_batch(&mut Arena, &[ExprId]) -> Vec<ExprId>` and
  `simplify_fast_batch_with_config(&mut Arena, &[ExprId], &RewriteConfig)`, exported from
  `zym_rules`.
- Contiguous chunks of `(len / (threads * 4)).clamp(64, 512)` expressions (65 chunks for 10,000
  expressions on 16 threads). Each chunk runs in a **private `Arena`**: the input DAG is copied in,
  rewritten with the worker's own scratch region (zero contention on the caller's scratch lock or
  on any shard lock), and the chunk result is promoted back by the **caller thread in input
  order**.
- Promotion is **pipelined**: the caller starts copying chunk 0 back while the remaining chunks are
  still being rewritten, buffering any chunk that lands early. Only published input nodes are read
  by the workers; the caller thread is the only writer to the caller arena.
- The copy is **structure-preserving**, not `Arena::copy_expr_from`: the canonical `add`/`mul`
  constructors flatten nested sums and products, which would hand the rewriter a different input
  DAG (and a different no-bloat baseline) than the serial path receives. The copier mirrors
  `promote_to_base` (precomputed `NodeMeta`, translated leaves) and records the
  `(private id, caller id)` correspondence.
- Copy-out is seeded with that correspondence, so every sub-DAG the rewriter left untouched reuses
  the caller's existing `ExprId` instead of being re-interned; results whose canonical content
  equals the input (4,719 of 10,000 on this corpus) copy nothing at all.
- Gates: `exprs.len() < 256`, `rayon::current_num_threads() <= 1`, or `wasm32` take the plain
  sequential loop, so a single-expression call pays no Rayon dispatch.
- `examples/cross_bench.rs` now calls `simplify_fast_batch`, so `zym-1t` measures the fair serial
  baseline and `zym` measures parallel batch throughput.

**A/B ledger.** Interleaved minima (five fresh processes per leg, `ab-p5d3-vs-p5d4.summary.tsv`,
host under desktop load): p5d3 1t 37.32 ms → p5d4 1t 35.66 ms (0.96×); p5d3 16t 32.57 ms → p5d4
16t **8.33 ms** (3.9× in that loaded window). The scored isolated minima on the calm window are
28.169 ms (1t) and **5.809 ms** (16t), a 4.85× speedup; the clean uninstrumented series measured
during implementation was 5.88, 5.95, 6.04, 6.06, 6.14, 6.31 ms. The chunk formula was A/B'd
(one, two, four and eight chunks per thread); the shipped `(len/(4·threads))` split won.

**Determinism and tests.** `batch_simplify_is_identical_on_one_and_many_threads` runs a
1,000-expression random corpus in a one-thread and a four-thread Rayon pool and compares
`NodeMeta.hash64`, recursive node count and `count_ops` for every expression against the direct
per-expression `simplify_fast` result; `batch_simplify_small_and_leaf_batches_use_identical_results`
pins the sub-threshold path. The corpus checksum is identical on every measured leg
(`n=10000;ok=10000;corpus=e4bae59bbc36d9c1;nodes=140833`), and all four managed leak audits report
`base_big_delta = 0`. A temporary debug harness additionally compared all 10,000 outputs
structurally between the two paths (0 mismatches). Numeric `ExprId`s are deterministic for a fixed
thread count (chunk boundaries depend only on length and width); between 1t and 16t the ids differ
because the serial path interns directly, but the canonical content, `NodeMeta.hash64` and every
checksum are identical — the guardrail's requirement.

---

## Item 2 — `det_z` parallel prime waves at n >= 128 (`crates/zym-linalg`)

**Diagnosis.** For `n > 96` the 30-bit multi-modular path ran the eight fixed NTT primes through one
batched LU and then waves of `max(threads*2, 8) = 32` extra primes, reducing every `n x n` matrix
into a flat buffer **serially** before the per-prime SIMD LU. A profile of n=128 (bound 2,421 bits,
60-64 primes) put 20.1 ms of the 22.4 ms single-thread wall in the per-prime AVX2 LU, 2.4-2.6 ms in
the reduction and 0.1-0.3 ms in the CRT.

**Design (`dense/det.rs`).**

- `PARALLEL_WAVE_MIN_DIM = 100`: at n >= 100 the CRT primes are dispatched in **thread-aligned
  waves** of `rayon::current_num_threads()` primes on the persistent `zym_core` work pool (whose
  workers spin between waves; a Rayon dispatch per wave paid its park/wake latency on top of the
  short kernels and was ~40% slower in the A/B).
- Each worker reduces its prime into its own `n x n` `u32` buffer from a **buffer pool reused
  across waves** and runs the AVX2 Montgomery LU in place; the reduction no longer forms a serial
  phase.
- `reduce_i64_mod` skips the hardware division for the `|v| < p` entries the benchmark matrices
  have (only larger entries fall back to `%`).
- The CRT keeps the exact Hadamard-bound / 100-bit stability certification: `need = bits/30 + 3`
  primes guarantee the modulus exceeds the bound, and the early stop is unchanged. Prime order is
  deterministic (NTT primes, then cached descending 30-bit primes).
- Below n=100 nothing changes; the 59-bit scalar and divisor-window routes are untouched.

**Profile (`item-logs/det128-profile.txt`).** 1t: 60 primes in 60 waves, reduce 2.4-2.6 ms, LU
20.1 ms aggregate, CRT 0.12-0.26 ms, wall 22.4-22.9 ms. 16t: 64 primes in 4 waves of 16, reduce
3.1-3.8 ms of aggregate CPU, LU 31-37 ms aggregate, CRT 0.1-0.2 ms, wall 4.6-5.3 ms on the loaded
instrumented run; the clean isolated best-of-five is **3.033 ms** (7.07× over 1t), so the four wave
barriers cost negligible time and the LU throughput is the limit.

**Verification.** `wave_det_matches_reference_on_one_and_many_threads` compares the wave path at 1
and 16 workers, the full `det_modular_30` dispatch and the fraction-free `det_bareiss` against a
closed-form triangular determinant at `n = 64, 96, 128, 160`, plus singular and row-swapped
variants; `fast_reduction_matches_modulo` pins `reduce_i64_mod` against `rem_euclid`. Phase 4.2
gates G01-G04 stay PASS (n=8 1.549×, n=16 1.608×, n=32 1.391×, n=48 0.892× vs FLINT).

---

## Item 3 — Parallel F4 C-block elimination (`crates/zym-groebner`)

**Per-batch shape.** The C block is the largest single stage, and its batches grow with the ideal:

| fixture | batches (s_rows) | C AXPY ops (cops) | C share of 1t |
|---|---|---:|---:|
| `katsura4_fp` | small batches, all below the gate | below the gate | n/a (whole run ≈0.1 ms) |
| `katsura5_fp` | 5, 20, 36, 38, 28, 9, 1 | 3.7k … 642k | ~49% |
| `katsura6_fp` | 7, 32, 76, 143, 133, 92, 45, 11, 1 | up to 21.4M | ~63% |

Raw per-batch traces: `item-logs/f4-katsura-profile.txt`.

**Design (`f4_fast.rs`).**

- The C block now runs through `clear_s_rows`: the same column-major reducer sweep, partitioned
  over the persistent `zym_core` pool by S row. Rows are independent, so every row sees exactly the
  serial sequence of AXPYs; the original row order is restored before the D block, keeping the
  echelonisation and basis insertion byte-identical.
- **Work balance:** rows are assigned longest-processing-time-first onto the least-loaded chunk,
  using the summed pivot span at or after each row's leading column. On the katsura-6 C stage the
  LPT assignment measures 6.05 ms against 6.48 ms for round-robin and 7.45 ms for contiguous
  chunks, which put every heavy row in the first task.
- **Cache-aware gate:** `MIN_S_ROWS_PER_CHUNK = 8` caps active concurrency at `ceil(rows / 8)` so
  small batches never split into one-row slices that re-read the whole reducer set;
  `MIN_C_OPS = 3_000_000` and `MAX_C_CHUNKS = 12` were A/B-tuned (4/6/8/10/12 chunks). A pool
  dispatch that lands after the workers parked costs several hundred microseconds, which a
  sub-millisecond C block cannot repay: `katsura5_fp`'s largest batch is 642k ops (≈0.3-0.4 ms), so
  its C block stays serial by design, while `katsura6_fp`'s four large batches (11.7M-21.4M ops)
  run parallel. This is why the 16-thread `katsura5_fp` leg is unchanged rather than slower: the
  interleaved A/B measured 1.133 → 1.075 ms (1.05×), inside the ±5% noise band of the serial path.
- `rayon` is **not** added to `zym-groebner`: dispatch uses `zym_core::for_each`/`map`, whose width
  policy is mirrored by a local `worker_width()` helper (honours `RAYON_NUM_THREADS`, otherwise host
  parallelism), so microsecond batches stay serial without initialising any pool.
- The **dense reducer/S-row build** was A/B-tested in parallel (`total_rows >= 128`) and rejected:
  on `katsura5_fp` a pool dispatch per batch cost more than the entire 0.25 ms build (regression
  0.74 → 2.89 ms of stage time in the interleaved profile), and it did not improve `katsura6_fp`
  either. It is serial deliberately; the comment in the source records this.

**Results (p5d bench, best of three rounds).**

| fixture | 1t | 16t | speedup |
|---|---:|---:|---:|
| `katsura4_fp` | 98.8 µs | 101.8 µs | 0.97× |
| `cyclic4_fp` | 9.36 µs | 9.35 µs | 1.00× |
| `katsura5_fp` | 1110.2 µs | 1154.1 µs | 0.96× |
| `katsura6_fp` | 20656.1 µs | 14717.0 µs | **1.40×** |

The isolated cross_bench legs agree: `katsura4_fp` 0.1036/0.1066 ms, `katsura5_fp` 1.0658/1.0844 ms,
`cyclic4_fp` 0.00996/0.00992 ms. Against references: `katsura5_fp` 16t is 1.32× Symbolica (0.819 ms)
and 0.79× msolve net (1.366 ms) — still ahead of msolve; `katsura4_fp` 16t is 0.54× Symbolica,
`cyclic4_fp` 0.31×.

**Determinism and tests.** `clear_s_rows_is_identical_on_one_and_many_workers` drives the primitive
with 24 synthetic rows at width 1 and 8 and asserts byte-identical rows; the `groebner_suite`
differential tests compare F4 with Buchberger element-for-element on katsura-4 and katsura-5, and
`f4_katsura6_is_a_reduced_groebner_basis` certifies the katsura-6 basis (every S-polynomial reduces
to zero, every element is monic and reduced against the others) and pins a second run to the same
result. The standalone bench prints an FNV digest of every basis: `katsura5_fp`
`6140477e3e469a06` and `katsura6_fp` `937055518b367fbe` are identical at 1 and 16 threads
(`item-logs/bench-p5d-groebner-linalg-{1,16}.txt`).

**Why the 3.5× katsura-6 target is not reachable on this host.** The C block is ~63% of the serial
run and already runs at ~0.7 cycles per AXPY (vectorised Montgomery); the other ~37% (build 3-4 ms,
final interreduce ~2.5 ms, spoly/pre/D ~2 ms) stays serial. Amdahl with the measured ~4× AVX2
ceiling of this 8-core/16-thread SMT host bounds the total at `1 / (0.37 + 0.63/4) ≈ 2.0×`; the
measured result is 1.40× (14.72 vs 20.66 ms). Parallelising the build was a measured regression
(above); parallelising the final interreduce would add another dispatch whose wake alone is a
sixth of the remaining serial time. The result is reported as a miss with the evidence rather than
as a met target.

---

## Workspace gates

| gate | result | evidence |
|---|---|---|
| `cargo test --workspace --release` | **PASS** | `results-p5d4/logs/cargo-test.log` |
| `cargo test --workspace` (debug) | **PASS** (71 suites) | `results-p5d4/logs/cargo-test-debug.log` |
| `cargo check --workspace --all-targets` | **PASS, 0 warnings** | `results-p5d4/logs/cargo-check-all-targets.log` |
| `cargo fmt --all --check` | **PASS** | `results-p5d4/logs/cargo-fmt-check.log` |
| wasm32 8-crate `--no-default-features` | **PASS, 0 warnings** | `results-p5d4/logs/cargo-check-wasm32.log` |
| `cargo bench --bench p0_arena_intern` | **PASS** (zero-allocation assertions held) | `results-p5d4/logs/cargo-bench-p0-arena-intern.log` |
| kernel integrity (no edits during the window) | **PASS** (`KERNEL_EDITS: none`) | `results-p5d4/logs/kernel-hashes-current.txt` |

The wasm command is now
`cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus -p zym-groebner --no-default-features`
(0 warnings). The p0 bench ran while the host was loaded (276/274/634 ms vs p5d3's 202/199/520 ms);
its zero-allocation assertions are the gate and they held — `crates/zym-core/` is untouched and the
bench's code path is unchanged, so the difference is host drift, matching the drift series.

---

## Checksums, leaks and `wasm32`

- **Checksums.** `verify_p5ab.py` on the full suite: 1,146 records, 221 groups, **0 mismatches, 0 unverified**. On the isolated pass: 1,135 records, 41 groups, **0 mismatches, 0 unverified** (`logs/verify-full.txt`, `logs/verify-isolated.txt`). Every checksum is byte-identical between `zym` and `zym-1t`, including `simplify_fast_10k` (`nodes=140833`) and the `det_z` digit counts.
- **Scorecard.** `score_p5ab.py`: **PASS — gates 18/18, 0 mismatches, 0 unverified, 0 flags, 0 leaks** (`scorecard.md`, `flags.tsv` with 0 data rows, 92 leak rows all `ok`).
- **Managed leaks.** All four `audit_*_leak` cases report `base_big_delta = 0` and `scratch_big_delta = 0` for every operation, managed and unmanaged; peak RSS of the audited processes is 8.2 MB (`det_z`) and 11.0 MB (`audit_rules_leak`).
- **`wasm32`.** The 8-crate check is warning-free; the batch/simplification path is `#[cfg(not(target_arch = "wasm32"))]`, `clear_s_rows` degrades to the inline sweep, and `det`'s wave path calls only `zym_core::map`/`zym_gpu` kernels that already build for wasm.

---

## Remaining gaps

1. **`katsura6_fp` 16t = 1.40×**, short of the 3.5× target. The C block scales 2.3-3× per batch (6.05 ms vs 14.1 ms of serial C), but the serial build (~3 ms) and final interreduce (~2.5 ms) cap the total. A blocked triangular-solve C kernel or a parallel interreduce are the next candidates; both are larger changes than this sprint's scope and were not a net win in their quick A/B forms.
2. **`katsura5_fp` 16t = 1.084 ms**, short of the 0.85 ms target. Its C total is ~0.6 ms and one parked-pool dispatch costs ~0.5-1 ms, so the parallel path loses; it is gated off by `MIN_C_OPS = 3M` and the bench/suite show no regression. Beating Symbolica here needs kernel work, not threading.
3. **`det_z` n=128** meets the 4.5 ms target with margin (3.03 ms), but it is the part of this sprint most sensitive to host load: exploratory runs during desktop load measured 4.2-4.6 ms. The isolated campaign (calm window) is the scored basis.
4. **`simplify_fast_10k`** meets the 8.0 ms target at 5.81 ms with 4.85× scaling; the last ~1 ms is the serial promotion tail and the 8-core SMT host's ~4-5× AVX2 ceiling.
5. **Determinism nuance.** Structural identity between 1t and 16t is proven and checksummed; numeric `ExprId`s are deterministic per thread count but not across thread counts (the serial path interns directly). No gate depends on cross-thread-count ids.
