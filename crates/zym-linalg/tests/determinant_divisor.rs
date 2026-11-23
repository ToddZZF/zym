//! Differential tests for the determinant path: the Dixon-divisor variant must
//! agree with the plain multi-modular implementation.

use zym_core::{BigArena, Coeff8};
use zym_linalg::DenseMatrix;
use zym_linalg::{det, det_modular_59};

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

fn random_matrix(n: usize, seed: u64, singular: bool) -> DenseMatrix {
    let mut rng = Lcg::new(seed);
    let mut m = DenseMatrix::zeros(n, n);
    for i in 0..n {
        for j in 0..n {
            let v = rng.below(101) as i64 - 50;
            m.set(i, j, Coeff8::from_small_int_const(v));
        }
        m.set(i, i, Coeff8::from_small_int_const(10_000 + i as i64));
    }
    if singular && n >= 2 {
        // Make row 1 equal to row 0 so the determinant is zero.
        for j in 0..n {
            m.set(1, j, m.get(0, j));
        }
    }
    m
}

#[test]
fn divisor_path_matches_plain_modular_determinant() {
    let big = BigArena::new();
    for &n in &[60usize, 64, 72] {
        let m = random_matrix(n, 0xD1 + n as u64, false);
        let with_divisor = det(&m, &big);
        let plain = det_modular_59(&m, &big);
        assert!(
            with_divisor.content_eq(plain, &big),
            "n={n}: divisor determinant differs from the plain modular path"
        );
        assert!(!with_divisor.is_zero(&big));
    }
}

#[test]
fn divisor_path_detects_singular_systems() {
    let big = BigArena::new();
    let m = random_matrix(64, 0xE2, true);
    assert!(det(&m, &big).is_zero(&big));
    assert!(det_modular_59(&m, &big).is_zero(&big));
}

#[test]
fn divisor_path_handles_unit_determinants() {
    // A unimodular integer matrix: the Dixon denominator is small, so the
    // divisor heuristic must fall back cleanly without changing the result.
    let big = BigArena::new();
    let n = 64usize;
    let mut m = DenseMatrix::zeros(n, n);
    for i in 0..n {
        m.set(i, i, Coeff8::ONE);
        if i + 1 < n {
            m.set(i, i + 1, Coeff8::ONE);
        }
    }
    let d = det(&m, &big);
    assert!(d.content_eq(Coeff8::ONE, &big));
}
