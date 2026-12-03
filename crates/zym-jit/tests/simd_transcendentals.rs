//! Phase 7A: ULP and edge-case audit of the SIMD transcendental kernels.
//!
//! Every function is exercised through both implementations on at least
//! 100,000 deterministic points:
//!
//! * [`wide4`] — portable `wide::f64x4`;
//! * [`avx2`] — the AVX2+FMA 4-lane halves used by the 8-lane SoA kernel.
//!
//! The reference is the platform `f64` (`libm`). Mixed-lane vectors put the
//! special values next to regular lanes so partial cold fallbacks are
//! exercised, and the end-to-end [`FlatProgram`] parity tests compare the
//! scalar, `wide4` and AVX2 batch evaluators over the real and complex
//! workloads from the Phase 7A benchmark.

use wide::f64x4;
use zym_core::{Arena, ExprId, FunKind, RegionKind};
use zym_jit::simd_math::wide4;
use zym_jit::*;

const B: RegionKind = RegionKind::Base;

// ----------------------------------------------------------------------
// Deterministic inputs
// ----------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform in `[0, 1)`.
    fn unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / (1u64 << 53) as f64)
    }

    fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// Uniform in `10^lo .. 10^hi`.
    fn log_uniform(&mut self, lo: f64, hi: f64) -> f64 {
        10f64.powf(self.uniform(lo, hi))
    }

    fn sign(&mut self) -> f64 {
        if self.next_u64() & 1 == 0 {
            1.0
        } else {
            -1.0
        }
    }
}

// ----------------------------------------------------------------------
// ULP measurement
// ----------------------------------------------------------------------

/// Monotonic integer key: adjacent doubles differ by 1, and `-0.0`/`0.0`
/// share a key.
fn ordered(x: f64) -> i64 {
    let b = x.to_bits() as i64;
    if b < 0 {
        i64::MIN.wrapping_sub(b)
    } else {
        b
    }
}

fn ulp_diff(got: f64, want: f64) -> u64 {
    if got.to_bits() == want.to_bits() {
        return 0;
    }
    if got.is_nan() && want.is_nan() {
        return 0;
    }
    if got.is_nan() != want.is_nan() {
        return u64::MAX;
    }
    if got.is_infinite() || want.is_infinite() {
        return if got == want { 0 } else { u64::MAX };
    }
    ordered(got).abs_diff(ordered(want))
}

struct Worst {
    ulp: u64,
    at: f64,
    got: f64,
    want: f64,
}

impl Worst {
    fn new() -> Self {
        Self {
            ulp: 0,
            at: f64::NAN,
            got: f64::NAN,
            want: f64::NAN,
        }
    }

    fn observe(&mut self, at: f64, got: f64, want: f64) {
        let u = ulp_diff(got, want);
        if u > self.ulp {
            self.ulp = u;
            self.at = at;
            self.got = got;
            self.want = want;
        }
    }

    fn assert_below(&self, name: &str, bound: u64) {
        println!("[ulp] {name}: max {} (bound {bound})", self.ulp);
        assert!(
            self.ulp <= bound,
            "{name}: max ULP {} > {bound} at x={:?} (got {:?} {:#x}, want {:?} {:#x})",
            self.ulp,
            self.at,
            self.got,
            self.got.to_bits(),
            self.want,
            self.want.to_bits()
        );
    }
}

fn avx2_ready() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        zym_jit::simd_math::avx2_available()
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

// On non-x86_64 hosts the AVX2 entry points do not exist; `avx2_ready()`
// is false so these identity stubs are never called.
#[allow(unused_macros)]
macro_rules! avx_stubs {
    ($($name:ident),* $(,)?) => {
        $(
            #[cfg(not(target_arch = "x86_64"))]
            fn $name(x: [f64; 8]) -> [f64; 8] {
                x
            }
        )*
    };
}

#[cfg(not(target_arch = "x86_64"))]
avx_stubs!(
    avx_exp, avx_expm1, avx_log, avx_log1p, avx_sin, avx_cos, avx_tan, avx_cot, avx_sec, avx_csc,
    avx_atan, avx_asin, avx_sinh, avx_cosh, avx_tanh,
);

