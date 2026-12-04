//! Generalized LIATE integration by parts and cyclic exp/trig forms.
//!
//! Beyond the Phase 5C `polynomial * elementary` pattern this engine accepts
//! arbitrary integrable partners, so `log(x^2 + 1)`, `x asin(x)`, `log(x)/x^2`
//! and `(x^3 + x) atan(x)` all route through the same `u dv` decomposition.
//! Products `P(x) e^(a x) sin(b x)` (and the hyperbolic variants) are integrated
//! directly by solving the polynomial recurrence `S' + (a + i b) S = P`.

use zym_core::{Arena, BigArena, Coeff8, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::dpoly::{self, Dense};
use crate::util;

use super::verify;
use super::{affine, integrate_local, MAX_IBP_DEPTH};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpecialKind {
    ExpTrig,
    Inverse,
}

/// LIATE ordering: inverse functions and logarithms are `u`, exponential and
/// trigonometric functions are `dv`.
fn special_kind(arena: &Arena, f: ExprId) -> Option<SpecialKind> {
    match arena.op(f) {
        Op::Fun => match arena.fun_kind(f)? {
            FunKind::Exp
            | FunKind::Sin
            | FunKind::Cos
            | FunKind::Sinh
            | FunKind::Cosh
            | FunKind::Tanh => Some(SpecialKind::ExpTrig),
            FunKind::Log | FunKind::Atan | FunKind::Asin => Some(SpecialKind::Inverse),
            _ => None,
        },
        Op::Pow => {
            let ch = arena.children_of(f);
            if ch.len() != 2 {
                return None;
            }
            let base_kind = arena.fun_kind(ch[0])?;
            if !matches!(base_kind, FunKind::Log | FunKind::Atan | FunKind::Asin) {
                return None;
            }
            let n = util::int_value(arena, ch[1])?;
            if n >= 1 {
                Some(SpecialKind::Inverse)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Cheap structural predicate for the early LIATE attempt: exactly one
/// inverse/log factor whose partner is rational or polynomial.
pub(crate) fn should_try_early(arena: &Arena, expr: ExprId, var: SymbolId) -> bool {
    let expanded = zym_rules::expand(arena, expr);
    let factors: Vec<ExprId> = if arena.op(expanded) == Op::Mul {
        arena.children_of(expanded).to_vec()
    } else {
        vec![expanded]
    };
    let mut inverse: Option<ExprId> = None;
    let mut rest: Vec<ExprId> = Vec::new();
    for &f in &factors {
        match special_kind(arena, f) {
            Some(SpecialKind::Inverse) => {
                if inverse.is_some() {
                    return false;
                }
                inverse = Some(f);
            }
            Some(SpecialKind::ExpTrig) => return false,
            None => rest.push(f),
        }
    }
    let Some(inverse) = inverse else {
        return false;
    };
    if rest.is_empty() {
        // Bare inverse function: only when its argument is rational/polynomial.
        let arg = if arena.op(inverse) == Op::Fun {
            arena.children_of(inverse).first().copied()
        } else {
            let ch = arena.children_of(inverse);
            if ch.len() == 2 {
                arena.children_of(ch[0]).first().copied()
            } else {
                None
            }
        };
        return arg.is_some_and(|a| dpoly::expr_to_dense(arena, a, var).is_some());
    }
    let partner = arena.mul(RegionKind::Base, &rest);
    let (num, den) = util::split_fraction(arena, partner);
    let ok = dpoly::expr_to_dense(arena, num, var).is_some()
        && dpoly::expr_to_dense(arena, den, var).is_some();
    ok
}

pub(crate) fn integrate_parts(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    let _stage = zym_core::stage::timer("calc_integrate_ibp");
    if depth > MAX_IBP_DEPTH {
        return None;
    }
    let k = RegionKind::Base;
    let expanded = zym_rules::expand(arena, expr);
    if arena.op(expanded) == Op::Add && expanded != expr {
        return integrate_local(arena, expanded, var, depth + 1);
    }
    let factors: Vec<ExprId> = if arena.op(expanded) == Op::Mul {
        arena.children_of(expanded).to_vec()
    } else {
        vec![expanded]
    };
    if let Some(v) = cyclic_exp_trig_poly(arena, &factors, var) {
        let v = verify::tidy(arena, v, var);
        if verify::certify(arena, expr, v, var) {
            return Some(v);
        }
    }
    if let Some(v) = exp_hyperbolic_poly(arena, &factors, var) {
        let v = verify::tidy(arena, v, var);
        if verify::certify(arena, expr, v, var) {
            return Some(v);
        }
    }
    if factors.len() == 1 {
        if special_kind(arena, factors[0]) == Some(SpecialKind::Inverse) {
            if let Some(v) = try_parts(arena, expr, factors[0], ExprId::ONE, var, depth) {
                return Some(v);
            }
        }
    }
    let mut specials: Vec<(ExprId, SpecialKind)> = Vec::new();
    let mut rest: Vec<ExprId> = Vec::new();
    for &f in &factors {
        if let Some(kind) = special_kind(arena, f) {
            specials.push((f, kind));
        } else {
            rest.push(f);
        }
    }
    // Classic inverse-function IBP: one logarithmic/inverse factor, any
    // integrable partner (including a bare `dv = dx`).
    let inverses: Vec<ExprId> = specials
        .iter()
        .filter(|(_, kind)| *kind == SpecialKind::Inverse)
        .map(|(f, _)| *f)
        .collect();
    if inverses.len() == 1 {
        let special = inverses[0];
        let dv = if rest.is_empty() {
            ExprId::ONE
        } else {
            arena.mul(k, &rest)
        };
        if let Some(v) = try_parts(arena, expr, special, dv, var, depth) {
            return Some(v);
        }
    }
    // One exponential/trig factor: differentiate the polynomial/other side.
    let exps: Vec<ExprId> = specials
        .iter()
        .filter(|(_, kind)| *kind == SpecialKind::ExpTrig)
        .map(|(f, _)| *f)
        .collect();
    if inverses.is_empty() && exps.len() == 1 && !rest.is_empty() {
        let special = exps[0];
        let u = if rest.len() == 1 {
            rest[0]
        } else {
            arena.mul(k, &rest)
        };
        if let Some(v) = try_parts(arena, expr, u, special, var, depth) {
            return Some(v);
        }
    }
    None
}

fn try_parts(
    arena: &Arena,
    original: ExprId,
    u: ExprId,
    dv: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let du = zym_rules::diff(arena, u, var);
    if util::is_zero(arena, du) {
        return None;
    }
    let v = integrate_local(arena, dv, var, depth + 1);
    let v = v?;
    let prod = arena.mul(k, &[v, du]);
    let inner = integrate_local(arena, prod, var, depth + 1);
    let inner = inner?;
    let uv = arena.mul(k, &[u, v]);
    let candidate = verify::tidy(arena, arena.sub(k, uv, inner), var);
    if verify::certify(arena, original, candidate, var) {
        Some(candidate)
    } else {
        None
    }
}

// ----------------------------------------------------------------------
// P(x) exp(a x) sin(b x) / cos: complex polynomial recurrence
// ----------------------------------------------------------------------

/// One complex coefficient `re + i im`.
#[derive(Clone, Copy)]
struct Cx {
    re: Coeff8,
    im: Coeff8,
}

fn cx_mul(x: Cx, y: Cx, big: &BigArena) -> Cx {
    Cx {
        re: x.re.mul(y.re, big).sub(x.im.mul(y.im, big), big),
        im: x.re.mul(y.im, big).add(x.im.mul(y.re, big), big),
    }
}

fn cx_div(x: Cx, y: Cx, big: &BigArena) -> Option<Cx> {
    let norm = y.re.mul(y.re, big).add(y.im.mul(y.im, big), big);
    if norm.is_zero(big) {
        return None;
    }
    Some(Cx {
        re: x
            .re
            .mul(y.re, big)
            .add(x.im.mul(y.im, big), big)
            .div(norm, big)?,
        im: x
            .im
            .mul(y.re, big)
            .sub(x.re.mul(y.im, big), big)
            .div(norm, big)?,
    })
}

fn cx_zero() -> Cx {
    Cx {
        re: Coeff8::ZERO,
        im: Coeff8::ZERO,
    }
}

fn cx_sub(x: Cx, y: Cx, big: &BigArena) -> Cx {
    Cx {
        re: x.re.sub(y.re, big),
        im: x.im.sub(y.im, big),
    }
}

fn cx_int(n: i64, big: &BigArena) -> Cx {
    Cx {
        re: Coeff8::from_i128(n as i128, big),
        im: Coeff8::ZERO,
    }
}

/// Parses the factors of a product into `(exp_arg, trig_kind, trig_arg, poly)`.
fn split_exp_trig_poly(
    arena: &Arena,
    factors: &[ExprId],
) -> Option<(ExprId, FunKind, ExprId, ExprId)> {
    let mut exp_arg: Option<ExprId> = None;
    let mut trig: Option<(FunKind, ExprId)> = None;
    let mut poly: Vec<ExprId> = Vec::new();
    for &f in factors {
        match arena.fun_kind(f) {
            Some(FunKind::Exp) => {
                if exp_arg.is_some() {
                    return None;
                }
                exp_arg = Some(arena.children_of(f)[0]);
            }
            Some(kind @ (FunKind::Sin | FunKind::Cos)) => {
                if trig.is_some() {
                    return None;
                }
                trig = Some((kind, arena.children_of(f)[0]));
            }
            _ => poly.push(f),
        }
    }
    let (kind, beta) = trig?;
    let body = if poly.len() == 1 {
        poly[0]
    } else {
        arena.mul(RegionKind::Base, &poly)
    };
    Some((exp_arg.unwrap_or(ExprId::ZERO), kind, beta, body))
}

fn cyclic_exp_trig_poly(arena: &Arena, factors: &[ExprId], var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let (alpha, trig_kind, beta, poly) = split_exp_trig_poly(arena, factors)?;
    // Constants in the arguments are handled by the generic table; the
    // recurrence below assumes pure multiples `a*x`, `b*x`.
    let (a_expr, b_const) = affine(arena, alpha, var, var_expr)?;
    let (c_expr, d_const) = affine(arena, beta, var, var_expr)?;
    if !util::is_zero(arena, b_const) || !util::is_zero(arena, d_const) {
        return None;
    }
    let (an, ad) = util::rational(arena, a_expr)?;
    let (cn, cd) = util::rational(arena, c_expr)?;
    if ad == 0 || cd == 0 {
        return None;
    }
    let p = dpoly::expr_to_dense(arena, poly, var)?;
    if p.is_empty() {
        return None;
    }
    let big = &arena.base_big;
    let a = Coeff8::from_rat_i128(an, ad, big)?;
    let c = Coeff8::from_rat_i128(cn, cd, big)?;
    let z = Cx { re: a, im: c };
    // Descending recurrence: s_n = p_n / z; s_k = (p_k - (k+1) s_{k+1}) / z.
    let n = p.len();
    let mut s: Vec<Cx> = vec![cx_zero(); n];
    let mut next = cx_zero();
    for i in (0..n).rev() {
        let p_i = Cx {
            re: p[i],
            im: Coeff8::ZERO,
        };
        let numer = if i + 1 < n {
            let k1 = cx_int((i + 1) as i64, big);
            cx_sub(p_i, cx_mul(k1, next, big), big)
        } else {
            p_i
        };
        let si = cx_div(numer, z, big)?;
        s[i] = si;
        next = si;
    }
    let sr: Dense = s.iter().map(|v| v.re).collect();
    let si: Dense = s.iter().map(|v| v.im).collect();
    let sr_expr = dpoly::dense_to_expr(arena, k, &sr, var_expr);
    let si_expr = dpoly::dense_to_expr(arena, k, &si, var_expr);
    let exp = arena.fun(k, FunKind::Exp, &[alpha]);
    let sin = arena.fun(k, FunKind::Sin, &[beta]);
    let cos = arena.fun(k, FunKind::Cos, &[beta]);
    let body = match trig_kind {
        FunKind::Sin => arena.add(
            k,
            &[arena.mul(k, &[sr_expr, sin]), arena.mul(k, &[si_expr, cos])],
        ),
        _ => arena.sub(
            k,
            arena.mul(k, &[sr_expr, cos]),
            arena.mul(k, &[si_expr, sin]),
        ),
    };
    Some(arena.mul(k, &[exp, body]))
}

// ----------------------------------------------------------------------
// P(x) exp(a x) sinh(b x) / cosh: two real exponential recurrences
// ----------------------------------------------------------------------

fn split_exp_hyp_poly(
    arena: &Arena,
    factors: &[ExprId],
) -> Option<(ExprId, FunKind, ExprId, ExprId)> {
    let mut exp_arg: Option<ExprId> = None;
    let mut hyp: Option<(FunKind, ExprId)> = None;
    let mut poly: Vec<ExprId> = Vec::new();
    for &f in factors {
        match arena.fun_kind(f) {
            Some(FunKind::Exp) => {
                if exp_arg.is_some() {
                    return None;
                }
                exp_arg = Some(arena.children_of(f)[0]);
            }
            Some(kind @ (FunKind::Sinh | FunKind::Cosh)) => {
                if hyp.is_some() {
                    return None;
                }
                hyp = Some((kind, arena.children_of(f)[0]));
            }
            _ => poly.push(f),
        }
    }
    let (kind, beta) = hyp?;
    let body = if poly.len() == 1 {
        poly[0]
    } else {
        arena.mul(RegionKind::Base, &poly)
    };
    Some((exp_arg.unwrap_or(ExprId::ZERO), kind, beta, body))
}

/// `S` with `S' + c S = P`.
fn solve_poly_exp(p: &Dense, c: Coeff8, big: &BigArena) -> Option<Dense> {
    if c.is_zero(big) {
        return None;
    }
    let mut s = vec![Coeff8::ZERO; p.len()];
    let mut next = Coeff8::ZERO;
    for i in (0..p.len()).rev() {
        let numer = if i + 1 < p.len() {
            p[i].sub(Coeff8::from_i128((i + 1) as i128, big).mul(next, big), big)
        } else {
            p[i]
        };
        let si = numer.div(c, big)?;
        s[i] = si;
        next = si;
    }
    Some(s)
}

fn exp_hyperbolic_poly(arena: &Arena, factors: &[ExprId], var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let (alpha, kind, beta, poly) = split_exp_hyp_poly(arena, factors)?;
    let (a_expr, b0) = affine(arena, alpha, var, var_expr)?;
    let (b_expr, d0) = affine(arena, beta, var, var_expr)?;
    if !util::is_zero(arena, b0) || !util::is_zero(arena, d0) {
        return None;
    }
    let p = dpoly::expr_to_dense(arena, poly, var)?;
    if p.is_empty() {
        return None;
    }
    let big = &arena.base_big;
    let a = Coeff8::from_rat_i128(
        util::rational(arena, a_expr)?.0,
        util::rational(arena, a_expr)?.1,
        big,
    )?;
    let b = Coeff8::from_rat_i128(
        util::rational(arena, b_expr)?.0,
        util::rational(arena, b_expr)?.1,
        big,
    )?;
    let sp = solve_poly_exp(&p, a.add(b, big), big)?;
    let sm = solve_poly_exp(&p, a.sub(b, big), big)?;
    let half = Coeff8::from_rat_i128(1, 2, big)?;
    let sp_e = dpoly::dense_to_expr(arena, k, &sp, var_expr);
    let sm_e = dpoly::dense_to_expr(arena, k, &sm, var_expr);
    let plus_arg = arena.add(k, &[alpha, beta]);
    let minus_arg = arena.sub(k, alpha, beta);
    let ep = arena.fun(k, FunKind::Exp, &[plus_arg]);
    let em = arena.fun(k, FunKind::Exp, &[minus_arg]);
    let half_e = arena.intern_int(k, half);
    let body = match kind {
        FunKind::Sinh => arena.sub(k, arena.mul(k, &[ep, sp_e]), arena.mul(k, &[em, sm_e])),
        _ => arena.add(k, &[arena.mul(k, &[ep, sp_e]), arena.mul(k, &[em, sm_e])]),
    };
    Some(arena.mul(k, &[half_e, body]))
}
