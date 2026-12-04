//! Risch differential equations and logarithmic derivative search.
//!
//! The exponential case solves `y' + u' y = R` for a rational function `y`
//! exactly: the denominator bound comes from the pole multiplicities of `R`,
//! the polynomial part is bounded by `deg(R) - deg(u') + 1`, and the resulting
//! linear system is solved over the rationals. This both produces the classic
//! closed forms
//!
//! ```text
//! integral x e^x/(x+1)^2 dx = e^x/(x+1)
//! integral e^x(x^2+1)/(x+1)^2 dx = e^x (x-1)/(x+1)
//! ```
//!
//! and *proves* non-elementarity quickly for `exp(-x^2)`, `exp(x^3)` and
//! `exp(x)/x`: the bounded ansatz has no solution, so the caller returns the
//! inert `Integral` node without entering further heuristic loops.
//!
//! The logarithmic derivative search handles tower identities such as
//! `integral e^x(x+1)/(x e^x+1) dx = log(x e^x+1)` by testing the logarithmic
//! derivatives of the denominator factors.

use zym_core::{Arena, BigArena, Coeff8, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::dpoly::{self, Dense};
use crate::util;

use super::verify;
use super::MAX_DEPTH;

const MAX_ANSATZ_UNKNOWNS: usize = 96;
const MAX_POLY_PART: usize = 24;

pub(crate) fn try_risch(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(v) = try_exp_rde(arena, expr, var) {
        return Some(v);
    }
    if let Some(v) = try_log_derivative(arena, expr, var) {
        return Some(v);
    }
    None
}

// ----------------------------------------------------------------------
// Exponential RDE: y' + u' y = R for f = R(x) exp(u(x))
// ----------------------------------------------------------------------

fn try_exp_rde(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let exp_atoms = util::exp_atoms(arena, expr);
    if exp_atoms.len() != 1 {
        return None;
    }
    let exp_atom = exp_atoms[0];
    let u = arena.children_of(exp_atom)[0];
    if util::free_of(arena, u, var) {
        return None;
    }
    let one = ExprId::ONE;
    let r_expr = util::subs_nodes(arena, k, expr, &[(exp_atom, one)]);
    if !util::exp_atoms(arena, r_expr).is_empty() {
        return None;
    }
    // The split must be exact: expr == R * exp(u).
    let rebuilt = arena.mul(k, &[r_expr, exp_atom]);
    if !verify::zero_expr(arena, arena.sub(k, expr, rebuilt), Some(var)) {
        return None;
    }
    let u_dense = dpoly::expr_to_dense(arena, u, var)?;
    if u_dense.len() <= 1 {
        return None;
    }
    let var_expr = arena.intern_sym(k, var);
    let (num, den) = util::split_fraction_structural(arena, r_expr)
        .unwrap_or_else(|| util::split_fraction(arena, r_expr));
    let p = dpoly::expr_to_dense(arena, num, var)?;
    let q = dpoly::expr_to_dense(arena, den, var)?;
    if q.is_empty() {
        return None;
    }
    let y_expr = solve_rational_rde(arena, &p, &q, &u_dense, var_expr)?;
    let candidate = arena.mul(k, &[y_expr, exp_atom]);
    let out = verify::tidy(arena, candidate, var);
    if verify::certify(arena, expr, out, var) {
        Some(out)
    } else {
        None
    }
}

/// Solves `y' + u' y = P/Q` for a rational `y` and returns its expression.
fn solve_rational_rde(
    arena: &Arena,
    p: &Dense,
    q: &Dense,
    u: &Dense,
    var_expr: ExprId,
) -> Option<ExprId> {
    let big = &arena.base_big;
    let up = dpoly::derivative(u, big);
    if up.is_empty() {
        return None;
    }
    let (lead, factors) = dpoly::squarefree(q, big)?;
    let mut d: Dense = vec![Coeff8::ONE];
    let mut e: Dense = vec![Coeff8::ONE];
    for (factor, mult) in &factors {
        if *mult == 0 {
            continue;
        }
        e = dpoly::mul(&e, factor, big);
        if *mult >= 2 {
            let power = dpoly::pow(factor, (*mult - 1) as u32, big);
            d = dpoly::mul(&d, &power, big);
        }
    }
    let pn = if lead.is_one(big) {
        p.clone()
    } else {
        dpoly::scale_div(p, lead, big)?
    };
    let qn = dpoly::mul(&d, &e, big);
    if qn.is_empty() {
        return None;
    }
    let deg_p = dpoly::degree(&pn).unwrap_or(0);
    let deg_q = dpoly::degree(&qn).unwrap_or(0);
    let deg_r: i64 = deg_p as i64 - deg_q as i64;
    let deg_up = dpoly::degree(&up).unwrap_or(0);
    let n_poly: usize = if deg_up == 0 {
        (deg_r + 1).max(0) as usize
    } else {
        (deg_r - deg_up as i64 + 1).max(0) as usize
    };
    if n_poly > MAX_POLY_PART {
        return None;
    }
    let deg_d = dpoly::degree(&d).unwrap_or(0);
    let unknowns = (n_poly + 1) + deg_d;
    if unknowns > MAX_ANSATZ_UNKNOWNS {
        return None;
    }
    let l = dpoly::mul(&d, &qn, big);
    let dp = dpoly::derivative(&d, big);
    let mut columns: Vec<Dense> = Vec::with_capacity(unknowns);
    // Polynomial part: x^i.
    for i in 0..=n_poly {
        let xi: Dense = if i == 0 {
            vec![Coeff8::ONE]
        } else {
            let mut v = vec![Coeff8::ZERO; i + 1];
            v[i] = Coeff8::ONE;
            v
        };
        let mut h = vec![Coeff8::ZERO; (i + 1).max(up.len())];
        if i > 0 {
            h[i - 1] = h[i - 1].add(Coeff8::from_i128(i as i128, big), big);
        }
        let ux = dpoly::mul(&up, &xi, big);
        h = dpoly::add(&h, &ux, big);
        let col = dpoly::mul(&h, &l, big);
        columns.push(col);
    }
    // Rational part: x^j / D, cleared by L = D * Q_n.
    for j in 0..deg_d {
        let xj: Dense = if j == 0 {
            vec![Coeff8::ONE]
        } else {
            let mut v = vec![Coeff8::ZERO; j + 1];
            v[j] = Coeff8::ONE;
            v
        };
        let term1 = if j == 0 {
            Vec::new()
        } else {
            let mut dx = vec![Coeff8::ZERO; j];
            dx[j - 1] = Coeff8::from_i128(j as i128, big);
            dpoly::mul(&dpoly::mul(&dx, &d, big), &e, big)
        };
        let term2 = dpoly::mul(&dpoly::mul(&xj, &dp, big), &e, big);
        let term3 = dpoly::mul(&dpoly::mul(&dpoly::mul(&up, &xj, big), &d, big), &e, big);
        let col = dpoly::sub(&dpoly::add(&term1, &term3, big), &term2, big);
        columns.push(col);
    }
    let rows = columns.iter().map(|c| c.len()).max().unwrap_or(0);
    let rhs = dpoly::mul(&pn, &d, big);
    let rows = rows.max(rhs.len());
    if rows == 0 {
        return None;
    }
    let mut m = vec![vec![Coeff8::ZERO; unknowns]; rows];
    for (col, c) in columns.iter().enumerate() {
        for (row, &v) in c.iter().enumerate() {
            m[row][col] = v;
        }
    }
    let mut b = vec![Coeff8::ZERO; rows];
    for (row, &v) in rhs.iter().enumerate() {
        b[row] = v;
    }
    let sol = solve_rect(m, b, big)?;
    let poly: Dense = sol[..=n_poly].to_vec();
    let rat: Dense = sol[n_poly + 1..].to_vec();
    let poly_expr = dpoly::dense_to_expr(arena, RegionKind::Base, &poly, var_expr);
    if rat.is_empty() {
        return Some(poly_expr);
    }
    let d_expr = dpoly::dense_to_expr(arena, RegionKind::Base, &d, var_expr);
    let rat_expr = dpoly::dense_to_expr(arena, RegionKind::Base, &rat, var_expr);
    let frac = util::div(arena, RegionKind::Base, rat_expr, d_expr);
    Some(arena.add(RegionKind::Base, &[poly_expr, frac]))
}

/// Rectangular exact linear solve: unique solution or `None`.
fn solve_rect(mut m: Vec<Vec<Coeff8>>, mut r: Vec<Coeff8>, big: &BigArena) -> Option<Vec<Coeff8>> {
    let rows = m.len();
    let cols = m.first().map(|row| row.len()).unwrap_or(0);
    if rows == 0 || cols == 0 {
        return None;
    }
    let mut pivot_row = 0usize;
    let mut pivot_of_col = vec![usize::MAX; cols];
    for col in 0..cols {
        let Some(found) = (pivot_row..rows).find(|&row| !m[row][col].is_zero(big)) else {
            return None;
        };
        m.swap(found, pivot_row);
        r.swap(found, pivot_row);
        let p = m[pivot_row][col];
        let inv = Coeff8::ONE.div(p, big)?;
        for j in col..cols {
            m[pivot_row][j] = m[pivot_row][j].mul(inv, big);
        }
        r[pivot_row] = r[pivot_row].mul(inv, big);
        for row in 0..rows {
            if row == pivot_row || m[row][col].is_zero(big) {
                continue;
            }
            let f = m[row][col];
            for j in col..cols {
                m[row][j] = m[row][j].sub(f.mul(m[pivot_row][j], big), big);
            }
            r[row] = r[row].sub(f.mul(r[pivot_row], big), big);
        }
        pivot_of_col[col] = pivot_row;
        pivot_row += 1;
        if pivot_row == rows {
            break;
        }
    }
    for row in pivot_row..rows {
        if !r[row].is_zero(big) {
            return None;
        }
    }
    for (col, &prow) in pivot_of_col.iter().enumerate() {
        if prow == usize::MAX {
            return None;
        }
        let _ = col;
    }
    let mut x = vec![Coeff8::ZERO; cols];
    for (col, &prow) in pivot_of_col.iter().enumerate() {
        x[col] = r[prow];
    }
    Some(x)
}

// ----------------------------------------------------------------------
// Logarithmic derivative search
// ----------------------------------------------------------------------

fn try_log_derivative(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let (_, den) = util::split_fraction(arena, expr);
    let mut candidates: Vec<ExprId> = Vec::new();
    let push = |e: ExprId, candidates: &mut Vec<ExprId>| {
        if !util::free_of(arena, e, var)
            && !candidates.contains(&e)
            && !util::is_zero(arena, e)
            && !util::is_one(arena, e)
        {
            candidates.push(e);
        }
    };
    push(den, &mut candidates);
    if arena.op(den) == Op::Mul {
        for &f in arena.children_of(den) {
            push(f, &mut candidates);
        }
    }
    if arena.op(den) == Op::Pow {
        let ch = arena.children_of(den);
        if ch.len() == 2 {
            push(ch[0], &mut candidates);
        }
    }
    // Exponential atoms themselves are common logarithmic generators.
    for e in util::exp_atoms(arena, expr) {
        push(e, &mut candidates);
    }
    for b in candidates {
        let log_b = arena.fun(k, FunKind::Log, &[b]);
        let g = zym_rules::diff(arena, log_b, var);
        if util::is_zero(arena, g) {
            continue;
        }
        let q = zym_rules::simplify_fast(
            arena,
            zym_rules::cancel(arena, util::div(arena, k, expr, g)),
        );
        if !util::free_of(arena, q, var) || util::is_zero(arena, q) {
            continue;
        }
        let candidate = arena.mul(k, &[q, log_b]);
        let out = verify::tidy(arena, candidate, var);
        if verify::certify(arena, expr, out, var) {
            return Some(out);
        }
    }
    let _ = var_expr;
    None
}

// ----------------------------------------------------------------------
// Algebraic tower ansatz (implemented in the next tier)
// ----------------------------------------------------------------------

/// True for `R(x) exp(u(x))` with rational `R` and polynomial `u`. When the
/// RDE has no rational solution such an integrand is provably non-elementary,
/// so the caller can stop instead of entering heuristic substitution loops.
pub(crate) fn pure_exp_rational(arena: &Arena, expr: ExprId, var: SymbolId) -> bool {
    let exp_atoms = util::exp_atoms(arena, expr);
    if exp_atoms.len() != 1 {
        return false;
    }
    let atom = exp_atoms[0];
    let u = arena.children_of(atom)[0];
    if dpoly::expr_to_dense(arena, u, var).is_none() {
        return false;
    }
    let r = util::subs_nodes(arena, RegionKind::Base, expr, &[(atom, ExprId::ONE)]);
    if !util::exp_atoms(arena, r).is_empty() {
        return false;
    }
    let rebuilt = arena.mul(RegionKind::Base, &[r, atom]);
    if !verify::zero_expr(arena, arena.sub(RegionKind::Base, expr, rebuilt), Some(var)) {
        return false;
    }
    let (num, den) = util::split_fraction(arena, r);
    dpoly::expr_to_dense(arena, num, var).is_some()
        && dpoly::expr_to_dense(arena, den, var).is_some()
}

/// True when some `sqrt(q)` has a radicand that is not a polynomial in the
/// variable (a transcendental tower element such as `x + log x`).
pub(crate) fn has_transcendental_radical(arena: &Arena, expr: ExprId, var: SymbolId) -> bool {
    let mut stack = vec![expr];
    let mut seen = hashbrown::HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if arena.fun_kind(id) == Some(FunKind::Sqrt) {
            let ch = arena.children_of(id);
            if ch.len() == 1 && !util::free_of(arena, ch[0], var) {
                if dpoly::expr_to_dense(arena, ch[0], var).is_none() {
                    return true;
                }
            }
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    false
}

pub(crate) fn try_tower_ansatz(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    let k = RegionKind::Base;
    // Need at least one radical generator (the algebraic tower element).
    let mut radicals: Vec<ExprId> = Vec::new();
    let mut seen = hashbrown::HashSet::new();
    let mut stack = vec![expr];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if arena.fun_kind(id) == Some(FunKind::Sqrt) && !util::free_of(arena, id, var) {
            radicals.push(id);
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    if radicals.is_empty() {
        return None;
    }
    let s = radicals[0];
    let (num, den) = util::split_fraction(arena, expr);
    if util::is_one(arena, den) {
        return None;
    }
    let var_expr = arena.intern_sym(k, var);
    // Candidate logarithmic generators: the denominator and its factors.
    let mut log_args: Vec<ExprId> = Vec::new();
    let push = |e: ExprId, out: &mut Vec<ExprId>| {
        if !util::free_of(arena, e, var) && !util::is_one(arena, e) && !out.contains(&e) {
            out.push(e);
        }
    };
    push(den, &mut log_args);
    if arena.op(den) == Op::Mul {
        for &f in arena.children_of(den) {
            push(f, &mut log_args);
            if arena.op(f) == Op::Pow {
                let ch = arena.children_of(f);
                if ch.len() == 2 {
                    push(ch[0], &mut log_args);
                }
            }
        }
    }
    if arena.op(den) == Op::Pow {
        let ch = arena.children_of(den);
        if ch.len() == 2 {
            push(ch[0], &mut log_args);
        }
    }
    if log_args.len() > 6 {
        log_args.truncate(6);
    }
    // Blocks: s and log(B).
    let mut blocks: Vec<ExprId> = vec![s];
    for b in log_args {
        blocks.push(arena.fun(k, FunKind::Log, &[b]));
    }
    blocks.truncate(8);
    let sigma_sym = util::fresh_symbol(arena, "__zym_sig", &[expr]);
    let sigma = arena.intern_sym(k, sigma_sym);
    let subst_s = |e: ExprId| util::subs_nodes(arena, k, e, &[(s, sigma)]);
    // Clear the denominator: D * block' must be polynomial in (x, sigma, atoms).
    let mut numerators: Vec<ExprId> = Vec::with_capacity(blocks.len());
    for &b in &blocks {
        let g = zym_rules::diff(arena, b, var);
        if util::is_zero(arena, g) {
            return None;
        }
        let h = arena.mul(k, &[den, g]);
        let h = zym_rules::simplify_fast(arena, zym_rules::expand(arena, h));
        numerators.push(subst_s(h));
    }
    let rhs_expr = subst_s(num);
    // Map every remaining opaque function to a polynomial generator.
    let mut atom_map: hashbrown::HashMap<ExprId, ExprId> = hashbrown::HashMap::new();
    for e in numerators.iter().copied().chain(std::iter::once(rhs_expr)) {
        collect_tower_atoms(arena, e, var, &mut atom_map);
    }
    let mut atom_gens: Vec<ExprId> = atom_map.values().copied().collect();
    atom_gens.sort_by_key(|&e| e.0);
    let mut gens = vec![var_expr, sigma];
    gens.extend_from_slice(&atom_gens);
    if gens.len() > 10 {
        return None;
    }
    let to_poly = |e: ExprId| -> Option<zym_poly::mpoly::MPoly> {
        let e = util::subs_nodes(
            arena,
            k,
            e,
            &atom_map.iter().map(|(&a, &b)| (a, b)).collect::<Vec<_>>(),
        );
        zym_poly::mpoly::MPoly::from_dag(arena, e, &gens, zym_poly::Ordering::Lex).ok()
    };
    let rhs = to_poly(rhs_expr)?;
    let mut cols: Vec<zym_poly::mpoly::MPoly> = Vec::new();
    let mut kept_blocks: Vec<ExprId> = Vec::new();
    for (b, e) in blocks.iter().copied().zip(numerators.into_iter()) {
        if let Some(v) = to_poly(e) {
            kept_blocks.push(b);
            cols.push(v);
        }
    }
    if cols.is_empty() || rhs.is_empty() {
        return None;
    }
    // Coefficient comparison over the monomial basis.
    let ctx = rhs.ctx.clone();
    let nvars = ctx.nvars;
    let mut monomials: Vec<Vec<u64>> = Vec::new();
    let mut rhs_map: hashbrown::HashMap<Vec<u64>, Coeff8> = hashbrown::HashMap::new();
    let mut col_maps: Vec<hashbrown::HashMap<Vec<u64>, Coeff8>> = Vec::new();
    let collect = |p: &zym_poly::mpoly::MPoly,
                   map: &mut hashbrown::HashMap<Vec<u64>, Coeff8>,
                   monomials: &mut Vec<Vec<u64>>,
                   nvars: usize|
     -> Option<()> {
        let mut v = vec![0u64; nvars];
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut v);
            let key = v.clone();
            if !monomials.contains(&key) {
                monomials.push(key.clone());
            }
            map.insert(key, p.coeff_of(i));
        }
        Some(())
    };
    collect(&rhs, &mut rhs_map, &mut monomials, nvars)?;
    for p in &cols {
        let mut map = hashbrown::HashMap::new();
        collect(p, &mut map, &mut monomials, nvars)?;
        col_maps.push(map);
    }
    if monomials.len() > 96 || cols.len() > 8 {
        return None;
    }
    let rows = monomials.len();
    let ncols = cols.len();
    if rows < ncols {
        return None;
    }
    let mut m = vec![vec![Coeff8::ZERO; ncols]; rows];
    let mut r = vec![Coeff8::ZERO; rows];
    let big = &arena.base_big;
    for (row, mono) in monomials.iter().enumerate() {
        for (col, cmap) in col_maps.iter().enumerate() {
            if let Some(&c) = cmap.get(mono) {
                m[row][col] = c;
            }
        }
        if let Some(&c) = rhs_map.get(mono) {
            r[row] = c;
        }
        let _ = big;
    }
    let solution = solve_rect(m, r, big)?;
    let mut terms: Vec<ExprId> = Vec::new();
    for (i, c) in solution.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        let ce = arena.intern_int(k, *c);
        terms.push(arena.mul(k, &[ce, kept_blocks[i]]));
    }
    if terms.is_empty() {
        return None;
    }
    let candidate = arena.add(k, &terms);
    let out = verify::tidy(arena, candidate, var);
    if verify::certify(arena, expr, out, var) {
        Some(out)
    } else {
        None
    }
}

/// Maps every maximal opaque function node to a fresh polynomial generator.
fn collect_tower_atoms(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    map: &mut hashbrown::HashMap<ExprId, ExprId>,
) {
    let mut stack = vec![expr];
    let mut seen = hashbrown::HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(kind) = arena.fun_kind(id) {
            if kind != FunKind::Sqrt {
                if !util::free_of(arena, id, var) {
                    let _ = map.entry(id).or_insert_with(|| {
                        let sym = util::fresh_symbol(arena, "__zym_atom", &[expr]);
                        arena.intern_sym(RegionKind::Base, sym)
                    });
                    continue;
                }
            }
        }
        stack.extend_from_slice(arena.children_of(id));
    }
}
