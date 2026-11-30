//! Python helpers behind `zym.sympy_compat.Poly`, `factor_list` and `roots`.
//!
//! These functions expose the existing exact `zym-poly` / `zym-factor`
//! machinery without adding new public engine concepts: coefficient extraction
//! and f64 numerical roots for `Poly`, and irreducible factorization with
//! multiplicities for `factor_list`.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyAny, PyList, PyTuple};
use zym_core::{ExprId, RegionKind, SymbolId};
use zym_poly::mpoly::MPoly;
use zym_poly::Ordering;

use crate::context::CtxState;
use crate::error::value;
use crate::expr::{expr_symbol, prepare, PyExpr};

fn expr_ctx(obj: &Bound<'_, PyAny>) -> Arc<CtxState> {
    if let Ok(expr) = obj.cast::<PyExpr>() {
        return Arc::clone(&expr.get().ctx);
    }
    crate::context::global_state()
}

fn collect_items<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Vec<Bound<'py, PyAny>>> {
    if let Ok(tuple) = obj.cast::<PyTuple>() {
        return Ok(tuple.iter().collect());
    }
    if let Ok(list) = obj.cast::<PyList>() {
        return Ok(list.iter().collect());
    }
    if let Ok(expr) = obj.cast::<PyExpr>() {
        return Ok(vec![expr.clone().into_any()]);
    }
    // A plain iterable of generators.
    obj.try_iter()?.collect()
}

fn extract_poly(arena: &zym_core::Arena, expr: ExprId, gens: &[SymbolId]) -> PyResult<MPoly> {
    let expanded = zym_rules::expand(arena, expr);
    let gens: Vec<ExprId> = gens
        .iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect();
    MPoly::from_dag(arena, expanded, &gens, Ordering::Lex)
        .map_err(|err| value(format!("not a polynomial in the given generators: {err:?}")))
}

/// Coefficients of a polynomial in `var` whose coefficients may themselves be
/// *symbolic* (`a*x^2 + b*x + c`).
///
/// Every other free symbol is promoted to a generator, so the numeric `MPoly`
/// engine can extract the polynomial in `var`, and each coefficient is rebuilt
/// as a DAG expression in the remaining generators.
fn symbolic_univariate_coeffs(
    arena: &zym_core::Arena,
    expr: ExprId,
    var: SymbolId,
) -> PyResult<Vec<ExprId>> {
    let expanded = zym_rules::expand(arena, expr);
    if expanded == ExprId::ZERO {
        // The zero polynomial has no coefficients (SymPy reports `[0]`; the
        // Python `Poly` wrapper fills that in).
        return Ok(Vec::new());
    }
    let mut symbols = zym_rules::collect_symbols(arena, &[expanded]);
    if !symbols.contains(&var) {
        // Degree 0 in `var`; still require a polynomial in the other symbols.
        let gens: Vec<ExprId> = symbols
            .iter()
            .map(|&symbol| arena.intern_sym(RegionKind::Base, symbol))
            .collect();
        if !gens.is_empty() {
            MPoly::from_dag(arena, expanded, &gens, Ordering::Lex).map_err(|err| {
                value(format!("not a polynomial in the given generators: {err:?}"))
            })?;
        }
        return Ok(vec![expanded]);
    }
    symbols.retain(|&symbol| symbol != var);
    symbols.sort_by_key(|symbol| symbol.0);
    let mut gens: Vec<ExprId> = Vec::with_capacity(symbols.len() + 1);
    gens.push(arena.intern_sym(RegionKind::Base, var));
    for symbol in symbols {
        gens.push(arena.intern_sym(RegionKind::Base, symbol));
    }
    let poly = MPoly::from_dag(arena, expanded, &gens, Ordering::Lex)
        .map_err(|err| value(format!("not a polynomial in the given generators: {err:?}")))?;
    if poly.is_empty() {
        return Ok(Vec::new());
    }
    let mut max_exp = 0usize;
    for i in 0..poly.len() {
        let mut vars = vec![0u64; poly.ctx.nvars];
        poly.ctx.unpack(poly.exps_of(i), &mut vars);
        max_exp = max_exp.max(vars[0] as usize);
    }
    if max_exp > 512 {
        return Err(value("polynomial degree exceeds the extraction limit"));
    }
    let mut coeffs = vec![ExprId::ZERO; max_exp + 1];
    for i in 0..poly.len() {
        let mut vars = vec![0u64; poly.ctx.nvars];
        poly.ctx.unpack(poly.exps_of(i), &mut vars);
        let exp = vars[0] as usize;
        let mut factors: Vec<ExprId> = Vec::new();
        let constant = arena.intern_int(RegionKind::Base, poly.coeff_of(i));
        factors.push(constant);
        for (index, &power) in vars.iter().enumerate().skip(1) {
            if power == 0 {
                continue;
            }
            let exponent = arena.int(RegionKind::Base, power as i64);
            factors.push(arena.pow(RegionKind::Base, gens[index], exponent));
        }
        let term = arena.mul(RegionKind::Base, &factors);
        coeffs[exp] = arena.add(RegionKind::Base, &[coeffs[exp], term]);
    }
    // SymPy's `all_coeffs()` is highest degree first.
    coeffs.reverse();
    Ok(coeffs)
}

