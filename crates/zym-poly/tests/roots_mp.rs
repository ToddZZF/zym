//! High-precision root-finder accuracy tests.

use std::cmp::Ordering;
use std::time::Instant;

use zym_core::mp::{BigComplex, BigFloat};
use zym_core::{Arena, ExprId};
use zym_poly::{
    numerical_roots_mp, numerical_roots_mp_coeffs, MPoly, MPolyCtx, Ordering as MonoOrder,
};

fn bf(s: &str, prec: u32) -> BigFloat {
    BigFloat::parse_decimal(s, prec).expect("decimal literal")
}

fn real(s: &str, prec: u32) -> BigComplex {
    BigComplex::from_real(bf(s, prec))
}

fn cx(re: &str, im: &str, prec: u32) -> BigComplex {
    BigComplex::new(bf(re, prec), bf(im, prec))
}

fn assert_close(z: &BigComplex, re: &str, im: &str, tol: &str, prec: u32) {
    let tr = bf(re, prec);
    let ti = bf(im, prec);
    let tol = bf(tol, prec);
    let dr = z.re.sub(&tr, prec).abs();
    let di = z.im.sub(&ti, prec).abs();
    assert!(
        dr.cmp(&tol) != Ordering::Greater && di.cmp(&tol) != Ordering::Greater,
        "root ({}, {}) expected ({re}, {im}) err=({}, {})",
        z.re.to_decimal_string(20),
        z.im.to_decimal_string(20),
        dr.to_decimal_string(10),
        di.to_decimal_string(10)
    );
}

/// Relative-error comparison for stiff roots of very different magnitudes.
fn assert_rel(z: &BigComplex, re: &str, tol: &BigFloat, prec: u32) {
    let tr = bf(re, prec);
    let dr = z.re.sub(&tr, prec).abs().div(&tr.abs(), prec);
    let di = z.im.abs().div(&tr.abs(), prec);
    assert!(
        dr.cmp(tol) != Ordering::Greater && di.cmp(tol) != Ordering::Greater,
        "root ({}, {}) expected {re}, rel=({}, {})",
        z.re.to_decimal_string(20),
        z.im.to_decimal_string(20),
        dr.to_decimal_string(8),
        di.to_decimal_string(8)
    );
}

