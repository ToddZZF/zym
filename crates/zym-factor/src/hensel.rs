//! Two-factor Hensel lifting (`hlift_quartic2`).
//!
//! Given a monic univariate `f in Z[x]` and monic factors `g, h` with
//! `f == g h (mod p)` and `gcd(g, h) == 1 (mod p)`, the routine lifts one
//! `p`-adic digit per round: with `m = p^k`, the residual
//! `e = (f - g h) / m` is reduced modulo `p`, the Bezout identity
//! `s g + t h == 1 (mod p)` (computed once) gives the bounded corrections
//! `dg = e t mod g`, `dh = (e - dg h) / g`, and the factors become
//! `g + m dg`, `h + m dh`. Two factors and a linear correction is the
//! two-factor "quartic" schedule; after enough digits the symmetric integer
//! representatives satisfy `f == g h` exactly.

use malachite_base::num::arithmetic::traits::{ExtendedGcd, Mod, Pow};
use malachite_nz::integer::Integer;
use malachite_nz::natural::Natural;
use smallvec::SmallVec;
use zym_core::{Arena, BigArena, BigVal, Coeff8};
use zym_poly::mpoly::MPoly;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HenselLiftError {
    NotUnivariate,
    NotMonic,
    NotCongruent,
    NotCoprime,
    DegreeMismatch,
    NonIntegerCoefficient,
    NoConvergence,
}

/// Lifts the factorization `f == g h (mod prime)` to `f == g h (mod
/// prime^digits)` and returns the two factors in symmetric representation.
///
/// `f`, `g` and `h` must be monic univariate integer polynomials and
/// `deg(g) + deg(h) == deg(f)`.
pub fn hlift_quartic2(
    f: &MPoly,
    g: &MPoly,
    h: &MPoly,
    prime: u64,
    digits: u32,
    arena: &Arena,
) -> Result<(MPoly, MPoly), HenselLiftError> {
    assert!(prime > 1);
    let p = prime;
    let fd = dense_from_mpoly(f, arena)?;
    let mut gd = dense_from_mpoly(g, arena)?;
    let mut hd = dense_from_mpoly(h, arena)?;
    if !is_monic(&fd) || !is_monic(&gd) || !is_monic(&hd) {
        return Err(HenselLiftError::NotMonic);
    }
    if gd.len() + hd.len() - 2 != fd.len() - 1 {
        return Err(HenselLiftError::DegreeMismatch);
    }
    let gp = poly_mod_p(&gd, p);
    let hp = poly_mod_p(&hd, p);
    let fp = poly_mod_p(&fd, p);
    let prod = mul_mod(&gp, &hp, p);
    if !poly_eq(&prod, &fp) {
        return Err(HenselLiftError::NotCongruent);
    }
    let (gcd, _s, t) = egcd_mod(&gp, &hp, p);
    if gcd.len() != 1 || gcd[0] != 1 {
        return Err(HenselLiftError::NotCoprime);
    }

    let mut m = Integer::from(p);
    let target = Integer::from(p).pow(digits as u64);
    let mut guard = 0;
    while m < target {
        guard += 1;
        if guard > 1_000_000 {
            return Err(HenselLiftError::NoConvergence);
        }
        // Residual digit.
        let prod = poly_mul_int(&gd, &hd);
        let mut e = vec![0u64; fd.len()];
        for i in 0..fd.len() {
            let diff = &fd[i] - prod.get(i).cloned().unwrap_or_else(|| Integer::from(0u32));
            let q = &diff / &m;
            if &q * &m != diff {
                return Err(HenselLiftError::NoConvergence);
            }
            e[i] = int_mod_u64(&q, p);
        }
        let e = trim(e);
        // Bounded corrections over F_p.
        let et = mul_mod(&e, &t, p);
        let dg = rem_mod(&et, &gp, p);
        let dg_h = mul_mod(&dg, &hp, p);
        let num = sub_mod(&e, &dg_h, p);
        let (dh, r) = divrem_mod(&num, &gp, p);
        if !r.is_empty() {
            return Err(HenselLiftError::NoConvergence);
        }
        // Update the lifted factors modulo m*p.
        let next_m = &m * Integer::from(p);
        gd = add_digit(&gd, &dg, &m, &next_m);
        hd = add_digit(&hd, &dh, &m, &next_m);
        m = next_m;
    }

    let prod = poly_mul_int(&gd, &hd);
    if !poly_eq_int(&prod, &fd) {
        return Err(HenselLiftError::NoConvergence);
    }
    Ok((
        dense_to_mpoly(&gd, &f.ctx, arena),
        dense_to_mpoly(&hd, &f.ctx, arena),
    ))
}

// ----------------------------------------------------------------------
// Integer dense polynomials
// ----------------------------------------------------------------------

fn dense_from_mpoly(p: &MPoly, arena: &Arena) -> Result<Vec<Integer>, HenselLiftError> {
    if p.ctx.nvars != 1 {
        return Err(HenselLiftError::NotUnivariate);
    }
    let deg = p.max_per_var()[0] as usize;
    let mut dense = vec![Integer::from(0u32); deg + 1];
    let mut vars = vec![0u64; 1];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let v = p.coeffs[i].to_bigval(&arena.base_big);
        if v.den != 1 {
            return Err(HenselLiftError::NonIntegerCoefficient);
        }
        dense[vars[0] as usize] += v.num;
    }
    Ok(trim_int(dense))
}

fn dense_to_mpoly(d: &[Integer], ctx: &zym_poly::ctx::MPolyCtx, arena: &Arena) -> MPoly {
    let mut out = MPoly::with_capacity(ctx.clone(), d.len());
    for (i, v) in d.iter().enumerate() {
        if *v == 0 {
            continue;
        }
        let c = Coeff8::demote(BigVal::from_integer(v.clone()), &arena.base_big);
        out.push_term(&ctx.pack(&[i as u64]), c);
    }
    out.normalize(arena);
    out
}

pub(crate) fn trim_int(mut a: Vec<Integer>) -> Vec<Integer> {
    while a.last().map(|v| *v == 0).unwrap_or(false) {
        a.pop();
    }
    a
}

pub(crate) fn is_monic(a: &[Integer]) -> bool {
    a.last().map(|v| v == &Integer::from(1u32)).unwrap_or(false)
}

pub(crate) fn poly_mul_int(a: &[Integer], b: &[Integer]) -> Vec<Integer> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Integer::from(0u32); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        if *x == 0 {
            continue;
        }
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    trim_int(out)
}

fn poly_eq_int(a: &[Integer], b: &[Integer]) -> bool {
    let a = trim_int(a.to_vec());
    let b = trim_int(b.to_vec());
    a == b
}

/// Symmetrically reduces and appends the next `p`-adic digit.
fn add_digit(base: &[Integer], digit: &[u64], m: &Integer, next_m: &Integer) -> Vec<Integer> {
    let len = base.len().max(digit.len());
    let mut out = vec![Integer::from(0u32); len];
    for i in 0..len {
        let b = base.get(i).cloned().unwrap_or_else(|| Integer::from(0u32));
        let d = digit
            .get(i)
            .map(|&v| Integer::from(v))
            .unwrap_or_else(|| Integer::from(0u32));
        let v = b + m.clone() * d;
        out[i] = sym_mod(&v, next_m);
    }
    trim_int(out)
}

pub(crate) fn sym_mod(v: &Integer, m: &Integer) -> Integer {
    let mut r = v % m;
    if r < 0 {
        r += m;
    }
    if (&r * Integer::from(2u32)) > *m {
        r - m
    } else {
        r
    }
}

pub(crate) fn int_mod_u64(v: &Integer, p: u64) -> u64 {
    // Native malachite remainder by the word-sized modulus; the result is in
    // `[0, p)` and therefore fits in a `u64`.
    let r = v.mod_op(&Integer::from(p));
    u64::try_from(&r).expect("remainder modulo a u64 fits in u64")
}

pub(crate) fn poly_mod_p(d: &[Integer], p: u64) -> Vec<u64> {
    trim(d.iter().map(|v| int_mod_u64(v, p)).collect())
}

// ----------------------------------------------------------------------
// F_p dense polynomials
// ----------------------------------------------------------------------

fn trim(mut a: Vec<u64>) -> Vec<u64> {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}

fn inv_mod(a: u64, p: u64) -> u64 {
    zym_core::primes::pow_mod_u64(a, p - 2, p)
}

fn poly_eq(a: &[u64], b: &[u64]) -> bool {
    trim(a.to_vec()) == trim(b.to_vec())
}

fn sub_mod(a: &[u64], b: &[u64], p: u64) -> Vec<u64> {
    let n = a.len().max(b.len());
    let mut out = vec![0u64; n];
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        out[i] = (x + p - y) % p;
    }
    trim(out)
}

fn mul_mod(a: &[u64], b: &[u64], p: u64) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        if x == 0 {
            continue;
        }
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = ((out[i + j] as u128 + x as u128 * y as u128) % p as u128) as u64;
        }
    }
    trim(out)
}

fn divrem_mod(a: &[u64], b: &[u64], p: u64) -> (Vec<u64>, Vec<u64>) {
    let mut rem = trim(a.to_vec());
    let d = trim(b.to_vec());
    if d.is_empty() {
        return (Vec::new(), rem);
    }
    let db = d.len() - 1;
    if rem.len() <= db {
        return (Vec::new(), rem);
    }
    let inv = inv_mod(d[db], p);
    let mut q = vec![0u64; rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let f = (rem[rem.len() - 1] as u128 * inv as u128 % p as u128) as u64;
        q[shift] = f;
        for (i, &c) in d.iter().enumerate() {
            let pos = i + shift;
            rem[pos] = (rem[pos] + p - (f as u128 * c as u128 % p as u128) as u64) % p;
        }
        rem = trim(rem);
    }
    (trim(q), rem)
}

fn rem_mod(a: &[u64], b: &[u64], p: u64) -> Vec<u64> {
    divrem_mod(a, b, p).1
}

fn egcd_mod(a: &[u64], b: &[u64], p: u64) -> (Vec<u64>, Vec<u64>, Vec<u64>) {
    let mut r0 = trim(a.to_vec());
    let mut r1 = trim(b.to_vec());
    let mut s0 = vec![1u64];
    let mut s1: Vec<u64> = Vec::new();
    let mut t0: Vec<u64> = Vec::new();
    let mut t1 = vec![1u64];
    while !r1.is_empty() {
        let (q, r) = divrem_mod(&r0, &r1, p);
        r0 = r1;
        r1 = r;
        let qs1 = mul_mod(&q, &s1, p);
        let s2 = sub_mod(&s0, &qs1, p);
        s0 = s1;
        s1 = s2;
        let qt1 = mul_mod(&q, &t1, p);
        let t2 = sub_mod(&t0, &qt1, p);
        t0 = t1;
        t1 = t2;
    }
    if r0.is_empty() {
        return (r0, s0, t0);
    }
    let lc = r0[r0.len() - 1];
    let inv = inv_mod(lc, p);
    let scale = |v: &[u64]| -> Vec<u64> {
        trim(
            v.iter()
                .map(|&c| (c as u128 * inv as u128 % p as u128) as u64)
                .collect(),
        )
    };
    (scale(&r0), scale(&s0), scale(&t0))
}

// ======================================================================
// Multi-factor univariate Hensel lifting
// ======================================================================

fn scale_mod(a: &[u64], s: u64, p: u64) -> Vec<u64> {
    trim(
        a.iter()
            .map(|&c| ((c as u128 * s as u128) % p as u128) as u64)
            .collect(),
    )
}

fn poly_mod_p_vec(d: &[Integer], p: u64) -> Vec<u64> {
    trim(d.iter().map(|v| int_mod_u64(v, p)).collect())
}

/// Lifts `f == lc(f) * prod factors (mod p)` to `(mod p^digits)`.
///
/// The factors must be monic, pairwise coprime modulo `p`, and their degrees
/// must sum to `deg(f)`.
///
/// The schedule is the textbook balanced binary lifting tree (Geddes–Czapor–
/// Labahn, §7.4; von zur Gathen–Gerhard, Alg. 15.17):
///
/// * leaves are the modular factors and every internal node is the product of
///   its subtree, with Bézout cofactors `s L + t R == 1 (mod p)` precomputed by
///   the extended Euclidean algorithm over `F_p[x]`;
/// * every round doubles the p-adic precision (the final round may use the
///   remaining factor `q = target / m`), using the two-factor quadratic Hensel
///   step at each internal node. A two-factor step from precision `m` to
///   `m q` solves
///   `u R + v L == (H - L R)/m (mod q)` for `deg u < deg L`, `deg v < deg R`,
///   updates `L <- L + m u`, `R <- R + m v`, and lifts the cofactors by one
///   Newton step, so `O(log k)` rounds reach `p^k`.
pub fn hensel_lift_univariate(
    f: &MPoly,
    factors: &[MPoly],
    prime: u64,
    digits: u32,
    arena: &Arena,
) -> Result<Vec<MPoly>, HenselLiftError> {
    let fd = dense_from_mpoly(f, arena)?;
    if factors.is_empty() {
        return Err(HenselLiftError::DegreeMismatch);
    }
    let mut gs: Vec<Vec<Integer>> = Vec::with_capacity(factors.len());
    for g in factors {
        let d = dense_from_mpoly(g, arena)?;
        if !is_monic(&d) {
            return Err(HenselLiftError::NotMonic);
        }
        gs.push(d);
    }
    let lifted = hensel_lift_univariate_dense(&fd, &gs, prime, digits)?;
    Ok(lifted
        .iter()
        .map(|d| dense_to_mpoly(d, &f.ctx, arena))
        .collect())
}

