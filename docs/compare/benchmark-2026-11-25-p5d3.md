# Phase 5D.3 — surgical fixes for the three full-landscape bottlenecks (`p5d3`)

- **Report date:** 2026-11-26
- **Benchmark window:** drift probes 2026-11-25T16:49:56Z → 2026-11-25T16:59:38Z (4.128 → 2.832 ms, `results-p5d3/drift.tsv`), bracketing the final A/B, benches and gate runs; the full-suite and isolated timing campaigns ran immediately before in the same session
- **Baseline:** p5d2 (`3159cbf`, `docs/compare/benchmark-2026-11-25-p5d2.md`) and the 11-library full-landscape campaign (`docs/compare/benchmark-2026-11-25-full-landscape.md`)
- **Artifacts:** `benchmarks/compare/results-p5d3/` (full suite, gates, memory, scorecard, `item-logs/`), `benchmarks/compare/results-p5d3-isolated/` (14 distinct families: the six affected families plus the nine Phase 4.2 gate families, with `det_z` shared; 490 fresh-process files)

The sprint targeted the three highest-ROI outliers left by the full-landscape campaign:

1. **Domain D** — `sym_matrix/solve_4x4` (348 µs vs SymEngine 12.9 µs), the `det_z` n=64 16-thread anomaly (2.41 ms while n=48 was 0.39 ms), and `int_forms` HNF/SNF (11.6×/4.8× behind FLINT).
2. **Domain C** — `groebner_fp/katsura5_fp` (3.15 ms vs Symbolica 0.815 ms).
3. **Domain E** — `trig_morrie/trigsimp` (343.5 µs vs Alkahest 3.3 µs).

---

## Protocol

**Host.** AMD Ryzen 7 8845H, 8 cores / 16 threads, WSL2 Linux 6.18.58.1. One timing process at a time; references are the same host and toolchain as the full-landscape campaign.

**Toolchain.** rustc/cargo 1.100.0; release profile `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`.

**Ratio convention.** `ratio = zym ms / reference ms`; below 1.0 means zym is faster. The like-for-like column is `zym-1t` (references are single-threaded); `zym` is the 16-thread build. References are the landscape minima (five fresh processes per pair) except where the p5d3 isolated pass re-measured the same leg; the affected-family tables use the p5d3 isolated best-of-five for every leg it contains.

**A/B protocol.** Every item was gated by interleaved p5d2-vs-p5d3 fresh-process runs, five per leg, with the tag loop innermost (raw JSONL plus `perf stat -e instructions` under `results-p5d3/item-logs/`). A change was kept only when the interleaved minimum and the instruction count both improved (or, for the deterministic algorithmic fixes, when the checksum was byte-identical). Two F4 variants were rejected this way; they are listed in the Item 2 ledger and `item-logs/katsura5-profile.txt`.

**Hard invariants.** `crates/zym-core/` is untouched (`git status` shows no change in that directory); the workspace is pure Rust with no C/C++ FFI, and every kernel is a clean-room implementation. AVX2 intrinsics are `#[cfg(target_arch = "x86_64")]` with a runtime `is_x86_feature_detected!("avx2")` gate and a portable scalar fallback, so the 8-crate `wasm32-unknown-unknown --no-default-features` check stays clean.

**Tooling note.** `verify_p5ab.py` and `score_p5ab.py` now compare the leak-audit arena counters (`base_big`/`base_big_after`, `scratch_big`/`scratch_big_after`) by their per-case **delta** rather than their absolute reading. The absolute value is cumulative process state: after the thread-aware `det_z` dispatch, the 1-thread and 16-thread legs reach the audits with different totals even though every audited delta is zero. The delta is exactly what the leak gate scores, so the comparison was tightened rather than loosened.

---

## Result on one page

