//! Univariate factorization over `F_p`.
//!
//! The inner loops operate on dense `Vec<u64>` coefficient vectors so no
//! `MPolyCtx` packing or per-term allocation is paid inside the modular
//! algorithms.
//!
//! * squarefree decomposition: Yun's algorithm with `p`-th-root extraction
//!   (the Frobenius inverse on `F_p` is the identity, so the root of
//!   `sum a_i x^(ip)` is `sum a_i x^i`);
//! * distinct-degree factorization: `g_d = gcd(f, x^(p^d) - x)`;
//! * equal-degree factorization: Cantor–Zassenhaus for odd `p`, the trace
//!   polynomial `sum_j a^(2^j)` for `p = 2`.
//!
//! All randomness is a fixed SplitMix64 stream seeded from the modulus and the
//! input polynomial, so the output order is byte-for-byte deterministic.

use malachite_base::num::arithmetic::traits::{Parity, Pow};
use malachite_nz::integer::Integer;
use zym_core::Nmod;
use zym_poly::mpoly::NmodMPoly;

use crate::factor::NmodFactorization;

// ----------------------------------------------------------------------
// Dense modular polynomial helpers (ascending coefficients)
// ----------------------------------------------------------------------

pub(crate) fn trim(mut a: Vec<u64>) -> Vec<u64> {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}

fn deg(a: &[u64]) -> Option<usize> {
    if a.is_empty() {
        None
    } else {
        Some(a.len() - 1)
    }
}

fn add(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    let n = a.len().max(b.len());
    let mut out = vec![0u64; n];
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        out[i] = m.add(x, y);
    }
    trim(out)
}

fn sub(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    let n = a.len().max(b.len());
    let mut out = vec![0u64; n];
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        out[i] = m.sub(x, y);
    }
    trim(out)
}

fn mul(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len() - 1];
    // For word-sized moduli the whole convolution fits in a 128-bit
    // accumulator per output coefficient (at most `min(len)` terms below
    // 2^32), so each coefficient is reduced exactly once instead of once per
    // product.
    if m.n < (1u64 << 32) && a.len().min(b.len()) <= 1 << 16 {
        let mut acc = vec![0u128; out.len()];
        for (i, &x) in a.iter().enumerate() {
            if x == 0 {
                continue;
            }
            for (j, &y) in b.iter().enumerate() {
                acc[i + j] += (x as u128) * (y as u128);
            }
        }
        for (dst, &v) in out.iter_mut().zip(acc.iter()) {
            *dst = m.reduce_u128(v);
        }
    } else {
        for (i, &x) in a.iter().enumerate() {
            if x == 0 {
                continue;
            }
            for (j, &y) in b.iter().enumerate() {
                let p = m.mul(x, y);
                out[i + j] = m.add(out[i + j], p);
            }
        }
    }
    trim(out)
}

fn divrem(a: &[u64], b: &[u64], m: Nmod) -> Option<(Vec<u64>, Vec<u64>)> {
    let b = trim(b.to_vec());
    if b.is_empty() {
        return None;
    }
    let mut rem = trim(a.to_vec());
    let db = b.len() - 1;
    if rem.len() <= db {
        return Some((Vec::new(), rem));
    }
    let inv = m.inv(b[db])?;
    // Shoup precomputation for the fixed divisor: one inverse and `len(b)`
    // precomputed quotients, then division-free reductions in the loop.
    let shoup: Vec<u64> = b.iter().map(|&c| m.precompute_shoup(c)).collect();
    let mut quot = vec![0u64; rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let f = m.mul(rem[rem.len() - 1], inv);
        if f != 0 {
            quot[shift] = f;
            for (i, &c) in b.iter().enumerate() {
                let p = m.mul_shoup(f, c, shoup[i]);
                rem[i + shift] = m.sub(rem[i + shift], p);
            }
        }
        rem = trim(rem);
    }
    Some((trim(quot), rem))
}

fn rem(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    // Remainder-only variant of `divrem`: the quotient vector and its writes
    // are dead weight on the `powmod`/EDF hot path, which is where this is
    // called millions of times.
    let b = trim(b.to_vec());
    if b.is_empty() {
        return Vec::new();
    }
    let mut r = trim(a.to_vec());
    let db = b.len() - 1;
    if r.len() <= db {
        return r;
    }
    let Some(inv) = m.inv(b[db]) else {
        return Vec::new();
    };
    let shoup: Vec<u64> = b.iter().map(|&c| m.precompute_shoup(c)).collect();
    while r.len() > db {
        let shift = r.len() - 1 - db;
        let f = m.mul(r[r.len() - 1], inv);
        if f != 0 {
            for (i, &c) in b.iter().enumerate() {
                let p = m.mul_shoup(f, c, shoup[i]);
                r[i + shift] = m.sub(r[i + shift], p);
            }
        }
        r = trim(r);
    }
    r
}

