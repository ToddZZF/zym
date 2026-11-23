//! Dense matrices over `Coeff8` with exact integer helpers.

use malachite_nz::integer::Integer;
use zym_core::{BigArena, Coeff8};

use crate::crt::{coeff_to_integer, integer_to_coeff8};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DenseMatrix {
    pub rows: usize,
    pub cols: usize,
    /// Row-major storage.
    pub data: Vec<Coeff8>,
}

impl DenseMatrix {
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![Coeff8::ZERO; rows * cols],
        }
    }

    pub fn identity(n: usize) -> Self {
        let mut m = Self::zeros(n, n);
        for i in 0..n {
            m.data[i * n + i] = Coeff8::ONE;
        }
        m
    }

    pub fn from_i64(rows: usize, cols: usize, values: &[i64]) -> Self {
        assert_eq!(values.len(), rows * cols, "matrix data length mismatch");
        Self {
            rows,
            cols,
            data: values
                .iter()
                .map(|&v| Coeff8::from_small_int_const(v))
                .collect(),
        }
    }

    pub fn from_rows(values: &[&[i64]]) -> Self {
        let rows = values.len();
        let cols = values.first().map(|r| r.len()).unwrap_or(0);
        for r in values {
            assert_eq!(r.len(), cols, "ragged matrix");
        }
        let mut data = Vec::with_capacity(rows * cols);
        for r in values {
            for &v in *r {
                data.push(Coeff8::from_small_int_const(v));
            }
        }
        Self { rows, cols, data }
    }

    pub fn from_integer(rows: usize, cols: usize, values: Vec<Integer>, big: &BigArena) -> Self {
        assert_eq!(values.len(), rows * cols, "matrix data length mismatch");
        Self {
            rows,
            cols,
            data: values
                .into_iter()
                .map(|v| integer_to_coeff8(v, big))
                .collect(),
        }
    }

    #[inline]
    pub fn get(&self, r: usize, c: usize) -> Coeff8 {
        self.data[r * self.cols + c]
    }

    #[inline]
    pub fn set(&mut self, r: usize, c: usize, v: Coeff8) {
        self.data[r * self.cols + c] = v;
    }

    pub fn to_integer(&self, big: &BigArena) -> Option<Vec<Integer>> {
        self.data
            .iter()
            .map(|&c| coeff_to_integer(c, big))
            .collect()
    }

    pub fn transpose(&self) -> Self {
        let mut out = Self::zeros(self.cols, self.rows);
        for r in 0..self.rows {
            for c in 0..self.cols {
                out.set(c, r, self.get(r, c));
            }
        }
        out
    }

    pub fn mul(&self, rhs: &Self, big: &BigArena) -> Self {
        assert_eq!(self.cols, rhs.rows, "matrix dimensions do not match");
        let mut out = Self::zeros(self.rows, rhs.cols);
        for i in 0..self.rows {
            for k in 0..self.cols {
                let a = self.get(i, k);
                if a.is_zero(big) {
                    continue;
                }
                for j in 0..rhs.cols {
                    let b = rhs.get(k, j);
                    if !b.is_zero(big) {
                        let cur = out.get(i, j);
                        out.set(i, j, cur.add(a.mul(b, big), big));
                    }
                }
            }
        }
        out
    }

    pub fn mul_scalar(&self, c: Coeff8, big: &BigArena) -> Self {
        Self {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().map(|&v| v.mul(c, big)).collect(),
        }
    }

    pub fn add(&self, rhs: &Self, big: &BigArena) -> Self {
        assert_eq!((self.rows, self.cols), (rhs.rows, rhs.cols));
        Self {
            rows: self.rows,
            cols: self.cols,
            data: self
                .data
                .iter()
                .zip(rhs.data.iter())
                .map(|(&a, &b)| a.add(b, big))
                .collect(),
        }
    }

    pub fn sub(&self, rhs: &Self, big: &BigArena) -> Self {
        assert_eq!((self.rows, self.cols), (rhs.rows, rhs.cols));
        Self {
            rows: self.rows,
            cols: self.cols,
            data: self
                .data
                .iter()
                .zip(rhs.data.iter())
                .map(|(&a, &b)| a.sub(b, big))
                .collect(),
        }
    }

    pub fn neg(&self, big: &BigArena) -> Self {
        Self {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().map(|&v| v.neg(big)).collect(),
        }
    }

    pub fn content_eq(&self, rhs: &Self, big: &BigArena) -> bool {
        self.rows == rhs.rows
            && self.cols == rhs.cols
            && self
                .data
                .iter()
                .zip(rhs.data.iter())
                .all(|(&a, &b)| a.content_eq(b, big))
    }

    /// Cofactor matrix entry: the determinant of the submatrix with row `r`
    /// and column `c` removed.
    pub fn minor(&self, r: usize, c: usize) -> Self {
        let mut out = Self::zeros(self.rows - 1, self.cols - 1);
        let mut rr = 0;
        for i in 0..self.rows {
            if i == r {
                continue;
            }
            let mut cc = 0;
            for j in 0..self.cols {
                if j == c {
                    continue;
                }
                out.set(rr, cc, self.get(i, j));
                cc += 1;
            }
            rr += 1;
        }
        out
    }

    pub fn is_square(&self) -> bool {
        self.rows == self.cols
    }
}

/// Verifies `A * X == den * B` exactly.
pub fn certify_solution(
    a: &DenseMatrix,
    b: &DenseMatrix,
    x: &DenseMatrix,
    den: Coeff8,
    big: &BigArena,
) -> bool {
    if a.cols != x.rows || x.cols != b.cols || a.rows != b.rows {
        return false;
    }
    let lhs = a.mul(x, big);
    let rhs = b.mul_scalar(den, big);
    lhs.content_eq(&rhs, big)
}
