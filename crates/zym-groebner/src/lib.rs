//! `zym-groebner`: Gröbner bases over `Q` and `F_p`, F4, FGLM, zero-dimensional
//! polynomial-system solving, and the arena `ExprId` bridge.

pub mod buchberger;
pub mod expr;
pub mod f4;
mod f4_fast;
mod f4_q_fast;
pub mod fglm;
pub mod monomial;
pub mod poly;
pub mod solve;

pub use buchberger::{
    buchberger, eliminate, groebner_basis_fp, groebner_basis_q, ideal_membership,
    ideal_membership_in, normal_form, normal_form_in,
};
pub use expr::{
    eliminate_expr, expr_ideal_is_zero_dimensional, groebner_basis_expr, groebner_basis_expr_fp,
    groebner_basis_expr_fp_with_vars, groebner_basis_expr_with_vars, ideal_membership_expr,
    normal_form_expr, solve_poly_system_expr, GroebnerError,
};
pub use f4::{groebner_basis_f4_fp, groebner_basis_fp_f4};

/// Selects the F_p Gröbner engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Buchberger,
    F4,
}

/// Runs the selected F_p engine; both produce the identical reduced basis.
pub fn groebner_basis_fp_with_engine(gens: &[Poly<FpField>], engine: Engine) -> Vec<Poly<FpField>> {
    match engine {
        Engine::Buchberger => buchberger(gens),
        Engine::F4 => groebner_basis_f4_fp(gens),
    }
}
pub use fglm::{fglm, fglm_to_lex, is_zero_dimensional, zero_dimensional_bounds, FglmError};
pub use monomial::MonomialOrder;
pub use poly::{Field, FpField, Pair, Poly, QField, Term};
pub use solve::{
    solve_polynomial_system, solve_polynomial_system_auto, solve_with_gens, SolveStatus,
};
