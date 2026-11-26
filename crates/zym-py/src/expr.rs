//! The [`PyExpr`] symbolic expression object.
//!
//! An expression is a cheap `(Arc<Context>, ExprId)` pair: the arena is
//! hash-consed, so `a == b` is an id comparison and `hash(a)` is the node's
//! content hash. Operators accept Python `int` (arbitrary precision),
//! `float`, `fractions.Fraction` and the `zym.Rational` / `zym.Float`
//! constructors.
//!
//! Heavy rewrites (simplification, calculus, Gröbner, circuit folding) run
//! with the GIL released: the arena handle is cloned into a `Send` closure
//! that takes the lock inside, which keeps the interpreter free while the
//! engine works.

use std::sync::Arc;

use malachite_nz::integer::Integer;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyInt};
use zym_core::{Arena, BigVal, Coeff8, ExprId, Op, RegionKind, SymbolId};

use crate::context::{Context, CtxState};
use crate::error::{runtime, type_err, value};

/// A symbolic expression bound to its [`Context`].
#[pyclass(name = "Expr", frozen, module = "zym", skip_from_py_object)]
#[derive(Clone)]
pub struct PyExpr {
    pub(crate) ctx: Arc<CtxState>,
    pub(crate) id: ExprId,
}

impl PyExpr {
    pub(crate) fn new(ctx: Arc<CtxState>, id: ExprId) -> Self {
        Self { ctx, id }
    }

    pub(crate) fn state(&self) -> &Arc<CtxState> {
        &self.ctx
    }

    pub(crate) fn id(&self) -> ExprId {
        self.id
    }
}

// ----------------------------------------------------------------------
// Numeric coercion
// ----------------------------------------------------------------------

/// Interns an arbitrary-precision Python integer (already rendered as a
/// decimal string) as an exact `Int` node.
fn big_int_from_str(arena: &Arena, text: &str) -> PyResult<ExprId> {
    let big = arena.big_for(RegionKind::Base);
    let value = integer_from_str(text)?;
    let coeff = Coeff8::demote(
        BigVal::from_parts(value, Integer::from(1u32)).ok_or_else(|| value_zero())?,
        big,
    );
    Ok(arena.intern_int(RegionKind::Base, coeff))
}

fn value_zero() -> PyErr {
    value("rational with a zero denominator")
}

fn integer_from_str(text: &str) -> PyResult<Integer> {
    let trimmed = text.trim();
    trimmed
        .parse::<Integer>()
        .map_err(|_| value(format!("cannot interpret {trimmed:?} as an integer")))
}

/// Interns `num / den` exactly.
fn rational_from_str(arena: &Arena, num: &str, den: &str) -> PyResult<ExprId> {
    let big = arena.big_for(RegionKind::Base);
    let n = integer_from_str(num)?;
    let d = integer_from_str(den)?;
    let coeff = Coeff8::demote(BigVal::from_parts(n, d).ok_or_else(value_zero)?, big);
    Ok(arena.intern_int(RegionKind::Base, coeff))
}

/// Converts a Python object into an expression id in `arena`.
///
/// Accepts `Expr` (same context), `bool`/`int` (any size), `float`, and any
/// object exposing integer `numerator` / `denominator` attributes such as
/// `fractions.Fraction`.
pub(crate) fn coerce(
    arena: &Arena,
    ctx: &Arc<CtxState>,
    obj: &Bound<'_, PyAny>,
) -> PyResult<ExprId> {
    if let Ok(expr) = obj.cast::<PyExpr>() {
        let expr = expr.get();
        if !Arc::ptr_eq(&expr.ctx, ctx) {
            return Err(value(
                "cannot combine expressions from different zym.Context instances",
            ));
        }
        return Ok(expr.id);
    }
    if obj.is_instance_of::<PyInt>() {
        if let Ok(v) = obj.extract::<i64>() {
            return Ok(arena.int(RegionKind::Base, v));
        }
        let text = obj.str()?.to_string();
        return big_int_from_str(arena, &text);
    }
    // `fractions.Fraction` and friends: exact numerator / denominator pair.
    // This must run *before* the `f64` extraction, otherwise `Fraction(1, 3)`
    // would silently become an inexact `float` leaf.
    if let (Ok(num), Ok(den)) = (obj.getattr("numerator"), obj.getattr("denominator")) {
        if num.is_instance_of::<PyInt>() && den.is_instance_of::<PyInt>() {
            let n = num.str()?.to_string();
            let d = den.str()?.to_string();
            return rational_from_str(arena, &n, &d);
        }
    }
    if let Ok(v) = obj.extract::<f64>() {
        return Ok(arena.float(RegionKind::Base, v));
    }
    Err(type_err(format!(
        "expected zym.Expr, int, float or Fraction, got {}",
        obj.get_type().name()?
    )))
}

