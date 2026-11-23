//! Exact reduced row echelon form, rank, inverse and nullspace over `Z`.
//!
//! Mirrors FLINT's split into a fraction-free path (`rref_fflu`) and a modular
//! path with an exact certificate (`rref_mul`), including the `rref.c` size
//! thresholds. All results carry a positive denominator `den`, so `R / den` is
//! the exact rational RREF.

use malachite_nz::integer::Integer;
use zym_core::{primes, BigArena, Coeff8, Nmod};

use crate::dense::matrix::DenseMatrix;
use crate::dense::solve::solve;

/// FLINT's `rref.c` threshold: small or wide matrices use the fraction-free
/// echelon reduction, larger ones the modular + certificate path.
pub fn rref_uses_fflu(rows: usize, cols: usize) -> bool {
    // The modular path now shares the fast multi-modular solve, so the
    // fraction-free reduction is only competitive for genuinely small or very
    // wide matrices (where the modular pivot solve would be rectangular).
    // Rectangular crossover measured at cols = 48: fflu wins at 6–12 rows and
    // the modular path wins from 16 rows onward (16x48: 1.9 vs 3.7 ms,
    // 20x48: 2.1 vs 6.1 ms).
    rows <= 3 || cols <= 2 || (rows <= 12 && cols > rows)
}

impl DenseMatrix {
    /// Exact reduced row echelon form: returns `(R, den, rank)` with `den > 0`
    /// and `R / den` the rational RREF.
    pub fn rref(&self, big: &BigArena) -> (DenseMatrix, Coeff8, usize) {
        if rref_uses_fflu(self.rows, self.cols) {
            rref_fflu(self, big)
        } else {
            rref_mul(self, big)
        }
    }

    /// Exact rank. FLINT uses fraction-free LU when `min(r, c) < 25`, and the
    /// full `rref` (with its modular certificate for large matrices) otherwise.
    pub fn rank(&self, big: &BigArena) -> usize {
        if self.rows.min(self.cols) < 20 {
            rref_fflu(self, big).2
        } else {
            self.rref(big).2
        }
    }

    /// Exact inverse normalised as `A * num == den * I` with `den > 0`.
    /// Returns `None` for singular or non-square matrices.
    pub fn inv(&self, big: &BigArena) -> Option<(DenseMatrix, Coeff8)> {
        if !self.is_square() {
            return None;
        }
        solve(self, &DenseMatrix::identity(self.rows), big)
    }

    /// Integer kernel basis: `c × (c - rank)` with `A * nullspace == 0`,
    /// built directly from the pivot/non-pivot columns of `rref`.
    pub fn nullspace(&self, big: &BigArena) -> DenseMatrix {
        let (echelon, _, rank) = self.rref(big);
        let cols = self.cols;
        let nullity = cols - rank;
        let mut res = DenseMatrix::zeros(cols, nullity);
        if nullity == 0 {
            return res;
        }
        if rank == 0 {
            for i in 0..nullity {
                res.set(i, i, Coeff8::ONE);
            }
            return res;
        }

        let mut pivots = Vec::with_capacity(rank);
        let mut nonpivots = Vec::with_capacity(nullity);
        let mut j = 0usize;
        for i in 0..rank {
            while j < cols && echelon.get(i, j).is_zero(big) {
                nonpivots.push(j);
                j += 1;
            }
            assert!(j < cols, "rref row {i} has no pivot");
            pivots.push(j);
            j += 1;
        }
        while j < cols {
            nonpivots.push(j);
            j += 1;
        }
        debug_assert_eq!(pivots.len(), rank);
        debug_assert_eq!(nonpivots.len(), nullity);

        // Pivot coordinates are `-R[pivot_row, free_col]` and the free
        // coordinate is `+den`, so `R * res == 0` directly.
        let den = echelon.get(0, pivots[0]);
        let den = if den.is_negative(big) {
            den.neg(big)
        } else {
            den
        };
        for (col, &free) in nonpivots.iter().enumerate() {
            for (row, &pivot) in pivots.iter().enumerate() {
                res.set(pivot, col, echelon.get(row, free).neg(big));
            }
            res.set(free, col, den);
        }
        res
    }
}

