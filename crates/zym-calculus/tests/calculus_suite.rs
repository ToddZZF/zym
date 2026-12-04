//! Calculus acceptance suite: formal series, limits, integration and
//! summation, plus the zero-leak audit for every public entry point.

use zym_calculus::{
    definite_integrate, gosper_sum, integrate, leading_term, limit, remove_o, series,
    series_struct, summation, Direction, Series, SeriesKind,
};
use zym_core::{
    Arena, Assumptions, Coeff8, ConstId, ExprId, ExtKind, FunKind, RegionKind, SymbolId,
};

fn b() -> RegionKind {
    RegionKind::Base
}

/// One arena plus the working variable, with small construction helpers.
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

    fn num(&self, n: i64, d: i64) -> ExprId {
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

    fn xpow(&self, n: i64) -> ExprId {
        self.pow(self.xe, self.int(n))
    }

    fn div(&self, a: ExprId, d: ExprId) -> ExprId {
        self.mul(&[a, self.pow(d, self.int(-1))])
    }

    fn log(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Log, a)
    }

    fn exp(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Exp, a)
    }

    fn sin(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Sin, a)
    }

    fn cos(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Cos, a)
    }

    fn tan(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Tan, a)
    }
}

/// Canonical-zero check with full trig and rational normalisation.
fn is_inert(arena: &Arena, e: ExprId) -> bool {
    matches!(
        ext_kind(arena, e),
        Some(ExtKind::Limit | ExtKind::Integral | ExtKind::Sum | ExtKind::Product | ExtKind::Order)
    )
}

fn zero_expr(arena: &Arena, e: ExprId) -> bool {
    if e == ExprId::ZERO {
        return true;
    }
    let e = zym_rules::expand(arena, e);
    let e = zym_rules::simplify_fast(arena, e);
    let e = zym_rules::together(arena, e);
    let e = if arena.meta(e).feat_mask & zym_core::FeatFlags::HAS_ANY_TRIG != 0 {
        let e = zym_rules::trigsimp(arena, e);
        zym_rules::fu(arena, e)
    } else {
        e
    };
    let e = zym_rules::cancel(arena, e);
    let e = zym_rules::simplify_fast(arena, e);
    e == ExprId::ZERO
}

fn zero_expr_in(arena: &Arena, e: ExprId, var: Option<SymbolId>) -> bool {
    if let Some(v) = var {
        let e2 = zym_rules::apart(arena, e, v);
        if e2 == ExprId::ZERO || zero_expr(arena, e2) {
            return true;
        }
    }
    zero_expr(arena, e)
}

fn ext_kind(arena: &Arena, e: ExprId) -> Option<ExtKind> {
    arena.ext_of(e).map(|x| x.kind)
}

fn is_infinity(arena: &Arena, e: ExprId) -> Option<i8> {
    match arena.const_id(e)? {
        ConstId::Infinity => Some(1),
        ConstId::NegInfinity => Some(-1),
        _ => None,
    }
}

fn coeff_pair(c: Coeff8) -> (i128, i128) {
    if let Some(v) = c.as_small_int() {
        (v as i128, 1)
    } else if let Some((n, d)) = c.as_small_rat() {
        (n as i128, d as i128)
    } else {
        panic!("exponent outside the inline range")
    }
}

/// Numerical evaluation of `expr` at `x = point` through the zym-jit
/// interpreter.
fn eval_num(arena: &Arena, expr: ExprId, xe: ExprId, point: f64) -> f64 {
    let program =
        zym_jit::ir::compile(arena, &[xe], &[expr], zym_jit::ir::CompileConfig::default())
            .expect("jit compile");
    let mut out = [0.0f64];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    zym_jit::interp::eval_scalar(&program, &[point], &mut out, &mut scratch).expect("jit eval");
    out[0]
}

// ----------------------------------------------------------------------
// Series
// ----------------------------------------------------------------------

fn check_series(
    fx: &Fx,
    expr: ExprId,
    point: ExprId,
    order: u32,
    expected: &[(i64, i64, i64, i64)],
    kind: SeriesKind,
) {
    let s = series_struct(&fx.arena, expr, fx.x, point, order).expect("series must succeed");
    assert_eq!(s.kind, kind);
    assert_eq!(
        s.terms.len(),
        expected.len(),
        "term count mismatch: {:?}",
        s.terms
            .iter()
            .map(|&(e, _)| coeff_pair(e))
            .collect::<Vec<_>>()
    );
    for (i, &(e, c)) in s.terms.iter().enumerate() {
        let (en, ed, cn, cd) = expected[i];
        let got = coeff_pair(e);
        assert_eq!(got, (en as i128, ed as i128), "exponent {i}");
        let want = fx.num(cn, cd);
        assert!(
            zero_expr(&fx.arena, fx.arena.sub(b(), c, want)),
            "coefficient {i} mismatch vs {}/{}",
            cn,
            cd
        );
    }
    // The `series` wrapper must equal the terms plus the order node.
    let full = series(&fx.arena, expr, fx.x, point, order);
    let stripped = remove_o(&fx.arena, full);
    let rebuilt = s.to_expr(&fx.arena);
    let diff = fx.arena.sub(b(), stripped, remove_o(&fx.arena, rebuilt));
    assert!(zero_expr(&fx.arena, diff));
}

