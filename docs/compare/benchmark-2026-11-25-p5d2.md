# Phase 5D.2 — surpassing Symbolica on the Gröbner pairs (`p5d2`)

- **Report date:** 2026-11-25
- **Benchmark window:** 2026-11-25T05:37:14Z → 2026-11-25T06:03:58Z (`benchmarks/compare/results-p5d2/drift.tsv`)
- **Baseline:** p5d1 (`docs/compare/benchmark-2026-11-24-p5d1.md`, `benchmarks/compare/results-p5d1/`)
- **Artifacts:** `benchmarks/compare/results-p5d2/` (full suite, gates, memory, drift, scorecard, `item-logs/`), `benchmarks/compare/results-p5d2-isolated/` (40-family isolated best-of-five)

The sprint targeted the only three pairs that were still slower than Symbolica: `groebner_q / katsura3` (2.237×), `groebner_fp / katsura4` (1.508×) and `groebner_q / cyclic4` (1.414×). Both engines were rebuilt on the packed-monomial representation, and the exact `Q` path moved from generic `QField` Buchberger with `BigVal` rationals to a primitive-integer packed engine.

---

## Protocol

**Host.** AMD Ryzen 7 8845H, 8 cores / 16 threads, WSL2 Linux 6.18.58.1. The drift probes bracket the window (3.206 → 3.048 ms).

**Toolchain.** rustc/cargo 1.100.0; release profile `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`. Symbolica runs single-threaded under its licence, so `zym-1t` is the like-for-like column; ratio = zym ms / Symbolica ms (lower is better, a win is < 1.0).

**Pair set.** 71 pairs carry a Symbolica timing in this window; the Phase 5A/5B calculus/factor/rules set and the Phase 5D Gröbner/linear-algebra families are reported separately.

**Timing basis.** Full suite (`run_p5ab.sh` per leg) plus a 40-family isolated best-of-five pass: every family for the three ratio legs (`zym`, `zym-1t`, `symbolica`) and for the gate-reference legs (`flint`, `symengine`, `numpy`), 5 fresh processes each (900 files). Every ratio uses the isolated minimum for both legs when available, otherwise the full-suite minimum for both; the gate rows use the isolated best-of-five on both sides, as the scorer requires.

**A/B protocol.** Every optimization item was gated by an interleaved A/B with raw logs under `results-p5d2/item-logs/`; items that lost were reverted or disabled by default.

**Hard invariants.** `crates/zym-core/` is untouched (`git status` shows no change in that directory); the workspace is pure Rust with no C/C++ FFI, and the engines are clean-room implementations (no Symbolica or FLINT code). The 8-crate `wasm32-unknown-unknown --no-default-features` check passes, as do `cargo fmt`, the zero-warning `cargo check --workspace --all-targets`, both test profiles and the zero-allocation bench.

---

## Result on one page

| Metric (zym / Symbolica) | p5d1 | **p5d2** |
|---|---:|---:|
| Overall, 1 thread — geomean | 0.332 | **0.311** |
| Overall, 1 thread — wins | 51/71 | **54/71** |
| Overall, 16 threads — geomean | 0.267 | **0.252** |
| Overall, 16 threads — wins | 55/71 | **58/71** |
| Phase 5A/5B set, 1 thread — geomean | 0.304 | **0.303** |
| Phase 5A/5B set, 1 thread — wins | 25/34 | **25/34** |
| Pairs slower than Symbolica (1t) | 20 | **17** |
| Pairs above 2.0× (1t) | 1 | **0** |
| Phase 4.2 gates | 18/18 | **18/18** |
| Checksum mismatches | 0 | **0** |
| Managed leak-audit failures | 0 | **0/52** |

**Against the sprint targets.** Absolute isolated times: `groebner_q / katsura3` 37.8 µs (target < 90 µs), `groebner_q / cyclic4` 12.7 µs (target < 28 µs), `groebner_fp / katsura4` 164.2 µs (target < 180 µs) and `groebner_fp / cyclic4` 10.9 µs (ceiling 21 µs). Ratios: `groebner_q / katsura3` 0.41×, `groebner_q / cyclic4` 0.35× and `groebner_fp / katsura4` 0.85×. No pair with a Gröbner Symbolica leg is above 1.0×. No pair in the whole set is above 2.0× on the 1t basis.

---

## Gröbner pairs (isolated best-of-five)

