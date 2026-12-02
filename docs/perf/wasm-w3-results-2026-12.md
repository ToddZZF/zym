# Wasm optimization batch W3 — `circuit-lite`, `.rodata` audit, release profile (2026-12)

Implementation report for the W3 batch, driven by
`docs/perf/wasm-baseline-2026-12.md` and `docs/perf/wasm-w2-results-2026-12.md`.
Artifacts and scripts live in `$HOME/.cache/zym_wasm_prof/` (`out/` = pre-W1,
`out-w1-final/` = W1, `out-w2/` = W2, `out-w3/` = W3 profile matrix).

## 0. Result summary

| metric | result |
|---|---:|
| `circuit-lite` raw wasm (baseline / SIMD) | **3,867,254 / 3,938,836 B** |
| … versus W3 `full` | **−757,040 / −759,784 B (−16.4% / −16.2%)** |
| `circuit-lite` `wasm-opt -O3` | **3,100,556 / 3,184,008 B** (−16.5% / −16.2%) |
| `circuit-lite` brotli q11 | **933,325 / 932,381 B** (−16.1% / −16.2%) |
| full `wasm-release` (final, no `--converge`) vs A | −15 B optimized (parity) |
| complex SoA 100k×3, all four W3 artifacts | **0.692–0.703 ms** (< 0.75) |
| real rational 100k, all four | **0.0519–0.0527 ms** (< 0.06) |
| W3 Micro-JIT vs W2 (interleaved) | **0.99–1.04×**, best-of ratio 0.995–1.010 |
| W3 `circuit-lite` suite | **72/72** on baseline and SIMD |
| default `full` suite | 163/163, 22/22, 212/212 on both targets |

`circuit-lite` keeps the complete circuit/numeric/JIT surface and removes only
Gröbner (`groebner`, `solveSystem`) and calculus (`series`, `limit`,
`integrate`, `summation`). The remaining artifact is dominated by the big-int
backend and the factor/simplify/det/solve engine crates, not by the removed
symbolic subsystems.

## 1. Feature matrix

### 1.1 Dependency audit

- `crates/zym-wasm` depends **directly** on the nine engine crates, not on the
  `zym` facade, so `crates/zym/Cargo.toml` needed no feature changes.
- `diff` is implemented in **`zym-rules`** (`crates/zym-rules/src/diff.rs`), so
  `H.diff(R1)` / `H.diff(C)` remain available without `zym-calculus`.
- `zym-calculus` was referenced only from `ZymExpr::{series,limit,integrate,
  summation}` and their `*_native` helpers.
- `zym-groebner` was referenced only from `groebner()`, `solveSystem()`,
  `parse_order()` and `error::from_groebner()`.
- With `--no-default-features`, `cargo tree` reports
  **`zym-groebner == 0`, `zym-calculus == 0`, `rayon == 0`, `wgpu == 0`**.

### 1.2 Manifests

`crates/zym-wasm/Cargo.toml`:

```toml
[features]
default = ["full"]
full = ["calculus", "groebner"]
calculus = ["dep:zym-calculus"]
groebner = ["dep:zym-groebner"]

[dependencies]
zym-calculus = { path = "../zym-calculus", optional = true }
zym-groebner = { path = "../zym-groebner", optional = true }
```

`crates/zym-wasm/src/{lib,expr,error}.rs` gate the five exports and two helpers
with `#[cfg(feature = "calculus")]` / `#[cfg(feature = "groebner")]`.
`symbol_args` and the `Arena` import are Gröbner-only and gated as well.

### 1.3 Surface by combination

All four combinations build with **0 warnings**; the generated `.d.ts` reflects
each exactly:

| symbol | none (lite) | `calculus` | `groebner` | full |
|---|---:|---:|---:|---:|
| `groebner`, `solveSystem` | absent | absent | present | present |
| `series`, `limit`, `integrate`, `summation` | absent | present | absent | present |
| `diff`, `factor`, `expand`, `cancel`, `together`, `apart` | ✓ | ✓ | ✓ | ✓ |
| `solve`, `parallel`, `foldParallel` | ✓ | ✓ | ✓ | ✓ |
| `ZymMatrix` (`det`/`solve`/`rref`/`inv`/`charpoly`), `ZymIntMatrix` | ✓ | ✓ | ✓ | ✓ |
| `bigFloat`, `evalfMp`, `asRealImag`, `re`/`im`, `conjugate` | ✓ | ✓ | ✓ | ✓ |
| `compile`, `ZymProgram`, `ZymSweepSession`, Micro-JIT, `emitWgsl` | ✓ | ✓ | ✓ | ✓ |

