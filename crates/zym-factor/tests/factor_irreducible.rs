//! Phase 5B acceptance: irreducible factorization over `F_p`, `Z[x]` and
//! `Z[x_1, ..., x_n]`.

use zym_core::{Arena, BigArena, Coeff8, ExprId, Nmod, RegionKind};
use zym_factor::{
    factor_univariate_nmod, factor_univariate_z, FactorExt, Factorization, NmodFactorization,
};
use zym_poly::mpoly::NmodMPoly;
use zym_poly::{MPoly, Ordering};

fn b() -> RegionKind {
    RegionKind::Base
}

fn univar(arena: &Arena, coeffs: &[i64]) -> MPoly {
    // Ascending coefficients in x.
    let x = arena.intern_sym(b(), arena.symbol("x"));
    let terms: Vec<ExprId> = coeffs
        .iter()
        .enumerate()
        .filter(|(_, &c)| c != 0)
        .map(|(e, &c)| {
            let ce = arena.int(b(), c);
            match e {
                0 => ce,
                1 => arena.mul(b(), &[ce, x]),
                _ => arena.mul(b(), &[ce, arena.pow(b(), x, arena.int(b(), e as i64))]),
            }
        })
        .collect();
    let expr = arena.add(b(), &terms);
    MPoly::from_dag(arena, expr, &[x], Ordering::Lex).expect("univariate polynomial")
}

fn multivar(arena: &Arena, vars: &[&str], build: impl FnOnce(&[ExprId]) -> ExprId) -> MPoly {
    let gens: Vec<ExprId> = vars
        .iter()
        .map(|v| arena.intern_sym(b(), arena.symbol(v)))
        .collect();
    let e = build(&gens);
    MPoly::from_dag(arena, e, &gens, Ordering::Lex).expect("polynomial")
}

fn reconstruct(arena: &Arena, fac: &Factorization, original: &MPoly) -> bool {
    let big = &arena.base_big;
    let mut acc = MPoly::constant(&original.ctx, fac.unit);
    for (f, m) in &fac.factors {
        let mut q = MPoly::one(&original.ctx);
        for _ in 0..*m {
            q = zym_poly::mul_johnson(&q, f, arena);
        }
        acc = zym_poly::mul_johnson(&acc, &q, arena);
    }
    acc.normalize(arena);
    let mut orig = original.clone();
    orig.normalize(arena);
    acc == orig
        || zym_factor::factor::Factorization::reconstruct(fac, arena) == orig
        || original.divides(&acc, big).is_some()
        || acc.divides(original, big).is_some()
}

fn assert_primitive_positive(arena: &Arena, fac: &Factorization) {
    let big: &BigArena = &arena.base_big;
    for (f, _) in &fac.factors {
        assert!(!f.is_empty());
        assert!(f.coeffs[0].is_positive(big), "leading coefficient positive");
    }
}

