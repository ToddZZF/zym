//! Canonical skeleton normalization (SimpliPy `to_expression` / `to_skeleton`).
//!
//! Two non-destructive views of a DAG:
//!
//! * [`alpha_canonicalize`] renames variables to `x0, x1, ...` in a
//!   deterministic, shape-aware order while preserving exact numeric values;
//! * [`extract_skeleton`] additionally masks every numeric literal with the
//!   `$sk_c` placeholder, separating DAG topology from coefficient values and
//!   returning a stable 64-bit hash plus the ordered constant/variable slots.
//!
//! Both walks use explicit heap stacks. New nodes are interned in the base
//! region; the input DAG is never mutated.

use hashbrown::HashMap;
use zym_core::{Arena, ExprId, ExtKind, NodeFlags, Op, RegionKind, SymbolId};

/// Prefix of the placeholder symbols used for skeleton variables.
pub const SKELETON_VAR_SYMBOL: &str = "$sk_v";
/// Placeholder symbol used for every masked numeric literal.
pub const SKELETON_CONST_SYMBOL: &str = "$sk_c";

/// A skeleton view: topology hash, masked expression, constants and variables.
#[derive(Clone, Debug)]
pub struct ExpressionSkeleton {
    /// Structural hash of `skeleton_expr` (constants and variable names do
    /// not contribute their values/names).
    pub skeleton_hash: u64,
    /// The masked expression, interned in the base region.
    pub skeleton_expr: ExprId,
    /// Numeric literals in deterministic post-order.
    pub consts: Vec<f64>,
    /// Original variables in slot order (`$sk_v{i}` names `vars[i]`).
    pub vars: Vec<SymbolId>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Alpha,
    Skeleton,
}

fn mix(a: u64, b: u64) -> u64 {
    (a ^ b).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17)
}

/// Computes a name- and value-independent shape hash for every node in
/// explicit post-order. Commutative children are shape-sorted first.
fn shape_hashes(arena: &Arena, root: ExprId) -> (Vec<ExprId>, HashMap<ExprId, u64>) {
    let mut order = Vec::new();
    let mut shapes: HashMap<ExprId, u64> = HashMap::new();
    let mut stack: Vec<(ExprId, bool)> = vec![(root, false)];
    while let Some((id, expanded)) = stack.pop() {
        if expanded {
            let h = match arena.op(id) {
                Op::Zero | Op::Int | Op::Rat => mix(0x11, arena.op(id) as u64),
                Op::Sym => mix(0x22, 0),
                Op::Add | Op::Mul => {
                    let mut hs: Vec<u64> = arena
                        .children_of(id)
                        .iter()
                        .map(|&c| shapes.get(&c).copied().unwrap_or(0))
                        .collect();
                    hs.sort_unstable();
                    let mut h = mix(arena.op(id) as u64, hs.len() as u64);
                    for x in hs {
                        h = mix(h, x);
                    }
                    h
                }
                Op::Pow => {
                    let children = arena.children_of(id);
                    let b = children.first().copied().map(|c| shapes[&c]).unwrap_or(0);
                    let e = children.get(1).copied().map(|c| shapes[&c]).unwrap_or(0);
                    mix(mix(Op::Pow as u64, b), e)
                }
                Op::Fun => {
                    let mut h = match arena.fun_kind(id) {
                        Some(kind) => mix(Op::Fun as u64, kind as u64 + 1),
                        None => mix(
                            Op::Fun as u64,
                            arena.fun_custom_symbol(id).map(|s| s.0 as u64).unwrap_or(0),
                        ),
                    };
                    for &c in arena.children_of(id) {
                        h = mix(h, shapes.get(&c).copied().unwrap_or(0));
                    }
                    h
                }
                Op::Ext => {
                    let ext = arena.ext_of(id).expect("extension record");
                    let mut h = mix(Op::Ext as u64, ext.kind as u64 + 1);
                    h = mix(h, ext.sub as u64);
                    h = mix(h, ext.aux_lo as u64);
                    h = mix(h, ext.aux_hi as u64);
                    for &c in arena.children_of(id) {
                        h = mix(h, shapes.get(&c).copied().unwrap_or(0));
                    }
                    h
                }
            };
            shapes.insert(id, h);
            order.push(id);
            continue;
        }
        if shapes.contains_key(&id) {
            continue;
        }
        stack.push((id, true));
        if arena.op(id) == Op::Sym {
            continue;
        }
        for &c in arena.children_of(id).iter().rev() {
            if !shapes.contains_key(&c) {
                stack.push((c, false));
            }
        }
    }
    (order, shapes)
}

/// Alpha canonicalization only needs the post-order; the shape map is kept by
/// [`shape_hashes`] for callers that want structural ordering diagnostics.

