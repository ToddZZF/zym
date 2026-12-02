//! Compressed sparse row matrix, generic over the stored scalar.

use std::collections::BTreeSet;

use zym_core::{Coeff8, ExprId};

use crate::sparse::spoly::SPoly;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CsrMatrix<T> {
    pub rows: usize,
    pub cols: usize,
    pub row_ptr: Vec<usize>,
    pub col_idx: Vec<usize>,
    pub values: Vec<T>,
}

impl<T: Clone> CsrMatrix<T> {
    /// Builds from `(row, col, value)` triplets. Entries must be unique and
    /// non-zero; the constructor sorts them into CSR order.
    pub fn from_triplets(rows: usize, cols: usize, mut triplets: Vec<(usize, usize, T)>) -> Self {
        triplets.zym_stable_by_key(|(r, c, _)| (*r, *c));
        for pair in triplets.windows(2) {
            assert!(
                pair[0].0 != pair[1].0 || pair[0].1 != pair[1].1,
                "duplicate CSR entry at ({}, {})",
                pair[0].0,
                pair[0].1
            );
        }
        let mut row_ptr = vec![0usize; rows + 1];
        for (r, _, _) in &triplets {
            assert!(*r < rows, "row index out of range");
            row_ptr[r + 1] += 1;
        }
        for r in 0..rows {
            row_ptr[r + 1] += row_ptr[r];
        }
        let mut col_idx = Vec::with_capacity(triplets.len());
        let mut values = Vec::with_capacity(triplets.len());
        for (_, c, v) in triplets {
            col_idx.push(c);
            values.push(v);
        }
        Self {
            rows,
            cols,
            row_ptr,
            col_idx,
            values,
        }
    }

    pub fn nnz(&self) -> usize {
        self.col_idx.len()
    }

    #[inline]
    pub fn row_range(&self, r: usize) -> std::ops::Range<usize> {
        self.row_ptr[r]..self.row_ptr[r + 1]
    }

    pub fn row_cols(&self, r: usize) -> &[usize] {
        &self.col_idx[self.row_range(r)]
    }

    pub fn row_values(&self, r: usize) -> &[T] {
        &self.values[self.row_range(r)]
    }

    pub fn get(&self, r: usize, c: usize) -> Option<&T> {
        let range = self.row_range(r);
        let pos = self.col_idx[range.clone()].binary_search(&c).ok()?;
        Some(&self.values[range.start + pos])
    }

    /// Row-wise sparsity pattern as ordered column sets.
    pub fn pattern(&self) -> Vec<BTreeSet<usize>> {
        (0..self.rows)
            .map(|r| self.col_idx[self.row_range(r)].iter().copied().collect())
            .collect()
    }

    /// Applies row and column permutations: `out[k, l] = self[row_perm[k],
    /// col_perm[l]]`.
    pub fn permute(&self, row_perm: &[usize], col_perm: &[usize]) -> Self {
        assert_eq!(row_perm.len(), self.rows);
        assert_eq!(col_perm.len(), self.cols);
        let mut inv_col = vec![0usize; self.cols];
        for (p, &c) in col_perm.iter().enumerate() {
            inv_col[c] = p;
        }
        let mut triplets = Vec::with_capacity(self.nnz());
        for (k, &r) in row_perm.iter().enumerate() {
            for i in self.row_range(r) {
                let c = self.col_idx[i];
                triplets.push((k, inv_col[c], self.values[i].clone()));
            }
        }
        triplets.zym_stable_by_key(|(r, c, _)| (*r, *c));
        let mut row_ptr = vec![0usize; self.rows + 1];
        for (r, _, _) in &triplets {
            row_ptr[r + 1] += 1;
        }
        for r in 0..self.rows {
            row_ptr[r + 1] += row_ptr[r];
        }
        let mut col_idx = Vec::with_capacity(triplets.len());
        let mut values = Vec::with_capacity(triplets.len());
        for (_, c, v) in triplets {
            col_idx.push(c);
            values.push(v);
        }
        Self {
            rows: self.rows,
            cols: self.cols,
            row_ptr,
            col_idx,
            values,
        }
    }
}

/// CSR matrix over exact coefficients.
pub type Coeff8Csr = CsrMatrix<Coeff8>;
/// CSR matrix over interned expression ids (symbolic matrices).
pub type ExprIdCsr = CsrMatrix<ExprId>;
/// CSR matrix over univariate polynomials in the complex frequency `s`.
pub type SPolyCsr = CsrMatrix<SPoly>;

use zym_core::sort::ZymSort;
