//! Degenerate polynomial and NTT cases: zero/constant representations,
//! cancellation to the empty polynomial, DAG round-trips of 0/1, and
//! transform lengths that are empty, length one, or illegal.

use zym_core::{Arena, BigArena, Coeff8, ExprId, Nmod, RegionKind};
use zym_poly::fft::ntt30::{
    convolve_kronecker_nmod, convolve_univariate, ntt_forward, ntt_inverse,
};
use zym_poly::fft::primes::NttPrime30;
use zym_poly::mpoly::{MPoly, NmodMPoly, PolyError};
use zym_poly::mul::{mul, mul_nmod};
use zym_poly::{add_polys, MPolyCtx, Ordering};

fn poly_eq(a: &MPoly, b: &MPoly, big: &BigArena) -> bool {
    a.exps == b.exps
        && a.coeffs.len() == b.coeffs.len()
        && a.coeffs
            .iter()
            .zip(b.coeffs.iter())
            .all(|(&x, &y)| x.content_eq(y, big))
}

fn nmod_eq(a: &NmodMPoly, b: &NmodMPoly) -> bool {
    a.exps == b.exps && a.coeffs == b.coeffs
}

#[test]
fn zero_and_constant_representations_are_canonical() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    assert!(MPoly::zero(&ctx).is_empty());
    assert!(MPoly::constant(&ctx, Coeff8::ZERO).is_empty());
    let one = MPoly::constant(&ctx, Coeff8::ONE);
    assert_eq!(one.len(), 1);
    assert_eq!(one.exps_of(0), &ctx.pack(&[0, 0])[..]);
    assert!(one.coeff_of(0).content_eq(Coeff8::ONE, big));
    // A constant is exactly one term even when built through `normalize`.
    let mut p = MPoly::new(ctx.clone());
    p.push_term(&ctx.pack(&[0, 0]), Coeff8::from_small_int_const(-7));
    p.normalize(&arena);
    assert_eq!(p.len(), 1);
    assert!(p
        .coeff_of(0)
        .content_eq(Coeff8::from_small_int_const(-7), big));
}

#[test]
fn duplicate_terms_that_cancel_normalize_to_zero() {
    let arena = Arena::new(4);
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let exp = ctx.pack(&[1, 2]);
    let mut p = MPoly::new(ctx.clone());
    p.push_term(&exp, Coeff8::from_small_int_const(5));
    p.push_term(&exp, Coeff8::from_small_int_const(-5));
    assert_eq!(p.len(), 2);
    p.normalize(&arena);
    assert!(
        p.is_empty(),
        "cancelling terms must leave the canonical zero"
    );

    // Same result through the additive API.
    let mut a = MPoly::new(ctx.clone());
    a.push_term(&exp, Coeff8::from_small_int_const(3));
    let mut b = MPoly::new(ctx.clone());
    b.push_term(&exp, Coeff8::from_small_int_const(-3));
    let s = add_polys(&a, &b, &arena);
    assert!(s.is_empty());
}

#[test]
fn multiplication_by_zero_and_one_is_exact() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let mut a = MPoly::new(ctx.clone());
    a.push_term(&ctx.pack(&[2, 0]), Coeff8::from_small_int_const(3));
    a.push_term(&ctx.pack(&[0, 1]), Coeff8::from_small_int_const(-1));
    a.normalize(&arena);
    let zero = MPoly::zero(&ctx);
    let one = MPoly::constant(&ctx, Coeff8::ONE);
    assert!(mul(&a, &zero, &arena).is_empty());
    assert!(mul(&zero, &a, &arena).is_empty());
    assert!(poly_eq(&mul(&a, &one, &arena), &a, big));

    let m = Nmod::new(998_244_353);
    let mut na = NmodMPoly::new(ctx.clone(), m);
    na.push_term(&ctx.pack(&[2, 0]), 3);
    na.push_term(&ctx.pack(&[0, 1]), 1);
    na.normalize();
    let nzero = NmodMPoly::zero(&ctx, m);
    let none = {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        p.push_term(&ctx.pack(&[0, 0]), 1);
        p
    };
    assert!(mul_nmod(&na, &nzero).is_empty());
    assert!(nmod_eq(&mul_nmod(&na, &none), &na));
}

