//! Compiled lockstep nonlinear transient simulation.
//!
//! The [`NonlinearTransientPlan`] extends the C5 compiled DC/PVT engine with
//! time. It merges the static linear MNA pattern with capacitor companion
//! conductances, inductor branch diagonals and every nonlinear device Jacobian
//! entry, orders/factors that pattern **once**, and compiles all nonlinear
//! currents, all Jacobian partials and every symbolic
//! [`Waveform::Expr`] source into **one** fused `zym-jit` [`FlatProgram`].
//!
//! Two execution engines sit on top of that plan:
//!
//! * [`NonlinearTransientPlan::solve_fixed_step_into`] runs `n_corners` PVT
//!   cases in lockstep over `W = 8` (AVX-512) / `W = 4` (AVX2) / scalar lanes.
//!   Each time step stamps the invariant linear + reactive matrix once and only
//!   adds nonlinear Jacobian deltas inside Newton, with a linear predictor
//!   warm start. The hot loop performs zero heap allocations.
//! * [`NonlinearTransientPlan::solve_adaptive`] is a scalar variable-step
//!   integrator with predictor-corrector LTE control that hits every waveform
//!   breakpoint exactly.
//!
//! Three integrators are available through [`TransientMethod`]: L-stable
//! Backward Euler (BDF-1), A-stable Trapezoidal, and variable-step BDF-2 (which
//! bootstraps its first step with BDF-1). Companion models never change the
//! topology: a capacitor becomes `alpha_0 C` plus a history current and an
//! inductor becomes `-alpha_0 L` on its branch diagonal plus a history voltage.

#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use zym_core::{ExprId, SymbolId};
use zym_jit::FlatProgram;
use zym_linalg::{compile_with_ordering, markowitz_order, SparseLuPlan};

use crate::ac_simd::AlignedBuf;
use crate::dc_nonlinear::{
    compile_linear_stamps, DcSimdMode, LinValue, LinearStamp, ReactiveStamps, RhsStamp, RhsValue,
    ScaleKind,
};
use crate::dc_simd::{self, CurrentStamp, JacStamp, RealKernel, RealSched};
use crate::netlist::{Element, NodeId, GND};
use crate::CircuitError;

/// Canonical name of the transient time symbol.
pub const TIME_SYMBOL_NAME: &str = "t";

/// Interns (or looks up) the canonical transient time symbol in `arena`.
pub fn time_symbol(arena: &zym_core::Arena) -> SymbolId {
    arena.symbol(TIME_SYMBOL_NAME)
}

// ----------------------------------------------------------------------
// Time-varying sources
// ----------------------------------------------------------------------

/// A compact time-varying independent source waveform.
#[derive(Clone, Debug, PartialEq)]
pub enum Waveform {
    /// A constant DC value.
    Dc(f64),
    /// SPICE `PULSE(v1, v2, t_delay, t_rise, t_fall, t_width, period)`.
    Pulse {
        v1: f64,
        v2: f64,
        t_delay: f64,
        t_rise: f64,
        t_fall: f64,
        t_width: f64,
        /// `0.0` = single non-repeating pulse.
        period: f64,
    },
    /// SPICE `SIN(v_offset, v_amp, freq_hz, t_delay, damping, phase_deg)`.
    Sine {
        v_offset: f64,
        v_amp: f64,
        freq_hz: f64,
        t_delay: f64,
        damping: f64,
        phase_deg: f64,
    },
    /// Piecewise-linear sorted `(time, value)` pairs, clamped outside the ends.
    Pwl(Vec<(f64, f64)>),
    /// Arbitrary symbolic expression of time `t` and circuit parameters.
    ///
    /// The expression is compiled into the fused transient programme and must
    /// depend only on `time_sym` and per-corner parameters (not on node
    /// voltages). [`Waveform::eval`] returns `0.0` for this variant because the
    /// value is only available at plan-evaluation time.
    Expr { expr: ExprId, time_sym: SymbolId },
}

impl Waveform {
    /// Value at time `t` (seconds).
    pub fn eval(&self, t: f64) -> f64 {
        match self {
            Waveform::Dc(v) => *v,
            Waveform::Pulse {
                v1,
                v2,
                t_delay,
                t_rise,
                t_fall,
                t_width,
                period,
            } => {
                if t < *t_delay {
                    return *v1;
                }
                let tau = t - t_delay;
                let phase = if *period > 0.0 && tau.is_finite() {
                    let k = (tau / *period).floor();
                    (tau - k * *period).clamp(0.0, *period)
                } else {
                    tau
                };
                let rise = t_rise.max(0.0);
                let width = t_width.max(0.0);
                let fall = t_fall.max(0.0);
                if rise > 0.0 && phase < rise {
                    *v1 + (*v2 - *v1) * (phase / rise)
                } else if phase < rise + width {
                    *v2
                } else if fall > 0.0 && phase < rise + width + fall {
                    let u = (phase - rise - width) / fall;
                    *v2 + (*v1 - *v2) * u
                } else {
                    *v1
                }
            }
            Waveform::Sine {
                v_offset,
                v_amp,
                freq_hz,
                t_delay,
                damping,
                phase_deg,
            } => {
                if t < *t_delay {
                    return *v_offset;
                }
                let tau = t - t_delay;
                let phase = phase_deg * std::f64::consts::PI / 180.0;
                let env = (-damping * tau).exp();
                *v_offset
                    + *v_amp * env * (2.0 * std::f64::consts::PI * freq_hz * tau + phase).sin()
            }
            Waveform::Pwl(points) => {
                if points.is_empty() {
                    return 0.0;
                }
                if t <= points[0].0 {
                    return points[0].1;
                }
                if t >= points[points.len() - 1].0 {
                    return points[points.len() - 1].1;
                }
                // Points are sorted at construction; pick the bracketing pair.
                let mut lo = 0usize;
                let mut hi = points.len() - 1;
                while hi - lo > 1 {
                    let mid = (lo + hi) / 2;
                    if points[mid].0 <= t {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let (t0, v0) = points[lo];
                let (t1, v1) = points[hi];
                if t1 == t0 {
                    v1
                } else {
                    v0 + (v1 - v0) * ((t - t0) / (t1 - t0))
                }
            }
            Waveform::Expr { .. } => 0.0,
        }
    }

    /// Appends every exact corner time of this waveform inside
    /// `(t_start, t_stop]` to `out`.
    pub fn breakpoints(&self, t_start: f64, t_stop: f64, out: &mut Vec<f64>) {
        match self {
            Waveform::Pulse {
                t_delay,
                t_rise,
                t_fall,
                t_width,
                period,
                ..
            } => {
                let rise = t_rise.max(0.0);
                let width = t_width.max(0.0);
                let fall = t_fall.max(0.0);
                let mut push = |time: f64| {
                    if time > t_start && time <= t_stop && out.len() < 1_000_000 {
                        out.push(time);
                    }
                };
                if *period > 0.0 && t_stop.is_finite() {
                    let cycles = (((t_stop - t_delay) / *period).ceil() as usize).min(250_000);
                    for k in 0..=cycles {
                        let base = t_delay + k as f64 * *period;
                        if base > t_stop {
                            break;
                        }
                        push(base);
                        push(base + rise);
                        push(base + rise + width);
                        push(base + rise + width + fall);
                    }
                } else {
                    push(*t_delay);
                    push(*t_delay + rise);
                    push(*t_delay + rise + width);
                    push(*t_delay + rise + width + fall);
                }
            }
            Waveform::Pwl(points) => {
                for &(time, _) in points {
                    if time > t_start && time <= t_stop {
                        out.push(time);
                    }
                }
            }
            Waveform::Sine {
                freq_hz, t_delay, ..
            } => {
                // Zero crossings every half period keep the adaptive integrator
                // from stepping over a full excitation cycle.
                if *freq_hz > 0.0 && t_stop.is_finite() && *t_delay <= t_stop {
                    let half = 0.5 / *freq_hz;
                    let first = ((t_start - t_delay) / half).floor().max(0.0) as usize + 1;
                    let last =
                        (((t_stop - t_delay) / half).floor().max(0.0) as usize).min(2_000_000);
                    for k in first..=last {
                        let time = t_delay + k as f64 * half;
                        if time > t_start && time <= t_stop && out.len() < 2_000_000 {
                            out.push(time);
                        }
                    }
                }
            }
            Waveform::Dc(_) | Waveform::Expr { .. } => {}
        }
    }

    /// Convenience allocating [`Waveform::breakpoints`].
    pub fn breakpoints_vec(&self, t_start: f64, t_stop: f64) -> Vec<f64> {
        let mut out = Vec::new();
        self.breakpoints(t_start, t_stop, &mut out);
        out
    }
}

impl crate::NonlinearNetlist {
    /// Adds an independent voltage source driven by `waveform`. At DC the
    /// element holds the exact `t = 0` value so C5 [`crate::NonlinearDcPlan`]
    /// keeps working on the same netlist.
    pub fn add_vsrc_waveform(&mut self, p: NodeId, n: NodeId, waveform: Waveform) -> usize {
        let v0 = waveform.eval(0.0);
        let index = self.add_vsrc(p, n, v0);
        self.push_waveform(index, waveform);
        index
    }

    /// Adds an independent current source driven by `waveform`.
    pub fn add_isrc_waveform(&mut self, p: NodeId, n: NodeId, waveform: Waveform) -> usize {
        let i0 = waveform.eval(0.0);
        let index = self.add_isrc(p, n, i0);
        self.push_waveform(index, waveform);
        index
    }

    /// Builds a SPICE PULSE voltage source.
    #[allow(clippy::too_many_arguments)]
    pub fn add_vsrc_pulse(
        &mut self,
        p: NodeId,
        n: NodeId,
        v1: f64,
        v2: f64,
        t_delay: f64,
        t_rise: f64,
        t_fall: f64,
        t_width: f64,
        period: f64,
    ) -> usize {
        self.add_vsrc_waveform(
            p,
            n,
            Waveform::Pulse {
                v1,
                v2,
                t_delay,
                t_rise,
                t_fall,
                t_width,
                period,
            },
        )
    }

    /// Builds a SPICE SIN voltage source.
    #[allow(clippy::too_many_arguments)]
    pub fn add_vsrc_sine(
        &mut self,
        p: NodeId,
        n: NodeId,
        v_offset: f64,
        v_amp: f64,
        freq_hz: f64,
        t_delay: f64,
        damping: f64,
        phase_deg: f64,
    ) -> usize {
        self.add_vsrc_waveform(
            p,
            n,
            Waveform::Sine {
                v_offset,
                v_amp,
                freq_hz,
                t_delay,
                damping,
                phase_deg,
            },
        )
    }
}

// ----------------------------------------------------------------------
// Configuration
// ----------------------------------------------------------------------

/// Numerical integration method.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransientMethod {
    /// 1st-order L-stable Backward Euler (BDF-1).
    BackwardEuler,
    /// 2nd-order A-stable Trapezoidal rule.
    Trapezoidal,
    /// 2nd-order L-stable variable-step Gear / BDF-2 (BDF-1 bootstrap).
    #[default]
    Bdf2,
}

impl TransientMethod {
    fn target_order(self) -> usize {
        match self {
            TransientMethod::BackwardEuler => 1,
            TransientMethod::Trapezoidal | TransientMethod::Bdf2 => 2,
        }
    }
}

/// Initial state of a transient run.
#[derive(Clone, Debug, PartialEq)]
pub enum InitialCondition {
    /// Start from all zeros (`x(0) = 0`).
    Zero,
    /// Solve the exact nonlinear DC operating point at `t = 0`.
    DcOp,
    /// User-supplied state vector `[n_unknowns]` (broadcast across corners) or
    /// `[n_corners * n_unknowns]`.
    Explicit(Vec<f64>),
}

impl Default for InitialCondition {
    fn default() -> Self {
        Self::DcOp
    }
}

/// SPICE-grade transient controls.
#[derive(Clone, Debug)]
pub struct TransientConfig {
    pub method: TransientMethod,
    pub ic: InitialCondition,
    pub max_newton_iters: usize,
    pub abs_tol_v: f64,
    pub rel_tol_v: f64,
    pub abs_tol_i: f64,
    pub max_step_v: f64,
    pub gmin: f64,
    pub lte_rel_tol: f64,
    pub lte_abs_tol: f64,
    pub h_init: f64,
    pub h_min: f64,
    pub h_max: f64,
    pub max_steps: usize,
}

impl Default for TransientConfig {
    fn default() -> Self {
        Self {
            method: TransientMethod::Bdf2,
            ic: InitialCondition::DcOp,
            max_newton_iters: 30,
            abs_tol_v: 1e-8,
            rel_tol_v: 1e-5,
            abs_tol_i: 1e-10,
            max_step_v: 2.0,
            gmin: 1e-12,
            lte_rel_tol: 1e-3,
            lte_abs_tol: 1e-6,
            h_init: 0.0,
            h_min: 1e-15,
            h_max: 0.0,
            max_steps: 100_000,
        }
    }
}

/// Per-corner numeric `R` / `C` / `L` scaling applied on top of symbolic
/// parameters. `scale_r` divides every resistor value, `scale_c` multiplies
/// every capacitor and `scale_l` multiplies every inductor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerScale {
    pub r: f64,
    pub c: f64,
    pub l: f64,
}

