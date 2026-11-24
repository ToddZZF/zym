//! Dense univariate polynomials over the exact rational field.
//!
//! Coefficients are [`Coeff8`] values living in one [`BigArena`]; every
//! operation is exact (rational arithmetic, no floating point). Vectors are
//! ascending in degree and trimmed so the last element is non-zero (an empty
//! vector is the zero polynomial).
//!
//! These routines back Hermite reduction, square-free factorization,
//! Rothstein–Trager residues and the Gosper linear system. They are only used
//! inside the private working arena (base region), where `Coeff8` values and
//! the arena's `base_big` agree.

use zym_core::{Arena, BigArena, Coeff8, ExprId, RegionKind};

/// Ascending dense coefficients.
pub(crate) type Dense = Vec<Coeff8>;

/// Drops trailing zero coefficients in place.
pub(crate) fn trim(v: &mut Dense, big: &BigArena) {
    while v.last().map(|c| c.is_zero(big)).unwrap_or(false) {
        v.pop();
    }
}

/// Drops trailing zero coefficients and returns the value.
fn finish(mut v: Dense, big: &BigArena) -> Dense {
    trim(&mut v, big);
    v
}

/// Drops trailing zero coefficients and returns the value.
pub(crate) fn trim_vec(v: Dense, big: &BigArena) -> Dense {
    finish(v, big)
}

/// Degree of a trimmed polynomial.
#[inline]
pub(crate) fn degree(v: &Dense) -> Option<usize> {
    if v.is_empty() {
        None
    } else {
        Some(v.len() - 1)
    }
}

/// `a + b`.
pub(crate) fn add(a: &Dense, b: &Dense, big: &BigArena) -> Dense {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(Coeff8::ZERO);
        let y = b.get(i).copied().unwrap_or(Coeff8::ZERO);
        out.push(x.add(y, big));
    }
    finish(out, big)
}

/// `a - b`.
pub(crate) fn sub(a: &Dense, b: &Dense, big: &BigArena) -> Dense {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(Coeff8::ZERO);
        let y = b.get(i).copied().unwrap_or(Coeff8::ZERO);
        out.push(x.sub(y, big));
    }
    finish(out, big)
}

/// `a * b`.
pub(crate) fn mul(a: &Dense, b: &Dense, big: &BigArena) -> Dense {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Coeff8::ZERO; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        if x.is_zero(big) {
            continue;
        }
        for (j, &y) in b.iter().enumerate() {
            if y.is_zero(big) {
                continue;
            }
            out[i + j] = out[i + j].add(x.mul(y, big), big);
        }
    }
    finish(out, big)
}

/// `a * c` for a scalar `c`.
pub(crate) fn scale(a: &Dense, c: Coeff8, big: &BigArena) -> Dense {
    if c.is_zero(big) {
        return Vec::new();
    }
    finish(a.iter().map(|&x| x.mul(c, big)).collect::<Vec<_>>(), big)
}

/// `a / c` for a scalar `c != 0`.
pub(crate) fn scale_div(a: &Dense, c: Coeff8, big: &BigArena) -> Option<Dense> {
    if c.is_zero(big) {
        return None;
    }
    let mut out = Vec::with_capacity(a.len());
    for &x in a {
        out.push(x.div(c, big)?);
    }
    Some(finish(out, big))
}

/// Division with remainder: `a = q*b + r`, `deg r < deg b`.
pub(crate) fn divrem(a: &Dense, b: &Dense, big: &BigArena) -> Option<(Dense, Dense)> {
    if b.is_empty() {
        return None;
    }
    let db = b.len() - 1;
    let mut r = a.clone();
    if r.len() <= db {
        return Some((Vec::new(), finish(r, big)));
    }
    let mut q = vec![Coeff8::ZERO; r.len() - db];
    let lead = b[db];
    while r.len() > db {
        let dr = r.len() - 1;
        let factor = r[dr].div(lead, big)?;
        q[dr - db] = factor;
        if !factor.is_zero(big) {
            for i in 0..=db {
                r[dr - db + i] = r[dr - db + i].sub(factor.mul(b[i], big), big);
            }
        }
        trim(&mut r, big);
    }
    Some((finish(q, big), finish(r, big)))
}