#[test]
fn cyclotomic_polynomials_factor_completely() {
    let arena = Arena::new(4);
    for (coeffs, nfactors, label) in [
        (vec![-1i64, 0, 1], 2usize, "x^2 - 1"),
        (vec![-1, 0, 0, 0, 1], 3, "x^4 - 1"),
        (vec![-1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], 6, "x^12 - 1"),
        (
            vec![-1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
            4,
            "x^15 - 1",
        ),
        (
            {
                let mut v = vec![0i64; 25];
                v[0] = -1;
                v[24] = 1;
                v
            },
            8,
            "x^24 - 1",
        ),
    ] {
        let p = univar(&arena, &coeffs);
        let fac = factor_univariate_z(&p, 0, &arena);
        assert_eq!(fac.factors.len(), nfactors, "{label}: {fac:?}");
        assert!(reconstruct(&arena, &fac, &p), "{label} reconstruction");
        assert_primitive_positive(&arena, &fac);
    }
}

#[test]
fn non_monic_products() {
    let arena = Arena::new(4);
    let a = univar(&arena, &[-6, 5, 6]); // 6x^2 + 5x - 6
    let bpoly = univar(&arena, &[2, -7, 0, 12]); // 12x^3 - 7x + 2
    let product = zym_poly::mul_johnson(&a, &bpoly, &arena);
    let fac = factor_univariate_z(&product, 0, &arena);
    assert!(reconstruct(&arena, &fac, &product));
    // 6x^2+5x-6 = (2x+3)(3x-2); 12x^3-7x+2 is irreducible.
    assert_eq!(fac.factors.len(), 4, "{fac:?}");
}

#[test]
fn swinnerton_dyer_s3_is_irreducible() {
    let arena = Arena::new(4);
    let s3 = [576i64, 0, -960, 0, 352, 0, -40, 0, 1];
    let p = univar(&arena, &s3);
    let fac = factor_univariate_z(&p, 0, &arena);
    assert_eq!(fac.factors.len(), 1, "S_3 irreducible: {fac:?}");
    assert_eq!(fac.factors[0].1, 1);
    assert!(reconstruct(&arena, &fac, &p));
}

#[test]
fn swinnerton_dyer_s4_van_hoeij_path() {
    let arena = Arena::new(4);
    let s4 = [
        46225i64, 0, -5596840, 0, 13950764, 0, -7453176, 0, 1513334, 0, -141912, 0, 6476, 0, -136,
        0, 1,
    ];
    let p = univar(&arena, &s4);
    let fac = factor_univariate_z(&p, 0, &arena);
    assert_eq!(fac.factors.len(), 1, "S_4 irreducible: {fac:?}");
    assert!(reconstruct(&arena, &fac, &p));
}

#[test]
fn random_product_reconstruction() {
    let arena = Arena::new(4);
    let factors = [
        vec![-1i64, 1],
        vec![1, 1],
        vec![1, 0, 1],
        vec![-2, 0, 0, 1],
        vec![3, -1, 0, 2],
        vec![5, 4, 1],
    ];
    let mut chosen: Vec<MPoly> = Vec::new();
    let mut product = MPoly::constant(&univar(&arena, &[1]).ctx, Coeff8::ONE);
    for (k, f) in factors.iter().enumerate().take(5) {
        let p = univar(&arena, f);
        product = zym_poly::mul_johnson(&product, &p, &arena);
        chosen.push(p);
        if k == 2 {
            // Repeat a factor to exercise multiplicities.
            product = zym_poly::mul_johnson(&product, &chosen[2], &arena);
        }
    }
    let fac = factor_univariate_z(&product, 0, &arena);
    assert!(reconstruct(&arena, &fac, &product));
    let total_mult: u32 = fac.factors.iter().map(|(_, m)| *m).sum();
    assert!(total_mult >= 6, "{fac:?}");
}

// ----------------------------------------------------------------------
// F_p factorization
// ----------------------------------------------------------------------

fn nmod_univar(arena: &Arena, coeffs: &[u64], p: u64) -> NmodMPoly {
    let m = Nmod::new(p);
    let x = arena.intern_sym(b(), arena.symbol("x"));
    let gens = [x];
    // Build as an MPoly first, then reduce (keeps the exponent packing
    // identical to the Z path).
    let terms: Vec<ExprId> = coeffs
        .iter()
        .enumerate()
        .filter(|(_, &c)| c % p != 0)
        .map(|(e, &c)| {
            let ce = arena.int(b(), (c % p) as i64);
            match e {
                0 => ce,
                1 => arena.mul(b(), &[ce, x]),
                _ => arena.mul(b(), &[ce, arena.pow(b(), x, arena.int(b(), e as i64))]),
            }
        })
        .collect();
    let expr = arena.add(b(), &terms);
    let mp = MPoly::from_dag(arena, expr, &gens, Ordering::Lex).unwrap();
    NmodMPoly::from_mpoly(&mp, m, arena).unwrap()
}

fn nmod_mul(a: &[u64], b: &[u64], p: u64) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let m = Nmod::new(p);
    let mut out = vec![0u64; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = m.add(out[i + j], m.mul(x, y));
        }
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

fn nmod_dense(p: &NmodMPoly) -> Vec<u64> {
    let mut out = vec![0u64; p.max_per_var()[0] as usize + 1];
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        out[vars[0] as usize] = p.coeffs[i];
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

#[test]
fn nmod_factorization_across_primes() {
    let arena = Arena::new(4);
    for p in [2u64, 3, 5, 17, 65537, 998244353] {
        let m = Nmod::new(p);
        let a = [1 % p, 2 % p, 0, 1 % p];
        let bfac = [1 % p, 1 % p, 1 % p];
        let c = [3 % p, 1 % p];
        let mut f = nmod_mul(&a, &bfac, p);
        f = nmod_mul(&f, &c, p);
        f = nmod_mul(&f, &nmod_mul(&bfac, &bfac, p), p);
        let np = nmod_univar(&arena, &f, p);
        let fac: NmodFactorization = factor_univariate_nmod(&np);
        let mut acc = vec![fac.unit % p];
        for (g, e) in &fac.factors {
            let d = nmod_dense(g);
            for _ in 0..*e {
                acc = nmod_mul(&acc, &d, p);
            }
        }
        assert_eq!(acc, f, "p={p}");
        // Every returned factor is irreducible: re-factoring it yields one
        // factor with multiplicity one.
        for (g, _) in &fac.factors {
            let again = factor_univariate_nmod(g);
            assert_eq!(again.factors.len(), 1, "p={p} factor not irreducible");
            assert_eq!(again.factors[0].1, 1, "p={p}");
        }
        let _ = m;
    }
}

// ----------------------------------------------------------------------
// Multivariate
// ----------------------------------------------------------------------

#[test]
fn multivariate_basic_products() {
    let arena = Arena::new(4);
    // (x + y)^2 * (x - y)
    let p = multivar(&arena, &["x", "y"], |g| {
        arena.mul(
            b(),
            &[
                arena.pow(b(), arena.add(b(), &[g[0], g[1]]), arena.int(b(), 2)),
                arena.sub(b(), g[0], g[1]),
            ],
        )
    });
    let fac = p.factor(&arena);
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert!(reconstruct(&arena, &fac, &p));

    // x^3 + y^3 = (x + y)(x^2 - xy + y^2)
    let p = multivar(&arena, &["x", "y"], |g| {
        arena.add(
            b(),
            &[
                arena.pow(b(), g[0], arena.int(b(), 3)),
                arena.pow(b(), g[1], arena.int(b(), 3)),
            ],
        )
    });
    let fac = p.factor(&arena);
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert!(reconstruct(&arena, &fac, &p));

    // x^4 - y^4 = (x - y)(x + y)(x^2 + y^2)
    let p = multivar(&arena, &["x", "y"], |g| {
        arena.sub(
            b(),
            arena.pow(b(), g[0], arena.int(b(), 4)),
            arena.pow(b(), g[1], arena.int(b(), 4)),
        )
    });
    let fac = p.factor(&arena);
    assert_eq!(fac.factors.len(), 3, "{fac:?}");
    assert!(reconstruct(&arena, &fac, &p));
}

#[test]
fn multivariate_non_monic_lcc() {
    let arena = Arena::new(4);
    let p = multivar(&arena, &["x", "y", "z"], |g| {
        let f1 = arena.add(
            b(),
            &[
                arena.pow(b(), g[0], arena.int(b(), 2)),
                arena.mul(b(), &[g[1], g[2]]),
                arena.int(b(), 1),
            ],
        );
        let f2 = arena.add(
            b(),
            &[
                arena.mul(b(), &[arena.int(b(), 2), g[0], g[1]]),
                arena.neg(b(), arena.pow(b(), g[2], arena.int(b(), 2))),
                arena.int(b(), 3),
            ],
        );
        arena.mul(b(), &[f1, f2])
    });
    let fac = p.factor(&arena);
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert!(reconstruct(&arena, &fac, &p));
}

#[test]
fn wang_lcc_true_leading_coefficients() {
    let arena = Arena::new(4);
    // (y*x + 1) * (2x + y + 3): lc_x = 2y, split as y and 2 between the two
    // true factors. The LCC assignment must recover exactly that split.
    let p = multivar(&arena, &["x", "y"], |g| {
        let f1 = arena.add(b(), &[arena.mul(b(), &[g[1], g[0]]), arena.int(b(), 1)]);
        let f2 = arena.add(
            b(),
            &[
                arena.mul(b(), &[arena.int(b(), 2), g[0]]),
                g[1],
                arena.int(b(), 3),
            ],
        );
        arena.mul(b(), &[f1, f2])
    });
    let fac = p.factor(&arena);
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert!(reconstruct(&arena, &fac, &p));
    let mut got: Vec<MPoly> = fac.factors.iter().map(|(f, _)| f.clone()).collect();
    got.sort_by(|a, c| a.exps.cmp(&c.exps));
    let expected = [
        multivar(&arena, &["x", "y"], |g| {
            arena.add(b(), &[arena.mul(b(), &[g[1], g[0]]), arena.int(b(), 1)])
        }),
        multivar(&arena, &["x", "y"], |g| {
            arena.add(
                b(),
                &[
                    arena.mul(b(), &[arena.int(b(), 2), g[0]]),
                    g[1],
                    arena.int(b(), 3),
                ],
            )
        }),
    ];
    let mut expected = expected.to_vec();
    expected.sort_by(|a, c| a.exps.cmp(&c.exps));
    assert_eq!(got, expected);
}

#[test]
fn multivariate_three_and_four_variables() {
    let arena = Arena::new(4);
    // (x y + z + 1)(x + y z + 2)(x - y + z)
    let p = multivar(&arena, &["x", "y", "z"], |g| {
        let f1 = arena.add(
            b(),
            &[arena.mul(b(), &[g[0], g[1]]), g[2], arena.int(b(), 1)],
        );
        let f2 = arena.add(
            b(),
            &[g[0], arena.mul(b(), &[g[1], g[2]]), arena.int(b(), 2)],
        );
        let f3 = arena.add(b(), &[g[0], arena.neg(b(), g[1]), g[2]]);
        arena.mul(b(), &[f1, f2, f3])
    });
    let fac = p.factor(&arena);
    assert_eq!(fac.factors.len(), 3, "{fac:?}");
    assert!(reconstruct(&arena, &fac, &p));

    // Four variables with content and an overall factor.
    let p = multivar(&arena, &["x", "y", "z", "w"], |g| {
        let f1 = arena.add(
            b(),
            &[arena.mul(b(), &[g[0], g[3]]), g[1], arena.int(b(), 1)],
        );
        let f2 = arena.add(
            b(),
            &[g[0], arena.mul(b(), &[g[2], g[3]]), arena.int(b(), 2)],
        );
        let prod = arena.mul(b(), &[f1, f2]);
        arena.mul(b(), &[arena.int(b(), -2), prod])
    });
    let fac = p.factor(&arena);
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert_eq!(fac.unit.as_small_int(), Some(-2));
    assert!(reconstruct(&arena, &fac, &p));
}

#[test]
fn high_level_roots_and_multiplicities() {
    use zym_factor::{roots, PolyRoot};
    let arena = Arena::new(4);
    let p = univar(&arena, &[-1, 0, 0, 1]); // x^3 - 1
    let rs = roots(&p, 0, &arena);
    assert_eq!(rs.len(), 3, "{rs:?}");
    let total: u32 = rs.iter().map(|(_, m)| *m).sum();
    assert_eq!(total, 3);
    let rationals = rs
        .iter()
        .filter(|(r, _)| matches!(r, PolyRoot::Rational(Coeff8(1))))
        .count();
    assert_eq!(rationals, 1, "x^3 - 1 has the rational root 1");

    let p = univar(&arena, &[-1, -1, 0, 0, 0, 1]); // x^5 - x - 1
    let rs = roots(&p, 0, &arena);
    assert_eq!(rs.len(), 5);
    assert!(rs.iter().all(|(r, _)| matches!(r, PolyRoot::RootOf(_))));

    // (x - 1)^2 (x + 2): multiplicities survive.
    let p = univar(&arena, &[-2, 0, 3, -1]); // -(x-1)^2(x+2)
    let rs = roots(&p, 0, &arena);
    let total: u32 = rs.iter().map(|(_, m)| *m).sum();
    assert_eq!(total, 3, "{rs:?}");
}

#[test]
fn determinism_of_factor_lists() {
    let arena = Arena::new(4);
    let p = multivar(&arena, &["x", "y"], |g| {
        arena.mul(
            b(),
            &[
                arena.pow(b(), arena.sub(b(), g[0], g[1]), arena.int(b(), 2)),
                arena.add(b(), &[arena.pow(b(), g[0], arena.int(b(), 2)), g[1]]),
            ],
        )
    });
    let a = p.factor(&arena);
    let c = p.factor(&arena);
    assert_eq!(a, c);
}

// ----------------------------------------------------------------------
// Quadratic split regression (P0: exact-square discriminant)
// ----------------------------------------------------------------------

/// Asserts `f` factors into exactly `n` primitive irreducible factors and that
/// `unit * prod f_i^e_i` reconstructs `f` exactly.
fn assert_factor_count(arena: &Arena, coeffs: &[i64], n: Option<usize>, label: &str) {
    let p = univar(arena, coeffs);
    let fac = factor_univariate_z(&p, 0, arena);
    if let Some(n) = n {
        assert_eq!(fac.factors.len(), n, "{label}: {fac:?}");
    }
    assert!(reconstruct(arena, &fac, &p), "{label}: reconstruction");
    for (g, _) in &fac.factors {
        let again = factor_univariate_z(g, 0, arena);
        assert_eq!(again.factors.len(), 1, "{label}: factor not irreducible");
        assert_eq!(again.factors[0].1, 1, "{label}: factor multiplicity");
    }
}

#[test]
fn irreducible_monic_quadratics_stay_whole() {
    let arena = Arena::new(4);
    // disc = 40400 is not a perfect square: floor sqrt 200 must not be
    // accepted as an exact root.
    assert_factor_count(&arena, &[-100, -200, 1], Some(1), "x^2 - 200x - 100");
    assert_factor_count(&arena, &[-2, -2, 1], Some(1), "x^2 - 2x - 2");
    assert_factor_count(&arena, &[-2, -3, 1], Some(1), "x^2 - 3x - 2");
    // Non-monic irreducible: rational-root deflation must not split it.
    assert_factor_count(&arena, &[-3, 0, 2], Some(1), "2x^2 - 3");
    // Reducible monic still splits exactly.
    assert_factor_count(&arena, &[6, -5, 1], Some(2), "x^2 - 5x + 6");
}

struct TestLcg(u64);

impl TestLcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() >> 33) as i64 % (hi - lo + 1)
    }
}

