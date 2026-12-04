//! Branchless SIMD transcendental math kernels (Phase 7A).
//!
//! Zero-dependency, pure-Rust implementations of `exp`, `expm1`, `log`,
//! `log1p`, `sincos` + derivatives, `atan`, `asin`, the hyperbolics, `powf`
//! and `LogSumExp2`, in two flavours:
//!
//! * [`wide4`] — portable `wide::f64x4` (SSE/NEON/AVX lowered by `wide`);
//! * [`avx2`] — `__m256d` AVX2 + FMA, called with the two 4-lane halves of
//!   the 8-lane SoA group.
//!
//! Accuracy strategy:
//!
//! * Cody–Waite range reduction with the reduced argument kept as an
//!   unevaluated sum `hi + lo`, so `sin`/`cos` are accurate even when the
//!   result is a near-cancellation (e.g. `cos(pi/2)`);
//! * minimax/Taylor polynomials evaluated with FMA (Horner) on a narrow
//!   interval: `|r| <= ln2/2` for `exp`, `|u| <= 0.2` for `log`, `|r| <= pi/4`
//!   for trig, `|z| <= tan(pi/8)` for `atan`, `|x| <= 0.5` for `expm1`;
//! * a vector fast path guarded by one mask test per call and a lane-wise
//!   `f64`/libm fallback for the (cold) edge lanes only: NaN, infinities,
//!   subnormals, overflow/underflow, out-of-range arguments, `x <= 0` for
//!   `log`, etc.;
//! * `powf` uses a double-double logarithm (`log_dd`) so that `b * log(a)`
//!   keeps ~60 significant bits even when `|b|` is large; `exp(p_hi)` is
//!   then scaled by `1 + p_lo`.
//!
//! The module is native-only: the `wasm32` build keeps the previous scalar
//! libm fallbacks so the `circuit-lite` artifact does not grow.
//!
//! Each kernel mirrors the scalar semantics of `crate::interp` (NaN
//! propagation, signed zero, infinities) through its cold fallback.

/// `(ln 2)_hi`: the first 32 significant bits of `ln 2`, so `k * LN2_HI` is
/// exact for every exponent `|k| <= 1024`.
pub(crate) const LN2_HI: f64 = 6.93147180369123816490e-01;
/// `ln 2 - LN2_HI`.
pub(crate) const LN2_LO: f64 = 1.90821492927058770002e-10;
/// `log2(e)`.
pub(crate) const LOG2E: f64 = 1.4426950408889634;
/// `2^52 + 1.5 * 2^52`, the classic round-to-nearest-even magic constant.
pub(crate) const MAGIC: f64 = 6755399441055744.0;
/// 2^52, used to move an integer into the mantissa of a double.
pub(crate) const MAGIC_52: f64 = 4503599627370496.0;

pub(crate) const FRAC_2_PI: f64 = 0.6366197723675814;

/// `pi/2` split into four pieces: `P1 + P2 + P3 + P4` approximates `pi/2` to
/// ~1e-48, and each product `q * Pi` is exact for `|q| <= 2^21`.
pub(crate) const PIO2_1: f64 = 1.57079632673412561417e00;
pub(crate) const PIO2_2: f64 = 6.07710050630396597660e-11;
pub(crate) const PIO2_3: f64 = 2.02226624871116645580e-21;
pub(crate) const PIO2_4: f64 = 8.4784276603689e-32;

const TAN_PI_8: f64 = 0.41421356237309503;
const TAN_3PI_8: f64 = 2.414213562373095;
const PI_OVER_4: f64 = std::f64::consts::FRAC_PI_4;
const PI_OVER_2: f64 = std::f64::consts::FRAC_PI_2;
const SQRT2: f64 = std::f64::consts::SQRT_2;
pub(crate) const MIN_NORMAL: f64 = f64::MIN_POSITIVE;

/// `e^r` on `|r| <= ln2/2` (degree 14, Taylor/Chebyshev).
pub(crate) const EXP_C: [f64; 15] = [
    1.0,
    1.0,
    0.5,
    0.16666666666666666,
    0.041666666666666664,
    0.00833333333333334,
    0.0013888888888888894,
    0.00019841269841241817,
    2.4801587301569792e-05,
    2.7557319281011064e-06,
    2.755731925962078e-07,
    2.505204624455067e-08,
    2.087671815550118e-09,
    1.6093522796029533e-10,
    1.149229256794312e-11,
];

/// `log((1+u)/(1-u)) / (2u) = sum u^(2k)/(2k+1)` on `u^2 <= 0.04`
/// (degree-8 minimax, max relative error 3.4e-19).
pub(crate) const LOG_C: [f64; 9] = [
    0.3333333333333333,
    0.19999999999999954,
    0.14285714285744625,
    0.11111111103341054,
    0.09090910086379395,
    0.076922361942339,
    0.06669673167297764,
    0.05809148515944346,
    0.062089529939574326,
];

/// `(sin(r) - r) / r^3` on `r^2 <= (pi/4)^2`.
pub(crate) const SIN_C: [f64; 8] = [
    -0.16666666666666666,
    0.008333333333333333,
    -0.00019841269841269839,
    2.75573192239811e-06,
    -2.5052108382390036e-08,
    1.6059042781086055e-10,
    -7.646961352094323e-13,
    2.7912442433471976e-15,
];

/// `(cos(r) - 1 + r^2/2) / r^4` on `r^2 <= (pi/4)^2`.
pub(crate) const COS_C: [f64; 8] = [
    0.041666666666666664,
    -0.001388888888888889,
    2.4801587301587298e-05,
    -2.7557319223983495e-07,
    2.0876756986341493e-09,
    -1.1470745069612994e-11,
    4.779376099913555e-14,
    -1.5518109885664316e-16,
];

/// `(atan(z) - z) / z^3` on `z^2 <= tan(pi/8)^2`.
const ATAN_C: [f64; 13] = [
    -0.3333333333333333,
    0.19999999999999993,
    -0.14285714285711518,
    0.11111111110754729,
    -0.0909090906700999,
    0.07692306736000173,
    -0.06666642020055166,
    0.058819252531928636,
    -0.05258041554297779,
    0.04719395030027433,
    -0.04104436265755082,
    0.030635704112969498,
    -0.013918229291024427,
];

/// `(expm1(x) - x) / x^2` on `|x| <= 0.5`.
pub(crate) const EXPM1_C: [f64; 17] = [
    0.5,
    0.16666666666666666,
    0.041666666666666664,
    0.008333333333333333,
    0.001388888888888889,
    0.0001984126984126984,
    2.48015873015873e-05,
    2.7557319223985977e-06,
    2.7557319223985936e-07,
    2.5052108385324158e-08,
    2.0876756987809333e-09,
    1.605904392572733e-10,
    1.1470745642173632e-11,
    7.647125443081154e-13,
    4.779458191458815e-14,
    2.8202046893216016e-15,
    1.5662938225129743e-16,
];

// ----------------------------------------------------------------------
// Portable `wide::f64x4` kernels
// ----------------------------------------------------------------------

pub mod wide4 {
    use super::*;
    use bytemuck::cast;
    use wide::{f64x4, i64x4, CmpEq, CmpGe, CmpGt, CmpLe, CmpLt, CmpNe};

    #[inline(always)]
    fn splat(x: f64) -> f64x4 {
        f64x4::splat(x)
    }

    #[inline(always)]
    fn horner(c: &[f64], x: f64x4) -> f64x4 {
        let mut p = splat(c[c.len() - 1]);
        for &k in c[..c.len() - 1].iter().rev() {
            p = p.mul_add(x, splat(k));
        }
        p
    }

    /// Exact sum + rounding error (`s + e == a + b`). Fast2Sum-order is not
    /// known here, so this is the general 6-operation TwoSum.
    #[inline(always)]
    fn two_sum(a: f64x4, b: f64x4) -> (f64x4, f64x4) {
        let s = a + b;
        let bb = s - a;
        (s, (a - (s - bb)) + (b - bb))
    }

