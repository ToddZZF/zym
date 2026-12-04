//! Arbitrary-precision side arena for `Coeff8` values that do not fit inline.
//!
//! Backed exclusively by pure-Rust `malachite-nz` so the crate compiles for
//! both native targets and `wasm32-unknown-unknown` without any C/C++ FFI.
//!
//! Every value stored here is a canonical rational: denominator positive,
//! `gcd(|num|, den) = 1`, and integers carry `den = 1`. The arena never
//! deduplicates values: identity is content based (`Coeff8::hash_content`), not
//! index based, which keeps canonical forms independent of arena history.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use malachite_base::num::arithmetic::traits::{Gcd, UnsignedAbs};
use malachite_base::num::logic::traits::SignificantBits;
use malachite_nz::integer::Integer;
use malachite_nz::natural::Natural;
use parking_lot::RwLock;

/// Side-table handle for a big coefficient.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Pod, Zeroable)]
pub struct BigId(pub u32);

const _: () = assert!(std::mem::size_of::<BigId>() == 4);

/// A canonical arbitrary-precision rational number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigVal {
    pub num: Integer,
    /// Always positive; `1` for integers.
    pub den: Integer,
}

fn gcd_natural(a: &Natural, b: &Natural) -> Natural {
    a.gcd(b)
}

/// Limb thresholds for the one-level Karatsuba split. Malachite 0.15's
/// SIMD/lazy-reduction FFT beats three half-size Toom products below 4096
/// limbs, and the split only pays off when the pool has at least three
/// workers; the single-thread path always calls malachite directly.
const KARATSUBA_MIN_LIMBS: usize = 4096;
const KARATSUBA_MAX_LIMBS: usize = 8192;
const KARATSUBA_MAX_IMBALANCE: usize = 2;

fn mul_integer(a: &Integer, b: &Integer) -> Integer {
    let la = (a.unsigned_abs_ref().significant_bits() as usize).div_ceil(64);
    let lb = (b.unsigned_abs_ref().significant_bits() as usize).div_ceil(64);
    let (min, max) = (la.min(lb), la.max(lb));
    if min < KARATSUBA_MIN_LIMBS
        || max > KARATSUBA_MAX_LIMBS
        || max > KARATSUBA_MAX_IMBALANCE * min
        || crate::parallel::worker_count() < 3
    {
        return a * b;
    }
    let zero = Integer::from(0u32);
    let negative = (a < &zero) != (b < &zero);
    let al = a.unsigned_abs_ref().clone().into_limbs_asc();
    let bl = b.unsigned_abs_ref().clone().into_limbs_asc();
    let mid = max / 2;
    let a0 = Natural::from_owned_limbs_asc(al[..mid].to_vec());
    let a1 = Natural::from_owned_limbs_asc(al[mid..].to_vec());
    let b0 = Natural::from_owned_limbs_asc(bl[..mid].to_vec());
    let b1 = Natural::from_owned_limbs_asc(bl[mid..].to_vec());
    let products = crate::parallel::map(3, |i| match i {
        0 => &a0 * &b0,
        1 => &a1 * &b1,
        _ => (&a0 + &a1) * (&b0 + &b1),
    });
    let mut it = products.into_iter();
    let p0 = it.next().expect("three products");
    let p1 = it.next().expect("three products");
    let p2 = it.next().expect("three products");
    // For non-negative operands (a0+a1)(b0+b1) >= a0b0 + a1b1, so the middle
    // term is a Natural subtraction.
    let mid_term = (&p2 - &p1) - &p0;
    let shift = mid as u64 * 64;
    let hi = p1 << (2 * shift);
    let res = p0 + (mid_term << shift) + hi;
    Integer::from_sign_and_abs(!negative, res)
}

impl BigVal {
    #[inline]
    pub fn zero() -> Self {
        Self {
            num: Integer::from(0u32),
            den: Integer::from(1u32),
        }
    }

    #[inline]
    pub fn one() -> Self {
        Self {
            num: Integer::from(1u32),
            den: Integer::from(1u32),
        }
    }

    pub fn from_integer(num: Integer) -> Self {
        Self {
            num,
            den: Integer::from(1u32),
        }
    }

    pub fn from_i128(v: i128) -> Self {
        Self::from_integer(Integer::from(v))
    }

    pub fn from_i64(v: i64) -> Self {
        Self::from_integer(Integer::from(v))
    }

    /// Builds a canonical rational from an arbitrary numerator/denominator.
    pub fn from_parts(num: Integer, den: Integer) -> Option<Self> {
        if den == 0 {
            return None;
        }
        let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
        if num == 0 {
            return Some(Self::zero());
        }
        let g = gcd_natural(&num.clone().unsigned_abs(), &den.clone().unsigned_abs());
        if g == Natural::from(1u32) {
            Some(Self { num, den })
        } else {
            let g_int = Integer::from(g);
            let g_int2 = g_int.clone();
            Some(Self {
                num: num / g_int,
                den: den / g_int2,
            })
        }
    }

