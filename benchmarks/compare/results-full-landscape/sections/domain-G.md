# Domain G — numerical JIT and batch evaluation

families: jit_eval_medium, jit_eval_large_dag

zym-1t timed pairs in this domain: 12; zym timed pairs: 12

## Aggregate per reference library
| lib | intersection | gm_ratio | zym_wins | intersection_16t | gm_ratio_16t | zym_16t_wins |
|---|---:|---:|---:|---:|---:|---:|
| symbolica | 6 | 0.238 | 5/6 | 6 | 0.079 | 6/6 |
| numpy | 6 | 0.109 | 5/6 | 6 | 0.036 | 6/6 |
| alkahest | 7 | 0.144 | 7/7 | 7 | 0.056 | 7/7 |

## Per-pair detail
### symbolica — per-pair detail (6 intersecting pairs)

| case | params | zym-1t ms | symbolica ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.37498 | 4.32853 | 1.01073 | 0.53888 | 0.124495 |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.11201 | 2.88852 | 0.0387776 | 0.1122 | 0.0388434 |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.7326 | 111.676 | 0.391603 | 4.39185 | 0.0393267 |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042419 | 0.108453 | 0.391128 | 0.04222 | 0.389293 |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.83154 | 7.27891 | 0.389006 | 0.309139 | 0.0424705 |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003837 | 0.049042 | 0.0782391 | 0.003878 | 0.0790751 |

### numpy — per-pair detail (6 intersecting pairs)

| case | params | zym-1t ms | numpy ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.37498 | 29.9928 | 0.145868 | 0.53888 | 0.017967 |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.11201 | 10.3458 | 0.0108266 | 0.1122 | 0.010845 |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.7326 | 68.0973 | 0.642208 | 4.39185 | 0.0644937 |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042419 | 0.055724 | 0.761234 | 0.04222 | 0.757663 |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.83154 | 2.72993 | 1.03722 | 0.309139 | 0.11324 |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003837 | 1.87392 | 0.00204758 | 0.003878 | 0.00206946 |

### alkahest — per-pair detail (7 intersecting pairs)

| case | params | zym-1t ms | alkahest ms | ratio | zym ms | ratio_16t |
|---|---:|---:|---:|---:|---:|---:|
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.37498 | 45.0591 | 0.0970942 | 0.53888 | 0.0119594 |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 0.11201 | 6.72725 | 0.0166502 | 0.1122 | 0.0166784 |
| jit_eval_large_dag | `{"phase":"compile","variant":"scalar"}` | 0.036609 | 0.197039 | 0.185796 | 0.035968 | 0.182543 |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 43.7326 | 50.8975 | 0.85923 | 4.39185 | 0.0862881 |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 0.042419 | 0.050084 | 0.846957 | 0.04222 | 0.842984 |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.83154 | 3.27871 | 0.863615 | 0.309139 | 0.0942867 |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 0.003837 | 0.554168 | 0.00692389 | 0.003878 | 0.00699788 |

## What the domain shows

Batch evaluation is zym's widest margin in this campaign. Aggregated over the pairs each reference shares with zym-1t, the geometric-mean ratio is 0.238 against symbolica (4.2x faster), 0.109 against numpy (9.2x) and 0.144 against alkahest (6.9x); at 16 threads the same ratios are 0.079, 0.036 and 0.056 (12.6x, 27.7x and 17.8x). The gap is in absolute time, not a ratio artefact: on `jit_eval_medium` at 1,000,000 points zym takes 4.391848 ms against alkahest 50.897481 ms (11.6x), numpy 68.097283 ms (15.5x) and symbolica 111.675933 ms (25.4x); at 65,536 points it is 0.309139 ms against 3.278712 / 2.729934 / 7.278915 ms (10.6x / 8.8x / 23.5x). The margin collapses as the batch shrinks — at 1,024 points zym is 0.04222 ms versus alkahest 0.050084 ms (1.19x), numpy 0.055724 ms (1.32x) and symbolica 0.108453 ms (2.57x) — the signature of fixed per-call cost dominating a sub-millisecond computation.

On the 65,536-point shared DAG the picture changes: zym is 0.53888 ms against symbolica 4.328529 ms (8.0x), numpy 29.992788 ms (55.7x) and alkahest 45.059095 ms (83.6x). symbolica's scalar evaluator, the slowest reference on the medium expression at large batches, is the closest reference here, so shared-subexpression reuse buys more than vector width on this shape — the DAG is a degree-5 polynomial in six variables with 252 shared monomials plus 300 occurrences of one shared pair (`examples/cross_bench.rs:662-664`), which zym compiles to 525 instructions in 216 slots (compile checksum).

Two single-thread losses are reported as measured, not smoothed over: **numpy is 3.59% faster at 65,536 points on `jit_eval_medium`** (2.729934 vs 2.831544 ms, ratio 1.03722) and **symbolica is 1.06% faster on the DAG eval** (4.328529 vs 4.374976 ms, ratio 1.01073). Both deficits disappear at 16 threads (ratios 0.11324 and 0.124495), so they describe the single-thread leg, not the default build.

