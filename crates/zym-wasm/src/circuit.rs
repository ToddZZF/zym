//! WebAssembly bindings for the direct sparse circuit engine.

use std::sync::Arc;

use wasm_bindgen::prelude::*;
use zym_circuit::{AcPlanOptions, ElemValue, Netlist, NodeId, SparseAcPlan, SymbolicSolveOptions};
use zym_core::{ExprId, SymbolId};

use crate::context::{CtxState, ZymContext};
use crate::error::{invalid, Result};
use crate::expr::{borrow, coerce, expr_symbol, ZymExpr};

fn elem_value(ctx: &Arc<CtxState>, value: &JsValue, what: &str) -> Result<ElemValue> {
    if let Some(expr) = borrow(value) {
        if !Arc::ptr_eq(&expr.ctx, ctx) {
            return Err(invalid(format!("{what} must belong to this ZymContext")));
        }
        return Ok(ElemValue::Expr(expr.id));
    }
    if let Some(v) = value.as_f64() {
        if !v.is_finite() {
            return Err(invalid(format!("{what} must be finite")));
        }
        if v.fract() == 0.0 && v.abs() < 9.0e15 {
            return Ok(ElemValue::Rational(v as i64, 1));
        }
        return Ok(ElemValue::Numeric(v));
    }
    Err(invalid(format!("{what} must be a number or ZymExpr")))
}

fn freq_symbol(expr: &ZymExpr) -> Result<SymbolId> {
    let arena = expr.ctx.read()?;
    expr_symbol(&arena, expr.id).map_err(|_| invalid("freq must be a single symbol"))
}

fn f64_array(values: &[f64]) -> js_sys::Float64Array {
    js_sys::Float64Array::from(values)
}

fn complex_pair(result: &[zym_jit::interp::Complex64], py: ()) -> js_sys::Array {
    let _ = py;
    let re: Vec<f64> = result.iter().map(|v| v[0]).collect();
    let im: Vec<f64> = result.iter().map(|v| v[1]).collect();
    let out = js_sys::Array::new();
    out.push(&f64_array(&re));
    out.push(&f64_array(&im));
    out
}

fn read_f64_array(values: &js_sys::Float64Array) -> Vec<f64> {
    values.to_vec()
}

/// A compact integer-node netlist builder.
#[wasm_bindgen]
pub struct ZymNetlist {
    ctx: Arc<CtxState>,
    net: Netlist,
}

impl ZymNetlist {
    fn ctx_value(&self, value: &JsValue, what: &str) -> Result<ElemValue> {
        elem_value(&self.ctx, value, what)
    }
}

#[wasm_bindgen]
impl ZymNetlist {
    /// `new ZymNetlist(ctx)`.
    #[wasm_bindgen(constructor)]
    pub fn new(ctx: &ZymContext) -> ZymNetlist {
        Self {
            ctx: Arc::clone(&ctx.state),
            net: Netlist::new(),
        }
    }

    /// Interns a named node (`"0"` / `"gnd"` is the ground).
    pub fn node(&mut self, name: &str) -> u32 {
        self.net.node(name).0
    }

    #[wasm_bindgen(js_name = addNode)]
    pub fn add_node(&mut self) -> u32 {
        self.net.add_node().0
    }

    #[wasm_bindgen(getter, js_name = numNodes)]
    pub fn num_nodes(&self) -> u32 {
        self.net.nodes()
    }

    #[wasm_bindgen(getter, js_name = numBranches)]
    pub fn num_branches(&self) -> u32 {
        self.net.branches()
    }

    #[wasm_bindgen(getter, js_name = numUnknowns)]
    pub fn num_unknowns(&self) -> usize {
        self.net.unknowns()
    }

    #[wasm_bindgen(getter, js_name = numElements)]
    pub fn num_elements(&self) -> usize {
        self.net.elements().len()
    }

    #[wasm_bindgen(js_name = addResistor)]
    pub fn add_resistor(&mut self, p: u32, n: u32, val: JsValue) -> Result<usize> {
        let val = self.ctx_value(&val, "resistor")?;
        Ok(self.net.add_resistor(NodeId(p), NodeId(n), val))
    }