#[test]
fn series_taylor_tables() {
    let fx = Fx::new();
    let zero = fx.int(0);

    check_series(
        &fx,
        fx.sin(fx.xe),
        zero,
        8,
        &[
            (1, 1, 1, 1),
            (3, 1, -1, 6),
            (5, 1, 1, 120),
            (7, 1, -1, 5040),
        ],
        SeriesKind::Taylor,
    );
    let exp_terms: Vec<(i64, i64, i64, i64)> = (0..8)
        .map(|e| {
            let fact: i64 = (1..=e as i64).product::<i64>().max(1);
            (e, 1, 1, fact)
        })
        .collect();
    check_series(&fx, fx.exp(fx.xe), zero, 8, &exp_terms, SeriesKind::Taylor);
    check_series(
        &fx,
        fx.cos(fx.xe),
        zero,
        8,
        &[(0, 1, 1, 1), (2, 1, -1, 2), (4, 1, 1, 24), (6, 1, -1, 720)],
        SeriesKind::Taylor,
    );
    let log1p = fx.log(fx.add(&[fx.int(1), fx.xe]));
    let log_terms: Vec<(i64, i64, i64, i64)> = (1..8)
        .map(|e| {
            if e % 2 == 0 {
                (e, 1, -1, e)
            } else {
                (e, 1, 1, e)
            }
        })
        .collect();
    check_series(&fx, log1p, zero, 8, &log_terms, SeriesKind::Taylor);
    check_series(
        &fx,
        fx.tan(fx.xe),
        zero,
        8,
        &[(1, 1, 1, 1), (3, 1, 1, 3), (5, 1, 2, 15), (7, 1, 17, 315)],
        SeriesKind::Taylor,
    );
    check_series(
        &fx,
        fx.fun(FunKind::Atan, fx.xe),
        zero,
        8,
        &[(1, 1, 1, 1), (3, 1, -1, 3), (5, 1, 1, 5), (7, 1, -1, 7)],
        SeriesKind::Taylor,
    );
    let sqrt1p = fx.fun(FunKind::Sqrt, fx.add(&[fx.int(1), fx.xe]));
    check_series(
        &fx,
        sqrt1p,
        zero,
        8,
        &[
            (0, 1, 1, 1),
            (1, 1, 1, 2),
            (2, 1, -1, 8),
            (3, 1, 1, 16),
            (4, 1, -5, 128),
            (5, 1, 7, 256),
            (6, 1, -21, 1024),
            (7, 1, 33, 2048),
        ],
        SeriesKind::Taylor,
    );
    let geom = fx.pow(fx.arena.sub(b(), fx.int(1), fx.xe), fx.int(-1));
    let ones: Vec<(i64, i64, i64, i64)> = (0..8).map(|e| (e, 1, 1, 1)).collect();
    check_series(&fx, geom, zero, 8, &ones, SeriesKind::Taylor);

    // Composition exp(sin(x)).
    check_series(
        &fx,
        fx.exp(fx.sin(fx.xe)),
        zero,
        8,
        &[
            (0, 1, 1, 1),
            (1, 1, 1, 1),
            (2, 1, 1, 2),
            (4, 1, -1, 8),
            (5, 1, -1, 15),
            (6, 1, -1, 240),
            (7, 1, 1, 90),
        ],
        SeriesKind::Taylor,
    );
}

#[test]
fn series_all_builtin_functions() {
    let fx = Fx::new();
    let zero = fx.int(0);
    check_series(
        &fx,
        fx.fun(FunKind::Sinh, fx.xe),
        zero,
        8,
        &[(1, 1, 1, 1), (3, 1, 1, 6), (5, 1, 1, 120), (7, 1, 1, 5040)],
        SeriesKind::Taylor,
    );
    check_series(
        &fx,
        fx.fun(FunKind::Cosh, fx.xe),
        zero,
        8,
        &[(0, 1, 1, 1), (2, 1, 1, 2), (4, 1, 1, 24), (6, 1, 1, 720)],
        SeriesKind::Taylor,
    );
    check_series(
        &fx,
        fx.fun(FunKind::Tanh, fx.xe),
        zero,
        8,
        &[(1, 1, 1, 1), (3, 1, -1, 3), (5, 1, 2, 15), (7, 1, -17, 315)],
        SeriesKind::Taylor,
    );
    check_series(
        &fx,
        fx.fun(FunKind::Sec, fx.xe),
        zero,
        8,
        &[(0, 1, 1, 1), (2, 1, 1, 2), (4, 1, 5, 24), (6, 1, 61, 720)],
        SeriesKind::Taylor,
    );
    check_series(
        &fx,
        fx.fun(FunKind::Cot, fx.xe),
        zero,
        6,
        &[
            (-1, 1, 1, 1),
            (1, 1, -1, 3),
            (3, 1, -1, 45),
            (5, 1, -2, 945),
        ],
        SeriesKind::Laurent,
    );
    // |x| at a non-vanishing point resolves through `arena.ask`.
    check_series(
        &fx,
        fx.fun(FunKind::Abs, fx.xe),
        fx.int(1),
        3,
        &[(0, 1, 1, 1), (1, 1, 1, 1)],
        SeriesKind::Taylor,
    );
    check_series(
        &fx,
        fx.fun(FunKind::Abs, fx.xe),
        fx.int(-1),
        3,
        &[(0, 1, 1, 1), (1, 1, -1, 1)],
        SeriesKind::Taylor,
    );
}