impl Default for CornerScale {
    fn default() -> Self {
        Self {
            r: 1.0,
            c: 1.0,
            l: 1.0,
        }
    }
}

impl CornerScale {
    pub fn new(r: f64, c: f64, l: f64) -> Self {
        Self { r, c, l }
    }
}

// ----------------------------------------------------------------------
// Results
// ----------------------------------------------------------------------

/// Aggregate status of one fixed-step batch transient solve.
///
/// This type is `Copy` on purpose: [`NonlinearTransientPlan::solve_fixed_step_into`]
/// can then run the whole hot loop without allocating even for its return value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TransientBatchResult {
    pub corners: usize,
    pub steps: usize,
    pub blocks: usize,
    pub converged: usize,
    pub failed: usize,
    pub fallback_steps: usize,
    pub nan_count: usize,
    pub total_newton_iters: u64,
    pub avg_newton_iters: f64,
    pub max_residual: f64,
}

impl TransientBatchResult {
    pub fn all_converged(&self) -> bool {
        self.failed == 0
    }
}

/// Result of a single-corner adaptive transient run.
#[derive(Clone, Debug, Default)]
pub struct AdaptiveTransientResult {
    pub times: Vec<f64>,
    /// `probes[p][k]` is probe `p` at `times[k]`.
    pub probes: Vec<Vec<f64>>,
    pub accepted_steps: usize,
    pub rejected_steps: usize,
    pub total_newton_iters: u64,
}

/// Aggregate status of a multi-corner adaptive transient sweep.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AdaptiveBatchResult {
    pub corners: usize,
    pub out_times: usize,
    pub accepted_steps: usize,
    pub rejected_steps: usize,
    pub total_newton_iters: u64,
    pub min_steps: usize,
    pub max_steps: usize,
}

// ----------------------------------------------------------------------
// Plan internals
// ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum TInputRef {
    Node(u32),
    Param(u32),
    Time(u32),
}

#[derive(Clone, Copy, Debug)]
struct CapacitorPlan {
    p_unk: Option<u32>,
    n_unk: Option<u32>,
    terms: [(u32, f64, u32); 4],
    n_terms: u8,
    history: [(u32, f64); 2],
    n_history: u8,
    value: LinValue,
}

#[derive(Clone, Copy, Debug)]
struct InductorPlan {
    value: LinValue,
    diag_slot: u32,
    coeff: u32,
    history_row: u32,
    branch: u32,
}

#[derive(Clone, Copy, Debug)]
enum WaveValue {
    /// Index into the plan's waveform snapshot, evaluated on the host.
    Host(u32),
    /// Output index of the fused programme.
    Expr(u32),
}

#[derive(Clone, Debug)]
struct WaveSource {
    value: WaveValue,
    rows: [(u32, f64); 2],
    n_rows: u8,
}

/// One step of an integration formula.
#[derive(Clone, Copy, Debug, Default)]
struct Coeffs {
    /// Coefficient of the present value in the companion model.
    a0: f64,
    /// Coefficient of the previous value in the history term.
    a1: f64,
    /// Coefficient of the value two steps back in the history term.
    a2: f64,
    /// Whether the trapezoidal previous-current/voltage term is active.
    trap: bool,
}

impl Coeffs {
    fn bdf1(h: f64) -> Self {
        Self {
            a0: 1.0 / h,
            a1: -1.0 / h,
            a2: 0.0,
            trap: false,
        }
    }

    fn trapezoidal(h: f64) -> Self {
        Self {
            a0: 2.0 / h,
            a1: -2.0 / h,
            a2: 0.0,
            trap: true,
        }
    }

    fn bdf2(h: f64, h_prev: f64) -> Self {
        let r = h / h_prev;
        Self {
            a0: (1.0 + 2.0 * r) / (h * (1.0 + r)),
            a1: -(1.0 + r) / h,
            a2: r * r / (h * (1.0 + r)),
            trap: false,
        }
    }

    fn for_step(method: TransientMethod, order: usize, h: f64, h_prev: f64) -> Self {
        if order <= 1 {
            // Every method bootstraps its first step with L-stable BDF-1; this
            // keeps the trapezoidal rule second-order on a discontinuous source
            // instead of inheriting an O(h) initial condition error.
            Self::bdf1(h)
        } else {
            match method {
                TransientMethod::BackwardEuler => Self::bdf1(h),
                TransientMethod::Trapezoidal => Self::trapezoidal(h),
                TransientMethod::Bdf2 => Self::bdf2(h, h_prev),
            }
        }
    }

    fn is_zero(&self) -> bool {
        self.a0 == 0.0 && self.a1 == 0.0 && self.a2 == 0.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct NewtonStats {
    converged: u32,
    iters: [usize; 8],
    residuals: [f64; 8],
}

/// Per-call avalanche of time-dependent state, kept lane-strided.
#[derive(Default)]
struct StepBufs {
    vals: AlignedBuf,
    r: AlignedBuf,
    rhs: AlignedBuf,
    x_perm: AlignedBuf,
    inv: AlignedBuf,
    x: AlignedBuf,
    coeff: AlignedBuf,
    lin_base: AlignedBuf,
    lin_static: AlignedBuf,
    src: AlignedBuf,
    src_base: AlignedBuf,
    vars: AlignedBuf,
    outs: AlignedBuf,
    params_pad: AlignedBuf,
    x_prev: AlignedBuf,
    x_prev2: AlignedBuf,
    x_prev3: AlignedBuf,
    pred: AlignedBuf,
    cap_val: AlignedBuf,
    cap_hist: AlignedBuf,
    cap_i: AlignedBuf,
    ind_val: AlignedBuf,
    ind_hist: AlignedBuf,
    ind_v: AlignedBuf,
    t: [f64; 8],
    var_ptrs: Vec<*const f64>,
    out_ptrs: Vec<*mut f64>,
}

impl StepBufs {
    #[allow(clippy::too_many_arguments)]
    fn ensure(
        &mut self,
        slots: usize,
        n: usize,
        n_coeff: usize,
        n_inputs: usize,
        n_outs: usize,
        n_params: usize,
        n_caps: usize,
        n_inds: usize,
        w: usize,
    ) {
        self.vals.ensure(slots * w);
        self.r.ensure(n * w);
        self.rhs.ensure(n * w);
        self.x_perm.ensure(n * w);
        self.inv.ensure(n * w);
        self.x.ensure(n * w);
        self.coeff.ensure(n_coeff.max(1) * w);
        self.lin_base.ensure(slots * w);
        self.lin_static.ensure(slots * w);
        self.src.ensure(n * w);
        self.src_base.ensure(n * w);
        self.vars.ensure(n_inputs.max(1) * w);
        self.outs.ensure(n_outs.max(1) * w);
        self.params_pad.ensure(n_params.max(1) * w);
        self.x_prev.ensure(n * w);
        self.x_prev2.ensure(n * w);
        self.x_prev3.ensure(n * w);
        self.pred.ensure(n * w);
        self.cap_val.ensure(n_caps.max(1) * w);
        self.cap_hist.ensure(n_caps.max(1) * w);
        self.cap_i.ensure(n_caps.max(1) * w);
        self.ind_val.ensure(n_inds.max(1) * w);
        self.ind_hist.ensure(n_inds.max(1) * w);
        self.ind_v.ensure(n_inds.max(1) * w);
        let bits = self.vars.as_mut_slice().as_ptr();
        self.var_ptrs.clear();
        self.var_ptrs.reserve(n_inputs);
        for i in 0..n_inputs {
            // SAFETY: `i < n_inputs` and the buffer is `n_inputs * w` long.
            self.var_ptrs.push(unsafe { bits.add(i * w) });
        }
        let obits = self.outs.as_mut_slice().as_ptr();
        self.out_ptrs.clear();
        self.out_ptrs.reserve(n_outs);
        for i in 0..n_outs {
            // SAFETY: `i < n_outs` and the buffer is `n_outs * w` long.
            self.out_ptrs.push(unsafe { obits.add(i * w) as *mut f64 });
        }
    }
}

struct Tw {
    block: StepBufs,
    scalar: StepBufs,
}

impl Default for Tw {
    fn default() -> Self {
        Self {
            block: StepBufs::default(),
            scalar: StepBufs::default(),
        }
    }
}

thread_local! {
    static TRAN_WORKER: RefCell<Tw> = RefCell::new(Tw::default());
}

fn with_worker<R>(f: impl FnOnce(&mut Tw) -> R) -> R {
    TRAN_WORKER.with(|cell| f(&mut cell.borrow_mut()))
}

/// Diagnostic backend override: `ZYM_TRAN_SIMD=off|avx2|avx512|auto`.
fn transient_mode(mode: DcSimdMode) -> DcSimdMode {
    if mode != DcSimdMode::Auto {
        return mode;
    }
    static ENV: std::sync::OnceLock<Option<DcSimdMode>> = std::sync::OnceLock::new();
    let parsed = *ENV.get_or_init(|| {
        match std::env::var("ZYM_TRAN_SIMD").as_deref() {
            Ok("off") | Ok("0") | Ok("scalar") => Some(DcSimdMode::Off),
            Ok("avx2") => Some(DcSimdMode::Avx2),
            Ok("avx512") | Ok("avx-512") => Some(DcSimdMode::Avx512),
            // `auto` and anything unrecognised defer to the C5 auto policy.
            _ => None,
        }
    });
    parsed.unwrap_or(DcSimdMode::Auto)
}

// ----------------------------------------------------------------------
// The compiled plan
// ----------------------------------------------------------------------

/// A compiled nonlinear transient plan.
pub struct NonlinearTransientPlan {
    n: usize,
    n_nodes: usize,
    slots: usize,
    fill: usize,
    config: TransientConfig,
    plan: SparseLuPlan,
    u_off: Vec<u32>,
    u_col: Vec<u32>,
    u_slot: Vec<u32>,
    linear: Vec<LinearStamp>,
    rhs_stamps: Vec<RhsStamp>,
    diag_slots: Vec<usize>,
    matrix: Vec<(u32, u32, u32)>,
    n_coeff: usize,
    caps: Vec<CapacitorPlan>,
    inductors: Vec<InductorPlan>,
    waves: Vec<WaveSource>,
    waveform_snapshot: Vec<Waveform>,
    program: FlatProgram,
    inputs: Vec<TInputRef>,
    n_outs: usize,
    current_stamps: Vec<CurrentStamp>,
    jac_stamps: Vec<JacStamp>,
    n_params: usize,
    param_names: Vec<String>,
    param_symbols: Vec<SymbolId>,
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    native_avx2: Option<std::sync::Arc<zym_jit::NativeKernel>>,
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    native_avx512: Option<std::sync::Arc<zym_jit::NativeKernel>>,
}

impl std::fmt::Debug for NonlinearTransientPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NonlinearTransientPlan")
            .field("unknowns", &self.n)
            .field("slots", &self.slots)
            .field("fill", &self.fill)
            .field("outputs", &self.n_outs)
            .field("params", &self.n_params)
            .field("caps", &self.caps.len())
            .field("inductors", &self.inductors.len())
            .field("waveforms", &self.waves.len())
            .finish()
    }
}