    #[wasm_bindgen(js_name = addConductance)]
    pub fn add_conductance(&mut self, p: u32, n: u32, val: JsValue) -> Result<usize> {
        let val = self.ctx_value(&val, "conductance")?;
        Ok(self.net.add_conductance(NodeId(p), NodeId(n), val))
    }

    #[wasm_bindgen(js_name = addCapacitor)]
    pub fn add_capacitor(&mut self, p: u32, n: u32, val: JsValue) -> Result<usize> {
        let val = self.ctx_value(&val, "capacitor")?;
        Ok(self.net.add_capacitor(NodeId(p), NodeId(n), val))
    }

    #[wasm_bindgen(js_name = addInductor)]
    pub fn add_inductor(&mut self, p: u32, n: u32, val: JsValue) -> Result<usize> {
        let val = self.ctx_value(&val, "inductor")?;
        Ok(self.net.add_inductor(NodeId(p), NodeId(n), val))
    }

    #[wasm_bindgen(js_name = addVccs)]
    pub fn add_vccs(
        &mut self,
        out_p: u32,
        out_n: u32,
        ctrl_p: u32,
        ctrl_n: u32,
        val: JsValue,
    ) -> Result<usize> {
        let val = self.ctx_value(&val, "VCCS gain")?;
        Ok(self.net.add_vccs(
            NodeId(out_p),
            NodeId(out_n),
            NodeId(ctrl_p),
            NodeId(ctrl_n),
            val,
        ))
    }

    #[wasm_bindgen(js_name = addVcvs)]
    pub fn add_vcvs(
        &mut self,
        out_p: u32,
        out_n: u32,
        ctrl_p: u32,
        ctrl_n: u32,
        val: JsValue,
    ) -> Result<usize> {
        let val = self.ctx_value(&val, "VCVS gain")?;
        Ok(self.net.add_vcvs(
            NodeId(out_p),
            NodeId(out_n),
            NodeId(ctrl_p),
            NodeId(ctrl_n),
            val,
        ))
    }

    #[wasm_bindgen(js_name = addOpamp)]
    pub fn add_opamp(&mut self, in_p: u32, in_n: u32, out: u32) -> usize {
        self.net.add_opamp(NodeId(in_p), NodeId(in_n), NodeId(out))
    }

    #[wasm_bindgen(js_name = addVsrc)]
    pub fn add_vsrc(&mut self, p: u32, n: u32, val: JsValue) -> Result<usize> {
        let val = self.ctx_value(&val, "voltage source")?;
        Ok(self.net.add_vsrc(NodeId(p), NodeId(n), val))
    }

    #[wasm_bindgen(js_name = addIsrc)]
    pub fn add_isrc(&mut self, p: u32, n: u32, val: JsValue) -> Result<usize> {
        let val = self.ctx_value(&val, "current source")?;
        Ok(self.net.add_isrc(NodeId(p), NodeId(n), val))
    }

    #[wasm_bindgen(js_name = applyValues)]
    pub fn apply_values(&mut self, values: &js_sys::Float64Array) -> Result<()> {
        self.net
            .apply_values(&values.to_vec())
            .map_err(|e| invalid(e.to_string()))
    }

