//! Lock-free [`CompiledProgram`] and zero-allocation sweep sessions.
//!
//! `compile` lowers every output in one fused pass (shared CSE) into an
//! immutable [`FlatProgram`]; the program owns no [`zym_core::Arena`] and is
//! `Send + Sync`, so one `Arc<CompiledProgram>` can drive any number of threads
//! with different parameter vectors.
//!
//! The sweep sessions pre-allocate contiguous input and output planes once, so
//! `run_params` dispatches straight into the Phase 6C.1 `eval_multi_*_into`
//! kernels with **zero heap allocations** (verified by
//! `tests/facade_suite.rs`).
//!
//! ```rust
//! use zym::prelude::*;
//!
//! let ctx = Context::new();
//! let (s, r, c) = (ctx.symbol("s"), ctx.symbol("R"), ctx.symbol("C"));
//! // H(s) = R / (R + s*R*C) = 1 / (1 + s*R*C)
//! let h = ctx.parse("R / (R + s*R*C)").unwrap();
//! let program = ctx.compile(&[h], &[s], &[r, c]).unwrap();
//!
//! let mut session = program.create_complex_session(4);
//! for (k, w) in [1.0, 10.0, 100.0, 1000.0].iter().enumerate() {
//!     session.var_mut(0)[k] = [0.0, *w];
//! }
//! session.run_params(&[1.0, 1.0]).unwrap();
//! // H(j*1) = 1/(1 + j) = 0.5 - 0.5j.
//! let [re, im] = session.out(0)[0];
//! assert!((re - 0.5).abs() < 1e-15 && (im + 0.5).abs() < 1e-15);
//! ```

use std::sync::Arc;

use smallvec::SmallVec;
use zym_jit::{FlatProgram, JitError, WgslProfile, INLINE_COLS};

use crate::error::ZymError;

/// WGSL arithmetic precision for [`CompiledProgram::emit_wgsl`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WgslPrecision {
    /// 32-bit floats (the fast WebGPU path).
    F32,
    /// 64-bit floats (requires the `shader-f64` feature).
    F64,
}

impl From<WgslPrecision> for WgslProfile {
    fn from(p: WgslPrecision) -> Self {
        match p {
            WgslPrecision::F32 => WgslProfile::F32,
            WgslPrecision::F64 => WgslProfile::F64,
        }
    }
}

/// Eagerly compiles the native micro-JIT kernel for a long-lived session.
///
/// Sessions are created once and re-run many times, so paying the ~15-100 us
/// emit/`mprotect` cost at creation is always amortized.
fn prepare_native(program: &FlatProgram, complex: bool, n_pts: usize) {
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    {
        if n_pts >= 64 {
            let _ = program.prepare_native_auto(complex);
        }
    }
    #[cfg(not(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    )))]
    {
        let _ = (program, complex, n_pts);
    }
}

/// An immutable, fused multi-output numerical program.
///
/// The same object can be evaluated concurrently from any number of threads
/// with different `params`; evaluation never touches an `Arena`.
#[derive(Clone, Debug)]
pub struct CompiledProgram {
    program: Arc<FlatProgram>,
}

// A `CompiledProgram` holds no arena and no interior mutability: sharing it
// across threads is both safe and the intended usage.
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CompiledProgram>();
};

impl From<FlatProgram> for CompiledProgram {
    fn from(program: FlatProgram) -> Self {
        Self::new(program)
    }
}

impl CompiledProgram {
    pub(crate) fn new(program: FlatProgram) -> Self {
        Self {
            program: Arc::new(program),
        }
    }

    /// Number of fused outputs (`K`).
    pub fn num_outputs(&self) -> usize {
        self.program.n_outputs()
    }

    /// Number of per-point vector inputs.
    pub fn num_vars(&self) -> usize {
        self.program.n_vars()
    }

    /// Number of per-sweep scalar parameters.
    pub fn num_params(&self) -> usize {
        self.program.n_params()
    }

    /// Whether the program reads per-sweep parameters.
    pub fn has_params(&self) -> bool {
        self.program.has_params()
    }

    /// Number of flattened three-address instructions.
    pub fn num_instructions(&self) -> usize {
        self.program.ssa_count()
    }