impl NonlinearTransientPlan {
    /// Compiles the merged topology, reactive companion stamps, fused symbolic
    /// Jacobian and symbolic waveforms once.
    pub fn compile(
        netlist: &crate::NonlinearNetlist,
        config: TransientConfig,
    ) -> Result<Self, CircuitError> {
        let n = netlist.net().unknowns();
        if n == 0 {
            return Err(CircuitError::Empty);
        }
        let n_nodes = netlist.net().nodes() as usize - 1;
        let mut pattern: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
        for i in 0..n_nodes {
            pattern[i].insert(i);
        }

        // Waveform sources replace their element's static RHS value.
        let n_elements = netlist.net().elements().len();
        let mut skip_rhs = vec![false; n_elements];
        for &(element, _) in netlist.waveforms() {
            if element >= n_elements {
                return Err(CircuitError::Shape(format!(
                    "waveform attached to missing element {element}"
                )));
            }
            skip_rhs[element] = true;
        }

        let mut linear: Vec<LinearStamp> = Vec::new();
        let mut rhs_stamps: Vec<RhsStamp> = Vec::new();
        let mut reactive_stamps = ReactiveStamps::default();
        {
            let mut add_pattern = |row: usize, col: usize| {
                if row < n && col < n {
                    pattern[row].insert(col);
                }
            };
            compile_linear_stamps(
                netlist,
                &mut linear,
                &mut rhs_stamps,
                Some(&mut reactive_stamps),
                &skip_rhs,
                &mut add_pattern,
            )?;
        }

        // ------------------------------------------------------------------
        // Symbolic Jacobian + waveform fusion
        // ------------------------------------------------------------------
        let arena = netlist.arena();
        let mut outputs: Vec<ExprId> = Vec::new();
        let mut current_stamps: Vec<CurrentStamp> = Vec::new();
        let mut jac_positions: Vec<(u32, u32, u32, bool)> = Vec::new();
        let mut used_nodes: BTreeSet<u32> = BTreeSet::new();
        for device in netlist.devices() {
            let mut pairs: Vec<(SymbolId, ExprId)> = Vec::with_capacity(device.ports.len());
            for &(cp, cn) in &device.ports {
                let expr = if cp == cn {
                    ExprId::ZERO
                } else {
                    let vp = netlist.node_expr(cp);
                    let vn = netlist.node_expr(cn);
                    netlist.sub(vp, vn)
                };
                if cp != GND {
                    used_nodes.insert(cp.0);
                }
                if cn != GND {
                    used_nodes.insert(cn.0);
                }
                pairs.push((netlist.port_symbol(pairs.len()), expr));
            }
            let current =
                zym_rules::simplify_fast(arena, zym_rules::subs(arena, device.current, &pairs));
            let current_idx = outputs.len() as u32;
            outputs.push(current);
            let out_p = netlist.net().node_unknown(device.out_p).map(|u| u as u32);
            let out_n = netlist.net().node_unknown(device.out_n).map(|u| u as u32);
            if let Some(row) = out_p {
                current_stamps.push(CurrentStamp {
                    row,
                    out_idx: current_idx,
                    negate: false,
                });
            }
            if let Some(row) = out_n {
                current_stamps.push(CurrentStamp {
                    row,
                    out_idx: current_idx,
                    negate: true,
                });
            }
            for (j, &(cp, cn)) in device.ports.iter().enumerate() {
                let raw = zym_rules::diff(arena, device.current, netlist.port_symbol(j));
                let raw = zym_rules::simplify_fast(arena, raw);
                let deriv = zym_rules::simplify_fast(arena, zym_rules::subs(arena, raw, &pairs));
                let out_idx = outputs.len() as u32;
                outputs.push(deriv);
                let mut push = |node: Option<u32>, col: NodeId, negate: bool| {
                    if let (Some(row), Some(col_unk)) =
                        (node, netlist.net().node_unknown(col).map(|u| u as u32))
                    {
                        jac_positions.push((out_idx, row, col_unk, negate));
                    }
                };
                push(out_p, cp, false);
                push(out_p, cn, true);
                push(out_n, cp, true);
                push(out_n, cn, false);
            }
        }
        for &(_, row, col, _) in &jac_positions {
            pattern[row as usize].insert(col as usize);
        }

        // Waveform sources: host-evaluated or fused symbolic outputs.
        let mut waves: Vec<WaveSource> = Vec::new();
        let mut waveform_snapshot: Vec<Waveform> = Vec::new();
        let mut time_syms: Vec<SymbolId> = Vec::new();
        for &(element_index, ref waveform) in netlist.waveforms() {
            let element = &netlist.net().elements()[element_index];
            let value = match waveform {
                Waveform::Expr { expr, time_sym } => {
                    if !time_syms.contains(time_sym) {
                        time_syms.push(*time_sym);
                    }
                    let out_idx = outputs.len() as u32;
                    outputs.push(*expr);
                    WaveValue::Expr(out_idx)
                }
                other => {
                    let index = waveform_snapshot.len() as u32;
                    waveform_snapshot.push(other.clone());
                    WaveValue::Host(index)
                }
            };
            let mut rows = [(0u32, 0.0f64); 2];
            let mut n_rows = 0u8;
            match element {
                Element::Vsrc { branch, .. } => {
                    rows[0] = (netlist.net().branch_unknown(*branch) as u32, 1.0);
                    n_rows = 1;
                }
                Element::Isrc { p, n: q, .. } => {
                    if let Some(i) = netlist.net().node_unknown(*p) {
                        rows[n_rows as usize] = (i as u32, 1.0);
                        n_rows += 1;
                    }
                    if let Some(i) = netlist.net().node_unknown(*q) {
                        rows[n_rows as usize] = (i as u32, -1.0);
                        n_rows += 1;
                    }
                }
                _ => {
                    return Err(CircuitError::Unsupported(
                        "waveforms are only supported on Vsrc / Isrc elements".into(),
                    ))
                }
            }
            waves.push(WaveSource {
                value,
                rows,
                n_rows,
            });
        }

        // ------------------------------------------------------------------
        // Input layout: node voltages, parameters, then time symbols.
        // ------------------------------------------------------------------
        let mut input_symbols: Vec<SymbolId> = Vec::new();
        let mut inputs: Vec<TInputRef> = Vec::new();
        let mut seen_syms: HashSet<u32> = HashSet::new();
        let mut param_names = netlist.param_names().to_vec();
        let mut param_symbols = netlist.param_symbols().to_vec();
        let node_sym_prefix = "__zym_dc_v";
        for &node in &used_nodes {
            let sym = netlist.node_symbol(NodeId(node));
            input_symbols.push(sym);
            seen_syms.insert(sym.0);
            if let Some(unknown) = netlist.net().node_unknown(NodeId(node)) {
                inputs.push(TInputRef::Node(unknown as u32));
            }
        }
        for out in &outputs {
            for sym in zym_rules::free_symbols(arena, *out) {
                if seen_syms.contains(&sym.0) {
                    continue;
                }
                let name = arena.symbols.name(sym);
                if let Some(node) = name
                    .strip_prefix(node_sym_prefix)
                    .and_then(|s| s.parse::<u32>().ok())
                {
                    if let Some(unknown) = netlist.net().node_unknown(NodeId(node)) {
                        input_symbols.push(sym);
                        seen_syms.insert(sym.0);
                        inputs.push(TInputRef::Node(unknown as u32));
                    }
                    continue;
                }
                if let Some(k) = time_syms.iter().position(|&t| t.0 == sym.0) {
                    input_symbols.push(sym);
                    seen_syms.insert(sym.0);
                    inputs.push(TInputRef::Time(k as u32));
                    continue;
                }
                let index = match netlist.param_lookup(sym) {
                    Some(index) => index,
                    None => {
                        let index = param_names.len();
                        let name = arena.symbols.name(sym).to_string();
                        param_names.push(name);
                        param_symbols.push(sym);
                        index
                    }
                };
                input_symbols.push(sym);
                seen_syms.insert(sym.0);
                inputs.push(TInputRef::Param(index as u32));
            }
        }

        let program = if outputs.is_empty() {
            FlatProgram::default()
        } else {
            let compiler = zym_jit::Compiler::new(zym_jit::CompileOptions::default());
            let program = compiler
                .compile_multi(arena, &outputs, &input_symbols, &[])
                .map_err(CircuitError::Jit)?;
            if program.n_inputs != inputs.len() || program.n_outputs() != outputs.len() {
                return Err(CircuitError::Shape(
                    "fused transient programme input/output mismatch".into(),
                ));
            }
            program
        };

        #[cfg(all(
            target_arch = "x86_64",
            any(target_os = "linux", target_os = "macos", target_os = "windows")
        ))]
        let (native_avx2, native_avx512) = if outputs.is_empty() {
            (None, None)
        } else {
            let avx2 = zym_jit::NativeKernel::compile_with_isa(
                &program,
                zym_jit::NativeIsa::Avx2,
                zym_jit::NativeMode::Real,
            )
            .ok()
            .flatten()
            .map(std::sync::Arc::new);
            let avx512 = zym_jit::NativeKernel::compile_with_isa(
                &program,
                zym_jit::NativeIsa::Avx512,
                zym_jit::NativeMode::Real,
            )
            .ok()
            .flatten()
            .map(std::sync::Arc::new);
            (avx2, avx512)
        };

        // ------------------------------------------------------------------
        // One ordering + one static factorisation schedule for all corners.
        // ------------------------------------------------------------------
        if pattern.iter().any(|row| row.is_empty()) {
            return Err(CircuitError::Singular);
        }
        let ordering = markowitz_order(&pattern, n);
        if ordering.row_perm.len() != n || ordering.col_perm.len() != n {
            return Err(CircuitError::Singular);
        }
        let plan = compile_with_ordering(&pattern, &ordering).ok_or(CircuitError::Singular)?;
        let slot_of: std::collections::HashMap<(usize, usize), usize> = plan
            .input_map
            .iter()
            .map(|&(r, c, slot)| ((r, c), slot))
            .collect();
        let slot = |r: u32, c: u32| -> Result<u32, CircuitError> {
            slot_of
                .get(&(r as usize, c as usize))
                .copied()
                .map(|s| s as u32)
                .ok_or_else(|| {
                    CircuitError::Shape(format!(
                        "transient stamp ({r}, {c}) outside compiled pattern"
                    ))
                })
        };
        for stamp in &mut linear {
            stamp.slot = slot(stamp.row, stamp.col)?;
        }
        let mut linear_entries = Vec::with_capacity(linear.len());
        for (index, stamp) in linear.iter().enumerate() {
            linear_entries.push((stamp.row, stamp.col, index as u32));
        }
        let jac_stamps: Vec<JacStamp> = jac_positions
            .iter()
            .map(|&(out_idx, row, col, negate)| {
                Ok(JacStamp {
                    out_idx,
                    slot: slot(row, col)?,
                    negate,
                })
            })
            .collect::<Result<_, CircuitError>>()?;
        let diag_slots: Vec<usize> = (0..n_nodes)
            .filter_map(|i| slot_of.get(&(i, i)).copied())
            .collect();
        if diag_slots.len() != n_nodes {
            return Err(CircuitError::Singular);
        }

        // ------------------------------------------------------------------
        // Coefficient table: static linear stamps first, then reactive ones.
        // ------------------------------------------------------------------
        let mut matrix: Vec<(u32, u32, u32)> = linear_entries.clone();
        let mut n_coeff = linear.len();

        let mut caps: Vec<CapacitorPlan> = Vec::with_capacity(reactive_stamps.caps.len());
        for cap in &reactive_stamps.caps {
            let mut terms = [(0u32, 0.0f64, 0u32); 4];
            for t in 0..cap.n_terms as usize {
                let (row, col, sign) = cap.terms[t];
                let coeff = n_coeff as u32;
                n_coeff += 1;
                let s = slot(row, col)?;
                terms[t] = (s, sign, coeff);
                matrix.push((row, col, coeff));
            }
            caps.push(CapacitorPlan {
                p_unk: cap.p_unk,
                n_unk: cap.n_unk,
                terms,
                n_terms: cap.n_terms,
                history: cap.history,
                n_history: cap.n_history,
                value: cap.value,
            });
        }

        let mut inductors: Vec<InductorPlan> = Vec::with_capacity(reactive_stamps.inductors.len());
        for ind in &reactive_stamps.inductors {
            let coeff = n_coeff as u32;
            n_coeff += 1;
            let diag_slot = slot(ind.diag_row, ind.diag_row)?;
            matrix.push((ind.diag_row, ind.diag_row, coeff));
            inductors.push(InductorPlan {
                value: ind.value,
                diag_slot,
                coeff,
                history_row: ind.history_row,
                branch: ind.diag_row,
            });
        }

        let mut u_off = Vec::with_capacity(n + 1);
        let mut u_col = Vec::new();
        let mut u_slot = Vec::new();
        for row in &plan.u_rows {
            u_off.push(u_col.len() as u32);
            for &(c, slot) in row {
                u_col.push(c as u32);
                u_slot.push(slot as u32);
            }
        }
        u_off.push(u_col.len() as u32);

        Ok(Self {
            n,
            n_nodes,
            slots: plan.n_slots,
            fill: plan.fill,
            config,
            u_off,
            u_col,
            u_slot,
            plan,
            linear,
            rhs_stamps,
            diag_slots,
            matrix,
            n_coeff,
            caps,
            inductors,
            waves,
            waveform_snapshot,
            program,
            inputs,
            n_outs: outputs.len(),
            current_stamps,
            jac_stamps,
            n_params: param_names.len(),
            param_names,
            param_symbols,
            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", target_os = "macos", target_os = "windows")
            ))]
            native_avx2,
            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", target_os = "macos", target_os = "windows")
            ))]
            native_avx512,
        })
    }

    // ------------------------------------------------------------------
    // Accessors
    // ------------------------------------------------------------------

    pub fn unknowns(&self) -> usize {
        self.n
    }

    pub fn slots(&self) -> usize {
        self.slots
    }

    pub fn fill(&self) -> usize {
        self.fill
    }

    pub fn param_count(&self) -> usize {
        self.n_params
    }

    pub fn param_names(&self) -> &[String] {
        &self.param_names
    }

    pub fn param_symbols(&self) -> &[SymbolId] {
        &self.param_symbols
    }

    pub fn config(&self) -> &TransientConfig {
        &self.config
    }

    pub fn capacitor_count(&self) -> usize {
        self.caps.len()
    }

    pub fn inductor_count(&self) -> usize {
        self.inductors.len()
    }

    pub fn waveform_count(&self) -> usize {
        self.waves.len()
    }

    pub fn program(&self) -> &FlatProgram {
        &self.program
    }

    pub fn sparse_plan(&self) -> &SparseLuPlan {
        &self.plan
    }

    /// Sorted exact waveform corner times inside `(t_start, t_stop]`.
    pub fn breakpoints(&self, t_start: f64, t_stop: f64) -> Vec<f64> {
        let mut out = Vec::new();
        for wave in &self.waveform_snapshot {
            wave.breakpoints(t_start, t_stop, &mut out);
        }
        out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        out.dedup_by(|a, b| (*a - *b).abs() <= 1e-15 * a.abs().max(1.0));
        out
    }
}

