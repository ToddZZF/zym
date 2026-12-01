//! The sample-point coprime screen must never reject a genuine unit GCD of
//! integer-primitive polynomials, and must detect a shared non-constant
//! factor (so the exact GCD still runs and cancels it).

use zym_core::{Arena, Coeff8, RegionKind};
use zym_factor::zpoly::coprime_at_sample_points;
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::MPoly;
use zym_poly::{add_polys, mul_johnson, Ordering};

const B: RegionKind = RegionKind::Base;

fn ctx(n: usize) -> MPolyCtx {
    MPolyCtx::new(n, Ordering::Lex)
}

fn one() -> MPoly {
    MPoly::one(&ctx(5))
}

fn var(arena: &Arena, index: usize) -> MPoly {
    let ctx = ctx(5);
    let mut exps = vec![0u64; 5];
    exps[index] = 1;
    let mut p = MPoly::new(ctx.clone());
    p.push_term(&ctx.pack(&exps), Coeff8::from_i128(1, &arena.big_for(B)));
    p.normalize(arena);
    p
}

fn add(arena: &Arena, a: &MPoly, b: &MPoly) -> MPoly {
    add_polys(a, b, arena)
}

fn mul(arena: &Arena, a: &MPoly, b: &MPoly) -> MPoly {
    mul_johnson(a, b, arena)
}

#[test]
fn coprime_units_and_disjoint_factors_are_detected() {
    let arena = Arena::new(4);
    let x = var(&arena, 0);
    let y = var(&arena, 1);
    let z = var(&arena, 2);
    let x_plus_y = add(&arena, &x, &y);
    assert!(coprime_at_sample_points(&one(), &x_plus_y, &arena));
    assert!(coprime_at_sample_points(&x_plus_y, &z, &arena));
    // (x+1) and (y+1) share no factor.
    let x_plus_1 = add(&arena, &x, &one());
    let y_plus_1 = add(&arena, &y, &one());
    assert!(coprime_at_sample_points(&x_plus_1, &y_plus_1, &arena));
}

#[test]
fn shared_factors_are_not_declared_coprime() {
    let arena = Arena::new(4);
    let x = var(&arena, 0);
    let y = var(&arena, 1);
    let z = var(&arena, 2);
    let x_plus_1 = add(&arena, &x, &one());
    let left = mul(&arena, &x_plus_1, &add(&arena, &y, &one()));
    let right = mul(&arena, &x_plus_1, &add(&arena, &z, &one()));
    assert!(!coprime_at_sample_points(&left, &right, &arena));
    assert!(!coprime_at_sample_points(&x_plus_1, &x_plus_1, &arena));
}