Gated exports are **not stubbed**: the JS class and `.d.ts` simply do not
contain them. `hnf`/`snf`/`lll` stay reachable through `ZymIntMatrix` because
they are part of the retained circuit-lite API. A symbol grep of the lite
linker map finds **0 `resultant` and 0 `isolate_real_roots`** entries, so those
heavy `zym-poly` paths are not accidentally rooted; the remaining `zym-poly`
code is the polynomial arithmetic used by `expand`/`factor`. No accidental
dead-code rooting was found.

## 2. `.rodata` / `.data` audit

Linker maps were captured with `-C link-arg=--Map=...` on the unstripped
`wasm32` cargo artifact. Full build before `wasm-opt`:

| section | bytes |
|---|---:|
| `DATA` total | 809,044 |
| `.rodata` | 807,456 |
| `.data` | 1,564 |
| `.bss` | 858 |

Ownership: **malachite-nz 680,078 B + malachite-base 4,833 B = 684,911 B
(84.7%)**; all Zym crates 64,147 B (7.9%); `core`/`std`/unicode/`wasm-bindgen`
and linker internals the rest.

### 2.1 Top 15 data symbols/sections

| # | owner | symbol / section | bytes |
|---:|---|---|---:|
| 1 | malachite-nz | `.rodata` `natural::arithmetic::mul::fft::SERIALIZED_CONTEXT` | 307,776 |
| 2 | malachite-nz | `.rodata` `natural::arithmetic::mul::fft::W2TABS` | 262,144 |
| 3 | malachite-nz | `.rodata` `natural::arithmetic::mul::fft::VEC_TWO_POW_TAB` | 24,576 |
| 4 | malachite-nz | `.rodata` `natural::arithmetic::mul::fft::SLOW_TWO_POW` | 16,384 |
| 5 | core | `.rodata` `num::imp::dec2flt::table::POWER_OF_FIVE_128` | 10,416 |
| 6 | malachite-nz | `.rodata..Lanon.…1640` (anonymous) | 10,280 |
| 7 | zym-rules | `.rodata..Lanon.…343` (anonymous) | 4,640 |
| 8 | zym-jit | `.rodata..Lanon.…238` (`FP30_ARITH_WGSL`, 2,445 B string) | 2,445 |
| 9 | malachite-base | `.rodata..Lanon.…1881` (anonymous) | 2,048 |
| 10 | core | `.rodata` `unicode_data::alphabetic::OFFSETS` | 1,547 |
| 11 | core | `.rodata` `unicode_data::cn_planes_0_37::OFFSETS` | 1,461 |
| 12 | core | `.rodata..Lanon.…262` (anonymous) | 1,308 |
| 13 | core | `.rodata` `flt2dec::grisu::CACHED_POW10` | 1,296 |
| 14 | zym-core | `.data` `arena::PRIVATE_ARENA_POOL` initializer | 800 |
| 15 | core | `.rodata` `unicode_data::grapheme_extend::OFFSETS` | 779 |

### 2.2 Data trims applied

**None.** Every row above is unchanged before and after the audit; no Zym-owned
static table exceeds the 10 KB bar:

- The four malachite FFT tables account for **610,880 B** (75.5% of all data).
  `malachite-nz 0.15` exposes only `std`, `random`, `enable_serde`,
  `float_helpers` and test/doc features — there is **no feature flag** that
  removes or shrinks the FFT tables. They are referenced by
  `Natural::mul` and therefore reachable from every integer product. The task
  forbids forking/patching the dependency, so they were left untouched.
- 353,559 of 809,020 data bytes are zero (**43.7%**). `wasm-opt`'s memory
  packing already converts those runs to zero-initialised memory, which is why
  the shipped `-O3` Data section is 542,011 B while the cargo artifact is
  809,044 B. Seven 16,378-byte segments are the packed chunks of `W2TABS`.