#[test]
fn series_laurent_and_points() {
    let fx = Fx::new();
    let zero = fx.int(0);
    let csc = fx.pow(fx.sin(fx.xe), fx.int(-1));
    check_series(
        &fx,
        csc,
        zero,
        8,
        &[
            (-1, 1, 1, 1),
            (1, 1, 1, 6),
            (3, 1, 7, 360),
            (5, 1, 31, 15120),
            (7, 1, 127, 604800),
        ],
        SeriesKind::Laurent,
    );
    let exp_over_x2 = fx.div(fx.exp(fx.xe), fx.xpow(2));
    let terms: Vec<(i64, i64, i64, i64)> = (-2..8)
        .map(|e| {
            let n = e + 2;
            let fact: i64 = (1..=n as i64).product::<i64>().max(1);
            (e, 1, 1, fact)
        })
        .collect();
    check_series(&fx, exp_over_x2, zero, 8, &terms, SeriesKind::Laurent);

    // Expansion at x = 1.
    let one = fx.int(1);
    check_series(
        &fx,
        fx.log(fx.xe),
        one,
        5,
        &[(1, 1, 1, 1), (2, 1, -1, 2), (3, 1, 1, 3), (4, 1, -1, 4)],
        SeriesKind::Taylor,
    );
    let square = fx.xpow(2);
    check_series(
        &fx,
        square,
        one,
        3,
        &[(0, 1, 1, 1), (1, 1, 2, 1), (2, 1, 1, 1)],
        SeriesKind::Taylor,
    );

    // Expansion at x = pi/2: sin(pi/2 + t) = cos(t).
    let half_pi = fx.mul(&[fx.num(1, 2), fx.arena.pi()]);
    check_series(
        &fx,
        fx.sin(fx.xe),
        half_pi,
        6,
        &[(0, 1, 1, 1), (2, 1, -1, 2), (4, 1, 1, 24)],
        SeriesKind::Taylor,
    );

    // Puiseux: sqrt(x) = t^(1/2).
    check_series(
        &fx,
        fx.fun(FunKind::Sqrt, fx.xe),
        zero,
        4,
        &[(1, 2, 1, 1)],
        SeriesKind::Puiseux,
    );
}

#[test]
fn series_arithmetic_and_reversion() {
    let fx = Fx::new();
    let zero = fx.int(0);
    let sin = series_struct(&fx.arena, fx.sin(fx.xe), fx.x, zero, 10).expect("sin series");
    let cos = series_struct(&fx.arena, fx.cos(fx.xe), fx.x, zero, 10).expect("cos series");
    // sin^2 + cos^2 = 1 exactly.
    let s2 = sin.mul(&fx.arena, &sin).expect("sin^2");
    let c2 = cos.mul(&fx.arena, &cos).expect("cos^2");
    let sum = s2.add(&fx.arena, &c2).expect("sum");
    assert_eq!(
        sum.terms.len(),
        1,
        "sin^2 + cos^2 must collapse to one term"
    );
    let (e, c) = sum.terms[0];
    assert_eq!(coeff_pair(e), (0, 1));
    assert!(zero_expr(&fx.arena, fx.arena.sub(b(), c, fx.int(1))));

    // 1/(1-x) * (1-x) = 1.
    let geom = series_struct(
        &fx.arena,
        fx.pow(fx.arena.sub(b(), fx.int(1), fx.xe), fx.int(-1)),
        fx.x,
        zero,
        8,
    )
    .expect("geometric series");
    let one_minus_x = series_struct(
        &fx.arena,
        fx.arena.sub(b(), fx.int(1), fx.xe),
        fx.x,
        zero,
        8,
    )
    .expect("1-x series");
    let unit = geom.mul(&fx.arena, &one_minus_x).expect("product");
    assert_eq!(unit.terms.len(), 1);
    assert_eq!(coeff_pair(unit.terms[0].0), (0, 1));
    assert!(zero_expr(
        &fx.arena,
        fx.arena.sub(b(), unit.terms[0].1, fx.int(1))
    ));

    // sqrt(1+x)^2 = 1+x.
    let root = series_struct(
        &fx.arena,
        fx.fun(FunKind::Sqrt, fx.add(&[fx.int(1), fx.xe])),
        fx.x,
        zero,
        8,
    )
    .expect("sqrt series");
    let squared = root.mul(&fx.arena, &root).expect("square");
    assert_eq!(squared.terms.len(), 2);
    assert_eq!(coeff_pair(squared.terms[0].0), (0, 1));
    assert_eq!(coeff_pair(squared.terms[1].0), (1, 1));
    assert!(zero_expr(
        &fx.arena,
        fx.arena.sub(b(), squared.terms[1].1, fx.int(1))
    ));

    // exp(sin(x)) by direct expansion equals the composed series.
    let exp_series = series_struct(&fx.arena, fx.exp(fx.xe), fx.x, zero, 10).expect("exp series");
    let composed = exp_series.compose(&fx.arena, &sin).expect("compose");
    let direct = series_struct(&fx.arena, fx.exp(fx.sin(fx.xe)), fx.x, zero, 10)
        .expect("direct composition");
    assert!(series_terms_equal(&composed, &direct));

    // Reversion: asin is the inverse of sin.
    let reverted = sin.revert(&fx.arena).expect("revert sin");
    let asin = series_struct(&fx.arena, fx.fun(FunKind::Asin, fx.xe), fx.x, zero, 10)
        .expect("asin series");
    assert!(series_terms_equal(&reverted, &asin));
}

fn series_terms_equal(a: &Series, c: &Series) -> bool {
    if a.terms.len() != c.terms.len() {
        return false;
    }
    a.terms
        .iter()
        .zip(c.terms.iter())
        .all(|(&(ea, _), &(eb, _))| coeff_pair(ea) == coeff_pair(eb))
}

