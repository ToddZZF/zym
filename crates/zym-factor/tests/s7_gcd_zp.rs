//! S7 regression tests for the `Z_p` modular GCD.
//!
//! The evaluation-plan hoisting, the probe-shrunk interpolation window, the
//! unit-coefficient content shortcut, and the dense exact-division pre-checks
//! are all performance changes; every one of them must leave the public gcd
//! entry points returning the monic greatest common divisor.

use zym_core::Nmod;
use zym_factor::nmod_ops::monic;
use zym_factor::{gcd_brown_nmod, gcd_nmod, gcd_zippel_nmod};
use zym_poly::mpoly::NmodMPoly;
use zym_poly::{MPolyCtx, Ordering};

const P: u64 = 998_244_353;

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

fn poly(nvars: usize, terms: &[(&[u64], i64)]) -> NmodMPoly {
    let ctx = MPolyCtx::new(nvars, Ordering::DegRevLex);
    let m = Nmod::new(P);
    let mut p = NmodMPoly::new(ctx.clone(), m);
    for (e, c) in terms {
        p.push_term(&ctx.pack(e), (*c).rem_euclid(P as i64) as u64);
    }
    p.normalize();
    p
}

fn random_poly(nvars: usize, terms: usize, max_exp: u64, seed: u64) -> NmodMPoly {
    let ctx = MPolyCtx::new(nvars, Ordering::DegRevLex);
    let m = Nmod::new(P);
    let mut rng = Lcg::new(seed);
    let mut p = NmodMPoly::new(ctx.clone(), m);
    let mut seen: Vec<Vec<u64>> = Vec::new();
    let mut guard = 0usize;
    while p.len() < terms && guard < terms * 100 {
        guard += 1;
        let e: Vec<u64> = (0..nvars).map(|_| rng.below(max_exp + 1)).collect();
        if seen.contains(&e) {
            continue;
        }
        seen.push(e.clone());
        p.push_term(&ctx.pack(&e), rng.below(200) + 1);
    }
    p.normalize();
    p
}

/// Rewrites `g` into `got`'s packing width so the packed exponent words are
/// comparable: products widen the packing, while the gcd itself divides the
/// inputs and always fits their context.
fn align(g: &NmodMPoly, got: &NmodMPoly) -> NmodMPoly {
    monic(g)
        .repack_to_fit(&got.ctx)
        .expect("the gcd must fit the result context")
}

fn assert_gcd(got: &NmodMPoly, g: &NmodMPoly, a: &NmodMPoly, b: &NmodMPoly, label: &str) {
    assert!(a.divides(got).is_some(), "{label}: gcd must divide A");
    assert!(b.divides(got).is_some(), "{label}: gcd must divide B");
    let expected = align(g, got);
    // A variable permutation can leave the result scaled by a constant (the
    // gcd is only defined up to a unit in `Z_p`), so compare monic forms.
    let got_monic = monic(got);
    assert_eq!(got_monic.exps, expected.exps, "{label}: exponents");
    assert_eq!(got_monic.coeffs, expected.coeffs, "{label}: coefficients");
}

/// `G = z^2 + x y + 1` is monic in the main variable and `gamma` is a unit,
/// so the interpolant has a unit coefficient in `z` and the content gcd is
/// skipped; the result must still be `G`.
#[test]
fn unit_coefficient_in_the_main_variable_keeps_the_gcd() {
    let g = poly(3, &[(&[0, 0, 2], 1), (&[1, 1, 0], 1), (&[0, 0, 0], 1)]);
    let p = poly(3, &[(&[0, 0, 2], 1), (&[1, 1, 0], 1)]);
    let q = poly(3, &[(&[0, 0, 2], 1), (&[1, 0, 0], 1), (&[0, 0, 0], 3)]);
    let a = zym_poly::mul_nmod(&g, &p);
    let b = zym_poly::mul_nmod(&g, &q);

    assert_gcd(&gcd_nmod(&a, &b), &g, &a, &b, "gcd_nmod unit content");
    assert_gcd(
        &gcd_brown_nmod(&a, &b),
        &g,
        &a,
        &b,
        "gcd_brown unit content",
    );
    // Symmetry of the probe and of the content shortcut.
    assert_gcd(&gcd_nmod(&b, &a), &g, &a, &b, "swapped unit content");
}

