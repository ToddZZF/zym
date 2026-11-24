//! Canonical inert nodes: the honest "no closed form" answers.
//!
//! Layouts follow the core conventions:
//!
//! * `Integral(body, var[, lo, hi])`
//! * `Limit(body, var, point)` with the direction in `sub`
//! * `Sum(body, var, lo, hi)`
//! * `Order(arg)`

use zym_core::{Arena, ExprId, ExtKind, ExtNode, RegionKind, SymbolId};

use crate::Direction;

/// Inert `Limit(body, var, point)` node.
pub(crate) fn inert_limit(
    arena: &Arena,
    kind: RegionKind,
    body: ExprId,
    var: SymbolId,
    point: ExprId,
    dir: Direction,
) -> ExprId {
    let var_expr = arena.intern_sym(kind, var);
    let ext = ExtNode::new(ExtKind::Limit, dir.code(), 0, 0);
    arena.intern_ext(kind, ext, &[body, var_expr, point])
}

/// Inert `Integral(body, var)` (indefinite) or `Integral(body, var, lo, hi)`
/// (definite) node.
pub(crate) fn inert_integral(
    arena: &Arena,
    kind: RegionKind,
    body: ExprId,
    var: SymbolId,
    bounds: Option<(ExprId, ExprId)>,
) -> ExprId {
    let var_expr = arena.intern_sym(kind, var);
    let ext = ExtNode::new(ExtKind::Integral, 0, 0, 0);
    match bounds {
        Some((lo, hi)) => arena.intern_ext(kind, ext, &[body, var_expr, lo, hi]),
        None => arena.intern_ext(kind, ext, &[body, var_expr]),
    }
}

/// Inert `Sum(body, var, lo, hi)` node.
pub(crate) fn inert_sum(
    arena: &Arena,
    kind: RegionKind,
    body: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
) -> ExprId {
    let var_expr = arena.intern_sym(kind, var);
    let ext = ExtNode::new(ExtKind::Sum, 0, 0, 0);
    arena.intern_ext(kind, ext, &[body, var_expr, lo, hi])
}

/// `Order(arg)` term.
pub(crate) fn order_term(arena: &Arena, kind: RegionKind, arg: ExprId) -> ExprId {
    let ext = ExtNode::new(ExtKind::Order, 0, 0, 0);
    arena.intern_ext(kind, ext, &[arg])
}