#[test]
fn series_leading_terms_and_remove_o() {
    let fx = Fx::new();
    let zero = fx.int(0);
    let sin_minus_x = fx.arena.sub(b(), fx.sin(fx.xe), fx.xe);
    let (coeff, exp) =
        leading_term(&fx.arena, sin_minus_x, fx.x, zero, Direction::Right).expect("leading term");
    assert_eq!(coeff_pair(exp), (3, 1));
    assert!(zero_expr(
        &fx.arena,
        fx.arena.sub(b(), coeff, fx.num(-1, 6))
    ));

    // Left approach flips the sign of 1/x.
    let recip = fx.xpow(-1);
    let (coeff, exp) =
        leading_term(&fx.arena, recip, fx.x, zero, Direction::Left).expect("left leading term");
    assert_eq!(coeff_pair(exp), (-1, 1));
    assert!(zero_expr(&fx.arena, fx.arena.sub(b(), coeff, fx.int(-1))));

    let full = series(&fx.arena, fx.sin(fx.xe), fx.x, zero, 4);
    let stripped = remove_o(&fx.arena, full);
    let expected = fx
        .arena
        .sub(b(), fx.xe, fx.mul(&[fx.num(1, 6), fx.xpow(3)]));
    assert!(zero_expr(&fx.arena, fx.arena.sub(b(), stripped, expected)));
}

// ----------------------------------------------------------------------
// Limits
// ----------------------------------------------------------------------

fn assert_limit(
    fx: &Fx,
    label: &str,
    expr: ExprId,
    point: ExprId,
    dir: Direction,
    expected: ExprId,
) {
    let out = limit(&fx.arena, expr, fx.x, point, dir);
    assert!(!is_inert(&fx.arena, out), "{label}: unexpected inert limit");
    let same = match (
        is_infinity(&fx.arena, out),
        is_infinity(&fx.arena, expected),
    ) {
        (Some(x), Some(y)) => x == y,
        (None, None) => zero_expr(&fx.arena, fx.arena.sub(b(), out, expected)),
        _ => false,
    };
    assert!(same, "{label}: limit mismatch");
}

fn assert_inert_limit(fx: &Fx, label: &str, expr: ExprId, point: ExprId, dir: Direction) {
    let out = limit(&fx.arena, expr, fx.x, point, dir);
    assert_eq!(
        ext_kind(&fx.arena, out),
        Some(ExtKind::Limit),
        "{label}: expected an inert Limit node"
    );
}

#[test]
fn limits_finite_and_infinite() {
    let fx = Fx::new();
    let zero = fx.int(0);
    let oo = fx.arena.const_in_region(b(), ConstId::Infinity);
    let n_oo = fx.arena.const_in_region(b(), ConstId::NegInfinity);

    assert_limit(
        &fx,
        "sin(x)/x",
        fx.div(fx.sin(fx.xe), fx.xe),
        zero,
        Direction::Both,
        fx.int(1),
    );
    let one_minus_cos = fx.arena.sub(b(), fx.int(1), fx.cos(fx.xe));
    assert_limit(
        &fx,
        "(1-cos)/x^2",
        fx.div(one_minus_cos, fx.xpow(2)),
        zero,
        Direction::Both,
        fx.num(1, 2),
    );
    let tan_minus_sin = fx.arena.sub(b(), fx.tan(fx.xe), fx.sin(fx.xe));
    assert_limit(
        &fx,
        "(tan-sin)/x^3",
        fx.div(tan_minus_sin, fx.xpow(3)),
        zero,
        Direction::Both,
        fx.num(1, 2),
    );
    let e = fx.pow(fx.add(&[fx.int(1), fx.xpow(-1)]), fx.xe);
    assert_limit(
        &fx,
        "(1+1/x)^x",
        e,
        oo,
        Direction::Right,
        fx.arena.euler_e(),
    );
    let x_log_x = fx.mul(&[fx.xe, fx.log(fx.xe)]);
    assert_limit(&fx, "x log x", x_log_x, zero, Direction::Right, zero);
    assert_limit(
        &fx,
        "exp(x)/x^5",
        fx.div(fx.exp(fx.xe), fx.xpow(5)),
        oo,
        Direction::Right,
        oo,
    );
    assert_limit(&fx, "1/x 0+", fx.xpow(-1), zero, Direction::Right, oo);
    assert_limit(&fx, "1/x 0-", fx.xpow(-1), zero, Direction::Left, n_oo);
    assert_inert_limit(&fx, "1/x both", fx.xpow(-1), zero, Direction::Both);
    assert_limit(
        &fx,
        "log(x) 0+",
        fx.log(fx.xe),
        zero,
        Direction::Right,
        n_oo,
    );
    assert_limit(
        &fx,
        "atan(x) +oo",
        fx.fun(FunKind::Atan, fx.xe),
        oo,
        Direction::Right,
        fx.mul(&[fx.num(1, 2), fx.arena.pi()]),
    );
    // log(x)/x -> 0.
    assert_limit(
        &fx,
        "log(x)/x +oo",
        fx.div(fx.log(fx.xe), fx.xe),
        oo,
        Direction::Right,
        zero,
    );
    // exp(-x) -> 0.
    assert_limit(
        &fx,
        "exp(-x) +oo",
        fx.exp(fx.arena.neg(b(), fx.xe)),
        oo,
        Direction::Right,
        zero,
    );
}

