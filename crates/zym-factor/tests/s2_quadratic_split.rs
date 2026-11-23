//! S2 regression tests: the exact quadratic discriminant split, the Wang LCC
//! fallback for non-square discriminants, the ordered signatures of the
//! benchmark fixtures, and randomized reconstruction with repeated factors.

use zym_core::{Arena, Coeff8};
use zym_factor::factor_multivariate_z;
use zym_factor::zpoly;
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::MPoly;
use zym_poly::Ordering;

fn ctx3() -> MPolyCtx {
    MPolyCtx::new(3, Ordering::Lex)
}

fn poly(ctx: &MPolyCtx, arena: &Arena, terms: &[(&[u64], i128)]) -> MPoly {
    let mut p = MPoly::zero(ctx);
    for &(vars, c) in terms {
        p.push_term(&ctx.pack(vars), Coeff8::from_i128(c, &arena.base_big));
    }
    p.normalize(arena);
    p
}

fn mul(ctx: &MPolyCtx, a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    let p = zym_poly::mul_johnson(a, b, arena);
    p.repack_to_fit(ctx).unwrap_or(p)
}

fn pow(ctx: &MPolyCtx, a: &MPoly, e: u32, arena: &Arena) -> MPoly {
    let mut acc = MPoly::one(ctx);
    for _ in 0..e {
        acc = mul(ctx, &acc, a, arena);
    }
    acc
}

/// Factors must be exactly `expected` (same order, coefficients and
/// multiplicities) and must reconstruct the input.
fn assert_factorization(f: &MPoly, expected: &[(&MPoly, u32)], arena: &Arena) {
    let fac = factor_multivariate_z(f, arena);
    let big = &arena.base_big;
    assert!(
        fac.unit.content_eq(Coeff8::ONE, big),
        "expected unit one, got a non-unit scalar"
    );
    assert_eq!(
        fac.factors.len(),
        expected.len(),
        "unexpected number of factors: got {:?}",
        fac.factors
            .iter()
            .map(|(p, m)| (describe(p), *m))
            .collect::<Vec<_>>()
    );
    for ((got, gm), (want, wm)) in fac.factors.iter().zip(expected.iter()) {
        assert_eq!(gm, wm, "multiplicity mismatch");
        assert!(
            got == *want,
            "factor mismatch: got {:?}, want {:?}",
            describe(got),
            describe(*want)
        );
    }
    let mut rebuilt = fac.reconstruct(arena);
    rebuilt.normalize(arena);
    let mut target = f.clone();
    target.normalize(arena);
    assert!(
        rebuilt == target,
        "factorization must reconstruct the input"
    );
}

fn describe(p: &MPoly) -> Vec<(Vec<u64>, i64)> {
    (0..p.len())
        .map(|i| {
            let mut vars = vec![0u64; p.ctx.nvars];
            p.ctx.unpack(p.exps_of(i), &mut vars);
            (vars, p.coeffs[i].as_small_int().unwrap_or(i64::MIN))
        })
        .collect()
}

/// Factor products of binomials whose discriminant is an exact square split
/// without Wang LCC or Hensel lifting.
#[test]
fn exact_square_discriminant_splits() {
    let arena = Arena::new(8);
    let ctx = ctx3();

    // (x + y)(x y + 1) = y x^2 + (y^2 + 1) x + y, discriminant (y^2 - 1)^2.
    let f = poly(
        &ctx,
        &arena,
        &[
            (&[2, 1, 0], 1),
            (&[1, 2, 0], 1),
            (&[1, 0, 0], 1),
            (&[0, 1, 0], 1),
        ],
    );
    let x_plus_y = poly(&ctx, &arena, &[(&[1, 0, 0], 1), (&[0, 1, 0], 1)]);
    let xy_plus_one = poly(&ctx, &arena, &[(&[1, 1, 0], 1), (&[0, 0, 0], 1)]);
    assert_factorization(&f, &[(&x_plus_y, 1), (&xy_plus_one, 1)], &arena);

    // (2 x y + 1)(x + y): the leading coefficient 2 y shares its scalar
    // content with the candidate factors, so the primitive-part extraction
    // must stay exact.
    let g = poly(
        &ctx,
        &arena,
        &[
            (&[2, 1, 0], 2),
            (&[1, 2, 0], 2),
            (&[1, 0, 0], 1),
            (&[0, 1, 0], 1),
        ],
    );
    let two_xy_plus_one = poly(&ctx, &arena, &[(&[1, 1, 0], 2), (&[0, 0, 0], 1)]);
    assert_factorization(&g, &[(&x_plus_y, 1), (&two_xy_plus_one, 1)], &arena);

    // x^2 - y^2 has a vanishing linear coefficient and discriminant (2 y)^2.
    let diff = poly(&ctx, &arena, &[(&[2, 0, 0], 1), (&[0, 2, 0], -1)]);
    let x_minus_y = poly(&ctx, &arena, &[(&[1, 0, 0], 1), (&[0, 1, 0], -1)]);
    assert_factorization(&diff, &[(&x_plus_y, 1), (&x_minus_y, 1)], &arena);

    // The primitive part of the trivar benchmark fixture is quadratic in y
    // after its content is removed; both factors are linear in y.
    let a = poly(
        &ctx,
        &arena,
        &[(&[1, 1, 0], 2), (&[0, 0, 2], -1), (&[0, 0, 0], 3)],
    );
    let b = poly(
        &ctx,
        &arena,
        &[(&[2, 0, 0], 1), (&[0, 1, 1], 1), (&[0, 0, 0], 1)],
    );
    let ab = mul(&ctx, &a, &b, &arena);
    assert_factorization(&ab, &[(&b, 1), (&a, 1)], &arena);
}

