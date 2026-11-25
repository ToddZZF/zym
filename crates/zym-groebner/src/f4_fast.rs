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
use std::collections::BinaryHeap;

use foldhash::fast::FixedState;
use hashbrown::{HashMap, HashSet};

type FastSet<T> = HashSet<T, FixedState>;
type FastMap<K, V> = HashMap<K, V, FixedState>;

#[inline]
fn fast_set<T>() -> FastSet<T> {
    FastSet::with_hasher(FixedState::default())
}

#[inline]
fn fast_map_with_capacity<K, V>(cap: usize) -> FastMap<K, V> {
    FastMap::with_capacity_and_hasher(cap, FixedState::default())
}

/// Word-sized modular arithmetic for `p < 2^32`.
///
/// `a * b < 2^64` there, so one Barrett fold ([`Mod::reduce`]) replaces the
/// `__umodti3` 128-bit remainder the inner loops used to pay per entry;
/// [`Mod::mul_shoup`] then reuses the precomputed quotient for a fixed
/// multiplier.
#[derive(Clone, Copy)]
pub(crate) struct Mod {
    pub(crate) p: u64,
    /// `floor(2^64 / p)`.
    inv64: u64,
}

impl Mod {
    #[inline]
    pub(crate) fn new(p: u64) -> Option<Self> {
        if p < 2 || p >= (1u64 << 32) {
            return None;
        }
        Some(Self {
            p,
            inv64: ((1u128 << 64) / (p as u128)) as u64,
        })
    }

    /// Barrett reduction of a product below `2^64` into `[0, p)`.
    #[inline(always)]
    pub(crate) fn reduce(self, w: u64) -> u64 {
        let q = (((w as u128) * (self.inv64 as u128)) >> 64) as u64;
        let r = w.wrapping_sub(q.wrapping_mul(self.p));
        if r >= self.p {
            r - self.p
        } else {
            r
        }
    }

    #[inline(always)]
    pub(crate) fn mul(self, a: u64, b: u64) -> u64 {
        debug_assert!(a < self.p && b < self.p);
        self.reduce(a * b)
    }

    /// `floor(w * 2^64 / p)` for [`Mod::mul_shoup`].
    #[inline]
    fn precomp(self, w: u64) -> u64 {
        (((w as u128) << 64) / (self.p as u128)) as u64
    }

    /// Modular exponentiation over [`Mod::mul`] (no 128-bit remainder).
    #[inline]
    pub(crate) fn pow(self, mut base: u64, mut exp: u64) -> u64 {
        base %= self.p;
        let mut acc = 1u64 % self.p;
        while exp > 0 {
            if exp & 1 == 1 {
                acc = self.mul(acc, base);
            }
            base = self.mul(base, base);
            exp >>= 1;
        }
        acc
    }

    #[inline]
    pub(crate) fn inv(self, a: u64) -> u64 {
        debug_assert!(a != 0);
        self.pow(a, self.p - 2)
    }