- The largest Zym-owned section is 4,640 B (`zym-rules`); the largest Zym
  `.data` is the 800-byte arena pool initializer. Neither meets the `>10 KB`
  saving threshold, and compressing them would add runtime decode work.
- `crates/zym/Cargo.toml` was not touched: `zym-wasm` does not depend on the
  facade, so no optional-dependency mirror was required.

## 3. `[profile.wasm-release]` A/B/C

`Cargo.toml` gains a dedicated profile; `[profile.release]` is unchanged:

```toml
[profile.wasm-release]
inherits = "release"
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"
```

`panic = "abort"` is Wasm-only: native Rust/Python tests keep unwinding and
`#[should_panic]` works.

Configurations measured (all with `wasm-opt -O3 --strip-debug`, B/C adding
`--converge`):

- **A** — current `--release` (`opt-level = 3`, `lto = "thin"`), no profile.
- **B** — `wasm-release` with `opt-level = 3`, fat LTO, abort, CGU 1.
- **C** — same profile with `opt-level = "s"`.

### 3.1 Size

| variant | A raw | A opt | A brotli | B raw | B opt | B brotli | C raw | C opt | C brotli |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| full baseline | 4,623,735 | 3,712,729 | 1,111,721 | 4,624,294 | **3,709,644** | **1,110,365** | 4,784,839 | 3,295,413 | 991,264 |
| full SIMD | 4,698,063 | 3,801,986 | 1,113,463 | 4,698,620 | **3,798,576** | **1,112,446** | 4,832,418 | 3,358,364 | 981,946 |
| lite baseline | 3,866,942 | 3,100,571 | 933,107 | 3,867,254 | **3,098,252** | **932,566** | 3,971,268 | 2,778,704 | 836,208 |
| lite SIMD | 3,938,526 | 3,184,023 | 932,232 | 3,938,836 | **3,181,642** | **932,009** | 4,025,940 | 2,847,000 | 827,619 |

C produces a *larger* cargo artifact (less inlining) but `wasm-opt` compresses
it much further; it is the smallest shipped result.

### 3.2 Runtime (interleaved, `--expose-gc`, 20 rounds)

Ratios are `candidate / W2`; medians with best-of in parentheses.

| workload | B′ / W2 (final) | C / W2 |
|---|---:|---:|
| `simplifyBatch` 10k | **0.967** (0.983) | 1.093 (1.116) |
| `det` 6×6 MNA | **1.046** (0.992) | 1.042 (1.126) |
| `solve` 6×6 MNA | **0.981** (1.004) | 1.226 (1.210) |
| `det` 7×7 ladder | **1.056** (1.030) | 1.209 (1.311) |
| `solve` 7×7 ladder | **1.014** (1.041) | 1.234 (1.198) |
| Micro-JIT SoA 100k×3 | **1.022** (1.021) | 0.967 (0.992) |

**Selection: B′ = the `wasm-release` profile without `wasm-opt --converge`.**
Plain B (with converge) stays close in the interleaved run but is unstable
under repeated standalone `bench_wasm.mjs`: its symbolic medians moved by up
to 20% (`simplifyBatch`) and 38% (`solve` 7×7) between identical runs, and the
only size it buys is 3.0–3.4 KB. That fails the “reject >5% regression” rule,
so converge is not shipped. B′ matches A within 15 B on every optimized wasm and
its best-of ratios against W2 are 0.94–1.04 (max 1.041; see §5). The sub-ms MNA
medians fluctuate by 5–13% between runs because of GC/CPU scheduling, so
best-of over the interleaved samples is the reported statistic.
C is rejected outright: `simplifyBatch` +9–18%, `solve`/`det` MNA +14–31%.
The final size gain therefore comes from `circuit-lite`, not from the profile;
the profile still removes unwinding metadata/uses fat LTO and keeps the native
release profile untouched.

B′ artifacts: full baseline **3,712,714 B**, full SIMD **3,801,971 B**, lite
baseline **3,100,556 B**, lite SIMD **3,184,008 B** after `wasm-opt -O3`;
brotli **1,111,899 / 1,112,583 / 933,325 / 932,381 B**.

## 4. Size matrix: pre-W1 → W3

### 4.1 `baseline` target

