//! Phase 3 GCD and squarefree-factorization acceptance tests.

use zym_core::{Arena, BigArena, Coeff8, Nmod};
use zym_factor::{
    factor_squarefree, gcd, gcd_brown, gcd_brown_nmod, gcd_with_info, gcd_zippel, hlift_quartic2,
    GcdAlgorithm,
};
use zym_poly::ctx::{MPolyCtx, Ordering};
use zym_poly::mpoly::{MPoly, NmodMPoly};
use zym_poly::mul::{mul_johnson, mul_johnson_nmod};

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

fn poly(ctx: &MPolyCtx, arena: &Arena, terms: &[(&[u64], i64)]) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for (exp, c) in terms {
        p.push_term(&ctx.pack(exp), Coeff8::from_small_int_const(*c));
    }
    p.normalize(arena);
    p
}

fn vars(n: usize, exp: &[(usize, u64)]) -> Vec<u64> {
    let mut v = vec![0u64; n];
    for &(i, e) in exp {
        v[i] = e;
    }
    v
}

fn poly_eq(a: &MPoly, b: &MPoly, big: &BigArena) -> bool {
    a.exps == b.exps
        && a.coeffs.len() == b.coeffs.len()
        && a.coeffs
            .iter()
            .zip(b.coeffs.iter())
            .all(|(&x, &y)| x.content_eq(y, big))
}

fn assert_gcd_of_products(g: &MPoly, pg: &MPoly, qg: &MPoly, big: &BigArena) {
    assert!(pg.divides(g, big).is_some(), "gcd must divide P*G");
    assert!(qg.divides(g, big).is_some(), "gcd must divide Q*G");
}

// ----------------------------------------------------------------------
// divides / divrem
// ----------------------------------------------------------------------

#[test]
fn divides_exact_and_non_exact() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    // G = x + y - 2
    let g = poly(
        &ctx,
        &arena,
        &[
            (&vars(3, &[(0, 1)]), 1),
            (&vars(3, &[(1, 1)]), 1),
            (&vars(3, &[]), -2),
        ],
    );
    // P = x^2 - y*z + 3
    let p = poly(
        &ctx,
        &arena,
        &[
            (&vars(3, &[(0, 2)]), 1),
            (&vars(3, &[(1, 1), (2, 1)]), -1),
            (&vars(3, &[]), 3),
        ],
    );
    let pg = mul_johnson(&p, &g, &arena);
    let q = pg.divides(&g, big).expect("exact division");
    assert!(poly_eq(&q, &p, big), "quotient must equal the cofactor");
    // (x + y - 1) is not a factor of x^2 - y^2.
    let f = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 2)]), 1), (&vars(3, &[(1, 2)]), -1)],
    );
    assert!(f.divides(&g, big).is_none());
    // Zero dividend.
    let z = MPoly::zero(&ctx);
    assert!(z.divides(&g, big).is_some());
    // Degree guard: divisor has a variable degree above the dividend.
    let small = poly(&ctx, &arena, &[(&vars(3, &[(0, 1)]), 1)]);
    let big_div = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 2)]), 1), (&vars(3, &[]), 1)],
    );
    assert!(small.divides(&big_div, big).is_none());
}

#[test]
fn nmod_divides_and_univariate_gcd() {
    let m = Nmod::new(1_000_000_007);
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let mk = |terms: &[(u64, u64)]| {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        for &(e, c) in terms {
            p.push_term(&ctx.pack(&[e]), c);
        }
        p
    };
    let a = mk(&[(1, 1), (0, 1)]); // x + 1
    let b = mk(&[(1, 1), (0, 2)]); // x + 2
    let prod = mul_johnson_nmod(&a, &b);
    let q = prod.divides(&a).expect("exact division over F_p");
    assert_eq!(q.len(), b.len());
    let common = mk(&[(2, 1), (0, 1)]); // x^2 + 1
    let pa = mul_johnson_nmod(&a, &common);
    let pb = mul_johnson_nmod(&b, &common);
    let (_, rem) = zym_poly::univariate_divrem(&pa, &a).unwrap();
    assert!(rem.is_empty());
    let g = zym_poly::univariate_gcd(&pa, &pb);
    // Monic common factor x^2+1 (two terms).
    assert_eq!(g.len(), 2);
    let earned = pa.divides(&g).is_some() && pb.divides(&g).is_some();
    assert!(earned);
}

