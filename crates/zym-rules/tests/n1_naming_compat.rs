//! N1 compatibility: the historical shared-arena `_ref` helpers forward to the
//! canonical `fold_parallel` / `expand_parallel` entry points.

#![allow(deprecated)]

use zym_core::{Arena, ExprId, RegionKind};
use zym_rules::{
    expand_parallel, expand_parallel_ref, fold_parallel, fold_parallel_ref, ParallelConfig,
};

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(RegionKind::Base, arena.symbol(name))
}

#[test]
fn deprecated_ref_helpers_match_canonical_shared_arena_calls() {
    let arena = Arena::new(1);
    let r1 = sym(&arena, "r1");
    let r2 = sym(&arena, "r2");
    let sum = arena.add(RegionKind::Base, &[r1, r2]);
    let product = arena.mul(RegionKind::Base, &[r1, r2]);
    let minus_one = arena.int(RegionKind::Base, -1);
    let inv_sum = arena.pow(RegionKind::Base, sum, minus_one);
    let divider = arena.mul(RegionKind::Base, &[product, inv_sum]);

    let canonical_fold = fold_parallel(&arena, divider);
    let legacy_fold = fold_parallel_ref(&arena, divider);
    assert_eq!(canonical_fold, legacy_fold);

    let canonical_expand = expand_parallel(&arena, canonical_fold);
    let legacy_expand = expand_parallel_ref(&arena, canonical_fold);
    assert_eq!(canonical_expand, legacy_expand);

    // `fold_parallel_with_config` keeps its historical `&mut Arena` signature;
    // a mutable borrow still coerces to the shared one.
    let mut arena = arena;
    let configured =
        zym_rules::fold_parallel_with_config(&mut arena, divider, &ParallelConfig::default());
    assert_eq!(configured, canonical_fold);
}
