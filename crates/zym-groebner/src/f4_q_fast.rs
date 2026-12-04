//! Exact packed-monomial Gröbner engine over `Q`.
//!
//! The generic [`crate::buchberger`] over `QField` works with a `BigVal`
//! rational per coefficient, so every S-polynomial and reduction pays heap
//! allocation for numerators/denominators. For the small ideals the
//! cross-library suite exercises (Katsura-3/4, Cyclic-4) the coefficients fit
//! a machine word by a wide margin, so this module runs the same
//! Buchberger loop with
//!
//! * packed `u64` monomials ([`MonoCtx`]) for comparison, divisibility, `lcm`
//!   and monomial multiplication;
//! * **primitive integer polynomials** in `i128` (`gcd = 1`, positive leading
//!   coefficient), so a reduction is a fraction-free integer combination;
//! * one content normalisation per insertion/remainder instead of a rational
//!   GCD per operation.
//!
//! Out-of-shape inputs (more than eight variables or an exponent above 255)
//! make the entry point return `None` and the generic `QField` Buchberger
//! runs; coefficients that overflow `i128` promote to `Integer` instead of
//! failing. The reduced basis is therefore never approximated: the untraced
//! loop is certified by Buchberger's theorem itself, and the optional tracer
//! is certified by the explicit check described below.
//!
//! ## Certification
//!
//! The untraced loop processes every non-trivial pair, so Buchberger's theorem
//! (with the product and chain criteria already implemented) certifies its
//! output directly.
//!
//! The optional one-prime tracer (§ below) *skips* pairs, which is only sound
//! under an explicit certificate. That certificate is checked over `Z` (and
//! therefore over `Q`, because fraction-free reduction is reduction over `Q`
//! up to a non-zero rational unit):
//!
//! 1. every input generator reduces to zero modulo the basis — so the input
//!    ideal is contained in the ideal of the basis;
//! 2. every S-polynomial of the basis reduces to zero — Buchberger's
//!    criterion, so the basis is a Gröbner basis of its own ideal;
//! 3. by construction every basis element is an integer combination of
//!    earlier rows, so the basis ideal is contained in the input ideal.
//!
//! Together 1–3 prove that the basis is a Gröbner basis of the input ideal,
//! and interreducing it yields the unique reduced basis. A failed certificate
//! discards the traced result and the untraced run takes over.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use foldhash::fast::FixedState;
use hashbrown::HashSet;
use malachite_base::num::arithmetic::traits::{Gcd, UnsignedAbs};
use malachite_nz::integer::Integer;

use crate::f4_fast::{add_mod, sub_mod, Mod, Mono, MonoCtx};
use crate::monomial::MonomialOrder;
use crate::poly::{Poly, QField};
use zym_core::BigVal;

type FastSet<T> = HashSet<T, FixedState>;

/// Integer coefficient that starts inline and promotes to an arbitrary
/// precision integer only when a checked `i128` operation overflows.
///
/// The fixtures this engine targets (Katsura-3, Cyclic-4) keep most rows
/// inline; the promoted rows pay `malachite` arithmetic but keep the packed
/// monomials, the fraction-free reduction and the primitive normalisation of
/// the inline path.
#[derive(Clone, Debug, PartialEq, Eq)]
enum QInt {
    Small(i128),
    Big(Integer),
}

impl QInt {
    #[inline]
    fn zero() -> Self {
        QInt::Small(0)
    }

    #[inline]
    fn from_integer(v: Integer) -> Self {
        match i128::try_from(&v) {
            Ok(s) => QInt::Small(s),
            Err(_) => QInt::Big(v),
        }
    }

    #[inline]
    fn is_zero(&self) -> bool {
        match self {
            QInt::Small(v) => *v == 0,
            QInt::Big(v) => *v == 0,
        }
    }

    #[inline]
    fn is_negative(&self) -> bool {
        match self {
            QInt::Small(v) => *v < 0,
            QInt::Big(v) => *v < 0,
        }
    }

    fn to_integer(&self) -> Integer {
        match self {
            QInt::Small(v) => Integer::from(*v),
            QInt::Big(v) => v.clone(),
        }
    }

