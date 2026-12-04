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

use std::collections::{BTreeMap, HashMap};

use zym_core::{private_arena, Arena, BigArena, Coeff8, ExprId, Op, RegionKind, SymbolId};
use zym_poly::ctx::{MPolyCtx, Ordering as PolyOrdering};
use zym_poly::mpoly::MPoly;
use zym_poly::{add_polys, mul as mpoly_mul};

/// Failure modes of the guarded symbolic solvers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinalgError {
    /// The arena/term/branch budget was exhausted by the requested work. No
    /// partial or unverified result is returned.
    CapacityExceeded,
    /// The requested system shape or algebraic structure is not supported.
    Unsupported,
}

/// Generic solution with its non-degeneracy conditions.
#[derive(Clone, Debug)]
pub struct GuardedSolveResult {
    /// Generic solution vector `x_i`, valid whenever every expression in
    /// `non_degeneracy` is nonzero.
    pub solution: Vec<ExprId>,
    /// Minimal deduplicated list of non-constant symbolic factors (Bareiss
    /// pivots and cleared row denominators) that must be nonzero for
    /// `solution` to be valid.
    pub non_degeneracy: Vec<ExprId>,
}

/// Alias matching the `zym::GuardedSolution` facade name.
pub type GuardedSolution = GuardedSolveResult;

/// Classification of one branch of a singular system.
#[derive(Clone, Debug)]
pub enum BranchOutcome {
    /// Unique solution under the branch's assumptions.
    Unique(Vec<ExprId>),
    /// Underdetermined (infinitely many solutions).
    Underdetermined { rref: SymMatrix, rank: usize },
    /// Inconsistent system (no solution on this singular locus).
    Inconsistent,
}

/// One branch of a pivot-guarded solve.
#[derive(Clone, Debug)]
pub struct SolveBranch {
    /// Equations assumed equal to zero on this branch (empty for the generic
    /// branch).
    pub equal_zero: Vec<ExprId>,
    /// Expressions assumed nonzero on this branch.
    pub nonzero: Vec<ExprId>,
    pub outcome: BranchOutcome,
}

/// Budget for [`SymMatrix::solve_branched`].
#[derive(Clone, Copy, Debug)]
pub struct BranchConfig {
    /// Maximum singular-branch recursion depth (1 = only the generic guards).
    pub max_depth: usize,
    /// Maximum number of returned branches, generic branch included.
    pub max_branches: usize,
    /// Skip branching on pivots with more than this many terms.
    pub max_pivot_terms: usize,
}

impl Default for BranchConfig {
    fn default() -> Self {
        Self {
            max_depth: 2,
            max_branches: 8,
            max_pivot_terms: 64,
        }
    }
}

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

