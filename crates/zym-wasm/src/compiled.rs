//! [`ZymCompiledProgram`] and [`ZymSweepSession`]: zero-copy numerical evaluation.
//!
//! `compile()` lowers every output in one pass (shared CSE) into an immutable
//! [`FlatProgram`] that keeps no `Arena` reference. Evaluation then happens in
//! one of three layouts, matching Phase 6C.1's fused multi-output kernels:
//!
//! | layout | input planes | output planes |
//! |--------|--------------|---------------|
//! | real | `n_pts` f64 | `n_pts` f64 |
//! | complex AoS | `2 * n_pts` f64 (`[re, im, ...]`) | `2 * n_pts` f64 |
//! | complex SoA | `n_pts` re + `n_pts` im | `n_pts` re + `n_pts` im |
//!
//! ## View-detachment safety
//!
//! A `Float64Array` view over Wasm linear memory is detached whenever
//! `memory.grow()` runs. A [`ZymSweepSession`] therefore:
//!
//! 1. pre-allocates every input/output/parameter plane **once** in `Vec<f64>`
//!    buffers at creation time,
//! 2. exposes both raw byte offsets (`varPtr(i)`, `outPtr()`, ...) and
//!    on-demand view getters (`varView(i)`, `outView()`, ...) that rebuild a
//!    fresh `Float64Array` over the *current* `memory.buffer`,
//! 3. re-runs the fused `eval_multi_*_into` kernels in place with **zero heap
//!    allocations**, so a hot sweep never grows (and never detaches) memory.
//!
//! Never cache a returned view across another Wasm call; fetch it again.

use std::sync::Arc;

use smallvec::SmallVec;
use wasm_bindgen::prelude::*;
use zym_jit::{emit_wasm_module, FlatProgram, WasmEmitConfig, WasmKernelMode, WgslProfile};

use crate::error::{err, from_jit, invalid, Result};

/// Inline capacity for the per-call plane tables.
const INLINE_COLS: usize = 8;

/// Hard cap on a session's pinned linear memory (input + output + params).
const MAX_SESSION_BYTES: usize = 1 << 30;