| case | params | p5d1 1t | p5d2 1t | Symbolica | 1t/Sym | 16t/Sym |
|---|---|---:|---:|---:|---:|---:|
| groebner_fp | `{"p":998244353,"variant":"katsura4_fp"}` | 279.4 µs | 164.2 µs | 192.8 µs | 0.852× | 0.837× |
| groebner_fp | `{"p":998244353,"variant":"cyclic4_fp"}` | 19.9 µs | 10.9 µs | 31.4 µs | 0.348× | 0.349× |
| groebner_q | `{"variant":"katsura3_q"}` | 202.3 µs | 37.8 µs | 92.9 µs | 0.407× | 0.409× |
| groebner_q | `{"variant":"cyclic4_q"}` | 46.6 µs | 12.7 µs | 36.2 µs | 0.352× | 0.349× |

All other pairs with a Symbolica timing (sorted by 1t ratio):

| case | params | p5d1 1t | p5d2 1t | Symbolica | 1t/Sym | 16t/Sym |
|---|---|---:|---:|---:|---:|---:|
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 32.7 µs | 34.7 µs | 19.2 µs | 1.804× | 1.821× |
| fateman_z | `{"d":8,"in_terms":495}` | 220.2 µs | 228.6 µs | 139.0 µs | 1.644× | 0.815× |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 36.8 µs | 38.0 µs | 23.6 µs | 1.607× | 1.602× |
| fateman_z | `{"d":10,"in_terms":1001}` | 687.8 µs | 703.1 µs | 451.4 µs | 1.558× | 0.716× |
| fateman_z | `{"d":14,"in_terms":3060}` | 5716.3 µs | 5.98 ms | 4.39 ms | 1.362× | 0.296× |
| fateman_z | `{"d":12,"in_terms":1820}` | 2104.9 µs | 2.21 ms | 1.64 ms | 1.343× | 0.436× |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 49.0 µs | 50.9 µs | 38.2 µs | 1.334× | 1.350× |
| rules_cancel | `{"deg":6,"vars":3}` | 11.9 µs | 12.8 µs | 10.3 µs | 1.242× | 1.264× |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 34.7 µs | 36.6 µs | 29.9 µs | 1.225× | 1.215× |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 21.7 µs | 22.6 µs | 18.7 µs | 1.208× | 1.195× |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 0.7 µs | 0.721 µs | 0.601 µs | 1.200× | 1.185× |
| diff_nested | `{"order":1,"var":"x"}` | 2.6 µs | 2.705 µs | 2.324 µs | 1.164× | 1.185× |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 870.3 µs | 937.6 µs | 816.3 µs | 1.149× | 1.156× |
| diff_nested | `{"order":2,"var":"x"}` | 9.1 µs | 9.728 µs | 8.616 µs | 1.129× | 1.128× |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 1.0 µs | 1.041 µs | 0.961 µs | 1.083× | 1.084× |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 119.2 µs | 128.3 µs | 122.2 µs | 1.050× | 1.026× |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 5.9 µs | 6.171 µs | 6.061 µs | 1.018× | 1.018× |
| rules_together | `{"p":0,"variant":"four_terms"}` | 18.3 µs | 19.2 µs | 20.0 µs | 0.961× | 0.982× |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4213.0 µs | 4.30 ms | 4.51 ms | 0.954× | 0.100× |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 28.4 µs | 29.9 µs | 31.7 µs | 0.942× | 0.944× |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 10223.0 µs | 11.22 ms | 12.07 ms | 0.930× | 0.253× |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 32.1 µs | 33.5 µs | 38.0 µs | 0.881× | 0.874× |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 7.9 µs | 8.185 µs | 10.1 µs | 0.811× | 0.801× |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 1.2 µs | 1.202 µs | 1.523 µs | 0.789× | 0.816× |
| jacobian_5var | `{"entries":25,"vars":5}` | 29.1 µs | 31.5 µs | 40.7 µs | 0.774× | 0.769× |
| rules_expand | `{"d":8,"vars":4}` | 55.6 µs | 58.7 µs | 77.1 µs | 0.760× | 0.764× |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 26.9 µs | 28.6 µs | 40.1 µs | 0.713× | 0.704× |
| rules_expand | `{"d":12,"vars":4}` | 142.4 µs | 150.1 µs | 248.8 µs | 0.603× | 0.591× |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 167.1 µs | 168.6 µs | 284.8 µs | 0.592× | 0.590× |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 63.4 µs | 66.1 µs | 119.1 µs | 0.555× | 0.561× |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 22.1 µs | 23.2 µs | 42.6 µs | 0.545× | 0.547× |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 463.0 µs | 492.5 µs | 1.05 ms | 0.471× | 0.469× |
| univar_mul_z | `{"len":100}` | 2.5 µs | 2.685 µs | 5.731 µs | 0.469× | 0.475× |
| rules_apart | `{"p":0,"variant":"a1"}` | 20.7 µs | 22.2 µs | 48.1 µs | 0.463× | 0.459× |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 376.7 µs | 399.2 µs | 941.8 µs | 0.424× | 0.422× |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 69.3 µs | 73.0 µs | 178.3 µs | 0.410× | 0.412× |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 41783.0 µs | 45.67 ms | 112.14 ms | 0.407× | 0.144× |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 40893.7 µs | 43.52 ms | 109.65 ms | 0.397× | 0.041× |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 42.1 µs | 42.1 µs | 106.5 µs | 0.396× | 0.395× |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 106.4 µs | 109.3 µs | 278.6 µs | 0.392× | 0.392× |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2755.1 µs | 2.77 ms | 7.18 ms | 0.387× | 0.044× |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 464.2 µs | 491.4 µs | 1.41 ms | 0.349× | 0.349× |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 4.9 µs | 5.050 µs | 16.8 µs | 0.300× | 0.298× |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 16.0 µs | 16.8 µs | 57.6 µs | 0.291× | 0.292× |
| calc_series | `{"variant":"symbolic_param_8"}` | 19.0 µs | 20.2 µs | 76.3 µs | 0.265× | 0.261× |
| rules_apart | `{"p":0,"variant":"a2"}` | 13.3 µs | 14.3 µs | 56.8 µs | 0.251× | 0.255× |
| solve_univar | `{"eq":"factored5"}` | 18.4 µs | 19.3 µs | 78.3 µs | 0.247× | 0.246× |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 187.9 µs | 198.4 µs | 810.4 µs | 0.245× | 0.249× |
| univar_mul_z | `{"len":500}` | 16.0 µs | 16.8 µs | 76.7 µs | 0.219× | 0.222× |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 701.3 µs | 721.3 µs | 3.30 ms | 0.219× | 0.217× |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 9.0 µs | 9.417 µs | 48.5 µs | 0.194× | 0.195× |
| solve_univar | `{"eq":"quad"}` | 4.5 µs | 4.659 µs | 28.0 µs | 0.166× | 0.170× |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 73306.2 µs | 78.18 ms | 707.74 ms | 0.110× | 0.019× |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 3.8 µs | 4.007 µs | 48.2 µs | 0.083× | 0.082× |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 477.4 µs | 484.1 µs | 6.73 ms | 0.072× | 0.071× |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 88.7 µs | 95.2 µs | 1.48 ms | 0.064× | 0.064× |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 97.8 µs | 104.2 µs | 1.71 ms | 0.061× | 0.061× |
| univar_mul_z | `{"len":2000}` | 65.4 µs | 68.5 µs | 1.15 ms | 0.060× | 0.060× |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 11.4 µs | 12.3 µs | 263.1 µs | 0.047× | 0.046× |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 112.1 µs | 111.6 µs | 2.81 ms | 0.040× | 0.039× |
| calc_series | `{"variant":"sqrt_1_plus_sin_10"}` | 9.6 µs | 10.0 µs | 258.1 µs | 0.039× | 0.039× |
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 24.0 µs | 25.5 µs | 731.3 µs | 0.035× | 0.035× |
| calc_series | `{"variant":"log_cos_12"}` | 6.6 µs | 7.033 µs | 327.4 µs | 0.021× | 0.022× |
| calc_series | `{"variant":"tan_16"}` | 12.4 µs | 13.3 µs | 688.5 µs | 0.019× | 0.019× |
| calc_series | `{"variant":"exp_sin_12"}` | 9.7 µs | 10.3 µs | 2.71 ms | 0.004× | 0.004× |
| calc_series | `{"variant":"inv_sin_laurent_12"}` | 9.5 µs | 10.0 µs | 3.27 ms | 0.003× | 0.003× |
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.0 µs | 0.030 µs | 127.6 µs | 0.000× | 0.000× |

