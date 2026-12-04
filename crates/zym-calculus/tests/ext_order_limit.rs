//! Regression: `remove_o` arity preservation and limits at
//! infinity that leak the variable.

use zym_calculus::{limit, remove_o, Direction};
use zym_core::{Arena, ConstId, ExprId, ExtKind, ExtNode, FunKind, Op, RegionKind, SpecialId};

const B: RegionKind = RegionKind::Base;

fn order(arena: &Arena, x: ExprId) -> ExprId {
    arena.intern_ext(B, ExtNode::new(ExtKind::Order, 0, 0, 0), &[x])
}

/// `remove_o(sin(O(x)))` must produce `sin(0)` (arity 1) and `fu` must not
/// panic on it.
#[test]
fn remove_o_keeps_builtin_arity() {
    let arena = Arena::new(4);
    let x = arena.intern_sym(B, arena.symbol("x"));
    let sin_order = arena.intern_fun(B, FunKind::Sin, &[order(&arena, x)]);
    let out = remove_o(&arena, sin_order);
    assert_eq!(arena.op(out), Op::Fun);
    assert_eq!(arena.fun_kind(out), Some(FunKind::Sin));
    assert_eq!(
        arena.children_of(out).len(),
        1,
        "sin(O(x)) must not become a zero-arity Sin()"
    );
    assert_eq!(arena.children_of(out)[0], ExprId::ZERO);
    // The historical panic site.
    let _ = zym_rules::fu(&arena, out);
}

/// A custom function with an `Order` argument keeps its arity.
#[test]
fn remove_o_keeps_custom_arity() {
    let arena = Arena::new(4);
    let x = arena.intern_sym(B, arena.symbol("x"));
    let f = arena.symbol("f");
    let fx = arena.intern_custom_fun(B, f, &[x, order(&arena, x)]);
    let out = remove_o(&arena, fx);
    assert_eq!(arena.op(out), Op::Fun);
    assert_eq!(arena.fun_kind(out), None);
    assert_eq!(
        arena.children_of(out).len(),
        2,
        "f(x, O(x)) must stay binary"
    );
    assert_eq!(arena.children_of(out)[1], ExprId::ZERO);
}

/// A limit at infinity must never return an expression still containing the
/// limit variable.
#[test]
fn infinity_limit_does_not_leak_the_variable() {
    let arena = Arena::new(4);
    let var = arena.symbol("x");
    let x = arena.intern_sym(B, var);
    let oo = arena.const_in_region(B, ConstId::Infinity);

    let f = arena.symbol("f");
    let fx = arena.intern_custom_fun(B, f, &[x]);
    let out = limit(&arena, fx, var, oo, Direction::Both);
    assert_eq!(
        arena.ext_of(out).map(|e| e.kind),
        Some(ExtKind::Limit),
        "limit(f(x), x, oo) must stay inert"
    );

    let gamma = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Special, SpecialId::Gamma as u16, 0, 0),
        &[x],
    );
    let out = limit(&arena, gamma, var, oo, Direction::Both);
    assert_eq!(
        arena.ext_of(out).map(|e| e.kind),
        Some(ExtKind::Limit),
        "limit(Gamma(x), x, oo) must stay inert"
    );
}

/// P2-4: a Laurent/Puiseux expansion (pole/branch point) must not carry an
/// integer-power `O(t^N)` remainder; a Taylor expansion still does.
#[test]
fn series_order_term_only_for_taylor_expansions() {
    use zym_calculus::series;

    let arena = Arena::new(16);
    let var = arena.symbol("x");
    let x = arena.intern_sym(B, var);
    let zero = arena.int(B, 0);
    let one = arena.int(B, 1);
    let half = arena.rat(B, 1, 2);

    // sqrt(x) at 0 is a branch point.
    let sqrt = arena.pow(B, x, half);
    let branch = series(&arena, sqrt, var, zero, 5);
    assert_eq!(
        remove_o(&arena, branch),
        branch,
        "sqrt(x) at 0 must not claim an O(x^5) integer remainder"
    );

    // 1/(x-1) at 1 is a pole.
    let pole = arena.pow(B, arena.sub(B, x, one), arena.int(B, -1));
    let laurent = series(&arena, pole, var, one, 4);
    assert_eq!(
        remove_o(&arena, laurent),
        laurent,
        "1/(x-1) at 1 must not claim an O((x-1)^4) integer remainder"
    );

    // A genuine Taylor series keeps its order term.
    let sin = arena.intern_fun(B, FunKind::Sin, &[x]);
    let taylor = series(&arena, sin, var, zero, 5);
    assert_ne!(
        remove_o(&arena, taylor),
        taylor,
        "a Taylor series must keep its order term"
    );
}

/// P2-5: `lim_{x->0+} x^x = 1` (the `0^0` indeterminate resolved through
/// `exp(x log x)`), and the neighbouring `(1+x)^(1/x) -> e`.
#[test]
fn limit_variable_powers_use_exp_log() {
    use zym_calculus::{limit, Direction};

    let arena = Arena::new(16);
    let var = arena.symbol("x");
    let x = arena.intern_sym(B, var);
    let zero = arena.int(B, 0);

    let xx = arena.pow(B, x, x);
    assert_eq!(
        limit(&arena, xx, var, zero, Direction::Right),
        arena.int(B, 1),
        "limit(x^x, x, 0, +) must be 1"
    );

    let one_plus = arena.add(B, &[arena.int(B, 1), x]);
    let inv_x = arena.pow(B, x, arena.int(B, -1));
    let tower = arena.pow(B, one_plus, inv_x);
    assert_eq!(
        limit(&arena, tower, var, zero, Direction::Right),
        arena.const_in_region(B, ConstId::E),
        "(1+x)^(1/x) at 0+ must be e"
    );
}
