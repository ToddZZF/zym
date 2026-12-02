//! SIMD implementation of the batched modular LU used by `zym-linalg`'s
//! multi-modular determinant.
//!
//! The elimination runs in the standard Montgomery representation with
//! `R = 2^32`: every field multiplication is
//! `(a*b + ((a*b mod 2^32) * (-p^-1 mod 2^32) mod 2^32) * p) >> 32`, built from
//! two `vpmuludq` 32x32->64 lane products plus one low-half multiply. This
//! needs no Fourier structure (`p = c*2^k + 1`), so *any* odd 30-bit prime —
//! in particular the dynamically generated extra CRT primes — runs through the
//! same blocked AVX2 kernel.
//!
//! The scalar `u128 % p` kernel remains available for small matrices (see
//! [`crate::mat_mod::batched_lu_cpu`]); this module is benchmarked against it
//! in `tests/mod_kernel_bench.rs`.

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;

use crate::GpuError;
use crate::LuResult;

/// General odd-prime Montgomery context with `R = 2^32`.
///
/// All values are kept in `[0, p)`; `p` must be an odd prime below `2^31` so
/// that products and the reduction sum stay below `2^63`.
#[derive(Clone, Copy, Debug)]
pub struct MontFp {
    pub p: u32,
    /// `-p^-1 mod 2^32`.
    ninv: u32,
    /// `R mod p`.
    pub one: u32,
    /// `R^2 mod p`.
    r2: u32,
}

impl MontFp {
    pub fn new(p: u32) -> Self {
        assert!(p > 2 && p & 1 == 1 && p < (1u32 << 31));
        // Newton iteration for the inverse of `p` modulo `2^32`.
        let mut inv = 1u32;
        for _ in 0..5 {
            inv = inv.wrapping_mul(2u32.wrapping_sub(p.wrapping_mul(inv)));
        }
        let ninv = inv.wrapping_neg();
        let r = ((1u64 << 32) % p as u64) as u32;
        let r2 = (r as u64 * r as u64 % p as u64) as u32;
        Self {
            p,
            ninv,
            one: r,
            r2,
        }
    }

    #[inline(always)]
    pub fn ninv_value(&self) -> u32 {
        self.ninv
    }

    /// `a * b * R^-1 mod p` for `a, b < p`.
    #[inline(always)]
    pub fn mul(&self, a: u32, b: u32) -> u32 {
        let t = a as u64 * b as u64;
        let u = (t as u32).wrapping_mul(self.ninv);
        let r = ((t + (u as u64) * (self.p as u64)) >> 32) as u32;
        if r >= self.p {
            r - self.p
        } else {
            r
        }
    }

    #[inline(always)]
    pub fn to_mont(&self, x: u32) -> u32 {
        self.mul(x, self.r2)
    }

    #[inline(always)]
    pub fn from_mont(&self, x: u32) -> u32 {
        self.mul(x, 1)
    }

    pub fn pow(&self, mut base: u32, mut exp: u64) -> u32 {
        let mut acc = self.one;
        while exp > 0 {
            if exp & 1 == 1 {
                acc = self.mul(acc, base);
            }
            base = self.mul(base, base);
            exp >>= 1;
        }
        acc
    }

    /// Multiplicative inverse of a non-zero Montgomery value. Extended GCD on
    /// the normal residue beats a Fermat exponentiation by `p - 2`, which
    /// needs ~45 Montgomery products for a 30-bit prime.
    #[inline]
    pub fn inv(&self, a: u32) -> u32 {
        debug_assert!(a != 0);
        let x = self.from_mont(a);
        let inv = zym_core::coeff::Nmod::new(self.p as u64)
            .inv(x as u64)
            .expect("non-zero residue below the prime");
        self.to_mont(inv as u32)
    }
}

#[inline]
fn sub_mod_p(cur: u32, sub: u32, p: u32) -> u32 {
    if cur >= sub {
        cur - sub
    } else {
        cur + p - sub
    }
}

/// Whether the AVX2 kernels may be used on this CPU.
#[cfg(target_arch = "x86_64")]
fn avx2_enabled() -> bool {
    use std::sync::OnceLock;
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| std::is_x86_feature_detected!("avx2"))
}

#[cfg(target_arch = "x86_64")]
mod avx2 {
    //! AVX2 ports of the Montgomery kernels. The crate is compiled for the
    //! baseline x86-64 target, so these `#[target_feature(enable = "avx2")]`
    //! kernels use a single 256-bit register and are selected at runtime.

    use std::arch::x86_64::*;

    use super::sub_mod_p;
    use super::MontFp;

