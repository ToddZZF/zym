//! `zym.Matrix` (symbolic) and `zym.IntMatrix` (exact integer forms).

use std::sync::Arc;

use malachite_nz::integer::Integer;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyInt, PyList, PyTuple};
use zym_core::{Arena, ExprId, FunKind, Op, RegionKind, SymbolId};
use zym_linalg::{IntMatrix, SymMatrix};

use crate::context::CtxState;
use crate::error::{from_int_forms, type_err, value};
use crate::expr::{
    expr_symbol, mount_subs_pairs, prepare, prepare_all, prepare_subs_pairs, Coerced, PyExpr,
};

/// Maximum number of entries a Python symbolic matrix may request.
///
/// The cap runs before any allocation so `Matrix(2**63, 2, [])` and
/// `Matrix(2**40, 1, [1])` raise `ValueError` instead of wrapping the dimension
/// product or aborting the interpreter on an impossible allocation.
pub(crate) const MAX_SYMBOLIC_MATRIX_ENTRIES: usize = 1_000_000;

/// Checks a `(rows, cols)` pair and returns the entry count.
pub(crate) fn checked_entry_count(rows: usize, cols: usize, what: &str) -> PyResult<usize> {
    let total = rows
        .checked_mul(cols)
        .ok_or_else(|| value(format!("{what} dimensions {rows}x{cols} overflow usize")))?;
    if total > MAX_SYMBOLIC_MATRIX_ENTRIES {
        return Err(value(format!(
            "{what} has {total} entries; the maximum is {MAX_SYMBOLIC_MATRIX_ENTRIES}"
        )));
    }
    Ok(total)
}

/// Reads and prepares a list of rows without taking the arena lock.
fn prepare_rows(ctx: &Arc<CtxState>, data: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<Coerced>>> {
    let mut rows = Vec::new();
    for row in data.try_iter()? {
        let row = row?;
        let mut entries = Vec::new();
        for item in row.try_iter()? {
            entries.push(prepare(ctx, &item?)?);
        }
        if entries.is_empty() {
            return Err(value("matrix rows must not be empty"));
        }
        rows.push(entries);
    }
    if rows.is_empty() {
        return Err(value("matrix needs at least one row"));
    }
    let cols = rows[0].len();
    if rows.iter().any(|r| r.len() != cols) {
        return Err(value("all matrix rows must have the same length"));
    }
    checked_entry_count(rows.len(), cols, "matrix")?;
    Ok(rows)
}

/// Mounts prepared rows under one arena lock.
fn mount_rows(rows: &[Vec<Coerced>], arena: &Arena) -> PyResult<Vec<Vec<ExprId>>> {
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(
            row.iter()
                .map(|entry| entry.mount(arena))
                .collect::<PyResult<Vec<_>>>()?,
        );
    }
    Ok(out)
}

/// Materializes and prepares a flat value sequence without the arena lock.
fn prepare_flat(ctx: &Arc<CtxState>, data: &Bound<'_, PyAny>) -> PyResult<Vec<Coerced>> {
    let items: Vec<Bound<'_, PyAny>> = data.try_iter()?.collect::<PyResult<_>>()?;
    prepare_all(ctx, items)
}

/// Converts an exact integer to a Python `int` of any size.
fn integer_to_py(py: Python<'_>, v: &Integer) -> PyResult<Py<PyAny>> {
    let builtins = py.import("builtins")?;
    Ok(builtins.getattr("int")?.call1((v.to_string(),))?.unbind())
}

/// A dense symbolic matrix.
#[pyclass(name = "Matrix", module = "zym", frozen)]
pub struct PyMatrix {
    ctx: Arc<CtxState>,
    m: Arc<SymMatrix>,
}

impl PyMatrix {
    fn from_matrix(ctx: Arc<CtxState>, m: SymMatrix) -> Self {
        Self {
            ctx,
            m: Arc::new(m),
        }
    }
}

/// Context of the first `Expr` of a *flat* value sequence, if any.
fn flat_expr_ctx(data: &Bound<'_, PyAny>) -> Option<Arc<CtxState>> {
    if !data.is_instance_of::<PyList>() && !data.is_instance_of::<PyTuple>() {
        return None;
    }
    for item in data.try_iter().ok()? {
        let item = item.ok()?;
        if let Ok(expr) = item.cast::<PyExpr>() {
            return Some(Arc::clone(&expr.get().ctx));
        }
    }
    None
}

