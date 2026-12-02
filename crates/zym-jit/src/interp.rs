//! Tier-0 evaluators: scalar `f64`, complex `[f64; 2]` (frequency response),
//! and exact `Fp30` modular evaluation in the Montgomery domain.
//!
//! Every evaluator is allocation-free in the hot loop: the caller supplies the
//! scratch slice sized by [`crate::FlatProgram::scratch_len`].

use zym_core::coeff::fp30::{fourier_reduction, FourierPrime};
use zym_core::coeff::Fp30;

use crate::ir::{eval_unary_f64, powi_f64, FlatProgram, Instr8, Opcode};
use crate::JitError;

/// Complex number stored as `[re, im]`.
pub type Complex64 = [f64; 2];

#[inline(always)]
fn c(re: f64, im: f64) -> Complex64 {
    [re, im]
}

#[inline(always)]
pub(crate) fn cadd(a: Complex64, b: Complex64) -> Complex64 {
    [a[0] + b[0], a[1] + b[1]]
}

#[inline(always)]
pub(crate) fn csub(a: Complex64, b: Complex64) -> Complex64 {
    [a[0] - b[0], a[1] - b[1]]
}

#[inline(always)]
pub(crate) fn cmul(a: Complex64, b: Complex64) -> Complex64 {
    [
        crate::fma::fast_fma(a[0], b[0], -(a[1] * b[1])),
        crate::fma::fast_fma(a[0], b[1], a[1] * b[0]),
    ]
}

#[inline(always)]
pub(crate) fn cdiv(a: Complex64, b: Complex64) -> Complex64 {
    let den = crate::fma::fast_fma(b[0], b[0], b[1] * b[1]);
    [
        crate::fma::fast_fma(a[0], b[0], a[1] * b[1]) / den,
        crate::fma::fast_fma(a[1], b[0], -(a[0] * b[1])) / den,
    ]
}

#[inline(always)]
pub(crate) fn crecip(a: Complex64) -> Complex64 {
    let den = crate::fma::fast_fma(a[0], a[0], a[1] * a[1]);
    [a[0] / den, -a[1] / den]
}

#[inline(always)]
pub(crate) fn csqrt(a: Complex64) -> Complex64 {
    if a[0] == 0.0 && a[1] == 0.0 {
        return [0.0, 0.0];
    }
    let r = a[0].hypot(a[1]);
    if a[0] >= 0.0 {
        let re = ((r + a[0]) * 0.5).sqrt();
        let im = a[1] / (2.0 * re);
        [re, im]
    } else {
        let im = ((r - a[0]) * 0.5).sqrt().copysign(a[1]);
        let re = a[1] / (2.0 * im);
        [re, im]
    }
}

#[inline(always)]
pub(crate) fn clog(a: Complex64) -> Complex64 {
    [a[0].hypot(a[1]).ln(), a[1].atan2(a[0])]
}

#[inline(always)]
pub(crate) fn cexp(a: Complex64) -> Complex64 {
    let m = a[0].exp();
    [m * a[1].cos(), m * a[1].sin()]
}

/// Overflow/underflow-safe real Euclidean norm `sqrt(a^2 + b^2)`.
#[inline]
pub(crate) fn hypot2_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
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

/// Overflow/underflow-safe real `log(exp(a) + exp(b))`.
#[inline]
pub(crate) fn logsumexp2_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let hi = a.max(b);
    let lo = a.min(b);
    if !hi.is_finite() {
        // Covers `hi = +inf` and the `(-inf, -inf)` case without forming
        // `inf - inf = NaN`.
        return hi;
    }
    hi + (lo - hi).exp().ln_1p()
}

/// Complex `sqrt(a^2 + b^2)` scaled by the largest real component.
///
/// Scaling by a positive real `m` commutes with the principal square root, so
/// this is exact on the whole complex plane (including under/overflow ranges).
#[inline]
pub(crate) fn hypot2_complex(a: Complex64, b: Complex64) -> Complex64 {
    if a[0].is_nan() || a[1].is_nan() || b[0].is_nan() || b[1].is_nan() {
        return [f64::NAN, f64::NAN];
    }
    let m = a[0].abs().max(a[1].abs()).max(b[0].abs()).max(b[1].abs());
    if m == 0.0 {
        return [0.0, 0.0];
    }
    if !m.is_finite() {
        // Non-finite scale cannot be normalized; mirror the generic
        // `Sqrt(z1^2 + z2^2)` IEEE behavior.
        return csqrt(cadd(cmul(a, a), cmul(b, b)));
    }
    let u = [a[0] / m, a[1] / m];
    let v = [b[0] / m, b[1] / m];
    let root = csqrt(cadd(cmul(u, u), cmul(v, v)));
    [m * root[0], m * root[1]]
}

