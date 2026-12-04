//! Trigonometric/hyperbolic powers and rational functions.
//!
//! * product-to-sum reduction for `sin A cos B` and friends;
//! * odd-power `sin^m cos^n` substitution;
//! * even-power reduction via `cos(2u)`;
//! * sec/csc/tan/cot reduction formulas;
//! * complete rational `R(sin u, cos u, tan u)` integration by the Weierstrass
//!   substitution `t = tan(u/2)` (and `t = e^u` for hyperbolic rationals).

use zym_core::{Arena, Coeff8, ExprId, FunKind, Op, RegionKind, SymbolId};

use crate::util;

use super::verify;
use super::{affine, integrate_local, MAX_DEPTH};

// ----------------------------------------------------------------------
// Product-to-sum reduction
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

// ----------------------------------------------------------------------
// Odd powers of sin/cos
// ----------------------------------------------------------------------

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

// ----------------------------------------------------------------------
// Even-power reduction
// ----------------------------------------------------------------------

pub(crate) fn integrate_trig_powers(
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
    if let Some(v) = sec_tan_reduction(arena, expr, var, depth) {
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
                        if n >= 2 && n % 2 == 0 && !util::free_of(arena, args[0], var) {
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

/// Reduction formulas for a single `tan^n`, `cot^n`, `sec^n` or `csc^n`.
fn sec_tan_reduction(arena: &Arena, expr: ExprId, var: SymbolId, depth: usize) -> Option<ExprId> {
    let k = RegionKind::Base;
    let var_expr = arena.intern_sym(k, var);
    let (kind, u, n) = match arena.op(expr) {
        Op::Fun => {
            let kind = arena.fun_kind(expr)?;
            if !matches!(
                kind,
                FunKind::Tan | FunKind::Cot | FunKind::Sec | FunKind::Csc
            ) {
                return None;
            }
            (kind, arena.children_of(expr)[0], 1i64)
        }
        Op::Pow => {
            let ch = arena.children_of(expr);
            if ch.len() != 2 {
                return None;
            }
            let kind = arena.fun_kind(ch[0])?;
            if !matches!(
                kind,
                FunKind::Tan | FunKind::Cot | FunKind::Sec | FunKind::Csc
            ) {
                return None;
            }
            (
                kind,
                arena.children_of(ch[0])[0],
                util::int_value(arena, ch[1])?,
            )
        }
        _ => return None,
    };
    let (a, _b) = affine(arena, u, var, var_expr)?;
    if n < 1 || n > 64 {
        return None;
    }
    let one = ExprId::ONE;
    let fun = |kind: FunKind| arena.fun(k, kind, &[u]);
    let candidate = match kind {
        FunKind::Tan => {
            if n == 1 {
                let c = fun(FunKind::Cos);
                let l = arena.fun(k, FunKind::Log, &[c]);
                arena.neg(k, util::div(arena, k, l, a))
            } else if n == 2 {
                let t = fun(FunKind::Tan);
                util::div(arena, k, arena.sub(k, t, u), a)
            } else {
                // tan^n = tan^(n-2)(sec^2 - 1).
                let t_nm2 = arena.pow(k, fun(FunKind::Tan), arena.int(k, n - 2));
                let sec2 = arena.pow(k, fun(FunKind::Sec), arena.int(k, 2));
                let lower = arena.pow(k, fun(FunKind::Tan), arena.int(k, n - 2));
                let outer = arena.mul(k, &[t_nm2, arena.sub(k, sec2, one)]);
                let first = integrate_local(arena, outer, var, depth + 1)?;
                let second = integrate_local(arena, arena.neg(k, lower), var, depth + 1)?;
                arena.add(k, &[first, second])
            }
        }
        FunKind::Cot => {
            if n == 1 {
                let s = fun(FunKind::Sin);
                let l = arena.fun(k, FunKind::Log, &[s]);
                util::div(arena, k, l, a)
            } else if n == 2 {
                let c = fun(FunKind::Cot);
                let body = arena.add(k, &[arena.neg(k, c), arena.neg(k, u)]);
                util::div(arena, k, body, a)
            } else {
                let c_nm2 = arena.pow(k, fun(FunKind::Cot), arena.int(k, n - 2));
                let csc2 = arena.pow(k, fun(FunKind::Csc), arena.int(k, 2));
                let outer = arena.mul(k, &[c_nm2, arena.sub(k, csc2, one)]);
                let first = integrate_local(arena, outer, var, depth + 1)?;
                let second = integrate_local(
                    arena,
                    arena.neg(k, arena.pow(k, fun(FunKind::Cot), arena.int(k, n - 2))),
                    var,
                    depth + 1,
                )?;
                arena.add(k, &[first, second])
            }
        }
        FunKind::Sec => {
            if n == 1 {
                let s = fun(FunKind::Sec);
                let t = fun(FunKind::Tan);
                let l = arena.fun(k, FunKind::Log, &[arena.add(k, &[s, t])]);
                util::div(arena, k, l, a)
            } else if n == 2 {
                util::div(arena, k, fun(FunKind::Tan), a)
            } else {
                let sec_nm2 = arena.pow(k, fun(FunKind::Sec), arena.int(k, n - 2));
                let tan = fun(FunKind::Tan);
                let boundary = util::div(
                    arena,
                    k,
                    arena.mul(k, &[sec_nm2, tan]),
                    arena.mul(k, &[a, arena.int(k, n - 1)]),
                );
                let lower = integrate_local(
                    arena,
                    arena.pow(k, fun(FunKind::Sec), arena.int(k, n - 2)),
                    var,
                    depth + 1,
                )?;
                let coef = arena.rat(k, (n - 2) as i64, (n - 1) as i64);
                arena.add(k, &[boundary, arena.mul(k, &[coef, lower])])
            }
        }
        FunKind::Csc => {
            if n == 1 {
                let s = fun(FunKind::Csc);
                let c = fun(FunKind::Cot);
                let l = arena.fun(k, FunKind::Log, &[arena.sub(k, s, c)]);
                arena.neg(k, util::div(arena, k, l, a))
            } else if n == 2 {
                arena.neg(k, util::div(arena, k, fun(FunKind::Cot), a))
            } else {
                let csc_nm2 = arena.pow(k, fun(FunKind::Csc), arena.int(k, n - 2));
                let cot = fun(FunKind::Cot);
                let boundary = arena.neg(
                    k,
                    util::div(
                        arena,
                        k,
                        arena.mul(k, &[csc_nm2, cot]),
                        arena.mul(k, &[a, arena.int(k, n - 1)]),
                    ),
                );
                let lower = integrate_local(
                    arena,
                    arena.pow(k, fun(FunKind::Csc), arena.int(k, n - 2)),
                    var,
                    depth + 1,
                )?;
                let coef = arena.rat(k, (n - 2) as i64, (n - 1) as i64);
                arena.add(k, &[boundary, arena.mul(k, &[coef, lower])])
            }
        }
        _ => return None,
    };
    if verify::certify(arena, expr, candidate, var) {
        Some(candidate)
    } else {
        None
    }
}

// ----------------------------------------------------------------------
// Rational functions of trig / hyperbolic atoms (Bioche & Weierstrass)
// ----------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Circular,
    Hyperbolic,
}

/// Collects the trig atoms of one family and the common affine argument.
fn trig_family(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
) -> Option<(Family, ExprId, Vec<ExprId>)> {
    let mut atoms: Vec<ExprId> = Vec::new();
    let mut common: Option<ExprId> = None;
    let mut family: Option<Family> = None;
    let mut stack = vec![expr];
    let mut seen: hashbrown::HashSet<ExprId> = hashbrown::HashSet::new();
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if util::free_of(arena, id, var) {
            continue;
        }
        if id == var_expr {
            return None;
        }
        if let Some(kind) = arena.fun_kind(id) {
            let fam = match kind {
                FunKind::Sin
                | FunKind::Cos
                | FunKind::Tan
                | FunKind::Cot
                | FunKind::Sec
                | FunKind::Csc => Family::Circular,
                FunKind::Sinh | FunKind::Cosh | FunKind::Tanh => Family::Hyperbolic,
                _ => return None,
            };
            let args = arena.children_of(id);
            if args.len() != 1 {
                return None;
            }
            let (_, _) = affine(arena, args[0], var, var_expr)?;
            match common {
                None => common = Some(args[0]),
                Some(prev) if prev == args[0] => {}
                _ => return None,
            }
            match family {
                None => family = Some(fam),
                Some(prev) if prev == fam => {}
                _ => return None,
            }
            atoms.push(id);
            continue;
        }
        match arena.op(id) {
            Op::Add | Op::Mul => stack.extend_from_slice(arena.children_of(id)),
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() != 2 || util::int_value(arena, ch[1]).is_none() {
                    return None;
                }
                stack.push(ch[0]);
            }
            _ => return None,
        }
    }
    Some((family?, common?, atoms))
}

