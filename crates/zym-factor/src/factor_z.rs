//! Univariate irreducible factorization over `Z`.
//!
//! Pipeline for every squarefree primitive component:
//!
//! 1. rational-root deflation (cheap linear factors);
//! 2. choose a good odd prime `p` (squarefree image of full degree, minimal
//!    number of modular factors from a bounded DDF-only scout; small inputs
//!    accept the first valid prime);
//! 3. Hensel lift every modular factor to `p^k` beyond the Landau–Mignotte
//!    bound;
//! 4. recombine by exact trial division. `r <= 8` uses the Zassenhaus subset
//!    search with a constant-term filter; `r > 8` additionally runs a
//!    floating-assisted LLL reduction of the logarithmic-derivative trace
//!    lattice to propose candidate subsets before the exhaustive fallback.
//!
//! Non-monic inputs are lifted directly: the modular factors stay monic and
//! the recombination works with `lc * f`, so no `lc^(n-1) f(x / lc)`
//! monicisation is needed.

use malachite_base::num::arithmetic::traits::{CeilingRoot, Gcd, Pow, UnsignedAbs};
use malachite_base::num::logic::traits::SignificantBits;
use malachite_nz::integer::Integer;
use malachite_nz::natural::Natural;
use zym_core::primes::{is_prime_u64, next_prime};
use zym_core::{Arena, BigArena, Coeff8};
use zym_poly::mpoly::MPoly;
use zym_poly::Ordering;

use crate::factor::Factorization;
use crate::factor_fp::{factor_count_dense, factor_dense, is_squarefree_dense};
use crate::hensel::{
    self, dtrim, hensel_lift_univariate, hensel_lift_univariate_dense, int_mod_u64,
    lifting_modulus, poly_mul_int, sym_mod, trim_int,
};
use crate::zpoly;

const MAX_RATIONAL_ROOT_CANDIDATES: usize = 4096;

/// Smallest odd prime tried when selecting the Hensel prime. Larger floors
/// shorten the `p`-adic schedule but widen each digit; A/B-tuned per fixture.
const HENSEL_PRIME_FLOOR: u64 = 3;

// ----------------------------------------------------------------------
// Dense conversions
// ----------------------------------------------------------------------

fn dense_from_mpoly(p: &MPoly, var: usize, arena: &Arena) -> Vec<Coeff8> {
    let big: &BigArena = &arena.base_big;
    let d = zpoly::deg_in_var(p, var) as usize;
    let mut out = vec![Coeff8::ZERO; d + 1];
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        out[vars[var] as usize] = out[vars[var] as usize].add(p.coeffs[i], big);
        vars[var] = 0;
    }
    dtrim(out, big)
}

fn mpoly_from_dense(
    d: &[Coeff8],
    ctx: &zym_poly::ctx::MPolyCtx,
    var: usize,
    arena: &Arena,
) -> MPoly {
    let mut out = MPoly::with_capacity(ctx.clone(), d.len());
    let mut vars = vec![0u64; ctx.nvars];
    for (e, &c) in d.iter().enumerate() {
        if c.is_zero(&arena.base_big) {
            continue;
        }
        vars[var] = e as u64;
        out.push_term(&ctx.pack(&vars), c);
        vars[var] = 0;
    }
    out.normalize(arena);
    out
}

fn mpoly_from_u64(d: &[u64], ctx: &zym_poly::ctx::MPolyCtx, arena: &Arena) -> MPoly {
    let big: &BigArena = &arena.base_big;
    let coeffs: Vec<Coeff8> = d
        .iter()
        .map(|&c| Coeff8::from_i128(c as i128, big))
        .collect();
    mpoly_from_dense(&coeffs, ctx, 0, arena)
}

fn int_from_coeff(c: Coeff8, big: &BigArena) -> Option<Integer> {
    c.to_integer(big)
}

fn dense_int(d: &[Coeff8], big: &BigArena) -> Option<Vec<Integer>> {
    let mut out = Vec::with_capacity(d.len());
    for &c in d {
        out.push(int_from_coeff(c, big)?);
    }
    Some(trim_int(out))
}

fn dense_from_int(d: &[Integer], big: &BigArena) -> Vec<Coeff8> {
    d.iter()
        .map(|v| Coeff8::demote(zym_core::BigVal::from_integer(v.clone()), big))
        .collect()
}

fn content_dense(d: &[Coeff8], big: &BigArena) -> Coeff8 {
    let mut g = Coeff8::ZERO;
    for &c in d {
        let a = if c.is_negative(big) { c.neg(big) } else { c };
        g = match g.gcd(a, big) {
            Some(v) => v,
            None => return Coeff8::ONE,
        };
    }
    g
}

fn primitive_positive_dense(d: &[Coeff8], big: &BigArena) -> Vec<Coeff8> {
    let d = dtrim(d.to_vec(), big);
    if d.is_empty() {
        return d;
    }
    let c = content_dense(&d, big);
    let mut out = if c.is_one(big) || c.is_zero(big) {
        d
    } else {
        let inv = Coeff8::ONE.div(c, big).unwrap_or(Coeff8::ONE);
        d.iter().map(|&x| x.mul(inv, big)).collect()
    };
    out = dtrim(out, big);
    if out.last().map(|c| c.is_negative(big)).unwrap_or(false) {
        for c in out.iter_mut() {
            *c = c.neg(big);
        }
    }
    out
}

// ----------------------------------------------------------------------
// Rational-root deflation
// ----------------------------------------------------------------------

fn divisors_i64(v: i64) -> Vec<i64> {
    let v = v.abs();
    if v == 0 || v > 1_000_000_000 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut i = 1i64;
    while i * i <= v {
        if v % i == 0 {
            out.push(i);
            if i * i != v {
                out.push(v / i);
            }
        }
        i += 1;
    }
    out.sort_unstable();
    out
}

/// Extracts rational roots `x - r` from a primitive dense integer polynomial,
/// leaving the deflated polynomial in `h`. Returns the linear factors.
fn rational_root_deflate(h: &mut Vec<Coeff8>, big: &BigArena) -> Vec<Vec<Coeff8>> {
    let Some(ints) = dense_int(h, big) else {
        return Vec::new();
    };
    if ints.len() <= 1 {
        return Vec::new();
    }
    let Some(c0) = ints[0].to_string().parse::<i64>().ok() else {
        return Vec::new();
    };
    let Some(cn) = ints.last().and_then(|v| v.to_string().parse::<i64>().ok()) else {
        return Vec::new();
    };
    if c0 == 0 || cn == 0 {
        return Vec::new();
    }
    let ps = divisors_i64(c0.abs());
    let qs = divisors_i64(cn.abs());
    if ps.len() * qs.len() * 2 > MAX_RATIONAL_ROOT_CANDIDATES {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > 64 || h.len() <= 1 {
            break;
        }
        let Some(ints) = dense_int(h, big) else {
            break;
        };
        let Some(c0) = ints[0].to_string().parse::<i64>().ok() else {
            break;
        };
        let Some(cn) = ints.last().and_then(|v| v.to_string().parse::<i64>().ok()) else {
            break;
        };
        let mut found: Option<(Coeff8, i128, i128)> = None;
        'search: for &p in &divisors_i64(c0.abs()) {
            for &q in &divisors_i64(cn.abs()) {
                if q == 0 {
                    continue;
                }
                for sign in [1i64, -1] {
                    let r = Coeff8::from_rat_i128((sign as i128) * (p as i128), q as i128, big)
                        .unwrap_or(Coeff8::ZERO);
                    // Evaluate by Horner.
                    let mut acc = Coeff8::ZERO;
                    for &c in h.iter().rev() {
                        acc = acc.mul(r, big).add(c, big);
                    }
                    if acc.is_zero(big) {
                        found = Some((r, (sign as i128) * (p as i128), q as i128));
                        break 'search;
                    }
                }
            }
        }
        let Some((r, num, den)) = found else { break };
        // Synthetic division by (x - r).
        let n = h.len() - 1;
        let mut q = vec![Coeff8::ZERO; n];
        q[n - 1] = h[n];
        for k in (0..n - 1).rev() {
            q[k] = h[k + 1].add(r.mul(q[k + 1], big), big);
        }
        *h = dtrim(q, big);
        // The first representation found for a root is in lowest terms, so
        // `den * x - num` is the primitive integer factor (also for non-monic
        // inputs, where `den > 1`).
        out.push(vec![
            Coeff8::from_i128(-num, big),
            Coeff8::from_i128(den, big),
        ]);
    }
    out
}

