//! Edge-case, property-style and fuzz-style tests for exact division.
//!
//! These cover the failure modes that ordinary round-trip tests miss:
//! non-divisible pairs, zero coefficients, composite moduli with zero
//! divisors, guard-bit overflow at high degree, all three monomial orderings,
//! and coefficient sums that overflow the i128 fast path in multiplication.

use std::collections::HashSet;

use zym_core::{Arena, BigArena, Coeff8, Nmod};
use zym_poly::ctx::{MPolyCtx, Ordering};
use zym_poly::mpoly::{add_polys, MPoly, NmodMPoly};
use zym_poly::mul::{mul_johnson, mul_johnson_nmod};
use zym_poly::univariate_divrem;

/// Small deterministic LCG so the property tests are reproducible.
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 33) % n
    }
}

fn random_mpoly(ctx: &MPolyCtx, arena: &Arena, terms: usize, max_exp: u64, seed: u64) -> MPoly {
    let mut rng = Lcg::new(seed);
    let mut seen: HashSet<Vec<u64>> = HashSet::new();
    let mut p = MPoly::new(ctx.clone());
    while p.len() < terms {
        let vars: Vec<u64> = (0..ctx.nvars).map(|_| rng.below(max_exp + 1)).collect();
        if !seen.insert(vars.clone()) {
            continue;
        }
        // Mix inline integers, an inline rational and a big integer so all
        // coefficient paths are exercised.
        let c = match rng.below(10) {
            0 => Coeff8::from_rat_i128(3, 7, &arena.base_big).unwrap(),
            1 => Coeff8::from_i128(1i128 << 70, &arena.base_big),
            _ => {
                let v = rng.below(2001) as i128 - 1000;
                Coeff8::from_i128(if v == 0 { 1 } else { v }, &arena.base_big)
            }
        };
        p.push_term(&ctx.pack(&vars), c);
    }
    p.normalize(arena);
    p
}

fn content_eq_poly(a: &MPoly, b: &MPoly, big: &BigArena) -> bool {
    a.exps == b.exps
        && a.coeffs.len() == b.coeffs.len()
        && a.coeffs
            .iter()
            .zip(b.coeffs.iter())
            .all(|(&x, &y)| x.content_eq(y, big))
}

/// For every ordering: `(a * b) / a == b` and `(a * b) / b == a`, and adding a
/// constant to the product destroys divisibility for non-constant divisors.
#[test]
fn divides_is_exact_across_orderings() {
    let arena = Arena::new(16);
    let big = &arena.base_big;
    for ord in [Ordering::Lex, Ordering::DegLex, Ordering::DegRevLex] {
        for nvars in [1usize, 2, 3] {
            let ctx = MPolyCtx::new(nvars, ord);
            for seed in 0..12u64 {
                let a = random_mpoly(&ctx, &arena, 1 + (seed as usize % 5), 6, seed * 31 + 1);
                let b = random_mpoly(
                    &ctx,
                    &arena,
                    1 + ((seed as usize + 2) % 5),
                    6,
                    seed * 31 + 7,
                );
                let prod = mul_johnson(&a, &b, &arena);
                let qa = prod.divides(&a, big).unwrap_or_else(|| {
                    panic!("{ord:?} nvars={nvars} seed={seed}: a does not divide a*b")
                });
                let qa = qa
                    .repack_to_fit(&b.ctx)
                    .expect("quotient fits the cofactor's packing");
                assert!(
                    content_eq_poly(&qa, &b, big),
                    "{ord:?} nvars={nvars} seed={seed}: quotient != b"
                );
                let qb = prod.divides(&b, big).unwrap_or_else(|| {
                    panic!("{ord:?} nvars={nvars} seed={seed}: b does not divide a*b")
                });
                let qb = qb.repack_to_fit(&a.ctx).expect("quotient fits packing");
                assert!(content_eq_poly(&qb, &a, big));

                // (a*b + 1) / a is not a polynomial for non-constant a.
                if !(a.len() == 1 && a.exps.iter().all(|&e| e == 0)) {
                    let one = MPoly::constant(&prod.ctx, Coeff8::ONE);
                    let perturbed = add_polys(&prod, &one, &arena);
                    assert!(
                        perturbed.divides(&a, big).is_none(),
                        "{ord:?} nvars={nvars} seed={seed}: a divided a*b + 1"
                    );
                }
            }
        }
    }
}

