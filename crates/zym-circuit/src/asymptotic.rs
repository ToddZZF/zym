//! Asymptotic dominant-term truncation.
//!
//! [`asymptotic_dominant`] grades every additive monomial of `H = N / D` by
//! its exact weighted degree under the scaling `p_i -> eps^(w_i) * p_i`
//! (`eps -> 0`) and keeps only the leading order (or the leading order plus
//! the first `order_keep` corrections).
//!
//! The computation is a single `MPoly` pass over the already-flat rational
//! split: no `series` expansion and no per-term symbol walk happens, so a
//! 50–500 term expression is processed in microseconds.

use std::collections::{HashMap, HashSet};

use zym_core::{Arena, ExprId, Op, RegionKind, SymbolId};
use zym_poly::{MPoly, Ordering};

use crate::sag::{count_ops, estimate_expanded_terms, MAX_TERMS};
use crate::CircuitError;

/// A maximal non-polynomial node treated as an independent indeterminate.
fn is_opaque_atom(arena: &Arena, id: ExprId) -> bool {
    match arena.op(id) {
        Op::Fun | Op::Ext => true,
        Op::Pow => {
            let children = arena.children_of(id);
            children.len() != 2 || int_exponent(arena, children[1]).is_none()
        }
        _ => false,
    }
}

fn int_exponent(arena: &Arena, id: ExprId) -> Option<i64> {
    let coeff = arena.coeff_of(id)?;
    let kind = if id.is_scratch() {
        RegionKind::Scratch
    } else {
        RegionKind::Base
    };
    arena.coeff_to_i64(kind, coeff)
}

fn generator_list(arena: &Arena, roots: &[ExprId]) -> (Vec<ExprId>, usize) {
    let symbols = zym_rules::collect_symbols(arena, roots);
    let mut atoms: Vec<ExprId> = Vec::new();
    let mut seen: HashSet<ExprId> = HashSet::new();
    let mut stack: Vec<ExprId> = roots.to_vec();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if is_opaque_atom(arena, id) {
            atoms.push(id);
            continue;
        }
        if !arena.node(id).is_leaf() {
            stack.extend(arena.children_of(id).iter().copied());
        }
    }
    atoms.sort_unstable_by_key(|id| id.0);
    atoms.dedup();
    let mut gens: Vec<ExprId> = symbols
        .iter()
        .map(|&sym| arena.intern_sym(RegionKind::Base, sym))
        .collect();
    let symbol_count = gens.len();
    gens.extend(atoms);
    (gens, symbol_count)
}

fn map_poly_error(e: zym_poly::PolyError) -> CircuitError {
    match e {
        zym_poly::PolyError::ExponentTooLarge => CircuitError::CapacityExceeded,
        _ => CircuitError::Unsupported(
            "asymptotic truncation needs a rational expression polynomial in its atoms".into(),
        ),
    }
}

/// Exact weighted degree of every monomial of `poly`.
fn monomial_weights(poly: &MPoly, gen_weight: &[i64]) -> Vec<i64> {
    let mut vars = vec![0u64; poly.ctx.nvars];
    let mut out = Vec::with_capacity(poly.len());
    for i in 0..poly.len() {
        poly.ctx.unpack(poly.exps_of(i), &mut vars);
        let mut weight = 0i64;
        for (j, &exp) in vars.iter().enumerate() {
            if exp != 0 {
                let exp = i64::try_from(exp).unwrap_or(i64::MAX);
                weight = weight.saturating_add(exp.saturating_mul(gen_weight[j]));
            }
        }
        out.push(weight);
    }
    out
}

fn surviving_terms(
    poly: &MPoly,
    weights: &[i64],
    threshold: i64,
    budget: usize,
) -> Result<Vec<bool>, CircuitError> {
    let mut keep = Vec::with_capacity(poly.len());
    let mut kept = 0usize;
    for &weight in weights {
        let alive = weight <= threshold;
        kept += alive as usize;
        keep.push(alive);
    }
    if kept == 0 {
        return Err(CircuitError::Singular);
    }
    if kept > budget {
        return Err(CircuitError::CapacityExceeded);
    }
    Ok(keep)
}