/// A non-square discriminant must not be treated as a split; the Wang LCC
/// path (or the irreducible-specialization proof) still has to return the
/// correct factorization.
#[test]
fn non_square_discriminant_uses_lifting() {
    let arena = Arena::new(8);
    let ctx = ctx3();

    // y^2 x^2 + x + 1: discriminant 1 - 4 y^2 is not a square, and the
    // polynomial is irreducible.
    let irreducible = poly(
        &ctx,
        &arena,
        &[(&[2, 2, 0], 1), (&[1, 0, 0], 1), (&[0, 0, 0], 1)],
    );
    let expected = zpoly::primitive_positive(&irreducible, &arena);
    assert_factorization(&irreducible, &[(&expected, 1)], &arena);

    // 2 x^2 + 2 x + (1 + y^2): discriminant -4 - 8 y^2, also irreducible,
    // with a non-constant leading coefficient 2 (the LCC entry point).
    let irreducible2 = poly(
        &ctx,
        &arena,
        &[
            (&[2, 0, 0], 2),
            (&[1, 0, 0], 2),
            (&[0, 2, 0], 1),
            (&[0, 0, 0], 1),
        ],
    );
    let expected2 = zpoly::primitive_positive(&irreducible2, &arena);
    assert_factorization(&irreducible2, &[(&expected2, 1)], &arena);

    // (x y + 1)(x^2 + y^2) is cubic in x, so no quadratic split applies; Wang
    // LCC lifts with the non-constant leading coefficient y.
    let a = poly(&ctx, &arena, &[(&[1, 1, 0], 1), (&[0, 0, 0], 1)]);
    let b = poly(&ctx, &arena, &[(&[2, 0, 0], 1), (&[0, 2, 0], 1)]);
    let f = mul(&ctx, &a, &b, &arena);
    assert_factorization(&f, &[(&a, 1), (&b, 1)], &arena);

    // (2 x y + 1)(x^2 + y^2) exercises the same path with the leading
    // coefficient 2 y, whose scalar unit must be assigned by LCC.
    let a2 = poly(&ctx, &arena, &[(&[1, 1, 0], 2), (&[0, 0, 0], 1)]);
    let f2 = mul(&ctx, &a2, &b, &arena);
    assert_factorization(&f2, &[(&a2, 1), (&b, 1)], &arena);

    // (2x + 1)(yx + y^2 + 1)(x + y): cubic in x with leading coefficient 2y.
    // At alpha = 2 the univariate leading coefficients are (2, 2, 1), so the
    // scalar unit can be placed on two different factors and LCC returns more
    // than one candidate assignment; the pre-screen must keep the correct one.
    let g1 = poly(&ctx, &arena, &[(&[1, 0, 0], 2), (&[0, 0, 0], 1)]);
    let g2 = poly(
        &ctx,
        &arena,
        &[(&[1, 1, 0], 1), (&[0, 2, 0], 1), (&[0, 0, 0], 1)],
    );
    let g3 = poly(&ctx, &arena, &[(&[1, 0, 0], 1), (&[0, 1, 0], 1)]);
    let h = mul(&ctx, &mul(&ctx, &g1, &g2, &arena), &g3, &arena);
    assert_factorization(&h, &[(&g1, 1), (&g3, 1), (&g2, 1)], &arena);

    // The same two assignments with the true unit-bearing factor *second*:
    // (y x + 1)(2 x + y^2 + 1)(x + y) has true leading coefficients
    // (y, 2, 1), so the first candidate [2, y, 1] is wrong. Its lifted
    // factors fail the specialization screen and the second candidate is used.
    let q1 = poly(&ctx, &arena, &[(&[1, 1, 0], 1), (&[0, 0, 0], 1)]);
    let q2 = poly(
        &ctx,
        &arena,
        &[(&[1, 0, 0], 2), (&[0, 2, 0], 1), (&[0, 0, 0], 1)],
    );
    let q3 = poly(&ctx, &arena, &[(&[1, 0, 0], 1), (&[0, 1, 0], 1)]);
    let h2 = mul(&ctx, &mul(&ctx, &q1, &q2, &arena), &q3, &arena);
    assert_factorization(&h2, &[(&q3, 1), (&q1, 1), (&q2, 1)], &arena);
}