// ----------------------------------------------------------------------
// Hensel digits
// ----------------------------------------------------------------------

/// Landau–Mignotte coefficient bound `2^n * ||c||_2 * |lc|` for any primitive
/// factor of `h`, rounded up. Every coefficient of a primitive factor of the
/// primitive integer polynomial `h` is bounded by `2^m * ||h||_2` with
/// `m <= n`; the extra `|lc|` keeps margin and makes the estimate independent
/// of how the leading coefficient splits over the factors.
fn landau_mignotte_bound(h: &[Integer]) -> Integer {
    let mut sum_sq = Natural::from(0u32);
    for v in h {
        let a = v.clone().unsigned_abs();
        sum_sq += &a * &a;
    }
    let norm = sum_sq.ceiling_root(2u64);
    let n = h.len().saturating_sub(1) as u64;
    let lc = h
        .last()
        .map(|v| v.clone().unsigned_abs())
        .unwrap_or_else(|| Natural::from(0u32));
    Integer::from(norm) * Integer::from(2u32).pow(n) * Integer::from(lc)
}

/// Smallest number of `p`-adic digits whose modulus comfortably exceeds
/// `bound`. Candidates are recovered from symmetric representatives, so the
/// modulus must be strictly larger than twice the coefficient bound.
fn digits_for_bound(p: u64, bound: &Integer) -> u32 {
    let target = bound * Integer::from(2u32);
    let mut m = Integer::from(p);
    let mut digits = 1u32;
    while m <= target {
        m *= Integer::from(p);
        digits += 1;
    }
    digits
}

fn digits_for(p: u64, h: &[Coeff8], big: &BigArena) -> u32 {
    match dense_int(h, big) {
        Some(ints) if !ints.is_empty() => digits_for_bound(p, &landau_mignotte_bound(&ints)),
        _ => 4,
    }
}

fn reduce_dense_mod_p(h: &[Coeff8], p: u64, big: &BigArena) -> Option<Vec<u64>> {
    let ints = dense_int(h, big)?;
    let out: Vec<u64> = ints.iter().map(|v| int_mod_u64(v, p)).collect();
    // The image must keep the degree: a leading coefficient divisible by `p`
    // is not a valid reduction for lifting.
    match out.last() {
        Some(&lead) if lead != 0 => Some(out),
        _ => None,
    }
}

// ----------------------------------------------------------------------
// LLL (floating point, candidate proposal only)
// ----------------------------------------------------------------------

fn lll_reduce(mut basis: Vec<Vec<f64>>, delta: f64) -> Vec<Vec<f64>> {
    let n = basis.len();
    if n == 0 {
        return basis;
    }
    let dim = basis[0].len();
    let mut mu = vec![vec![0.0f64; n]; n];
    let mut bstar: Vec<Vec<f64>> = vec![Vec::new(); n];
    let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b.iter()).map(|(x, y)| x * y).sum() };
    let norm = |a: &[f64]| dot(a, a);
    bstar[0] = basis[0].clone();
    let mut k = 1usize;
    let mut guard = 0usize;
    while k < n {
        guard += 1;
        if guard > 200_000 {
            break;
        }
        // Gram–Schmidt coefficients of basis[k] against bstar[0..k].
        for j in 0..k {
            let denom = norm(&bstar[j]);
            if denom > 0.0 {
                mu[k][j] = dot(&basis[k], &bstar[j]) / denom;
            }
        }
        bstar[k] = basis[k].clone();
        for j in 0..k {
            let c = mu[k][j];
            if c != 0.0 {
                for i in 0..dim {
                    bstar[k][i] -= c * bstar[j][i];
                }
            }
        }
        // Size reduction.
        for j in (0..k).rev() {
            let r = mu[k][j].round();
            if r.abs() > 0.5 {
                let c = r;
                for i in 0..dim {
                    basis[k][i] -= c * basis[j][i];
                }
                for i in 0..=j {
                    mu[k][i] -= c * mu[j][i];
                }
            }
        }
        // Lovász condition.
        let norm_k = norm(&bstar[k]);
        let norm_prev = norm(&bstar[k - 1]);
        let mu2 = mu[k][k - 1] * mu[k][k - 1];
        if norm_k >= (delta - mu2) * norm_prev {
            k += 1;
        } else {
            basis.swap(k, k - 1);
            k = k.saturating_sub(1).max(1);
        }
    }
    basis
}

/// Proposes 0/1 subsets from the trace lattice. Only used as a fast candidate
/// generator; every proposal is validated by exact division.
fn lll_subsets(traces: &[Vec<f64>], r: usize) -> Vec<Vec<usize>> {
    let n = if traces.is_empty() {
        0
    } else {
        traces[0].len()
    };
    let mut basis = Vec::with_capacity(r);
    for (i, t) in traces.iter().enumerate() {
        let mut row = Vec::with_capacity(n + r);
        row.extend_from_slice(t);
        for j in 0..r {
            row.push(if i == j { 1.0 } else { 0.0 });
        }
        basis.push(row);
    }
    let reduced = lll_reduce(basis, 0.99);
    let mut out: Vec<Vec<usize>> = Vec::new();
    for row in reduced {
        let tail = &row[n..];
        let mut subset = Vec::new();
        let mut ok = true;
        for (i, &v) in tail.iter().enumerate() {
            let rounded = v.round();
            if (v - rounded).abs() > 0.25 || !(-1.0..=1.0).contains(&rounded) {
                ok = false;
                break;
            }
            if rounded == 1.0 {
                subset.push(i);
            }
        }
        if ok && !subset.is_empty() && subset.len() < r {
            subset.sort_unstable();
            subset.dedup();
            if !out.contains(&subset) {
                out.push(subset);
            }
        }
    }
    out
}

// ----------------------------------------------------------------------
// Exact recombination
// ----------------------------------------------------------------------

fn int_divrem(a: &[Integer], b: &[Integer]) -> Option<(Vec<Integer>, Vec<Integer>)> {
    let b = trim_int(b.to_vec());
    if b.is_empty() {
        return None;
    }
    let mut rem = trim_int(a.to_vec());
    let db = b.len() - 1;
    if rem.len() <= db {
        return Some((Vec::new(), rem));
    }
    let lead = &b[db];
    let mut quot = vec![Integer::from(0u32); rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let num = rem[rem.len() - 1].clone();
        let zero = Integer::from(0u32);
        let q = &num / lead;
        let r = &num - &q * lead;
        if r != zero {
            return None;
        }
        quot[shift] = q.clone();
        for (i, c) in b.iter().enumerate() {
            rem[i + shift] -= &q * c;
        }
        rem = trim_int(rem);
    }
    Some((trim_int(quot), rem))
}

fn int_poly_mod_sym(a: &[Integer], m: &Integer) -> Vec<Integer> {
    trim_int(a.iter().map(|v| sym_mod(v, m)).collect())
}

fn int_mul_reduced(a: &[Integer], b: &[Integer], m: &Integer) -> Vec<Integer> {
    let prod = poly_mul_int(a, b);
    int_poly_mod_sym(&prod, m)
}

/// Scales a modular candidate by the leading coefficient of the polynomial
/// being recombined and reduces it symmetrically modulo `m`. For `lc == 1`
/// this is the identity (the classic monic Zassenhaus candidate).
fn scale_candidate(cand: &[Integer], lc: &Integer, m: &Integer) -> Vec<Integer> {
    if *lc == Integer::from(1u32) {
        return trim_int(cand.to_vec());
    }
    trim_int(cand.iter().map(|c| sym_mod(&(c * lc), m)).collect())
}

