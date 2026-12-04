//! first-class `ExtKind::Parallel` canonical constructor.

use zym_core::{Arena, Coeff8, ConstId, ExprId, ExtKind, ExtNode, FeatFlags, RegionKind};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn ext_kind(arena: &Arena, id: ExprId) -> Option<ExtKind> {
    arena.ext_of(id).map(|e| e.kind)
}

#[test]
fn layout_red_lines_hold() {
    assert_eq!(std::mem::size_of::<zym_core::Node8>(), 8);
    assert_eq!(std::mem::size_of::<ExprId>(), 4);
    assert_eq!(std::mem::size_of::<Coeff8>(), 8);
    assert_eq!(std::mem::size_of::<zym_core::NodeMeta>(), 16);
    assert_eq!(std::mem::size_of::<zym_core::Slot8>(), 8);
    assert_eq!(std::mem::align_of::<zym_core::Shard>(), 128);
}

#[test]
fn parallel_is_canonical_and_commutative() {
    let arena = Arena::new(1);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");

    let p12 = arena.parallel(B, &[r1, r2]);
    let p21 = arena.parallel(B, &[r2, r1]);
    assert_eq!(p12, p21);
    assert_eq!(ext_kind(&arena, p12), Some(ExtKind::Parallel));
    let mut expected = [r1, r2];
    expected.sort_unstable_by(|&a, &b| arena.cmp_canonical(a, b));
    assert_eq!(arena.children_of(p12), &expected);
    assert_eq!(
        arena.meta(p12).feat_mask & FeatFlags::HAS_PARALLEL,
        FeatFlags::HAS_PARALLEL
    );
}

#[test]
fn parallel_interning_order_does_not_matter() {
    let a = Arena::new(1);
    let b = Arena::new(1);
    // Deliberately intern the symbols in opposite orders.
    let ar1 = sym(&a, "R1");
    let ar2 = sym(&a, "R2");
    let br2 = sym(&b, "R2");
    let br1 = sym(&b, "R1");
    let pa = a.parallel(B, &[ar1, ar2]);
    let pb = b.parallel(B, &[br1, br2]);
    assert_eq!(a.meta(pa).hash64, b.meta(pb).hash64);
}

#[test]
fn parallel_flattens_nested_nodes() {
    let arena = Arena::new(1);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let c = sym(&arena, "c");
    let inner = arena.intern_ext(B, ExtNode::new(ExtKind::Parallel, 0, 0, 0), &[a, b]);
    let outer = arena.intern_ext(B, ExtNode::new(ExtKind::Parallel, 0, 0, 0), &[inner, c]);
    let flat = arena.parallel(B, &[outer]);
    assert_eq!(ext_kind(&arena, flat), Some(ExtKind::Parallel));
    assert_eq!(arena.children_of(flat).len(), 3);
    assert!(arena
        .children_of(flat)
        .iter()
        .all(|&id| ext_kind(&arena, id) != Some(ExtKind::Parallel)));
    // The flattened node is the same as a direct 3-branch construction.
    assert_eq!(flat, arena.parallel(B, &[a, b, c]));
    // Associativity: (a || b) || c == a || (b || c).
    let left = arena.parallel(B, &[arena.parallel(B, &[a, b]), c]);
    let right = arena.parallel(B, &[a, arena.parallel(B, &[b, c])]);
    assert_eq!(left, right);
    assert_eq!(left, arena.parallel(B, &[a, b, c]));
}

