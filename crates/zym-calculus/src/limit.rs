//! Directional and two-sided limits: direct extended-real evaluation, exact
//! series leading terms (including logarithmic terms), Gruntz mrv rewriting at
//! infinity, and a bounded L'Hôpital fallback.
//!
//! Every undetermined case returns `None` internally, which the public
//! [`limit`] turns into an inert `ExtKind::Limit` node. A sign is never
//! guessed: when `arena.ask` cannot decide it, the limit stays inert.

use zym_core::{Arena, Coeff8, ConstId, ExprId, ExtKind, FunKind, Op, RegionKind, SymbolId};

use crate::series;
use crate::util;
use crate::Direction;

const MAX_DEPTH: usize = 10;
const MAX_LHOPITAL: usize = 6;

/// Extended-real value used by the direct evaluator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Val {
    Fin(ExprId),
    PosInf,
    NegInf,
    Indet,
}

impl Val {
    fn into_expr(self, arena: &Arena) -> Option<ExprId> {
        match self {
            Val::Fin(e) => Some(e),
            Val::PosInf => Some(arena.const_in(RegionKind::Base, ConstId::Infinity)),
            Val::NegInf => Some(arena.const_in(RegionKind::Base, ConstId::NegInfinity)),
            Val::Indet => None,
        }
    }
}

fn inf(arena: &Arena, sign: i8) -> ExprId {
    if sign >= 0 {
        arena.const_in(RegionKind::Base, ConstId::Infinity)
    } else {
        arena.const_in(RegionKind::Base, ConstId::NegInfinity)
    }
}

// ----------------------------------------------------------------------
// Public entry point
// ----------------------------------------------------------------------

/// Directional limit of `expr` as `var -> point`.
///
/// Returns the exact value (possibly `+oo` / `-oo`) or the canonical inert
/// `ExtKind::Limit` node when no value can be established.
pub fn limit(arena: &Arena, expr: ExprId, var: SymbolId, point: ExprId, dir: Direction) -> ExprId {
    let local = zym_core::private_arena();
    let (Some(local_expr), Some(local_point)) = (
        local.copy_expr_from(arena, expr, RegionKind::Base),
        local.copy_expr_from(arena, point, RegionKind::Base),
    ) else {
        return crate::inert::inert_limit(arena, RegionKind::Base, expr, var, point, dir);
    };
    let local_var = local.symbols.intern(arena.symbols.name(var));
    match limit_local(&local, local_expr, local_var, local_point, dir, 0) {
        Some(v) => arena
            .copy_expr_from(&local, normalise_e(&local, v), RegionKind::Base)
            .unwrap_or_else(|| {
                crate::inert::inert_limit(arena, RegionKind::Base, expr, var, point, dir)
            }),
        None => crate::inert::inert_limit(arena, RegionKind::Base, expr, var, point, dir),
    }
}

/// `exp(1)` is the canonical scalar for `e`; normalise it so callers see the
/// constant leaf.
fn normalise_e(arena: &Arena, v: ExprId) -> ExprId {
    if arena.fun_kind(v) == Some(FunKind::Exp) {
        let ch = arena.children_of(v);
        if ch.len() == 1 && ch[0] == ExprId::ONE {
            return arena.const_in(RegionKind::Base, ConstId::E);
        }
    }
    v
}

fn limit_local(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    point: ExprId,
    dir: Direction,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    if util::free_of(arena, expr, var) {
        return Some(expr);
    }
    if util::is_nan(arena, point) || !util::free_of(arena, point, var) {
        return None;
    }
    if let Some(sign) = util::infinity_sign(arena, point) {
        let pval = if sign > 0 { Val::PosInf } else { Val::NegInf };
        return limit_at_infinity(arena, expr, var, pval, depth);
    }
    let (right, left) = match dir {
        Direction::Both => (true, true),
        Direction::Right => (true, false),
        Direction::Left => (false, true),
    };
    let mut value: Option<ExprId> = None;
    for side in [1i8, -1i8] {
        let active = if side > 0 { right } else { left };
        if !active {
            continue;
        }
        let v = limit_finite(arena, expr, var, point, side, depth)?;
        match value {
            None => value = Some(v),
            Some(prev) => {
                if prev != v {
                    return None;
                }
            }
        }
    }
    value
}