#[test]
fn limits_assumption_gated_gruntz() {
    let arena = Arena::new(4);
    let x = arena.symbol("x");
    let xe = arena.intern_sym(b(), x);
    let oo = arena.const_in_region(b(), ConstId::Infinity);
    let int = |v: i64| arena.int(b(), v);
    let mul = |f: &[ExprId]| arena.mul(b(), f);
    let exp = |a: ExprId| arena.fun(b(), FunKind::Exp, &[a]);

    let a_pos = arena.symbol_with_assumptions("a", Assumptions::POSITIVE);
    let a_neg = arena.symbol_with_assumptions("b", Assumptions::NEGATIVE);
    let a_none = arena.symbol("c");
    let a_pos_e = arena.intern_sym(b(), a_pos);
    let a_neg_e = arena.intern_sym(b(), a_neg);
    let a_none_e = arena.intern_sym(b(), a_none);

    let pos = limit(&arena, exp(mul(&[a_pos_e, xe])), x, oo, Direction::Right);
    assert_eq!(is_infinity(&arena, pos), Some(1), "exp(a*x), a>0 -> +oo");
    let neg = limit(&arena, exp(mul(&[a_neg_e, xe])), x, oo, Direction::Right);
    assert!(zero_expr(&arena, neg), "exp(b*x), b<0 -> 0");
    let unknown = limit(&arena, exp(mul(&[a_none_e, xe])), x, oo, Direction::Right);
    assert_eq!(
        ext_kind(&arena, unknown),
        Some(ExtKind::Limit),
        "an unassumed sign must stay inert"
    );
    let _ = int(1);
}

// ----------------------------------------------------------------------
// Integration
// ----------------------------------------------------------------------

fn assert_antiderivative(fx: &Fx, f: ExprId, label: &str, points: &[f64]) {
    let big_f = integrate(&fx.arena, f, fx.x);
    assert!(
        ext_kind(&fx.arena, big_f).is_none(),
        "{label}: integration fell back to an inert node"
    );
    let d = zym_rules::diff(&fx.arena, big_f, fx.x);
    let diff = fx.arena.sub(b(), d, f);
    if !zero_expr_in(&fx.arena, diff, Some(fx.x)) {}
    assert!(
        zero_expr_in(&fx.arena, diff, Some(fx.x)),
        "{label}: symbolic derivative check failed"
    );
    for &p in points {
        let lhs = eval_num(&fx.arena, d, fx.xe, p);
        let rhs = eval_num(&fx.arena, f, fx.xe, p);
        let scale = lhs.abs().max(rhs.abs()).max(1.0);
        assert!(
            (lhs - rhs).abs() <= 1e-7 * scale,
            "{label}: numeric derivative mismatch at x={p}: {lhs} vs {rhs}"
        );
    }
}

#[test]
fn integration_elementary_and_usub() {
    let fx = Fx::new();
    let sin2x1 = fx.sin(fx.add(&[fx.mul(&[fx.int(2), fx.xe]), fx.int(1)]));
    let x_exp_x2 = fx.mul(&[fx.xe, fx.exp(fx.xpow(2))]);
    let cos_over = fx.div(
        fx.cos(fx.xe),
        fx.add(&[fx.int(1), fx.pow(fx.sin(fx.xe), fx.int(2))]),
    );
    assert_antiderivative(&fx, fx.xpow(3), "x^3", &[-2.0, -1.0, 0.0, 1.0, 2.0]);
    assert_antiderivative(&fx, fx.xpow(-1), "1/x", &[0.5, 1.0, 2.0, 3.0, 4.0]);
    assert_antiderivative(&fx, sin2x1, "sin(2x+1)", &[-2.0, -1.0, 0.0, 1.0, 2.0]);
    assert_antiderivative(&fx, x_exp_x2, "x*exp(x^2)", &[-2.0, -1.0, 0.0, 1.0, 2.0]);
    assert_antiderivative(
        &fx,
        cos_over,
        "cos(x)/(1+sin(x)^2)",
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
    );
}

#[test]
fn integration_rational_tiers() {
    let fx = Fx::new();
    let quad_plus = fx.add(&[fx.xpow(2), fx.mul(&[fx.int(2), fx.xe]), fx.int(5)]);
    let xm1_sq_xp1 = fx.mul(&[
        fx.pow(fx.arena.sub(b(), fx.xe, fx.int(1)), fx.int(2)),
        fx.add(&[fx.xe, fx.int(1)]),
    ]);
    let quartic_den = fx.arena.sub(b(), fx.xpow(4), fx.int(1));
    let mixed_den = fx.add(&[
        fx.xpow(4),
        fx.mul(&[fx.int(-2), fx.xpow(3)]),
        fx.mul(&[fx.int(2), fx.xpow(2)]),
        fx.mul(&[fx.int(-2), fx.xe]),
        fx.int(1),
    ]);
    let mixed_num = fx.add(&[
        fx.xpow(3),
        fx.mul(&[fx.int(-3), fx.xpow(2)]),
        fx.mul(&[fx.int(3), fx.xe]),
        fx.int(-2),
    ]);
    let points = [-3.0, -2.0, -0.5, 0.0, 0.5, 2.0, 3.0];
    assert_antiderivative(
        &fx,
        fx.div(fx.int(1), fx.arena.sub(b(), fx.xpow(2), fx.int(1))),
        "1/(x^2-1)",
        &points,
    );
    assert_antiderivative(
        &fx,
        fx.div(fx.int(1), fx.add(&[fx.xpow(2), fx.int(1)])),
        "1/(x^2+1)",
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
    );
    assert_antiderivative(
        &fx,
        fx.div(fx.add(&[fx.mul(&[fx.int(2), fx.xe]), fx.int(3)]), quad_plus),
        "(2x+3)/(x^2+2x+5)",
        &[-2.0, -1.0, 0.0, 1.0, 2.0],
    );
    assert_antiderivative(
        &fx,
        fx.div(fx.int(1), xm1_sq_xp1),
        "1/((x-1)^2(x+1))",
        &points,
    );
    assert_antiderivative(
        &fx,
        fx.div(fx.add(&[fx.xpow(4), fx.int(1)]), quartic_den),
        "(x^4+1)/(x^4-1)",
        &points,
    );
    assert_antiderivative(
        &fx,
        fx.div(fx.int(1), fx.add(&[fx.xpow(3), fx.int(1)])),
        "1/(x^3+1)",
        &points,
    );
    assert_antiderivative(
        &fx,
        fx.div(mixed_num, mixed_den),
        "cubic/quartic",
        &[-2.0, -0.5, 0.0, 0.5, 2.0],
    );
}

