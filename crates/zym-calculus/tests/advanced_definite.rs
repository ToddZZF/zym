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

fn tanh_sinh(fx: &Fx, expr: ExprId, lo: f64, hi: f64, domain: Domain) -> f64 {
    tanh_sinh_h(fx, expr, lo, hi, domain, 0.05, 4.2)
}

/// Double-exponential quadrature; 12+ digits for the smooth/log classes.
fn tanh_sinh_h(fx: &Fx, expr: ExprId, lo: f64, hi: f64, domain: Domain, h: f64, tmax: f64) -> f64 {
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
    // Conservative linearity: a convergent sum may be split termwise.
    check(
        &fx,
        "linear split x + x^2",
        fx.add(&[x, fx.pow(x, fx.int(2))]),
        zero,
        one,
        Domain::Finite,
        0.0,
        1.0,
        5.0 / 6.0,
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
        "Type-I beta x^2(1-x)",
        fx.mul(&[fx.pow(x, fx.int(2)), fx.sub(&[one, x])]),
        zero,
        one,
        Domain::Finite,
        0.0,
        1.0,
        1.0 / 12.0,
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

#[derive(Clone, Copy)]
struct Cx {
    re: f64,
    im: f64,
}

impl Cx {
    fn add(self, o: Cx) -> Cx {
        Cx {
            re: self.re + o.re,
            im: self.im + o.im,
        }
    }
    fn mul(self, o: Cx) -> Cx {
        Cx {
            re: self.re * o.re - self.im * o.im,
            im: self.re * o.im + self.im * o.re,
        }
    }
}

/// Cosine/sine tail `int_L^oo g(x) cos/sin(w x) dx` by repeated integration
/// by parts at the finite endpoint (the amplitude series is asymptotic and
/// accurate to f64 noise once `w L` is moderately large).
fn fourier_tail(fx: &Fx, g: ExprId, omega: f64, l: f64, cosine: bool) -> f64 {
    let mut d = g;
    let mut sum = Cx { re: 0.0, im: 0.0 };
    let mut power = Cx {
        re: 0.0,
        im: -1.0 / omega,
    }; // 1/(i w)
    let inv = power;
    let mut prev = f64::INFINITY;
    for n in 0..=80usize {
        let dn = eval_at(fx, d, l);
        if !dn.is_finite() {
            break;
        }
        let sign = if n % 2 == 0 { -1.0 } else { 1.0 };
        let term = Cx {
            re: sign * dn * power.re,
            im: sign * dn * power.im,
        };
        let mag = term.re.hypot(term.im);
        sum = sum.add(term);
        if n > 6 && mag > prev {
            break;
        }
        prev = mag;
        power = power.mul(inv);
        if n < 80 {
            d = zym_rules::diff(&fx.arena, d, fx.x);
        }
    }
    let phase = Cx {
        re: (omega * l).cos(),
        im: (omega * l).sin(),
    };
    let total = sum.mul(phase);
    if cosine {
        total.re
    } else {
        total.im
    }
}

/// `int_0^oo g(x) cos(w x) dx` (finite double-exponential part + tail).
fn fourier_quad(fx: &Fx, integrand: ExprId, g: ExprId, omega: f64, cosine: bool) -> f64 {
    let l = 25.0;
    let finite = tanh_sinh_h(fx, integrand, 0.0, l, Domain::Finite, 0.006, 4.8);
    finite + fourier_tail(fx, g, omega, l, cosine)
}

/// Full-line oscillatory integral from the two half-line finite DE parts and
/// their asymptotic tails. `neg` is the integrand transformed by `x -> -x`.
fn full_line_fourier_quad(
    fx: &Fx,
    pos: ExprId,
    neg: ExprId,
    g_pos: ExprId,
    g_neg: ExprId,
    omega: f64,
    cosine: bool,
) -> f64 {
    let l = 25.0;
    let fp = tanh_sinh_h(fx, pos, 0.0, l, Domain::Finite, 0.006, 4.8);
    let fn_ = tanh_sinh_h(fx, neg, 0.0, l, Domain::Finite, 0.006, 4.8);
    let tp = fourier_tail(fx, g_pos, omega, l, cosine);
    let tn = fourier_tail(fx, g_neg, omega, l, cosine);
    // sin(-w u) = -sin(w u), while fourier_tail always uses +sin.
    if cosine {
        fp + fn_ + tp + tn
    } else {
        fp + fn_ + tp - tn
    }
}

/// `int_0^oo sin^2(w x)/x^2 dx`.
fn sinc2_quad(fx: &Fx, integrand: ExprId, omega: f64) -> f64 {
    let l = 25.0;
    let finite = tanh_sinh_h(fx, integrand, 0.0, l, Domain::Finite, 0.006, 4.8);
    let a = 2.0 * omega;
    let g = fx.div(fx.int(1), fx.pow(fx.xe, fx.int(2)));
    let cos_tail = fourier_tail(fx, g, a, l, true);
    finite + 0.5 / l - 0.5 * cos_tail
}

fn check_osc(fx: &Fx, name: &str, integrand: ExprId, quad: f64, expected: f64) {
    let got = definite_integrate(&fx.arena, integrand, fx.x, fx.int(0), fx.inf());
    assert!(
        fx.arena.ext_of(got).map(|e| e.kind) != Some(ExtKind::Integral),
        "{name}: inert"
    );
    let sym = eval_constant(fx, got);
    assert!(
        (sym - expected).abs() <= 1e-10 * expected.abs().max(1.0),
        "{name}: symbolic {sym} vs expected {expected}"
    );
    assert!(
        (sym - quad).abs() <= 1e-10 * quad.abs().max(1.0),
        "{name}: symbolic {sym} vs oscillatory quadrature {quad}"
    );
}

fn check_full_osc(
    fx: &Fx,
    name: &str,
    pos: ExprId,
    g_pos: ExprId,
    omega: f64,
    cosine: bool,
    expected: f64,
) {
    let neg_x = fx.arena.neg(b(), fx.xe);
    let neg = zym_rules::subs(&fx.arena, pos, &[(fx.x, neg_x)]);
    let g_neg = zym_rules::subs(&fx.arena, g_pos, &[(fx.x, neg_x)]);
    let quad = full_line_fourier_quad(fx, pos, neg, g_pos, g_neg, omega, cosine);
    let got = definite_integrate(&fx.arena, pos, fx.x, fx.neg_inf(), fx.inf());
    assert!(
        fx.arena.ext_of(got).map(|e| e.kind) != Some(ExtKind::Integral),
        "{name}: inert"
    );
    let sym = eval_constant(fx, got);
    assert!(
        (sym - expected).abs() <= 1e-10 * expected.abs().max(1.0),
        "{name}: symbolic {sym} vs expected {expected}"
    );
    assert!(
        (sym - quad).abs() <= 1e-10 * quad.abs().max(1.0),
        "{name}: symbolic {sym} vs oscillatory quadrature {quad}"
    );
}

#[test]
fn i2_contour_sinc_frullani() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let zero = fx.int(0);
    let inf = fx.inf();
    let x2 = fx.pow(x, fx.int(2));
    // Fourier-rational cases: finite DE + exact asymptotic tail.
    let cos_case = fx.div(fx.cos(fx.mul(&[fx.int(2), x])), fx.add(&[x2, fx.int(9)]));
    let g = fx.div(one, fx.add(&[x2, fx.int(9)]));
    let quad = fourier_quad(&fx, cos_case, g, 2.0, true);
    check_osc(
        &fx,
        "cos(2x)/(x^2+9)",
        cos_case,
        quad,
        std::f64::consts::PI / 6.0 * (-6f64).exp(),
    );
    let sin_case = fx.div(
        fx.mul(&[x, fx.sin(fx.mul(&[fx.int(2), x]))]),
        fx.add(&[x2, fx.int(9)]),
    );
    let g = fx.div(x, fx.add(&[x2, fx.int(9)]));
    let quad = fourier_quad(&fx, sin_case, g, 2.0, false);
    check_osc(
        &fx,
        "x sin(2x)/(x^2+9)",
        sin_case,
        quad,
        std::f64::consts::PI / 2.0 * (-6f64).exp(),
    );
    let cos_sq = fx.div(fx.cos(x), fx.pow(fx.add(&[x2, one]), fx.int(2)));
    let g = fx.div(one, fx.pow(fx.add(&[x2, one]), fx.int(2)));
    let quad = fourier_quad(&fx, cos_sq, g, 1.0, true);
    check_osc(
        &fx,
        "cos x/(x^2+1)^2",
        cos_sq,
        quad,
        std::f64::consts::PI / (2.0 * std::f64::consts::E),
    );
    let sinc = fx.div(fx.sin(fx.mul(&[fx.int(3), x])), x);
    let g = fx.div(one, x);
    let quad = fourier_quad(&fx, sinc, g, 3.0, false);
    check_osc(&fx, "sin(3x)/x", sinc, quad, std::f64::consts::PI / 2.0);
    let sinc2 = fx.div(
        fx.pow(fx.sin(fx.mul(&[fx.int(2), x])), fx.int(2)),
        fx.pow(x, fx.int(2)),
    );
    let quad = sinc2_quad(&fx, sinc2, 2.0);
    check_osc(&fx, "sin^2(2x)/x^2", sinc2, quad, std::f64::consts::PI);

    // Frullani (non-oscillatory after the difference) via tanh-sinh.
    check(
        &fx,
        "(e^{-2x}-e^{-5x})/x",
        fx.div(
            fx.add(&[
                fx.exp(fx.arena.neg(b(), fx.mul(&[fx.int(2), x]))),
                fx.arena
                    .neg(b(), fx.exp(fx.arena.neg(b(), fx.mul(&[fx.int(5), x])))),
            ]),
            x,
        ),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        (5.0 / 2.0_f64).ln(),
    );
    check(
        &fx,
        "(atan(3x)-atan x)/x",
        fx.div(
            fx.add(&[
                fx.atan(fx.mul(&[fx.int(3), x])),
                fx.arena.neg(b(), fx.atan(x)),
            ]),
            x,
        ),
        zero,
        inf,
        Domain::HalfLine,
        0.0,
        f64::INFINITY,
        std::f64::consts::PI / 2.0 * 3f64.ln(),
    );
}

#[test]
fn i2_contour_general_residue() {
    let fx = Fx::new();
    let x = fx.xe;
    let one = fx.int(1);
    let two = fx.int(2);
    let x2 = fx.pow(x, fx.int(2));

    // Shifted non-even real quadratic, full line.
    let den = fx.add(&[x2, fx.mul(&[two, x]), fx.int(5)]);
    let f = fx.div(fx.cos(fx.mul(&[two, x])), den);
    let g = fx.div(one, den);
    check_full_osc(
        &fx,
        "cos(2x)/(x^2+2x+5) full line",
        f,
        g,
        2.0,
        true,
        std::f64::consts::FRAC_PI_2 * (-4f64).exp() * 2f64.cos(),
    );
    let f = fx.div(fx.mul(&[x, fx.sin(fx.mul(&[two, x]))]), den);
    let g = fx.div(x, den);
    check_full_osc(
        &fx,
        "x sin(2x)/(x^2+2x+5) full line",
        f,
        g,
        2.0,
        false,
        std::f64::consts::PI * (-4f64).exp() * (2f64.cos() + 0.5 * 2f64.sin()),
    );
    let den2 = fx.pow(den, fx.int(2));
    let f = fx.div(fx.cos(fx.mul(&[two, x])), den2);
    let g = fx.div(one, den2);
    check_full_osc(
        &fx,
        "cos(2x)/(x^2+2x+5)^2 full line",
        f,
        g,
        2.0,
        true,
        5.0 * std::f64::consts::PI / 16.0 * (-4f64).exp() * 2f64.cos(),
    );

    // Product of two distinct quadratics.
    let den = fx.mul(&[fx.add(&[x2, one]), fx.add(&[x2, fx.int(4)])]);
    let f = fx.div(fx.cos(fx.mul(&[fx.int(3), x])), den);
    let g = fx.div(one, den);
    check_full_osc(
        &fx,
        "cos(3x)/((x^2+1)(x^2+4)) full line",
        f,
        g,
        3.0,
        true,
        std::f64::consts::PI / 3.0 * ((-3f64).exp() - 0.5 * (-6f64).exp()),
    );

    // Order-3 pole.
    let den = fx.pow(fx.add(&[x2, one]), fx.int(3));
    let f = fx.div(fx.cos(fx.mul(&[two, x])), den);
    let g = fx.div(one, den);
    check_full_osc(
        &fx,
        "cos(2x)/(x^2+1)^3 full line",
        f,
        g,
        2.0,
        true,
        13.0 * std::f64::consts::PI / 8.0 * (-2f64).exp(),
    );

    // Odd numerator times sine: the exponential derivative term contributes.
    let den = fx.pow(fx.add(&[x2, one]), fx.int(2));
    let f = fx.div(fx.mul(&[x, fx.sin(fx.mul(&[two, x]))]), den);
    let g = fx.div(x, den);
    check_full_osc(
        &fx,
        "x sin(2x)/(x^2+1)^2 full line",
        f,
        g,
        2.0,
        false,
        std::f64::consts::PI * (-2f64).exp(),
    );

    // Non-monic quadratic: rational unit and leading coefficient scaling.
    let den = fx.add(&[fx.mul(&[two, x2]), fx.mul(&[two, x]), fx.int(4)]);
    let f = fx.div(fx.cos(fx.mul(&[two, x])), den);
    let g = fx.div(one, den);
    check_full_osc(
        &fx,
        "cos(2x)/(2x^2+2x+4) full line",
        f,
        g,
        2.0,
        true,
        std::f64::consts::PI / 7f64.sqrt() * (-7f64.sqrt()).exp() * 1f64.cos(),
    );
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
    let x2 = fx.pow(x, fx.int(2));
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
        (
            "cos x/(x^2-1) real pole",
            fx.div(fx.cos(x), fx.sub(&[x2, one])),
            fx.neg_inf(),
            inf,
        ),
        (
            "cos x/(x^2+1)^4 order 4",
            fx.div(fx.cos(x), fx.pow(fx.add(&[x2, one]), fx.int(4))),
            fx.neg_inf(),
            inf,
        ),
        (
            "1 + 1/(1-x) divergent sum",
            fx.add(&[one, fx.div(one, fx.sub(&[one, x]))]),
            zero,
            one,
        ),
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
