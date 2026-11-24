//! Exact integer matrix normal forms: row Hermite normal form, Smith normal
//! form, and LLL lattice basis reduction.
//!
//! Everything is computed over arbitrary-precision integers (`malachite-nz`);
//! LLL's Gram–Schmidt data is exact `BigVal` rational arithmetic, so there is
//! no floating-point drift on ill-conditioned lattices.

use malachite_base::num::arithmetic::traits::{DivMod, UnsignedAbs};
use malachite_nz::integer::Integer;
use zym_core::BigVal;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntMatrix {
    pub rows: usize,
    pub cols: usize,
    /// Row-major entries.
    pub data: Vec<Integer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntFormsError {
    NotSquare,
    DependentBasis,
    InvalidDelta,
    EmptyBasis,
}

impl IntMatrix {
    pub fn new(rows: usize, cols: usize, data: Vec<Integer>) -> Self {
        assert_eq!(data.len(), rows * cols, "entry count mismatch");
        Self { rows, cols, data }
    }

    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![Integer::from(0u32); rows * cols],
        }
    }

    pub fn identity(n: usize) -> Self {
        let mut m = Self::zeros(n, n);
        for i in 0..n {
            m.data[i * n + i] = Integer::from(1u32);
        }
        m
    }

    pub fn from_i64(rows: usize, cols: usize, values: &[i64]) -> Self {
        assert_eq!(values.len(), rows * cols);
        Self {
            rows,
            cols,
            data: values.iter().map(|&v| Integer::from(v)).collect(),
        }
    }

    pub fn from_rows(rows: &[Vec<i64>]) -> Self {
        let r = rows.len();
        let c = rows.first().map(|x| x.len()).unwrap_or(0);
        let mut data = Vec::with_capacity(r * c);
        for row in rows {
            assert_eq!(row.len(), c);
            data.extend(row.iter().map(|&v| Integer::from(v)));
        }
        Self {
            rows: r,
            cols: c,
            data,
        }
    }

    #[inline]
    pub fn get(&self, r: usize, c: usize) -> &Integer {
        &self.data[r * self.cols + c]
    }

    #[inline]
    pub fn set(&mut self, r: usize, c: usize, v: Integer) {
        self.data[r * self.cols + c] = v;
    }

    pub fn is_zero(&self) -> bool {
        self.data.iter().all(|v| *v == 0)
    }

    pub fn row_sub_multiple(&mut self, dst: usize, src: usize, q: &Integer) {
        if *q == 0 {
            return;
        }
        for c in 0..self.cols {
            let v = &self.data[dst * self.cols + c] - q * &self.data[src * self.cols + c];
            self.data[dst * self.cols + c] = v;
        }
    }

    pub fn col_sub_multiple(&mut self, dst: usize, src: usize, q: &Integer) {
        if *q == 0 {
            return;
        }
        for r in 0..self.rows {
            let v = &self.data[r * self.cols + dst] - q * &self.data[r * self.cols + src];
            self.data[r * self.cols + dst] = v;
        }
    }

    pub fn swap_rows(&mut self, a: usize, b: usize) {
        if a == b {
            return;
        }
        for c in 0..self.cols {
            self.data.swap(a * self.cols + c, b * self.cols + c);
        }
    }

    pub fn swap_cols(&mut self, a: usize, b: usize) {
        if a == b {
            return;
        }
        for r in 0..self.rows {
            self.data.swap(r * self.cols + a, r * self.cols + b);
        }
    }

    pub fn neg_row(&mut self, r: usize) {
        for c in 0..self.cols {
            let v = -&self.data[r * self.cols + c];
            self.data[r * self.cols + c] = v;
        }
    }

    pub fn add_row(&mut self, dst: usize, src: usize) {
        let one = Integer::from(1u32);
        self.row_sub_multiple(dst, src, &(-one));
    }

    pub fn mul(&self, other: &Self) -> Self {
        assert_eq!(self.cols, other.rows, "dimension mismatch");
        let mut out = Self::zeros(self.rows, other.cols);
        for i in 0..self.rows {
            for k in 0..self.cols {
                let a = &self.data[i * self.cols + k];
                if *a == 0 {
                    continue;
                }
                for j in 0..other.cols {
                    let b = &other.data[k * other.cols + j];
                    if *b == 0 {
                        continue;
                    }
                    let idx = i * other.cols + j;
                    out.data[idx] = &out.data[idx] + a * b;
                }
            }
        }
        out
    }

    /// Exact Bareiss determinant; `None` for non-square matrices.
    pub fn det(&self) -> Option<Integer> {
        if self.rows != self.cols {
            return None;
        }
        let n = self.rows;
        if n == 0 {
            return Some(Integer::from(1u32));
        }
        let mut a = self.data.clone();
        let mut prev = Integer::from(1u32);
        let mut sign = Integer::from(1u32);
        for k in 0..n - 1 {
            if a[k * n + k] == 0 {
                let mut found = None;
                for i in k + 1..n {
                    if a[i * n + k] != 0 {
                        found = Some(i);
                        break;
                    }
                }
                let Some(i) = found else {
                    return Some(Integer::from(0u32));
                };
                for c in 0..n {
                    a.swap(k * n + c, i * n + c);
                }
                sign = -sign;
            }
            let pivot = a[k * n + k].clone();
            for i in k + 1..n {
                for j in k + 1..n {
                    let num = &pivot * &a[i * n + j] - &a[i * n + k] * &a[k * n + j];
                    a[i * n + j] = num / &prev;
                }
            }
            prev = pivot;
        }
        Some(&a[(n - 1) * n + (n - 1)] * sign)
    }
}

