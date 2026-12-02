//! Arithmetic helpers for `MPoly` over `Z`: content/primitive parts, formal
//! derivatives, evaluation modulo a prime, coefficient extraction, and the
//! exact-multiple tests used by the gcd fast paths.

use malachite_base::num::arithmetic::traits::{Gcd, UnsignedAbs};
use malachite_nz::integer::Integer;
use zym_core::{Arena, BigArena, BigVal, Coeff8, Nmod};
use zym_poly::mpoly::{add_polys, MPoly, NmodMPoly};

/// `a + b`.
pub fn add(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    add_polys(a, b, arena)
}

/// `a - b`.
pub fn sub(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    add_polys(a, &neg(b, arena.big_for(b.ctx.region)), arena)
}

/// `-a`.
pub fn neg(a: &MPoly, big: &BigArena) -> MPoly {
    let mut out = MPoly::with_capacity(a.ctx.clone(), a.len());
    for i in 0..a.len() {
        out.push_term(a.exps_of(i), a.coeffs[i].neg(big));
    }
    out
}

/// Multiplies every coefficient by `c`.
pub fn scalar_mul(a: &MPoly, c: Coeff8, big: &BigArena) -> MPoly {
    let mut out = MPoly::with_capacity(a.ctx.clone(), a.len());
    for i in 0..a.len() {
        out.push_term(a.exps_of(i), a.coeffs[i].mul(c, big));
    }
    out
}

/// Divides every coefficient by `c` (exact division assumed by the caller).
pub fn scalar_div(a: &MPoly, c: Coeff8, big: &BigArena) -> Option<MPoly> {
    let mut out = MPoly::with_capacity(a.ctx.clone(), a.len());
    for i in 0..a.len() {
        let q = a.coeffs[i].div(c, big)?;
        if !q.is_zero(big) {
            out.push_term(a.exps_of(i), q);
        }
    }
    Some(out)
}

pub fn is_constant(p: &MPoly) -> bool {
    p.len() == 1 && p.exps.iter().all(|&e| e == 0)
}

/// Degree in one variable.
///
/// Scans only the one field instead of materialising the full per-variable
/// maximum vector: this is queried for every candidate main variable and
/// every active-variable scan, so the allocation would be on a hot path.
pub fn deg_in_var(p: &MPoly, var: usize) -> u64 {
    if p.is_empty() {
        return 0;
    }
    let ctx = &p.ctx;
    let mask = ctx.field_mask();
    let w = ctx.var_word[var] as usize;
    let sh = ctx.var_shift[var];
    let mut m = 0u64;
    for i in 0..p.len() {
        m = m.max((p.exps_of(i)[w] >> sh) & mask);
    }
    m
}

/// Splits `p` into `(exponent, coefficient polynomial)` pairs ordered by
/// descending exponent in `var`.
pub fn coeff_terms(p: &MPoly, var: usize, _arena: &Arena) -> Vec<(u64, MPoly)> {
    // Group by exponent with one index sort instead of a `BTreeMap` of
    // `MPoly` values: this is called on every `content_var`/`monic_transform`
    // and the tree nodes dominated its allocation profile.
    let mut vars = vec![0u64; p.ctx.nvars];
    let mut idx: Vec<(u64, usize)> = Vec::with_capacity(p.len());
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        idx.push((vars[var], i));
    }
    idx.zym_stable_by(|a, b| b.0.cmp(&a.0));
    let mut out: Vec<(u64, MPoly)> = Vec::new();
    let mut buf = vec![0u64; p.ctx.words_per_exp];
    let mut i = 0usize;
    while i < idx.len() {
        let e = idx[i].0;
        let mut poly = MPoly::with_capacity(p.ctx.clone(), 4);
        while i < idx.len() && idx[i].0 == e {
            let t = idx[i].1;
            p.ctx.unpack(p.exps_of(t), &mut vars);
            vars[var] = 0;
            p.ctx.pack_into(&vars, &mut buf);
            poly.push_term(&buf, p.coeffs[t]);
            i += 1;
        }
        out.push((e, poly));
    }
    out
}

