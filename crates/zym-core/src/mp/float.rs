//! Canonical arbitrary-precision binary floating point.
//!
//! A finite value is `(-1)^neg * man * 2^exp` with a positive, **odd**
//! mantissa. Canonical normalisation (trailing-zero stripping, `-0 -> 0`) makes
//! structural equality and hashing exact and collision-free.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use malachite_base::num::arithmetic::traits::{FloorSqrt, Parity, Pow};
use malachite_base::num::logic::traits::SignificantBits;
use malachite_nz::integer::Integer;
use malachite_nz::natural::Natural;

use crate::coeff::{BigArena, BigVal, Coeff8};

/// Errors produced by decimal parsing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpError {
    /// The literal is not a valid decimal/scientific number.
    InvalidLiteral,
    /// The literal's exponent is outside the guarded range.
    ExponentOutOfRange,
    /// Division by zero.
    DivisionByZero,
}

impl fmt::Display for MpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLiteral => f.write_str("invalid arbitrary-precision literal"),
            Self::ExponentOutOfRange => f.write_str("decimal exponent out of range"),
            Self::DivisionByZero => f.write_str("division by zero"),
        }
    }
}

impl std::error::Error for MpError {}

/// Canonical value part of a [`BigFloat`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BigFloatVal {
    Zero,
    Finite {
        /// Sign of the value.
        neg: bool,
        /// Normalised positive odd mantissa.
        man: Natural,
        /// Binary exponent: value is `(-1)^neg * man * 2^exp`.
        exp: i64,
    },
    Inf,
    NegInf,
    NaN,
}

/// Arbitrary-precision binary float.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BigFloat {
    pub val: BigFloatVal,
    /// Binary precision in bits (`>= 53`).
    pub prec: u32,
}

/// Guarded decimal exponent range (matches the syntax literal guard).
const MAX_DECIMAL_EXP: i64 = 1_000_000;
const LOG10_2: f64 = std::f64::consts::LOG2_10.recip();
const LOG2_10: f64 = std::f64::consts::LOG2_10;

/// Decimal digits -> binary precision, e.g. `15 -> 53`, `40 -> 136`.
#[inline]
pub fn dps_to_prec(dps: u32) -> u32 {
    (((dps.max(1)) as f64) * LOG2_10).ceil() as u32 + 3
}

/// Binary precision -> decimal significant digits.
///
/// This is the exact inverse of [`dps_to_prec`]: the largest `dps` whose
/// required precision still fits in `prec`. It makes
/// `prec_to_dps(dps_to_prec(d)) == d` and keeps `_dps`/`_prec` metadata
/// consistent across the facades.
#[inline]
pub fn prec_to_dps(prec: u32) -> u32 {
    let prec = prec.max(1);
    let mut dps = (((prec as f64) * LOG10_2).ceil() as u32).max(1);
    while dps > 1 && dps_to_prec(dps) > prec {
        dps -= 1;
    }
    dps
}

#[inline]
fn clamp_prec(prec: u32) -> u32 {
    prec.max(53)
}

fn nat_zero() -> Natural {
    Natural::from(0u32)
}

fn nat_one() -> Natural {
    Natural::from(1u32)
}

fn pow10(n: u64) -> Natural {
    if n == 0 {
        nat_one()
    } else {
        Natural::from(10u32).pow(n)
    }
}

fn pow5(n: u64) -> Natural {
    if n == 0 {
        nat_one()
    } else {
        Natural::from(5u32).pow(n)
    }
}

/// Rounds `man * 2^exp` to at most `prec` significant bits, ties to even.
///
/// `sticky` is the sign of an infinitesimal perturbation of the exact
/// magnitude (`+1` slightly larger, `-1` slightly smaller, `0` exact); it is
/// used only when the discarded part is exactly one half-ULP.
fn normalize(neg: bool, mut man: Natural, mut exp: i64, prec: u32, sticky: i8) -> BigFloatVal {
    if man == nat_zero() {
        return BigFloatVal::Zero;
    }
    let prec = clamp_prec(prec) as u64;
    let bits = man.significant_bits();
    if bits > prec {
        let shift = bits - prec;
        let q = &man >> shift;
        let r = &man - (&q << shift);
        let half = nat_one() << (shift - 1);
        let round_up = match r.cmp(&half) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => match sticky {
                1 => true,
                -1 => false,
                _ => q.odd(),
            },
        };
        man = q;
        if round_up {
            man += nat_one();
            if man.significant_bits() > prec {
                man >>= 1u64;
                exp = exp.saturating_add(1);
            }
        }
        exp = exp.saturating_add(shift as i64);
    }
    let tz = man.trailing_zeros().unwrap_or(0);
    if tz > 0 {
        man >>= tz;
        exp = exp.saturating_add(tz as i64);
    }
    BigFloatVal::Finite { neg, man, exp }
}