---

## Microbenchmarks (`cargo bench --bench p5d_groebner_linalg`)

| case | p5d | p5d1 | **p5d2** | p5d2 speedup vs p5d1 |
|---|---:|---:|---:|---:|
| groebner_fp Buchberger Katsura-4 | 2332.5 µs | 2335.1 µs | **2202.4 µs** | 1.06× |
| groebner_fp F4 Katsura-4 | 1604.7 µs | 307.1 µs | **120.5 µs** | 2.55× |
| groebner_fp Buchberger Cyclic-4 | 40.9 µs | 38.5 µs | **41.8 µs** | 0.92× |
| groebner_fp F4 Cyclic-4 | 51.6 µs | 20.9 µs | **9.8 µs** | 2.13× |
| groebner_q Katsura-3 | 228.5 µs | 230.7 µs | **31.5 µs** | 7.32× |
| groebner_q Cyclic-4 | 43.2 µs | 44.6 µs | **11.5 µs** | 3.88× |
| FGLM Katsura-3 | 119.4 µs | 67.2 µs | **58.2 µs** | 1.15× |
| FGLM Katsura-4 | 8645.5 µs | 900.9 µs | **802.4 µs** | 1.12× |
| SymMatrix det | 48.5 µs | 47.4 µs | **44.1 µs** | 1.07× |
| SymMatrix solve | 537.3 µs | 45.2 µs | **43.2 µs** | 1.05× |
| SymMatrix charpoly | 231.0 µs | 43.7 µs | **41.4 µs** | 1.06× |
| int_forms hnf | 85.6 µs | 85.6 µs | **83.5 µs** | 1.03× |
| int_forms snf | 9.0 µs | 9.0 µs | **8.5 µs** | 1.06× |
| int_forms lll | 27.6 µs | 27.7 µs | **26.1 µs** | 1.06× |

