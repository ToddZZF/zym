//! Python bindings for the direct sparse circuit engine.

use std::sync::Arc;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyComplex, PyDict, PyList};
use zym_circuit::{AcPlanOptions, Netlist, NodeId, SparseAcPlan, SymbolicSolveOptions};
use zym_core::{ExprId, SymbolId};

use crate::buffer_check::{self, Checked, Elem, Role};
use crate::context::{global_state, Context as PyContext, CtxState};
use crate::error::{type_err, value};
use crate::expr::{prepare, Coerced, PyExpr};

fn map_error(e: zym_circuit::CircuitError) -> PyErr {
    PyValueError::new_err(e.to_string())
}

fn coerce_value(ctx: &Arc<CtxState>, obj: &Bound<'_, PyAny>) -> PyResult<zym_circuit::ElemValue> {
    match prepare(ctx, obj)? {
        Coerced::Existing(id) => Ok(zym_circuit::ElemValue::Expr(id)),
        Coerced::Int(v) => Ok(zym_circuit::ElemValue::Rational(v, 1)),
        Coerced::Rational(n, d) => {
            let n: i64 = n
                .parse()
                .map_err(|_| type_err("rational numerator is too large"))?;
            let d: i64 = d
                .parse()
                .map_err(|_| type_err("rational denominator is too large"))?;
            Ok(zym_circuit::ElemValue::rational(n, d))
        }
        Coerced::BigInt(text) => {
            if let Ok(v) = text.parse::<i64>() {
                Ok(zym_circuit::ElemValue::Rational(v, 1))
            } else {
                let v: f64 = text
                    .parse()
                    .map_err(|_| type_err("big integer is out of range"))?;
                Ok(zym_circuit::ElemValue::Numeric(v))
            }
        }
        Coerced::Float(v) => Ok(zym_circuit::ElemValue::Numeric(v)),
        Coerced::Complex(_, _) => Err(type_err("circuit element values must be real")),
    }
}

fn symbol_of(expr: &PyExpr) -> PyResult<SymbolId> {
    let arena = expr.state().read()?;
    crate::expr::expr_symbol(&arena, expr.id())
        .map_err(|_| value("argument must be a single symbol"))
}

fn py_integer(py: Python<'_>, value: &malachite_nz::integer::Integer) -> PyResult<Py<PyAny>> {
    py.import("builtins")?
        .getattr("int")?
        .call1((value.to_string(),))
        .map(|v| v.unbind())
}

fn read_f64s(obj: &Bound<'_, PyAny>) -> PyResult<Vec<f64>> {
    if let Ok(buf) = pyo3::buffer::PyUntypedBuffer::get(obj) {
        let checked = buffer_check::check_py_buffer(&buf, Elem::F64, Role::Input)?;
        let mut out = vec![0.0f64; checked.n];
        // SAFETY: the validated buffer is alive for this call and the range is
        // exactly `n` 8-byte elements.
        unsafe {
            std::ptr::copy_nonoverlapping(
                checked.range.start as *const f64,
                out.as_mut_ptr(),
                checked.n,
            );
        }
        return Ok(out);
    }
    let mut out = Vec::new();
    for item in obj.try_iter()? {
        out.push(item?.extract::<f64>()?);
    }
    Ok(out)
}

fn output_spans(
    out_re: &Bound<'_, PyAny>,
    out_im: &Bound<'_, PyAny>,
    len: usize,
) -> PyResult<(Checked, Checked)> {
    let re_buf = buffer_check::get_buffer(out_re)?;
    let re = buffer_check::check_py_buffer(&re_buf, Elem::F64, Role::Output { n_outputs: 1 })?;
    let im_buf = buffer_check::get_buffer(out_im)?;
    let im = buffer_check::check_py_buffer(&im_buf, Elem::F64, Role::Output { n_outputs: 1 })?;
    if re.n < len || im.n < len {
        return Err(value(format!(
            "output buffers need {len} entries, got {} and {}",
            re.n, im.n
        )));
    }
    Ok((re, im))
}

fn copy_to_spans(values: &[[f64; 2]], re: Checked, im: Checked) -> PyResult<()> {
    for (i, value) in values.iter().enumerate() {
        // SAFETY: both buffers were validated as writable f64 spans of at
        // least `values.len()` elements.
        unsafe {
            *(re.range.start as *mut f64).add(i) = value[0];
            *(im.range.start as *mut f64).add(i) = value[1];
        }
    }
    Ok(())
}

