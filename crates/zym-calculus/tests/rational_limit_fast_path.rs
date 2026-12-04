//! Regression: rational functions at `±oo` take the degree/leading-coefficient
//! fast path instead of entering the series or Gruntz machinery.
//!
//! The op-amp transfer function is the motivating case: its gain limit
//! `A -> oo` used to traverse the full series engine even though the answer is
//! the ratio of the two leading coefficients.

use std::time::Instant;

use zym_calculus::{limit, Direction};
use zym_core::{Arena, ConstId, ExprId, RegionKind};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    let sym = arena.symbol(name);
    arena.intern_sym(B, sym)
}

fn add(arena: &Arena, terms: &[ExprId]) -> ExprId {
    arena.add(B, terms)
}

fn mul(arena: &Arena, factors: &[ExprId]) -> ExprId {
    arena.mul(B, factors)
}

fn div(arena: &Arena, num: ExprId, den: ExprId) -> ExprId {
    let inv = arena.pow(B, den, arena.int(B, -1));
    mul(arena, &[num, inv])
}

fn is_zero(arena: &Arena, expr: ExprId) -> bool {
    let expanded = zym_rules::expand(arena, expr);
    let together = zym_rules::together(arena, expanded);
    let cancelled = zym_rules::cancel(arena, together);
    cancelled == ExprId::ZERO
}

fn infinity(arena: &Arena, negative: bool) -> ExprId {
    if negative {
        arena.const_in_region(B, ConstId::NegInfinity)
    } else {
        arena.const_in_region(B, ConstId::Infinity)
    }
}

fn is_infinity(arena: &Arena, expr: ExprId) -> Option<i8> {
    match arena.const_id(expr)? {
        ConstId::Infinity => Some(1),
        ConstId::NegInfinity => Some(-1),
        _ => None,
    }
}

#[test]
fn opamp_gain_limit_takes_the_rational_fast_path() {
    let arena = Arena::new(8);
    let a = sym(&arena, "A");
    let ri = sym(&arena, "Ri");
    let rf = sym(&arena, "Rf");
    // Closed-form inverting amplifier gain `A*Rf / (Rf + Ri - A*Ri)`.
    let numerator = mul(&arena, &[a, rf]);
    let denominator = add(&arena, &[rf, ri, mul(&arena, &[arena.int(B, -1), a, ri])]);
    let transfer = div(&arena, numerator, denominator);

    let started = Instant::now();
    let value = limit(
        &arena,
        transfer,
        arena.symbol("A"),
        infinity(&arena, false),
        Direction::Right,
    );
    let elapsed = started.elapsed();

    let expected = div(&arena, mul(&arena, &[arena.int(B, -1), rf]), ri);
    let difference = add(&arena, &[value, arena.neg(B, expected)]);
    assert!(is_zero(&arena, difference), "A -> oo limit is not -Rf/Ri");
    // The bound is a release-mode guard against falling back to the series
    // engine; a debug build inlines nothing and is an order of magnitude
    // slower for the same path.
    if !cfg!(debug_assertions) {
        assert!(
            elapsed.as_micros() < 1_000,
            "the rational limit took {elapsed:?}; it should not enter the series engine"
        );
    }
}

#[test]
fn degree_comparison_covers_zero_equal_and_infinite_limits() {
    let arena = Arena::new(4);
    let x_sym = arena.symbol("x");
    let x = arena.intern_sym(B, x_sym);
    let oo = infinity(&arena, false);
    let n_oo = infinity(&arena, true);

    // deg(N) < deg(D) -> 0.
    let falling = div(
        &arena,
        add(&arena, &[x, arena.int(B, 1)]),
        add(&arena, &[mul(&arena, &[x, x]), arena.int(B, 1)]),
    );
    assert!(is_zero(
        &arena,
        limit(&arena, falling, x_sym, oo, Direction::Right)
    ));

    // deg(N) == deg(D) -> leading-coefficient ratio.
    let balanced = div(
        &arena,
        add(
            &arena,
            &[mul(&arena, &[arena.int(B, 2), mul(&arena, &[x, x])]), x],
        ),
        add(
            &arena,
            &[
                mul(&arena, &[arena.int(B, 3), mul(&arena, &[x, x])]),
                arena.int(B, 1),
            ],
        ),
    );
    let ratio = limit(&arena, balanced, x_sym, oo, Direction::Right);
    let expected = div(&arena, arena.int(B, 2), arena.int(B, 3));
    assert!(is_zero(
        &arena,
        add(&arena, &[ratio, arena.neg(B, expected)])
    ));

    // deg(N) > deg(D): the sign follows the leading coefficients, and an odd
    // gap flips it at -oo.
    let growing = div(
        &arena,
        arena.neg(B, mul(&arena, &[arena.int(B, 3), mul(&arena, &[x, x])])),
        add(
            &arena,
            &[mul(&arena, &[arena.int(B, 2), x]), arena.int(B, 1)],
        ),
    );
    assert_eq!(
        is_infinity(&arena, limit(&arena, growing, x_sym, oo, Direction::Right)),
        Some(-1)
    );
    assert_eq!(
        is_infinity(&arena, limit(&arena, growing, x_sym, n_oo, Direction::Left)),
        Some(1)
    );
}

#[test]
fn symbolic_leading_ratio_stays_symbolic() {
    let arena = Arena::new(4);
    let x_sym = arena.symbol("x");
    let x = arena.intern_sym(B, x_sym);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let oo = arena.const_in_region(B, ConstId::Infinity);
    let ratio = div(
        &arena,
        add(&arena, &[mul(&arena, &[a, x]), arena.int(B, 1)]),
        add(&arena, &[mul(&arena, &[b, x]), arena.int(B, 2)]),
    );
    let value = limit(&arena, ratio, x_sym, oo, Direction::Right);
    let expected = div(&arena, a, b);
    assert!(is_zero(
        &arena,
        add(&arena, &[value, arena.neg(B, expected)])
    ));
}
