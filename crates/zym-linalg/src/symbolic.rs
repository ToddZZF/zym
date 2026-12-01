//! General symbolic matrices over `ExprId` entries.
//!
//! Entries are converted to exact rational functions over `Q` (a pair of
//! multivariate polynomials with `Coeff8` coefficients). Determinants use
//! closed forms for `n <= 3` and fraction-free Bareiss elimination otherwise;
//! `rref`/`solve`/`inv`/`nullspace` use exact Gaussian elimination with
//! polynomial-GCD cancellation; `charpoly` uses the division-free
//! Faddeev–LeVerrier recurrence.
//!
//! All work happens in a thread-local private arena, so repeated calls leave
//! the caller's `base_big` untouched (`base_big_delta == 0`). Non-rational
//! entries (for example `sin(x)`) fall back to structural `ExprId`
//! arithmetic.

use std::collections::HashMap;

use zym_core::{private_arena, Arena, BigArena, Coeff8, ExprId, Op, RegionKind};
use zym_poly::ctx::{MPolyCtx, Ordering as PolyOrdering};
use zym_poly::mpoly::MPoly;
use zym_poly::{add_polys, mul as mpoly_mul};

/// Dense matrix with `ExprId` entries in row-major order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymMatrix {
    pub rows: usize,
    pub cols: usize,
    pub entries: Vec<ExprId>,
}

impl SymMatrix {
    pub fn new(rows: usize, cols: usize, entries: Vec<ExprId>) -> Self {
        let expected = rows
            .checked_mul(cols)
            .expect("matrix dimensions overflow usize");
        assert_eq!(entries.len(), expected, "entry count mismatch");
        Self {
            rows,
            cols,
            entries,
        }
    }

    pub fn zeros(arena: &Arena, rows: usize, cols: usize) -> Self {
        let _ = arena;
        let len = rows
            .checked_mul(cols)
            .expect("matrix dimensions overflow usize");
        Self {
            rows,
            cols,
            entries: vec![ExprId::ZERO; len],
        }
    }

    pub fn identity(arena: &Arena, n: usize) -> Self {
        let len = n.checked_mul(n).expect("matrix dimensions overflow usize");
        let mut entries = vec![ExprId::ZERO; len];
        for i in 0..n {
            entries[i * n + i] = ExprId::ONE;
        }
        let _ = arena;
        Self {
            rows: n,
            cols: n,
            entries,
        }
    }

    #[inline]
    pub fn get(&self, r: usize, c: usize) -> ExprId {
        self.entries[r * self.cols + c]
    }

    #[inline]
    pub fn set(&mut self, r: usize, c: usize, v: ExprId) {
        self.entries[r * self.cols + c] = v;
    }

    pub fn row(&self, r: usize) -> &[ExprId] {
        &self.entries[r * self.cols..(r + 1) * self.cols]
    }

    pub fn is_square(&self) -> bool {
        self.rows == self.cols
    }
}

// ----------------------------------------------------------------------
// Rational functions over Q
// ----------------------------------------------------------------------

#[derive(Clone, Debug)]
struct RatFun {
    num: MPoly,
    den: MPoly,
}

fn is_constant_poly(p: &MPoly) -> bool {
    p.len() == 0 || (p.len() == 1 && p.exps_of(0).iter().all(|&e| e == 0))
}

fn one_poly(p: &MPoly) -> MPoly {
    MPoly::one(&p.ctx)
}

fn zero_poly(p: &MPoly) -> MPoly {
    MPoly::zero(&p.ctx)
}

impl RatFun {
    fn zero(ctx: &MPolyCtx) -> Self {
        Self {
            num: MPoly::zero(ctx),
            den: MPoly::one(ctx),
        }
    }

    fn one(ctx: &MPolyCtx) -> Self {
        Self {
            num: MPoly::one(ctx),
            den: MPoly::one(ctx),
        }
    }

    fn constant(ctx: &MPolyCtx, c: Coeff8) -> Self {
        Self {
            num: MPoly::constant(ctx, c),
            den: MPoly::one(ctx),
        }
    }

    fn is_zero(&self) -> bool {
        self.num.is_empty()
    }

    fn normalize(&mut self, arena: &Arena) {
        let big = &arena.base_big;
        if self.num.is_empty() {
            self.den = one_poly(&self.num);
            return;
        }
        if self.den.is_empty() {
            self.den = one_poly(&self.num);
            return;
        }
        self.num.normalize(arena);
        self.den.normalize(arena);
        loop {
            if is_constant_poly(&self.den) {
                let d = self.den.coeff_of(0);
                if d.is_zero(big) {
                    self.num = zero_poly(&self.num);
                    self.den = one_poly(&self.num);
                    return;
                }
                if d.is_one(big) {
                    self.den = one_poly(&self.num);
                    return;
                }
                let inv = Coeff8::ONE.div(d, big).unwrap_or(Coeff8::ONE);
                for i in 0..self.num.len() {
                    self.num.coeffs[i] = self.num.coeffs[i].mul(inv, big);
                }
                self.den = one_poly(&self.num);
                return;
            }
            let g = zym_factor::gcd(&self.num, &self.den, arena);
            if g.is_empty() || is_constant_poly(&g) {
                return;
            }
            let (Some(n), Some(d)) = (self.num.divides(&g, big), self.den.divides(&g, big)) else {
                return;
            };
            self.num = n;
            self.den = d;
        }
    }

    fn neg(&self, arena: &Arena) -> Self {
        let mut out = self.clone();
        for i in 0..out.num.len() {
            out.num.coeffs[i] = out.num.coeffs[i].neg(&arena.base_big);
        }
        out
    }

    fn add(&self, other: &Self, arena: &Arena) -> Self {
        let n1 = mpoly_mul(&self.num, &other.den, arena);
        let n2 = mpoly_mul(&other.num, &self.den, arena);
        let num = add_polys(&n1, &n2, arena);
        let den = mpoly_mul(&self.den, &other.den, arena);
        let mut out = Self { num, den };
        out.normalize(arena);
        out
    }

    fn sub(&self, other: &Self, arena: &Arena) -> Self {
        self.add(&other.neg(arena), arena)
    }

    fn mul(&self, other: &Self, arena: &Arena) -> Self {
        let num = mpoly_mul(&self.num, &other.num, arena);
        let den = mpoly_mul(&self.den, &other.den, arena);
        let mut out = Self { num, den };
        out.normalize(arena);
        out
    }