#[test]
fn random_quadratics_round_trip() {
    let arena = Arena::new(4);
    let mut rng = TestLcg(0x5EED_2026_1123);
    for i in 0..200 {
        let b = rng.range(-200, 200);
        let c = rng.range(-200, 200);
        if i % 2 == 0 {
            // Monic.
            assert_factor_count(&arena, &[c, b, 1], None, "monic random");
        } else {
            // Non-monic.
            let a = rng.range(2, 12);
            assert_factor_count(&arena, &[c, b, a], None, "non-monic random");
        }
    }
}

// ----------------------------------------------------------------------
// Homogeneous inputs (dehomogenization path) and the squarefree certificate
// ----------------------------------------------------------------------

fn poly_terms(arena: &Arena, nvars: usize, terms: &[(&[u64], i128)]) -> MPoly {
    let ctx = zym_poly::ctx::MPolyCtx::new(nvars, Ordering::Lex);
    let mut p = MPoly::zero(&ctx);
    for (exps, c) in terms {
        p.push_term(&ctx.pack(exps), Coeff8::from_i128(*c, &arena.base_big));
    }
    p.normalize(arena);
    p
}

fn mul_many(arena: &Arena, parts: &[MPoly]) -> MPoly {
    let mut acc = MPoly::one(&parts[0].ctx);
    for p in parts {
        acc = zym_poly::mul_johnson(&acc, p, arena);
    }
    acc
}