// ----------------------------------------------------------------------
// Evaluation helpers
// ----------------------------------------------------------------------

impl NonlinearTransientPlan {
    fn sched(&self) -> RealSched<'_> {
        RealSched {
            n: self.n,
            pivot_slots: &self.plan.pivot_slots,
            pivot_ops: &self.plan.pivot_ops,
            ops: &self.plan.ops,
            src_slots: &self.plan.src_slots,
            dst_slots: &self.plan.dst_slots,
            u_off: &self.u_off,
            u_col: &self.u_col,
            u_slot: &self.u_slot,
        }
    }

    fn run_jit(&self, kernel: RealKernel, w: usize, b: &mut StepBufs) -> Result<(), CircuitError> {
        #[cfg(not(all(
            target_arch = "x86_64",
            any(target_os = "linux", target_os = "macos", target_os = "windows")
        )))]
        let _ = kernel;
        #[cfg(all(
            target_arch = "x86_64",
            any(target_os = "linux", target_os = "macos", target_os = "windows")
        ))]
        {
            let native = match kernel {
                RealKernel::Avx2 => self.native_avx2.as_deref(),
                RealKernel::Avx512 => self.native_avx512.as_deref(),
                RealKernel::Scalar => None,
            };
            if let Some(native) = native {
                // SAFETY: the worker pointer tables point at exactly `w` f64
                // columns per input/output, and this call owns them.
                unsafe {
                    native.run_real(&b.var_ptrs, &b.out_ptrs, std::ptr::null(), 1);
                }
                return Ok(());
            }
        }
        zym_jit::eval_multi_real_ptrs_into(&self.program, &b.var_ptrs, &[], &b.out_ptrs, w)
            .map_err(CircuitError::Jit)
    }

    fn eval_program_x(
        &self,
        kernel: RealKernel,
        w: usize,
        b: &mut StepBufs,
    ) -> Result<(), CircuitError> {
        if self.n_outs == 0 {
            return Ok(());
        }
        {
            let x = b.x.as_mut_slice();
            let vars = b.vars.as_mut_slice();
            let params = b.params_pad.as_mut_slice();
            let t = b.t;
            for (index, input) in self.inputs.iter().enumerate() {
                match *input {
                    TInputRef::Node(u) => {
                        let src = &x[u as usize * w..u as usize * w + w];
                        vars[index * w..index * w + w].copy_from_slice(src);
                    }
                    TInputRef::Param(p) => {
                        for lane in 0..w {
                            vars[index * w + lane] = params[lane * self.n_params + p as usize];
                        }
                    }
                    TInputRef::Time(k) => {
                        for lane in 0..w {
                            vars[index * w + lane] = t[k as usize];
                        }
                    }
                }
            }
        }
        self.run_jit(kernel, w, b)
    }

    fn resolve(&self, value: LinValue, lane_params: &[f64]) -> f64 {
        match value {
            LinValue::Static(v) => v,
            LinValue::Param { index, inverse } => {
                let v = lane_params[index as usize];
                if inverse {
                    1.0 / v
                } else {
                    v
                }
            }
        }
    }

    /// Stamps the per-corner static matrix, RHS sources and coefficients.
    fn fill_static(
        &self,
        params: &[f64],
        real_lanes: usize,
        w: usize,
        scales: &[CornerScale; 8],
        gmin: f64,
        b: &mut StepBufs,
    ) {
        // Parameter rows, padded to all lanes.
        {
            let pad = b.params_pad.as_mut_slice();
            for lane in 0..w {
                let source = lane.min(real_lanes.saturating_sub(1));
                for p in 0..self.n_params {
                    pad[lane * self.n_params + p] = params[source * self.n_params + p];
                }
            }
        }
        let pad = b.params_pad.as_mut_slice();
        {
            let coeff = b.coeff.as_mut_slice();
            for (index, stamp) in self.linear.iter().enumerate() {
                for lane in 0..w {
                    let row = &pad[lane * self.n_params..(lane + 1) * self.n_params];
                    let value = self.resolve(stamp.value, row);
                    let scale = match stamp.scale {
                        ScaleKind::None => 1.0,
                        ScaleKind::Resistor => 1.0 / scales[lane].r,
                    };
                    coeff[index * w + lane] = stamp.sign * value * scale;
                }
            }
        }
        {
            let lin_static = b.lin_static.as_mut_slice();
            lin_static[..self.slots * w].fill(0.0);
            let coeff = b.coeff.as_mut_slice();
            for (index, stamp) in self.linear.iter().enumerate() {
                let base = stamp.slot as usize * w;
                for lane in 0..w {
                    lin_static[base + lane] += coeff[index * w + lane];
                }
            }
            for &slot in &self.diag_slots {
                let base = slot * w;
                for lane in 0..w {
                    lin_static[base + lane] += gmin;
                }
            }
        }
        {
            let src_base = b.src_base.as_mut_slice();
            src_base[..self.n * w].fill(0.0);
            for stamp in &self.rhs_stamps {
                for lane in 0..w {
                    let value = match stamp.value {
                        RhsValue::Static(v) => v,
                        RhsValue::Param(index) => pad[lane * self.n_params + index as usize],
                    };
                    let row = stamp.row as usize * w;
                    src_base[row + lane] += stamp.sign * value;
                }
            }
        }
    }

    /// Rebuilds the per-step matrix (`lin_static` + reactive terms) and the
    /// reactive coefficient columns.
    fn fill_reactive(&self, a: &Coeffs, w: usize, scales: &[CornerScale; 8], b: &mut StepBufs) {
        {
            let lin_base = b.lin_base.as_mut_slice();
            let lin_static = b.lin_static.as_mut_slice();
            lin_base[..self.slots * w].copy_from_slice(&lin_static[..self.slots * w]);
        }
        if a.is_zero() {
            // DC operating point: capacitors are open, inductors are shorts.
            let cap_hist = b.cap_hist.as_mut_slice();
            cap_hist[..self.caps.len().max(1) * w].fill(0.0);
            let ind_hist = b.ind_hist.as_mut_slice();
            ind_hist[..self.inductors.len().max(1) * w].fill(0.0);
            let coeff = b.coeff.as_mut_slice();
            for cap in &self.caps {
                for t in 0..cap.n_terms as usize {
                    let (_, _, idx) = cap.terms[t];
                    for lane in 0..w {
                        coeff[idx as usize * w + lane] = 0.0;
                    }
                }
            }
            for ind in &self.inductors {
                for lane in 0..w {
                    coeff[ind.coeff as usize * w + lane] = 0.0;
                }
            }
            return;
        }
        {
            let x_prev = b.x_prev.as_mut_slice();
            let x_prev2 = b.x_prev2.as_mut_slice();
            let coeff = b.coeff.as_mut_slice();
            let cap_val = b.cap_val.as_mut_slice();
            let cap_hist = b.cap_hist.as_mut_slice();
            let cap_i = b.cap_i.as_mut_slice();
            let pad = b.params_pad.as_mut_slice();
            for (ci, cap) in self.caps.iter().enumerate() {
                for lane in 0..w {
                    let row = &pad[lane * self.n_params..(lane + 1) * self.n_params];
                    let c = self.resolve(cap.value, row) * scales[lane].c;
                    let v_prev = cap.p_unk.map_or(0.0, |u| x_prev[u as usize * w + lane])
                        - cap.n_unk.map_or(0.0, |u| x_prev[u as usize * w + lane]);
                    let v_prev2 = if a.a2 == 0.0 {
                        0.0
                    } else {
                        cap.p_unk.map_or(0.0, |u| x_prev2[u as usize * w + lane])
                            - cap.n_unk.map_or(0.0, |u| x_prev2[u as usize * w + lane])
                    };
                    let mut hist = c * (a.a1 * v_prev + a.a2 * v_prev2);
                    if a.trap {
                        hist -= cap_i[ci * w + lane];
                    }
                    cap_val[ci * w + lane] = c;
                    cap_hist[ci * w + lane] = hist;
                    let g = a.a0 * c;
                    for t in 0..cap.n_terms as usize {
                        let (slot, sign, idx) = cap.terms[t];
                        let value = sign * g;
                        coeff[idx as usize * w + lane] = value;
                        b.lin_base.as_mut_slice()[slot as usize * w + lane] += value;
                    }
                }
            }
        }
        {
            let x_prev = b.x_prev.as_mut_slice();
            let x_prev2 = b.x_prev2.as_mut_slice();
            let coeff = b.coeff.as_mut_slice();
            let ind_val = b.ind_val.as_mut_slice();
            let ind_hist = b.ind_hist.as_mut_slice();
            let ind_v = b.ind_v.as_mut_slice();
            let pad = b.params_pad.as_mut_slice();
            for (ii, ind) in self.inductors.iter().enumerate() {
                for lane in 0..w {
                    let row = &pad[lane * self.n_params..(lane + 1) * self.n_params];
                    let l = self.resolve(ind.value, row) * scales[lane].l;
                    let i_prev = x_prev[ind.branch as usize * w + lane];
                    let i_prev2 = if a.a2 == 0.0 {
                        0.0
                    } else {
                        x_prev2[ind.branch as usize * w + lane]
                    };
                    let mut hist = l * (a.a1 * i_prev + a.a2 * i_prev2);
                    if a.trap {
                        hist -= ind_v[ii * w + lane];
                    }
                    ind_val[ii * w + lane] = l;
                    ind_hist[ii * w + lane] = hist;
                    let value = -a.a0 * l;
                    coeff[ind.coeff as usize * w + lane] = value;
                    b.lin_base.as_mut_slice()[ind.diag_slot as usize * w + lane] += value;
                }
            }
        }
    }

    /// Fills `src` from the static sources, reactive history and waveforms.
    ///
    /// `outs` must already hold the fused programme evaluation for the current
    /// iterate (symbolic waveform sources are read from there).
    fn fill_src(&self, t: f64, w: usize, b: &mut StepBufs) {
        {
            let src = b.src.as_mut_slice();
            let src_base = b.src_base.as_mut_slice();
            src[..self.n * w].copy_from_slice(&src_base[..self.n * w]);
        }
        {
            let src = b.src.as_mut_slice();
            let cap_hist = b.cap_hist.as_mut_slice();
            for (ci, cap) in self.caps.iter().enumerate() {
                for hi in 0..cap.n_history as usize {
                    let (row, sign) = cap.history[hi];
                    for lane in 0..w {
                        src[row as usize * w + lane] += sign * cap_hist[ci * w + lane];
                    }
                }
            }
            let ind_hist = b.ind_hist.as_mut_slice();
            for (ii, ind) in self.inductors.iter().enumerate() {
                for lane in 0..w {
                    src[ind.history_row as usize * w + lane] += ind_hist[ii * w + lane];
                }
            }
        }
        for wave in &self.waves {
            match wave.value {
                WaveValue::Host(index) => {
                    let value = self.waveform_snapshot[index as usize].eval(t);
                    if value != 0.0 {
                        let src = b.src.as_mut_slice();
                        for ri in 0..wave.n_rows as usize {
                            let (row, sign) = wave.rows[ri];
                            for lane in 0..w {
                                src[row as usize * w + lane] += sign * value;
                            }
                        }
                    }
                }
                WaveValue::Expr(out_idx) => {
                    let outs = b.outs.as_mut_slice();
                    let src = b.src.as_mut_slice();
                    for ri in 0..wave.n_rows as usize {
                        let (row, sign) = wave.rows[ri];
                        for lane in 0..w {
                            src[row as usize * w + lane] +=
                                sign * outs[out_idx as usize * w + lane];
                        }
                    }
                }
            }
        }
    }

    /// Runs the lockstep Newton loop on the current `lin_base` / `src`.
    fn newton(
        &self,
        kernel: RealKernel,
        w: usize,
        real_lanes: usize,
        cfg: &TransientConfig,
        gmin: f64,
        reuse_first: bool,
        b: &mut StepBufs,
    ) -> Result<NewtonStats, CircuitError> {
        let mut outcome = NewtonStats {
            converged: 0,
            iters: [0; 8],
            residuals: [f64::INFINITY; 8],
        };
        if real_lanes == 0 {
            return Ok(outcome);
        }
        let mut active: u32 = ((1u32 << real_lanes) - 1) & 0xFF;
        let mut iter = 0usize;
        let mut bad: u32 = 0;
        let tol_v = cfg.abs_tol_v;
        let rel_v = cfg.rel_tol_v;
        let tol_i = cfg.abs_tol_i;
        let step_cap = cfg.max_step_v;
        while iter < cfg.max_newton_iters && active != 0 {
            iter += 1;
            if !(iter == 1 && reuse_first) {
                self.eval_program_x(kernel, w, b)?;
            }
            {
                let vals = b.vals.as_mut_slice();
                let lin_base = b.lin_base.as_mut_slice();
                vals[..self.slots * w].copy_from_slice(&lin_base[..self.slots * w]);
            }
            {
                let outs = b.outs.as_mut_slice();
                let vals = b.vals.as_mut_slice();
                dc_simd::stamp_jacobian(kernel, &self.jac_stamps, outs, vals, w);
            }
            let mut lane_res = [0.0f64; 8];
            {
                let r = b.r.as_mut_slice();
                r[..self.n * w].fill(0.0);
                let x = b.x.as_mut_slice();
                let coeff = b.coeff.as_mut_slice();
                let outs = b.outs.as_mut_slice();
                dc_simd::residual(
                    kernel,
                    &self.matrix,
                    coeff,
                    x,
                    r,
                    &self.current_stamps,
                    outs,
                    gmin,
                    self.n_nodes,
                    w,
                );
                let src = b.src.as_mut_slice();
                for row in 0..self.n {
                    for lane in 0..w {
                        r[row * w + lane] -= src[row * w + lane];
                    }
                }
                for lane in 0..real_lanes {
                    let mut max = 0.0f64;
                    for row in 0..self.n {
                        max = max.max(r[row * w + lane].abs());
                    }
                    lane_res[lane] = max;
                }
            }
            {
                let r = b.r.as_mut_slice();
                let rhs = b.rhs.as_mut_slice();
                dc_simd::permute_rhs(kernel, &self.plan.row_perm, r, rhs, w);
            }
            {
                let vals = b.vals.as_mut_slice();
                let rhs = b.rhs.as_mut_slice();
                let x_perm = b.x_perm.as_mut_slice();
                let inv = b.inv.as_mut_slice();
                let bad_mask = dc_simd::solve_block(kernel, &self.sched(), vals, rhs, x_perm, inv);
                if bad_mask != 0 {
                    let newly_bad = bad_mask & active;
                    bad |= newly_bad;
                    active &= !newly_bad;
                }
            }
            {
                let dx = b.r.as_mut_slice();
                let x_perm = b.x_perm.as_mut_slice();
                for (k, &col) in self.plan.col_perm.iter().enumerate() {
                    for lane in 0..w {
                        dx[col * w + lane] = x_perm[k * w + lane];
                    }
                }
                let x = b.x.as_mut_slice();
                for lane in 0..real_lanes {
                    let bit = 1u32 << lane;
                    if active & bit == 0 {
                        continue;
                    }
                    let mut xmax = 0.0f64;
                    let mut step = 0.0f64;
                    for node in 0..self.n_nodes {
                        xmax = xmax.max(x[node * w + lane].abs());
                        step = step.max(dx[node * w + lane].abs());
                    }
                    let converged = step <= tol_v + rel_v * xmax && lane_res[lane] <= tol_i;
                    if converged {
                        outcome.converged |= bit;
                        outcome.iters[lane] = iter;
                        outcome.residuals[lane] = lane_res[lane];
                        active &= !bit;
                    } else if !step.is_finite() {
                        active &= !bit;
                        outcome.iters[lane] = iter;
                        outcome.residuals[lane] = f64::INFINITY;
                        bad |= bit;
                    } else {
                        for node in 0..self.n_nodes {
                            let d = dx[node * w + lane].clamp(-step_cap, step_cap);
                            x[node * w + lane] += d;
                        }
                        for i in self.n_nodes..self.n {
                            x[i * w + lane] += dx[i * w + lane];
                        }
                    }
                }
            }
        }
        for lane in 0..real_lanes {
            let bit = 1u32 << lane;
            if outcome.residuals[lane].is_infinite() {
                outcome.residuals[lane] = f64::NAN;
            }
            if active & bit != 0 {
                outcome.iters[lane] = iter.max(1);
            }
            if bad & bit != 0 {
                outcome.converged &= !bit;
            }
        }
        Ok(outcome)
    }

    /// Updates the trapezoidal previous capacitor-current / inductor-voltage
    /// state after a converged step.
    fn update_aux(&self, a: &Coeffs, w: usize, lanes: u32, b: &mut StepBufs) {
        if a.is_zero() {
            return;
        }
        let x = b.x.as_mut_slice();
        let cap_val = b.cap_val.as_mut_slice();
        let cap_hist = b.cap_hist.as_mut_slice();
        let cap_i = b.cap_i.as_mut_slice();
        for (ci, cap) in self.caps.iter().enumerate() {
            for lane in 0..8 {
                if lanes & (1 << lane) == 0 {
                    continue;
                }
                let v = cap.p_unk.map_or(0.0, |u| x[u as usize * w + lane])
                    - cap.n_unk.map_or(0.0, |u| x[u as usize * w + lane]);
                cap_i[ci * w + lane] = a.a0 * cap_val[ci * w + lane] * v + cap_hist[ci * w + lane];
            }
        }
        let ind_val = b.ind_val.as_mut_slice();
        let ind_hist = b.ind_hist.as_mut_slice();
        let ind_v = b.ind_v.as_mut_slice();
        for (ii, ind) in self.inductors.iter().enumerate() {
            for lane in 0..8 {
                if lanes & (1 << lane) == 0 {
                    continue;
                }
                let i = x[ind.branch as usize * w + lane];
                ind_v[ii * w + lane] = a.a0 * ind_val[ii * w + lane] * i + ind_hist[ii * w + lane];
            }
        }
    }
}

