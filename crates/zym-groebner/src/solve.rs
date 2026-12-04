//! Zero-dimensional polynomial-system solving via FGLM and triangular
//! back-substitution.
//!
//! The pipeline is: `GRevLex` reduced basis → zero-dimensionality check →
//! FGLM to `Lex` → triangular solve of the reduced `Lex` basis. Univariate
//! polynomials with rational coefficients are factored by `zym-factor`; linear
//! and quadratic equations with symbolic coefficients use exact expression
//! arithmetic.

use std::collections::BTreeMap;

use malachite_nz::integer::Integer;
use zym_core::{Arena, BigVal, Coeff8, ExprId, Op, RegionKind};
use zym_factor::roots::{roots_with_gens, PolyRoot};
use zym_poly::ctx::{MPolyCtx, Ordering as PolyOrdering};
use zym_poly::mpoly::MPoly;

use crate::fglm::{fglm, FglmError};
use crate::monomial::{self as mono, MonomialOrder};
use crate::poly::{Poly, QField};

/// Structured outcome of [`solve_polynomial_system`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SolveStatus {
    /// The ideal is the whole ring (`1` is in the Gröbner basis).
    Inconsistent,
    /// The ideal is not zero-dimensional; there are infinitely many solutions.
    PositiveDimensional,
    /// Exact solution vectors, one entry per variable.
    ZeroDimensional(Vec<Vec<ExprId>>),
    /// The ideal is zero-dimensional but its reduced `Lex` basis is not in the
    /// triangular shape this solver can back-substitute.
    Unsupported,
}

fn reorder(p: &Poly<QField>, order: MonomialOrder) -> Poly<QField> {
    Poly::from_terms(
        p.nvars,
        order,
        p.field.clone(),
        p.terms
            .iter()
            .map(|t| (t.exp.clone(), t.coeff.clone()))
            .collect(),
    )
}

fn coeff_expr(arena: &Arena, kind: RegionKind, c: &BigVal) -> ExprId {
    let c8 = Coeff8::demote(c.clone(), arena.big_for(kind));
    arena.intern_int(kind, c8)
}

/// Converts an expression built from rational constants to an exact rational.
fn expr_rational(arena: &Arena, id: ExprId) -> Option<BigVal> {
    let mut memo: std::collections::HashMap<ExprId, BigVal> = std::collections::HashMap::new();
    for item in arena.post_order(id) {
        let (cur, _) = item.ok()?;
        if memo.contains_key(&cur) {
            continue;
        }
        let big = &arena.base_big;
        let value = match arena.op(cur) {
            Op::Zero => BigVal::zero(),
            Op::Int | Op::Rat => {
                let c = arena.coeff_of(cur)?;
                c.to_bigval(arena.big_of_coeff(c))
            }
            Op::Sym | Op::Fun | Op::Ext => return None,
            Op::Add => {
                let mut acc = BigVal::zero();
                for &c in arena.children_of(cur) {
                    acc = acc.add_borrowed(memo.get(&c)?);
                }
                acc
            }
            Op::Mul => {
                let mut acc = BigVal::one();
                for &c in arena.children_of(cur) {
                    acc = acc.mul_borrowed(memo.get(&c)?);
                }
                acc
            }
            Op::Pow => {
                let ch = arena.children_of(cur);
                if ch.len() != 2 {
                    return None;
                }
                let base = memo.get(&ch[0])?;
                let exp = expr_rational(arena, ch[1])?;
                if !exp.is_integer() {
                    return None;
                }
                let e = exp.to_i64_checked()?;
                if e.unsigned_abs() > 64 {
                    return None;
                }
                let mut acc = BigVal::one();
                for _ in 0..e.unsigned_abs() {
                    acc = acc.mul_borrowed(base);
                }
                if e < 0 {
                    acc = BigVal::one().div(&acc)?;
                }
                acc
            }
        };
        let _ = big;
        memo.insert(cur, value);
    }
    memo.get(&id).cloned()
}

fn neg_expr(arena: &Arena, kind: RegionKind, e: ExprId) -> ExprId {
    if let Some(c) = arena.coeff_of(e) {
        let n = c.neg(arena.big_for(kind));
        arena.intern_int(kind, n)
    } else {
        arena.neg(kind, e)
    }
}

