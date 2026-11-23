//! Phase 5A acceptance: constants in the rule engine, assumption-aware
//! `refine`, and the univariate inequality solver.

use zym_core::{
    Arena, Assumptions, ExprId, ExtKind, ExtNode, FunKind, Op, Predicate, RegionKind, RelOp,
    ScratchScope, SetOp, SpecialId, Tri,
};
use zym_rules::{diff, expand, refine, simplify_ground, solve_inequality};

fn b() -> RegionKind {
    RegionKind::Base
}

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(b(), arena.symbol(name))
}

fn gt(arena: &Arena, lhs: ExprId, rhs: ExprId) -> ExprId {
    arena.relation(b(), RelOp::Gt, lhs, rhs)
}

fn lt(arena: &Arena, lhs: ExprId, rhs: ExprId) -> ExprId {
    arena.relation(b(), RelOp::Lt, lhs, rhs)
}

fn le(arena: &Arena, lhs: ExprId, rhs: ExprId) -> ExprId {
    arena.relation(b(), RelOp::Le, lhs, rhs)
}

fn ge(arena: &Arena, lhs: ExprId, rhs: ExprId) -> ExprId {
    arena.relation(b(), RelOp::Ge, lhs, rhs)
}

// ----------------------------------------------------------------------
// Constants, complex arithmetic and JIT lowering
// ----------------------------------------------------------------------

#[test]
fn imaginary_unit_and_complex_expansion() {
    let arena = Arena::new(4);
    let i = arena.imag_i();
    assert_eq!(arena.pow(b(), i, arena.int(b(), 2)), arena.int(b(), -1));
    assert_eq!(arena.pow(b(), i, arena.int(b(), 3)), arena.neg(b(), i));

    // (1 + I)^2 = 2I through the exact expansion path.
    let one_plus_i = arena.add(b(), &[arena.int(b(), 1), i]);
    let squared = arena.pow(b(), one_plus_i, arena.int(b(), 2));
    let expanded = expand(&arena, squared);
    assert_eq!(expanded, arena.mul(b(), &[arena.int(b(), 2), i]));
    assert_eq!(
        expanded,
        arena.complex_from_parts(b(), arena.int(b(), 0), arena.int(b(), 2))
    );

    // (1 + I)^3 = -2 + 2I
    let cubed = expand(&arena, arena.pow(b(), one_plus_i, arena.int(b(), 3)));
    let expected = arena.add(
        b(),
        &[arena.int(b(), -2), arena.mul(b(), &[arena.int(b(), 2), i])],
    );
    assert_eq!(cubed, expected);

    // (1 + 2I)(3 + 4I) = -5 + 10I
    let a = arena.complex(
        b(),
        zym_core::Coeff8::from_small_int_const(1),
        zym_core::Coeff8::from_small_int_const(2),
    );
    let c = arena.complex(
        b(),
        zym_core::Coeff8::from_small_int_const(3),
        zym_core::Coeff8::from_small_int_const(4),
    );
    let prod = expand(&arena, arena.mul(b(), &[a, c]));
    let expected = arena.complex(
        b(),
        zym_core::Coeff8::from_small_int_const(-5),
        zym_core::Coeff8::from_small_int_const(10),
    );
    assert_eq!(prod, expected);
}

#[test]
fn diff_handles_explicit_complex_and_special_extensions() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let var = arena.symbol("x");

    // An explicit ExtKind::Complex leaf differentiates both parts.
    let cx = arena.intern_ext(
        b(),
        ExtNode::new(ExtKind::Complex, 0, 0, 0),
        &[x, arena.int(b(), 3)],
    );
    assert_eq!(diff(&arena, cx, var), ExprId::ONE);

    // Special functions stay inert (no panic, no invented value).
    let gamma = arena.intern_ext(
        b(),
        ExtNode::new(ExtKind::Special, SpecialId::Gamma as u16, 0, 0),
        &[x],
    );
    let d = diff(&arena, gamma, var);
    assert_eq!(arena.op(d), Op::Fun);
    let fname = arena
        .fun_custom_symbol(d)
        .map(|s| arena.symbols.name(s).to_string());
    assert_eq!(fname.as_deref(), Some("Derivative"));

    // A constant relation never panics and differentiates to zero.
    let constant_rel = lt(&arena, arena.int(b(), 1), arena.int(b(), 2));
    assert_eq!(diff(&arena, constant_rel, var), ExprId::ZERO);
}

