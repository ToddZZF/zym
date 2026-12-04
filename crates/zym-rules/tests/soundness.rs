//! Audit Batch 2 regressions for `zym-rules`.
//!
//! Each section is the minimal reproducer from
//! `docs/audit/p6-comprehensive-audit.md`.

use zym_core::{
    Arena, Assumptions, Coeff8, ConstId, ExprId, ExtKind, ExtNode, FunKind, Op, RegionKind,
};
use zym_rules::{
    diff, fu, radsimp, replace_all, simplify, solve_expr, together, trigsimp, Pattern,
};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn rat(arena: &Arena, n: i64, d: i64) -> ExprId {
    arena.rat(B, n, d)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(B, args)
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(B, args)
}

fn pow(arena: &Arena, b: ExprId, e: ExprId) -> ExprId {
    arena.pow(B, b, e)
}

fn powi(arena: &Arena, b: ExprId, k: i64) -> ExprId {
    pow(arena, b, int(arena, k))
}

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(B, k, &[x])
}

fn div(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    mul(arena, &[a, powi(arena, b, -1)])
}

/// Numeric value of `expr` at `(x, y)`, compared with the original.
fn value_at(arena: &Arena, xs: &[ExprId], expr: ExprId, point: &[f64]) -> f64 {
    let program =
        zym_jit::CompiledProgram::compile(arena, xs, &[expr], zym_jit::CompileConfig::default())
            .expect("compile");
    let mut out = [0.0f64; 1];
    program.eval_point(point, &mut out).expect("eval");
    out[0]
}

fn value0(arena: &Arena, expr: ExprId) -> f64 {
    value_at(arena, &[], expr, &[])
}

fn assert_same_constant(arena: &Arena, original: ExprId, rewritten: ExprId) {
    let a = value0(arena, original);
    let b = value0(arena, rewritten);
    let scale = a.abs().max(b.abs()).max(1.0);
    assert!(
        (a - b).abs() <= 1e-12 * scale,
        "constant mismatch: original={a} rewritten={b}"
    );
}

fn assert_same_value<P: AsRef<[f64]>>(
    arena: &Arena,
    original: ExprId,
    rewritten: ExprId,
    xs: &[ExprId],
    points: &[P],
) {
    for p in points {
        let p = p.as_ref();
        let a = value_at(arena, xs, original, p);
        let b = value_at(arena, xs, rewritten, p);
        let scale = a.abs().max(b.abs()).max(1.0);
        assert!(
            (a - b).abs() <= 1e-9 * scale,
            "value mismatch at {p:?}: original={a} rewritten={b}"
        );
    }
}

// ----------------------------------------------------------------------
// P0-1 reproducer B: Scratch MPoly coefficients inside simplify/fu
// ----------------------------------------------------------------------

fn audit_expression(arena: &Arena, x: ExprId, y: ExprId) -> ExprId {
    let inner = add(arena, &[int(arena, 1), y, x]);
    let ninth = powi(arena, rat(arena, 1, 3), -2);
    let minus_eighth = powi(arena, rat(arena, -1, 2), 3);
    let product = mul(arena, &[inner, ninth, minus_eighth]);
    let cube = powi(arena, product, 3);
    let shift = add(arena, &[rat(arena, 1, 3), x]);
    let sin_arg = powi(arena, shift, -2);
    add(arena, &[cube, fun(arena, FunKind::Sin, sin_arg)])
}

#[test]
fn simplify_trigsimp_fu_on_big_scratch_coefficients_do_not_panic() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let xs = [x, y];
    let expr = audit_expression(&arena, x, y);

    let s = simplify(&arena, expr);
    let t = trigsimp(&arena, expr);
    let f = fu(&arena, expr);

    let points = [[0.37, 0.23], [-0.41, 0.91], [1.13, -0.57]];
    assert_same_value(&arena, expr, s, &xs, &points);
    assert_same_value(&arena, expr, t, &xs, &points);
    assert_same_value(&arena, expr, f, &xs, &points);
}