// ----------------------------------------------------------------------
// Fast-path filters
// ----------------------------------------------------------------------

#[test]
fn fast_path_zero_and_constant() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let p = poly(
        &ctx,
        &arena,
        &[
            (&vars(2, &[(0, 1)]), 2),
            (&vars(2, &[(1, 1)]), -3),
            (&vars(2, &[]), 6),
        ],
    );
    let z = MPoly::zero(&ctx);
    let out = gcd_with_info(&z, &p, &arena);
    assert_eq!(out.algorithm, GcdAlgorithm::ZeroConstant);
    assert!(poly_eq(&out.gcd, &p, big));
    let c = MPoly::constant(&ctx, Coeff8::from_small_int_const(5));
    let out = gcd_with_info(&c, &p, &arena);
    assert_eq!(out.algorithm, GcdAlgorithm::ZeroConstant);
    assert_eq!(out.gcd.len(), 1);
    assert_eq!(out.gcd.coeffs[0].to_i64(big), Some(1));
}

#[test]
fn fast_path_monomial() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let a = poly(&ctx, &arena, &[(&vars(3, &[(0, 2), (1, 3)]), 7)]);
    let b = poly(&ctx, &arena, &[(&vars(3, &[(0, 1), (1, 5)]), -4)]);
    let out = gcd_with_info(&a, &b, &arena);
    assert_eq!(out.algorithm, GcdAlgorithm::Monomial);
    let expected = poly(&ctx, &arena, &[(&vars(3, &[(0, 1), (1, 3)]), 1)]);
    assert!(poly_eq(&out.gcd, &expected, big));
}

#[test]
fn fast_path_monomial_cofactor() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    // A = 2xy(x+y), B = 3xy(x+y): scalar multiple after removing xy.
    let xy = poly(&ctx, &arena, &[(&vars(2, &[(0, 1), (1, 1)]), 1)]);
    let base = poly(
        &ctx,
        &arena,
        &[(&vars(2, &[(0, 1)]), 1), (&vars(2, &[(1, 1)]), 1)],
    );
    let a = mul_johnson(&xy, &base, &arena).mul_hack(2, &arena);
    let b = mul_johnson(&xy, &base, &arena).mul_hack(3, &arena);
    let out = gcd_with_info(&a, &b, &arena);
    assert_eq!(out.algorithm, GcdAlgorithm::MonomialCofactor);
    let expected = mul_johnson(&xy, &base, &arena);
    assert!(poly_eq(&out.gcd, &expected, big));
}

#[test]
fn fast_path_disjoint_variables() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let a = poly(
        &ctx,
        &arena,
        &[
            (&vars(2, &[(0, 2)]), 1),
            (&vars(2, &[(0, 1)]), 2),
            (&vars(2, &[]), 1),
        ],
    );
    let b = poly(
        &ctx,
        &arena,
        &[
            (&vars(2, &[(1, 3)]), 1),
            (&vars(2, &[(1, 1)]), 1),
            (&vars(2, &[]), 1),
        ],
    );
    let out = gcd_with_info(&a, &b, &arena);
    assert_eq!(out.algorithm, GcdAlgorithm::DisjointVariables);
    assert_eq!(out.gcd.len(), 1);
    assert_eq!(out.gcd.coeffs[0].to_i64(big), Some(1));
}

#[test]
fn fast_path_univariate_after_deflation() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    // A = (x^2+1)(x^2+2), B = (x^2+1)(x^2+3); both deflate to univariate with
    // stride 2.
    let f1 = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 2)]), 1), (&vars(3, &[]), 1)],
    );
    let f2 = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 2)]), 1), (&vars(3, &[]), 2)],
    );
    let f3 = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 2)]), 1), (&vars(3, &[]), 3)],
    );
    let a = mul_johnson(&f1, &f2, &arena);
    let b = mul_johnson(&f1, &f3, &arena);
    let out = gcd_with_info(&a, &b, &arena);
    assert_eq!(out.algorithm, GcdAlgorithm::Univariate);
    assert!(poly_eq(&out.gcd, &f1, big));
    assert!(a.divides(&out.gcd, big).is_some());
    assert!(b.divides(&out.gcd, big).is_some());
}

