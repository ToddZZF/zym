//! Zym factorization engine.
//!
//! * [`nmod_ops`] / [`zpoly`] — polynomial arithmetic helpers shared by the
//!   modular algorithms (evaluation, interpolation, content, derivatives).
//! * [`gcd_info`] — the per-variable SoA "gcd info" record (min/max exponents,
//!   essential variables, deflation strides, density/cost estimates).
//! * [`gcd_dispatch`] — FLINT's six-stage fast-path filter and the public
//!   `gcd` entry points.
//! * [`brown`] — dense Brown modular GCD (`Z_p` recursion + `Z` CRT with
//!   height-based early termination).
//! * [`zippel`] — sparse Zippel interpolation GCD with support locking.
//! * [`factor`] — Yun squarefree factorization and the canonical
//!   [`Factorization`] / [`NmodFactorization`] output records.
//! * [`factor_fp`] — univariate `F_p[x]` irreducible factorization
//!   (squarefree → DDF → Cantor–Zassenhaus).
//! * [`factor_z`] — univariate `Z[x]` irreducible factorization
//!   (Hensel lifting + Zassenhaus / van Hoeij recombination).
//! * [`factor_mpoly`] — multivariate `Z[x_1, ..., x_n]` factorization.
//! * [`hensel`] — two-factor and multi-factor Hensel lifting.
//! * [`roots`] — factorization-backed exact/numerical roots.

mod bgcd;
pub mod brown;
mod dense_mod;
pub mod factor;
pub mod factor_fp;
pub mod factor_mpoly;
pub mod factor_z;
pub mod gcd_dispatch;
pub mod gcd_info;
pub mod hensel;
pub mod heuristic;
mod modular_factor;
mod nmod_lift;
pub mod nmod_ops;
pub mod roots;
pub mod zippel;
pub mod zpoly;

pub use factor::{factor_squarefree, Factorization, NmodFactorization, SquarefreeFactors};
pub use factor_fp::factor_univariate_nmod;
pub use factor_mpoly::{factor_multivariate_z, FactorExt};
pub use factor_z::factor_univariate_z;
pub use gcd_dispatch::{
    gcd, gcd_brown, gcd_brown_nmod, gcd_nmod, gcd_with_info, gcd_zippel, gcd_zippel_nmod,
    GcdAlgorithm, GcdOutcome,
};
pub use gcd_info::{
    content_and_pp, deflate_mpoly, deflate_nmod, inflate_mpoly, inflate_nmod, ContentPp, Deflation,
    GcdInfo,
};
pub use hensel::{
    hensel_lift_multivariate, hensel_lift_univariate, hlift_quartic2, HenselLiftError,
};
pub use roots::{roots, roots_univariate_factored, PolyRoot};