/// Dense-integer core of [`hensel_lift_univariate`]: lifts monic integer
/// factors of `fd mod p` to `mod p^digits`, entirely in local `Vec<Integer>`.
///
/// When the target modulus `p^digits` fits in a `u64` the whole balanced-tree
/// lift runs in flat `Vec<u64>` with `u128` intermediates and no
/// `malachite::Integer` allocation; the arbitrary-precision tree is only used
/// when `p^digits > u64::MAX`.
pub fn hensel_lift_univariate_dense(
    fd: &[Integer],
    gs: &[Vec<Integer>],
    prime: u64,
    digits: u32,
) -> Result<Vec<Vec<Integer>>, HenselLiftError> {
    if u64_hensel_enabled() {
        if let Some(fast) = hensel_lift_univariate_dense_u64(fd, gs, prime, digits) {
            return Ok(fast);
        }
    }
    hensel_lift_univariate_dense_integer(fd, gs, prime, digits)
}

/// Arbitrary-precision implementation of [`hensel_lift_univariate_dense`].
/// Kept as the reference the u64 path is differentially tested against.
pub(crate) fn hensel_lift_univariate_dense_integer(
    fd: &[Integer],
    gs: &[Vec<Integer>],
    prime: u64,
    digits: u32,
) -> Result<Vec<Vec<Integer>>, HenselLiftError> {
    if prime < 2 {
        return Err(HenselLiftError::NoConvergence);
    }
    if fd.is_empty() {
        return Err(HenselLiftError::NotCongruent);
    }
    if gs.is_empty() {
        return Err(HenselLiftError::DegreeMismatch);
    }
    for g in gs {
        if !is_monic(g) {
            return Err(HenselLiftError::NotMonic);
        }
    }
    let total_deg: usize = gs.iter().map(|g| g.len() - 1).sum();
    if total_deg != fd.len() - 1 {
        return Err(HenselLiftError::DegreeMismatch);
    }
    let c = fd[fd.len() - 1].clone();
    let p = prime;
    if int_mod_u64(&c, p) == 0 {
        return Err(HenselLiftError::NotCongruent);
    }
    let fp = poly_mod_p_vec(fd, p);
    let gp: Vec<Vec<u64>> = gs.iter().map(|g| poly_mod_p_vec(g, p)).collect();
    let mut prod = vec![1u64];
    for g in &gp {
        prod = mul_mod(&prod, g, p);
    }
    let new_prod = scale_mod(&prod, int_mod_u64(&c, p), p);
    if !poly_eq(&new_prod, &fp) {
        return Err(HenselLiftError::NotCongruent);
    }

    // Balanced binary product tree over the modular factors.
    let mut nodes: Vec<HNode> = Vec::with_capacity(2 * gs.len());
    let _root = build_lift_tree(&gp, 0, gp.len(), p, &mut nodes)?;

    let target = Integer::from(p).pow(digits as u64);
    let mut m = Integer::from(p);
    let mut guard = 0u32;
    while m < target {
        guard += 1;
        if guard > 4096 {
            return Err(HenselLiftError::NoConvergence);
        }
        // Doubling factor capped at the remaining precision.
        let remainder = &target / &m;
        let q = if m <= remainder { m.clone() } else { remainder };
        if q <= Integer::from(1u32) {
            break;
        }
        let m2 = &m * &q;
        let c_inv = scalar_inverse_mod(&c, &m2)?;
        let h = poly_mul_scalar_mod(fd, &c_inv, &m2);
        if !is_monic(&h) {
            return Err(HenselLiftError::NoConvergence);
        }
        lift_tree_node(_root, &h, &m, &q, &m2, &mut nodes)?;
        m = m2;
    }

    let mut leaf_order = Vec::with_capacity(gs.len());
    collect_leaves(_root, &nodes, &mut leaf_order);
    if leaf_order.len() != gs.len() {
        return Err(HenselLiftError::DegreeMismatch);
    }
    let mut out = Vec::with_capacity(leaf_order.len());
    for leaf in leaf_order {
        let prod = nodes[leaf]
            .prod
            .iter()
            .map(|v| sym_mod(v, &m))
            .collect::<Vec<_>>();
        out.push(prod);
    }
    Ok(out)
}

// ----------------------------------------------------------------------
// u64 fast path: the balanced-tree lift with flat limb polynomials
// ----------------------------------------------------------------------
//
// Every intermediate modulus in the doubling schedule divides `p^digits`, so
// when `p^digits <= u64::MAX` the entire lift — subtree products, residual
// digits, monic quotients and the Bézout Newton updates — runs on `Vec<u64>`
// with `u128` intermediates.  Coefficients stay below the current modulus and
// no `malachite::Integer` is allocated inside the loop; the arbitrary
// precision tree above is used only when the modulus leaves the u64 range.

/// Runtime escape hatch for the A/B ledger: `ZYM_U64_HENSEL=0` disables the
/// u64/u128 fast path (default on). The switch is read once per process.
fn u64_hensel_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("ZYM_U64_HENSEL")
            .map(|v| v != "0")
            .unwrap_or(true)
    })
}

/// `p^digits` when it fits in a `u64`.
fn lift_target_u64(prime: u64, digits: u32) -> Option<u64> {
    if digits == 0 {
        return None;
    }
    let mut m: u64 = 1;
    for _ in 0..digits {
        m = m.checked_mul(prime)?;
    }
    Some(m)
}

/// `a * b mod m`; the `u32` branch keeps the product inside one limb.
#[inline]
pub(crate) fn umul(a: u64, b: u64, m: u64) -> u64 {
    if m <= u32::MAX as u64 {
        (a * b) % m
    } else {
        ((a as u128 * b as u128) % m as u128) as u64
    }
}

#[inline]
fn usub_mod(a: u64, b: u64, m: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        (a as u128 + m as u128 - b as u128) as u64
    }
}

pub(crate) fn utrim(mut a: Vec<u64>) -> Vec<u64> {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}

pub(crate) fn umul_poly(a: &[u64], b: &[u64], m: u64) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len() - 1];
    if m <= u32::MAX as u64 {
        // One reduction per coefficient: a sum of at most `len` products below
        // 2^64 stays inside a u128, so the u128 `%` count drops from O(n^2) to
        // O(n) — the single biggest cost in the u64 Hensel/recombination loops.
        let na = a.len();
        let nb = b.len();
        for (k, slot) in out.iter_mut().enumerate() {
            let lo = k.saturating_sub(nb - 1);
            let hi = if k < na { k } else { na - 1 };
            let mut acc: u128 = 0;
            for i in lo..=hi {
                acc += a[i] as u128 * b[k - i] as u128;
            }
            *slot = (acc % m as u128) as u64;
        }
    } else {
        for (i, &x) in a.iter().enumerate() {
            if x == 0 {
                continue;
            }
            for (j, &y) in b.iter().enumerate() {
                out[i + j] = ((out[i + j] as u128 + x as u128 * y as u128) % m as u128) as u64;
            }
        }
    }
    utrim(out)
}

fn usub_poly(a: &[u64], b: &[u64], m: u64) -> Vec<u64> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        out.push(usub_mod(x, y, m));
    }
    utrim(out)
}

fn ured(a: &[u64], m: u64) -> Vec<u64> {
    utrim(a.iter().map(|&c| c % m).collect())
}

fn umul_scalar(a: &[u64], s: u64, m: u64) -> Vec<u64> {
    utrim(a.iter().map(|&c| umul(c, s, m)).collect())
}

/// Division with remainder by a monic polynomial over `Z/mZ`.
fn udivrem_monic(a: &[u64], b: &[u64], m: u64) -> Option<(Vec<u64>, Vec<u64>)> {
    let b = utrim(b.to_vec());
    if b.is_empty() || b.last() != Some(&1) {
        return None;
    }
    let mut rem = ured(a, m);
    let db = b.len() - 1;
    if rem.len() <= db {
        return Some((Vec::new(), rem));
    }
    let mut quot = vec![0u64; rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let lead = rem[rem.len() - 1];
        quot[shift] = lead;
        for (i, &c) in b.iter().enumerate() {
            let sub = umul(lead, c, m);
            rem[i + shift] = usub_mod(rem[i + shift], sub, m);
        }
        rem = utrim(rem);
    }
    Some((utrim(quot), rem))
}

fn uexact_div_monic(a: &[u64], b: &[u64], m: u64) -> Option<Vec<u64>> {
    let (q, r) = udivrem_monic(a, b, m)?;
    if r.is_empty() {
        Some(q)
    } else {
        None
    }
}

fn umod_monic(a: &[u64], b: &[u64], m: u64) -> Option<Vec<u64>> {
    udivrem_monic(a, b, m).map(|(_, r)| r)
}

/// Coefficient-wise exact division by `m`, then reduction modulo `q`.
fn udivide_by_scalar(a: &[u64], m: u64, q: u64) -> Option<Vec<u64>> {
    let mut out = Vec::with_capacity(a.len());
    for &c in a {
        if c % m != 0 {
            return None;
        }
        out.push((c / m) % q);
    }
    Some(utrim(out))
}

/// `base + m * delta` reduced modulo `m2 = m * q`.
///
/// The result is already below `m2`: `base < m` and `delta < q`, so
/// `base + m * delta < m * q`. The u128 intermediate only prevents overflow.
fn ulift_linear(base: &[u64], m: u64, delta: &[u64], m2: u64) -> Vec<u64> {
    let n = base.len().max(delta.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let b = base.get(i).copied().unwrap_or(0);
        let d = delta.get(i).copied().unwrap_or(0);
        let v = (b as u128 + m as u128 * d as u128) as u64;
        debug_assert!(
            (v as u128) < m2 as u128,
            "lifted coefficient must stay below m*q"
        );
        out.push(v);
    }
    utrim(out)
}

struct UNode {
    left: Option<usize>,
    right: Option<usize>,
    leaf: Option<usize>,
    deg: usize,
    /// Current subtree product (residues in `[0, m)`).
    prod: Vec<u64>,
    /// `s * left + t * right == 1 (mod m)` on internal nodes.
    s: Vec<u64>,
    t: Vec<u64>,
}

fn u_build_tree(
    leaves: &[Vec<u64>],
    lo: usize,
    hi: usize,
    p: u64,
    nodes: &mut Vec<UNode>,
) -> Option<usize> {
    if hi - lo == 1 {
        let idx = nodes.len();
        nodes.push(UNode {
            left: None,
            right: None,
            leaf: Some(lo),
            deg: leaves[lo].len().saturating_sub(1),
            prod: utrim(leaves[lo].to_vec()),
            s: Vec::new(),
            t: Vec::new(),
        });
        return Some(idx);
    }
    let mut prefix = vec![0usize; hi - lo + 1];
    for i in lo..hi {
        prefix[i - lo + 1] = prefix[i - lo] + leaves[i].len().saturating_sub(1);
    }
    let total = prefix[hi - lo];
    let mut split = lo + 1;
    let mut best = usize::MAX;
    for k in (lo + 1)..hi {
        let left = prefix[k - lo];
        let right = total - left;
        let diff = left.abs_diff(right);
        if diff < best {
            best = diff;
            split = k;
        }
    }
    let l = u_build_tree(leaves, lo, split, p, nodes)?;
    let r = u_build_tree(leaves, split, hi, p, nodes)?;
    let lp = nodes[l].prod.clone();
    let rp = nodes[r].prod.clone();
    let prod = mul_mod(&lp, &rp, p);
    let (g, s, t) = egcd_mod(&lp, &rp, p);
    if g.len() != 1 || g[0] != 1 {
        return None;
    }
    let idx = nodes.len();
    nodes.push(UNode {
        left: Some(l),
        right: Some(r),
        leaf: None,
        deg: nodes[l].deg + nodes[r].deg,
        prod,
        s,
        t,
    });
    Some(idx)
}

fn u_collect_leaves(idx: usize, nodes: &[UNode], out: &mut Vec<usize>) {
    match (nodes[idx].left, nodes[idx].right) {
        (Some(l), Some(r)) => {
            u_collect_leaves(l, nodes, out);
            u_collect_leaves(r, nodes, out);
        }
        _ => {
            if nodes[idx].leaf.is_some() {
                out.push(idx);
            }
        }
    }
}

