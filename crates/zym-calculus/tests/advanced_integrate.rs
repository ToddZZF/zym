//! Batch I1 acceptance suite: advanced symbolic integration.
//!
//! Every solvable integral must return a non-inert closed form. The result is
//! checked by differentiating it and comparing against the integrand both
//! symbolically (where the normal form closes) and numerically at five interior
//! points with a `1e-9` relative tolerance. Non-elementary integrals must stay
//! inert and answer within the latency budget.

use std::time::Instant;

use zym_calculus::{definite_integrate, integrate};
use zym_core::{Arena, ConstId, ExprId, ExtKind, FeatFlags, FunKind, RegionKind, SymbolId};

fn b() -> RegionKind {
    RegionKind::Base
}

struct Fx {
    arena: Arena,
    x: SymbolId,
    xe: ExprId,
}

impl Fx {
    fn new() -> Self {
        let arena = Arena::new(4);
        let x = arena.symbol("x");
        let xe = arena.intern_sym(b(), x);
        Self { arena, x, xe }
    }

    fn int(&self, v: i64) -> ExprId {
        self.arena.int(b(), v)
    }

    fn rat(&self, n: i64, d: i64) -> ExprId {
        self.arena.rat(b(), n, d)
    }

    fn add(&self, terms: &[ExprId]) -> ExprId {
        self.arena.add(b(), terms)
    }

    fn mul(&self, factors: &[ExprId]) -> ExprId {
        self.arena.mul(b(), factors)
    }

    fn fun(&self, f: FunKind, a: ExprId) -> ExprId {
        self.arena.fun(b(), f, &[a])
    }

    fn pow(&self, a: ExprId, e: ExprId) -> ExprId {
        self.arena.pow(b(), a, e)
    }

    fn div(&self, a: ExprId, d: ExprId) -> ExprId {
        self.mul(&[a, self.pow(d, self.int(-1))])
    }

    fn sub(&self, pair: &[ExprId]) -> ExprId {
        assert_eq!(pair.len(), 2);
        self.arena.sub(b(), pair[0], pair[1])
    }

    fn xpow(&self, n: i64) -> ExprId {
        self.pow(self.xe, self.int(n))
    }

    fn log(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Log, a)
    }

    fn exp(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Exp, a)
    }

    fn sqrt(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Sqrt, a)
    }

    fn sin(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Sin, a)
    }

    fn cos(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Cos, a)
    }

    fn cosh(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Cosh, a)
    }

    fn atan(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Atan, a)
    }

    fn asin(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Asin, a)
    }
}

fn ext_kind(arena: &Arena, e: ExprId) -> Option<ExtKind> {
    arena.ext_of(e).map(|x| x.kind)
}

fn is_inert(arena: &Arena, e: ExprId) -> bool {
    matches!(
        ext_kind(arena, e),
        Some(ExtKind::Integral | ExtKind::Limit | ExtKind::Sum | ExtKind::Order)
    )
}

fn zero_expr(arena: &Arena, e: ExprId) -> bool {
    if e == ExprId::ZERO {
        return true;
    }
    let mut e = zym_rules::expand(arena, e);
    e = zym_rules::simplify_fast(arena, e);
    e = zym_rules::together(arena, e);
    e = zym_rules::rat_normal(arena, e);
    if arena.meta(e).feat_mask & FeatFlags::HAS_ANY_TRIG != 0 {
        e = zym_rules::trigsimp(arena, e);
        e = zym_rules::fu(arena, e);
    }
    if arena.meta(e).feat_mask & FeatFlags::HAS_SQRT != 0 {
        e = zym_rules::radsimp(arena, e);
        e = zym_rules::powdenest(arena, e, zym_core::Assumptions::NONE, false);
    }
    e = zym_rules::cancel(arena, e);
    e = zym_rules::simplify_fast(arena, e);
    e == ExprId::ZERO
}

/// Numerical derivative parity at five interior points.
fn numeric_parity(fx: &Fx, f: ExprId, big_f: ExprId, points: &[f64]) {
    let d = zym_rules::diff(&fx.arena, big_f, fx.x);
    for &p in points.iter().take(5) {
        let lhs = eval_num(&fx.arena, d, fx.xe, p);
        let rhs = eval_num(&fx.arena, f, fx.xe, p);
        let scale = lhs.abs().max(rhs.abs()).max(1.0);
        assert!(
            (lhs - rhs).abs() <= 1e-9 * scale,
            "numeric derivative mismatch at x={p}: {lhs} vs {rhs}"
        );
    }
}