fn div_expr(arena: &Arena, kind: RegionKind, num: ExprId, den: ExprId) -> ExprId {
    if den == ExprId::ONE {
        return num;
    }
    let inv = arena.pow(kind, den, arena.int(kind, -1));
    arena.mul(kind, &[num, inv])
}

fn sqrt_expr(arena: &Arena, kind: RegionKind, arg: ExprId) -> ExprId {
    arena.pow(kind, arg, arena.rat(kind, 1, 2))
}

/// Solves `a*x + b = 0` / `a*x^2 + b*x + c = 0` exactly over expressions.
fn solve_univariate_expr(
    arena: &Arena,
    kind: RegionKind,
    coeffs: &BTreeMap<u32, ExprId>,
    var: usize,
    gens: &[ExprId],
) -> Option<Vec<ExprId>> {
    let mut dense: Vec<ExprId> = Vec::new();
    for (&e, &c) in coeffs.iter() {
        if c == ExprId::ZERO {
            continue;
        }
        let idx = e as usize;
        if dense.len() <= idx {
            dense.resize(idx + 1, ExprId::ZERO);
        }
        dense[idx] = c;
    }
    while dense.last().copied() == Some(ExprId::ZERO) {
        dense.pop();
    }
    let deg = dense.len().checked_sub(1)?;
    let _ = (var, gens);
    match deg {
        0 => Some(Vec::new()),
        1 => {
            let c0 = dense[0];
            let c1 = dense[1];
            let root = div_expr(arena, kind, neg_expr(arena, kind, c0), c1);
            Some(vec![root])
        }
        2 => {
            let c = dense[0];
            let b = dense[1];
            let a = dense[2];
            let four_ac = arena.mul(kind, &[arena.int(kind, 4), a, c]);
            let disc = arena.sub(kind, arena.mul(kind, &[b, b]), four_ac);
            let sq = sqrt_expr(arena, kind, disc);
            let two_a = arena.mul(kind, &[arena.int(kind, 2), a]);
            let nb = neg_expr(arena, kind, b);
            let r1 = div_expr(arena, kind, arena.add(kind, &[nb, sq]), two_a);
            if disc == ExprId::ZERO {
                Some(vec![r1])
            } else {
                let r2 = div_expr(arena, kind, arena.sub(kind, nb, sq), two_a);
                Some(vec![r1, r2])
            }
        }
        _ => None,
    }
}

fn roots_rational(arena: &Arena, dense: &[BigVal], var_expr: ExprId) -> Option<Vec<ExprId>> {
    let ctx = MPolyCtx::new(1, PolyOrdering::Lex);
    let mut p = MPoly::new(ctx.clone());
    let mut exp = [0u64; 1];
    for (e, c) in dense.iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        exp[0] = e as u64;
        p.push_term(
            &ctx.pack(&exp),
            Coeff8::demote(c.clone(), arena.big_for(RegionKind::Base)),
        );
    }
    if p.is_empty() {
        return Some(Vec::new());
    }
    p.normalize(arena);
    if p.len() == 0 {
        return Some(Vec::new());
    }
    let roots = roots_with_gens(&p, 0, &[var_expr], arena);
    let mut out: Vec<ExprId> = Vec::new();
    for (root, _mult) in roots {
        let e = match root {
            PolyRoot::Rational(c) => arena.intern_int(RegionKind::Base, c),
            PolyRoot::Radical(e) | PolyRoot::RootOf(e) => e,
            PolyRoot::Numeric([re, im]) => {
                if im == 0.0 {
                    arena.float(RegionKind::Base, re)
                } else {
                    let re_e = arena.float(RegionKind::Base, re);
                    let im_e = arena.float(RegionKind::Base, im);
                    arena.complex_from_parts(RegionKind::Base, re_e, im_e)
                }
            }
        };
        if !out.contains(&e) {
            out.push(e);
        }
    }
    Some(out)
}