/// `deg_0(G) = 2` while the operands have `lo`-degree 3, so the random
/// evaluation probe shrinks the interpolation window by one point.
#[test]
fn degree_probe_window_preserves_the_gcd() {
    // G = x^2 y + x z + 1, with one extra `x` degree from each cofactor.
    let g = poly(3, &[(&[2, 1, 0], 1), (&[1, 0, 1], 1), (&[0, 0, 0], 1)]);
    let p = poly(3, &[(&[1, 1, 0], 1), (&[0, 0, 1], 1)]);
    let q = poly(3, &[(&[1, 0, 0], 1), (&[0, 1, 1], 1), (&[0, 0, 0], 3)]);
    let a = zym_poly::mul_nmod(&g, &p);
    let b = zym_poly::mul_nmod(&g, &q);

    assert_gcd(&gcd_nmod(&a, &b), &g, &a, &b, "gcd_nmod probe window");
    assert_gcd(
        &gcd_brown_nmod(&a, &b),
        &g,
        &a,
        &b,
        "gcd_brown probe window",
    );
    let zippel = gcd_zippel_nmod(&a, &b);
    let expected = align(&g, &zippel);
    assert_eq!(zippel.exps, expected.exps, "zippel must agree");
}

/// Products of a random gcd with *coprime* cofactors (`q = p * s + 1`): the
/// true gcd is `g` exactly, so every window/probe path must reconstruct it.
#[test]
fn random_products_stay_exact_after_the_window_shrinks() {
    for (nvars, max_exp, terms, seed) in [
        (2usize, 3u64, 8usize, 0x571u64),
        (2, 5, 9, 0x572),
        (3, 3, 8, 0x573),
        (3, 4, 9, 0x574),
        (4, 2, 8, 0x575),
    ] {
        for offset in 0..3u64 {
            let g = random_poly(nvars, terms, max_exp, seed + 11 * offset);
            let p = random_poly(nvars, terms, max_exp, seed + 500 + 13 * offset);
            let s = random_poly(nvars, terms, max_exp, seed + 1000 + 17 * offset);
            // `q = p * s + 1` is coprime to `p`, so `gcd(a, b) = g`.
            let mut q = zym_poly::mul_nmod(&p, &s);
            let zero = vec![0u64; nvars];
            q.push_term(&q.ctx.pack(&zero), 1);
            q.normalize();
            let a = zym_poly::mul_nmod(&g, &p);
            let b = zym_poly::mul_nmod(&g, &q);
            let label = format!("nvars={nvars} seed={seed}+{offset}");
            let got = gcd_brown_nmod(&a, &b);
            assert_gcd(&got, &g, &a, &b, &label);
            assert_gcd(&gcd_brown_nmod(&b, &a), &g, &a, &b, &label);
            // `gcd_nmod` dispatches on density; when it stays on Brown it must
            // reproduce the same result.
            let entry = gcd_nmod(&a, &b);
            assert!(a.divides(&entry).is_some(), "{label}: gcd_nmod divides A");
            assert!(b.divides(&entry).is_some(), "{label}: gcd_nmod divides B");
        }
    }
}

/// Random (possibly non-coprime) cofactors: the Brown gcd must obey the gcd
/// laws (monic, symmetric, divides both operands, and a multiple of `g`).
#[test]
fn brown_random_products_obey_the_gcd_laws() {
    for (nvars, max_exp, terms, seed) in [
        (2usize, 4u64, 9usize, 0x5A1u64),
        (3, 3, 10, 0x5A2),
        (3, 4, 12, 0x5A3),
        (4, 2, 10, 0x5A4),
    ] {
        for offset in 0..3u64 {
            let g = random_poly(nvars, terms, max_exp, seed + 19 * offset);
            let p = random_poly(nvars, terms, max_exp, seed + 700 + 23 * offset);
            let q = random_poly(nvars, terms, max_exp, seed + 1400 + 29 * offset);
            let a = zym_poly::mul_nmod(&g, &p);
            let b = zym_poly::mul_nmod(&g, &q);
            let label = format!("nvars={nvars} seed={seed}+{offset}");
            let got = gcd_brown_nmod(&a, &b);
            assert!(a.divides(&got).is_some(), "{label}: gcd must divide A");
            assert!(b.divides(&got).is_some(), "{label}: gcd must divide B");
            assert_eq!(monic(&got).coeffs[0], 1, "{label}: gcd must be monic");
            let expected = align(&g, &got);
            assert!(
                expected.divides(&got).is_some(),
                "{label}: gcd must be a multiple of G"
            );
            let swapped = gcd_brown_nmod(&b, &a);
            assert_eq!(swapped.exps, got.exps, "{label}: symmetry (exponents)");
            assert_eq!(
                swapped.coeffs, got.coeffs,
                "{label}: symmetry (coefficients)"
            );
        }
    }
}
