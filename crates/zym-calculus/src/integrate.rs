//! Tiered symbolic integration and definite integration.
//!
//! Pipeline (each tier is exact; failure falls through to the next):
//!
//! 1. linearity, constant factors and the elementary table;
//! 2. complete rational integration: division, Hermite reduction (Bronstein,
//!    *Symbolic Integration I*, ch. 2.2), square-free factorization, real
//!    quadratic log/atan forms and Rothstein–Trager residues;
//! 3. `u`-substitution;
//! 4. bounded integration by parts (LIATE) with cycle detection;
//! 5. trigonometric power reduction.
//!
//! When no tier succeeds the public entry points return an inert
//! `ExtKind::Integral` node.

use zym_core::{Arena, BigArena, Coeff8, ConstId, ExprId, FunKind, Op, RegionKind, SymbolId};
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::MPoly;
use zym_poly::Ordering;

use crate::dpoly::{self, Dense};
use crate::util;
use crate::Direction;

const MAX_DEPTH: usize = 10;
/// Bounded integration-by-parts recursion (LIATE).
const MAX_IBP_DEPTH: usize = 6;
const MAX_SUBSTITUTIONS: usize = 32;

// ----------------------------------------------------------------------
// Public entry points
// ----------------------------------------------------------------------

/// Indefinite integral of `expr` with respect to `var`.
///
/// Returns the exact antiderivative or the canonical inert
/// `ExtKind::Integral` node when the function is outside the supported
/// fragment (for example `exp(-x^2)` or `sin(x)/x`).
pub fn integrate(arena: &Arena, expr: ExprId, var: SymbolId) -> ExprId {
    let _stage = zym_core::stage::timer("calc_integrate");
    let local = zym_core::private_arena();
    let Some(local_expr) = local.copy_expr_from(arena, expr, RegionKind::Base) else {
        return crate::inert::inert_integral(arena, RegionKind::Base, expr, var, None);
    };
    let local_var = local.symbols.intern(arena.symbols.name(var));
    match integrate_local(&local, local_expr, local_var, 0) {
        Some(v) => arena
            .copy_expr_from(&local, v, RegionKind::Base)
            .unwrap_or_else(|| {
                crate::inert::inert_integral(arena, RegionKind::Base, expr, var, None)
            }),
        None => crate::inert::inert_integral(arena, RegionKind::Base, expr, var, None),
    }
}

/// Definite integral `integral_lo^hi expr dvar`.
///
/// The pole guard refuses a naive fundamental-theorem evaluation across an
/// interior singularity: a double divergence with the same sign gives
/// `+oo` / `-oo`, anything else stays inert.
pub fn definite_integrate(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
) -> ExprId {
    let _stage = zym_core::stage::timer("calc_definite_integrate");
    let local = zym_core::private_arena();
    let (Some(local_expr), Some(local_lo), Some(local_hi)) = (
        local.copy_expr_from(arena, expr, RegionKind::Base),
        local.copy_expr_from(arena, lo, RegionKind::Base),
        local.copy_expr_from(arena, hi, RegionKind::Base),
    ) else {
        return crate::inert::inert_integral(arena, RegionKind::Base, expr, var, Some((lo, hi)));
    };
    let local_var = local.symbols.intern(arena.symbols.name(var));
    match definite_local(&local, local_expr, local_var, local_lo, local_hi) {
        Some(v) => arena
            .copy_expr_from(&local, v, RegionKind::Base)
            .unwrap_or_else(|| {
                crate::inert::inert_integral(arena, RegionKind::Base, expr, var, Some((lo, hi)))
            }),
        None => crate::inert::inert_integral(arena, RegionKind::Base, expr, var, Some((lo, hi))),
    }
}

// ----------------------------------------------------------------------
// Indefinite integration
// ----------------------------------------------------------------------

fn integrate_local(arena: &Arena, expr: ExprId, var: SymbolId, depth: usize) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    if util::free_of(arena, expr, var) {
        return Some(arena.mul(RegionKind::Base, &[expr, var_expr]));
    }
    // Linearity over sums.
    if arena.op(expr) == Op::Add {
        let children = arena.children_of(expr).to_vec();
        let mut parts = Vec::with_capacity(children.len());
        for c in children {
            parts.push(integrate_local(arena, c, var, depth + 1)?);
        }
        return Some(arena.add(RegionKind::Base, &parts));
    }
    // Constant factors.
    if arena.op(expr) == Op::Mul {
        let children = arena.children_of(expr).to_vec();
        let mut consts: Vec<ExprId> = Vec::new();
        let mut deps: Vec<ExprId> = Vec::new();
        for c in children {
            if util::free_of(arena, c, var) {
                consts.push(c);
            } else {
                deps.push(c);
            }
        }
        if !consts.is_empty() && !deps.is_empty() {
            let inner = arena.mul(RegionKind::Base, &deps);
            let f = integrate_local(arena, inner, var, depth + 1)?;
            let mut factors = consts;
            factors.push(f);
            return Some(arena.mul(RegionKind::Base, &factors));
        }
    }
    // Elementary table.
    if let Some(v) = {
        let _t = zym_core::stage::timer("integrate_table");
        table(arena, expr, var, var_expr)
    } {
        return Some(zym_rules::simplify_fast(arena, v));
    }
    // Rational functions.
    if let Some(v) = {
        let _t = zym_core::stage::timer("integrate_rational_try");
        integrate_rational(arena, expr, var, var_expr)
    } {
        return Some(zym_rules::simplify_fast(arena, v));
    }
    // u-substitution.
    if let Some(v) = {
        let _t = zym_core::stage::timer("integrate_usub_try");
        integrate_substitution(arena, expr, var, depth)
    } {
        return Some(zym_rules::simplify_fast(arena, v));
    }
    // Integration by parts.
    if let Some(v) = {
        let _t = zym_core::stage::timer("integrate_parts_try");
        integrate_parts(arena, expr, var, depth)
    } {
        return Some(zym_rules::simplify_fast(arena, v));
    }
    // Trigonometric power reduction.
    if let Some(v) = {
        let _t = zym_core::stage::timer("integrate_trig_try");
        integrate_trig_powers(arena, expr, var, depth)
    } {
        return Some(zym_rules::simplify_fast(arena, v));
    }
    None
}

// ----------------------------------------------------------------------
// Polynomial-in-the-variable helpers
// ----------------------------------------------------------------------

fn affine(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    var_expr: ExprId,
) -> Option<(ExprId, ExprId)> {
    let coeffs = util::poly_coeffs(arena, expr, var, var_expr)?;
    if coeffs.len() != 2 || util::is_zero(arena, coeffs[1]) {
        return None;
    }
    Some((coeffs[1], coeffs[0]))
}

fn quadratic(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    var_expr: ExprId,
) -> Option<(ExprId, ExprId, ExprId)> {
    let coeffs = util::poly_coeffs(arena, expr, var, var_expr)?;
    if coeffs.len() != 3 || util::is_zero(arena, coeffs[2]) {
        return None;
    }
    Some((coeffs[2], coeffs[1], coeffs[0]))
}

fn integrate_dense(arena: &Arena, poly: &Dense, var_expr: ExprId) -> ExprId {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let mut terms: Vec<ExprId> = Vec::with_capacity(poly.len());
    for (i, &c) in poly.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        let ce = arena.intern_int(k, c);
        let p = arena.pow(k, var_expr, arena.int(k, (i + 1) as i64));
        terms.push(util::div(
            arena,
            k,
            arena.mul(k, &[ce, p]),
            arena.int(k, (i + 1) as i64),
        ));
    }
    arena.add(k, &terms)
}

fn integrate_poly(arena: &Arena, coeffs: &[ExprId], var_expr: ExprId) -> ExprId {
    let k = RegionKind::Base;
    let mut terms: Vec<ExprId> = Vec::with_capacity(coeffs.len());
    for (i, &c) in coeffs.iter().enumerate() {
        if util::is_zero(arena, c) {
            continue;
        }
        let p = arena.pow(k, var_expr, arena.int(k, (i + 1) as i64));
        terms.push(util::div(
            arena,
            k,
            arena.mul(k, &[c, p]),
            arena.int(k, (i + 1) as i64),
        ));
    }
    arena.add(k, &terms)
}

// ----------------------------------------------------------------------
// Elementary table
// ----------------------------------------------------------------------

