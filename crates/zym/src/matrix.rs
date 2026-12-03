//! [`Matrix`] (symbolic) and [`IntMatrix`] (exact integer normal forms).
//!
//! ```rust
//! use zym::prelude::*;
//!
//! let ctx = Context::new();
//! let (a, b, c, d) = (ctx.symbol("a"), ctx.symbol("b"), ctx.symbol("c"), ctx.symbol("d"));
//! let m = Matrix::new(&ctx, vec![vec![a, b], vec![c, d]]).unwrap();
//! assert_eq!(m.det().simplify().to_infix(), "a*d - b*c");
//! ```

use std::fmt;
use std::ops::Index;

use zym_core::{ExprId, FunKind, Op, RegionKind, SymbolId};
use zym_linalg::{sym_det, sym_inv, sym_rref, sym_solve, SymMatrix};

use crate::context::Context;
use crate::error::ZymError;
use crate::expr::Expr;
use crate::BigInt;

pub use zym_linalg::BranchConfig;

/// Generic solution with the nonzero conditions it relies on.
#[derive(Clone, Debug)]
pub struct GuardedSolution {
    /// The generic solution column.
    pub solution: Vec<Expr>,
    /// Pivot/denominator conditions assumed nonzero.
    pub non_degeneracy: Vec<Expr>,
}

/// Classification of one singular branch.
#[derive(Clone, Debug)]
pub enum BranchOutcome {
    /// Unique solution under the branch assumptions.
    Unique(Vec<Expr>),
    /// Underdetermined: infinitely many solutions.
    Underdetermined { rref: Matrix, rank: usize },
    /// No solution on this branch.
    Inconsistent,
}

/// One branch of [`Matrix::solve_branched`].
#[derive(Clone, Debug)]
pub struct SolveBranch {
    pub equal_zero: Vec<Expr>,
    pub nonzero: Vec<Expr>,
    pub outcome: BranchOutcome,
}

fn map_linalg_error(e: zym_linalg::LinalgError) -> ZymError {
    match e {
        zym_linalg::LinalgError::CapacityExceeded => ZymError::CapacityExceeded,
        zym_linalg::LinalgError::Unsupported => {
            ZymError::value("guarded solve does not support this system shape")
        }
    }
}

/// A dense symbolic matrix: every entry belongs to one [`Context`].
#[derive(Clone)]
pub struct Matrix {
    ctx: Context,
    rows: usize,
    cols: usize,
    entries: Vec<Expr>,
}

impl Matrix {
    /// Builds a matrix from nested rows.
    ///
    /// An empty `rows` vector builds the 0x0 matrix; rows of differing lengths
    /// or an empty row are rejected.
    pub fn new(ctx: &Context, rows: Vec<Vec<Expr>>) -> Result<Self, ZymError> {
        if rows.is_empty() {
            return Ok(Self::from_entries(ctx, 0, 0, Vec::new())?);
        }
        let cols = rows[0].len();
        if cols == 0 {
            return Err(ZymError::Shape("matrix rows must not be empty".to_string()));
        }
        if rows.iter().any(|row| row.len() != cols) {
            return Err(ZymError::Shape(
                "all matrix rows must have the same length".to_string(),
            ));
        }
        let n_rows = rows.len();
        Self::from_entries(ctx, n_rows, cols, rows.into_iter().flatten().collect())
    }

    /// Builds a matrix from a row-major flat entry list.
    pub fn from_flat(
        ctx: &Context,
        rows: usize,
        cols: usize,
        data: Vec<Expr>,
    ) -> Result<Self, ZymError> {
        Self::from_entries(ctx, rows, cols, data)
    }

    fn from_entries(
        ctx: &Context,
        rows: usize,
        cols: usize,
        entries: Vec<Expr>,
    ) -> Result<Self, ZymError> {
        if entries.len() != rows * cols {
            return Err(ZymError::Shape(format!(
                "a {rows}x{cols} matrix needs {} entries, got {}",
                rows * cols,
                entries.len()
            )));
        }
        for entry in &entries {
            ctx.ensure_same(entry)?;
        }
        Ok(Self {
            ctx: ctx.clone(),
            rows,
            cols,
            entries,
        })
    }

    /// The `n x n` identity matrix.
    pub fn eye(ctx: &Context, n: usize) -> Self {
        let zero = ctx.zero();
        let one = ctx.one();
        let mut entries = vec![zero; n * n];
        for i in 0..n {
            entries[i * n + i] = one.clone();
        }
        Self {
            ctx: ctx.clone(),
            rows: n,
            cols: n,
            entries,
        }
    }

    /// A `rows x cols` zero matrix.
    pub fn zeros(ctx: &Context, rows: usize, cols: usize) -> Self {
        Self {
            ctx: ctx.clone(),
            rows,
            cols,
            entries: vec![ctx.zero(); rows * cols],
        }
    }

    /// Number of rows.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Number of columns.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// `(rows, cols)`.
    pub fn shape(&self) -> (usize, usize) {
        (self.rows, self.cols)
    }

