//! Helper function table for the native x86-64 micro-JIT.
//!
//! The generated code calls these `extern "sysv64"` functions with one 4-lane
//! vector per operand stored in its aligned stack scratch. Real
//! transcendentals reuse the Phase 7A AVX2+FMA kernels; the generic complex
//! entries mirror the scalar interpreter so complex results agree with the
//! reference path. The complex-division cold path reproduces `cdiv4` exactly
//! (fast formula per safe lane, Smith scaling for extreme lanes).

use crate::interp::{eval_unary_complex, hypot2_complex, hypot2_f64, logsumexp2_complex};
use crate::ir::Opcode;
use crate::simd_eval::cdiv_smith;
use crate::simd_math::avx2 as avx;
use crate::x86_exec::JitHelperTable;

/// Process-wide helper table referenced by every emitted kernel.
pub static HELPERS: JitHelperTable = JitHelperTable {
    sin: avx::sin_ptr,
    cos: avx::cos_ptr,
    tan: avx::tan_ptr,
    cot: avx::cot_ptr,
    sec: avx::sec_ptr,
    csc: avx::csc_ptr,
    exp: avx::exp_ptr,
    log: avx::log_ptr,
    sinh: avx::sinh_ptr,
    cosh: avx::cosh_ptr,
    tanh: avx::tanh_ptr,
    asin: avx::asin_ptr,
    atan: avx::atan_ptr,
    powf: avx::powf_ptr,
    hypot2: hypot2_ptr,
    logsumexp2: avx::logsumexp2_ptr,
    complex_exp: avx::cexp_ptr,
    complex_sin: avx::csin_ptr,
    complex_cos: avx::ccos_ptr,
    complex_log: clog_ptr,
    complex_unary: complex_unary_ptr,
    complex_binary: complex_binary_ptr,
    cdiv_cold,
};

/// Reads four `f64`s from a pointer as an array.
///
/// # Safety
/// `p` must point at four readable `f64`s.
#[inline]
unsafe fn read4(p: *const f64) -> [f64; 4] {
    let mut out = [0.0f64; 4];
    std::ptr::copy_nonoverlapping(p, out.as_mut_ptr(), 4);
    out
}

/// Writes four `f64`s through a pointer.
///
/// # Safety
/// `p` must point at four writable `f64`s.
#[inline]
unsafe fn write4(p: *mut f64, v: [f64; 4]) {
    std::ptr::copy_nonoverlapping(v.as_ptr(), p, 4);
}

unsafe extern "sysv64" fn hypot2_ptr(a: *const f64, b: *const f64, out: *mut f64) {
    let a = read4(a);
    let b = read4(b);
    let mut r = [0.0f64; 4];
    for i in 0..4 {
        r[i] = hypot2_f64(a[i], b[i]);
    }
    write4(out, r);
}

unsafe extern "sysv64" fn clog_ptr(
    re: *const f64,
    im: *const f64,
    out_re: *mut f64,
    out_im: *mut f64,
) {
    let re = read4(re);
    let im = read4(im);
    let mut rr = [0.0f64; 4];
    let mut ri = [0.0f64; 4];
    for i in 0..4 {
        let z = crate::interp::clog([re[i], im[i]]);
        rr[i] = z[0];
        ri[i] = z[1];
    }
    write4(out_re, rr);
    write4(out_im, ri);
}

unsafe extern "sysv64" fn complex_unary_ptr(
    op: u32,
    re: *const f64,
    im: *const f64,
    out_re: *mut f64,
    out_im: *mut f64,
) {
    let op = Opcode::from_u8(op as u8).unwrap_or(Opcode::LoadInput);
    let re = read4(re);
    let im = read4(im);
    let mut rr = [0.0f64; 4];
    let mut ri = [0.0f64; 4];
    for i in 0..4 {
        let z = eval_unary_complex(op, [re[i], im[i]]);
        rr[i] = z[0];
        ri[i] = z[1];
    }
    write4(out_re, rr);
    write4(out_im, ri);
}

unsafe extern "sysv64" fn complex_binary_ptr(
    op: u32,
    a_re: *const f64,
    a_im: *const f64,
    b_re: *const f64,
    b_im: *const f64,
    out_re: *mut f64,
    out_im: *mut f64,
) {
    let op = Opcode::from_u8(op as u8).unwrap_or(Opcode::LoadInput);
    let ar = read4(a_re);
    let ai = read4(a_im);
    let br = read4(b_re);
    let bi = read4(b_im);
    let mut rr = [0.0f64; 4];
    let mut ri = [0.0f64; 4];
    for i in 0..4 {
        let z = match op {
            Opcode::Hypot2 => hypot2_complex([ar[i], ai[i]], [br[i], bi[i]]),
            Opcode::LogSumExp2 => logsumexp2_complex([ar[i], ai[i]], [br[i], bi[i]]),
            // `Powf` is the only other complex binary opcode today.
            _ => crate::interp::cpowf([ar[i], ai[i]], [br[i], bi[i]]),
        };
        rr[i] = z[0];
        ri[i] = z[1];
    }
    write4(out_re, rr);
    write4(out_im, ri);
}

/// Exact lane-wise complex division used when the vector fast path sees an
/// under/overflowing denominator.
///
/// Mirrors [`crate::simd_eval::cdiv4`]: safe lanes keep the direct FMA
/// formula, extreme lanes switch to Smith's scaling. Taking `lanes` as a
/// runtime argument lets the AVX-512 tier pass all eight lanes in one call.
unsafe extern "sysv64" fn cdiv_cold(
    a_re: *const f64,
    a_im: *const f64,
    b_re: *const f64,
    b_im: *const f64,
    out_re: *mut f64,
    out_im: *mut f64,
    lanes: usize,
) {
    use crate::fma::fast_fma;
    for i in 0..lanes {
        let ar = *a_re.add(i);
        let ai = *a_im.add(i);
        let br = *b_re.add(i);
        let bi = *b_im.add(i);
        let den = fast_fma(br, br, bi * bi);
        if den.is_finite() && den >= f64::MIN_POSITIVE {
            *out_re.add(i) = fast_fma(ar, br, ai * bi) / den;
            *out_im.add(i) = fast_fma(ai, br, -(ar * bi)) / den;
        } else {
            let z = cdiv_smith([ar, ai], [br, bi]);
            *out_re.add(i) = z[0];
            *out_im.add(i) = z[1];
        }
    }
}
