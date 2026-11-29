//! P1-2 / P1-3 regressions: `remove_o` arity preservation and limits at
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
    let oo = arena.const_in(B, ConstId::Infinity);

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
