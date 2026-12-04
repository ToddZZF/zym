//! Sparse multivariate polynomials over an exact field.
//!
//! The representation is deliberately order-aware: every polynomial stores its
//! [`MonomialOrder`] and keeps terms sorted in *descending* monomial order, so
//! the leading term is always `terms[0]`. Coefficients over `Q` are primitive
//! integer values (`gcd = 1`, positive leading coefficient) during Buchberger
//! and F4 reductions; denominators only reappear when the caller asks for the
//! monic output basis.

use std::cmp::Ordering;
use std::fmt::Debug;

use malachite_base::num::arithmetic::traits::{Gcd, UnsignedAbs};
use malachite_nz::integer::Integer;
use zym_core::BigVal;

use crate::monomial::{self, MonomialOrder};

/// One sparse term: a monomial plus a non-zero coefficient.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term<E> {
    pub exp: Vec<u32>,
    pub coeff: E,
}

/// Exact coefficient field used by the Gröbner engines.
pub trait Field: Clone + Debug + PartialEq {
    type Elem: Clone + Debug + PartialEq;

    fn zero(&self) -> Self::Elem;
    fn one(&self) -> Self::Elem;
    fn from_i64(&self, v: i64) -> Self::Elem;
    fn add(&self, a: &Self::Elem, b: &Self::Elem) -> Self::Elem;
    fn sub(&self, a: &Self::Elem, b: &Self::Elem) -> Self::Elem;
    fn mul(&self, a: &Self::Elem, b: &Self::Elem) -> Self::Elem;
    fn div(&self, a: &Self::Elem, b: &Self::Elem) -> Self::Elem;
    fn neg(&self, a: &Self::Elem) -> Self::Elem;
    fn is_zero(&self, a: &Self::Elem) -> bool;
    fn is_one(&self, a: &Self::Elem) -> bool;
    /// Removes the common rational content (and fixes the sign) of a non-zero
    /// term list. The default is the identity, which is correct for `F_p`.
    fn normalize_content(&self, _terms: &mut [Term<Self::Elem>]) {}

    /// Rescales a coordinate vector by a common non-zero factor and returns
    /// that factor (so callers can keep companion combination vectors in
    /// sync). The default leaves the vector unchanged.
    fn scale_vector(&self, _v: &mut [Self::Elem]) -> Self::Elem {
        self.one()
    }
}

/// Prime field `F_p`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FpField {
    pub p: u64,
}

impl FpField {
    pub fn new(p: u64) -> Self {
        assert!(p > 1, "modulus must be greater than one");
        assert!(
            zym_core::primes::is_prime_u64(p),
            "Gröbner bases over F_p require a prime modulus"
        );
        Self { p }
    }

    #[inline]
    fn reduce(&self, v: u128) -> u64 {
        (v % self.p as u128) as u64
    }

    #[inline]
    pub fn inv(&self, a: u64) -> u64 {
        debug_assert!(a % self.p != 0);
        zym_core::primes::pow_mod_u64(a % self.p, self.p - 2, self.p)
    }
}

impl Field for FpField {
    type Elem = u64;

    fn zero(&self) -> u64 {
        0
    }
    fn one(&self) -> u64 {
        1
    }
    fn from_i64(&self, v: i64) -> u64 {
        let p = self.p as i128;
        let mut r = (v as i128) % p;
        if r < 0 {
            r += p;
        }
        r as u64
    }
    fn add(&self, a: &u64, b: &u64) -> u64 {
        self.reduce(*a as u128 + *b as u128)
    }
    fn sub(&self, a: &u64, b: &u64) -> u64 {
        let p = self.p as u128;
        let av = (*a % self.p) as u128;
        let bv = (*b % self.p) as u128;
        ((av + p - bv) % p) as u64
    }
    fn mul(&self, a: &u64, b: &u64) -> u64 {
        self.reduce(*a as u128 * *b as u128)
    }
    fn div(&self, a: &u64, b: &u64) -> u64 {
        let b = *b % self.p;
        assert!(b != 0, "division by zero in F_p");
        self.reduce(*a as u128 * self.inv(b) as u128)
    }
    fn neg(&self, a: &u64) -> u64 {
        if *a % self.p == 0 {
            0
        } else {
            self.p - (*a % self.p)
        }
    }
    fn is_zero(&self, a: &u64) -> bool {
        *a % self.p == 0
    }
    fn is_one(&self, a: &u64) -> bool {
        *a % self.p == 1
    }
}

