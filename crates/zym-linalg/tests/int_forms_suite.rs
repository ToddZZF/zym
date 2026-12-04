//! HNF / SNF / LLL invariants over exact integers.

use malachite_nz::integer::Integer;
use zym_core::BigVal;
use zym_linalg::int_forms::{abs_det, hnf, lll, lll_with_delta, snf, IntFormsError, IntMatrix};

fn assert_unimodular(m: &IntMatrix) {
    if m.rows == 0 {
        return;
    }
    assert_eq!(
        abs_det(m),
        Some(Integer::from(1u32)),
        "matrix is not unimodular: {m:?}"
    );
}

#[test]
fn hnf_invariants_square_rectangular_and_rank_deficient() {
    let cases = vec![
        IntMatrix::from_rows(&[vec![2, 4, 6], vec![3, 5, 7], vec![1, 9, 2]]),
        IntMatrix::from_rows(&[vec![2, 4, 6, 8], vec![3, 5, 7, 9], vec![5, 9, 13, 17]]),
        IntMatrix::from_rows(&[vec![4, 8], vec![6, 12], vec![-2, -4]]),
        IntMatrix::from_rows(&[vec![-3, 0, 6], vec![0, 0, 0], vec![5, 10, -15]]),
    ];
    for a in cases {
        let (h, u) = hnf(&a);
        assert_eq!(u.mul(&a), h, "U A != H");
        assert_unimodular(&u);
        let mut last_pivot = None;
        for r in 0..h.rows {
            let mut pivot_col = None;
            for c in 0..h.cols {
                if *h.get(r, c) != 0 {
                    pivot_col = Some(c);
                    break;
                }
            }
            let Some(c) = pivot_col else { continue };
            if let Some(prev) = last_pivot {
                assert!(c > prev, "pivot columns are not increasing");
            }
            last_pivot = Some(c);
            let p = h.get(r, c).clone();
            assert!(p > 0, "pivot is not positive");
            for i in r + 1..h.rows {
                assert_eq!(*h.get(i, c), 0, "entry below pivot is not zero");
            }
            for i in 0..r {
                let v = h.get(i, c).clone();
                assert!(
                    v >= 0 && v < p,
                    "entry above pivot is not reduced into [0,pivot)"
                );
            }
        }
    }
}

#[test]
fn snf_invariants_and_divisibility_chain() {
    let cases = vec![
        IntMatrix::from_rows(&[vec![2, 4, 4], vec![-6, 6, 12], vec![10, -4, -16]]),
        IntMatrix::from_rows(&[vec![2, 4, 4, 8], vec![6, 6, 12, 0], vec![10, -4, -16, 2]]),
        IntMatrix::from_rows(&[vec![6, 0], vec![0, 0], vec![0, 9], vec![0, 0]]),
        IntMatrix::from_rows(&[vec![0, 0, 0]]),
    ];
    for a in cases {
        let (s, u, v) = snf(&a);
        let uav = u.mul(&a).mul(&v);
        assert_eq!(uav, s, "U A V != S");
        assert_unimodular(&u);
        assert_unimodular(&v);
        let r = a.rows.min(a.cols);
        for i in 0..s.rows {
            for j in 0..s.cols {
                if i != j {
                    assert_eq!(*s.get(i, j), 0, "S is not diagonal");
                }
            }
        }
        for i in 0..r {
            let d = s.get(i, i).clone();
            assert!(d >= 0, "negative diagonal entry");
            if i + 1 < r {
                let next = s.get(i + 1, i + 1).clone();
                if d == 0 {
                    assert_eq!(next, 0, "zero divisor followed by non-zero entry");
                } else {
                    assert_eq!(next.clone() % d, 0, "divisibility chain broken");
                }
            }
        }
    }
}

fn dot(a: &[BigVal], b: &[BigVal]) -> BigVal {
    let mut acc = BigVal::zero();
    for (x, y) in a.iter().zip(b.iter()) {
        acc = acc.add_borrowed(&x.mul_borrowed(y));
    }
    acc
}

struct Gs {
    mu: Vec<Vec<BigVal>>,
    bnorm: Vec<BigVal>,
}

fn gram_schmidt(b: &IntMatrix) -> Gs {
    let n = b.rows;
    let mut bstar: Vec<Vec<BigVal>> = Vec::new();
    let mut mu = vec![vec![BigVal::zero(); n]; n];
    let mut bnorm = vec![BigVal::zero(); n];
    for i in 0..n {
        let mut star: Vec<BigVal> = (0..b.cols)
            .map(|c| BigVal::from_integer(b.get(i, c).clone()))
            .collect();
        for j in 0..i {
            let m = dot(&star, &bstar[j]).div(&bnorm[j]).expect("independent");
            for k in 0..b.cols {
                let sub = m.mul_borrowed(&bstar[j][k]);
                star[k] = star[k].sub_borrowed(&sub);
            }
            mu[i][j] = m;
        }
        bnorm[i] = dot(&star, &star);
        bstar.push(star);
    }
    Gs { mu, bnorm }
}