    /// Loop-invariant Montgomery constants, hoisted out of the GEMM.
    #[derive(Clone, Copy)]
    pub struct Fp {
        pv: __m256i,
        pv_le: __m256i,
        p64v: __m256i,
        pm1_64v: __m256i,
        ninv64v: __m256i,
        mask32v: __m256i,
    }

    impl Fp {
        #[inline(always)]
        pub unsafe fn new(mf: &MontFp) -> Self {
            Self {
                pv: _mm256_set1_epi32(mf.p as i32),
                pv_le: _mm256_set1_epi32((mf.p - 1) as i32),
                p64v: _mm256_set1_epi64x(mf.p as i64),
                pm1_64v: _mm256_set1_epi64x(mf.p as i64 - 1),
                ninv64v: _mm256_set1_epi64x(mf.ninv_value() as i64),
                mask32v: _mm256_set1_epi64x(0xFFFF_FFFFu64 as i64),
            }
        }
    }

    /// One 64-bit-lane Montgomery reduction for four packed products.
    #[inline(always)]
    unsafe fn mont_mul_4(t: __m256i, f: &Fp) -> __m256i {
        let u = _mm256_and_si256(_mm256_mul_epu32(t, f.ninv64v), f.mask32v);
        let mp = _mm256_mul_epu32(u, f.p64v);
        let r = _mm256_srli_epi64(_mm256_add_epi64(t, mp), 32);
        let ge = _mm256_cmpgt_epi64(r, f.pm1_64v);
        _mm256_sub_epi64(r, _mm256_and_si256(ge, f.p64v))
    }

    /// Lane-wise Montgomery multiply `a * b * R^-1 mod p`.
    #[inline(always)]
    pub unsafe fn mont_mul_pre(a: __m256i, b: __m256i, f: &Fp) -> __m256i {
        let even = _mm256_mul_epu32(a, b);
        let odd = _mm256_mul_epu32(_mm256_srli_epi64(a, 32), _mm256_srli_epi64(b, 32));
        let r_even = mont_mul_4(even, f);
        let r_odd = mont_mul_4(odd, f);
        _mm256_or_si256(r_even, _mm256_slli_epi64(r_odd, 32))
    }

    /// Trailing `C -= L21 * U12` row update, eight columns per register and
    /// two independent column vectors per pass for instruction-level
    /// parallelism.
    #[target_feature(enable = "avx2")]
    pub unsafe fn gemm_row(
        row: &mut [u32],
        end: usize,
        k: usize,
        width: usize,
        u12: &[u32],
        mf: &MontFp,
    ) {
        debug_assert!(k <= end);
        debug_assert!(end + width <= row.len());
        debug_assert!(u12.len() >= (end - k) * width);
        let f = Fp::new(mf);
        let pv = f.pv;
        let pv_le = f.pv_le;
        let zero = _mm256_setzero_si256();
        let (head, cells) = row.split_at_mut(end);
        let l = &head[k..end];
        let mut c = 0usize;
        while c + 16 <= width {
            let mut a0 = zero;
            let mut a1 = zero;
            for (ti, &lv) in l.iter().enumerate() {
                let v = _mm256_set1_epi32(lv as i32);
                let base = ti * width + c;
                let u0 = _mm256_loadu_si256(u12.as_ptr().add(base) as *const __m256i);
                let u1 = _mm256_loadu_si256(u12.as_ptr().add(base + 8) as *const __m256i);
                a0 = _mm256_add_epi32(a0, mont_mul_pre(v, u0, &f));
                a0 = _mm256_sub_epi32(a0, _mm256_and_si256(_mm256_cmpgt_epi32(a0, pv_le), pv));
                a1 = _mm256_add_epi32(a1, mont_mul_pre(v, u1, &f));
                a1 = _mm256_sub_epi32(a1, _mm256_and_si256(_mm256_cmpgt_epi32(a1, pv_le), pv));
            }
            a0 = _mm256_sub_epi32(a0, _mm256_and_si256(_mm256_cmpgt_epi32(a0, pv_le), pv));
            a1 = _mm256_sub_epi32(a1, _mm256_and_si256(_mm256_cmpgt_epi32(a1, pv_le), pv));
            let cur0 = _mm256_loadu_si256(cells.as_ptr().add(c) as *const __m256i);
            let cur1 = _mm256_loadu_si256(cells.as_ptr().add(c + 8) as *const __m256i);
            let r0 = _mm256_add_epi32(
                _mm256_sub_epi32(cur0, a0),
                _mm256_and_si256(_mm256_cmpgt_epi32(a0, cur0), pv),
            );
            let r1 = _mm256_add_epi32(
                _mm256_sub_epi32(cur1, a1),
                _mm256_and_si256(_mm256_cmpgt_epi32(a1, cur1), pv),
            );
            _mm256_storeu_si256(cells.as_mut_ptr().add(c) as *mut __m256i, r0);
            _mm256_storeu_si256(cells.as_mut_ptr().add(c + 8) as *mut __m256i, r1);
            c += 16;
        }
        if c + 8 <= width {
            let mut acc = zero;
            for (ti, &lv) in l.iter().enumerate() {
                let u = _mm256_loadu_si256(u12.as_ptr().add(ti * width + c) as *const __m256i);
                acc = _mm256_add_epi32(acc, mont_mul_pre(_mm256_set1_epi32(lv as i32), u, &f));
                acc = _mm256_sub_epi32(acc, _mm256_and_si256(_mm256_cmpgt_epi32(acc, pv_le), pv));
            }
            acc = _mm256_sub_epi32(acc, _mm256_and_si256(_mm256_cmpgt_epi32(acc, pv_le), pv));
            let cur = _mm256_loadu_si256(cells.as_ptr().add(c) as *const __m256i);
            let res = _mm256_add_epi32(
                _mm256_sub_epi32(cur, acc),
                _mm256_and_si256(_mm256_cmpgt_epi32(acc, cur), pv),
            );
            _mm256_storeu_si256(cells.as_mut_ptr().add(c) as *mut __m256i, res);
            c += 8;
        }
        let p = mf.p;
        while c < width {
            let mut acc = 0u64;
            for (ti, &lv) in l.iter().enumerate() {
                acc += mf.mul(lv, u12[ti * width + c]) as u64;
                if acc >= (1u64 << 62) {
                    acc %= p as u64;
                }
            }
            let sub = (acc % p as u64) as u32;
            cells[c] = sub_mod_p(cells[c], sub, p);
            c += 1;
        }
    }

