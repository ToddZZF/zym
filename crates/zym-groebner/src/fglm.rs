//! FGLM basis conversion (`GRevLex` → `Lex`) for zero-dimensional ideals.
//!
//! The implementation enumerates monomials in increasing *target* order,
//! computes their normal forms with respect to the source Gröbner basis, and
//! records a linear dependency as a new target-order basis element. Only
//! independent monomials are expanded, so the enumeration is finite even for
//! orders such as `Lex` that are not degree-compatible.

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap, HashSet};

use crate::monomial::{self as mono, MonomialOrder};
use crate::poly::{interreduce, Field, Poly};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FglmError {
    /// The source ideal is not zero-dimensional.
    NotZeroDimensional,
    /// The standard-monomial box is too large for this implementation.
    DimensionTooLarge(u64),
    /// A normal form contained a monomial that should be standard; this
    /// indicates a non-reduced or inconsistent source basis.
    NonStandardRemainder(Vec<u32>),
}

/// Returns the pure-power bound `d_i` with `x_i^{d_i}` in the leading ideal,
/// or `None` when the ideal is not zero-dimensional.
pub fn zero_dimensional_bounds<F: Field>(gb: &[Poly<F>]) -> Option<Vec<u32>> {
    let n = gb.first()?.nvars;
    let mut bounds = vec![None; n];
    for g in gb {
        let Some(lm) = g.leading_monomial() else {
            continue;
        };
        if let Some((i, d)) = mono::pure_power(lm) {
            bounds[i] = Some(bounds[i].map_or(d, |b: u32| b.min(d)));
        }
    }
    bounds.into_iter().collect()
}

pub fn is_zero_dimensional<F: Field>(gb: &[Poly<F>]) -> bool {
    zero_dimensional_bounds(gb).is_some()
}

/// A monomial ordered by a target [`MonomialOrder`] (min-heap through
/// `Reverse`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct OrderedMono {
    exp: Vec<u32>,
    order: MonomialOrder,
}

impl Ord for OrderedMono {
    fn cmp(&self, other: &Self) -> Ordering {
        self.order.cmp(&self.exp, &other.exp)
    }
}

impl PartialOrd for OrderedMono {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Incremental row-echelon test in the normal-form coordinate space.
struct Echelon<F: Field> {
    field: F,
    /// Sorted by pivot coordinate.
    rows: Vec<Row<F::Elem>>,
    nstd: usize,
    dim: usize,
}

struct Row<E> {
    pivot: usize,
    data: Vec<E>,
    /// Representation of `data` in the target standard-vector basis.
    comb: Vec<E>,
}

fn vec_axpy<F: Field>(field: &F, y: &mut [F::Elem], a: &F::Elem, x: &[F::Elem], start: usize) {
    if field.is_zero(a) {
        return;
    }
    for j in start..y.len() {
        if !field.is_zero(&x[j]) {
            y[j] = field.sub(&y[j], &field.mul(a, &x[j]));
        }
    }
}

impl<F: Field> Echelon<F> {
    fn new(field: F, dim: usize) -> Self {
        Self {
            field,
            rows: Vec::new(),
            nstd: 0,
            dim,
        }
    }

    /// Adds one normal-form vector. `Ok(())` means independent; `Err(coeffs)`
    /// gives the combination of previously collected standard vectors.
    fn add(&mut self, v: &[F::Elem]) -> Result<(), Vec<F::Elem>> {
        debug_assert_eq!(v.len(), self.dim);
        let mut w = v.to_vec();
        let mut combo = vec![self.field.zero(); self.nstd];
        for row in self.rows.iter() {
            let p = row.pivot;
            let f = w[p].clone();
            if self.field.is_zero(&f) {
                continue;
            }
            vec_axpy(&self.field, &mut w, &f, &row.data, p);
            for (k, c) in row.comb.iter().enumerate() {
                combo[k] = self.field.add(&combo[k], &self.field.mul(&f, c));
            }
        }
        let Some(pivot) = w.iter().position(|e| !self.field.is_zero(e)) else {
            return Err(combo);
        };
        let inv = self.field.div(&self.field.one(), &w[pivot]);
        for e in w.iter_mut().skip(pivot) {
            *e = self.field.mul(e, &inv);
        }
        // New row data = (v - sum f_i row_i) / pivot. Its representation in
        // the target standard basis is `-combo/pivot` on the old vectors plus
        // `1/pivot` on the new vector.
        let mut row_comb = Vec::with_capacity(self.nstd + 1);
        for c in combo.iter() {
            row_comb.push(self.field.neg(&self.field.mul(c, &inv)));
        }
        row_comb.push(inv);
        for row in self.rows.iter_mut() {
            row.comb.push(self.field.zero());
        }
        self.rows.push(Row {
            pivot,
            data: w,
            comb: row_comb,
        });
        self.rows.sort_by_key(|r| r.pivot);
        self.nstd += 1;
        Ok(())
    }

