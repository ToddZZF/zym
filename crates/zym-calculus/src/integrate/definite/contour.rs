//! Engine 4: Fourier-rational residues, Dirichlet sinc and Frullani integrals.

use zym_core::{Arena, BigArena, Coeff8, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::dpoly::{self, Dense};
use crate::integrate::rational::dense_to_mpoly;
use crate::util;

use super::special_values as sv;
use super::{affine, base_exp, factors_of, is_neg_inf, is_pos_inf, is_zero_expr};

pub(crate) fn try_contour(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
    depth: usize,
) -> Option<ExprId> {
    let _ = depth;
    let half_line = is_zero_expr(arena, lo) && is_pos_inf(arena, hi);
    let full_line = is_neg_inf(arena, lo) && is_pos_inf(arena, hi);
    if !half_line && !full_line {
        return None;
    }
    if let Some(v) = residue_fourier(arena, expr, var, half_line) {
        return Some(v);
    }
    if !half_line {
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

// ----------------------------------------------------------------------
// General Fourier-rational residues over quadratic factors
// ----------------------------------------------------------------------

const MAX_POLE_ORDER: u32 = 3;

/// Element `a + b*r` with `r^2 = d`, used to evaluate residues at the
/// complex roots of a real quadratic factor.
#[derive(Clone, Copy)]
struct Quad {
    a: Coeff8,
    b: Coeff8,
}

struct QuadField<'a> {
    big: &'a BigArena,
    d: Coeff8,
}

impl QuadField<'_> {
    fn zero(&self) -> Quad {
        Quad {
            a: Coeff8::ZERO,
            b: Coeff8::ZERO,
        }
    }

    fn one(&self) -> Quad {
        Quad {
            a: Coeff8::ONE,
            b: Coeff8::ZERO,
        }
    }

    fn rat(&self, c: Coeff8) -> Quad {
        Quad {
            a: c,
            b: Coeff8::ZERO,
        }
    }

    fn add(&self, x: Quad, y: Quad) -> Quad {
        Quad {
            a: x.a.add(y.a, self.big),
            b: x.b.add(y.b, self.big),
        }
    }

    fn neg(&self, x: Quad) -> Quad {
        Quad {
            a: x.a.neg(self.big),
            b: x.b.neg(self.big),
        }
    }

    fn mul(&self, x: Quad, y: Quad) -> Quad {
        let ac = x.a.mul(y.a, self.big);
        let bd = x.b.mul(y.b, self.big);
        let ad = x.a.mul(y.b, self.big);
        let bc = x.b.mul(y.a, self.big);
        Quad {
            a: ac.add(self.d.mul(bd, self.big), self.big),
            b: ad.add(bc, self.big),
        }
    }

    fn inv(&self, x: Quad) -> Option<Quad> {
        let a2 = x.a.mul(x.a, self.big);
        let b2 = x.b.mul(x.b, self.big);
        let norm = a2.sub(self.d.mul(b2, self.big), self.big);
        if norm.is_zero(self.big) {
            return None;
        }
        Some(Quad {
            a: x.a.div(norm, self.big)?,
            b: x.b.neg(self.big).div(norm, self.big)?,
        })
    }
}

fn ser_mul(a: &[Quad], b: &[Quad], f: &QuadField<'_>, n: usize) -> Vec<Quad> {
    let mut out = vec![f.zero(); n];
    for i in 0..n {
        if a[i].a.is_zero(f.big) && a[i].b.is_zero(f.big) {
            continue;
        }
        for j in 0..n - i {
            if b[j].a.is_zero(f.big) && b[j].b.is_zero(f.big) {
                continue;
            }
            out[i + j] = f.add(out[i + j], f.mul(a[i], b[j]));
        }
    }
    out
}

fn ser_pow(base: &[Quad], mut e: u32, f: &QuadField<'_>, n: usize) -> Vec<Quad> {
    let mut out = vec![f.zero(); n];
    out[0] = f.one();
    let mut p = base.to_vec();
    while e > 0 {
        if e & 1 == 1 {
            out = ser_mul(&out, &p, f, n);
        }
        e >>= 1;
        if e > 0 {
            p = ser_mul(&p, &p, f, n);
        }
    }
    out
}

/// Inverse of a power series with non-zero constant term, truncated to `n`.
fn ser_inv(x: &[Quad], f: &QuadField<'_>, n: usize) -> Option<Vec<Quad>> {
    let inv0 = f.inv(x[0])?;
    let mut out = vec![f.zero(); n];
    out[0] = inv0;
    for k in 1..n {
        let mut acc = f.zero();
        for j in 1..=k {
            acc = f.add(acc, f.mul(x[j], out[k - j]));
        }
        out[k] = f.neg(f.mul(inv0, acc));
    }
    Some(out)
}

/// Taylor series of a dense polynomial at `alpha`, truncated to `n`.
fn poly_series(p: &Dense, alpha: Quad, f: &QuadField<'_>, n: usize) -> Vec<Quad> {
    let mut z = vec![f.zero(); n];
    z[0] = alpha;
    if n > 1 {
        z[1] = f.one();
    }
    let mut out = vec![f.zero(); n];
    for &c in p.iter().rev() {
        out = ser_mul(&out, &z, f, n);
        out[0] = f.add(out[0], f.rat(c));
    }
    out
}

/// Taylor series of a monic quadratic factor at `alpha`.
fn quadratic_series(p: &Dense, alpha: Quad, f: &QuadField<'_>, n: usize) -> Option<Vec<Quad>> {
    if p.len() != 3 {
        return None;
    }
    let mut out = vec![f.zero(); n];
    let a0 = f.add(
        f.add(f.mul(alpha, alpha), f.mul(f.rat(p[1]), alpha)),
        f.rat(p[0]),
    );
    let a1 = f.add(
        f.mul(f.rat(Coeff8::from_i128(2, f.big)), alpha),
        f.rat(p[1]),
    );
    out[0] = a0;
    if n > 1 {
        out[1] = a1;
    }
    if n > 2 {
        out[2] = f.one();
    }
    Some(out)
}

/// Taylor coefficients of the rational part of
/// `p(z) / prod_j q_j(z)^m_j` at the upper root of `q_i`.
///
/// All `q_j` are monic real quadratics with negative discriminant, so each
/// root is a non-real point in `Q(sqrt(disc))`. The `(m_i-1)`-th coefficient
/// is the residue; lower coefficients are needed when `e^(i a z)` is
/// differentiated at a repeated pole. Series are truncated to `m_i` terms.
fn residue_at(
    factors: &[Dense],
    mults: &[u32],
    i: usize,
    p: &Dense,
    big: &BigArena,
) -> Option<Vec<Quad>> {
    let q = &factors[i];
    if q.len() != 3 || mults[i] == 0 || mults[i] > MAX_POLE_ORDER {
        return None;
    }
    let b = q[1];
    let c = q[0];
    let disc = b
        .mul(b, big)
        .sub(Coeff8::from_i128(4, big).mul(c, big), big);
    if !disc.is_negative(big) {
        return None;
    }
    let f = QuadField { big, d: disc };
    let half = Coeff8::ONE.div(Coeff8::from_i128(2, big), big)?;
    // alpha = (-b + r) / 2, where Im(r) > 0 selects the upper half-plane.
    let alpha = Quad {
        a: b.neg(big).mul(half, big),
        b: half,
    };
    let r = Quad {
        a: Coeff8::ZERO,
        b: Coeff8::ONE,
    };
    let n = mults[i] as usize;
    let mut den = vec![f.zero(); n];
    den[0] = f.one();
    for j in 0..factors.len() {
        let ser = if j == i {
            // (z - conjugate(alpha))^m = (r + t)^m.
            let mut s = vec![f.zero(); n];
            s[0] = r;
            if n > 1 {
                s[1] = f.one();
            }
            s
        } else {
            quadratic_series(&factors[j], alpha, &f, n)?
        };
        let powered = ser_pow(&ser, mults[j], &f, n);
        den = ser_mul(&den, &powered, &f, n);
    }
    let inv = ser_inv(&den, &f, n)?;
    let pser = poly_series(p, alpha, &f, n);
    Some(ser_mul(&pser, &inv, &f, n))
}

fn factorial_i128(n: usize) -> i128 {
    let mut out = 1i128;
    for k in 2..=n {
        out *= k as i128;
    }
    out
}

fn neg_odd(p: &Dense, big: &BigArena) -> Dense {
    let mut out = p.clone();
    for (i, c) in out.iter_mut().enumerate() {
        if i % 2 == 1 {
            *c = c.neg(big);
        }
    }
    out
}

fn same_dense(a: &Dense, b: &Dense) -> bool {
    a == b
}

fn residue_fourier(arena: &Arena, expr: ExprId, var: SymbolId, half_line: bool) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let (num, den) = util::split_fraction(arena, expr);
    let mut trig: Option<(FunKind, ExprId)> = None;
    let mut rest: Vec<ExprId> = Vec::new();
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
        rest.push(f);
    }
    let (kind, arg) = trig?;
    let (a, _) = positive_affine(arena, arg, var)?;
    let pnum = dpoly::expr_to_dense(arena, arena.mul(k, &rest), var)?;
    let pden = dpoly::expr_to_dense(arena, den, var)?;
    let dn = dpoly::degree(&pden)?;
    let nn = dpoly::degree(&pnum).unwrap_or(0);
    if dn < 2 || nn >= dn {
        return None;
    }
    if half_line {
        // `int_0^oo f` = `1/2 int_-oo^oo f` only when `f` is even.
        let lhs = dpoly::mul(&pnum, &neg_odd(&pden, big), big);
        let rhs = dpoly::mul(&neg_odd(&pnum, big), &pden, big);
        let even_ok = same_dense(&lhs, &rhs);
        let odd_ok = same_dense(&dpoly::scale(&rhs, Coeff8::from_i128(-1, big), big), &lhs);
        let ok = match kind {
            FunKind::Cos => even_ok,
            FunKind::Sin => odd_ok,
            _ => false,
        };
        if !ok {
            return None;
        }
    }
    let mp = dense_to_mpoly(arena, &pden, 1, 0);
    let fac = zym_factor::factor_univariate_z(&mp, 0, arena);
    let mut factors: Vec<Dense> = Vec::new();
    let mut mults: Vec<u32> = Vec::new();
    let mut scale = fac.unit;
    for (fp, mult) in &fac.factors {
        if *mult == 0 || *mult > MAX_POLE_ORDER {
            return None;
        }
        let fd = zym_poly::roots::dense_coeffs_in(fp, 0, arena)?;
        if fd.len() != 3 {
            return None;
        }
        let lead = *fd.last()?;
        let disc = fd[1].mul(fd[1], big).sub(
            Coeff8::from_i128(4, big).mul(lead, big).mul(fd[0], big),
            big,
        );
        if !disc.is_negative(big) {
            return None;
        }
        for _ in 0..*mult {
            scale = scale.mul(lead, big);
        }
        factors.push(dpoly::scale_div(&fd, lead, big)?);
        mults.push(*mult);
    }
    if factors.is_empty() {
        return None;
    }
    let scale = Coeff8::ONE.div(scale, big)?;
    let scale_expr = arena.intern_int(k, scale);
    let two_pi = sv::mul(arena, &[sv::rat(arena, 2, 1), sv::pi(arena)]);
    let half = sv::rat(arena, 1, 2);
    let mut pieces: Vec<ExprId> = Vec::new();
    for i in 0..factors.len() {
        let h = residue_at(&factors, &mults, i, &pnum, big)?;
        let m = mults[i] as usize;
        // e^(i a alpha) = E (cos(phi) - i sin(phi)) with
        // alpha = -p/2 + i sqrt(|disc|)/2, E = e^(-a sqrt(|disc|)/2),
        // phi = a p/2.
        let p = factors[i][1];
        let disc = p
            .mul(p, big)
            .sub(Coeff8::from_i128(4, big).mul(factors[i][0], big), big);
        let sqrt_expr = arena.fun(k, FunKind::Sqrt, &[arena.intern_int(k, disc.neg(big))]);
        let e = arena.fun(
            k,
            FunKind::Exp,
            &[sv::neg(arena, sv::mul(arena, &[half, a, sqrt_expr]))],
        );
        let pref = sv::mul(arena, &[two_pi, scale_expr, e]);

        // Taylor expansion of e^(i a t) h(alpha+t): the repeated-pole
        // residue is sum_k (i a)^k / k! h_{m-1-k}.  h_j = c_j + d_j r
        // with r = i sqrt(|disc|); split into real U and V with T = U + i V.
        let mut ure: Vec<ExprId> = Vec::new();
        let mut vim: Vec<ExprId> = Vec::new();
        for kk in 0..m {
            let j = m - 1 - kk;
            let c = arena.intern_int(k, h[j].a);
            let d = arena.intern_int(k, h[j].b);
            let apow = if kk == 0 {
                arena.int(k, 1)
            } else {
                sv::pow(arena, a, kk as i64)
            };
            let inv_fact = sv::rat(arena, 1, factorial_i128(kk));
            let scale_k = sv::mul(arena, &[apow, inv_fact]);
            let dsqrt = sv::mul(arena, &[d, sqrt_expr, scale_k]);
            let cscaled = sv::mul(arena, &[c, scale_k]);
            match kk % 4 {
                0 => {
                    ure.push(cscaled);
                    vim.push(dsqrt);
                }
                1 => {
                    ure.push(sv::neg(arena, dsqrt));
                    vim.push(cscaled);
                }
                2 => {
                    ure.push(sv::neg(arena, cscaled));
                    vim.push(sv::neg(arena, dsqrt));
                }
                _ => {
                    ure.push(dsqrt);
                    vim.push(sv::neg(arena, cscaled));
                }
            }
        }
        let u = if ure.is_empty() {
            arena.int(k, 0)
        } else {
            sv::add(arena, &ure)
        };
        let v = if vim.is_empty() {
            arena.int(k, 0)
        } else {
            sv::add(arena, &vim)
        };
        let inner = if p.is_zero(big) {
            match kind {
                FunKind::Cos => sv::neg(arena, v),
                FunKind::Sin => u,
                _ => return None,
            }
        } else {
            let phi = sv::mul(arena, &[half, a, arena.intern_int(k, p)]);
            let c = arena.fun(k, FunKind::Cos, &[phi]);
            let s = arena.fun(k, FunKind::Sin, &[phi]);
            match kind {
                // Re[2 pi i e^(i phi)(U+iV)] = 2pi (U sin phi - V cos phi)
                FunKind::Cos => sv::add(
                    arena,
                    &[
                        sv::mul(arena, &[u, s]),
                        sv::neg(arena, sv::mul(arena, &[v, c])),
                    ],
                ),
                // Im[2 pi i e^(i phi)(U+iV)] = 2pi (U cos phi + V sin phi)
                FunKind::Sin => sv::add(arena, &[sv::mul(arena, &[u, c]), sv::mul(arena, &[v, s])]),
                _ => return None,
            }
        };
        pieces.push(sv::mul(arena, &[pref, inner]));
    }
    let value = sv::add(arena, &pieces);
    if half_line {
        Some(sv::mul(arena, &[sv::rat(arena, 1, 2), value]))
    } else {
        Some(value)
    }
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