/// Complex `log(exp(a) + exp(b))` shifted by the largest real part.
///
/// The shift is a positive real scale (`exp(m) > 0`), so it preserves the
/// principal `arg in (-pi, pi]` branch.
#[inline]
pub(crate) fn logsumexp2_complex(a: Complex64, b: Complex64) -> Complex64 {
    if a[0].is_nan() || a[1].is_nan() || b[0].is_nan() || b[1].is_nan() {
        return [f64::NAN, f64::NAN];
    }
    let m = a[0].max(b[0]);
    if !m.is_finite() {
        // `(±inf) + finite` and `(±inf, ±inf)` collapse to the dominant real
        // part; the imaginary phase is not representable without a limit.
        return [m, 0.0];
    }
    let da = [a[0] - m, a[1]];
    let db = [b[0] - m, b[1]];
    let l = clog(cadd(cexp(da), cexp(db)));
    [m + l[0], l[1]]
}

#[inline(always)]
pub(crate) fn cpowf(a: Complex64, b: Complex64) -> Complex64 {
    if b[1] == 0.0 {
        if a[1] == 0.0 && a[0] >= 0.0 {
            return [a[0].powf(b[0]), 0.0];
        }
        let l = clog(a);
        let e = cmul(l, b);
        return cexp(e);
    }
    cexp(cmul(clog(a), b))
}

#[inline(always)]
pub(crate) fn cpowi(mut base: Complex64, k: i32) -> Complex64 {
    if k == 0 {
        return [1.0, 0.0];
    }
    let neg = k < 0;
    let mut e = k.unsigned_abs();
    let mut acc = [1.0, 0.0];
    while e > 0 {
        if e & 1 == 1 {
            acc = cmul(acc, base);
        }
        e >>= 1;
        if e > 0 {
            base = cmul(base, base);
        }
    }
    if neg {
        crecip(acc)
    } else {
        acc
    }
}

pub(crate) fn eval_unary_complex(op: Opcode, z: Complex64) -> Complex64 {
    match op {
        Opcode::Neg => [-z[0], -z[1]],
        Opcode::Recip => crecip(z),
        Opcode::Square => cmul(z, z),
        Opcode::Sin => {
            let (re, im) = (z[0].sin() * z[1].cosh(), z[0].cos() * z[1].sinh());
            [re, im]
        }
        Opcode::Cos => {
            let (re, im) = (z[0].cos() * z[1].cosh(), -z[0].sin() * z[1].sinh());
            [re, im]
        }
        Opcode::Tan => cdiv(
            eval_unary_complex(Opcode::Sin, z),
            eval_unary_complex(Opcode::Cos, z),
        ),
        Opcode::Cot => cdiv(
            eval_unary_complex(Opcode::Cos, z),
            eval_unary_complex(Opcode::Sin, z),
        ),
        Opcode::Sec => crecip(eval_unary_complex(Opcode::Cos, z)),
        Opcode::Csc => crecip(eval_unary_complex(Opcode::Sin, z)),
        Opcode::Exp => cexp(z),
        Opcode::Log => clog(z),
        Opcode::Sqrt => csqrt(z),
        // Complex magnitude is a real value.
        Opcode::Abs => [z[0].hypot(z[1]), 0.0],
        Opcode::Sinh => {
            let (re, im) = (z[0].sinh() * z[1].cos(), z[0].cosh() * z[1].sin());
            [re, im]
        }
        Opcode::Cosh => {
            let (re, im) = (z[0].cosh() * z[1].cos(), z[0].sinh() * z[1].sin());
            [re, im]
        }
        Opcode::Tanh => cdiv(
            eval_unary_complex(Opcode::Sinh, z),
            eval_unary_complex(Opcode::Cosh, z),
        ),
        Opcode::Asin => {
            // -i * log(i z + sqrt(1 - z^2))
            let iz = c(-z[1], z[0]);
            let one_minus_z2 = csub([1.0, 0.0], cmul(z, z));
            let root = csqrt(one_minus_z2);
            let l = clog(cadd(iz, root));
            // multiply by -i: (a+bi)(-i) = b - ai
            [l[1], -l[0]]
        }
        Opcode::Atan => {
            // (i/2) * (log(1 - i z) - log(1 + i z))
            let iz = c(-z[1], z[0]);
            let a = clog(csub([1.0, 0.0], iz));
            let b = clog(cadd([1.0, 0.0], iz));
            let d = csub(a, b);
            // (i/2)(x+yi) = -y/2 + x/2 i
            [-0.5 * d[1], 0.5 * d[0]]
        }
        _ => [f64::NAN, f64::NAN],
    }
}

