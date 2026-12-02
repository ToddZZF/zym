//! F4 over a prime field: batched critical pairs, symbolic preprocessing and
//! sparse Gaussian elimination.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};

use crate::monomial::{self as mono, MonomialOrder};
use crate::poly::{interreduce, Field, FpField, Pair, Poly};
use zym_linalg::modular_sparse::sparse_echelon_mod;

fn pair_key(i: usize, j: usize) -> (usize, usize) {
    if i < j {
        (i, j)
    } else {
        (j, i)
    }
}

struct F4 {
    p: FpField,
    nvars: usize,
    order: MonomialOrder,
    basis: Vec<Poly<FpField>>,
    sugars: Vec<u64>,
    pending: BinaryHeap<Reverse<Pair>>,
    zero_pairs: HashSet<(usize, usize)>,
}

impl F4 {
    fn new(p: FpField, nvars: usize, order: MonomialOrder) -> Self {
        Self {
            p,
            nvars,
            order,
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
            if mono::coprime(&lmk, &lmi) || self.chain_is_zero(k, idx, &l) {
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

    fn insert_initial(&mut self, mut h: Poly<FpField>) {
        h = h.reduce(&self.basis);
        if h.is_zero() {
            return;
        }
        h.make_monic();
        let idx = self.basis.len();
        let sugar = h.degree();
        self.basis.push(h);
        self.sugars.push(sugar);
        self.add_pairs(idx);
    }

    /// One F4 reduction batch. Returns true when the ideal became the unit
    /// ideal.
    fn reduce_batch(&mut self, batch: Vec<Pair>) -> bool {
        let ncols = {
            // Symbolic preprocessing: every monomial of an S-polynomial is
            // covered by a multiple of a basis element whenever possible.
            let mut columns: BTreeSet<Vec<u32>> = BTreeSet::new();
            let mut rows: Vec<Poly<FpField>> = Vec::new();
            let mut queue: Vec<Vec<u32>> = Vec::new();
            for pair in batch.iter() {
                let s = self.basis[pair.i].spoly(&self.basis[pair.j]);
                if s.is_zero() {
                    self.zero_pairs.insert(pair_key(pair.i, pair.j));
                    continue;
                }
                for t in s.terms.iter() {
                    if columns.insert(t.exp.clone()) {
                        queue.push(t.exp.clone());
                    }
                }
                rows.push(s);
            }
            // Worklist: whenever a monomial is reducible by a leading
            // monomial, add the corresponding multiple as a new row and
            // expose its monomials.
            let mut multiple_seen: HashSet<(usize, Vec<u32>)> = HashSet::new();
            while let Some(m) = queue.pop() {
                let mut chosen: Option<usize> = None;
                for (gi, g) in self.basis.iter().enumerate() {
                    if let Some(lm) = g.leading_monomial() {
                        if mono::divides(lm, &m) {
                            chosen = Some(gi);
                            break;
                        }
                    }
                }
                let Some(gi) = chosen else { continue };
                let lm = self.basis[gi]
                    .leading_monomial()
                    .expect("chosen basis element is non-zero")
                    .to_vec();
                let mq = mono::quotient(&m, &lm);
                if !multiple_seen.insert((gi, mq.clone())) {
                    continue;
                }
                let row = self.basis[gi].mul_monomial(&mq, &self.p.one());
                for t in row.terms.iter() {
                    if columns.insert(t.exp.clone()) {
                        queue.push(t.exp.clone());
                    }
                }
                rows.push(row);
            }
            if rows.is_empty() {
                return false;
            }
            // Columns are ordered by descending monomial order: column 0 is
            // the largest monomial, so the first non-zero column is the
            // leading term.
            let mut columns: Vec<Vec<u32>> = columns.into_iter().collect();
            columns.zym_stable_by(|a, b| self.order.cmp(b, a));
            let mut col_of: HashMap<Vec<u32>, usize> = HashMap::new();
            for (i, c) in columns.iter().enumerate() {
                col_of.insert(c.clone(), i);
            }
            let nc = columns.len();
            let mut sparse_rows: Vec<Vec<(usize, u64)>> = Vec::with_capacity(rows.len());
            for row in rows {
                let mut sr = Vec::with_capacity(row.len());
                for t in row.terms.iter() {
                    let ci = *col_of.get(&t.exp).expect("column present");
                    if t.coeff != 0 {
                        sr.push((ci, t.coeff));
                    }
                }
                sparse_rows.push(sr);
            }
            if std::env::var("ZYM_F4_DEBUG").is_ok() {
                eprintln!(
                    "F4 batch: pairs={} rows={} cols={}",
                    batch.len(),
                    sparse_rows.len(),
                    nc
                );
            }
            let echelon = sparse_echelon_mod(sparse_rows, nc, self.p.p);
            // Rows whose leading monomial is not in the current leading ideal
            // are the new basis elements.
            let mut additions: Vec<Poly<FpField>> = Vec::new();
            for erow in echelon {
                let lead = columns[erow.pivot].clone();
                if self.basis.iter().any(|g| {
                    g.leading_monomial()
                        .map(|lm| mono::divides(lm, &lead))
                        .unwrap_or(false)
                }) {
                    continue;
                }
                let terms: Vec<(Vec<u32>, u64)> = erow
                    .entries
                    .iter()
                    .map(|&(i, v)| (columns[i].clone(), v))
                    .collect();
                let mut poly = Poly::from_terms(self.nvars, self.order, self.p.clone(), terms);
                poly.make_monic();
                poly = poly.reduce(&self.basis);
                if poly.is_zero() {
                    continue;
                }
                let mut already = false;
                for a in additions.iter() {
                    if a.leading_monomial() == poly.leading_monomial() {
                        already = true;
                        break;
                    }
                }
                if !already {
                    additions.push(poly);
                }
            }
            for h in additions {
                let mut h = h.reduce(&self.basis);
                if h.is_zero() {
                    continue;
                }
                h.make_monic();
                if h.is_nonzero_constant() {
                    self.basis.clear();
                    self.basis.push(h);
                    return true;
                }
                let idx = self.basis.len();
                let sugar = h.degree();
                self.basis.push(h);
                self.sugars.push(sugar);
                self.add_pairs(idx);
            }
            nc
        };
        let _ = ncols;
        false
    }

    fn run(mut self) -> Vec<Poly<FpField>> {
        while let Some(Reverse(first)) = self.pending.pop() {
            let mut batch = vec![first];
            let sugar = batch[0].sugar;
            while let Some(Reverse(next)) = self.pending.peek() {
                if next.sugar != sugar {
                    break;
                }
                let next = self.pending.pop().expect("peeked").0;
                batch.push(next);
            }
            batch.retain(|p| {
                !self.zero_pairs.contains(&pair_key(p.i, p.j))
                    && !self.chain_is_zero(p.i, p.j, &p.lcm)
            });
            if batch.is_empty() {
                continue;
            }
            if self.reduce_batch(batch) {
                return vec![self.basis.remove(0)];
            }
        }
        interreduce(self.basis)
    }
}

/// F4 Gröbner basis over `F_p`. The reduced output is identical to
/// [`crate::buchberger::groebner_basis_fp`].
pub fn groebner_basis_f4_fp(gens: &[Poly<FpField>]) -> Vec<Poly<FpField>> {
    if let Some(out) = crate::f4_fast::try_f4_fast(gens) {
        return out;
    }
    groebner_basis_f4_fp_generic(gens)
}

fn groebner_basis_f4_fp_generic(gens: &[Poly<FpField>]) -> Vec<Poly<FpField>> {
    let Some(first) = gens.first() else {
        return Vec::new();
    };
    let mut run = F4::new(first.field.clone(), first.nvars, first.order);
    for g in gens {
        run.insert_initial(g.clone());
        if run.basis.len() == 1 && run.basis[0].is_nonzero_constant() {
            return run.basis;
        }
    }
    run.run()
}

/// Dispatches to F4; retained as the explicit entry point named in the phase
/// specification.
pub fn groebner_basis_fp_f4(gens: &[Poly<FpField>]) -> Vec<Poly<FpField>> {
    groebner_basis_f4_fp(gens)
}

use zym_core::sort::ZymSort;
