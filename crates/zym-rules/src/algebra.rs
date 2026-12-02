//! Bridge between arena DAGs and the polynomial/factorization engines.
//!
//! * [`expand`] distributes `Mul` over `Add` and expands non-negative integer
//!   powers, using the canonical constructors for like-term collection.
//! * [`cancel`] writes an expression as `P/Q`, converts both sides to
//!   [`MPoly`], divides out `zym_factor::gcd(P, Q)` and rebuilds the DAG.
//! * [`factor_squarefree_expr`] runs Yun's square-free factorization via
//!   `zym-factor` and rebuilds the factored expression.
//!
//! All traversals use explicit heap stacks.

use hashbrown::{HashMap, HashSet};
use malachite_nz::integer::Integer;
use zym_core::{Arena, BigVal, Coeff8, ExprId, Op, RegionKind, SymbolId};
use zym_poly::mpoly::MPoly;
use zym_poly::{add_polys, mul_johnson, Ordering};

/// Maximum exponent expanded by [`expand`] (guards against blowup).
pub const MAX_EXPAND_EXPONENT: u64 = 32;

fn region_of(id: ExprId) -> RegionKind {
    if id.is_scratch() {
        RegionKind::Scratch
    } else {
        RegionKind::Base
    }
}

fn collect_symbols_inner(arena: &Arena, roots: &[ExprId], out: &mut HashSet<u32>) {
    let mut stack: Vec<ExprId> = roots.to_vec();
    while let Some(id) = stack.pop() {
        let node = arena.node(id);
        if node.op() == Op::Sym {
            out.insert(node.payload);
        }
        if !node.is_leaf() {
            for &c in arena.children_of(id) {
                stack.push(c);
            }
        }
    }
}

/// Deterministically ordered symbols occurring in `roots`.
pub fn collect_symbols(arena: &Arena, roots: &[ExprId]) -> Vec<SymbolId> {
    let mut seen = HashSet::new();
    collect_symbols_inner(arena, roots, &mut seen);
    let mut ids: Vec<SymbolId> = seen.into_iter().map(SymbolId).collect();
    ids.zym_stable_by(|a, b| arena.symbols.name(*a).cmp(arena.symbols.name(*b)));
    ids
}

/// Interns the symbol list as generator expressions in `region`.
pub fn symbol_generators(arena: &Arena, syms: &[SymbolId], region: RegionKind) -> Vec<ExprId> {
    syms.iter().map(|&s| arena.intern_sym(region, s)).collect()
}

/// Distributes one `Mul` node over already-expanded children.
fn expand_mul(arena: &Arena, region: RegionKind, children: &[ExprId]) -> ExprId {
    let mut acc = ExprId::ONE;
    for &factor in children {
        let terms: &[ExprId] = if arena.op(factor) == Op::Add {
            arena.children_of(factor)
        } else {
            std::slice::from_ref(&factor)
        };
        let acc_terms: &[ExprId] = if arena.op(acc) == Op::Add {
            arena.children_of(acc)
        } else {
            std::slice::from_ref(&acc)
        };
        let mut products = Vec::with_capacity(acc_terms.len().saturating_mul(terms.len()));
        for &a in acc_terms {
            for &b in terms {
                products.push(arena.mul(region, &[a, b]));
            }
        }
        acc = arena.add(region, &products);
    }
    acc
}

fn rat_pow(arena: &Arena, region: RegionKind, num: i128, den: i128, k: u32) -> Option<ExprId> {
    if num == 0 || den == 0 || k > 64 {
        return None;
    }
    let n = num.checked_pow(k)?;
    let d = den.checked_pow(k)?;
    if n > i64::MAX as i128 || d > i64::MAX as i128 {
        return None;
    }
    Some(arena.rat(region, n as i64, d as i64))
}

fn expand_pow(arena: &Arena, region: RegionKind, base: ExprId, exp: ExprId) -> ExprId {
    let Some(c) = arena.coeff_of(exp) else {
        return arena.pow(region, base, exp);
    };
    let Some(n) = arena.coeff_to_i64(region_of(exp), c) else {
        return arena.pow(region, base, exp);
    };
    if n < 0 {
        // Distribute integer reciprocals so `(2 cos x)^-1` can cancel against
        // `2 sin x cos x` the way SymPy's automatic `Pow(Mul)` handling does.
        if let Some((num, den)) = crate::engine::expr_rational(arena, base) {
            if let Some(inv) = rat_pow(arena, region, den, num, (-n) as u32) {
                return inv;
            }
            return arena.pow(region, base, exp);
        }
        if arena.op(base) == Op::Mul {
            let inv: Vec<ExprId> = arena
                .children_of(base)
                .iter()
                .map(|&f| expand_pow(arena, region, f, exp))
                .collect();
            return arena.mul(region, &inv);
        }
        return arena.pow(region, base, exp);
    }
    if n as u64 > MAX_EXPAND_EXPONENT {
        return arena.pow(region, base, exp);
    }
    let base = if arena.op(base) == Op::Mul {
        expand_mul(arena, region, arena.children_of(base))
    } else {
        base
    };
    let mut acc = ExprId::ONE;
    for _ in 0..n {
        acc = expand_mul(arena, region, &[acc, base]);
    }
    acc
}

