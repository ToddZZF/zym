//! Circuit-domain parallel/impedance simplification.
//!
//! `ExtKind::Parallel(z_1, ..., z_k)` is first-class in `zym-core`; this module
//! adds the two circuit rewrites on top of it:
//!
//! * [`expand_parallel`] rewrites every parallel node to the rational form
//!   `1 / (1/z_1 + ... + 1/z_k)`;
//! * [`fold_parallel`] recognizes impedance networks written in ordinary
//!   arithmetic and folds them back into compact parallel nodes
//!   (`R1*R2/(R1+R2) -> R1 || R2`) using the admittance-domain linearity
//!   algorithm with strict anti-mis-folding guards.
//!
//! These entry points are deliberately **not** part of [`crate::simplify`] or
//! [`crate::simplify_fast`]: generic math users never pay for circuit-specific
//! rewriting. Every traversal is an explicit heap stack and every call runs
//! inside a [`ScratchScope`], so repeated calls reclaim all scratch storage.

use hashbrown::{HashMap, HashSet};
use zym_core::{Arena, ExprId, ExtKind, Op, RegionKind, ScratchScope};

use crate::algebra::{cancel, cancel_common_factors, collect_symbols, num_den};
use crate::engine::{rebuild_node, Rewriter, RuleDb};

/// Configuration for [`fold_parallel_with_config`].
#[derive(Clone, Copy, Debug)]
pub struct ParallelConfig {
    /// Accept candidates that contain a bare numeric impedance branch
    /// (`1 || R2/R1`). Off by default: a dimensionless branch is almost never
    /// a real impedance and is the signature of the voltage-divider misfold.
    pub allow_numeric_branch: bool,
    /// Verify each accepted candidate algebraically
    /// (`cancel(expand_parallel(P) - orig) == 0`). Expensive; useful in tests.
    pub verify: bool,
    /// Largest denominator term count for subset-grouping (`2^n` search).
    pub max_group_terms: usize,
}

impl Default for ParallelConfig {
    fn default() -> Self {
        Self {
            allow_numeric_branch: false,
            verify: false,
            max_group_terms: 10,
        }
    }
}

#[inline]
fn kind_of(id: ExprId) -> RegionKind {
    if id.is_scratch() {
        RegionKind::Scratch
    } else {
        RegionKind::Base
    }
}

#[inline]
fn is_one(arena: &Arena, id: ExprId) -> bool {
    id == ExprId::ONE
        || arena
            .coeff_of(id)
            .map(|c| arena.coeff_is_one(kind_of(id), c))
            == Some(true)
}

fn parallel_ext(arena: &Arena, id: ExprId) -> bool {
    arena.ext_of(id).map(|e| e.kind) == Some(ExtKind::Parallel)
}

fn min_one(arena: &Arena, region: RegionKind) -> ExprId {
    arena.int(region, -1)
}

fn fraction(arena: &Arena, region: RegionKind, num: ExprId, den: ExprId) -> ExprId {
    if is_one(arena, den) {
        num
    } else if is_one(arena, num) {
        let inv = min_one(arena, region);
        arena.pow(region, den, inv)
    } else {
        let inv = min_one(arena, region);
        let inv_den = arena.pow(region, den, inv);
        arena.mul(region, &[num, inv_den])
    }
}

/// Number of symbol-leaf occurrences in the tree expansion of `expr`.
///
/// Shared DAG nodes are counted once per reference, matching the "repeated
/// component symbols" quantity used by the anti-mis-folding guard.
pub fn symbol_occurrences(arena: &Arena, expr: ExprId) -> usize {
    let mut memo: HashMap<ExprId, usize> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(expr, 0)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            let child = children[next];
            stack.last_mut().expect("non-empty").1 += 1;
            if child != id && !memo.contains_key(&child) {
                stack.push((child, 0));
            }
            continue;
        }
        stack.pop();
        let node = arena.node(id);
        let count = if node.op() == Op::Sym {
            1usize
        } else {
            arena.children_of(id).iter().fold(0usize, |acc, c| {
                acc.saturating_add(memo.get(c).copied().unwrap_or(0))
            })
        };
        memo.insert(id, count);
    }
    memo.get(&expr).copied().unwrap_or(0)
}

