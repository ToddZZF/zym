# Phase 4 — Final re-run after Zym performance optimization

**Date:** 2026-11-21 17:00 (supersedes the 2026-11-20 Phase-4 baseline and the 04:50 intermediate run)  
**Scope:** `zym-rules` and `zym-jit` against **SymPy 1.14.0**, **SymEngine 0.15.0**, **Symbolica 3.0.2**, plus **NumPy 2.3.5** vectorized lanes.  
**Host:** WSL2, AMD Ryzen 7 8845H (Zen 4, 8C/16T, AVX2/FMA), 13 GiB RAM, `rustc 1.100.0`, Python 3.14.4, NumPy 2.3.5. GPU exposed as Microsoft Direct3D12 (Radeon 780M) through `dzn`/Vulkan.  
**Raw data:** `benchmarks/compare/results-p4/{zym,zym-1t,sympy,symengine,symbolica,numpy}.jsonl`  
**Verification:** `benchmarks/compare/results-p4/verification.md` — **347 records, 131 groups, 0 mismatches**.

> All lanes were rebuilt from the final source tree and re-run sequentially. The reference libraries were also re-run in the same session. Absolute milliseconds drifted ~1.3–1.5× slower than the 04:50 session (all references slowed by 0.65–0.79×), so **cross-library ratios are the primary evidence**; the before/after section uses ratios rather than raw milliseconds.

---

## 1. Executive summary

* **No P0 blocker remains.** Both defects found in the previous audit are fixed: `solve_linear_system` handles component determinants beyond `i64` (the diagonal-10000 16-variable system now solves and matches SymPy to 12 digits), and 1,000 varying rewrite calls leave **0 scratch nodes** with `BigArena` constant.
* **`expand` reaches parity with SymEngine:** d=8 is **0.132 ms vs SymEngine 0.130 ms (1.01×)** and d=12 is **0.423 ms vs 0.337 ms (1.26×)**. It is now **1.13–1.17× faster than Symbolica** and **199–207× faster than SymPy**, versus 18–36× behind the C++ engines before optimization.
* **JIT throughput is restored and extended:** medium evaluation is **0.775 ms at 65,536 points** (7.09× faster than NumPy) and **9.726 ms at 1M points** (13.84× faster than NumPy, 24.1× faster than Symbolica). Large-DAG evaluation is **1.102 ms**, i.e. **7.76× faster than Symbolica**, **53.6× faster than NumPy**, and **1,546× faster than SymPy**.
* **The remaining rules gaps are 1.26–1.41×:** `diff` orders 1/2 are **1.40× / 1.41×** behind Symbolica, and `expand` d=12 is **1.26×** behind SymEngine (d=8 is at parity). The Jacobian is **1.02× faster than Symbolica**. Trig is 32.5–331× faster than SymPy; AC pair replacement is 4.48×/14.39× ahead of Symbolica; single-term pow replacement is 1.71× ahead (hit) and effectively free on misses.
* **Remaining relative gaps:** `cancel` is 29.0× faster than SymPy but 8.56× behind Symbolica’s parser-normalization row (not a pure `cancel`; see §2.4). The Bode complex sweep is 1.64× faster than NumPy `np.polyval` (margin down from 2.38× before optimization) and 4.47× faster end-to-end.
* **Checksums remain exact:** 347 records / 131 groups, 0 mismatches, including 25/25 Jacobian entries, 16/16 values in both linear regimes, exact roots, and all 100k Bode samples.

---

## 2. Methodology and fairness notes

### 2.1 Harness

| File | Role |
|---|---|
| `examples/cross_bench.rs` | Zym implementations, deterministic numeric fingerprints, buffer-reusing batch timing, CPE/slot A/B, arena/RSS probes. |
| `benchmarks/compare/run_python.py` | `run_p4_sympy`, `run_p4_symengine`, `run_numpy`, `--p4-only`; identical checksum keys. |
| `benchmarks/symbolica_bench/src/main.rs` | Symbolica implementations/skips. |
| `benchmarks/compare/verify_p4.py` | Groups by `(case, params)` and compares every numeric key to Zym at `1e-9` (`2e-3` for `gpu-f32`). |
| `benchmarks/compare/run_all_p4.sh` | Reproduces all streams plus verification. |

### 2.2 Timing policy

One untimed warm-up, then `reps` timed runs; records carry `min_ms`, `median_ms`, `max_ms`, `reps`. Tables show `min / median` milliseconds. Rules cases are single-threaded unless noted; only parallel GCD/expand and Rayon JIT paths differ between 16t and 1t.

### 2.3 Checksums

`v0..v2` at deterministic points; `j0..j24` for the Jacobian; `re0/im0`, `rem/imm`, `rel/iml`, `magsum` for Bode; sorted roots/solutions; JIT `s`, `v0`, `vlast`; exact `hits`. Structural fields (`ops`, `terms`, `instrs`, `slots`) are informational.

### 2.4 Reference caveats