#[test]
fn special_angles_accept_const_id_pi_and_legacy_symbol() {
    let arena = Arena::new(8);
    let pi = arena.pi();
    let half_pi_six = arena.mul(b(), &[arena.rat(b(), 1, 6), pi]);
    let sin_pi6 = arena.intern_fun(b(), FunKind::Sin, &[half_pi_six]);
    assert_eq!(simplify_ground(&arena, sin_pi6), arena.rat(b(), 1, 2));
    assert_eq!(
        zym_rules::fu(&arena, sin_pi6),
        arena.rat(b(), 1, 2),
        "Fu TR4 must see ConstId::Pi"
    );

    let third_pi = arena.mul(b(), &[arena.rat(b(), 1, 3), pi]);
    let cos_pi3 = arena.intern_fun(b(), FunKind::Cos, &[third_pi]);
    assert_eq!(simplify_ground(&arena, cos_pi3), arena.rat(b(), 1, 2));
    assert_eq!(zym_rules::trigsimp(&arena, cos_pi3), arena.rat(b(), 1, 2));

    let quarter_pi = arena.mul(b(), &[arena.rat(b(), 1, 4), pi]);
    let tan_pi4 = arena.intern_fun(b(), FunKind::Tan, &[quarter_pi]);
    assert_eq!(simplify_ground(&arena, tan_pi4), arena.int(b(), 1));

    // Euler's identity exp(I*pi) = -1.
    let i_pi = arena.mul(b(), &[arena.imag_i(), pi]);
    let exp_i_pi = arena.intern_fun(b(), FunKind::Exp, &[i_pi]);
    assert_eq!(simplify_ground(&arena, exp_i_pi), arena.int(b(), -1));
    assert_eq!(
        zym_rules::fu(&arena, exp_i_pi),
        arena.int(b(), -1),
        "Euler's identity must survive the Fu pipeline"
    );

    // The legacy symbol-name path still works.
    let sym_pi = sym(&arena, "pi");
    let legacy_arg = arena.mul(b(), &[arena.rat(b(), 1, 6), sym_pi]);
    let legacy_sin = arena.intern_fun(b(), FunKind::Sin, &[legacy_arg]);
    assert_eq!(simplify_ground(&arena, legacy_sin), arena.rat(b(), 1, 2));
}

#[test]
fn constants_differentiate_to_zero_and_evaluate_exactly() {
    let arena = Arena::new(4);
    let x = arena.symbol("x");
    for c in [
        arena.pi(),
        arena.euler_e(),
        arena.imag_i(),
        arena.infinity(),
        arena.neg_infinity(),
        arena.nan(),
        arena.euler_gamma(),
        arena.catalan(),
        arena.golden_ratio(),
    ] {
        assert_eq!(diff(&arena, c, x), ExprId::ZERO);
    }
    assert_eq!(diff(&arena, arena.float(b(), 2.5), x), ExprId::ZERO);

    let pi = zym_jit::eval_f64(&arena, arena.pi()).expect("pi evaluates");
    assert_eq!(pi, std::f64::consts::PI);
    let e = zym_jit::eval_f64(&arena, arena.euler_e()).expect("e evaluates");
    assert_eq!(e, std::f64::consts::E);
    let f = zym_jit::eval_f64(&arena, arena.float(b(), 0.125)).expect("float evaluates");
    assert_eq!(f, 0.125);

    // Non-evaluable extension nodes are rejected, never silently numbered.
    let rel = lt(&arena, arena.int(b(), 1), arena.int(b(), 2));
    assert!(matches!(
        zym_jit::eval_f64(&arena, rel),
        Err(zym_jit::JitError::UnsupportedOp { .. })
    ));

    // The complex evaluator loads I as [0, 1].
    let prog = zym_jit::compile(
        &arena,
        &[],
        &[arena.imag_i()],
        zym_jit::CompileOptions::default(),
    )
    .expect("I compiles");
    let mut out = [[0.0f64, 0.0f64]];
    let mut scratch = vec![[0.0f64, 0.0]; prog.scratch_len()];
    zym_jit::eval_complex(&prog, &[], &mut out, &mut scratch).expect("complex eval");
    assert_eq!(out[0], [0.0, 1.0]);

    // ... while the scalar evaluator refuses rather than returning a number.
    let mut real_out = [0.0f64];
    let mut real_scratch = vec![0.0f64; prog.scratch_len()];
    assert!(zym_jit::eval_scalar(&prog, &[], &mut real_out, &mut real_scratch).is_err());
}

// ----------------------------------------------------------------------
// refine
// ----------------------------------------------------------------------