fn table(arena: &Arena, expr: ExprId, var: SymbolId, var_expr: ExprId) -> Option<ExprId> {
    let k = RegionKind::Base;
    if let Some(coeffs) = util::poly_coeffs(arena, expr, var, var_expr) {
        return Some(integrate_poly(arena, &coeffs, var_expr));
    }
    match arena.op(expr) {
        Op::Pow => {
            let ch = arena.children_of(expr);
            if ch.len() != 2 || !util::free_of(arena, ch[1], var) {
                return None;
            }
            let (n, d) = util::rational(arena, ch[1])?;
            let base = ch[0];
            // `(a x + b)^p`.
            if let Some((a, _b)) = affine(arena, base, var, var_expr) {
                if n == -1 && d == 1 {
                    let log = arena.fun(k, FunKind::Log, &[base]);
                    return Some(util::div(arena, k, log, a));
                }
                let n64 = i64::try_from(n).ok();
                let d64 = i64::try_from(d).ok();
                if d == 1 {
                    let n64 = n64?;
                    let power = arena.pow(k, base, arena.int(k, n64 + 1));
                    let denom = arena.mul(k, &[a, arena.int(k, n64 + 1)]);
                    return Some(util::div(arena, k, power, denom));
                }
                // Rational exponent p = n/d: (a x + b)^(p+1) * d / (a (n+d)).
                let (n64, d64) = (n64?, d64?);
                let new_exp = arena.rat(k, n64 + d64, d64);
                let power = arena.pow(k, base, new_exp);
                let factor = util::div(arena, k, arena.int(k, d64), arena.int(k, n64 + d64));
                let scale = arena.mul(k, &[factor, power]);
                return Some(util::div(arena, k, scale, a));
            }
            // `1 / quadratic`.
            if n == -1 && d == 1 {
                if let Some((aa, bb, cc)) = quadratic(arena, base, var, var_expr) {
                    return integrate_quadratic_recip(arena, aa, bb, cc, var_expr);
                }
            }
            // `1 / sqrt(quadratic)`.
            if n == -1 && d == 2 {
                if let Some((aa, bb, cc)) = quadratic(arena, base, var, var_expr) {
                    return integrate_quadratic_root(arena, aa, bb, cc, var_expr);
                }
            }
            // Powers of sec/csc.
            if let Some(fk) = arena.fun_kind(base) {
                let args = arena.children_of(base);
                if args.len() == 1 {
                    let u = args[0];
                    if let Some((a, _b)) = affine(arena, u, var, var_expr) {
                        if n == 2 && d == 1 {
                            match fk {
                                FunKind::Sec => {
                                    let t = arena.fun(k, FunKind::Tan, &[u]);
                                    return Some(util::div(arena, k, t, a));
                                }
                                FunKind::Csc => {
                                    let t = arena.fun(k, FunKind::Cot, &[u]);
                                    return Some(arena.neg(k, util::div(arena, k, t, a)));
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            None
        }
        Op::Fun => {
            let kind = arena.fun_kind(expr)?;
            let args = arena.children_of(expr);
            if args.len() != 1 {
                return None;
            }
            let u = args[0];
            let (a, _b) = affine(arena, u, var, var_expr)?;
            let neg = |e: ExprId| arena.neg(k, e);
            let scale = |e: ExprId| util::div(arena, k, e, a);
            match kind {
                FunKind::Exp => Some(scale(expr)),
                FunKind::Sin => Some(neg(scale(arena.fun(k, FunKind::Cos, &[u])))),
                FunKind::Cos => Some(scale(arena.fun(k, FunKind::Sin, &[u]))),
                FunKind::Tan => {
                    let l = arena.fun(k, FunKind::Log, &[arena.fun(k, FunKind::Cos, &[u])]);
                    Some(neg(scale(l)))
                }
                FunKind::Cot => {
                    let l = arena.fun(k, FunKind::Log, &[arena.fun(k, FunKind::Sin, &[u])]);
                    Some(scale(l))
                }
                FunKind::Sec => {
                    let s = arena.fun(k, FunKind::Sec, &[u]);
                    let t = arena.fun(k, FunKind::Tan, &[u]);
                    Some(scale(arena.fun(k, FunKind::Log, &[arena.add(k, &[s, t])])))
                }
                FunKind::Csc => {
                    let s = arena.fun(k, FunKind::Csc, &[u]);
                    let t = arena.fun(k, FunKind::Cot, &[u]);
                    Some(neg(scale(arena.fun(
                        k,
                        FunKind::Log,
                        &[arena.sub(k, s, t)],
                    ))))
                }
                FunKind::Sinh => Some(scale(arena.fun(k, FunKind::Cosh, &[u]))),
                FunKind::Cosh => Some(scale(arena.fun(k, FunKind::Sinh, &[u]))),
                FunKind::Tanh => {
                    let l = arena.fun(k, FunKind::Log, &[arena.fun(k, FunKind::Cosh, &[u])]);
                    Some(scale(l))
                }
                FunKind::Log => {
                    let body =
                        arena.sub(k, arena.mul(k, &[u, arena.fun(k, FunKind::Log, &[u])]), u);
                    Some(scale(body))
                }
                FunKind::Atan => {
                    let one_plus = arena.add(k, &[ExprId::ONE, arena.pow(k, u, arena.int(k, 2))]);
                    let log = arena.fun(k, FunKind::Log, &[one_plus]);
                    let body = arena.sub(
                        k,
                        arena.mul(k, &[u, expr]),
                        arena.mul(k, &[arena.rat(k, 1, 2), log]),
                    );
                    Some(scale(body))
                }
                FunKind::Asin => {
                    let root = arena.fun(
                        k,
                        FunKind::Sqrt,
                        &[arena.sub(k, ExprId::ONE, arena.pow(k, u, arena.int(k, 2)))],
                    );
                    let body = arena.add(k, &[arena.mul(k, &[u, expr]), root]);
                    Some(scale(body))
                }
                _ => None,
            }
        }
        Op::Mul => {
            // sec(u) tan(u) and csc(u) cot(u).
            let children = arena.children_of(expr);
            if children.len() == 2 {
                let (k0, k1) = (arena.fun_kind(children[0]), arena.fun_kind(children[1]));
                let pair = match (k0, k1) {
                    (Some(FunKind::Sec), Some(FunKind::Tan))
                    | (Some(FunKind::Tan), Some(FunKind::Sec)) => Some((FunKind::Sec, 1i8)),
                    (Some(FunKind::Csc), Some(FunKind::Cot))
                    | (Some(FunKind::Cot), Some(FunKind::Csc)) => Some((FunKind::Csc, -1i8)),
                    _ => None,
                };
                if let Some((target, sign)) = pair {
                    let u0 = arena.children_of(children[0])[0];
                    let u1 = arena.children_of(children[1])[0];
                    if u0 == u1 {
                        if let Some((a, _)) = affine(arena, u0, var, var_expr) {
                            let val = util::div(arena, k, arena.fun(k, target, &[u0]), a);
                            return Some(if sign < 0 { arena.neg(k, val) } else { val });
                        }
                    }
                }
            }
            None
        }
        _ => None,
    }
}

/// `integral dx / (A x^2 + B x + C)`.
fn integrate_quadratic_recip(
    arena: &Arena,
    aa: ExprId,
    bb: ExprId,
    cc: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let disc = arena.sub(
        k,
        arena.pow(k, bb, arena.int(k, 2)),
        arena.mul(k, &[arena.int(k, 4), aa, cc]),
    );
    let disc = zym_rules::simplify_fast(arena, disc);
    let disc_sign = match util::rational(arena, disc) {
        Some((n, _)) => {
            if n > 0 {
                1
            } else if n < 0 {
                -1
            } else {
                0
            }
        }
        None => {
            if arena.ask(disc, zym_core::Predicate::Positive).is_true() {
                1
            } else if arena.ask(disc, zym_core::Predicate::Negative).is_true() {
                -1
            } else {
                return None;
            }
        }
    };
    let two_a_x_b = arena.add(k, &[arena.mul(k, &[arena.int(k, 2), aa, x]), bb]);
    if disc_sign == 0 {
        return Some(util::div(arena, k, arena.int(k, -2), two_a_x_b));
    }
    let root = arena.fun(k, FunKind::Sqrt, &[arena.fun(k, FunKind::Abs, &[disc])]);
    if disc_sign < 0 {
        let arg = util::div(arena, k, two_a_x_b, root);
        let at = arena.fun(k, FunKind::Atan, &[arg]);
        Some(util::div(
            arena,
            k,
            arena.mul(k, &[arena.int(k, 2), at]),
            root,
        ))
    } else {
        let num = arena.sub(k, two_a_x_b, root);
        let den = arena.add(k, &[two_a_x_b, root]);
        let l = arena.fun(k, FunKind::Log, &[util::div(arena, k, num, den)]);
        Some(util::div(arena, k, l, root))
    }
}

/// `integral dx / sqrt(A x^2 + B x + C)`.
fn integrate_quadratic_root(
    arena: &Arena,
    aa: ExprId,
    bb: ExprId,
    cc: ExprId,
    x: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let a_sign = match util::rational(arena, aa) {
        Some((n, _)) => {
            if n > 0 {
                1
            } else if n < 0 {
                -1
            } else {
                return None;
            }
        }
        None => {
            if arena.ask(aa, zym_core::Predicate::Positive).is_true() {
                1
            } else if arena.ask(aa, zym_core::Predicate::Negative).is_true() {
                -1
            } else {
                return None;
            }
        }
    };
    let disc = arena.sub(
        k,
        arena.pow(k, bb, arena.int(k, 2)),
        arena.mul(k, &[arena.int(k, 4), aa, cc]),
    );
    let disc = zym_rules::simplify_fast(arena, disc);
    let two_a_x_b = arena.add(k, &[arena.mul(k, &[arena.int(k, 2), aa, x]), bb]);
    let q = arena.add(
        k,
        &[
            arena.mul(k, &[aa, arena.pow(k, x, arena.int(k, 2))]),
            arena.mul(k, &[bb, x]),
            cc,
        ],
    );
    if a_sign > 0 {
        let root = arena.fun(k, FunKind::Sqrt, &[arena.mul(k, &[aa, q])]);
        let arg = arena.add(k, &[two_a_x_b, arena.mul(k, &[arena.int(k, 2), root])]);
        let l = arena.fun(k, FunKind::Log, &[arg]);
        Some(util::div(arena, k, l, arena.fun(k, FunKind::Sqrt, &[aa])))
    } else {
        let disc_positive = match util::rational(arena, disc) {
            Some((n, _)) => n > 0,
            None => arena.ask(disc, zym_core::Predicate::Positive).is_true(),
        };
        if !disc_positive {
            return None;
        }
        let root = arena.fun(k, FunKind::Sqrt, &[disc]);
        let arg = util::div(arena, k, two_a_x_b, root);
        let as_val = arena.fun(k, FunKind::Asin, &[arg]);
        let scale = arena.fun(k, FunKind::Sqrt, &[arena.neg(k, aa)]);
        Some(arena.neg(k, util::div(arena, k, as_val, scale)))
    }
}

// ----------------------------------------------------------------------
// u-substitution
// ----------------------------------------------------------------------

fn candidate_nodes(arena: &Arena, expr: ExprId, var: SymbolId) -> Vec<ExprId> {
    let mut out = Vec::new();
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    let mut stack: Vec<ExprId> = arena.children_of(expr).to_vec();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if util::free_of(arena, id, var) {
            continue;
        }
        if !arena.children_of(id).is_empty() {
            out.push(id);
        }
        for &c in arena.children_of(id) {
            stack.push(c);
        }
    }
    out
}

/// True when the expression contains a variable-dependent `f(g(x))` (or
/// `g(x)^p`) whose inner `g` is not affine in `x`.
fn has_composite_argument(arena: &Arena, expr: ExprId, var: SymbolId, var_expr: ExprId) -> bool {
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
                if ch.len() == 1 && affine(arena, ch[0], var, var_expr).is_none() {
                    return true;
                }
            }
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() == 2
                    && util::free_of(arena, ch[1], var)
                    && affine(arena, ch[0], var, var_expr).is_none()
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

fn integrate_substitution(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    // A u-substitution only has a chance when some variable-dependent
    // function argument (or power base) is not affine. Integrands like
    // `exp(2x) cos(3x)` are handled by the table/parts engines and would
    // otherwise pay for a full candidate scan and a failed recursion.
    if !has_composite_argument(arena, expr, var, var_expr) {
        return None;
    }
    let candidates = candidate_nodes(arena, expr, var);
    for (idx, u) in candidates.into_iter().enumerate() {
        if idx >= MAX_SUBSTITUTIONS {
            break;
        }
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
            if !util::free_of(arena, q_t, var) {
                continue;
            }
            let Some(inner) = integrate_local(arena, q_t, t_sym, depth + 1) else {
                continue;
            };
            let back = util::subs_symbol(arena, RegionKind::Base, inner, t_sym, u);
            if back == expr {
                continue;
            }
            return Some(back);
        }
    }
    None
}

// ----------------------------------------------------------------------
// Integration by parts
// ----------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpecialKind {
    ExpTrig,
    Inverse,
}

fn special_kind(arena: &Arena, f: ExprId) -> Option<SpecialKind> {
    match arena.op(f) {
        Op::Fun => match arena.fun_kind(f)? {
            FunKind::Exp | FunKind::Sin | FunKind::Cos => Some(SpecialKind::ExpTrig),
            FunKind::Log | FunKind::Atan | FunKind::Asin => Some(SpecialKind::Inverse),
            _ => None,
        },
        Op::Pow => {
            let ch = arena.children_of(f);
            if ch.len() == 2 && arena.fun_kind(ch[0]) == Some(FunKind::Log) {
                Some(SpecialKind::Inverse)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn integrate_parts(arena: &Arena, expr: ExprId, var: SymbolId, depth: usize) -> Option<ExprId> {
    let _stage = zym_core::stage::timer("calc_integrate_ibp");
    if depth > MAX_IBP_DEPTH {
        return None;
    }
    let k = RegionKind::Base;
    let expanded = zym_rules::expand(arena, expr);
    let factors: Vec<ExprId> = if arena.op(expanded) == Op::Mul {
        arena.children_of(expanded).to_vec()
    } else {
        vec![expanded]
    };
    if factors.len() < 2 {
        return None;
    }
    if let Some(v) = cyclic_exp_trig(arena, &factors, var) {
        return Some(v);
    }
    let var_expr = arena.intern_sym(k, var);
    let mut specials: Vec<(ExprId, SpecialKind)> = Vec::new();
    let mut polys: Vec<ExprId> = Vec::new();
    for &f in &factors {
        if let Some(kind) = special_kind(arena, f) {
            specials.push((f, kind));
        } else if util::poly_coeffs(arena, f, var, var_expr).is_some() {
            polys.push(f);
        } else {
            return None;
        }
    }
    if specials.len() != 1 || polys.is_empty() {
        return None;
    }
    let (special, kind) = specials[0];
    let poly = arena.mul(k, &polys);
    let (u, dv) = match kind {
        SpecialKind::ExpTrig => (poly, special),
        SpecialKind::Inverse => (special, poly),
    };
    let v = integrate_local(arena, dv, var, depth + 1)?;
    let du = zym_rules::diff(arena, u, var);
    if util::is_zero(arena, du) {
        return None;
    }
    let prod = arena.mul(k, &[v, du]);
    let inner = integrate_local(arena, prod, var, depth + 1)?;
    let uv = arena.mul(k, &[u, v]);
    Some(arena.sub(k, uv, inner))
}

/// Closed forms for `exp(a x + b) sin(c x + d)` and the cosine variant.
fn cyclic_exp_trig(arena: &Arena, factors: &[ExprId], var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let mut exp_arg: Option<ExprId> = None;
    let mut trig: Option<(FunKind, ExprId)> = None;
    for &f in factors {
        match arena.fun_kind(f) {
            Some(FunKind::Exp) => {
                if exp_arg.is_some() {
                    return None;
                }
                exp_arg = Some(arena.children_of(f)[0]);
            }
            Some(kind @ (FunKind::Sin | FunKind::Cos)) => {
                if trig.is_some() {
                    return None;
                }
                trig = Some((kind, arena.children_of(f)[0]));
            }
            _ => return None,
        }
    }
    let (alpha, (trig_kind, beta)) = (exp_arg?, trig?);
    let (a, _) = affine(arena, alpha, var, var_expr)?;
    let (c, _) = affine(arena, beta, var, var_expr)?;
    let a2 = arena.pow(k, a, arena.int(k, 2));
    let c2 = arena.pow(k, c, arena.int(k, 2));
    let denom = arena.add(k, &[a2, c2]);
    if util::is_zero(arena, denom) {
        return None;
    }
    let exp = arena.fun(k, FunKind::Exp, &[alpha]);
    let sin = arena.fun(k, FunKind::Sin, &[beta]);
    let cos = arena.fun(k, FunKind::Cos, &[beta]);
    let body = match trig_kind {
        FunKind::Sin => arena.sub(k, arena.mul(k, &[a, sin]), arena.mul(k, &[c, cos])),
        _ => arena.add(k, &[arena.mul(k, &[a, cos]), arena.mul(k, &[c, sin])]),
    };
    Some(util::div(arena, k, arena.mul(k, &[exp, body]), denom))
}

// ----------------------------------------------------------------------
// Trigonometric power reduction
// ----------------------------------------------------------------------

/// Product-to-sum reduction for `sin(A) cos(B)`, `cos(A) cos(B)` and
/// `sin(A) sin(B)` with affine `A`, `B`.
fn product_to_sum(arena: &Arena, expr: ExprId, var: SymbolId, depth: usize) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let expanded = zym_rules::expand(arena, expr);
    if arena.op(expanded) != Op::Mul {
        return None;
    }
    let factors = arena.children_of(expanded).to_vec();
    if factors.len() != 2 {
        return None;
    }
    let kind_of = |f: ExprId| -> Option<(FunKind, ExprId)> {
        let kind = arena.fun_kind(f)?;
        if !matches!(kind, FunKind::Sin | FunKind::Cos) {
            return None;
        }
        let args = arena.children_of(f);
        if args.len() != 1 {
            return None;
        }
        let _ = util::poly_coeffs(arena, args[0], var, var_expr)?;
        Some((kind, args[0]))
    };
    let (k0, a0) = kind_of(factors[0])?;
    let (k1, a1) = kind_of(factors[1])?;
    let half = arena.rat(k, 1, 2);
    let sum_arg = arena.add(k, &[a0, a1]);
    // sin A cos B = [sin(A+B) + sin(A-B)]/2
    // cos A sin B = [sin(A+B) + sin(B-A)]/2
    // cos A cos B = [cos(A+B) + cos(A-B)]/2
    // sin A sin B = [cos(A-B) - cos(A+B)]/2
    let body = match (k0, k1) {
        (FunKind::Sin, FunKind::Cos) => {
            let p1 = arena.fun(k, FunKind::Sin, &[sum_arg]);
            let p2 = arena.fun(k, FunKind::Sin, &[arena.sub(k, a0, a1)]);
            arena.add(k, &[p1, p2])
        }
        (FunKind::Cos, FunKind::Sin) => {
            let p1 = arena.fun(k, FunKind::Sin, &[sum_arg]);
            let p2 = arena.fun(k, FunKind::Sin, &[arena.sub(k, a1, a0)]);
            arena.add(k, &[p1, p2])
        }
        (FunKind::Cos, FunKind::Cos) => {
            let p1 = arena.fun(k, FunKind::Cos, &[sum_arg]);
            let p2 = arena.fun(k, FunKind::Cos, &[arena.sub(k, a0, a1)]);
            arena.add(k, &[p1, p2])
        }
        (FunKind::Sin, FunKind::Sin) => {
            let p1 = arena.fun(k, FunKind::Cos, &[sum_arg]);
            let p2 = arena.fun(k, FunKind::Cos, &[arena.sub(k, a0, a1)]);
            arena.sub(k, p2, p1)
        }
        _ => return None,
    };
    let rewritten = arena.mul(k, &[half, body]);
    let rewritten = zym_rules::expand(arena, rewritten);
    integrate_local(arena, rewritten, var, depth + 1)
}

/// Odd-power trigonometric substitution: `sin^m cos^n` with one odd exponent
/// becomes a polynomial in the other function.
fn odd_trig_substitution(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let expanded = zym_rules::expand(arena, expr);
    let factors: Vec<ExprId> = if arena.op(expanded) == Op::Mul {
        arena.children_of(expanded).to_vec()
    } else {
        vec![expanded]
    };
    let mut u: Option<ExprId> = None;
    let mut m_sin: usize = 0;
    let mut m_cos: usize = 0;
    for &f in &factors {
        let (kind, n) = match arena.op(f) {
            Op::Fun => (arena.fun_kind(f)?, 1usize),
            Op::Pow => {
                let ch = arena.children_of(f);
                if ch.len() != 2 {
                    return None;
                }
                let kind = arena.fun_kind(ch[0])?;
                let n = util::int_value(arena, ch[1])?;
                if !(1..=64).contains(&n) {
                    return None;
                }
                (kind, n as usize)
            }
            _ => return None,
        };
        let arg = arena.children_of(match arena.op(f) {
            Op::Fun => f,
            _ => arena.children_of(f)[0],
        })[0];
        match u {
            None => u = Some(arg),
            Some(prev) if prev == arg => {}
            _ => return None,
        }
        match kind {
            FunKind::Sin => m_sin += n,
            FunKind::Cos => m_cos += n,
            _ => return None,
        }
    }
    let u = u?;
    let (a, _b) = affine(arena, u, var, var_expr)?;
    let (target, odd, other) = if m_sin % 2 == 1 {
        (FunKind::Cos, m_sin, m_cos)
    } else if m_cos % 2 == 1 {
        (FunKind::Sin, m_cos, m_sin)
    } else {
        return None;
    };
    let power = (odd - 1) / 2;
    let mut coeffs: Vec<i128> = vec![0; 2 * power + other + 1];
    let mut binom: i128 = 1;
    for j in 0..=power {
        let mut c = binom;
        if j % 2 == 1 {
            c = -c;
        }
        coeffs[2 * j + other] = c;
        if j < power {
            binom = binom * (power - j) as i128 / (j + 1) as i128;
        }
    }
    // Integrate the polynomial in t and substitute t -> sin/cos(u).
    let t_sym = util::fresh_symbol(arena, "__zym_trig", &[u]);
    let t_expr = arena.intern_sym(k, t_sym);
    let mut terms: Vec<ExprId> = Vec::new();
    for (e, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let e1 = e as i64 + 1;
        let tpow = arena.pow(k, t_expr, arena.int(k, e1));
        let ce = arena.intern_int(k, Coeff8::from_i128(c, &arena.base_big));
        terms.push(util::div(
            arena,
            k,
            arena.mul(k, &[ce, tpow]),
            arena.int(k, e1),
        ));
    }
    let poly = arena.add(k, &terms);
    let trig = arena.fun(k, target, &[u]);
    let substituted = util::subs_symbol(arena, k, poly, t_sym, trig);
    let sign = if m_sin % 2 == 1 { -1i64 } else { 1 };
    let factor = if sign < 0 {
        arena.neg(k, util::div(arena, k, ExprId::ONE, a))
    } else {
        util::div(arena, k, ExprId::ONE, a)
    };
    Some(arena.mul(k, &[factor, substituted]))
}

fn integrate_trig_powers(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(v) = product_to_sum(arena, expr, var, depth) {
        return Some(v);
    }
    if let Some(v) = odd_trig_substitution(arena, expr, var) {
        return Some(v);
    }
    let rewritten = reduce_trig_powers(arena, expr, var)?;
    if rewritten == expr {
        return None;
    }
    let expanded = zym_rules::expand(arena, rewritten);
    integrate_local(arena, expanded, var, depth + 1)
}

/// Rewrites one even `sin`/`cos`/`tan`/`cot` power into lower powers, then
/// rebuilds the expression. Returns `None` when nothing changed.
fn reduce_trig_powers(arena: &Arena, expr: ExprId, var: SymbolId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let mut memo: hashbrown::HashMap<ExprId, (ExprId, bool)> = hashbrown::HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(expr, 0)];
    let mut changed_any = false;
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
            let (nc, ch) = memo.get(&c).copied().unwrap_or((c, false));
            if ch {
                changed = true;
            }
            kids.push(nc);
        }
        let mut out = if changed {
            zym_rules::rebuild_node(arena, k, id, &kids)
        } else {
            id
        };
        if arena.op(id) == Op::Pow && kids.len() == 2 {
            if let Some(fk) = arena.fun_kind(kids[0]) {
                let args = arena.children_of(kids[0]);
                if args.len() == 1 {
                    if let Some(n) = util::int_value(arena, kids[1]) {
                        if n >= 2 && n % 2 == 0 && util::free_of(arena, args[0], var) == false {
                            let u = args[0];
                            let double =
                                arena.fun(k, FunKind::Cos, &[arena.mul(k, &[arena.int(k, 2), u])]);
                            let half = arena.rat(k, 1, 2);
                            let rest = arena.pow(k, kids[0], arena.int(k, n - 2));
                            let replacement = match fk {
                                FunKind::Sin => {
                                    arena.mul(k, &[half, arena.sub(k, ExprId::ONE, double)])
                                }
                                FunKind::Cos => {
                                    arena.mul(k, &[half, arena.add(k, &[ExprId::ONE, double])])
                                }
                                FunKind::Tan | FunKind::Cot => {
                                    let partner = if fk == FunKind::Tan {
                                        FunKind::Sec
                                    } else {
                                        FunKind::Csc
                                    };
                                    let p = arena.fun(k, partner, &[u]);
                                    let sq = arena.pow(k, p, arena.int(k, 2));
                                    arena.sub(k, sq, ExprId::ONE)
                                }
                                _ => rest,
                            };
                            if replacement != rest {
                                out = arena.mul(k, &[rest, replacement]);
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
        if changed {
            changed_any = true;
        }
        memo.insert(id, (out, changed));
    }
    if !changed_any {
        return None;
    }
    Some(memo.get(&expr).copied().unwrap_or((expr, false)).0)
}

// ----------------------------------------------------------------------
// Rational integration
// ----------------------------------------------------------------------

fn integrate_rational(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    var_expr: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let (num, den) = util::split_fraction_structural(arena, expr)
        .unwrap_or_else(|| util::split_fraction(arena, expr));
    if util::is_numeric_one(arena, den) {
        return None;
    }
    // Dense-first cancellation: the generic `cancel` factors polynomials,
    // which is much heavier than a dense GCD on the coefficients this engine
    // is about to use anyway. Symbolic coefficients fall back to `cancel`.
    let direct = {
        let _t = zym_core::stage::timer("int_rat_cancel");
        dpoly::expr_to_dense(arena, num, var).zip(dpoly::expr_to_dense(arena, den, var))
    };
    let (pnum, pden) = if let Some((mut pn, mut pd)) = direct {
        let g = dpoly::gcd(&pn, &pd, big);
        if dpoly::degree(&g).is_some_and(|d| d > 0) {
            pn = dpoly::div_exact(&pn, &g, big)?;
            pd = dpoly::div_exact(&pd, &g, big)?;
        }
        (pn, pd)
    } else {
        let num = {
            let _t = zym_core::stage::timer("int_rat_cancel");
            zym_rules::cancel(arena, num)
        };
        let den = {
            let _t = zym_core::stage::timer("int_rat_cancel");
            zym_rules::cancel(arena, den)
        };
        (
            dpoly::expr_to_dense(arena, num, var)?,
            dpoly::expr_to_dense(arena, den, var)?,
        )
    };
    if pden.is_empty() || dpoly::degree(&pden) == Some(0) {
        return None;
    }
    let (quot, rem) = dpoly::divrem(&pnum, &pden, big)?;
    let mut pieces: Vec<ExprId> = Vec::new();
    if !quot.is_empty() {
        pieces.push(integrate_dense(arena, &quot, var_expr));
    }
    if rem.is_empty() {
        return Some(arena.add(k, &pieces));
    }
    // Square-free factorization, then the CRT partial-fraction decomposition
    // followed by Hermite reduction of every repeated denominator.
    let (unit, factors) = {
        let _t = zym_core::stage::timer("int_rat_squarefree");
        dpoly::squarefree(&pden, big)?
    };
    let d0 = dpoly::scale_div(&pden, unit, big)?;
    let a = dpoly::scale_div(&rem, unit, big)?;
    let mut terms: Vec<(Dense, Dense, usize)> = Vec::new();
    let _decomp = zym_core::stage::timer("int_rat_decompose");
    for (q, m) in &factors {
        let g = dpoly::pow(q, *m as u32, big);
        let h = dpoly::div_exact(&d0, &g, big)?;
        let inv = dpoly::inv_mod(&h, &g, big)?;
        let r = dpoly::rem(&dpoly::mul(&a, &inv, big), &g, big)?;
        let mut temp = r;
        for j in (1..=*m).rev() {
            let (quotient, pj) = dpoly::divrem(&temp, q, big)?;
            if !pj.is_empty() {
                terms.push((pj, q.clone(), j));
            }
            temp = quotient;
        }
    }
    drop(_decomp);
    for (p, q, j) in terms {
        let _t = zym_core::stage::timer("int_rat_partial_term");
        pieces.push(integrate_partial_term(arena, &p, &q, j, var_expr)?);
    }
    Some(arena.add(k, &pieces))
}

/// Integrates one partial fraction `p / q^j` with `q` square-free and
/// `deg p < deg q`.
fn integrate_partial_term(
    arena: &Arena,
    p: &Dense,
    q: &Dense,
    j: usize,
    var_expr: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    if j == 1 {
        let _t = zym_core::stage::timer("int_rat_squarefree_term");
        return integrate_squarefree(arena, p, q, var_expr);
    }
    // Hermite step: p/q^j = (s/q^(j-1))' + t/q^(j-1).
    let q_prime = dpoly::derivative(q, big);
    let jm1 = Coeff8::from_i128((j - 1) as i128, big);
    let scaled = dpoly::scale(&q_prime, jm1, big);
    let inv = dpoly::inv_mod(&scaled, q, big)?;
    let mut s = dpoly::mul(p, &inv, big);
    s = dpoly::scale(&s, Coeff8::ONE.neg(big), big);
    s = dpoly::rem(&s, q, big)?;
    let s_prime = dpoly::derivative(&s, big);
    let term_sq = dpoly::mul(&s_prime, q, big);
    let term_mid = dpoly::mul(&s, &q_prime, big);
    let term_mid = dpoly::scale(&term_mid, jm1, big);
    let mut numerator = dpoly::sub(p, &term_sq, big);
    numerator = dpoly::add(&numerator, &term_mid, big);
    let t = dpoly::div_exact(&numerator, q, big)?;
    let s_expr = dpoly::dense_to_expr(arena, k, &s, var_expr);
    let q_expr = dpoly::dense_to_expr(arena, k, q, var_expr);
    let denom = arena.pow(k, q_expr, arena.int(k, (j - 1) as i64));
    let mut pieces = vec![util::div(arena, k, s_expr, denom)];
    if !t.is_empty() {
        pieces.push(integrate_partial_term(arena, &t, q, j - 1, var_expr)?);
    }
    Some(arena.add(k, &pieces))
}

/// Integrates `A/D` where `D` is square-free (and possibly reducible).
fn integrate_squarefree(arena: &Arena, a: &Dense, d: &Dense, var_expr: ExprId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    // Degree 1 and 2 denominators have closed forms in `integrate_prime_power`
    // (the degree-2 log-ratio form is valid whether or not the quadratic
    // splits), so the factorisation pass is unnecessary.
    if let Some(deg) = dpoly::degree(d) {
        if deg <= 2 {
            let a_mod = dpoly::rem(a, d, big)?;
            if a_mod.is_empty() {
                return None;
            }
            return integrate_prime_power(arena, &a_mod, d, var_expr);
        }
    }
    let mp = dense_to_mpoly(arena, d, 1, 0);
    let fac = zym_factor::factor_univariate_z(&mp, 0, arena);
    let mut pieces: Vec<ExprId> = Vec::new();
    for (f, mult) in &fac.factors {
        if *mult != 1 {
            return None;
        }
        let fp = zym_poly::roots::dense_coeffs_in(f, 0, arena)?;
        if fp.is_empty() {
            continue;
        }
        let d_i = dpoly::div_exact(d, &fp, big)?;
        let inv = dpoly::inv_mod(&d_i, &fp, big)?;
        let a_i = dpoly::rem(&dpoly::mul(a, &inv, big), &fp, big)?;
        if a_i.is_empty() {
            continue;
        }
        pieces.push(integrate_prime_power(arena, &a_i, &fp, var_expr)?);
    }
    if pieces.is_empty() {
        return None;
    }
    Some(arena.add(k, &pieces))
}

/// Integrates `A/p` for a square-free irreducible `p` and `deg A < deg p`.
fn integrate_prime_power(arena: &Arena, a: &Dense, p: &Dense, var_expr: ExprId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let p_expr = dpoly::dense_to_expr(arena, k, p, var_expr);
    match dpoly::degree(p)? {
        1 => {
            let c = a.first().copied().unwrap_or(Coeff8::ZERO);
            let c_expr = arena.intern_int(k, c);
            let lead = arena.intern_int(k, *p.last()?);
            let log = arena.fun(k, FunKind::Log, &[p_expr]);
            Some(util::div(arena, k, arena.mul(k, &[c_expr, log]), lead))
        }
        2 => {
            let a2 = *p.get(2)?;
            let a1 = *p.get(1)?;
            let a0 = *p.get(0)?;
            let a2e = arena.intern_int(k, a2);
            let a1e = arena.intern_int(k, a1);
            let a0e = arena.intern_int(k, a0);
            let two_a = arena.mul(k, &[arena.int(k, 2), a2e]);
            // A = (n1/(2 a2))(2 a2 x + a1) + beta.
            let n1 = arena.intern_int(k, a.get(1).copied().unwrap_or(Coeff8::ZERO));
            let n0 = arena.intern_int(k, a.first().copied().unwrap_or(Coeff8::ZERO));
            let disc = arena.sub(
                k,
                arena.pow(k, a1e, arena.int(k, 2)),
                arena.mul(k, &[arena.int(k, 4), a2e, a0e]),
            );
            let disc = zym_rules::simplify_fast(arena, disc);
            let disc_sign = match util::rational(arena, disc) {
                Some((n, _)) => {
                    if n > 0 {
                        1
                    } else if n < 0 {
                        -1
                    } else {
                        0
                    }
                }
                None => {
                    if arena.ask(disc, zym_core::Predicate::Positive).is_true() {
                        1
                    } else if arena.ask(disc, zym_core::Predicate::Negative).is_true() {
                        -1
                    } else {
                        return None;
                    }
                }
            };
            if disc_sign == 0 {
                return None;
            }
            let alpha = util::div(arena, k, n1, two_a);
            let beta = arena.sub(k, n0, util::div(arena, k, arena.mul(k, &[n1, a1e]), two_a));
            let two_ax_b = arena.add(k, &[arena.mul(k, &[two_a, var_expr]), a1e]);
            let log = arena.fun(k, FunKind::Log, &[p_expr]);
            let log_term = arena.mul(k, &[alpha, log]);
            if disc_sign < 0 {
                let abs_disc = zym_rules::simplify_fast(arena, arena.neg(k, disc));
                let root = arena.fun(k, FunKind::Sqrt, &[abs_disc]);
                let arg = util::div(arena, k, two_ax_b, root);
                let at = arena.fun(k, FunKind::Atan, &[arg]);
                let coef = util::div(arena, k, arena.mul(k, &[arena.int(k, 2), beta]), root);
                Some(arena.add(k, &[log_term, arena.mul(k, &[coef, at])]))
            } else {
                let root = arena.fun(k, FunKind::Sqrt, &[disc]);
                let num = arena.sub(k, two_ax_b, root);
                let den = arena.add(k, &[two_ax_b, root]);
                let l2 = arena.fun(k, FunKind::Log, &[util::div(arena, k, num, den)]);
                let coef = util::div(arena, k, beta, root);
                Some(arena.add(k, &[log_term, arena.mul(k, &[coef, l2])]))
            }
        }
        _ => rothstein_trager(arena, a, p, var_expr),
    }
}

/// Rothstein–Trager residues: `R(t) = res_x(D, A - t D')`, then
/// `sum t_i log(gcd(D, A - t_i D'))` for rational roots of `R`.
fn rothstein_trager(arena: &Arena, a: &Dense, d: &Dense, var_expr: ExprId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::Lex);
    let mut dp = MPoly::new(ctx.clone());
    for (i, &c) in d.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        dp.push_term(&ctx.pack(&[i as u64, 0]), c);
    }
    dp.normalize(arena);
    let d_prime = dpoly::derivative(d, big);
    let mut ap = MPoly::new(ctx.clone());
    for (i, &c) in a.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        ap.push_term(&ctx.pack(&[i as u64, 0]), c);
    }
    for (i, &c) in d_prime.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        ap.push_term(&ctx.pack(&[i as u64, 1]), c.neg(big));
    }
    ap.normalize(arena);
    let res = zym_poly::resultant(&dp, &ap, 0, arena);
    if res.is_empty() {
        return None;
    }
    let rt_coeffs = zym_poly::roots::dense_coeffs_in(&res, 1, arena)?;
    if rt_coeffs.len() <= 1 {
        return None;
    }
    let ctx1 = MPolyCtx::new(1, Ordering::Lex);
    let mut rt = MPoly::new(ctx1.clone());
    for (i, &c) in rt_coeffs.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        rt.push_term(&ctx1.pack(&[i as u64]), c);
    }
    rt.normalize(arena);
    let rfac = zym_factor::factor_univariate_z(&rt, 0, arena);
    let mut pieces: Vec<ExprId> = Vec::new();
    for (f, mult) in &rfac.factors {
        if *mult != 1 {
            return None;
        }
        let fd = zym_poly::roots::dense_coeffs_in(f, 0, arena)?;
        match fd.len() {
            2 => {
                let t_val = Coeff8::ONE.div(fd[1], big)?.mul(fd[0].neg(big), big);
                let cand = dpoly::sub(a, &dpoly::scale(&d_prime, t_val, big), big);
                let g = dpoly::gcd(d, &cand, big);
                if dpoly::degree(&g).map(|x| x >= 1).unwrap_or(false) {
                    let g_expr = dpoly::dense_to_expr(arena, k, &g, var_expr);
                    let log = arena.fun(k, FunKind::Log, &[g_expr]);
                    pieces.push(arena.mul(k, &[arena.intern_int(k, t_val), log]));
                }
            }
            3 => pieces.push(rt_conjugate_pair(arena, a, d, &fd, var_expr)?),
            _ => return None,
        }
    }
    if pieces.is_empty() {
        return None;
    }
    Some(arena.add(k, &pieces))
}

fn dense_to_mpoly(arena: &Arena, poly: &Dense, nvars: usize, var: usize) -> MPoly {
    let big = &arena.base_big;
    let n = nvars.max(1);
    let ctx = MPolyCtx::new(n, Ordering::Lex);
    let mut p = MPoly::new(ctx.clone());
    let mut vars = vec![0u64; n];
    for (i, &c) in poly.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        vars.fill(0);
        vars[var] = i as u64;
        p.push_term(&ctx.pack(&vars), c);
    }
    p.normalize(arena);
    p
}

// ----------------------------------------------------------------------
// Definite integration
// ----------------------------------------------------------------------

fn definite_local(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo: ExprId,
    hi: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    if !util::free_of(arena, lo, var) || !util::free_of(arena, hi, var) {
        return None;
    }
    match pole_verdict(arena, expr, var, lo, hi) {
        PoleVerdict::None => {}
        PoleVerdict::Inert => return None,
        PoleVerdict::Same(sign) => {
            return Some(if sign > 0 {
                arena.const_in_region(k, ConstId::Infinity)
            } else {
                arena.const_in_region(k, ConstId::NegInfinity)
            })
        }
    }
    let f = integrate_local(arena, expr, var, 0)?;
    let hi_dir = if util::infinity_sign(arena, hi).is_some() {
        Direction::Right
    } else {
        Direction::Left
    };
    let upper = crate::limit::limit_value(arena, f, var, hi, hi_dir)?;
    let lower = crate::limit::limit_value(arena, f, var, lo, Direction::Right)?;
    let out = arena.sub(k, upper, lower);
    let out = zym_rules::simplify_fast(arena, out);
    Some(zym_rules::trigsimp(arena, out))
}

enum PoleVerdict {
    None,
    Same(i8),
    Inert,
}

fn pole_verdict(arena: &Arena, expr: ExprId, var: SymbolId, lo: ExprId, hi: ExprId) -> PoleVerdict {
    let (Some(lo_f), Some(hi_f)) = (f64_of(arena, lo), f64_of(arena, hi)) else {
        return PoleVerdict::None;
    };
    if !(lo_f < hi_f) {
        return PoleVerdict::None;
    }
    let (_, den) = util::split_fraction(arena, expr);
    if !util::is_numeric_one(arena, den) {
        if let Some(dense) = dpoly::expr_to_dense(arena, den, var) {
            let mp = dense_to_mpoly(arena, &dense, 1, 0);
            let roots = zym_poly::isolate_real_roots(&mp, 0, arena);
            for (a, b) in roots {
                let (Some(af), Some(bf)) = (f64_of_coeff(arena, a), f64_of_coeff(arena, b)) else {
                    continue;
                };
                if af > lo_f && bf < hi_f {
                    return classify_pole(arena, expr, var, a, b);
                }
            }
        }
    }
    if let Some(verdict) = trig_pole_verdict(arena, expr, var, lo_f, hi_f) {
        return verdict;
    }
    PoleVerdict::None
}

fn classify_pole(arena: &Arena, expr: ExprId, var: SymbolId, a: Coeff8, b: Coeff8) -> PoleVerdict {
    let k = RegionKind::Base;
    if a.content_eq(b, &arena.base_big) {
        let Some((n, d)) = util::coeff_rat(&arena.base_big, a) else {
            return PoleVerdict::Inert;
        };
        let point = util::build_rat(arena, k, n, d);
        let right = crate::limit::limit_value(arena, expr, var, point, Direction::Right)
            .and_then(|v| util::infinity_sign(arena, v));
        let left = crate::limit::limit_value(arena, expr, var, point, Direction::Left)
            .and_then(|v| util::infinity_sign(arena, v));
        return match (right, left) {
            (Some(r), Some(l)) if r == l => PoleVerdict::Same(r),
            _ => PoleVerdict::Inert,
        };
    }
    // Irrational root: probe the signs at the isolating interval endpoints.
    let (Some((an, ad)), Some((bn, bd))) = (
        util::coeff_rat(&arena.base_big, a),
        util::coeff_rat(&arena.base_big, b),
    ) else {
        return PoleVerdict::Inert;
    };
    let pa = util::build_rat(arena, k, an, ad);
    let pb = util::build_rat(arena, k, bn, bd);
    let sa = crate::limit::eval_at_point(arena, expr, var, pa).and_then(|v| sign_value(arena, v));
    let sb = crate::limit::eval_at_point(arena, expr, var, pb).and_then(|v| sign_value(arena, v));
    match (sa, sb) {
        (Some(x), Some(y)) if x == y && x != 0 => PoleVerdict::Same(x),
        _ => PoleVerdict::Inert,
    }
}

fn sign_value(arena: &Arena, v: ExprId) -> Option<i8> {
    if let Some((n, _)) = util::rational(arena, v) {
        return Some(if n > 0 {
            1
        } else if n < 0 {
            -1
        } else {
            0
        });
    }
    if arena.ask(v, zym_core::Predicate::Positive).is_true() {
        Some(1)
    } else if arena.ask(v, zym_core::Predicate::Negative).is_true() {
        Some(-1)
    } else {
        None
    }
}

fn trig_pole_verdict(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    lo_f: f64,
    hi_f: f64,
) -> Option<PoleVerdict> {
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    let mut stack = vec![expr];
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(fk) = arena.fun_kind(id) {
            let phase = match fk {
                FunKind::Tan | FunKind::Sec => Some(std::f64::consts::FRAC_PI_2),
                FunKind::Cot | FunKind::Csc => Some(0.0),
                _ => None,
            };
            if let Some(base) = phase {
                let u = arena.children_of(id)[0];
                if let Some((a, b)) = affine(arena, u, var, var_expr) {
                    let (Some((an, ad)), Some((bn, bd))) =
                        (util::rational(arena, a), util::rational(arena, b))
                    else {
                        continue;
                    };
                    let af = an as f64 / ad as f64;
                    let bf = bn as f64 / bd as f64;
                    if af == 0.0 {
                        continue;
                    }
                    let pi = std::f64::consts::PI;
                    let k_lo = ((lo_f * af + bf - base) / pi).ceil() as i64;
                    let k_hi = ((hi_f * af + bf - base) / pi).floor() as i64;
                    if k_hi < k_lo {
                        continue;
                    }
                    for kk in k_lo..=k_hi {
                        let pole_u = base + kk as f64 * pi;
                        let x_f = (pole_u - bf) / af;
                        if !(x_f > lo_f && x_f < hi_f) {
                            continue;
                        }
                        let pi_term = arena.mul(
                            RegionKind::Base,
                            &[arena.int(RegionKind::Base, kk), arena.pi()],
                        );
                        let shift = if base == 0.0 {
                            pi_term
                        } else {
                            arena.add(
                                RegionKind::Base,
                                &[arena.rat(RegionKind::Base, 1, 2), pi_term],
                            )
                        };
                        let point = util::div(
                            arena,
                            RegionKind::Base,
                            arena.sub(RegionKind::Base, shift, b),
                            a,
                        );
                        let right =
                            crate::limit::limit_value(arena, expr, var, point, Direction::Right)
                                .and_then(|v| util::infinity_sign(arena, v));
                        let left =
                            crate::limit::limit_value(arena, expr, var, point, Direction::Left)
                                .and_then(|v| util::infinity_sign(arena, v));
                        return Some(match (right, left) {
                            (Some(r), Some(l)) if r == l => PoleVerdict::Same(r),
                            _ => PoleVerdict::Inert,
                        });
                    }
                }
            }
        }
        for &c in arena.children_of(id) {
            stack.push(c);
        }
    }
    None
}

fn f64_of(arena: &Arena, e: ExprId) -> Option<f64> {
    let (n, d) = util::rational(arena, e)?;
    Some(n as f64 / d as f64)
}

fn f64_of_coeff(arena: &Arena, c: Coeff8) -> Option<f64> {
    let (n, d) = util::coeff_rat(&arena.base_big, c)?;
    Some(n as f64 / d as f64)
}

// ----------------------------------------------------------------------
// Rothstein–Trager conjugate pairs over Q(sqrt(d))
// ----------------------------------------------------------------------

/// Element `a + b*sqrt(d)` of a quadratic field.
#[derive(Clone, Copy)]
struct Qf {
    a: Coeff8,
    b: Coeff8,
}

struct QfCtx<'a> {
    big: &'a BigArena,
    d: Coeff8,
}

impl QfCtx<'_> {
    fn sub(&self, x: Qf, y: Qf) -> Qf {
        Qf {
            a: x.a.sub(y.a, self.big),
            b: x.b.sub(y.b, self.big),
        }
    }

    fn mul(&self, x: Qf, y: Qf) -> Qf {
        // (a + b r)(c + e r) = (ac + d be) + (ae + bc) r
        let ac = x.a.mul(y.a, self.big);
        let be = x.b.mul(y.b, self.big);
        let ae = x.a.mul(y.b, self.big);
        let bc = x.b.mul(y.a, self.big);
        Qf {
            a: ac.add(self.d.mul(be, self.big), self.big),
            b: ae.add(bc, self.big),
        }
    }

    fn inv(&self, x: Qf) -> Option<Qf> {
        // 1/(a + b r) = (a - b r) / (a^2 - d b^2)
        let a2 = x.a.mul(x.a, self.big);
        let b2 = x.b.mul(x.b, self.big);
        let norm = a2.sub(self.d.mul(b2, self.big), self.big);
        if norm.is_zero(self.big) {
            return None;
        }
        Some(Qf {
            a: x.a.div(norm, self.big)?,
            b: x.b.neg(self.big).div(norm, self.big)?,
        })
    }

    fn div(&self, x: Qf, y: Qf) -> Option<Qf> {
        let inv = self.inv(y)?;
        Some(self.mul(x, inv))
    }

    fn is_zero(&self, x: Qf) -> bool {
        x.a.is_zero(self.big) && x.b.is_zero(self.big)
    }
}

