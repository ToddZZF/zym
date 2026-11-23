//! Phase 3 dense exact algebra and sparse circuit MNA acceptance tests.

use zym_core::{Arena, BigArena, Coeff8};
use zym_linalg::{
    certify_solution, compile_sparse_lu, det, det_bareiss, det_cofactor, det_modular,
    det_modular_30, det_modular_59, exact_min_degree_order, fill_for_order, markowitz_order,
    rref_fflu, rref_mul, solve, solve_cramer, solve_dixon, solve_fflu, solve_multi_mod,
    solve_transfer_function, solve_transfer_function_with_report, DenseMatrix, MnaSystem, SPoly,
};
use zym_poly::ctx::{MPolyCtx, Ordering};
use zym_poly::mpoly::MPoly;

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

fn rng(seed: &mut u64) -> i64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (((*seed >> 33) % 21) as i64) - 10
}

fn random_matrix(n: usize, seed: &mut u64) -> DenseMatrix {
    let vals: Vec<i64> = (0..n * n).map(|_| rng(seed)).collect();
    DenseMatrix::from_i64(n, n, &vals)
}

fn random_rhs(n: usize, k: usize, seed: &mut u64) -> DenseMatrix {
    let vals: Vec<i64> = (0..n * k).map(|_| rng(seed)).collect();
    DenseMatrix::from_i64(n, k, &vals)
}

fn poly_eq(a: &MPoly, b: &MPoly, big: &zym_core::BigArena) -> bool {
    a.exps == b.exps
        && a.coeffs.len() == b.coeffs.len()
        && a.coeffs
            .iter()
            .zip(b.coeffs.iter())
            .all(|(&x, &y)| x.content_eq(y, big))
}

fn monomial_s(ctx: &MPolyCtx, deg: u64, c: i64) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    p.push_term(&ctx.pack(&[deg]), Coeff8::from_small_int_const(c));
    p
}

fn poly_s(ctx: &MPolyCtx, terms: &[(u64, i64)]) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for &(d, c) in terms {
        p.push_term(&ctx.pack(&[d]), Coeff8::from_small_int_const(c));
    }
    p
}

// ----------------------------------------------------------------------
// Determinants
// ----------------------------------------------------------------------

#[test]
fn determinants_agree_at_every_threshold() {
    let arena = Arena::new(64);
    let big = &arena.base_big;

    // 4x4: cofactor == Bareiss == modular.
    let mut seed = 1;
    let m = random_matrix(4, &mut seed);
    let dc = det_cofactor(&m, big);
    assert!(dc.content_eq(det_bareiss(&m, big), big));
    assert!(dc.content_eq(det_modular(&m, big), big));
    assert!(dc.content_eq(det(&m, big), big));

    // 12x12: Bareiss == modular == dispatch (dispatch uses Bareiss).
    let mut seed = 2;
    let m = random_matrix(12, &mut seed);
    let db = det_bareiss(&m, big);
    assert!(db.content_eq(det_modular(&m, big), big));
    assert!(db.content_eq(det(&m, big), big));

    // 30x30: modular == dispatch == fraction-free reference.
    let mut seed = 3;
    let m = random_matrix(30, &mut seed);
    let dmod = det_modular(&m, big);
    assert!(dmod.content_eq(det(&m, big), big), "dispatch/modular");
    assert!(
        dmod.content_eq(det_bareiss(&m, big), big),
        "bareiss/modular"
    );

    // Diagonal matrix: exact factorial products.
    let diag: Vec<i64> = (0..1)
        .flat_map(|_| {
            (0..8).flat_map(|i| (0..8).map(move |j| if i == j { (i + 1) as i64 } else { 0 }))
        })
        .collect();
    let m = DenseMatrix::from_i64(8, 8, &diag);
    let expect: i64 = (1..=8).product();
    assert_eq!(det(&m, big).to_i64(big), Some(expect));

    // Permutation matrix needing row swaps: sign = -1.
    let m = DenseMatrix::from_rows(&[&[0, 1, 0, 0], &[0, 0, 1, 0], &[0, 0, 0, 1], &[1, 0, 0, 0]]);
    assert_eq!(det_cofactor(&m, big).to_i64(big), Some(-1));
    assert_eq!(det_bareiss(&m, big).to_i64(big), Some(-1));
    assert_eq!(det_modular(&m, big).to_i64(big), Some(-1));
}