/// Grassmann-style polynomial degree in `lam` (0 for constants).
fn polynomial_degree(arena: &Arena, id: ExprId, lam: SymbolId) -> u32 {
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

/// Context of the first `Expr` entry of a matrix literal, if any.
///
/// Only list/tuple literals are inspected (an arbitrary iterator must not be
/// consumed twice); everything else stays in the default context.
fn first_expr_ctx(data: &Bound<'_, PyAny>) -> Option<Arc<CtxState>> {
    if !data.is_instance_of::<PyList>() && !data.is_instance_of::<PyTuple>() {
        return None;
    }
    for row in data.try_iter().ok()? {
        let row = row.ok()?;
        for item in row.try_iter().ok()? {
            let item = item.ok()?;
            if let Ok(expr) = item.cast::<PyExpr>() {
                return Some(Arc::clone(&expr.get().ctx));
            }
        }
    }
    None
}

impl PyMatrix {
    /// Rejects a foreign context or a shape mismatch between two matrices.
    fn ensure_same(&self, other: &PyMatrix) -> PyResult<()> {
        if !Arc::ptr_eq(&self.ctx, &other.ctx) {
            return Err(value(
                "cannot combine matrices from different zym.Context instances",
            ));
        }
        if self.m.rows != other.m.rows || self.m.cols != other.m.cols {
            return Err(value(format!(
                "matrix shape mismatch: ({}, {}) vs ({}, {})",
                self.m.rows, self.m.cols, other.m.rows, other.m.cols
            )));
        }
        Ok(())
    }

    /// Matrix product `self * rhs` (shared by `*` and `@`).
    fn mul_matrix(&self, rhs: &PyMatrix) -> PyResult<PyMatrix> {
        if !Arc::ptr_eq(&self.ctx, &rhs.ctx) {
            return Err(value(
                "cannot combine matrices from different zym.Context instances",
            ));
        }
        if self.m.cols != rhs.m.rows {
            return Err(value(format!(
                "matrix product shape mismatch: ({}, {}) * ({}, {})",
                self.m.rows, self.m.cols, rhs.m.rows, rhs.m.cols
            )));
        }
        let arena = self.ctx.read()?;
        let (rows, inner, cols) = (self.m.rows, self.m.cols, rhs.m.cols);
        let mut entries = Vec::with_capacity(rows * cols);
        for i in 0..rows {
            for j in 0..cols {
                let mut terms = Vec::with_capacity(inner);
                for t in 0..inner {
                    terms.push(arena.mul(RegionKind::Base, &[self.m.get(i, t), rhs.m.get(t, j)]));
                }
                entries.push(arena.add(RegionKind::Base, &terms));
            }
        }
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(rows, cols, entries),
        ))
    }

    /// Builds a matrix by applying `f` to every entry.
    fn map_entries(&self, f: impl Fn(ExprId) -> ExprId) -> PyMatrix {
        let entries = self.m.entries.iter().map(|&e| f(e)).collect();
        PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        )
    }
}