fn qf_trim(mut p: Vec<Qf>, ctx: &QfCtx<'_>) -> Vec<Qf> {
    while p.last().map(|e| ctx.is_zero(*e)).unwrap_or(false) {
        p.pop();
    }
    p
}

fn qf_degree(p: &[Qf]) -> Option<usize> {
    if p.is_empty() {
        None
    } else {
        Some(p.len() - 1)
    }
}

fn qf_divrem(a: &[Qf], b: &[Qf], ctx: &QfCtx<'_>) -> Option<(Vec<Qf>, Vec<Qf>)> {
    if b.is_empty() {
        return None;
    }
    let db = b.len() - 1;
    let mut r = a.to_vec();
    if r.len() <= db {
        return Some((Vec::new(), qf_trim(r, ctx)));
    }
    let mut q = vec![
        Qf {
            a: Coeff8::ZERO,
            b: Coeff8::ZERO
        };
        r.len() - db
    ];
    let lead = b[db];
    while r.len() > db {
        let dr = r.len() - 1;
        let factor = ctx.div(r[dr], lead)?;
        q[dr - db] = factor;
        let offset = dr - db;
        for i in 0..=db {
            let sub = ctx.mul(factor, b[i]);
            r[offset + i] = ctx.sub(r[offset + i], sub);
        }
        r = qf_trim(r, ctx);
    }
    Some((qf_trim(q, ctx), qf_trim(r, ctx)))
}

