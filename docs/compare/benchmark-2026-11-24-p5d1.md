# Phase 5D.1 — F4 / FGLM / `SymMatrix` optimization and cross-library integration (`p5d1`)

- **Report date:** 2026-11-25
- **Baseline:** `p5d` (`10221b1`, `docs/compare/benchmark-2026-11-24-p5d.md`)
- **Branch:** `main`
- **Artifacts:** `benchmarks/compare/results-p5d1/`,
  `benchmarks/compare/results-p5d1-isolated/`,
  `docs/compare/benchmark-2026-11-24-p5d1.md`
- **Hard invariant:** `crates/zym-core/` unchanged.

---

## 1. Optimization results (`p5d → p5d1`)

Same host and release profile as the p5d report. Best of the harness
repetitions shown per case (10 for FGLM Katsura-4, 100 for the small FGLM
conversions), `cargo bench --bench p5d_groebner_linalg`.

| case | p5d µs | **p5d1 µs** | speedup |
|---|---:|---:|---:|
| `groebner_fp` Buchberger Katsura-4 | 2332.5 | 2335.1 | 1.00× |
| `groebner_fp` **F4 Katsura-4** | 1604.7 | **307.1** | **5.22×** |
| `groebner_fp` Buchberger Cyclic-4 | 40.9 | 38.5 | 1.06× |
| `groebner_fp` **F4 Cyclic-4** | 51.6 | **20.9** | **2.47×** |
| `groebner_q` Katsura-3 | 228.5 | 230.7 | ~1.00× |
| `groebner_q` Cyclic-4 | 43.2 | 44.6 | ~1.00× |
| **FGLM Katsura-3** | 119.4 | **67.2** | **1.78×** |
| **FGLM Katsura-4** | 8645.5 | **900.9** | **9.60×** |
| FGLM Cyclic-3 | 8.4 | 9.2 | ~1.10× |
| `SymMatrix` 4×4 `det` | 48.5 | 47.4 | 1.02× |
| **`SymMatrix` 4×4 `solve`** | 537.3 | **45.2** | **11.9×** |
| **`SymMatrix` 4×4 `charpoly`** | 231.0 | **43.7** | **5.29×** |
| `int_forms` 8×8 `hnf` | 85.6 | 85.6 | 1.00× |
| `int_forms` 6×6 `snf` | 9.0 | 9.0 | 1.00× |
| `int_forms` 10×10 `lll` | 27.6 | 27.7 | ~1.00× |

**Targets met:** F4 Katsura-4 `< 350 µs` (307.1), **FGLM Katsura-4
`< 1000 µs` (900.9)**, `solve` `< 120 µs` (45.2), `charpoly` `< 100 µs`
(43.7).

### 1.1 F4 (`crates/zym-groebner/src/f4_fast.rs`)

- Monomials are packed one byte per variable into a `u64` for `n <= 8`
  (`MonoCtx`): allocation-free term handling and branch-light GRevLex/Lex
  compare, divisibility, `lcm`, quotient and monomial multiplication. Clean
  fallback to the p5d sparse engine when `n > 8`, an exponent exceeds 255, the
  modulus exceeds 32 bits, or an exponent overflows during the run.
- The Macaulay matrix reduction now uses Faugère's A/B/C/D partition: reducer
  rows are normalized pivot rows (A), S-polynomial rows are cleared against
  the pivot columns (C), and only the reduced non-pivot block (D) is
  echelonised. Rows are dense `u64` accumulators; no per-entry hash or binary
  search merges.
- Final interreduction runs on the packed representation; only the canonical
  basis is converted back to `Poly<FpField>`.
- Differential tests require byte-identical reduced bases with Buchberger on
  Twisted cubic, circle–hyperbola, Katsura-3/4 and Cyclic-4.

### 1.2 FGLM (`crates/zym-groebner/src/fglm.rs`)

The `Q` path is now a three-phase exact algorithm:

1. **Modular multiplication-matrix pattern.** The source basis is reduced to a
   small prime and packed monomials build `M_{x_i}` on the standard-monomial
   basis. A target-order FGLM walk records exactly which monomials are
   independent and the parent/child tree. This determines the target pattern
   without any big-integer work.
