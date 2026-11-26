//! Tier-1 SoA batch evaluators.
//!
//! * `wide::f64x4` portable 4-lane kernel;
//! * runtime-dispatched AVX2 + FMA kernel on `x86_64` (`_mm256_fmadd_pd` for
//!   `FmaAcc`) that evaluates 32 points per instruction visit (four independent
//!   8-lane groups) so the per-opcode dispatch branch is amortized over 4x
//!   more work — this is what keeps long programs like the 525-instruction
//!   shared-pair DAG from being dominated by branch mispredictions;
//! * a persistent process-wide worker pool (width taken from Rayon, so
//!   `RAYON_NUM_THREADS` is honoured) that partitions `PAR_CHUNK = 4096`
//!   columns for `n_pts >= 8192`, with one thread-local scratch block per
//!   worker (zero allocations). Workers spin briefly between jobs because
//!   waking parked threads costs ~60 us each on WSL2, which would dominate a
//!   sub-millisecond batch.
//!
//! Inputs are column-major SoA: `inputs[var][point]`. Transcendental ops fall
//! back to scalar `f64` libm per lane so results stay bit-identical across
//! kernels.

use std::cell::RefCell;

use rayon::prelude::*;
use wide::{f64x4, CmpEq};

use crate::interp::{hypot2_complex, hypot2_f64, logsumexp2_complex, logsumexp2_f64};
use crate::ir::{eval_unary_f64, powi_f64, FlatProgram, Instr8, Opcode};
use crate::JitError;

/// Column chunk size handed to one worker. Smaller chunks balance the
/// transcendental-heavy medium batch across all cores; 1024 won the p4.2
/// A/B (2048/3072/4096/8192/16384) for both 65k and 1M points.
pub const PAR_CHUNK: usize = 1024;
/// Minimum point count before the batch is parallelized.
pub const PARALLEL_MIN_PTS: usize = 8192;
/// Minimum point count for the Tier-1 SIMD path in the facade.
pub const SIMD_MIN_PTS: usize = 4;

/// Points evaluated per AVX2 instruction visit (four independent 8-lane
/// groups). The scratch stride matches so the scalar tail can reuse lane 0 of
/// every slot.
const AVX2_UNROLL: usize = 4;

/// One 64-byte cache line of scratch. Keeping the block aligned means every
/// 32-byte AVX2 load/store of a point group stays inside one cache line.
#[repr(align(64))]
#[derive(Clone, Copy)]
struct ScratchLine(
    // Read and written through the raw f64 view in `with_scratch`.
    #[allow(dead_code)] [f64; 8],
);

thread_local! {
    /// `num_slots * AVX2_UNROLL` cache lines per worker. The unrolled AVX2
    /// kernel uses stride 32 f64s, the 4-lane kernel stride 4, and scalar
    /// tails lane 0 of each slot.
    static SCRATCH: RefCell<Vec<ScratchLine>> = const { RefCell::new(Vec::new()) };
}

fn with_scratch<R>(slots: usize, f: impl FnOnce(&mut [f64]) -> R) -> R {
    SCRATCH.with(|cell| {
        let mut buf = cell.borrow_mut();
        let lines = slots.saturating_mul(AVX2_UNROLL);
        if buf.len() < lines {
            buf.resize(lines, ScratchLine([0.0; 8]));
        }
        let n = lines * 8;
        // SAFETY: `ScratchLine` is `repr(align(64))` over exactly eight f64s,
        // so the allocation is a contiguous, 64-byte-aligned f64 block.
        let scratch = unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<f64>(), n) };
        f(scratch)
    })
}

fn validate_batch(
    program: &FlatProgram,
    inputs: &[&[f64]],
    outputs: &[&mut [f64]],
) -> Result<usize, JitError> {
    program.validate()?;
    if inputs.len() != program.n_inputs {
        return Err(JitError::InputMismatch {
            expected: program.n_inputs,
            got: inputs.len(),
        });
    }
    if outputs.len() != program.output_slots.len() {
        return Err(JitError::OutputMismatch {
            expected: program.output_slots.len(),
            got: outputs.len(),
        });
    }
    if !program.complex_consts.is_empty() {
        return Err(JitError::UnsupportedOp {
            op: "complex constant in the real SIMD evaluator",
        });
    }
    let n_pts = inputs
        .iter()
        .map(|c| c.len())
        .chain(outputs.iter().map(|c| c.len()))
        .max()
        .unwrap_or(0);
    for (i, c) in inputs.iter().enumerate() {
        if c.len() != n_pts {
            return Err(JitError::ColumnLength {
                column: i,
                expected: n_pts,
                got: c.len(),
            });
        }
    }
    for (i, c) in outputs.iter().enumerate() {
        if c.len() != n_pts {
            return Err(JitError::ColumnLength {
                column: i,
                expected: n_pts,
                got: c.len(),
            });
        }
    }
    Ok(n_pts)
}

/// Output column pointers shared between Rayon workers.
struct OutCols {
    ptrs: Vec<*mut f64>,
}

// SAFETY: every worker writes a disjoint point range of every column, and the
// ranges never overlap because `PAR_CHUNK` partitions `0..n_pts`.
unsafe impl Send for OutCols {}
unsafe impl Sync for OutCols {}

fn collect_cols(outputs: &mut [&mut [f64]]) -> OutCols {
    OutCols {
        ptrs: outputs.iter_mut().map(|o| o.as_mut_ptr()).collect(),
    }
}

/// Evaluates a program over a SoA batch, choosing the 8-lane AVX2 kernel when
/// available and the portable 4-lane `wide` kernel otherwise.
pub fn eval_batch(
    program: &FlatProgram,
    inputs: &[&[f64]],
    outputs: &mut [&mut [f64]],
) -> Result<(), JitError> {
    let n_pts = validate_batch(program, inputs, outputs)?;
    if n_pts == 0 {
        return Ok(());
    }
    let cols = collect_cols(outputs);
    if n_pts >= PARALLEL_MIN_PTS {
        // The persistent zym-core pool honours RAYON_NUM_THREADS and avoids
        // paying a parked-thread wake for every 4096-point chunk.
        let chunk = PAR_CHUNK;
        let n_chunks = n_pts.div_ceil(chunk);
        zym_core::for_each(n_chunks, |ci| {
            let start = ci * chunk;
            let end = (start + chunk).min(n_pts);
            with_scratch(program.scratch_len(), |scratch| {
                run_range(program, inputs, &cols, start, end, scratch);
            });
        });
        return Ok(());
    }
    with_scratch(program.scratch_len(), |scratch| {
        run_range(program, inputs, &cols, 0, n_pts, scratch);
    });
    Ok(())
}

fn run_range(
    program: &FlatProgram,
    inputs: &[&[f64]],
    out: &OutCols,
    start: usize,
    end: usize,
    scratch: &mut [f64],
) {
    if end <= start {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if avx2_fma_available() {
            // SAFETY: the feature check above guarantees the required CPU
            // features and `scratch` has room for stride-8 slots.
            unsafe { eval_range_avx2(program, inputs, out, start, end, scratch) };
            return;
        }
    }
    eval_range_wide4(program, inputs, out, start, end, scratch);
}

// ----------------------------------------------------------------------
// Portable 4-lane `wide` kernel
// ----------------------------------------------------------------------

const WIDE: usize = 4;

#[inline(always)]
fn load4(scratch: &[f64], slot: u16) -> f64x4 {
    let b = slot as usize * WIDE;
    f64x4::new([scratch[b], scratch[b + 1], scratch[b + 2], scratch[b + 3]])
}

#[inline(always)]
fn store4(scratch: &mut [f64], slot: u16, v: f64x4) {
    let b = slot as usize * WIDE;
    let a = v.to_array();
    scratch[b..b + 4].copy_from_slice(&a);
}

fn powi4(mut base: f64x4, k: i32) -> f64x4 {
    if k == 0 {
        return f64x4::splat(1.0);
    }
    let neg = k < 0;
    let mut e = k.unsigned_abs();
    let mut acc = f64x4::splat(1.0);
    while e > 0 {
        if e & 1 == 1 {
            acc *= base;
        }
        e >>= 1;
        if e > 0 {
            base *= base;
        }
    }
    if neg {
        f64x4::splat(1.0) / acc
    } else {
        acc
    }
}

fn unary4(op: Opcode, v: f64x4) -> f64x4 {
    let a = v.to_array();
    f64x4::new([
        eval_unary_f64(op, a[0]),
        eval_unary_f64(op, a[1]),
        eval_unary_f64(op, a[2]),
        eval_unary_f64(op, a[3]),
    ])
}

#[inline]
fn hypot2_wide4(a: f64x4, b: f64x4) -> f64x4 {
    let one = f64x4::splat(1.0);
    let zero = f64x4::splat(0.0);
    let nan_mask = a.is_nan() | b.is_nan();
    let ax = a.abs();
    let bx = b.abs();
    let hi = ax.max(bx);
    let lo = ax.min(bx);
    // Lift a zero denominator to one: `0 * sqrt(1 + 0)` is still zero while
    // avoiding the `0/0` NaN.
    // `f64x4::blend(mask, t, f)` selects `t` where the mask lane is set.
    let safe_hi = hi.cmp_eq(zero).blend(one, hi);
    let r = lo / safe_hi;
    let res = hi * (one + r * r).sqrt();
    nan_mask.blend((a - a) + (b - b), res)
}

