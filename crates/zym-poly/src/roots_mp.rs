//! High-precision numerical roots via simultaneous Aberth–Ehrlich.
//!
//! The polynomial is balanced by the geometric mean radius `S = |a_0/a_n|^(1/n)`
//! so circuit polynomials with poles spread over many decades behave like a
//! monic polynomial with roots around the unit circle. Everything is computed
//! with `BigFloat`, so no `f64` overflow or underflow can enter the scaling.

use std::cmp::Ordering;

use zym_core::mp::{BigComplex, BigFloat};
use zym_core::Arena;

use crate::mpoly::{MPoly, PolyError};
use crate::roots::dense_coeffs_in;

fn is_zero(z: &BigComplex) -> bool {
    z.is_zero()
}

fn abs(z: &BigComplex, prec: u32) -> BigFloat {
    z.abs(prec)
}

fn horner_with_deriv(coeffs: &[BigComplex], z: &BigComplex, work: u32) -> (BigComplex, BigComplex) {
    let mut p = BigComplex::zero(work);
    let mut dp = BigComplex::zero(work);
    for c in coeffs {
        dp = dp.mul(z, work).add(&p, work);
        p = p.mul(z, work).add(c, work);
    }
    (p, dp)
}

/// Removes leading zeros from a descending coefficient slice.
fn strip_leading(coeffs: &[BigComplex]) -> &[BigComplex] {
    let mut start = 0;
    while start < coeffs.len() && is_zero(&coeffs[start]) {
        start += 1;
    }
    &coeffs[start..]
}

/// Root count in the trailing (constant) end, i.e. the multiplicity of zero.
fn trailing_zeros(coeffs: &[BigComplex]) -> usize {
    coeffs.iter().rev().take_while(|c| is_zero(c)).count()
}

/// `S = |a_0 / a_n|^(1/n)`.
fn geometric_radius(coeffs: &[BigComplex], n: usize, work: u32) -> BigFloat {
    let one = BigFloat::one(work);
    let an = &coeffs[0];
    let a0 = &coeffs[n];
    let ratio = a0.div(an, work).abs(work);
    if ratio.is_zero() || !ratio.is_finite() {
        return one;
    }
    let ln = zym_core::mp::ln(&ratio, work);
    let root = ln.div(&BigFloat::from_i64(n as i64, work), work);
    let s = zym_core::mp::exp(&root, work);
    if s.is_finite() && !s.is_zero() {
        s
    } else {
        one
    }
}

/// Monic, balanced descending coefficients: `b_i = (a_i / a_n) * S^(i-n)`.
fn balance(coeffs: &[BigComplex], n: usize, scale: &BigFloat, work: u32) -> Vec<BigComplex> {
    let an = &coeffs[0];
    let inv_s = BigFloat::one(work).div(scale, work);
    let mut out = vec![BigComplex::zero(work); n + 1];
    out[0] = BigComplex::one(work);
    let mut factor = BigFloat::one(work);
    // Descending position `i` is the coefficient of z^(n-i); scaling by S
    // multiplies it by S^(n-i), so after dividing by a_n * S^n it picks up
    // S^(-i).
    for i in 1..=n {
        factor = factor.mul(&inv_s, work);
        let ratio = coeffs[i].div(an, work);
        out[i] = BigComplex {
            re: ratio.re.mul(&factor, work),
            im: ratio.im.mul(&factor, work),
        };
    }
    out
}

/// Fujiwara-style initial radius for the balanced monic polynomial.
fn fujiwara_radius(coeffs: &[BigComplex], n: usize, work: u32) -> BigFloat {
    let mut radius = BigFloat::from_i64(1, work);
    for (i, c) in coeffs[..n].iter().enumerate() {
        let m = c.abs(work);
        if m.is_zero() {
            continue;
        }
        let root = zym_core::mp::exp(
            &zym_core::mp::ln(&m, work).div(&BigFloat::from_i64((n - i) as i64, work), work),
            work,
        );
        let bound = root.mul(&BigFloat::from_i64(2, work), work);
        if bound.is_finite() && bound.cmp(&radius) == Ordering::Greater {
            radius = bound;
        }
    }
    radius
}

/// Initial guesses on a slightly asymmetric circle.
fn initial_guesses(n: usize, radius: &BigFloat, work: u32) -> Vec<BigComplex> {
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let theta = 2.0 * std::f64::consts::PI * (k as f64) / (n as f64) + 0.123_456_7;
        let jitter = 1.0 + 0.07 * ((k as f64) * 1.7 + 0.31).sin();
        let r = radius.mul(&BigFloat::from_f64(jitter, work), work);
        let (s, c) = (theta.sin(), theta.cos());
        out.push(BigComplex {
            re: r.mul(&BigFloat::from_f64(c, work), work),
            im: r.mul(&BigFloat::from_f64(s, work), work),
        });
    }
    out
}

