//! 30-bit Fourier prime field arithmetic.
//!
//! This module is the CPU reference for the Phase 2 WGSL kernels: branchless
//! `(r >> 31) & p` corrections, a pure-`u32` 16-bit-limb `mul_hi_lo_16`, and
//! the two-multiplication Fourier–Montgomery reduction used by CUMODP.

use bytemuck::{Pod, Zeroable};

/// One element of a 30-bit prime field. Always kept in `[0, p)`.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Pod, Zeroable)]
pub struct Fp30(pub u32);

const _: () = assert!(std::mem::size_of::<Fp30>() == 4);

impl Fp30 {
    #[inline(always)]
    pub const fn zero() -> Self {
        Self(0)
    }

    #[inline(always)]
    pub const fn one() -> Self {
        Self(1)
    }

    /// Branchless addition modulo `p` (inputs must be `< p < 2^30`).
    #[inline(always)]
    pub const fn add(self, rhs: Self, p: u32) -> Self {
        // CUMODP writes `(r >> 31) & p` on a signed int32, where the shift
        // yields an all-ones mask. With unsigned `u32` the equivalent mask is
        // `0 - (r >> 31)`.
        let r = self.0.wrapping_add(rhs.0).wrapping_sub(p);
        let mask = 0u32.wrapping_sub(r >> 31);
        Self(r.wrapping_add(mask & p))
    }

    /// Branchless subtraction modulo `p`.
    #[inline(always)]
    pub const fn sub(self, rhs: Self, p: u32) -> Self {
        let r = self.0.wrapping_sub(rhs.0);
        let mask = 0u32.wrapping_sub(r >> 31);
        Self(r.wrapping_add(mask & p))
    }

    #[inline(always)]
    pub const fn neg(self, p: u32) -> Self {
        Self(if self.0 == 0 { 0 } else { p - self.0 })
    }

    /// Reference multiplication using a 128-bit intermediate.
    #[inline(always)]
    pub const fn mul(self, rhs: Self, p: u32) -> Self {
        Self((((self.0 as u64) * (rhs.0 as u64)) % (p as u64)) as u32)
    }

    #[inline(always)]
    pub const fn pow(self, mut exp: u64, p: u32) -> Self {
        let mut base = self;
        let mut acc = Self(1);
        while exp > 0 {
            if exp & 1 == 1 {
                acc = acc.mul(base, p);
            }
            base = base.mul(base, p);
            exp >>= 1;
        }
        acc
    }

    /// Multiplicative inverse via Fermat's little theorem (prime modulus).
    #[inline]
    pub fn inv(self, p: u32) -> Self {
        debug_assert!(self.0 != 0);
        self.pow((p - 2) as u64, p)
    }

    #[inline(always)]
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// 24-byte Fourier-prime context, byte-for-byte compatible with CUMODP's
/// `fprime_t` and suitable for a WGSL uniform buffer.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct FourierPrime {
    /// Prime `p = c * 2^npow + 1`.
    pub p: u32,
    /// Odd cofactor `(p - 1) >> npow`.
    pub c: u32,
    /// 2-adic valuation of `p - 1`; maximum FFT length is `2^npow`.
    pub npow: u32,
    /// `ceil(log2(p))`.
    pub rpow: u32,
    /// `2^rpow mod p` (the Montgomery "one").
    pub r: u32,
    /// `rpow - npow`.
    pub rnpow: u32,
}

const _: () = assert!(std::mem::size_of::<FourierPrime>() == 24);
const _: () = assert!(std::mem::align_of::<FourierPrime>() == 4);

impl FourierPrime {
    /// Derives all constants from a prime of the form `c * 2^k + 1`.
    pub const fn from_p(p: u32) -> Self {
        assert!(p > 2 && p & 1 == 1);
        let two_adicity = (p - 1).trailing_zeros();
        let c = (p - 1) >> two_adicity;
        let rpow = 32 - p.leading_zeros();
        let r = ((1u64 << rpow) % (p as u64)) as u32;
        Self {
            p,
            c,
            npow: two_adicity,
            rpow,
            r,
            rnpow: rpow - two_adicity,
        }
    }

    #[inline]
    pub fn mul_mod(&self, a: u32, b: u32) -> u32 {
        (((a as u64) * (b as u64)) % (self.p as u64)) as u32
    }

