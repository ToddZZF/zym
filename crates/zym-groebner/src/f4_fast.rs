//! Packed-monomial F4 engine for small prime fields.
//!
//! This is the fast path used by [`crate::f4::groebner_basis_f4_fp`] when the
//! system has at most eight variables, every exponent fits one byte, and the
//! modulus fits 32 bits. Monomials are packed into a `u64` (one byte per
//! variable) so GRevLex comparison, divisibility, `lcm`, quotients and
//! multiplication avoid per-monomial heap allocation.
//!
//! The Macaulay-matrix reduction follows Faugère's A/B/C/D partition:
//! symbolic preprocessing produces reducer rows whose leading monomials are
//! pivot columns; S-polynomial rows are reduced against those pivots first
//! (the C block), and only the reduced non-pivot block (D) is row-echelonised
//! to extract new basis elements.

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap, HashSet};

use zym_core::primes::pow_mod_u64;

use crate::monomial::MonomialOrder;
use crate::poly::{FpField, Poly};

pub(crate) type Mono = u64;

#[derive(Clone, Copy, Debug)]
pub(crate) struct MonoCtx {
    n: usize,
    order: MonomialOrder,
    first_k: usize,
}

impl MonoCtx {
    pub(crate) fn new(n: usize, order: MonomialOrder) -> Option<Self> {
        if n == 0 || n > 8 {
            return None;
        }
        let first_k = match order {
            MonomialOrder::Block { first_k } => first_k.min(n),
            _ => 0,
        };
        Some(Self { n, order, first_k })
    }

    #[inline(always)]
    fn byte(&self, m: Mono, i: usize) -> u64 {
        (m >> (8 * i)) & 0xff
    }

    #[inline(always)]
    pub(crate) fn degree(&self, m: Mono) -> u32 {
        // Sum the eight bytes without carries across 16-bit lanes.
        let a = m & 0x00ff_00ff_00ff_00ff;
        let b = (m >> 8) & 0x00ff_00ff_00ff_00ff;
        let s = a + b;
        let c = (s & 0x0000_ffff_0000_ffff) + ((s >> 16) & 0x0000_ffff_0000_ffff);
        ((c & 0xffff_ffff) + (c >> 32)) as u32
    }

    #[inline]
    fn cmp_lex(&self, a: Mono, b: Mono) -> Ordering {
        for i in 0..self.n {
            match self.byte(a, i).cmp(&self.byte(b, i)) {
                Ordering::Equal => {}
                other => return other,
            }
        }
        Ordering::Equal
    }

    fn cmp_grevlex_range(&self, a: Mono, b: Mono, start: usize, end: usize) -> Ordering {
        let da: u32 = (start..end).map(|i| self.byte(a, i) as u32).sum();
        let db: u32 = (start..end).map(|i| self.byte(b, i) as u32).sum();
        match da.cmp(&db) {
            Ordering::Equal => {}
            other => return other,
        }
        for i in (start..end).rev() {
            match self.byte(a, i).cmp(&self.byte(b, i)) {
                Ordering::Equal => {}
                Ordering::Greater => return Ordering::Less,
                Ordering::Less => return Ordering::Greater,
            }
        }
        Ordering::Equal
    }

    #[inline]
    pub(crate) fn cmp(&self, a: Mono, b: Mono) -> Ordering {
        match self.order {
            MonomialOrder::Lex => self.cmp_lex(a, b),
            MonomialOrder::GrLex => match self.degree(a).cmp(&self.degree(b)) {
                Ordering::Equal => self.cmp_lex(a, b),
                other => other,
            },
            MonomialOrder::GRevLex => self.cmp_grevlex_range(a, b, 0, self.n),
            MonomialOrder::Block { .. } => {
                let k = self.first_k;
                match self.cmp_grevlex_range(a, b, 0, k) {
                    Ordering::Equal => self.cmp_grevlex_range(a, b, k, self.n),
                    other => other,
                }
            }
        }
    }

    #[inline]
    pub(crate) fn divides(&self, a: Mono, b: Mono) -> bool {
        for i in 0..self.n {
            if self.byte(a, i) > self.byte(b, i) {
                return false;
            }
        }
        true
    }