// ======================================================================
// expand_parallel
// ======================================================================

/// Rewrites every `ExtKind::Parallel` node to `1 / (1/z_1 + ... + 1/z_k)`.
///
/// O(1) fast-exit via [`zym_core::FeatFlags::HAS_PARALLEL`]. The result is
/// promoted to the base region.
pub fn expand_parallel(arena: &mut Arena, expr: ExprId) -> ExprId {
    expand_impl(arena, expr)
}

/// [`expand_parallel`] for callers that only hold a shared [`Arena`]
/// reference.
pub fn expand_parallel_ref(arena: &Arena, expr: ExprId) -> ExprId {
    expand_impl(arena, expr)
}

/// [`expand_parallel`] followed by [`cancel`], returning a canonical rational
/// form.
pub fn expand_parallel_cancel(arena: &mut Arena, expr: ExprId) -> ExprId {
    let expanded = expand_impl(arena, expr);
    if expanded == expr {
        return expanded;
    }
    cancel(arena, expanded)
}

fn expand_impl(arena: &Arena, expr: ExprId) -> ExprId {
    let _scratch = ScratchScope::enter(arena);
    if arena.meta(expr).feat_mask & zym_core::FeatFlags::HAS_PARALLEL == 0 {
        return expr;
    }
    let region = RegionKind::Scratch;
    let mut memo: HashMap<ExprId, ExprId> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(expr, 0)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            let child = children[next];
            stack.last_mut().expect("non-empty").1 += 1;
            if child != id && !memo.contains_key(&child) {
                stack.push((child, 0));
            }
            continue;
        }
        stack.pop();
        let children = arena.children_of(id);
        let mut changed = false;
        let mut new_children: Vec<ExprId> = Vec::with_capacity(children.len());
        for &c in children {
            let nc = memo.get(&c).copied().unwrap_or(c);
            if nc != c {
                changed = true;
            }
            new_children.push(nc);
        }
        let out = if parallel_ext(arena, id) && arena.ext_of(id).map(|e| e.aux_u64()) == Some(0) {
            if new_children.is_empty() {
                arena.const_in(region, zym_core::ConstId::Infinity)
            } else {
                let neg_one = min_one(arena, region);
                let mut sum: Option<ExprId> = None;
                for &z in &new_children {
                    let y = arena.pow(region, z, neg_one);
                    sum = Some(match sum {
                        Some(acc) => arena.add(region, &[acc, y]),
                        None => y,
                    });
                }
                let sum = sum.expect("non-empty parallel");
                arena.pow(region, sum, neg_one)
            }
        } else if changed {
            rebuild_node(arena, region, id, &new_children)
        } else {
            id
        };
        memo.insert(id, out);
    }
    let out = memo.get(&expr).copied().unwrap_or(expr);
    arena.promote_to_base(out)
}

// ======================================================================
// fold_parallel
// ======================================================================

/// Folds impedance networks into compact parallel nodes.
pub fn fold_parallel(arena: &mut Arena, expr: ExprId) -> ExprId {
    fold_parallel_with_config(arena, expr, &ParallelConfig::default())
}

/// [`fold_parallel`] for callers that only hold a shared [`Arena`] reference.
///
/// This is the same implementation as [`fold_parallel`]; the `&mut` in the
/// historical signature is not required because every arena mutation goes
/// through the interior-mutability constructors.
pub fn fold_parallel_ref(arena: &Arena, expr: ExprId) -> ExprId {
    fold_parallel_impl(arena, expr, &ParallelConfig::default())
}

/// [`fold_parallel`] with an explicit [`ParallelConfig`].
pub fn fold_parallel_with_config(
    arena: &mut Arena,
    expr: ExprId,
    config: &ParallelConfig,
) -> ExprId {
    fold_parallel_impl(arena, expr, config)
}

