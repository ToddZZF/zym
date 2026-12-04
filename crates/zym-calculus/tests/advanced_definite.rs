//! Batch I2 acceptance suite: advanced definite integrals.
//!
//! Each result is checked two ways:
//! 1. the symbolic closed form from `definite_integrate` is evaluated with the
//!    arbitrary-precision `evalf_mp` and compared to an independent
//!    double-exponential (tanh–sinh) quadrature of the integrand;
//! 2. divergence guards must return `Infinity`/`NegInfinity` or an inert node,
//!    never a finite value.

use zym_calculus::definite_integrate;
use zym_core::{Arena, ConstId, ExprId, ExtKind, FunKind, RegionKind, SymbolId};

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
        let arena = Arena::new(8);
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

    fn add(&self, xs: &[ExprId]) -> ExprId {
        self.arena.add(b(), xs)
    }

    fn mul(&self, xs: &[ExprId]) -> ExprId {
        self.arena.mul(b(), xs)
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

    fn fun(&self, f: FunKind, a: ExprId) -> ExprId {
        self.arena.fun(b(), f, &[a])
    }

    fn ln(&self, a: ExprId) -> ExprId {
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

    fn atan(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Atan, a)
    }

    fn sqrt(&self, a: ExprId) -> ExprId {
        self.fun(FunKind::Sqrt, a)
    }

    fn pi(&self) -> ExprId {
        self.arena.pi()
    }

    fn half_pi(&self) -> ExprId {
        self.mul(&[self.rat(1, 2), self.pi()])
    }

    #[allow(dead_code)]
    fn ln2(&self) -> ExprId {
        self.ln(self.int(2))
    }

    #[allow(dead_code)]
    fn zeta3(&self) -> ExprId {
        self.arena.intern_ext(
            b(),
            zym_core::ExtNode::new(ExtKind::Special, zym_core::SpecialId::Zeta as u16, 0, 0),
            &[self.int(3)],
        )
    }

    #[allow(dead_code)]
    fn euler_gamma(&self) -> ExprId {
        self.arena.const_in_region(b(), ConstId::EulerGamma)
    }

    #[allow(dead_code)]
    fn catalan(&self) -> ExprId {
        self.arena.const_in_region(b(), ConstId::Catalan)
    }

    fn inf(&self) -> ExprId {
        self.arena.const_in_region(b(), ConstId::Infinity)
    }

    fn neg_inf(&self) -> ExprId {
        self.arena.const_in_region(b(), ConstId::NegInfinity)
    }
}

#[allow(dead_code)]
fn eval_at(fx: &Fx, expr: ExprId, point: f64) -> f64 {
    let program = zym_jit::ir::compile(
        &fx.arena,
        &[fx.xe],
        &[expr],
        zym_jit::ir::CompileConfig::default(),
    )
    .expect("jit compile");
    let mut out = [0.0f64];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    zym_jit::interp::eval_scalar(&program, &[point], &mut out, &mut scratch).expect("jit eval");
    out[0]
}

fn eval_constant(fx: &Fx, expr: ExprId) -> f64 {
    let out = zym_core::evalf_mp(&fx.arena, b(), expr, 160, false);
    if let Some(v) = fx.arena.bigfloat_of(out) {
        return v.to_f64();
    }
    if let Some(c) = fx.arena.coeff_of(out) {
        if let Some(v) = c.as_small_int() {
            return v as f64;
        }
        if let Some((n, d)) = c.as_small_rat() {
            return n as f64 / d as f64;
        }
    }
    f64::NAN
}

#[derive(Clone, Copy)]
enum Domain {
    Finite,
    HalfLine,
    Line,
}