#[inline]
fn lse2_wide4(a: f64x4, b: f64x4) -> f64x4 {
    let one = f64x4::splat(1.0);
    let nan_mask = a.is_nan() | b.is_nan();
    let hi = a.max(b);
    let lo = a.min(b);
    let res = hi + (one + (lo - hi).exp()).ln();
    let res = hi.is_finite().blend(res, hi);
    nan_mask.blend((a - a) + (b - b), res)
}

fn eval_range_wide4(
    program: &FlatProgram,
    inputs: &[&[f64]],
    out: &OutCols,
    start: usize,
    end: usize,
    scratch: &mut [f64],
) {
    let mut p = start;
    while p + WIDE <= end {
        for ins in &program.instrs {
            exec_wide4(program, ins, inputs, p, scratch);
        }
        for (o, &slot) in program.output_slots.iter().enumerate() {
            let a = load4(scratch, slot).to_array();
            // SAFETY: `p + WIDE <= end <= n_pts` and chunks are disjoint.
            unsafe {
                std::ptr::copy_nonoverlapping(a.as_ptr(), out.ptrs[o].add(p), WIDE);
            }
        }
        p += WIDE;
    }
    if p < end {
        // Remaining 1..3 points: per-point scalar evaluation with stride 4.
        for q in p..end {
            eval_point_soa(program, inputs, q, out, scratch, WIDE);
        }
    }
}

fn exec_wide4(
    program: &FlatProgram,
    ins: &Instr8,
    inputs: &[&[f64]],
    p: usize,
    scratch: &mut [f64],
) {
    let dst = ins.dst;
    match ins.op_kind().expect("validated opcode") {
        Opcode::LoadInput => {
            let col = inputs[ins.src0 as usize];
            store4(
                scratch,
                dst,
                f64x4::new([col[p], col[p + 1], col[p + 2], col[p + 3]]),
            );
        }
        Opcode::LoadConst => {
            let v = program.consts[ins.src0 as usize];
            store4(scratch, dst, f64x4::splat(v));
        }
        Opcode::Add => {
            let v = load4(scratch, ins.src0) + load4(scratch, ins.src1);
            store4(scratch, dst, v);
        }
        Opcode::Sub => {
            let v = load4(scratch, ins.src0) - load4(scratch, ins.src1);
            store4(scratch, dst, v);
        }
        Opcode::Mul => {
            let v = load4(scratch, ins.src0) * load4(scratch, ins.src1);
            store4(scratch, dst, v);
        }
        Opcode::Div => {
            let v = load4(scratch, ins.src0) / load4(scratch, ins.src1);
            store4(scratch, dst, v);
        }
        Opcode::FmaAcc => {
            let v = load4(scratch, ins.src0).mul_add(load4(scratch, ins.src1), load4(scratch, dst));
            store4(scratch, dst, v);
        }
        Opcode::Hypot2 => {
            let v = hypot2_wide4(load4(scratch, ins.src0), load4(scratch, ins.src1));
            store4(scratch, dst, v);
        }
        Opcode::LogSumExp2 => {
            let v = lse2_wide4(load4(scratch, ins.src0), load4(scratch, ins.src1));
            store4(scratch, dst, v);
        }
        Opcode::Powi => {
            let v = powi4(load4(scratch, ins.src0), ins.exponent() as i32);
            store4(scratch, dst, v);
        }
        Opcode::Powf => {
            let a = load4(scratch, ins.src0).to_array();
            let b = load4(scratch, ins.src1).to_array();
            store4(
                scratch,
                dst,
                f64x4::new([
                    a[0].powf(b[0]),
                    a[1].powf(b[1]),
                    a[2].powf(b[2]),
                    a[3].powf(b[3]),
                ]),
            );
        }
        op => {
            let v = unary4(op, load4(scratch, ins.src0));
            store4(scratch, dst, v);
        }
    }
}

/// Allocation-free per-point evaluation over SoA inputs. `stride` is the
/// scratch lane stride (4 or 8); lane 0 is the live value.
fn eval_point_soa(
    program: &FlatProgram,
    inputs: &[&[f64]],
    point: usize,
    out: &OutCols,
    scratch: &mut [f64],
    stride: usize,
) {
    for ins in &program.instrs {
        let dst = ins.dst as usize * stride;
        let s0 = ins.src0 as usize * stride;
        let s1 = ins.src1 as usize * stride;
        match ins.op_kind().expect("validated opcode") {
            Opcode::LoadInput => scratch[dst] = inputs[ins.src0 as usize][point],
            Opcode::LoadConst => scratch[dst] = program.consts[ins.src0 as usize],
            Opcode::Add => scratch[dst] = scratch[s0] + scratch[s1],
            Opcode::Sub => scratch[dst] = scratch[s0] - scratch[s1],
            Opcode::Mul => scratch[dst] = scratch[s0] * scratch[s1],
            Opcode::Div => scratch[dst] = scratch[s0] / scratch[s1],
            Opcode::FmaAcc => {
                scratch[dst] = scratch[s0].mul_add(scratch[s1], scratch[dst]);
            }
            Opcode::Hypot2 => {
                scratch[dst] = hypot2_f64(scratch[s0], scratch[s1]);
            }
            Opcode::LogSumExp2 => {
                scratch[dst] = logsumexp2_f64(scratch[s0], scratch[s1]);
            }
            Opcode::Powi => {
                scratch[dst] = powi_f64(scratch[s0], ins.exponent() as i32);
            }
            Opcode::Powf => {
                scratch[dst] = scratch[s0].powf(scratch[s1]);
            }
            op => {
                scratch[dst] = eval_unary_f64(op, scratch[s0]);
            }
        }
    }
    for (o, &slot) in program.output_slots.iter().enumerate() {
        // SAFETY: `point < n_pts` and chunks are disjoint.
        unsafe {
            *out.ptrs[o].add(point) = scratch[slot as usize * stride];
        }
    }
}

// ----------------------------------------------------------------------
// AVX2 + FMA 8-lane kernel
// ----------------------------------------------------------------------