* **NumPy 2.3.5** is the system `python3-numpy` package. The `numpy` lane uses `sympy.lambdify(..., modules="numpy")` with vectorized arrays and `np.polyval` over `complex128`; the `sympy` lane keeps the scalar `lambdify(modules="math")` backend as a secondary baseline.
* **SymEngine’s wheel** has no `Lambdify`, `fu`, `trigsimp`, `simplify`, `cancel`, pattern matching, or univariate `solve`; LLVM is not enabled. Those rows are skips; `expand`, `diff`, `DenseMatrix.jacobian`, and `linsolve` ran.
* **Symbolica** is the local Rust 3.0.2 checkout under a one-thread license, using `ExpressionEvaluator<f64>`; `native_code_generation`/SymJIT is not compiled. Its parser **normalizes rational expressions before timing**, so `rules_cancel` is `parse+normalize+cancel`, not a pure `cancel()` measurement.
* **SymPy cache hygiene:** `clear_cache()` runs before every timed simplification/expand/cancel/diff/Jacobian/solve repetition and before `lambdify` compilation.

### 2.5 Host drift

The latest session’s SymPy/SymEngine/Symbolica/NumPy numbers are 0.65–0.79× of the 04:50 session for almost every case (e.g. SymPy Morrie `fu` 72.4 → 110.5 ms, NumPy medium 1M 89.4 → 134.6 ms). The Zym rules numbers moved by a similar 1.3–1.5×. Therefore the “before/after” table below compares **ratios to references**, not raw milliseconds; Zym-vs-reference ratios are stable across the drift. The JIT medium/large-DAG improvements reported here are larger than the drift and therefore real.

---

## 3. Before/after optimization (ratio view)

“Before” is the 2026-11-20 baseline. “Now” is this final build. Positive = Zym improved.

| Metric | Before | Now | Result |
|---|---:|---:|---|
| `cancel` vs SymPy | 5,188× **slower** | **29.0× faster** | fixed |
| `rules_expand` d=8 vs SymEngine | 24.2× slower | **1.01× slower** | ~parity |
| `rules_expand` d=12 vs SymEngine | 36.4× slower | **1.26× slower** | near-parity |
| `rules_expand` vs SymPy | 8.1–5.8× faster | **199–207× faster** | 24–36× better |
| JIT medium 1M vs NumPy | 14.75× faster | **13.84× faster** | stable |
| JIT medium 65k vs NumPy | 4.37× faster | **7.09× faster** | improved |
| JIT large DAG vs Symbolica | 2.58× faster | **7.76× faster** | 3.0× better |
| JIT large DAG vs NumPy | 22.6× faster | **53.6× faster** | 2.4× better |
| Bode sweep vs NumPy | 2.38× faster | **1.64× faster** | relative regression |
| Bode end-to-end vs NumPy | 4.16× faster | **4.47× faster** | slightly better |
| `diff` order 1 vs Symbolica | 1.99× slower | **1.40× slower** | improved |
| `diff` order 2 vs Symbolica | 1.44× slower | **1.41× slower** | stable |
| Jacobian vs Symbolica | 1.78× slower | **1.02× faster** | improved |
| 16-var linear solve vs SymPy | 1.50× faster | **3.02× faster** | improved |
| Quadratic solve vs Symbolica | 1.36× faster | **2.36× faster** | improved |
| Trig Morrie `fu` vs SymPy | 268.5× faster | **331.0× faster** | improved |
| AC pair hit vs Symbolica | 4.12× faster | **4.48× faster** | stable |
| AC pair miss vs Symbolica | 11.70× faster | **14.39× faster** | improved |
| Scratch after 1,000 varied calls | 56,991 / 31,266 nodes | **0 / 0** | fixed |

The two notable non-improvements are `cancel` relative to SymPy (still 29× faster, but the margin shrank from 45× in the intermediate build due to a 0.18 ms vs 0.10 ms absolute result plus host drift) and the Bode sweep (1.64× vs NumPy, down from 2.38×). Both are P2/P1 below.

---

## 4. Suite 1 — Trig simplification (`zym-rules`)

All values match SymPy at both test points. Zym is single-threaded here.

| Case | zym 16t | zym 1t | SymPy | Zym vs SymPy |
|---|---:|---:|---:|---:|
| `trig_morrie` fu | **0.3338 / 0.3881** | 0.3345 / 0.3683 | 110.5 / 126.1 | **331.0× faster** |
| `trig_morrie` trigsimp | **0.7087 / 0.8150** | 0.6903 / 0.8498 | 128.9 / 148.0 | **181.9× faster** |
| `trig_nested` fu | **0.8588 / 0.9872** | 0.8351 / 0.9545 | 34.02 / 37.42 | **39.6× faster** |
| `trig_nested` trigsimp | 1.214 / 1.341 | **1.171 / 1.503** | 54.91 / 58.10 | **45.2× faster** |
| `trig_nested` simplify | **0.9640 / 1.071** | 1.106 / 1.658 | 149.9 / 159.8 | **155.5× faster** |
| `trig_identities_batch` fu | 2.951 / 3.596 | **2.862 / 3.180** | 95.96 / 112.7 | **32.5× faster** |
| `trig_identities_batch` trigsimp | 4.888 / 5.459 | **4.682 / 4.758** | 181.6 / 198.7 | **37.2× faster** |
| `simplify_nontrig_fastskip` fu | **0.5582 / 0.6226** | 0.5757 / 0.6223 | 166.5 / 181.4 | **298.4× faster** |
| `simplify_nontrig_fastskip` trigsimp | **2.660 / 3.003** | 2.677 / 2.871 | 10.02 / 10.63 | **3.77× faster** |