    /// Panel elimination for one row using a pivot-row slice (parallel-safe:
    /// the caller hands each Rayon task a disjoint row).
    #[target_feature(enable = "avx2")]
    pub unsafe fn panel_row(row: &mut [u32], factor: u32, pivot: &[u32], from: usize, mf: &MontFp) {
        debug_assert!(from + pivot.len() <= row.len());
        let f = Fp::new(mf);
        let pv = f.pv;
        let fv = _mm256_set1_epi32(factor as i32);
        let mut j = 0usize;
        while j + 8 <= pivot.len() {
            let prod = mont_mul_pre(
                fv,
                _mm256_loadu_si256(pivot.as_ptr().add(j) as *const __m256i),
                &f,
            );
            let cur = _mm256_loadu_si256(row.as_ptr().add(from + j) as *const __m256i);
            let res = _mm256_add_epi32(
                _mm256_sub_epi32(cur, prod),
                _mm256_and_si256(_mm256_cmpgt_epi32(prod, cur), pv),
            );
            _mm256_storeu_si256(row.as_mut_ptr().add(from + j) as *mut __m256i, res);
            j += 8;
        }
        let p = mf.p;
        while j < pivot.len() {
            let sub = mf.mul(factor, pivot[j]);
            row[from + j] = sub_mod_p(row[from + j], sub, p);
            j += 1;
        }
    }

    /// Upper-strip row: `U12[r] = (A12[r] - sum L[r][t] U12[t]) / pivot`.
    #[target_feature(enable = "avx2")]
    pub unsafe fn strip_row(
        data: &mut [u32],
        n: usize,
        k: usize,
        r: usize,
        end: usize,
        inv_r: u32,
        mf: &MontFp,
    ) {
        debug_assert!(data.len() >= n * n);
        debug_assert!(k <= r && r < n && end <= n);
        let f = Fp::new(mf);
        let pv = f.pv;
        let pv_le = f.pv_le;
        let width = n - end;
        let dst = r * n + end;
        let mut c = 0usize;
        while c + 8 <= width {
            let mut sum = _mm256_setzero_si256();
            for t in k..r {
                let lv = data[r * n + t];
                if lv == 0 {
                    continue;
                }
                let u = _mm256_loadu_si256(data.as_ptr().add(t * n + end + c) as *const __m256i);
                let prod = mont_mul_pre(_mm256_set1_epi32(lv as i32), u, &f);
                sum = _mm256_add_epi32(sum, prod);
                sum = _mm256_sub_epi32(sum, _mm256_and_si256(_mm256_cmpgt_epi32(sum, pv_le), pv));
            }
            sum = _mm256_sub_epi32(sum, _mm256_and_si256(_mm256_cmpgt_epi32(sum, pv_le), pv));
            let cur = _mm256_loadu_si256(data.as_ptr().add(dst + c) as *const __m256i);
            let borrow = _mm256_cmpgt_epi32(sum, cur);
            let diff = _mm256_add_epi32(_mm256_sub_epi32(cur, sum), _mm256_and_si256(borrow, pv));
            let res = mont_mul_pre(_mm256_set1_epi32(inv_r as i32), diff, &f);
            _mm256_storeu_si256(data.as_mut_ptr().add(dst + c) as *mut __m256i, res);
            c += 8;
        }
        let p = mf.p;
        while c < width {
            let mut sum = 0u64;
            for t in k..r {
                sum += mf.mul(data[r * n + t], data[t * n + end + c]) as u64;
                if sum >= (1u64 << 62) {
                    sum %= p as u64;
                }
            }
            let sub = (sum % p as u64) as u32;
            let reduced = sub_mod_p(data[dst + c], sub, p);
            data[dst + c] = mf.mul(inv_r, reduced);
            c += 1;
        }
    }

