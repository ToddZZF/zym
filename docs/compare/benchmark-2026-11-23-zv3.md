# Phase 5B.3 — zv3: P0 quadratic fix, 6-crate wasm gate, and the factor/recombination push

- **Report date:** 2026-11-23
- **Benchmark window:** 2026-11-23T07:45:18Z → 2026-11-23T09:26:52Z (`benchmarks/compare/results-zv3/drift.tsv`)
- **Baseline:** zv2 (`benchmarks/compare/results-zv2/`, `docs/compare/benchmark-2026-11-22-zv2.md`)
- **Artifacts:** `benchmarks/compare/results-zv3/` (full suite, gates, memory, drift, scorecard, `item-logs/`), `benchmarks/compare/results-zv3-isolated/` (unified isolated best-of-five)

This sprint closed the confirmed monic-quadratic mis-split, upgraded the wasm32 gate to all six crates, put every one of the 61 timed pairs on the same interleaved isolated basis, and attacked the two largest remaining bottlenecks (`factor_z` and its recombination).

---

## Protocol

**Host.** AMD Ryzen 7 8845H, 8 cores / 16 threads, WSL2 Linux 6.18.58.1 (`benchmarks/compare/results-zv3/workspace.md`). The WSL2 host reported load averages between 1 and 8 during the window (`drift.tsv` brackets the run); every ratio uses the interleaved fresh-process best-of-five basis, which is the same defence zv2 used.

**Toolchain.** rustc/cargo 1.100.0, python 3.14.4; release profile `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`.

**Pair set — 61 timed pairs.** Identical to zv2: 78 Symbolica keys, 61 with a timing and 17 skipped by Symbolica itself. The Phase 5A/5B set is 28 of the 61.

**Timing basis — one unified isolated basis.** `results-zv3-isolated/` holds `<tag>.<family>.run1..5.jsonl` for **all 32 timed families** (zv2 had 23), so the 16 pairs that previously fell back to the full suite (`rules_cancel`, `fateman_zp`, `gcd_z`, `gcd_zp`, `jacobian_5var`, `solve_lin_sys_16`, `solve_univar`, `sparse_mul_zp`, `ac_replace_sum`) now have isolated records too. 61/61 pairs resolve on isolated records — no pair needs the full-suite fallback. Each leg uses its own family's five fresh-process minimum, so both sides of every ratio share one basis.

**Ratio convention.** ratio = zym ms / Symbolica ms; lower is better, a win is ratio < 1.0. Symbolica runs single-threaded under its licence, so `zym-1t` is the like-for-like column.

**A/B protocol.** Every optimization item was gated by an interleaved A/B and kept only when it moved in the right direction; rejected items are recorded as rejected. Raw logs and the exact commands live under `benchmarks/compare/results-zv3/item-logs/`.

**Everything in this report was run in this session** on the frozen final binary: the full suite (`run_p5ab.sh` per leg, references included), the unified isolated suite (`run_p5ab_isolated.sh`, 1120 files), the memory runs (`run_p5ab_memory.sh`), the drift probes, `verify_p5ab.py`, `score_p5ab.py`, and the workspace gate script.

---

## Result on one page

| Metric (zym / Symbolica) | zv1 | zv2 | zv3 |
|---|---:|---:|---:|
| Overall, 1 thread — geomean | 0.772 | 0.544 | **0.446** |
| Overall, 1 thread — wins | 32/61 | 36/61 | **43/61** |
| Overall, 16 threads — geomean | 0.605 | 0.436 | **0.349** |
| Overall, 16 threads — wins | 36/61 | 41/61 | **47/61** |
| Phase 5A/5B set, 1 thread — geomean | 1.522 | 0.876 | **0.659** |
| Phase 5A/5B set, 1 thread — wins | 10/28 | 13/28 | **18/28** |
| Phase 5A/5B set, 16 threads — geomean | 1.524 | 0.873 | **0.659** |
| Phase 5A/5B set, 16 threads — wins | 10/28 | 13/28 | **18/28** |
| Pairs slower than Symbolica (1t) | 29 | 25 | **18** |
| Pairs at ≥ 1.5× slower (1t) | 23 | 11 | **7** |
| Phase 4.2 gates | 18/18 | 18/18 | **18/18** |
| Checksum mismatches | 0 | 0 | **0** |
| Managed leak-audit failures | 0 | 0 | **0/30** |