// ----------------------------------------------------------------------
// Scalar f64
// ----------------------------------------------------------------------

/// Evaluates one real point. `scratch.len() >= program.num_slots`.
///
/// Programmes with scalar `params` must use [`eval_scalar_with_params`].
pub fn eval_scalar(
    program: &FlatProgram,
    inputs: &[f64],
    outputs: &mut [f64],
    scratch: &mut [f64],
) -> Result<(), JitError> {
    eval_scalar_with_params(program, inputs, &[], outputs, scratch)
}

/// Evaluates one real point with `n_params` per-sweep scalar values.
pub fn eval_scalar_with_params(
    program: &FlatProgram,
    inputs: &[f64],
    params: &[f64],
    outputs: &mut [f64],
    scratch: &mut [f64],
) -> Result<(), JitError> {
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
    if params.len() != program.n_params {
        return Err(JitError::ParamMismatch {
            expected: program.n_params,
            got: params.len(),
        });
    }
    if scratch.len() < program.scratch_len() {
        return Err(JitError::ScratchTooSmall {
            needed: program.scratch_len(),
            got: scratch.len(),
        });
    }
    for ins in &program.instrs {
        exec_scalar(program, ins, inputs, params, scratch)?;
    }
    for (o, &slot) in outputs.iter_mut().zip(&program.output_slots) {
        *o = scratch[slot as usize];
    }
    Ok(())
}

#[inline(always)]
fn exec_scalar(
    program: &FlatProgram,
    ins: &Instr8,
    inputs: &[f64],
    params: &[f64],
    scratch: &mut [f64],
) -> Result<(), JitError> {
    let dst = ins.dst as usize;
    match ins.op_kind().ok_or(JitError::BadOpcode(ins.op))? {
        Opcode::LoadInput => {
            scratch[dst] = *inputs
                .get(ins.src0 as usize)
                .ok_or(JitError::OutOfRange("input index"))?;
        }
        Opcode::LoadParam => {
            scratch[dst] = *params
                .get(ins.src0 as usize)
                .ok_or(JitError::OutOfRange("param index"))?;
        }
        Opcode::LoadConst => {
            scratch[dst] = *program
                .consts
                .get(ins.src0 as usize)
                .ok_or(JitError::OutOfRange("constant index"))?;
        }
        Opcode::LoadComplexConst => {
            return Err(JitError::UnsupportedOp {
                op: "complex constant in the real evaluator",
            });
        }
        Opcode::Add => scratch[dst] = scratch[ins.src0 as usize] + scratch[ins.src1 as usize],
        Opcode::Sub => scratch[dst] = scratch[ins.src0 as usize] - scratch[ins.src1 as usize],
        Opcode::Mul => scratch[dst] = scratch[ins.src0 as usize] * scratch[ins.src1 as usize],
        Opcode::Div => scratch[dst] = scratch[ins.src0 as usize] / scratch[ins.src1 as usize],
        Opcode::FmaAcc => {
            scratch[dst] = crate::fma::fast_fma(
                scratch[ins.src0 as usize],
                scratch[ins.src1 as usize],
                scratch[dst],
            );
        }
        Opcode::Hypot2 => {
            scratch[dst] = hypot2_f64(scratch[ins.src0 as usize], scratch[ins.src1 as usize]);
        }
        Opcode::LogSumExp2 => {
            scratch[dst] = logsumexp2_f64(scratch[ins.src0 as usize], scratch[ins.src1 as usize]);
        }
        Opcode::Powi => {
            scratch[dst] = powi_f64(scratch[ins.src0 as usize], ins.exponent() as i32);
        }
        Opcode::Powf => {
            scratch[dst] = scratch[ins.src0 as usize].powf(scratch[ins.src1 as usize]);
        }
        op => {
            scratch[dst] = eval_unary_f64(op, scratch[ins.src0 as usize]);
        }
    }
    Ok(())
}

// ----------------------------------------------------------------------
// Complex
// ----------------------------------------------------------------------