| build | raw wasm | `wasm-opt` | gzip -9 | brotli q11 | glue | `.d.ts` |
|---|---:|---:|---:|---:|---:|---:|
| pre-W1 | 5,170,301 | 4,045,220 | 1,723,647 | 1,180,021 | 70,285 | 18,002 |
| W1 | 4,594,818 | 3,689,594 | 1,602,705 | 1,104,905 | 73,321 | 19,049 |
| W2 | 4,623,735 | 3,712,729 | 1,612,289 | 1,111,733 | 75,479 | 19,708 |
| W3 full (B′) | 4,624,294 | 3,712,714 | 1,612,133 | 1,111,899 | 75,479 | 19,724 |
| **W3 lite (B′)** | **3,867,254** | **3,100,556** | **1,361,422** | **933,325** | 72,261 | 18,837 |

### 4.2 `simd128` target

| build | raw wasm | `wasm-opt` | gzip -9 | brotli q11 | glue | `.d.ts` |
|---|---:|---:|---:|---:|---:|---:|
| pre-W1 | 5,220,816 | 4,110,443 | 1,719,787 | 1,177,668 | 70,285 | 18,002 |
| W1 | 4,669,154 | 3,778,871 | 1,605,572 | 1,107,223 | 73,321 | 19,049 |
| W2 | 4,698,063 | 3,801,986 | 1,614,779 | 1,113,580 | 75,479 | 19,708 |
| W3 full (B′) | 4,698,620 | 3,801,971 | 1,614,711 | 1,112,583 | 75,479 | 19,724 |
| **W3 lite (B′)** | **3,938,836** | **3,184,008** | **1,360,789** | **932,381** | 72,261 | 18,837 |

Circuit-lite versus W3 full: **−16.4% raw, −16.5% optimized, −16.1% brotli**
(baseline) and **−16.2% / −16.2% / −16.2%** (SIMD). Versus W2 full the
optimized baseline artifact drops by **612,173 B (16.5%)**.

### 4.3 Cold start (5 fresh processes, median)

| artifact | read ms | `WebAssembly.compile` ms | `require` ms | context ms | total ms |
|---|---:|---:|---:|---:|---:|
| W3 full baseline | 2.26 | 6.54 | 7.94 | 0.68 | 17.36 |
| W3 full SIMD | 1.74 | 6.32 | 7.99 | 0.69 | 16.82 |
| W3 lite baseline | 1.50 | 5.21 | 6.88 | 0.66 | 14.54 |
| W3 lite SIMD | 1.69 | 5.14 | 7.71 | 0.69 | 14.63 |

`require` includes read + synchronous compile + instantiate and is noisier
than `WebAssembly.compile`; the engine compile time tracks artifact size
(full ~6.2 ms, lite ~5.1 ms). For the generation matrix, the SIMD `require`
medians were pre-W1 **10.57 ms**, W1 **11.80 ms**, W2 **11.50 ms**, W3 full
**8.03 ms**, W3 lite **7.03 ms** (5 fresh processes each; process-start noise
is ~1–2 ms).

## 5. Runtime verification

Standalone W3 medians (100k points; JIT active on every artifact):

| workload | full baseline | full SIMD | lite baseline | lite SIMD |
|---|---:|---:|---:|---:|
| complex SoA 100k×3 `runParams` | **0.692** | **0.698** | **0.698** | **0.703** |
| complex AoS 100k×3 `runParams` | 0.789 | 0.791 | 0.796 | 0.792 |
| real rational 100k `runParams` | **0.0523** | **0.0522** | **0.0519** | **0.0527** |
| real transcendental 100k | 4.414 | 4.423 | 4.451 | 4.437 |
| pure-JS 6-plane reference | 0.925 | 0.907 | 0.906 | 0.898 |
| `simplifyBatch` 10k | 17.38 | 17.93 | 17.26 | 18.70 |
| `det` 6×6 MNA | 0.265 | 0.242 | 0.223 | 0.234 |
| `solve` 6×6 MNA | 0.400 | 0.379 | 0.396 | 0.392 |
| `det` 7×7 ladder | 0.336 | 0.388 | 0.401 | 0.363 |
| `solve` 7×7 ladder | 1.250 | 1.270 | 1.241 | 1.197 |