    /// `true` when `rows == cols`.
    pub fn is_square(&self) -> bool {
        self.rows == self.cols
    }

    /// Copies the entry at `(r, c)`.
    ///
    /// # Panics
    ///
    /// Panics when the index is out of range; see [`Matrix::try_get`].
    pub fn get(&self, r: usize, c: usize) -> Expr {
        self.try_get(r, c)
            .unwrap_or_else(|e| panic!("Matrix::get({r}, {c}) failed: {e}"))
    }

    /// Fallible [`Matrix::get`].
    pub fn try_get(&self, r: usize, c: usize) -> Result<Expr, ZymError> {
        if r >= self.rows || c >= self.cols {
            return Err(ZymError::Shape(format!(
                "index ({r}, {c}) out of range for a {}x{} matrix",
                self.rows, self.cols
            )));
        }
        Ok(self.entries[r * self.cols + c].clone())
    }

    /// The context every entry belongs to.
    pub fn context(&self) -> &Context {
        &self.ctx
    }

    /// The flat row-major entry list.
    pub fn entries(&self) -> &[Expr] {
        &self.entries
    }

    /// Row-major nesting of the entries.
    pub fn to_rows(&self) -> Vec<Vec<Expr>> {
        self.entries
            .chunks(self.cols.max(1))
            .map(|row| row.to_vec())
            .collect()
    }

    fn sym(&self) -> SymMatrix {
        SymMatrix::new(
            self.rows,
            self.cols,
            self.entries.iter().map(|e| e.raw_id()).collect(),
        )
    }

    fn rebuild(&self, entries: Vec<Expr>) -> Matrix {
        Matrix {
            ctx: self.ctx.clone(),
            rows: self.rows,
            cols: self.cols,
            entries,
        }
    }

    /// Applies `f` to every entry.
    ///
    /// # Panics
    ///
    /// Panics when `f` returns an expression from another context.
    pub fn apply<F>(&self, mut f: F) -> Matrix
    where
        F: FnMut(Expr) -> Expr,
    {
        let entries = self
            .entries
            .iter()
            .map(|entry| {
                let out = f(entry.clone());
                self.ctx.ensure_same(&out).unwrap_or_else(|e| panic!("{e}"));
                out
            })
            .collect();
        self.rebuild(entries)
    }

    /// Transpose.
    pub fn transpose(&self) -> Matrix {
        let mut entries = Vec::with_capacity(self.entries.len());
        for c in 0..self.cols {
            for r in 0..self.rows {
                entries.push(self.entries[r * self.cols + c].clone());
            }
        }
        Matrix {
            ctx: self.ctx.clone(),
            rows: self.cols,
            cols: self.rows,
            entries,
        }
    }

    /// Full simplifier applied to every entry.
    /// Arbitrary-precision evaluation of every entry.
    pub fn evalf_mp(&self, dps: u32) -> Matrix {
        self.apply(|e| e.evalf_mp(dps))
    }

    pub fn simplify(&self) -> Matrix {
        let entries = {
            let arena = self.ctx.read();
            self.entries
                .iter()
                .map(|e| self.ctx.make_expr(zym_rules::simplify(&arena, e.raw_id())))
                .collect()
        };
        self.rebuild(entries)
    }

    /// Substitutes `(symbol, value)` pairs in every entry.
    pub fn subs(&self, pairs: &[(Expr, Expr)]) -> Matrix {
        let entries = {
            let arena = self.ctx.read();
            let mut resolved = Vec::with_capacity(pairs.len());
            for (old, new) in pairs {
                self.ctx
                    .ensure_same(old)
                    .and_then(|_| self.ctx.ensure_same(new))
                    .unwrap_or_else(|e| panic!("{e}"));
                resolved.push((symbol_id(&self.ctx, &arena, old), new.raw_id()));
            }
            self.entries
                .iter()
                .map(|e| {
                    let id = zym_rules::subs(&arena, e.raw_id(), &resolved);
                    self.ctx.make_expr(id)
                })
                .collect()
        };
        self.rebuild(entries)
    }

    // ------------------------------------------------------------------
    // Linear algebra
    // ------------------------------------------------------------------

    /// Determinant (`self` must be square).
    ///
    /// # Panics
    ///
    /// Panics on a non-square matrix; see [`Matrix::try_det`].
    pub fn det(&self) -> Expr {
        self.try_det()
            .unwrap_or_else(|e| panic!("Matrix::det() failed: {e}"))
    }

    /// Fallible [`Matrix::det`].
    pub fn try_det(&self) -> Result<Expr, ZymError> {
        if !self.is_square() {
            return Err(ZymError::Shape(
                "det() requires a square matrix".to_string(),
            ));
        }
        let m = self.sym();
        let id = {
            let arena = self.ctx.read();
            sym_det(&arena, &m)
        };
        Ok(self.ctx.make_expr(id))
    }

