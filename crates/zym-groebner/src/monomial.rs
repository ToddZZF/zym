//! Monomial orderings and exact monomial arithmetic.
//!
//! Exponents are dense little-endian vectors: `e[i]` is the exponent of
//! variable `x_i`. A monomial order compares exponent vectors directly (never
//! packed words), so arbitrary degrees are representable.

use std::cmp::Ordering;

/// A monomial order on `n` variables.
///
/// `Block { first_k }` is a product/elimination order: variables `0..first_k`
/// form the first block (compared with graded reverse lexicographic order) and
/// the remaining variables form the second block. Everything in the first
/// block is greater than everything in the second, so a leading monomial in
/// the second block means the polynomial contains no eliminated variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MonomialOrder {
    /// Lexicographic: `x_0 > x_1 > ...`.
    Lex,
    /// Graded lexicographic: total degree first, then lexicographic.
    GrLex,
    /// Graded reverse lexicographic: total degree first, then reverse
    /// lexicographic (the default order of this crate).
    GRevLex,
    /// Product order: `GRevLex` on the first `first_k` variables, then
    /// `GRevLex` on the rest.
    Block { first_k: usize },
}

impl Default for MonomialOrder {
    fn default() -> Self {
        Self::GRevLex
    }
}

#[inline]
pub fn total_degree(exp: &[u32]) -> u64 {
    exp.iter().map(|&e| e as u64).sum()
}

#[inline]
fn cmp_lex(a: &[u32], b: &[u32]) -> Ordering {
    debug_assert_eq!(a.len(), b.len());
    for i in 0..a.len() {
        match a[i].cmp(&b[i]) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    Ordering::Equal
}

#[inline]
fn cmp_grevlex(a: &[u32], b: &[u32]) -> Ordering {
    debug_assert_eq!(a.len(), b.len());
    match total_degree(a).cmp(&total_degree(b)) {
        Ordering::Equal => {}
        other => return other,
    }
    // Equal degree: the monomial whose *last* differing exponent is smaller
    // is larger.
    for i in (0..a.len()).rev() {
        match a[i].cmp(&b[i]) {
            Ordering::Equal => {}
            Ordering::Greater => return Ordering::Less,
            Ordering::Less => return Ordering::Greater,
        }
    }
    Ordering::Equal
}

#[inline]
fn cmp_grlex(a: &[u32], b: &[u32]) -> Ordering {
    match total_degree(a).cmp(&total_degree(b)) {
        Ordering::Equal => cmp_lex(a, b),
        other => other,
    }
}

impl MonomialOrder {
    /// Compares two exponent vectors; `Greater` means `a` is the larger
    /// monomial under this order.
    pub fn cmp(&self, a: &[u32], b: &[u32]) -> Ordering {
        match *self {
            MonomialOrder::Lex => cmp_lex(a, b),
            MonomialOrder::GrLex => cmp_grlex(a, b),
            MonomialOrder::GRevLex => cmp_grevlex(a, b),
            MonomialOrder::Block { first_k } => {
                let k = first_k.min(a.len());
                let a0 = &a[..k];
                let b0 = &b[..k];
                match cmp_grevlex(a0, b0) {
                    Ordering::Equal => cmp_grevlex(&a[k..], &b[k..]),
                    other => other,
                }
            }
        }
    }

    /// Degree of the monomial as measured by the first block of a product
    /// order (the whole vector for the other orders).
    pub fn block_degree(&self, exp: &[u32]) -> u64 {
        match *self {
            MonomialOrder::Block { first_k } => total_degree(&exp[..first_k.min(exp.len())]),
            _ => total_degree(exp),
        }
    }
}

/// Whether `a` divides `b` monomial-wise.
#[inline]
pub fn divides(a: &[u32], b: &[u32]) -> bool {
    debug_assert_eq!(a.len(), b.len());
    a.iter().zip(b.iter()).all(|(&x, &y)| x <= y)
}

/// Least common multiple of two monomials.
pub fn lcm(a: &[u32], b: &[u32]) -> Vec<u32> {
    debug_assert_eq!(a.len(), b.len());
    a.iter().zip(b.iter()).map(|(&x, &y)| x.max(y)).collect()
}

/// Quotient `a / b`; the caller must have checked [`divides`].
pub fn quotient(a: &[u32], b: &[u32]) -> Vec<u32> {
    debug_assert_eq!(a.len(), b.len());
    a.iter().zip(b.iter()).map(|(&x, &y)| x - y).collect()
}

/// Product of two monomials.
pub fn mul(a: &[u32], b: &[u32]) -> Vec<u32> {
    debug_assert_eq!(a.len(), b.len());
    a.iter().zip(b.iter()).map(|(&x, &y)| x + y).collect()
}

/// Whether two monomials share no variable.
pub fn coprime(a: &[u32], b: &[u32]) -> bool {
    debug_assert_eq!(a.len(), b.len());
    a.iter().zip(b.iter()).all(|(&x, &y)| x == 0 || y == 0)
}

/// The `i`-th unit vector in `n` variables.
pub fn unit(n: usize, i: usize) -> Vec<u32> {
    let mut v = vec![0u32; n];
    v[i] = 1;
    v
}

/// The constant monomial `1`.
pub fn one(n: usize) -> Vec<u32> {
    vec![0u32; n]
}

/// Whether the monomial is a pure power of one variable (`x_i^d`, `d > 0`).
pub fn pure_power(exp: &[u32]) -> Option<(usize, u32)> {
    let mut found = None;
    for (i, &e) in exp.iter().enumerate() {
        if e != 0 {
            if found.is_some() {
                return None;
            }
            found = Some((i, e));
        }
    }
    found
}