// ----------------------------------------------------------------------
// Finite points
// ----------------------------------------------------------------------

fn limit_finite(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    point: ExprId,
    side: i8,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    // 1. Direct substitution with extended-real folding.
    let substituted = util::subs_symbol(arena, RegionKind::Base, expr, var, point);
    let direct = fold_val(arena, substituted, var, Val::Fin(point), side);
    if let Some(v) = direct.into_expr(arena) {
        return Some(v);
    }
    // 2. Exact series leading term.
    for order in [12u32, 20, 32, 48, 64] {
        let Ok((terms, _, log_sym)) = series::series_raw(arena, expr, var, point, order, side)
        else {
            continue;
        };
        let Some(&(e, c)) = terms.first() else {
            return Some(ExprId::ZERO);
        };
        return apply_leading_term(arena, var, c, e, log_sym, false, depth);
    }
    // 3. Bounded L'Hôpital fallback.
    lhopital(arena, expr, var, point, side, depth)
}

// ----------------------------------------------------------------------
// Infinity
// ----------------------------------------------------------------------

fn limit_at_infinity(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    pval: Val,
    depth: usize,
) -> Option<ExprId> {
    // Direct extended-real evaluation.
    let direct = fold_val(arena, expr, var, pval, 1);
    if let Some(v) = direct.into_expr(arena) {
        return Some(v);
    }
    // Negative infinity maps to positive infinity by `x -> -x`.
    if pval == Val::NegInf {
        let var_expr = arena.intern_sym(RegionKind::Base, var);
        let neg = arena.neg(RegionKind::Base, var_expr);
        let flipped = util::subs_symbol(arena, RegionKind::Base, expr, var, neg);
        let p = arena.const_in(RegionKind::Base, ConstId::Infinity);
        return limit_local(arena, flipped, var, p, Direction::Right, depth + 1);
    }
    // Non-integer / symbolic powers become exponentials so the mrv machinery
    // and the series engine see a pure exp-log tower.
    let rewritten = util::rewrite_variable_powers(arena, RegionKind::Base, expr, var);
    let point = arena.const_in(RegionKind::Base, ConstId::Infinity);
    for order in [12u32, 20, 32, 48, 64] {
        let Ok((terms, _, log_sym)) = series::series_raw(arena, rewritten, var, point, order, 1)
        else {
            continue;
        };
        let Some(&(e, c)) = terms.first() else {
            return Some(ExprId::ZERO);
        };
        return apply_leading_term(arena, var, c, e, log_sym, true, depth);
    }
    mrv_limit(arena, rewritten, var, depth)
}