/// 200 repeated rewrites of expressions with big coefficients must not append
/// to `base_big`, and the Scratch correction arena must be reclaimed.
#[test]
fn repeated_simplify_of_big_coefficients_is_zero_leak() {
    let mut arena = Arena::new(8);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let c = arena.intern_int(B, Coeff8::from_i128(1i128 << 62, &arena.base_big));
    let big_expr = add(
        &arena,
        &[
            mul(&arena, &[c, x]),
            mul(&arena, &[c, y]),
            audit_expression(&arena, x, y),
        ],
    );
    let xs = [x, y];
    let points = [[0.37, 0.23]];

    // Warm-up: the first call is allowed to intern result nodes / BigVals.
    let warm = simplify(&arena, big_expr);
    assert_same_value(&arena, big_expr, warm, &xs, &points);
    arena.reset_scratch();
    let base_big = arena.base_big.len();

    for _ in 0..200 {
        let out = simplify(&arena, big_expr);
        assert_eq!(
            arena.base_big.len(),
            base_big,
            "simplify appended to base_big"
        );
        arena.reset_scratch();
        assert_same_value(&arena, big_expr, out, &xs, &points);
    }
    arena.reset_scratch();
    assert_eq!(arena.scratch_big.len(), 0, "scratch_big was not reclaimed");
    assert_eq!(arena.base_big.len(), base_big, "base_big grew after reset");
}

// ----------------------------------------------------------------------
// P0-2: `1 - cos^2 -> sin^2` must not fire for a general magnitude
// ----------------------------------------------------------------------

#[test]
fn trigsimp_keeps_magnitude_before_cosine_square() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let xs = [x];
    let cos2 = powi(&arena, fun(&arena, FunKind::Cos, x), 2);
    let sin2 = powi(&arena, fun(&arena, FunKind::Sin, x), 2);

    for c in [4i64, 2] {
        let expr = add(&arena, &[int(&arena, c), arena.neg(B, cos2)]);
        for rewritten in [trigsimp(&arena, expr), simplify(&arena, expr)] {
            assert_same_value(&arena, expr, rewritten, &xs, &[[0.7]]);
        }
        assert_ne!(trigsimp(&arena, expr), sin2, "dropped the magnitude {c}");
    }
    let expr = add(&arena, &[int(&arena, 9), arena.neg(B, sin2)]);
    for rewritten in [trigsimp(&arena, expr), simplify(&arena, expr)] {
        assert_same_value(&arena, expr, rewritten, &xs, &[[0.7]]);
    }
    assert_ne!(
        trigsimp(&arena, expr),
        powi(&arena, fun(&arena, FunKind::Cos, x), 2),
        "dropped the magnitude 9"
    );
}

// ----------------------------------------------------------------------
// P0-3: the sign of sec^2 - tan^2 comes from the Sec term
// ----------------------------------------------------------------------

#[test]
fn trigsimp_sec_tan_and_csc_cot_signs() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let pi = arena.pi();
    let shifted = add(&arena, &[x, pi]);
    let pi_third = mul(&arena, &[rat(&arena, 1, 3), pi]);

    let sec = |arg| fun(&arena, FunKind::Sec, arg);
    let tan = |arg| fun(&arena, FunKind::Tan, arg);
    let csc = |arg| fun(&arena, FunKind::Csc, arg);
    let cot = |arg| fun(&arena, FunKind::Cot, arg);

    let cases: [(ExprId, ExprId, i64); 6] = [
        // sec(x+pi)^2 - tan(x+pi)^2 = 1
        (
            powi(&arena, sec(shifted), 2),
            powi(&arena, tan(shifted), 2),
            1,
        ),
        // tan(x+pi)^2 - sec(x+pi)^2 = -1
        (
            powi(&arena, tan(shifted), 2),
            powi(&arena, sec(shifted), 2),
            -1,
        ),
        // sec(pi/3)^2 - tan(pi/3)^2 = 1
        (
            powi(&arena, sec(pi_third), 2),
            powi(&arena, tan(pi_third), 2),
            1,
        ),
        // tan(pi/3)^2 - sec(pi/3)^2 = -1
        (
            powi(&arena, tan(pi_third), 2),
            powi(&arena, sec(pi_third), 2),
            -1,
        ),
        // csc(pi/3)^2 - cot(pi/3)^2 = 1
        (
            powi(&arena, csc(pi_third), 2),
            powi(&arena, cot(pi_third), 2),
            1,
        ),
        // cot(pi/3)^2 - csc(pi/3)^2 = -1
        (
            powi(&arena, cot(pi_third), 2),
            powi(&arena, csc(pi_third), 2),
            -1,
        ),
    ];
    for (lhs, rhs, want) in cases {
        let expr = arena.sub(B, lhs, rhs);
        let out = trigsimp(&arena, expr);
        let want = int(&arena, want);
        assert_eq!(
            simplify(&arena, arena.sub(B, out, want)),
            ExprId::ZERO,
            "expected {want:?}, got {out:?}"
        );
        // Both canonical term orders: also check the opposite subtraction.
        let flipped = arena.sub(B, rhs, lhs);
        let out = trigsimp(&arena, flipped);
        let neg_want = arena.neg(B, want);
        assert_eq!(
            simplify(&arena, arena.sub(B, out, neg_want)),
            ExprId::ZERO,
            "flipped order expected {neg_want:?}, got {out:?}"
        );
    }
}