    fn add(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (QInt::Small(a), QInt::Small(b)) => match a.checked_add(*b) {
                Some(v) => Some(QInt::Small(v)),
                None => Some(QInt::Big(Integer::from(*a) + Integer::from(*b))),
            },
            _ => Some(QInt::Big(self.to_integer() + other.to_integer())),
        }
    }

    fn sub(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (QInt::Small(a), QInt::Small(b)) => match a.checked_sub(*b) {
                Some(v) => Some(QInt::Small(v)),
                None => Some(QInt::Big(Integer::from(*a) - Integer::from(*b))),
            },
            _ => Some(QInt::Big(self.to_integer() - other.to_integer())),
        }
    }

    fn mul(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (QInt::Small(a), QInt::Small(b)) => match a.checked_mul(*b) {
                Some(v) => Some(QInt::Small(v)),
                None => Some(QInt::Big(Integer::from(*a) * Integer::from(*b))),
            },
            _ => Some(QInt::Big(self.to_integer() * other.to_integer())),
        }
    }

    fn neg(&self) -> Self {
        match self {
            QInt::Small(v) => QInt::Small(-*v),
            QInt::Big(v) => QInt::Big(-v.clone()),
        }
    }

    /// `gcd(|a|, |b|)`; both inline stays inline.
    fn gcd(a: &Self, b: &Self) -> Self {
        match (a, b) {
            (QInt::Small(x), QInt::Small(y)) => QInt::Small(gcd_i128(*x, *y)),
            _ => {
                let g = a
                    .to_integer()
                    .unsigned_abs()
                    .gcd(b.to_integer().unsigned_abs());
                QInt::Big(Integer::from(g))
            }
        }
    }

    /// Exact division; `None` when `d` does not divide `self`.
    fn div_exact(&self, d: &Self) -> Option<Self> {
        match (self, d) {
            (QInt::Small(a), QInt::Small(b)) => {
                if *b == 0 || a % b != 0 {
                    return None;
                }
                Some(QInt::Small(a / b))
            }
            _ => {
                let (a, b) = (self.to_integer(), d.to_integer());
                if b == 0 {
                    return None;
                }
                let (q, r) = (a.clone() / b.clone(), a % b);
                if r != 0 {
                    return None;
                }
                Some(QInt::from_integer(q))
            }
        }
    }

    fn greater_than_one(&self) -> bool {
        match self {
            QInt::Small(v) => *v > 1,
            QInt::Big(v) => *v > 1,
        }
    }
}

/// A primitive integer polynomial with packed monomials, sorted by descending
/// monomial order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ZPoly {
    terms: Vec<(Mono, QInt)>,
}

impl ZPoly {
    fn lt(&self) -> Option<(Mono, QInt)> {
        self.terms.first().cloned()
    }

    fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    fn degree(&self, ctx: &MonoCtx) -> u64 {
        self.terms
            .iter()
            .map(|&(m, _)| ctx.degree(m) as u64)
            .max()
            .unwrap_or(0)
    }
}

fn int_gcd(a: &Integer, b: &Integer) -> Integer {
    Integer::from(a.clone().unsigned_abs().gcd(b.clone().unsigned_abs()))
}

fn gcd_i128(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a as i128
}

/// Sorts, combines equal monomials, drops zeros, divides by the content and
/// fixes the sign of the leading coefficient.
fn zprimitive(mut terms: Vec<(Mono, QInt)>, ctx: &MonoCtx) -> Option<ZPoly> {
    if terms.is_empty() {
        return Some(ZPoly { terms });
    }
    if terms.len() > 1 {
        terms.zym_stable_by(|a, b| ctx.cmp(b.0, a.0));
    }
    let mut out: Vec<(Mono, QInt)> = Vec::with_capacity(terms.len());
    for (m, c) in terms {
        if let Some(last) = out.last_mut() {
            if last.0 == m {
                last.1 = last.1.add(&c)?;
                continue;
            }
        }
        out.push((m, c));
    }
    out.retain(|(_, c)| !c.is_zero());
    if out.is_empty() {
        return Some(ZPoly { terms: out });
    }
    let mut g = QInt::zero();
    for (_, c) in out.iter() {
        g = QInt::gcd(&g, c);
        if matches!(&g, QInt::Small(1)) {
            break;
        }
    }
    if g.greater_than_one() {
        for t in out.iter_mut() {
            t.1 = t.1.div_exact(&g)?;
        }
    }
    if out[0].1.is_negative() {
        for t in out.iter_mut() {
            t.1 = t.1.neg();
        }
    }
    Some(ZPoly { terms: out })
}

fn zpoly_from_q(p: &Poly<QField>, ctx: &MonoCtx) -> Option<ZPoly> {
    let one = Integer::from(1u32);
    let mut l = one.clone();
    for t in p.terms.iter() {
        let d = &t.coeff.den;
        if *d != one {
            l = (&l / int_gcd(&l, d)) * d;
        }
    }
    let mut terms = Vec::with_capacity(p.terms.len());
    for t in p.terms.iter() {
        let scale = &l / &t.coeff.den;
        let num = &t.coeff.num * scale;
        let c = QInt::from_integer(num);
        let m = ctx.pack(&t.exp)?;
        if !c.is_zero() {
            terms.push((m, c));
        }
    }
    zprimitive(terms, ctx)
}

fn zpoly_to_q(
    z: &ZPoly,
    ctx: &MonoCtx,
    nvars: usize,
    order: MonomialOrder,
) -> Option<Poly<QField>> {
    let lead_int = z.terms.first()?.1.to_integer();
    let mut terms = Vec::with_capacity(z.terms.len());
    for (m, c) in z.terms.iter() {
        let num = c.to_integer();
        let coeff = BigVal::from_parts(num, lead_int.clone())?;
        terms.push((ctx.unpack(*m), coeff));
    }
    Some(Poly::from_terms(nvars, order, QField, terms))
}