/// Extracts the coefficient of `var^e` (the zero polynomial when absent).
pub fn coeff_in_var(p: &MPoly, var: usize, e: u64, arena: &Arena) -> MPoly {
    let mut out = MPoly::new(p.ctx.clone());
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        if vars[var] != e {
            continue;
        }
        vars[var] = 0;
        out.push_term(&p.ctx.pack(&vars), p.coeffs[i]);
        vars[var] = e;
    }
    out.normalize(arena);
    out
}

/// Leading coefficient with respect to `var`.
pub fn lc_in_var(p: &MPoly, var: usize, arena: &Arena) -> MPoly {
    let d = deg_in_var(p, var);
    coeff_in_var(p, var, d, arena)
}

/// Formal partial derivative `d p / d var`.
pub fn derivative(p: &MPoly, var: usize, arena: &Arena) -> MPoly {
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let e = vars[var];
        if e == 0 {
            continue;
        }
        let big = arena.big_for(p.ctx.region);
        let c = p.coeffs[i].mul(Coeff8::from_i128(e as i128, big), big);
        if c.is_zero(big) {
            continue;
        }
        vars[var] = e - 1;
        out.push_term(&p.ctx.pack(&vars), c);
        vars[var] = e;
    }
    out.normalize(arena);
    out
}

/// Multiplies the polynomial by the least common multiple of the coefficient
/// denominators, producing an integer polynomial (or `None` when a value is
/// not a finite rational).
pub fn clear_denominators(p: &MPoly, big: &BigArena) -> Option<MPoly> {
    // Integral inputs (the common case in the factor pipeline) need no
    // scaling; the general path below builds a `BigVal` per coefficient.
    if p.coeffs.iter().all(|c| c.as_small_int().is_some()) {
        return Some(p.clone());
    }
    let mut lcm = Integer::from(1u32);
    let mut any_den = false;
    let mut vals: Vec<BigVal> = Vec::with_capacity(p.len());
    for &c in &p.coeffs {
        let v = c.to_bigval(big);
        if v.den != 1 {
            any_den = true;
            let g = Integer::from(lcm.clone().unsigned_abs().gcd(v.den.clone().unsigned_abs()));
            lcm = (&lcm / g) * v.den.clone();
        }
        vals.push(v);
    }
    if !any_den {
        return Some(p.clone());
    }
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    for (i, v) in vals.into_iter().enumerate() {
        let scaled = BigVal {
            num: v.num * lcm.clone(),
            den: v.den,
        };
        let c = Coeff8::demote(
            BigVal::from_parts(scaled.num.clone(), scaled.den.clone())
                .expect("non-zero denominator"),
            big,
        );
        if !c.is_zero(big) {
            out.push_term(p.exps_of(i), c);
        }
    }
    Some(out)
}

/// GCD of all integer coefficients (non-negative).
pub fn content(p: &MPoly, big: &BigArena) -> Coeff8 {
    // Small-integer fast path: a plain gcd over the magnitudes.
    if p.coeffs.iter().all(|c| c.as_small_int().is_some()) {
        let mut g: u64 = 0;
        for &c in &p.coeffs {
            let v = c.as_small_int().unwrap_or(0).unsigned_abs();
            let mut a = g;
            let mut b = v;
            while b != 0 {
                let t = a % b;
                a = b;
                b = t;
            }
            g = a;
            if g == 1 {
                break;
            }
        }
        return if g == 0 {
            Coeff8::ZERO
        } else {
            Coeff8::from_i128(g as i128, big)
        };
    }
    let mut g = Coeff8::ZERO;
    for &c in &p.coeffs {
        let c = if c.is_negative(big) { c.neg(big) } else { c };
        g = match g.gcd(c, big) {
            Some(v) => v,
            None => return Coeff8::ONE,
        };
    }
    g
}