    /// Reduced row echelon form plus the pivot columns.
    pub fn rref(&self) -> Result<(Matrix, Vec<usize>), ZymError> {
        let m = self.sym();
        let (reduced, pivots) = {
            let arena = self.ctx.read();
            sym_rref(&arena, &m)
        };
        let entries = reduced
            .entries
            .into_iter()
            .map(|id| self.ctx.make_expr(id))
            .collect();
        Ok((
            Matrix {
                ctx: self.ctx.clone(),
                rows: reduced.rows,
                cols: reduced.cols,
                entries,
            },
            pivots,
        ))
    }

    /// Solves `self * x = rhs`; errors when there is no unique solution.
    pub fn solve(&self, rhs: &[Expr]) -> Result<Vec<Expr>, ZymError> {
        if rhs.len() != self.rows {
            return Err(ZymError::Shape(format!(
                "solve() needs {} right-hand side entries, got {}",
                self.rows,
                rhs.len()
            )));
        }
        for expr in rhs {
            self.ctx.ensure_same(expr)?;
        }
        let m = self.sym();
        let rhs_ids: Vec<ExprId> = rhs.iter().map(|e| e.raw_id()).collect();
        let solution = {
            let arena = self.ctx.read();
            sym_solve(&arena, &m, &rhs_ids)
        };
        let solution = solution.ok_or_else(|| {
            ZymError::value("system has no unique solution (singular or inconsistent)")
        })?;
        Ok(solution
            .into_iter()
            .map(|id| self.ctx.make_expr(id))
            .collect())
    }

    /// Solves `self * rhs = b` generically, returning the solution together
    /// with every pivot/denominator condition it assumes nonzero.
    ///
    /// `rhs` must be an `n x 1` column. `Ok(None)` means the generic system is
    /// singular or inconsistent; use [`Matrix::solve_branched`] to enumerate
    /// the singular loci.
    pub fn solve_guarded(&self, rhs: &Matrix) -> Result<Option<GuardedSolution>, ZymError> {
        if rhs.rows != self.rows || rhs.cols != 1 {
            return Err(ZymError::Shape(format!(
                "solve_guarded() needs a {}x1 right-hand side, got {}x{}",
                self.rows, rhs.rows, rhs.cols
            )));
        }
        for r in 0..rhs.rows {
            self.ctx.ensure_same(&rhs.get(r, 0))?;
        }
        let b: Vec<ExprId> = (0..rhs.rows).map(|r| rhs.get(r, 0).raw_id()).collect();
        let m = self.sym();
        let result = {
            let arena = self.ctx.read();
            m.solve_guarded(&arena, &b)
        };
        let result = result.map_err(map_linalg_error)?;
        Ok(result.map(|guarded| GuardedSolution {
            solution: guarded
                .solution
                .into_iter()
                .map(|id| self.ctx.make_expr(id))
                .collect(),
            non_degeneracy: guarded
                .non_degeneracy
                .into_iter()
                .map(|id| self.ctx.make_expr(id))
                .collect(),
        }))
    }

    /// Enumerates the generic solution and the finitely many singular branches.
    pub fn solve_branched(
        &self,
        rhs: &Matrix,
        cfg: BranchConfig,
    ) -> Result<Vec<SolveBranch>, ZymError> {
        if rhs.rows != self.rows || rhs.cols != 1 {
            return Err(ZymError::Shape(format!(
                "solve_branched() needs a {}x1 right-hand side, got {}x{}",
                self.rows, rhs.rows, rhs.cols
            )));
        }
        let b: Vec<ExprId> = (0..rhs.rows).map(|r| rhs.get(r, 0).raw_id()).collect();
        let m = self.sym();
        let branches = {
            let arena = self.ctx.read();
            m.solve_branched(&arena, &b, cfg)
        };
        let branches = branches.map_err(map_linalg_error)?;
        let convert = |ids: Vec<ExprId>| -> Vec<Expr> {
            ids.into_iter().map(|id| self.ctx.make_expr(id)).collect()
        };
        let wrap = |m: &SymMatrix| Matrix {
            ctx: self.ctx.clone(),
            rows: m.rows,
            cols: m.cols,
            entries: m.entries.iter().map(|&id| self.ctx.make_expr(id)).collect(),
        };
        Ok(branches
            .into_iter()
            .map(|branch| SolveBranch {
                equal_zero: convert(branch.equal_zero),
                nonzero: convert(branch.nonzero),
                outcome: match branch.outcome {
                    zym_linalg::BranchOutcome::Unique(values) => {
                        BranchOutcome::Unique(convert(values))
                    }
                    zym_linalg::BranchOutcome::Underdetermined { rref, rank } => {
                        BranchOutcome::Underdetermined {
                            rref: wrap(&rref),
                            rank,
                        }
                    }
                    zym_linalg::BranchOutcome::Inconsistent => BranchOutcome::Inconsistent,
                },
            })
            .collect())
    }

