//! P0-6 / P2-12 regression: every factorization must reconstruct its input
//! exactly, including the scalar contents of non-monic components.
//!
//! `factor_squarefree` and `factor_multivariate_z` used to call
//! `primitive_positive` on each component and silently drop the removed
//! content, so `(2x+1)^2` reconstructed as `x^2 + x + 1/4`.

use zym_core::{Arena, Coeff8, RegionKind};
use zym_factor::{factor_multivariate_z, factor_squarefree, Factorization};
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::MPoly;
use zym_poly::{mul_johnson, Ordering};

const B: RegionKind = RegionKind::Base;

fn ctx(nvars: usize) -> MPolyCtx {
    MPolyCtx::new(nvars, Ordering::Lex)
}

/// Dense univariate polynomial with ascending coefficients `[c0, c1, ...]`.
fn dense(arena: &Arena, coeffs: &[i128]) -> MPoly {
    let ctx = ctx(1);
    let mut p = MPoly::with_capacity(ctx.clone(), coeffs.len());
    for (e, &c) in coeffs.iter().enumerate() {
        if c != 0 {
            p.push_term(&[e as u64], Coeff8::from_i128(c, &arena.big_for(B)));
        }
    }
    p.normalize(arena);
    p
}

/// `a*x + b` (or `a*x + b*y + c` when `nvars == 2`).
fn linear(arena: &Arena, nvars: usize, coeffs: &[i128]) -> MPoly {
    let ctx = ctx(nvars);
    let mut p = MPoly::with_capacity(ctx.clone(), coeffs.len());
    for (i, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let mut vars = vec![0u64; nvars];
        if i < nvars {
            vars[i] = 1;
        }
        p.push_term(&ctx.pack(&vars), Coeff8::from_i128(c, &arena.big_for(B)));
    }
    p.normalize(arena);
    p
}

fn poly_eq(a: &MPoly, b: &MPoly, arena: &Arena) -> bool {
    a.ctx == b.ctx
        && a.exps == b.exps
        && a.coeffs.len() == b.coeffs.len()
        && a.coeffs
            .iter()
            .zip(&b.coeffs)
            .all(|(&x, &y)| x.content_eq_with(&arena.big_for(B), y, &arena.big_for(B)))
}

fn squarefree_reconstruct(sq: &zym_factor::SquarefreeFactors, arena: &Arena) -> MPoly {
    Factorization {
        unit: sq.content,
        factors: sq.factors.clone(),
    }
    .reconstruct(arena)
}

#[test]
fn squarefree_reconstructs_nonmonic_square() {
    let arena = Arena::new(4);
    // (2x + 1)^2 = 4x^2 + 4x + 1
    let f = dense(&arena, &[1, 4, 4]);
    let sq = factor_squarefree(&f, &arena);
    let back = squarefree_reconstruct(&sq, &arena);
    assert!(
        poly_eq(&back, &f, &arena),
        "content={:?} factors={:?} f={:?} back={:?}",
        sq.content,
        sq.factors
            .iter()
            .map(|(p, m)| (p.coeffs.clone(), *m))
            .collect::<Vec<_>>(),
        f.coeffs,
        back.coeffs
    );
}

#[test]
fn squarefree_reconstructs_shifted_mixed_product() {
    let arena = Arena::new(4);
    let two_x_plus_1 = linear(&arena, 2, &[1, 2, 0]);
    let y_plus_1 = linear(&arena, 2, &[1, 0, 1]);
    let f = mul_johnson(
        &mul_johnson(&two_x_plus_1, &two_x_plus_1, &arena),
        &mul_johnson(&y_plus_1, &y_plus_1, &arena),
        &arena,
    );
    let sq = factor_squarefree(&f, &arena);
    let back = squarefree_reconstruct(&sq, &arena);
    assert!(poly_eq(&back, &f, &arena), "squarefree reconstruction");
}

#[test]
fn multivariate_reconstructs_nonmonic_repeated_factors() {
    let arena = Arena::new(4);
    let two_x_plus_1 = linear(&arena, 2, &[1, 2, 0]);
    let y_plus_1 = linear(&arena, 2, &[1, 0, 1]);
    let f = mul_johnson(
        &mul_johnson(&two_x_plus_1, &two_x_plus_1, &arena),
        &mul_johnson(&y_plus_1, &y_plus_1, &arena),
        &arena,
    );
    let fac = factor_multivariate_z(&f, &arena);
    let back = fac.reconstruct(&arena);
    assert!(
        poly_eq(&back, &f, &arena),
        "unit={:?} factors={:?}",
        fac.unit,
        fac.factors
            .iter()
            .map(|(p, m)| (p.len(), *m))
            .collect::<Vec<_>>()
    );
}

// ----------------------------------------------------------------------
// 100-case deterministic randomized reconstruction checks
// ----------------------------------------------------------------------

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn small(&mut self, lo: i64, hi: i64) -> i128 {
        (lo + (self.next() % ((hi - lo + 1) as u64)) as i64) as i128
    }
}

#[test]
fn squarefree_random_reconstruction_100_cases() {
    let arena = Arena::new(4);
    let mut rng = Lcg(0x5EED_0BAD_CAFE_1234);
    for case in 0..100 {
        let nfactors = 1 + (rng.next() % 4) as usize;
        let mut f = MPoly::constant(&ctx(1), Coeff8::from_i128(1, &arena.big_for(B)));
        for _ in 0..nfactors {
            // Non-monic linear factors: a in 2..=5, b in -4..=4.
            let a = rng.small(2, 5);
            let b = rng.small(-4, 4);
            let m = 1 + (rng.next() % 3) as u32;
            let mut factor = linear(&arena, 1, &[b, a]);
            for _ in 1..m {
                factor = mul_johnson(&factor, &linear(&arena, 1, &[b, a]), &arena);
            }
            f = mul_johnson(&f, &factor, &arena);
        }
        let sq = factor_squarefree(&f, &arena);
        let back = squarefree_reconstruct(&sq, &arena);
        assert!(poly_eq(&back, &f, &arena), "case {case}");
    }
}

#[test]
fn multivariate_random_reconstruction_100_cases() {
    let arena = Arena::new(4);
    let mut rng = Lcg(0xF00D_D00D_5EED_5678);
    for case in 0..100 {
        let nfactors = 1 + (rng.next() % 3) as usize;
        let mut f = MPoly::constant(&ctx(2), Coeff8::from_i128(1, &arena.big_for(B)));
        for _ in 0..nfactors {
            // Non-monic factors a*x + b*y + c with a,b in 1..=4.
            let a = rng.small(1, 4);
            let b = rng.small(1, 4);
            let c = rng.small(-3, 3);
            let m = 1 + (rng.next() % 3) as u32;
            let base = linear(&arena, 2, &[c, a, b]);
            let mut factor = base.clone();
            for _ in 1..m {
                factor = mul_johnson(&factor, &base, &arena);
            }
            f = mul_johnson(&f, &factor, &arena);
        }
        let fac = factor_multivariate_z(&f, &arena);
        let back = fac.reconstruct(&arena);
        assert!(poly_eq(&back, &f, &arena), "case {case}");
    }
}