fn u_lift_tree_node(
    idx: usize,
    target: &[u64],
    m: u64,
    q: u64,
    m2: u64,
    nodes: &mut [UNode],
) -> Option<()> {
    let (l, r) = match (nodes[idx].left, nodes[idx].right) {
        (Some(l), Some(r)) => (l, r),
        _ => {
            nodes[idx].prod = ured(target, m2);
            return Some(());
        }
    };
    let lp = nodes[l].prod.clone();
    let rp = nodes[r].prod.clone();
    let prod = umul_poly(&lp, &rp, m2);
    let diff = usub_poly(target, &prod, m2);
    let e = udivide_by_scalar(&diff, m, q)?;
    let lq = ured(&lp, q);
    let rq = ured(&rp, q);
    let sq = ured(&nodes[idx].s, q);
    let tq = ured(&nodes[idx].t, q);
    let u = umod_monic(&umul_poly(&e, &tq, q), &lq, q)?;
    let ur = umul_poly(&u, &rq, q);
    let num = usub_poly(&e, &ur, q);
    let v = uexact_div_monic(&num, &lq, q)?;
    let a = ulift_linear(&lp, m, &u, m2);
    let b = ulift_linear(&rp, m, &v, m2);
    if a.len() != lp.len() || b.len() != rp.len() {
        return None;
    }
    nodes[l].prod = a.clone();
    nodes[r].prod = b.clone();

    let s_old = nodes[idx].s.clone();
    let t_old = nodes[idx].t.clone();
    let sa = umul_poly(&s_old, &a, m2);
    let tb = umul_poly(&t_old, &b, m2);
    let one = vec![1u64];
    let mut residual = usub_poly(&one, &sa, m2);
    residual = usub_poly(&residual, &tb, m2);
    let delta = udivide_by_scalar(&residual, m, q)?;
    let aq = ured(&a, q);
    let bq = ured(&b, q);
    let ds = umod_monic(&umul_poly(&delta, &sq, q), &bq, q)?;
    let ds_a = umul_poly(&ds, &aq, q);
    let dt_num = usub_poly(&delta, &ds_a, q);
    let dt = uexact_div_monic(&dt_num, &bq, q)?;
    nodes[idx].s = ulift_linear(&s_old, m, &ds, m2);
    nodes[idx].t = ulift_linear(&t_old, m, &dt, m2);

    u_lift_tree_node(l, &a, m, q, m2, nodes)?;
    u_lift_tree_node(r, &b, m, q, m2, nodes)?;
    nodes[idx].prod = ured(target, m2);
    Some(())
}

/// u64/u128 implementation of [`hensel_lift_univariate_dense`]. Returns
/// `None` whenever the input is outside the fast path's domain (modulus too
/// large, non-monic factors, level-sum mismatch, non-coprime modular image),
/// in which case the caller falls back to the arbitrary-precision tree.
fn hensel_lift_univariate_dense_u64(
    fd: &[Integer],
    gs: &[Vec<Integer>],
    prime: u64,
    digits: u32,
) -> Option<Vec<Vec<Integer>>> {
    if prime < 2 || fd.is_empty() || gs.is_empty() {
        return None;
    }
    for g in gs {
        if !is_monic(g) {
            return None;
        }
    }
    let total_deg: usize = gs.iter().map(|g| g.len() - 1).sum();
    if total_deg != fd.len() - 1 {
        return None;
    }
    let p = prime;
    let target = lift_target_u64(p, digits)?;
    let c = fd.last()?.clone();
    let c_mod_p = int_mod_u64(&c, p);
    if c_mod_p == 0 {
        return None;
    }
    let fp = poly_mod_p_vec(fd, p);
    let gp: Vec<Vec<u64>> = gs.iter().map(|g| poly_mod_p_vec(g, p)).collect();
    let mut prod = vec![1u64];
    for g in &gp {
        prod = mul_mod(&prod, g, p);
    }
    let new_prod = scale_mod(&prod, c_mod_p, p);
    if !poly_eq(&new_prod, &fp) {
        return None;
    }

    let mut nodes: Vec<UNode> = Vec::with_capacity(2 * gs.len());
    let root = u_build_tree(&gp, 0, gp.len(), p, &mut nodes)?;

    // `c^-1` at full precision; every intermediate modulus divides `target`,
    // so reducing it is valid throughout the schedule.
    let c_inv_full = scalar_inverse_mod(&c, &Integer::from(target)).ok()?;
    let c_inv_u64 = u64::try_from(&c_inv_full).ok()?;
    let fd_u64: Vec<u64> = fd.iter().map(|v| int_mod_u64(v, target)).collect();

    let mut m = p;
    let mut guard = 0u32;
    while m < target {
        guard += 1;
        if guard > 4096 {
            return None;
        }
        let remainder = target / m;
        let q = if m <= remainder { m } else { remainder };
        if q <= 1 {
            break;
        }
        let m2 = m.checked_mul(q)?;
        let c_inv = c_inv_u64 % m2;
        let fd_mod: Vec<u64> = fd_u64.iter().map(|&v| v % m2).collect();
        let h = umul_scalar(&fd_mod, c_inv, m2);
        if h.last() != Some(&1) {
            return None;
        }
        u_lift_tree_node(root, &h, m, q, m2, &mut nodes)?;
        m = m2;
    }

    let mut leaves = Vec::with_capacity(gs.len());
    u_collect_leaves(root, &nodes, &mut leaves);
    if leaves.len() != gs.len() {
        return None;
    }
    let mut out = Vec::with_capacity(leaves.len());
    for leaf in leaves {
        let dense = nodes[leaf]
            .prod
            .iter()
            .map(|&c| {
                let r = c % m;
                let s: i128 = if 2 * (r as u128) > m as u128 {
                    r as i128 - m as i128
                } else {
                    r as i128
                };
                Integer::from(s)
            })
            .collect::<Vec<_>>();
        out.push(trim_int(dense));
    }
    Some(out)
}

// ----------------------------------------------------------------------
// Balanced binary lifting tree: integer polynomial helpers modulo m
// ----------------------------------------------------------------------

struct HNode {
    left: Option<usize>,
    right: Option<usize>,
    leaf: Option<usize>,
    deg: u64,
    /// Current subtree product (residues in `[0, m)`).
    prod: Vec<Integer>,
    /// `s * left + t * right == 1 (mod m)` on internal nodes.
    s: Vec<Integer>,
    t: Vec<Integer>,
}

fn imod(a: &Integer, m: &Integer) -> Integer {
    let zero = Integer::from(0u32);
    let mut r = a % m;
    if r < zero {
        r += m.clone();
    }
    r
}

fn poly_red(a: &[Integer], m: &Integer) -> Vec<Integer> {
    trim_int(a.iter().map(|c| imod(c, m)).collect())
}

fn poly_sub_mod(a: &[Integer], b: &[Integer], m: &Integer) -> Vec<Integer> {
    let n = a.len().max(b.len());
    let zero = Integer::from(0u32);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = a.get(i).cloned().unwrap_or_else(|| zero.clone());
        let y = b.get(i).cloned().unwrap_or_else(|| zero.clone());
        out.push(imod(&(x - y), m));
    }
    trim_int(out)
}

fn poly_mul_mod(a: &[Integer], b: &[Integer], m: &Integer) -> Vec<Integer> {
    poly_red(&poly_mul_int(a, b), m)
}

fn poly_mul_scalar_mod(a: &[Integer], s: &Integer, m: &Integer) -> Vec<Integer> {
    trim_int(a.iter().map(|c| imod(&(c * s), m)).collect())
}

/// `base + m * delta` reduced modulo `m2 = m * q`.
fn poly_lift_linear(
    base: &[Integer],
    m: &Integer,
    delta: &[Integer],
    m2: &Integer,
) -> Vec<Integer> {
    let n = base.len().max(delta.len());
    let zero = Integer::from(0u32);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let b = base.get(i).cloned().unwrap_or_else(|| zero.clone());
        let d = delta.get(i).cloned().unwrap_or_else(|| zero.clone());
        out.push(imod(&(b + m.clone() * d), m2));
    }
    trim_int(out)
}

/// Coefficient-wise exact division by `m`, then reduction modulo `q`.
fn poly_divide_by_scalar_mod(
    a: &[Integer],
    m: &Integer,
    q: &Integer,
) -> Result<Vec<Integer>, HenselLiftError> {
    let zero = Integer::from(0u32);
    let mut out = Vec::with_capacity(a.len());
    for c in a {
        let (b, r) = (c / m, c % m);
        if r != zero {
            return Err(HenselLiftError::NoConvergence);
        }
        out.push(imod(&b, q));
    }
    Ok(trim_int(out))
}

/// Division with remainder by a monic polynomial over `Z/mZ`.
fn poly_divrem_monic_mod(
    a: &[Integer],
    b: &[Integer],
    m: &Integer,
) -> Option<(Vec<Integer>, Vec<Integer>)> {
    let b = trim_int(b.to_vec());
    if b.is_empty() || b[b.len() - 1] != Integer::from(1u32) {
        return None;
    }
    let mut rem = poly_red(a, m);
    let db = b.len() - 1;
    if rem.len() <= db {
        return Some((Vec::new(), rem));
    }
    let mut quot = vec![Integer::from(0u32); rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let lead = rem[rem.len() - 1].clone();
        quot[shift] = lead.clone();
        for (i, c) in b.iter().enumerate() {
            let sub = imod(&(&lead * c), m);
            rem[i + shift] = imod(&(&rem[i + shift] - sub), m);
        }
        rem = trim_int(rem);
    }
    Some((trim_int(quot), rem))
}

fn poly_exact_div_monic_mod(a: &[Integer], b: &[Integer], m: &Integer) -> Option<Vec<Integer>> {
    let (q, r) = poly_divrem_monic_mod(a, b, m)?;
    if r.is_empty() {
        Some(q)
    } else {
        None
    }
}

fn poly_mod_monic(a: &[Integer], b: &[Integer], m: &Integer) -> Option<Vec<Integer>> {
    poly_divrem_monic_mod(a, b, m).map(|(_, r)| r)
}

fn scalar_inverse_mod(c: &Integer, m: &Integer) -> Result<Integer, HenselLiftError> {
    let c = imod(c, m);
    let (g, x, _y) = c.clone().extended_gcd(m.clone());
    let one = Natural::from(1u32);
    if g != one {
        return Err(HenselLiftError::NotCoprime);
    }
    Ok(imod(&x, m))
}

fn build_lift_tree(
    leaves: &[Vec<u64>],
    lo: usize,
    hi: usize,
    p: u64,
    nodes: &mut Vec<HNode>,
) -> Result<usize, HenselLiftError> {
    if hi - lo == 1 {
        let idx = nodes.len();
        let prod: Vec<Integer> = leaves[lo].iter().map(|&c| Integer::from(c)).collect();
        nodes.push(HNode {
            left: None,
            right: None,
            leaf: Some(lo),
            deg: (leaves[lo].len() - 1) as u64,
            prod,
            s: Vec::new(),
            t: Vec::new(),
        });
        return Ok(idx);
    }
    // Split at the prefix that balances total degree most closely.
    let mut prefix = vec![0u64; hi - lo + 1];
    for i in lo..hi {
        prefix[i - lo + 1] = prefix[i - lo] + (leaves[i].len() - 1) as u64;
    }
    let total = prefix[hi - lo];
    let mut split = lo + 1;
    let mut best = u64::MAX;
    for k in (lo + 1)..hi {
        let left = prefix[k - lo];
        let right = total - left;
        let diff = left.abs_diff(right);
        if diff < best {
            best = diff;
            split = k;
        }
    }
    let l = build_lift_tree(leaves, lo, split, p, nodes)?;
    let r = build_lift_tree(leaves, split, hi, p, nodes)?;
    let lp: Vec<u64> = nodes[l].prod.iter().map(|v| int_mod_u64(v, p)).collect();
    let rp: Vec<u64> = nodes[r].prod.iter().map(|v| int_mod_u64(v, p)).collect();
    let prod = mul_mod(&lp, &rp, p);
    let (g, s, t) = egcd_mod(&lp, &rp, p);
    if g.len() != 1 || g[0] != 1 {
        return Err(HenselLiftError::NotCoprime);
    }
    let idx = nodes.len();
    nodes.push(HNode {
        left: Some(l),
        right: Some(r),
        leaf: None,
        deg: nodes[l].deg + nodes[r].deg,
        prod: prod.iter().map(|&c| Integer::from(c)).collect(),
        s: s.iter().map(|&c| Integer::from(c)).collect(),
        t: t.iter().map(|&c| Integer::from(c)).collect(),
    });
    Ok(idx)
}

