//! # zym-jit — Phase 4A
//!
//! Ultra-fast numerical and modular evaluation of hash-consed symbolic DAGs
//! and MNA transfer functions.
//!
//! ## Pipeline
//!
//! ```text
//! ExprId DAG ─► explicit-stack post-order (O(V) global CSE)
//!             ─► CPE + constant folding + FMA/Powi lowering
//!             ─► linear-scan liveness with physical slot reuse
//!             ─► FlatProgram { instrs: Vec<Instr8>, consts, .. }
//! ```
//!
//! ## Tiers
//!
//! | Tier | Backend | Dispatch rule |
//! |------|---------|---------------|
//! | 0 | scalar `f64` / `Complex64` | `n_pts <= 16 && node_count <= 64` |
//! | 1 | `wide::f64x4` / AVX2+FMA 8-lane (+ Rayon) | everything else on the CPU |
//! | 2 | WGSL compute shader (`F32` / `F64` / `Fp30`) | hardware GPU, `n_pts >= 4096` |
//!
//! Every backend is bit-for-bit deterministic within its arithmetic domain;
//! the exact `Fp30` evaluator mirrors the WGSL Montgomery kernel so modular
//! results agree exactly.

use zym_core::{Arena, ExprId};

pub mod bridge;
pub mod cpe;
mod fma;
pub mod interp;
pub mod ir;
mod norm;
pub mod simd_eval;
#[cfg(not(target_arch = "wasm32"))]
pub mod simd_math;
pub mod skeleton;
pub mod wasm_codegen;
pub mod wgsl_codegen;

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub mod x86_codegen;
#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub mod x86_exec;
#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
mod x86_helpers;

#[cfg(feature = "gpu")]
pub mod gpu_eval;

#[cfg(feature = "cranelift")]
pub mod cranelift_backend;

pub use bridge::{
    compile_mna_transfer, compile_rational_poly, eval_bode_sweep, MnaTransfer, MnaTransferFunction,
};
pub use cpe::{
    eliminate_common_pairs, CpePlan, CpeTemp, Operand, MAX_CPE_CACHE, MAX_CPE_ITERATIONS,
    MAX_CPE_TEMPS,
};
pub use interp::{
    eval_complex, eval_complex_with_params, eval_fp30, eval_scalar, eval_scalar_with_params,
    Complex64,
};
pub use ir::{
    coeff_to_f64, coeff_to_fp30, compile, compile_multi, CompileOptions, Compiler, FlatProgram,
    Instr8, Opcode,
};
pub use simd_eval::{
    eval_batch, eval_batch_8lane, eval_batch_f32_reference, eval_batch_wide4,
    eval_complex_batch_soa, eval_multi_real_ptrs_into, simd_kernel_name, COMPLEX_PARALLEL_MIN_PTS,
    INLINE_COLS, L1_TILE_PTS, MULTI_CHUNK_PTS, MULTI_WORK_THRESHOLD, PARALLEL_MIN_PTS, PAR_CHUNK,
    SIMD_MIN_PTS,
};
pub use skeleton::{SkeletonCache, DEFAULT_SKELETON_CACHE_ENTRIES};

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub use x86_codegen::{NativeCache, NativeKernel, NativeMode};
#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub use x86_exec::{detect_native_isa, NativeIsa};

#[cfg(feature = "gpu")]
pub use skeleton::GpuPipelineCache;
pub use wasm_codegen::{emit_wasm_module, EmittedWasm, WasmEmitConfig, WasmKernelMode};
pub use wgsl_codegen::{emit_wgsl, emit_wgsl_device, WgslProfile, FP30_ARITH_WGSL};

#[cfg(feature = "gpu")]
pub use gpu_eval::{dispatch_grid, CompiledGpuEval, GPU_MAX_DISPATCH, GPU_WORKGROUP_SIZE};

#[cfg(feature = "linalg")]
pub use bridge::compile_linalg_transfer;

