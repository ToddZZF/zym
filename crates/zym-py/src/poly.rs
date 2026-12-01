//! Python helpers behind `zym.sympy_compat.Poly`, `factor_list` and `roots`.
//!
//! These functions expose the existing exact `zym-poly` / `zym-factor`
//! machinery without adding new public engine concepts: coefficient extraction
//! and f64 numerical roots for `Poly`, and irreducible factorization with
//! multiplicities for `factor_list`.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyAny, PyList, PyTuple};
use zym_core::mp::{BigComplex, BigFloat};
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

fn is_var(arena: &zym_core::Arena, id: ExprId, var: SymbolId) -> bool {
    arena.op(id) == zym_core::Op::Sym && arena.node(id).payload == var.0
}

fn var_power(arena: &zym_core::Arena, id: ExprId, var: SymbolId) -> Option<u64> {
    if is_var(arena, id, var) {
        return Some(1);
    }
    if arena.op(id) != zym_core::Op::Pow {
        return None;
    }
    let children = arena.children_of(id);
    if children.len() != 2 || !is_var(arena, children[0], var) {
        return None;
    }
    let coeff = arena.coeff_of(children[1])?;
    let kind = if children[1].is_scratch() {
        RegionKind::Scratch
    } else {
        RegionKind::Base
    };
    let exponent = arena.coeff_to_i64(kind, coeff)?;
    u64::try_from(exponent).ok()
}

/// Coefficient/power split that tolerates complex (non-rational) coefficients
/// such as `I` or `pi`.
fn term_coeff_power(arena: &zym_core::Arena, term: ExprId, var: SymbolId) -> Option<(u64, ExprId)> {
    if term == ExprId::ZERO {
        return Some((0, ExprId::ZERO));
    }
    let factors: Vec<ExprId> = if arena.op(term) == zym_core::Op::Mul {
        arena.children_of(term).to_vec()
    } else {
        vec![term]
    };
    let mut power = 0u64;
    let mut rest: Vec<ExprId> = Vec::new();
    for factor in factors {
        if let Some(k) = var_power(arena, factor, var) {
            power = power.checked_add(k)?;
            if power > 512 {
                return None;
            }
            continue;
        }
        if zym_rules::free_symbols(arena, factor).contains(&var) {
            return None;
        }
        rest.push(factor);
    }
    let coeff = if rest.is_empty() {
        arena.intern_int(RegionKind::Base, zym_core::Coeff8::ONE)
    } else {
        arena.mul(RegionKind::Base, &rest)
    };
    Some((power, coeff))
}

/// Complex-coefficient univariate extraction (falls back from `MPoly`).
fn complex_univariate_coeffs(
    arena: &zym_core::Arena,
    expr: ExprId,
    var: SymbolId,
) -> PyResult<Vec<ExprId>> {
    let expanded = zym_rules::expand(arena, expr);
    if expanded == ExprId::ZERO {
        return Ok(Vec::new());
    }
    let terms: Vec<ExprId> = if arena.op(expanded) == zym_core::Op::Add {
        arena.children_of(expanded).to_vec()
    } else {
        vec![expanded]
    };
    let mut max_exp = 0u64;
    let mut split = Vec::with_capacity(terms.len());
    for term in terms {
        let Some((power, coeff)) = term_coeff_power(arena, term, var) else {
            return Err(value("not a polynomial in the given generator"));
        };
        max_exp = max_exp.max(power);
        split.push((power as usize, coeff));
    }
    if max_exp > 512 {
        return Err(value("polynomial degree exceeds the extraction limit"));
    }
    let mut coeffs = vec![ExprId::ZERO; max_exp as usize + 1];
    for (power, coeff) in split {
        coeffs[power] = arena.add(RegionKind::Base, &[coeffs[power], coeff]);
    }
    coeffs.reverse();
    Ok(coeffs)
}