fn fold_parallel_impl(arena: &Arena, expr: ExprId, config: &ParallelConfig) -> ExprId {
    let _scratch = ScratchScope::enter(arena);
    let db = RuleDb::new();
    let mut rw = Rewriter::new(arena, &db);
    let mut out = expr;
    // Newly folded branch impedances can expose another foldable network
    // (nested series-parallel structures); iterate to a (small) fixpoint.
    for _ in 0..4 {
        let next = rw.bottom_up(out, |ctx, id| {
            try_fold_node(ctx.arena, ctx.region, id, config)
        });
        if next == out {
            break;
        }
        out = next;
    }
    arena.promote_to_base(out)
}

fn try_fold_node(
    arena: &Arena,
    region: RegionKind,
    id: ExprId,
    config: &ParallelConfig,
) -> Option<ExprId> {
    if parallel_ext(arena, id) {
        return None;
    }
    let (candidate, recip_sum) = if let Some(terms) = reciprocal_sum_terms(arena, id) {
        (fold_reciprocal_sum(arena, region, terms), true)
    } else {
        (fold_fraction(arena, region, id, config)?, false)
    };
    if candidate == id {
        return None;
    }
    if !accept_candidate(arena, id, candidate, recip_sum, config) {
        return None;
    }
    if config.verify && !parallel_equivalent(arena, candidate, id) {
        return None;
    }
    Some(candidate)
}

/// Exact rational cross-multiplication check `a == b`.
///
/// Both sides are brought to `N/D` form with fractions handled recursively
/// (including nested `Parallel` nodes), then
/// `expand(N_a*D_b - N_b*D_a)` must be exactly zero. Unlike a plain
/// `cancel(a - b)`, this never needs a polynomial denominator that still
/// contains fractions.
pub fn parallel_equivalent(arena: &Arena, a: ExprId, b: ExprId) -> bool {
    let region = RegionKind::Scratch;
    let _scratch = ScratchScope::enter(arena);
    let (na, da) = rational_pair(arena, region, a);
    let (nb, db) = rational_pair(arena, region, b);
    let lhs = arena.mul(region, &[na, db]);
    let rhs = arena.mul(region, &[nb, da]);
    let diff = arena.sub(region, lhs, rhs);
    crate::algebra::expand(arena, diff) == ExprId::ZERO
}