fn div_rem_pos(a: &Integer, b: &Integer) -> (Integer, Integer) {
    debug_assert!(*b > 0);
    let (mut q, mut r) = a.div_mod(b);
    if r < 0 {
        q -= Integer::from(1u32);
        r += b;
    }
    (q, r)
}

/// Row Hermite normal form.
///
/// Convention: `H = U A` is in row echelon form with strictly increasing pivot
/// columns, every pivot is positive, entries below a pivot are zero, and the
/// entries above a pivot in its column are reduced modulo the pivot into
/// `[0, pivot)`. `U` is unimodular (`|det U| = 1` for non-empty square `U`).
pub fn hnf(a: &IntMatrix) -> (IntMatrix, IntMatrix) {
    let mut h = a.clone();
    let mut u = IntMatrix::identity(a.rows);
    let mut row = 0usize;
    for col in 0..a.cols {
        if row >= a.rows {
            break;
        }
        let mut pivot_row = None;
        for i in row..a.rows {
            if *h.get(i, col) != 0 {
                pivot_row = Some(i);
                break;
            }
        }
        let Some(pi) = pivot_row else { continue };
        h.swap_rows(row, pi);
        u.swap_rows(row, pi);
        loop {
            if *h.get(row, col) < 0 {
                h.neg_row(row);
                u.neg_row(row);
            }
            let pivot = h.get(row, col).clone();
            let mut restart = false;
            for i in row + 1..a.rows {
                let v = h.get(i, col).clone();
                if v == 0 {
                    continue;
                }
                let (q, r) = div_rem_pos(&v, &pivot);
                h.row_sub_multiple(i, row, &q);
                u.row_sub_multiple(i, row, &q);
                if r != 0 {
                    h.swap_rows(row, i);
                    u.swap_rows(row, i);
                    restart = true;
                    break;
                }
            }
            if restart {
                continue;
            }
            // Below the pivot is clear; reduce the entries above it.
            if *h.get(row, col) < 0 {
                h.neg_row(row);
                u.neg_row(row);
            }
            let pivot = h.get(row, col).clone();
            for i in 0..row {
                let v = h.get(i, col).clone();
                if v == 0 {
                    continue;
                }
                let (q, _) = div_rem_pos(&v, &pivot);
                h.row_sub_multiple(i, row, &q);
                u.row_sub_multiple(i, row, &q);
            }
            break;
        }
        row += 1;
    }
    (h, u)
}

