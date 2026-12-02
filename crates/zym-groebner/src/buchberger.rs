//! Buchberger's algorithm with Gebauer–Möller pair criteria, sugar selection,
//! and full interreduction to the unique reduced Gröbner basis.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

use crate::monomial::{self as mono, MonomialOrder};
use crate::poly::{interreduce, Field, Pair, Poly};

#[inline]
fn pair_key(i: usize, j: usize) -> (usize, usize) {
    if i < j {
        (i, j)
    } else {
        (j, i)
    }
}

struct Buchberger<F: Field> {
    basis: Vec<Poly<F>>,
    sugars: Vec<u64>,
    pending: BinaryHeap<Reverse<Pair>>,
    /// Pairs whose S-polynomial is certified to reduce to zero (by the
    /// product criterion, the chain criterion, or an explicit reduction).
    zero_pairs: HashSet<(usize, usize)>,
}

impl<F: Field> Buchberger<F> {
    fn new(nvars: usize, order: MonomialOrder, field: F) -> Self {
        let _ = (nvars, order, field);
        Self {
            basis: Vec::new(),
            sugars: Vec::new(),
            pending: BinaryHeap::new(),
            zero_pairs: HashSet::new(),
        }
    }

    fn chain_is_zero(&self, i: usize, j: usize, l: &[u32]) -> bool {
        for k in 0..self.basis.len() {
            if k == i || k == j {
                continue;
            }
            let Some(lk) = self.basis[k].leading_monomial() else {
                continue;
            };
            if !mono::divides(lk, l) {
                continue;
            }
            if self.zero_pairs.contains(&pair_key(i, k))
                && self.zero_pairs.contains(&pair_key(k, j))
            {
                return true;
            }
        }
        false
    }

    fn add_pairs(&mut self, idx: usize) {
        let lmi = self.basis[idx]
            .leading_monomial()
            .expect("basis element is non-zero")
            .to_vec();
        for k in 0..idx {
            let lmk = self.basis[k]
                .leading_monomial()
                .expect("basis element is non-zero")
                .to_vec();
            let l = mono::lcm(&lmk, &lmi);
            let key = pair_key(k, idx);
            if mono::coprime(&lmk, &lmi) {
                // Gebauer–Möller product criterion.
                self.zero_pairs.insert(key);
                continue;
            }
            if self.chain_is_zero(k, idx, &l) {
                // Gebauer–Möller chain criterion.
                self.zero_pairs.insert(key);
                continue;
            }
            let sugar = self.sugars[k]
                .max(self.sugars[idx])
                .max(mono::total_degree(&l));
            self.pending.push(Reverse(Pair {
                sugar,
                lcm: l,
                i: k,
                j: idx,
            }));
        }
    }

    fn insert(&mut self, mut h: Poly<F>, sugar: u64) {
        h = h.reduce(&self.basis);
        if h.is_zero() {
            return;
        }
        // Keep the internal `Q` representation primitive; the final reduced
        // basis is made monic by `interreduce`.
        h.normalize_content();
        let idx = self.basis.len();
        self.basis.push(h);
        self.sugars.push(sugar);
        self.add_pairs(idx);
    }

    fn run(mut self) -> Vec<Poly<F>> {
        while let Some(Reverse(pair)) = self.pending.pop() {
            let key = pair_key(pair.i, pair.j);
            if self.zero_pairs.contains(&key) {
                continue;
            }
            if self.chain_is_zero(pair.i, pair.j, &pair.lcm) {
                self.zero_pairs.insert(key);
                continue;
            }
            let s = self.basis[pair.i].spoly(&self.basis[pair.j]);
            if s.is_zero() {
                self.zero_pairs.insert(key);
                continue;
            }
            let r = s.reduce(&self.basis);
            if r.is_zero() {
                self.zero_pairs.insert(key);
                continue;
            }
            let sugar = pair.sugar.max(r.degree());
            self.insert(r, sugar);
            if self.basis.len() == 1 && self.basis[0].is_nonzero_constant() {
                // The ideal is the whole ring; the reduced basis is {1}.
                return vec![self.basis.remove(0)];
            }
        }
        interreduce(self.basis)
    }
}

/// Runs Buchberger's algorithm and returns the unique reduced Gröbner basis.
pub fn buchberger<F: Field>(gens: &[Poly<F>]) -> Vec<Poly<F>> {
    let Some(first) = gens.first() else {
        return Vec::new();
    };
    let nvars = first.nvars;
    let order = first.order;
    let field = first.field.clone();
    let mut run = Buchberger::new(nvars, order, field);
    for g in gens {
        run.insert(g.clone(), g.degree());
        if run.basis.len() == 1 && run.basis[0].is_nonzero_constant() {
            return run.basis;
        }
    }
    run.run()
}

/// Gröbner basis over the prime field `F_p`.
pub fn groebner_basis_fp(gens: &[Poly<crate::poly::FpField>]) -> Vec<Poly<crate::poly::FpField>> {
    buchberger(gens)
}