    /// The raw engine program (the `raw` escape hatch).
    pub fn raw_program(&self) -> &FlatProgram {
        &self.program
    }

    /// The shared handle behind this program.
    pub fn arc(&self) -> Arc<FlatProgram> {
        Arc::clone(&self.program)
    }

    // ------------------------------------------------------------------
    // Evaluation
    // ------------------------------------------------------------------

    /// `f64` evaluation into caller-owned columns.
    ///
    /// `vars[v][p]` are the per-point columns, `params[j]` the per-sweep scalars
    /// and `outs[k][p]` the `K` outputs. Every column must describe the same
    /// number of points.
    pub fn eval_real_into(
        &self,
        vars: &[&[f64]],
        params: &[f64],
        outs: &mut [&mut [f64]],
    ) -> Result<(), ZymError> {
        self.program
            .eval_multi_real_into(vars, params, outs)
            .map_err(ZymError::from)
    }

    /// Allocating `f64` evaluation (`K` fresh columns).
    pub fn eval_real(&self, vars: &[&[f64]], params: &[f64]) -> Result<Vec<Vec<f64>>, ZymError> {
        let n = self.infer_points(vars)?;
        let mut outs = vec![vec![0.0f64; n]; self.num_outputs()];
        {
            let mut cols: SmallVec<[&mut [f64]; INLINE_COLS]> =
                outs.iter_mut().map(|o| o.as_mut_slice()).collect();
            self.program.eval_multi_real_into(vars, params, &mut cols)?;
        }
        Ok(outs)
    }

    /// Interleaved `complex128` evaluation into caller-owned columns.
    pub fn eval_complex_aos_into(
        &self,
        vars: &[&[[f64; 2]]],
        params: &[f64],
        outs: &mut [&mut [[f64; 2]]],
    ) -> Result<(), ZymError> {
        self.program
            .eval_multi_complex_aos_into(vars, params, outs)
            .map_err(ZymError::from)
    }

    /// Complex SoA evaluation with complex per-sweep parameters.
    #[allow(clippy::too_many_arguments)]
    pub fn eval_complex_soa_into(
        &self,
        vars_re: &[&[f64]],
        vars_im: &[&[f64]],
        params_re: &[f64],
        params_im: &[f64],
        outs_re: &mut [&mut [f64]],
        outs_im: &mut [&mut [f64]],
    ) -> Result<(), ZymError> {
        self.program
            .eval_multi_complex_soa_into(vars_re, vars_im, params_re, params_im, outs_re, outs_im)
            .map_err(ZymError::from)
    }

    /// Complex SoA evaluation with *real* per-sweep parameters (the usual case
    /// for physical component sweeps).
    pub fn eval_complex_soa_real_params_into(
        &self,
        vars_re: &[&[f64]],
        vars_im: &[&[f64]],
        params: &[f64],
        outs_re: &mut [&mut [f64]],
        outs_im: &mut [&mut [f64]],
    ) -> Result<(), ZymError> {
        self.program
            .eval_multi_complex_soa_real_params_into(vars_re, vars_im, params, outs_re, outs_im)
            .map_err(ZymError::from)
    }

    // ------------------------------------------------------------------
    // Multi-corner parameter grids
    // ------------------------------------------------------------------

    /// One-call multi-corner real sweep.
    ///
    /// `param_grid` is `n_corners * n_params`; every output plane is
    /// `n_corners * n_freq` (corner-major). No per-corner wrapper calls.
    pub fn sweep_param_grid_real_into(
        &self,
        vars: &[&[f64]],
        param_grid: &[f64],
        n_corners: usize,
        outs: &mut [&mut [f64]],
    ) -> Result<(), ZymError> {
        zym_circuit::sweep_param_grid_real(self.program.as_ref(), vars, param_grid, n_corners, outs)
            .map_err(ZymError::from)
    }