fn copy_view(arena: &Arena, expr: ExprId, mode: Mode) -> (ExprId, Vec<SymbolId>, Vec<f64>) {
    let (order, _shapes) = shape_hashes(arena, expr);
    let mut memo: HashMap<ExprId, ExprId> = HashMap::with_capacity(order.len());
    let mut var_map: HashMap<u32, u32> = HashMap::new();
    let mut vars: Vec<SymbolId> = Vec::new();
    let mut consts: Vec<f64> = Vec::new();
    let mut const_sym: Option<SymbolId> = None;

    for &id in &order {
        let op = arena.op(id);
        let mapped = match op {
            Op::Zero | Op::Int | Op::Rat => {
                let coeff = match arena.coeff_of(id) {
                    Some(c) => c,
                    None => {
                        memo.insert(id, id);
                        continue;
                    }
                };
                match mode {
                    Mode::Alpha => arena.intern_int(RegionKind::Base, coeff),
                    Mode::Skeleton => {
                        consts.push(zym_jit::coeff_to_f64(arena, coeff));
                        let sym =
                            *const_sym.get_or_insert_with(|| arena.symbol(SKELETON_CONST_SYMBOL));
                        arena.intern_sym(RegionKind::Base, sym)
                    }
                }
            }
            Op::Sym => {
                let sym = SymbolId(arena.node(id).payload);
                let slot = *var_map.entry(sym.0).or_insert_with(|| {
                    vars.push(sym);
                    (vars.len() - 1) as u32
                });
                let name = match mode {
                    Mode::Alpha => format!("x{slot}"),
                    Mode::Skeleton => format!("{SKELETON_VAR_SYMBOL}{slot}"),
                };
                let renamed = arena.symbol(&name);
                arena.intern_sym(RegionKind::Base, renamed)
            }
            Op::Add | Op::Mul | Op::Pow | Op::Fun => {
                let children = arena.children_of(id);
                let mut mapped_children: Vec<ExprId> = children
                    .iter()
                    .map(|&c| memo.get(&c).copied().unwrap_or(c))
                    .collect();
                if matches!(op, Op::Add | Op::Mul) {
                    // Sort the *mapped* children so alpha-renaming is
                    // independent of the original symbol hashes.
                    mapped_children.zym_stable_by(|&a, &b| arena.cmp_canonical(a, b));
                }
                let mut flags = arena.node(id).flags;
                if mode == Mode::Skeleton {
                    if flags & NodeFlags::HAS_COEFF != 0 {
                        // Masked coefficients are symbols, not numeric leaves.
                        let numeric_first = mapped_children
                            .first()
                            .and_then(|&c| arena.coeff_of(c))
                            .is_some();
                        if !numeric_first {
                            flags &= !NodeFlags::HAS_COEFF;
                        }
                    }
                    if op == Op::Pow {
                        // A skeleton exponent is always the `$sk_c` symbol, so
                        // the canonical constructor would not set
                        // SMALL_INT_EXP. Clear the copied bit or the skeleton
                        // hash differs from a structurally rebuilt node.
                        flags &= !NodeFlags::SMALL_INT_EXP;
                    }
                }
                if op == Op::Fun {
                    if let Some(func) = arena.fun_custom_symbol(id) {
                        // `mapped_children` is the logical `[args...]` view;
                        // `intern_custom_fun` re-adds the function symbol to
                        // the physical `[fun_sym_id, args...]` storage.
                        arena.intern_custom_fun(RegionKind::Base, func, &mapped_children)
                    } else {
                        arena.intern_node(RegionKind::Base, Op::Fun, flags, &mapped_children)
                    }
                } else {
                    arena.intern_node(RegionKind::Base, op, flags, &mapped_children)
                }
            }
            Op::Ext => {
                let ext = arena.ext_of(id).expect("extension record");
                // Skeleton mode masks every numeric literal. `Float` leaves
                // carry their bits in the extension record and numeric `Const`
                // leaves (`pi`, `e`, ...) carry a `ConstId`, so neither may
                // leak its value into the topology hash.
                let maskable = mode == Mode::Skeleton
                    && arena.children_of(id).is_empty()
                    && matches!(
                        ext.kind,
                        ExtKind::Float | ExtKind::BigFloat | ExtKind::Const
                    );
                if maskable {
                    let value = match ext.kind {
                        ExtKind::Float => f64::from_bits(ext.aux_u64()),
                        ExtKind::BigFloat => arena.float_value(id).unwrap_or(f64::NAN),
                        ExtKind::Const => ext.const_id().map(|c| c.to_f64()).unwrap_or(f64::NAN),
                        _ => unreachable!(),
                    };
                    consts.push(value);
                    let sym = *const_sym.get_or_insert_with(|| arena.symbol(SKELETON_CONST_SYMBOL));
                    arena.intern_sym(RegionKind::Base, sym)
                } else {
                    let children = arena.children_of(id);
                    let mapped_children: Vec<ExprId> = children
                        .iter()
                        .map(|&c| memo.get(&c).copied().unwrap_or(c))
                        .collect();
                    arena.intern_ext(RegionKind::Base, ext, &mapped_children)
                }
            }
        };
        memo.insert(id, mapped);
    }

    let out = memo.get(&expr).copied().unwrap_or(expr);
    (out, vars, consts)
}