    fn nstd(&self) -> usize {
        self.nstd
    }
}

fn monomial_nf<F: Field>(gb: &[Poly<F>], exp: &[u32], order: MonomialOrder) -> Poly<F> {
    let field = gb[0].field.clone();
    let n = gb[0].nvars;
    let p = Poly::from_terms(n, order, field, vec![(exp.to_vec(), gb[0].field.one())]);
    p.reduce(gb)
}

fn vectorize<F: Field>(
    p: &Poly<F>,
    index: &HashMap<Vec<u32>, usize>,
) -> Result<Vec<F::Elem>, Vec<u32>> {
    let mut v = vec![p.field.zero(); index.len()];
    for t in p.terms.iter() {
        let Some(&i) = index.get(&t.exp) else {
            return Err(t.exp.clone());
        };
        v[i] = p.field.add(&v[i], &t.coeff);
    }
    Ok(v)
}

/// Converts a zero-dimensional Gröbner basis to another monomial order.
pub fn fglm<F: Field>(
    source_gb: &[Poly<F>],
    target_order: MonomialOrder,
) -> Result<Vec<Poly<F>>, FglmError> {
    let Some(first) = source_gb.first() else {
        return Ok(Vec::new());
    };
    let n = first.nvars;
    let source_order = first.order;
    let field = first.field.clone();
    if source_gb.len() == 1 && source_gb[0].is_nonzero_constant() {
        return Ok(vec![source_gb[0].clone()]);
    }
    let bounds = zero_dimensional_bounds(source_gb).ok_or(FglmError::NotZeroDimensional)?;

    // Enumerate the standard-monomial box 0 <= e_i < d_i and keep those not
    // divisible by any source leading monomial.
    let mut box_size: u64 = 1;
    for &d in bounds.iter() {
        box_size = box_size.saturating_mul(d as u64);
    }
    if box_size > 5_000_000 {
        return Err(FglmError::DimensionTooLarge(box_size));
    }
    let lms: Vec<Vec<u32>> = source_gb
        .iter()
        .filter_map(|p| p.leading_monomial().map(|m| m.to_vec()))
        .collect();
    let mut stds: Vec<Vec<u32>> = Vec::new();
    let mut exp = vec![0u32; n];
    loop {
        if !lms.iter().any(|lm| mono::divides(lm, &exp)) {
            stds.push(exp.clone());
        }
        // Mixed-radix increment.
        let mut i = 0;
        loop {
            if i == n {
                break;
            }
            exp[i] += 1;
            if exp[i] < bounds[i] {
                break;
            }
            exp[i] = 0;
            i += 1;
        }
        if i == n {
            break;
        }
    }
    let dim = stds.len();
    if dim == 0 {
        return Err(FglmError::NotZeroDimensional);
    }
    let mut index: HashMap<Vec<u32>, usize> = HashMap::with_capacity(dim);
    for (i, m) in stds.iter().enumerate() {
        index.insert(m.clone(), i);
    }

    let mut echelon = Echelon::new(field.clone(), dim);
    let mut target_stds: Vec<Vec<u32>> = Vec::new();
    let mut leading: Vec<Vec<u32>> = Vec::new();
    let mut relations: Vec<Poly<F>> = Vec::new();
    let mut heap: BinaryHeap<Reverse<OrderedMono>> = BinaryHeap::new();
    let mut visited: HashSet<Vec<u32>> = HashSet::new();
    let one = vec![0u32; n];
    visited.insert(one.clone());
    heap.push(Reverse(OrderedMono {
        exp: one,
        order: target_order,
    }));

    while let Some(Reverse(cur)) = heap.pop() {
        let m = cur.exp;
        if leading.iter().any(|lm| mono::divides(lm, &m)) {
            continue;
        }
        let nf = monomial_nf(source_gb, &m, source_order);
        let v = vectorize(&nf, &index).map_err(FglmError::NonStandardRemainder)?;
        match echelon.add(&v) {
            Ok(()) => {
                target_stds.push(m.clone());
                for i in 0..n {
                    let mut next = m.clone();
                    next[i] += 1;
                    if visited.insert(next.clone()) {
                        heap.push(Reverse(OrderedMono {
                            exp: next,
                            order: target_order,
                        }));
                    }
                }
            }
            Err(combo) => {
                debug_assert_eq!(combo.len(), target_stds.len());
                let mut terms: Vec<(Vec<u32>, F::Elem)> = vec![(m.clone(), field.one())];
                for (k, c) in combo.iter().enumerate() {
                    if field.is_zero(c) {
                        continue;
                    }
                    terms.push((target_stds[k].clone(), field.neg(c)));
                }
                let mut rel = Poly::from_terms(n, target_order, field.clone(), terms);
                rel.make_monic();
                relations.push(rel);
                leading.push(m);
            }
        }
    }
    debug_assert_eq!(echelon.nstd(), dim);
    Ok(interreduce(relations))
}

/// Convenience: convert a `GRevLex` Gröbner basis to `Lex`.
pub fn fglm_to_lex<F: Field>(source_gb: &[Poly<F>]) -> Result<Vec<Poly<F>>, FglmError> {
    fglm(source_gb, MonomialOrder::Lex)
}
