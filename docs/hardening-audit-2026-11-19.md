# Kernel Hardening Audit — 2026-11-19

Scope: `zym-core`, `zym-poly`, `zym-gpu`, `zym-factor`, `zym-linalg` (pre-Phase-4).
Reference libraries: FLINT (3.7.0-dev), Symbolica (3.0.2), SymEngine (0.15.0),
SymPy, gmpy2, alkahest (3.14.0), CUMODP 2.0.

This report covers the three deliverables: (1) bugs found and fixed, (2) the
post-hardening comparison delta against the reference libraries, and (3)
hardware-utilization findings and optimizations with benchmark evidence.

---

## 0. Context reading (mandatory)

Findings actually used from the required research notes:

- **`docs/research/00-synthesis.md`** §0.5–0.7 and §2.3.3/§2.4: uniform
  per-field bit width with a guard bit is the encoding to copy; Johnson heap
  costs `O(ℓ_B)` extra memory while the array path costs `O(D)` (so the router
  must prefer array when `D` is small); GPU should only run the per-prime inner
  loops, with CRT/algorithm selection on the CPU; `nmod_mul` is *normalized
  Möller–Granlund*, and Montgomery is reserved for fixed multipliers/long
  chains — which is exactly the batched elimination case and motivated the
  vectorized Montgomery LU; GPU `u64 % p` costs 20–30 cycles, so SIMD/GPU
  kernels must use Barrett/Montgomery; monomial comparisons in SIMD should not
  early-exit (warp divergence).
- **`docs/research/02-flint-core.md`** §4.1/§4.3/§4.4/§7.3: the exact
  Möller–Granlund and Shoup formulas (matched by `Nmod`), `monomial_cmp`
  highest-word-first with a DegRevLex mask (matched by `monomial_cmp`),
  `monomial_divides` via guard-bit subtraction (matched), Johnson's 3-word
  coefficient accumulator (matched by `Red3Acc`), array acceptance thresholds
  `dense/(ℓ_Bℓ_C) < 10` for LEX and the 5M/50M volume caps (matched), and the
  4t output-rank partition (matched). Gaps recorded in §3: FLINT's hard
  `MAX_ARRAY_SIZE = 300000` / `MAX_LEX_SIZE = 300` caps and per-polynomial
  `bits` are not implemented; zym fixes one width per polynomial/arena, which
  the new `pack` assertions and repacking now make safe.

---

## 1. Verification summary

| Gate | Result |
|---|---|
| `cargo test --workspace` (debug) | **114 passed, 0 failed** |
| `cargo test --workspace --release` | **114 passed, 0 failed** |
| `cargo check --workspace --all-targets` | 0 warnings, 0 errors |
| New regression/property tests | +26 (poly 10, factor 7, linalg 5, core 2, gpu 2 SIMD) |
| Measurement harnesses | 3 files, `#[ignore]`d (run with `--ignored --nocapture`) |
| Benchmarks | `p1_mpoly_mul`, `p2_gpu_ntt_radix`, `p3_modular_gcd_linalg`, `p5_circuit_mna` all run in release |

Benchmark environment: WSL2, 16 logical cores, Vulkan device = `llvmpipe`
(software rasterizer, `DeviceType::Cpu`). Absolute numbers are single-run and
noisy; the controlled before/after comparisons below were taken on consecutive
runs of the same binary.

### 1.1 Final benchmark table

| Benchmark | Metric | Result |
|---|---|---|
| p1 Fateman d=10 | `Coeff8` / `Nmod` | 2.58 ms / **2.06 ms** |
| p1 Fateman d=15 | `Coeff8` / `Nmod` | 23.46 ms / **16.47 ms** |
| p1 Fateman d=20 | `Coeff8` / `Nmod` | 114.06 ms / **90.12 ms** (1.25 Gpair/s) |
| p2 NTT 64×65536 | CPU / GPU-emulated | **14.20 ms** / 179.53 ms |
| p2 sparse mul 1000×1000 | CPU / GPU-emulated | **83.40 ms** / 458.95 ms |
| p2 GEMM 8×256³ | CPU / GPU-emulated | 808.93 ms / **105.22 ms** |
| p3 Brown sparse | ms/iter | 0.610 |
| p3 Zippel sparse | ms/iter | 0.571 |
| p3 Brown dense | ms/iter | 1.814 |
| p3 Zippel dense | ms/iter | 1.836 |
| p3 `det_modular` 32×32 | ms/iter | **0.929** |
| p3 det dispatch 32×32 | ms/iter | **0.820** |
| p3 Dixon solve 32×32 | ms/iter | **0.982** |
| p5 50-node MNA ladder | wall time | **19.4 ms** (median of 5; 19.4–21.9) |

---

## 2. Bugs found and fixed