// ----------------------------------------------------------------------
// P0-4: radsimp keeps the scalar factor in 1/(c sqrt(r))
// ----------------------------------------------------------------------

#[test]
fn radsimp_numeric_and_symbolic_scalar_factor() {
    let arena = Arena::new(4);
    let y = sym(&arena, "y");

    // 1/(2 sqrt(2)) = sqrt(2)/4
    let expr = div(
        &arena,
        int(&arena, 1),
        mul(
            &arena,
            &[
                int(&arena, 2),
                pow(&arena, int(&arena, 2), rat(&arena, 1, 2)),
            ],
        ),
    );
    let out = radsimp(&arena, expr);
    assert_same_constant(&arena, expr, out);
    let expected = div(
        &arena,
        pow(&arena, int(&arena, 2), rat(&arena, 1, 2)),
        int(&arena, 4),
    );
    assert_same_constant(&arena, expected, out);

    // Symbolic: 1/((3+y)(2+z)^3 sqrt(3/2) (1/2)).
    let z = sym(&arena, "z");
    let xs = [y, z];
    let three_y = add(&arena, &[int(&arena, 3), y]);
    let two_z = add(&arena, &[int(&arena, 2), z]);
    let root_three_halves = pow(&arena, rat(&arena, 3, 2), rat(&arena, 1, 2));
    let den = mul(
        &arena,
        &[
            three_y,
            powi(&arena, two_z, 3),
            root_three_halves,
            rat(&arena, 1, 2),
        ],
    );
    let expr = div(&arena, int(&arena, 1), den);
    let out = radsimp(&arena, expr);
    for point in [[2.1, 1.3], [0.4, 1.7]] {
        let a = value_at(&arena, &xs, expr, &point);
        let b = value_at(&arena, &xs, out, &point);
        assert!(
            (a - b).abs() <= 1e-12 * a.abs().max(1.0),
            "radsimp mismatch at {point:?}: input={a} output={b}"
        );
    }
}

// ----------------------------------------------------------------------
// P0-5: `together` must preserve non-monic factorization units
// ----------------------------------------------------------------------

#[test]
fn together_preserves_non_unit_factor_contents() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let xs = [x, y];

    let x_third = add(&arena, &[x, rat(&arena, 1, 3)]);
    let y_two = add(&arena, &[y, int(&arena, 2)]);
    let expr = mul(
        &arena,
        &[powi(&arena, x_third, -2), powi(&arena, y_two, -2)],
    );
    let out = together(&arena, expr);
    assert_same_value(
        &arena,
        expr,
        out,
        &xs,
        &[[0.7, 0.3], [-0.2, 1.4], [0.9, -0.6]],
    );
    // The audit's exact expected value (the old buggy result was 1.59333...).
    let value = value_at(&arena, &xs, out, &[0.7, 0.3]);
    assert!(
        (value - 0.177_036_758_732_338_18).abs() < 1e-12,
        "together value {value} != 0.17703675873233818"
    );
}

// ----------------------------------------------------------------------
// P0-8: real-only rules must not fire on explicit complex constants
// ----------------------------------------------------------------------

