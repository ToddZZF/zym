//! Tier-2 WGSL straight-line code generation.
//!
//! Emits a complete, standalone compute shader (`@workgroup_size(256)`) from a
//! [`FlatProgram`], with a SoA storage layout:
//!
//! ```wgsl
//! inputs[var_idx * n_pts + gid]
//! outputs[out_idx * n_pts + gid]
//! ```
//!
//! Three profiles are supported:
//!
//! * [`WgslProfile::F32`] — universal WebGPU baseline;
//! * [`WgslProfile::F64`] — requires `wgpu::Features::SHADER_F64`;
//! * [`WgslProfile::Fp30`] — exact 30-bit Montgomery arithmetic for modular
//!   multi-point polynomial evaluation, bit-identical to
//!   [`crate::interp::eval_fp30`].
//!
//! The emitted body mirrors the program's *physical slot* assignment, so slot
//! reuse directly shrinks the declared variable set and `FmaAcc` keeps its
//! in-place `dst = fma(a, b, dst)` semantics.
//!
//! ## Binding layouts
//!
//! [`emit_wgsl`] is the standalone/external layout consumed by `zym-wasm` and
//! `zym-py`; constants are inlined as literals so a caller only needs the
//! three (or four, with params) bindings:
//!
//! ```text
//! 0: inputs (storage, read)
//! 1: outputs (storage, read_write)
//! 2: params: EvalParams (uniform)
//! 3: param_vals (storage, read; only when n_params > 0)
//! 4: status (storage, read_write, atomic<u32>; Fp30 only)
//! ```
//!
//! [`emit_wgsl_device`] backs [`crate::gpu_eval::CompiledGpuEval`]. Constants
//! live in a runtime buffer so one pipeline can be reused for isomorphic
//! programmes with different constant pools, and Fp30 shaders report division
//! by zero through a status buffer:
//!
//! ```text
//! 0: inputs (storage, read)
//! 1: outputs (storage, read_write)
//! 2: params: EvalParams (uniform)
//! 4: const_vals (storage, read)
//! 5: status (storage, read_write, atomic<u32>; Fp30 only)
//! ```

use zym_core::coeff::FourierPrime;

use crate::ir::{FlatProgram, Instr8, Opcode};
use crate::JitError;

/// `FP30_ARITH_WGSL` from `zym-gpu`, vendored so shader emission works on
/// targets where the wgpu dependency is disabled (e.g. `wasm32` without the
/// `gpu` feature). A test asserts the two copies stay identical.
pub const FP30_ARITH_WGSL: &str = include_str!("../shaders/fp30_arith.wgsl");

/// Arithmetic domain and precision of the emitted shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WgslProfile {
    F32,
    F64,
    Fp30(FourierPrime),
}

impl WgslProfile {
    pub const fn is_modular(self) -> bool {
        matches!(self, Self::Fp30(_))
    }

    pub const fn element_type(self) -> &'static str {
        match self {
            Self::Fp30(_) => "u32",
            Self::F32 => "f32",
            Self::F64 => "f64",
        }
    }
}

struct Emitter<'a> {
    program: &'a FlatProgram,
    profile: WgslProfile,
    out: String,
    /// Monotonic counter for `Powi` temporaries.
    tmp: usize,
    /// Read constants from `@binding(4)` instead of inlining literals.
    const_buffer: bool,
}

/// Emits the complete standalone WGSL shader for `program` under `profile`.
///
/// Constants are inlined; the binding layout is the one documented at the top
/// of this module and used by `zym-wasm` / `zym-py`.
pub fn emit_wgsl(program: &FlatProgram, profile: WgslProfile) -> Result<String, JitError> {
    emit(program, profile, false)
}

/// Emits the WGSL used by [`crate::gpu_eval::CompiledGpuEval`].
///
/// Constants are read from a runtime storage buffer (`@binding(4)`), so the
/// compiled pipeline depends on the instruction shape only and can be reused
/// for isomorphic programmes whose numeric literals differ. Fp30 shaders also
/// declare an atomic status buffer (`@binding(5)`) and record a zero divisor in
/// `Div`, `Recip` and negative `Powi`; the host maps that back to
/// [`JitError::DivisionByZero`], matching the CPU evaluator.
pub fn emit_wgsl_device(program: &FlatProgram, profile: WgslProfile) -> Result<String, JitError> {
    emit(program, profile, true)
}