fn mul_scalar_z(a: &[Integer], s: &Integer) -> Vec<Integer> {
    if *s == Integer::from(1u32) {
        return a.to_vec();
    }
    a.iter().map(|c| c * s).collect()
}

/// Consumes a validated candidate only once: exact constant-term pre-filter,
/// then `int_divrem` with early abort. Returns the scaled candidate and the
/// exact quotient of `lc * h` by it.
fn scaled_divides(
    dividend: &[Integer],
    cand: &[Integer],
    lc: &Integer,
    m: &Integer,
) -> Option<(Vec<Integer>, Vec<Integer>)> {
    let scaled = scale_candidate(cand, lc, m);
    if scaled.len() <= 1 || dividend.is_empty() {
        return None;
    }
    let zero = Integer::from(0u32);
    if scaled[0] != zero && &dividend[0] % &scaled[0] != zero {
        return None;
    }
    let (q, r) = int_divrem(dividend, &scaled)?;
    if r.is_empty() {
        Some((scaled, q))
    } else {
        None
    }
}

/// Above this many lifted factors, the trace-lattice LLL proposals are tried
/// before the exhaustive subset search. The proposals are only a candidate
/// generator: every one is certified by exact division below.
const LLL_THRESHOLD: usize = 12;

struct Search<'a> {
    /// `lc * h`, the exact dividend every candidate must divide.
    dividend: &'a [Integer],
    lifted: &'a [Vec<Integer>],
    lc: &'a Integer,
    m: &'a Integer,
    avail: &'a [bool],
    max_deg: usize,
    target_size: usize,
}

impl<'a> Search<'a> {
    /// Depth-first search restricted to subsets of exactly `target_size`.
    /// Enumerating by increasing size makes the first hit a *minimal* factor
    /// combination, so the returned polynomial is irreducible.
    fn dfs(
        &self,
        idx: usize,
        product: Option<Vec<Integer>>,
        chosen: &mut Vec<usize>,
    ) -> Option<Vec<Integer>> {
        if let Some(ref p) = product {
            if chosen.len() == self.target_size && self.divides(p) {
                return Some(p.clone());
            }
        }
        if idx >= self.lifted.len() || chosen.len() >= self.target_size {
            return None;
        }
        if !self.avail[idx] {
            return self.dfs(idx + 1, product, chosen);
        }
        let next = match &product {
            Some(p) => Some(int_mul_reduced(p, &self.lifted[idx], self.m)),
            None => Some(self.lifted[idx].clone()),
        };
        if let Some(q) = next {
            if q.len() - 1 <= self.max_deg {
                chosen.push(idx);
                if let Some(found) = self.dfs(idx + 1, Some(q), chosen) {
                    return Some(found);
                }
                chosen.pop();
            }
        }
        self.dfs(idx + 1, product, chosen)
    }

    fn divides(&self, candidate: &[Integer]) -> bool {
        let cand = trim_int(candidate.to_vec());
        if cand.is_empty() || cand.len() <= 1 {
            return false;
        }
        let scaled = scale_candidate(&cand, self.lc, self.m);
        if scaled.len() <= 1 {
            return false;
        }
        let zero = Integer::from(0u32);
        // A true factor divides `lc * h`, so its constant term divides the
        // constant term of the dividend.
        if scaled[0] != zero && &self.dividend[0] % &scaled[0] != zero {
            return false;
        }
        matches!(int_divrem(self.dividend, &scaled), Some((_, r)) if r.is_empty())
    }
}

/// Trace-lattice proposals: the logarithmic derivative `g_i' * prod_{j != i}
/// g_j` vanishes on every subset except the one containing `g_i`, so LLL on
/// the 0/1 lattice proposes plausible factor subsets.
fn lll_proposals(lifted: &[Vec<Integer>], m: &Integer) -> Vec<Vec<usize>> {
    let mut traces: Vec<Vec<f64>> = Vec::with_capacity(lifted.len());
    for i in 0..lifted.len() {
        let mut deriv = Vec::with_capacity(lifted[i].len());
        for (k, c) in lifted[i].iter().enumerate().skip(1) {
            deriv.push(c * Integer::from(k as u32));
        }
        deriv = int_poly_mod_sym(&deriv, m);
        let mut t = deriv;
        for (j, g) in lifted.iter().enumerate() {
            if j != i {
                t = int_mul_reduced(&t, g, m);
            }
        }
        traces.push(
            t.iter()
                .map(|v| v.to_string().parse::<f64>().unwrap_or(0.0))
                .collect(),
        );
    }
    lll_subsets(&traces, lifted.len())
}

/// Recombines the monic lifts of the modular factorization of `h` into
/// primitive integer factors. The lifts satisfy `lc * prod(lifted) == h
/// (mod m)`; every candidate is scaled by `lc` and tested against `lc * h`,
/// which brings each true factor into the symmetric range for the modulus
/// chosen by [`digits_for_bound`].
fn recombine_zassenhaus(
    h: &[Integer],
    lifted: &[Vec<Integer>],
    m: &Integer,
    lc: &Integer,
) -> Vec<Vec<Integer>> {
    // Whenever the lifting modulus fits in a `u64` the exhaustive subset
    // search runs on flat residues: products are maintained modulo `m` with
    // `u128` intermediates and every candidate first passes a one-prime
    // divisibility screen, so the expensive `Integer` division only runs for
    // candidates that can still be true factors.
    if let Some(out) = recombine_u64(h, lifted, m, lc) {
        return out;
    }
    recombine_integer(h, lifted, m, lc)
}

/// Screening prime for the u64 recombination: a true factor divides the
/// dividend over `Z`, hence also modulo every prime where the division is
/// well defined. A nonzero remainder proves the candidate wrong; a zero
/// remainder is only necessary, so the exact division still decides.
const RECOMBINE_SCREEN_PRIME: u64 = 998_244_353;

/// Residue of `v mod m` mapped to the symmetric range `(-m/2, m/2]`.
#[inline]
fn sym_i128(v: u64, m: u64) -> i128 {
    if 2 * (v as u128) > m as u128 {
        v as i128 - m as i128
    } else {
        v as i128
    }
}

/// Dense remainder of `dividend` by `divisor` over `F_p`, written through
/// caller buffers. `lead_inv` is the inverse of the divisor's leading
/// coefficient; `None` means the screening prime divides it and the test is
/// inconclusive.
fn rem_mod_prime_into(
    dividend: &[u64],
    divisor: &[u64],
    p: u64,
    lead_inv: u64,
    rem: &mut Vec<u64>,
) -> bool {
    rem.clear();
    rem.extend(dividend.iter().map(|&c| c % p));
    while rem.last() == Some(&0) {
        rem.pop();
    }
    let db = divisor.len() - 1;
    if rem.len() <= db {
        return rem.is_empty();
    }
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let lead = rem[rem.len() - 1];
        let f = ((lead as u128 * lead_inv as u128) % p as u128) as u64;
        if f != 0 {
            for (i, &c) in divisor.iter().enumerate() {
                let sub = ((f as u128 * c as u128) % p as u128) as u64;
                let slot = &mut rem[i + shift];
                *slot = if *slot >= sub {
                    *slot - sub
                } else {
                    *slot + p - sub
                };
            }
        }
        while rem.last() == Some(&0) {
            rem.pop();
        }
    }
    rem.is_empty()
}

/// Product of the selected lifted factors modulo `m`.
fn subset_prod(lifted: &[Vec<u64>], subset: &[usize], m: u64) -> Vec<u64> {
    let mut prod = vec![1u64];
    for &i in subset {
        prod = hensel::umul_poly(&prod, &lifted[i], m);
    }
    prod
}

/// Incremental subset search over `Z/mZ` using residues instead of
/// arbitrary-precision integers.
struct USearch<'a> {
    /// Residues of the scaled dividend `lc * h` modulo the screening prime.
    dividend_p: &'a [u64],
    /// Lifted factors as residues in `[0, m)`.
    lifted: &'a [Vec<u64>],
    lc_mod: u64,
    m: u64,
    p: u64,
    /// Inverse of the scaled candidate's leading coefficient modulo `p`.
    /// Every subset product is monic modulo `m`, so after scaling by `lc`
    /// this is a constant; `None` means `p | lc` and the screen is skipped.
    lead_inv: Option<u64>,
    avail: &'a [bool],
    max_deg: usize,
    target_size: usize,
    /// Subsets the screen accepted but the exact division rejected.
    rejected: &'a [Vec<usize>],
}