/// Compiles and evaluates a closed expression at `f64` precision.
///
/// This is the convenience entry point behind the Phase 5A acceptance check
/// `eval_f64(pi) == std::f64::consts::PI`. Non-evaluable extension nodes
/// (relations, sets, inert calculus nodes, ...) are reported as
/// [`JitError::UnsupportedOp`] rather than silently numbered.
pub fn eval_f64(arena: &Arena, expr: ExprId) -> Result<f64, JitError> {
    let program = ir::compile(arena, &[], &[expr], CompileOptions::default())?;
    let mut out = [0.0f64];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    interp::eval_scalar(&program, &[], &mut out, &mut scratch)?;
    Ok(out[0])
}

/// Hard cap on SSA instructions / physical slots (`u16` slots).
pub const MAX_SSA: usize = u16::MAX as usize;

/// Point-count crossover for Tier-2 GPU dispatch when the CPU path is
/// effectively single-threaded (Alkahest uses 4096). The GPU only wins there:
/// on a multi-core host 16-thread AVX2 beats the integrated GPU at 65k points
/// (0.90 ms vs 2.50 ms) and ties it at 1M, so auto-dispatch keeps the CPU.
pub const GPU_EVAL_MIN_PTS: usize = 4096;

/// Point-count crossover for automatic GPU dispatch on multi-core hosts.
/// Below this the parallel CPU path is equal or faster; callers that know the
/// GPU is the right engine can force it with [`EvalTier::Gpu`].
pub const GPU_EVAL_MIN_PTS_MT: usize = 1 << 21;

/// Explicit evaluation-tier selection for [`CompiledProgram::eval_batch_with_tier`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvalTier {
    /// GPU when a prepared hardware evaluator exists and the batch is large
    /// enough for the configured thread count; CPU otherwise.
    Auto,
    /// Always the SIMD/Rayon CPU path.
    Cpu,
    /// Always the prepared GPU evaluator (an error if none is available).
    Gpu,
}

/// Point-count crossover for the scalar Tier-0 path.
pub const SCALAR_MAX_PTS: usize = 16;

/// Instruction-count crossover for the scalar Tier-0 path.
pub const SCALAR_MAX_NODES: usize = 64;