/// `f - (c/lc_g)·mono·g`, computed fraction-free as
/// `lc_g·f - c·mono·g` and then re-primitivised. The result differs from the
/// rational reduction only by a positive rational unit, which is exactly what
/// the primitive representation allows.
fn zpoly_reduce(f: &ZPoly, basis: &[ZPoly], skip: Option<usize>, ctx: &MonoCtx) -> Option<ZPoly> {
    if f.is_zero() {
        return Some(ZPoly { terms: Vec::new() });
    }
    let mut cur = f.terms.clone();
    let mut rem: Vec<(Mono, QInt)> = Vec::with_capacity(cur.len());
    let mut next: Vec<(Mono, QInt)> = Vec::with_capacity(cur.len());
    let mut head = 0usize;
    while head < cur.len() {
        let (m, c) = cur[head].clone();
        let mut hit = None;
        for (gi, g) in basis.iter().enumerate() {
            if Some(gi) == skip {
                continue;
            }
            let Some((lm, lc)) = g.lt() else { continue };
            if ctx.divides(lm, m) {
                hit = Some((g, ctx.quotient(m, lm), lc));
                break;
            }
        }
        match hit {
            None => {
                rem.push((m, c));
                head += 1;
            }
            Some((g, q, lc)) => {
                // `lc·cur - c·q·g`, merged in one pass. The leading terms
                // cancel exactly, so the new leading monomial is smaller.
                next.clear();
                let tail = &cur[head..];
                let mut i = 0usize;
                let mut j = 0usize;
                while i < tail.len() && j < g.terms.len() {
                    let (gm, gc) = (&g.terms[j].0, &g.terms[j].1);
                    let qgm = ctx.mul(*gm, q)?;
                    let rcoef = c.mul(gc)?;
                    match ctx.cmp(tail[i].0, qgm) {
                        std::cmp::Ordering::Greater => {
                            next.push((tail[i].0, tail[i].1.mul(&lc)?));
                            i += 1;
                        }
                        std::cmp::Ordering::Less => {
                            next.push((qgm, rcoef.neg()));
                            j += 1;
                        }
                        std::cmp::Ordering::Equal => {
                            let l = tail[i].1.mul(&lc)?.sub(&rcoef)?;
                            if !l.is_zero() {
                                next.push((qgm, l));
                            }
                            i += 1;
                            j += 1;
                        }
                    }
                }
                while i < tail.len() {
                    next.push((tail[i].0, tail[i].1.mul(&lc)?));
                    i += 1;
                }
                while j < g.terms.len() {
                    let (gm, gc) = (&g.terms[j].0, &g.terms[j].1);
                    let qgm = ctx.mul(*gm, q)?;
                    next.push((qgm, c.mul(gc)?.neg()));
                    j += 1;
                }
                std::mem::swap(&mut cur, &mut next);
                // The whole remainder was scaled by `lc`, including the terms
                // already moved aside; they must stay part of the same
                // polynomial.
                for t in rem.iter_mut() {
                    t.1 = t.1.mul(&lc)?;
                }
                head = 0;
            }
        }
    }
    zprimitive(std::mem::take(&mut rem), ctx)
}

