//! SymPy-parity simplification utilities (`simp_extra`).

use zym_core::{Arena, Assumptions, ConstId, ExprId, FunKind, RegionKind};
use zym_rules::{expand_log, logcombine, nsimplify, powdenest, powsimp, radsimp, sqrtdenest};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn positive_sym(arena: &Arena, name: &str) -> ExprId {
    let s = arena.symbol_with_assumptions(name, Assumptions::POSITIVE);
    arena.intern_sym(B, s)
}

fn real_sym(arena: &Arena, name: &str) -> ExprId {
    let s = arena.symbol_with_assumptions(name, Assumptions::REAL);
    arena.intern_sym(B, s)
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn pow(arena: &Arena, base: ExprId, exp: ExprId) -> ExprId {
    arena.pow(B, base, exp)
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(B, args)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(B, args)
}

fn sqrt_fun(arena: &Arena, x: ExprId) -> ExprId {
    arena.intern_fun(B, FunKind::Sqrt, &[x])
}

fn log_fun(arena: &Arena, x: ExprId) -> ExprId {
    arena.intern_fun(B, FunKind::Log, &[x])
}

fn frac(arena: &Arena, num: ExprId, den: ExprId) -> ExprId {
    let inv = pow(arena, den, int(arena, -1));
    mul(arena, &[num, inv])
}

fn none() -> Assumptions {
    Assumptions::NONE
}

#[test]
fn powsimp_combines_matching_bases() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let expr = mul(&arena, &[pow(&arena, x, a), pow(&arena, x, b)]);
    // Matching bases combine unconditionally (SymPy `powsimp`).
    assert_eq!(
        powsimp(&arena, expr, none(), false),
        pow(&arena, x, add(&arena, &[a, b]))
    );
    assert_eq!(
        powsimp(&arena, expr, none(), true),
        pow(&arena, x, add(&arena, &[a, b]))
    );
}

#[test]
fn powsimp_positive_assumption_unlocks_matching_bases() {
    let arena = Arena::new(4);
    let x = positive_sym(&arena, "x");
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let expr = mul(&arena, &[pow(&arena, x, a), pow(&arena, x, b)]);
    assert_eq!(
        powsimp(&arena, expr, none(), false),
        pow(&arena, x, add(&arena, &[a, b]))
    );
}

#[test]
fn powsimp_combines_matching_integer_exponents() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let two = int(&arena, 2);
    let expr = mul(&arena, &[pow(&arena, a, two), pow(&arena, b, two)]);
    assert_eq!(
        powsimp(&arena, expr, none(), false),
        pow(&arena, mul(&arena, &[a, b]), two)
    );
}

#[test]
fn powsimp_combines_matching_half_exponents_under_positivity() {
    let arena = Arena::new(4);
    let a = positive_sym(&arena, "a");
    let b = positive_sym(&arena, "b");
    let half = arena.rat(B, 1, 2);
    let expr = mul(&arena, &[pow(&arena, a, half), pow(&arena, b, half)]);
    assert_eq!(
        powsimp(&arena, expr, none(), false),
        pow(&arena, mul(&arena, &[a, b]), half)
    );
}

#[test]
fn powdenest_guards_and_force() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let expr = pow(&arena, pow(&arena, x, a), b);
    assert_eq!(powdenest(&arena, expr, none(), false), expr);
    assert_eq!(
        powdenest(&arena, expr, none(), true),
        pow(&arena, x, mul(&arena, &[a, b]))
    );
}

#[test]
fn powdenest_sqrt_of_square_respects_sign() {
    let arena = Arena::new(4);
    let p = positive_sym(&arena, "p");
    let r = real_sym(&arena, "r");
    let unknown = sym(&arena, "u");
    let two = int(&arena, 2);

    let positive_expr = sqrt_fun(&arena, pow(&arena, p, two));
    assert_eq!(powdenest(&arena, positive_expr, none(), false), p);

    let real_expr = sqrt_fun(&arena, pow(&arena, r, two));
    assert_eq!(
        powdenest(&arena, real_expr, none(), false),
        arena.intern_fun(B, FunKind::Abs, &[r])
    );

    let unknown_expr = sqrt_fun(&arena, pow(&arena, unknown, two));
    assert_eq!(powdenest(&arena, unknown_expr, none(), false), unknown_expr);
}