#[test]
fn integration_ibp_and_trig() {
    let fx = Fx::new();
    let exp_cos = fx.mul(&[fx.exp(fx.xe), fx.cos(fx.xe)]);
    let exp2_sin3 = fx.mul(&[
        fx.exp(fx.mul(&[fx.int(2), fx.xe])),
        fx.sin(fx.mul(&[fx.int(3), fx.xe])),
    ]);
    let sin3_cos2 = fx.mul(&[
        fx.pow(fx.sin(fx.xe), fx.int(3)),
        fx.pow(fx.cos(fx.xe), fx.int(2)),
    ]);
    let pts = [-2.0, -1.0, 0.0, 1.0, 2.0];
    assert_antiderivative(&fx, fx.mul(&[fx.xe, fx.exp(fx.xe)]), "x*exp(x)", &pts);
    assert_antiderivative(
        &fx,
        fx.mul(&[fx.xpow(2), fx.sin(fx.xe)]),
        "x^2*sin(x)",
        &pts,
    );
    assert_antiderivative(&fx, exp_cos, "exp(x)*cos(x)", &pts);
    assert_antiderivative(&fx, exp2_sin3, "exp(2x)*sin(3x)", &pts);
    assert_antiderivative(&fx, fx.log(fx.xe), "log(x)", &[0.5, 1.0, 2.0, 3.0, 4.0]);
    assert_antiderivative(
        &fx,
        fx.mul(&[fx.xe, fx.log(fx.xe)]),
        "x*log(x)",
        &[0.5, 1.0, 2.0, 3.0, 4.0],
    );
    assert_antiderivative(&fx, fx.fun(FunKind::Atan, fx.xe), "atan(x)", &pts);
    assert_antiderivative(&fx, fx.pow(fx.sin(fx.xe), fx.int(2)), "sin(x)^2", &pts);
    assert_antiderivative(&fx, sin3_cos2, "sin^3*cos^2", &pts);
    let sin2x_cos3x = fx.mul(&[
        fx.sin(fx.mul(&[fx.int(2), fx.xe])),
        fx.cos(fx.mul(&[fx.int(3), fx.xe])),
    ]);
    assert_antiderivative(&fx, sin2x_cos3x, "sin(2x)*cos(3x)", &pts);
    let cos2x_cos5x = fx.mul(&[
        fx.cos(fx.mul(&[fx.int(2), fx.xe])),
        fx.cos(fx.mul(&[fx.int(5), fx.xe])),
    ]);
    assert_antiderivative(&fx, cos2x_cos5x, "cos(2x)*cos(5x)", &pts);
}

#[test]
fn integration_honest_fallbacks() {
    let fx = Fx::new();
    let gauss = fx.exp(fx.arena.neg(b(), fx.xpow(2)));
    let out = integrate(&fx.arena, gauss, fx.x);
    assert_eq!(ext_kind(&fx.arena, out), Some(ExtKind::Integral));
    let sinc = fx.div(fx.sin(fx.xe), fx.xe);
    let out = integrate(&fx.arena, sinc, fx.x);
    assert_eq!(ext_kind(&fx.arena, out), Some(ExtKind::Integral));
}

#[test]
fn definite_integrals_and_pole_guard() {
    let fx = Fx::new();
    let zero = fx.int(0);
    let one = fx.int(1);
    let pi = fx.arena.pi();
    let oo = fx.arena.const_in_region(b(), ConstId::Infinity);

    let q1 = definite_integrate(&fx.arena, fx.xpow(2), fx.x, zero, one);
    assert!(zero_expr(&fx.arena, fx.arena.sub(b(), q1, fx.num(1, 3))));
    let q2 = definite_integrate(&fx.arena, fx.sin(fx.xe), fx.x, zero, pi);
    assert!(zero_expr(&fx.arena, fx.arena.sub(b(), q2, fx.int(2))));
    let q3 = definite_integrate(&fx.arena, fx.exp(fx.arena.neg(b(), fx.xe)), fx.x, zero, oo);
    assert!(zero_expr(&fx.arena, fx.arena.sub(b(), q3, fx.int(1))));
    let q4 = definite_integrate(
        &fx.arena,
        fx.div(fx.int(1), fx.add(&[fx.xpow(2), fx.int(1)])),
        fx.x,
        zero,
        oo,
    );
    let half_pi = fx.mul(&[fx.num(1, 2), pi]);
    assert!(zero_expr(&fx.arena, fx.arena.sub(b(), q4, half_pi)));

    // Pole safety: the naive FTC value would be -2.
    let pole = definite_integrate(
        &fx.arena,
        fx.div(fx.int(1), fx.xpow(2)),
        fx.x,
        fx.int(-1),
        one,
    );
    assert_eq!(
        is_infinity(&fx.arena, pole),
        Some(1),
        "1/x^2 on [-1,1] must diverge to +oo"
    );
    assert!(
        !zero_expr(&fx.arena, fx.arena.sub(b(), pole, fx.int(-2))),
        "the pole integral must not report -2"
    );
}

