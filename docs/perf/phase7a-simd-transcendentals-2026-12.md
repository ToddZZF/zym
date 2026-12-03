# Phase 7A — Pure-Rust branchless SIMD transcendental kernels (`crates/zym-jit`)

**Date:** 2026-12-03
**Host:** AMD Ryzen 7 8845H (16 hardware threads), WSL2 Linux 6.18, Rust 1.100.0
**Kernel selected:** `avx2-fma-8lane`
**Build:** `cargo bench --bench p7a_simd_math` (release / bench profile, thin LTO,
`codegen-units = 1`); baseline is the same benchmark binary built from `HEAD`
(`5d5c829`) in a separate worktree.

Phase 7A replaces every lane-wise scalar `f64`/libm fallback for `Sin`, `Cos`,
`Tan`, `Cot`, `Sec`, `Csc`, `Exp`, `Log`, `Sinh`, `Cosh`, `Tanh`, `Asin`,
`Atan`, `Powf` and `LogSumExp2` with branchless SIMD kernels, and vectorizes
complex `Exp`/`Sin`/`Cos`. The kernels live in the new
`crates/zym-jit/src/simd_math.rs` module:

* `wide4` — portable `wide::f64x4` (lowered to SSE2/NEON by `wide`);
* `avx2` — `__m256d` + FMA, called with the two 4-lane halves of the 8-lane SoA
  group.

The module is gated `#[cfg(not(target_arch = "wasm32"))]`: the Wasm build keeps
the previous scalar fallbacks, so `circuit-lite` does not grow.

---

## 1. Accuracy audit

`crates/zym-jit/tests/simd_transcendentals.rs` drives both implementations
over **100,000 deterministic points per function** (dense mixed ranges:
micro/normal/large/negative/near-zero, arguments near every reduction
boundary, plus all IEEE-754 edge cases mixed into 4- and 8-lane vectors so
partial cold fallbacks are exercised). The reference is the platform
`f64`/libm. Exact measured maximum (ULP, worst point over the sweep):

| kernel | wide4 | AVX2 | asserted bound |
|---|---:|---:|---:|
| `vexp` | 1 | 1 | 2 |
| `vexpm1` | 2 | 2 | 3 |
| `vlog` | 1 | 1 | 2 |
| `vlog1p` | 2 | 2 | 3 |
| `vsin` | 2 | 2 | 3 |
| `vcos` | 2 | 2 | 3 |
| `vtan` (away from poles) | 3 | 3 | 6 |
| `vcot` (away from poles) | 4 | 4 | 6 |
| `vsec` | 2 | 2 | 6 |
| `vcsc` | 2 | 2 | 6 |
| `vatan` | 2 | 2 | 3 |
| `vasin` | 3 | 3 | 3 |
| `vsinh` | 3 | 3 | 4 |
| `vcosh` | 1 | 2 | 4 |
| `vtanh` | 3 | 3 | 4 |
| `vpowf` | 5 | 5 | 8 |
| `vlogsumexp2` | 2 | 2 | 3 |

Notes:

* **`sin`/`cos` accuracy is driven by the reduction tail.** The four-piece
  Cody–Waite reduction (`pi/2 = P1 + P2 + P3 + P4`, each product exact for
  `|q| <= 2^21`) keeps the reduced argument as an unevaluated `hi + lo` sum and
  feeds `lo * cos(r)` / `-lo * sin(r)` back into the polynomial result. This is
  what keeps `cos(pi/2)` and `sin(pi)` at 2 ULP instead of the 7 ULP a plain
  three-part reduction gives.
* **`LogSumExp2` cancellation is routed to the exact scalar path.**
  `hi + log1p(exp(lo - hi))` only loses relative accuracy when `hi < 0` and
  the correction nearly offsets it; those lanes take the exact
  `logsumexp2_f64` cold fallback, so the vector result matches the scalar
  reference there. Every `hi >= 0` lane is a sum of two non-negative terms and
  keeps the few-ULP vector accuracy. The audit measures the error in units of
  `ulp(max(|a|, |b|, |result|))` (the natural scale of the sum) and asserts
  `<= 3`; measured max is **2 ULP** for both kernels. The cold fallback is not
  on the benchmark-critical path: every `LogSumExp2` use in the waveform,
  diode and `LogSumExp2` micro-benchmarks has `hi = max(a,b) >= 0`.