    fn div(&self, other: &Self, arena: &Arena) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        let num = mpoly_mul(&self.num, &other.den, arena);
        let den = mpoly_mul(&self.den, &other.num, arena);
        let mut out = Self { num, den };
        out.normalize(arena);
        Some(out)
    }

    fn pow(&self, exp: i64, arena: &Arena) -> Option<Self> {
        if exp == 0 {
            return Some(Self::one(&self.num.ctx));
        }
        let base = if exp < 0 {
            if self.is_zero() {
                return None;
            }
            Self {
                num: self.den.clone(),
                den: self.num.clone(),
            }
        } else {
            self.clone()
        };
        let mut e = exp.unsigned_abs();
        let mut acc = Self::one(&self.num.ctx);
        let mut cur = base;
        while e > 0 {
            if e & 1 == 1 {
                acc = acc.mul(&cur, arena);
            }
            e >>= 1;
            if e > 0 {
                cur = cur.mul(&cur, arena);
            }
        }
        Some(acc)
    }

    fn to_expr(&self, arena: &Arena, kind: RegionKind, gens: &[ExprId]) -> ExprId {
        if self.num.is_empty() {
            return ExprId::ZERO;
        }
        let num = self.num.to_dag(arena, kind, gens);
        if is_constant_poly(&self.den) && self.den.coeff_of(0) == Coeff8::ONE {
            return num;
        }
        let den = self.den.to_dag(arena, kind, gens);
        let inv = arena.pow(kind, den, arena.int(kind, -1));
        arena.mul(kind, &[num, inv])
    }
}

#[derive(Clone, Debug)]
struct RatMat {
    rows: usize,
    cols: usize,
    data: Vec<RatFun>,
}

impl RatMat {
    fn zero(ctx: &MPolyCtx, rows: usize, cols: usize) -> Self {
        let len = rows
            .checked_mul(cols)
            .expect("matrix dimensions overflow usize");
        Self {
            rows,
            cols,
            data: vec![RatFun::zero(ctx); len],
        }
    }

    fn identity(ctx: &MPolyCtx, n: usize) -> Self {
        let mut m = Self::zero(ctx, n, n);
        for i in 0..n {
            m.data[i * n + i] = RatFun::one(ctx);
        }
        m
    }

    fn get(&self, r: usize, c: usize) -> &RatFun {
        &self.data[r * self.cols + c]
    }

    fn set(&mut self, r: usize, c: usize, v: RatFun) {
        self.data[r * self.cols + c] = v;
    }

    fn swap_rows(&mut self, a: usize, b: usize) {
        if a == b {
            return;
        }
        for c in 0..self.cols {
            self.data.swap(a * self.cols + c, b * self.cols + c);
        }
    }

    fn mul(&self, other: &Self, arena: &Arena) -> Self {
        debug_assert_eq!(self.cols, other.rows);
        let ctx = &self.data[0].num.ctx;
        let mut out = Self::zero(ctx, self.rows, other.cols);
        for i in 0..self.rows {
            for k in 0..self.cols {
                let a = self.get(i, k);
                if a.is_zero() {
                    continue;
                }
                for j in 0..other.cols {
                    let b = other.get(k, j);
                    if b.is_zero() {
                        continue;
                    }
                    let prod = a.mul(b, arena);
                    let cur = out.get(i, j).clone();
                    out.set(i, j, cur.add(&prod, arena));
                }
            }
        }
        out
    }

    fn trace(&self, arena: &Arena) -> RatFun {
        let ctx = &self.data[0].num.ctx;
        let mut acc = RatFun::zero(ctx);
        for i in 0..self.rows.min(self.cols) {
            acc = acc.add(self.get(i, i), arena);
        }
        acc
    }
}

fn expr_exponent(arena: &Arena, id: ExprId) -> Option<i64> {
    let c = arena.coeff_of(id)?;
    c.to_i64(arena.big_of_coeff(c))
}

fn gen_index_of(arena: &Arena, gens: &[ExprId]) -> HashMap<u32, usize> {
    let mut gen_index: HashMap<u32, usize> = HashMap::with_capacity(gens.len());
    for (i, &g) in gens.iter().enumerate() {
        if arena.op(g) == Op::Sym {
            gen_index.insert(arena.node(g).payload, i);
        }
    }
    gen_index
}

fn ratfun_from_expr(
    arena: &Arena,
    root: ExprId,
    gens: &[ExprId],
    ctx: &MPolyCtx,
) -> Option<RatFun> {
    ratfun_from_expr_indexed(arena, root, ctx, &gen_index_of(arena, gens))
}

fn ratfun_from_expr_indexed(
    arena: &Arena,
    root: ExprId,
    ctx: &MPolyCtx,
    gen_index: &HashMap<u32, usize>,
) -> Option<RatFun> {
    let mut memo: HashMap<ExprId, RatFun> = HashMap::new();
    for item in arena.post_order(root) {
        let (id, _) = item.ok()?;
        if memo.contains_key(&id) {
            continue;
        }
        let n = arena.node(id);
        let value = match n.op() {
            Op::Zero => RatFun::zero(ctx),
            Op::Int | Op::Rat => RatFun::constant(ctx, arena.coeff_of(id)?),
            Op::Sym => {
                let gi = *gen_index.get(&n.payload)?;
                let mut exp = vec![0u64; ctx.nvars];
                exp[gi] = 1;
                let mut p = MPoly::new(ctx.clone());
                p.push_term(&ctx.pack(&exp), Coeff8::ONE);
                RatFun {
                    num: p,
                    den: MPoly::one(ctx),
                }
            }
            Op::Add => {
                let mut acc: Option<RatFun> = None;
                for &c in arena.children_of(id) {
                    let v = memo.get(&c)?.clone();
                    acc = Some(match acc {
                        Some(a) => a.add(&v, arena),
                        None => v,
                    });
                }
                acc.unwrap_or_else(|| RatFun::zero(ctx))
            }
            Op::Mul => {
                let mut acc: Option<RatFun> = None;
                for &c in arena.children_of(id) {
                    let v = memo.get(&c)?.clone();
                    acc = Some(match acc {
                        Some(a) => a.mul(&v, arena),
                        None => v,
                    });
                }
                acc.unwrap_or_else(|| RatFun::one(ctx))
            }
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() != 2 {
                    return None;
                }
                let base = memo.get(&ch[0])?.clone();
                let e = expr_exponent(arena, ch[1])?;
                base.pow(e, arena)?
            }
            Op::Fun | Op::Ext => return None,
        };
        memo.insert(id, value);
    }
    memo.get(&root).cloned()
}

fn ratmat_from_exprs(
    arena: &Arena,
    rows: usize,
    cols: usize,
    entries: &[ExprId],
    gens: &[ExprId],
    ctx: &MPolyCtx,
) -> Option<RatMat> {
    let gen_index = gen_index_of(arena, gens);
    let mut data = Vec::with_capacity(entries.len());
    for &e in entries {
        data.push(ratfun_from_expr_indexed(arena, e, ctx, &gen_index)?);
    }
    Some(RatMat { rows, cols, data })
}

// ----------------------------------------------------------------------
// Matrix algorithms over rational functions
// ----------------------------------------------------------------------