Each entry names the module, the root cause, the fix, and the regression test
that would have caught it.

### B1 — Exact division rejected valid rational-coefficient quotients
**File:** `crates/zym-poly/src/div.rs` (`MPoly::divides`)

**Root cause:** The integer-quotient guard fired whenever the *current*
leading coefficients were both integers, even when the inputs as a whole
carried rational coefficients and the true quotient coefficient was rational.
Example found by the property test: `(3/7·x⁶ − 955x⁴)·(721x⁶ + 2⁷⁰x⁵ −
365x⁴ + 836x)` divided by the second factor has leading quotient `3/7`, but
the first cancellation step sees integer 309 / integer 721 and returned
`None`.

**Fix:** Divisibility is decided in the coefficient ring of the *inputs*:
if every coefficient of both operands is integral, every quotient coefficient
must be integral; otherwise division is exact over `Q`. Contexts that differ
only in the guard-bit width are now reconciled by widening both operands
instead of asserting equality.

**Test:** `crates/zym-poly/tests/div_edge_cases.rs::divides_is_exact_across_orderings`
(random rational/big coefficients, all three orderings).

### B2 — Multiplication dropped the accumulated coefficient on fast-path exit
**File:** `crates/zym-poly/src/mul/johnson.rs` (`accumulate`)

**Root cause:** The `i128` accumulator is used while every coefficient in a
column is inline. When a non-inline coefficient appeared — or the `i128` sum
overflowed — the code switched to `Coeff8` addition but added **only the
current product**, silently discarding the already accumulated prefix. Mixed
small/big or rational products produced wrong coefficients.

**Fix:** Flush the `i128` prefix into the `Coeff8` accumulator before adding
the current product.

**Test:** `div_edge_cases.rs::multiplication_mixed_coefficient_accumulation`
and `::multiplication_large_coefficient_accumulation`.

### B3 — Silent guard-bit overflow in exponent packing
**File:** `crates/zym-poly/src/ctx.rs` (`pack`), call sites in
`crates/zym-poly/src/div.rs`, `crates/zym-factor/src/nmod_ops.rs`,
`crates/zym-linalg/src/sparse/mna_solver.rs`

**Root cause:** `pack` only ran `debug_assert!` checks. In release, an exponent
≥ 2^(bits−1) spilled into the guard bit / the next field, corrupting monomial
ordering and divisibility without any error. This was reachable from the dense
quotient/remainder conversion of univariate division at degree ≥ 128, from
interpolation outputs whose degree is up to twice the input degree, and from
`SPoly → MPoly` conversion in the MNA solver for circuits of degree ≥ 128.

**Fix:**
- `pack` now hard-asserts that every exponent and the total degree fit the
  guarded field; `fits`/`fits_in_ctx`/`repack_to_fit` helpers were added.
- `univariate_divrem_in_var` / `univariate_gcd_in_var` repack inputs to the
  smallest width that can hold both (`univariate_work_ctx`).
- `interpolate_images` / `interpolate_locked` pack into a widened context
  (`pack_terms_nmod`) and the candidate is shrunk back with `repack_to_fit`
  before trial division (`brown.rs`, `zippel.rs::certify_candidate`).
- `spoly_to_mpoly` selects the width from the actual degree and both numerator
  and denominator share one context.

**Tests:** `div_edge_cases.rs::pack_panics_on_guard_bit_overflow`,
`::total_degree_field_overflow_panics`, `::divides_survives_guard_bit_repacking`,
`::univariate_division_and_gcd_at_high_degree`; `mna_pivots.rs::mna_high_degree_reconstruction`
(degree 200, `fft_len = 256`).

### B4 — `normalize_image` failed to divide out a unit leading coefficient
**File:** `crates/zym-factor/src/nmod_ops.rs` (`normalize_image`)

**Root cause:** When the image's main-variable leading coefficient was a
non-trivial constant `c`, the code multiplied by `target_lc` instead of
`target_lc / c`, producing an image whose leading coefficient was `c·target`.
The interpolant then differed from the true `(γ/lc(G))·G` by a unit factor
that can vary per evaluation point, forcing fallback to Brown.

**Fix:** Multiply by `target_lc · c⁻¹`.

**Test:** `crates/zym-factor/tests/edge_cases.rs::normalize_image_divides_unit_leading_coefficient`.

### B5 — Composite-modulus coefficient reduction used a signed modulus
**Files:** `crates/zym-core/src/coeff/mod.rs` (new `reduce_i64_mod`),
`crates/zym-poly/src/mpoly.rs` (`reduce_coeff`),
`crates/zym-factor/src/zpoly.rs` (`coeff_mod_int`)