fn qf_monic(a: &[Qf], ctx: &QfCtx<'_>) -> Option<Vec<Qf>> {
    let lead = *a.last()?;
    let inv = ctx.inv(lead)?;
    Some(qf_trim(
        a.iter().map(|&c| ctx.mul(c, inv)).collect::<Vec<_>>(),
        ctx,
    ))
}

fn qf_gcd(a: &[Qf], b: &[Qf], ctx: &QfCtx<'_>) -> Option<Vec<Qf>> {
    let mut r0 = qf_trim(a.to_vec(), ctx);
    let mut r1 = qf_trim(b.to_vec(), ctx);
    while !r1.is_empty() {
        let (_, r) = qf_divrem(&r0, &r1, ctx)?;
        r0 = r1;
        r1 = r;
    }
    if r0.is_empty() {
        Some(Vec::new())
    } else {
        qf_monic(&r0, ctx)
    }
}

fn dense_to_qf(poly: &Dense) -> Vec<Qf> {
    poly.iter()
        .map(|&c| Qf {
            a: c,
            b: Coeff8::ZERO,
        })
        .collect()
}

/// Conjugate-pair contribution of a quadratic Rothstein–Trager factor.
///
/// For `t^2 + p t + q` with `d = p^2 - 4q < 0`, the two complex roots give
/// `t+ log(v+) + t- log(v-)`, whose real form is
/// `-(p/2) log(u^2 + delta w^2) - sqrt(delta) atan(sqrt(delta) w / u)`, where
/// `v+ = u + i sqrt(delta) w` is the gcd over `Q(sqrt(d))`.
fn rt_conjugate_pair(
    arena: &Arena,
    a: &Dense,
    d_poly: &Dense,
    fd: &Dense,
    var_expr: ExprId,
) -> Option<ExprId> {
    let k = RegionKind::Base;
    let big = &arena.base_big;
    if fd.len() != 3 {
        return None;
    }
    let lead = fd[2];
    let p = fd[1].div(lead, big)?;
    let q = fd[0].div(lead, big)?;
    let disc = p
        .mul(p, big)
        .sub(Coeff8::from_i128(4, big).mul(q, big), big);
    // Only a negative discriminant gives a complex-conjugate pair.
    if !disc.is_negative(big) {
        return None;
    }
    let ctx = QfCtx { big, d: disc };
    let half = Coeff8::ONE.div(Coeff8::from_i128(2, big), big)?;
    let t_plus = Qf {
        a: p.div(Coeff8::from_i128(-2, big), big)?,
        b: half,
    };
    let d_prime = dpoly::derivative(d_poly, big);
    let mut cand: Vec<Qf> = a
        .iter()
        .map(|&c| Qf {
            a: c,
            b: Coeff8::ZERO,
        })
        .collect();
    if cand.len() < d_prime.len() {
        cand.resize(
            d_prime.len(),
            Qf {
                a: Coeff8::ZERO,
                b: Coeff8::ZERO,
            },
        );
    }
    for (i, &c) in d_prime.iter().enumerate() {
        let scaled = Qf {
            a: c.mul(t_plus.a, big),
            b: c.mul(t_plus.b, big),
        };
        cand[i] = ctx.sub(cand[i], scaled);
    }
    let d_qf = dense_to_qf(d_poly);
    let g = qf_gcd(&d_qf, &cand, &ctx)?;
    if !qf_degree(&g).map(|x| x >= 1).unwrap_or(false) {
        return None;
    }
    let u: Dense = g.iter().map(|e| e.a).collect();
    let w: Dense = g.iter().map(|e| e.b).collect();
    if u.is_empty() || dpoly::degree(&u) == Some(0) && u[0].is_zero(big) {
        return None;
    }
    let u_expr = dpoly::dense_to_expr(arena, k, &u, var_expr);
    let w_expr = dpoly::dense_to_expr(arena, k, &w, var_expr);
    let delta = disc.neg(big);
    let delta_expr = arena.intern_int(k, delta);
    let sqrt_delta = arena.fun(k, FunKind::Sqrt, &[delta_expr]);
    // log(u^2 + delta w^2)
    let u2 = arena.pow(k, u_expr, arena.int(k, 2));
    let w2 = arena.pow(k, w_expr, arena.int(k, 2));
    let log_arg = arena.add(k, &[u2, arena.mul(k, &[delta_expr, w2])]);
    let log_term = arena.fun(k, FunKind::Log, &[log_arg]);
    let p_expr = arena.intern_int(k, p);
    let log_coef = arena.neg(k, util::div(arena, k, p_expr, arena.int(k, 2)));
    // atan(sqrt(delta) w / u)
    let arg = util::div(arena, k, arena.mul(k, &[sqrt_delta, w_expr]), u_expr);
    let at = arena.fun(k, FunKind::Atan, &[arg]);
    Some(arena.add(
        k,
        &[
            arena.mul(k, &[log_coef, log_term]),
            arena.neg(k, arena.mul(k, &[sqrt_delta, at])),
        ],
    ))
}