    /// One-call multi-corner complex SoA sweep.
    pub fn sweep_param_grid_complex_soa_into(
        &self,
        vars_re: &[&[f64]],
        vars_im: &[&[f64]],
        param_grid: &[f64],
        n_corners: usize,
        outs_re: &mut [&mut [f64]],
        outs_im: &mut [&mut [f64]],
    ) -> Result<(), ZymError> {
        zym_circuit::sweep_param_grid_complex_soa(
            self.program.as_ref(),
            vars_re,
            vars_im,
            param_grid,
            n_corners,
            outs_re,
            outs_im,
        )
        .map_err(ZymError::from)
    }

    /// Tier-0 single-point real evaluation.
    pub fn eval_scalar(&self, vars: &[f64], params: &[f64]) -> Result<Vec<f64>, ZymError> {
        let mut outs = vec![0.0f64; self.num_outputs()];
        let mut scratch = vec![0.0f64; self.program.scratch_len()];
        self.program
            .eval_scalar_with_params(vars, params, &mut outs, &mut scratch)?;
        Ok(outs)
    }

    /// Tier-0 single-point complex evaluation (`s = j*omega`).
    pub fn eval_complex(
        &self,
        vars: &[[f64; 2]],
        params: &[f64],
    ) -> Result<Vec<[f64; 2]>, ZymError> {
        let params_complex: Vec<[f64; 2]> = params.iter().map(|&p| [p, 0.0]).collect();
        let mut outs = vec![[0.0f64; 2]; self.num_outputs()];
        let mut scratch = vec![[0.0f64; 2]; self.program.scratch_len()];
        self.program
            .eval_complex_with_params(vars, &params_complex, &mut outs, &mut scratch)?;
        Ok(outs)
    }

    /// WGSL source for the Tier-2 GPU path.
    pub fn emit_wgsl(&self, precision: WgslPrecision) -> Result<String, ZymError> {
        zym_jit::emit_wgsl(&self.program, precision.into()).map_err(ZymError::from)
    }

    /// Point count implied by the input columns.
    fn infer_points(&self, vars: &[&[f64]]) -> Result<usize, ZymError> {
        match vars.first() {
            Some(column) => Ok(column.len()),
            // A parameter-only program evaluates to one point per parameter
            // vector; there is no column to infer a length from.
            None if self.num_vars() == 0 => Ok(1),
            None => Err(ZymError::value(
                "cannot infer the point count without an input column",
            )),
        }
    }

    // ------------------------------------------------------------------
    // Session factories
    // ------------------------------------------------------------------

    /// Pre-allocates `n_pts` real input/output planes.
    pub fn create_real_session(&self, n_pts: usize) -> RealSweepSession {
        prepare_native(&self.program, false, n_pts);
        RealSweepSession {
            program: Arc::clone(&self.program),
            n_pts,
            vars: vec![0.0f64; self.program.n_vars() * n_pts],
            outs: vec![0.0f64; self.program.n_outputs() * n_pts],
            params: vec![0.0f64; self.program.n_params()],
        }
    }

    /// Pre-allocates `n_pts` interleaved `complex128` input/output planes.
    pub fn create_complex_session(&self, n_pts: usize) -> ComplexSweepSession {
        prepare_native(&self.program, true, n_pts);
        ComplexSweepSession {
            program: Arc::clone(&self.program),
            n_pts,
            vars: vec![[0.0f64; 2]; self.program.n_vars() * n_pts],
            outs: vec![[0.0f64; 2]; self.program.n_outputs() * n_pts],
            params: vec![0.0f64; self.program.n_params()],
        }
    }

    /// Pre-allocates `n_pts` split real/imaginary input/output planes.
    pub fn create_complex_soa_session(&self, n_pts: usize) -> ComplexSoaSweepSession {
        prepare_native(&self.program, true, n_pts);
        ComplexSoaSweepSession {
            program: Arc::clone(&self.program),
            n_pts,
            vars_re: vec![0.0f64; self.program.n_vars() * n_pts],
            vars_im: vec![0.0f64; self.program.n_vars() * n_pts],
            outs_re: vec![0.0f64; self.program.n_outputs() * n_pts],
            outs_im: vec![0.0f64; self.program.n_outputs() * n_pts],
            params: vec![0.0f64; self.program.n_params()],
            params_im: vec![0.0f64; self.program.n_params()],
            complex_params: false,
        }
    }
}