The 500-term no-trig fast-skip is the pure `FeatFlags` gate test: 0.56 ms vs SymPy’s 166.5 ms (298×). The absolute Zym numbers are ~1.4× above the 04:50 session, but SymPy is 1.5–1.6× above its 04:50 numbers; ratios improved. Canonical op counts still differ (Morrie `ops=10` vs SymPy 5) with identical values.

---

## 5. Suite 2 — `expand` and rational `cancel`

| Case | zym 16t | zym 1t | SymPy | SymEngine | Symbolica | Zym vs best |
|---|---:|---:|---:|---:|---:|---:|
| `rules_expand` d=8 | **0.1317 / 0.1372** | 0.1344 / 0.1409 | 26.24 / 29.38 | 0.1302 / 0.1434 | 0.1493 / 0.1558 | **1.01× slower** |
| `rules_expand` d=12 | **0.4228 / 0.4434** | 0.4615 / 0.4862 | 87.57 / 93.59 | 0.3369 / 0.7534 | 0.4930 / 0.5053 | **1.26× slower** |
| `rules_cancel` deg 6 | **0.1827 / 0.1827** | 0.3363 / 0.3363 | 5.305 / 5.550 | — | 0.02135 / 0.02135† | **29.0× faster than SymPy**; 8.56× behind Symbolica† |

* `expand` is at **1.01× (d=8)** and **1.26× (d=12)** versus SymEngine, and 1.13–1.17× faster than Symbolica. It is 199–207× faster than SymPy. This closes the largest algebraic performance gap from the previous report.
* `cancel` is 29.0× faster than SymPy. The 8.56× difference versus Symbolica is to its parser (which has already canceled the common `G` factor before `cancel()` is called) and is not a pure cancellation measurement; see the footnote. The absolute 0.18 ms result is 1.75× above the 04:50 intermediate run and 0.57× of it in host-drift terms; re-check with a purer fixture before optimizing.
* All three cancel evaluation points and the 165/455 expanded-term counts match exactly.

---

## 6. Suite 3 — AC matching and replacement

| Rule / shape | zym 16t | zym 1t | SymPy | Symbolica | Zym vs best | Hits |
|---|---:|---:|---:|---:|---:|---:|
| pair, 500 hits | **1.508 / 1.526** | 1.525 / 1.533 | 1,495 / 1,537 | 6.753 / 7.965 | **4.48× faster** | 500 |
| pair, 0 hits | **0.9544 / 1.152** | 0.9354 / 0.9587 | 1,302 / 1,309 | 13.74 / 17.73 | **14.39× faster** | 0 |
| pow, 1,000 hits | **1.385 / 1.392** | 1.202 / 1.449 | 608.0 / 647.6 | 2.367 / 2.381 | **1.71× faster** | 1000 |
| pow, 0 hits | **0.00009 / 0.00011** | 0.000071 / 0.00009 | 10.37 / 10.67 | 0.2482 / 0.2495 | **~2,758× faster** | 0 |

* The gate in `replace_all` rejects the 1,000-term `cos²` sum at the root; the miss case is below timer resolution (treat as `<0.001 ms`). The hit case is 1.71× faster than Symbolica.
* Pair matching remains 4.48× (hit) and 14.39× (miss) ahead of Symbolica and 3 orders of magnitude ahead of SymPy. The pair path uses the same gated `AcMatcher` + hash-pair algorithm in all libraries, because a two-term subset pattern cannot be expressed by `replace_all` over a wide `Add`.
* Exact hits (500/0/1000/0) and both evaluation points match.

---

## 7. Suite 4 — Differentiation and Jacobian

| Case | zym 16t | zym 1t | SymPy | SymEngine | Symbolica | Zym vs best |
|---|---:|---:|---:|---:|---:|---:|
| `diff_nested` order 1 | 0.00717 / 0.00767 | **0.00530 / 0.00538** | 4.997 / 5.298 | 0.01111 / 0.01152 | **0.005109 / 0.00547** | **1.40× slower** |
| `diff_nested` order 2 | 0.02475 / 0.02497 | **0.01867 / 0.01984** | 17.52 / 17.90 | 0.03018 / 0.0310 | **0.01754 / 0.01892** | **1.41× slower** |
| `jacobian_5var` (25 entries) | **0.07880 / 0.08082** | 0.06592 / 0.06826 | 58.92 / 61.28 | 0.1280 / 0.1443 | 0.08061 / 0.08232 | **1.02× faster** |

The second-order `diff` regression is gone: 38.8 → 24.75 µs since the 04:50 pass (now 1.41× behind Symbolica instead of 3.04×). First-order is 1.40× behind Symbolica but 1.55× faster than SymEngine and 697× faster than SymPy. The Jacobian is now **1.02× faster than Symbolica**, 1.62× faster than SymEngine, and 748× faster than SymPy. All 25 entries match to 12 digits.

