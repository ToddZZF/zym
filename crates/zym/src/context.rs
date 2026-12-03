//! Symbolic [`Context`]s: one hash-consed arena, many cheap handles.
//!
//! Expression ids are only meaningful inside the arena that produced them, so a
//! [`Context`] owns one [`Arena`] behind an `RwLock` and every [`Expr`] carries a
//! cheap `Arc` back to it. That makes cross-context misuse an explicit
//! [`ZymError::ForeignContext`] instead of a dangling-id read.
//!
//! Unlike the Python bindings there is **no** hidden process-wide arena: each
//! `Context::new()` is an isolated universe, so library code never contends on
//! a global lock. (The module-level convenience constructors in [`crate`] use a
//! lazily created default context; they are opt-in.)

use std::borrow::Borrow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use malachite_nz::integer::Integer;
use parking_lot::{Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};
use zym_core::{
    Arena, Assumptions, BigVal, Coeff8, ExprId, ExtKind, ExtNode, Op, RegionKind, RelOp,
    SymbolAttributes, SymbolId,
};
use zym_groebner::MonomialOrder;

use crate::compiled::CompiledProgram;
use crate::error::ZymError;
use crate::expr::Expr;

/// Shared, immutable-identity state of one context.
pub(crate) struct CtxState {
    /// Unique context identity (diagnostics and `PartialEq` fast paths).
    pub(crate) id: u64,
    /// The expression universe.
    pub(crate) arena: RwLock<Arena>,
    /// Stack of active scoped assumptions (the union is the active set).
    assumptions: Mutex<Vec<Assumptions>>,
    /// Monotonic counter behind [`Context::fresh_symbol`].
    fresh: AtomicU64,
}

impl CtxState {
    fn new(shards: usize) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            arena: RwLock::new(Arena::new(shards.clamp(1, 64))),
            assumptions: Mutex::new(Vec::new()),
            fresh: AtomicU64::new(0),
        }
    }

    /// Union of every active scoped assumption block.
    fn active_assumptions(&self) -> Assumptions {
        let stack = self.assumptions.lock();
        stack
            .iter()
            .fold(Assumptions::NONE, |acc, &a| Assumptions(acc.0 | a.0))
    }

    fn push_assumptions(&self, bits: Assumptions) {
        self.assumptions.lock().push(bits);
    }

    /// Pops the most recent block carrying exactly `bits`.
    fn pop_assumptions(&self, bits: Assumptions) {
        let mut stack = self.assumptions.lock();
        if let Some(pos) = stack.iter().rposition(|&a| a.0 == bits.0) {
            stack.remove(pos);
        }
    }

    /// Registers (or looks up) `name`, merging `extra` into the active
    /// assumptions.
    ///
    /// Symbol attributes are immutable after first registration, so asking for
    /// assumptions an existing symbol lacks is an error rather than a silently
    /// ineffective request.
    fn symbol_id(
        &self,
        arena: &Arena,
        name: &str,
        extra: Assumptions,
    ) -> Result<SymbolId, ZymError> {
        let requested = Assumptions(extra.0 | self.active_assumptions().0);
        if requested == Assumptions::NONE {
            return Ok(arena.symbol(name));
        }
        let closed = requested
            .closed()
            .map_err(|e| ZymError::value(e.to_string()))?;
        match arena.symbols.lookup(name) {
            Some(id) => {
                let have = SymbolAttributes::assumptions(arena.symbols.attrs(id));
                if have.contains(closed) {
                    Ok(id)
                } else {
                    Err(ZymError::value(format!(
                        "symbol `{name}` is already registered with assumptions {have:?}; \
                         assumptions are immutable, create it inside `with_assumptions`"
                    )))
                }
            }
            None => Ok(arena.symbols.intern_with_assumptions(name, closed)),
        }
    }
}

/// A handle to one isolated expression universe.
///
/// Cloning a `Context` is a refcount bump; every clone shares the same arena.
///
/// ```rust
/// use zym::prelude::*;
///
/// let ctx = Context::new();
/// let (x, y) = (ctx.symbol("x"), ctx.symbol("y"));
/// assert_eq!(ctx.parse("x + y").unwrap(), &x + &y);
/// assert_eq!(ctx.parse("2*x").unwrap(), x.powi(1) * 2);
/// ```
#[derive(Clone)]
pub struct Context {
    pub(crate) state: Arc<CtxState>,
}