// ----------------------------------------------------------------------
// Fixed-step lockstep batch engine
// ----------------------------------------------------------------------

impl NonlinearTransientPlan {
    fn ensure_bufs(&self, w: usize, b: &mut StepBufs) {
        b.ensure(
            self.slots,
            self.n,
            self.n_coeff,
            self.inputs.len(),
            self.n_outs,
            self.n_params,
            self.caps.len(),
            self.inductors.len(),
            w,
        );
    }

    fn zero_state(&self, w: usize, b: &mut StepBufs) {
        b.x.as_mut_slice()[..self.n * w].fill(0.0);
        b.x_prev.as_mut_slice()[..self.n * w].fill(0.0);
        b.x_prev2.as_mut_slice()[..self.n * w].fill(0.0);
        b.x_prev3.as_mut_slice()[..self.n * w].fill(0.0);
        b.cap_i.as_mut_slice()[..self.caps.len().max(1) * w].fill(0.0);
        b.ind_v.as_mut_slice()[..self.inductors.len().max(1) * w].fill(0.0);
    }

    /// Solves the `t = 0` operating point with the reactive elements removed.
    fn dc_initial(
        &self,
        kernel: RealKernel,
        w: usize,
        real_lanes: usize,
        params: &[f64],
        scales: &[CornerScale; 8],
        cfg: &TransientConfig,
        b: &mut StepBufs,
    ) -> Result<NewtonStats, CircuitError> {
        self.fill_static(params, real_lanes, w, scales, cfg.gmin, b);
        b.x.as_mut_slice()[..self.n * w].fill(0.0);
        self.zero_state(w, b);
        b.t = [0.0; 8];
        let a = Coeffs::default();
        self.fill_reactive(&a, w, scales, b);
        self.eval_program_x(kernel, w, b)?;
        self.fill_src(0.0, w, b);
        self.newton(kernel, w, real_lanes, cfg, cfg.gmin, true, b)
    }

    /// Scalar `gmin` continuation rescue for one failed DC initial lane.
    fn dc_init_lane(
        &self,
        params: &[f64],
        scale: CornerScale,
        cfg: &TransientConfig,
        sc: &mut StepBufs,
    ) -> Result<(bool, usize, f64), CircuitError> {
        self.ensure_bufs(1, sc);
        let scales = [scale; 8];
        sc.x.as_mut_slice()[..self.n].fill(0.0);
        self.zero_state(1, sc);
        let mut iters = 0usize;
        let mut residual = f64::INFINITY;
        let mut ok = false;
        for &g in &[1e-3, 1e-6, 1e-9, cfg.gmin.max(1e-15)] {
            self.fill_static(params, 1, 1, &scales, g, sc);
            let a = Coeffs::default();
            self.fill_reactive(&a, 1, &scales, sc);
            sc.t = [0.0; 8];
            self.eval_program_x(RealKernel::Scalar, 1, sc)?;
            self.fill_src(0.0, 1, sc);
            let stats = self.newton(RealKernel::Scalar, 1, 1, cfg, g, true, sc)?;
            iters += stats.iters[0];
            residual = stats.residuals[0];
            ok = stats.converged & 1 != 0;
        }
        Ok((ok, iters, residual))
    }