#[test]
fn fast_path_missing_variable() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    // s = y + z + 1; A = s (s+1); B = s (x+5).
    let s = poly(
        &ctx,
        &arena,
        &[
            (&vars(3, &[(1, 1)]), 1),
            (&vars(3, &[(2, 1)]), 1),
            (&vars(3, &[]), 1),
        ],
    );
    let s1 = poly(
        &ctx,
        &arena,
        &[
            (&vars(3, &[(1, 1)]), 1),
            (&vars(3, &[(2, 1)]), 1),
            (&vars(3, &[]), 2),
        ],
    );
    let sx = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 1)]), 1), (&vars(3, &[]), 5)],
    );
    let a = mul_johnson(&s, &s1, &arena);
    let b = mul_johnson(&s, &sx, &arena);
    let out = gcd_with_info(&a, &b, &arena);
    assert_eq!(out.algorithm, GcdAlgorithm::MissingVariable);
    assert!(poly_eq(&out.gcd, &s, big));
}

// ----------------------------------------------------------------------
// Brown / Zippel on non-trivial multivariate inputs
// ----------------------------------------------------------------------

fn sparse_case(nvars: usize, arena: &Arena) -> (MPoly, MPoly, MPoly) {
    let ctx = MPolyCtx::new(nvars, Ordering::DegRevLex);
    // G sparse with large negative/positive coefficients.
    let g1 = poly(
        &ctx,
        arena,
        &[
            (&vars(nvars, &[(0, 1)]), 1_000_003),
            (&vars(nvars, &[(1, 1)]), -999_983),
            (&vars(nvars, &[]), 7),
        ],
    );
    let g2 = poly(
        &ctx,
        arena,
        &[
            (&vars(nvars, &[(2 % nvars, 1)]), 3),
            (&vars(nvars, &[(nvars - 1, 1)]), -2),
            (&vars(nvars, &[]), 1_234_567),
        ],
    );
    let g = mul_johnson(&g1, &g2, arena);
    // P, Q sparse and coprime to each other and to G.
    let p1 = poly(
        &ctx,
        arena,
        &[(&vars(nvars, &[(0, 1)]), 5), (&vars(nvars, &[(1, 2)]), -11)],
    );
    let p2 = poly(
        &ctx,
        arena,
        &[
            (&vars(nvars, &[(nvars - 1, 1)]), 13),
            (&vars(nvars, &[]), 17),
        ],
    );
    let q1 = poly(
        &ctx,
        arena,
        &[
            (&vars(nvars, &[(0, 2)]), 19),
            (&vars(nvars, &[(2 % nvars, 1)]), -23),
        ],
    );
    let q2 = poly(
        &ctx,
        arena,
        &[(&vars(nvars, &[(1, 1)]), 29), (&vars(nvars, &[]), -31)],
    );
    let p = mul_johnson(&p1, &p2, arena);
    let q = mul_johnson(&q1, &q2, arena);
    let pg = mul_johnson(&p, &g, arena);
    let qg = mul_johnson(&q, &g, arena);
    (g, pg, qg)
}