#[test]
fn refine_sqrt_square_respects_assumptions() {
    let arena = Arena::new(8);
    let signed = |name: &str, a: Assumptions| {
        let s = arena.symbol_with_assumptions(name, a);
        arena.intern_sym(b(), s)
    };
    let pos = signed("p", Assumptions::POSITIVE);
    let neg = signed("n", Assumptions::NEGATIVE);
    let real = signed("r", Assumptions::REAL);
    let plain = sym(&arena, "w");

    let sqrt_sq = |x: ExprId| {
        let sq = arena.pow(b(), x, arena.int(b(), 2));
        arena.intern_fun(b(), FunKind::Sqrt, &[sq])
    };
    assert_eq!(refine(&arena, sqrt_sq(pos)), pos);
    assert_eq!(refine(&arena, sqrt_sq(neg)), arena.neg(b(), neg));
    assert_eq!(
        refine(&arena, sqrt_sq(real)),
        arena.intern_fun(b(), FunKind::Abs, &[real])
    );
    assert_eq!(refine(&arena, sqrt_sq(plain)), sqrt_sq(plain));
}

#[test]
fn refine_abs_log_exp_and_pow() {
    let arena = Arena::new(8);
    let pos = arena.intern_sym(
        b(),
        arena.symbol_with_assumptions("p", Assumptions::POSITIVE),
    );
    let neg = arena.intern_sym(
        b(),
        arena.symbol_with_assumptions("n", Assumptions::NEGATIVE),
    );
    let real = arena.intern_sym(b(), arena.symbol_with_assumptions("r", Assumptions::REAL));
    let nonzero = arena.intern_sym(
        b(),
        arena.symbol_with_assumptions("z", Assumptions::NONZERO),
    );
    let plain = sym(&arena, "w");

    let abs_pos = arena.intern_fun(b(), FunKind::Abs, &[pos]);
    let abs_neg = arena.intern_fun(b(), FunKind::Abs, &[neg]);
    let abs_plain = arena.intern_fun(b(), FunKind::Abs, &[plain]);
    assert_eq!(refine(&arena, abs_pos), pos);
    assert_eq!(refine(&arena, abs_neg), arena.neg(b(), neg));
    assert_eq!(refine(&arena, abs_plain), abs_plain);

    let log_exp = arena.intern_fun(
        b(),
        FunKind::Log,
        &[arena.intern_fun(b(), FunKind::Exp, &[real])],
    );
    assert_eq!(refine(&arena, log_exp), real);
    let exp_log = arena.intern_fun(
        b(),
        FunKind::Exp,
        &[arena.intern_fun(b(), FunKind::Log, &[nonzero])],
    );
    assert_eq!(refine(&arena, exp_log), nonzero);

    // (x^a)^b -> x^(a*b) for positive x with real exponents.
    let a = arena.intern_sym(b(), arena.symbol_with_assumptions("a", Assumptions::REAL));
    let bb = arena.intern_sym(b(), arena.symbol_with_assumptions("b", Assumptions::REAL));
    let nested = arena.pow(b(), arena.pow(b(), pos, a), bb);
    let expected = arena.pow(b(), pos, arena.mul(b(), &[a, bb]));
    assert_eq!(refine(&arena, nested), expected);

    // x/x is already canonical, and refine keeps it at 1.
    let over_self = arena.mul(b(), &[nonzero, arena.pow(b(), nonzero, arena.int(b(), -1))]);
    assert_eq!(over_self, ExprId::ONE);
    assert_eq!(refine(&arena, over_self), ExprId::ONE);
}

#[test]
fn refine_reclaims_scratch_ext_nodes() {
    let arena = Arena::new(8);
    let x = arena.intern_sym(b(), arena.symbol("x"));
    let plain = arena.intern_fun(b(), FunKind::Abs, &[x]);
    {
        let _outer = ScratchScope::enter(&arena);
        for i in 0..1000i64 {
            let s = RegionKind::Scratch;
            let sq = arena.pow(s, x, arena.int(s, 2));
            let root = arena.intern_fun(s, FunKind::Sqrt, &[sq]);
            let _ = refine(&arena, root);
            let c = arena.complex(
                s,
                arena.coeff_of(arena.int(s, i)).unwrap(),
                arena.coeff_of(arena.int(s, i + 1)).unwrap(),
            );
            let rel = lt(&arena, c, arena.const_in(s, zym_core::ConstId::Pi));
            assert_eq!(arena.ask(rel, Predicate::Real), Tri::False);
            let _ = refine(&arena, plain);
        }
        assert!(arena.scratch_ext_count() > 0);
    }
    assert_eq!(arena.scratch_ext_count(), 0);
    assert_eq!(arena.scratch_node_count(), 0);
}