fn eval_num(arena: &Arena, expr: ExprId, xe: ExprId, point: f64) -> f64 {
    let program =
        zym_jit::ir::compile(arena, &[xe], &[expr], zym_jit::ir::CompileConfig::default())
            .expect("jit compile");
    let mut out = [0.0f64];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    zym_jit::interp::eval_scalar(&program, &[point], &mut out, &mut scratch).expect("jit eval");
    out[0]
}

fn check(fx: &Fx, label: &str, f: ExprId, points: &[f64], symbolic: bool) -> ExprId {
    let big_f = integrate(&fx.arena, f, fx.x);
    assert!(
        !is_inert(&fx.arena, big_f),
        "{label}: integration fell back to an inert node"
    );
    if symbolic {
        let d = zym_rules::diff(&fx.arena, big_f, fx.x);
        let diff = fx.arena.sub(b(), d, f);
        assert!(
            zero_expr(&fx.arena, diff),
            "{label}: symbolic derivative check failed"
        );
    }
    numeric_parity(fx, f, big_f, points);
    big_f
}

#[test]
fn advanced_user_target_and_nested() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let s = fx.sqrt(fx.sub(&[fx.exp(x), one]));
    let target = fx.mul(&[fx.exp(fx.mul(&[fx.int(2), x])), fx.atan(s)]);
    check(
        &fx,
        "exp(2x) atan(sqrt(e^x-1))",
        target,
        &[0.2, 0.5, 0.8, 1.2, 2.0],
        false,
    );

    let f2 = fx.mul(&[fx.exp(x), fx.atan(s)]);
    check(
        &fx,
        "exp(x) atan(sqrt(e^x-1))",
        f2,
        &[0.2, 0.5, 0.8, 1.2, 2.0],
        false,
    );

    let f3 = fx.div(
        fx.atan(fx.sqrt(x)),
        fx.mul(&[fx.sqrt(x), fx.add(&[one, x])]),
    );
    check(
        &fx,
        "atan(sqrt x)/(sqrt x (1+x))",
        f3,
        &[0.25, 0.5, 1.0, 2.0, 4.0],
        false,
    );

    let f4 = fx.mul(&[fx.exp(x), fx.log(fx.add(&[one, fx.exp(x)]))]);
    check(
        &fx,
        "exp(x) log(1+exp(x))",
        f4,
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        false,
    );
}

#[test]
fn advanced_radicals_and_chebyshev() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    check(
        &fx,
        "1/(1+sqrt x)",
        fx.div(one, fx.add(&[one, fx.sqrt(x)])),
        &[0.5, 1.0, 2.0, 3.0, 4.0],
        true,
    );
    check(
        &fx,
        "x/sqrt(x+1)",
        fx.div(x, fx.sqrt(fx.add(&[x, one]))),
        &[0.0, 0.5, 1.0, 2.0, 3.0],
        true,
    );
    check(
        &fx,
        "sqrt(x/(1-x))",
        fx.sqrt(fx.div(x, fx.sub(&[one, x]))),
        &[0.1, 0.3, 0.5, 0.7, 0.9],
        false,
    );
    check(
        &fx,
        "1/(x sqrt(x^2-1))",
        fx.div(one, fx.mul(&[x, fx.sqrt(fx.sub(&[fx.xpow(2), one]))])),
        &[1.2, 1.5, 2.0, 3.0, 4.0],
        true,
    );
    check(
        &fx,
        "sqrt(1-x^2)",
        fx.sqrt(fx.sub(&[one, fx.xpow(2)])),
        &[-0.8, -0.4, 0.0, 0.4, 0.8],
        true,
    );
    check(
        &fx,
        "sqrt(x^2+1)",
        fx.sqrt(fx.add(&[fx.xpow(2), one])),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "1/(x^2+1)^(3/2)",
        fx.pow(fx.add(&[fx.xpow(2), one]), fx.rat(-3, 2)),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        false,
    );
    check(
        &fx,
        "x^2/sqrt(1-x^2)",
        fx.div(fx.xpow(2), fx.sqrt(fx.sub(&[one, fx.xpow(2)]))),
        &[-0.8, -0.4, 0.0, 0.4, 0.8],
        true,
    );
    check(
        &fx,
        "1/sqrt(x^2+2x+5)",
        fx.div(
            one,
            fx.sqrt(fx.add(&[fx.xpow(2), fx.mul(&[fx.int(2), x]), fx.int(5)])),
        ),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "x^3 sqrt(1+x^2)",
        fx.mul(&[fx.xpow(3), fx.sqrt(fx.add(&[one, fx.xpow(2)]))]),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "1/(x^2 sqrt(1+x^2))",
        fx.div(
            one,
            fx.mul(&[fx.xpow(2), fx.sqrt(fx.add(&[one, fx.xpow(2)]))]),
        ),
        &[0.5, 1.0, 2.0, 3.0, 4.0],
        false,
    );
}