/// Resolves a symbol argument given either as an `Expr` or as a name.
pub(crate) fn coerce_symbol(
    arena: &Arena,
    ctx: &Arc<CtxState>,
    obj: &Bound<'_, PyAny>,
) -> PyResult<SymbolId> {
    if let Ok(expr) = obj.cast::<PyExpr>() {
        let expr = expr.get();
        if !Arc::ptr_eq(&expr.ctx, ctx) {
            return Err(value(
                "cannot combine expressions from different zym.Context instances",
            ));
        }
        return expr_symbol(arena, expr.id);
    }
    if let Ok(name) = obj.extract::<String>() {
        return Ok(arena.symbol(&name));
    }
    Err(type_err("expected a symbol expression or a symbol name"))
}

/// Extracts the `SymbolId` of a `Sym` expression.
pub(crate) fn expr_symbol(arena: &Arena, id: ExprId) -> PyResult<SymbolId> {
    if arena.op(id) == Op::Sym {
        Ok(SymbolId(arena.node(id).payload))
    } else {
        Err(value("expected a single symbol"))
    }
}

/// `a / b` in canonical form (`a * b^-1`).
fn div_expr(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    let inv = arena.pow(RegionKind::Base, b, arena.int(RegionKind::Base, -1));
    arena.mul(RegionKind::Base, &[a, inv])
}

// ----------------------------------------------------------------------
// Operators
// ----------------------------------------------------------------------

impl PyExpr {
    /// Shared binary-operator implementation; `lhs` is always `self` unless
    /// `reversed`.
    fn binary(&self, other: &Bound<'_, PyAny>, op: &str, reversed: bool) -> PyResult<PyExpr> {
        let arena = self.ctx.read()?;
        let rhs = coerce(&arena, &self.ctx, other)?;
        let (lhs, rhs) = if reversed {
            (rhs, self.id)
        } else {
            (self.id, rhs)
        };
        let id = match op {
            "+" => arena.add(RegionKind::Base, &[lhs, rhs]),
            "-" => arena.sub(RegionKind::Base, lhs, rhs),
            "*" => arena.mul(RegionKind::Base, &[lhs, rhs]),
            "/" => div_expr(&arena, lhs, rhs),
            "**" => arena.pow(RegionKind::Base, lhs, rhs),
            _ => return Err(runtime("unknown operator")),
        };
        drop(arena);
        Ok(PyExpr::new(Arc::clone(&self.ctx), id))
    }

