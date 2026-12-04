//! Edge-case and regression tests for the factor crate:
//! unit-normalisation of interpolation images, non-monomial leading
//! coefficients, deflation round-trips, and Hensel error paths.

use zym_core::{Arena, Coeff8, Nmod};
use zym_factor::nmod_ops::{lc_in_var, normalize_image};
use zym_factor::{
    deflate_mpoly, gcd, gcd_brown, gcd_nmod, gcd_zippel, hlift_quartic2, inflate_mpoly,
    HenselLiftError,
};
use zym_poly::ctx::{MPolyCtx, Ordering};
use zym_poly::mpoly::{MPoly, NmodMPoly};
use zym_poly::mul::mul_johnson;

fn poly(ctx: &MPolyCtx, arena: &Arena, terms: &[(&[u64], i64)]) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for (exp, c) in terms {
        p.push_term(&ctx.pack(exp), Coeff8::from_small_int_const(*c));
    }
    p.normalize(arena);
    p
}

fn poly_eq(a: &MPoly, b: &MPoly, big: &zym_core::BigArena) -> bool {
    a.exps == b.exps
        && a.coeffs.len() == b.coeffs.len()
        && a.coeffs
            .iter()
            .zip(b.coeffs.iter())
            .all(|(&x, &y)| x.content_eq(y, big))
}

/// A unit leading coefficient must still be divided out: scaling by
/// `target_lc` alone would give `c * target_lc` for a constant `c != 1`.
#[test]
fn normalize_image_divides_unit_leading_coefficient() {
    let m = Nmod::new(998_244_353);
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let mut image = NmodMPoly::new(ctx.clone(), m);
    // 2y + x  (main variable y), leading coefficient 2.
    image.push_term(&ctx.pack(&[0, 1]), 2);
    image.push_term(&ctx.pack(&[1, 0]), 1);
    image.normalize();
    let mut target = NmodMPoly::new(ctx.clone(), m);
    // x + 1  (a polynomial in the coefficient ring, no y).
    target.push_term(&ctx.pack(&[1, 0]), 1);
    target.push_term(&ctx.pack(&[0, 0]), 1);
    target.normalize();
    let out = normalize_image(&image, &target, 1).expect("unit scaling is possible");
    assert_eq!(lc_in_var(&out, 1).coeffs, target.coeffs);
    // The constant factor is 1/2, so the non-leading coefficient scales too.
    let mut x_term = None;
    for i in 0..out.len() {
        let v = out.ctx.unpack_vec(out.exps_of(i));
        if v == vec![1, 0] {
            x_term = Some(out.coeffs[i]);
        }
    }
    let inv2 = m.inv(2).unwrap();
    assert_eq!(x_term, Some(inv2));
}

/// Gcd with a non-monomial leading coefficient (`lc = x + 1`), which is the
/// case the unit/non-unit normalisation split exists for.
#[test]
fn gcd_with_non_monomial_leading_coefficient() {
    let arena = Arena::new(32);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    // G = (x + 1) y + 3.
    let g = poly(&ctx, &arena, &[(&[1, 1], 1), (&[0, 1], 1), (&[0, 0], 3)]);
    let p = poly(&ctx, &arena, &[(&[0, 1], 1), (&[1, 0], 1), (&[0, 0], -2)]);
    let q = poly(&ctx, &arena, &[(&[0, 1], 1), (&[1, 0], -1), (&[0, 0], 5)]);
    let pg = mul_johnson(&p, &g, &arena);
    let qg = mul_johnson(&q, &g, &arena);
    for (name, f) in [
        ("dispatch", gcd as fn(&MPoly, &MPoly, &Arena) -> MPoly),
        ("brown", gcd_brown),
        ("zippel", gcd_zippel),
    ] {
        let got = f(&pg, &qg, &arena);
        assert!(
            pg.divides(&got, big).is_some() && qg.divides(&got, big).is_some(),
            "{name}: gcd does not divide both inputs"
        );
        assert!(g.divides(&got, big).is_some(), "{name}: gcd is too small");
        assert!(got.divides(&g, big).is_some(), "{name}: gcd is too large");
    }
    // The fast-path dispatcher may take a shortcut, but the reported gcd is
    // the primitive G either way.
    assert!(poly_eq(&gcd(&pg, &qg, &arena), &g, big));
}

/// Deflating then inflating must reproduce the input exponents exactly.
#[test]
fn deflation_round_trip() {
    let arena = Arena::new(16);
    let ctx = MPolyCtx::new(3, Ordering::DegLex);
    let p = poly(
        &ctx,
        &arena,
        &[
            (&[2, 0, 4], 5),
            (&[4, 0, 2], -7),
            (&[0, 0, 0], 11),
            (&[6, 3, 0], 13),
        ],
    );
    let (d, def) = deflate_mpoly(&p, &arena);
    assert_eq!(def.strides[0], 2);
    assert_eq!(def.strides[2], 2);
    let back = inflate_mpoly(&d, &def, &arena);
    assert!(poly_eq(&back, &p, &arena.base_big));
}

