//! Zym polynomial engine: bit-packed multivariate monomials, Johnson heap
//! multiplication, dense array scatter-add, and DAG conversion.

pub mod ctx;
pub mod div;
pub mod evalf;
pub mod fft;
pub mod monomial;
pub mod mpoly;
pub mod mul;
pub mod resultant;
pub mod roots;
pub mod roots_mp;

pub use ctx::{MPolyCtx, Ordering, BIT_WIDTHS, MPOLY_MIN_BITS};
pub use div::{
    normalize_monic, univar_gcd_dense_mod, univariate_divrem, univariate_divrem_in_var,
    univariate_gcd, univariate_gcd_in_var,
};
pub use evalf::{evalf_mp_full, root_approx, RootOfError};
pub use monomial::{
    monomial_add, monomial_add_into, monomial_cmp, monomial_divides, monomial_max,
    monomial_max_into, monomial_min, monomial_min_into, monomial_mul_ui_into, monomial_overflows,
    monomial_sub, monomial_sub_into,
};
pub use mpoly::{add_polys, add_polys_nmod, MPoly, NmodMPoly, PolyError};
pub use mul::{
    array_eligible, array_eligible_nmod, kronecker_prime, lex_sliced_eligible, max_dense_volume,
    mul, mul_array, mul_array_nmod, mul_johnson, mul_johnson_nmod, mul_johnson_threaded,
    mul_johnson_threaded_nmod, mul_mod_image, mul_naive, mul_naive_nmod, mul_nmod, NmodMulBackend,
    MAX_ARRAY_SIZE, MAX_DENSE_BYTES, MAX_DENSE_VOLUME_DEG_ORDER, MAX_DENSE_VOLUME_LEX,
    MAX_KRONECKER_FILL, MAX_KRONECKER_VOLUME, MAX_LEX_SIZE, SPARSE_BACKEND_MIN_PAIRS,
};
pub use resultant::{discriminant, resultant, resultant_univariate, subresultants};
pub use roots::{
    closed_form_roots, isolate_real_roots, numerical_roots, refine_root_interval,
    root_of_node_with_var, PolyRoot,
};
pub use roots_mp::{numerical_roots_mp, numerical_roots_mp_coeffs};