#[test]
fn real_only_rules_reject_complex_constants() {
    let arena = Arena::new(4);
    let i = arena.const_in_region(B, ConstId::I);
    let four_i = mul(&arena, &[int(&arena, 4), i]);
    let three_plus_4i = add(&arena, &[int(&arena, 3), four_i]);
    let abs_i = fun(&arena, FunKind::Abs, i);
    let abs_3_4i = fun(&arena, FunKind::Abs, three_plus_4i);

    // |i|^2 = 1, |3+4i|^2 = 25 (not i^2 = -1 / (3+4i)^2).
    assert_eq!(simplify(&arena, powi(&arena, abs_i, 2)), int(&arena, 1));
    assert_eq!(simplify(&arena, powi(&arena, abs_3_4i, 2)), int(&arena, 25));

    // sqrt((3+4i)^2) = 3+4i (principal branch, not |3+4i| = 5).
    let squared = powi(&arena, three_plus_4i, 2);
    let sqrt_square = fun(&arena, FunKind::Sqrt, squared);
    assert_eq!(simplify(&arena, sqrt_square), three_plus_4i);

    // log(exp(3i)) must not collapse to 3i (the principal value has -2*pi*i).
    let three_i = mul(&arena, &[int(&arena, 3), i]);
    let log_exp = fun(&arena, FunKind::Log, fun(&arena, FunKind::Exp, three_i));
    assert_ne!(simplify(&arena, log_exp), three_i);

    // asin(3) is outside the real domain: |asin(3)|^2 must not become
    // asin(3)^2.
    let asin3 = fun(&arena, FunKind::Asin, int(&arena, 3));
    let abs_asin3_sq = powi(&arena, fun(&arena, FunKind::Abs, asin3), 2);
    assert_ne!(simplify(&arena, abs_asin3_sq), powi(&arena, asin3, 2));

    // Real symbols keep the old behaviour.
    let pos = arena.symbol_with_assumptions("p", Assumptions::POSITIVE);
    let p = arena.intern_sym(B, pos);
    let pos_expr = fun(&arena, FunKind::Sqrt, powi(&arena, p, 2));
    assert_eq!(simplify(&arena, pos_expr), p);
    let y = sym(&arena, "y");
    let sqrt_y2 = simplify(&arena, fun(&arena, FunKind::Sqrt, powi(&arena, y, 2)));
    assert_eq!(sqrt_y2, fun(&arena, FunKind::Abs, y));
}

// ----------------------------------------------------------------------
// P0-7: `diff` must not silently return zero for custom functions
// ----------------------------------------------------------------------

#[test]
fn diff_custom_functions_returns_inert_derivative() {
    let arena = Arena::new(4);
    let var = arena.symbol("x");
    let x = arena.intern_sym(B, var);
    let y_sym = arena.symbol("y");
    let y = arena.intern_sym(B, y_sym);
    let f = arena.symbol("f");
    let fx = arena.intern_custom_fun(B, f, &[x]);
    let fy = arena.intern_custom_fun(B, f, &[y]);

    let d = diff(&arena, fx, var);
    assert_ne!(d, ExprId::ZERO, "d/dx f(x) must not be zero");
    assert_eq!(arena.op(d), Op::Fun);
    assert_eq!(
        arena.fun_custom_symbol(d).map(|s| arena.symbols.name(s)),
        Some("Derivative")
    );

    let product = mul(&arena, &[x, fx]);
    let dp = diff(&arena, product, var);
    let expected = add(&arena, &[fx, mul(&arena, &[x, d])]);
    assert_eq!(
        dp, expected,
        "product rule must produce f(x) + x*Derivative(f(x), x)"
    );
    assert_eq!(diff(&arena, fy, var), ExprId::ZERO);
}

// ----------------------------------------------------------------------
// P1-1: `replace_all` must rewrite inside Op::Ext nodes
// ----------------------------------------------------------------------

#[test]
fn replace_all_rewrites_extension_children() {
    let arena = Arena::new(4);
    let var = arena.symbol("x");
    let x = arena.intern_sym(B, var);
    let one = int(&arena, 1);
    let rel = arena.intern_ext(B, ExtNode::new(ExtKind::Relation, 0, 0, 0), &[x, one]);
    let out = replace_all(&arena, B, rel, &Pattern::lit(x), |a, r, _| a.int(r, 2), 1);
    assert_eq!(arena.op(out), Op::Ext);
    assert_eq!(
        arena.children_of(out),
        &[int(&arena, 2), one],
        "Relation(x, 1) with x -> 2 must become Relation(2, 1)"
    );
}

