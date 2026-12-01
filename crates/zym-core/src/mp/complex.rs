//! Arbitrary-precision complex arithmetic and elementary functions.
//!
//! All operations take an explicit precision; the value carries no global
//! mode. Division and `hypot` scale by the largest component so intermediate
//! products cannot overflow the `i64` binary exponent.

use std::cmp::Ordering;

use super::float::{BigFloat, BigFloatVal};
use super::transcendental as tr;

/// Arbitrary-precision complex number.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BigComplex {
    pub re: BigFloat,
    pub im: BigFloat,
}

impl BigComplex {
    pub fn new(re: BigFloat, im: BigFloat) -> Self {
        Self { re, im }
    }

    pub fn from_real(re: BigFloat) -> Self {
        let prec = re.prec;
        Self {
            re,
            im: BigFloat::zero(prec),
        }
    }

    pub fn from_i64(v: i64, prec: u32) -> Self {
        Self::from_real(BigFloat::from_i64(v, prec))
    }

    pub fn zero(prec: u32) -> Self {
        Self {
            re: BigFloat::zero(prec),
            im: BigFloat::zero(prec),
        }
    }

    pub fn one(prec: u32) -> Self {
        Self::from_i64(1, prec)
    }

    pub fn i(prec: u32) -> Self {
        Self {
            re: BigFloat::zero(prec),
            im: BigFloat::one(prec),
        }
    }

    pub fn nan(prec: u32) -> Self {
        Self {
            re: BigFloat::nan(prec),
            im: BigFloat::nan(prec),
        }
    }

    pub fn is_zero(&self) -> bool {
        self.re.is_zero() && self.im.is_zero()
    }