* **`vpowf` fast window.** `b*log(a)` is evaluated with a compensated
  `log_comp_dd` (double-double `2u + 2u*t` and `k*ln2` re-combination). A
  degree-8 minimax log polynomial keeps the residual within the 8-ULP budget
  for `|b| <= 20`; wider exponents take the exact scalar `f64::powf` fallback.
  `|b| <= 20` covers every benchmark workload; correctness is unchanged
  outside it.
* **Complex `Log` is intentionally left on the scalar `clog` path.** The task
  made its vectorization conditional on a clean `vatan2` parity result; the
  remaining complex transcendentals (`Exp`, `Sin`, `Cos`) are vectorized, and
  the end-to-end complex parity test covers `log(z)` through the scalar
  fallback.
* **Edge semantics** match the scalar evaluator exactly through lane-wise cold
  fallbacks: `exp(±inf)`, `exp(NaN)`, subnormal `exp`, `log(<=0)`, `log(NaN)`,
  huge-argument `sin_cos` (`1e7`, `1e15`), `asin(|x|>1)`, `powf(a<=0)`,
  `powf(0,0)`, `LogSumExp2(±inf, NaN)`, and signed zero
  (`sin(-0) = -0`, `cot(-0) = -inf`).

---

## 2. Before/after throughput (AVX2 + FMA, 8-lane real / complex SoA)

All numbers are `ns/point`, release build, deterministic inputs. Each row is
the best of two full benchmark runs to reduce host-scheduler noise; `1t` is
`eval_batch_8lane` on the calling thread, `16t` is `eval_batch` on the
16-thread persistent pool.

### 2.1 Micro ops, 1 thread

| op | 100k before | 100k after | speedup | 1M before | 1M after | speedup |
|---|---:|---:|---:|---:|---:|---:|
| `exp` | 3.742 | 1.573 | **2.38x** | 3.919 | 1.636 | **2.39x** |
| `log` | 2.995 | 2.124 | **1.41x** | 3.145 | 2.153 | **1.46x** |
| `sin` | 6.617 | 2.328 | **2.84x** | 6.623 | 2.353 | **2.82x** |
| `cos` | 6.746 | 2.202 | **3.06x** | 6.785 | 2.161 | **3.14x** |
| `atan` | 6.674 | 1.500 | **4.45x** | 6.801 | 1.461 | **4.65x** |
| `tanh` | 7.454 | 3.087 | **2.41x** | 7.306 | 3.145 | **2.32x** |
| `powf` | 7.666 | 6.319 | **1.21x** | 7.666 | 6.288 | **1.22x** |
| `LogSumExp2` | 11.577 | 7.727 | **1.50x** | 11.231 | 8.299 | **1.35x** |

`powf` is deliberately conservative: it pays for the double-double exponent and
scalarizes `|b| > 20`, while libm's `pow` is already a highly tuned scalar
routine. It is the only micro op without a large win.

### 2.2 Micro ops, 16 threads

| op | 100k before | 100k after | speedup | 1M before | 1M after | speedup |
|---|---:|---:|---:|---:|---:|---:|
| `exp` | 1.192 | 0.768 | **1.55x** | 0.525 | 0.331 | **1.58x** |
| `log` | 1.238 | 0.802 | **1.54x** | 0.540 | 0.345 | **1.57x** |
| `sin` | 1.231 | 1.118 | **1.10x** | 0.657 | 0.382 | **1.72x** |
| `cos` | 1.188 | 1.093 | **1.09x** | 0.625 | 0.501 | **1.25x** |
| `atan` | 1.377 | 0.903 | **1.52x** | 0.725 | 0.566 | **1.28x** |
| `tanh` | 1.525 | 1.163 | **1.31x** | 0.937 | 0.556 | **1.69x** |
| `powf` | 1.615 | 1.400 | **1.15x** | 1.079 | 0.737 | **1.46x** |
| `LogSumExp2` | 1.925 | 1.588 | **1.21x** | 1.354 | 1.058 | **1.28x** |

