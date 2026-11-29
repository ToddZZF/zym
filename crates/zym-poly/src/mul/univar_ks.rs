//! Univariate Kronecker substitution for exact `MPoly` products.
//!
//! FLINT's `fmpz_poly/mul_KS.c` packs a dense integer polynomial into one big
//! integer whose base-`2^w` digits are the coefficients, multiplies the two
//! packed integers once, and unpacks the balanced digits. The segment width
//! `w >= bits(a) + bits(b) + ceil(log2(min_len)) + 2` guarantees every true
//! convolution digit stays inside the symmetric range `(-2^(w-1), 2^(w-1))`,
//! so balanced division recovers it exactly.
//!
//! The packed integers carry signed coefficients in two's complement; the
//! product is unpacked through its magnitude (the balanced-digit map is odd,
//! so `digits(-x) = -digits(x)`).

use malachite_nz::integer::Integer;
use malachite_nz::natural::Natural;
use zym_core::{Arena, Coeff8};

use crate::ctx::MPolyCtx;
use crate::mpoly::MPoly;

/// Minimum operand length for the Kronecker path. Below it the packing setup
/// dominates Johnson's quadratic merge.
pub const UNIVAR_KS_MIN_LEN: usize = 32;

/// Segment widths up to 64 bits are packed with direct limb writes.
const UNIVAR_KS_MAX_WIDTH: u32 = 64;

#[inline]
fn exp_shift(ctx: &MPolyCtx) -> usize {
    ctx.slot_shift(ctx.var_field[0])
}

#[inline]
fn coeff_bits(v: i64) -> u32 {
    let a = v.unsigned_abs();
    (64 - a.leading_zeros()).max(1)
}

/// Densifies one operand, returning `(coefficients, max exponent)`.
///
/// `None` when an exponent repeats (the caller's normalisation should have
/// merged those, and exact merging through `Coeff8` is outside this path).
fn densify(p: &MPoly) -> Option<(Vec<i64>, u64)> {
    let ctx = &p.ctx;
    let mask = ctx.field_mask();
    let sh = exp_shift(ctx);
    let mut maxe = 0u64;
    for i in 0..p.len() {
        maxe = maxe.max((p.exps[i] >> sh) & mask);
    }
    let mut dense = vec![0i64; maxe as usize + 1];
    let mut seen = vec![false; maxe as usize + 1];
    for i in 0..p.len() {
        let e = ((p.exps[i] >> sh) & mask) as usize;
        if seen[e] {
            return None;
        }
        seen[e] = true;
        dense[e] = p.coeffs[i].as_small_int()?;
    }
    Some((dense, maxe))
}

#[inline]
fn field_mask(width: usize) -> u64 {
    if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    }
}

/// Writes `v`'s low `width` bits at bit offset `pos` (fields never overlap, so
/// OR is an exact insert).
#[inline]
fn write_bits(limbs: &mut [u64], pos: usize, v: u64, width: usize) {
    let w = pos / 64;
    let sh = pos % 64;
    match width {
        // Power-of-two widths are always limb-aligned, so the field cannot
        // straddle a limb boundary.
        64 => limbs[w] = v,
        32 | 16 | 8 => limbs[w] |= v << sh,
        _ => {
            limbs[w] |= v << sh;
            if sh != 0 && sh + width > 64 {
                limbs[w + 1] |= v >> (64 - sh);
            }
        }
    }
}