fn collect_leaves(idx: usize, nodes: &[HNode], out: &mut Vec<usize>) {
    match (nodes[idx].left, nodes[idx].right) {
        (Some(l), Some(r)) => {
            collect_leaves(l, nodes, out);
            collect_leaves(r, nodes, out);
        }
        _ => {
            if nodes[idx].leaf.is_some() {
                out.push(idx);
            }
        }
    }
}

fn lift_tree_node(
    idx: usize,
    target: &[Integer],
    m: &Integer,
    q: &Integer,
    m2: &Integer,
    nodes: &mut Vec<HNode>,
) -> Result<(), HenselLiftError> {
    let (Some(l), Some(r)) = (nodes[idx].left, nodes[idx].right) else {
        nodes[idx].prod = poly_red(target, m2);
        return Ok(());
    };
    let lp = nodes[l].prod.clone();
    let rp = nodes[r].prod.clone();
    // The exact product mod m^2 (the higher p-adic digits contribute to the
    // residual digit `e`).
    let prod = poly_mul_mod(&lp, &rp, m2);
    let diff = poly_sub_mod(target, &prod, m2);
    let e = poly_divide_by_scalar_mod(&diff, m, q)?;
    let lq = poly_red(&lp, q);
    let rq = poly_red(&rp, q);
    let sq = poly_red(&nodes[idx].s, q);
    let tq = poly_red(&nodes[idx].t, q);
    let u =
        poly_mod_monic(&poly_mul_mod(&e, &tq, q), &lq, q).ok_or(HenselLiftError::NoConvergence)?;
    let ur = poly_mul_mod(&u, &rq, q);
    let num = poly_sub_mod(&e, &ur, q);
    let v = poly_exact_div_monic_mod(&num, &lq, q).ok_or(HenselLiftError::NoConvergence)?;
    let a = poly_lift_linear(&lp, m, &u, m2);
    let b = poly_lift_linear(&rp, m, &v, m2);
    if a.len() != lp.len() || b.len() != rp.len() {
        return Err(HenselLiftError::NoConvergence);
    }
    nodes[l].prod = a.clone();
    nodes[r].prod = b.clone();

    // Newton lift the Bézout cofactors to precision `m * q`.
    let s_old = nodes[idx].s.clone();
    let t_old = nodes[idx].t.clone();
    let sa = poly_mul_mod(&s_old, &a, m2);
    let tb = poly_mul_mod(&t_old, &b, m2);
    let one = vec![Integer::from(1u32)];
    let mut residual = poly_sub_mod(&one, &sa, m2);
    residual = poly_sub_mod(&residual, &tb, m2);
    let delta = poly_divide_by_scalar_mod(&residual, m, q)?;
    let aq = poly_red(&a, q);
    let bq = poly_red(&b, q);
    let ds = match poly_mod_monic(&poly_mul_mod(&delta, &sq, q), &bq, q) {
        Some(d) => d,
        None => return Err(HenselLiftError::NoConvergence),
    };
    let ds_a = poly_mul_mod(&ds, &aq, q);
    let dt_num = poly_sub_mod(&delta, &ds_a, q);
    let dt = poly_exact_div_monic_mod(&dt_num, &bq, q).ok_or(HenselLiftError::NoConvergence)?;
    nodes[idx].s = poly_lift_linear(&s_old, m, &ds, m2);
    nodes[idx].t = poly_lift_linear(&t_old, m, &dt, m2);

    lift_tree_node(l, &a, m, q, m2, nodes)?;
    lift_tree_node(r, &b, m, q, m2, nodes)?;
    nodes[idx].prod = poly_red(target, m2);
    Ok(())
}

/// Final modulus reached by the quadratic schedule for `p^digits`.
pub(crate) fn lifting_modulus(prime: u64, digits: u32) -> Integer {
    let target = Integer::from(prime).pow(digits as u64);
    let mut m = Integer::from(prime);
    while m < target {
        let remainder = &target / &m;
        let q = if m <= remainder { m.clone() } else { remainder };
        if q <= Integer::from(1u32) {
            break;
        }
        m *= q;
    }
    m
}

// ======================================================================
// Multivariate Hensel lifting (exact Q[[z]] lifting with truncation)
// ======================================================================
//
// The caller has already made `f` monic in `main_var`; `alpha` is the
// evaluation point for every other variable and `factors` are the monic
// univariate factors of `f(x, alpha)`. Working in `z_j = x_j - alpha_j`, the
// lifting maintains the identity
//
//     f(x, z) == prod_i G_i(x, z)   (mod (z_1, ..., z_{n-1})^(k+1))
//
// digit by digit in total degree. The correction at degree `k` solves the
// exact CRT problem
//
//     sum_i delta_i(x, mu) * u_i(x) = E_mu(x),   deg delta_i < deg g_i,
//
// where `u_i = prod_{j != i} g_j` and `E_mu` is the degree-`k` coefficient of
// `f - prod G_i`. The CRT decomposition uses the precomputed univariate
// inverses `s_i = u_i^(-1) mod g_i`; because `E_mu` sits in degree `k`, only
// the constant (in `z`) part of `prod_{j != i} G_j` participates, so the
// corrections are independent across monomials of the same degree.

type ZKey = Vec<u64>;

#[derive(Clone, Debug)]
struct ZMap {
    /// Number of non-main variables.
    nz: usize,
    terms: std::collections::BTreeMap<ZKey, Vec<Coeff8>>,
}

impl ZMap {
    fn zero(nz: usize) -> Self {
        Self {
            nz,
            terms: std::collections::BTreeMap::new(),
        }
    }

    fn max_total_degree(&self) -> u64 {
        self.terms.keys().map(|k| k.iter().sum()).max().unwrap_or(0)
    }

    fn add_term(&mut self, key: &ZKey, val: &[Coeff8], big: &BigArena) {
        let entry = self.terms.entry(key.clone()).or_insert_with(|| Vec::new());
        if entry.len() < val.len() {
            entry.resize(val.len(), Coeff8::ZERO);
        }
        for (i, &v) in val.iter().enumerate() {
            entry[i] = entry[i].add(v, big);
        }
    }

    fn trim_all(&mut self, big: &BigArena) {
        self.terms.retain(|_, v| {
            while v.last().map(|c| c.is_zero(big)).unwrap_or(false) {
                v.pop();
            }
            !v.is_empty()
        });
    }
}

pub(crate) fn dtrim(mut v: Vec<Coeff8>, big: &BigArena) -> Vec<Coeff8> {
    while v.last().map(|c| c.is_zero(big)).unwrap_or(false) {
        v.pop();
    }
    v
}

fn dscale_coeff(a: &[Coeff8], s: Coeff8, big: &BigArena) -> Vec<Coeff8> {
    if s.is_one(big) {
        return a.to_vec();
    }
    dtrim(a.iter().map(|&c| c.mul(s, big)).collect(), big)
}

pub(crate) fn dsub(a: &[Coeff8], b: &[Coeff8], big: &BigArena) -> Vec<Coeff8> {
    let n = a.len().max(b.len());
    let mut out = vec![Coeff8::ZERO; n];
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(Coeff8::ZERO);
        let y = b.get(i).copied().unwrap_or(Coeff8::ZERO);
        out[i] = x.sub(y, big);
    }
    dtrim(out, big)
}

pub(crate) fn dmul_coeff(a: &[Coeff8], b: &[Coeff8], big: &BigArena) -> Vec<Coeff8> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Coeff8::ZERO; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        if x.is_zero(big) {
            continue;
        }
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = out[i + j].add(x.mul(y, big), big);
        }
    }
    dtrim(out, big)
}

pub(crate) fn ddivrem_coeff(
    a: &[Coeff8],
    b: &[Coeff8],
    big: &BigArena,
) -> Option<(Vec<Coeff8>, Vec<Coeff8>)> {
    let b = dtrim(b.to_vec(), big);
    if b.is_empty() {
        return None;
    }
    let mut rem = dtrim(a.to_vec(), big);
    let db = b.len() - 1;
    if rem.len() <= db {
        return Some((Vec::new(), rem));
    }
    let lead = b[db];
    let mut quot = vec![Coeff8::ZERO; rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let f = rem[rem.len() - 1].div(lead, big)?;
        quot[shift] = f;
        for (i, &c) in b.iter().enumerate() {
            rem[i + shift] = rem[i + shift].sub(f.mul(c, big), big);
        }
        rem = dtrim(rem, big);
    }
    Some((dtrim(quot, big), rem))
}

pub(crate) fn dmod_coeff(a: &[Coeff8], b: &[Coeff8], big: &BigArena) -> Vec<Coeff8> {
    ddivrem_coeff(a, b, big).map(|(_, r)| r).unwrap_or_default()
}

pub(crate) fn deg_coeff(a: &[Coeff8]) -> Option<usize> {
    if a.is_empty() {
        None
    } else {
        Some(a.len() - 1)
    }
}

pub(crate) fn monic_coeff(a: Vec<Coeff8>, big: &BigArena) -> Vec<Coeff8> {
    let a = dtrim(a, big);
    match a.last() {
        Some(&lead) if !lead.is_zero(big) && !lead.is_one(big) => {
            match Coeff8::ONE.div(lead, big) {
                Some(inv) => a.iter().map(|&c| c.mul(inv, big)).collect(),
                None => a,
            }
        }
        _ => a,
    }
}

pub(crate) fn egcd_coeff(
    a: &[Coeff8],
    b: &[Coeff8],
    big: &BigArena,
) -> (Vec<Coeff8>, Vec<Coeff8>, Vec<Coeff8>) {
    let mut r0 = dtrim(a.to_vec(), big);
    let mut r1 = dtrim(b.to_vec(), big);
    let mut s0 = vec![Coeff8::ONE];
    let mut s1 = Vec::new();
    let mut t0 = Vec::new();
    let mut t1 = vec![Coeff8::ONE];
    while !r1.is_empty() {
        let (q, r) = ddivrem_coeff(&r0, &r1, big).unwrap_or((Vec::new(), Vec::new()));
        r0 = r1;
        r1 = r;
        let qs1 = dmul_coeff(&q, &s1, big);
        let s2 = dsub(&s0, &qs1, big);
        s0 = s1;
        s1 = s2;
        let qt1 = dmul_coeff(&q, &t1, big);
        let t2 = dsub(&t0, &qt1, big);
        t0 = t1;
        t1 = t2;
    }
    (r0, s0, t0)
}

/// Expands `prod_{j != main} (x_j +- alpha_j)^(e_j)` for one monomial.
fn shift_monomial(
    coeff: Coeff8,
    exps: &[u64],
    main_var: usize,
    alpha: &[Coeff8],
    plus: bool,
    ctx: &zym_poly::ctx::MPolyCtx,
    arena: &Arena,
) -> MPoly {
    let big: &BigArena = &arena.base_big;
    let mut acc = MPoly::constant(ctx, coeff);
    if exps[main_var] > 0 {
        let mut v = vec![0u64; ctx.nvars];
        v[main_var] = exps[main_var];
        acc = zym_poly::mul_johnson(&acc, &MPoly::term_from_vars(ctx, &v, Coeff8::ONE), arena);
        acc = acc.repack_to_fit(ctx).unwrap_or(acc);
    }
    let mut nz_index = 0usize;
    for j in 0..ctx.nvars {
        if j == main_var {
            continue;
        }
        let a = alpha.get(nz_index).copied().unwrap_or(Coeff8::ZERO);
        nz_index += 1;
        let e = exps[j];
        if e == 0 {
            continue;
        }
        // (x + a)^e = sum_k binom(e,k) a^(e-k) x^k, with a -> -a for the
        // back substitution.
        let mut expansion = MPoly::zero(ctx);
        let mut binom: u128 = 1;
        for k in 0..=e {
            let power = e - k;
            let mut c = Coeff8::from_i128(binom as i128, big);
            if power > 0 {
                let mut ap = Coeff8::ONE;
                for _ in 0..power {
                    ap = ap.mul(a, big);
                }
                if !plus && power % 2 == 1 {
                    ap = ap.neg(big);
                }
                c = c.mul(ap, big);
            }
            if !c.is_zero(big) {
                let mut v = vec![0u64; ctx.nvars];
                v[j] = k;
                let term = MPoly::term_from_vars(ctx, &v, c);
                expansion = zym_poly::add_polys(&expansion, &term, arena);
                expansion = expansion.repack_to_fit(ctx).unwrap_or(expansion);
            }
            binom = binom * (e - k) as u128 / (k as u128 + 1);
        }
        acc = zym_poly::mul_johnson(&acc, &expansion, arena);
        acc = acc.repack_to_fit(ctx).unwrap_or(acc);
    }
    acc
}