fn rational_pair(arena: &Arena, region: RegionKind, expr: ExprId) -> (ExprId, ExprId) {
    let mut memo: HashMap<ExprId, (ExprId, ExprId)> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(expr, 0)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            let child = children[next];
            stack.last_mut().expect("non-empty").1 += 1;
            if child != id && !memo.contains_key(&child) {
                stack.push((child, 0));
            }
            continue;
        }
        stack.pop();
        let pair = match arena.op(id) {
            Op::Zero | Op::Int | Op::Rat | Op::Sym | Op::Fun => (id, ExprId::ONE),
            Op::Add => {
                let terms = arena.children_of(id);
                if terms.is_empty() {
                    (ExprId::ZERO, ExprId::ONE)
                } else {
                    let mut num_terms = Vec::with_capacity(terms.len());
                    let mut den_factors = Vec::with_capacity(terms.len());
                    for &t in terms {
                        let (_, d) = memo.get(&t).copied().unwrap_or((t, ExprId::ONE));
                        den_factors.push(d);
                    }
                    let den = arena.mul(region, &den_factors);
                    for (i, &t) in terms.iter().enumerate() {
                        let (n, _) = memo.get(&t).copied().unwrap_or((t, ExprId::ONE));
                        let mut factors = Vec::with_capacity(terms.len());
                        factors.push(n);
                        for (j, &d) in den_factors.iter().enumerate() {
                            if i != j && !is_one(arena, d) {
                                factors.push(d);
                            }
                        }
                        num_terms.push(arena.mul(region, &factors));
                    }
                    (arena.add(region, &num_terms), den)
                }
            }
            Op::Mul => {
                let mut nums = Vec::new();
                let mut dens = Vec::new();
                for &c in arena.children_of(id) {
                    let (n, d) = memo.get(&c).copied().unwrap_or((c, ExprId::ONE));
                    if !is_one(arena, n) {
                        nums.push(n);
                    }
                    if !is_one(arena, d) {
                        dens.push(d);
                    }
                }
                (
                    mul_or_one(arena, region, &nums),
                    mul_or_one(arena, region, &dens),
                )
            }
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() != 2 {
                    (id, ExprId::ONE)
                } else {
                    let exp = arena
                        .coeff_of(ch[1])
                        .and_then(|c| arena.coeff_to_i64(kind_of(ch[1]), c));
                    match exp {
                        Some(k) if k != 0 => {
                            let (n, d) = memo.get(&ch[0]).copied().unwrap_or((ch[0], ExprId::ONE));
                            let e = arena.int(region, k.unsigned_abs() as i64);
                            let np = arena.pow(region, n, e);
                            let dp = arena.pow(region, d, e);
                            if k > 0 {
                                (np, dp)
                            } else {
                                (dp, np)
                            }
                        }
                        _ => (id, ExprId::ONE),
                    }
                }
            }
            Op::Ext => {
                if parallel_ext(arena, id) && arena.ext_of(id).map(|e| e.aux_u64()) == Some(0) {
                    let mut nums = Vec::new();
                    let mut dens = Vec::new();
                    for &z in arena.children_of(id) {
                        let (n, d) = memo.get(&z).copied().unwrap_or((z, ExprId::ONE));
                        nums.push(n);
                        dens.push(d);
                    }
                    if nums.is_empty() {
                        (
                            arena.const_in(region, zym_core::ConstId::Infinity),
                            ExprId::ONE,
                        )
                    } else {
                        let nprod = mul_or_one(arena, region, &nums);
                        let mut den_terms = Vec::with_capacity(nums.len());
                        for (i, &d) in dens.iter().enumerate() {
                            let mut factors = Vec::with_capacity(nums.len());
                            if !is_one(arena, d) {
                                factors.push(d);
                            }
                            for (j, &n) in nums.iter().enumerate() {
                                if i != j && !is_one(arena, n) {
                                    factors.push(n);
                                }
                            }
                            den_terms.push(mul_or_one(arena, region, &factors));
                        }
                        (nprod, arena.add(region, &den_terms))
                    }
                } else {
                    (id, ExprId::ONE)
                }
            }
        };
        memo.insert(id, pair);
    }
    memo.get(&expr).copied().unwrap_or((expr, ExprId::ONE))
}

fn mul_or_one(arena: &Arena, region: RegionKind, factors: &[ExprId]) -> ExprId {
    if factors.is_empty() {
        ExprId::ONE
    } else {
        arena.mul(region, factors)
    }
}

/// `(y_1 + ... + y_k)^-1` with `k >= 2` (the explicit admittance form).
fn reciprocal_sum_terms(arena: &Arena, id: ExprId) -> Option<&[ExprId]> {
    if arena.op(id) != Op::Pow {
        return None;
    }
    let ch = arena.children_of(id);
    if ch.len() != 2 {
        return None;
    }
    let c = arena.coeff_of(ch[1])?;
    if arena.coeff_to_i64(kind_of(ch[1]), c) != Some(-1) {
        return None;
    }
    if arena.op(ch[0]) != Op::Add {
        return None;
    }
    let terms = arena.children_of(ch[0]);
    (terms.len() >= 2).then_some(terms)
}

/// Case A: each additive admittance term becomes one impedance branch.
fn fold_reciprocal_sum(arena: &Arena, region: RegionKind, terms: &[ExprId]) -> ExprId {
    let mut branches: Vec<ExprId> = Vec::with_capacity(terms.len());
    for &y in terms {
        branches.push(invert_admittance(arena, region, y));
    }
    arena.parallel(region, &branches)
}

/// `z = 1 / y`, with structural common-factor cancellation.
fn invert_admittance(arena: &Arena, region: RegionKind, y: ExprId) -> ExprId {
    let (num, den) = num_den(arena, region, y);
    let raw = fraction(arena, region, den, num);
    simplify_fraction_structure(arena, region, raw)
}