    /// Guarded transfer `{ expr, nonDegeneracy }` or `null`.
    #[wasm_bindgen(js_name = solveSymbolicGuarded)]
    pub fn solve_symbolic_guarded(
        &self,
        out_p: u32,
        out_n: u32,
        freq: &ZymExpr,
        excitation: Option<ZymExpr>,
    ) -> Result<JsValue> {
        if !Arc::ptr_eq(&freq.ctx, &self.ctx) {
            return Err(invalid("freq must belong to this ZymContext"));
        }
        let freq = freq_symbol(freq)?;
        let excitation = match excitation {
            Some(expr) => {
                if !Arc::ptr_eq(&expr.ctx, &self.ctx) {
                    return Err(invalid("excitation must belong to this ZymContext"));
                }
                expr.id
            }
            None => ExprId::ONE,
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
                SymbolicSolveOptions::default(),
            )
            .map_err(|e| invalid(e.to_string()))?
        };
        let obj = js_sys::Object::new();
        let expr = ZymExpr::new(Arc::clone(&self.ctx), transfer.expr);
        js_sys::Reflect::set(&obj, &JsValue::from_str("expr"), &expr.into())
            .map_err(|_| invalid("cannot build guarded result"))?;
        let guards = js_sys::Array::new();
        for id in transfer.non_degeneracy {
            guards.push(&ZymExpr::new(Arc::clone(&self.ctx), id).into());
        }
        js_sys::Reflect::set(&obj, &JsValue::from_str("nonDegeneracy"), &guards)
            .map_err(|_| invalid("cannot build guarded result"))?;
        Ok(obj.into())
    }

    /// Compiles the sparse complex AC topology plan.
    #[wasm_bindgen(js_name = compileAcPlan)]
    pub fn compile_ac_plan(
        &self,
        out_p: u32,
        out_n: u32,
        excitation: Option<usize>,
        gmin: Option<f64>,
    ) -> Result<ZymAcPlan> {
        let plan = SparseAcPlan::compile(
            &self.net,
            AcPlanOptions {
                out_p: NodeId(out_p),
                out_n: NodeId(out_n),
                excitation,
                gmin: gmin.unwrap_or(0.0),
            },
        )
        .map_err(|e| invalid(e.to_string()))?;
        Ok(ZymAcPlan { plan })
    }
}

/// A compiled sparse complex AC plan.
#[wasm_bindgen]
pub struct ZymAcPlan {
    plan: SparseAcPlan,
}

#[wasm_bindgen]
impl ZymAcPlan {
    #[wasm_bindgen(getter)]
    pub fn unknowns(&self) -> usize {
        self.plan.unknowns()
    }

    #[wasm_bindgen(getter)]
    pub fn slots(&self) -> usize {
        self.plan.slots()
    }

    #[wasm_bindgen(getter)]
    pub fn fill(&self) -> usize {
        self.plan.fill()
    }

    #[wasm_bindgen(getter, js_name = valueCount)]
    pub fn value_count(&self) -> usize {
        self.plan.value_count()
    }

    /// `sweep(omegas)` → `[re: Float64Array, im: Float64Array]`.
    pub fn sweep(&self, omegas: &js_sys::Float64Array) -> Result<js_sys::Array> {
        let values = self
            .plan
            .sweep(&read_f64_array(omegas))
            .map_err(|e| invalid(e.to_string()))?;
        Ok(complex_pair(&values, ()))
    }

    /// Zero-copy SoA sweep into caller-owned arrays.
    #[wasm_bindgen(js_name = sweepInto)]
    pub fn sweep_into(
        &self,
        omegas: &js_sys::Float64Array,
        out_re: &js_sys::Float64Array,
        out_im: &js_sys::Float64Array,
    ) -> Result<()> {
        let omegas = read_f64_array(omegas);
        let mut re = out_re.to_vec();
        let mut im = out_im.to_vec();
        self.plan
            .sweep_into(&omegas, &mut re, &mut im)
            .map_err(|e| invalid(e.to_string()))?;
        out_re.copy_from(&re);
        out_im.copy_from(&im);
        Ok(())
    }

    /// `sweepCorners(corners, nCorners, omegas)` → `[re, im]` (corner-major).
    #[wasm_bindgen(js_name = sweepCorners)]
    pub fn sweep_corners(
        &self,
        corners: &js_sys::Float64Array,
        n_corners: usize,
        omegas: &js_sys::Float64Array,
    ) -> Result<js_sys::Array> {
        let values = self
            .plan
            .sweep_corners(&corners.to_vec(), n_corners, &omegas.to_vec())
            .map_err(|e| invalid(e.to_string()))?;
        Ok(complex_pair(&values, ()))
    }
}

/// Kept for the `coerce` used by future builder overloads.
#[allow(dead_code)]
fn _coerce(ctx: &Arc<CtxState>, arena: &zym_core::Arena, v: &JsValue) -> Result<ExprId> {
    coerce(arena, ctx, v, "value")
}
