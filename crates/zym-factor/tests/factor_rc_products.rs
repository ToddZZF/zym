//! Regression: RC-product denominators extracted from the circuit transfer
//! tests factor exactly through per-variable content splitting.
//!
//! These polynomials are products of `R_i*C_i*s + 1` stages (or a decoupled
//! stage times a coupled cluster). Before the content pre-split the
//! multivariate Hensel path could not find a usable evaluation point for
//! them and gave up, so the symbolic root objects stayed unreadable.

use zym_core::{Arena, Coeff8, RegionKind};
use zym_factor::{factor_multivariate_z, Factorization};
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::MPoly;
use zym_poly::{add_polys, mul_johnson, Ordering};

const B: RegionKind = RegionKind::Base;
const NVARS: usize = 9;

// Variable indices.
const R1: usize = 0;
const C1: usize = 1;
const R2: usize = 2;
const C2: usize = 3;
const R3: usize = 4;
const C3: usize = 5;
const R4: usize = 6;
const C4: usize = 7;
const S: usize = 8;

fn ctx() -> MPolyCtx {
    MPolyCtx::new(NVARS, Ordering::Lex)
}

/// One term with the given `(variable, exponent)` pairs.
fn term(arena: &Arena, factors: &[(usize, u64)], coeff: i128) -> MPoly {
    let ctx = ctx();
    let mut exps = vec![0u64; NVARS];
    for &(var, exp) in factors {
        exps[var] += exp;
    }
    let mut p = MPoly::new(ctx.clone());
    p.push_term(
        &ctx.pack(&exps),
        Coeff8::from_i128(coeff, &arena.big_for(B)),
    );
    p.normalize(arena);
    p
}

fn sum(arena: &Arena, terms: &[MPoly]) -> MPoly {
    let mut acc = MPoly::zero(&ctx());
    for term in terms {
        acc = add_polys(&acc, term, arena);
    }
    acc.normalize(arena);
    acc
}

fn product(arena: &Arena, factors: &[MPoly]) -> MPoly {
    let mut acc = MPoly::one(&ctx());
    for factor in factors {
        acc = mul_johnson(&acc, factor, arena);
    }
    acc.normalize(arena);
    acc
}

/// `R*C*s + 1`.
fn rc_stage(arena: &Arena, r: usize, c: usize) -> MPoly {
    sum(
        arena,
        &[
            term(arena, &[(r, 1), (c, 1), (S, 1)], 1),
            term(arena, &[], 1),
        ],
    )
}

/// Factors are primitive with a positive leading coefficient; compare a
/// normalized copy so builder order does not matter.
fn normalized(poly: &MPoly, arena: &Arena) -> MPoly {
    zym_factor::zpoly::primitive_positive(poly, arena)
}

fn assert_contains_factor(fac: &Factorization, expected: &MPoly, arena: &Arena, what: &str) {
    let expected = normalized(expected, arena);
    assert!(
        fac.factors
            .iter()
            .any(|(factor, _)| normalized(factor, arena) == expected),
        "{what}: expected factor missing from {:?}",
        fac.factors
            .iter()
            .map(|(f, m)| (f.len(), *m))
            .collect::<Vec<_>>()
    );
}

fn reconstructs(fac: &Factorization, input: &MPoly, arena: &Arena) -> bool {
    let mut rebuilt = fac.reconstruct(arena);
    let mut target = input.clone();
    rebuilt.normalize(arena);
    target.normalize(arena);
    rebuilt == target
}

#[test]
fn two_stage_rc_product_factors_into_two_linears() {
    let arena = Arena::new(4);
    let first = rc_stage(&arena, R1, C1);
    let second = rc_stage(&arena, R2, C2);
    let input = product(&arena, &[first.clone(), second.clone()]);

    let fac = factor_multivariate_z(&input, &arena);
    assert_eq!(fac.factors.len(), 2, "expected two linear stages");
    assert!(reconstructs(&fac, &input, &arena), "reconstruction failed");
    assert_contains_factor(&fac, &first, &arena, "first stage");
    assert_contains_factor(&fac, &second, &arena, "second stage");
}

#[test]
fn three_stage_rc_product_factors_into_three_linears() {
    let arena = Arena::new(4);
    let stages: Vec<MPoly> = [(R1, C1), (R2, C2), (R3, C3)]
        .into_iter()
        .map(|(r, c)| rc_stage(&arena, r, c))
        .collect();
    let input = product(&arena, &stages);

    let fac = factor_multivariate_z(&input, &arena);
    assert_eq!(fac.factors.len(), 3, "expected three linear stages");
    assert!(reconstructs(&fac, &input, &arena), "reconstruction failed");
    for (index, stage) in stages.iter().enumerate() {
        assert_contains_factor(&fac, stage, &arena, &format!("stage {index}"));
    }
}