fn det_rat(m: &RatMat, arena: &Arena) -> RatFun {
    let n = m.rows;
    let ctx = &m.data[0].num.ctx;
    if n == 0 {
        return RatFun::one(ctx);
    }
    assert_eq!(m.rows, m.cols, "determinant requires a square matrix");
    if n == 1 {
        return m.get(0, 0).clone();
    }
    if n == 2 {
        let a = m.get(0, 0).mul(m.get(1, 1), arena);
        let b = m.get(0, 1).mul(m.get(1, 0), arena);
        return a.sub(&b, arena);
    }
    if n == 3 {
        let t1 = m.get(0, 0).mul(m.get(1, 1), arena).mul(m.get(2, 2), arena);
        let t2 = m.get(0, 1).mul(m.get(1, 2), arena).mul(m.get(2, 0), arena);
        let t3 = m.get(0, 2).mul(m.get(1, 0), arena).mul(m.get(2, 1), arena);
        let t4 = m.get(0, 2).mul(m.get(1, 1), arena).mul(m.get(2, 0), arena);
        let t5 = m.get(0, 0).mul(m.get(1, 2), arena).mul(m.get(2, 1), arena);
        let t6 = m.get(0, 1).mul(m.get(1, 0), arena).mul(m.get(2, 2), arena);
        return t1
            .add(&t2, arena)
            .add(&t3, arena)
            .sub(&t4, arena)
            .sub(&t5, arena)
            .sub(&t6, arena);
    }
    // Fraction-free Bareiss elimination.
    let mut a = m.clone();
    let mut sign = RatFun::one(ctx);
    let mut prev = RatFun::one(ctx);
    for k in 0..n - 1 {
        if a.get(k, k).is_zero() {
            let mut found = None;
            for i in k + 1..n {
                if !a.get(i, k).is_zero() {
                    found = Some(i);
                    break;
                }
            }
            let Some(i) = found else {
                return RatFun::zero(ctx);
            };
            a.swap_rows(k, i);
            sign = sign.neg(arena);
        }
        let pivot = a.get(k, k).clone();
        for i in k + 1..n {
            let aik = a.get(i, k).clone();
            for j in k + 1..n {
                let first = pivot.mul(a.get(i, j), arena);
                let second = aik.mul(a.get(k, j), arena);
                let numer = first.sub(&second, arena);
                let value = numer.div(&prev, arena).unwrap_or_else(|| RatFun::zero(ctx));
                a.set(i, j, value);
            }
        }
        prev = pivot;
    }
    sign.mul(a.get(n - 1, n - 1), arena)
}

/// Fraction-free Bareiss determinant for a polynomial matrix.
///
/// All entries are already polynomials, so running the elimination directly
/// on [`MPoly`] avoids the rational-function normalisation (and its polynomial
/// GCDs) that [`det_rat`] performs at every step. Exact division by the
/// previous pivot is guaranteed by Bareiss; `None` if it ever fails so the
/// caller can fall back.
fn det_poly_bareiss(m: &[MPoly], n: usize, arena: &Arena) -> Option<MPoly> {
    let ctx = &m[0].ctx;
    let big = &arena.base_big;
    let mut a = m.to_vec();
    let mut sign = false;
    let mut prev = MPoly::one(ctx);
    for k in 0..n - 1 {
        if a[k * n + k].is_empty() {
            let mut found = None;
            for i in k + 1..n {
                if !a[i * n + k].is_empty() {
                    found = Some(i);
                    break;
                }
            }
            let Some(i) = found else {
                return Some(MPoly::zero(ctx));
            };
            for c in 0..n {
                a.swap(k * n + c, i * n + c);
            }
            sign = !sign;
        }
        let pivot = a[k * n + k].clone();
        for i in k + 1..n {
            for j in k + 1..n {
                let first = mpoly_mul(&pivot, &a[i * n + j], arena);
                let second = mpoly_mul(&a[i * n + k], &a[k * n + j], arena);
                let numer = add_polys(&first, &poly_neg(&second, big), arena);
                a[i * n + j] = numer.divides(&prev, big)?;
            }
        }
        prev = pivot;
    }
    let det = a[n * n - 1].clone();
    Some(if sign { poly_neg(&det, big) } else { det })
}

fn rref_rat(m: &RatMat, arena: &Arena) -> (RatMat, Vec<usize>) {
    let ctx = &m.data[0].num.ctx;
    let mut a = m.clone();
    let mut pivot_row = 0usize;
    let mut pivots = Vec::new();
    for col in 0..a.cols {
        if pivot_row >= a.rows {
            break;
        }
        let mut found = None;
        for r in pivot_row..a.rows {
            if !a.get(r, col).is_zero() {
                found = Some(r);
                break;
            }
        }
        let Some(r) = found else { continue };
        a.swap_rows(pivot_row, r);
        let pivot = a.get(pivot_row, col).clone();
        for j in col..a.cols {
            let v = a.get(pivot_row, j).clone();
            let q = v.div(&pivot, arena).unwrap_or_else(|| RatFun::zero(ctx));
            a.set(pivot_row, j, q);
        }
        for i in 0..a.rows {
            if i == pivot_row {
                continue;
            }
            let f = a.get(i, col).clone();
            if f.is_zero() {
                continue;
            }
            for j in col..a.cols {
                let prod = f.mul(a.get(pivot_row, j), arena);
                let v = a.get(i, j).sub(&prod, arena);
                a.set(i, j, v);
            }
        }
        pivots.push(col);
        pivot_row += 1;
    }
    (a, pivots)
}

fn solve_rat(a: &RatMat, b: &[RatFun], arena: &Arena) -> Option<Vec<RatFun>> {
    assert_eq!(a.rows, b.len(), "rhs length mismatch");
    let ctx = &a.data[0].num.ctx;
    let mut aug = RatMat::zero(ctx, a.rows, a.cols + 1);
    for i in 0..a.rows {
        for j in 0..a.cols {
            aug.set(i, j, a.get(i, j).clone());
        }
        aug.set(i, a.cols, b[i].clone());
    }
    let (r, pivots) = rref_rat(&aug, arena);
    // Strict contract: the coefficient matrix must have a pivot in every
    // column (full column rank). An underdetermined system has infinitely
    // many solutions; returning one arbitrary particular solution silently
    // discards the affine family, so it is rejected here. Use
    // `gauss_jordan_solve` to obtain the parametrised family.
    if pivots.len() != a.cols || pivots.iter().any(|&c| c == a.cols) {
        return None;
    }
    let mut x = vec![RatFun::zero(ctx); a.cols];
    for (row, &col) in pivots.iter().enumerate() {
        x[col] = r.get(row, a.cols).clone();
    }
    Some(x)
}