    /// Shoup multiplication by a fixed `w`; one 128x64 multiply for the
    /// quotient estimate plus the exact product, no division.
    #[inline(always)]
    fn mul_shoup(self, x: u64, w: u64, w_precomp: u64) -> u64 {
        debug_assert!(x < self.p && w < self.p);
        let q = ((w_precomp as u128) * (x as u128)) >> 64;
        let prod = (w as u128) * (x as u128);
        let mut r = prod - q * (self.p as u128);
        if r >= self.p as u128 {
            r -= self.p as u128;
        }
        r as u64
    }
}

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
            // Reverse-lex on the packed bytes *is* a numeric comparison: the
            // highest packed byte is the last variable, so the larger packed
            // word is the smaller grevlex monomial.
            MonomialOrder::GRevLex => match self.degree(a).cmp(&self.degree(b)) {
                Ordering::Equal => b.cmp(&a),
                other => other,
            },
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
        // Byte-wise `a <= b` via the SWAR borrow trick: a byte of `b - a`
        // borrowed exactly when `a`'s byte is larger.
        let d = b.wrapping_sub(a);
        let borrow = ((!b & a) | ((!b | a) & d)) & 0x8080_8080_8080_8080;
        if borrow != 0 {
            return false;
        }
        // Bytes above `n` are zero in both, so the trick above is exact for
        // the packed region; the loop remains as a debug cross-check.
        debug_assert!((0..self.n).all(|i| self.byte(a, i) <= self.byte(b, i)));
        true
    }

    #[inline]
    pub(crate) fn lcm(&self, a: Mono, b: Mono) -> Mono {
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
        // Byte-wise addition with carry detection: a normal 64-bit add already
        // produces the per-byte sums (the carry out of a byte lands in the
        // next byte), and `((a & b) | ((a | b) & !sum)) & 0x80..` flags every
        // byte that overflowed.
        let sum = a.wrapping_add(b);
        let carry = ((a & b) | ((a | b) & !sum)) & 0x8080_8080_8080_8080;
        if carry != 0 {
            return None;
        }
        debug_assert!((0..self.n).all(|i| {
            let s = self.byte(a, i) + self.byte(b, i);
            s <= 0xff && self.byte(sum, i) == s
        }));
        Some(sum)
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
pub(crate) fn add_mod(a: u64, b: u64, p: u64) -> u64 {
    let s = a + b;
    if s >= p {
        s - p
    } else {
        s
    }
}

#[inline]
pub(crate) fn sub_mod(a: u64, b: u64, p: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        a + p - b
    }
}

/// Environment-gated stage accounting (`ZYM_F4F_DEBUG`), read once per
/// process. With the variable unset the only cost is one atomic load per
/// timer site.
fn debug_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("ZYM_F4F_DEBUG").is_some())
}

#[derive(Default, Clone, Copy)]
struct StageStats {
    spoly: u128,
    pre: u128,
    build: u128,
    cblock: u128,
    dblock: u128,
    additions: u128,
    reduce: u128,
    batches: u64,
}

thread_local! {
    static STAGES: std::cell::RefCell<StageStats> = const {
        std::cell::RefCell::new(StageStats {
            spoly: 0,
            pre: 0,
            build: 0,
            cblock: 0,
            dblock: 0,
            additions: 0,
            reduce: 0,
            batches: 0,
        })
    };
}

#[inline]
fn dbg_now() -> Option<std::time::Instant> {
    if debug_on() {
        Some(std::time::Instant::now())
    } else {
        None
    }
}

#[inline]
fn dbg_add(which: fn(&mut StageStats) -> &mut u128, t: Option<std::time::Instant>) {
    if let Some(t) = t {
        STAGES.with(|s| *which(&mut s.borrow_mut()) += t.elapsed().as_nanos());
    }
}

