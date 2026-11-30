//! Symbolic matrix suite: exact identities, Cayley–Hamilton, and arena hygiene.

use zym_core::{Arena, ExprId, RegionKind};
use zym_linalg::symbolic::{self, SymMatrix};

fn int(a: &Arena, v: i64) -> ExprId {
    a.int(RegionKind::Base, v)
}

fn sym(a: &Arena, name: &str) -> ExprId {
    let s = a.symbol(name);
    a.intern_sym(RegionKind::Base, s)
}

fn add(a: &Arena, xs: &[ExprId]) -> ExprId {
    a.add(RegionKind::Base, xs)
}

fn mul(a: &Arena, xs: &[ExprId]) -> ExprId {
    a.mul(RegionKind::Base, xs)
}

fn neg(a: &Arena, x: ExprId) -> ExprId {
    a.neg(RegionKind::Base, x)
}

fn sub(a: &Arena, x: ExprId, y: ExprId) -> ExprId {
    a.sub(RegionKind::Base, x, y)
}

fn powi(a: &Arena, x: ExprId, k: i64) -> ExprId {
    a.pow(RegionKind::Base, x, int(a, k))
}

fn matrix(_a: &Arena, rows: usize, cols: usize, values: &[&[ExprId]]) -> SymMatrix {
    assert_eq!(values.len(), rows);
    let mut entries = Vec::with_capacity(rows * cols);
    for r in values {
        assert_eq!(r.len(), cols);
        entries.extend_from_slice(r);
    }
    SymMatrix::new(rows, cols, entries)
}

fn mat_mul(a: &Arena, x: &SymMatrix, y: &SymMatrix) -> SymMatrix {
    assert_eq!(x.cols, y.rows);
    let mut out = vec![ExprId::ZERO; x.rows * y.cols];
    for i in 0..x.rows {
        for k in 0..x.cols {
            let xv = x.get(i, k);
            if xv == ExprId::ZERO {
                continue;
            }
            for j in 0..y.cols {
                let yv = y.get(k, j);
                if yv == ExprId::ZERO {
                    continue;
                }
                let prod = mul(a, &[xv, yv]);
                let idx = i * y.cols + j;
                out[idx] = add(a, &[out[idx], prod]);
            }
        }
    }
    SymMatrix::new(x.rows, y.cols, out)
}

#[test]
fn det_2x2_and_3x3_closed_forms() {
    let a = Arena::new(4);
    let aa = sym(&a, "a");
    let b = sym(&a, "b");
    let c = sym(&a, "c");
    let d = sym(&a, "d");
    let m = matrix(&a, 2, 2, &[&[aa, b], &[c, d]]);
    let det = symbolic::det(&a, &m);
    let expected = sub(&a, mul(&a, &[aa, d]), mul(&a, &[b, c]));
    assert!(symbolic::is_zero_rational_expr(&a, sub(&a, det, expected)));

    let x = sym(&a, "x");
    let m3 = matrix(&a, 3, 3, &[&[aa, b, c], &[b, c, d], &[c, d, x]]);
    let det3 = symbolic::det(&a, &m3);
    // Cofactor expansion along the first row.
    let minor1 = sub(&a, mul(&a, &[c, x]), mul(&a, &[d, d]));
    let minor2 = sub(&a, mul(&a, &[b, x]), mul(&a, &[d, c]));
    let minor3 = sub(&a, mul(&a, &[b, d]), mul(&a, &[c, c]));
    let expected3 = add(
        &a,
        &[
            mul(&a, &[aa, minor1]),
            neg(&a, mul(&a, &[b, minor2])),
            mul(&a, &[c, minor3]),
        ],
    );
    assert!(symbolic::is_zero_rational_expr(
        &a,
        sub(&a, det3, expected3)
    ));
}

#[test]
fn det_4x4_bareiss_matches_integer_expansion() {
    let a = Arena::new(4);
    let data = [
        [1i64, 2, 3, 4],
        [5, 6, 7, 8],
        [9, 10, 11, 13],
        [14, 15, 17, 18],
    ];
    let mut entries = Vec::new();
    for row in data.iter() {
        for &v in row.iter() {
            entries.push(int(&a, v));
        }
    }
    let m = SymMatrix::new(4, 4, entries);
    let det = symbolic::det(&a, &m);
    // Exact integer determinant computed by cofactor expansion in i128.
    fn det_i128(m: &[[i64; 4]; 4]) -> i128 {
        fn rec(m: &Vec<Vec<i128>>) -> i128 {
            if m.len() == 1 {
                return m[0][0];
            }
            let mut acc = 0i128;
            for j in 0..m.len() {
                let mut minor = Vec::new();
                for r in 1..m.len() {
                    let mut row = Vec::new();
                    for c in 0..m.len() {
                        if c != j {
                            row.push(m[r][c]);
                        }
                    }
                    minor.push(row);
                }
                let term = m[0][j] * rec(&minor);
                if j % 2 == 0 {
                    acc += term;
                } else {
                    acc -= term;
                }
            }
            acc
        }
        let v: Vec<Vec<i128>> = m
            .iter()
            .map(|r| r.iter().map(|&x| x as i128).collect())
            .collect();
        rec(&v)
    }
    let expected = det_i128(&data);
    assert_eq!(det, int(&a, expected as i64));
}

