//! Symbolic [`Context`]s.
//!
//! An [`Arena`] is a single hash-consed expression universe: expression ids are
//! only meaningful inside the arena that produced them. A [`Context`] therefore
//! owns one arena behind an `RwLock` (readers dominate: interning is lock-free),
//! and every [`PyExpr`] carries a cheap `Arc` to its owning context so mixing
//! two contexts is a clean `ValueError` instead of a dangling id read.
//!
//! A process-wide *default* context backs the module-level functions
//! (`zym.symbols`, `zym.parse`, `zym.simplify_batch`, ...), so interactive use
//! needs no boilerplate, while `with zym.Context() as ctx:` gives an isolated
//! universe for tests and for callers that want to drop everything at once.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

use pyo3::prelude::*;
use pyo3::types::PyDict;
use zym_core::{Arena, Assumptions, ExprId, RegionKind, SymbolAttributes, SymbolId};

use crate::error::{runtime, value};
use crate::expr::PyExpr;

/// Shared, immutable-identity state of one context.
pub(crate) struct CtxState {
    /// Unique context identity used to reject cross-context expressions.
    pub id: u64,
    /// The expression universe. Cloned `Arc`s let a GIL-released worker lock
    /// the arena inside the detached closure.
    pub arena: Arc<RwLock<Arena>>,
    /// Stack of active `with ctx.assuming(...)` blocks (union of the bits).
    assumptions: Mutex<Vec<Assumptions>>,
    /// Requested decimal precision for explicit `Float` leaves.
    ///
    /// Step 1 still evaluates at binary64; the metadata is retained so Step 2
    /// can switch to multi-precision without changing the public surface.
    float_dps: Mutex<HashMap<ExprId, u32>>,
    /// Monotonic counter behind `Context.fresh_symbol`.
    fresh: AtomicU64,
}

impl CtxState {
    fn new(shards: usize) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            arena: Arc::new(RwLock::new(Arena::new(shards))),
            assumptions: Mutex::new(Vec::new()),
            float_dps: Mutex::new(HashMap::new()),
            fresh: AtomicU64::new(0),
        }
    }

    /// Records the requested decimal precision of a float leaf.
    pub(crate) fn set_float_dps(&self, id: ExprId, dps: u32) {
        if dps == 15 {
            return;
        }
        if let Ok(mut map) = self.float_dps.lock() {
            if map.len() < 1_000_000 {
                map.insert(id, dps);
            }
        }
    }

    /// Requested decimal precision of a float leaf (binary64 default `15`).
    pub(crate) fn float_dps(&self, id: ExprId) -> u32 {
        self.float_dps
            .lock()
            .ok()
            .and_then(|map| map.get(&id).copied())
            .unwrap_or(15)
    }

    /// Read guard over the arena.
    pub(crate) fn read(&self) -> PyResult<RwLockReadGuard<'_, Arena>> {
        self.arena
            .read()
            .map_err(|_| runtime("zym context arena lock was poisoned"))
    }

    /// Write guard over the arena (batch simplification and circuit folding
    /// take `&mut Arena`).
    pub(crate) fn write(&self) -> PyResult<RwLockWriteGuard<'_, Arena>> {
        self.arena
            .write()
            .map_err(|_| runtime("zym context arena lock was poisoned"))
    }

    /// Assumption bits of every active `assuming(...)` block.
    pub(crate) fn active_assumptions(&self) -> Assumptions {
        let stack = self.assumptions.lock().unwrap_or_else(|e| e.into_inner());
        stack
            .iter()
            .fold(Assumptions::NONE, |acc, &a| Assumptions(acc.0 | a.0))
    }

    /// Registers (or looks up) `name` with the context's active assumptions.
    ///
    /// Symbol attributes are immutable after first registration, so requesting
    /// assumptions for an already-registered symbol raises instead of panicking
    /// inside the engine.
    pub(crate) fn symbol(&self, arena: &Arena, name: &str) -> PyResult<SymbolId> {
        let requested = self.active_assumptions();
        if requested == Assumptions::NONE {
            return Ok(arena.symbol(name));
        }
        let closed = requested.closed().map_err(|e| value(e.to_string()))?;
        match arena.symbols.lookup(name) {
            Some(id) => {
                let have = SymbolAttributes::assumptions(arena.symbols.attrs(id));
                if have.contains(closed) {
                    Ok(id)
                } else {
                    Err(value(format!(
                        "symbol `{name}` is already registered with assumptions {have:?}; \
                         assumptions are immutable, create it inside the `assuming(...)` block"
                    )))
                }
            }
            None => Ok(arena.symbols.intern_with_assumptions(name, closed)),
        }
    }
}

