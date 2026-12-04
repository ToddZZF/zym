//! Kernel-inverting and compositional substitution.
//!
//! The classic `u`-substitution only fires when `u` occurs literally and the
//! derivative `du` divides the integrand. The engine here goes further: for a
//! candidate kernel `u = g(x)` it *inverts* the chain of elementary operations
//! of `g` to recover `x = phi(u)`, rewrites the whole integrand as
//! `f(phi(u)) * phi'(u)`, simplifies, and only then recurses. This solves
//! nested targets such as
//!
//! ```text
//! integral exp(2x) atan(sqrt(exp(x) - 1)) dx
//! ```
//!
//! with `u = sqrt(exp(x) - 1)`, `x = log(u^2 + 1)`, which becomes the purely
//! transcendental `integral 2u(u^2 + 1) atan(u) du`.
//!
//! Inversion is deliberately structural and bounded: only a single variable
//! occurrence may be peeled per level (affine, unary function, rational power),
//! so an adversarial expression fails quickly instead of searching a solution
//! tree.

use zym_core::{Arena, ExprId, FunKind, Op, RegionKind, SymbolId};

use super::verify;
use crate::util;

const MAX_INVERSION_DEPTH: usize = 24;

/// Candidate substitutions ordered by usefulness: radicals and nested
/// transcendentals first (they are the compositional kernels), plain powers and
/// sums last.
fn candidates(arena: &Arena, expr: ExprId, var: SymbolId) -> Vec<ExprId> {
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    let mut out: Vec<(u8, ExprId)> = Vec::new();
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    let mut stack = vec![expr];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if id == var_expr || util::free_of(arena, id, var) {
            continue;
        }
        if id != expr && !arena.children_of(id).is_empty() {
            let rank = match arena.op(id) {
                Op::Fun => match arena.fun_kind(id) {
                    Some(FunKind::Sqrt) => 0,
                    Some(FunKind::Exp | FunKind::Log | FunKind::Atan | FunKind::Asin) => 1,
                    Some(_) => 2,
                    None => 5,
                },
                Op::Pow => {
                    let ch = arena.children_of(id);
                    if ch.len() == 2 && util::rational(arena, ch[1]).is_some_and(|(_, d)| d != 1) {
                        0
                    } else if ch.len() == 2
                        && util::rational(arena, ch[1]).is_some_and(|(n, _)| n < 0)
                    {
                        4
                    } else {
                        3
                    }
                }
                Op::Add | Op::Mul => 4,
                _ => 5,
            };
            out.push((rank, id));
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    out.sort_by_key(|&(rank, id)| (rank, arena.meta(id).n_ops));
    out.into_iter().map(|(_, id)| id).collect()
}

/// True when some function/power argument is non-affine in the variable. A
/// pure `sin(x)`, `log(x)` or `1/x` integrand cannot be improved by the
/// substitution tiers, so they are skipped (and reach the non-elementary exit
/// quickly).
fn has_composite_argument(arena: &Arena, expr: ExprId, var: SymbolId) -> bool {
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    let mut stack = vec![expr];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if util::free_of(arena, id, var) {
            continue;
        }
        match arena.op(id) {
            Op::Fun => {
                let ch = arena.children_of(id);
                if ch.len() == 1 && super::affine(arena, ch[0], var, var_expr).is_none() {
                    return true;
                }
            }
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() == 2
                    && util::free_of(arena, ch[1], var)
                    && super::affine(arena, ch[0], var, var_expr).is_none()
                {
                    return true;
                }
            }
            _ => {}
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    false
}
/// Full compositional substitution attempt.
pub(crate) fn try_substitution(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    if depth > super::MAX_DEPTH {
        return None;
    }
    if !has_composite_argument(arena, expr, var) {
        return None;
    }
    // Cheap literal `u`-substitution first: when `du` divides the integrand it
    // is both faster and produces the cleanest form.
    if let Some(v) = try_literal_substitution(arena, expr, var, depth) {
        return Some(v);
    }
    try_inverting_substitution(arena, expr, var, depth)
}

fn try_literal_substitution(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    const MAX_LITERAL: usize = 16;
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    let mut tried = 0usize;
    for u in candidates(arena, expr, var) {
        if tried >= MAX_LITERAL || !super::tick() {
            break;
        }
        tried += 1;
        if u == var_expr || u == expr {
            continue;
        }
        let du = zym_rules::diff(arena, u, var);
        if util::is_zero(arena, du) {
            continue;
        }
        let q = arena.mul(
            RegionKind::Base,
            &[
                expr,
                util::build_pow(arena, RegionKind::Base, du, arena.int(RegionKind::Base, -1)),
            ],
        );
        for variant in 0..2 {
            let q = if variant == 0 {
                q
            } else {
                zym_rules::cancel(arena, q)
            };
            let t_sym = util::fresh_symbol(arena, "__zym_u", &[q]);
            let t_expr = arena.intern_sym(RegionKind::Base, t_sym);
            let q_t = util::subs_nodes(arena, RegionKind::Base, q, &[(u, t_expr)]);
            let q_t = zym_rules::simplify_fast(
                arena,
                util::normalize_radicals(arena, zym_rules::rat_normal(arena, q_t)),
            );
            if !util::free_of(arena, q_t, var) {
                continue;
            }
            let Some(inner) = super::integrate_local(arena, q_t, t_sym, depth + 1) else {
                continue;
            };
            if arena.meta(inner).n_ops > super::MAX_EXPR_OPS || !super::tick() {
                continue;
            }
            let back = util::subs_symbol(arena, RegionKind::Base, inner, t_sym, u);
            if arena.meta(back).n_ops > super::MAX_EXPR_OPS {
                continue;
            }
            let out = verify::tidy(arena, back, var);
            if verify::certify(arena, expr, out, var) {
                return Some(out);
            }
        }
    }
    None
}

fn try_inverting_substitution(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    let mut tried = 0usize;
    for u in candidates(arena, expr, var) {
        if tried >= super::MAX_SUBSTITUTIONS || !super::tick() {
            break;
        }
        tried += 1;
        if util::is_zero(arena, zym_rules::diff(arena, u, var)) {
            continue;
        }
        let t_sym = util::fresh_symbol(arena, "__zym_inv", &[expr, u]);
        let t_expr = arena.intern_sym(RegionKind::Base, t_sym);
        let Some(phi) = invert_to_var(arena, u, var, t_expr, 0) else {
            continue;
        };
        // Validate the inverse before paying for a full rewrite.
        let check = util::subs_symbol(arena, RegionKind::Base, u, var, phi);
        let check = zym_rules::simplify_fast(arena, zym_rules::expand(arena, check));
        let neg_t = arena.neg(RegionKind::Base, t_expr);
        let abs_t = arena.fun(RegionKind::Base, FunKind::Abs, &[t_expr]);
        let inverse_ok = verify::zero_expr(arena, arena.sub(RegionKind::Base, check, t_expr), None)
            || verify::zero_expr(arena, arena.sub(RegionKind::Base, check, abs_t), None)
            || verify::zero_expr(
                arena,
                arena.add(RegionKind::Base, &[check, neg_t, abs_t]),
                None,
            );
        if !inverse_ok {
            continue;
        }
        let dphi = zym_rules::diff(arena, phi, t_sym);
        if util::is_zero(arena, dphi) {
            continue;
        }
        let rewritten = util::subs_symbol(arena, RegionKind::Base, expr, var, phi);
        let mut integrand = arena.mul(RegionKind::Base, &[rewritten, dphi]);
        integrand = collapse_exp_log(arena, integrand);
        integrand = replace_abs_of(arena, integrand, t_expr);
        integrand = util::normalize_radicals(arena, integrand);
        integrand = zym_rules::simplify_fast(arena, zym_rules::expand(arena, integrand));
        integrand = zym_rules::cancel(arena, integrand);
        integrand = zym_rules::together(arena, integrand);
        integrand = replace_abs_of(arena, integrand, t_expr);
        integrand = zym_rules::simplify_fast(arena, zym_rules::rat_normal(arena, integrand));
        if arena.meta(integrand).n_ops > super::MAX_EXPR_OPS {
            continue;
        }
        if !util::free_of(arena, integrand, var) || integrand == expr {
            continue;
        }
        let inner = super::integrate_local(arena, integrand, t_sym, depth + 1);
        let Some(inner) = inner else {
            continue;
        };
        if arena.meta(inner).n_ops > super::MAX_EXPR_OPS || !super::tick() {
            continue;
        }
        let back = util::subs_symbol(arena, RegionKind::Base, inner, t_sym, u);
        if arena.meta(back).n_ops > super::MAX_EXPR_OPS {
            continue;
        }
        if verify::certify(arena, expr, back, var) {
            return Some(verify::tidy(arena, back, var));
        }
    }
    None
}

/// `x = phi(t)` such that `expr[x := phi(t)] == t`, or `None` when the chain is
/// not invertible by the bounded structural rules.
fn invert_to_var(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    t: ExprId,
    depth: usize,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    if depth > MAX_INVERSION_DEPTH {
        return None;
    }
    let var_expr = arena.intern_sym(k, var);
    if expr == var_expr {
        return Some(t);
    }
    if util::free_of(arena, expr, var) {
        return None;
    }
    // Affine in the variable: x = (t - b) / a.
    if let Some(coeffs) = util::poly_coeffs(arena, expr, var, var_expr) {
        if coeffs.len() == 2 && !util::is_zero(arena, coeffs[1]) {
            let shifted = arena.sub(k, t, coeffs[0]);
            return Some(util::div(arena, k, shifted, coeffs[1]));
        }
        if coeffs.len() == 1 {
            return None;
        }
    }
    match arena.op(expr) {
        Op::Fun => {
            let kind = arena.fun_kind(expr)?;
            let args = arena.children_of(expr);
            if args.len() != 1 {
                return None;
            }
            let target = inverse_fun_target(arena, kind, t)?;
            return invert_to_var(arena, args[0], var, target, depth + 1);
        }
        Op::Pow => {
            let ch = arena.children_of(expr);
            if ch.len() != 2 || !util::free_of(arena, ch[1], var) {
                return None;
            }
            let (n, d) = util::rational(arena, ch[1])?;
            let target = inverse_power_target(arena, n, d, t)?;
            return invert_to_var(arena, ch[0], var, target, depth + 1);
        }
        Op::Add => {
            let children = arena.children_of(expr);
            let mut free_terms: Vec<ExprId> = Vec::new();
            let mut dep_terms: Vec<ExprId> = Vec::new();
            for &c in children {
                if util::free_of(arena, c, var) {
                    free_terms.push(c);
                } else {
                    dep_terms.push(c);
                }
            }
            if dep_terms.len() == 1 {
                let rest = arena.add(k, &free_terms);
                let target = arena.sub(k, t, rest);
                return invert_to_var(arena, dep_terms[0], var, target, depth + 1);
            }
            None
        }
        Op::Mul => {
            let children = arena.children_of(expr);
            let mut dep: Vec<ExprId> = Vec::new();
            let mut free: Vec<ExprId> = Vec::new();
            for &c in children {
                if util::free_of(arena, c, var) {
                    free.push(c);
                } else {
                    dep.push(c);
                }
            }
            if dep.len() == 1 {
                let scale = arena.mul(k, &free);
                let target = util::div(arena, k, t, scale);
                return invert_to_var(arena, dep[0], var, target, depth + 1);
            }
            None
        }
        _ => None,
    }
}

/// Target value for the argument of an invertible unary function.
fn inverse_fun_target(arena: &Arena, kind: FunKind, t: ExprId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let f = |kind: FunKind| arena.fun(k, kind, &[t]);
    let one = ExprId::ONE;
    let target = match kind {
        FunKind::Exp => f(FunKind::Log),
        FunKind::Log => f(FunKind::Exp),
        FunKind::Sin | FunKind::Asin => f(FunKind::Asin),
        FunKind::Cos => {
            // acos(t) = pi/2 - asin(t) is not needed for the corpus; the
            // principal asin branch is the useful inverse.
            f(FunKind::Asin)
        }
        FunKind::Tan | FunKind::Atan => f(FunKind::Atan),
        FunKind::Sinh => {
            // asinh(t) = log(t + sqrt(t^2 + 1)).
            let t2 = arena.pow(k, t, arena.int(k, 2));
            let root = arena.fun(k, FunKind::Sqrt, &[arena.add(k, &[t2, one])]);
            arena.fun(k, FunKind::Log, &[arena.add(k, &[t, root])])
        }
        FunKind::Cosh => {
            // acosh(t) = log(t + sqrt(t^2 - 1)).
            let t2 = arena.pow(k, t, arena.int(k, 2));
            let root = arena.fun(k, FunKind::Sqrt, &[arena.sub(k, t2, one)]);
            arena.fun(k, FunKind::Log, &[arena.add(k, &[t, root])])
        }
        FunKind::Tanh => {
            // atanh(t) = log((1+t)/(1-t))/2.
            let ratio = util::div(arena, k, arena.add(k, &[one, t]), arena.sub(k, one, t));
            arena.mul(
                k,
                &[arena.rat(k, 1, 2), arena.fun(k, FunKind::Log, &[ratio])],
            )
        }
        FunKind::Sqrt => arena.pow(k, t, arena.int(k, 2)),
        FunKind::Cot => {
            let at = f(FunKind::Atan);
            util::div(arena, k, one, at)
        }
        FunKind::Sec => {
            let asin = f(FunKind::Asin);
            util::div(arena, k, one, asin)
        }
        FunKind::Csc => {
            let asin = f(FunKind::Asin);
            util::div(arena, k, one, asin)
        }
        _ => return None,
    };
    Some(target)
}

/// Target value for the base of `base^(n/d) = t`.
fn inverse_power_target(arena: &Arena, n: i128, d: i128, t: ExprId) -> Option<ExprId> {
    let k = RegionKind::Base;
    if n == 0 {
        return None;
    }
    // 1 / t for the reciprocal.
    if n == -1 && d == 1 {
        return Some(util::div(arena, k, ExprId::ONE, t));
    }
    // `t^(1/p)` for p = n/d. Keep the exponent rational; the canonical
    // simplifier rewrites `t^(1/2)` to `sqrt(t)` where appropriate.
    let (num, den) = (-d, n);
    let exp = arena.rat(k, num as i64, den as i64);
    Some(arena.pow(k, t, exp))
}

/// On the principal branch of a radical inverse the new variable is
/// non-negative, so `Abs(t)` may be replaced by `t` before integration.
fn replace_abs_of(arena: &Arena, expr: ExprId, t: ExprId) -> ExprId {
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
        let out = if arena.fun_kind(node) == Some(FunKind::Abs) && kids.len() == 1 && kids[0] == t {
            t
        } else {
            node
        };
        memo.insert(id, out);
    }
    memo.get(&expr).copied().unwrap_or(expr)
}
/// Folds `exp(c * log(u))` into `u^c` (rational `c`), bottom-up.
pub(crate) fn collapse_exp_log(arena: &Arena, expr: ExprId) -> ExprId {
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
        let out = if arena.fun_kind(node) == Some(FunKind::Exp) {
            let args = arena.children_of(node);
            if args.len() == 1 {
                match log_coefficient(arena, args[0]) {
                    Some((c, u)) => match util::rational(arena, c) {
                        Some((n, d)) => {
                            let exp = arena.rat(k, n as i64, d as i64);
                            arena.pow(k, u, exp)
                        }
                        None => node,
                    },
                    None => node,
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

/// Splits `arg` as `c * log(u)` with `c` free of the integration variable.
fn log_coefficient(arena: &Arena, arg: ExprId) -> Option<(ExprId, ExprId)> {
    let k = RegionKind::Base;
    let factors: Vec<ExprId> = if arena.op(arg) == Op::Mul {
        arena.children_of(arg).to_vec()
    } else {
        vec![arg]
    };
    let mut coeff: Vec<ExprId> = Vec::new();
    let mut log: Option<ExprId> = None;
    for &f in &factors {
        if arena.fun_kind(f) == Some(FunKind::Log) {
            let ch = arena.children_of(f);
            if ch.len() != 1 || log.is_some() {
                return None;
            }
            log = Some(ch[0]);
        } else {
            coeff.push(f);
        }
    }
    let u = log?;
    Some((arena.mul(k, &coeff), u))
}
