//! Multi-modular CRT and rational reconstruction.
//!
//! Residues are combined incrementally in the symmetric range `(-M/2, M/2]`.
//! Rational reconstruction uses the continued-fraction (Euclidean) test
//! `2 |n| d < M` with a configurable safety margin, plus a probe path that
//! reconstructs a linear projection of a solution vector first and then reuses
//! the recovered denominator for every coordinate.

use malachite_base::num::arithmetic::traits::{Gcd, UnsignedAbs};
use malachite_base::num::logic::traits::SignificantBits;
use malachite_nz::integer::Integer;
use zym_core::{BigArena, BigVal, Coeff8};

/// `v mod m` in `[0, m)`.
pub fn mod_positive(v: &Integer, m: &Integer) -> Integer {
    let mut r = v % m;
    if r < 0 {
        r += m;
    }
    r
}

/// Returns the representative of `v` modulo `m` in `(-m/2, m/2]`.
pub fn symmetric(v: &Integer, m: &Integer) -> Integer {
    let r = mod_positive(v, m);
    if (&r * Integer::from(2u32)) > *m {
        r - m
    } else {
        r
    }
}

/// Extended Euclidean inverse of `a` modulo `m` (`None` if not invertible).
pub fn inv_mod_integer(a: &Integer, m: &Integer) -> Option<Integer> {
    let mut t = Integer::from(0u32);
    let mut new_t = Integer::from(1u32);
    let mut r = m.clone();
    let mut new_r = mod_positive(a, m);
    while new_r != 0 {
        let q = &r / &new_r;
        let tn = &t - &q * &new_t;
        t = std::mem::replace(&mut new_t, tn);
        let rn = &r - &q * &new_r;
        r = std::mem::replace(&mut new_r, rn);
    }
    if r != 1 {
        None
    } else {
        Some(mod_positive(&t, m))
    }
}

/// Incremental CRT accumulator (`x mod M`).
#[derive(Clone, Debug)]
pub struct CrtAccumulator {
    pub modulus: Integer,
    pub value: Integer,
}

impl Default for CrtAccumulator {
    fn default() -> Self {
        Self::new()
    }
}

impl CrtAccumulator {
    pub fn new() -> Self {
        Self {
            modulus: Integer::from(1u32),
            value: Integer::from(0u32),
        }
    }

    /// Combines the current value with `residue mod prime` (Garner step).
    ///
    /// Returns `false` (and leaves the accumulator untouched) when `prime`
    /// shares a factor with the accumulated modulus.
    pub fn add_checked(&mut self, residue: u64, prime: u64) -> bool {
        let p = Integer::from(prime);
        let r = Integer::from(residue % prime);
        let m_mod = mod_positive(&self.modulus, &p);
        let Some(inv) = inv_mod_integer(&m_mod, &p) else {
            return false;
        };
        let diff = mod_positive(&(&r - &self.value), &p);
        let delta = (&diff * inv) % &p;
        self.value = &self.value + &self.modulus * delta;
        self.modulus = &self.modulus * p;
        true
    }

    /// Combines the current value with `residue mod prime`, ignoring primes
    /// that are not coprime to the accumulated modulus.
    pub fn add(&mut self, residue: u64, prime: u64) {
        let _ = self.add_checked(residue, prime);
    }

    /// Symmetric representative in `(-M/2, M/2]`.
    pub fn symmetric(&self) -> Integer {
        symmetric(&self.value, &self.modulus)
    }

    pub fn to_coeff8(&self, big: &BigArena) -> Coeff8 {
        integer_to_coeff8(self.symmetric(), big)
    }
}

/// Incremental Garner CRT over a residue slice (smallest-first convention).
///
/// Internal/reserved utility alongside [`CrtAccumulator`], kept public for
/// benchmark and experiment harnesses. New code should drive the accumulator
/// directly; this helper is not part of the stable API surface.
pub fn crt_combine(residues: &[u64], primes: &[u64]) -> Integer {
    assert_eq!(
        residues.len(),
        primes.len(),
        "residue/prime length mismatch"
    );
    let mut acc = CrtAccumulator::new();
    for (&r, &p) in residues.iter().zip(primes.iter()) {
        acc.add(r, p);
    }
    acc.symmetric()
}

/// Tree CRT: pairwise combination of residues with balanced depth.
///
/// Internal/reserved utility alongside [`CrtAccumulator`], kept public for
/// balanced-depth experiments. The stable public path is the accumulator.
pub fn crt_tree(residues: &[u64], primes: &[u64]) -> Integer {
    assert_eq!(
        residues.len(),
        primes.len(),
        "residue/prime length mismatch"
    );
    if residues.is_empty() {
        return Integer::from(0u32);
    }
    let mut nodes: Vec<(Integer, Integer)> = residues
        .iter()
        .zip(primes.iter())
        .map(|(&r, &p)| (Integer::from(r % p), Integer::from(p)))
        .collect();
    while nodes.len() > 1 {
        let mut next = Vec::with_capacity(nodes.len().div_ceil(2));
        for pair in nodes.chunks(2) {
            if pair.len() == 1 {
                next.push(pair[0].clone());
                continue;
            }
            let (v0, m0) = &pair[0];
            let (v1, m1) = &pair[1];
            let m0_mod = mod_positive(m0, m1);
            let Some(inv) = inv_mod_integer(&m0_mod, m1) else {
                next.push(pair[0].clone());
                continue;
            };
            let diff = mod_positive(&(v1 - v0), m1);
            let t = (&diff * inv) % m1;
            next.push((v0 + m0 * t, m0 * m1));
        }
        nodes = next;
    }
    let (v, m) = &nodes[0];
    symmetric(v, m)
}