/// Gruntz mrv limit for `x -> +oo`.
fn mrv_limit(arena: &Arena, expr: ExprId, var: SymbolId, depth: usize) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    let atoms = util::exp_atoms(arena, expr);
    if atoms.is_empty() {
        return None;
    }
    // Growth of each atom's exponent at +oo.
    let mut candidates: Vec<(ExprId, ExprId)> = Vec::new(); // (atom, exponent g)
    for atom in atoms {
        let ch = arena.children_of(atom).to_vec();
        if ch.len() != 1 {
            return None;
        }
        let g = ch[0];
        match fold_val(arena, g, var, Val::PosInf, 1) {
            Val::PosInf => candidates.push((atom, g)),
            Val::NegInf | Val::Fin(_) => {}
            Val::Indet => return None,
        }
    }
    if candidates.is_empty() {
        return None;
    }
    // Pick the fastest-growing exponent.
    let mut best = 0usize;
    for i in 1..candidates.len() {
        let (order, _) = ratio_limit(arena, candidates[i].1, candidates[best].1, var, depth)?;
        if order == RatOrder::Faster {
            best = i;
        }
    }
    let g = candidates[best].1;
    // Class membership and rewrite exponents.
    let mut replacements: Vec<(ExprId, ExprId, Coeff8)> = Vec::new();
    for &(atom, v) in &candidates {
        let (order, value) = ratio_limit(arena, v, g, var, depth)?;
        match order {
            RatOrder::Same => {}
            RatOrder::Slower => continue,
            RatOrder::Faster => return None,
        }
        let (n, d) = util::rational(arena, value)?;
        let e = Coeff8::from_rat_i128(n, d, &arena.base_big)?;
        if e.is_zero(&arena.base_big) {
            continue;
        }
        let e_expr = arena.intern_int(RegionKind::Base, e);
        let scaled = arena.mul(RegionKind::Base, &[e_expr, g]);
        let residual = arena.sub(RegionKind::Base, v, scaled);
        let c = arena.fun(RegionKind::Base, FunKind::Exp, &[residual]);
        replacements.push((atom, c, e));
    }
    if replacements.is_empty() {
        return None;
    }
    // Fresh series variable w = exp(-g).
    let w_sym = util::fresh_symbol(arena, "__zym_w");
    let w_expr = arena.intern_sym(RegionKind::Base, w_sym);
    let mut subst: Vec<(ExprId, ExprId)> = Vec::new();
    for (atom, c, e) in replacements {
        let neg_e = arena.intern_int(RegionKind::Base, e.neg(&arena.base_big));
        let wpow = util::build_pow(arena, RegionKind::Base, w_expr, neg_e);
        let repl = arena.mul(RegionKind::Base, &[c, wpow]);
        subst.push((atom, repl));
    }
    let rewritten = util::subs_nodes(arena, RegionKind::Base, expr, &subst);
    // Series in w -> 0+.
    for order in [12u32, 20, 32, 48, 64] {
        let Ok((terms, _, log_sym)) =
            series::series_raw(arena, rewritten, w_sym, ExprId::ZERO, order, 1)
        else {
            continue;
        };
        let Some(&(e, c)) = terms.first() else {
            return Some(ExprId::ZERO);
        };
        return apply_leading_term(arena, var, c, e, log_sym, true, depth);
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RatOrder {
    Faster,
    Slower,
    Same,
}

/// Growth comparison of two positive growing exponents at `+oo`.
///
/// Returns the comparison class and the limit value of `numerator/denominator`
/// (used to recover the exact rational class exponent).
fn ratio_limit(
    arena: &Arena,
    numerator: ExprId,
    denominator: ExprId,
    var: SymbolId,
    depth: usize,
) -> Option<(RatOrder, ExprId)> {
    let inv = util::build_pow(
        arena,
        RegionKind::Base,
        denominator,
        arena.int(RegionKind::Base, -1),
    );
    let ratio = arena.mul(RegionKind::Base, &[numerator, inv]);
    let p = arena.const_in(RegionKind::Base, ConstId::Infinity);
    let value = limit_local(arena, ratio, var, p, Direction::Right, depth + 1)?;
    if value == p {
        return Some((RatOrder::Faster, value));
    }
    if util::infinity_sign(arena, value) == Some(-1) {
        return Some((RatOrder::Slower, value));
    }
    match util::rational(arena, value) {
        Some((0, _)) => Some((RatOrder::Slower, value)),
        Some(_) => Some((RatOrder::Same, value)),
        None => None,
    }
}

// ----------------------------------------------------------------------
// Leading-term rules
// ----------------------------------------------------------------------

fn apply_leading_term(
    arena: &Arena,
    var: SymbolId,
    coeff: ExprId,
    exp: Coeff8,
    log_sym: SymbolId,
    at_infinity: bool,
    depth: usize,
) -> Option<ExprId> {
    let big = &arena.base_big;
    let (m, q) = series::log_decompose(arena, coeff, log_sym)?;
    let sign_of_exp = exp.cmp_content(Coeff8::ZERO, big);
    if sign_of_exp == std::cmp::Ordering::Greater {
        return Some(ExprId::ZERO);
    }
    if sign_of_exp == std::cmp::Ordering::Less {
        let s = sign_any(arena, var, q, at_infinity, depth)?;
        return Some(inf(arena, if m % 2 == 0 { s } else { -s }));
    }
    // exp == 0
    if m == 0 {
        if at_infinity {
            let p = arena.const_in(RegionKind::Base, ConstId::Infinity);
            return limit_local(arena, q, var, p, Direction::Right, depth + 1);
        }
        return Some(q);
    }
    if m < 0 {
        return Some(ExprId::ZERO);
    }
    let s = sign_any(arena, var, q, at_infinity, depth)?;
    Some(inf(arena, if m % 2 == 0 { s } else { -s }))
}

fn sign_any(
    arena: &Arena,
    var: SymbolId,
    expr: ExprId,
    at_infinity: bool,
    depth: usize,
) -> Option<i8> {
    if at_infinity {
        return sign_at_infinity(arena, var, expr, depth);
    }
    sign_of(arena, expr)
}

/// Sign of a value expression (no variable dependence).
fn sign_of(arena: &Arena, expr: ExprId) -> Option<i8> {
    if let Some((n, _)) = util::rational(arena, expr) {
        return Some(if n > 0 {
            1
        } else if n < 0 {
            -1
        } else {
            0
        });
    }
    if let Some(s) = util::infinity_sign(arena, expr) {
        return Some(s);
    }
    if matches!(arena.fun_kind(expr), Some(FunKind::Exp)) {
        return Some(1);
    }
    if arena.ask(expr, zym_core::Predicate::Positive).is_true() {
        return Some(1);
    }
    if arena.ask(expr, zym_core::Predicate::Negative).is_true() {
        return Some(-1);
    }
    None
}

/// Sign of `expr` for large positive `var`.
fn sign_at_infinity(arena: &Arena, var: SymbolId, expr: ExprId, depth: usize) -> Option<i8> {
    if depth > MAX_DEPTH {
        return None;
    }
    if util::free_of(arena, expr, var) {
        return sign_of(arena, expr);
    }
    match arena.op(expr) {
        Op::Sym => Some(1),
        Op::Mul => {
            let mut sign = 1i8;
            for &f in arena.children_of(expr) {
                let s = sign_at_infinity(arena, var, f, depth + 1)?;
                if s == 0 {
                    return None;
                }
                sign *= s;
            }
            Some(sign)
        }
        Op::Pow => {
            let ch = arena.children_of(expr);
            if ch.len() != 2 {
                return None;
            }
            let base_sign = sign_at_infinity(arena, var, ch[0], depth + 1)?;
            let (n, d) = util::rational(arena, ch[1])?;
            if d == 1 {
                if base_sign >= 0 {
                    Some(1)
                } else {
                    Some(if (n & 1) != 0 { -1 } else { 1 })
                }
            } else if base_sign > 0 {
                Some(1)
            } else {
                None
            }
        }
        Op::Fun => match arena.fun_kind(expr) {
            Some(FunKind::Exp) => Some(1),
            Some(FunKind::Abs) => Some(1),
            Some(FunKind::Sqrt) => Some(1),
            Some(FunKind::Cosh) => Some(1),
            Some(FunKind::Atan) => {
                sign_at_infinity(arena, var, arena.children_of(expr)[0], depth + 1)
            }
            Some(FunKind::Sinh | FunKind::Tanh) => {
                sign_at_infinity(arena, var, arena.children_of(expr)[0], depth + 1)
            }
            _ => limit_sign(arena, var, expr, depth),
        },
        Op::Add => {
            let mut sign: Option<i8> = None;
            for &c in arena.children_of(expr) {
                let s = sign_at_infinity(arena, var, c, depth + 1)?;
                if s == 0 {
                    return None;
                }
                match sign {
                    None => sign = Some(s),
                    Some(prev) if prev == s => {}
                    Some(_) => return limit_sign(arena, var, expr, depth),
                }
            }
            sign
        }
        _ => limit_sign(arena, var, expr, depth),
    }
}

fn limit_sign(arena: &Arena, var: SymbolId, expr: ExprId, depth: usize) -> Option<i8> {
    let p = arena.const_in(RegionKind::Base, ConstId::Infinity);
    let v = limit_local(arena, expr, var, p, Direction::Right, depth + 1)?;
    if let Some(s) = util::infinity_sign(arena, v) {
        return Some(s);
    }
    sign_of(arena, v).filter(|&s| s != 0)
}

// ----------------------------------------------------------------------
// Extended-real evaluator
// ----------------------------------------------------------------------

/// Evaluates `expr` with `var` replaced by the extended value `point`.
fn fold_val(arena: &Arena, expr: ExprId, var: SymbolId, point: Val, side: i8) -> Val {
    if let Some(s) = util::infinity_sign(arena, expr) {
        return if s > 0 { Val::PosInf } else { Val::NegInf };
    }
    if util::is_nan(arena, expr) {
        return Val::Indet;
    }
    let mut memo: hashbrown::HashMap<ExprId, Val> = hashbrown::HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(expr, 0)];
    let mut children_vals: Vec<Val> = Vec::new();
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
        let node = arena.node(id);
        let val = if let Some(s) = util::infinity_sign(arena, id) {
            if s > 0 {
                Val::PosInf
            } else {
                Val::NegInf
            }
        } else if util::is_nan(arena, id) {
            Val::Indet
        } else {
            match node.op() {
                Op::Zero | Op::Int | Op::Rat => Val::Fin(id),
                Op::Sym => {
                    if node.payload == var.0 {
                        point
                    } else {
                        Val::Fin(id)
                    }
                }
                Op::Add | Op::Mul | Op::Pow | Op::Fun | Op::Ext => {
                    children_vals.clear();
                    let mut any_extended = false;
                    for &c in children {
                        let v = memo.get(&c).copied().unwrap_or(Val::Fin(c));
                        if !matches!(v, Val::Fin(_)) {
                            any_extended = true;
                        }
                        children_vals.push(v);
                    }
                    if node.op() == Op::Ext && !any_extended {
                        Val::Fin(id)
                    } else if !any_extended && node.op() != Op::Pow && node.op() != Op::Fun {
                        let folded_children: Vec<ExprId> = children_vals
                            .iter()
                            .map(|v| match v {
                                Val::Fin(e) => *e,
                                _ => ExprId::ZERO,
                            })
                            .collect();
                        let rebuilt =
                            zym_rules::rebuild_node(arena, RegionKind::Base, id, &folded_children);
                        let folded = zym_rules::simplify_fast(arena, rebuilt);
                        if util::is_nan(arena, folded) {
                            Val::Indet
                        } else {
                            Val::Fin(folded)
                        }
                    } else {
                        // Powers must go through the extended rules: the
                        // canonical rebuild refuses `0^non-positive`, and a
                        // refused rebuild would leak the variable into a
                        // supposedly finite value.
                        apply_extended(arena, node.op(), id, &children_vals, side)
                    }
                }
            }
        };
        memo.insert(id, val);
    }
    memo.get(&expr).copied().unwrap_or(Val::Indet)
}

