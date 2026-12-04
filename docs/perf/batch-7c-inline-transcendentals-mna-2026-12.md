# Batch 7C — Native inline transcendentals & Tier 2 semi-symbolic MNA overhaul

Release build, 16-thread AMD Ryzen 7 8845H (8 cores / 16 SMT, AVX-512F/DQ/VL),
`cargo bench` custom harnesses (`harness = false`), best-of-N per workload.
Timings are `ns/point` for the JIT benches and wall-clock `ms` for the MNA
pipeline. "Before" is the clean `v0.2.0` tree (`9935d9d`), "After" is this
batch. No downstream repository was touched; `Cargo.lock` is byte-identical.

Two low-level ceilings were removed:

1. **`zym-jit`** now emits `exp`, `log`, `sin`, `cos` and `tanh` inline for both
   the AVX2+FMA and AVX-512 tiers (0 calls, 0 live-register spills on the fast
   path, 4 scratch registers), with a single 64-byte-aligned broadcast constant
   pool and out-of-line cold stubs for edge lanes.
2. **`zym-linalg`** replaced the serial per-coefficient BigInt CRT accumulator
   with a shared-modulus Garner chain evaluated in parallel coefficient blocks,
   gated by a stabilization probe, plus parallel inverse-NTT, a constant-
   numerator/one-prime cancellation fast path, and a `ZYM_STAGE_TRACE=1`
   stage breakdown. The 200-stage rational ladder went from **1.63 s to
   ~0.11 s**.

---

## 1. Stage breakdown first (`ZYM_STAGE_TRACE=1`)

The mandated trace was added to `mna_solver.rs` *before* any pipeline change and
reports `(1) poly eval/ntt`, `(2) mod_lu`, `(3) inv_ntt`, `(4) crt`,
`(5) certificate`, `(6) cancel` per successful solve, plus the attempt count.

### 1.1 Before (pre-7C, 16 threads)

| ladder | b | primes | total | eval/ntt | mod_lu | inv_ntt | **crt** | cert | cancel |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 50-stage | 64 | 8 | 28.9 ms | 0.05 | 4.66 | 0.73 | **21.34** | 2.13 | 0.10 |
| 100-stage | 128 | 16 | 197.1 ms | 0.40 | 15.27 | 6.00 | **164.23** | 11.23 | 0.22 |
| 200-stage | 256 | 32 | 1675.6 ms | 7.57 | 55.27 | 45.17 | **1471.7** | 95.9 | 0.37 |

**91 % of the 200-stage cost was the CRT loop**, and it was serial: 1 thread and
16 threads both took ~1.6 s (typical Amdahl wall). Each of the
`(n+1)*b = 51 712` coefficients ran its own `CrtAccumulator::add` with a big-int
modulus clone, a big `%` by a 30-bit prime and an extended-GCD inverse per
prime. `eval_ntt + inv_ntt` was 3.2 % of the total, so the NTT fast path
(requirement §2.4) was *not* triggered by the trace; the inverse NTT was still
parallelized because it becomes the third-largest stage afterwards.

### 1.2 After (16 threads)

| ladder | b | primes | attempts | total | eval/ntt | mod_lu | inv_ntt | crt | cert | cancel |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 50-stage | 64 | 8 | 1 | 7.3 ms | 0.07 | 3.7 | 0.6 | **0.7** | 2.5 | 0.06 |
| 100-stage | 128 | 16 | 1 | 26.9 ms | 0.45 | 12.5 | 4.0 | **2.1** | 7.6 | 0.15 |
| 200-stage | 256 | 31 | 1 | 108.5 ms | 2–5 | 36–41 | 10–11 | **12–16** | 28–37 | 0.3 |