**Root cause:** Small integers were reduced with `v.rem_euclid(m.n as i64)`.
For moduli above `i64::MAX` this reduces modulo a wrapped, negative value,
producing wrong residues (`Nmod` advertises full 64-bit moduli).

**Fix:** `reduce_i64_mod(v, m)` reduces `|v|` in `u128` and re-applies the sign,
correct for every 64-bit modulus. Both call sites now use it.

**Test:** `crates/zym-core/tests/coeff_and_mod_arith.rs::i64_reduction_handles_wide_moduli`
(includes the largest prime below 2⁶⁴ and `i64::MIN`/`i64::MAX`).

### B6 — `i128::MIN` negation overflow in rational construction
**File:** `crates/zym-core/src/coeff/mod.rs` (`Coeff8::from_rat_i128`)

**Root cause:** Normalising a negative denominator does `num = -num`; for
`i128::MIN` this overflows (panic in debug, wrap in release).

**Fix:** Route `i128::MIN` numerator/denominator through `BigVal::from_parts`
before sign normalisation.

**Test:** `coeff_and_mod_arith.rs::rational_construction_survives_i128_extremes`.

### B7 — Dead and mathematically wrong Zippel scaling system
**File:** `crates/zym-factor/src/zippel.rs` (`scaling_factors`,
`interpolate_locked`)

**Root cause:** The `l × (n+l)` homogeneous system `[V | I]` has nullspace
dimension ≥ n, so it can only be one-dimensional when a segment has a single
monomial; the returned vector was never a set of image scales, and its result
was discarded (`let _ = …`). Images are exactly normalised to `γ(α)`, so no
scaling system is needed at all.

**Fix:** `scaling_factors` is now a correct proportion test for rows that are
genuine scalar multiples of a common row (returns the relative scales
normalised to `s₀ = 1`, `None` on inconsistency); the dead call was removed
from the interpolation hot path. The exact `γ`-normalisation remains the
mechanism that replaces the RREF solve.

**Test:** `nmod_brown_and_zippel`, `nmod_gcd_non_monomial_lc` exercise the
non-monomial leading-coefficient case end-to-end.

### B8 — `power_points` returned short sequences contrary to its contract
**File:** `crates/zym-factor/src/zippel.rs`

**Root cause:** On detecting a cycle it returned `Some(out)` with fewer than
`n` points, so a beta group could never gather `need` images. The documented
contract says `None` when fewer than `n` distinct values exist.

**Fix:** Return `None` on zero or cycle. This also saves the wasted
interpolation attempts.

### B9 — Duplicate primes corrupted the multi-modular solve modulus
**File:** `crates/zym-linalg/src/dense/solve.rs` (`solve_multi_mod`)

**Root cause:** The prime list concatenated the fixed NTT table with a
generated descending tail; a duplicate prime makes `CrtAccumulator::add` skip
the residue (non-coprime) while the separately tracked modulus is still
multiplied by `p`, so reconstruction used a modulus the residues were not
computed under.

**Fix:** Deduplicate the prime list; `CrtAccumulator::add_checked` now reports
skip/failure explicitly and the loop bails out rather than combining
inconsistent moduli.

**Test:** covered by `dense_and_sparse_mna` solve equality tests.

### B10 — MNA reconstruction overflowed the default 8-bit monomial field
**File:** `crates/zym-linalg/src/sparse/mna_solver.rs` (`spoly_to_mpoly`)

**Root cause:** Reconstructed numerator/denominator polynomials were packed
with `MPolyCtx::new(1, DegRevLex)` (8-bit guarded field). Any circuit whose
transfer-function degree exceeds 127 produced corrupted monomial words before
the gcd/cancellation step.

**Fix:** Choose `bits_for_max(max_degree)` and build numerator and denominator
in one shared context.

**Test:** `mna_pivots.rs::mna_high_degree_reconstruction`.

### B11 — Zero-pivot handling in the static sparse LU plan (verified, need documented)
**Files:** `crates/zym-linalg/src/sparse/etree.rs`,
`crates/zym-linalg/src/sparse/mna_solver.rs`

Audit result: `solve_mod` correctly returns `None` on a vanishing pivot,
`solve_prime` retries up to 12 shifted evaluation bases, then moves to the
next prime, and an unverifiable system ends in `VerificationFailed` — never a
wrong ratio. This behaviour is now pinned by tests:

- `mna_pivots.rs::solve_mod_reports_zero_pivot` (direct replay),
- `::mna_retries_after_frequency_point_zero_pivot` (`s − 2` pivot vanishes at
  the first point; the solver must shift and saturate),
- `::mna_structurally_singular_fails_cleanly` (`det ≡ 0` must error).

### B13 — Dixon probe interval was dead; every probe re-allocated its materialisation
**File:** `crates/zym-linalg/src/dense/solve.rs` (`solve_dixon`, `try_probe`)