#[test]
fn rref_solve_inverse_and_nullspace() {
    let a = Arena::new(4);
    let p = sym(&a, "a");
    let q = sym(&a, "b");
    let m = matrix(&a, 2, 2, &[&[p, int(&a, 1)], &[int(&a, 1), q]]);
    let (r, pivots) = symbolic::rref(&a, &m);
    assert_eq!(pivots, vec![0, 1]);
    for i in 0..2 {
        for j in 0..2 {
            let want = if i == j { ExprId::ONE } else { ExprId::ZERO };
            assert!(
                symbolic::is_zero_rational_expr(&a, sub(&a, r.get(i, j), want)),
                "rref entry ({i},{j}) is not identity"
            );
        }
    }
    let sol_x = sym(&a, "x");
    let sol_y = sym(&a, "y");
    let b0 = add(&a, &[mul(&a, &[p, sol_x]), sol_y]);
    let b1 = add(&a, &[sol_x, mul(&a, &[q, sol_y])]);
    let sol = symbolic::solve(&a, &m, &[b0, b1]).expect("unique solution");
    assert!(symbolic::is_zero_rational_expr(&a, sub(&a, sol[0], sol_x)));
    assert!(symbolic::is_zero_rational_expr(&a, sub(&a, sol[1], sol_y)));

    let inv = symbolic::inv(&a, &m).expect("invertible");
    let prod = mat_mul(&a, &m, &inv);
    for i in 0..2 {
        for j in 0..2 {
            let want = if i == j { ExprId::ONE } else { ExprId::ZERO };
            assert!(symbolic::is_zero_rational_expr(
                &a,
                sub(&a, prod.get(i, j), want)
            ));
        }
    }

    // Rank-one 2x3 matrix with nullspace dimension two.
    let n = matrix(
        &a,
        2,
        3,
        &[
            &[int(&a, 1), int(&a, 1), int(&a, 1)],
            &[int(&a, 2), int(&a, 2), int(&a, 2)],
        ],
    );
    let ns = symbolic::nullspace(&a, &n);
    assert_eq!(ns.len(), 2);
    for v in &ns {
        for row in 0..n.rows {
            let mut acc = ExprId::ZERO;
            for col in 0..n.cols {
                acc = add(&a, &[acc, mul(&a, &[n.get(row, col), v[col]])]);
            }
            assert!(symbolic::is_zero_rational_expr(&a, acc));
        }
    }
}

#[test]
fn charpoly_and_cayley_hamilton() {
    let a = Arena::new(4);
    let aa = sym(&a, "a");
    let b = sym(&a, "b");
    let c = sym(&a, "c");
    let d = sym(&a, "d");
    let t = sym(&a, "t");
    let m = matrix(&a, 2, 2, &[&[aa, b], &[c, d]]);
    let cp = symbolic::charpoly(&a, &m, t);
    let expected = add(
        &a,
        &[
            powi(&a, t, 2),
            neg(&a, mul(&a, &[add(&a, &[aa, d]), t])),
            sub(&a, mul(&a, &[aa, d]), mul(&a, &[b, c])),
        ],
    );
    assert!(symbolic::is_zero_rational_expr(&a, sub(&a, cp, expected)));

    // Cayley–Hamilton for a 3x3 parameter matrix.
    let x = sym(&a, "x");
    let m3 = matrix(
        &a,
        3,
        3,
        &[
            &[aa, int(&a, 1), int(&a, 0)],
            &[int(&a, 2), x, b],
            &[int(&a, 0), c, int(&a, 3)],
        ],
    );
    let coeffs = symbolic::charpoly_coeffs(&a, &m3);
    assert_eq!(coeffs.len(), 4);
    assert_eq!(coeffs[0], ExprId::ONE);
    let n = 3;
    let mut powers = Vec::new();
    powers.push(SymMatrix::identity(&a, n));
    for k in 1..=n {
        let next = mat_mul(&a, &m3, &powers[k - 1]);
        powers.push(next);
    }
    let mut acc = SymMatrix::zeros(&a, n, n);
    for (i, &cf) in coeffs.iter().enumerate() {
        let power = &powers[n - i];
        for r in 0..n {
            for c in 0..n {
                let term = if cf == ExprId::ZERO {
                    ExprId::ZERO
                } else {
                    mul(&a, &[cf, power.get(r, c)])
                };
                let idx = r * n + c;
                acc.entries[idx] = add(&a, &[acc.entries[idx], term]);
            }
        }
    }
    for e in acc.entries.iter() {
        assert!(symbolic::is_zero_rational_expr(&a, *e), "p(A) != 0");
    }
}