2. **Exact rational replay.** The same tree is replayed over `Q` with packed
   normal-form stepping: each child coordinate vector is exactly the
   `M_{x_i}` action on the parent vector (one variable times the parent NF,
   reduced by a packed sparse basis). Every NF vector is made primitive once
   per node, so coefficient sizes stay bounded; a tree of local scale factors
   is kept for the final relation coefficients. On-demand stepping is used
   instead of materialising all exact matrix columns because it performs one
   reduction per tree node, not `dim · n` column reductions.
3. **Fraction-free dependency solve.** The target standard vectors and the
   dependent monomials form one integer system. Bareiss-style Gauss–Jordan
   elimination zeroes both triangles (dividing by the previous pivot), so each
   solution is a single integer ratio and the final coefficient needs one
   normalization. Scale ratios are obtained by cancelling the common prefix of
   the scale-factor tree, not by dividing high-height products.

Katsura-4 `GRevLex → Lex` drops from 8645.5 µs (p5d) to **900.9 µs** with
byte-identical `Lex` output; the direct-`Lex` equality test now includes
Katsura-4. Quotients of dimension at most six use the direct exact echelon walk,
which is faster than the modular/replay setup at that size (Cyclic-3: 9.2 µs).

### 1.3 `SymMatrix` (`crates/zym-linalg/src/symbolic.rs`)

- `solve`: when `A` and `b` are polynomial (all rational-function denominators
  are one), clear row denominators once, run fraction-free Bareiss elimination
  over `MPoly`, and cancel only in the final back-substitution.
- `charpoly`: Faddeev–LeVerrier over `MPoly` with direct term accumulation
  (no per-operation polynomial GCD), converting to rational coefficients only
  at the output.
- Non-polynomial entries keep the p5d rational-function path.
- 4×4 identity/Cayley–Hamilton, 5×5, rectangular and empty-matrix tests pass.

---

## 2. Cross-library integration

### 2.1 New families

| case | variants | checksum |
|---|---|---|
| `groebner_fp` | `katsura4_fp`, `cyclic4_fp` (`p=998244353`) | canonical reduced monic basis, terms `coeff@e0,...` |
| `groebner_q` | `katsura3_q`, `cyclic4_q` | same with exact rational coefficients |
| `sym_matrix` | `det_4x4`, `solve_4x4`, `charpoly_4x4` | canonical monic-denominator rational-function signature |
| `int_forms` | `hnf_8x8`, `snf_6x6`, `lll_10x10` | HNF `U A = H`, SNF diagonal, LLL invariants |

- Zym uses F4 for `groebner_fp`; Symbolica uses its `GroebnerBasis` over
  `GrevLexOrder`; SymPy uses `groebner(..., order='grevlex')`.
- All Gröbner checksums match byte-for-byte across zym, Symbolica and SymPy.
- SymPy checks the 4×4 symbolic determinant, solve and characteristic
  polynomial with the same canonical rational-function format.
- SymPy computes HNF/SNF and LLL; LLL compares lattice invariants (determinant,
  size reduction, Lovász, `|det U|`) because reduced bases are not unique.
- Symbolica has no general symbolic-matrix or integer HNF/SNF/LLL API in this
  harness and emits explicit skip records for those variants.

### 2.2 Verification and score

- Full merged suite (`results-p5d1/`):
  - checksums: **1066 records, 216 groups, 0 mismatches, 0 unverified**
  - scorecard: **PASS**, gates **18/18**, flags **0**, leaks **0**,
    `cases_flagged=0`, `max_regression_ratio=0.9024`, `memory_pass=pass`.
- Full isolated best-of-five (`results-p5d1-isolated/`): 40 families ×
  7 tags × 5 fresh processes = **1400 files**, **5170 records, 120 groups,
  0 mismatches, 0 unverified**.
- Per-tag isolated records: zym 600, zym-1t 600, flint 615, sympy 550,
  symengine 655, numpy 495, symbolica 1655.

### 2.3 New-family ratios (isolated best-of-five, `zym-1t / reference`)