fn inv_rat(m: &RatMat, arena: &Arena) -> Option<RatMat> {
    if m.rows != m.cols {
        return None;
    }
    let n = m.rows;
    let ctx = &m.data[0].num.ctx;
    let mut aug = RatMat::zero(ctx, n, 2 * n);
    for i in 0..n {
        for j in 0..n {
            aug.set(i, j, m.get(i, j).clone());
        }
        aug.set(i, n + i, RatFun::one(ctx));
    }
    let (r, pivots) = rref_rat(&aug, arena);
    if pivots.len() != n || pivots.iter().any(|&c| c >= n) {
        return None;
    }
    let mut out = RatMat::zero(ctx, n, n);
    for i in 0..n {
        for j in 0..n {
            out.set(i, j, r.get(i, n + j).clone());
        }
    }
    Some(out)
}

fn nullspace_rat(m: &RatMat, arena: &Arena) -> Vec<Vec<RatFun>> {
    let ctx = &m.data[0].num.ctx;
    let (r, pivots) = rref_rat(m, arena);
    let mut free = Vec::new();
    for c in 0..m.cols {
        if !pivots.contains(&c) {
            free.push(c);
        }
    }
    let mut out = Vec::with_capacity(free.len());
    for f in free {
        let mut v = vec![RatFun::zero(ctx); m.cols];
        v[f] = RatFun::one(ctx);
        for (row, &pc) in pivots.iter().enumerate() {
            v[pc] = r.get(row, f).neg(arena);
        }
        out.push(v);
    }
    out
}

fn charpoly_coeffs_rat(m: &RatMat, arena: &Arena) -> Vec<RatFun> {
    let n = m.rows;
    let ctx = &m.data[0].num.ctx;
    let mut coeffs = Vec::with_capacity(n);
    let mut mk = RatMat::identity(ctx, n);
    for k in 1..=n {
        let am = m.mul(&mk, arena);
        let tr = am.trace(arena);
        let ck = tr.neg(arena).div(
            &RatFun::constant(ctx, Coeff8::from_i128(k as i128, &arena.base_big)),
            arena,
        );
        let ck = match ck {
            Some(v) => v,
            None => RatFun::zero(ctx),
        };
        coeffs.push(ck.clone());
        let mut next = am;
        for i in 0..n {
            let v = next.get(i, i).add(&ck, arena);
            next.set(i, i, v);
        }
        mk = next;
    }
    coeffs
}

// ----------------------------------------------------------------------
// Structural ExprId fallbacks
// ----------------------------------------------------------------------

fn expr_div(arena: &Arena, kind: RegionKind, a: ExprId, b: ExprId) -> ExprId {
    if b == ExprId::ONE {
        a
    } else {
        let inv = arena.pow(kind, b, arena.int(kind, -1));
        arena.mul(kind, &[a, inv])
    }
}

fn expr_mat_mul(
    arena: &Arena,
    kind: RegionKind,
    a: &[ExprId],
    ar: usize,
    ac: usize,
    b: &[ExprId],
    bc: usize,
) -> Vec<ExprId> {
    let mut out = vec![ExprId::ZERO; ar * bc];
    for i in 0..ar {
        for k in 0..ac {
            let av = a[i * ac + k];
            if av == ExprId::ZERO {
                continue;
            }
            for j in 0..bc {
                let bv = b[k * bc + j];
                if bv == ExprId::ZERO {
                    continue;
                }
                let prod = arena.mul(kind, &[av, bv]);
                let idx = i * bc + j;
                out[idx] = arena.add(kind, &[out[idx], prod]);
            }
        }
    }
    out
}

fn rref_expr(
    arena: &Arena,
    kind: RegionKind,
    rows: usize,
    cols: usize,
    entries: &[ExprId],
) -> (Vec<ExprId>, Vec<usize>) {
    let mut a = entries.to_vec();
    let mut pivot_row = 0usize;
    let mut pivots = Vec::new();
    for col in 0..cols {
        if pivot_row >= rows {
            break;
        }
        let mut found = None;
        for r in pivot_row..rows {
            if a[r * cols + col] != ExprId::ZERO {
                found = Some(r);
                break;
            }
        }
        let Some(r) = found else { continue };
        if r != pivot_row {
            for j in 0..cols {
                a.swap(pivot_row * cols + j, r * cols + j);
            }
        }
        let pivot = a[pivot_row * cols + col];
        for j in col..cols {
            let v = a[pivot_row * cols + j];
            a[pivot_row * cols + j] = expr_div(arena, kind, v, pivot);
        }
        for i in 0..rows {
            if i == pivot_row {
                continue;
            }
            let f = a[i * cols + col];
            if f == ExprId::ZERO {
                continue;
            }
            for j in col..cols {
                let prod = arena.mul(kind, &[f, a[pivot_row * cols + j]]);
                let v = arena.sub(kind, a[i * cols + j], prod);
                a[i * cols + j] = v;
            }
        }
        pivots.push(col);
        pivot_row += 1;
    }
    (a, pivots)
}

fn charpoly_coeffs_expr(
    arena: &Arena,
    kind: RegionKind,
    n: usize,
    entries: &[ExprId],
) -> Vec<ExprId> {
    let mut mk = vec![ExprId::ZERO; n * n];
    for i in 0..n {
        mk[i * n + i] = ExprId::ONE;
    }
    let mut coeffs = Vec::with_capacity(n);
    for k in 1..=n {
        let am = expr_mat_mul(arena, kind, entries, n, n, &mk, n);
        let mut tr = ExprId::ZERO;
        for i in 0..n {
            tr = arena.add(kind, &[tr, am[i * n + i]]);
        }
        let denom = arena.int(kind, k as i64);
        let ck = expr_div(arena, kind, arena.neg(kind, tr), denom);
        coeffs.push(ck);
        let mut next = am;
        for i in 0..n {
            next[i * n + i] = arena.add(kind, &[next[i * n + i], ck]);
        }
        mk = next;
    }
    coeffs
}

// ----------------------------------------------------------------------
// Arena plumbing
// ----------------------------------------------------------------------

fn collect_symbols(arena: &Arena, roots: &[ExprId]) -> Vec<zym_core::SymbolId> {
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<ExprId> = roots.to_vec();
    while let Some(id) = stack.pop() {
        let n = arena.node(id);
        if n.op() == Op::Sym {
            seen.insert(n.payload);
        }
        if !n.is_leaf() {
            for &c in arena.children_of(id) {
                stack.push(c);
            }
        }
    }
    let mut ids: Vec<zym_core::SymbolId> = seen.into_iter().map(zym_core::SymbolId).collect();
    ids.sort_by(|a, b| arena.symbols.name(*a).cmp(arena.symbols.name(*b)));
    ids
}

