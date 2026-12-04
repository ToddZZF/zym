//! pivot-guarded sparse Bareiss, bounded singularity branching and
//! adversarial `SparseLuPlan` singularity recovery.

use std::time::Instant;

use zym_core::{Arena, ExprId, RegionKind};
use zym_linalg::{
    solve_transfer_function_with_report, sym_solve, BranchConfig, BranchOutcome, LinalgError,
    MnaError, MnaSystem, SPoly, SymMatrix, TransferFunction,
};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn add(arena: &Arena, terms: &[ExprId]) -> ExprId {
    arena.add(B, terms)
}

fn mul(arena: &Arena, terms: &[ExprId]) -> ExprId {
    arena.mul(B, terms)
}

fn neg(arena: &Arena, x: ExprId) -> ExprId {
    arena.neg(B, x)
}

fn sub(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    arena.sub(B, a, b)
}

fn is_zero(arena: &Arena, x: ExprId) -> bool {
    if x == ExprId::ZERO {
        return true;
    }
    zym_linalg::is_zero_rational_expr(arena, x)
}

fn contains_factor_up_to_sign(arena: &Arena, list: &[ExprId], target: ExprId) -> bool {
    list.iter()
        .any(|&g| is_zero(arena, sub(arena, g, target)) || is_zero(arena, add(arena, &[g, target])))
}

/// `[[1, gm*R_L], [1, 1]] x = [0, Vin]` is the positive-feedback amplifier
/// whose determinant is `1 - gm*R_L`.
fn amplifier(arena: &Arena) -> (SymMatrix, Vec<ExprId>) {
    let gm = sym(arena, "gm");
    let rl = sym(arena, "R_L");
    let vin = sym(arena, "Vin");
    let a = SymMatrix::new(
        2,
        2,
        vec![ExprId::ONE, mul(arena, &[gm, rl]), ExprId::ONE, ExprId::ONE],
    );
    (a, vec![ExprId::ZERO, vin])
}

#[test]
fn guarded_amplifier_reports_pivot_condition() {
    let arena = Arena::new(2);
    let (a, b) = amplifier(&arena);
    let guarded = a
        .solve_guarded(&arena, &b)
        .expect("guarded solve")
        .expect("generic solution");
    assert_eq!(guarded.solution.len(), 2);
    assert_eq!(guarded.non_degeneracy.len(), 1);
    let gm = sym(&arena, "gm");
    let rl = sym(&arena, "R_L");
    let one_minus = add(&arena, &[ExprId::ONE, neg(&arena, mul(&arena, &[gm, rl]))]);
    assert!(
        contains_factor_up_to_sign(&arena, &guarded.non_degeneracy, one_minus),
        "expected 1 - gm*R_L, got {:?}",
        guarded.non_degeneracy
    );
    // The generic solution must satisfy A x = b exactly.
    for r in 0..a.rows {
        let mut acc = ExprId::ZERO;
        for c in 0..a.cols {
            acc = add(
                &arena,
                &[acc, mul(&arena, &[a.get(r, c), guarded.solution[c]])],
            );
        }
        assert!(is_zero(&arena, sub(&arena, acc, b[r])));
    }
}

#[test]
fn branched_amplifier_singular_locus() {
    let arena = Arena::new(2);
    let (a, b) = amplifier(&arena);
    let branches = a
        .solve_branched(&arena, &b, BranchConfig::default())
        .expect("branched solve");
    assert!(branches.len() >= 2);
    assert!(matches!(branches[0].outcome, BranchOutcome::Unique(_)));
    assert!(branches[0].equal_zero.is_empty());
    let singular = branches
        .iter()
        .skip(1)
        .find(|br| !br.equal_zero.is_empty())
        .expect("singular branch");
    assert!(
        matches!(singular.outcome, BranchOutcome::Inconsistent),
        "Vin != 0 must be inconsistent on gm*R_L = 1, got {:?}",
        singular.outcome
    );

    // With Vin = 0 the same locus is underdetermined.
    let zero_rhs = vec![ExprId::ZERO, ExprId::ZERO];
    let branches = a
        .solve_branched(&arena, &zero_rhs, BranchConfig::default())
        .expect("branched solve");
    let singular = branches
        .iter()
        .skip(1)
        .find(|br| !br.equal_zero.is_empty())
        .expect("singular branch");
    match &singular.outcome {
        BranchOutcome::Underdetermined { rank, .. } => assert_eq!(*rank, 1),
        other => panic!("expected underdetermined, got {other:?}"),
    }
}