fn dense_case(nvars: usize, arena: &Arena) -> (MPoly, MPoly, MPoly) {
    let ctx = MPolyCtx::new(nvars, Ordering::DegRevLex);
    // Dense-degree-2 G with large coefficients.
    let mut terms: Vec<(Vec<u64>, i64)> = Vec::new();
    let mut coeff = 1_000_000_007i64;
    for i in 0..nvars {
        terms.push((vars(nvars, &[(i, 2)]), coeff));
        coeff = -coeff / 3 - 1;
        for j in i + 1..nvars {
            terms.push((vars(nvars, &[(i, 1), (j, 1)]), coeff));
            coeff = coeff.wrapping_mul(3).wrapping_add(1) % 1_000_000_007;
            if coeff == 0 {
                coeff = 1_000_003;
            }
        }
    }
    terms.push((vars(nvars, &[]), -987_654_321));
    let mut g = MPoly::new(ctx.clone());
    for (e, c) in &terms {
        g.push_term(&ctx.pack(e), Coeff8::from_small_int_const(*c));
    }
    g.normalize(arena);

    // Dense P and Q built as products of distinct sparse linear factors.
    let lin = |idx: usize, a: i64, b: i64, c: i64| {
        poly(
            &ctx,
            arena,
            &[
                (&vars(nvars, &[(idx, 1)]), a),
                (&vars(nvars, &[((idx + 1) % nvars, 1)]), b),
                (&vars(nvars, &[]), c),
            ],
        )
    };
    let p = mul_johnson(&lin(0, 3, 5, 2), &lin(1 % nvars, 7, -11, 13), arena);
    let q = mul_johnson(&lin(0, 2, -7, 19), &lin(nvars - 1, 17, 23, -29), arena);
    (
        g.clone(),
        mul_johnson(&p, &g, arena),
        mul_johnson(&q, &g, arena),
    )
}

#[test]
fn brown_and_zippel_match_expected_gcd() {
    let arena = Arena::new(64);
    let big = &arena.base_big;
    for nvars in 3..=5 {
        for (kind, (g, pg, qg)) in [
            ("sparse", sparse_case(nvars, &arena)),
            ("dense", dense_case(nvars, &arena)),
        ] {
            for (name, f) in [
                ("dispatch", gcd as fn(&MPoly, &MPoly, &Arena) -> MPoly),
                ("brown", gcd_brown),
                ("zippel", gcd_zippel),
            ] {
                let got = f(&pg, &qg, &arena);
                assert!(
                    pg.divides(&got, big).is_some() && qg.divides(&got, big).is_some(),
                    "{kind} {nvars} vars {name}: result does not divide both inputs"
                );
                assert!(
                    got.divides(&g, big).is_some(),
                    "{kind} {nvars} vars {name}: result is larger than G"
                );
                assert!(
                    g.divides(&got, big).is_some(),
                    "{kind} {nvars} vars {name}: result is smaller than G"
                );
                assert_gcd_of_products(&got, &pg, &qg, big);
            }
        }
    }
}

#[test]
fn nmod_brown_and_zippel() {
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
    let g = mk(&[(&[(0, 1)], 1), (&[(1, 1)], 1), (&[(2, 1)], 1), (&[], 2)]);
    let p = mk(&[(&[(0, 2)], 1), (&[(1, 1)], -3), (&[], 5)]);
    let q = mk(&[(&[(1, 2)], 2), (&[(2, 1)], 7), (&[], -11)]);
    let pg = mul_johnson_nmod(&p, &g);
    let qg = mul_johnson_nmod(&q, &g);
    for got in [
        gcd_brown_nmod(&pg, &qg),
        zym_factor::gcd_zippel_nmod(&pg, &qg),
        zym_factor::gcd_nmod(&pg, &qg),
    ] {
        assert!(pg.divides(&got).is_some());
        assert!(qg.divides(&got).is_some());
        assert!(got.divides(&g).is_some());
        assert!(g.divides(&got).is_some());
    }
}

// ----------------------------------------------------------------------
// Yun squarefree factorization
// ----------------------------------------------------------------------