fn dbg_dump() {
    if !debug_on() {
        return;
    }
    STAGES.with(|s| {
        let s = s.borrow();
        eprintln!(
            "f4 stages: batches={} spoly={}ns pre={}ns build={}ns C={}ns D={}ns add={}ns \
             reduce={}ns",
            s.batches, s.spoly, s.pre, s.build, s.cblock, s.dblock, s.additions, s.reduce
        );
    });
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

    fn normalize(&mut self, ctx: &MonoCtx, m: Mod) {
        if self.terms.len() <= 1 {
            if let Some(t) = self.terms.first() {
                if t.c == 0 {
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
                    last.c = add_mod(last.c, t.c, m.p);
                    continue;
                }
            }
            out.push(t);
        }
        out.retain(|t| t.c != 0);
        self.terms = out;
    }

    fn make_monic(&mut self, m: Mod) -> Option<()> {
        let Some(lt) = self.lt() else {
            return Some(());
        };
        if lt.c == 1 {
            return Some(());
        }
        let inv = m.inv(lt.c);
        for t in self.terms.iter_mut() {
            t.c = m.mul(t.c, inv);
        }
        Some(())
    }

    fn mul_monomial(&self, mono: Mono, coeff: u64, ctx: &MonoCtx, m: Mod) -> Option<Self> {
        if coeff == 0 {
            return Some(Self::zero());
        }
        let mut terms = Vec::with_capacity(self.terms.len());
        for t in self.terms.iter() {
            let mm = ctx.mul(t.m, mono)?;
            terms.push(FTerm {
                m: mm,
                c: m.mul(t.c, coeff),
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
        m: Mod,
    ) -> Option<Self> {
        let mut out = Vec::with_capacity(self.terms.len() + g.terms.len());
        let mut i = 0usize;
        let mut j = 0usize;
        while i < self.terms.len() && j < g.terms.len() {
            let t = g.terms[j];
            let gm = ctx.mul(t.m, mono)?;
            let c = sub_mod(0, m.mul(t.c, coeff), m.p);
            match ctx.cmp(self.terms[i].m, gm) {
                Ordering::Greater => {
                    out.push(self.terms[i]);
                    i += 1;
                }
                Ordering::Less => {
                    out.push(FTerm { m: gm, c });
                    j += 1;
                }
                Ordering::Equal => {
                    let sum = add_mod(self.terms[i].c, c, m.p);
                    if sum != 0 {
                        out.push(FTerm { m: gm, c: sum });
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
            let gm = ctx.mul(t.m, mono)?;
            out.push(FTerm {
                m: gm,
                c: sub_mod(0, m.mul(t.c, coeff), m.p),
            });
            j += 1;
        }
        out.retain(|t| t.c != 0);
        Some(Self { terms: out })
    }

    fn sub(&self, other: &FastPoly, ctx: &MonoCtx, m: Mod) -> Option<Self> {
        self.sub_scaled(other, 0u64, 1, ctx, m)
    }

    fn spoly(&self, g: &FastPoly, ctx: &MonoCtx, m: Mod) -> Option<Self> {
        let (Some(a), Some(b)) = (self.lt(), g.lt()) else {
            return Some(Self::zero());
        };
        let l = ctx.lcm(a.m, b.m);
        let mf = ctx.quotient(l, a.m);
        let mg = ctx.quotient(l, b.m);
        // Basis polynomials are monic, so the usual leading-coefficient
        // inversion drops out; keep the general form for safety.
        let cf = if a.c == 1 { 1 } else { m.inv(a.c) };
        let cg = if b.c == 1 { 1 } else { m.inv(b.c) };
        let left = self.mul_monomial(mf, cf, ctx, m)?;
        let right = g.mul_monomial(mg, cg, ctx, m)?;
        left.sub(&right, ctx, m)
    }

    fn reduce_excluding(
        &self,
        basis: &[FastPoly],
        skip: Option<usize>,
        ctx: &MonoCtx,
        m: Mod,
    ) -> Option<Self> {
        if self.is_zero() {
            return Some(Self::zero());
        }
        // Sequential division with a moving head: irreducible leading terms
        // are appended to `rem`, reducible ones are cancelled by merging the
        // scaled basis multiple into `cur`. Two buffers are reused, so a step
        // allocates nothing and the trailing `remove(0)` shift is gone.
        let mut cur: Vec<FTerm> = self.terms.clone();
        let mut next: Vec<FTerm> = Vec::with_capacity(cur.len());
        let mut rem: Vec<FTerm> = Vec::with_capacity(cur.len());
        let mut head = 0usize;
        while head < cur.len() {
            let lt = cur[head];
            let mut hit = None;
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
                        m.mul(lt.c, m.inv(glt.c))
                    };
                    hit = Some((g, mono, coeff));
                    break;
                }
            }
            match hit {
                None => {
                    rem.push(lt);
                    head += 1;
                }
                Some((g, mono, coeff)) => {
                    // cur[head..] - coeff * mono * g, merged in one pass.
                    next.clear();
                    let tail = &cur[head..];
                    let mut i = 0usize;
                    let mut j = 0usize;
                    while i < tail.len() && j < g.terms.len() {
                        let t = g.terms[j];
                        let gm = ctx.mul(t.m, mono)?;
                        let c = sub_mod(0, m.mul(t.c, coeff), m.p);
                        match ctx.cmp(tail[i].m, gm) {
                            Ordering::Greater => {
                                next.push(tail[i]);
                                i += 1;
                            }
                            Ordering::Less => {
                                next.push(FTerm { m: gm, c });
                                j += 1;
                            }
                            Ordering::Equal => {
                                let sum = add_mod(tail[i].c, c, m.p);
                                if sum != 0 {
                                    next.push(FTerm { m: gm, c: sum });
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
                    while j < g.terms.len() {
                        let t = g.terms[j];
                        let gm = ctx.mul(t.m, mono)?;
                        next.push(FTerm {
                            m: gm,
                            c: sub_mod(0, m.mul(t.c, coeff), m.p),
                        });
                        j += 1;
                    }
                    std::mem::swap(&mut cur, &mut next);
                    head = 0;
                }
            }
        }
        cur.clear();
        cur.extend_from_slice(&rem);
        Some(Self { terms: cur })
    }

    fn from_poly(poly: &Poly<FpField>, ctx: &MonoCtx, m: Mod) -> Option<Self> {
        let mut terms = Vec::with_capacity(poly.len());
        for t in poly.terms.iter() {
            let mm = ctx.pack(&t.exp)?;
            terms.push(FTerm {
                m: mm,
                c: t.coeff % m.p,
            });
        }
        let mut out = Self { terms };
        out.normalize(ctx, m);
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
    m: Mod,
    basis: Vec<FastPoly>,
    sugars: Vec<u64>,
    pending: BinaryHeap<Reverse<FastPair>>,
    zero_pairs: FastSet<(usize, usize)>,
}

impl FastF4 {
    fn new(ctx: MonoCtx, m: Mod) -> Self {
        Self {
            ctx,
            m,
            basis: Vec::new(),
            sugars: Vec::new(),
            pending: BinaryHeap::new(),
            zero_pairs: fast_set(),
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
        h = h.reduce_excluding(&self.basis, None, &self.ctx, self.m)?;
        if h.is_zero() {
            return Some(());
        }
        h.make_monic(self.m)?;
        let idx = self.basis.len();
        let sugar = h.degree(&self.ctx);
        self.basis.push(h);
        self.sugars.push(sugar);
        self.add_pairs(idx);
        Some(())
    }

    fn dense_row(&self, row: &FastPoly, col_of: &FastMap<Mono, usize>, nc: usize) -> Vec<u64> {
        let mut v = vec![0u64; nc];
        for t in row.terms.iter() {
            let &c = col_of.get(&t.m).expect("column present");
            v[c] = add_mod(v[c], t.c, self.m.p);
        }
        v
    }

    fn reduce_batch(&mut self, batch: &[FastPair]) -> Option<bool> {
        let t_spoly = dbg_now();
        let mut s_rows: Vec<FastPoly> = Vec::with_capacity(batch.len());
        for pair in batch {
            let s = self.basis[pair.i].spoly(&self.basis[pair.j], &self.ctx, self.m)?;
            if s.is_zero() {
                self.zero_pairs.insert(pair_key(pair.i, pair.j));
            } else {
                s_rows.push(s);
            }
        }
        if dbg_now_enabled(t_spoly) {
            STAGES.with(|s| s.borrow_mut().batches += 1);
        }
        dbg_add(|s| &mut s.spoly, t_spoly);
        if s_rows.is_empty() {
            return Some(false);
        }

        // Symbolic preprocessing: one reducer row per reducible monomial.
        let t_pre = dbg_now();
        let mut columns: FastSet<Mono> = fast_set();
        let mut queue: Vec<Mono> = Vec::new();
        for row in s_rows.iter() {
            for t in row.terms.iter() {
                if columns.insert(t.m) {
                    queue.push(t.m);
                }
            }
        }
        let mut reducers: Vec<FastPoly> = Vec::new();
        while let Some(mono) = queue.pop() {
            let mut chosen = None;
            for g in self.basis.iter() {
                if let Some(lt) = g.lt() {
                    if self.ctx.divides(lt.m, mono) {
                        chosen = Some(g);
                        break;
                    }
                }
            }
            let Some(g) = chosen else { continue };
            let lm = g.lt().expect("chosen non-zero").m;
            let mq = self.ctx.quotient(mono, lm);
            let row = g.mul_monomial(mq, 1, &self.ctx, self.m)?;
            for t in row.terms.iter() {
                if columns.insert(t.m) {
                    queue.push(t.m);
                }
            }
            reducers.push(row);
        }
        dbg_add(|s| &mut s.pre, t_pre);

        let t_build = dbg_now();
        let mut columns: Vec<Mono> = columns.into_iter().collect();
        columns.sort_by(|a, b| self.ctx.cmp(*b, *a));
        let nc = columns.len();
        let mut col_of: FastMap<Mono, usize> = fast_map_with_capacity(nc);
        for (i, &mo) in columns.iter().enumerate() {
            col_of.insert(mo, i);
        }

        // A: reducer rows, every pivot normalised to one. `pivot_last[c]` is
        // the last non-zero column of the pivot row, so the C/D updates stop
        // at the active span instead of sweeping all `nc` columns.
        let mut reducer_pivots: Vec<Option<Vec<u64>>> = vec![None; nc];
        let mut pivot_last: Vec<u32> = vec![0; nc];
        let mut pivot_cols: Vec<u32> = Vec::new();
        for row in reducers.iter() {
            let mut dense = self.dense_row(row, &col_of, nc);
            let Some(pivot) = dense.iter().position(|&v| v != 0) else {
                continue;
            };
            // Reducer rows are monic multiples of monic basis elements, so the
            // pivot is one and no inversion is needed.
            if dense[pivot] != 1 {
                let inv = self.m.inv(dense[pivot]);
                for v in dense[pivot..].iter_mut() {
                    *v = self.m.mul(*v, inv);
                }
            }
            let last = dense.iter().rposition(|&v| v != 0).unwrap_or(pivot);
            reducer_pivots[pivot] = Some(dense);
            pivot_last[pivot] = last as u32;
            pivot_cols.push(pivot as u32);
        }
        pivot_cols.sort_unstable();
        dbg_add(|s| &mut s.build, t_build);

        // B/C: clear every pivot column of the S rows using A, with Shoup
        // multiplication for the row-constant factor and an active span.
        let t_c = dbg_now();
        let mut d_rows: Vec<Vec<u64>> = Vec::with_capacity(s_rows.len());
        for row in s_rows.iter() {
            let mut dense = self.dense_row(row, &col_of, nc);
            let Some(first) = dense.iter().position(|&v| v != 0) else {
                continue;
            };
            let mut last = dense.iter().rposition(|&v| v != 0).expect("non-zero row");
            let start = pivot_cols.partition_point(|&c| (c as usize) < first);
            for &c32 in &pivot_cols[start..] {
                let c = c32 as usize;
                if c > last {
                    break;
                }
                let f = dense[c];
                if f == 0 {
                    continue;
                }
                let pr = reducer_pivots[c].as_ref().expect("pivot column");
                let f_shoup = self.m.precomp(f);
                let pl = pivot_last[c] as usize;
                for j in c..=pl {
                    let v = pr[j];
                    if v != 0 {
                        dense[j] = sub_mod(dense[j], self.m.mul_shoup(v, f, f_shoup), self.m.p);
                    }
                }
                if pl > last {
                    last = pl;
                }
            }
            if dense[first..=last].iter().any(|&v| v != 0) {
                d_rows.push(dense);
            }
        }
        dbg_add(|s| &mut s.cblock, t_c);

        // D: echelonise the non-pivot block.
        let t_d = dbg_now();
        let mut pivots: Vec<Option<Vec<u64>>> = vec![None; nc];
        let mut pivots_last: Vec<u32> = vec![0; nc];
        let mut additions: Vec<FastPoly> = Vec::new();
        for mut row in d_rows {
            let Some(first) = row.iter().position(|&v| v != 0) else {
                continue;
            };
            let mut last = row.iter().rposition(|&v| v != 0).expect("non-zero row");
            // `last` grows as pivot rows reach past the current span, so this
            // must be a while loop (a `for ..=last` range would freeze it).
            let mut c = first;
            while c <= last {
                if reducer_pivots[c].is_some() {
                    c += 1;
                    continue;
                }
                let Some(pr) = pivots[c].as_ref() else {
                    c += 1;
                    continue;
                };
                let f = row[c];
                if f != 0 {
                    let f_shoup = self.m.precomp(f);
                    let pl = pivots_last[c] as usize;
                    for j in c..=pl {
                        let v = pr[j];
                        if v != 0 {
                            row[j] = sub_mod(row[j], self.m.mul_shoup(v, f, f_shoup), self.m.p);
                        }
                    }
                    if pl > last {
                        last = pl;
                    }
                }
                c += 1;
            }
            let Some(pivot) = row.iter().position(|&v| v != 0) else {
                continue;
            };
            let inv = if row[pivot] == 1 {
                1
            } else {
                self.m.inv(row[pivot])
            };
            if inv != 1 {
                for v in row[pivot..].iter_mut() {
                    *v = self.m.mul(*v, inv);
                }
            }
            let lead = columns[pivot];
            if self.basis.iter().any(|g| {
                g.lt()
                    .map(|lt| self.ctx.divides(lt.m, lead))
                    .unwrap_or(false)
            }) {
                pivots_last[pivot] = row.iter().rposition(|&v| v != 0).unwrap_or(pivot) as u32;
                pivots[pivot] = Some(row);
                continue;
            }
            let terms: Vec<FTerm> = row
                .iter()
                .enumerate()
                .filter(|&(_, &v)| v != 0)
                .map(|(i, &c)| FTerm { m: columns[i], c })
                .collect();
            let last_nz = row.iter().rposition(|&v| v != 0).unwrap_or(pivot);
            pivots_last[pivot] = last_nz as u32;
            pivots[pivot] = Some(row);
            let mut poly = FastPoly { terms };
            poly.make_monic(self.m)?;
            poly = poly.reduce_excluding(&self.basis, None, &self.ctx, self.m)?;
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
        dbg_add(|s| &mut s.dblock, t_d);

        let t_add = dbg_now();
        for mut h in additions {
            h = h.reduce_excluding(&self.basis, None, &self.ctx, self.m)?;
            if h.is_zero() {
                continue;
            }
            h.make_monic(self.m)?;
            if h.terms.len() == 1 && h.terms[0].m == 0 {
                self.basis.clear();
                self.basis.push(h);
                dbg_add(|s| &mut s.additions, t_add);
                return Some(true);
            }
            let idx = self.basis.len();
            let sugar = h.degree(&self.ctx);
            self.basis.push(h);
            self.sugars.push(sugar);
            self.add_pairs(idx);
        }
        dbg_add(|s| &mut s.additions, t_add);
        Some(false)
    }

    fn run(mut self) -> Option<Vec<Poly<FpField>>> {
        let t_run = dbg_now();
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
                let fast = interreduce_fast(self.basis, &self.ctx, self.m)?;
                let out = to_polys(fast, &self.ctx, self.m);
                dbg_dump();
                return Some(out);
            }
        }
        let fast = interreduce_fast(self.basis, &self.ctx, self.m)?;
        let out = to_polys(fast, &self.ctx, self.m);
        if let Some(t) = t_run {
            STAGES.with(|s| s.borrow_mut().reduce += t.elapsed().as_nanos());
        }
        dbg_dump();
        Some(out)
    }
}

/// `true` when a stage timer was started (i.e. debugging is on).
#[inline]
fn dbg_now_enabled(t: Option<std::time::Instant>) -> bool {
    t.is_some()
}

fn to_polys(basis: Vec<FastPoly>, ctx: &MonoCtx, m: Mod) -> Vec<Poly<FpField>> {
    basis
        .iter()
        .map(|poly| poly.to_poly(ctx, ctx.n, ctx.order, m.p))
        .collect()
}

fn interreduce_fast(mut basis: Vec<FastPoly>, ctx: &MonoCtx, m: Mod) -> Option<Vec<FastPoly>> {
    basis.retain(|poly| !poly.is_zero());
    let mut changed = true;
    while changed {
        changed = false;
        for poly in basis.iter_mut() {
            poly.make_monic(m);
        }
        let mut next: Vec<FastPoly> = Vec::with_capacity(basis.len());
        for i in 0..basis.len() {
            let mut r = basis[i].reduce_excluding(&basis, Some(i), ctx, m)?;
            if r.is_zero() {
                changed = true;
                continue;
            }
            r.make_monic(m);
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
    pub(crate) fn divide_coprime(&self, a: Mono, b: Mono) -> bool {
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
    let m = Mod::new(first.field.p)?;
    let ctx = MonoCtx::new(first.nvars, first.order)?;
    let mut run = FastF4::new(ctx, m);
    for g in gens {
        let f = FastPoly::from_poly(g, &ctx, m)?;
        run.insert_initial(f)?;
        if run.basis.len() == 1 && run.basis[0].terms.len() == 1 && run.basis[0].terms[0].m == 0 {
            dbg_dump();
            return Some(vec![run.basis[0].to_poly(
                &ctx,
                first.nvars,
                first.order,
                first.field.p,
            )]);
        }
    }
    run.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state >> 33
    }

    /// The SWAR `mul`/`divides` must agree with the byte-loop reference on
    /// every variable count and a large random sample, including overflow and
    /// non-divisibility cases.
    #[test]
    fn swar_monomial_ops_match_byte_loop() {
        let mut state = 0x5eed_1234_9abc_def1u64;
        for n in 1..=8usize {
            for _ in 0..20_000 {
                let mut a = 0u64;
                let mut b = 0u64;
                for i in 0..n {
                    let ea = lcg(&mut state) % 256;
                    let eb = lcg(&mut state) % 256;
                    a |= ea << (8 * i);
                    b |= eb << (8 * i);
                }
                // mul: reference is the byte loop with overflow.
                let mut want_mul = Some(0u64);
                for i in 0..n {
                    let s = (a >> (8 * i) & 0xff) + (b >> (8 * i) & 0xff);
                    if s > 0xff {
                        want_mul = None;
                        break;
                    }
                    want_mul = Some(want_mul.unwrap() | (s << (8 * i)));
                }
                // divides: reference is per-byte `<=`.
                let want_div = (0..n).all(|i| (a >> (8 * i) & 0xff) <= (b >> (8 * i) & 0xff));
                for ctx in [MonoCtx::new(n, MonomialOrder::GRevLex).unwrap()] {
                    assert_eq!(ctx.mul(a, b), want_mul, "n={n} a={a:x} b={b:x}");
                    assert_eq!(ctx.divides(a, b), want_div, "n={n} a={a:x} b={b:x}");
                }
            }
        }
    }

    /// The packed GRevLex comparison must agree with the definition: degree
    /// first, then reverse-lex (larger later variable wins toward *smaller*).
    #[test]
    fn packed_grevlex_matches_reference() {
        let mut state = 0xabcdef_0123_4567u64;
        for n in 1..=8usize {
            let ctx = MonoCtx::new(n, MonomialOrder::GRevLex).unwrap();
            for _ in 0..20_000 {
                let mut a = 0u64;
                let mut b = 0u64;
                for i in 0..n {
                    a |= (lcg(&mut state) % 5) << (8 * i);
                    b |= (lcg(&mut state) % 5) << (8 * i);
                }
                let da: u32 = (0..n).map(|i| (a >> (8 * i) & 0xff) as u32).sum();
                let db: u32 = (0..n).map(|i| (b >> (8 * i) & 0xff) as u32).sum();
                let want = match da.cmp(&db) {
                    std::cmp::Ordering::Equal => {
                        let mut ord = std::cmp::Ordering::Equal;
                        for i in (0..n).rev() {
                            let ea = a >> (8 * i) & 0xff;
                            let eb = b >> (8 * i) & 0xff;
                            match ea.cmp(&eb) {
                                std::cmp::Ordering::Equal => {}
                                std::cmp::Ordering::Greater => {
                                    ord = std::cmp::Ordering::Less;
                                    break;
                                }
                                std::cmp::Ordering::Less => {
                                    ord = std::cmp::Ordering::Greater;
                                    break;
                                }
                            }
                        }
                        ord
                    }
                    other => other,
                };
                assert_eq!(ctx.cmp(a, b), want, "n={n} a={a:x} b={b:x}");
            }
        }
    }
}