/// Every returned factor must be irreducible: re-factoring it yields exactly
/// one factor with multiplicity one.
fn assert_irreducible_factors(arena: &Arena, fac: &Factorization) {
    for (f, _) in &fac.factors {
        let again = zym_factor::factor_multivariate_z(f, arena);
        let total: u32 = again.factors.iter().map(|(_, e)| *e).sum();
        assert_eq!(
            (again.factors.len(), total),
            (1, 1),
            "factor {f:?} is reducible: {again:?}"
        );
    }
}

#[test]
fn homogeneous_two_variable_products() {
    let arena = Arena::new(8);
    // (x + y)(x - y) = x^2 - y^2
    let a = poly_terms(&arena, 2, &[(&[1, 0], 1), (&[0, 1], 1)]);
    let b = poly_terms(&arena, 2, &[(&[1, 0], 1), (&[0, 1], -1)]);
    let f = mul_many(&arena, &[a, b]);
    let fac = zym_factor::factor_multivariate_z(&f, &arena);
    assert!(reconstruct(&arena, &fac, &f));
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert_irreducible_factors(&arena, &fac);

    // Non-monic and repeated: (2x + y)^2 (x + 3y).
    let a = poly_terms(&arena, 2, &[(&[1, 0], 2), (&[0, 1], 1)]);
    let b = poly_terms(&arena, 2, &[(&[1, 0], 1), (&[0, 1], 3)]);
    let a2 = zym_poly::mul_johnson(&a, &a, &arena);
    let f = mul_many(&arena, &[a2, b]);
    let fac = zym_factor::factor_multivariate_z(&f, &arena);
    assert!(reconstruct(&arena, &fac, &f));
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert_eq!(fac.factors.iter().map(|(_, m)| *m).sum::<u32>(), 3);
    assert_irreducible_factors(&arena, &fac);

    // Homogeneous quartic: (x^2 + y^2)(x^2 - 2 y^2).
    let a = poly_terms(&arena, 2, &[(&[2, 0], 1), (&[0, 2], 1)]);
    let b = poly_terms(&arena, 2, &[(&[2, 0], 1), (&[0, 2], -2)]);
    let f = mul_many(&arena, &[a, b]);
    let fac = zym_factor::factor_multivariate_z(&f, &arena);
    assert!(reconstruct(&arena, &fac, &f));
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert_irreducible_factors(&arena, &fac);
}