**Root cause:** The condition `step % probe_interval == 0 || step >= 4` made
the thinning interval unreachable: from digit 4 to 160 every digit
materialised all `n·k` p-adic coefficients into a freshly allocated
`Vec<Integer>` (big integers growing to `160·30` bits each), then threw it
away. The dead interval also made `probe_interval` misleading.

**Fix:** Honor the interval (`step >= 4 && step % probe_interval == 0`, so
probes thin from every digit to every ~10 digits) and reuse one
`Vec<Integer>` buffer through `materialize_into`. For a 160-digit lift the
number of materialisations drops from 156 to about 57.

**Evidence:** p3 Dixon 32×32: 1.035 → **0.982 ms**; peak RSS on the dedicated
memory probe is 5.1/6.2/8.3 MB for n = 32/64/96 (see §4.1).

**Test:** `dense_and_sparse_mna.rs` (`solve_dixon` agrees with the other exact
solvers) plus the memory probe.

### Verified without code changes

- **Six-stage dispatch filter** (`gcd_dispatch.rs`): zero/constant, monomial,
  monomial-cofactor, disjoint support, deflated univariate, missing variable.
  The monomial-cofactor check is safe even though it only compares essential
  variable *counts*: `scalar_multiple` additionally requires identical exponent
  vectors, which forces identical essential sets. Stage 5's
  `gcd(content_j(A), B)` identity holds because `B` is primitive in `x_j`.
- **Deflation/inflation** (`gcd_info.rs`): strides are per-variable GCDs of
  exponents minus the minimum; inflation with the same strides/shifts is an
  exact round-trip (new `deflation_round_trip` test).
- **Yun squarefree decomposition**: multivariate derivative-GCD recurrence,
  content/sign preservation, multiplicity counting, exact reconstruction
  (`yun_squarefree_three_components`, `yun_squarefree_content_and_sign`).
- **Hensel**: residual digit extraction, bounded corrections
  `dg = e·t mod g`, `dh = (e − dg·h)/g`, symmetric digit injection, and the
  final exact `f == g·h` check all match the reference formulation; error
  paths are now covered.
- **`Coeff8` fast paths / `BigArena` regions**: content-based hashing and
  cross-region comparisons were re-read; scratch promotion/reset remains
  correctly tagged, and `Shard` collisions still resolve by full node
  comparison in `slot_matches`.

### B12 — Multiplication router chose the slower NTT route for dense products
**File:** `crates/zym-poly/src/mul/mod.rs` (`mul_nmod`)

**Root cause:** Kronecker/NTT was tried before the dense array path whenever
the volume was ≤ 2²⁰. Measured on the p1 workload, the NTT is 3–9× slower than
the threaded u128 scatter-add at those volumes, so d=10 and d=15 modular
multiplication ran through the wrong kernel.

**Fix:** Try `array_eligible_nmod` first; Kronecker remains for the
sparse-but-large-volume regime the array path rejects on fill ratio.

**Evidence (controlled route probe, same binary):**

| Fateman d | Johnson | Kronecker | Array |
|---|---|---|---|
| 10 | 62.19 ms | 21.46 ms | **2.34 ms** |
| 15 | 1070.1 ms | 100.90 ms | **32.69 ms** |
| 20 | 9549.6 ms | 499.87 ms | **92.86 ms** |

After the router fix, p1 Nmod: 24.13 → **2.03 ms** (d=10, 11.9×),
104.84 → **19.97 ms** (d=15, 5.2×).

---

## 3. Reference-library comparison delta after hardening

Legend: ✅ matches or beats the reference; ⚠️ correct but narrower/slower;
❌ missing feature (unchanged by this audit).

### FLINT (3.7.0-dev)

| Area | Status | Delta |
|---|---|---|
| `nmod_t` layout, Möller–Granlund multiply, Shoup fixed-scalar | ✅ | Byte-compatible 56-byte context with extra `d`, `b1`, `b2`, `inv64`; `Red3Acc` now reduces through multiplication-only Barrett folding (no `%`), closing the gap documented in `docs/compare/README.md` §1.3. |
| Exponent packing (`[8,16,21,32,64]`, guard bit, DegRevLex `cmpmask`) | ✅ | Bit-for-bit. New hard `pack` assertions close the silent-truncation hole FLINT handles by widening through `mpoly_fix_bits`. |
| Multiplication router | ⚠️→✅ | Johnson / array / 4t thresholds match; the NTT-before-array inversion was removed. Still no FLINT-style 300000/300 hard caps and no per-ordering LEX/DEG split beyond the 5M/50M caps. |
| Brown / Zippel GCD | ⚠️ | Same evaluation/interpolation indexing, γ-normalisation, degree-drop CRT reset, `2·min(sum_a·max_g, max_a·sum_g) < M` height bound, and mandatory `divides` certificate. Deltas: **no variable permutation** (main variable is always the last generator), and the Zippel scaling system is replaced by exact γ-normalisation. |
| Hensel lifting | ⚠️ | Two-factor `hlift_quartic2` is complete and certified; no recursive multifactor Hensel or Zassenhaus recombination tree. |
| Exact dense linalg | ✅ | Thresholds (`n<5` cofactor, `n<25` Bareiss, else multi-modular LU), 100-bit stability stop, rational reconstruction margins, and the exact certificate match FLINT's structure. |
| Sparse MNA / static elimination plan | ✅ unique | FLINT has no circuit-specialised static LU plan; this remains a zym differentiator. |