    /// TwoSum for `|a| >= |b|` (3 operations).
    #[inline(always)]
    fn fast_two_sum(a: f64x4, b: f64x4) -> (f64x4, f64x4) {
        let s = a + b;
        (s, b - (s - a))
    }

    /// Exact product + rounding error via Dekker's Veltkamp split (works
    /// without hardware FMA; `wide::mul_add` is not fused on baseline
    /// targets).
    #[inline(always)]
    fn two_prod(a: f64x4, b: f64x4) -> (f64x4, f64x4) {
        const SPLIT: f64 = 134217729.0; // 2^27 + 1
        let p = a * b;
        let ca = a * splat(SPLIT);
        let ah = ca - (ca - a);
        let al = a - ah;
        let cb = b * splat(SPLIT);
        let bh = cb - (cb - b);
        let bl = b - bh;
        (p, ((ah * bh - p) + ah * bl + al * bh) + al * bl)
    }

    type Dd = (f64x4, f64x4);

    #[inline(always)]
    fn quick_two_sum(a: f64x4, b: f64x4) -> Dd {
        let s = a + b;
        (s, b - (s - a))
    }

    #[inline(always)]
    fn dd_add(a: Dd, b: Dd) -> Dd {
        let (s, e0) = two_sum(a.0, b.0);
        let e = e0 + (a.1 + b.1);
        quick_two_sum(s, e)
    }

    /// `2^q` for an integral `q: f64x4` in `[-1022, 1023]`, built from IEEE
    /// exponent bits without a float→int conversion.
    #[inline(always)]
    fn pow2_int(q: f64x4) -> f64x4 {
        let t = (q + splat(1023.0)) + splat(MAGIC_52);
        let bits: i64x4 = cast(t);
        let low = bits & i64x4::new([0x000F_FFFF_FFFF_FFFF; 4]);
        cast(low << 52u32)
    }

    /// Replaces the lanes where `fast` is clear with the scalar fallback.
    #[inline(never)]
    fn cold_replace(x: f64x4, fast: f64x4, y: f64x4, f: impl Fn(f64) -> f64) -> f64x4 {
        let mask = fast.move_mask();
        if mask == 0xF {
            return y;
        }
        let xa = x.to_array();
        let mut ya = y.to_array();
        for i in 0..4 {
            if mask & (1 << i) == 0 {
                ya[i] = f(xa[i]);
            }
        }
        f64x4::new(ya)
    }

    #[inline(always)]
    fn exp_fast(x: f64x4) -> f64x4 {
        let q = x.mul_add(splat(LOG2E), splat(MAGIC)) - splat(MAGIC);
        let nq = -q;
        let mut r = nq.mul_add(splat(LN2_HI), x);
        r = nq.mul_add(splat(LN2_LO), r);
        horner(&EXP_C, r) * pow2_int(q)
    }

    /// `e^x`, `|x| <= 708` in the vector path (2 ULP).
    pub fn exp(x: f64x4) -> f64x4 {
        let fast = x.abs().cmp_le(splat(708.0));
        let y = exp_fast(x);
        cold_replace(x, fast, y, f64::exp)
    }

    /// `e^x - 1`, accurate for `x -> 0`.
    pub fn expm1(x: f64x4) -> f64x4 {
        let ax = x.abs();
        let fast = ax.cmp_le(splat(708.0));
        let series = (x * x).mul_add(horner(&EXPM1_C, x), x);
        // `expm1(±0) = ±0`: adding the exact `+0` quadratic term would turn
        // `-0.0` into `+0.0`, so restore the input sign on exact zeros.
        let series = series.copysign(series.cmp_eq(splat(0.0)).blend(x, series));
        let generic = exp_fast(x) - splat(1.0);
        let y = ax.cmp_lt(splat(0.5)).blend(series, generic);
        cold_replace(x, fast, y, f64::exp_m1)
    }

    #[inline(always)]
    fn log_parts(x: f64x4) -> (f64x4, f64x4) {
        let bits: i64x4 = cast(x);
        let ebits = (bits >> 52u32) & i64x4::new([0x7FF; 4]);
        let kf = cast::<i64x4, f64x4>(ebits | i64x4::new([0x4330_0000_0000_0000u64 as i64; 4]))
            - splat(MAGIC_52)
            - splat(1023.0);
        let mbits = (bits & i64x4::new([0x000F_FFFF_FFFF_FFFF; 4]))
            | i64x4::new([0x3FF0_0000_0000_0000u64 as i64; 4]);
        let m = cast::<i64x4, f64x4>(mbits);
        // `m in [1, 2)`; fold `m > sqrt(2)` to `m/2 in [sqrt(2)/2, sqrt(2))`.
        let big = m.cmp_gt(splat(SQRT2));
        let m = big.blend(m * splat(0.5), m);
        let kf = big.blend(kf + splat(1.0), kf);
        (m, kf)
    }

    /// `(log(x) hi, lo)` with `hi + lo ~= log(x)`: the `2u + 2u*t` product,
    /// the `1 + x` fold and the `k*ln2` recombination are compensated. The
    /// polynomial itself is evaluated in double; its degree-8 minimax
    /// coefficients keep the residual well below the `powf` error budget
    /// for `|b| <= 20`.
    fn log_comp_dd(x: f64x4) -> Dd {
        let (m, kf) = log_parts(x);
        let m1 = m - splat(1.0);
        let mp1 = m + splat(1.0);
        let e1 = m - (mp1 - splat(1.0));
        let q = m1 / mp1;
        let (p, pe) = two_prod(q, mp1);
        let rem = ((m1 - p) - pe) - q * e1;
        let u = q + rem / mp1;
        let s = u * u;
        let t = s * horner(&LOG_C, s);
        let two_u = u + u;
        let (p2, p2e) = two_prod(two_u, t);
        let (sum, se) = fast_two_sum(two_u, p2);
        dd_add((kf * splat(LN2_HI), kf * splat(LN2_LO)), (sum, p2e + se))
    }

    #[inline(always)]
    fn log_fast(x: f64x4) -> f64x4 {
        let (m, kf) = log_parts(x);
        let m1 = m - splat(1.0);
        let mp1 = m + splat(1.0);
        let e1 = m - (mp1 - splat(1.0));
        let q = m1 / mp1;
        let (p, pe) = two_prod(q, mp1);
        let rem = ((m1 - p) - pe) - q * e1;
        let u = q + rem / mp1;
        let s = u * u;
        let t = s * horner(&LOG_C, s);
        let logm = (u + u).mul_add(t, u + u);
        let y = kf.mul_add(splat(LN2_LO), logm);
        kf.mul_add(splat(LN2_HI), y)
    }

    /// Higher-accuracy `ln(x)` used by `log1p`: the final `2u + 2u*t`
    /// product and the `k*ln2` recombination are kept in double-double, so
    /// the returned double carries only its own 0.5 ULP rounding.
    #[inline(always)]
    fn log_comp(x: f64x4) -> f64x4 {
        let dd = log_comp_dd(x);
        dd.0 + dd.1
    }

    /// `2u + 2u*t` with the product and sum error compensated.
    #[inline(always)]
    fn series_addmul(u: f64x4, t: f64x4) -> f64x4 {
        let two_u = u + u;
        let (p, pe) = two_prod(two_u, t);
        let (sum, se) = fast_two_sum(two_u, p);
        sum + (pe + se)
    }

    /// `ln(x)` for normal positive `x` (2 ULP).
    pub fn log(x: f64x4) -> f64x4 {
        let fast = x.cmp_ge(splat(MIN_NORMAL)) & x.cmp_lt(splat(f64::INFINITY));
        let y = log_fast(x);
        cold_replace(x, fast, y, f64::ln)
    }