/// Fraction-free (Bareiss) row echelon followed by FLINT's bottom-up exact
/// division pass that clears entries above each pivot.
pub fn rref_fflu(a: &DenseMatrix, big: &BigArena) -> (DenseMatrix, Coeff8, usize) {
    let (rows, cols) = (a.rows, a.cols);
    let max_rank = rows.min(cols);
    if max_rank == 0 {
        return (DenseMatrix::zeros(rows, cols), Coeff8::ONE, 0);
    }

    let mut e = a.clone();
    let mut rank = 0usize;
    let mut prev = Coeff8::ONE;
    for col in 0..cols {
        if rank == max_rank {
            break;
        }
        let Some(piv) = (rank..rows).find(|&r| !e.get(r, col).is_zero(big)) else {
            continue;
        };
        if piv != rank {
            for c in 0..cols {
                let t = e.get(rank, c);
                e.set(rank, c, e.get(piv, c));
                e.set(piv, c, t);
            }
        }
        let pivot = e.get(rank, col);
        for i in rank + 1..rows {
            let factor = e.get(i, col);
            for j in col + 1..cols {
                let num = e
                    .get(i, j)
                    .mul(pivot, big)
                    .sub(factor.mul(e.get(rank, j), big), big);
                let val = num.div(prev, big).expect("Bareiss division is exact");
                e.set(i, j, val);
            }
            e.set(i, col, Coeff8::ZERO);
        }
        prev = pivot;
        rank += 1;
    }

    for i in rank..rows {
        for j in 0..cols {
            e.set(i, j, Coeff8::ZERO);
        }
    }
    if rank == 0 {
        return (e, Coeff8::ONE, 0);
    }

    // Normalise the sign so `den > 0`.
    let mut den = prev;
    if den.is_negative(big) {
        den = den.neg(big);
        for c in e.data.iter_mut() {
            *c = c.neg(big);
        }
    }

    let mut pivots = Vec::with_capacity(rank);
    let mut j = 0usize;
    for i in 0..rank {
        while j < cols && e.get(i, j).is_zero(big) {
            j += 1;
        }
        debug_assert!(j < cols, "echelon row must contain a pivot");
        pivots.push(j);
        j += 1;
    }
    let mut nonpivots = Vec::with_capacity(cols - rank);
    for col in 0..cols {
        if !pivots.contains(&col) {
            nonpivots.push(col);
        }
    }

    // Bottom-up exact reductions of the non-pivot columns.
    for &free in &nonpivots {
        for i in (0..rank.saturating_sub(1)).rev() {
            let mut tmp = den.mul(e.get(i, free), big);
            for k in i + 1..rank {
                tmp = tmp.sub(e.get(i, pivots[k]).mul(e.get(k, free), big), big);
            }
            let divisor = e.get(i, pivots[i]);
            let val = tmp.div(divisor, big).expect("rref_fflu exact division");
            debug_assert!(
                val.mul(divisor, big).content_eq(tmp, big),
                "rref_fflu division must be exact"
            );
            e.set(i, free, val);
        }
    }

    // Pivot columns become `den * I`.
    for (col_idx, &pivot_col) in pivots.iter().enumerate() {
        for row in 0..rank {
            e.set(
                row,
                pivot_col,
                if row == col_idx { den } else { Coeff8::ZERO },
            );
        }
    }
    (e, den, rank)
}