#[test]
fn singular_determinants_are_zero() {
    let arena = Arena::new(64);
    let big = &arena.base_big;
    // Rank-deficient 5x5.
    let m = DenseMatrix::from_rows(&[
        &[1, 2, 3, 4, 5],
        &[2, 4, 6, 8, 10],
        &[1, 1, 1, 1, 1],
        &[0, 1, 0, 1, 0],
        &[3, 1, 4, 1, 5],
    ]);
    assert!(det_cofactor(&m, big).is_zero(big));
    assert!(det_bareiss(&m, big).is_zero(big));
    assert!(det_modular(&m, big).is_zero(big));

    // Larger singular matrix.
    let mut seed = 9;
    let mut m = random_matrix(12, &mut seed);
    for c in 0..12 {
        let v = m.get(0, c).add(m.get(1, c), big);
        m.set(2, c, v);
    }
    assert!(det(&m, big).is_zero(big));
    assert!(det_modular(&m, big).is_zero(big));
}

// ----------------------------------------------------------------------
// Exact solves
// ----------------------------------------------------------------------

#[test]
fn all_solvers_agree_on_rational_systems() {
    let arena = Arena::new(128);
    let big = &arena.base_big;
    for n in [2usize, 3, 4, 6] {
        let mut seed = 100 + n as u64;
        let a = random_matrix(n, &mut seed);
        if det(&a, big).is_zero(big) {
            continue;
        }
        let b = random_rhs(n, 2, &mut seed);
        let mut reference: Option<(DenseMatrix, Coeff8)> = None;
        let results = [
            ("cramer", solve_cramer(&a, &b, big)),
            ("fflu", solve_fflu(&a, &b, big)),
            ("multi_mod", solve_multi_mod(&a, &b, big)),
            ("dixon", solve_dixon(&a, &b, big)),
        ];
        for (name, res) in results {
            let (x, den) = res.unwrap_or_else(|| panic!("{name} n={n} failed"));
            assert!(
                certify_solution(&a, &b, &x, den, big),
                "{name} n={n}: A*X != den*B"
            );
            if let Some((rx, rd)) = &reference {
                let lhs = x.mul_scalar(*rd, big);
                let rhs = rx.mul_scalar(den, big);
                assert!(lhs.content_eq(&rhs, big), "{name} n={n}: solutions differ");
            } else {
                reference = Some((x, den));
            }
        }
    }
}

#[test]
fn solve_dispatch_routes_by_flint_thresholds() {
    let arena = Arena::new(128);
    let big = &arena.base_big;
    for (n, k) in [(2usize, 1usize), (8, 2), (20, 1), (20, 12)] {
        let mut seed = 500 + n as u64 * 10 + k as u64;
        let a = random_matrix(n, &mut seed);
        if det(&a, big).is_zero(big) {
            continue;
        }
        let b = random_rhs(n, k, &mut seed);
        let (x, den) = solve(&a, &b, big).unwrap_or_else(|| panic!("solve n={n} k={k}"));
        assert!(
            certify_solution(&a, &b, &x, den, big),
            "solve n={n} k={k} certificate"
        );
    }
}