#[test]
fn logcombine_merges_positive_logarithms() {
    let arena = Arena::new(4);
    let x = positive_sym(&arena, "x");
    let y = positive_sym(&arena, "y");
    let expr = add(&arena, &[log_fun(&arena, x), log_fun(&arena, y)]);
    assert_eq!(
        logcombine(&arena, expr, none(), false),
        log_fun(&arena, mul(&arena, &[x, y]))
    );

    let x2 = sym(&arena, "u");
    let y2 = sym(&arena, "v");
    let unknown = add(&arena, &[log_fun(&arena, x2), log_fun(&arena, y2)]);
    assert_eq!(logcombine(&arena, unknown, none(), false), unknown);
    assert_eq!(
        logcombine(&arena, unknown, none(), true),
        log_fun(&arena, mul(&arena, &[x2, y2]))
    );
}

#[test]
fn logcombine_merges_coefficients_into_powers() {
    let arena = Arena::new(4);
    let x = positive_sym(&arena, "x");
    let y = positive_sym(&arena, "y");
    let expr = add(
        &arena,
        &[
            mul(&arena, &[int(&arena, 2), log_fun(&arena, x)]),
            mul(&arena, &[int(&arena, 3), log_fun(&arena, y)]),
        ],
    );
    let expected = log_fun(
        &arena,
        mul(
            &arena,
            &[
                pow(&arena, x, int(&arena, 2)),
                pow(&arena, y, int(&arena, 3)),
            ],
        ),
    );
    assert_eq!(logcombine(&arena, expr, none(), false), expected);
}

#[test]
fn expand_log_splits_products_and_powers() {
    let arena = Arena::new(4);
    let x = positive_sym(&arena, "x");
    let y = positive_sym(&arena, "y");

    let product = log_fun(&arena, mul(&arena, &[x, y]));
    assert_eq!(
        expand_log(&arena, product, none(), false),
        add(&arena, &[log_fun(&arena, x), log_fun(&arena, y)])
    );

    let power = log_fun(&arena, pow(&arena, x, int(&arena, 3)));
    assert_eq!(
        expand_log(&arena, power, none(), false),
        mul(&arena, &[int(&arena, 3), log_fun(&arena, x)])
    );
}

#[test]
fn expand_log_inverts_exp() {
    let arena = Arena::new(4);
    let x = real_sym(&arena, "x");
    let expr = log_fun(&arena, arena.intern_fun(B, FunKind::Exp, &[x]));
    assert_eq!(expand_log(&arena, expr, none(), false), x);
}

#[test]
fn radsimp_single_and_two_term_denominators() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let c = sym(&arena, "c");
    let sqrt_a = sqrt_fun(&arena, a);
    let sqrt_b = sqrt_fun(&arena, b);
    let sqrt_c = sqrt_fun(&arena, c);

    // 1/sqrt(a) -> sqrt(a)/a
    let one_sqrt = frac(&arena, int(&arena, 1), sqrt_a);
    assert_eq!(radsimp(&arena, one_sqrt), frac(&arena, sqrt_a, a));

    // 1/(a + b sqrt(c)) -> (a - b sqrt(c)) / (a^2 - b^2 c)
    let bc = mul(&arena, &[b, sqrt_c]);
    let den = add(&arena, &[a, bc]);
    let orig = frac(&arena, int(&arena, 1), den);
    let rational = radsimp(&arena, orig);
    let num = add(&arena, &[a, arena.neg(B, bc)]);
    let den2 = add(
        &arena,
        &[
            pow(&arena, a, int(&arena, 2)),
            arena.neg(B, mul(&arena, &[pow(&arena, b, int(&arena, 2)), c])),
        ],
    );
    assert!(
        fraction_or_negated(&arena, rational, num, den2),
        "1/(a + b sqrt(c)) rationalization"
    );

    // 1/(sqrt(a) + sqrt(b)) -> (sqrt(a) - sqrt(b)) / (a - b)
    let den = add(&arena, &[sqrt_a, sqrt_b]);
    let orig = frac(&arena, int(&arena, 1), den);
    let rational = radsimp(&arena, orig);
    let num = add(&arena, &[sqrt_a, arena.neg(B, sqrt_b)]);
    let den2 = arena.sub(B, a, b);
    if !fraction_or_negated(&arena, rational, num, den2) {
        eprintln!("got      = {}", dump(&arena, rational));
        eprintln!("expected = {}", dump(&arena, frac(&arena, num, den2)));
    }
    assert!(
        fraction_or_negated(&arena, rational, num, den2),
        "1/(sqrt(a) + sqrt(b)) rationalization"
    );
}