    /// Re-integrates one failed lane with `4` substeps of `h / 4`.
    ///
    /// The lane's persistent state is gathered into the scalar scratch block,
    /// advanced, and scattered back. Returns the Newton iteration count on
    /// success and `None` when even the sub-stepped solve fails to converge.
    #[allow(clippy::too_many_arguments)]
    fn rescue_lane(
        &self,
        params: &[f64],
        scale: CornerScale,
        t: f64,
        h: f64,
        first_order: usize,
        cfg: &TransientConfig,
        lane: usize,
        w: usize,
        b: &mut StepBufs,
        sc: &mut StepBufs,
    ) -> Result<Option<usize>, CircuitError> {
        self.ensure_bufs(1, sc);
        for i in 0..self.n {
            sc.x_prev.as_mut_slice()[i] = b.x_prev.as_mut_slice()[i * w + lane];
            sc.x_prev2.as_mut_slice()[i] = b.x_prev2.as_mut_slice()[i * w + lane];
        }
        for ci in 0..self.caps.len() {
            sc.cap_i.as_mut_slice()[ci] = b.cap_i.as_mut_slice()[ci * w + lane];
        }
        for ii in 0..self.inductors.len() {
            sc.ind_v.as_mut_slice()[ii] = b.ind_v.as_mut_slice()[ii * w + lane];
        }
        let scales = [scale; 8];
        self.fill_static(params, 1, 1, &scales, cfg.gmin, sc);

        const SUBSTEPS: usize = 4;
        let h_sub = h / SUBSTEPS as f64;
        let mut total_iters = 0usize;
        for sub in 0..SUBSTEPS {
            let order = if sub == 0 {
                first_order
            } else {
                cfg.method.target_order()
            };
            let h_prev = if sub == 0 { h } else { h_sub };
            let a = Coeffs::for_step(cfg.method, order, h_sub, h_prev);
            {
                let x_prev = sc.x_prev.as_mut_slice();
                let x_prev2 = sc.x_prev2.as_mut_slice();
                let x = sc.x.as_mut_slice();
                if sub == 0 {
                    x[..self.n].copy_from_slice(&x_prev[..self.n]);
                } else {
                    for i in 0..self.n {
                        x[i] = 2.0 * x_prev[i] - x_prev2[i];
                    }
                }
            }
            let t_sub = t - h + (sub + 1) as f64 * h_sub;
            sc.t = [t_sub; 8];
            self.fill_reactive(&a, 1, &scales, sc);
            self.eval_program_x(RealKernel::Scalar, 1, sc)?;
            self.fill_src(t_sub, 1, sc);
            let stats = self.newton(RealKernel::Scalar, 1, 1, cfg, cfg.gmin, true, sc)?;
            total_iters += stats.iters[0];
            if stats.converged & 1 == 0 {
                return Ok(None);
            }
            self.update_aux(&a, 1, 1, sc);
            {
                let x_prev = sc.x_prev.as_mut_slice();
                let x_prev2 = sc.x_prev2.as_mut_slice();
                let x = sc.x.as_mut_slice();
                for i in 0..self.n {
                    x_prev2[i] = x_prev[i];
                    x_prev[i] = x[i];
                }
            }
        }
        let x_prev = sc.x_prev.as_mut_slice();
        let x_prev2 = sc.x_prev2.as_mut_slice();
        let x = sc.x.as_mut_slice();
        let cap_i = sc.cap_i.as_mut_slice();
        let ind_v = sc.ind_v.as_mut_slice();
        for i in 0..self.n {
            b.x.as_mut_slice()[i * w + lane] = x[i];
            b.x_prev.as_mut_slice()[i * w + lane] = x_prev[i];
            b.x_prev2.as_mut_slice()[i * w + lane] = x_prev2[i];
        }
        for ci in 0..self.caps.len() {
            b.cap_i.as_mut_slice()[ci * w + lane] = cap_i[ci];
        }
        for ii in 0..self.inductors.len() {
            b.ind_v.as_mut_slice()[ii * w + lane] = ind_v[ii];
        }
        Ok(Some(total_iters))
    }

    /// Runs one `w`-corner block of the fixed-step batch integrator.
    #[allow(clippy::too_many_arguments)]
    fn run_fixed_block(
        &self,
        kernel: RealKernel,
        w: usize,
        params: &[f64],
        real: usize,
        scales: &[CornerScale; 8],
        case0: usize,
        ic: FixedIc<'_>,
        h: f64,
        n_steps: usize,
        probes: &[usize],
        out: &mut [f64],
        stats: &BlockOut,
    ) -> Result<(), CircuitError> {
        let cfg = &self.config;
        let stride = n_steps + 1;
        with_worker(|tw| {
            let Tw { block, scalar } = tw;
            self.ensure_bufs(w, block);
            self.fill_static(params, real, w, scales, cfg.gmin, block);

            let all_lanes: u32 = (1u32 << real) - 1;
            let mut lane_ok: u32 = all_lanes;
            let mut fallbacks = 0usize;

            match ic {
                FixedIc::Zero => self.zero_state(w, block),
                FixedIc::ExplicitCommon(_) | FixedIc::ExplicitCorners(_) => {
                    self.zero_state(w, block);
                    for lane in 0..real {
                        for i in 0..self.n {
                            let value = match ic {
                                FixedIc::ExplicitCommon(v) => v[i],
                                FixedIc::ExplicitCorners(v) => v[(case0 + lane) * self.n + i],
                                _ => 0.0,
                            };
                            block.x_prev.as_mut_slice()[i * w + lane] = value;
                            block.x_prev2.as_mut_slice()[i * w + lane] = value;
                        }
                    }
                }
                FixedIc::DcOp => {
                    let init = self.dc_initial(kernel, w, real, params, scales, cfg, block)?;
                    let mut failed = (!init.converged) & all_lanes;
                    if failed != 0 {
                        for lane in 0..real {
                            let bit = 1u32 << lane;
                            if failed & bit == 0 {
                                continue;
                            }
                            let row = &params[lane * self.n_params..(lane + 1) * self.n_params];
                            let (ok, iters, _) =
                                self.dc_init_lane(row, scales[lane], cfg, scalar)?;
                            stats.total_iters.fetch_add(iters as u64, Ordering::Relaxed);
                            if ok {
                                failed &= !bit;
                                fallbacks += 1;
                                for i in 0..self.n {
                                    block.x.as_mut_slice()[i * w + lane] =
                                        scalar.x.as_mut_slice()[i];
                                }
                            }
                        }
                    }
                    if failed != 0 {
                        lane_ok &= !failed;
                    }
                    let x = block.x.as_mut_slice();
                    let x_prev = block.x_prev.as_mut_slice();
                    let x_prev2 = block.x_prev2.as_mut_slice();
                    for lane in 0..real {
                        for i in 0..self.n {
                            x_prev[i * w + lane] = x[i * w + lane];
                            x_prev2[i * w + lane] = x[i * w + lane];
                        }
                    }
                }
            }

            let mut total_iters = 0u64;
            let mut max_res = 0.0f64;
            let target = cfg.method.target_order();

            record_probes(out, 0, probes, stride, 0, block, w, real);
            for step in 1..=n_steps {
                let order = if step == 1 { 1 } else { target };
                let a = Coeffs::for_step(cfg.method, order, h, h);
                let t = step as f64 * h;
                {
                    let x = block.x.as_mut_slice();
                    let x_prev = block.x_prev.as_mut_slice();
                    let x_prev2 = block.x_prev2.as_mut_slice();
                    if step == 1 {
                        x[..self.n * w].copy_from_slice(&x_prev[..self.n * w]);
                    } else {
                        for i in 0..self.n * w {
                            x[i] = 2.0 * x_prev[i] - x_prev2[i];
                        }
                    }
                }
                block.t = [t; 8];
                self.fill_reactive(&a, w, scales, block);
                self.eval_program_x(kernel, w, block)?;
                self.fill_src(t, w, block);
                let result = self.newton(kernel, w, real, cfg, cfg.gmin, true, block)?;
                total_iters += result.iters[..real].iter().sum::<usize>() as u64;
                for lane in 0..real {
                    let residual = result.residuals[lane];
                    if residual.is_finite() {
                        max_res = max_res.max(residual);
                    }
                }

                let mut failed = (!result.converged) & all_lanes;
                let mut rescued = 0u32;
                if failed != 0 {
                    for lane in 0..real {
                        let bit = 1u32 << lane;
                        if failed & bit == 0 {
                            continue;
                        }
                        let row = &params[lane * self.n_params..(lane + 1) * self.n_params];
                        match self.rescue_lane(
                            row,
                            scales[lane],
                            t,
                            h,
                            order,
                            cfg,
                            lane,
                            w,
                            block,
                            scalar,
                        )? {
                            Some(iters) => {
                                total_iters += iters as u64;
                                rescued |= bit;
                                fallbacks += 1;
                                failed &= !bit;
                            }
                            None => {
                                // Freeze at the last accepted state; the corner
                                // is reported as failed but never emits NaN.
                                for i in 0..self.n {
                                    block.x.as_mut_slice()[i * w + lane] =
                                        block.x_prev.as_mut_slice()[i * w + lane];
                                }
                                lane_ok &= !bit;
                            }
                        }
                    }
                }
                self.update_aux(&a, w, all_lanes & !rescued, block);
                {
                    let x = block.x.as_mut_slice();
                    let x_prev = block.x_prev.as_mut_slice();
                    let x_prev2 = block.x_prev2.as_mut_slice();
                    for lane in 0..real {
                        if rescued & (1u32 << lane) != 0 {
                            continue;
                        }
                        for i in 0..self.n {
                            x_prev2[i * w + lane] = x_prev[i * w + lane];
                            x_prev[i * w + lane] = x[i * w + lane];
                        }
                    }
                }
                record_probes(out, 0, probes, stride, step, block, w, real);
            }

            stats.total_iters.fetch_add(total_iters, Ordering::Relaxed);
            stats.fallback_steps.fetch_add(fallbacks, Ordering::Relaxed);
            stats
                .max_residual_bits
                .fetch_max(max_res.to_bits(), Ordering::Relaxed);
            stats
                .converged
                .fetch_add(lane_ok.count_ones() as usize, Ordering::Relaxed);
            stats.failed.fetch_add(
                (all_lanes & !lane_ok).count_ones() as usize,
                Ordering::Relaxed,
            );
            stats.nan_count.fetch_add(
                out.iter().filter(|v| !v.is_finite()).count(),
                Ordering::Relaxed,
            );
            Ok(())
        })
    }