fn expand_node(arena: &Arena, region: RegionKind, id: ExprId) -> Option<ExprId> {
    match arena.op(id) {
        Op::Mul => Some(expand_mul(arena, region, arena.children_of(id))),
        Op::Pow => {
            let ch = arena.children_of(id);
            if ch.len() == 2 {
                // `0^negative` is undefined; leave it alone instead of
                // materializing an invalid reciprocal.
                if arena.op(ch[0]) == Op::Zero {
                    if let Some((n, _)) = crate::engine::expr_rational(arena, ch[1]) {
                        if n <= 0 {
                            return None;
                        }
                    }
                }
                Some(expand_pow(arena, region, ch[0], ch[1]))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Returns the region of a whole-expression polynomial, or `None` when the
/// expression is not a pure `Add`/`Mul`/`Pow` tree over numbers and symbols
/// with small non-negative integer exponents.
///
/// This is the gate for the `MPoly` fast path: it needs one region-consistent
/// tree so the generator symbol nodes can be matched by id, and it refuses
/// fun atoms and negative/symbolic exponents, which fall back to the generic
/// distribution pass.
fn pure_poly_region(arena: &Arena, root: ExprId) -> Option<RegionKind> {
    let mut region: Option<RegionKind> = None;
    for item in arena.post_order(root) {
        let (id, _) = item.ok()?;
        let this = region_of(id);
        match region {
            None => region = Some(this),
            Some(r) if r == this => {}
            _ => return None,
        }
        match arena.op(id) {
            Op::Zero | Op::Int | Op::Rat | Op::Sym => {}
            Op::Add | Op::Mul => {}
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() != 2 {
                    return None;
                }
                let c = arena.coeff_of(ch[1])?;
                let e = arena.coeff_to_i64(region_of(ch[1]), c)?;
                if e < 0 || e as u64 > MAX_EXPAND_EXPONENT {
                    return None;
                }
            }
            _ => return None,
        }
    }
    region
}

/// Exact expansion: distributes `Mul` over `Add`, expands non-negative
/// integer powers (up to [`MAX_EXPAND_EXPONENT`]) and reassociates through the
/// canonical constructors. The result is promoted to the base region.
///
/// A whole-expression pure polynomial is expanded through [`MPoly`] (binary
/// exponentiation + the Johnson multiplier) and materialized once, which
/// avoids re-interning every intermediate monomial in the generic DAG pass.
pub fn expand(arena: &Arena, expr: ExprId) -> ExprId {
    // A pathological expansion can exhaust the chunked arena; returning the
    // input unchanged is value-preserving and keeps the caller alive.
    if !arena.has_headroom(64) {
        return expr;
    }
    let _scratch = zym_core::ScratchScope::enter(arena);
    if let Some(poly_region) = pure_poly_region(arena, expr) {
        let syms = collect_symbols(arena, &[expr]);
        // `MPolyCtx` requires at least one generator; constant-only
        // expressions are already canonical and need no distribution.
        if !syms.is_empty() {
            let gens = symbol_generators(arena, &syms, poly_region);
            // DegRevLex carries the total degree, so the multiplication
            // router can use the degree-sliced exact array kernel. `to_dag`
            // canonicalises through one `add`, so the term order here does
            // not affect the returned DAG.
            if let Ok(poly) =
                MPoly::from_dag_in(arena, poly_region, expr, &gens, Ordering::DegRevLex)
            {
                // A base-region input can be expanded straight into Base,
                // skipping a full scratch-to-base promotion of every term.
                if poly_region == RegionKind::Base {
                    return poly.to_dag(arena, RegionKind::Base, &gens);
                }
                let out = poly.to_dag(arena, RegionKind::Scratch, &gens);
                return arena.promote_to_base(out);
            }
        }
    }
    use crate::engine::Rewriter;
    let db = crate::engine::RuleDb::new();
    let mut rw = Rewriter::new(arena, &db);
    // A rule-free bottom-up pass first expands inner nodes; running it twice
    // catches powers produced by distributing a previous level.
    let mut out = rw.bottom_up(expr, |ctx, id| expand_node(ctx.arena, ctx.region, id));
    for _ in 0..4 {
        let next = rw.bottom_up(out, |ctx, id| expand_node(ctx.arena, ctx.region, id));
        if next == out {
            break;
        }
        out = next;
    }
    arena.promote_to_base(out)
}

/// Splits an expression into `(numerator, denominator)` without expanding.
pub(crate) fn num_den(arena: &Arena, region: RegionKind, root: ExprId) -> (ExprId, ExprId) {
    let mut memo: HashMap<ExprId, (ExprId, ExprId)> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(root, 0)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            let c = children[next];
            stack.last_mut().expect("non-empty").1 += 1;
            if c != id && !memo.contains_key(&c) {
                stack.push((c, 0));
            }
            continue;
        }
        stack.pop();
        let node = arena.node(id);
        let pair = match node.op() {
            Op::Zero => (ExprId::ZERO, ExprId::ONE),
            Op::Int => (id, ExprId::ONE),
            Op::Rat => {
                let text = arena.coeff_to_string(arena.coeff_of(id).expect("rat"));
                let big = arena.big_for(region);
                let make = |part: &str| -> Option<ExprId> {
                    let value: Integer = part.trim().parse().ok()?;
                    let coeff = BigVal::from_parts(value, Integer::from(1u32))?;
                    Some(arena.intern_int(region, Coeff8::demote(coeff, big)))
                };
                match text.split_once('/') {
                    // Arbitrary-precision parts must not be truncated through
                    // `i64`: a 1/10^27 coefficient previously became 1/1 and
                    // silently dropped its denominator.
                    Some((n, d)) => match (make(n), make(d)) {
                        (Some(n), Some(d)) => (n, d),
                        _ => (id, ExprId::ONE),
                    },
                    None => (id, ExprId::ONE),
                }
            }
            Op::Sym | Op::Fun | Op::Ext => (id, ExprId::ONE),
            Op::Add => {
                let terms = arena.children_of(id);
                let mut nums = Vec::with_capacity(terms.len());
                let mut dens = Vec::with_capacity(terms.len());
                let mut trivial = true;
                for &t in terms {
                    let (n, d) = memo.get(&t).copied().unwrap_or((t, ExprId::ONE));
                    trivial &= d == ExprId::ONE;
                    nums.push(n);
                    dens.push(d);
                }
                if trivial {
                    // No term carries a denominator, so the sum is already
                    // `N/1`: skip the `k` cross-multiplications wholesale.
                    (arena.add(region, &nums), ExprId::ONE)
                } else {
                    // N = sum_i n_i * prod_{j != i} d_j ; D = prod_j d_j
                    let mut num_terms = Vec::with_capacity(terms.len());
                    for i in 0..terms.len() {
                        let mut factors = vec![nums[i]];
                        for (j, &dj) in dens.iter().enumerate() {
                            if i != j {
                                factors.push(dj);
                            }
                        }
                        num_terms.push(arena.mul(region, &factors));
                    }
                    (arena.add(region, &num_terms), arena.mul(region, &dens))
                }
            }
            Op::Mul => {
                let mut nums = Vec::new();
                let mut dens = Vec::new();
                let mut trivial = true;
                for &c in arena.children_of(id) {
                    let (n, d) = memo.get(&c).copied().unwrap_or((c, ExprId::ONE));
                    trivial &= d == ExprId::ONE;
                    nums.push(n);
                    dens.push(d);
                }
                if trivial {
                    // Every factor is `n_i/1`, so only the numerator product
                    // has to be rebuilt.
                    (arena.mul(region, &nums), ExprId::ONE)
                } else {
                    (arena.mul(region, &nums), arena.mul(region, &dens))
                }
            }
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() != 2 {
                    (id, ExprId::ONE)
                } else if let Some(c) = arena.coeff_of(ch[1]) {
                    match arena.coeff_to_i64(region_of(ch[1]), c) {
                        Some(k) if k < 0 => {
                            let pos = arena.pow(region, ch[0], arena.int(region, -k));
                            (ExprId::ONE, pos)
                        }
                        Some(_) => (id, ExprId::ONE),
                        None => (id, ExprId::ONE),
                    }
                } else {
                    (id, ExprId::ONE)
                }
            }
        };
        memo.insert(id, pair);
    }
    memo.get(&root).copied().unwrap_or((root, ExprId::ONE))
}

fn poly_is_constant(p: &MPoly) -> bool {
    p.len() == 0 || (p.len() == 1 && p.exps_of(0).iter().all(|&e| e == 0))
}

/// Splits an expression into `(numerator, denominator)` with repeated
/// denominators collected once.
///
/// [`num_den`] multiplies every term by the *products* of the other
/// denominators, so a denominator shared by `k` terms enters as `d^k`. The
/// terms of each distinct denominator are summed first, which keeps the result
/// at `d^1` for `1/(x-1) + x/(x-1) + 1/(x+1)` without factoring anything.
fn num_den_combined(arena: &Arena, region: RegionKind, expr: ExprId) -> (ExprId, ExprId) {
    if arena.op(expr) != Op::Add {
        return num_den(arena, region, expr);
    }
    let mut dens: Vec<ExprId> = Vec::new();
    let mut nums: Vec<Vec<ExprId>> = Vec::new();
    for &t in arena.children_of(expr) {
        let (n, d) = num_den(arena, region, t);
        match dens.iter().position(|&e| e == d) {
            Some(i) => nums[i].push(n),
            None => {
                dens.push(d);
                nums.push(vec![n]);
            }
        }
    }
    let mut parts = Vec::with_capacity(dens.len());
    for (&d, ns) in dens.iter().zip(nums.iter()) {
        let n = arena.add(region, ns);
        if d == ExprId::ONE {
            parts.push(n);
        } else {
            let inv = arena.pow(region, d, arena.int(region, -1));
            parts.push(arena.mul(region, &[n, inv]));
        }
    }
    num_den(arena, region, arena.add(region, &parts))
}

/// Cancels equal bases between the positive- and negative-exponent factors of
/// a top-level product, returning `(numerator, denominator)`.
///
/// `P·G·(Q·G)^-1` reduces to `(P, Q)` without expanding either side: factors
/// are grouped by their hash-consed `ExprId` base, exponents are added, and a
/// base that occurs with both signs is rewritten with the leftover exponent.
/// `Pow` of a product is distributed over its children first so `(Q·G)^-1`
/// exposes `G^-1`. Returns `None` when no exponent actually cancels, so the
/// caller keeps its existing behaviour for inputs that are not products.
pub(crate) fn cancel_common_factors(
    arena: &Arena,
    region: RegionKind,
    expr: ExprId,
) -> Option<(ExprId, ExprId)> {
    let mut bases: Vec<ExprId> = Vec::new();
    let mut exps: Vec<i128> = Vec::new();
    let mut has_pos: Vec<bool> = Vec::new();
    let mut has_neg: Vec<bool> = Vec::new();
    let mut index: HashMap<ExprId, usize> = HashMap::new();
    let mut stack: Vec<(ExprId, i128)> = vec![(expr, 1)];
    while let Some((id, scale)) = stack.pop() {
        if scale == 0 {
            continue;
        }
        let node = arena.node(id);
        match node.op() {
            Op::Mul => {
                for &c in arena.children_of(id) {
                    stack.push((c, scale));
                }
                continue;
            }
            Op::Pow if !node.is_leaf() => {
                let ch = arena.children_of(id);
                if ch.len() == 2 {
                    if let Some(e) = arena
                        .coeff_of(ch[1])
                        .and_then(|c| arena.coeff_to_i64(region_of(ch[1]), c))
                    {
                        let e = scale.checked_mul(e as i128)?;
                        if arena.op(ch[0]) == Op::Mul {
                            // `(a·b)^k = a^k·b^k` for integer `k`.
                            for &c in arena.children_of(ch[0]) {
                                stack.push((c, e));
                            }
                            continue;
                        }
                    }
                }
            }
            _ => {}
        }
        let slot = match index.get(&id) {
            Some(&slot) => slot,
            None => {
                index.insert(id, bases.len());
                bases.push(id);
                exps.push(0);
                has_pos.push(false);
                has_neg.push(false);
                bases.len() - 1
            }
        };
        exps[slot] = exps[slot].checked_add(scale)?;
        if scale > 0 {
            has_pos[slot] = true;
        } else {
            has_neg[slot] = true;
        }
    }
    if !(0..bases.len()).any(|i| has_pos[i] && has_neg[i]) {
        return None;
    }
    let mut num_parts: Vec<ExprId> = Vec::new();
    let mut den_parts: Vec<ExprId> = Vec::new();
    for (i, &base) in bases.iter().enumerate() {
        let e = exps[i];
        if e == 0 {
            continue;
        }
        let k = e.unsigned_abs();
        let part = if k == 1 {
            base
        } else {
            arena.pow(region, base, arena.int(region, i64::try_from(k).ok()?))
        };
        if e > 0 {
            num_parts.push(part);
        } else {
            den_parts.push(part);
        }
    }
    let num = if num_parts.is_empty() {
        ExprId::ONE
    } else {
        arena.mul(region, &num_parts)
    };
    let den = if den_parts.is_empty() {
        ExprId::ONE
    } else {
        arena.mul(region, &den_parts)
    };
    Some((num, den))
}