/// Removes the monomial factor shared by `num` and `den`; `true` when any
/// factor was removed.
fn strip_common_monomial(num: &mut MPoly, den: &mut MPoly, big: &BigArena) -> bool {
    if num.is_empty() || den.is_empty() {
        return false;
    }
    let nvars = num.ctx.nvars;
    let mut min_num = vec![u64::MAX; nvars];
    let mut min_den = vec![u64::MAX; nvars];
    let mut vars = vec![0u64; nvars];
    for i in 0..num.len() {
        num.ctx.unpack(num.exps_of(i), &mut vars);
        for (j, &e) in vars.iter().enumerate() {
            min_num[j] = min_num[j].min(e);
        }
    }
    for i in 0..den.len() {
        den.ctx.unpack(den.exps_of(i), &mut vars);
        for (j, &e) in vars.iter().enumerate() {
            min_den[j] = min_den[j].min(e);
        }
    }
    let common: Vec<u64> = min_num
        .iter()
        .zip(&min_den)
        .map(|(&a, &b)| a.min(b))
        .collect();
    if common.iter().all(|&e| e == 0) {
        return false;
    }
    let mut term = MPoly::new(num.ctx.clone());
    term.push_term(&num.ctx.pack(&common), Coeff8::ONE);
    let (Some(n), Some(d)) = (num.divides(&term, big), den.divides(&term, big)) else {
        return false;
    };
    *num = n;
    *den = d;
    true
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
            // Large multivariate GCDs dominate the tail of a symbolic solve.
            // A common monomial factor is cheap to remove exactly. Once it is
            // gone, a single-term numerator or denominator is coprime to the
            // other side (any common factor would itself be a monomial).
            // For the remaining pairs a sample-point screen (exact integer
            // GCDs of integer-primitive evaluations) skips the expensive
            // Brown/Zippel call when no common factor can exist. The screen
            // only decides whether to simplify; a false negative leaves an
            // equivalent uncancelled fraction, never a wrong result.
            strip_common_monomial(&mut self.num, &mut self.den, big);
            if self.num.len() == 1 || self.den.len() == 1 {
                return;
            }
            let size = self.num.len() + self.den.len();
            if size > 192 {
                // Exact multivariate GCD over 15+ variables is far more
                // expensive than everything else in the solve. Leaving the
                // fraction uncancelled is algebraically equivalent; callers
                // that care about the normal form run their own `cancel`.
                return;
            }
            if zym_factor::zpoly::coprime_at_sample_points(&self.num, &self.den, arena) {
                return;
            }
            let g = zym_factor::gcd(&self.num, &self.den, arena);
            if g.is_empty() || is_constant_poly(&g) {
                return;
            }
            let (Some(n), Some(d)) = (divides_q(&self.num, &g, big), divides_q(&self.den, &g, big))
            else {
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
    ratfun_from_expr_mapped(
        arena,
        root,
        ctx,
        gen_index,
        &HashMap::new(),
        &std::collections::HashSet::new(),
    )
}

fn generator_ratfun(ctx: &MPolyCtx, index: usize) -> RatFun {
    let mut exp = vec![0u64; ctx.nvars];
    exp[index] = 1;
    let mut p = MPoly::new(ctx.clone());
    p.push_term(&ctx.pack(&exp), Coeff8::ONE);
    RatFun {
        num: p,
        den: MPoly::one(ctx),
    }
}

/// Converts an expression into a rational function over the symbols in
/// `gen_index` plus a set of opaque atoms.
///
/// An atom is a maximal non-rational subexpression (`exp`, `sin`, a
/// non-integer power, ...) that is treated as an independent indeterminate.
/// Ring operations preserve every algebraic identity, so solving with atoms
/// is exact; it only misses identities that need the atom's analytic meaning
/// (`sin^2 + cos^2 = 1`). This is what keeps a phasor right-hand side such as
/// `exp(i*pi*phi/180)` on the sparse polynomial path instead of falling back
/// to the generic DAG elimination.
///
/// `covered` holds every node inside an atom. Those nodes are skipped: only
/// the atom root is entered into `memo`, and its descendants are never
/// looked up.
fn ratfun_from_expr_mapped(
    arena: &Arena,
    root: ExprId,
    ctx: &MPolyCtx,
    gen_index: &HashMap<u32, usize>,
    atoms: &HashMap<ExprId, usize>,
    covered: &std::collections::HashSet<ExprId>,
) -> Option<RatFun> {
    let mut memo: HashMap<ExprId, RatFun> = HashMap::new();
    for item in arena.post_order(root) {
        let (id, _) = item.ok()?;
        if memo.contains_key(&id) {
            continue;
        }
        if covered.contains(&id) && !atoms.contains_key(&id) {
            continue;
        }
        if let Some(&index) = atoms.get(&id) {
            memo.insert(id, generator_ratfun(ctx, index));
            continue;
        }
        let n = arena.node(id);
        let value = match n.op() {
            Op::Zero => RatFun::zero(ctx),
            Op::Int | Op::Rat => RatFun::constant(ctx, arena.coeff_of(id)?),
            Op::Sym => {
                let gi = *gen_index.get(&n.payload)?;
                generator_ratfun(ctx, gi)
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

fn ratmat_from_exprs_mapped(
    arena: &Arena,
    rows: usize,
    cols: usize,
    entries: &[ExprId],
    ctx: &MPolyCtx,
    sym_index: &HashMap<u32, usize>,
    atoms: &HashMap<ExprId, usize>,
    covered: &std::collections::HashSet<ExprId>,
) -> Option<RatMat> {
    let mut data = Vec::with_capacity(entries.len());
    for &entry in entries {
        data.push(ratfun_from_expr_mapped(
            arena, entry, ctx, sym_index, atoms, covered,
        )?);
    }
    Some(RatMat { rows, cols, data })
}

/// The generators of the conversion: symbols already known from the matrix,
/// plus opaque atoms for the maximal non-rational subexpressions.
struct SolveGens {
    gens: Vec<ExprId>,
    ctx: MPolyCtx,
    sym_index: HashMap<u32, usize>,
    atoms: HashMap<ExprId, usize>,
    covered: std::collections::HashSet<ExprId>,
}

/// Collects the maximal non-rational subexpressions reachable from `roots`.
///
/// `Add`/`Mul` are always transparent (their rational children stay
/// generators), while a `Fun`/`Ext` node or a power with a non-integer
/// exponent becomes a single atom. At most one atom is created per node, so
/// repeated occurrences share the same indeterminate.
fn collect_atoms(arena: &Arena, roots: &[ExprId], sym_index: &HashMap<u32, usize>) -> Vec<ExprId> {
    let mut atoms: Vec<ExprId> = Vec::new();
    let mut is_atom: std::collections::HashSet<ExprId> = std::collections::HashSet::new();
    let mut visited: std::collections::HashSet<ExprId> = std::collections::HashSet::new();
    let mut stack: Vec<ExprId> = roots.to_vec();
    while let Some(id) = stack.pop() {
        if !visited.insert(id) {
            continue;
        }
        let n = arena.node(id);
        match n.op() {
            Op::Zero | Op::Int | Op::Rat => {}
            Op::Fun | Op::Ext => {
                if is_atom.insert(id) {
                    atoms.push(id);
                }
            }
            Op::Sym => {
                if !sym_index.contains_key(&n.payload) && is_atom.insert(id) {
                    atoms.push(id);
                }
            }
            Op::Pow => {
                let children = arena.children_of(id);
                let integer_power = children.len() == 2
                    && children
                        .get(1)
                        .is_some_and(|&e| expr_exponent(arena, e).is_some());
                if integer_power {
                    stack.extend(children.iter().copied());
                } else if is_atom.insert(id) {
                    atoms.push(id);
                }
            }
            Op::Add | Op::Mul => stack.extend(arena.children_of(id).iter().copied()),
        }
    }
    atoms
}

/// Every node inside one of the atoms (root included).
fn collect_covered(arena: &Arena, atoms: &[ExprId]) -> std::collections::HashSet<ExprId> {
    let mut covered = std::collections::HashSet::new();
    let mut stack: Vec<ExprId> = atoms.to_vec();
    while let Some(id) = stack.pop() {
        if !covered.insert(id) {
            continue;
        }
        let n = arena.node(id);
        if !n.is_leaf() {
            stack.extend(arena.children_of(id).iter().copied());
        }
    }
    covered
}

fn setup_solve_gens(arena: &Arena, entries: &[ExprId]) -> SolveGens {
    let syms = collect_symbols(arena, entries);
    let mut gens: Vec<ExprId> = syms
        .iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect();
    let sym_index = gen_index_of(arena, &gens);
    let atom_roots = collect_atoms(arena, entries, &sym_index);
    let mut atoms = HashMap::with_capacity(atom_roots.len());
    for (i, &atom) in atom_roots.iter().enumerate() {
        atoms.insert(atom, gens.len() + i);
    }
    gens.extend(atom_roots.iter().copied());
    if gens.is_empty() {
        let dummy = arena.symbol("__zym_sym_matrix_dummy");
        gens.push(arena.intern_sym(RegionKind::Base, dummy));
    }
    let n = gens.len();
    let covered = collect_covered(arena, &atom_roots);
    SolveGens {
        gens,
        ctx: MPolyCtx::with_bits(n, PolyOrdering::DegRevLex, 21),
        sym_index,
        atoms,
        covered,
    }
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
    ids.zym_stable_by(|a, b| arena.symbols.name(*a).cmp(arena.symbols.name(*b)));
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
        // Polynomial matrices take the fraction-free path directly; rational
        // matrices clear denominators once and run the same sparse Bareiss
        // elimination instead of per-step `cancel`s.
        let poly_det = if m.rows >= 4 {
            if rm.data.iter().all(ratfun_is_poly) {
                let polys: Vec<MPoly> = rm.data.iter().map(|r| r.num.clone()).collect();
                det_poly_bareiss(&polys, m.rows, priv_arena)
                    .map(|d| d.to_dag(priv_arena, RegionKind::Base, &gens))
            } else {
                det_rat_sparse(&rm, priv_arena)
                    .map(|d| d.to_expr(priv_arena, RegionKind::Base, &gens))
            }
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
    // Bail out cleanly before a fill-in-heavy symbolic elimination exhausts
    // the arena (the intern path itself stays untouched).
    if !arena.has_headroom(1024) {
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
    let SolveGens {
        gens,
        ctx,
        sym_index,
        atoms,
        covered,
    } = setup_solve_gens(priv_arena, &local);
    let rational = ratmat_from_exprs_mapped(
        priv_arena, m.rows, m.cols, local_a, &ctx, &sym_index, &atoms, &covered,
    )
    .and_then(|rm| {
        let rhs: Option<Vec<RatFun>> = local_b
            .iter()
            .map(|&e| ratfun_from_expr_mapped(priv_arena, e, &ctx, &sym_index, &atoms, &covered))
            .collect();
        rhs.map(|rhs| (rm, rhs))
    });
    let entries = if let Some((rm, rhs)) = rational {
        let sol = if m.rows == m.cols {
            match solve_rat_sparse(&rm, &rhs, priv_arena) {
                Some(values) => values,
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

/// Canonicalises the collected pivot/denominator polynomials into a minimal
/// list of non-degeneracy factors.
///
/// Small pivots are split into squarefree primitive factors by Yun's
/// algorithm, so `(R1 + R2)^3 * (gm*R_L - 1)` becomes
/// `[R1 + R2, gm*R_L - 1]`. Large pivots are left primitive as-is: a full
/// multivariate factorisation there would cost more than the solve itself.
fn finalize_guard_polys(mut polys: Vec<MPoly>, arena: &Arena) -> Vec<MPoly> {
    let mut out: Vec<MPoly> = Vec::new();
    for p in polys.drain(..) {
        if p.is_empty() || is_constant_poly(&p) {
            continue;
        }
        let mut parts: Vec<MPoly> = Vec::new();
        if p.len() == 1 {
            // A monomial is already squarefree once each variable power is
            // split off: `s^3*C^2 != 0` is exactly `s != 0 && C != 0`.
            let mut vars = vec![0u64; p.ctx.nvars];
            p.ctx.unpack(p.exps_of(0), &mut vars);
            for (vi, &exp) in vars.iter().enumerate() {
                if exp == 0 {
                    continue;
                }
                let mut exp = vec![0u64; p.ctx.nvars];
                exp[vi] = 1;
                let mut factor = MPoly::with_capacity(p.ctx.clone(), 1);
                factor.push_term(&p.ctx.pack(&exp), Coeff8::ONE);
                parts.push(factor);
            }
        } else if p.len() <= 64 {
            let sf = zym_factor::factor_squarefree(&p, arena);
            for (f, _) in sf.factors {
                if !f.is_empty() && !is_constant_poly(&f) {
                    parts.push(f);
                }
            }
        }
        if parts.is_empty() {
            parts.push(p);
        }
        for f in parts {
            // Primitive with a positive leading coefficient, so `a - b` and
            // `b - a` collapse to one canonical representative.
            let f = zym_factor::zpoly::primitive_positive(&f, arena);
            if f.is_empty() || is_constant_poly(&f) {
                continue;
            }
            if !out.iter().any(|q| q == &f) {
                out.push(f);
            }
        }
    }
    out
}

fn push_expr_unique(out: &mut Vec<ExprId>, id: ExprId) {
    if !out.contains(&id) {
        out.push(id);
    }
}

/// A single-symbol substitution over a Base-region DAG.
///
/// `zym-rules::subs` would be the natural implementation, but `zym-linalg`
/// sits below `zym-rules` in the crate DAG, so the guarded branching keeps its
/// own minimal iterative rebuild here.
fn subs_symbol_expr(arena: &Arena, expr: ExprId, sym: SymbolId, value: ExprId) -> ExprId {
    if expr == value {
        return expr;
    }
    let mut memo: HashMap<ExprId, ExprId> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(expr, 0)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            stack.last_mut().expect("non-empty").1 += 1;
            let c = children[next];
            if c != id && !memo.contains_key(&c) {
                stack.push((c, 0));
            }
            continue;
        }
        stack.pop();
        let node = arena.node(id);
        let out = if node.op() == Op::Sym {
            if node.payload == sym.0 {
                value
            } else {
                id
            }
        } else if node.is_leaf() {
            id
        } else {
            let mut changed = false;
            let mut new_children = Vec::with_capacity(children.len());
            for &c in children {
                let nc = memo.get(&c).copied().unwrap_or(c);
                if nc != c {
                    changed = true;
                }
                new_children.push(nc);
            }
            if !changed {
                id
            } else {
                let region = RegionKind::Base;
                match node.op() {
                    Op::Add => arena.add(region, &new_children),
                    Op::Mul => arena.mul(region, &new_children),
                    Op::Pow if new_children.len() == 2 => {
                        arena.pow(region, new_children[0], new_children[1])
                    }
                    Op::Fun => match arena.fun_kind(id) {
                        Some(kind) => arena.intern_fun(region, kind, &new_children),
                        None => match arena.fun_custom_symbol(id) {
                            Some(fun) => arena.intern_custom_fun(region, fun, &new_children),
                            None => id,
                        },
                    },
                    Op::Ext => match arena.ext_of(id) {
                        Some(ext) if new_children.len() == children.len() => {
                            arena.intern_ext(region, ext, &new_children)
                        }
                        _ => id,
                    },
                    _ => id,
                }
            }
        };
        memo.insert(id, out);
    }
    memo.get(&expr).copied().unwrap_or(expr)
}

/// Splits a guard polynomial `a*u + b` that is linear in exactly one of its
/// symbols. Returns `(u, a, -b)` so the singular branch substitutes
/// `u = -b/a`.
fn guard_linear_param(arena: &Arena, guard: ExprId) -> Option<(SymbolId, ExprId, ExprId, usize)> {
    let syms = collect_symbols(arena, &[guard]);
    if syms.is_empty() {
        return None;
    }
    let gens: Vec<ExprId> = syms
        .iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect();
    let p = MPoly::from_dag(arena, guard, &gens, PolyOrdering::Lex).ok()?;
    if p.is_empty() || p.len() > 64 {
        return None;
    }
    let nvars = gens.len();
    let mut exps = vec![0u64; nvars];
    for vi in 0..nvars {
        if zym_factor::zpoly::deg_in_var(&p, vi) != 1 {
            continue;
        }
        let mut a = MPoly::zero(&p.ctx);
        let mut b = MPoly::zero(&p.ctx);
        for t in 0..p.len() {
            p.ctx.unpack(p.exps_of(t), &mut exps);
            let c = p.coeff_of(t);
            if exps[vi] == 1 {
                exps[vi] = 0;
                a.push_term(&p.ctx.pack(&exps), c);
            } else {
                b.push_term(&p.ctx.pack(&exps), c);
            }
        }
        if a.is_empty() {
            continue;
        }
        let a_expr = a.to_dag(arena, RegionKind::Base, &gens);
        let b_expr = b.to_dag(arena, RegionKind::Base, &gens);
        return Some((
            SymbolId(arena.node(gens[vi]).payload),
            a_expr,
            arena.neg(RegionKind::Base, b_expr),
            p.len() as usize,
        ));
    }
    None
}

fn substitute_matrix(
    arena: &Arena,
    m: &SymMatrix,
    b: &[ExprId],
    sym: SymbolId,
    value: ExprId,
) -> (SymMatrix, Vec<ExprId>) {
    let entries = m
        .entries
        .iter()
        .map(|&e| subs_symbol_expr(arena, e, sym, value))
        .collect();
    let rhs = b
        .iter()
        .map(|&e| subs_symbol_expr(arena, e, sym, value))
        .collect();
    (
        SymMatrix {
            rows: m.rows,
            cols: m.cols,
            entries,
        },
        rhs,
    )
}

/// Classifies a square system whose generic guarded solve failed.
fn classify_singular(arena: &Arena, m: &SymMatrix, b: &[ExprId]) -> (BranchOutcome, Vec<ExprId>) {
    let n = m.rows;
    let mut aug = Vec::with_capacity(n * (n + 1));
    for r in 0..n {
        aug.extend_from_slice(m.row(r));
        aug.push(b[r]);
    }
    let (reduced, pivots) = rref(arena, &SymMatrix::new(n, n + 1, aug));
    if pivots.iter().any(|&c| c >= n) {
        return (BranchOutcome::Inconsistent, Vec::new());
    }
    let rank = pivots.iter().filter(|&&c| c < n).count();
    if rank == n {
        if let Some(sol) = solve(arena, m, b) {
            return (BranchOutcome::Unique(sol), Vec::new());
        }
    }
    let coefficient_rref = SymMatrix::new(
        n,
        n,
        (0..n)
            .flat_map(|r| (0..n).map(move |c| (r, c)))
            .map(|(r, c)| reduced.get(r, c))
            .collect(),
    );
    (
        BranchOutcome::Underdetermined {
            rref: coefficient_rref,
            rank,
        },
        Vec::new(),
    )
}

struct BranchTask {
    equal_zero: Vec<ExprId>,
    nonzero: Vec<ExprId>,
    candidates: Vec<(ExprId, usize)>,
    depth: usize,
}

impl SymMatrix {
    /// Solves `self * x = rhs` exactly, returning the generic solution together
    /// with every non-constant pivot/denominator that must be nonzero for it
    /// to hold.
    ///
    /// `Ok(None)` means the generic system is singular or inconsistent.
    pub fn solve_guarded(
        &self,
        arena: &Arena,
        rhs: &[ExprId],
    ) -> Result<Option<GuardedSolveResult>, LinalgError> {
        Ok(self
            .guarded_internal(arena, rhs)?
            .map(|(solution, guards)| GuardedSolveResult {
                solution,
                non_degeneracy: guards.into_iter().map(|(id, _)| id).collect(),
            }))
    }

    fn guarded_internal(
        &self,
        arena: &Arena,
        rhs: &[ExprId],
    ) -> Result<Option<(Vec<ExprId>, Vec<(ExprId, usize)>)>, LinalgError> {
        if rhs.len() != self.rows {
            return Err(LinalgError::Unsupported);
        }
        if self.rows != self.cols {
            return Err(LinalgError::Unsupported);
        }
        if !arena.has_headroom(1024) {
            return Err(LinalgError::CapacityExceeded);
        }
        if self.rows == 0 {
            return Ok(Some((Vec::new(), Vec::new())));
        }
        let pa = private_arena();
        let priv_arena = pa.arena();
        let mut inputs = self.entries.clone();
        inputs.extend_from_slice(rhs);
        let local = copy_in(priv_arena, arena, &inputs);
        let local_a = &local[..self.entries.len()];
        let local_b = &local[self.entries.len()..];
        let SolveGens {
            gens,
            ctx,
            sym_index,
            atoms,
            covered,
        } = setup_solve_gens(priv_arena, &local);
        let Some(rm) = ratmat_from_exprs_mapped(
            priv_arena, self.rows, self.cols, local_a, &ctx, &sym_index, &atoms, &covered,
        ) else {
            return Ok(solve(arena, self, rhs).map(|s| (s, Vec::new())));
        };
        let Some(rhs_rat): Option<Vec<RatFun>> = local_b
            .iter()
            .map(|&e| ratfun_from_expr_mapped(priv_arena, e, &ctx, &sym_index, &atoms, &covered))
            .collect()
        else {
            return Ok(solve(arena, self, rhs).map(|s| (s, Vec::new())));
        };
        let mut guard_polys: Vec<MPoly> = Vec::new();
        let Some(solution) =
            solve_rat_sparse_impl(&rm, &rhs_rat, priv_arena, Some(&mut guard_polys))
        else {
            return Ok(None);
        };
        let guard_polys = finalize_guard_polys(guard_polys, priv_arena);
        let mut guard_exprs: Vec<(ExprId, usize)> = Vec::with_capacity(guard_polys.len());
        for g in &guard_polys {
            guard_exprs.push((g.to_dag(priv_arena, RegionKind::Base, &gens), g.len()));
        }
        let sol_exprs: Vec<ExprId> = solution
            .iter()
            .map(|v| v.to_expr(priv_arena, RegionKind::Base, &gens))
            .collect();
        let mut ids = sol_exprs.clone();
        ids.extend(guard_exprs.iter().map(|(id, _)| *id));
        let copied = copy_out(arena, priv_arena, &ids);
        let solution = copied[..sol_exprs.len()].to_vec();
        let guards = copied[sol_exprs.len()..]
            .iter()
            .copied()
            .zip(guard_exprs.iter().map(|(_, n)| *n))
            .collect();
        Ok(Some((solution, guards)))
    }

    /// Enumerates the generic solution plus finitely many singular branches.
    ///
    /// Every returned branch carries the equations it assumes zero and the
    /// expressions it assumes nonzero. Branching is bounded by
    /// [`BranchConfig`]; budgets that would be exceeded are skipped, never
    /// truncated silently inside a branch.
    pub fn solve_branched(
        &self,
        arena: &Arena,
        rhs: &[ExprId],
        cfg: BranchConfig,
    ) -> Result<Vec<SolveBranch>, LinalgError> {
        if rhs.len() != self.rows || self.rows != self.cols {
            return Err(LinalgError::Unsupported);
        }
        if !arena.has_headroom(1024) {
            return Err(LinalgError::CapacityExceeded);
        }
        let Some((solution, guards)) = self.guarded_internal(arena, rhs)? else {
            let (outcome, _) = classify_singular(arena, self, rhs);
            return Ok(vec![SolveBranch {
                equal_zero: Vec::new(),
                nonzero: Vec::new(),
                outcome,
            }]);
        };
        let generic_nonzero: Vec<ExprId> = guards.iter().map(|(id, _)| *id).collect();
        let mut branches = vec![SolveBranch {
            equal_zero: Vec::new(),
            nonzero: generic_nonzero.clone(),
            outcome: BranchOutcome::Unique(solution),
        }];
        if cfg.max_depth == 0 || cfg.max_branches <= 1 {
            return Ok(branches);
        }
        let mut stack = vec![BranchTask {
            equal_zero: Vec::new(),
            nonzero: generic_nonzero,
            candidates: guards,
            depth: 0,
        }];
        while let Some(task) = stack.pop() {
            for (guard, terms) in task.candidates {
                if branches.len() >= cfg.max_branches || !arena.has_headroom(1024) {
                    return Ok(branches);
                }
                if terms > cfg.max_pivot_terms {
                    continue;
                }
                let Some((sym, a, neg_b, _)) = guard_linear_param(arena, guard) else {
                    // Not cleanly linear in one parameter: keep the generic
                    // branch and the recorded condition, but do not invent a
                    // branch that would require solving a curve.
                    continue;
                };
                let replacement = if a == ExprId::ONE {
                    neg_b
                } else {
                    let inv = arena.pow(RegionKind::Base, a, arena.int(RegionKind::Base, -1));
                    arena.mul(RegionKind::Base, &[neg_b, inv])
                };
                let (sub_m, sub_b) = substitute_matrix(arena, self, rhs, sym, replacement);
                let mut next_zero = task.equal_zero.clone();
                push_expr_unique(&mut next_zero, guard);
                let mut next_nonzero = task.nonzero.clone();
                next_nonzero.retain(|&id| id != guard);
                push_expr_unique(&mut next_nonzero, a);
                match sub_m.guarded_internal(arena, &sub_b) {
                    Ok(Some((sol, nested_guards))) => {
                        let nested_ids: Vec<ExprId> =
                            nested_guards.iter().map(|(id, _)| *id).collect();
                        for &id in &nested_ids {
                            push_expr_unique(&mut next_nonzero, id);
                        }
                        branches.push(SolveBranch {
                            equal_zero: next_zero.clone(),
                            nonzero: next_nonzero.clone(),
                            outcome: BranchOutcome::Unique(sol),
                        });
                        if task.depth + 1 < cfg.max_depth && branches.len() < cfg.max_branches {
                            let candidates: Vec<(ExprId, usize)> = nested_guards
                                .into_iter()
                                .filter(|(id, _)| !next_zero.contains(id))
                                .collect();
                            if !candidates.is_empty() {
                                stack.push(BranchTask {
                                    equal_zero: next_zero,
                                    nonzero: next_nonzero,
                                    candidates,
                                    depth: task.depth + 1,
                                });
                            }
                        }
                    }
                    Ok(None) => {
                        let (outcome, _) = classify_singular(arena, &sub_m, &sub_b);
                        branches.push(SolveBranch {
                            equal_zero: next_zero,
                            nonzero: next_nonzero,
                            outcome,
                        });
                    }
                    Err(LinalgError::CapacityExceeded) => {
                        return Err(LinalgError::CapacityExceeded);
                    }
                    Err(LinalgError::Unsupported) => {}
                }
            }
        }
        Ok(branches)
    }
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

/// Exact polynomial division over `Q`, not only over `Z`.
///
/// [`MPoly::divides`] chooses its coefficient ring from the inputs: when both
/// operands happen to have integer coefficients it insists on an integer
/// quotient. Bareiss divisions are only guaranteed integral when the working
/// matrix is integral, and row-wise denominator clearing can leave scalar
/// denominators behind (`1/(2*R)` cleared by `R`). Scaling both operands by
/// `1/2` selects the rational path without changing the quotient.
fn divides_q(numer: &MPoly, divisor: &MPoly, big: &BigArena) -> Option<MPoly> {
    if let Some(quotient) = numer.divides(divisor, big) {
        return Some(quotient);
    }
    let half = Coeff8::from_rat_i128(1, 2, big)?;
    let mut scaled_numer = numer.clone();
    for coeff in scaled_numer.coeffs.iter_mut() {
        *coeff = coeff.mul(half, big);
    }
    let mut scaled_divisor = divisor.clone();
    for coeff in scaled_divisor.coeffs.iter_mut() {
        *coeff = coeff.mul(half, big);
    }
    scaled_numer.divides(&scaled_divisor, big)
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

/// A sparse polynomial system: one row map per equation plus the
/// right-hand-side column.
struct SparsePolySystem {
    rows: Vec<BTreeMap<usize, MPoly>>,
    rhs: Vec<MPoly>,
}

fn poly_is_pm_one(p: &MPoly, big: &BigArena) -> bool {
    if p.len() != 1 || p.exps_of(0).iter().any(|&e| e != 0) {
        return false;
    }
    let c = p.coeff_of(0);
    c.is_one(big) || c.neg(big).is_one(big)
}

/// Complexity class of a pivot candidate: exact `±1`, other constants,
/// monomials, then general polynomials. Smaller is cheaper.
fn poly_pivot_class(p: &MPoly, big: &BigArena) -> u8 {
    if is_constant_poly(p) {
        if poly_is_pm_one(p, big) {
            0
        } else {
            1
        }
    } else if p.len() == 1 {
        2
    } else {
        3
    }
}

/// A polynomial multiple of every denominator in `dens`. Monomial
/// denominators use their exponent-wise least common multiple; the general
/// case multiplies the distinct denominators. Exact division is all that is
/// required of the row scale, so no polynomial GCD is needed here.
fn row_clear_factor(dens: &[&MPoly], ctx: &MPolyCtx, arena: &Arena) -> MPoly {
    let nonconstant: Vec<&MPoly> = dens
        .iter()
        .copied()
        .filter(|d| !is_constant_poly(d))
        .collect();
    if nonconstant.is_empty() {
        return MPoly::one(ctx);
    }
    if nonconstant.iter().all(|d| d.len() == 1) {
        let nvars = ctx.nvars;
        let mut max_exp = vec![0u64; nvars];
        let mut vars = vec![0u64; nvars];
        for d in &nonconstant {
            ctx.unpack(d.exps_of(0), &mut vars);
            for (j, &e) in vars.iter().enumerate() {
                max_exp[j] = max_exp[j].max(e);
            }
        }
        let mut out = MPoly::new(ctx.clone());
        out.push_term(&ctx.pack(&max_exp), Coeff8::ONE);
        return out;
    }
    let mut unique: Vec<MPoly> = Vec::with_capacity(nonconstant.len());
    for d in nonconstant {
        if !unique.iter().any(|u| u == d) {
            unique.push(d.clone());
        }
    }
    let mut acc = MPoly::one(ctx);
    for d in &unique {
        acc = mpoly_mul(&acc, d, arena);
    }
    acc
}

/// Row-wise denominator clearing: every row of `A` and `b` is scaled by a
/// polynomial that is a multiple of all the row's denominators. This is an
/// invertible row operation over the rational-function field, so the solution
/// set is unchanged.
fn clear_denominators(
    a: &RatMat,
    b: &[RatFun],
    arena: &Arena,
    mut guards: Option<&mut Vec<MPoly>>,
) -> Option<(SparsePolySystem, MPoly)> {
    let n = a.rows;
    debug_assert_eq!(a.cols, n);
    let ctx = &a.data[0].num.ctx;
    let big = &arena.base_big;
    let mut rows = Vec::with_capacity(n);
    let mut rhs = Vec::with_capacity(n);
    let mut scale = MPoly::one(ctx);
    for i in 0..n {
        let mut dens: Vec<&MPoly> = Vec::with_capacity(n + 1);
        for j in 0..n {
            let entry = a.get(i, j);
            if !entry.is_zero() {
                dens.push(&entry.den);
            }
        }
        if !b[i].is_zero() {
            dens.push(&b[i].den);
        }
        let factor = row_clear_factor(&dens, ctx, arena);
        if !(is_constant_poly(&factor) && factor.coeff_of(0).is_one(big)) {
            scale = mpoly_mul(&scale, &factor, arena);
            if let Some(list) = guards.as_deref_mut() {
                if !is_constant_poly(&factor) {
                    list.push(factor.clone());
                }
            }
        }
        let mut row = BTreeMap::new();
        for j in 0..n {
            let entry = a.get(i, j);
            if entry.is_zero() {
                continue;
            }
            let quotient = divides_q(&factor, &entry.den, big)?;
            let value = mpoly_mul(&entry.num, &quotient, arena);
            if !value.is_empty() {
                row.insert(j, value);
            }
        }
        let value = if b[i].is_zero() {
            MPoly::zero(ctx)
        } else {
            let quotient = divides_q(&factor, &b[i].den, big)?;
            mpoly_mul(&b[i].num, &quotient, arena)
        };
        rows.push(row);
        rhs.push(value);
    }
    Some((SparsePolySystem { rows, rhs }, scale))
}

/// Sparse fraction-free (Bareiss) solve over `Q[v_1, ..., v_m]`.
///
/// Pivot selection combines Markowitz fill estimates with a polynomial
/// complexity class, so exact `±1` and monomial pivots (voltage-source and
/// subcircuit constraint rows in MNA matrices) are eliminated first. Every
/// update runs in `MPoly`; the single exact division by the previous pivot is
/// Bareiss' own, with no intermediate polynomial GCDs or DAG round-trips.
/// The solution is back-substituted in the polynomial domain and cancelled
/// once per component at the very end.
fn solve_rat_sparse(a: &RatMat, b: &[RatFun], arena: &Arena) -> Option<Vec<RatFun>> {
    solve_rat_sparse_impl(a, b, arena, None)
}

/// Shared core of [`solve_rat_sparse`] and the pivot-guarded solver.
///
/// When `guards` is `Some`, every non-constant row denominator and pivot
/// polynomial is recorded. Passing `None` keeps the hot path unchanged (one
/// predictable branch per pivot).
fn solve_rat_sparse_impl(
    a: &RatMat,
    b: &[RatFun],
    arena: &Arena,
    mut guards: Option<&mut Vec<MPoly>>,
) -> Option<Vec<RatFun>> {
    let n = a.rows;
    if n == 0 {
        return Some(Vec::new());
    }
    let ctx = &a.data[0].num.ctx;
    let big = &arena.base_big;
    let (mut system, row_scale) = clear_denominators(a, b, arena, guards.as_deref_mut())?;
    let SparsePolySystem { rows, rhs } = &mut system;

    let mut active_rows: Vec<usize> = (0..n).collect();
    let mut active_cols: Vec<usize> = (0..n).collect();
    let mut col_pos: Vec<usize> = (0..n).collect();
    let mut prev = MPoly::one(ctx);

    for k in 0..n.saturating_sub(1) {
        // Dynamic row/column non-zero counts over the active submatrix.
        let mut row_nnz = vec![0usize; n];
        let mut col_nnz = vec![0usize; n];
        for p in k..n {
            let r = active_rows[p];
            let mut count = 0usize;
            for &c in rows[r].keys() {
                let cp = col_pos[c];
                if cp >= k {
                    count += 1;
                    col_nnz[cp] += 1;
                }
            }
            row_nnz[p] = count;
        }
        // Best pivot: cheapest complexity class, then Markowitz fill, then
        // term count, then row/column sparsity, then canonical order.
        let mut best: Option<(u8, usize, usize, usize, usize, usize)> = None;
        for p in k..n {
            let r = active_rows[p];
            if row_nnz[p] == 0 {
                continue;
            }
            for (c, poly) in &rows[r] {
                let q = col_pos[*c];
                if q < k {
                    continue;
                }
                let class = poly_pivot_class(poly, big);
                let markowitz = (row_nnz[p] - 1).saturating_mul(col_nnz[q].saturating_sub(1));
                let score = (class, markowitz, poly.len(), row_nnz[p] + col_nnz[q], p, q);
                if best.as_ref().is_none_or(|&current| score < current) {
                    best = Some(score);
                }
            }
        }
        let Some((_, _, _, _, pivot_pos, pivot_col_pos)) = best else {
            return None;
        };
        if pivot_pos != k {
            active_rows.swap(k, pivot_pos);
        }
        if pivot_col_pos != k {
            // A column permutation only relabels the active column order; the
            // row maps stay keyed by original column, so no entry moves.
            let left = active_cols[k];
            let right = active_cols[pivot_col_pos];
            active_cols.swap(k, pivot_col_pos);
            col_pos[left] = pivot_col_pos;
            col_pos[right] = k;
        }
        let pivot_row = active_rows[k];
        let pivot_col = active_cols[k];
        let pivot = rows[pivot_row].get(&pivot_col)?.clone();
        if let Some(list) = guards.as_deref_mut() {
            if !is_constant_poly(&pivot) {
                list.push(pivot.clone());
            }
        }
        let pivot_rhs = rhs[pivot_row].clone();
        let pivot_entries: Vec<(usize, MPoly)> = rows[pivot_row]
            .iter()
            .filter(|(c, _)| col_pos[**c] > k)
            .map(|(c, value)| (*c, value.clone()))
            .collect();
        let prev_is_one = is_constant_poly(&prev) && prev.coeff_of(0).is_one(big);

        for position in k + 1..n {
            let r = active_rows[position];
            // Fraction-free elimination scales *every* row below the pivot by
            // the pivot (and divides by the previous pivot); a row whose
            // pivot-column entry is zero is not a no-op. Skipping it would
            // break Bareiss' exact-division invariant.
            let aik = rows[r]
                .remove(&pivot_col)
                .unwrap_or_else(|| MPoly::zero(ctx));
            let mut keys: Vec<usize> = rows[r].keys().copied().collect();
            keys.extend(pivot_entries.iter().map(|(c, _)| *c));
            keys.sort_unstable();
            keys.dedup();
            for c in keys {
                let aij = rows[r].get(&c).cloned();
                let pkj = pivot_entries
                    .iter()
                    .find(|(column, _)| *column == c)
                    .map(|(_, value)| value.clone());
                let mut acc = MPoly::zero(ctx);
                if let Some(aij) = &aij {
                    let first = mpoly_mul(&pivot, aij, arena);
                    acc = add_polys(&acc, &first, arena);
                }
                if let Some(pkj) = &pkj {
                    let second = mpoly_mul(&aik, pkj, arena);
                    acc = add_polys(&acc, &poly_neg(&second, big), arena);
                }
                if !prev_is_one {
                    acc = divides_q(&acc, &prev, big)?;
                }
                if acc.is_empty() {
                    rows[r].remove(&c);
                } else {
                    rows[r].insert(c, acc);
                }
            }
            let mut acc = MPoly::zero(ctx);
            if !rhs[r].is_empty() {
                let first = mpoly_mul(&pivot, &rhs[r], arena);
                acc = add_polys(&acc, &first, arena);
            }
            if !pivot_rhs.is_empty() {
                let second = mpoly_mul(&aik, &pivot_rhs, arena);
                acc = add_polys(&acc, &poly_neg(&second, big), arena);
            }
            if !prev_is_one {
                acc = divides_q(&acc, &prev, big)?;
            }
            rhs[r] = acc;
        }
        prev = pivot;
    }

    // Back-substitute with the last pivot as the common denominator:
    //
    //   N_{n-1} = b'_{n-1}
    //   M_i     = b'_i * D - sum_{j>i} U_ij * N_j
    //   N_i     = M_i / U_ii        (exact: U_ii is a minor of D)
    //
    // `D` is the final diagonal entry; every `N_i` is polynomial.
    let last_row = active_rows[n - 1];
    let det = rows[last_row].get(&active_cols[n - 1])?.clone();
    if det.is_empty() {
        return None;
    }
    let mut nums: Vec<MPoly> = vec![MPoly::zero(ctx); n];
    nums[n - 1] = rhs[last_row].clone();
    for i in (0..n.saturating_sub(1)).rev() {
        let r = active_rows[i];
        let mut acc = mpoly_mul(&rhs[r], &det, arena);
        for j in i + 1..n {
            let column = active_cols[j];
            let Some(upper) = rows[r].get(&column) else {
                continue;
            };
            let term = mpoly_mul(upper, &nums[j], arena);
            acc = add_polys(&acc, &poly_neg(&term, big), arena);
        }
        let diagonal = rows[r].get(&active_cols[i])?.clone();
        if diagonal.is_empty() {
            return None;
        }
        nums[i] = divides_q(&acc, &diagonal, big)?;
    }
    // The row scaling multiplies the augmented system by
    // `S = prod_i L_i`: `det(A') = S*det(A)` and `adj(A') b' = S*adj(A) b`.
    // Both are divisible by `S` as polynomials, so dividing them out recovers
    // the true determinant and numerators exactly instead of paying a large
    // multivariate GCD later. `adj(A) b` itself may be a rational function
    // when `A` had rational entries, so the division is all-or-nothing: a
    // single non-polynomial quotient means the division is not the true
    // reduction and must not be applied to the denominator either.
    let mut det = det;
    if !row_scale.is_empty() && !(is_constant_poly(&row_scale) && row_scale.coeff_of(0).is_one(big))
    {
        if let Some(reduced_det) = det.divides(&row_scale, big) {
            let mut quotients: Vec<Option<MPoly>> = Vec::with_capacity(n);
            let mut complete = true;
            for value in &nums {
                if value.is_empty() {
                    quotients.push(Some(MPoly::zero(ctx)));
                    continue;
                }
                match value.divides(&row_scale, big) {
                    Some(quotient) => quotients.push(Some(quotient)),
                    None => {
                        complete = false;
                        break;
                    }
                }
            }
            if complete {
                for (value, quotient) in nums.iter_mut().zip(quotients) {
                    if let Some(quotient) = quotient {
                        *value = quotient;
                    }
                }
                det = reduced_det;
            }
        }
    }
    if let Some(list) = guards.as_deref_mut() {
        if !is_constant_poly(&det) {
            list.push(det.clone());
        }
    }
    let mut x: Vec<RatFun> = vec![RatFun::zero(ctx); n];
    for i in 0..n {
        if nums[i].is_empty() {
            continue;
        }
        let mut value = RatFun {
            num: nums[i].clone(),
            den: det.clone(),
        };
        value.normalize(arena);
        x[active_cols[i]] = value;
    }
    Some(x)
}

/// Row-wise denominator clearing for a matrix without a right-hand side.
///
/// `det(A') = (prod_i L_i) * det(A)` for the row scalings `L_i`; the returned
/// scale is that product (or `1` when every entry was already polynomial).
fn clear_denominator_rows(
    a: &RatMat,
    arena: &Arena,
) -> Option<(Vec<BTreeMap<usize, MPoly>>, MPoly)> {
    let n = a.rows;
    let ctx = &a.data[0].num.ctx;
    let big = &arena.base_big;
    let mut rows = Vec::with_capacity(n);
    let mut scale = MPoly::one(ctx);
    for i in 0..n {
        let mut dens: Vec<&MPoly> = Vec::with_capacity(n);
        for j in 0..n {
            let entry = a.get(i, j);
            if !entry.is_zero() {
                dens.push(&entry.den);
            }
        }
        let factor = row_clear_factor(&dens, ctx, arena);
        if !(is_constant_poly(&factor) && factor.coeff_of(0).is_one(big)) {
            scale = mpoly_mul(&scale, &factor, arena);
        }
        let mut row = BTreeMap::new();
        for j in 0..n {
            let entry = a.get(i, j);
            if entry.is_zero() {
                continue;
            }
            let quotient = divides_q(&factor, &entry.den, big)?;
            let value = mpoly_mul(&entry.num, &quotient, arena);
            if !value.is_empty() {
                row.insert(j, value);
            }
        }
        rows.push(row);
    }
    Some((rows, scale))
}

/// Sparse fraction-free determinant of a rational matrix.
///
/// Mirrors [`solve_rat_sparse`]: row denominators are cleared once, the
/// polynomial matrix is reduced with Markowitz-pivoted sparse Bareiss
/// elimination (tracking row/column swap parity), and `det(A') / prod L_i` is
/// cancelled exactly once at the end. This replaces `det_rat`'s per-step
/// rational normalisation, whose Zippel GCDs caused the 6×6 MNA cliff.
fn det_rat_sparse(a: &RatMat, arena: &Arena) -> Option<RatFun> {
    let n = a.rows;
    let ctx = &a.data[0].num.ctx;
    let big = &arena.base_big;
    let (mut rows, scale) = clear_denominator_rows(a, arena)?;

    let mut active_rows: Vec<usize> = (0..n).collect();
    let mut active_cols: Vec<usize> = (0..n).collect();
    let mut col_pos: Vec<usize> = (0..n).collect();
    let mut prev = MPoly::one(ctx);
    let mut sign = false;

    for k in 0..n.saturating_sub(1) {
        let mut row_nnz = vec![0usize; n];
        let mut col_nnz = vec![0usize; n];
        for p in k..n {
            let r = active_rows[p];
            let mut count = 0usize;
            for &c in rows[r].keys() {
                let cp = col_pos[c];
                if cp >= k {
                    count += 1;
                    col_nnz[cp] += 1;
                }
            }
            row_nnz[p] = count;
        }
        let mut best: Option<(u8, usize, usize, usize, usize, usize)> = None;
        for p in k..n {
            let r = active_rows[p];
            if row_nnz[p] == 0 {
                continue;
            }
            for (c, poly) in &rows[r] {
                let q = col_pos[*c];
                if q < k {
                    continue;
                }
                let class = poly_pivot_class(poly, big);
                let markowitz = (row_nnz[p] - 1).saturating_mul(col_nnz[q].saturating_sub(1));
                let score = (class, markowitz, poly.len(), row_nnz[p] + col_nnz[q], p, q);
                if best.as_ref().is_none_or(|&current| score < current) {
                    best = Some(score);
                }
            }
        }
        let Some((_, _, _, _, pivot_pos, pivot_col_pos)) = best else {
            return Some(RatFun::zero(ctx));
        };
        if pivot_pos != k {
            active_rows.swap(k, pivot_pos);
            sign = !sign;
        }
        if pivot_col_pos != k {
            let left = active_cols[k];
            let right = active_cols[pivot_col_pos];
            active_cols.swap(k, pivot_col_pos);
            col_pos[left] = pivot_col_pos;
            col_pos[right] = k;
            sign = !sign;
        }
        let pivot_row = active_rows[k];
        let pivot_col = active_cols[k];
        let pivot = rows[pivot_row].get(&pivot_col)?.clone();
        let pivot_entries: Vec<(usize, MPoly)> = rows[pivot_row]
            .iter()
            .filter(|(c, _)| col_pos[**c] > k)
            .map(|(c, value)| (*c, value.clone()))
            .collect();
        let prev_is_one = is_constant_poly(&prev) && prev.coeff_of(0).is_one(big);

        for position in k + 1..n {
            let r = active_rows[position];
            let aik = rows[r]
                .remove(&pivot_col)
                .unwrap_or_else(|| MPoly::zero(ctx));
            let mut keys: Vec<usize> = rows[r].keys().copied().collect();
            keys.extend(pivot_entries.iter().map(|(c, _)| *c));
            keys.sort_unstable();
            keys.dedup();
            for c in keys {
                let aij = rows[r].get(&c).cloned();
                let pkj = pivot_entries
                    .iter()
                    .find(|(column, _)| *column == c)
                    .map(|(_, value)| value.clone());
                let mut acc = MPoly::zero(ctx);
                if let Some(aij) = &aij {
                    let first = mpoly_mul(&pivot, aij, arena);
                    acc = add_polys(&acc, &first, arena);
                }
                if let Some(pkj) = &pkj {
                    let second = mpoly_mul(&aik, pkj, arena);
                    acc = add_polys(&acc, &poly_neg(&second, big), arena);
                }
                if !prev_is_one {
                    acc = divides_q(&acc, &prev, big)?;
                }
                if acc.is_empty() {
                    rows[r].remove(&c);
                } else {
                    rows[r].insert(c, acc);
                }
            }
        }
        prev = pivot;
    }

    let last_row = active_rows[n - 1];
    let mut det = rows[last_row].get(&active_cols[n - 1])?.clone();
    if sign {
        det = poly_neg(&det, big);
    }
    // `det(A') = scale * det(A)`. Try the exact polynomial quotient; if the
    // determinant is genuinely rational the denominator stays `scale` and the
    // single final normalize performs at most one non-trivial GCD.
    let mut value = if det.is_empty() {
        RatFun::zero(ctx)
    } else if let Some(quotient) = det.divides(&scale, big) {
        RatFun {
            num: quotient,
            den: MPoly::one(ctx),
        }
    } else {
        RatFun {
            num: det,
            den: scale,
        }
    };
    value.normalize(arena);
    Some(value)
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
    terms.zym_stable_by(|a, b| a.0.cmp(&b.0));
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

use zym_core::sort::ZymSort;
#[cfg(test)]
mod w1_det_tests {
    use super::*;

    fn monomial(ctx: &MPolyCtx, exps: &[u64]) -> MPoly {
        MPoly::term_from_vars(ctx, exps, Coeff8::ONE)
    }

    fn rat(num: MPoly, den: MPoly) -> RatFun {
        RatFun { num, den }
    }

    /// The sparse determinant must agree exactly with the previous
    /// rational-Bareiss implementation on a matrix with genuine denominators.
    #[test]
    fn sparse_det_matches_rational_bareiss() {
        let arena = Arena::new(1);
        let ctx = MPolyCtx::with_bits(2, PolyOrdering::DegRevLex, 21);
        let one = MPoly::one(&ctx);
        let x = monomial(&ctx, &[1, 0]);
        let y = monomial(&ctx, &[0, 1]);
        let x1 = add_polys(&x, &one, &arena);
        let y1 = add_polys(&y, &one, &arena);
        let xy = add_polys(&x, &y, &arena);

        let mut m = RatMat::zero(&ctx, 4, 4);
        m.set(0, 0, rat(one.clone(), x1.clone()));
        m.set(0, 1, rat(one.clone(), one.clone()));
        m.set(0, 3, rat(one.clone(), one.clone()));
        m.set(1, 0, rat(one.clone(), one.clone()));
        m.set(1, 1, rat(one.clone(), y1.clone()));
        m.set(1, 2, rat(one.clone(), one.clone()));
        m.set(2, 1, rat(one.clone(), one.clone()));
        m.set(2, 2, rat(x.clone(), y.clone()));
        m.set(2, 3, rat(one.clone(), one.clone()));
        m.set(3, 0, rat(one.clone(), one.clone()));
        m.set(3, 2, rat(one.clone(), one.clone()));
        m.set(3, 3, rat(one.clone(), xy.clone()));

        let reference = det_rat(&m, &arena);
        let sparse = det_rat_sparse(&m, &arena).expect("sparse determinant");
        assert!(
            reference.sub(&sparse, &arena).is_zero(),
            "sparse determinant differs: reference={:?}, sparse={:?}",
            reference,
            sparse
        );
    }

    /// A zero leading pivot forces a row (and column) swap; the determinant
    /// sign must still match the reference.
    #[test]
    fn sparse_det_tracks_swap_signs() {
        let arena = Arena::new(1);
        let ctx = MPolyCtx::with_bits(2, PolyOrdering::DegRevLex, 21);
        let one = MPoly::one(&ctx);
        let x = monomial(&ctx, &[1, 0]);
        let y = monomial(&ctx, &[0, 1]);
        let x1 = add_polys(&x, &one, &arena);
        let y1 = add_polys(&y, &one, &arena);

        let mut m = RatMat::zero(&ctx, 4, 4);
        m.set(0, 0, rat(MPoly::zero(&ctx), one.clone()));
        m.set(0, 1, rat(one.clone(), x1.clone()));
        m.set(1, 0, rat(y.clone(), one.clone()));
        m.set(1, 2, rat(one.clone(), y1.clone()));
        m.set(2, 1, rat(one.clone(), one.clone()));
        m.set(2, 3, rat(x.clone(), one.clone()));
        m.set(3, 2, rat(one.clone(), one.clone()));
        m.set(3, 3, rat(one.clone(), x1.clone()));

        let reference = det_rat(&m, &arena);
        let sparse = det_rat_sparse(&m, &arena).expect("sparse determinant");
        assert!(
            reference.sub(&sparse, &arena).is_zero(),
            "swap-sign determinant differs: reference={:?}, sparse={:?}",
            reference,
            sparse
        );
    }
}