/// Remainder `a mod b`.
pub(crate) fn rem(a: &Dense, b: &Dense, big: &BigArena) -> Option<Dense> {
    divrem(a, b, big).map(|(_, r)| r)
}

/// Exact division `a / b` (requires a zero remainder).
pub(crate) fn div_exact(a: &Dense, b: &Dense, big: &BigArena) -> Option<Dense> {
    let (q, r) = divrem(a, b, big)?;
    if r.is_empty() {
        Some(q)
    } else {
        None
    }
}

/// Monic normalization.
pub(crate) fn monic(a: &Dense, big: &BigArena) -> Option<Dense> {
    match a.last() {
        Some(&lead) => {
            let inv = Coeff8::ONE.div(lead, big)?;
            Some(scale(a, inv, big))
        }
        None => Some(Vec::new()),
    }
}

/// Monic greatest common divisor (zero polynomial when both inputs are zero).
pub(crate) fn gcd(a: &Dense, b: &Dense, big: &BigArena) -> Dense {
    let mut r0 = a.clone();
    let mut r1 = b.clone();
    trim(&mut r0, big);
    trim(&mut r1, big);
    while !r1.is_empty() {
        let (_, r) = match divrem(&r0, &r1, big) {
            Some(v) => v,
            None => return Vec::new(),
        };
        r0 = r1;
        r1 = r;
    }
    monic(&r0, big).unwrap_or_default()
}

/// Extended Euclidean algorithm: returns `(g, s, t)` with `s*a + t*b = g` and
/// `g` monic.
pub(crate) fn egcd(a: &Dense, b: &Dense, big: &BigArena) -> (Dense, Dense, Dense) {
    let mut r0 = a.clone();
    let mut r1 = b.clone();
    let mut s0: Dense = vec![Coeff8::ONE];
    let mut s1: Dense = Vec::new();
    let mut t0: Dense = Vec::new();
    let mut t1: Dense = vec![Coeff8::ONE];
    trim(&mut r0, big);
    trim(&mut r1, big);
    while !r1.is_empty() {
        let (q, r) = match divrem(&r0, &r1, big) {
            Some(v) => v,
            None => break,
        };
        r0 = r1;
        r1 = r;
        let s2 = sub(&s0, &mul(&q, &s1, big), big);
        s0 = s1;
        s1 = s2;
        let t2 = sub(&t0, &mul(&q, &t1, big), big);
        t0 = t1;
        t1 = t2;
    }
    // `r0 = s0*a + t0*b`.
    match r0.last() {
        Some(&lead) if !lead.is_zero(big) => {
            if let Some(inv) = Coeff8::ONE.div(lead, big) {
                let g = scale(&r0, inv, big);
                let s = scale(&s0, inv, big);
                let t = scale(&t0, inv, big);
                (g, s, t)
            } else {
                (r0, s0, t0)
            }
        }
        _ => (Vec::new(), Vec::new(), Vec::new()),
    }
}

/// Modular inverse of `a` modulo the square-free polynomial `m`, or `None`
/// when they are not coprime.
pub(crate) fn inv_mod(a: &Dense, m: &Dense, big: &BigArena) -> Option<Dense> {
    if m.is_empty() {
        return None;
    }
    let a = rem(a, m, big)?;
    let (g, s, _) = egcd(&a, m, big);
    if degree(&g) != Some(0) {
        return None;
    }
    let g0 = *g.first()?;
    if g0.is_zero(big) {
        return None;
    }
    let s = scale_div(&s, g0, big)?;
    rem(&s, m, big)
}