fn rational_in_t(arena: &Arena, u: ExprId, family: Family, t: ExprId) -> Option<ExprId> {
    let k = RegionKind::Base;
    let one = ExprId::ONE;
    let t2 = arena.pow(k, t, arena.int(k, 2));
    let fun = |kind: FunKind| arena.fun(k, kind, &[u]);
    let num = match family {
        Family::Circular => {
            let kind = arena.fun_kind(u)?;
            match kind {
                FunKind::Sin => arena.mul(k, &[arena.int(k, 2), t]),
                FunKind::Cos => arena.sub(k, one, t2),
                FunKind::Tan => arena.mul(k, &[arena.int(k, 2), t]),
                FunKind::Cot => arena.sub(k, one, t2),
                FunKind::Sec => arena.add(k, &[one, t2]),
                FunKind::Csc => arena.add(k, &[one, t2]),
                _ => return None,
            }
        }
        Family::Hyperbolic => {
            let kind = arena.fun_kind(u)?;
            match kind {
                FunKind::Sinh => arena.sub(k, t, util::div(arena, k, one, t)),
                FunKind::Cosh => arena.add(k, &[t, util::div(arena, k, one, t)]),
                FunKind::Tanh => arena.sub(k, t2, one),
                _ => return None,
            }
        }
    };
    let den = match family {
        Family::Circular => {
            let kind = arena.fun_kind(u)?;
            match kind {
                FunKind::Sin | FunKind::Cos => arena.add(k, &[one, t2]),
                FunKind::Tan | FunKind::Sec => arena.sub(k, one, t2),
                FunKind::Cot | FunKind::Csc => {
                    let scale = if kind == FunKind::Cot {
                        arena.int(k, 2)
                    } else {
                        arena.int(k, 2)
                    };
                    arena.mul(k, &[scale, t])
                }
                _ => return None,
            }
        }
        Family::Hyperbolic => {
            let kind = arena.fun_kind(u)?;
            match kind {
                FunKind::Sinh | FunKind::Cosh => arena.int(k, 2),
                FunKind::Tanh => arena.add(k, &[one, t2]),
                _ => return None,
            }
        }
    };
    // Sinh = (t - 1/t)/2 = (t^2 - 1)/(2t); Cosh = (t^2 + 1)/(2t).
    if family == Family::Hyperbolic {
        match arena.fun_kind(u)? {
            FunKind::Sinh => {
                let mut n = num;
                n = arena.mul(k, &[n, t]);
                return Some(util::div(arena, k, n, arena.mul(k, &[den, t])));
            }
            FunKind::Cosh => {
                let mut n = num;
                n = arena.mul(k, &[n, t]);
                return Some(util::div(arena, k, n, arena.mul(k, &[den, t])));
            }
            _ => {}
        }
    }
    let _ = fun;
    Some(util::div(arena, k, num, den))
}