/// Splits a polynomial into its integer content and primitive part.
pub fn content_and_pp(p: &MPoly, big: &BigArena) -> (Coeff8, MPoly) {
    if p.is_empty() {
        return (Coeff8::ZERO, p.clone());
    }
    let c = content(p, big);
    if c.is_zero(big) {
        return (Coeff8::ZERO, p.clone());
    }
    let pp = scalar_div(p, c, big).expect("content divides every coefficient");
    (c, pp)
}

/// Normalises to a primitive polynomial with a positive leading coefficient.
pub fn primitive_positive(p: &MPoly, arena: &Arena) -> MPoly {
    if p.is_empty() {
        return p.clone();
    }
    let big = arena.big_for(p.ctx.region);
    let (_, pp) = content_and_pp(p, big);
    if pp.is_empty() {
        return pp;
    }
    if pp.coeffs[0].is_negative(big) {
        neg(&pp, big)
    } else {
        pp
    }
}

/// Height `(max |coeff|, sum |coeff|)` over the integer coefficients.
pub fn height(p: &MPoly, big: &BigArena) -> (Integer, Integer) {
    let mut max = Integer::from(0u32);
    let mut sum = Integer::from(0u32);
    for &c in &p.coeffs {
        let v = c.to_bigval(big);
        let a = v.num.unsigned_abs();
        let a = Integer::from(a);
        if a > max {
            max = a.clone();
        }
        sum += a;
    }
    (max, sum)
}

/// Returns the scalar `c` with `a == c * b` when the two polynomials have the
/// same support and proportional coefficients.
pub fn scalar_multiple(a: &MPoly, b: &MPoly, big: &BigArena) -> Option<Coeff8> {
    if a.len() != b.len() {
        return None;
    }
    if a.is_empty() {
        return Some(Coeff8::ZERO);
    }
    if a.exps != b.exps {
        return None;
    }
    let c = a.coeffs[0].div(b.coeffs[0], big)?;
    for i in 1..a.len() {
        let ci = a.coeffs[i].div(b.coeffs[i], big)?;
        if !ci.content_eq(c, big) {
            return None;
        }
    }
    Some(c)
}

/// Exact product `∏ f_i^{m_i}` (without the scalar unit), repacked into the
/// target context when needed. `None` when an intermediate cannot be
/// represented in `ctx`.
pub fn factor_product(
    factors: &[(MPoly, u32)],
    ctx: &zym_poly::ctx::MPolyCtx,
    arena: &Arena,
) -> Option<MPoly> {
    let mut prod = MPoly::one(ctx);
    for (p, m) in factors {
        let p = p.repack_to_fit(ctx)?;
        let mut q = MPoly::one(ctx);
        for _ in 0..*m {
            q = zym_poly::mul_johnson(&q, &p, arena);
            q = q.repack_to_fit(ctx)?;
        }
        prod = zym_poly::mul_johnson(&prod, &q, arena);
        prod = prod.repack_to_fit(ctx)?;
    }
    prod.normalize(arena);
    Some(prod)
}

/// Exact scalar `c` with `target == c * ∏ f_i^{m_i}`.
///
/// The factorizers may legitimately return monic components (their scalar
/// contents are not part of the factor), so the reconstructed unit is derived
/// from the product instead of accumulated from intermediate contents. This is
/// what makes `content * prod(f_i^m_i) == input` hold for non-monic inputs.
pub fn exact_unit(target: &MPoly, factors: &[(MPoly, u32)], arena: &Arena) -> Option<Coeff8> {
    let mut t = target.clone();
    t.normalize(arena);
    let big = arena.big_for(t.ctx.region);
    let prod = factor_product(factors, &t.ctx, arena)?;
    scalar_multiple(&t, &prod, big)
}

/// Reduces every coefficient modulo `p`.
pub fn reduce_mod(p: &MPoly, m: Nmod, arena: &Arena) -> Option<NmodMPoly> {
    NmodMPoly::from_mpoly(p, m, arena).ok()
}