/// Smith normal form: `S = U A V` with `S` diagonal, non-negative diagonal
/// entries, and `d_1 | d_2 | ... | d_r`; `U` and `V` are unimodular.
pub fn snf(a: &IntMatrix) -> (IntMatrix, IntMatrix, IntMatrix) {
    let m = a.rows;
    let n = a.cols;
    let mut s = a.clone();
    let mut u = IntMatrix::identity(m);
    let mut v = IntMatrix::identity(n);
    let kmax = m.min(n);
    for k in 0..kmax {
        let mut pivot = None;
        'search: for i in k..m {
            for j in k..n {
                if *s.get(i, j) != 0 {
                    pivot = Some((i, j));
                    break 'search;
                }
            }
        }
        let Some((pi, pj)) = pivot else { break };
        s.swap_rows(k, pi);
        u.swap_rows(k, pi);
        s.swap_cols(k, pj);
        v.swap_cols(k, pj);

        loop {
            if *s.get(k, k) < 0 {
                s.neg_row(k);
                u.neg_row(k);
            }
            let mut restart = false;
            // Clear column k below the pivot.
            for i in k + 1..m {
                let val = s.get(i, k).clone();
                if val == 0 {
                    continue;
                }
                let p = s.get(k, k).clone();
                let (q, r) = div_rem_pos(&val, &p);
                s.row_sub_multiple(i, k, &q);
                u.row_sub_multiple(i, k, &q);
                if r != 0 {
                    s.swap_rows(k, i);
                    u.swap_rows(k, i);
                    restart = true;
                    break;
                }
            }
            if restart {
                continue;
            }
            // Clear row k right of the pivot.
            for j in k + 1..n {
                let val = s.get(k, j).clone();
                if val == 0 {
                    continue;
                }
                let p = s.get(k, k).clone();
                let (q, r) = div_rem_pos(&val, &p);
                s.col_sub_multiple(j, k, &q);
                v.col_sub_multiple(j, k, &q);
                if r != 0 {
                    s.swap_cols(k, j);
                    v.swap_cols(k, j);
                    restart = true;
                    break;
                }
            }
            if restart {
                continue;
            }
            if *s.get(k, k) < 0 {
                s.neg_row(k);
                u.neg_row(k);
            }
            let p = s.get(k, k).clone();
            let mut bad = None;
            'check: for i in k + 1..m {
                for j in k + 1..n {
                    if s.get(i, j).clone() % &p != 0 {
                        bad = Some(i);
                        break 'check;
                    }
                }
            }
            if let Some(i) = bad {
                // `row_k += row_i` introduces a non-divisible entry into row
                // k; the Euclidean clears above then reduce the pivot to a
                // gcd, restoring the divisibility chain.
                s.add_row(k, i);
                u.add_row(k, i);
                continue;
            }
            break;
        }
    }
    for k in 0..kmax {
        if *s.get(k, k) < 0 {
            s.neg_row(k);
            u.neg_row(k);
        }
    }
    (s, u, v)
}

struct GramSchmidt {
    mu: Vec<Vec<BigVal>>,
    bnorm: Vec<BigVal>,
}

fn dot(a: &[BigVal], b: &[BigVal]) -> BigVal {
    let mut acc = BigVal::zero();
    for (x, y) in a.iter().zip(b.iter()) {
        acc = acc.add_ref(&x.mul_ref(y));
    }
    acc
}