/// Observable outcome of the guarded [`cancel_with_status`] path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelStatus {
    /// The exact cancellation pipeline ran (whether or not a factor cancelled).
    Exact,
    /// A large pair was screened at sample points and left structurally intact.
    CoprimeScreened,
    /// The input exceeds [`CANCEL_MAX_OPS`]; nothing was cancelled.
    SkippedOpsLimit,
    /// The polynomial pair exceeds [`CANCEL_MAX_TERMS`]; nothing was cancelled.
    SkippedTermsLimit,
}

/// Maximum `count_ops` accepted by the guarded cancellation path.
pub const CANCEL_MAX_OPS: usize = 4096;
/// Maximum combined term count accepted by the guarded GCD path.
pub const CANCEL_MAX_TERMS: usize = 400;

/// Cancels common polynomial factors of a rational expression.
///
/// `(x^2 - y^2) / (x - y)` becomes `x + y`; the result is promoted to the
/// base region. If a side is not polynomial the input is returned expanded
/// but otherwise untouched.
///
/// Factors that cancel by hash-consed base identity (`P·G·(Q·G)^-1`) are
/// removed structurally first, so the polynomial GCD only sees the uncancelled
/// remainder. The numerator/denominator split otherwise runs on the
/// *unexpanded* input on purpose. Expanding `(P·G)/(Q·G)` first turns it into
/// a sum of fractions and makes the common-denominator reconstruction raise
/// `P·G`/`Q·G` to a power equal to the number of terms, which is exponentially
/// worse for the polynomial GCD. `MPoly::from_dag` expands the sides it
/// actually needs.
#[inline]
pub fn cancel(arena: &Arena, expr: ExprId) -> ExprId {
    cancel_with_status(arena, expr).0
}

/// [`cancel`] with an observable [`CancelStatus`].
///
/// The guard thresholds are unchanged from the historical `cancel` behaviour,
/// so this entry point has no extra hot-path cost: it is the same code path
/// plus a `Copy` status value.
#[inline]
pub fn cancel_with_status(arena: &Arena, expr: ExprId) -> (ExprId, CancelStatus) {
    cancel_impl(arena, expr, false)
}

/// Exact cancellation that bypasses the [`CANCEL_MAX_OPS`] /
/// [`CANCEL_MAX_TERMS`] guards.
///
/// Intended for callers that explicitly need a normal form on very large
/// rational expressions and accept the runtime cost.
pub fn cancel_exact(arena: &Arena, expr: ExprId) -> ExprId {
    cancel_impl(arena, expr, true).0
}

fn cancel_impl(arena: &Arena, expr: ExprId, exact: bool) -> (ExprId, CancelStatus) {
    // Very large inputs (thousands of DAG nodes, e.g. the adjugate-like
    // numerators a 16x16 symbolic solve produces) cost seconds in the exact
    // multivariate GCD while the value cannot change: cancellation only
    // rewrites the expression. Returning the input unchanged keeps the hot
    // circuit paths bounded. `cancel` remains exact and canonical for the
    // small and medium expressions that make up the public API surface.
    if !exact && arena.count_ops(expr) > CANCEL_MAX_OPS as u32 {
        return (expr, CancelStatus::SkippedOpsLimit);
    }
    let _scratch = zym_core::ScratchScope::enter(arena);
    let region = RegionKind::Scratch;
    let reduced = cancel_common_factors(arena, region, expr);
    let structural = reduced.is_some();
    let (num, den) = match reduced {
        Some(parts) => parts,
        None => num_den(arena, region, expr),
    };
    if den == ExprId::ONE {
        return (
            if structural {
                arena.promote_to_base(num)
            } else {
                expand(arena, expr)
            },
            CancelStatus::Exact,
        );
    }
    let fallback = |arena: &Arena| {
        // SymPy's ``cancel`` returns a canonical numerator/denominator pair even
        // when the two share no factor. Distributing the numerator over the
        // denominator (``expand``) would lose that rational form.
        if den == ExprId::ONE {
            return if structural {
                arena.promote_to_base(num)
            } else {
                expand(arena, expr)
            };
        }
        // SymPy expands both sides of a canonical fraction. That keeps the
        // rational form while still collapsing nested identities such as
        // `(a/sqrt(3)^2 + 1) * sqrt(3)^2`.
        let numerator = expand(arena, num);
        let denominator = expand(arena, den);
        let inv = arena.pow(region, denominator, arena.int(region, -1));
        arena.promote_to_base(arena.mul(region, &[numerator, inv]))
    };
    let syms = collect_symbols(arena, &[num, den]);
    if syms.is_empty() {
        return (fallback(arena), CancelStatus::Exact);
    }
    let gens = symbol_generators(arena, &syms, RegionKind::Base);
    let (Ok(pnum), Ok(pden)) = (
        MPoly::from_dag_in(arena, region, num, &gens, Ordering::Lex),
        MPoly::from_dag_in(arena, region, den, &gens, Ordering::Lex),
    ) else {
        return (fallback(arena), CancelStatus::Exact);
    };
    if poly_is_constant(&pden) {
        // A constant denominator is just a numeric scale: distributing the
        // numerator is exact and collapses like terms (e.g. a residual such as
        // `(A*(t+1) - A*t - A)/10^27` becomes `0`, as in SymPy).
        return (expand(arena, expr), CancelStatus::Exact);
    }
    // Large multivariate polynomials: a sample-point screen proves the GCD is
    // a unit far more cheaply than the exact Brown/Zippel call. Skipping the
    // cancellation then leaves an equivalent fraction, never a wrong result.
    let size = pnum.len() + pden.len();
    if !exact && size > CANCEL_MAX_TERMS {
        // Exact cancellation of a thousand-term multivariate pair costs far
        // more than every other stage combined. Returning the input unchanged
        // is value-preserving; callers that need a normal form still get one
        // for small and medium expressions.
        return (expr, CancelStatus::SkippedTermsLimit);
    }
    if !exact && size > 128 && zym_factor::zpoly::coprime_at_sample_points(&pnum, &pden, arena) {
        return (fallback(arena), CancelStatus::CoprimeScreened);
    }
    let g = zym_factor::gcd(&pnum, &pden, arena);
    if poly_is_constant(&g) {
        return (fallback(arena), CancelStatus::Exact);
    }
    let big = arena.big_for(region);
    let (Some(qnum), Some(qden)) = (pnum.divides(&g, big), pden.divides(&g, big)) else {
        return (fallback(arena), CancelStatus::Exact);
    };
    let n_expr = qnum.to_dag(arena, region, &gens);
    let d_expr = qden.to_dag(arena, region, &gens);
    let out = if d_expr == ExprId::ONE {
        n_expr
    } else {
        let inv = arena.pow(region, d_expr, arena.int(region, -1));
        arena.mul(region, &[n_expr, inv])
    };
    (arena.promote_to_base(out), CancelStatus::Exact)
}

// ----------------------------------------------------------------------
// Rational normal form
// ----------------------------------------------------------------------