#[cfg(target_arch = "x86_64")]
#[inline]
fn avx2_fma_available() -> bool {
    std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn ld4(ptr: *const f64) -> (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d) {
    use std::arch::x86_64::*;
    (_mm256_loadu_pd(ptr), _mm256_loadu_pd(ptr.add(4)))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn st4(ptr: *mut f64, lo: std::arch::x86_64::__m256d, hi: std::arch::x86_64::__m256d) {
    use std::arch::x86_64::*;
    _mm256_storeu_pd(ptr, lo);
    _mm256_storeu_pd(ptr.add(4), hi);
}

/// Slots are laid out as `AVX2_UNROLL` interleaved 8-lane point groups.
#[cfg(target_arch = "x86_64")]
const AVX2_LANES: usize = 8;
#[cfg(target_arch = "x86_64")]
const AVX2_STRIDE: usize = AVX2_LANES * AVX2_UNROLL;
#[cfg(target_arch = "x86_64")]
const OP_LOAD_INPUT: u8 = Opcode::LoadInput as u8;
#[cfg(target_arch = "x86_64")]
const OP_LOAD_CONST: u8 = Opcode::LoadConst as u8;
#[cfg(target_arch = "x86_64")]
const OP_ADD: u8 = Opcode::Add as u8;
#[cfg(target_arch = "x86_64")]
const OP_SUB: u8 = Opcode::Sub as u8;
#[cfg(target_arch = "x86_64")]
const OP_MUL: u8 = Opcode::Mul as u8;
#[cfg(target_arch = "x86_64")]
const OP_DIV: u8 = Opcode::Div as u8;
#[cfg(target_arch = "x86_64")]
const OP_FMA_ACC: u8 = Opcode::FmaAcc as u8;
#[cfg(target_arch = "x86_64")]
const OP_NEG: u8 = Opcode::Neg as u8;
#[cfg(target_arch = "x86_64")]
const OP_RECIP: u8 = Opcode::Recip as u8;
#[cfg(target_arch = "x86_64")]
const OP_SQUARE: u8 = Opcode::Square as u8;
#[cfg(target_arch = "x86_64")]
const OP_POWI: u8 = Opcode::Powi as u8;
#[cfg(target_arch = "x86_64")]
const OP_POWF: u8 = Opcode::Powf as u8;
#[cfg(target_arch = "x86_64")]
const OP_HYPOT2: u8 = Opcode::Hypot2 as u8;
#[cfg(target_arch = "x86_64")]
const OP_LOGSUMEXP2: u8 = Opcode::LogSumExp2 as u8;

/// Executes one instruction for `$groups` independent 8-lane point groups that
/// share the same scratch block. The group bound is a literal at every call
/// site, so the opcode-dispatch branch is paid once per group batch instead of
/// once per 8 points; on a 525-instruction DAG that is the difference between
/// ~50% branch-misprediction overhead and a small fixed cost.
#[cfg(target_arch = "x86_64")]
macro_rules! exec_avx2 {
    ($ins:expr, $groups:expr, $p0:expr, $base:expr, $in_base:expr, $consts:expr) => {{
        let ins = $ins;
        let p0: usize = $p0;
        let mut g: usize = 0;
        if ins.op == OP_MUL {
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                let (b0, b1) = ld4($base.add(ins.src1 as usize * AVX2_STRIDE + off));
                st4(dst, _mm256_mul_pd(a0, b0), _mm256_mul_pd(a1, b1));
                g += 1;
            }
        } else if ins.op == OP_ADD {
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                let (b0, b1) = ld4($base.add(ins.src1 as usize * AVX2_STRIDE + off));
                st4(dst, _mm256_add_pd(a0, b0), _mm256_add_pd(a1, b1));
                g += 1;
            }
        } else if ins.op == OP_FMA_ACC {
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                let (b0, b1) = ld4($base.add(ins.src1 as usize * AVX2_STRIDE + off));
                let (c0, c1) = ld4(dst);
                st4(
                    dst,
                    _mm256_fmadd_pd(a0, b0, c0),
                    _mm256_fmadd_pd(a1, b1, c1),
                );
                g += 1;
            }
        } else if ins.op == OP_SQUARE {
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                st4(dst, _mm256_mul_pd(a0, a0), _mm256_mul_pd(a1, a1));
                g += 1;
            }
        } else if ins.op == OP_NEG {
            let sign = _mm256_set1_pd(-0.0);
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                st4(dst, _mm256_xor_pd(a0, sign), _mm256_xor_pd(a1, sign));
                g += 1;
            }
        } else if ins.op == OP_RECIP {
            let one = _mm256_set1_pd(1.0);
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                st4(dst, _mm256_div_pd(one, a0), _mm256_div_pd(one, a1));
                g += 1;
            }
        } else if ins.op == OP_HYPOT2 {
            let one = _mm256_set1_pd(1.0);
            let zero = _mm256_setzero_pd();
            let sign = _mm256_set1_pd(-0.0);
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                let (b0, b1) = ld4($base.add(ins.src1 as usize * AVX2_STRIDE + off));
                let ax0 = _mm256_andnot_pd(sign, a0);
                let ax1 = _mm256_andnot_pd(sign, a1);
                let bx0 = _mm256_andnot_pd(sign, b0);
                let bx1 = _mm256_andnot_pd(sign, b1);
                let hi0 = _mm256_max_pd(ax0, bx0);
                let hi1 = _mm256_max_pd(ax1, bx1);
                let lo0 = _mm256_min_pd(ax0, bx0);
                let lo1 = _mm256_min_pd(ax1, bx1);
                let eq0 = _mm256_cmp_pd(hi0, zero, _CMP_EQ_OQ);
                let eq1 = _mm256_cmp_pd(hi1, zero, _CMP_EQ_OQ);
                let safe0 = _mm256_blendv_pd(hi0, one, eq0);
                let safe1 = _mm256_blendv_pd(hi1, one, eq1);
                let r0 = _mm256_div_pd(lo0, safe0);
                let r1 = _mm256_div_pd(lo1, safe1);
                let res0 = _mm256_mul_pd(hi0, _mm256_sqrt_pd(_mm256_fmadd_pd(r0, r0, one)));
                let res1 = _mm256_mul_pd(hi1, _mm256_sqrt_pd(_mm256_fmadd_pd(r1, r1, one)));
                let nan0 = _mm256_or_pd(
                    _mm256_cmp_pd(a0, a0, _CMP_UNORD_Q),
                    _mm256_cmp_pd(b0, b0, _CMP_UNORD_Q),
                );
                let nan1 = _mm256_or_pd(
                    _mm256_cmp_pd(a1, a1, _CMP_UNORD_Q),
                    _mm256_cmp_pd(b1, b1, _CMP_UNORD_Q),
                );
                let nanv0 = _mm256_add_pd(_mm256_sub_pd(a0, a0), _mm256_sub_pd(b0, b0));
                let nanv1 = _mm256_add_pd(_mm256_sub_pd(a1, a1), _mm256_sub_pd(b1, b1));
                st4(
                    dst,
                    _mm256_blendv_pd(res0, nanv0, nan0),
                    _mm256_blendv_pd(res1, nanv1, nan1),
                );
                g += 1;
            }
        } else if ins.op == OP_LOGSUMEXP2 {
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                let (b0, b1) = ld4($base.add(ins.src1 as usize * AVX2_STRIDE + off));
                let mut av = [0.0f64; AVX2_LANES];
                let mut bv = [0.0f64; AVX2_LANES];
                _mm256_storeu_pd(av.as_mut_ptr(), a0);
                _mm256_storeu_pd(av.as_mut_ptr().add(4), a1);
                _mm256_storeu_pd(bv.as_mut_ptr(), b0);
                _mm256_storeu_pd(bv.as_mut_ptr().add(4), b1);
                for i in 0..AVX2_LANES {
                    av[i] = logsumexp2_f64(av[i], bv[i]);
                }
                st4(
                    dst,
                    _mm256_loadu_pd(av.as_ptr()),
                    _mm256_loadu_pd(av.as_ptr().add(4)),
                );
                g += 1;
            }
        } else if ins.op == OP_POWI {
            while g < $groups {
                let off = g * AVX2_LANES;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let (a0, a1) = ld4($base.add(ins.src0 as usize * AVX2_STRIDE + off));
                let e = ins.exponent() as i32;
                st4(dst, powi_avx2(a0, e), powi_avx2(a1, e));
                g += 1;
            }
        } else {
            while g < $groups {
                let off = g * AVX2_LANES;
                let p = p0 + off;
                let dst = $base.add(ins.dst as usize * AVX2_STRIDE + off);
                let a_ptr = $base.add(ins.src0 as usize * AVX2_STRIDE + off);
                let b_ptr = $base.add(ins.src1 as usize * AVX2_STRIDE + off);
                match ins.op {
                    OP_LOAD_INPUT => {
                        let col = (*$in_base.add(ins.src0 as usize)).add(p);
                        let (lo, hi) = ld4(col);
                        st4(dst, lo, hi);
                    }
                    OP_LOAD_CONST => {
                        let v = _mm256_set1_pd(*$consts.add(ins.src0 as usize));
                        st4(dst, v, v);
                    }
                    OP_SUB => {
                        let (a0, a1) = ld4(a_ptr);
                        let (b0, b1) = ld4(b_ptr);
                        st4(dst, _mm256_sub_pd(a0, b0), _mm256_sub_pd(a1, b1));
                    }
                    OP_DIV => {
                        let (a0, a1) = ld4(a_ptr);
                        let (b0, b1) = ld4(b_ptr);
                        st4(dst, _mm256_div_pd(a0, b0), _mm256_div_pd(a1, b1));
                    }
                    OP_POWF => {
                        let (a0, a1) = ld4(a_ptr);
                        let (b0, b1) = ld4(b_ptr);
                        let mut av = [0.0f64; AVX2_LANES];
                        let mut bv = [0.0f64; AVX2_LANES];
                        _mm256_storeu_pd(av.as_mut_ptr(), a0);
                        _mm256_storeu_pd(av.as_mut_ptr().add(4), a1);
                        _mm256_storeu_pd(bv.as_mut_ptr(), b0);
                        _mm256_storeu_pd(bv.as_mut_ptr().add(4), b1);
                        for i in 0..AVX2_LANES {
                            av[i] = av[i].powf(bv[i]);
                        }
                        let lo = _mm256_loadu_pd(av.as_ptr());
                        let hi = _mm256_loadu_pd(av.as_ptr().add(4));
                        st4(dst, lo, hi);
                    }
                    op => {
                        let (a0, a1) = ld4(a_ptr);
                        let mut av = [0.0f64; AVX2_LANES];
                        _mm256_storeu_pd(av.as_mut_ptr(), a0);
                        _mm256_storeu_pd(av.as_mut_ptr().add(4), a1);
                        let kind = Opcode::from_u8(op).expect("validated opcode");
                        for x in &mut av {
                            *x = eval_unary_f64(kind, *x);
                        }
                        let lo = _mm256_loadu_pd(av.as_ptr());
                        let hi = _mm256_loadu_pd(av.as_ptr().add(4));
                        st4(dst, lo, hi);
                    }
                }
                g += 1;
            }
        }
    }};
}

