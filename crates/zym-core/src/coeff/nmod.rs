//! FLINT-compatible single-word modular arithmetic.
//!
//! The 56-byte context mirrors FLINT's `nmod_t { n, ninv, norm }` and extends
//! it with the pre-shifted divisor `d = n << norm` (removing a shift from the
//! multiplication hot path) plus the delayed-reduction constants
//! `b1 = 2^64 mod n`, `b2 = 2^128 mod n`, and `floor(2^64 / n)`.

use bytemuck::{Pod, Zeroable};

/// 56-byte modular context: modulus, Möller–Granlund inverse, normalization
/// shift, pre-normalized divisor, and delayed-reduction constants.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct Nmod {
    pub n: u64,
    /// `floor((2^128 - 1) / (n << norm)) - 2^64`.
    pub ninv: u64,
    /// Number of leading zeros of `n`.
    pub norm: u64,
    /// Pre-normalized divisor `n << norm`.
    pub d: u64,
    /// `2^64 mod n`.
    pub b1: u64,
    /// `2^128 mod n`.
    pub b2: u64,
    /// `floor(2^64 / n)`, used for division-free word reduction.
    pub inv64: u64,
}

const _: () = assert!(std::mem::size_of::<Nmod>() == 56);
const _: () = assert!(std::mem::align_of::<Nmod>() == 8);

impl Nmod {
    /// Builds the context, precomputing the Möller–Granlund inverse, the
    /// pre-shifted divisor, and the 192-bit reduction constants.
    pub const fn new(n: u64) -> Self {
        assert!(n > 1, "modulus must be greater than one");
        let norm = n.leading_zeros();
        let d = if norm >= 64 { n } else { n << norm };
        // v = floor((2^128 - 1) / d) - 2^64
        //   = floor(((2^64 - 1 - d) * 2^64 + (2^64 - 1)) / d)
        let num = (((!d) as u128) << 64) | (u64::MAX as u128);
        let ninv = (num / (d as u128)) as u64;
        let b1 = ((1u128 << 64) % (n as u128)) as u64;
        // 2^128 mod n cannot be materialized as a literal shift; fold 2^64.
        let b2 = (((b1 as u128) * (b1 as u128)) % (n as u128)) as u64;
        let inv64 = ((1u128 << 64) / (n as u128)) as u64;
        Self {
            n,
            ninv,
            norm: norm as u64,
            d,
            b1,
            b2,
            inv64,
        }
    }

    #[inline(always)]
    pub const fn modulus(self) -> u64 {
        self.n
    }

    /// Normalization shift of the pre-shifted divisor.
    #[inline(always)]
    pub const fn norm(self) -> u64 {
        self.norm
    }

    #[inline(always)]
    pub const fn add(self, a: u64, b: u64) -> u64 {
        debug_assert!(a < self.n && b < self.n);
        let neg = self.n - a;
        if neg > b {
            a + b
        } else {
            b - neg
        }
    }

    #[inline(always)]
    pub const fn sub(self, a: u64, b: u64) -> u64 {
        debug_assert!(a < self.n && b < self.n);
        if a >= b {
            a - b
        } else {
            self.n - b + a
        }
    }

    #[inline(always)]
    pub const fn neg(self, a: u64) -> u64 {
        if a == 0 {
            0
        } else {
            self.n - a
        }
    }

    /// Möller–Granlund pre-normalized multiplication.
    #[inline(always)]
    pub fn mul(self, a: u64, b: u64) -> u64 {
        debug_assert!(a < self.n && b < self.n);
        let norm = self.norm;
        let b_norm = b << norm;
        let p = (a as u128) * (b_norm as u128);
        let u1 = (p >> 64) as u64;
        let u0 = p as u64;
        // q1:q0 = u1 * ninv + (u1:u0); the final carry is discarded exactly as
        // in FLINT's `add_ssaaaa` usage.
        let q = (u1 as u128).wrapping_mul(self.ninv as u128).wrapping_add(p);
        let q1 = (q >> 64) as u64;
        let q0 = q as u64;
        let mut r = u0.wrapping_sub(q1.wrapping_add(1).wrapping_mul(self.d));
        if r > q0 {
            r = r.wrapping_add(self.d);
        }
        if r >= self.d {
            r -= self.d;
        }
        r >> norm
    }

    /// Normal modular exponentiation.
    pub fn pow(self, mut base: u64, mut exp: u64) -> u64 {
        base %= self.n;
        let mut acc: u64 = 1;
        while exp > 0 {
            if exp & 1 == 1 {
                acc = self.mul(acc, base);
            }
            base = self.mul(base, base);
            exp >>= 1;
        }
        acc
    }

