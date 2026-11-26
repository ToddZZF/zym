//! # zym — Python bindings
//!
//! SymPy-ergonomic symbolic, circuit and Gröbner APIs on top of the Zym engine,
//! plus lock-free zero-copy numerical evaluation through the CPython Buffer
//! Protocol.
//!
//! ```python
//! import numpy as np, zym
//!
//! s, R1, R2, C, gm = zym.symbols("s R_1 R_2 C gm")
//! H = zym.parse("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 * R_2)", circuit=True)
//! prog = zym.compile([H, H.diff(R1), H.diff(C)], vars=[s], params=[R1, R2, C, gm])
//!
//! w = 2j * np.pi * np.logspace(0, 6, 100_000)
//! out = np.zeros((3, w.size), dtype=np.complex128)
//! prog.eval_complex_into([w], out, params=[1e-3, 1e3, 1e-9, 2e-3])
//!
//! with prog.bind_complex([w], out) as sess:      # validation happens once
//!     for r1 in (100.0, 1e3, 1e4):
//!         sess.run_params([r1, 1e3, 1e-9, 2e-3])
//! ```
//!
//! ## Design notes
//!
//! * Every numerical entry point validates the caller's buffers identically
//!   (format, item size, contiguity, alignment, shape, byte-range
//!   disjointness) — see [`buffer_check`]. A partial overlap such as
//!   `buf[:-1]` vs `buf[1:]` is rejected, never silently aliased.
//! * The GIL is released for every batch evaluation, batch simplification,
//!   Gröbner basis and heavy rewrite; the immutable compiled programme is
//!   shared by `Arc` so concurrent sweeps need no lock.
//! * Symbolic work happens in a [`Context`] (default: one process-wide
//!   instance). Expressions carry their context, so mixing two contexts is a
//!   clear `ValueError` instead of a foreign-id read.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyAny, PyList, PyTuple};
use zym_core::RegionKind;

mod buffer_check;
mod compiled;
mod context;
mod error;
mod expr;
mod matrix;

use context::{Context, CtxState};
use error::{expect_expr, from_groebner, type_err, value};
use expr::PyExpr;

/// `zym.symbols("x y")` in the default context.
#[pyfunction]
fn symbols(py: Python<'_>, names: &str) -> PyResult<Py<PyAny>> {
    context::global_context().symbols_impl(py, names)
}

/// `zym.parse("x**2 + 1")` in the default context.
#[pyfunction]
#[pyo3(signature = (text, *, circuit=false, implicit_mul=true))]
fn parse(text: &str, circuit: bool, implicit_mul: bool) -> PyResult<PyExpr> {
    context::global_context().parse_impl(text, circuit, implicit_mul)
}

/// `zym.parse_latex("\\frac{x}{2}")` in the default context.
#[pyfunction]
#[pyo3(signature = (text, *, split_multichar_vars=true))]
fn parse_latex(text: &str, split_multichar_vars: bool) -> PyResult<PyExpr> {
    context::global_context().parse_latex_impl(text, split_multichar_vars)
}

/// The default process-wide context.
#[pyfunction]
fn default_context() -> Context {
    context::global_context()
}

/// Collects expressions that must all share one context.
fn collect_shared(
    obj: &Bound<'_, PyAny>,
    what: &str,
) -> PyResult<(Arc<CtxState>, Vec<zym_core::ExprId>)> {
    let mut ctx: Option<Arc<CtxState>> = None;
    let mut ids = Vec::new();
    for item in obj.try_iter()? {
        let item = item?;
        let expr = item.cast::<PyExpr>().map_err(|_| expect_expr(what))?;
        let expr = expr.get();
        match &ctx {
            None => ctx = Some(Arc::clone(&expr.ctx)),
            Some(c) if !Arc::ptr_eq(c, &expr.ctx) => {
                return Err(value(format!(
                    "{what} must all come from the same zym.Context"
                )))
            }
            Some(_) => {}
        }
        ids.push(expr.id);
    }
    Ok((ctx.unwrap_or_else(context::global_state), ids))
}