fn assert_lll_reduced(b: &IntMatrix, delta_num: i64, delta_den: i64) {
    let gs = gram_schmidt(b);
    let half = BigVal::from_i128_parts(1, 2).unwrap();
    let neg_half = half.neg();
    let delta = BigVal::from_i128_parts(delta_num as i128, delta_den as i128).unwrap();
    for k in 0..b.rows {
        for j in 0..k {
            let mu = &gs.mu[k][j];
            assert!(
                mu.cmp_val(&half) != std::cmp::Ordering::Greater
                    && mu.cmp_val(&neg_half) != std::cmp::Ordering::Less,
                "size reduction failed at ({k},{j})"
            );
        }
        if k > 0 {
            let mu = &gs.mu[k][k - 1];
            let lhs = gs.bnorm[k].clone();
            let rhs = delta
                .sub_borrowed(&mu.mul_borrowed(mu))
                .mul_borrowed(&gs.bnorm[k - 1]);
            assert!(
                lhs.cmp_val(&rhs) != std::cmp::Ordering::Less,
                "Lovasz condition failed at {k}"
            );
        }
    }
}

#[test]
fn lll_reduces_ill_conditioned_knapsack_lattices() {
    let cases = vec![
        IntMatrix::from_rows(&[
            vec![1, 0, 0, 0, 1_000_003],
            vec![0, 1, 0, 0, 2_000_003],
            vec![0, 0, 1, 0, 3_000_017],
            vec![0, 0, 0, 1, 4_000_037],
        ]),
        IntMatrix::from_rows(&[
            vec![1, 0, 0, 0, 0, 123_456_789],
            vec![0, 1, 0, 0, 0, 987_654_321],
            vec![0, 0, 1, 0, 0, 555_555_555],
            vec![0, 0, 0, 1, 0, 314_159_265],
            vec![0, 0, 0, 0, 1, 271_828_183],
        ]),
    ];
    for a in cases {
        let res = lll(&a).expect("independent basis");
        assert_eq!(res.transform.mul(&a), res.basis, "B' != U B");
        assert_unimodular(&res.transform);
        assert_lll_reduced(&res.basis, 3, 4);
        // The reduced basis must be no worse in max norm than the input.
        let max_norm = |m: &IntMatrix| {
            m.data
                .iter()
                .map(|v| {
                    let s = v.to_string();
                    s.trim_start_matches('-').len()
                })
                .max()
                .unwrap_or(0)
        };
        assert!(max_norm(&res.basis) <= max_norm(&a));
    }
}

#[test]
fn lll_custom_delta_and_validation() {
    let a = IntMatrix::from_rows(&[
        vec![1, 0, 0, 0, 10],
        vec![0, 1, 0, 0, 20],
        vec![0, 0, 1, 0, 30],
        vec![0, 0, 0, 1, 40],
    ]);
    let res = lll_with_delta(&a, 99, 100).expect("valid delta");
    assert_eq!(res.transform.mul(&a), res.basis);
    assert_lll_reduced(&res.basis, 99, 100);
    assert!(matches!(
        lll_with_delta(&a, 1, 5),
        Err(IntFormsError::InvalidDelta)
    ));
    let dependent = IntMatrix::from_rows(&[vec![1, 2], vec![2, 4]]);
    assert!(matches!(
        lll(&dependent),
        Err(IntFormsError::DependentBasis)
    ));
}

#[test]
fn hnf_and_snf_leak_no_floating_point_but_exact_bigints() {
    // Large entries exercise the arbitrary-precision paths.
    let big = 10i64.pow(18);
    let a = IntMatrix::from_rows(&[
        vec![big, big + 1, 3],
        vec![big + 7, big - 5, 11],
        vec![0, big + 13, big - 17],
    ]);
    let (h, u) = hnf(&a);
    assert_eq!(u.mul(&a), h);
    assert_unimodular(&u);
    let (s, u2, v2) = snf(&a);
    assert_eq!(u2.mul(&a).mul(&v2), s);
    assert_unimodular(&u2);
    assert_unimodular(&v2);
    assert_ne!(a.det().unwrap(), Integer::from(0u32));
}

#[test]
fn int_forms_empty_matrices() {
    let a = IntMatrix::zeros(0, 3);
    let (h, u) = hnf(&a);
    assert_eq!((h.rows, h.cols, u.rows, u.cols), (0, 3, 0, 0));
    let (s, u2, v2) = snf(&a);
    assert_eq!((s.rows, s.cols), (0, 3));
    assert_eq!((u2.rows, u2.cols, v2.rows, v2.cols), (0, 0, 3, 3));
    assert_unimodular(&v2);

    let b = IntMatrix::zeros(3, 0);
    let (h, u) = hnf(&b);
    assert_eq!((h.rows, h.cols, u.rows, u.cols), (3, 0, 3, 3));
    assert_unimodular(&u);
    let (s, u2, v2) = snf(&b);
    assert_eq!((s.rows, s.cols), (3, 0));
    assert_eq!((u2.rows, u2.cols, v2.rows, v2.cols), (3, 3, 0, 0));
    assert_unimodular(&u2);
}
