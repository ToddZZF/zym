//! Regression: `MPoly` must read/write coefficients in the `BigArena`
//! owned by its `MPolyCtx`, never a hard-coded `base_big`.
//!
//! The audit reproducer populated `base_big` with decoys, built a Scratch
//! polynomial whose big coefficients live in `scratch_big`, and observed
//! `from_dag -> to_dag` returning a decoy base value. With an empty
//! `base_big` the same path panicked with an out-of-bounds arena index.

use zym_core::{Arena, Coeff8, ExprId, RegionKind};
use zym_poly::{MPoly, Ordering};

const B: RegionKind = RegionKind::Base;
const S: RegionKind = RegionKind::Scratch;

#[test]
fn scratch_polynomial_does_not_read_base_big_decoys() {
    let arena = Arena::new(4);
    // Decoy base values: before the fix one of these was returned instead of
    // the real Scratch coefficient.
    for k in 0..12i128 {
        arena.intern_int(B, Coeff8::from_i128((1i128 << 70) + k, &arena.base_big));
    }

    let x = arena.intern_sym(S, arena.symbol("x"));
    let c1 = arena.intern_int(S, Coeff8::from_i128(1i128 << 62, &arena.scratch_big));
    let c2 = arena.intern_int(
        S,
        Coeff8::from_i128((1i128 << 62) + 12345, &arena.scratch_big),
    );
    let cc = arena.mul(S, &[c1, c2]);
    let expr = arena.mul(S, &[cc, x]);

    let p = MPoly::from_dag_in_region(&arena, S, expr, &[x], Ordering::Lex).expect("polynomial");
    assert_eq!(p.ctx.region, S, "conversion must keep the Scratch owner");
    assert_eq!(p.len(), 1);
    assert!(p.coeffs[0].is_big() && p.coeffs[0].is_scratch_big());

    let out = p.to_dag(&arena, S, &[x]);
    let back = MPoly::from_dag_in_region(&arena, S, out, &[x], Ordering::Lex).expect("round trip");
    let expected = Coeff8::from_i128((1i128 << 62) * ((1i128 << 62) + 12345), &arena.scratch_big);
    assert!(
        back.coeffs[0].content_eq(expected, &arena.scratch_big),
        "to_dag must reproduce the exact Scratch product, got {:?}",
        back.coeffs[0]
    );
    assert!(
        !back.coeffs[0].content_eq(expected, &arena.base_big),
        "the coefficient must not be interpreted through base_big"
    );
}

/// With an empty `base_big`, a Scratch polynomial with big coefficients used
/// to panic with an out-of-bounds `base_big` index. The Scratch path must not
/// touch `base_big` at all.
#[test]
fn scratch_polynomial_with_empty_base_big() {
    let arena = Arena::new(4);
    assert_eq!(arena.base_big.len(), 0);

    let x = arena.intern_sym(S, arena.symbol("x"));
    let c1 = arena.intern_int(S, Coeff8::from_i128(1i128 << 62, &arena.scratch_big));
    let c2 = arena.intern_int(
        S,
        Coeff8::from_i128((1i128 << 62) + 12345, &arena.scratch_big),
    );
    let expr = arena.mul(S, &[arena.mul(S, &[c1, c2]), x]);

    let p = MPoly::from_dag_in_region(&arena, S, expr, &[x], Ordering::Lex).expect("polynomial");
    let out = p.to_dag(&arena, S, &[x]);
    let back = MPoly::from_dag_in_region(&arena, S, out, &[x], Ordering::Lex).expect("round trip");

    let expected = Coeff8::from_i128((1i128 << 62) * ((1i128 << 62) + 12345), &arena.scratch_big);
    assert!(back.coeffs[0].content_eq(expected, &arena.scratch_big));
    assert_eq!(arena.base_big.len(), 0, "Scratch work leaked into base_big");
    assert!(arena.scratch_big.len() > 0);
}

/// Mixed-region symbol leaves are matched by symbol identity, so generators
/// created in Base still convert a Scratch tree (and vice versa).
#[test]
fn generator_region_does_not_change_conversion() {
    let arena = Arena::new(4);
    let sym = arena.symbol("x");
    let xb = arena.intern_sym(B, sym);
    let xs = arena.intern_sym(S, sym);
    let expr = arena.add(S, &[arena.mul(S, &[arena.int(S, 2), xs]), arena.int(S, 7)]);
    let p = MPoly::from_dag_in_region(&arena, S, expr, &[xb], Ordering::Lex).expect("polynomial");
    let out = p.to_dag(&arena, S, &[xs]);
    assert_ne!(out, ExprId::ZERO);
}