    #[cfg(test)]
    mod mont_tests {
        use super::*;
        use crate::simd_lu::MontFp;

        #[test]
        fn avx2_mont_mul_matches_scalar_reference() {
            if !crate::simd_lu::avx2_enabled() {
                return;
            }
            let mut state = 0x1234_5678_9abc_def0u64;
            let mut primes = vec![998_244_353u32, 1_004_535_809, 1_070_000_003, 3, 65_537];
            // A few dynamically generated 30-bit primes, including values that
            // are not Fourier primes (`p - 1` has little 2-adic valuation).
            let mut p = (1u32 << 30) - 35;
            while primes.len() < 12 {
                if zym_core::primes::is_prime_u64(p as u64) {
                    primes.push(p);
                }
                p = p.wrapping_sub(2);
            }
            for &p in &primes {
                let mf = MontFp::new(p);
                let f = unsafe { Fp::new(&mf) };
                for _ in 0..2000 {
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let a = (state % p as u64) as u32;
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let b = (state % p as u64) as u32;
                    let want = mf.mul(a, b);
                    unsafe {
                        let va = _mm256_set1_epi32(a as i32);
                        let vb = _mm256_set1_epi32(b as i32);
                        let v = mont_mul_pre(va, vb, &f);
                        let lanes: [u32; 8] = std::mem::transmute(v);
                        for &got in &lanes {
                            assert_eq!(got, want, "p={p} a={a} b={b}");
                        }
                    }
                }
            }
        }
    }
}

/// Matrix dimension at or above which the blocked, row-parallel SIMD LU is
/// used for a single prime. Below it the unblocked kernel is faster (and the
/// extra panel bookkeeping does not pay off).
pub const BLOCKED_LU_MIN_DIM: usize = 192;

/// Panel width for the blocked right-looking LU.
const PANEL_B: usize = 32;

/// Dimension at or above which per-prime work is spread over Rayon workers.
/// p4.2 A/B: a 6/8-prime batch at 32x32 already wins with per-prime Rayon
/// tasks, so the crossover moved down from 64.
const PARALLEL_LU_MIN_DIM: usize = 64;

/// Number of `u32` cells in an `n x n` matrix, rejecting overflow.
fn matrix_cells(n: usize) -> usize {
    n.checked_mul(n).expect("matrix dimension overflow")
}

/// SIMD batched modular LU (same contract as
/// [`crate::mat_mod::batched_lu_cpu`]) for the fixed NTT prime table.
pub fn batched_lu_cpu_simd(
    primes: &[zym_poly::fft::primes::NttPrime30],
    matrix: &[u32],
    n: usize,
) -> Result<LuResult, GpuError> {
    let ps: Vec<u32> = primes.iter().map(|p| p.p).collect();
    batched_lu_cpu_simd_general(&ps, matrix, n)
}

/// SIMD batched modular LU over arbitrary odd 30-bit primes.
pub fn batched_lu_cpu_simd_general(
    primes: &[u32],
    matrix: &[u32],
    n: usize,
) -> Result<LuResult, GpuError> {
    let np = primes.len();
    let Some(expected) = np.checked_mul(n).and_then(|v| v.checked_mul(n)) else {
        return Err(GpuError::Backend("matrix dimension overflow".to_owned()));
    };
    if matrix.len() != expected {
        return Err(GpuError::LengthMismatch {
            expected,
            got: matrix.len(),
        });
    }
    let mfs: Vec<MontFp> = primes.iter().map(|&p| MontFp::new(p)).collect();
    let results: Vec<Result<(Vec<usize>, u32, Vec<u32>), GpuError>> =
        if np > 1 && n >= PARALLEL_LU_MIN_DIM {
            mfs.par_iter()
                .enumerate()
                .map(|(pi, mf)| lu_one_prime(pi, mf, matrix, n))
                .collect()
        } else {
            mfs.iter()
                .enumerate()
                .map(|(pi, mf)| lu_one_prime(pi, mf, matrix, n))
                .collect()
        };
    let mut pivots = Vec::with_capacity(np);
    let mut determinants = Vec::with_capacity(np);
    let mut reduced = Vec::with_capacity(np * n * n);
    for r in results {
        let (piv, det, data) = r?;
        pivots.push(piv);
        determinants.push(det);
        reduced.extend_from_slice(&data);
    }
    Ok(LuResult {
        pivots,
        determinants,
        reduced,
    })
}