/// Modular RREF: 16-bit prime LU supplies rank/pivots, `solve` recovers the
/// pivot-column system, and the candidate is certified by `F * D == 0` for the
/// non-pivot rows against the nullspace basis.
pub fn rref_mul(a: &DenseMatrix, big: &BigArena) -> (DenseMatrix, Coeff8, usize) {
    let (rows, cols) = (a.rows, a.cols);
    if rows == 0 || cols == 0 {
        return (DenseMatrix::zeros(rows, cols), Coeff8::ONE, 0);
    }
    // Inline entries avoid the per-entry big-integer conversion: it is only
    // needed for the non-inline fallback and the general certificate.
    let a_small: Option<Vec<i64>> = a.data.iter().map(|c| c.as_small_int()).collect();
    if let Some(vals) = &a_small {
        if vals.iter().all(|&v| v == 0) {
            return (DenseMatrix::zeros(rows, cols), Coeff8::ONE, 0);
        }
    } else {
        let Some(a_int) = a.to_integer(big) else {
            return rref_fflu(a, big);
        };
        if a_int.iter().all(|v| *v == 0) {
            return (DenseMatrix::zeros(rows, cols), Coeff8::ONE, 0);
        }
    }

    // FLINT starts at 2^16 (`rref_mul.c:137`) and retries with the next prime
    // whenever the certificate rejects an unlucky reduction. The first prime
    // is 65537, whose reduction is division-free (`2^16 == -1 mod p`).
    let a_int: Option<Vec<Integer>> = if a_small.is_none() {
        a.to_integer(big)
    } else {
        None
    };
    let mut amod: Vec<u64> = Vec::with_capacity(rows * cols);
    let mut p = 65_537u64;
    let mut first = true;
    for _ in 0..32 {
        amod.clear();
        match &a_small {
            Some(vals) => amod.extend(vals.iter().map(|&v| {
                let r = v % p as i64;
                (if r < 0 { r + p as i64 } else { r }) as u64
            })),
            None => amod.extend(
                a_int
                    .as_ref()
                    .expect("inline conversion")
                    .iter()
                    .map(|v| crate::crt::integer_mod_u64(v, p)),
            ),
        }
        let (rank, perm, pivots) = if first {
            first = false;
            lu_pivots_mod_65537(&amod, rows, cols)
        } else {
            lu_pivots_mod_p(&amod, rows, cols, p)
        };
        if rank == 0 {
            p = primes::next_prime(p + 1);
            continue;
        }
        if rank == cols {
            let mut r = DenseMatrix::zeros(rows, cols);
            for i in 0..cols {
                r.set(i, i, Coeff8::ONE);
            }
            return (r, Coeff8::ONE, rank);
        }

        let nullity = cols - rank;
        let b;
        let c;
        match &a_small {
            Some(vals) => {
                let mut b_vals = Vec::with_capacity(rank * rank);
                let mut c_vals = Vec::with_capacity(rank * nullity);
                for i in 0..rank {
                    let row = perm[i] * cols;
                    for j in 0..rank {
                        b_vals.push(vals[row + pivots[j]]);
                    }
                    for j in 0..nullity {
                        c_vals.push(vals[row + pivots[rank + j]]);
                    }
                }
                b = DenseMatrix::from_i64(rank, rank, &b_vals);
                c = DenseMatrix::from_i64(rank, nullity, &c_vals);
            }
            None => {
                let ints = a_int.as_ref().expect("non-inline conversion");
                let mut b_ints = Vec::with_capacity(rank * rank);
                let mut c_ints = Vec::with_capacity(rank * nullity);
                for i in 0..rank {
                    for j in 0..rank {
                        b_ints.push(ints[perm[i] * cols + pivots[j]].clone());
                    }
                    for j in 0..nullity {
                        c_ints.push(ints[perm[i] * cols + pivots[rank + j]].clone());
                    }
                }
                b = DenseMatrix::from_integer(rank, rank, b_ints, big);
                c = DenseMatrix::from_integer(rank, nullity, c_ints, big);
            }
        }
        let Some((e2, den)) = solve(&b, &c, big) else {
            p = primes::next_prime(p + 1);
            continue;
        };
        if den.is_zero(big) || den.is_negative(big) {
            p = primes::next_prime(p + 1);
            continue;
        }

        let mut r = DenseMatrix::zeros(rows, cols);
        for i in 0..rank {
            r.set(i, pivots[i], den);
            for j in 0..nullity {
                r.set(i, pivots[rank + j], e2.get(i, j));
            }
        }
        // Full row rank: `r` is built with `den * I` on the pivot columns and
        // the certified solve values on the free columns, so it is an exact
        // RREF by construction; the `F * D == 0` certificate is vacuous and
        // the O(rank^2) shape check is redundant.
        if rank == rows {
            return (r, den, rank);
        }

        if !is_in_rref_with_rank(&r, den, rank, &pivots, big) {
            p = primes::next_prime(p + 1);
            continue;
        }

        // Certificate: every non-pivot row of A annihilates the nullspace
        // basis read off the candidate RREF.
        let mut d = DenseMatrix::zeros(cols, nullity);
        for j in 0..nullity {
            d.set(pivots[rank + j], j, den);
            for i in 0..rank {
                d.set(pivots[i], j, r.get(i, pivots[rank + j]).neg(big));
            }
        }
        let mut f = DenseMatrix::zeros(rows - rank, cols);
        for i in 0..rows - rank {
            for j in 0..cols {
                f.set(i, j, a.get(perm[rank + i], j));
            }
        }
        if !certificate_is_zero(&f, &d, big) {
            p = primes::next_prime(p + 1);
            continue;
        }
        return (r, den, rank);
    }

    // All primes were unlucky (or the modular solve failed): exact fallback.
    rref_fflu(a, big)
}