    /// Runs a GIL-released read-only rewrite.
    fn rewrite<F>(&self, py: Python<'_>, f: F) -> PyResult<PyExpr>
    where
        F: FnOnce(&Arena, ExprId) -> ExprId + Send,
    {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            Ok(f(&arena, id))
        })?;
        Ok(PyExpr::new(state, out))
    }

    /// Runs a GIL-released rewrite that needs `&mut Arena` (circuit folding).
    fn rewrite_mut<F>(&self, py: Python<'_>, f: F) -> PyResult<PyExpr>
    where
        F: FnOnce(&mut Arena, ExprId) -> ExprId + Send,
    {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let out = py.detach(move || -> PyResult<ExprId> {
            let mut arena = worker.write()?;
            Ok(f(&mut arena, id))
        })?;
        Ok(PyExpr::new(state, out))
    }

    /// Runs a GIL-released rewrite that produces several expressions.
    fn rewrite_many<F>(&self, py: Python<'_>, f: F) -> PyResult<Vec<PyExpr>>
    where
        F: FnOnce(&Arena, ExprId) -> Vec<ExprId> + Send,
    {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let out = py.detach(move || -> PyResult<Vec<ExprId>> {
            let arena = worker.read()?;
            Ok(f(&arena, id))
        })?;
        Ok(out
            .into_iter()
            .map(|i| PyExpr::new(Arc::clone(&state), i))
            .collect())
    }
}

#[pymethods]
impl PyExpr {
    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        self.binary(other, "+", false)
    }

    fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        self.binary(other, "+", true)
    }

    fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        self.binary(other, "-", false)
    }

    fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        self.binary(other, "-", true)
    }

    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        self.binary(other, "*", false)
    }

    fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        self.binary(other, "*", true)
    }

    fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        self.binary(other, "/", false)
    }

    fn __rtruediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        self.binary(other, "/", true)
    }

    fn __pow__(
        &self,
        other: &Bound<'_, PyAny>,
        _modulo: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyExpr> {
        self.binary(other, "**", false)
    }

    fn __rpow__(
        &self,
        other: &Bound<'_, PyAny>,
        _modulo: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyExpr> {
        self.binary(other, "**", true)
    }

    fn __neg__(&self) -> PyResult<PyExpr> {
        let arena = self.ctx.read()?;
        let id = arena.neg(RegionKind::Base, self.id);
        drop(arena);
        Ok(PyExpr::new(Arc::clone(&self.ctx), id))
    }

    fn __pos__(&self) -> PyExpr {
        self.clone()
    }

    /// Canonical equality: the arena is hash-consed, so ids are structural.
    ///
    /// Numbers (`int`, `float`, `Fraction`) are interned on the fly, so
    /// `x**2 - 1 == 0` and `zym.Integer(2) == 2` behave as expected. Comparing
    /// two expressions from *different* contexts raises instead of silently
    /// comparing unrelated ids.
    fn __eq__(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        if let Ok(o) = other.cast::<PyExpr>() {
            let o = o.get();
            if !Arc::ptr_eq(&self.ctx, &o.ctx) {
                return Err(value(
                    "cannot compare expressions from different zym.Context instances",
                ));
            }
            return Ok(self.id == o.id);
        }
        let arena = self.ctx.read()?;
        match coerce(&arena, &self.ctx, other) {
            Ok(id) => Ok(id == self.id),
            Err(_) => Ok(false),
        }
    }

    fn __ne__(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(!self.__eq__(other)?)
    }

    /// Content hash of the root node (`NodeMeta::hash64`).
    fn __hash__(&self) -> PyResult<isize> {
        let arena = self.ctx.read()?;
        Ok(arena.meta(self.id).hash64 as isize)
    }

    fn __str__(&self) -> PyResult<String> {
        let arena = self.ctx.read()?;
        Ok(zym_syntax::format_infix(&arena, self.id))
    }

    fn __repr__(&self) -> PyResult<String> {
        self.__str__()
    }

    /// Jupyter/markdown auto-rendering.
    fn _repr_latex_(&self) -> PyResult<String> {
        Ok(format!("${}$", self.to_latex(false)?))
    }

    /// The context that owns this expression.
    #[getter]
    fn context(&self) -> Context {
        Context::from_state(Arc::clone(&self.ctx))
    }

    /// Infix text; `circuit=True` prints `ExtKind::Parallel` as `a || b`.
    #[pyo3(signature = (circuit=false, canonical=false))]
    fn to_infix(&self, circuit: bool, canonical: bool) -> PyResult<String> {
        let arena = self.ctx.read()?;
        let cfg = zym_syntax::FormatConfig {
            circuit_parallel_op: circuit,
            order: format_order(canonical),
            ..zym_syntax::FormatConfig::default()
        };
        Ok(zym_syntax::format_infix_with_config(&arena, self.id, &cfg))
    }

    /// LaTeX text (always `\parallel` for parallel nodes).
    #[pyo3(signature = (canonical=false))]
    fn to_latex(&self, canonical: bool) -> PyResult<String> {
        let arena = self.ctx.read()?;
        let cfg = zym_syntax::FormatConfig {
            order: format_order(canonical),
            ..zym_syntax::FormatConfig::default()
        };
        Ok(zym_syntax::format_latex_with_config(&arena, self.id, &cfg))
    }

    /// `parallel(self, other, ...)`: `a || b = 1 / (1/a + 1/b)`.
    #[pyo3(signature = (*others))]
    fn parallel(&self, others: &Bound<'_, pyo3::types::PyTuple>) -> PyResult<PyExpr> {
        let arena = self.ctx.read()?;
        let mut args = Vec::with_capacity(others.len() + 1);
        args.push(self.id);
        for item in others.iter() {
            args.push(coerce(&arena, &self.ctx, &item)?);
        }
        let id = arena.parallel(RegionKind::Base, &args);
        drop(arena);
        Ok(PyExpr::new(Arc::clone(&self.ctx), id))
    }

    /// Symbols occurring in this expression, sorted by name.
    fn free_symbols(&self) -> PyResult<Py<PyAny>> {
        let arena = self.ctx.read()?;
        let syms = zym_rules::free_symbols(&arena, self.id);
        let ids: Vec<ExprId> = syms
            .iter()
            .map(|&s| arena.intern_sym(RegionKind::Base, s))
            .collect();
        drop(arena);
        Python::attach(|py| {
            let items: Vec<Py<PyAny>> = ids
                .into_iter()
                .map(|id| {
                    Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), id))
                        .map(|b| b.into_any().unbind())
                })
                .collect::<PyResult<_>>()?;
            Ok(pyo3::types::PyTuple::new(py, items)?.into_any().unbind())
        })
    }

    // ------------------------------------------------------------------
    // Simplification
    // ------------------------------------------------------------------

    /// Full simplifier (`zym_rules::simplify`).
    fn simplify(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, |a, id| zym_rules::simplify(a, id))
    }

    /// Stage-1 monotonic normalisation (`zym_rules::simplify_fast`).
    fn simplify_fast(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, |a, id| zym_rules::simplify_fast(a, id))
    }

    fn expand(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::expand)
    }

    fn cancel(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::cancel)
    }

    fn factor(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::factor_expr)
    }

    fn together(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::together)
    }

    fn trigsimp(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::trigsimp)
    }

    /// Fu's trigonometric simplifier.
    fn fu(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::fu)
    }

    fn radsimp(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::radsimp)
    }

    fn sqrtdenest(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::sqrtdenest)
    }

    fn refine(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite(py, zym_rules::refine)
    }

    /// `apart(var)` — partial fractions in `var`.
    fn apart(&self, py: Python<'_>, var: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let var = {
            let arena = self.ctx.read()?;
            coerce_symbol(&arena, &self.ctx, var)?
        };
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            Ok(zym_rules::apart(&arena, id, var))
        })?;
        Ok(PyExpr::new(state, out))
    }

    /// `collect(var)` — group by powers of `var`.
    fn collect(&self, py: Python<'_>, var: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let var = {
            let arena = self.ctx.read()?;
            coerce_symbol(&arena, &self.ctx, var)?
        };
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            Ok(zym_rules::collect(&arena, id, var))
        })?;
        Ok(PyExpr::new(state, out))
    }

    #[pyo3(signature = (force=false))]
    fn powsimp(&self, py: Python<'_>, force: bool) -> PyResult<PyExpr> {
        let assumptions = self.ctx.active_assumptions();
        self.rewrite(py, move |a, id| {
            zym_rules::powsimp(a, id, assumptions, force)
        })
    }

    #[pyo3(signature = (force=false))]
    fn powdenest(&self, py: Python<'_>, force: bool) -> PyResult<PyExpr> {
        let assumptions = self.ctx.active_assumptions();
        self.rewrite(py, move |a, id| {
            zym_rules::powdenest(a, id, assumptions, force)
        })
    }

    #[pyo3(signature = (force=false))]
    fn logcombine(&self, py: Python<'_>, force: bool) -> PyResult<PyExpr> {
        let assumptions = self.ctx.active_assumptions();
        self.rewrite(py, move |a, id| {
            zym_rules::logcombine(a, id, assumptions, force)
        })
    }

    #[pyo3(signature = (force=false))]
    fn expand_log(&self, py: Python<'_>, force: bool) -> PyResult<PyExpr> {
        let assumptions = self.ctx.active_assumptions();
        self.rewrite(py, move |a, id| {
            zym_rules::expand_log(a, id, assumptions, force)
        })
    }

    #[pyo3(signature = (tol=1e-10))]
    fn nsimplify(&self, py: Python<'_>, tol: f64) -> PyResult<PyExpr> {
        self.rewrite(py, move |a, id| zym_rules::nsimplify(a, id, tol))
    }

    /// `subs({x: 1, y: z + 1})` — simultaneous substitution.
    fn subs(&self, py: Python<'_>, mapping: &Bound<'_, PyDict>) -> PyResult<PyExpr> {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let pairs = {
            let arena = self.ctx.read()?;
            let mut pairs = Vec::with_capacity(mapping.len());
            for (k, v) in mapping.iter() {
                let sym = coerce_symbol(&arena, &self.ctx, &k)?;
                let val = coerce(&arena, &self.ctx, &v)?;
                pairs.push((sym, val));
            }
            pairs
        };
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            Ok(zym_rules::subs(&arena, id, &pairs))
        })?;
        Ok(PyExpr::new(state, out))
    }

    // ------------------------------------------------------------------
    // Circuit
    // ------------------------------------------------------------------

    /// Folds nested `parallel(a, b || c)` into one native `Parallel` node.
    fn fold_parallel(&self, py: Python<'_>) -> PyResult<PyExpr> {
        self.rewrite_mut(py, zym_rules::fold_parallel)
    }

    /// Expands `Parallel` into the rational `N / D` form.
    #[pyo3(signature = (cancel=false))]
    fn expand_parallel(&self, py: Python<'_>, cancel: bool) -> PyResult<PyExpr> {
        self.rewrite_mut(py, move |a, id| {
            if cancel {
                zym_rules::expand_parallel_cancel(a, id)
            } else {
                zym_rules::expand_parallel(a, id)
            }
        })
    }

    // ------------------------------------------------------------------
    // Calculus
    // ------------------------------------------------------------------

    #[pyo3(signature = (var, order=1))]
    fn diff(&self, py: Python<'_>, var: &Bound<'_, PyAny>, order: usize) -> PyResult<PyExpr> {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let var = {
            let arena = self.ctx.read()?;
            coerce_symbol(&arena, &self.ctx, var)?
        };
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            let mut out = id;
            for _ in 0..order {
                out = zym_rules::diff(&arena, out, var);
            }
            Ok(out)
        })?;
        Ok(PyExpr::new(state, out))
    }

    /// Taylor expansion around `x0` up to (and including) `order`.
    #[pyo3(signature = (var, x0=None, order=6))]
    fn series(
        &self,
        py: Python<'_>,
        var: &Bound<'_, PyAny>,
        x0: Option<&Bound<'_, PyAny>>,
        order: u32,
    ) -> PyResult<PyExpr> {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let (var, point) = {
            let arena = self.ctx.read()?;
            let var = coerce_symbol(&arena, &self.ctx, var)?;
            let point = match x0 {
                Some(o) => coerce(&arena, &self.ctx, o)?,
                None => arena.int(RegionKind::Base, 0),
            };
            (var, point)
        };
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            Ok(zym_calculus::series(&arena, id, var, point, order))
        })?;
        Ok(PyExpr::new(state, out))
    }

    /// One-sided (`dir="+"` / `"-"`) or two-sided (`dir="+-"`) limit.
    #[pyo3(signature = (var, x0, dir="+-"))]
    fn limit(
        &self,
        py: Python<'_>,
        var: &Bound<'_, PyAny>,
        x0: &Bound<'_, PyAny>,
        dir: &str,
    ) -> PyResult<PyExpr> {
        let direction = match dir {
            "+" => zym_calculus::Direction::Right,
            "-" => zym_calculus::Direction::Left,
            "+-" | "-+" | "both" => zym_calculus::Direction::Both,
            other => {
                return Err(value(format!(
                    "dir must be \"+\", \"-\" or \"+-\", got {other:?}"
                )))
            }
        };
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let (var, point) = {
            let arena = self.ctx.read()?;
            let var = coerce_symbol(&arena, &self.ctx, var)?;
            let point = coerce(&arena, &self.ctx, x0)?;
            (var, point)
        };
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            Ok(zym_calculus::limit(&arena, id, var, point, direction))
        })?;
        Ok(PyExpr::new(state, out))
    }

    /// Antiderivative, or the definite integral when both bounds are given.
    #[pyo3(signature = (var, lo=None, hi=None))]
    fn integrate(
        &self,
        py: Python<'_>,
        var: &Bound<'_, PyAny>,
        lo: Option<&Bound<'_, PyAny>>,
        hi: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyExpr> {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let (var, lo, hi) = {
            let arena = self.ctx.read()?;
            let var = coerce_symbol(&arena, &self.ctx, var)?;
            let lo = match lo {
                Some(o) => Some(coerce(&arena, &self.ctx, o)?),
                None => None,
            };
            let hi = match hi {
                Some(o) => Some(coerce(&arena, &self.ctx, o)?),
                None => None,
            };
            (var, lo, hi)
        };
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            match (lo, hi) {
                (Some(lo), Some(hi)) => {
                    Ok(zym_calculus::definite_integrate(&arena, id, var, lo, hi))
                }
                (None, None) => Ok(zym_calculus::integrate(&arena, id, var)),
                _ => Err(value("integrate() takes both bounds or neither")),
            }
        })?;
        Ok(PyExpr::new(state, out))
    }

    /// Closed form of `sum(self, var=lo..hi)`.
    fn summation(
        &self,
        py: Python<'_>,
        var: &Bound<'_, PyAny>,
        lo: &Bound<'_, PyAny>,
        hi: &Bound<'_, PyAny>,
    ) -> PyResult<PyExpr> {
        let state = Arc::clone(&self.ctx);
        let worker = Arc::clone(&state);
        let id = self.id;
        let (var, lo, hi) = {
            let arena = self.ctx.read()?;
            let var = coerce_symbol(&arena, &self.ctx, var)?;
            let lo = coerce(&arena, &self.ctx, lo)?;
            let hi = coerce(&arena, &self.ctx, hi)?;
            (var, lo, hi)
        };
        let out = py.detach(move || -> PyResult<ExprId> {
            let arena = worker.read()?;
            Ok(zym_calculus::summation(&arena, id, var, lo, hi))
        })?;
        Ok(PyExpr::new(state, out))
    }

    /// Solutions of `self = 0` for `var`.
    fn solve(&self, py: Python<'_>, var: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let var = {
            let arena = self.ctx.read()?;
            coerce_symbol(&arena, &self.ctx, var)?
        };
        let roots = self.rewrite_many(py, move |a, id| zym_rules::solve_expr(a, id, var))?;
        Python::attach(|py| {
            let items: Vec<Py<PyAny>> = roots
                .into_iter()
                .map(|e| Bound::new(py, e).map(|b| b.into_any().unbind()))
                .collect::<PyResult<_>>()?;
            Ok(pyo3::types::PyTuple::new(py, items)?.into_any().unbind())
        })
    }
}