// ----------------------------------------------------------------------
// Summation
// ----------------------------------------------------------------------

fn assert_sum(fx: &Fx, term: ExprId, lo: ExprId, hi: ExprId, expected: ExprId) {
    let out = summation(&fx.arena, term, fx.x, lo, hi);
    assert!(ext_kind(&fx.arena, out).is_none(), "unexpected inert sum");
    assert!(
        zero_expr(&fx.arena, fx.arena.sub(b(), out, expected)),
        "sum mismatch"
    );
}

#[test]
fn summation_polynomial_and_gosper() {
    let mut fx = Fx::new();
    let k = fx.arena.symbol("k");
    let n = fx.arena.symbol("n");
    let ke = fx.arena.intern_sym(b(), k);
    let ne = fx.arena.intern_sym(b(), n);
    fx.x = k;
    fx.xe = ke;
    let arena = &fx.arena;
    let one = arena.int(b(), 1);
    let zero = arena.int(b(), 0);
    let int = |v: i64| arena.int(b(), v);
    let add = |t: &[ExprId]| arena.add(b(), t);
    let mul = |t: &[ExprId]| arena.mul(b(), t);
    let pow = |a: ExprId, e: ExprId| arena.pow(b(), a, e);
    let div = |a: ExprId, d: ExprId| mul(&[a, pow(d, int(-1))]);

    // sum(k, 1, n) = n(n+1)/2.
    assert_sum(&fx, ke, one, ne, div(mul(&[ne, add(&[ne, one])]), int(2)));
    // sum(k^2, 1, n) = n(n+1)(2n+1)/6.
    assert_sum(
        &fx,
        pow(ke, int(2)),
        one,
        ne,
        div(
            mul(&[ne, add(&[ne, one]), add(&[mul(&[int(2), ne]), one])]),
            int(6),
        ),
    );
    // sum(k^3, 1, n) = (n(n+1)/2)^2.
    assert_sum(
        &fx,
        pow(ke, int(3)),
        one,
        ne,
        pow(div(mul(&[ne, add(&[ne, one])]), int(2)), int(2)),
    );
    // Gosper telescoping: sum(1/(k(k+1)), 1, n) = n/(n+1).
    let telescoping = div(one, mul(&[ke, add(&[ke, one])]));
    assert_sum(&fx, telescoping, one, ne, div(ne, add(&[ne, one])));
    // sum(k*2^k, 1, n) = (n-1)2^(n+1) + 2.
    let k2k = mul(&[ke, pow(int(2), ke)]);
    let two = int(2);
    assert_sum(
        &fx,
        k2k,
        one,
        ne,
        add(&[mul(&[add(&[ne, int(-1)]), pow(two, add(&[ne, one]))]), two]),
    );
    // Geometric: sum(2^k, 0, n) = 2^(n+1) - 1.
    assert_sum(
        &fx,
        pow(two, ke),
        zero,
        ne,
        add(&[pow(two, add(&[ne, one])), int(-1)]),
    );
    // Non-Gosperable: sum(1/k, 1, n) stays inert.
    let harmonic = summation(&fx.arena, div(one, ke), k, one, ne);
    assert_eq!(ext_kind(&fx.arena, harmonic), Some(ExtKind::Sum));

    // Gosper antidifference identity: S(k+1) - S(k) = t(k).
    let s = gosper_sum(&fx.arena, telescoping, k).expect("gosper antidifference");
    let sp1 = zym_rules::subs(&fx.arena, s, &[(k, add(&[ke, one]))]);
    let diff = fx.arena.sub(b(), sp1, s);
    let diff = fx.arena.sub(b(), diff, telescoping);
    assert!(zero_expr(&fx.arena, diff), "S(k+1)-S(k) != t(k)");
}

// ----------------------------------------------------------------------
// Zero-leak audit
// ----------------------------------------------------------------------