/// GCD of the coefficient polynomials with respect to `var`.
pub fn content_var(p: &MPoly, var: usize, arena: &Arena) -> MPoly {
    let coeffs = coeff_terms(p, var, arena);
    if coeffs.is_empty() {
        return MPoly::zero(&p.ctx);
    }
    let mut acc = primitive_positive(&coeffs[0].1, arena);
    let big = arena.big_for(p.ctx.region);
    if is_constant(&acc) && acc.coeffs[0].to_i64(big) == Some(1) {
        return acc;
    }
    for (_, c) in coeffs.iter().skip(1) {
        acc = crate::gcd_dispatch::gcd(&acc, c, arena);
        if is_constant(&acc) && acc.coeffs[0].to_i64(big) == Some(1) {
            break;
        }
    }
    acc
}

/// Sample points used by [`coprime_at_sample_points`].
const COPRIME_POINTS: [[i64; 16]; 3] = [
    [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53],
    [
        59, 61, 67, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109, 113, 127, 131,
    ],
    [
        137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193, 197, 199, 211, 223,
    ],
];

/// Cheap screen for a unit GCD over `Q[x_1, ..., x_n]`.
///
/// Evaluates the primitive parts of both operands at a few deterministic
/// integer points and takes the exact integer GCD of each pair of values. A
/// non-constant common factor of degree `d` vanishes or evaluates to `±1` at
/// only a bounded number of points, so coprime values at several
/// well-separated points are strong evidence that the exact GCD is a unit.
///
/// This is a simplification gate only: `false` means "run the exact GCD",
/// while `true` lets callers keep an equivalent uncancelled fraction and skip
/// a Brown/Zippel GCD that can take seconds on 15-variable circuit solutions.
pub fn coprime_at_sample_points(a: &MPoly, b: &MPoly, arena: &Arena) -> bool {
    let big = arena.big_for(a.ctx.region);
    // Integer primitives: clearing the coefficient denominators makes the
    // evaluated values integers, so an integer GCD of the values is a
    // meaningful test for a shared polynomial factor. Rational values are all
    // units over `Q` and would always look coprime.
    let (Some(clear_a), Some(clear_b)) = (clear_denominators(a, big), clear_denominators(b, big))
    else {
        return false;
    };
    let pa = primitive_positive(&clear_a, arena);
    let pb = primitive_positive(&clear_b, arena);
    for points in &COPRIME_POINTS {
        let (Some((an, ad)), Some((bn, bd))) = (
            eval_rational_at_point(&pa, points, arena),
            eval_rational_at_point(&pb, points, arena),
        ) else {
            continue;
        };
        if an == Integer::from(0u32) || bn == Integer::from(0u32) {
            continue;
        }
        // gcd(x1/x2, y1/y2) = gcd(x1*y2, y1*x2) up to positive units.
        let left = an * bd;
        let right = bn * ad;
        let g = left.unsigned_abs().gcd(right.unsigned_abs());
        if g == malachite_nz::natural::Natural::from(1u32) {
            return true;
        }
    }
    false
}

/// Exact rational value of `p` at an integer point.
fn eval_rational_at_point(p: &MPoly, point: &[i64], arena: &Arena) -> Option<(Integer, Integer)> {
    let big = arena.big_for(p.ctx.region);
    let mut acc = Coeff8::ZERO;
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let mut c = p.coeffs[i];
        for (j, &e) in vars.iter().enumerate() {
            if e == 0 {
                continue;
            }
            let base = Coeff8::from_i128(i128::from(point[j]), big);
            let mut power = Coeff8::ONE;
            for _ in 0..e {
                power = power.mul(base, big);
            }
            c = c.mul(power, big);
        }
        acc = acc.add(c, big);
    }
    if acc.is_zero(big) {
        return None;
    }
    let value = acc.to_bigval(big);
    Some((value.num, value.den))
}

use zym_core::sort::ZymSort;