fn format_order(canonical: bool) -> zym_syntax::DisplayOrder {
    if canonical {
        zym_syntax::DisplayOrder::Canonical
    } else {
        zym_syntax::DisplayOrder::Pretty
    }
}

/// Builds `zym.Float(x)` / `zym.Rational(p, q)` / `zym.Integer(n)` expressions
/// in the default context.
#[pyfunction]
#[pyo3(name = "Float")]
pub fn py_float(x: f64) -> PyResult<PyExpr> {
    let ctx = crate::context::global_state();
    let arena = ctx.read()?;
    let id = arena.float(RegionKind::Base, x);
    drop(arena);
    Ok(PyExpr::new(ctx, id))
}

/// Exact rational from two Python integers of any size.
#[pyfunction]
#[pyo3(name = "Rational")]
pub fn py_rational(num: &Bound<'_, PyAny>, den: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
    if !num.is_instance_of::<PyInt>() || !den.is_instance_of::<PyInt>() {
        return Err(type_err(
            "Rational(numerator, denominator) needs two integers",
        ));
    }
    let n = num.str()?.to_string();
    let d = den.str()?.to_string();
    let ctx = crate::context::global_state();
    let arena = ctx.read()?;
    let id = rational_from_str(&arena, &n, &d)?;
    drop(arena);
    Ok(PyExpr::new(ctx, id))
}