#[test]
fn all_solvers_recover_a_known_rational_solution() {
    let arena = Arena::new(32);
    let big = &arena.base_big;
    // x = (2/5, 1/5) solves [[2,1],[1,3]] x = (1,1).
    let a = DenseMatrix::from_rows(&[&[2, 1], &[1, 3]]);
    let b = DenseMatrix::from_i64(2, 1, &[1, 1]);
    for (name, res) in [
        ("cramer", solve_cramer(&a, &b, big)),
        ("fflu", solve_fflu(&a, &b, big)),
        ("multi_mod", solve_multi_mod(&a, &b, big)),
        ("dixon", solve_dixon(&a, &b, big)),
    ] {
        let (x, den) = res.unwrap_or_else(|| panic!("{name}"));
        assert!(certify_solution(&a, &b, &x, den, big), "{name} certificate");
        // den * (2/5, 1/5) must equal the integer vector (2,1) * (den/5).
        let den_i = den.to_i64(big).expect("small denominator");
        assert_eq!(den_i % 5, 0, "{name} denominator {den_i}");
        let scale = den_i / 5;
        assert_eq!(x.get(0, 0).to_i64(big), Some(2 * scale), "{name} x0");
        assert_eq!(x.get(1, 0).to_i64(big), Some(scale), "{name} x1");
    }
}

#[test]
fn singular_systems_have_no_solution() {
    let arena = Arena::new(32);
    let big = &arena.base_big;
    let a = DenseMatrix::from_rows(&[&[1, 2], &[2, 4]]);
    let b = DenseMatrix::from_i64(2, 1, &[1, 0]);
    assert!(solve_cramer(&a, &b, big).is_none());
    assert!(solve_fflu(&a, &b, big).is_none());
    assert!(solve_multi_mod(&a, &b, big).is_none());
    assert!(solve_dixon(&a, &b, big).is_none());
}

// ----------------------------------------------------------------------
// rref / rank / inv / nullspace
// ----------------------------------------------------------------------

fn matrix_is_zero(m: &DenseMatrix, big: &BigArena) -> bool {
    m.data.iter().all(|&c| c.is_zero(big))
}

fn random_rect(rows: usize, cols: usize, seed: &mut u64) -> DenseMatrix {
    let vals: Vec<i64> = (0..rows * cols).map(|_| rng(seed)).collect();
    DenseMatrix::from_i64(rows, cols, &vals)
}

/// Checks the integer RREF structural invariants: rows at/after `rank` zero,
/// increasing pivots, `den` on each pivot, zero in the other pivot columns.
fn assert_valid_rref(r: &DenseMatrix, den: Coeff8, rank: usize, big: &BigArena) {
    assert!(!den.is_zero(big));
    for row in rank..r.rows {
        for col in 0..r.cols {
            assert!(r.get(row, col).is_zero(big), "row {row} below rank");
        }
    }
    let mut pivots = Vec::with_capacity(rank);
    let mut j = 0usize;
    for i in 0..rank {
        while j < r.cols && r.get(i, j).is_zero(big) {
            j += 1;
        }
        assert!(j < r.cols, "row {i} has no pivot");
        pivots.push(j);
        j += 1;
    }
    for (i, &pivot) in pivots.iter().enumerate() {
        assert!(
            r.get(i, pivot).content_eq(den, big),
            "pivot ({i},{pivot}) is not den"
        );
        for (k, &other) in pivots.iter().enumerate() {
            if k != i {
                assert!(
                    r.get(i, other).is_zero(big),
                    "pivot column {other} not cleared in row {i}"
                );
            }
        }
    }
}

/// `rref_fflu` and `rref_mul` must agree as rational matrices.
fn assert_rref_paths_agree(a: &DenseMatrix, big: &BigArena) {
    let (rf, df, kf) = rref_fflu(a, big);
    let (rm, dm, km) = rref_mul(a, big);
    assert_eq!(kf, km, "rank mismatch between rref paths");
    assert!(df.is_positive(big) && dm.is_positive(big));
    assert_valid_rref(&rf, df, kf, big);
    assert_valid_rref(&rm, dm, km, big);
    let lhs = rf.mul_scalar(dm, big);
    let rhs = rm.mul_scalar(df, big);
    assert!(
        lhs.content_eq(&rhs, big),
        "rref_fflu and rref_mul disagree ({}x{})",
        a.rows,
        a.cols
    );
    assert_eq!(a.rank(big), kf, "rank() disagrees with rref");
}