fn dump(arena: &Arena, id: ExprId) -> String {
    match arena.op(id) {
        zym_core::Op::Int | zym_core::Op::Rat => arena.coeff_to_string(arena.coeff_of(id).unwrap()),
        zym_core::Op::Zero => "0".into(),
        zym_core::Op::Sym => arena
            .symbols
            .name(zym_core::SymbolId(arena.node(id).payload))
            .to_string(),
        zym_core::Op::Add => {
            let parts: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| dump(arena, c))
                .collect();
            format!("({})", parts.join(" + "))
        }
        zym_core::Op::Mul => {
            let parts: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| dump(arena, c))
                .collect();
            format!("[{}]", parts.join(" * "))
        }
        zym_core::Op::Pow => {
            let ch = arena.children_of(id);
            format!("{}^{}", dump(arena, ch[0]), dump(arena, ch[1]))
        }
        zym_core::Op::Fun => {
            let name = arena.fun_kind(id).map(|f| f.name()).unwrap_or("fun");
            let ch = arena.children_of(id);
            format!("{}({})", name, dump(arena, ch[0]))
        }
        zym_core::Op::Ext => {
            let e = arena.ext_of(id).unwrap();
            let parts: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| dump(arena, c))
                .collect();
            format!("{}({})", e.kind.name(), parts.join(", "))
        }
    }
}

/// The conjugation order is canonical (hash) order, so the same rational form
/// can come back with both numerator and denominator negated.
fn fraction_or_negated(arena: &Arena, got: ExprId, num: ExprId, den: ExprId) -> bool {
    got == frac(arena, num, den)
        || got == frac(arena, negate_sum(arena, num), negate_sum(arena, den))
}

fn negate_sum(arena: &Arena, id: ExprId) -> ExprId {
    if arena.op(id) != zym_core::Op::Add {
        return arena.neg(B, id);
    }
    let terms: Vec<ExprId> = arena
        .children_of(id)
        .iter()
        .map(|&c| arena.neg(B, c))
        .collect();
    arena.add(B, &terms)
}

#[test]
fn radsimp_three_term_denominator_removes_radicals() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let c = sym(&arena, "c");
    let den = add(
        &arena,
        &[
            sqrt_fun(&arena, a),
            sqrt_fun(&arena, b),
            sqrt_fun(&arena, c),
        ],
    );
    let orig = frac(&arena, int(&arena, 1), den);
    let rational = radsimp(&arena, orig);
    assert_ne!(rational, orig);
    // Numerical equivalence at positive sample points.
    let syms = [a, b, c];
    for (va, vb, vc) in [(2.0, 3.0, 5.0), (0.5, 1.5, 2.5), (7.0, 11.0, 13.0)] {
        let values = [va, vb, vc];
        let lhs = eval_with(&arena, rational, &syms, &values);
        let rhs = eval_with(&arena, orig, &syms, &values);
        assert!(
            (lhs - rhs).abs() <= 1e-9 * rhs.abs().max(1.0),
            "radsimp numeric mismatch: {lhs} vs {rhs}"
        );
    }
}

fn eval_with(arena: &Arena, expr: ExprId, syms: &[ExprId], values: &[f64]) -> f64 {
    let program =
        zym_jit::compile(arena, syms, &[expr], zym_jit::CompileConfig::default()).unwrap();
    let mut out = [0.0f64];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    program.eval_scalar(values, &mut out, &mut scratch).unwrap();
    out[0]
}