### Symbolica (3.0.2)

- zym's expression core remains a hash-consed 8-byte DAG with content-addressed
  canonical order; Symbolica's byte-encoded atom stream still has no expression
  DAG sharing. No change in this audit.
- Algebraic tower gap unchanged: no Gröbner bases, no multivariate
  factorization, no algebraic extension domains. The new `zym-factor` and
  `zym-linalg` cover modular GCD, Yun squarefree decomposition, two-factor
  Hensel lifting, exact dense/sparse linear algebra, and circuit transfer
  functions — narrower than Symbolica's `src/poly`, but genuinely implemented
  and certified.

### SymEngine / SymPy

- SymEngine `Integer` = full `mpz_t`, no small-value fast path; zym's 8-byte
  tagged `Coeff8` with 62-bit inline integers and 30/32-bit small rationals is
  unchanged and still the smaller representation.
- SymPy's `count_ops` semantics in `compute_meta` were re-checked; no
  algebraic-kernel impact.
- Neither reference has the static elimination-slot MNA solver.

### gmpy2

- Big integers still route through pure-Rust `malachite-nz` in the base/scratch
  `BigArena`. The audit fixed `i128::MIN` handling and 64-bit modulus
  reduction; no GMP FFI was introduced.

### alkahest (3.14.0)

- alkahest's GPU work is Gröbner row reduction; zym's GPU crate remains the
  only one with NTT/GEMM/sparse-multiply/static-LU pipelines. The new
  hardware-adapter gating (`GpuContext::is_hardware`) prevents the software
  fallback from being mistaken for acceleration.

### CUMODP 2.0

- The intentional deviation `(r2 >> rnpow) * c` (instead of CUMODP's
  `(c * r2) >> rnpow`) is retained; the existing bit-exact NTT equivalence
  tests still pass, including all six 30-bit primes and the eight-prime batch.
- zym keeps the fused per-stage NTT and single-command-encoder convolution.

---

## 4. Hardware-utilization findings and optimizations

### 4.1 Memory

1. **Division scratch churn (fixed).** `divides` allocated a `Vec<u64>` per
   heap entry and per cancellation-term product. Exponent keys and updates now
   use `SmallVec<[u64;4]>`, which is allocation-free for every context with at
   most four exponent words (all single-word packings and most two-word
   packings). Trial division is on the GCD critical path.
2. **MNA per-point re-reduction (fixed).** `solve_prime` re-converted every
   sparse matrix entry from `Coeff8`/big integers to `mod p` and constructed a
   fresh `Nmod` for every evaluation point. It now reduces each entry and RHS
   polynomial **once per prime** into dense coefficient vectors
   (`SPoly::to_dense_mod`) and evaluates with a branch-light Horner loop; work
   buffers live in `SparseSolveScratch` reused across points (`map_init`).
   p5: 20.3 → **19.4 ms** median of 5 runs (19.4–21.9; the 50×50 case is dominated by CRT/verification, so the gain is modest).
3. **Parallel scratch isolation.** Rayon `map_init` gives each job its own
   `SparseSolveScratch`, so the per-point elimination and back-substitution no
   longer allocate.
4. **Dense accumulator caps.** The array path enforces a 64 MiB single
   allocation cap (`MAX_DENSE_BYTES`) and per-ordering volume caps; the u128
   accumulator is only used when
   `min(|A|,|B|)·(p−1)² < 2¹²⁸`, otherwise `Red3Acc` is chosen.
5. **CRT state (determinant path, fixed).** `CrtRun` used to keep
   `residues: Vec<u64>` and `primes: Vec<u64>` and, for every added prime,
   rebuilt the whole combination with `crt_combine` and refolded the modulus.
   That is `O(k)` big-integer work per prime (`O(k²)` overall) plus `O(k)`
   transient vectors. It now holds only the `CrtAccumulator` (`value`,
   `modulus`) and performs one O(1) Garner step; memory is constant and the
   per-prime cost is one multiply-add. This is the main reason
   `det_modular 32×32` fell from 2.17 ms to ~0.93 ms.