/// One branch of [`Context::solve_parametric_guarded`].
#[derive(Clone, Debug)]
pub struct ParametricBranch {
    /// `(variable, value)` assignments.
    pub assignments: Vec<(Expr, Expr)>,
    /// Denominators / leading coefficients assumed nonzero.
    pub non_degeneracy: Vec<Expr>,
}

/// Whether every symbol in `eqs` is one of the requested unknowns.
fn equations_are_parameter_free(arena: &Arena, eqs: &[ExprId], vars: &[SymbolId]) -> bool {
    eqs.iter().all(|&e| {
        zym_rules::free_symbols(arena, e)
            .iter()
            .all(|s| vars.contains(s))
    })
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Context(#{}", self.state.id)?;
        if let Some(guard) = self.state.arena.try_read() {
            write!(f, ", {} base nodes", guard.base.node_count())?;
        }
        write!(f, ")")
    }
}

/// Lightweight accounting used by the zero-leak audits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextStats {
    /// Nodes interned in the permanent base region.
    pub base_nodes: usize,
    /// Nodes in the reclaimable scratch region (must be `0` between calls).
    pub scratch_nodes: usize,
    /// Arbitrary-precision coefficients promoted out of the inline range.
    pub base_big: usize,
}

/// RAII scope returned by [`Context::assumptions_guard`].
///
/// The assumptions are active until the guard is dropped.
pub struct AssumptionGuard<'a> {
    state: &'a CtxState,
    bits: Assumptions,
}

impl Drop for AssumptionGuard<'_> {
    fn drop(&mut self) {
        self.state.pop_assumptions(self.bits);
    }
}

/// Splits a `symbols("x y, z")` argument into names.
fn split_names(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
}

impl Context {
    /// Creates an isolated universe with the default shard count (8).
    pub fn new() -> Self {
        Self::with_shards(8)
    }

    /// Creates an isolated universe with an explicit hash-shard count.
    pub fn with_shards(num_shards: usize) -> Self {
        Self {
            state: Arc::new(CtxState::new(num_shards)),
        }
    }

    /// The unique identity of this context (stable for its lifetime).
    pub fn id(&self) -> u64 {
        self.state.id
    }

    /// `true` when both handles share one arena.
    #[inline]
    pub fn same(&self, other: &Context) -> bool {
        Arc::ptr_eq(&self.state, &other.state)
    }

    // ------------------------------------------------------------------
    // Arena access
    // ------------------------------------------------------------------