#[test]
fn advanced_trig_and_hyperbolic_rationals() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    check(
        &fx,
        "1/(1+sin x)",
        fx.div(one, fx.add(&[one, fx.sin(x)])),
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        false,
    );
    check(
        &fx,
        "1/(2+cos x)",
        fx.div(one, fx.add(&[fx.int(2), fx.cos(x)])),
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        false,
    );
    check(
        &fx,
        "1/(1+sin x+cos x)",
        fx.div(one, fx.add(&[one, fx.sin(x), fx.cos(x)])),
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        false,
    );
    check(
        &fx,
        "sin x/(1+cos^2 x)",
        fx.div(fx.sin(x), fx.add(&[one, fx.pow(fx.cos(x), fx.int(2))])),
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        false,
    );
    check(
        &fx,
        "1/(sin x cos x)",
        fx.div(one, fx.mul(&[fx.sin(x), fx.cos(x)])),
        &[0.3, 0.6, 1.0, 1.3, 2.0],
        false,
    );
    check(
        &fx,
        "1/cosh x",
        fx.div(one, fx.cosh(x)),
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        false,
    );
}

#[test]
fn advanced_real_quartic_rationals() {
    let fx = Fx::new();
    let one = fx.int(1);
    check(
        &fx,
        "1/(x^4+1)",
        fx.div(one, fx.add(&[fx.xpow(4), one])),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        false,
    );
    check(
        &fx,
        "x^2/(x^4+1)",
        fx.div(fx.xpow(2), fx.add(&[fx.xpow(4), one])),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        false,
    );
    check(
        &fx,
        "1/(x^3+1)",
        fx.div(one, fx.add(&[fx.xpow(3), one])),
        &[-2.0, -0.5, 0.0, 0.5, 2.0],
        true,
    );
    check(
        &fx,
        "x^5/(x^2+1)^3",
        fx.div(fx.xpow(5), fx.pow(fx.add(&[fx.xpow(2), one]), fx.int(3))),
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        true,
    );
}

#[test]
fn advanced_generalized_ibp() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    check(
        &fx,
        "x^2 atan x",
        fx.mul(&[fx.xpow(2), fx.atan(x)]),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "(x^3+x) atan x",
        fx.mul(&[fx.add(&[fx.xpow(3), x]), fx.atan(x)]),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "log(x^2+1)",
        fx.log(fx.add(&[fx.xpow(2), one])),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "x asin x",
        fx.mul(&[x, fx.asin(x)]),
        &[-0.8, -0.4, 0.0, 0.4, 0.8],
        true,
    );
    check(
        &fx,
        "log x / x^2",
        fx.div(fx.log(x), fx.xpow(2)),
        &[0.5, 1.0, 2.0, 3.0, 4.0],
        true,
    );
    check(
        &fx,
        "exp(2x) sin(3x)",
        fx.mul(&[
            fx.exp(fx.mul(&[fx.int(2), x])),
            fx.sin(fx.mul(&[fx.int(3), x])),
        ]),
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        true,
    );
    check(
        &fx,
        "x exp(x) cos x",
        fx.mul(&[x, fx.exp(x), fx.cos(x)]),
        &[-1.0, -0.5, 0.0, 0.5, 1.0],
        true,
    );
}