fn all_univariate_coeffs(
    arena: &zym_core::Arena,
    expr: ExprId,
    var: SymbolId,
) -> PyResult<Vec<ExprId>> {
    match symbolic_univariate_coeffs(arena, expr, var) {
        Ok(coeffs) => Ok(coeffs),
        Err(_) => complex_univariate_coeffs(arena, expr, var),
    }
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
        let coeffs = all_univariate_coeffs(&arena, id, sym)?;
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

fn expr_to_bigcomplex(arena: &zym_core::Arena, id: ExprId, prec: u32) -> Option<BigComplex> {
    match arena.op(id) {
        zym_core::Op::Zero => Some(BigComplex::zero(prec)),
        zym_core::Op::Int | zym_core::Op::Rat => {
            let c = arena.coeff_of(id)?;
            Some(BigComplex::from_real(BigFloat::from_coeff8(
                c,
                arena.big_of_coeff(c),
                prec,
            )))
        }
        zym_core::Op::Add => {
            let mut sum = BigComplex::zero(prec);
            for &child in arena.children_of(id) {
                sum = sum.add(&expr_to_bigcomplex(arena, child, prec)?, prec);
            }
            Some(sum)
        }
        zym_core::Op::Mul => {
            let mut product = BigComplex::one(prec);
            for &child in arena.children_of(id) {
                product = product.mul(&expr_to_bigcomplex(arena, child, prec)?, prec);
            }
            Some(product)
        }
        zym_core::Op::Pow => {
            let children = arena.children_of(id);
            if children.len() != 2 {
                return None;
            }
            let base = expr_to_bigcomplex(arena, children[0], prec)?;
            let exponent = expr_to_bigcomplex(arena, children[1], prec)?;
            Some(base.pow(&exponent, prec))
        }
        zym_core::Op::Ext => {
            let ext = arena.ext_of(id)?;
            match ext.kind {
                zym_core::ExtKind::BigFloat => {
                    Some(BigComplex::from_real(arena.bigfloat_of(id)?.round(prec)))
                }
                zym_core::ExtKind::Float => Some(BigComplex::from_real(BigFloat::from_f64(
                    f64::from_bits(ext.aux_u64()),
                    prec,
                ))),
                zym_core::ExtKind::Complex => {
                    let children = arena.children_of(id);
                    if children.len() != 2 {
                        return None;
                    }
                    let re = expr_to_bigcomplex(arena, children[0], prec)?;
                    let im = expr_to_bigcomplex(arena, children[1], prec)?;
                    Some(BigComplex::new(re.re, im.re))
                }
                zym_core::ExtKind::Const => match zym_core::ConstId::from_u16(ext.sub)? {
                    zym_core::ConstId::I => Some(BigComplex::i(prec)),
                    zym_core::ConstId::Pi => Some(BigComplex::from_real(zym_core::mp::pi(prec))),
                    zym_core::ConstId::E => {
                        Some(BigComplex::from_real(zym_core::mp::euler_e(prec)))
                    }
                    zym_core::ConstId::Infinity => Some(BigComplex {
                        re: BigFloat::infinity(prec),
                        im: BigFloat::zero(prec),
                    }),
                    zym_core::ConstId::NegInfinity => Some(BigComplex {
                        re: BigFloat::neg_infinity(prec),
                        im: BigFloat::zero(prec),
                    }),
                    _ => None,
                },
                _ => None,
            }
        }
        _ => None,
    }
}

/// Arbitrary-precision numerical roots for `Poly.nroots(n>15)`.
#[pyfunction]
#[pyo3(name = "_poly_nroots_mp", signature = (expr, gens, dps, maxsteps=100, cleanup=true))]
pub fn poly_nroots_mp(
    expr: &Bound<'_, PyAny>,
    gens: &Bound<'_, PyAny>,
    dps: u32,
    maxsteps: u32,
    cleanup: bool,
) -> PyResult<Vec<PyExpr>> {
    let ctx = expr_ctx(expr);
    let expr_pending = prepare(&ctx, expr)?;
    let gen_objects = collect_items(gens)?;
    if gen_objects.len() != 1 {
        return Err(value("Poly currently requires exactly one generator"));
    }
    let gen_pending = prepare(&ctx, &gen_objects[0])?;
    let out = {
        let arena = ctx.read()?;
        let id = expr_pending.mount(&arena)?;
        let gen_expr = gen_pending.mount(&arena)?;
        let sym = expr_symbol(&arena, gen_expr)?;
        let coeffs = all_univariate_coeffs(&arena, id, sym)?;
        if coeffs.is_empty() {
            return Ok(Vec::new());
        }
        let work_prec = zym_core::dps_to_prec(dps.max(40)).saturating_add(64);
        let root_prec = zym_core::dps_to_prec(dps.max(1));
        let mut evaluated = Vec::with_capacity(coeffs.len());
        for coeff in coeffs {
            let evaluated_id =
                zym_core::evalf_mp(&arena, RegionKind::Base, coeff, work_prec, false);
            if !zym_rules::free_symbols(&arena, evaluated_id).is_empty() {
                return Err(value(
                    "nroots() needs constant coefficients (free symbols remain)",
                ));
            }
            let complex = expr_to_bigcomplex(&arena, evaluated_id, work_prec)
                .ok_or_else(|| value("nroots() could not evaluate a coefficient"))?;
            evaluated.push(complex);
        }
        let roots = zym_poly::numerical_roots_mp_coeffs(
            &evaluated,
            root_prec,
            maxsteps.max(1) as usize,
            cleanup,
        )
        .map_err(|e| value(format!("nroots() failed: {e:?}")))?;
        let mut ids = Vec::with_capacity(roots.len());
        for root in roots {
            if root.im.is_zero() {
                if root.re.is_zero() {
                    ids.push(ExprId::ZERO);
                } else {
                    ids.push(arena.bigfloat(RegionKind::Base, root.re));
                }
            } else {
                let re = arena.bigfloat(RegionKind::Base, root.re);
                let im = arena.bigfloat(RegionKind::Base, root.im);
                ids.push(arena.complex_from_parts(RegionKind::Base, re, im));
            }
        }
        ids
    };
    Ok(out
        .into_iter()
        .map(|id| PyExpr::new(Arc::clone(&ctx), id))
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