fn assert_nullspace(a: &DenseMatrix, big: &BigArena) {
    let (_, _, rank) = a.rref(big);
    let ns = a.nullspace(big);
    assert_eq!(ns.rows, a.cols);
    assert_eq!(ns.cols, a.cols - rank, "nullity mismatch");
    let prod = a.mul(&ns, big);
    assert!(matrix_is_zero(&prod, big), "A * nullspace != 0");
    if ns.cols > 0 {
        assert_eq!(ns.rank(big), ns.cols, "nullspace columns are dependent");
    }
}

#[test]
fn rref_rank_inv_nullspace_full_rank_squares() {
    let arena = Arena::new(512);
    let big = &arena.base_big;
    for n in [1usize, 3, 4, 12, 30] {
        let mut seed = 700 + n as u64;
        let mut a = random_matrix(n, &mut seed);
        let mut guard = 0;
        while det(&a, big).is_zero(big) {
            seed += 1234;
            a = random_matrix(n, &mut seed);
            guard += 1;
            assert!(guard < 100, "could not build a nonsingular {n}x{n}");
        }

        let (r, den, rank) = a.rref(big);
        assert_eq!(rank, n);
        assert!(den.is_positive(big));
        assert_valid_rref(&r, den, rank, big);
        assert!(r.content_eq(&DenseMatrix::identity(n).mul_scalar(den, big), big));
        assert_eq!(a.rank(big), n);

        let (inv, iden) = a.inv(big).expect("nonsingular inverse");
        assert!(iden.is_positive(big));
        assert!(
            a.mul(&inv, big)
                .content_eq(&DenseMatrix::identity(n).mul_scalar(iden, big), big),
            "A * inv != den * I for n={n}"
        );
        assert_nullspace(&a, big);
        assert_rref_paths_agree(&a, big);
    }
}

#[test]
fn rref_rank_nullspace_rank_deficient_and_rectangular() {
    let arena = Arena::new(1024);
    let big = &arena.base_big;

    // Explicit row-swap, zero-column, zero-matrix and dependency cases.
    let mut cases = vec![
        DenseMatrix::from_rows(&[&[0, 0, 1], &[0, 1, 0], &[1, 0, 0]]),
        DenseMatrix::from_rows(&[&[0, 1, 2], &[0, 2, 4], &[0, 0, 0]]),
        DenseMatrix::from_rows(&[&[1, 2, 3, 4], &[2, 4, 6, 8], &[1, 1, 1, 1]]),
        DenseMatrix::from_rows(&[&[0, 0, 0, 0], &[0, 0, 0, 0]]),
        DenseMatrix::from_rows(&[&[1, 2, 3], &[4, 5, 6], &[7, 8, 9], &[2, 4, 6]]),
        DenseMatrix::from_rows(&[&[1, 2, 0, 3, 4], &[0, 1, 0, 1, 2], &[1, 3, 0, 4, 6]]),
    ];

    // Tall and wide random matrices with an added dependency and zero column.
    let mut seed = 900u64;
    let mut tall = random_rect(7, 4, &mut seed);
    for c in 0..4 {
        let v = tall.get(0, c).add(tall.get(1, c), big);
        tall.set(6, c, v);
    }
    cases.push(tall);
    let mut wide = random_rect(4, 7, &mut seed);
    for i in 0..4 {
        wide.set(i, 6, Coeff8::ZERO);
    }
    for c in 0..7 {
        wide.set(3, c, wide.get(1, c));
    }
    cases.push(wide);

    // Every entry divisible by the first modular rref prime: the first LU is
    // rank 0 and `rref_mul` must retry with the next prime.
    let mut unlucky = DenseMatrix::from_rows(&[&[1, 2, 3], &[4, 5, 6], &[7, 8, 9], &[2, 4, 6]]);
    let scale = Coeff8::from_small_int_const(1 << 16);
    for v in unlucky.data.iter_mut() {
        *v = v.mul(scale, big);
    }
    cases.push(unlucky);

    // 30x30 rank ~15: rref_mul path, and nullity >= rank exercises the
    // multi-modular solve branch inside the certificate construction.
    let mut rank15 = random_matrix(30, &mut seed);
    for i in 15..30 {
        for c in 0..30 {
            let v = rank15.get(i - 15, c).add(rank15.get(i - 14, c), big);
            rank15.set(i, c, v);
        }
    }
    cases.push(rank15);

    // 30x30 rank 29: nullity 1 exercises the Dixon branch of `solve`.
    let mut rank29 = random_matrix(30, &mut seed);
    for c in 0..30 {
        let v = rank29.get(0, c).add(rank29.get(1, c), big);
        rank29.set(29, c, v);
    }
    cases.push(rank29);

    for (idx, a) in cases.iter().enumerate() {
        let (r, den, rank) = a.rref(big);
        assert!(den.is_positive(big), "case {idx}: den <= 0");
        assert_valid_rref(&r, den, rank, big);
        assert_eq!(a.rank(big), rank, "case {idx}: rank dispatch");
        assert_nullspace(a, big);
        assert_rref_paths_agree(a, big);
        if !a.is_square() || rank < a.rows {
            assert!(a.inv(big).is_none(), "case {idx}: singular inverse");
        }
    }
}

