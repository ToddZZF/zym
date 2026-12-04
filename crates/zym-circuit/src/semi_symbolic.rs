//! Tier 2: exact semi-symbolic `H(s)` for high-order netlists.
//!
//! Values are rationalized once and stamped directly into `CsrMatrix<SPoly>`
//! (`a0 + a1*s` per entry); the modular Markowitz/NTT/CRT MNA pipeline then
//! recovers exact integer numerator/denominator vectors. No Arena node is
//! created while stamping.

use malachite_base::num::arithmetic::traits::Gcd;
use malachite_nz::integer::Integer;
use zym_core::{Arena, BigArena, ExprId, RegionKind, SymbolId};
use zym_linalg::{solve_with_plan_cached, FourierPlan, MnaPlan, MnaReport, MnaSystem};
use zym_poly::mpoly::MPoly;

use crate::netlist::{Netlist, NodeId};
use crate::stamp::stamp_spoly;
use crate::CircuitError;

/// Exact transfer function with integer coefficients (ascending degree).
#[derive(Clone, Debug)]
pub struct SemiSymbolicTransfer {
    pub numer: Vec<Integer>,
    pub denom: Vec<Integer>,
    /// Fill-in / plan / prime diagnostics from the MNA pipeline. For a
    /// differential output this is the primary-node report; `numer`/`denom`
    /// already contain the exact differential transfer.
    pub report: MnaReport,
}

impl SemiSymbolicTransfer {
    /// Degree of the denominator (`0` for an empty polynomial).
    pub fn order(&self) -> usize {
        self.denom.len().saturating_sub(1)
    }

    /// Converts the exact numerator to an expression in `freq`.
    pub fn numer_expr(&self, arena: &Arena, freq: SymbolId) -> Result<ExprId, CircuitError> {
        integer_poly_expr(arena, &self.numer, freq)
    }

    /// Converts the exact denominator to an expression in `freq`.
    pub fn denom_expr(&self, arena: &Arena, freq: SymbolId) -> Result<ExprId, CircuitError> {
        integer_poly_expr(arena, &self.denom, freq)
    }

    /// `numer(s) / denom(s)` as one exact expression.
    pub fn to_expr(&self, arena: &Arena, freq: SymbolId) -> Result<ExprId, CircuitError> {
        let num = self.numer_expr(arena, freq)?;
        let den = self.denom_expr(arena, freq)?;
        let inv = arena.pow(RegionKind::Base, den, arena.int(RegionKind::Base, -1));
        Ok(arena.mul(RegionKind::Base, &[num, inv]))
    }
}

fn integer_poly_expr(
    arena: &Arena,
    coeffs: &[Integer],
    freq: SymbolId,
) -> Result<ExprId, CircuitError> {
    let kind = RegionKind::Base;
    let s = arena.intern_sym(kind, freq);
    let big = &arena.base_big;
    let mut terms = Vec::new();
    for (degree, coeff) in coeffs.iter().enumerate() {
        if *coeff == 0 {
            continue;
        }
        let c = zym_linalg::integer_to_coeff8(coeff.clone(), big);
        let c = arena.intern_int(kind, c);
        if degree == 0 {
            terms.push(c);
        } else {
            let power = if degree == 1 {
                s
            } else {
                arena.pow(kind, s, arena.int(kind, degree as i64))
            };
            terms.push(arena.mul(kind, &[c, power]));
        }
    }
    Ok(if terms.is_empty() {
        ExprId::ZERO
    } else {
        arena.add(kind, &terms)
    })
}

fn dense_integer(poly: &MPoly, big: &BigArena) -> Result<Vec<Integer>, CircuitError> {
    let mut vars = vec![0u64; 1];
    let mut max_degree = 0usize;
    for i in 0..poly.len() {
        poly.ctx.unpack(poly.exps_of(i), &mut vars);
        max_degree = max_degree.max(vars[0] as usize);
    }
    let mut out = vec![Integer::from(0u32); max_degree + 1];
    for i in 0..poly.len() {
        poly.ctx.unpack(poly.exps_of(i), &mut vars);
        let coeff = poly
            .coeff_of(i)
            .to_integer(big)
            .ok_or(CircuitError::NonRationalValue)?;
        out[vars[0] as usize] = coeff;
    }
    while out.len() > 1 && out.last() == Some(&Integer::from(0u32)) {
        out.pop();
    }
    Ok(out)
}