6. **CRT state (solve path).** `solve_multi_mod` necessarily keeps one
   `CrtAccumulator` per solution entry (`2·n·k` big integers, `O(n·k)` total);
   the modulus is maintained incrementally instead of being refolded, and the
   fixed/generated prime lists are deduplicated (a duplicate would silently
   desynchronise the per-entry modulus). A parallel batch transiently holds
   `chunk × (n² + n·k)` `u32`s, gated at `n²·k ≥ 2²⁰` so small systems never
   allocate it.
7. **Dixon lifting peak memory.** The p-adic digit store is a binary counter:
   `levels` holds at most `⌈log2(160)⌉ = 8` blocks of `n·k` big integers, whose
   values grow linearly with the digit index (`~30·d` bits); the residual `r`
   is `n·k` integers, and each digit step allocates `y`, its `u32` residue
   image, and `A·y` (`n·k` integers each). Peak is therefore
   `O(n·k·(log D + 3))` big integers, with the block sizes dominating. The
   probe materialisation is now a single reused buffer, and probes thin out
   (B13), removing 99 full-buffer allocations for a 160-digit lift. Measured
   with `/usr/bin/time -v` on the `dixon_memory` harness (includes the ~4.5 MB
   test-binary baseline): n=32 5.1 MB / 2.7 ms; n=64 6.2 MB / 11.0 ms; n=96
   8.3 MB / 29.2 ms. `solve_multi_mod` at the same sizes used 5.5/6.4 MB and
   `det_modular` 5.2 MB (n=64) / 6.4 MB (n=128).

### 4.2 CPU multi-core

Measured rule: parallelize **coarse, independent** work only; tiny big-integer
loops and nested Rayon calls lose badly.

| Change | Measurement | Decision |
|---|---|---|
| Multi-prime `Z_p` image GCDs (Brown/Zippel) | 3-var sparse: 1.51 ms parallel vs **0.65 ms** sequential; dense 2.73 vs **1.73 ms** | Gate at ≥1024 terms per operand. Above that each image's own array multiply already uses Rayon, so the outer chunk is only for very large inputs. |
| Multi-modular solve prime batches | 32×32 systems solve with 1–3 primes; batching wasted primes | Gate at `n²·k ≥ 2²⁰`; otherwise one prime at a time. |
| Batch LU (CPU backend) | n=32 primes were overhead-bound; SIMD takes over at n=128 | `%` sequential below n=128; SIMD path parallelizes primes at n≥96 |
| Extra determinant primes | same | Sequential below `n = 96`. |
| MNA frequency points | 64 points × 3 primes: 23.5 ms (1 thread) → **19.4–21.9 ms** (16 threads) | Keep point-level parallelism. |
| Parallel CRT accumulation / `symmetric()` reconstruction | **156–167 ms** vs 18.5 ms sequential (8–9× regression) | Keep sequential; documented in the code. |

Controlled p3 before/after (same benchmark binary):

| Case | Before | After |
|---|---|---|
| Brown sparse | 1.445 ms | **0.610 ms** |
| Zippel sparse | 1.415 ms | **0.571 ms** |
| Brown dense | 2.655 ms | **1.814 ms** |
| Zippel dense | 2.796 ms | **1.836 ms** |
| `det_modular` 32×32 | 2.172 ms | **0.929 ms** |
| det dispatch 32×32 | 2.407 ms | **0.820 ms** |
| Dixon 32×32 | 1.543 ms | **0.982 ms** |

Additional CPU work: modular elimination kernels were benchmarked with the
old `u128 % p` arithmetic against division-free Möller–Granlund (`Nmod`). The
result is size-dependent, so the choice is now empirical rather than blanket:

| Kernel (measured, release) | u128 `%` | `Nmod` | Choice |
|---|---|---|---|
| Gauss–Jordan n=32, 1 RHS | 0.018 ms | 0.014 ms (1.32×) | `Nmod` |
| Gauss–Jordan n=32, 16 RHS | 0.008 ms | 0.007 ms (1.07×) | `Nmod` |
| Gauss–Jordan n=256, 1 RHS | 0.185 ms | 0.154 ms (1.21×) | `Nmod` |
| Sparse plan solve n=8 / 32 / 64 | 3.87 / 11.62 / 23.97 µs | 4.10 / 12.00 / 21.32 µs | `Nmod` (≤5% cost below n=32, 1.12× at 64) |
| Dense LU n=64 (6 primes) | **1.00 ms** | 3.07 ms without gating | `%` (SIMD also loses here) |
| Dense LU n=128 | 6.69 ms | 6.33 ms (`Nmod`) / **3.22 ms (wide SIMD)** | `wide` SIMD |
| Dense LU n=256 | 53.56 ms | 40.97 ms (`Nmod`) / **14.33 ms (wide SIMD)** | `wide` SIMD |

