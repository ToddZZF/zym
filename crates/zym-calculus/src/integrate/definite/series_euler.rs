//! Engine 3: geometric series, Bose/Fermi integrals and Euler-sum tables.

use zym_core::{Arena, Coeff8, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::dpoly::{self, Dense};
use crate::util;

use super::special_values as sv;
use super::{base_exp, factors_of, is_one_expr, is_pos_inf, is_zero_expr, log_power};

pub(crate) fn try_series_euler(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
    depth: usize,
) -> Option<ExprId> {
    if !is_zero_expr(arena, lo) {
        return None;
    }
    if is_one_expr(arena, hi) {
        if let Some(v) = log_geometric(arena, expr, var) {
            return Some(v);
        }
        if let Some(v) = log_products(arena, expr, var) {
            return Some(v);
        }
        return None;
    }
    if is_pos_inf(arena, hi) {
        if let Some(v) = bose_fermi(arena, expr, var) {
            return Some(v);
        }
        if let Some(v) = log_geometric(arena, expr, var) {
            // `log_geometric` requires [0, 1]; delegate through a scaling
            // substitution is not supported here.
            let _ = v;
        }
        let _ = depth;
    }
    None
}

/// Denominator `1 -/+ x^b` up to a constant factor.
fn denom_series(arena: &Arena, den: ExprId, var: SymbolId) -> Option<(Dense, Coeff8, i64, i8)> {
    let big = &arena.base_big;
    let d = dpoly::expr_to_dense(arena, den, var)?;
    if d.len() < 2 {
        return None;
    }
    let c = d[0];
    if c.is_zero(big) {
        return None;
    }
    let mut b: Option<usize> = None;
    for (i, &coef) in d.iter().enumerate().skip(1) {
        if coef.is_zero(big) {
            continue;
        }
        if b.is_some() {
            return None;
        }
        if coef == c {
            b = Some(i);
        } else if coef == c.neg(big) {
            b = Some(i);
        } else {
            return None;
        }
    }
    let b = b?;
    let sigma = if d[b] == c { -1i8 } else { 1i8 }; // +1: 1-x^b, -1: 1+x^b
    Some((d, c, b as i64, sigma))
}

/// One monomial `coeff * x^m * (ln x)^k`.
fn parse_monomial(arena: &Arena, term: ExprId, var: SymbolId) -> Option<(i128, i128, i64, i64)> {
    let mut num: i128 = 1;
    let mut den: i128 = 1;
    let mut m = 0i64;
    let mut k = 0i64;
    for f in factors_of(arena, term) {
        if let Some(l) = log_power(arena, f) {
            if !super::is_sym(arena, l.0, var) {
                return None;
            }
            k += l.1;
            continue;
        }
        let (base, exp) = base_exp(arena, f);
        if super::is_sym(arena, base, var) {
            m += util::int_value(arena, exp)?;
            continue;
        }
        let (n, d) = util::rational(arena, f)?;
        num = num.checked_mul(n)?;
        den = den.checked_mul(d)?;
    }
    if m < 0 || k < 0 {
        return None;
    }
    Some((num, den, m, k))
}

fn log_geometric(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let (num, den) = util::split_fraction(arena, expr);
    let (_dense, cden, b, sigma) = denom_series(arena, den, var)?;
    let (cn, cd) = util::coeff_rat(&arena.base_big, cden)?;
    let terms: Vec<ExprId> = if arena.op(num) == Op::Add {
        arena.children_of(num).to_vec()
    } else {
        vec![num]
    };
    // Convergence at x = 1 for `1 - x^b`.
    let mut at_one = 0i128;
    for &t in &terms {
        let (n, d, _, _) = parse_monomial(arena, t, var)?;
        at_one += n / d;
    }
    let mut out: Vec<ExprId> = Vec::new();
    for t in terms {
        let (n, d, m, k) = parse_monomial(arena, t, var)?;
        if sigma == 1 && k == 0 && at_one != 0 {
            return None; // non-integrable pole at x = 1
        }
        let a = m + 1;
        let s = (k + 1) as u32;
        let sval = if sigma == -1 {
            series_plus(arena, a, b, s, k)?
        } else {
            series_minus(arena, a, b, s, k)?
        };
        // coefficient n/d divided by the denominator constant cden.
        let coeff = sv::rat(arena, n, d * cn);
        let _ = cd;
        out.push(sv::mul(arena, &[coeff, sval]));
    }
    if out.is_empty() {
        return None;
    }
    Some(sv::add(arena, &out))
}

/// `sum_{n>=0} (-1)^n / (a + b n)^s`.
fn series_plus(arena: &Arena, a: i64, b: i64, s: u32, k: i64) -> Option<ExprId> {
    let fact = (1..=k).fold(1i128, |acc, v| acc * v as i128);
    let sign = if k % 2 == 0 { 1i128 } else { -1 };
    let core = if b == 1 {
        let a = u32::try_from(a).ok()?;
        let eta = sv::eta(arena, s)?;
        let mut acc = eta;
        for m in 1..a {
            let term = sv::div(
                arena,
                sv::rat(arena, 1, 1),
                sv::pow(arena, sv::rat(arena, m as i128, 1), s as i64),
            );
            acc = if m % 2 == 1 {
                sv::add(arena, &[acc, sv::neg(arena, term)])
            } else {
                sv::add(arena, &[acc, term])
            };
        }
        if (a as i64 - 1) % 2 == 0 {
            acc
        } else {
            sv::neg(arena, acc)
        }
    } else if b == 2 {
        if a % 2 == 1 {
            let j = ((a - 1) / 2) as u32;
            let beta = sv::beta(arena, s)?;
            let mut acc = beta;
            for n in 0..j {
                let term = sv::div(
                    arena,
                    sv::rat(arena, 1, 1),
                    sv::pow(arena, sv::rat(arena, (2 * n + 1) as i128, 1), s as i64),
                );
                acc = if n % 2 == 0 {
                    sv::add(arena, &[acc, sv::neg(arena, term)])
                } else {
                    sv::add(arena, &[acc, term])
                };
            }
            if j % 2 == 0 {
                acc
            } else {
                sv::neg(arena, acc)
            }
        } else {
            let j = (a / 2) as u32;
            let eta = sv::eta(arena, s)?;
            let mut acc = eta;
            for m in 1..j {
                let term = sv::div(
                    arena,
                    sv::rat(arena, 1, 1),
                    sv::pow(arena, sv::rat(arena, m as i128, 1), s as i64),
                );
                acc = if m % 2 == 1 {
                    sv::add(arena, &[acc, sv::neg(arena, term)])
                } else {
                    sv::add(arena, &[acc, term])
                };
            }
            if (j as i64 - 1) % 2 == 0 {
                acc
            } else {
                sv::neg(arena, acc)
            }
        }
    } else {
        return None;
    };
    let scale = sv::rat(arena, sign * fact, 1);
    Some(sv::mul(arena, &[scale, core]))
}

/// `sum_{n>=0} 1 / (a + b n)^s`.
fn series_minus(arena: &Arena, a: i64, b: i64, s: u32, k: i64) -> Option<ExprId> {
    let a_rat = sv::rat(arena, a as i128, b as i128);
    let pg = sv::polygamma(arena, s - 1, a_rat);
    let bpow = sv::pow(arena, sv::rat(arena, b as i128, 1), s as i64);
    let _ = k;
    Some(sv::neg(arena, sv::div(arena, pg, bpow)))
}

/// Log-product / inverse-trig Euler-sum table on `[0, 1]`.
fn log_products(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let one = ExprId::ONE;
    let (num, den) = util::split_fraction(arena, expr);
    let d = dpoly::expr_to_dense(arena, den, var)?;
    if d.len() != 2 {
        return None;
    }
    let den_is_x = d[0].is_zero(&arena.base_big) && !d[1].is_zero(&arena.base_big);
    let den_is_one_minus_x = d[0] == d[1].neg(&arena.base_big);
    if !den_is_x && !den_is_one_minus_x {
        return None;
    }
    let mut a = 0i64; // ln x power
    let mut b = 0i64; // ln(1-x) power
    let mut atan = false;
    let mut ln_one_plus = false;
    let mut coeff = (1i128, 1i128);
    for f in factors_of(arena, num) {
        if let Some((arg, n)) = log_power(arena, f) {
            if super::is_sym(arena, arg, var) {
                a += n;
                continue;
            }
            if super::is_one_minus(arena, arg, var) {
                b += n;
                continue;
            }
            if super::is_one_plus(arena, arg, var) {
                ln_one_plus = true;
                continue;
            }
            return None;
        }
        if arena.fun_kind(f) == Some(FunKind::Atan) {
            let ch = arena.children_of(f);
            if ch.len() == 1 && super::is_sym(arena, ch[0], var) {
                atan = true;
                continue;
            }
            return None;
        }
        let (n, dd) = util::rational(arena, f)?;
        coeff.0 = coeff.0.checked_mul(n)?;
        coeff.1 = coeff.1.checked_mul(dd)?;
    }
    let (mut a, mut b) = (a, b);
    if den_is_one_minus_x {
        std::mem::swap(&mut a, &mut b);
    }
    let value = if atan && a == 0 && b == 0 {
        sv::catalan(arena)
    } else if ln_one_plus && a == 0 && b == 0 {
        sv::mul(arena, &[sv::rat(arena, 1, 12), sv::pi_pow(arena, 2)])
    } else if ln_one_plus && a == 0 && b == 1 {
        sv::mul(arena, &[sv::rat(arena, -5, 8), sv::zeta(arena, 3)])
    } else if ln_one_plus {
        return None;
    } else {
        match (a, b) {
            (0, 1) => sv::mul(arena, &[sv::rat(arena, -1, 6), sv::pi_pow(arena, 2)]),
            (1, 1) => sv::zeta(arena, 3),
            (0, 2) => sv::mul(arena, &[sv::rat(arena, 2, 1), sv::zeta(arena, 3)]),
            (2, 1) => sv::mul(arena, &[sv::rat(arena, -1, 45), sv::pi_pow(arena, 4)]),
            (1, 2) => sv::mul(arena, &[sv::rat(arena, -1, 180), sv::pi_pow(arena, 4)]),
            _ => return None,
        }
    };
    let c = sv::rat(arena, coeff.0, coeff.1);
    let _ = one;
    Some(sv::mul(arena, &[c, value]))
}

/// `x^(s-1) / (exp(a x) -/+ 1)` on `[0, oo]`.
fn bose_fermi(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let (num, den) = util::split_fraction(arena, expr);
    let (add, sign) = match arena.op(den) {
        Op::Add => {
            let ch = arena.children_of(den);
            if ch.len() != 2 {
                return None;
            }
            let (e, c) = if arena.fun_kind(ch[0]) == Some(FunKind::Exp) {
                (ch[0], ch[1])
            } else if arena.fun_kind(ch[1]) == Some(FunKind::Exp) {
                (ch[1], ch[0])
            } else {
                return None;
            };
            let (n, d) = util::rational(arena, c)?;
            let sign = if n == 1 && d == 1 {
                1
            } else if n == -1 && d == 1 {
                -1
            } else {
                return None;
            };
            (e, sign)
        }
        Op::Pow => {
            let ch = arena.children_of(den);
            if ch.len() != 2 || util::rational(arena, ch[1]) != Some((-1, 1)) {
                return None;
            }
            return bose_fermi(arena, util::div(arena, RegionKind::Base, num, ch[0]), var);
        }
        _ => return None,
    };
    let arg = arena.children_of(add)[0];
    let (a, _b) = super::affine(arena, arg, var, arena.intern_sym(RegionKind::Base, var))?;
    if !super::is_positive(arena, a)? {
        return None;
    }
    // numerator x^(s-1)
    let (cbase, cexp) = base_exp(arena, num);
    if !super::is_sym(arena, cbase, var) {
        return None;
    }
    let s = util::int_value(arena, cexp)? + 1;
    if s <= 0 {
        return None;
    }
    let s_u = s as u32;
    if sign < 0 && s_u <= 1 {
        return None; // Bose-Einstein needs s > 1
    }
    if sign > 0 && s_u <= 0 {
        return None;
    }
    let z = if sign < 0 {
        sv::zeta(arena, s_u)
    } else {
        sv::eta(arena, s_u)?
    };
    let gamma = sv::gamma(arena, arena.int(RegionKind::Base, s));
    let denom = sv::pow(arena, a, s);
    Some(sv::div(arena, sv::mul(arena, &[gamma, z]), denom))
}