    /// General solution of `self * x = rhs`, parametrised by fresh symbols.
    ///
    /// Returns `(solution, params)`: `solution` is an `n x 1` column whose
    /// free entries are the parameters, and `params` is a `k x 1` column of
    /// those fresh parameters. Inconsistent systems are rejected.
    pub fn gauss_jordan_solve(&self, rhs: &[Expr]) -> Result<(Matrix, Matrix), ZymError> {
        if rhs.len() != self.rows {
            return Err(ZymError::Shape(format!(
                "gauss_jordan_solve() needs {} right-hand side entries, got {}",
                self.rows,
                rhs.len()
            )));
        }
        for expr in rhs {
            self.ctx.ensure_same(expr)?;
        }
        let m = self.sym();
        let rhs_ids: Vec<ExprId> = rhs.iter().map(|e| e.raw_id()).collect();
        let solved = {
            let arena = self.ctx.read();
            zym_linalg::sym_gauss_jordan_solve(&arena, &m, &rhs_ids)
        };
        let solved = solved.map_err(|_| ZymError::value("System has no solution"))?;
        let wrap = |shape: (usize, usize), ids: Vec<ExprId>| Matrix {
            ctx: self.ctx.clone(),
            rows: shape.0,
            cols: shape.1,
            entries: ids.into_iter().map(|id| self.ctx.make_expr(id)).collect(),
        };
        Ok((
            wrap(
                (solved.solution.rows, solved.solution.cols),
                solved.solution.entries,
            ),
            wrap(
                (solved.params.rows, solved.params.cols),
                solved.params.entries,
            ),
        ))
    }

    /// Matrix inverse.
    pub fn inv(&self) -> Result<Matrix, ZymError> {
        if !self.is_square() {
            return Err(ZymError::Shape(
                "inv() requires a square matrix".to_string(),
            ));
        }
        let m = self.sym();
        let inverse = {
            let arena = self.ctx.read();
            sym_inv(&arena, &m)
        };
        let inverse = inverse.ok_or_else(|| ZymError::value("matrix is singular"))?;
        let entries = inverse
            .entries
            .into_iter()
            .map(|id| self.ctx.make_expr(id))
            .collect();
        Ok(Matrix {
            ctx: self.ctx.clone(),
            rows: inverse.rows,
            cols: inverse.cols,
            entries,
        })
    }

    /// Characteristic polynomial `det(lambda*I - self)` in `var`.
    pub fn charpoly(&self, var: &Expr) -> Expr {
        if !self.is_square() {
            panic!("Matrix::charpoly() requires a square matrix");
        }
        let id = {
            let arena = self.ctx.read();
            let sym = symbol_id(&self.ctx, &arena, var);
            let var_expr = arena.intern_sym(RegionKind::Base, sym);
            let m = self.sym();
            zym_linalg::charpoly(&arena, &m, var_expr)
        };
        self.ctx.make_expr(id)
    }

    /// Eigenvalues with algebraic multiplicities.
    ///
    /// Mirrors the Phase 6C.3 pipeline: factor the exact characteristic
    /// polynomial, solve every irreducible factor in closed form and merge the
    /// repeated roots. An irreducible factor of degree >= 5 has no general
    /// closed form and yields [`ZymError::UnsupportedDegree5`].
    ///
    /// ```rust
    /// use zym::prelude::*;
    ///
    /// let ctx = Context::new();
    /// let (a, b, c, d) = (ctx.symbol("a"), ctx.symbol("b"), ctx.symbol("c"), ctx.symbol("d"));
    /// let m = Matrix::new(&ctx, vec![vec![a, b], vec![c, d]]).unwrap();
    /// let roots = m.eigenvals().unwrap();
    /// assert_eq!(roots.len(), 2);
    /// ```
    pub fn eigenvals(&self) -> Result<Vec<(Expr, usize)>, ZymError> {
        if !self.is_square() {
            return Err(ZymError::Shape(
                "eigenvals() requires a square matrix".to_string(),
            ));
        }
        if self.rows == 0 {
            return Ok(Vec::new());
        }
        if self.rows == 1 {
            return Ok(vec![(self.entries[0].clone(), 1)]);
        }
        let arena = self.ctx.read();
        let m = self.sym();
        // A fresh internal variable not present in the matrix.
        let mut used: Vec<String> = Vec::new();
        for &entry in &m.entries {
            for sym in zym_rules::free_symbols(&arena, entry) {
                used.push(arena.symbols.name(sym).to_string());
            }
        }
        let mut name = String::from("lambda");
        let mut suffix = 0usize;
        while used.iter().any(|existing| *existing == name) {
            suffix += 1;
            name = format!("lambda_{suffix}");
        }
        let lam_sym = arena.symbol(&name);
        let lam = arena.intern_sym(RegionKind::Base, lam_sym);
        let poly = zym_linalg::charpoly(&arena, &m, lam);
        let factored = zym_rules::factor_expr(&arena, poly);
        let mut factors: Vec<(ExprId, usize)> = Vec::new();
        collect_factors(&arena, factored, 1, lam_sym, &mut factors);
        let mut out: Vec<(ExprId, usize)> = Vec::new();
        for (factor, mult) in factors {
            let degree = polynomial_degree(&arena, factor, lam_sym);
            if degree == 0 {
                continue;
            }
            if degree > 4 {
                return Err(ZymError::UnsupportedDegree5);
            }
            let mut roots = zym_rules::solve_expr(&arena, factor, lam_sym);
            if roots.is_empty() {
                let zero = arena.int(RegionKind::Base, 0);
                roots = match degree {
                    1 => {
                        let coeffs = poly_coeffs(&arena, factor, lam_sym, 1, zero);
                        let inv =
                            arena.pow(RegionKind::Base, coeffs[1], arena.int(RegionKind::Base, -1));
                        vec![arena.neg(
                            RegionKind::Base,
                            arena.mul(RegionKind::Base, &[coeffs[0], inv]),
                        )]
                    }
                    2 => {
                        let coeffs = poly_coeffs(&arena, factor, lam_sym, 2, zero);
                        quadratic_roots(&arena, &coeffs)
                    }
                    _ => {
                        return Err(ZymError::value(format!(
                            "eigenvals() could not solve the characteristic factor {}",
                            zym_syntax::format_infix(&arena, factor)
                        )))
                    }
                };
            }
            for root in roots {
                // Canonicalise the root (e.g. `-a*(-1)^-1` -> `a`).
                let root = zym_rules::simplify(&arena, root);
                match out.iter_mut().find(|(e, _)| *e == root) {
                    Some((_, count)) => *count += mult,
                    None => out.push((root, mult)),
                }
            }
        }
        drop(arena);
        Ok(out
            .into_iter()
            .map(|(id, mult)| (self.ctx.make_expr(id), mult))
            .collect())
    }