#[test]
fn parallel_identities_and_absorbers() {
    let arena = Arena::new(1);
    let a = sym(&arena, "a");
    let oo = arena.const_in_region(B, ConstId::Infinity);
    let neg_oo = arena.const_in_region(B, ConstId::NegInfinity);
    let nan = arena.const_in_region(B, ConstId::NaN);

    assert_eq!(arena.parallel(B, &[a, oo]), a);
    assert_eq!(arena.parallel(B, &[neg_oo, a]), a);
    assert_eq!(arena.parallel(B, &[a, ExprId::ZERO]), ExprId::ZERO);
    assert_eq!(
        arena.parallel(B, &[a, nan]),
        arena.const_in_region(B, ConstId::NaN)
    );
    // Only open circuits: the parallel identity.
    assert_eq!(
        arena.parallel(B, &[oo, neg_oo]),
        arena.const_in_region(B, ConstId::Infinity)
    );
    // Short circuit wins over the open circuit.
    assert_eq!(arena.parallel(B, &[ExprId::ZERO, oo]), ExprId::ZERO);
    // Single branch is the branch itself.
    assert_eq!(arena.parallel(B, &[a]), a);
}

#[test]
fn parallel_merges_equal_and_scaled_branches() {
    let arena = Arena::new(1);
    let r = sym(&arena, "R");
    let half = arena.rat(B, 1, 2);
    let two_thirds = arena.rat(B, 2, 3);

    // R || R -> R/2
    assert_eq!(arena.parallel(B, &[r, r]), arena.mul(B, &[half, r]));
    // R || 2R -> (2/3) R
    let two = arena.int(B, 2);
    let two_r = arena.mul(B, &[two, r]);
    assert_eq!(
        arena.parallel(B, &[r, two_r]),
        arena.mul(B, &[two_thirds, r])
    );
    // 6 || 3 -> 2
    let six = arena.int(B, 6);
    let three = arena.int(B, 3);
    assert_eq!(arena.parallel(B, &[six, three]), arena.int(B, 2));
    // 10 || 10 -> 5
    let ten = arena.int(B, 10);
    assert_eq!(arena.parallel(B, &[ten, ten]), arena.int(B, 5));
}

#[test]
fn parallel_zero_reciprocal_sum_stays_unmerged() {
    let arena = Arena::new(1);
    let r = sym(&arena, "R");
    let neg_r = arena.neg(B, r);
    let p = arena.parallel(B, &[r, neg_r]);
    assert_eq!(ext_kind(&arena, p), Some(ExtKind::Parallel));
    assert_eq!(arena.children_of(p).len(), 2);
    let mut expected = [r, neg_r];
    expected.sort_unstable_by(|&a, &b| arena.cmp_canonical(a, b));
    assert_eq!(arena.children_of(p), &expected);
}

#[test]
fn parallel_numeric_and_symbolic_branches_sort_deterministically() {
    let arena = Arena::new(1);
    let a = sym(&arena, "a");
    let two = arena.int(B, 2);
    let p = arena.parallel(B, &[two, a, arena.int(B, 3)]);
    assert_eq!(ext_kind(&arena, p), Some(ExtKind::Parallel));
    // 2 || 3 -> 6/5 and a stays as a branch.
    let six_fifths = arena.rat(B, 6, 5);
    assert_eq!(arena.children_of(p), &[six_fifths, a]);
}

#[test]
fn has_parallel_propagates_bottom_up() {
    let arena = Arena::new(1);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let p = arena.parallel(B, &[a, b]);
    let sum = arena.add(B, &[arena.int(B, 1), p]);
    assert_ne!(arena.meta(sum).feat_mask & FeatFlags::HAS_PARALLEL, 0);
    let plain = arena.add(B, &[a, b]);
    assert_eq!(arena.meta(plain).feat_mask & FeatFlags::HAS_PARALLEL, 0);
}

#[test]
fn parallel_scratch_round_trip_promotes_to_equal_base_node() {
    let arena = Arena::new(1);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let scratch = arena.parallel(RegionKind::Scratch, &[a, b]);
    assert!(scratch.is_scratch());
    let base = arena.promote_to_base(scratch);
    assert_eq!(base, arena.parallel(B, &[a, b]));
    assert_eq!(
        arena.meta(base).feat_mask & FeatFlags::HAS_PARALLEL,
        FeatFlags::HAS_PARALLEL
    );
}