fn check_params(expected: usize, got: usize) -> Result<(), ZymError> {
    if expected == got {
        Ok(())
    } else {
        Err(ZymError::Jit(JitError::ParamMismatch { expected, got }))
    }
}

fn plane_offset(i: usize, planes: usize, plane_len: usize, what: &str) -> usize {
    assert!(
        i < planes,
        "{what} index {i} out of range (only {planes} plane(s))"
    );
    i * plane_len
}

// ----------------------------------------------------------------------
// Real sweep session
// ----------------------------------------------------------------------

/// A real [`CompiledProgram`] bound to pre-allocated input/output planes.
///
/// Construction allocates once; [`RealSweepSession::run_params`] and
/// [`RealSweepSession::run`] then evaluate in place with no heap allocation.
#[derive(Debug)]
pub struct RealSweepSession {
    program: Arc<FlatProgram>,
    n_pts: usize,
    vars: Vec<f64>,
    outs: Vec<f64>,
    params: Vec<f64>,
}

impl RealSweepSession {
    /// Number of pinned points.
    pub fn num_points(&self) -> usize {
        self.n_pts
    }

    /// Number of vector inputs.
    pub fn num_vars(&self) -> usize {
        self.program.n_vars()
    }

    /// Number of outputs.
    pub fn num_outputs(&self) -> usize {
        self.program.n_outputs()
    }

    /// Number of scalar parameters.
    pub fn num_params(&self) -> usize {
        self.program.n_params()
    }

    /// Read-only input plane `i`.
    pub fn var(&self, i: usize) -> &[f64] {
        let off = plane_offset(i, self.num_vars(), self.n_pts, "input plane");
        &self.vars[off..off + self.n_pts]
    }

    /// Mutable input plane `i` (write the sweep grid here).
    pub fn var_mut(&mut self, i: usize) -> &mut [f64] {
        let off = plane_offset(i, self.num_vars(), self.n_pts, "input plane");
        let n = self.n_pts;
        &mut self.vars[off..off + n]
    }

    /// Read-only output plane `k`.
    pub fn out(&self, k: usize) -> &[f64] {
        let off = plane_offset(k, self.num_outputs(), self.n_pts, "output plane");
        &self.outs[off..off + self.n_pts]
    }

    /// The parameter vector most recently used.
    pub fn params(&self) -> &[f64] {
        &self.params
    }

    /// Copies `params` in and re-evaluates.
    pub fn run_params(&mut self, params: &[f64]) -> Result<(), ZymError> {
        check_params(self.num_params(), params.len())?;
        self.params.copy_from_slice(params);
        self.run()
    }

    /// Multi-corner × multi-frequency grid on the pinned planes.
    pub fn run_param_grid(
        &mut self,
        param_grid: &[f64],
        n_corners: usize,
        n_freq: usize,
    ) -> Result<(), ZymError> {
        if n_corners.checked_mul(n_freq) != Some(self.n_pts) {
            return Err(ZymError::value(format!(
                "run_param_grid() needs n_corners*n_freq == {} pinned points",
                self.n_pts
            )));
        }
        if param_grid.len() != n_corners * self.num_params() {
            return Err(ZymError::value(format!(
                "param_grid has {} values, expected {}",
                param_grid.len(),
                n_corners * self.num_params()
            )));
        }
        let n = self.n_pts;
        let n_params = self.num_params();
        for corner in 0..n_corners {
            let range = corner * n_freq..(corner + 1) * n_freq;
            let vars: SmallVec<[&[f64]; INLINE_COLS]> = self
                .vars
                .chunks_exact(n)
                .map(|plane| &plane[range.clone()])
                .collect();
            let mut outs: SmallVec<[&mut [f64]; INLINE_COLS]> = self
                .outs
                .chunks_exact_mut(n)
                .map(|plane| &mut plane[range.clone()])
                .collect();
            let params = &param_grid[corner * n_params..(corner + 1) * n_params];
            self.program
                .eval_multi_real_into(&vars, params, &mut outs)?;
        }
        if n_corners > 0 {
            let last = &param_grid[(n_corners - 1) * n_params..];
            self.params.copy_from_slice(last);
        }
        Ok(())
    }