    pub fn from_i128_parts(num: i128, den: i128) -> Option<Self> {
        if den == 0 {
            return None;
        }
        Self::from_parts(Integer::from(num), Integer::from(den))
    }

    #[inline]
    pub fn is_integer(&self) -> bool {
        self.den == 1
    }

    #[inline]
    pub fn is_zero(&self) -> bool {
        self.num == 0
    }

    #[inline]
    pub fn is_negative(&self) -> bool {
        self.num < 0
    }

    #[inline]
    pub fn is_one(&self) -> bool {
        self.num == 1 && self.den == 1
    }

    /// Whether this value has a canonical inline `Coeff8` representation.
    /// Such values must be demoted instead of stored in a `BigArena`.
    pub(crate) fn is_inlineable(&self) -> bool {
        use crate::coeff::Coeff8;
        if self.den == 1 {
            return self
                .to_i64_checked()
                .map(|v| v >= Coeff8::COEFF_MIN && v <= Coeff8::COEFF_MAX)
                .unwrap_or(false);
        }
        match (self.num_i32_checked(), self.den_u32_checked()) {
            (Some(n), Some(d)) => {
                (n as i64) >= Coeff8::RAT_NUM_MIN
                    && (n as i64) <= Coeff8::RAT_NUM_MAX
                    && d > 1
                    && n != 0
            }
            _ => false,
        }
    }

    pub fn neg(&self) -> Self {
        Self {
            num: -&self.num,
            den: self.den.clone(),
        }
    }

    /// Borrow-based addition. Integer operands skip `from_parts` entirely, so
    /// the common integer-only path never touches a GCD.
    pub fn add_borrowed(&self, other: &Self) -> Self {
        if self.den == 1 && other.den == 1 {
            return Self::from_integer(&self.num + &other.num);
        }
        let num = &self.num * &other.den + &other.num * &self.den;
        let den = &self.den * &other.den;
        Self::from_parts(num, den).expect("non-zero denominator")
    }

    /// Borrow-based subtraction with the same integer fast path.
    pub fn sub_borrowed(&self, other: &Self) -> Self {
        if self.den == 1 && other.den == 1 {
            return Self::from_integer(&self.num - &other.num);
        }
        let num = &self.num * &other.den - &other.num * &self.den;
        let den = &self.den * &other.den;
        Self::from_parts(num, den).expect("non-zero denominator")
    }

    /// Borrow-based multiplication. Integer x integer stays integer without a
    /// GCD; mixed/rational products fall back to canonicalisation.
    pub fn mul_borrowed(&self, other: &Self) -> Self {
        // The fused radix-4 50-bit f64 NTT (`coeff::sd_ntt`) is A/B-tested
        // here: it needs ~0.60 ms at 131072 bits, while malachite-nz 0.15's
        // SIMD FFT needs ~0.10 ms, so the exact fallback stays authoritative.
        if self.den == 1 && other.den == 1 {
            return Self::from_integer(mul_integer(&self.num, &other.num));
        }
        let num = &self.num * &other.num;
        let den = &self.den * &other.den;
        Self::from_parts(num, den).expect("non-zero denominator")
    }

    /// Exact integer division: `Some(q)` only when `self == q * other` and
    /// `q` is an integer. Returns `None` for division by zero or a non-integral
    /// quotient.
    pub fn div_exact_borrowed(&self, other: &Self) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        if self.den == 1 && other.den == 1 {
            let q = &self.num / &other.num;
            if &q * &other.num == self.num {
                return Some(Self::from_integer(q));
            }
            return None;
        }
        let num = &self.num * &other.den;
        let den = &self.den * &other.num;
        let v = Self::from_parts(num, den)?;
        if v.den == 1 {
            Some(v)
        } else {
            None
        }
    }

    pub fn add(&self, other: &Self) -> Self {
        self.add_borrowed(other)
    }

    pub fn sub(&self, other: &Self) -> Self {
        self.sub_borrowed(other)
    }

    pub fn mul(&self, other: &Self) -> Self {
        self.mul_borrowed(other)
    }

    pub fn div(&self, other: &Self) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        let num = &self.num * &other.den;
        let den = &self.den * &other.num;
        Self::from_parts(num, den)
    }

    pub fn cmp_val(&self, other: &Self) -> std::cmp::Ordering {
        // Both denominators are positive, so cross-multiplication preserves order.
        let lhs = &self.num * &other.den;
        let rhs = &other.num * &self.den;
        lhs.cmp(&rhs)
    }

    pub fn to_i64_checked(&self) -> Option<i64> {
        if self.den != 1 {
            return None;
        }
        i64::try_from(&self.num).ok()
    }

    pub fn to_i32_checked(&self) -> Option<i32> {
        if self.den != 1 {
            return None;
        }
        i32::try_from(&self.num).ok()
    }

    pub fn num_i32_checked(&self) -> Option<i32> {
        i32::try_from(&self.num).ok()
    }

    pub fn den_u32_checked(&self) -> Option<u32> {
        u32::try_from(&self.den).ok()
    }

    pub fn to_string_value(&self) -> String {
        if self.den == 1 {
            self.num.to_string()
        } else {
            format!("{}/{}", self.num, self.den)
        }
    }

    /// Absolute value, used by `Coeff8::gcd`.
    pub fn abs(&self) -> Self {
        if self.is_negative() {
            self.neg()
        } else {
            self.clone()
        }
    }
}

