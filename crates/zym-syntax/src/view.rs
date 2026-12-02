//! Shared presentation view: sign extraction, fraction splitting and the
//! pretty ordering of sums.
//!
//! Everything here is shallow (at most a few arena lookups per node) so the
//! printers can use it while remaining explicit-stack and recursion free.

use zym_core::{Arena, Coeff8, ExprId, Op, SymbolId};

use crate::DisplayOrder;

/// Region owning a coefficient reference (inline values are region agnostic).
#[inline]
pub(crate) fn coeff_region(coeff: Coeff8) -> zym_core::RegionKind {
    if coeff.is_scratch_big() {
        zym_core::RegionKind::Scratch
    } else {
        zym_core::RegionKind::Base
    }
}

/// The name of a `Sym` leaf.
#[inline]
pub(crate) fn sym_name<'a>(arena: &'a Arena, id: ExprId) -> &'a str {
    let payload = arena.node(id).payload;
    arena.symbols.name(SymbolId(payload))
}

/// Whether the printed form of `id` starts with a unary minus.
///
/// Only exact numbers and `Mul` coefficients can carry a negative sign in a
/// canonical arena: `Add` children are normalized terms, `Pow` fractions are
/// printed as `1/...`, and extension atoms never lead with `-`.
pub(crate) fn leading_neg(arena: &Arena, id: ExprId) -> bool {
    match arena.op(id) {
        Op::Int | Op::Rat => arena
            .coeff_of(id)
            .map(|c| arena.coeff_is_negative(coeff_region(c), c))
            .unwrap_or(false),
        Op::Mul => {
            let node = arena.node(id);
            if node.flags & zym_core::NodeFlags::HAS_COEFF == 0 {
                return false;
            }
            arena
                .children_of(id)
                .first()
                .and_then(|&first| arena.coeff_of(first))
                .map(|c| arena.coeff_is_negative(coeff_region(c), c))
                .unwrap_or(false)
        }
        _ => false,
    }
}

/// Magnitude and denominator of a coefficient, rendered as decimal text.
pub(crate) struct CoeffParts {
    /// Absolute numerator.
    pub num: String,
    /// Denominator when the value is not an integer.
    pub den: Option<String>,
}

pub(crate) fn coeff_parts(arena: &Arena, coeff: Coeff8) -> CoeffParts {
    if let Some(v) = coeff.as_small_int() {
        return CoeffParts {
            num: v.unsigned_abs().to_string(),
            den: None,
        };
    }
    if let Some((n, d)) = coeff.as_small_rat() {
        return CoeffParts {
            num: n.unsigned_abs().to_string(),
            den: Some(d.to_string()),
        };
    }
    let value = coeff.to_bigval(arena.big_of_coeff(coeff));
    let magnitude = value.abs();
    CoeffParts {
        num: magnitude.num.to_string(),
        den: if magnitude.is_integer() {
            None
        } else {
            Some(magnitude.den.to_string())
        },
    }
}

/// A factor that moves to the denominator of a product.
#[derive(Clone, Copy)]
pub(crate) struct DenItem {
    pub base: ExprId,
    /// Exponent magnitude (`>= 1`).
    pub exp: i64,
}

/// Presentation split of a `Mul` into sign, coefficient and factors.
pub(crate) struct MulView {
    pub coeff: Option<CoeffParts>,
    pub num: Vec<ExprId>,
    pub den: Vec<DenItem>,
}

/// `Pow(base, exp)` with a negative integer exponent, as `(base, |exp|)`.
pub(crate) fn negative_pow_parts(arena: &Arena, id: ExprId) -> Option<(ExprId, i64)> {
    if arena.op(id) != Op::Pow {
        return None;
    }
    let children = arena.children_of(id);
    if children.len() != 2 {
        return None;
    }
    let exp_coeff = arena.coeff_of(children[1])?;
    let exp = arena.coeff_to_i64(coeff_region(exp_coeff), exp_coeff)?;
    if exp < 0 {
        Some((children[0], -exp))
    } else {
        None
    }
}

/// A `Pow` whose base is an exact number and whose exponent is an exact
/// integer. Evaluating it numerically would lose the original structure, so
/// the printers emit the explicit `pow(base, exp)` escape instead.
pub(crate) fn numeric_pow_escape(arena: &Arena, id: ExprId) -> bool {
    if arena.op(id) != Op::Pow {
        return false;
    }
    let children = arena.children_of(id);
    if children.len() != 2 {
        return false;
    }
    if arena.coeff_of(children[0]).is_none() {
        return false;
    }
    arena
        .coeff_of(children[1])
        .map(|c| arena.coeff_is_integer(coeff_region(c), c))
        .unwrap_or(false)
}