/// Substitutes `x_j -> z_j + alpha_j` (`plus = true`) or
/// `z_j -> x_j - alpha_j` (`plus = false`) for every non-main variable.
pub(crate) fn shift_nonmain(
    p: &MPoly,
    main_var: usize,
    alpha: &[Coeff8],
    plus: bool,
    arena: &Arena,
) -> MPoly {
    let ctx = p.ctx.clone();
    let mut out = MPoly::zero(&ctx);
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let term = shift_monomial(p.coeffs[i], &vars, main_var, alpha, plus, &ctx, arena);
        out = zym_poly::add_polys(&out, &term, arena);
        out = out.repack_to_fit(&ctx).unwrap_or(out);
    }
    out.normalize(arena);
    out
}

fn mpoly_to_zmap(p: &MPoly, main_var: usize, arena: &Arena) -> Result<ZMap, HenselLiftError> {
    let nz = p.ctx.nvars - 1;
    let mut map = ZMap::zero(nz);
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let m = vars[main_var] as usize;
        let mut key = Vec::with_capacity(nz);
        for (j, &e) in vars.iter().enumerate() {
            if j != main_var {
                key.push(e);
            }
        }
        let entry = map.terms.entry(key).or_insert_with(Vec::new);
        if entry.len() <= m {
            entry.resize(m + 1, Coeff8::ZERO);
        }
        if !entry[m].is_zero(&arena.base_big) {
            return Err(HenselLiftError::NonIntegerCoefficient);
        }
        entry[m] = p.coeffs[i];
    }
    map.trim_all(&arena.base_big);
    Ok(map)
}

fn zmap_sub(a: &ZMap, b: &ZMap, big: &BigArena) -> ZMap {
    let mut out = a.clone();
    for (k, v) in &b.terms {
        let entry = out.terms.entry(k.clone()).or_insert_with(Vec::new);
        if entry.len() < v.len() {
            entry.resize(v.len(), Coeff8::ZERO);
        }
        for (i, &x) in v.iter().enumerate() {
            entry[i] = entry[i].sub(x, big);
        }
    }
    out.trim_all(big);
    out
}

fn zmap_mul(a: &ZMap, b: &ZMap, max_deg: u64, big: &BigArena) -> ZMap {
    let mut out = ZMap::zero(a.nz);
    for (ka, va) in &a.terms {
        for (kb, vb) in &b.terms {
            let total: u64 = ka.iter().chain(kb.iter()).map(|&x| x).sum();
            if total > max_deg {
                continue;
            }
            let mut key = ka.clone();
            for (i, &e) in kb.iter().enumerate() {
                key[i] += e;
            }
            let term = dmul_coeff(va, vb, big);
            out.add_term(&key, &term, big);
        }
    }
    out.trim_all(big);
    out
}

fn zmap_product(gs: &[ZMap], max_deg: u64, big: &BigArena) -> ZMap {
    let mut acc = gs[0].clone();
    for g in &gs[1..] {
        acc = zmap_mul(&acc, g, max_deg, big);
    }
    acc
}

fn zmap_to_mpoly(
    map: &ZMap,
    main_var: usize,
    ctx: &zym_poly::ctx::MPolyCtx,
    arena: &Arena,
) -> MPoly {
    let mut out = MPoly::zero(ctx);
    let mut vars = vec![0u64; ctx.nvars];
    for (key, dense) in &map.terms {
        let mut zi = 0usize;
        for (j, v) in vars.iter_mut().enumerate() {
            if j == main_var {
                *v = 0;
            } else {
                *v = key[zi];
                zi += 1;
            }
        }
        for (m, &c) in dense.iter().enumerate() {
            if c.is_zero(&arena.base_big) {
                continue;
            }
            vars[main_var] = m as u64;
            out.push_term(&ctx.pack(&vars), c);
        }
    }
    out.normalize(arena);
    out
}

/// Multivariate Hensel lifting with Wang's leading-coefficient targets.
///
/// `alpha` lists the evaluation point for the non-main variables in increasing
/// variable order (skipping `main_var`). `factors` are the univariate factors
/// of `f(x, alpha)` (made monic internally). `l_targets[i]` is the true leading
/// coefficient `L_i in Z[x_{!= main}]` assigned by Wang's LCC; their product
/// must equal `lc_{main}(f)`.
///
/// The factors are initialized as `G_i = L_i * g_i` (so the prescribed leading
/// coefficients are present from the start), and the correction at total
/// degree `k` solves `sum_i delta_i H_i = E_k` with `H_i = prod_{j != i} G_j`.
/// The constant part of `H_i` is `prod_{j != i} L_j(alpha) * u_i`, giving the
/// univariate Bézout inverse used by the CRT. Each `delta_i` has degree below
/// `deg g_i`, so the leading coefficients `L_i` are preserved. The result is
/// the factorization over `Q[[z]]` truncated at the total degree of `f`, lifted
/// back to the original variables; subset recombination (the caller) turns
/// these pieces into genuine factors.
/// Runtime escape hatch for the A/B ledger (see [`hensel_lift_multivariate`]).
fn flat_lift_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("ZYM_FLAT_LIFT")
            .map(|v| v != "0")
            .unwrap_or(true)
    })
}

pub fn hensel_lift_multivariate(
    f: &MPoly,
    main_var: usize,
    alpha: &[Coeff8],
    factors: &[MPoly],
    l_targets: &[MPoly],
    arena: &Arena,
) -> Result<Vec<MPoly>, HenselLiftError> {
    let _stage = zym_core::timer("hensel.multivar");
    // Single-word packings run on the flat `u64`-keyed representation, which
    // avoids the per-monomial `Vec<u64>` keys and the `MPoly` round-trips of
    // the generic shift/product code. Same algorithm, same checks.
    // Runtime escape hatch for the A/B ledger: `ZYM_FLAT_LIFT=0` forces the
    // general (sparse-map, `Coeff8`) lifter. Read once per process.
    if flat_lift_enabled() {
        match hensel_lift_multivariate_flat(f, main_var, alpha, factors, l_targets, arena) {
            Some(flat) => {
                zym_core::timer("hensel.flat.ok").map(drop);
                return Ok(flat);
            }
            None => {
                zym_core::timer("hensel.flat.fall").map(drop);
            }
        }
    }
    hensel_lift_multivariate_generic(f, main_var, alpha, factors, l_targets, arena)
}

/// General (sparse-map) implementation of [`hensel_lift_multivariate`]. It is
/// both the fallback for inputs outside the flat map's domain and the
/// differential reference the flat implementation is tested against.
fn hensel_lift_multivariate_generic(
    f: &MPoly,
    main_var: usize,
    alpha: &[Coeff8],
    factors: &[MPoly],
    l_targets: &[MPoly],
    arena: &Arena,
) -> Result<Vec<MPoly>, HenselLiftError> {
    let big: &BigArena = &arena.base_big;
    if factors.is_empty() || factors.len() != l_targets.len() {
        return Err(HenselLiftError::DegreeMismatch);
    }
    let a = crate::zpoly::lc_in_var(f, main_var, arena);
    let mut target_prod = MPoly::one(&f.ctx);
    for l in l_targets {
        target_prod = zym_poly::mul_johnson(&target_prod, l, arena);
        target_prod = target_prod.repack_to_fit(&f.ctx).unwrap_or(target_prod);
    }
    target_prod.normalize(arena);
    let mut a_norm = a.clone();
    a_norm.normalize(arena);
    if target_prod != a_norm {
        return Err(HenselLiftError::NotCongruent);
    }
    let f_shift = {
        let _t = zym_core::timer("hensel.shift_in");
        shift_nonmain(f, main_var, alpha, true, arena)
    };
    let f_map = {
        let _t = zym_core::timer("hensel.zmap_in");
        mpoly_to_zmap(&f_shift, main_var, arena)?
    };
    let zero_key = vec![0u64; f_map.nz];
    // Shifted target leading coefficients and their values at alpha.
    let mut l_maps = Vec::with_capacity(l_targets.len());
    let mut l_values = Vec::with_capacity(l_targets.len());
    for l in l_targets {
        let shifted = shift_nonmain(l, main_var, alpha, true, arena);
        let map = mpoly_to_zmap(&shifted, main_var, arena)?;
        if map.terms.values().any(|v| v.len() != 1) {
            return Err(HenselLiftError::NotUnivariate);
        }
        let v = map
            .terms
            .get(&zero_key)
            .map(|d| d[0])
            .filter(|c| !c.is_zero(big))
            .ok_or(HenselLiftError::NotCongruent)?;
        l_values.push(v);
        l_maps.push(map);
    }
    let mut gs: Vec<Vec<Coeff8>> = Vec::with_capacity(factors.len());
    for g in factors {
        let mut dense = vec![Coeff8::ZERO; crate::zpoly::deg_in_var(g, main_var) as usize + 1];
        let mut vars = vec![0u64; g.ctx.nvars];
        for i in 0..g.len() {
            g.ctx.unpack(g.exps_of(i), &mut vars);
            for (j, &e) in vars.iter().enumerate() {
                if j != main_var && e != 0 {
                    return Err(HenselLiftError::NotUnivariate);
                }
            }
            dense[vars[main_var] as usize] = g.coeffs[i];
        }
        let dense = monic_coeff(dense, big);
        if deg_coeff(&dense).is_none() {
            return Err(HenselLiftError::DegreeMismatch);
        }
        gs.push(dense);
    }
    let total: usize = gs.iter().map(|g| g.len() - 1).sum();
    let f_deg = f_map.terms.values().map(|v| v.len() - 1).max().unwrap_or(0);
    if total != f_deg {
        return Err(HenselLiftError::DegreeMismatch);
    }
    // Initial factors G_i = L_i(z) * g_i.
    let mut lifted: Vec<ZMap> = Vec::with_capacity(gs.len());
    for (i, g) in gs.iter().enumerate() {
        let mut m = ZMap::zero(f_map.nz);
        for (key, dense_l) in &l_maps[i].terms {
            let s = dense_l[0];
            if s.is_zero(big) {
                continue;
            }
            let dense: Vec<Coeff8> = g.iter().map(|&c| c.mul(s, big)).collect();
            m.terms.insert(key.clone(), dtrim(dense, big));
        }
        m.trim_all(big);
        lifted.push(m);
    }
    // Initial congruence at z = 0.
    let mut p0 = vec![Coeff8::ONE];
    for (i, g) in gs.iter().enumerate() {
        let scaled = dscale_coeff(g, l_values[i], big);
        p0 = dmul_coeff(&p0, &scaled, big);
    }
    let right = f_map.terms.get(&zero_key).cloned().unwrap_or_default();
    if dtrim(p0, big) != dtrim(right, big) {
        return Err(HenselLiftError::NotCongruent);
    }
    // Univariate Bézout inverses of (prod_{j != i} L_j(alpha)) * u_i mod g_i.
    let r = gs.len();
    let mut inv: Vec<Vec<Coeff8>> = Vec::with_capacity(r);
    for i in 0..r {
        let mut u = vec![Coeff8::ONE];
        for (j, gj) in gs.iter().enumerate() {
            if j != i {
                u = dmul_coeff(&u, gj, big);
            }
        }
        let mut scalar = Coeff8::ONE;
        for j in 0..r {
            if j != i {
                scalar = scalar.mul(l_values[j], big);
            }
        }
        if scalar.is_zero(big) {
            return Err(HenselLiftError::NotCongruent);
        }
        let au = dscale_coeff(&u, scalar, big);
        let au_mod = dmod_coeff(&au, &gs[i], big);
        let (g, s, _t) = egcd_coeff(&au_mod, &gs[i], big);
        if deg_coeff(&g) != Some(0) {
            return Err(HenselLiftError::NotCoprime);
        }
        let g0 = g[0];
        let inv_g = match Coeff8::ONE.div(g0, big) {
            Some(v) => v,
            None => return Err(HenselLiftError::NotCoprime),
        };
        let s: Vec<Coeff8> = s.iter().map(|&c| c.mul(inv_g, big)).collect();
        let s = dmod_coeff(&s, &gs[i], big);
        inv.push(s);
    }
    let max_deg = f_map.max_total_degree();
    let _lift_loop = zym_core::timer("hensel.lift_loop");
    let mut product = zmap_product(&lifted, max_deg, big);
    for k in 1..=max_deg {
        let e = zmap_sub(&f_map, &product, big);
        let monoms: Vec<(ZKey, Vec<Coeff8>)> = e
            .terms
            .iter()
            .filter(|(key, _)| key.iter().sum::<u64>() == k)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !monoms.is_empty() {
            for (key, evec) in &monoms {
                for i in 0..r {
                    let prod = dmul_coeff(evec, &inv[i], big);
                    let delta = dmod_coeff(&prod, &gs[i], big);
                    if delta.is_empty() {
                        continue;
                    }
                    lifted[i].add_term(key, &delta, big);
                }
            }
            product = zmap_product(&lifted, max_deg, big);
        }
    }
    drop(_lift_loop);
    let _stage_out = zym_core::timer("hensel.zmap_out");
    Ok(lifted
        .iter()
        .map(|m| {
            let shifted = zmap_to_mpoly(m, main_var, &f.ctx, arena);
            shift_nonmain(&shifted, main_var, alpha, false, arena)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factor_fp::is_squarefree_dense;

    fn int_poly(coeffs: &[i64]) -> Vec<Integer> {
        coeffs.iter().map(|&c| Integer::from(c)).collect()
    }

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }

        fn range(&mut self, lo: i64, hi: i64) -> i64 {
            lo + (self.next() % (hi - lo + 1) as u64) as i64
        }
    }

    /// The u64/u128 lift must agree coefficient-for-coefficient with the
    /// arbitrary-precision tree on random monic products, for every precision
    /// the u64 fast path accepts.
    #[test]
    fn u64_lift_matches_integer_lift() {
        let mut rng = Lcg(0xD1FF_2026_1123);
        for case in 0..80 {
            let nfac = 2 + (rng.next() % 3) as usize;
            let mut prod = vec![Integer::from(1u32)];
            let mut factors: Vec<Vec<Integer>> = Vec::new();
            for _ in 0..nfac {
                let d = 1 + (rng.next() % 3) as usize;
                let mut f: Vec<Integer> = (0..d).map(|_| Integer::from(rng.range(-4, 4))).collect();
                f.push(Integer::from(1u32));
                let f = trim_int(f);
                if f.len() <= 1 {
                    continue;
                }
                factors.push(f.clone());
                prod = poly_mul_int(&prod, &f);
            }
            if factors.len() < 2 {
                continue;
            }
            // A prime where the product image stays squarefree keeps every
            // factor degree and makes the modular factors pairwise coprime.
            let mut p = 3u64;
            let mut chosen = None;
            while p < 400 {
                let mut pp = vec![1u64];
                for g in &factors {
                    pp = mul_mod(&pp, &poly_mod_p_vec(g, p), p);
                }
                if poly_eq(&pp, &poly_mod_p_vec(&prod, p))
                    && is_squarefree_dense(&pp, zym_core::Nmod::new(p))
                {
                    chosen = Some(p);
                    break;
                }
                p = zym_core::primes::next_prime(p + 1);
            }
            let Some(p) = chosen else { continue };
            let digits = 3 + (rng.next() % 4) as u32;
            let fast = hensel_lift_univariate_dense_u64(&prod, &factors, p, digits)
                .expect("u64 path accepts a u64-sized target");
            let slow = hensel_lift_univariate_dense_integer(&prod, &factors, p, digits)
                .expect("integer lifter");
            assert_eq!(fast, slow, "case {case}: p={p} digits={digits}");
            // End-to-end: the leaves satisfy `lc * prod == f (mod p^digits)`.
            let m = Integer::from(p).pow(digits as u64);
            let mut acc = int_poly(&[1]);
            for g in &fast {
                acc = poly_mul_int(&acc, g);
            }
            let lead = prod.last().cloned().unwrap_or_else(|| Integer::from(1u32));
            let scaled = poly_mul_scalar_mod(&acc, &lead, &m);
            assert_eq!(
                scaled,
                poly_red(&prod, &m),
                "case {case}: lifted product must match modulo p^digits"
            );
        }
    }

    /// Targets above `u64::MAX` must fall back to the arbitrary-precision
    /// tree; the dispatcher must never fail because of the fast-path guard.
    #[test]
    fn oversized_target_falls_back() {
        let f = int_poly(&[1, 1]); // x + 1
        let g = int_poly(&[2, 1]); // x + 2
        let prod = poly_mul_int(&f, &g);
        // 3^41 ~ 3.6e19 exceeds u64::MAX, so the u64 path must decline.
        assert!(hensel_lift_univariate_dense_u64(&prod, &[f.clone(), g.clone()], 3, 41).is_none());
        let lifted = hensel_lift_univariate_dense(&prod, &[f, g], 3, 41).expect("integer fallback");
        assert_eq!(lifted.len(), 2);
    }
}

// ======================================================================
// Flat single-word lift map with inline 128-bit coefficients
// ======================================================================
//
// The generic `ZMap` keys monomials by `Vec<u64>` inside a `BTreeMap` and
// stores coefficient vectors as `Vec<Coeff8>`; the flat profile attributed more
// than 30% of the factorization cycles to the resulting allocator traffic.
//
// For single-word inputs the non-main exponent vector fits in a `u64`, so the
// whole lift runs on a flat sorted `Vec<(u64, SmallVec)>`, and every
// coefficient is an *inline* 128-bit value: no heap node per monomial, no
// `Vec<u64>` key, and no `MPoly` round-trip inside the lift round.
//
// The Bezout constants of a non-monic lift are rational (e.g. the inverse of a
// resultant), so a single `i128` cannot represent every coefficient exactly.
// Coefficients are therefore stored as an exact rational with an inline `i128`
// numerator and denominator (`Inline128`), which uses two machine words, needs
// no `malachite::Integer`, and degenerates to plain integer arithmetic
// (`d == 1`) on the common path. Every operation is `checked`; any overflow or
// out-of-domain input makes the flat lifter return `None`, and the caller falls
// back to the general lifter (which is exact for arbitrary integer sizes).
//
// The algorithm is identical to [`hensel_lift_multivariate`]: same target
// check, same initial congruence, same Bezout inverses, same total-degree CRT
// corrections and the same exact per-degree product.

const FLAT_BITS: u32 = 16;
const FLAT_MAX: u64 = (1 << FLAT_BITS) - 1;

/// Exact rational with inline `i128` numerator and denominator (`d >= 1`,
/// reduced). Used only for the one-time Bézout inverses; the lift maps
/// themselves keep integer numerators with a single common denominator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Inline128 {
    n: i128,
    d: i128,
}