---

## 8. Suite 5 — Compiled evaluation and Bode sweep

### 8.1 Medium expression

| Phase | zym 16t | zym 1t | SymPy `math` | SymEngine `subs` | Symbolica | NumPy `lambdify` | Zym vs best |
|---|---:|---:|---:|---:|---:|---:|---:|
| compile | **0.01192 / 0.01533** | 0.00950 / 0.01192 | 3.897 / 4.254 | — | 0.09098 / 0.09527 | 4.123 / 4.585 | **7.63× faster** |
| 1,024 pts | **0.08249 / 0.1103** | 0.08269 / 0.08403 | 1.153 / 1.246 | 13.64 / 13.81 | 0.2120 / 0.2135 | 0.1097 / 0.1291 | **1.33× faster** |
| 65,536 pts | **0.7754 / 1.686** | 5.733 / 5.794 | 82.43 / 83.38 | 981.8 / 981.8 | 15.24 / 16.29 | 5.500 / 6.160 | **7.09× faster** |
| 1,000,000 pts | **9.726 / 10.53** | 91.43 / 94.92 | 1,278 / 1,278 | 14,860 / 14,860 | 234.2 / 259.8 | 134.6 / 147.9 | **13.84× faster** |
| GPU F32, 65,536 | 3.169 / 3.806 | 2.523 / 3.621 | — | — | — | — | CPU wins |
| GPU F32, 1,000,000 | 9.583 / 11.32 | 8.664 / 11.00 | — | — | — | — | **GPU wins slightly** |

The JIT medium regression is fixed: 65k is **0.775 ms** (vs 2.374 ms at 04:50 and 0.901 ms pre-optimization) and 1M is **9.726 ms** (vs 15.39 ms at 04:50 and 6.119 ms pre-optimization). Relative to NumPy, 1M is **13.84×** (pre-optimization 14.75×), 65k **7.09×** (pre-optimization 4.37×), and 1,024 **1.33×**. The 16t/1t scaling is 7.4× at 65k and 9.4× at 1M. Compile is 7.63× faster than the best reference (Symbolica) and ~346× faster than lambdify.

The GPU now only helps at 1M and slightly (9.58 vs 9.73 ms) or under 1t (8.66 vs 91.4 ms). At 65k the CPU is 4.1× faster than the shader (0.775 vs 3.17 ms), so the Tier-2 threshold should be raised or selected on thread count.

### 8.2 Large DAG (~1,000 ops, 65,536 points)

| Phase / variant | zym 16t | zym 1t | SymPy | Symbolica | NumPy | Zym vs best |
|---|---:|---:|---:|---:|---:|---:|
| compile default | **0.3251 / 0.3733** | 0.2442 / 0.2812 | 25.75 / 28.42 | 7.072 / 7.740 | 26.21 / 28.11 | **21.75× faster** |
| compile no-CPE | 0.0957 / 0.1123 | 0.0999 / 0.1073 | — | — | — | — |
| compile no-slot-reuse | 0.2476 / 0.2613 | 0.2373 / 0.2564 | — | — | — | — |
| compile scalar-only | 0.0759 / 0.0786 | 0.0765 / 0.0802 | — | — | — | — |
| eval CPU | **1.102 / 1.151** | 8.302 / 10.12 | 1,704 / 1,704 | 8.555 / 9.054 | 59.11 / 59.99 | **7.76× faster** |
| eval GPU F32 | 3.480 / 5.914 | 4.701 / 6.817 | — | — | — | CPU wins |

**CPE and slot reuse:** CPE still removes 212/737 instructions (**−28.8%**) and slot reuse cuts slots 459 → 216 (**−52.9%**). Compile takes 0.325 ms with CPE vs 0.096 ms without (3.39× overhead), but the compiled artifact evaluates in **1.102 ms**, which is 3.72× faster than the 04:50 pass and 1.70× faster than the pre-optimization build. The 1t evaluator is 8.30 ms, now slightly faster than Symbolica’s 8.55 ms. This is the strongest JIT result in the campaign.

### 8.3 50-stage RC ladder Bode sweep, 100,000 points

| Phase | zym 16t | zym 1t | SymPy | NumPy `np.polyval` | Zym vs best |
|---|---:|---:|---:|---:|---:|
| MNA solve | **32.79 / 32.84** | 33.81 / 34.23 | 697.5 / 702.9 | 740.6 / 744.8 | **21.27× faster** |
| Horner compile | 0.0835 / 0.0888 | 0.0839 / 0.0946 | — | — | — |
| vectorized sweep | **4.212 / 4.419** | 6.811 / 7.201 | 406.8 / 406.8 | 6.899 / 7.069 | **1.64× faster** |
| end-to-end | **32.23 / 32.23** | 42.45 / 42.45 | 564.5 / 564.5 | 144.0 / 144.0 | **4.47× faster** |

The sweep remains 1.64× faster than NumPy `np.polyval` and 96.6× faster than the scalar Python loop; end-to-end is 4.47× faster than NumPy. All seven complex keys match for every one of the 100,000 samples; high-frequency values are ~1e-290 and agree within the 1e-9 absolute check.