Compile legs favour zym by large factors — 0.003837 ms for the medium program against symbolica 0.049042 ms (12.8x), alkahest 0.554168 ms (144x) and numpy 1.873921 ms (488x); 0.11201 ms for the DAG against 2.888522 / 6.727253 / 10.345812 ms (25.8x / 60.1x / 92.4x) — but each library's "compile" is a different operation (see Caveats), so these compare preparation cost as each API charges it, not compiler quality.

Scaling from one to sixteen threads on the eval legs is 8.12x (DAG, 65,536 points), 9.16x (65,536 points) and 9.96x (1,000,000 points), 1.005x at 1,024 points, and neutral-to-slightly-negative on the compile legs (0.989x and 0.998x for the two default variants). The GPU legs show no thread scaling (the GPU path does not use the Rayon pool, so these are repeat-to-repeat differences): 16 threads are 1.10x slower than one thread on the DAG GPU pair and 1.02x slower at 1,000,000 points, though 1.29x faster at 65,536 points. Across all three GPU pairs the WGSL F32 path is 1.64x–3.88x slower than the 16-thread CPU path at the same point count but 2.09x–6.06x faster than the single-thread CPU path, so the GPU tier only wins against one thread.

## Fastest per case

Fastest timed value in each of the twelve measured `(case, params)` pairs, with the quickest reference leg in that pair where one exists. All values are the minimum over five fresh processes.

| case | params | fastest | ms | best reference |
|---|---|---|---:|---|
| jit_eval_medium | eval cpu, n_pts=1024 | zym | 0.04222 | alkahest 0.050084 |
| jit_eval_medium | eval cpu, n_pts=65536 | zym | 0.309139 | numpy 2.729934 |
| jit_eval_medium | eval cpu, n_pts=1000000 | zym | 4.391848 | alkahest 50.897481 |
| jit_eval_medium | eval gpu-f32, n_pts=65536 | zym | 1.181373 | none measured |
| jit_eval_medium | eval gpu-f32, n_pts=1000000 | zym-1t | 7.080874 | none measured |
| jit_eval_medium | compile cpu | zym-1t | 0.003837 | symbolica 0.049042 |
| jit_eval_large_dag | eval cpu, n_pts=65536 | zym | 0.53888 | symbolica 4.328529 |
| jit_eval_large_dag | eval gpu-f32, n_pts=65536 | zym-1t | 1.901692 | none measured |
| jit_eval_large_dag | compile default | zym-1t | 0.11201 | symbolica 2.888522 |
| jit_eval_large_dag | compile nocpe | zym-1t | 0.045465 | none measured |
| jit_eval_large_dag | compile noreuse | zym | 0.103784 | none measured |
| jit_eval_large_dag | compile scalar | zym | 0.035968 | alkahest 0.197039 |

Every pair is won by a zym leg: the 16-thread zym takes seven (the three medium CPU eval sizes, the medium 65,536-point GPU pair, the DAG eval, and the `noreuse` and `scalar` compiles) and zym-1t takes five (the 1,000,000-point GPU pair, the medium compile, the DAG GPU pair, and the `default` and `nocpe` compiles). zym and zym-1t are the same binary — zym-1t is that binary with `RAYON_NUM_THREADS=1` (`benchmarks/compare/run_full_landscape.sh:406-408`) — so this is a thread-count split, not two builds.

## Measurement basis

Every leg in this domain is an **in-process library call**; none is a per-case CLI process. The driver (`benchmarks/compare/run_full_landscape.sh:400-420`) launches one process per (library, family) per run: zym and zym-1t are the workspace binary (`:403-408`); symbolica is the `benchmarks/symbolica_bench` Rust binary linking the symbolica crate (`:410-411`); alkahest is `benchmarks/compare/harnesses/alkahest/run`, a Rust binary linking alkahest (`:416-417`); numpy is `python3 benchmarks/compare/run_python.py --lib numpy` (`:413-414`), which imports numpy and evaluates a SymPy `lambdify(modules="numpy")` closure in-process (`run_python.py:3991-4058`). Each process performs one untimed warm-up call and then `reps` timed calls of the same closure (`cross_bench.rs:786-812`; `run_python.py:707-721`), and each leg is executed five times as `run1`..`run5`. The reported `min_ms` is the smallest record across those five processes (`merge_full_landscape.py:288-305`); I checked this reduction against the five run files for every timed pair in the domain and it matched exactly.

`ratio` is zym-1t `min_ms` / reference `min_ms` and `ratio_16t` is zym `min_ms` / reference `min_ms`, so below 1 means zym is faster; `gm_ratio` is the geometric mean of those ratios over the intersection, and `zym_wins` counts pairs with ratio < 1 strictly. The `--overhead msolve=1.7239...` argument has no effect on this domain: msolve has no pair here and `gm_ratio_net` is `null` for all three libraries in the tool's JSON.

