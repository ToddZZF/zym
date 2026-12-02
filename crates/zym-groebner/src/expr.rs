//! Public `ExprId` bridge for the Gröbner engines.
//!
//! Every entry point runs in a thread-local private arena: input DAGs are
//! copied in, converted to `MPoly`/the internal sparse representation, and
//! only the final result is copied back into the caller's base region. Big
//! rational coefficients created during the computation therefore never touch
//! the caller's `base_big`, preserving the `base_big_delta == 0` invariant.

use std::collections::HashSet;

use zym_core::primes::pow_mod_u64;
use zym_core::{Arena, BigVal, Coeff8, ExprId, Op, RegionKind, SymbolId};
use zym_linalg::integer_mod_u64;
use zym_poly::ctx::Ordering as PolyOrdering;
use zym_poly::mpoly::MPoly;

use crate::buchberger::{eliminate, groebner_basis_fp, groebner_basis_q, normal_form};
use crate::fglm::is_zero_dimensional;
use crate::monomial::MonomialOrder;
use crate::poly::{FpField, Poly, QField};
use crate::solve::{solve_with_gens, SolveStatus};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroebnerError {
    NonPolynomial,
    SymbolNotAGenerator,
    CoefficientNotInvertible,
    ExponentTooLarge,
    CopyFailed,
    ModulusTooLarge,
}

/// Deterministically ordered symbols occurring in `roots`.
fn collect_symbols(arena: &Arena, roots: &[ExprId]) -> Vec<SymbolId> {
    let mut seen: HashSet<u32> = HashSet::new();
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
    let mut ids: Vec<SymbolId> = seen.into_iter().map(SymbolId).collect();
    ids.zym_stable_by(|a, b| arena.symbols.name(*a).cmp(arena.symbols.name(*b)));
    ids
}

fn copy_inputs(arena: &Arena, src: &Arena, polys: &[ExprId]) -> Result<Vec<ExprId>, GroebnerError> {
    polys
        .iter()
        .map(|&id| {
            arena
                .copy_expr_from(src, id, RegionKind::Base)
                .ok_or(GroebnerError::CopyFailed)
        })
        .collect()
}

fn generators(arena: &Arena, syms: &[SymbolId]) -> Vec<ExprId> {
    syms.iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect()
}

fn parse_q(
    arena: &Arena,
    roots: &[ExprId],
    gens: &[ExprId],
    order: MonomialOrder,
) -> Result<Vec<Poly<QField>>, GroebnerError> {
    let ctx_nvars = gens.len();
    let mut out = Vec::with_capacity(roots.len());
    for &root in roots {
        let m = MPoly::from_dag(arena, root, gens, PolyOrdering::Lex)
            .map_err(|_| GroebnerError::NonPolynomial)?;
        debug_assert_eq!(m.ctx.nvars, ctx_nvars);
        let mut vars = vec![0u64; ctx_nvars];
        let mut terms = Vec::with_capacity(m.len());
        for i in 0..m.len() {
            m.ctx.unpack(m.exps_of(i), &mut vars);
            let mut exps = Vec::with_capacity(ctx_nvars);
            for &v in vars.iter() {
                exps.push(u32::try_from(v).map_err(|_| GroebnerError::ExponentTooLarge)?);
            }
            terms.push((exps, m.coeff_of(i).to_bigval(arena.big_for(m.ctx.region))));
        }
        out.push(Poly::from_terms(ctx_nvars, order, QField, terms));
    }
    Ok(out)
}

