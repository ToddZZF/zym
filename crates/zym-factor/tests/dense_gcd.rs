//! Regression tests for the flat dense two-variable Brown kernel and the
//! dense three-variable evaluation path.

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

fn ctx(nvars: usize) -> MPolyCtx {
    MPolyCtx::new(nvars, Ordering::DegRevLex)
}

fn poly(nvars: usize, terms: &[(&[u64], i64)]) -> NmodMPoly {
    let c = ctx(nvars);
    let m = Nmod::new(P);
    let mut p = NmodMPoly::new(c.clone(), m);
    for (e, k) in terms {
        p.push_term(&c.pack(e), (*k).rem_euclid(P as i64) as u64);
    }
    p.normalize();
    p
}

fn random_poly(nvars: usize, terms: usize, max_exp: u64, seed: u64, nonzero_lc: bool) -> NmodMPoly {
    let c = ctx(nvars);
    let m = Nmod::new(P);
    let mut rng = Lcg::new(seed);
    let mut p = NmodMPoly::new(c.clone(), m);
    let mut seen: Vec<Vec<u64>> = Vec::new();
    let mut guard = 0usize;
    while p.len() < terms && guard < terms * 100 {
        guard += 1;
        let e: Vec<u64> = (0..nvars).map(|_| rng.below(max_exp + 1)).collect();
        if seen.contains(&e) {
            continue;
        }
        seen.push(e.clone());
        let k = (rng.below(200) + 1) as i64;
        p.push_term(&c.pack(&e), k as u64);
    }
    p.normalize();
    if nonzero_lc && p.is_empty() {
        p.push_term(&c.pack(&vec![0u64; nvars]), 1);
    }
    p
}

fn assert_same_monic(a: &NmodMPoly, b: &NmodMPoly, label: &str) {
    assert_eq!(a.exps, b.exps, "{label}: exponents");
    assert_eq!(a.coeffs, b.coeffs, "{label}: coefficients");
    for i in 1..a.len() {
        assert!(
            zym_poly::monomial_cmp(&a.ctx, a.exps_of(i - 1), a.exps_of(i)).is_gt(),
            "{label}: not strictly descending"
        );
    }
}

#[test]
fn dense_gcd_matches_known_two_variable_gcd() {
    // Non-monic G with a full support in both variables.
    let g = poly(
        2,
        &[
            (&[2, 1], 3),
            (&[1, 1], 5),
            (&[0, 1], 7),
            (&[1, 0], 2),
            (&[0, 0], 11),
        ],
    );
    let p = poly(2, &[(&[2, 0], 2), (&[0, 2], 3), (&[1, 1], 4), (&[0, 0], 5)]);
    let q = poly(
        2,
        &[(&[2, 1], 5), (&[1, 0], 7), (&[0, 2], 11), (&[0, 0], 13)],
    );
    let a = zym_poly::mul_johnson_nmod(&g, &p);
    let b = zym_poly::mul_johnson_nmod(&g, &q);

    let got = gcd_brown_nmod(&a, &b);
    assert!(a.divides(&got).is_some(), "gcd must divide A");
    assert!(b.divides(&got).is_some(), "gcd must divide B");
    assert!(got.divides(&g).is_some(), "G must divide the gcd");
    assert_same_monic(&got, &monic(&g), "two-variable dense gcd");
}

#[test]
fn dense_gcd_matches_known_three_variable_gcd() {
    let g = poly(
        3,
        &[
            (&[2, 1, 0], 1),
            (&[0, 2, 1], 1),
            (&[1, 0, 2], 1),
            (&[1, 1, 1], 1),
            (&[1, 0, 0], 1),
            (&[0, 1, 0], 1),
            (&[0, 0, 1], 1),
            (&[0, 0, 0], 1),
        ],
    );
    let p = poly(
        3,
        &[
            (&[2, 0, 1], 1),
            (&[1, 2, 0], 1),
            (&[0, 0, 2], 1),
            (&[1, 1, 0], 1),
            (&[0, 0, 0], 3),
        ],
    );
    let q = poly(
        3,
        &[
            (&[1, 2, 0], 1),
            (&[0, 1, 2], 1),
            (&[1, 0, 1], 1),
            (&[0, 1, 0], 1),
            (&[0, 0, 0], 5),
        ],
    );
    let a = zym_poly::mul_nmod(&g, &p);
    let b = zym_poly::mul_nmod(&g, &q);
    let got = gcd_nmod(&a, &b);
    assert!(a.divides(&got).is_some());
    assert!(b.divides(&got).is_some());
    assert_same_monic(&got, &monic(&g), "three-variable dense gcd");
}