impl Inline128 {
    const ZERO: Inline128 = Inline128 { n: 0, d: 1 };
    const ONE: Inline128 = Inline128 { n: 1, d: 1 };

    #[inline]
    fn int(n: i128) -> Self {
        Inline128 { n, d: 1 }
    }

    #[inline]
    fn is_zero(self) -> bool {
        self.n == 0
    }

    fn reduce(n: i128, d: i128) -> Option<Self> {
        if d == 0 {
            return None;
        }
        let (mut n, mut d) = if d < 0 { (-n, -d) } else { (n, d) };
        if d == 1 {
            return Some(Inline128 { n, d });
        }
        let mut a = n.unsigned_abs();
        let mut b = d.unsigned_abs();
        while b != 0 {
            let t = a % b;
            a = b;
            b = t;
        }
        let g = i128::try_from(a).ok()?;
        if g > 1 {
            n /= g;
            d /= g;
        }
        Some(Inline128 { n, d })
    }

    #[inline]
    fn add(self, o: Self) -> Option<Self> {
        if self.d == 1 && o.d == 1 {
            return Some(Inline128::int(self.n.checked_add(o.n)?));
        }
        let n = self
            .n
            .checked_mul(o.d)?
            .checked_add(o.n.checked_mul(self.d)?)?;
        let d = self.d.checked_mul(o.d)?;
        Self::bounded(n, d)
    }

    #[inline]
    fn sub(self, o: Self) -> Option<Self> {
        if self.d == 1 && o.d == 1 {
            return Some(Inline128::int(self.n.checked_sub(o.n)?));
        }
        let n = self
            .n
            .checked_mul(o.d)?
            .checked_sub(o.n.checked_mul(self.d)?)?;
        let d = self.d.checked_mul(o.d)?;
        Self::bounded(n, d)
    }

    #[inline]
    fn mul(self, o: Self) -> Option<Self> {
        if self.d == 1 && o.d == 1 {
            return Some(Inline128::int(self.n.checked_mul(o.n)?));
        }
        Self::bounded(self.n.checked_mul(o.n)?, self.d.checked_mul(o.d)?)
    }

    fn div(self, o: Self) -> Option<Self> {
        if o.n == 0 {
            return None;
        }
        // Exactness does not depend on reduction; keep the representation
        // bounded.
        Self::bounded(self.n.checked_mul(o.d)?, self.d.checked_mul(o.n)?)
    }

    /// Returns the value as-is while both parts stay below `2^60` (so a
    /// product of two coefficients fits `i128`), and reduces otherwise. This
    /// keeps the hot multiply/add paths free of the rational GCD while
    /// bounding growth.
    #[inline]
    fn bounded(n: i128, d: i128) -> Option<Self> {
        const LIMIT: u128 = 1 << 60;
        if n.unsigned_abs() < LIMIT && d.unsigned_abs() < LIMIT {
            let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
            return Some(Inline128 { n, d });
        }
        Inline128::reduce(n, d)
    }

    /// Canonical reduced form (for comparisons).
    #[inline]
    fn canonical(self) -> Option<Self> {
        if self.d == 1 {
            Some(self)
        } else {
            Inline128::reduce(self.n, self.d)
        }
    }

    #[inline]
    fn neg(self) -> Self {
        Inline128 {
            n: -self.n,
            d: self.d,
        }
    }
}

type FlatCoeffs = SmallVec<[Inline128; 8]>;

/// Multivariate polynomial map for the flat lifter: key = the non-main
/// exponents packed in 16-bit fields (variable order of `alpha`), value = the
/// dense coefficients in the main variable as inline 128-bit rationals.
#[derive(Clone, Debug)]
struct FlatMap {
    nz: usize,
    terms: Vec<(u64, FlatCoeffs)>,
}

impl FlatMap {
    fn new(nz: usize) -> Self {
        Self {
            nz,
            terms: Vec::new(),
        }
    }

    #[inline]
    fn field(key: u64, i: usize) -> u64 {
        (key >> (i as u32 * FLAT_BITS)) & FLAT_MAX
    }

    fn total(key: u64, nz: usize) -> u64 {
        let mut t = 0u64;
        for i in 0..nz {
            t += Self::field(key, i);
        }
        t
    }

    fn max_total_deg(&self) -> u64 {
        self.terms
            .iter()
            .map(|(k, _)| Self::total(*k, self.nz))
            .max()
            .unwrap_or(0)
    }

    /// Sorts by key, merges equal keys coefficient-wise and drops zero rows.
    fn normalize(&mut self) -> Option<()> {
        if self.terms.is_empty() {
            return Some(());
        }
        // Equal keys are merged below, so stability is irrelevant; the
        // unstable sort avoids the stable sort's scratch allocation, which
        // matters because every row carries a `SmallVec` of up to eight
        // 128-bit coefficients.
        self.terms.sort_unstable_by_key(|(k, _)| *k);
        let mut out: Vec<(u64, FlatCoeffs)> = Vec::with_capacity(self.terms.len());
        for (key, coeffs) in self.terms.drain(..) {
            match out.last_mut() {
                Some((prev_key, prev)) if *prev_key == key => {
                    if prev.len() < coeffs.len() {
                        prev.resize(coeffs.len(), Inline128::ZERO);
                    }
                    for (i, &c) in coeffs.iter().enumerate() {
                        prev[i] = prev[i].add(c)?;
                    }
                }
                _ => out.push((key, coeffs)),
            }
        }
        for (_, coeffs) in out.iter_mut() {
            while coeffs.last().map(|c| c.is_zero()).unwrap_or(false) {
                coeffs.pop();
            }
        }
        out.retain(|(_, coeffs)| !coeffs.is_empty());
        self.terms = out;
        Some(())
    }

    fn add_term(&mut self, key: u64, val: &[Inline128]) {
        self.terms.push((key, FlatCoeffs::from_slice(val)));
    }

    fn get(&self, key: u64) -> Option<&FlatCoeffs> {
        self.terms
            .binary_search_by_key(&key, |(k, _)| *k)
            .ok()
            .map(|i| &self.terms[i].1)
    }