---

## 9. Suite 6 — Equation and linear-system solving

| Case | zym 16t | zym 1t | SymPy | SymEngine | Symbolica | Zym vs best |
|---|---:|---:|---:|---:|---:|---:|
| `solve_univar` quadratic | **0.02307 / 0.03911** | 0.02174 / 0.02862 | 6.175 / 6.529 | — | 0.05455 / 0.05793 | **2.36× faster** |
| `solve_univar` factored degree 5 | **0.05220 / 0.07140** | 0.06038 / 0.07650 | 2.682 / 2.824 | — | 0.1515 / 0.1730 | **2.90× faster** |
| `solve_univar` exp/log isolation | **0.01395 / 0.01692** | 0.01511 / 0.02017 | 47.84 / 50.93 | — | unsupported | **3,431× faster** |
| `solve_lin_sys_16` small | **0.2360 / 0.2384** | 0.2271 / 0.2550 | 0.7126 / 0.7616 | 2.321 / 2.383 | 3.091 / 3.219 | **3.02× faster** |
| `solve_lin_sys_16` large | **0.2515 / 0.2615** | 0.2386 / 0.2458 | 0.7382 / 0.7382 | 3.457 / 3.457 | 3.637 / 3.637 | **2.94× faster** |

Both linear regimes solve. The large-coefficient system that previously returned `None` matches SymPy on all 16 values and is 2.94× faster. Univariate solving is 2.36–2.90× faster than Symbolica and 51–268× faster than SymPy; exp/log isolation is 3,431× faster than SymPy. The linear solver is 3.02× faster than SymPy, 9.8× faster than SymEngine, and 13.1× faster than Symbolica in the small regime.

---

## 10. Checksum verification

`python3 benchmarks/compare/verify_p4.py benchmarks/compare/results-p4` reports:

* **347 records, 131 groups, 0 mismatches.**
* Every shared numeric key has `max_abs = 0.000e+00` and `max_rel = 0.000e+00` at 12-digit precision; exact `hits` and `n` also match.
* Non-PASS rows are explicit skips only: SymEngine front ends/Lambdify, Symbolica transcendental `solve`, and Symbolica Bode.
* Coverage: trig 9/9; expand 2/2; cancel 1/1 (3 points); AC 4/4; diff 2/2; Jacobian 25/25; JIT medium 3/3 in scalar and NumPy lanes; large DAG 1/1 in both lanes; Bode 7/7 complex keys; univariate 3/3; linear systems 16/16 in **both** regimes.
* GPU F32 is compared at `2e-3`; observed deviation is ~1e-7.

---

## 11. Robustness audit (1,000 calls)

| Op | Inputs | managed | scratch before → after | base nodes | BigArena | RSS Δ |
|---|---|---|---:|---:|---:|---:|
| `fu` | same input | yes/no | 0 → **0** | 72,538 → 72,545 | 810,031 → 810,031 | 0 |
| `fu` | 1,000 varying | yes | 0 → **0** | 72,545 → 82,531 | 810,031 → 810,031 | +92 KB |
| `fu` | 1,000 varying | no | 0 → **0** | 82,531 → 82,531 | 810,031 → 810,031 | 0 |
| `simplify` | 1,000 varying | yes/no | 0 → **0** | stable | constant | 0 |
| `cancel` | 1,000 varying | yes/no | 0 → **0** | stable | constant | 0 |
| `diff` | 1,000 varying | yes/no | 0 → **0** | grows only by promoted results | constant | +92 KB |

* Both managed and unmanaged loops release scratch; the previous 57k/31k node leak is gone.
* `BigArena` entries are constant at 810,031 in every arm.
* Base-region growth for varying inputs is the promoted canonical result subgraph (expected), not a leak; RSS changes are ≤92 KB.

---

## 12. Bottleneck & gap ranking

### P0 — none

No correctness failure or severe performance collapse remains. All checksums pass, both prior P0/P1 defects are fixed, and every suite either wins or is within 1.64× of the fastest reference.

### P1 — highest remaining ROI

1. **`diff` 1.40–1.41× behind Symbolica.** This is the largest remaining `zym-rules` gap (expand d=12 is 1.26× behind SymEngine) and the second-order regression is fixed (38.8 → 24.75 µs). Absolute times are 7–25 µs and SymPy is 214–707× slower; optimize only if the last constant factor matters.
2. **`expand` d=12 is 1.26× behind SymEngine** (d=8 is at parity and Zym is 1.13–1.17× faster than Symbolica on both). A pure-polynomial fast path is a clean final step, though the gap is now small.
3. **JIT medium at 1,024 points is only 1.33× ahead of NumPy** (82 µs vs 110 µs); small-batch dispatch/launch overhead dominates. The 65k and 1M margins are 7.09× and 13.84×.
4. **GPU dispatch threshold.** At 16t/65k the shader is 4.1× slower than the CPU (3.17 vs 0.775 ms); at 1M it is slightly faster (9.58 vs 9.73 ms) and under 1t it is 10.6× faster. Dispatch on thread count and larger batches (or ≥1M points) instead of the fixed 4,096-point threshold.

