//! Engine 1: parity, King's property, reciprocal inversion and self-similar
//! reductions.

use zym_core::{Arena, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::util;

use super::special_values as sv;
use super::{
    definite_depth, factors_of, is_neg_inf, is_one_expr, is_pos_inf, is_zero_expr, pi_multiple,
};

pub(crate) fn try_symmetry(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
    depth: usize,
) -> Option<ExprId> {
    if depth > super::MAX_ENGINE_DEPTH {
        return None;
    }
    if let Some(v) = doubling(arena, expr, var, lo, hi) {
        return Some(v);
    }
    if let Some(v) = parity(arena, expr, var, lo, hi, depth) {
        return Some(v);
    }
    if let Some(v) = king(arena, expr, var, lo, hi, depth) {
        return Some(v);
    }
    if let Some(v) = tangent_king(arena, expr, var, lo, hi) {
        return Some(v);
    }
    if let Some(v) = reciprocal(arena, expr, var, lo, hi, depth) {
        return Some(v);
    }
    None
}

fn shifted_image(arena: &Arena, expr: ExprId, var: SymbolId, shift: ExprId) -> ExprId {
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    let x_new = arena.sub(RegionKind::Base, shift, var_expr);
    util::subs_symbol(arena, RegionKind::Base, expr, var, x_new)
}

fn simplify_trig(arena: &Arena, e: ExprId) -> ExprId {
    let mut out = zym_rules::simplify_fast(arena, zym_rules::expand(arena, e));
    out = zym_rules::trigsimp(arena, out);
    out = zym_rules::fu(arena, out);
    out = zym_rules::logcombine(arena, out, zym_core::Assumptions::NONE, true);
    out = zym_rules::together(arena, out);
    out = zym_rules::cancel(arena, out);
    zym_rules::simplify_fast(arena, out)
}

/// `f(-x)`.
fn negate_var(arena: &Arena, expr: ExprId, var: SymbolId) -> ExprId {
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    util::subs_symbol(
        arena,
        RegionKind::Base,
        expr,
        var,
        arena.neg(RegionKind::Base, var_expr),
    )
}

/// Self-similar doubling: `int_0^(pi/2) log(c sin x) dx = -pi/2 log 2 +
/// pi/2 log c`, and the cosine variant.
fn doubling(arena: &Arena, expr: ExprId, var: SymbolId, lo: ExprId, hi: ExprId) -> Option<ExprId> {
    let k = RegionKind::Base;
    if !is_zero_expr(arena, lo) || !super::is_pi_over(arena, hi, 1, 2) {
        return None;
    }
    let mut coeff = (1i128, 1i128);
    let mut log_arg = None;
    for f in factors_of(arena, expr) {
        if arena.fun_kind(f) == Some(FunKind::Log) {
            if log_arg.is_some() {
                return None;
            }
            let ch = arena.children_of(f);
            if ch.len() != 1 {
                return None;
            }
            log_arg = Some(ch[0]);
            continue;
        }
        let r = util::rational(arena, f)?;
        coeff.0 = coeff.0.checked_mul(r.0)?;
        coeff.1 = coeff.1.checked_mul(r.1)?;
    }
    let arg = log_arg?;
    let (kind, scale) = if let Some(kind) = arena.fun_kind(arg) {
        let ch = arena.children_of(arg);
        if ch.len() != 1 || !super::is_sym(arena, ch[0], var) {
            return None;
        }
        (kind, ExprId::ONE)
    } else {
        let mut trig = None;
        let mut scale = ExprId::ONE;
        for f in factors_of(arena, arg) {
            if let Some(kind @ (FunKind::Sin | FunKind::Cos)) = arena.fun_kind(f) {
                let ch = arena.children_of(f);
                if ch.len() != 1 || !super::is_sym(arena, ch[0], var) {
                    return None;
                }
                trig = Some(kind);
            } else if util::free_of(arena, f, var) {
                scale = arena.mul(k, &[scale, f]);
            } else {
                return None;
            }
        }
        (trig?, scale)
    };
    if !matches!(kind, FunKind::Sin | FunKind::Cos) {
        return None;
    }
    let ln2 = sv::ln2(arena);
    let pi = sv::pi(arena);
    let mut value = sv::neg(arena, sv::mul(arena, &[sv::rat(arena, 1, 2), pi, ln2]));
    if kind == FunKind::Sin && !super::is_one_expr(arena, scale) {
        let ls = arena.fun(k, FunKind::Log, &[scale]);
        value = sv::add(
            arena,
            &[value, sv::mul(arena, &[sv::rat(arena, 1, 2), pi, ls])],
        );
    }
    let c = sv::rat(arena, coeff.0, coeff.1);
    Some(sv::mul(arena, &[c, value]))
}

fn parity(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
    depth: usize,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let zero = ExprId::ZERO;
    let (a, infinite) = if is_neg_inf(arena, lo) && is_pos_inf(arena, hi) {
        (arena.const_in_region(k, zym_core::ConstId::Infinity), true)
    } else {
        let (n, d) = util::rational(arena, lo)?;
        if n >= 0 {
            return None;
        }
        let (hn, hd) = util::rational(arena, hi)?;
        // lo == -hi
        if hn * d != -n * hd || hn <= 0 {
            return None;
        }
        (hi, false)
    };
    let fneg = simplify_trig(arena, negate_var(arena, expr, var));
    let diff = simplify_trig(arena, arena.sub(k, fneg, expr));
    if crate::integrate::verify::zero_expr(arena, diff, Some(var)) {
        let upper = if infinite {
            arena.const_in_region(k, zym_core::ConstId::Infinity)
        } else {
            a
        };
        let base = definite_depth(arena, expr, var, zero, upper, depth + 1)?;
        if util::infinity_sign(arena, base).is_some() {
            return None;
        }
        return Some(arena.mul(k, &[arena.int(k, 2), base]));
    }
    let sum = simplify_trig(arena, arena.add(k, &[fneg, expr]));
    if crate::integrate::verify::zero_expr(arena, sum, Some(var)) {
        // Odd: require convergence of the [0, a] half.
        let upper = if infinite {
            arena.const_in_region(k, zym_core::ConstId::Infinity)
        } else {
            a
        };
        let base = definite_depth(arena, expr, var, zero, upper, depth + 1)?;
        if util::infinity_sign(arena, base).is_some() {
            return None;
        }
        return Some(ExprId::ZERO);
    }
    None
}

fn king(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
    depth: usize,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    if super::bound_f64(arena, lo)? >= super::bound_f64(arena, hi)? {
        return None;
    }
    let shift = arena.add(k, &[lo, hi]);
    let image = simplify_trig(arena, shifted_image(arena, expr, var, shift));
    let twice = arena.mul(k, &[arena.int(k, 2), expr]);
    if crate::integrate::verify::zero_expr(arena, arena.sub(k, image, twice), Some(var)) {
        return None;
    }
    let g = simplify_trig(arena, arena.add(k, &[expr, image]));
    if g == arena.add(k, &[expr, image]) && util::free_of(arena, g, var) {
        // constant `g`
        let width = util::div(arena, k, arena.sub(k, hi, lo), arena.int(k, 2));
        return Some(arena.mul(k, &[g, width]));
    }
    if util::free_of(arena, g, var) {
        let width = util::div(arena, k, arena.sub(k, hi, lo), arena.int(k, 2));
        return Some(arena.mul(k, &[g, width]));
    }
    // Only recurse when the King sum made the integrand materially simpler.
    if arena.meta(g).n_ops + 8 > arena.meta(expr).n_ops.saturating_mul(2) {
        return None;
    }
    let inner = definite_depth(arena, g, var, lo, hi, depth + 1)?;
    if util::infinity_sign(arena, inner).is_some() {
        return None;
    }
    Some(arena.mul(k, &[arena.rat(k, 1, 2), inner]))
}

/// `int_0^1 ln(1+x)/(1+x^2) dx = pi/8 ln 2`.
fn tangent_king(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
) -> Option<ExprId> {
    if !is_zero_expr(arena, lo) || !is_one_expr(arena, hi) {
        return None;
    }
    let (num, den) = util::split_fraction(arena, expr);
    let d = crate::dpoly::expr_to_dense(arena, den, var)?;
    if d.len() != 3 || !d[0].is_one(&arena.base_big) || !d[1].is_zero(&arena.base_big) {
        return None;
    }
    if !d[2].is_one(&arena.base_big) {
        return None;
    }
    // numerator = ln(1+x)
    if arena.fun_kind(num) != Some(FunKind::Log) {
        return None;
    }
    let ch = arena.children_of(num);
    if ch.len() != 1 || !super::is_one_plus(arena, ch[0], var) {
        return None;
    }
    let ln2 = sv::ln2(arena);
    let pi = sv::pi(arena);
    Some(sv::mul(arena, &[sv::rat(arena, 1, 8), pi, ln2]))
}

fn reciprocal(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
    depth: usize,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    if !is_zero_expr(arena, lo) || !is_pos_inf(arena, hi) {
        return None;
    }
    // Direct template: 1 / ((1+x^2)(1+x^a)) = pi/4.
    if let Some(v) = one_plus_pair(arena, expr, var) {
        return Some(v);
    }
    // Direct template: ln x / (1+x^2).
    if let Some(v) = ln_over_one_plus_x2(arena, expr, var) {
        return Some(v);
    }
    let var_expr = arena.intern_sym(k, var);
    let inv = util::div(arena, k, ExprId::ONE, var_expr);
    let f_inv = util::subs_symbol(arena, k, expr, var, inv);
    let x2 = arena.pow(k, var_expr, arena.int(k, 2));
    let transformed = util::div(arena, k, f_inv, x2);
    let raw_g = arena.add(k, &[expr, transformed]);
    let g = simplify_trig(arena, raw_g);
    let twice = arena.mul(k, &[arena.int(k, 2), expr]);
    if g == twice || raw_g == twice {
        return None;
    }
    if crate::integrate::verify::zero_expr(arena, g, Some(var)) {
        return Some(ExprId::ZERO);
    }
    if arena.meta(g).n_ops + 8 > arena.meta(expr).n_ops.saturating_mul(2) {
        return None;
    }
    let inner = definite_depth(arena, g, var, ExprId::ZERO, hi, depth + 1)?;
    if util::infinity_sign(arena, inner).is_some() {
        return None;
    }
    Some(arena.mul(k, &[arena.rat(k, 1, 2), inner]))
}

/// `1 + x^p` with an arbitrary exponent.
fn one_plus_power(arena: &Arena, e: ExprId, var: SymbolId) -> Option<ExprId> {
    if arena.op(e) != Op::Add {
        return None;
    }
    let mut exponent = None;
    let mut constant = false;
    let terms: Vec<ExprId> = if arena.op(e) == Op::Add {
        arena.children_of(e).to_vec()
    } else {
        factors_of(arena, e)
    };
    for f in terms {
        if super::is_one_expr(arena, f) {
            constant = true;
            continue;
        }
        let (base, exp) = super::base_exp(arena, f);
        if super::is_sym(arena, base, var) && exponent.is_none() {
            exponent = Some(exp);
        } else {
            return None;
        }
    }
    if constant {
        exponent
    } else {
        None
    }
}

/// `int_0^oo dx / ((1+x^2)(1+x^a)) = pi/4` for any real `a`.
fn one_plus_pair(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let (num, den) = util::split_fraction(arena, expr);
    if !super::is_one_expr(arena, num) {
        return None;
    }
    let factors = factors_of(arena, den);
    if factors.len() != 2 {
        return None;
    }
    let mut has_two = false;
    for f in factors {
        let p = one_plus_power(arena, f, var)?;
        if util::rational(arena, p) == Some((2, 1)) {
            has_two = true;
        }
    }
    if has_two {
        Some(sv::mul(arena, &[sv::rat(arena, 1, 4), sv::pi(arena)]))
    } else {
        None
    }
}
fn ln_over_one_plus_x2(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    // [ln x] / [1+x^2] ; beta engine also handles this, but returning the
    // exact zero here keeps the symbolic symmetry route explicit.
    let (num, den) = util::split_fraction(arena, expr);
    if arena.fun_kind(num) != Some(FunKind::Log) {
        return None;
    }
    let ch = arena.children_of(num);
    if ch.len() != 1 || !super::is_sym(arena, ch[0], var) {
        return None;
    }
    let d = crate::dpoly::expr_to_dense(arena, den, var)?;
    if d.len() == 3
        && d[0].is_one(&arena.base_big)
        && d[1].is_zero(&arena.base_big)
        && d[2].is_one(&arena.base_big)
    {
        return Some(ExprId::ZERO);
    }
    None
}

#[allow(dead_code)]
fn pi_marker(arena: &Arena, e: ExprId) -> Option<(i128, i128)> {
    pi_multiple(arena, e)
}