/// Recursively flattens `expr` into a single quotient `(N, D)`.
///
/// Nested fractions are folded in one pass: `(a/eps)/(b/eps + c)` becomes
/// `(a, b + c*eps)` instead of requiring two `cancel` calls. Leaves that are
/// not explicitly quotients (`Sym`, functions, extension nodes) act as atoms.
fn rat_parts(arena: &Arena, region: RegionKind, root: ExprId) -> (ExprId, ExprId) {
    let mut memo: HashMap<ExprId, (ExprId, ExprId)> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(root, 0)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            let c = children[next];
            stack.last_mut().expect("non-empty").1 += 1;
            if c != id && !memo.contains_key(&c) {
                stack.push((c, 0));
            }
            continue;
        }
        stack.pop();
        let node = arena.node(id);
        let pair = match node.op() {
            Op::Zero => (ExprId::ZERO, ExprId::ONE),
            Op::Int => (id, ExprId::ONE),
            Op::Rat => {
                let text = arena.coeff_to_string(arena.coeff_of(id).expect("rat"));
                let big = arena.big_for(region);
                let make = |part: &str| -> Option<ExprId> {
                    let value: Integer = part.trim().parse().ok()?;
                    let coeff = BigVal::from_parts(value, Integer::from(1u32))?;
                    Some(arena.intern_int(region, Coeff8::demote(coeff, big)))
                };
                match text.split_once('/') {
                    Some((n, d)) => match (make(n), make(d)) {
                        (Some(n), Some(d)) => (n, d),
                        _ => (id, ExprId::ONE),
                    },
                    None => (id, ExprId::ONE),
                }
            }
            Op::Sym | Op::Fun | Op::Ext => (id, ExprId::ONE),
            Op::Add => {
                let terms = arena.children_of(id);
                let mut nums = Vec::with_capacity(terms.len());
                let mut dens = Vec::with_capacity(terms.len());
                let mut trivial = true;
                for &t in terms {
                    let (n, d) = memo.get(&t).copied().unwrap_or((t, ExprId::ONE));
                    trivial &= d == ExprId::ONE;
                    nums.push(n);
                    dens.push(d);
                }
                if trivial {
                    (arena.add(region, &nums), ExprId::ONE)
                } else {
                    let mut num_terms = Vec::with_capacity(terms.len());
                    for i in 0..terms.len() {
                        let mut factors = vec![nums[i]];
                        for (j, &dj) in dens.iter().enumerate() {
                            if i != j {
                                factors.push(dj);
                            }
                        }
                        num_terms.push(arena.mul(region, &factors));
                    }
                    (arena.add(region, &num_terms), arena.mul(region, &dens))
                }
            }
            Op::Mul => {
                let mut nums = Vec::new();
                let mut dens = Vec::new();
                let mut trivial = true;
                for &c in arena.children_of(id) {
                    let (n, d) = memo.get(&c).copied().unwrap_or((c, ExprId::ONE));
                    trivial &= d == ExprId::ONE;
                    nums.push(n);
                    dens.push(d);
                }
                if trivial {
                    (arena.mul(region, &nums), ExprId::ONE)
                } else {
                    (arena.mul(region, &nums), arena.mul(region, &dens))
                }
            }
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() != 2 {
                    (id, ExprId::ONE)
                } else if let Some(k) = arena.coeff_of(ch[1]).and_then(|c| {
                    arena.coeff_to_i64(
                        if ch[1].is_scratch() {
                            RegionKind::Scratch
                        } else {
                            RegionKind::Base
                        },
                        c,
                    )
                }) {
                    if k == 0 {
                        (ExprId::ONE, ExprId::ONE)
                    } else {
                        let (bn, bd) = memo.get(&ch[0]).copied().unwrap_or((ch[0], ExprId::ONE));
                        let pow = |base: ExprId, e: i64| -> ExprId {
                            if base == ExprId::ONE {
                                ExprId::ONE
                            } else {
                                arena.pow(region, base, arena.int(region, e))
                            }
                        };
                        if k > 0 {
                            // A rational inside the base only needs peeling
                            // when it actually has a denominator; otherwise
                            // keep the original power node verbatim.
                            if bd == ExprId::ONE {
                                (id, ExprId::ONE)
                            } else {
                                (pow(bn, k), pow(bd, k))
                            }
                        } else {
                            (pow(bd, -k), pow(bn, -k))
                        }
                    }
                } else {
                    (id, ExprId::ONE)
                }
            }
        };
        memo.insert(id, pair);
    }
    memo.get(&root).copied().unwrap_or((root, ExprId::ONE))
}

/// `true` when the canonical leading coefficient of `den` is negative.
///
/// The leading term is selected under lexicographic order with symbols sorted
/// by name, which is deterministic and independent of interning order.
fn denominator_is_negative(arena: &Arena, region: RegionKind, den: ExprId) -> bool {
    if let Some(coeff) = arena.coeff_of(den) {
        return arena.coeff_to_string(coeff).starts_with('-');
    }
    let syms = collect_symbols(arena, &[den]);
    if syms.is_empty() {
        return false;
    }
    let gens = symbol_generators(arena, &syms, region);
    let Ok(poly) = MPoly::from_dag_in(arena, region, den, &gens, Ordering::Lex) else {
        return false;
    };
    if poly.is_empty() {
        return false;
    }
    // Unpack to per-variable exponents and compare vectors lexicographically
    // (variable 0 most significant); comparing packed words would order the
    // low-order variable first.
    let nvars = poly.ctx.nvars;
    let mut best = 0usize;
    let mut best_exp = vec![0u64; nvars];
    poly.ctx.unpack(poly.exps_of(0), &mut best_exp);
    let mut exp = vec![0u64; nvars];
    for i in 1..poly.len() {
        poly.ctx.unpack(poly.exps_of(i), &mut exp);
        if exp > best_exp {
            best = i;
            best_exp.clone_from(&exp);
        }
    }
    poly.coeff_of(best).is_negative(arena.big_for(region))
}

/// Cancels a flattened polynomial pair over Q (monomial strip + exact GCD).
fn cancel_flat_pair(
    arena: &Arena,
    region: RegionKind,
    num: ExprId,
    den: ExprId,
) -> (ExprId, ExprId) {
    if arena.op(num) == Op::Zero {
        return (ExprId::ZERO, ExprId::ONE);
    }
    let den_is_one = arena
        .coeff_of(den)
        .map(|coeff| arena.coeff_is_one(region, coeff))
        .unwrap_or(false);
    if den_is_one {
        // A polynomial "quotient" still needs like-term collection:
        // `(x + 1)^2 - x^2 - 2*x - 1` normalises to the canonical zero node.
        return (expand(arena, num), ExprId::ONE);
    }
    // 1. Structural monomial strip: `a*eps / (eps*(b + c*eps))`.
    let quotient = arena.mul(
        region,
        &[num, arena.pow(region, den, arena.int(region, -1))],
    );
    let (num, den) = match cancel_common_factors(arena, region, quotient) {
        Some(parts) => parts,
        None => (num, den),
    };
    if den == ExprId::ONE {
        return (num, ExprId::ONE);
    }
    // 2. Exact polynomial GCD.
    let syms = collect_symbols(arena, &[num, den]);
    if syms.is_empty() {
        return (num, den);
    }
    let gens = symbol_generators(arena, &syms, region);
    let (Ok(pnum), Ok(pden)) = (
        MPoly::from_dag_in(arena, region, num, &gens, Ordering::Lex),
        MPoly::from_dag_in(arena, region, den, &gens, Ordering::Lex),
    ) else {
        return (num, den);
    };
    if pnum.is_empty() {
        // The numerator is identically zero over Q[symbols].
        return (ExprId::ZERO, ExprId::ONE);
    }
    if poly_is_constant(&pden) {
        return (num, den);
    }
    let g = zym_factor::gcd(&pnum, &pden, arena);
    if poly_is_constant(&g) {
        return (num, den);
    }
    let big = arena.big_for(region);
    let (Some(qnum), Some(qden)) = (pnum.divides(&g, big), pden.divides(&g, big)) else {
        return (num, den);
    };
    (
        qnum.to_dag(arena, region, &gens),
        qden.to_dag(arena, region, &gens),
    )
}

/// Flattens `expr` into `(numerator, denominator)` with a positive leading
/// denominator coefficient and exact polynomial cancellation.
pub fn as_numer_denom_flat(arena: &Arena, expr: ExprId) -> (ExprId, ExprId) {
    let _scratch = zym_core::ScratchScope::enter(arena);
    let region = RegionKind::Scratch;
    let (mut num, mut den) = rat_parts(arena, region, expr);
    if denominator_is_negative(arena, region, den) {
        num = arena.neg(region, num);
        den = arena.neg(region, den);
        // Negation produces `-1 * Add(...)`; distribute it so the sign
        // normalisation is observable (`-(-C*R*s - 1)` -> `C*R*s + 1`).
        num = expand(arena, num);
        den = expand(arena, den);
    }
    let (num, den) = cancel_flat_pair(arena, region, num, den);
    (arena.promote_to_base(num), arena.promote_to_base(den))
}