#[test]
fn fifty_nine_bit_modular_determinant_and_solve() {
    let arena = Arena::new(4096);
    let big = &arena.base_big;
    let mut seed = 0x59_59_59_59_1234_u64;
    for (n, k) in [(8usize, 2usize), (20, 10)] {
        let mut a = {
            let mut vals = Vec::with_capacity(n * n);
            for _ in 0..n * n {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let v = (1i128 << 70) + ((seed >> 33) % 4096) as i128;
                vals.push(malachite_nz::integer::Integer::from(v));
            }
            DenseMatrix::from_integer(n, n, vals, big)
        };
        let mut guard = 0;
        while det_bareiss(&a, big).is_zero(big) {
            for i in 0..n {
                let v = a.get(i, i).add(Coeff8::from_i128(1i128 << 90, big), big);
                a.set(i, i, v);
            }
            guard += 1;
            assert!(guard < 8, "could not make {n}x{n} nonsingular");
        }
        let reference = det_bareiss(&a, big);
        assert!(
            det_modular_59(&a, big).content_eq(reference, big),
            "59-bit det n={n}"
        );
        assert!(
            det_modular_30(&a, big).content_eq(reference, big),
            "30-bit det n={n}"
        );
        assert!(det_modular(&a, big).content_eq(reference, big));

        let b = {
            let mut vals = Vec::with_capacity(n * k);
            for _ in 0..n * k {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let v = (1i128 << 65) - ((seed >> 33) % 2048) as i128;
                vals.push(malachite_nz::integer::Integer::from(v));
            }
            DenseMatrix::from_integer(n, k, vals, big)
        };
        let (xm, dm) = solve_multi_mod(&a, &b, big).expect("59-bit multi-mod solve");
        assert!(
            certify_solution(&a, &b, &xm, dm, big),
            "multi-mod certificate n={n}"
        );
        let (xd, dd) = solve_dixon(&a, &b, big).expect("Dixon solve");
        assert!(certify_solution(&a, &b, &xd, dd, big), "Dixon certificate");
        assert!(
            xm.mul_scalar(dd, big)
                .content_eq(&xd.mul_scalar(dm, big), big),
            "multi-mod and Dixon disagree for n={n}"
        );
    }

    // 26x26 rank-13 with 70-bit entries: `rref_mul` must solve a 13x13 system
    // with 13 right-hand sides through the 59-bit probe-gated multi-mod path.
    let m = 26usize;
    let rank_target = 13usize;
    let mut vals = Vec::with_capacity(m * m);
    for _ in 0..m * m {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let v = (1i128 << 72) + ((seed >> 33) % 1024) as i128;
        vals.push(malachite_nz::integer::Integer::from(v));
    }
    let mut a = DenseMatrix::from_integer(m, m, vals, big);
    for i in rank_target..m {
        for c in 0..m {
            let v = a
                .get(i - rank_target, c)
                .add(a.get((i - rank_target + 1) % rank_target, c), big);
            a.set(i, c, v);
        }
    }
    let (r, den, rank) = a.rref(big);
    assert!(den.is_positive(big));
    assert!(rank <= rank_target);
    assert_valid_rref(&r, den, rank, big);
    assert_eq!(a.rank(big), rank);
    assert_nullspace(&a, big);
    assert_rref_paths_agree(&a, big);
}