fn simplify_fraction_structure(arena: &Arena, region: RegionKind, raw: ExprId) -> ExprId {
    if let Some((n, d)) = cancel_common_factors(arena, region, raw) {
        fraction(arena, region, n, d)
    } else {
        raw
    }
}

/// Case B/C: `num / den` with an additive denominator.
fn fold_fraction(
    arena: &Arena,
    region: RegionKind,
    id: ExprId,
    config: &ParallelConfig,
) -> Option<ExprId> {
    let (num, den) = num_den(arena, region, id);
    if is_one(arena, den) || arena.op(den) != Op::Add {
        return None;
    }
    let den_terms = arena.children_of(den);
    if den_terms.len() < 2 {
        return None;
    }
    let (outer, inner_num) = split_outer_prefactor(arena, region, num, den)?;
    let factors: Vec<ExprId> = if arena.op(inner_num) == Op::Mul {
        arena.children_of(inner_num).to_vec()
    } else {
        vec![inner_num]
    };

    let remaining: Vec<ExprId> = den_terms.to_vec();
    let mut used = vec![false; remaining.len()];
    let mut branches: Vec<ExprId> = Vec::new();

    for f in factors {
        // A matched group `A` with `A = N / f` contributes admittance
        // `A / N = 1/f`, i.e. the impedance branch `f`.
        let h = remove_factor(arena, region, inner_num, f);
        if let Some(group) = find_group(arena, region, &remaining, &used, h, config.max_group_terms)
        {
            for &i in &group {
                used[i] = true;
            }
            branches.push(f);
        }
    }

    for (i, &term) in remaining.iter().enumerate() {
        if used[i] {
            continue;
        }
        // Y_i = term / N, so Z_i = N / term (structurally cancelled).
        let inv = min_one(arena, region);
        let inv_term = arena.pow(region, term, inv);
        let raw = arena.mul(region, &[inner_num, inv_term]);
        branches.push(simplify_fraction_structure(arena, region, raw));
    }

    if branches.len() < 2 {
        return None;
    }
    let p = arena.parallel(region, &branches);
    let out = if is_one(arena, outer) {
        p
    } else {
        arena.mul(region, &[outer, p])
    };
    Some(out)
}

/// Splits numerator factors whose symbols do not occur in the denominator
/// (gains, sources, numeric coefficients) into an outer prefactor.
///
/// Returns `None` when nothing would be left to fold.
fn split_outer_prefactor(
    arena: &Arena,
    region: RegionKind,
    num: ExprId,
    den: ExprId,
) -> Option<(ExprId, ExprId)> {
    let den_syms: HashSet<u32> = collect_symbols(arena, &[den])
        .into_iter()
        .map(|s| s.0)
        .collect();
    let factors: Vec<ExprId> = if arena.op(num) == Op::Mul {
        arena.children_of(num).to_vec()
    } else {
        vec![num]
    };
    let mut outer: Vec<ExprId> = Vec::new();
    let mut inner: Vec<ExprId> = Vec::new();
    for f in factors {
        let syms = collect_symbols(arena, &[f]);
        if syms.iter().all(|s| !den_syms.contains(&s.0)) {
            outer.push(f);
        } else {
            inner.push(f);
        }
    }
    if inner.is_empty() {
        return None;
    }
    let outer = if outer.is_empty() {
        ExprId::ONE
    } else {
        arena.mul(region, &outer)
    };
    let inner = arena.mul(region, &inner);
    Some((outer, inner))
}

fn remove_factor(arena: &Arena, region: RegionKind, num: ExprId, factor: ExprId) -> ExprId {
    if arena.op(num) != Op::Mul {
        return if num == factor { ExprId::ONE } else { num };
    }
    let parts: Vec<ExprId> = arena
        .children_of(num)
        .iter()
        .copied()
        .filter(|&c| c != factor)
        .collect();
    if parts.is_empty() {
        ExprId::ONE
    } else {
        arena.mul(region, &parts)
    }
}