/// `Pow(x, 1/2)` rendered as a square root when `pretty_fractional_roots` is
/// enabled.
pub(crate) fn half_pow(arena: &Arena, id: ExprId) -> Option<ExprId> {
    if arena.op(id) != Op::Pow {
        return None;
    }
    let children = arena.children_of(id);
    if children.len() != 2 {
        return None;
    }
    let exp = arena.coeff_of(children[1])?;
    let (num, den) = exp.as_small_rat()?;
    if num == 1 && den == 2 {
        Some(children[0])
    } else {
        None
    }
}

/// Splits a `Mul` into its printed numerator and denominator.
pub(crate) fn mul_view(arena: &Arena, id: ExprId, order: DisplayOrder) -> MulView {
    let children = arena.children_of(id);
    let mut idx = 0;
    let mut coeff = None;
    if arena.node(id).flags & zym_core::NodeFlags::HAS_COEFF != 0 {
        if let Some(&first) = children.first() {
            if let Some(c) = arena.coeff_of(first) {
                coeff = Some(coeff_parts(arena, c));
                idx = 1;
            }
        }
    }
    let mut num = Vec::with_capacity(children.len().saturating_sub(idx));
    let mut den = Vec::new();
    for &child in &children[idx..] {
        match negative_pow_parts(arena, child) {
            Some((base, exp)) if !numeric_pow_escape(arena, child) => {
                den.push(DenItem { base, exp })
            }
            _ => num.push(child),
        }
    }
    if order != DisplayOrder::Canonical {
        sort_factors(arena, &mut num);
        den.zym_stable_by(|a, b| compare_by_name(arena, a.base, b.base));
    }
    MulView { coeff, num, den }
}

fn sort_factors(arena: &Arena, factors: &mut [ExprId]) {
    factors.zym_stable_by(|&a, &b| compare_by_name(arena, a, b));
}

