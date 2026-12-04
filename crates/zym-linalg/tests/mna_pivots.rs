//! Sparse-LU zero-pivot handling and high-degree MNA reconstruction.
//!
//! These tests pin down three behaviours that used to be implicit:
//! * a static elimination slot that hits a zero pivot must make `solve_mod`
//!   return `None` (never a bogus solution);
//! * the MNA pipeline must retry with a shifted evaluation base when one
//!   frequency point hits such a pivot, and still return the exact transfer
//!   function;
//! * a system whose determinant is identically zero must fail cleanly rather
//!   than emit a wrong result.

use std::collections::BTreeSet;

use zym_core::{Arena, BigArena, Coeff8};
use zym_linalg::{
    compile_sparse_lu, solve_transfer_function, solve_transfer_function_with_report, MnaError,
    MnaSystem, SPoly, SparseSolveScratch,
};
use zym_poly::mpoly::MPoly;

fn spoly(big: &BigArena, terms: &[(u32, i64)]) -> SPoly {
    SPoly::from_terms(
        terms
            .iter()
            .map(|&(d, c)| (d, Coeff8::from_small_int_const(c)))
            .collect(),
        big,
    )
}

/// `(degree, coefficient)` pairs in the polynomial's (descending) term order.
fn unpack(p: &MPoly, big: &BigArena) -> Vec<(u64, String)> {
    (0..p.len())
        .map(|i| {
            (
                p.ctx.unpack_vec(p.exps_of(i))[0],
                p.coeffs[i].to_string_value(big),
            )
        })
        .collect()
}

fn poly_s(deg: u32, c: i64) -> SPoly {
    SPoly::monomial(deg, c)
}

#[test]
fn solve_mod_reports_zero_pivot() {
    // [[0, 1], [1, 1]] has a zero (0,0) pivot; a direct replay must fail.
    let pattern: Vec<BTreeSet<usize>> = vec![
        [0usize, 1].into_iter().collect(),
        [0, 1].into_iter().collect(),
    ];
    let plan = compile_sparse_lu(&pattern, &[0, 1], &[0, 1]).expect("plan");
    let m = [[0u64, 1], [1, 1]];
    assert!(plan.solve_mod(|r, c| m[r][c], &[1, 0], 101).is_none());
}

#[test]
fn solve_mod_matches_dense_solution_and_scratch_reuse() {
    // [[2, 1], [1, 2]] x = [3, 3]  =>  x = [1, 1], det = 3.
    let pattern: Vec<BTreeSet<usize>> = vec![
        [0usize, 1].into_iter().collect(),
        [0, 1].into_iter().collect(),
    ];
    let plan = compile_sparse_lu(&pattern, &[0, 1], &[0, 1]).expect("plan");
    let m = [[2u64, 1], [1, 2]];
    let mut scratch = SparseSolveScratch::new(2);
    for _ in 0..3 {
        plan.solve_mod_into(|r, c| m[r][c], &[3, 3], 101, &mut scratch)
            .expect("non-singular");
        assert_eq!(scratch.x, vec![1, 1]);
        assert_eq!(scratch.det, 3);
    }
}

/// `s = 2` makes the (0,0) slot `s - 2` vanish. The point set starts at
/// `shift * omega^0 = 2`, so the first attempt hits the zero pivot and the
/// solver must retry with another shift instead of producing a wrong result.
#[test]
fn mna_retries_after_frequency_point_zero_pivot() {
    let arena = Arena::new(64);
    let big = &arena.base_big;
    let entries = vec![
        (0, 0, spoly(big, &[(0, -2), (1, 1)])), // s - 2
        (0, 1, SPoly::constant(1)),
        (1, 0, SPoly::constant(1)),
        (1, 1, spoly(big, &[(0, -3), (1, 1)])), // s - 3
    ];
    let j = vec![SPoly::constant(1), SPoly::zero()];
    let sys = MnaSystem::from_entries(2, entries, j, big);
    let tf = solve_transfer_function(&sys, 0, &arena).expect("transfer function");
    // det = s^2 - 5s + 5, V0 = (s - 3) / det.
    assert_eq!(
        unpack(&tf.den, big),
        vec![
            (2, "1".to_string()),
            (1, "-5".to_string()),
            (0, "5".to_string())
        ]
    );
    assert_eq!(
        unpack(&tf.num, big),
        vec![(1, "1".to_string()), (0, "-3".to_string())]
    );
    let report = solve_transfer_function_with_report(&sys, 0, &arena).expect("report");
    assert!(report.fft_len >= 4);
}

/// A determinant that is identically zero can never verify. The guarded path upgrades
/// the diagnosis from the generic `VerificationFailed` to the precise
/// `StructurallySingular`: every prime (and every frequency shift) hits a zero
/// pivot, so no exact ratio exists.
#[test]
fn mna_structurally_singular_fails_cleanly() {
    let arena = Arena::new(64);
    let big = &arena.base_big;
    let entries = vec![
        (0, 0, poly_s(1, 1)),
        (0, 1, poly_s(1, 1)),
        (1, 0, poly_s(1, 1)),
        (1, 1, poly_s(1, 1)),
    ];
    let j = vec![SPoly::constant(1), SPoly::zero()];
    let sys = MnaSystem::from_entries(2, entries, j, big);
    assert_eq!(
        solve_transfer_function(&sys, 0, &arena).err(),
        Some(MnaError::StructurallySingular)
    );
}

/// Degree 200 forces `b = 256` and used to overflow the default 8-bit guarded
/// monomial field when the reconstructed numerator/denominator were converted
/// to `MPoly` for the gcd/cancellation step.
#[test]
fn mna_high_degree_reconstruction() {
    let arena = Arena::new(64);
    let big = &arena.base_big;
    let mut diag = poly_s(200, 1);
    diag = diag.add(&SPoly::constant(1), big); // s^200 + 1
    let entries = vec![
        (0, 0, diag),
        (0, 1, SPoly::constant(1)),
        (1, 0, SPoly::constant(1)),
        (1, 1, SPoly::constant(1)),
    ];
    let j = vec![SPoly::constant(1), SPoly::zero()];
    let sys = MnaSystem::from_entries(2, entries, j, big);
    let report = solve_transfer_function_with_report(&sys, 0, &arena).expect("high-degree MNA");
    assert_eq!(report.fft_len, 256);
    // det = s^200, V0 = 1 / s^200.
    assert_eq!(
        unpack(&report.transfer.den, big),
        vec![(200, "1".to_string())]
    );
    assert_eq!(
        unpack(&report.transfer.num, big),
        vec![(0, "1".to_string())]
    );
    assert_eq!(report.transfer.num.coeffs[0].to_i64(big), Some(1));
}
