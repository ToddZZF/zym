//! Dense matrix dimension and singularity edge cases: 0x0, 1x1, non-square
//! rejection, singular systems, permutation signs, and the three determinant
//! thresholds. Mirrors the dimensions FLINT's `fmpz_mat`/`nmod_mat` tests
//! cover and SymPy's `test_determinant`/`test_solvers` conventions.

use zym_core::{BigArena, Coeff8};
use zym_linalg::certify_solution;
use zym_linalg::dense::matrix::DenseMatrix;
use zym_linalg::dense::{det, det_bareiss, det_cofactor, det_modular, solve, solve_cramer};

fn big() -> BigArena {
    BigArena::new()
}

#[test]
fn determinant_of_empty_and_singleton_matrices() {
    let big = big();
    // SymPy and FLINT both define det([]) = 1 (empty product).
    let empty = DenseMatrix::from_rows(&[]);
    assert_eq!((empty.rows, empty.cols), (0, 0));
    assert!(det(&empty, &big).content_eq(Coeff8::ONE, &big));
    assert!(det_cofactor(&empty, &big).content_eq(Coeff8::ONE, &big));
    assert!(det_bareiss(&empty, &big).content_eq(Coeff8::ONE, &big));
    assert!(det_modular(&empty, &big).content_eq(Coeff8::ONE, &big));

    let one = DenseMatrix::from_rows(&[&[5]]);
    assert!(det(&one, &big).content_eq(Coeff8::from_small_int_const(5), &big));

    let two = DenseMatrix::from_rows(&[&[2, 3], &[5, 7]]);
    assert!(det(&two, &big).content_eq(Coeff8::from_small_int_const(-1), &big));

    for n in 1..7 {
        let id = DenseMatrix::identity(n);
        assert!(
            det(&id, &big).content_eq(Coeff8::ONE, &big),
            "det(I_{n}) must be one"
        );
    }
}

#[test]
fn singular_and_permutation_determinants() {
    let big = big();
    // A zero row, duplicate rows, and a zero column are all singular.
    let zero_row = DenseMatrix::from_rows(&[&[1, 2, 3], &[0, 0, 0], &[4, 5, 6]]);
    assert!(det(&zero_row, &big).content_eq(Coeff8::ZERO, &big));
    let duplicate = DenseMatrix::from_rows(&[&[1, 2], &[1, 2]]);
    assert!(det(&duplicate, &big).content_eq(Coeff8::ZERO, &big));
    let zero_col = DenseMatrix::from_rows(&[&[1, 0], &[3, 0]]);
    assert!(det(&zero_col, &big).content_eq(Coeff8::ZERO, &big));

    // Odd/even permutation signs, including at the modular threshold.
    let swap = DenseMatrix::from_rows(&[&[0, 1], &[1, 0]]);
    assert!(det(&swap, &big).content_eq(Coeff8::from_small_int_const(-1), &big));
    let mut perm = DenseMatrix::identity(30);
    for i in 0..30 {
        perm.set(i, i, Coeff8::ZERO);
        perm.set(i, 29 - i, Coeff8::ONE);
    }
    // 30*29/2 = 435 transpositions => odd parity.
    assert!(det(&perm, &big).content_eq(Coeff8::from_small_int_const(-1), &big));
}

#[test]
fn triangular_determinants_across_all_thresholds() {
    let big = big();
    // n = 12 hits Bareiss; n = 30 hits the modular path.
    let mut t12 = DenseMatrix::zeros(12, 12);
    for i in 0..12 {
        t12.set(i, i, Coeff8::from_small_int_const(i as i64 + 1));
        for j in 0..i {
            t12.set(i, j, Coeff8::from_small_int_const((i + j) as i64));
        }
    }
    // 12! = 479001600
    assert!(det(&t12, &big).content_eq(Coeff8::from_small_int_const(479_001_600), &big));

    let mut t30 = DenseMatrix::zeros(30, 30);
    let mut product: i128 = 1;
    for i in 0..30 {
        let v = i as i64 + 2;
        t30.set(i, i, Coeff8::from_small_int_const(v));
        product *= v as i128;
        // Fill the upper triangle with non-zero noise.
        for j in (i + 1)..30 {
            t30.set(i, j, Coeff8::from_small_int_const((i * j) as i64 + 1));
        }
    }
    let expected = Coeff8::from_i128(product, &big);
    let got = det(&t30, &big);
    assert!(
        got.content_eq(expected, &big),
        "30x30 triangular determinant"
    );
}

#[test]
fn solve_empty_one_and_singular_systems() {
    let big = big();
    // 0x0 system: the empty solution is valid with denominator one.
    let a00 = DenseMatrix::zeros(0, 0);
    let b01 = DenseMatrix::zeros(0, 1);
    let (x, den) = solve(&a00, &b01, &big).expect("empty system is solvable");
    assert_eq!((x.rows, x.cols), (0, 1));
    assert!(den.content_eq(Coeff8::ONE, &big));

    // 1x1 system.
    let a1 = DenseMatrix::from_rows(&[&[3]]);
    let b1 = DenseMatrix::from_rows(&[&[7]]);
    let (x, den) = solve(&a1, &b1, &big).expect("1x1 system");
    assert!(certify_solution(&a1, &b1, &x, den, &big));

    // Singular matrices report `None` instead of fabricating a solution.
    let singular = DenseMatrix::from_rows(&[&[1, 2], &[2, 4]]);
    let rhs = DenseMatrix::from_rows(&[&[1], &[2]]);
    assert!(solve_cramer(&singular, &rhs, &big).is_none());
    assert!(solve(&singular, &rhs, &big).is_none());
    // A zero system with a nonzero right-hand side is inconsistent.
    let zeros = DenseMatrix::zeros(2, 2);
    assert!(solve(&zeros, &rhs, &big).is_none());
}

#[test]
fn solve_large_systems_passes_the_exact_certificate() {
    let big = big();
    // Deterministic LCG for a non-singular diagonally dominant matrix.
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 33) as i64) % 101 - 50
    };
    for &(n, ncols) in &[(16usize, 1usize), (16, 8), (32, 1), (32, 16), (40, 40)] {
        let mut a = DenseMatrix::zeros(n, n);
        for i in 0..n {
            for j in 0..n {
                a.set(i, j, Coeff8::from_small_int_const(next()));
            }
            // Diagonal dominance keeps the system non-singular.
            a.set(i, i, Coeff8::from_small_int_const(10_000 + i as i64));
        }
        let mut b = DenseMatrix::zeros(n, ncols);
        for i in 0..n {
            for j in 0..ncols {
                b.set(i, j, Coeff8::from_small_int_const(next()));
            }
        }
        let (x, den) = solve(&a, &b, &big).expect("dominant system must be solvable");
        assert_eq!((x.rows, x.cols), (n, ncols));
        assert!(
            certify_solution(&a, &b, &x, den, &big),
            "certificate failed for n={n}, cols={ncols}"
        );
    }
}

#[test]
#[should_panic(expected = "square matrix")]
fn determinant_rejects_non_square_matrices() {
    let big = big();
    let m = DenseMatrix::from_i64(2, 3, &[1, 2, 3, 4, 5, 6]);
    let _ = det(&m, &big);
}

#[test]
#[should_panic(expected = "square matrix")]
fn solve_rejects_non_square_matrices() {
    let big = big();
    let a = DenseMatrix::from_i64(2, 3, &[1, 2, 3, 4, 5, 6]);
    let b = DenseMatrix::from_i64(2, 1, &[1, 2]);
    let _ = solve(&a, &b, &big);
}
