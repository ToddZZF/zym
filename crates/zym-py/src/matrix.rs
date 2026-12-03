//! `zym.Matrix` (symbolic) and `zym.IntMatrix` (exact integer forms).

use std::sync::Arc;

use malachite_nz::integer::Integer;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyInt, PyList, PySlice, PySliceMethods, PyTuple};
use zym_core::{Arena, ExprId, FunKind, Op, RegionKind, SymbolId};
use zym_linalg::{IntMatrix, SymMatrix};

use crate::context::CtxState;
use crate::error::{from_int_forms, type_err, value};
use crate::expr::{
    expr_symbol, is_sympy_object, mount_subs_pairs, prepare, prepare_all, prepare_subs_pairs,
    xreplace_dag, Coerced, PyExpr,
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
#[pyclass(name = "Matrix", module = "zym")]
pub struct PyMatrix {
    ctx: Arc<CtxState>,
    m: SymMatrix,
}

impl PyMatrix {
    fn from_matrix(ctx: Arc<CtxState>, m: SymMatrix) -> Self {
        Self { ctx, m }
    }

    /// Right-hand side entries (matrix or flat sequence) for a square system.
    fn rhs_entries(&self, obj: &Bound<'_, PyAny>) -> PyResult<Vec<ExprId>> {
        if let Ok(matrix) = obj.cast::<PyMatrix>() {
            let src = matrix.borrow();
            if !Arc::ptr_eq(&src.ctx, &self.ctx) {
                return Err(value(
                    "cannot combine matrices from different zym.Context instances",
                ));
            }
            if src.m.rows != self.m.rows || src.m.cols != 1 {
                return Err(value(format!(
                    "right-hand side must be a {}x1 matrix, got {}x{}",
                    self.m.rows, src.m.rows, src.m.cols
                )));
            }
            return Ok(src.m.entries.clone());
        }
        let items: Vec<Bound<'_, PyAny>> = obj.try_iter()?.collect::<PyResult<_>>()?;
        if items.len() != self.m.rows {
            return Err(value(format!(
                "right-hand side needs {} entries, got {}",
                self.m.rows,
                items.len()
            )));
        }
        let pending = prepare_all(&self.ctx, items)?;
        let arena = self.ctx.read()?;
        crate::expr::mount_all(&arena, &pending)
    }

    /// Right-hand side as a matrix, accepting any number of columns.
    ///
    /// `LUsolve` keeps the single-column contract, while
    /// `gauss_jordan_solve` (like SymPy) solves `A X = B` for a matrix `B`.
    fn rhs_matrix(&self, obj: &Bound<'_, PyAny>) -> PyResult<SymMatrix> {
        if let Ok(matrix) = obj.cast::<PyMatrix>() {
            let src = matrix.borrow();
            if !Arc::ptr_eq(&src.ctx, &self.ctx) {
                return Err(value(
                    "cannot combine matrices from different zym.Context instances",
                ));
            }
            if src.m.rows != self.m.rows {
                return Err(value(format!(
                    "right-hand side must have {} rows, got {}",
                    self.m.rows, src.m.rows
                )));
            }
            return Ok(src.m.clone());
        }
        if let Some(matrix) = self.foreign_matrix(obj.py(), obj)? {
            if matrix.m.rows != self.m.rows {
                return Err(value(format!(
                    "right-hand side must have {} rows, got {}",
                    self.m.rows, matrix.m.rows
                )));
            }
            return Ok(matrix.m);
        }
        let entries = self.rhs_entries(obj)?;
        Ok(SymMatrix::new(self.m.rows, 1, entries))
    }

    /// Coerces an add/sub operand into a same-shape matrix of this context.
    fn matrix_operand(
        &self,
        py: Python<'_>,
        other: &Bound<'_, PyAny>,
    ) -> PyResult<Option<SymMatrix>> {
        let rhs = if let Ok(matrix) = other.cast::<PyMatrix>() {
            let src = matrix.borrow();
            if !Arc::ptr_eq(&src.ctx, &self.ctx) {
                return Err(value(
                    "cannot combine matrices from different zym.Context instances",
                ));
            }
            src.m.clone()
        } else if let Some(matrix) = self.foreign_matrix(py, other)? {
            matrix.m
        } else {
            return Ok(None);
        };
        if rhs.rows != self.m.rows || rhs.cols != self.m.cols {
            return Err(value(format!(
                "matrix shapes differ: {}x{} and {}x{}",
                self.m.rows, self.m.cols, rhs.rows, rhs.cols
            )));
        }
        Ok(Some(rhs))
    }

    /// Converts a foreign SymPy matrix into this context, if it is one.
    fn foreign_matrix(&self, py: Python<'_>, obj: &Bound<'_, PyAny>) -> PyResult<Option<PyMatrix>> {
        if !is_sympy_object(obj)? {
            return Ok(None);
        }
        let bridge = py.import("zym.sympy_bridge")?;
        let converted = bridge.getattr("from_sympy")?.call1((obj.clone(),))?;
        match converted.cast::<PyMatrix>() {
            Ok(matrix) => {
                let src = matrix.borrow();
                Ok(Some(PyMatrix::from_matrix(
                    Arc::clone(&self.ctx),
                    src.m.clone(),
                )))
            }
            Err(_) => Ok(None),
        }
    }
}

/// A single matrix axis selector: one index or a slice range.
enum Axis {
    Index(usize),
    Range(Vec<usize>),
}

impl Axis {
    fn indices(&self, _len: usize) -> Vec<usize> {
        match self {
            Axis::Index(index) => vec![*index],
            Axis::Range(range) => range.clone(),
        }
    }
}

fn normalize_axis(index: isize, len: usize) -> PyResult<usize> {
    let len = len as isize;
    let index = if index < 0 { index + len } else { index };
    if index < 0 || index >= len {
        return Err(pyo3::exceptions::PyIndexError::new_err(
            "matrix index out of range",
        ));
    }
    Ok(index as usize)
}

fn parse_axis(obj: &Bound<'_, PyAny>, len: usize) -> PyResult<Axis> {
    if let Ok(slice) = obj.cast::<PySlice>() {
        let indices = slice.indices(len as isize)?;
        let mut out = Vec::with_capacity(indices.slicelength);
        let mut current = indices.start;
        for _ in 0..indices.slicelength {
            out.push(current as usize);
            current += indices.step;
        }
        return Ok(Axis::Range(out));
    }
    let index: isize = obj
        .extract()
        .map_err(|_| type_err("matrix indices must be integers or slices"))?;
    Ok(Axis::Index(normalize_axis(index, len)?))
}

fn parse_axes(idx: &Bound<'_, PyAny>, rows: usize, cols: usize) -> PyResult<(Axis, Axis)> {
    let tuple = idx
        .cast::<PyTuple>()
        .map_err(|_| type_err("matrix index must be an integer or a (row, col) tuple"))?;
    if tuple.len() != 2 {
        return Err(pyo3::exceptions::PyIndexError::new_err(
            "matrix index must be (row, col)",
        ));
    }
    Ok((
        parse_axis(&tuple.get_item(0)?, rows)?,
        parse_axis(&tuple.get_item(1)?, cols)?,
    ))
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
        // A foreign 2-D container (notably `sympy.Matrix`) exposes `rows`,
        // `cols` and `tolist()`. Preserve its exact shape instead of
        // flattening it into a column vector.
        if !data.is_instance_of::<PyList>() && !data.is_instance_of::<PyTuple>() {
            if let (Ok(rows_attr), Ok(cols_attr), Ok(tolist)) = (
                data.getattr("rows"),
                data.getattr("cols"),
                data.getattr("tolist"),
            ) {
                let n_rows: usize = rows_attr
                    .extract()
                    .map_err(|_| type_err("matrix `.rows` must be an integer"))?;
                let n_cols: usize = cols_attr
                    .extract()
                    .map_err(|_| type_err("matrix `.cols` must be an integer"))?;
                let nested = tolist.call0()?;
                let pending = prepare_rows(&ctx, &nested)?;
                if pending.len() != n_rows || pending.iter().any(|row| row.len() != n_cols) {
                    return Err(value(
                        "foreign matrix tolist() shape does not match rows/cols",
                    ));
                }
                let entries = {
                    let arena = ctx.read()?;
                    mount_rows(&pending, &arena)?
                        .into_iter()
                        .flatten()
                        .collect()
                };
                return Ok(Self::from_matrix(
                    ctx,
                    SymMatrix::new(n_rows, n_cols, entries),
                ));
            }
        }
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

    /// Union of the entries' free symbols, matching ``sympy.Matrix``.
    #[getter]
    fn free_symbols(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let arena = self.ctx.read()?;
        let mut symbols: Vec<SymbolId> = Vec::new();
        for &entry in &self.m.entries {
            for symbol in zym_rules::free_symbols(&arena, entry) {
                if !symbols.contains(&symbol) {
                    symbols.push(symbol);
                }
            }
        }
        let ids: Vec<ExprId> = symbols
            .iter()
            .map(|&symbol| arena.intern_sym(RegionKind::Base, symbol))
            .collect();
        drop(arena);
        let set = pyo3::types::PySet::empty(py)?;
        for id in ids {
            set.add(Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), id))?.into_any())?;
        }
        Ok(set.into_any().unbind())
    }

    fn __len__(&self) -> usize {
        self.m.rows
    }

    /// The documented SymPy conversion protocol: ``sympy.Matrix(zym_matrix)``
    /// and ``sympy.sympify(zym_matrix)`` both land here.
    fn _sympy_(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let bridge = py.import("zym.sympy_bridge")?;
        let clone = PyMatrix::from_matrix(Arc::clone(&self.ctx), self.m.clone());
        Ok(bridge
            .getattr("to_sympy")?
            .call1((Bound::new(py, clone)?,))?
            .unbind())
    }

    /// Pickle support for multiprocessing payloads.
    ///
    /// The payload is `(lossless row text, [(symbol, assumption_bits)])` so a
    /// worker restores both the exact entries and the symbol assumptions.
    fn __reduce__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let (rows, assumptions) = {
            let arena = self.ctx.read()?;
            let mut rows: Vec<Vec<String>> = Vec::with_capacity(self.m.rows);
            let mut assumptions: Vec<(String, u32)> = Vec::new();
            for r in 0..self.m.rows {
                let mut row = Vec::with_capacity(self.m.cols);
                for c in 0..self.m.cols {
                    let id = self.m.get(r, c);
                    row.push(zym_syntax::format_infix_with_config(
                        &arena,
                        id,
                        &zym_syntax::FormatConfig::default(),
                    ));
                    for (name, bits) in crate::expr::free_symbol_assumptions(&arena, id) {
                        match assumptions.iter_mut().find(|(n, _)| *n == name) {
                            Some(slot) => slot.1 |= bits,
                            None => assumptions.push((name, bits)),
                        }
                    }
                }
                rows.push(row);
            }
            (rows, assumptions)
        };
        let rebuild = py.import("zym")?.getattr("_rebuild_matrix")?;
        let list = pyo3::types::PyList::empty(py);
        for (name, bits) in assumptions {
            list.append((name, bits))?;
        }
        let pyrows = pyo3::types::PyList::empty(py);
        for row in rows {
            pyrows.append(pyo3::types::PyList::new(py, row)?)?;
        }
        let args = PyTuple::new(py, [pyrows.into_any(), list.into_any()])?;
        Ok(PyTuple::new(py, [rebuild, args.into_any()])?
            .into_any()
            .unbind())
    }

    /// `M[r, c]`, `M[flat]`, `M[r, :]`, `M[:, c]`, `M[a:b, c:d]`.
    fn __getitem__(&self, py: Python<'_>, idx: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        if let Ok(flat) = idx.extract::<isize>() {
            if self.m.cols == 0 {
                return Err(pyo3::exceptions::PyIndexError::new_err(
                    "matrix index out of range",
                ));
            }
            // A flat index addresses the row-major buffer.
            let total = self
                .m
                .rows
                .checked_mul(self.m.cols)
                .ok_or_else(|| value("matrix dimensions overflow usize"))?;
            let flat = normalize_axis(flat, total)?;
            let (r, c) = (flat / self.m.cols, flat % self.m.cols);
            return Ok(
                Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), self.m.get(r, c)))?
                    .into_any()
                    .unbind(),
            );
        }
        let (row_axis, col_axis) = parse_axes(idx, self.m.rows, self.m.cols)?;
        match (row_axis, col_axis) {
            (Axis::Index(r), Axis::Index(c)) => Ok(Bound::new(
                py,
                PyExpr::new(Arc::clone(&self.ctx), self.m.get(r, c)),
            )?
            .into_any()
            .unbind()),
            (row_axis, col_axis) => {
                let selected_rows = row_axis.indices(self.m.rows);
                let selected_cols = col_axis.indices(self.m.cols);
                let mut entries = Vec::with_capacity(selected_rows.len() * selected_cols.len());
                for &r in &selected_rows {
                    for &c in &selected_cols {
                        entries.push(self.m.get(r, c));
                    }
                }
                let sub = SymMatrix::new(selected_rows.len(), selected_cols.len(), entries);
                Ok(
                    Bound::new(py, PyMatrix::from_matrix(Arc::clone(&self.ctx), sub))?
                        .into_any()
                        .unbind(),
                )
            }
        }
    }

    /// `M[r, c] = value`, `M[flat] = value`, and block slice assignment.
    ///
    /// The slice shape must match the assigned matrix exactly, and both must
    /// belong to the same `zym.Context`.
    fn __setitem__(&mut self, idx: &Bound<'_, PyAny>, assigned: &Bound<'_, PyAny>) -> PyResult<()> {
        if let Ok(flat) = idx.extract::<isize>() {
            if self.m.cols == 0 {
                return Err(pyo3::exceptions::PyIndexError::new_err(
                    "matrix index out of range",
                ));
            }
            let total = self
                .m
                .rows
                .checked_mul(self.m.cols)
                .ok_or_else(|| value("matrix dimensions overflow usize"))?;
            let flat = normalize_axis(flat, total)?;
            let (r, c) = (flat / self.m.cols, flat % self.m.cols);
            let pending = prepare(&self.ctx, assigned)?;
            let arena = self.ctx.read()?;
            let id = pending.mount(&arena)?;
            self.m.set(r, c, id);
            return Ok(());
        }
        let (row_axis, col_axis) = parse_axes(idx, self.m.rows, self.m.cols)?;
        if let (Axis::Index(r), Axis::Index(c)) = (&row_axis, &col_axis) {
            let pending = prepare(&self.ctx, assigned)?;
            let arena = self.ctx.read()?;
            let id = pending.mount(&arena)?;
            self.m.set(*r, *c, id);
            return Ok(());
        }
        let selected_rows = row_axis.indices(self.m.rows);
        let selected_cols = col_axis.indices(self.m.cols);
        let src = assigned
            .cast::<PyMatrix>()
            .map_err(|_| type_err("matrix slice assignment needs a zym.Matrix value"))?
            .borrow();
        if !Arc::ptr_eq(&src.ctx, &self.ctx) {
            return Err(value("cannot assign a matrix from a different zym.Context"));
        }
        if src.m.rows != selected_rows.len() || src.m.cols != selected_cols.len() {
            return Err(value(format!(
                "cannot assign a {}x{} matrix to a {}x{} slice",
                src.m.rows,
                src.m.cols,
                selected_rows.len(),
                selected_cols.len()
            )));
        }
        for (i, &r) in selected_rows.iter().enumerate() {
            for (j, &c) in selected_cols.iter().enumerate() {
                self.m.set(r, c, src.m.get(i, j));
            }
        }
        Ok(())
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
    ///
    /// ``method`` is accepted for SymPy call compatibility; Zym always computes
    /// the exact determinant, so the algorithm hint does not change the result.
    #[pyo3(signature = (method=None))]
    fn det(&self, py: Python<'_>, method: Option<String>) -> PyResult<PyExpr> {
        let _ = method;
        if !self.m.is_square() {
            return Err(value("det() requires a square matrix"));
        }
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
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
        let m = self.m.clone();
        let (reduced, pivots) = py.detach(move || -> PyResult<(SymMatrix, Vec<usize>)> {
            let arena = worker.read()?;
            Ok(zym_linalg::sym_rref(&arena, &m))
        })?;
        Ok((PyMatrix::from_matrix(ctx, reduced), pivots))
    }

    /// Strict `A x = b` solve.
    ///
    /// The coefficient matrix must be square and full rank; otherwise
    /// `NonInvertibleMatrixError` (a `ValueError`) is raised. For a consistent
    /// rank-deficient system use :meth:`gauss_jordan_solve` to retain the
    /// affine solution family.
    fn solve(&self, py: Python<'_>, b: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
        let rhs = self.rhs_entries(b)?;
        let sol = py.detach(move || -> PyResult<Option<Vec<ExprId>>> {
            let arena = worker.read()?;
            Ok(zym_linalg::sym_solve(&arena, &m, &rhs))
        })?;
        let sol = sol.ok_or_else(|| {
            crate::NonInvertibleMatrixError::new_err(
                "matrix is singular or not full rank; use gauss_jordan_solve() \
                 for consistent underdetermined systems",
            )
        })?;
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

    /// `LUsolve(rhs)`: strict solve returning a column matrix.
    #[pyo3(name = "LUsolve")]
    fn lu_solve(&self, py: Python<'_>, b: &Bound<'_, PyAny>) -> PyResult<PyMatrix> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
        let rhs = self.rhs_matrix(b)?;
        let sol = py.detach(move || -> PyResult<Option<SymMatrix>> {
            let arena = worker.read()?;
            if rhs.cols <= 1 {
                let Some(values) = zym_linalg::sym_solve(&arena, &m, &rhs.entries) else {
                    return Ok(None);
                };
                return Ok(Some(SymMatrix::new(values.len(), 1, values)));
            }
            let mut out = vec![ExprId::ZERO; m.cols * rhs.cols];
            for column in 0..rhs.cols {
                let entries: Vec<ExprId> = (0..rhs.rows).map(|row| rhs.get(row, column)).collect();
                let Some(values) = zym_linalg::sym_solve(&arena, &m, &entries) else {
                    return Ok(None);
                };
                for (row, value) in values.into_iter().enumerate() {
                    out[row * rhs.cols + column] = value;
                }
            }
            Ok(Some(SymMatrix::new(m.cols, rhs.cols, out)))
        })?;
        let sol = sol.ok_or_else(|| {
            crate::NonInvertibleMatrixError::new_err("matrix is singular or not full rank")
        })?;
        Ok(PyMatrix::from_matrix(ctx, sol))
    }

    /// Pivot-guarded solve `A x = b`.
    ///
    /// Returns ``None`` when the generic system is singular/unconsistent, or
    /// ``(solution, non_degeneracy)`` where ``non_degeneracy`` is the list of
    /// pivot/denominator expressions assumed nonzero.
    fn solve_guarded(&self, py: Python<'_>, b: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
        let rhs = self.rhs_entries(b)?;
        let result = py.detach(
            move || -> PyResult<Option<zym_linalg::GuardedSolveResult>> {
                let arena = worker.read()?;
                m.solve_guarded(&arena, &rhs)
                    .map_err(|e| value(format!("solve_guarded failed: {e:?}")))
            },
        )?;
        {
            let Some(guarded) = result else {
                return Ok(py.None());
            };
            let solution = PyMatrix::from_matrix(
                Arc::clone(&self.ctx),
                SymMatrix::new(guarded.solution.len(), 1, guarded.solution),
            );
            let solution: Py<PyAny> = Bound::new(py, solution)?.into_any().unbind();
            let guards: Vec<Py<PyAny>> = guarded
                .non_degeneracy
                .into_iter()
                .map(|id| {
                    Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), id))
                        .map(|b| b.into_any().unbind())
                })
                .collect::<PyResult<_>>()?;
            let guards = pyo3::types::PyList::new(py, guards)?;
            Ok(PyTuple::new(py, [solution, guards.into_any().unbind()])?
                .into_any()
                .unbind())
        }
    }

    /// Bounded singular-branch enumeration for `A x = b`.
    ///
    /// Each branch is a dict with keys ``equal_zero``, ``nonzero``,
    /// ``outcome`` (``"unique"``/``"underdetermined"``/``"inconsistent"``),
    /// ``solution``, ``rref`` and ``rank``.
    #[pyo3(signature = (b, max_depth=2, max_branches=8, max_pivot_terms=64))]
    fn solve_branched<'py>(
        &self,
        py: Python<'py>,
        b: &Bound<'_, PyAny>,
        max_depth: usize,
        max_branches: usize,
        max_pivot_terms: usize,
    ) -> PyResult<Py<PyAny>> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
        let rhs = self.rhs_entries(b)?;
        let cfg = zym_linalg::BranchConfig {
            max_depth,
            max_branches,
            max_pivot_terms,
        };
        let branches = py.detach(move || -> PyResult<Vec<zym_linalg::SolveBranch>> {
            let arena = worker.read()?;
            m.solve_branched(&arena, &rhs, cfg)
                .map_err(|e| value(format!("solve_branched failed: {e:?}")))
        })?;
        {
            let out = pyo3::types::PyList::empty(py);
            for branch in branches {
                let dict = pyo3::types::PyDict::new(py);
                let exprs = |ids: Vec<ExprId>| -> PyResult<Bound<'py, pyo3::types::PyList>> {
                    let items: Vec<Py<PyAny>> = ids
                        .into_iter()
                        .map(|id| {
                            Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), id))
                                .map(|b| b.into_any().unbind())
                        })
                        .collect::<PyResult<_>>()?;
                    pyo3::types::PyList::new(py, items)
                };
                dict.set_item("equal_zero", exprs(branch.equal_zero)?)?;
                dict.set_item("nonzero", exprs(branch.nonzero)?)?;
                match branch.outcome {
                    zym_linalg::BranchOutcome::Unique(values) => {
                        dict.set_item("outcome", "unique")?;
                        dict.set_item("solution", exprs(values)?)?;
                        dict.set_item("rref", py.None())?;
                        dict.set_item("rank", py.None())?;
                    }
                    zym_linalg::BranchOutcome::Underdetermined { rref, rank } => {
                        dict.set_item("outcome", "underdetermined")?;
                        dict.set_item("solution", py.None())?;
                        let reduced = PyMatrix::from_matrix(Arc::clone(&self.ctx), rref);
                        dict.set_item("rref", Bound::new(py, reduced)?)?;
                        dict.set_item("rank", rank)?;
                    }
                    zym_linalg::BranchOutcome::Inconsistent => {
                        dict.set_item("outcome", "inconsistent")?;
                        dict.set_item("solution", py.None())?;
                        dict.set_item("rref", py.None())?;
                        dict.set_item("rank", py.None())?;
                    }
                }
                out.append(dict)?;
            }
            Ok(out.into_any().unbind())
        }
    }

    /// General solution of `A x = b` with free parameters.
    ///
    /// Returns `(solution, params)`; with ``freevar=True`` it also returns the
    /// free column indices, matching SymPy's `gauss_jordan_solve`.
    #[pyo3(signature = (b, freevar=false))]
    fn gauss_jordan_solve(
        &self,
        py: Python<'_>,
        b: &Bound<'_, PyAny>,
        freevar: bool,
    ) -> PyResult<Py<PyAny>> {
        let ctx = Arc::clone(&self.ctx);
        let m = self.m.clone();
        let rhs = self.rhs_matrix(b)?;
        let solved = py.detach(move || -> PyResult<zym_linalg::GaussJordanSolution> {
            let arena = ctx.read()?;
            zym_linalg::sym_gauss_jordan_solve_matrix(&arena, &m, &rhs)
                .map_err(|_| value("System has no solution"))
        })?;
        Python::attach(|py| {
            let solution = PyMatrix::from_matrix(
                Arc::clone(&self.ctx),
                SymMatrix::new(
                    solved.solution.rows,
                    solved.solution.cols,
                    solved.solution.entries,
                ),
            );
            let params = PyMatrix::from_matrix(
                Arc::clone(&self.ctx),
                SymMatrix::new(
                    solved.params.rows,
                    solved.params.cols,
                    solved.params.entries,
                ),
            );
            let solution: Py<PyAny> = Bound::new(py, solution)?.into_any().unbind();
            let params: Py<PyAny> = Bound::new(py, params)?.into_any().unbind();
            let mut items: Vec<Py<PyAny>> = vec![solution, params];
            if freevar {
                let free = pyo3::types::PyList::new(py, solved.free_columns.clone())?;
                items.push(free.into_any().unbind());
            }
            Ok(pyo3::types::PyTuple::new(py, items)?.into_any().unbind())
        })
    }

    /// `rank()` of the matrix (exact pivot count).
    fn rank(&self, py: Python<'_>) -> PyResult<usize> {
        let ctx = Arc::clone(&self.ctx);
        let m = self.m.clone();
        let (_, pivots) = py.detach(move || -> PyResult<(SymMatrix, Vec<usize>)> {
            let arena = ctx.read()?;
            Ok(zym_linalg::sym_rref(&arena, &m))
        })?;
        Ok(pivots.len())
    }

    /// Row `i` as a `1 x cols` matrix.
    fn row(&self, i: isize) -> PyResult<PyMatrix> {
        let row = normalize_axis(i, self.m.rows)?;
        let entries = (0..self.m.cols).map(|c| self.m.get(row, c)).collect();
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(1, self.m.cols, entries),
        ))
    }

    /// Column `j` as a `rows x 1` matrix.
    fn col(&self, j: isize) -> PyResult<PyMatrix> {
        let col = normalize_axis(j, self.m.cols)?;
        let entries = (0..self.m.rows).map(|r| self.m.get(r, col)).collect();
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, 1, entries),
        ))
    }

    /// Horizontal concatenation `[self | other]`.
    fn row_join(&self, other: &PyMatrix) -> PyResult<PyMatrix> {
        if !Arc::ptr_eq(&self.ctx, &other.ctx) {
            return Err(value(
                "cannot combine matrices from different zym.Context instances",
            ));
        }
        if self.m.rows != other.m.rows {
            return Err(value(format!(
                "row_join() needs equal row counts, got {} and {}",
                self.m.rows, other.m.rows
            )));
        }
        let cols = self.m.cols + other.m.cols;
        let mut entries = Vec::with_capacity(self.m.rows * cols);
        for r in 0..self.m.rows {
            for c in 0..self.m.cols {
                entries.push(self.m.get(r, c));
            }
            for c in 0..other.m.cols {
                entries.push(other.m.get(r, c));
            }
        }
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, cols, entries),
        ))
    }

    /// Vertical concatenation `[self; other]`.
    fn col_join(&self, other: &PyMatrix) -> PyResult<PyMatrix> {
        if !Arc::ptr_eq(&self.ctx, &other.ctx) {
            return Err(value(
                "cannot combine matrices from different zym.Context instances",
            ));
        }
        if self.m.cols != other.m.cols {
            return Err(value(format!(
                "col_join() needs equal column counts, got {} and {}",
                self.m.cols, other.m.cols
            )));
        }
        let rows = self.m.rows + other.m.rows;
        let mut entries = self.m.entries.clone();
        entries.extend_from_slice(&other.m.entries);
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(rows, self.m.cols, entries),
        ))
    }

    /// Explicit copy (mutation never aliases the source).
    fn copy(&self) -> PyMatrix {
        PyMatrix::from_matrix(Arc::clone(&self.ctx), self.m.clone())
    }

    /// `True` when every entry is the canonical zero.
    #[getter]
    fn is_zero_matrix(&self) -> bool {
        self.m.entries.iter().all(|&e| e == ExprId::ZERO)
    }

    /// Method alias for the `.T` property (SymPy spelling).
    fn transpose(&self) -> PyResult<PyMatrix> {
        self.transpose_prop()
    }

    /// Elementwise complex conjugate.
    fn conjugate(&self, py: Python<'_>) -> PyResult<PyMatrix> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
        let entries = py.detach(move || -> PyResult<Vec<ExprId>> {
            let arena = worker.read()?;
            Ok(m.entries
                .iter()
                .map(|&e| zym_rules::conjugate_expr(&arena, RegionKind::Base, e))
                .collect())
        })?;
        Ok(PyMatrix::from_matrix(
            ctx,
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// Conjugate transpose (`M.H`).
    #[getter(H)]
    fn conjugate_transpose(&self, py: Python<'_>) -> PyResult<PyMatrix> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
        let entries = py.detach(move || -> PyResult<Vec<ExprId>> {
            let arena = worker.read()?;
            let mut entries = Vec::with_capacity(m.entries.len());
            for c in 0..m.cols {
                for r in 0..m.rows {
                    entries.push(zym_rules::conjugate_expr(
                        &arena,
                        RegionKind::Base,
                        m.get(r, c),
                    ));
                }
            }
            Ok(entries)
        })?;
        Ok(PyMatrix::from_matrix(
            ctx,
            SymMatrix::new(self.m.cols, self.m.rows, entries),
        ))
    }

    /// Frobenius norm (`sqrt(sum |a_ij|^2)`), matching `sympy.Matrix.norm()`.
    fn norm(&self, py: Python<'_>) -> PyResult<PyExpr> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
        let id = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            let mut terms = Vec::with_capacity(m.entries.len());
            for &entry in &m.entries {
                let magnitude = arena.fun(RegionKind::Base, zym_core::FunKind::Abs, &[entry]);
                terms.push(arena.pow(RegionKind::Base, magnitude, arena.int(RegionKind::Base, 2)));
            }
            let sum = arena.add(RegionKind::Base, &terms);
            Ok(arena.fun(RegionKind::Base, zym_core::FunKind::Sqrt, &[sum]))
        })?;
        Ok(PyExpr::new(ctx, id))
    }

    /// Nullspace basis, one column vector per basis element.
    fn nullspace(&self, py: Python<'_>) -> PyResult<Vec<PyMatrix>> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
        let vectors = py.detach(move || -> PyResult<Vec<Vec<ExprId>>> {
            let arena = worker.read()?;
            Ok(zym_linalg::nullspace(&arena, &m))
        })?;
        Ok(vectors
            .into_iter()
            .map(|entries| {
                PyMatrix::from_matrix(Arc::clone(&ctx), SymMatrix::new(entries.len(), 1, entries))
            })
            .collect())
    }

    /// Matrix inverse.
    fn inv(&self, py: Python<'_>) -> PyResult<PyMatrix> {
        let ctx = Arc::clone(&self.ctx);
        let worker = Arc::clone(&ctx);
        let m = self.m.clone();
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
        let m = self.m.clone();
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
    fn transpose_prop(&self) -> PyResult<PyMatrix> {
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
        let m = self.m.clone();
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

    /// Arbitrary-precision evaluation of every entry.
    #[pyo3(signature = (n=15, chop=false))]
    fn evalf(&self, n: u32, chop: bool) -> PyResult<PyMatrix> {
        self.evalf_mp(n, chop)
    }

    /// Pure-Rust `evalf_mp` applied to every entry.
    #[pyo3(signature = (dps=15, chop=false))]
    fn evalf_mp(&self, dps: u32, chop: bool) -> PyResult<PyMatrix> {
        let prec = zym_core::dps_to_prec(dps.max(1));
        let arena = self.ctx.read()?;
        let entries = self
            .m
            .entries
            .iter()
            .map(|&e| zym_poly::evalf_mp_full(&arena, RegionKind::Base, e, prec, chop))
            .collect();
        drop(arena);
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// Applies the full simplifier to every entry.
    fn simplify(&self, py: Python<'_>) -> PyResult<PyMatrix> {
        let ctx = Arc::clone(&self.ctx);
        let m = self.m.clone();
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
        let m = self.m.clone();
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

    /// Exact structural replacement over every entry (`Matrix.xreplace`).
    fn xreplace(&self, mapping: &Bound<'_, PyAny>) -> PyResult<PyMatrix> {
        let dict = mapping
            .cast::<PyDict>()
            .map_err(|_| type_err("xreplace() needs a mapping of expressions"))?;
        let mut pending: Vec<(Coerced, Coerced)> = Vec::new();
        for (key, val) in dict.iter() {
            pending.push((prepare(&self.ctx, &key)?, prepare(&self.ctx, &val)?));
        }
        let entries = {
            let arena = self.ctx.read()?;
            let mut map = Vec::with_capacity(pending.len());
            for (key, val) in &pending {
                map.push((key.mount(&arena)?, val.mount(&arena)?));
            }
            self.m
                .entries
                .iter()
                .map(|&entry| xreplace_dag(&arena, entry, &map))
                .collect()
        };
        Ok(PyMatrix::from_matrix(
            Arc::clone(&self.ctx),
            SymMatrix::new(self.m.rows, self.m.cols, entries),
        ))
    }

    /// Element-wise `A + B` (foreign SymPy matrices are converted first).
    fn __add__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let Some(rhs) = self.matrix_operand(py, other)? else {
            return Ok(py.NotImplemented());
        };
        let arena = self.ctx.read()?;
        let entries = self
            .m
            .entries
            .iter()
            .zip(rhs.entries.iter())
            .map(|(&a, &b)| arena.add(RegionKind::Base, &[a, b]))
            .collect();
        Ok(Bound::new(
            py,
            PyMatrix::from_matrix(
                Arc::clone(&self.ctx),
                SymMatrix::new(self.m.rows, self.m.cols, entries),
            ),
        )?
        .into_any()
        .unbind())
    }

    /// Element-wise `A - B`.
    fn __sub__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let Some(rhs) = self.matrix_operand(py, other)? else {
            return Ok(py.NotImplemented());
        };
        let arena = self.ctx.read()?;
        let entries = self
            .m
            .entries
            .iter()
            .zip(rhs.entries.iter())
            .map(|(&a, &b)| arena.sub(RegionKind::Base, a, b))
            .collect();
        Ok(Bound::new(
            py,
            PyMatrix::from_matrix(
                Arc::clone(&self.ctx),
                SymMatrix::new(self.m.rows, self.m.cols, entries),
            ),
        )?
        .into_any()
        .unbind())
    }

    /// `-A`.
    fn __neg__(&self) -> PyResult<PyMatrix> {
        let arena = self.ctx.read()?;
        Ok(self.map_entries(|e| arena.neg(RegionKind::Base, e)))
    }

    /// `A * B` (matrix product) or `A * scalar` (element-wise scaling).
    fn __mul__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let product = if let Ok(matrix) = other.cast::<PyMatrix>() {
            let src = matrix.borrow();
            if !Arc::ptr_eq(&src.ctx, &self.ctx) {
                return Err(value(
                    "cannot combine matrices from different zym.Context instances",
                ));
            }
            Some(self.mul_matrix(&src)?)
        } else if let Some(matrix) = self.foreign_matrix(py, other)? {
            Some(self.mul_matrix(&matrix)?)
        } else {
            None
        };
        if let Some(product) = product {
            return Ok(Bound::new(py, product)?.into_any().unbind());
        }
        // Scalar scaling.
        let Ok(factor_pending) = prepare(&self.ctx, other) else {
            return Ok(py.NotImplemented());
        };
        let arena = self.ctx.read()?;
        let factor = factor_pending.mount(&arena)?;
        let entries = self
            .m
            .entries
            .iter()
            .map(|&e| arena.mul(RegionKind::Base, &[e, factor]))
            .collect();
        Ok(Bound::new(
            py,
            PyMatrix::from_matrix(
                Arc::clone(&self.ctx),
                SymMatrix::new(self.m.rows, self.m.cols, entries),
            ),
        )?
        .into_any()
        .unbind())
    }

    /// `scalar * A` (element-wise scaling).
    fn __rmul__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.__mul__(py, other)
    }

    /// `A @ B` — always the matrix product.
    fn __matmul__(&self, other: &PyMatrix) -> PyResult<PyMatrix> {
        self.mul_matrix(other)
    }

    /// Structural equality over shape and entries.
    ///
    /// Foreign SymPy matrices are converted through the lazy bridge, so tests
    /// and oracle code can compare ``system.matrix == sympy.zeros(...)``.
    fn __eq__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        if let Ok(matrix) = other.cast::<PyMatrix>() {
            let matrix = matrix.borrow();
            if self.m.rows != matrix.m.rows || self.m.cols != matrix.m.cols {
                return Ok(false);
            }
            if !Arc::ptr_eq(&self.ctx, &matrix.ctx) {
                return Err(value(
                    "cannot compare matrices from different zym.Context instances",
                ));
            }
            return Ok(self.m.entries == matrix.m.entries);
        }
        if is_sympy_object(other)? {
            let bridge = py.import("zym.sympy_bridge")?;
            let converted = bridge.getattr("from_sympy")?.call1((other.clone(),))?;
            if let Ok(matrix) = converted.cast::<PyMatrix>() {
                let matrix = matrix.borrow();
                if !Arc::ptr_eq(&self.ctx, &matrix.ctx) {
                    return Err(value(
                        "cannot compare matrices from different zym.Context instances",
                    ));
                }
                return Ok(self.m.rows == matrix.m.rows
                    && self.m.cols == matrix.m.cols
                    && self.m.entries == matrix.m.entries);
            }
        }
        Ok(false)
    }

    /// Structural inequality.
    fn __ne__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(!self.__eq__(py, other)?)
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