/// Reusable buffers for [`USearch`]; one allocation per recombination.
#[derive(Default)]
struct USearchScratch {
    scaled: Vec<u64>,
    rem: Vec<u64>,
}

impl USearch<'_> {
    fn dfs(
        &self,
        idx: usize,
        product: Option<Vec<u64>>,
        chosen: &mut Vec<usize>,
        scratch: &mut USearchScratch,
    ) -> Option<Vec<u64>> {
        if let Some(ref prod) = product {
            if chosen.len() == self.target_size
                && !self.rejected.contains(chosen)
                && self.passes(prod, scratch)
            {
                return Some(prod.clone());
            }
        }
        if idx >= self.lifted.len() || chosen.len() >= self.target_size {
            return None;
        }
        if !self.avail[idx] {
            return self.dfs(idx + 1, product, chosen, scratch);
        }
        let next = match &product {
            Some(prod) => Some(hensel::umul_poly(prod, &self.lifted[idx], self.m)),
            None => Some(self.lifted[idx].clone()),
        };
        if let Some(q) = next {
            if q.len() - 1 <= self.max_deg {
                chosen.push(idx);
                if let Some(found) = self.dfs(idx + 1, Some(q), chosen, scratch) {
                    return Some(found);
                }
                chosen.pop();
            }
        }
        self.dfs(idx + 1, product, chosen, scratch)
    }

    /// Cheap necessary condition: the candidate scaled by `lc`, reduced into
    /// the symmetric range and then modulo the screening prime, must divide
    /// the same image of `lc * h`.
    fn passes(&self, cand: &[u64], scratch: &mut USearchScratch) -> bool {
        if cand.len() <= 1 {
            return false;
        }
        let Some(lead_inv) = self.lead_inv else {
            return true;
        };
        scratch.scaled.clear();
        scratch.scaled.extend(cand.iter().map(|&c| {
            let v = hensel::umul(c, self.lc_mod, self.m);
            let s = sym_i128(v, self.m);
            (s.rem_euclid(self.p as i128)) as u64
        }));
        while scratch.scaled.last() == Some(&0) {
            scratch.scaled.pop();
        }
        if scratch.scaled.len() <= 1 {
            return true;
        }
        rem_mod_prime_into(
            self.dividend_p,
            &scratch.scaled,
            self.p,
            lead_inv,
            &mut scratch.rem,
        )
    }
}

/// u64 residue search part of [`recombine_zassenhaus`]; `None` when the
/// modulus does not fit in a `u64`.
fn recombine_u64(
    h: &[Integer],
    lifted: &[Vec<Integer>],
    m: &Integer,
    lc: &Integer,
) -> Option<Vec<Vec<Integer>>> {
    let m_u64 = u64::try_from(m).ok()?;
    if m_u64 < 3 {
        return None;
    }
    let p = RECOMBINE_SCREEN_PRIME;
    let lc_mod = hensel::int_mod_u64(lc, m_u64);
    let lifted_u64: Vec<Vec<u64>> = lifted
        .iter()
        .map(|f| hensel::utrim(f.iter().map(|c| hensel::int_mod_u64(c, m_u64)).collect()))
        .collect();
    let n = lifted_u64.len();
    let mut avail = vec![true; n];
    let mut rem = trim_int(h.to_vec());
    let mut out = Vec::new();

    // The dividend residues modulo the screening prime are fixed.
    let mut dividend_p: Vec<u64> = Vec::new();
    let refresh_dividend = |rem: &[Integer], dividend_p: &mut Vec<u64>| {
        let one = Integer::from(1u32);
        dividend_p.clear();
        dividend_p.extend(rem.iter().map(|c| {
            let scaled = if *lc == one { c.clone() } else { c * lc };
            hensel::int_mod_u64(&scaled, p)
        }));
        while dividend_p.last() == Some(&0) {
            dividend_p.pop();
        }
    };
    refresh_dividend(&rem, &mut dividend_p);
    // A subset product is monic modulo `m`, so the scaled candidate's leading
    // coefficient is always `lc` reduced symmetrically; its inverse modulo the
    // screening prime is a loop invariant.
    let lead_res = sym_i128(lc_mod, m_u64).rem_euclid(p as i128) as u64;
    let lead_inv = if lead_res == 0 {
        None
    } else {
        Some(zym_core::primes::pow_mod_u64(lead_res, p - 2, p))
    };
    let mut scratch = USearchScratch::default();
    // The `F_p` screen is a necessary condition only: a candidate that passes
    // it but fails the exact division must be rejected and the search must
    // continue, otherwise the remaining cofactor would be reported as an
    // irreducible factor of a reducible polynomial.
    let mut rejected: Vec<Vec<usize>> = Vec::new();

    // Trace-lattice proposals first, exactly like the arbitrary-precision
    // search: same proposals, same acceptance order, so the returned factor
    // order (and every checksum derived from it) is unchanged.
    if n > LLL_THRESHOLD && rem.len() > 1 {
        for subset in lll_proposals(lifted, m) {
            if subset.is_empty() || subset.len() >= n || subset.iter().any(|&i| !avail[i]) {
                continue;
            }
            if rem.len() <= 1 {
                break;
            }
            let prod = subset_prod(&lifted_u64, &subset, m_u64);
            if prod.len() <= 1 || prod.len() - 1 > (rem.len() - 1) / 2 {
                continue;
            }
            let search = USearch {
                dividend_p: &dividend_p,
                lifted: &lifted_u64,
                lc_mod,
                m: m_u64,
                p,
                lead_inv,
                avail: &avail,
                max_deg: (rem.len() - 1) / 2,
                target_size: subset.len(),
                rejected: &rejected,
            };
            if !search.passes(&prod, &mut scratch) {
                continue;
            }
            let cand: Vec<Integer> = prod
                .iter()
                .map(|&r| Integer::from(sym_i128(r, m_u64)))
                .collect();
            let dividend = mul_scalar_z(&rem, lc);
            match scaled_divides(&dividend, &cand, lc, m) {
                Some((scaled, q)) => {
                    let factor = zprimitivez(scaled);
                    if factor.len() > 1 {
                        out.push(factor);
                    }
                    rem = zprimitivez(q);
                    for &i in &subset {
                        avail[i] = false;
                    }
                    // The dividend changed: a subset rejected against the old
                    // remainder may be the true factor of the new one.
                    rejected.clear();
                    refresh_dividend(&rem, &mut dividend_p);
                }
                None => rejected.push(subset.clone()),
            }
        }
    }

    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > n + 8 {
            break;
        }
        let Some(d) = rem.len().checked_sub(1) else {
            break;
        };
        if d == 0 {
            break;
        }
        let remaining = avail.iter().filter(|&&a| a).count();
        if remaining == 0 {
            break;
        }
        let max_deg = d / 2;
        let mut found: Option<(Vec<usize>, Vec<Integer>, Vec<Integer>)> = None;
        // Every candidate the screen proposes is certified by exact division;
        // a false positive is recorded in `rejected` and the search resumes
        // with the next subset of the same size, exactly as if the division
        // had been part of the search predicate.
        'sizes: for size in 1..remaining {
            loop {
                let search = USearch {
                    dividend_p: &dividend_p,
                    lifted: &lifted_u64,
                    lc_mod,
                    m: m_u64,
                    p,
                    lead_inv,
                    avail: &avail,
                    max_deg,
                    target_size: size,
                    rejected: &rejected,
                };
                let mut chosen = Vec::with_capacity(size);
                // No subset of this size passes: move to the next size, the
                // exhaustive search may still find a larger true factor.
                let Some(prod) = search.dfs(0, None, &mut chosen, &mut scratch) else {
                    continue 'sizes;
                };
                let cand: Vec<Integer> = prod
                    .iter()
                    .map(|&r| Integer::from(sym_i128(r, m_u64)))
                    .collect();
                let dividend = mul_scalar_z(&rem, lc);
                match scaled_divides(&dividend, &cand, lc, m) {
                    Some((scaled, q)) => {
                        found = Some((chosen, scaled, q));
                        break 'sizes;
                    }
                    None => rejected.push(chosen),
                }
            }
        }
        let Some((indices, scaled, q)) = found else {
            break;
        };
        let factor = zprimitivez(scaled);
        if factor.len() > 1 {
            out.push(factor);
        }
        rem = zprimitivez(q);
        for i in indices {
            avail[i] = false;
        }
        // Same as above: rejections are only valid for the remainder they
        // were tested against.
        rejected.clear();
        refresh_dividend(&rem, &mut dividend_p);
    }
    if rem.len() > 1 {
        out.push(zprimitivez(rem));
    }
    Some(out)
}