#[test]
fn divides_rejects_lower_degree_and_missing_factors() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let mk = |e: &[u64], c: i64| {
        let mut p = MPoly::new(ctx.clone());
        p.push_term(&ctx.pack(e), Coeff8::from_small_int_const(c));
        p
    };
    // x^2 does not divide x.
    assert!(mk(&[1, 0], 1).divides(&mk(&[2, 0], 1), big).is_none());
    // (x + y) does not divide (x + 2y).
    let mut x2y = MPoly::new(ctx.clone());
    x2y.push_term(&ctx.pack(&[1, 0]), Coeff8::from_small_int_const(1));
    x2y.push_term(&ctx.pack(&[0, 1]), Coeff8::from_small_int_const(2));
    x2y.normalize(&arena);
    let mut xy = MPoly::new(ctx.clone());
    xy.push_term(&ctx.pack(&[1, 0]), Coeff8::from_small_int_const(1));
    xy.push_term(&ctx.pack(&[0, 1]), Coeff8::from_small_int_const(1));
    xy.normalize(&arena);
    assert!(x2y.divides(&xy, big).is_none());
    // Zero dividend is divisible and yields the zero quotient.
    let zero = MPoly::zero(&ctx);
    assert!(zero.divides(&xy, big).unwrap().is_empty());
}

#[test]
#[should_panic(expected = "cannot divide by the zero polynomial")]
fn divides_by_zero_panics() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let mut p = MPoly::new(ctx.clone());
    p.push_term(&ctx.pack(&[3]), Coeff8::ONE);
    let zero = MPoly::zero(&ctx);
    let _ = p.divides(&zero, big);
}

/// High-degree exponents force multiplication to repack from one word at
/// 8 bits to one word at 16 bits; exact division must survive the repack.
#[test]
fn divides_survives_guard_bit_repacking() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let mut a = MPoly::new(ctx.clone());
    a.push_term(&ctx.pack(&[120]), Coeff8::from_small_int_const(2));
    a.push_term(&ctx.pack(&[1]), Coeff8::from_small_int_const(1));
    a.push_term(&ctx.pack(&[0]), Coeff8::from_small_int_const(5));
    a.normalize(&arena);
    let mut b = MPoly::new(ctx.clone());
    b.push_term(&ctx.pack(&[10]), Coeff8::from_small_int_const(3));
    b.push_term(&ctx.pack(&[0]), Coeff8::from_small_int_const(-1));
    b.normalize(&arena);
    let prod = mul_johnson(&a, &b, &arena);
    assert_eq!(prod.bits, 16, "the product must widen the exponent packing");
    let q = prod.divides(&a, big).expect("exact high-degree division");
    let q = q.repack_to_fit(&b.ctx).expect("quotient fits packing");
    assert!(content_eq_poly(&q, &b, big));
    // A degree-127 monomial cannot divide the full product (only its top
    // term is a multiple of x^127).
    let mut m = MPoly::new(prod.ctx.clone());
    m.push_term(&prod.ctx.pack(&[127]), Coeff8::ONE);
    assert!(prod.divides(&m, big).is_none());
}

/// `pack` must reject exponents that would touch a guard bit instead of
/// silently corrupting the monomial ordering.
#[test]
#[should_panic(expected = "does not fit")]
fn pack_panics_on_guard_bit_overflow() {
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let _ = ctx.pack(&[200]);
}

#[test]
fn total_degree_field_overflow_panics() {
    let ctx = MPolyCtx::new(2, Ordering::DegLex);
    // Each exponent fits an 8-bit field but their sum does not.
    let result = std::panic::catch_unwind(|| ctx.pack(&[70, 70]));
    assert!(
        result.is_err(),
        "total degree 140 must not fit an 8-bit field"
    );
}

/// Composite moduli have zero divisors: division must refuse to invert a
/// non-invertible leading coefficient instead of returning a bogus quotient.
#[test]
fn nmod_divides_refuses_non_invertible_lead() {
    let m = Nmod::new(15);
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let mk = |terms: &[(u64, u64)]| {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        for &(e, c) in terms {
            p.push_term(&ctx.pack(&[e]), c);
        }
        p
    };
    // Divisor 3x + 1: lead 3 is not invertible mod 15.
    let divisor = mk(&[(1, 3), (0, 1)]);
    let dividend = mul_johnson_nmod(&divisor, &mk(&[(2, 1), (0, 2)]));
    assert!(dividend.divides(&divisor).is_none());
    // A unit leading coefficient still divides exactly.
    let unit = mk(&[(1, 1), (0, 2)]);
    let prod = mul_johnson_nmod(&unit, &mk(&[(3, 7), (0, 4)]));
    let q = prod.divides(&unit).expect("unit lead is invertible");
    assert_eq!(q.len(), 2);
}

