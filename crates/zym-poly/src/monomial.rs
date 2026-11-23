//! Monomial arithmetic on bit-packed exponent vectors.
//!
//! With one word (`N == 1`) each operation is a handful of integer
//! instructions: addition is a `u64` add, overflow detection is one AND,
//! ordering is a single XOR plus an unsigned comparison (DegRevLex), and
//! divisibility is a subtract plus an AND.

use std::cmp::Ordering as CmpOrdering;

use crate::ctx::MPolyCtx;

#[inline]
pub fn monomial_add_into(ctx: &MPolyCtx, a: &[u64], b: &[u64], out: &mut [u64]) {
    debug_assert_eq!(a.len(), ctx.words_per_exp);
    debug_assert_eq!(b.len(), ctx.words_per_exp);
    for w in 0..ctx.words_per_exp {
        out[w] = a[w].wrapping_add(b[w]);
    }
}

#[inline]
pub fn monomial_add(ctx: &MPolyCtx, a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = vec![0u64; ctx.words_per_exp];
    monomial_add_into(ctx, a, b, &mut out);
    out
}

#[inline]
pub fn monomial_sub_into(ctx: &MPolyCtx, a: &[u64], b: &[u64], out: &mut [u64]) {
    for w in 0..ctx.words_per_exp {
        out[w] = a[w].wrapping_sub(b[w]);
    }
}

#[inline]
pub fn monomial_sub(ctx: &MPolyCtx, a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = vec![0u64; ctx.words_per_exp];
    monomial_sub_into(ctx, a, b, &mut out);
    out
}

/// Any guard bit set means at least one field overflowed.
#[inline]
pub fn monomial_overflows(ctx: &MPolyCtx, x: &[u64]) -> bool {
    for w in 0..ctx.words_per_exp {
        if x[w] & ctx.overflow_mask[w] != 0 {
            return true;
        }
    }
    false
}

/// Monomial comparison in the context's ordering.
#[inline]
pub fn monomial_cmp(ctx: &MPolyCtx, a: &[u64], b: &[u64]) -> CmpOrdering {
    if ctx.words_per_exp == 1 {
        let x = a[0] ^ ctx.cmpmask[0];
        let y = b[0] ^ ctx.cmpmask[0];
        return x.cmp(&y);
    }
    for w in (0..ctx.words_per_exp).rev() {
        let x = a[w] ^ ctx.cmpmask[w];
        let y = b[w] ^ ctx.cmpmask[w];
        if x != y {
            return x.cmp(&y);
        }
    }
    CmpOrdering::Equal
}

/// `true` when `b` divides `a` (i.e. every field of `b` <= the corresponding
/// field of `a`). Underflow borrows set the guard bit of the affected field.
#[inline]
pub fn monomial_divides(ctx: &MPolyCtx, a: &[u64], b: &[u64]) -> bool {
    for w in 0..ctx.words_per_exp {
        if (a[w].wrapping_sub(b[w])) & ctx.overflow_mask[w] != 0 {
            return false;
        }
    }
    true
}

/// Branchless field-wise maximum.
#[inline]
pub fn monomial_max_into(ctx: &MPolyCtx, a: &[u64], b: &[u64], out: &mut [u64]) {
    pick_into(ctx, a, b, out, true);
}

/// Branchless field-wise minimum.
#[inline]
pub fn monomial_min_into(ctx: &MPolyCtx, a: &[u64], b: &[u64], out: &mut [u64]) {
    pick_into(ctx, a, b, out, false);
}

#[inline]
pub fn monomial_max(ctx: &MPolyCtx, a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = vec![0u64; ctx.words_per_exp];
    monomial_max_into(ctx, a, b, &mut out);
    out
}

#[inline]
pub fn monomial_min(ctx: &MPolyCtx, a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = vec![0u64; ctx.words_per_exp];
    monomial_min_into(ctx, a, b, &mut out);
    out
}

#[inline]
fn pick_into(ctx: &MPolyCtx, a: &[u64], b: &[u64], out: &mut [u64], want_max: bool) {
    let bits = ctx.bits as usize;
    let fmask = ctx.field_mask();
    for w in 0..ctx.words_per_exp {
        let mut word = 0u64;
        for j in 0..ctx.fields_per_word {
            let sh = j * bits;
            let x = (a[w] >> sh) & fmask;
            let y = (b[w] >> sh) & fmask;
            // Select `y` when y is on the desired side of x.
            let cmp = if want_max {
                x.wrapping_sub(y)
            } else {
                y.wrapping_sub(x)
            };
            // cmp has bit 63 set iff the first operand is "less" (borrow).
            let select_b = 0u64.wrapping_sub(cmp >> 63);
            let chosen = (x & !select_b) | (y & select_b);
            word |= chosen << sh;
        }
        out[w] = word;
    }
}

/// Multiply every field by a small unsigned scalar (used by dense packing).
#[inline]
pub fn monomial_mul_ui_into(ctx: &MPolyCtx, a: &[u64], scalar: u64, out: &mut [u64]) {
    let fmask = ctx.field_mask();
    let bits = ctx.bits as usize;
    for w in 0..ctx.words_per_exp {
        let mut word = 0u64;
        for j in 0..ctx.fields_per_word {
            let sh = j * bits;
            let v = (a[w] >> sh) & fmask;
            word |= (v.wrapping_mul(scalar) & fmask) << sh;
        }
        out[w] = word;
    }
}
