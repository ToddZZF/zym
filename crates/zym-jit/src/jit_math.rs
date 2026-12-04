//! Read-only constant pool shared by the native inline transcendentals.
//!
//! The native code generator materializes the Phase 7A (`simd_math`) constants
//! once, in a single 64-byte-aligned static. Every constant is *replicated
//! across all eight `f64` lanes* of its 64-byte slot, so a plain 256/512-bit
//! load of the slot is exactly the broadcast the kernels need — the generated
//! code can therefore use the constant directly as an `m256`/`m512` operand of
//! any arithmetic instruction, not only of `vbroadcastsd`.
//!
//! The pool pointer arrives inside [`crate::x86_exec::JitCallArgs`], so no
//! extra argument register is consumed per call and no constant is
//! re-materialized per instruction.
//!
//! Every value here is the *same* constant object the interpreter kernels use,
//! which keeps the inline fast path bit-comparable with Phase 7A.

use crate::simd_math::{
    COS_C, EXPM1_C, EXP_C, FRAC_2_PI, LN2_HI, LN2_LO, LOG2E, LOG_C, MAGIC, MAGIC_52, MIN_NORMAL,
    PIO2_1, PIO2_2, PIO2_3, PIO2_4, SIN_C,
};

/// `sqrt(2)`, the mantissa fold point of the `log` kernel.
const SQRT2: f64 = std::f64::consts::SQRT_2;

/// Lanes replicated per pool slot (the AVX-512 width, so AVX2 slots hold two
/// redundant halves).
pub const POOL_LANES: usize = 8;

/// Replicates `v` across one slot.
const fn rep(v: f64) -> [f64; POOL_LANES] {
    [v; POOL_LANES]
}

/// Replicates a coefficient table, one slot per coefficient.
const fn rep_arr<const N: usize>(src: [f64; N]) -> [[f64; POOL_LANES]; N] {
    let mut out = [[0.0; POOL_LANES]; N];
    let mut i = 0;
    while i < N {
        out[i] = [src[i]; POOL_LANES];
        i += 1;
    }
    out
}

/// One 64-byte-aligned block per broadcast constant.
///
/// `#[repr(C)]` plus the explicit field order makes every field reachable at a
/// compile-time byte offset (`offset_of!`), which is what the code generator
/// uses to address it relative to the pool base. Each field is exactly one
/// 64-byte slot, so consecutive offsets differ by [`POOL_LANES`] `f64`s.
#[repr(C, align(64))]
pub struct JitMathConstPool {
    // Shared scalars and masks.
    pub one: [f64; POOL_LANES],
    pub two: [f64; POOL_LANES],
    pub half: [f64; POOL_LANES],
    pub neg_half: [f64; POOL_LANES],
    pub zero: [f64; POOL_LANES],
    pub sign_mask: [f64; POOL_LANES],
    pub abs_mask: [f64; POOL_LANES],
    // Guard bounds.
    pub exp_bound: [f64; POOL_LANES],
    pub tanh_sat: [f64; POOL_LANES],
    pub tanh_small: [f64; POOL_LANES],
    pub sin_bound: [f64; POOL_LANES],
    // Range reduction.
    pub magic: [f64; POOL_LANES],
    pub magic52: [f64; POOL_LANES],
    pub log2e: [f64; POOL_LANES],
    pub ln2_hi: [f64; POOL_LANES],
    pub ln2_lo: [f64; POOL_LANES],
    pub exp_pow2_bias: [f64; POOL_LANES],
    pub exp_mant_mask: [f64; POOL_LANES],
    pub exp_field_mask: [f64; POOL_LANES],
    pub exp_one_bits: [f64; POOL_LANES],
    pub exp_gen_bits: [f64; POOL_LANES],
    pub sqrt2: [f64; POOL_LANES],
    pub inf: [f64; POOL_LANES],
    pub min_normal: [f64; POOL_LANES],
    pub one_thousand_twenty_three: [f64; POOL_LANES],
    pub frac_2_pi: [f64; POOL_LANES],
    pub pio2_1: [f64; POOL_LANES],
    pub pio2_2: [f64; POOL_LANES],
    pub pio2_3: [f64; POOL_LANES],
    pub pio2_4: [f64; POOL_LANES],
    // Polynomial coefficients (Phase 7A minimax/Taylor).
    pub exp_c: [[f64; POOL_LANES]; 15],
    pub expm1_c: [[f64; POOL_LANES]; 17],
    pub log_c: [[f64; POOL_LANES]; 9],
    pub sin_c: [[f64; POOL_LANES]; 8],
    pub cos_c: [[f64; POOL_LANES]; 8],
}