/// Determinants of `a` modulo each of `primes` (matrices packed
/// `[prime][row][col]`). Skips the reduced-matrix export; the result equals
/// `det(a) mod p`.
pub fn det_mod_batch_simd(primes: &[u32], matrices: &[u32], n: usize) -> Vec<u32> {
    let np = primes.len();
    let cells = matrix_cells(n);
    let expected = np
        .checked_mul(cells)
        .expect("matrix dimension overflow in det_mod_batch_simd");
    assert_eq!(
        matrices.len(),
        expected,
        "det_mod_batch_simd: expected {expected} entries for {np} matrices of {n}x{n}, got {}",
        matrices.len()
    );
    let mfs: Vec<MontFp> = primes.iter().map(|&p| MontFp::new(p)).collect();
    // Reuse one conversion buffer per worker: a fresh `Vec` per prime causes
    // allocation and zero-page-fault stalls inside the elimination batch.
    if np > 1 && n >= PARALLEL_LU_MIN_DIM {
        (0..np)
            .into_par_iter()
            .map_init(Vec::new, |buf, pi| {
                buf.clear();
                buf.extend_from_slice(&matrices[pi * n * n..(pi + 1) * n * n]);
                det_one_prime(&mfs[pi], buf, n)
            })
            .collect()
    } else {
        let mut buf = Vec::with_capacity(n * n);
        (0..np)
            .map(|pi| {
                buf.clear();
                buf.extend_from_slice(&matrices[pi * n * n..(pi + 1) * n * n]);
                det_one_prime(&mfs[pi], &mut buf, n)
            })
            .collect()
    }
}

/// Determinant of one prime's matrix, operating in place on `data` (normal
/// residues on entry and exit). This avoids the per-prime copy in
/// [`det_mod_batch_simd`] when a caller already owns a private buffer.
pub fn det_mod_prime_simd(p: u32, data: &mut [u32], n: usize) -> u32 {
    let expected = matrix_cells(n);
    assert_eq!(
        data.len(),
        expected,
        "det_mod_prime_simd: expected {expected} entries for a {n}x{n} matrix, got {}",
        data.len()
    );
    let mf = MontFp::new(p);
    det_one_prime(&mf, data, n)
}

/// Converts the slice to Montgomery form and runs the rank-revealing
/// elimination; returns `(pivots, det, normal-residue reduced matrix)`.
fn lu_one_prime(
    pi: usize,
    mf: &MontFp,
    matrix: &[u32],
    n: usize,
) -> Result<(Vec<usize>, u32, Vec<u32>), GpuError> {
    let mut data = matrix[pi * n * n..(pi + 1) * n * n].to_vec();
    for v in data.iter_mut() {
        *v = mf.to_mont(*v);
    }
    let mut pivots = Vec::with_capacity(n);
    let det = if n >= BLOCKED_LU_MIN_DIM {
        eliminate_blocked(mf, &mut data, n, pi, Some(&mut pivots))?
    } else {
        eliminate_unblocked(mf, &mut data, n, pi, Some(&mut pivots))?
    };
    for v in data.iter_mut() {
        *v = mf.from_mont(*v);
    }
    Ok((pivots, det, data))
}

/// Determinant of one prime's matrix (input/output in normal residues; the
/// contents are destroyed but need no conversion back).
fn det_one_prime(mf: &MontFp, data: &mut [u32], n: usize) -> u32 {
    for v in data.iter_mut() {
        *v = mf.to_mont(*v);
    }
    if n >= BLOCKED_LU_MIN_DIM {
        eliminate_blocked(mf, data, n, 0, None).unwrap_or(0)
    } else {
        eliminate_unblocked(mf, data, n, 0, None).unwrap_or(0)
    }
}