#[test]
fn guarded_wheatstone_reports_balance_condition() {
    let arena = Arena::new(2);
    let (r1, r2, r3, r4) = (
        sym(&arena, "R1"),
        sym(&arena, "R2"),
        sym(&arena, "R3"),
        sym(&arena, "R4"),
    );
    // det = R1*R4 - R2*R3.
    let a = SymMatrix::new(2, 2, vec![r1, r2, r3, r4]);
    let vin = sym(&arena, "Vin");
    let b = vec![vin, ExprId::ZERO];
    let guarded = a
        .solve_guarded(&arena, &b)
        .expect("guarded solve")
        .expect("generic solution");
    let balance = sub(&arena, mul(&arena, &[r1, r4]), mul(&arena, &[r2, r3]));
    assert!(
        contains_factor_up_to_sign(&arena, &guarded.non_degeneracy, balance),
        "expected R1*R4 - R2*R3, got {:?}",
        guarded.non_degeneracy
    );
    for r in 0..a.rows {
        let mut acc = ExprId::ZERO;
        for c in 0..a.cols {
            acc = add(
                &arena,
                &[acc, mul(&arena, &[a.get(r, c), guarded.solution[c]])],
            );
        }
        assert!(is_zero(&arena, sub(&arena, acc, b[r])));
    }

    let branches = a
        .solve_branched(&arena, &b, BranchConfig::default())
        .expect("branched solve");
    assert!(
        branches.iter().skip(1).any(|br| matches!(
            br.outcome,
            BranchOutcome::Inconsistent | BranchOutcome::Underdetermined { .. }
        )),
        "balanced branch must be singular, got {branches:?}"
    );
}

fn rc_ladder(arena: &Arena, n: usize) -> (SymMatrix, Vec<ExprId>) {
    // Tridiagonal RC ladder: diagonal 1 + 2*s*C, off-diagonals -s*C.
    let s = sym(arena, "s");
    let c = sym(arena, "C");
    let sc = mul(arena, &[s, c]);
    let diag = add(arena, &[ExprId::ONE, add(arena, &[sc, sc])]);
    let mut entries = vec![ExprId::ZERO; n * n];
    for i in 0..n {
        entries[i * n + i] = diag;
        if i + 1 < n {
            entries[i * n + i + 1] = neg(arena, sc);
            entries[(i + 1) * n + i] = neg(arena, sc);
        }
    }
    let mut b = vec![ExprId::ZERO; n];
    b[0] = ExprId::ONE;
    (SymMatrix::new(n, n, entries), b)
}

#[test]
fn guarded_matches_strict_solve_on_rc_ladders() {
    for n in [6usize, 7] {
        let arena = Arena::new(2);
        let (a, b) = rc_ladder(&arena, n);
        let strict = sym_solve(&arena, &a, &b).expect("strict solve");
        let guarded = a
            .solve_guarded(&arena, &b)
            .expect("guarded solve")
            .expect("generic solution");
        assert_eq!(guarded.solution.len(), strict.len());
        for (x, y) in guarded.solution.iter().zip(strict.iter()) {
            assert!(is_zero(&arena, sub(&arena, *x, *y)));
        }
        assert!(!guarded.non_degeneracy.is_empty());
    }
}