/// `F * D == 0` certificate. When every entry of `F` and `D` is an inline
/// integer the product is accumulated in `i128` with no `Coeff8` tag checks or
/// arena lookups; otherwise the exact matrix product is used.
fn certificate_is_zero(f: &DenseMatrix, d: &DenseMatrix, big: &BigArena) -> bool {
    let f_small: Option<Vec<i64>> = f.data.iter().map(|c| c.as_small_int()).collect();
    let d_small: Option<Vec<i64>> = d.data.iter().map(|c| c.as_small_int()).collect();
    if let (Some(fv), Some(dv)) = (f_small, d_small) {
        let (rows, mid, cols) = (f.rows, f.cols, d.cols);
        let mut acc = vec![0i128; cols];
        let mut overflow = false;
        'rows: for i in 0..rows {
            acc.iter_mut().for_each(|v| *v = 0);
            for t in 0..mid {
                let a = fv[i * mid + t] as i128;
                if a == 0 {
                    continue;
                }
                for j in 0..cols {
                    match acc[j].checked_add(a * dv[t * cols + j] as i128) {
                        Some(v) => acc[j] = v,
                        None => {
                            overflow = true;
                            break 'rows;
                        }
                    }
                }
            }
            if acc.iter().any(|&v| v != 0) {
                return false;
            }
        }
        if !overflow {
            return true;
        }
    }
    let fd = f.mul(d, big);
    fd.data.iter().all(|&v| v.is_zero(big))
}

fn is_in_rref_with_rank(
    r: &DenseMatrix,
    den: Coeff8,
    rank: usize,
    pivots: &[usize],
    big: &BigArena,
) -> bool {
    if rank > r.rows || pivots.len() < rank {
        return false;
    }
    for row in rank..r.rows {
        for col in 0..r.cols {
            if !r.get(row, col).is_zero(big) {
                return false;
            }
        }
    }
    for i in 0..rank {
        if !r.get(i, pivots[i]).content_eq(den, big) {
            return false;
        }
        for j in 0..rank {
            if i != j && !r.get(i, pivots[j]).is_zero(big) {
                return false;
            }
        }
    }
    true
}

/// Mod-65537 Gaussian elimination with division-free delayed reduction.
///
/// `65537 = 2^16 + 1`, so for any `t < 2^32` the residue `t mod p` is obtained
/// by folding the halves: `t = hi*2^16 + lo == lo - hi (mod p)`. The inner
/// elimination loop therefore contains no hardware divide, no `%`, and no
/// per-element Montgomery conversion.
fn lu_pivots_mod_65537(a: &[u64], rows: usize, cols: usize) -> (usize, Vec<usize>, Vec<usize>) {
    const P: u32 = 65_537;
    #[inline(always)]
    fn fold(t: u64) -> u32 {
        let lo = (t & 0xFFFF) as u32;
        let hi = (t >> 16) as u32;
        if lo >= hi {
            lo - hi
        } else {
            let r = lo + P - hi;
            if r >= P {
                r - P
            } else {
                r
            }
        }
    }
    #[inline(always)]
    fn mulmod(a: u32, b: u32) -> u32 {
        fold(a as u64 * b as u64)
    }
    fn inv(a: u32) -> u32 {
        // a^(p-2) with p-2 = 65535 = 2^16 - 1 (16 squarings, division-free).
        let mut acc = 1u32;
        let mut base = a;
        let mut e = P - 2;
        while e > 0 {
            if e & 1 == 1 {
                acc = mulmod(acc, base);
            }
            base = mulmod(base, base);
            e >>= 1;
        }
        acc
    }

    let mut mat: Vec<u32> = a.iter().map(|&v| v as u32).collect();
    let mut perm: Vec<usize> = (0..rows).collect();
    let mut pivot_cols = Vec::with_capacity(rows.min(cols));
    let mut rank = 0usize;
    for col in 0..cols {
        if rank == rows {
            break;
        }
        let Some(piv) = (rank..rows).find(|&r| mat[r * cols + col] != 0) else {
            continue;
        };
        if piv != rank {
            for c in 0..cols {
                mat.swap(piv * cols + c, rank * cols + c);
            }
            perm.swap(piv, rank);
        }
        let inv_piv = inv(mat[rank * cols + col]);
        let prow = rank * cols;
        for i in (rank + 1)..rows {
            let factor = mat[i * cols + col];
            if factor == 0 {
                continue;
            }
            let f = mulmod(factor, inv_piv);
            let row = i * cols;
            for j in (col + 1)..cols {
                let sub = mulmod(f, mat[prow + j]);
                let cur = mat[row + j];
                mat[row + j] = if cur >= sub { cur - sub } else { cur + P - sub };
            }
            mat[row + col] = 0;
        }
        pivot_cols.push(col);
        rank += 1;
    }
    let mut is_pivot = vec![false; cols];
    for &c in &pivot_cols {
        is_pivot[c] = true;
    }
    let mut pivots = pivot_cols;
    for (col, &is_p) in is_pivot.iter().enumerate() {
        if !is_p {
            pivots.push(col);
        }
    }
    (rank, perm, pivots)
}