/// `zym.simplify_batch([e1, e2, ...])` — parallel Stage-1 simplification.
#[pyfunction]
fn simplify_batch(py: Python<'_>, exprs: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let (ctx, ids) = collect_shared(exprs, "simplify_batch() inputs")?;
    let out = py.detach(move || -> PyResult<Vec<zym_core::ExprId>> {
        let mut arena = ctx.write()?;
        Ok(zym_rules::simplify_fast_batch(&mut arena, &ids))
    })?;
    let ctx = {
        let (ctx, _) = collect_shared(exprs, "simplify_batch() inputs")?;
        ctx
    };
    let items: Vec<Py<PyAny>> = Python::attach(|py| {
        out.into_iter()
            .map(|id| {
                Bound::new(py, PyExpr::new(Arc::clone(&ctx), id)).map(|b| b.into_any().unbind())
            })
            .collect::<PyResult<_>>()
    })?;
    Python::attach(|py| Ok(PyTuple::new(py, items)?.into_any().unbind()))
}

/// Maps `"lex"` / `"grlex"` / `"grevlex"` to [`zym_groebner::MonomialOrder`].
fn parse_order(order: &str) -> PyResult<zym_groebner::MonomialOrder> {
    match order {
        "lex" => Ok(zym_groebner::MonomialOrder::Lex),
        "grlex" => Ok(zym_groebner::MonomialOrder::GrLex),
        "grevlex" => Ok(zym_groebner::MonomialOrder::GRevLex),
        other => Err(value(format!(
            "order must be \"lex\", \"grlex\" or \"grevlex\", got {other:?}"
        ))),
    }
}

/// `zym.groebner(polys, vars, order="grevlex", mod_p=None)`.
#[pyfunction]
#[pyo3(signature = (polys, vars=None, order="grevlex", mod_p=None))]
fn groebner(
    py: Python<'_>,
    polys: &Bound<'_, PyAny>,
    vars: Option<&Bound<'_, PyAny>>,
    order: &str,
    mod_p: Option<u64>,
) -> PyResult<Py<PyAny>> {
    let order = parse_order(order)?;
    let (ctx, ids) = collect_shared(polys, "groebner() generators")?;
    let var_ids = {
        let arena = ctx.read()?;
        let mut out = Vec::new();
        if let Some(vars) = vars {
            if !vars.is_none() {
                for item in vars.try_iter()? {
                    let item = item?;
                    let sym = expr::coerce_symbol(&arena, &ctx, &item)?;
                    out.push(arena.intern_sym(RegionKind::Base, sym));
                }
            }
        }
        out
    };
    let basis = py.detach(move || -> PyResult<Vec<zym_core::ExprId>> {
        let arena = ctx.read()?;
        match mod_p {
            Some(p) => {
                zym_groebner::groebner_basis_expr_fp_with_vars(&arena, &ids, &var_ids, order, p)
            }
            None => zym_groebner::groebner_basis_expr_with_vars(&arena, &ids, &var_ids, order),
        }
        .map_err(from_groebner)
    })?;
    let (ctx, _) = collect_shared(polys, "groebner() generators")?;
    let items: Vec<Py<PyAny>> = Python::attach(|py| {
        basis
            .into_iter()
            .map(|id| {
                Bound::new(py, PyExpr::new(Arc::clone(&ctx), id)).map(|b| b.into_any().unbind())
            })
            .collect::<PyResult<_>>()
    })?;
    Python::attach(|py| Ok(PyTuple::new(py, items)?.into_any().unbind()))
}

