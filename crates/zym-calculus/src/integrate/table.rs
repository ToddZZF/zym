//! Elementary table and the quadratic inverse/root forms.
//!
//! These are the cheapest exact primitives; they run before every heavier
//! engine. The functions are unchanged from the Phase 5C baseline and keep the
//! same branch conventions.

use zym_core::{Arena, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::dpoly::Dense;
use crate::util;

use super::{affine, quadratic};

// ----------------------------------------------------------------------
// Dense polynomial primitives
// ----------------------------------------------------------------------

pub(crate) fn integrate_dense(arena: &Arena, poly: &Dense, var_expr: ExprId) -> ExprId {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let mut terms: Vec<ExprId> = Vec::with_capacity(poly.len());
    for (i, &c) in poly.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        let ce = arena.intern_int(k, c);
        let p = arena.pow(k, var_expr, arena.int(k, (i + 1) as i64));
        terms.push(util::div(
            arena,
            k,
            arena.mul(k, &[ce, p]),
            arena.int(k, (i + 1) as i64),
        ));
    }
    arena.add(k, &terms)
}

pub(crate) fn integrate_poly(arena: &Arena, coeffs: &[ExprId], var_expr: ExprId) -> ExprId {
    let k = RegionKind::Base;
    let mut terms: Vec<ExprId> = Vec::with_capacity(coeffs.len());
    for (i, &c) in coeffs.iter().enumerate() {
        if util::is_zero(arena, c) {
            continue;
        }
        let p = arena.pow(k, var_expr, arena.int(k, (i + 1) as i64));
        terms.push(util::div(
            arena,
            k,
            arena.mul(k, &[c, p]),
            arena.int(k, (i + 1) as i64),
        ));
    }
    arena.add(k, &terms)
}

// ----------------------------------------------------------------------
// Elementary table
// ----------------------------------------------------------------------