/// The benchmark fixtures must keep their exact ordered factor signatures.
#[test]
fn ordered_signature_benchmark_fixtures() {
    let arena = Arena::new(8);
    let ctx = ctx3();

    // bivar_deg6 = (x^2 + y^2 - 1)(x + 2y + 3)^2 (2x - y + 1).
    let a = poly(
        &ctx,
        &arena,
        &[(&[2, 0, 0], 1), (&[0, 2, 0], 1), (&[0, 0, 0], -1)],
    );
    let b = poly(
        &ctx,
        &arena,
        &[(&[1, 0, 0], 1), (&[0, 1, 0], 2), (&[0, 0, 0], 3)],
    );
    let c = poly(
        &ctx,
        &arena,
        &[(&[1, 0, 0], 2), (&[0, 1, 0], -1), (&[0, 0, 0], 1)],
    );
    let b2 = pow(&ctx, &b, 2, &arena);
    let bivar = mul(&ctx, &mul(&ctx, &a, &b2, &arena), &c, &arena);
    assert_factorization(&bivar, &[(&c, 1), (&b, 2), (&a, 1)], &arena);

    // trivar_lcc = (2xy - z^2 + 3)(x^2 + yz + 1)(y + z - 2).
    let a = poly(
        &ctx,
        &arena,
        &[(&[1, 1, 0], 2), (&[0, 0, 2], -1), (&[0, 0, 0], 3)],
    );
    let b = poly(
        &ctx,
        &arena,
        &[(&[2, 0, 0], 1), (&[0, 1, 1], 1), (&[0, 0, 0], 1)],
    );
    let c = poly(
        &ctx,
        &arena,
        &[(&[0, 1, 0], 1), (&[0, 0, 1], 1), (&[0, 0, 0], -2)],
    );
    let trivar = mul(&ctx, &mul(&ctx, &a, &b, &arena), &c, &arena);
    assert_factorization(&trivar, &[(&c, 1), (&b, 1), (&a, 1)], &arena);
}

/// Deterministic SplitMix64 generator for the randomized identity test.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A small random primitive polynomial with a positive leading coefficient.
fn random_primitive(
    ctx: &MPolyCtx,
    arena: &Arena,
    rng: &mut SplitMix,
    max_deg: u64,
    max_terms: u64,
) -> MPoly {
    let nvars = ctx.nvars;
    let mut p = MPoly::zero(ctx);
    let terms = 1 + rng.below(max_terms);
    for _ in 0..terms {
        let mut vars = vec![0u64; nvars];
        loop {
            let mut total = 0;
            for v in vars.iter_mut() {
                *v = rng.below(max_deg + 1);
                total += *v;
            }
            if total >= 1 && total <= max_deg {
                break;
            }
        }
        let c = rng.below(9) as i128 - 4;
        if c == 0 {
            continue;
        }
        p.push_term(&ctx.pack(&vars), Coeff8::from_i128(c, &arena.base_big));
    }
    p.normalize(arena);
    if p.is_empty() {
        p.push_term(&ctx.pack(&vec![0u64; nvars]), Coeff8::ONE);
    }
    zpoly::primitive_positive(&p, arena)
}

/// Products with repeated factors must reconstruct exactly, and factorization
/// must be deterministic.
#[test]
fn random_repeated_factor_identity() {
    let arena = Arena::new(8);
    let mut rng = SplitMix(0x5EED_0000_0000_0002);
    for case in 0..20 {
        let nvars = 2 + (case % 2);
        let ctx = MPolyCtx::new(nvars, Ordering::Lex);
        let count = 2 + rng.below(2) as usize;
        let mut parts: Vec<(MPoly, u32)> = Vec::new();
        for _ in 0..count {
            let factor = random_primitive(&ctx, &arena, &mut rng, 2, 3);
            let mult = 1 + rng.below(2) as u32;
            parts.push((factor, mult));
        }
        let mut f = MPoly::one(&ctx);
        for (factor, mult) in &parts {
            f = mul(&ctx, &f, &pow(&ctx, factor, *mult, &arena), &arena);
        }
        let fac = factor_multivariate_z(&f, &arena);
        let mut rebuilt = fac.reconstruct(&arena);
        rebuilt.normalize(&arena);
        let mut target = f.clone();
        target.normalize(&arena);
        assert!(
            rebuilt == target,
            "random case {case}: factorization did not reconstruct the input"
        );
        let again = factor_multivariate_z(&f, &arena);
        assert_eq!(again.factors.len(), fac.factors.len());
        for ((fa, ea), (fb, eb)) in again.factors.iter().zip(fac.factors.iter()) {
            assert_eq!(ea, eb);
            assert!(
                fa == fb,
                "random case {case}: factorization is not deterministic"
            );
        }
    }
}