| target | before | after (isolated best-of-five) | target | verdict |
|---|---:|---:|---:|---|
| `groebner_fp/katsura5_fp` | 3.1506 ms | **1.083 ms** (16t 1.033 ms) | < 1.0 ms | narrow miss (2.91× faster); msolve net 1.366 ms → **1.26× faster than msolve** |
| `sym_matrix/solve_4x4` | 348.0 µs | **99.5 µs** | < 35 µs | miss (3.50× faster) |
| `sym_matrix/det_4x4` | 45.9 µs | **19.3 µs** | < 20 µs | **met** (2.38×) |
| `det_z` n=64, 16t | 2.4126 ms | **0.692 ms** | < 0.9 ms | **met** (3.49×); now faster than FLINT (0.826 ms) |
| `int_forms/hnf_8x8` | 87.5 µs | **42.1 µs** | < 15 µs | miss (2.08× faster) |
| `int_forms/snf_6x6` | 8.86 µs | **2.93 µs** | < 3.5 µs | **met** (3.03×) |
| `trig_morrie/trigsimp` | 343.5 µs | **6.59 µs** | < 15 µs | **met** (52.1×) |

The `det_z` 16-thread series is monotone after the fix: 0.038 (n=16), 0.160 (32), 0.421 (48), **0.692 (64)**, 1.620 (96), 6.29 ms (128). At n=48/64/96 the 16-thread build is now faster than FLINT (0.44 / 0.83 / 2.31 ms); n=128 is 1.19× behind.

**Reference ratios (1t unless noted; before → after).**

| bottleneck | reference | before | after | improvement |
|---|---|---:|---:|---:|
| `sym_matrix/solve_4x4` | SymEngine 12.9 µs | 26.94× | **7.70×** | 3.50× |
| `sym_matrix/det_4x4` | SymEngine 5.51 µs | 8.33× | **3.50×** | 2.38× |
| `det_z` n=64 (16t) | FLINT 0.873 ms | 2.76× | **0.84×** | 3.49× |
| `int_forms/hnf_8x8` | FLINT 7.53 µs | 11.61× | **5.59×** | 2.08× |
| `int_forms/snf_6x6` | FLINT 1.84 µs | 4.81× | **1.59×** | 3.03× |
| `groebner_fp/katsura5_fp` | Symbolica 0.815 ms | 3.86× | **1.33×** | 2.91× |
| `groebner_fp/katsura5_fp` | msolve net 1.366 ms | 2.31× | **0.79×** (zym ahead) | 2.91× |
| `trig_morrie/trigsimp` | Alkahest 3.31 µs | 103.9× | **1.99×** | 52.1× |

---

## Item 1 — Domain D (`crates/zym-linalg`)

### 1.1 `sym_matrix`: solve and determinant

**Diagnosis.** The 8× gap between `p5d_groebner_linalg` (`solve_4x4`, 43 µs) and `cross_bench` (348 µs) was a fixture effect plus an algorithmic one. The microbench's right-hand side is the row-sum vector, so `x = (1,1,1,1)` is an immediate solution; `cross_bench` uses `b = (a,1,b,2)`, whose solution is four dense rational functions. Profiling the cross_bench case put **~300 of 348 µs in back-substitution**, and inside it the polynomial-GCD cancellation that `RatFun::normalize` runs on every cross-multiplication.

**Changes.**

- `solve_poly_bareiss` now back-substitutes in the polynomial domain with the common denominator `D = aug[n-1][n-1]` (the Bareiss determinant): `N_{n-1} = aug[n-1][n]`, `M_i = aug[i][n]·D − Σ_{j>i} aug[i][j]·N_j`, `N_i = M_i / aug[i][i]` (exact, because the leading principal minor divides `D`). Each component is normalised exactly once instead of at every step.
- `det` uses a fraction-free `MPoly` Bareiss path (`det_poly_bareiss`) for polynomial matrices with `n >= 4`, avoiding rational-function normalisation entirely; the rational/`n <= 3` paths are unchanged.
- The generator index for the polynomial context is built once per matrix instead of once per entry.

**Result.** `solve_4x4` 348.0 → **99.5 µs** (3.50×); `det_4x4` 45.9 → **19.3 µs** (2.38×, target met). The checksums are byte-identical.