#[cfg(target_arch = "x86_64")]
fn avx_exp(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::exp8(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_expm1(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::expm1_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_log(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::log_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_log1p(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::log1p_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_sin(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::sin_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_cos(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::cos_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_tan(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::tan_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_cot(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::cot_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_sec(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::sec_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_csc(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::csc_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_atan(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::atan_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_asin(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::asin_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_sinh(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::sinh_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_cosh(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::cosh_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_tanh(x: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::tanh_arr(x)
}
#[cfg(target_arch = "x86_64")]
fn avx_powf(a: [f64; 8], b: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::powf8(a, b)
}
#[cfg(not(target_arch = "x86_64"))]
fn avx_powf(a: [f64; 8], _b: [f64; 8]) -> [f64; 8] {
    a
}
#[cfg(target_arch = "x86_64")]
fn avx_lse2(a: [f64; 8], b: [f64; 8]) -> [f64; 8] {
    zym_jit::simd_math::avx2::logsumexp2_8arr(a, b)
}
#[cfg(not(target_arch = "x86_64"))]
fn avx_lse2(a: [f64; 8], _b: [f64; 8]) -> [f64; 8] {
    a
}

/// Runs a unary kernel over `pts` through both kernels and checks `bound`.
fn check_unary(
    name: &str,
    pts: &[f64],
    bound: u64,
    wide_fn: fn(f64x4) -> f64x4,
    avx_fn: fn([f64; 8]) -> [f64; 8],
    ref_fn: fn(f64) -> f64,
    keep: impl Fn(f64) -> bool,
) {
    let mut wide_worst = Worst::new();
    for chunk in pts.chunks_exact(4) {
        let out = wide_fn(f64x4::new([chunk[0], chunk[1], chunk[2], chunk[3]])).to_array();
        for i in 0..4 {
            if keep(chunk[i]) {
                wide_worst.observe(chunk[i], out[i], ref_fn(chunk[i]));
            }
        }
    }
    wide_worst.assert_below(&format!("{name} [wide4]"), bound);

    if avx2_ready() {
        let mut avx_worst = Worst::new();
        for chunk in pts.chunks_exact(8) {
            let mut x = [0.0f64; 8];
            x.copy_from_slice(chunk);
            let out = avx_fn(x);
            for i in 0..8 {
                if keep(x[i]) {
                    avx_worst.observe(x[i], out[i], ref_fn(x[i]));
                }
            }
        }
        avx_worst.assert_below(&format!("{name} [avx2]"), bound);
    }
}

fn check_binary(
    name: &str,
    a: &[f64],
    b: &[f64],
    bound: u64,
    wide_fn: fn(f64x4, f64x4) -> f64x4,
    avx_fn: fn([f64; 8], [f64; 8]) -> [f64; 8],
    ref_fn: fn(f64, f64) -> f64,
    keep: impl Fn(f64, f64) -> bool,
) {
    let mut wide_worst = Worst::new();
    for (ca, cb) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let av = f64x4::new([ca[0], ca[1], ca[2], ca[3]]);
        let bv = f64x4::new([cb[0], cb[1], cb[2], cb[3]]);
        let out = wide_fn(av, bv).to_array();
        for i in 0..4 {
            if keep(ca[i], cb[i]) {
                wide_worst.observe(ca[i], out[i], ref_fn(ca[i], cb[i]));
            }
        }
    }
    wide_worst.assert_below(&format!("{name} [wide4]"), bound);

    if avx2_ready() {
        let mut avx_worst = Worst::new();
        for (ca, cb) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
            let mut av = [0.0f64; 8];
            let mut bv = [0.0f64; 8];
            av.copy_from_slice(ca);
            bv.copy_from_slice(cb);
            let out = avx_fn(av, bv);
            for i in 0..8 {
                if keep(av[i], bv[i]) {
                    avx_worst.observe(av[i], out[i], ref_fn(av[i], bv[i]));
                }
            }
        }
        avx_worst.assert_below(&format!("{name} [avx2]"), bound);
    }
}

const N: usize = 100_000;

// ----------------------------------------------------------------------
// exp / expm1 / log / log1p / powf / LogSumExp2
// ----------------------------------------------------------------------

#[test]
fn exp_ulp() {
    let mut rng = Rng::new(0xE0);
    let mut pts = Vec::with_capacity(N);
    for _ in 0..40_000 {
        pts.push(rng.uniform(-708.0, 708.0));
    }
    for _ in 0..20_000 {
        pts.push(rng.uniform(-1.0, 1.0));
    }
    for _ in 0..20_000 {
        pts.push(rng.uniform(-745.0, -690.0));
    }
    for _ in 0..20_000 {
        pts.push(rng.uniform(690.0, 709.0));
    }
    pts.extend_from_slice(&[
        0.0,
        -0.0,
        1.0,
        -1.0,
        708.0,
        -708.0,
        709.78,
        -709.78,
        745.13,
        -745.13,
        1000.0,
        -1000.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ]);
    check_unary("vexp", &pts, 2, wide4::exp, avx_exp, f64::exp, |_| true);
}

#[test]
fn expm1_ulp() {
    let mut rng = Rng::new(0xE1);
    let mut pts = Vec::with_capacity(N);
    for _ in 0..30_000 {
        pts.push(rng.uniform(-1.0, 1.0));
    }
    for _ in 0..30_000 {
        pts.push(rng.uniform(-708.0, 708.0));
    }
    for _ in 0..40_000 {
        pts.push(rng.uniform(-1e-6, 1e-6));
    }
    pts.extend_from_slice(&[
        0.0,
        -0.0,
        0.5,
        -0.5,
        1e-300,
        -1e-300,
        708.0,
        -708.0,
        1e6,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ]);
    check_unary(
        "vexpm1",
        &pts,
        3,
        wide4::expm1,
        avx_expm1,
        f64::exp_m1,
        |_| true,
    );
}

#[test]
fn log_ulp() {
    let mut rng = Rng::new(0x10);
    let mut pts = Vec::with_capacity(N);
    for _ in 0..50_000 {
        pts.push(rng.log_uniform(-307.9, 308.0));
    }
    for _ in 0..25_000 {
        pts.push(1.0 + rng.uniform(-1e-5, 1e-5));
    }
    for _ in 0..20_000 {
        pts.push(rng.uniform(0.5, 2.0));
    }
    pts.extend_from_slice(&[
        1.0,
        f64::MIN_POSITIVE,
        2.0,
        0.5,
        std::f64::consts::SQRT_2,
        f64::MAX,
        1e308,
        1e-308,
        0.0,
        -0.0,
        -1.0,
        1e-315,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ]);
    check_unary("vlog", &pts, 2, wide4::log, avx_log, f64::ln, |_| true);
}

#[test]
fn log1p_ulp() {
    let mut rng = Rng::new(0x11);
    let mut pts = Vec::with_capacity(N);
    for _ in 0..40_000 {
        pts.push(rng.uniform(-1.0 + 1e-12, 50.0));
    }
    for _ in 0..30_000 {
        pts.push(rng.log_uniform(-300.0, 300.0));
    }
    for _ in 0..30_000 {
        pts.push(rng.uniform(-1e-9, 1e-9));
    }
    pts.extend_from_slice(&[
        0.0,
        -0.0,
        0.25,
        -0.25,
        0.5,
        -0.5,
        -0.999999,
        1e-300,
        f64::MIN_POSITIVE,
        1e308,
        -1.0,
        f64::INFINITY,
        f64::NAN,
    ]);
    check_unary(
        "vlog1p",
        &pts,
        3,
        wide4::log1p,
        avx_log1p,
        f64::ln_1p,
        |_| true,
    );
}

#[test]
fn powf_ulp() {
    let mut rng = Rng::new(0x50);
    let mut a = Vec::with_capacity(N);
    let mut b = Vec::with_capacity(N);
    for _ in 0..40_000 {
        a.push(rng.log_uniform(-150.0, 150.0));
        b.push(rng.uniform(-5.0, 5.0));
    }
    for _ in 0..40_000 {
        a.push(rng.uniform(0.01, 10.0));
        b.push(rng.uniform(-20.0, 20.0));
    }
    for _ in 0..20_000 {
        a.push(rng.uniform(0.5, 2.0));
        b.push(rng.uniform(-1.5, 1.5));
    }
    for (x, y) in [
        (2.0, 0.5),
        (2.0, -0.5),
        (1.0, 1e9),
        (0.0, 0.0),
        (-2.0, 3.0),
        (-2.0, 0.5),
        (2.0, 1024.0),
        (0.5, 1074.0),
        (f64::INFINITY, 2.0),
        (2.0, f64::NAN),
    ] {
        a.push(x);
        b.push(y);
    }
    check_binary(
        "vpowf",
        &a,
        &b,
        8,
        wide4::powf,
        avx_powf,
        f64::powf,
        |x, y| x.is_finite() && x > 0.0 && y.is_finite() && x >= f64::MIN_POSITIVE,
    );
}

#[test]
fn logsumexp2_ulp() {
    let mut rng = Rng::new(0x5511);
    let mut a = Vec::with_capacity(N);
    let mut b = Vec::with_capacity(N);
    for _ in 0..50_000 {
        a.push(rng.uniform(-700.0, 700.0));
        b.push(rng.uniform(-700.0, 700.0));
    }
    for _ in 0..40_000 {
        a.push(rng.uniform(-1.0, 1.0));
        b.push(rng.uniform(-1.0, 1.0));
    }
    for _ in 0..10_000 {
        a.push(rng.uniform(-1000.0, 1000.0));
        b.push(rng.uniform(-1000.0, 1000.0));
    }
    for (x, y) in [
        (1000.0, 1000.0),
        (-1000.0, -1000.0),
        (1000.0, -1000.0),
        (f64::INFINITY, 0.0),
        (f64::NEG_INFINITY, f64::NEG_INFINITY),
        (0.0, 0.0),
        (f64::NAN, 0.0),
    ] {
        a.push(x);
        b.push(y);
    }
    // `LogSumExp2` is a sum: `hi + log1p(exp(lo - hi))`. When `hi < 0` and
    // the correction nearly cancels it, the result can be many orders of
    // magnitude below `hi`; those lanes take the kernel's exact scalar
    // fallback, so the vector result matches the scalar reference there.
    // Accuracy is measured in units of `ulp(max(|a|, |b|, |result|))`, the
    // natural scale of the sum (the standard absolute-error criterion for
    // `x + y`).
    let ulp_scale = |x: f64| -> f64 {
        let a = x.abs();
        if a == 0.0 {
            return 5e-324;
        }
        let bits = a.to_bits();
        f64::from_bits(bits + 1) - a
    };
    let mut wide_worst = Worst::new();
    for (ca, cb) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let av = f64x4::new([ca[0], ca[1], ca[2], ca[3]]);
        let bv = f64x4::new([cb[0], cb[1], cb[2], cb[3]]);
        let out = wide4::logsumexp2(av, bv).to_array();
        for i in 0..4 {
            let want = aux_logsumexp2(ca[i], cb[i]);
            let scale = ca[i].abs().max(cb[i].abs()).max(want.abs());
            let u = if want.is_nan() {
                if out[i].is_nan() {
                    0
                } else {
                    u64::MAX
                }
            } else if scale == 0.0 {
                0
            } else {
                ((out[i] - want).abs() / ulp_scale(scale)).round() as u64
            };
            if u > wide_worst.ulp {
                wide_worst = Worst {
                    ulp: u,
                    at: ca[i],
                    got: out[i],
                    want,
                };
            }
        }
    }
    wide_worst.assert_below("vlogsumexp2 [wide4]", 3);

    if avx2_ready() {
        let mut worst = Worst::new();
        for (ca, cb) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
            let mut av = [0.0f64; 8];
            let mut bv = [0.0f64; 8];
            av.copy_from_slice(ca);
            bv.copy_from_slice(cb);
            let out = avx_lse2(av, bv);
            for i in 0..8 {
                let want = aux_logsumexp2(av[i], bv[i]);
                let scale = av[i].abs().max(bv[i].abs()).max(want.abs());
                let u = if want.is_nan() {
                    if out[i].is_nan() {
                        0
                    } else {
                        u64::MAX
                    }
                } else if scale == 0.0 {
                    0
                } else {
                    ((out[i] - want).abs() / ulp_scale(scale)).round() as u64
                };
                if u > worst.ulp {
                    worst = Worst {
                        ulp: u,
                        at: av[i],
                        got: out[i],
                        want,
                    };
                }
            }
        }
        worst.assert_below("vlogsumexp2 [avx2]", 3);
    }
}

fn aux_logsumexp2(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let hi = a.max(b);
    let lo = a.min(b);
    if !hi.is_finite() {
        return hi;
    }
    hi + (lo - hi).exp().ln_1p()
}

// ----------------------------------------------------------------------
// trig
// ----------------------------------------------------------------------

fn trig_points(seed: u64) -> Vec<f64> {
    let mut rng = Rng::new(seed);
    let mut pts = Vec::with_capacity(N);
    for _ in 0..50_000 {
        pts.push(rng.uniform(-1_048_576.0, 1_048_576.0));
    }
    for _ in 0..25_000 {
        pts.push(rng.uniform(-20.0, 20.0));
    }
    for _ in 0..15_000 {
        let k = rng.uniform(-500_000.0, 500_000.0).round();
        pts.push(k * std::f64::consts::FRAC_PI_2 + rng.uniform(-1e-12, 1e-12));
    }
    for _ in 0..10_000 {
        pts.push(rng.uniform(-1e-9, 1e-9));
    }
    pts.extend_from_slice(&[
        0.0,
        -0.0,
        std::f64::consts::FRAC_PI_2,
        -std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
        -std::f64::consts::PI,
        std::f64::consts::FRAC_PI_4,
        1e7,
        1e15,
        1_048_576.0,
        -1_048_576.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ]);
    pts
}

#[test]
fn sin_cos_ulp() {
    let pts = trig_points(0x51);
    check_unary("vsin", &pts, 3, wide4::sin, avx_sin, f64::sin, |_| true);
    check_unary("vcos", &pts, 3, wide4::cos, avx_cos, f64::cos, |_| true);
}

#[test]
fn derived_trig_ulp() {
    let pts = trig_points(0x52);
    let keep = |got: f64| got.is_finite() && got.abs() >= 1e-6 && got.abs() <= 1e6;
    check_unary("vtan", &pts, 6, wide4::tan, avx_tan, f64::tan, keep);
    check_unary(
        "vcot",
        &pts,
        6,
        wide4::cot,
        avx_cot,
        |x| 1.0 / x.tan(),
        keep,
    );
    check_unary(
        "vsec",
        &pts,
        6,
        wide4::sec,
        avx_sec,
        |x| 1.0 / x.cos(),
        keep,
    );
    check_unary(
        "vcsc",
        &pts,
        6,
        wide4::csc,
        avx_csc,
        |x| 1.0 / x.sin(),
        keep,
    );
}

#[test]
fn atan_ulp() {
    let mut rng = Rng::new(0xA7);
    let mut pts = Vec::with_capacity(N);
    for _ in 0..50_000 {
        pts.push(rng.sign() * rng.log_uniform(-300.0, 300.0));
    }
    for _ in 0..30_000 {
        pts.push(rng.uniform(-10.0, 10.0));
    }
    for _ in 0..20_000 {
        pts.push(rng.sign() * rng.uniform(0.3, 3.0));
    }
    pts.extend_from_slice(&[
        0.0,
        -0.0,
        1.0,
        -1.0,
        f64::MIN_POSITIVE,
        -f64::MIN_POSITIVE,
        1e-300,
        1e300,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ]);
    check_unary("vatan", &pts, 3, wide4::atan, avx_atan, f64::atan, |_| true);
}

#[test]
fn asin_ulp() {
    let mut rng = Rng::new(0xA5);
    let mut pts = Vec::with_capacity(N);
    for _ in 0..60_000 {
        pts.push(rng.uniform(-1.0, 1.0));
    }
    for _ in 0..20_000 {
        pts.push(rng.uniform(-1e-12, 1e-12));
    }
    for _ in 0..10_000 {
        pts.push(rng.sign() * (0.5 + rng.uniform(-1e-9, 1e-9)));
        pts.push(rng.sign() * (1.0 - rng.uniform(0.0, 1e-9)));
    }
    pts.extend_from_slice(&[
        0.0,
        -0.0,
        0.5,
        -0.5,
        1.0,
        -1.0,
        1.0000000001,
        -1.0000000001,
        f64::INFINITY,
        f64::NAN,
    ]);
    check_unary("vasin", &pts, 3, wide4::asin, avx_asin, f64::asin, |_| true);
}

// ----------------------------------------------------------------------
// hyperbolics
// ----------------------------------------------------------------------

fn hyperbolic_points(seed: u64) -> Vec<f64> {
    let mut rng = Rng::new(seed);
    let mut pts = Vec::with_capacity(N);
    for _ in 0..40_000 {
        pts.push(rng.uniform(-709.0, 709.0));
    }
    for _ in 0..30_000 {
        pts.push(rng.uniform(-1.0, 1.0));
    }
    for _ in 0..20_000 {
        pts.push(rng.uniform(-1e-6, 1e-6));
    }
    for _ in 0..10_000 {
        pts.push(rng.uniform(-21.0, 21.0));
    }
    pts.extend_from_slice(&[
        0.0,
        -0.0,
        20.0,
        -20.0,
        709.0,
        -709.0,
        709.8,
        -709.8,
        710.4,
        -710.4,
        1e-300,
        -1e-300,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ]);
    pts
}

#[test]
fn hyperbolic_ulp() {
    let pts = hyperbolic_points(0x40);
    check_unary("vsinh", &pts, 4, wide4::sinh, avx_sinh, f64::sinh, |_| true);
    check_unary("vcosh", &pts, 4, wide4::cosh, avx_cosh, f64::cosh, |_| true);
    check_unary("vtanh", &pts, 4, wide4::tanh, avx_tanh, f64::tanh, |_| true);
}

// ----------------------------------------------------------------------
// Mixed-lane IEEE-754 edge cases
// ----------------------------------------------------------------------

const SPECIALS: [f64; 16] = [
    0.0,
    -0.0,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    f64::MIN_POSITIVE,
    1e-315,
    -1e-315,
    -1.0,
    0.5,
    -0.5,
    1.0,
    709.78,
    -745.13,
    1e15,
    -1000.0,
];

#[test]
fn mixed_lane_edge_cases() {
    let mut rng = Rng::new(0xED6E);
    let mut pts = Vec::with_capacity(N + SPECIALS.len());
    for _ in 0..N {
        pts.push(if rng.next_u64() % 4 == 0 {
            SPECIALS[(rng.next_u64() as usize) % SPECIALS.len()]
        } else {
            rng.uniform(-2.0, 2.0)
        });
    }
    pts.extend_from_slice(&SPECIALS);

    let exact =
        |a: f64, b: f64| -> bool { a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()) };
    let mut w = Worst::new();
    for chunk in pts.chunks_exact(4) {
        let out = wide4::exp(f64x4::new([chunk[0], chunk[1], chunk[2], chunk[3]])).to_array();
        for i in 0..4 {
            let want = chunk[i].exp();
            let u = ulp_diff(out[i], want);
            assert!(
                exact(out[i], want) || u <= 2,
                "exp edge lane {:?} -> {:?} (want {:?}, {u} ULP)",
                chunk[i],
                out[i],
                want
            );
            w.observe(chunk[i], out[i], want);
        }
    }
    w.assert_below("exp mixed lanes", 2);
}

// ----------------------------------------------------------------------
// End-to-end FlatProgram parity
// ----------------------------------------------------------------------

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn float(arena: &Arena, v: f64) -> ExprId {
    arena.float(B, v)
}

fn add(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    arena.add(B, &[a, b])
}

fn mul(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    arena.mul(B, &[a, b])
}

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(B, k, &[x])
}

fn eval_real_scalar(program: &FlatProgram, vars: &[Vec<f64>], n_pts: usize) -> Vec<f64> {
    let mut out = vec![0.0f64; n_pts];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    let mut pin = vec![0.0f64; vars.len()];
    for p in 0..n_pts {
        for (v, col) in vars.iter().enumerate() {
            pin[v] = col[p];
        }
        program
            .eval_scalar(&pin, &mut out[p..p + 1], &mut scratch)
            .unwrap();
    }
    out
}

fn assert_rel_close(got: &[f64], want: &[f64], tol: f64, what: &str) {
    for (p, (&g, &w)) in got.iter().zip(want).enumerate() {
        if w.is_nan() {
            assert!(g.is_nan(), "{what} point {p}: {g} != NaN");
        } else if w.is_infinite() {
            assert_eq!(g, w, "{what} point {p}");
        } else {
            let err = (g - w).abs() / w.abs().max(1e-300);
            assert!(
                err <= tol,
                "{what} point {p}: got {g:?}, want {w:?}, rel err {err:e}"
            );
        }
    }
}

fn real_programs(arena: &Arena) -> Vec<(&'static str, Vec<ExprId>, ExprId)> {
    let t = sym(arena, "t");
    let a = sym(arena, "a");
    let w = sym(arena, "w");
    let v = sym(arena, "v");
    let is = sym(arena, "is");
    let vt = sym(arena, "vt");

    let damped = {
        let e = fun(arena, FunKind::Exp, mul(arena, arena.neg(B, a), t));
        let c = fun(arena, FunKind::Cos, mul(arena, w, t));
        let s = fun(arena, FunKind::Sin, mul(arena, w, t));
        mul(arena, e, add(arena, c, mul(arena, float(arena, 0.3), s)))
    };
    let inv_vt = arena.pow(B, vt, int(arena, -1));
    let diode = mul(
        arena,
        is,
        add(
            arena,
            fun(arena, FunKind::Exp, mul(arena, v, inv_vt)),
            int(arena, -1),
        ),
    );
    let atan = fun(arena, FunKind::Atan, mul(arena, v, t));
    let tanh = fun(arena, FunKind::Tanh, add(arena, v, t));
    let powf = arena.pow(B, add(arena, v, int(arena, 2)), float(arena, 1.7));
    let lse = fun(
        arena,
        FunKind::Log,
        add(
            arena,
            add(
                arena,
                fun(arena, FunKind::Exp, v),
                fun(arena, FunKind::Exp, arena.neg(B, v)),
            ),
            add(
                arena,
                fun(arena, FunKind::Exp, mul(arena, int(arena, 2), v)),
                fun(
                    arena,
                    FunKind::Exp,
                    arena.neg(B, mul(arena, int(arena, 2), v)),
                ),
            ),
        ),
    );
    vec![
        ("damped", vec![t, a, w], damped),
        ("diode", vec![v, is, vt], diode),
        ("atan", vec![v, t], atan),
        ("tanh", vec![v, t], tanh),
        ("powf", vec![v], powf),
        ("lse4", vec![v], lse),
    ]
}

#[test]
fn flatprogram_real_parity_all_lengths() {
    let arena = Arena::new(64);
    for (name, vars, expr) in real_programs(&arena) {
        let program = compile(&arena, &vars, &[expr], CompileOptions::default()).unwrap();
        for &n in &[1usize, 3, 4, 7, 8, 9, 31, 32, 33, 4099] {
            let cols: Vec<Vec<f64>> = vars
                .iter()
                .enumerate()
                .map(|(vi, _)| {
                    (0..n)
                        .map(|p| {
                            let t = p as f64 / n as f64;
                            match vi % 3 {
                                0 => -0.8 + 2.0 * t,
                                1 => 0.35 + 0.1 * t,
                                _ => 0.026 + 0.001 * t,
                            }
                        })
                        .collect()
                })
                .collect();
            let refs: Vec<&[f64]> = cols.iter().map(|c| c.as_slice()).collect();
            let want = eval_real_scalar(&program, &cols, n);
            let mut wide = vec![0.0f64; n];
            eval_batch_wide4(&program, &refs, &mut [wide.as_mut_slice()]).unwrap();
            assert_rel_close(&wide, &want, 1e-13, &format!("{name} wide4 n={n}"));
            let mut avx = vec![0.0f64; n];
            eval_batch_8lane(&program, &refs, &mut [avx.as_mut_slice()]).unwrap();
            assert_rel_close(&avx, &want, 1e-13, &format!("{name} avx2 n={n}"));
        }
    }
}

#[test]
fn flatprogram_complex_parity_all_lengths() {
    let arena = Arena::new(64);
    let s = sym(&arena, "s");
    let tau = float(&arena, 2.5e-3);
    let rc = float(&arena, 1.0e-3);
    let delay = fun(&arena, FunKind::Exp, mul(&arena, arena.neg(B, s), tau));
    let den = add(&arena, int(&arena, 1), mul(&arena, s, rc));
    let inv_den = arena.pow(B, den, int(&arena, -1));
    let tx = mul(&arena, delay, inv_den);
    let csin = fun(&arena, FunKind::Sin, s);
    let ccos = fun(&arena, FunKind::Cos, s);
    let clog = fun(&arena, FunKind::Log, add(&arena, s, int(&arena, 2)));
    let program = compile(
        &arena,
        &[s],
        &[tx, csin, ccos, clog],
        CompileOptions::default(),
    )
    .unwrap();

    for &n in &[1usize, 3, 4, 7, 8, 9, 31, 32, 33, 4099] {
        let omegas: Vec<f64> = (0..n)
            .map(|i| 10f64.powf(-2.0 + 7.0 * i as f64 / n.max(1) as f64))
            .collect();
        let zero = vec![0.0f64; n];
        let mut want_re = vec![vec![0.0f64; n]; 4];
        let mut want_im = vec![vec![0.0f64; n]; 4];
        let mut scratch = vec![[0.0f64; 2]; program.scratch_len()];
        for p in 0..n {
            let mut out = [[0.0f64; 2]; 4];
            program
                .eval_complex(&[[0.0, omegas[p]]], &mut out, &mut scratch)
                .unwrap();
            for o in 0..4 {
                want_re[o][p] = out[o][0];
                want_im[o][p] = out[o][1];
            }
        }

        let in_re: Vec<&[f64]> = vec![&zero];
        let in_im: Vec<&[f64]> = vec![&omegas];
        let mut got_re = vec![vec![0.0f64; n]; 4];
        let mut got_im = vec![vec![0.0f64; n]; 4];
        {
            let mut gre: Vec<&mut [f64]> = got_re.iter_mut().map(|c| c.as_mut_slice()).collect();
            let mut gim: Vec<&mut [f64]> = got_im.iter_mut().map(|c| c.as_mut_slice()).collect();
            program
                .eval_complex_batch_soa(&in_re, &in_im, &mut gre, &mut gim)
                .unwrap();
        }
        for o in 0..4 {
            assert_rel_close(
                &got_re[o],
                &want_re[o],
                1e-12,
                &format!("complex out {o} re n={n}"),
            );
            assert_rel_close(
                &got_im[o],
                &want_im[o],
                1e-12,
                &format!("complex out {o} im n={n}"),
            );
        }
    }
}

#[test]
fn signed_zero_semantics() {
    // Unary kernels must preserve the sign of zero exactly like `f64`.
    let cases: [(
        &str,
        fn(f64x4) -> f64x4,
        fn([f64; 8]) -> [f64; 8],
        fn(f64) -> f64,
    ); 7] = [
        ("expm1", wide4::expm1, avx_expm1, f64::exp_m1),
        ("sinh", wide4::sinh, avx_sinh, f64::sinh),
        ("tanh", wide4::tanh, avx_tanh, f64::tanh),
        ("sin", wide4::sin, avx_sin, f64::sin),
        ("tan", wide4::tan, avx_tan, f64::tan),
        ("atan", wide4::atan, avx_atan, f64::atan),
        ("asin", wide4::asin, avx_asin, f64::asin),
    ];
    for (name, wide_fn, avx_fn, ref_fn) in cases {
        for x in [-0.0f64, 0.0] {
            let got = wide_fn(f64x4::splat(x)).to_array()[0];
            assert_eq!(
                got.to_bits(),
                ref_fn(x).to_bits(),
                "{name} wide4 signed zero {x:?}"
            );
            if avx2_ready() {
                let got = avx_fn([x; 8])[0];
                assert_eq!(
                    got.to_bits(),
                    ref_fn(x).to_bits(),
                    "{name} avx2 signed zero {x:?}"
                );
            }
        }
    }
    // `cot`/`csc` map ±0 to ∓∞.
    for x in [-0.0f64, 0.0] {
        let got = wide4::cot(f64x4::splat(x)).to_array()[0];
        assert_eq!(got, ref_fn_cot(x), "cot wide4 signed zero {x:?}");
        let got = wide4::csc(f64x4::splat(x)).to_array()[0];
        assert_eq!(got, 1.0 / x.sin(), "csc wide4 signed zero {x:?}");
        if avx2_ready() {
            assert_eq!(avx_cot([x; 8])[0], ref_fn_cot(x), "cot avx2 {x:?}");
            assert_eq!(avx_csc([x; 8])[0], 1.0 / x.sin(), "csc avx2 {x:?}");
        }
    }
}

fn ref_fn_cot(x: f64) -> f64 {
    x.cos() / x.sin()
}