/// Formal derivative.
pub(crate) fn derivative(a: &Dense, big: &BigArena) -> Dense {
    if a.len() <= 1 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(a.len() - 1);
    for (i, &c) in a.iter().enumerate().skip(1) {
        let k = Coeff8::from_i128(i as i128, big);
        out.push(c.mul(k, big));
    }
    finish(out, big)
}

/// `a^n` by binary exponentiation.
pub(crate) fn pow(a: &Dense, mut n: u32, big: &BigArena) -> Dense {
    let mut base = a.clone();
    let mut out = vec![Coeff8::ONE];
    while n > 0 {
        if n & 1 == 1 {
            out = mul(&out, &base, big);
        }
        n >>= 1;
        if n > 0 {
            base = mul(&base, &base, big);
        }
    }
    finish(out, big)
}

/// `a(x + k)` for an integer shift.
pub(crate) fn shift(a: &Dense, k: i128, big: &BigArena) -> Dense {
    let mut out = vec![Coeff8::ZERO; a.len()];
    for (i, &c) in a.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        // (x + k)^i = sum_j binom(i, j) k^(i-j) x^j
        let mut binom = Coeff8::ONE;
        for j in 0..=i {
            let coeff = c
                .mul(binom, big)
                .mul(Coeff8::from_i128(ipow(k, i - j), big), big);
            out[j] = out[j].add(coeff, big);
            if j < i {
                let (n, d) = (i - j, j + 1);
                binom = binom
                    .mul(Coeff8::from_i128(n as i128, big), big)
                    .div(Coeff8::from_i128(d as i128, big), big)
                    .expect("binomial step is exact");
            }
        }
    }
    finish(out, big)
}

fn ipow(base: i128, mut e: usize) -> i128 {
    let mut out = 1i128;
    let mut b = base;
    while e > 0 {
        if e & 1 == 1 {
            out = out.saturating_mul(b);
        }
        e >>= 1;
        if e > 0 {
            b = b.saturating_mul(b);
        }
    }
    out
}

/// Square-free factorization (Yun): `f = c * prod p_i^i` with the `p_i`
/// monic, square-free and pairwise coprime. The constant `c` is returned
/// alongside.
pub(crate) fn squarefree(f: &Dense, big: &BigArena) -> Option<(Coeff8, Vec<(Dense, usize)>)> {
    if f.is_empty() {
        return None;
    }
    let lead = *f.last()?;
    let monic_f = monic(f, big)?;
    let mut out: Vec<(Dense, usize)> = Vec::new();
    if degree(&monic_f) == Some(0) {
        return Some((lead, out));
    }
    let fp = derivative(&monic_f, big);
    let a = gcd(&monic_f, &fp, big); // a0 = gcd(f, f')
    let mut b = div_exact(&monic_f, &a, big)?; // b1
    let mut c = div_exact(&fp, &a, big)?; // c1
    let mut d = sub(&c, &derivative(&b, big), big); // d1
    let mut i = 1usize;
    while degree(&b).map(|d| d > 0).unwrap_or(false) {
        let ai = gcd(&b, &d, big);
        let b_next = div_exact(&b, &ai, big)?;
        let c_next = div_exact(&d, &ai, big)?;
        let d_next = sub(&c_next, &derivative(&b_next, big), big);
        if degree(&ai).map(|d| d > 0).unwrap_or(false) {
            out.push((ai, i));
        }
        b = b_next;
        c = c_next;
        d = d_next;
        i += 1;
        if i > 512 {
            return None;
        }
        let _ = &c;
    }
    Some((lead, out))
}

/// Converts a dense polynomial in `var_expr` to a canonical expression.
pub(crate) fn dense_to_expr(
    arena: &Arena,
    kind: RegionKind,
    poly: &Dense,
    var_expr: ExprId,
) -> ExprId {
    let mut terms: Vec<ExprId> = Vec::with_capacity(poly.len());
    for (i, &c) in poly.iter().enumerate() {
        if arena.coeff_is_zero(kind, c) {
            continue;
        }
        let cexpr = arena.intern_int(kind, c);
        if i == 0 {
            terms.push(cexpr);
        } else if i == 1 {
            terms.push(arena.mul(kind, &[cexpr, var_expr]));
        } else {
            let p = arena.pow(kind, var_expr, arena.int(kind, i as i64));
            terms.push(arena.mul(kind, &[cexpr, p]));
        }
    }
    arena.add(kind, &terms)
}