/// Mod-`p` Gaussian elimination that returns `(rank, row permutation,
/// pivot columns followed by non-pivot columns)`.
fn lu_pivots_mod_p(a: &[u64], rows: usize, cols: usize, p: u64) -> (usize, Vec<usize>, Vec<usize>) {
    let m = Nmod::new(p);
    let mut mat = a.to_vec();
    let mut perm: Vec<usize> = (0..rows).collect();
    let mut pivot_cols = Vec::with_capacity(rows.min(cols));
    let mut rank = 0usize;
    for col in 0..cols {
        if rank == rows {
            break;
        }
        let Some(piv) = (rank..rows).find(|&r| mat[r * cols + col] != 0) else {
            continue;
        };
        if piv != rank {
            for c in 0..cols {
                mat.swap(piv * cols + c, rank * cols + c);
            }
            perm.swap(piv, rank);
        }
        let inv = m.pow(mat[rank * cols + col], p - 2);
        for i in rank + 1..rows {
            let factor = mat[i * cols + col];
            if factor == 0 {
                continue;
            }
            let f = m.mul(factor, inv);
            for j in col..cols {
                let sub = m.mul(f, mat[rank * cols + j]);
                mat[i * cols + j] = m.sub(mat[i * cols + j], sub);
            }
        }
        pivot_cols.push(col);
        rank += 1;
    }
    let mut is_pivot = vec![false; cols];
    for &c in &pivot_cols {
        is_pivot[c] = true;
    }
    let mut pivots = pivot_cols;
    for (col, &is_p) in is_pivot.iter().enumerate() {
        if !is_p {
            pivots.push(col);
        }
    }
    (rank, perm, pivots)
}

#[cfg(test)]
mod rref_tests {
    use super::*;

    fn random(rows: usize, cols: usize, seed: u64, dominant: bool) -> DenseMatrix {
        let mut state = seed;
        let vals: Vec<i64> = (0..rows * cols)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                ((state >> 33) as i64 % 21) - 10
            })
            .collect();
        let mut m = DenseMatrix::from_i64(rows, cols, &vals);
        if dominant {
            for i in 0..rows.min(cols) {
                m.set(i, i, Coeff8::from_small_int_const(1_000 + i as i64));
            }
        }
        m
    }

    /// The division-free 65537 kernel must produce exactly the same rank,
    /// row permutation and pivot ordering as the generic modular LU.
    #[test]
    fn p65537_rank_lu_matches_generic() {
        let p = 65_537u64;
        for (rows, cols, seed) in [
            (6usize, 6usize, 1u64),
            (8, 12, 2),
            (12, 8, 3),
            (10, 10, 4),
            (5, 17, 5),
        ] {
            let m = random(rows, cols, seed, false);
            let vals: Vec<i64> = m.data.iter().map(|c| c.as_small_int().unwrap()).collect();
            let amod: Vec<u64> = vals
                .iter()
                .map(|&v| {
                    let r = v % p as i64;
                    (if r < 0 { r + p as i64 } else { r }) as u64
                })
                .collect();
            let a = lu_pivots_mod_65537(&amod, rows, cols);
            let b = lu_pivots_mod_p(&amod, rows, cols, p);
            assert_eq!(a.0, b.0, "rank {rows}x{cols}");
            assert_eq!(a.1, b.1, "perm {rows}x{cols}");
            assert_eq!(a.2, b.2, "pivots {rows}x{cols}");
        }
    }

    /// Full-row-rank rectangular matrices take the certificate-free
    /// short-circuit; the returned RREF must still be exact.
    #[test]
    fn full_row_rank_rref_is_exact() {
        let big = BigArena::new();
        let rows = 8usize;
        let cols = 12usize;
        let m = random(rows, cols, 0xBEEF, true);
        let (r, den, rank) = rref_mul(&m, &big);
        assert_eq!(rank, rows);
        // A * R == 0 for the nullspace read off the candidate.
        let (r2, den2, rank2) = rref_fflu(&m, &big);
        assert_eq!(rank, rank2);
        // Compare the rational RREF entries: r/den == r2/den2.
        for i in 0..rows {
            for j in 0..cols {
                let lhs = r.get(i, j).mul(den2, &big);
                let rhs = r2.get(i, j).mul(den, &big);
                assert!(lhs.content_eq(rhs, &big), "entry {i},{j}");
            }
        }
    }
}