fn recombine_integer(
    h: &[Integer],
    lifted: &[Vec<Integer>],
    m: &Integer,
    lc: &Integer,
) -> Vec<Vec<Integer>> {
    let n = lifted.len();
    let mut avail = vec![true; n];
    let mut rem = trim_int(h.to_vec());
    let mut out = Vec::new();

    if n > LLL_THRESHOLD && rem.len() > 1 {
        for subset in lll_proposals(lifted, m) {
            if subset.is_empty() || subset.len() >= n || subset.iter().any(|&i| !avail[i]) {
                continue;
            }
            if rem.len() <= 1 {
                break;
            }
            let mut cand = vec![Integer::from(1u32)];
            for &i in &subset {
                cand = int_mul_reduced(&cand, &lifted[i], m);
            }
            if cand.len() <= 1 || cand.len() - 1 > (rem.len() - 1) / 2 {
                continue;
            }
            let dividend = mul_scalar_z(&rem, lc);
            if let Some((scaled, q)) = scaled_divides(&dividend, &cand, lc, m) {
                let factor = zprimitivez(scaled);
                if factor.len() > 1 {
                    out.push(factor);
                }
                rem = zprimitivez(q);
                for &i in &subset {
                    avail[i] = false;
                }
            }
        }
    }

    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > n + 8 {
            break;
        }
        let Some(d) = rem.len().checked_sub(1) else {
            break;
        };
        if d == 0 {
            break;
        }
        let remaining = avail.iter().filter(|&&a| a).count();
        if remaining == 0 {
            break;
        }
        let dividend = mul_scalar_z(&rem, lc);
        let max_deg = d / 2;
        let mut found: Option<(Vec<usize>, Vec<Integer>)> = None;
        for size in 1..remaining {
            let search = Search {
                dividend: &dividend,
                lifted,
                lc,
                m,
                avail: &avail,
                max_deg,
                target_size: size,
            };
            let mut chosen = Vec::with_capacity(size);
            if let Some(prod) = search.dfs(0, None, &mut chosen) {
                found = Some((chosen, prod));
                break;
            }
        }
        let Some((indices, prod)) = found else {
            break;
        };
        let Some((scaled, q)) = scaled_divides(&dividend, &prod, lc, m) else {
            break;
        };
        let factor = zprimitivez(scaled);
        if factor.len() > 1 {
            out.push(factor);
        }
        rem = zprimitivez(q);
        for i in indices {
            avail[i] = false;
        }
    }
    if rem.len() > 1 {
        out.push(zprimitivez(rem));
    }
    out
}

// ----------------------------------------------------------------------
// Core squarefree factorization
// ----------------------------------------------------------------------

/// Bounded DDF-only scout limits: small inputs accept one valid prime; large
/// degrees or huge coefficients compare a handful before committing to EDF.
const MAX_SCOUT_PRIMES: usize = 8;
const MAX_PRIME_ATTEMPTS: usize = 256;

fn needs_prime_scout(h: &[Integer], deg: usize) -> bool {
    deg >= 32 || h.iter().any(|v| v.significant_bits() > 32)
}

/// Factors a primitive squarefree integer polynomial (monic or not) into
/// primitive irreducible factors.
fn factor_primitive_squarefree(h: &[Coeff8], arena: &Arena) -> Vec<Vec<Coeff8>> {
    let big: &BigArena = &arena.base_big;
    let h = dtrim(h.to_vec(), big);
    if h.len() <= 2 {
        return vec![h];
    }
    // Rational-root deflation first.
    let mut work = h.clone();
    let mut linear = rational_root_deflate(&mut work, big);
    if work.len() <= 2 {
        if work.len() == 2 {
            linear.push(work);
        }
        return linear;
    }

    // DDF-only screening: counting modular factors must not pay for
    // Cantor–Zassenhaus. Only the prime finally chosen runs a full EDF.
    let work_int = dense_int(&work, big).unwrap_or_default();
    let scout = needs_prime_scout(&work_int, work.len() - 1);
    let mut best: Option<(u64, usize)> = None;
    let mut p = HENSEL_PRIME_FLOOR;
    let mut primes = 0usize;
    let mut tried = 0usize;
    while tried < if scout { MAX_SCOUT_PRIMES } else { 1 } && primes < MAX_PRIME_ATTEMPTS {
        if is_prime_u64(p) {
            primes += 1;
            if let Some(image) = reduce_dense_mod_p(&work, p, big) {
                let modulus = zym_core::Nmod::new(p);
                if is_squarefree_dense(&image, modulus) {
                    tried += 1;
                    let count = factor_count_dense(&image, modulus);
                    if count == 1 {
                        // A full-degree squarefree image with a single
                        // irreducible factor certifies irreducibility over Z.
                        linear.push(work);
                        return linear;
                    }
                    let better = match &best {
                        None => true,
                        Some((bp, br)) => count < *br || (count == *br && p < *bp),
                    };
                    if better {
                        best = Some((p, count));
                    }
                }
            }
        }
        p = next_prime(p + 1);
    }
    let Some((p, _count)) = best else {
        panic!("univariate factorization: no good prime found");
    };
    let Some(image) = reduce_dense_mod_p(&work, p, big) else {
        panic!("univariate factorization: no good prime found");
    };
    let modulus = zym_core::Nmod::new(p);
    let (_, facs) = factor_dense(&image, modulus);
    debug_assert!(facs.iter().all(|(_, e)| *e == 1));
    let digits = digits_for(p, &work, big);
    let mod_factors: Vec<Vec<u64>> = facs.iter().map(|(f, _)| f.clone()).collect();

    // Lift. The dense core accepts a non-monic `work` with monic modular
    // factors: it reconstructs `lc(work) * prod(G_i) == work (mod p^digits)`.
    let ctx = zym_poly::ctx::MPolyCtx::new(1, Ordering::Lex);
    let work_mpoly = mpoly_from_dense(&work, &ctx, 0, arena);
    let factor_mps: Vec<MPoly> = mod_factors
        .iter()
        .map(|d| mpoly_from_u64(d, &ctx, arena))
        .collect();
    let lifted = match hensel_lift_univariate(&work_mpoly, &factor_mps, p, digits, arena) {
        Ok(v) => v,
        Err(err) => panic!("univariate Hensel lifting failed: {err:?}"),
    };
    let m = lifting_modulus(p, digits);
    let mut lifted_int: Vec<Vec<Integer>> = Vec::with_capacity(lifted.len());
    for f in &lifted {
        let d = dense_from_mpoly(f, 0, arena);
        match dense_int(&d, big) {
            Some(v) => lifted_int.push(v),
            None => panic!("lifted factor is not integral"),
        }
    }

    let h_int = dense_int(&work, big).unwrap_or_default();
    let lc = h_int.last().cloned().unwrap_or_else(zzone);
    let recombined = recombine_zassenhaus(&h_int, &lifted_int, &m, &lc);
    linear.extend(
        recombined
            .into_iter()
            .map(|f| primitive_positive_dense(&dense_from_int(&f, big), big)),
    );
    linear
}