/// Error type for compilation and evaluation.
#[derive(Clone, Debug, PartialEq)]
pub enum JitError {
    NoOutputs,
    DuplicateInput(ExprId),
    MissingInput(ExprId),
    MissingOutput(ExprId),
    NotLowered(ExprId),
    TooLarge {
        what: &'static str,
        count: usize,
    },
    UnsupportedOp {
        op: &'static str,
    },
    UnsupportedArity {
        op: &'static str,
        arity: usize,
    },
    UnsupportedCustomFunction,
    NonInvertibleConstant(ExprId),
    InexactConstant {
        value: f64,
    },
    InputMismatch {
        expected: usize,
        got: usize,
    },
    /// Scalar `params` slice length does not match [`FlatProgram::n_params`].
    ParamMismatch {
        expected: usize,
        got: usize,
    },
    OutputMismatch {
        expected: usize,
        got: usize,
    },
    ColumnLength {
        column: usize,
        expected: usize,
        got: usize,
    },
    ScratchTooSmall {
        needed: usize,
        got: usize,
    },
    NotCompiledForFp30,
    DivisionByZero,
    BadOpcode(u8),
    OutOfRange(&'static str),
    Internal(&'static str),
    Wgsl(String),
    Gpu(String),
    GpuUnavailable,
    /// Executable-memory allocation or protection failed (the caller falls
    /// back to the interpreter).
    ExecMem(String),
}

impl std::fmt::Display for JitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JitError::NoOutputs => write!(f, "no outputs requested"),
            JitError::DuplicateInput(id) => write!(f, "duplicate input expression {id:?}"),
            JitError::MissingInput(id) => {
                write!(f, "symbol {id:?} is used but not listed as an input")
            }
            JitError::MissingOutput(id) => write!(f, "output {id:?} was not lowered"),
            JitError::NotLowered(id) => write!(f, "expression {id:?} was not lowered"),
            JitError::TooLarge { what, count } => {
                write!(f, "too many {what}: {count} exceeds the 16-bit limit")
            }
            JitError::UnsupportedOp { op } => write!(f, "unsupported operation: {op}"),
            JitError::UnsupportedArity { op, arity } => {
                write!(f, "unsupported arity {arity} for {op}")
            }
            JitError::UnsupportedCustomFunction => {
                write!(f, "user-defined functions cannot be compiled")
            }
            JitError::NonInvertibleConstant(id) => {
                write!(f, "constant {id:?} is not invertible modulo the prime")
            }
            JitError::InexactConstant { value } => {
                write!(f, "constant {value} has no exact modular representation")
            }
            JitError::InputMismatch { expected, got } => {
                write!(f, "expected {expected} inputs, got {got}")
            }
            JitError::ParamMismatch { expected, got } => {
                write!(f, "expected {expected} params, got {got}")
            }
            JitError::OutputMismatch { expected, got } => {
                write!(f, "expected {expected} outputs, got {got}")
            }
            JitError::ColumnLength {
                column,
                expected,
                got,
            } => write!(f, "column {column} has length {got}, expected {expected}"),
            JitError::ScratchTooSmall { needed, got } => {
                write!(f, "scratch has {got} slots, program needs {needed}")
            }
            JitError::NotCompiledForFp30 => {
                write!(f, "program was not compiled with an Fp30 prime")
            }
            JitError::DivisionByZero => write!(f, "division by zero in the modular evaluator"),
            JitError::BadOpcode(op) => write!(f, "invalid opcode {op}"),
            JitError::OutOfRange(what) => write!(f, "{what} out of range"),
            JitError::Internal(msg) => write!(f, "internal JIT error: {msg}"),
            JitError::Wgsl(msg) => write!(f, "WGSL generation error: {msg}"),
            JitError::Gpu(msg) => write!(f, "GPU error: {msg}"),
            JitError::GpuUnavailable => write!(f, "no GPU device available"),
            JitError::ExecMem(msg) => write!(f, "executable memory error: {msg}"),
        }
    }
}

impl std::error::Error for JitError {}

impl FlatProgram {
    /// Validates every instruction against the slot/constant/input tables.
    pub fn validate(&self) -> Result<(), JitError> {
        if self.output_slots.len() != self.output_ssa.len() {
            return Err(JitError::Internal("output slot/SSA length mismatch"));
        }
        let slots = self.num_slots as usize;
        for &o in &self.output_slots {
            if o as usize >= slots {
                return Err(JitError::OutOfRange("output slot"));
            }
        }
        for &s in &self.output_ssa {
            if s as usize >= self.instrs.len() {
                return Err(JitError::OutOfRange("output SSA id"));
            }
        }
        for ins in &self.instrs {
            let op = ins.op_kind().ok_or(JitError::BadOpcode(ins.op))?;
            if ins.dst as usize >= slots {
                return Err(JitError::OutOfRange("destination slot"));
            }
            match op {
                Opcode::LoadInput => {
                    if ins.src0 as usize >= self.n_inputs {
                        return Err(JitError::OutOfRange("input index"));
                    }
                }
                Opcode::LoadParam => {
                    if ins.src0 as usize >= self.n_params {
                        return Err(JitError::OutOfRange("param index"));
                    }
                }
                Opcode::LoadConst => {
                    if ins.src0 as usize >= self.consts.len() {
                        return Err(JitError::OutOfRange("constant index"));
                    }
                }
                Opcode::LoadComplexConst => {
                    if ins.src0 as usize >= self.complex_consts.len() {
                        return Err(JitError::OutOfRange("complex constant index"));
                    }
                }
                Opcode::Powi => {
                    if ins.src0 as usize >= slots {
                        return Err(JitError::OutOfRange("source slot"));
                    }
                }
                Opcode::FmaAcc => {
                    if ins.src0 as usize >= slots || ins.src1 as usize >= slots {
                        return Err(JitError::OutOfRange("source slot"));
                    }
                }
                op if op.is_unary() => {
                    if ins.src0 as usize >= slots {
                        return Err(JitError::OutOfRange("source slot"));
                    }
                }
                _ => {
                    if ins.src0 as usize >= slots || ins.src1 as usize >= slots {
                        return Err(JitError::OutOfRange("source slot"));
                    }
                }
            }
        }
        Ok(())
    }