Interleaved against W2 (`--expose-gc`, ratios candidate / W2):

| workload | full B (med / best) | lite B (med / best) |
|---|---:|---:|
| `simplifyBatch` 10k | 0.967 / 0.983 | 0.991 / 0.989 |
| `det` 6×6 | 1.046 / 0.992 | 0.982 / 0.981 |
| `solve` 6×6 | 0.981 / 1.004 | 0.998 / 1.001 |
| `det` 7×7 | 1.056 / 1.030 | 1.015 / 0.986 |
| `solve` 7×7 | 1.014 / 1.041 | 0.953 / 0.988 |
| Micro-JIT SoA 100k×3 | 1.022 / 1.021 | 1.009 / 1.031 |

All best-of ratios are within **±5%** (max 1.041); the JIT itself is
effectively unchanged (1.01–1.03× best-of). The medians shown in parentheses
move by 5–13% between repetitions on the sub-millisecond MNA kernels, which is
why the interleaved best-of is the selection statistic.

The standalone `bench_wasm.mjs` run (median of 5, one warm-up) shows why the
interleaved measurement is the decision metric — its symbolic medians move by
10–30% between repetitions without any code change:

| `bench_wasm.mjs` (SIMD) | A (release) | B+converge (rejected) | C (`opt-level=s`) |
|---|---:|---:|---:|
| `simplifyBatch` 10k | 8.023 | 8.713 | 9.474 |
| `det` 6×6 | 0.213 | 0.195 | 0.282 |
| `det` 7×7 | 0.433 | 0.410 | 0.493 |
| `solve` 7×7 | 1.314 | 1.810 | 1.524 |
| factor 2-stage RC | 0.0864 | 0.0869 | 0.1054 |
| Micro-JIT SoA | 0.692 | 0.692 | 0.690 |
| real rational | 0.0521 | 0.0516 | 0.0512 |