/// The process-wide default context.
static GLOBAL: OnceLock<Arc<CtxState>> = OnceLock::new();

/// Shared handle to the default context (used by the module-level functions).
pub(crate) fn global_state() -> Arc<CtxState> {
    GLOBAL.get_or_init(|| Arc::new(CtxState::new(8))).clone()
}

/// Handle to the default context.
pub(crate) fn global_context() -> Context {
    Context {
        state: global_state(),
    }
}

/// An isolated expression universe.
///
/// ```python
/// with zym.Context() as ctx:
///     x, y = ctx.symbols("x y")
///     assert ctx.parse("x + y") == x + y
/// ```
#[pyclass(name = "Context", frozen, module = "zym", skip_from_py_object)]
pub struct Context {
    pub(crate) state: Arc<CtxState>,
}

impl Context {
    pub(crate) fn from_state(state: Arc<CtxState>) -> Self {
        Self { state }
    }
}

impl Clone for Context {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
        }
    }
}

/// Splits a `symbols("x y, z")` argument into names.
fn split_names(text: &str) -> Vec<&str> {
    text.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .collect()
}

/// Parses an `assuming(...)` keyword into its assumption bit.
fn assumption_bit(name: &str) -> Option<Assumptions> {
    Some(match name {
        "real" => Assumptions::REAL,
        "complex" => Assumptions::COMPLEX,
        "integer" => Assumptions::INTEGER,
        "rational" => Assumptions::RATIONAL,
        "positive" => Assumptions::POSITIVE,
        "nonnegative" => Assumptions::NONNEGATIVE,
        "negative" => Assumptions::NEGATIVE,
        "nonpositive" => Assumptions::NONPOSITIVE,
        "nonzero" => Assumptions::NONZERO,
        "finite" => Assumptions::FINITE,
        "even" => Assumptions::EVEN,
        "odd" => Assumptions::ODD,
        "zero" => Assumptions::ZERO,
        _ => return None,
    })
}