/// Coefficients `c0..c_degree` of a polynomial in `lam`, via derivatives at 0.
fn poly_coeffs(
    arena: &Arena,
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

/// Closed-form roots of `c2*lam^2 + c1*lam + c0 = 0` (symbolic coefficients).
fn quadratic_roots(arena: &Arena, coeffs: &[ExprId]) -> Vec<ExprId> {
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
    arena: &Arena,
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

#[pymethods]
impl PyMatrix {
    /// `Matrix([[a, b], [c, d]])`, `Matrix([a, b])` (column vector),
    /// `Matrix([], )` (0×0) or `Matrix(rows, cols, flat_values)`.
    #[new]
    #[pyo3(signature = (data, cols=None, values=None))]
    fn new(
        data: &Bound<'_, PyAny>,
        cols: Option<usize>,
        values: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        if let Some(n_cols) = cols {
            let n_rows: usize = data
                .extract()
                .map_err(|_| type_err("Matrix(rows, cols, values) needs integer row count"))?;
            // Check the product *before* allocating: `rows * cols` can wrap,
            // and a multi-terabyte `Vec::with_capacity` aborts the interpreter.
            let expected = checked_entry_count(n_rows, n_cols, "Matrix(rows, cols, values)")?;
            let values = values
                .ok_or_else(|| type_err("Matrix(rows, cols, values) needs the value sequence"))?;
            let ctx = flat_expr_ctx(values).unwrap_or_else(crate::context::global_state);
            // Materialize at most `expected + 1` items; this validates the
            // length before any expected-sized allocation.
            let mut raw: Vec<Bound<'_, PyAny>> = Vec::new();
            for item in values.try_iter()? {
                if raw.len() == expected {
                    return Err(value(format!(
                        "Matrix({n_rows}, {n_cols}, ...) needs {expected} value(s), got more"
                    )));
                }
                raw.push(item?);
            }
            if raw.len() != expected {
                return Err(value(format!(
                    "Matrix({n_rows}, {n_cols}, ...) needs {expected} value(s), got {}",
                    raw.len()
                )));
            }
            let pending = prepare_all(&ctx, raw)?;
            let entries = {
                let arena = ctx.read()?;
                crate::expr::mount_all(&arena, &pending)?
            };
            return Ok(Self::from_matrix(
                ctx,
                SymMatrix::new(n_rows, n_cols, entries),
            ));
        }
        let ctx = first_expr_ctx(data).unwrap_or_else(crate::context::global_state);
        // Empty literal -> 0x0 matrix (eigenvals() then returns {}).
        if (data.is_instance_of::<PyList>() || data.is_instance_of::<PyTuple>())
            && data.len().unwrap_or(1) == 0
        {
            return Ok(Self::from_matrix(ctx, SymMatrix::new(0, 0, Vec::new())));
        }
        let nested = data
            .get_item(0)
            .ok()
            .map(|first| first.is_instance_of::<PyList>() || first.is_instance_of::<PyTuple>())
            .unwrap_or(false);
        if nested {
            let pending = prepare_rows(&ctx, data)?;
            let (r, c) = (pending.len(), pending[0].len());
            let entries = {
                let arena = ctx.read()?;
                mount_rows(&pending, &arena)?
                    .into_iter()
                    .flatten()
                    .collect()
            };
            return Ok(Self::from_matrix(ctx, SymMatrix::new(r, c, entries)));
        }
        // Flat sequence -> column vector.
        let pending = prepare_flat(&ctx, data)?;
        let entries = {
            let arena = ctx.read()?;
            crate::expr::mount_all(&arena, &pending)?
        };
        let rows = entries.len();
        Ok(Self::from_matrix(ctx, SymMatrix::new(rows, 1, entries)))
    }

    /// Builds a matrix from nested rows.
    #[staticmethod]
    fn from_rows(rows: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::new(rows, None, None)
    }

    #[getter]
    fn rows(&self) -> usize {
        self.m.rows
    }

    #[getter]
    fn cols(&self) -> usize {
        self.m.cols
    }

    #[getter]
    fn shape(&self) -> (usize, usize) {
        (self.m.rows, self.m.cols)
    }

    fn __len__(&self) -> usize {
        self.m.rows
    }

    fn __getitem__(&self, idx: (isize, isize)) -> PyResult<PyExpr> {
        let (mut row, mut col) = idx;
        let rows = self.m.rows as isize;
        let cols = self.m.cols as isize;
        if row < 0 {
            row += rows;
        }
        if col < 0 {
            col += cols;
        }
        if row < 0 || col < 0 || row >= rows || col >= cols {
            return Err(pyo3::exceptions::PyIndexError::new_err(
                "matrix index out of range",
            ));
        }
        Ok(PyExpr::new(
            Arc::clone(&self.ctx),
            self.m.get(row as usize, col as usize),
        ))
    }

    fn tolist(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let mut rows = Vec::with_capacity(self.m.rows);
        for r in 0..self.m.rows {
            let mut row = Vec::with_capacity(self.m.cols);
            for c in 0..self.m.cols {
                row.push(
                    Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), self.m.get(r, c)))?
                        .into_any()
                        .unbind(),
                );
            }
            rows.push(row);
        }
        Ok(pyo3::types::PyList::new(py, rows)?.into_any().unbind())
    }

    fn __repr__(&self) -> PyResult<String> {
        let arena = self.ctx.read()?;
        let mut out = String::from("Matrix([");
        for r in 0..self.m.rows {
            if r > 0 {
                out.push_str(", ");
            }
            out.push('[');
            for c in 0..self.m.cols {
                if c > 0 {
                    out.push_str(", ");
                }
                out.push_str(&zym_syntax::format_infix(&arena, self.m.get(r, c)));
            }
            out.push(']');
        }
        out.push_str("])");
        Ok(out)
    }

    fn _repr_latex_(&self) -> PyResult<String> {
        Ok(format!("${}$", self.to_latex()?))
    }

    /// Determinant (square matrices).
    fn det(&self, py: Python<'_>) -> PyResult<PyExpr> {
        if !self.m.is_square() {
            return Err(value("det() requires a square matrix"));
        }
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = Arc::clone(&self.m);
        let id = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            Ok(zym_linalg::sym_det(&arena, &m))
        })?;
        Ok(PyExpr::new(ctx, id))
    }

    /// Reduced row echelon form plus its pivot columns.
    fn rref(&self, py: Python<'_>) -> PyResult<(PyMatrix, Vec<usize>)> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = Arc::clone(&self.m);
        let (reduced, pivots) = py.detach(move || -> PyResult<(SymMatrix, Vec<usize>)> {
            let arena = worker.read()?;
            Ok(zym_linalg::sym_rref(&arena, &m))
        })?;
        Ok((PyMatrix::from_matrix(ctx, reduced), pivots))
    }

    /// Solves `self @ x = b`; raises when the system is not uniquely solvable.
    fn solve(&self, py: Python<'_>, b: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = Arc::clone(&self.m);
        let rhs_items: Vec<Bound<'_, PyAny>> = b.try_iter()?.collect::<PyResult<_>>()?;
        let rhs_pending = prepare_all(&self.ctx, rhs_items)?;
        let rhs = {
            let arena = self.ctx.read()?;
            crate::expr::mount_all(&arena, &rhs_pending)?
        };
        let sol = py.detach(move || -> PyResult<Option<Vec<ExprId>>> {
            let arena = worker.read()?;
            Ok(zym_linalg::sym_solve(&arena, &m, &rhs))
        })?;
        let sol = sol.ok_or_else(|| value("system has no unique solution"))?;
        Python::attach(|py| {
            let items: Vec<Py<PyAny>> = sol
                .into_iter()
                .map(|id| {
                    Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), id))
                        .map(|b| b.into_any().unbind())
                })
                .collect::<PyResult<_>>()?;
            Ok(pyo3::types::PyTuple::new(py, items)?.into_any().unbind())
        })
    }

    /// Matrix inverse.
    fn inv(&self, py: Python<'_>) -> PyResult<PyMatrix> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = Arc::clone(&self.m);
        let inv = py.detach(move || -> PyResult<Option<SymMatrix>> {
            let arena = worker.read()?;
            Ok(zym_linalg::sym_inv(&arena, &m))
        })?;
        let inv = inv.ok_or_else(|| value("matrix is singular"))?;
        Ok(PyMatrix::from_matrix(ctx, inv))
    }

    /// Characteristic polynomial in `var`.
    fn charpoly(&self, py: Python<'_>, var: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        let var_pending = prepare(&self.ctx, var)?;
        let var = {
            let arena = self.ctx.read()?;
            expr_symbol(&arena, var_pending.mount(&arena)?)?
        };
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = Arc::clone(&self.m);
        let id = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            let var_expr = arena.intern_sym(RegionKind::Base, var);
            Ok(zym_linalg::charpoly(&arena, &m, var_expr))
        })?;
        Ok(PyExpr::new(ctx, id))
    }

    /// LaTeX `\begin{pmatrix} ... \end{pmatrix}` form.
    fn to_latex(&self) -> PyResult<String> {
        let arena = self.ctx.read()?;
        let mut out = String::from("\\left[\\begin{matrix} ");
        for r in 0..self.m.rows {
            if r > 0 {
                out.push_str(" \\\\ ");
            }
            for c in 0..self.m.cols {
                if c > 0 {
                    out.push_str(" & ");
                }
                out.push_str(&zym_syntax::format_latex(&arena, self.m.get(r, c)));
            }
        }
        out.push_str(" \\end{matrix}\\right]");
        Ok(out)
    }

    // ------------------------------------------------------------------
    // SymPy-style operators, introspection and eigenvalues
    // ------------------------------------------------------------------

    /// Transpose (`M.T`).
    #[getter(T)]
    fn transpose(&self) -> PyResult<PyMatrix> {
        let mut entries = Vec::with_capacity(self.m.entries.len());
        for c in 0..self.m.cols {
            for r in 0..self.m.rows {
                entries.push(self.m.get(r, c));
            }
        }
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.cols, self.m.rows, entries),
        ))
    }

    /// Eigenvalues with algebraic multiplicities, as `{eigenvalue: multiplicity}`.
    ///
    /// The characteristic polynomial is factored exactly and every
    /// irreducible factor is solved in closed form; a factor whose roots are
    /// not representable raises `ValueError`.
    fn eigenvals(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        if !self.m.is_square() {
            return Err(value("eigenvals() requires a square matrix"));
        }
        let dict = pyo3::types::PyDict::new(py);
        if self.m.rows == 0 {
            return Ok(dict.into_any().unbind());
        }
        if self.m.rows == 1 {
            let key = Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), self.m.get(0, 0)))?;
            dict.set_item(key, 1usize)?;
            return Ok(dict.into_any().unbind());
        }
        let ctx = Arc::clone(&self.ctx);
        let m = Arc::clone(&self.m);
        let roots = py.detach(move || -> PyResult<Vec<(ExprId, usize)>> {
            let arena = ctx.read()?;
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
                    return Err(pyo3::exceptions::PyNotImplementedError::new_err(
                        "irreducible characteristic factor of degree >= 5; \
                         use charpoly() or to_sympy()",
                    ));
                }
                let mut roots = zym_rules::solve_expr(&arena, factor, lam_sym);
                if roots.is_empty() {
                    let zero = arena.int(RegionKind::Base, 0);
                    roots = match degree {
                        1 => {
                            let coeffs = poly_coeffs(&arena, factor, lam_sym, 1, zero);
                            let inv = arena.pow(
                                RegionKind::Base,
                                coeffs[1],
                                arena.int(RegionKind::Base, -1),
                            );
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
                            return Err(value(format!(
                                "eigenvals() could not solve the characteristic \
                                 factor {}",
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
            Ok(out)
        })?;
        let dict = pyo3::types::PyDict::new(py);
        for (id, mult) in roots {
            let key = Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), id))?;
            dict.set_item(key, mult)?;
        }
        Ok(dict.into_any().unbind())
    }

    /// Applies the full simplifier to every entry.
    fn simplify(&self, py: Python<'_>) -> PyResult<PyMatrix> {
        let ctx = Arc::clone(&self.ctx);
        let m = Arc::clone(&self.m);
        let entries = py.detach(move || -> PyResult<Vec<ExprId>> {
            let arena = ctx.read()?;
            Ok(m.entries
                .iter()
                .map(|&e| zym_rules::simplify(&arena, e))
                .collect())
        })?;
        Ok(PyMatrix::from_matrix(
            self.ctx.clone(),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// Substitutes variables in every entry (same argument forms as `Expr.subs`).
    #[pyo3(signature = (*args, **kwargs))]
    fn subs(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyMatrix> {
        let ctx = Arc::clone(&self.ctx);
        let m = Arc::clone(&self.m);
        let pending = prepare_subs_pairs(&ctx, args, kwargs)?;
        let pairs = {
            let arena = ctx.read()?;
            mount_subs_pairs(&arena, &ctx, &pending)?
        };
        let entries = py.detach(move || -> PyResult<Vec<ExprId>> {
            let arena = ctx.read()?;
            Ok(m.entries
                .iter()
                .map(|&e| zym_rules::subs(&arena, e, &pairs))
                .collect())
        })?;
        Ok(PyMatrix::from_matrix(
            self.ctx.clone(),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// Applies a Python callable to every entry (`M.applyfunc(lambda e: ...)`).
    fn applyfunc(&self, py: Python<'_>, f: &Bound<'_, PyAny>) -> PyResult<PyMatrix> {
        // Run the user callable and extract every result before taking the
        // arena lock, so a callback that touches this context cannot deadlock.
        let mut pending = Vec::with_capacity(self.m.entries.len());
        for r in 0..self.m.rows {
            for c in 0..self.m.cols {
                let arg = Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), self.m.get(r, c)))?;
                let out = f.call1((arg,))?;
                pending.push(prepare(&self.ctx, &out)?);
            }
        }
        let entries = {
            let arena = self.ctx.read()?;
            crate::expr::mount_all(&arena, &pending)?
        };
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// Element-wise `A + B`.
    fn __add__(&self, other: &PyMatrix) -> PyResult<PyMatrix> {
        self.ensure_same(other)?;
        let arena = self.ctx.read()?;
        let entries = self
            .m
            .entries
            .iter()
            .zip(other.m.entries.iter())
            .map(|(&a, &b)| arena.add(RegionKind::Base, &[a, b]))
            .collect();
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// Element-wise `A - B`.
    fn __sub__(&self, other: &PyMatrix) -> PyResult<PyMatrix> {
        self.ensure_same(other)?;
        let arena = self.ctx.read()?;
        let entries = self
            .m
            .entries
            .iter()
            .zip(other.m.entries.iter())
            .map(|(&a, &b)| arena.sub(RegionKind::Base, a, b))
            .collect();
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// `-A`.
    fn __neg__(&self) -> PyResult<PyMatrix> {
        let arena = self.ctx.read()?;
        Ok(self.map_entries(|e| arena.neg(RegionKind::Base, e)))
    }

    /// `A * B` (matrix product) or `A * scalar` (element-wise scaling).
    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyMatrix> {
        if let Ok(rhs) = other.cast::<PyMatrix>() {
            return self.mul_matrix(&rhs.get());
        }
        // Scalar scaling.
        let factor_pending = prepare(&self.ctx, other)?;
        let arena = self.ctx.read()?;
        let factor = factor_pending.mount(&arena)?;
        let entries = self
            .m
            .entries
            .iter()
            .map(|&e| arena.mul(RegionKind::Base, &[e, factor]))
            .collect();
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// `scalar * A` (element-wise scaling).
    fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyMatrix> {
        self.__mul__(other)
    }

    /// `A @ B` — always the matrix product.
    fn __matmul__(&self, other: &PyMatrix) -> PyResult<PyMatrix> {
        self.mul_matrix(other)
    }

    /// Structural equality over shape and entries.
    fn __eq__(&self, other: &PyMatrix) -> PyResult<bool> {
        if self.m.rows != other.m.rows || self.m.cols != other.m.cols {
            return Ok(false);
        }
        if !Arc::ptr_eq(&self.ctx, &other.ctx) {
            return Err(value(
                "cannot compare matrices from different zym.Context instances",
            ));
        }
        Ok(self.m.entries == other.m.entries)
    }

    /// Structural inequality.
    fn __ne__(&self, other: &PyMatrix) -> PyResult<bool> {
        Ok(!self.__eq__(other)?)
    }
}

/// A dense matrix of arbitrary-precision integers.
#[pyclass(name = "IntMatrix", module = "zym", frozen)]
pub struct PyIntMatrix {
    m: Arc<IntMatrix>,
}

impl PyIntMatrix {
    fn from_matrix(m: IntMatrix) -> Self {
        Self { m: Arc::new(m) }
    }
}

#[pymethods]
impl PyIntMatrix {
    #[new]
    fn new(data: &Bound<'_, PyAny>) -> PyResult<Self> {
        let mut rows: Vec<Vec<Integer>> = Vec::new();
        for row in data.try_iter()? {
            let row = row?;
            let mut entries = Vec::new();
            for item in row.try_iter()? {
                let item = item?;
                if !item.is_instance_of::<PyInt>() {
                    return Err(type_err("IntMatrix entries must be Python ints"));
                }
                entries.push(
                    item.str()?
                        .to_string()
                        .parse::<Integer>()
                        .map_err(|_| value("cannot interpret matrix entry as an integer"))?,
                );
            }
            if entries.is_empty() {
                return Err(value("matrix rows must not be empty"));
            }
            rows.push(entries);
        }
        if rows.is_empty() {
            return Err(value("matrix needs at least one row"));
        }
        let cols = rows[0].len();
        if rows.iter().any(|r| r.len() != cols) {
            return Err(value("all matrix rows must have the same length"));
        }
        let (r, c) = (rows.len(), cols);
        Ok(Self::from_matrix(IntMatrix::new(
            r,
            c,
            rows.into_iter().flatten().collect(),
        )))
    }

    #[getter]
    fn rows(&self) -> usize {
        self.m.rows
    }

    #[getter]
    fn cols(&self) -> usize {
        self.m.cols
    }

    #[getter]
    fn shape(&self) -> (usize, usize) {
        (self.m.rows, self.m.cols)
    }

    fn __len__(&self) -> usize {
        self.m.rows
    }

    fn __getitem__(&self, idx: (usize, usize)) -> PyResult<Option<Py<PyAny>>> {
        let (r, c) = idx;
        if r >= self.m.rows || c >= self.m.cols {
            return Err(pyo3::exceptions::PyIndexError::new_err(
                "matrix index out of range",
            ));
        }
        let v = &self.m.data[r * self.m.cols + c];
        Python::attach(|py| Ok(Some(integer_to_py(py, v)?)))
    }

    fn tolist(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let mut rows = Vec::with_capacity(self.m.rows);
        for r in 0..self.m.rows {
            let mut row = Vec::with_capacity(self.m.cols);
            for c in 0..self.m.cols {
                row.push(integer_to_py(py, &self.m.data[r * self.m.cols + c])?);
            }
            rows.push(row);
        }
        Ok(pyo3::types::PyList::new(py, rows)?.into_any().unbind())
    }

    fn __repr__(&self) -> String {
        let mut out = String::from("IntMatrix([");
        for r in 0..self.m.rows {
            if r > 0 {
                out.push_str(", ");
            }
            out.push('[');
            for c in 0..self.m.cols {
                if c > 0 {
                    out.push_str(", ");
                }
                out.push_str(&self.m.data[r * self.m.cols + c].to_string());
            }
            out.push(']');
        }
        out.push_str("])");
        out
    }

    /// Determinant (`None` for non-square matrices).
    fn det(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let m = Arc::clone(&self.m);
        let det = py.detach(move || m.det());
        match det {
            Some(d) => integer_to_py(py, &d),
            None => Ok(py.None()),
        }
    }

    /// Hermite normal form plus the unimodular transform `U`.
    fn hnf(&self, py: Python<'_>) -> PyResult<(PyIntMatrix, PyIntMatrix)> {
        let m = Arc::clone(&self.m);
        let (h, u) = py.detach(move || zym_linalg::hnf(&m));
        Ok((PyIntMatrix::from_matrix(h), PyIntMatrix::from_matrix(u)))
    }

    /// Smith normal form plus the transforms `(S, U, V)` with `S = U * A * V`.
    fn snf(&self, py: Python<'_>) -> PyResult<(PyIntMatrix, PyIntMatrix, PyIntMatrix)> {
        let m = Arc::clone(&self.m);
        let (s, u, v) = py.detach(move || zym_linalg::snf(&m));
        Ok((
            PyIntMatrix::from_matrix(s),
            PyIntMatrix::from_matrix(u),
            PyIntMatrix::from_matrix(v),
        ))
    }

    /// LLL reduction (`delta = 3/4`) of the row basis.
    fn lll(&self, py: Python<'_>) -> PyResult<(PyIntMatrix, PyIntMatrix)> {
        let m = Arc::clone(&self.m);
        let res = py.detach(move || zym_linalg::lll(&m).map_err(from_int_forms))?;
        Ok((
            PyIntMatrix::from_matrix(res.basis),
            PyIntMatrix::from_matrix(res.transform),
        ))
    }
}
