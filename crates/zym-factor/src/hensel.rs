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
use zym_core::{Arena, BigArena, BigVal, Coeff8};
use zym_poly::mpoly::MPoly;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HliftError {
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
) -> Result<(MPoly, MPoly), HliftError> {
    assert!(prime > 1);
    let p = prime;
    let fd = dense_from_mpoly(f, arena)?;
    let mut gd = dense_from_mpoly(g, arena)?;
    let mut hd = dense_from_mpoly(h, arena)?;
    if !is_monic(&fd) || !is_monic(&gd) || !is_monic(&hd) {
        return Err(HliftError::NotMonic);
    }
    if gd.len() + hd.len() - 2 != fd.len() - 1 {
        return Err(HliftError::DegreeMismatch);
    }
    let gp = poly_mod_p(&gd, p);
    let hp = poly_mod_p(&hd, p);
    let fp = poly_mod_p(&fd, p);
    let prod = mul_mod(&gp, &hp, p);
    if !poly_eq(&prod, &fp) {
        return Err(HliftError::NotCongruent);
    }
    let (gcd, _s, t) = egcd_mod(&gp, &hp, p);
    if gcd.len() != 1 || gcd[0] != 1 {
        return Err(HliftError::NotCoprime);
    }

    let mut m = Integer::from(p);
    let target = Integer::from(p).pow(digits as u64);
    let mut guard = 0;
    while m < target {
        guard += 1;
        if guard > 1_000_000 {
            return Err(HliftError::NoConvergence);
        }
        // Residual digit.
        let prod = poly_mul_int(&gd, &hd);
        let mut e = vec![0u64; fd.len()];
        for i in 0..fd.len() {
            let diff = &fd[i] - prod.get(i).cloned().unwrap_or_else(|| Integer::from(0u32));
            let q = &diff / &m;
            if &q * &m != diff {
                return Err(HliftError::NoConvergence);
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
            return Err(HliftError::NoConvergence);
        }
        // Update the lifted factors modulo m*p.
        let next_m = &m * Integer::from(p);
        gd = add_digit(&gd, &dg, &m, &next_m);
        hd = add_digit(&hd, &dh, &m, &next_m);
        m = next_m;
    }

    let prod = poly_mul_int(&gd, &hd);
    if !poly_eq_int(&prod, &fd) {
        return Err(HliftError::NoConvergence);
    }
    Ok((
        dense_to_mpoly(&gd, &f.ctx, arena),
        dense_to_mpoly(&hd, &f.ctx, arena),
    ))
}

// ----------------------------------------------------------------------
// Integer dense polynomials
// ----------------------------------------------------------------------

fn dense_from_mpoly(p: &MPoly, arena: &Arena) -> Result<Vec<Integer>, HliftError> {
    if p.ctx.nvars != 1 {
        return Err(HliftError::NotUnivariate);
    }
    let deg = p.max_per_var()[0] as usize;
    let mut dense = vec![Integer::from(0u32); deg + 1];
    let mut vars = vec![0u64; 1];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let v = p.coeffs[i].to_bigval(&arena.base_big);
        if v.den != 1 {
            return Err(HliftError::NonIntegerCoefficient);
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
) -> Result<Vec<MPoly>, HliftError> {
    let fd = dense_from_mpoly(f, arena)?;
    if factors.is_empty() {
        return Err(HliftError::DegreeMismatch);
    }
    let mut gs: Vec<Vec<Integer>> = Vec::with_capacity(factors.len());
    for g in factors {
        let d = dense_from_mpoly(g, arena)?;
        if !is_monic(&d) {
            return Err(HliftError::NotMonic);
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
pub fn hensel_lift_univariate_dense(
    fd: &[Integer],
    gs: &[Vec<Integer>],
    prime: u64,
    digits: u32,
) -> Result<Vec<Vec<Integer>>, HliftError> {
    if prime < 2 {
        return Err(HliftError::NoConvergence);
    }
    if fd.is_empty() {
        return Err(HliftError::NotCongruent);
    }
    if gs.is_empty() {
        return Err(HliftError::DegreeMismatch);
    }
    for g in gs {
        if !is_monic(g) {
            return Err(HliftError::NotMonic);
        }
    }
    let total_deg: usize = gs.iter().map(|g| g.len() - 1).sum();
    if total_deg != fd.len() - 1 {
        return Err(HliftError::DegreeMismatch);
    }
    let c = fd[fd.len() - 1].clone();
    let p = prime;
    if int_mod_u64(&c, p) == 0 {
        return Err(HliftError::NotCongruent);
    }
    let fp = poly_mod_p_vec(fd, p);
    let gp: Vec<Vec<u64>> = gs.iter().map(|g| poly_mod_p_vec(g, p)).collect();
    let mut prod = vec![1u64];
    for g in &gp {
        prod = mul_mod(&prod, g, p);
    }
    let new_prod = scale_mod(&prod, int_mod_u64(&c, p), p);
    if !poly_eq(&new_prod, &fp) {
        return Err(HliftError::NotCongruent);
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
            return Err(HliftError::NoConvergence);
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
            return Err(HliftError::NoConvergence);
        }
        lift_tree_node(_root, &h, &m, &q, &m2, &mut nodes)?;
        m = m2;
    }

    let mut leaf_order = Vec::with_capacity(gs.len());
    collect_leaves(_root, &nodes, &mut leaf_order);
    if leaf_order.len() != gs.len() {
        return Err(HliftError::DegreeMismatch);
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
) -> Result<Vec<Integer>, HliftError> {
    let zero = Integer::from(0u32);
    let mut out = Vec::with_capacity(a.len());
    for c in a {
        let (b, r) = (c / m, c % m);
        if r != zero {
            return Err(HliftError::NoConvergence);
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

fn scalar_inverse_mod(c: &Integer, m: &Integer) -> Result<Integer, HliftError> {
    let c = imod(c, m);
    let (g, x, _y) = c.clone().extended_gcd(m.clone());
    let one = Natural::from(1u32);
    if g != one {
        return Err(HliftError::NotCoprime);
    }
    Ok(imod(&x, m))
}

fn build_lift_tree(
    leaves: &[Vec<u64>],
    lo: usize,
    hi: usize,
    p: u64,
    nodes: &mut Vec<HNode>,
) -> Result<usize, HliftError> {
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
        return Err(HliftError::NotCoprime);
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
) -> Result<(), HliftError> {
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
    let u = poly_mod_monic(&poly_mul_mod(&e, &tq, q), &lq, q).ok_or(HliftError::NoConvergence)?;
    let ur = poly_mul_mod(&u, &rq, q);
    let num = poly_sub_mod(&e, &ur, q);
    let v = poly_exact_div_monic_mod(&num, &lq, q).ok_or(HliftError::NoConvergence)?;
    let a = poly_lift_linear(&lp, m, &u, m2);
    let b = poly_lift_linear(&rp, m, &v, m2);
    if a.len() != lp.len() || b.len() != rp.len() {
        return Err(HliftError::NoConvergence);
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
        None => return Err(HliftError::NoConvergence),
    };
    let ds_a = poly_mul_mod(&ds, &aq, q);
    let dt_num = poly_sub_mod(&delta, &ds_a, q);
    let dt = poly_exact_div_monic_mod(&dt_num, &bq, q).ok_or(HliftError::NoConvergence)?;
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

fn mpoly_to_zmap(p: &MPoly, main_var: usize, arena: &Arena) -> Result<ZMap, HliftError> {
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
            return Err(HliftError::NonIntegerCoefficient);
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
pub fn hensel_lift_multivariate(
    f: &MPoly,
    main_var: usize,
    alpha: &[Coeff8],
    factors: &[MPoly],
    l_targets: &[MPoly],
    arena: &Arena,
) -> Result<Vec<MPoly>, HliftError> {
    let big: &BigArena = &arena.base_big;
    if factors.is_empty() || factors.len() != l_targets.len() {
        return Err(HliftError::DegreeMismatch);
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
        return Err(HliftError::NotCongruent);
    }
    let f_shift = shift_nonmain(f, main_var, alpha, true, arena);
    let f_map = mpoly_to_zmap(&f_shift, main_var, arena)?;
    let zero_key = vec![0u64; f_map.nz];
    // Shifted target leading coefficients and their values at alpha.
    let mut l_maps = Vec::with_capacity(l_targets.len());
    let mut l_values = Vec::with_capacity(l_targets.len());
    for l in l_targets {
        let shifted = shift_nonmain(l, main_var, alpha, true, arena);
        let map = mpoly_to_zmap(&shifted, main_var, arena)?;
        if map.terms.values().any(|v| v.len() != 1) {
            return Err(HliftError::NotUnivariate);
        }
        let v = map
            .terms
            .get(&zero_key)
            .map(|d| d[0])
            .filter(|c| !c.is_zero(big))
            .ok_or(HliftError::NotCongruent)?;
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
                    return Err(HliftError::NotUnivariate);
                }
            }
            dense[vars[main_var] as usize] = g.coeffs[i];
        }
        let dense = monic_coeff(dense, big);
        if deg_coeff(&dense).is_none() {
            return Err(HliftError::DegreeMismatch);
        }
        gs.push(dense);
    }
    let total: usize = gs.iter().map(|g| g.len() - 1).sum();
    let f_deg = f_map.terms.values().map(|v| v.len() - 1).max().unwrap_or(0);
    if total != f_deg {
        return Err(HliftError::DegreeMismatch);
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
        return Err(HliftError::NotCongruent);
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
            return Err(HliftError::NotCongruent);
        }
        let au = dscale_coeff(&u, scalar, big);
        let au_mod = dmod_coeff(&au, &gs[i], big);
        let (g, s, _t) = egcd_coeff(&au_mod, &gs[i], big);
        if deg_coeff(&g) != Some(0) {
            return Err(HliftError::NotCoprime);
        }
        let g0 = g[0];
        let inv_g = match Coeff8::ONE.div(g0, big) {
            Some(v) => v,
            None => return Err(HliftError::NotCoprime),
        };
        let s: Vec<Coeff8> = s.iter().map(|&c| c.mul(inv_g, big)).collect();
        let s = dmod_coeff(&s, &gs[i], big);
        inv.push(s);
    }
    let max_deg = f_map.max_total_degree();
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
    Ok(lifted
        .iter()
        .map(|m| {
            let shifted = zmap_to_mpoly(m, main_var, &f.ctx, arena);
            shift_nonmain(&shifted, main_var, alpha, false, arena)
        })
        .collect())
}