fn univariate_coeffs(arena: &zym_core::Arena, poly: &MPoly) -> PyResult<Vec<ExprId>> {
    let mut max_exp = 0usize;
    for i in 0..poly.len() {
        let mut vars = vec![0u64; poly.ctx.nvars];
        poly.ctx.unpack(poly.exps_of(i), &mut vars);
        max_exp = max_exp.max(vars[0] as usize);
    }
    if max_exp > 512 {
        return Err(value("polynomial degree exceeds the extraction limit"));
    }
    let mut coeffs = vec![ExprId::ZERO; max_exp + 1];
    for i in 0..poly.len() {
        let mut vars = vec![0u64; poly.ctx.nvars];
        poly.ctx.unpack(poly.exps_of(i), &mut vars);
        let exp = vars[0] as usize;
        coeffs[exp] = arena.intern_int(RegionKind::Base, poly.coeff_of(i));
    }
    // SymPy's `all_coeffs()` is highest degree first.
    coeffs.reverse();
    Ok(coeffs)
}

/// `(coeffs_high_to_low, degree)` for a univariate polynomial.
#[pyfunction]
#[pyo3(name = "_poly_all_coeffs")]
pub fn poly_all_coeffs(
    expr: &Bound<'_, PyAny>,
    gens: &Bound<'_, PyAny>,
) -> PyResult<(Vec<PyExpr>, usize)> {
    let ctx = expr_ctx(expr);
    let expr_pending = prepare(&ctx, expr)?;
    let gen_objects = collect_items(gens)?;
    if gen_objects.len() != 1 {
        return Err(value("Poly currently requires exactly one generator"));
    }
    let gen_pending = prepare(&ctx, &gen_objects[0])?;
    let (ids, degree) = {
        let arena = ctx.read()?;
        let id = expr_pending.mount(&arena)?;
        let gen_expr = gen_pending.mount(&arena)?;
        let sym = expr_symbol(&arena, gen_expr)?;
        let coeffs = symbolic_univariate_coeffs(&arena, id, sym)?;
        let degree = coeffs.len().saturating_sub(1);
        (coeffs, degree)
    };
    Ok((
        ids.into_iter()
            .map(|id| PyExpr::new(Arc::clone(&ctx), id))
            .collect(),
        degree,
    ))
}

/// `(coeffs_high_to_low, gens, degree)` — SymPy's `_poly_extract` contract.
#[pyfunction]
#[pyo3(name = "_poly_extract")]
pub fn poly_extract(
    expr: &Bound<'_, PyAny>,
    gens: &Bound<'_, PyAny>,
) -> PyResult<(Vec<PyExpr>, Py<PyAny>, usize)> {
    let (coeffs, degree) = poly_all_coeffs(expr, gens)?;
    Ok((coeffs, gens.clone().into_any().unbind(), degree))
}

/// `(re, im)` f64 numerical roots of a univariate polynomial.
#[pyfunction]
#[pyo3(name = "_poly_nroots")]
pub fn poly_nroots(expr: &Bound<'_, PyAny>, gens: &Bound<'_, PyAny>) -> PyResult<Vec<(f64, f64)>> {
    let ctx = expr_ctx(expr);
    let expr_pending = prepare(&ctx, expr)?;
    let gen_objects = collect_items(gens)?;
    if gen_objects.len() != 1 {
        return Err(value("Poly currently requires exactly one generator"));
    }
    let gen_pending = prepare(&ctx, &gen_objects[0])?;
    let arena = ctx.read()?;
    let id = expr_pending.mount(&arena)?;
    let gen_expr = gen_pending.mount(&arena)?;
    let sym = expr_symbol(&arena, gen_expr)?;
    let poly = extract_poly(&arena, id, &[sym])?;
    if poly.is_empty() {
        return Ok(Vec::new());
    }
    let degree = univariate_coeffs(&arena, &poly)?.len() - 1;
    if degree > 15 {
        return Err(value(
            "nroots() supports degree <= 15 at f64 precision (Step 2 adds arbitrary precision)",
        ));
    }
    Ok(zym_poly::roots::numerical_roots(&poly, 0, &arena)
        .into_iter()
        .map(|root| (root[0], root[1]))
        .collect())
}

/// Exact irreducible factorization `(unit, [(factor, multiplicity), ...])`.
#[pyfunction]
#[pyo3(name = "_factor_list")]
pub fn factor_list(expr: &Bound<'_, PyAny>) -> PyResult<(PyExpr, Vec<(PyExpr, usize)>)> {
    let ctx = expr_ctx(expr);
    let pending = prepare(&ctx, expr)?;
    let (unit, factors) = {
        let arena = ctx.read()?;
        let id = pending.mount(&arena)?;
        let id = zym_rules::expand(&arena, id);
        let symbols = zym_rules::collect_symbols(&arena, &[id]);
        if symbols.is_empty() {
            (id, Vec::new())
        } else {
            let gens: Vec<ExprId> = symbols
                .iter()
                .map(|&sym| arena.intern_sym(RegionKind::Base, sym))
                .collect();
            let poly = MPoly::from_dag(&arena, id, &gens, Ordering::Lex)
                .map_err(|err| value(format!("factor_list() needs a polynomial: {err:?}")))?;
            if poly.is_empty() {
                (ExprId::ZERO, Vec::new())
            } else {
                let factored = zym_factor::factor_multivariate_z(&poly, &arena);
                let unit = arena.intern_int(RegionKind::Base, factored.unit);
                let factors: Vec<(ExprId, usize)> = factored
                    .factors
                    .iter()
                    .filter(|(_, multiplicity)| *multiplicity > 0)
                    .map(|(factor, multiplicity)| {
                        (
                            factor.to_dag(&arena, RegionKind::Base, &gens),
                            *multiplicity as usize,
                        )
                    })
                    .collect();
                (unit, factors)
            }
        }
    };
    Ok((
        PyExpr::new(Arc::clone(&ctx), unit),
        factors
            .into_iter()
            .map(|(factor, multiplicity)| (PyExpr::new(Arc::clone(&ctx), factor), multiplicity))
            .collect(),
    ))
}