fn expr_structurally_eq(arena: &Arena, a: ExprId, b: ExprId) -> bool {
    a == b
        || (arena.op(a) == arena.op(b)
            && arena.meta(a).hash64 == arena.meta(b).hash64
            && arena.structural_cmp(a, b).is_eq())
}

/// Finds a subset of the still-unused denominator terms whose canonical sum
/// equals `target`. Prefers the smallest group, then the lowest index mask.
fn find_group(
    arena: &Arena,
    region: RegionKind,
    terms: &[ExprId],
    used: &[bool],
    target: ExprId,
    max_terms: usize,
) -> Option<Vec<usize>> {
    let available: Vec<usize> = (0..terms.len()).filter(|&i| !used[i]).collect();
    if available.is_empty() {
        return None;
    }
    // Singletons are cheap and cover the monomial/factored cases.
    for &i in &available {
        if expr_structurally_eq(arena, terms[i], target) {
            return Some(vec![i]);
        }
    }
    let n = available.len();
    if n > max_terms || n > 20 {
        return None;
    }
    let mut best: Option<(u32, u32)> = None; // (popcount, mask)
    for mask in 1u32..(1u32 << n) {
        if mask.count_ones() < 2 {
            continue;
        }
        if best.map(|(pc, _)| mask.count_ones() > pc).unwrap_or(false) {
            continue;
        }
        let mut ids: Vec<ExprId> = Vec::with_capacity(mask.count_ones() as usize);
        for (bit, &idx) in available.iter().enumerate() {
            if mask & (1 << bit) != 0 {
                ids.push(terms[idx]);
            }
        }
        if expr_structurally_eq(arena, arena.add(region, &ids), target) {
            match best {
                Some((pc, bm))
                    if pc < mask.count_ones() || (pc == mask.count_ones() && bm <= mask) => {}
                _ => best = Some((mask.count_ones(), mask)),
            }
        }
    }
    let (pc, mask) = best?;
    let _ = pc;
    let mut out = Vec::with_capacity(mask.count_ones() as usize);
    for (bit, &idx) in available.iter().enumerate() {
        if mask & (1 << bit) != 0 {
            out.push(idx);
        }
    }
    Some(out)
}

fn is_numeric_branch(arena: &Arena, id: ExprId) -> bool {
    match arena.op(id) {
        Op::Zero | Op::Int | Op::Rat => true,
        Op::Ext => matches!(
            arena.ext_of(id).map(|e| e.kind),
            Some(ExtKind::Float) | Some(ExtKind::BigFloat) | Some(ExtKind::Const)
        ),
        _ => false,
    }
}

/// Whether the candidate exposes a bare numeric parallel branch. Walks the
/// top-level multiplicative chain so an extracted gain does not hide a
/// dimensionless branch (`2 * (1 || R2/R1)` is still rejected).
fn has_bare_numeric_branch(arena: &Arena, candidate: ExprId) -> bool {
    let mut stack = vec![candidate];
    let mut seen: HashSet<ExprId> = HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        match arena.op(id) {
            Op::Mul => {
                for &c in arena.children_of(id) {
                    if arena.coeff_of(c).is_none() {
                        stack.push(c);
                    }
                }
            }
            Op::Ext if parallel_ext(arena, id) => {
                for &b in arena.children_of(id) {
                    if is_numeric_branch(arena, b) {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

fn accept_candidate(
    arena: &Arena,
    orig: ExprId,
    candidate: ExprId,
    explicit_recip_sum: bool,
    config: &ParallelConfig,
) -> bool {
    if candidate == orig {
        return false;
    }
    if !config.allow_numeric_branch && has_bare_numeric_branch(arena, candidate) {
        return false;
    }
    let before = symbol_occurrences(arena, orig);
    let after = symbol_occurrences(arena, candidate);
    if after < before {
        return true;
    }
    // An explicit `(y_1 + ... + y_k)^-1` was already an admittance sum, so
    // simplification rather than symbol elimination is the acceptance test.
    explicit_recip_sum && arena.meta(candidate).n_ops < arena.meta(orig).n_ops
}