#[test]
fn advanced_risch_and_tower() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    check(
        &fx,
        "x exp(x)/(x+1)^2",
        fx.div(
            fx.mul(&[x, fx.exp(x)]),
            fx.pow(fx.add(&[x, one]), fx.int(2)),
        ),
        &[-0.5, 0.0, 0.5, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "exp(x)(x^2+1)/(x+1)^2",
        fx.div(
            fx.mul(&[fx.exp(x), fx.add(&[fx.xpow(2), one])]),
            fx.pow(fx.add(&[x, one]), fx.int(2)),
        ),
        &[-0.5, 0.0, 0.5, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "log x/(1+log x)^2",
        fx.div(fx.log(x), fx.pow(fx.add(&[one, fx.log(x)]), fx.int(2))),
        &[0.5, 1.0, 2.0, 3.0, 4.0],
        true,
    );
    check(
        &fx,
        "exp(x)(x+1)/(x exp(x)+1)",
        fx.div(
            fx.mul(&[fx.exp(x), fx.add(&[x, one])]),
            fx.add(&[fx.mul(&[x, fx.exp(x)]), one]),
        ),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        true,
    );
    check(
        &fx,
        "(2x+1) exp(x^2+x)",
        fx.mul(&[
            fx.add(&[fx.mul(&[fx.int(2), x]), one]),
            fx.exp(fx.add(&[fx.xpow(2), x])),
        ]),
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
        true,
    );
    let s = fx.sqrt(fx.add(&[x, fx.log(x)]));
    let num = fx.add(&[
        fx.pow(fx.add(&[x, one]), fx.int(2)),
        fx.mul(&[fx.add(&[fx.mul(&[fx.int(3), x]), one]), s]),
    ]);
    let den = fx.mul(&[x, s, fx.add(&[x, s])]);
    check(
        &fx,
        "Bronstein sqrt(x+log x)",
        fx.div(num, den),
        &[1.0, 1.5, 2.0, 3.0, 4.0],
        false,
    );
}

#[test]
fn advanced_split_radical_asin() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let f = fx.asin(fx.div(fx.sqrt(fx.sub(&[x, one])), fx.sqrt(x)));
    check(
        &fx,
        "asin(sqrt(x-1)/sqrt x)",
        f,
        &[1.2, 1.5, 2.0, 3.0, 5.0],
        false,
    );
}

#[test]
fn advanced_definite_integrals() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let pi = fx.arena.pi();
    let oo = fx.arena.const_in_region(b(), ConstId::Infinity);

    let target = fx.mul(&[
        fx.exp(fx.mul(&[fx.int(2), x])),
        fx.atan(fx.sqrt(fx.sub(&[fx.exp(x), one]))),
    ]);
    let ln2 = fx.log(fx.int(2));
    let got = definite_integrate(&fx.arena, target, fx.x, zero, ln2);
    let want = fx.sub(&[fx.mul(&[fx.rat(1, 2), pi]), fx.rat(2, 3)]);
    assert!(
        !is_inert(&fx.arena, got),
        "target definite fell back to inert"
    );
    assert!(
        (eval_num(&fx.arena, got, fx.xe, 0.0) - eval_num(&fx.arena, want, fx.xe, 0.0)).abs()
            < 1e-12,
        "target definite value mismatch"
    );

    let got = definite_integrate(
        &fx.arena,
        fx.div(one, fx.add(&[fx.int(2), fx.cos(x)])),
        fx.x,
        zero,
        fx.mul(&[fx.rat(1, 2), pi]),
    );
    let want = fx.div(pi, fx.mul(&[fx.int(3), fx.sqrt(fx.int(3))]));
    assert!(
        (eval_num(&fx.arena, got, fx.xe, 0.0) - eval_num(&fx.arena, want, fx.xe, 0.0)).abs()
            < 1e-12,
        "1/(2+cos) definite mismatch"
    );

    let got = definite_integrate(
        &fx.arena,
        fx.sqrt(fx.sub(&[one, fx.xpow(2)])),
        fx.x,
        zero,
        one,
    );
    let want = fx.div(pi, fx.int(4));
    assert!(
        (eval_num(&fx.arena, got, fx.xe, 0.0) - eval_num(&fx.arena, want, fx.xe, 0.0)).abs()
            < 1e-12,
        "quarter-circle definite mismatch"
    );

    let got = definite_integrate(
        &fx.arena,
        fx.div(one, fx.add(&[fx.xpow(4), one])),
        fx.x,
        zero,
        oo,
    );
    let want = fx.div(pi, fx.mul(&[fx.int(2), fx.sqrt(fx.int(2))]));
    assert!(
        (eval_num(&fx.arena, got, fx.xe, 0.0) - eval_num(&fx.arena, want, fx.xe, 0.0)).abs()
            < 1e-12,
        "quartic definite mismatch"
    );

    let asin_split = fx.asin(fx.div(fx.sqrt(fx.sub(&[x, one])), fx.sqrt(x)));
    let got = definite_integrate(&fx.arena, asin_split, fx.x, one, fx.int(2));
    let want = fx.sub(&[fx.mul(&[fx.rat(1, 2), pi]), one]);
    assert!(
        !is_inert(&fx.arena, got),
        "asin split definite fell back to inert"
    );
    assert!(
        (eval_num(&fx.arena, got, fx.xe, 0.0) - eval_num(&fx.arena, want, fx.xe, 0.0)).abs()
            < 1e-12,
        "asin split definite must equal pi/2 - 1"
    );
}