/// `zym.solve_system(polys, vars)` — exact zero-dimensional solutions.
#[pyfunction]
#[pyo3(signature = (polys, vars=None))]
fn solve_system(
    py: Python<'_>,
    polys: &Bound<'_, PyAny>,
    vars: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let (ctx, ids) = collect_shared(polys, "solve_system() equations")?;
    let var_ids = {
        let arena = ctx.read()?;
        let mut out = Vec::new();
        if let Some(vars) = vars {
            if !vars.is_none() {
                for item in vars.try_iter()? {
                    let item = item?;
                    let sym = expr::coerce_symbol(&arena, &ctx, &item)?;
                    out.push(arena.intern_sym(RegionKind::Base, sym));
                }
            }
        }
        out
    };
    let status = py.detach(move || -> PyResult<zym_groebner::SolveStatus> {
        let arena = ctx.read()?;
        zym_groebner::solve_poly_system_expr(&arena, &ids, &var_ids).map_err(from_groebner)
    })?;
    let (ctx, _) = collect_shared(polys, "solve_system() equations")?;
    let solutions = match status {
        zym_groebner::SolveStatus::ZeroDimensional(sols) => sols,
        zym_groebner::SolveStatus::Inconsistent => Vec::new(),
        zym_groebner::SolveStatus::PositiveDimensional => {
            return Err(value("system has infinitely many solutions"))
        }
        zym_groebner::SolveStatus::Unsupported => {
            return Err(value("system is not triangularly solvable"))
        }
    };
    Python::attach(|py| {
        let mut out: Vec<Py<PyAny>> = Vec::with_capacity(solutions.len());
        for sol in solutions {
            let items: Vec<Py<PyAny>> = sol
                .into_iter()
                .map(|id| {
                    Bound::new(py, PyExpr::new(Arc::clone(&ctx), id)).map(|b| b.into_any().unbind())
                })
                .collect::<PyResult<_>>()?;
            out.push(PyTuple::new(py, items)?.into_any().unbind());
        }
        Ok(PyTuple::new(py, out)?.into_any().unbind())
    })
}

#[pymodule]
fn zym(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_class::<PyExpr>()?;
    m.add_class::<Context>()?;
    m.add_class::<context::Assuming>()?;
    m.add_class::<compiled::CompiledProgram>()?;
    m.add_class::<compiled::SweepSession>()?;
    m.add_class::<matrix::PyMatrix>()?;
    m.add_class::<matrix::PyIntMatrix>()?;

    m.add_function(wrap_pyfunction!(symbols, m)?)?;
    m.add_function(wrap_pyfunction!(parse, m)?)?;
    m.add_function(wrap_pyfunction!(parse_latex, m)?)?;
    m.add_function(wrap_pyfunction!(default_context, m)?)?;
    m.add_function(wrap_pyfunction!(simplify_batch, m)?)?;
    m.add_function(wrap_pyfunction!(groebner, m)?)?;
    m.add_function(wrap_pyfunction!(solve_system, m)?)?;
    m.add_function(wrap_pyfunction!(compiled::compile, m)?)?;
    m.add_function(wrap_pyfunction!(expr::parallel, m)?)?;
    m.add_function(wrap_pyfunction!(expr::py_float, m)?)?;
    m.add_function(wrap_pyfunction!(expr::py_rational, m)?)?;
    m.add_function(wrap_pyfunction!(expr::py_integer, m)?)?;

    // Common constants as expressions in the default context.
    let py = m.py();
    let ctx = context::global_state();
    {
        let arena = ctx.read()?;
        let consts = [
            ("pi", arena.pi()),
            ("E", arena.euler_e()),
            ("I", arena.imag_i()),
            ("oo", arena.infinity()),
        ];
        for (name, id) in consts {
            let obj = Bound::new(py, PyExpr::new(Arc::clone(&ctx), id))?;
            m.add(name, obj)?;
        }
    }
    // Silence the unused-import lints for helpers used by feature-gated paths.
    let _ = (PyList::empty(py), type_err(""));
    Ok(())
}