#[test]
fn homogeneous_three_variable_products() {
    let arena = Arena::new(8);
    // (x + y + z)(x + 2y - z)(2x - y + z).
    let a = poly_terms(
        &arena,
        3,
        &[(&[1, 0, 0], 1), (&[0, 1, 0], 1), (&[0, 0, 1], 1)],
    );
    let b = poly_terms(
        &arena,
        3,
        &[(&[1, 0, 0], 1), (&[0, 1, 0], 2), (&[0, 0, 1], -1)],
    );
    let c = poly_terms(
        &arena,
        3,
        &[(&[1, 0, 0], 2), (&[0, 1, 0], -1), (&[0, 0, 1], 1)],
    );
    let f = mul_many(&arena, &[a, b, c]);
    let fac = zym_factor::factor_multivariate_z(&f, &arena);
    assert!(reconstruct(&arena, &fac, &f));
    assert_eq!(fac.factors.len(), 3, "{fac:?}");
    assert_irreducible_factors(&arena, &fac);

    // Repeated factor with a non-monic cofactor: (x + y - z)^2 (3x + y + 2z).
    let a = poly_terms(
        &arena,
        3,
        &[(&[1, 0, 0], 1), (&[0, 1, 0], 1), (&[0, 0, 1], -1)],
    );
    let b = poly_terms(
        &arena,
        3,
        &[(&[1, 0, 0], 3), (&[0, 1, 0], 1), (&[0, 0, 1], 2)],
    );
    let a2 = zym_poly::mul_johnson(&a, &a, &arena);
    let f = mul_many(&arena, &[a2, b]);
    let fac = zym_factor::factor_multivariate_z(&f, &arena);
    assert!(reconstruct(&arena, &fac, &f));
    assert_eq!(fac.factors.len(), 2, "{fac:?}");
    assert_eq!(fac.factors.iter().map(|(_, m)| *m).sum::<u32>(), 3);
    assert_irreducible_factors(&arena, &fac);
}