    /// Tier-0 single-point evaluation (allocation-free hot loop).
    pub fn eval_scalar(
        &self,
        inputs: &[f64],
        outputs: &mut [f64],
        scratch: &mut [f64],
    ) -> Result<(), JitError> {
        interp::eval_scalar(self, inputs, outputs, scratch)
    }

    /// Tier-0 single-point evaluation with per-sweep scalar parameters.
    ///
    /// `inputs` are the per-point `vars` (`n_vars` values) and `params` the
    /// scalar `params` (`n_params` values).
    pub fn eval_scalar_with_params(
        &self,
        inputs: &[f64],
        params: &[f64],
        outputs: &mut [f64],
        scratch: &mut [f64],
    ) -> Result<(), JitError> {
        interp::eval_scalar_with_params(self, inputs, params, outputs, scratch)
    }

    /// Complex evaluation (`s = jω` frequency response).
    pub fn eval_complex(
        &self,
        inputs: &[Complex64],
        outputs: &mut [Complex64],
        scratch: &mut [Complex64],
    ) -> Result<(), JitError> {
        interp::eval_complex(self, inputs, outputs, scratch)
    }

    /// Complex single-point evaluation with per-sweep scalar parameters.
    pub fn eval_complex_with_params(
        &self,
        inputs: &[Complex64],
        params: &[Complex64],
        outputs: &mut [Complex64],
        scratch: &mut [Complex64],
    ) -> Result<(), JitError> {
        interp::eval_complex_with_params(self, inputs, params, outputs, scratch)
    }

    /// Exact modular evaluation in the Montgomery domain.
    pub fn eval_fp30(
        &self,
        inputs: &[u32],
        outputs: &mut [u32],
        scratch: &mut [u32],
        fp: &zym_core::coeff::FourierPrime,
    ) -> Result<(), JitError> {
        interp::eval_fp30(self, inputs, outputs, scratch, fp)
    }

    /// Tier-1 SoA batch evaluation (AVX2/FMA + Rayon when profitable).
    pub fn eval_batch(
        &self,
        inputs: &[&[f64]],
        outputs: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        simd_eval::eval_batch(self, inputs, outputs)
    }

    /// Tier-1 complex SoA batch evaluation: `in_re[var][pt]` / `in_im[var][pt]`
    /// in, `out_re[out][pt]` / `out_im[out][pt]` out.
    ///
    /// Runs the AVX2+FMA 8-lane complex kernel (two unrolled `__m256d` pairs
    /// per part) with a portable `wide::f64x4` fallback, parallelized over
    /// [`PAR_CHUNK`] points when `n_pts >= 4096`.
    pub fn eval_complex_batch_soa(
        &self,
        in_re: &[&[f64]],
        in_im: &[&[f64]],
        out_re: &mut [&mut [f64]],
        out_im: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        simd_eval::eval_complex_batch_soa(self, in_re, in_im, out_re, out_im)
    }

