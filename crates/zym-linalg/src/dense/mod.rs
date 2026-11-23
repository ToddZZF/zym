//! Dense exact linear algebra.

pub mod det;
pub mod matrix;
pub mod rref;
pub mod solve;

#[cfg(not(target_arch = "wasm32"))]
pub use det::GPU_LU_MIN_DIM;
pub use det::{
    det, det_bareiss, det_cofactor, det_modular, det_modular_30, det_modular_59, BAREISS_MAX,
    COFACTOR_MAX, CRT_STABLE_BITS, NMOD_MAT_OPTIMAL_MODULUS_BITS, SIMD_LU_MIN_DIM,
};
pub use matrix::{certify_solution, DenseMatrix};
pub use rref::{rref_fflu, rref_mul, rref_uses_fflu};
pub use solve::{
    solve, solve_cramer, solve_dixon, solve_fflu, solve_multi_mod, CRAMER_MAX, FFLU_MAX,
    MULTI_MOD_PROBE_BATCH,
};