fn resistor_stamp(name: Option<&str>) -> PyResult<zym_circuit::ResistorStamp> {
    match name.unwrap_or("conductance") {
        "conductance" => Ok(zym_circuit::ResistorStamp::Conductance),
        "branch" => Ok(zym_circuit::ResistorStamp::Branch),
        other => Err(value(format!(
            "resistor_mode must be 'conductance' or 'branch', got {other}"
        ))),
    }
}

// ----------------------------------------------------------------------
// Netlist
// ----------------------------------------------------------------------

/// A compact integer-node netlist builder.
#[pyclass(name = "Netlist", module = "zym")]
pub struct PyNetlist {
    ctx: Arc<CtxState>,
    net: Netlist,
}

impl PyNetlist {
    fn value(&self, obj: &Bound<'_, PyAny>) -> PyResult<zym_circuit::ElemValue> {
        coerce_value(&self.ctx, obj)
    }
}

#[pymethods]
impl PyNetlist {
    #[new]
    #[pyo3(signature = (ctx=None))]
    fn new(ctx: Option<&PyContext>) -> Self {
        Self {
            ctx: ctx
                .map(|c| Arc::clone(&c.state))
                .unwrap_or_else(global_state),
            net: Netlist::new(),
        }
    }

    fn node(&mut self, name: &str) -> u32 {
        self.net.node(name).0
    }

    fn add_node(&mut self) -> u32 {
        self.net.add_node().0
    }

    #[getter]
    fn num_nodes(&self) -> u32 {
        self.net.nodes()
    }

    #[getter]
    fn num_branches(&self) -> u32 {
        self.net.branches()
    }

    #[getter]
    fn num_unknowns(&self) -> usize {
        self.net.unknowns()
    }

    #[getter]
    fn num_elements(&self) -> usize {
        self.net.elements().len()
    }

    fn add_resistor(&mut self, p: u32, n: u32, val: &Bound<'_, PyAny>) -> PyResult<usize> {
        let val = self.value(val)?;
        Ok(self.net.add_resistor(NodeId(p), NodeId(n), val))
    }

    fn add_conductance(&mut self, p: u32, n: u32, val: &Bound<'_, PyAny>) -> PyResult<usize> {
        let val = self.value(val)?;
        Ok(self.net.add_conductance(NodeId(p), NodeId(n), val))
    }

    fn add_capacitor(&mut self, p: u32, n: u32, val: &Bound<'_, PyAny>) -> PyResult<usize> {
        let val = self.value(val)?;
        Ok(self.net.add_capacitor(NodeId(p), NodeId(n), val))
    }

    fn add_inductor(&mut self, p: u32, n: u32, val: &Bound<'_, PyAny>) -> PyResult<usize> {
        let val = self.value(val)?;
        Ok(self.net.add_inductor(NodeId(p), NodeId(n), val))
    }

    fn add_vccs(
        &mut self,
        out_p: u32,
        out_n: u32,
        ctrl_p: u32,
        ctrl_n: u32,
        val: &Bound<'_, PyAny>,
    ) -> PyResult<usize> {
        let val = self.value(val)?;
        Ok(self.net.add_vccs(
            NodeId(out_p),
            NodeId(out_n),
            NodeId(ctrl_p),
            NodeId(ctrl_n),
            val,
        ))
    }

    fn add_vcvs(
        &mut self,
        out_p: u32,
        out_n: u32,
        ctrl_p: u32,
        ctrl_n: u32,
        val: &Bound<'_, PyAny>,
    ) -> PyResult<usize> {
        let val = self.value(val)?;
        Ok(self.net.add_vcvs(
            NodeId(out_p),
            NodeId(out_n),
            NodeId(ctrl_p),
            NodeId(ctrl_n),
            val,
        ))
    }

    #[pyo3(signature = (out_p, out_n, sense_element, gain))]
    fn add_cccs(
        &mut self,
        out_p: u32,
        out_n: u32,
        sense_element: usize,
        gain: &Bound<'_, PyAny>,
    ) -> PyResult<usize> {
        let gain = self.value(gain)?;
        self.net
            .add_cccs(NodeId(out_p), NodeId(out_n), sense_element, gain)
            .map_err(map_error)
    }

    #[pyo3(signature = (out_p, out_n, sense_element, rm))]
    fn add_ccvs(
        &mut self,
        out_p: u32,
        out_n: u32,
        sense_element: usize,
        rm: &Bound<'_, PyAny>,
    ) -> PyResult<usize> {
        let rm = self.value(rm)?;
        self.net
            .add_ccvs(NodeId(out_p), NodeId(out_n), sense_element, rm)
            .map_err(map_error)
    }