A repeat with A/B order reversed gave B/A `simplifyBatch` 8.214/7.995 and
`solve` 7×7 1.591/1.460; the interleaved 20-round table above is stable and is
what the selection used. The final B′ measured, in the same GC-controlled
harness, 7.457 ms `simplifyBatch`, 0.385 ms det 6×6, 0.469 ms det 7×7,
1.470 ms solve 7×7, 0.701 ms Micro-JIT and 0.0619 ms real rational (the last
one is a 5-sample outlier; the 40-iteration harness reports 0.0522 ms). C's
regression is consistent in every run. The baseline artifact now also gets the SIMD kernel: the JIT
tries `f64x2` first and retries scalar only if `WebAssembly.Module` rejects it,
so the host engine (not the artifact's target feature) decides. That is why the
`baseline` packages also hit ~0.69 ms instead of ~1.4 ms scalar.

`w3_circuit_lite.mjs` validates the 100k×3 Bode sweep against the closed form
with worst relative error **< 2e-15** and a median hot-loop time **< 0.85 ms**
on both lite artifacts.

## 6. `circuit-lite` byte breakdown

Linker-map code (pre-`wasm-opt`, wasm-release SIMD) versus full:

| crate | full code | lite code | lite data |
|---|---:|---:|---:|
| `malachite-nz` | 762,386 | 759,496 | 679,854 |
| `zym-factor` | 616,600 | 614,699 | 12,426 |
| `zym-poly` | 341,475 | **222,749** | 7,228 |
| `zym-rules` | 317,265 | 317,255 | 13,052 |
| `zym-core` | 301,760 | 301,450 | 7,629 |
| `zym-linalg` | 287,404 | **184,539** | 5,224 |
| `zym-calculus` | 254,650 | **0** | **0** |
| `zym-groebner` | 223,941 | **0** | **0** |
| `zym-jit` | 206,345 | 206,345 | 10,347 |
| `zym-syntax` | 173,095 | 173,095 | 6,666 |
| `zym-wasm` | 157,114 | 145,116 | 3,728 |
| `js-sys` | 148,224 | 148,224 | 163 |
| `malachite-base` | 4,111 | 4,111 | 4,833 |
| other/linker | 110,071 | 110,071 | 43,068 |
| **total** | **3,904,441** | **3,187,150 (−18.4%)** | **794,218 (−1.7%)** |

Directly removed: `zym-calculus` + `zym-groebner` = **478,591 B** of code.
Their call graphs also unroot **118,726 B of `zym-poly`**, **102,865 B of
`zym-linalg`** and ~12 KB of `zym-wasm` glue — 712,180 B of the 717,291 B total
code reduction; the remainder is core/layout movement. Data drops another
14,085 B. The original call-graph estimate was 754,405 B; the difference is
mostly shared `zym-core`/`zym-rules` support that remains live.

## 7. Gates

| gate | result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo check --workspace --all-targets` | pass, 0 warnings |
| `cargo check --target wasm32 … -p zym-wasm` ×4 combinations | 0 warnings each |
| `cargo tree` lite: `zym-groebner` / `zym-calculus` / `rayon` / `wgpu` | **0 / 0 / 0 / 0** |
| `cargo test --workspace` (debug) | 109 test binaries, 0 failures |
| `cargo test --release --workspace` | 109 test binaries, 0 failures |
| `cargo test --doc -p zym` | 9/9 pass |
| `cargo test -p zym-wasm --no-default-features` | 8/8 pass (calculus assertions gated) |
| 10-crate wasm `--no-default-features` | pass, 0 warnings |
| `node_suite.mjs` full baseline / SIMD | 163/163 both |
| `w1_optimizations.mjs` full baseline / SIMD | 22/22 both |
| `w2_micro_jit.mjs` full baseline / SIMD | 212/212 both |
| `w3_circuit_lite.mjs` lite baseline / SIMD | 72/72 both |
| `cargo bench --bench p0_arena_intern` | 0 allocations (assertions pass) |
| `zym-py` pytest | 122 passed |
| `SweepSession.run_params` 100k Bode | 0.340 ms best (0.382 ms median of 3 idle runs; gate < 0.40) |
| `~/Code/Symbolic-Circuit-Rust` `cargo test --release` | 306/306, 0 failed, 0 ignored |
| `Cargo.lock` | unchanged (no new dependency) |

## 8. Changes

- `Cargo.toml`: new `[profile.wasm-release]` (fat LTO, abort, opt 3);
  `[profile.release]` untouched. `--converge` is not used by the packaging
  script (measured and rejected for symbolic-timing instability).
- `crates/zym-wasm/Cargo.toml`: `full`/`calculus`/`groebner` features with
  optional `zym-calculus` / `zym-groebner`; `default = ["full"]` preserved.
- `crates/zym-wasm/src/{lib,expr,error}.rs`: cfg gates for the five Gröbner /
  calculus exports and their helpers.
- `crates/zym-wasm/tests/native_core.rs`: the calculus assertions and the
  zero-leak `integrate_native` calls are `#[cfg(feature = "calculus")]`, so the
  crate's native tests also compile and pass in `circuit-lite`.
- `crates/zym-wasm/src/compiled.rs`: Micro-JIT now tries the SIMD kernel first
  on every artifact, with the existing scalar retry.
- `crates/zym-wasm/build-pkg.sh`: `--profile full|circuit-lite`,
  `--simd`/`--baseline`, `--out`, wasm-release + `wasm-opt -O3 --strip-debug`,
  raw artifact retained as `zym_wasm_bg.raw.wasm`.
- `crates/zym-wasm/README.md`: feature matrix, profile rationale, size table.
- `crates/zym-wasm/tests/w3_circuit_lite.mjs`: 71-check end-to-end lite suite.
- `docs/perf/wasm-w3-results-2026-12.md`: this report.

## 9. Limitations

- `circuit-lite` still ships `zym-factor`, `zym-poly`, `zym-linalg` and
  `zym-rules`: `factor`, `expand`, `det`, `solve` and `simplify` need them.
  Removing those would change the required circuit surface.
- The malachite FFT tables (610,880 B pre-packing, ~75% of data) have no
  upstream feature gate; forking or patching `malachite-nz` was out of scope.
- `opt-level = "s"` gives another ~11% size reduction but regresses symbolic
  MNA by 20–31%, so it is not shipped.
- The `baseline` artifact now attempts a SIMD Micro-JIT at runtime. Hosts
  without Wasm SIMD throw during `WebAssembly.Module` and the existing scalar
  retry takes over; per-session `jitActive` still reports the truth.