/// Append-only arena of [`BigVal`]s. Reads are cheap `Arc` clones under a short
/// read lock; writes take the write lock once.
///
/// Every arena is tagged as belonging to the base or scratch region; values it
/// hands out carry that tag in the coefficient reference so arithmetic never
/// looks a scratch id up in the base arena (or vice versa).
pub struct BigArena {
    vals: RwLock<Vec<Arc<BigVal>>>,
    scratch: bool,
}

impl Default for BigArena {
    fn default() -> Self {
        Self::new()
    }
}

impl BigArena {
    pub fn new() -> Self {
        Self {
            vals: RwLock::new(Vec::new()),
            scratch: false,
        }
    }

    /// Creates a scratch-region arena. Values are tagged as scratch refs and
    /// are reclaimed by `Arena::reset_scratch`.
    pub fn new_scratch() -> Self {
        Self {
            vals: RwLock::new(Vec::new()),
            scratch: true,
        }
    }

    #[inline]
    pub fn is_scratch(&self) -> bool {
        self.scratch
    }

    #[inline]
    pub fn tag_int(&self, id: BigId) -> crate::coeff::Coeff8 {
        if self.scratch {
            crate::coeff::Coeff8::from_scratch_big_int_id(id)
        } else {
            crate::coeff::Coeff8::from_big_int_id(id)
        }
    }

    #[inline]
    pub fn tag_rat(&self, id: BigId) -> crate::coeff::Coeff8 {
        if self.scratch {
            crate::coeff::Coeff8::from_scratch_big_rat_id(id)
        } else {
            crate::coeff::Coeff8::from_big_rat_id(id)
        }
    }

    pub fn push(&self, v: BigVal) -> BigId {
        assert!(
            !v.is_inlineable(),
            "inlineable value must be demoted to a Coeff8, not stored in BigArena"
        );
        let mut vals = self.vals.write();
        let id = vals.len() as u32;
        vals.push(Arc::new(v));
        BigId(id)
    }

    pub fn get(&self, id: BigId) -> Arc<BigVal> {
        let vals = self.vals.read();
        vals[id.0 as usize].clone()
    }

    pub fn with<R>(&self, id: BigId, f: impl FnOnce(&BigVal) -> R) -> R {
        let vals = self.vals.read();
        f(&vals[id.0 as usize])
    }

    /// Borrows two values under one read lock, so binary operations never
    /// deep-clone their operands.
    pub fn with2<R>(&self, a: BigId, b: BigId, f: impl FnOnce(&BigVal, &BigVal) -> R) -> R {
        let vals = self.vals.read();
        f(&vals[a.0 as usize], &vals[b.0 as usize])
    }

    pub fn len(&self) -> usize {
        self.vals.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Clears every stored value. Any outstanding [`Coeff8`](crate::Coeff8)
    /// big reference becomes invalid; callers must drop such coefficients
    /// before clearing.
    pub fn clear(&self) {
        self.vals.write().clear();
    }
}

#[cfg(test)]
mod parallel_mul_tests {
    use super::*;

    fn big_int(limbs: usize, seed: u64) -> Integer {
        let vals: Vec<u64> = (0..limbs)
            .map(|i| {
                seed.wrapping_mul(i as u64 + 1)
                    .wrapping_add(0x9E37_79B9_7F4A_7C15)
                    | 1
            })
            .collect();
        Integer::from(Natural::from_owned_limbs_asc(vals))
    }

    #[test]
    fn parallel_karatsuba_matches_direct_multiply() {
        for limbs in [1024usize, 1025, 2048, 3000, 4096] {
            for (sa, sb) in [(1i64, 1i64), (-1, 1), (1, -1), (-1, -1)] {
                let a = big_int(limbs, 0x1234_5678) * Integer::from(sa);
                let b = big_int(limbs, 0x9abc_def0) * Integer::from(sb);
                assert_eq!(
                    mul_integer(&a, &b),
                    &a * &b,
                    "limbs={limbs} signs={sa}/{sb}"
                );
            }
        }
        // Imbalanced operands stay on the direct path but must agree.
        let a = big_int(2048, 7);
        let b = big_int(600, 9);
        assert_eq!(mul_integer(&a, &b), &a * &b);
    }
}