    fn add_opamp(&mut self, in_p: u32, in_n: u32, out: u32) -> usize {
        self.net.add_opamp(NodeId(in_p), NodeId(in_n), NodeId(out))
    }

    fn add_vsrc(&mut self, p: u32, n: u32, val: &Bound<'_, PyAny>) -> PyResult<usize> {
        let val = self.value(val)?;
        Ok(self.net.add_vsrc(NodeId(p), NodeId(n), val))
    }

    fn add_isrc(&mut self, p: u32, n: u32, val: &Bound<'_, PyAny>) -> PyResult<usize> {
        let val = self.value(val)?;
        Ok(self.net.add_isrc(NodeId(p), NodeId(n), val))
    }

    /// Applies one numeric value per element (for corner preparation).
    fn apply_values(&mut self, values: Vec<f64>) -> PyResult<()> {
        self.net.apply_values(&values).map_err(map_error)
    }

    /// Strict symbolic solve; returns every MNA unknown.
    #[pyo3(signature = (freq, *, resistor_mode=None))]
    fn solve_symbolic(&self, freq: &PyExpr, resistor_mode: Option<&str>) -> PyResult<Vec<PyExpr>> {
        let freq = symbol_of(freq)?;
        let opts = SymbolicSolveOptions {
            resistor: resistor_stamp(resistor_mode)?,
        };
        let solution = {
            let arena = self.ctx.read()?;
            zym_circuit::solve_symbolic(&arena, &self.net, freq, opts).map_err(map_error)?
        };
        Ok(solution
            .into_iter()
            .map(|id| PyExpr::new(Arc::clone(&self.ctx), id))
            .collect())
    }

    /// Guarded transfer: `None` or `(expr, non_degeneracy)`.
    #[pyo3(signature = (out_p, out_n, freq, *, excitation=None, resistor_mode=None))]
    fn solve_symbolic_guarded(
        &self,
        py: Python<'_>,
        out_p: u32,
        out_n: u32,
        freq: &PyExpr,
        excitation: Option<&PyExpr>,
        resistor_mode: Option<&str>,
    ) -> PyResult<Py<PyAny>> {
        let freq = symbol_of(freq)?;
        let excitation = match excitation {
            Some(e) => {
                if !Arc::ptr_eq(e.state(), &self.ctx) {
                    return Err(value("excitation must belong to this context"));
                }
                e.id()
            }
            None => ExprId::ONE,
        };
        let options = SymbolicSolveOptions {
            resistor: resistor_stamp(resistor_mode)?,
        };
        let transfer = {
            let arena = self.ctx.read()?;
            zym_circuit::transfer_function(
                &arena,
                &self.net,
                NodeId(out_p),
                NodeId(out_n),
                freq,
                excitation,
                options,
            )
            .map_err(map_error)?
        };
        let expr = PyExpr::new(Arc::clone(&self.ctx), transfer.expr);
        let guards: Vec<Py<PyAny>> = transfer
            .non_degeneracy
            .into_iter()
            .map(|id| {
                Bound::new(py, PyExpr::new(Arc::clone(&self.ctx), id))
                    .map(|b| b.into_any().unbind())
            })
            .collect::<PyResult<_>>()?;
        let list = PyList::new(py, guards)?;
        let expr: Py<PyAny> = Bound::new(py, expr)?.into_any().unbind();
        Ok(
            pyo3::types::PyTuple::new(py, [expr, list.into_any().unbind()])?
                .into_any()
                .unbind(),
        )
    }

    /// Exact semi-symbolic `(numer, denom, report)` with integer coefficients.
    fn solve_semi_symbolic(&self, py: Python<'_>, out_p: u32, out_n: u32) -> PyResult<Py<PyAny>> {
        let transfer = {
            let arena = self.ctx.read()?;
            zym_circuit::solve_semi_symbolic(&arena, &self.net, NodeId(out_p), NodeId(out_n))
                .map_err(map_error)?
        };
        let numer: Vec<Py<PyAny>> = transfer
            .numer
            .iter()
            .map(|v| py_integer(py, v))
            .collect::<PyResult<_>>()?;
        let denom: Vec<Py<PyAny>> = transfer
            .denom
            .iter()
            .map(|v| py_integer(py, v))
            .collect::<PyResult<_>>()?;
        let report = PyDict::new(py);
        report.set_item("primes_used", transfer.report.primes_used)?;
        report.set_item("fft_len", transfer.report.fft_len)?;
        report.set_item("plan_slots", transfer.report.plan_slots)?;
        report.set_item("fill_markowitz", transfer.report.fill_markowitz)?;
        report.set_item("primes_retried", transfer.report.primes_retried)?;
        report.set_item("frequency_shift", transfer.report.frequency_shift)?;
        Ok(pyo3::types::PyTuple::new(
            py,
            [
                PyList::new(py, numer)?.into_any(),
                PyList::new(py, denom)?.into_any(),
                report.into_any(),
            ],
        )?
        .into_any()
        .unbind())
    }