/// Gröbner basis over `Q` (output is monic with rational coefficients).
pub fn groebner_basis_q(gens: &[Poly<crate::poly::QField>]) -> Vec<Poly<crate::poly::QField>> {
    // Exact primitive-integer fast path. Buchberger's theorem certifies its
    // untraced output; it declines (None) on an out-of-shape input or a
    // coefficient it cannot represent, and the generic path below runs.
    if let Some(out) = crate::f4_q_fast::try_groebner_q_fast(gens) {
        return out;
    }
    buchberger(gens)
}

/// Canonical remainder of `f` modulo `basis` under `order`.
///
/// This is the phase-5D entry-point signature: the monomial order is explicit
/// even though each [`Poly`] also stores it. The assertion catches callers
/// that accidentally mix bases built under different orders.
pub fn normal_form<F: Field>(f: &Poly<F>, basis: &[Poly<F>], order: MonomialOrder) -> Poly<F> {
    assert_eq!(f.order, order, "polynomial order mismatch");
    if let Some(g) = basis.first() {
        assert_eq!(g.order, order, "basis polynomial order mismatch");
    }
    f.reduce(basis)
}

/// Convenience form of [`normal_form`] that takes the order from `f`.
pub fn normal_form_in<F: Field>(f: &Poly<F>, basis: &[Poly<F>]) -> Poly<F> {
    normal_form(f, basis, f.order)
}

/// Ideal membership: `f` lies in the ideal generated by `gens` exactly when
/// its normal form with respect to the Gröbner basis vanishes.
pub fn ideal_membership<F: Field>(f: &Poly<F>, gens: &[Poly<F>], order: MonomialOrder) -> bool {
    assert_eq!(f.order, order, "polynomial order mismatch");
    if let Some(g) = gens.first() {
        assert_eq!(g.order, order, "generator order mismatch");
    }
    let gb = buchberger(gens);
    f.reduce(&gb).is_zero()
}

/// Convenience form of [`ideal_membership`] that takes the order from `f`.
pub fn ideal_membership_in<F: Field>(f: &Poly<F>, gens: &[Poly<F>]) -> bool {
    ideal_membership(f, gens, f.order)
}

fn remap_exp(exp: &[u32], perm: &[usize]) -> Vec<u32> {
    let mut out = vec![0u32; exp.len()];
    for (old, &new) in perm.iter().enumerate() {
        out[new] = exp[old];
    }
    out
}

/// Elimination ideal `I ∩ K[x_j : j not in elim_vars]` via a block order.
///
/// `elim_vars` lists the variables to eliminate; they are moved to the first
/// block (in the given order) and the rest keep their original relative order.
/// The returned basis uses the same field as the input and each polynomial
/// has zero exponents on the eliminated variables. The induced order on the
/// remaining variables is graded reverse lexicographic.
pub fn eliminate<F: Field>(gens: &[Poly<F>], elim_vars: &[usize]) -> Vec<Poly<F>> {
    let Some(first) = gens.first() else {
        return Vec::new();
    };
    let n = first.nvars;
    assert!(
        elim_vars.iter().all(|&v| v < n),
        "elimination variable out of range"
    );
    let k = elim_vars.len();
    if k == 0 {
        return buchberger(gens);
    }
    let mut perm: Vec<usize> = Vec::with_capacity(n);
    perm.extend_from_slice(elim_vars);
    for v in 0..n {
        if !elim_vars.contains(&v) {
            perm.push(v);
        }
    }
    let block = MonomialOrder::Block { first_k: k };
    let mapped: Vec<Poly<F>> = gens
        .iter()
        .map(|p| {
            let terms = p
                .terms
                .iter()
                .map(|t| (remap_exp(&t.exp, &perm), t.coeff.clone()))
                .collect();
            Poly::from_terms(n, block, p.field.clone(), terms)
        })
        .collect();
    let gb = buchberger(&mapped);
    let mut out: Vec<Poly<F>> = Vec::new();
    for p in gb {
        if p.terms.iter().any(|t| t.exp[..k].iter().any(|&e| e != 0)) {
            continue;
        }
        let mut inv = vec![0usize; n];
        for (old, &new) in perm.iter().enumerate() {
            inv[new] = old;
        }
        let terms: Vec<(Vec<u32>, F::Elem)> = p
            .terms
            .iter()
            .map(|t| (remap_exp(&t.exp, &inv), t.coeff.clone()))
            .collect();
        let mut q = Poly::from_terms(n, first.order, p.field.clone(), terms);
        q.make_monic();
        out.push(q);
    }
    out.zym_stable_by(|a, b| {
        let order = a.order;
        order.cmp(a.leading_monomial().unwrap(), b.leading_monomial().unwrap())
    });
    out
}

use zym_core::sort::ZymSort;