/// Evaluates one complex point, e.g. `s = jω` for an MNA transfer function.
///
/// Programmes with scalar `params` must use [`eval_complex_with_params`].
pub fn eval_complex(
    program: &FlatProgram,
    inputs: &[Complex64],
    outputs: &mut [Complex64],
    scratch: &mut [Complex64],
) -> Result<(), JitError> {
    eval_complex_with_params(program, inputs, &[], outputs, scratch)
}

/// Evaluates one complex point with `n_params` per-sweep scalar parameters.
pub fn eval_complex_with_params(
    program: &FlatProgram,
    inputs: &[Complex64],
    params: &[Complex64],
    outputs: &mut [Complex64],
    scratch: &mut [Complex64],
) -> Result<(), JitError> {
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
    if params.len() != program.n_params {
        return Err(JitError::ParamMismatch {
            expected: program.n_params,
            got: params.len(),
        });
    }
    if scratch.len() < program.scratch_len() {
        return Err(JitError::ScratchTooSmall {
            needed: program.scratch_len(),
            got: scratch.len(),
        });
    }
    for ins in &program.instrs {
        let dst = ins.dst as usize;
        match ins.op_kind().ok_or(JitError::BadOpcode(ins.op))? {
            Opcode::LoadInput => {
                scratch[dst] = *inputs
                    .get(ins.src0 as usize)
                    .ok_or(JitError::OutOfRange("input index"))?;
            }
            Opcode::LoadParam => {
                scratch[dst] = *params
                    .get(ins.src0 as usize)
                    .ok_or(JitError::OutOfRange("param index"))?;
            }
            Opcode::LoadConst => {
                let v = *program
                    .consts
                    .get(ins.src0 as usize)
                    .ok_or(JitError::OutOfRange("constant index"))?;
                scratch[dst] = c(v, 0.0);
            }
            Opcode::LoadComplexConst => {
                scratch[dst] = *program
                    .complex_consts
                    .get(ins.src0 as usize)
                    .ok_or(JitError::OutOfRange("complex constant index"))?;
            }
            Opcode::Add => {
                scratch[dst] = cadd(scratch[ins.src0 as usize], scratch[ins.src1 as usize])
            }
            Opcode::Sub => {
                scratch[dst] = csub(scratch[ins.src0 as usize], scratch[ins.src1 as usize])
            }
            Opcode::Mul => {
                scratch[dst] = cmul(scratch[ins.src0 as usize], scratch[ins.src1 as usize])
            }
            Opcode::Div => {
                scratch[dst] = cdiv(scratch[ins.src0 as usize], scratch[ins.src1 as usize])
            }
            Opcode::FmaAcc => {
                let prod = cmul(scratch[ins.src0 as usize], scratch[ins.src1 as usize]);
                scratch[dst] = cadd(prod, scratch[dst]);
            }
            Opcode::Hypot2 => {
                scratch[dst] =
                    hypot2_complex(scratch[ins.src0 as usize], scratch[ins.src1 as usize]);
            }
            Opcode::LogSumExp2 => {
                scratch[dst] =
                    logsumexp2_complex(scratch[ins.src0 as usize], scratch[ins.src1 as usize]);
            }
            Opcode::Powi => {
                scratch[dst] = cpowi(scratch[ins.src0 as usize], ins.exponent() as i32);
            }
            Opcode::Powf => {
                scratch[dst] = cpowf(scratch[ins.src0 as usize], scratch[ins.src1 as usize]);
            }
            op => {
                scratch[dst] = eval_unary_complex(op, scratch[ins.src0 as usize]);
            }
        }
    }
    for (o, &slot) in outputs.iter_mut().zip(&program.output_slots) {
        *o = scratch[slot as usize];
    }
    Ok(())
}

// ----------------------------------------------------------------------
// Exact Fp30 (Montgomery domain)
// ----------------------------------------------------------------------

#[inline(always)]
fn mont_mul(a: u32, b: u32, fp: &FourierPrime) -> u32 {
    fourier_reduction(a, b, fp)
}

#[inline(always)]
fn add_mod(a: u32, b: u32, p: u32) -> u32 {
    Fp30(a).add(Fp30(b), p).value()
}

#[inline(always)]
fn sub_mod(a: u32, b: u32, p: u32) -> u32 {
    Fp30(a).sub(Fp30(b), p).value()
}

/// Montgomery exponentiation: `base^exp * R mod p`.
fn mont_pow(mut base: u32, mut exp: u64, fp: &FourierPrime) -> u32 {
    let mut acc = fp.r;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mont_mul(acc, base, fp);
        }
        exp >>= 1;
        if exp > 0 {
            base = mont_mul(base, base, fp);
        }
    }
    acc
}