#[test]
fn guarded_solve_overhead_is_bounded() {
    // One timing test only: Cargo runs tests in parallel, and a second
    // timing test in the same binary would compete for the same cores.
    for n in [6usize, 7, 16] {
        let arena = Arena::new(2);
        let (a, b) = rc_ladder(&arena, n);
        // Warm up both paths (private arena / polynomial caches).
        let _ = sym_solve(&arena, &a, &b);
        let _ = a.solve_guarded(&arena, &b);
        let mut strict_best = f64::INFINITY;
        let mut guarded_best = f64::INFINITY;
        for _ in 0..7 {
            let t = Instant::now();
            let _ = sym_solve(&arena, &a, &b).expect("strict");
            strict_best = strict_best.min(t.elapsed().as_secs_f64());
            let t = Instant::now();
            let _ = a
                .solve_guarded(&arena, &b)
                .expect("guarded")
                .expect("generic");
            guarded_best = guarded_best.min(t.elapsed().as_secs_f64());
        }
        // The guard bookkeeping is O(#pivots) on top of the elimination; the
        // release ratio is the hot-path invariant. Unoptimised builds pay
        // extra for the debug-only big-integer paths, so they get a wider
        // bound.
        eprintln!(
            "RC ladder n={n}: guarded {:.4} ms, strict {:.4} ms, ratio {:.3}x",
            guarded_best * 1e3,
            strict_best * 1e3,
            guarded_best / strict_best
        );
        // Isolated release runs measure 1.03–1.11x. The wider release bound
        // tolerates a shared CI host (scheduler contention can add ~10% to a
        // single 0.3 ms sample); the printed ratio is the real evidence.
        let limit = if cfg!(debug_assertions) { 1.6 } else { 1.3 };
        assert!(
            guarded_best <= strict_best * limit + 1e-6,
            "n={n}: guarded {guarded_best:.6}s vs strict {strict_best:.6}s (limit {limit}x)"
        );
    }
}

#[test]
fn oversized_branch_budget_is_rejected_cleanly() {
    let arena = Arena::new(2);
    let (a, b) = rc_ladder(&arena, 7);
    let cfg = BranchConfig {
        max_depth: 0,
        max_branches: 1,
        max_pivot_terms: 0,
    };
    let branches = a.solve_branched(&arena, &b, cfg).expect("branches");
    assert_eq!(branches.len(), 1);
}

#[test]
fn non_square_and_bad_rhs_are_unsupported() {
    let arena = Arena::new(1);
    let a = SymMatrix::new(1, 2, vec![ExprId::ONE, ExprId::ZERO]);
    assert_eq!(
        a.solve_guarded(&arena, &[ExprId::ONE]).unwrap_err(),
        LinalgError::Unsupported
    );
    let a = SymMatrix::new(1, 1, vec![ExprId::ONE]);
    assert_eq!(
        a.solve_guarded(&arena, &[]).unwrap_err(),
        LinalgError::Unsupported
    );
}

// ----------------------------------------------------------------------
// Adversarial SparseLuPlan singular pivots
// ----------------------------------------------------------------------

/// Integer `(degree, coefficient)` terms of a univariate transfer polynomial.
fn dense_terms(arena: &Arena, p: &zym_poly::mpoly::MPoly) -> Vec<(u32, i64)> {
    let big = &arena.base_big;
    let mut vars = vec![0u64; 1];
    let mut out = Vec::with_capacity(p.len());
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let c = p
            .coeff_of(i)
            .to_i64(big)
            .expect("transfer coefficients are exact integers");
        out.push((vars[0] as u32, c));
    }
    out.sort_unstable();
    out
}

fn assert_unit_over(arena: &Arena, tf: &TransferFunction, den: &SPoly) {
    assert_eq!(dense_terms(arena, &tf.num), vec![(0, 1)], "numerator");
    let mut vars = vec![0u64; 1];
    let mut expected = Vec::new();
    for i in 0..tf.den.len() {
        tf.den.ctx.unpack(tf.den.exps_of(i), &mut vars);
        expected.push((
            vars[0] as u32,
            tf.den
                .coeff_of(i)
                .to_i64(&arena.base_big)
                .expect("integer denominator"),
        ));
    }
    expected.sort_unstable();
    let by_degree = |terms: &[(u32, zym_core::Coeff8)]| {
        let mut v: Vec<(u32, i64)> = terms
            .iter()
            .map(|&(d, c)| (d, c.to_i64(&arena.base_big).expect("integer term")))
            .collect();
        v.sort_unstable();
        v
    };
    assert_eq!(expected, by_degree(&den.terms));
}

#[test]
fn mna_recovers_static_pivot_s_minus_one() {
    let arena = Arena::new(2);
    let big = &arena.base_big;
    let y = SPoly::s().sub(&SPoly::constant(1), big);
    let sys = MnaSystem::from_entries(1, vec![(0, 0, y)], vec![SPoly::constant(1)], big);
    let report = solve_transfer_function_with_report(&sys, 0, &arena)
        .expect("s - 1 pivot must be recovered exactly");
    // 1 / (s - 1)
    assert_eq!(dense_terms(&arena, &report.transfer.num), vec![(0, 1)]);
    assert_eq!(
        dense_terms(&arena, &report.transfer.den),
        vec![(0, -1), (1, 1)]
    );
    eprintln!(
        "s-1: shift={} primes={} retried={}",
        report.frequency_shift, report.primes_used, report.primes_retried
    );
    // A direct-point success normally needs no additive shift; the exact
    // certificate was already checked inside the pipeline.
    assert!(report.primes_used >= 2);
}

