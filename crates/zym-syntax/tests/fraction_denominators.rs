//! Rational coefficient denominators merge into a product's primary fraction
//! (`16/(3*(x - 2))`, not `16/((x - 2)*3)`), the merged denominator keeps
//! `1/(a*b)` distinct from `1/a/b`, and every printed form round-trips to the
//! exact canonical id.

use zym_core::{Arena, ExprId, Op, RegionKind};
use zym_syntax::{format_infix, format_latex, parse_infix, parse_latex};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn inv(arena: &Arena, e: ExprId) -> ExprId {
    arena.pow(B, e, int(arena, -1))
}

fn div(arena: &Arena, num: ExprId, den: ExprId) -> ExprId {
    arena.mul(B, &[num, inv(arena, den)])
}

/// Asserts LaTeX and infix spelling, then that both parse back to `id`.
fn assert_forms(arena: &Arena, id: ExprId, latex: &str, infix: &str) {
    assert_eq!(format_latex(arena, id), latex, "latex spelling");
    assert_eq!(format_infix(arena, id), infix, "infix spelling");
    assert_eq!(
        parse_latex(arena, latex).expect("latex parses"),
        id,
        "latex round-trip `{latex}`"
    );
    assert_eq!(
        parse_infix(arena, infix).expect("infix parses"),
        id,
        "infix round-trip `{infix}`"
    );
}

#[test]
fn positive_apart_term_merges_rational_denominator() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let den = arena.mul(B, &[int(&arena, 3), arena.sub(B, x, int(&arena, 2))]);
    let id = div(&arena, int(&arena, 16), den);
    assert_forms(
        &arena,
        id,
        "\\frac{16}{3 \\left(x - 2\\right)}",
        "16/(3*(x - 2))",
    );
}

#[test]
fn negative_apart_term_explicitly_prints_the_unit_numerator() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let den = arena.mul(B, &[int(&arena, 3), arena.add(B, &[x, int(&arena, 1)])]);
    let id = div(&arena, int(&arena, -1), den);
    assert_forms(
        &arena,
        id,
        "-\\frac{1}{3 \\left(x + 1\\right)}",
        "-1/(3*(x + 1))",
    );
}

#[test]
fn squared_symbolic_denominator_keeps_its_power() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let square = arena.pow(B, arena.sub(B, x, int(&arena, 2)), int(&arena, 2));
    let id = div(
        &arena,
        int(&arena, 16),
        arena.mul(B, &[int(&arena, 3), square]),
    );
    assert_forms(
        &arena,
        id,
        "\\frac{16}{3 \\left(x - 2\\right)^{2}}",
        "16/(3*(x - 2)^2)",
    );
}

#[test]
fn grouped_product_denominator_stays_grouped() {
    let arena = Arena::new(4);
    let (x, y) = (sym(&arena, "x"), sym(&arena, "y"));
    let id = div(
        &arena,
        int(&arena, 1),
        arena.mul(B, &[int(&arena, 3), x, y]),
    );
    assert_forms(&arena, id, "\\frac{1}{3 x y}", "1/(3*x*y)");
}

#[test]
fn separate_reciprocals_stay_chained() {
    let arena = Arena::new(4);
    let (x, y) = (sym(&arena, "x"), sym(&arena, "y"));
    let one_third = arena.rat(B, 1, 3);
    let id = arena.mul(B, &[one_third, inv(&arena, x), inv(&arena, y)]);
    assert_forms(&arena, id, "\\frac{1}{3 x} \\frac{1}{y}", "1/(3*x)/y");
}

#[test]
fn numeric_power_denominator_gets_a_multiplication_dot() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let two_to_x = arena.pow(B, int(&arena, 2), x);
    let id = div(
        &arena,
        int(&arena, 1),
        arena.mul(B, &[int(&arena, 3), two_to_x]),
    );
    assert_forms(&arena, id, "\\frac{1}{3 \\cdot 2^{x}}", "1/(3*2^x)");
}

#[test]
fn reciprocal_of_negated_symbol_extracts_the_sign() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let id = div(&arena, int(&arena, 1), arena.neg(B, x));
    assert_forms(&arena, id, "-\\frac{1}{x}", "-1/x");
}

#[test]
fn rational_coefficient_without_symbolic_denominator_is_unchanged() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    // `(2/3)*x` keeps the compact one-fraction form.
    let id = arena.mul(B, &[arena.rat(B, 2, 3), x]);
    assert_forms(&arena, id, "\\frac{2 x}{3}", "2*x/3");
}

#[test]
fn numerator_factor_merges_with_the_rational_denominator() {
    let arena = Arena::new(4);
    let (x, y) = (sym(&arena, "x"), sym(&arena, "y"));
    let id = div(&arena, y, arena.mul(B, &[int(&arena, 2), x]));
    assert_forms(&arena, id, "\\frac{y}{2 x}", "y/(2*x)");
}

#[test]
fn reciprocal_without_rational_coefficient_stays_factored() {
    let arena = Arena::new(4);
    let (x, y) = (sym(&arena, "x"), sym(&arena, "y"));
    // `(x*y)^-1` keeps its factored denominator instead of splitting into
    // `x^-1*y^-1`.
    let id = inv(&arena, arena.mul(B, &[x, y]));
    assert_eq!(arena.op(id), Op::Pow);
    let children = arena.children_of(id);
    assert_eq!(children[0], arena.mul(B, &[x, y]));
    assert_forms(&arena, id, "\\frac{1}{x y}", "1/(x*y)");
}

#[test]
fn reciprocal_extracts_only_exact_rational_coefficients() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let two_x = arena.mul(B, &[int(&arena, 2), x]);
    // `(2*x)^-1 == (1/2)*x^-1`.
    let reciprocal = inv(&arena, two_x);
    let expected = arena.mul(B, &[arena.rat(B, 1, 2), inv(&arena, x)]);
    assert_eq!(reciprocal, expected);

    // `1/(-x) == -1/x`.
    let neg_recip = inv(&arena, arena.neg(B, x));
    assert_eq!(neg_recip, arena.neg(B, inv(&arena, x)));
}

#[test]
fn large_integer_power_is_not_distributed() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let two_x = arena.mul(B, &[int(&arena, 2), x]);
    let id = arena.pow(B, two_x, int(&arena, 1000));
    // `(2*x)^1000` must stay a single `Pow`; expanding it would build a
    // 3000-bit `2^1000` in the arena.
    assert_eq!(arena.op(id), Op::Pow);
    assert_eq!(arena.children_of(id), &[two_x, int(&arena, 1000)]);
    assert_forms(&arena, id, "\\left(2 x\\right)^{1000}", "(2*x)^1000");
}