    /// Zero-allocation real multi-output batch over `n` points.
    ///
    /// `vars[v][p]` are the per-point vector inputs, `params[j]` the per-sweep
    /// scalars (broadcast to every point of an L1 tile) and `outs[k][p]` the
    /// `K` outputs. All `K` outputs are produced by one fused pass, so shared
    /// subexpressions are evaluated once. Every slice must have the same
    /// length; `n == 0` is a no-op.
    pub fn eval_multi_real_into(
        &self,
        vars: &[&[f64]],
        params: &[f64],
        outs: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        simd_eval::eval_multi_real_into(self, vars, params, outs)
    }

    /// Zero-allocation complex SoA multi-output batch with complex params.
    pub fn eval_multi_complex_soa_into(
        &self,
        vars_re: &[&[f64]],
        vars_im: &[&[f64]],
        params_re: &[f64],
        params_im: &[f64],
        outs_re: &mut [&mut [f64]],
        outs_im: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        simd_eval::eval_multi_complex_soa_into(
            self, vars_re, vars_im, params_re, params_im, outs_re, outs_im,
        )
    }

    /// Complex SoA multi-output batch with *real* scalar params (complex part
    /// zero), the common case for physical R/L/C component sweeps.
    pub fn eval_multi_complex_soa_real_params_into(
        &self,
        vars_re: &[&[f64]],
        vars_im: &[&[f64]],
        params: &[f64],
        outs_re: &mut [&mut [f64]],
        outs_im: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        simd_eval::eval_multi_complex_soa_real_params_into(
            self, vars_re, vars_im, params, outs_re, outs_im,
        )
    }

    /// Zero-allocation AoS `complex128` multi-output batch.
    ///
    /// `vars[v][p]` / `outs[k][p]` are interleaved `[re, im]` pairs. Each
    /// 64-point L1 tile is deinterleaved into thread-local SoA scratch, handed
    /// to the same AVX2/`wide` complex SoA kernel and interleaved back, so
    /// results are bit-identical to [`Self::eval_multi_complex_soa_into`]
    /// without any full-array temporary.
    pub fn eval_multi_complex_aos_into(
        &self,
        vars: &[&[[f64; 2]]],
        params: &[f64],
        outs: &mut [&mut [[f64; 2]]],
    ) -> Result<(), JitError> {
        simd_eval::eval_multi_complex_aos_into(self, vars, params, outs)
    }

    /// Compiles (once) the native kernel for this programme.
    ///
    /// Returns `None` when `ZYM_NATIVE_JIT=off`, the host lacks AVX2/FMA, or
    /// the programme is not JIT-compatible (Fp30, too large, ...).
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    pub fn prepare_native(
        &self,
        complex: bool,
    ) -> Option<std::sync::Arc<crate::x86_codegen::NativeKernel>> {
        self.native.get_or_compile(self, complex)
    }

    /// Auto-tier variant of [`Self::prepare_native`]: skips programmes where
    /// the native tier is predicted to lose (real helper-call-bound DAGs) and
    /// keeps the interpreter. Explicit calls to [`Self::prepare_native`]
    /// bypass the gate for diagnostics.
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    pub fn prepare_native_auto(
        &self,
        complex: bool,
    ) -> Option<std::sync::Arc<crate::x86_codegen::NativeKernel>> {
        self.native.get_or_compile_auto(self, complex)
    }

    /// Returns the already-compiled native kernel without compiling.
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    #[inline]
    pub fn cached_native(
        &self,
        complex: bool,
    ) -> Option<std::sync::Arc<crate::x86_codegen::NativeKernel>> {
        self.native.cached(complex)
    }

    /// Enables/disables the native tier for this programme.
    ///
    /// Diagnostic/A-B only: results are unchanged (the interpreter mirrors
    /// the same semantics). Disabling after a kernel was compiled leaves the
    /// RX mapping cached for re-enabling.
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    pub fn set_native_enabled(&self, enabled: bool) {
        self.native.set_enabled(enabled);
    }

    /// Forces AVX2 or AVX-512 (or `None` for runtime auto-selection).
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    pub fn set_native_isa(&self, isa: Option<crate::NativeIsa>) {
        self.native.set_isa_override(isa);
    }
}