    #[inline]
    fn lcm(&self, a: Mono, b: Mono) -> Mono {
        let mut out = 0u64;
        for i in 0..self.n {
            let x = self.byte(a, i).max(self.byte(b, i));
            out |= x << (8 * i);
        }
        out
    }

    #[inline]
    pub(crate) fn quotient(&self, a: Mono, b: Mono) -> Mono {
        let mut out = 0u64;
        for i in 0..self.n {
            out |= (self.byte(a, i) - self.byte(b, i)) << (8 * i);
        }
        out
    }

    #[inline]
    pub(crate) fn mul(&self, a: Mono, b: Mono) -> Option<Mono> {
        let mut out = 0u64;
        for i in 0..self.n {
            let s = self.byte(a, i) + self.byte(b, i);
            if s > 0xff {
                return None;
            }
            out |= s << (8 * i);
        }
        Some(out)
    }

    pub(crate) fn pack(&self, exp: &[u32]) -> Option<Mono> {
        if exp.len() != self.n {
            return None;
        }
        let mut out = 0u64;
        for (i, &e) in exp.iter().enumerate() {
            if e > 0xff {
                return None;
            }
            out |= (e as u64) << (8 * i);
        }
        Some(out)
    }

    pub(crate) fn unpack(&self, m: Mono) -> Vec<u32> {
        (0..self.n).map(|i| self.byte(m, i) as u32).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FTerm {
    m: Mono,
    c: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FastPoly {
    terms: Vec<FTerm>,
}

#[inline]
fn add_mod(a: u64, b: u64, p: u64) -> u64 {
    let s = a + b;
    if s >= p {
        s - p
    } else {
        s
    }
}

#[inline]
fn sub_mod(a: u64, b: u64, p: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        a + p - b
    }
}

#[inline]
fn mul_mod(a: u64, b: u64, p: u64) -> u64 {
    ((a as u128 * b as u128) % p as u128) as u64
}

impl FastPoly {
    fn zero() -> Self {
        Self { terms: Vec::new() }
    }

    fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    fn lt(&self) -> Option<FTerm> {
        self.terms.first().copied()
    }

    fn normalize(&mut self, ctx: &MonoCtx, p: u64) {
        if self.terms.len() <= 1 {
            if let Some(t) = self.terms.first() {
                if t.c % p == 0 {
                    self.terms.clear();
                }
            }
            return;
        }
        self.terms.sort_by(|a, b| ctx.cmp(b.m, a.m));
        let mut out: Vec<FTerm> = Vec::with_capacity(self.terms.len());
        for t in self.terms.drain(..) {
            if let Some(last) = out.last_mut() {
                if last.m == t.m {
                    last.c = add_mod(last.c, t.c, p);
                    continue;
                }
            }
            out.push(t);
        }
        out.retain(|t| t.c % p != 0);
        self.terms = out;
    }

    fn make_monic(&mut self, p: u64) -> Option<()> {
        let Some(lt) = self.lt() else {
            return Some(());
        };
        if lt.c == 1 {
            return Some(());
        }
        let inv = pow_mod_u64(lt.c % p, p - 2, p);
        for t in self.terms.iter_mut() {
            t.c = mul_mod(t.c, inv, p);
        }
        Some(())
    }

    fn mul_monomial(&self, mono: Mono, coeff: u64, ctx: &MonoCtx, p: u64) -> Option<Self> {
        if coeff % p == 0 {
            return Some(Self::zero());
        }
        let mut terms = Vec::with_capacity(self.terms.len());
        for t in self.terms.iter() {
            let m = ctx.mul(t.m, mono)?;
            terms.push(FTerm {
                m,
                c: mul_mod(t.c, coeff, p),
            });
        }
        Some(Self { terms })
    }

    /// `self - coeff * monomial * g`, used by the division loop.
    fn sub_scaled(
        &self,
        g: &FastPoly,
        mono: Mono,
        coeff: u64,
        ctx: &MonoCtx,
        p: u64,
    ) -> Option<Self> {
        let mut out = Vec::with_capacity(self.terms.len() + g.terms.len());
        let mut i = 0usize;
        let mut j = 0usize;
        while i < self.terms.len() && j < g.terms.len() {
            let t = g.terms[j];
            let m = ctx.mul(t.m, mono)?;
            let c = sub_mod(0, mul_mod(t.c, coeff, p), p);
            match ctx.cmp(self.terms[i].m, m) {
                Ordering::Greater => {
                    out.push(self.terms[i]);
                    i += 1;
                }
                Ordering::Less => {
                    out.push(FTerm { m, c });
                    j += 1;
                }
                Ordering::Equal => {
                    let sum = add_mod(self.terms[i].c, c, p);
                    if sum != 0 {
                        out.push(FTerm { m, c: sum });
                    }
                    i += 1;
                    j += 1;
                }
            }
        }
        while i < self.terms.len() {
            out.push(self.terms[i]);
            i += 1;
        }
        while j < g.terms.len() {
            let t = g.terms[j];
            let m = ctx.mul(t.m, mono)?;
            out.push(FTerm {
                m,
                c: sub_mod(0, mul_mod(t.c, coeff, p), p),
            });
            j += 1;
        }
        out.retain(|t| t.c % p != 0);
        Some(Self { terms: out })
    }

    fn sub(&self, other: &FastPoly, ctx: &MonoCtx, p: u64) -> Option<Self> {
        let zero_mono = 0u64;
        self.sub_scaled(other, zero_mono, 1, ctx, p)
    }

    fn spoly(&self, g: &FastPoly, ctx: &MonoCtx, p: u64) -> Option<Self> {
        let (Some(a), Some(b)) = (self.lt(), g.lt()) else {
            return Some(Self::zero());
        };
        let l = ctx.lcm(a.m, b.m);
        let mf = ctx.quotient(l, a.m);
        let mg = ctx.quotient(l, b.m);
        let cf = if a.c == 1 {
            1
        } else {
            pow_mod_u64(a.c % p, p - 2, p)
        };
        let cg = if b.c == 1 {
            1
        } else {
            pow_mod_u64(b.c % p, p - 2, p)
        };
        let left = self.mul_monomial(mf, cf, ctx, p)?;
        let right = g.mul_monomial(mg, cg, ctx, p)?;
        left.sub(&right, ctx, p)
    }

    fn reduce(&self, basis: &[FastPoly], ctx: &MonoCtx, p: u64) -> Option<Self> {
        self.reduce_excluding(basis, None, ctx, p)
    }

    fn reduce_excluding(
        &self,
        basis: &[FastPoly],
        skip: Option<usize>,
        ctx: &MonoCtx,
        p: u64,
    ) -> Option<Self> {
        if self.is_zero() {
            return Some(Self::zero());
        }
        let mut f = self.clone();
        let mut rem: Vec<FTerm> = Vec::new();
        while let Some(lt) = f.lt() {
            let mut reduced = false;
            for (gi, g) in basis.iter().enumerate() {
                if Some(gi) == skip {
                    continue;
                }
                let Some(glt) = g.lt() else { continue };
                if ctx.divides(glt.m, lt.m) {
                    let mono = ctx.quotient(lt.m, glt.m);
                    let coeff = if glt.c == 1 {
                        lt.c
                    } else {
                        let inv = pow_mod_u64(glt.c % p, p - 2, p);
                        mul_mod(lt.c, inv, p)
                    };
                    f = f.sub_scaled(g, mono, coeff, ctx, p)?;
                    reduced = true;
                    break;
                }
            }
            if !reduced {
                rem.push(lt);
                f.terms.remove(0);
            }
        }
        f.terms = rem;
        Some(f)
    }

    fn from_poly(poly: &Poly<FpField>, ctx: &MonoCtx) -> Option<Self> {
        let mut terms = Vec::with_capacity(poly.len());
        for t in poly.terms.iter() {
            let m = ctx.pack(&t.exp)?;
            terms.push(FTerm { m, c: t.coeff });
        }
        let mut out = Self { terms };
        out.normalize(ctx, poly.field.p);
        Some(out)
    }

    fn to_poly(&self, ctx: &MonoCtx, nvars: usize, order: MonomialOrder, p: u64) -> Poly<FpField> {
        let field = FpField { p };
        let terms = self.terms.iter().map(|t| (ctx.unpack(t.m), t.c)).collect();
        Poly::from_terms(nvars, order, field, terms)
    }

    fn degree(&self, ctx: &MonoCtx) -> u64 {
        self.terms
            .iter()
            .map(|t| ctx.degree(t.m) as u64)
            .max()
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FastPair {
    sugar: u64,
    lcm_deg: u32,
    lcm: Mono,
    i: usize,
    j: usize,
}

impl PartialOrd for FastPair {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FastPair {
    fn cmp(&self, other: &Self) -> Ordering {
        self.sugar
            .cmp(&other.sugar)
            .then_with(|| self.lcm_deg.cmp(&other.lcm_deg))
            .then_with(|| self.lcm.cmp(&other.lcm))
            .then_with(|| self.i.cmp(&other.i))
            .then_with(|| self.j.cmp(&other.j))
    }
}

#[inline]
fn pair_key(i: usize, j: usize) -> (usize, usize) {
    if i < j {
        (i, j)
    } else {
        (j, i)
    }
}

struct FastF4 {
    ctx: MonoCtx,
    p: u64,
    basis: Vec<FastPoly>,
    sugars: Vec<u64>,
    pending: BinaryHeap<Reverse<FastPair>>,
    zero_pairs: HashSet<(usize, usize)>,
}

impl FastF4 {
    fn new(ctx: MonoCtx, p: u64) -> Self {
        Self {
            ctx,
            p,
            basis: Vec::new(),
            sugars: Vec::new(),
            pending: BinaryHeap::new(),
            zero_pairs: HashSet::new(),
        }
    }

    fn chain_is_zero(&self, i: usize, j: usize, l: Mono) -> bool {
        for k in 0..self.basis.len() {
            if k == i || k == j {
                continue;
            }
            let Some(lm) = self.basis[k].lt() else {
                continue;
            };
            if !self.ctx.divides(lm.m, l) {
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
        let lmi = self.basis[idx].lt().expect("non-zero basis").m;
        for k in 0..idx {
            let lmk = self.basis[k].lt().expect("non-zero basis").m;
            let l = self.ctx.lcm(lmk, lmi);
            let key = pair_key(k, idx);
            if self.ctx.divide_coprime(lmk, lmi) || self.chain_is_zero(k, idx, l) {
                self.zero_pairs.insert(key);
                continue;
            }
            let sugar = self.sugars[k]
                .max(self.sugars[idx])
                .max(self.ctx.degree(l) as u64);
            self.pending.push(Reverse(FastPair {
                sugar,
                lcm_deg: self.ctx.degree(l),
                lcm: l,
                i: k,
                j: idx,
            }));
        }
    }

    fn insert_initial(&mut self, mut h: FastPoly) -> Option<()> {
        h = h.reduce(&self.basis, &self.ctx, self.p)?;
        if h.is_zero() {
            return Some(());
        }
        h.make_monic(self.p)?;
        let idx = self.basis.len();
        let sugar = h.degree(&self.ctx);
        self.basis.push(h);
        self.sugars.push(sugar);
        self.add_pairs(idx);
        Some(())
    }

    fn dense_row(&self, row: &FastPoly, col_of: &HashMap<Mono, usize>, nc: usize) -> Vec<u64> {
        let mut v = vec![0u64; nc];
        for t in row.terms.iter() {
            let &c = col_of.get(&t.m).expect("column present");
            v[c] = add_mod(v[c], t.c, self.p);
        }
        v
    }

    fn reduce_batch(&mut self, batch: &[FastPair]) -> Option<bool> {
        let t_start = std::time::Instant::now();
        let mut s_rows: Vec<FastPoly> = Vec::with_capacity(batch.len());
        for pair in batch {
            let s = self.basis[pair.i].spoly(&self.basis[pair.j], &self.ctx, self.p)?;
            if s.is_zero() {
                self.zero_pairs.insert(pair_key(pair.i, pair.j));
            } else {
                s_rows.push(s);
            }
        }
        if s_rows.is_empty() {
            return Some(false);
        }

        // Symbolic preprocessing: add a reducer row for every monomial that
        // can be divided by an existing leading monomial.
        let mut columns: HashSet<Mono> = HashSet::new();
        let mut queue: Vec<Mono> = Vec::new();
        for row in s_rows.iter() {
            for t in row.terms.iter() {
                if columns.insert(t.m) {
                    queue.push(t.m);
                }
            }
        }
        let mut reducers: Vec<FastPoly> = Vec::new();
        while let Some(m) = queue.pop() {
            let mut chosen = None;
            for g in self.basis.iter() {
                if let Some(lt) = g.lt() {
                    if self.ctx.divides(lt.m, m) {
                        chosen = Some(g);
                        break;
                    }
                }
            }
            let Some(g) = chosen else { continue };
            let lm = g.lt().expect("chosen non-zero").m;
            let mq = self.ctx.quotient(m, lm);
            let row = g.mul_monomial(mq, 1, &self.ctx, self.p)?;
            for t in row.terms.iter() {
                if columns.insert(t.m) {
                    queue.push(t.m);
                }
            }
            reducers.push(row);
        }

        let t_pre = t_start.elapsed();
        let mut columns: Vec<Mono> = columns.into_iter().collect();
        columns.sort_by(|a, b| self.ctx.cmp(*b, *a));
        let nc = columns.len();
        let mut col_of: HashMap<Mono, usize> = HashMap::with_capacity(nc);
        for (i, &m) in columns.iter().enumerate() {
            col_of.insert(m, i);
        }

        // A: reducer rows, normalized so each leading entry is one.
        let mut reducer_pivots: Vec<Option<Vec<u64>>> = vec![None; nc];
        for row in reducers.iter() {
            let mut dense = self.dense_row(row, &col_of, nc);
            let Some(pivot) = dense.iter().position(|&v| v != 0) else {
                continue;
            };
            let inv = pow_mod_u64(dense[pivot], self.p - 2, self.p);
            for v in dense.iter_mut().skip(pivot) {
                *v = mul_mod(*v, inv, self.p);
            }
            reducer_pivots[pivot] = Some(dense);
        }

        // B/C: clear all pivot columns of the S rows using A.
        let mut d_rows: Vec<Vec<u64>> = Vec::with_capacity(s_rows.len());
        for row in s_rows.iter() {
            let mut dense = self.dense_row(row, &col_of, nc);
            for c in 0..nc {
                let Some(pr) = reducer_pivots[c].as_ref() else {
                    continue;
                };
                let f = dense[c];
                if f == 0 {
                    continue;
                }
                for j in c..nc {
                    if pr[j] != 0 {
                        dense[j] = sub_mod(dense[j], mul_mod(f, pr[j], self.p), self.p);
                    }
                }
            }
            if dense.iter().any(|&v| v != 0) {
                d_rows.push(dense);
            }
        }

        // D: echelonise the reduced non-pivot block.
        let mut pivots: Vec<Option<Vec<u64>>> = vec![None; nc];
        let mut additions: Vec<FastPoly> = Vec::new();
        for mut row in d_rows {
            for c in 0..nc {
                if reducer_pivots[c].is_some() {
                    continue;
                }
                let Some(pr) = pivots[c].as_ref() else {
                    continue;
                };
                let f = row[c];
                if f == 0 {
                    continue;
                }
                for j in c..nc {
                    if pr[j] != 0 {
                        row[j] = sub_mod(row[j], mul_mod(f, pr[j], self.p), self.p);
                    }
                }
            }
            let Some(pivot) = row.iter().position(|&v| v != 0) else {
                continue;
            };
            let inv = pow_mod_u64(row[pivot], self.p - 2, self.p);
            for v in row.iter_mut().skip(pivot) {
                *v = mul_mod(*v, inv, self.p);
            }
            pivots[pivot] = Some(row.clone());

            let lead = columns[pivot];
            if self.basis.iter().any(|g| {
                g.lt()
                    .map(|lt| self.ctx.divides(lt.m, lead))
                    .unwrap_or(false)
            }) {
                continue;
            }
            let terms: Vec<FTerm> = row
                .iter()
                .enumerate()
                .filter(|&(_, &v)| v != 0)
                .map(|(i, &c)| FTerm { m: columns[i], c })
                .collect();
            let mut poly = FastPoly { terms };
            poly.make_monic(self.p)?;
            poly = poly.reduce(&self.basis, &self.ctx, self.p)?;
            if poly.is_zero() {
                continue;
            }
            let mut already = false;
            for a in additions.iter() {
                if a.lt().map(|t| t.m) == poly.lt().map(|t| t.m) {
                    already = true;
                    break;
                }
            }
            if !already {
                additions.push(poly);
            }
        }
        if std::env::var("ZYM_F4F_DEBUG").is_ok() {
            eprintln!(
                "batch srows={} cols={} pre={:?} total_pre_add={:?} additions={}",
                s_rows.len(),
                nc,
                t_pre,
                t_start.elapsed(),
                additions.len()
            );
        }
        for mut h in additions {
            h = h.reduce(&self.basis, &self.ctx, self.p)?;
            if h.is_zero() {
                continue;
            }
            h.make_monic(self.p)?;
            if h.terms.len() == 1 && h.terms[0].m == 0 {
                self.basis.clear();
                self.basis.push(h);
                return Some(true);
            }
            let idx = self.basis.len();
            let sugar = h.degree(&self.ctx);
            self.basis.push(h);
            self.sugars.push(sugar);
            self.add_pairs(idx);
        }
        Some(false)
    }

    fn run(mut self) -> Option<Vec<Poly<FpField>>> {
        let t_run = std::time::Instant::now();
        while let Some(Reverse(first)) = self.pending.pop() {
            let mut batch = vec![first];
            let sugar = batch[0].sugar;
            while let Some(Reverse(next)) = self.pending.peek() {
                if next.sugar != sugar {
                    break;
                }
                batch.push(self.pending.pop().expect("peeked").0);
            }
            batch.retain(|p| {
                !self.zero_pairs.contains(&pair_key(p.i, p.j))
                    && !self.chain_is_zero(p.i, p.j, p.lcm)
            });
            if batch.is_empty() {
                continue;
            }
            if self.reduce_batch(&batch)? {
                let fast = interreduce_fast(self.basis, &self.ctx, self.p)?;
                return Some(to_polys(fast, &self.ctx, self.p));
            }
        }
        if std::env::var("ZYM_F4F_DEBUG").is_ok() {
            eprintln!("fast loop {:?} basis={}", t_run.elapsed(), self.basis.len());
        }
        let fast = interreduce_fast(self.basis, &self.ctx, self.p)?;
        let out = to_polys(fast, &self.ctx, self.p);
        Some(out)
    }
}

fn to_polys(basis: Vec<FastPoly>, ctx: &MonoCtx, p: u64) -> Vec<Poly<FpField>> {
    basis
        .iter()
        .map(|poly| poly.to_poly(ctx, ctx.n, ctx.order, p))
        .collect()
}

fn interreduce_fast(mut basis: Vec<FastPoly>, ctx: &MonoCtx, p: u64) -> Option<Vec<FastPoly>> {
    basis.retain(|poly| !poly.is_zero());
    let mut changed = true;
    while changed {
        changed = false;
        for poly in basis.iter_mut() {
            poly.make_monic(p);
        }
        let mut next: Vec<FastPoly> = Vec::with_capacity(basis.len());
        for i in 0..basis.len() {
            let r = basis[i].reduce_excluding(&basis, Some(i), ctx, p)?;
            if r.is_zero() {
                changed = true;
                continue;
            }
            let mut r = r;
            r.make_monic(p);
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
    basis.sort_by(|a, b| {
        let am = a.lt().map(|t| t.m).unwrap_or(0);
        let bm = b.lt().map(|t| t.m).unwrap_or(0);
        ctx.cmp(am, bm)
    });
    Some(basis)
}

impl MonoCtx {
    #[inline]
    fn divide_coprime(&self, a: Mono, b: Mono) -> bool {
        for i in 0..self.n {
            if self.byte(a, i) != 0 && self.byte(b, i) != 0 {
                return false;
            }
        }
        true
    }
}

/// Runs the packed F4 fast path. Returns `None` when the input is outside the
/// supported shape (more than eight variables, exponents above 255, modulus
/// above 32 bits, or an exponent overflow during the computation).
pub fn try_f4_fast(gens: &[Poly<FpField>]) -> Option<Vec<Poly<FpField>>> {
    let Some(first) = gens.first() else {
        return Some(Vec::new());
    };
    if first.field.p >= (1u64 << 32) {
        return None;
    }
    let ctx = MonoCtx::new(first.nvars, first.order)?;
    let mut run = FastF4::new(ctx, first.field.p);
    for g in gens {
        let f = FastPoly::from_poly(g, &ctx)?;
        run.insert_initial(f)?;
        if run.basis.len() == 1 && run.basis[0].terms.len() == 1 && run.basis[0].terms[0].m == 0 {
            return Some(vec![run.basis[0].to_poly(
                &ctx,
                first.nvars,
                first.order,
                first.field.p,
            )]);
        }
    }
    let out = run.run();
    out
}
