//! Fused-multiply-add policy.
//!
//! Wasm has no hardware FMA (the `fma` opcode is a relaxed-SIMD proposal not
//! enabled here), so `f64::mul_add` lowers to `compiler_builtins`' exact
//! software `fma` plus `__multi3` u128 emulation. Profiling the complex Bode
//! sweep showed that path consuming ~36% of the kernel. On `wasm32` the
//! numerically cheap `a * b + c` is used instead; native targets keep the
//! hardware/libm `mul_add` unchanged, so their results and AVX2/FMA kernels
//! are untouched.

/// `a * b + c`, with a hardware/libm FMA on native targets.
#[inline(always)]
pub(crate) fn fast_fma(a: f64, b: f64, c: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        a * b + c
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        a.mul_add(b, c)
    }
}