| variant | vs Symbolica | vs SymPy |
|---|---:|---:|
| `groebner_fp` cyclic4 | 0.664× | 0.0089× |
| `groebner_fp` katsura4 | 1.508× | 0.0075× |
| `groebner_q` cyclic4 | 1.414× | 0.0203× |
| `groebner_q` katsura3 | 2.237× | 0.0432× |
| `sym_matrix` det | Symbolica N/A | 0.0038× |
| `sym_matrix` solve | Symbolica N/A | 0.0218× |
| `sym_matrix` charpoly | Symbolica N/A | 0.0267× |
| `int_forms` hnf | Symbolica N/A | 0.0167× |
| `int_forms` snf | Symbolica N/A | 0.0471× |
| `int_forms` lll | Symbolica N/A | 0.403× |

Overall isolated `zym-1t / Symbolica` geometric mean over the 71 available
pairs: **0.332×**, with **51/71** pairs faster than Symbolica (baseline p5c1:
0.308×, 49/67). The new Gröbner pairs pull the geomean slightly up because
Symbolica's Gröbner engine is fast on these two systems.

---

## 3. Managed leak audit

`audit_groebner_linalg_leak`: 600 varying calls per operation for
`groebner_basis_expr`, `solve_poly_system_expr`, and
`SymMatrix::{det, solve, inv, charpoly}`.

- Every managed operation reports `base_big_delta = 0`
  (`base_big` before == after; scratch big arena zero).
- Peak RSS **7.1 MB** (`time -v`), under the 64 MB cap.
- The audit is wired into `run_p5ab_memory.sh` and `score_p5ab.py` leak gates.

---

## 4. Gates

| gate | result |
|---|---|
| `cargo fmt --all --check` (+ Symbolica workspace fmt) | **PASS** |
| `cargo check --workspace --all-targets` | **PASS, 0 warnings** |
| `cargo test --workspace` (debug) | **PASS** |
| `cargo test --workspace --release` | **PASS** |
| 8-crate `wasm32-unknown-unknown --no-default-features` | **PASS** |
| `cargo bench --bench p0_arena_intern` | **PASS** |
| `cargo bench --bench p5d_groebner_linalg` | **PASS** |
| Full `cross_bench` + `verify_p5ab.py` | **0 mismatches, 0 unverified** |
| Full 40-family isolated best-of-five | **5170 records, 120 groups, 0 mismatches** |
| `score_p5ab.py` gates | **18/18 PASS**, verdict PASS, 0 flags |
| Managed leak audit | **base_big_delta=0, RSS 7.1 MB** |

Reproduce:

```sh
cargo fmt --all --check
cargo check --workspace --all-targets
cargo test --workspace
cargo test --workspace --release
cargo check --target wasm32-unknown-unknown \
  -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit \
  -p zym-rules -p zym-calculus -p zym-groebner --no-default-features
cargo bench --bench p0_arena_intern
cargo bench --bench p5d_groebner_linalg
cargo run --release --example cross_bench -- --only-case \
  groebner_fp,groebner_q,sym_matrix,int_forms
python3 benchmarks/compare/run_python.py --lib sympy --only-case \
  groebner_fp,groebner_q,sym_matrix,int_forms
P5AB_OUT=benchmarks/compare/results-p5d1 \
  benchmarks/compare/run_p5ab.sh zym
P5AB_OUT=benchmarks/compare/results-p5d1 \
  benchmarks/compare/run_p5ab.sh zym-1t
P5AB_OUT=benchmarks/compare/results-p5d1 \
  benchmarks/compare/run_p5ab.sh refs
P5AB_OUT=benchmarks/compare/results-p5d1-isolated \
  benchmarks/compare/run_p5ab_isolated.sh
P5AB_OUT=benchmarks/compare/results-p5d1 \
  benchmarks/compare/run_p5ab_memory.sh
python3 benchmarks/compare/verify_p5ab.py benchmarks/compare/results-p5d1
python3 benchmarks/compare/verify_p5ab.py \
  benchmarks/compare/results-p5d1-isolated
P5AB_OUT=benchmarks/compare/results-p5d1 \
  benchmarks/compare/check_workspace.sh
python3 benchmarks/compare/score_p5ab.py \
  benchmarks/compare/results-p5d1 benchmarks/compare/results-p5d1-isolated
```