fn parse_fp(
    arena: &Arena,
    roots: &[ExprId],
    gens: &[ExprId],
    order: MonomialOrder,
    p: u64,
) -> Result<Vec<Poly<FpField>>, GroebnerError> {
    let field = FpField::new(p);
    let nvars = gens.len();
    let mut out = Vec::with_capacity(roots.len());
    for &root in roots {
        let m = MPoly::from_dag(arena, root, gens, PolyOrdering::Lex)
            .map_err(|_| GroebnerError::NonPolynomial)?;
        let mut vars = vec![0u64; nvars];
        let mut terms = Vec::with_capacity(m.len());
        for i in 0..m.len() {
            m.ctx.unpack(m.exps_of(i), &mut vars);
            let mut exps = Vec::with_capacity(nvars);
            for &v in vars.iter() {
                exps.push(u32::try_from(v).map_err(|_| GroebnerError::ExponentTooLarge)?);
            }
            let c = m.coeff_of(i);
            let v = c.to_bigval(arena.big_of_coeff(c));
            let num = integer_mod_u64(&v.num, p);
            let den = integer_mod_u64(&v.den, p);
            if den == 0 {
                return Err(GroebnerError::CoefficientNotInvertible);
            }
            let coeff = if den == 1 {
                num
            } else {
                let inv = pow_mod_u64(den, p - 2, p);
                ((num as u128 * inv as u128) % p as u128) as u64
            };
            terms.push((exps, coeff));
        }
        out.push(Poly::from_terms(nvars, order, field.clone(), terms));
    }
    Ok(out)
}

fn coeff_to_expr(arena: &Arena, kind: RegionKind, c: &BigVal) -> ExprId {
    let c8 = Coeff8::demote(c.clone(), arena.big_for(kind));
    arena.intern_int(kind, c8)
}

fn poly_to_expr(arena: &Arena, kind: RegionKind, gens: &[ExprId], p: &Poly<QField>) -> ExprId {
    let mut terms: Vec<ExprId> = Vec::with_capacity(p.len());
    for t in p.terms.iter() {
        let mut factors: Vec<ExprId> = Vec::with_capacity(1 + gens.len());
        if !t.coeff.is_one() {
            factors.push(coeff_to_expr(arena, kind, &t.coeff));
        }
        for (j, &e) in t.exp.iter().enumerate() {
            if e == 0 {
                continue;
            }
            if e == 1 {
                factors.push(gens[j]);
            } else {
                let exp = arena.int(kind, e as i64);
                factors.push(arena.pow(kind, gens[j], exp));
            }
        }
        let term = if factors.is_empty() {
            arena.int(kind, 1)
        } else {
            arena.mul(kind, &factors)
        };
        terms.push(term);
    }
    if terms.is_empty() {
        ExprId::ZERO
    } else {
        arena.add(kind, &terms)
    }
}

fn fp_poly_to_expr(
    arena: &Arena,
    kind: RegionKind,
    gens: &[ExprId],
    p: &Poly<FpField>,
    modulus: u64,
) -> ExprId {
    let mut terms: Vec<ExprId> = Vec::with_capacity(p.len());
    for t in p.terms.iter() {
        let mut factors: Vec<ExprId> = Vec::with_capacity(1 + gens.len());
        if t.coeff != 1 {
            let c = BigVal::from_integer(malachite_nz::integer::Integer::from(t.coeff));
            factors.push(coeff_to_expr(arena, kind, &c));
        }
        for (j, &e) in t.exp.iter().enumerate() {
            if e == 0 {
                continue;
            }
            if e == 1 {
                factors.push(gens[j]);
            } else {
                let exp = arena.int(kind, e as i64);
                factors.push(arena.pow(kind, gens[j], exp));
            }
        }
        let term = if factors.is_empty() {
            arena.int(kind, 1)
        } else {
            arena.mul(kind, &factors)
        };
        terms.push(term);
    }
    let _ = modulus;
    if terms.is_empty() {
        ExprId::ZERO
    } else {
        arena.add(kind, &terms)
    }
}