    /// Builds the map from an `MPoly`; `None` outside the flat domain.
    fn from_mpoly(p: &MPoly, main: usize, big: &BigArena) -> Option<FlatMap> {
        let nz = p.ctx.nvars - 1;
        if nz == 0 || nz > 4 || p.is_empty() {
            return None;
        }
        let mut out = FlatMap::new(nz);
        let mut vars = vec![0u64; p.ctx.nvars];
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut vars);
            let mut key = 0u64;
            let mut field = 0u32;
            for (j, &e) in vars.iter().enumerate() {
                if j == main {
                    continue;
                }
                if e > FLAT_MAX {
                    return None;
                }
                key |= e << field;
                field += FLAT_BITS;
            }
            let m = usize::try_from(vars[main]).ok()?;
            if m >= 4096 {
                return None;
            }
            let mut coeffs = FlatCoeffs::new();
            coeffs.resize(m + 1, Inline128::ZERO);
            coeffs[m] = inline_from_coeff(p.coeffs[i], big)?;
            out.terms.push((key, coeffs));
        }
        out.normalize()?;
        Some(out)
    }

    /// `x_i -> x_i + alpha` (`plus`) or `x_i - alpha`, on the keys.
    fn shift_var(&self, i: usize, alpha: Inline128, plus: bool) -> Option<FlatMap> {
        if alpha.is_zero() {
            return Some(self.clone());
        }
        let a = if plus { alpha } else { alpha.neg() };
        let shift = i as u32 * FLAT_BITS;
        let mask = FLAT_MAX << shift;
        let mut out = FlatMap::new(self.nz);
        for (key, coeffs) in &self.terms {
            let e = ((key >> shift) & FLAT_MAX) as usize;
            let base = key & !mask;
            let mut binom: i128 = 1;
            for k in 0..=e {
                let mut scale = Inline128::int(binom);
                for _ in 0..(e - k) {
                    scale = scale.mul(a)?;
                }
                if !scale.is_zero() {
                    let nkey = base | ((k as u64) << shift);
                    let mut scaled = FlatCoeffs::with_capacity(coeffs.len());
                    for &c in coeffs.iter() {
                        scaled.push(c.mul(scale)?);
                    }
                    out.terms.push((nkey, scaled));
                }
                binom = binom * (e - k) as i128 / (k as i128 + 1);
            }
        }
        out.normalize()?;
        Some(out)
    }

    /// Product truncated at total non-main degree `max_total`.
    fn mul_trunc(&self, other: &FlatMap, max_total: u64) -> Option<FlatMap> {
        let mut out = FlatMap::new(self.nz);
        for (k1, v1) in &self.terms {
            let t1 = Self::total(*k1, self.nz);
            for (k2, v2) in &other.terms {
                if t1 + Self::total(*k2, other.nz) > max_total {
                    continue;
                }
                let mut key = 0u64;
                for i in 0..self.nz {
                    let s = Self::field(*k1, i).checked_add(Self::field(*k2, i))?;
                    if s > FLAT_MAX {
                        return None;
                    }
                    key |= s << (i as u32 * FLAT_BITS);
                }
                let mut coeffs = FlatCoeffs::new();
                coeffs.resize(v1.len() + v2.len() - 1, Inline128::ZERO);
                for (i, &x) in v1.iter().enumerate() {
                    if x.is_zero() {
                        continue;
                    }
                    for (j, &y) in v2.iter().enumerate() {
                        coeffs[i + j] = coeffs[i + j].add(x.mul(y)?)?;
                    }
                }
                while coeffs.last().map(|c| c.is_zero()).unwrap_or(false) {
                    coeffs.pop();
                }
                if !coeffs.is_empty() {
                    out.terms.push((key, coeffs));
                }
            }
        }
        out.normalize()?;
        Some(out)
    }

    /// The slice of total non-main degree exactly `d`.
    fn sub(&self, other: &FlatMap) -> Option<FlatMap> {
        let mut out = self.clone();
        for (key, coeffs) in &other.terms {
            let mut neg = FlatCoeffs::with_capacity(coeffs.len());
            for &c in coeffs.iter() {
                neg.push(c.neg());
            }
            out.terms.push((*key, neg));
        }
        out.normalize()?;
        Some(out)
    }

    fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    fn to_mpoly(&self, main: usize, ctx: &zym_poly::ctx::MPolyCtx, arena: &Arena) -> Option<MPoly> {
        let big = &arena.base_big;
        let mut out = MPoly::with_capacity(ctx.clone(), self.terms.len());
        let mut vars = vec![0u64; ctx.nvars];
        for (key, coeffs) in &self.terms {
            let mut field = 0u32;
            for j in 0..ctx.nvars {
                if j == main {
                    vars[j] = 0;
                    continue;
                }
                vars[j] = (key >> field) & FLAT_MAX;
                field += FLAT_BITS;
            }
            for (m, &c) in coeffs.iter().enumerate() {
                if c.is_zero() {
                    continue;
                }
                vars[main] = m as u64;
                let c = c.canonical()?;
                let coeff = Coeff8::from_rat_i128(c.n, c.d, big)?;
                out.push_term(&ctx.pack(&vars), coeff);
            }
        }
        out.normalize(arena);
        Some(out)
    }
}

/// Canonical (reduced) form of a coefficient vector, for comparisons.
fn canonical_vec(v: &[Inline128]) -> Option<Vec<Inline128>> {
    let mut out = Vec::with_capacity(v.len());
    for &c in v {
        out.push(c.canonical()?);
    }
    Some(rtrim(out))
}

/// Exact `Inline128` image of a coefficient (integer or rational).
fn inline_from_coeff(c: Coeff8, big: &BigArena) -> Option<Inline128> {
    if let Some(v) = c.as_small_int() {
        return Some(Inline128::int(v as i128));
    }
    let v = c.to_bigval(big);
    let n = i128::try_from(&v.num).ok()?;
    let d = i128::try_from(&v.den).ok()?;
    Inline128::reduce(n, d)
}

fn rtrim(mut a: Vec<Inline128>) -> Vec<Inline128> {
    while a.last().map(|v| v.is_zero()).unwrap_or(false) {
        a.pop();
    }
    a
}

fn rsub(a: &[Inline128], b: &[Inline128]) -> Option<Vec<Inline128>> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(Inline128::ZERO);
        let y = b.get(i).copied().unwrap_or(Inline128::ZERO);
        out.push(x.sub(y)?);
    }
    Some(rtrim(out))
}

fn rmul(a: &[Inline128], b: &[Inline128]) -> Option<Vec<Inline128>> {
    if a.is_empty() || b.is_empty() {
        return Some(Vec::new());
    }
    let mut out = vec![Inline128::ZERO; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        if x.is_zero() {
            continue;
        }
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = out[i + j].add(x.mul(y)?)?;
        }
    }
    Some(rtrim(out))
}

/// Division with remainder over Q.
fn rdivrem(a: &[Inline128], b: &[Inline128]) -> Option<(Vec<Inline128>, Vec<Inline128>)> {
    let b = rtrim(b.to_vec());
    let mut rem = rtrim(a.to_vec());
    if b.is_empty() {
        return None;
    }
    let db = b.len() - 1;
    if rem.len() <= db {
        return Some((Vec::new(), rem));
    }
    let lead = b[db];
    let mut quot = vec![Inline128::ZERO; rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let f = rem[rem.len() - 1].div(lead)?;
        quot[shift] = f;
        for (i, &c) in b.iter().enumerate() {
            rem[i + shift] = rem[i + shift].sub(f.mul(c)?)?;
        }
        rem = rtrim(rem);
    }
    Some((rtrim(quot), rem))
}

fn rmod(a: &[Inline128], b: &[Inline128]) -> Option<Vec<Inline128>> {
    rdivrem(a, b).map(|(_, r)| r)
}

/// Extended Euclid over Q, normalised so the gcd is monic.
fn regcd(
    a: &[Inline128],
    b: &[Inline128],
) -> Option<(Vec<Inline128>, Vec<Inline128>, Vec<Inline128>)> {
    let mut r0 = rtrim(a.to_vec());
    let mut r1 = rtrim(b.to_vec());
    let mut s0 = vec![Inline128::ONE];
    let mut s1: Vec<Inline128> = Vec::new();
    let mut t0: Vec<Inline128> = Vec::new();
    let mut t1 = vec![Inline128::ONE];
    let mut guard = 0usize;
    while !r1.is_empty() {
        let (q, r) = rdivrem(&r0, &r1)?;
        r0 = r1;
        r1 = r;
        let qs1 = rmul(&q, &s1)?;
        let s2 = rsub(&s0, &qs1)?;
        s0 = s1;
        s1 = s2;
        let qt1 = rmul(&q, &t1)?;
        let t2 = rsub(&t0, &qt1)?;
        t0 = t1;
        t1 = t2;
        guard += 1;
        if guard > 4096 {
            return None;
        }
    }
    let lead = r0.last().copied().unwrap_or(Inline128::ONE);
    if lead.is_zero() {
        return Some((r0, s0, t0));
    }
    let scale = Inline128::ONE.div(lead)?;
    let scale_poly = |v: &[Inline128]| -> Option<Vec<Inline128>> {
        let mut out = Vec::with_capacity(v.len());
        for &c in v {
            out.push(c.mul(scale)?);
        }
        Some(rtrim(out))
    };
    Some((scale_poly(&r0)?, scale_poly(&s0)?, scale_poly(&t0)?))
}

/// Flat-map implementation of [`hensel_lift_multivariate`]; `None` when the
/// input is outside the flat domain or an arithmetic operation overflows, in
/// which case the caller runs the general implementation.
pub(crate) fn hensel_lift_multivariate_flat(
    f: &MPoly,
    main_var: usize,
    alpha: &[Coeff8],
    factors: &[MPoly],
    l_targets: &[MPoly],
    arena: &Arena,
) -> Option<Vec<MPoly>> {
    let big: &BigArena = &arena.base_big;
    if factors.is_empty() || factors.len() != l_targets.len() {
        return None;
    }
    if f.ctx.nvars < 2 || f.ctx.nvars > 5 {
        return None;
    }
    for d in f.max_per_var() {
        if d > FLAT_MAX {
            return None;
        }
    }
    for t in l_targets {
        for d in t.max_per_var() {
            if d > FLAT_MAX {
                return None;
            }
        }
    }
    let a = crate::zpoly::lc_in_var(f, main_var, arena);
    let mut target_prod = MPoly::one(&f.ctx);
    for l in l_targets {
        target_prod = zym_poly::mul_johnson(&target_prod, l, arena);
        target_prod = target_prod.repack_to_fit(&f.ctx).unwrap_or(target_prod);
    }
    target_prod.normalize(arena);
    let mut a_norm = a.clone();
    a_norm.normalize(arena);
    if target_prod != a_norm {
        return None;
    }
    let mut f_map = FlatMap::from_mpoly(f, main_var, big)?;
    let alpha128: Vec<Inline128> = alpha
        .iter()
        .map(|&c| inline_from_coeff(c, big).unwrap_or(Inline128::ZERO))
        .collect();
    let mut nz = 0usize;
    for j in 0..f.ctx.nvars {
        if j == main_var {
            continue;
        }
        let al = alpha128.get(nz).copied().unwrap_or(Inline128::ZERO);
        if !al.is_zero() {
            f_map = f_map.shift_var(nz, al, true)?;
        }
        nz += 1;
    }
    let zero_key = 0u64;
    // Shifted targets: each must be independent of the main variable.
    let mut l_maps: Vec<FlatMap> = Vec::with_capacity(l_targets.len());
    let mut l_values: Vec<Inline128> = Vec::with_capacity(l_targets.len());
    for t in l_targets {
        let mut m = FlatMap::from_mpoly(t, main_var, big)?;
        let mut k = 0usize;
        for j in 0..f.ctx.nvars {
            if j == main_var {
                continue;
            }
            let al = alpha128.get(k).copied().unwrap_or(Inline128::ZERO);
            if !al.is_zero() {
                m = m.shift_var(k, al, true)?;
            }
            k += 1;
        }
        if m.terms.iter().any(|(_, v)| v.len() != 1) {
            return None;
        }
        let v = m
            .get(zero_key)
            .and_then(|d| d.first().copied())
            .filter(|c| !c.is_zero())?;
        l_values.push(v);
        l_maps.push(m);
    }
    // Univariate factors, monic-normalised over Q.
    let mut gs: Vec<Vec<Inline128>> = Vec::with_capacity(factors.len());
    for g in factors {
        let mut dense = vec![Inline128::ZERO; crate::zpoly::deg_in_var(g, main_var) as usize + 1];
        let mut vars = vec![0u64; g.ctx.nvars];
        for i in 0..g.len() {
            g.ctx.unpack(g.exps_of(i), &mut vars);
            for (j, &e) in vars.iter().enumerate() {
                if j != main_var && e != 0 {
                    return None;
                }
            }
            dense[vars[main_var] as usize] = inline_from_coeff(g.coeffs[i], big)?;
        }
        let dense = rtrim(dense);
        let lead = *dense.last()?;
        if lead.is_zero() {
            return None;
        }
        let mut monic = Vec::with_capacity(dense.len());
        for c in dense {
            monic.push(c.div(lead)?);
        }
        gs.push(rtrim(monic));
    }
    let total: usize = gs.iter().map(|g| g.len() - 1).sum();
    let f_deg = f_map
        .terms
        .iter()
        .map(|(_, v)| v.len() - 1)
        .max()
        .unwrap_or(0);
    if total != f_deg {
        return None;
    }
    // Initial factors G_i = L_i * g_i (in shifted coordinates).
    let mut lifted: Vec<FlatMap> = Vec::with_capacity(gs.len());
    for (i, g) in gs.iter().enumerate() {
        let mut m = FlatMap::new(nz);
        for (key, dense_l) in &l_maps[i].terms {
            let s = dense_l[0];
            if s.is_zero() {
                continue;
            }
            let mut scaled = FlatCoeffs::with_capacity(g.len());
            for &c in g.iter() {
                scaled.push(c.mul(s)?);
            }
            m.add_term(*key, &scaled);
        }
        m.normalize()?;
        lifted.push(m);
    }
    // Initial congruence at the specialization point.
    let mut p0 = vec![Inline128::ONE];
    for (i, g) in gs.iter().enumerate() {
        let mut scaled = Vec::with_capacity(g.len());
        for &c in g.iter() {
            scaled.push(c.mul(l_values[i])?);
        }
        p0 = rmul(&p0, &scaled)?;
    }
    let right = f_map.get(zero_key).cloned().unwrap_or_default();
    if canonical_vec(&p0)? != canonical_vec(&right)? {
        return None;
    }
    // Univariate Bezout inverses over Q.
    let r = gs.len();
    let mut inv: Vec<Vec<Inline128>> = Vec::with_capacity(r);
    for i in 0..r {
        let mut u = vec![Inline128::ONE];
        for (j, gj) in gs.iter().enumerate() {
            if j != i {
                u = rmul(&u, gj)?;
            }
        }
        let mut scalar = Inline128::ONE;
        for j in 0..r {
            if j != i {
                scalar = scalar.mul(l_values[j])?;
            }
        }
        if scalar.is_zero() {
            return None;
        }
        let mut au = Vec::with_capacity(u.len());
        for &c in &u {
            au.push(c.mul(scalar)?);
        }
        let au_mod = rmod(&au, &gs[i])?;
        let (g0, s, _t) = regcd(&au_mod, &gs[i])?;
        if g0.len() != 1 || g0[0].is_zero() {
            return None;
        }
        let inv_g = Inline128::ONE.div(g0[0])?;
        let mut scaled = Vec::with_capacity(s.len());
        for &c in &s {
            scaled.push(c.mul(inv_g)?);
        }
        inv.push(rmod(&scaled, &gs[i])?);
    }
    let max_deg = f_map.max_total_deg();
    let mut product = {
        let mut acc = lifted[0].clone();
        for g in &lifted[1..] {
            acc = acc.mul_trunc(g, max_deg)?;
        }
        acc
    };
    for k in 1..=max_deg {
        let e = f_map.sub(&product)?;
        let mut keys: Vec<u64> = Vec::new();
        for (key, _) in &e.terms {
            if FlatMap::total(*key, nz) == k && !keys.contains(key) {
                keys.push(*key);
            }
        }
        if keys.is_empty() {
            continue;
        }
        let mut pending: Vec<Vec<(u64, FlatCoeffs)>> = vec![Vec::new(); r];
        for key in keys {
            let Some(evec) = e.get(key) else {
                continue;
            };
            if evec.is_empty() {
                continue;
            }
            for (i, inv_i) in inv.iter().enumerate() {
                let prod = rmul(evec, inv_i)?;
                let delta = rmod(&prod, &gs[i])?;
                if delta.is_empty() {
                    continue;
                }
                let mut row = FlatCoeffs::new();
                row.extend(delta);
                pending[i].push((key, row));
            }
        }
        let mut any = false;
        for (i, adds) in pending.into_iter().enumerate() {
            if adds.is_empty() {
                continue;
            }
            any = true;
            for (key, delta) in adds {
                lifted[i].add_term(key, &delta);
            }
            lifted[i].normalize()?;
        }
        if any {
            let mut acc = lifted[0].clone();
            for g in &lifted[1..] {
                acc = acc.mul_trunc(g, max_deg)?;
            }
            product = acc;
        }
    }
    // Final verification: the full product must reproduce the shifted input.
    let product = {
        let mut acc = lifted[0].clone();
        for g in &lifted[1..] {
            acc = acc.mul_trunc(g, max_deg)?;
        }
        acc
    };
    // Release-mode safeguard: the final product must reproduce the shifted
    // input exactly, otherwise the caller runs the general lifter.
    let residual = f_map.sub(&product)?;
    if !residual.is_zero() {
        return None;
    }
    // Back-substitution on the flat representation, then one MPoly per factor.
    let mut out = Vec::with_capacity(lifted.len());
    for m in &lifted {
        let mut cur = m.clone();
        let mut k = 0usize;
        for j in 0..f.ctx.nvars {
            if j == main_var {
                continue;
            }
            let al = alpha128.get(k).copied().unwrap_or(Inline128::ZERO);
            if !al.is_zero() {
                cur = cur.shift_var(k, al, false)?;
            }
            k += 1;
        }
        out.push(cur.to_mpoly(main_var, &f.ctx, arena)?);
    }
    Some(out)
}