fn copy_in(arena: &Arena, src: &Arena, ids: &[ExprId]) -> Vec<ExprId> {
    ids.iter()
        .map(|&id| {
            arena
                .copy_expr_from(src, id, RegionKind::Base)
                .expect("symbolic matrix entry must be copyable into the private arena")
        })
        .collect()
}

fn copy_out(arena: &Arena, src: &Arena, ids: &[ExprId]) -> Vec<ExprId> {
    ids.iter()
        .map(|&id| {
            arena
                .copy_expr_from(src, id, RegionKind::Base)
                .expect("symbolic result must be copyable into the caller arena")
        })
        .collect()
}

fn setup_symbolic_ctx(arena: &Arena, entries: &[ExprId]) -> (Vec<ExprId>, MPolyCtx) {
    let syms = collect_symbols(arena, entries);
    let gens: Vec<ExprId> = syms
        .iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect();
    if gens.is_empty() {
        // Constant matrices still need a one-variable context.
        let dummy = arena.symbol("__zym_sym_matrix_dummy");
        return (
            vec![arena.intern_sym(RegionKind::Base, dummy)],
            MPolyCtx::with_bits(1, PolyOrdering::DegRevLex, 21),
        );
    }
    let n = gens.len();
    (gens, MPolyCtx::with_bits(n, PolyOrdering::DegRevLex, 21))
}

/// Determinant of a symbolic square matrix.
pub fn det(arena: &Arena, m: &SymMatrix) -> ExprId {
    assert!(m.is_square(), "determinant requires a square matrix");
    if m.rows == 0 {
        return ExprId::ONE;
    }
    let pa = private_arena();
    let priv_arena = pa.arena();
    let local = copy_in(priv_arena, arena, &m.entries);
    let (gens, ctx) = setup_symbolic_ctx(priv_arena, &local);
    let out = if let Some(rm) = ratmat_from_exprs(priv_arena, m.rows, m.cols, &local, &gens, &ctx) {
        // Polynomial matrices take the fraction-free path directly; the
        // rational fallback covers denominators and the `n <= 3` closed forms.
        let poly_det = if m.rows >= 4 && rm.data.iter().all(ratfun_is_poly) {
            let polys: Vec<MPoly> = rm.data.iter().map(|r| r.num.clone()).collect();
            det_poly_bareiss(&polys, m.rows, priv_arena)
                .map(|d| d.to_dag(priv_arena, RegionKind::Base, &gens))
        } else {
            None
        };
        match poly_det {
            Some(d) => d,
            None => det_rat(&rm, priv_arena).to_expr(priv_arena, RegionKind::Base, &gens),
        }
    } else if m.rows == 0 {
        ExprId::ONE
    } else {
        let coeffs = charpoly_coeffs_expr(priv_arena, RegionKind::Base, m.rows, &local);
        let det = coeffs.last().copied().unwrap_or(ExprId::ZERO);
        if m.rows % 2 == 0 {
            det
        } else {
            priv_arena.neg(RegionKind::Base, det)
        }
    };
    copy_out(arena, priv_arena, &[out])[0]
}

/// Reduced row echelon form and pivot columns.
pub fn rref(arena: &Arena, m: &SymMatrix) -> (SymMatrix, Vec<usize>) {
    if m.rows == 0 || m.cols == 0 {
        return (SymMatrix::new(m.rows, m.cols, Vec::new()), Vec::new());
    }
    let pa = private_arena();
    let priv_arena = pa.arena();
    let local = copy_in(priv_arena, arena, &m.entries);
    let (gens, ctx) = setup_symbolic_ctx(priv_arena, &local);
    let (entries, pivots) =
        if let Some(rm) = ratmat_from_exprs(priv_arena, m.rows, m.cols, &local, &gens, &ctx) {
            let (r, p) = rref_rat(&rm, priv_arena);
            let entries = r
                .data
                .iter()
                .map(|v| v.to_expr(priv_arena, RegionKind::Base, &gens))
                .collect();
            (entries, p)
        } else {
            rref_expr(priv_arena, RegionKind::Base, m.rows, m.cols, &local)
        };
    let copied = copy_out(arena, priv_arena, &entries);
    (SymMatrix::new(m.rows, m.cols, copied), pivots)
}

/// Solves the square system `A x = b` exactly; `None` when the coefficient
/// matrix is not square or not full rank, or when the system is inconsistent.
pub fn solve(arena: &Arena, m: &SymMatrix, b: &[ExprId]) -> Option<Vec<ExprId>> {
    assert_eq!(m.rows, b.len(), "rhs length mismatch");
    if m.rows != m.cols {
        return None;
    }
    if m.rows == 0 {
        return Some(vec![ExprId::ZERO; m.cols]);
    }
    if m.cols == 0 {
        return if b.iter().all(|&v| v == ExprId::ZERO) {
            Some(Vec::new())
        } else {
            None
        };
    }
    let pa = private_arena();
    let priv_arena = pa.arena();
    let mut inputs = m.entries.clone();
    inputs.extend_from_slice(b);
    let local = copy_in(priv_arena, arena, &inputs);
    let local_a = &local[..m.entries.len()];
    let local_b = &local[m.entries.len()..];
    let (gens, ctx) = setup_symbolic_ctx(priv_arena, &local);
    let entries =
        if let Some(rm) = ratmat_from_exprs(priv_arena, m.rows, m.cols, local_a, &gens, &ctx) {
            let rhs: Option<Vec<RatFun>> = local_b
                .iter()
                .map(|&e| ratfun_from_expr(priv_arena, e, &gens, &ctx))
                .collect();
            let rhs = rhs?;
            let sol = if m.rows == m.cols
                && rm.data.iter().all(ratfun_is_poly)
                && rhs.iter().all(ratfun_is_poly)
            {
                let a_polys: Vec<MPoly> = rm.data.iter().map(|r| r.num.clone()).collect();
                let b_polys: Vec<MPoly> = rhs.iter().map(|r| r.num.clone()).collect();
                match solve_poly_bareiss(&a_polys, &b_polys, m.rows, priv_arena) {
                    Some(v) => v,
                    None => solve_rat(&rm, &rhs, priv_arena)?,
                }
            } else {
                solve_rat(&rm, &rhs, priv_arena)?
            };
            sol.iter()
                .map(|v| v.to_expr(priv_arena, RegionKind::Base, &gens))
                .collect::<Vec<_>>()
        } else {
            let mut aug = vec![ExprId::ZERO; m.rows * (m.cols + 1)];
            for i in 0..m.rows {
                for j in 0..m.cols {
                    aug[i * (m.cols + 1) + j] = local_a[i * m.cols + j];
                }
                aug[i * (m.cols + 1) + m.cols] = local_b[i];
            }
            let (r, pivots) = rref_expr(priv_arena, RegionKind::Base, m.rows, m.cols + 1, &aug);
            if pivots.len() != m.cols || pivots.iter().any(|&c| c == m.cols) {
                return None;
            }
            let mut x = vec![ExprId::ZERO; m.cols];
            for (row, &col) in pivots.iter().enumerate() {
                x[col] = r[row * (m.cols + 1) + m.cols];
            }
            x
        };
    Some(copy_out(arena, priv_arena, &entries))
}