/// Remainder modulo a fixed divisor whose Shoup table was precomputed once.
/// `powmod`/DDF/EDF divide by the same modulus dozens of times, so rebuilding
/// the table on every call was pure overhead.
struct RemPre {
    inv: u64,
    shoup: Vec<u64>,
}

fn rem_pre(a: &[u64], b: &[u64], pre: &RemPre, m: Nmod) -> Vec<u64> {
    let db = b.len() - 1;
    let mut r = trim(a.to_vec());
    if r.len() <= db {
        return r;
    }
    while r.len() > db {
        let shift = r.len() - 1 - db;
        let f = m.mul(r[r.len() - 1], pre.inv);
        if f != 0 {
            for (i, &c) in b.iter().enumerate() {
                let p = m.mul_shoup(f, c, pre.shoup[i]);
                r[i + shift] = m.sub(r[i + shift], p);
            }
        }
        r = trim(r);
    }
    r
}

fn rem_pre_new(b: &[u64], m: Nmod) -> Option<RemPre> {
    let b = trim(b.to_vec());
    if b.is_empty() {
        return None;
    }
    let inv = m.inv(*b.last()?)?;
    let shoup: Vec<u64> = b.iter().map(|&c| m.precompute_shoup(c)).collect();
    Some(RemPre { inv, shoup })
}

fn monic(a: Vec<u64>, m: Nmod) -> Vec<u64> {
    let a = trim(a);
    match a.last() {
        Some(&lead) => match m.inv(lead) {
            Some(inv) if lead != 1 => a.iter().map(|&c| m.mul(c, inv)).collect(),
            _ => a,
        },
        None => a,
    }
}

pub(crate) fn gcd(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    let mut r0 = trim(a.to_vec());
    let mut r1 = trim(b.to_vec());
    while !r1.is_empty() {
        let r = rem(&r0, &r1, m);
        r0 = r1;
        r1 = r;
    }
    monic(r0, m)
}

pub(crate) fn derivative(a: &[u64], m: Nmod) -> Vec<u64> {
    if a.len() <= 1 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(a.len() - 1);
    for (i, &c) in a.iter().enumerate().skip(1) {
        let k = (i as u64) % m.n;
        if k == 0 {
            out.push(0);
        } else {
            out.push(m.mul(c, k));
        }
    }
    trim(out)
}

pub(crate) fn mulmod(a: &[u64], b: &[u64], modulus: &[u64], m: Nmod) -> Vec<u64> {
    rem(&mul(a, b, m), modulus, m)
}

/// `base^exp mod modulus` for a word exponent.
pub(crate) fn powmod(base: &[u64], exp: u64, modulus: &[u64], m: Nmod) -> Vec<u64> {
    let modulus = trim(modulus.to_vec());
    let Some(pre) = rem_pre_new(&modulus, m) else {
        return Vec::new();
    };
    let mut result = vec![1u64];
    let mut b = rem_pre(base, &modulus, &pre, m);
    let mut e = exp;
    while e > 0 {
        if e & 1 == 1 {
            result = rem_pre(&mul(&result, &b, m), &modulus, &pre, m);
        }
        e >>= 1;
        if e > 0 {
            b = rem_pre(&mul(&b, &b, m), &modulus, &pre, m);
        }
    }
    result
}

/// `base^exp mod modulus` with an arbitrary-precision exponent.
fn powmod_int(base: &[u64], exp: &Integer, modulus: &[u64], m: Nmod) -> Vec<u64> {
    let zero = Integer::from(0u32);
    let mut e = exp.clone();
    let mut result = vec![1u64];
    let mut b = rem(base, modulus, m);
    while e != zero {
        if (&e).odd() {
            result = mulmod(&result, &b, modulus, m);
        }
        e >>= 1u32;
        if e != zero {
            b = mulmod(&b, &b, modulus, m);
        }
    }
    result
}

// ----------------------------------------------------------------------
// Deterministic pseudo-random polynomials
// ----------------------------------------------------------------------

fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn seed_for(g: &[u64], m: Nmod, attempt: u64) -> u64 {
    let mut s = splitmix64(m.n ^ 0x5A17_2E49_9C3B_1D07);
    for &c in g {
        s = splitmix64(s ^ c);
    }
    splitmix64(s ^ attempt)
}