---

## What changed

### Step 1 — F4 over `F_p` (`crates/zym-groebner/src/f4_fast.rs`)

- **Word-sized modular arithmetic.** For `p < 2^32` a product is below `2^64`, so a Barrett fold (`Mod::reduce`, one 128x64 multiply) replaces the `__umodti3` 128-bit remainder the C/D inner loops paid per entry; row updates reuse the quotient precomputation (`Mod::mul_shoup`) for the row-constant factor. The reducer pivots are monic multiples of monic basis rows, so their inversion is skipped entirely.
- **Packed monomial algebra.** `MonoCtx::cmp` for GRevLex is a degree test plus a plain numeric comparison of the packed word (reverse-lex on bytes); `mul` and `divides` are SWAR byte-parallel operations with a carry/borrow mask instead of per-variable loops. Both are fuzz-tested against the byte-loop reference (`swar_monomial_ops_match_byte_loop`, `packed_grevlex_matches_reference`).
- **Matrix kernels.** Pivot columns are kept as a sorted `u32` list, rows carry their active span (`first..=last`), and the C/D updates stop at the pivot row's own last non-zero column. Reminder maps and the column map use `foldhash::fast::FixedState`.
- **Sequential division** (`reduce_excluding`) uses a moving head and two reused buffers instead of rebuilding a `Vec` per reduction step.

### Step 2 — exact `Q` engine (`crates/zym-groebner/src/f4_q_fast.rs`)

- **Primitive integer polynomials** over packed monomials. Input denominators are cleared once; every remainder/insertion is normalised to `gcd = 1` with positive leading coefficient; reduction is fraction-free (`lc·f − c·mono·g`, with the terms already moved aside scaled alongside the remainder).
- **Inline `QInt` coefficients**: `i128` with checked operations that promote to `malachite::Integer` only on overflow; Katsura-3's larger rows promote, Cyclic-4's stay inline.
- **Sound one-prime tracer.** `ZYM_QFAST_TRACER=1` first runs the same algorithm modulo `998244353` and records the pairs whose S-polynomial reduces to zero, keyed by their leading monomials; the exact run skips them. Skipping is only legal with a certificate, so the traced run checks that every generator and every S-polynomial of the result reduces to zero and falls back to the untraced run (then to the generic `QField` Buchberger) if it fails. The tracer is a **measured loss** on these fixtures (the skipped pairs are cheap and the certificate is not), so the default is the untraced exact loop; `item-logs/step2-f4-q-ab.txt` records both sides.
- **Certificate placement.** The untraced loop needs no extra certificate: Buchberger's theorem with the already-implemented product and chain criteria proves the result. Only tracer-skipped pairs require the certificate; leaving it off the default path removed 70% of the engine's instructions (91.8M → 27.8M on Katsura-3).
- **Same algorithm, same criteria.** Sugar-batched pair selection, Gebauer–Möller product and chain criteria, primitive interreduction; the output is converted to monic `Poly<QField>` and canonicalised, which is exactly the generic Buchberger basis.