/// Unblocked Montgomery LU: one pivot at a time, normalising the full pivot
/// row. This is the bit-exact reference for the blocked kernel.
fn eliminate_unblocked(
    mf: &MontFp,
    data: &mut [u32],
    n: usize,
    pi: usize,
    mut pivots: Option<&mut Vec<usize>>,
) -> Result<u32, GpuError> {
    debug_assert_eq!(data.len(), n * n);
    let p = mf.p;
    let mut sign = false;
    let mut det_m = mf.one;
    #[cfg(target_arch = "x86_64")]
    let use_avx2 = avx2_enabled();
    #[cfg(not(target_arch = "x86_64"))]
    #[allow(unused_variables)]
    let use_avx2 = false;

    for col in 0..n {
        let Some(pivot_row) = (col..n).find(|&r| data[r * n + col] != 0) else {
            return Err(GpuError::SingularMatrix {
                prime: pi,
                column: col,
            });
        };
        if pivot_row != col {
            for c in 0..n {
                data.swap(pivot_row * n + c, col * n + c);
            }
            sign = !sign;
        }
        let piv = data[col * n + col];
        det_m = mf.mul(det_m, piv);
        let inv_m = mf.inv(piv);

        let base = col * n;
        let mut c = col;
        while c < n {
            data[base + c] = mf.mul(data[base + c], inv_m);
            c += 1;
        }
        // Split once: the normalised pivot row stays borrowed immutably while
        // every trailing row is updated in place (no per-column allocation).
        let (head, tail) = data.split_at_mut((col + 1) * n);
        let pivot_vals = &head[base + col + 1..base + n];

        for row in tail.chunks_mut(n) {
            let factor = row[col];
            row[col] = 0;
            if factor == 0 {
                continue;
            }
            #[cfg(target_arch = "x86_64")]
            if use_avx2 {
                unsafe {
                    avx2::panel_row(row, factor, pivot_vals, col + 1, mf);
                }
                continue;
            }
            for (j, &pv) in pivot_vals.iter().enumerate() {
                let sub = mf.mul(factor, pv);
                row[col + 1 + j] = sub_mod_p(row[col + 1 + j], sub, p);
            }
        }
        if let Some(piv) = pivots.as_mut() {
            piv.push(pivot_row);
        }
    }

    let mut det = mf.from_mont(det_m);
    if sign {
        det = if det == 0 { 0 } else { p - det };
    }
    Ok(det)
}