fn random_poly(n: usize, mut state: u64, m: Nmod) -> Vec<u64> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        state = splitmix64(state.wrapping_add(0x9E37_79B9_7F4A_7C15));
        out.push(state % m.n);
    }
    trim(out)
}

// ----------------------------------------------------------------------
// Squarefree decomposition
// ----------------------------------------------------------------------

fn pth_root(a: &[u64], p: u64) -> Vec<u64> {
    let p = p as usize;
    if p <= 1 {
        return a.to_vec();
    }
    a.iter().step_by(p).copied().collect()
}

/// Squarefree decomposition `f = unit * prod h_i^i` with monic `h_i`.
fn squarefree(f: &[u64], m: Nmod) -> Vec<(Vec<u64>, u32)> {
    let f = trim(f.to_vec());
    if deg(&f).map(|d| d == 0).unwrap_or(true) {
        return Vec::new();
    }
    let fp = derivative(&f, m);
    if fp.is_empty() {
        // f is a polynomial in x^p; take the p-th root and multiply the
        // multiplicities by p.
        let root = pth_root(&f, m.n);
        let mut out = squarefree(&root, m);
        for (_, e) in out.iter_mut() {
            *e = e.saturating_mul(m.n as u32);
        }
        return out;
    }
    let mut c = gcd(&f, &fp, m);
    let mut w = divrem(&f, &c, m).expect("nonzero gcd").0;
    let mut out = Vec::new();
    let mut i: u32 = 1;
    let mut guard = 0;
    while deg(&w).map(|d| d >= 1).unwrap_or(false) {
        guard += 1;
        if guard > 10_000 {
            break;
        }
        let y = gcd(&w, &c, m);
        let z = divrem(&w, &y, m).expect("nonzero gcd").0;
        if deg(&z).map(|d| d >= 1).unwrap_or(false) {
            out.push((monic(z, m), i));
        }
        w = y;
        c = if deg(&c).map(|d| d >= 1).unwrap_or(false) {
            divrem(&c, &w, m).expect("nonzero gcd").0
        } else {
            vec![1]
        };
        i += 1;
    }
    if deg(&c).map(|d| d >= 1).unwrap_or(false) {
        let root = pth_root(&c, m.n);
        for (h, e) in squarefree(&root, m) {
            out.push((h, e.saturating_mul(m.n as u32)));
        }
    }
    out
}

// ----------------------------------------------------------------------
// Distinct-degree factorization
// ----------------------------------------------------------------------

fn ddf(f: &[u64], m: Nmod) -> Vec<(Vec<u64>, usize)> {
    let mut f = monic(f.to_vec(), m);
    let mut out = Vec::new();
    if f.len() <= 1 {
        return out;
    }
    let mut h = vec![0u64, 1]; // x mod f
    h = rem(&h, &f, m);
    let mut d = 1usize;
    while 2 * d <= deg(&f).unwrap_or(0) {
        h = powmod(&h, m.n, &f, m);
        let x = vec![0u64, 1];
        let hx = sub(&h, &x, m);
        let g = gcd(&f, &hx, m);
        if deg(&g).map(|dg| dg >= 1).unwrap_or(false) {
            out.push((g.clone(), d));
            f = divrem(&f, &g, m).expect("nonzero gcd").0;
            if f.len() <= 1 {
                return out;
            }
            h = rem(&h, &f, m);
        }
        d += 1;
    }
    if deg(&f).map(|dg| dg >= 1).unwrap_or(false) {
        let dg = f.len() - 1;
        out.push((f, dg));
    }
    out
}

// ----------------------------------------------------------------------
// Equal-degree factorization
// ----------------------------------------------------------------------

fn edf(g: Vec<u64>, d: usize, m: Nmod) -> Vec<Vec<u64>> {
    let g = monic(g, m);
    if g.len() <= 1 {
        return Vec::new();
    }
    if g.len() - 1 == d {
        return vec![g];
    }
    if m.n == 2 {
        return edf_trace(g, d, m);
    }
    // Odd p: a^((p^d - 1)/2) mod g, deterministic random a.
    let exp = {
        let p = Integer::from(m.n);
        let mut e = p.pow(d as u64);
        e -= Integer::from(1u32);
        e >>= 1u32;
        e
    };
    let n = g.len() - 1;
    for attempt in 0..4096u64 {
        let state = seed_for(&g, m, attempt ^ ((d as u64) << 32));
        let a = random_poly(n, state, m);
        if a.is_empty() {
            continue;
        }
        let b = powmod_int(&a, &exp, &g, m);
        let one = vec![1u64];
        let b1 = sub(&b, &one, m);
        if b1.is_empty() {
            continue;
        }
        let h = gcd(&g, &b1, m);
        if h.len() > 1 && h.len() < g.len() {
            let q = divrem(&g, &h, m).expect("nonzero gcd").0;
            let mut out = edf(h, d, m);
            out.extend(edf(q, d, m));
            return out;
        }
    }
    panic!("Cantor–Zassenhaus failed to split an equal-degree component");
}