fn compare_by_name(arena: &Arena, a: ExprId, b: ExprId) -> std::cmp::Ordering {
    match (primary_name(arena, a), primary_name(arena, b)) {
        (Some(x), Some(y)) => x.cmp(y).then_with(|| arena.cmp_canonical(a, b)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => arena.cmp_canonical(a, b),
    }
}

/// The smallest symbol name occurring near the top of `id`. Used only as a
/// deterministic readability key for pretty ordering, so the walk is bounded.
pub(crate) fn primary_name<'a>(arena: &'a Arena, id: ExprId) -> Option<&'a str> {
    // Bounded, allocation-free scan (this is a readability key evaluated
    // O(n log n) times while sorting).
    let mut best: Option<&'a str> = None;
    let mut stack = [(id, 0u32); 64];
    let mut len = 1usize;
    let mut visited = 0usize;
    while len > 0 {
        len -= 1;
        let (node, depth) = stack[len];
        visited += 1;
        if visited > 64 {
            break;
        }
        match arena.op(node) {
            Op::Sym => {
                let name = sym_name(arena, node);
                best = Some(match best {
                    Some(prev) if prev <= name => prev,
                    _ => name,
                });
            }
            Op::Mul | Op::Add | Op::Fun => {
                if depth < 4 {
                    for &child in arena.children_of(node) {
                        if len < stack.len() {
                            stack[len] = (child, depth + 1);
                            len += 1;
                        }
                    }
                }
            }
            Op::Pow => {
                if depth < 4 {
                    if let Some(&base) = arena.children_of(node).first() {
                        if len < stack.len() {
                            stack[len] = (base, depth + 1);
                            len += 1;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    best
}

/// One term of a sum, with the sign that the printer should render as `+` or
/// `-` before it.
#[derive(Clone, Copy)]
pub(crate) struct AddTerm {
    pub id: ExprId,
    pub neg: bool,
}

/// Terms of an `Add` in emission order.
pub(crate) fn add_terms(arena: &Arena, id: ExprId, order: DisplayOrder) -> Vec<AddTerm> {
    let mut terms: Vec<AddTerm> = arena
        .children_of(id)
        .iter()
        .map(|&child| AddTerm {
            id: child,
            neg: leading_neg(arena, child),
        })
        .collect();
    match order {
        DisplayOrder::Pretty => {
            // Precompute the keys once per term: the comparator would
            // otherwise rescan the subtree O(n log n) times.
            let mut keyed: Vec<(bool, bool, u32, Option<&str>, AddTerm)> = terms
                .iter()
                .map(|t| {
                    (
                        is_constant_term(arena, t.id),
                        t.neg,
                        term_degree(arena, t.id),
                        primary_name(arena, t.id),
                        *t,
                    )
                })
                .collect();
            keyed.zym_stable_by(|a, b| {
                a.0.cmp(&b.0)
                    .then_with(|| a.1.cmp(&b.1))
                    .then_with(|| b.2.cmp(&a.2))
                    .then_with(|| match (a.3, b.3) {
                        (Some(x), Some(y)) => x.cmp(y),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    })
                    .then_with(|| arena.cmp_canonical(a.4.id, b.4.id))
            });
            for (slot, (_, _, _, _, term)) in terms.iter_mut().zip(keyed) {
                *slot = term;
            }
        }
        DisplayOrder::Sympy => sort_sympy_terms(arena, &mut terms),
        DisplayOrder::Canonical => {}
    }
    terms
}

/// SymPy `Add` ordering: descending total degree, then descending
/// lexicographic exponent vector over alphabetically sorted symbols.
fn sort_sympy_terms(arena: &Arena, terms: &mut [AddTerm]) {
    // Collect the union of symbol names in deterministic alphabetical order.
    let mut names: Vec<&str> = Vec::new();
    let mut stack: Vec<ExprId> = terms.iter().map(|t| t.id).collect();
    let mut seen: Vec<ExprId> = Vec::new();
    while let Some(id) = stack.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        if arena.op(id) == Op::Sym {
            let name = sym_name(arena, id);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    names.sort_unstable();
    let mut vectors: Vec<Vec<u32>> = Vec::with_capacity(terms.len());
    for term in terms.iter() {
        let mut exps = vec![0u32; names.len()];
        collect_exponents(arena, term.id, &names, &mut exps, 1);
        vectors.push(exps);
    }
    let mut order: Vec<usize> = (0..terms.len()).collect();
    order.zym_stable_by(|&a, &b| {
        let da: u32 = vectors[a].iter().sum();
        let db: u32 = vectors[b].iter().sum();
        db.cmp(&da)
            .then_with(|| vectors[b].cmp(&vectors[a]))
            .then_with(|| arena.cmp_canonical(terms[a].id, terms[b].id))
    });
    let sorted: Vec<AddTerm> = order.iter().map(|&i| terms[i]).collect();
    terms.copy_from_slice(&sorted);
}

fn collect_exponents(arena: &Arena, id: ExprId, names: &[&str], out: &mut [u32], scale: u32) {
    match arena.op(id) {
        Op::Sym => {
            if let Some(index) = names.iter().position(|&name| name == sym_name(arena, id)) {
                out[index] = out[index].saturating_add(scale);
            }
        }
        Op::Mul => {
            for &child in arena.children_of(id) {
                collect_exponents(arena, child, names, out, scale);
            }
        }
        Op::Pow => {
            let children = arena.children_of(id);
            if children.len() == 2 {
                if let Some(coeff) = arena.coeff_of(children[1]) {
                    if let Some(k) = arena.coeff_to_i64(coeff_region(coeff), coeff) {
                        if k > 0 {
                            collect_exponents(
                                arena,
                                children[0],
                                names,
                                out,
                                scale.saturating_mul(k.min(u32::MAX as i64) as u32),
                            );
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// Whether a term is a bare constant leaf (numbers, `pi`, floats, ...).
pub(crate) fn is_constant_term(arena: &Arena, id: ExprId) -> bool {
    match arena.op(id) {
        Op::Zero | Op::Int | Op::Rat => true,
        Op::Ext => matches!(
            arena.ext_of(id).map(|e| e.kind),
            Some(zym_core::ExtKind::Const | zym_core::ExtKind::Float | zym_core::ExtKind::BigFloat)
        ),
        _ => false,
    }
}

/// Shallow polynomial degree used to order pretty sums (`x^2` before `x`).
pub(crate) fn term_degree(arena: &Arena, id: ExprId) -> u32 {
    match arena.op(id) {
        Op::Sym => 1,
        Op::Pow => {
            let children = arena.children_of(id);
            if children.len() == 2 {
                if let Some(c) = arena.coeff_of(children[1]) {
                    if let Some(k) = arena.coeff_to_i64(coeff_region(c), c) {
                        if k > 0 {
                            return (k as u64).min(1_000_000) as u32;
                        }
                    }
                }
            }
            0
        }
        Op::Mul => {
            let mut total = 0u32;
            for &child in arena.children_of(id) {
                if arena.coeff_of(child).is_some() {
                    continue;
                }
                total = total.saturating_add(term_degree(arena, child));
            }
            total
        }
        _ => 0,
    }
}

use zym_core::sort::ZymSort;