/// Double-exponential quadrature; 12+ digits for the smooth/log classes.
fn tanh_sinh(fx: &Fx, expr: ExprId, lo: f64, hi: f64, domain: Domain) -> f64 {
    let program = zym_jit::ir::compile(
        &fx.arena,
        &[fx.xe],
        &[expr],
        zym_jit::ir::CompileConfig::default(),
    )
    .expect("jit compile");
    let mut scratch = vec![0.0f64; program.scratch_len()];
    let mut val = [0.0f64];
    let eval = |x: f64, scratch: &mut Vec<f64>, val: &mut [f64; 1]| -> Option<f64> {
        if !x.is_finite() {
            return None;
        }
        if zym_jit::interp::eval_scalar(&program, &[x], val, scratch).is_err() {
            return None;
        }
        if val[0].is_finite() {
            Some(val[0])
        } else {
            None
        }
    };
    let h = 0.05f64;
    let tmax = 4.2f64;
    let pi = std::f64::consts::PI;
    let mut sum = 0.0;
    let mut t = -tmax;
    let mut n = 0usize;
    while t <= tmax + 1e-15 {
        let u = pi / 2.0 * t.sinh();
        let ch_t = t.cosh();
        let (x, w) = match domain {
            Domain::Finite => {
                let mid = 0.5 * (lo + hi);
                let half = 0.5 * (hi - lo);
                let th = u.tanh();
                let dth = 1.0 - th * th;
                (mid + half * th, half * (pi / 2.0) * ch_t * dth)
            }
            Domain::HalfLine => {
                let x = u.exp();
                (x, x * (pi / 2.0) * ch_t)
            }
            Domain::Line => (u.sinh(), (pi / 2.0) * ch_t * u.cosh()),
        };
        if let Some(f) = eval(x, &mut scratch, &mut val) {
            sum += f * w;
        }
        t += h;
        n += 1;
    }
    let _ = n;
    sum * h
}

fn check(
    fx: &Fx,
    name: &str,
    integrand: ExprId,
    lo: ExprId,
    hi: ExprId,
    domain: Domain,
    lo_f: f64,
    hi_f: f64,
    expected: f64,
) {
    let got = definite_integrate(&fx.arena, integrand, fx.x, lo, hi);
    assert!(
        fx.arena.ext_of(got).map(|e| e.kind) != Some(ExtKind::Integral),
        "{name}: returned the inert Integral node"
    );
    let sym = eval_constant(fx, got);
    let quad = tanh_sinh(fx, integrand, lo_f, hi_f, domain);
    assert!(
        (sym - expected).abs() <= 1e-9 * expected.abs().max(1.0),
        "{name}: symbolic {sym} vs expected {expected}"
    );
    assert!(
        (sym - quad).abs() <= 1e-9 * quad.abs().max(1.0),
        "{name}: symbolic {sym} vs tanh-sinh {quad}"
    );
}

/// Symbolic closed form vs the exact analytic value. Used for oscillatory
/// Fourier/sinc cases where a plain double-exponential rule aliases the phase.
fn check_exact(fx: &Fx, name: &str, integrand: ExprId, lo: ExprId, hi: ExprId, expected: f64) {
    let got = definite_integrate(&fx.arena, integrand, fx.x, lo, hi);
    assert!(
        fx.arena.ext_of(got).map(|e| e.kind) != Some(ExtKind::Integral),
        "{name}: returned the inert Integral node"
    );
    let sym = eval_constant(fx, got);
    assert!(
        (sym - expected).abs() <= 1e-10 * expected.abs().max(1.0),
        "{name}: symbolic {sym} vs expected {expected}"
    );
}

#[test]
fn i2_user_targets() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let half_pi = fx.half_pi();
    let pi = fx.pi();

    check(
        &fx,
        "int ln(sin x)",
        fx.ln(fx.sin(x)),
        zero,
        half_pi,
        Domain::Finite,
        0.0,
        std::f64::consts::FRAC_PI_2,
        -0.5 * std::f64::consts::PI * 2f64.ln(),
    );
    check(
        &fx,
        "1/2 int ln^2 x/(1-x)",
        fx.div(
            fx.pow(fx.ln(x), fx.int(2)),
            fx.mul(&[fx.int(2), fx.sub(&[one, x])]),
        ),
        zero,
        one,
        Domain::Finite,
        0.0,
        1.0,
        1.202056903159594,
    );
    let _ = pi;
}

