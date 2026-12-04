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
    if let Some(data) = to_i128(a) {
        if let Some((h, u)) = hnf_wide(a.rows, a.cols, &data) {
            return (
                IntMatrix::new(a.rows, a.cols, h),
                IntMatrix::new(a.rows, a.rows, u),
            );
        }
    }
    hnf_big(a)
}

/// Arbitrary-precision fallback for [`hnf`].
fn hnf_big(a: &IntMatrix) -> (IntMatrix, IntMatrix) {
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

// ----------------------------------------------------------------------
// i128 fast kernels
// ----------------------------------------------------------------------
//
// The normal-form loops below only need integer add/sub/mul/div. For the
// small matrices that dominate practice every intermediate fits in an
// `i128`, so these mirror the arbitrary-precision algorithms
// operation-for-operation with checked arithmetic. Any overflow returns
// `None` and the caller re-runs the `Integer` implementation from scratch,
// so the result and the `U`/`V` transforms are identical either way.

#[inline]
fn to_i128(a: &IntMatrix) -> Option<Vec<i128>> {
    a.data.iter().map(|v| i128::try_from(v).ok()).collect()
}

#[inline]
fn from_i128(rows: usize, cols: usize, data: Vec<i128>) -> IntMatrix {
    IntMatrix::new(rows, cols, data.into_iter().map(Integer::from).collect())
}

#[inline]
fn swap_rows_i128(m: &mut [i128], cols: usize, a: usize, b: usize) {
    if a == b {
        return;
    }
    for c in 0..cols {
        m.swap(a * cols + c, b * cols + c);
    }
}

#[inline]
fn neg_row_i128(m: &mut [i128], cols: usize, r: usize) -> Option<()> {
    for c in 0..cols {
        let v = m[r * cols + c];
        m[r * cols + c] = v.checked_neg()?;
    }
    Some(())
}

#[inline]
fn row_sub_i128(m: &mut [i128], cols: usize, dst: usize, src: usize, q: i128) -> Option<()> {
    if q == 0 {
        return Some(());
    }
    for c in 0..cols {
        let sub = q.checked_mul(m[src * cols + c])?;
        let v = m[dst * cols + c].checked_sub(sub)?;
        m[dst * cols + c] = v;
    }
    Some(())
}

#[inline]
fn swap_cols_i128(m: &mut [i128], cols: usize, a: usize, b: usize) {
    if a == b {
        return;
    }
    for r in 0..m.len() / cols {
        m.swap(r * cols + a, r * cols + b);
    }
}

#[inline]
fn col_sub_i128(m: &mut [i128], cols: usize, dst: usize, src: usize, q: i128) -> Option<()> {
    if q == 0 {
        return Some(());
    }
    for r in 0..m.len() / cols {
        let sub = q.checked_mul(m[r * cols + src])?;
        let v = m[r * cols + dst].checked_sub(sub)?;
        m[r * cols + dst] = v;
    }
    Some(())
}

/// Fixed-width signed integer for the HNF transform `U`.
///
/// The H matrix entries stay within `i128` for the sizes where this kernel is
/// used, but the unimodular transform can grow far past 128 bits even for an
/// 8x8 input (the `hnf_8x8` fixture reaches 546 bits). `U` is only ever
/// updated by `u -= q * v` where `q` comes from the (small) H matrix, so the
/// kernel needs magnitude add/sub and multiplication by an `i128` — no wide
/// division. Sixteen limbs (1024 bits, with length tracking so small values
/// stay cheap) cover those transforms; any overflow returns `None` and the
/// caller falls back to the `Integer` implementation.
/// 10 limbs = 640 bits: the `hnf_8x8` fixture's worst intermediate is 560
/// bits (a 460-bit quotient times a 100-bit pivot-row entry); anything wider
/// falls back to the `Integer` implementation.
const WIDE_LIMBS: usize = 10;

#[derive(Clone, Copy, Debug)]
struct Wide {
    neg: bool,
    len: usize,
    limbs: [u64; WIDE_LIMBS],
}

impl Wide {
    const ZERO: Self = Self {
        neg: false,
        len: 0,
        limbs: [0; WIDE_LIMBS],
    };

    fn from_i128(v: i128) -> Self {
        let mag = v.unsigned_abs();
        let mut limbs = [0u64; WIDE_LIMBS];
        limbs[0] = mag as u64;
        limbs[1] = (mag >> 64) as u64;
        let len = if limbs[1] != 0 {
            2
        } else if limbs[0] != 0 {
            1
        } else {
            0
        };
        Self {
            neg: v < 0 && len != 0,
            len,
            limbs,
        }
    }

    #[inline]
    fn is_zero(&self) -> bool {
        self.len == 0
    }

    #[cfg(test)]
    fn cmp_mag(&self, other: &Self) -> std::cmp::Ordering {
        if self.len != other.len {
            return self.len.cmp(&other.len);
        }
        for i in (0..self.len).rev() {
            match self.limbs[i].cmp(&other.limbs[i]) {
                std::cmp::Ordering::Equal => {}
                ord => return ord,
            }
        }
        std::cmp::Ordering::Equal
    }

    fn add_mag(a: &Self, b: &Self) -> Option<Self> {
        let n = a.len.max(b.len);
        let mut limbs = [0u64; WIDE_LIMBS];
        let mut carry = 0u64;
        for i in 0..n {
            let (s1, c1) = a.limbs[i].overflowing_add(b.limbs[i]);
            let (s2, c2) = s1.overflowing_add(carry);
            limbs[i] = s2;
            carry = (c1 as u64) + (c2 as u64);
        }
        if carry != 0 {
            if n >= WIDE_LIMBS {
                return None;
            }
            limbs[n] = carry;
            return Some(Self {
                neg: false,
                len: n + 1,
                limbs,
            });
        }
        Some(Self {
            neg: false,
            len: n,
            limbs,
        })
    }

    /// `a - b` for magnitudes with `a >= b`.
    fn sub_mag(a: &Self, b: &Self) -> Self {
        let mut limbs = [0u64; WIDE_LIMBS];
        let mut borrow = 0u64;
        for i in 0..a.len {
            let (d1, b1) = a.limbs[i].overflowing_sub(b.limbs[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            limbs[i] = d2;
            borrow = (b1 as u64) + (b2 as u64);
        }
        debug_assert_eq!(borrow, 0);
        let mut len = a.len;
        while len > 0 && limbs[len - 1] == 0 {
            len -= 1;
        }
        Self {
            neg: false,
            len,
            limbs,
        }
    }

    #[cfg(test)]
    fn add(&self, other: &Self) -> Option<Self> {
        if self.neg == other.neg {
            let mut out = Self::add_mag(self, other)?;
            out.neg = self.neg && !out.is_zero();
            return Some(out);
        }
        let (big, small, sign) = match self.cmp_mag(other) {
            std::cmp::Ordering::Less => (other, self, other.neg),
            _ => (self, other, self.neg),
        };
        let mut out = Self::sub_mag(big, small);
        out.neg = sign && !out.is_zero();
        Some(out)
    }

    #[inline]
    fn negated(&self) -> Self {
        let mut out = *self;
        if !out.is_zero() {
            out.neg = !out.neg;
        }
        out
    }

    #[cfg(test)]
    fn sub(&self, other: &Self) -> Option<Self> {
        self.add(&other.negated())
    }

    /// `self -= src * q`, in place, checked against the width.
    ///
    /// This is the HNF inner loop. The product is formed in a stack buffer
    /// and subtracted directly, so no intermediate [`Wide`] is materialised
    /// and the zeroing is limited to the 4-limb fast path that covers every
    /// operand pair up to 128 bits.
    fn sub_mul_assign(&mut self, src: &Self, q: &Self) -> Option<()> {
        if src.is_zero() || q.is_zero() {
            return Some(());
        }
        let pneg = src.neg ^ q.neg;
        if src.len <= 2 && q.len <= 2 {
            let mut p = [0u64; 4];
            for i in 0..src.len {
                let ai = src.limbs[i] as u128;
                let mut carry = 0u128;
                for j in 0..q.len {
                    let cur = p[i + j] as u128 + ai * (q.limbs[j] as u128) + carry;
                    p[i + j] = cur as u64;
                    carry = cur >> 64;
                }
                let mut k = i + q.len;
                while carry != 0 {
                    let cur = p[k] as u128 + carry;
                    p[k] = cur as u64;
                    carry = cur >> 64;
                    k += 1;
                }
            }
            return self.sub_signed_mag(&p, pneg);
        }
        let mut p = [0u64; 2 * WIDE_LIMBS];
        for i in 0..src.len {
            let ai = src.limbs[i] as u128;
            let mut carry = 0u128;
            for j in 0..q.len {
                let cur = p[i + j] as u128 + ai * (q.limbs[j] as u128) + carry;
                p[i + j] = cur as u64;
                carry = cur >> 64;
            }
            let mut k = i + q.len;
            while carry != 0 {
                let cur = p[k] as u128 + carry;
                p[k] = cur as u64;
                carry = cur >> 64;
                k += 1;
            }
        }
        self.sub_signed_mag(&p, pneg)
    }

    /// `self -= (pneg ? -1 : 1) * prod` for a little-endian magnitude slice.
    ///
    /// Writes the result directly into `self.limbs` (no scratch array), which
    /// keeps the dominant small-operand case to a handful of instructions.
    fn sub_signed_mag(&mut self, prod: &[u64], pneg: bool) -> Option<()> {
        let plen = prod.iter().rposition(|&x| x != 0).map_or(0, |i| i + 1);
        if plen == 0 {
            return Some(());
        }
        if self.neg == pneg {
            // Same sign: subtract the smaller magnitude from the larger.
            let self_bigger = self.mag_cmp_slice(prod, plen) != std::cmp::Ordering::Less;
            let n = self.len.max(plen);
            let mut borrow = 0u64;
            for i in 0..n {
                let a = if i < self.len { self.limbs[i] } else { 0 };
                let b = if i < plen { prod[i] } else { 0 };
                let (hi, lo) = if self_bigger { (a, b) } else { (b, a) };
                let (d1, b1) = hi.overflowing_sub(lo);
                let (d2, b2) = d1.overflowing_sub(borrow);
                if i >= WIDE_LIMBS {
                    if d2 != 0 {
                        return None;
                    }
                } else {
                    self.limbs[i] = d2;
                }
                borrow = (b1 || b2) as u64;
            }
            if borrow != 0 {
                return None;
            }
            let mut len = n.min(WIDE_LIMBS);
            while len > 0 && self.limbs[len - 1] == 0 {
                len -= 1;
            }
            self.len = len;
            self.neg = self_bigger == self.neg && len != 0;
        } else {
            // Opposite signs: add the magnitudes.
            let n = self.len.max(plen);
            let mut carry = 0u64;
            for i in 0..n {
                let a = if i < self.len { self.limbs[i] } else { 0 };
                let b = if i < plen { prod[i] } else { 0 };
                let (s1, c1) = a.overflowing_add(b);
                let (s2, c2) = s1.overflowing_add(carry);
                if i >= WIDE_LIMBS {
                    if s2 != 0 {
                        return None;
                    }
                } else {
                    self.limbs[i] = s2;
                }
                carry = (c1 || c2) as u64;
            }
            if carry != 0 {
                if n >= WIDE_LIMBS {
                    return None;
                }
                self.limbs[n] = carry;
            }
            let mut len = (n + carry as usize).min(WIDE_LIMBS);
            while len > 0 && self.limbs[len - 1] == 0 {
                len -= 1;
            }
            self.len = len;
            if len == 0 {
                self.neg = false;
            }
        }
        Some(())
    }

    /// Compare `self`'s magnitude with a little-endian slice.
    fn mag_cmp_slice(&self, other: &[u64], other_len: usize) -> std::cmp::Ordering {
        if self.len != other_len {
            return self.len.cmp(&other_len);
        }
        for i in (0..self.len).rev() {
            match self.limbs[i].cmp(&other[i]) {
                std::cmp::Ordering::Equal => {}
                ord => return ord,
            }
        }
        std::cmp::Ordering::Equal
    }

    /// Full `self * other`, checked against the width (test/reference helper).
    #[cfg(test)]
    fn mul(&self, other: &Self) -> Option<Self> {
        if self.is_zero() || other.is_zero() {
            return Some(Self::ZERO);
        }
        let mut out = [0u64; WIDE_LIMBS];
        for i in 0..self.len {
            let mut carry = 0u128;
            for j in 0..other.len {
                let idx = i + j;
                if idx >= WIDE_LIMBS {
                    return None;
                }
                let cur =
                    out[idx] as u128 + (self.limbs[i] as u128) * (other.limbs[j] as u128) + carry;
                out[idx] = cur as u64;
                carry = cur >> 64;
            }
            let mut idx = i + other.len;
            while carry != 0 {
                if idx >= WIDE_LIMBS {
                    return None;
                }
                let cur = out[idx] as u128 + carry;
                out[idx] = cur as u64;
                carry = cur >> 64;
                idx += 1;
            }
        }
        let mut len = WIDE_LIMBS;
        while len > 0 && out[len - 1] == 0 {
            len -= 1;
        }
        Some(Self {
            neg: (self.neg ^ other.neg) && len != 0,
            len,
            limbs: out,
        })
    }

    /// Euclidean division by a positive divisor: `(floor(self/d), self mod d)`
    /// with `0 <= remainder < d`. Magnitudes use Knuth's Algorithm D.
    fn div_rem_pos(&self, divisor: &Self) -> Option<(Self, Self)> {
        if divisor.is_zero() || divisor.neg {
            return None;
        }
        let (q_mag, r_mag) = Self::div_rem_mag(self, divisor)?;
        let (q, r) = if !self.neg {
            (q_mag, r_mag)
        } else if r_mag.is_zero() {
            (q_mag.negated(), r_mag)
        } else {
            // floor(-a/d) = -(floor(a/d) + 1); remainder d - r.
            let one = Self::from_i128(1);
            let mut qp = Self::add_mag(&q_mag, &one)?;
            qp.neg = !qp.is_zero();
            (qp, Self::sub_mag(divisor, &r_mag))
        };
        Some((q, r))
    }

    /// Unsigned long division of magnitudes (`divisor != 0`).
    fn div_rem_mag(u: &Self, v: &Self) -> Option<(Self, Self)> {
        debug_assert!(!v.is_zero());
        let n = v.len;
        let m = u.len;
        if m < n {
            return Some((Self::ZERO, *u));
        }
        if n == 1 {
            let d = v.limbs[0] as u128;
            let mut q = [0u64; WIDE_LIMBS];
            let mut rem: u128 = 0;
            for i in (0..m).rev() {
                let cur = (rem << 64) | (u.limbs[i] as u128);
                q[i] = (cur / d) as u64;
                rem = cur % d;
            }
            let mut len = m;
            while len > 0 && q[len - 1] == 0 {
                len -= 1;
            }
            let mut r = Self::ZERO;
            if rem != 0 {
                r.limbs[0] = rem as u64;
                r.len = 1;
            }
            return Some((
                Self {
                    neg: false,
                    len,
                    limbs: q,
                },
                r,
            ));
        }

        // Normalise so the top divisor limb has its high bit set.
        let shift = v.limbs[n - 1].leading_zeros();
        let mut vn = [0u64; WIDE_LIMBS];
        let mut un = [0u64; WIDE_LIMBS + 1];
        if shift == 0 {
            vn[..n].copy_from_slice(&v.limbs[..n]);
            un[..m].copy_from_slice(&u.limbs[..m]);
        } else {
            let mut carry = 0u64;
            for i in 0..n {
                vn[i] = (v.limbs[i] << shift) | carry;
                carry = v.limbs[i] >> (64 - shift);
            }
            let mut carry = 0u64;
            for i in 0..m {
                un[i] = (u.limbs[i] << shift) | carry;
                carry = u.limbs[i] >> (64 - shift);
            }
            un[m] = carry;
        }

        let b: u128 = 1u128 << 64;
        let mut q = [0u64; WIDE_LIMBS];
        for j in (0..=(m - n)).rev() {
            let num = ((un[j + n] as u128) << 64) | (un[j + n - 1] as u128);
            let den = vn[n - 1] as u128;
            let mut qhat = num / den;
            let mut rhat = num % den;
            while qhat >= b || qhat * (vn[n - 2] as u128) > ((rhat << 64) | (un[j + n - 2] as u128))
            {
                qhat -= 1;
                rhat += den;
                if rhat >= b {
                    break;
                }
            }
            // Multiply-subtract: un[j..=j+n] -= qhat * vn.
            let mut carry: u128 = 0;
            let mut borrow = false;
            for i in 0..n {
                let p = qhat * (vn[i] as u128) + carry;
                carry = p >> 64;
                let (t, b1) = un[j + i].overflowing_sub(p as u64);
                let (t2, b2) = t.overflowing_sub(borrow as u64);
                un[j + i] = t2;
                borrow = b1 || b2;
            }
            let (t, b1) = un[j + n].overflowing_sub(carry as u64);
            let (t2, b2) = t.overflowing_sub(borrow as u64);
            un[j + n] = t2;
            if b1 || b2 {
                // Estimation overshot by one: add the divisor back.
                qhat -= 1;
                let mut c = 0u64;
                for i in 0..n {
                    let (s1, c1) = un[j + i].overflowing_add(vn[i]);
                    let (s2, c2) = s1.overflowing_add(c);
                    un[j + i] = s2;
                    c = (c1 as u64) + (c2 as u64);
                }
                un[j + n] = un[j + n].wrapping_add(c);
            }
            q[j] = qhat as u64;
        }

        let mut len = m - n + 1;
        while len > 0 && q[len - 1] == 0 {
            len -= 1;
        }
        let quotient = Self {
            neg: false,
            len,
            limbs: q,
        };
        let mut rl = [0u64; WIDE_LIMBS];
        if shift == 0 {
            rl[..n].copy_from_slice(&un[..n]);
        } else {
            for i in 0..n {
                rl[i] = (un[i] >> shift) | (un[i + 1] << (64 - shift));
            }
        }
        let mut rlen = n;
        while rlen > 0 && rl[rlen - 1] == 0 {
            rlen -= 1;
        }
        Some((
            quotient,
            Self {
                neg: false,
                len: rlen,
                limbs: rl,
            },
        ))
    }

    fn to_integer(self) -> Integer {
        if self.len <= 2 {
            let mag = (self.limbs[0] as u128) | ((self.limbs[1] as u128) << 64);
            // `Integer::from(u128)` is total; negating an i128 cast would
            // overflow on the 2^127 boundary.
            let v = Integer::from(mag);
            return if self.neg { -v } else { v };
        }
        let limbs = self.limbs[..self.len].to_vec();
        let v = Integer::from(malachite_nz::natural::Natural::from_owned_limbs_asc(limbs));
        if self.neg {
            -v
        } else {
            v
        }
    }
}

#[inline]
fn neg_row_wide(m: &mut [Wide], cols: usize, r: usize) {
    for c in 0..cols {
        m[r * cols + c] = m[r * cols + c].negated();
    }
}

#[inline]
fn swap_rows_wide(m: &mut [Wide], cols: usize, a: usize, b: usize) {
    if a == b {
        return;
    }
    for c in 0..cols {
        m.swap(a * cols + c, b * cols + c);
    }
}

#[inline]
fn row_sub_wide(m: &mut [Wide], cols: usize, dst: usize, src: usize, q: &Wide) -> Option<()> {
    if q.is_zero() {
        return Some(());
    }
    // Split so the destination row and the (disjoint) source row can be
    // borrowed at the same time; this avoids copying a whole `Wide` per entry.
    let (dst_row, src_row) = if dst < src {
        let (head, tail) = m.split_at_mut(src * cols);
        (&mut head[dst * cols..dst * cols + cols], &tail[..cols])
    } else {
        let (head, tail) = m.split_at_mut(dst * cols);
        (&mut tail[..cols], &head[src * cols..src * cols + cols])
    };
    for c in 0..cols {
        let sv = &src_row[c];
        if sv.is_zero() {
            continue;
        }
        dst_row[c].sub_mul_assign(sv, q)?;
    }
    Some(())
}

/// Checked row HNF over [`Wide`]; `None` when any value leaves 640 bits.
fn hnf_wide(rows: usize, cols: usize, data: &[i128]) -> Option<(Vec<Integer>, Vec<Integer>)> {
    let mut h: Vec<Wide> = data.iter().map(|&v| Wide::from_i128(v)).collect();
    let mut u = vec![Wide::ZERO; rows * rows];
    for i in 0..rows {
        u[i * rows + i] = Wide::from_i128(1);
    }
    let mut row = 0usize;
    for col in 0..cols {
        if row >= rows {
            break;
        }
        let mut pivot_row = None;
        for i in row..rows {
            if !h[i * cols + col].is_zero() {
                pivot_row = Some(i);
                break;
            }
        }
        let Some(pi) = pivot_row else { continue };
        swap_rows_wide(&mut h, cols, row, pi);
        swap_rows_wide(&mut u, rows, row, pi);
        loop {
            if h[row * cols + col].neg {
                neg_row_wide(&mut h, cols, row);
                neg_row_wide(&mut u, rows, row);
            }
            let pivot = h[row * cols + col];
            let mut restart = false;
            for i in row + 1..rows {
                if h[i * cols + col].is_zero() {
                    continue;
                }
                let (q, r) = h[i * cols + col].div_rem_pos(&pivot)?;
                row_sub_wide(&mut h, cols, i, row, &q)?;
                row_sub_wide(&mut u, rows, i, row, &q)?;
                if !r.is_zero() {
                    swap_rows_wide(&mut h, cols, row, i);
                    swap_rows_wide(&mut u, rows, row, i);
                    restart = true;
                    break;
                }
            }
            if restart {
                continue;
            }
            if h[row * cols + col].neg {
                neg_row_wide(&mut h, cols, row);
                neg_row_wide(&mut u, rows, row);
            }
            let pivot = h[row * cols + col];
            for i in 0..row {
                if h[i * cols + col].is_zero() {
                    continue;
                }
                let (q, _) = h[i * cols + col].div_rem_pos(&pivot)?;
                row_sub_wide(&mut h, cols, i, row, &q)?;
                row_sub_wide(&mut u, rows, i, row, &q)?;
            }
            break;
        }
        row += 1;
    }
    Some((
        h.into_iter().map(Wide::to_integer).collect(),
        u.into_iter().map(Wide::to_integer).collect(),
    ))
}

/// Smith normal form: `S = U A V` with `S` diagonal, non-negative diagonal
/// entries, and `d_1 | d_2 | ... | d_r`; `U` and `V` are unimodular.
pub fn snf(a: &IntMatrix) -> (IntMatrix, IntMatrix, IntMatrix) {
    if let Some(data) = to_i128(a) {
        if let Some((s, u, v)) = snf_i128(a.rows, a.cols, &data) {
            return (
                from_i128(a.rows, a.cols, s),
                from_i128(a.rows, a.rows, u),
                from_i128(a.cols, a.cols, v),
            );
        }
    }
    snf_big(a)
}

/// Checked `i128` Smith kernel; `None` when any intermediate overflows.
fn snf_i128(m: usize, n: usize, data: &[i128]) -> Option<(Vec<i128>, Vec<i128>, Vec<i128>)> {
    let mut s = data.to_vec();
    let mut u = vec![0i128; m * m];
    let mut v = vec![0i128; n * n];
    for i in 0..m {
        u[i * m + i] = 1;
    }
    for i in 0..n {
        v[i * n + i] = 1;
    }
    let kmax = m.min(n);
    for k in 0..kmax {
        let mut pivot = None;
        'search: for i in k..m {
            for j in k..n {
                if s[i * n + j] != 0 {
                    pivot = Some((i, j));
                    break 'search;
                }
            }
        }
        let Some((pi, pj)) = pivot else { break };
        swap_rows_i128(&mut s, n, k, pi);
        swap_rows_i128(&mut u, m, k, pi);
        swap_cols_i128(&mut s, n, k, pj);
        swap_cols_i128(&mut v, n, k, pj);

        loop {
            if s[k * n + k] < 0 {
                neg_row_i128(&mut s, n, k)?;
                neg_row_i128(&mut u, m, k)?;
            }
            let mut restart = false;
            // Clear column k below the pivot.
            for i in k + 1..m {
                let val = s[i * n + k];
                if val == 0 {
                    continue;
                }
                let p = s[k * n + k];
                let (q, r) = (val.div_euclid(p), val.rem_euclid(p));
                row_sub_i128(&mut s, n, i, k, q)?;
                row_sub_i128(&mut u, m, i, k, q)?;
                if r != 0 {
                    swap_rows_i128(&mut s, n, k, i);
                    swap_rows_i128(&mut u, m, k, i);
                    restart = true;
                    break;
                }
            }
            if restart {
                continue;
            }
            // Clear row k right of the pivot.
            for j in k + 1..n {
                let val = s[k * n + j];
                if val == 0 {
                    continue;
                }
                let p = s[k * n + k];
                let (q, r) = (val.div_euclid(p), val.rem_euclid(p));
                col_sub_i128(&mut s, n, j, k, q)?;
                col_sub_i128(&mut v, n, j, k, q)?;
                if r != 0 {
                    swap_cols_i128(&mut s, n, k, j);
                    swap_cols_i128(&mut v, n, k, j);
                    restart = true;
                    break;
                }
            }
            if restart {
                continue;
            }
            if s[k * n + k] < 0 {
                neg_row_i128(&mut s, n, k)?;
                neg_row_i128(&mut u, m, k)?;
            }
            let p = s[k * n + k];
            let mut bad = None;
            'check: for i in k + 1..m {
                for j in k + 1..n {
                    if s[i * n + j] % p != 0 {
                        bad = Some(i);
                        break 'check;
                    }
                }
            }
            if let Some(i) = bad {
                row_sub_i128(&mut s, n, k, i, -1)?;
                row_sub_i128(&mut u, m, k, i, -1)?;
                continue;
            }
            break;
        }
    }
    for k in 0..kmax {
        if s[k * n + k] < 0 {
            neg_row_i128(&mut s, n, k)?;
            neg_row_i128(&mut u, m, k)?;
        }
    }
    Some((s, u, v))
}

/// Arbitrary-precision fallback for [`snf`].
fn snf_big(a: &IntMatrix) -> (IntMatrix, IntMatrix, IntMatrix) {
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
        acc = acc.add_borrowed(&x.mul_borrowed(y));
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
                let sub = m.mul_borrowed(&bstar[j][k]);
                star[k] = star[k].sub_borrowed(&sub);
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
        let rhs = delta
            .sub_borrowed(&mu.mul_borrowed(&mu))
            .mul_borrowed(&gs.bnorm[k - 1]);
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

#[cfg(test)]
mod wide_tests {
    use super::*;

    #[test]
    fn wide_arith_matches_integer() {
        let vals = [
            0i128,
            1,
            -1,
            7,
            -9,
            i64::MAX as i128,
            i64::MIN as i128,
            (1i128 << 100) - 3,
            -(1i128 << 120),
        ];
        for &a in &vals {
            for &b in &vals {
                let wa = Wide::from_i128(a);
                let wb = Wide::from_i128(b);
                let sum = wa.add(&wb).expect("add");
                assert_eq!(sum.to_integer(), Integer::from(a) + Integer::from(b));
                let diff = wa.sub(&wb).expect("sub");
                assert_eq!(diff.to_integer(), Integer::from(a) - Integer::from(b));
                let prod = wa.mul(&wb).expect("mul");
                assert_eq!(prod.to_integer(), Integer::from(a) * Integer::from(b));
                if b != 0 {
                    let d = Wide::from_i128(b.unsigned_abs() as i128);
                    let (q, r) = wa.div_rem_pos(&d).expect("div");
                    let d_abs = b.unsigned_abs() as i128;
                    assert_eq!(
                        q.to_integer(),
                        Integer::from(a.div_euclid(d_abs)),
                        "q a={a} b={b}"
                    );
                    assert_eq!(
                        r.to_integer(),
                        Integer::from(a.rem_euclid(d_abs)),
                        "r a={a} b={b}"
                    );
                }
            }
        }
    }

    #[test]
    fn wide_hnf_fixture_does_not_overflow() {
        let mut vals = Vec::with_capacity(64);
        for i in 0..8usize {
            for j in 0..8usize {
                vals.push(if i == j {
                    10_000 + (i as i64) * 37
                } else {
                    ((i as i64 * 17 + j as i64 * 31 + 5) % 97) - 48
                });
            }
        }
        let data: Vec<i128> = vals.iter().map(|&v| v as i128).collect();
        let (h, u) = hnf_wide(8, 8, &data).expect("wide HNF must not overflow");
        let a = IntMatrix::from_i64(8, 8, &vals);
        let hb = IntMatrix::new(8, 8, h);
        let ub = IntMatrix::new(8, 8, u);
        assert_eq!(ub.mul(&a), hb);
        assert_eq!(abs_det(&ub), Some(Integer::from(1u32)));
    }
}