#[test]
fn mna_recovers_static_pivot_s_squared_minus_one() {
    let arena = Arena::new(2);
    let big = &arena.base_big;
    let y = SPoly::s()
        .mul(&SPoly::s(), big)
        .sub(&SPoly::constant(1), big);
    let sys = MnaSystem::from_entries(1, vec![(0, 0, y)], vec![SPoly::constant(1)], big);
    let report = solve_transfer_function_with_report(&sys, 0, &arena).expect("s^2 - 1 recovery");
    assert_eq!(dense_terms(&arena, &report.transfer.num), vec![(0, 1)]);
    assert_eq!(
        dense_terms(&arena, &report.transfer.den),
        vec![(0, -1), (2, 1)]
    );
}

#[test]
fn mna_additive_shift_recovers_when_all_sample_points_are_pivot_roots() {
    let arena = Arena::new(2);
    let big = &arena.base_big;
    // q(s) = prod_{a=2}^{14} (s - a): every multiplicative base shift 2..=13
    // makes the j = 0 sample point a pivot root, for every prime.
    let mut q = SPoly::constant(1);
    for a in 2..=14 {
        q = q.mul(&SPoly::s().sub(&SPoly::constant(a), big), big);
    }
    let sys = MnaSystem::from_entries(1, vec![(0, 0, q.clone())], vec![SPoly::constant(1)], big);
    let report = solve_transfer_function_with_report(&sys, 0, &arena)
        .expect("frequency shift must recover the exact transfer function");
    assert_ne!(
        report.frequency_shift, 0,
        "test must exercise the additive shift stage"
    );
    eprintln!(
        "q(s): shift={} primes={} retried={}",
        report.frequency_shift, report.primes_used, report.primes_retried
    );
    assert_unit_over(&arena, &report.transfer, &q);
}

#[test]
fn mna_non_singular_fast_path_takes_no_recovery() {
    let arena = Arena::new(2);
    let big = &arena.base_big;
    // A well-conditioned 6-node RC ladder: no pivot ever vanishes.
    let sc = SPoly::s().mul(&SPoly::constant(1), big);
    let diag = sc.add(&SPoly::constant(3), big);
    let off = sc.neg(big);
    let mut entries = Vec::new();
    for i in 0..6usize {
        entries.push((i, i, diag.clone()));
        if i + 1 < 6 {
            entries.push((i, i + 1, off.clone()));
            entries.push((i + 1, i, off.clone()));
        }
    }
    let mut rhs = vec![SPoly::zero(); 6];
    rhs[0] = SPoly::constant(1);
    let sys = MnaSystem::from_entries(6, entries, rhs, big);
    let report = solve_transfer_function_with_report(&sys, 0, &arena).expect("solve");
    assert_eq!(report.frequency_shift, 0, "no additive shift on fast path");
    assert_eq!(report.primes_retried, 0, "no prime retry on fast path");
    assert_eq!(report.primes_used, 2, "the first two primes verify");
}

#[test]
fn mna_truly_singular_matrix_reports_structurally_singular() {
    let arena = Arena::new(2);
    let big = &arena.base_big;
    // [[s, s], [s, s]] is rank deficient for every s.
    let s = SPoly::s();
    let sys = MnaSystem::from_entries(
        2,
        vec![
            (0, 0, s.clone()),
            (0, 1, s.clone()),
            (1, 0, s.clone()),
            (1, 1, s.clone()),
        ],
        vec![SPoly::constant(1), SPoly::zero()],
        big,
    );
    assert_eq!(
        solve_transfer_function_with_report(&sys, 0, &arena).unwrap_err(),
        MnaError::StructurallySingular
    );
}

#[test]
fn guarded_solution_is_the_canonical_guarded_result_type() {
    let solution = zym_linalg::GuardedSolution {
        solution: Vec::new(),
        non_degeneracy: Vec::new(),
    };
    assert!(solution.solution.is_empty());
    assert!(solution.non_degeneracy.is_empty());
}
