//! Engine 4: Fourier-rational residues, Dirichlet sinc and Frullani integrals.

use zym_core::{Arena, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::util;

use super::special_values as sv;
use super::{affine, base_exp, factors_of, is_pos_inf, is_zero_expr};

pub(crate) fn try_contour(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
    depth: usize,
) -> Option<ExprId> {
    let _ = depth;
    if !is_zero_expr(arena, lo) || !is_pos_inf(arena, hi) {
        return None;
    }
    if let Some(v) = fourier(arena, expr, var) {
        return Some(v);
    }
    if let Some(v) = sinc(arena, expr, var) {
        return Some(v);
    }
    if let Some(v) = frullani(arena, expr, var) {
        return Some(v);
    }
    None
}

fn positive_affine(arena: &Arena, e: ExprId, var: SymbolId) -> Option<(ExprId, ExprId)> {
    let (a, b) = affine(arena, e, var, arena.intern_sym(RegionKind::Base, var))?;
    if !is_zero_expr(arena, b) || !super::is_positive(arena, a)? {
        return None;
    }
    Some((a, b))
}

/// Denominator `(x^2 + b^2)^q`.
fn quad_den(arena: &Arena, den: ExprId, var: SymbolId) -> Option<(ExprId, i64, ExprId)> {
    let (base, q) = if arena.op(den) == Op::Pow {
        let ch = arena.children_of(den);
        if ch.len() != 2 {
            return None;
        }
        (ch[0], util::int_value(arena, ch[1])?)
    } else {
        (den, 1)
    };
    if q < 1 || q > 2 {
        return None;
    }
    let d = crate::dpoly::expr_to_dense(arena, base, var)?;
    if d.len() != 3
        || !d[2].is_one(&arena.base_big)
        || !d[1].is_zero(&arena.base_big)
        || !d[0].is_positive(&arena.base_big)
    {
        return None;
    }
    let b2 = arena.intern_int(RegionKind::Base, d[0]);
    Some((b2, q, base))
}

fn fourier(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let (num, den) = util::split_fraction(arena, expr);
    let (b2, q, _base) = quad_den(arena, den, var)?;
    let b = arena.fun(k, FunKind::Sqrt, &[b2]);
    let mut coeff = (1i128, 1i128);
    let mut trig: Option<(FunKind, ExprId)> = None;
    let mut x_factor = false;
    for f in factors_of(arena, num) {
        if let Some(kind) = arena.fun_kind(f) {
            if matches!(kind, FunKind::Sin | FunKind::Cos) {
                if trig.is_some() {
                    return None;
                }
                let ch = arena.children_of(f);
                if ch.len() != 1 {
                    return None;
                }
                trig = Some((kind, ch[0]));
                continue;
            }
            return None;
        }
        let (base, _exp) = base_exp(arena, f);
        if super::is_sym(arena, base, var) {
            if x_factor {
                return None;
            }
            x_factor = true;
            continue;
        }
        let r = util::rational(arena, f)?;
        coeff.0 = coeff.0.checked_mul(r.0)?;
        coeff.1 = coeff.1.checked_mul(r.1)?;
    }
    let (kind, arg) = trig?;
    let (a, _) = positive_affine(arena, arg, var)?;
    let scale = sv::rat(arena, coeff.0, coeff.1);
    let pi = sv::pi(arena);
    let expo = sv::mul(arena, &[sv::neg(arena, b), a]);
    let e = arena.fun(k, FunKind::Exp, &[expo]);
    let value = match (kind, x_factor, q) {
        (FunKind::Cos, false, 1) => {
            // pi/(2b) e^(-ab)
            sv::div(
                arena,
                sv::mul(arena, &[pi, e]),
                sv::mul(arena, &[sv::rat(arena, 2, 1), b]),
            )
        }
        (FunKind::Sin, true, 1) => {
            // pi/2 e^(-ab)
            sv::mul(arena, &[sv::rat(arena, 1, 2), pi, e])
        }
        (FunKind::Cos, false, 2) => {
            // pi/(4 b^3) (1+ab) e^(-ab)
            let pre = sv::div(
                arena,
                sv::mul(
                    arena,
                    &[
                        pi,
                        sv::add(arena, &[sv::rat(arena, 1, 1), sv::mul(arena, &[a, b])]),
                    ],
                ),
                sv::mul(arena, &[sv::rat(arena, 4, 1), sv::pow(arena, b, 3)]),
            );
            sv::mul(arena, &[pre, e])
        }
        _ => return None,
    };
    Some(sv::mul(arena, &[scale, value]))
}

fn sinc(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let (num, den) = util::split_fraction(arena, expr);
    // denominator x or x^2
    let d = crate::dpoly::expr_to_dense(arena, den, var)?;
    let den_pow = if d.len() == 2 && d[0].is_zero(&arena.base_big) && d[1].is_one(&arena.base_big) {
        1
    } else if d.len() == 3
        && d[0].is_zero(&arena.base_big)
        && d[1].is_zero(&arena.base_big)
        && d[2].is_one(&arena.base_big)
    {
        2
    } else {
        return None;
    };
    // numerator sin(a x) or sin^2(a x)
    let mut a: Option<ExprId> = None;
    let mut power = 1i64;
    let mut coeff = (1i128, 1i128);
    for f in factors_of(arena, num) {
        if arena.fun_kind(f) == Some(FunKind::Sin) {
            if a.is_some() {
                return None;
            }
            let ch = arena.children_of(f);
            if ch.len() != 1 {
                return None;
            }
            let (coef, _) = positive_affine(arena, ch[0], var)?;
            a = Some(coef);
            continue;
        }
        let (base, exp) = base_exp(arena, f);
        if arena.fun_kind(base) == Some(FunKind::Sin) {
            if a.is_some() {
                return None;
            }
            let ch = arena.children_of(base);
            if ch.len() != 1 {
                return None;
            }
            power = util::int_value(arena, exp)?;
            let (coef, _) = positive_affine(arena, ch[0], var)?;
            a = Some(coef);
            continue;
        }
        let r = util::rational(arena, f)?;
        coeff.0 = coeff.0.checked_mul(r.0)?;
        coeff.1 = coeff.1.checked_mul(r.1)?;
    }
    let a = a?;
    let value = match (den_pow, power) {
        (1, 1) => {
            // pi/2 sgn(a)
            sv::mul(arena, &[sv::rat(arena, 1, 2), sv::pi(arena)])
        }
        (2, 2) => {
            // pi/2 |a|
            sv::mul(arena, &[sv::rat(arena, 1, 2), sv::pi(arena), a])
        }
        _ => return None,
    };
    let c = sv::rat(arena, coeff.0, coeff.1);
    let _ = k;
    Some(sv::mul(arena, &[c, value]))
}

fn frullani(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let (num, den) = util::split_fraction(arena, expr);
    if !super::is_sym(arena, den, var) {
        return None;
    }
    let terms: Vec<ExprId> = if arena.op(num) == Op::Add {
        arena.children_of(num).to_vec()
    } else {
        vec![num]
    };
    if terms.len() != 2 {
        return None;
    }
    let mut exponentials: Vec<(i128, ExprId)> = Vec::new();
    let mut atans: Vec<(i128, ExprId)> = Vec::new();
    for t in terms {
        let mut sign = 1i128;
        let mut atom = None;
        for f in factors_of(arena, t) {
            if arena.fun_kind(f) == Some(FunKind::Exp) {
                atom = Some(('e', f));
                continue;
            }
            if arena.fun_kind(f) == Some(FunKind::Atan) {
                atom = Some(('a', f));
                continue;
            }
            let (n, d) = util::rational(arena, f)?;
            if n == -1 && d == 1 {
                sign = -sign;
            } else if n == 1 && d == 1 {
                // unit
            } else {
                return None;
            }
        }
        let (kind, atom) = atom?;
        let ch = arena.children_of(atom);
        if ch.len() != 1 {
            return None;
        }
        let (slope, konst) = affine(arena, ch[0], var, arena.intern_sym(RegionKind::Base, var))?;
        if !is_zero_expr(arena, konst) {
            return None;
        }
        let (sn, sd) = util::rational(arena, slope)?;
        if sd != 1 || sn == 0 {
            return None;
        }
        let a = if kind == 'e' {
            if sn >= 0 {
                return None; // need exp(-a x)
            }
            sv::rat(arena, -sn, 1)
        } else {
            if sn <= 0 {
                return None;
            }
            sv::rat(arena, sn, 1)
        };
        if kind == 'e' {
            exponentials.push((sign, a));
        } else {
            atans.push((sign, a));
        }
    }
    if exponentials.len() == 2 && atans.is_empty() {
        let (s0, a) = exponentials[0];
        let (s1, b) = exponentials[1];
        if s0 == 1 && s1 == -1 {
            return Some(arena.fun(k, FunKind::Log, &[sv::div(arena, b, a)]));
        }
        if s0 == -1 && s1 == 1 {
            return Some(arena.fun(k, FunKind::Log, &[sv::div(arena, a, b)]));
        }
    }
    if atans.len() == 2 && exponentials.is_empty() {
        let (s0, a) = atans[0];
        let (s1, b) = atans[1];
        let ln = if s0 == 1 && s1 == -1 {
            arena.fun(k, FunKind::Log, &[sv::div(arena, a, b)])
        } else if s0 == -1 && s1 == 1 {
            arena.fun(k, FunKind::Log, &[sv::div(arena, b, a)])
        } else {
            return None;
        };
        return Some(sv::mul(arena, &[sv::rat(arena, 1, 2), sv::pi(arena), ln]));
    }
    None
}