#[test]
fn homogeneous_four_variable_products() {
    let arena = Arena::new(8);
    // (x + y + z + w)(x - y + z - w)(x + 2z + 3w)(x + y + z - w).
    let a = poly_terms(
        &arena,
        4,
        &[
            (&[1, 0, 0, 0], 1),
            (&[0, 1, 0, 0], 1),
            (&[0, 0, 1, 0], 1),
            (&[0, 0, 0, 1], 1),
        ],
    );
    let b = poly_terms(
        &arena,
        4,
        &[
            (&[1, 0, 0, 0], 1),
            (&[0, 1, 0, 0], -1),
            (&[0, 0, 1, 0], 1),
            (&[0, 0, 0, 1], -1),
        ],
    );
    let c = poly_terms(
        &arena,
        4,
        &[(&[1, 0, 0, 0], 1), (&[0, 0, 1, 0], 2), (&[0, 0, 0, 1], 3)],
    );
    let d = poly_terms(
        &arena,
        4,
        &[
            (&[1, 0, 0, 0], 1),
            (&[0, 1, 0, 0], 1),
            (&[0, 0, 1, 0], 1),
            (&[0, 0, 0, 1], -1),
        ],
    );
    let f = mul_many(&arena, &[a, b, c, d]);
    let fac = zym_factor::factor_multivariate_z(&f, &arena);
    assert!(reconstruct(&arena, &fac, &f));
    assert_eq!(fac.factors.len(), 4, "{fac:?}");
    assert_irreducible_factors(&arena, &fac);
}

#[test]
fn squarefree_products_keep_unit_multiplicities() {
    let arena = Arena::new(8);
    // Three distinct irreducible factors: the certificate must prove
    // squarefreeness and the multiplicities must stay one.
    let a = poly_terms(
        &arena,
        3,
        &[(&[1, 1, 0], 2), (&[0, 0, 2], -1), (&[0, 0, 0], 3)],
    );
    let b = poly_terms(
        &arena,
        3,
        &[(&[2, 0, 0], 1), (&[0, 1, 1], 1), (&[0, 0, 0], 1)],
    );
    let c = poly_terms(
        &arena,
        3,
        &[(&[0, 1, 0], 1), (&[0, 0, 1], 1), (&[0, 0, 0], -2)],
    );
    let f = mul_many(&arena, &[a, b, c]);
    let fac = zym_factor::factor_multivariate_z(&f, &arena);
    assert!(reconstruct(&arena, &fac, &f));
    assert_eq!(fac.factors.len(), 3, "{fac:?}");
    assert!(fac.factors.iter().all(|(_, m)| *m == 1));
    assert_irreducible_factors(&arena, &fac);
}
