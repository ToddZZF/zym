//! Tier 3: compiled sparse complex AC sweeps for large netlists.
//!
//! The Markowitz ordering and the static L/U slot schedule are compiled once
//! per topology from the structural sparsity pattern. Every frequency and every
//! corner then reuses the same [`SparseLuPlan`] with a compact per-slot
//! `(a0, a1)` coefficient table (`Z(s) = a0 + a1*s`), so no ordering, symbolic
//! factorization or heap allocation happens in the inner loop.

use std::collections::{BTreeSet, HashMap};

use zym_jit::interp::Complex64;
use zym_linalg::{compile_with_ordering, markowitz_order, SparseLuPlan};

use crate::netlist::{Element, Netlist, NodeId, GND};
use crate::CircuitError;

/// Options for compiling an AC plan.
#[derive(Clone, Copy, Debug)]
pub struct AcPlanOptions {
    pub out_p: NodeId,
    pub out_n: NodeId,
    /// Element index used as the unit excitation. `None` selects the first
    /// independent source; all other sources are zeroed for the transfer.
    pub excitation: Option<usize>,
    /// Optional tiny diagonal conductance for ill-conditioned DC points.
    pub gmin: f64,
}

impl AcPlanOptions {
    pub fn new(out_p: NodeId, out_n: NodeId) -> Self {
        Self {
            out_p,
            out_n,
            excitation: None,
            gmin: 0.0,
        }
    }
}

/// Failure modes of a compiled AC sweep.
#[derive(Clone, Debug, PartialEq)]
pub enum AcSweepError {
    /// A zero pivot at this frequency index (never silent NaN).
    SingularAtFreq(usize),
    /// A single-point solve hit a zero pivot outside a sweep.
    Singular,
    /// Stamping/layout failure.
    Circuit(CircuitError),
}