fn gram_schmidt(basis: &IntMatrix) -> Result<GramSchmidt, IntFormsError> {
    let n = basis.rows;
    let mut bstar: Vec<Vec<BigVal>> = Vec::with_capacity(n);
    let mut mu = vec![vec![BigVal::zero(); n]; n];
    let mut bnorm = vec![BigVal::zero(); n];
    for i in 0..n {
        let mut star: Vec<BigVal> = (0..basis.cols)
            .map(|c| BigVal::from_integer(basis.get(i, c).clone()))
            .collect();
        for j in 0..i {
            let m = dot(&star, &bstar[j])
                .div(&bnorm[j])
                .ok_or(IntFormsError::DependentBasis)?;
            for k in 0..basis.cols {
                let sub = m.mul_ref(&bstar[j][k]);
                star[k] = star[k].sub_ref(&sub);
            }
            mu[i][j] = m;
        }
        let norm = dot(&star, &star);
        if norm.is_zero() {
            return Err(IntFormsError::DependentBasis);
        }
        bnorm[i] = norm;
        bstar.push(star);
    }
    Ok(GramSchmidt { mu, bnorm })
}

fn nearest_integer(x: &BigVal) -> Integer {
    // floor(x + 1/2)
    let num = &x.num * Integer::from(2u32) + &x.den;
    let den = &x.den * Integer::from(2u32);
    div_rem_pos(&num, &den).0
}

#[derive(Clone, Debug)]
pub struct LllResult {
    pub basis: IntMatrix,
    pub transform: IntMatrix,
}

/// Standard LLL reduction with `delta = 3/4`.
///
/// Basis vectors are the **rows** of `basis`; columns are coordinates. The
/// returned `basis` rows are the reduced vectors and `transform` is the
/// unimodular matrix with `basis_out = transform * basis_in`.
pub fn lll(basis: &IntMatrix) -> Result<LllResult, IntFormsError> {
    lll_with_delta(basis, 3, 4)
}

/// LLL reduction with an exact rational `delta = delta_num / delta_den`.
pub fn lll_with_delta(
    basis: &IntMatrix,
    delta_num: i64,
    delta_den: i64,
) -> Result<LllResult, IntFormsError> {
    if basis.rows == 0 {
        return Err(IntFormsError::EmptyBasis);
    }
    if delta_den <= 0 || delta_num <= 0 {
        return Err(IntFormsError::InvalidDelta);
    }
    let delta = BigVal::from_i128_parts(delta_num as i128, delta_den as i128)
        .ok_or(IntFormsError::InvalidDelta)?;
    let quarter = BigVal::from_i128_parts(1, 4).expect("valid");
    let one = BigVal::one();
    if delta.cmp_val(&quarter) != std::cmp::Ordering::Greater
        || delta.cmp_val(&one) != std::cmp::Ordering::Less
    {
        return Err(IntFormsError::InvalidDelta);
    }
    let n = basis.rows;
    let mut b = basis.clone();
    let mut u = IntMatrix::identity(n);
    let mut gs = gram_schmidt(&b)?;
    let half = BigVal::from_i128_parts(1, 2).expect("valid");
    let neg_half = half.neg();
    let mut k = 1usize;
    while k < n {
        for j in (0..k).rev() {
            let mu = gs.mu[k][j].clone();
            if mu.cmp_val(&half) == std::cmp::Ordering::Greater
                || mu.cmp_val(&neg_half) == std::cmp::Ordering::Less
            {
                let q = nearest_integer(&mu);
                if q != 0 {
                    b.row_sub_multiple(k, j, &q);
                    u.row_sub_multiple(k, j, &q);
                    gs = gram_schmidt(&b)?;
                }
            }
        }
        let mu = gs.mu[k][k - 1].clone();
        let lhs = gs.bnorm[k].clone();
        let rhs = delta.sub_ref(&mu.mul_ref(&mu)).mul_ref(&gs.bnorm[k - 1]);
        if lhs.cmp_val(&rhs) != std::cmp::Ordering::Less {
            k += 1;
        } else {
            b.swap_rows(k, k - 1);
            u.swap_rows(k, k - 1);
            gs = gram_schmidt(&b)?;
            k = if k > 1 { k - 1 } else { 1 };
        }
    }
    Ok(LllResult {
        basis: b,
        transform: u,
    })
}

/// Absolute value of a determinant (used by the verification tests).
pub fn abs_det(m: &IntMatrix) -> Option<Integer> {
    m.det().map(|d| Integer::from(d.unsigned_abs()))
}