fn setup_gens(
    arena: &Arena,
    polys: &[ExprId],
    vars: &[ExprId],
) -> Result<Vec<ExprId>, GroebnerError> {
    if vars.is_empty() {
        let syms = collect_symbols(arena, polys);
        if syms.is_empty() {
            // A constant-only system: use an internal dummy generator so
            // `MPolyCtx` can be constructed. No output term references it.
            let dummy = arena.symbol("__zym_groebner_dummy");
            return Ok(generators(arena, &[dummy]));
        }
        Ok(generators(arena, &syms))
    } else {
        vars.iter()
            .map(|&v| {
                if arena.op(v) != Op::Sym {
                    return Err(GroebnerError::SymbolNotAGenerator);
                }
                let payload = arena.node(v).payload;
                Ok(arena.intern_sym(RegionKind::Base, SymbolId(payload)))
            })
            .collect()
    }
}

fn copy_back(arena: &Arena, src: &Arena, ids: &[ExprId]) -> Result<Vec<ExprId>, GroebnerError> {
    ids.iter()
        .map(|&id| {
            arena
                .copy_expr_from(src, id, RegionKind::Base)
                .ok_or(GroebnerError::CopyFailed)
        })
        .collect()
}

/// Reduced Gröbner basis over `Q` for expressions in a set of symbols.
pub fn groebner_basis_expr(
    arena: &Arena,
    polys: &[ExprId],
    order: MonomialOrder,
) -> Result<Vec<ExprId>, GroebnerError> {
    groebner_basis_expr_with_vars(arena, polys, &[], order)
}

pub fn groebner_basis_expr_with_vars(
    arena: &Arena,
    polys: &[ExprId],
    vars: &[ExprId],
    order: MonomialOrder,
) -> Result<Vec<ExprId>, GroebnerError> {
    let pa = zym_core::private_arena();
    let priv_arena = pa.arena();
    let local = copy_inputs(priv_arena, arena, polys)?;
    let local_vars = copy_inputs(priv_arena, arena, vars)?;
    let gens = setup_gens(priv_arena, &local, &local_vars)?;
    let parsed = parse_q(priv_arena, &local, &gens, order)?;
    let gb = groebner_basis_q(&parsed);
    let exprs: Vec<ExprId> = gb
        .iter()
        .map(|p| poly_to_expr(priv_arena, RegionKind::Base, &gens, p))
        .collect();
    copy_back(arena, priv_arena, &exprs)
}

/// Reduced Gröbner basis over `F_p`.
pub fn groebner_basis_expr_fp(
    arena: &Arena,
    polys: &[ExprId],
    order: MonomialOrder,
    modulus: u64,
) -> Result<Vec<ExprId>, GroebnerError> {
    groebner_basis_expr_fp_with_vars(arena, polys, &[], order, modulus)
}

pub fn groebner_basis_expr_fp_with_vars(
    arena: &Arena,
    polys: &[ExprId],
    vars: &[ExprId],
    order: MonomialOrder,
    modulus: u64,
) -> Result<Vec<ExprId>, GroebnerError> {
    if modulus > i64::MAX as u64 {
        return Err(GroebnerError::ModulusTooLarge);
    }
    let pa = zym_core::private_arena();
    let priv_arena = pa.arena();
    let local = copy_inputs(priv_arena, arena, polys)?;
    let local_vars = copy_inputs(priv_arena, arena, vars)?;
    let gens = setup_gens(priv_arena, &local, &local_vars)?;
    let parsed = parse_fp(priv_arena, &local, &gens, order, modulus)?;
    let gb = groebner_basis_fp(&parsed);
    let exprs: Vec<ExprId> = gb
        .iter()
        .map(|p| fp_poly_to_expr(priv_arena, RegionKind::Base, &gens, p, modulus))
        .collect();
    copy_back(arena, priv_arena, &exprs)
}