/// Factors a primitive squarefree polynomial into primitive irreducible
/// factors.
fn factor_squarefree_component(h: &[Coeff8], arena: &Arena) -> Vec<Vec<Coeff8>> {
    let big: &BigArena = &arena.base_big;
    let h = primitive_positive_dense(h, big);
    if h.len() <= 1 {
        return Vec::new();
    }
    if h.len() == 2 {
        return vec![h];
    }
    factor_primitive_squarefree(&h, arena)
}

fn sort_factors(factors: &mut [(MPoly, u32)]) {
    factors.zym_stable_by(|a, b| {
        let da = a.0.max_per_var().iter().sum::<u64>();
        let db = b.0.max_per_var().iter().sum::<u64>();
        da.cmp(&db).then_with(|| a.0.exps.cmp(&b.0.exps))
    });
}

// ----------------------------------------------------------------------
// Dense-integer univariate pipeline (no arena allocation inside)
//
// The pipeline below mirrors `factor_monic_squarefree` /
// `factor_squarefree_component` but keeps every intermediate as a local
// `Vec<Integer>`. The arena is only touched when the final factors are
// materialised, and a completely irreducible input is returned by cloning the
// caller's polynomial, so its coefficient references are reused unchanged.
// ----------------------------------------------------------------------

fn zzone() -> Integer {
    Integer::from(1u32)
}

fn zzeroz() -> Integer {
    Integer::from(0u32)
}

fn ztrimz(mut v: Vec<Integer>) -> Vec<Integer> {
    let z = zzeroz();
    while v.last().map(|c| c == &z).unwrap_or(false) {
        v.pop();
    }
    v
}

fn zderivz(a: &[Integer]) -> Vec<Integer> {
    if a.len() <= 1 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(a.len() - 1);
    for (i, c) in a.iter().enumerate().skip(1) {
        out.push(c * Integer::from(i as u32));
    }
    ztrimz(out)
}

fn zcontentz(a: &[Integer]) -> Integer {
    use malachite_base::num::arithmetic::traits::{Gcd, UnsignedAbs};
    let mut acc: Option<malachite_nz::natural::Natural> = None;
    for c in a {
        let ac = c.clone().unsigned_abs();
        acc = Some(match acc {
            None => ac,
            Some(g) => g.gcd(&ac),
        });
    }
    match acc {
        Some(g) => Integer::from(g),
        None => zzone(),
    }
}

fn zprimitivez(v: Vec<Integer>) -> Vec<Integer> {
    let mut v = ztrimz(v);
    if v.is_empty() {
        return v;
    }
    let c = zcontentz(&v);
    if c > zzone() {
        v = v.iter().map(|x| x / &c).collect();
    }
    if v.last().map(|l| l < &zzeroz()).unwrap_or(false) {
        v = v.iter().map(|x| -x.clone()).collect();
    }
    ztrimz(v)
}

fn zpseudo_remz(a: &[Integer], b: &[Integer]) -> Vec<Integer> {
    let nb = b.len() - 1;
    let lb = b[nb].clone();
    let mut r = ztrimz(a.to_vec());
    while r.len() > nb {
        let dr = r.len() - 1;
        let lr = r[dr].clone();
        let shift = dr - nb;
        let mut nr = vec![zzeroz(); r.len()];
        for (i, c) in r.iter().enumerate() {
            nr[i] = c * &lb;
        }
        for (i, c) in b.iter().enumerate() {
            nr[i + shift] = &nr[i + shift] - &(&lr * c);
        }
        r = ztrimz(nr);
        if r.is_empty() {
            break;
        }
    }
    r
}

fn zgcdz(a: &[Integer], b: &[Integer]) -> Vec<Integer> {
    let mut r0 = zprimitivez(a.to_vec());
    let mut r1 = zprimitivez(b.to_vec());
    while !r1.is_empty() {
        let r = zpseudo_remz(&r0, &r1);
        r0 = std::mem::take(&mut r1);
        r1 = zprimitivez(r);
    }
    r0
}

fn zdiv_exactz(a: &[Integer], b: &[Integer]) -> Option<Vec<Integer>> {
    let (q, r) = int_divrem(a, b)?;
    if r.is_empty() {
        Some(ztrimz(q))
    } else {
        None
    }
}

fn zpoly_neg(a: &[Integer]) -> Vec<Integer> {
    a.iter().map(|c| -c.clone()).collect()
}

/// Exact integer scaling: returns `(integers, lcm)` with `d = integers / lcm`.
fn integers_from_dense(d: &[Coeff8], big: &BigArena) -> Option<(Vec<Integer>, Integer)> {
    let mut lcm = Integer::from(1u32);
    let mut vals = Vec::with_capacity(d.len());
    for &c in d {
        let v = c.to_bigval(big);
        let den = &v.den;
        let g = Integer::from(lcm.clone().unsigned_abs().gcd(den.clone().unsigned_abs()));
        lcm = (&lcm / &g) * den.clone();
        vals.push(v);
    }
    let mut ints = Vec::with_capacity(vals.len());
    for v in vals {
        let factor = &lcm / &v.den;
        ints.push(v.num * factor);
    }
    Some((ztrimz(ints), lcm))
}

/// Dense integer coefficients in `var`, or `None` when other variables occur.
fn dense_univar_coeffs(p: &MPoly, var: usize, arena: &Arena) -> Option<Vec<Coeff8>> {
    let big: &BigArena = &arena.base_big;
    if p.is_empty() {
        return Some(Vec::new());
    }
    let mut out = vec![Coeff8::ZERO; zpoly::deg_in_var(p, var) as usize + 1];
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for (j, &e) in vars.iter().enumerate() {
            if j != var && e != 0 {
                return None;
            }
        }
        let e = vars[var] as usize;
        out[e] = if out[e].is_zero(big) {
            p.coeffs[i]
        } else {
            out[e].add(p.coeffs[i], big)
        };
    }
    Some(dtrim(out, big))
}

fn zeval_zero(p: &[Integer], num: &Integer, den: &Integer) -> bool {
    // sign test of p(num/den): sum c_i num^i den^(d-i)
    let d = p.len() - 1;
    let mut acc = p[d].clone();
    let mut weight = zzone();
    for i in (0..d).rev() {
        weight = weight * den;
        acc = acc * num + &p[i] * &weight;
    }
    acc == zzeroz()
}

fn divisors_i64_small(v: &Integer) -> Vec<i64> {
    let Ok(v) = v.to_string().parse::<i64>() else {
        return Vec::new();
    };
    divisors_i64(v)
}

fn zrational_root_deflate(work: &mut Vec<Integer>) -> Vec<Vec<Integer>> {
    let mut out = Vec::new();
    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > 64 || work.len() <= 1 {
            break;
        }
        let ps = divisors_i64_small(&work[0]);
        let qs = divisors_i64_small(&work[work.len() - 1]);
        if ps.is_empty() || qs.is_empty() || ps.len() * qs.len() * 2 > MAX_RATIONAL_ROOT_CANDIDATES
        {
            break;
        }
        let mut found: Option<(Vec<Integer>, Vec<Integer>)> = None;
        'search: for &p in &ps {
            for &q in &qs {
                if q == 0 {
                    continue;
                }
                for sign in [1i64, -1] {
                    let num = Integer::from((sign as i128) * (p as i128));
                    let den = Integer::from(q);
                    if zeval_zero(work, &num, &den) {
                        let factor = vec![-num, den];
                        if let Some(q) = zdiv_exactz(work, &factor) {
                            found = Some((factor, q));
                            break 'search;
                        }
                    }
                }
            }
        }
        let Some((factor, quot)) = found else {
            break;
        };
        *work = quot;
        out.push(factor);
    }
    out
}

