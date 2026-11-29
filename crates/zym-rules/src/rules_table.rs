//! Curated, mechanically validated Stage-1 rewrite table.
//!
//! Every rule is a small exact identity encoded as [`Pat`] trees. The table is
//! deliberately compact (a few KB of static data, far below the 256 KB WASM
//! budget) and is registered into the Stage-1 [`crate::DiscriminationNet`].
//!
//! ## Soundness contract
//!
//! A rule may enter this table only if:
//!
//! 1. `Vars(rhs) ⊆ Vars(lhs)` — no new wildcards;
//! 2. every wildcard occurs in `rhs` at most as often as in `lhs`
//!    (non-duplicating);
//! 3. `cost(rhs) < cost(lhs)` structurally under [`MeasureMode::Ops`] for
//!    every wildcard instantiation, and the trig count never increases;
//! 4. any identity that relies on real branch cuts is flagged
//!    `requires_real` (the default `simplify` semantics) and is skipped when
//!    a caller disables real assumptions.
//!
//! [`validate_all`] checks 1–3 for the whole table; `tests/monotonic_and_skeleton.rs`
//! additionally checks every rule numerically on positive-real, negative-real
//! and (for branch-safe rules) complex grids.
//!
//! Rules deliberately **not** imported from SimpliPy's table (because they are
//! numerically-only, not exact):
//!
//! * `2 * abs(x) -> abs(-2*x)` and friends (false for `x > 0`);
//! * unguarded `sin(asin(x)) -> x`, `atanh(abs(x)) -> ...`;
//! * any `<constant>` (◇) absorption or `equal_nan=True` identity;
//! * pole-hole rewrites such as `tan(x)*cot(x) -> 1` (the left side is
//!   undefined at poles, the right side is not).

use zym_core::{Arena, ExprId, FeatFlags, FunKind, Op};

use crate::ac_matcher::expr_eq;
use crate::engine::RuleCtx;

/// Maximum wildcard slots a table rule may use.
pub const MAX_RULE_WILDS: usize = 8;

/// Maximum AC arity a static pattern may have.
pub const MAX_TABLE_ARITY: usize = 8;