fn edf_trace(g: Vec<u64>, d: usize, m: Nmod) -> Vec<Vec<u64>> {
    let g = monic(g, m);
    if g.len() <= 1 {
        return Vec::new();
    }
    if g.len() - 1 == d {
        return vec![g];
    }
    let n = g.len() - 1;
    for attempt in 0..4096u64 {
        let state = seed_for(&g, m, attempt ^ ((d as u64) << 40) ^ 0x2);
        let a = random_poly(n, state, m);
        if a.is_empty() {
            continue;
        }
        let mut t = rem(&a, &g, m);
        let mut acc = t.clone();
        for _ in 1..d {
            t = mulmod(&t, &t, &g, m);
            acc = add(&acc, &t, m);
        }
        if acc.is_empty() {
            continue;
        }
        let h = gcd(&g, &acc, m);
        if h.len() > 1 && h.len() < g.len() {
            let q = divrem(&g, &h, m).expect("nonzero gcd").0;
            let mut out = edf_trace(h, d, m);
            out.extend(edf_trace(q, d, m));
            return out;
        }
    }
    panic!("trace-based equal-degree factorization failed to split");
}

// ----------------------------------------------------------------------
// Public entry points
// ----------------------------------------------------------------------

/// True when `a` and `a'` are coprime modulo `p`.
pub(crate) fn is_squarefree_dense(a: &[u64], m: Nmod) -> bool {
    let a = trim(a.to_vec());
    if a.len() <= 1 {
        return true;
    }
    let dp = derivative(&a, m);
    if dp.is_empty() {
        return false;
    }
    let g = gcd(&a, &dp, m);
    g.len() == 1
}

/// Number of distinct irreducible factors of a dense polynomial over `F_p`,
/// counted from the distinct-degree blocks only.
///
/// Every DDF block of degree `d` holds `deg(block) / d` irreducibles, so the
/// sum over the squarefree components equals the length of the factor list
/// that [`factor_dense`] would return, without paying for Cantor–Zassenhaus.
pub(crate) fn factor_count_dense(input: &[u64], m: Nmod) -> usize {
    let input = trim(input.to_vec());
    let Some(d) = deg(&input) else {
        return 0;
    };
    if d == 0 {
        return 0;
    }
    let inv = m.inv(input[d]).expect("leading coefficient is nonzero");
    let monic_f: Vec<u64> = input.iter().map(|&c| m.mul(c, inv)).collect();
    let mut count = 0;
    for (sf, _mult) in squarefree(&monic_f, m) {
        for (g, d) in ddf(&sf, m) {
            count += (g.len() - 1) / d;
        }
    }
    count
}

/// Factorizes a dense monic-or-not polynomial over `F_p`.
pub(crate) fn factor_dense(input: &[u64], m: Nmod) -> (u64, Vec<(Vec<u64>, u32)>) {
    let input = trim(input.to_vec());
    let Some(d) = deg(&input) else {
        return (0, Vec::new());
    };
    if d == 0 {
        return (input[0], Vec::new());
    }
    let unit = input[d];
    let inv = m.inv(unit).expect("leading coefficient is nonzero");
    let monic_f: Vec<u64> = input.iter().map(|&c| m.mul(c, inv)).collect();
    let mut factors: Vec<(Vec<u64>, u32)> = Vec::new();
    for (sf, mult) in squarefree(&monic_f, m) {
        for (g, d) in ddf(&sf, m) {
            for h in edf(g, d, m) {
                factors.push((h, mult));
            }
        }
    }
    factors.zym_stable_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)));
    (unit, factors)
}

/// Dense coefficients of a `NmodMPoly` that is univariate in variable 0.
pub(crate) fn dense_from_nmod(p: &NmodMPoly) -> Option<Vec<u64>> {
    let mut out: Vec<u64> = Vec::new();
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for &e in vars.iter().skip(1) {
            if e != 0 {
                return None;
            }
        }
        let e = vars[0] as usize;
        let m = p.mod_ctx;
        if out.len() <= e {
            out.resize(e + 1, 0);
        }
        out[e] = m.add(out[e], p.coeffs[i]);
    }
    Some(trim(out))
}

