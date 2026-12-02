//! FGLM basis conversion (`GRevLex` → `Lex`) for zero-dimensional ideals.
//!
//! The `Q` path builds the multiplication matrices over one small prime to fix
//! the target-order monomial pattern, replays that pattern exactly over `Q`
//! with packed normal-form stepping, and solves the dependency system by
//! fraction-free integer Gauss-Jordan elimination. The `F_p` path runs the
//! same target-order enumeration directly in the field.

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap, HashSet};

use malachite_base::num::arithmetic::traits::{Gcd, SubMulAssign, UnsignedAbs};
use malachite_nz::integer::Integer;
use zym_core::{BigVal, Nmod};

use crate::f4_fast::{Mono, MonoCtx};
use crate::monomial::{self as mono, MonomialOrder};
use crate::poly::{interreduce, Field, FpField, Poly, QField, Term};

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

/// Field dispatch for FGLM: `QField` uses a modular multiplication-matrix
/// pattern with an exact fraction-free replay; `FpField` runs the same
/// enumeration directly in the field.
pub trait FglmField: Field {
    fn fglm_basis(
        source_gb: &[Poly<Self>],
        target_order: MonomialOrder,
    ) -> Result<Vec<Poly<Self>>, FglmError>;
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

/// Unreduced exact rational used by FGLM scaling and coefficient work.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Frac {
    num: Integer,
    den: Integer,
}

impl Frac {
    fn from_bigval(v: &BigVal) -> Self {
        Self {
            num: v.num.clone(),
            den: v.den.clone(),
        }
    }