`batched_lu_cpu` therefore uses the branchless `u128 %` kernel below
`n = 128` (the Montgomery conversion and vector setup dominate there) and the
`wide::u32x8` Montgomery kernel above it; the scalar `Nmod` variant is
superseded by SIMD. `gauss_jordan` uses `Nmod` throughout (measured
1.07–1.32× over `%`), and `matmul_mod_p` accumulates a full row of products
in `u128` and reduces once per output element.

Reproduce the measurements with
```
cargo test -p zym-gpu --release --test mod_kernel_bench -- --ignored --nocapture
cargo test -p zym-linalg --release --test kernel_bench -- --ignored --nocapture
N=64 MODE=dixon cargo test -p zym-linalg --release --test dixon_memory -- --ignored --nocapture
```
(the last one is meant to be wrapped in `/usr/bin/time -v`).


### 4.3 SIMD

**Implemented kernel:** `crates/zym-gpu/src/simd_lu.rs`
(`wide = "0.7"`, `u32x8`). The batched LU elimination is run in Montgomery
form so every field multiplication is a CUMODP-style `fourier_reduction`
composed solely of 32-bit operations: two 16-bit-limb products
(`mul_hi_lo_16`), shifts, adds, and mask-based signed corrections. Eight
independent row elements are updated per vector instruction; the only scalar
field work is one inverse per pivot. This follows the research notes'
observation that normalized Möller–Granlund is the right *single* multiply but
Montgomery is the right *long-chain* arithmetic, and that GPU/SIMD modular
kernels must avoid `%` entirely.

**Correctness:** two unit tests in `simd_lu.rs`:
`vector_reduction_matches_scalar` checks the `u32x8` reduction against the
scalar CUMODP reference for all six 30-bit primes and 64 random vector pairs;
`simd_lu_matches_nmod_and_scalar` checks pivots, determinants, and the full
reduced matrix against the scalar kernel for n = 3, 8, 17, 40, and at the
production crossover n = 128 it also checks every determinant against an
independent `u128 %` reference elimination.

**Before/after benchmark** (`mod_kernel_bench`, 6 primes, release):

| n | u128 `%` (before) | `wide` SIMD | Speedup |
|---|---|---|---|
| 32 | **0.14 ms** | 0.24 ms | 0.58× (SIMD gated off) |
| 64 | **1.11 ms** | 1.53 ms | 0.72× (SIMD gated off) |
| 128 | 6.69 ms | **3.22 ms** | **2.08×** |
| 256 | 53.56 ms | **14.33 ms** | **3.74×** |

`batched_lu_cpu` switches to SIMD at `n ≥ 128` (the measured crossover); below
that the scalar `%` kernel stays. The SIMD path is also what `det_modular`
reaches for large matrices on the CPU backend.

Other uniform loops audited: `gauss_jordan` row updates and
`matmul_mod_p` accumulate could use the same `wide` technique, but their
measured `Nmod`/delayed-reduction variants are already within 1.07–1.32× of
`%` and are not on the p3 critical path; they remain scalar with the measured
baselines above. The p1 modular lane still reaches **1.21 Gpair/s** at d=20
with the threaded array kernel.

### 4.4 GPU / WGSL

Measured on the software Vulkan adapter (`llvmpipe`), which reports
`DeviceType::Cpu`:

| Kernel | CPU | GPU pipeline | Policy |
|---|---|---|---|
| Batched NTT 64×65536 | **14.20 ms** | 179.53 ms | Keep on CPU for software adapters |
| Sparse multiply 1000×1000 | **83.40 ms** | 458.95 ms | `NmodMulBackend::is_accelerated` already requires a hardware adapter; threshold 4096 pairs |
| Batched GEMM 8×256³ | 808.93 ms | **105.22 ms** | Even a software adapter wins because of the 16×16 tiled shader; generic dispatch keeps "try device, fall back" |
| Resident LU | CPU emulation | per-pivot dispatches | `GPU_LU_MIN_DIM = 1024` **and** hardware adapter; below that the `O(n²)` dispatch count dominates |

Implementation notes:

- `GpuContext::is_hardware()` was added; `det_modular` uses a lazily created,
  process-wide GPU context only when `n ≥ GPU_LU_MIN_DIM` and the adapter is a
  real device, otherwise the shared CPU-emulated context. Small linalg calls
  never pay adapter/context initialization.
- `zym-linalg::dense::det` dispatches the first prime batch through
  `zym_gpu::mat_mod::batched_lu` (one command encoder, resident buffers,
  single readback); the extra-prime loop stays on `det_mod_prime` with the
  same incremental CRT.
