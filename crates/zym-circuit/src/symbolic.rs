//! Tier 1: full-symbolic and parametric MNA.
//!
//! Stamps directly into [`SymMatrix`] and reuses the C1 guarded solver, so the
//! returned transfer function carries its non-degeneracy conditions. The same
//! symbolic result feeds the fused sensitivity compiler (one `FlatProgram` for
//! `H` and every `∂H/∂p`, evaluated through the Phase 7B Micro-JIT).

use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_linalg::{BranchConfig, GuardedSolveResult, SolveBranch, SymMatrix};

use crate::netlist::{ElemValue, Element, Netlist, NodeId, GND};
use crate::stamp::{stamp_symbolic, ResistorStamp};
use crate::CircuitError;

/// Tier-1 solve options.
#[derive(Clone, Copy, Debug, Default)]
pub struct SymbolicSolveOptions {
    pub resistor: ResistorStamp,
}

/// A guard-carrying transfer expression.
#[derive(Clone, Debug)]
pub struct GuardedTransfer {
    /// `V(out_p) - V(out_n)` with the selected source normalized to the
    /// requested excitation.
    pub expr: ExprId,
    /// Denominator/pivot conditions assumed nonzero.
    pub non_degeneracy: Vec<ExprId>,
}

/// A fused `[H, ∂H/∂p_0, ...]` programme and its symbolic guards.
#[derive(Clone, Debug)]
pub struct CompiledSensitivity {
    pub program: zym_jit::CompiledProgram,
    pub non_degeneracy: Vec<ExprId>,
    pub n_params: usize,
}

fn map_linalg(e: zym_linalg::LinalgError) -> CircuitError {
    match e {
        zym_linalg::LinalgError::CapacityExceeded => CircuitError::CapacityExceeded,
        zym_linalg::LinalgError::Unsupported => {
            CircuitError::Unsupported("symbolic MNA shape".into())
        }
    }
}

fn output_expr(arena: &Arena, solution: &[ExprId], out_p: NodeId, out_n: NodeId) -> ExprId {
    let get = |node: NodeId| -> ExprId {
        if node == GND {
            ExprId::ZERO
        } else {
            solution[node.0 as usize - 1]
        }
    };
    let p = get(out_p);
    let n = get(out_n);
    if n == ExprId::ZERO {
        p
    } else {
        arena.sub(RegionKind::Base, p, n)
    }
}

/// Strict symbolic solve (`A x = b`); errors when the system is singular or
/// not uniquely solvable.
pub fn solve_symbolic(
    arena: &Arena,
    netlist: &Netlist,
    freq: SymbolId,
    opts: SymbolicSolveOptions,
) -> Result<Vec<ExprId>, CircuitError> {
    let (matrix, rhs) = stamp_symbolic(arena, netlist, freq, opts.resistor)?;
    solve_matrix(arena, &matrix, &rhs)
}

/// Convenience alias with default options.
pub fn solve_symbolic_default(
    arena: &Arena,
    netlist: &Netlist,
    freq: SymbolId,
) -> Result<Vec<ExprId>, CircuitError> {
    solve_symbolic(arena, netlist, freq, SymbolicSolveOptions::default())
}

/// Guarded symbolic solve; `None` when the generic system is singular.
pub fn solve_symbolic_guarded(
    arena: &Arena,
    netlist: &Netlist,
    freq: SymbolId,
    opts: SymbolicSolveOptions,
) -> Result<Option<GuardedSolveResult>, CircuitError> {
    let (matrix, rhs) = stamp_symbolic(arena, netlist, freq, opts.resistor)?;
    matrix.solve_guarded(arena, &rhs).map_err(map_linalg)
}

/// Enumerates the generic solution and finitely many singular branches.
pub fn solve_symbolic_branched(
    arena: &Arena,
    netlist: &Netlist,
    freq: SymbolId,
    opts: SymbolicSolveOptions,
    cfg: BranchConfig,
) -> Result<Vec<SolveBranch>, CircuitError> {
    let (matrix, rhs) = stamp_symbolic(arena, netlist, freq, opts.resistor)?;
    matrix.solve_branched(arena, &rhs, cfg).map_err(map_linalg)
}

/// Solves `V(out_p) - V(out_n)` with the first independent source set to
/// `excitation` and every other independent source zeroed.
pub fn transfer_function(
    arena: &Arena,
    netlist: &Netlist,
    out_p: NodeId,
    out_n: NodeId,
    freq: SymbolId,
    excitation: ExprId,
    opts: SymbolicSolveOptions,
) -> Result<GuardedTransfer, CircuitError> {
    transfer_function_with_source(arena, netlist, out_p, out_n, freq, excitation, None, opts)
}

/// Transfer extraction with an explicit source element index.
pub fn transfer_function_with_source(
    arena: &Arena,
    netlist: &Netlist,
    out_p: NodeId,
    out_n: NodeId,
    freq: SymbolId,
    excitation: ExprId,
    source: Option<usize>,
    opts: SymbolicSolveOptions,
) -> Result<GuardedTransfer, CircuitError> {
    let mut net = netlist.clone();
    let source = source
        .or_else(|| net.elements().iter().position(Element::is_excitation))
        .ok_or(CircuitError::Empty)?;
    if out_p.0 >= net.nodes() || out_n.0 >= net.nodes() {
        return Err(CircuitError::Shape("output node out of range".into()));
    }
    if source >= net.elements().len() || !net.elements()[source].is_excitation() {
        return Err(CircuitError::Shape(
            "transfer source is not an independent source".into(),
        ));
    }
    for (index, element) in net.elements_mut().iter_mut().enumerate() {
        if element.is_excitation() {
            let value = if index == source {
                ElemValue::Expr(excitation)
            } else {
                ElemValue::Rational(0, 1)
            };
            element.set_value(value);
        }
    }
    let guarded = solve_symbolic_guarded(arena, &net, freq, opts)?.ok_or(CircuitError::Singular)?;
    Ok(GuardedTransfer {
        expr: output_expr(arena, &guarded.solution, out_p, out_n),
        non_degeneracy: guarded.non_degeneracy,
    })
}

/// Compiles `[H, ∂H/∂p_0, ..., ∂H/∂p_k]` into one fused programme.
///
/// `freq` is the per-point variable; `params` are per-sweep scalar parameters.
/// The transfer is normalized to a unit excitation at the first independent
/// source.
pub fn compile_transfer_with_sensitivities(
    arena: &Arena,
    netlist: &Netlist,
    out_p: NodeId,
    out_n: NodeId,
    freq: SymbolId,
    params: &[SymbolId],
    opts: SymbolicSolveOptions,
) -> Result<CompiledSensitivity, CircuitError> {
    let transfer = transfer_function(arena, netlist, out_p, out_n, freq, ExprId::ONE, opts)?;
    let mut outputs = Vec::with_capacity(params.len() + 1);
    outputs.push(transfer.expr);
    for &param in params {
        let derivative = zym_rules::diff(arena, transfer.expr, param);
        let simplified = zym_rules::simplify(arena, derivative);
        outputs.push(simplified);
    }
    let program = zym_jit::compile_multi(arena, &outputs, &[freq], params)?;
    Ok(CompiledSensitivity {
        program: zym_jit::CompiledProgram::from_program(program),
        non_degeneracy: transfer.non_degeneracy,
        n_params: params.len(),
    })
}

fn solve_matrix(
    arena: &Arena,
    matrix: &SymMatrix,
    rhs: &[ExprId],
) -> Result<Vec<ExprId>, CircuitError> {
    zym_linalg::sym_solve(arena, matrix, rhs).ok_or(CircuitError::Singular)
}
