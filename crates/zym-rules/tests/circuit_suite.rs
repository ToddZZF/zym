//! Phase 6A.1: circuit parallel folding (`fold_parallel` / `expand_parallel`).

use zym_core::{Arena, ExprId, ExtKind, Op, RegionKind};
use zym_rules::{
    cancel, diff, expand_parallel, expand_parallel_cancel, fold_parallel,
    fold_parallel_with_config, parallel_equivalent, ParallelConfig,
};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(B, args)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(B, args)
}

fn frac(arena: &Arena, num: ExprId, den: ExprId) -> ExprId {
    let inv = arena.pow(B, den, int(arena, -1));
    arena.mul(B, &[num, inv])
}

fn verify_config() -> ParallelConfig {
    ParallelConfig {
        verify: true,
        ..ParallelConfig::default()
    }
}

fn algebraically_equal(arena: &mut Arena, folded: ExprId, original: ExprId) -> bool {
    parallel_equivalent(arena, folded, original)
}

#[test]
fn two_resistor_parallel_folds() {
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let expr = frac(&arena, mul(&arena, &[r1, r2]), add(&arena, &[r1, r2]));
    let folded = fold_parallel_with_config(&mut arena, expr, &verify_config());
    assert_eq!(folded, arena.parallel(B, &[r1, r2]));
    assert!(algebraically_equal(&mut arena, folded, expr));
    assert_eq!(arena.scratch_node_count(), 0);
}

#[test]
fn three_resistor_parallel_folds() {
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let r3 = sym(&arena, "R3");
    let num = mul(&arena, &[r1, r2, r3]);
    let den = add(
        &arena,
        &[
            mul(&arena, &[r1, r2]),
            mul(&arena, &[r2, r3]),
            mul(&arena, &[r3, r1]),
        ],
    );
    let expr = frac(&arena, num, den);
    let folded = fold_parallel_with_config(&mut arena, expr, &verify_config());
    assert_eq!(folded, arena.parallel(B, &[r1, r2, r3]));
    assert!(algebraically_equal(&mut arena, folded, expr));
}

#[test]
fn rc_parallel_folds() {
    let mut arena = Arena::new(4);
    let r = sym(&arena, "R");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let src = mul(&arena, &[s, r, c]);
    let den = add(&arena, &[int(&arena, 1), src]);
    let expr = frac(&arena, r, den);
    let folded = fold_parallel_with_config(&mut arena, expr, &verify_config());
    let sc = mul(&arena, &[s, c]);
    let one_over_sc = frac(&arena, int(&arena, 1), sc);
    assert_eq!(folded, arena.parallel(B, &[r, one_over_sc]));
    assert!(algebraically_equal(&mut arena, folded, expr));
}

#[test]
fn rc_with_series_resistors_and_capacitor_folds() {
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let src = mul(&arena, &[s, c, r1, r2]);
    let den = add(&arena, &[r1, r2, src]);
    let expr = frac(&arena, mul(&arena, &[r1, r2]), den);
    let folded = fold_parallel_with_config(&mut arena, expr, &verify_config());
    let sc = mul(&arena, &[s, c]);
    let one_over_sc = frac(&arena, int(&arena, 1), sc);
    assert_eq!(
        folded,
        arena.parallel(B, &[r1, r2, one_over_sc]),
        "R1 || R2 || (1/(s*C))"
    );
    assert!(algebraically_equal(&mut arena, folded, expr));
}

#[test]
fn factored_numerator_group_folds_the_series_branch() {
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let s = sym(&arena, "s");
    let l = sym(&arena, "L");
    let sl = mul(&arena, &[s, l]);
    let series = add(&arena, &[r2, sl]);
    let den = add(&arena, &[r1, r2, sl]);
    let expr = frac(&arena, mul(&arena, &[r1, series]), den);
    let folded = fold_parallel_with_config(&mut arena, expr, &verify_config());
    assert_eq!(folded, arena.parallel(B, &[r1, series]));
    assert!(algebraically_equal(&mut arena, folded, expr));
}

#[test]
fn gain_prefactor_stays_outside() {
    let mut arena = Arena::new(4);
    let gm = sym(&arena, "gm");
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let expr = frac(&arena, mul(&arena, &[gm, r1, r2]), add(&arena, &[r1, r2]));
    let folded = fold_parallel_with_config(&mut arena, expr, &verify_config());
    assert_eq!(
        folded,
        mul(&arena, &[gm, arena.parallel(B, &[r1, r2])]),
        "gm * (R1 || R2)"
    );
    assert!(algebraically_equal(&mut arena, folded, expr));
}