/// Assumption bits requested by an `assuming(**kwargs)` call.
pub(crate) fn assumptions_from_kwargs(kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<Assumptions> {
    let mut bits = Assumptions::NONE;
    let Some(kwargs) = kwargs else {
        return Ok(bits);
    };
    for (key, val) in kwargs.iter() {
        let name: String = key.extract()?;
        let on: bool = val.extract().unwrap_or(true);
        let Some(bit) = assumption_bit(&name) else {
            return Err(value(format!(
                "unknown assumption `{name}`; valid names: real, complex, integer, rational, \
                 positive, nonnegative, negative, nonpositive, zero, nonzero, finite, even, odd"
            )));
        };
        if on {
            bits = Assumptions(bits.0 | bit.0);
        }
    }
    Ok(bits)
}

/// `with ctx.assuming(positive=True): ...`
#[pyclass(name = "AssumptionGuard", module = "zym", unsendable)]
pub struct AssumptionGuard {
    state: Arc<CtxState>,
    bits: Assumptions,
    active: bool,
}

#[pymethods]
impl AssumptionGuard {
    fn __enter__(mut slf: PyRefMut<'_, Self>) -> PyRefMut<'_, Self> {
        slf.push();
        slf
    }

    fn __exit__(
        &mut self,
        _ty: &Bound<'_, PyAny>,
        _val: &Bound<'_, PyAny>,
        _tb: &Bound<'_, PyAny>,
    ) -> bool {
        self.pop();
        false
    }
}

impl AssumptionGuard {
    fn push(&mut self) {
        if self.active {
            return;
        }
        self.state
            .assumptions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(self.bits);
        self.active = true;
    }

    fn pop(&mut self) {
        if !self.active {
            return;
        }
        let mut stack = self
            .state
            .assumptions
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Drop the most recent identical block (nested blocks unwind in order).
        if let Some(pos) = stack.iter().rposition(|&a| a.0 == self.bits.0) {
            stack.remove(pos);
        }
        self.active = false;
    }
}

impl Drop for AssumptionGuard {
    fn drop(&mut self) {
        self.pop();
    }
}

#[pymethods]
impl Context {
    /// Creates an isolated expression universe.
    #[new]
    #[pyo3(signature = (shards=None))]
    fn new(shards: Option<usize>) -> Self {
        let shards = shards.unwrap_or(8).clamp(1, 64);
        Self::from_state(Arc::new(CtxState::new(shards)))
    }

    fn __enter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __exit__(
        &self,
        _ty: &Bound<'_, PyAny>,
        _val: &Bound<'_, PyAny>,
        _tb: &Bound<'_, PyAny>,
    ) -> bool {
        false
    }

    fn __repr__(&self) -> String {
        format!("<zym.Context #{}>", self.state.id)
    }

    /// `ctx.symbols("x y")` → `(x, y)`; a single name returns the symbol.
    fn symbols(&self, py: Python<'_>, names: &str) -> PyResult<Py<PyAny>> {
        self.symbols_impl(py, names)
    }

    /// Registers a symbol with explicit assumption keywords.
    #[pyo3(signature = (name, **kwargs))]
    fn symbol(&self, name: &str, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<PyExpr> {
        let bits = assumptions_from_kwargs(kwargs)?;
        self.symbol_with_bits(name, bits)
    }

    /// Returns a fresh symbol named `prefix + n` that cannot collide with any
    /// symbol already registered in this context.
    fn fresh_symbol(&self, prefix: &str) -> PyResult<PyExpr> {
        let arena = self.state.read()?;
        loop {
            let n = self.state.fresh.fetch_add(1, Ordering::Relaxed) + 1;
            let name = format!("{prefix}{n}");
            if arena.symbols.lookup(&name).is_some() {
                continue;
            }
            let sym = self.state.symbol(&arena, &name)?;
            return Ok(PyExpr::new(
                Arc::clone(&self.state),
                arena.intern_sym(RegionKind::Base, sym),
            ));
        }
    }

    /// Batch-compiles expressions sharing `(vars, params)` with one shared
    /// skeleton cache.
    #[pyo3(signature = (exprs, vars=None, params=None))]
    fn compile_batch(
        &self,
        py: Python<'_>,
        exprs: &Bound<'_, PyAny>,
        vars: Option<&Bound<'_, PyAny>>,
        params: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let mut expr_ids = Vec::new();
        for item in exprs.try_iter()? {
            let item = item?;
            let bound = item
                .cast::<PyExpr>()
                .map_err(|_| value("compile_batch() expressions must be Expr objects"))?;
            let expr = bound.get();
            if !Arc::ptr_eq(expr.state(), &self.state) {
                return Err(value(
                    "compile_batch() expressions must belong to this context",
                ));
            }
            expr_ids.push(expr.id());
        }
        let collect_symbols = |obj: Option<&Bound<'_, PyAny>>| -> PyResult<Vec<SymbolId>> {
            let Some(obj) = obj else {
                return Ok(Vec::new());
            };
            let mut out = Vec::new();
            for item in obj.try_iter()? {
                let item = item?;
                let bound = item
                    .cast::<PyExpr>()
                    .map_err(|_| value("compile_batch() symbol lists must contain Expr objects"))?;
                let expr = bound.get();
                if !Arc::ptr_eq(expr.state(), &self.state) {
                    return Err(value("compile_batch() symbols must belong to this context"));
                }
                let arena = self.state.read()?;
                out.push(crate::expr::expr_symbol(&arena, expr.id())?);
            }
            Ok(out)
        };
        let var_syms = collect_symbols(vars)?;
        let param_syms = collect_symbols(params)?;
        let (compiled, _stats) = {
            let arena = self.state.read()?;
            zym_circuit::compile_batch(
                &arena,
                &expr_ids,
                &var_syms,
                &param_syms,
                zym_jit::CompileConfig::default(),
            )
        };
        let out = pyo3::types::PyList::empty(py);
        for result in compiled {
            let expr = result.map_err(crate::error::from_jit)?;
            let wrapped = crate::compiled::CompiledProgram::new(expr.program().clone());
            out.append(Bound::new(py, wrapped)?)?;
        }
        Ok(out.into_any().unbind())
    }

    /// Solves a parametric (possibly nonlinear) system by triangular
    /// elimination; returns one list of `(var, value)` pairs per branch.
    fn solve_parametric(
        &self,
        py: Python<'_>,
        eqs: &Bound<'_, PyAny>,
        vars: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let eqs = crate::poly::collect_items(eqs)?;
        let vars = crate::poly::collect_items(vars)?;
        let mut eq_ids = Vec::with_capacity(eqs.len());
        let mut var_syms = Vec::with_capacity(vars.len());
        let mut var_exprs = Vec::with_capacity(vars.len());
        for eq in &eqs {
            let bound = eq.cast::<PyExpr>()?;
            let expr = bound.get();
            if !Arc::ptr_eq(expr.state(), &self.state) {
                return Err(value(
                    "solve_parametric() equations must belong to this context",
                ));
            }
            eq_ids.push(expr.id());
        }
        for var in &vars {
            let bound = var.cast::<PyExpr>()?;
            let expr = bound.get();
            if !Arc::ptr_eq(expr.state(), &self.state) {
                return Err(value(
                    "solve_parametric() variables must belong to this context",
                ));
            }
            let arena = self.state.read()?;
            var_syms.push(crate::expr::expr_symbol(&arena, expr.id())?);
            var_exprs.push(expr.clone());
        }
        let solutions = {
            let arena = self.state.read()?;
            zym_rules::solve_system_parametric(&arena, &eq_ids, &var_syms)
                .ok_or_else(|| value("parametric system is not triangularly solvable"))?
        };
        let out = pyo3::types::PyList::empty(py);
        for solution in solutions {
            let row = pyo3::types::PyList::empty(py);
            for (sym, solved) in solution {
                let var = var_exprs
                    .iter()
                    .zip(var_syms.iter())
                    .find(|(_, s)| **s == sym)
                    .map(|(e, _)| e.clone())
                    .ok_or_else(|| value("solver returned an unknown variable"))?;
                let pair = (var, PyExpr::new(Arc::clone(&self.state), solved));
                row.append(pair)?;
            }
            out.append(row)?;
        }
        Ok(out.into_any().unbind())
    }

    /// DM-decomposed parametric solve with non-degeneracy conditions.
    ///
    /// Returns one ``(dict[Expr, Expr], non_degeneracy)`` tuple per branch.
    fn solve_parametric_guarded(
        &self,
        py: Python<'_>,
        eqs: &Bound<'_, PyAny>,
        vars: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let eqs = crate::poly::collect_items(eqs)?;
        let vars = crate::poly::collect_items(vars)?;
        let mut eq_ids = Vec::with_capacity(eqs.len());
        let mut var_syms = Vec::with_capacity(vars.len());
        for eq in &eqs {
            let bound = eq.cast::<PyExpr>()?;
            let expr = bound.get();
            if !Arc::ptr_eq(expr.state(), &self.state) {
                return Err(value(
                    "solve_parametric_guarded() equations must belong to this context",
                ));
            }
            eq_ids.push(expr.id());
        }
        for var in &vars {
            let bound = var.cast::<PyExpr>()?;
            let expr = bound.get();
            if !Arc::ptr_eq(expr.state(), &self.state) {
                return Err(value(
                    "solve_parametric_guarded() variables must belong to this context",
                ));
            }
            let arena = self.state.read()?;
            var_syms.push(crate::expr::expr_symbol(&arena, expr.id())?);
        }
        let branches = {
            let arena = self.state.read()?;
            zym_rules::solve_system_parametric_guarded(&arena, &eq_ids, &var_syms).map_err(|e| {
                match e {
                    zym_rules::ParametricSolveError::CapacityExceeded => {
                        value("parametric system exceeded the capacity budget")
                    }
                    zym_rules::ParametricSolveError::Unsupported => {
                        value("parametric system is outside the supported DM router")
                    }
                }
            })?
        };
        let out = pyo3::types::PyList::empty(py);
        for branch in branches {
            let dict = pyo3::types::PyDict::new(py);
            for (var, value_id) in branch.assignments {
                dict.set_item(
                    Bound::new(py, PyExpr::new(Arc::clone(&self.state), var))?,
                    Bound::new(py, PyExpr::new(Arc::clone(&self.state), value_id))?,
                )?;
            }
            let guards: Vec<Py<PyAny>> = branch
                .non_degeneracy
                .into_iter()
                .map(|id| {
                    Bound::new(py, PyExpr::new(Arc::clone(&self.state), id))
                        .map(|b| b.into_any().unbind())
                })
                .collect::<PyResult<_>>()?;
            let guards = pyo3::types::PyList::new(py, guards)?;
            let item = pyo3::types::PyTuple::new(
                py,
                [dict.into_any().unbind(), guards.into_any().unbind()],
            )?;
            out.append(item)?;
        }
        Ok(out.into_any().unbind())
    }

    /// Parses infix text inside this context.
    #[pyo3(signature = (text, *, circuit=false, implicit_mul=true))]
    fn parse(&self, text: &str, circuit: bool, implicit_mul: bool) -> PyResult<PyExpr> {
        self.parse_impl(text, circuit, implicit_mul)
    }

    /// Parses LaTeX inside this context.
    #[pyo3(signature = (text, *, split_multichar_vars=true))]
    fn parse_latex(&self, text: &str, split_multichar_vars: bool) -> PyResult<PyExpr> {
        self.parse_latex_impl(text, split_multichar_vars)
    }

    /// Deep-copies an expression (from any context) into this one.
    fn import_expr(&self, expr: &PyExpr) -> PyResult<PyExpr> {
        if Arc::ptr_eq(&self.state, expr.state()) {
            return Ok(expr.clone());
        }
        let src = expr.state().read()?;
        let dst = self.state.write()?;
        let id = dst
            .copy_expr_from(&src, expr.id(), RegionKind::Base)
            .ok_or_else(|| value("expression could not be copied into the target context"))?;
        Ok(PyExpr::new(Arc::clone(&self.state), id))
    }

    /// `with ctx.assuming(positive=True, real=True): ...`
    #[pyo3(signature = (**kwargs))]
    fn assuming(&self, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<AssumptionGuard> {
        let bits = assumptions_from_kwargs(kwargs)?;
        // Validate the set eagerly so a contradictory request fails at the
        // `with` line rather than on the first symbol lookup.
        bits.closed().map_err(|e| value(e.to_string()))?;
        Ok(AssumptionGuard {
            state: Arc::clone(&self.state),
            bits,
            active: false,
        })
    }

    /// Lightweight accounting used by the zero-leak tests.
    ///
    /// `base_big` counts the arbitrary-precision coefficient pool; a batch of
    /// pure rewrites must leave the delta at zero.
    fn stats(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let arena = self.state.read()?;
        let d = PyDict::new(py);
        d.set_item("base_nodes", arena.region(RegionKind::Base).node_count())?;
        d.set_item(
            "scratch_nodes",
            arena.region(RegionKind::Scratch).node_count(),
        )?;
        d.set_item("base_big", arena.base_big.len())?;
        d.set_item("symbols", arena.symbols.len())?;
        Ok(d.into_any().unbind())
    }
}

impl Context {
    /// Registers `name` with `bits` merged into the context's active
    /// assumptions, rejecting an incompatible already-registered symbol.
    ///
    /// Shared by `Context.symbol(**kwargs)` and the module-level `Symbol()`.
    pub(crate) fn symbol_with_bits(&self, name: &str, bits: Assumptions) -> PyResult<PyExpr> {
        let arena = self.state.read()?;
        // Apply this call's assumptions on top of the context's active ones.
        let closed = Assumptions(bits.0 | self.state.active_assumptions().0)
            .closed()
            .map_err(|e| value(e.to_string()))?;
        let id = match arena.symbols.lookup(name) {
            Some(existing) => {
                let have = SymbolAttributes::assumptions(arena.symbols.attrs(existing));
                if have.contains(closed) {
                    existing
                } else {
                    return Err(value(format!(
                        "symbol `{name}` is already registered with assumptions {have:?}"
                    )));
                }
            }
            None => arena.symbols.intern_with_assumptions(name, closed),
        };
        Ok(PyExpr::new(
            Arc::clone(&self.state),
            arena.intern_sym(RegionKind::Base, id),
        ))
    }

    /// Shared body of `Context.symbols` and the module-level `zym.symbols`.
    pub(crate) fn symbols_impl(&self, py: Python<'_>, names: &str) -> PyResult<Py<PyAny>> {
        let names = split_names(names);
        if names.is_empty() {
            return Err(value("symbols() needs at least one name"));
        }
        let mut exprs = Vec::with_capacity(names.len());
        {
            let arena = self.state.read()?;
            for name in &names {
                let sym = self.state.symbol(&arena, name)?;
                let id = arena.intern_sym(RegionKind::Base, sym);
                exprs.push(
                    Bound::new(py, PyExpr::new(Arc::clone(&self.state), id))?
                        .into_any()
                        .unbind(),
                );
            }
        }
        if exprs.len() == 1 {
            Ok(exprs.pop().expect("one element"))
        } else {
            Ok(pyo3::types::PyTuple::new(py, exprs)?.into_any().unbind())
        }
    }

    /// Shared body of `Context.parse`.
    pub(crate) fn parse_impl(
        &self,
        text: &str,
        circuit: bool,
        implicit_mul: bool,
    ) -> PyResult<PyExpr> {
        let arena = self.state.read()?;
        let cfg = zym_syntax::ParseConfig {
            implicit_mul,
            circuit_parallel_op: circuit,
            ..zym_syntax::ParseConfig::default()
        };
        let id = zym_syntax::parse_infix_with_config(&arena, text, &cfg)
            .map_err(crate::error::from_parse)?;
        Ok(PyExpr::new(Arc::clone(&self.state), id))
    }

    /// Shared body of `Context.parse_latex`.
    pub(crate) fn parse_latex_impl(
        &self,
        text: &str,
        split_multichar_vars: bool,
    ) -> PyResult<PyExpr> {
        let arena = self.state.read()?;
        let cfg = zym_syntax::LatexConfig {
            split_multichar_vars,
            ..zym_syntax::LatexConfig::default()
        };
        let id = zym_syntax::parse_latex_with_config(&arena, text, &cfg)
            .map_err(crate::error::from_parse)?;
        Ok(PyExpr::new(Arc::clone(&self.state), id))
    }
}