// ----------------------------------------------------------------------
// Circuit MNA
// ----------------------------------------------------------------------

/// Series `R = 1`, shunt `C = 1`, source conductance `Gs = 1` at node 0.
fn rc_ladder(n: usize, big: &zym_core::BigArena) -> MnaSystem {
    let mut entries = Vec::new();
    for i in 0..n {
        let mut diag = SPoly::s();
        if i == 0 {
            diag = diag.add(&SPoly::constant(1), big);
        }
        if i > 0 {
            diag = diag.add(&SPoly::constant(1), big);
        }
        if i + 1 < n {
            diag = diag.add(&SPoly::constant(1), big);
        }
        entries.push((i, i, diag));
        if i + 1 < n {
            entries.push((i, i + 1, SPoly::constant(-1)));
            entries.push((i + 1, i, SPoly::constant(-1)));
        }
    }
    let mut j = vec![SPoly::zero(); n];
    j[0] = SPoly::constant(1);
    MnaSystem::from_entries(n, entries, j, big)
}

/// 3-node bridged network: series and bridge conductances of 1 plus unit
/// shunt capacitors.
fn bridged_network(big: &zym_core::BigArena) -> MnaSystem {
    let s = SPoly::s();
    let one = SPoly::constant(1);
    let entries = vec![
        (0, 0, s.add(&SPoly::constant(3), big)),
        (1, 1, s.add(&SPoly::constant(2), big)),
        (2, 2, s.add(&SPoly::constant(3), big)),
        (0, 1, SPoly::constant(-1)),
        (1, 0, SPoly::constant(-1)),
        (1, 2, SPoly::constant(-1)),
        (2, 1, SPoly::constant(-1)),
        (0, 2, SPoly::constant(-1)),
        (2, 0, SPoly::constant(-1)),
    ];
    let _ = one;
    let mut j = vec![SPoly::zero(); 3];
    j[0] = SPoly::constant(1);
    MnaSystem::from_entries(3, entries, j, big)
}

#[test]
fn mna_rc_ladder_matches_analytic_transfer_function() {
    let arena = Arena::new(64);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let sys = rc_ladder(3, big);
    // D(s) = s^3 + 5s^2 + 6s + 1.
    let den = poly_s(&ctx, &[(3, 1), (2, 5), (1, 6), (0, 1)]);

    // Output node 1 (index 0): (s^2 + 3s + 1) / D.
    let tf0 = solve_transfer_function(&sys, 0, &arena).expect("node 0 solve");
    let num0 = poly_s(&ctx, &[(2, 1), (1, 3), (0, 1)]);
    assert!(poly_eq(&tf0.num, &num0, big), "node 0 numerator");
    assert!(poly_eq(&tf0.den, &den, big), "node 0 denominator");

    // Output node 3 (index 2): 1 / D.
    let tf2 = solve_transfer_function(&sys, 2, &arena).expect("node 2 solve");
    let num2 = monomial_s(&ctx, 0, 1);
    assert!(poly_eq(&tf2.num, &num2, big), "node 2 numerator");
    assert!(poly_eq(&tf2.den, &den, big), "node 2 denominator");
}