    /// Lockstep fixed-step multi-corner integration into a caller-owned flat
    /// waveform buffer.
    ///
    /// The output layout is
    /// `out[corner * n_probes * (n_steps + 1) + probe * (n_steps + 1) + step]`
    /// with `step = 0` holding the initial condition. This entry point performs
    /// **no heap allocation** after the thread-local scratch has been warmed up.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_fixed_step_into(
        &self,
        corners: &[f64],
        n_corners: usize,
        scales: Option<&[CornerScale]>,
        t_stop: f64,
        n_steps: usize,
        probe_unknowns: &[usize],
        out: &mut [f64],
        mode: DcSimdMode,
    ) -> Result<TransientBatchResult, CircuitError> {
        let cfg = &self.config;
        if corners.len() < n_corners * self.n_params {
            return Err(CircuitError::Shape(format!(
                "expected {} corner parameter values, got {}",
                n_corners * self.n_params,
                corners.len()
            )));
        }
        if let Some(scales) = scales {
            if scales.len() < n_corners {
                return Err(CircuitError::Shape("corner scale list is too short".into()));
            }
        }
        if !(t_stop.is_finite() && t_stop > 0.0) || n_steps == 0 {
            return Err(CircuitError::Shape(
                "transient stop time and step count must be positive".into(),
            ));
        }
        for &probe in probe_unknowns {
            if probe >= self.n {
                return Err(CircuitError::Shape(format!(
                    "probe unknown {probe} out of range ({} unknowns)",
                    self.n
                )));
            }
        }
        let n_probes = probe_unknowns.len();
        let stride = n_steps + 1;
        let needed = n_corners * n_probes * stride;
        if out.len() < needed {
            return Err(CircuitError::Shape(format!(
                "transient output buffer needs {needed} values, got {}",
                out.len()
            )));
        }

        let ic = match &cfg.ic {
            InitialCondition::Zero => FixedIc::Zero,
            InitialCondition::DcOp => FixedIc::DcOp,
            InitialCondition::Explicit(values) => {
                if values.len() == self.n {
                    FixedIc::ExplicitCommon(values)
                } else if values.len() == n_corners * self.n {
                    FixedIc::ExplicitCorners(values)
                } else {
                    return Err(CircuitError::Shape(format!(
                        "explicit initial condition needs {} or {} values, got {}",
                        self.n,
                        n_corners * self.n,
                        values.len()
                    )));
                }
            }
        };

        let mode = transient_mode(mode);
        let kernel = mode.kernel();
        let w = kernel.width();
        let h = t_stop / n_steps as f64;
        let n_blocks = n_corners.div_ceil(w);
        let stats = BlockOut::new();
        let parallel = n_blocks > 1 && n_corners >= 2 * w && !cfg!(target_arch = "wasm32");

        if parallel {
            let out_ptr = SendPtr(out.as_mut_ptr());
            let failure: std::sync::Mutex<Option<CircuitError>> = std::sync::Mutex::new(None);
            let this = self;
            let scales_ref = scales;
            let probes_ref = probe_unknowns;
            let stats_ref = &stats;
            let corners_ref = corners;
            zym_core::for_each(n_blocks, |block| {
                if failure.lock().map(|f| f.is_some()).unwrap_or(true) {
                    return;
                }
                let case0 = block * w;
                let real = (n_corners - case0).min(w);
                let mut scale_lanes = [CornerScale::default(); 8];
                for lane in 0..w {
                    scale_lanes[lane] = match scales_ref {
                        Some(list) => list[(case0 + lane).min(n_corners - 1)],
                        None => CornerScale::default(),
                    };
                }
                let params = &corners_ref[case0 * this.n_params..(case0 + real) * this.n_params];
                let out_slice = unsafe {
                    std::slice::from_raw_parts_mut(
                        out_ptr.offset(case0 * n_probes * stride),
                        real * n_probes * stride,
                    )
                };
                if let Err(error) = this.run_fixed_block(
                    kernel,
                    w,
                    params,
                    real,
                    &scale_lanes,
                    case0,
                    ic,
                    h,
                    n_steps,
                    probes_ref,
                    out_slice,
                    stats_ref,
                ) {
                    if let Ok(mut slot) = failure.lock() {
                        slot.get_or_insert(error);
                    }
                }
            });
            if let Some(error) = failure.into_inner().unwrap_or(None) {
                return Err(error);
            }
        } else {
            for block in 0..n_blocks {
                let case0 = block * w;
                let real = (n_corners - case0).min(w);
                let mut scale_lanes = [CornerScale::default(); 8];
                for lane in 0..w {
                    scale_lanes[lane] = match scales {
                        Some(list) => list[(case0 + lane).min(n_corners - 1)],
                        None => CornerScale::default(),
                    };
                }
                let params = &corners[case0 * self.n_params..(case0 + real) * self.n_params];
                let offset = case0 * n_probes * stride;
                self.run_fixed_block(
                    kernel,
                    w,
                    params,
                    real,
                    &scale_lanes,
                    case0,
                    ic,
                    h,
                    n_steps,
                    probe_unknowns,
                    &mut out[offset..offset + real * n_probes * stride],
                    &stats,
                )?;
            }
        }

        let converged = stats.converged.load(Ordering::Relaxed);
        let failed = stats.failed.load(Ordering::Relaxed);
        let total = stats.total_iters.load(Ordering::Relaxed);
        let denom = (n_corners * n_steps).max(1) as f64;
        Ok(TransientBatchResult {
            corners: n_corners,
            steps: n_steps,
            blocks: n_blocks,
            converged,
            failed,
            fallback_steps: stats.fallback_steps.load(Ordering::Relaxed),
            nan_count: stats.nan_count.load(Ordering::Relaxed),
            total_newton_iters: total,
            avg_newton_iters: total as f64 / denom,
            max_residual: f64::from_bits(stats.max_residual_bits.load(Ordering::Relaxed)),
        })
    }

    /// Allocating fixed-step batch solve returning the full waveform buffer.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_fixed_step(
        &self,
        corners: &[f64],
        n_corners: usize,
        scales: Option<&[CornerScale]>,
        t_stop: f64,
        n_steps: usize,
        probe_unknowns: &[usize],
        mode: DcSimdMode,
    ) -> Result<(Vec<f64>, TransientBatchResult), CircuitError> {
        let mut out = vec![0.0f64; n_corners * probe_unknowns.len() * (n_steps + 1)];
        let stats = self.solve_fixed_step_into(
            corners,
            n_corners,
            scales,
            t_stop,
            n_steps,
            probe_unknowns,
            &mut out,
            mode,
        )?;
        Ok((out, stats))
    }
}

// ----------------------------------------------------------------------
// Adaptive LTE engine
// ----------------------------------------------------------------------

impl NonlinearTransientPlan {
    #[allow(clippy::too_many_arguments)]
    fn predict(
        &self,
        h: f64,
        t_now: f64,
        t_prev: f64,
        t_prev2: f64,
        accepted: usize,
        b: &mut StepBufs,
    ) {
        let n = self.n;
        let x_prev = b.x_prev.as_mut_slice();
        let x_prev2 = b.x_prev2.as_mut_slice();
        let x_prev3 = b.x_prev3.as_mut_slice();
        b.pred.as_mut_slice()[..n].copy_from_slice(&x_prev[..n]);
        if accepted == 0 {
            b.x.as_mut_slice()[..n].copy_from_slice(&x_prev[..n]);
            return;
        }
        let h1 = (t_now - t_prev).max(1e-300);
        let h2 = if accepted >= 2 {
            (t_prev - t_prev2).max(1e-300)
        } else {
            h1
        };
        let pred = b.pred.as_mut_slice();
        for i in 0..n {
            let f1 = (x_prev[i] - x_prev2[i]) / h1;
            if accepted >= 2 {
                let f2 = (x_prev2[i] - x_prev3[i]) / h2;
                let f12 = (f1 - f2) / (h1 + h2);
                pred[i] = x_prev[i] + h * f1 + h * (h + h1) * f12;
            } else {
                pred[i] = x_prev[i] + h * f1;
            }
        }
        b.x.as_mut_slice()[..n].copy_from_slice(&pred[..n]);
    }

    /// Scale-invariant LTE measure over the *energy-storage* variables only.
    ///
    /// Restricting the check to capacitor voltages and inductor currents is
    /// what SPICE does: node voltages pinned by ideal sources and algebraic
    /// branch currents carry no integration error, and counting them would
    /// reject every step whose source jumps at a discontinuity.
    fn scaled_lte(
        &self,
        method: TransientMethod,
        order: usize,
        h: f64,
        h_prev: f64,
        h_prev2: f64,
        cfg: &TransientConfig,
        b: &mut StepBufs,
    ) -> f64 {
        let x = b.x.as_mut_slice();
        let x_prev = b.x_prev.as_mut_slice();
        let pred = b.pred.as_mut_slice();
        let mut worst = 0.0f64;
        let lte_factor = if order <= 1 {
            0.5
        } else if method == TransientMethod::Trapezoidal {
            1.0 / 12.0
        } else {
            let denom = (h + h_prev) * (h + h_prev + h_prev2);
            if denom > 0.0 {
                h * h / denom
            } else {
                0.5
            }
        };
        let mut consider = |value: f64, previous: f64, predicted: f64| {
            let diff = (value - predicted).abs();
            let scale = cfg.lte_abs_tol + cfg.lte_rel_tol * value.abs().max(previous.abs());
            let error = lte_factor * diff / scale.max(1e-300);
            if error > worst {
                worst = error;
            }
        };
        for cap in &self.caps {
            let value =
                cap.p_unk.map_or(0.0, |u| x[u as usize]) - cap.n_unk.map_or(0.0, |u| x[u as usize]);
            let previous = cap.p_unk.map_or(0.0, |u| x_prev[u as usize])
                - cap.n_unk.map_or(0.0, |u| x_prev[u as usize]);
            let predicted = cap.p_unk.map_or(0.0, |u| pred[u as usize])
                - cap.n_unk.map_or(0.0, |u| pred[u as usize]);
            consider(value, previous, predicted);
        }
        for ind in &self.inductors {
            let branch = ind.branch as usize;
            consider(x[branch], x_prev[branch], pred[branch]);
        }
        drop(consider);
        worst
    }

    /// Runs one scalar variable-step integration and returns the accepted
    /// trajectory.
    fn integrate_adaptive(
        &self,
        params: &[f64],
        scale: CornerScale,
        t_stop: f64,
        probes: &[usize],
    ) -> Result<AdaptiveTransientResult, CircuitError> {
        let cfg = self.config.clone();
        let n = self.n;
        let bp = self.breakpoints(0.0, t_stop);
        let mut h_max = if cfg.h_max > 0.0 {
            cfg.h_max
        } else {
            t_stop / 50.0
        };
        // Resolve the fastest excitation with at least 20 steps per period so
        // the LTE controller cannot alias a smooth state over a fast forcing.
        for wave in &self.waveform_snapshot {
            if let Waveform::Sine { freq_hz, .. } = wave {
                if *freq_hz > 0.0 {
                    h_max = h_max.min(0.05 / *freq_hz);
                }
            }
        }
        let h_max = h_max.max(cfg.h_min.max(f64::MIN_POSITIVE));
        let h_min = cfg.h_min.max(f64::MIN_POSITIVE);

        let (times, probe_values, accepted, rejected, total_iters) = with_worker(|tw| {
            let b = &mut tw.scalar;
            self.ensure_bufs(1, b);
            let scales = [scale; 8];
            self.fill_static(params, 1, 1, &scales, cfg.gmin, b);

            match &cfg.ic {
                InitialCondition::Zero => {
                    b.x.as_mut_slice()[..n].fill(0.0);
                    self.zero_state(1, b);
                }
                InitialCondition::Explicit(values) => {
                    if values.len() < n {
                        return Err(CircuitError::Shape(format!(
                            "explicit initial condition needs {n} values, got {}",
                            values.len()
                        )));
                    }
                    self.zero_state(1, b);
                    b.x.as_mut_slice()[..n].copy_from_slice(&values[..n]);
                    b.x_prev.as_mut_slice()[..n].copy_from_slice(&values[..n]);
                    b.x_prev2.as_mut_slice()[..n].copy_from_slice(&values[..n]);
                    b.x_prev3.as_mut_slice()[..n].copy_from_slice(&values[..n]);
                }
                InitialCondition::DcOp => {
                    let init =
                        self.dc_initial(RealKernel::Scalar, 1, 1, params, &scales, &cfg, b)?;
                    if init.converged & 1 == 0 {
                        let (ok, _, _) = self.dc_init_lane(params, scale, &cfg, b)?;
                        if !ok {
                            return Err(CircuitError::Unsupported(
                                "transient DC operating point did not converge".into(),
                            ));
                        }
                    }
                    let x = b.x.as_mut_slice();
                    let x_prev = b.x_prev.as_mut_slice();
                    let x_prev2 = b.x_prev2.as_mut_slice();
                    let x_prev3 = b.x_prev3.as_mut_slice();
                    x_prev[..n].copy_from_slice(&x[..n]);
                    x_prev2[..n].copy_from_slice(&x[..n]);
                    x_prev3[..n].copy_from_slice(&x[..n]);
                }
            }

            let mut times: Vec<f64> = Vec::new();
            let mut probe_values: Vec<Vec<f64>> = vec![Vec::new(); probes.len()];
            times.push(0.0);
            for (pi, &probe) in probes.iter().enumerate() {
                probe_values[pi].push(b.x_prev.as_mut_slice()[probe]);
            }

            let mut t = 0.0f64;
            let mut t_prev = 0.0f64;
            let mut t_prev2 = 0.0f64;
            let mut h = if cfg.h_init > 0.0 {
                cfg.h_init
            } else {
                t_stop / 1000.0
            };
            let mut h_prev = h;
            let mut h_prev2 = h;
            let mut accepted = 0usize;
            let mut rejected = 0usize;
            let mut total_iters = 0u64;
            let mut bp_idx = 0usize;
            let target = cfg.method.target_order();

            let max_attempts = cfg.max_steps.saturating_mul(4).saturating_add(10_000);
            let mut attempts = 0usize;
            while t < t_stop {
                attempts += 1;
                if attempts > max_attempts {
                    return Err(CircuitError::CapacityExceeded);
                }
                while bp_idx < bp.len() && bp[bp_idx] <= t + h_min {
                    bp_idx += 1;
                }
                let mut h_try = h.min(h_max).min(t_stop - t);
                if bp_idx < bp.len() {
                    let gap = bp[bp_idx] - t;
                    // Snapping to a corner closer than `h_min` is equivalent
                    // to skipping it; never hand the stepper a sub-h_min step.
                    if gap >= h_min && gap < h_try {
                        h_try = gap;
                    }
                }
                if h_try <= 0.0 {
                    break;
                }
                if h_try < h_min && t_stop - t > h_min {
                    return Err(CircuitError::Unsupported(format!(
                        "transient step size {h_try:e} fell below h_min {h_min:e}"
                    )));
                }
                let order = if accepted == 0 { 1 } else { target };
                let a = Coeffs::for_step(cfg.method, order, h_try, h_prev);
                self.predict(h_try, t, t_prev, t_prev2, accepted, b);
                b.t = [t + h_try; 8];
                self.fill_reactive(&a, 1, &scales, b);
                self.eval_program_x(RealKernel::Scalar, 1, b)?;
                self.fill_src(t + h_try, 1, b);
                let stats = self.newton(RealKernel::Scalar, 1, 1, &cfg, cfg.gmin, true, b)?;
                total_iters += stats.iters[0] as u64;
                if stats.converged & 1 == 0 {
                    rejected += 1;
                    h = h_try * 0.5;
                    if h < h_min && t_stop - t > h_min {
                        return Err(CircuitError::Unsupported(
                            "adaptive transient Newton failed at h_min".into(),
                        ));
                    }
                    continue;
                }
                let h_prev2_eff = if accepted >= 2 { h_prev2 } else { h_prev };
                let error = self.scaled_lte(cfg.method, order, h_try, h_prev, h_prev2_eff, &cfg, b);
                // A step that has already reached `h_min` cannot be shrunk
                // further; accept it even if the estimate is above tolerance
                // (standard forced-accept behaviour) so a steep initial edge
                // can never deadlock the integrator.
                let at_min = h_try <= h_min * (1.0 + 1e-9);
                if error > 1.0 && !at_min {
                    rejected += 1;
                    let factor = (0.85 * error.powf(-1.0 / 3.0)).max(0.25);
                    h = (h_try * factor).max(h_min);
                    continue;
                }
                // Accept.
                self.update_aux(&a, 1, 1, b);
                {
                    let x = b.x.as_mut_slice();
                    let x_prev = b.x_prev.as_mut_slice();
                    let x_prev2 = b.x_prev2.as_mut_slice();
                    let x_prev3 = b.x_prev3.as_mut_slice();
                    for i in 0..n {
                        x_prev3[i] = x_prev2[i];
                        x_prev2[i] = x_prev[i];
                        x_prev[i] = x[i];
                    }
                }
                t_prev2 = t_prev;
                t_prev = t;
                t += h_try;
                h_prev2 = h_prev;
                h_prev = h_try;
                accepted += 1;
                times.push(t);
                let x = b.x.as_mut_slice();
                for (pi, &probe) in probes.iter().enumerate() {
                    probe_values[pi].push(x[probe]);
                }
                if accepted > cfg.max_steps {
                    return Err(CircuitError::CapacityExceeded);
                }
                let factor = (0.9 * error.powf(-1.0 / 3.0)).clamp(0.5, 2.0);
                h = (h_try * factor).min(h_max).max(h_min);
            }
            Ok((times, probe_values, accepted, rejected, total_iters))
        })?;

        Ok(AdaptiveTransientResult {
            times,
            probes: probe_values,
            accepted_steps: accepted,
            rejected_steps: rejected,
            total_newton_iters: total_iters,
        })
    }

