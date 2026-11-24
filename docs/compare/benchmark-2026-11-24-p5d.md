# Phase 5D — `zym-groebner` and `zym-linalg` symbolic / integer normal forms (`p5d`)

- **Report date:** 2026-11-24
- **Baseline:** Phase 5C.1 (`8bdb0f5`, `docs/compare/benchmark-2026-11-24-p5c1.md`)
- **Branch:** `main` (working tree; no commit created for this phase)
- **New crate:** `crates/zym-groebner`
- **Extended crate:** `crates/zym-linalg` (`symbolic`, `int_forms`, `modular_sparse`)
- **Hard invariant:** `crates/zym-core/` was **not modified** (verified with
  `git diff --stat crates/zym-core`).

---

## 1. Architecture

### 1.1 `zym-groebner`

| module | contents |
|---|---|
| `monomial` | `MonomialOrder::{Lex, GrLex, GRevLex, Block{first_k}}`, dense exponent vectors, divisibility, `lcm`, pure-power detection. `GRevLex` is the default. |
| `poly` | Sparse `Poly<F: Field>` with order-aware term lists. `FpField` (prime `u64`) and `QField` (`BigVal`). Over `Q`, Buchberger/F4 keep a **primitive integer** internal form (`gcd = 1`, positive leading coefficient); the output basis is normalized monic with rational coefficients. |
| `buchberger` | Reduced Buchberger with Gebauer–Möller product + chain criteria, sugar-ordered critical pairs, full interreduction, monic canonical output. Also `normal_form(f, basis, order)`, `ideal_membership(f, gens, order)`, and `eliminate` via a product/block order. `normal_form_in` / `ideal_membership_in` are order-carrying conveniences. |
| `f4` | F4 over `F_p`: minimum-sugar batch selection, symbolic preprocessing to the Macaulay-style matrix, and sparse row-echelon reduction through `zym_linalg::modular_sparse::sparse_echelon_mod`. Output is identical to Buchberger. |
| `fglm` | FGLM `GRevLex → Lex` conversion for zero-dimensional ideals using a target-order monomial heap, normal-form coordinates and incremental exact echelon tests. |
| `solve` | `GRevLex` basis → zero-dimensionality check → FGLM `Lex` → triangular back-substitution. Rational univariate coefficients are factored by `zym-factor` (rational roots, quadratic/cubic/quartic radicals, `RootOf`); linear/quadratic equations with symbolic coefficients use exact expression arithmetic. Statuses: `Inconsistent`, `PositiveDimensional`, `ZeroDimensional(solutions)`, `Unsupported`. |
| `expr` | Arena bridge: `groebner_basis_expr`, `normal_form_expr`, `ideal_membership_expr`, `eliminate_expr`, `solve_poly_system_expr`. Every call copies inputs into a thread-local private arena and copies only the final expressions back into the caller's base region. |

`Engine::{Buchberger, F4}` and `groebner_basis_fp_with_engine` provide explicit
F_p engine selection; both produce the same reduced basis.

### 1.2 `zym-linalg`

- `symbolic`: `SymMatrix` (row-major `ExprId` entries) with
  `det`, `rref`, `solve`, `inv`, `nullspace`, `charpoly`, `charpoly_coeffs`,
  plus `simplify_rational_expr` / `is_zero_rational_expr` for exact identity
  checks.
  - Entries are converted to exact rational functions over `Q` (pairs of
    `MPoly` with `Coeff8` coefficients); each operation cancels with
    `zym_factor::gcd`.
  - `det`: closed forms for `n <= 3`, fraction-free Bareiss for `n > 3`.
  - `charpoly`: Faddeev–LeVerrier (division-free apart from exact integer
    scalar division).
  - Non-rational entries (e.g. `sin(x)`) fall back to structural `ExprId`
    arithmetic and a division-free Faddeev characteristic polynomial.
  - All work happens in a private arena; caller `base_big` is untouched.
- `int_forms`: `IntMatrix` over arbitrary-precision `malachite-nz` integers.
  - `hnf`: row HNF, `H = U A`, positive pivots, zeros below pivots, entries
    above pivots reduced into `[0, pivot)`, `|det U| = 1`.
  - `snf`: `S = U A V`, diagonal `S`, non-negative entries,
    `d_i | d_{i+1}`, both transforms unimodular.
  - `lll` / `lll_with_delta`: exact rational Gram–Schmidt with `BigVal`, default
    `δ = 3/4`, configurable `δ ∈ (1/4, 1)`, returns `B'` and unimodular `U`
    with `B' = U B`.
- `modular_sparse`: reusable sparse `F_p` row-echelon kernel
  (`sparse_echelon_mod`) shared with F4.

---

## 2. Verification

New tests:

- **`zym-groebner`** (`tests/groebner_suite.rs`, 26 tests):
  - Twisted cubic, circle–hyperbola, Katsura-3, Katsura-4 and Cyclic-4 over
    both `Q` and `F_p`.
  - Every output basis is monic, fully interreduced, and every S-polynomial
    reduces to zero.
  - F4 and Buchberger produce identical reduced bases on all classic ideals
    (including Katsura-4 and Cyclic-4).
  - FGLM `GRevLex → Lex` equals direct `Lex` Buchberger over `Q` and `F_p`
    (circle–hyperbola, Katsura-3).
  - `normal_form` / `ideal_membership` / `eliminate` invariants; the
    circle–hyperbola elimination ideal is exactly `y^4 - y^2 + 1`.
  - Solver statuses through `solve_polynomial_system(polys, vars, arena)`:
    inconsistent `x-1, x-2`; positive-dimensional `x*y` and Cyclic-4;
    0-dimensional unit-circle, sum/product, circle–hyperbola and Katsura-3
    systems; exact rational systems verified by exact substitution; `x^2=2,
    y^2=3` radical solutions verified by substitution and exact cancellation.
  - ExprId bridge: basis size/membership, F_p basis, solver, and a 200-call
    `base_big_delta == 0` loop.
- **`zym-linalg`**:
  - `tests/symbolic_suite.rs` (8 tests): 2×2/3×3 closed-form determinants,
    4×4 Bareiss against exact integer cofactor expansion, a 4×4
    symbolic-parameter matrix with `A A^{-1} = I` and
    `det(A)·det(A^{-1}) = 1`, `rref` identity, `A x = b`, nullspace,
    characteristic polynomial, Cayley–Hamilton for 2×2, 3×3 and 5×5
    parameter matrices, and a 200-call `base_big_delta == 0` loop over
    `det`/`solve`/`charpoly`/`rref`.
  - `tests/int_forms_suite.rs` (6 tests): HNF/SNF invariants on square,
    rectangular and rank-deficient matrices; LLL size-reduction and Lovász
    conditions on ill-conditioned knapsack lattices; `B' = U B`,
    `|det U| = 1`; δ validation and dependent-basis rejection.
  - `tests/modular_sparse_suite.rs` (2 tests): sparse echelon shape and
    unit-pivot invariants.

Workspace gates:

| gate | result |
|---|---|
| `cargo fmt --all --check` | **PASS** |
| `cargo check --workspace --all-targets` | **PASS, 0 warnings** |
| `cargo test --workspace` (debug) | **PASS** |
| `cargo test --workspace --release` | **PASS** |
| 8-crate `wasm32-unknown-unknown --no-default-features` (`zym-core`, `zym-poly`, `zym-factor`, `zym-linalg`, `zym-jit`, `zym-rules`, `zym-calculus`, `zym-groebner`) | **PASS** |
| `cargo bench --bench p0_arena_intern` | **PASS** |
| `cargo bench --bench p5d_groebner_linalg` | **PASS** |

---

## 3. Microbenchmark numbers

Host: AMD Ryzen 7 8845H (8C/16T), WSL2 Linux 6.18.58.1, Rust 1.100.0,
release profile `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`.
Best of three, µs/iteration.

| case | µs/iter |
|---|---:|
| `groebner_fp` Buchberger Katsura-4 | 2332.5 |
| `groebner_fp` F4 Katsura-4 | **1604.7** |
| `groebner_fp` Buchberger Cyclic-4 | **40.9** |
| `groebner_fp` F4 Cyclic-4 | 51.6 |
| `groebner_q` Katsura-3 | 228.5 |
| `groebner_q` Cyclic-4 | 43.2 |
| FGLM Katsura-3 `GRevLex→Lex` | 119.4 |
| FGLM Katsura-4 `GRevLex→Lex` | 8645.5 |
| FGLM Cyclic-3 `GRevLex→Lex` | 8.4 |
| FGLM Cyclic-4 (N/A: positive-dimensional) | 0.020 |
| `SymMatrix` 4×4 `det` | 48.5 |
| `SymMatrix` 4×4 `solve` | 537.3 |
| `SymMatrix` 4×4 `charpoly` | 231.0 |
| `int_forms` 8×8 `hnf` | 85.6 |
| `int_forms` 6×6 `snf` | 9.0 |
| `int_forms` 10×10 `lll` | 27.6 |

Notes:

- F4 is about 1.45× faster than Buchberger on Katsura-4; Buchberger remains faster
  on the small Cyclic-4 example. Both produce identical reduced bases.
- Cyclic-4 is positive-dimensional (its reduced leading ideal has no pure power
  for every variable), so a `GRevLex → Lex` FGLM conversion does not exist.
  This is an impossibility (the quotient algebra is infinite-dimensional),
  not a skipped measurement. The benchmark records the exact dimension-check
  rejection (20 ns), adds a valid **Cyclic-3** `GRevLex→Lex` conversion
  (8.4 µs), and adds Katsura-4 for a larger zero-dimensional conversion.
- The 10×10 LLL transform has `|det U| = 1`, as printed by the benchmark.

---

## 4. Reproduce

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
```