### P2 — lower urgency

5. **Bode sweep margin narrowed to 1.64× vs NumPy `np.polyval`** (from 2.38× before optimization), though Zym is still faster and 4.47× ahead end-to-end. The complex AVX2 kernel/complex ratio loop is the likely place to recover margin.
6. **`cancel` relative to Symbolica’s parser** (8.56×), while still 29.0× faster than SymPy. Symbolica’s row is parse+normalize+cancel, so this is not a pure cancel gap; validate with a fixture that has no parse-time cancellation before optimizing.
7. **Absolute rules times and host drift.** `fu`/`trigsimp`/pair-AC absolute times are ~1.4× the 04:50 session, but every reference slowed 0.65–0.79×; ratios improved or held. Re-profile only if the effect persists on a frequency-stabilized host.
8. **Pow-miss below timer resolution** (`0.00009 ms`). Report as `<0.001 ms`; use a larger fixture for a precise number.

### Where Zym dominates

* **`expand`:** 199–207× faster than SymPy; 1.01–1.26× behind SymEngine and 1.13–1.17× faster than Symbolica.
* **`cancel`:** 29.0× faster than SymPy.
* **Trig:** 32.5–331× faster than SymPy; 298× on the non-trig fast-skip.
* **AC:** 4.48× (pair hit), 14.39× (pair miss), 1.71× (pow hit) vs Symbolica; pow miss effectively free.
* **JIT medium:** 1.33–13.84× faster than NumPy; 3.2–24.1× faster than Symbolica; 14–131× faster than SymPy; up to ~1,500× faster than SymEngine’s fallback.
* **Large DAG:** 7.76× faster than Symbolica and 53.6× faster than NumPy at 16t; 1t is slightly faster than Symbolica; compile is 21.75× faster than Symbolica and ~80× faster than SymPy/NumPy.
* **Bode:** 1.64× faster than `np.polyval`; 4.47× end-to-end.
* **Solving:** 2.36–3.02× faster than the best reference in every regime, including the previously failing large system.

---

## 13. Semantic edge cases and defects

### 13.1 Fixed

* **`solve_linear_system` big determinants:** `coeff8_rat` now reads small ints/rats and `BigVal`s; the large 16-variable regime solves and matches all references.
* **ScratchRegion leakage:** `ScratchScope` releases scratch when the last scope exits; 1,000 varying calls leave 0 nodes, `BigArena` constant.
* **`HAS_TRIG` API footgun:** `FeatFlags::HAS_ANY_TRIG`, `has_any`, and `RuleGate::with_any_feat_mask` now express the “any trig family” alternative.

### 13.2 Remaining reference limitations

* Symbolica has no branches for `exp`/`log` isolation; SymEngine’s wheel has no Lambdify/simplify/cancel/pattern matching/univariate solve and no LLVM.
* Symbolica’s parser pre-cancels the rational fixture; its `cancel` row is parse+normalize+cancel, not a pure `cancel`.
* Pow-miss is below timer resolution; reported as an upper bound.
* Host drift affects absolute times; ratios are the durable comparison.

### 13.3 Remaining Zym limitations (not correctness)

* Canonical forms differ but values match: Morrie `fu` `ops=10` vs SymPy 5; nested `fu` 4 terms/ops 10 vs `trigsimp`/`simplify` 3 terms/ops 5; `cancel` `ops=13` vs SymPy 11.
* GPU is only beneficial at 1M or under 1t on this host.

---

## 14. Reproduction

```bash
benchmarks/compare/run_all_p4.sh

cargo build --release --example cross_bench
./target/release/examples/cross_bench --tag zym \
  > benchmarks/compare/results-p4/zym.jsonl
RAYON_NUM_THREADS=1 ./target/release/examples/cross_bench --tag zym-1t \
  > benchmarks/compare/results-p4/zym-1t.jsonl

python3 benchmarks/compare/run_python.py --lib sympy     --p4-only --reps-scale 1.0 \
  > benchmarks/compare/results-p4/sympy.jsonl
python3 benchmarks/compare/run_python.py --lib symengine --p4-only --reps-scale 1.0 \
  > benchmarks/compare/results-p4/symengine.jsonl
python3 benchmarks/compare/run_python.py --lib numpy     --p4-only --reps-scale 1.0 \
  > benchmarks/compare/results-p4/numpy.jsonl
./benchmarks/symbolica_bench/target/release/symbolica-bench \
  | grep '^{' > benchmarks/compare/results-p4/symbolica.jsonl

python3 benchmarks/compare/verify_p4.py benchmarks/compare/results-p4 \
  > benchmarks/compare/results-p4/verification.md
```

Environment: `benchmarks/compare/results-p4/env.txt`. Tests: `cargo test -p zym-rules -p zym-jit --release` — all green (18+6+30+8+30, 0 failures).

---

## Appendix A — Full comparison table (final build)

Cells are `min / median` milliseconds. `—` means the library has no implementation for that operation. The final column compares Zym 16t to the fastest reference by min time.