/// The rational field `Q`, with `BigVal` canonical rational coefficients.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QField;

fn int_gcd(a: &Integer, b: &Integer) -> Integer {
    Integer::from(a.clone().unsigned_abs().gcd(b.clone().unsigned_abs()))
}

impl Field for QField {
    type Elem = BigVal;

    fn zero(&self) -> BigVal {
        BigVal::zero()
    }
    fn one(&self) -> BigVal {
        BigVal::one()
    }
    fn from_i64(&self, v: i64) -> BigVal {
        BigVal::from_i64(v)
    }
    fn add(&self, a: &BigVal, b: &BigVal) -> BigVal {
        a.add_borrowed(b)
    }
    fn sub(&self, a: &BigVal, b: &BigVal) -> BigVal {
        a.sub_borrowed(b)
    }
    fn mul(&self, a: &BigVal, b: &BigVal) -> BigVal {
        a.mul_borrowed(b)
    }
    fn div(&self, a: &BigVal, b: &BigVal) -> BigVal {
        assert!(!b.is_zero(), "division by zero in Q");
        a.div(b).expect("non-zero divisor")
    }
    fn neg(&self, a: &BigVal) -> BigVal {
        a.neg()
    }
    fn is_zero(&self, a: &BigVal) -> bool {
        a.is_zero()
    }
    fn is_one(&self, a: &BigVal) -> bool {
        a.is_one()
    }

    fn normalize_content(&self, terms: &mut [Term<BigVal>]) {
        if terms.is_empty() {
            return;
        }
        // Scale by the lcm of the denominators, then divide the integer
        // content. `BigVal` already keeps every individual coefficient
        // canonical, so this is the only place denominators are cleared.
        let one = Integer::from(1u32);
        let mut l = one.clone();
        for t in terms.iter() {
            let d = &t.coeff.den;
            if *d == one {
                continue;
            }
            let g = int_gcd(&l, d);
            l = (&l / &g) * d;
        }
        let mut g = Integer::from(0u32);
        for t in terms.iter_mut() {
            let scale = &l / &t.coeff.den;
            let num = &t.coeff.num * scale;
            g = int_gcd(&g, &num);
            t.coeff = BigVal::from_integer(num);
        }
        if g > one {
            for t in terms.iter_mut() {
                t.coeff.num = &t.coeff.num / &g;
            }
        }
        if terms[0].coeff.is_negative() {
            for t in terms.iter_mut() {
                t.coeff = t.coeff.neg();
            }
        }
    }
}

/// Sparse multivariate polynomial with sorted, non-zero terms.
#[derive(Clone, Debug)]
pub struct Poly<F: Field> {
    pub nvars: usize,
    pub order: MonomialOrder,
    pub field: F,
    pub terms: Vec<Term<F::Elem>>,
}

impl<F: Field> PartialEq for Poly<F> {
    fn eq(&self, other: &Self) -> bool {
        self.nvars == other.nvars
            && self.order == other.order
            && self.field == other.field
            && self.terms == other.terms
    }
}

impl<F: Field> Eq for Poly<F> {}

impl<F: Field> Poly<F> {
    pub fn new(nvars: usize, order: MonomialOrder, field: F) -> Self {
        Self {
            nvars,
            order,
            field,
            terms: Vec::new(),
        }
    }

    pub fn zero(nvars: usize, order: MonomialOrder, field: F) -> Self {
        Self::new(nvars, order, field)
    }

    pub fn one(nvars: usize, order: MonomialOrder, field: F) -> Self {
        let mut p = Self::new(nvars, order, field);
        p.terms.push(Term {
            exp: monomial::one(nvars),
            coeff: p.field.one(),
        });
        p
    }

    pub fn constant(nvars: usize, order: MonomialOrder, field: F, c: F::Elem) -> Self {
        if field.is_zero(&c) {
            return Self::new(nvars, order, field);
        }
        let mut p = Self::new(nvars, order, field);
        p.terms.push(Term {
            exp: monomial::one(nvars),
            coeff: c,
        });
        p
    }