    /// `ln(1 + x)`, accurate for `x -> 0`.
    pub fn log1p(x: f64x4) -> f64x4 {
        let fast = x.cmp_gt(splat(-1.0)) & x.cmp_lt(splat(1e308)) & !x.is_nan();
        let small = x.cmp_gt(splat(-0.25)) & x.cmp_lt(splat(0.5));
        let u = x / (splat(2.0) + x);
        let s = u * u;
        let t = s * horner(&LOG_C, s);
        let series = series_addmul(u, t);
        // Compensate the rounding of `1 + x` (TwoSum residual) so the
        // generic branch is ~1 ULP even for `x` around 1.
        let (s1, se) = two_sum(splat(1.0), x);
        let generic = log_comp(s1) + se / s1;
        let y = small.blend(series, generic);
        cold_replace(x, fast, y, f64::ln_1p)
    }

    /// `(sin(x), cos(x))` for `|x| <= 2^20`, exact reduction tail.
    pub fn sincos(x: f64x4) -> (f64x4, f64x4) {
        let fast = x.abs().cmp_le(splat(1_048_576.0));
        let mut out = sincos_fast(x);
        let mask = fast.move_mask();
        if mask != 0xF {
            let xa = x.to_array();
            let mut sa = out.0.to_array();
            let mut ca = out.1.to_array();
            for i in 0..4 {
                if mask & (1 << i) == 0 {
                    let (s, c) = xa[i].sin_cos();
                    sa[i] = s;
                    ca[i] = c;
                }
            }
            out = (f64x4::new(sa), f64x4::new(ca));
        }
        out
    }

    fn sincos_fast(x: f64x4) -> (f64x4, f64x4) {
        let q = x.mul_add(splat(FRAC_2_PI), splat(MAGIC)) - splat(MAGIC);
        // Four-piece Cody–Waite reduction; the tail is kept unevaluated so
        // near-cancellations (cos(pi/2), sin(pi)) stay exact.
        let (r1, e1) = two_sum(x, -(q * splat(PIO2_1)));
        let (r2, e2) = fast_two_sum(r1, -(q * splat(PIO2_2)));
        let (r3, e3) = fast_two_sum(r2, -(q * splat(PIO2_3)));
        let (r, e4) = fast_two_sum(r3, -(q * splat(PIO2_4)));
        let rlo = e1 + e2 + e3 + e4;
        let t = r * r;
        let sin_r = (r * t).mul_add(horner(&SIN_C, t), r);
        let cos_r = (splat(1.0) - t * splat(0.5)) + (t * t) * horner(&COS_C, t);
        let sin_r = rlo.mul_add(cos_r, sin_r);
        let cos_r = (-rlo).mul_add(sin_r, cos_r);
        // Quadrant: swap on bit 0, sign on bit 1 (cos uses q + 1).
        let half = q * splat(0.5);
        let parity = q - half.floor() * splat(2.0);
        let bit1 = half.floor() - (half * splat(0.5)).floor() * splat(2.0);
        let swap = parity.cmp_ne(splat(0.0));
        let q1 = q + splat(1.0);
        let half1 = q1 * splat(0.5);
        let bit1c = half1.floor() - (half1 * splat(0.5)).floor() * splat(2.0);
        let sin = swap.blend(cos_r, sin_r).flip_signs(bit1.cmp_ne(splat(0.0)));
        let cos = swap
            .blend(sin_r, cos_r)
            .flip_signs(bit1c.cmp_ne(splat(0.0)));
        // `sin(±0) = ±0`: the reduction tail is a signed zero whose addition
        // can drop the sign, so restore the input sign on exact zeros.
        let sin = sin.copysign(sin.cmp_eq(splat(0.0)).blend(x, sin));
        (sin, cos)
    }

    /// `sin(x)`.
    pub fn sin(x: f64x4) -> f64x4 {
        sincos(x).0
    }

    /// `cos(x)`.
    pub fn cos(x: f64x4) -> f64x4 {
        sincos(x).1
    }

    /// `tan(x) = sin(x) / cos(x)`.
    pub fn tan(x: f64x4) -> f64x4 {
        let (s, c) = sincos(x);
        s / c
    }

    /// `cot(x) = cos(x) / sin(x)`.
    pub fn cot(x: f64x4) -> f64x4 {
        let (s, c) = sincos(x);
        c / s
    }

    /// `sec(x) = 1 / cos(x)`.
    pub fn sec(x: f64x4) -> f64x4 {
        let (_, c) = sincos(x);
        splat(1.0) / c
    }

    /// `csc(x) = 1 / sin(x)`.
    pub fn csc(x: f64x4) -> f64x4 {
        let (s, _) = sincos(x);
        splat(1.0) / s
    }

    #[inline(always)]
    fn atan_fast(x: f64x4) -> f64x4 {
        let ax = x.abs();
        let gt8 = ax.cmp_gt(splat(TAN_PI_8));
        let gt3 = ax.cmp_gt(splat(TAN_3PI_8));
        let z2 = (ax - splat(1.0)) / (ax + splat(1.0));
        let z3 = -splat(1.0) / ax;
        let z = gt3.blend(z3, gt8.blend(z2, ax));
        let off = gt3.blend(splat(PI_OVER_2), gt8.blend(splat(PI_OVER_4), splat(0.0)));
        let t = z * z;
        let odd = (z * t).mul_add(horner(&ATAN_C, t), z);
        (off + odd).copysign(x)
    }

    /// `atan(x)` (<= 2 ULP on the full finite domain).
    pub fn atan(x: f64x4) -> f64x4 {
        // NaN/inf fall out of the polynomial as NaN/±pi/2, but `-1/±0`
        // produces an infinity; the copysign at the end keeps `atan(±0)=±0`.
        atan_fast(x)
    }

    #[inline(always)]
    fn asin_fast(x: f64x4) -> f64x4 {
        let ax = x.abs();
        let big = ax.cmp_gt(splat(0.5));
        let u = big.blend((splat(0.5) * (splat(1.0) - ax)).sqrt(), ax);
        let inner = atan_fast(u / (splat(1.0) - u * u).sqrt());
        let y = big.blend(splat(PI_OVER_2) - (inner + inner), inner);
        y.copysign(x)
    }

    /// `asin(x)`; `NaN` outside `[-1, 1]` with the scalar libm semantics.
    pub fn asin(x: f64x4) -> f64x4 {
        let fast = x.abs().cmp_le(splat(1.0));
        let y = asin_fast(x);
        cold_replace(x, fast, y, f64::asin)
    }

    /// `sinh(x)`.
    pub fn sinh(x: f64x4) -> f64x4 {
        let ax = x.abs();
        let fast = ax.cmp_le(splat(709.0));
        let e = expm1(ax);
        let y = (splat(0.5) * (e + e / (e + splat(1.0)))).copysign(x);
        cold_replace(x, fast, y, f64::sinh)
    }

    /// `cosh(x)`.
    pub fn cosh(x: f64x4) -> f64x4 {
        let ax = x.abs();
        let fast = ax.cmp_le(splat(709.0));
        let e = exp(ax);
        let y = splat(0.5) * (e + splat(1.0) / e);
        cold_replace(x, fast, y, f64::cosh)
    }

    /// `tanh(x)`.
    pub fn tanh(x: f64x4) -> f64x4 {
        let ax = x.abs();
        let saturated = ax.cmp_ge(splat(20.0));
        let e = expm1(ax + ax);
        let y = (e / (e + splat(2.0))).copysign(x);
        saturated.blend(splat(1.0).copysign(x), y)
    }