#[test]
fn i2_symmetry_and_king() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let half_pi = fx.half_pi();
    let pi = fx.pi();
    let s3 = fx.pow(fx.sin(x), fx.int(3));
    let c3 = fx.pow(fx.cos(x), fx.int(3));
    check(
        &fx,
        "sin^3/(sin^3+cos^3)",
        fx.div(s3, fx.add(&[s3, c3])),
        zero,
        half_pi,
        Domain::Finite,
        0.0,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::FRAC_PI_4,
    );
    check(
        &fx,
        "ln(tan x)",
        fx.ln(fx.div(fx.sin(x), fx.cos(x))),
        zero,
        half_pi,
        Domain::Finite,
        0.0,
        std::f64::consts::FRAC_PI_2,
        0.0,
    );
    check(
        &fx,
        "x sin x/(1+cos^2 x)",
        fx.div(
            fx.mul(&[x, fx.sin(x)]),
            fx.add(&[one, fx.pow(fx.cos(x), fx.int(2))]),
        ),
        zero,
        pi,
        Domain::Finite,
        0.0,
        std::f64::consts::PI,
        std::f64::consts::PI.powi(2) / 4.0,
    );
    check(
        &fx,
        "ln(1+x)/(1+x^2)",
        fx.div(
            fx.ln(fx.add(&[one, x])),
            fx.add(&[one, fx.pow(x, fx.int(2))]),
        ),
        zero,
        one,
        Domain::Finite,
        0.0,
        1.0,
        std::f64::consts::PI / 8.0 * 2f64.ln(),
    );
    check(
        &fx,
        "ln x/(1+x^2) [0,oo]",
        fx.div(fx.ln(x), fx.add(&[one, fx.pow(x, fx.int(2))])),
        zero,
        fx.inf(),
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        0.0,
    );
    check(
        &fx,
        "ln x/(x^2+4)",
        fx.div(fx.ln(x), fx.add(&[fx.pow(x, fx.int(2)), fx.int(4)])),
        zero,
        fx.inf(),
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        std::f64::consts::PI * 2f64.ln() / 4.0,
    );
    check(
        &fx,
        "1/((1+x^2)(1+x^3))",
        fx.div(
            one,
            fx.mul(&[
                fx.add(&[one, fx.pow(x, fx.int(2))]),
                fx.add(&[one, fx.pow(x, fx.int(3))]),
            ]),
        ),
        zero,
        fx.inf(),
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        std::f64::consts::FRAC_PI_4,
    );
}

#[test]
fn i2_beta_gamma() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let half_pi = fx.half_pi();
    let pi = fx.pi();
    let inf = fx.inf();
    let pi2 = std::f64::consts::PI.powi(2);
    let pi3 = std::f64::consts::PI.powi(3);

    check(
        &fx,
        "(ln sin)^2 [0,pi/2]",
        fx.pow(fx.ln(fx.sin(x)), fx.int(2)),
        zero,
        half_pi,
        Domain::Finite,
        0.0,
        std::f64::consts::FRAC_PI_2,
        0.5 * std::f64::consts::PI * (2f64.ln().powi(2) + pi2 / 12.0),
    );
    check(
        &fx,
        "sin x ln(sin x)",
        fx.mul(&[fx.sin(x), fx.ln(fx.sin(x))]),
        zero,
        half_pi,
        Domain::Finite,
        0.0,
        std::f64::consts::FRAC_PI_2,
        2f64.ln() - 1.0,
    );
    check(
        &fx,
        "sin^4 cos^2",
        fx.mul(&[fx.pow(fx.sin(x), fx.int(4)), fx.pow(fx.cos(x), fx.int(2))]),
        zero,
        half_pi,
        Domain::Finite,
        0.0,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI / 32.0,
    );
    check(
        &fx,
        "e^{-x^2} [0,oo]",
        fx.exp(fx.arena.neg(b(), fx.pow(x, fx.int(2)))),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        std::f64::consts::PI.sqrt() / 2.0,
    );
    check(
        &fx,
        "e^{-x^2} full line",
        fx.exp(fx.arena.neg(b(), fx.pow(x, fx.int(2)))),
        fx.neg_inf(),
        inf,
        Domain::Line,
        f64::NEG_INFINITY,
        f64::INFINITY,
        std::f64::consts::PI.sqrt(),
    );
    check(
        &fx,
        "x^4 e^{-x^2}",
        fx.mul(&[
            fx.pow(x, fx.int(4)),
            fx.exp(fx.arena.neg(b(), fx.pow(x, fx.int(2)))),
        ]),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        3.0 * std::f64::consts::PI.sqrt() / 8.0,
    );
    check(
        &fx,
        "e^{-x} ln x",
        fx.mul(&[fx.exp(fx.arena.neg(b(), x)), fx.ln(x)]),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        -0.5772156649015329,
    );
    check(
        &fx,
        "e^{-x} ln^2 x",
        fx.mul(&[fx.exp(fx.arena.neg(b(), x)), fx.pow(fx.ln(x), fx.int(2))]),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        0.5772156649015329f64.powi(2) + pi2 / 6.0,
    );
    check(
        &fx,
        "sqrt x/(1+x)^2",
        fx.div(fx.sqrt(x), fx.pow(fx.add(&[one, x]), fx.int(2))),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        std::f64::consts::PI / 2.0,
    );
    check(
        &fx,
        "(ln x)^2/(1+x^2)",
        fx.div(
            fx.pow(fx.ln(x), fx.int(2)),
            fx.add(&[one, fx.pow(x, fx.int(2))]),
        ),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        pi3 / 8.0,
    );
    check(
        &fx,
        "ln x/(1+x^3)",
        fx.div(fx.ln(x), fx.add(&[one, fx.pow(x, fx.int(3))])),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        -2.0 * pi2 / 27.0,
    );
    let _ = pi;
}