/// One simultaneous Aberth–Ehrlich step. Returns the largest update magnitude.
fn aberth_step(coeffs: &[BigComplex], z: &mut [BigComplex], work: u32) -> BigFloat {
    let n = z.len();
    let mut inv = vec![BigComplex::zero(work); n * n];
    for k in 0..n {
        for j in (k + 1)..n {
            let d = z[k].sub(&z[j], work);
            if d.is_zero() {
                continue;
            }
            let r = d.recip(work);
            inv[k * n + j] = r.clone();
            inv[j * n + k] = r.neg();
        }
    }
    let mut deltas = vec![BigComplex::zero(work); n];
    let mut max_delta = BigFloat::zero(work);
    for k in 0..n {
        let (p, dp) = horner_with_deriv(coeffs, &z[k], work);
        if p.is_zero() {
            continue;
        }
        let ratio = p.div(&dp, work);
        let mut sum = BigComplex::zero(work);
        for j in 0..n {
            if j != k {
                sum = sum.add(&inv[k * n + j], work);
            }
        }
        let denom = BigComplex::one(work).sub(&ratio.mul(&sum, work), work);
        if denom.is_zero() {
            continue;
        }
        let delta = ratio.div(&denom, work);
        if delta.is_nan() {
            continue;
        }
        let mag = abs(&delta, work);
        if mag.cmp(&max_delta) == Ordering::Greater {
            max_delta = mag;
        }
        deltas[k] = delta;
    }
    for (zk, d) in z.iter_mut().zip(deltas.iter()) {
        *zk = zk.sub(d, work);
    }
    max_delta
}

fn run_aberth(
    coeffs: &[BigComplex],
    z: &mut [BigComplex],
    prec: u32,
    work: u32,
    max_steps: usize,
) -> bool {
    let eps = BigFloat::from_natural(
        malachite_nz::natural::Natural::from(1u32),
        false,
        -(prec as i64 + 16),
        work,
    );
    let one = BigFloat::one(work);
    for _ in 0..max_steps {
        let max_delta = aberth_step(coeffs, z, work);
        if max_delta.is_nan() {
            return false;
        }
        // The step bound is global; compare it against the smallest per-root
        // tolerance.
        let mut limit = eps.clone();
        for zk in z.iter() {
            let mag = abs(zk, work).max(&one);
            let tol = mag.mul(&eps, work);
            if tol.cmp(&limit) == Ordering::Less {
                limit = tol;
            }
        }
        if max_delta.cmp(&limit) != Ordering::Greater {
            return true;
        }
    }
    false
}

fn needs_extra_precision(roots: &[BigComplex], prec: u32, work: u32) -> bool {
    // Multiple roots appear as near-coincident approximations. The distance
    // scale of a double root at working precision is about 2^(-work/2).
    let mut threshold_exp = -((work as i64) / 2) + 8;
    threshold_exp = threshold_exp.min(-((prec as i64) / 3));
    let threshold = BigFloat::from_natural(
        malachite_nz::natural::Natural::from(1u32),
        false,
        threshold_exp,
        work,
    );
    for i in 0..roots.len() {
        for j in (i + 1)..roots.len() {
            if abs(&roots[i].sub(&roots[j], work), work).cmp(&threshold) == Ordering::Less {
                return true;
            }
        }
    }
    false
}

fn sort_roots(roots: &mut [BigComplex]) {
    roots.zym_stable_by(|a, b| match (a.im.is_zero(), b.im.is_zero()) {
        (true, true) => a.re.cmp(&b.re),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.re.cmp(&b.re).then_with(|| a.im.cmp(&b.im)),
    });
}