**Against the sprint targets.** The two geomean targets are met: overall 1t 0.446× (< 0.50×) and Phase 5A/5B 1t 0.659× (< 0.85×). The 5A/5B win-count target is met exactly (18/28 ≥ 18/28; 16t is also 18/28). The overall win-count target is not met (43/61 vs ≥ 48/61; 16t 47/61); the 18 remaining losses are listed below, with the four largest gaps accounting for most of the shortfall.

---

## Stalled / still-losing pairs

18 pairs are at or above parity on 1t. Sorted by ratio:

| case | params | zym 1t | zym 16t | Symbolica | 1t/Sym | 16t/Sym |
|---|---|---:|---:|---:|---:|---:|
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 135.9 µs | 137.6 µs | 19.3 µs | 7.06× | 7.15× |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 37.4 µs | 36.7 µs | 10.3 µs | 3.64× | 3.57× |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 129.1 µs | 130.0 µs | 38.3 µs | 3.37× | 3.39× |
| rules_cancel | `{"deg":6,"vars":3}` | 18.2 µs | 18.4 µs | 10.9 µs | 1.67× | 1.69× |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 39.2 µs | 39.5 µs | 24.5 µs | 1.60× | 1.61× |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 45.1 µs | 44.0 µs | 28.6 µs | 1.57× | 1.54× |
| fateman_z | `{"d":8,"in_terms":495}` | 246.8 µs | 113.6 µs | 158.2 µs | 1.56× | 0.72× |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 126.7 µs | 126.8 µs | 87.0 µs | 1.46× | 1.46× |
| fateman_z | `{"d":10,"in_terms":1001}` | 693.1 µs | 310.1 µs | 489.4 µs | 1.42× | 0.63× |
| fateman_z | `{"d":14,"in_terms":3060}` | 5.62 ms | 1.37 ms | 4.25 ms | 1.32× | 0.32× |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.761 µs | 0.732 µs | 0.592 µs | 1.29× | 1.24× |
| fateman_z | `{"d":12,"in_terms":1820}` | 2.21 ms | 698.9 µs | 1.72 ms | 1.28× | 0.41× |
| diff_nested | `{"order":1,"var":"x"}` | 2.625 µs | 2.766 µs | 2.254 µs | 1.16× | 1.23× |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 937.8 µs | 961.5 µs | 806.3 µs | 1.16× | 1.19× |
| diff_nested | `{"order":2,"var":"x"}` | 9.748 µs | 10.0 µs | 8.486 µs | 1.15× | 1.18× |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 1.072 µs | 1.042 µs | 0.951 µs | 1.13× | 1.10× |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 21.6 µs | 21.7 µs | 19.3 µs | 1.12× | 1.12× |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 6.171 µs | 6.192 µs | 6.092 µs | 1.01× | 1.02× |

Largest wins, for context:

