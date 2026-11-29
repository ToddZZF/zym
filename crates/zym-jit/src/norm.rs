//! Value-independent structural ordering for commutative operands.
//!
//! Canonical `Add`/`Mul` children are stored in an order derived from
//! `cmp_canonical`, whose hash includes numeric literal values. Two skeletons
//! that differ only in patchable literals can therefore reorder their children
//! (and, with FMA fusion, change the rounding of a result). The skeleton cache
//! needs an order that depends on the expression *shape* alone so that a
//! patched template and a fresh compile agree bit-for-bit.
//!
//! Keys computed here treat every patchable numeric literal uniformly
//! (`0x7F`); shape-sensitive literals (`Pow` exponents and `Mul` coefficients
//! `±1`) keep their bits because they select a different lowering shape. Inputs
//! are keyed by caller slot, never by symbol identity.

use hashbrown::HashMap;
use zym_core::{Arena, ExprId, Op};

/// 64-bit mixing step shared with the skeleton cache.
#[inline]
pub(crate) fn mix(a: u64, b: u64) -> u64 {
    (a ^ b).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17)
}

/// Key contributed by a numeric literal occurrence.
///
/// Returns `(structural key, value, shape-sensitive)`. A patchable literal
/// contributes the constant `0x7F`; a shape-sensitive one contributes its bits.
pub(crate) fn const_info(
    arena: &Arena,
    child: ExprId,
    parent_op: Op,
    index: usize,
) -> Option<(u64, f64, bool)> {
    let coeff = arena.coeff_of(child)?;
    let actual = crate::ir::coeff_to_f64(arena, coeff);
    let shape_sensitive = match (parent_op, index) {
        // Pow exponent: lowering selects Recip/Square/Powi/Powf by value.
        (Op::Pow, 1) => true,
        // A -1 (or 1) Mul coefficient selects Neg (or omission).
        (Op::Mul, 0) => actual == -1.0 || actual == 1.0,
        _ => false,
    };
    let key = if shape_sensitive {
        mix(0x1E, actual.to_bits())
    } else {
        0x7F
    };
    Some((key, actual, shape_sensitive))
}

/// Key of one child edge, given precomputed node keys.
pub(crate) fn child_key(
    arena: &Arena,
    child: ExprId,
    parent_op: Op,
    index: usize,
    bound: &HashMap<ExprId, u64>,
    keys: &HashMap<ExprId, u64>,
) -> Option<u64> {
    if let Some(&key) = bound.get(&child) {
        return Some(key);
    }
    if arena.coeff_of(child).is_some() {
        return const_info(arena, child, parent_op, index).map(|(key, _, _)| key);
    }
    keys.get(&child).copied()
}

/// Key of a node from the keys of its children.
fn node_key(
    arena: &Arena,
    id: ExprId,
    bound: &HashMap<ExprId, u64>,
    keys: &HashMap<ExprId, u64>,
) -> u64 {
    if let Some(&key) = bound.get(&id) {
        return key;
    }
    let op = arena.op(id);
    let children = arena.children_of(id);
    if children.is_empty() {
        // Numeric leaves are patchable; any other leaf (a bare symbol) is
        // identified by its value-independent content hash.
        return if arena.coeff_of(id).is_some() {
            0x7F
        } else {
            mix(0x5A, arena.meta(id).hash64)
        };
    }
    let mut child_keys: Vec<u64> = Vec::with_capacity(children.len());
    for (index, &child) in children.iter().enumerate() {
        child_keys.push(
            child_key(arena, child, op, index, bound, keys)
                .unwrap_or_else(|| arena.meta(child).hash64),
        );
    }
    if matches!(op, Op::Add | Op::Mul) {
        child_keys.sort_unstable();
    }
    let mut h = mix(op as u64, children.len() as u64);
    if op == Op::Fun {
        h = mix(h, arena.fun_kind(id).map(|k| k as u64 + 1).unwrap_or(0xC7));
    }
    if op == Op::Ext {
        h = mix(h, arena.ext_of(id).map(|e| e.content_key()).unwrap_or(0xE7));
    }
    for key in child_keys {
        h = mix(h, key);
    }
    h
}

/// Computes value-independent keys for every node reachable from `roots`.
///
/// `bound` maps caller-provided leaves (inputs/params) to their slot keys.
pub(crate) fn compute_keys(
    arena: &Arena,
    bound: &HashMap<ExprId, u64>,
    roots: &[ExprId],
) -> HashMap<ExprId, u64> {
    let mut keys: HashMap<ExprId, u64> = HashMap::new();
    let mut stack: Vec<(ExprId, bool)> = Vec::with_capacity(64);
    for &root in roots.iter().rev() {
        stack.push((root, false));
    }
    while let Some((id, ready)) = stack.pop() {
        if keys.contains_key(&id) {
            continue;
        }
        if !ready {
            stack.push((id, true));
            for &child in arena.children_of(id).iter().rev() {
                if !keys.contains_key(&child) {
                    stack.push((child, false));
                }
            }
            continue;
        }
        let key = node_key(arena, id, bound, &keys);
        keys.insert(id, key);
    }
    keys
}

/// Child indices of a commutative node ordered by structural key.
///
/// Ties fall back to the stored child index; for `Add`/`Mul` a permutation of
/// structurally identical children cannot change the result.
pub(crate) fn ordered_children(
    arena: &Arena,
    op: Op,
    children: &[ExprId],
    bound: &HashMap<ExprId, u64>,
    keys: &HashMap<ExprId, u64>,
) -> Option<Vec<usize>> {
    let mut order: Vec<usize> = (0..children.len()).collect();
    if matches!(op, Op::Add | Op::Mul) && children.len() > 1 {
        let mut keyed: Vec<(u64, usize)> = Vec::with_capacity(children.len());
        for (index, &child) in children.iter().enumerate() {
            keyed.push((child_key(arena, child, op, index, bound, keys)?, index));
        }
        keyed.sort_unstable();
        order = keyed.into_iter().map(|(_, index)| index).collect();
    }
    Some(order)
}

/// Key of a CPE operand: arena expressions use their structural key, promoted
/// temporaries a key derived from their (order-insensitive) plan.
pub(crate) fn operand_key(
    operand: crate::cpe::Operand,
    keys: &HashMap<ExprId, u64>,
    temp_keys: &[u64],
) -> u64 {
    match operand {
        crate::cpe::Operand::Expr(id) => keys.get(&id).copied().unwrap_or(0),
        crate::cpe::Operand::Temp(t) => temp_keys.get(t as usize).copied().unwrap_or(0),
    }
}