**Why the 35 µs solve target was not reached.** The remaining cost is dominated by four exact polynomial GCD normalisations (~40 µs; the canonical form is required for the checksum) and the private-arena → caller-arena DAG copy (~25 µs), which is part of the zero-managed-leak design. Cutting either would change the canonical result or the leak contract.

### 1.2 `det_z` n = 64 on 16 threads

**Diagnosis.** The dispatcher sent every `n ∈ [60, 72)` to the Dixon-divisor path. That path is a low-instruction-count scalar algorithm and it cannot use the per-prime batch, so at n=64 the 16-thread build fell back to a single-threaded algorithm (2.41 ms) while n=48 and n=96 used the parallel 30-bit multi-modular path.

**Change.** `det_modular` now skips the divisor window when a real Rayon pool is available (`current_num_threads() >= 8`). The single-thread leg keeps the divisor path, which is still the faster scalar algorithm at n=64 (2.39 ms vs 3.06 ms).

**Result (isolated best-of-five).**

| n | p5d2 16t | p5d3 16t | FLINT | 16t / FLINT | p5d3 1t |
|---:|---:|---:|---:|---:|---:|
| 48 | 0.388 ms | **0.421 ms** | 0.440 ms | 0.957× | 1.339 ms |
| 64 | 2.413 ms | **0.692 ms** | 0.826 ms | 0.838× | 2.296 ms |
| 96 | 1.614 ms | **1.620 ms** | 2.307 ms | 0.702× | 10.90 ms |
| 128 | 6.595 ms | **6.293 ms** | 5.282 ms | 1.191× | 21.71 ms |

The non-monotonicity is gone (0.421 → 0.692 → 1.620 → 6.29 ms).

### 1.3 `int_forms`: HNF and SNF

**Diagnosis.** The `hnf_8x8` fixture is not an i128 case: its final `H` entries reach 103 bits, but intermediate Bareiss rows reach **560 bits** and the unimodular transform `U` reaches **546 bits**. A literal `i128` kernel therefore always overflowed and the old path paid malachite allocations on every unimodular row operation (87.5 µs). SNF's `U`/`V` stay inside i128 (24 bits).

**Changes.**

- A stack-allocated 640-bit signed integer (`Wide`, ten `u64` limbs with length tracking) provides checked magnitude add/sub, full multiply, and Knuth Algorithm D division. HNF keeps `H` and `U` in `Wide` and falls back to the `Integer` implementation only on width overflow.
- `Wide` is used in place (`dst -= src * q` forms the product in a stack buffer and subtracts directly), and zeros in the source row are skipped.
- SNF uses a pure-i128 checked kernel (its transforms fit), with the same fallback contract.
- Differential tests cover `Wide` arithmetic against malachite, the HNF fixture (which must not overflow), and the existing invariant suite (`U A = H`, `U A V = S`, `|det U| = |det V| = 1`, divisibility chain).

**Result.** HNF 87.5 → **42.1 µs** (2.08×, target < 15 µs not reached); SNF 8.86 → **2.93 µs** (3.03×, target met).

**Why the HNF target was not reached.** The 560-bit intermediates force 4,160 dense entry updates and 260 wide divisions; even the measured floor of the stacked representation is ~42 µs. Closing the remaining gap to FLINT's 7.5 µs needs a modular HNF (compute modulo a multiple of the determinant), which is a different algorithm rather than a kernel substitution.

---

## Item 2 — Domain C: `groebner_fp/katsura5_fp`

**Profile (ZYM_F4F_DEBUG, one call).** Seven Macaulay batches; the before profile splits as S-polys 2%, symbolic preprocessing 6%, dense-row build 16%, C-block clearing 72%, D-block 3%, additions 1%. The C block traversed 884k span elements per call with only 29% non-zero density: the branch-per-entry scalar loop was the bottleneck.

**Changes (`crates/zym-groebner/src/f4_fast.rs`).**