#[test]
fn i2_series_euler() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let inf = fx.inf();
    let pi2 = std::f64::consts::PI.powi(2);
    let pi4 = std::f64::consts::PI.powi(4);
    let z3 = 1.2020569031595942854;

    let cases: Vec<(&str, ExprId, f64)> = vec![
        (
            "ln x/(1-x)",
            fx.div(fx.ln(x), fx.sub(&[one, x])),
            -pi2 / 6.0,
        ),
        (
            "ln x/(1+x)",
            fx.div(fx.ln(x), fx.add(&[one, x])),
            -pi2 / 12.0,
        ),
        (
            "(ln x)^2/(1+x)",
            fx.div(fx.pow(fx.ln(x), fx.int(2)), fx.add(&[one, x])),
            1.5 * z3,
        ),
        (
            "(ln x)^3/(1-x)",
            fx.div(fx.pow(fx.ln(x), fx.int(3)), fx.sub(&[one, x])),
            -pi4 / 15.0,
        ),
        (
            "ln x/(1+x^2)",
            fx.div(fx.ln(x), fx.add(&[one, fx.pow(x, fx.int(2))])),
            -0.91596559417721901505,
        ),
        (
            "(ln x)^2/(1+x^2)",
            fx.div(
                fx.pow(fx.ln(x), fx.int(2)),
                fx.add(&[one, fx.pow(x, fx.int(2))]),
            ),
            std::f64::consts::PI.powi(3) / 16.0,
        ),
        ("atan x/x", fx.div(fx.atan(x), x), 0.91596559417721901505),
        ("ln(1-x)/x", fx.div(fx.ln(fx.sub(&[one, x])), x), -pi2 / 6.0),
        ("ln(1+x)/x", fx.div(fx.ln(fx.add(&[one, x])), x), pi2 / 12.0),
        (
            "ln x ln(1-x)/x",
            fx.div(fx.mul(&[fx.ln(x), fx.ln(fx.sub(&[one, x]))]), x),
            z3,
        ),
        (
            "ln^2(1-x)/x",
            fx.div(fx.pow(fx.ln(fx.sub(&[one, x])), fx.int(2)), x),
            2.0 * z3,
        ),
        (
            "ln^2 x ln(1-x)/x",
            fx.div(
                fx.mul(&[fx.pow(fx.ln(x), fx.int(2)), fx.ln(fx.sub(&[one, x]))]),
                x,
            ),
            -pi4 / 45.0,
        ),
        (
            "ln x ln^2(1-x)/x",
            fx.div(
                fx.mul(&[fx.ln(x), fx.pow(fx.ln(fx.sub(&[one, x])), fx.int(2))]),
                x,
            ),
            -pi4 / 180.0,
        ),
        (
            "ln(1-x) ln(1+x)/x",
            fx.div(
                fx.mul(&[fx.ln(fx.sub(&[one, x])), fx.ln(fx.add(&[one, x]))]),
                x,
            ),
            -5.0 * z3 / 8.0,
        ),
    ];
    for (name, f, want) in cases {
        check(&fx, name, f, zero, one, Domain::Finite, 0.0, 1.0, want);
    }
    let bose: Vec<(&str, ExprId, f64)> = vec![
        (
            "x^3/(e^x-1)",
            fx.div(fx.pow(x, fx.int(3)), fx.sub(&[fx.exp(x), one])),
            pi4 / 15.0,
        ),
        (
            "x^2/(e^x-1)",
            fx.div(fx.pow(x, fx.int(2)), fx.sub(&[fx.exp(x), one])),
            2.0 * z3,
        ),
        (
            "x/(e^x+1)",
            fx.div(x, fx.add(&[fx.exp(x), one])),
            pi2 / 12.0,
        ),
        (
            "x^2/(e^x+1)",
            fx.div(fx.pow(x, fx.int(2)), fx.add(&[fx.exp(x), one])),
            1.5 * z3,
        ),
    ];
    for (name, f, want) in bose {
        check(
            &fx,
            name,
            f,
            zero,
            inf,
            Domain::HalfLine,
            0.0,
            f64::INFINITY,
            want,
        );
    }
}