/// Rebuilds a `NmodMPoly` (variable 0) from dense coefficients.
pub(crate) fn nmod_from_dense(d: &[u64], ctx: &zym_poly::ctx::MPolyCtx, m: Nmod) -> NmodMPoly {
    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, d.len());
    let mut vars = vec![0u64; ctx.nvars];
    for (e, &c) in d.iter().enumerate() {
        if c == 0 {
            continue;
        }
        vars[0] = e as u64;
        out.push_term(&ctx.pack(&vars), c);
        vars[0] = 0;
    }
    out.normalize();
    out
}

/// Factorizes a univariate `NmodMPoly` into monic irreducibles.
pub fn factor_univariate_nmod(p: &NmodMPoly) -> NmodFactorization {
    let m = p.mod_ctx;
    let Some(dense) = dense_from_nmod(p) else {
        panic!("factor_univariate_nmod requires a polynomial in variable 0 only");
    };
    let (unit, factors) = factor_dense(&dense, m);
    let factors = factors
        .into_iter()
        .map(|(h, e)| (nmod_from_dense(&h, &p.ctx, m), e))
        .collect();
    NmodFactorization { unit, factors }
}

// ----------------------------------------------------------------------
// Tests
// ----------------------------------------------------------------------

use zym_core::sort::ZymSort;
#[cfg(test)]
mod tests {
    use super::*;

    fn mul_all(factors: &[(Vec<u64>, u32)], unit: u64, m: Nmod) -> Vec<u64> {
        let mut acc = vec![unit % m.n];
        for (f, e) in factors {
            for _ in 0..*e {
                acc = mul(&acc, f, m);
            }
        }
        acc
    }

    fn is_irreducible(f: &[u64], m: Nmod) -> bool {
        // A polynomial is irreducible iff it has exactly one DDF component of
        // its own degree and EDF cannot split it further.
        let f = monic(f.to_vec(), m);
        let d = f.len() - 1;
        if d <= 1 {
            return true;
        }
        let parts = ddf(&f, m);
        if parts.len() != 1 || parts[0].1 != d {
            return false;
        }
        edf(parts[0].0.clone(), d, m).len() == 1
    }

    #[test]
    fn factors_across_small_primes() {
        for p in [2u64, 3, 5, 17, 65537, 998244353] {
            let m = Nmod::new(p);
            // (x^3 + 2x + 1) * (x^2 + x + 1) * (x + 3)
            let a = vec![1u64 % p, 2 % p, 0, 1 % p];
            let b = vec![1 % p, 1 % p, 1 % p];
            let c = vec![3 % p, 1 % p];
            let mut f = mul(&a, &b, m);
            f = mul(&f, &c, m);
            // Add a repeated factor.
            f = mul(&f, &mul(&b, &b, m), m);
            let (unit, factors) = factor_dense(&f, m);
            assert_eq!(mul_all(&factors, unit, m), trim(f.clone()), "p={p}");
            for (fac, _) in &factors {
                assert!(is_irreducible(fac, m), "p={p} factor={fac:?}");
            }
        }
    }

    #[test]
    fn binary_field_trace_split() {
        let m = Nmod::new(2);
        // x^8 + x^4 + x^3 + x + 1 splits over F_2 into irreducible pieces.
        let f = vec![1, 1, 0, 1, 1, 0, 0, 0, 1];
        let (unit, factors) = factor_dense(&f, m);
        assert_eq!(mul_all(&factors, unit, m), f);
        for (fac, _) in &factors {
            assert!(is_irreducible(fac, m));
        }
    }

    #[test]
    fn factor_count_dense_matches_full_factorization() {
        // DDF-only counting must agree with the EDF-based factor list on
        // random squarefree dense polynomials, monic or not.
        let mut state = 0x5EED_1234_9876_ABCDu64;
        let mut next = || {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        for p in [2u64, 3, 5, 17, 65537, 998244353] {
            let m = Nmod::new(p);
            let mut checked = 0usize;
            let mut attempts = 0usize;
            while checked < 40 && attempts < 4000 {
                attempts += 1;
                let len = 2 + (next() % 12) as usize;
                let f = trim((0..len).map(|_| next() % m.n).collect());
                if f.len() < 2 || !is_squarefree_dense(&f, m) {
                    continue;
                }
                let (_, factors) = factor_dense(&f, m);
                assert_eq!(factor_count_dense(&f, m), factors.len(), "p={p} f={f:?}");
                checked += 1;
            }
            assert!(checked >= 10, "only {checked} squarefree samples for p={p}");
        }
    }
}