/// Packs a signed coefficient vector into the exact integer
/// `Σ c_i * 2^(width*i)`.
///
/// The digits are normalised with an arithmetic carry, which also yields the
/// infinite sign extension for negative values: any digit above the last
/// coefficient becomes `2^width - 1`, i.e. the base-`2^width` two's-complement
/// pattern. Reconstructing as `pattern - 2^ndigits*width` for a negative sign
/// gives the exact value, which is what the balanced-digit unpacker expects.
fn pack_signed(coeffs: &[i64], width: usize) -> Integer {
    debug_assert!(width > 0 && width <= 64);
    let mask = field_mask(width);
    // Enough digits for the coefficients plus at least one sign-extension
    // digit; the value never needs more than `n + 2` fields.
    let ndigits = coeffs.len() + 2 + 64 / width;
    let nwords = (ndigits * width).div_ceil(64);
    // Normalise with an arithmetic carry and write each two's-complement
    // digit straight into the packed limbs; no intermediate digit buffer.
    let mut limbs = vec![0u64; nwords];
    let mut carry: i128 = 0;
    for (i, &c) in coeffs.iter().enumerate() {
        let t = c as i128 + carry;
        let d = (t as u128 & mask as u128) as u64;
        carry = t >> width;
        write_bits(&mut limbs, i * width, d, width);
    }
    debug_assert!(carry == 0 || carry == -1, "coefficient overflow in packing");
    let negative = carry < 0;
    if negative {
        // Any digit above the last coefficient is the infinite sign
        // extension, i.e. `2^width - 1`.
        for i in coeffs.len()..ndigits {
            write_bits(&mut limbs, i * width, mask, width);
        }
        // Convert the sign-extended two's-complement pattern to its
        // magnitude in place (`~x + 1` over the packed integer). The
        // complement covers the zero padding above `nbits`, so fold that
        // excess back into the magnitude by masking.
        let nbits = ndigits * width;
        let mut add = 1u64;
        for limb in limbs.iter_mut() {
            let (v, out) = (!*limb).overflowing_add(add);
            *limb = v;
            add = out as u64;
        }
        let tail = nbits % 64;
        if tail != 0 {
            let last = limbs.len() - 1;
            limbs[last] &= (1u64 << tail) - 1;
        }
    }
    let magnitude = Natural::from_owned_limbs_asc(truncate_limbs(limbs));
    Integer::from_sign_and_abs(!negative, magnitude)
}

fn truncate_limbs(mut limbs: Vec<u64>) -> Vec<u64> {
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
    limbs
}

/// Raw (unsigned) base-`2^width` digit at bit offset `pos`.
#[inline(always)]
fn raw_digit(limbs: &[u64], pos: usize, width: usize) -> u64 {
    let w = pos / 64;
    let sh = pos % 64;
    match width {
        // Power-of-two widths are limb-aligned.
        64 => limbs[w],
        32 => (limbs[w] >> sh) & 0xFFFF_FFFF,
        16 => (limbs[w] >> sh) & 0xFFFF,
        8 => (limbs[w] >> sh) & 0xFF,
        _ => {
            let mask = field_mask(width);
            let mut u = limbs[w] >> sh;
            if sh != 0 && sh + width > 64 {
                if let Some(&next) = limbs.get(w + 1) {
                    u |= next << (64 - sh);
                }
            }
            u & mask
        }
    }
}

/// Decodes `need` balanced base-`2^width` digits with a running carry, then
/// scales by the product sign. The carry lives in a register instead of being
/// written back into the limbs, so a run of negative digits costs no scattered
/// read-modify-write traffic.
fn unpack_balanced(limbs: &[u64], need: usize, width: usize, negative: bool) -> Vec<i64> {
    let base_half = 1u64 << (width - 1);
    let full = 1i128 << width;
    let mut carry = 0u64;
    let mut digits = Vec::with_capacity(need);
    for k in 0..need {
        let v = raw_digit(limbs, k * width, width) + carry;
        let (d, next) = if v >= base_half {
            (v as i128 - full, 1u64)
        } else {
            (v as i128, 0u64)
        };
        carry = next;
        digits.push(if negative { -d } else { d } as i64);
    }
    // The segment width guarantees every convolution digit is below 2^(w-1),
    // so the balanced decomposition fits in `need` digits.
    debug_assert_eq!(carry, 0, "balanced digit overflow");
    digits
}