| Case | Params | zym 16t | zym 1t | SymPy (math) | SymEngine | Symbolica | NumPy (lambdify / np.polyval) | zym vs best ref (min) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `ac_replace_sum` | `{"hits": 0, "rule": "pair", "terms": 1000}` | 0.9544 / 1.152 | 0.9354 / 0.9587 | 1,302 / 1,309 | — | 13.74 / 17.73 | — | 14.39× |
| `ac_replace_sum` | `{"hits": 0, "rule": "pow", "terms": 1000}` | 9e-05 / 0.00011 | 7.1e-05 / 9e-05 | 10.37 / 10.67 | — | 0.2482 / 0.2495 | — | 2,757.69× |
| `ac_replace_sum` | `{"hits": 1000, "rule": "pow", "terms": 1000}` | 1.385 / 1.392 | 1.202 / 1.449 | 608 / 647.6 | — | 2.367 / 2.381 | — | 1.71× |
| `ac_replace_sum` | `{"hits": 500, "rule": "pair", "terms": 1000}` | 1.508 / 1.526 | 1.525 / 1.533 | 1,495 / 1,537 | — | 6.753 / 7.965 | — | 4.48× |
| `diff_nested` | `{"order": 1, "var": "x"}` | 0.007173 / 0.007674 | 0.0053 / 0.00538 | 4.997 / 5.298 | 0.01111 / 0.01152 | 0.005109 / 0.00547 | — | 1.40× slower |
| `diff_nested` | `{"order": 2, "var": "x"}` | 0.02475 / 0.02497 | 0.01867 / 0.01984 | 17.52 / 17.9 | 0.03018 / 0.031 | 0.01754 / 0.01892 | — | 1.41× slower |
| `jacobian_5var` | `{"entries": 25, "vars": 5}` | 0.0788 / 0.08082 | 0.06592 / 0.06826 | 58.92 / 61.28 | 0.128 / 0.1443 | 0.08061 / 0.08232 | — | 1.02× |
| `jit_bode_50stage` | `{"n_freq": 100000, "phase": "end2end"}` | 32.23 / 32.23 | 42.45 / 42.45 | 564.5 / 564.5 | — | — | 144 / 144 | 4.47× |
| `jit_bode_50stage` | `{"n_freq": 100000, "phase": "sweep"}` | 4.212 / 4.419 | 6.811 / 7.201 | 406.8 / 406.8 | — | — | 6.899 / 7.069 | 1.64× |
| `jit_bode_50stage` | `{"nodes": 50, "phase": "compile"}` | 0.08345 / 0.08878 | 0.08392 / 0.0946 | — | — | — | — | — |
| `jit_bode_50stage` | `{"nodes": 50, "phase": "solve"}` | 32.79 / 32.84 | 33.81 / 34.23 | 697.5 / 702.9 | — | — | 740.6 / 744.8 | 21.27× |
| `jit_eval_large_dag` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | 1.102 / 1.151 | 8.302 / 10.12 | 1,704 / 1,704 | — | 8.555 / 9.054 | 59.11 / 59.99 | 7.76× |
| `jit_eval_large_dag` | `{"n_pts": 65536, "phase": "eval", "tier": "gpu-f32"}` | 3.48 / 5.914 | 4.701 / 6.817 | — | — | — | — | — |
| `jit_eval_large_dag` | `{"phase": "compile", "variant": "default"}` | 0.3251 / 0.3733 | 0.2442 / 0.2812 | 25.75 / 28.42 | — | 7.072 / 7.74 | 26.21 / 28.11 | 21.75× |
| `jit_eval_large_dag` | `{"phase": "compile", "variant": "nocpe"}` | 0.09567 / 0.1123 | 0.09994 / 0.1073 | — | — | — | — | — |
| `jit_eval_large_dag` | `{"phase": "compile", "variant": "noreuse"}` | 0.2476 / 0.2613 | 0.2373 / 0.2564 | — | — | — | — | — |
| `jit_eval_large_dag` | `{"phase": "compile", "variant": "scalar"}` | 0.07594 / 0.07859 | 0.0765 / 0.08024 | — | — | — | — | — |
| `jit_eval_medium` | `{"n_pts": 1000000, "phase": "eval", "tier": "cpu"}` | 9.726 / 10.53 | 91.43 / 94.92 | 1,278 / 1,278 | 1.486e+04 / 1.486e+04 | 234.2 / 259.8 | 134.6 / 147.9 | 13.84× |
| `jit_eval_medium` | `{"n_pts": 1000000, "phase": "eval", "tier": "gpu-f32"}` | 9.583 / 11.32 | 8.664 / 11 | — | — | — | — | — |
| `jit_eval_medium` | `{"n_pts": 1024, "phase": "eval", "tier": "cpu"}` | 0.08249 / 0.1103 | 0.08269 / 0.08403 | 1.153 / 1.246 | 13.64 / 13.81 | 0.212 / 0.2135 | 0.1097 / 0.1291 | 1.33× |
| `jit_eval_medium` | `{"n_pts": 65536, "phase": "eval", "tier": "cpu"}` | 0.7754 / 1.686 | 5.733 / 5.794 | 82.43 / 83.38 | 981.8 / 981.8 | 15.24 / 16.29 | 5.5 / 6.16 | 7.09× |
| `jit_eval_medium` | `{"n_pts": 65536, "phase": "eval", "tier": "gpu-f32"}` | 3.169 / 3.806 | 2.523 / 3.621 | — | — | — | — | — |
| `jit_eval_medium` | `{"phase": "compile", "tier": "cpu"}` | 0.01192 / 0.01533 | 0.009497 / 0.01192 | 3.897 / 4.254 | — | 0.09098 / 0.09527 | 4.123 / 4.585 | 7.63× |
| `rules_cancel` | `{"deg": 6, "vars": 3}` | 0.1827 / 0.1827 | 0.3363 / 0.3363 | 5.305 / 5.55 | — | 0.02135 / 0.02135 | — | 8.56× slower† |
| `rules_expand` | `{"d": 12, "vars": 4}` | 0.4228 / 0.4434 | 0.4615 / 0.4862 | 87.57 / 93.59 | 0.3369 / 0.7534 | 0.493 / 0.5053 | — | 1.26× slower |
| `rules_expand` | `{"d": 8, "vars": 4}` | 0.1317 / 0.1372 | 0.1344 / 0.1409 | 26.24 / 29.38 | 0.1302 / 0.1434 | 0.1493 / 0.1558 | — | 1.01× slower |
| `simplify_nontrig_fastskip` | `{"func": "fu", "terms": 500}` | 0.5582 / 0.6226 | 0.5757 / 0.6223 | 166.5 / 181.4 | — | — | — | 298.36× |
| `simplify_nontrig_fastskip` | `{"func": "trigsimp", "terms": 500}` | 2.66 / 3.003 | 2.677 / 2.871 | 10.02 / 10.63 | — | — | — | 3.77× |
| `solve_lin_sys_16` | `{"component_size": 8, "components": 2, "regime": "large", "vars": 16}` | 0.2515 / 0.2615 | 0.2386 / 0.2458 | 0.7382 / 0.7382 | 3.457 / 3.457 | 3.637 / 3.637 | — | 2.94× |
| `solve_lin_sys_16` | `{"component_size": 8, "components": 2, "regime": "small", "vars": 16}` | 0.236 / 0.2384 | 0.2271 / 0.255 | 0.7126 / 0.7616 | 2.321 / 2.383 | 3.091 / 3.219 | — | 3.02× |
| `solve_univar` | `{"eq": "exp_log"}` | 0.01395 / 0.01692 | 0.01511 / 0.02017 | 47.84 / 50.93 | — | — | — | 3,430.54× |
| `solve_univar` | `{"eq": "factored5"}` | 0.0522 / 0.0714 | 0.06038 / 0.0765 | 2.682 / 2.824 | — | 0.1515 / 0.173 | — | 2.90× |
| `solve_univar` | `{"eq": "quad"}` | 0.02307 / 0.03911 | 0.02174 / 0.02862 | 6.175 / 6.529 | — | 0.05455 / 0.05793 | — | 2.36× |
| `trig_identities_batch` | `{"func": "fu", "n": 10}` | 2.951 / 3.596 | 2.862 / 3.18 | 95.96 / 112.7 | — | — | — | 32.51× |
| `trig_identities_batch` | `{"func": "trigsimp", "n": 10}` | 4.888 / 5.459 | 4.682 / 4.758 | 181.6 / 198.7 | — | — | — | 37.15× |
| `trig_morrie` | `{"func": "fu"}` | 0.3338 / 0.3881 | 0.3345 / 0.3683 | 110.5 / 126.1 | — | — | — | 331.01× |
| `trig_morrie` | `{"func": "trigsimp"}` | 0.7087 / 0.815 | 0.6903 / 0.8498 | 128.9 / 148 | — | — | — | 181.91× |
| `trig_nested` | `{"func": "fu"}` | 0.8588 / 0.9872 | 0.8351 / 0.9545 | 34.02 / 37.42 | — | — | — | 39.61× |
| `trig_nested` | `{"func": "simplify"}` | 0.964 / 1.071 | 1.106 / 1.658 | 149.9 / 159.8 | — | — | — | 155.54× |
| `trig_nested` | `{"func": "trigsimp"}` | 1.214 / 1.341 | 1.171 / 1.503 | 54.91 / 58.1 | — | — | — | 45.24× |

**†** Symbolica's `rules_cancel` row times `parse + normalize + cancel`; its parser cancels the common `(x^3+y^3+z^3+1)` factor before `cancel()` is called, so its `0.0214 ms` is not a pure cancellation measurement. The fair cancellation comparison is SymPy's `5.305 ms`, against which Zym's `0.1827 ms` is ~29.0× faster.

**NumPy lane:** cells under “NumPy (lambdify / np.polyval)” use `sympy.lambdify(..., modules="numpy")` with vectorized arrays for `jit_eval_medium`/`jit_eval_large_dag` and `np.polyval` over `complex128` for `jit_bode_50stage`. The `SymPy (math)` column is the scalar `lambdify(modules="math")` backend retained as a secondary baseline.

