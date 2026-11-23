//! S1 regression tests: DDF-only prime screening, non-monic Hensel lifting and
//! the streamlined Zassenhaus/LLL recombination.

use zym_core::{Arena, ExprId, Nmod, RegionKind};
use zym_factor::{factor_univariate_nmod, factor_univariate_z, Factorization};
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::{MPoly, NmodMPoly};
use zym_poly::Ordering;

fn b() -> RegionKind {
    RegionKind::Base
}

/// Univariate `MPoly` from ascending integer coefficients in `x`.
fn univar(arena: &Arena, coeffs: &[i64]) -> MPoly {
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

fn nmod_univar(ctx: &MPolyCtx, coeffs: &[i64], m: Nmod) -> NmodMPoly {
    let mut p = NmodMPoly::new(ctx.clone(), m);
    let mut vars = vec![0u64; 1];
    for (e, &c) in coeffs.iter().enumerate() {
        let v = c.rem_euclid(m.n as i64) as u64;
        if v == 0 {
            continue;
        }
        vars[0] = e as u64;
        p.push_term(&ctx.pack(&vars), v);
        vars[0] = 0;
    }
    p.normalize();
    p
}

/// Dense product of ascending-coefficient integer polynomials.
fn mul_dense(a: &[i64], b: &[i64]) -> Vec<i64> {
    let mut out = vec![0i128; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] += (x as i128) * (y as i128);
        }
    }
    out.into_iter()
        .map(|v| i64::try_from(v).expect("test coefficient fits in i64"))
        .collect()
}

struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

fn reconstructs(arena: &Arena, fac: &Factorization, original: &MPoly) -> bool {
    let mut acc = fac.reconstruct(arena);
    acc.normalize(arena);
    let mut orig = original.clone();
    orig.normalize(arena);
    acc == orig
}

fn assert_primitive_positive(arena: &Arena, fac: &Factorization) {
    let big = &arena.base_big;
    for (f, _) in &fac.factors {
        assert!(!f.is_empty());
        assert!(f.coeffs[0].is_positive(big), "leading coefficient positive");
    }
}

#[test]
fn random_monic_and_non_monic_factorizations_reconstruct() {
    let arena = Arena::new(8);
    let mut rng = SplitMix(0xD1CE_5EED_0BAD_F00D);
    let mut degenerate = 0usize;
    for round in 0..80 {
        let monic = round % 2 == 0;
        let nf = 1 + (rng.next() % 4) as usize;
        let mut poly = vec![1i64];
        for _ in 0..nf {
            let d = 1 + (rng.next() % 3) as usize;
            let mut fac = Vec::with_capacity(d + 1);
            for _ in 0..d {
                fac.push(rng.range(-6, 6));
            }
            fac.push(if monic { 1 } else { rng.range(1, 9) });
            poly = mul_dense(&poly, &fac);
        }
        if round % 5 == 0 {
            // A repeated irreducible factor exercises the multiplicities.
            let fac = vec![rng.range(-4, 4), if monic { 1 } else { rng.range(1, 5) }];
            poly = mul_dense(&poly, &mul_dense(&fac, &fac));
        }
        if round % 7 == 0 {
            // Non-primitive input: the unit must carry the content.
            poly = poly.iter().map(|&c| c * 6).collect();
        }
        if poly.len() <= 1 {
            degenerate += 1;
            continue;
        }
        let p = univar(&arena, &poly);
        let fac = factor_univariate_z(&p, 0, &arena);
        assert!(
            reconstructs(&arena, &fac, &p),
            "round {round} monic={monic} poly={poly:?} fac={fac:?}"
        );
        assert_primitive_positive(&arena, &fac);
    }
    assert!(degenerate < 8, "too many degenerate samples: {degenerate}");
}

#[test]
fn large_coefficient_non_monic_reconstructs() {
    let arena = Arena::new(8);
    let factors = [
        vec![999_983i64, 1_000_003], // 1000003 x + 999983
        vec![-1_000_033, 999_979],   // 999979 x - 1000033
        vec![999_961, -7, 1],        // monic quadratic
    ];
    let mut poly = vec![1i64];
    for f in &factors {
        poly = mul_dense(&poly, f);
    }
    let p = univar(&arena, &poly);
    let fac = factor_univariate_z(&p, 0, &arena);
    assert!(
        reconstructs(&arena, &fac, &p),
        "large coefficients: {fac:?}"
    );
    assert_eq!(fac.factors.len(), factors.len());
    assert_primitive_positive(&arena, &fac);
}