| case | params | zym 1t | zym 16t | Symbolica | 1t/Sym | 16t/Sym |
|---|---|---:|---:|---:|---:|---:|
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.030 µs | 0.030 µs | 121.0 µs | 0.00× | 0.00× |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 110.9 µs | 111.0 µs | 2.81 ms | 0.04× | 0.04× |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 28.4 µs | 28.4 µs | 688.7 µs | 0.04× | 0.04× |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 14.4 µs | 14.4 µs | 266.6 µs | 0.05× | 0.05× |
| univar_mul_z | `{"len":2000}` | 68.6 µs | 68.3 µs | 1.17 ms | 0.06× | 0.06× |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 103.3 µs | 102.6 µs | 1.63 ms | 0.06× | 0.06× |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 93.1 µs | 93.7 µs | 1.43 ms | 0.07× | 0.07× |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 472.6 µs | 471.1 µs | 5.88 ms | 0.08× | 0.08× |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 3.867 µs | 3.937 µs | 48.0 µs | 0.08× | 0.08× |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 77.48 ms | 13.52 ms | 692.60 ms | 0.11× | 0.02× |
| univar_mul_z | `{"len":500}` | 16.9 µs | 16.8 µs | 78.3 µs | 0.22× | 0.21× |
| solve_univar | `{"eq":"quad"}` | 6.602 µs | 6.502 µs | 29.2 µs | 0.23× | 0.22× |

### The four pairs that drifted up in zv2

| case | params | zv2 1t/Sym | zv3 1t/Sym | diagnosis |
|---|---|---:|---:|---|
| diff_nested | `{"order":2,"var":"x"}` | 1.132 | 1.15× | unchanged within noise |
| jacobian_5var | `{"entries":25,"vars":5}` | 1.091 | 0.77× | back to a win; the zv2 drift does not reproduce |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 1.637 | 1.46× | Sturm chain still runs on `Integer`; the `i128` path is future work, ratio unchanged |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 1.270 | 1.01× | Horner fusion + pairwise reciprocals move it to parity |

`ChunkedVec`'s read path was audited as part of this investigation: `get_ref` is `idx >> SHIFT`, `idx & (SIZE-1)`, one `Acquire` load of the directory generation, one chunk-slot load and a null check. There is exactly one extra dependent load versus a plain `Vec` and no branch on the common path; `jacobian_5var` (0.79×) and `diff_nested` (1.11×) are consistent with that, and the zv2 drift on `jacobian_5var` did not reproduce.

---

## What changed

### P0 — monic quadratic mis-split (correctness)

`factor_primitive_squarefree_z` decided "perfect square" with `isqrt_i128` (a **floor** root) followed by a parity check that cannot detect a non-square. For `x² − 200x − 100` (`disc = 40400`, floor root `200`) it returned `x · (x − 200)`, which does not reconstruct the input.

Fix (`crates/zym-factor/src/factor_z.rs:1487`): `exact_isqrt_i128` returns `Some(s)` only when `s.checked_mul(s) == Some(n)`; the roots are built only when both numerators are even, with `debug_assert`s that `s² == disc`, `r₁ + r₂ == −b`, `r₁·r₂ == c`; `b² − 4c` uses checked arithmetic and falls through to rational-root deflation on overflow.

Offline evidence (`item-logs/p0-quadratic-verification.txt`): a probe that replays the pre-fix test next to the current library prints `x^2 - 200x - 100 | old: split into (x - 200)(x - 0), reconstructs=false | new: 1 factor(s), reconstructs=true`, and `x^2 - 5x + 6` still splits into two factors.

Regression coverage (`crates/zym-factor/tests/factor_irreducible.rs`): `irreducible_monic_quadratics_stay_whole` pins `x²−200x−100`, `x²−2x−2`, `x²−3x−2`, `2x²−3` (one factor) and `x²−5x+6` (two factors), re-factoring every returned factor; `random_quadratics_round_trip` runs **200 deterministic random monic and non-monic quadratics** with exact `unit·∏fᵢ^{eᵢ} == f` reconstruction and irreducibility checks.

### Gates — 6-crate wasm32 and one isolated basis

