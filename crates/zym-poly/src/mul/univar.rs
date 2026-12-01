//! Dense univariate fast paths.
//!
//! Mirrors FLINT's `fmpz_mpoly_mul.c:232-236`: a one-variable product whose
//! operands are long enough is a polynomial multiplication, not a sparse
//! scatter-add. Routing it through the 30-bit NTT (or a multi-prime CRT
//! convolution for a general modulus) avoids the quadratic array path that the
//! multivariate fill-ratio heuristics otherwise select.

use crate::fft::ntt30::convolve_univariate;
use crate::fft::primes::{NttPrime30, NTT_PRIMES_30_BATCH8};
use crate::mpoly::NmodMPoly;

/// Minimum operand length routed through the NTT. Tuned with
/// `examples/cross_bench.rs`: below this the 30-bit transform setup dominates
/// the `O(n^2)` Johnson kernel.
pub const UNIVAR_NTT_MIN_LEN: usize = 64;

/// Largest transform length attempted (bounds the dense scratch allocation).
const UNIVAR_NTT_MAX_LEN: usize = 1 << 24;

#[inline]
fn coeff_mask(ctx: &crate::ctx::MPolyCtx) -> u64 {
    ctx.field_mask()
}

#[inline]
fn exp_shift(ctx: &crate::ctx::MPolyCtx) -> usize {
    ctx.slot_shift(ctx.var_field[0])
}

/// Dense coefficient unpack of a one-variable modular polynomial.
#[inline]
fn dense_coeffs_mod(p: &NmodMPoly, prime: u32, deg_hint: u64) -> (Vec<u32>, u64) {
    let ctx = &p.ctx;
    let mask = coeff_mask(ctx);
    let sh = exp_shift(ctx);
    let p64 = prime as u64;
    let deg = deg_hint;
    let mut dense = vec![0u32; deg as usize + 1];
    for i in 0..p.len() {
        let e = ((p.exps[i] >> sh) & mask) as usize;
        let raw = p.coeffs[i];
        // Coefficients are normally already reduced; only divide when needed.
        let c = if raw < p64 {
            raw as u32
        } else {
            (raw % p64) as u32
        };
        // Duplicate exponents are rare (terms are normally normalised), but
        // adding is what makes the dense image exact.
        dense[e] = add_mod_u32(dense[e], c, prime);
    }
    (dense, deg)
}

#[inline]
fn add_mod_u32(a: u32, b: u32, p: u32) -> u32 {
    let r = a.wrapping_add(b);
    if r >= p {
        r - p
    } else {
        r
    }
}

/// Packs a one-variable exponent into the physical word layout.
#[inline]
fn pack_exp(ctx: &crate::ctx::MPolyCtx, e: u64) -> u64 {
    debug_assert_eq!(ctx.nvars, 1);
    debug_assert_eq!(ctx.words_per_exp, 1);
    let mut word = e << ctx.slot_shift(ctx.var_field[0]);
    if let Some(slot) = ctx.degree_slot() {
        word |= e << ctx.slot_shift(slot);
    }
    word
}