    /// Variable-step adaptive integration of one corner.
    pub fn solve_adaptive(
        &self,
        params: &[f64],
        t_stop: f64,
        probe_unknowns: &[usize],
    ) -> Result<AdaptiveTransientResult, CircuitError> {
        self.solve_adaptive_scaled(params, CornerScale::default(), t_stop, probe_unknowns)
    }

    /// Variable-step adaptive integration of one corner with numeric scaling.
    pub fn solve_adaptive_scaled(
        &self,
        params: &[f64],
        scale: CornerScale,
        t_stop: f64,
        probe_unknowns: &[usize],
    ) -> Result<AdaptiveTransientResult, CircuitError> {
        if params.len() < self.n_params {
            return Err(CircuitError::Shape(format!(
                "expected {} parameters, got {}",
                self.n_params,
                params.len()
            )));
        }
        if !(t_stop.is_finite() && t_stop > 0.0) {
            return Err(CircuitError::Shape(
                "transient stop time must be positive".into(),
            ));
        }
        for &probe in probe_unknowns {
            if probe >= self.n {
                return Err(CircuitError::Shape(format!(
                    "probe unknown {probe} out of range ({} unknowns)",
                    self.n
                )));
            }
        }
        self.integrate_adaptive(params, scale, t_stop, probe_unknowns)
    }

    /// Runs the adaptive integrator for every corner in parallel and linearly
    /// interpolates each accepted trajectory onto `out_times`.
    ///
    /// The output layout is
    /// `out[corner * n_probes * out_times.len() + probe * out_times.len() + k]`.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_adaptive_corners_into(
        &self,
        corners: &[f64],
        n_corners: usize,
        scales: Option<&[CornerScale]>,
        out_times: &[f64],
        probe_unknowns: &[usize],
        out: &mut [f64],
        mode: DcSimdMode,
    ) -> Result<AdaptiveBatchResult, CircuitError> {
        let _ = mode;
        if corners.len() < n_corners * self.n_params {
            return Err(CircuitError::Shape(format!(
                "expected {} corner parameter values, got {}",
                n_corners * self.n_params,
                corners.len()
            )));
        }
        if let Some(scales) = scales {
            if scales.len() < n_corners {
                return Err(CircuitError::Shape("corner scale list is too short".into()));
            }
        }
        let n_probes = probe_unknowns.len();
        let n_out = out_times.len();
        if out.len() < n_corners * n_probes * n_out {
            return Err(CircuitError::Shape(format!(
                "adaptive transient output buffer needs {} values, got {}",
                n_corners * n_probes * n_out,
                out.len()
            )));
        }
        if n_corners == 0 || n_out == 0 {
            return Ok(AdaptiveBatchResult::default());
        }
        let t_stop = *out_times.last().unwrap_or(&0.0);
        if !(t_stop.is_finite() && t_stop > 0.0) {
            return Err(CircuitError::Shape(
                "adaptive output grid must end at a positive time".into(),
            ));
        }

        let accepted = AtomicUsize::new(0);
        let rejected = AtomicUsize::new(0);
        let iters = AtomicU64::new(0);
        let min_steps = AtomicUsize::new(usize::MAX);
        let max_steps = AtomicUsize::new(0);
        let out_ptr = SendPtr(out.as_mut_ptr());
        let failure: std::sync::Mutex<Option<CircuitError>> = std::sync::Mutex::new(None);
        let this = self;
        let parallel = n_corners > 1 && !cfg!(target_arch = "wasm32");
        let run_corner = |corner: usize| -> Result<(), CircuitError> {
            let params = &corners[corner * this.n_params..(corner + 1) * this.n_params];
            let scale = scales.map(|s| s[corner]).unwrap_or_default();
            let trajectory = this.integrate_adaptive(params, scale, t_stop, probe_unknowns)?;
            accepted.fetch_add(trajectory.accepted_steps, Ordering::Relaxed);
            rejected.fetch_add(trajectory.rejected_steps, Ordering::Relaxed);
            iters.fetch_add(trajectory.total_newton_iters, Ordering::Relaxed);
            min_steps.fetch_min(trajectory.accepted_steps, Ordering::Relaxed);
            max_steps.fetch_max(trajectory.accepted_steps, Ordering::Relaxed);
            let base = corner * n_probes * n_out;
            for (pi, values) in trajectory.probes.iter().enumerate() {
                let dst = unsafe {
                    std::slice::from_raw_parts_mut(out_ptr.offset(base + pi * n_out), n_out)
                };
                interpolate_onto(&trajectory.times, values, out_times, dst);
            }
            Ok(())
        };
        if parallel {
            zym_core::for_each(n_corners, |corner| {
                if failure.lock().map(|f| f.is_some()).unwrap_or(true) {
                    return;
                }
                if let Err(error) = run_corner(corner) {
                    if let Ok(mut slot) = failure.lock() {
                        slot.get_or_insert(error);
                    }
                }
            });
            if let Some(error) = failure.into_inner().unwrap_or(None) {
                return Err(error);
            }
        } else {
            for corner in 0..n_corners {
                run_corner(corner)?;
            }
        }
        Ok(AdaptiveBatchResult {
            corners: n_corners,
            out_times: n_out,
            accepted_steps: accepted.load(Ordering::Relaxed),
            rejected_steps: rejected.load(Ordering::Relaxed),
            total_newton_iters: iters.load(Ordering::Relaxed),
            min_steps: if min_steps.load(Ordering::Relaxed) == usize::MAX {
                0
            } else {
                min_steps.load(Ordering::Relaxed)
            },
            max_steps: max_steps.load(Ordering::Relaxed),
        })
    }
}

// ----------------------------------------------------------------------
// Shared helpers
// ----------------------------------------------------------------------

#[derive(Clone, Copy)]
enum FixedIc<'a> {
    Zero,
    DcOp,
    ExplicitCommon(&'a [f64]),
    ExplicitCorners(&'a [f64]),
}

#[allow(clippy::too_many_arguments)]
fn record_probes(
    out: &mut [f64],
    corner_base: usize,
    probes: &[usize],
    stride: usize,
    step: usize,
    b: &mut StepBufs,
    w: usize,
    real: usize,
) {
    let x = b.x_prev.as_mut_slice();
    let n_probes = probes.len();
    for lane in 0..real {
        let base = (corner_base + lane) * n_probes * stride;
        for (pi, &probe) in probes.iter().enumerate() {
            out[base + pi * stride + step] = x[probe * w + lane];
        }
    }
}

/// Linearly interpolates `values` (sampled at `times`) onto `out_times`.
fn interpolate_onto(times: &[f64], values: &[f64], out_times: &[f64], dst: &mut [f64]) {
    if times.is_empty() || values.is_empty() {
        dst.fill(0.0);
        return;
    }
    let last = times.len() - 1;
    for (k, &t) in out_times.iter().enumerate() {
        if t <= times[0] {
            dst[k] = values[0];
        } else if t >= times[last] {
            dst[k] = values[last];
        } else {
            // Binary search for the last sample `<= t`.
            let mut lo = 0usize;
            let mut hi = last;
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if times[mid] <= t {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let dt = times[hi] - times[lo];
            dst[k] = if dt > 0.0 {
                values[lo] + (values[hi] - values[lo]) * ((t - times[lo]) / dt)
            } else {
                values[hi]
            };
        }
    }
}

struct BlockOut {
    converged: AtomicUsize,
    failed: AtomicUsize,
    fallback_steps: AtomicUsize,
    nan_count: AtomicUsize,
    total_iters: AtomicU64,
    max_residual_bits: AtomicU64,
}

impl BlockOut {
    fn new() -> Self {
        Self {
            converged: AtomicUsize::new(0),
            failed: AtomicUsize::new(0),
            fallback_steps: AtomicUsize::new(0),
            nan_count: AtomicUsize::new(0),
            total_iters: AtomicU64::new(0),
            max_residual_bits: AtomicU64::new(0.0f64.to_bits()),
        }
    }
}

struct SendPtr<T>(*mut T);
// SAFETY: every task writes a disjoint corner range.
unsafe impl<T> Send for SendPtr<T> {}
unsafe impl<T> Sync for SendPtr<T> {}

impl<T> SendPtr<T> {
    /// # Safety
    /// `offset` must stay inside the allocation and tasks must be disjoint.
    #[inline]
    unsafe fn offset(&self, offset: usize) -> *mut T {
        self.0.add(offset)
    }
}