    /// Re-evaluates with the parameters already stored.
    pub fn run(&mut self) -> Result<(), ZymError> {
        if self.n_pts == 0 {
            return Ok(());
        }
        let plane = self.n_pts;
        let vars: SmallVec<[&[f64]; INLINE_COLS]> = self.vars.chunks_exact(plane).collect();
        let mut outs: SmallVec<[&mut [f64]; INLINE_COLS]> =
            self.outs.chunks_exact_mut(plane).collect();
        self.program
            .eval_multi_real_into(&vars, &self.params, &mut outs)?;
        Ok(())
    }
}

// ----------------------------------------------------------------------
// Interleaved complex sweep session
// ----------------------------------------------------------------------

/// An interleaved-`complex128` [`CompiledProgram`] bound to pre-allocated
/// planes (`[re, im]` pairs).
#[derive(Debug)]
pub struct ComplexSweepSession {
    program: Arc<FlatProgram>,
    n_pts: usize,
    vars: Vec<[f64; 2]>,
    outs: Vec<[f64; 2]>,
    params: Vec<f64>,
}

impl ComplexSweepSession {
    /// Number of pinned points.
    pub fn num_points(&self) -> usize {
        self.n_pts
    }

    /// Number of vector inputs.
    pub fn num_vars(&self) -> usize {
        self.program.n_vars()
    }

    /// Number of outputs.
    pub fn num_outputs(&self) -> usize {
        self.program.n_outputs()
    }

    /// Number of scalar parameters.
    pub fn num_params(&self) -> usize {
        self.program.n_params()
    }

    /// Read-only interleaved input plane `i`.
    pub fn var(&self, i: usize) -> &[[f64; 2]] {
        let off = plane_offset(i, self.num_vars(), self.n_pts, "input plane");
        &self.vars[off..off + self.n_pts]
    }

    /// Mutable interleaved input plane `i` (`s = re + j*im`).
    pub fn var_mut(&mut self, i: usize) -> &mut [[f64; 2]] {
        let off = plane_offset(i, self.num_vars(), self.n_pts, "input plane");
        let n = self.n_pts;
        &mut self.vars[off..off + n]
    }

    /// Read-only interleaved output plane `k`.
    pub fn out(&self, k: usize) -> &[[f64; 2]] {
        let off = plane_offset(k, self.num_outputs(), self.n_pts, "output plane");
        &self.outs[off..off + self.n_pts]
    }

    /// The parameter vector most recently used.
    pub fn params(&self) -> &[f64] {
        &self.params
    }

    /// Copies `params` in and re-evaluates.
    pub fn run_params(&mut self, params: &[f64]) -> Result<(), ZymError> {
        check_params(self.num_params(), params.len())?;
        self.params.copy_from_slice(params);
        self.run()
    }

    /// Multi-corner × multi-frequency grid on the pinned planes.
    pub fn run_param_grid(
        &mut self,
        param_grid: &[f64],
        n_corners: usize,
        n_freq: usize,
    ) -> Result<(), ZymError> {
        if n_corners.checked_mul(n_freq) != Some(self.n_pts) {
            return Err(ZymError::value(format!(
                "run_param_grid() needs n_corners*n_freq == {} pinned points",
                self.n_pts
            )));
        }
        if param_grid.len() != n_corners * self.num_params() {
            return Err(ZymError::value(format!(
                "param_grid has {} values, expected {}",
                param_grid.len(),
                n_corners * self.num_params()
            )));
        }
        let n = self.n_pts;
        let n_params = self.num_params();
        for corner in 0..n_corners {
            let range = corner * n_freq..(corner + 1) * n_freq;
            let vars: SmallVec<[&[[f64; 2]]; INLINE_COLS]> = self
                .vars
                .chunks_exact(n)
                .map(|plane| &plane[range.clone()])
                .collect();
            let mut outs: SmallVec<[&mut [[f64; 2]]; INLINE_COLS]> = self
                .outs
                .chunks_exact_mut(n)
                .map(|plane| &mut plane[range.clone()])
                .collect();
            let params = &param_grid[corner * n_params..(corner + 1) * n_params];
            self.program
                .eval_multi_complex_aos_into(&vars, params, &mut outs)?;
        }
        if n_corners > 0 {
            let last = &param_grid[(n_corners - 1) * n_params..];
            self.params.copy_from_slice(last);
        }
        Ok(())
    }