/// Multi-prime CRT convolution modulo an arbitrary word modulus.
///
/// Each prime contributes an independent 30-bit convolution; Garner
/// reconstruction modulo `m` (never the full integer) recovers the product.
/// The prime set is sized so the CRT modulus exceeds every integer
/// convolution coefficient, which is what makes the reconstruction valid.
///
/// Digits are extracted from the *exact* mixed-radix partial value reduced
/// modulo the next prime, rebuilt from the digits already emitted:
/// `X_{i-1} mod p_i = sum_{j<i} (M_j mod p_i) * t_j`. Reducing the partial
/// value through `m` first would not preserve that residue when the target
/// modulus differs from the CRT primes.
fn convolve_multi_prime(
    a: &NmodMPoly,
    b: &NmodMPoly,
    need: usize,
    n: usize,
    da: u64,
    db: u64,
) -> Option<Vec<u64>> {
    let m = a.mod_ctx.n;
    let min_len = a.len().min(b.len()) as u64;
    let bits_m = 64 - (m - 1).leading_zeros();
    let log_min = if min_len <= 1 {
        0
    } else {
        64 - (min_len - 1).leading_zeros()
    };
    let bound_bits = 2 * bits_m + log_min + 1;

    let mut chosen: Vec<&'static NttPrime30> = Vec::new();
    let mut product_bits = 0u32;
    for prime in NTT_PRIMES_30_BATCH8.iter() {
        if n > prime.max_len() {
            continue;
        }
        chosen.push(prime);
        product_bits += 32 - prime.p.leading_zeros();
        // The bit lengths of the primes over-estimate their product by up to
        // k - 1 bits (each `p_i > 2^(b_i - 1)`). Require the conservative
        // lower bound so the CRT modulus provably exceeds the largest integer
        // coefficient `min_len * (m - 1)^2`.
        let guaranteed_bits = product_bits - chosen.len() as u32 + 1;
        if guaranteed_bits >= bound_bits {
            break;
        }
    }
    let guaranteed_bits = product_bits - chosen.len() as u32 + 1;
    if chosen.is_empty() || guaranteed_bits < bound_bits {
        return None;
    }

    let mut residues: Vec<Vec<u32>> = Vec::with_capacity(chosen.len());
    for prime in &chosen {
        let (da_dense, _) = dense_coeffs_mod(a, prime.p, da);
        let (db_dense, _) = dense_coeffs_mod(b, prime.p, db);
        residues.push(convolve_univariate(&da_dense, &db_dense, prime));
    }

    // Garner digits: x = sum_i M_i * t_i with M_i = prod_{j<i} p_j, computed
    // modulo the target modulus. A 30-bit digit times a 64-bit M_i fits u128.
    // `mj_mod[i][j]` is `M_j mod p_i`, used to recover the exact partial value
    // modulo `p_i` without ever materialising the full integer.
    let m128 = m as u128;
    let k = chosen.len();
    let mut prefix: Vec<u128> = Vec::with_capacity(k);
    let mut inverses: Vec<u128> = Vec::with_capacity(k);
    let mut mj_mod: Vec<Vec<u64>> = Vec::with_capacity(k);
    let mut prod_mod_m: u128 = 1;
    for (i, prime) in chosen.iter().enumerate() {
        let p = prime.p as u128;
        prefix.push(prod_mod_m);
        // M_i = prod_{j<i} p_j as an exact integer; recompute it modulo p_i
        // incrementally (the full product exceeds u128 for large prime sets)
        // and retain the intermediate prefixes for digit extraction.
        let mut m_mod_p: u64 = 1;
        let mut row: Vec<u64> = Vec::with_capacity(i);
        for prev in &chosen[..i] {
            row.push(m_mod_p);
            m_mod_p = ((m_mod_p as u128 * prev.p as u128) % p) as u64;
        }
        let inv = crate::fft::ntt30::inv_mod(m_mod_p as u32, prime.p) as u128;
        inverses.push(inv);
        mj_mod.push(row);
        prod_mod_m = (prod_mod_m * p) % m128;
    }

    let mut out = vec![0u64; need];
    let mut digits = vec![0u64; k];
    for (slot_idx, slot) in out.iter_mut().enumerate() {
        let mut x: u128 = 0;
        for (i, prime) in chosen.iter().enumerate() {
            let p = prime.p as u64;
            // X_{i-1} mod p_i, rebuilt from the digits computed so far.
            let mut cur: u64 = 0;
            for (j, &mj) in mj_mod[i].iter().enumerate() {
                cur = ((cur as u128 + mj as u128 * digits[j] as u128) % p as u128) as u64;
            }
            let r = residues[i][slot_idx] as u64;
            let diff = if r >= cur { r - cur } else { r + p - cur };
            let t = ((diff as u128 * inverses[i]) % p as u128) as u64;
            digits[i] = t;
            x = (x + prefix[i] * t as u128) % m128;
        }
        *slot = x as u64;
    }
    Some(out)
}

