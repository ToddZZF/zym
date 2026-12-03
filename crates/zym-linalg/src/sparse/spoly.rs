//! Sparse univariate polynomials in `s` with `Coeff8` (exact integer)
//! coefficients, used as circuit MNA matrix entries.

use malachite_nz::integer::Integer;
use zym_core::{BigArena, Coeff8};

use crate::crt::{integer_mod_u64, integer_to_coeff8};

/// Sparse polynomial in one variable, terms sorted by ascending degree with no
/// zero coefficients.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SPoly {
    pub terms: Vec<(u32, Coeff8)>,
}

impl SPoly {
    pub fn zero() -> Self {
        Self { terms: Vec::new() }
    }

    pub fn constant(v: i64) -> Self {
        if v == 0 {
            Self::zero()
        } else {
            Self {
                terms: vec![(0, Coeff8::from_small_int_const(v))],
            }
        }
    }

    pub fn monomial(deg: u32, coeff: i64) -> Self {
        if coeff == 0 {
            Self::zero()
        } else {
            Self {
                terms: vec![(deg, Coeff8::from_small_int_const(coeff))],
            }
        }
    }

    /// The variable `s`.
    pub fn s() -> Self {
        Self::monomial(1, 1)
    }

    pub fn from_terms(mut terms: Vec<(u32, Coeff8)>, big: &BigArena) -> Self {
        terms.retain(|(_, c)| !c.is_zero(big));
        terms.zym_stable_by_key(|(d, _)| *d);
        let mut out: Vec<(u32, Coeff8)> = Vec::with_capacity(terms.len());
        for (d, c) in terms {
            if let Some(last) = out.last_mut() {
                if last.0 == d {
                    last.1 = last.1.add(c, big);
                    continue;
                }
            }
            out.push((d, c));
        }
        out.retain(|(_, c)| !c.is_zero(big));
        Self { terms: out }
    }

    /// Builds a polynomial from dense integer coefficients (ascending degree).
    pub fn from_integer_coeffs(coeffs: &[Integer], big: &BigArena) -> Self {
        let terms = coeffs
            .iter()
            .enumerate()
            .filter(|(_, v)| **v != 0)
            .map(|(d, v)| (d as u32, integer_to_coeff8(v.clone(), big)))
            .collect();
        Self::from_terms(terms, big)
    }

    pub fn is_zero(&self, big: &BigArena) -> bool {
        self.terms.is_empty() || self.terms.iter().all(|(_, c)| c.is_zero(big))
    }

    pub fn degree(&self) -> Option<u32> {
        self.terms.last().map(|(d, _)| *d)
    }

    pub fn add(&self, rhs: &Self, big: &BigArena) -> Self {
        let mut terms = self.terms.clone();
        terms.extend(rhs.terms.iter().cloned());
        Self::from_terms(terms, big)
    }

    pub fn neg(&self, big: &BigArena) -> Self {
        Self {
            terms: self.terms.iter().map(|&(d, c)| (d, c.neg(big))).collect(),
        }
    }

    pub fn sub(&self, rhs: &Self, big: &BigArena) -> Self {
        self.add(&rhs.neg(big), big)
    }

    pub fn scale(&self, c: Coeff8, big: &BigArena) -> Self {
        Self::from_terms(
            self.terms
                .iter()
                .map(|&(d, v)| (d, v.mul(c, big)))
                .collect(),
            big,
        )
    }

    pub fn mul(&self, rhs: &Self, big: &BigArena) -> Self {
        let mut out: Vec<(u32, Coeff8)> = Vec::with_capacity(self.terms.len() * rhs.terms.len());
        for &(d1, c1) in &self.terms {
            for &(d2, c2) in &rhs.terms {
                out.push((d1 + d2, c1.mul(c2, big)));
            }
        }
        Self::from_terms(out, big)
    }

    /// Evaluates modulo a word prime at `x`.
    pub fn eval_mod(&self, p: u64, x: u64, big: &BigArena) -> Option<u64> {
        let m = zym_core::Nmod::new(p);
        if self.terms.is_empty() {
            return Some(0);
        }
        let mut acc = 0u64;
        let max_deg = self.degree()?;
        let mut idx = self.terms.len();
        for deg in (0..=max_deg).rev() {
            acc = m.mul(acc, x);
            while idx > 0 && self.terms[idx - 1].0 == deg {
                idx -= 1;
                acc = m.add(acc, coeff_mod(self.terms[idx].1, p, big)?);
            }
        }
        Some(acc)
    }