pub(crate) fn table(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    var_expr: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    if let Some(coeffs) = util::poly_coeffs(arena, expr, var, var_expr) {
        return Some(integrate_poly(arena, &coeffs, var_expr));
    }
    match arena.op(expr) {
        Op::Pow => {
            let ch = arena.children_of(expr);
            if ch.len() != 2 || !util::free_of(arena, ch[1], var) {
                return None;
            }
            let (n, d) = util::rational(arena, ch[1])?;
            let base = ch[0];
            // `(a x + b)^p`.
            if let Some((a, _b)) = affine(arena, base, var, var_expr) {
                if n == -1 && d == 1 {
                    let log = arena.fun(k, FunKind::Log, &[base]);
                    return Some(util::div(arena, k, log, a));
                }
                let n64 = i64::try_from(n).ok();
                let d64 = i64::try_from(d).ok();
                if d == 1 {
                    let n64 = n64?;
                    let power = arena.pow(k, base, arena.int(k, n64 + 1));
                    let denom = arena.mul(k, &[a, arena.int(k, n64 + 1)]);
                    return Some(util::div(arena, k, power, denom));
                }
                // Rational exponent p = n/d: (a x + b)^(p+1) * d / (a (n+d)).
                let (n64, d64) = (n64?, d64?);
                let new_exp = arena.rat(k, n64 + d64, d64);
                let power = arena.pow(k, base, new_exp);
                let factor = util::div(arena, k, arena.int(k, d64), arena.int(k, n64 + d64));
                let scale = arena.mul(k, &[factor, power]);
                return Some(util::div(arena, k, scale, a));
            }
            // `1 / quadratic`.
            if n == -1 && d == 1 {
                if let Some((aa, bb, cc)) = quadratic(arena, base, var, var_expr) {
                    return integrate_quadratic_recip(arena, aa, bb, cc, var_expr);
                }
            }
            // `1 / sqrt(quadratic)`.
            if n == -1 && d == 2 {
                if let Some((aa, bb, cc)) = quadratic(arena, base, var, var_expr) {
                    return integrate_quadratic_root(arena, aa, bb, cc, var_expr);
                }
            }
            // Powers of sec/csc.
            if let Some(fk) = arena.fun_kind(base) {
                let args = arena.children_of(base);
                if args.len() == 1 {
                    let u = args[0];
                    if let Some((a, _b)) = affine(arena, u, var, var_expr) {
                        if n == 2 && d == 1 {
                            match fk {
                                FunKind::Sec => {
                                    let t = arena.fun(k, FunKind::Tan, &[u]);
                                    return Some(util::div(arena, k, t, a));
                                }
                                FunKind::Csc => {
                                    let t = arena.fun(k, FunKind::Cot, &[u]);
                                    return Some(arena.neg(k, util::div(arena, k, t, a)));
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            None
        }
        Op::Fun => {
            let kind = arena.fun_kind(expr)?;
            let args = arena.children_of(expr);
            if args.len() != 1 {
                return None;
            }
            let u = args[0];
            let (a, _b) = affine(arena, u, var, var_expr)?;
            let neg = |e: ExprId| arena.neg(k, e);
            let scale = |e: ExprId| util::div(arena, k, e, a);
            match kind {
                FunKind::Exp => Some(scale(expr)),
                FunKind::Sin => Some(neg(scale(arena.fun(k, FunKind::Cos, &[u])))),
                FunKind::Cos => Some(scale(arena.fun(k, FunKind::Sin, &[u]))),
                FunKind::Tan => {
                    let l = arena.fun(k, FunKind::Log, &[arena.fun(k, FunKind::Cos, &[u])]);
                    Some(neg(scale(l)))
                }
                FunKind::Cot => {
                    let l = arena.fun(k, FunKind::Log, &[arena.fun(k, FunKind::Sin, &[u])]);
                    Some(scale(l))
                }
                FunKind::Sec => {
                    let s = arena.fun(k, FunKind::Sec, &[u]);
                    let t = arena.fun(k, FunKind::Tan, &[u]);
                    Some(scale(arena.fun(k, FunKind::Log, &[arena.add(k, &[s, t])])))
                }
                FunKind::Csc => {
                    let s = arena.fun(k, FunKind::Csc, &[u]);
                    let t = arena.fun(k, FunKind::Cot, &[u]);
                    Some(neg(scale(arena.fun(
                        k,
                        FunKind::Log,
                        &[arena.sub(k, s, t)],
                    ))))
                }
                FunKind::Sinh => Some(scale(arena.fun(k, FunKind::Cosh, &[u]))),
                FunKind::Cosh => Some(scale(arena.fun(k, FunKind::Sinh, &[u]))),
                FunKind::Tanh => {
                    let l = arena.fun(k, FunKind::Log, &[arena.fun(k, FunKind::Cosh, &[u])]);
                    Some(scale(l))
                }
                FunKind::Log => {
                    let body =
                        arena.sub(k, arena.mul(k, &[u, arena.fun(k, FunKind::Log, &[u])]), u);
                    Some(scale(body))
                }
                FunKind::Atan => {
                    let one_plus = arena.add(k, &[ExprId::ONE, arena.pow(k, u, arena.int(k, 2))]);
                    let log = arena.fun(k, FunKind::Log, &[one_plus]);
                    let body = arena.sub(
                        k,
                        arena.mul(k, &[u, expr]),
                        arena.mul(k, &[arena.rat(k, 1, 2), log]),
                    );
                    Some(scale(body))
                }
                FunKind::Asin => {
                    let root = arena.fun(
                        k,
                        FunKind::Sqrt,
                        &[arena.sub(k, ExprId::ONE, arena.pow(k, u, arena.int(k, 2)))],
                    );
                    let body = arena.add(k, &[arena.mul(k, &[u, expr]), root]);
                    Some(scale(body))
                }
                _ => None,
            }
        }
        Op::Mul => {
            // sec(u) tan(u) and csc(u) cot(u).
            let children = arena.children_of(expr);
            if children.len() == 2 {
                let (k0, k1) = (arena.fun_kind(children[0]), arena.fun_kind(children[1]));
                let pair = match (k0, k1) {
                    (Some(FunKind::Sec), Some(FunKind::Tan))
                    | (Some(FunKind::Tan), Some(FunKind::Sec)) => Some((FunKind::Sec, 1i8)),
                    (Some(FunKind::Csc), Some(FunKind::Cot))
                    | (Some(FunKind::Cot), Some(FunKind::Csc)) => Some((FunKind::Csc, -1i8)),
                    _ => None,
                };
                if let Some((target, sign)) = pair {
                    let u0 = arena.children_of(children[0])[0];
                    let u1 = arena.children_of(children[1])[0];
                    if u0 == u1 {
                        if let Some((a, _)) = affine(arena, u0, var, var_expr) {
                            let val = util::div(arena, k, arena.fun(k, target, &[u0]), a);
                            return Some(if sign < 0 { arena.neg(k, val) } else { val });
                        }
                    }
                }
            }
            None
        }
        _ => None,
    }
}

/// `integral dx / (A x^2 + B x + C)`.
fn integrate_quadratic_recip(
    arena: &Arena,
    aa: ExprId,
    bb: ExprId,
    cc: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let disc = arena.sub(
        k,
        arena.pow(k, bb, arena.int(k, 2)),
        arena.mul(k, &[arena.int(k, 4), aa, cc]),
    );
    let disc = zym_rules::simplify_fast(arena, disc);
    let disc_sign = match util::rational(arena, disc) {
        Some((n, _)) => {
            if n > 0 {
                1
            } else if n < 0 {
                -1
            } else {
                0
            }
        }
        None => {
            if arena.ask(disc, zym_core::Predicate::Positive).is_true() {
                1
            } else if arena.ask(disc, zym_core::Predicate::Negative).is_true() {
                -1
            } else {
                return None;
            }
        }
    };
    let two_a_x_b = arena.add(k, &[arena.mul(k, &[arena.int(k, 2), aa, x]), bb]);
    if disc_sign == 0 {
        return Some(util::div(arena, k, arena.int(k, -2), two_a_x_b));
    }
    let root = arena.fun(k, FunKind::Sqrt, &[arena.fun(k, FunKind::Abs, &[disc])]);
    if disc_sign < 0 {
        let arg = util::div(arena, k, two_a_x_b, root);
        let at = arena.fun(k, FunKind::Atan, &[arg]);
        Some(util::div(
            arena,
            k,
            arena.mul(k, &[arena.int(k, 2), at]),
            root,
        ))
    } else {
        let num = arena.sub(k, two_a_x_b, root);
        let den = arena.add(k, &[two_a_x_b, root]);
        let l = arena.fun(k, FunKind::Log, &[util::div(arena, k, num, den)]);
        Some(util::div(arena, k, l, root))
    }
}

/// `integral dx / sqrt(A x^2 + B x + C)`.
fn integrate_quadratic_root(
    arena: &Arena,
    aa: ExprId,
    bb: ExprId,
    cc: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let a_sign = match util::rational(arena, aa) {
        Some((n, _)) => {
            if n > 0 {
                1
            } else if n < 0 {
                -1
            } else {
                return None;
            }
        }
        None => {
            if arena.ask(aa, zym_core::Predicate::Positive).is_true() {
                1
            } else if arena.ask(aa, zym_core::Predicate::Negative).is_true() {
                -1
            } else {
                return None;
            }
        }
    };
    let disc = arena.sub(
        k,
        arena.pow(k, bb, arena.int(k, 2)),
        arena.mul(k, &[arena.int(k, 4), aa, cc]),
    );
    let disc = zym_rules::simplify_fast(arena, disc);
    let two_a_x_b = arena.add(k, &[arena.mul(k, &[arena.int(k, 2), aa, x]), bb]);
    let q = arena.add(
        k,
        &[
            arena.mul(k, &[aa, arena.pow(k, x, arena.int(k, 2))]),
            arena.mul(k, &[bb, x]),
            cc,
        ],
    );
    if a_sign > 0 {
        let root = arena.fun(k, FunKind::Sqrt, &[arena.mul(k, &[aa, q])]);
        let arg = arena.add(k, &[two_a_x_b, arena.mul(k, &[arena.int(k, 2), root])]);
        let l = arena.fun(k, FunKind::Log, &[arg]);
        Some(util::div(arena, k, l, arena.fun(k, FunKind::Sqrt, &[aa])))
    } else {
        let disc_positive = match util::rational(arena, disc) {
            Some((n, _)) => n > 0,
            None => arena.ask(disc, zym_core::Predicate::Positive).is_true(),
        };
        if !disc_positive {
            return None;
        }
        let root = arena.fun(k, FunKind::Sqrt, &[disc]);
        let arg = util::div(arena, k, two_a_x_b, root);
        let as_val = arena.fun(k, FunKind::Asin, &[arg]);
        let scale = arena.fun(k, FunKind::Sqrt, &[arena.neg(k, aa)]);
        Some(arena.neg(k, util::div(arena, k, as_val, scale)))
    }
}