    fn to_bigval(&self) -> BigVal {
        BigVal::from_parts(self.num.clone(), self.den.clone()).expect("non-zero denominator")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RawQ;

fn int_gcd(a: &Integer, b: &Integer) -> Integer {
    Integer::from(a.clone().unsigned_abs().gcd(b.clone().unsigned_abs()))
}

fn abs_int(a: &Integer) -> Integer {
    Integer::from(a.clone().unsigned_abs())
}

fn lcm_int(a: &Integer, b: &Integer) -> Integer {
    if *a == 0 || *b == 0 {
        return Integer::from(0u32);
    }
    let g = int_gcd(a, b);
    (a / &g) * b
}

impl Field for RawQ {
    type Elem = Frac;

    fn zero(&self) -> Frac {
        Frac {
            num: Integer::from(0u32),
            den: Integer::from(1u32),
        }
    }
    fn one(&self) -> Frac {
        Frac {
            num: Integer::from(1u32),
            den: Integer::from(1u32),
        }
    }
    fn from_i64(&self, v: i64) -> Frac {
        Frac {
            num: Integer::from(v),
            den: Integer::from(1u32),
        }
    }
    fn add(&self, a: &Frac, b: &Frac) -> Frac {
        Frac {
            num: &a.num * &b.den + &b.num * &a.den,
            den: &a.den * &b.den,
        }
    }
    fn sub(&self, a: &Frac, b: &Frac) -> Frac {
        Frac {
            num: &a.num * &b.den - &b.num * &a.den,
            den: &a.den * &b.den,
        }
    }
    fn mul(&self, a: &Frac, b: &Frac) -> Frac {
        Frac {
            num: &a.num * &b.num,
            den: &a.den * &b.den,
        }
    }
    fn div(&self, a: &Frac, b: &Frac) -> Frac {
        assert!(b.num != 0, "division by zero in FGLM");
        Frac {
            num: &a.num * &b.den,
            den: &a.den * &b.num,
        }
    }
    fn neg(&self, a: &Frac) -> Frac {
        Frac {
            num: -&a.num,
            den: a.den.clone(),
        }
    }
    fn is_zero(&self, a: &Frac) -> bool {
        a.num == 0
    }
    fn is_one(&self, a: &Frac) -> bool {
        a.num == a.den
    }

    fn scale_vector(&self, v: &mut [Frac]) -> Frac {
        let one = Integer::from(1u32);
        let mut l = one.clone();
        let mut any = false;
        for e in v.iter() {
            if e.num == 0 {
                continue;
            }
            any = true;
            l = lcm_int(&l, &abs_int(&e.den));
        }
        if !any {
            return self.one();
        }
        let mut nums = Vec::with_capacity(v.len());
        let mut g = Integer::from(0u32);
        for e in v.iter() {
            let scale = &l / &e.den;
            let n = &e.num * scale;
            g = int_gcd(&g, &n);
            nums.push(n);
        }
        if g == 0 {
            for e in v.iter_mut() {
                *e = self.zero();
            }
            return self.one();
        }
        let g_abs = abs_int(&g);
        let mut sign = 1i32;
        for n in nums.iter() {
            if *n != 0 {
                if *n < 0 {
                    sign = -1;
                }
                break;
            }
        }
        for (e, n) in v.iter_mut().zip(nums.into_iter()) {
            let n = if sign < 0 { -n } else { n };
            e.num = n / &g_abs;
            e.den = one.clone();
        }
        Frac {
            num: Integer::from(sign) * l,
            den: g_abs,
        }
    }
}

fn mat_vec<F: Field>(mat: &[F::Elem], v: &[F::Elem], dim: usize, field: &F) -> Vec<F::Elem> {
    let mut out = vec![field.zero(); dim];
    for r in 0..dim {
        let mut acc = field.zero();
        for c in 0..dim {
            let vc = &v[c];
            if field.is_zero(vc) {
                continue;
            }
            let mc = &mat[r * dim + c];
            if field.is_zero(mc) {
                continue;
            }
            acc = field.add(&acc, &field.mul(mc, vc));
        }
        out[r] = acc;
    }
    out
}

#[derive(Clone, Debug)]
struct FglmNode {
    exp: Vec<u32>,
    parent: usize,
    var: usize,
    independent: bool,
}

/// One local scaling factor in the exact normal-form replay tree. The full
/// scale of a node is the product of `t` along the path to the root, so
/// ratios of two scales are computed by cancelling their common prefix.
#[derive(Clone, Debug)]
struct ScaleNode {
    parent: Option<usize>,
    t: Frac,
}

fn scale_ratio(nodes: &[ScaleNode], num: usize, den: usize) -> Frac {
    fn chain(nodes: &[ScaleNode], mut i: usize, out: &mut Vec<usize>) {
        loop {
            out.push(i);
            match nodes[i].parent {
                Some(p) => i = p,
                None => break,
            }
        }
    }
    let mut a = Vec::new();
    chain(nodes, num, &mut a);
    let mut b = Vec::new();
    chain(nodes, den, &mut b);
    a.reverse();
    b.reverse();
    let mut k = 0usize;
    while k < a.len() && k < b.len() && a[k] == b[k] {
        k += 1;
    }
    let raw = RawQ;
    let mut r = raw.one();
    for &i in a[k..].iter() {
        r = raw.mul(&r, &nodes[i].t);
    }
    for &i in b[k..].iter() {
        r = raw.div(&r, &nodes[i].t);
    }
    r
}

fn int_mod_p(v: &Integer, p: u64) -> u64 {
    if let Ok(x) = i128::try_from(v) {
        return x.rem_euclid(p as i128) as u64;
    }
    let rem = v % Integer::from(p);
    u64::try_from(&rem).expect("remainder below u64 modulus")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ModField {
    ctx: Nmod,
    p: u64,
}

impl ModField {
    fn new(p: u64) -> Self {
        Self {
            ctx: Nmod::new(p),
            p,
        }
    }
}

impl Field for ModField {
    type Elem = u64;

    fn zero(&self) -> u64 {
        0
    }
    fn one(&self) -> u64 {
        1
    }
    fn from_i64(&self, v: i64) -> u64 {
        let p = self.p as i128;
        let mut r = v as i128 % p;
        if r < 0 {
            r += p;
        }
        r as u64
    }
    fn add(&self, a: &u64, b: &u64) -> u64 {
        self.ctx.add(*a, *b)
    }
    fn sub(&self, a: &u64, b: &u64) -> u64 {
        self.ctx.sub(*a, *b)
    }
    fn mul(&self, a: &u64, b: &u64) -> u64 {
        self.ctx.mul(*a, *b)
    }
    fn div(&self, a: &u64, b: &u64) -> u64 {
        let inv = self.ctx.inv(*b).expect("invertible");
        self.ctx.mul(*a, inv)
    }
    fn neg(&self, a: &u64) -> u64 {
        self.ctx.neg(*a)
    }
    fn is_zero(&self, a: &u64) -> bool {
        *a == 0
    }
    fn is_one(&self, a: &u64) -> bool {
        *a == 1
    }
}

struct PatternEchelon {
    rows: Vec<(usize, Vec<u64>)>,
    field: ModField,
    nstd: usize,
    dim: usize,
}

impl PatternEchelon {
    fn new(field: ModField, dim: usize) -> Self {
        Self {
            rows: Vec::new(),
            field,
            nstd: 0,
            dim,
        }
    }

    fn add(&mut self, v: &[u64]) -> bool {
        let f = self.field;
        let mut w = v.to_vec();
        for (p, row) in self.rows.iter() {
            let wp = w[*p];
            if wp == 0 {
                continue;
            }
            let factor = wp; // rows are monic
            for j in *p..self.dim {
                if row[j] != 0 {
                    w[j] = f.sub(&w[j], &f.mul(&factor, &row[j]));
                }
            }
        }
        let Some(pivot) = w.iter().position(|&x| x != 0) else {
            return false;
        };
        let inv = f.ctx.inv(w[pivot]).expect("invertible");
        for x in w.iter_mut().skip(pivot) {
            *x = f.mul(x, &inv);
        }
        self.rows.push((pivot, w));
        self.rows.zym_stable_by_key(|r| r.0);
        self.nstd += 1;
        true
    }
}

fn pattern_mod_p(
    mats: &[Vec<u64>],
    p: u64,
    stds: &[Vec<u32>],
    index: &HashMap<Vec<u32>, usize>,
    target_order: MonomialOrder,
    n: usize,
) -> Option<Vec<FglmNode>> {
    let dim = stds.len();
    let field = ModField::new(p);
    let mut echelon = PatternEchelon::new(field, dim);
    let mut target_vecs: Vec<Vec<u64>> = Vec::new();
    let mut leading: Vec<Vec<u32>> = Vec::new();
    let mut nodes: Vec<FglmNode> = Vec::new();
    let mut heap: BinaryHeap<Reverse<QueueMono<QField>>> = BinaryHeap::new();
    let mut visited: HashSet<Vec<u32>> = HashSet::new();
    let one = vec![0u32; n];
    visited.insert(one.clone());
    heap.push(Reverse(QueueMono {
        exp: one,
        order: target_order,
        parent: usize::MAX,
        var: 0,
        _field: std::marker::PhantomData,
    }));
    while let Some(Reverse(cur)) = heap.pop() {
        let m = cur.exp;
        if leading.iter().any(|lm| mono::divides(lm, &m)) {
            continue;
        }
        let nf = if cur.parent == usize::MAX {
            let mut unit = vec![0u64; dim];
            if let Some(&idx) = index.get(&m) {
                unit[idx] = 1;
            }
            unit
        } else {
            mat_vec(&mats[cur.var], &target_vecs[cur.parent], dim, &field)
        };
        let independent = echelon.add(&nf);
        if independent {
            target_vecs.push(nf);
        } else {
            leading.push(m.clone());
        }
        nodes.push(FglmNode {
            exp: m.clone(),
            parent: cur.parent,
            var: cur.var,
            independent,
        });
        if independent {
            let parent = target_vecs.len() - 1;
            for i in 0..n {
                let mut next = m.clone();
                next[i] += 1;
                if visited.insert(next.clone()) {
                    heap.push(Reverse(QueueMono {
                        exp: next,
                        order: target_order,
                        parent,
                        var: i,
                        _field: std::marker::PhantomData,
                    }));
                }
            }
        }
    }
    if target_vecs.len() != dim {
        return None;
    }
    Some(nodes)
}

/// Fraction-free (Bareiss-style) Gauss-Jordan solve of `A X = B`. The
/// elimination zeroes both triangles while dividing by the previous pivot;
/// each solution is returned as the unreduced quotient `rhs / diagonal`.
fn fraction_free_solve(
    a: &mut [Integer],
    rows: usize,
    cols: usize,
    rhs: usize,
) -> Option<Vec<Vec<Frac>>> {
    let stride = cols + rhs;
    let mut prev = Integer::from(1u32);
    for k in 0..rows {
        if a[k * stride + k] == 0 {
            let mut found = None;
            for i in k + 1..rows {
                if a[i * stride + k] != 0 {
                    found = Some(i);
                    break;
                }
            }
            let i = found?;
            for j in 0..stride {
                a.swap(k * stride + j, i * stride + j);
            }
        }
        let pivot = a[k * stride + k].clone();
        for i in 0..rows {
            if i == k {
                continue;
            }
            let aik = a[i * stride + k].clone();
            for j in k + 1..stride {
                let mut num = &pivot * &a[i * stride + j];
                num.sub_mul_assign(&aik, &a[k * stride + j]);
                a[i * stride + j] = num / &prev;
            }
            if i < k {
                a[i * stride + i] = &pivot * &a[i * stride + i] / &prev;
            }
            a[i * stride + k] = Integer::from(0u32);
        }
        prev = pivot;
    }
    let mut out = vec![vec![RawQ.zero(); rhs]; rows];
    for i in 0..rows {
        let den = a[i * stride + i].clone();
        for r in 0..rhs {
            out[i][r] = Frac {
                num: a[i * stride + cols + r].clone(),
                den: den.clone(),
            };
        }
    }
    Some(out)
}

#[derive(Clone, Debug)]
struct FastQ {
    terms: Vec<(Mono, Frac)>,
}

impl FastQ {
    fn from_poly(p: &Poly<QField>, ctx: &MonoCtx) -> Option<Self> {
        let mut terms = Vec::with_capacity(p.len());
        for t in p.terms.iter() {
            let m = ctx.pack(&t.exp)?;
            terms.push((m, Frac::from_bigval(&t.coeff)));
        }
        terms.zym_stable_by(|a, b| ctx.cmp(b.0, a.0));
        Some(Self { terms })
    }

    fn monomial(m: Mono, c: Frac) -> Self {
        Self {
            terms: vec![(m, c)],
        }
    }

    fn mul_monomial(&self, m: Mono, c: &Frac, ctx: &MonoCtx) -> Option<Self> {
        let mut terms = Vec::with_capacity(self.terms.len());
        for (tm, tc) in self.terms.iter() {
            terms.push((ctx.mul(*tm, m)?, RawQ.mul(tc, c)));
        }
        Some(Self { terms })
    }

    fn sub_scaled(&self, g: &FastQ, m: Mono, c: &Frac, ctx: &MonoCtx) -> Option<Self> {
        let raw = RawQ;
        let mut out = Vec::with_capacity(self.terms.len() + g.terms.len());
        let mut i = 0usize;
        let mut j = 0usize;
        while i < self.terms.len() && j < g.terms.len() {
            let (gm, gc) = &g.terms[j];
            let m2 = ctx.mul(*gm, m)?;
            let c2 = raw.neg(&raw.mul(gc, c));
            match ctx.cmp(self.terms[i].0, m2) {
                Ordering::Greater => {
                    out.push(self.terms[i].clone());
                    i += 1;
                }
                Ordering::Less => {
                    out.push((m2, c2));
                    j += 1;
                }
                Ordering::Equal => {
                    let sum = raw.add(&self.terms[i].1, &c2);
                    if !raw.is_zero(&sum) {
                        out.push((m2, sum));
                    }
                    i += 1;
                    j += 1;
                }
            }
        }
        while i < self.terms.len() {
            out.push(self.terms[i].clone());
            i += 1;
        }
        while j < g.terms.len() {
            let (gm, gc) = &g.terms[j];
            let m2 = ctx.mul(*gm, m)?;
            out.push((m2, raw.neg(&raw.mul(gc, c))));
            j += 1;
        }
        Some(Self { terms: out })
    }

    fn normalize(&mut self) -> Frac {
        let raw = RawQ;
        let mut coeffs: Vec<Frac> = self.terms.iter().map(|t| t.1.clone()).collect();
        let scale = raw.scale_vector(&mut coeffs);
        for (term, c) in self.terms.iter_mut().zip(coeffs.into_iter()) {
            term.1 = c;
        }
        scale
    }

    fn reduce(&self, basis: &[FastQ], ctx: &MonoCtx) -> Option<Self> {
        let raw = RawQ;
        let mut f = self.clone();
        let mut rem: Vec<(Mono, Frac)> = Vec::new();
        while let Some((lm, lc)) = f.terms.first().cloned() {
            let mut reduced = false;
            for g in basis {
                let Some((gm, gc)) = g.terms.first() else {
                    continue;
                };
                if ctx.divides(*gm, lm) {
                    let mq = ctx.quotient(lm, *gm);
                    let coeff = raw.div(&lc, gc);
                    f = f.sub_scaled(g, mq, &coeff, ctx)?;
                    reduced = true;
                    break;
                }
            }
            if !reduced {
                rem.push((lm, lc));
                f.terms.remove(0);
            }
        }
        f.terms = rem;
        Some(f)
    }

    fn vectorize(&self, index: &HashMap<Mono, usize>, dim: usize) -> Option<Vec<Frac>> {
        let mut v = vec![RawQ.zero(); dim];
        for (m, c) in self.terms.iter() {
            let &i = index.get(m)?;
            v[i] = RawQ.add(&v[i], c);
        }
        Some(v)
    }
}

#[derive(Clone, Debug)]
struct FastFp {
    terms: Vec<(Mono, u64)>,
}

impl FastFp {
    fn monomial(m: Mono) -> Self {
        Self {
            terms: vec![(m, 1)],
        }
    }

    fn from_q_poly(p: &Poly<QField>, ctx: &MonoCtx, field: &Nmod, p_mod: u64) -> Option<Self> {
        let mut terms = Vec::with_capacity(p.len());
        for (ti, t) in p.terms.iter().enumerate() {
            let m = ctx.pack(&t.exp)?;
            let num = int_mod_p(&t.coeff.num, p_mod);
            let den = int_mod_p(&t.coeff.den, p_mod);
            if den == 0 {
                return None;
            }
            let c = field.mul(num, field.inv(den)?);
            if c == 0 {
                if ti == 0 {
                    return None;
                }
                continue;
            }
            terms.push((m, c));
        }
        if terms.is_empty() {
            return None;
        }
        let lead = terms[0].1;
        if lead == 0 {
            return None;
        }
        let inv = field.inv(lead)?;
        for t in terms.iter_mut() {
            t.1 = field.mul(t.1, inv);
        }
        Some(Self { terms })
    }

    fn sub_scaled(&self, g: &FastFp, m: Mono, c: u64, ctx: &MonoCtx, field: &Nmod) -> Option<Self> {
        let mut out = Vec::with_capacity(self.terms.len() + g.terms.len());
        let mut i = 0usize;
        let mut j = 0usize;
        while i < self.terms.len() && j < g.terms.len() {
            let (gm, gc) = g.terms[j];
            let m2 = ctx.mul(gm, m)?;
            let c2 = field.neg(field.mul(gc, c));
            match ctx.cmp(self.terms[i].0, m2) {
                Ordering::Greater => {
                    out.push(self.terms[i]);
                    i += 1;
                }
                Ordering::Less => {
                    out.push((m2, c2));
                    j += 1;
                }
                Ordering::Equal => {
                    let sum = field.add(self.terms[i].1, c2);
                    if sum != 0 {
                        out.push((m2, sum));
                    }
                    i += 1;
                    j += 1;
                }
            }
        }
        out.extend_from_slice(&self.terms[i..]);
        while j < g.terms.len() {
            let (gm, gc) = g.terms[j];
            let m2 = ctx.mul(gm, m)?;
            out.push((m2, field.neg(field.mul(gc, c))));
            j += 1;
        }
        Some(Self { terms: out })
    }

    fn reduce(&self, basis: &[FastFp], ctx: &MonoCtx, field: &Nmod) -> Option<Self> {
        let mut f = self.clone();
        let mut rem: Vec<(Mono, u64)> = Vec::new();
        while let Some((lm, lc)) = f.terms.first().copied() {
            let mut reduced = false;
            for g in basis {
                let (gm, _) = *g.terms.first()?;
                if ctx.divides(gm, lm) {
                    let mq = ctx.quotient(lm, gm);
                    f = f.sub_scaled(g, mq, lc, ctx, field)?;
                    reduced = true;
                    break;
                }
            }
            if !reduced {
                rem.push((lm, lc));
                f.terms.remove(0);
            }
        }
        f.terms = rem;
        Some(f)
    }

    fn vectorize(
        &self,
        index: &HashMap<Mono, usize>,
        dim: usize,
        field: &Nmod,
    ) -> Option<Vec<u64>> {
        let mut v = vec![0u64; dim];
        for &(m, c) in self.terms.iter() {
            let &i = index.get(&m)?;
            v[i] = field.add(v[i], c);
        }
        Some(v)
    }
}

/// Builds the multiplication matrices `M_{x_i}` modulo one prime directly
/// from the rational source basis. This is used only to determine the FGLM
/// target-monomial pattern; the exact replay uses normal-form stepping.
fn build_matrices_mod(
    source_gb: &[Poly<QField>],
    stds: &[Vec<u32>],
    ctx: &MonoCtx,
    n: usize,
    p: u64,
) -> Option<Vec<Vec<u64>>> {
    let field = Nmod::new(p);
    let mut fast_gb: Vec<FastFp> = Vec::with_capacity(source_gb.len());
    for g in source_gb.iter() {
        fast_gb.push(FastFp::from_q_poly(g, ctx, &field, p)?);
    }
    let mut std_index: HashMap<Mono, usize> = HashMap::with_capacity(stds.len());
    for (i, s) in stds.iter().enumerate() {
        std_index.insert(ctx.pack(s)?, i);
    }
    let dim = stds.len();
    let mut mats: Vec<Vec<u64>> = Vec::with_capacity(n);
    let mut cache: HashMap<Mono, Vec<u64>> = HashMap::new();
    for i in 0..n {
        let mut mat = vec![0u64; dim * dim];
        for (j, s) in stds.iter().enumerate() {
            let mut e = s.clone();
            e[i] += 1;
            let em = ctx.pack(&e)?;
            let v = if let Some(&idx) = std_index.get(&em) {
                let mut unit = vec![0u64; dim];
                unit[idx] = 1;
                unit
            } else if let Some(cached) = cache.get(&em) {
                cached.clone()
            } else {
                let nf = FastFp::monomial(em).reduce(&fast_gb, ctx, &field)?;
                let v = nf.vectorize(&std_index, dim, &field)?;
                cache.insert(em, v.clone());
                v
            };
            for r in 0..dim {
                mat[r * dim + j] = v[r];
            }
        }
        mats.push(mat);
    }
    Some(mats)
}

fn fglm_q_matrices(
    source_gb: &[Poly<QField>],
    target_order: MonomialOrder,
) -> Result<Vec<Poly<QField>>, FglmError> {
    let Some(first) = source_gb.first() else {
        return Ok(Vec::new());
    };
    let n = first.nvars;
    let source_order = first.order;
    if source_gb.len() == 1 && source_gb[0].is_nonzero_constant() {
        return Ok(vec![source_gb[0].clone()]);
    }
    let (stds, index) = standard_basis(source_gb)?;
    let dim = stds.len();
    // Tiny quotients are dominated by the modular pattern/replay machinery;
    // the direct exact echelon walk is faster there.
    if dim <= 6 {
        return fglm_generic(source_gb, target_order);
    }
    let raw = RawQ;

    // Exact replay data: packed-monomial normal forms over Q. A modular
    // FGLM run fixes the target-order monomial pattern.
    let Some(ctx) = MonoCtx::new(n, source_order) else {
        return fglm_generic(source_gb, target_order);
    };
    let mut fast_gb: Vec<FastQ> = Vec::with_capacity(source_gb.len());
    for g in source_gb.iter() {
        let Some(f) = FastQ::from_poly(g, &ctx) else {
            return fglm_generic(source_gb, target_order);
        };
        fast_gb.push(f);
    }
    let mut std_index: HashMap<Mono, usize> = HashMap::with_capacity(dim);
    for (i, s) in stds.iter().enumerate() {
        let Some(m) = ctx.pack(s) else {
            return fglm_generic(source_gb, target_order);
        };
        std_index.insert(m, i);
    }

    let mut p_try = zym_core::primes::next_prime(1u64 << 30);
    let nodes = loop {
        if p_try >= (1u64 << 40) {
            return fglm_generic(source_gb, target_order);
        }
        if let Some(mats) = build_matrices_mod(source_gb, &stds, &ctx, n, p_try) {
            if let Some(nodes) = pattern_mod_p(&mats, p_try, &stds, &index, target_order, n) {
                break nodes;
            }
        }
        p_try = zym_core::primes::next_prime(p_try + 1);
    };
    let mut target_stds: Vec<Vec<u32>> = Vec::new();
    let mut target_vecs: Vec<Vec<Integer>> = Vec::new();
    let mut target_nfs: Vec<FastQ> = Vec::new();
    let mut target_scale_nodes: Vec<usize> = Vec::new();
    let mut scale_nodes: Vec<ScaleNode> = Vec::new();
    let mut deps: Vec<(Vec<u32>, Vec<Integer>, usize)> = Vec::new();
    let Some(one_mono) = ctx.pack(&vec![0u32; n]) else {
        return fglm_generic(source_gb, target_order);
    };
    for node in nodes.iter() {
        let parent_scale = if node.parent == usize::MAX {
            None
        } else {
            Some(target_scale_nodes[node.parent])
        };
        let (nf, nf_int, local_t) = if node.parent == usize::MAX {
            let mut unit = vec![raw.zero(); dim];
            if let Some(&idx) = index.get(&node.exp) {
                unit[idx] = raw.one();
            }
            let ints = unit.iter().map(|e| e.num.clone()).collect();
            (FastQ::monomial(one_mono, raw.one()), ints, raw.one())
        } else {
            let mut unit_exp = vec![0u32; n];
            unit_exp[node.var] = 1;
            let Some(mult) = ctx.pack(&unit_exp) else {
                return fglm_generic(source_gb, target_order);
            };
            let Some(step) = target_nfs[node.parent].mul_monomial(mult, &raw.one(), &ctx) else {
                return fglm_generic(source_gb, target_order);
            };
            let Some(mut nf) = step.reduce(&fast_gb, &ctx) else {
                return fglm_generic(source_gb, target_order);
            };
            let t = nf.normalize();
            let Some(v) = nf.vectorize(&std_index, dim) else {
                return fglm_generic(source_gb, target_order);
            };
            let ints = v.iter().map(|e| e.num.clone()).collect();
            (nf, ints, t)
        };
        scale_nodes.push(ScaleNode {
            parent: parent_scale,
            t: local_t,
        });
        let scale_idx = scale_nodes.len() - 1;
        if node.independent {
            target_stds.push(node.exp.clone());
            target_vecs.push(nf_int);
            target_nfs.push(nf);
            target_scale_nodes.push(scale_idx);
        } else {
            deps.push((node.exp.clone(), nf_int, scale_idx));
        }
    }
    if target_vecs.len() != dim || deps.is_empty() {
        return fglm_generic(source_gb, target_order);
    }
    let rhs = deps.len();
    let stride = dim + rhs;
    let mut a = vec![Integer::from(0u32); dim * stride];
    for row in 0..dim {
        for col in 0..dim {
            a[row * stride + col] = target_vecs[col][row].clone();
        }
        for (r, (_, vec, _)) in deps.iter().enumerate() {
            a[row * stride + dim + r] = vec[row].clone();
        }
    }
    let Some(sol) = fraction_free_solve(&mut a, dim, dim, rhs) else {
        return fglm_generic(source_gb, target_order);
    };
    let mut relations: Vec<Poly<QField>> = Vec::with_capacity(rhs);
    for (r, (lead, _, dep_scale_idx)) in deps.iter().enumerate() {
        let mut terms: Vec<(Vec<u32>, BigVal)> = vec![(lead.clone(), BigVal::one())];
        for j in 0..dim {
            if sol[j][r].num == 0 {
                continue;
            }
            let ratio = scale_ratio(&scale_nodes, target_scale_nodes[j], *dep_scale_idx);
            let coeff = raw.mul(&sol[j][r], &ratio).to_bigval();
            terms.push((target_stds[j].clone(), coeff.neg()));
        }
        let mut sorted: Vec<Term<BigVal>> = terms
            .drain(..)
            .map(|(exp, coeff)| Term { exp, coeff })
            .collect();
        sorted.zym_stable_by(|a, b| target_order.cmp(&a.exp, &b.exp).reverse());
        let mut rel = Poly {
            nvars: n,
            order: target_order,
            field: QField,
            terms: sorted,
        };
        rel.make_monic();
        relations.push(rel);
    }
    relations.zym_stable_by(|a, b| {
        target_order.cmp(
            a.leading_monomial().unwrap_or(&[]),
            b.leading_monomial().unwrap_or(&[]),
        )
    });
    Ok(relations)
}

#[derive(Clone, Debug)]
struct QueueMono<F: Field> {
    exp: Vec<u32>,
    order: MonomialOrder,
    parent: usize,
    var: usize,
    _field: std::marker::PhantomData<F>,
}

impl<F: Field> PartialEq for QueueMono<F> {
    fn eq(&self, other: &Self) -> bool {
        self.exp == other.exp && self.order == other.order
    }
}
impl<F: Field> Eq for QueueMono<F> {}
impl<F: Field> Ord for QueueMono<F> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.order.cmp(&self.exp, &other.exp)
    }
}
impl<F: Field> PartialOrd for QueueMono<F> {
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
            let wp = w[p].clone();
            if self.field.is_zero(&wp) {
                continue;
            }
            let f = wp;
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
        self.rows.zym_stable_by_key(|r| r.pivot);
        self.nstd += 1;
        Ok(())
    }