The CRT stage drops by **92–99 %** (1471.7 → ~14 ms). What remains is split
fairly evenly between the certificate (one exact `Y*N == D*J` pass, ~30 ms),
the lockstep modular LU (~38 ms, Batch C4's 16-lane kernel), the inverse NTT
(~11 ms) and the CRT (~14 ms).

### 1.3 End-to-end Tier 2 (`cargo bench --bench simd_sparse_ac`, rational `R=3/2, C=2/5`)

| stages | before 1t | after 1t | before 16t | after 16t | 16t speedup |
|---|---:|---:|---:|---:|---:|
| 50 | 23.4 ms | **5.0 ms** | 27.6 ms | **7.3 ms** | 3.8× |
| 100 | 190.6 ms | **28.7 ms** | 199.8 ms | **26.9 ms** | 7.4× |
| 200 | 1566.5 ms | **213.5 ms** | 1628.3 ms | **108.5 ms** | **15.0×** |

`plan.solve()` also re-stamps the netlist into an `MnaSystem` on every call
(`stamp_spoly`, in `zym-circuit`); that ~10 ms is outside the traced pipeline
and is included in the wall-clock numbers above.

---

## 2. Native inline transcendentals (`crates/zym-jit`)

### 2.1 Design

* **Constant pool** (`jit_math.rs`): one `#[repr(C, align(64))]` static of the
  exact Phase 7A `simd_math` constants. Each 64-byte slot holds the value
  **replicated across all eight `f64` lanes**, so a plain `m256`/`m512` memory
  operand of any arithmetic instruction is already the broadcast. This matters:
  without the replication a VEX/EVEX FMA memory operand is a *full vector* load
  (verified on hardware), which silently shifts the coefficient per lane.
  The pointer travels in `JitCallArgs.math_consts` and is loaded once into
  `rbx` (callee-saved, saved in the reserved frame slot 32) — no extra GPR per
  call and no constant rematerialization per instruction.
* **Fast paths** use only the four scratch registers (`zmm0..3` / `ymm0..3`):
  * `exp`: `|x| <= 708` guard (`vandpd` + `vcmppd`), `q = round(x·log₂e)`,
    `r = fma(-q, ln2_hi, x)`, `fma(-q, ln2_lo, r)`, degree-14 Phase 7A
    polynomial with `vfmadd213pd`, `2^q` from the IEEE exponent field.
  * `log`: `x >= MIN_POSITIVE && x < inf` guard; exponent/mantissa split,
    `m > sqrt2` fold, `u = (m-1)/(m+1)` with an FMA residual correction,
    degree-8 minimax series, `k·ln2` hi/lo split.
  * `sin`/`cos`: `|x| <= 2^20` guard; four-piece Cody–Waite reduction, Phase 7A
    `SIN_C`/`COS_C` polynomials, branchless quadrant from the two's-complement
    bits 0/1 of `q` (sign masks via `vpsllq`; the bit-0 blend mask via a signed
    `vpcmpgtq` because `0x8000…` is `-0.0` and compares equal to zero), plus the
    exact signed-zero fix for `sin`.
  * `tanh`: no guard; saturates at `|x| >= 20`, keeps `tanh(x) == x` for tiny
    `x` through the degree-16 Phase 7A `expm1` series, and blends the
    `(e^{2|x|}-1)/(e^{2|x|}+1)` branch for larger arguments.
* **Cold stubs** live after the kernel epilogue (out of line): a guard hit saves
  exactly the live registers of that instruction (`save_mask` from the linear
  scan's live intervals — the Phase 7B audit confirmed no dead/unused register
  is ever spilled), calls the exact Phase 7A helper (two 4-lane calls on
  AVX-512) and jumps back with the result in `zmm0`. Edge semantics
  (`NaN`/`±inf`/`±0.0`/overflow/underflow/subnormal) are therefore bit-exact
  with `simd_math`/libm by construction.
* **`auto_profitable`** no longer counts the five inlined ops as helpers; the
  remaining out-of-line ops (`tan`, `atan`, `asin`, `powf`, `hypot2`,
  `logsumexp2`, `sinh`, `cosh`, …) cost ~16 native instructions each, so the
  gate is `helpers == 0 || helpers * 16 <= instrs`.

### 2.2 `cargo bench --bench native_jit` (1 thread)

| workload | points | interp | AVX2 | AVX-512 | vs interp (AVX2) | vs interp (AVX-512) |
|---|---:|---:|---:|---:|---:|---:|
| rc_ladder50 (complex) | 1M | 30.38 | 15.46 | 9.31 | 1.97× | 3.26× |
| rlc3_bode (complex) | 1M | 8.32 | 4.33 | 3.96 | 1.92× | 2.10× |
| poly12 (algebra) | 1M | 7.70 | 2.15 | 1.80 | 3.58× | 4.29× |
| jacobian20 | 1M | 19.12 | 12.11 | 10.70 | 1.58× | 1.79× |
| **medium40** | 1M | 17.26 | 14.29 | **12.27** | **1.21×** | **1.41×** |
| large1000 | 1M | 136.99 | 78.56 | 53.20 | 1.74× | 2.58× |
| network20 (complex) | 1M | 26.40 | 10.86 | 10.24 | 2.43× | 2.58× |
| **waveform** | 1M | 7.08 | 6.70 | **3.88** | **1.06×** | **1.83×** |
| txline (complex) | 1M | 14.99 | 6.36 | 6.09 | 2.36× | 2.46× |

`medium40` and `waveform` were the two 7B regressions (0.89×/0.94× at 1 thread,
0.88×/0.95× at 16 threads). Against the pre-7C native kernels:

| workload (AVX-512) | before | after | speedup |
|---|---:|---:|---:|
| `medium40` 1M | 21.07 ns/pt | **12.27** | **1.72×** |
| `waveform` 1M | 7.18 ns/pt | **3.88** | **1.85×** |
| raw kernel `medium40` (no dispatch) | 19.73 ns/pt | **13.41** | **1.47×** |

Pure-algebra (`poly12`, `large1000`) and every complex workload are unchanged
within run-to-run noise (≤ 3 %); the frame only grows by 256 B when a
programme actually contains an inlined transcendental, so algebra and complex
kernels keep their Phase 7B frames.

### 2.3 `cargo bench --bench native_jit` (16 threads)

| workload | points | interp | AVX2 | AVX-512 | vs interp (AVX2) | vs interp (AVX-512) |
|---|---:|---:|---:|---:|---:|---:|
| rc_ladder50 | 1M | 4.28 | 1.72 | 1.18 | 2.49× | 3.62× |
| medium40 | 1M | 2.35 | 2.05 | 1.97 | 1.15× | 1.19× |
| large1000 | 1M | 17.29 | 9.39 | 9.08 | 1.84× | 1.90× |
| network20 | 1M | 2.93 | 1.52 | 1.34 | 1.93× | 2.19× |
| waveform | 1M | 0.87 | 0.85 | **0.53** | 1.02× | **1.65×** |
| txline | 1M | 1.05 | 0.94 | 0.84 | 1.12× | 1.25× |

(Before/after for the two targets: `medium40` AVX-512 2.80 → 1.97 ns/pt,
`waveform` AVX-512 0.98 → 0.53 ns/pt.)

### 2.4 Compile latency (emit + mmap + mprotect, µs)

| ops | AVX2 before | AVX2 after | AVX-512 before | AVX-512 after |
|---:|---:|---:|---:|---:|
| 15 | 8.96 | 9.43 | 8.35 | 9.41 |
| 100 | 19.27 | 30.96 | 22.72 | 33.85 |
| 1,000 | 140.25 | 248.24 | 200.98 | 319.25 |

Inlining costs ~110–140 µs at 1,000 ops (each transcendental expands to
~25–60 instructions), still 3× under the 1 ms sub-millisecond budget.

---

## 3. Downstream C5 / C6 circuit impact

The automatic tier now promotes every diode (`exp`), BJT (`exp`) and smooth
MOSFET (`tanh` + `sqrt`) fused device programme (verified by the new
`auto_gate_promotes_inline_transcendental_dags` test), so the C5/C6 kernels run
the inline path with **0 heap allocations** (`dc_zero_alloc.rs`,
`transient_zero_alloc.rs` both still pass).

### 3.1 `nonlinear_dc` (1 thread)

| workload | before (best) | after (best) | speedup |
|---|---:|---:|---:|
| 200-node diode mesh, AVX-512 | 85.14 µs/corner | **68.34 µs/corner** | 1.25× |
| 200-node diode mesh, AVX2 | 93.24 µs/corner | **84.85 µs/corner** | 1.10× |
| 10-stage CMOS chain, AVX-512 | 1.160 µs/corner | **1.016 µs/corner** | 1.14× |
| 10-stage CMOS chain, AVX2 | 1.283 µs/corner | **1.316 µs/corner** | 0.97× (noise) |
| CMOS inverter sweep, AVX-512 | 0.239 ms cold | **0.243 ms cold** | 1.00× |

### 3.2 `nonlinear_transient` (1 thread)

| workload | before (best) | after (best) | speedup |
|---|---:|---:|---:|
| 100-node RC-diode line, AVX-512 | 3353 ns/corner-step | **2792 ns/corner-step** | 1.20× |
| 100-node RC-diode line, AVX2 | 3940 ns/corner-step | **3408 ns/corner-step** | 1.16× |
| diode rectifier, AVX-512 | 73.0 ns/corner-step | **64.3 ns/corner-step** | 1.14× |
| 5-stage ring oscillator, AVX-512 | 288.1 ns/corner-step | **275.3 ns/corner-step** | 1.05× |
| CMOS inverter, AVX-512 | 71.4 ns/corner-step | 71.7 ns/corner-step | 1.00× |

At 16 threads the same workloads move by 0–20 % with the machine's usual SMT
variance (e.g. diode mesh 10.79 → 10.78 µs/corner, RC-diode line
697 → 474 ns/corner-step on the same runs). The 1-thread numbers are the
cleaner signal: `exp`/`tanh`-heavy device evaluation is 5–25 % faster, and the
tiny 5-unknown CMOS inverter is at parity because its per-call dispatch
overhead dominates.

---

## 4. What changed, file by file

### `crates/zym-jit`
| file | change |
|---|---|
| `src/jit_math.rs` (new) | 64-byte-aligned, lane-replicated Phase 7A constant pool + `offset_of!` offsets |
| `src/x86_codegen/inline_math.rs` (new) | the five inline kernels, cold-stub emitter, encoder additions (`vpor`, `vpandn`, `vpsllq`, `vfmadd213`, `vpcmpgtq`, mask widen) |
| `src/x86_codegen.rs` | pool pointer in the prologue (`rbx`), frame slots for inline scratch only when used, deferred stubs after the epilogue, inline dispatch, retuned `auto_profitable` |
| `src/x86_exec.rs` | `JitCallArgs.math_consts` (trailing field, earlier offsets unchanged) |
| `src/lib.rs`, `src/simd_math.rs` | pool module; Phase 7A constants exposed `pub(crate)` (single source of truth) |
| `tests/native_jit_x86.rs` | +9 tests: ULP/edge audits per op, cold-stub mixed-lane audit, tiny-argument `tanh`, high-pressure DAG, auto-gate promotion |
| `crates/zym-circuit/tests/{nonlinear_dc,nonlinear_transient}.rs` | +2 tests asserting the C5/C6 fused programmes are auto-promoted to the native tier |

### `crates/zym-linalg`
| file | change |
|---|---|
| `src/sparse/mna_solver.rs` | `StageTrace` (`ZYM_STAGE_TRACE=1`), `CrtState` (shared-modulus parallel Garner + probe gate + exact certificate), `inverse_ntt_scaled_all` (parallel rows), parallel symmetric reconstruction, `cancel_and_normalize` constant-numerator fast path + one-prime coprime pre-check |
| `tests/mod_mna_simd.rs` | 200-stage ladder added; common-factor cancellation; co-prime non-constant numerator (bridged-T style) |

### Correctness of the new CRT path
* Every prime update is the exact Garner step
  `x += M · ((r - x mod p) · M⁻¹ mod p)` with `M` shared by all coefficients;
  `M⁻¹` comes from Fermat (the primes are prime) instead of an extended GCD.
* Reconstruction is only a *guess*: the algebraic certificate
  `Y(s) N(s) == D(s) j(s)` remains the only path that returns a transfer
  function. The probe decides *when* to try; a false positive costs one failed
  certificate (cheap: the row loop stops at the first mismatch) and the solver
  simply continues with more primes. **Exactness is unchanged.**
* The Batch C1 prime-retry and Taylor frequency-shift recovery (`s = t + α`)
  are untouched; the 13-root shift test still passes bit-identically.

---

## 5. Verification

| suite | result |
|---|---|
| `cargo test -p zym-jit` (debug + release, `ZYM_NATIVE_JIT` unset / `avx2` / `avx512`) | 33/33 native, all crates green |
| `cargo test -p zym-linalg` | 25 + 13 + 7 + 6 + 5 + … green, incl. 10/50/100/**200**-stage, cancellation, shift recovery |
| `cargo test -p zym-circuit --test dc_zero_alloc --test transient_zero_alloc` | **0 allocations** |
| `cargo test -p zym-circuit --test nonlinear_dc --test nonlinear_transient` | 14 + 12 green, incl. the new `diode_device_program_is_auto_promoted_to_native` and `transient_program_is_auto_promoted_to_native` |
| `cargo test --workspace` (debug) | 0 failures |
| `cargo test --workspace --release` | 0 failures |
| `cargo test --doc -p zym` | **9/9** |

New ULP audit: dense `[-10, 10]` sweeps, `±1e-15…1e-6`, `±708/709`, `±20`,
`2^20 ± 1`, `MIN_POSITIVE`, `1e-315` subnormals, `±0.0`, `±inf`, `NaN`, and
mixed-lane vectors (7 normal + 1 cold lane in *every* lane position) for all
five ops on both tiers: finite results within **2 ULP** of the Phase 7A
interpreter with an absolute `max(|ref|,1)` floor, specials bit-exact.

---

## 6. Workspace gates

| gate | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo check --workspace --all-targets` | 0 warnings |
| `cargo check -p zym-circuit --target aarch64-unknown-linux-gnu` | 0 warnings |
| 11-crate `wasm32-unknown-unknown --no-default-features` | pass, 0 warnings, 0 `wgpu`/`rayon` in the graph |
| `zym-wasm` all 4 feature combos | 0 warnings |
| `circuit-lite` (`pkg-lite`, `pkg-lite-simd`) | 65/65 checks; Micro-JIT 100k×3 SoA **0.685 / 0.699 ms** (< 0.75); 0 `zym-groebner`, 0 `zym-calculus` |
| `node_suite.mjs` | 163/163 |
| `cargo bench --bench arena_intern` | 0 allocations (3 zero-alloc benches) |
| `cargo run --release -p zym --example circuit_bode` | 100k×3 sweep **0.098 ms** (< 0.25) |
| `zym-py` release wheel + `pytest` | wheel rebuilt, **170 passed**, 0 `sympy`/`mpmath` imports at runtime |
| `SweepSession.run_params` 100k RLC | **0.082 ms** (< 0.40) |
| `Cargo.lock` | unchanged (zero new crates) |

---

## 7. Reproduction

```bash
# JIT A/B
RAYON_NUM_THREADS=1  cargo bench --bench native_jit
RAYON_NUM_THREADS=16 cargo bench --bench native_jit

# inline audits on both tiers
cargo test -p zym-jit --release --test native_jit_x86
ZYM_NATIVE_JIT=avx2   cargo test -p zym-jit --release --test native_jit_x86
ZYM_NATIVE_JIT=avx512 cargo test -p zym-jit --release --test native_jit_x86

# Tier 2 stage breakdown
ZYM_STAGE_TRACE=1 RAYON_NUM_THREADS=16 cargo bench --bench simd_sparse_ac
ZYM_STAGE_TRACE=1 RAYON_NUM_THREADS=1  cargo bench --bench simd_sparse_ac

# C5 / C6
RAYON_NUM_THREADS=1 cargo bench --bench nonlinear_dc
RAYON_NUM_THREADS=1 cargo bench --bench nonlinear_transient
```