#[test]
fn dag_round_trip_for_zero_one_and_powers() {
    let arena = Arena::new(4);
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let x = arena.symbol("x");
    let y = arena.symbol("y");
    let gx = arena.intern_sym(RegionKind::Base, x);
    let gy = arena.intern_sym(RegionKind::Base, y);
    let gens = [gx, gy];
    let big = &arena.base_big;

    // Zero polynomial -> the canonical zero expression and back.
    let zero = MPoly::zero(&ctx);
    assert_eq!(zero.to_dag(&arena, RegionKind::Base, &gens), ExprId::ZERO);
    let from_zero = MPoly::from_dag(&arena, ExprId::ZERO, &gens, Ordering::DegRevLex)
        .expect("zero is a polynomial");
    assert!(from_zero.is_empty());

    // One polynomial -> constant one and back.
    let one = MPoly::constant(&ctx, Coeff8::ONE);
    let one_dag = one.to_dag(&arena, RegionKind::Base, &gens);
    assert_eq!(one_dag, arena.int(RegionKind::Base, 1));
    let from_one = MPoly::from_dag(&arena, one_dag, &gens, Ordering::DegRevLex).unwrap();
    assert!(poly_eq(&from_one, &one, big));

    // (x + 1)^3 = x^3 + 3x^2 + 3x + 1: powers with exponent 0/1 collapse.
    let xp1 = arena.add(RegionKind::Base, &[gx, arena.int(RegionKind::Base, 1)]);
    let cube = arena.pow(RegionKind::Base, xp1, arena.int(RegionKind::Base, 3));
    let cube_poly = MPoly::from_dag(&arena, cube, &gens, Ordering::DegRevLex).unwrap();
    assert_eq!(cube_poly.len(), 4);
    let coeffs: Vec<i64> = cube_poly
        .coeffs
        .iter()
        .map(|c| c.as_small_int().unwrap())
        .collect();
    assert_eq!(coeffs, vec![1, 3, 3, 1]);

    // Any^0 = 1 and 0^positive = 0 must survive the DAG import.
    let zero_exp = arena.pow(RegionKind::Base, xp1, arena.int(RegionKind::Base, 0));
    let z = MPoly::from_dag(&arena, zero_exp, &gens, Ordering::DegRevLex).unwrap();
    assert!(poly_eq(&z, &MPoly::constant(&ctx, Coeff8::ONE), big));
    let zero_pow = arena.pow(
        RegionKind::Base,
        ExprId::ZERO,
        arena.int(RegionKind::Base, 5),
    );
    let zp = MPoly::from_dag(&arena, zero_pow, &gens, Ordering::DegRevLex).unwrap();
    assert!(zp.is_empty());

    // Non-polynomial expressions still fail cleanly.
    let fun = arena.fun(RegionKind::Base, zym_core::FunKind::Sin, &[gx]);
    assert!(matches!(
        MPoly::from_dag(&arena, fun, &gens, Ordering::DegRevLex),
        Err(PolyError::NonPolynomial)
    ));
}

#[test]
fn ntt_degenerate_lengths_and_operands() {
    let prime = NttPrime30::by_p(998_244_353).unwrap();
    // A single-element transform is a no-op.
    let mut single = [7u32];
    ntt_forward(&mut single, prime);
    assert_eq!(single, [7]);
    ntt_inverse(&mut single, prime);
    assert_eq!(single, [7]);

    assert!(convolve_univariate(&[], &[1, 2], prime).is_empty());
    assert!(convolve_univariate(&[1, 2], &[], prime).is_empty());
    // One times any polynomial is the polynomial itself.
    let b = [3u32, 0, 7, 9];
    assert_eq!(convolve_univariate(&[1], &b, prime), b.to_vec());
    // The zero polynomial annihilates.
    let zeros = convolve_univariate(&[0, 0], &b, prime);
    assert!(zeros.iter().all(|&x| x == 0));

    // All-zero input transforms to all-zero and round-trips.
    let mut data = vec![0u32; 16];
    ntt_forward(&mut data, prime);
    assert!(data.iter().all(|&x| x == 0));
    ntt_inverse(&mut data, prime);
    assert!(data.iter().all(|&x| x == 0));
}

#[test]
#[should_panic(expected = "power of two")]
fn ntt_non_power_of_two_length_panics() {
    let prime = NttPrime30::by_p(998_244_353).unwrap();
    let mut data = [1u32, 2, 3];
    ntt_forward(&mut data, prime);
}

#[test]
#[should_panic(expected = "power of two")]
fn ntt_empty_length_is_rejected() {
    // Zero is not a power of two; the public transform entry points require
    // at least one element. `convolve_univariate` handles empty operands
    // before reaching this check.
    let prime = NttPrime30::by_p(998_244_353).unwrap();
    ntt_forward(&mut [], prime);
}

#[test]
fn kronecker_convolution_handles_empty_operands() {
    let prime = NttPrime30::by_p(998_244_353).unwrap();
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let m = Nmod::new(998_244_353);
    let zero = NmodMPoly::zero(&ctx, m);
    let mut b = NmodMPoly::new(ctx.clone(), m);
    b.push_term(&ctx.pack(&[1, 0]), 5);
    let out = convolve_kronecker_nmod(&zero, &b, prime).expect("empty product is zero");
    assert!(out.is_empty());
    let out = convolve_kronecker_nmod(&b, &zero, prime).expect("empty product is zero");
    assert!(out.is_empty());
}