    pub fn is_finite(&self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    pub fn is_real(&self) -> bool {
        self.im.is_zero()
    }

    pub fn is_nan(&self) -> bool {
        self.re.is_nan() || self.im.is_nan()
    }

    pub fn prec(&self) -> u32 {
        self.re.prec.min(self.im.prec)
    }

    pub fn round(&self, prec: u32) -> Self {
        Self {
            re: self.re.round(prec),
            im: self.im.round(prec),
        }
    }

    pub fn add(&self, rhs: &Self, prec: u32) -> Self {
        Self {
            re: self.re.add(&rhs.re, prec),
            im: self.im.add(&rhs.im, prec),
        }
    }

    pub fn sub(&self, rhs: &Self, prec: u32) -> Self {
        Self {
            re: self.re.sub(&rhs.re, prec),
            im: self.im.sub(&rhs.im, prec),
        }
    }

    pub fn neg(&self) -> Self {
        Self {
            re: self.re.neg(),
            im: self.im.neg(),
        }
    }

    pub fn conj(&self) -> Self {
        Self {
            re: self.re.clone(),
            im: self.im.neg(),
        }
    }

    pub fn mul(&self, rhs: &Self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(8);
        let ac = self.re.mul(&rhs.re, work);
        let bd = self.im.mul(&rhs.im, work);
        let ad = self.re.mul(&rhs.im, work);
        let bc = self.im.mul(&rhs.re, work);
        Self {
            re: ac.sub(&bd, prec),
            im: ad.add(&bc, prec),
        }
    }

    pub fn div(&self, rhs: &Self, prec: u32) -> Self {
        if rhs.is_zero() {
            // Division by complex zero is undefined (not a signed real
            // infinity); propagate NaN rather than inventing a branch.
            return Self::nan(prec);
        }
        let work = prec.max(53).saturating_add(16);
        // Scale by the largest component of the divisor.
        let scale = rhs.re.abs().max(&rhs.im.abs());
        let c = rhs.re.div(&scale, work);
        let d = rhs.im.div(&scale, work);
        let a = self.re.clone();
        let b = self.im.clone();
        let ac = a.mul(&c, work);
        let bd = b.mul(&d, work);
        let bc = b.mul(&c, work);
        let ad = a.mul(&d, work);
        let den = c.mul(&c, work).add(&d.mul(&d, work), work);
        // z / (m * w') = (z * conj(w')) / (m * |w'|^2)
        let inv_den_scale = den.mul(&scale, work);
        Self {
            re: ac.add(&bd, work).div(&inv_den_scale, prec),
            im: bc.sub(&ad, work).div(&inv_den_scale, prec),
        }
    }

    pub fn recip(&self, prec: u32) -> Self {
        Self::one(prec).div(self, prec)
    }

    pub fn abs(&self, prec: u32) -> BigFloat {
        BigFloat::hypot(&self.re, &self.im, prec)
    }

    pub fn arg(&self, prec: u32) -> BigFloat {
        tr::atan2(&self.im, &self.re, prec)
    }

    pub fn powi(&self, e: i64, prec: u32) -> Self {
        let prec = prec.max(53);
        if e == 0 {
            return Self::one(prec);
        }
        let negative = e < 0;
        let mut base = if negative {
            self.recip(prec.saturating_add(16))
        } else {
            self.clone()
        };
        let mut n = e.unsigned_abs();
        let work = prec.saturating_add(16);
        let mut acc = Self::one(work);
        while n > 0 {
            if n & 1 == 1 {
                acc = acc.mul(&base, work);
            }
            n >>= 1;
            if n > 0 {
                base = base.mul(&base, work);
            }
        }
        acc.round(prec)
    }

    /// Principal square root (`Re >= 0`, branch cut on the negative real
    /// axis).
    pub fn sqrt(&self, prec: u32) -> Self {
        let prec = prec.max(53);
        if self.is_zero() {
            return Self::zero(prec);
        }
        if self.im.is_zero() && !self.re.is_negative() {
            return Self {
                re: self.re.sqrt(prec),
                im: BigFloat::zero(prec),
            };
        }
        let work = prec.saturating_add(16);
        let r = self.abs(work);
        if !self.re.is_negative() {
            let u2 = r
                .add(&self.re, work)
                .div(&BigFloat::from_i64(2, work), work);
            let u = u2.sqrt(work);
            let v = if u.is_zero() {
                BigFloat::zero(work)
            } else {
                self.im
                    .div(&u.mul(&BigFloat::from_i64(2, work), work), work)
            };
            Self {
                re: u.round(prec),
                im: v.round(prec),
            }
        } else {
            let v2 = r
                .sub(&self.re, work)
                .div(&BigFloat::from_i64(2, work), work);
            let mut v = v2.sqrt(work);
            if self.im.is_negative() {
                v = v.neg();
            }
            let u = if v.is_zero() {
                BigFloat::zero(work)
            } else {
                self.im
                    .div(&v.mul(&BigFloat::from_i64(2, work), work), work)
            };
            Self {
                re: u.round(prec),
                im: v.round(prec),
            }
        }
    }

    pub fn exp(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        let e = tr::exp(&self.re, work);
        let (s, c) = tr::sin_cos(&self.im, work);
        Self {
            re: e.mul(&c, prec),
            im: e.mul(&s, prec),
        }
    }

    pub fn ln(&self, prec: u32) -> Self {
        let prec = prec.max(53);
        if self.is_zero() {
            return Self {
                re: BigFloat::neg_infinity(prec),
                im: BigFloat::zero(prec),
            };
        }
        let work = prec.saturating_add(24);
        Self {
            re: tr::ln(&self.abs(work), prec),
            im: self.arg(prec),
        }
    }

    pub fn pow(&self, w: &Self, prec: u32) -> Self {
        let prec = prec.max(53);
        if let (true, Some(e)) = (w.im.is_zero(), w.re.to_i64()) {
            if e.unsigned_abs() <= 4096 {
                return self.powi(e, prec);
            }
        }
        if w.is_zero() {
            return Self::one(prec);
        }
        if self.is_zero() {
            if w.re.is_positive() {
                return Self::zero(prec);
            }
            return Self::nan(prec);
        }
        let work = prec.saturating_add(32);
        w.mul(&self.ln(work), work).exp(prec)
    }

    pub fn sin(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        let (sp, cp) = tr::sin_cos(&self.re, work);
        let sh = tr::sinh(&self.im, work);
        let ch = tr::cosh(&self.im, work);
        Self {
            re: sp.mul(&ch, prec),
            im: cp.mul(&sh, prec),
        }
    }

    pub fn cos(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        let (sp, cp) = tr::sin_cos(&self.re, work);
        let sh = tr::sinh(&self.im, work);
        let ch = tr::cosh(&self.im, work);
        Self {
            re: cp.mul(&ch, prec),
            im: sp.mul(&sh, prec).neg(),
        }
    }

    pub fn tan(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        self.sin(work).div(&self.cos(work), prec)
    }

    pub fn cot(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        self.cos(work).div(&self.sin(work), prec)
    }

    pub fn sec(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        Self::one(work).div(&self.cos(work), prec)
    }

    pub fn csc(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        Self::one(work).div(&self.sin(work), prec)
    }

    pub fn sinh(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        let sh = tr::sinh(&self.re, work);
        let ch = tr::cosh(&self.re, work);
        let (sp, cp) = tr::sin_cos(&self.im, work);
        Self {
            re: sh.mul(&cp, prec),
            im: ch.mul(&sp, prec),
        }
    }

    pub fn cosh(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        let sh = tr::sinh(&self.re, work);
        let ch = tr::cosh(&self.re, work);
        let (sp, cp) = tr::sin_cos(&self.im, work);
        Self {
            re: ch.mul(&cp, prec),
            im: sh.mul(&sp, prec),
        }
    }

    pub fn tanh(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(16);
        self.sinh(work).div(&self.cosh(work), prec)
    }

    /// Principal `asin(z) = -i ln(i z + sqrt(1 - z^2))`.
    pub fn asin(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(32);
        let iz = Self {
            re: self.im.neg(),
            im: self.re.clone(),
        };
        let one = Self::one(work);
        let z2 = self.mul(self, work);
        let root = one.sub(&z2, work).sqrt(work);
        let ln = iz.add(&root, work).ln(work);
        // -i * (u + vi) = v - u i
        Self {
            re: ln.im,
            im: ln.re.neg(),
        }
        .round(prec)
    }

    /// Principal `atan(z) = (i/2) ln((1 - i z) / (1 + i z))`.
    pub fn atan(&self, prec: u32) -> Self {
        let work = prec.max(53).saturating_add(32);
        let iz = Self {
            re: self.im.neg(),
            im: self.re.clone(),
        };
        let one = Self::one(work);
        let num = one.sub(&iz, work);
        let den = one.add(&iz, work);
        let ln = num.div(&den, work).ln(work);
        // (i/2)(u + vi) = -v/2 + u/2 i
        Self {
            re: ln.im.div(&BigFloat::from_i64(2, work), prec).neg(),
            im: ln.re.div(&BigFloat::from_i64(2, work), prec),
        }
    }

    pub fn cmp_parts(&self, rhs: &Self) -> Ordering {
        match self.re.cmp(&rhs.re) {
            Ordering::Equal => self.im.cmp(&rhs.im),
            o => o,
        }
    }
}

/// Convenience: magnitude exponent used by cancellation tracking.
pub fn component_msb(v: &BigFloat) -> Option<i64> {
    match &v.val {
        BigFloatVal::Finite { .. } => v.msb_exp(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complex_identities() {
        let p = 170u32;
        let tol = BigFloat::parse_decimal("1e-46", p).unwrap();
        let close = |a: &BigFloat, b: &BigFloat, label: &str| {
            let d = a.sub(b, p).abs();
            assert!(
                d.cmp(&tol) == Ordering::Less,
                "{}: {}",
                label,
                d.to_decimal_string(10)
            );
        };
        for (re, im) in [
            ("1.3", "2.7"),
            ("-1.3", "2.7"),
            ("-1.3", "-2.7"),
            ("1.3", "-2.7"),
        ] {
            let z = BigComplex::new(
                BigFloat::parse_decimal(re, p).unwrap(),
                BigFloat::parse_decimal(im, p).unwrap(),
            );
            let w = z.sqrt(p);
            let back = w.mul(&w, p);
            close(&back.re, &z.re, "sqrt re");
            close(&back.im, &z.im, "sqrt im");
            assert!(!w.re.is_negative());
            let e = z.exp(p);
            let l = z.ln(p);
            let back2 = l.exp(p);
            close(&back2.re, &z.re, "exp ln re");
            close(&back2.im, &z.im, "exp ln im");
            let _ = e;
            let s = z.sin(p);
            let c = z.cos(p);
            let id = s.mul(&s, p).add(&c.mul(&c, p), p);
            close(&id.re, &BigFloat::one(p), "sin2 re");
            close(&id.im, &BigFloat::zero(p), "sin2 im");
        }
        let z = BigComplex::new(
            BigFloat::parse_decimal("1.3", p).unwrap(),
            BigFloat::parse_decimal("-2.7", p).unwrap(),
        );
        let e = z.exp(p);
        let _ = e;
    }
}