/// The process-wide constant pool referenced by every native kernel.
pub static JIT_MATH_CONSTS: JitMathConstPool = JitMathConstPool {
    one: rep(1.0),
    two: rep(2.0),
    half: rep(0.5),
    neg_half: rep(-0.5),
    zero: rep(0.0),
    sign_mask: rep(f64::from_bits(0x8000_0000_0000_0000)),
    abs_mask: rep(f64::from_bits(0x7FFF_FFFF_FFFF_FFFF)),
    exp_bound: rep(708.0),
    tanh_sat: rep(20.0),
    tanh_small: rep(0.25),
    sin_bound: rep(1_048_576.0),
    magic: rep(MAGIC),
    magic52: rep(MAGIC_52),
    log2e: rep(LOG2E),
    ln2_hi: rep(LN2_HI),
    ln2_lo: rep(LN2_LO),
    exp_pow2_bias: rep(4503599627371519.0),
    exp_mant_mask: rep(f64::from_bits(0x000F_FFFF_FFFF_FFFF)),
    exp_field_mask: rep(f64::from_bits(0x0000_0000_0000_07FF)),
    exp_one_bits: rep(f64::from_bits(0x3FF0_0000_0000_0000)),
    exp_gen_bits: rep(f64::from_bits(0x4330_0000_0000_0000)),
    sqrt2: rep(SQRT2),
    inf: rep(f64::INFINITY),
    min_normal: rep(MIN_NORMAL),
    one_thousand_twenty_three: rep(1023.0),
    frac_2_pi: rep(FRAC_2_PI),
    pio2_1: rep(PIO2_1),
    pio2_2: rep(PIO2_2),
    pio2_3: rep(PIO2_3),
    pio2_4: rep(PIO2_4),
    exp_c: rep_arr(EXP_C),
    expm1_c: rep_arr(EXPM1_C),
    log_c: rep_arr(LOG_C),
    sin_c: rep_arr(SIN_C),
    cos_c: rep_arr(COS_C),
};

/// Pool base address handed to the emitted code.
#[inline]
pub fn const_pool_ptr() -> *const f64 {
    &JIT_MATH_CONSTS as *const JitMathConstPool as *const f64
}

macro_rules! offsets {
    ($($konst:ident => $field:ident),* $(,)?) => {
        $(
            pub(crate) const $konst: i32 =
                std::mem::offset_of!(JitMathConstPool, $field) as i32;
        )*
    };
}

offsets!(
    C_ONE => one,
    C_TWO => two,
    C_HALF => half,
    C_NEG_HALF => neg_half,
    C_ZERO => zero,
    C_SIGN_MASK => sign_mask,
    C_ABS_MASK => abs_mask,
    C_EXP_BOUND => exp_bound,
    C_TANH_SAT => tanh_sat,
    C_TANH_SMALL => tanh_small,
    C_SIN_BOUND => sin_bound,
    C_MAGIC => magic,
    C_MAGIC52 => magic52,
    C_LOG2E => log2e,
    C_LN2_HI => ln2_hi,
    C_LN2_LO => ln2_lo,
    C_EXP_POW2_BIAS => exp_pow2_bias,
    C_EXP_MANT_MASK => exp_mant_mask,
    C_EXP_FIELD_MASK => exp_field_mask,
    C_EXP_ONE_BITS => exp_one_bits,
    C_EXP_GEN_BITS => exp_gen_bits,
    C_SQRT2 => sqrt2,
    C_INF => inf,
    C_MIN_NORMAL => min_normal,
    C_ONE_THOUSAND_TWENTY_THREE => one_thousand_twenty_three,
    C_FRAC_2_PI => frac_2_pi,
    C_PIO2_1 => pio2_1,
    C_PIO2_2 => pio2_2,
    C_PIO2_3 => pio2_3,
    C_PIO2_4 => pio2_4,
    C_EXP_C => exp_c,
    C_EXPM1_C => expm1_c,
    C_LOG_C => log_c,
    C_SIN_C => sin_c,
    C_COS_C => cos_c,
);

/// Byte offset of `array[index]` for a pool array constant.
#[inline]
pub(crate) fn array_elem(base: i32, index: usize) -> i32 {
    base + 8 * POOL_LANES as i32 * index as i32
}