    /// Converts to Montgomery/Fourier representation: `a * R mod p`.
    #[inline]
    pub fn frep(&self, a: u32) -> u32 {
        self.mul_mod(a, self.r)
    }

    /// Converts out of Fourier representation.
    #[inline]
    pub fn inv_frep(&self, a: u32) -> u32 {
        fourier_reduction(a, 1, self)
    }
}

/// Precomputed constants for `p = 469762049 = 7 * 2^26 + 1` (CUMODP default).
pub const PRIME_469762049: FourierPrime = FourierPrime {
    p: 469_762_049,
    c: 7,
    npow: 26,
    rpow: 29,
    r: 67_108_863,
    rnpow: 3,
};

/// `p = 998244353 = 119 * 2^23 + 1`.
pub const PRIME_998244353: FourierPrime = FourierPrime {
    p: 998_244_353,
    c: 119,
    npow: 23,
    rpow: 30,
    r: 75_497_471,
    rnpow: 7,
};

/// `p = 754974721 = 45 * 2^24 + 1`.
pub const PRIME_754974721: FourierPrime = FourierPrime {
    p: 754_974_721,
    c: 45,
    npow: 24,
    rpow: 30,
    r: 318_767_103,
    rnpow: 6,
};

/// The three precomputed Fourier primes.
pub const FOURIER_PRIMES: [FourierPrime; 3] = [PRIME_469762049, PRIME_998244353, PRIME_754974721];

/// Pure-`u32` 32x32 -> 64 multiplication using four 16-bit limb products.
#[inline(always)]
pub fn mul_hi_lo_16(a: u32, b: u32) -> (u32, u32) {
    let a0 = a & 0xFFFF;
    let a1 = a >> 16;
    let b0 = b & 0xFFFF;
    let b1 = b >> 16;

    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;

    let mid = (p00 >> 16) + (p01 & 0xFFFF) + (p10 & 0xFFFF);
    let lo = (p00 & 0xFFFF) | (mid << 16);
    let hi = p11 + (p01 >> 16) + (p10 >> 16) + (mid >> 16);
    (hi, lo)
}

/// Splits `a * b` at bit `k`: returns `(floor(a*b / 2^k), (a*b) mod 2^k)`.
#[inline(always)]
pub fn mul_hi_lo_shift(a: u32, b: u32, k: u32) -> (u32, u32) {
    debug_assert!(k > 0 && k < 32);
    let (hi, lo) = mul_hi_lo_16(a, b);
    let q = (lo >> k) | (hi << (32 - k));
    let r = lo & ((1u32 << k) - 1);
    (q, r)
}

/// CUMODP's two-multiplication Fourier reduction: returns `a * b * R^-1 mod p`
/// where `R = 2^rpow`.
///
/// **Erratum / intentional deviation:** CUMODP computes the correction term as
/// `(c * r2) >> rnpow`. That form overflows 32-bit signed arithmetic whenever
/// the odd cofactor `c >= 45` (e.g. `p = 754974721 = 45·2^24 + 1`), so this
/// implementation deliberately evaluates it as `(r2 >> rnpow) * c` instead.
/// The two expressions are mathematically equivalent, but the shifted-first
/// order keeps every intermediate inside 32 bits. Do not "align" this line
/// back to CUMODP's ordering.
#[inline(always)]
pub fn fourier_reduction(a: u32, b: u32, fp: &FourierPrime) -> u32 {
    let (q1, r1) = mul_hi_lo_shift(a, b, fp.rpow);
    let (q2, r2) = mul_hi_lo_shift(r1, fp.p - 1, fp.rpow);
    let mut t = q1.wrapping_sub(q2);
    let x = (r2 >> fp.rnpow).wrapping_mul(fp.c);
    t = t.wrapping_add(x);
    // Signed-shift masks, expressed without signed overflow.
    t = t.wrapping_add(0u32.wrapping_sub(t >> 31) & fp.p);
    t = t.wrapping_sub(fp.p);
    t = t.wrapping_add(0u32.wrapping_sub(t >> 31) & fp.p);
    t
}

/// Multiplies in Fourier representation: `fourier_reduction(a, b)` followed by
/// the Montgomery rescale is exactly `a*b*R^-1 mod p`, which is the
/// representation used by the NTT pipeline.
#[inline(always)]
pub fn fourier_mul(a: u32, b: u32, fp: &FourierPrime) -> u32 {
    fourier_reduction(a, b, fp)
}