/// Failure modes of [`gauss_jordan_solve`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GaussJordanError {
    /// The reduced augmented system has a pivot in the right-hand-side column.
    Inconsistent,
}

/// General solution of `A x = b`, matching SymPy's `gauss_jordan_solve`.
#[derive(Clone, Debug)]
pub struct GaussJordanSolution {
    /// `x` as a column matrix; free variables are expressed through `params`.
    pub solution: SymMatrix,
    /// Column matrix of fresh parameters `tau0, tau1, ...`.
    pub params: SymMatrix,
    /// Column indices of `A` that are free (non-pivot).
    pub free_columns: Vec<usize>,
}

fn fresh_parameter(arena: &Arena, counter: &mut usize) -> ExprId {
    loop {
        let name = format!("tau{counter}");
        *counter += 1;
        if arena.symbols.lookup(&name).is_none() {
            let sym = arena.symbol(&name);
            return arena.intern_sym(RegionKind::Base, sym);
        }
    }
}

/// Reduced-row-echelon parametrisation of every solution of `A x = b`.
///
/// Inconsistent systems return [`GaussJordanError::Inconsistent`]. A
/// consistent rank-deficient system returns a particular solution plus a
/// fresh parameter per free column, so callers never silently lose the affine
/// solution family (unlike [`solve`], which requires full rank).
pub fn gauss_jordan_solve(
    arena: &Arena,
    m: &SymMatrix,
    b: &[ExprId],
) -> Result<GaussJordanSolution, GaussJordanError> {
    assert_eq!(m.rows, b.len(), "rhs length mismatch");
    gauss_jordan_solve_matrix(arena, m, &SymMatrix::new(m.rows, 1, b.to_vec()))
}

/// Multi-column variant: solves `A X = B` for a `rows x cols` right-hand side.
///
/// SymPy parametrises free variables per RHS column (`tau0`, `tau1`, ...) and
/// returns the parameters as a `free x cols` matrix; the same layout is used
/// here so callers can substitute each column independently.
pub fn gauss_jordan_solve_matrix(
    arena: &Arena,
    m: &SymMatrix,
    b: &SymMatrix,
) -> Result<GaussJordanSolution, GaussJordanError> {
    assert_eq!(m.rows, b.rows, "rhs row mismatch");
    let rhs_cols = b.cols;
    let aug_cols = m.cols + rhs_cols;
    let mut entries = Vec::with_capacity(m.rows * aug_cols);
    for r in 0..m.rows {
        for c in 0..m.cols {
            entries.push(m.get(r, c));
        }
        for c in 0..rhs_cols {
            entries.push(b.get(r, c));
        }
    }
    let (r, pivots) = rref(arena, &SymMatrix::new(m.rows, aug_cols, entries));
    if pivots.iter().any(|&c| c >= m.cols) {
        return Err(GaussJordanError::Inconsistent);
    }
    let free_columns: Vec<usize> = (0..m.cols).filter(|c| !pivots.contains(c)).collect();
    let mut counter = 0usize;
    let mut params = Vec::with_capacity(free_columns.len() * rhs_cols);
    for _ in &free_columns {
        for _ in 0..rhs_cols {
            params.push(fresh_parameter(arena, &mut counter));
        }
    }
    let mut solution = vec![ExprId::ZERO; m.cols * rhs_cols];
    for (row, &col) in pivots.iter().enumerate() {
        for rhs_col in 0..rhs_cols {
            let mut value = r.get(row, m.cols + rhs_col);
            for (index, &free_col) in free_columns.iter().enumerate() {
                let coeff = r.get(row, free_col);
                if coeff == ExprId::ZERO {
                    continue;
                }
                let term = arena.mul(
                    RegionKind::Base,
                    &[coeff, params[index * rhs_cols + rhs_col]],
                );
                value = arena.sub(RegionKind::Base, value, term);
            }
            solution[col * rhs_cols + rhs_col] = value;
        }
    }
    for (index, &col) in free_columns.iter().enumerate() {
        for rhs_col in 0..rhs_cols {
            solution[col * rhs_cols + rhs_col] = params[index * rhs_cols + rhs_col];
        }
    }
    Ok(GaussJordanSolution {
        solution: SymMatrix::new(m.cols, rhs_cols, solution),
        params: SymMatrix::new(free_columns.len(), rhs_cols, params),
        free_columns,
    })
}

/// Inverse of a symbolic square matrix.
pub fn inv(arena: &Arena, m: &SymMatrix) -> Option<SymMatrix> {
    if !m.is_square() {
        return None;
    }
    let pa = private_arena();
    let priv_arena = pa.arena();
    let local = copy_in(priv_arena, arena, &m.entries);
    let (gens, ctx) = setup_symbolic_ctx(priv_arena, &local);
    let n = m.rows;
    if n == 0 {
        return Some(SymMatrix::new(0, 0, Vec::new()));
    }
    let entries = if let Some(rm) = ratmat_from_exprs(priv_arena, n, n, &local, &gens, &ctx) {
        let inv = inv_rat(&rm, priv_arena)?;
        inv.data
            .iter()
            .map(|v| v.to_expr(priv_arena, RegionKind::Base, &gens))
            .collect::<Vec<_>>()
    } else {
        let mut aug = vec![ExprId::ZERO; n * 2 * n];
        for i in 0..n {
            for j in 0..n {
                aug[i * 2 * n + j] = local[i * n + j];
            }
            aug[i * 2 * n + n + i] = ExprId::ONE;
        }
        let (r, pivots) = rref_expr(priv_arena, RegionKind::Base, n, 2 * n, &aug);
        if pivots.len() != n || pivots.iter().any(|&c| c >= n) {
            return None;
        }
        let mut out = vec![ExprId::ZERO; n * n];
        for i in 0..n {
            for j in 0..n {
                out[i * n + j] = r[i * 2 * n + n + j];
            }
        }
        out
    };
    let copied = copy_out(arena, priv_arena, &entries);
    Some(SymMatrix::new(n, n, copied))
}