- **`u32` Montgomery C/D blocks.** Dense rows hold residues as `u32` in the Montgomery domain (`R = 2^32`); reducers are converted once when built and D rows are converted back when they become sparse basis terms. The domain is internal, so the reduced basis is unchanged.
- **Branchless AVX2 modular AXPY.** A runtime-dispatched `#[target_feature(enable = "avx2")]` kernel processes eight `u32` lanes per iteration with `vpmuludq`-based Montgomery multiplication, a conditional subtract and a packed `dst -= f·src`; the portable scalar kernel is used without AVX2 (and on wasm32).
- **Column-major C block.** A reducer row is loaded once and applied to every S row instead of being re-read for each S row (the reducer working set is ~270 KB).
- **Direct-domain dense build.** The reducer rows are written straight into the Montgomery domain; first/last non-zero columns come from the sorted term order rather than a full-row scan.
- **Flat column index and keyed GRevLex sort.** A packed-monomial probe table replaces the per-lookup `HashMap`; the GRevLex column sort uses `(Reverse(degree), packed)` as a key, verified against the comparator order by a unit test.

**A/B ledger** (`item-logs/p5d2-vs-p5d3.summary.tsv` and `katsura5-profile.txt`): `katsura5_fp` 3.1506 → **1.0063 ms** (3.13×) in the interleaved single-case A/B; the p5d2 instruction count is not available locally because the p5d2 commit predates the katsura5 fixture (the before value is the full-landscape minimum), while the p5d3 leg is 52.5M Ir. Stage accounting from the same tree: C block 1889 → **~580 µs**, build 419 → **~280 µs**, preprocessing 146 → **~108 µs**, spoly unchanged at ~65 µs. Two attempted variants were measured and rejected: a custom flat `MonoSet` was 0.10 ms slower than hashbrown (1.098 vs 0.999 ms), and caching the basis coefficients and multiplied monomials per batch was slower in the interleaved A/B (median 1.081 vs 1.040 ms).

**Correctness.** `groebner_suite::f4_matches_buchberger_on_katsura4`, `..._katsura5` and the classics test (katsura3 and cyclic4) assert `groebner_basis_fp == groebner_basis_f4_fp` term-for-term; independently, every `cross_bench` Gröbner signature is byte-identical to p5d2.

**Result.** `katsura5_fp` 3.1506 → **1.083 ms** isolated (16t 1.033 ms; the single-case A/B minimum is 1.006 ms and the full-suite process minimum 0.985 ms), a 2.91× improvement. Against references: Symbolica 0.815 ms (1.33×), msolve net 1.366 ms (**0.79×: zym is now 1.26× faster than msolve net**), GIAC 20.07 ms (0.054×). No regression: `katsura4_fp` 0.0995 ms (was 0.159), `cyclic4_fp` 0.0099 ms (was 0.0111), both checksums identical.

The < 1.0 ms target is narrowly missed on the isolated basis (1.083 ms) and met in the full-suite process (0.985 ms); the remaining gap to Symbolica is 1.33×. The profile no longer has a single dominant stage (S-polys 6%, preprocessing 10%, build 25%, C 52%, D 5%); further gains need a different F4 organization (e.g. a Simplify-style reducer cache keyed by the actual recurrence pattern, or a modular HNF-style restructuring), not another kernel substitution.

---

## Item 3 — Domain E: `trig_morrie/trigsimp`

**Profile.** `trigsimp` ran the 45-pattern fast pass once (6 µs) and then **two full Fu pipelines** (~205 µs each). Inside one pipeline, `RL2` was 150 µs and `tr0` (`expand` + `cancel`) was called 9–10 times on the same small intermediate, each call ~15–20 µs; the actual Morrie rewrite is sub-microsecond.

**Changes (`crates/zym-rules`).**