    /// Re-evaluates with the parameters already stored.
    pub fn run(&mut self) -> Result<(), ZymError> {
        if self.n_pts == 0 {
            return Ok(());
        }
        let plane = self.n_pts;
        let vars: SmallVec<[&[[f64; 2]]; INLINE_COLS]> = self.vars.chunks_exact(plane).collect();
        let mut outs: SmallVec<[&mut [[f64; 2]]; INLINE_COLS]> =
            self.outs.chunks_exact_mut(plane).collect();
        self.program
            .eval_multi_complex_aos_into(&vars, &self.params, &mut outs)?;
        Ok(())
    }
}

// ----------------------------------------------------------------------
// split complex (SoA) sweep session
// ----------------------------------------------------------------------

/// A complex SoA [`CompiledProgram`] bound to pre-allocated real/imaginary
/// planes.
#[derive(Debug)]
pub struct ComplexSoaSweepSession {
    program: Arc<FlatProgram>,
    n_pts: usize,
    vars_re: Vec<f64>,
    vars_im: Vec<f64>,
    outs_re: Vec<f64>,
    outs_im: Vec<f64>,
    params: Vec<f64>,
    params_im: Vec<f64>,
    complex_params: bool,
}

impl ComplexSoaSweepSession {
    /// Number of pinned points.
    pub fn num_points(&self) -> usize {
        self.n_pts
    }

    /// Number of vector inputs.
    pub fn num_vars(&self) -> usize {
        self.program.n_vars()
    }

    /// Number of outputs.
    pub fn num_outputs(&self) -> usize {
        self.program.n_outputs()
    }

    /// Number of scalar parameters.
    pub fn num_params(&self) -> usize {
        self.program.n_params()
    }

    /// Read-only real input plane `i`.
    pub fn var_re(&self, i: usize) -> &[f64] {
        let off = plane_offset(i, self.num_vars(), self.n_pts, "input plane");
        &self.vars_re[off..off + self.n_pts]
    }

    /// Mutable real input plane `i`.
    pub fn var_re_mut(&mut self, i: usize) -> &mut [f64] {
        let off = plane_offset(i, self.num_vars(), self.n_pts, "input plane");
        let n = self.n_pts;
        &mut self.vars_re[off..off + n]
    }

    /// Read-only imaginary input plane `i`.
    pub fn var_im(&self, i: usize) -> &[f64] {
        let off = plane_offset(i, self.num_vars(), self.n_pts, "input plane");
        &self.vars_im[off..off + self.n_pts]
    }

    /// Mutable imaginary input plane `i`.
    pub fn var_im_mut(&mut self, i: usize) -> &mut [f64] {
        let off = plane_offset(i, self.num_vars(), self.n_pts, "input plane");
        let n = self.n_pts;
        &mut self.vars_im[off..off + n]
    }

    /// Read-only real output plane `k`.
    pub fn out_re(&self, k: usize) -> &[f64] {
        let off = plane_offset(k, self.num_outputs(), self.n_pts, "output plane");
        &self.outs_re[off..off + self.n_pts]
    }

    /// Read-only imaginary output plane `k`.
    pub fn out_im(&self, k: usize) -> &[f64] {
        let off = plane_offset(k, self.num_outputs(), self.n_pts, "output plane");
        &self.outs_im[off..off + self.n_pts]
    }

    /// The real parameter vector most recently used.
    pub fn params(&self) -> &[f64] {
        &self.params
    }

    /// The imaginary parameter vector most recently used.
    pub fn params_im(&self) -> &[f64] {
        &self.params_im
    }

    /// Copies real `params` in and re-evaluates with the real-parameter kernel.
    pub fn run_params(&mut self, params: &[f64]) -> Result<(), ZymError> {
        check_params(self.num_params(), params.len())?;
        self.params.copy_from_slice(params);
        self.params_im.iter_mut().for_each(|v| *v = 0.0);
        self.complex_params = false;
        self.run()
    }