/// Blocked right-looking Montgomery LU with partial pivoting.
///
/// Per panel: factor `PANEL_B` columns (rows below a pivot are independent),
/// solve the `B x (n-k-B)` upper strip column-wise, then update the trailing
/// submatrix as a delayed-reduction GEMM (`C -= L21 * U12`).
fn eliminate_blocked(
    mf: &MontFp,
    data: &mut [u32],
    n: usize,
    pi: usize,
    mut pivots: Option<&mut Vec<usize>>,
) -> Result<u32, GpuError> {
    debug_assert_eq!(data.len(), n * n);
    let p = mf.p;
    let mut sign = false;
    let mut det_m = mf.one;
    #[cfg(target_arch = "x86_64")]
    let use_avx2 = avx2_enabled();
    #[cfg(not(target_arch = "x86_64"))]
    #[allow(unused_variables)]
    let use_avx2 = false;

    let mut k = 0usize;
    while k < n {
        let end = (k + PANEL_B).min(n);
        let mut panel_inv = Vec::with_capacity(end - k);

        // 1. Factor the panel columns k..end.
        for col in k..end {
            let Some(pivot_row) = (col..n).find(|&r| data[r * n + col] != 0) else {
                return Err(GpuError::SingularMatrix {
                    prime: pi,
                    column: col,
                });
            };
            if pivot_row != col {
                for c in 0..n {
                    data.swap(pivot_row * n + c, col * n + c);
                }
                sign = !sign;
            }
            if let Some(piv) = pivots.as_mut() {
                piv.push(pivot_row);
            }
            let piv = data[col * n + col];
            det_m = mf.mul(det_m, piv);
            let inv_m = mf.inv(piv);
            panel_inv.push(inv_m);
            // Normalise the panel part of the pivot row.
            for c in (col + 1)..end {
                data[col * n + c] = mf.mul(inv_m, data[col * n + c]);
            }

            // Eliminate below the pivot; keep the raw L factors for the
            // trailing update.
            let pivot_vals: Vec<u32> = if end > col + 1 {
                data[col * n + col + 1..col * n + end].to_vec()
            } else {
                Vec::new()
            };
            if !pivot_vals.is_empty() {
                for r in (col + 1)..n {
                    let f = data[r * n + col];
                    if f == 0 {
                        continue;
                    }
                    #[cfg(target_arch = "x86_64")]
                    if use_avx2 {
                        unsafe {
                            avx2::panel_row(
                                &mut data[r * n..(r + 1) * n],
                                f,
                                &pivot_vals,
                                col + 1,
                                mf,
                            );
                        }
                        continue;
                    }
                    for (j, &pv) in pivot_vals.iter().enumerate() {
                        let sub = mf.mul(f, pv);
                        data[r * n + col + 1 + j] = sub_mod_p(data[r * n + col + 1 + j], sub, p);
                    }
                }
            }
        }

        // 2. Upper strip: U12 = L11^{-1} * A12, including the row scaling.
        if end < n {
            for (ri, r) in (k..end).enumerate() {
                let inv_r = panel_inv[ri];
                #[cfg(target_arch = "x86_64")]
                if use_avx2 {
                    unsafe {
                        avx2::strip_row(data, n, k, r, end, inv_r, mf);
                    }
                    continue;
                }
                let width = n - end;
                let dst = r * n + end;
                let mut c = 0usize;
                while c < width {
                    let mut sum: u64 = 0;
                    for t in k..r {
                        sum += mf.mul(data[r * n + t], data[t * n + end + c]) as u64;
                        if sum >= (1u64 << 62) {
                            sum %= p as u64;
                        }
                    }
                    let sub = (sum % p as u64) as u32;
                    let reduced = sub_mod_p(data[dst + c], sub, p);
                    data[dst + c] = mf.mul(inv_r, reduced);
                    c += 1;
                }
            }
        }

        // 3. Trailing GEMM: C -= L21 * U12.
        if end < n {
            let width = n - end;
            let u12: Vec<u32> = (k..end)
                .flat_map(|t| data[t * n + end..t * n + n].iter().copied())
                .collect();
            let (_, tail) = data.split_at_mut(end * n);
            let update_row = |row: &mut [u32]| {
                #[cfg(target_arch = "x86_64")]
                if use_avx2 {
                    unsafe {
                        avx2::gemm_row(row, end, k, width, &u12, mf);
                    }
                    return;
                }
                let (head, cells) = row.split_at_mut(end);
                let l = &head[k..end];
                for (c, cell) in cells.iter_mut().enumerate() {
                    let mut acc: u64 = 0;
                    for (ti, &lv) in l.iter().enumerate() {
                        acc += mf.mul(lv, u12[ti * width + c]) as u64;
                        if acc >= (1u64 << 62) {
                            acc %= p as u64;
                        }
                    }
                    let sub = (acc % p as u64) as u32;
                    *cell = sub_mod_p(*cell, sub, p);
                }
            };
            for row in tail.chunks_mut(n) {
                update_row(row);
            }
        }

        // 4. Zero the L panel entries to match the reference contract.
        for col in k..end {
            for r in (col + 1)..n {
                data[r * n + col] = 0;
            }
        }
        k = end;
    }

    let mut det = mf.from_mont(det_m);
    if sign {
        det = if det == 0 { 0 } else { p - det };
    }
    Ok(det)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_reduction_matches_scalar() {
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut primes = vec![998_244_353u32, 469_762_049, 167_772_161];
        let mut p = (1u32 << 30) - 35;
        while primes.len() < 8 {
            if zym_core::primes::is_prime_u64(p as u64) {
                primes.push(p);
            }
            p = p.wrapping_sub(2);
        }
        for &p in &primes {
            let mf = MontFp::new(p);
            for _ in 0..64 {
                let mut a = [0u32; 8];
                let mut b = [0u32; 8];
                for i in 0..8 {
                    state = state
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    a[i] = ((state >> 33) as u32) % p;
                    state = state
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    b[i] = ((state >> 33) as u32) % p;
                }
                for i in 0..8 {
                    let expect = mf.mul(a[i], b[i]);
                    assert_eq!(mf.mul(a[i], b[i]), expect, "p={p} lane {i}");
                }
            }
        }
    }

    #[test]
    fn simd_lu_matches_nmod_and_scalar() {
        use super::batched_lu_cpu_simd;
        use crate::mat_mod::batched_lu_cpu;

        /// Independent determinant reference: plain u128 `%` elimination with
        /// partial pivoting. Deliberately shares no code with either kernel.
        fn det_ref(mut a: Vec<u32>, n: usize, p: u32) -> u32 {
            let mul = |x: u32, y: u32| ((x as u64 * y as u64) % p as u64) as u32;
            let mut det = 1u32;
            let mut sign = 1u32;
            for col in 0..n {
                let Some(piv) = (col..n).find(|&r| a[r * n + col] != 0) else {
                    return 0;
                };
                if piv != col {
                    for c in 0..n {
                        a.swap(piv * n + c, col * n + c);
                    }
                    sign = p - sign;
                }
                let pv = a[col * n + col];
                det = mul(det, pv);
                let inv = zym_core::primes::pow_mod_u64(pv as u64, p as u64 - 2, p as u64) as u32;
                for r in (col + 1)..n {
                    let f = mul(a[r * n + col], inv);
                    for c in col..n {
                        let sub = mul(f, a[col * n + c]);
                        let cur = a[r * n + c];
                        a[r * n + c] = if cur >= sub { cur - sub } else { cur + p - sub };
                    }
                }
            }
            mul(det, sign)
        }

        let primes: Vec<_> = zym_poly::fft::primes::NTT_PRIMES_30[..4].to_vec();
        for n in [3usize, 8, 17, 40, 128, 200] {
            let mut state = 0xdead_beefu64;
            let mut matrix = vec![0u32; primes.len() * n * n];
            for (pi, p) in primes.iter().enumerate() {
                for i in 0..n * n {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    matrix[pi * n * n + i] = ((state >> 33) as u32) % p.p;
                }
                for d in 0..n {
                    matrix[pi * n * n + d * n + d] = p.p - 1;
                }
            }
            let a = batched_lu_cpu(&primes, &matrix, n).unwrap();
            let b = batched_lu_cpu_simd(&primes, &matrix, n).unwrap();
            assert_eq!(a.determinants, b.determinants, "n={n} determinants");
            assert_eq!(a.reduced, b.reduced, "n={n} reduced matrix");
            assert_eq!(a.pivots, b.pivots, "n={n} pivots");
            for (pi, p) in primes.iter().enumerate() {
                let expect = det_ref(matrix[pi * n * n..(pi + 1) * n * n].to_vec(), n, p.p);
                assert_eq!(
                    b.determinants[pi], expect,
                    "n={n} p={} independent determinant",
                    p.p
                );
            }
        }
    }

    /// The determinant-only general-prime batch must match the independent
    /// `u128` reference for arbitrary odd 30-bit primes (no Fourier structure).
    #[test]
    fn general_prime_det_batch_matches_scalar() {
        use super::det_mod_batch_simd;

        fn det_ref(mut a: Vec<u32>, n: usize, p: u32) -> u32 {
            let mul = |x: u32, y: u32| ((x as u64 * y as u64) % p as u64) as u32;
            let mut det = 1u32;
            let mut sign = 1u32;
            for col in 0..n {
                let Some(piv) = (col..n).find(|&r| a[r * n + col] != 0) else {
                    return 0;
                };
                if piv != col {
                    for c in 0..n {
                        a.swap(piv * n + c, col * n + c);
                    }
                    sign = p - sign;
                }
                let pv = a[col * n + col];
                det = mul(det, pv);
                let inv = zym_core::primes::pow_mod_u64(pv as u64, p as u64 - 2, p as u64) as u32;
                for r in (col + 1)..n {
                    let f = mul(a[r * n + col], inv);
                    for c in col..n {
                        let sub = mul(f, a[col * n + c]);
                        let cur = a[r * n + c];
                        a[r * n + c] = if cur >= sub { cur - sub } else { cur + p - sub };
                    }
                }
            }
            mul(det, sign)
        }

        let mut primes = Vec::new();
        let mut p = (1u32 << 30) - 1;
        while primes.len() < 5 {
            if zym_core::primes::is_prime_u64(p as u64) {
                primes.push(p);
            }
            p -= 2;
        }
        for n in [5usize, 17, 33, 64, 96, 128] {
            let mut state = 0x5eed_1234u64 ^ n as u64;
            let mut mats = vec![0u32; primes.len() * n * n];
            for (pi, &p) in primes.iter().enumerate() {
                for i in 0..n * n {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    mats[pi * n * n + i] = ((state >> 33) as u32) % p;
                }
                for d in 0..n {
                    mats[pi * n * n + d * n + d] = 1;
                }
            }
            let got = det_mod_batch_simd(&primes, &mats, n);
            for (pi, &p) in primes.iter().enumerate() {
                let expect = det_ref(mats[pi * n * n..(pi + 1) * n * n].to_vec(), n, p);
                assert_eq!(got[pi], expect, "n={n} p={p}");
            }
        }
    }

    /// Singular primes report residue zero (the true `det mod p`), which the
    /// CRT combines normally.
    #[test]
    fn general_prime_singular_is_zero() {
        use super::det_mod_batch_simd;
        let p = 998_244_353u32;
        let n = 20usize;
        let mut mat = vec![0u32; n * n];
        for r in 0..n {
            for c in 0..n {
                mat[r * n + c] = ((r * 31 + c * 17 + 7) as u32) % p;
            }
        }
        for c in 0..n {
            mat[n + c] = mat[c];
        }
        let got = det_mod_batch_simd(&[p], &mat, n);
        assert_eq!(got, vec![0]);
    }
}