/// Rounded quotient `(num / den) * 2^base_exp` at `prec` bits.
fn div_rounded(num: &Natural, den: &Natural, base_exp: i64, prec: u32) -> BigFloatVal {
    if *num == nat_zero() {
        return BigFloatVal::Zero;
    }
    let prec = clamp_prec(prec);
    let bn = num.significant_bits() as i64;
    let bd = den.significant_bits() as i64;
    let shift = (prec as i64 + 4 + bd - bn).max(0) as u64;
    let shifted = num << shift;
    let q = &shifted / den;
    let r = shifted - (&q * den);
    let sticky = if r == nat_zero() { 0 } else { 1 };
    normalize(
        false,
        q,
        base_exp.saturating_sub(shift as i64),
        prec,
        sticky,
    )
}

/// Rounds `n / 2^shift` to an integer, ties to even.
fn round_shift(n: &Natural, shift: u64) -> Natural {
    if shift == 0 {
        return n.clone();
    }
    let q = n >> shift;
    let r = n - (&q << shift);
    let half = nat_one() << (shift - 1);
    if r > half || (r == half && q.odd()) {
        q + nat_one()
    } else {
        q
    }
}

#[inline]
fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl BigFloat {
    /// Deterministic content hash over `(prec, value)`, independent of any
    /// arena index.
    pub fn content_hash(&self) -> u64 {
        let mut h = 0x5A59_4D5F_4246_4C54u64; // "ZYM_BFLT"
        h = mix64(h ^ self.prec as u64);
        match &self.val {
            BigFloatVal::Zero => mix64(h ^ 1),
            BigFloatVal::Inf => mix64(h ^ 2),
            BigFloatVal::NegInf => mix64(h ^ 3),
            BigFloatVal::NaN => mix64(h ^ 4),
            BigFloatVal::Finite { neg, man, exp } => {
                h = mix64(h ^ 5);
                h = mix64(h ^ (*neg as u64));
                h = mix64(h ^ (*exp as u64));
                for limb in man.to_limbs_asc() {
                    h = mix64(h ^ limb);
                }
                mix64(h ^ man.significant_bits())
            }
        }
    }

    pub fn new(val: BigFloatVal, prec: u32) -> Self {
        let prec = clamp_prec(prec);
        let val = match val {
            BigFloatVal::Finite { neg, man, exp } => normalize(neg, man, exp, prec, 0),
            other => other,
        };
        Self { val, prec }
    }

    pub fn zero(prec: u32) -> Self {
        Self {
            val: BigFloatVal::Zero,
            prec: clamp_prec(prec),
        }
    }

    pub fn one(prec: u32) -> Self {
        Self::from_natural(nat_one(), false, 0, prec)
    }

    pub fn nan(prec: u32) -> Self {
        Self {
            val: BigFloatVal::NaN,
            prec: clamp_prec(prec),
        }
    }

    pub fn infinity(prec: u32) -> Self {
        Self {
            val: BigFloatVal::Inf,
            prec: clamp_prec(prec),
        }
    }

    pub fn neg_infinity(prec: u32) -> Self {
        Self {
            val: BigFloatVal::NegInf,
            prec: clamp_prec(prec),
        }
    }

    #[inline]
    pub fn from_natural(man: Natural, neg: bool, exp: i64, prec: u32) -> Self {
        let prec = clamp_prec(prec);
        Self {
            val: normalize(neg, man, exp, prec, 0),
            prec,
        }
    }

    pub fn from_i64(v: i64, prec: u32) -> Self {
        Self::from_integer(&Integer::from(v), prec)
    }

    pub fn from_integer(v: &Integer, prec: u32) -> Self {
        if *v == Integer::from(0u32) {
            return Self::zero(prec);
        }
        let neg = *v < Integer::from(0u32);
        let man = v.unsigned_abs_ref().clone();
        Self::from_natural(man, neg, 0, prec)
    }

    pub fn from_bigval(v: &BigVal, prec: u32) -> Self {
        if v.den == Integer::from(1u32) {
            return Self::from_integer(&v.num, prec);
        }
        let neg = v.num < Integer::from(0u32);
        let num = v.num.unsigned_abs_ref().clone();
        let den = v.den.unsigned_abs_ref().clone();
        let mut val = div_rounded(&num, &den, 0, prec);
        if neg {
            val = match val {
                BigFloatVal::Finite { man, exp, .. } => BigFloatVal::Finite {
                    neg: true,
                    man,
                    exp,
                },
                other => other,
            };
        }
        Self {
            val,
            prec: clamp_prec(prec),
        }
    }

    /// `from_coeff8` materialises the coefficient as an exact rational first,
    /// then rounds once at `prec` bits (no binary64 intermediate).
    pub fn from_coeff8(c: Coeff8, big: &BigArena, prec: u32) -> Self {
        if let Some(v) = c.as_small_int() {
            return Self::from_i64(v, prec);
        }
        if let Some((n, d)) = c.as_small_rat() {
            let neg = n < 0;
            let num = Natural::from(n.unsigned_abs());
            let den = Natural::from(d);
            let mut val = div_rounded(&num, &den, 0, prec);
            if neg {
                val = match val {
                    BigFloatVal::Finite { man, exp, .. } => BigFloatVal::Finite {
                        neg: true,
                        man,
                        exp,
                    },
                    other => other,
                };
            }
            return Self {
                val,
                prec: clamp_prec(prec),
            };
        }
        let v = c.to_bigval(big);
        Self::from_bigval(&v, prec)
    }

    /// Exact conversion from an `f64` (its 53-bit significand is represented
    /// exactly when `prec >= 53`).
    pub fn from_f64(v: f64, prec: u32) -> Self {
        if v.is_nan() {
            return Self::nan(prec);
        }
        if v == f64::INFINITY {
            return Self::infinity(prec);
        }
        if v == f64::NEG_INFINITY {
            return Self::neg_infinity(prec);
        }
        if v == 0.0 {
            return Self::zero(prec);
        }
        let neg = v.is_sign_negative();
        let bits = v.to_bits();
        let exp_field = ((bits >> 52) & 0x7FF) as i64;
        let frac = bits & ((1u64 << 52) - 1);
        let (man, exp) = if exp_field == 0 {
            (Natural::from(frac), -1074i64)
        } else {
            (Natural::from(frac | (1u64 << 52)), exp_field - 1023 - 52)
        };
        Self::from_natural(man, neg, exp, prec)
    }

    /// Correctly-rounded conversion to `f64`. Overflow maps to `±inf` and
    /// underflow to `±0.0` (sign preserved).
    pub fn to_f64(&self) -> f64 {
        match &self.val {
            BigFloatVal::Zero => 0.0,
            BigFloatVal::Inf => f64::INFINITY,
            BigFloatVal::NegInf => f64::NEG_INFINITY,
            BigFloatVal::NaN => f64::NAN,
            BigFloatVal::Finite { neg, man, exp } => {
                let sign = if *neg { -1.0 } else { 1.0 };
                let bits = man.significant_bits() as i64;
                let msb = exp.saturating_add(bits - 1);
                if msb > 1024 {
                    return sign * f64::INFINITY;
                }
                if msb < -1075 {
                    return sign * 0.0;
                }
                if msb >= -1022 {
                    let shift = bits - 53;
                    let mut m = if shift >= 0 {
                        round_shift(man, shift as u64)
                    } else {
                        man << ((-shift) as u64)
                    };
                    let mut e = exp.saturating_add(shift);
                    if m.significant_bits() > 53 {
                        m >>= 1u64;
                        e = e.saturating_add(1);
                    }
                    let unbiased = e + 52;
                    if unbiased > 1023 {
                        return sign * f64::INFINITY;
                    }
                    if unbiased < -1022 {
                        // Rounding carried into the subnormal range.
                        return sign * 0.0;
                    }
                    let mant = u64::try_from(&m).unwrap_or(1u64 << 52);
                    let exp_bits = ((unbiased + 1023) as u64) << 52;
                    let frac = mant - (1u64 << 52);
                    f64::from_bits(exp_bits | frac) * sign
                } else {
                    // Subnormal: value / 2^-1074 = man * 2^(exp + 1074).
                    let t = exp.saturating_add(1074);
                    let m = if t >= 0 {
                        man << (t as u64)
                    } else {
                        round_shift(man, (-t) as u64)
                    };
                    if m == nat_zero() {
                        return sign * 0.0;
                    }
                    if m.significant_bits() > 52 {
                        // Rounded up to the smallest normal.
                        return sign * f64::from_bits(1u64 << 52);
                    }
                    let mant = u64::try_from(&m).unwrap_or(0);
                    f64::from_bits(mant) * sign
                }
            }
        }
    }

    /// Parses an arbitrary-length decimal/scientific literal exactly.
    pub fn parse_decimal(s: &str, prec: u32) -> Result<Self, MpError> {
        let s = s.trim();
        if s.is_empty() {
            return Err(MpError::InvalidLiteral);
        }
        let (neg, rest) = match s.as_bytes()[0] {
            b'+' => (false, &s[1..]),
            b'-' => (true, &s[1..]),
            _ => (false, s),
        };
        let (mantissa, exp10) = match rest.find(['e', 'E']) {
            Some(i) => {
                let exp_text = &rest[i + 1..];
                let exp: i64 = exp_text.parse().map_err(|_| MpError::InvalidLiteral)?;
                if exp.abs() > MAX_DECIMAL_EXP {
                    return Err(MpError::ExponentOutOfRange);
                }
                (&rest[..i], exp)
            }
            None => (rest, 0),
        };
        let (int_part, frac_part) = match mantissa.find('.') {
            Some(i) => (&mantissa[..i], &mantissa[i + 1..]),
            None => (mantissa, ""),
        };
        if int_part.is_empty() && frac_part.is_empty() {
            return Err(MpError::InvalidLiteral);
        }
        if !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(MpError::InvalidLiteral);
        }
        let mut digits = String::with_capacity(int_part.len() + frac_part.len());
        digits.push_str(int_part);
        digits.push_str(frac_part);
        let shift = exp10.saturating_sub(frac_part.len() as i64);
        let trimmed = digits.trim_start_matches('0');
        if trimmed.is_empty() {
            return Ok(Self::zero(prec));
        }
        if shift.abs() > MAX_DECIMAL_EXP {
            return Err(MpError::ExponentOutOfRange);
        }
        // Strip trailing zeros from the digit string while folding them into
        // the exponent (avoids materialising an unnecessary power of ten).
        let mut digit_text = trimmed.to_string();
        let mut shift = shift;
        while digit_text.ends_with('0') {
            digit_text.pop();
            shift += 1;
        }
        let mant = Natural::from_str(&digit_text).map_err(|_| MpError::InvalidLiteral)?;
        if shift >= 0 {
            let man = mant * pow5(shift as u64);
            Ok(Self {
                val: normalize(neg, man, shift, prec, 0),
                prec: clamp_prec(prec),
            })
        } else {
            let k = (-shift) as u64;
            let den = pow5(k);
            let mut val = div_rounded(&mant, &den, -(k as i64), prec);
            if neg {
                val = match val {
                    BigFloatVal::Finite { neg: _, man, exp } => BigFloatVal::Finite {
                        neg: true,
                        man,
                        exp,
                    },
                    other => other,
                };
            }
            Ok(Self {
                val,
                prec: clamp_prec(prec),
            })
        }
    }

    /// Decimal string with `dps` significant digits.
    ///
    /// Scientific notation is used when `exp10 < -4` or `exp10 >= dps`.
    /// Trailing fractional zeros are stripped.
    pub fn to_decimal_string(&self, dps: u32) -> String {
        let dps = dps.max(1);
        match &self.val {
            BigFloatVal::Zero => return "0".to_string(),
            BigFloatVal::Inf => return "inf".to_string(),
            BigFloatVal::NegInf => return "-inf".to_string(),
            BigFloatVal::NaN => return "nan".to_string(),
            BigFloatVal::Finite { neg, man, exp } => {
                let sign = if *neg { "-" } else { "" };
                let (digits, exp10) = decimal_digits(man, *exp, dps);
                let digits = if digits.len() > dps as usize {
                    digits[..dps as usize].to_string()
                } else {
                    digits
                };
                if exp10 < -4 || exp10 >= dps as i64 {
                    let (first, rest) = digits.split_at(1);
                    let rest = rest.trim_end_matches('0');
                    if rest.is_empty() {
                        format!("{sign}{first}e{exp10}")
                    } else {
                        format!("{sign}{first}.{rest}e{exp10}")
                    }
                } else {
                    let mut out = String::new();
                    out.push_str(sign);
                    if exp10 >= 0 {
                        let int_len = exp10 as usize + 1;
                        if int_len >= digits.len() {
                            out.push_str(&digits);
                            out.extend(std::iter::repeat('0').take(int_len - digits.len()));
                        } else {
                            out.push_str(&digits[..int_len]);
                            let frac = digits[int_len..].trim_end_matches('0');
                            if !frac.is_empty() {
                                out.push('.');
                                out.push_str(frac);
                            }
                        }
                    } else {
                        out.push_str("0.");
                        for _ in 0..(-exp10 - 1) {
                            out.push('0');
                        }
                        let frac = digits.trim_end_matches('0');
                        out.push_str(frac);
                    }
                    out
                }
            }
        }
    }

    #[inline]
    pub fn is_zero(&self) -> bool {
        matches!(self.val, BigFloatVal::Zero)
    }

    #[inline]
    pub fn is_finite(&self) -> bool {
        !matches!(
            self.val,
            BigFloatVal::Inf | BigFloatVal::NegInf | BigFloatVal::NaN
        )
    }

    #[inline]
    pub fn is_nan(&self) -> bool {
        matches!(self.val, BigFloatVal::NaN)
    }

    #[inline]
    pub fn is_infinite(&self) -> bool {
        matches!(self.val, BigFloatVal::Inf | BigFloatVal::NegInf)
    }

    #[inline]
    pub fn is_negative(&self) -> bool {
        match &self.val {
            BigFloatVal::Finite { neg, .. } => *neg,
            BigFloatVal::NegInf => true,
            _ => false,
        }
    }

    #[inline]
    pub fn is_positive(&self) -> bool {
        match &self.val {
            BigFloatVal::Finite { neg, .. } => !*neg,
            BigFloatVal::Inf => true,
            _ => false,
        }
    }

    /// Multiplies by an exact power of two by adjusting the exponent.
    pub fn scale_exp2(&self, delta: i64, prec: u32) -> Self {
        match &self.val {
            BigFloatVal::Finite { neg, man, exp } => Self {
                val: normalize(*neg, man.clone(), exp.saturating_add(delta), prec, 0),
                prec: clamp_prec(prec),
            },
            _ => self.round(prec),
        }
    }

    /// Position of the most significant bit (`floor(log2 |x|)`), if finite and
    /// non-zero.
    pub fn msb_exp(&self) -> Option<i64> {
        match &self.val {
            BigFloatVal::Finite { man, exp, .. } => {
                Some(exp.saturating_add(man.significant_bits() as i64 - 1))
            }
            _ => None,
        }
    }

    #[inline]
    pub fn with_prec(&self, prec: u32) -> Self {
        self.round(prec)
    }

    /// Rounds the value to `prec` bits.
    pub fn round(&self, prec: u32) -> Self {
        match &self.val {
            BigFloatVal::Finite { neg, man, exp } => Self {
                val: normalize(*neg, man.clone(), *exp, prec, 0),
                prec: clamp_prec(prec),
            },
            other => Self {
                val: other.clone(),
                prec: clamp_prec(prec),
            },
        }
    }

    pub fn neg(&self) -> Self {
        let val = match &self.val {
            BigFloatVal::Zero => BigFloatVal::Zero,
            BigFloatVal::Finite { neg, man, exp } => BigFloatVal::Finite {
                neg: !*neg,
                man: man.clone(),
                exp: *exp,
            },
            BigFloatVal::Inf => BigFloatVal::NegInf,
            BigFloatVal::NegInf => BigFloatVal::Inf,
            BigFloatVal::NaN => BigFloatVal::NaN,
        };
        Self {
            val,
            prec: self.prec,
        }
    }

    pub fn abs(&self) -> Self {
        match &self.val {
            BigFloatVal::Finite {
                neg: true,
                man,
                exp,
            } => Self {
                val: BigFloatVal::Finite {
                    neg: false,
                    man: man.clone(),
                    exp: *exp,
                },
                prec: self.prec,
            },
            BigFloatVal::NegInf => Self {
                val: BigFloatVal::Inf,
                prec: self.prec,
            },
            _ => self.clone(),
        }
    }

    pub fn add(&self, rhs: &Self, prec: u32) -> Self {
        let prec = clamp_prec(prec);
        let out = match (&self.val, &rhs.val) {
            (BigFloatVal::NaN, _) | (_, BigFloatVal::NaN) => BigFloatVal::NaN,
            (BigFloatVal::Inf, BigFloatVal::NegInf) | (BigFloatVal::NegInf, BigFloatVal::Inf) => {
                BigFloatVal::NaN
            }
            (BigFloatVal::Inf, _) | (_, BigFloatVal::Inf) => BigFloatVal::Inf,
            (BigFloatVal::NegInf, _) | (_, BigFloatVal::NegInf) => BigFloatVal::NegInf,
            (BigFloatVal::Zero, _) => return rhs.round(prec),
            (_, BigFloatVal::Zero) => return self.round(prec),
            (
                BigFloatVal::Finite {
                    neg: na,
                    man: ma,
                    exp: ea,
                },
                BigFloatVal::Finite {
                    neg: nb,
                    man: mb,
                    exp: eb,
                },
            ) => {
                let (big_neg, big_man, big_exp, small_neg, small_man, small_exp) = if ea >= eb {
                    (*na, ma, *ea, *nb, mb, *eb)
                } else {
                    (*nb, mb, *eb, *na, ma, *ea)
                };
                let diff = big_exp.saturating_sub(small_exp);
                let cap = prec as i64 + 64;
                if diff > cap {
                    // The small operand can only affect a tie.
                    let sticky = if big_neg == small_neg { 1 } else { -1 };
                    normalize(big_neg, big_man.clone(), big_exp, prec, sticky)
                } else {
                    let sa = big_man << (diff as u64);
                    if big_neg == small_neg {
                        normalize(big_neg, sa + small_man, small_exp, prec, 0)
                    } else {
                        match sa.cmp(small_man) {
                            Ordering::Equal => BigFloatVal::Zero,
                            Ordering::Greater => {
                                let d = sa - small_man;
                                normalize(big_neg, d, small_exp, prec, 0)
                            }
                            Ordering::Less => {
                                let d = small_man - sa;
                                normalize(small_neg, d, small_exp, prec, 0)
                            }
                        }
                    }
                }
            }
        };
        Self { val: out, prec }
    }

    pub fn sub(&self, rhs: &Self, prec: u32) -> Self {
        self.add(&rhs.neg(), prec)
    }

    pub fn mul(&self, rhs: &Self, prec: u32) -> Self {
        let prec = clamp_prec(prec);
        let out =
            match (&self.val, &rhs.val) {
                (BigFloatVal::NaN, _) | (_, BigFloatVal::NaN) => BigFloatVal::NaN,
                (BigFloatVal::Zero, BigFloatVal::Inf | BigFloatVal::NegInf)
                | (BigFloatVal::Inf | BigFloatVal::NegInf, BigFloatVal::Zero) => BigFloatVal::NaN,
                (BigFloatVal::Zero, _) | (_, BigFloatVal::Zero) => BigFloatVal::Zero,
                (BigFloatVal::Inf, BigFloatVal::Inf)
                | (BigFloatVal::NegInf, BigFloatVal::NegInf) => BigFloatVal::Inf,
                (BigFloatVal::Inf, BigFloatVal::NegInf)
                | (BigFloatVal::NegInf, BigFloatVal::Inf) => BigFloatVal::NegInf,
                (BigFloatVal::Inf, BigFloatVal::Finite { neg, .. })
                | (BigFloatVal::Finite { neg, .. }, BigFloatVal::Inf) => {
                    if *neg {
                        BigFloatVal::NegInf
                    } else {
                        BigFloatVal::Inf
                    }
                }
                (BigFloatVal::NegInf, BigFloatVal::Finite { neg, .. })
                | (BigFloatVal::Finite { neg, .. }, BigFloatVal::NegInf) => {
                    if *neg {
                        BigFloatVal::Inf
                    } else {
                        BigFloatVal::NegInf
                    }
                }
                (
                    BigFloatVal::Finite {
                        neg: na,
                        man: ma,
                        exp: ea,
                    },
                    BigFloatVal::Finite {
                        neg: nb,
                        man: mb,
                        exp: eb,
                    },
                ) => normalize(*na != *nb, ma * mb, ea.saturating_add(*eb), prec, 0),
            };
        Self { val: out, prec }
    }

    pub fn div(&self, rhs: &Self, prec: u32) -> Self {
        let prec = clamp_prec(prec);
        let out = match (&self.val, &rhs.val) {
            (BigFloatVal::NaN, _) | (_, BigFloatVal::NaN) => BigFloatVal::NaN,
            (BigFloatVal::Zero, BigFloatVal::Zero) => BigFloatVal::NaN,
            (BigFloatVal::Inf | BigFloatVal::NegInf, BigFloatVal::Inf | BigFloatVal::NegInf) => {
                BigFloatVal::NaN
            }
            (BigFloatVal::Zero, BigFloatVal::Finite { neg, .. }) => {
                let _ = neg;
                BigFloatVal::Zero
            }
            (BigFloatVal::Zero, BigFloatVal::Inf | BigFloatVal::NegInf) => BigFloatVal::Zero,
            (BigFloatVal::Inf, BigFloatVal::Zero) => BigFloatVal::Inf,
            (BigFloatVal::NegInf, BigFloatVal::Zero) => BigFloatVal::NegInf,
            (BigFloatVal::Finite { neg, .. }, BigFloatVal::Zero) => {
                if *neg {
                    BigFloatVal::NegInf
                } else {
                    BigFloatVal::Inf
                }
            }
            (BigFloatVal::Inf, BigFloatVal::Finite { neg, .. })
            | (BigFloatVal::NegInf, BigFloatVal::Finite { neg, .. }) => {
                let neg_inf = self.is_negative() != *neg;
                if neg_inf {
                    BigFloatVal::NegInf
                } else {
                    BigFloatVal::Inf
                }
            }
            (BigFloatVal::Finite { neg, .. }, BigFloatVal::Inf | BigFloatVal::NegInf) => {
                let _ = neg;
                BigFloatVal::Zero
            }
            (
                BigFloatVal::Finite {
                    neg: na,
                    man: ma,
                    exp: ea,
                },
                BigFloatVal::Finite {
                    neg: nb,
                    man: mb,
                    exp: eb,
                },
            ) => {
                let mut val = div_rounded(ma, mb, ea.saturating_sub(*eb), prec);
                if *na != *nb {
                    val = match val {
                        BigFloatVal::Finite { man, exp, .. } => BigFloatVal::Finite {
                            neg: true,
                            man,
                            exp,
                        },
                        other => other,
                    };
                }
                val
            }
        };
        Self { val: out, prec }
    }

    pub fn recip(&self, prec: u32) -> Self {
        Self::one(prec).div(self, prec)
    }

    pub fn cmp(&self, rhs: &Self) -> Ordering {
        match (&self.val, &rhs.val) {
            (BigFloatVal::NaN, BigFloatVal::NaN) => Ordering::Equal,
            (BigFloatVal::NaN, _) => Ordering::Greater,
            (_, BigFloatVal::NaN) => Ordering::Less,
            (BigFloatVal::NegInf, BigFloatVal::NegInf) => Ordering::Equal,
            (BigFloatVal::NegInf, _) => Ordering::Less,
            (_, BigFloatVal::NegInf) => Ordering::Greater,
            (BigFloatVal::Inf, BigFloatVal::Inf) => Ordering::Equal,
            (BigFloatVal::Inf, _) => Ordering::Greater,
            (_, BigFloatVal::Inf) => Ordering::Less,
            (BigFloatVal::Zero, BigFloatVal::Zero) => Ordering::Equal,
            (BigFloatVal::Zero, BigFloatVal::Finite { neg, .. }) => {
                if *neg {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
            (BigFloatVal::Finite { neg, .. }, BigFloatVal::Zero) => {
                if *neg {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (
                BigFloatVal::Finite {
                    neg: na,
                    man: ma,
                    exp: ea,
                },
                BigFloatVal::Finite {
                    neg: nb,
                    man: mb,
                    exp: eb,
                },
            ) => {
                if na != nb {
                    return if *na {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                }
                let ba = ma.significant_bits() as i64;
                let bb = mb.significant_bits() as i64;
                let sa = ea.saturating_add(ba - 1);
                let sb = eb.saturating_add(bb - 1);
                let mag = if sa != sb {
                    sa.cmp(&sb)
                } else if ea >= eb {
                    (ma << (ea - eb) as u64).cmp(mb)
                } else {
                    ma.cmp(&(mb << (eb - ea) as u64))
                };
                if *na {
                    mag.reverse()
                } else {
                    mag
                }
            }
        }
    }

    pub fn min(&self, rhs: &Self) -> Self {
        if self.cmp(rhs) == Ordering::Less {
            self.clone()
        } else {
            rhs.clone()
        }
    }

    pub fn max(&self, rhs: &Self) -> Self {
        if self.cmp(rhs) == Ordering::Greater {
            self.clone()
        } else {
            rhs.clone()
        }
    }

    /// Least integer `>= self` (floor), rounded to `prec` bits.
    pub fn floor(&self, prec: u32) -> Self {
        match &self.val {
            BigFloatVal::Finite { neg, man, exp } => {
                if *exp >= 0 {
                    return Self::from_natural(man.clone(), *neg, *exp, prec);
                }
                let shift = (-*exp) as u64;
                let q = man >> shift;
                let r = man - (&q << shift);
                let mut value = q;
                if *neg && r != nat_zero() {
                    value += nat_one();
                }
                Self::from_natural(value, *neg, 0, prec)
            }
            other => Self {
                val: other.clone(),
                prec: clamp_prec(prec),
            },
        }
    }

    /// Nearest integer (ties to even), rounded to `prec` bits.
    pub fn round_to_int(&self, prec: u32) -> Self {
        match &self.val {
            BigFloatVal::Finite { neg, man, exp } => {
                if *exp >= 0 {
                    return Self::from_natural(man.clone(), *neg, *exp, prec);
                }
                let shift = (-*exp) as u64;
                Self::from_natural(round_shift(man, shift), *neg, 0, prec)
            }
            other => Self {
                val: other.clone(),
                prec: clamp_prec(prec),
            },
        }
    }

    /// Exact integer value, when the value is an integer.
    pub fn to_integer(&self) -> Option<Integer> {
        match &self.val {
            BigFloatVal::Zero => Some(Integer::from(0u32)),
            BigFloatVal::Finite { neg, man, exp } if *exp >= 0 => {
                let mag = man << (*exp as u64);
                Some(Integer::from_sign_and_abs(!*neg, mag))
            }
            _ => None,
        }
    }

    pub fn to_i64(&self) -> Option<i64> {
        let v = self.to_integer()?;
        i64::try_from(&v).ok()
    }

    pub fn to_i128(&self) -> Option<i128> {
        let v = self.to_integer()?;
        i128::try_from(&v).ok()
    }

    pub fn is_integer(&self) -> bool {
        match &self.val {
            BigFloatVal::Zero => true,
            BigFloatVal::Finite { exp, .. } => *exp >= 0,
            _ => false,
        }
    }

    /// Integer power with binary exponentiation.
    pub fn powi(&self, mut e: i64, prec: u32) -> Self {
        let prec = clamp_prec(prec);
        if e == 0 {
            return Self::one(prec);
        }
        let negative = e < 0;
        let mut base = self.clone();
        let work = prec.saturating_add(16);
        if negative {
            if self.is_zero() {
                return if self.is_negative() {
                    Self::neg_infinity(prec)
                } else {
                    Self::infinity(prec)
                };
            }
            base = Self::one(work).div(self, work);
            e = -e;
        }
        let mut acc = Self::one(work);
        while e > 0 {
            if e & 1 == 1 {
                acc = acc.mul(&base, work);
            }
            e >>= 1;
            if e > 0 {
                base = base.mul(&base, work);
            }
        }
        acc.round(prec)
    }

    /// Correctly-rounded square root of a non-negative finite value.
    pub fn sqrt(&self, prec: u32) -> Self {
        let prec = clamp_prec(prec);
        match &self.val {
            BigFloatVal::NaN => return Self::nan(prec),
            BigFloatVal::Zero => return Self::zero(prec),
            BigFloatVal::Inf => return Self::infinity(prec),
            BigFloatVal::NegInf => return Self::nan(prec),
            BigFloatVal::Finite { neg: true, .. } => return Self::nan(prec),
            BigFloatVal::Finite {
                neg: false,
                man,
                exp,
            } => {
                let mut m = man.clone();
                let mut e = *exp;
                if e & 1 != 0 {
                    m <<= 1u64;
                    e -= 1;
                }
                let bits = m.significant_bits() as i64;
                let target = 2 * (prec as i64 + 2);
                let t = ((target - bits).max(0) + 1) / 2;
                let scaled = m << (2 * t as u64);
                let root = scaled.clone().floor_sqrt();
                let rem = scaled - (&root * &root);
                let sticky = if rem == nat_zero() { 0 } else { 1 };
                Self {
                    val: normalize(false, root, e / 2 - t, prec, sticky),
                    prec,
                }
            }
        }
    }

    /// `hypot(re, im)` without intermediate overflow.
    pub fn hypot(re: &Self, im: &Self, prec: u32) -> Self {
        let prec = clamp_prec(prec);
        if re.is_nan() || im.is_nan() {
            return Self::nan(prec);
        }
        if re.is_infinite() || im.is_infinite() {
            return Self::infinity(prec);
        }
        let ar = re.abs();
        let ai = im.abs();
        let m = ar.max(&ai);
        if m.is_zero() {
            return Self::zero(prec);
        }
        let work = prec.saturating_add(8);
        let r = ar.div(&m, work);
        let i = ai.div(&m, work);
        let s = r.mul(&r, work).add(&i.mul(&i, work), work);
        m.mul(&s.sqrt(work), prec)
    }
}

impl PartialOrd for BigFloat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Decimal significant digits and decimal exponent of `man * 2^exp`.
fn decimal_digits(man: &Natural, exp: i64, dps: u32) -> (String, i64) {
    // Initial estimate: log10(value) ~= (exp + bits - 1/2) * log10(2).
    let bits = man.significant_bits() as f64;
    let mut k = (((exp as f64) + bits - 0.5) * LOG10_2).floor() as i64;
    // Adjust against exact powers of ten; iterations are normally 0 or 1.
    for _ in 0..4 {
        if cmp_pow10(man, exp, k) == Ordering::Less {
            k -= 1;
        } else if cmp_pow10(man, exp, k + 1) != Ordering::Less {
            k += 1;
        } else {
            break;
        }
    }
    let mut digits = rounded_significand(man, exp, k, dps);
    if digits.len() as u32 > dps {
        // Rounding carried into one more digit.
        digits.truncate(dps as usize);
        k += 1;
        digits = rounded_significand(man, exp, k, dps);
    }
    while digits.len() < dps as usize {
        digits.push('0');
    }
    (digits, k)
}

/// Compares `man * 2^exp` with `10^k`.
fn cmp_pow10(man: &Natural, exp: i64, k: i64) -> Ordering {
    if k > MAX_DECIMAL_EXP {
        return Ordering::Less;
    }
    if k < -MAX_DECIMAL_EXP {
        return Ordering::Greater;
    }
    if k >= 0 {
        let p5 = pow5(k as u64);
        let diff = exp - k;
        if diff >= 0 {
            (man << (diff as u64)).cmp(&p5)
        } else {
            man.cmp(&(p5 << ((-diff) as u64)))
        }
    } else {
        let m = (-k) as u64;
        let p5 = pow5(m);
        let diff = exp + m as i64;
        if diff >= 0 {
            ((man * p5) << (diff as u64)).cmp(&nat_one())
        } else {
            (man * p5).cmp(&(nat_one() << ((-diff) as u64)))
        }
    }
}

/// Integer significand of `value / 10^(k - dps + 1)` (round to nearest-even).
fn rounded_significand(man: &Natural, exp: i64, k: i64, dps: u32) -> String {
    let scale = dps as i64 - 1 - k;
    let mut num = man.clone();
    let mut den = nat_one();
    if scale >= 0 {
        num *= pow10(scale as u64);
    } else {
        den *= pow10((-scale) as u64);
    }
    if exp >= 0 {
        num <<= exp as u64;
    } else {
        den <<= (-exp) as u64;
    }
    if den == nat_one() {
        return num.to_string();
    }
    let q = &num / &den;
    let r = num - (&q * &den);
    let twice = r << 1u64;
    let q = if twice > den || (twice == den && q.odd()) {
        q + nat_one()
    } else {
        q
    };
    q.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_conversions() {
        assert_eq!(dps_to_prec(15), 53);
        assert_eq!(dps_to_prec(40), 136);
        assert_eq!(dps_to_prec(50), 170);
        assert!(dps_to_prec(prec_to_dps(136)) >= 136);
    }

    #[test]
    fn canonical_normalization() {
        let a = BigFloat::from_natural(Natural::from(8u32), false, 0, 53);
        let b = BigFloat::from_natural(Natural::from(1u32), false, 3, 53);
        assert_eq!(a, b);
        assert_eq!(a.to_f64(), 8.0);
    }

    #[test]
    fn decimal_roundtrip() {
        let a = BigFloat::parse_decimal("1.380649e-23", 136).unwrap();
        assert_eq!(a.to_decimal_string(7), "1.380649e-23");
        let b = BigFloat::parse_decimal("3.141592653589793238462643383279502884197", 136).unwrap();
        let text = b.to_decimal_string(40);
        let c = BigFloat::parse_decimal(&text, 136).unwrap();
        assert_eq!(b, c);
    }

    #[test]
    fn f64_edges() {
        assert_eq!(
            BigFloat::parse_decimal("1e500", 53).unwrap().to_f64(),
            f64::INFINITY
        );
        assert_eq!(
            BigFloat::parse_decimal("-1e-500", 53).unwrap().to_f64(),
            -0.0
        );
        assert_eq!(BigFloat::from_f64(1.5, 53).to_f64(), 1.5);
    }
}