/// Multiplies two one-variable `MPoly`s through Kronecker substitution.
///
/// Returns `None` when the operands are not small-coefficient dense
/// univariate polynomials (or the digit width exceeds the packing kernel).
pub fn mul_univar_ks(a: &MPoly, b: &MPoly, arena: &Arena) -> Option<MPoly> {
    let ctx = &a.ctx;
    if ctx.nvars != 1 || b.ctx.nvars != 1 || ctx != &b.ctx {
        return None;
    }
    if ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return None;
    }
    if a.len().min(b.len()) < UNIVAR_KS_MIN_LEN {
        return None;
    }
    let req = ctx.required_bits_for_sums(&a.max_per_var(), &b.max_per_var());
    if req > ctx.bits {
        return mul_univar_ks(&a.repack(req), &b.repack(req), arena);
    }

    let (da, dega) = densify(a)?;
    let (db, degb) = densify(b)?;
    let need = dega as usize + degb as usize + 1;
    // Same density guard as the modular path: a genuinely sparse one-variable
    // product belongs on the Johnson heap merge.
    if need as u128 > 4 * (a.len() + b.len()) as u128 {
        return None;
    }

    let bits_a = da.iter().map(|&c| coeff_bits(c)).max().unwrap_or(1);
    let bits_b = db.iter().map(|&c| coeff_bits(c)).max().unwrap_or(1);
    let min_len = da.len().min(db.len());
    let log_min = if min_len <= 1 {
        0
    } else {
        64 - (min_len - 1).leading_zeros()
    };
    // `|c_k| <= len * max|a| * max|b| < 2^(bits_a + bits_b + log_min)`, so a
    // signed balanced digit needs exactly one more bit. Reading the digits
    // with a running carry makes non-byte-aligned widths cheap, and a narrower
    // width shrinks the packed integer (and hence the big multiply).
    let width_bits = bits_a + bits_b + log_min + 1;
    if width_bits > UNIVAR_KS_MAX_WIDTH {
        return None;
    }
    let width = width_bits as usize;

    let pa = pack_signed(&da, width);
    let pb = pack_signed(&db, width);
    let prod = pa * pb;
    let negative = prod < 0;
    let mag = prod.unsigned_abs_ref().clone();
    let mut limbs = mag.into_limbs_asc();
    limbs.resize((need * width).div_ceil(64) + 3, 0);

    let digits = unpack_balanced(&limbs, need, width, negative);

    let mut out = MPoly::with_capacity(ctx.clone(), 0);
    out.coeffs.reserve(need);
    out.exps.reserve(need);
    for (k, &value) in digits.iter().enumerate().rev() {
        if value == 0 {
            continue;
        }
        let mut word = (k as u64) << exp_shift(ctx);
        if let Some(slot) = ctx.degree_slot() {
            word |= (k as u64) << ctx.slot_shift(slot);
        }
        out.exps.push(word);
        out.coeffs
            .push(Coeff8::from_i128(value as i128, &arena.big_for(ctx.region)));
    }
    Some(out)
}

#[cfg(test)]
mod aligned_digit_tests {
    use super::*;

    #[test]
    fn power_of_two_widths_roundtrip() {
        for &width in &[8usize, 16, 32, 64] {
            let mask = field_mask(width);
            let n = 16usize;
            let mut limbs = vec![0u64; (n * width).div_ceil(64) + 1];
            let values: Vec<u64> = (0..n as u64)
                .map(|k| (k.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 13) & mask)
                .collect();
            for (k, &v) in values.iter().enumerate() {
                write_bits(&mut limbs, k * width, v, width);
            }
            for (k, &v) in values.iter().enumerate() {
                assert_eq!(
                    raw_digit(&limbs, k * width, width),
                    v,
                    "width={width} k={k}"
                );
            }
        }
    }

    #[test]
    fn balanced_unpack_recovers_signed_digits() {
        // Construct the magnitude of a small polynomial via pack_signed, then
        // check the running-carry decoder returns the same coefficients for
        // every aligned width.
        for &width in &[8usize, 16, 32] {
            let coeffs: Vec<i64> = (0..24).map(|i| ((i as i64 * 37) % 101) - 50).collect();
            let packed = pack_signed(&coeffs, width);
            let negative = packed < 0;
            let mag = packed.unsigned_abs_ref().clone();
            let mut limbs = mag.into_limbs_asc();
            limbs.resize((coeffs.len() * width).div_ceil(64) + 3, 0);
            let got = unpack_balanced(&limbs, coeffs.len(), width, negative);
            assert_eq!(got, coeffs, "width={width}");
        }
    }
}