#[test]
fn symbolic_leak_hygiene() {
    let arena = Arena::new(4);
    for k in 0..200i64 {
        let m = SymMatrix::new(
            2,
            2,
            vec![
                int(&arena, k + 1),
                int(&arena, 1),
                int(&arena, -1),
                int(&arena, k + 2),
            ],
        );
        let before = arena.base_big.len();
        let _ = symbolic::det(&arena, &m);
        let _ = symbolic::charpoly(&arena, &m, int(&arena, 0));
        let _ = symbolic::solve(&arena, &m, &[int(&arena, k), int(&arena, 1)]);
        let _ = symbolic::rref(&arena, &m);
        assert_eq!(
            arena.base_big.len(),
            before,
            "base_big grew in symbolic call {k}"
        );
    }
}

#[test]
fn five_by_five_symbolic_inverse_and_cayley_hamilton() {
    let a = Arena::new(4);
    let p = sym(&a, "p");
    let q = sym(&a, "q");
    let n = 5;
    let mut entries = vec![ExprId::ZERO; n * n];
    for i in 0..n {
        entries[i * n + i] = if i == 0 {
            p
        } else if i == 1 {
            q
        } else {
            int(&a, i as i64 + 1)
        };
        if i + 1 < n {
            entries[i * n + i + 1] = int(&a, 1);
            entries[(i + 1) * n + i] = int(&a, 1);
        }
    }
    let m = SymMatrix::new(n, n, entries);
    let inv = symbolic::inv(&a, &m).expect("invertible tridiagonal matrix");
    let prod = mat_mul(&a, &m, &inv);
    for i in 0..n {
        for j in 0..n {
            let want = if i == j { ExprId::ONE } else { ExprId::ZERO };
            assert!(
                symbolic::is_zero_rational_expr(&a, sub(&a, prod.get(i, j), want)),
                "A*A^-1 entry ({i},{j}) is not the identity"
            );
        }
    }
    let coeffs = symbolic::charpoly_coeffs(&a, &m);
    assert_eq!(coeffs.len(), n + 1);
    assert_eq!(coeffs[0], ExprId::ONE);
    let mut powers = vec![SymMatrix::identity(&a, n)];
    for k in 1..=n {
        let next = mat_mul(&a, &m, &powers[k - 1]);
        powers.push(next);
    }
    let mut acc = SymMatrix::zeros(&a, n, n);
    for (i, &cf) in coeffs.iter().enumerate() {
        let power = &powers[n - i];
        for r in 0..n {
            for c in 0..n {
                let term = if cf == ExprId::ZERO {
                    ExprId::ZERO
                } else {
                    mul(&a, &[cf, power.get(r, c)])
                };
                let idx = r * n + c;
                acc.entries[idx] = add(&a, &[acc.entries[idx], term]);
            }
        }
    }
    for e in acc.entries.iter() {
        assert!(
            symbolic::is_zero_rational_expr(&a, *e),
            "Cayley-Hamilton failed"
        );
    }
}