#[test]
fn advanced_non_elementary_rejections_are_fast() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let cases: Vec<(&str, ExprId)> = vec![
        ("exp(-x^2)", fx.exp(fx.arena.neg(b(), fx.xpow(2)))),
        ("exp(x)/x", fx.div(fx.exp(x), x)),
        ("sin(x)/x", fx.div(fx.sin(x), x)),
        ("cos(x)/x", fx.div(fx.cos(x), x)),
        ("1/log(x)", fx.div(one, fx.log(x))),
        ("exp(x^3)", fx.exp(fx.xpow(3))),
        ("sqrt(1-x^4)", fx.sqrt(fx.sub(&[one, fx.xpow(4)]))),
    ];
    for (name, f) in cases {
        let start = Instant::now();
        let out = integrate(&fx.arena, f, fx.x);
        let elapsed = start.elapsed();
        assert!(is_inert(&fx.arena, out), "{name}: must stay inert");
        // Release is the latency gate; debug inlines nothing and is much
        // slower for the same bounded path.
        let budget_ms = if cfg!(debug_assertions) { 200 } else { 10 };
        assert!(
            elapsed.as_millis() < budget_ms,
            "{name}: non-elementary rejection took {:?}",
            elapsed
        );
    }
}

#[test]
fn advanced_zero_leak_audit() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let base_big_before = fx.arena.base_big.len();
    let symbols_before = fx.arena.symbols.len();
    let corpus: Vec<ExprId> = vec![
        fx.mul(&[
            fx.exp(fx.mul(&[fx.int(2), x])),
            fx.atan(fx.sqrt(fx.sub(&[fx.exp(x), one]))),
        ]),
        fx.div(one, fx.add(&[one, fx.sqrt(x)])),
        fx.sqrt(fx.sub(&[one, fx.xpow(2)])),
        fx.div(one, fx.add(&[fx.xpow(4), one])),
        fx.div(one, fx.add(&[fx.int(2), fx.cos(x)])),
        fx.div(
            fx.mul(&[x, fx.exp(x)]),
            fx.pow(fx.add(&[x, one]), fx.int(2)),
        ),
        fx.asin(fx.div(fx.sqrt(fx.sub(&[x, one])), fx.sqrt(x))),
    ];
    for i in 0..200i64 {
        let f = corpus[(i as usize) % corpus.len()];
        std::hint::black_box(integrate(&fx.arena, f, fx.x));
        std::hint::black_box(definite_integrate(
            &fx.arena,
            fx.pow(x, fx.int(i % 4 + 1)),
            fx.x,
            fx.int(0),
            fx.int(1),
        ));
    }
    assert_eq!(
        fx.arena.scratch_node_count(),
        0,
        "scratch nodes were not reclaimed"
    );
    assert_eq!(
        fx.arena.scratch_ext_count(),
        0,
        "scratch extension records were not reclaimed"
    );
    assert_eq!(
        fx.arena.base_big.len(),
        base_big_before,
        "public calls appended BigVals"
    );
    assert_eq!(
        fx.arena.symbols.len(),
        symbols_before,
        "public calls leaked temporary symbols"
    );
}