/// Extracts a dense rational polynomial in `var` from `expr`.
///
/// Returns `None` when `expr` contains any other symbol, a function, a
/// negative/non-integer power, or an extension atom.
pub(crate) fn expr_to_dense(arena: &Arena, expr: ExprId, var: zym_core::SymbolId) -> Option<Dense> {
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    for sym in zym_rules::free_symbols(arena, expr) {
        if sym != var {
            return None;
        }
    }
    let poly = zym_poly::MPoly::from_dag(arena, expr, &[var_expr], zym_poly::Ordering::Lex).ok()?;
    zym_poly::roots::dense_coeffs_in(&poly, 0, arena)
}

/// Debug rendering of a dense polynomial (used by the unit tests).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn dense_string(big: &BigArena, v: &Dense) -> String {
    let mut out = String::new();
    for (i, c) in v.iter().enumerate() {
        if !out.is_empty() {
            out.push_str(" + ");
        }
        out.push_str(&format!("{}x^{}", c.to_string_value(big), i));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use zym_core::{Arena, Coeff8};

    fn dense(coeffs: &[i64], big: &BigArena) -> Dense {
        let mut v: Dense = coeffs
            .iter()
            .map(|&c| Coeff8::from_i128(c as i128, big))
            .collect();
        trim(&mut v, big);
        v
    }

    #[test]
    fn dense_basics() {
        let arena = Arena::new(1);
        let big = &arena.base_big;
        let f = dense(&[1, 2, 1], big); // x^2+2x+1
        let fp = derivative(&f, big); // 2x+2
        let g = gcd(&f, &fp, big);
        assert_eq!(degree(&g), Some(1), "gcd should be x+1");
        let (q, r) = divrem(&f, &dense(&[1, 1], big), big).unwrap();
        assert!(r.is_empty());
        assert_eq!(degree(&q), Some(1));
        let sf = squarefree(&f, big).unwrap();
        println!(
            "squarefree x^2+2x+1 -> unit {:?} factors {:?}",
            sf.0,
            sf.1.iter()
                .map(|(p, m)| (degree(p), *m))
                .collect::<Vec<_>>()
        );
        assert_eq!(sf.1.len(), 1);
        assert_eq!(sf.1[0].1, 2);

        let a = dense(&[3, 2], big);
        let d = dense(&[5, 2, 1], big);
        let (g2, s, t) = egcd(&a, &d, big);
        assert_eq!(degree(&g2), Some(0));
        let comb = add(&mul(&s, &a, big), &mul(&t, &d, big), big);
        assert_eq!(comb, g2);
        let inv = inv_mod(&dense(&[1], big), &d, big).unwrap();
        assert_eq!(inv, dense(&[1], big));
    }

    #[test]
    fn squarefree_cubic() {
        let arena = Arena::new(1);
        let big = &arena.base_big;
        let f = dense(&[1, -1, -1, 1], big);
        println!("f bits: {:?}", f.iter().map(|c| c.0).collect::<Vec<_>>());
        let sf = squarefree(&f, big).unwrap();
        println!("unit {:?} raw {}", sf.0 .0, sf.0.to_string_value(big));
        for (p, m) in &sf.1 {
            println!(
                "mult={} coeffs={:?} strings=[{}]",
                m,
                p.iter()
                    .map(|c| (c.0, c.is_big(), c.is_scratch_big()))
                    .collect::<Vec<_>>(),
                p.iter()
                    .map(|c| c.to_string_value(big))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        let g = gcd(&f, &derivative(&f, big), big);
        println!("gcd=[{}]", dense_string(big, &g));
    }
}