    /// `a^b` for normal `a > 0` and `|b * log(a)| <= 680`; lane-wise libm
    /// `powf` otherwise.
    pub fn powf(a: f64x4, b: f64x4) -> f64x4 {
        let a_ok = a.cmp_ge(splat(MIN_NORMAL)) & a.cmp_lt(splat(f64::INFINITY));
        let b_ok = b.abs().cmp_lt(splat(f64::INFINITY));
        let (lh, ll) = log_comp_dd(a);
        let ph = b * lh;
        let (_, pe) = two_prod(b, lh);
        let pl = pe + b * ll;
        // The double-precision polynomial residual stays within the 8-ULP
        // budget only for moderate exponents; wider products take the exact
        // scalar libm fallback.
        let fast = a_ok & b_ok & b.abs().cmp_le(splat(20.0)) & ph.abs().cmp_le(splat(680.0));
        let y = exp_fast(ph) * (splat(1.0) + pl);
        if fast.move_mask() == 0xF {
            return y;
        }
        let aa = a.to_array();
        let bb = b.to_array();
        let mut ya = y.to_array();
        for i in 0..4 {
            if fast.move_mask() & (1 << i) == 0 {
                ya[i] = aa[i].powf(bb[i]);
            }
        }
        f64x4::new(ya)
    }

    /// `log(exp(a) + exp(b))` with the Phase 6A.2 semantics.
    pub fn logsumexp2(a: f64x4, b: f64x4) -> f64x4 {
        let nan = a.is_nan() | b.is_nan();
        let hi = a.max(b);
        let lo = a.min(b);
        // `hi + log1p(exp(lo - hi))` only cancels when `hi < 0` and the
        // correction nearly offsets it. Those lanes take the exact scalar
        // fallback below; every `hi >= 0` lane is a sum of two non-negative
        // terms and keeps the few-ULP vector accuracy.
        let fast = hi.is_finite() & !nan & hi.cmp_ge(splat(0.0));
        let d = lo - hi;
        let y = hi + log1p(exp(d));
        if fast.move_mask() == 0xF {
            return y;
        }
        let aa = a.to_array();
        let bb = b.to_array();
        let mut ya = y.to_array();
        let mask = fast.move_mask();
        for i in 0..4 {
            if mask & (1 << i) == 0 {
                ya[i] = crate::interp::logsumexp2_f64(aa[i], bb[i]);
            }
        }
        f64x4::new(ya)
    }

    /// Complex `exp(a + bi)`.
    pub fn complex_exp(re: f64x4, im: f64x4) -> (f64x4, f64x4) {
        let m = exp(re);
        let (s, c) = sincos(im);
        (m * c, m * s)
    }

    /// Complex `sin(a + bi)`.
    pub fn complex_sin(re: f64x4, im: f64x4) -> (f64x4, f64x4) {
        let (s, c) = sincos(re);
        let ch = cosh(im);
        let sh = sinh(im);
        (s * ch, c * sh)
    }

    /// Complex `cos(a + bi)`.
    pub fn complex_cos(re: f64x4, im: f64x4) -> (f64x4, f64x4) {
        let (s, c) = sincos(re);
        let ch = cosh(im);
        let sh = sinh(im);
        (c * ch, -(s * sh))
    }
}

// ----------------------------------------------------------------------
// AVX2 + FMA kernels
// ----------------------------------------------------------------------