/// Canonical normal form of `f` modulo the ideal generated by `basis`.
pub fn normal_form_expr(
    arena: &Arena,
    f: ExprId,
    basis: &[ExprId],
    order: MonomialOrder,
) -> Result<ExprId, GroebnerError> {
    let pa = zym_core::private_arena();
    let priv_arena = pa.arena();
    let mut all = vec![f];
    all.extend_from_slice(basis);
    let local = copy_inputs(priv_arena, arena, &all)?;
    let gens = setup_gens(priv_arena, &local, &[])?;
    let parsed = parse_q(priv_arena, &local, &gens, order)?;
    let gb = groebner_basis_q(&parsed[1..]);
    let r = normal_form(&parsed[0], &gb, order);
    let out = poly_to_expr(priv_arena, RegionKind::Base, &gens, &r);
    let copied = copy_back(arena, priv_arena, &[out])?;
    Ok(copied[0])
}

/// Ideal membership over `Q`.
pub fn ideal_membership_expr(
    arena: &Arena,
    f: ExprId,
    basis: &[ExprId],
    order: MonomialOrder,
) -> Result<bool, GroebnerError> {
    let r = normal_form_expr(arena, f, basis, order)?;
    Ok(r == ExprId::ZERO)
}

/// Elimination ideal via a block order; the eliminated variables are placed
/// first in `elim_vars`.
pub fn eliminate_expr(
    arena: &Arena,
    polys: &[ExprId],
    elim_vars: &[usize],
    order: MonomialOrder,
) -> Result<Vec<ExprId>, GroebnerError> {
    let pa = zym_core::private_arena();
    let priv_arena = pa.arena();
    let local = copy_inputs(priv_arena, arena, polys)?;
    let gens = setup_gens(priv_arena, &local, &[])?;
    let parsed = parse_q(priv_arena, &local, &gens, order)?;
    let eliminated = eliminate(&parsed, elim_vars);
    let exprs: Vec<ExprId> = eliminated
        .iter()
        .map(|p| poly_to_expr(priv_arena, RegionKind::Base, &gens, p))
        .collect();
    copy_back(arena, priv_arena, &exprs)
}

/// Solves a zero-dimensional system and copies the exact solution expressions
/// into the caller's base region.
pub fn solve_poly_system_expr(
    arena: &Arena,
    polys: &[ExprId],
    vars: &[ExprId],
) -> Result<SolveStatus, GroebnerError> {
    let pa = zym_core::private_arena();
    let priv_arena = pa.arena();
    let local = copy_inputs(priv_arena, arena, polys)?;
    let local_vars = copy_inputs(priv_arena, arena, vars)?;
    let gens = setup_gens(priv_arena, &local, &local_vars)?;
    let parsed = parse_q(priv_arena, &local, &gens, MonomialOrder::GRevLex)?;
    let status = solve_with_gens(&parsed, &gens, priv_arena);
    match status {
        SolveStatus::ZeroDimensional(solutions) => {
            let mut out = Vec::with_capacity(solutions.len());
            for sol in solutions {
                out.push(copy_back(arena, priv_arena, &sol)?);
            }
            Ok(SolveStatus::ZeroDimensional(out))
        }
        other => Ok(other),
    }
}

/// Re-export used by callers that want to check zero-dimensionality directly.
pub fn expr_ideal_is_zero_dimensional(
    arena: &Arena,
    polys: &[ExprId],
    order: MonomialOrder,
) -> Result<bool, GroebnerError> {
    let pa = zym_core::private_arena();
    let priv_arena = pa.arena();
    let local = copy_inputs(priv_arena, arena, polys)?;
    let gens = setup_gens(priv_arena, &local, &[])?;
    let parsed = parse_q(priv_arena, &local, &gens, order)?;
    let gb = groebner_basis_q(&parsed);
    Ok(is_zero_dimensional(&gb))
}

/// Internal helper used by the tests to check the arena-hygiene invariant.
pub fn solve_q_with_private_arena(
    arena: &Arena,
    polys: &[Poly<QField>],
    gens: &[ExprId],
) -> SolveStatus {
    solve_with_gens(polys, gens, arena)
}

use zym_core::sort::ZymSort;
