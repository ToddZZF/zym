//! Regression: the univariate factorization kernel must not append to the
//! global `base_big` arena across many varying calls.

use zym_core::{Arena, BigArena, Coeff8, ExprId, RegionKind};
use zym_factor::factor_univariate_z;
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::MPoly;
use zym_poly::Ordering;

fn b() -> RegionKind {
    RegionKind::Base
}

fn binom_i(n: u32, k: u32) -> i128 {
    let mut r = 1i128;
    for i in 0..k {
        r = r * (n - i) as i128 / (i + 1) as i128;
    }
    r
}

fn pow_i(b: i128, e: u32) -> i128 {
    let mut r = 1i128;
    for _ in 0..e {
        r *= b;
    }
    r
}

fn shift_coeffs(coeffs: &[i128], k: i128) -> Vec<i128> {
    let n = coeffs.len();
    let mut out = vec![0i128; n];
    for (i, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        for j in 0..=i {
            out[j] += c * binom_i(i as u32, j as u32) * pow_i(k, (i - j) as u32);
        }
    }
    out
}

fn ctx_for(deg: u64) -> MPolyCtx {
    let base = MPolyCtx::new(1, Ordering::Lex);
    let bits = base.bits_for_max(&[deg]);
    MPolyCtx::with_bits(1, Ordering::Lex, bits)
}

fn dense_poly(ctx: &MPolyCtx, coeffs: &[i128], big: &BigArena) -> MPoly {
    let mut p = MPoly::zero(ctx);
    for (e, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        p.push_term(&ctx.pack(&[e as u64]), Coeff8::from_i128(c, big));
    }
    p
}

#[test]
fn factor_univariate_z_does_not_grow_base_big() {
    let arena = Arena::new(4);
    let ctx = ctx_for(8);
    let sd3: Vec<i128> = vec![576, 0, -960, 0, 352, 0, -40, 0, 1];
    let mut polys = Vec::new();
    for k in 0..200i128 {
        polys.push(dense_poly(&ctx, &shift_coeffs(&sd3, k), &arena.base_big));
    }
    let _ = ExprId::ZERO;
    let before = arena.base_big.len();
    for p in &polys {
        std::hint::black_box(factor_univariate_z(p, 0, &arena));
    }
    assert_eq!(
        arena.base_big.len(),
        before,
        "factor_univariate_z appended BigVals"
    );
    let _ = b();
}

#[test]
fn factor_multivariate_z_does_not_grow_base_big() {
    use zym_factor::factor_multivariate_z;
    use zym_poly::ctx::MPolyCtx;

    let arena = Arena::new(4);
    let ctx = MPolyCtx::new(3, Ordering::Lex);
    let mut polys = Vec::new();
    for k in 1..=200i128 {
        // (x^2 - y^2) * (x + y + k), distinct factors for k > 0, built directly in the 3-variable ctx.
        let mut p = MPoly::zero(&ctx);
        let terms: &[([u64; 3], i128)] = &[
            ([3, 0, 0], 1),
            ([2, 1, 0], 1),
            ([2, 0, 0], k),
            ([1, 2, 0], -1),
            ([0, 3, 0], -1),
            ([0, 2, 0], -k),
        ];
        for (exp, c) in terms {
            p.push_term(&ctx.pack(exp), Coeff8::from_i128(*c, &arena.base_big));
        }
        polys.push(p);
    }
    let before = arena.base_big.len();
    for p in &polys {
        std::hint::black_box(factor_multivariate_z(p, &arena));
    }
    assert_eq!(
        arena.base_big.len(),
        before,
        "factor_multivariate_z appended BigVals"
    );
}