/// Montgomery inverse via Fermat: `a^-1 * R mod p`.
#[inline]
fn mont_inv(a: u32, fp: &FourierPrime) -> Option<u32> {
    if a == 0 {
        return None;
    }
    Some(mont_pow(a, (fp.p - 2) as u64, fp))
}

/// Evaluates a program exactly modulo a 30-bit Fourier prime.
///
/// Inputs and outputs are canonical residues; internal values are Montgomery
/// (`x * 2^rpow mod p`), matching `zym_gpu::FP30_ARITH_WGSL` bit for bit.
pub fn eval_fp30(
    program: &FlatProgram,
    inputs: &[u32],
    outputs: &mut [u32],
    scratch: &mut [u32],
    fp: &FourierPrime,
) -> Result<(), JitError> {
    if program.fp30_consts.len() != program.consts.len() {
        return Err(JitError::NotCompiledForFp30);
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
    if scratch.len() < program.scratch_len() {
        return Err(JitError::ScratchTooSmall {
            needed: program.scratch_len(),
            got: scratch.len(),
        });
    }
    let p = fp.p;
    for ins in &program.instrs {
        let dst = ins.dst as usize;
        let op = ins.op_kind().ok_or(JitError::BadOpcode(ins.op))?;
        match op {
            Opcode::LoadInput => {
                let v = *inputs
                    .get(ins.src0 as usize)
                    .ok_or(JitError::OutOfRange("input index"))?;
                // Normal value -> Montgomery: x * R mod p.
                scratch[dst] = fp.frep(v % p);
            }
            Opcode::LoadConst => {
                scratch[dst] = *program
                    .fp30_consts
                    .get(ins.src0 as usize)
                    .ok_or(JitError::OutOfRange("constant index"))?;
            }
            Opcode::LoadComplexConst => {
                return Err(JitError::UnsupportedOp {
                    op: "complex constant under Fp30",
                });
            }
            Opcode::Add => {
                scratch[dst] = add_mod(scratch[ins.src0 as usize], scratch[ins.src1 as usize], p)
            }
            Opcode::Sub => {
                scratch[dst] = sub_mod(scratch[ins.src0 as usize], scratch[ins.src1 as usize], p)
            }
            Opcode::Mul => {
                scratch[dst] = mont_mul(scratch[ins.src0 as usize], scratch[ins.src1 as usize], fp)
            }
            Opcode::Square => {
                let a = scratch[ins.src0 as usize];
                scratch[dst] = mont_mul(a, a, fp);
            }
            Opcode::Div => {
                let inv =
                    mont_inv(scratch[ins.src1 as usize], fp).ok_or(JitError::DivisionByZero)?;
                scratch[dst] = mont_mul(scratch[ins.src0 as usize], inv, fp);
            }
            Opcode::Recip => {
                let inv =
                    mont_inv(scratch[ins.src0 as usize], fp).ok_or(JitError::DivisionByZero)?;
                scratch[dst] = mont_mul(fp.r, inv, fp);
            }
            Opcode::FmaAcc => {
                let prod = mont_mul(scratch[ins.src0 as usize], scratch[ins.src1 as usize], fp);
                scratch[dst] = add_mod(prod, scratch[dst], p);
            }
            Opcode::Neg => {
                scratch[dst] = sub_mod(0, scratch[ins.src0 as usize], p);
            }
            Opcode::Powi => {
                let base = scratch[ins.src0 as usize];
                let exp = ins.exponent() as i32;
                scratch[dst] = if exp < 0 {
                    let inv = mont_inv(base, fp).ok_or(JitError::DivisionByZero)?;
                    mont_pow(inv, exp.unsigned_abs() as u64, fp)
                } else {
                    mont_pow(base, exp as u64, fp)
                };
            }
            Opcode::Powf => {
                return Err(JitError::UnsupportedOp {
                    op: "powf is not a field operation",
                })
            }
            Opcode::LoadParam => {
                return Err(JitError::UnsupportedOp {
                    op: "scalar param load under Fp30",
                })
            }
            _ => {
                return Err(JitError::UnsupportedOp {
                    op: "transcendental function under Fp30",
                })
            }
        }
    }
    for (o, &slot) in outputs.iter_mut().zip(&program.output_slots) {
        // Montgomery -> normal: x * R^-1 mod p.
        *o = fourier_reduction(scratch[slot as usize], 1, fp);
    }
    Ok(())
}