    #[inline]
    pub(crate) fn read(&self) -> RwLockReadGuard<'_, Arena> {
        self.state.arena.read()
    }

    #[inline]
    pub(crate) fn write(&self) -> RwLockWriteGuard<'_, Arena> {
        self.state.arena.write()
    }

    #[inline]
    pub(crate) fn make_expr(&self, id: ExprId) -> Expr {
        Expr::new(self.clone(), id)
    }

    /// Builds an [`Expr`] from a raw [`ExprId`] interned in this arena.
    ///
    /// The escape hatch behind manual [`Context::with_arena_mut`] surgery. The
    /// id is bounds-checked on a *best-effort* basis: when the caller already
    /// holds the arena lock (the usual case inside `with_arena`), the check is
    /// skipped rather than deadlocking on a re-entrant lock. The caller is
    /// responsible for passing an id produced by this context.
    ///
    /// # Panics
    ///
    /// Panics when the arena is unlocked and `id` points past the end of this
    /// arena's storage.
    pub fn wrap_raw(&self, id: ExprId) -> Expr {
        // Never block: `with_arena`/`with_arena_mut` closures call this while
        // holding the same lock.
        if let Some(arena) = self.state.arena.try_read() {
            let len = if id.is_scratch() {
                arena.region(RegionKind::Scratch).node_count()
            } else {
                arena.region(RegionKind::Base).node_count()
            };
            assert!(
                id.index() < len,
                "ExprId {id:?} is not interned in this Context"
            );
        }
        self.make_expr(id)
    }

    /// Runs `f` with read access to the raw [`Arena`].
    ///
    /// Do not call back into this `Context` from `f` (it would re-enter the
    /// lock); pass the arena to the pure engine functions instead.
    pub fn with_arena<R>(&self, f: impl FnOnce(&Arena) -> R) -> R {
        let arena = self.read();
        f(&arena)
    }

    /// Runs `f` with write access to the raw [`Arena`].
    ///
    /// Do not call back into this `Context` from `f`.
    pub fn with_arena_mut<R>(&self, f: impl FnOnce(&mut Arena) -> R) -> R {
        let mut arena = self.write();
        f(&mut arena)
    }

    // ------------------------------------------------------------------
    // Symbols and numbers
    // ------------------------------------------------------------------

    /// Registers (or looks up) a symbol, applying the context's active
    /// assumptions.
    ///
    /// # Panics
    ///
    /// Panics when the name is already registered with different (immutable)
    /// assumptions; use [`Context::try_symbol`] to handle that case.
    pub fn symbol(&self, name: &str) -> Expr {
        self.try_symbol(name)
            .unwrap_or_else(|e| panic!("Context::symbol({name:?}) failed: {e}"))
    }

    /// Fallible [`Context::symbol`].
    pub fn try_symbol(&self, name: &str) -> Result<Expr, ZymError> {
        let arena = self.read();
        let sym = self.state.symbol_id(&arena, name, Assumptions::NONE)?;
        Ok(self.make_expr(arena.intern_sym(RegionKind::Base, sym)))
    }

    /// Registers `names` (whitespace/comma separated).
    ///
    /// # Panics
    ///
    /// Panics on an assumption conflict, as [`Context::symbol`] does.
    pub fn symbols(&self, names: &str) -> Vec<Expr> {
        let arena = self.read();
        split_names(names)
            .map(|name| {
                let sym = self
                    .state
                    .symbol_id(&arena, name, Assumptions::NONE)
                    .unwrap_or_else(|e| panic!("Context::symbols({names:?}) failed: {e}"));
                self.make_expr(arena.intern_sym(RegionKind::Base, sym))
            })
            .collect()
    }

    /// Returns a fresh symbol named `prefix + n` that cannot collide with any
    /// symbol already registered in this context.
    ///
    /// The counter is monotonic per [`Context`] and shared by every clone, so
    /// repeated calls are deterministic and thread-safe. Existing names are
    /// skipped explicitly, which makes the guarantee independent of how the
    /// context was populated (`t`, `t0`, a parsed dossier, ...).
    pub fn fresh_symbol(&self, prefix: &str) -> Expr {
        let arena = self.read();
        loop {
            let n = self.state.fresh.fetch_add(1, Ordering::Relaxed) + 1;
            let name = format!("{prefix}{n}");
            if arena.symbols.lookup(&name).is_some() {
                continue;
            }
            let sym = arena.symbol(&name);
            return self.make_expr(arena.intern_sym(RegionKind::Base, sym));
        }
    }

    /// Exacts the integer `v`.
    pub fn int(&self, v: i64) -> Expr {
        let arena = self.read();
        self.make_expr(arena.int(RegionKind::Base, v))
    }

    /// Exacts an arbitrary-precision integer from its decimal text.
    pub fn bigint(&self, n: &str) -> Result<Expr, ZymError> {
        let trimmed = n.trim();
        let value = trimmed
            .parse::<Integer>()
            .map_err(|_| ZymError::value(format!("cannot interpret {trimmed:?} as an integer")))?;
        let arena = self.read();
        let coeff = Coeff8::demote(
            BigVal::from_parts(value, Integer::from(1u32))
                .ok_or_else(|| ZymError::value("rational with a zero denominator"))?,
            arena.big_for(RegionKind::Base),
        );
        Ok(self.make_expr(arena.intern_int(RegionKind::Base, coeff)))
    }

    /// Exacts `num / den` (normalised).
    pub fn rat(&self, num: i64, den: i64) -> Result<Expr, ZymError> {
        if den == 0 {
            return Err(ZymError::value("rational with a zero denominator"));
        }
        let arena = self.read();
        Ok(self.make_expr(arena.rat(RegionKind::Base, num, den)))
    }

    /// An `f64` leaf (`ExtKind::Float`).
    pub fn float(&self, v: f64) -> Expr {
        let arena = self.read();
        self.make_expr(arena.float(RegionKind::Base, v))
    }

    /// An arbitrary-precision leaf parsed from a decimal/scientific string.
    pub fn bigfloat_str(&self, s: &str, dps: u32) -> Result<Expr, ZymError> {
        let value = zym_core::BigFloat::parse_decimal(s, zym_core::dps_to_prec(dps))
            .map_err(|e| ZymError::value(format!("invalid bigfloat literal: {e}")))?;
        let arena = self.read();
        Ok(self.make_expr(arena.bigfloat(RegionKind::Base, value)))
    }

    /// An arbitrary-precision leaf from an already-parsed value.
    pub fn bigfloat(&self, value: zym_core::BigFloat) -> Expr {
        let arena = self.read();
        self.make_expr(arena.bigfloat(RegionKind::Base, value))
    }

    /// Exact zero.
    pub fn zero(&self) -> Expr {
        self.wrap_raw(ExprId::ZERO)
    }

    /// Exact one.
    pub fn one(&self) -> Expr {
        self.wrap_raw(ExprId::ONE)
    }

    /// The constant `pi`.
    pub fn pi(&self) -> Expr {
        let arena = self.read();
        self.make_expr(arena.pi())
    }

    /// Euler's number `e`.
    pub fn e(&self) -> Expr {
        let arena = self.read();
        self.make_expr(arena.euler_e())
    }

    /// The imaginary unit `i`.
    pub fn i(&self) -> Expr {
        let arena = self.read();
        self.make_expr(arena.imag_i())
    }

    /// Positive infinity.
    pub fn oo(&self) -> Expr {
        let arena = self.read();
        self.make_expr(arena.infinity())
    }

    /// Negative infinity.
    pub fn neg_oo(&self) -> Expr {
        let arena = self.read();
        self.make_expr(arena.neg_infinity())
    }

    /// Not-a-number.
    pub fn nan(&self) -> Expr {
        let arena = self.read();
        self.make_expr(arena.nan())
    }

    // ------------------------------------------------------------------
    // Builders
    // ------------------------------------------------------------------

    /// `1 / (1/a + 1/b + ...)` as one canonical `ExtKind::Parallel` node.
    ///
    /// Accepts a slice (`ctx.parallel(&[a, b])`) or any iterator of expressions
    /// (`ctx.parallel([a, b])`).
    ///
    /// ```rust
    /// use zym::prelude::*;
    ///
    /// let ctx = Context::new();
    /// let (r1, r2) = (ctx.symbol("R_1"), ctx.symbol("R_2"));
    /// let p = ctx.parallel(&[r1, r2]).unwrap();
    /// assert!(p.is_parallel());
    /// assert_eq!(
    ///     p.expand_parallel().simplify().to_infix(),
    ///     ctx.parse("1/(1/R_1 + 1/R_2)").unwrap().simplify().to_infix()
    /// );
    /// ```
    pub fn parallel<I, B>(&self, branches: I) -> Result<Expr, ZymError>
    where
        I: IntoIterator<Item = B>,
        B: Borrow<Expr>,
    {
        let mut ids = Vec::new();
        for branch in branches {
            let branch = branch.borrow();
            self.ensure_same(branch)?;
            ids.push(branch.raw_id());
        }
        if ids.is_empty() {
            return Err(ZymError::value("parallel() needs at least one branch"));
        }
        let arena = self.read();
        Ok(self.make_expr(arena.parallel(RegionKind::Base, &ids)))
    }

    /// An inert `Eq(lhs, rhs)` relation node.
    pub fn eq(&self, lhs: &Expr, rhs: &Expr) -> Result<Expr, ZymError> {
        self.ensure_same(lhs)?;
        self.ensure_same(rhs)?;
        let arena = self.read();
        let id = arena.intern_ext(
            RegionKind::Base,
            ExtNode::new(ExtKind::Relation, RelOp::Eq as u16, 0, 0),
            &[lhs.raw_id(), rhs.raw_id()],
        );
        Ok(self.make_expr(id))
    }

    /// An uninterpreted symbolic function call `name(args...)`.
    pub fn custom_fun(&self, name: &str, args: &[Expr]) -> Result<Expr, ZymError> {
        for arg in args {
            self.ensure_same(arg)?;
        }
        let arena = self.read();
        let sym = self.state.symbol_id(&arena, name, Assumptions::NONE)?;
        let ids: Vec<ExprId> = args.iter().map(|a| a.raw_id()).collect();
        Ok(self.make_expr(arena.fun_custom(RegionKind::Base, sym, &ids)))
    }

    // ------------------------------------------------------------------
    // Parsing
    // ------------------------------------------------------------------

    /// Parses infix text with implicit multiplication enabled.
    pub fn parse(&self, text: &str) -> Result<Expr, ZymError> {
        self.parse_with(text, &zym_syntax::ParseConfig::default())
    }

    /// Parses infix text in circuit mode (`||` builds `ExtKind::Parallel`, and
    /// `i` is a symbol rather than the imaginary unit).
    pub fn parse_circuit(&self, text: &str) -> Result<Expr, ZymError> {
        self.parse_with(text, &zym_syntax::ParseConfig::circuit())
    }

    /// Parses infix text with an explicit [`zym_syntax::ParseConfig`].
    pub fn parse_with(&self, text: &str, cfg: &zym_syntax::ParseConfig) -> Result<Expr, ZymError> {
        let arena = self.read();
        let id = zym_syntax::parse_infix_with_config(&arena, text, cfg)?;
        Ok(self.make_expr(id))
    }

    /// Parses LaTeX with the default [`zym_syntax::LatexConfig`].
    pub fn parse_latex(&self, text: &str) -> Result<Expr, ZymError> {
        self.parse_latex_with(text, &zym_syntax::LatexConfig::default())
    }

    /// Parses LaTeX with an explicit [`zym_syntax::LatexConfig`].
    pub fn parse_latex_with(
        &self,
        text: &str,
        cfg: &zym_syntax::LatexConfig<'_>,
    ) -> Result<Expr, ZymError> {
        let arena = self.read();
        let id = zym_syntax::parse_latex_with_config(&arena, text, cfg)?;
        Ok(self.make_expr(id))
    }

    // ------------------------------------------------------------------
    // Assumptions
    // ------------------------------------------------------------------

    /// The active assumptions (union of every open scope, not transitively
    /// closed).
    pub fn assumptions(&self) -> Assumptions {
        self.state.active_assumptions()
    }

    /// Pushes `bits` (transitively closed) as a context-wide assumption.
    ///
    /// Assumptions apply to symbols registered afterwards and are consulted by
    /// `powsimp` / `powdenest` / `logcombine` / `expand_log` / `refine`.
    pub fn assume(&self, bits: Assumptions) -> Result<(), ZymError> {
        let closed = bits.closed().map_err(|e| ZymError::value(e.to_string()))?;
        self.state.push_assumptions(closed);
        Ok(())
    }

    fn assume_bit(&self, sym: &Expr, bit: Assumptions) {
        self.ensure_same(sym).unwrap_or_else(|e| panic!("{e}"));
        self.assume(bit)
            .unwrap_or_else(|e| panic!("assume_* failed: {e}"));
    }

    /// Declares every symbol of the context positive (implies real, finite,
    /// nonzero).
    pub fn assume_positive(&self, sym: &Expr) {
        self.assume_bit(sym, Assumptions::POSITIVE);
    }

    /// Declares every symbol of the context real (implies finite, complex).
    pub fn assume_real(&self, sym: &Expr) {
        self.assume_bit(sym, Assumptions::REAL);
    }

    /// Declares every symbol of the context an integer.
    pub fn assume_integer(&self, sym: &Expr) {
        self.assume_bit(sym, Assumptions::INTEGER);
    }

    /// Declares every symbol of the context nonzero.
    pub fn assume_nonzero(&self, sym: &Expr) {
        self.assume_bit(sym, Assumptions::NONZERO);
    }

    /// Drops every active assumption.
    pub fn clear_assumptions(&self) {
        self.state.assumptions.lock().clear();
    }

    /// RAII guard activating `bits` until dropped.
    ///
    /// # Panics
    ///
    /// Panics when `bits` are contradictory.
    pub fn assumptions_guard(&self, bits: Assumptions) -> AssumptionGuard<'_> {
        let closed = bits
            .closed()
            .unwrap_or_else(|e| panic!("assumptions_guard failed: {e}"));
        self.state.push_assumptions(closed);
        AssumptionGuard {
            state: &self.state,
            bits: closed,
        }
    }

    /// Runs `f` with `bits` active, restoring the previous set afterwards.
    ///
    /// # Panics
    ///
    /// Panics when `bits` are contradictory.
    pub fn with_assumptions<R>(&self, bits: Assumptions, f: impl FnOnce(&Context) -> R) -> R {
        let guard = self.assumptions_guard(bits);
        let out = f(self);
        drop(guard);
        out
    }

    // ------------------------------------------------------------------
    // Batching, algebra and compilation
    // ------------------------------------------------------------------

    /// Verifies `expr` belongs to this context.
    #[inline]
    pub(crate) fn ensure_same(&self, expr: &Expr) -> Result<(), ZymError> {
        if self.same(expr.context()) {
            Ok(())
        } else {
            Err(ZymError::ForeignContext)
        }
    }

    /// Deep-copies `expr` (from any context) into this one.
    ///
    /// Expressions already in this context are returned unchanged.
    pub fn import_expr(&self, expr: &Expr) -> Expr {
        if self.same(expr.context()) {
            return expr.clone();
        }
        let src = expr.context().read();
        let dst = self.write();
        match dst.copy_expr_from(&src, expr.raw_id(), RegionKind::Base) {
            Some(id) => self.make_expr(id),
            None => panic!("expression could not be copied into the target Context"),
        }
    }

    /// Parallel Stage-1 simplification of a batch (`simplify_fast_batch`).
    pub fn simplify_batch(&self, exprs: &[Expr]) -> Result<Vec<Expr>, ZymError> {
        for expr in exprs {
            self.ensure_same(expr)?;
        }
        let ids: Vec<ExprId> = exprs.iter().map(|e| e.raw_id()).collect();
        let out = {
            let mut arena = self.write();
            zym_rules::simplify_fast_batch(&mut arena, &ids)
        };
        Ok(out.into_iter().map(|id| self.make_expr(id)).collect())
    }

    /// A reduced Gröbner basis of `polys` in `vars` under `order`.
    ///
    /// `mod_p = Some(p)` runs the exact `F_p` engine; `None` runs over `Q`.
    pub fn groebner(
        &self,
        polys: &[Expr],
        vars: &[Expr],
        order: MonomialOrder,
        mod_p: Option<u64>,
    ) -> Result<Vec<Expr>, ZymError> {
        for expr in polys.iter().chain(vars.iter()) {
            self.ensure_same(expr)?;
        }
        let arena = self.read();
        if !arena.has_headroom(64) {
            return Err(ZymError::CapacityExceeded);
        }
        let ids: Vec<ExprId> = polys.iter().map(|e| e.raw_id()).collect();
        let var_ids = self.symbol_expr_ids(&arena, vars)?;
        let basis = match mod_p {
            Some(p) => {
                zym_groebner::groebner_basis_expr_fp_with_vars(&arena, &ids, &var_ids, order, p)?
            }
            None => zym_groebner::groebner_basis_expr_with_vars(&arena, &ids, &var_ids, order)?,
        };
        Ok(basis.into_iter().map(|id| self.make_expr(id)).collect())
    }

    /// Exact solutions of a zero-dimensional polynomial system.
    ///
    /// Each solution is a `(var, value)` list in the order of `vars`; an
    /// inconsistent system yields an empty vector.
    pub fn solve_system(
        &self,
        polys: &[Expr],
        vars: &[Expr],
    ) -> Result<Vec<Vec<(Expr, Expr)>>, ZymError> {
        for expr in polys.iter().chain(vars.iter()) {
            self.ensure_same(expr)?;
        }
        let arena = self.read();
        if !arena.has_headroom(64) {
            return Err(ZymError::CapacityExceeded);
        }
        let ids: Vec<ExprId> = polys.iter().map(|e| e.raw_id()).collect();
        let var_ids = self.symbol_expr_ids(&arena, vars)?;
        let status = zym_groebner::solve_poly_system_expr(&arena, &ids, &var_ids)?;
        match status {
            zym_groebner::SolveStatus::ZeroDimensional(solutions) => Ok(solutions
                .into_iter()
                .map(|solution| {
                    vars.iter()
                        .zip(solution)
                        .map(|(var, value)| (var.clone(), self.make_expr(value)))
                        .collect()
                })
                .collect()),
            zym_groebner::SolveStatus::Inconsistent => Ok(Vec::new()),
            zym_groebner::SolveStatus::PositiveDimensional => Err(ZymError::value(
                "system has infinitely many solutions (positive-dimensional)",
            )),
            zym_groebner::SolveStatus::Unsupported => Err(ZymError::value(
                "system is not triangularly solvable by this engine",
            )),
        }
    }

    /// Solves a parametric (possibly nonlinear) system by triangular
    /// elimination, without building a Gröbner basis over the free parameters.
    ///
    /// Returns one solution list per branch; each list pairs every variable
    /// with its value (values may contain the remaining free symbols). An
    /// inconsistent system yields an empty vector, and `Err` means the router
    /// could not establish a solution.
    pub fn solve_parametric(
        &self,
        eqs: &[Expr],
        vars: &[Expr],
    ) -> Result<Vec<Vec<(Expr, Expr)>>, ZymError> {
        for expr in eqs.iter().chain(vars.iter()) {
            self.ensure_same(expr)?;
        }
        let arena = self.read();
        if !arena.has_headroom(64) {
            return Err(ZymError::CapacityExceeded);
        }
        let ids: Vec<ExprId> = eqs.iter().map(|e| e.raw_id()).collect();
        let var_ids = self.symbol_ids(&arena, vars)?;
        let Some(solutions) = zym_rules::solve_system_parametric(&arena, &ids, &var_ids) else {
            return Err(ZymError::value(
                "parametric system is not triangularly solvable by this engine",
            ));
        };
        let solutions = solutions
            .into_iter()
            .map(|solution| {
                solution
                    .into_iter()
                    .map(|(sym, value)| {
                        let var = vars
                            .iter()
                            .zip(var_ids.iter())
                            .find(|(_, sid)| **sid == sym)
                            .map(|(expr, _)| expr.clone())
                            .unwrap_or_else(|| {
                                self.make_expr(arena.intern_sym(RegionKind::Base, sym))
                            });
                        (var, self.make_expr(value))
                    })
                    .collect()
            })
            .collect();
        Ok(solutions)
    }

    /// DM-decomposed parametric solve with non-degeneracy conditions.
    ///
    /// Every branch carries its `(variable, value)` assignments and the list of
    /// pivot/denominator conditions that must be nonzero for it to hold.
    pub fn solve_parametric_guarded(
        &self,
        eqs: &[Expr],
        vars: &[Expr],
    ) -> Result<Vec<ParametricBranch>, ZymError> {
        for expr in eqs.iter().chain(vars.iter()) {
            self.ensure_same(expr)?;
        }
        let arena = self.read();
        if !arena.has_headroom(64) {
            return Err(ZymError::CapacityExceeded);
        }
        let ids: Vec<ExprId> = eqs.iter().map(|e| e.raw_id()).collect();
        let var_ids = self.symbol_ids(&arena, vars)?;
        let branches = match zym_rules::solve_system_parametric_guarded(&arena, &ids, &var_ids) {
            Ok(branches) => branches,
            Err(zym_rules::ParametricSolveError::CapacityExceeded) => {
                return Err(ZymError::CapacityExceeded)
            }
            Err(zym_rules::ParametricSolveError::Unsupported) => {
                // Parameter-free 3-unknown cores fall back to the F4 + FGLM
                // engine. It lives above `zym-rules` in the crate DAG, so this
                // fallback is wired here in the facade, never inside
                // `zym-rules` (which keeps `zym-wasm` circuit-lite free of
                // `zym-groebner`).
                if vars.len() == 3 && equations_are_parameter_free(&arena, &ids, &var_ids) {
                    let var_exprs: Vec<ExprId> = var_ids
                        .iter()
                        .map(|&sym| arena.intern_sym(RegionKind::Base, sym))
                        .collect();
                    match zym_groebner::solve_poly_system_expr(&arena, &ids, &var_exprs) {
                        Ok(zym_groebner::SolveStatus::ZeroDimensional(solutions)) => solutions
                            .into_iter()
                            .map(|values| zym_rules::ParametricBranch {
                                assignments: var_ids
                                    .iter()
                                    .zip(values)
                                    .map(|(&sym, value)| {
                                        (arena.intern_sym(RegionKind::Base, sym), value)
                                    })
                                    .collect(),
                                non_degeneracy: Vec::new(),
                            })
                            .collect(),
                        Ok(zym_groebner::SolveStatus::Inconsistent) => Vec::new(),
                        Ok(_) => {
                            return Err(ZymError::value(
                                "parametric system is outside the supported DM router",
                            ))
                        }
                        Err(e) => return Err(ZymError::Groebner(format!("{e:?}"))),
                    }
                } else {
                    return Err(ZymError::value(
                        "parametric system is outside the supported DM router",
                    ));
                }
            }
        };
        let branches = branches
            .into_iter()
            .map(|branch| ParametricBranch {
                assignments: branch
                    .assignments
                    .into_iter()
                    .map(|(var, value)| {
                        let expr = vars
                            .iter()
                            .zip(var_ids.iter())
                            .find(|(_, sid)| {
                                arena.op(var) == Op::Sym && arena.node(var).payload == sid.0
                            })
                            .map(|(expr, _)| expr.clone())
                            .unwrap_or_else(|| self.make_expr(var));
                        (expr, self.make_expr(value))
                    })
                    .collect(),
                non_degeneracy: branch
                    .non_degeneracy
                    .into_iter()
                    .map(|guard| self.make_expr(guard))
                    .collect(),
            })
            .collect();
        Ok(branches)
    }

    /// Compiles a batch of expressions sharing one `(vars, params)` role list.
    ///
    /// A single [`zym_jit::SkeletonCache`] is shared across the batch, so
    /// isomorphic outputs with different numeric literals reuse one lowered
    /// template instead of lowering 1,000 times.
    pub fn compile_batch(
        &self,
        exprs: &[Expr],
        vars: &[Expr],
        params: &[Expr],
    ) -> Result<Vec<CompiledProgram>, ZymError> {
        for expr in exprs.iter().chain(vars.iter()).chain(params.iter()) {
            self.ensure_same(expr)?;
        }
        let arena = self.read();
        let ids: Vec<ExprId> = exprs.iter().map(|e| e.raw_id()).collect();
        let var_syms = self.symbol_ids(&arena, vars)?;
        let param_syms = self.symbol_ids(&arena, params)?;
        let (compiled, _stats) = zym_circuit::compile_batch(
            &arena,
            &ids,
            &var_syms,
            &param_syms,
            zym_jit::CompileOptions::default(),
        );
        compiled
            .into_iter()
            .map(|result| {
                result
                    .map(|ce| CompiledProgram::new(ce.program().clone()))
                    .map_err(ZymError::from)
            })
            .collect()
    }

    /// Compiles `outputs` into one fused, lock-free [`CompiledProgram`].
    ///
    /// `vars` are the per-point columns and `params` the per-sweep scalars.
    /// Every argument must be a symbol of this context.
    pub fn compile(
        &self,
        outputs: &[Expr],
        vars: &[Expr],
        params: &[Expr],
    ) -> Result<CompiledProgram, ZymError> {
        for expr in outputs.iter().chain(vars.iter()).chain(params.iter()) {
            self.ensure_same(expr)?;
        }
        if outputs.is_empty() {
            return Err(ZymError::value("compile() needs at least one output"));
        }
        let arena = self.read();
        let out_ids: Vec<ExprId> = outputs.iter().map(|e| e.raw_id()).collect();
        let var_syms = self.symbol_ids(&arena, vars)?;
        let param_syms = self.symbol_ids(&arena, params)?;
        let program = zym_jit::compile_multi(&arena, &out_ids, &var_syms, &param_syms)?;
        Ok(CompiledProgram::new(program))
    }

    /// Resolves symbol expressions to their [`SymbolId`]s.
    fn symbol_ids(&self, arena: &Arena, vars: &[Expr]) -> Result<Vec<SymbolId>, ZymError> {
        let mut out = Vec::with_capacity(vars.len());
        for var in vars {
            out.push(self.symbol_of(arena, var)?);
        }
        Ok(out)
    }

    /// Resolves symbol expressions to their hash-consed `Op::Sym` nodes.
    fn symbol_expr_ids(&self, arena: &Arena, vars: &[Expr]) -> Result<Vec<ExprId>, ZymError> {
        let mut out = Vec::with_capacity(vars.len());
        for var in vars {
            let sym = self.symbol_of(arena, var)?;
            out.push(arena.intern_sym(RegionKind::Base, sym));
        }
        Ok(out)
    }

    fn symbol_of(&self, arena: &Arena, var: &Expr) -> Result<SymbolId, ZymError> {
        if arena.op(var.raw_id()) != Op::Sym {
            return Err(ZymError::value(format!(
                "expected a symbol, got `{}`",
                zym_syntax::format_infix(arena, var.raw_id())
            )));
        }
        Ok(SymbolId(arena.node(var.raw_id()).payload))
    }

    /// Lightweight accounting used by the zero-leak audits.
    pub fn stats(&self) -> ContextStats {
        let arena = self.read();
        ContextStats {
            base_nodes: arena.region(RegionKind::Base).node_count(),
            scratch_nodes: arena.region(RegionKind::Scratch).node_count(),
            base_big: arena.base_big.len(),
        }
    }
}