fn emit(
    program: &FlatProgram,
    profile: WgslProfile,
    const_buffer: bool,
) -> Result<String, JitError> {
    program.validate()?;
    if const_buffer && program.n_params > 0 {
        // Device mode does not declare `param_vals`; parameters belong to the
        // CPU multi-output kernels (the standalone `emit_wgsl` layout does
        // declare the binding).
        return Err(JitError::UnsupportedOp {
            op: "scalar params on the GPU tier",
        });
    }
    if profile.is_modular() && !program.supports_fp30 {
        return Err(JitError::UnsupportedOp {
            op: "program contains non-field operations",
        });
    }
    if profile.is_modular() && program.fp30_consts.len() != program.consts.len() {
        return Err(JitError::NotCompiledForFp30);
    }
    let mut e = Emitter {
        program,
        profile,
        out: String::with_capacity(1024 + program.instrs.len() * 48),
        tmp: 0,
        const_buffer,
    };
    e.emit_header();
    e.emit_stable_helpers();
    e.emit_body()?;
    Ok(e.out)
}

impl<'a> Emitter<'a> {
    fn ty(&self) -> &'static str {
        self.profile.element_type()
    }

    fn is_fp30(&self) -> bool {
        self.profile.is_modular()
    }

    fn line(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn emit_header(&mut self) {
        if self.is_fp30() {
            // The exactness-critical arithmetic prefix leads the shader.
            self.out.push_str(FP30_ARITH_WGSL);
            self.out.push('\n');
        }
        self.line("// zym-jit straight-line SSA evaluator.");
        self.line("// SoA layout: inputs[var * n_pts + gid], outputs[out * n_pts + gid].");
        self.line("");
        if !self.is_fp30() {
            // Keep one uniform layout for every profile.
            self.line("struct FpCtx {");
            self.line("  p: u32,");
            self.line("  c: u32,");
            self.line("  npow: u32,");
            self.line("  rpow: u32,");
            self.line("  r: u32,");
            self.line("  rnpow: u32,");
            self.line("  r2: u32,");
            self.line("  _pad: u32,");
            self.line("};");
            self.line("");
        }
        self.line("struct EvalParams {");
        self.line("  n_pts: u32,");
        self.line("  n_inputs: u32,");
        self.line("  n_outputs: u32,");
        self.line("  _pad0: u32,");
        self.line("  fp: FpCtx,");
        self.line("};");
        self.line("");
        self.line(&format!(
            "@group(0) @binding(0) var<storage, read> inputs: array<{}>;",
            self.ty()
        ));
        self.line(&format!(
            "@group(0) @binding(1) var<storage, read_write> outputs: array<{}>;",
            self.ty()
        ));
        self.line("@group(0) @binding(2) var<uniform> params: EvalParams;");
        if self.program.n_params > 0 && !self.const_buffer {
            // Per-sweep scalar parameters. Emitted only for parameterised
            // programmes so every existing single-output shader (and the
            // `zym-wasm` binding contract) stays byte-for-byte identical.
            self.line(&format!(
                "@group(0) @binding(3) var<storage, read> param_vals: array<{}>;",
                self.ty()
            ));
        }
        if self.const_buffer {
            self.line(&format!(
                "@group(0) @binding(4) var<storage, read> const_vals: array<{}>;",
                self.ty()
            ));
        }
        if self.is_fp30() {
            // The GPU pipeline cannot return an error mid-dispatch; record a
            // zero divisor so the host can report `DivisionByZero` after the
            // readback, exactly like `interp::eval_fp30`.
            let binding = if self.const_buffer { 5 } else { 4 };
            self.line(&format!(
                "@group(0) @binding({binding}) var<storage, read_write> status: array<atomic<u32>>;"
            ));
        }
        self.line("");
        if matches!(self.profile, WgslProfile::F64) {
            // naga 0.20's constant evaluator does not fold unary minus on an
            // `f64` literal, so negative constants go through a runtime
            // function instead of `-1.0lf`.
            self.line("fn zym_neg_f64(x: f64) -> f64 { return -x; }");
            self.line("");
        }
        if self.is_fp30() {
            self.line("fn zym_pow_mont(base: u32, exp: u32, fp: FpCtx) -> u32 {");
            self.line("  var acc = fp.r;");
            self.line("  var b = base;");
            self.line("  var e = exp;");
            self.line("  loop {");
            self.line("    if (e == 0u) { break; }");
            self.line("    if ((e & 1u) == 1u) { acc = fourier_reduction(acc, b, fp); }");
            self.line("    e = e >> 1u;");
            self.line("    if (e == 0u) { break; }");
            self.line("    b = fourier_reduction(b, b, fp);");
            self.line("  }");
            self.line("  return acc;");
            self.line("}");
            self.line("fn zym_inv_mont(a: u32, fp: FpCtx) -> u32 {");
            self.line("  return zym_pow_mont(a, fp.p - 2u, fp);");
            self.line("}");
            self.line("");
        }
    }

    /// Emits `zym_hypot2` / `zym_lse2` only when the program uses them, so
    /// shaders for programs without stable opcodes are byte-for-byte
    /// unchanged.
    fn emit_stable_helpers(&mut self) {
        if self.is_fp30() {
            return;
        }
        let ty = self.ty();
        let uses_hypot = self
            .program
            .instrs
            .iter()
            .any(|ins| ins.op == Opcode::Hypot2 as u8);
        let uses_lse = self
            .program
            .instrs
            .iter()
            .any(|ins| ins.op == Opcode::LogSumExp2 as u8);
        if uses_hypot {
            // Branchless: `select(false_value, true_value, cond)` keeps every
            // workgroup lane on the same instruction path.
            self.line(&format!("fn zym_hypot2(a: {ty}, b: {ty}) -> {ty} {{"));
            self.line("  let ax = abs(a);");
            self.line("  let bx = abs(b);");
            self.line("  let hi = max(ax, bx);");
            self.line("  let lo = min(ax, bx);");
            self.line("  let safe_hi = select(hi, hi + 1.0, hi == 0.0);");
            self.line("  let r = lo / safe_hi;");
            self.line("  let base = hi * sqrt(1.0 + r * r);");
            self.line("  let res = select(base, hi, hi * 0.0 != 0.0);");
            self.line("  return select(res, (a - a) + (b - b), a != a || b != b);");
            self.line("}");
            self.line("");
        }
        if uses_lse {
            self.line(&format!("fn zym_lse2(a: {ty}, b: {ty}) -> {ty} {{"));
            self.line("  let hi = max(a, b);");
            self.line("  let lo = min(a, b);");
            self.line("  let base = hi + log(1.0 + exp(lo - hi));");
            self.line("  let res = select(base, hi, hi * 0.0 != 0.0);");
            self.line("  return select(res, (a - a) + (b - b), a != a || b != b);");
            self.line("}");
            self.line("");
        }
    }

    fn emit_body(&mut self) -> Result<(), JitError> {
        let ty = self.ty();
        self.line("@compute @workgroup_size(256)");
        self.line("fn main(@builtin(global_invocation_id) gid: vec3<u32>) {");
        // 2-D dispatches spill into `gid.y`; the flat id must include it or
        // every y row would repeat the first 65,535 workgroups.
        self.line("  let p = gid.x + gid.y * (65535u * 256u);");
        self.line("  if (p >= params.n_pts) { return; }");
        self.line("  let n = params.n_pts;");
        if self.is_fp30() {
            self.line("  let fp = params.fp;");
        }
        for slot in 0..self.program.num_slots {
            self.line(&format!("  var s{slot}: {ty};"));
        }
        for ins in &self.program.instrs {
            self.emit_instr(ins)?;
        }
        for (o, &slot) in self.program.output_slots.iter().enumerate() {
            if self.is_fp30() {
                self.line(&format!("  outputs[{o}u * n + p] = inv_frep(s{slot}, fp);"));
            } else {
                self.line(&format!("  outputs[{o}u * n + p] = s{slot};"));
            }
        }
        self.line("}");
        Ok(())
    }

    fn emit_instr(&mut self, ins: &Instr8) -> Result<(), JitError> {
        let op = ins.op_kind().ok_or(JitError::BadOpcode(ins.op))?;
        let d = ins.dst;
        let a = ins.src0;
        let b = ins.src1;
        let fp30 = self.is_fp30();
        match op {
            Opcode::LoadInput => {
                if fp30 {
                    self.line(&format!("  s{d} = frep(inputs[{a}u * n + p], fp);"));
                } else {
                    self.line(&format!("  s{d} = inputs[{a}u * n + p];"));
                }
            }
            Opcode::LoadParam => {
                if fp30 {
                    return Err(JitError::UnsupportedOp {
                        op: "scalar param under Fp30",
                    });
                }
                self.line(&format!("  s{d} = param_vals[{a}u];"));
            }
            Opcode::LoadConst => {
                if self.const_buffer {
                    self.line(&format!("  s{d} = const_vals[{a}u];"));
                } else if fp30 {
                    let v = *self
                        .program
                        .fp30_consts
                        .get(a as usize)
                        .ok_or(JitError::OutOfRange("constant index"))?;
                    self.line(&format!("  s{d} = {v}u;"));
                } else {
                    let v = *self
                        .program
                        .consts
                        .get(a as usize)
                        .ok_or(JitError::OutOfRange("constant index"))?;
                    let lit = match self.profile {
                        WgslProfile::F32 => f32_literal(v),
                        WgslProfile::F64 => f64_literal(v),
                        WgslProfile::Fp30(_) => unreachable!(),
                    };
                    self.line(&format!("  s{d} = {lit};"));
                }
            }
            Opcode::Add => {
                if fp30 {
                    self.line(&format!("  s{d} = add_mod(s{a}, s{b}, fp.p);"));
                } else {
                    self.line(&format!("  s{d} = s{a} + s{b};"));
                }
            }
            Opcode::Sub => {
                if fp30 {
                    self.line(&format!("  s{d} = sub_mod(s{a}, s{b}, fp.p);"));
                } else {
                    self.line(&format!("  s{d} = s{a} - s{b};"));
                }
            }
            Opcode::Mul => {
                if fp30 {
                    self.line(&format!("  s{d} = fourier_reduction(s{a}, s{b}, fp);"));
                } else {
                    self.line(&format!("  s{d} = s{a} * s{b};"));
                }
            }
            Opcode::Div => {
                if fp30 {
                    self.line(&format!(
                        "  if (s{b} == 0u) {{ atomicStore(&status[0], 1u); }}"
                    ));
                    self.line(&format!(
                        "  s{d} = fourier_reduction(s{a}, zym_inv_mont(s{b}, fp), fp);"
                    ));
                } else {
                    self.line(&format!("  s{d} = s{a} / s{b};"));
                }
            }
            Opcode::FmaAcc => {
                if fp30 {
                    self.line(&format!(
                        "  s{d} = add_mod(fourier_reduction(s{a}, s{b}, fp), s{d}, fp.p);"
                    ));
                } else {
                    self.line(&format!("  s{d} = fma(s{a}, s{b}, s{d});"));
                }
            }
            Opcode::Neg => {
                if fp30 {
                    self.line(&format!("  s{d} = sub_mod(0u, s{a}, fp.p);"));
                } else {
                    self.line(&format!("  s{d} = -s{a};"));
                }
            }
            Opcode::Recip => {
                if fp30 {
                    self.line(&format!(
                        "  if (s{a} == 0u) {{ atomicStore(&status[0], 1u); }}"
                    ));
                    self.line(&format!("  s{d} = zym_inv_mont(s{a}, fp);"));
                } else {
                    self.line(&format!("  s{d} = 1.0 / s{a};"));
                }
            }
            Opcode::Square => {
                if fp30 {
                    self.line(&format!("  s{d} = fourier_reduction(s{a}, s{a}, fp);"));
                } else {
                    self.line(&format!("  s{d} = s{a} * s{a};"));
                }
            }
            Opcode::Powi => {
                self.emit_powi(d, a, ins.exponent() as i32);
            }
            Opcode::Powf => {
                if fp30 {
                    return Err(JitError::UnsupportedOp {
                        op: "powf is not a field operation",
                    });
                }
                self.line(&format!("  s{d} = pow(s{a}, s{b});"));
            }
            Opcode::Hypot2 => {
                if fp30 {
                    return Err(JitError::UnsupportedOp {
                        op: "hypot2 is not a field operation",
                    });
                }
                self.line(&format!("  s{d} = zym_hypot2(s{a}, s{b});"));
            }
            Opcode::LogSumExp2 => {
                if fp30 {
                    return Err(JitError::UnsupportedOp {
                        op: "logsumexp2 is not a field operation",
                    });
                }
                self.line(&format!("  s{d} = zym_lse2(s{a}, s{b});"));
            }
            op if op.is_function() => {
                if fp30 {
                    return Err(JitError::UnsupportedOp {
                        op: "transcendental function under Fp30",
                    });
                }
                let expr = match op {
                    Opcode::Sin => format!("sin(s{a})"),
                    Opcode::Cos => format!("cos(s{a})"),
                    Opcode::Tan => format!("tan(s{a})"),
                    Opcode::Cot => format!("cos(s{a}) / sin(s{a})"),
                    Opcode::Sec => format!("1.0 / cos(s{a})"),
                    Opcode::Csc => format!("1.0 / sin(s{a})"),
                    Opcode::Exp => format!("exp(s{a})"),
                    Opcode::Log => format!("log(s{a})"),
                    Opcode::Sqrt => format!("sqrt(s{a})"),
                    Opcode::Abs => format!("abs(s{a})"),
                    Opcode::Sinh => format!("sinh(s{a})"),
                    Opcode::Cosh => format!("cosh(s{a})"),
                    Opcode::Tanh => format!("tanh(s{a})"),
                    Opcode::Asin => format!("asin(s{a})"),
                    Opcode::Atan => format!("atan(s{a})"),
                    _ => unreachable!(),
                };
                self.line(&format!("  s{d} = {expr};"));
            }
            _ => {
                return Err(JitError::UnsupportedOp { op: op.name() });
            }
        }
        Ok(())
    }

    /// Unrolled exponentiation-by-squaring for a small integer exponent.
    fn emit_powi(&mut self, d: u16, a: u16, k: i32) {
        if k == 0 {
            let one = if self.is_fp30() {
                "fp.r".to_string()
            } else {
                "1.0".to_string()
            };
            self.line(&format!("  s{d} = {one};"));
            return;
        }
        if k == 1 {
            self.line(&format!("  s{d} = s{a};"));
            return;
        }
        let neg = k < 0;
        let e = k.unsigned_abs();
        let base = format!("s{a}");
        let mut cur = self.tmp;
        let mut name = format!("t{cur}");
        self.line(&format!("  let {name} = {base};"));
        let bits = 32 - e.leading_zeros();
        for i in (0..bits - 1).rev() {
            let sq = format!("t{}", cur + 1);
            self.emit_mul_stmt(&sq, &name, &name);
            cur += 1;
            name = sq;
            if (e >> i) & 1 == 1 {
                let mul = format!("t{}", cur + 1);
                self.emit_mul_stmt(&mul, &name, &base);
                cur += 1;
                name = mul;
            }
        }
        self.tmp = cur + 1;
        if neg {
            if self.is_fp30() {
                self.line(&format!(
                    "  if ({name} == 0u) {{ atomicStore(&status[0], 1u); }}"
                ));
                self.line(&format!("  s{d} = zym_inv_mont({name}, fp);"));
            } else {
                self.line(&format!("  s{d} = 1.0 / {name};"));
            }
        } else {
            self.line(&format!("  s{d} = {name};"));
        }
    }

    fn emit_mul_stmt(&mut self, dst: &str, a: &str, b: &str) {
        if self.is_fp30() {
            self.line(&format!("  let {dst} = fourier_reduction({a}, {b}, fp);"));
        } else {
            self.line(&format!("  let {dst} = {a} * {b};"));
        }
    }
}

fn f32_literal(v: f64) -> String {
    let x = v as f32;
    if x.is_nan() {
        return "bitcast<f32>(0x7fc00000u)".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "bitcast<f32>(0x7f800000u)".to_string()
        } else {
            "bitcast<f32>(0xff800000u)".to_string()
        };
    }
    let s = format!("{x:?}");
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    }
}

fn f64_literal(v: f64) -> String {
    if v.is_nan() {
        return "bitcast<f64>(0x7ff8000000000000u)".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 {
            "bitcast<f64>(0x7ff0000000000000u)".to_string()
        } else {
            "bitcast<f64>(0xfff0000000000000u)".to_string()
        };
    }
    let (neg, v) = if v.is_sign_negative() {
        (true, -v)
    } else {
        (false, v)
    };
    let s = format!("{v:?}");
    let s = if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    };
    if neg {
        format!("zym_neg_f64({s}lf)")
    } else {
        format!("{s}lf")
    }
}