fn zpoly_spoly(f: &ZPoly, g: &ZPoly, ctx: &MonoCtx) -> Option<ZPoly> {
    let (Some((mf, cf)), Some((mg, cg))) = (f.lt(), g.lt()) else {
        return Some(ZPoly { terms: Vec::new() });
    };
    let l = ctx.lcm(mf, mg);
    let qf = ctx.quotient(l, mf);
    let qg = ctx.quotient(l, mg);
    let mut terms = Vec::with_capacity(f.terms.len() + g.terms.len());
    for (m, c) in f.terms.iter() {
        terms.push((ctx.mul(*m, qf)?, c.mul(&cg)?));
    }
    for (m, c) in g.terms.iter() {
        terms.push((ctx.mul(*m, qg)?, c.mul(&cf)?.neg()));
    }
    zprimitive(terms, ctx)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ZPair {
    sugar: u64,
    lcm_deg: u32,
    lcm: Mono,
    i: usize,
    j: usize,
}

impl PartialOrd for ZPair {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ZPair {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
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

struct ZBuchberger {
    ctx: MonoCtx,
    basis: Vec<ZPoly>,
    sugars: Vec<u64>,
    pending: BinaryHeap<Reverse<ZPair>>,
    zero_pairs: FastSet<(usize, usize)>,
    /// Zero-reducing pairs from the one-prime tracer; `None` runs untraced.
    trace: Option<FastSet<TraceKey>>,
    /// Pairs the tracer skipped (certification is required when non-zero).
    skipped: usize,
}

impl ZBuchberger {
    fn new(ctx: MonoCtx) -> Self {
        Self {
            ctx,
            basis: Vec::new(),
            sugars: Vec::new(),
            pending: BinaryHeap::new(),
            zero_pairs: HashSet::with_hasher(FixedState::default()),
            trace: None,
            skipped: 0,
        }
    }

    fn chain_is_zero(&self, i: usize, j: usize, l: Mono) -> bool {
        for k in 0..self.basis.len() {
            if k == i || k == j {
                continue;
            }
            let Some((lm, _)) = self.basis[k].lt() else {
                continue;
            };
            if !self.ctx.divides(lm, l) {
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
        let lmi = self.basis[idx].lt().expect("non-zero basis").0;
        for k in 0..idx {
            let lmk = self.basis[k].lt().expect("non-zero basis").0;
            let l = self.ctx.lcm(lmk, lmi);
            let key = pair_key(k, idx);
            if self.ctx.divide_coprime(lmk, lmi) || self.chain_is_zero(k, idx, l) {
                self.zero_pairs.insert(key);
                continue;
            }
            let sugar = self.sugars[k]
                .max(self.sugars[idx])
                .max(self.ctx.degree(l) as u64);
            self.pending.push(Reverse(ZPair {
                sugar,
                lcm_deg: self.ctx.degree(l),
                lcm: l,
                i: k,
                j: idx,
            }));
        }
    }

    fn insert(&mut self, mut h: ZPoly) -> Option<()> {
        h = zpoly_reduce(&h, &self.basis, None, &self.ctx)?;
        if h.is_zero() {
            return Some(());
        }
        let idx = self.basis.len();
        let sugar = h.degree(&self.ctx);
        self.basis.push(h);
        self.sugars.push(sugar);
        self.add_pairs(idx);
        Some(())
    }

    fn run(mut self) -> Option<(Vec<ZPoly>, usize)> {
        while let Some(Reverse(pair)) = self.pending.pop() {
            let key = pair_key(pair.i, pair.j);
            if self.zero_pairs.contains(&key) {
                continue;
            }
            if self.chain_is_zero(pair.i, pair.j, pair.lcm) {
                self.zero_pairs.insert(key);
                continue;
            }
            if let Some(trace) = &self.trace {
                let (lmf, _) = self.basis[pair.i].lt().expect("non-zero basis");
                let (lmg, _) = self.basis[pair.j].lt().expect("non-zero basis");
                if trace.contains(&trace_key(lmf, lmg, pair.lcm)) {
                    self.zero_pairs.insert(key);
                    self.skipped += 1;
                    continue;
                }
            }
            qbump(|s| &mut s.pairs);
            let t_s = qnow();
            let s = zpoly_spoly(&self.basis[pair.i], &self.basis[pair.j], &self.ctx)?;
            qadd(|t| &mut t.spoly_ns, t_s);
            if s.is_zero() {
                self.zero_pairs.insert(key);
                qbump(|t| &mut t.zero_pairs);
                continue;
            }
            let t_r = qnow();
            let r = zpoly_reduce(&s, &self.basis, None, &self.ctx)?;
            qadd(|t| &mut t.reduce_ns, t_r);
            qbump(|t| &mut t.reduce_calls);
            if r.is_zero() {
                self.zero_pairs.insert(key);
                qbump(|t| &mut t.zero_pairs);
                continue;
            }
            if r.terms.len() == 1 && r.terms[0].0 == 0 {
                // Non-zero constant: the ideal is the whole ring.
                return Some((vec![r], self.skipped));
            }
            self.insert(r)?;
        }
        Some((zinterreduce(self.basis, &self.ctx)?, self.skipped))
    }
}

fn zinterreduce(mut basis: Vec<ZPoly>, ctx: &MonoCtx) -> Option<Vec<ZPoly>> {
    basis.retain(|p| !p.is_zero());
    let mut changed = true;
    while changed {
        changed = false;
        let mut next: Vec<ZPoly> = Vec::with_capacity(basis.len());
        for i in 0..basis.len() {
            let r = zpoly_reduce(&basis[i], &basis, Some(i), ctx)?;
            if r.is_zero() {
                changed = true;
                continue;
            }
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
    basis.zym_stable_by(|a, b| {
        let am = a.lt().map(|t| t.0).unwrap_or(0);
        let bm = b.lt().map(|t| t.0).unwrap_or(0);
        ctx.cmp(am, bm)
    });
    Some(basis)
}

/// Buchberger certificate: the generators lie in the basis ideal and every
/// S-polynomial of the basis reduces to zero.
fn certify(gens: &[ZPoly], basis: &[ZPoly], ctx: &MonoCtx) -> Option<bool> {
    for g in gens {
        let r = zpoly_reduce(g, basis, None, ctx)?;
        if !r.is_zero() {
            return Some(false);
        }
    }
    for i in 0..basis.len() {
        for j in (i + 1)..basis.len() {
            let s = zpoly_spoly(&basis[i], &basis[j], ctx)?;
            if s.is_zero() {
                continue;
            }
            let r = zpoly_reduce(&s, basis, None, ctx)?;
            if !r.is_zero() {
                return Some(false);
            }
        }
    }
    Some(true)
}

// ----------------------------------------------------------------------
// One-prime tracer
// ----------------------------------------------------------------------
//
// The exact engine processes every non-trivial pair even when its S-polynomial
// reduces to zero. A single modular run of the same algorithm identifies the
// zero-reducing pairs by their leading monomials, so the exact run can skip
// them. This is a *pruning hint only*: the traced run must still be certified
// (all S-polynomials of the result reduce to zero) and falls back to the
// untraced run — and then to the generic `QField` Buchberger — if the
// certificate fails. See the module docs for the soundness argument.

type TraceKey = (Mono, Mono, Mono);

fn trace_key(a: Mono, b: Mono, l: Mono) -> TraceKey {
    if a <= b {
        (a, b, l)
    } else {
        (b, a, l)
    }
}

struct FpBuchberger {
    ctx: MonoCtx,
    m: Mod,
    basis: Vec<Vec<(Mono, u64)>>,
    sugars: Vec<u64>,
    pending: BinaryHeap<Reverse<ZPair>>,
    zero_pairs: FastSet<(usize, usize)>,
    trace: FastSet<TraceKey>,
}

impl FpBuchberger {
    fn new(ctx: MonoCtx, m: Mod) -> Self {
        Self {
            ctx,
            m,
            basis: Vec::new(),
            sugars: Vec::new(),
            pending: BinaryHeap::new(),
            zero_pairs: HashSet::with_hasher(FixedState::default()),
            trace: HashSet::with_hasher(FixedState::default()),
        }
    }

    fn lt(&self, i: usize) -> (Mono, u64) {
        self.basis[i][0]
    }

    fn chain_is_zero(&self, i: usize, j: usize, l: Mono) -> bool {
        for k in 0..self.basis.len() {
            if k == i || k == j {
                continue;
            }
            let (lm, _) = self.lt(k);
            if self.ctx.divides(lm, l)
                && self.zero_pairs.contains(&pair_key(i, k))
                && self.zero_pairs.contains(&pair_key(k, j))
            {
                return true;
            }
        }
        false
    }

    fn add_pairs(&mut self, idx: usize) {
        let (lmi, _) = self.lt(idx);
        for k in 0..idx {
            let (lmk, _) = self.lt(k);
            let l = self.ctx.lcm(lmk, lmi);
            let key = pair_key(k, idx);
            if self.ctx.divide_coprime(lmk, lmi) || self.chain_is_zero(k, idx, l) {
                self.zero_pairs.insert(key);
                continue;
            }
            let sugar = self.sugars[k]
                .max(self.sugars[idx])
                .max(self.ctx.degree(l) as u64);
            self.pending.push(Reverse(ZPair {
                sugar,
                lcm_deg: self.ctx.degree(l),
                lcm: l,
                i: k,
                j: idx,
            }));
        }
    }

    /// Normalises to a monic row (the modular field allows it, which keeps the
    /// reduction coefficient equal to the current leading coefficient).
    fn monic(&self, mut terms: Vec<(Mono, u64)>) -> Option<Vec<(Mono, u64)>> {
        terms.zym_stable_by(|a, b| self.ctx.cmp(b.0, a.0));
        let mut out: Vec<(Mono, u64)> = Vec::with_capacity(terms.len());
        for (m, c) in terms {
            if let Some(last) = out.last_mut() {
                if last.0 == m {
                    last.1 = add_mod(last.1, c, self.m.p);
                    if last.1 == 0 {
                        out.pop();
                    }
                    continue;
                }
            }
            if c != 0 {
                out.push((m, c));
            }
        }
        let lead = out.first()?.1;
        if lead != 1 {
            let inv = self.m.inv(lead);
            for t in out.iter_mut() {
                t.1 = self.m.mul(t.1, inv);
            }
        }
        Some(out)
    }

    fn reduce(&self, f: &[(Mono, u64)], skip: Option<usize>) -> Option<Vec<(Mono, u64)>> {
        let mut cur = f.to_vec();
        let mut rem = Vec::with_capacity(cur.len());
        let mut next = Vec::with_capacity(cur.len());
        let mut head = 0usize;
        while head < cur.len() {
            let (m, c) = cur[head];
            let mut hit = None;
            for (gi, g) in self.basis.iter().enumerate() {
                if Some(gi) == skip {
                    continue;
                }
                let (lm, lc) = g[0];
                if self.ctx.divides(lm, m) {
                    hit = Some((g, self.ctx.quotient(m, lm), lc));
                    break;
                }
            }
            match hit {
                None => {
                    rem.push((m, c));
                    head += 1;
                }
                Some((g, q, lc)) => {
                    // g is monic, so the coefficient is just `c`; keep the
                    // general scale for safety.
                    next.clear();
                    let scale = if lc == 1 {
                        c
                    } else {
                        self.m.mul(c, self.m.inv(lc))
                    };
                    let tail = &cur[head..];
                    let mut i = 0usize;
                    let mut j = 0usize;
                    while i < tail.len() && j < g.len() {
                        let (gm, gc) = g[j];
                        let qgm = self.ctx.mul(gm, q)?;
                        let rcoef = self.m.mul(scale, gc);
                        match self.ctx.cmp(tail[i].0, qgm) {
                            std::cmp::Ordering::Greater => {
                                next.push(tail[i]);
                                i += 1;
                            }
                            std::cmp::Ordering::Less => {
                                next.push((qgm, sub_mod(0, rcoef, self.m.p)));
                                j += 1;
                            }
                            std::cmp::Ordering::Equal => {
                                let v = sub_mod(tail[i].1, rcoef, self.m.p);
                                if v != 0 {
                                    next.push((qgm, v));
                                }
                                i += 1;
                                j += 1;
                            }
                        }
                    }
                    while i < tail.len() {
                        next.push(tail[i]);
                        i += 1;
                    }
                    while j < g.len() {
                        let (gm, gc) = g[j];
                        let qgm = self.ctx.mul(gm, q)?;
                        next.push((qgm, sub_mod(0, self.m.mul(scale, gc), self.m.p)));
                        j += 1;
                    }
                    std::mem::swap(&mut cur, &mut next);
                    head = 0;
                }
            }
        }
        Some(rem)
    }

    fn run(mut self) -> Option<FastSet<TraceKey>> {
        while let Some(Reverse(pair)) = self.pending.pop() {
            let key = pair_key(pair.i, pair.j);
            if self.zero_pairs.contains(&key) || self.chain_is_zero(pair.i, pair.j, pair.lcm) {
                self.zero_pairs.insert(key);
                continue;
            }
            let (mf, cf) = self.lt(pair.i);
            let (mg, cg) = self.lt(pair.j);
            let qf = self.ctx.quotient(pair.lcm, mf);
            let qg = self.ctx.quotient(pair.lcm, mg);
            let mut terms = Vec::new();
            for &(m, c) in self.basis[pair.i].iter() {
                terms.push((self.ctx.mul(m, qf)?, self.m.mul(c, cg)));
            }
            for &(m, c) in self.basis[pair.j].iter() {
                terms.push((
                    self.ctx.mul(m, qg)?,
                    sub_mod(0, self.m.mul(c, cf), self.m.p),
                ));
            }
            let s = self.monic(terms)?;
            if s.is_empty() {
                self.zero_pairs.insert(key);
                self.trace.insert(trace_key(mf, mg, pair.lcm));
                continue;
            }
            let r = self.reduce(&s, None)?;
            if r.is_empty() {
                self.zero_pairs.insert(key);
                self.trace.insert(trace_key(mf, mg, pair.lcm));
                continue;
            }
            let h = self.monic(r)?;
            let idx = self.basis.len();
            let sugar = self.sugars[pair.i]
                .max(self.sugars[pair.j])
                .max(self.ctx.degree(h[0].0) as u64);
            self.basis.push(h);
            self.sugars.push(sugar);
            self.add_pairs(idx);
        }
        Some(self.trace)
    }
}

/// Runs the same algorithm modulo one 30-bit prime and returns the
/// zero-reducing pairs keyed by their leading monomials.
fn one_prime_trace(zgens: &[ZPoly], ctx: MonoCtx, m: Mod) -> Option<FastSet<TraceKey>> {
    let mut engine = FpBuchberger::new(ctx, m);
    for g in zgens {
        let mut image = Vec::with_capacity(g.terms.len());
        for (mono, c) in g.terms.iter() {
            let v = match c {
                QInt::Small(v) => v.rem_euclid(m.p as i128) as u64,
                QInt::Big(v) => {
                    // Euclidean remainder into [0, p).
                    let p_int = Integer::from(m.p);
                    let mut r = v % &p_int;
                    if r < 0 {
                        r += &p_int;
                    }
                    u64::try_from(&r).ok()?
                }
            };
            image.push((*mono, v));
        }
        let h = engine.monic(image)?;
        if h.is_empty() {
            continue;
        }
        let r = engine.reduce(&h, None)?;
        if r.is_empty() {
            continue;
        }
        let row = engine.monic(r)?;
        let idx = engine.basis.len();
        let sugar = ctx.degree(row[0].0) as u64;
        engine.basis.push(row);
        engine.sugars.push(sugar);
        engine.add_pairs(idx);
    }
    engine.run()
}

/// Reads the canonical `ZYM_QFAST_TRACE` switch, falling back to the legacy
/// `ZYM_QFAST_TRACER` name.
fn qfast_switch() -> Option<std::ffi::OsString> {
    std::env::var_os("ZYM_QFAST_TRACE").or_else(|| std::env::var_os("ZYM_QFAST_TRACER"))
}

/// Whether the traced pruning is enabled (`ZYM_QFAST_TRACE=1`); the traced
/// path is a measured-optional optimization, see the sprint report.
fn tracer_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| qfast_switch().map(|v| v != "0").unwrap_or(false))
}

/// Exact fast path for [`crate::buchberger::groebner_basis_q`]. Returns
/// `None` when the input is outside the packed shape or a coefficient
/// operation cannot be represented; the caller then runs the generic
/// `QField` Buchberger. The untraced default is certified by Buchberger's
/// theorem itself; the optional tracer adds its own certificate and falls
/// back to the untraced result when it fails.
fn qtrace(msg: &str) {
    if qfast_switch().is_some() {
        eprintln!("qfast: {msg}");
    }
}

fn qstats_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| qfast_switch().is_some())
}

#[derive(Default, Clone, Copy)]
struct QStats {
    pairs: u64,
    zero_pairs: u64,
    spoly_ns: u128,
    reduce_ns: u128,
    reduce_calls: u64,
    certify_ns: u128,
    convert_ns: u128,
}

thread_local! {
    static QSTATS: std::cell::RefCell<QStats> = const {
        std::cell::RefCell::new(QStats {
            pairs: 0,
            zero_pairs: 0,
            spoly_ns: 0,
            reduce_ns: 0,
            reduce_calls: 0,
            certify_ns: 0,
            convert_ns: 0,
        })
    };
}

#[inline]
fn qnow() -> Option<std::time::Instant> {
    if qstats_on() {
        Some(std::time::Instant::now())
    } else {
        None
    }
}

fn qadd(which: fn(&mut QStats) -> &mut u128, t: Option<std::time::Instant>) {
    if let Some(t) = t {
        QSTATS.with(|s| *which(&mut s.borrow_mut()) += t.elapsed().as_nanos());
    }
}

fn qbump(which: fn(&mut QStats) -> &mut u64) {
    if qstats_on() {
        QSTATS.with(|s| *which(&mut s.borrow_mut()) += 1);
    }
}

fn qdump() {
    if !qstats_on() {
        return;
    }
    QSTATS.with(|s| {
        let s = s.borrow();
        eprintln!(
            "qfast stats: pairs={} zero={} reduce_calls={} spoly={}ns reduce={}ns \
             certify={}ns convert={}ns",
            s.pairs,
            s.zero_pairs,
            s.reduce_calls,
            s.spoly_ns,
            s.reduce_ns,
            s.certify_ns,
            s.convert_ns
        );
    });
}

pub(crate) fn try_groebner_q_fast(gens: &[Poly<QField>]) -> Option<Vec<Poly<QField>>> {
    try_groebner_q_fast_impl(gens, tracer_enabled().then_some(998_244_353))
}

/// `trace_prime` selects the one-prime tracer (and with it the mandatory
/// certificate); `None` runs the plain exact Buchberger loop.
fn try_groebner_q_fast_impl(
    gens: &[Poly<QField>],
    trace_prime: Option<u64>,
) -> Option<Vec<Poly<QField>>> {
    let Some(first) = gens.first() else {
        return Some(Vec::new());
    };
    let Some(ctx) = MonoCtx::new(first.nvars, first.order) else {
        qtrace("declined: monomial shape");
        return None;
    };
    let mut zgens = Vec::with_capacity(gens.len());
    for g in gens {
        if g.nvars != first.nvars || g.order != first.order {
            qtrace("declined: mixed shape");
            return None;
        }
        let Some(z) = zpoly_from_q(g, &ctx) else {
            qtrace("declined: exponent does not pack; generic path");
            return None;
        };
        zgens.push(z);
    }
    let run_untraced = |gens: &[ZPoly]| -> Option<(Vec<ZPoly>, usize)> {
        let mut engine = ZBuchberger::new(ctx);
        for g in gens.iter() {
            let r = zpoly_reduce(g, &engine.basis, None, &ctx)?;
            if r.terms.len() == 1 && r.terms[0].0 == 0 {
                return Some((vec![r], 0));
            }
            engine.insert(r)?;
        }
        let (basis, skipped) = engine.run()?;
        Some((basis, skipped))
    };

    // Default: the plain Buchberger loop with the sound product/chain
    // criteria. Buchberger's theorem certifies the result, so no extra pass is
    // needed.
    let (basis, skipped) = match run_untraced(&zgens) {
        Some(v) => v,
        None => {
            qtrace("declined: coefficient overflow during the loop");
            return None;
        }
    };

    // Optional one-prime pruning: skip the pairs the modular run saw reduce to
    // zero. A skipped pair is illegal unless the result is certified, so the
    // traced run pays the full certificate and falls back to the untraced
    // basis when it fails.
    let basis = if trace_prime.is_some() && skipped == 0 {
        let traced = trace_prime
            .and_then(Mod::new)
            .and_then(|m| one_prime_trace(&zgens, ctx, m))
            .and_then(|trace| {
                let mut engine = ZBuchberger::new(ctx);
                engine.trace = Some(trace);
                for g in zgens.iter() {
                    let r = zpoly_reduce(g, &engine.basis, None, &ctx)?;
                    if r.terms.len() == 1 && r.terms[0].0 == 0 {
                        return Some(vec![r]);
                    }
                    engine.insert(r)?;
                }
                let (basis, skipped) = engine.run()?;
                if skipped == 0 {
                    return Some(basis);
                }
                let t_c = qnow();
                let certified = certify(&zgens, &basis, &ctx);
                qadd(|s| &mut s.certify_ns, t_c);
                qtrace(&format!(
                    "tracer: pairs_skipped={skipped} basis={} certified={certified:?}",
                    basis.len()
                ));
                match certified {
                    Some(true) => Some(basis),
                    _ => {
                        qtrace("tracer: certificate failed, falling back to untraced");
                        None
                    }
                }
            });
        match traced {
            Some(b) => b,
            None => basis,
        }
    } else {
        basis
    };

    let t_conv = qnow();
    let mut out = Vec::with_capacity(basis.len());
    for z in basis.iter() {
        out.push(zpoly_to_q(z, &ctx, first.nvars, first.order)?);
    }
    Poly::canonicalize_basis(&mut out);
    qadd(|s| &mut s.convert_ns, t_conv);
    qdump();
    Some(out)
}

use zym_core::sort::ZymSort;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::buchberger::buchberger;

    fn int_poly(nvars: usize, terms: &[(Vec<u32>, i64)]) -> Poly<QField> {
        Poly::from_terms(
            nvars,
            MonomialOrder::GRevLex,
            QField,
            terms
                .iter()
                .map(|(e, c)| (e.clone(), BigVal::from_i64(*c)))
                .collect(),
        )
    }

    fn canonical(mut basis: Vec<Poly<QField>>) -> Vec<Poly<QField>> {
        Poly::canonicalize_basis(&mut basis);
        basis
    }

    /// Every path (untraced, lucky-prime traced, deliberately unlucky traced)
    /// must return exactly the generic Buchberger basis.
    fn assert_all_paths(gens: &[Poly<QField>], label: &str) {
        let reference = canonical(buchberger(gens));
        let plain = try_groebner_q_fast_impl(gens, None).expect("plain fast path");
        assert_eq!(canonical(plain), reference, "{label}: untraced");
        let traced = try_groebner_q_fast_impl(gens, Some(998_244_353))
            .expect("traced fast path falls back, never fails");
        assert_eq!(canonical(traced), reference, "{label}: traced (lucky)");
        for p in [2u64, 3, 5] {
            let unlucky = try_groebner_q_fast_impl(gens, Some(p))
                .expect("unlucky tracer must fall back to the untraced run");
            assert_eq!(canonical(unlucky), reference, "{label}: traced (p={p})");
        }
    }

    #[test]
    fn fast_q_matches_buchberger_on_fixtures() {
        // Twisted cubic: (x^2 - y, y^2 - xz, z^2 - yw) in 3 variables with w=1.
        let twisted = vec![
            int_poly(3, &[(vec![2, 0, 0], 1), (vec![0, 1, 0], -1)]),
            int_poly(3, &[(vec![0, 2, 0], 1), (vec![1, 0, 1], -1)]),
            int_poly(3, &[(vec![0, 0, 2], 1), (vec![0, 1, 0], -1)]),
        ];
        assert_all_paths(&twisted, "twisted cubic");

        // Circle and hyperbola: x^2 + y^2 - 1, x^2 - y^2 - 1/2 (cleared to 2x^2 - 2y^2 - 1).
        let circle = vec![
            int_poly(2, &[(vec![2, 0], 1), (vec![0, 2], 1), (vec![0, 0], -1)]),
            int_poly(2, &[(vec![2, 0], 2), (vec![0, 2], -2), (vec![0, 0], -1)]),
        ];
        assert_all_paths(&circle, "circle-hyperbola");

        // Katsura-3 / Katsura-4 (4 / 5 variables), same fixtures as the
        // cross-library suite.
        assert_all_paths(&katsura_q(3), "katsura-3");
        assert_all_paths(&katsura_q(4), "katsura-4");
        // Cyclic-4.
        assert_all_paths(&cyclic_q(4), "cyclic-4");
    }

    fn katsura_q(n: usize) -> Vec<Poly<QField>> {
        let nv = n + 1;
        let mut out = Vec::new();
        let mut terms = vec![(vec![0u32; nv], -1i64)];
        for i in 0..nv {
            let mut ex = vec![0u32; nv];
            ex[i] = 1;
            terms.push((ex, if i == 0 { 1 } else { 2 }));
        }
        out.push(int_poly(nv, &terms));
        for i in 0..n {
            let mut acc: Vec<(Vec<u32>, i64)> = vec![(vec![0u32; nv], 0)];
            for j in -(n as i64)..=(n as i64) {
                let a = j.unsigned_abs() as usize;
                let d = i as i64 - j;
                let b = d.unsigned_abs() as usize;
                if a > n || b > n {
                    continue;
                }
                let mut ex = vec![0u32; nv];
                ex[a] += 1;
                ex[b] += 1;
                if let Some(slot) = acc.iter_mut().find(|(e, _)| *e == ex) {
                    slot.1 += 1;
                } else {
                    acc.push((ex, 1));
                }
            }
            let mut ex = vec![0u32; nv];
            ex[i] = 1;
            acc.push((ex, -1));
            out.push(int_poly(nv, &acc));
        }
        out
    }

    fn cyclic_q(n: usize) -> Vec<Poly<QField>> {
        let mut out = Vec::new();
        for d in 1..=n {
            let mut terms = Vec::new();
            for start in 0..n {
                let mut ex = vec![0u32; n];
                for k in 0..d {
                    ex[(start + k) % n] = 1;
                }
                terms.push((ex, 1i64));
            }
            if d == n {
                terms = vec![(vec![1u32; n], 1), (vec![0u32; n], -1)];
            }
            out.push(int_poly(n, &terms));
        }
        out
    }

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }

        fn range(&mut self, lo: i64, hi: i64) -> i64 {
            lo + (self.next() % (hi - lo + 1) as u64) as i64
        }
    }

    #[test]
    fn fast_q_matches_buchberger_on_random_ideals() {
        let mut rng = Lcg(0x51D2_2026_1124);
        for case in 0..30 {
            let nvars = if case % 2 == 0 { 3 } else { 4 };
            let ngens = 3 + (rng.next() % 2) as usize;
            let mut gens = Vec::with_capacity(ngens);
            for _ in 0..ngens {
                let mut terms = Vec::new();
                for _ in 0..(2 + rng.next() % 3) {
                    let mut exp = vec![0u32; nvars];
                    let total = 1 + rng.next() % 2;
                    for _ in 0..total {
                        let v = (rng.next() % nvars as u64) as usize;
                        exp[v] += 1;
                    }
                    let c = rng.range(-4, 4);
                    if c != 0 {
                        terms.push((exp, c));
                    }
                }
                if terms.is_empty() {
                    terms.push((vec![0u32; nvars], 1));
                }
                gens.push(int_poly(nvars, &terms));
            }
            assert_all_paths(&gens, &format!("random case {case}"));
        }
    }
}