/// Multiplies two one-variable modular polynomials through the NTT.
///
/// Returns `None` when the input is not a dense-enough univariate product or
/// the transform length cannot be supported.
pub fn mul_univar_nmod_ntt(a: &NmodMPoly, b: &NmodMPoly) -> Option<NmodMPoly> {
    let ctx = &a.ctx;
    if ctx.nvars != 1 || b.ctx.nvars != 1 {
        return None;
    }
    if ctx != &b.ctx || a.mod_ctx != b.mod_ctx {
        return None;
    }
    if ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return None;
    }
    if a.len().min(b.len()) < UNIVAR_NTT_MIN_LEN {
        return None;
    }

    let mask = coeff_mask(ctx);
    let sh = exp_shift(ctx);
    let mut da = 0u64;
    let mut db = 0u64;
    for i in 0..a.len() {
        da = da.max((a.exps[i] >> sh) & mask);
    }
    for i in 0..b.len() {
        db = db.max((b.exps[i] >> sh) & mask);
    }
    // The product can widen the exponent packing; mirror the array path. The
    // one-variable maxima scan above replaces `max_per_var`'s per-term unpack.
    let req = ctx.bits_for_max(&[da + db]);
    if req > ctx.bits {
        return mul_univar_nmod_ntt(&a.repack(req), &b.repack(req));
    }
    let need = da + db + 1;
    if need as usize > UNIVAR_NTT_MAX_LEN {
        return None;
    }
    // Reject genuinely sparse inputs: the transform length must stay within a
    // small factor of the term count, otherwise Johnson's heap merge wins.
    if need as u128 > 4 * (a.len() + b.len()) as u128 {
        return None;
    }
    let n = need.next_power_of_two() as usize;

    let m = a.mod_ctx.n;
    if m <= u32::MAX as u64 {
        if let Some(prime) = NttPrime30::by_p(m as u32) {
            if n > prime.max_len() {
                return None;
            }
            let (da_dense, _) = dense_coeffs_mod(a, prime.p, da);
            let (db_dense, _) = dense_coeffs_mod(b, prime.p, db);
            let dense = convolve_univariate(&da_dense, &db_dense, prime);
            return Some(dense_to_poly_u32(ctx, &dense, need as usize, m));
        }
    }
    let dense = convolve_multi_prime(a, b, need as usize, n, da, db)?;
    Some(dense_to_poly(ctx, &dense, need as usize, m))
}

/// Converts a single-prime dense convolution into a normalised descending-term
/// polynomial. Residues are already reduced modulo the transform prime.
fn dense_to_poly_u32(ctx: &crate::ctx::MPolyCtx, dense: &[u32], need: usize, m: u64) -> NmodMPoly {
    let mut out = NmodMPoly::with_capacity(ctx.clone(), zym_core::Nmod::new(m), need);
    out.coeffs.reserve(need);
    out.exps.reserve(need);
    for (k, &c) in dense.iter().enumerate().take(need).rev() {
        if c == 0 {
            continue;
        }
        out.exps.push(pack_exp(ctx, k as u64));
        out.coeffs.push(c as u64);
    }
    out
}

/// Converts dense ascending coefficients into a normalised descending-term
/// `NmodMPoly`.
fn dense_to_poly(ctx: &crate::ctx::MPolyCtx, dense: &[u64], need: usize, m: u64) -> NmodMPoly {
    let mut out = NmodMPoly::with_capacity(ctx.clone(), zym_core::Nmod::new(m), need);
    out.coeffs.reserve(need);
    out.exps.reserve(need);
    for (k, &c) in dense.iter().enumerate().take(need).rev() {
        if c == 0 {
            continue;
        }
        out.exps.push(pack_exp(ctx, k as u64));
        out.coeffs.push(c % m);
    }
    out
}
