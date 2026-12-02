//! High-precision `RootOf` evaluation on top of [`zym_core::mp::evalf_mp`].
//!
//! `zym-core` deliberately has no dependency on polynomial root finding, so
//! the evaluator exposes a hook (`evalf_mp_with_root_eval`). This module
//! supplies the polynomial-aware hook: it converts the `RootOf` polynomial to
//! a dense descending coefficient vector, runs the simultaneous
//! Aberth–Ehrlich solver in `BigFloat`, and selects the deterministic
//! `canonical_root_order` root.

use std::fmt;

use zym_core::mp::{dps_to_prec, BigComplex, BigFloat};
use zym_core::{Arena, ExprId, RegionKind};

use crate::mpoly::MPoly;
use crate::roots::dense_coeffs_in;
use crate::roots_mp::numerical_roots_mp_coeffs;
use crate::Ordering;

/// Failure modes of [`root_approx`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootOfError {
    /// The expression is not an `ExtKind::RootOf` node.
    NotRootOf,
    /// The polynomial is not univariate in its declared variable.
    NotUnivariate,
    /// The polynomial still contains free parameters besides its variable.
    FreeParameters,
    /// The numerical root finder failed.
    Numeric(String),
    /// The requested root index is out of range.
    IndexOutOfRange { index: usize, roots: usize },
}

impl fmt::Display for RootOfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRootOf => write!(f, "expression is not a RootOf node"),
            Self::NotUnivariate => {
                write!(
                    f,
                    "RootOf polynomial is not polynomial/univariate in its variable"
                )
            }
            Self::FreeParameters => {
                write!(
                    f,
                    "RootOf polynomial has free parameters besides its variable"
                )
            }
            Self::Numeric(msg) => write!(f, "numerical root evaluation failed: {msg}"),
            Self::IndexOutOfRange { index, roots } => write!(
                f,
                "RootOf index {index} is out of range for a polynomial with {roots} roots"
            ),
        }
    }
}

impl std::error::Error for RootOfError {}

/// Whether the DAG contains a symbol other than `var`.
fn has_symbol_other_than(arena: &Arena, root: ExprId, var: ExprId) -> bool {
    let target = arena.node(var).payload;
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        let node = arena.node(id);
        if node.op() == zym_core::Op::Sym && node.payload != target {
            return true;
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    false
}

/// The numerically evaluated value of a `RootOf` node.
fn root_value_mp(
    arena: &Arena,
    poly_expr: ExprId,
    var: ExprId,
    index: usize,
    prec_bits: u32,
) -> Result<BigComplex, RootOfError> {
    if has_symbol_other_than(arena, poly_expr, var) {
        return Err(RootOfError::FreeParameters);
    }
    let poly = MPoly::from_dag(arena, poly_expr, &[var], Ordering::Lex)
        .map_err(|_| RootOfError::NotUnivariate)?;
    let dense = dense_coeffs_in(&poly, 0, arena).ok_or(RootOfError::NotUnivariate)?;
    if dense.is_empty() {
        return Err(RootOfError::NotUnivariate);
    }
    let prec = prec_bits.max(53);
    let big = arena.big_for(poly.ctx.region);
    let mut desc: Vec<BigComplex> = Vec::with_capacity(dense.len());
    for &coeff in dense.iter().rev() {
        desc.push(BigComplex::from_real(BigFloat::from_coeff8(
            coeff, big, prec,
        )));
    }
    let roots = numerical_roots_mp_coeffs(&desc, prec, 500, true)
        .map_err(|e| RootOfError::Numeric(format!("{e:?}")))?;
    roots
        .get(index)
        .cloned()
        .ok_or(RootOfError::IndexOutOfRange {
            index,
            roots: roots.len(),
        })
}

/// [`zym_core::evalf_mp`] with `RootOf` numerical evaluation enabled.
///
/// Polynomials that are not univariate over exact rational coefficients (for
/// example a parametric `RootOf(a*x^2 - 1, x, 0)`) are preserved symbolically.
pub fn evalf_mp_full(
    arena: &Arena,
    region: RegionKind,
    root: ExprId,
    prec_bits: u32,
    chop: bool,
) -> ExprId {
    zym_core::mp::evalf_mp_with_root_eval(
        arena,
        region,
        root,
        prec_bits,
        chop,
        &mut |arena, poly, var, index, work| root_value_mp(arena, poly, var, index, work).ok(),
    )
}

/// Numerically evaluates a `RootOf` node to `dps` decimal digits.
///
/// The selected root is the `index`-th element of the deterministic
/// `canonical_root_order` (real roots ascending, then non-real roots by
/// `(re, im)`), exactly matching how `RootOf(poly, var, index)` is built by
/// the solver.
pub fn root_approx(
    arena: &Arena,
    region: RegionKind,
    root_of_expr: ExprId,
    dps: u32,
) -> Result<ExprId, RootOfError> {
    let (poly_expr, var, index) = arena
        .root_of_parts(root_of_expr)
        .ok_or(RootOfError::NotRootOf)?;
    let prec = dps_to_prec(dps.max(1));
    // Evaluate the polynomial at a little extra precision so the published
    // `prec`-bit value retains a small residual.
    let work = prec.saturating_add(64);
    let value = root_value_mp(arena, poly_expr, var, index, work)?;
    Ok(emit_root(arena, region, &value, prec))
}

fn emit_root(arena: &Arena, region: RegionKind, value: &BigComplex, prec: u32) -> ExprId {
    if value.im.is_zero() {
        let re = value.re.round(prec);
        if re.is_zero() {
            return ExprId::ZERO;
        }
        return arena.bigfloat(region, re);
    }
    let re = arena.bigfloat(region, value.re.round(prec));
    let im = arena.bigfloat(region, value.im.round(prec));
    arena.complex_from_parts(region, re, im)
}