    fn nstd(&self) -> usize {
        self.nstd
    }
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

fn standard_basis<F: Field>(
    source_gb: &[Poly<F>],
) -> Result<(Vec<Vec<u32>>, HashMap<Vec<u32>, usize>), FglmError> {
    let first = source_gb.first().ok_or(FglmError::NotZeroDimensional)?;
    let n = first.nvars;
    let bounds = zero_dimensional_bounds(source_gb).ok_or(FglmError::NotZeroDimensional)?;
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
    if stds.is_empty() {
        return Err(FglmError::NotZeroDimensional);
    }
    let mut index: HashMap<Vec<u32>, usize> = HashMap::with_capacity(stds.len());
    for (i, m) in stds.iter().enumerate() {
        index.insert(m.clone(), i);
    }
    Ok((stds, index))
}

fn fglm_generic<F: Field>(
    source_gb: &[Poly<F>],
    target_order: MonomialOrder,
) -> Result<Vec<Poly<F>>, FglmError> {
    let Some(first) = source_gb.first() else {
        return Ok(Vec::new());
    };
    let n = first.nvars;
    let field = first.field.clone();
    if source_gb.len() == 1 && source_gb[0].is_nonzero_constant() {
        return Ok(vec![source_gb[0].clone()]);
    }
    let (stds, index) = standard_basis(source_gb)?;
    let dim = stds.len();

    let mut echelon = Echelon::new(field.clone(), dim);
    let mut target_stds: Vec<Vec<u32>> = Vec::new();
    let mut target_nfs: Vec<Poly<F>> = Vec::new();
    let mut leading: Vec<Vec<u32>> = Vec::new();
    let mut relations: Vec<Poly<F>> = Vec::new();
    let mut heap: BinaryHeap<Reverse<QueueMono<F>>> = BinaryHeap::new();
    let mut visited: HashSet<Vec<u32>> = HashSet::new();
    let one = vec![0u32; n];
    let one_poly = Poly::one(n, first.order, field.clone());
    visited.insert(one.clone());
    heap.push(Reverse(QueueMono {
        exp: one,
        order: target_order,
        parent: usize::MAX,
        var: 0,
        _field: std::marker::PhantomData,
    }));

    while let Some(Reverse(cur)) = heap.pop() {
        let m = cur.exp;
        if leading.iter().any(|lm| mono::divides(lm, &m)) {
            continue;
        }
        let nf = if cur.parent == usize::MAX {
            one_poly.clone()
        } else {
            let mult = mono::unit(n, cur.var);
            target_nfs[cur.parent]
                .mul_monomial(&mult, &field.one())
                .reduce(source_gb)
        };
        let v = vectorize(&nf, &index).map_err(FglmError::NonStandardRemainder)?;
        match echelon.add(&v) {
            Ok(()) => {
                let parent = target_stds.len();
                target_stds.push(m.clone());
                target_nfs.push(nf);
                for i in 0..n {
                    let mut next = m.clone();
                    next[i] += 1;
                    if visited.insert(next.clone()) {
                        heap.push(Reverse(QueueMono {
                            exp: next,
                            order: target_order,
                            parent,
                            var: i,
                            _field: std::marker::PhantomData,
                        }));
                    }
                }
            }
            Err(combo) => {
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

impl FglmField for QField {
    fn fglm_basis(
        source_gb: &[Poly<QField>],
        target_order: MonomialOrder,
    ) -> Result<Vec<Poly<QField>>, FglmError> {
        fglm_q_matrices(source_gb, target_order)
    }
}

impl FglmField for FpField {
    fn fglm_basis(
        source_gb: &[Poly<FpField>],
        target_order: MonomialOrder,
    ) -> Result<Vec<Poly<FpField>>, FglmError> {
        fglm_generic(source_gb, target_order)
    }
}

/// Converts a zero-dimensional Gröbner basis to another monomial order.
pub fn fglm<F: FglmField>(
    source_gb: &[Poly<F>],
    target_order: MonomialOrder,
) -> Result<Vec<Poly<F>>, FglmError> {
    F::fglm_basis(source_gb, target_order)
}

/// Convenience: convert a `GRevLex` Gröbner basis to `Lex`.
pub fn fglm_to_lex<F: FglmField>(source_gb: &[Poly<F>]) -> Result<Vec<Poly<F>>, FglmError> {
    fglm(source_gb, MonomialOrder::Lex)
}

use zym_core::sort::ZymSort;