impl std::fmt::Display for AcSweepError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SingularAtFreq(i) => write!(f, "AC sweep singular at frequency {i}"),
            Self::Singular => write!(f, "AC solve singular"),
            Self::Circuit(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AcSweepError {}

impl From<CircuitError> for AcSweepError {
    fn from(e: CircuitError) -> Self {
        Self::Circuit(e)
    }
}

/// Reusable thread-local (per-worker) complex LU scratch.
#[derive(Clone, Debug, Default)]
pub struct AcScratch {
    vals: Vec<Complex64>,
    rhs: Vec<Complex64>,
    x_perm: Vec<Complex64>,
    x: Vec<Complex64>,
    a0: Vec<f64>,
    a1: Vec<f64>,
    rhs_const: Vec<f64>,
}

impl AcScratch {
    fn ensure(&mut self, n_slots: usize, n: usize) {
        if self.vals.len() < n_slots {
            self.vals.resize(n_slots, [0.0, 0.0]);
            self.a0.resize(n_slots, 0.0);
            self.a1.resize(n_slots, 0.0);
        }
        if self.rhs.len() < n {
            self.rhs.resize(n, [0.0, 0.0]);
            self.x_perm.resize(n, [0.0, 0.0]);
            self.x.resize(n, [0.0, 0.0]);
            self.rhs_const.resize(n, 0.0);
        }
    }
}

#[inline]
fn csub(a: Complex64, b: Complex64) -> Complex64 {
    [a[0] - b[0], a[1] - b[1]]
}

#[inline]
fn cmul(a: Complex64, b: Complex64) -> Complex64 {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

#[inline]
fn cdiv(a: Complex64, b: Complex64) -> Complex64 {
    let d = b[0] * b[0] + b[1] * b[1];
    [
        (a[0] * b[0] + a[1] * b[1]) / d,
        (a[1] * b[0] - a[0] * b[1]) / d,
    ]
}

#[inline]
fn abs2(a: Complex64) -> f64 {
    a[0] * a[0] + a[1] * a[1]
}

const PIVOT_EPS2: f64 = 1e-300;

/// Visits every structural / numeric AC stamp.
///
/// `unit` mode ignores element values and uses `1.0` for every scalar, which
/// produces the topology pattern. Otherwise the scalar is the element value
/// (with the excitation normalized to `1.0` and every other independent source
/// zeroed when `excitation` is set).
fn visit_stamps(
    netlist: &Netlist,
    values: Option<&[f64]>,
    excitation: Option<usize>,
    unit: bool,
    add: &mut impl FnMut(usize, usize, f64, f64),
    add_rhs: &mut impl FnMut(usize, f64),
) -> Result<(), CircuitError> {
    fn node(id: NodeId) -> Option<usize> {
        if id == GND {
            None
        } else {
            Some(id.0 as usize - 1)
        }
    }
    fn pair(add: &mut impl FnMut(usize, usize, f64, f64), p: NodeId, q: NodeId, a0: f64, a1: f64) {
        if let Some(i) = node(p) {
            add(i, i, a0, a1);
        }
        if let Some(i) = node(q) {
            add(i, i, a0, a1);
        }
        if let (Some(i), Some(j)) = (node(p), node(q)) {
            add(i, j, -a0, -a1);
            add(j, i, -a0, -a1);
        }
    }
    for (index, element) in netlist.elements().iter().enumerate() {
        let mut scalar = if unit {
            1.0
        } else if let Some(vals) = values {
            vals.get(index)
                .copied()
                .ok_or_else(|| CircuitError::Shape("corner value vector is too short".into()))?
        } else {
            element
                .value()
                .as_f64()
                .ok_or(CircuitError::SymbolicValue)?
        };
        if !unit {
            if !scalar.is_finite() {
                return Err(CircuitError::BadValue);
            }
            if let Some(ex) = excitation {
                if element.is_excitation() {
                    scalar = if index == ex { 1.0 } else { 0.0 };
                }
            }
        }
        match element {
            Element::Resistor { p, n: q, .. } => {
                if scalar == 0.0 {
                    return Err(CircuitError::BadValue);
                }
                pair(add, *p, *q, 1.0 / scalar, 0.0);
            }
            Element::Conductance { p, n: q, .. } => pair(add, *p, *q, scalar, 0.0),
            Element::Capacitor { p, n: q, .. } => pair(add, *p, *q, 0.0, scalar),
            Element::Inductor {
                p, n: q, branch, ..
            } => {
                let b = netlist.branch_unknown(*branch);
                if let Some(i) = node(*p) {
                    add(b, i, 1.0, 0.0);
                    add(i, b, 1.0, 0.0);
                }
                if let Some(i) = node(*q) {
                    add(b, i, -1.0, 0.0);
                    add(i, b, -1.0, 0.0);
                }
                add(b, b, 0.0, -scalar);
            }
            Element::Vccs {
                out_p,
                out_n,
                ctrl_p,
                ctrl_n,
                ..
            } => {
                let (op, on, cp, cn) = (node(*out_p), node(*out_n), node(*ctrl_p), node(*ctrl_n));
                if let (Some(r), Some(c)) = (op, cp) {
                    add(r, c, scalar, 0.0);
                }
                if let (Some(r), Some(c)) = (op, cn) {
                    add(r, c, -scalar, 0.0);
                }
                if let (Some(r), Some(c)) = (on, cp) {
                    add(r, c, -scalar, 0.0);
                }
                if let (Some(r), Some(c)) = (on, cn) {
                    add(r, c, scalar, 0.0);
                }
            }
            Element::Vcvs {
                out_p,
                out_n,
                ctrl_p,
                ctrl_n,
                branch,
                ..
            } => {
                let b = netlist.branch_unknown(*branch);
                if let Some(i) = node(*out_p) {
                    add(b, i, 1.0, 0.0);
                    add(i, b, 1.0, 0.0);
                }
                if let Some(i) = node(*out_n) {
                    add(b, i, -1.0, 0.0);
                    add(i, b, -1.0, 0.0);
                }
                if let Some(i) = node(*ctrl_p) {
                    add(b, i, -scalar, 0.0);
                }
                if let Some(i) = node(*ctrl_n) {
                    add(b, i, scalar, 0.0);
                }
            }
            Element::Cccs {
                out_p,
                out_n,
                sense,
                ..
            } => {
                let col = netlist.branch_unknown(*sense);
                if let Some(i) = node(*out_p) {
                    add(i, col, scalar, 0.0);
                }
                if let Some(i) = node(*out_n) {
                    add(i, col, -scalar, 0.0);
                }
            }
            Element::Ccvs {
                out_p,
                out_n,
                sense,
                branch,
                ..
            } => {
                let b = netlist.branch_unknown(*branch);
                let col = netlist.branch_unknown(*sense);
                if let Some(i) = node(*out_p) {
                    add(b, i, 1.0, 0.0);
                    add(i, b, 1.0, 0.0);
                }
                if let Some(i) = node(*out_n) {
                    add(b, i, -1.0, 0.0);
                    add(i, b, -1.0, 0.0);
                }
                add(b, col, -scalar, 0.0);
            }
            Element::IdealOpAmp {
                in_p,
                in_n,
                out,
                branch,
            } => {
                let b = netlist.branch_unknown(*branch);
                if let Some(i) = node(*in_p) {
                    add(b, i, 1.0, 0.0);
                }
                if let Some(i) = node(*in_n) {
                    add(b, i, -1.0, 0.0);
                }
                if let Some(i) = node(*out) {
                    add(i, b, 1.0, 0.0);
                }
            }
            Element::Vsrc {
                p, n: q, branch, ..
            } => {
                let b = netlist.branch_unknown(*branch);
                if let Some(i) = node(*p) {
                    add(b, i, 1.0, 0.0);
                    add(i, b, 1.0, 0.0);
                }
                if let Some(i) = node(*q) {
                    add(b, i, -1.0, 0.0);
                    add(i, b, -1.0, 0.0);
                }
                add_rhs(b, scalar);
            }
            Element::Isrc { p, n: q, .. } => {
                if let Some(i) = node(*p) {
                    add_rhs(i, scalar);
                }
                if let Some(i) = node(*q) {
                    add_rhs(i, -scalar);
                }
            }
        }
    }
    Ok(())
}

/// A compiled sparse complex AC plan.
#[derive(Clone, Debug)]
pub struct SparseAcPlan {
    n: usize,
    n_slots: usize,
    plan: SparseLuPlan,
    slot_of: HashMap<(usize, usize), usize>,
    diag_slots: Vec<usize>,
    netlist: Netlist,
    out_p: Option<usize>,
    out_n: Option<usize>,
    excitation: Option<usize>,
    gmin: f64,
    fill: usize,
}

impl SparseAcPlan {
    /// Compiles the topology plan (ordering + static slot schedule).
    pub fn compile(netlist: &Netlist, options: AcPlanOptions) -> Result<Self, CircuitError> {
        let n = netlist.unknowns();
        if n == 0 {
            return Err(CircuitError::Empty);
        }
        let mut pattern: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
        visit_stamps(
            netlist,
            None,
            None,
            true,
            &mut |r, c, a0, a1| {
                if r < n && c < n && (a0 != 0.0 || a1 != 0.0) {
                    pattern[r].insert(c);
                }
            },
            &mut |_, _| {},
        )?;
        if pattern.iter().any(|row| row.is_empty()) {
            return Err(CircuitError::Singular);
        }
        let ordering = markowitz_order(&pattern, n);
        if ordering.row_perm.len() != n || ordering.col_perm.len() != n {
            return Err(CircuitError::Singular);
        }
        let plan = compile_with_ordering(&pattern, &ordering).ok_or(CircuitError::Singular)?;
        let slot_of: HashMap<(usize, usize), usize> = plan
            .input_map
            .iter()
            .map(|&(r, c, slot)| ((r, c), slot))
            .collect();
        let diag_slots: Vec<usize> = (0..n)
            .filter_map(|i| slot_of.get(&(i, i)).copied())
            .collect();
        let excitation = options
            .excitation
            .or_else(|| netlist.elements().iter().position(Element::is_excitation));
        Ok(Self {
            n,
            n_slots: plan.n_slots,
            fill: ordering.fill,
            plan,
            slot_of,
            diag_slots,
            netlist: netlist.clone(),
            out_p: netlist.node_unknown(options.out_p),
            out_n: netlist.node_unknown(options.out_n),
            excitation,
            gmin: options.gmin,
        })
    }

    /// Number of MNA unknowns.
    pub fn unknowns(&self) -> usize {
        self.n
    }

    /// Static elimination slots (plan size).
    pub fn slots(&self) -> usize {
        self.n_slots
    }

    /// Fill-in count of the compiled ordering.
    pub fn fill(&self) -> usize {
        self.fill
    }

    /// Number of element values expected per corner.
    pub fn value_count(&self) -> usize {
        self.netlist.elements().len()
    }

    /// The compiled static plan (diagnostics / reuse proof).
    pub fn sparse_plan(&self) -> &SparseLuPlan {
        &self.plan
    }

    fn stamp_into(
        &self,
        values: Option<&[f64]>,
        excitation: Option<usize>,
        scratch: &mut AcScratch,
    ) -> Result<(), CircuitError> {
        scratch.ensure(self.n_slots, self.n);
        for slot in 0..self.n_slots {
            scratch.a0[slot] = 0.0;
            scratch.a1[slot] = 0.0;
        }
        for v in scratch.rhs_const.iter_mut() {
            *v = 0.0;
        }
        let slot_of = &self.slot_of;
        let mut failure = None;
        visit_stamps(
            &self.netlist,
            values,
            excitation.or(self.excitation),
            false,
            &mut |r, c, a0, a1| {
                let Some(&slot) = slot_of.get(&(r, c)) else {
                    failure = Some(CircuitError::Shape(format!(
                        "AC stamp ({r}, {c}) is outside the compiled pattern"
                    )));
                    return;
                };
                scratch.a0[slot] += a0;
                scratch.a1[slot] += a1;
            },
            &mut |i, v| {
                scratch.rhs_const[i] += v;
            },
        )?;
        if let Some(e) = failure {
            return Err(e);
        }
        Ok(())
    }

    fn solve_stamped(
        &self,
        s: Complex64,
        scratch: &mut AcScratch,
        freq_index: usize,
    ) -> Result<Complex64, AcSweepError> {
        let vals = &mut scratch.vals;
        for slot in 0..self.n_slots {
            let a1 = scratch.a1[slot];
            vals[slot] = [scratch.a0[slot] + a1 * s[0], a1 * s[1]];
        }
        if self.gmin != 0.0 {
            for &slot in &self.diag_slots {
                vals[slot][0] += self.gmin;
            }
        }
        let plan = &self.plan;
        let rhs = &mut scratch.rhs;
        // The elimination schedule works in permuted row order.
        for i in 0..self.n {
            rhs[i] = [scratch.rhs_const[plan.row_perm[i]], 0.0];
        }
        for (group_index, group) in plan.pivot_ops.iter().enumerate() {
            let pivot = vals[plan.pivot_slots[group_index]];
            if abs2(pivot) < PIVOT_EPS2 {
                return Err(AcSweepError::SingularAtFreq(freq_index));
            }
            for op in &plan.ops[group.clone()] {
                let factor = cdiv(vals[op.factor_slot], pivot);
                vals[op.factor_slot] = factor;
                for (src, dst) in op.src_row_slots.clone().zip(op.dst_row_slots.clone()) {
                    let value = cmul(factor, vals[plan.src_slots[src]]);
                    vals[plan.dst_slots[dst]] = csub(vals[plan.dst_slots[dst]], value);
                }
                let value = cmul(factor, rhs[op.pivot_row]);
                rhs[op.dst_row] = csub(rhs[op.dst_row], value);
            }
        }
        let x_perm = &mut scratch.x_perm;
        for i in (0..self.n).rev() {
            let mut acc = rhs[i];
            for &(c, slot) in &plan.u_rows[i] {
                acc = csub(acc, cmul(vals[slot], x_perm[c]));
            }
            let diag = vals[plan.pivot_slots[i]];
            if abs2(diag) < PIVOT_EPS2 {
                return Err(AcSweepError::SingularAtFreq(freq_index));
            }
            x_perm[i] = cdiv(acc, diag);
        }
        let x = &mut scratch.x;
        for (k, &c) in plan.col_perm.iter().enumerate() {
            x[c] = x_perm[k];
        }
        let out_p = self.out_p.map(|i| x[i]).unwrap_or([0.0, 0.0]);
        let out_n = self.out_n.map(|i| x[i]).unwrap_or([0.0, 0.0]);
        Ok(csub(out_p, out_n))
    }

    /// Solves one general complex frequency `s`.
    pub fn solve_at(&self, s: Complex64) -> Result<Complex64, AcSweepError> {
        let mut scratch = AcScratch::default();
        self.stamp_into(None, None, &mut scratch)?;
        self.solve_stamped(s, &mut scratch, 0)
    }

    /// Solves one real angular frequency `s = j*omega`.
    pub fn solve_omega(&self, omega: f64) -> Result<Complex64, AcSweepError> {
        self.solve_at([0.0, omega])
    }

    /// Sweeps `H(j*omega_i)` for every frequency.
    pub fn sweep(&self, omegas: &[f64]) -> Result<Vec<Complex64>, AcSweepError> {
        let n_freq = omegas.len();
        let mut out = vec![[0.0, 0.0]; n_freq];
        self.sweep_complex_into(
            &omegas.iter().map(|&w| [0.0, w]).collect::<Vec<_>>(),
            &mut out,
        )?;
        Ok(out)
    }

    /// Sweeps general complex `s` values into a caller buffer.
    pub fn sweep_complex_into(
        &self,
        points: &[Complex64],
        out: &mut [Complex64],
    ) -> Result<(), AcSweepError> {
        if out.len() < points.len() {
            return Err(AcSweepError::Circuit(CircuitError::Shape(
                "output buffer is shorter than the frequency list".into(),
            )));
        }
        let mut scratch = AcScratch::default();
        self.stamp_into(None, None, &mut scratch)?;
        for (i, &s) in points.iter().enumerate() {
            out[i] = self.solve_stamped(s, &mut scratch, i)?;
        }
        Ok(())
    }

    /// Sweeps `H(j*omega)` into SoA `re`/`im` buffers.
    pub fn sweep_into(
        &self,
        omegas: &[f64],
        out_re: &mut [f64],
        out_im: &mut [f64],
    ) -> Result<(), AcSweepError> {
        if out_re.len() < omegas.len() || out_im.len() < omegas.len() {
            return Err(AcSweepError::Circuit(CircuitError::Shape(
                "output buffers are shorter than the frequency list".into(),
            )));
        }
        let points: Vec<Complex64> = omegas.iter().map(|&w| [0.0, w]).collect();
        let mut buf = vec![[0.0, 0.0]; omegas.len()];
        self.sweep_complex_into(&points, &mut buf)?;
        for (i, value) in buf.into_iter().enumerate() {
            out_re[i] = value[0];
            out_im[i] = value[1];
        }
        Ok(())
    }

    /// Corner sweep: `corners` is `n_corners * value_count()` row-major
    /// component values. Returns corner-major `n_corners * n_freq` results.
    pub fn sweep_corners(
        &self,
        corners: &[f64],
        n_corners: usize,
        omegas: &[f64],
    ) -> Result<Vec<Complex64>, AcSweepError> {
        let n_freq = omegas.len();
        let mut out = vec![[0.0, 0.0]; n_corners * n_freq];
        self.sweep_corners_complex_into(
            corners,
            n_corners,
            &omegas.iter().map(|&w| [0.0, w]).collect::<Vec<_>>(),
            &mut out,
        )?;
        Ok(out)
    }

    /// Corner sweep with general complex `s` points into a corner-major buffer.
    pub fn sweep_corners_complex_into(
        &self,
        corners: &[f64],
        n_corners: usize,
        points: &[Complex64],
        out: &mut [Complex64],
    ) -> Result<(), AcSweepError> {
        let n_values = self.value_count();
        if corners.len() != n_corners * n_values {
            return Err(AcSweepError::Circuit(CircuitError::Shape(format!(
                "corners need {} values, got {}",
                n_corners * n_values,
                corners.len()
            ))));
        }
        let n_freq = points.len();
        if n_freq == 0 || n_corners == 0 {
            return Ok(());
        }
        if out.len() < n_corners * n_freq {
            return Err(AcSweepError::Circuit(CircuitError::Shape(
                "corner output buffer is too short".into(),
            )));
        }
        let body = |corner: usize,
                    scratch: &mut AcScratch,
                    out: &mut [Complex64]|
         -> Result<(), AcSweepError> {
            let values = &corners[corner * n_values..(corner + 1) * n_values];
            self.stamp_into(Some(values), None, scratch)?;
            for (i, &s) in points.iter().enumerate() {
                out[i] = self.solve_stamped(s, scratch, i)?;
            }
            Ok(())
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let workers = worker_count(n_corners);
            if workers <= 1 {
                let mut scratch = AcScratch::default();
                for corner in 0..n_corners {
                    body(
                        corner,
                        &mut scratch,
                        &mut out[corner * n_freq..(corner + 1) * n_freq],
                    )?;
                }
                return Ok(());
            }
            let per_worker = n_corners.div_ceil(workers);
            std::thread::scope(|scope| -> Result<(), AcSweepError> {
                let output = &mut out[..n_corners * n_freq];
                let mut handles = Vec::new();
                for (chunk_index, chunk) in output.chunks_mut(per_worker * n_freq).enumerate() {
                    let first = chunk_index * per_worker;
                    let corners = corners;
                    let points = points;
                    let this = &self;
                    handles.push(scope.spawn(move || -> Result<(), AcSweepError> {
                        let mut scratch = AcScratch::default();
                        let count = chunk.len() / n_freq;
                        for local in 0..count {
                            let values = &corners
                                [(first + local) * n_values..(first + local + 1) * n_values];
                            this.stamp_into(Some(values), None, &mut scratch)?;
                            for (i, &s) in points.iter().enumerate() {
                                chunk[local * n_freq + i] =
                                    this.solve_stamped(s, &mut scratch, i)?;
                            }
                        }
                        Ok(())
                    }));
                }
                for handle in handles {
                    handle.join().map_err(|_| {
                        AcSweepError::Circuit(CircuitError::Shape("AC worker panicked".into()))
                    })??;
                }
                Ok(())
            })?;
            return Ok(());
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut scratch = AcScratch::default();
            for corner in 0..n_corners {
                body(
                    corner,
                    &mut scratch,
                    &mut out[corner * n_freq..(corner + 1) * n_freq],
                )?;
            }
            Ok(())
        }
    }

    /// Corner sweep writing SoA `re`/`im` buffers (corner-major).
    pub fn sweep_corners_into(
        &self,
        corners: &[f64],
        n_corners: usize,
        omegas: &[f64],
        out_re: &mut [f64],
        out_im: &mut [f64],
    ) -> Result<(), AcSweepError> {
        let mut buf = self.sweep_corners(corners, n_corners, omegas)?;
        if out_re.len() < buf.len() || out_im.len() < buf.len() {
            return Err(AcSweepError::Circuit(CircuitError::Shape(
                "corner output buffers are too short".into(),
            )));
        }
        for (i, value) in buf.drain(..).enumerate() {
            out_re[i] = value[0];
            out_im[i] = value[1];
        }
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_count(work: usize) -> usize {
    let configured = std::env::var("RAYON_NUM_THREADS")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        });
    configured.clamp(1, work.max(1))
}