fn dense_trim(mut values: Vec<Integer>) -> Vec<Integer> {
    while values.len() > 1 && values.last() == Some(&Integer::from(0u32)) {
        values.pop();
    }
    values
}

fn subtract_dense(a: &[Integer], b: &[Integer]) -> Vec<Integer> {
    let len = a.len().max(b.len());
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let av = a.get(i).cloned().unwrap_or_else(|| Integer::from(0u32));
        let bv = b.get(i).cloned().unwrap_or_else(|| Integer::from(0u32));
        out.push(av - bv);
    }
    dense_trim(out)
}

/// Divides both vectors by their common integer content and makes the
/// denominator leading coefficient positive.
fn joint_primitive(mut num: Vec<Integer>, mut den: Vec<Integer>) -> (Vec<Integer>, Vec<Integer>) {
    let mut g = Integer::from(0u32);
    for v in num.iter().chain(den.iter()) {
        if *v != 0 {
            let a = if *v < 0 { -v.clone() } else { v.clone() };
            g = Integer::from(g.gcd(a));
        }
    }
    if g != 1 && g != 0 {
        for v in num.iter_mut().chain(den.iter_mut()) {
            *v = &*v / &g;
        }
    }
    if den.last().map(|v| *v < 0).unwrap_or(false) {
        for v in num.iter_mut().chain(den.iter_mut()) {
            *v = -v.clone();
        }
    }
    (dense_trim(num), dense_trim(den))
}

fn transfer_vectors(
    report: &MnaReport,
    big: &BigArena,
) -> Result<(Vec<Integer>, Vec<Integer>), CircuitError> {
    Ok((
        dense_integer(&report.transfer.num, big)?,
        dense_integer(&report.transfer.den, big)?,
    ))
}

fn solve_with_plan(
    plan: &MnaPlan,
    sys: &MnaSystem,
    out_p: NodeId,
    out_n: NodeId,
    arena: &Arena,
) -> Result<SemiSymbolicTransfer, CircuitError> {
    let mut cache = None;
    solve_with_plan_and_cache(plan, sys, out_p, out_n, arena, &mut cache)
}

fn solve_with_plan_and_cache(
    plan: &MnaPlan,
    sys: &MnaSystem,
    out_p: NodeId,
    out_n: NodeId,
    arena: &Arena,
    fourier: &mut Option<FourierPlan>,
) -> Result<SemiSymbolicTransfer, CircuitError> {
    let big = &arena.base_big;
    let p_index = out_p.0.checked_sub(1).map(|i| i as usize);
    let n_index = out_n.0.checked_sub(1).map(|i| i as usize);
    let Some(p_index) = p_index else {
        return Err(CircuitError::Shape(
            "semi-symbolic output cannot be GND-only".into(),
        ));
    };
    let report = solve_with_plan_cached(plan, sys, p_index, arena, fourier)?;
    let (numer, denom) = transfer_vectors(&report, big)?;
    if let Some(n_index) = n_index {
        let n_report = solve_with_plan_cached(plan, sys, n_index, arena, fourier)?;
        let (n_numer, n_denom) = transfer_vectors(&n_report, big)?;
        // Both denominators are scalar multiples of det(Y). Cancel that
        // common polynomial exactly: Dp = D0, Dn = c*D0 with rational c, so
        // H = (Np*lc_n - Nn*lc_p) / (Dp*lc_n). This avoids relying on the
        // per-transfer joint content normalization choosing the same scalar.
        let lc_p = denom.last().cloned().unwrap_or_else(|| Integer::from(1u32));
        let lc_n = n_denom
            .last()
            .cloned()
            .unwrap_or_else(|| Integer::from(1u32));
        if lc_p == 0 || lc_n == 0 {
            return Err(CircuitError::Singular);
        }
        if (0..denom.len().max(n_denom.len())).any(|i| {
            let dp = denom.get(i).cloned().unwrap_or_else(|| Integer::from(0u32));
            let dn = n_denom
                .get(i)
                .cloned()
                .unwrap_or_else(|| Integer::from(0u32));
            &dp * &lc_n != &dn * &lc_p
        }) {
            return Err(CircuitError::Unsupported(
                "differential denominators are not scalar multiples".into(),
            ));
        }
        let scaled_p: Vec<Integer> = numer.iter().map(|v| v * &lc_n).collect();
        let scaled_n: Vec<Integer> = n_numer.iter().map(|v| v * &lc_p).collect();
        let numerator = subtract_dense(&scaled_p, &scaled_n);
        let denominator: Vec<Integer> = denom.iter().map(|v| v * &lc_n).collect();
        let (numerator, denominator) = joint_primitive(numerator, denominator);
        return Ok(SemiSymbolicTransfer {
            numer: numerator,
            denom: denominator,
            report,
        });
    }
    Ok(SemiSymbolicTransfer {
        numer,
        denom,
        report,
    })
}