/// A basis of the nullspace of `m`.
pub fn nullspace(arena: &Arena, m: &SymMatrix) -> Vec<Vec<ExprId>> {
    if m.cols == 0 {
        return Vec::new();
    }
    if m.rows == 0 {
        return (0..m.cols)
            .map(|c| {
                let mut v = vec![ExprId::ZERO; m.cols];
                v[c] = ExprId::ONE;
                v
            })
            .collect();
    }
    let pa = private_arena();
    let priv_arena = pa.arena();
    let local = copy_in(priv_arena, arena, &m.entries);
    let (gens, ctx) = setup_symbolic_ctx(priv_arena, &local);
    let vectors: Vec<Vec<ExprId>> =
        if let Some(rm) = ratmat_from_exprs(priv_arena, m.rows, m.cols, &local, &gens, &ctx) {
            nullspace_rat(&rm, priv_arena)
                .into_iter()
                .map(|v| {
                    v.iter()
                        .map(|x| x.to_expr(priv_arena, RegionKind::Base, &gens))
                        .collect()
                })
                .collect()
        } else {
            let (r, pivots) = rref_expr(priv_arena, RegionKind::Base, m.rows, m.cols, &local);
            let mut out = Vec::new();
            for c in 0..m.cols {
                if pivots.contains(&c) {
                    continue;
                }
                let mut v = vec![ExprId::ZERO; m.cols];
                v[c] = ExprId::ONE;
                for (row, &pc) in pivots.iter().enumerate() {
                    v[pc] = priv_arena.neg(RegionKind::Base, r[row * m.cols + c]);
                }
                out.push(v);
            }
            out
        };
    vectors
        .into_iter()
        .map(|v| copy_out(arena, priv_arena, &v))
        .collect()
}

fn ratfun_is_poly(r: &RatFun) -> bool {
    is_constant_poly(&r.den) && r.den.coeff_of(0) == Coeff8::ONE
}

fn poly_neg(p: &MPoly, big: &BigArena) -> MPoly {
    let mut out = p.clone();
    for coeff in out.coeffs.iter_mut() {
        *coeff = coeff.neg(big);
    }
    out
}

fn poly_scale_rat(p: &MPoly, num: i64, den: i64, arena: &Arena) -> MPoly {
    if p.is_empty() {
        return MPoly::zero(&p.ctx);
    }
    let big = &arena.base_big;
    let c = Coeff8::from_rat_i128(num as i128, den as i128, big).expect("non-zero rational scale");
    let mut out = p.clone();
    for coeff in out.coeffs.iter_mut() {
        *coeff = coeff.mul(c, big);
    }
    out
}

fn poly_mat_mul(a: &[MPoly], b: &[MPoly], n: usize, arena: &Arena) -> Vec<MPoly> {
    let ctx = &a[0].ctx;
    let mut out = vec![MPoly::zero(ctx); n * n];
    for i in 0..n {
        for j in 0..n {
            let mut acc = MPoly::with_capacity(ctx.clone(), 8);
            let mut exp = vec![0u64; ctx.words_per_exp];
            let big = &arena.base_big;
            for k in 0..n {
                let av = &a[i * n + k];
                if av.is_empty() {
                    continue;
                }
                let bv = &b[k * n + j];
                if bv.is_empty() {
                    continue;
                }
                for ta in 0..av.len() {
                    for tb in 0..bv.len() {
                        zym_poly::monomial::monomial_add_into(
                            ctx,
                            av.exps_of(ta),
                            bv.exps_of(tb),
                            &mut exp,
                        );
                        let c = av.coeff_of(ta).mul(bv.coeff_of(tb), big);
                        acc.push_term(&exp, c);
                    }
                }
            }
            acc.normalize(arena);
            out[i * n + j] = acc;
        }
    }
    out
}

fn poly_trace(a: &[MPoly], n: usize, arena: &Arena) -> MPoly {
    let ctx = &a[0].ctx;
    let mut acc = MPoly::zero(ctx);
    for i in 0..n {
        acc = add_polys(&acc, &a[i * n + i], arena);
    }
    acc
}

fn charpoly_coeffs_poly(a: &[MPoly], n: usize, arena: &Arena) -> Vec<MPoly> {
    let ctx = &a[0].ctx;
    let mut mk = vec![MPoly::zero(ctx); n * n];
    for i in 0..n {
        mk[i * n + i] = MPoly::one(ctx);
    }
    let mut coeffs = Vec::with_capacity(n);
    for k in 1..=n {
        let am = poly_mat_mul(a, &mk, n, arena);
        let tr = poly_trace(&am, n, arena);
        let ck = poly_scale_rat(&tr, -1, k as i64, arena);
        let mut next = am;
        for i in 0..n {
            next[i * n + i] = add_polys(&next[i * n + i], &ck, arena);
        }
        coeffs.push(ck);
        mk = next;
    }
    coeffs
}

fn solve_poly_bareiss(a: &[MPoly], b: &[MPoly], n: usize, arena: &Arena) -> Option<Vec<RatFun>> {
    let ctx = &a[0].ctx;
    let big = &arena.base_big;
    let cols = n + 1;
    let mut aug = vec![MPoly::zero(ctx); n * cols];
    for i in 0..n {
        for j in 0..n {
            aug[i * cols + j] = a[i * n + j].clone();
        }
        aug[i * cols + n] = b[i].clone();
    }
    let mut prev = MPoly::one(ctx);
    for k in 0..n.saturating_sub(1) {
        let pivot = aug[k * cols + k].clone();
        if pivot.is_empty() {
            return None;
        }
        for i in k + 1..n {
            for j in k + 1..=n {
                let first = mpoly_mul(&pivot, &aug[i * cols + j], arena);
                let second = mpoly_mul(&aug[i * cols + k], &aug[k * cols + j], arena);
                let numer = add_polys(&first, &poly_neg(&second, big), arena);
                let value = numer.divides(&prev, big)?;
                aug[i * cols + j] = value;
            }
        }
        prev = pivot;
    }
    // Bareiss leaves `aug[n-1][n-1]` equal to `det(A)`, and every solution
    // component shares that denominator (Cramer). Back-substitute in the
    // polynomial domain, keeping `N_i = x_i * D` with `D = det(A)`:
    //
    //   N_{n-1} = aug[n-1][n]
    //   M_i     = aug[i][n] * D - sum_{j>i} aug[i][j] * N_j
    //   N_i     = M_i / aug[i][i]        (exact: aug[i][i] is a minor of D)
    //
    // This replaces a chain of rational cross-multiplications (each with its
    // own polynomial-GCD cancellation) with plain `MPoly` products, one exact
    // division and one cancellation per component.
    let det = aug[(n - 1) * cols + (n - 1)].clone();
    if det.is_empty() {
        return None;
    }
    let mut nums: Vec<MPoly> = vec![MPoly::zero(ctx); n];
    nums[n - 1] = aug[(n - 1) * cols + n].clone();
    for i in (0..n.saturating_sub(1)).rev() {
        let mut acc = mpoly_mul(&aug[i * cols + n], &det, arena);
        for j in i + 1..n {
            if aug[i * cols + j].is_empty() {
                continue;
            }
            let term = mpoly_mul(&aug[i * cols + j], &nums[j], arena);
            acc = add_polys(&acc, &poly_neg(&term, big), arena);
        }
        nums[i] = acc.divides(&aug[i * cols + i], big)?;
    }
    let mut x: Vec<RatFun> = Vec::with_capacity(n);
    for i in 0..n {
        let mut sol = RatFun {
            num: nums[i].clone(),
            den: det.clone(),
        };
        sol.normalize(arena);
        x.push(sol);
    }
    Some(x)
}