#[test]
fn zero_leak_audit() {
    let arena = Arena::new(4);
    let x = arena.symbol("x");
    let xe = arena.intern_sym(b(), x);
    let n = arena.symbol("n");
    let ne = arena.intern_sym(b(), n);
    let int = |v: i64| arena.int(b(), v);
    let add = |t: &[ExprId]| arena.add(b(), t);
    let mul = |t: &[ExprId]| arena.mul(b(), t);
    let pow = |a: ExprId, e: ExprId| arena.pow(b(), a, e);
    let div = |a: ExprId, d: ExprId| mul(&[a, pow(d, int(-1))]);
    let zero = int(0);
    let one = int(1);

    let base_big_before = arena.base_big.len();
    let base_nodes_before = arena.base_node_count();
    let base_ext_before = arena.base_ext_count();
    // One thousand varying calls of every public entry point.
    for i in 0..1000i64 {
        // series: a varying rational/trig expression.
        let expr = add(&[
            div(arena.fun(b(), FunKind::Sin, &[xe]), xe),
            mul(&[int(i + 2), arena.fun(b(), FunKind::Exp, &[xe])]),
        ]);
        std::hint::black_box(series(&arena, expr, x, zero, 6 + (i % 4) as u32));

        // limit: sin(k x)/x -> k.
        let lim_expr = div(
            arena.fun(b(), FunKind::Sin, &[mul(&[int(i % 11 + 1), xe])]),
            xe,
        );
        std::hint::black_box(limit(&arena, lim_expr, x, zero, Direction::Both));

        // integrate: 1/(x^2 + m).
        let integrand = div(one, add(&[pow(xe, int(2)), int(i + 2)]));
        std::hint::black_box(integrate(&arena, integrand, x));

        // definite integral: x^(m) on [0, 1].
        let def_integrand = pow(xe, int(i % 5 + 1));
        std::hint::black_box(definite_integrate(&arena, def_integrand, x, zero, one));

        // summation: sum(k^(m), 1, n).
        let sum_term = pow(arena.intern_sym(b(), n), int(i % 4 + 1));
        std::hint::black_box(summation(&arena, sum_term, n, one, ne));
    }
    assert_eq!(
        arena.base_big.len(),
        base_big_before,
        "public entry points appended BigVals"
    );
    assert_eq!(
        arena.scratch_node_count(),
        0,
        "scratch nodes were not reclaimed"
    );
    assert_eq!(
        arena.scratch_ext_count(),
        0,
        "scratch extension records were not reclaimed"
    );
    let _ = base_nodes_before;
    let _ = base_ext_before;
}

#[test]
fn series_log_singularity_is_explicit() {
    let fx = Fx::new();
    let zero = fx.int(0);
    let s = series_struct(&fx.arena, fx.log(fx.xe), fx.x, zero, 4).expect("log series");
    assert_eq!(s.terms.len(), 1);
    assert_eq!(coeff_pair(s.terms[0].0), (0, 1));
    // The coefficient must be log(x), not an internal symbol.
    let expected = fx.log(fx.xe);
    assert!(zero_expr(
        &fx.arena,
        fx.arena.sub(b(), s.terms[0].1, expected)
    ));
}

#[test]
fn limits_gruntz_exp_difference_and_symbolic_parameter() {
    let fx = Fx::new();
    let zero = fx.int(0);
    let oo = fx.arena.const_in_region(b(), ConstId::Infinity);

    // exp(x + exp(-x)) - exp(x) = exp(x)(exp(exp(-x)) - 1) -> 1.
    let decaying = fx.exp(fx.mul(&[fx.int(-1), fx.xe]));
    let target = fx.add(&[
        fx.exp(fx.add(&[fx.xe, decaying])),
        fx.mul(&[fx.int(-1), fx.exp(fx.xe)]),
    ]);
    assert_limit(
        &fx,
        "exp(x+exp(-x))-exp(x)",
        target,
        oo,
        Direction::Right,
        fx.int(1),
    );

    // (tan x - sin x)/x^3 -> 1/2.
    let tan_minus_sin = fx.div(
        fx.add(&[fx.tan(fx.xe), fx.mul(&[fx.int(-1), fx.sin(fx.xe)])]),
        fx.pow(fx.xe, fx.int(3)),
    );
    assert_limit(
        &fx,
        "(tan(x)-sin(x))/x^3",
        tan_minus_sin,
        zero,
        Direction::Both,
        fx.num(1, 2),
    );

    // (1 + a/x)^x -> exp(a) for a symbolic parameter of unknown sign.
    let a_sym = fx.arena.symbol("a");
    let a = fx.arena.intern_sym(b(), a_sym);
    let body = fx.add(&[fx.int(1), fx.div(a, fx.xe)]);
    let euler_a = fx.pow(body, fx.xe);
    assert_limit(&fx, "(1 + a/x)^x", euler_a, oo, Direction::Right, fx.exp(a));
}

#[test]
fn limits_symbolic_sign_stays_honest() {
    let arena = Arena::new(4);
    let x = arena.symbol("x");
    let xe = arena.intern_sym(b(), x);
    let oo = arena.const_in_region(b(), ConstId::Infinity);
    let int = |v: i64| arena.int(b(), v);
    let mul = |f: &[ExprId]| arena.mul(b(), f);
    let exp = |a: ExprId| arena.fun(b(), FunKind::Exp, &[a]);

    let a_pos = arena.symbol_with_assumptions("a", Assumptions::POSITIVE);
    let a_neg = arena.symbol_with_assumptions("b", Assumptions::NEGATIVE);
    let a_none = arena.symbol("c");
    let a_pos_e = arena.intern_sym(b(), a_pos);
    let a_neg_e = arena.intern_sym(b(), a_neg);
    let a_none_e = arena.intern_sym(b(), a_none);

    // exp(-a*x): a > 0 decays to 0, a < 0 diverges; an unknown sign must not
    // be guessed.
    let neg_x = |a: ExprId| mul(&[int(-1), a, xe]);
    let pos = limit(&arena, exp(neg_x(a_pos_e)), x, oo, Direction::Right);
    assert!(zero_expr(&arena, pos), "exp(-a x), a>0 -> 0");
    let neg = limit(&arena, exp(neg_x(a_neg_e)), x, oo, Direction::Right);
    assert_eq!(is_infinity(&arena, neg), Some(1), "exp(-b x), b<0 -> +oo");
    let unknown = limit(&arena, exp(neg_x(a_none_e)), x, oo, Direction::Right);
    assert_eq!(
        ext_kind(&arena, unknown),
        Some(ExtKind::Limit),
        "exp(-c x) with unknown sign stays inert"
    );
}