    /// `\left[\begin{matrix} ... \end{matrix}\right]` LaTeX form.
    pub fn to_latex(&self) -> String {
        let arena = self.ctx.read();
        let mut out = String::from("\\left[\\begin{matrix} ");
        for r in 0..self.rows {
            if r > 0 {
                out.push_str(" \\\\ ");
            }
            for c in 0..self.cols {
                if c > 0 {
                    out.push_str(" & ");
                }
                let cfg = zym_syntax::FormatConfig {
                    pretty_bigfloat: true,
                    ..zym_syntax::FormatConfig::default()
                };
                out.push_str(&zym_syntax::format_latex_with_config(
                    &arena,
                    self.entries[r * self.cols + c].raw_id(),
                    &cfg,
                ));
            }
        }
        out.push_str(" \\end{matrix}\\right]");
        out
    }

    // ------------------------------------------------------------------
    // Arithmetic
    // ------------------------------------------------------------------

    fn zip(&self, rhs: &Matrix, what: &str) -> Result<(), ZymError> {
        if !self.ctx.same(&rhs.ctx) {
            return Err(ZymError::ForeignContext);
        }
        if self.shape() != rhs.shape() {
            return Err(ZymError::Shape(format!(
                "{what} shape mismatch: ({}, {}) vs ({}, {})",
                self.rows, self.cols, rhs.rows, rhs.cols
            )));
        }
        Ok(())
    }

    fn add_matrix(&self, rhs: &Matrix) -> Matrix {
        self.zip(rhs, "matrix sum")
            .unwrap_or_else(|e| panic!("{e}"));
        let entries = {
            let arena = self.ctx.read();
            self.entries
                .iter()
                .zip(rhs.entries.iter())
                .map(|(a, b)| {
                    let id = arena.add(RegionKind::Base, &[a.raw_id(), b.raw_id()]);
                    self.ctx.make_expr(id)
                })
                .collect()
        };
        self.rebuild(entries)
    }

    fn sub_matrix(&self, rhs: &Matrix) -> Matrix {
        self.zip(rhs, "matrix difference")
            .unwrap_or_else(|e| panic!("{e}"));
        let entries = {
            let arena = self.ctx.read();
            self.entries
                .iter()
                .zip(rhs.entries.iter())
                .map(|(a, b)| {
                    let id = arena.sub(RegionKind::Base, a.raw_id(), b.raw_id());
                    self.ctx.make_expr(id)
                })
                .collect()
        };
        self.rebuild(entries)
    }

    fn mul_matrix(&self, rhs: &Matrix) -> Matrix {
        if !self.ctx.same(&rhs.ctx) {
            panic!("{}", ZymError::ForeignContext);
        }
        if self.cols != rhs.rows {
            panic!(
                "{}",
                ZymError::Shape(format!(
                    "matrix product shape mismatch: ({}, {}) * ({}, {})",
                    self.rows, self.cols, rhs.rows, rhs.cols
                ))
            );
        }
        let (rows, inner, cols) = (self.rows, self.cols, rhs.cols);
        let entries = {
            let arena = self.ctx.read();
            let mut entries = Vec::with_capacity(rows * cols);
            for i in 0..rows {
                for j in 0..cols {
                    let mut terms = Vec::with_capacity(inner);
                    for t in 0..inner {
                        terms.push(arena.mul(
                            RegionKind::Base,
                            &[
                                self.entries[i * inner + t].raw_id(),
                                rhs.entries[t * cols + j].raw_id(),
                            ],
                        ));
                    }
                    let id = arena.add(RegionKind::Base, &terms);
                    entries.push(self.ctx.make_expr(id));
                }
            }
            entries
        };
        Matrix {
            ctx: self.ctx.clone(),
            rows,
            cols,
            entries,
        }
    }