/// Numerical roots of a descending-coefficient polynomial.
pub fn numerical_roots_mp_coeffs(
    coeffs_desc: &[BigComplex],
    prec_bits: u32,
    max_steps: usize,
    cleanup: bool,
) -> Result<Vec<BigComplex>, PolyError> {
    let prec = prec_bits.max(53);
    let lead = strip_leading(coeffs_desc);
    if lead.is_empty() {
        return Err(PolyError::NonPolynomial);
    }
    let mut n = lead.len() - 1;
    if n == 0 {
        return Ok(Vec::new());
    }
    let zero_count = trailing_zeros(lead);
    let zeros: Vec<BigComplex> = (0..zero_count).map(|_| BigComplex::zero(prec)).collect();
    let coeffs = &lead[..lead.len() - zero_count];
    n -= zero_count;
    if n == 0 {
        return Ok(zeros);
    }
    let work = prec.saturating_add(96);
    if n == 1 {
        let root = coeffs[1].neg().div(&coeffs[0], prec);
        let mut out = zeros;
        out.push(root);
        sort_roots(&mut out);
        return Ok(out);
    }

    let scale = geometric_radius(coeffs, n, work);
    let balanced = balance(coeffs, n, &scale, work);
    let radius = fujiwara_radius(&balanced, n, work);
    let mut z = initial_guesses(n, &radius, work);

    let mut work_now = work;
    let mut converged = run_aberth(&balanced, &mut z, prec, work_now, max_steps);

    // Multiple roots lose roughly half the working precision, so refine once
    // at a much higher precision when roots are clustered. The escalation cap
    // is `3 * prec + 128`.
    if !converged || needs_extra_precision(&z, prec, work_now) {
        let high = prec
            .saturating_mul(3)
            .saturating_add(128)
            .max(work_now.saturating_add(64));
        if high > work_now {
            work_now = high;
            let scale_hi = geometric_radius(coeffs, n, work_now);
            let balanced_hi = balance(coeffs, n, &scale_hi, work_now);
            for zk in z.iter_mut() {
                *zk = zk.round(work_now);
            }
            converged = run_aberth(&balanced_hi, &mut z, prec, work_now, max_steps);
            let mut roots: Vec<BigComplex> = z
                .iter()
                .map(|w| w.mul(&BigComplex::from_real(scale_hi.clone()), work_now))
                .collect();
            return finish_roots(&mut roots, zeros, prec, work_now, cleanup, converged);
        }
    }

    let mut roots: Vec<BigComplex> = z
        .iter()
        .map(|w| w.mul(&BigComplex::from_real(scale.clone()), work_now))
        .collect();
    finish_roots(&mut roots, zeros, prec, work_now, cleanup, converged)
}

fn finish_roots(
    roots: &mut Vec<BigComplex>,
    mut zeros: Vec<BigComplex>,
    prec: u32,
    work: u32,
    cleanup: bool,
    _converged: bool,
) -> Result<Vec<BigComplex>, PolyError> {
    let one = BigFloat::one(work);
    let residual = BigFloat::from_natural(
        malachite_nz::natural::Natural::from(1u32),
        false,
        12 - prec as i64,
        work,
    );
    for r in roots.iter_mut() {
        if cleanup {
            let scale = r.re.abs().max(&one);
            let limit = scale.mul(&residual, work);
            if r.im.abs().cmp(&limit) == Ordering::Less {
                r.im = BigFloat::zero(prec);
            }
        }
        r.re = r.re.round(prec);
        r.im = r.im.round(prec);
    }
    zeros.extend(std::mem::take(roots));
    let mut all = zeros;
    all.iter_mut().for_each(|z| *z = z.round(prec));
    sort_roots(&mut all);
    Ok(all)
}

/// Numerical roots of a univariate polynomial in `var`.
pub fn numerical_roots_mp(
    p: &MPoly,
    var: usize,
    arena: &Arena,
    prec_bits: u32,
) -> Result<Vec<BigComplex>, PolyError> {
    let prec = prec_bits.max(53);
    let dense = dense_coeffs_in(p, var, arena).ok_or(PolyError::NonPolynomial)?;
    if dense.is_empty() {
        return Err(PolyError::NonPolynomial);
    }
    let big = arena.big_for(p.ctx.region);
    let mut desc: Vec<BigComplex> = Vec::with_capacity(dense.len());
    for &c in dense.iter().rev() {
        let bf = BigFloat::from_coeff8(c, big, prec);
        desc.push(BigComplex::from_real(bf));
    }
    numerical_roots_mp_coeffs(&desc, prec, 500, true)
}

/// Small helper used by tests: compare a root with `(re, im)` decimals.
pub fn root_close(z: &BigComplex, re: &str, im: &str, tol: &str, prec: u32) -> bool {
    let re = BigFloat::parse_decimal(re, prec).expect("decimal");
    let im = BigFloat::parse_decimal(im, prec).expect("decimal");
    let tol = BigFloat::parse_decimal(tol, prec).expect("decimal");
    let dr = z.re.sub(&re, prec).abs();
    let di = z.im.sub(&im, prec).abs();
    dr.cmp(&tol) != Ordering::Greater && di.cmp(&tol) != Ordering::Greater
}

use zym_core::sort::ZymSort;