#[test]
fn dense_gcd_survives_unlucky_leading_coefficients() {
    // G = (x - 2) * y + 1: the main-variable leading coefficient x - 2
    // vanishes at alpha = 2, so the first evaluation point must be skipped.
    let g = poly(2, &[(&[1, 1], 1), (&[0, 1], (P - 2) as i64), (&[0, 0], 1)]);
    let p = poly(2, &[(&[2, 0], 3), (&[1, 1], 5), (&[0, 0], 7)]);
    let q = poly(2, &[(&[1, 0], 11), (&[0, 2], 13), (&[0, 0], 17)]);
    let a = zym_poly::mul_johnson_nmod(&g, &p);
    let b = zym_poly::mul_johnson_nmod(&g, &q);
    let got = gcd_brown_nmod(&a, &b);
    assert!(a.divides(&got).is_some());
    assert!(b.divides(&got).is_some());
    assert_same_monic(&got, &monic(&g), "unlucky leading coefficient");
}

#[test]
fn dense_gcd_handles_degree_drops_and_univariate_inputs() {
    // Univariate inputs (within a two-variable context) are the window's
    // degenerate case: the gcd must ignore the missing variable.
    let g = poly(2, &[(&[2, 0], 3), (&[1, 0], 5), (&[0, 0], 7)]);
    let p = poly(2, &[(&[0, 2], 2), (&[0, 1], 3), (&[0, 0], 1)]);
    let q = poly(2, &[(&[0, 1], 5), (&[0, 0], 9)]);
    let a = zym_poly::mul_johnson_nmod(&g, &p);
    let b = zym_poly::mul_johnson_nmod(&g, &q);
    let got = gcd_brown_nmod(&a, &b);
    assert!(a.divides(&got).is_some());
    assert!(b.divides(&got).is_some());
    assert_same_monic(&got, &monic(&g), "univariate degeneracy");

    // A constant operand forces the gcd to be a unit.
    let one = poly(2, &[(&[0, 0], 4)]);
    let got = gcd_brown_nmod(&a, &one);
    assert_eq!(got.len(), 1);
    assert_eq!(got.coeffs[0], 1);
}

#[test]
fn dense_gcd_random_products_agree_with_zippel() {
    for (nvars, max_exp, terms, seed) in [
        (2usize, 4u64, 9usize, 0xD1u64),
        (2, 6, 14, 0xD2),
        (3, 3, 12, 0xD3),
        (3, 4, 16, 0xD4),
        (4, 2, 12, 0xD5),
    ] {
        for offset in 0..4u64 {
            let g = random_poly(nvars, terms, max_exp, seed + 31 * offset, true);
            let p = random_poly(nvars, terms, max_exp, seed + 1000 + 17 * offset, true);
            let q = random_poly(nvars, terms, max_exp, seed + 2000 + 19 * offset, true);
            let a = zym_poly::mul_nmod(&g, &p);
            let b = zym_poly::mul_nmod(&g, &q);
            let dense = gcd_brown_nmod(&a, &b);
            let zippel = gcd_zippel_nmod(&a, &b);
            assert!(a.divides(&dense).is_some());
            assert!(b.divides(&dense).is_some());
            assert_same_monic(
                &dense,
                &monic(&g),
                &format!("nvars={nvars} seed={} dense vs G", seed + offset),
            );
            assert_same_monic(
                &dense,
                &zippel,
                &format!("nvars={nvars} seed={} dense vs zippel", seed + offset),
            );
        }
    }
}