#[test]
fn non_monic_lll_path_reconstructs() {
    let arena = Arena::new(8);
    // Five primitive irreducible quadratics `a (x - r1)(x - r2) + 11`. The
    // product has leading coefficient 3^2 * 5^2 * 7 = 1575, so the first
    // valid prime is 11 (3, 5 and 7 divide the leading coefficient) and the
    // image splits into ten distinct linear factors: r = 10 > 8 forces the
    // trace-lattice proposals with a non-monic leading coefficient.
    let lead = [3i64, 5, 7, 3, 5];
    let pairs = [(0i64, 1i64), (2, 3), (4, 5), (6, 7), (8, 9)];
    let mut poly = vec![1i64];
    for (&a, &(r1, r2)) in lead.iter().zip(pairs.iter()) {
        let q = vec![a * r1 * r2 + 11, -a * (r1 + r2), a];
        poly = mul_dense(&poly, &q);
    }

    let ctx = MPolyCtx::new(1, Ordering::Lex);
    let m11 = Nmod::new(11);
    let image = nmod_univar(&ctx, &poly, m11);
    let modular = factor_univariate_nmod(&image);
    assert_eq!(
        modular.factors.len(),
        10,
        "r = 10 never triggers non-monic LLL"
    );

    let p = univar(&arena, &poly);
    let fac = factor_univariate_z(&p, 0, &arena);
    assert!(reconstructs(&arena, &fac, &p), "non-monic LLL: {fac:?}");
    assert_eq!(fac.factors.len(), lead.len());
    assert!(fac.unit.is_one(&arena.base_big));
    assert_primitive_positive(&arena, &fac);
}

#[test]
fn benchmark_fixture_signatures_and_modular_counts() {
    let arena = Arena::new(8);
    let cyclo24 = {
        let mut v = vec![0i64; 25];
        v[0] = -1;
        v[24] = 1;
        v
    };
    // (x^24 - 1) / (x^2 - 1) = 1 + x^2 + ... + x^22, the input the prime
    // screen sees after rational-root deflation.
    let cyclo24_deflated: Vec<i64> = (0..=22).map(|e| if e % 2 == 0 { 1 } else { 0 }).collect();
    // x^12 - 1 deflated by (x - 1)(x + 1).
    let x12: Vec<i64> = {
        let mut v = vec![0i64; 13];
        v[0] = -1;
        v[12] = 1;
        v
    };
    let x12_deflated: Vec<i64> = (0..=10).map(|e| if e % 2 == 0 { 1 } else { 0 }).collect();
    let s3 = vec![576i64, 0, -960, 0, 352, 0, -40, 0, 1];
    let s4 = vec![
        46225i64, 0, -5596840, 0, 13950764, 0, -7453176, 0, 1513334, 0, -141912, 0, 6476, 0, -136,
        0, 1,
    ];
    let non_monic = vec![-60i64, 284, -255, -368, 459, -102, 36, 216];

    let signatures: [(&str, &[i64], &[(usize, u32)]); 5] = [
        (
            "cyclotomic_24",
            &cyclo24,
            &[
                (1, 1),
                (1, 1),
                (2, 1),
                (2, 1),
                (2, 1),
                (4, 1),
                (4, 1),
                (8, 1),
            ],
        ),
        (
            "non_monic_prod",
            &non_monic,
            &[(1, 1), (1, 1), (1, 1), (2, 1), (2, 1)],
        ),
        ("swinnerton_dyer_s3", &s3, &[(8, 1)]),
        ("swinnerton_dyer_s4", &s4, &[(16, 1)]),
        (
            "x12_minus_1",
            &x12,
            &[(1, 1), (1, 1), (2, 1), (2, 1), (2, 1), (4, 1)],
        ),
    ];
    for (name, coeffs, expected) in signatures {
        let p = univar(&arena, coeffs);
        let fac = factor_univariate_z(&p, 0, &arena);
        assert!(fac.unit.is_one(&arena.base_big), "{name}: unit");
        let got: Vec<(usize, u32)> = fac
            .factors
            .iter()
            .map(|(f, m)| (f.max_per_var()[0] as usize, *m))
            .collect();
        assert_eq!(got, expected, "{name}: ordered signature");
        assert!(reconstructs(&arena, &fac, &p), "{name}: reconstruction");
    }

    // DDF-only screening accepts the first valid squarefree prime; the
    // modular factor count seen there must match a full EDF factorization.
    let ctx = MPolyCtx::new(1, Ordering::Lex);
    let screened: [(&str, &[i64], u64, usize); 5] = [
        ("cyclotomic_24", &cyclo24_deflated, 5, 12),
        ("non_monic_prod", &non_monic, 11, 5),
        ("swinnerton_dyer_s3", &s3, 7, 4),
        ("swinnerton_dyer_s4", &s4, 11, 8),
        ("x12_minus_1", &x12_deflated, 5, 6),
    ];
    for (name, coeffs, prime, count) in screened {
        let m = Nmod::new(prime);
        let poly = nmod_univar(&ctx, coeffs, m);
        let fac = factor_univariate_nmod(&poly);
        assert_eq!(fac.factors.len(), count, "{name} mod {prime}");
        assert!(
            fac.factors.iter().all(|(_, e)| *e == 1),
            "{name} mod {prime}: image must be squarefree"
        );
    }
    // At the primes selected by the previous min-count screen, the modular
    // factor counts are unchanged.
    let historical: [(&str, &[i64], u64, usize); 4] = [
        ("cyclotomic_24", &cyclo24_deflated, 11, 11),
        ("non_monic_prod", &non_monic, 11, 5),
        ("swinnerton_dyer_s4", &s4, 11, 8),
        ("x12_minus_1", &x12_deflated, 11, 5),
    ];
    for (name, coeffs, prime, count) in historical {
        let m = Nmod::new(prime);
        let poly = nmod_univar(&ctx, coeffs, m);
        let fac = factor_univariate_nmod(&poly);
        assert_eq!(fac.factors.len(), count, "{name} mod {prime} (historical)");
    }
}