### Correctness

- `f4_q_fast::tests::fast_q_matches_buchberger_on_fixtures` compares the untraced path and the traced path at `p = 998244353`, `2`, `3`, `5` against `buchberger` on the twisted cubic, circle–hyperbola, Katsura-3, Katsura-4 and Cyclic-4.
- `fast_q_matches_buchberger_on_random_ideals` does the same for 30 deterministic random 3/4-variable ideals.
- The `cross_bench` signatures for all four Gröbner pairs are byte-identical to the p5d1 records.

---

## Per-item A/B ledger

Raw logs under `benchmarks/compare/results-p5d2/item-logs/`; `Ir` is `perf stat -e instructions` (whole process, load-independent), `ms` is interleaved fresh-process min-of-five.

| item | before | after | log |
|---|---:|---:|---|
| F4-fp katsura4 — baseline → Barrett/Shoup + foldhash + packed cmp + spans | 1,664,582,751 Ir (scale 100) | 1,096,205,148 Ir | `step1-f4-fp-ab.txt` |
| ↑ + local fast inverses, skip monic pivots | 1,096,205,148 Ir | 982,264,206 Ir | `step1-f4-fp-ab.txt` |
| ↑ + in-place sequential division | 982,264,206 Ir | 968,864,119 Ir | `step1-f4-fp-ab.txt` |
| ↑ + SWAR monomial mul/divides | 968,864,119 Ir | **757,252,482 Ir** | `step1-f4-fp-ab.txt` |
| F4-fp cyclic4 — same chain | 233,904,145 Ir (scale 200) | **112,657,255 Ir** | `step1-f4-fp-ab.txt` |
| Q engine katsura3 — QField Buchberger → primitive-int engine (+ certificate) | 133,869,880 Ir (scale 20) | 91,819,894 Ir | `step2-f4-q-ab.txt` |
| ↑ certificate only for tracer-skipped pairs | 91,819,894 Ir | **27,775,798 Ir** | `step2-f4-q-ab.txt` |
| Q engine cyclic4 — same chain | 157,088,326 Ir (scale 100) | **48,604,637 Ir** | `step2-f4-q-ab.txt` |
| one-prime tracer (default off) — katsura3 / cyclic4 | 27,775,798 / 48,604,637 Ir | 111,357,437 / 160,917,639 Ir | `step2-f4-q-ab.txt` |

---

## Verification

### Workspace gates — all pass

`benchmarks/compare/results-p5d2/workspace.md`:

| gate | command | result |
|---|---|---|
| tests (release) | `cargo test --workspace --release` | **PASS** (0 failures) |
| tests (debug) | `cargo test --workspace` | **PASS** (0 failures) |
| all targets | `cargo check --workspace --all-targets` | **PASS**, 0 warnings |
| formatting | `cargo fmt --all --check` | **PASS** |
| wasm32 | `cargo check --target wasm32-unknown-unknown --workspace --no-default-features` | **PASS** (8 crates) |
| zero-allocation | `cargo bench --bench p0_arena_intern` | **PASS** |
| kernel audit | sha256 of `crates/**/*.rs`/`*.wgsl` vs the window manifest | `KERNEL_EDITS: none` |

### Checksum parity

`python3 benchmarks/compare/verify_p5ab.py benchmarks/compare/results-p5d2` → `Raw records: 1056; groups: 216; mismatches: 0; unverified groups: 0`.

### Leak audit

92 audit rows (52 managed); `base_big_after − base_big` failures: **0**. The memory runs repeat the audits; `audit_groebner_linalg_leak` is included.

### Peak RSS

| run | peak RSS |
|---|---:|
| `audit_algebra_leak` | 8.54 MB |
| `audit_calculus_leak` | 17.26 MB |
| `audit_groebner_linalg_leak` | 7.18 MB |
| `audit_rules_leak` | 10.84 MB |
| `det_z` | 9.84 MB |
| `factor_mpoly` | 6.43 MB |
| `factor_z` | 5.94 MB |
| `fateman_zp` | 32.57 MB |

### Sprint gates — 18/18 pass

