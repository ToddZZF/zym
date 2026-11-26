//! Exact numeric literals: decimal / scientific notation to canonical
//! `Coeff8`, and exact integer powers of rationals. Nothing here ever touches
//! `f64`.

use std::str::FromStr;

use malachite_base::num::arithmetic::traits::Pow;
use malachite_nz::integer::Integer;
use zym_core::{Arena, BigVal, Coeff8, RegionKind};

/// Guard against pathological literal sizes (`1e-1000000`).
const MAX_DECIMAL_SHIFT: i32 = 100_000;

/// Guard against pathological exact powers (`2^(10^9)`).
pub(crate) const MAX_POW_EXPONENT: u64 = 4096;

/// Value of a decimal literal is `digits * 10^shift`, where `digits` is the
/// concatenation of its integer and fractional digits.
pub(crate) struct DecimalLiteral {
    /// `explicit_exponent - fractional_digit_count`.
    pub shift: i32,
}

/// Validates `[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?` and returns its shift.
pub(crate) fn split_decimal(text: &str) -> Option<DecimalLiteral> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let mut frac_len: i32 = 0;
    if i < bytes.len() && bytes[i] == b'.' {
        let mut j = i + 1;
        let frac_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j == frac_start {
            return None;
        }
        frac_len = (j - frac_start) as i32;
        i = j;
    }
    let mut exp10: i32 = 0;
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        let mut negative = false;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            negative = bytes[j] == b'-';
            j += 1;
        }
        let exp_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j == exp_start {
            return None;
        }
        let mut value: i64 = 0;
        for &b in &bytes[exp_start..j] {
            value = value.saturating_mul(10).saturating_add((b - b'0') as i64);
            if value > MAX_DECIMAL_SHIFT as i64 {
                value = MAX_DECIMAL_SHIFT as i64;
            }
        }
        exp10 = if negative {
            -(value as i32)
        } else {
            value as i32
        };
        i = j;
    }
    if i != bytes.len() {
        return None;
    }
    Some(DecimalLiteral {
        shift: exp10 - frac_len,
    })
}

/// Concatenates the integer and fractional digit runs of a literal, dropping
/// the decimal point and exponent suffix.
pub(crate) fn combined_digits(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '0'..='9' => out.push(ch),
            '.' => {}
            _ => break,
        }
    }
    out
}

/// Parses a decimal literal into its exact canonical rational value.
pub(crate) fn decimal_coeff(arena: &Arena, text: &str) -> Option<Coeff8> {
    let lit = split_decimal(text)?;
    if lit.shift.abs() > MAX_DECIMAL_SHIFT {
        return None;
    }
    let big = arena.big_for(RegionKind::Base);
    let digits = combined_digits(text);
    if digits.is_empty() {
        return None;
    }
    if digits.len() <= 18 && lit.shift.abs() <= 18 {
        // Fast path: everything fits comfortably in i128.
        let mut value: i128 = 0;
        for b in digits.bytes() {
            value = value * 10 + (b - b'0') as i128;
        }
        if lit.shift >= 0 {
            let scale = 10i128.checked_pow(lit.shift as u32)?;
            return Some(Coeff8::from_i128(value.checked_mul(scale)?, big));
        }
        let scale = 10i128.checked_pow((-lit.shift) as u32)?;
        return Coeff8::from_rat_i128(value, scale, big);
    }
    let mut digit_text = digits;
    let mut shift = lit.shift;
    while shift < 0 && digit_text.ends_with('0') {
        digit_text.pop();
        shift += 1;
    }
    if digit_text.is_empty() {
        return Some(Coeff8::ZERO);
    }
    if shift >= 0 {
        let mut scaled = digit_text;
        scaled.extend(std::iter::repeat('0').take(shift as usize));
        let num = Integer::from_str(&scaled).ok()?;
        return Some(Coeff8::demote(
            BigVal::from_parts(num, Integer::from(1u32))?,
            big,
        ));
    }
    let num = Integer::from_str(&digit_text).ok()?;
    let den = Integer::from(10u32).pow((-shift) as u64);
    let value = BigVal::from_parts(num, den)?;
    Some(Coeff8::demote(value, big))
}

/// Exact `base^exp` for an integer exponent; `None` when the exponent is out
/// of the guarded range (the caller then keeps a symbolic `Pow` node).
pub(crate) fn exact_pow(arena: &Arena, base: Coeff8, exp: i64) -> Option<Coeff8> {
    if exp == 0 {
        return Some(Coeff8::ONE);
    }
    if exp.unsigned_abs() > MAX_POW_EXPONENT {
        return None;
    }
    let big = arena.big_for(RegionKind::Base);
    let value = base.to_bigval(big);
    let k = exp.unsigned_abs();
    let num = value.num.pow(k);
    let den = value.den.pow(k);
    let powered = if exp > 0 {
        BigVal::from_parts(num, den)
    } else {
        BigVal::from_parts(den, num)
    }?;
    Some(Coeff8::demote(powered, big))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_plain_and_scientific_literals() {
        assert_eq!(split_decimal("0.25").unwrap().shift, -2);
        assert_eq!(combined_digits("0.25"), "025");
        assert_eq!(split_decimal("1.5e-3").unwrap().shift, -4);
        assert_eq!(combined_digits("1.5e-3"), "15");
        assert_eq!(split_decimal("2e4").unwrap().shift, 4);
        assert_eq!(combined_digits("2e4"), "2");
        assert!(split_decimal("abc").is_none());
        assert!(split_decimal("1.2.3").is_none());
        assert!(split_decimal("1.").is_none());
        assert!(split_decimal("1e").is_none());
    }

    #[test]
    fn exact_pow_rejects_absurd_exponents() {
        let arena = Arena::new(1);
        let two = Coeff8::from_small_int(2).unwrap();
        assert!(exact_pow(&arena, two, 3).is_some());
        assert!(exact_pow(&arena, two, (MAX_POW_EXPONENT + 1) as i64).is_none());
    }
}