/// Idempotent rational normal form: a single flattened quotient with a
/// positive leading denominator and every exact common factor cancelled.
///
/// `rat_normal(rat_normal(e)) == rat_normal(e)` holds because the second pass
/// reconstructs the same `(N, D)` pair and the exact GCD finds it coprime.
pub fn rat_normal(arena: &Arena, expr: ExprId) -> ExprId {
    let (num, den) = as_numer_denom_flat(arena, expr);
    if den == ExprId::ONE {
        return num;
    }
    // A numeric denominator folds cleanly into the numerator coefficient
    // (`(3x + 2)/6` prints as `x/2 + 1/3`-style canonical Mul).
    if let Some(coeff) = arena.coeff_of(den) {
        let big = arena.big_for(RegionKind::Base);
        if let Some(inv) = Coeff8::ONE.div(coeff, big) {
            let inv_id = arena.intern_int(RegionKind::Base, inv);
            return arena.mul(RegionKind::Base, &[num, inv_id]);
        }
    }
    let inv = arena.pow(RegionKind::Base, den, arena.int(RegionKind::Base, -1));
    arena.mul(RegionKind::Base, &[num, inv])
}

/// Square-free factorization of a polynomial expression:
/// `f = content * prod_i f_i^i`. Non-polynomial inputs are returned unchanged.
pub fn factor_squarefree_expr(arena: &Arena, expr: ExprId) -> ExprId {
    let expanded = expand(arena, expr);
    let syms = collect_symbols(arena, &[expanded]);
    if syms.is_empty() {
        return expanded;
    }
    let gens = symbol_generators(arena, &syms, RegionKind::Base);
    let Ok(poly) = MPoly::from_dag(arena, expanded, &gens, Ordering::Lex) else {
        return expanded;
    };
    let factored = zym_factor::factor_squarefree(&poly, arena);
    if factored.factors.is_empty() {
        return expanded;
    }
    let region = RegionKind::Scratch;
    let mut factors = vec![arena.intern_int(region, factored.content)];
    for (f, mult) in &factored.factors {
        let base = f.to_dag(arena, region, &gens);
        if *mult == 1 {
            factors.push(base);
        } else {
            let e = arena.int(region, *mult as i64);
            factors.push(arena.pow(region, base, e));
        }
    }
    let out = arena.mul(region, &factors);
    arena.promote_to_base(out)
}

/// Multiplies two expanded polynomials (used by tests and the solver).
pub fn mul_polys_expanded(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    mul_johnson(a, b, arena)
}

/// Adds two polynomials (re-exported for the solver).
pub fn add_polys_expanded(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    add_polys(a, b, arena)
}

// ======================================================================
// High-level algebra: factor_expr / collect / together / apart
// ======================================================================

use zym_core::BigArena;
use zym_factor::{factor_univariate_z, FactorExt};
use zym_poly::roots::dense_coeffs_in;

fn base_region() -> RegionKind {
    RegionKind::Base
}

/// Maximal non-polynomial subexpressions (`Fun` / `Ext` nodes).
fn collect_opaque(arena: &Arena, root: ExprId) -> Vec<ExprId> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let node = arena.node(id);
        match node.op() {
            Op::Fun | Op::Ext => out.push(id),
            _ if node.is_leaf() => {}
            _ => {
                for &c in arena.children_of(id) {
                    stack.push(c);
                }
            }
        }
    }
    out
}

fn real_symbol_generators(arena: &Arena, syms: &[SymbolId]) -> Vec<ExprId> {
    syms.iter()
        .map(|&s| arena.intern_sym(base_region(), s))
        .collect()
}

/// Rebuilds `unit * prod factor^mult` from a factorization.
fn factorization_to_expr(
    arena: &Arena,
    unit: Coeff8,
    factors: &[(MPoly, u32)],
    gens: &[ExprId],
) -> ExprId {
    let region = base_region();
    let mut parts: Vec<ExprId> = Vec::new();
    if !unit.is_one(&arena.base_big) {
        parts.push(arena.intern_int(region, unit));
    }
    for (f, m) in factors {
        let base = f.to_dag(arena, region, gens);
        if *m == 1 {
            parts.push(base);
        } else {
            parts.push(arena.pow(region, base, arena.int(region, *m as i64)));
        }
    }
    arena.mul(region, &parts)
}

fn substitute_nodes(arena: &Arena, root: ExprId, map: &[(ExprId, ExprId)]) -> ExprId {
    let region = base_region();
    let mut memo: HashMap<ExprId, ExprId> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(root, 0)];
    while let Some(&(id, next)) = stack.last() {
        if let Some(&replacement) = map.iter().find(|(k, _)| *k == id).map(|(_, v)| v) {
            memo.insert(id, replacement);
            stack.pop();
            continue;
        }
        let children = arena.children_of(id);
        if next < children.len() {
            stack.last_mut().expect("non-empty").1 += 1;
            let c = children[next];
            if c != id && !memo.contains_key(&c) {
                stack.push((c, 0));
            }
            continue;
        }
        stack.pop();
        let mut new_children: Vec<ExprId> = Vec::with_capacity(children.len());
        let mut changed = false;
        for &c in children {
            let nc = memo.get(&c).copied().unwrap_or(c);
            if nc != c {
                changed = true;
            }
            new_children.push(nc);
        }
        let out = if changed {
            if arena.node(id).is_leaf() {
                id
            } else {
                crate::engine::rebuild_node(arena, region, id, &new_children)
            }
        } else {
            id
        };
        memo.insert(id, out);
    }
    memo.get(&root).copied().unwrap_or(root)
}

/// Factors a polynomial expression into canonical irreducible factors.
///
/// Maximal non-polynomial subexpressions (`sin(x)`, `pi`, `RootOf(...)`, ...)
/// are treated as auxiliary generators, so `sin(x)^2 - 1` factors as
/// `(sin(x) - 1)(sin(x) + 1)`. Non-polynomial inputs are returned expanded.
///
/// The expression is read **directly from the caller's arena**:
/// [`MPoly::from_dag`] performs the polynomial expansion of `Add`/`Mul`/`Pow`
/// itself, so neither a private-arena copy round-trip nor a separate DAG-level
/// `expand` pass is needed. The factorization still runs inside
/// `factor_multivariate_z`'s private arena, so intermediate coefficients never
/// reach the caller's `base_big`; the factored result is emitted straight into
/// the caller's arena.
pub fn factor_expr(arena: &Arena, expr: ExprId) -> ExprId {
    let _stage = zym_core::timer("factor_expr");
    factor_expr_impl(arena, expr)
}

fn factor_expr_impl(arena: &Arena, expr: ExprId) -> ExprId {
    let _stage = zym_core::timer("fe.impl");
    // Factoring distributes over products and positive integer powers: the
    // irreducible factors of `u * v` are those of `u` and `v`, and of `u^n`
    // those of `u` with multiplicities scaled by `n`. The canonical `Mul`
    // node built below flattens the child products and re-merges equal bases
    // into powers, so this produces the same canonical form as factoring the
    // expanded product, without the expansion.
    let region = base_region();
    match arena.op(expr) {
        Op::Mul => {
            let children = arena.children_of(expr);
            if children.len() >= 2 {
                let mut parts: Vec<ExprId> = Vec::with_capacity(children.len());
                for &c in children {
                    parts.push(factor_expr_impl(arena, c));
                }
                return arena.mul(region, &parts);
            }
        }
        Op::Pow => {
            let children = arena.children_of(expr);
            if children.len() == 2 {
                if let Some(c) = arena.coeff_of(children[1]) {
                    if let Some(n) = arena.coeff_to_i64(region, c) {
                        if n >= 1 {
                            let base = factor_expr_impl(arena, children[0]);
                            return if n == 1 {
                                base
                            } else {
                                arena.pow(region, base, arena.int(region, n))
                            };
                        }
                    }
                }
            }
        }
        _ => {}
    }
    let mut syms = collect_symbols(arena, &[expr]);
    if syms.is_empty() {
        let opaque = collect_opaque(arena, expr);
        if opaque.is_empty() {
            return expr;
        }
        // No real symbols: opaque nodes still participate as generators.
        syms = Vec::new();
    }
    let opaque = collect_opaque(arena, expr);
    let mut real_gens = real_symbol_generators(arena, &syms);
    let mut target = expr;
    let mut gens_expr: Vec<ExprId> = real_gens.clone();
    if !opaque.is_empty() {
        // Replace every maximal opaque node by a fresh auxiliary symbol.
        let mut replacements = Vec::with_capacity(opaque.len());
        let mut aux_gens = Vec::with_capacity(opaque.len());
        for (i, &node) in opaque.iter().enumerate() {
            let name = format!("__zym_aux_{i}");
            let sym = arena.symbol(&name);
            let sym_expr = arena.intern_sym(base_region(), sym);
            replacements.push((node, sym_expr));
            aux_gens.push(sym_expr);
            gens_expr.push(node);
        }
        target = substitute_nodes(arena, target, &replacements);
        real_gens.append(&mut aux_gens);
    }
    if real_gens.is_empty() {
        return expr;
    }
    let Ok(poly) = ({
        let _t = zym_core::timer("fe.from_dag");
        MPoly::from_dag(arena, target, &real_gens, Ordering::DegRevLex)
    }) else {
        // Not a polynomial in the generators: the documented behaviour is to
        // return the expanded expression.
        return expand(arena, expr);
    };
    let fac = {
        let _t = zym_core::timer("fe.factor");
        poly.factor(arena)
    };
    let _emit = zym_core::timer("fe.emit");
    factorization_to_expr(arena, fac.unit, &fac.factors, &gens_expr)
}