/// The mixed cubic from `tests/transfer.rs`: one decoupled section times a
/// coupled quadratic cluster.
#[test]
fn mixed_cubic_splits_into_exact_and_coupled_quadratic() {
    let arena = Arena::new(4);
    let linear = rc_stage(&arena, R4, C4);
    let quadratic = sum(
        &arena,
        &[
            term(&arena, &[(C1, 1), (C2, 1), (R2, 1), (R3, 1), (S, 2)], 1),
            term(&arena, &[(C1, 1), (R2, 1), (S, 1)], 1),
            term(&arena, &[(C1, 1), (R3, 1), (S, 1)], 1),
            term(&arena, &[(C2, 1), (R2, 1), (S, 1)], 1),
            term(&arena, &[], 1),
        ],
    );
    let input = product(&arena, &[linear.clone(), quadratic.clone()]);

    let fac = factor_multivariate_z(&input, &arena);
    assert_eq!(fac.factors.len(), 2, "expected linear * coupled quadratic");
    assert!(reconstructs(&fac, &input, &arena), "reconstruction failed");
    assert_contains_factor(&fac, &linear, &arena, "exact pole factor");
    assert_contains_factor(&fac, &quadratic, &arena, "coupled quadratic");
}

/// The quartic from `tests/transfer.rs`: one decoupled section times a
/// coupled cubic cluster.
#[test]
fn quartic_splits_into_exact_and_coupled_cubic() {
    let arena = Arena::new(4);
    let linear = rc_stage(&arena, R4, C4);
    let cubic = sum(
        &arena,
        &[
            term(
                &arena,
                &[(C1, 1), (C2, 1), (C3, 1), (R1, 1), (R2, 1), (R3, 1), (S, 3)],
                1,
            ),
            term(&arena, &[(C1, 1), (C2, 1), (R2, 1), (R3, 1), (S, 2)], 1),
            term(&arena, &[(C1, 1), (C3, 1), (R1, 1), (R2, 1), (S, 2)], 1),
            term(&arena, &[(C1, 1), (C3, 1), (R1, 1), (R3, 1), (S, 2)], 1),
            term(&arena, &[(C2, 1), (C3, 1), (R1, 1), (R2, 1), (S, 2)], 1),
            term(&arena, &[(C2, 1), (C3, 1), (R2, 1), (R3, 1), (S, 2)], 1),
            term(&arena, &[(C1, 1), (R2, 1), (S, 1)], 1),
            term(&arena, &[(C1, 1), (R3, 1), (S, 1)], 1),
            term(&arena, &[(C2, 1), (R2, 1), (S, 1)], 1),
            term(&arena, &[(C3, 1), (R1, 1), (S, 1)], 1),
            term(&arena, &[(C3, 1), (R2, 1), (S, 1)], 1),
            term(&arena, &[(C3, 1), (R3, 1), (S, 1)], 1),
            term(&arena, &[], 1),
        ],
    );
    let input = product(&arena, &[linear.clone(), cubic.clone()]);

    let fac = factor_multivariate_z(&input, &arena);
    assert_eq!(fac.factors.len(), 2, "expected linear * coupled cubic");
    assert!(reconstructs(&fac, &input, &arena), "reconstruction failed");
    assert_contains_factor(&fac, &linear, &arena, "exact pole factor");
    assert_contains_factor(&fac, &cubic, &arena, "coupled cubic");
}

/// A coupled RLC denominator (`L*C*s^2 + R*C*s + 1`, with symbolic `L`, `R`,
/// `C`) is irreducible over the parameter ring: factorization must return it
/// unchanged and reconstruct it exactly.
#[test]
fn coupled_rlc_quadratic_stays_irreducible() {
    let arena = Arena::new(4);
    let input = sum(
        &arena,
        &[
            term(&arena, &[(R1, 1), (C1, 1), (S, 2)], 1),
            term(&arena, &[(R2, 1), (C2, 1), (S, 1)], 1),
            term(&arena, &[], 1),
        ],
    );

    let fac = factor_multivariate_z(&input, &arena);
    assert_eq!(fac.factors.len(), 1, "expected one irreducible quadratic");
    assert!(reconstructs(&fac, &input, &arena), "reconstruction failed");
    assert_contains_factor(&fac, &input, &arena, "RLC quadratic");
}

/// Regression for the measured 31x cliff: the two-stage RC product used to
/// fall into multivariate Hensel (~4 ms on wasm) while the three-stage shape
/// took ~0.13 ms. The exact quadratic-discriminant split now runs before the
/// modular route, so the two-stage shape must stay in the same order of
/// magnitude as its three-stage sibling. The bound is deliberately generous
/// (debug builds are much slower than release/wasm) and only catches a return
/// to the old Hensel cliff.
#[test]
fn two_stage_rc_factor_is_not_slower_than_the_three_stage_shape() {
    use std::hint::black_box;
    use std::time::{Duration, Instant};

    let arena = Arena::new(4);
    let two = product(
        &arena,
        &[rc_stage(&arena, R1, C1), rc_stage(&arena, R2, C2)],
    );
    let three = product(
        &arena,
        &[
            rc_stage(&arena, R1, C1),
            rc_stage(&arena, R2, C2),
            rc_stage(&arena, R3, C3),
        ],
    );
    // Warm both paths.
    black_box(factor_multivariate_z(&two, &arena));
    black_box(factor_multivariate_z(&three, &arena));

    let time = |poly: &MPoly| {
        let start = Instant::now();
        for _ in 0..10 {
            black_box(factor_multivariate_z(poly, &arena));
        }
        start.elapsed() / 10
    };
    let two_time = time(&two);
    let three_time = time(&three);
    assert!(
        two_time < Duration::from_millis(500),
        "two-stage RC factor took {two_time:?}; the old Hensel cliff is back"
    );
    assert!(
        two_time < three_time * 25 + Duration::from_millis(20),
        "two-stage RC factor ({two_time:?}) is far slower than three-stage ({three_time:?})"
    );
}