    /// Dense ascending-degree coefficient vector reduced modulo `p`.
    ///
    /// Returns `None` for rational coefficients whose denominator vanishes
    /// modulo `p`. Computing this once per `(prime, matrix entry)` replaces a
    /// per-evaluation `Nmod::new` + string reduction with a plain Horner loop.
    pub fn to_dense_mod(&self, p: u64, big: &BigArena) -> Option<Vec<u64>> {
        let deg = self.degree().map(|d| d as usize + 1).unwrap_or(0);
        let mut out = vec![0u64; deg];
        for &(d, c) in &self.terms {
            out[d as usize] = coeff_mod(c, p, big)?;
        }
        Some(out)
    }

    pub fn to_dense(&self) -> Vec<Coeff8> {
        let n = self.degree().map(|d| d as usize + 1).unwrap_or(0);
        let mut out = vec![Coeff8::ZERO; n];
        for &(d, c) in &self.terms {
            out[d as usize] = c;
        }
        out
    }

    /// Content equality (big coefficients may be distinct arena references
    /// for the same value).
    pub fn equals(&self, rhs: &Self, big: &BigArena) -> bool {
        let a: Vec<_> = self.terms.iter().filter(|(_, c)| !c.is_zero(big)).collect();
        let b: Vec<_> = rhs.terms.iter().filter(|(_, c)| !c.is_zero(big)).collect();
        a.len() == b.len()
            && a.iter()
                .zip(b.iter())
                .all(|((d1, c1), (d2, c2))| d1 == d2 && c1.content_eq(*c2, big))
    }

    /// Leading (highest-degree) coefficient as an exact integer.
    pub fn leading_integer(&self, big: &BigArena) -> Option<Integer> {
        let (_, c) = self.terms.last()?;
        let v = c.to_bigval(big);
        if v.den != 1 {
            None
        } else {
            Some(v.num)
        }
    }

    /// Exact Taylor shift `P(s + alpha)`.
    ///
    /// Coefficients are lifted to arbitrary-precision integers and the shift is
    /// evaluated with Horner's rule over the symbolic `(t + alpha)` linear
    /// factor, so the cost is `O(deg^2)` big-integer operations with no
    /// binomial table. Returns `None` for non-integer coefficients or an
    /// unreasonably large degree; callers treat that as "shift not available"
    /// and fall back to a clean error instead of guessing.
    pub fn taylor_shift(&self, alpha: i64, big: &BigArena) -> Option<Self> {
        if self.terms.is_empty() || alpha == 0 {
            return Some(self.clone());
        }
        let degree = self.degree()? as usize;
        if degree > 4096 {
            return None;
        }
        let mut dense: Vec<Integer> = vec![Integer::from(0u32); degree + 1];
        for &(d, c) in &self.terms {
            let v = c.to_bigval(big);
            if v.den != 1 {
                return None;
            }
            dense[d as usize] = v.num;
        }
        let a = Integer::from(alpha);
        let mut res: Vec<Integer> = vec![Integer::from(0u32)];
        for coeff in dense.iter().rev() {
            // res = res * (t + alpha)
            let mut next: Vec<Integer> = vec![Integer::from(0u32); res.len() + 1];
            for (k, value) in res.iter().enumerate() {
                next[k] += value * &a;
                next[k + 1] += value;
            }
            next[0] += coeff;
            while next.len() > 1 && next.last() == Some(&Integer::from(0u32)) {
                next.pop();
            }
            res = next;
        }
        let terms = res
            .into_iter()
            .enumerate()
            .filter(|(_, v)| *v != 0)
            .map(|(d, v)| (d as u32, integer_to_coeff8(v, big)))
            .collect();
        Some(Self::from_terms(terms, big))
    }
}

fn coeff_mod(c: Coeff8, p: u64, big: &BigArena) -> Option<u64> {
    if let Some(v) = c.as_small_int() {
        return Some(v.rem_euclid(p as i64) as u64);
    }
    if c.is_small_rat() {
        return None;
    }
    let v = c.to_bigval(big);
    if v.den != 1 {
        return None;
    }
    Some(integer_mod_u64(&v.num, p))
}

use zym_core::sort::ZymSort;