#[cfg(test)]
mod rt_tests {
    use super::*;
    use zym_core::{Arena, Coeff8};

    /// Synthetic conjugate-pair check.
    ///
    /// `D = x^2 + 1`, `A = -2`, `f(t) = t^2 + 1` (roots `+i`, `-i`). The gcd of
    /// `D` and `A - i D'` over `Q(i)` is `x - i`, whose pair contribution has
    /// derivative `-2/(x^2+1)`; the returned real form must match it exactly.
    #[test]
    fn conjugate_pair_matches_pair_derivative() {
        let arena = Arena::new(1);
        let big = &arena.base_big;
        let x = arena.symbol("x");
        let xe = arena.intern_sym(RegionKind::Base, x);
        let int = |v: i64| arena.int(RegionKind::Base, v);
        let d: Dense = vec![
            Coeff8::from_i128(1, big),
            Coeff8::ZERO,
            Coeff8::from_i128(1, big),
        ];
        let a: Dense = vec![Coeff8::from_i128(-2, big)];
        let f: Dense = vec![
            Coeff8::from_i128(1, big),
            Coeff8::ZERO,
            Coeff8::from_i128(1, big),
        ];
        let out = rt_conjugate_pair(&arena, &a, &d, &f, xe).expect("pair contribution");
        let deriv = zym_rules::diff(&arena, out, x);
        let expected = arena.mul(
            RegionKind::Base,
            &[
                int(-2),
                arena.pow(
                    RegionKind::Base,
                    arena.add(
                        RegionKind::Base,
                        &[arena.pow(RegionKind::Base, xe, int(2)), int(1)],
                    ),
                    int(-1),
                ),
            ],
        );
        let diff = arena.sub(RegionKind::Base, deriv, expected);
        let diff = zym_rules::simplify_fast(&arena, zym_rules::expand(&arena, diff));
        let diff = zym_rules::together(&arena, diff);
        let diff = zym_rules::cancel(&arena, diff);
        let diff = zym_rules::apart(&arena, diff, x);
        let diff = zym_rules::simplify_fast(&arena, diff);
        assert_eq!(diff, ExprId::ZERO, "pair derivative mismatch");
    }
}