/// `gcd_nmod` must keep working when the sparse/zippel branch declines, and
/// when the inputs are sparse with a non-monomial leading coefficient.
#[test]
fn nmod_gcd_non_monomial_lc() {
    let m = Nmod::new(998_244_353);
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let mk = |terms: &[(&[(usize, u64)], i64)]| {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        for (exp, c) in terms {
            let mut v = vec![0u64; 3];
            for &(i, e) in *exp {
                v[i] = e;
            }
            p.push_term(&ctx.pack(&v), (*c).rem_euclid(m.n as i64) as u64);
        }
        p
    };
    let g = mk(&[(&[(0, 1), (1, 1)], 1), (&[(1, 1)], 1), (&[(2, 1)], 4)]);
    let p = mk(&[(&[(2, 2)], 3), (&[(0, 1)], -2), (&[], 7)]);
    let q = mk(&[(&[(0, 2)], 5), (&[(2, 1)], 9), (&[], 1)]);
    let pg = zym_poly::mul_johnson_nmod(&p, &g);
    let qg = zym_poly::mul_johnson_nmod(&q, &g);
    let got = gcd_nmod(&pg, &qg);
    assert!(pg.divides(&got).is_some());
    assert!(qg.divides(&got).is_some());
    assert!(g.divides(&got).is_some());
    assert!(got.divides(&g).is_some());
}

// ----------------------------------------------------------------------
// Hensel error paths
// ----------------------------------------------------------------------

fn dense(ctx: &MPolyCtx, arena: &Arena, terms: &[(u64, i64)]) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for &(e, c) in terms {
        p.push_term(&ctx.pack(&[e]), Coeff8::from_small_int_const(c));
    }
    p.normalize(arena);
    p
}

#[test]
fn hensel_rejects_non_monic_and_degree_mismatch() {
    let arena = Arena::new(8);
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let f = dense(&ctx, &arena, &[(2, 2), (0, 1)]); // 2x^2 + 1, not monic
    let g = dense(&ctx, &arena, &[(1, 1), (0, 1)]);
    let h = dense(&ctx, &arena, &[(1, 1), (0, 1)]);
    assert_eq!(
        hlift_quartic2(&f, &g, &h, 101, 2, &arena).err(),
        Some(HenselLiftError::NotMonic)
    );
    let f = dense(&ctx, &arena, &[(1, 1), (0, 1)]); // degree 1
    assert_eq!(
        hlift_quartic2(&f, &g, &h, 101, 2, &arena).err(),
        Some(HenselLiftError::DegreeMismatch)
    );
}

#[test]
fn hensel_rejects_non_congruent_and_non_coprime() {
    let arena = Arena::new(8);
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    // g*h = x^2 + 3x + 2 != x^2 - 1 (mod 101).
    let f = dense(&ctx, &arena, &[(2, 1), (0, -1)]);
    let g = dense(&ctx, &arena, &[(1, 1), (0, 2)]);
    let h = dense(&ctx, &arena, &[(1, 1), (0, 1)]);
    assert_eq!(
        hlift_quartic2(&f, &g, &h, 101, 2, &arena).err(),
        Some(HenselLiftError::NotCongruent)
    );
    // (x + 1)^2 with the two factors sharing x + 1.
    let f = dense(&ctx, &arena, &[(2, 1), (1, 2), (0, 1)]);
    let same = dense(&ctx, &arena, &[(1, 1), (0, 1)]);
    assert_eq!(
        hlift_quartic2(&f, &same, &same, 101, 2, &arena).err(),
        Some(HenselLiftError::NotCoprime)
    );
}

/// A one-digit lift must already be exact when the input factors are exact
/// integer factors (the p-adic residual is zero at digit one).
#[test]
fn hensel_single_digit_round_trip() {
    let arena = Arena::new(16);
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let g = dense(&ctx, &arena, &[(2, 1), (1, -3), (0, 2)]);
    let h = dense(&ctx, &arena, &[(2, 1), (0, 5)]);
    let f = mul_johnson(&g, &h, &arena);
    let (g2, h2) = hlift_quartic2(&f, &g, &h, 101, 1, &arena).expect("single digit lift");
    assert!(g.divides(&g2, &arena.base_big).is_some());
    assert!(h.divides(&h2, &arena.base_big).is_some());
    let prod = mul_johnson(&g2, &h2, &arena);
    assert!(f.divides(&prod, &arena.base_big).is_some());
    assert!(prod.divides(&f, &arena.base_big).is_some());
}