/// Rational reconstruction of `x mod m`.
///
/// Returns `(numerator, denominator)` with `denominator > 0`, `gcd(n,d) = 1`,
/// `n ≡ x d (mod m)`, and `2 |n| d < m` strengthened by `safety_bits`.
pub fn reconstruct_rational(
    x: &Integer,
    m: &Integer,
    safety_bits: u32,
) -> Option<(Integer, Integer)> {
    let m_bits = m.significant_bits() as i64;
    let avail = m_bits - 1 - safety_bits as i64;
    if avail <= 1 {
        return None;
    }
    let bound_bits = (avail / 2) as u64;
    let bound = Integer::from(1u32) << bound_bits;
    let x = mod_positive(x, m);
    if x == 0 {
        return Some((Integer::from(0u32), Integer::from(1u32)));
    }
    let mut r0 = m.clone();
    let mut r1 = x;
    let mut t0 = Integer::from(0u32);
    let mut t1 = Integer::from(1u32);
    while r1 != 0 {
        // The Euclidean table gives `x t_i == r_i (mod m)`; both
        // `(r_i, t_i)` and its negation are valid signed candidates.
        let (n, d) = if t1 > 0 {
            (r1.clone(), t1.clone())
        } else {
            (-r1.clone(), -t1.clone())
        };
        if d > 0 && d <= bound {
            let n_abs = n.clone().unsigned_abs();
            if n_abs <= bound.clone().unsigned_abs() {
                if let Some(cand) = reduce_candidate(n, d, m) {
                    return Some(cand);
                }
            }
        }
        let q = &r0 / &r1;
        let r2 = &r0 - &q * &r1;
        r0 = std::mem::replace(&mut r1, r2);
        let t2 = &t0 - &q * &t1;
        t0 = std::mem::replace(&mut t1, t2);
        if t1.clone().unsigned_abs() > (bound.clone() * Integer::from(2u32)).unsigned_abs() {
            break;
        }
    }
    None
}

fn reduce_candidate(n: Integer, d: Integer, m: &Integer) -> Option<(Integer, Integer)> {
    if d <= 0 {
        return None;
    }
    let g = Integer::from(n.clone().unsigned_abs().gcd(d.clone().unsigned_abs()));
    let n = if g == 0 { n } else { &n / &g };
    let d = if g == 0 { d } else { &d / &g };
    if d <= 0 {
        return None;
    }
    if (&n * Integer::from(2u32) * &d).unsigned_abs() >= m.clone().unsigned_abs() {
        return None;
    }
    Some((n, d))
}

/// Reconstructs a numerator given a known denominator: `n = x d mod m` in the
/// symmetric range.
pub fn reconstruct_with_denominator(x: &Integer, m: &Integer, d: &Integer) -> Integer {
    symmetric(&(x * d), m)
}

/// Reduces an integer modulo a word prime.
pub fn integer_mod_u64(v: &Integer, p: u64) -> u64 {
    let s = v.to_string();
    let neg = s.starts_with('-');
    let mut acc: u64 = 0;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            acc = (((acc as u128) * 10 + (b - b'0') as u128) % (p as u128)) as u64;
        }
    }
    if neg && acc != 0 {
        p - acc
    } else {
        acc
    }
}

pub fn coeff_to_integer(c: Coeff8, big: &BigArena) -> Option<Integer> {
    let v = c.to_bigval(big);
    if v.den != 1 {
        None
    } else {
        Some(v.num)
    }
}

pub fn integer_to_coeff8(v: Integer, big: &BigArena) -> Coeff8 {
    Coeff8::demote(BigVal::from_integer(v), big)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crt_round_trip() {
        let primes = [998_244_353u64, 1_004_535_809, 469_762_049];
        let truth = Integer::from(-123_456_789_012_345_i64);
        let residues: Vec<u64> = primes.iter().map(|&p| integer_mod_u64(&truth, p)).collect();
        assert_eq!(crt_combine(&residues, &primes), truth);
        assert_eq!(crt_tree(&residues, &primes), truth);
    }

    #[test]
    fn rational_reconstruction() {
        let primes = [998_244_353u64, 1_004_535_809, 469_762_049, 167_772_161];
        let m = primes
            .iter()
            .fold(Integer::from(1u32), |acc, &p| acc * Integer::from(p));
        let inv13 = inv_mod_integer(&Integer::from(13u32), &m).unwrap();
        let x = (Integer::from(7u32) * &inv13) % &m;
        let (n, d) = reconstruct_rational(&x, &m, 0).expect("reconstructable");
        assert_eq!((n, d), (Integer::from(7u32), Integer::from(13u32)));

        // Negative numerator (the Euclidean candidates must be sign-flipped).
        let x = (Integer::from(-7i32) * inv13) % &m;
        let (n, d) = reconstruct_rational(&x, &m, 0).expect("negative reconstructable");
        assert_eq!((n, d), (Integer::from(-7i32), Integer::from(13u32)));
    }
}