### 2.3 Waveforms and networks

| workload | kernel | 100k before | 100k after | speedup | 1M before | 1M after | speedup |
|---|---|---:|---:|---:|---:|---:|---:|
| damped waveform `exp(-a t)(cos(w t)+0.3 sin(w t))` | 1t | 18.582 | 6.509 | **2.85x** | 19.059 | 6.529 | **2.92x** |
| damped waveform | 16t | 2.574 | 1.420 | **1.81x** | 2.217 | 0.934 | **2.37x** |
| diode + 4-arg `LogSumExp2` | 1t | 23.793 | 18.040 | **1.32x** | 23.931 | 18.371 | **1.30x** |
| diode + 4-arg `LogSumExp2` | 16t | 3.476 | 2.717 | **1.28x** | 3.101 | 2.435 | **1.27x** |
| complex transmission line `exp(-s tau)/(1+sRC)` | 1t | 2.037 | 1.266 | **1.61x** | 1.784 | 0.862 | **2.07x** |
| complex transmission line | 16t | 3.134 | 1.405 | **2.23x** | 2.053 | 1.079 | **1.90x** |

The mixed p4 medium DAG (trig + exp/log + atan + tanh, 40 instructions) drops
from **47.8 → 19.7 ns/point** single-threaded (**2.43x**) and
**5.23 → 3.18 ns/point** at 16 threads (**1.64x**); the rational 50-stage RC
ladder Bode sweep is unchanged within noise (**2.34 → 2.32 ms** for 100k
points). The `crates/zym/examples/circuit_bode` 100k-point, 3-output rational
Bode `Session::run_params` sweep (the `~0.22 ms` gate) measures
**0.197 ms min / 0.234 ms median** before (`HEAD`, n=10) and
**0.188 ms min / 0.244 ms median** after (n=10; the single-shot example is
noisy on this host) — no regression, and the best run is slightly faster.

### 2.4 Portable `wide::f64x4` fallback

Measured on this host the portable kernel is slower than libm for most ops
(`exp` 4.65 → 8.77 ns/pt, `sin` 7.19 → 10.99 ns/pt) because this build
advertises neither `avx` nor `fma`, so `wide::f64x4::mul_add` is a plain
mul+add and the exact reduction products use Dekker splitting. The kernel is
still the required correctness path for non-AVX2 x86-64 and ARM64; on
`aarch64` `wide::f64x4` lowers to NEON `f64x2` pairs with hardware `fma`, so
this measurement is the pessimistic x86 baseline-codegen case, not the ARM
result. The error bounds in §1 hold on both paths.

---

## 3. Python `SweepSession.run_params` (zero API changes)

Rebuilt `crates/zym-py` wheel, pytest: **132 passed**. Timings are the best of
7–15 `run_params` calls on a 100k / 1M point session.

| sweep | threads | 100k before | 100k after | speedup | 1M before | 1M after | speedup |
|---|---:|---:|---:|---:|---:|---:|---:|
| damped waveform | 1t | 18.687 | 6.818 | **2.74x** | 18.982 | 6.892 | **2.75x** |
| damped waveform | 16t | 2.624 | 1.189 | **2.21x** | 2.171 | 0.839 | **2.59x** |
| complex transmission line | 1t | 16.903 | 8.593 | **1.97x** | 17.575 | 8.951 | **1.96x** |
| complex transmission line | 16t | 2.513 | 1.265 | **1.99x** | 2.019 | 1.073 | **1.88x** |

Existing rational RLC Bode sweep (`SweepSession.run_params`, 100k, 16t):
**0.3325 → 0.3237 ms**, still **< 0.40 ms** — no regression.

---

## 4. Wasm size / speed guard

`simd_math` is native-only; the four `wasm32` artifacts were rebuilt and
checked:

| artifact | raw wasm | wasm-opt | Brotli q11 |
|---|---:|---:|---:|
| `circuit-lite` baseline | 3,968,166 | 3,182,919 | 956,474 B = **934.1 KiB** |
| `circuit-lite` +simd128 | 4,039,321 | 3,266,155 | 954,870 B = **932.5 KiB** |