#[test]
fn mna_bridged_t_matches_analytic_transfer_function() {
    let arena = Arena::new(64);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(1, Ordering::DegRevLex);
    let sys = bridged_network(big);
    // D(s) = s^3 + 8s^2 + 18s + 8 = (s+4)(s^2+4s+2). Node 1 shares the
    // (s+4) factor, so the canonical transfer function cancels it.
    let den = poly_s(&ctx, &[(3, 1), (2, 8), (1, 18), (0, 8)]);
    let den_reduced = poly_s(&ctx, &[(2, 1), (1, 4), (0, 2)]);
    let expected = [
        (poly_s(&ctx, &[(2, 1), (1, 5), (0, 5)]), den.clone()),
        (monomial_s(&ctx, 0, 1), den_reduced),
        (poly_s(&ctx, &[(1, 1), (0, 3)]), den),
    ];
    for (out, (expect_num, expect_den)) in expected.iter().enumerate() {
        let tf = solve_transfer_function(&sys, out, &arena)
            .unwrap_or_else(|e| panic!("bridged node {out}: {e:?}"));
        assert!(
            poly_eq(&tf.num, expect_num, big),
            "bridged node {out} numerator"
        );
        assert!(
            poly_eq(&tf.den, expect_den, big),
            "bridged node {out} denominator"
        );
    }
}

#[test]
fn markowitz_ordering_reduces_fill() {
    let arena = Arena::new(64);
    let big = &arena.base_big;
    // Reorder a 5-node ladder so the natural node order is a bad elimination
    // order and creates fill.
    let perm = [3usize, 0, 4, 1, 2];
    let n = perm.len();
    let mut entries = Vec::new();
    for i in 0..n {
        let mut diag = SPoly::s();
        diag = diag.add(&SPoly::constant(1), big);
        diag = diag.add(&SPoly::constant(1), big);
        if i + 1 < n {
            diag = diag.add(&SPoly::constant(1), big);
        }
        entries.push((perm[i], perm[i], diag));
        if i + 1 < n {
            entries.push((perm[i], perm[i + 1], SPoly::constant(-1)));
            entries.push((perm[i + 1], perm[i], SPoly::constant(-1)));
        }
    }
    let mut j = vec![SPoly::zero(); n];
    j[perm[0]] = SPoly::constant(1);
    let sys = MnaSystem::from_entries(n, entries, j, big);
    let pattern = sys.y.pattern();
    let natural: Vec<usize> = (0..n).collect();
    let fill_nat = fill_for_order(&pattern, &natural, &natural);
    let ord = markowitz_order(&pattern, n);
    assert_eq!(ord.row_perm.len(), n);
    println!("fill natural {fill_nat} markowitz {}", ord.fill);
    assert!(
        ord.fill <= fill_nat,
        "Markowitz fill {} should not exceed natural fill {}",
        ord.fill,
        fill_nat
    );
    let report = solve_transfer_function_with_report(&sys, perm[4], &arena).expect("mna solve");
    assert_eq!(report.fill_natural, fill_nat);
    assert_eq!(report.fill_markowitz, ord.fill);
    assert!(report.fill_markowitz <= report.fill_natural);

    // Exact minimum-degree ordering is a valid permutation, and the compiled
    // plan accepts it.
    let mindeg = exact_min_degree_order(&pattern);
    let mut seen = vec![false; n];
    for &v in &mindeg {
        assert!(
            v < n && !seen[v],
            "exact minimum degree is not a permutation"
        );
        seen[v] = true;
    }
    let plan = compile_sparse_lu(&pattern, &mindeg, &mindeg).expect("minimum-degree plan");
    assert_eq!(plan.n, n);
    assert!(plan.n_slots >= sys.y.nnz());
}