fn yun_squarefree_z(f: &[Integer]) -> Vec<(Vec<Integer>, u32)> {
    let f = zprimitivez(f.to_vec());
    if f.len() <= 1 {
        return Vec::new();
    }
    let df = zderivz(&f);
    let mut g = zgcdz(&f, &df);
    if g.len() <= 1 {
        return vec![(f, 1)];
    }
    g = zprimitivez(g);
    let Some(w0) = zdiv_exactz(&f, &g) else {
        return vec![(f, 1)];
    };
    let mut w = zprimitivez(w0);
    let mut out = Vec::new();
    let mut i = 1u32;
    while w.len() > 1 && i < 10_000 {
        let y = zgcdz(&w, &g);
        let Some(z) = zdiv_exactz(&w, &y) else { break };
        let z = zprimitivez(z);
        if z.len() > 1 {
            out.push((z, i));
        }
        let Some(gq) = zdiv_exactz(&g, &y) else { break };
        w = y;
        g = zprimitivez(gq);
        i += 1;
    }
    if w.len() > 1 {
        out.push((w, i));
    }
    out
}

fn digits_for_z(p: u64, h: &[Integer]) -> u32 {
    digits_for_bound(p, &landau_mignotte_bound(h))
}

fn reduce_mod_p_z(h: &[Integer], p: u64) -> Option<Vec<u64>> {
    let out: Vec<u64> = h.iter().map(|v| int_mod_u64(v, p)).collect();
    // The image must keep the degree: a leading coefficient divisible by `p`
    // is not a valid reduction for lifting.
    match out.last() {
        Some(&lead) if lead != 0 => Some(out),
        _ => None,
    }
}

fn int_poly_from_u64(d: &[u64]) -> Vec<Integer> {
    d.iter().map(|&c| Integer::from(c)).collect()
}

/// Floor integer square root, or `None` for negative input / overflow.
fn isqrt_i128(n: i128) -> Option<i128> {
    if n < 0 {
        return None;
    }
    let mut x = (n as f64).sqrt() as i128;
    while (x as u128).checked_mul(x as u128)? < n as u128 {
        x += 1;
    }
    while (x as u128).checked_mul(x as u128)? > n as u128 {
        x -= 1;
    }
    Some(x)
}

/// Exact integer square root: `Some(s)` only when `s * s == n`.
///
/// [`isqrt_i128`] returns the *floor* root, so a plain `is_some()` on it
/// accepts every non-negative discriminant. Using it to decide that a
/// quadratic splits mis-split irreducible quadratics such as `x^2 - 200x - 100`
/// (disc = 40400, floor sqrt = 200) into `x * (x - 200)`.
fn exact_isqrt_i128(n: i128) -> Option<i128> {
    let s = isqrt_i128(n)?;
    (s.checked_mul(s) == Some(n)).then_some(s)
}

/// Factors a primitive squarefree integer polynomial (monic or not) into
/// primitive irreducible factors.
fn factor_primitive_squarefree_z(h: &[Integer]) -> Vec<Vec<Integer>> {
    let h = zprimitivez(h.to_vec());
    if h.len() <= 2 {
        return vec![h];
    }
    // Degree 2: a squarefree *monic* quadratic is reducible iff its
    // discriminant is a perfect square, and then both roots are integers.
    // Non-monic quadratics fall through to rational-root deflation.
    if h.len() == 3 && h[2] == zzone() {
        if let (Ok(b), Ok(c)) = (
            h[1].to_string().parse::<i128>(),
            h[0].to_string().parse::<i128>(),
        ) {
            let disc = b
                .checked_mul(b)
                .and_then(|b2| c.checked_mul(4).and_then(|four_c| b2.checked_sub(four_c)));
            // A monic quadratic is reducible over Z iff its discriminant is a
            // perfect square *and* the two roots are integral. `exact_isqrt_i128`
            // guarantees `s * s == disc`; the parity test then guarantees the
            // roots `(-b ± s) / 2` are integers.
            if let Some(disc) = disc {
                // A monic quadratic is reducible over Z iff its discriminant is a
                // perfect square *and* the two roots are integral. `exact_isqrt_i128`
                // guarantees `s * s == disc`; the parity test then guarantees the
                // roots `(-b ± s) / 2` are integers.
                if let Some(s) = exact_isqrt_i128(disc) {
                    let neg_b = b.checked_neg();
                    let num1 = neg_b.and_then(|nb| nb.checked_add(s));
                    let num2 = neg_b.and_then(|nb| nb.checked_sub(s));
                    if let (Some(n1), Some(n2)) = (num1, num2) {
                        if n1 % 2 == 0 && n2 % 2 == 0 {
                            let r1 = n1 / 2;
                            let r2 = n2 / 2;
                            debug_assert_eq!(s * s, disc, "discriminant must be a perfect square");
                            debug_assert_eq!(r1 + r2, -b, "quadratic roots must sum to -b");
                            debug_assert_eq!(r1 * r2, c, "quadratic roots must multiply to c");
                            return vec![
                                vec![Integer::from(-r1), Integer::from(1u32)],
                                vec![Integer::from(-r2), Integer::from(1u32)],
                            ];
                        }
                    }
                }
            }
            return vec![h];
        }
    }
    let mut work = h;
    let _td = zym_core::timer("fz.deflate");
    let mut linear = zrational_root_deflate(&mut work);
    drop(_td);
    if work.len() <= 2 {
        if work.len() == 2 {
            linear.push(work);
        }
        return linear;
    }
    // After deflating every rational root the remainder is squarefree (the
    // input component is). When roots *were* deflated, a degree-2 remainder is
    // decided by the discriminant test at the top of this function, so recurse
    // instead of paying for prime screening and Hensel lifting. The
    // `!linear.is_empty()` guard keeps inputs that reach this point without any
    // deflation on their original path (those quadratics fall through the
    // discriminant case by design), so the recursion cannot loop.
    if work.len() == 3 && !linear.is_empty() {
        linear.extend(factor_primitive_squarefree_z(&work));
        return linear;
    }

    // DDF-only screening: counting modular factors must not pay for
    // Cantor–Zassenhaus. Only the prime finally chosen runs a full EDF.
    let _ts = zym_core::timer("fz.scout");
    let scout = needs_prime_scout(&work, work.len() - 1);
    let mut best: Option<(u64, usize)> = None;
    let mut p = HENSEL_PRIME_FLOOR;
    let mut primes = 0usize;
    let mut tried = 0usize;
    while tried < if scout { MAX_SCOUT_PRIMES } else { 1 } && primes < MAX_PRIME_ATTEMPTS {
        if is_prime_u64(p) {
            primes += 1;
            if let Some(image) = reduce_mod_p_z(&work, p) {
                let modulus = zym_core::Nmod::new(p);
                if is_squarefree_dense(&image, modulus) {
                    tried += 1;
                    let count = factor_count_dense(&image, modulus);
                    if count == 1 {
                        // A full-degree squarefree image with a single
                        // irreducible factor certifies irreducibility over Z.
                        linear.push(work);
                        return linear;
                    }
                    let better = match &best {
                        None => true,
                        Some((bp, br)) => count < *br || (count == *br && p < *bp),
                    };
                    if better {
                        best = Some((p, count));
                    }
                }
            }
        }
        p = next_prime(p + 1);
    }
    drop(_ts);
    let Some((p, _count)) = best else {
        return vec![work];
    };
    let Some(image) = reduce_mod_p_z(&work, p) else {
        return vec![work];
    };
    let modulus = zym_core::Nmod::new(p);
    let (_, facs) = factor_dense(&image, modulus);
    debug_assert!(facs.iter().all(|(_, e)| *e == 1));
    let digits = digits_for_z(p, &work);
    let mod_int: Vec<Vec<Integer>> = facs.iter().map(|(f, _)| int_poly_from_u64(f)).collect();
    // The dense core accepts a non-monic `work` with monic modular factors:
    // it reconstructs `lc(work) * prod(G_i) == work (mod p^digits)`.
    let _tl = zym_core::timer("fz.lift");
    let lifted = match hensel_lift_univariate_dense(&work, &mod_int, p, digits) {
        Ok(v) => v,
        Err(_) => return vec![work],
    };
    let m = lifting_modulus(p, digits);
    let lc = work.last().cloned().unwrap_or_else(zzone);
    drop(_tl);
    let _tr = zym_core::timer("fz.recombine");
    let recombined = recombine_zassenhaus(&work, &lifted, &m, &lc);
    linear.extend(recombined);
    linear
}