fn apply_extended(arena: &Arena, op: Op, id: ExprId, vals: &[Val], side: i8) -> Val {
    match op {
        Op::Add => {
            let mut pos = false;
            let mut neg = false;
            let mut finite: Vec<ExprId> = Vec::new();
            for v in vals {
                match v {
                    Val::Fin(e) => finite.push(*e),
                    Val::PosInf => pos = true,
                    Val::NegInf => neg = true,
                    Val::Indet => return Val::Indet,
                }
            }
            if pos && neg {
                return Val::Indet;
            }
            if pos {
                return Val::PosInf;
            }
            if neg {
                return Val::NegInf;
            }
            Val::Fin(arena.add(RegionKind::Base, &finite))
        }
        Op::Mul => {
            let mut inf_sign = 1i8;
            let mut inf_count = 0usize;
            let mut finite: Vec<ExprId> = Vec::new();
            let mut zero = false;
            for v in vals {
                match v {
                    Val::Fin(e) => {
                        if util::is_numeric_zero(arena, *e) {
                            zero = true;
                        }
                        finite.push(*e);
                    }
                    Val::PosInf => inf_count += 1,
                    Val::NegInf => {
                        inf_count += 1;
                        inf_sign = -inf_sign;
                    }
                    Val::Indet => return Val::Indet,
                }
            }
            if inf_count == 0 {
                return Val::Fin(arena.mul(RegionKind::Base, &finite));
            }
            if zero {
                return Val::Indet;
            }
            for &f in &finite {
                match sign_of(arena, f) {
                    Some(0) => return Val::Indet,
                    Some(s) => inf_sign *= s,
                    None => return Val::Indet,
                }
            }
            if inf_sign >= 0 {
                Val::PosInf
            } else {
                Val::NegInf
            }
        }
        Op::Pow => {
            if vals.len() != 2 {
                return Val::Indet;
            }
            let (base, expv) = (vals[0], vals[1]);
            match (base, expv) {
                (Val::Indet, _) | (_, Val::Indet) => Val::Indet,
                (Val::Fin(b), Val::Fin(e)) => {
                    if util::is_numeric_zero(arena, b) {
                        if let Some((n, d)) = util::rational(arena, e) {
                            if n == 0 {
                                return Val::Indet;
                            }
                            if n < 0 {
                                if d != 1 {
                                    return Val::Indet;
                                }
                                let odd = (n & 1) != 0;
                                return if side >= 0 || !odd {
                                    Val::PosInf
                                } else {
                                    Val::NegInf
                                };
                            }
                        }
                    }
                    let out = util::build_pow(arena, RegionKind::Base, b, e);
                    if util::is_nan(arena, out) {
                        Val::Indet
                    } else {
                        Val::Fin(zym_rules::simplify_fast(arena, out))
                    }
                }
                (Val::Fin(b), Val::PosInf) => match util::rational(arena, b) {
                    Some((1, 1)) => Val::Indet,
                    Some((n, d)) if d == 1 && n > 1 => Val::PosInf,
                    Some((n, d)) if d == 1 && n == 0 => Val::Fin(ExprId::ZERO),
                    _ => Val::Indet,
                },
                (Val::Fin(b), Val::NegInf) => match util::rational(arena, b) {
                    Some((1, 1)) => Val::Indet,
                    Some((n, d)) if d == 1 && n > 1 => Val::Fin(ExprId::ZERO),
                    Some((n, d)) if d == 1 && n == 0 => Val::Indet,
                    _ => Val::Indet,
                },
                (Val::PosInf, Val::Fin(e)) => match util::rational(arena, e) {
                    Some((n, _)) => {
                        if n > 0 {
                            Val::PosInf
                        } else if n < 0 {
                            Val::Fin(ExprId::ZERO)
                        } else {
                            Val::Indet
                        }
                    }
                    None => match arena.ask(e, zym_core::Predicate::Positive) {
                        zym_core::Tri::True => Val::PosInf,
                        zym_core::Tri::False => Val::Fin(ExprId::ZERO),
                        zym_core::Tri::Unknown => Val::Indet,
                    },
                },
                (Val::NegInf, Val::Fin(e)) => match util::rational(arena, e) {
                    Some((n, d)) => {
                        if n > 0 {
                            if d == 1 && (n & 1) != 0 {
                                Val::NegInf
                            } else {
                                Val::PosInf
                            }
                        } else if n < 0 {
                            Val::Fin(ExprId::ZERO)
                        } else {
                            Val::Indet
                        }
                    }
                    None => Val::Indet,
                },
                (Val::PosInf, Val::PosInf) => Val::PosInf,
                (Val::PosInf, Val::NegInf) => Val::Fin(ExprId::ZERO),
                (Val::NegInf, Val::PosInf) => Val::PosInf,
                (Val::NegInf, Val::NegInf) => Val::Fin(ExprId::ZERO),
            }
        }
        Op::Fun => {
            let Some(kind) = arena.fun_kind(id) else {
                return Val::Fin(id);
            };
            if vals.len() != 1 {
                return Val::Fin(id);
            }
            let arg = vals[0];
            match (kind, arg) {
                (_, Val::Indet) => Val::Indet,
                (FunKind::Exp, Val::PosInf) => Val::PosInf,
                (FunKind::Exp, Val::NegInf) => Val::Fin(ExprId::ZERO),
                (FunKind::Log, Val::PosInf) => Val::PosInf,
                (FunKind::Log, Val::NegInf) => Val::Indet,
                (FunKind::Log, Val::Fin(e)) => {
                    if util::is_numeric_zero(arena, e) {
                        if side >= 0 {
                            Val::NegInf
                        } else {
                            Val::Indet
                        }
                    } else {
                        match sign_of(arena, e) {
                            Some(1) => {
                                let l = arena.fun(RegionKind::Base, FunKind::Log, &[e]);
                                Val::Fin(zym_rules::simplify_fast(arena, l))
                            }
                            _ => Val::Indet,
                        }
                    }
                }
                (FunKind::Sqrt, Val::PosInf) => Val::PosInf,
                (FunKind::Sqrt, Val::NegInf) => Val::Indet,
                (FunKind::Sqrt, Val::Fin(e)) => match sign_of(arena, e) {
                    Some(1) => {
                        let l = arena.fun(RegionKind::Base, FunKind::Sqrt, &[e]);
                        Val::Fin(zym_rules::simplify_fast(arena, l))
                    }
                    Some(0) => Val::Fin(ExprId::ZERO),
                    _ => Val::Indet,
                },
                (FunKind::Abs, Val::PosInf) | (FunKind::Abs, Val::NegInf) => Val::PosInf,
                (FunKind::Abs, Val::Fin(e)) => {
                    let l = arena.fun(RegionKind::Base, FunKind::Abs, &[e]);
                    Val::Fin(zym_rules::simplify_fast(arena, l))
                }
                (FunKind::Atan, Val::PosInf) => {
                    let half = arena.rat(RegionKind::Base, 1, 2);
                    Val::Fin(arena.mul(RegionKind::Base, &[half, arena.pi()]))
                }
                (FunKind::Atan, Val::NegInf) => {
                    let half = arena.rat(RegionKind::Base, 1, 2);
                    Val::Fin(arena.neg(
                        RegionKind::Base,
                        arena.mul(RegionKind::Base, &[half, arena.pi()]),
                    ))
                }
                (FunKind::Atan, Val::Fin(e)) => {
                    let l = arena.fun(RegionKind::Base, FunKind::Atan, &[e]);
                    Val::Fin(zym_rules::simplify_fast(arena, l))
                }
                (FunKind::Sinh, Val::PosInf) => Val::PosInf,
                (FunKind::Sinh, Val::NegInf) => Val::NegInf,
                (FunKind::Cosh, Val::PosInf) | (FunKind::Cosh, Val::NegInf) => Val::PosInf,
                (FunKind::Tanh, Val::PosInf) => Val::Fin(ExprId::ONE),
                (FunKind::Tanh, Val::NegInf) => Val::Fin(arena.int(RegionKind::Base, -1)),
                (FunKind::Sin | FunKind::Cos, Val::PosInf | Val::NegInf) => Val::Indet,
                (FunKind::Tan | FunKind::Sec, Val::PosInf | Val::NegInf) => Val::Indet,
                (FunKind::Cot | FunKind::Csc, Val::PosInf | Val::NegInf) => Val::Indet,
                (FunKind::Asin, Val::PosInf | Val::NegInf) => Val::Indet,
                (kind, Val::Fin(e)) => {
                    // Reject points where the function has a pole.
                    let pole_probe = match kind {
                        FunKind::Tan | FunKind::Sec => Some(FunKind::Cos),
                        FunKind::Cot | FunKind::Csc => Some(FunKind::Sin),
                        _ => None,
                    };
                    if let Some(probe) = pole_probe {
                        let pv = arena.fun(RegionKind::Base, probe, &[e]);
                        let pv = zym_rules::simplify_fast(arena, pv);
                        if util::is_numeric_zero(arena, pv) {
                            return Val::Indet;
                        }
                    }
                    let l = arena.fun(RegionKind::Base, kind, &[e]);
                    let folded = zym_rules::simplify_fast(arena, l);
                    if util::is_nan(arena, folded) {
                        Val::Indet
                    } else {
                        Val::Fin(folded)
                    }
                }
            }
        }
        Op::Ext => {
            if arena.ext_of(id).map(|e| e.kind) == Some(ExtKind::Order) {
                return Val::Indet;
            }
            Val::Fin(id)
        }
        _ => Val::Fin(id),
    }
}