fn rebuild_poly(arena: &Arena, poly: &MPoly, keep: &[bool], gens: &[ExprId]) -> ExprId {
    let mut vars = vec![0u64; poly.ctx.nvars];
    let mut terms: Vec<ExprId> = Vec::new();
    for i in 0..poly.len() {
        if !keep.get(i).copied().unwrap_or(false) {
            continue;
        }
        poly.ctx.unpack(poly.exps_of(i), &mut vars);
        let coeff = poly.coeff_of(i);
        let mut factors: Vec<ExprId> = Vec::new();
        if !arena.coeff_is_one(RegionKind::Base, coeff) {
            factors.push(arena.intern_int(RegionKind::Base, coeff));
        }
        for (j, &exp) in vars.iter().enumerate() {
            if exp == 0 {
                continue;
            }
            let base = gens[j];
            if exp == 1 {
                factors.push(base);
            } else {
                let exponent = i64::try_from(exp).unwrap_or(i64::MAX);
                let exponent = arena.int(RegionKind::Base, exponent);
                factors.push(arena.pow(RegionKind::Base, base, exponent));
            }
        }
        terms.push(arena.mul(RegionKind::Base, &factors));
    }
    arena.add(RegionKind::Base, &terms)
}

/// Keeps the dominant asymptotic order of `expr` under the scaling
/// `p_i -> eps^(weight_i) * p_i` as `eps -> 0`.
///
/// * Positive weight = small parameter (`C_gd: 1`, `g_ds: 1`).
/// * Negative weight = large parameter (`A_0: -1`, `r_o: -1`, `gm: -1`).
/// * Symbols omitted from `weights` have weight `0`.
///
/// `order_keep == 0` keeps exactly the leading order of `N` and `D`;
/// `order_keep == k` keeps every term whose weighted degree is within `k` of
/// the respective minimum.
pub fn asymptotic_dominant(
    arena: &Arena,
    expr: ExprId,
    weights: &[(SymbolId, i32)],
    order_keep: u32,
    fold_parallel_out: bool,
) -> Result<ExprId, CircuitError> {
    count_ops(arena, expr)?;
    let estimate = estimate_expanded_terms(arena, expr, MAX_TERMS as u64);
    if estimate >= MAX_TERMS as u64 {
        return Err(CircuitError::CapacityExceeded);
    }
    let input = if arena.meta(expr).feat_mask & zym_core::FeatFlags::HAS_PARALLEL != 0 {
        zym_rules::expand_parallel_ref(arena, expr)
    } else {
        expr
    };
    let (num, den) = zym_rules::as_numer_denom_flat(arena, input);
    if den == ExprId::ZERO {
        return Err(CircuitError::Singular);
    }
    if num == ExprId::ZERO {
        return Ok(ExprId::ZERO);
    }

    let (gens, symbol_count) = generator_list(arena, &[num, den]);
    let weight_map: HashMap<SymbolId, i32> = weights.iter().copied().collect();
    let symbols = zym_rules::collect_symbols(arena, &[num, den]);
    let mut gen_weight = vec![0i64; gens.len()];
    for (i, &sym) in symbols.iter().enumerate() {
        if i < symbol_count {
            gen_weight[i] = weight_map.get(&sym).copied().unwrap_or(0) as i64;
        }
    }

    let pnum = MPoly::from_dag_atoms_in(arena, RegionKind::Base, num, &gens, Ordering::Lex)
        .map_err(map_poly_error)?;
    let pden = MPoly::from_dag_atoms_in(arena, RegionKind::Base, den, &gens, Ordering::Lex)
        .map_err(map_poly_error)?;
    if pnum.len() > MAX_TERMS || pden.len() > MAX_TERMS {
        return Err(CircuitError::CapacityExceeded);
    }
    let wn = monomial_weights(&pnum, &gen_weight);
    let wd = monomial_weights(&pden, &gen_weight);
    let n_min = wn.iter().copied().min().unwrap_or(0);
    let d_min = wd.iter().copied().min().unwrap_or(0);
    let keep_n = surviving_terms(
        &pnum,
        &wn,
        n_min.saturating_add(order_keep as i64),
        MAX_TERMS,
    )?;
    let keep_d = surviving_terms(
        &pden,
        &wd,
        d_min.saturating_add(order_keep as i64),
        MAX_TERMS,
    )?;

    let n_out = rebuild_poly(arena, &pnum, &keep_n, &gens);
    let d_out = rebuild_poly(arena, &pden, &keep_d, &gens);
    if d_out == ExprId::ZERO {
        return Err(CircuitError::Singular);
    }
    if n_out == ExprId::ZERO {
        return Ok(ExprId::ZERO);
    }
    let raw = if d_out == ExprId::ONE {
        n_out
    } else {
        let inv = arena.pow(RegionKind::Base, d_out, arena.int(RegionKind::Base, -1));
        arena.mul(RegionKind::Base, &[n_out, inv])
    };
    let normal = zym_rules::rat_normal(arena, raw);
    let out = if fold_parallel_out {
        zym_rules::fold_parallel_ref(arena, normal)
    } else {
        normal
    };
    Ok(out)
}