fn term_var_power(arena: &Arena, term: ExprId, var: SymbolId) -> Option<(u32, ExprId)> {
    let region = base_region();
    let is_var = |id: ExprId| {
        let n = arena.node(id);
        n.op() == Op::Sym && n.payload == var.0
    };
    let is_int_exp = |id: ExprId| -> Option<u32> {
        let c = arena.coeff_of(id)?;
        let k = arena.coeff_to_i64(region_of(id), c)?;
        if k >= 0 && k <= u32::MAX as i64 {
            Some(k as u32)
        } else {
            None
        }
    };
    match arena.op(term) {
        Op::Sym if is_var(term) => Some((1, ExprId::ONE)),
        Op::Pow => {
            let ch = arena.children_of(term);
            if ch.len() == 2 && is_var(ch[0]) {
                is_int_exp(ch[1]).map(|k| (k, ExprId::ONE))
            } else {
                None
            }
        }
        Op::Mul => {
            let mut degree = 0u32;
            let mut coeffs: Vec<ExprId> = Vec::new();
            for &c in arena.children_of(term) {
                if is_var(c) {
                    degree += 1;
                } else if arena.op(c) == Op::Pow {
                    let ch = arena.children_of(c);
                    if ch.len() == 2 && is_var(ch[0]) {
                        degree += is_int_exp(ch[1])?;
                    } else {
                        coeffs.push(c);
                    }
                } else {
                    coeffs.push(c);
                }
            }
            let coeff = if coeffs.is_empty() {
                ExprId::ONE
            } else {
                arena.mul(region, &coeffs)
            };
            Some((degree, coeff))
        }
        _ => None,
    }
}

/// Collects terms by powers of `var`.
///
/// `a*x^2 + b*x^2 + c*x + d -> (a + b)*x^2 + c*x + d`. Terms where `var`
/// appears through a non-polynomial subexpression (e.g. `sin(x)`) are treated
/// as degree-zero coefficients.
pub fn collect(arena: &Arena, expr: ExprId, var: SymbolId) -> ExprId {
    let region = base_region();
    let expanded = expand(arena, expr);
    let terms: Vec<ExprId> = if arena.op(expanded) == Op::Add {
        arena.children_of(expanded).to_vec()
    } else {
        vec![expanded]
    };
    let mut groups: Vec<(u32, Vec<ExprId>)> = Vec::new();
    for term in terms {
        let (degree, coeff) = match term_var_power(arena, term, var) {
            Some(v) => v,
            None => (0, term),
        };
        match groups.iter_mut().find(|(d, _)| *d == degree) {
            Some((_, list)) => list.push(coeff),
            None => groups.push((degree, vec![coeff])),
        }
    }
    groups.zym_stable_by_key(|(d, _)| *d);
    let var_expr = arena.intern_sym(region, var);
    let mut parts = Vec::with_capacity(groups.len());
    for (degree, coeffs) in groups {
        let coeff = arena.add(region, &coeffs);
        if degree == 0 {
            parts.push(coeff);
        } else if degree == 1 {
            parts.push(arena.mul(region, &[coeff, var_expr]));
        } else {
            parts.push(arena.mul(
                region,
                &[
                    coeff,
                    arena.pow(region, var_expr, arena.int(region, degree as i64)),
                ],
            ));
        }
    }
    arena.add(region, &parts)
}

fn mul_inv(arena: &Arena, num: ExprId, den: ExprId) -> ExprId {
    if den == ExprId::ONE {
        num
    } else {
        arena.mul(
            base_region(),
            &[
                num,
                arena.pow(base_region(), den, arena.int(base_region(), -1)),
            ],
        )
    }
}

/// True when `p` is primitive with a positive leading coefficient.
fn mpoly_is_primitive(p: &MPoly, big: &BigArena) -> bool {
    let mut g = Coeff8::ZERO;
    for &c in &p.coeffs {
        if c.is_zero(big) {
            continue;
        }
        match g.gcd(c, big) {
            Some(v) => g = v,
            None => return false,
        }
    }
    g.is_one(big)
}

/// A primitive polynomial of total degree one is irreducible, so `factor`
/// Content equality for two polynomials in the same context (big coefficient
/// identities are value-based, not arena-index-based).
fn same_poly_content(a: &MPoly, b: &MPoly, arena: &Arena) -> bool {
    if a.ctx != b.ctx || a.exps != b.exps || a.coeffs.len() != b.coeffs.len() {
        return false;
    }
    let big = arena.big_for(a.ctx.region);
    a.coeffs
        .iter()
        .zip(&b.coeffs)
        .all(|(&x, &y)| x.content_eq(y, big))
}

/// would only hand it back with multiplicity one. Recognising it avoids a full
/// factorization for the common `1/(x-1) + 1/(x+1) + ...` sum.
fn linear_factor(p: &MPoly, big: &BigArena) -> bool {
    if p.is_empty() || !mpoly_is_primitive(p, big) {
        return false;
    }
    let maxes = p.max_per_var();
    if maxes.iter().sum::<u64>() != 1 {
        return false;
    }
    // Its single variable term is the leading term; `Factorization` wants that
    // coefficient positive (a negative one becomes the unit's sign).
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        if vars.iter().any(|&e| e != 0) {
            return p.coeffs[i].is_positive(big);
        }
    }
    false
}