/// Renames variables to `x0, x1, ...` in deterministic shape order while
/// preserving every exact numeric value.
///
/// Returns the rewritten base-region expression and the original symbol for
/// each renamed slot (`x{i}` corresponds to `vars[i]`).
pub fn alpha_canonicalize(arena: &Arena, expr: ExprId) -> (ExprId, Vec<SymbolId>) {
    let (out, vars, _) = copy_view(arena, expr, Mode::Alpha);
    (out, vars)
}

/// Separates DAG topology from numeric literals.
///
/// Every numeric leaf becomes the `$sk_c` placeholder; variables become
/// `$sk_v{i}`. The returned hash is the base-region content hash of the masked
/// expression, so expressions that differ only in coefficient values or
/// variable names share it.
pub fn extract_skeleton(arena: &Arena, expr: ExprId) -> ExpressionSkeleton {
    let (out, vars, consts) = copy_view(arena, expr, Mode::Skeleton);
    ExpressionSkeleton {
        skeleton_hash: arena.meta(out).hash64,
        skeleton_expr: out,
        consts,
        vars,
    }
}

use zym_core::sort::ZymSort;
#[cfg(test)]
mod tests {
    use super::*;
    use zym_core::FunKind;

    fn sym(arena: &Arena, name: &str) -> ExprId {
        arena.intern_sym(RegionKind::Base, arena.symbol(name))
    }

    #[test]
    fn alpha_renames_are_deterministic_across_names() {
        let arena = Arena::new(8);
        let x = sym(&arena, "x");
        let y = sym(&arena, "y");
        let a = sym(&arena, "a");
        let b = sym(&arena, "b");
        let e1 = arena.add(RegionKind::Base, &[x, y]);
        let e2 = arena.add(RegionKind::Base, &[b, a]);
        let (r1, v1) = alpha_canonicalize(&arena, e1);
        let (r2, v2) = alpha_canonicalize(&arena, e2);
        assert_eq!(r1, r2);
        assert_eq!(v1.len(), 2);
        assert_eq!(v2.len(), 2);
        assert_eq!(arena.meta(r1).hash64, arena.meta(r2).hash64);
    }

    #[test]
    fn skeleton_masks_constants_but_keeps_topology() {
        let arena = Arena::new(8);
        let x = sym(&arena, "x");
        let y = sym(&arena, "y");
        let two = arena.int(RegionKind::Base, 2);
        let three = arena.int(RegionKind::Base, 3);
        let e1 = arena.add(
            RegionKind::Base,
            &[
                arena.mul(
                    RegionKind::Base,
                    &[two, arena.fun(RegionKind::Base, FunKind::Sin, &[x])],
                ),
                arena.mul(RegionKind::Base, &[three, y]),
            ],
        );
        let e2 = arena.add(
            RegionKind::Base,
            &[
                arena.mul(
                    RegionKind::Base,
                    &[
                        arena.int(RegionKind::Base, 7),
                        arena.fun(RegionKind::Base, FunKind::Sin, &[sym(&arena, "u")]),
                    ],
                ),
                arena.mul(
                    RegionKind::Base,
                    &[arena.int(RegionKind::Base, 11), sym(&arena, "v")],
                ),
            ],
        );
        let s1 = extract_skeleton(&arena, e1);
        let s2 = extract_skeleton(&arena, e2);
        assert_eq!(s1.skeleton_hash, s2.skeleton_hash);
        assert_eq!(s1.skeleton_expr, s2.skeleton_expr);
        assert_eq!(s1.consts.len(), 2);
        assert_eq!(s2.consts.len(), 2);
        // Topology is preserved.
        assert_eq!(arena.op(s1.skeleton_expr), Op::Add);
    }

    #[test]
    fn skeleton_is_stable_under_commutative_renaming() {
        let arena = Arena::new(8);
        let x = sym(&arena, "x");
        let y = sym(&arena, "y");
        let f = |p: ExprId, q: ExprId| {
            arena.add(
                RegionKind::Base,
                &[
                    arena.fun(RegionKind::Base, FunKind::Sin, &[p]),
                    arena.mul(RegionKind::Base, &[arena.int(RegionKind::Base, 2), q]),
                ],
            )
        };
        let s1 = extract_skeleton(&arena, f(x, y));
        let s2 = extract_skeleton(&arena, f(y, x));
        assert_eq!(s1.skeleton_hash, s2.skeleton_hash);
    }
}