    pub fn var(nvars: usize, order: MonomialOrder, field: F, i: usize) -> Self {
        assert!(i < nvars, "variable index out of range");
        let mut p = Self::new(nvars, order, field);
        p.terms.push(Term {
            exp: monomial::unit(nvars, i),
            coeff: p.field.one(),
        });
        p
    }

    /// Builds a polynomial from `(exponent vector, coefficient)` terms.
    pub fn from_terms(
        nvars: usize,
        order: MonomialOrder,
        field: F,
        mut terms: Vec<(Vec<u32>, F::Elem)>,
    ) -> Self {
        let mut p = Self::new(nvars, order, field);
        p.terms = terms
            .drain(..)
            .map(|(exp, coeff)| {
                assert_eq!(exp.len(), nvars, "term exponent length mismatch");
                Term { exp, coeff }
            })
            .collect();
        p.sort_combine();
        p
    }

    pub fn from_i64_terms(
        nvars: usize,
        order: MonomialOrder,
        field: F,
        terms: &[(&[u32], i64)],
    ) -> Self {
        let field_c = field.clone();
        Self::from_terms(
            nvars,
            order,
            field,
            terms
                .iter()
                .map(|&(exp, c)| (exp.to_vec(), field_c.from_i64(c)))
                .collect(),
        )
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn len(&self) -> usize {
        self.terms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn leading_term(&self) -> Option<&Term<F::Elem>> {
        self.terms.first()
    }

    pub fn leading_monomial(&self) -> Option<&[u32]> {
        self.terms.first().map(|t| t.exp.as_slice())
    }

    pub fn leading_coeff(&self) -> Option<&F::Elem> {
        self.terms.first().map(|t| &t.coeff)
    }

    pub fn is_monic(&self) -> bool {
        match self.terms.first() {
            Some(t) => self.field.is_one(&t.coeff),
            None => false,
        }
    }

    fn sort_combine(&mut self) {
        self.sort_combine_impl(true);
    }

    /// Sorts and combines terms. `normalize` is disabled inside the division
    /// loop: rescaling the working polynomial after some leading terms have
    /// already been moved to the remainder would rescale those terms twice and
    /// silently change the remainder.
    fn sort_combine_impl(&mut self, normalize: bool) {
        if self.terms.is_empty() {
            return;
        }
        for t in self.terms.iter() {
            debug_assert_eq!(t.exp.len(), self.nvars);
        }
        self.terms
            .zym_stable_by(|a, b| self.order.cmp(&a.exp, &b.exp).reverse());
        let mut out: Vec<Term<F::Elem>> = Vec::with_capacity(self.terms.len());
        for t in self.terms.drain(..) {
            if let Some(last) = out.last_mut() {
                if last.exp == t.exp {
                    last.coeff = self.field.add(&last.coeff, &t.coeff);
                    continue;
                }
            }
            out.push(t);
        }
        out.retain(|t| !self.field.is_zero(&t.coeff));
        self.terms = out;
        if normalize {
            self.field.normalize_content(&mut self.terms);
        }
    }

    pub fn normalize(&mut self) {
        self.sort_combine();
    }

    /// Scales the polynomial to make its leading coefficient one (monic).
    pub fn make_monic(&mut self) {
        if let Some(lc) = self.leading_coeff().cloned() {
            if !self.field.is_one(&lc) {
                let inv = self.field.div(&self.field.one(), &lc);
                for t in self.terms.iter_mut() {
                    t.coeff = self.field.mul(&t.coeff, &inv);
                }
            }
        }
    }

    /// Removes the rational content, keeping the leading coefficient positive
    /// (the internal canonical form for `Q`).
    pub fn normalize_content(&mut self) {
        self.field.normalize_content(&mut self.terms);
    }

    pub fn neg(&self) -> Self {
        let mut p = self.clone();
        for t in p.terms.iter_mut() {
            t.coeff = p.field.neg(&t.coeff);
        }
        p
    }

    pub fn add(&self, other: &Self) -> Self {
        let mut p = self.add_raw(other);
        p.field.normalize_content(&mut p.terms);
        p
    }

    fn add_raw(&self, other: &Self) -> Self {
        self.assert_compatible(other);
        let mut terms = Vec::with_capacity(self.terms.len() + other.terms.len());
        terms.extend(self.terms.iter().cloned());
        terms.extend(other.terms.iter().cloned());
        let mut p = Self::new(self.nvars, self.order, self.field.clone());
        p.terms = terms;
        p.sort_combine_impl(false);
        p
    }

    pub fn sub(&self, other: &Self) -> Self {
        let mut p = self.add_raw(&other.neg());
        p.field.normalize_content(&mut p.terms);
        p
    }

    fn sub_raw(&self, other: &Self) -> Self {
        self.add_raw(&other.neg())
    }

    pub fn scale(&self, c: &F::Elem) -> Self {
        if self.field.is_zero(c) {
            return Self::new(self.nvars, self.order, self.field.clone());
        }
        let mut p = self.clone();
        for t in p.terms.iter_mut() {
            t.coeff = p.field.mul(&t.coeff, c);
        }
        p.normalize_content();
        p
    }

    pub fn mul(&self, other: &Self) -> Self {
        self.assert_compatible(other);
        if self.is_zero() || other.is_zero() {
            return Self::new(self.nvars, self.order, self.field.clone());
        }
        let mut terms = Vec::with_capacity(self.terms.len() * other.terms.len());
        for a in self.terms.iter() {
            for b in other.terms.iter() {
                terms.push(Term {
                    exp: monomial::mul(&a.exp, &b.exp),
                    coeff: self.field.mul(&a.coeff, &b.coeff),
                });
            }
        }
        let mut p = Self::new(self.nvars, self.order, self.field.clone());
        p.terms = terms;
        p.sort_combine();
        p
    }

    pub fn mul_monomial(&self, exp: &[u32], c: &F::Elem) -> Self {
        if self.field.is_zero(c) {
            return Self::new(self.nvars, self.order, self.field.clone());
        }
        let mut p = self.clone();
        for t in p.terms.iter_mut() {
            t.exp = monomial::mul(&t.exp, exp);
            t.coeff = p.field.mul(&t.coeff, c);
        }
        // Monomial multiplication preserves the order, so the term list stays
        // sorted and no content change can occur.
        p
    }

    fn assert_compatible(&self, other: &Self) {
        assert_eq!(self.nvars, other.nvars, "variable count mismatch");
        assert_eq!(self.order, other.order, "monomial order mismatch");
        assert_eq!(self.field, other.field, "coefficient field mismatch");
    }

    /// The S-polynomial of `f` and `g`.
    pub fn spoly(&self, g: &Self) -> Self {
        self.assert_compatible(g);
        let (Some(lf), Some(lg)) = (self.leading_term(), g.leading_term()) else {
            return Self::new(self.nvars, self.order, self.field.clone());
        };
        let l = monomial::lcm(&lf.exp, &lg.exp);
        let mf = monomial::quotient(&l, &lf.exp);
        let mg = monomial::quotient(&l, &lg.exp);
        let cf = self.field.div(&self.field.one(), &lf.coeff);
        let cg = self.field.div(&self.field.one(), &lg.coeff);
        let a = self.mul_monomial(&mf, &cf);
        let b = g.mul_monomial(&mg, &cg);
        a.sub(&b)
    }

    /// Multivariate division remainder (normal form) with respect to `basis`.
    ///
    /// The basis does not have to be a Gröbner basis; the result is the
    /// standard remainder of the division algorithm, which is canonical for a
    /// Gröbner basis.
    pub fn reduce(&self, basis: &[Poly<F>]) -> Self {
        if self.is_zero() {
            return self.clone();
        }
        let mut f = self.clone();
        let mut remainder: Vec<Term<F::Elem>> = Vec::new();
        while let Some(lt) = f.terms.first().cloned() {
            let mut reduced = false;
            for g in basis {
                let Some(lg) = g.leading_term() else {
                    continue;
                };
                if monomial::divides(&lg.exp, &lt.exp) {
                    let c = f.field.div(&lt.coeff, &lg.coeff);
                    let m = monomial::quotient(&lt.exp, &lg.exp);
                    // `sub_raw` keeps the remainder and the working
                    // polynomial on the same scale; `Q` content is cleared
                    // once the division terminates.
                    f = f.sub_raw(&g.mul_monomial(&m, &c));
                    reduced = true;
                    break;
                }
            }
            if !reduced {
                remainder.push(lt.clone());
                f.terms.remove(0);
            }
        }
        f.terms = remainder;
        // Do not normalize the content here: the remainder is a specific
        // element of the quotient (FGLM consumes its coordinates), and a
        // scalar rescaling would change it.
        f.sort_combine_impl(false);
        f
    }

    /// Convenience alias used by the public ideal operations.
    pub fn normal_form(&self, basis: &[Poly<F>]) -> Self {
        self.reduce(basis)
    }

    /// Total degree of the largest term, as measured by the order's first
    /// block (sugar degree bookkeeping uses this).
    pub fn degree(&self) -> u64 {
        self.terms
            .iter()
            .map(|t| self.order.block_degree(&t.exp))
            .max()
            .unwrap_or(0)
    }

    /// Whether the polynomial is a non-zero constant.
    pub fn is_nonzero_constant(&self) -> bool {
        self.terms.len() == 1 && self.terms[0].exp.iter().all(|&e| e == 0)
    }

    /// Sorts the basis canonically (descending leading monomial) and makes it
    /// monic. Used for the unique reduced-basis output.
    pub fn canonicalize_basis(basis: &mut Vec<Self>) {
        basis.retain(|p| !p.is_zero());
        for p in basis.iter_mut() {
            p.make_monic();
        }
        basis.zym_stable_by(|a, b| {
            let ao = a.order;
            ao.cmp(a.leading_monomial().unwrap(), b.leading_monomial().unwrap())
        });
    }

    pub fn to_string_human(&self) -> String {
        if self.terms.is_empty() {
            return "0".to_string();
        }
        let mut out = String::new();
        for (i, t) in self.terms.iter().enumerate() {
            if i > 0 {
                out.push_str(" + ");
            }
            out.push_str(&format!("{:?}", t.coeff));
            for (j, &e) in t.exp.iter().enumerate() {
                if e > 0 {
                    out.push_str(&format!("*x{j}^{e}"));
                }
            }
        }
        out
    }
}

/// Computes the reduced Gröbner basis by interreducing a candidate basis.
pub fn interreduce<F: Field>(mut basis: Vec<Poly<F>>) -> Vec<Poly<F>> {
    if basis.is_empty() {
        return basis;
    }
    let field = basis[0].field.clone();
    let nvars = basis[0].nvars;
    let order = basis[0].order;
    basis.retain(|p| !p.is_zero());
    let mut changed = true;
    while changed {
        changed = false;
        for p in basis.iter_mut() {
            p.make_monic();
        }
        let mut next: Vec<Poly<F>> = Vec::with_capacity(basis.len());
        for i in 0..basis.len() {
            let others: Vec<Poly<F>> = basis
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, p)| p.clone())
                .collect();
            let r = basis[i].reduce(&others);
            if r.is_zero() {
                changed = true;
                continue;
            }
            let mut r = r;
            r.make_monic();
            if r != basis[i] {
                changed = true;
            }
            next.push(r);
        }
        basis = next;
        if basis.is_empty() {
            break;
        }
    }
    let mut out = basis;
    Poly::canonicalize_basis(&mut out);
    let _ = (field, nvars, order);
    out
}

/// Sorts a pair list by `(sugar, total degree of the lcm, monomial, i, j)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub sugar: u64,
    pub lcm: Vec<u32>,
    pub i: usize,
    pub j: usize,
}

impl PartialOrd for Pair {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Pair {
    fn cmp(&self, other: &Self) -> Ordering {
        // `BinaryHeap<Reverse<Pair>>` pops the smallest sugar first.
        self.sugar
            .cmp(&other.sugar)
            .then_with(|| {
                monomial::total_degree(&self.lcm).cmp(&monomial::total_degree(&other.lcm))
            })
            .then_with(|| self.lcm.cmp(&other.lcm))
            .then_with(|| self.i.cmp(&other.i))
            .then_with(|| self.j.cmp(&other.j))
    }
}

use zym_core::sort::ZymSort;
