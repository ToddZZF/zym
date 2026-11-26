//! `zym.Matrix` (symbolic) and `zym.IntMatrix` (exact integer forms).

use std::sync::Arc;

use malachite_nz::integer::Integer;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyInt};
use zym_core::{Arena, ExprId, RegionKind};
use zym_linalg::{IntMatrix, SymMatrix};

use crate::context::CtxState;
use crate::error::{from_int_forms, type_err, value};
use crate::expr::{coerce, expr_symbol, PyExpr};

/// Reads a list of rows (`Matrix([[a, b], [c, d]])`).
fn read_rows(
    arena: &Arena,
    ctx: &Arc<CtxState>,
    data: &Bound<'_, PyAny>,
) -> PyResult<Vec<Vec<ExprId>>> {
    let mut rows = Vec::new();
    for row in data.try_iter()? {
        let row = row?;
        let mut entries = Vec::new();
        for item in row.try_iter()? {
            entries.push(coerce(arena, ctx, &item?)?);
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
    Ok(rows)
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

#[pymethods]
impl PyMatrix {
    #[new]
    fn new(data: &Bound<'_, PyAny>) -> PyResult<Self> {
        let ctx = crate::context::global_state();
        let rows = {
            let arena = ctx.read()?;
            read_rows(&arena, &ctx, data)?
        };
        let (r, c) = (rows.len(), rows[0].len());
        let entries: Vec<ExprId> = rows.into_iter().flatten().collect();
        Ok(Self::from_matrix(ctx, SymMatrix::new(r, c, entries)))
    }

    /// Builds a matrix from expressions that may live in another context.
    #[staticmethod]
    fn from_rows(rows: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::new(rows)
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

    fn __getitem__(&self, idx: (usize, usize)) -> PyResult<PyExpr> {
        let (r, c) = idx;
        if r >= self.m.rows || c >= self.m.cols {
            return Err(pyo3::exceptions::PyIndexError::new_err(
                "matrix index out of range",
            ));
        }
        Ok(PyExpr::new(Arc::clone(&self.ctx), self.m.get(r, c)))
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
        let rhs = {
            let arena = self.ctx.read()?;
            let mut items = Vec::new();
            for item in b.try_iter()? {
                items.push(coerce(&arena, &self.ctx, &item?)?);
            }
            items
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
        let var = {
            let arena = self.ctx.read()?;
            expr_symbol(&arena, {
                let tmp = crate::expr::coerce(&arena, &self.ctx, var)?;
                tmp
            })?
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