The pre-7A `circuit-lite` baseline rebuilt from `HEAD` in a worktree has the
same raw/optimized size (3,182,919 B) and Brotli 955,865 B (933.5 KiB); the
+0.6 KiB Brotli delta is build-codegen noise and is far inside the 8 KiB
allowance and the **<= 940 KiB** budget.

Micro-JIT complex-SoA 100k-point `run_params`:

| package | before | after |
|---|---:|---:|
| `circuit-lite` baseline | 0.664 ms | **0.665 ms** |
| `circuit-lite` +simd128 | — | **0.664 ms** |

Both are **< 0.75 ms** (16-thread; median of 60 calls).

Node suites (all pass): `node_suite` **163/163** on full baseline and full
simd128; `w1_optimizations` **22/22**; `w2_micro_jit` **212/212** on full and
both `circuit-lite` packages; `w3_circuit_lite` **72/72** on both
`circuit-lite` packages; `e1_wasm_api` **24/24** on both `circuit-lite`
packages.

> One portability fix was needed in `crates/zym-wasm/tests/node_suite.mjs`: a
> dynamic `import()` of an absolute filesystem path is rejected by Node when
> the script runs under the Windows Node binary on WSL. It now uses
> `pathToFileURL(...).href` (works on Linux and Windows).

---

## 5. Workspace and downstream gates

| gate | status |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo check --workspace --all-targets` | **0 warnings** |
| `cargo test --workspace` (debug) | pass |
| `cargo test --release --workspace` | pass |
| `cargo test --doc -p zym` | **9/9 pass** |
| 10-crate `wasm32-unknown-unknown --no-default-features` | pass, 0 warnings |
| `cargo tree -p zym --no-default-features` on wasm32 | `wgpu == 0`, `rayon == 0` |
| `Cargo.lock` | unchanged (no new dependency) |
| `size_of::<Node8>() == 8`, `ExtNode == 16`, `Instr8 == 8` | pass (existing static/unit asserts) |
| `cargo bench --bench p0_arena_intern` | 3 zero-allocation cache-hit groups assert `alloc == 0` |
| `cargo run --release -p zym --example circuit_bode` | 100k sweeps **0.188–0.244 ms** (before: 0.197–0.234 ms) — no regression |
| `zym-py` pytest | **132 passed** |
| `~/Code/Symbolic-Circuit-Rust cargo test --release` | **306 passed, 0 failed, 0 ignored** |

### Test-suite change

`crates/zym-jit/tests/parity_batch3.rs` previously required scalar, `wide4`
and AVX2 to be **bit-for-bit identical**, which was only possible while
transcendentals were scalar libm calls. It now keeps exact NaN/infinity/signed-
zero category agreement and exact bit equality for arithmetic, and allows
`1e-12` relative agreement on transcendental lanes (the 200-DAG corpus still
covers `Hypot2`, `LogSumExp2`, `FmaAcc`, `Recip`, `Powi`, `Parallel`, the
`cot(±0)` signed-zero case, and `Sinh/Cosh/Tanh`).

---

## 6. Files changed

```
crates/zym-jit/src/simd_math.rs            new, ~1.4k lines (wide4 + avx2 kernels)
crates/zym-jit/src/simd_eval.rs            real/complex SoA wiring, wasm-gated
crates/zym-jit/src/lib.rs                  pub mod simd_math (native-only)
crates/zym-jit/tests/simd_transcendentals.rs new ULP/edge/parity suite
crates/zym-jit/tests/parity_batch3.rs      transcendental parity tolerance
benches/p7a_simd_math.rs                   new before/after benchmark
Cargo.toml                                 bench registration
crates/zym-wasm/tests/node_suite.mjs       pathToFileURL portability fix
docs/perf/phase7a-simd-transcendentals-2026-12.md  this report
```

Reproduce:

```bash
cargo test -p zym-jit --test simd_transcendentals -- --nocapture
cargo bench --bench p7a_simd_math          # add RAYON_NUM_THREADS=16 for 16t
cargo test --workspace && cargo test --release --workspace
```