/// A table pattern. Constants are exact integers/rationals; `Wild(slot)` is a
/// single-expression metavariable. There is no `<constant>`/◇ placeholder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pat {
    Wild(u8),
    Int(i64),
    Rat(i64, i64),
    Add(&'static [Pat]),
    Mul(&'static [Pat]),
    Pow(&'static Pat, &'static Pat),
    Fun(FunKind, &'static [Pat]),
}

impl Pat {
    /// Root op/fun of a pattern (table rules never have a wildcard root).
    pub const fn head(&self) -> (Op, Option<FunKind>) {
        match self {
            Self::Wild(_) => (Op::Fun, None),
            Self::Int(v) => {
                if *v == 0 {
                    (Op::Zero, None)
                } else {
                    (Op::Int, None)
                }
            }
            Self::Rat(_, _) => (Op::Rat, None),
            Self::Add(_) => (Op::Add, None),
            Self::Mul(_) => (Op::Mul, None),
            Self::Pow(_, _) => (Op::Pow, None),
            Self::Fun(kind, _) => (Op::Fun, Some(*kind)),
        }
    }

    /// Feature bits every matching subtree must contain.
    pub const fn feat_mask(&self) -> u32 {
        match self {
            Self::Wild(_) | Self::Int(_) | Self::Rat(_, _) => 0,
            Self::Add(items) => FeatFlags::HAS_ADD | feat_of_all(items),
            Self::Mul(items) => FeatFlags::HAS_MUL | feat_of_all(items),
            Self::Pow(base, exp) => FeatFlags::HAS_POW | base.feat_mask() | exp.feat_mask(),
            Self::Fun(kind, args) => FeatFlags::HAS_FUN | kind.feat_bit() | feat_of_all(args),
        }
    }

    /// Structural operation cost mirroring `zym-core`'s `count_ops` with every
    /// wildcard priced at zero (negative integer leaves cost one `NEG`).
    pub const fn pat_ops(&self) -> u16 {
        match self {
            Self::Wild(_) => 0,
            Self::Int(v) => {
                if *v < 0 {
                    1
                } else {
                    0
                }
            }
            Self::Rat(n, d) => {
                let mut c = 0u16;
                if *n < 0 {
                    c += 1;
                }
                if *d > 1 {
                    c += 1;
                }
                c
            }
            Self::Add(items) => {
                let mut sum = 0u16;
                let mut i = 0;
                let mut all_negative = !items.is_empty();
                while i < items.len() {
                    let child = items[i];
                    sum = sum.saturating_add(child.pat_ops());
                    if !child.leading_negative() {
                        all_negative = false;
                    }
                    i += 1;
                }
                if !all_negative {
                    i = 0;
                    while i < items.len() {
                        if items[i].leading_negative() {
                            sum = sum.saturating_sub(1);
                        }
                        i += 1;
                    }
                }
                sum.saturating_add(items.len().saturating_sub(1) as u16)
            }
            Self::Mul(items) => {
                // A leading coefficient child is priced by `local` below,
                // exactly as `zym-core::compute_meta` does.
                let coeff_first =
                    matches!(items.first(), Some(Self::Int(_)) | Some(Self::Rat(_, _)));
                let mut sum = 0u16;
                let mut i = if coeff_first { 1 } else { 0 };
                while i < items.len() {
                    sum = sum.saturating_add(items[i].pat_ops());
                    i += 1;
                }
                let local = match items.first() {
                    Some(c @ Self::Int(_)) | Some(c @ Self::Rat(_, _)) => {
                        let (neg, denom, unit_num) = c.coeff_shape();
                        let mut local = if unit_num {
                            (items.len().saturating_sub(1)).saturating_sub(1)
                        } else {
                            items.len().saturating_sub(1)
                        };
                        if denom {
                            local += 1;
                        }
                        if neg {
                            local += 1;
                        }
                        local
                    }
                    _ => items.len().saturating_sub(1),
                };
                sum.saturating_add(local as u16)
            }
            Self::Pow(base, exp) => 1u16
                .saturating_add(base.pat_ops())
                .saturating_add(exp.pat_ops()),
            Self::Fun(_, args) => 1u16.saturating_add(sum_ops(args)),
        }
    }

    /// Number of trig atoms (Sin/Cos/Tan/Cot/Sec/Csc), matching `n_trig`.
    pub const fn pat_trig(&self) -> u16 {
        match self {
            Self::Wild(_) | Self::Int(_) | Self::Rat(_, _) => 0,
            Self::Add(items) | Self::Mul(items) => sum_trig(items),
            Self::Pow(base, exp) => base.pat_trig().saturating_add(exp.pat_trig()),
            Self::Fun(kind, args) => {
                let own: u16 = if kind.is_trig() { 1 } else { 0 };
                own.saturating_add(sum_trig(args))
            }
        }
    }

    /// Whether the leading coefficient is provably negative.
    pub const fn leading_negative(&self) -> bool {
        match self {
            Self::Int(v) => *v < 0,
            Self::Rat(n, _) => *n < 0,
            Self::Mul(items) => match items.first() {
                Some(Self::Int(v)) => *v < 0,
                Some(Self::Rat(n, _)) => *n < 0,
                _ => false,
            },
            _ => false,
        }
    }

    /// `(negative, denominator > 1, |numerator| == 1)` for a coefficient.
    pub const fn coeff_shape(&self) -> (bool, bool, bool) {
        match self {
            Self::Int(v) => (*v < 0, false, v.unsigned_abs() == 1),
            Self::Rat(n, d) => (*n < 0, *d > 1, n.unsigned_abs() == 1),
            _ => (false, false, false),
        }
    }

    /// Upper bound on how many `NEG` discounts a subtree can obtain inside
    /// additive nodes relative to [`Pat::pat_ops`] (used by the validator).
    pub const fn max_sign_discount(&self) -> u16 {
        match self {
            // A wildcard's own sign is priced by the enclosing `Add` node,
            // never by the wildcard itself.
            Self::Wild(_) | Self::Int(_) | Self::Rat(_, _) => 0,
            Self::Add(items) => {
                let mut d = 0u16;
                let mut i = 0;
                while i < items.len() {
                    let child = items[i];
                    // `pat_ops` already subtracted fixed leading-negative
                    // children; only an unknown sign can add a discount.
                    if !child.provably_nonneg() && !child.leading_negative() {
                        d = d.saturating_add(1);
                    }
                    d = d.saturating_add(child.max_sign_discount_inner());
                    i += 1;
                }
                d
            }
            Self::Mul(_) => 0,
            Self::Pow(base, exp) => base
                .max_sign_discount()
                .saturating_add(exp.max_sign_discount()),
            Self::Fun(_, args) => {
                let mut d = 0u16;
                let mut i = 0;
                while i < args.len() {
                    d = d.saturating_add(args[i].max_sign_discount());
                    i += 1;
                }
                d
            }
        }
    }

    const fn max_sign_discount_inner(&self) -> u16 {
        self.max_sign_discount()
    }

    /// Conservative non-negativity proof used for guards and sign discounts.
    pub const fn provably_nonneg(&self) -> bool {
        match self {
            Self::Int(v) => *v >= 0,
            Self::Rat(n, d) => *n >= 0 && *d > 0,
            Self::Fun(FunKind::Exp | FunKind::Cosh | FunKind::Sqrt | FunKind::Abs, _) => true,
            Self::Pow(base, exp) => match exp {
                Self::Int(v) => *v >= 0 && *v % 2 == 0 && base.provably_real(),
                Self::Rat(_, _) => false,
                _ => false,
            },
            Self::Add(items) => {
                let mut i = 0;
                while i < items.len() {
                    if !items[i].provably_nonneg() {
                        return false;
                    }
                    i += 1;
                }
                true
            }
            Self::Mul(items) => {
                let mut i = 0;
                while i < items.len() {
                    if !items[i].provably_nonneg() {
                        return false;
                    }
                    i += 1;
                }
                true
            }
            _ => false,
        }
    }

    /// Conservative real-valuedness proof (symbols are assumed real).
    pub const fn provably_real(&self) -> bool {
        true
    }

    /// Number of occurrences of each wildcard slot in `self`.
    pub fn wild_counts(&self, out: &mut [u8; MAX_RULE_WILDS]) {
        match self {
            Self::Wild(s) => {
                let i = *s as usize;
                if i < MAX_RULE_WILDS {
                    out[i] = out[i].saturating_add(1);
                }
            }
            Self::Int(_) | Self::Rat(_, _) => {}
            Self::Add(items) | Self::Mul(items) => {
                for item in items.iter() {
                    item.wild_counts(out);
                }
            }
            Self::Pow(base, exp) => {
                base.wild_counts(out);
                exp.wild_counts(out);
            }
            Self::Fun(_, args) => {
                for arg in args.iter() {
                    arg.wild_counts(out);
                }
            }
        }
    }

    /// Maximum wildcard slot index appearing in `self`.
    pub fn max_slot(&self) -> Option<u8> {
        match self {
            Self::Wild(s) => Some(*s),
            Self::Int(_) | Self::Rat(_, _) => None,
            Self::Add(items) | Self::Mul(items) => items.iter().filter_map(|p| p.max_slot()).max(),
            Self::Pow(base, exp) => base.max_slot().max(exp.max_slot()),
            Self::Fun(_, args) => args.iter().filter_map(|p| p.max_slot()).max(),
        }
    }
}

const fn feat_of_all(items: &'static [Pat]) -> u32 {
    let mut mask = 0u32;
    let mut i = 0;
    while i < items.len() {
        mask |= items[i].feat_mask();
        i += 1;
    }
    mask
}

const fn sum_ops(items: &'static [Pat]) -> u16 {
    let mut sum = 0u16;
    let mut i = 0;
    while i < items.len() {
        sum = sum.saturating_add(items[i].pat_ops());
        i += 1;
    }
    sum
}

const fn sum_trig(items: &'static [Pat]) -> u16 {
    let mut sum = 0u16;
    let mut i = 0;
    while i < items.len() {
        sum = sum.saturating_add(items[i].pat_trig());
        i += 1;
    }
    sum
}

/// Extra, subtree-shape guard attached to a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    None,
    /// Wildcard 0 must be provably non-negative (`Abs(x) -> x`, `sqrt(x)^2 -> x`).
    ProvablyNonNeg,
    /// Wildcard 0 must lie in `[-1, 1]` (`sin(asin(x)) -> x`).
    ProvablyInUnitInterval,
}

impl Guard {
    fn check(self, arena: &Arena, arg: ExprId) -> bool {
        match self {
            Self::None => true,
            Self::ProvablyNonNeg => provably_nonneg_expr(arena, arg),
            Self::ProvablyInUnitInterval => provably_unit_expr(arena, arg),
        }
    }
}

/// One curated exact rule.
#[derive(Clone, Copy, Debug)]
pub struct TableRule {
    pub name: &'static str,
    pub lhs: Pat,
    pub rhs: Pat,
    pub head_op: Op,
    pub head_fun: Option<FunKind>,
    pub req_feat_mask: u32,
    pub min_ops: u16,
    pub pattern_ops: u16,
    /// The identity relies on real branch cuts (`sqrt(x^2)`, `log(exp(x))`).
    pub requires_real: bool,
    pub guard: Guard,
    pub note: &'static str,
}

impl TableRule {
    pub const fn new(
        name: &'static str,
        lhs: Pat,
        rhs: Pat,
        guard: Guard,
        requires_real: bool,
        note: &'static str,
    ) -> Self {
        let (head_op, head_fun) = lhs.head();
        Self {
            name,
            lhs,
            rhs,
            head_op,
            head_fun,
            req_feat_mask: lhs.feat_mask(),
            min_ops: lhs.pat_ops(),
            pattern_ops: lhs.pat_ops(),
            requires_real,
            guard,
            note,
        }
    }

    /// `O(1)` gate check against a node's metadata.
    #[inline(always)]
    pub fn admits(&self, feat_mask: u32, n_ops: u16, max_pattern_ops: Option<u16>) -> bool {
        (feat_mask & self.req_feat_mask) == self.req_feat_mask
            && n_ops >= self.min_ops
            && max_pattern_ops.map_or(true, |max| self.pattern_ops <= max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleViolation {
    NewWildcard(u8),
    DuplicatedWildcard(u8),
    NotMeasureReducing { lhs: u16, rhs: u16 },
    TrigIncreased { lhs: u16, rhs: u16 },
    TooManyWildcards,
    RootIsWildcard,
}

impl RuleViolation {
    pub fn describe(self) -> String {
        match self {
            Self::NewWildcard(s) => format!("rhs introduces wildcard w{s} not present in lhs"),
            Self::DuplicatedWildcard(s) => {
                format!("rhs duplicates wildcard w{s} more often than lhs")
            }
            Self::NotMeasureReducing { lhs, rhs } => {
                format!("not strictly measure-reducing (lhs ops {lhs}, rhs ops {rhs})")
            }
            Self::TrigIncreased { lhs, rhs } => {
                format!("trig count increased (lhs {lhs}, rhs {rhs})")
            }
            Self::TooManyWildcards => "too many wildcard slots".to_string(),
            Self::RootIsWildcard => "table rule root cannot be a wildcard".to_string(),
        }
    }
}

/// Static validator: no new wildcards, non-duplicating, strictly reducing.
pub fn validate_rule(rule: &TableRule) -> Result<(), RuleViolation> {
    if matches!(rule.lhs, Pat::Wild(_)) {
        return Err(RuleViolation::RootIsWildcard);
    }
    if rule
        .lhs
        .max_slot()
        .map_or(false, |s| s as usize >= MAX_RULE_WILDS)
        || rule
            .rhs
            .max_slot()
            .map_or(false, |s| s as usize >= MAX_RULE_WILDS)
    {
        return Err(RuleViolation::TooManyWildcards);
    }
    let mut lhs_counts = [0u8; MAX_RULE_WILDS];
    let mut rhs_counts = [0u8; MAX_RULE_WILDS];
    rule.lhs.wild_counts(&mut lhs_counts);
    rule.rhs.wild_counts(&mut rhs_counts);
    for slot in 0..MAX_RULE_WILDS {
        if rhs_counts[slot] > 0 && lhs_counts[slot] == 0 {
            return Err(RuleViolation::NewWildcard(slot as u8));
        }
        if rhs_counts[slot] > lhs_counts[slot] {
            return Err(RuleViolation::DuplicatedWildcard(slot as u8));
        }
    }
    let lhs_min = rule
        .lhs
        .pat_ops()
        .saturating_sub(rule.lhs.max_sign_discount());
    let rhs_ops = rule.rhs.pat_ops();
    if lhs_min <= rhs_ops {
        return Err(RuleViolation::NotMeasureReducing {
            lhs: lhs_min,
            rhs: rhs_ops,
        });
    }
    if rule.rhs.pat_trig() > rule.lhs.pat_trig() {
        return Err(RuleViolation::TrigIncreased {
            lhs: rule.lhs.pat_trig(),
            rhs: rule.rhs.pat_trig(),
        });
    }
    Ok(())
}

/// Validates every rule in the table, returning the first failure.
pub fn validate_all() -> Result<(), (&'static str, RuleViolation)> {
    for rule in RULES {
        if let Err(issue) = validate_rule(rule) {
            return Err((rule.name, issue));
        }
    }
    Ok(())
}

// ----------------------------------------------------------------------
// Pattern matching / building
// ----------------------------------------------------------------------

type Bindings = [Option<ExprId>; MAX_RULE_WILDS];

fn numeric(arena: &Arena, id: ExprId) -> Option<(i128, i128)> {
    crate::engine::expr_rational(arena, id)
}

fn match_node(arena: &Arena, pat: &Pat, id: ExprId, binds: &mut Bindings) -> bool {
    match pat {
        Pat::Wild(slot) => {
            let slot = *slot as usize;
            if slot >= MAX_RULE_WILDS {
                return false;
            }
            match binds[slot] {
                Some(bound) => expr_eq(arena, bound, id),
                None => {
                    binds[slot] = Some(id);
                    true
                }
            }
        }
        Pat::Int(v) => numeric(arena, id) == Some((*v as i128, 1)),
        Pat::Rat(n, d) => numeric(arena, id) == Some((*n as i128, *d as i128)),
        Pat::Add(pats) => arena.op(id) == Op::Add && match_ac(arena, pats, id, binds),
        Pat::Mul(pats) => arena.op(id) == Op::Mul && match_ac(arena, pats, id, binds),
        Pat::Pow(base, exp) => {
            if arena.op(id) != Op::Pow {
                return false;
            }
            let children = arena.children_of(id);
            children.len() == 2
                && match_node(arena, base, children[0], binds)
                && match_node(arena, exp, children[1], binds)
        }
        Pat::Fun(kind, args) => {
            if arena.op(id) != Op::Fun || arena.fun_kind(id) != Some(*kind) {
                return false;
            }
            let children = arena.children_of(id);
            if children.len() != args.len() {
                return false;
            }
            for (pat, &child) in args.iter().zip(children) {
                if !match_node(arena, pat, child, binds) {
                    return false;
                }
            }
            true
        }
    }
}

fn match_ac(arena: &Arena, pats: &'static [Pat], id: ExprId, binds: &mut Bindings) -> bool {
    if pats.len() > MAX_TABLE_ARITY {
        return false;
    }
    let children = arena.children_of(id);
    if children.len() != pats.len() {
        return false;
    }
    let mut used = [false; MAX_TABLE_ARITY];
    assign_ac(arena, pats, children, binds, 0, &mut used)
}

fn assign_ac(
    arena: &Arena,
    pats: &'static [Pat],
    children: &[ExprId],
    binds: &mut Bindings,
    index: usize,
    used: &mut [bool; MAX_TABLE_ARITY],
) -> bool {
    if index == pats.len() {
        return true;
    }
    for i in 0..children.len() {
        if used[i] {
            continue;
        }
        let saved = *binds;
        if match_node(arena, &pats[index], children[i], binds) {
            used[i] = true;
            if assign_ac(arena, pats, children, binds, index + 1, used) {
                return true;
            }
            used[i] = false;
        }
        *binds = saved;
    }
    false
}

fn build_node(
    arena: &Arena,
    region: zym_core::RegionKind,
    pat: &Pat,
    binds: &Bindings,
) -> Option<ExprId> {
    match pat {
        Pat::Wild(slot) => binds.get(*slot as usize).copied().flatten(),
        Pat::Int(v) => Some(arena.int(region, *v)),
        Pat::Rat(n, d) => Some(arena.rat(region, *n, *d)),
        Pat::Add(pats) => {
            let mut children = Vec::with_capacity(pats.len());
            for p in pats.iter() {
                children.push(build_node(arena, region, p, binds)?);
            }
            Some(arena.add(region, &children))
        }
        Pat::Mul(pats) => {
            let mut children = Vec::with_capacity(pats.len());
            for p in pats.iter() {
                children.push(build_node(arena, region, p, binds)?);
            }
            Some(arena.mul(region, &children))
        }
        Pat::Pow(base, exp) => {
            let b = build_node(arena, region, base, binds)?;
            let e = build_node(arena, region, exp, binds)?;
            crate::engine::try_pow(arena, region, b, e)
        }
        Pat::Fun(kind, args) => {
            let mut children = Vec::with_capacity(args.len());
            for p in args.iter() {
                children.push(build_node(arena, region, p, binds)?);
            }
            Some(arena.intern_fun(region, *kind, &children))
        }
    }
}

/// Attempts `rule` at `id`, returning the replacement in `ctx.region`.
///
/// The caller is responsible for the measure/bloat check before committing.
pub fn apply_table_rule(
    ctx: &RuleCtx<'_>,
    rule: &'static TableRule,
    id: ExprId,
    assume_real: bool,
) -> Option<ExprId> {
    if rule.requires_real && !assume_real {
        return None;
    }
    let mut binds: Bindings = [None; MAX_RULE_WILDS];
    if !match_node(ctx.arena, &rule.lhs, id, &mut binds) {
        return None;
    }
    // `assume_real` is a default for *symbols*, not a licence to rewrite
    // explicit complex constants: `abs(i)^2 -> i^2 = -1` and
    // `sqrt((3+4i)^2) -> |3+4i|` are both wrong. Every bound argument of a
    // real-only rule must at least be structurally real.
    if rule.requires_real
        && !binds
            .iter()
            .flatten()
            .all(|&arg| crate::engine::provably_real(ctx.arena, arg))
    {
        return None;
    }
    if let Some(slot) = rule.lhs.max_slot() {
        let arg = binds.get(slot as usize).copied().flatten()?;
        if !rule.guard.check(ctx.arena, arg) {
            return None;
        }
    }
    let out = build_node(ctx.arena, ctx.region, &rule.rhs, &binds)?;
    (out != id).then_some(out)
}

// ----------------------------------------------------------------------
// Expr-level guard proofs
// ----------------------------------------------------------------------

/// `true` when `id` is provably non-negative over the reals.
pub fn provably_nonneg_expr(arena: &Arena, id: ExprId) -> bool {
    if let Some((n, d)) = numeric(arena, id) {
        return n >= 0 && d > 0;
    }
    // Symbol assumptions are part of the proof: `x` with `Positive` (or
    // `NonNegative`) satisfies `|x| = x` and `sqrt(x^2) = x`.
    if arena.ask(id, zym_core::Predicate::NonNegative).is_true()
        || arena.ask(id, zym_core::Predicate::Positive).is_true()
    {
        return true;
    }
    match arena.op(id) {
        Op::Fun => matches!(
            arena.fun_kind(id),
            Some(FunKind::Abs | FunKind::Exp | FunKind::Cosh | FunKind::Sqrt)
        ),
        Op::Pow => {
            let children = arena.children_of(id);
            children.len() == 2
                && numeric(arena, children[1])
                    .map(|(n, d)| d == 1 && n >= 0 && n % 2 == 0)
                    .unwrap_or(false)
        }
        Op::Add | Op::Mul => arena
            .children_of(id)
            .iter()
            .all(|&c| provably_nonneg_expr(arena, c)),
        _ => false,
    }
}

/// `true` when `id` is provably in `[-1, 1]` over the reals.
pub fn provably_unit_expr(arena: &Arena, id: ExprId) -> bool {
    if let Some((n, d)) = numeric(arena, id) {
        return d > 0 && (n as i128).abs() <= d as i128;
    }
    if arena.op(id) == Op::Fun {
        return matches!(
            arena.fun_kind(id),
            Some(FunKind::Sin | FunKind::Cos | FunKind::Tanh)
        );
    }
    false
}

// ----------------------------------------------------------------------
// The curated table
// ----------------------------------------------------------------------

macro_rules! w {
    ($s:expr) => {
        Pat::Wild($s)
    };
}
macro_rules! i {
    ($v:expr) => {
        Pat::Int($v)
    };
}
macro_rules! add {
    [$($p:expr),* $(,)?] => { Pat::Add(&[$($p),*]) };
}
macro_rules! mul {
    [$($p:expr),* $(,)?] => { Pat::Mul(&[$($p),*]) };
}
macro_rules! pow {
    ($b:expr, $e:expr) => {
        Pat::Pow(&$b, &$e)
    };
}
macro_rules! f {
    ($k:ident, [$($p:expr),* $(,)?]) => { Pat::Fun(FunKind::$k, &[$($p),*]) };
}

/// The curated exact ruleset. Order is irrelevant: the discrimination net
/// buckets by head and sorts longest-first.
pub static RULES: &[TableRule] = &[
    // --- exponential / logarithmic -------------------------------------
    TableRule::new(
        "exp-log",
        f!(Exp, [f!(Log, [w!(0)])]),
        w!(0),
        Guard::None,
        false,
        "exp(log(x)) = x (principal, x != 0)",
    ),
    TableRule::new(
        "log-exp",
        f!(Log, [f!(Exp, [w!(0)])]),
        w!(0),
        Guard::None,
        true,
        "log(exp(x)) = x on the real branch",
    ),
    TableRule::new(
        "exp-mul",
        mul![f!(Exp, [w!(0)]), f!(Exp, [w!(1)])],
        f!(Exp, [add![w!(0), w!(1)]]),
        Guard::None,
        false,
        "exp(a) exp(b) = exp(a+b)",
    ),
    TableRule::new(
        "exp-div",
        mul![f!(Exp, [w!(0)]), pow!(f!(Exp, [w!(1)]), i!(-1))],
        f!(Exp, [add![w!(0), mul![i!(-1), w!(1)]]]),
        Guard::None,
        false,
        "exp(a)/exp(b) = exp(a-b)",
    ),
    TableRule::new(
        "exp-cancel",
        mul![f!(Exp, [w!(0)]), f!(Exp, [mul![i!(-1), w!(0)]])],
        i!(1),
        Guard::None,
        false,
        "exp(a) exp(-a) = 1",
    ),
    TableRule::new(
        "log-exp-mul",
        f!(Log, [mul![f!(Exp, [w!(0)]), f!(Exp, [w!(1)])]]),
        add![w!(0), w!(1)],
        Guard::None,
        true,
        "log(exp(a) exp(b)) = a+b on the real branch",
    ),
    TableRule::new(
        "log-exp-div",
        f!(
            Log,
            [mul![f!(Exp, [w!(0)]), pow!(f!(Exp, [w!(1)]), i!(-1))]]
        ),
        add![w!(0), mul![i!(-1), w!(1)]],
        Guard::None,
        true,
        "log(exp(a)/exp(b)) = a-b on the real branch",
    ),
    TableRule::new(
        "exp-log-add",
        f!(Exp, [add![f!(Log, [w!(0)]), f!(Log, [w!(1)])]]),
        mul![w!(0), w!(1)],
        Guard::None,
        false,
        "exp(log a + log b) = a b",
    ),
    // `exp(log a - log b) -> a/b` is exact, but `count_ops(a/b)` is not
    // strictly below the left side's cost, so it is deliberately omitted:
    // Stage-1 rules must strictly reduce the measure (zero-bloat invariant).
    // --- inverse function pairs ----------------------------------------
    TableRule::new(
        "tan-atan",
        f!(Tan, [f!(Atan, [w!(0)])]),
        w!(0),
        Guard::None,
        true,
        "tan(atan(x)) = x for real x",
    ),
    TableRule::new(
        "sin-asin",
        f!(Sin, [f!(Asin, [w!(0)])]),
        w!(0),
        Guard::ProvablyInUnitInterval,
        true,
        "sin(asin(x)) = x only for x in [-1, 1]",
    ),
    // --- absolute value -------------------------------------------------
    TableRule::new(
        "abs-abs",
        f!(Abs, [f!(Abs, [w!(0)])]),
        f!(Abs, [w!(0)]),
        Guard::None,
        false,
        "| |x| | = |x|",
    ),
    TableRule::new(
        "abs-neg",
        f!(Abs, [mul![i!(-1), w!(0)]]),
        f!(Abs, [w!(0)]),
        Guard::None,
        false,
        "|-x| = |x|",
    ),
    TableRule::new(
        "abs-nonneg",
        f!(Abs, [w!(0)]),
        w!(0),
        Guard::ProvablyNonNeg,
        false,
        "|x| = x when x is provably non-negative",
    ),
    TableRule::new(
        "abs-square",
        pow!(f!(Abs, [w!(0)]), i!(2)),
        pow!(w!(0), i!(2)),
        Guard::None,
        true,
        "|x|^2 = x^2 over the reals",
    ),
    TableRule::new(
        "sqrt-square",
        f!(Sqrt, [pow!(w!(0), i!(2))]),
        f!(Abs, [w!(0)]),
        Guard::None,
        true,
        "sqrt(x^2) = |x| over the reals",
    ),
    TableRule::new(
        "sqrt-abs-square",
        f!(Sqrt, [pow!(f!(Abs, [w!(0)]), i!(2))]),
        f!(Abs, [w!(0)]),
        Guard::None,
        false,
        "sqrt(|x|^2) = |x|",
    ),
    TableRule::new(
        "sqrt-square-nonneg",
        pow!(f!(Sqrt, [w!(0)]), i!(2)),
        w!(0),
        Guard::ProvablyNonNeg,
        true,
        "sqrt(x)^2 = x when x is provably non-negative",
    ),
    TableRule::new(
        "cos-neg",
        f!(Cos, [mul![i!(-1), w!(0)]]),
        f!(Cos, [w!(0)]),
        Guard::None,
        false,
        "cos(-x) = cos(x)",
    ),
    TableRule::new(
        "cosh-neg",
        f!(Cosh, [mul![i!(-1), w!(0)]]),
        f!(Cosh, [w!(0)]),
        Guard::None,
        false,
        "cosh(-x) = cosh(x)",
    ),
    // --- circular trig --------------------------------------------------
    TableRule::new(
        "sin2-cos2",
        add![pow!(f!(Sin, [w!(0)]), i!(2)), pow!(f!(Cos, [w!(0)]), i!(2))],
        i!(1),
        Guard::None,
        false,
        "sin^2 + cos^2 = 1",
    ),
    TableRule::new(
        "one-minus-sin2",
        add![i!(1), mul![i!(-1), pow!(f!(Sin, [w!(0)]), i!(2))]],
        pow!(f!(Cos, [w!(0)]), i!(2)),
        Guard::None,
        false,
        "1 - sin^2 = cos^2",
    ),
    TableRule::new(
        "one-minus-cos2",
        add![i!(1), mul![i!(-1), pow!(f!(Cos, [w!(0)]), i!(2))]],
        pow!(f!(Sin, [w!(0)]), i!(2)),
        Guard::None,
        false,
        "1 - cos^2 = sin^2",
    ),
    TableRule::new(
        "one-plus-tan2",
        add![i!(1), pow!(f!(Tan, [w!(0)]), i!(2))],
        pow!(f!(Sec, [w!(0)]), i!(2)),
        Guard::None,
        false,
        "1 + tan^2 = sec^2",
    ),
    TableRule::new(
        "one-plus-cot2",
        add![i!(1), pow!(f!(Cot, [w!(0)]), i!(2))],
        pow!(f!(Csc, [w!(0)]), i!(2)),
        Guard::None,
        false,
        "1 + cot^2 = csc^2",
    ),
    TableRule::new(
        "sec2-minus-one",
        add![pow!(f!(Sec, [w!(0)]), i!(2)), i!(-1)],
        pow!(f!(Tan, [w!(0)]), i!(2)),
        Guard::None,
        false,
        "sec^2 - 1 = tan^2",
    ),
    TableRule::new(
        "csc2-minus-one",
        add![pow!(f!(Csc, [w!(0)]), i!(2)), i!(-1)],
        pow!(f!(Cot, [w!(0)]), i!(2)),
        Guard::None,
        false,
        "csc^2 - 1 = cot^2",
    ),
    TableRule::new(
        "sec2-minus-tan2",
        add![
            pow!(f!(Sec, [w!(0)]), i!(2)),
            mul![i!(-1), pow!(f!(Tan, [w!(0)]), i!(2))]
        ],
        i!(1),
        Guard::None,
        false,
        "sec^2 - tan^2 = 1",
    ),
    TableRule::new(
        "csc2-minus-cot2",
        add![
            pow!(f!(Csc, [w!(0)]), i!(2)),
            mul![i!(-1), pow!(f!(Cot, [w!(0)]), i!(2))]
        ],
        i!(1),
        Guard::None,
        false,
        "csc^2 - cot^2 = 1",
    ),
    TableRule::new(
        "cos2-double",
        add![
            pow!(f!(Cos, [w!(0)]), i!(2)),
            mul![i!(-1), pow!(f!(Sin, [w!(0)]), i!(2))]
        ],
        f!(Cos, [mul![i!(2), w!(0)]]),
        Guard::None,
        false,
        "cos^2 - sin^2 = cos(2x)",
    ),
    TableRule::new(
        "sin-double",
        mul![i!(2), f!(Sin, [w!(0)]), f!(Cos, [w!(0)])],
        f!(Sin, [mul![i!(2), w!(0)]]),
        Guard::None,
        false,
        "2 sin x cos x = sin(2x)",
    ),
    TableRule::new(
        "cos-double",
        add![mul![i!(2), pow!(f!(Cos, [w!(0)]), i!(2))], i!(-1)],
        f!(Cos, [mul![i!(2), w!(0)]]),
        Guard::None,
        false,
        "2 cos^2 - 1 = cos(2x)",
    ),
    TableRule::new(
        "one-minus-2sin2",
        add![i!(1), mul![i!(-2), pow!(f!(Sin, [w!(0)]), i!(2))]],
        f!(Cos, [mul![i!(2), w!(0)]]),
        Guard::None,
        false,
        "1 - 2 sin^2 = cos(2x)",
    ),
    TableRule::new(
        "two-sin2-minus-one",
        add![mul![i!(2), pow!(f!(Sin, [w!(0)]), i!(2))], i!(-1)],
        mul![i!(-1), f!(Cos, [mul![i!(2), w!(0)]])],
        Guard::None,
        false,
        "2 sin^2 - 1 = -cos(2x)",
    ),
    // --- hyperbolic -----------------------------------------------------
    TableRule::new(
        "cosh2-sinh2",
        add![
            pow!(f!(Cosh, [w!(0)]), i!(2)),
            mul![i!(-1), pow!(f!(Sinh, [w!(0)]), i!(2))]
        ],
        i!(1),
        Guard::None,
        false,
        "cosh^2 - sinh^2 = 1",
    ),
    TableRule::new(
        "cosh2-plus-sinh2",
        add![
            pow!(f!(Cosh, [w!(0)]), i!(2)),
            pow!(f!(Sinh, [w!(0)]), i!(2))
        ],
        f!(Cosh, [mul![i!(2), w!(0)]]),
        Guard::None,
        false,
        "cosh^2 + sinh^2 = cosh(2x)",
    ),
    TableRule::new(
        "sinh-double",
        mul![i!(2), f!(Sinh, [w!(0)]), f!(Cosh, [w!(0)])],
        f!(Sinh, [mul![i!(2), w!(0)]]),
        Guard::None,
        false,
        "2 sinh x cosh x = sinh(2x)",
    ),
    TableRule::new(
        "cosh-double",
        add![mul![i!(2), pow!(f!(Cosh, [w!(0)]), i!(2))], i!(-1)],
        f!(Cosh, [mul![i!(2), w!(0)]]),
        Guard::None,
        false,
        "2 cosh^2 - 1 = cosh(2x)",
    ),
    TableRule::new(
        "one-plus-2sinh2",
        add![i!(1), mul![i!(2), pow!(f!(Sinh, [w!(0)]), i!(2))]],
        f!(Cosh, [mul![i!(2), w!(0)]]),
        Guard::None,
        false,
        "1 + 2 sinh^2 = cosh(2x)",
    ),
    TableRule::new(
        "cosh2-minus-one",
        add![pow!(f!(Cosh, [w!(0)]), i!(2)), i!(-1)],
        pow!(f!(Sinh, [w!(0)]), i!(2)),
        Guard::None,
        false,
        "cosh^2 - 1 = sinh^2",
    ),
    TableRule::new(
        "sinh2-plus-one",
        add![pow!(f!(Sinh, [w!(0)]), i!(2)), i!(1)],
        pow!(f!(Cosh, [w!(0)]), i!(2)),
        Guard::None,
        false,
        "sinh^2 + 1 = cosh^2",
    ),
    TableRule::new(
        "sinh2-minus-cosh2",
        add![
            pow!(f!(Sinh, [w!(0)]), i!(2)),
            mul![i!(-1), pow!(f!(Cosh, [w!(0)]), i!(2))]
        ],
        i!(-1),
        Guard::None,
        false,
        "sinh^2 - cosh^2 = -1",
    ),
    // --- reciprocal normalizations and discovered identities (L_max = 4) --
    TableRule::new(
        "recip-sin",
        pow!(f!(Sin, [w!(0)]), i!(-1)),
        f!(Csc, [w!(0)]),
        Guard::None,
        false,
        "1/sin = csc (same domain)",
    ),
    TableRule::new(
        "recip-cos",
        pow!(f!(Cos, [w!(0)]), i!(-1)),
        f!(Sec, [w!(0)]),
        Guard::None,
        false,
        "1/cos = sec (same domain)",
    ),
    TableRule::new(
        "recip-tan",
        pow!(f!(Tan, [w!(0)]), i!(-1)),
        f!(Cot, [w!(0)]),
        Guard::None,
        false,
        "1/tan = cot (same domain)",
    ),
    TableRule::new(
        "recip-cot",
        pow!(f!(Cot, [w!(0)]), i!(-1)),
        f!(Tan, [w!(0)]),
        Guard::None,
        false,
        "1/cot = tan (same domain)",
    ),
    TableRule::new(
        "recip-sec",
        pow!(f!(Sec, [w!(0)]), i!(-1)),
        f!(Cos, [w!(0)]),
        Guard::None,
        false,
        "1/sec = cos (same domain)",
    ),
    TableRule::new(
        "recip-csc",
        pow!(f!(Csc, [w!(0)]), i!(-1)),
        f!(Sin, [w!(0)]),
        Guard::None,
        false,
        "1/csc = sin (same domain)",
    ),
    TableRule::new(
        "sec-neg",
        f!(Sec, [mul![i!(-1), w!(0)]]),
        f!(Sec, [w!(0)]),
        Guard::None,
        false,
        "sec(-x) = sec(x)",
    ),
    TableRule::new(
        "abs-pow-neg2",
        f!(Abs, [pow!(w!(0), i!(-2))]),
        pow!(w!(0), i!(-2)),
        Guard::None,
        true,
        "|x^-2| = x^-2 over the reals",
    ),
    TableRule::new(
        "pow-abs-neg2",
        pow!(f!(Abs, [w!(0)]), i!(-2)),
        pow!(w!(0), i!(-2)),
        Guard::None,
        true,
        "|x|^-2 = x^-2 over the reals",
    ),
    // L_max = 5 discovery (reviewed): relies on x^2 = |x|^2.
    TableRule::new(
        "neg-inv-square",
        pow!(mul![i!(-1), w!(0)], i!(-2)),
        pow!(w!(0), i!(-2)),
        Guard::None,
        true,
        "(-x)^-2 = x^-2",
    ),
    TableRule::new(
        "tan-abs-atan",
        f!(Tan, [f!(Abs, [f!(Atan, [w!(0)])])]),
        f!(Abs, [w!(0)]),
        Guard::None,
        true,
        "tan(|atan x|) = |x|",
    ),
    TableRule::new(
        "abs-cos-atan",
        f!(Abs, [f!(Cos, [f!(Atan, [w!(0)])])]),
        f!(Cos, [f!(Atan, [w!(0)])]),
        Guard::None,
        true,
        "|cos(atan x)| = cos(atan x)",
    ),
    TableRule::new(
        "sin-atan-sinh",
        f!(Sin, [f!(Atan, [f!(Sinh, [w!(0)])])]),
        f!(Tanh, [w!(0)]),
        Guard::None,
        true,
        "sin(atan(sinh x)) = tanh x",
    ),
    TableRule::new(
        "sec-atan-sinh",
        f!(Sec, [f!(Atan, [f!(Sinh, [w!(0)])])]),
        f!(Cosh, [w!(0)]),
        Guard::None,
        true,
        "sec(atan(sinh x)) = cosh x",
    ),
    TableRule::new(
        "atan-tan-tanh",
        f!(Atan, [f!(Tan, [f!(Tanh, [w!(0)])])]),
        f!(Tanh, [w!(0)]),
        Guard::None,
        true,
        "atan(tan(tanh x)) = tanh x (|tanh x| < pi/2)",
    ),
    TableRule::new(
        "asin-sin-tanh",
        f!(Asin, [f!(Sin, [f!(Tanh, [w!(0)])])]),
        f!(Tanh, [w!(0)]),
        Guard::None,
        true,
        "asin(sin(tanh x)) = tanh x (|tanh x| < pi/2)",
    ),
    TableRule::new(
        "abs-log-cosh",
        f!(Abs, [f!(Log, [f!(Cosh, [w!(0)])])]),
        f!(Log, [f!(Cosh, [w!(0)])]),
        Guard::None,
        true,
        "|log(cosh x)| = log(cosh x) (cosh x >= 1)",
    ),
    TableRule::new(
        "sqrt-half",
        pow!(w!(0), Pat::Rat(1, 2)),
        f!(Sqrt, [w!(0)]),
        Guard::ProvablyNonNeg,
        true,
        "x^(1/2) = sqrt(x) when x is provably non-negative",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_curated_rule_is_structurally_sound() {
        if let Err((name, issue)) = validate_all() {
            panic!("rule {name}: {}", issue.describe());
        }
    }

    fn pat_bytes(p: &Pat) -> usize {
        let own = std::mem::size_of::<Pat>();
        match p {
            Pat::Wild(_) | Pat::Int(_) | Pat::Rat(_, _) => own,
            Pat::Add(items) | Pat::Mul(items) => {
                own + std::mem::size_of_val(items) + items.iter().map(pat_bytes).sum::<usize>()
            }
            Pat::Pow(a, b) => own + pat_bytes(a) + pat_bytes(b),
            Pat::Fun(_, args) => {
                own + std::mem::size_of_val(args) + args.iter().map(pat_bytes).sum::<usize>()
            }
        }
    }

    #[test]
    fn table_stays_small() {
        // Each Pat node plus the referenced static slices must stay far below
        // the 256 KB WASM budget.
        let mut bytes = std::mem::size_of_val(RULES);
        for rule in RULES {
            bytes += pat_bytes(&rule.lhs) + pat_bytes(&rule.rhs);
        }
        assert!(bytes < 256 * 1024, "rule table is {bytes} bytes");
        println!(
            "static rule table: {} rules, {} bytes ({:.1} KB)",
            RULES.len(),
            bytes,
            bytes as f64 / 1024.0
        );
    }

    #[test]
    fn matcher_builds_expected_rhs() {
        let arena = Arena::new(4);
        let x = arena.intern_sym(zym_core::RegionKind::Base, arena.symbol("x"));
        let sq = |e: ExprId| {
            arena.pow(
                zym_core::RegionKind::Base,
                e,
                arena.int(zym_core::RegionKind::Base, 2),
            )
        };
        let sin = arena.fun(zym_core::RegionKind::Base, FunKind::Sin, &[x]);
        let cos = arena.fun(zym_core::RegionKind::Base, FunKind::Cos, &[x]);
        let lhs = arena.add(zym_core::RegionKind::Base, &[sq(sin), sq(cos)]);
        let rule = RULES.iter().find(|r| r.name == "sin2-cos2").unwrap();
        let ctx = RuleCtx {
            arena: &arena,
            region: zym_core::RegionKind::Scratch,
        };
        let out = apply_table_rule(&ctx, rule, lhs, true).expect("match");
        let expected = arena.int(zym_core::RegionKind::Scratch, 1);
        assert_eq!(out, expected);
    }
}