/// Integrates rational functions of one trigonometric or hyperbolic family.
pub(crate) fn try_trig_rational(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    let (family, u, atoms) = trig_family(arena, expr, var)?;
    let var_expr = arena.intern_sym(RegionKind::Base, var);
    let (a, _b) = affine(arena, u, var, var_expr)?;
    let t_sym = util::fresh_symbol(arena, "__zym_t", &[expr, u]);
    let t_expr = arena.intern_sym(RegionKind::Base, t_sym);
    let mut replacements: Vec<(ExprId, ExprId)> = Vec::new();
    for atom in atoms {
        let repl = rational_in_t(arena, atom, family, t_expr)?;
        replacements.push((atom, repl));
    }
    let substituted = util::subs_nodes(arena, RegionKind::Base, expr, &replacements);
    let dx = match family {
        Family::Circular => {
            // t = tan(u/2), du = a dx, dt = (a/2)(1+t^2) dx.
            let one_plus_t2 = arena.add(
                RegionKind::Base,
                &[
                    ExprId::ONE,
                    arena.pow(RegionKind::Base, t_expr, arena.int(RegionKind::Base, 2)),
                ],
            );
            util::div(
                arena,
                RegionKind::Base,
                arena.int(RegionKind::Base, 2),
                arena.mul(RegionKind::Base, &[a, one_plus_t2]),
            )
        }
        Family::Hyperbolic => {
            // t = exp(u), dt = a t dx.
            util::div(
                arena,
                RegionKind::Base,
                ExprId::ONE,
                arena.mul(RegionKind::Base, &[a, t_expr]),
            )
        }
    };
    let raw = arena.mul(RegionKind::Base, &[substituted, dx]);
    // Keep the raw Weierstrass/Hyperbolic integrand: it is already a rational
    // function, and aggressive expansion can re-nest denominators in a form
    // the rational engine then has to undo.
    let mut integrand = zym_rules::rat_normal(arena, raw);
    integrand = util::normalize_radicals(arena, integrand);
    integrand = zym_rules::simplify_fast(arena, integrand);
    if !util::free_of(arena, integrand, var) {
        return None;
    }
    let inner = integrate_local(arena, integrand, t_sym, depth + 1);
    let inner = inner?;
    let back_arg = match family {
        Family::Circular => arena.mul(RegionKind::Base, &[arena.rat(RegionKind::Base, 1, 2), u]),
        Family::Hyperbolic => u,
    };
    let back_fun = match family {
        Family::Circular => FunKind::Tan,
        Family::Hyperbolic => FunKind::Exp,
    };
    let back = arena.fun(RegionKind::Base, back_fun, &[back_arg]);
    let out = util::subs_symbol(arena, RegionKind::Base, inner, t_sym, back);
    let out = verify::tidy(arena, out, var);
    if verify::certify_trig_rational(arena, expr, out, var)
        || verify::certify(arena, expr, out, var)
    {
        Some(out)
    } else {
        None
    }
}