#[test]
fn i2_contour_sinc_frullani() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let inf = fx.inf();
    let cases: Vec<(&str, ExprId, f64)> = vec![
        (
            "cos(2x)/(x^2+9)",
            fx.div(
                fx.cos(fx.mul(&[fx.int(2), x])),
                fx.add(&[fx.pow(x, fx.int(2)), fx.int(9)]),
            ),
            std::f64::consts::PI / 6.0 * (-6f64).exp(),
        ),
        (
            "x sin(2x)/(x^2+9)",
            fx.div(
                fx.mul(&[x, fx.sin(fx.mul(&[fx.int(2), x]))]),
                fx.add(&[fx.pow(x, fx.int(2)), fx.int(9)]),
            ),
            std::f64::consts::PI / 2.0 * (-6f64).exp(),
        ),
        (
            "cos x/(x^2+1)^2",
            fx.div(
                fx.cos(x),
                fx.pow(fx.add(&[fx.pow(x, fx.int(2)), one]), fx.int(2)),
            ),
            std::f64::consts::PI / (2.0 * std::f64::consts::E),
        ),
        (
            "sin(3x)/x",
            fx.div(fx.sin(fx.mul(&[fx.int(3), x])), x),
            std::f64::consts::PI / 2.0,
        ),
        (
            "sin^2(2x)/x^2",
            fx.div(
                fx.pow(fx.sin(fx.mul(&[fx.int(2), x])), fx.int(2)),
                fx.pow(x, fx.int(2)),
            ),
            std::f64::consts::PI,
        ),
        (
            "(e^{-2x}-e^{-5x})/x",
            fx.div(
                fx.add(&[
                    fx.exp(fx.arena.neg(b(), fx.mul(&[fx.int(2), x]))),
                    fx.arena
                        .neg(b(), fx.exp(fx.arena.neg(b(), fx.mul(&[fx.int(5), x])))),
                ]),
                x,
            ),
            (5.0f64 / 2.0).ln(),
        ),
        (
            "(atan(3x)-atan x)/x",
            fx.div(
                fx.add(&[
                    fx.atan(fx.mul(&[fx.int(3), x])),
                    fx.arena.neg(b(), fx.atan(x)),
                ]),
                x,
            ),
            std::f64::consts::PI / 2.0 * 3f64.ln(),
        ),
    ];
    for (name, f, want) in cases {
        check_exact(&fx, name, f, zero, inf, want);
    }
}