/// A compiled expression DAG with automatic tier selection.
#[derive(Clone, Debug)]
pub struct CompiledProgram {
    program: FlatProgram,
    options: CompileOptions,
    /// Skeleton-cache identity when this expression came from a cache hit or
    /// miss; `None` for a plain compile.
    skeleton_key: Option<u64>,
}

/// Deprecated name for the compiled numeric programme.
#[deprecated(note = "use CompiledProgram")]
pub type CompiledExpr = CompiledProgram;

impl CompiledProgram {
    pub fn compile(
        arena: &Arena,
        inputs: &[ExprId],
        outputs: &[ExprId],
        opts: CompileOptions,
    ) -> Result<Self, JitError> {
        let program = compile(arena, inputs, outputs, opts)?;
        Ok(Self {
            program,
            options: opts,
            skeleton_key: None,
        })
    }

    pub fn from_program(program: FlatProgram) -> Self {
        Self {
            program,
            options: CompileOptions::default(),
            skeleton_key: None,
        }
    }

    /// Builds a compiled expression from an already-lowered program while
    /// preserving the options it was compiled with (used by the skeleton
    /// cache).
    pub fn from_program_with_options(program: FlatProgram, options: CompileOptions) -> Self {
        Self {
            program,
            options,
            skeleton_key: None,
        }
    }

    /// Skeleton identity for GPU-pipeline reuse.
    pub fn skeleton_key(&self) -> Option<u64> {
        self.skeleton_key
    }

    pub(crate) fn with_skeleton_key(mut self, key: Option<u64>) -> Self {
        self.skeleton_key = key;
        self
    }

    pub fn program(&self) -> &FlatProgram {
        &self.program
    }

    pub fn options(&self) -> CompileOptions {
        self.options
    }

    /// The tier [`Self::eval_batch`] would select for `n_pts` points.
    pub fn tier_for(&self, n_pts: usize) -> u8 {
        if n_pts <= SCALAR_MAX_PTS && self.program.node_count <= SCALAR_MAX_NODES {
            0
        } else {
            1
        }
    }

    /// Active native ISA for this expression, if a kernel has been compiled.
    ///
    /// `complex` selects the complex-SoA tier. This is a diagnostic/A-B
    /// helper: it never changes evaluation behaviour.
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    pub fn native_isa(&self, complex: bool) -> Option<crate::NativeIsa> {
        self.program.cached_native(complex).map(|k| k.isa())
    }

    /// Enables/disables the native tier (diagnostic/A-B helper).
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    pub fn set_native_enabled(&self, enabled: bool) {
        self.program.set_native_enabled(enabled);
    }

    /// Forces AVX2/AVX-512 or restores auto-selection.
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    pub fn set_native_isa(&self, isa: Option<crate::NativeIsa>) {
        self.program.set_native_isa(isa);
    }

    /// Evaluates a single point with a caller-provided scratch buffer.
    pub fn eval_scalar(
        &self,
        inputs: &[f64],
        outputs: &mut [f64],
        scratch: &mut [f64],
    ) -> Result<(), JitError> {
        interp::eval_scalar(&self.program, inputs, outputs, scratch)
    }

    /// Convenience single-point evaluation (allocates scratch).
    pub fn eval_point(&self, inputs: &[f64], outputs: &mut [f64]) -> Result<(), JitError> {
        let mut scratch = vec![0.0f64; self.program.scratch_len()];
        self.eval_scalar(inputs, outputs, &mut scratch)
    }

    pub fn eval_complex(
        &self,
        inputs: &[Complex64],
        outputs: &mut [Complex64],
        scratch: &mut [Complex64],
    ) -> Result<(), JitError> {
        interp::eval_complex(&self.program, inputs, outputs, scratch)
    }