/// Combines a sum of fractions over a common denominator.
///
/// Polynomial denominators are factored with `zym-factor` and the LCM uses the
/// maximum multiplicity of every irreducible factor; non-polynomial
/// denominators fall back to their product. Each distinct denominator is
/// converted and factored once, and the combined numerator is built directly
/// as `sum_i n_i * (L / d_i)` so no term carries its own reciprocal.
pub fn together(arena: &Arena, expr: ExprId) -> ExprId {
    let region = base_region();
    let expanded = expand(arena, expr);
    let terms: Vec<ExprId> = if arena.op(expanded) == Op::Add {
        arena.children_of(expanded).to_vec()
    } else {
        vec![expanded]
    };
    let mut pairs: Vec<(ExprId, ExprId)> = Vec::with_capacity(terms.len());
    for t in terms {
        pairs.push(num_den(arena, region, t));
    }
    if pairs.iter().all(|(_, d)| *d == ExprId::ONE) {
        return expanded;
    }
    let all_roots: Vec<ExprId> = pairs.iter().flat_map(|&(n, d)| [n, d]).collect();
    let syms = collect_symbols(arena, &all_roots);
    let gens = real_symbol_generators(arena, &syms);
    // One conversion and one factorization per distinct denominator: equal
    // denominators are the same hash-consed `ExprId`, and different ones that
    // expand to the same polynomial reuse the earlier factorization.
    let mut unique: Vec<(MPoly, zym_factor::Factorization)> = Vec::new();
    let mut slot_of: Vec<usize> = vec![usize::MAX; pairs.len()];
    let mut polynomial_dens = !syms.is_empty();
    if polynomial_dens {
        for (i, &(_, d)) in pairs.iter().enumerate() {
            if d == ExprId::ONE {
                continue;
            }
            let Ok(p) = MPoly::from_dag(arena, d, &gens, Ordering::Lex) else {
                polynomial_dens = false;
                break;
            };
            let slot = match unique
                .iter()
                .position(|(q, _)| same_poly_content(q, &p, arena))
            {
                Some(slot) => slot,
                None => {
                    let mut fac = if linear_factor(&p, &arena.base_big) {
                        zym_factor::Factorization {
                            unit: Coeff8::ONE,
                            factors: vec![(p.clone(), 1)],
                        }
                    } else {
                        p.factor(arena)
                    };
                    // Guard the LCM against a factorizer unit bug: only use
                    // the factored form when `unit * prod f^m` reconstructs
                    // the denominator exactly. Otherwise fall back to the
                    // plain product denominator (unit one, no factor
                    // sharing), which is always correct.
                    if !same_poly_content(&fac.reconstruct(arena), &p, arena) {
                        fac = zym_factor::Factorization {
                            unit: Coeff8::ONE,
                            factors: vec![(p.clone(), 1)],
                        };
                    }
                    unique.push((p, fac));
                    unique.len() - 1
                }
            };
            slot_of[i] = slot;
        }
    }
    if polynomial_dens {
        let mut lcm_factors: Vec<(MPoly, u32)> = Vec::new();
        for (_, fac) in &unique {
            for (f, m) in &fac.factors {
                if let Some(entry) = lcm_factors.iter_mut().find(|(g, _)| g == f) {
                    entry.1 = entry.1.max(*m);
                } else {
                    lcm_factors.push((f.clone(), *m));
                }
            }
        }
        let mut base_nodes: Vec<ExprId> = Vec::with_capacity(lcm_factors.len());
        let mut pow_nodes: Vec<ExprId> = Vec::with_capacity(lcm_factors.len());
        for (f, m) in &lcm_factors {
            let base = f.to_dag(arena, region, &gens);
            pow_nodes.push(if *m == 1 {
                base
            } else {
                arena.pow(region, base, arena.int(region, *m as i64))
            });
            base_nodes.push(base);
        }
        let d_expr = if pow_nodes.is_empty() {
            ExprId::ONE
        } else {
            arena.mul(region, &pow_nodes)
        };
        // `d = unit * prod f^m`, so `L / d = prod f^(lcm_m - m) / unit`.
        // The `f^lcm_m` nodes of `d_expr` are reused for the factors each
        // denominator already carries.
        let mut missing: Vec<ExprId> = Vec::with_capacity(unique.len());
        for (_, fac) in &unique {
            let mut parts = Vec::new();
            for (j, (f, m)) in lcm_factors.iter().enumerate() {
                let have = fac
                    .factors
                    .iter()
                    .find(|(g, _)| g == f)
                    .map(|(_, k)| *k)
                    .unwrap_or(0);
                if *m > have {
                    let e = *m - have;
                    parts.push(if e == *m {
                        pow_nodes[j]
                    } else if e == 1 {
                        base_nodes[j]
                    } else {
                        arena.pow(region, base_nodes[j], arena.int(region, e as i64))
                    });
                }
            }
            if !fac.unit.is_one(&arena.base_big) {
                match Coeff8::ONE.div(fac.unit, &arena.base_big) {
                    Some(inv) => parts.push(arena.intern_int(region, inv)),
                    None => {
                        polynomial_dens = false;
                        break;
                    }
                }
            }
            missing.push(if parts.is_empty() {
                ExprId::ONE
            } else {
                arena.mul(region, &parts)
            });
        }
        if polynomial_dens {
            let mut num_terms = Vec::with_capacity(pairs.len());
            for (i, &(n, d)) in pairs.iter().enumerate() {
                let miss = if d == ExprId::ONE {
                    d_expr
                } else {
                    missing[slot_of[i]]
                };
                if n == ExprId::ONE {
                    num_terms.push(miss);
                } else {
                    num_terms.push(arena.mul(region, &[n, miss]));
                }
            }
            let n_expr = arena.add(region, &num_terms);
            return mul_inv(arena, n_expr, d_expr);
        }
    }
    // Fallback: product of all denominators.
    let mut d_expr = ExprId::ONE;
    for &(_, d) in &pairs {
        d_expr = arena.mul(region, &[d_expr, d]);
    }
    let mut num_terms = Vec::with_capacity(pairs.len());
    for i in 0..pairs.len() {
        let (n, _) = pairs[i];
        let mut factors = vec![n];
        for (j, &(_, d)) in pairs.iter().enumerate() {
            if i != j {
                factors.push(d);
            }
        }
        num_terms.push(arena.mul(region, &factors));
    }
    let n_expr = arena.add(region, &num_terms);
    mul_inv(arena, n_expr, d_expr)
}

// ----------------------------------------------------------------------
// Dense univariate arithmetic for `apart`
// ----------------------------------------------------------------------

fn dtrim(mut v: Vec<Coeff8>, big: &BigArena) -> Vec<Coeff8> {
    while v.last().map(|c| c.is_zero(big)).unwrap_or(false) {
        v.pop();
    }
    v
}

fn dsub(a: &[Coeff8], b: &[Coeff8], big: &BigArena) -> Vec<Coeff8> {
    let n = a.len().max(b.len());
    let mut out = vec![Coeff8::ZERO; n];
    for i in 0..n {
        out[i] = a
            .get(i)
            .copied()
            .unwrap_or(Coeff8::ZERO)
            .sub(b.get(i).copied().unwrap_or(Coeff8::ZERO), big);
    }
    dtrim(out, big)
}

fn dmul(a: &[Coeff8], b: &[Coeff8], big: &BigArena) -> Vec<Coeff8> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Coeff8::ZERO; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        if x.is_zero(big) {
            continue;
        }
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = out[i + j].add(x.mul(y, big), big);
        }
    }
    dtrim(out, big)
}

fn ddivrem(a: &[Coeff8], b: &[Coeff8], big: &BigArena) -> Option<(Vec<Coeff8>, Vec<Coeff8>)> {
    let b = dtrim(b.to_vec(), big);
    if b.is_empty() {
        return None;
    }
    let mut rem = dtrim(a.to_vec(), big);
    let db = b.len() - 1;
    if rem.len() <= db {
        return Some((Vec::new(), rem));
    }
    let lead = b[db];
    let mut quot = vec![Coeff8::ZERO; rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        // Exact integer quotients are the common case (monic divisors, exact
        // factor division); taking them with `div_exact` keeps the whole
        // elimination integral instead of materializing a rational per step.
        let f = match rem[rem.len() - 1].div_exact(lead, big) {
            Some(q) => q,
            None => rem[rem.len() - 1].div(lead, big)?,
        };
        quot[shift] = f;
        for (i, &c) in b.iter().enumerate() {
            rem[i + shift] = rem[i + shift].sub(f.mul(c, big), big);
        }
        rem = dtrim(rem, big);
    }
    Some((quot, rem))
}

/// Integer content (gcd of the coefficients) of a dense polynomial.
fn dcontent(a: &[Coeff8], big: &BigArena) -> Option<Coeff8> {
    let mut g = Coeff8::ZERO;
    for &c in a {
        if c.is_zero(big) {
            continue;
        }
        g = g.gcd(c, big)?;
    }
    Some(g)
}

/// Divides a dense polynomial by its integer content and makes the leading
/// coefficient positive. `None` when a coefficient is not an integer.
fn dprimitive(a: &[Coeff8], big: &BigArena) -> Option<Vec<Coeff8>> {
    let a = dtrim(a.to_vec(), big);
    if a.is_empty() {
        return Some(a);
    }
    let g = dcontent(&a, big)?;
    let mut out = if g.is_one(big) {
        a
    } else {
        a.iter()
            .map(|&c| c.div_exact(g, big))
            .collect::<Option<Vec<_>>>()?
    };
    if out.last().map(|c| c.is_negative(big)).unwrap_or(false) {
        for c in out.iter_mut() {
            *c = c.neg(big);
        }
    }
    Some(out)
}

/// Pseudo-remainder `lc(b)^k * a mod b`: Euclidean elimination that multiplies
/// by `lc(b)` instead of dividing by it, so integral inputs never produce
/// rational coefficients.
fn dprem(a: &[Coeff8], b: &[Coeff8], big: &BigArena) -> Option<Vec<Coeff8>> {
    let b = dtrim(b.to_vec(), big);
    if b.is_empty() {
        return None;
    }
    let mut r = dtrim(a.to_vec(), big);
    let db = b.len() - 1;
    let lead = b[db];
    while r.len() > db {
        // `r <- lc(b)·r - lc(r)·x^(deg r - deg b)·b`: the leading term is
        // cancelled by construction, so the degree drops every step.
        let shift = r.len() - 1 - db;
        let f = r[r.len() - 1];
        r = dscale(&r, lead, big);
        for (i, &c) in b.iter().enumerate() {
            r[i + shift] = r[i + shift].sub(f.mul(c, big), big);
        }
        r = dtrim(r, big);
    }
    Some(r)
}

/// Primitive polynomial remainder sequence: `lc(b)^k * a mod b` followed by
/// content removal at each step.
fn dgcd_primitive(mut r0: Vec<Coeff8>, mut r1: Vec<Coeff8>, big: &BigArena) -> Option<Vec<Coeff8>> {
    if r0.is_empty() || r1.is_empty() {
        return Some(if r0.is_empty() { r1 } else { r0 });
    }
    loop {
        let r = dprem(&r0, &r1, big)?;
        if r.is_empty() {
            return Some(r1);
        }
        r0 = r1;
        r1 = dprimitive(&r, big)?;
    }
}