#[test]
fn yun_squarefree_three_components() {
    let arena = Arena::new(32);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let f1 = poly(
        &ctx,
        &arena,
        &[
            (&vars(2, &[(0, 1)]), 1),
            (&vars(2, &[(1, 1)]), 1),
            (&vars(2, &[]), 1),
        ],
    );
    let f2 = poly(
        &ctx,
        &arena,
        &[
            (&vars(2, &[(0, 2)]), 1),
            (&vars(2, &[(1, 1)]), -1),
            (&vars(2, &[]), 2),
        ],
    );
    let f3 = poly(
        &ctx,
        &arena,
        &[
            (&vars(2, &[(0, 1)]), 1),
            (&vars(2, &[(1, 1)]), 2),
            (&vars(2, &[]), -3),
        ],
    );
    let f2sq = mul_johnson(&f2, &f2, &arena);
    let f3cu = mul_johnson(&mul_johnson(&f3, &f3, &arena), &f3, &arena);
    let f = mul_johnson(&mul_johnson(&f1, &f2sq, &arena), &f3cu, &arena);
    let sf = factor_squarefree(&f, &arena);
    assert_eq!(sf.content.to_i64(big), Some(1));
    assert_eq!(sf.factors.len(), 3, "one component per multiplicity");
    let expected = [(1u32, &f1), (2, &f2), (3, &f3)];
    for ((mult, expect), (got, got_mult)) in expected.iter().zip(sf.factors.iter()) {
        assert_eq!(*mult, *got_mult);
        assert!(poly_eq(got, expect, big), "multiplicity {mult} mismatch");
        // Reconstruct the full product and confirm the exact decomposition.
        let _ = got;
    }
    let mut rebuilt = MPoly::constant(&ctx, sf.content);
    for (fac, mult) in &sf.factors {
        let mut pw = MPoly::constant(&ctx, Coeff8::ONE);
        for _ in 0..*mult {
            pw = mul_johnson(&pw, fac, &arena);
        }
        rebuilt = mul_johnson(&rebuilt, &pw, &arena);
    }
    assert!(f.divides(&rebuilt, big).is_some(), "rebuilt divides f");
    assert!(rebuilt.divides(&f, big).is_some(), "f divides rebuilt");
}

#[test]
fn yun_squarefree_content_and_sign() {
    let arena = Arena::new(16);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let fac = poly(
        &ctx,
        &arena,
        &[(&vars(1, &[(0, 1)]), 1), (&vars(1, &[]), 1)],
    );
    // f = -6 (x+1)^2
    let sq = mul_johnson(&fac, &fac, &arena);
    let mut f = MPoly::new(ctx.clone());
    for i in 0..sq.len() {
        f.push_term(
            sq.exps_of(i),
            sq.coeffs[i].mul(Coeff8::from_small_int_const(-6), big),
        );
    }
    f.normalize(&arena);
    let sf = factor_squarefree(&f, &arena);
    assert_eq!(sf.content.to_i64(big), Some(-6));
    assert_eq!(sf.factors.len(), 1);
    assert_eq!(sf.factors[0].1, 2);
    assert!(poly_eq(&sf.factors[0].0, &fac, big));
}

// ----------------------------------------------------------------------
// Hensel lifting
// ----------------------------------------------------------------------

#[test]
fn hensel_two_factor_lift() {
    let arena = Arena::new(32);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let mk = |terms: &[(u64, i64)]| {
        let mut p = MPoly::new(ctx.clone());
        for &(e, c) in terms {
            p.push_term(&ctx.pack(&[e]), Coeff8::from_small_int_const(c));
        }
        p.normalize(&arena);
        p
    };
    let g = mk(&[(2, 1), (1, 3), (0, 2)]);
    let h = mk(&[(3, 1), (1, 1), (0, 7)]);
    let f = mul_johnson(&g, &h, &arena);
    let (g2, h2) = hlift_quartic2(&f, &g, &h, 101, 2, &arena).expect("lift");
    assert!(g.divides(&g2, big).is_some(), "g divides the lifted g");
    assert!(h.divides(&h2, big).is_some(), "h divides the lifted h");
    let prod = mul_johnson(&g2, &h2, &arena);
    assert!(f.divides(&prod, big).is_some(), "product divides f");
    assert!(prod.divides(&f, big).is_some(), "f divides product");
}

// Small helper: scalar multiplication on MPoly for the cofactor test.
trait MulHack {
    fn mul_hack(&self, c: i64, arena: &Arena) -> MPoly;
}

impl MulHack for MPoly {
    fn mul_hack(&self, c: i64, arena: &Arena) -> MPoly {
        let mut out = MPoly::with_capacity(self.ctx.clone(), self.len());
        let cc = Coeff8::from_small_int_const(c);
        for i in 0..self.len() {
            out.push_term(self.exps_of(i), self.coeffs[i].mul(cc, &arena.base_big));
        }
        out
    }
}