    /// Multi-corner × multi-frequency grid on the pinned planes.
    ///
    /// The pinned points are interpreted as `n_corners` blocks of `n_freq`
    /// points; `param_grid` is `n_corners * n_params` (corner-major). Every
    /// corner reuses the same kernel and pre-allocated output planes.
    pub fn run_param_grid(
        &mut self,
        param_grid: &[f64],
        n_corners: usize,
        n_freq: usize,
    ) -> Result<(), ZymError> {
        if n_corners.checked_mul(n_freq) != Some(self.n_pts) {
            return Err(ZymError::value(format!(
                "run_param_grid() needs n_corners*n_freq == {} pinned points",
                self.n_pts
            )));
        }
        if param_grid.len() != n_corners * self.num_params() {
            return Err(ZymError::value(format!(
                "param_grid has {} values, expected {}",
                param_grid.len(),
                n_corners * self.num_params()
            )));
        }
        let n = self.n_pts;
        let n_params = self.num_params();
        for corner in 0..n_corners {
            let range = corner * n_freq..(corner + 1) * n_freq;
            let vars_re: SmallVec<[&[f64]; INLINE_COLS]> = self
                .vars_re
                .chunks_exact(n)
                .map(|plane| &plane[range.clone()])
                .collect();
            let vars_im: SmallVec<[&[f64]; INLINE_COLS]> = self
                .vars_im
                .chunks_exact(n)
                .map(|plane| &plane[range.clone()])
                .collect();
            let mut outs_re: SmallVec<[&mut [f64]; INLINE_COLS]> = self
                .outs_re
                .chunks_exact_mut(n)
                .map(|plane| &mut plane[range.clone()])
                .collect();
            let mut outs_im: SmallVec<[&mut [f64]; INLINE_COLS]> = self
                .outs_im
                .chunks_exact_mut(n)
                .map(|plane| &mut plane[range.clone()])
                .collect();
            let params = &param_grid[corner * n_params..(corner + 1) * n_params];
            self.program.eval_multi_complex_soa_real_params_into(
                &vars_re,
                &vars_im,
                params,
                &mut outs_re,
                &mut outs_im,
            )?;
        }
        if n_corners > 0 {
            let last = &param_grid[(n_corners - 1) * n_params..];
            self.params.copy_from_slice(last);
            self.params_im.iter_mut().for_each(|v| *v = 0.0);
            self.complex_params = false;
        }
        Ok(())
    }

    /// Copies complex `(params_re, params_im)` in and re-evaluates with the
    /// complex-parameter kernel.
    pub fn run_complex_params(
        &mut self,
        params_re: &[f64],
        params_im: &[f64],
    ) -> Result<(), ZymError> {
        check_params(self.num_params(), params_re.len())?;
        check_params(self.num_params(), params_im.len())?;
        self.params.copy_from_slice(params_re);
        self.params_im.copy_from_slice(params_im);
        self.complex_params = true;
        self.run()
    }

    /// Re-evaluates with the parameters already stored.
    pub fn run(&mut self) -> Result<(), ZymError> {
        if self.n_pts == 0 {
            return Ok(());
        }
        let n = self.n_pts;
        let vars_re: SmallVec<[&[f64]; INLINE_COLS]> = self.vars_re.chunks_exact(n).collect();
        let vars_im: SmallVec<[&[f64]; INLINE_COLS]> = self.vars_im.chunks_exact(n).collect();
        let mut outs_re: SmallVec<[&mut [f64]; INLINE_COLS]> =
            self.outs_re.chunks_exact_mut(n).collect();
        let mut outs_im: SmallVec<[&mut [f64]; INLINE_COLS]> =
            self.outs_im.chunks_exact_mut(n).collect();
        if self.complex_params {
            self.program.eval_multi_complex_soa_into(
                &vars_re,
                &vars_im,
                &self.params,
                &self.params_im,
                &mut outs_re,
                &mut outs_im,
            )?;
        } else {
            self.program.eval_multi_complex_soa_real_params_into(
                &vars_re,
                &vars_im,
                &self.params,
                &mut outs_re,
                &mut outs_im,
            )?;
        }
        Ok(())
    }
}