- `benchmarks/compare/check_workspace.sh`: the wasm32 gate now checks `zym-core`, `zym-poly`, `zym-factor`, `zym-linalg`, `zym-jit` and `zym-rules` with `--no-default-features` (was 4 crates).
- `benchmarks/compare/run_p5ab_isolated.sh`: families grew 23 → 32, covering the 16 pairs that previously only had full-suite timings; reference python legs use the same effort scaling as `run_all.sh` (sympy 0.2, symengine 0.5) so no single library dominates the window while `zym`/`zym-1t`/`symbolica` stay unscaled.

### `factor_z` — flat-limb Hensel and u64 recombination

1. **Flat-limb Hensel tree** (`crates/zym-factor/src/hensel.rs:826`). When `p^digits ≤ u64::MAX` the whole balanced-tree lift, residual digits, monic quotients and Bézout Newton updates run on `Vec<u64>` with `u128` intermediates — no `malachite::Integer` inside the loop. The arbitrary-precision tree (`hensel_lift_univariate_dense_integer`, `:412`) is both the fallback and the differential reference. `u64_lift_matches_integer_lift` compares the two coefficient-for-coefficient on 80 random products and precisions; `oversized_target_falls_back` covers `p^digits > u64::MAX`. `ZYM_U64_HENSEL=0` is the runtime escape hatch used for the A/B.
2. **`umul_poly`** (`hensel.rs:557`) reduces once per output coefficient (a `u128` sum of ≤33 products) instead of once per pair when `m ≤ u32::MAX`; `ulift_linear` needs no reduction at all because `base < m` and `delta < q` keep `base + m·delta < m·q`.
3. **u64 subset recombination with a one-prime screen** (`factor_z.rs:781`, `:683`). The Zassenhaus search keeps subset products modulo `m` in `u64`, prunes candidates with a dense `F_p` remainder (`:634`) and materialises `Integer` coefficients only for candidates that pass. Trace-lattice proposals keep the same order, so factor order (and every ordered signature) is unchanged.
   The screen is only a *necessary* condition: each screened candidate is still certified by exact division; a candidate that fails is recorded and the search resumes with the next subset of the same size (the rejection list is cleared whenever the remainder changes). The existing `cyclotomic_polynomials_factor_completely` test (x¹²−1 → 6 factors) caught an early revision that stopped on the first failed certification and reported a reducible cofactor as one factor.
4. **LLL threshold 8 → 12** (`factor_z.rs:497`): −38.2% instructions on `cyclotomic_24`; 14/16 are inside noise of 12. **Prime floor kept at 3** (`:41`): the 11/29/101 A/B is worse on four of five fixtures.

### `zym-poly` / rules — arena pool and foldhash

5. **Thread-local private arena pool** (`crates/zym-core/src/arena.rs:1933`, `:1983`). `factor_expr`, `apart` and `factor_multivariate_z` borrow a reentrant RAII guard; on drop the regions and `base_big` are cleared and `ExprId::ZERO`/`ONE` re-interned, so a pooled arena is exactly as empty as a fresh one and the caller's `base_big_delta == 0` invariant still holds (audited by the leak rows).
6. **foldhash for `zym-poly` maps** (`crates/zym-poly/src/div.rs:32`, `crates/zym-poly/src/mpoly.rs` `from_dag`/`from_dag_nmod`): every exact-division remainder map and the `from_dag` memo use `foldhash::fast::FixedState` instead of SipHash13.

### Near-parity cluster

7. **`numerical_roots`** (`crates/zym-poly/src/roots.rs:926`): one Horner pass yields `(p(z), p'(z))`; `1/(z_k − z_j)` is computed once per unordered pair (negation is exact); the Newton polish exits as soon as a pass stops moving roots above 1e-30. Aggregate checksum sums move by ≤ 1e-15 and the `maxres` spec thresholds are unchanged.
8. **`discriminant`/`resultant`** (`crates/zym-poly/src/resultant.rs:751`): the `i128` pseudo-remainder reduces in place (no per-row `SmallVec` + copy) and the exactness test uses one division per coefficient instead of a division and a remainder.

### Rejected after A/B