/// Exact division at degree ~120 in the narrowest (8-bit) packing, where the
/// dense quotient/remainder conversions previously could overflow the degree
/// field. The operands stay below the guard bit, so no widening is needed.
#[test]
fn univariate_division_and_gcd_at_high_degree() {
    let m = Nmod::new(998_244_353);
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let mut rng = Lcg::new(99);
    let mut mk = |deg: u64| {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        for e in 0..=deg {
            let c = rng.below(m.n - 1) + 1;
            p.push_term(&ctx.pack(&[e]), c);
        }
        p.normalize();
        p
    };
    let a = mk(60);
    let common = mk(31);
    let b = mk(57);
    let pa = mul_johnson_nmod(&a, &common);
    let pb = mul_johnson_nmod(&b, &common);
    let (q, r) = univariate_divrem(&pa, &a).expect("non-zero divisor");
    assert!(r.is_empty());
    assert_eq!(q.len(), common.len());
    let g = zym_poly::univariate_gcd(&pa, &pb);
    assert_eq!(g.len(), common.len(), "gcd keeps the common degree");
    assert_eq!(
        g.coeffs.first().copied(),
        Some(1),
        "gcd is monic (leading coefficient is the first term)"
    );
    // The monic gcd and the monic common factor agree.
    let monic_common = zym_poly::normalize_monic(&common, 0, m);
    assert_eq!(g.coeffs, monic_common.coeffs);
    assert!(pa.divides(&g).is_some());
    assert!(pb.divides(&g).is_some());
}

/// Multiplying polynomials whose coefficient products exceed `i128` used to
/// discard the partially accumulated sum when the fast path overflowed.
#[test]
fn multiplication_large_coefficient_accumulation() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    // (A + c0)(A + c1) = A^2 + (c0 + c1)A + c0 c1; the middle coefficient
    // sums three huge products, overflowing i128 after a few terms.
    let mut a = MPoly::new(ctx.clone());
    a.push_term(&ctx.pack(&[1]), Coeff8::from_i128(1i128 << 40, big));
    a.push_term(&ctx.pack(&[0]), Coeff8::from_i128(1i128 << 50, big));
    let mut b = MPoly::new(ctx.clone());
    b.push_term(&ctx.pack(&[1]), Coeff8::from_i128(-(1i128 << 45), big));
    b.push_term(&ctx.pack(&[0]), Coeff8::from_i128(1i128 << 51, big));
    let prod = mul_johnson(&a, &b, &arena);
    // Independent dense convolution.
    let ca = [a.coeffs[1].to_bigval(big), a.coeffs[0].to_bigval(big)];
    let cb = [b.coeffs[1].to_bigval(big), b.coeffs[0].to_bigval(big)];
    let expect = [
        ca[0].mul(&cb[0]),
        ca[0].mul(&cb[1]).add(&ca[1].mul(&cb[0])),
        ca[1].mul(&cb[1]),
    ];
    assert_eq!(prod.len(), 3);
    for (i, e) in expect.iter().enumerate() {
        let got = prod.coeffs[2 - i].to_bigval(big);
        assert_eq!(&got, e, "coefficient at x^{}", 2 - i);
    }
}

/// Coefficient sums that mix inline and big values must not lose the inline
/// prefix when the accumulation mode switches.
#[test]
fn multiplication_mixed_coefficient_accumulation() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    // a = 3x + 4, b = (2^70)x + 5: the constant term is 4*5 + 3*(2^70).
    let mut a = MPoly::new(ctx.clone());
    a.push_term(&ctx.pack(&[1]), Coeff8::from_small_int_const(3));
    a.push_term(&ctx.pack(&[0]), Coeff8::from_small_int_const(4));
    let mut b = MPoly::new(ctx.clone());
    b.push_term(&ctx.pack(&[1]), Coeff8::from_i128(1i128 << 70, big));
    b.push_term(&ctx.pack(&[0]), Coeff8::from_small_int_const(5));
    let prod = mul_johnson(&a, &b, &arena);
    let idx = (0..prod.len())
        .find(|&i| prod.ctx.unpack_vec(prod.exps_of(i))[0] == 1)
        .expect("linear term");
    let got = prod.coeffs[idx].to_bigval(big);
    // 4*(2^70) + 3*5: the inline prefix must survive the switch to big sums.
    let expect = Coeff8::from_i128(4 * (1i128 << 70) + 15, big).to_bigval(big);
    assert_eq!(got, expect);
}