// ----------------------------------------------------------------------
// L'Hôpital
// ----------------------------------------------------------------------

fn lhopital(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    point: ExprId,
    side: i8,
    depth: usize,
) -> Option<ExprId> {
    if depth > MAX_DEPTH {
        return None;
    }
    let (_num0, den0) = util::split_fraction(arena, expr);
    if util::is_numeric_one(arena, den0) {
        return None;
    }
    let mut current = expr;
    for _ in 0..MAX_LHOPITAL {
        let (num, den) = util::split_fraction(arena, current);
        let nv = limit_finite(arena, num, var, point, side, depth + 1)?;
        let dv = limit_finite(arena, den, var, point, side, depth + 1)?;
        let n_zero = util::is_numeric_zero(arena, nv);
        let d_zero = util::is_numeric_zero(arena, dv);
        let n_inf = util::infinity_sign(arena, nv).is_some();
        let d_inf = util::infinity_sign(arena, dv).is_some();
        if !((n_zero && d_zero) || (n_inf && d_inf)) {
            if d_zero {
                return None;
            }
            let inv = util::build_pow(arena, RegionKind::Base, dv, arena.int(RegionKind::Base, -1));
            let out = arena.mul(RegionKind::Base, &[nv, inv]);
            return Some(zym_rules::simplify_fast(arena, out));
        }
        let dn = zym_rules::diff(arena, num, var);
        let dd = zym_rules::diff(arena, den, var);
        if dd == den && dn == num {
            return None;
        }
        current = arena.mul(
            RegionKind::Base,
            &[
                dn,
                util::build_pow(arena, RegionKind::Base, dd, arena.int(RegionKind::Base, -1)),
            ],
        );
        if let Some(v) = limit_finite(arena, current, var, point, side, depth + 1) {
            return Some(v);
        }
    }
    None
}

/// Public-in-crate: evaluates a finite one-sided limit inside the private
/// arena (no extra copy round-trip).
pub(crate) fn limit_value(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    point: ExprId,
    dir: Direction,
) -> Option<ExprId> {
    limit_local(arena, expr, var, point, dir, 0)
}

/// Exact value of `expr` at a finite point, when it is determinate and
/// finite.
pub(crate) fn eval_at_point(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    point: ExprId,
) -> Option<ExprId> {
    let v = fold_val(arena, expr, var, Val::Fin(point), 1).into_expr(arena)?;
    if util::infinity_sign(arena, v).is_some() || util::is_nan(arena, v) {
        return None;
    }
    Some(v)
}