/// Coefficients of the characteristic polynomial in descending order:
/// `[1, c_1, ..., c_n]` for `var^n + c_1 var^(n-1) + ... + c_n`.
pub fn charpoly_coeffs(arena: &Arena, m: &SymMatrix) -> Vec<ExprId> {
    assert!(
        m.is_square(),
        "characteristic polynomial requires a square matrix"
    );
    let pa = private_arena();
    let priv_arena = pa.arena();
    let n = m.rows;
    if n == 0 {
        return vec![ExprId::ONE];
    }
    let local = copy_in(priv_arena, arena, &m.entries);
    let (gens, ctx) = setup_symbolic_ctx(priv_arena, &local);
    let internal: Vec<ExprId> =
        if let Some(rm) = ratmat_from_exprs(priv_arena, n, n, &local, &gens, &ctx) {
            if rm.data.iter().all(ratfun_is_poly) {
                let polys: Vec<MPoly> = rm.data.iter().map(|r| r.num.clone()).collect();
                charpoly_coeffs_poly(&polys, n, priv_arena)
                    .iter()
                    .map(|c| c.to_dag(priv_arena, RegionKind::Base, &gens))
                    .collect()
            } else {
                let coeffs = charpoly_coeffs_rat(&rm, priv_arena);
                coeffs
                    .iter()
                    .map(|c| c.to_expr(priv_arena, RegionKind::Base, &gens))
                    .collect()
            }
        } else {
            charpoly_coeffs_expr(priv_arena, RegionKind::Base, n, &local)
        };
    let mut out = Vec::with_capacity(n + 1);
    out.push(ExprId::ONE);
    out.extend(copy_out(arena, priv_arena, &internal));
    out
}

/// Characteristic polynomial `p(var) = det(var*I - A)`.
pub fn charpoly(arena: &Arena, m: &SymMatrix, var: ExprId) -> ExprId {
    assert!(
        m.is_square(),
        "characteristic polynomial requires a square matrix"
    );
    let coeffs = charpoly_coeffs(arena, m);
    let n = coeffs.len() - 1;
    let mut terms = Vec::with_capacity(n + 1);
    for (i, &c) in coeffs.iter().enumerate() {
        if c == ExprId::ZERO {
            continue;
        }
        let power = n - i;
        let vp = match power {
            0 => ExprId::ONE,
            1 => var,
            _ => arena.pow(
                RegionKind::Base,
                var,
                arena.int(RegionKind::Base, power as i64),
            ),
        };
        terms.push(arena.mul(RegionKind::Base, &[c, vp]));
    }
    arena.add(RegionKind::Base, &terms)
}

/// Canonical cross-engine signature of a rational function in `vars`.
///
/// The result is `"num/den"` with each polynomial serialized as lexicographically
/// ordered `coefficient@e0,e1,...` terms joined by `+`. This is the checksum
/// format used by the cross-library harness.
pub fn rational_function_signature(arena: &Arena, expr: ExprId, vars: &[ExprId]) -> Option<String> {
    let pa = private_arena();
    let priv_arena = pa.arena();
    let local_expr = copy_in(priv_arena, arena, &[expr])[0];
    let local_vars = copy_in(priv_arena, arena, vars);
    if local_vars.iter().any(|&v| priv_arena.op(v) != Op::Sym) {
        return None;
    }
    let n = local_vars.len().max(1);
    let ctx = MPolyCtx::with_bits(n, PolyOrdering::DegRevLex, 21);
    let gens = if local_vars.is_empty() {
        vec![priv_arena.intern_sym(RegionKind::Base, priv_arena.symbol("__sig_dummy"))]
    } else {
        local_vars.clone()
    };
    let mut rf = ratfun_from_expr(priv_arena, local_expr, &gens, &ctx)?;
    let big = &priv_arena.base_big;
    if !rf.num.is_empty() && !rf.den.is_empty() {
        // Canonicalize the denominator to monic so the signature is unique.
        let lc = rf.den.coeff_of(0);
        if !lc.is_one(big) {
            let inv = Coeff8::ONE.div(lc, big)?;
            for c in rf.num.coeffs.iter_mut() {
                *c = c.mul(inv, big);
            }
            for c in rf.den.coeffs.iter_mut() {
                *c = c.mul(inv, big);
            }
        }
    }
    let num = poly_signature(&rf.num, big);
    let den = poly_signature(&rf.den, big);
    Some(format!("{num}/{den}"))
}

fn poly_signature(p: &MPoly, big: &BigArena) -> String {
    if p.is_empty() {
        return "0".to_string();
    }
    let mut terms: Vec<(Vec<u32>, String)> = Vec::with_capacity(p.len());
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let c = p.coeff_of(i).to_bigval(big);
        let cs = if c.den == 1 {
            c.num.to_string()
        } else {
            format!("{}/{}", c.num, c.den)
        };
        terms.push((vars.iter().map(|&x| x as u32).collect(), cs));
    }
    terms.sort_by(|a, b| a.0.cmp(&b.0));
    terms
        .into_iter()
        .map(|(e, c)| {
            let mono = e
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",");
            format!("{c}@{mono}")
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Rewrites a rational expression in canonical cancelled form using exact
/// polynomial GCD cancellation. Returns the input unchanged when it is not a
/// rational function (for example when it contains `sin`).
pub fn simplify_rational_expr(arena: &Arena, e: ExprId) -> ExprId {
    let pa = private_arena();
    let priv_arena = pa.arena();
    let local = copy_in(priv_arena, arena, &[e]);
    let (gens, ctx) = setup_symbolic_ctx(priv_arena, &local);
    let Some(rf) = ratfun_from_expr(priv_arena, local[0], &gens, &ctx) else {
        return e;
    };
    let out = rf.to_expr(priv_arena, RegionKind::Base, &gens);
    copy_out(arena, priv_arena, &[out])[0]
}

/// Whether a rational expression is exactly zero.
pub fn is_zero_rational_expr(arena: &Arena, e: ExprId) -> bool {
    if e == ExprId::ZERO {
        return true;
    }
    let pa = private_arena();
    let priv_arena = pa.arena();
    let local = copy_in(priv_arena, arena, &[e]);
    let (gens, ctx) = setup_symbolic_ctx(priv_arena, &local);
    ratfun_from_expr(priv_arena, local[0], &gens, &ctx)
        .map(|r| r.is_zero())
        .unwrap_or(false)
}