#[test]
fn explicit_reciprocal_sum_folds() {
    let mut arena = Arena::new(4);
    let r = sym(&arena, "R");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let one_over_r = frac(&arena, int(&arena, 1), r);
    let sc = mul(&arena, &[s, c]);
    let sum = add(&arena, &[one_over_r, sc]);
    let expr = frac(&arena, int(&arena, 1), sum);
    let folded = fold_parallel_with_config(&mut arena, expr, &verify_config());
    let one_over_sc = frac(&arena, int(&arena, 1), sc);
    assert_eq!(folded, arena.parallel(B, &[r, one_over_sc]));
    assert!(algebraically_equal(&mut arena, folded, expr));
}

#[test]
fn negative_guard_leaves_non_impedance_fractions_alone() {
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let x = sym(&arena, "x");

    // 1/(R1 + R2): parallelizing would create 1/R1 || 1/R2, which does not
    // eliminate any symbol, so it must stay put.
    let recip_sum = frac(&arena, int(&arena, 1), add(&arena, &[r1, r2]));
    assert_eq!(fold_parallel(&mut arena, recip_sum), recip_sum);

    // Voltage divider: Y = 1 + R1/R2 has a bare numeric branch.
    let divider = frac(&arena, r2, add(&arena, &[r1, r2]));
    assert_eq!(fold_parallel(&mut arena, divider), divider);

    // Generic rational function is untouched.
    let generic = frac(
        &arena,
        add(&arena, &[x, int(&arena, 1)]),
        add(&arena, &[x, int(&arena, 2)]),
    );
    assert_eq!(fold_parallel(&mut arena, generic), generic);
}

#[test]
fn folded_parallel_diff_matches_expanded_diff() {
    let arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let s = sym(&arena, "s");
    let l = sym(&arena, "L");
    let sl = mul(&arena, &[s, l]);
    let p = arena.parallel(B, &[r1, r2, sl]);
    assert_eq!(arena.op(p), Op::Ext);
    assert_eq!(arena.ext_of(p).map(|e| e.kind), Some(ExtKind::Parallel));

    let dp = diff(&arena, p, arena.symbol("R1"));
    let mut arena = arena;
    let lhs = expand_parallel_cancel(&mut arena, dp);
    let expanded = expand_parallel(&mut arena, p);
    let rhs = cancel(&arena, diff(&arena, expanded, arena.symbol("R1")));
    assert_eq!(lhs, rhs, "expand(diff(P)) == diff(expand(P))");
}

#[test]
fn expand_parallel_round_trips_through_fold() {
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let r3 = sym(&arena, "R3");
    let p = arena.parallel(B, &[r1, r2, r3]);
    let expanded = expand_parallel(&mut arena, p);
    assert_eq!(
        arena.meta(expanded).feat_mask & zym_core::FeatFlags::HAS_PARALLEL,
        0
    );
    let folded = fold_parallel(&mut arena, expanded);
    assert_eq!(folded, p);
}

#[test]
fn circuit_simplifiers_do_not_leak_scratch_or_big_values() {
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let src = mul(&arena, &[s, r1, c]);
    let expr = frac(&arena, r1, add(&arena, &[int(&arena, 1), src]));
    let p = arena.parallel(B, &[r1, r2]);
    let big_baseline = arena.base_big.len();
    assert_eq!(arena.scratch_node_count(), 0);
    for k in 0..500 {
        let _ = fold_parallel(&mut arena, expr);
        let _ = expand_parallel(&mut arena, p);
        assert_eq!(
            arena.scratch_node_count(),
            0,
            "scratch leaked at iteration {k}"
        );
        assert_eq!(arena.base_big.len(), big_baseline, "base big leaked at {k}");
    }
}

#[test]
fn nested_series_parallel_is_folded_bottom_up() {
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let r3 = sym(&arena, "R3");
    let r4 = sym(&arena, "R4");
    let inner = frac(&arena, mul(&arena, &[r3, r4]), add(&arena, &[r3, r4]));
    let series = add(&arena, &[r2, inner]);
    let expr = frac(
        &arena,
        mul(&arena, &[r1, series]),
        add(&arena, &[r1, series]),
    );
    let folded = fold_parallel_with_config(&mut arena, expr, &verify_config());
    let inner_p = arena.parallel(B, &[r3, r4]);
    let series_branch = add(&arena, &[r2, inner_p]);
    assert_eq!(folded, arena.parallel(B, &[r1, series_branch]));
    assert!(algebraically_equal(&mut arena, folded, expr));
}