fn conv_mul(a: &[i128], b: &[i128]) -> Vec<i128> {
    let mut out = vec![0i128; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

fn desc_from_asc(asc: &[i128], prec: u32) -> Vec<BigComplex> {
    asc.iter()
        .rev()
        .map(|&c| real(&c.to_string(), prec))
        .collect()
}

#[test]
fn stiff_three_decade_circuit() {
    let prec = 136; // 40 decimal digits
    let tol = bf("1e-38", prec);
    // (s + 10^2)(s + 10^6)(s + 10^10), ascending coefficients.
    let p = conv_mul(&conv_mul(&[100, 1], &[1_000_000, 1]), &[10_000_000_000, 1]);
    let coeffs = desc_from_asc(&p, prec);
    let started = Instant::now();
    let roots = numerical_roots_mp_coeffs(&coeffs, prec, 800, true).unwrap();
    eprintln!("stiff 3-decade roots: {:?}", started.elapsed());
    assert_eq!(roots.len(), 3);
    assert_rel(&roots[0], "-10000000000", &tol, prec);
    assert_rel(&roots[1], "-1000000", &tol, prec);
    assert_rel(&roots[2], "-100", &tol, prec);
}

#[test]
fn fourth_order_active_filter() {
    let prec = 136;
    let tol = bf("1e-38", prec);
    // Poles at -RC decades: R = 1e5, C = 1e-12 -> 1/(RC) = 1e7.
    let poles: [i128; 4] = [-10_000_000, -1_000_000, -100_000, -10_000];
    let mut p: Vec<i128> = vec![1];
    for &pole in poles.iter() {
        p = conv_mul(&[-pole, 1], &p);
    }
    let coeffs = desc_from_asc(&p, prec);
    let started = Instant::now();
    let roots = numerical_roots_mp_coeffs(&coeffs, prec, 800, true).unwrap();
    eprintln!("4th-order filter roots: {:?}", started.elapsed());
    assert_eq!(roots.len(), 4);
    let mut expected = poles;
    expected.sort();
    for (r, e) in roots.iter().zip(expected.iter()) {
        assert_rel(r, &e.to_string(), &tol, prec);
    }
}

#[test]
fn wilkinson_degree_twelve() {
    let prec = 170; // 50 digits
    let tol = bf("1e-40", prec);
    let mut p: Vec<i128> = vec![1];
    for k in 1..=12i128 {
        p = conv_mul(&[-k, 1], &p);
    }
    let coeffs = desc_from_asc(&p, prec);
    let started = Instant::now();
    let roots = numerical_roots_mp_coeffs(&coeffs, prec, 1000, true).unwrap();
    eprintln!("Wilkinson-12 roots: {:?}", started.elapsed());
    assert_eq!(roots.len(), 12);
    for (i, r) in roots.iter().enumerate() {
        assert_close(r, &(i + 1).to_string(), "0", "1e-40", prec);
        let _ = &tol;
    }
}

#[test]
fn multiple_and_zero_roots() {
    let prec = 136;
    // s^2 (s + 3)^2 (s^2 + 2s + 5)
    let asc = [0i128, 0, 45, 48, 26, 8, 1];
    let coeffs = desc_from_asc(&asc, prec);
    let started = Instant::now();
    let roots = numerical_roots_mp_coeffs(&coeffs, prec, 1200, true).unwrap();
    eprintln!("multiple-root polynomial: {:?}", started.elapsed());
    assert_eq!(roots.len(), 6);
    assert_close(&roots[0], "-3", "0", "1e-35", prec);
    assert_close(&roots[1], "-3", "0", "1e-35", prec);
    assert_close(&roots[2], "0", "0", "1e-35", prec);
    assert_close(&roots[3], "0", "0", "1e-35", prec);
    assert_close(&roots[4], "-1", "-2", "1e-35", prec);
    assert_close(&roots[5], "-1", "2", "1e-35", prec);
}

#[test]
fn complex_coefficient_quadratic() {
    let prec = 136;
    let one = real("1", prec);
    let b = cx("2", "-2.5", prec); // -(r1 + r2)
    let c = cx("-4", "-5.5", prec); // r1 * r2
    let coeffs = vec![one, b, c];
    let roots = numerical_roots_mp_coeffs(&coeffs, prec, 800, true).unwrap();
    assert_eq!(roots.len(), 2);
    // Sorted by (re, im).
    assert_close(&roots[0], "-3", "0.5", "1e-38", prec);
    assert_close(&roots[1], "1", "2", "1e-38", prec);
}

fn build_poly_dag(arena: &Arena, coeffs_asc: &[i128]) -> (MPoly, ExprId) {
    let x = arena.intern_sym(zym_core::RegionKind::Base, arena.symbol("x"));
    let terms: Vec<ExprId> = coeffs_asc
        .iter()
        .enumerate()
        .filter(|(_, &c)| c != 0)
        .map(|(e, &c)| {
            let ce = arena.int(zym_core::RegionKind::Base, c as i64);
            match e {
                0 => ce,
                1 => arena.mul(zym_core::RegionKind::Base, &[ce, x]),
                _ => arena.mul(
                    zym_core::RegionKind::Base,
                    &[
                        ce,
                        arena.pow(
                            zym_core::RegionKind::Base,
                            x,
                            arena.int(zym_core::RegionKind::Base, e as i64),
                        ),
                    ],
                ),
            }
        })
        .collect();
    let expr = arena.add(zym_core::RegionKind::Base, &terms);
    let p = MPoly::from_dag(arena, expr, &[x], MonoOrder::Lex).unwrap();
    (p, x)
}

#[test]
fn numerical_roots_mp_from_dag() {
    let prec = 136;
    let arena = Arena::new(4);
    let (p, _x) = build_poly_dag(&arena, &[0, 0, 45, 48, 26, 8, 1]);
    let roots = numerical_roots_mp(&p, 0, &arena, prec).unwrap();
    assert_eq!(roots.len(), 6);
    assert_close(&roots[0], "-3", "0", "1e-33", prec);
    assert_close(&roots[1], "-3", "0", "1e-33", prec);
    assert_close(&roots[2], "0", "0", "1e-33", prec);
    assert_close(&roots[3], "0", "0", "1e-33", prec);
    let _ = MPolyCtx::new(1, MonoOrder::Lex);
}