| gate | case | params | zym | ref | ref ms | ratio | target | status |
|---|---|---|---:|---|---:|---:|---|---|
| G01 | det_z | `{"n":8}` | 0.002385 | flint | 0.001513 | 1.5763 | <=2x | pass |
| G02 | det_z | `{"n":16}` | 0.039293 | flint | 0.024275 | 1.6187 | <=2x | pass |
| G03 | det_z | `{"n":32}` | 0.172400 | flint | 0.123129 | 1.4002 | <=1.5x | pass |
| G04 | det_z | `{"n":48}` | 0.409722 | flint | 0.475605 | 0.8615 | <=1.5x | pass |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005330 | flint | 0.005039 | 1.0577 | <=1.2x | pass |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.113231 | flint | 0.115485 | 0.9805 | <=1.5x | pass |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.323121 | flint | 0.415223 | 0.7782 | <=1.5x | pass |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.058960 | symengine | 0.071864 | 0.8204 | <=1.3x | pass |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.147113 | symengine | 0.188711 | 0.7796 | <=1.3x | pass |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009718 | symbolica | 0.008616 | 1.1279 | <=1.5x | pass |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002705 | none | n/a | n/a | <=0.0045ms | pass |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.314324 | numpy | 2.710692 | 0.1160 | <=1ms | pass |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.531589 | numpy | 70.467408 | 0.0643 | <=6.5ms | pass |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.774781 | numpy | 2.710692 | 1.0236 | <=3.8ms | pass |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.303765 | symbolica | 4.509798 | 0.9543 | <=8ms | pass |
| G16 | univar_mul_z | `{"len":500}` | 0.017012 | flint | 0.014648 | 1.1614 | <=1.3x | pass |
| G17 | univar_mul_z | `{"len":2000}` | 0.068958 | flint | 0.084147 | 0.8195 | <=1.3x | pass |
| G18 | bigint_mul | `{"bits":131072}` | 0.225009 | flint | 0.188651 | 1.1927 | <=1.5x | pass |

---

## Not landed

- **`Simplify` reducer-row cache.** Caching reduced rows across F4 rounds was not implemented: with the packed representation the symbolic-preprocessing share fell to ~20% and the reducers these fixtures request do not recur across rounds, so the cache would add bookkeeping without a measured win. The A/B logs cover the changes that did land; this item remains a possible follow-up for ideals with repeated high-degree multiples.
- **Multi-entry delayed reduction.** The C/D loops reduce every entry with a Barrett fold (and a fixed-multiplier Shoup multiply) instead of accumulating several unreduced products per output cell; after the SWAR change the profile is dominated by the multiply-add stream rather than by the reduction itself, so the accumulator variant was not pursued.

---

## Caveats

1. **The geometrically small fixtures are noise-sensitive.** `groebner_q` runs in 12–37 µs and `groebner_fp / cyclic4` in ~11 µs, so the isolated best-of-five is what makes the ratios stable; individual runs move by 5–15%.
2. **The tracer is disabled by default** because it is a measured 3–4× instruction-count loss on these fixtures; the implementation and its unlucky-prime fallback remain tested (`ZYM_QFAST_TRACER=1`).
3. **Isolated reference legs.** `sympy` is not part of the isolated pass (no gate uses it and its `det_z n=128` symbolic determinant dominates the window); its full-suite records remain in `results-p5d2/`.
4. **`QInt` promotion** is exercised by the Katsura-3 rows (the `i128`-only experiment overflowed); Katsura-4's differential test keeps the promotion path covered.
5. **Measurement window.** Another session on this host compiled Giac/Symbolica probes (load average 7–8) during the first isolated pass, so that pass was discarded and the isolated basis was re-measured in a quiet window; the full-suite legs were measured before the competing build started. The drift probes bracket the shipped window.
6. **Post-measurement cleanup.** The final tree differs from the measured binary only in module documentation and one diagnostic message string (no executable code); the workspace gates were re-run on the final tree and its manifest is the one in `results-p5d2/`.

## Next steps

1. Use the packed exact engine for the FGLM replay and the symbolic-matrix solve (same primitive-integer pattern).
2. Extend the tracer to *pair scheduling* (skip expensive non-zero pairs, not just zero-reducing ones) once a cheaper exact certificate exists.
3. Push `groebner_fp / katsura4` below 100 µs with a SIMD modular AXPY in the C block (the remaining profile is ~60% row elimination).