/// Evaluates a triangular basis element at variable `level`, returning the
/// univariate coefficient map.
fn eval_triangular(
    arena: &Arena,
    kind: RegionKind,
    g: &Poly<QField>,
    level: usize,
    assignment: &[Option<ExprId>],
) -> Option<BTreeMap<u32, ExprId>> {
    let mut coeffs: BTreeMap<u32, ExprId> = BTreeMap::new();
    for term in g.terms.iter() {
        for (j, &e) in term.exp.iter().enumerate() {
            if e != 0 && j < level {
                return None;
            }
        }
        let mut coeff = coeff_expr(arena, kind, &term.coeff);
        for (j, &e) in term.exp.iter().enumerate() {
            if j <= level || e == 0 {
                continue;
            }
            let v = assignment.get(j).copied().flatten()?;
            let vp = if e == 1 {
                v
            } else {
                arena.pow(kind, v, arena.int(kind, e as i64))
            };
            coeff = arena.mul(kind, &[coeff, vp]);
        }
        let e_i = term.exp[level];
        coeffs
            .entry(e_i)
            .and_modify(|c| *c = arena.add(kind, &[*c, coeff]))
            .or_insert(coeff);
    }
    Some(coeffs)
}

fn rational_dense(arena: &Arena, coeffs: &BTreeMap<u32, ExprId>) -> Option<Vec<BigVal>> {
    if coeffs.is_empty() {
        return Some(Vec::new());
    }
    let max = *coeffs.keys().max()? as usize;
    let mut dense = vec![BigVal::zero(); max + 1];
    for (&e, &c) in coeffs.iter() {
        let v = expr_rational(arena, c)?;
        dense[e as usize] = v;
    }
    while dense.last().map(|v| v.is_zero()).unwrap_or(false) {
        dense.pop();
    }
    Some(dense)
}

fn dfs_solve(
    arena: &Arena,
    kind: RegionKind,
    lex_gb: &[Poly<QField>],
    gens: &[ExprId],
    level: isize,
    assignment: &mut Vec<Option<ExprId>>,
    out: &mut Vec<Vec<ExprId>>,
) -> bool {
    let n = gens.len();
    if level < 0 {
        let solution: Option<Vec<ExprId>> = assignment.iter().copied().collect();
        if let Some(s) = solution {
            out.push(s);
        }
        return true;
    }
    let i = level as usize;
    // Choose the triangular element with the smallest pure-power leading
    // monomial x_i^d whose remaining variables are all greater than i.
    let mut best: Option<&Poly<QField>> = None;
    let mut best_d = u32::MAX;
    for g in lex_gb {
        let Some(lm) = g.leading_monomial() else {
            continue;
        };
        let Some((v, d)) = mono::pure_power(lm) else {
            continue;
        };
        if v != i || d >= best_d {
            continue;
        }
        if g.terms
            .iter()
            .all(|t| t.exp.iter().enumerate().all(|(j, &e)| e == 0 || j >= i))
        {
            best = Some(g);
            best_d = d;
        }
    }
    let Some(g) = best else {
        return false;
    };
    let Some(coeffs) = eval_triangular(arena, kind, g, i, assignment) else {
        return false;
    };
    // Drop zero terms.
    let coeffs: BTreeMap<u32, ExprId> = coeffs
        .into_iter()
        .filter(|(_, c)| *c != ExprId::ZERO)
        .collect();
    let roots = if let Some(dense) = rational_dense(arena, &coeffs) {
        let Some(roots) = roots_rational(arena, &dense, gens[i]) else {
            return false;
        };
        roots
    } else {
        let Some(roots) = solve_univariate_expr(arena, kind, &coeffs, i, gens) else {
            return false;
        };
        roots
    };
    if roots.is_empty() {
        return true;
    }
    for r in roots {
        assignment[i] = Some(r);
        if !dfs_solve(arena, kind, lex_gb, gens, level - 1, assignment, out) {
            return false;
        }
        assignment[i] = None;
    }
    let _ = n;
    true
}

/// Solves a polynomial system over `Q` with caller-supplied variable symbols.
///
/// `vars` must contain one `Sym` expression per polynomial variable, in
/// variable-index order; returned solution vectors use the same symbols.
pub fn solve_polynomial_system(
    polys: &[Poly<QField>],
    vars: &[ExprId],
    arena: &Arena,
) -> SolveStatus {
    solve_with_gens(polys, vars, arena)
}