#[test]
fn sqrtdenest_matches_sympy_examples() {
    let arena = Arena::new(4);
    let two = int(&arena, 2);
    let sqrt2 = sqrt_fun(&arena, two);
    let sqrt6 = sqrt_fun(&arena, int(&arena, 6));

    // sqrt(3 + 2 sqrt(2)) -> 1 + sqrt(2)
    let inner = add(&arena, &[int(&arena, 3), mul(&arena, &[two, sqrt2])]);
    let expr = sqrt_fun(&arena, inner);
    assert_eq!(
        sqrtdenest(&arena, expr),
        add(&arena, &[int(&arena, 1), sqrt2])
    );

    // sqrt(5 - 2 sqrt(6)) -> sqrt(3) - sqrt(2)
    let neg_two = int(&arena, -2);
    let inner = add(&arena, &[int(&arena, 5), mul(&arena, &[neg_two, sqrt6])]);
    let expr = sqrt_fun(&arena, inner);
    assert_eq!(
        sqrtdenest(&arena, expr),
        arena.sub(B, sqrt_fun(&arena, int(&arena, 3)), sqrt2)
    );
}

#[test]
fn nsimplify_recognizes_rationals_and_constants() {
    let arena = Arena::new(4);
    let third = arena.float(B, 0.333_333_333_333);
    assert_eq!(nsimplify(&arena, third, 1e-10), arena.rat(B, 1, 3));

    let pi = arena.float(B, std::f64::consts::PI);
    assert_eq!(
        nsimplify(&arena, pi, 1e-10),
        arena.const_in_region(B, ConstId::Pi)
    );

    let sqrt2_float = arena.float(B, std::f64::consts::SQRT_2);
    assert_eq!(
        nsimplify(&arena, sqrt2_float, 1e-10),
        sqrt_fun(&arena, int(&arena, 2))
    );

    let sqrt3_float = arena.float(B, 3.0f64.sqrt());
    assert_eq!(
        nsimplify(&arena, sqrt3_float, 1e-10),
        sqrt_fun(&arena, int(&arena, 3))
    );

    // Inside a product.
    let two = int(&arena, 2);
    let expr = mul(&arena, &[two, sqrt2_float]);
    assert_eq!(
        nsimplify(&arena, expr, 1e-10),
        mul(&arena, &[two, sqrt_fun(&arena, int(&arena, 2))])
    );
}

#[test]
fn simp_extra_entry_points_do_not_leak() {
    let arena = Arena::new(4);
    let x = positive_sym(&arena, "x");
    let y = positive_sym(&arena, "y");
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let half = arena.rat(B, 1, 2);
    let big_baseline = arena.base_big.len();
    let powsimp_expr = mul(&arena, &[pow(&arena, x, a), pow(&arena, x, b)]);
    let log_expr = add(&arena, &[log_fun(&arena, x), log_fun(&arena, y)]);
    let exp_log_expr = log_fun(&arena, mul(&arena, &[x, y]));
    let rad_expr = frac(&arena, int(&arena, 1), sqrt_fun(&arena, a));
    let sqrt_expr = sqrt_fun(
        &arena,
        add(
            &arena,
            &[
                int(&arena, 3),
                mul(&arena, &[int(&arena, 2), sqrt_fun(&arena, int(&arena, 2))]),
            ],
        ),
    );
    let float_expr = arena.float(B, 0.333_333_333_333);
    let denest_expr = pow(&arena, pow(&arena, x, half), a);

    for k in 0..500 {
        let _ = powsimp(&arena, powsimp_expr, none(), true);
        let _ = powdenest(&arena, denest_expr, none(), true);
        let _ = logcombine(&arena, log_expr, none(), false);
        let _ = expand_log(&arena, exp_log_expr, none(), false);
        let _ = radsimp(&arena, rad_expr);
        let _ = sqrtdenest(&arena, sqrt_expr);
        let _ = nsimplify(&arena, float_expr, 1e-10);
        assert_eq!(arena.scratch_node_count(), 0, "scratch leaked at {k}");
        assert_eq!(arena.base_big.len(), big_baseline, "base big leaked at {k}");
    }
}