Spot-check: I recomputed all 19 intersecting pairs (38 ratios, not the required five) from `results-full-landscape/merged/<lib>.jsonl` and compared them with the tool's printed per-pair ratios. The largest relative disagreement is 4.1e-6 (float formatting), and the recomputed geometric means reproduce the tool's 0.23821 / 0.10859 / 0.14437 (1t) and 0.079298 / 0.036149 / 0.056094 (16t). No discrepancy was found, so no number was adjusted by hand.

## Not measured

**Every library scored in this domain has timed pairs** — symbolica 6, numpy 6, alkahest 7 — so the "no data at all" list for this domain is empty. What is missing is individual legs; each is recorded as a skip in `merged/<lib>.jsonl` (and as a skip count in `pairs.tsv`), with these reasons:

- **symbolica** — 6 skip-only pairs (each skipped in all five runs): both `gpu-f32` eval legs ("Symbolica 3.0.2 exposes no GPU/WebGPU batch evaluator; only the CPU ExpressionEvaluator is available") and three compile variants `nocpe`/`noreuse`/`scalar` ("Symbolica's ExpressionEvaluator has a single compile path; no CPE/reuse/scalar variants exist to measure").
- **numpy** — 6 skip-only pairs: both `gpu-f32` eval legs and the three compile variants `nocpe`/`noreuse`/`scalar` ("NumPy has no compile phase (lambdify returns a closure: there is no instruction-selection variant ... to measure) and this harness measures the cpu tier only"). numpy's `compile`/`default` leg *is* measured — it times the lambdify build.
- **alkahest** — 5 skip-only pairs: both `gpu-f32` eval legs ("alkahest's batch GPU path needs the cuda feature (LLVM 21 + CUDA driver); this host has neither, so the leg is a CPU-only build") and the `nocpe`/`noreuse` compile variants ("CompileConfig has no common-pair-elimination toggle" / "no slot-reuse toggle (only expected_evals/force_tier)"). alkahest's `compile`/`scalar` leg exists because `force_tier=Interpreter` is expressible.

The other eight reference legs in the campaign — flint, gmpy2, sympy, symengine, ginacsym, giac, msolve, simplipy — have no record at all in `jit_eval_medium` or `jit_eval_large_dag` in this campaign's merged output (`merged/*.jsonl`, checked by grep), so they cannot appear in this domain's table; `landscape_report.py:113` assigns only symbolica, alkahest and numpy here. Note that `run_python.py` does carry sympy and symengine JIT lanes (`:3622`, `:3898`) that were not part of this run's matrix, so their absence is a campaign-scope fact, not evidence about their speed.

## Caveats

- **Three of the twelve timed pairs are zym-only.** The `gpu-f32` tier has no reference implementation in this campaign (all three references skip it), so those pairs contribute to no intersection and their "fastest per case" entries are a zym self-comparison. The geometric means cover 6 pairs (symbolica, numpy) and 7 (alkahest), not the 12 measured pairs.
- **Two legs are zym losses.** numpy leads the 65,536-point medium eval by 3.59% (ratio 1.03722) and symbolica leads the DAG eval by 1.06% (ratio 1.01073) on the single-thread leg. The aggregate `zym_wins` of 5/6 for both libraries reflects exactly these two pairs; alkahest loses all 7 at one thread.
- **Compile legs are not like-for-like.** Each library's "compile" is its own prepare-to-evaluate step: zym builds a `FlatProgram` (`cross_bench.rs:3627`, instruction selection only), alkahest JIT-compiles a batch function through Cranelift, numpy builds a SymPy lambdify closure, symbolica builds an optimized `ExpressionEvaluator<f64>`. The variants differ in meaning: alkahest's `scalar` forces its interpreter tier, while zym's `scalar` (`CompileOptions::scalar_only()`, `cross_bench.rs:3724`) still emits native scalar code, so the 5.5x gap on that leg is not an interpreter-to-interpreter comparison.
- **`pairs.tsv`'s `skipped` column is a count, not a reason.** For skip-only pairs it holds `5` (the number of skipped runs) and the reason string lives only in `merged/<lib>.jsonl` (`merge_full_landscape.py:319, 341-344, 354`). Reading the table alone therefore cannot explain a missing leg.
- **Rep counts differ per pair** — 2 in-process samples on the 1,000,000-point eval legs (3 for numpy), 3 on the DAG GPU pair and on symbolica's and numpy's DAG `default` compiles, 5 on most other eval and compile legs, 10 for numpy at 65,536 points, and 20–50 on the remaining small-batch and medium-compile legs. The 1,000,000-point times therefore rest on two in-process samples per process; the campaign-level minimum over five fresh processes widens that to ten samples but does not remove the thin within-process basis.
- **GPU numbers are a single-vendor, single-precision path** (WGSL F32 compute shader) measured only for zym, with 2–3 reps, and the GPU path does not use the Rayon thread pool — 16 threads are slower than one thread on two of the three GPU pairs. They support no cross-library claim.
- **File replacement.** `sections/domain-G.md` already existed in this directory with a different partition (it reported domain G as "symbolic calculus" and derived its tables from a `--domain F` run on a subset); it was replaced in full by this section, whose numbers come from the current tool run with `--domain G` on the full `pairs.tsv`. No other file was touched.