// ----------------------------------------------------------------------
// Inequality solver
// ----------------------------------------------------------------------

fn expect_set(arena: &Arena, set: ExprId, op: SetOp, children: &[ExprId]) -> Vec<ExprId> {
    let ext = arena.ext_of(set).expect("set node");
    assert_eq!(ext.kind, ExtKind::Set);
    assert_eq!(ext.sub, op as u16, "unexpected set operation");
    let ch = arena.children_of(set);
    if !children.is_empty() {
        assert_eq!(ch, children);
    }
    ch.to_vec()
}

#[test]
fn solves_quadratic_inequalities() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let two = arena.int(b(), 2);

    let x2 = arena.pow(b(), x, two);
    let four = arena.int(b(), 4);
    let out = solve_inequality(&arena, lt(&arena, x2, four), arena.symbol("x"));
    expect_set(
        &arena,
        out,
        SetOp::Interval,
        &[arena.int(b(), -2), arena.int(b(), 2)],
    );
    let ext = arena.ext_of(out).unwrap();
    assert_eq!(
        ext.aux_lo,
        SetOp::INTERVAL_LEFT_OPEN | SetOp::INTERVAL_RIGHT_OPEN
    );

    let out = solve_inequality(&arena, ge(&arena, x2, four), arena.symbol("x"));
    let ext = arena.ext_of(out).expect("union set");
    assert_eq!(ext.kind, ExtKind::Set);
    assert_eq!(ext.sub, SetOp::Union as u16);
    let expected = arena.set_union(
        b(),
        &[
            arena.interval(b(), arena.neg_infinity(), arena.int(b(), -2), true, false),
            arena.interval(b(), arena.int(b(), 2), arena.infinity(), false, true),
        ],
    );
    assert_eq!(out, expected);
}

#[test]
fn solves_abs_inequalities() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let abs_x = arena.intern_fun(b(), FunKind::Abs, &[x]);
    let out = solve_inequality(
        &arena,
        gt(&arena, abs_x, arena.int(b(), 1)),
        arena.symbol("x"),
    );
    assert_eq!(arena.ext_of(out).unwrap().sub, SetOp::Union as u16);
    let expected = arena.set_union(
        b(),
        &[
            arena.interval(b(), arena.neg_infinity(), arena.int(b(), -1), true, true),
            arena.interval(b(), arena.int(b(), 1), arena.infinity(), true, true),
        ],
    );
    assert_eq!(out, expected);

    let out = solve_inequality(
        &arena,
        le(&arena, abs_x, arena.int(b(), 2)),
        arena.symbol("x"),
    );
    expect_set(
        &arena,
        out,
        SetOp::Interval,
        &[arena.int(b(), -2), arena.int(b(), 2)],
    );
    let ext = arena.ext_of(out).unwrap();
    assert_eq!(ext.aux_lo, 0, "abs(x) <= c is a closed interval");
}

#[test]
fn solves_factored_cubic_and_linear() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let one = arena.int(b(), 1);
    let f1 = arena.add(b(), &[x, arena.int(b(), -1)]);
    let f2 = arena.add(b(), &[x, arena.int(b(), -2)]);
    let f3 = arena.add(b(), &[x, arena.int(b(), -3)]);
    let product = arena.mul(b(), &[f1, f2, f3]);
    let out = solve_inequality(
        &arena,
        lt(&arena, product, arena.int(b(), 0)),
        arena.symbol("x"),
    );
    assert_eq!(arena.ext_of(out).unwrap().sub, SetOp::Union as u16);
    let expected = arena.set_union(
        b(),
        &[
            arena.interval(b(), arena.neg_infinity(), one, true, true),
            arena.interval(b(), arena.int(b(), 2), arena.int(b(), 3), true, true),
        ],
    );
    assert_eq!(out, expected, "solution is (-inf, 1) u (2, 3)");

    // 2x - 1 < 0  ->  (-inf, 1/2)
    let linear = arena.add(
        b(),
        &[arena.mul(b(), &[arena.int(b(), 2), x]), arena.int(b(), -1)],
    );
    let out = solve_inequality(
        &arena,
        lt(&arena, linear, arena.int(b(), 0)),
        arena.symbol("x"),
    );
    expect_set(
        &arena,
        out,
        SetOp::Interval,
        &[arena.neg_infinity(), arena.rat(b(), 1, 2)],
    );
}