9. **Degree-sliced dense emission counter.** Replacing the per-cell unranking with an O(1) mixed-radix carry cost **more** instructions on these fixtures (640.9M → 721.0M for `fateman_z` 1t; the eager variant reached 1.24B) because the carry runs once per accumulator cell while `pack_cell` runs only for nonzero cells. It was reverted; the measurement and the gate regression it caused (`fateman_z d=8` 0.274 ms vs flint 0.115 ms in the 16-thread path) are recorded in `item-logs/dense-emission-ab.txt` and the gate now passes.

---

## Per-item A/B ledger

`Ir` columns are `perf stat -e instructions` whole-process counts (load-independent); `ms` columns are interleaved min-of-five. Files are under `benchmarks/compare/results-zv3/item-logs/`.

| item | before | after | delta | verdict | log |
|---|---:|---:|---:|---|---|
| u64/u128 Hensel tree — `factor_z` family (4 variants) | 105,902,843 Ir | 73,736,561 Ir | −30.4% | keep | `u64-hensel-ab.txt` |
| u64 recombination + `F_p` screen (first revision) | 65,583,930 Ir | 41,207,328 Ir | −37.2% | keep | `recombine-u64-ab.txt` |
| ↑ + caller buffers / fixed inverse / fast `umul_poly` | 41,207,328 Ir | 39,801,082 Ir | −3.4% | keep | `recombine-u64-ab.txt` |
| ↑ + certification reuse & rejected-subset retry | 39,801,082 Ir | 32,596,865 Ir | −18.1% | keep | `recombine-u64-ab.txt` |
| LLL threshold 8 → 12 — `cyclotomic_24` | 18,832,502 Ir | 11,637,536 Ir | −38.2% | keep | `lll-threshold-ab.txt` |
| LLL threshold 8 → 12 — `x12_minus_1` | 9,472,398 Ir | 9,520,832 Ir | +0.5% (noise) | keep 12 | `lll-threshold-ab.txt` |
| Prime floor 3 / 11 / 29 / 101 / 257 — five fixtures | floor 3 best on 4 | floor 11 best on 1 (−1.1%); 257 up to 2.2× worse | — | keep 3 | `prime-floor-ab.txt` |
| foldhash + private arena — `x12_minus_1` | 0.119002 ms | 0.045455 ms | −61.8% | keep | `foldhash-arena.summary.tsv` |
| foldhash + private arena — `rules_apart a1/a2` | 0.025918 / 0.016570 ms | 0.024997 / 0.015859 ms | −3.6% / −4.3% | keep | `foldhash-arena.summary.tsv` |
| Dense emission counter — `fateman_z` family | 640,879,670 Ir (1t) | 721,017,809 Ir (lazy) / 1,241,656,759 Ir (eager) | +12.5% / +93.8% | **revert** | `dense-emission-ab.txt` |
| `numerical_roots deg20` (Horner fusion + pairwise reciprocals) | 0.041387 ms | 0.029705 ms | −28.2% | keep | `numerical-discriminant-ab.txt` |
| `discriminant_z deg8` (in-place i128 pseudo-remainder) | 0.001272 ms | 0.001082 ms | −14.9% | keep | `numerical-discriminant-ab.txt` |
| `resultant_z univar_deg8` | 0.001433 ms | 0.001253 ms | −12.6% | keep | `numerical-discriminant-ab.txt` |

Raw before/after streams on the same isolated harness: `item-logs/baseline-p5ab.*`, `item-logs/baseline-targets.*` (zv2 build) and `item-logs/current-all.*` (zv3 build).

### Not landed