    /// Shoup precomputation for a fixed multiplier: `floor(w * 2^64 / n)`.
    #[inline]
    pub fn precompute_shoup(self, w: u64) -> u64 {
        ((((w % self.n) as u128) << 64) / (self.n as u128)) as u64
    }

    /// Shoup multiplication with a fixed multiplier.
    #[inline]
    pub fn mul_shoup(self, x: u64, w: u64, w_precomp: u64) -> u64 {
        debug_assert!(x < self.n && w < self.n);
        let q = ((w_precomp as u128) * (x as u128)) >> 64;
        let prod = (w as u128) * (x as u128);
        let mut r = prod - q * (self.n as u128);
        if r >= self.n as u128 {
            r -= self.n as u128;
        }
        r as u64
    }

    /// Modular inverse via the extended Euclidean algorithm. Returns `None`
    /// when `a` is not invertible.
    pub fn inv(self, a: u64) -> Option<u64> {
        let a = a % self.n;
        if a == 0 {
            return None;
        }
        let n = self.n as i128;
        let mut t: i128 = 0;
        let mut new_t: i128 = 1;
        let mut r: i128 = n;
        let mut new_r: i128 = a as i128;
        while new_r != 0 {
            let q = r / new_r;
            let t_next = t - q * new_t;
            t = new_t;
            new_t = t_next;
            let r_next = r - q * new_r;
            r = new_r;
            new_r = r_next;
        }
        if r != 1 {
            None
        } else {
            Some(t.rem_euclid(n) as u64)
        }
    }

    #[inline]
    pub fn reduce_u128(self, x: u128) -> u64 {
        (x % (self.n as u128)) as u64
    }

    /// Reduces a `u64` word modulo `n` without hardware division.
    ///
    /// Barrett quotient estimation with `floor(2^64 / n)`: the estimate is at
    /// most one below the true quotient, so `w - q*n` lies in `[0, 2n)` and a
    /// single conditional subtraction finishes the reduction. This also
    /// handles moduli above `2^63`, where `floor(2^64 / n) == 1`.
    #[inline(always)]
    pub fn reduce_word(self, w: u64) -> u64 {
        let q = (((w as u128) * (self.inv64 as u128)) >> 64) as u64;
        let r = w.wrapping_sub(q.wrapping_mul(self.n));
        if r >= self.n {
            r - self.n
        } else {
            r
        }
    }

    /// Reduces a three-word accumulator without any `%` or `/` instruction:
    /// `w2·2^128 + w1·2^64 + w0 (mod n)` folded through the precomputed
    /// `b2 = 2^128 mod n` and `b1 = 2^64 mod n`.
    #[inline]
    pub fn reduce3(self, acc: &Red3Acc) -> u64 {
        acc.reduce(&self)
    }
}

/// Three-word (192-bit) delayed-reduction accumulator.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Red3Acc {
    pub w: [u64; 3],
}

const _: () = assert!(std::mem::size_of::<Red3Acc>() == 24);

impl Red3Acc {
    #[inline]
    pub const fn new() -> Self {
        Self { w: [0; 3] }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.w = [0; 3];
    }

    /// `self += a * b` (full 128-bit product, 192-bit accumulator).
    #[inline]
    pub fn addmul(&mut self, a: u64, b: u64) {
        let p = (a as u128) * (b as u128);
        let lo = p as u64;
        let hi = (p >> 64) as u64;
        let (w0, c0) = self.w[0].overflowing_add(lo);
        let (t1, c1) = self.w[1].overflowing_add(hi);
        let (w1, c2) = t1.overflowing_add(c0 as u64);
        let carry = (c1 as u64) + (c2 as u64);
        let (w2, c3) = self.w[2].overflowing_add(carry);
        debug_assert!(!c3, "Red3Acc overflowed 192 bits");
        self.w = [w0, w1, w2];
    }

    /// Reduces the 192-bit value modulo `m` using only multiplications and
    /// additions (no hardware division).
    #[inline]
    pub fn reduce(&self, m: &Nmod) -> u64 {
        let w0 = m.reduce_word(self.w[0]);
        let w1 = m.reduce_word(self.w[1]);
        let w2 = m.reduce_word(self.w[2]);
        let r = m.add(m.mul(w2, m.b2), m.mul(w1, m.b1));
        m.add(r, w0)
    }
}