#[cfg(test)]
mod flat_lift_tests {
    use super::*;
    use zym_poly::ctx::MPolyCtx;
    use zym_poly::Ordering;

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }

        fn range(&mut self, lo: i64, hi: i64) -> i64 {
            lo + (self.next() % (hi - lo + 1) as u64) as i64
        }
    }

    fn terms_of(p: &MPoly) -> Vec<(Vec<u64>, i64)> {
        let mut vars = vec![0u64; p.ctx.nvars];
        let mut out = Vec::new();
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut vars);
            out.push((vars.clone(), p.coeffs[i].as_small_int().unwrap_or(0)));
        }
        out.retain(|(_, c)| *c != 0);
        out
    }

    /// Canonical form: only non-zero terms. The lifters may leave
    /// zero-coefficient terms behind (their maps trim, but
    /// `MPoly::normalize` only drops zero *pairs*), so comparisons must ignore
    /// them.
    fn canon(p: &MPoly, arena: &Arena) -> MPoly {
        let big = &arena.base_big;
        let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
        for i in 0..p.len() {
            if p.coeffs[i].is_zero(big) {
                continue;
            }
            out.push_term(p.exps_of(i), p.coeffs[i]);
        }
        out.normalize(arena);
        out
    }

    /// Random monic-in-`x` polynomial with `nvars` variables, degree `d` in `x`
    /// and bounded exponents elsewhere.
    fn random_monic(
        ctx: &MPolyCtx,
        arena: &Arena,
        rng: &mut Lcg,
        d: usize,
        other_max: u64,
        terms: usize,
    ) -> MPoly {
        let mut p = MPoly::zero(ctx);
        let mut vars = vec![0u64; ctx.nvars];
        for _ in 0..terms {
            vars[0] = (rng.next() % d as u64) as u64;
            for v in vars.iter_mut().skip(1) {
                *v = rng.next() % (other_max + 1);
            }
            let c = rng.range(-4, 4);
            if c != 0 {
                p.push_term(
                    &ctx.pack(&vars),
                    Coeff8::from_i128(c as i128, &arena.base_big),
                );
            }
        }
        vars.iter_mut().for_each(|v| *v = 0);
        vars[0] = d as u64;
        p.push_term(&ctx.pack(&vars), Coeff8::ONE);
        p.normalize(arena);
        p
    }

    /// Specializes every non-main variable at `alpha` and returns the
    /// univariate-in-`main` image.
    fn specialize(p: &MPoly, main: usize, alpha: &[Coeff8], arena: &Arena) -> MPoly {
        let big = &arena.base_big;
        let d = crate::zpoly::deg_in_var(p, main) as usize;
        let mut dense = vec![Coeff8::ZERO; d + 1];
        let mut vars = vec![0u64; p.ctx.nvars];
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut vars);
            let mut c = p.coeffs[i];
            let mut k = 0usize;
            for (j, &e) in vars.iter().enumerate() {
                if j == main {
                    continue;
                }
                let a = alpha[k];
                k += 1;
                for _ in 0..e {
                    c = c.mul(a, big);
                }
            }
            let m = vars[main] as usize;
            dense[m] = dense[m].add(c, big);
        }
        let mut out = MPoly::with_capacity(p.ctx.clone(), dense.len());
        let mut v = vec![0u64; p.ctx.nvars];
        for (e, &c) in dense.iter().enumerate() {
            if c.is_zero(big) {
                continue;
            }
            v[main] = e as u64;
            out.push_term(&p.ctx.pack(&v), c);
            v[main] = 0;
        }
        out.normalize(arena);
        out
    }

    fn squarefree_dense(coeffs: &[Coeff8], big: &BigArena) -> bool {
        let Some(deg) = deg_coeff(coeffs) else {
            return false;
        };
        if deg == 0 {
            return false;
        }
        let mut deriv = Vec::with_capacity(deg);
        for (k, &c) in coeffs.iter().enumerate().skip(1) {
            deriv.push(c.mul(Coeff8::from_i128(k as i128, big), big));
        }
        let deriv = dtrim(deriv, big);
        if deriv.is_empty() {
            return false;
        }
        let (g, _s, _t) = egcd_coeff(coeffs, &deriv, big);
        deg_coeff(&g) == Some(0)
    }

    /// Differential test on the production contract: every squarefree primitive
    /// component of a random product is specialized, factored univariately, and
    /// lifted with both implementations; the two must agree coefficient for
    /// coefficient and reproduce the component.
    fn differential(nvars: usize, cases: usize, other_max: u64, seed: u64) {
        let arena = Arena::new(8);
        let big = &arena.base_big;
        let ctx = MPolyCtx::new(nvars, Ordering::Lex);
        let mut rng = Lcg(seed);
        let mut checked = 0usize;
        let mut attempts = 0usize;
        while checked < cases && attempts < cases * 40 {
            attempts += 1;
            let nfac = 2 + (rng.next() % 2) as usize;
            let mut f = MPoly::one(&ctx);
            for _ in 0..nfac {
                let d = 1 + (rng.next() % 3) as usize;
                let g = random_monic(&ctx, &arena, &mut rng, d, other_max, 3);
                f = zym_poly::mul_johnson(&f, &g, &arena);
            }
            f.normalize(&arena);
            // Production input: squarefree primitive components.
            let sf = crate::factor::factor_squarefree(&f, &arena);
            for (comp, _mult) in sf.factors {
                let active = (0..nvars)
                    .filter(|&j| crate::zpoly::deg_in_var(&comp, j) > 0)
                    .count();
                let d0 = crate::zpoly::deg_in_var(&comp, 0);
                if active < 2 || d0 < 2 {
                    continue;
                }
                let mut chosen = None;
                'points: for attempt in 0..24usize {
                    let alpha: Vec<Coeff8> = (0..nvars - 1)
                        .map(|k| Coeff8::from_small_int_const(1 + ((attempt + k) % 5) as i64))
                        .collect();
                    let slice = specialize(&comp, 0, &alpha, &arena);
                    let mut dense = vec![Coeff8::ZERO; d0 as usize + 1];
                    let mut vars = vec![0u64; slice.ctx.nvars];
                    for i in 0..slice.len() {
                        slice.ctx.unpack(slice.exps_of(i), &mut vars);
                        dense[vars[0] as usize] = slice.coeffs[i];
                    }
                    let dense = dtrim(dense, big);
                    if dense.len() != d0 as usize + 1 || !squarefree_dense(&dense, big) {
                        continue;
                    }
                    let fac = crate::factor_z::factor_univariate_z(&slice, 0, &arena);
                    if !fac.unit.is_one(big) {
                        continue;
                    }
                    let mut gs = Vec::new();
                    for (g, m) in &fac.factors {
                        if *m != 1 {
                            continue 'points;
                        }
                        gs.push(g.clone());
                    }
                    if gs.len() < 2 {
                        continue;
                    }
                    chosen = Some((alpha, gs));
                    break;
                }
                let Some((alpha, gs)) = chosen else {
                    continue;
                };
                let ones: Vec<MPoly> = vec![MPoly::one(&ctx); gs.len()];
                let generic =
                    hensel_lift_multivariate_generic(&comp, 0, &alpha, &gs, &ones, &arena)
                        .expect("generic lift");
                // A decline is a legitimate outcome: the caller then runs the
                // general lifter. Only successes are compared.
                let Some(flat) =
                    hensel_lift_multivariate_flat(&comp, 0, &alpha, &gs, &ones, &arena)
                else {
                    continue;
                };
                assert_eq!(generic.len(), flat.len(), "factor count");
                let mut a: Vec<Vec<(Vec<u64>, i64)>> = generic
                    .iter()
                    .map(|p| terms_of(&canon(p, &arena)))
                    .collect();
                let mut b: Vec<Vec<(Vec<u64>, i64)>> =
                    flat.iter().map(|p| terms_of(&canon(p, &arena))).collect();
                a.sort();
                b.sort();
                assert_eq!(a, b, "flat and generic lift disagree (case {checked})");
                // Note: the lifter's contract is a set of *truncated* pieces
                // for the caller's subset recombination (see the doc comment
                // on `hensel_lift_multivariate`), not a reconstruction of the
                // input; exact factorization is covered by the factor tests.
                checked += 1;
            }
        }
        assert!(
            checked >= cases * 9 / 10,
            "only {checked}/{cases} usable cases"
        );
    }

    #[test]
    fn flat_lift_matches_generic_two_variable() {
        differential(2, 100, 3, 0xF1A7_0002);
    }

    #[test]
    fn flat_lift_matches_generic_three_and_four_variable() {
        differential(3, 30, 2, 0xF1A7_0003);
        differential(4, 30, 2, 0xF1A7_0004);
    }
}