    pub fn eval_fp30(
        &self,
        inputs: &[u32],
        outputs: &mut [u32],
        scratch: &mut [u32],
        fp: &zym_core::coeff::FourierPrime,
    ) -> Result<(), JitError> {
        interp::eval_fp30(&self.program, inputs, outputs, scratch, fp)
    }

    /// SoA batch evaluation. Tier 0 for tiny batches, Tier 1 otherwise.
    pub fn eval_batch(
        &self,
        inputs: &[&[f64]],
        outputs: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        // Constant-only programmes have no input column to take the point
        // count from; fall back to the outputs (and reject ragged batches the
        // same way the SIMD tier does).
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
        if self.tier_for(n_pts) == 0 {
            let mut scratch = vec![0.0f64; self.program.scratch_len()];
            let mut point_in = vec![0.0f64; inputs.len()];
            let mut point_out = vec![0.0f64; outputs.len()];
            for p in 0..n_pts {
                for (i, col) in inputs.iter().enumerate() {
                    point_in[i] = col[p];
                }
                interp::eval_scalar(&self.program, &point_in, &mut point_out, &mut scratch)?;
                for (o, out) in outputs.iter_mut().enumerate() {
                    out[p] = point_out[o];
                }
            }
            return Ok(());
        }
        simd_eval::eval_batch(&self.program, inputs, outputs)
    }

    /// Tier-2 selection: uses the prepared GPU evaluator on hardware adapters
    /// when the batch is large enough to beat the CPU path at the current
    /// thread count, and the CPU path otherwise.
    #[cfg(feature = "gpu")]
    pub fn eval_batch_with_gpu(
        &self,
        ctx: &zym_gpu::GpuContext,
        prepared: Option<&CompiledGpuEval>,
        inputs: &[&[f64]],
        outputs: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        self.eval_batch_with_tier(ctx, prepared, EvalTier::Auto, inputs, outputs)
    }

    /// Tier-2 selection with an explicit [`EvalTier`].
    ///
    /// `EvalTier::Auto` decides from the live Rayon pool size: a multi-core
    /// host needs [`GPU_EVAL_MIN_PTS_MT`] points before the GPU is assumed to
    /// win, while a single-threaded CPU uses [`GPU_EVAL_MIN_PTS`]. Callers that
    /// have measured their workload can force either engine.
    #[cfg(feature = "gpu")]
    pub fn eval_batch_with_tier(
        &self,
        ctx: &zym_gpu::GpuContext,
        prepared: Option<&CompiledGpuEval>,
        tier: EvalTier,
        inputs: &[&[f64]],
        outputs: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        let n_pts = inputs
            .iter()
            .map(|c| c.len())
            .chain(outputs.iter().map(|c| c.len()))
            .max()
            .unwrap_or(0);
        match tier {
            EvalTier::Cpu => self.eval_batch(inputs, outputs),
            EvalTier::Gpu => match prepared {
                Some(gpu) if ctx.is_hardware() => gpu.eval_f64(ctx, inputs, outputs),
                _ => Err(JitError::GpuUnavailable),
            },
            EvalTier::Auto => {
                let min_pts = if zym_core::parallel::par_width() >= 4 {
                    GPU_EVAL_MIN_PTS_MT
                } else {
                    GPU_EVAL_MIN_PTS
                };
                match prepared {
                    Some(gpu) if ctx.is_hardware() && n_pts >= min_pts => {
                        gpu.eval_f64(ctx, inputs, outputs)
                    }
                    _ => self.eval_batch(inputs, outputs),
                }
            }
        }
    }

    /// Builds (and caches inside the returned handle) the Tier-2 pipeline.
    #[cfg(feature = "gpu")]
    pub fn prepare_gpu(
        &self,
        ctx: &zym_gpu::GpuContext,
        profile: WgslProfile,
    ) -> Result<CompiledGpuEval, JitError> {
        CompiledGpuEval::new(ctx, &self.program, profile)
    }
}