    fn scale(&self, factor: &Expr) -> Matrix {
        if !self.ctx.same(factor.context()) {
            panic!("{}", ZymError::ForeignContext);
        }
        let entries = {
            let arena = self.ctx.read();
            self.entries
                .iter()
                .map(|e| {
                    let id = arena.mul(RegionKind::Base, &[e.raw_id(), factor.raw_id()]);
                    self.ctx.make_expr(id)
                })
                .collect()
        };
        self.rebuild(entries)
    }
}

impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let arena = self.ctx.read();
        f.write_str("Matrix([")?;
        for r in 0..self.rows {
            if r > 0 {
                f.write_str(", ")?;
            }
            f.write_str("[")?;
            for c in 0..self.cols {
                if c > 0 {
                    f.write_str(", ")?;
                }
                f.write_str(&zym_syntax::format_infix(
                    &arena,
                    self.entries[r * self.cols + c].raw_id(),
                ))?;
            }
            f.write_str("]")?;
        }
        f.write_str("])")
    }
}

impl fmt::Debug for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Matrix({}x{}) {self}", self.rows, self.cols)
    }
}

impl PartialEq for Matrix {
    fn eq(&self, other: &Self) -> bool {
        self.ctx.same(&other.ctx)
            && self.rows == other.rows
            && self.cols == other.cols
            && self.entries == other.entries
    }
}

impl Eq for Matrix {}

impl Index<(usize, usize)> for Matrix {
    type Output = Expr;

    fn index(&self, (r, c): (usize, usize)) -> &Expr {
        assert!(
            r < self.rows && c < self.cols,
            "index ({r}, {c}) out of range for a {}x{} matrix",
            self.rows,
            self.cols
        );
        &self.entries[r * self.cols + c]
    }
}

macro_rules! impl_matrix_binop {
    ($tr:ident, $meth:ident, $inner:ident) => {
        impl std::ops::$tr<Matrix> for Matrix {
            type Output = Matrix;
            fn $meth(self, rhs: Matrix) -> Matrix {
                self.$inner(&rhs)
            }
        }
        impl std::ops::$tr<&Matrix> for Matrix {
            type Output = Matrix;
            fn $meth(self, rhs: &Matrix) -> Matrix {
                self.$inner(rhs)
            }
        }
        impl std::ops::$tr<Matrix> for &Matrix {
            type Output = Matrix;
            fn $meth(self, rhs: Matrix) -> Matrix {
                self.$inner(&rhs)
            }
        }
        impl std::ops::$tr<&Matrix> for &Matrix {
            type Output = Matrix;
            fn $meth(self, rhs: &Matrix) -> Matrix {
                self.$inner(rhs)
            }
        }
    };
}

impl_matrix_binop!(Add, add, add_matrix);
impl_matrix_binop!(Sub, sub, sub_matrix);
impl_matrix_binop!(Mul, mul, mul_matrix);

impl std::ops::Neg for Matrix {
    type Output = Matrix;
    fn neg(self) -> Matrix {
        let entries = {
            let arena = self.ctx.read();
            self.entries
                .iter()
                .map(|e| {
                    let id = arena.neg(RegionKind::Base, e.raw_id());
                    self.ctx.make_expr(id)
                })
                .collect()
        };
        self.rebuild(entries)
    }
}

impl std::ops::Neg for &Matrix {
    type Output = Matrix;
    fn neg(self) -> Matrix {
        -self.clone()
    }
}

impl std::ops::Mul<Expr> for Matrix {
    type Output = Matrix;
    fn mul(self, rhs: Expr) -> Matrix {
        self.scale(&rhs)
    }
}

impl std::ops::Mul<&Expr> for Matrix {
    type Output = Matrix;
    fn mul(self, rhs: &Expr) -> Matrix {
        self.scale(rhs)
    }
}

impl std::ops::Mul<Expr> for &Matrix {
    type Output = Matrix;
    fn mul(self, rhs: Expr) -> Matrix {
        self.scale(&rhs)
    }
}

impl std::ops::Mul<&Expr> for &Matrix {
    type Output = Matrix;
    fn mul(self, rhs: &Expr) -> Matrix {
        self.scale(rhs)
    }
}

impl std::ops::Mul<Matrix> for Expr {
    type Output = Matrix;
    fn mul(self, rhs: Matrix) -> Matrix {
        rhs.scale(&self)
    }
}