#[cfg(target_arch = "x86_64")]
pub mod avx2 {
    use super::*;
    use std::arch::x86_64::*;

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn splat(x: f64) -> __m256d {
        _mm256_set1_pd(x)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn horner(c: &[f64], x: __m256d) -> __m256d {
        let mut p = splat(c[c.len() - 1]);
        for &k in c[..c.len() - 1].iter().rev() {
            p = _mm256_fmadd_pd(p, x, splat(k));
        }
        p
    }

    /// `2^q` for integral `q in [-1022, 1023]`, built from exponent bits.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn pow2_int(q: __m256d) -> __m256d {
        let t = _mm256_add_pd(_mm256_add_pd(q, splat(1023.0)), splat(MAGIC_52));
        let bits = _mm256_castpd_si256(t);
        let low = _mm256_and_si256(bits, _mm256_set1_epi64x(0x000F_FFFF_FFFF_FFFFu64 as i64));
        _mm256_castsi256_pd(_mm256_slli_epi64(low, 52))
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn exp_fast(x: __m256d) -> __m256d {
        let q = _mm256_sub_pd(_mm256_fmadd_pd(x, splat(LOG2E), splat(MAGIC)), splat(MAGIC));
        let nq = _mm256_sub_pd(_mm256_setzero_pd(), q);
        let mut r = _mm256_fmadd_pd(nq, splat(LN2_HI), x);
        r = _mm256_fmadd_pd(nq, splat(LN2_LO), r);
        _mm256_mul_pd(horner(&EXP_C, r), pow2_int(q))
    }

    /// Replaces the cold lanes of `y` with `f(x)`.
    #[inline]
    unsafe fn cold4(x: __m256d, fast: __m256d, y: __m256d, f: impl Fn(f64) -> f64) -> __m256d {
        if _mm256_movemask_pd(fast) == 0xF {
            return y;
        }
        let mut xa = [0.0f64; 4];
        let mut ya = [0.0f64; 4];
        _mm256_storeu_pd(xa.as_mut_ptr(), x);
        _mm256_storeu_pd(ya.as_mut_ptr(), y);
        for i in 0..4 {
            if _mm256_movemask_pd(fast) & (1 << i) == 0 {
                ya[i] = f(xa[i]);
            }
        }
        _mm256_loadu_pd(ya.as_ptr())
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn le(a: __m256d, b: __m256d) -> __m256d {
        _mm256_cmp_pd(a, b, _CMP_LE_OQ)
    }
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn lt(a: __m256d, b: __m256d) -> __m256d {
        _mm256_cmp_pd(a, b, _CMP_LT_OQ)
    }
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn gt(a: __m256d, b: __m256d) -> __m256d {
        _mm256_cmp_pd(a, b, _CMP_GT_OQ)
    }
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn ge(a: __m256d, b: __m256d) -> __m256d {
        _mm256_cmp_pd(a, b, _CMP_GE_OQ)
    }
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn exp4(x: __m256d) -> __m256d {
        let fast = le(_mm256_andnot_pd(splat(-0.0), x), splat(708.0));
        let y = exp_fast(x);
        cold4(x, fast, y, f64::exp)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn expm1_fast(x: __m256d) -> __m256d {
        let ax = _mm256_andnot_pd(splat(-0.0), x);
        let series = _mm256_fmadd_pd(_mm256_mul_pd(x, x), horner(&EXPM1_C, x), x);
        let zero = _mm256_cmp_pd(series, _mm256_setzero_pd(), _CMP_EQ_OQ);
        let sign_src = _mm256_blendv_pd(series, x, zero);
        let series = _mm256_or_pd(
            _mm256_andnot_pd(splat(-0.0), series),
            _mm256_and_pd(sign_src, splat(-0.0)),
        );
        let generic = _mm256_sub_pd(exp_fast(x), splat(1.0));
        _mm256_blendv_pd(generic, series, lt(ax, splat(0.5)))
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn expm1_4(x: __m256d) -> __m256d {
        let fast = le(_mm256_andnot_pd(splat(-0.0), x), splat(708.0));
        let y = expm1_fast(x);
        cold4(x, fast, y, f64::exp_m1)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn log_parts(x: __m256d) -> (__m256d, __m256d) {
        let bits = _mm256_castpd_si256(x);
        let ebits = _mm256_and_si256(_mm256_srli_epi64(bits, 52), _mm256_set1_epi64x(0x7FF));
        let kbits = _mm256_or_si256(ebits, _mm256_set1_epi64x(0x4330_0000_0000_0000u64 as i64));
        let kf = _mm256_sub_pd(
            _mm256_sub_pd(_mm256_castsi256_pd(kbits), splat(MAGIC_52)),
            splat(1023.0),
        );
        let mbits = _mm256_or_si256(
            _mm256_and_si256(bits, _mm256_set1_epi64x(0x000F_FFFF_FFFF_FFFFu64 as i64)),
            _mm256_set1_epi64x(0x3FF0_0000_0000_0000u64 as i64),
        );
        let m = _mm256_castsi256_pd(mbits);
        let big = gt(m, splat(SQRT2));
        let m = _mm256_blendv_pd(m, _mm256_mul_pd(m, splat(0.5)), big);
        let kf = _mm256_blendv_pd(kf, _mm256_add_pd(kf, splat(1.0)), big);
        (m, kf)
    }

    /// Exact product + rounding error via FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn two_prod(a: __m256d, b: __m256d) -> (__m256d, __m256d) {
        let p = _mm256_mul_pd(a, b);
        let e = _mm256_fmsub_pd(a, b, p);
        (p, e)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn two_sum(a: __m256d, b: __m256d) -> (__m256d, __m256d) {
        let s = _mm256_add_pd(a, b);
        let bb = _mm256_sub_pd(s, a);
        let e = _mm256_add_pd(_mm256_sub_pd(a, _mm256_sub_pd(s, bb)), _mm256_sub_pd(b, bb));
        (s, e)
    }

    type Dd = (__m256d, __m256d);

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn quick_two_sum(a: __m256d, b: __m256d) -> Dd {
        let s = _mm256_add_pd(a, b);
        (s, _mm256_sub_pd(b, _mm256_sub_pd(s, a)))
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn dd_add(a: Dd, b: Dd) -> Dd {
        let (s, e0) = two_sum(a.0, b.0);
        let e = _mm256_add_pd(e0, _mm256_add_pd(a.1, b.1));
        quick_two_sum(s, e)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn log_comp_dd(x: __m256d) -> Dd {
        let (m, kf) = log_parts(x);
        let m1 = _mm256_sub_pd(m, splat(1.0));
        let mp1 = _mm256_add_pd(m, splat(1.0));
        let e1 = _mm256_sub_pd(m, _mm256_sub_pd(mp1, splat(1.0)));
        let q = _mm256_div_pd(m1, mp1);
        let (p, pe) = two_prod(q, mp1);
        let rem = _mm256_sub_pd(
            _mm256_sub_pd(_mm256_sub_pd(m1, p), pe),
            _mm256_mul_pd(q, e1),
        );
        let u = _mm256_add_pd(q, _mm256_div_pd(rem, mp1));
        let s = _mm256_mul_pd(u, u);
        let t = _mm256_mul_pd(s, horner(&LOG_C, s));
        let two_u = _mm256_add_pd(u, u);
        let (p2, p2e) = two_prod(two_u, t);
        let (sum, se) = two_sum(two_u, p2);
        dd_add(
            (
                _mm256_mul_pd(kf, splat(LN2_HI)),
                _mm256_mul_pd(kf, splat(LN2_LO)),
            ),
            (sum, _mm256_add_pd(p2e, se)),
        )
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn log_fast(x: __m256d) -> __m256d {
        let (m, kf) = log_parts(x);
        let m1 = _mm256_sub_pd(m, splat(1.0));
        let mp1 = _mm256_add_pd(m, splat(1.0));
        let e1 = _mm256_sub_pd(m, _mm256_sub_pd(mp1, splat(1.0)));
        let q = _mm256_div_pd(m1, mp1);
        let (p, pe) = two_prod(q, mp1);
        let rem = _mm256_sub_pd(
            _mm256_sub_pd(_mm256_sub_pd(m1, p), pe),
            _mm256_mul_pd(q, e1),
        );
        let u = _mm256_add_pd(q, _mm256_div_pd(rem, mp1));
        let s = _mm256_mul_pd(u, u);
        let t = _mm256_mul_pd(s, horner(&LOG_C, s));
        let logm = _mm256_fmadd_pd(_mm256_add_pd(u, u), t, _mm256_add_pd(u, u));
        let y = _mm256_fmadd_pd(kf, splat(LN2_LO), logm);
        _mm256_fmadd_pd(kf, splat(LN2_HI), y)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn log_comp(x: __m256d) -> __m256d {
        let dd = log_comp_dd(x);
        _mm256_add_pd(dd.0, dd.1)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn series_addmul(u: __m256d, t: __m256d) -> __m256d {
        let two_u = _mm256_add_pd(u, u);
        let (p, pe) = two_prod(two_u, t);
        let (sum, se) = two_sum(two_u, p);
        _mm256_add_pd(sum, _mm256_add_pd(pe, se))
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn log4(x: __m256d) -> __m256d {
        let fast = _mm256_and_pd(ge(x, splat(MIN_NORMAL)), lt(x, splat(f64::INFINITY)));
        let y = log_fast(x);
        cold4(x, fast, y, f64::ln)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn log1p4(x: __m256d) -> __m256d {
        let fast = _mm256_and_pd(
            _mm256_and_pd(gt(x, splat(-1.0)), lt(x, splat(1e308))),
            _mm256_cmp_pd(x, x, _CMP_ORD_Q),
        );
        let small = _mm256_and_pd(gt(x, splat(-0.25)), lt(x, splat(0.5)));
        let u = _mm256_div_pd(x, _mm256_add_pd(splat(2.0), x));
        let s = _mm256_mul_pd(u, u);
        let t = _mm256_mul_pd(s, horner(&LOG_C, s));
        let series = series_addmul(u, t);
        let (s1, se) = two_sum(splat(1.0), x);
        let generic = _mm256_add_pd(log_comp(s1), _mm256_div_pd(se, s1));
        let y = _mm256_blendv_pd(generic, series, small);
        cold4(x, fast, y, f64::ln_1p)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn sincos_fast(x: __m256d) -> (__m256d, __m256d) {
        let q = _mm256_sub_pd(
            _mm256_fmadd_pd(x, splat(FRAC_2_PI), splat(MAGIC)),
            splat(MAGIC),
        );
        let nq = _mm256_sub_pd(_mm256_setzero_pd(), q);
        let r1 = _mm256_fmadd_pd(nq, splat(PIO2_1), x);
        let r2 = _mm256_fmadd_pd(nq, splat(PIO2_2), r1);
        let e2 = _mm256_fmadd_pd(nq, splat(PIO2_2), _mm256_sub_pd(r1, r2));
        let r3 = _mm256_fmadd_pd(nq, splat(PIO2_3), r2);
        let e3 = _mm256_fmadd_pd(nq, splat(PIO2_3), _mm256_sub_pd(r2, r3));
        let r = _mm256_fmadd_pd(nq, splat(PIO2_4), r3);
        let e4 = _mm256_fmadd_pd(nq, splat(PIO2_4), _mm256_sub_pd(r3, r));
        let rlo = _mm256_add_pd(_mm256_add_pd(e2, e3), e4);
        let t = _mm256_mul_pd(r, r);
        let sin_r = _mm256_fmadd_pd(_mm256_mul_pd(r, t), horner(&SIN_C, t), r);
        let cos_r = _mm256_add_pd(
            _mm256_fnmadd_pd(t, splat(0.5), splat(1.0)),
            _mm256_mul_pd(_mm256_mul_pd(t, t), horner(&COS_C, t)),
        );
        let sin_r = _mm256_fmadd_pd(rlo, cos_r, sin_r);
        let cos_r = _mm256_fnmadd_pd(rlo, sin_r, cos_r);
        let half = _mm256_mul_pd(q, splat(0.5));
        let parity = _mm256_fmsub_pd(_mm256_floor_pd(half), splat(2.0), q);
        let parity = _mm256_sub_pd(_mm256_setzero_pd(), parity);
        let b1 = _mm256_fmsub_pd(
            _mm256_floor_pd(_mm256_mul_pd(half, splat(0.5))),
            splat(2.0),
            _mm256_floor_pd(half),
        );
        let b1 = _mm256_sub_pd(_mm256_setzero_pd(), b1);
        let swap = _mm256_cmp_pd(parity, _mm256_setzero_pd(), _CMP_NEQ_UQ);
        let q1 = _mm256_add_pd(q, splat(1.0));
        let half1 = _mm256_mul_pd(q1, splat(0.5));
        let b1c = _mm256_fmsub_pd(
            _mm256_floor_pd(_mm256_mul_pd(half1, splat(0.5))),
            splat(2.0),
            _mm256_floor_pd(half1),
        );
        let b1c = _mm256_sub_pd(_mm256_setzero_pd(), b1c);
        let sign = |m: __m256d| _mm256_and_pd(m, splat(-0.0));
        let sin = _mm256_xor_pd(
            _mm256_blendv_pd(sin_r, cos_r, swap),
            sign(_mm256_cmp_pd(b1, _mm256_setzero_pd(), _CMP_NEQ_UQ)),
        );
        let cos = _mm256_xor_pd(
            _mm256_blendv_pd(cos_r, sin_r, swap),
            sign(_mm256_cmp_pd(b1c, _mm256_setzero_pd(), _CMP_NEQ_UQ)),
        );
        let zero = _mm256_cmp_pd(sin, _mm256_setzero_pd(), _CMP_EQ_OQ);
        let sign_src = _mm256_blendv_pd(sin, x, zero);
        let sin = _mm256_or_pd(
            _mm256_andnot_pd(splat(-0.0), sin),
            _mm256_and_pd(sign_src, splat(-0.0)),
        );
        (sin, cos)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn sincos4(x: __m256d) -> (__m256d, __m256d) {
        let fast = le(_mm256_andnot_pd(splat(-0.0), x), splat(1_048_576.0));
        let (s, c) = sincos_fast(x);
        if _mm256_movemask_pd(fast) == 0xF {
            return (s, c);
        }
        let mut xa = [0.0f64; 4];
        let mut sa = [0.0f64; 4];
        let mut ca = [0.0f64; 4];
        _mm256_storeu_pd(xa.as_mut_ptr(), x);
        _mm256_storeu_pd(sa.as_mut_ptr(), s);
        _mm256_storeu_pd(ca.as_mut_ptr(), c);
        let mask = _mm256_movemask_pd(fast);
        for i in 0..4 {
            if mask & (1 << i) == 0 {
                let (si, ci) = xa[i].sin_cos();
                sa[i] = si;
                ca[i] = ci;
            }
        }
        (_mm256_loadu_pd(sa.as_ptr()), _mm256_loadu_pd(ca.as_ptr()))
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn atan_fast(x: __m256d) -> __m256d {
        let ax = _mm256_andnot_pd(splat(-0.0), x);
        let gt8 = gt(ax, splat(TAN_PI_8));
        let gt3 = gt(ax, splat(TAN_3PI_8));
        let z2 = _mm256_div_pd(_mm256_sub_pd(ax, splat(1.0)), _mm256_add_pd(ax, splat(1.0)));
        let z3 = _mm256_div_pd(splat(-1.0), ax);
        let z = _mm256_blendv_pd(_mm256_blendv_pd(ax, z2, gt8), z3, gt3);
        let off = _mm256_blendv_pd(
            _mm256_blendv_pd(splat(0.0), splat(PI_OVER_4), gt8),
            splat(PI_OVER_2),
            gt3,
        );
        let t = _mm256_mul_pd(z, z);
        let odd = _mm256_fmadd_pd(_mm256_mul_pd(z, t), horner(&ATAN_C, t), z);
        let res = _mm256_add_pd(off, odd);
        // copysign
        _mm256_or_pd(
            _mm256_andnot_pd(splat(-0.0), res),
            _mm256_and_pd(x, splat(-0.0)),
        )
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn asin_fast(x: __m256d) -> __m256d {
        let ax = _mm256_andnot_pd(splat(-0.0), x);
        let big = gt(ax, splat(0.5));
        let u = _mm256_blendv_pd(
            ax,
            _mm256_sqrt_pd(_mm256_mul_pd(splat(0.5), _mm256_sub_pd(splat(1.0), ax))),
            big,
        );
        let inner = atan_fast(_mm256_div_pd(
            u,
            _mm256_sqrt_pd(_mm256_fnmadd_pd(u, u, splat(1.0))),
        ));
        let y = _mm256_blendv_pd(
            inner,
            _mm256_sub_pd(splat(PI_OVER_2), _mm256_add_pd(inner, inner)),
            big,
        );
        _mm256_or_pd(
            _mm256_andnot_pd(splat(-0.0), y),
            _mm256_and_pd(x, splat(-0.0)),
        )
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn asin4(x: __m256d) -> __m256d {
        let fast = le(_mm256_andnot_pd(splat(-0.0), x), splat(1.0));
        let y = asin_fast(x);
        cold4(x, fast, y, f64::asin)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn sinh4(x: __m256d) -> __m256d {
        let ax = _mm256_andnot_pd(splat(-0.0), x);
        let fast = le(ax, splat(709.0));
        let e = expm1_4(ax);
        let y = _mm256_mul_pd(
            splat(0.5),
            _mm256_add_pd(e, _mm256_div_pd(e, _mm256_add_pd(e, splat(1.0)))),
        );
        let y = _mm256_or_pd(
            _mm256_andnot_pd(splat(-0.0), y),
            _mm256_and_pd(x, splat(-0.0)),
        );
        cold4(x, fast, y, f64::sinh)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn cosh4(x: __m256d) -> __m256d {
        let ax = _mm256_andnot_pd(splat(-0.0), x);
        let fast = le(ax, splat(709.0));
        let e = exp4(ax);
        let y = _mm256_mul_pd(splat(0.5), _mm256_add_pd(e, _mm256_div_pd(splat(1.0), e)));
        cold4(x, fast, y, f64::cosh)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn tanh4(x: __m256d) -> __m256d {
        let ax = _mm256_andnot_pd(splat(-0.0), x);
        let saturated = ge(ax, splat(20.0));
        let e = expm1_fast(_mm256_add_pd(ax, ax));
        let y = _mm256_div_pd(e, _mm256_add_pd(e, splat(2.0)));
        let y = _mm256_or_pd(
            _mm256_andnot_pd(splat(-0.0), y),
            _mm256_and_pd(x, splat(-0.0)),
        );
        let one = _mm256_or_pd(splat(1.0), _mm256_and_pd(x, splat(-0.0)));
        _mm256_blendv_pd(y, one, saturated)
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn powf4(a: __m256d, b: __m256d) -> __m256d {
        let a_ok = _mm256_and_pd(ge(a, splat(MIN_NORMAL)), lt(a, splat(f64::INFINITY)));
        let b_ok = lt(_mm256_andnot_pd(splat(-0.0), b), splat(f64::INFINITY));
        let (lh, ll) = log_comp_dd(a);
        let ph = _mm256_mul_pd(b, lh);
        let pl = _mm256_fmadd_pd(b, ll, _mm256_fmsub_pd(b, lh, ph));
        let fast = _mm256_and_pd(
            _mm256_and_pd(
                _mm256_and_pd(a_ok, b_ok),
                le(_mm256_andnot_pd(splat(-0.0), b), splat(20.0)),
            ),
            le(_mm256_andnot_pd(splat(-0.0), ph), splat(680.0)),
        );
        let y = _mm256_mul_pd(exp_fast(ph), _mm256_add_pd(splat(1.0), pl));
        if _mm256_movemask_pd(fast) == 0xF {
            return y;
        }
        let mut aa = [0.0f64; 4];
        let mut bb = [0.0f64; 4];
        let mut ya = [0.0f64; 4];
        _mm256_storeu_pd(aa.as_mut_ptr(), a);
        _mm256_storeu_pd(bb.as_mut_ptr(), b);
        _mm256_storeu_pd(ya.as_mut_ptr(), y);
        let mask = _mm256_movemask_pd(fast);
        for i in 0..4 {
            if mask & (1 << i) == 0 {
                ya[i] = aa[i].powf(bb[i]);
            }
        }
        _mm256_loadu_pd(ya.as_ptr())
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn lse2_4(a: __m256d, b: __m256d) -> __m256d {
        let nan = _mm256_or_pd(
            _mm256_cmp_pd(a, a, _CMP_UNORD_Q),
            _mm256_cmp_pd(b, b, _CMP_UNORD_Q),
        );
        let hi = _mm256_max_pd(a, b);
        let lo = _mm256_min_pd(a, b);
        let finite = lt(_mm256_andnot_pd(splat(-0.0), hi), splat(f64::INFINITY));
        // Negative-`hi` lanes can cancel; take the exact scalar fallback.
        let fast = _mm256_and_pd(_mm256_andnot_pd(nan, finite), ge(hi, _mm256_setzero_pd()));
        let d = _mm256_sub_pd(lo, hi);
        let y = _mm256_add_pd(hi, log1p4(exp4(d)));
        if _mm256_movemask_pd(fast) == 0xF {
            return y;
        }
        let mut aa = [0.0f64; 4];
        let mut bb = [0.0f64; 4];
        let mut ya = [0.0f64; 4];
        _mm256_storeu_pd(aa.as_mut_ptr(), a);
        _mm256_storeu_pd(bb.as_mut_ptr(), b);
        _mm256_storeu_pd(ya.as_mut_ptr(), y);
        let mask = _mm256_movemask_pd(fast);
        for i in 0..4 {
            if mask & (1 << i) == 0 {
                ya[i] = crate::interp::logsumexp2_f64(aa[i], bb[i]);
            }
        }
        _mm256_loadu_pd(ya.as_ptr())
    }

    // ------------------------------------------------------------------
    // 8-lane entry points used by `simd_eval` (two 4-lane halves per call)
    // ------------------------------------------------------------------

    macro_rules! unary8 {
        ($name:ident, $f:ident) => {
            /// # Safety
            /// Requires AVX2 + FMA.
            #[inline]
            #[target_feature(enable = "avx2,fma")]
            pub unsafe fn $name(lo: __m256d, hi: __m256d) -> (__m256d, __m256d) {
                ($f(lo), $f(hi))
            }
        };
    }

    unary8!(exp_8, exp4);
    unary8!(expm1_8, expm1_4);
    unary8!(log_8, log4);
    unary8!(log1p_8, log1p4);
    unary8!(asin_8, asin4);
    unary8!(sinh_8, sinh4);
    unary8!(cosh_8, cosh4);
    unary8!(tanh_8, tanh4);

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn atan_8(lo: __m256d, hi: __m256d) -> (__m256d, __m256d) {
        (atan_fast(lo), atan_fast(hi))
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn sin_8(lo: __m256d, hi: __m256d) -> (__m256d, __m256d) {
        (sincos4(lo).0, sincos4(hi).0)
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn cos_8(lo: __m256d, hi: __m256d) -> (__m256d, __m256d) {
        (sincos4(lo).1, sincos4(hi).1)
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn tan_8(lo: __m256d, hi: __m256d) -> (__m256d, __m256d) {
        let (s0, c0) = sincos4(lo);
        let (s1, c1) = sincos4(hi);
        (_mm256_div_pd(s0, c0), _mm256_div_pd(s1, c1))
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn cot_8(lo: __m256d, hi: __m256d) -> (__m256d, __m256d) {
        let (s0, c0) = sincos4(lo);
        let (s1, c1) = sincos4(hi);
        (_mm256_div_pd(c0, s0), _mm256_div_pd(c1, s1))
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn sec_8(lo: __m256d, hi: __m256d) -> (__m256d, __m256d) {
        let one = splat(1.0);
        (
            _mm256_div_pd(one, sincos4(lo).1),
            _mm256_div_pd(one, sincos4(hi).1),
        )
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn csc_8(lo: __m256d, hi: __m256d) -> (__m256d, __m256d) {
        let one = splat(1.0);
        (
            _mm256_div_pd(one, sincos4(lo).0),
            _mm256_div_pd(one, sincos4(hi).0),
        )
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn powf_8(
        alo: __m256d,
        ahi: __m256d,
        blo: __m256d,
        bhi: __m256d,
    ) -> (__m256d, __m256d) {
        (powf4(alo, blo), powf4(ahi, bhi))
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn logsumexp2_8(
        alo: __m256d,
        ahi: __m256d,
        blo: __m256d,
        bhi: __m256d,
    ) -> (__m256d, __m256d) {
        (lse2_4(alo, blo), lse2_4(ahi, bhi))
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn complex_exp_8(
        relo: __m256d,
        rehi: __m256d,
        imlo: __m256d,
        imhi: __m256d,
    ) -> ((__m256d, __m256d), (__m256d, __m256d)) {
        let m0 = exp4(relo);
        let (s0, c0) = sincos4(imlo);
        let m1 = exp4(rehi);
        let (s1, c1) = sincos4(imhi);
        (
            (_mm256_mul_pd(m0, c0), _mm256_mul_pd(m1, c1)),
            (_mm256_mul_pd(m0, s0), _mm256_mul_pd(m1, s1)),
        )
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn complex_sin_8(
        relo: __m256d,
        rehi: __m256d,
        imlo: __m256d,
        imhi: __m256d,
    ) -> ((__m256d, __m256d), (__m256d, __m256d)) {
        let (s0, c0) = sincos4(relo);
        let ch0 = cosh4(imlo);
        let sh0 = sinh4(imlo);
        let (s1, c1) = sincos4(rehi);
        let ch1 = cosh4(imhi);
        let sh1 = sinh4(imhi);
        (
            (_mm256_mul_pd(s0, ch0), _mm256_mul_pd(s1, ch1)),
            (_mm256_mul_pd(c0, sh0), _mm256_mul_pd(c1, sh1)),
        )
    }

    /// # Safety
    /// Requires AVX2 + FMA.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn complex_cos_8(
        relo: __m256d,
        rehi: __m256d,
        imlo: __m256d,
        imhi: __m256d,
    ) -> ((__m256d, __m256d), (__m256d, __m256d)) {
        let (s0, c0) = sincos4(relo);
        let ch0 = cosh4(imlo);
        let sh0 = sinh4(imlo);
        let (s1, c1) = sincos4(rehi);
        let ch1 = cosh4(imhi);
        let sh1 = sinh4(imhi);
        (
            (_mm256_mul_pd(c0, ch0), _mm256_mul_pd(c1, ch1)),
            (
                _mm256_sub_pd(_mm256_setzero_pd(), _mm256_mul_pd(s0, sh0)),
                _mm256_sub_pd(_mm256_setzero_pd(), _mm256_mul_pd(s1, sh1)),
            ),
        )
    }

    /// Safe 8-lane array wrapper for tests and micro-benchmarks.
    ///
    /// # Panics
    /// Panics when the host lacks AVX2/FMA.
    pub fn exp8(x: [f64; 8]) -> [f64; 8] {
        assert!(super::avx2_available());
        let mut out = [0.0f64; 8];
        unsafe {
            let lo = _mm256_loadu_pd(x.as_ptr());
            let hi = _mm256_loadu_pd(x.as_ptr().add(4));
            let (a, b) = exp_8(lo, hi);
            _mm256_storeu_pd(out.as_mut_ptr(), a);
            _mm256_storeu_pd(out.as_mut_ptr().add(4), b);
        }
        out
    }

    macro_rules! safe8_unary {
        ($name:ident, $inner:ident) => {
            /// Safe 8-lane array wrapper for tests/micro-benchmarks.
            ///
            /// # Panics
            /// Panics when the host lacks AVX2/FMA.
            pub fn $name(x: [f64; 8]) -> [f64; 8] {
                assert!(super::avx2_available());
                let mut out = [0.0f64; 8];
                unsafe {
                    let lo = _mm256_loadu_pd(x.as_ptr());
                    let hi = _mm256_loadu_pd(x.as_ptr().add(4));
                    let (a, b) = $inner(lo, hi);
                    _mm256_storeu_pd(out.as_mut_ptr(), a);
                    _mm256_storeu_pd(out.as_mut_ptr().add(4), b);
                }
                out
            }
        };
    }

    safe8_unary!(expm1_arr, expm1_8);
    safe8_unary!(log_arr, log_8);
    safe8_unary!(log1p_arr, log1p_8);
    safe8_unary!(sin_arr, sin_8);
    safe8_unary!(cos_arr, cos_8);
    safe8_unary!(tan_arr, tan_8);
    safe8_unary!(cot_arr, cot_8);
    safe8_unary!(sec_arr, sec_8);
    safe8_unary!(csc_arr, csc_8);
    safe8_unary!(atan_arr, atan_8);
    safe8_unary!(asin_arr, asin_8);
    safe8_unary!(sinh_arr, sinh_8);
    safe8_unary!(cosh_arr, cosh_8);
    safe8_unary!(tanh_arr, tanh_8);

    /// Safe 8-lane `powf` wrapper.
    ///
    /// # Panics
    /// Panics when the host lacks AVX2/FMA.
    pub fn powf8(a: [f64; 8], b: [f64; 8]) -> [f64; 8] {
        assert!(super::avx2_available());
        let mut out = [0.0f64; 8];
        unsafe {
            let alo = _mm256_loadu_pd(a.as_ptr());
            let ahi = _mm256_loadu_pd(a.as_ptr().add(4));
            let blo = _mm256_loadu_pd(b.as_ptr());
            let bhi = _mm256_loadu_pd(b.as_ptr().add(4));
            let (r0, r1) = powf_8(alo, ahi, blo, bhi);
            _mm256_storeu_pd(out.as_mut_ptr(), r0);
            _mm256_storeu_pd(out.as_mut_ptr().add(4), r1);
        }
        out
    }

    /// Safe 8-lane `LogSumExp2` wrapper.
    ///
    /// # Panics
    /// Panics when the host lacks AVX2/FMA.
    pub fn logsumexp2_8arr(a: [f64; 8], b: [f64; 8]) -> [f64; 8] {
        assert!(super::avx2_available());
        let mut out = [0.0f64; 8];
        unsafe {
            let alo = _mm256_loadu_pd(a.as_ptr());
            let ahi = _mm256_loadu_pd(a.as_ptr().add(4));
            let blo = _mm256_loadu_pd(b.as_ptr());
            let bhi = _mm256_loadu_pd(b.as_ptr().add(4));
            let (r0, r1) = logsumexp2_8(alo, ahi, blo, bhi);
            _mm256_storeu_pd(out.as_mut_ptr(), r0);
            _mm256_storeu_pd(out.as_mut_ptr().add(4), r1);
        }
        out
    }

    // ------------------------------------------------------------------
    // Phase 7B native-JIT helper entry points
    // ------------------------------------------------------------------
    //
    // The native code generator stores one 4-lane operand vector in its
    // stack scratch buffer and calls these `extern "sysv64"` functions. They
    // are the same verified kernels used by the interpreter, just with a
    // pointer ABI. AVX-512 blocks call each wrapper twice (lo/hi half).

    macro_rules! ptr4_unary {
        ($(#[$meta:meta])* $name:ident, $inner:ident) => {
            $(#[$meta])*
            ///
            /// # Safety
            /// Requires AVX2 + FMA; `inp`/`out` must point at 4 readable or
            /// writable `f64`s respectively.
            #[inline]
            #[target_feature(enable = "avx2,fma")]
            pub unsafe extern "sysv64" fn $name(inp: *const f64, out: *mut f64) {
                let x = _mm256_loadu_pd(inp);
                _mm256_storeu_pd(out, $inner(x));
            }
        };
    }

    ptr4_unary!(exp_ptr, exp4);
    ptr4_unary!(log_ptr, log4);
    ptr4_unary!(sinh_ptr, sinh4);
    ptr4_unary!(cosh_ptr, cosh4);
    ptr4_unary!(tanh_ptr, tanh4);
    ptr4_unary!(asin_ptr, asin4);

    /// Four-lane `sin`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn sin_ptr(inp: *const f64, out: *mut f64) {
        let (s, _) = sincos4(_mm256_loadu_pd(inp));
        _mm256_storeu_pd(out, s);
    }

    /// Four-lane `cos`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn cos_ptr(inp: *const f64, out: *mut f64) {
        let (_, c) = sincos4(_mm256_loadu_pd(inp));
        _mm256_storeu_pd(out, c);
    }

    /// Four-lane `tan`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn tan_ptr(inp: *const f64, out: *mut f64) {
        let (s, c) = sincos4(_mm256_loadu_pd(inp));
        _mm256_storeu_pd(out, _mm256_div_pd(s, c));
    }

    /// Four-lane `cot`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn cot_ptr(inp: *const f64, out: *mut f64) {
        let (s, c) = sincos4(_mm256_loadu_pd(inp));
        _mm256_storeu_pd(out, _mm256_div_pd(c, s));
    }

    /// Four-lane `sec`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn sec_ptr(inp: *const f64, out: *mut f64) {
        let (_, c) = sincos4(_mm256_loadu_pd(inp));
        _mm256_storeu_pd(out, _mm256_div_pd(splat(1.0), c));
    }

    /// Four-lane `csc`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn csc_ptr(inp: *const f64, out: *mut f64) {
        let (s, _) = sincos4(_mm256_loadu_pd(inp));
        _mm256_storeu_pd(out, _mm256_div_pd(splat(1.0), s));
    }

    /// Four-lane `atan`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn atan_ptr(inp: *const f64, out: *mut f64) {
        _mm256_storeu_pd(out, atan_fast(_mm256_loadu_pd(inp)));
    }

    /// Four-lane `powf`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn powf_ptr(a: *const f64, b: *const f64, out: *mut f64) {
        _mm256_storeu_pd(out, powf4(_mm256_loadu_pd(a), _mm256_loadu_pd(b)));
    }

    /// Four-lane `log(exp(a) + exp(b))`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn logsumexp2_ptr(a: *const f64, b: *const f64, out: *mut f64) {
        _mm256_storeu_pd(out, lse2_4(_mm256_loadu_pd(a), _mm256_loadu_pd(b)));
    }

    /// Four-lane complex `exp`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn cexp_ptr(
        re: *const f64,
        im: *const f64,
        out_re: *mut f64,
        out_im: *mut f64,
    ) {
        let zr = _mm256_loadu_pd(re);
        let zi = _mm256_loadu_pd(im);
        let m = exp4(zr);
        let (s, c) = sincos4(zi);
        _mm256_storeu_pd(out_re, _mm256_mul_pd(m, c));
        _mm256_storeu_pd(out_im, _mm256_mul_pd(m, s));
    }

    /// Four-lane complex `sin`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn csin_ptr(
        re: *const f64,
        im: *const f64,
        out_re: *mut f64,
        out_im: *mut f64,
    ) {
        let zr = _mm256_loadu_pd(re);
        let zi = _mm256_loadu_pd(im);
        let (sr, cr) = sincos4(zr);
        _mm256_storeu_pd(out_re, _mm256_mul_pd(sr, cosh4(zi)));
        _mm256_storeu_pd(out_im, _mm256_mul_pd(cr, sinh4(zi)));
    }

    /// Four-lane complex `cos`.
    ///
    /// # Safety
    /// Requires AVX2 + FMA and 4-element buffers.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe extern "sysv64" fn ccos_ptr(
        re: *const f64,
        im: *const f64,
        out_re: *mut f64,
        out_im: *mut f64,
    ) {
        let zr = _mm256_loadu_pd(re);
        let zi = _mm256_loadu_pd(im);
        let (sr, cr) = sincos4(zr);
        let out_i = _mm256_mul_pd(_mm256_sub_pd(_mm256_setzero_pd(), sr), sinh4(zi));
        _mm256_storeu_pd(out_re, _mm256_mul_pd(cr, cosh4(zi)));
        _mm256_storeu_pd(out_im, out_i);
    }
}

/// Whether the AVX2 + FMA kernel is usable at runtime.
#[cfg(target_arch = "x86_64")]
#[inline]
pub fn avx2_available() -> bool {
    std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
}
