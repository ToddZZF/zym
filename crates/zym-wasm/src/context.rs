//! Symbolic contexts and the process-wide default context.
//!
//! An [`Arena`] is a single hash-consed expression universe: expression ids are
//! only meaningful inside the arena that produced them. Every [`ZymExpr`]
//! therefore carries a cheap `Arc` to its owning context, so combining
//! expressions from two `ZymContext` instances is a clear `JsError` instead of
//! a foreign-id read.
//!
//! Wasm is single-threaded and JavaScript never runs two Wasm calls at the same
//! time, but the arena still lives behind `RwLock` (exactly like the Python
//! binding) so the same code is native-testable and the lock cost is a single
//! uncontended atomic.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

use wasm_bindgen::prelude::*;
use zym_core::{Arena, Assumptions, ExprId, RegionKind, SymbolAttributes, SymbolId};

use crate::error::{invalid, Result};
use crate::expr::ZymExpr;

/// Plain-Rust accounting snapshot used by the zero-leak audits.
///
/// Deliberately **not** a `#[wasm_bindgen]` type: the JavaScript `stats()`
/// getter builds an object from it, while `tests/native_core.rs` reads it
/// directly without touching the JS glue.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaStats {
    /// `RegionKind::Base` node count.
    pub base_nodes: usize,
    /// `RegionKind::Scratch` node count.
    pub scratch_nodes: usize,
    /// Arbitrary-precision coefficient pool length.
    pub base_big: usize,
    /// Registered symbol count.
    pub symbols: usize,
}

/// Shared, immutable-identity state of one context.
pub(crate) struct CtxState {
    /// Unique context identity (diagnostics only; isolation uses `Arc::ptr_eq`).
    pub(crate) id: u64,
    /// The expression universe.
    pub(crate) arena: RwLock<Arena>,
    /// Assumptions requested per symbol before it was first interned.
    assumed: Mutex<Vec<(String, Assumptions)>>,
    /// Monotonic counter behind `freshSymbol`.
    fresh: AtomicU64,
}