    /// Compiles the sparse complex AC topology plan.
    #[pyo3(signature = (out_p, out_n, *, excitation=None, gmin=0.0))]
    fn compile_ac_plan(
        &self,
        out_p: u32,
        out_n: u32,
        excitation: Option<usize>,
        gmin: f64,
    ) -> PyResult<PyAcPlan> {
        let plan = SparseAcPlan::compile(
            &self.net,
            AcPlanOptions {
                out_p: NodeId(out_p),
                out_n: NodeId(out_n),
                excitation,
                gmin,
            },
        )
        .map_err(map_error)?;
        Ok(PyAcPlan { plan })
    }
}

// ----------------------------------------------------------------------
// SparseAcPlan
// ----------------------------------------------------------------------

/// A compiled sparse complex AC plan.
#[pyclass(name = "SparseAcPlan", module = "zym")]
pub struct PyAcPlan {
    plan: SparseAcPlan,
}

#[pymethods]
impl PyAcPlan {
    #[getter]
    fn unknowns(&self) -> usize {
        self.plan.unknowns()
    }

    #[getter]
    fn slots(&self) -> usize {
        self.plan.slots()
    }

    #[getter]
    fn fill(&self) -> usize {
        self.plan.fill()
    }

    #[getter]
    fn value_count(&self) -> usize {
        self.plan.value_count()
    }

    /// One complex frequency `s = j*omega`.
    fn solve_omega(&self, omega: f64) -> PyResult<(f64, f64)> {
        let value = self
            .plan
            .solve_omega(omega)
            .map_err(|e| value(e.to_string()))?;
        Ok((value[0], value[1]))
    }

    /// Allocating sweep returning a list of Python complex values.
    fn sweep(&self, py: Python<'_>, omegas: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let omegas = read_f64s(omegas)?;
        let values = {
            py.detach(|| self.plan.sweep(&omegas))
                .map_err(|e| value(e.to_string()))?
        };
        let out = PyList::empty(py);
        for value in values {
            out.append(PyComplex::from_doubles(py, value[0], value[1]))?;
        }
        Ok(out.into_any().unbind())
    }

    /// Zero-copy SoA sweep into writable `float64` buffers.
    fn sweep_into(
        &self,
        py: Python<'_>,
        omegas: &Bound<'_, PyAny>,
        out_re: &Bound<'_, PyAny>,
        out_im: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let omegas = read_f64s(omegas)?;
        let (re, im) = output_spans(out_re, out_im, omegas.len())?;
        let values = {
            py.detach(|| self.plan.sweep(&omegas))
                .map_err(|e| value(e.to_string()))?
        };
        copy_to_spans(&values, re, im)
    }

    /// Allocating corner sweep (`n_corners * n_freq` complex values).
    fn sweep_corners(
        &self,
        py: Python<'_>,
        corners: &Bound<'_, PyAny>,
        n_corners: usize,
        omegas: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let corners = read_f64s(corners)?;
        let omegas = read_f64s(omegas)?;
        let values = {
            py.detach(|| self.plan.sweep_corners(&corners, n_corners, &omegas))
                .map_err(|e| value(e.to_string()))?
        };
        let out = PyList::empty(py);
        for value in values {
            out.append(PyComplex::from_doubles(py, value[0], value[1]))?;
        }
        Ok(out.into_any().unbind())
    }

    /// Zero-copy corner sweep into SoA buffers (corner-major).
    fn sweep_corners_into(
        &self,
        py: Python<'_>,
        corners: &Bound<'_, PyAny>,
        n_corners: usize,
        omegas: &Bound<'_, PyAny>,
        out_re: &Bound<'_, PyAny>,
        out_im: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let corners = read_f64s(corners)?;
        let omegas = read_f64s(omegas)?;
        let len = n_corners * omegas.len();
        let (re, im) = output_spans(out_re, out_im, len)?;
        let values = {
            py.detach(|| self.plan.sweep_corners(&corners, n_corners, &omegas))
                .map_err(|e| value(e.to_string()))?
        };
        copy_to_spans(&values, re, im)
    }
}
