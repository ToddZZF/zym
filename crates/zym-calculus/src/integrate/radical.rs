//! Rationalising radical substitutions.
//!
//! Three families are handled exactly:
//!
//! * **Möbius radicals** `((a x + b)/(c x + d))^(1/n)`: the substitution
//!   `x = (b - d u^n)/(c u^n - a)` turns every rational function of `x` and the
//!   radical into a rational function of `u`;
//! * **quadratic radicals** `sqrt(a x^2 + b x + c)`: compact standard forms for
//!   `P(x) sqrt(q)`, `P(x)/sqrt(q)`, and Euler substitutions 1/2/3 as the
//!   complete fallback for arbitrary `R(x, sqrt(q))`;
//! * **Chebyshev binomials** `x^m (a + b x^n)^p` with rational `m,n,p` and
//!   `(m+1)/n` or `(m+1)/n + p` integral.
//!
//! Every result is certified by [`super::verify`] before it is returned.

use zym_core::{Arena, BigArena, Coeff8, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::dpoly::{self, Dense};
use crate::util;

use super::verify;
use super::{integrate_local, MAX_DEPTH};

pub(crate) fn try_radical(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(v) = try_mobius(arena, expr, var, depth) {
        return Some(v);
    }
    if let Some(v) = try_quadratic(arena, expr, var, depth) {
        return Some(v);
    }
    if let Some(v) = try_chebyshev(arena, expr, var, depth) {
        return Some(v);
    }
    None
}

// ----------------------------------------------------------------------
// Shared coefficient helpers
// ----------------------------------------------------------------------

fn rat_expr(arena: &Arena, n: i128, d: i128) -> ExprId {
    util::build_rat(arena, RegionKind::Base, n, d)
}

fn rational_of(arena: &Arena, c: Coeff8) -> Option<(i128, i128)> {
    util::coeff_rat(&arena.base_big, c)
}

fn sign_of(arena: &Arena, c: Coeff8) -> Option<i8> {
    let (n, _) = rational_of(arena, c)?;
    Some(if n > 0 {
        1
    } else if n < 0 {
        -1
    } else {
        0
    })
}

/// Extracts `c * x^m` with `c` rational and `m` an integer (possibly negative).
fn monomial_in_var(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<(i64, Coeff8)> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let factors: Vec<ExprId> = if arena.op(expr) == Op::Mul {
        arena.children_of(expr).to_vec()
    } else {
        vec![expr]
    };
    let mut degree = 0i64;
    let mut coeff = Coeff8::ONE;
    for f in factors {
        if f == var_expr {
            degree += 1;
            continue;
        }
        if arena.op(f) == Op::Pow {
            let ch = arena.children_of(f);
            if ch.len() == 2 && ch[0] == var_expr {
                degree += util::int_value(arena, ch[1])?;
                continue;
            }
        }
        if util::free_of(arena, f, var) {
            let (n, d) = util::rational(arena, f)?;
            coeff = coeff.mul(
                Coeff8::from_rat_i128(n, d, &arena.base_big)?,
                &arena.base_big,
            );
            continue;
        }
        return None;
    }
    Some((degree, coeff))
}

// ----------------------------------------------------------------------
// Möbius radicals
// ----------------------------------------------------------------------

/// Finds `u = ((a x + b)/(c x + d))^(1/n)` atoms.
fn mobius_atoms(arena: &Arena, expr: ExprId, var: SymbolId) -> Vec<(ExprId, ExprId, u32)> {
    let mut out = Vec::new();
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    let mut stack = vec![expr];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if arena.fun_kind(id) == Some(FunKind::Sqrt) {
            let ch = arena.children_of(id);
            if ch.len() == 1 && !util::free_of(arena, ch[0], var) {
                out.push((id, ch[0], 2));
            }
            stack.extend_from_slice(arena.children_of(id));
            continue;
        }
        if arena.op(id) == Op::Pow {
            let ch = arena.children_of(id);
            if ch.len() == 2 && !util::free_of(arena, ch[0], var) {
                if let Some((n, d)) = util::rational(arena, ch[1]) {
                    if n == 1 && (2..=12).contains(&d) {
                        out.push((id, ch[0], d as u32));
                    }
                }
            }
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    out
}

/// Rational affine numerator/denominator coefficients of a Möbius base.
fn mobius_coeffs(
    arena: &Arena,
    base: ExprId,
    var: SymbolId,
) -> Option<(Coeff8, Coeff8, Coeff8, Coeff8)> {
    let (num, den) = util::split_fraction_structural(arena, base)
        .unwrap_or_else(|| util::split_fraction(arena, base));
    let n = dpoly::expr_to_dense(arena, num, var)?;
    let d = dpoly::expr_to_dense(arena, den, var)?;
    if n.len() > 2 || d.len() > 2 {
        return None;
    }
    let a = n.get(1).copied().unwrap_or(Coeff8::ZERO);
    let b = n.first().copied().unwrap_or(Coeff8::ZERO);
    let c = d.get(1).copied().unwrap_or(Coeff8::ZERO);
    let e = d.first().copied().unwrap_or(Coeff8::ZERO);
    Some((a, b, c, e))
}

/// Recognises `sqrt(a x + b) / sqrt(c x + d)` (including the canonical
/// `sqrt(...) * sqrt(...)^-1` form) and returns the ratio node plus the four
/// affine coefficients. Squaring gives `u^2 (c x + d) = a x + b`, hence the
/// same Möbius inverse as a single radical base.
fn split_radical_coeffs(
    arena: &Arena,
    node: ExprId,
    var: SymbolId,
) -> Option<(Coeff8, Coeff8, Coeff8, Coeff8)> {
    let factors: Vec<ExprId> = if arena.op(node) == Op::Mul {
        arena.children_of(node).to_vec()
    } else {
        vec![node]
    };
    let mut num: Option<ExprId> = None;
    let mut den: Option<ExprId> = None;
    for f in factors {
        if arena.fun_kind(f) == Some(FunKind::Sqrt) {
            if num.is_some() {
                return None;
            }
            num = Some(arena.children_of(f)[0]);
            continue;
        }
        if arena.op(f) == Op::Pow {
            let ch = arena.children_of(f);
            if ch.len() != 2 {
                return None;
            }
            let exponent = util::rational(arena, ch[1]);
            if exponent != Some((-1, 1)) {
                // `(a x + b)^(-1/2)` denominator form.
                if exponent == Some((-1, 2)) {
                    if den.is_some() {
                        return None;
                    }
                    den = Some(ch[0]);
                    continue;
                }
                return None;
            }
            if arena.fun_kind(ch[0]) == Some(FunKind::Sqrt) {
                let inner = arena.children_of(ch[0]);
                if inner.len() != 1 || den.is_some() {
                    return None;
                }
                den = Some(inner[0]);
                continue;
            }
            return None;
        }
        return None;
    }
    let n = dpoly::expr_to_dense(arena, num?, var)?;
    let d = dpoly::expr_to_dense(arena, den?, var)?;
    if n.len() > 2 || d.len() > 2 || n.len() < 2 || d.len() < 2 {
        return None;
    }
    let a = n[1];
    let b = n[0];
    let c = d[1];
    let e = d[0];
    if a.is_zero(&arena.base_big) || c.is_zero(&arena.base_big) {
        return None;
    }
    Some((a, b, c, e))
}

fn split_radical_atoms(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
) -> Vec<(ExprId, Coeff8, Coeff8, Coeff8, Coeff8)> {
    let mut out = Vec::new();
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    let mut stack = vec![expr];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if !arena.children_of(id).is_empty() {
            if let Some((a, b, c, d)) = split_radical_coeffs(arena, id, var) {
                out.push((id, a, b, c, d));
            }
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    out
}
fn try_mobius(arena: &Arena, expr: ExprId, var: SymbolId, depth: usize) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let mut attempts: Vec<(ExprId, Coeff8, Coeff8, Coeff8, Coeff8, u32, bool)> = Vec::new();
    for (atom, base, n) in mobius_atoms(arena, expr, var) {
        if let Some((a, b, c, d)) = mobius_coeffs(arena, base, var) {
            attempts.push((atom, a, b, c, d, n, false));
        }
    }
    for (atom, a, b, c, d) in split_radical_atoms(arena, expr, var) {
        attempts.push((atom, a, b, c, d, 2, true));
    }
    // Split-radical ratios are the most specific candidates; try them first.
    attempts.sort_by_key(|&(_, _, _, _, _, _, split)| !split);
    for (idx, (atom, a, b, c, d, n, split)) in attempts.into_iter().enumerate() {
        if idx >= 12 {
            break;
        }
        if a.is_zero(&arena.base_big) && c.is_zero(&arena.base_big) {
            continue;
        }
        let t_sym = util::fresh_symbol(arena, "__zym_mobius", &[expr, atom]);
        let t = arena.intern_sym(k, t_sym);
        let tn = arena.pow(k, t, arena.int(k, n as i64));
        let a_e = arena.intern_int(k, a);
        let b_e = arena.intern_int(k, b);
        let c_e = arena.intern_int(k, c);
        let d_e = arena.intern_int(k, d);
        let x_of_t = if c.is_zero(&arena.base_big) {
            util::div(arena, k, arena.sub(k, tn, b_e), a_e)
        } else {
            let num = arena.sub(k, b_e, arena.mul(k, &[d_e, tn]));
            let den = arena.sub(k, arena.mul(k, &[c_e, tn]), a_e);
            util::div(arena, k, num, den)
        };
        let dx = zym_rules::diff(arena, x_of_t, t_sym);
        if util::is_zero(arena, dx) {
            continue;
        }
        let substituted = util::subs_nodes(arena, k, expr, &[(var_expr, x_of_t), (atom, t)]);
        let raw = arena.mul(k, &[substituted, dx]);
        let direct_parts = if split
            && arena.meta(raw).n_ops <= super::MAX_EXPR_OPS
            && crate::integrate::ibp::should_try_early(arena, raw, t_sym)
        {
            crate::integrate::ibp::integrate_parts(arena, raw, t_sym, depth + 1)
        } else {
            None
        };
        let mut integrand = raw;
        integrand = zym_rules::rat_normal(arena, integrand);
        integrand = util::normalize_radicals(arena, integrand);
        integrand = zym_rules::simplify_fast(arena, integrand);
        if arena.meta(integrand).n_ops > super::MAX_EXPR_OPS {
            continue;
        }
        if !util::free_of(arena, integrand, var) || integrand == expr {
            continue;
        }
        let inner = direct_parts.or_else(|| integrate_local(arena, integrand, t_sym, depth + 1));
        let Some(inner) = inner else {
            continue;
        };
        let back = util::subs_symbol(arena, k, inner, t_sym, atom);
        let out = verify::tidy(arena, back, var);
        if verify::numeric_certify(arena, expr, out, var) || verify::certify(arena, expr, out, var)
        {
            return Some(out);
        }
    }
    None
}

// ----------------------------------------------------------------------
// Quadratic radicals
// ----------------------------------------------------------------------

fn quadratic_atoms(arena: &Arena, expr: ExprId, var: SymbolId) -> Vec<(ExprId, Dense)> {
    let mut out: Vec<(ExprId, Dense)> = Vec::new();
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    let mut stack = vec![expr];
    while let Some(id) = stack.pop() {
        if arena.fun_kind(id) == Some(FunKind::Sqrt) {
            let ch = arena.children_of(id);
            if ch.len() == 1 {
                if let Some(d) = dpoly::expr_to_dense(arena, ch[0], var) {
                    if d.len() == 3 && !d[2].is_zero(&arena.base_big) && seen.insert(id) {
                        out.push((id, d));
                    }
                }
            }
        } else if arena.op(id) == Op::Pow {
            let ch = arena.children_of(id);
            if ch.len() == 2 {
                if let Some((n, d)) = util::rational(arena, ch[1]) {
                    if (n == 1 || n == -1) && d == 2 {
                        if let Some(qd) = dpoly::expr_to_dense(arena, ch[0], var) {
                            if qd.len() == 3 && !qd[2].is_zero(&arena.base_big) {
                                let root = arena.fun(RegionKind::Base, FunKind::Sqrt, &[ch[0]]);
                                if seen.insert(root) {
                                    out.push((root, qd));
                                }
                            }
                        }
                    }
                }
            }
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    out
}

/// Rewrites every `q^(k/2)` into `root^k`, so Euler substitutions only ever
/// see the single radical atom `root`.
fn normalize_half_powers(arena: &Arena, expr: ExprId, q: ExprId, root: ExprId) -> ExprId {
    let k = RegionKind::Base;
    let mut memo: hashbrown::HashMap<ExprId, ExprId> = hashbrown::HashMap::new();
    let mut stack = vec![(expr, 0usize)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            let c = children[next];
            stack.last_mut().expect("non-empty").1 += 1;
            if c != id && !memo.contains_key(&c) {
                stack.push((c, 0));
            }
            continue;
        }
        stack.pop();
        let mut kids: Vec<ExprId> = Vec::with_capacity(children.len());
        let mut changed = false;
        for &c in children {
            let nc = memo.get(&c).copied().unwrap_or(c);
            changed |= nc != c;
            kids.push(nc);
        }
        let node = if changed {
            zym_rules::rebuild_node(arena, k, id, &kids)
        } else {
            id
        };
        let out = if arena.op(node) == Op::Pow && kids.len() == 2 && kids[0] == q {
            if let Some((n, d)) = util::rational(arena, kids[1]) {
                if d == 2 {
                    arena.pow(k, root, arena.int(k, n as i64))
                } else {
                    node
                }
            } else {
                node
            }
        } else {
            node
        };
        memo.insert(id, out);
    }
    memo.get(&expr).copied().unwrap_or(expr)
}

/// `integral dx / sqrt(q)` using the real branch selected by the coefficients.
fn integral_inv_root(
    arena: &Arena,
    a: Coeff8,
    b: Coeff8,
    c: Coeff8,
    root: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let (an, ad) = rational_of(arena, a)?;
    let sign = sign_of(arena, a)?;
    let a_e = arena.intern_int(k, a);
    let b_e = arena.intern_int(k, b);
    let two_ax_b = arena.add(k, &[arena.mul(k, &[arena.int(k, 2), a_e, x]), b_e]);
    if sign > 0 {
        let sqrt_a = arena.fun(k, FunKind::Sqrt, &[rat_expr(arena, an, ad)]);
        let arg = arena.add(
            k,
            &[arena.mul(k, &[arena.int(k, 2), sqrt_a, root]), two_ax_b],
        );
        let log = arena.fun(k, FunKind::Log, &[arg]);
        Some(util::div(arena, k, log, sqrt_a))
    } else {
        let disc = b
            .mul(b, big)
            .sub(Coeff8::from_i128(4, big).mul(a, big).mul(c, big), big);
        let (dn, dd) = rational_of(arena, disc)?;
        if dn <= 0 {
            return None;
        }
        let sqrt_disc = arena.fun(k, FunKind::Sqrt, &[rat_expr(arena, dn, dd)]);
        let arg = util::div(arena, k, two_ax_b, sqrt_disc);
        let asin = arena.fun(k, FunKind::Asin, &[arg]);
        let sqrt_neg_a = arena.fun(k, FunKind::Sqrt, &[rat_expr(arena, -an, ad)]);
        Some(arena.neg(k, util::div(arena, k, asin, sqrt_neg_a)))
    }
}

/// `integral sqrt(q) dx` by the standard reduction.
fn integral_root(
    arena: &Arena,
    a: Coeff8,
    b: Coeff8,
    c: Coeff8,
    root: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let inv_root = integral_inv_root(arena, a, b, c, root, x)?;
    let a_e = arena.intern_int(k, a);
    let b_e = arena.intern_int(k, b);
    let two_ax_b = arena.add(k, &[arena.mul(k, &[arena.int(k, 2), a_e, x]), b_e]);
    let four_a = arena.mul(k, &[arena.int(k, 4), a_e]);
    let first = util::div(arena, k, arena.mul(k, &[two_ax_b, root]), four_a);
    let b2 = arena.mul(k, &[b_e, b_e]);
    let four_ac = arena.mul(k, &[arena.int(k, 4), a_e, arena.intern_int(k, c)]);
    let disc = arena.sub(k, four_ac, b2);
    let eight_a = arena.mul(k, &[arena.int(k, 8), a_e]);
    let coef = util::div(arena, k, disc, eight_a);
    Some(arena.add(k, &[first, arena.mul(k, &[coef, inv_root])]))
}

/// Solves the dense linear system `M c = r` over the rationals.
fn solve_linear(
    mut m: Vec<Vec<Coeff8>>,
    mut r: Vec<Coeff8>,
    big: &BigArena,
) -> Option<Vec<Coeff8>> {
    let n = m.len();
    if n == 0 || m.iter().any(|row| row.len() != n) || r.len() != n {
        return None;
    }
    for col in 0..n {
        let pivot = (col..n).find(|&row| !m[row][col].is_zero(big))?;
        if pivot != col {
            m.swap(pivot, col);
            r.swap(pivot, col);
        }
        let p = m[col][col];
        let inv = Coeff8::ONE.div(p, big)?;
        for j in col..n {
            m[col][j] = m[col][j].mul(inv, big);
        }
        r[col] = r[col].mul(inv, big);
        for row in 0..n {
            if row == col || m[row][col].is_zero(big) {
                continue;
            }
            let f = m[row][col];
            for j in col..n {
                m[row][j] = m[row][j].sub(f.mul(m[col][j], big), big);
            }
            r[row] = r[row].sub(f.mul(r[col], big), big);
        }
    }
    Some(r)
}

/// Fills the coefficients of `2 Q' q + Q q' + 2C` in the unknowns
/// `q_0..q_{dq}` and `C`.
fn reduction_matrix(
    dq: usize,
    a: Coeff8,
    b: Coeff8,
    c: Coeff8,
    rhs: &mut [Coeff8],
    m: &mut [Vec<Coeff8>],
    big: &BigArena,
) {
    let qc = [c, b, a];
    let rows = m.len();
    for k in 0..rows {
        for i in 1..=dq {
            let qidx = k as i64 - i as i64 + 1;
            if !(0..=2).contains(&qidx) {
                continue;
            }
            let qj = qc[qidx as usize];
            if qj.is_zero(big) {
                continue;
            }
            let coef = Coeff8::from_i128(2 * i as i128, big).mul(qj, big);
            m[k][i] = m[k][i].add(coef, big);
        }
        if k <= dq {
            m[k][k] = m[k][k].add(b, big);
        }
        if k >= 1 && k - 1 <= dq {
            let coef = Coeff8::from_i128(2, big).mul(a, big);
            m[k][k - 1] = m[k][k - 1].add(coef, big);
        }
    }
    let _ = rhs;
}

/// Reduction `integral P(x)/sqrt(q) dx = Q(x) sqrt(q) + C integral dx/sqrt(q)`.
fn reduce_p_over_root(
    arena: &Arena,
    p: &Dense,
    a: Coeff8,
    b: Coeff8,
    c: Coeff8,
    root: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let inv_root = integral_inv_root(arena, a, b, c, root, x)?;
    if p.len() <= 1 {
        let coef = p.first().copied().unwrap_or(Coeff8::ZERO);
        return Some(arena.mul(k, &[arena.intern_int(k, coef), inv_root]));
    }
    let dp = p.len() - 1;
    let dq = dp - 1;
    let n = dq + 2; // Q coeffs q_0..q_dq, then C.
    let rows = dp + 1;
    let mut m = vec![vec![Coeff8::ZERO; n]; rows];
    let mut rhs = vec![Coeff8::ZERO; rows];
    for (idx, slot) in rhs.iter_mut().enumerate() {
        let pk = p.get(idx).copied().unwrap_or(Coeff8::ZERO);
        *slot = pk.mul(Coeff8::from_i128(2, big), big);
    }
    reduction_matrix(dq, a, b, c, &mut rhs, &mut m, big);
    m[0][dq + 1] = Coeff8::from_i128(2, big);
    let solution = solve_linear(m, rhs, big)?;
    let q: Dense = solution[..=dq].to_vec();
    let con = solution[dq + 1];
    let q_expr = dpoly::dense_to_expr(arena, k, &q, x);
    let first = arena.mul(k, &[q_expr, root]);
    Some(arena.add(
        k,
        &[first, arena.mul(k, &[arena.intern_int(k, con), inv_root])],
    ))
}

/// Reduction `integral P(x) sqrt(q) dx = Q(x) sqrt(q) + C integral dx/sqrt(q)`.
fn reduce_p_times_root(
    arena: &Arena,
    p: &Dense,
    a: Coeff8,
    b: Coeff8,
    c: Coeff8,
    root: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let inv_root = integral_inv_root(arena, a, b, c, root, x)?;
    let dp = p.len().saturating_sub(1);
    let dq = dp + 1;
    let n = dq + 2; // Q coeffs q_0..q_dq, then C.
    let rows = dq + 2;
    let mut m = vec![vec![Coeff8::ZERO; n]; rows];
    let mut rhs = vec![Coeff8::ZERO; rows];
    // RHS = 2 * P * q.
    for (i, &pi) in p.iter().enumerate() {
        for (j, qj) in [c, b, a].into_iter().enumerate() {
            let idx = i + j;
            if idx >= rows {
                continue;
            }
            let coef = Coeff8::from_i128(2, big).mul(pi, big).mul(qj, big);
            rhs[idx] = rhs[idx].add(coef, big);
        }
    }
    reduction_matrix(dq, a, b, c, &mut rhs, &mut m, big);
    m[0][dq + 1] = Coeff8::from_i128(2, big);
    let solution = solve_linear(m, rhs, big)?;
    let q: Dense = solution[..=dq].to_vec();
    let con = solution[dq + 1];
    let q_expr = dpoly::dense_to_expr(arena, k, &q, x);
    let first = arena.mul(k, &[q_expr, root]);
    Some(arena.add(
        k,
        &[first, arena.mul(k, &[arena.intern_int(k, con), inv_root])],
    ))
}

/// Reduction `integral P(x)/q^(3/2) dx = Q(x)/sqrt(q)` with
/// `2 Q' q - Q q' = 2 P`.
fn reduce_p_over_root3(
    arena: &Arena,
    p: &Dense,
    a: Coeff8,
    b: Coeff8,
    c: Coeff8,
    root: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let dp = p.len().saturating_sub(1);
    let dq = dp + 1;
    let n = dq + 1;
    let rows = dq + 1;
    let mut m = vec![vec![Coeff8::ZERO; n]; rows];
    let mut rhs = vec![Coeff8::ZERO; rows];
    for (idx, slot) in rhs.iter_mut().enumerate() {
        let pk = p.get(idx).copied().unwrap_or(Coeff8::ZERO);
        *slot = pk.mul(Coeff8::from_i128(2, big), big);
    }
    let qc = [c, b, a];
    for k in 0..rows {
        for i in 1..=dq {
            let qidx = k as i64 - i as i64 + 1;
            if !(0..=2).contains(&qidx) {
                continue;
            }
            let qj = qc[qidx as usize];
            if qj.is_zero(big) {
                continue;
            }
            let coef = Coeff8::from_i128(2 * i as i128, big).mul(qj, big);
            m[k][i] = m[k][i].add(coef, big);
        }
        if k <= dq {
            m[k][k] = m[k][k].sub(b, big);
        }
        if k >= 1 && k - 1 <= dq {
            let coef = Coeff8::from_i128(2, big).mul(a, big);
            m[k][k - 1] = m[k][k - 1].sub(coef, big);
        }
    }
    let solution = solve_linear(m, rhs, big)?;
    let q: Dense = solution[..=dq].to_vec();
    let q_expr = dpoly::dense_to_expr(arena, k, &q, x);
    Some(util::div(arena, k, q_expr, root))
}
fn try_quadratic(arena: &Arena, expr: ExprId, var: SymbolId, depth: usize) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let atoms = quadratic_atoms(arena, expr, var);
    for (idx, (root, dense)) in atoms.into_iter().enumerate() {
        if idx >= 4 {
            break;
        }
        let a = dense[2];
        let b = dense[1];
        let c = dense[0];
        if a.is_zero(&arena.base_big) {
            continue;
        }
        let q = dpoly::dense_to_expr(arena, RegionKind::Base, &dense, var_expr);
        let normalized = normalize_half_powers(arena, expr, q, root);
        // Compact standard forms for a polynomial numerator and root^±1.
        if let Some((poly, power)) = split_root_factor(arena, normalized, root, var) {
            if let Some(p) = dpoly::expr_to_dense(arena, poly, var) {
                let candidate = match power {
                    1 => reduce_p_times_root(arena, &p, a, b, c, root, var_expr),
                    -1 => reduce_p_over_root(arena, &p, a, b, c, root, var_expr),
                    -3 => reduce_p_over_root3(arena, &p, a, b, c, root, var_expr),
                    0 => {
                        if normalized == root {
                            integral_root(arena, a, b, c, root, var_expr)
                        } else {
                            integral_inv_root(arena, a, b, c, root, var_expr)
                        }
                    }
                    _ => None,
                };
                if let Some(cand) = candidate {
                    let out = verify::tidy(arena, cand, var);
                    if verify::certify(arena, expr, out, var) {
                        return Some(out);
                    }
                }
            }
        }
        // Complete Euler fallback for arbitrary rational functions.
        if let Some(out) = try_euler(arena, normalized, var, root, &dense, expr, depth) {
            return Some(out);
        }
    }
    None
}

/// Splits `expr` as `poly(x) * root^power` with `power in {-1,0,1}`.
fn split_root_factor(
    arena: &Arena,
    expr: ExprId,
    root: ExprId,
    var: SymbolId,
) -> Option<(ExprId, i32)> {
    let k = RegionKind::Base;
    if expr == root {
        return Some((ExprId::ONE, 0));
    }
    let factors: Vec<ExprId> = if arena.op(expr) == Op::Mul {
        arena.children_of(expr).to_vec()
    } else {
        vec![expr]
    };
    let mut poly: Vec<ExprId> = Vec::new();
    let mut power = 0i32;
    for f in factors {
        if f == root {
            power += 1;
            continue;
        }
        if arena.op(f) == Op::Pow {
            let ch = arena.children_of(f);
            if ch.len() == 2 && ch[0] == root {
                if let Some(n) = util::int_value(arena, ch[1]) {
                    if n == -1 || n == 1 || n == -3 {
                        power += n as i32;
                        continue;
                    }
                }
            }
        }
        poly.push(f);
    }
    if !(power == -3 || power.abs() <= 1) {
        return None;
    }
    let poly_expr = arena.mul(k, &poly);
    let _ = var;
    Some((poly_expr, power))
}

/// Complete Euler substitutions for `R(x, sqrt(q))`.
fn try_euler(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    root: ExprId,
    q: &Dense,
    original: ExprId,
    depth: usize,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let var_expr = arena.intern_sym(k, var);
    let a = q[2];
    let b = q[1];
    let c = q[0];
    let (an, ad) = rational_of(arena, a)?;
    let (bn, bd) = rational_of(arena, b)?;
    let (cn, cd) = rational_of(arena, c)?;
    let a_e = rat_expr(arena, an, ad);
    let b_e = rat_expr(arena, bn, bd);
    let c_e = rat_expr(arena, cn, cd);
    let disc = b
        .mul(b, big)
        .sub(Coeff8::from_i128(4, big).mul(a, big).mul(c, big), big);
    let (dn, dd) = rational_of(arena, disc)?;
    let t_sym = util::fresh_symbol(arena, "__zym_euler", &[expr, root]);
    let t = arena.intern_sym(k, t_sym);
    // (x(t), sqrt(q)(t), t(x, sqrt(q)))
    let mut attempts: Vec<(ExprId, ExprId, ExprId)> = Vec::new();
    let sign_a = sign_of(arena, a)?;
    let sign_c = sign_of(arena, c)?;
    if sign_a > 0 {
        let sqrt_a = arena.fun(k, FunKind::Sqrt, &[a_e]);
        let den = arena.sub(k, b_e, arena.mul(k, &[arena.int(k, 2), sqrt_a, t]));
        let x_of = util::div(
            arena,
            k,
            arena.sub(k, arena.pow(k, t, arena.int(k, 2)), c_e),
            den,
        );
        let root_of = arena.add(k, &[arena.mul(k, &[sqrt_a, x_of]), t]);
        let x_of = zym_rules::simplify_fast(arena, zym_rules::rat_normal(arena, x_of));
        let root_of = zym_rules::simplify_fast(arena, zym_rules::rat_normal(arena, root_of));
        let t_inv = arena.sub(k, root, arena.mul(k, &[sqrt_a, var_expr]));
        attempts.push((x_of, root_of, t_inv));
    }
    if sign_c > 0 {
        let sqrt_c = arena.fun(k, FunKind::Sqrt, &[c_e]);
        let den = arena.sub(k, a_e, arena.pow(k, t, arena.int(k, 2)));
        let x_of = util::div(
            arena,
            k,
            arena.sub(k, arena.mul(k, &[arena.int(k, 2), sqrt_c, t]), b_e),
            den,
        );
        let root_of = arena.add(k, &[arena.mul(k, &[t, x_of]), sqrt_c]);
        let x_of = zym_rules::simplify_fast(arena, zym_rules::rat_normal(arena, x_of));
        let root_of = zym_rules::simplify_fast(arena, zym_rules::rat_normal(arena, root_of));
        let t_inv = util::div(arena, k, arena.sub(k, root, sqrt_c), var_expr);
        attempts.push((x_of, root_of, t_inv));
    }
    if dn > 0 && sign_a != 0 {
        let sqrt_disc = arena.fun(k, FunKind::Sqrt, &[rat_expr(arena, dn, dd)]);
        let two_a = arena.mul(k, &[arena.int(k, 2), a_e]);
        let r1 = util::div(arena, k, arena.sub(k, arena.neg(k, b_e), sqrt_disc), two_a);
        let r2 = util::div(
            arena,
            k,
            arena.add(k, &[arena.neg(k, b_e), sqrt_disc]),
            two_a,
        );
        let den = arena.sub(k, a_e, arena.pow(k, t, arena.int(k, 2)));
        let x_of = util::div(
            arena,
            k,
            arena.sub(
                k,
                arena.mul(k, &[a_e, r2]),
                arena.mul(k, &[r1, arena.pow(k, t, arena.int(k, 2))]),
            ),
            den,
        );
        let root_of = arena.mul(k, &[arena.sub(k, x_of, r1), t]);
        let x_of = zym_rules::simplify_fast(arena, zym_rules::rat_normal(arena, x_of));
        let root_of = zym_rules::simplify_fast(arena, zym_rules::rat_normal(arena, root_of));
        let t_inv = util::div(arena, k, root, arena.sub(k, var_expr, r1));
        attempts.push((x_of, root_of, t_inv));
    }
    for (x_of, root_of, t_inv) in attempts {
        let dx = zym_rules::diff(arena, x_of, t_sym);
        if util::is_zero(arena, dx) {
            continue;
        }
        let substituted = util::subs_nodes(arena, k, expr, &[(var_expr, x_of), (root, root_of)]);
        let mut integrand = arena.mul(k, &[substituted, dx]);
        integrand = zym_rules::rat_normal(arena, integrand);
        integrand = util::normalize_radicals(arena, integrand);
        integrand = zym_rules::simplify_fast(arena, zym_rules::expand(arena, integrand));
        integrand = zym_rules::cancel(arena, integrand);
        integrand = zym_rules::together(arena, integrand);
        integrand = zym_rules::expand(arena, integrand);
        integrand = zym_rules::simplify_fast(arena, integrand);
        integrand = zym_rules::simplify_fast(arena, zym_rules::rat_normal(arena, integrand));
        if arena.meta(integrand).n_ops > super::MAX_EXPR_OPS {
            continue;
        }
        if !util::free_of(arena, integrand, var) || integrand == expr {
            continue;
        }
        let inner = integrate_local(arena, integrand, t_sym, depth + 1);
        let Some(inner) = inner else {
            continue;
        };
        let back = util::subs_symbol(arena, k, inner, t_sym, t_inv);
        let out = verify::tidy(arena, back, var);
        if verify::certify(arena, original, out, var) {
            return Some(out);
        }
    }
    None
}

// ----------------------------------------------------------------------
// Chebyshev binomials
// ----------------------------------------------------------------------

fn try_chebyshev(arena: &Arena, expr: ExprId, var: SymbolId, depth: usize) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let factors: Vec<ExprId> = if arena.op(expr) == Op::Mul {
        arena.children_of(expr).to_vec()
    } else {
        vec![expr]
    };
    let mut base_expr: Option<ExprId> = None;
    let mut p: Option<(i128, i128)> = None;
    let mut rest: Vec<ExprId> = Vec::new();
    for &f in &factors {
        let radical = if arena.fun_kind(f) == Some(FunKind::Sqrt) {
            Some((arena.children_of(f)[0], (1i128, 2i128)))
        } else if arena.op(f) == Op::Pow {
            let ch = arena.children_of(f);
            if ch.len() == 2 && !util::free_of(arena, ch[0], var) {
                util::rational(arena, ch[1]).map(|r| (ch[0], r))
            } else {
                None
            }
        } else {
            None
        };
        if let Some((base, exp)) = radical {
            if base_expr.is_some() {
                return None;
            }
            if exp.1 != 1 {
                base_expr = Some(base);
                p = Some(exp);
                continue;
            }
        }
        rest.push(f);
    }
    let base = base_expr?;
    let (pn, pd) = p?;
    let p_dense = dpoly::expr_to_dense(arena, base, var)?;
    let nonzero: Vec<(usize, Coeff8)> = p_dense
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_zero(big))
        .map(|(i, c)| (i, *c))
        .collect();
    let (n, a, b) = match nonzero.as_slice() {
        [(0, a), (n, b)] if *n > 0 => (*n, *a, *b),
        [(n, b), (0, a)] if *n > 0 => (*n, *a, *b),
        _ => return None,
    };
    let rest_expr = arena.mul(k, &rest);
    let (m, coef) = monomial_in_var(arena, rest_expr, var)?;
    let (an, ad) = rational_of(arena, a)?;
    let (bn, bd) = rational_of(arena, b)?;
    let (cn, cd) = rational_of(arena, coef)?;
    let (r, qe) = (pn, pd);
    let n_i = n as i128;
    let m_i = m as i128;
    let k2_num = m_i + 1;
    let k2 = k2_num / n_i;
    let case2 = k2_num % n_i == 0 && k2 >= 1;
    let k3_num = (m_i + 1) * qe + pn * n_i;
    let k3_den = n_i * qe;
    let case3 = k3_den != 0 && k3_num % k3_den == 0;
    let k3 = k3_num / k3_den;
    let t_sym = util::fresh_symbol(arena, "__zym_cheb", &[expr, base]);
    let t = arena.intern_sym(k, t_sym);
    let tq = arena.pow(k, t, arena.int(k, qe as i64));
    let a_e = rat_expr(arena, an, ad);
    let b_e = rat_expr(arena, bn, bd);
    let coef_e = rat_expr(arena, cn, cd);
    let integrand = if case2 {
        let scale = util::div(
            arena,
            k,
            arena.int(k, qe as i64),
            arena.mul(k, &[arena.int(k, n as i64), b_e]),
        );
        let u_pow = arena.pow(k, t, arena.int(k, (r + qe - 1) as i64));
        let inner = util::div(arena, k, arena.sub(k, tq, a_e), b_e);
        let inner_pow = arena.pow(k, inner, arena.int(k, (k2 - 1) as i64));
        arena.mul(k, &[coef_e, scale, u_pow, inner_pow])
    } else if case3 {
        let scale = util::div(
            arena,
            k,
            arena.neg(k, arena.int(k, qe as i64)),
            arena.int(k, n as i64),
        );
        let a_pow = arena.pow(k, a_e, arena.int(k, k3 as i64));
        let u_pow = arena.pow(k, t, arena.int(k, (r + qe - 1) as i64));
        let inner_pow = arena.pow(k, arena.sub(k, tq, b_e), arena.int(k, (-(k3 + 1)) as i64));
        arena.mul(k, &[coef_e, scale, a_pow, u_pow, inner_pow])
    } else {
        return None;
    };
    let integrand = zym_rules::simplify_fast(arena, zym_rules::expand(arena, integrand));
    if !util::free_of(arena, integrand, var) {
        return None;
    }
    let inner = integrate_local(arena, integrand, t_sym, depth + 1)?;
    let radical = if pd == 2 {
        arena.fun(k, FunKind::Sqrt, &[base])
    } else {
        arena.pow(k, base, arena.rat(k, 1, pd as i64))
    };
    let back = util::subs_symbol(arena, k, inner, t_sym, radical);
    let out = verify::tidy(arena, back, var);
    if verify::certify(arena, expr, out, var) {
        Some(out)
    } else {
        None
    }
}