impl CtxState {
    fn new(shards: usize) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            arena: RwLock::new(Arena::new(shards)),
            assumed: Mutex::new(Vec::new()),
            fresh: AtomicU64::new(0),
        }
    }

    /// Read guard over the arena.
    pub(crate) fn read(&self) -> Result<RwLockReadGuard<'_, Arena>> {
        self.arena
            .read()
            .map_err(|_| crate::error::err("engine error: context arena lock was poisoned"))
    }

    /// Write guard over the arena (circuit folding needs `&mut Arena`).
    pub(crate) fn write(&self) -> Result<RwLockWriteGuard<'_, Arena>> {
        self.arena
            .write()
            .map_err(|_| crate::error::err("engine error: context arena lock was poisoned"))
    }

    /// Union of every assumption requested so far.
    ///
    /// The simplifiers take one context-level bitmask (mirroring the Python
    /// binding's `with ctx.assuming(...)` stack); the per-symbol bits are
    /// applied when the symbol is interned.
    pub(crate) fn active_assumptions(&self) -> Assumptions {
        let stack = self.assumed.lock().unwrap_or_else(|e| e.into_inner());
        stack
            .iter()
            .fold(Assumptions::NONE, |acc, (_, a)| Assumptions(acc.0 | a.0))
    }

    /// Assumptions requested for one symbol.
    fn assumptions_for(&self, name: &str) -> Assumptions {
        let stack = self.assumed.lock().unwrap_or_else(|e| e.into_inner());
        stack
            .iter()
            .filter(|(n, _)| n == name)
            .fold(Assumptions::NONE, |acc, (_, a)| Assumptions(acc.0 | a.0))
    }

    /// Registers (or looks up) `name` with its requested assumptions.
    ///
    /// Symbol attributes are immutable after first registration, so requesting
    /// assumptions for an already-registered symbol is a clear error instead of
    /// a panic deep inside the engine.
    pub(crate) fn symbol(&self, arena: &Arena, name: &str) -> Result<SymbolId> {
        let requested = self.assumptions_for(name);
        if requested == Assumptions::NONE {
            return Ok(arena.symbol(name));
        }
        let closed = requested.closed().map_err(|e| invalid(e.to_string()))?;
        match arena.symbols.lookup(name) {
            Some(id) => {
                let have = SymbolAttributes::assumptions(arena.symbols.attrs(id));
                if have.contains(closed) {
                    Ok(id)
                } else {
                    Err(invalid(format!(
                        "symbol `{name}` is already registered with assumptions {have:?}; \
                         assumptions are immutable, call the assume* setter before creating it"
                    )))
                }
            }
            None => Ok(arena.symbols.intern_with_assumptions(name, closed)),
        }
    }

    /// Records a per-symbol assumption and interns the symbol eagerly.
    fn assume(&self, name: &str, bit: Assumptions) -> Result<()> {
        let closed = {
            let mut stack = self.assumed.lock().unwrap_or_else(|e| e.into_inner());
            match stack.iter_mut().find(|(n, _)| n == name) {
                Some((_, bits)) => *bits = Assumptions(bits.0 | bit.0),
                None => stack.push((name.to_string(), bit)),
            }
            let merged = stack
                .iter()
                .filter(|(n, _)| n == name)
                .fold(Assumptions::NONE, |acc, (_, a)| Assumptions(acc.0 | a.0));
            merged.closed().map_err(|e| invalid(e.to_string()))?
        };
        let arena = self.read()?;
        match arena.symbols.lookup(name) {
            Some(id) => {
                let have = SymbolAttributes::assumptions(arena.symbols.attrs(id));
                if have.contains(closed) {
                    Ok(())
                } else {
                    Err(invalid(format!(
                        "symbol `{name}` is already registered with assumptions {have:?}; \
                         assumptions are immutable"
                    )))
                }
            }
            None => {
                arena.symbols.intern_with_assumptions(name, closed);
                Ok(())
            }
        }
    }

    /// Forgets every requested assumption (already interned symbols keep their
    /// immutable attributes).
    fn clear_assumptions(&self) {
        self.assumed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }
}

/// The process-wide default context.
static GLOBAL: OnceLock<Arc<CtxState>> = OnceLock::new();

/// Shared handle to the default context (used by module-level functions).
pub(crate) fn global_state() -> Arc<CtxState> {
    GLOBAL.get_or_init(|| Arc::new(CtxState::new(8))).clone()
}

/// The default context as a JavaScript-facing handle.
pub(crate) fn global_context() -> ZymContext {
    ZymContext {
        state: global_state(),
    }
}

/// An isolated expression universe.
///
/// ```js
/// const ctx = new zym.ZymContext();
/// const [x, y] = ctx.symbols("x y");
/// assert(ctx.parse("x + y").equals(x.add(y)));
/// ```
#[wasm_bindgen]
pub struct ZymContext {
    pub(crate) state: Arc<CtxState>,
}

impl ZymContext {
    pub(crate) fn from_state(state: Arc<CtxState>) -> Self {
        Self { state }
    }

    /// Plain-Rust accounting snapshot (not exported to JavaScript).
    #[doc(hidden)]
    pub fn arena_stats(&self) -> Result<ArenaStats> {
        let arena = self.state.read()?;
        Ok(ArenaStats {
            base_nodes: arena.region(RegionKind::Base).node_count(),
            scratch_nodes: arena.region(RegionKind::Scratch).node_count(),
            base_big: arena.base_big.len(),
            symbols: arena.symbols.len(),
        })
    }
}

/// Splits a `symbols("x y, z")` argument into names.
fn split_names(text: &str) -> Vec<&str> {
    text.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .collect()
}

/// Validates a raw `ZymExpr.rawId()` against this context's base region.
fn validate_base_id(arena: &Arena, raw: u32) -> Result<ExprId> {
    if raw & ExprId::SCRATCH_BIT != 0 || raw as usize >= arena.region(RegionKind::Base).node_count()
    {
        return Err(invalid(format!(
            "expression id {raw} is not a live base expression in this context"
        )));
    }
    Ok(ExprId(raw))
}