- **`rules_cancel`** stays a loss (1.67×). The recursive `Pow(Mul(...), k)` unpack the sprint asked for is already present (`crates/zym-rules/src/algebra.rs:425-431`): the DAG's `G` cancels structurally before `num_den`, and the remaining cost is `from_dag` plus the exact heuristic GCD over `Z` (~160 allocations per call). No sound screen was enough to close the gap without an unrelated GCD rewrite.
- **`factor_mpoly`** (`trivar_lcc` 7.06×, `bivar_deg6` 3.37×) is dominated by the multivariate Hensel lift and the HCF/`RecSearch` certification divisions. The arena and foldhash changes are in; variable-by-variable lifting was not attempted.
- **`isolate_real_roots deg12_mixed`** (1.46×) still runs the Sturm chain over `Integer`; an `i128` Sturm path is standalone work.
- **`fateman_z`/`fateman_zp` 1t** remain bounded by the scatter-add; the emission side is already at its best measured form after the rejected experiment.
- **Delayed-reduction `error_quotient` recurrence** inside the Hensel tree was not implemented: the flat-limb tree still recomputes each subtree product at precision `m^2` instead of carrying the residual digit forward. The limb arithmetic removed the `Integer` allocations and the per-coefficient `sym_mod`, which was the measured target; the recurrence remains a further optimization.

---

## Verification

### Workspace gates — all pass

`benchmarks/compare/results-zv3/workspace.md`:

| gate | command | result |
|---|---|---|
| tests | `cargo test --workspace --release` | **PASS** (0 failures) |
| all targets | `cargo check --workspace --all-targets` | **PASS**, 0 warnings |
| formatting | `cargo fmt --all --check` | **PASS** |
| wasm32 | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules --no-default-features` | **PASS** |
| zero-allocation | `cargo bench --bench p0_arena_intern` | **PASS** (bench panics on a nonzero allocation) |
| kernel audit | sha256 of `crates/**/*.rs`/`*.wgsl` vs the manifest taken before this window | `KERNEL_EDITS: none` |

`cargo test --workspace` (debug profile) was also run in this session: 0 failures.

**Core memory layout preserved.** `Node8 == 8 B`, `Coeff8 == 8 B` and `NodeMeta == 16 B` are compile-time `const _: () = assert!(...)` invariants in `crates/zym-core/src/lib.rs` (`:52-56`) and `crates/zym-poly/tests/s6_dense_kernel.rs` (`:81-82`); this sprint did not touch the node/coefficient representation, and the passing test run enforces them. The Fateman degree-sliced `(2d+1)^3` architecture is unchanged (the emission experiment that touched it was reverted, §"Rejected after A/B").

### Checksum parity

`python3 benchmarks/compare/verify_p5ab.py benchmarks/compare/results-zv3` → `Raw records: 792; groups: 171; mismatches: 0; unverified groups: 0`. See `results-zv3/verification.md` (the `numerical_roots` deg-20 `maxres` spec defect documented there is inherited from zv2 and unchanged).

### Leak audit

60 leak-audit rows (30 managed, 30 unmanaged) across `zym`/`zym-1t`; `base_big_after − base_big` failures: **0**. The separate memory runs repeat both audits; their rows also have delta 0.

### Peak RSS

| run | peak RSS |
|---|---:|
| `audit_algebra_leak` | 8.88 MB |
| `audit_rules_leak` | 10.97 MB |
| `det_z` | 9.53 MB |
| `factor_mpoly` | 6.20 MB |
| `factor_z` | 5.69 MB |
| `fateman_zp` | 32.63 MB |

### Sprint gates — 18/18 pass

| gate | case | params | zym | ref | ref ms | ratio | target | status |
|---|---|---|---:|---|---:|---:|---|---|
| G01 | det_z | `{"n":8}` | 0.002344 | flint | 0.001502 | 1.5606 | <=2x | pass |
| G02 | det_z | `{"n":16}` | 0.038933 | flint | 0.023915 | 1.6280 | <=2x | pass |
| G03 | det_z | `{"n":32}` | 0.165388 | flint | 0.122939 | 1.3453 | <=1.5x | pass |
| G04 | det_z | `{"n":48}` | 0.409742 | flint | 0.452532 | 0.9054 | <=1.5x | pass |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005360 | flint | 0.004979 | 1.0765 | <=1.2x | pass |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.113561 | flint | 0.113581 | 0.9998 | <=1.5x | pass |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.310077 | flint | 0.439227 | 0.7060 | <=1.5x | pass |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.061044 | symengine | 0.065792 | 0.9278 | <=1.3x | pass |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.151071 | symengine | 0.172972 | 0.8734 | <=1.3x | pass |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.010039 | symbolica | 0.008486 | 1.1830 | <=1.5x | pass |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002625 | none | n/a | n/a | <=0.0045ms | pass |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.282776 | numpy | 2.689823 | 0.1051 | <=1ms | pass |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.328451 | numpy | 63.712614 | 0.0679 | <=6.5ms | pass |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.751057 | numpy | 2.689823 | 1.0228 | <=3.8ms | pass |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.364750 | symbolica | 4.475525 | 0.9752 | <=8ms | pass |
| G16 | univar_mul_z | `{"len":500}` | 0.016822 | flint | 0.014497 | 1.1604 | <=1.3x | pass |
| G17 | univar_mul_z | `{"len":2000}` | 0.068277 | flint | 0.083385 | 0.8188 | <=1.3x | pass |
| G18 | bigint_mul | `{"bits":131072}` | 0.215410 | flint | 0.188701 | 1.1415 | <=1.5x | pass |

Drift probes: `start` 3.059 ms (2026-11-23T07:45:18Z), `end` 3.063 ms (2026-11-23T08:53:29Z), `final-start` 3.513 ms (2026-11-23T09:02:51Z), `final-end` 4.113 ms (2026-11-23T09:26:52Z).

---

## Caveats

1. **Host noise.** Load averages moved between 1 and 8 during the window. The drift probes start/end at 3.059 / 3.063 ms, then 3.513 / 4.113 ms for the final window (the scorecard's `drift_ratio_end_over_start` is 1.3448): the host got ~34% slower between the first and last probe. Every ratio uses interleaved fresh-process best-of-five and the A/B ledger is instruction-count based, which is load-independent. The one place where wall-clock A/B was misleading (the dense-emission counter: early readings suggested 2× wins, instructions showed a 12% loss) is documented and reverted.
2. **`callgrind` is unusable for this binary** in this environment (zero-byte output for the Rust executable; fine for `/bin/echo`). Instruction counts come from `perf stat -e instructions`, which the sprint contract allows.
3. **Isolated reference legs.** sympy/symengine run scaled inside the isolated runner; `zym`, `zym-1t` and `symbolica` do not, so no ratio in this report depends on the scaling.
4. **Post-window cleanup.** The env-gated profiling `eprintln!` scaffolding added during the LCC investigation (only active with `ZYM_FMP_TRACE` set) was removed from `factor_mpoly.rs` after the measurement window; the measured binary and the committed tree differ only by that dead code. The workspace gates were re-run on the committed tree and the kernel manifest in `results-zv3/` corresponds to it.
5. **`non_monic_prod`** (39 µs, 1.60×) is a small fixture whose isolated min moved by ±15% between windows (0.055–0.063 ms in the A/B streams, 0.039 ms in the final isolated run); the row is noise-dominated and is reported as measured.

## Next steps

1. **`factor_mpoly`**: variable-by-variable Hensel lifting and cached partial subset products in `RecSearch`; the gap is algorithmic.
2. **`rules_cancel`**: a streaming `from_dag`/GCD pipeline that reuses one arena and one coefficient buffer, or a certified modular GCD for small bivariate inputs.
3. **`isolate_real_roots`**: an `i128` Sturm chain behind the same fallback discipline as the Hensel fast path.
4. **`fateman_z`/`fateman_zp` 1t**: dense Kronecker for the fully dense regime, or a destination-table scatter-add.