/// Solves a polynomial system over `Q`, naming the variables `x0, x1, ...` in
/// `arena`.
pub fn solve_polynomial_system_auto(polys: &[Poly<QField>], arena: &Arena) -> SolveStatus {
    let Some(first) = polys.first() else {
        return SolveStatus::PositiveDimensional;
    };
    let n = first.nvars;
    let gens: Vec<ExprId> = (0..n)
        .map(|i| arena.intern_sym(RegionKind::Base, arena.symbol(&format!("x{i}"))))
        .collect();
    solve_with_gens(polys, &gens, arena)
}

/// Implementation shared by [`solve_polynomial_system`] and
/// [`solve_polynomial_system_auto`].
pub fn solve_with_gens(polys: &[Poly<QField>], gens: &[ExprId], arena: &Arena) -> SolveStatus {
    let Some(first) = polys.first() else {
        return SolveStatus::PositiveDimensional;
    };
    let n = first.nvars;
    if gens.len() != n {
        return SolveStatus::Unsupported;
    }
    let source: Vec<Poly<QField>> = polys
        .iter()
        .map(|p| reorder(p, MonomialOrder::GRevLex))
        .collect();
    let gb = crate::buchberger::groebner_basis_q(&source);
    if gb.is_empty() {
        return SolveStatus::PositiveDimensional;
    }
    if gb.len() == 1 && gb[0].is_nonzero_constant() {
        return SolveStatus::Inconsistent;
    }
    let lex_gb = match fglm(&gb, MonomialOrder::Lex) {
        Ok(v) => v,
        Err(FglmError::NotZeroDimensional) => return SolveStatus::PositiveDimensional,
        Err(_) => {
            // FGLM only fails for non-zero-dimensional ideals or unusually
            // large quotient bases; fall back to a direct Lex Buchberger run.
            let lex_inputs: Vec<Poly<QField>> = source
                .iter()
                .map(|p| reorder(p, MonomialOrder::Lex))
                .collect();
            let direct = crate::buchberger::groebner_basis_q(&lex_inputs);
            if direct.is_empty() {
                return SolveStatus::PositiveDimensional;
            }
            if direct.len() == 1 && direct[0].is_nonzero_constant() {
                return SolveStatus::Inconsistent;
            }
            direct
        }
    };
    let mut assignment = vec![None; n];
    let mut out = Vec::new();
    if !dfs_solve(
        arena,
        RegionKind::Base,
        &lex_gb,
        gens,
        n as isize - 1,
        &mut assignment,
        &mut out,
    ) {
        return SolveStatus::Unsupported;
    }
    // Deterministic result order: sort by the rendered expressions.
    out.zym_stable_by(|a, b| {
        let ra: Vec<String> = a.iter().map(|&e| format!("{e:?}")).collect();
        let rb: Vec<String> = b.iter().map(|&e| format!("{e:?}")).collect();
        ra.cmp(&rb)
    });
    SolveStatus::ZeroDimensional(out)
}

// ----------------------------------------------------------------------
// Internal helpers used by the ExprId bridge and tests
// ----------------------------------------------------------------------

/// Number of variables of a Q-polynomial list (0 for an empty list).
pub fn nvars(polys: &[Poly<QField>]) -> usize {
    polys.first().map(|p| p.nvars).unwrap_or(0)
}

/// Builds a dense univariate `Q`-polynomial vector for tests.
pub fn univariate_coeffs(p: &Poly<QField>, var: usize) -> Option<Vec<BigVal>> {
    let mut out: Vec<BigVal> = Vec::new();
    for t in p.terms.iter() {
        if t.exp.iter().enumerate().any(|(j, &e)| j != var && e != 0) {
            return None;
        }
        let e = t.exp[var] as usize;
        if out.len() <= e {
            out.resize(e + 1, BigVal::zero());
        }
        out[e] = out[e].add_borrowed(&t.coeff);
    }
    while out.last().map(|v| v.is_zero()).unwrap_or(false) {
        out.pop();
    }
    Some(out)
}

/// Exact integer used by the solver's public-facing tests.
pub fn integer_of_i64(v: i64) -> Integer {
    Integer::from(v)
}

use zym_core::sort::ZymSort;