#[wasm_bindgen]
impl ZymContext {
    /// Creates an isolated expression universe.
    ///
    /// `shards` is the arena shard count (default 8, clamped to `1..=64`).
    #[wasm_bindgen(constructor)]
    pub fn new(shards: Option<u32>) -> ZymContext {
        let shards = shards.unwrap_or(8).clamp(1, 64) as usize;
        Self::from_state(Arc::new(CtxState::new(shards)))
    }

    /// Registers one symbol.
    pub fn symbol(&self, name: &str) -> Result<ZymExpr> {
        let arena = self.state.read()?;
        let sym = self.state.symbol(&arena, name)?;
        let id = arena.intern_sym(RegionKind::Base, sym);
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Returns a fresh symbol named `prefix + n` that cannot collide with any
    /// symbol already registered in this context.
    #[wasm_bindgen(js_name = freshSymbol)]
    pub fn fresh_symbol(&self, prefix: &str) -> Result<ZymExpr> {
        let arena = self.state.read()?;
        loop {
            let n = self.state.fresh.fetch_add(1, Ordering::Relaxed) + 1;
            let name = format!("{prefix}{n}");
            if arena.symbols.lookup(&name).is_some() {
                continue;
            }
            let sym = self.state.symbol(&arena, &name)?;
            return Ok(ZymExpr::new(
                Arc::clone(&self.state),
                arena.intern_sym(RegionKind::Base, sym),
            ));
        }
    }

    /// `ctx.symbols("x y")` → `[x, y]` (always an array in JavaScript).
    pub fn symbols(&self, names: &str) -> Result<Vec<ZymExpr>> {
        let names = split_names(names);
        if names.is_empty() {
            return Err(invalid("symbols() needs at least one name"));
        }
        let arena = self.state.read()?;
        let mut out = Vec::with_capacity(names.len());
        for name in &names {
            let sym = self.state.symbol(&arena, name)?;
            let id = arena.intern_sym(RegionKind::Base, sym);
            out.push(ZymExpr::new(Arc::clone(&self.state), id));
        }
        Ok(out)
    }

    /// Parses infix text inside this context.
    ///
    /// `circuit` enables `||` as the parallel operator; `implicitMul` enables
    /// `2x` / `(x+1)(x-1)` juxtaposition.
    pub fn parse(
        &self,
        text: &str,
        circuit: Option<bool>,
        implicit_mul: Option<bool>,
    ) -> Result<ZymExpr> {
        let arena = self.state.read()?;
        let cfg = zym_syntax::ParseConfig {
            implicit_mul: implicit_mul.unwrap_or(true),
            circuit_parallel_op: circuit.unwrap_or(false),
            ..zym_syntax::ParseConfig::default()
        };
        let id = zym_syntax::parse_infix_with_config(&arena, text, &cfg)
            .map_err(crate::error::from_parse)?;
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Parses LaTeX inside this context.
    #[wasm_bindgen(js_name = parseLatex)]
    pub fn parse_latex(&self, text: &str, split_multichar_vars: Option<bool>) -> Result<ZymExpr> {
        let arena = self.state.read()?;
        let cfg = zym_syntax::LatexConfig {
            split_multichar_vars: split_multichar_vars.unwrap_or(true),
            ..zym_syntax::LatexConfig::default()
        };
        let id = zym_syntax::parse_latex_with_config(&arena, text, &cfg)
            .map_err(crate::error::from_parse)?;
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Deep-copies an expression (from any context) into this one.
    #[wasm_bindgen(js_name = importExpr)]
    pub fn import_expr(&self, expr: &ZymExpr) -> Result<ZymExpr> {
        if Arc::ptr_eq(&self.state, &expr.ctx) {
            return Ok(ZymExpr::new(Arc::clone(&self.state), expr.id));
        }
        let src = expr.ctx.read()?;
        let dst = self.state.write()?;
        let id = dst
            .copy_expr_from(&src, expr.id, RegionKind::Base)
            .ok_or_else(|| invalid("expression could not be copied into the target context"))?;
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Interns an exact integer from a decimal string / JS number / BigInt.
    pub fn integer(&self, value: JsValue) -> Result<ZymExpr> {
        let text = crate::expr::js_integer_text(&value, "integer()")?;
        let arena = self.state.read()?;
        let id = crate::expr::big_int_from_str(&arena, &text)?;
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Interns the exact rational `num / den`.
    pub fn rational(&self, num: JsValue, den: JsValue) -> Result<ZymExpr> {
        let num = crate::expr::js_integer_text(&num, "rational() numerator")?;
        let den = crate::expr::js_integer_text(&den, "rational() denominator")?;
        let arena = self.state.read()?;
        let id = crate::expr::rational_from_str(&arena, &num, &den)?;
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Interns an inexact `f64` leaf.
    #[wasm_bindgen(js_name = floatVal)]
    pub fn float_val(&self, x: f64) -> Result<ZymExpr> {
        let arena = self.state.read()?;
        let id = arena.float(RegionKind::Base, x);
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Interns an arbitrary-precision decimal/scientific literal.
    #[wasm_bindgen(js_name = bigFloat)]
    pub fn big_float(&self, s: &str, dps: u32) -> Result<ZymExpr> {
        let value = zym_core::BigFloat::parse_decimal(s, zym_core::dps_to_prec(dps.max(1)))
            .map_err(|e| invalid(format!("invalid bigfloat literal: {e}")))?;
        let arena = self.state.read()?;
        let id = arena.bigfloat(RegionKind::Base, value);
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// `ctx.parallel([a, b, ...])`: `a || b = 1 / (1/a + 1/b)`.
    pub fn parallel(&self, exprs: &js_sys::Array) -> Result<ZymExpr> {
        if exprs.length() == 0 {
            return Err(invalid("parallel() needs at least one expression"));
        }
        let arena = self.state.read()?;
        let mut ids = Vec::with_capacity(exprs.length() as usize);
        for item in exprs.iter() {
            ids.push(crate::expr::coerce(
                &arena,
                &self.state,
                &item,
                "parallel() element",
            )?);
        }
        let id = arena.parallel(RegionKind::Base, &ids);
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Batch-compiles expressions sharing `(vars, params)` with one shared
    /// skeleton cache.
    ///
    /// Returns one `ZymCompiledProgram` per input expression, in order.
    /// Available in the `circuit-lite` bundle: it never touches `zym-groebner`
    /// or `zym-calculus`.
    #[wasm_bindgen(js_name = compileBatch)]
    pub fn compile_batch(
        &self,
        exprs: &js_sys::Array,
        vars: &js_sys::Array,
        params: &js_sys::Array,
    ) -> Result<js_sys::Array> {
        let (expr_ids, var_syms, param_syms) = {
            let arena = self.state.read()?;
            let mut expr_ids = Vec::with_capacity(exprs.length() as usize);
            for item in exprs.iter() {
                expr_ids.push(crate::expr::coerce(
                    &arena,
                    &self.state,
                    &item,
                    "compileBatch() expression",
                )?);
            }
            let collect = |items: &js_sys::Array, what: &str| -> Result<Vec<SymbolId>> {
                let mut out = Vec::with_capacity(items.length() as usize);
                for item in items.iter() {
                    let id = crate::expr::coerce(&arena, &self.state, &item, what)?;
                    out.push(
                        crate::expr::expr_symbol(&arena, id)
                            .map_err(|_| invalid(format!("{what} must be symbols")))?,
                    );
                }
                Ok(out)
            };
            let var_syms = collect(vars, "compileBatch() vars")?;
            let param_syms = collect(params, "compileBatch() params")?;
            (expr_ids, var_syms, param_syms)
        };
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
        let out = js_sys::Array::new();
        for result in compiled {
            let program = result.map_err(crate::error::from_jit)?;
            out.push(&JsValue::from(crate::compiled::ZymCompiledProgram::new(
                program.program().clone(),
            )));
        }
        Ok(out)
    }

    /// Solves a parametric (possibly nonlinear) system by triangular
    /// elimination.
    ///
    /// Returns one array of `[variable, value]` expression pairs per branch.
    /// Available in the `circuit-lite` bundle: it never touches `zym-groebner`
    /// or `zym-calculus`.
    #[wasm_bindgen(js_name = solveParametric)]
    pub fn solve_parametric(&self, eqs: &js_sys::Array, vars: &js_sys::Array) -> Result<JsValue> {
        let (eq_ids, var_syms, var_exprs) = {
            let arena = self.state.read()?;
            let mut eq_ids = Vec::with_capacity(eqs.length() as usize);
            for item in eqs.iter() {
                let id =
                    crate::expr::coerce(&arena, &self.state, &item, "solveParametric() equation")?;
                eq_ids.push(id);
            }
            let mut var_syms = Vec::with_capacity(vars.length() as usize);
            let mut var_exprs = Vec::with_capacity(vars.length() as usize);
            for item in vars.iter() {
                let id =
                    crate::expr::coerce(&arena, &self.state, &item, "solveParametric() variable")?;
                var_syms.push(
                    crate::expr::expr_symbol(&arena, id)
                        .map_err(|_| invalid("solveParametric() variables must be symbols"))?,
                );
                var_exprs.push(ZymExpr::new(Arc::clone(&self.state), id));
            }
            (eq_ids, var_syms, var_exprs)
        };
        let solutions = {
            let arena = self.state.read()?;
            zym_rules::solve_system_parametric(&arena, &eq_ids, &var_syms)
                .ok_or_else(|| invalid("parametric system is not triangularly solvable"))?
        };
        let out = js_sys::Array::new();
        for solution in solutions {
            let row = js_sys::Array::new();
            for (sym, solved) in solution {
                let var = var_exprs
                    .iter()
                    .zip(var_syms.iter())
                    .find(|(_, s)| **s == sym)
                    .map(|(e, _)| e.id)
                    .ok_or_else(|| invalid("solver returned an unknown variable"))?;
                let pair = js_sys::Array::new();
                pair.push(&ZymExpr::new(Arc::clone(&self.state), var).into());
                pair.push(&ZymExpr::new(Arc::clone(&self.state), solved).into());
                row.push(&pair);
            }
            out.push(&row);
        }
        Ok(out.into())
    }

    /// DM-decomposed parametric solve with non-degeneracy conditions.
    ///
    /// Returns one `[assignments, nonDegeneracy]` pair per branch, where
    /// `assignments` is an array of `[variable, value]` expression pairs.
    /// Available in the `circuit-lite` bundle: it never touches
    /// `zym-groebner` or `zym-calculus`.
    #[wasm_bindgen(js_name = solveParametricGuarded)]
    pub fn solve_parametric_guarded(
        &self,
        eqs: &js_sys::Array,
        vars: &js_sys::Array,
    ) -> Result<JsValue> {
        let (eq_ids, var_syms) =
            {
                let arena = self.state.read()?;
                let mut eq_ids = Vec::with_capacity(eqs.length() as usize);
                for item in eqs.iter() {
                    eq_ids.push(crate::expr::coerce(
                        &arena,
                        &self.state,
                        &item,
                        "solveParametricGuarded() equation",
                    )?);
                }
                let mut var_syms = Vec::with_capacity(vars.length() as usize);
                for item in vars.iter() {
                    let id = crate::expr::coerce(
                        &arena,
                        &self.state,
                        &item,
                        "solveParametricGuarded() variable",
                    )?;
                    var_syms.push(crate::expr::expr_symbol(&arena, id).map_err(|_| {
                        invalid("solveParametricGuarded() variables must be symbols")
                    })?);
                }
                (eq_ids, var_syms)
            };
        let branches = {
            let arena = self.state.read()?;
            zym_rules::solve_system_parametric_guarded(&arena, &eq_ids, &var_syms).map_err(|e| {
                match e {
                    zym_rules::ParametricSolveError::CapacityExceeded => {
                        invalid("parametric system exceeded the capacity budget")
                    }
                    zym_rules::ParametricSolveError::Unsupported => {
                        invalid("parametric system is outside the supported DM router")
                    }
                }
            })?
        };
        let out = js_sys::Array::new();
        for branch in branches {
            let assignments = js_sys::Array::new();
            for (var, value) in branch.assignments {
                let pair = js_sys::Array::new();
                pair.push(&ZymExpr::new(Arc::clone(&self.state), var).into());
                pair.push(&ZymExpr::new(Arc::clone(&self.state), value).into());
                assignments.push(&pair);
            }
            let guards = js_sys::Array::new();
            for guard in branch.non_degeneracy {
                guards.push(&ZymExpr::new(Arc::clone(&self.state), guard).into());
            }
            let tuple = js_sys::Array::new();
            tuple.push(&assignments);
            tuple.push(&guards);
            out.push(&tuple);
        }
        Ok(out.into())
    }

    /// Wraps a context-local raw expression id produced by `ZymExpr.rawId()`.
    ///
    /// The id is validated against this context's base region before use, so a
    /// forged or out-of-range number is a clean `JsError`, never an
    /// out-of-bounds arena access.
    #[wasm_bindgen(js_name = fromRawId)]
    pub fn from_raw_id(&self, id: u32) -> Result<ZymExpr> {
        let arena = self.state.read()?;
        let id = validate_base_id(&arena, id)?;
        Ok(ZymExpr::new(Arc::clone(&self.state), id))
    }

    /// Batch-simplifies context-local raw ids, returning raw ids.
    ///
    /// This is the zero-wrapper fast path for large batches: no `ZymExpr`
    /// object is created per input or output. Every id is bounds-checked in
    /// Rust first; ids are only meaningful in the context that produced them.
    #[wasm_bindgen(js_name = simplifyExprIds)]
    pub fn simplify_expr_ids(&self, ids: &[u32]) -> Result<Vec<u32>> {
        let expr_ids = {
            let arena = self.state.read()?;
            ids.iter()
                .map(|&raw| validate_base_id(&arena, raw))
                .collect::<Result<Vec<_>>>()?
        };
        let out = {
            let mut arena = self.state.write()?;
            zym_rules::simplify_fast_batch(&mut arena, &expr_ids)
        };
        Ok(out.into_iter().map(|id| id.0).collect())
    }

    /// Lightweight accounting used by the zero-leak audits.
    pub fn stats(&self) -> Result<JsValue> {
        let s = self.arena_stats()?;
        let d = js_sys::Object::new();
        let set = |k: &str, v: f64| js_sys::Reflect::set(&d, &JsValue::from_str(k), &v.into());
        set("baseNodes", s.base_nodes as f64)
            .map_err(|_| crate::error::err("engine error: cannot build stats object"))?;
        set("scratchNodes", s.scratch_nodes as f64)
            .map_err(|_| crate::error::err("engine error: cannot build stats object"))?;
        set("baseBig", s.base_big as f64)
            .map_err(|_| crate::error::err("engine error: cannot build stats object"))?;
        Ok(d.into())
    }

    /// Declares `sym` positive for subsequent simplification.
    ///
    /// Must be called before the symbol is first created in this context:
    /// symbol attributes are immutable once registered.
    #[wasm_bindgen(js_name = assumePositive)]
    pub fn assume_positive(&self, sym: &str) -> Result<()> {
        self.state.assume(sym, Assumptions::POSITIVE)
    }

    /// Declares `sym` real for subsequent simplification.
    #[wasm_bindgen(js_name = assumeReal)]
    pub fn assume_real(&self, sym: &str) -> Result<()> {
        self.state.assume(sym, Assumptions::REAL)
    }

    /// Forgets every requested assumption.
    #[wasm_bindgen(js_name = clearAssumptions)]
    pub fn clear_assumptions(&self) {
        self.state.clear_assumptions();
    }

    /// Diagnostics string, e.g. `<ZymContext #3>`.
    #[wasm_bindgen(js_name = toString)]
    pub fn fmt_to_string(&self) -> String {
        format!("<ZymContext #{}>", self.state.id)
    }
}