impl std::ops::Mul<&Matrix> for Expr {
    type Output = Matrix;
    fn mul(self, rhs: &Matrix) -> Matrix {
        rhs.scale(&self)
    }
}

impl std::ops::Mul<Matrix> for &Expr {
    type Output = Matrix;
    fn mul(self, rhs: Matrix) -> Matrix {
        rhs.scale(self)
    }
}

impl std::ops::Mul<&Matrix> for &Expr {
    type Output = Matrix;
    fn mul(self, rhs: &Matrix) -> Matrix {
        rhs.scale(self)
    }
}

// ----------------------------------------------------------------------
// Exact integer matrices
// ----------------------------------------------------------------------

/// A dense matrix of arbitrary-precision integers.
#[derive(Clone, PartialEq, Eq)]
pub struct IntMatrix {
    m: zym_linalg::IntMatrix,
}

impl IntMatrix {
    /// Builds an integer matrix from nested `i64` rows.
    pub fn new(rows: Vec<Vec<i64>>) -> Result<Self, ZymError> {
        if rows.is_empty() {
            return Err(ZymError::Shape(
                "integer matrix needs at least one row".to_string(),
            ));
        }
        let cols = rows[0].len();
        if cols == 0 {
            return Err(ZymError::Shape("matrix rows must not be empty".to_string()));
        }
        if rows.iter().any(|row| row.len() != cols) {
            return Err(ZymError::Shape(
                "all matrix rows must have the same length".to_string(),
            ));
        }
        let n_rows = rows.len();
        let values: Vec<i64> = rows.into_iter().flatten().collect();
        Ok(Self {
            m: zym_linalg::IntMatrix::from_i64(n_rows, cols, &values),
        })
    }

    /// Number of rows.
    pub fn rows(&self) -> usize {
        self.m.rows
    }

    /// Number of columns.
    pub fn cols(&self) -> usize {
        self.m.cols
    }

    /// `(rows, cols)`.
    pub fn shape(&self) -> (usize, usize) {
        (self.m.rows, self.m.cols)
    }

    /// Copies the entry at `(r, c)`.
    pub fn get(&self, r: usize, c: usize) -> BigInt {
        assert!(
            r < self.m.rows && c < self.m.cols,
            "index ({r}, {c}) out of range for a {}x{} integer matrix",
            self.m.rows,
            self.m.cols
        );
        self.m.data[r * self.m.cols + c].clone()
    }

    /// Row-major nesting of the entries.
    pub fn to_rows(&self) -> Vec<Vec<BigInt>> {
        (0..self.m.rows)
            .map(|r| {
                (0..self.m.cols)
                    .map(|c| self.m.data[r * self.m.cols + c].clone())
                    .collect()
            })
            .collect()
    }

    /// Exact determinant (`None` for non-square matrices).
    pub fn det(&self) -> Option<BigInt> {
        self.m.det()
    }

    /// Determinant as an `i64` when it fits.
    pub fn det_i64(&self) -> Option<i64> {
        self.det()?.to_string().parse::<i64>().ok()
    }

    /// Hermite normal form plus the unimodular transform `U` (`H = U * self`).
    pub fn hnf(&self) -> (IntMatrix, IntMatrix) {
        let (h, u) = zym_linalg::hnf(&self.m);
        (IntMatrix { m: h }, IntMatrix { m: u })
    }

    /// Smith normal form plus `(U, V)` with `S = U * self * V`.
    pub fn snf(&self) -> (IntMatrix, IntMatrix, IntMatrix) {
        let (s, u, v) = zym_linalg::snf(&self.m);
        (IntMatrix { m: s }, IntMatrix { m: u }, IntMatrix { m: v })
    }

    /// LLL-reduced row basis (`delta = 3/4`) plus the transform
    /// (`basis_out = transform * self`).
    pub fn lll(&self) -> Result<(IntMatrix, IntMatrix), ZymError> {
        let result = zym_linalg::lll(&self.m)?;
        Ok((
            IntMatrix { m: result.basis },
            IntMatrix {
                m: result.transform,
            },
        ))
    }

    /// The row-major engine matrix (the `raw` escape hatch).
    pub fn raw(&self) -> &zym_linalg::IntMatrix {
        &self.m
    }
}

impl fmt::Display for IntMatrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IntMatrix([")?;
        for r in 0..self.m.rows {
            if r > 0 {
                f.write_str(", ")?;
            }
            f.write_str("[")?;
            for c in 0..self.m.cols {
                if c > 0 {
                    f.write_str(", ")?;
                }
                f.write_str(&self.m.data[r * self.m.cols + c].to_string())?;
            }
            f.write_str("]")?;
        }
        f.write_str("])")
    }
}

impl fmt::Debug for IntMatrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IntMatrix({}x{}) {self}", self.m.rows, self.m.cols)
    }
}

// ----------------------------------------------------------------------
// Eigenvalue helpers (ported from the Phase 6C.3 `zym-py` implementation)
// ----------------------------------------------------------------------