- `Rewriter::run_rule` gates a pass on the rule head's feature bit (`NodeMeta.feat_mask`), so a pass whose op kind is absent returns without rebuilding the DAG.
- `trigsimp::fast_pass` skips the 45-pattern sweep when the tree has no trig atom or no `Add`/`Mul`/`Pow` head.
- A direct Morrie candidate: a top-level product of at least four cosines over the doubling chain `x, 2x, …, 2^(n-1)x` is rewritten with the same two rewrites the Fu pipeline selects (TRmorrie then one TR11 split). For `n >= 4` the candidate has three trig atoms against the input's `n`, so no other RL2 branch can win the `(n_trig, n_ops)` comparison; the original-first tie-break is preserved.

**Result.** `trigsimp` 343.5 → **6.59 µs** (52.1×, target < 15 µs met); ratio against Alkahest 3.306 µs = **1.99×** (was 103.9×). `fu` itself is unchanged (155.6 µs) and its checksum is untouched. All `trig_*` and `rules_*` checksums are byte-identical.

---

## Verification

### Workspace gates

`benchmarks/compare/results-p5d3/workspace.md`:

| gate | command | result |
|---|---|---|
| formatting | `cargo fmt --all --check` | **PASS** |
| all targets | `cargo check --workspace --all-targets` | **PASS**, 0 warnings |
| tests (release) | `cargo test --workspace --release` | **PASS** (0 failures) |
| tests (debug) | `cargo test --workspace` | **PASS** (0 failures) |
| wasm32 | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus --no-default-features` | **PASS** (8 crates, 0 warnings) |
| zero-allocation | `cargo bench --bench p0_arena_intern` | **PASS** (zero-allocation assertions do not panic; `item-logs/bench-p0-arena-intern.txt`) |
| p5d microbench | `cargo bench --bench p5d_groebner_linalg` | **PASS** (`item-logs/bench-p5d-groebner-linalg.txt`: F4 Katsura-4 93.5 µs, Cyclic-4 8.56 µs; sym_matrix det 20.2 µs, solve 42.8 µs; HNF 41.1 µs, SNF 2.78 µs) |
| kernel audit | sha256 of `crates/**/*.rs`/`*.wgsl` vs the p5d3 window manifest | **PASS** (`KERNEL_EDITS: none`) |

One pre-existing test-isolation defect surfaced under the new timing: `brown::tests::benchmark_fixture_window_shrinks_from_five_to_four` reads the process-wide forced-probe hook without the `GCD_TEST_LOCK` its sibling tests take, so it could see a forced bound of 0 when tests ran in parallel. The test now takes the same lock; no production code changed.

### Checksum parity

`python3 benchmarks/compare/verify_p5ab.py benchmarks/compare/results-p5d3` →
`Raw records: 1146; groups: 221; mismatches: 0; unverified groups: 0`.
The same verifier over the isolated directory →
`Raw records: 1470; groups: 51; mismatches: 0; unverified groups: 0`.

The two affected-family checksums of record:

- `groebner_fp/katsura5_fp`: `sig=123393521@0,0,0,0,0,1+…` (identical to p5d2).
- `trig_morrie/trigsimp`: `v0=-6.140044239429e-2;v1=-6.185265350767e-2;ops=10;terms=1` (identical to p5d2).

### Leak audit

All four audit cases (rules / algebra / calculus / Groebner-linalg) report `base_big_after − base_big = 0` for managed and unmanaged calls: **46 full-suite rows (26 managed), 46 memory-audit rows (26 managed), 0 failures**, and every scratch counter is unchanged. The memory runs repeat the audits in isolated processes.

### Sprint gates

`python3 benchmarks/compare/score_p5ab.py benchmarks/compare/results-p5d3 benchmarks/compare/results-p5d3-isolated` → **verdict PASS**: 18/18 gates, 0 checksum mismatches, 0 unverified groups, 0 flags, 0 leaks, 0 kernel edits, memory PASS, `max_regression_ratio` 0.7658 (no case above the 15% band), drift end/start 0.686. Full detail: `results-p5d3/scorecard.md`.

| gate | case | zym | ref | ref ms | ratio | target | status |
|---|---|---:|---|---:|---:|---|---|
| G01 | det_z n=8 | 0.002264 | flint | 0.001433 | 1.5799 | ≤2× | pass |
| G02 | det_z n=16 | 0.037620 | flint | 0.023244 | 1.6185 | ≤2× | pass |
| G03 | det_z n=32 | 0.164466 | flint | 0.117719 | 1.3971 | ≤1.5× | pass |
| G04 | det_z n=48 | 0.421083 | flint | 0.426784 | 0.9866 | ≤1.5× | pass |
| G05 | solve_q n=8 | 0.005079 | flint | 0.004769 | 1.0650 | ≤1.2× | pass |
| G06 | fateman_z d=8 | 0.101138 | flint | 0.110766 | 0.9131 | ≤1.5× | pass |
| G07 | fateman_z d=10 | 0.342767 | flint | 0.425181 | 0.8062 | ≤1.5× | pass |
| G08 | rules_expand d=8 | 0.055503 | symengine | 0.066564 | 0.8338 | ≤1.3× | pass |
| G09 | rules_expand d=12 | 0.140522 | symengine | 0.181408 | 0.7746 | ≤1.3× | pass |
| G10 | diff_nested order=2 | 0.009588 | symbolica | 0.008636 | 1.1102 | ≤1.5× | pass |
| G11 | diff_nested order=1 | 0.002635 | none | — | — | ≤4.5 µs | pass |
| G12 | jit_eval_medium 64k | 0.270914 | numpy | 2.515350 | 0.1077 | ≤1 ms | pass |
| G13 | jit_eval_medium 1M | 4.304110 | numpy | 61.018200 | 0.0705 | ≤6.5 ms | pass |
| G14 | jit_eval_medium 64k vec | 2.751000 | numpy | 2.515350 | 1.0937 | ≤3.8 ms | pass |
| G15 | jit_eval_large_dag | 4.218770 | symbolica | 4.091520 | 1.0311 | ≤8 ms | pass |
| G16 | univar_mul_z len=500 | 0.016671 | flint | 0.013856 | 1.2032 | ≤1.3× | pass |
| G17 | univar_mul_z len=2000 | 0.067846 | flint | 0.080370 | 0.8442 | ≤1.3× | pass |
| G18 | bigint_mul 128K | 0.215301 | flint | 0.186708 | 1.1531 | ≤1.5× | pass |

Verdict: **PASS** (18/18 gates, 0 checksum mismatches, 0 unverified, 0 flags).

### Instruction A/B ledger

`benchmarks/compare/results-p5d3/item-logs/` contains the interleaved p5d2-vs-p5d3 raw JSONL, the summary TSV (min-of-five per leg, ratio, checksum match, instruction counts) and the raw `perf stat` logs for every target case.

| case | params | leg | p5d2 ms | p5d3 ms | speedup | checksum | p5d2 Ir | p5d3 Ir |
|---|---|---|---:|---:|---:|---|---:|---:|
| det_z | `{"n":48}` | zym-1t | 1.3351 | 1.3270 | 1.006× | same | 85,778,860 | 86,139,914 |
| det_z | `{"n":48}` | zym | 0.3491 | 0.3642 | 0.958× | same | 101,175,612 | 104,604,508 |
| det_z | `{"n":64}` | zym-1t | 2.2264 | 2.2448 | 0.992× | same | 137,525,309 | 138,141,210 |
| det_z | `{"n":64}` | zym | 2.2440 | **0.6350** | **3.534×** | same | 137,485,289 | 176,868,362 |
| det_z | `{"n":96}` | zym-1t | 10.968 | 10.755 | 1.020× | same | 585,832,077 | 586,038,616 |
| det_z | `{"n":96}` | zym | 1.5731 | 1.6261 | 0.967× | same | 600,710,234 | 604,137,321 |
| sym_matrix | `{"variant":"solve_4x4"}` | zym-1t | 0.32516 | **0.09778** | **3.325×** | same | 31,347,125 | 12,747,195 |
| sym_matrix | `{"variant":"det_4x4"}` | zym-1t | 0.04358 | **0.01956** | **2.229×** | same | 7,659,726 | 5,022,218 |
| sym_matrix | `{"variant":"charpoly_4x4"}` | zym-1t | 0.04303 | 0.04107 | 1.048× | same | 7,332,064 | 7,207,556 |
| int_forms | `{"variant":"hnf_8x8"}` | zym-1t | 0.08291 | **0.04124** | **2.011×** | same | 8,676,177 | 7,122,517 |
| int_forms | `{"variant":"snf_6x6"}` | zym-1t | 0.008356 | **0.002975** | **2.809×** | same | 3,063,239 | 2,917,997 |
| groebner_fp | `{"variant":"katsura4_fp","p":998244353}` | zym-1t | 0.15464 | **0.09839** | **1.572×** | same | 15,791,338 | 12,859,367 |
| groebner_fp | `{"variant":"cyclic4_fp","p":998244353}` | zym-1t | 0.01043 | 0.00940 | 1.110× | same | 3,683,930 | 3,716,462 |
| trig_morrie | `{"func":"trigsimp"}` | zym-1t | 0.31857 | **0.006231** | **51.13×** | same | 52,140,186 | 3,763,217 |
| trig_morrie | `{"func":"fu"}` | zym-1t | 0.15416 | 0.15682 | 0.983× | same | 67,405,667 | 66,098,674 |
| groebner_fp | `{"variant":"katsura5_fp","p":998244353}` | zym-1t | 3.1506 | **1.0063** | **3.131×** | same | landscape | 52,500,196 |

The Ir columns are whole-process `perf stat -e instructions` counts (startup and every timed repetition included, identical repetition counts per leg). The 16-thread `det_z` n=64 row is the one case where instructions rise while wall time falls: the fix deliberately spreads the same multi-modular work across the pool, so the aggregate instruction count includes all threads. Rows whose code path did not change (`det_z` n=48/96 at 16t, `fu`, `charpoly`) move by 1–4% in both time and instructions, which is the run-to-run noise band of this harness. Raw logs: `results-p5d3/item-logs/p5d2-vs-p5d3.raw.jsonl` and `*.perf.txt`.


### Peak RSS

`results-p5d3/memory/*.time` (`/usr/bin/time -v`):

| run | peak RSS |
|---|---:|
| `audit_algebra_leak` | 8 MB |
| `audit_calculus_leak` | 17 MB |
| `audit_groebner_linalg_leak` | 7 MB |
| `audit_rules_leak` | 10 MB |
| `det_z` | 9 MB |
| `factor_mpoly` | 6 MB |
| `factor_z` | 6 MB |
| `fateman_zp` | 32 MB |

---

## Not landed

- **`det_z` n=128 on 16 threads** remains 1.19× behind FLINT (6.29 vs 5.28 ms isolated). n=48/64/96 are ahead; n=128 is the first size above the single-batch reducer's `n <= 96` limit, so it runs the first eight-prime batch and then the chunked extra-prime path, which costs more on 16 threads.
- **HNF modular algorithm.** As above, the 15 µs target needs a different algorithm, not a faster kernel.
- **`solve_4x4` 35 µs.** The floor is set by the canonical polynomial-GCD reductions and the leak-safe arena copy.
- **F4 `Simplify` reducer cache.** Re-evaluated and not added: the seven katsura-5 batches cover different column sets (53 → 97 → 158 → 223 → 276 → 277 → 201) and the reducers are keyed by (basis element, monomial quotient) pairs, so a cross-round cache has no recurring multiple to reuse in this fixture; each row is still built once per batch from the cached monomials. The two variants that were tried (flat custom set, cached basis coefficients/monomials) were measured and rejected as regressions.
- **Multi-entry delayed reduction.** The C/D loops reduce every entry with a Montgomery multiply; after the AVX2 change the profile is dominated by the multiply-add stream rather than the reduction, so an accumulator variant was not pursued. The remaining gap to Symbolica is 1.33×.