/// GCD of two dense polynomials with a positive leading coefficient.
///
/// With integer coefficients the fraction-free primitive PRS is used, so no
/// intermediate rational ever appears; the result is primitive, which is
/// enough for `apart`, where the gcd is divided out exactly.
fn dgcd(a: &[Coeff8], b: &[Coeff8], big: &BigArena) -> Vec<Coeff8> {
    if let (Some(r0), Some(r1)) = (dprimitive(a, big), dprimitive(b, big)) {
        if let Some(g) = dgcd_primitive(r0, r1, big) {
            return g;
        }
    }
    let mut r0 = dtrim(a.to_vec(), big);
    let mut r1 = dtrim(b.to_vec(), big);
    while !r1.is_empty() {
        let (_, r) = ddivrem(&r0, &r1, big).unwrap_or((Vec::new(), Vec::new()));
        r0 = r1;
        r1 = r;
    }
    let r0 = dtrim(r0, big);
    match r0.last() {
        Some(&lead) if !lead.is_zero(big) && !lead.is_one(big) => {
            match Coeff8::ONE.div(lead, big) {
                Some(inv) => r0.iter().map(|&c| c.mul(inv, big)).collect(),
                None => r0,
            }
        }
        _ => r0,
    }
}

fn dpow(a: &[Coeff8], k: u32, big: &BigArena) -> Vec<Coeff8> {
    let mut acc = vec![Coeff8::ONE];
    for _ in 0..k {
        acc = dmul(&acc, a, big);
    }
    acc
}

fn dscale(a: &[Coeff8], s: Coeff8, big: &BigArena) -> Vec<Coeff8> {
    dtrim(a.iter().map(|&c| c.mul(s, big)).collect(), big)
}

fn dense_to_expr(arena: &Arena, d: &[Coeff8], var: ExprId) -> ExprId {
    let region = base_region();
    let mut terms = Vec::new();
    for (e, &c) in d.iter().enumerate() {
        if c.is_zero(&arena.base_big) {
            continue;
        }
        let ce = arena.intern_int(region, c);
        if e == 0 {
            terms.push(ce);
        } else if e == 1 {
            terms.push(arena.mul(region, &[ce, var]));
        } else {
            terms.push(arena.mul(
                region,
                &[ce, arena.pow(region, var, arena.int(region, e as i64))],
            ));
        }
    }
    arena.add(region, &terms)
}

fn egcd_dense(
    a: &[Coeff8],
    b: &[Coeff8],
    big: &BigArena,
) -> (Vec<Coeff8>, Vec<Coeff8>, Vec<Coeff8>) {
    let mut r0 = dtrim(a.to_vec(), big);
    let mut r1 = dtrim(b.to_vec(), big);
    let mut s0 = vec![Coeff8::ONE];
    let mut s1 = Vec::new();
    let mut t0 = Vec::new();
    let mut t1 = vec![Coeff8::ONE];
    while !r1.is_empty() {
        let (q, r) = ddivrem(&r0, &r1, big).unwrap_or((Vec::new(), Vec::new()));
        r0 = r1;
        r1 = r;
        let s2 = dsub(&s0, &dmul(&q, &s1, big), big);
        s0 = s1;
        s1 = s2;
        let t2 = dsub(&t0, &dmul(&q, &t1, big), big);
        t0 = t1;
        t1 = t2;
    }
    (r0, s0, t0)
}

/// Partial fraction decomposition of a univariate rational expression.
///
/// The coefficients must be rational (no residual symbols); unsupported input
/// is returned as `together(expr)`.
/// Partial-fraction decomposition.
///
/// Like [`factor_expr`], the decomposition is computed in a private arena and
/// only the final expression is copied back into the caller's arena.
pub fn apart(arena: &Arena, expr: ExprId, var: SymbolId) -> ExprId {
    let local = zym_core::private_arena();
    let name = arena.symbols.name(var).to_string();
    let Some(local_expr) = local.copy_expr_from(arena, expr, base_region()) else {
        return apart_impl(arena, expr, var);
    };
    let local_var = local.symbols.intern(&name);
    let out = apart_impl(&local, local_expr, local_var);
    arena
        .copy_expr_from(&local, out, base_region())
        .unwrap_or_else(|| apart_impl(arena, expr, var))
}

fn apart_impl(arena: &Arena, expr: ExprId, var: SymbolId) -> ExprId {
    let big = &arena.base_big;
    let region = base_region();
    // One `(numerator, denominator)` split is all this needs: a single
    // rational is already `n·d^-1`, so routing it through `together` first
    // would expand its denominator, invert it and square it (degree 14 over
    // degree 16 for `(2x^2+3x+4)/((x-1)^2(x^2+1))`). A sum of fractions is
    // still collected over its distinct denominators. The denominator is
    // factored exactly once, below.
    let (num, den) = num_den_combined(arena, region, expr);
    let fallback = |arena: &Arena| together(arena, expr);
    if den == ExprId::ONE {
        return expand(arena, expr);
    }
    let var_expr = arena.intern_sym(region, var);
    let gens = [var_expr];
    let (Ok(pnum), Ok(pden)) = (
        MPoly::from_dag(arena, num, &gens, Ordering::Lex),
        MPoly::from_dag(arena, den, &gens, Ordering::Lex),
    ) else {
        return fallback(arena);
    };
    let (Some(mut n), Some(mut d)) = (
        dense_coeffs_in(&pnum, 0, arena),
        dense_coeffs_in(&pden, 0, arena),
    ) else {
        return fallback(arena);
    };
    if d.len() <= 1 {
        return fallback(arena);
    }
    // Cancel the polynomial gcd.
    let g = dgcd(&n, &d, big);
    if g.len() > 1 {
        if let (Some((qn, rn)), Some((qd, rd))) = (ddivrem(&n, &g, big), ddivrem(&d, &g, big)) {
            if rn.is_empty() && rd.is_empty() {
                n = dtrim(qn, big);
                d = dtrim(qd, big);
            }
        }
    }
    if d.len() <= 1 {
        return dense_to_expr(arena, &n, var_expr);
    }
    // Monic denominator.
    let lead = d[d.len() - 1];
    if let Some(inv) = Coeff8::ONE.div(lead, big) {
        n = dscale(&n, inv, big);
        d = dscale(&d, inv, big);
    }
    // Polynomial part.
    let (quot, rem) = ddivrem(&n, &d, big).unwrap_or((Vec::new(), n.clone()));
    if rem.is_empty() {
        return dense_to_expr(arena, &quot, var_expr);
    }
    let d_mp = {
        let ctx = zym_poly::ctx::MPolyCtx::new(1, Ordering::Lex);
        let mut p = MPoly::with_capacity(ctx.clone(), d.len());
        for (e, &c) in d.iter().enumerate() {
            if c.is_zero(big) {
                continue;
            }
            p.push_term(&ctx.pack(&[e as u64]), c);
        }
        p.normalize(arena);
        p
    };
    let fac = factor_univariate_z(&d_mp, 0, arena);
    let mut pieces: Vec<ExprId> = Vec::new();
    if !quot.is_empty() {
        pieces.push(dense_to_expr(arena, &quot, var_expr));
    }
    let r = rem;
    for (f, mult) in &fac.factors {
        if *mult == 0 {
            continue;
        }
        let Some(fp) = dense_coeffs_in(f, 0, arena) else {
            return fallback(arena);
        };
        let p_pow = dpow(&fp, *mult, big);
        let Some((d_i, d_r)) = ddivrem(&d, &p_pow, big) else {
            return fallback(arena);
        };
        if !d_r.is_empty() {
            return fallback(arena);
        }
        let (gcd, s, _t) = egcd_dense(&d_i, &p_pow, big);
        if gcd.len() != 1 {
            return fallback(arena);
        }
        let g0 = gcd[0];
        let Some(inv_g) = Coeff8::ONE.div(g0, big) else {
            return fallback(arena);
        };
        let s = dscale(&s, inv_g, big);
        let a_i = ddivrem(&dmul(&r, &s, big), &p_pow, big)
            .map(|(_, rem)| rem)
            .unwrap_or_default();
        // A_i / p^m = sum_j r_j / p^j.
        let mut cur = a_i;
        let mut power = *mult;
        while power >= 1 && !cur.is_empty() {
            let (q, rr) = ddivrem(&cur, &fp, big).unwrap_or((Vec::new(), Vec::new()));
            if !rr.is_empty() {
                let r_expr = dense_to_expr(arena, &rr, var_expr);
                let p_expr = dense_to_expr(arena, &fp, var_expr);
                let term = if power == 1 {
                    mul_inv(arena, r_expr, p_expr)
                } else {
                    mul_inv(
                        arena,
                        r_expr,
                        arena.pow(region, p_expr, arena.int(region, power as i64)),
                    )
                };
                pieces.push(term);
            }
            cur = q;
            power -= 1;
        }
    }
    arena.add(region, &pieces)
}

use zym_core::sort::ZymSort;