/// Factors a primitive squarefree polynomial into primitive irreducible
/// factors.
fn factor_squarefree_component_z(h: &[Integer]) -> Vec<Vec<Integer>> {
    let h = zprimitivez(h.to_vec());
    if h.len() <= 1 {
        return Vec::new();
    }
    if h.len() == 2 {
        return vec![h];
    }
    factor_primitive_squarefree_z(&h)
}

fn mpoly_from_int_dense(
    d: &[Integer],
    ctx: &zym_poly::ctx::MPolyCtx,
    var: usize,
    arena: &Arena,
) -> MPoly {
    let big: &BigArena = &arena.base_big;
    let mut out = MPoly::with_capacity(ctx.clone(), d.len());
    let mut vars = vec![0u64; ctx.nvars];
    for (e, v) in d.iter().enumerate() {
        if *v == zzeroz() {
            continue;
        }
        let c = Coeff8::demote(zym_core::BigVal::from_integer(v.clone()), big);
        if c.is_zero(big) {
            continue;
        }
        vars[var] = e as u64;
        out.push_term(&ctx.pack(&vars), c);
        vars[var] = 0;
    }
    out.normalize(arena);
    out
}

/// Arena-free factorization for univariate inputs; `None` when the input has
/// other variables (the multivariate path applies).
fn factor_univariate_dense_path(f: &MPoly, var: usize, arena: &Arena) -> Option<Factorization> {
    let _stage = zym_core::timer("fz.dense_path");
    let big: &BigArena = &arena.base_big;
    let dense = dense_univar_coeffs(f, var, arena)?;
    if dense.is_empty() {
        return None;
    }
    let (ints, lcm) = integers_from_dense(&dense, big)?;
    if ints.is_empty() {
        return Some(Factorization {
            unit: Coeff8::ZERO,
            factors: Vec::new(),
        });
    }
    let content = zcontentz(&ints);
    let mut pp: Vec<Integer> = ints.iter().map(|v| v / &content).collect();
    let mut unit_num = content;
    if pp.last().map(|l| l < &zzeroz()).unwrap_or(false) {
        pp = zpoly_neg(&pp);
        unit_num = -unit_num;
    }
    let unit = match zym_core::BigVal::from_parts(unit_num.clone(), lcm.clone()) {
        Some(v) => Coeff8::demote(v, big),
        None => Coeff8::ZERO,
    };
    if pp.len() <= 1 {
        return Some(Factorization {
            unit,
            factors: Vec::new(),
        });
    }
    let sf = {
        let _t = zym_core::timer("fz.yun");
        yun_squarefree_z(&pp)
    };
    let mut factor_ints: Vec<(Vec<Integer>, u32)> = Vec::new();
    for (comp, mult) in sf {
        for g in factor_squarefree_component_z(&comp) {
            factor_ints.push((g, mult));
        }
    }
    // Fast exit: a primitive positive irreducible input is returned by cloning
    // the caller's polynomial so its big coefficient references are reused.
    if factor_ints.len() == 1 && factor_ints[0].1 == 1 && unit.is_one(big) {
        let g = &factor_ints[0].0;
        if g.len() == dense.len()
            && g.iter()
                .zip(dense.iter())
                .all(|(v, c)| c.to_integer(big).as_ref() == Some(v))
        {
            return Some(Factorization {
                unit,
                factors: vec![(f.clone(), 1)],
            });
        }
    }
    let mut out: Vec<(MPoly, u32)> = Vec::with_capacity(factor_ints.len());
    for (g, mult) in factor_ints {
        let m = mpoly_from_int_dense(&g, &f.ctx, var, arena);
        if !zpoly::is_constant(&m) {
            out.push((m, mult));
        }
    }
    sort_factors(&mut out);
    Some(Factorization { unit, factors: out })
}

/// Irreducible factorization over `Z[x]` (univariate `f` in `var`).
pub fn factor_univariate_z(f: &MPoly, var: usize, arena: &Arena) -> Factorization {
    let _stage = zym_core::timer("factor_univariate_z");
    let big: &BigArena = &arena.base_big;
    if let Some(fac) = factor_univariate_dense_path(f, var, arena) {
        return fac;
    }
    let cleared = zpoly::clear_denominators(f, big).unwrap_or_else(|| f.clone());
    if cleared.is_empty() {
        return Factorization {
            unit: Coeff8::ZERO,
            factors: Vec::new(),
        };
    }
    let (mut content, mut pp) = zpoly::content_and_pp(&cleared, big);
    if pp.is_empty() {
        return Factorization {
            unit: Coeff8::ZERO,
            factors: Vec::new(),
        };
    }
    if pp.coeffs[0].is_negative(big) {
        content = content.neg(big);
        pp = zpoly::neg(&pp, big);
    }
    // Compensate for the denominator clearing.
    let mut lcm = Coeff8::ONE;
    if cleared != *f {
        // Recompute the exact scaling factor between `cleared` and `f`.
        lcm = match zpoly::scalar_multiple(&cleared, f, big) {
            Some(c) => c,
            None => Coeff8::ONE,
        };
    }
    let mut unit = match content.div(lcm, big) {
        Some(v) => v,
        None => content,
    };
    if pp.is_empty() {
        return Factorization {
            unit,
            factors: Vec::new(),
        };
    }
    if zpoly::is_constant(&pp) {
        return Factorization {
            unit: unit.mul(pp.coeffs[0], big),
            factors: Vec::new(),
        };
    }
    let sf = crate::factor::factor_squarefree(&pp, arena);
    unit = unit.mul(sf.content, big);
    let mut out: Vec<(MPoly, u32)> = Vec::new();
    for (comp, mult) in &sf.factors {
        let dense = dense_from_mpoly(comp, var, arena);
        let dense = primitive_positive_dense(&dense, big);
        for g in factor_squarefree_component(&dense, arena) {
            let ctx = f.ctx.clone();
            let m = mpoly_from_dense(&g, &ctx, var, arena);
            out.push((m, *mult));
        }
    }
    // Drop unit factors that slipped in and sort deterministically.
    out.retain(|(p, _)| !zpoly::is_constant(p));
    sort_factors(&mut out);
    debug_assert!(
        verify(&unit, &out, f, arena),
        "univariate factorization reconstruction failed"
    );
    Factorization { unit, factors: out }
}

fn verify(unit: &Coeff8, factors: &[(MPoly, u32)], f: &MPoly, arena: &Arena) -> bool {
    let big: &BigArena = &arena.base_big;
    let mut acc = MPoly::constant(&f.ctx, *unit);
    for (p, m) in factors {
        let mut q = MPoly::one(&f.ctx);
        for _ in 0..*m {
            q = zym_poly::mul_johnson(&q, p, arena);
            q = q.repack_to_fit(&f.ctx).unwrap_or(q);
        }
        acc = zym_poly::mul_johnson(&acc, &q, arena);
        acc = acc.repack_to_fit(&f.ctx).unwrap_or(acc);
    }
    acc.normalize(arena);
    let mut target = f.clone();
    target.normalize(arena);
    acc == target
        || zpoly::scalar_multiple(&acc, &target, big)
            .map(|c| c.is_one(big))
            .unwrap_or(false)
}

use zym_core::sort::ZymSort;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landau_mignotte_digits_for_non_monic_fixture() {
        // `non_monic_prod` from the benchmark: degree 7, leading coefficient
        // 216, ||c||_2 = sqrt(553742).
        let h: Vec<Integer> = [-60i64, 284, -255, -368, 459, -102, 36, 216]
            .iter()
            .map(|&c| Integer::from(c))
            .collect();
        let bound = landau_mignotte_bound(&h);
        assert_eq!(bound, Integer::from(20_597_760u32));
        assert_eq!(digits_for_z(11, &h), 8);
        let m = lifting_modulus(11, 8);
        assert!(m > bound * Integer::from(2u32));
        // The old (sum|c| + 1) * 2^n * 2 bound needed 11^18 ~ 2^62; the
        // Landau-Mignotte bound keeps the modulus well inside one u64.
        assert!(m < Integer::from(2u64).pow(32));
    }
}