#[test]
fn i2_parametric_gaussian() {
    use zym_core::Assumptions;
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let a_pos = fx.arena.symbol_with_assumptions("a", Assumptions::POSITIVE);
    let a = fx.arena.intern_sym(b(), a_pos);
    let f = fx.exp(fx.arena.neg(b(), fx.mul(&[a, fx.pow(x, fx.int(2))])));
    let got = definite_integrate(&fx.arena, f, fx.x, fx.neg_inf(), fx.inf());
    assert!(
        fx.arena.ext_of(got).map(|e| e.kind) != Some(ExtKind::Integral),
        "assumed-positive Gaussian must close"
    );
    // Substitute a = 1 for the numerical check: sqrt(pi).
    let at_one = zym_rules::subs(&fx.arena, got, &[(a_pos, one)]);
    let val = eval_constant(&fx, at_one);
    assert!(
        (val - std::f64::consts::PI.sqrt()).abs() < 1e-10,
        "Gaussian value {val}"
    );

    // Without the positivity assumption the engine stays honest.
    let a_free = fx.arena.symbol("b");
    let b_sym = fx.arena.intern_sym(b(), a_free);
    let f2 = fx.exp(fx.arena.neg(b(), fx.mul(&[b_sym, fx.pow(x, fx.int(2))])));
    let got2 = definite_integrate(&fx.arena, f2, fx.x, fx.neg_inf(), fx.inf());
    let inert = fx.arena.ext_of(got2).map(|e| e.kind) == Some(ExtKind::Integral);
    assert!(inert, "unassumed sign must stay inert");
}

#[test]
fn i2_divergence_and_honesty() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let inf = fx.inf();
    let cases: Vec<(&str, ExprId, ExprId, ExprId)> = vec![
        ("1/(1-x)", fx.div(one, fx.sub(&[one, x])), zero, one),
        ("1/x", fx.div(one, x), zero, inf),
        (
            "1/x^2 [-1,1]",
            fx.div(one, fx.pow(x, fx.int(2))),
            fx.int(-1),
            one,
        ),
        ("ln x/x", fx.div(fx.ln(x), x), zero, one),
        (
            "1/(e^x-1)",
            fx.div(one, fx.sub(&[fx.exp(x), one])),
            zero,
            inf,
        ),
        (
            "exp(-x^2) on [0,1]",
            fx.exp(fx.arena.neg(b(), fx.pow(x, fx.int(2)))),
            zero,
            one,
        ),
        ("x^x on [0,1]", fx.pow(x, x), zero, one),
    ];
    for (name, f, lo, hi) in cases {
        let got = definite_integrate(&fx.arena, f, fx.x, lo, hi);
        let inert = fx.arena.ext_of(got).map(|e| e.kind) == Some(ExtKind::Integral);
        let inf_sign = match fx.arena.const_id(got) {
            Some(ConstId::Infinity) => Some(1),
            Some(ConstId::NegInfinity) => Some(-1),
            _ => None,
        };
        assert!(inert || inf_sign.is_some(), "{name}: bogus finite result");
    }
}

#[test]
fn i2_zero_leak_audit() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let half_pi = fx.half_pi();
    let inf = fx.inf();
    let corpus: Vec<(ExprId, ExprId, ExprId)> = vec![
        (fx.ln(fx.sin(x)), zero, half_pi),
        (
            fx.div(
                fx.pow(fx.ln(x), fx.int(2)),
                fx.mul(&[fx.int(2), fx.sub(&[one, x])]),
            ),
            zero,
            one,
        ),
        (
            fx.div(fx.ln(x), fx.add(&[one, fx.pow(x, fx.int(2))])),
            zero,
            inf,
        ),
        (fx.div(fx.sin(fx.mul(&[fx.int(3), x])), x), zero, inf),
    ];
    let base_big = fx.arena.base_big.len();
    let symbols = fx.arena.symbols.len();
    for i in 0..200i64 {
        let (f, lo, hi) = corpus[(i as usize) % corpus.len()];
        std::hint::black_box(definite_integrate(&fx.arena, f, fx.x, lo, hi));
    }
    assert_eq!(fx.arena.scratch_node_count(), 0);
    assert_eq!(fx.arena.scratch_ext_count(), 0);
    assert_eq!(fx.arena.base_big.len(), base_big);
    assert_eq!(fx.arena.symbols.len(), symbols);
}