#[test]
fn symbolic_rectangular_edge_cases() {
    let a = Arena::new(4);
    let empty = SymMatrix::new(0, 0, Vec::new());
    assert_eq!(symbolic::det(&a, &empty), ExprId::ONE);
    assert_eq!(symbolic::charpoly(&a, &empty, int(&a, 0)), ExprId::ONE);
    assert!(symbolic::inv(&a, &empty).is_some());
    let (r, pivots) = symbolic::rref(&a, &empty);
    assert_eq!((r.rows, r.cols, pivots.len()), (0, 0, 0));
    assert_eq!(symbolic::solve(&a, &empty, &[]), Some(Vec::new()));
    assert!(symbolic::nullspace(&a, &empty).is_empty());

    let zero_rows = SymMatrix::new(0, 3, Vec::new());
    let (r, pivots) = symbolic::rref(&a, &zero_rows);
    assert_eq!((r.rows, r.cols, pivots.len()), (0, 3, 0));
    // Strict solve requires a square, full-rank coefficient matrix; a 0x3
    // system is underdetermined, so the general solver must not invent one
    // particular solution.
    assert_eq!(symbolic::solve(&a, &zero_rows, &[]), None);
    let gj = symbolic::gauss_jordan_solve(&a, &zero_rows, &[]).unwrap();
    assert_eq!((gj.solution.rows, gj.params.rows), (3, 3));
    assert_eq!(gj.free_columns, vec![0, 1, 2]);
    assert_eq!(symbolic::nullspace(&a, &zero_rows).len(), 3);

    let zero_cols = SymMatrix::new(3, 0, Vec::new());
    assert_eq!(symbolic::solve(&a, &zero_cols, &[ExprId::ZERO; 3]), None);
    assert_eq!(
        symbolic::solve(&a, &zero_cols, &[ExprId::ONE, ExprId::ZERO, ExprId::ZERO]),
        None
    );
    let gj = symbolic::gauss_jordan_solve(&a, &zero_cols, &[ExprId::ZERO; 3]).unwrap();
    assert_eq!((gj.solution.rows, gj.params.rows), (0, 0));
    assert!(symbolic::nullspace(&a, &zero_cols).is_empty());
}

#[test]
fn strict_solve_and_gauss_jordan_parametrises_free_columns() {
    let a = Arena::new(4);
    let one = int(&a, 1);
    let two = int(&a, 2);
    let singular = matrix(
        &a,
        2,
        2,
        &[&[one.clone(), one.clone()], &[one.clone(), one.clone()]],
    );
    // `x + y = 1` has infinitely many solutions: a full-rank solver must not
    // return one arbitrary point.
    assert_eq!(
        symbolic::solve(&a, &singular, &[one.clone(), one.clone()]),
        None
    );
    let gj = symbolic::gauss_jordan_solve(&a, &singular, &[one.clone(), one.clone()]).unwrap();
    assert_eq!(gj.free_columns, vec![1]);
    assert_eq!((gj.solution.rows, gj.solution.cols), (2, 1));
    assert_eq!((gj.params.rows, gj.params.cols), (1, 1));
    let tau = gj.params.get(0, 0);
    assert_eq!(gj.solution.get(1, 0), tau);
    assert_eq!(gj.solution.get(0, 0), sub(&a, one.clone(), tau));

    assert_eq!(
        symbolic::gauss_jordan_solve(&a, &singular, &[one, two]).unwrap_err(),
        symbolic::GaussJordanError::Inconsistent
    );

    // A non-square strict solve is rejected even when consistent.
    let wide = SymMatrix::new(1, 2, vec![one.clone(), one]);
    assert_eq!(symbolic::solve(&a, &wide, &[int(&a, 1)]), None);
}

#[test]
fn full_rank_symbolic_solve_is_accepted() {
    let a = Arena::new(4);
    let r1 = sym(&a, "R1");
    let r2 = sym(&a, "R2");
    let one = int(&a, 1);
    let m = matrix(&a, 2, 2, &[&[r1.clone(), one.clone()], &[one.clone(), r2]]);
    let sol = symbolic::solve(&a, &m, &[one.clone(), one]).unwrap();
    assert_eq!(sol.len(), 2);
    assert!(!sol.iter().any(|&v| v == ExprId::ZERO));
}

#[test]
fn four_by_four_symbolic_parameter_identity() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let c = sym(&arena, "c");
    let one = int(&arena, 1);
    let two = int(&arena, 2);
    let three = int(&arena, 3);
    let four = int(&arena, 4);
    let zero = int(&arena, 0);
    let m = matrix(
        &arena,
        4,
        4,
        &[
            &[a, one, zero, two],
            &[one, b, three, zero],
            &[zero, two, c, one],
            &[three, zero, one, four],
        ],
    );
    let det = symbolic::det(&arena, &m);
    assert_ne!(det, ExprId::ZERO);
    let inv = symbolic::inv(&arena, &m).expect("parameter matrix is invertible");
    let prod = mat_mul(&arena, &m, &inv);
    for i in 0..4 {
        for j in 0..4 {
            let want = if i == j { ExprId::ONE } else { ExprId::ZERO };
            assert!(
                symbolic::is_zero_rational_expr(&arena, sub(&arena, prod.get(i, j), want)),
                "4x4 A*A^-1 entry ({i},{j}) is not the identity"
            );
        }
    }
    // det(A) * det(A^-1) = 1, another exact rational-function identity.
    let det_inv = symbolic::det(&arena, &inv);
    let product = mul(&arena, &[det, det_inv]);
    assert!(symbolic::is_zero_rational_expr(
        &arena,
        sub(&arena, product, ExprId::ONE)
    ));
}