/// Extracts the [`SymbolId`] of a symbol expression.
fn symbol_id(ctx: &Context, arena: &zym_core::Arena, expr: &Expr) -> SymbolId {
    assert!(ctx.same(expr.context()), "{}", ZymError::ForeignContext);
    let id = expr.raw_id();
    assert!(
        arena.op(id) == Op::Sym,
        "expected a single symbol, got `{}`",
        zym_syntax::format_infix(arena, id)
    );
    SymbolId(arena.node(id).payload)
}

/// Polynomial degree in `lam` (0 for constants).
fn polynomial_degree(arena: &zym_core::Arena, id: ExprId, lam: SymbolId) -> u32 {
    match arena.op(id) {
        Op::Sym => {
            if arena.node(id).payload == lam.0 {
                1
            } else {
                0
            }
        }
        Op::Zero | Op::Int | Op::Rat => 0,
        Op::Add => arena
            .children_of(id)
            .iter()
            .map(|&child| polynomial_degree(arena, child, lam))
            .max()
            .unwrap_or(0),
        Op::Mul => arena
            .children_of(id)
            .iter()
            .map(|&child| polynomial_degree(arena, child, lam))
            .sum(),
        Op::Pow => {
            let args = arena.children_of(id);
            if args.len() != 2 {
                return 0;
            }
            let base = polynomial_degree(arena, args[0], lam);
            match arena.coeff_of(args[1]).and_then(|c| c.as_small_int()) {
                Some(k) if k > 0 => base.saturating_mul(k as u32),
                _ => 0,
            }
        }
        _ => 0,
    }
}

/// Coefficients `c0..c_degree` of a polynomial in `lam`, via derivatives at 0.
fn poly_coeffs(
    arena: &zym_core::Arena,
    factor: ExprId,
    lam: SymbolId,
    degree: u32,
    zero: ExprId,
) -> Vec<ExprId> {
    let mut out = Vec::with_capacity(degree as usize + 1);
    let mut current = factor;
    let mut factorial: i64 = 1;
    for k in 0..=degree {
        let at_zero = zym_rules::subs(arena, current, &[(lam, zero)]);
        let value = zym_rules::simplify(arena, at_zero);
        let coeff = if factorial == 1 {
            value
        } else {
            let denom = arena.int(RegionKind::Base, factorial);
            let inv = arena.pow(RegionKind::Base, denom, arena.int(RegionKind::Base, -1));
            zym_rules::simplify(arena, arena.mul(RegionKind::Base, &[value, inv]))
        };
        out.push(coeff);
        if k < degree {
            current = zym_rules::diff(arena, current, lam);
            factorial *= k as i64 + 1;
        }
    }
    out
}

/// Closed-form roots of `c2*lam^2 + c1*lam + c0 = 0`.
fn quadratic_roots(arena: &zym_core::Arena, coeffs: &[ExprId]) -> Vec<ExprId> {
    let (c0, c1, c2) = (coeffs[0], coeffs[1], coeffs[2]);
    let two = arena.int(RegionKind::Base, 2);
    let four = arena.int(RegionKind::Base, 4);
    let neg_b = arena.neg(RegionKind::Base, c1);
    let b_sq = arena.pow(RegionKind::Base, c1, two);
    let four_ac = arena.mul(RegionKind::Base, &[four, c2, c0]);
    let disc = arena.sub(RegionKind::Base, b_sq, four_ac);
    let root = arena.fun(RegionKind::Base, FunKind::Sqrt, &[disc]);
    let denominator = arena.mul(RegionKind::Base, &[two, c2]);
    let inv = arena.pow(
        RegionKind::Base,
        denominator,
        arena.int(RegionKind::Base, -1),
    );
    let plus = arena.add(RegionKind::Base, &[neg_b, root]);
    let minus = arena.sub(RegionKind::Base, neg_b, root);
    vec![
        arena.mul(RegionKind::Base, &[plus, inv]),
        arena.mul(RegionKind::Base, &[minus, inv]),
    ]
}

/// Walks a factored characteristic polynomial and records
/// `(irreducible factor, multiplicity)`.
fn collect_factors(
    arena: &zym_core::Arena,
    id: ExprId,
    mult: usize,
    lam: SymbolId,
    out: &mut Vec<(ExprId, usize)>,
) {
    match arena.op(id) {
        Op::Mul => {
            for &child in arena.children_of(id) {
                collect_factors(arena, child, mult, lam, out);
            }
        }
        Op::Pow => {
            let args = arena.children_of(id);
            if args.len() == 2 {
                if let Some(k) = arena
                    .coeff_of(args[1])
                    .and_then(|c| c.as_small_int())
                    .filter(|k| *k > 0)
                {
                    collect_factors(arena, args[0], mult.saturating_mul(k as usize), lam, out);
                    return;
                }
            }
            if zym_rules::depends_on(arena, id, lam) {
                out.push((id, mult));
            }
        }
        _ => {
            if zym_rules::depends_on(arena, id, lam) {
                out.push((id, mult));
            }
        }
    }
}