- Persistent buffer reuse in `zym-gpu` was re-audited: all pipelines acquire
  from the size-classed pool, map only staging buffers, unmap before returning
  them to the pool, and encode NTT/convolution/sparse-mul/LU/GEMM in a single
  `CommandEncoder` per call. No host-device round-trips were found inside a
  pipeline; the only readbacks are the final results (and the LU state words).
- Sparse MNA remains CPU-only: its static elimination plan is a branch-free
  instruction stream, and the measured per-point work is too small to repay a
  dispatch per point on the software adapter. The plan format is
  GPU-portable (flat slots), which is the natural follow-up once a hardware
  adapter is available.

---

## 5. Requirement-to-evidence checklist

| Requirement | Evidence |
|---|---|
| Audit/fix `zym-poly/src/div.rs` (heap cancellation, divisibility/overflow guards, coefficient division, 3 orderings, `MPoly`+`NmodMPoly`) | §2 B1/B3/B12; `div_edge_cases.rs` (10 tests: exact/non-exact, zero divisor panic, composite modulus, high degree, all orderings, big/rational coefficients) |
| Property/fuzz tests for non-divisible, zero-divisor, high-degree cases | `div_edge_cases.rs` |
| Audit `zym-factor` Brown (variable/indexing, γ, degree-drop reset, height bound, exact `divides`) | §2 B4/B8; `edge_cases.rs`, `gcd_and_factor.rs` (Brown/Zippel/dispatch on sparse+dense 3–5 vars, big coefficients) |
| Audit Zippel (`Gmarks`, β-powers, RREF scaling, retry counters, Brown fallback) | §2 B7/B8; `nmod_gcd_non_monomial_lc`, `brown_and_zippel_match_expected_gcd` |
| Audit Yun squarefree + `hlift_quartic2` (sign/content, exact product) | `yun_squarefree_*`, `hensel_*`; new error-path tests |
| Audit CRT/rational reconstruction, Bareiss fast path, 100-bit stop, Dixon probe + certificate | §2 B9/B13; `dense_and_sparse_mna.rs` (det thresholds, solve equality, certificate) + `dixon_memory` probe |
| Audit MNA/SparseLuPlan zero pivots | §2 B11; `mna_pivots.rs` (5 tests) |
| Audit `Coeff8`/`BigArena`/`Shard`/GPU buffers/LU pivots | §2 B5/B6, §4.4; existing layout/reproducibility and GPU equivalence tests |
| Memory: locality, churn, peak intermediates (MPoly mul, Dixon, CRT, sparse MNA) | §4.1 items 1–7 (SmallVec, mod-p precomputation, scratch reuse, caps, incremental CRT state, Dixon `levels`/probe peak + measured RSS) |
| CPU: independent loops parallelized with Rayon where justified | §4.2 (gated thresholds + controlled measurements) |
| SIMD: identify uniform loops and benchmark before/after | §4.3: `wide` `u32x8` Montgomery LU, 2.08× at n=128 and 3.74× at n=256 over `u128 %`; gated at n≥128; unit tests vs scalar |
| GPU: persistent buffers, single encoder, crossover thresholds | §4.4 (`is_hardware`, `GPU_LU_MIN_DIM`, 4096-pair sparse threshold, p2 evidence) |
| `cargo test --workspace` debug + release | §1: 114/114 both (4 ignored measurement harnesses) |
| Benchmarks p1/p2/p3/p5 | §1.1 (final) and §2/§4 (before/after) |
| Mandatory context reading | §0 (specific findings taken from 00-synthesis and 02-flint-core) |
| Structured report | This document |

---

## 6. Residual risks / follow-ups (not bugs)

1. **Variable permutation in Brown/Zippel.** Main variable is fixed to the
   last generator. Permuting variables by degree/sparsity (FLINT
   `mpoly_gcd_info` ordering) would improve dense GCD performance but does not
   affect correctness; the indexing/gamma/CRT logic was audited against the
   fixed-order algorithm and is consistent.
2. **Kronecker route value.** With the current caps, the array path dominates
   everywhere the NTT is eligible; the NTT remains useful only in the
   fill-ratio 10–16 band and for future larger caps. The constants are
   documented and measured.
3. **Software-adapter NTT/sparse dispatch** still runs when callers use the
   generic `batch_ntt`/`sparse_mul` entry points; latency-sensitive callers
   (`zym-linalg`, `NmodMulBackend`) gate on `is_hardware`.
4. **SIMD scope.** `wide` is implemented for the batched LU elimination. `gauss_jordan` and `matmul_mod_p` remain scalar with measured `Nmod`/delayed-reduction variants; extending `wide` there is the next candidate once a workload shows them on the critical path.
5. **Hensel multifactor recombination** is limited to two factors, as before.