/// Exact integer (any size) in the default context.
#[pyfunction]
#[pyo3(name = "Integer")]
pub fn py_integer(v: &Bound<'_, PyAny>) -> PyResult<PyExpr> {
    if !v.is_instance_of::<PyInt>() {
        return Err(type_err("Integer(x) needs an integer"));
    }
    let ctx = crate::context::global_state();
    let arena = ctx.read()?;
    let id = if let Ok(small) = v.extract::<i64>() {
        arena.int(RegionKind::Base, small)
    } else {
        big_int_from_str(&arena, &v.str()?.to_string())?
    };
    drop(arena);
    Ok(PyExpr::new(ctx, id))
}

/// `zym.parallel(a, b, ...)`.
#[pyfunction]
#[pyo3(signature = (*args))]
pub fn parallel(args: &Bound<'_, pyo3::types::PyTuple>) -> PyResult<PyExpr> {
    if args.is_empty() {
        return Err(value("parallel() needs at least one argument"));
    }
    let ctx = args
        .get_item(0)
        .ok()
        .and_then(|first| {
            first
                .cast::<PyExpr>()
                .ok()
                .map(|e| Arc::clone(&e.get().ctx))
        })
        .unwrap_or_else(crate::context::global_state);
    let arena = ctx.read()?;
    let mut ids = Vec::with_capacity(args.len());
    for item in args.iter() {
        ids.push(coerce(&arena, &ctx, &item)?);
    }
    let id = arena.parallel(RegionKind::Base, &ids);
    drop(arena);
    Ok(PyExpr::new(ctx, id))
}