// ----------------------------------------------------------------------
// P0-12 / P1-11: solve must validate roots and handle removable
// denominators and Abs
// ----------------------------------------------------------------------

#[test]
fn solve_rejects_extraneous_roots_and_finds_removable_ones() {
    let arena = Arena::new(4);
    let var = arena.symbol("x");
    let x = arena.intern_sym(B, var);

    // sqrt(x) + 1 = 0 has no real root (squaring introduces x = 1).
    let sqrt1 = add(&arena, &[fun(&arena, FunKind::Sqrt, x), int(&arena, 1)]);
    assert!(solve_expr(&arena, sqrt1, var).is_empty());

    // Equations with no finite solution: 1/(x-1) = 0 and 1/x = 0.
    let one_over_xm1 = div(&arena, int(&arena, 1), arena.sub(B, x, int(&arena, 1)));
    assert!(solve_expr(&arena, one_over_xm1, var).is_empty());
    assert!(solve_expr(&arena, div(&arena, int(&arena, 1), x), var).is_empty());

    // Removable denominators: (x^2-1)/(x-1) = x+1, root -1 (not +1).
    let x2m1 = arena.sub(B, powi(&arena, x, 2), int(&arena, 1));
    let expr = div(&arena, x2m1, arena.sub(B, x, int(&arena, 1)));
    assert_eq!(
        solve_expr(&arena, expr, var),
        vec![int(&arena, -1)],
        "(x^2-1)/(x-1)"
    );

    let x2m4 = arena.sub(B, powi(&arena, x, 2), int(&arena, 4));
    let expr = div(&arena, x2m4, arena.sub(B, x, int(&arena, 2)));
    assert_eq!(
        solve_expr(&arena, expr, var),
        vec![int(&arena, -2)],
        "(x^2-4)/(x-2)"
    );

    // |x| - 1 = 0 -> {-1, 1}; |x| + 1 = 0 -> {}.
    let abs_x = fun(&arena, FunKind::Abs, x);
    let roots = solve_expr(&arena, arena.sub(B, abs_x, int(&arena, 1)), var);
    assert_eq!(roots.len(), 2, "|x| = 1 must have two roots: {roots:?}");
    assert!(
        roots.contains(&int(&arena, -1)) && roots.contains(&int(&arena, 1)),
        "|x| = 1 -> {{-1, 1}}, got {roots:?}"
    );
    assert!(
        solve_expr(&arena, add(&arena, &[abs_x, int(&arena, 1)]), var).is_empty(),
        "|x| = -1 has no real root"
    );
}

/// P1-11: a trigonometric equation reports its principal-period roots
/// (`sin(x) = 0 -> {0, pi}`, `sin(2x) = 0 -> {0, pi/2}`), matching SymPy.
#[test]
fn solve_reports_principal_period_for_sine() {
    let arena = Arena::new(8);
    let var = arena.symbol("x");
    let x = arena.intern_sym(B, var);
    let pi = arena.const_in_region(B, ConstId::Pi);

    let roots = solve_expr(&arena, fun(&arena, FunKind::Sin, x), var);
    assert_eq!(roots.len(), 2, "sin(x) = 0 -> {{0, pi}}, got {roots:?}");
    assert!(roots.contains(&ExprId::ZERO));
    assert!(roots.contains(&pi));

    let two_x = arena.mul(B, &[int(&arena, 2), x]);
    let roots = solve_expr(&arena, fun(&arena, FunKind::Sin, two_x), var);
    let half_pi = rat(&arena, 1, 2);
    let pi_half_coeff = arena.mul(B, &[half_pi, pi]);
    let pi_half_pow = arena.mul(B, &[pi, arena.pow(B, int(&arena, 2), int(&arena, -1))]);
    assert_eq!(roots.len(), 2, "sin(2x) = 0 -> {{0, pi/2}}, got {roots:?}");
    assert!(roots.contains(&ExprId::ZERO));
    assert!(
        roots.contains(&pi_half_coeff) || roots.contains(&pi_half_pow),
        "sin(2x) = 0 -> {{0, pi/2}}, got {roots:?}"
    );
}