/// Solves a netlist exactly with the semi-symbolic pipeline.
pub fn solve_semi_symbolic(
    arena: &Arena,
    netlist: &Netlist,
    out_p: NodeId,
    out_n: NodeId,
) -> Result<SemiSymbolicTransfer, CircuitError> {
    let sys = stamp_spoly(netlist, &arena.base_big)?;
    let plan = MnaPlan::compile(&sys)?;
    solve_with_plan(&plan, &sys, out_p, out_n, arena)
}

/// A cached topology plan: compile once, re-solve after value updates with no
/// re-ordering and no symbolic factorization.
#[derive(Debug)]
pub struct SemiSymbolicPlan {
    netlist: Netlist,
    plan: MnaPlan,
    out_p: NodeId,
    out_n: NodeId,
    /// Cached FFT length + prime list; reused across value updates, which is
    /// what makes the second and later solves faster than a fresh solve.
    fourier: std::sync::Mutex<Option<FourierPlan>>,
}

impl Clone for SemiSymbolicPlan {
    fn clone(&self) -> Self {
        let fourier = self
            .fourier
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        Self {
            netlist: self.netlist.clone(),
            plan: self.plan.clone(),
            out_p: self.out_p,
            out_n: self.out_n,
            fourier: std::sync::Mutex::new(fourier),
        }
    }
}

impl SemiSymbolicPlan {
    /// Compiles the Markowitz ordering and static slot schedule once.
    pub fn compile(
        arena: &Arena,
        netlist: &Netlist,
        out_p: NodeId,
        out_n: NodeId,
    ) -> Result<Self, CircuitError> {
        let sys = stamp_spoly(netlist, &arena.base_big)?;
        let plan = MnaPlan::compile(&sys)?;
        Ok(Self {
            netlist: netlist.clone(),
            plan,
            out_p,
            out_n,
            fourier: std::sync::Mutex::new(None),
        })
    }

    pub fn plan(&self) -> &MnaPlan {
        &self.plan
    }

    pub fn netlist(&self) -> &Netlist {
        &self.netlist
    }

    /// Re-solves with the netlist's current values.
    pub fn solve(&self, arena: &Arena) -> Result<SemiSymbolicTransfer, CircuitError> {
        let sys = stamp_spoly(&self.netlist, &arena.base_big)?;
        let mut cache = self.fourier.lock().unwrap_or_else(|e| e.into_inner());
        solve_with_plan_and_cache(&self.plan, &sys, self.out_p, self.out_n, arena, &mut cache)
    }

    /// Re-solves after applying one numeric value per element.
    pub fn solve_with_values(
        &self,
        arena: &Arena,
        values: &[f64],
    ) -> Result<SemiSymbolicTransfer, CircuitError> {
        let mut netlist = self.netlist.clone();
        netlist.apply_values(values)?;
        let sys = stamp_spoly(&netlist, &arena.base_big)?;
        let mut cache = self.fourier.lock().unwrap_or_else(|e| e.into_inner());
        solve_with_plan_and_cache(&self.plan, &sys, self.out_p, self.out_n, arena, &mut cache)
    }

    /// Re-solves after applying exact rational values.
    pub fn solve_with_rational_values(
        &self,
        arena: &Arena,
        values: &[(i64, i64)],
    ) -> Result<SemiSymbolicTransfer, CircuitError> {
        let mut netlist = self.netlist.clone();
        netlist.apply_rational_values(values)?;
        let sys = stamp_spoly(&netlist, &arena.base_big)?;
        let mut cache = self.fourier.lock().unwrap_or_else(|e| e.into_inner());
        solve_with_plan_and_cache(&self.plan, &sys, self.out_p, self.out_n, arena, &mut cache)
    }
}