/// Thirty-two points per iteration: four independent 8-lane groups share one
/// pass over the instruction stream.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn eval_range_avx2(
    program: &FlatProgram,
    inputs: &[&[f64]],
    out: &OutCols,
    start: usize,
    end: usize,
    scratch: &mut [f64],
) {
    use std::arch::x86_64::*;

    // Hoist the input base pointers out of the dispatch loop; `LoadInput`
    // then performs one indexed load instead of reading a fat slice.
    let mut in_ptrs: Vec<*const f64> = Vec::with_capacity(inputs.len());
    in_ptrs.extend(inputs.iter().map(|c| c.as_ptr()));
    let in_base = in_ptrs.as_ptr();
    let base = scratch.as_mut_ptr();
    let instrs = program.instrs.as_ptr();
    let n_instrs = program.instrs.len();
    let consts = program.consts.as_ptr();
    // Compile-time invariant (checked by `FlatProgram::validate`): every
    // slot index is below `num_slots`, so the kernel needs no bounds checks.
    debug_assert!(program.instrs.iter().all(|ins| {
        (ins.dst as usize) < program.num_slots as usize
            && (ins.src0 as usize) < program.num_slots as usize
            && (ins.src1 as usize) < program.num_slots as usize
    }));

    let mut p = start;
    while p + AVX2_STRIDE <= end {
        for k in 0..n_instrs {
            let ins = *instrs.add(k);
            exec_avx2!(ins, AVX2_UNROLL, p, base, in_base, consts);
        }
        for (o, &slot) in program.output_slots.iter().enumerate() {
            let mut g = 0;
            while g < AVX2_UNROLL {
                let (lo, hi) = ld4(base.add(slot as usize * AVX2_STRIDE + g * AVX2_LANES));
                st4(out.ptrs[o].add(p + g * AVX2_LANES), lo, hi);
                g += 1;
            }
        }
        p += AVX2_STRIDE;
    }
    while p + AVX2_LANES <= end {
        for k in 0..n_instrs {
            let ins = *instrs.add(k);
            exec_avx2!(ins, 1, p, base, in_base, consts);
        }
        for (o, &slot) in program.output_slots.iter().enumerate() {
            let (lo, hi) = ld4(base.add(slot as usize * AVX2_STRIDE));
            st4(out.ptrs[o].add(p), lo, hi);
        }
        p += AVX2_LANES;
    }
    if p < end {
        // Remaining 1..7 points: per-point scalar evaluation with the same
        // stride, reusing lane 0 of every slot.
        for q in p..end {
            eval_point_soa(program, inputs, q, out, scratch, AVX2_STRIDE);
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn powi_avx2(mut base: std::arch::x86_64::__m256d, k: i32) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    if k == 0 {
        return _mm256_set1_pd(1.0);
    }
    let neg = k < 0;
    let mut e = k.unsigned_abs();
    let mut acc = _mm256_set1_pd(1.0);
    while e > 0 {
        if e & 1 == 1 {
            acc = _mm256_mul_pd(acc, base);
        }
        e >>= 1;
        if e > 0 {
            base = _mm256_mul_pd(base, base);
        }
    }
    if neg {
        _mm256_div_pd(_mm256_set1_pd(1.0), acc)
    } else {
        acc
    }
}

// ----------------------------------------------------------------------
// Complex SoA (separate re/im planes) batch kernel
// ----------------------------------------------------------------------

/// Complex scratch lane stride per slot. Both the 4-lane and the 8-lane
/// complex kernels use the same slot layout, so the scalar tail can share the
/// block.
const CSTRIDE: usize = 8;

/// Minimum point count before the complex batch is parallelized.
pub const COMPLEX_PARALLEL_MIN_PTS: usize = 4096;

thread_local! {
    /// `2 * num_slots * 8` f64s per worker: one plane for the real parts and
    /// one for the imaginary parts.
    static COMPLEX_SCRATCH: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

fn with_complex_scratch<R>(slots: usize, f: impl FnOnce(&mut [f64], &mut [f64]) -> R) -> R {
    COMPLEX_SCRATCH.with(|cell| {
        let mut buf = cell.borrow_mut();
        let plane = slots.saturating_mul(CSTRIDE);
        let need = plane.saturating_mul(2);
        if buf.len() < need {
            buf.resize(need, 0.0);
        }
        let (re, im) = buf[..need].split_at_mut(plane);
        f(re, im)
    })
}

/// Output column pointers shared between Rayon workers.
struct OutComplexCols {
    re: Vec<*mut f64>,
    im: Vec<*mut f64>,
}

// SAFETY: every worker writes a disjoint point range of every column, and the
// ranges never overlap because `PAR_CHUNK` partitions `0..n_pts`.
unsafe impl Send for OutComplexCols {}
unsafe impl Sync for OutComplexCols {}

fn collect_complex_cols(out_re: &mut [&mut [f64]], out_im: &mut [&mut [f64]]) -> OutComplexCols {
    OutComplexCols {
        re: out_re.iter_mut().map(|o| o.as_mut_ptr()).collect(),
        im: out_im.iter_mut().map(|o| o.as_mut_ptr()).collect(),
    }
}

fn validate_complex_batch(
    program: &FlatProgram,
    in_re: &[&[f64]],
    in_im: &[&[f64]],
    out_re: &[&mut [f64]],
    out_im: &[&mut [f64]],
) -> Result<usize, JitError> {
    program.validate()?;
    if in_re.len() != program.n_inputs || in_im.len() != program.n_inputs {
        return Err(JitError::InputMismatch {
            expected: program.n_inputs,
            got: in_re.len().max(in_im.len()),
        });
    }
    if out_re.len() != program.output_slots.len() || out_im.len() != program.output_slots.len() {
        return Err(JitError::OutputMismatch {
            expected: program.output_slots.len(),
            got: out_re.len().max(out_im.len()),
        });
    }
    let n_pts = in_re
        .iter()
        .map(|c| c.len())
        .chain(in_im.iter().map(|c| c.len()))
        .chain(out_re.iter().map(|c| c.len()))
        .chain(out_im.iter().map(|c| c.len()))
        .max()
        .unwrap_or(0);
    for (i, c) in in_re.iter().enumerate() {
        if c.len() != n_pts {
            return Err(JitError::ColumnLength {
                column: i,
                expected: n_pts,
                got: c.len(),
            });
        }
    }
    for (i, c) in in_im.iter().enumerate() {
        if c.len() != n_pts {
            return Err(JitError::ColumnLength {
                column: program.n_inputs + i,
                expected: n_pts,
                got: c.len(),
            });
        }
    }
    for (i, c) in out_re.iter().enumerate() {
        if c.len() != n_pts {
            return Err(JitError::ColumnLength {
                column: 2 * program.n_inputs + i,
                expected: n_pts,
                got: c.len(),
            });
        }
    }
    for (i, c) in out_im.iter().enumerate() {
        if c.len() != n_pts {
            return Err(JitError::ColumnLength {
                column: 2 * program.n_inputs + out_re.len() + i,
                expected: n_pts,
                got: c.len(),
            });
        }
    }
    Ok(n_pts)
}

/// Evaluates a program over complex SoA columns (`in_re[var][pt]` /
/// `in_im[var][pt]`), writing `out_re[out][pt]` / `out_im[out][pt]`.
///
/// Uses the AVX2+FMA 8-lane complex kernel when available, the portable
/// `wide::f64x4` kernel otherwise, and Rayon chunks of [`PAR_CHUNK`] points
/// for `n_pts >= 4096`.
pub fn eval_complex_batch_soa(
    program: &FlatProgram,
    in_re: &[&[f64]],
    in_im: &[&[f64]],
    out_re: &mut [&mut [f64]],
    out_im: &mut [&mut [f64]],
) -> Result<(), JitError> {
    let n_pts = validate_complex_batch(program, in_re, in_im, out_re, out_im)?;
    if n_pts == 0 {
        return Ok(());
    }
    let cols = collect_complex_cols(out_re, out_im);
    let run_chunk = |start: usize, end: usize| {
        with_complex_scratch(program.scratch_len(), |sre, sim| {
            run_complex_range(program, in_re, in_im, &cols, start, end, sre, sim);
        });
    };
    if n_pts >= COMPLEX_PARALLEL_MIN_PTS {
        let chunks = n_pts.div_ceil(PAR_CHUNK);
        (0..chunks).into_par_iter().for_each(|ci| {
            let start = ci * PAR_CHUNK;
            let end = (start + PAR_CHUNK).min(n_pts);
            run_chunk(start, end);
        });
    } else {
        run_chunk(0, n_pts);
    }
    Ok(())
}

fn run_complex_range(
    program: &FlatProgram,
    in_re: &[&[f64]],
    in_im: &[&[f64]],
    out: &OutComplexCols,
    start: usize,
    end: usize,
    sre: &mut [f64],
    sim: &mut [f64],
) {
    if end <= start {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if avx2_fma_available() {
            // SAFETY: the feature check above guarantees the required CPU
            // features and the planes have room for stride-8 slots.
            unsafe { eval_complex_range_avx2(program, in_re, in_im, out, start, end, sre, sim) };
            return;
        }
    }
    eval_complex_range_wide4(program, in_re, in_im, out, start, end, sre, sim);
}

#[inline(always)]
fn cmul4(ar: f64x4, ai: f64x4, br: f64x4, bi: f64x4) -> (f64x4, f64x4) {
    // re = ar*br - ai*bi, im = ar*bi + ai*br (FMA throughout).
    (ar.mul_add(br, -(ai * bi)), ar.mul_add(bi, ai * br))
}

fn cdiv4(ar: f64x4, ai: f64x4, br: f64x4, bi: f64x4) -> (f64x4, f64x4) {
    let den = br.mul_add(br, bi * bi);
    let lanes = den.to_array();
    if lanes
        .iter()
        .all(|&d| d.is_finite() && d >= f64::MIN_POSITIVE)
    {
        let inv = f64x4::splat(1.0) / den;
        (
            br.mul_add(ar, ai * bi) * inv,
            br.mul_add(ai, -(ar * bi)) * inv,
        )
    } else {
        // Smith's scaling fallback: safe when `br*br + bi*bi` overflows,
        // underflows or is zero.
        let av = (ar.to_array(), ai.to_array());
        let bv = (br.to_array(), bi.to_array());
        let mut re = [0.0f64; 4];
        let mut im = [0.0f64; 4];
        for i in 0..4 {
            let z = cdiv_smith([av.0[i], av.1[i]], [bv.0[i], bv.1[i]]);
            re[i] = z[0];
            im[i] = z[1];
        }
        (f64x4::new(re), f64x4::new(im))
    }
}

/// Smith's complex division, used as the overflow/underflow-safe fallback.
fn cdiv_smith(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    if b[0].abs() >= b[1].abs() {
        if b[0] == 0.0 && b[1] == 0.0 {
            // Mirror the scalar path's IEEE result (NaN/inf) instead of
            // silently masking a genuine singularity.
            let den = b[0].mul_add(b[0], b[1] * b[1]);
            return [
                a[0].mul_add(b[0], a[1] * b[1]) / den,
                a[1].mul_add(b[0], -(a[0] * b[1])) / den,
            ];
        }
        let r = b[1] / b[0];
        let den = b[1].mul_add(r, b[0]);
        [(a[0] + a[1] * r) / den, (a[1] - a[0] * r) / den]
    } else {
        let r = b[0] / b[1];
        let den = b[0].mul_add(r, b[1]);
        [(a[0] * r + a[1]) / den, (a[1] * r - a[0]) / den]
    }
}

fn cpowi4(mut bre: f64x4, mut bim: f64x4, k: i32) -> (f64x4, f64x4) {
    if k == 0 {
        return (f64x4::splat(1.0), f64x4::splat(0.0));
    }
    let neg = k < 0;
    let mut e = k.unsigned_abs();
    let (mut acc_re, mut acc_im) = (f64x4::splat(1.0), f64x4::splat(0.0));
    while e > 0 {
        if e & 1 == 1 {
            let (r, i) = cmul4(acc_re, acc_im, bre, bim);
            acc_re = r;
            acc_im = i;
        }
        e >>= 1;
        if e > 0 {
            let (r, i) = cmul4(bre, bim, bre, bim);
            bre = r;
            bim = i;
        }
    }
    if neg {
        let den = acc_re.mul_add(acc_re, acc_im * acc_im);
        (acc_re / den, -(acc_im / den))
    } else {
        (acc_re, acc_im)
    }
}

fn unary_complex4(op: Opcode, re: f64x4, im: f64x4) -> (f64x4, f64x4) {
    let rv = re.to_array();
    let iv = im.to_array();
    let mut out_re = [0.0f64; 4];
    let mut out_im = [0.0f64; 4];
    for i in 0..4 {
        let z = crate::interp::eval_unary_complex(op, [rv[i], iv[i]]);
        out_re[i] = z[0];
        out_im[i] = z[1];
    }
    (f64x4::new(out_re), f64x4::new(out_im))
}

#[inline(always)]
fn load_plane4(plane: &[f64], slot: u16) -> f64x4 {
    let b = slot as usize * CSTRIDE;
    f64x4::new([plane[b], plane[b + 1], plane[b + 2], plane[b + 3]])
}

#[inline(always)]
fn store_plane4(plane: &mut [f64], slot: u16, v: f64x4) {
    let b = slot as usize * CSTRIDE;
    let a = v.to_array();
    plane[b..b + 4].copy_from_slice(&a);
}

fn eval_complex_range_wide4(
    program: &FlatProgram,
    in_re: &[&[f64]],
    in_im: &[&[f64]],
    out: &OutComplexCols,
    start: usize,
    end: usize,
    sre: &mut [f64],
    sim: &mut [f64],
) {
    let mut p = start;
    while p + 4 <= end {
        for ins in &program.instrs {
            exec_complex_wide4(program, ins, in_re, in_im, p, sre, sim);
        }
        for (o, &slot) in program.output_slots.iter().enumerate() {
            let re = load_plane4(sre, slot).to_array();
            let im = load_plane4(sim, slot).to_array();
            // SAFETY: `p + 4 <= end <= n_pts` and chunks are disjoint.
            unsafe {
                std::ptr::copy_nonoverlapping(re.as_ptr(), out.re[o].add(p), 4);
                std::ptr::copy_nonoverlapping(im.as_ptr(), out.im[o].add(p), 4);
            }
        }
        p += 4;
    }
    if p < end {
        for q in p..end {
            eval_point_complex_soa(program, in_re, in_im, q, out, sre, sim);
        }
    }
}

fn exec_complex_wide4(
    program: &FlatProgram,
    ins: &Instr8,
    in_re: &[&[f64]],
    in_im: &[&[f64]],
    p: usize,
    sre: &mut [f64],
    sim: &mut [f64],
) {
    let dst = ins.dst;
    match ins.op_kind().expect("validated opcode") {
        Opcode::LoadInput => {
            let col = ins.src0 as usize;
            let (a, b) = (in_re[col], in_im[col]);
            store_plane4(sre, dst, f64x4::new([a[p], a[p + 1], a[p + 2], a[p + 3]]));
            store_plane4(sim, dst, f64x4::new([b[p], b[p + 1], b[p + 2], b[p + 3]]));
        }
        Opcode::LoadConst => {
            store_plane4(sre, dst, f64x4::splat(program.consts[ins.src0 as usize]));
            store_plane4(sim, dst, f64x4::splat(0.0));
        }
        Opcode::LoadComplexConst => {
            let connst = program.complex_consts[ins.src0 as usize];
            store_plane4(sre, dst, f64x4::splat(connst[0]));
            store_plane4(sim, dst, f64x4::splat(connst[1]));
        }
        Opcode::Add => {
            store_plane4(
                sre,
                dst,
                load_plane4(sre, ins.src0) + load_plane4(sre, ins.src1),
            );
            store_plane4(
                sim,
                dst,
                load_plane4(sim, ins.src0) + load_plane4(sim, ins.src1),
            );
        }
        Opcode::Sub => {
            store_plane4(
                sre,
                dst,
                load_plane4(sre, ins.src0) - load_plane4(sre, ins.src1),
            );
            store_plane4(
                sim,
                dst,
                load_plane4(sim, ins.src0) - load_plane4(sim, ins.src1),
            );
        }
        Opcode::Mul => {
            let (re, im) = cmul4(
                load_plane4(sre, ins.src0),
                load_plane4(sim, ins.src0),
                load_plane4(sre, ins.src1),
                load_plane4(sim, ins.src1),
            );
            store_plane4(sre, dst, re);
            store_plane4(sim, dst, im);
        }
        Opcode::Div => {
            let (re, im) = cdiv4(
                load_plane4(sre, ins.src0),
                load_plane4(sim, ins.src0),
                load_plane4(sre, ins.src1),
                load_plane4(sim, ins.src1),
            );
            store_plane4(sre, dst, re);
            store_plane4(sim, dst, im);
        }
        Opcode::Recip => {
            // Vectorized complex reciprocal `conj(z)/|z|^2`, matching the
            // scalar `crecip`. Parallel impedance nodes emit `Recip`, and
            // falling back to the scalar per-lane helper would erase the SIMD
            // advantage.
            let br = load_plane4(sre, ins.src0);
            let bi = load_plane4(sim, ins.src0);
            let den = br.mul_add(br, bi * bi);
            store_plane4(sre, dst, br / den);
            store_plane4(sim, dst, -(bi / den));
        }
        Opcode::Hypot2 | Opcode::LogSumExp2 => {
            let ar = load_plane4(sre, ins.src0).to_array();
            let ai = load_plane4(sim, ins.src0).to_array();
            let br = load_plane4(sre, ins.src1).to_array();
            let bi = load_plane4(sim, ins.src1).to_array();
            let mut re = [0.0f64; 4];
            let mut im = [0.0f64; 4];
            let fold: fn([f64; 2], [f64; 2]) -> [f64; 2] = if ins.op_kind() == Some(Opcode::Hypot2)
            {
                hypot2_complex
            } else {
                logsumexp2_complex
            };
            for i in 0..4 {
                let z = fold([ar[i], ai[i]], [br[i], bi[i]]);
                re[i] = z[0];
                im[i] = z[1];
            }
            store_plane4(sre, dst, f64x4::new(re));
            store_plane4(sim, dst, f64x4::new(im));
        }
        Opcode::FmaAcc => {
            let (ar, ai) = (load_plane4(sre, ins.src0), load_plane4(sim, ins.src0));
            let (br, bi) = (load_plane4(sre, ins.src1), load_plane4(sim, ins.src1));
            let mut dr = load_plane4(sre, dst);
            let mut di = load_plane4(sim, dst);
            dr = ar.mul_add(br, dr);
            dr = ai.mul_add(-bi, dr);
            di = ar.mul_add(bi, di);
            di = ai.mul_add(br, di);
            store_plane4(sre, dst, dr);
            store_plane4(sim, dst, di);
        }
        Opcode::Powi => {
            let (re, im) = cpowi4(
                load_plane4(sre, ins.src0),
                load_plane4(sim, ins.src0),
                ins.exponent() as i32,
            );
            store_plane4(sre, dst, re);
            store_plane4(sim, dst, im);
        }
        Opcode::Powf => {
            let ar = load_plane4(sre, ins.src0).to_array();
            let ai = load_plane4(sim, ins.src0).to_array();
            let br = load_plane4(sre, ins.src1).to_array();
            let bi = load_plane4(sim, ins.src1).to_array();
            let mut re = [0.0f64; 4];
            let mut im = [0.0f64; 4];
            for i in 0..4 {
                let z = crate::interp::cpowf([ar[i], ai[i]], [br[i], bi[i]]);
                re[i] = z[0];
                im[i] = z[1];
            }
            store_plane4(sre, dst, f64x4::new(re));
            store_plane4(sim, dst, f64x4::new(im));
        }
        op => {
            let (re, im) =
                unary_complex4(op, load_plane4(sre, ins.src0), load_plane4(sim, ins.src0));
            store_plane4(sre, dst, re);
            store_plane4(sim, dst, im);
        }
    }
}

/// Allocation-free per-point complex evaluation over SoA inputs, using lane 0
/// of every stride-8 slot.
fn eval_point_complex_soa(
    program: &FlatProgram,
    in_re: &[&[f64]],
    in_im: &[&[f64]],
    point: usize,
    out: &OutComplexCols,
    sre: &mut [f64],
    sim: &mut [f64],
) {
    for ins in &program.instrs {
        let dst = ins.dst as usize * CSTRIDE;
        let s0 = ins.src0 as usize * CSTRIDE;
        let s1 = ins.src1 as usize * CSTRIDE;
        match ins.op_kind().expect("validated opcode") {
            Opcode::LoadInput => {
                sre[dst] = in_re[ins.src0 as usize][point];
                sim[dst] = in_im[ins.src0 as usize][point];
            }
            Opcode::LoadConst => {
                sre[dst] = program.consts[ins.src0 as usize];
                sim[dst] = 0.0;
            }
            Opcode::LoadComplexConst => {
                let connst = program.complex_consts[ins.src0 as usize];
                sre[dst] = connst[0];
                sim[dst] = connst[1];
            }
            Opcode::Add => {
                sre[dst] = sre[s0] + sre[s1];
                sim[dst] = sim[s0] + sim[s1];
            }
            Opcode::Sub => {
                sre[dst] = sre[s0] - sre[s1];
                sim[dst] = sim[s0] - sim[s1];
            }
            Opcode::Mul => {
                let z = crate::interp::cmul([sre[s0], sim[s0]], [sre[s1], sim[s1]]);
                sre[dst] = z[0];
                sim[dst] = z[1];
            }
            Opcode::Div => {
                let z = crate::interp::cdiv([sre[s0], sim[s0]], [sre[s1], sim[s1]]);
                sre[dst] = z[0];
                sim[dst] = z[1];
            }
            Opcode::Hypot2 => {
                let z = hypot2_complex([sre[s0], sim[s0]], [sre[s1], sim[s1]]);
                sre[dst] = z[0];
                sim[dst] = z[1];
            }
            Opcode::LogSumExp2 => {
                let z = logsumexp2_complex([sre[s0], sim[s0]], [sre[s1], sim[s1]]);
                sre[dst] = z[0];
                sim[dst] = z[1];
            }
            Opcode::FmaAcc => {
                let prod = crate::interp::cmul([sre[s0], sim[s0]], [sre[s1], sim[s1]]);
                sre[dst] += prod[0];
                sim[dst] += prod[1];
            }
            Opcode::Powi => {
                let z = crate::interp::cpowi([sre[s0], sim[s0]], ins.exponent() as i32);
                sre[dst] = z[0];
                sim[dst] = z[1];
            }
            Opcode::Powf => {
                let z = crate::interp::cpowf([sre[s0], sim[s0]], [sre[s1], sim[s1]]);
                sre[dst] = z[0];
                sim[dst] = z[1];
            }
            op => {
                let z = crate::interp::eval_unary_complex(op, [sre[s0], sim[s0]]);
                sre[dst] = z[0];
                sim[dst] = z[1];
            }
        }
    }
    for (o, &slot) in program.output_slots.iter().enumerate() {
        let b = slot as usize * CSTRIDE;
        // SAFETY: `point < n_pts` and chunks are disjoint.
        unsafe {
            *out.re[o].add(point) = sre[b];
            *out.im[o].add(point) = sim[b];
        }
    }
}

// ----------------------------------------------------------------------
// AVX2 + FMA 8-lane complex kernel
// ----------------------------------------------------------------------

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn cmul8(
    ar: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    ai: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    br: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    bi: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
) -> (
    (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
) {
    use std::arch::x86_64::*;
    let re = (
        _mm256_fmsub_pd(ar.0, br.0, _mm256_mul_pd(ai.0, bi.0)),
        _mm256_fmsub_pd(ar.1, br.1, _mm256_mul_pd(ai.1, bi.1)),
    );
    let im = (
        _mm256_fmadd_pd(ar.0, bi.0, _mm256_mul_pd(ai.0, br.0)),
        _mm256_fmadd_pd(ar.1, bi.1, _mm256_mul_pd(ai.1, br.1)),
    );
    (re, im)
}

#[cfg(target_arch = "x86_64")]
unsafe fn cdiv8(
    ar: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    ai: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    br: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    bi: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
) -> (
    (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
) {
    use std::arch::x86_64::*;
    let den0 = _mm256_fmadd_pd(br.0, br.0, _mm256_mul_pd(bi.0, bi.0));
    let den1 = _mm256_fmadd_pd(br.1, br.1, _mm256_mul_pd(bi.1, bi.1));
    let mut dd = [0.0f64; 8];
    _mm256_storeu_pd(dd.as_mut_ptr(), den0);
    _mm256_storeu_pd(dd.as_mut_ptr().add(4), den1);
    if dd.iter().all(|&d| d.is_finite() && d >= f64::MIN_POSITIVE) {
        let inv0 = _mm256_div_pd(_mm256_set1_pd(1.0), den0);
        let inv1 = _mm256_div_pd(_mm256_set1_pd(1.0), den1);
        let re = (
            _mm256_mul_pd(_mm256_fmadd_pd(br.0, ar.0, _mm256_mul_pd(ai.0, bi.0)), inv0),
            _mm256_mul_pd(_mm256_fmadd_pd(br.1, ar.1, _mm256_mul_pd(ai.1, bi.1)), inv1),
        );
        let im = (
            _mm256_mul_pd(_mm256_fmsub_pd(br.0, ai.0, _mm256_mul_pd(ar.0, bi.0)), inv0),
            _mm256_mul_pd(_mm256_fmsub_pd(br.1, ai.1, _mm256_mul_pd(ar.1, bi.1)), inv1),
        );
        (re, im)
    } else {
        let mut a = [0.0f64; 16];
        let mut b = [0.0f64; 16];
        _mm256_storeu_pd(a.as_mut_ptr(), ar.0);
        _mm256_storeu_pd(a.as_mut_ptr().add(4), ar.1);
        _mm256_storeu_pd(a.as_mut_ptr().add(8), ai.0);
        _mm256_storeu_pd(a.as_mut_ptr().add(12), ai.1);
        _mm256_storeu_pd(b.as_mut_ptr(), br.0);
        _mm256_storeu_pd(b.as_mut_ptr().add(4), br.1);
        _mm256_storeu_pd(b.as_mut_ptr().add(8), bi.0);
        _mm256_storeu_pd(b.as_mut_ptr().add(12), bi.1);
        let mut re = [0.0f64; 8];
        let mut im = [0.0f64; 8];
        for i in 0..8 {
            let z = cdiv_smith([a[i], a[i + 8]], [b[i], b[i + 8]]);
            re[i] = z[0];
            im[i] = z[1];
        }
        (
            (
                _mm256_loadu_pd(re.as_ptr()),
                _mm256_loadu_pd(re.as_ptr().add(4)),
            ),
            (
                _mm256_loadu_pd(im.as_ptr()),
                _mm256_loadu_pd(im.as_ptr().add(4)),
            ),
        )
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn cpowi8(
    mut bre: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    mut bim: (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    k: i32,
) -> (
    (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
    (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d),
) {
    use std::arch::x86_64::*;
    if k == 0 {
        let one = _mm256_set1_pd(1.0);
        let zero = _mm256_set1_pd(0.0);
        return ((one, one), (zero, zero));
    }
    let neg = k < 0;
    let mut e = k.unsigned_abs();
    let one = _mm256_set1_pd(1.0);
    let zero = _mm256_set1_pd(0.0);
    let (mut acc_re, mut acc_im) = ((one, one), (zero, zero));
    while e > 0 {
        if e & 1 == 1 {
            let (re, im) = cmul8(acc_re, acc_im, bre, bim);
            acc_re = re;
            acc_im = im;
        }
        e >>= 1;
        if e > 0 {
            let (re, im) = cmul8(bre, bim, bre, bim);
            bre = re;
            bim = im;
        }
    }
    if neg {
        let den0 = _mm256_fmadd_pd(acc_re.0, acc_re.0, _mm256_mul_pd(acc_im.0, acc_im.0));
        let den1 = _mm256_fmadd_pd(acc_re.1, acc_re.1, _mm256_mul_pd(acc_im.1, acc_im.1));
        (
            (_mm256_div_pd(acc_re.0, den0), _mm256_div_pd(acc_re.1, den1)),
            (
                _mm256_div_pd(_mm256_sub_pd(zero, acc_im.0), den0),
                _mm256_div_pd(_mm256_sub_pd(zero, acc_im.1), den1),
            ),
        )
    } else {
        (acc_re, acc_im)
    }
}

/// Eight points per iteration as two unrolled `__m256d` pairs for `re` and
/// `im`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn eval_complex_range_avx2(
    program: &FlatProgram,
    in_re: &[&[f64]],
    in_im: &[&[f64]],
    out: &OutComplexCols,
    start: usize,
    end: usize,
    sre: &mut [f64],
    sim: &mut [f64],
) {
    use std::arch::x86_64::*;

    const LANES: usize = 8;
    let re_base = sre.as_mut_ptr();
    let im_base = sim.as_mut_ptr();
    let mut p = start;
    while p + LANES <= end {
        for ins in &program.instrs {
            let dst_off = ins.dst as usize * LANES;
            let dst_re = re_base.add(dst_off);
            let dst_im = im_base.add(dst_off);
            let a_off = ins.src0 as usize * LANES;
            let b_off = ins.src1 as usize * LANES;
            match ins.op_kind().expect("validated opcode") {
                Opcode::LoadInput => {
                    let col = ins.src0 as usize;
                    let r = in_re.get_unchecked(col).as_ptr().add(p);
                    let i = in_im.get_unchecked(col).as_ptr().add(p);
                    let (r0, r1) = ld4(r);
                    let (i0, i1) = ld4(i);
                    st4(dst_re, r0, r1);
                    st4(dst_im, i0, i1);
                }
                Opcode::LoadConst => {
                    let v = _mm256_set1_pd(*program.consts.get_unchecked(ins.src0 as usize));
                    let z = _mm256_set1_pd(0.0);
                    st4(dst_re, v, v);
                    st4(dst_im, z, z);
                }
                Opcode::LoadComplexConst => {
                    let connst = program.complex_consts.get_unchecked(ins.src0 as usize);
                    let re = _mm256_set1_pd(connst[0]);
                    let im = _mm256_set1_pd(connst[1]);
                    st4(dst_re, re, re);
                    st4(dst_im, im, im);
                }
                Opcode::Add => {
                    let (ar0, ar1) = ld4(re_base.add(a_off));
                    let (ai0, ai1) = ld4(im_base.add(a_off));
                    let (br0, br1) = ld4(re_base.add(b_off));
                    let (bi0, bi1) = ld4(im_base.add(b_off));
                    st4(dst_re, _mm256_add_pd(ar0, br0), _mm256_add_pd(ar1, br1));
                    st4(dst_im, _mm256_add_pd(ai0, bi0), _mm256_add_pd(ai1, bi1));
                }
                Opcode::Sub => {
                    let (ar0, ar1) = ld4(re_base.add(a_off));
                    let (ai0, ai1) = ld4(im_base.add(a_off));
                    let (br0, br1) = ld4(re_base.add(b_off));
                    let (bi0, bi1) = ld4(im_base.add(b_off));
                    st4(dst_re, _mm256_sub_pd(ar0, br0), _mm256_sub_pd(ar1, br1));
                    st4(dst_im, _mm256_sub_pd(ai0, bi0), _mm256_sub_pd(ai1, bi1));
                }
                Opcode::Mul => {
                    let ar = ld4(re_base.add(a_off));
                    let ai = ld4(im_base.add(a_off));
                    let br = ld4(re_base.add(b_off));
                    let bi = ld4(im_base.add(b_off));
                    let (re, im) = cmul8(ar, ai, br, bi);
                    st4(dst_re, re.0, re.1);
                    st4(dst_im, im.0, im.1);
                }
                Opcode::Div => {
                    let ar = ld4(re_base.add(a_off));
                    let ai = ld4(im_base.add(a_off));
                    let br = ld4(re_base.add(b_off));
                    let bi = ld4(im_base.add(b_off));
                    let (re, im) = cdiv8(ar, ai, br, bi);
                    st4(dst_re, re.0, re.1);
                    st4(dst_im, im.0, im.1);
                }
                Opcode::Recip => {
                    let br = ld4(re_base.add(a_off));
                    let bi = ld4(im_base.add(a_off));
                    let den0 = _mm256_fmadd_pd(br.0, br.0, _mm256_mul_pd(bi.0, bi.0));
                    let den1 = _mm256_fmadd_pd(br.1, br.1, _mm256_mul_pd(bi.1, bi.1));
                    let neg_bi = (
                        _mm256_sub_pd(_mm256_setzero_pd(), bi.0),
                        _mm256_sub_pd(_mm256_setzero_pd(), bi.1),
                    );
                    st4(dst_re, _mm256_div_pd(br.0, den0), _mm256_div_pd(br.1, den1));
                    st4(
                        dst_im,
                        _mm256_div_pd(neg_bi.0, den0),
                        _mm256_div_pd(neg_bi.1, den1),
                    );
                }
                Opcode::Hypot2 | Opcode::LogSumExp2 => {
                    let (ar0, ar1) = ld4(re_base.add(a_off));
                    let (ai0, ai1) = ld4(im_base.add(a_off));
                    let (br0, br1) = ld4(re_base.add(b_off));
                    let (bi0, bi1) = ld4(im_base.add(b_off));
                    let mut ar = [0.0f64; AVX2_LANES];
                    let mut ai = [0.0f64; AVX2_LANES];
                    let mut br = [0.0f64; AVX2_LANES];
                    let mut bi = [0.0f64; AVX2_LANES];
                    _mm256_storeu_pd(ar.as_mut_ptr(), ar0);
                    _mm256_storeu_pd(ar.as_mut_ptr().add(4), ar1);
                    _mm256_storeu_pd(ai.as_mut_ptr(), ai0);
                    _mm256_storeu_pd(ai.as_mut_ptr().add(4), ai1);
                    _mm256_storeu_pd(br.as_mut_ptr(), br0);
                    _mm256_storeu_pd(br.as_mut_ptr().add(4), br1);
                    _mm256_storeu_pd(bi.as_mut_ptr(), bi0);
                    _mm256_storeu_pd(bi.as_mut_ptr().add(4), bi1);
                    let fold: fn([f64; 2], [f64; 2]) -> [f64; 2] =
                        if ins.op_kind() == Some(Opcode::Hypot2) {
                            hypot2_complex
                        } else {
                            logsumexp2_complex
                        };
                    let mut re = [0.0f64; AVX2_LANES];
                    let mut im = [0.0f64; AVX2_LANES];
                    for i in 0..AVX2_LANES {
                        let z = fold([ar[i], ai[i]], [br[i], bi[i]]);
                        re[i] = z[0];
                        im[i] = z[1];
                    }
                    st4(
                        dst_re,
                        _mm256_loadu_pd(re.as_ptr()),
                        _mm256_loadu_pd(re.as_ptr().add(4)),
                    );
                    st4(
                        dst_im,
                        _mm256_loadu_pd(im.as_ptr()),
                        _mm256_loadu_pd(im.as_ptr().add(4)),
                    );
                }
                Opcode::FmaAcc => {
                    let ar = ld4(re_base.add(a_off));
                    let ai = ld4(im_base.add(a_off));
                    let br = ld4(re_base.add(b_off));
                    let bi = ld4(im_base.add(b_off));
                    let (mut dr0, mut dr1) = ld4(dst_re);
                    let (mut di0, mut di1) = ld4(dst_im);
                    dr0 = _mm256_fmadd_pd(ar.0, br.0, dr0);
                    dr1 = _mm256_fmadd_pd(ar.1, br.1, dr1);
                    dr0 = _mm256_fnmadd_pd(ai.0, bi.0, dr0);
                    dr1 = _mm256_fnmadd_pd(ai.1, bi.1, dr1);
                    di0 = _mm256_fmadd_pd(ar.0, bi.0, di0);
                    di1 = _mm256_fmadd_pd(ar.1, bi.1, di1);
                    di0 = _mm256_fmadd_pd(ai.0, br.0, di0);
                    di1 = _mm256_fmadd_pd(ai.1, br.1, di1);
                    st4(dst_re, dr0, dr1);
                    st4(dst_im, di0, di1);
                }
                Opcode::Powi => {
                    let (re, im) = cpowi8(
                        ld4(re_base.add(a_off)),
                        ld4(im_base.add(a_off)),
                        ins.exponent() as i32,
                    );
                    st4(dst_re, re.0, re.1);
                    st4(dst_im, im.0, im.1);
                }
                Opcode::Powf => {
                    let (ar0, ar1) = ld4(re_base.add(a_off));
                    let (ai0, ai1) = ld4(im_base.add(a_off));
                    let (br0, br1) = ld4(re_base.add(b_off));
                    let (bi0, bi1) = ld4(im_base.add(b_off));
                    let mut av = [0.0f64; 16];
                    let mut bv = [0.0f64; 16];
                    _mm256_storeu_pd(av.as_mut_ptr(), ar0);
                    _mm256_storeu_pd(av.as_mut_ptr().add(4), ar1);
                    _mm256_storeu_pd(av.as_mut_ptr().add(8), ai0);
                    _mm256_storeu_pd(av.as_mut_ptr().add(12), ai1);
                    _mm256_storeu_pd(bv.as_mut_ptr(), br0);
                    _mm256_storeu_pd(bv.as_mut_ptr().add(4), br1);
                    _mm256_storeu_pd(bv.as_mut_ptr().add(8), bi0);
                    _mm256_storeu_pd(bv.as_mut_ptr().add(12), bi1);
                    let mut re = [0.0f64; LANES];
                    let mut im = [0.0f64; LANES];
                    for i in 0..LANES {
                        let z = crate::interp::cpowf([av[i], av[i + 8]], [bv[i], bv[i + 8]]);
                        re[i] = z[0];
                        im[i] = z[1];
                    }
                    st4(
                        dst_re,
                        _mm256_loadu_pd(re.as_ptr()),
                        _mm256_loadu_pd(re.as_ptr().add(4)),
                    );
                    st4(
                        dst_im,
                        _mm256_loadu_pd(im.as_ptr()),
                        _mm256_loadu_pd(im.as_ptr().add(4)),
                    );
                }
                op => {
                    let (ar0, ar1) = ld4(re_base.add(a_off));
                    let (ai0, ai1) = ld4(im_base.add(a_off));
                    let mut av = [0.0f64; 16];
                    _mm256_storeu_pd(av.as_mut_ptr(), ar0);
                    _mm256_storeu_pd(av.as_mut_ptr().add(4), ar1);
                    _mm256_storeu_pd(av.as_mut_ptr().add(8), ai0);
                    _mm256_storeu_pd(av.as_mut_ptr().add(12), ai1);
                    let mut re = [0.0f64; LANES];
                    let mut im = [0.0f64; LANES];
                    for i in 0..LANES {
                        let z = crate::interp::eval_unary_complex(op, [av[i], av[i + 8]]);
                        re[i] = z[0];
                        im[i] = z[1];
                    }
                    st4(
                        dst_re,
                        _mm256_loadu_pd(re.as_ptr()),
                        _mm256_loadu_pd(re.as_ptr().add(4)),
                    );
                    st4(
                        dst_im,
                        _mm256_loadu_pd(im.as_ptr()),
                        _mm256_loadu_pd(im.as_ptr().add(4)),
                    );
                }
            }
        }
        for (o, &slot) in program.output_slots.iter().enumerate() {
            let (r0, r1) = ld4(re_base.add(slot as usize * LANES));
            let (i0, i1) = ld4(im_base.add(slot as usize * LANES));
            st4(out.re[o].add(p), r0, r1);
            st4(out.im[o].add(p), i0, i1);
        }
        p += LANES;
    }
    if p < end {
        // Remaining 1..7 points: per-point scalar evaluation with stride 8.
        for q in p..end {
            eval_point_complex_soa(program, in_re, in_im, q, out, sre, sim);
        }
    }
}

// ----------------------------------------------------------------------
// Test/benchmark entry points
// ----------------------------------------------------------------------

/// Forces the portable 4-lane `wide::f64x4` kernel.
pub fn eval_batch_wide4(
    program: &FlatProgram,
    inputs: &[&[f64]],
    outputs: &mut [&mut [f64]],
) -> Result<(), JitError> {
    let n_pts = validate_batch(program, inputs, outputs)?;
    if n_pts == 0 {
        return Ok(());
    }
    let cols = collect_cols(outputs);
    with_scratch(program.scratch_len(), |scratch| {
        eval_range_wide4(program, inputs, &cols, 0, n_pts, scratch);
    });
    Ok(())
}

/// Forces the 8-lane AVX2/FMA kernel (falls back to `wide` when unavailable).
pub fn eval_batch_8lane(
    program: &FlatProgram,
    inputs: &[&[f64]],
    outputs: &mut [&mut [f64]],
) -> Result<(), JitError> {
    #[cfg(target_arch = "x86_64")]
    if !avx2_fma_available() {
        return eval_batch_wide4(program, inputs, outputs);
    }
    let n_pts = validate_batch(program, inputs, outputs)?;
    if n_pts == 0 {
        return Ok(());
    }
    let cols = collect_cols(outputs);
    with_scratch(program.scratch_len(), |scratch| {
        run_range(program, inputs, &cols, 0, n_pts, scratch);
    });
    Ok(())
}

/// Name of the SIMD kernel the runtime dispatcher would select.
pub fn simd_kernel_name() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    if avx2_fma_available() {
        return "avx2-fma-8lane";
    }
    "wide-f64x4"
}

// ----------------------------------------------------------------------
// F32 reference evaluator (mirrors the WGSL F32 profile on the CPU)
// ----------------------------------------------------------------------

fn powi_f32(mut base: f32, k: i32) -> f32 {
    if k == 0 {
        return 1.0;
    }
    let neg = k < 0;
    let mut e = k.unsigned_abs();
    let mut acc = 1.0f32;
    while e > 0 {
        if e & 1 == 1 {
            acc *= base;
        }
        e >>= 1;
        if e > 0 {
            base *= base;
        }
    }
    if neg {
        1.0 / acc
    } else {
        acc
    }
}

fn hypot2_f32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    let ax = a.abs();
    let bx = b.abs();
    let hi = ax.max(bx);
    let lo = ax.min(bx);
    if hi == 0.0 {
        0.0
    } else if !hi.is_finite() {
        hi
    } else {
        let r = lo / hi;
        hi * (1.0 + r * r).sqrt()
    }
}

fn logsumexp2_f32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    let hi = a.max(b);
    let lo = a.min(b);
    if !hi.is_finite() {
        return hi;
    }
    // Mirrors the WGSL helper (`log(1 + exp(lo - hi))`).
    hi + (1.0 + (lo - hi).exp()).ln()
}

fn eval_unary_f32(op: Opcode, x: f32) -> f32 {
    match op {
        Opcode::Neg => -x,
        Opcode::Recip => 1.0 / x,
        Opcode::Square => x * x,
        Opcode::Sin => x.sin(),
        Opcode::Cos => x.cos(),
        Opcode::Tan => x.tan(),
        Opcode::Cot => x.cos() / x.sin(),
        Opcode::Sec => 1.0 / x.cos(),
        Opcode::Csc => 1.0 / x.sin(),
        Opcode::Exp => x.exp(),
        Opcode::Log => x.ln(),
        Opcode::Sqrt => x.sqrt(),
        Opcode::Abs => x.abs(),
        Opcode::Sinh => x.sinh(),
        Opcode::Cosh => x.cosh(),
        Opcode::Tanh => x.tanh(),
        Opcode::Asin => x.asin(),
        Opcode::Atan => x.atan(),
        _ => f32::NAN,
    }
}

/// Scalar `f32` evaluation used to check the WGSL F32 profile without a GPU.
pub fn eval_batch_f32_reference(
    program: &FlatProgram,
    inputs: &[&[f32]],
    outputs: &mut [&mut [f32]],
) -> Result<(), JitError> {
    program.validate()?;
    if !program.complex_consts.is_empty() {
        return Err(JitError::UnsupportedOp {
            op: "complex constant in the real f32 evaluator",
        });
    }
    if inputs.len() != program.n_inputs {
        return Err(JitError::InputMismatch {
            expected: program.n_inputs,
            got: inputs.len(),
        });
    }
    if outputs.len() != program.output_slots.len() {
        return Err(JitError::OutputMismatch {
            expected: program.output_slots.len(),
            got: outputs.len(),
        });
    }
    let n_pts = inputs.first().map(|c| c.len()).unwrap_or(0);
    let mut scratch = vec![0.0f32; program.scratch_len()];
    for p in 0..n_pts {
        for ins in &program.instrs {
            let dst = ins.dst as usize;
            let s0 = ins.src0 as usize;
            let s1 = ins.src1 as usize;
            match ins.op_kind().expect("validated opcode") {
                Opcode::LoadInput => scratch[dst] = inputs[s0][p],
                Opcode::LoadConst => scratch[dst] = program.consts[s0] as f32,
                Opcode::Add => scratch[dst] = scratch[s0] + scratch[s1],
                Opcode::Sub => scratch[dst] = scratch[s0] - scratch[s1],
                Opcode::Mul => scratch[dst] = scratch[s0] * scratch[s1],
                Opcode::Div => scratch[dst] = scratch[s0] / scratch[s1],
                Opcode::FmaAcc => {
                    scratch[dst] = scratch[s0].mul_add(scratch[s1], scratch[dst]);
                }
                Opcode::Hypot2 => {
                    scratch[dst] = hypot2_f32(scratch[s0], scratch[s1]);
                }
                Opcode::LogSumExp2 => {
                    scratch[dst] = logsumexp2_f32(scratch[s0], scratch[s1]);
                }
                Opcode::Powi => {
                    scratch[dst] = powi_f32(scratch[s0], ins.exponent() as i32);
                }
                Opcode::Powf => {
                    scratch[dst] = scratch[s0].powf(scratch[s1]);
                }
                op => scratch[dst] = eval_unary_f32(op, scratch[s0]),
            }
        }
        for (o, &slot) in outputs.iter_mut().zip(&program.output_slots) {
            o[p] = scratch[slot as usize];
        }
    }
    Ok(())
}