/// Compiled micro-JIT kernel: the module's exported `run` function.
struct JsKernel {
    run: js_sys::Function,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(inline_js = r#"
const ZYM_MATH = {
    sin: Math.sin,
    cos: Math.cos,
    tan: Math.tan,
    exp: Math.exp,
    log: Math.log,
    sinh: Math.sinh,
    cosh: Math.cosh,
    tanh: Math.tanh,
    asin: Math.asin,
    atan: Math.atan,
    pow: Math.pow,
};

export function zymCompileKernel(bytes, memory, names) {
    try {
        const imports = { e: { m: memory }, m: {} };
        for (let i = 0; i < names.length; i++) {
            const name = names[i];
            const fn = ZYM_MATH[name];
            if (typeof fn !== "function") return null;
            imports.m[name] = fn;
        }
        const module = new WebAssembly.Module(bytes);
        const instance = new WebAssembly.Instance(module, imports);
        const run = instance.exports.run;
        return typeof run === "function" ? run : null;
    } catch (_e) {
        // Strict CSP, missing SIMD support, or a rejected module: fall back to
        // the Rust interpreter without surfacing an error.
        return null;
    }
}

export function zymRunKernel(run, n, vars, varsIm, params, outs, outsIm, plane, pc) {
    run(n, vars, varsIm, params, outs, outsIm, plane, pc);
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = zymCompileKernel)]
    fn zym_compile_kernel(bytes: &[u8], memory: &JsValue, names: &js_sys::Array) -> JsValue;
    #[wasm_bindgen(js_name = zymRunKernel)]
    fn zym_run_kernel(
        run: &js_sys::Function,
        n_pts: i32,
        vars: i32,
        vars_im: i32,
        params: i32,
        outs: i32,
        outs_im: i32,
        plane_bytes: i32,
        params_complex: i32,
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
fn zym_compile_kernel(_bytes: &[u8], _memory: &JsValue, _names: &js_sys::Array) -> JsValue {
    JsValue::NULL
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn zym_run_kernel(
    _run: &js_sys::Function,
    _n_pts: i32,
    _vars: i32,
    _vars_im: i32,
    _params: i32,
    _outs: i32,
    _outs_im: i32,
    _plane_bytes: i32,
    _params_complex: i32,
) {
}

/// Builds the micro-JIT module for a session. `None` means the interpreter.
#[cfg(target_arch = "wasm32")]
fn build_js_kernel(program: &FlatProgram, mode: WasmKernelMode, n_pts: usize) -> Option<JsKernel> {
    // Tiny sweeps do not amortise `WebAssembly.Module` compilation.
    if n_pts < 64 {
        return None;
    }
    // The kernel is compiled by the host JS engine at runtime, so its SIMD
    // support is independent of how this artifact was built. Try the `f64x2`
    // kernel first (including from the baseline artifact) and fall back to the
    // scalar kernel if `WebAssembly.Module` rejects it.
    for simd in [true, false] {
        let emitted = match emit_wasm_module(
            program,
            WasmEmitConfig {
                mode,
                simd128: simd,
            },
        ) {
            Ok(Some(emitted)) => emitted,
            _ => continue,
        };
        let names = js_sys::Array::new();
        for name in &emitted.math_imports {
            names.push(&JsValue::from_str(name));
        }
        let memory = wasm_bindgen::memory();
        let value = zym_compile_kernel(&emitted.bytes, &memory, &names);
        if value.is_function() {
            if let Ok(run) = value.dyn_into::<js_sys::Function>() {
                return Some(JsKernel { run });
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn build_js_kernel(
    _program: &FlatProgram,
    _mode: WasmKernelMode,
    _n_pts: usize,
) -> Option<JsKernel> {
    None
}

/// Memory layout of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Real,
    /// Interleaved `complex128` planes (`[re0, im0, re1, im1, ...]`).
    ComplexAos,
    /// Split real/imaginary planes.
    ComplexSoa,
}

impl Kind {
    /// f64 elements per variable/output plane.
    ///
    /// `2 * n_pts` must not wrap on 32-bit Wasm: a wrapped plane used to
    /// silently evaluate a single-point layout.
    #[inline]
    fn plane_len(self, n_pts: usize) -> Result<usize> {
        match self {
            Kind::Real | Kind::ComplexSoa => Ok(n_pts),
            Kind::ComplexAos => n_pts
                .checked_mul(2)
                .ok_or_else(|| invalid("nPts * 2 overflows the Wasm address space")),
        }
    }

    #[inline]
    fn is_soa(self) -> bool {
        matches!(self, Kind::ComplexSoa)
    }

    fn jit_mode(self) -> WasmKernelMode {
        match self {
            Self::Real => WasmKernelMode::Real,
            Self::ComplexAos => WasmKernelMode::ComplexAos,
            Self::ComplexSoa => WasmKernelMode::ComplexSoa,
        }
    }
}

/// Converts an element count to bytes and enforces the pinned-memory cap.
fn checked_bytes(elems: usize, what: &str) -> Result<usize> {
    let bytes = elems
        .checked_mul(8)
        .ok_or_else(|| invalid(format!("{what} byte size overflows usize")))?;
    if bytes > MAX_SESSION_BYTES {
        return Err(invalid(format!(
            "{what} would need {} MiB; the maximum is {} MiB",
            bytes / (1 << 20),
            MAX_SESSION_BYTES / (1 << 20)
        )));
    }
    Ok(bytes)
}

/// `a * b`, or a clean JS error instead of a wrapping product.
fn checked_mul(a: usize, b: usize, what: &str) -> Result<usize> {
    a.checked_mul(b)
        .ok_or_else(|| invalid(format!("{what} overflows usize")))
}

/// Reinterprets an interleaved `f64` column as `[f64; 2]` complex values.
///
/// # Safety
///
/// `[f64; 2]` has the same size and alignment (8 bytes) as `f64`, so the cast is
/// layout-compatible; the caller guarantees the length is even (every AoS plane
/// is `2 * n_pts` long, enforced at session creation).
#[inline]
unsafe fn as_c128(flat: &[f64]) -> &[[f64; 2]] {
    debug_assert_eq!(flat.len() % 2, 0);
    debug_assert_eq!(flat.as_ptr() as usize % std::mem::align_of::<[f64; 2]>(), 0);
    // SAFETY: see the function docs.
    unsafe { std::slice::from_raw_parts(flat.as_ptr().cast::<[f64; 2]>(), flat.len() / 2) }
}

/// Mutable counterpart of [`as_c128`].
///
/// # Safety
///
/// Same layout argument as [`as_c128`]; the caller holds the only mutable
/// borrow of `flat` for the returned lifetime.
#[inline]
unsafe fn as_c128_mut(flat: &mut [f64]) -> &mut [[f64; 2]] {
    debug_assert_eq!(flat.len() % 2, 0);
    // SAFETY: see the function docs.
    unsafe { std::slice::from_raw_parts_mut(flat.as_mut_ptr().cast::<[f64; 2]>(), flat.len() / 2) }
}

/// Builds a fresh `Float64Array` view over current Wasm linear memory.
///
/// The caller must not cache the result across other Wasm calls: a subsequent
/// `memory.grow()` detaches it.
fn view_f64(ptr: u32, len: usize) -> js_sys::Float64Array {
    let memory: js_sys::WebAssembly::Memory = wasm_bindgen::memory().unchecked_into();
    let buffer = memory.buffer();
    js_sys::Float64Array::new_with_byte_offset_and_length(&buffer, ptr, len as u32)
}

/// Byte offset of `elem` f64 values past `base`.
#[inline]
fn byte_ptr(base: *const f64, elems: usize) -> u32 {
    (base as usize + elems * 8) as u32
}

/// WebGPU binding indices of the emitted shader.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WgslBindings {
    pub inputs: u32,
    pub outputs: u32,
    pub meta: u32,
    /// `Some(3)` for parameterised programmes; the shader omits the binding
    /// entirely when the programme reads no scalar params.
    pub params: Option<u32>,
}

/// Plain-Rust description of the emitted WebGPU shader.
///
/// `wgslDescriptor()` serialises this into a JavaScript object; native tests
/// inspect it directly without touching the JS glue.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WgslDescriptor {
    pub shader: String,
    pub precision: String,
    pub workgroup_size: u32,
    pub num_vars: usize,
    pub num_params: usize,
    pub num_outputs: usize,
    pub has_params: bool,
    pub bindings: WgslBindings,
}

/// Parses the `@workgroup_size(N)` declaration out of an emitted shader.
fn workgroup_size_of(shader: &str) -> u32 {
    shader
        .split_once("@workgroup_size(")
        .and_then(|(_, rest)| rest.split_once(')'))
        .and_then(|(num, _)| num.trim().parse().ok())
        .unwrap_or(256)
}

/// A compiled multi-output numerical program.
///
/// Immutable after compilation: one instance can back any number of sweep
/// sessions with different parameter vectors.
#[wasm_bindgen]
pub struct ZymCompiledProgram {
    program: Arc<FlatProgram>,
}

impl ZymCompiledProgram {
    pub(crate) fn new(program: FlatProgram) -> Self {
        Self {
            program: Arc::new(program),
        }
    }

    /// Validates the caller's parameter vector against the programme.
    fn check_params(&self, params: &[f64]) -> Result<()> {
        let expected = self.program.n_params();
        if params.len() != expected {
            return Err(invalid(format!(
                "expected {expected} params value(s), got {}",
                params.len()
            )));
        }
        Ok(())
    }

    /// Builds the plain-Rust descriptor (native-testable core of
    /// `wgslDescriptor`).
    #[doc(hidden)]
    pub fn wgsl_descriptor_fields(&self, precision: &str) -> Result<WgslDescriptor> {
        let profile = match precision {
            "f32" => WgslProfile::F32,
            "f64" => WgslProfile::F64,
            other => {
                return Err(invalid(format!(
                    "precision must be \"f32\" or \"f64\", got {other:?}"
                )))
            }
        };
        let shader = zym_jit::emit_wgsl(&self.program, profile).map_err(from_jit)?;
        let has_params = self.program.has_params();
        Ok(WgslDescriptor {
            workgroup_size: workgroup_size_of(&shader),
            shader,
            precision: precision.to_string(),
            num_vars: self.program.n_vars(),
            num_params: self.program.n_params(),
            num_outputs: self.program.n_outputs(),
            has_params,
            bindings: WgslBindings {
                inputs: 0,
                outputs: 1,
                meta: 2,
                params: if has_params { Some(3) } else { None },
            },
        })
    }
}

#[wasm_bindgen]
impl ZymCompiledProgram {
    /// Number of fused outputs (`K`).
    #[wasm_bindgen(getter, js_name = numOutputs)]
    pub fn num_outputs(&self) -> usize {
        self.program.n_outputs()
    }

    /// Number of per-point vector inputs.
    #[wasm_bindgen(getter, js_name = numVars)]
    pub fn num_vars(&self) -> usize {
        self.program.n_vars()
    }

    /// Number of per-sweep scalar parameters.
    #[wasm_bindgen(getter, js_name = numParams)]
    pub fn num_params(&self) -> usize {
        self.program.n_params()
    }

    /// Whether the programme reads per-sweep parameters.
    #[wasm_bindgen(getter, js_name = hasParams)]
    pub fn has_params(&self) -> bool {
        self.program.has_params()
    }

    /// One-call multi-corner × multi-frequency complex SoA sweep.
    ///
    /// `s_re` / `s_im` are the shared frequency columns (the programme must
    /// read exactly one vector input); `param_grid` is corner-major
    /// `n_corners * numParams`; every output is `n_corners * n_freq`.
    /// Returns `[re_out0, im_out0, re_out1, ...]`.
    #[wasm_bindgen(js_name = sweepParamGrid)]
    pub fn sweep_param_grid(
        &self,
        s_re: &js_sys::Float64Array,
        s_im: &js_sys::Float64Array,
        param_grid: &js_sys::Float64Array,
        n_corners: usize,
    ) -> Result<js_sys::Array> {
        if self.program.n_vars() != 1 {
            return Err(invalid(
                "sweepParamGrid() currently supports programmes with one vector input",
            ));
        }
        let n_freq = s_re.length() as usize;
        if s_im.length() as usize != n_freq {
            return Err(invalid("s_re and s_im must have the same length"));
        }
        let n_outs = self.program.n_outputs();
        let mut all_re = vec![vec![0.0f64; n_corners * n_freq]; n_outs];
        let mut all_im = vec![vec![0.0f64; n_corners * n_freq]; n_outs];
        {
            let mut re_slices: Vec<&mut [f64]> =
                all_re.iter_mut().map(|v| v.as_mut_slice()).collect();
            let mut im_slices: Vec<&mut [f64]> =
                all_im.iter_mut().map(|v| v.as_mut_slice()).collect();
            zym_circuit::sweep_param_grid_complex_soa(
                self.program.as_ref(),
                &[&s_re.to_vec()],
                &[&s_im.to_vec()],
                &param_grid.to_vec(),
                n_corners,
                &mut re_slices,
                &mut im_slices,
            )
            .map_err(from_jit)?;
        }
        let out = js_sys::Array::new();
        for (re, im) in all_re.iter().zip(all_im.iter()) {
            out.push(&js_sys::Float64Array::from(re.as_slice()));
            out.push(&js_sys::Float64Array::from(im.as_slice()));
        }
        Ok(out)
    }

    /// Number of flattened three-address instructions.
    #[wasm_bindgen(getter, js_name = numInstructions)]
    pub fn num_instructions(&self) -> usize {
        self.program.ssa_count()
    }

    /// Diagnostics string.
    #[wasm_bindgen(js_name = toString)]
    pub fn fmt_to_string(&self) -> String {
        format!(
            "<ZymCompiledProgram: {} output(s), {} var(s), {} param(s), {} instruction(s)>",
            self.program.n_outputs(),
            self.program.n_vars(),
            self.program.n_params(),
            self.program.ssa_count()
        )
    }

    /// One-shot `float64` evaluation.
    ///
    /// `varsFlat` is column-major (`vars[v * nPts + p]`); the result is
    /// `outputs[k * nPts + p]`. This copies both sides in and out of Wasm --
    /// use a session for repeated sweeps.
    #[wasm_bindgen(js_name = evalReal)]
    pub fn eval_real_oneshot(
        &self,
        vars_flat: &[f64],
        n_pts: usize,
        params: Option<Vec<f64>>,
    ) -> Result<Vec<f64>> {
        self.eval_real(vars_flat, n_pts, params)
    }

    /// One-shot `complex128` evaluation over interleaved planes
    /// (`[re0, im0, re1, im1, ...]`), returning `K` interleaved output planes.
    #[wasm_bindgen(js_name = evalComplex)]
    pub fn eval_complex_oneshot(
        &self,
        vars_interleaved: &[f64],
        n_pts: usize,
        params: Option<Vec<f64>>,
    ) -> Result<Vec<f64>> {
        self.eval_complex(vars_interleaved, n_pts, params)
    }

    /// Pins a real input/output layout for repeated parameter sweeps.
    #[wasm_bindgen(js_name = createRealSession)]
    pub fn create_real_session(&self, n_pts: usize) -> Result<ZymSweepSession> {
        self.make_session(Kind::Real, n_pts)
    }

    /// Pins an interleaved `complex128` layout for repeated parameter sweeps.
    #[wasm_bindgen(js_name = createComplexSession)]
    pub fn create_complex_session(&self, n_pts: usize) -> Result<ZymSweepSession> {
        self.make_session(Kind::ComplexAos, n_pts)
    }

    /// Pins a split real/imaginary layout for repeated parameter sweeps.
    #[wasm_bindgen(js_name = createComplexSoaSession)]
    pub fn create_complex_soa_session(&self, n_pts: usize) -> Result<ZymSweepSession> {
        self.make_session(Kind::ComplexSoa, n_pts)
    }

    /// Emits the standalone micro-JIT module for `mode`.
    ///
    /// `mode` is `"real"`, `"complex_soa"` or `"complex_aos"`; `simd` defaults
    /// to the build's `simd128` target feature. Throws when the programme uses
    /// an opcode the requested mode cannot compile (the session falls back to
    /// the interpreter in that case).
    #[wasm_bindgen(js_name = emitWasm)]
    pub fn emit_wasm(&self, mode: &str, simd: Option<bool>) -> Result<Vec<u8>> {
        let mode = match mode {
            "real" => WasmKernelMode::Real,
            "complex_soa" => WasmKernelMode::ComplexSoa,
            "complex_aos" => WasmKernelMode::ComplexAos,
            other => {
                return Err(invalid(format!(
                    "mode must be \"real\", \"complex_soa\" or \"complex_aos\", got {other:?}"
                )))
            }
        };
        let simd128 = simd.unwrap_or(cfg!(target_feature = "simd128"));
        match emit_wasm_module(&self.program, WasmEmitConfig { mode, simd128 }).map_err(from_jit)? {
            Some(emitted) => Ok(emitted.bytes),
            None => Err(invalid(
                "program uses opcodes that are not supported by the wasm micro-JIT",
            )),
        }
    }

    /// WGSL source for the WebGPU path (`precision` is `"f32"` or `"f64"`).
    #[wasm_bindgen(js_name = emitWgsl)]
    pub fn emit_wgsl(&self, precision: Option<String>) -> Result<String> {
        let precision = precision.as_deref().unwrap_or("f32");
        Ok(self.wgsl_descriptor_fields(precision)?.shader)
    }

    /// Structured WebGPU descriptor:
    ///
    /// ```text
    /// { shader, precision, workgroupSize, numVars, numParams, numOutputs,
    ///   hasParams, bindings: { inputs: 0, outputs: 1, meta: 2, params: 3|null } }
    /// ```
    #[wasm_bindgen(js_name = wgslDescriptor)]
    pub fn wgsl_descriptor(&self, precision: Option<String>) -> Result<JsValue> {
        let fields = self.wgsl_descriptor_fields(precision.as_deref().unwrap_or("f32"))?;
        let obj = js_sys::Object::new();
        let set = |key: &str, value: &JsValue| -> Result<()> {
            js_sys::Reflect::set(&obj, &JsValue::from_str(key), value)
                .map(|_| ())
                .map_err(|_| err("engine error: cannot build the WGSL descriptor"))
        };
        set("shader", &JsValue::from_str(&fields.shader))?;
        set("precision", &JsValue::from_str(&fields.precision))?;
        set(
            "workgroupSize",
            &JsValue::from_f64(fields.workgroup_size as f64),
        )?;
        set("numVars", &JsValue::from_f64(fields.num_vars as f64))?;
        set("numParams", &JsValue::from_f64(fields.num_params as f64))?;
        set("numOutputs", &JsValue::from_f64(fields.num_outputs as f64))?;
        set("hasParams", &JsValue::from_bool(fields.has_params))?;
        let bindings = js_sys::Object::new();
        let set_b = |key: &str, value: JsValue| -> Result<()> {
            js_sys::Reflect::set(&bindings, &JsValue::from_str(key), &value)
                .map(|_| ())
                .map_err(|_| err("engine error: cannot build the WGSL descriptor"))
        };
        set_b("inputs", JsValue::from_f64(fields.bindings.inputs as f64))?;
        set_b("outputs", JsValue::from_f64(fields.bindings.outputs as f64))?;
        set_b("meta", JsValue::from_f64(fields.bindings.meta as f64))?;
        set_b(
            "params",
            match fields.bindings.params {
                Some(p) => JsValue::from_f64(p as f64),
                None => JsValue::NULL,
            },
        )?;
        set("bindings", &bindings)?;
        Ok(obj.into())
    }
}

impl ZymCompiledProgram {
    /// Shared body of `evalReal` (also used by native tests).
    #[doc(hidden)]
    pub fn eval_real(
        &self,
        vars_flat: &[f64],
        n_pts: usize,
        params: Option<Vec<f64>>,
    ) -> Result<Vec<f64>> {
        let params = params.unwrap_or_default();
        self.check_params(&params)?;
        let n_vars = self.program.n_vars();
        let n_out = self.program.n_outputs();
        let expected = n_vars
            .checked_mul(n_pts)
            .ok_or_else(|| invalid("vars length overflows"))?;
        if vars_flat.len() != expected {
            return Err(invalid(format!(
                "expected {expected} real input value(s) ({n_vars} var(s) x {n_pts} point(s)), got {}",
                vars_flat.len()
            )));
        }
        if n_pts == 0 {
            return Ok(Vec::new());
        }
        let out_elems = checked_mul(n_out, n_pts, "real output length")?;
        checked_bytes(out_elems, "real output")?;
        let mut outs = vec![0.0f64; out_elems];
        let vars: SmallVec<[&[f64]; INLINE_COLS]> = vars_flat.chunks_exact(n_pts).collect();
        let mut outs_cols: SmallVec<[&mut [f64]; INLINE_COLS]> =
            outs.chunks_exact_mut(n_pts).collect();
        self.program
            .eval_multi_real_into(&vars, &params, &mut outs_cols)
            .map_err(from_jit)?;
        drop(outs_cols);
        Ok(outs)
    }

    /// Shared body of `evalComplex` (also used by native tests).
    #[doc(hidden)]
    pub fn eval_complex(
        &self,
        vars_interleaved: &[f64],
        n_pts: usize,
        params: Option<Vec<f64>>,
    ) -> Result<Vec<f64>> {
        let params = params.unwrap_or_default();
        self.check_params(&params)?;
        let n_vars = self.program.n_vars();
        let n_out = self.program.n_outputs();
        let plane = n_pts
            .checked_mul(2)
            .ok_or_else(|| invalid("nPts * 2 overflows the Wasm address space"))?;
        let expected = n_vars
            .checked_mul(plane)
            .ok_or_else(|| invalid("vars length overflows"))?;
        if vars_interleaved.len() != expected {
            return Err(invalid(format!(
                "expected {expected} interleaved complex input value(s) \
                 ({n_vars} var(s) x {n_pts} point(s) x 2), got {}",
                vars_interleaved.len()
            )));
        }
        if n_pts == 0 {
            return Ok(Vec::new());
        }
        let out_elems = checked_mul(n_out, plane, "complex output length")?;
        checked_bytes(out_elems, "complex output")?;
        let mut outs = vec![0.0f64; out_elems];
        let vars: SmallVec<[&[[f64; 2]]; INLINE_COLS]> = vars_interleaved
            .chunks_exact(plane)
            // SAFETY: each chunk is exactly `2 * n_pts` f64 values.
            .map(|chunk| unsafe { as_c128(chunk) })
            .collect();
        let mut outs_cols: SmallVec<[&mut [[f64; 2]]; INLINE_COLS]> = outs
            .chunks_exact_mut(plane)
            // SAFETY: same layout argument as above, unique borrow.
            .map(|chunk| unsafe { as_c128_mut(chunk) })
            .collect();
        self.program
            .eval_multi_complex_aos_into(&vars, &params, &mut outs_cols)
            .map_err(from_jit)?;
        drop(outs_cols);
        Ok(outs)
    }

    /// Allocates the pinned session buffers.
    fn make_session(&self, kind: Kind, n_pts: usize) -> Result<ZymSweepSession> {
        if n_pts == 0 {
            return Err(invalid("nPts must be at least 1"));
        }
        let n_vars = self.program.n_vars();
        let n_out = self.program.n_outputs();
        let plane = kind.plane_len(n_pts)?;
        // Cap the nominal plane even for a zero-variable programme: otherwise
        // `createRealSession(2**29)` would "pin" nothing yet claim 4 GiB worth
        // of points.
        checked_bytes(plane, "session plane")?;
        let planes = n_vars
            .checked_add(n_out)
            .ok_or_else(|| invalid("session plane count overflows"))?;
        let total_elems = checked_mul(plane, planes, "session size")?
            .checked_add(checked_mul(self.program.n_params(), 2, "session params")?)
            .ok_or_else(|| invalid("session size overflows"))?;
        checked_bytes(total_elems, "session")?;
        let vars_elems = checked_mul(plane, n_vars, "session input length")?;
        let outs_elems = checked_mul(plane, n_out, "session output length")?;
        let zeros = |n: usize| vec![0.0f64; n];
        let mut session = ZymSweepSession {
            program: Arc::clone(&self.program),
            kind,
            n_pts,
            plane,
            vars: zeros(vars_elems),
            vars_im: if kind.is_soa() {
                zeros(vars_elems)
            } else {
                Vec::new()
            },
            outs: zeros(outs_elems),
            outs_im: if kind.is_soa() {
                zeros(outs_elems)
            } else {
                Vec::new()
            },
            params: zeros(self.program.n_params()),
            params_im: if kind.is_soa() {
                zeros(self.program.n_params())
            } else {
                Vec::new()
            },
            jit_params: if kind.is_soa() {
                zeros(self.program.n_params() * 2)
            } else {
                Vec::new()
            },
            jit: None,
            jit_enabled: true,
            closed: false,
        };
        session.init_jit();
        Ok(session)
    }
}

/// A pinned [`ZymCompiledProgram`] + linear-memory layout for repeated parameter
/// sweeps (the 60-120 FPS hot path).
#[wasm_bindgen]
pub struct ZymSweepSession {
    program: Arc<FlatProgram>,
    kind: Kind,
    n_pts: usize,
    /// f64 elements per plane (`n_pts`, or `2 * n_pts` for AoS).
    plane: usize,
    /// `n_vars * plane` interleaved/real input values.
    vars: Vec<f64>,
    /// SoA only: `n_vars * n_pts` imaginary input values.
    vars_im: Vec<f64>,
    /// `n_out * plane` output values.
    outs: Vec<f64>,
    /// SoA only: `n_out * n_pts` imaginary output values.
    outs_im: Vec<f64>,
    /// Pinned per-sweep real parameters.
    params: Vec<f64>,
    /// SoA only: pinned imaginary parameters.
    params_im: Vec<f64>,
    /// Interleaved `[re, im, ...]` copy of the parameters for the JIT ABI
    /// (`runComplexParams` passes one pointer and a `params_complex` flag).
    jit_params: Vec<f64>,
    /// Compiled micro-JIT kernel (wasm32 only; `None` falls back).
    jit: Option<JsKernel>,
    /// Test/diagnostic switch; disabling keeps the module but skips it.
    jit_enabled: bool,
    closed: bool,
}

impl ZymSweepSession {
    fn ensure_open(&self) -> Result<()> {
        if self.closed {
            Err(invalid("ZymSweepSession is closed"))
        } else {
            Ok(())
        }
    }

    /// Compiles the micro-JIT kernel if it is not already cached.
    fn init_jit(&mut self) {
        if self.jit.is_none() && self.jit_enabled {
            self.jit = build_js_kernel(&self.program, self.kind.jit_mode(), self.n_pts);
        }
    }

    fn jit_ready(&self) -> bool {
        self.jit_enabled && self.jit.is_some()
    }

    /// Runs the cached micro-JIT kernel with freshly-read byte pointers.
    fn run_jit(&self, params_complex: bool) {
        let Some(kernel) = &self.jit else {
            return;
        };
        let plane_bytes = (self.plane * 8) as i32;
        let vars_im = if self.kind.is_soa() {
            self.vars_im.as_ptr() as usize
        } else {
            0
        };
        let outs_im = if self.kind.is_soa() {
            self.outs_im.as_ptr() as usize
        } else {
            0
        };
        let params_ptr = if params_complex {
            self.jit_params.as_ptr()
        } else {
            self.params.as_ptr()
        };
        zym_run_kernel(
            &kernel.run,
            self.n_pts as i32,
            self.vars.as_ptr() as usize as i32,
            vars_im as i32,
            params_ptr as usize as i32,
            self.outs.as_ptr() as usize as i32,
            outs_im as i32,
            plane_bytes,
            i32::from(params_complex),
        );
    }

    fn check_len(&self, got: usize, expected: usize, what: &str) -> Result<()> {
        if got == expected {
            Ok(())
        } else {
            Err(invalid(format!(
                "expected {expected} {what} value(s), got {got}"
            )))
        }
    }

    /// Runs the real-parameter kernels in place (zero heap allocations).
    fn run_real_params(&mut self) -> Result<()> {
        self.ensure_open()?;
        if self.jit_ready() {
            self.run_jit(false);
            return Ok(());
        }
        let program = &self.program;
        let plane = self.plane;
        let n_pts = self.n_pts;
        match self.kind {
            Kind::Real => {
                let vars: SmallVec<[&[f64]; INLINE_COLS]> = self.vars.chunks_exact(plane).collect();
                let mut outs: SmallVec<[&mut [f64]; INLINE_COLS]> =
                    self.outs.chunks_exact_mut(plane).collect();
                program
                    .eval_multi_real_into(&vars, &self.params, &mut outs)
                    .map_err(from_jit)
            }
            Kind::ComplexAos => {
                let vars: SmallVec<[&[[f64; 2]]; INLINE_COLS]> = self
                    .vars
                    .chunks_exact(plane)
                    // SAFETY: `plane == 2 * n_pts` (even) for the AoS layout.
                    .map(|c| unsafe { as_c128(c) })
                    .collect();
                let mut outs: SmallVec<[&mut [[f64; 2]]; INLINE_COLS]> = self
                    .outs
                    .chunks_exact_mut(plane)
                    // SAFETY: same layout argument, unique borrow.
                    .map(|c| unsafe { as_c128_mut(c) })
                    .collect();
                program
                    .eval_multi_complex_aos_into(&vars, &self.params, &mut outs)
                    .map_err(from_jit)
            }
            Kind::ComplexSoa => {
                let vars_re: SmallVec<[&[f64]; INLINE_COLS]> =
                    self.vars.chunks_exact(n_pts).collect();
                let vars_im: SmallVec<[&[f64]; INLINE_COLS]> =
                    self.vars_im.chunks_exact(n_pts).collect();
                let mut outs_re: SmallVec<[&mut [f64]; INLINE_COLS]> =
                    self.outs.chunks_exact_mut(n_pts).collect();
                let mut outs_im: SmallVec<[&mut [f64]; INLINE_COLS]> =
                    self.outs_im.chunks_exact_mut(n_pts).collect();
                program
                    .eval_multi_complex_soa_real_params_into(
                        &vars_re,
                        &vars_im,
                        &self.params,
                        &mut outs_re,
                        &mut outs_im,
                    )
                    .map_err(from_jit)
            }
        }
    }

    /// Runs the complex-parameter SoA kernel in place.
    fn run_complex_params_inner(&mut self) -> Result<()> {
        self.ensure_open()?;
        if self.kind != Kind::ComplexSoa {
            return Err(invalid(
                "runComplexParams() is only valid for a createComplexSoaSession() session",
            ));
        }
        if self.jit_ready() {
            for i in 0..self.params.len() {
                self.jit_params[2 * i] = self.params[i];
                self.jit_params[2 * i + 1] = self.params_im[i];
            }
            self.run_jit(true);
            return Ok(());
        }
        let n_pts = self.n_pts;
        let vars_re: SmallVec<[&[f64]; INLINE_COLS]> = self.vars.chunks_exact(n_pts).collect();
        let vars_im: SmallVec<[&[f64]; INLINE_COLS]> = self.vars_im.chunks_exact(n_pts).collect();
        let mut outs_re: SmallVec<[&mut [f64]; INLINE_COLS]> =
            self.outs.chunks_exact_mut(n_pts).collect();
        let mut outs_im: SmallVec<[&mut [f64]; INLINE_COLS]> =
            self.outs_im.chunks_exact_mut(n_pts).collect();
        self.program
            .eval_multi_complex_soa_into(
                &vars_re,
                &vars_im,
                &self.params,
                &self.params_im,
                &mut outs_re,
                &mut outs_im,
            )
            .map_err(from_jit)
    }

    fn require_plane(&self, i: usize, n: usize) -> Result<usize> {
        if i >= n {
            return Err(invalid(format!(
                "plane index {i} out of range (only {n} plane(s))"
            )));
        }
        Ok(i * self.plane)
    }
}

impl ZymSweepSession {
    /// Number of pinned points (native helper).
    #[doc(hidden)]
    pub fn point_count(&self) -> usize {
        self.n_pts
    }

    /// f64 elements per plane (native helper).
    #[doc(hidden)]
    pub fn plane_len(&self) -> usize {
        self.plane
    }

    /// Copies values into input plane `i` (native helper mirroring a JS write
    /// through `varView(i)`).
    #[doc(hidden)]
    pub fn write_var(&mut self, i: usize, values: &[f64]) -> Result<()> {
        self.ensure_open()?;
        let n_vars = self.program.n_vars();
        let off = self.require_plane(i, n_vars)?;
        self.check_len(values.len(), self.plane, "input")?;
        self.vars[off..off + self.plane].copy_from_slice(values);
        Ok(())
    }

    /// Copies values into SoA imaginary input plane `i`.
    #[doc(hidden)]
    pub fn write_var_im(&mut self, i: usize, values: &[f64]) -> Result<()> {
        self.ensure_open()?;
        if !self.kind.is_soa() {
            return Err(invalid("write_var_im() needs a complex SoA session"));
        }
        let n_vars = self.program.n_vars();
        let off = self.require_plane(i, n_vars)?;
        self.check_len(values.len(), self.n_pts, "imaginary input")?;
        self.vars_im[off..off + self.n_pts].copy_from_slice(values);
        Ok(())
    }

    /// Reads output plane `k` (native helper mirroring a JS read through
    /// `outView()`).
    #[doc(hidden)]
    pub fn read_out(&self, k: usize) -> Result<&[f64]> {
        let n_out = self.program.n_outputs();
        let off = self.require_plane(k, n_out)?;
        Ok(&self.outs[off..off + self.plane])
    }

    /// Reads SoA imaginary output plane `k`.
    #[doc(hidden)]
    pub fn read_out_im(&self, k: usize) -> Result<&[f64]> {
        if !self.kind.is_soa() {
            return Err(invalid("read_out_im() needs a complex SoA session"));
        }
        let n_out = self.program.n_outputs();
        let off = self.require_plane(k, n_out)?;
        Ok(&self.outs_im[off..off + self.n_pts])
    }

    /// Whether `close()` has run.
    #[doc(hidden)]
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

#[wasm_bindgen]
impl ZymSweepSession {
    /// Number of pinned points.
    #[wasm_bindgen(getter, js_name = numPoints)]
    pub fn num_points(&self) -> usize {
        self.n_pts
    }

    /// Number of fused outputs.
    #[wasm_bindgen(getter, js_name = numOutputs)]
    pub fn num_outputs(&self) -> usize {
        self.program.n_outputs()
    }

    /// Number of per-point inputs.
    #[wasm_bindgen(getter, js_name = numVars)]
    pub fn num_vars(&self) -> usize {
        self.program.n_vars()
    }

    /// Number of per-sweep parameters.
    #[wasm_bindgen(getter, js_name = numParams)]
    pub fn num_params(&self) -> usize {
        self.program.n_params()
    }

    /// Whether `close()` has run.
    #[wasm_bindgen(getter)]
    pub fn closed(&self) -> bool {
        self.closed
    }

    /// Whether the current session actually evaluates through the micro-JIT.
    #[wasm_bindgen(getter, js_name = jitActive)]
    pub fn jit_active(&self) -> bool {
        self.jit_ready()
    }

    /// Enables or disables the micro-JIT without recreating the session.
    #[wasm_bindgen(js_name = setJitEnabled)]
    pub fn set_jit_enabled(&mut self, enabled: bool) {
        self.jit_enabled = enabled;
        if enabled {
            self.init_jit();
        }
    }

    /// Byte offset of input plane `i` inside Wasm linear memory.
    #[wasm_bindgen(js_name = varPtr)]
    pub fn var_ptr(&self, i: usize) -> Result<u32> {
        let off = self.require_plane(i, self.program.n_vars())?;
        Ok(byte_ptr(self.vars.as_ptr(), off))
    }

    /// f64 elements in each plane (so `varView(i)` has this `length`).
    #[wasm_bindgen(js_name = varLen)]
    pub fn var_len(&self) -> u32 {
        self.plane as u32
    }

    /// Byte offset of the contiguous output block (`numOutputs * varLen()` f64
    /// elements).
    #[wasm_bindgen(js_name = outPtr)]
    pub fn out_ptr(&self) -> u32 {
        byte_ptr(self.outs.as_ptr(), 0)
    }

    /// Total f64 elements in `outView()` (`numOutputs * varLen()`).
    #[wasm_bindgen(js_name = outLen)]
    pub fn out_len(&self) -> u32 {
        self.outs.len() as u32
    }

    /// Byte offset of SoA real input plane `i` (alias of `varPtr`).
    #[wasm_bindgen(js_name = varRePtr)]
    pub fn var_re_ptr(&self, i: usize) -> Result<u32> {
        self.var_ptr(i)
    }

    /// Byte offset of SoA imaginary input plane `i`.
    #[wasm_bindgen(js_name = varImPtr)]
    pub fn var_im_ptr(&self, i: usize) -> Result<u32> {
        if !self.kind.is_soa() {
            return Err(invalid("varImPtr() needs a complex SoA session"));
        }
        let off = self.require_plane(i, self.program.n_vars())?;
        Ok(byte_ptr(self.vars_im.as_ptr(), off))
    }

    /// Byte offset of the SoA real output block.
    #[wasm_bindgen(js_name = outRePtr)]
    pub fn out_re_ptr(&self) -> u32 {
        byte_ptr(self.outs.as_ptr(), 0)
    }

    /// Byte offset of the SoA imaginary output block.
    #[wasm_bindgen(js_name = outImPtr)]
    pub fn out_im_ptr(&self) -> Result<u32> {
        if !self.kind.is_soa() {
            return Err(invalid("outImPtr() needs a complex SoA session"));
        }
        Ok(byte_ptr(self.outs_im.as_ptr(), 0))
    }

    /// A **fresh** `Float64Array` view over input plane `i`.
    ///
    /// Re-fetch after any other Wasm call: a `memory.grow()` detaches the
    /// previous view.
    #[wasm_bindgen(js_name = varView)]
    pub fn var_view(&self, i: usize) -> Result<js_sys::Float64Array> {
        Ok(view_f64(self.var_ptr(i)?, self.plane))
    }

    /// A **fresh** `Float64Array` view over the whole output block
    /// (`numOutputs * varLen()` elements, output-major).
    #[wasm_bindgen(js_name = outView)]
    pub fn out_view(&self) -> js_sys::Float64Array {
        view_f64(self.out_ptr(), self.outs.len())
    }

    /// A fresh view over SoA real input plane `i`.
    #[wasm_bindgen(js_name = varReView)]
    pub fn var_re_view(&self, i: usize) -> Result<js_sys::Float64Array> {
        Ok(view_f64(self.var_re_ptr(i)?, self.n_pts))
    }

    /// A fresh view over SoA imaginary input plane `i`.
    #[wasm_bindgen(js_name = varImView)]
    pub fn var_im_view(&self, i: usize) -> Result<js_sys::Float64Array> {
        Ok(view_f64(self.var_im_ptr(i)?, self.n_pts))
    }

    /// A fresh view over the SoA real output block.
    #[wasm_bindgen(js_name = outReView)]
    pub fn out_re_view(&self) -> js_sys::Float64Array {
        view_f64(self.out_re_ptr(), self.outs.len())
    }

    /// A fresh view over the SoA imaginary output block.
    #[wasm_bindgen(js_name = outImView)]
    pub fn out_im_view(&self) -> Result<js_sys::Float64Array> {
        Ok(view_f64(self.out_im_ptr()?, self.outs_im.len()))
    }

    /// A pinned view over the per-sweep real parameters.
    ///
    /// Write values here and call `run()` to avoid even the small
    /// argument-marshalling copy of `runParams()`.
    #[wasm_bindgen(js_name = paramsView)]
    pub fn params_view(&self) -> js_sys::Float64Array {
        view_f64(byte_ptr(self.params.as_ptr(), 0), self.params.len())
    }

    /// A pinned view over the per-sweep imaginary parameters (SoA only).
    #[wasm_bindgen(js_name = paramsImView)]
    pub fn params_im_view(&self) -> Result<js_sys::Float64Array> {
        if !self.kind.is_soa() {
            return Err(invalid("paramsImView() needs a complex SoA session"));
        }
        Ok(view_f64(
            byte_ptr(self.params_im.as_ptr(), 0),
            self.params_im.len(),
        ))
    }

    /// Re-evaluates the pinned buffers with a new real parameter vector.
    #[wasm_bindgen(js_name = runParams)]
    pub fn run_params(&mut self, params: &[f64]) -> Result<()> {
        // The pinned parameter plane is dropped by `close()`, so reject a
        // closed session *before* any copy into it.
        self.ensure_open()?;
        let expected = self.program.n_params();
        self.check_len(params.len(), expected, "params")?;
        self.params.copy_from_slice(params);
        self.run_real_params()
    }

    /// Re-evaluates the pinned buffers with complex parameters (SoA only).
    #[wasm_bindgen(js_name = runComplexParams)]
    pub fn run_complex_params(&mut self, params_re: &[f64], params_im: &[f64]) -> Result<()> {
        self.ensure_open()?;
        if self.kind != Kind::ComplexSoa {
            return Err(invalid(
                "runComplexParams() is only valid for a createComplexSoaSession() session",
            ));
        }
        let expected = self.program.n_params();
        self.check_len(params_re.len(), expected, "real params")?;
        self.check_len(params_im.len(), expected, "imaginary params")?;
        self.params.copy_from_slice(params_re);
        self.params_im.copy_from_slice(params_im);
        self.run_complex_params_inner()
    }

    /// Re-evaluates using the values currently in `paramsView()`.
    pub fn run(&mut self) -> Result<()> {
        self.run_real_params()
    }

    /// Re-evaluates using the values currently in `paramsView()` /
    /// `paramsImView()` with the complex-parameter SoA kernel.
    #[wasm_bindgen(js_name = runComplex)]
    pub fn run_complex(&mut self) -> Result<()> {
        self.run_complex_params_inner()
    }

    /// Deterministically releases the pinned linear-memory buffers.
    ///
    /// Idempotent. Every subsequent `run*` call returns a `JsError`.
    pub fn close(&mut self) {
        self.closed = true;
        self.vars = Vec::new();
        self.vars_im = Vec::new();
        self.outs = Vec::new();
        self.outs_im = Vec::new();
        self.params = Vec::new();
        self.params_im = Vec::new();
        self.jit_params = Vec::new();
        self.plane = 0;
        self.n_pts = 0;
        self.jit = None;
    }

    /// Diagnostics string.
    #[wasm_bindgen(js_name = toString)]
    pub fn fmt_to_string(&self) -> String {
        format!(
            "<ZymSweepSession: {} output(s), {} var(s), {} param(s), {} point(s), {}>",
            self.program.n_outputs(),
            self.program.n_vars(),
            self.program.n_params(),
            self.n_pts,
            if self.closed { "closed" } else { "open" }
        )
    }
}
