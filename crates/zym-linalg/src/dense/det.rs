//! Exact integer determinants: cofactor expansion, fraction-free Bareiss, and
//! the multi-modular LU + CRT path with FLINT's thresholds.

use malachite_base::num::arithmetic::traits::{DivExact, Pow, UnsignedAbs};
use malachite_base::num::logic::traits::SignificantBits;
use malachite_nz::integer::Integer;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use zym_core::primes;
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;
use zym_core::{BigArena, BigVal, Coeff8};
use zym_poly::fft::primes::NTT_PRIMES_30;

use crate::crt::integer_mod_u64;
use crate::dense::matrix::DenseMatrix;

pub const COFACTOR_MAX: usize = 5;
pub const BAREISS_MAX: usize = 16;
pub const CRT_STABLE_BITS: u32 = 100;

/// FLINT's `nmod_mat.h` optimum: scalar CPU LU/solve uses 59-bit primes.
pub const NMOD_MAT_OPTIMAL_MODULUS_BITS: u32 = zym_core::primes::NMOD_MAT_OPTIMAL_MODULUS_BITS;

/// Dispatches by FLINT's exact thresholds: `n < 5` cofactor, `n < 25`
/// Bareiss, otherwise multi-modular.
pub fn det(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    assert!(a.is_square(), "determinant requires a square matrix");
    let n = a.rows;
    if n < COFACTOR_MAX {
        det_cofactor(a, big)
    } else if n < BAREISS_MAX {
        det_bareiss(a, big)
    } else {
        det_modular(a, big)
    }
}

/// Direct cofactor expansion (intended for `n < 5`).
pub fn det_cofactor(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    assert!(a.is_square(), "determinant requires a square matrix");
    det_cofactor_rec(a, big)
}

fn det_cofactor_rec(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    match a.rows {
        0 => Coeff8::ONE,
        1 => a.get(0, 0),
        2 => a
            .get(0, 0)
            .mul(a.get(1, 1), big)
            .sub(a.get(0, 1).mul(a.get(1, 0), big), big),
        _ => {
            let mut acc = Coeff8::ZERO;
            for j in 0..a.cols {
                let entry = a.get(0, j);
                if entry.is_zero(big) {
                    continue;
                }
                let mut term = entry.mul(det_cofactor_rec(&a.minor(0, j), big), big);
                if j % 2 == 1 {
                    term = term.neg(big);
                }
                acc = acc.add(term, big);
            }
            acc
        }
    }
}

/// Outcome of the 128-bit Bareiss pass.
enum SmallDet {
    Done(i128),
    /// The active block is too large for the next elimination step; hand the
    /// matrix (already pivoted for step `k`) to the big-integer continuation.
    Promote {
        m: Vec<i128>,
        k: usize,
        sign: i128,
        prev: i128,
    },
    /// An unexpected `i128` overflow; recompute through the generic path.
    Fallback,
}

/// Largest active entry (in bits) after which `a*b - c*d` may exceed `i128`.
/// Two products plus the subtraction need `2*bits + 2` bits, so 62 is the
/// safe per-step limit.
const I128_BAREISS_MAX_BITS: u32 = 62;

/// Fraction-free Bareiss (`fflu`) elimination with exact division by the
/// previous pivot. Runs in `i128` until the active block actually grows past
/// the 128-bit product budget, then promotes that block to a local
/// `Vec<Integer>` workspace (never the global `BigArena`) and finishes there.
pub fn det_bareiss(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    assert!(a.is_square(), "determinant requires a square matrix");
    let n = a.rows;
    if n == 0 {
        return Coeff8::ONE;
    }
    if n == 1 {
        return a.get(0, 0);
    }
    match det_bareiss_small(a) {
        SmallDet::Done(det) => Coeff8::from_i128(det, big),
        SmallDet::Promote { m, k, sign, prev } => {
            let ints: Vec<Integer> = m.into_iter().map(Integer::from).collect();
            det_bareiss_big(n, ints, k, Integer::from(sign), Integer::from(prev), big)
        }
        SmallDet::Fallback => det_bareiss_coeff8(a, big),
    }
}

fn active_max_bits(m: &[i128], n: usize, k: usize) -> u32 {
    let mut max_bits = 1u32;
    for i in k..n {
        for j in k..n {
            let v = m[i * n + j];
            if v != 0 {
                let bits = 128u32 - v.unsigned_abs().leading_zeros();
                max_bits = max_bits.max(bits);
            }
        }
    }
    max_bits
}

fn det_bareiss_small(a: &DenseMatrix) -> SmallDet {
    let n = a.rows;
    let mut m = Vec::with_capacity(n * n);
    for &c in a.data.iter() {
        match c.as_small_int() {
            Some(v) => m.push(v as i128),
            None => return SmallDet::Fallback,
        }
    }
    let mut sign = 1i128;
    let mut prev = 1i128;
    for k in 0..n - 1 {
        if m[k * n + k] == 0 {
            let Some(piv) = (k + 1..n).find(|&r| m[r * n + k] != 0) else {
                return SmallDet::Done(0);
            };
            for c in 0..n {
                m.swap(k * n + c, piv * n + c);
            }
            sign = -sign;
        }
        if active_max_bits(&m, n, k) > I128_BAREISS_MAX_BITS {
            return SmallDet::Promote { m, k, sign, prev };
        }
        let piv = m[k * n + k];
        for i in k + 1..n {
            let factor = m[i * n + k];
            for j in k + 1..n {
                let Some(prod_a) = m[i * n + j].checked_mul(piv) else {
                    return SmallDet::Fallback;
                };
                let Some(prod_b) = factor.checked_mul(m[k * n + j]) else {
                    return SmallDet::Fallback;
                };
                let Some(num) = prod_a.checked_sub(prod_b) else {
                    return SmallDet::Fallback;
                };
                m[i * n + j] = if prev == 1 { num } else { num / prev };
            }
            m[i * n + k] = 0;
        }
        prev = piv;
    }
    let Some(det) = sign.checked_mul(m[(n - 1) * n + n - 1]) else {
        return SmallDet::Fallback;
    };
    SmallDet::Done(det)
}

/// Big-integer continuation over a local integer workspace. `start_k` is the
/// elimination step to resume at; the pivot row for that step is already in
/// place.
fn det_bareiss_big(
    n: usize,
    mut m: Vec<Integer>,
    start_k: usize,
    mut sign: Integer,
    mut prev: Integer,
    big: &BigArena,
) -> Coeff8 {
    for k in start_k..n - 1 {
        if m[k * n + k] == 0 {
            let Some(piv) = (k + 1..n).find(|&r| m[r * n + k] != 0) else {
                return Coeff8::ZERO;
            };
            for c in 0..n {
                m.swap(k * n + c, piv * n + c);
            }
            sign = -sign;
        }
        let piv = m[k * n + k].clone();
        for i in k + 1..n {
            let factor = m[i * n + k].clone();
            for j in k + 1..n {
                let idx = i * n + j;
                let num = &m[idx] * &piv - &factor * &m[k * n + j];
                let val = num.div_exact(&prev);
                m[idx] = val;
            }
            m[i * n + k] = Integer::from(0u32);
        }
        prev = piv;
    }
    let det = sign * m[(n - 1) * n + n - 1].clone();
    Coeff8::demote(BigVal::from_integer(det), big)
}

/// Generic fallback for matrices whose entries are not small integers
/// (rationals or already-big coefficients).
fn det_bareiss_coeff8(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    let n = a.rows;
    let mut m = a.clone();
    let mut sign = Coeff8::ONE;
    let mut prev = Coeff8::ONE;
    for k in 0..n - 1 {
        if m.get(k, k).is_zero(big) {
            let Some(piv) = (k + 1..n).find(|&r| !m.get(r, k).is_zero(big)) else {
                return Coeff8::ZERO;
            };
            for c in 0..n {
                let t = m.get(k, c);
                m.set(k, c, m.get(piv, c));
                m.set(piv, c, t);
            }
            sign = sign.neg(big);
        }
        let piv = m.get(k, k);
        for i in k + 1..n {
            let factor = m.get(i, k);
            for j in k + 1..n {
                let num = m
                    .get(i, j)
                    .mul(piv, big)
                    .sub(factor.mul(m.get(k, j), big), big);
                let val = num.div(prev, big).expect("Bareiss division is exact");
                m.set(i, j, val);
            }
            m.set(i, k, Coeff8::ZERO);
        }
        prev = piv;
    }
    sign.mul(m.get(n - 1, n - 1), big)
}

/// Matrix dimension at or above which [`det_modular`] attempts a real GPU
/// backend for the batched LU.
///
/// The resident-LU shader encodes one dispatch per pivot-row update, i.e.
/// `O(n^2)` dispatches per prime. Below this threshold the per-dispatch and
/// staging overhead dominates, so the CPU (or CPU-emulated) batched LU wins;
/// the benchmark suite (`p2_gpu_ntt_radix`, `p3_modular_gcd_linalg`) fixes the
/// crossover empirically.
#[cfg(not(target_arch = "wasm32"))]
pub const GPU_LU_MIN_DIM: usize = 1024;

#[cfg(not(target_arch = "wasm32"))]
fn lu_context(n: usize) -> &'static zym_gpu::GpuContext {
    use std::sync::OnceLock;
    static CPU: OnceLock<zym_gpu::GpuContext> = OnceLock::new();
    static GPU: OnceLock<Option<zym_gpu::GpuContext>> = OnceLock::new();
    if n >= GPU_LU_MIN_DIM {
        if let Some(ctx) = GPU.get_or_init(|| {
            let ctx = zym_gpu::GpuContext::new();
            ctx.is_hardware().then_some(ctx)
        }) {
            return ctx;
        }
    }
    CPU.get_or_init(zym_gpu::GpuContext::cpu)
}

/// Matrix dimension at or above which the 30-bit batched Montgomery LU path is
/// used instead of the 59-bit scalar path.
///
/// The general 30-bit Montgomery kernel runs *every* odd prime (including the
/// dynamically generated CRT primes) through the blocked AVX2 elimination, so
/// the crossover is measured directly against [`det_modular_59`] /
/// `det_modular_59_divisor` at each size (see `benches/p3_modular_gcd_linalg`
/// and `docs/compare/benchmark-2026-11-20-r6.md`).
pub const SIMD_LU_MIN_DIM: usize = 24;

/// From this dimension on, independent primes in a CRT batch are spread over
/// the persistent zym-core pool. Below it the per-prime kernels are shorter
/// than the dispatch cost on WSL2 (A/B at n = 24, 32, 48).
const PARALLEL_PRIME_MIN_DIM: usize = 48;

/// Upper end of the Dixon-divisor window: for `n` in
/// `[DET_DIVISOR_MIN_DIM, DET_DIVISOR_MAX_DIM)` the divisor path (whose Dixon
/// solve now lands on the zero-allocation 59-bit lifter) beats the 30-bit
/// multi-modular AVX2 pipeline on a single thread; from 72 on, multi-mod wins
/// on both legs (r6 A/B at n = 48, 64, 96, 128). With a real pool the divisor
/// path is skipped entirely: it cannot parallelise across primes, and the
/// 30-bit batch is what turns the n = 64 anomaly (2.27 ms) into 0.68 ms on
/// 16t (p5d3 A/B).
pub const DET_DIVISOR_MAX_DIM: usize = 72;

/// Multi-modular determinant dispatcher.
///
/// Scalar CPU work below [`SIMD_LU_MIN_DIM`] uses 59-bit primes
/// ([`det_modular_59`], FLINT's `NMOD_MAT_OPTIMAL_MODULUS_BITS`); larger
/// matrices keep the 30-bit `wide::u32x8` SIMD / GPU pipeline
/// ([`det_modular_30`]).
pub fn det_modular(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    assert!(a.is_square(), "determinant requires a square matrix");
    let n = a.rows;
    // The divisor path is a low-instruction-count scalar algorithm: it wins on
    // a single thread (A/B at n = 64: 2.39 ms vs 3.06 ms) but cannot use the
    // per-prime batch, which is what makes the 30-bit path scale on a real
    // pool (16t: 0.68 ms vs 2.27 ms). Route by available parallelism.
    let parallel_pool = zym_core::parallel::par_width() >= 8;
    let divisor_window = !parallel_pool && (DET_DIVISOR_MIN_DIM..DET_DIVISOR_MAX_DIM).contains(&n);
    if n >= SIMD_LU_MIN_DIM && !divisor_window {
        return det_modular_30(a, big);
    }
    if n >= DET_DIVISOR_MIN_DIM {
        if let Some(d) = det_modular_59_divisor(a, big) {
            return d;
        }
    }
    det_modular_59(a, big)
}

/// FLINT's `fmpz_mat_det_divisor` crossover (`n >= 60`).
pub const DET_DIVISOR_MIN_DIM: usize = 60;

/// Determinant through a Dixon divisor.
///
/// Solving `A x = b` for a fixed `±1` vector yields a common denominator `d`
/// that divides `det(A)` and, for random systems, captures almost all of its
/// bits. The quotient `det(A) / d` then needs only a few CRT primes instead of
/// enough to reconstruct the full determinant.
fn det_modular_59_divisor(a: &DenseMatrix, big: &BigArena) -> Option<Coeff8> {
    let n = a.rows;
    if n < DET_DIVISOR_MIN_DIM {
        return None;
    }
    // Deterministic ±1 right-hand side.
    let mut b = DenseMatrix::zeros(n, 1);
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15 ^ (n as u64);
    for i in 0..n {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let v = if state & 1 == 0 { 1 } else { -1 };
        b.set(i, 0, Coeff8::from_small_int_const(v));
    }
    let (_, den) = crate::dense::solve::solve_dixon(a, &b, big)?;
    let d = den.to_bigval(big);
    if d.den != 1 || d.num == 0 {
        return None;
    }
    let d_int = d.num;
    let abs_d = Integer::from(d_int.clone().unsigned_abs());
    if abs_d == 0 {
        return None;
    }

    let Some(ints) = a.to_integer(big) else {
        return None;
    };
    let mut max_abs = Integer::from(0u32);
    for v in &ints {
        let abs = Integer::from(v.clone().unsigned_abs());
        if abs > max_abs {
            max_abs = abs;
        }
    }
    if max_abs == 0 {
        return None;
    }
    let two_bound = det_two_bound(&max_abs, n);
    // `|det / d| <= two_bound / d`; double it for the symmetric representative.
    let q_bound = &two_bound / &abs_d + Integer::from(1u32);
    let two_q_bound = q_bound * Integer::from(2u32);

    let small: Option<Vec<i64>> = a.data.iter().map(|c| c.as_small_int()).collect();
    let mut run = CrtRun::new();
    for &p in primes::primes_59bit_cached() {
        let dp = integer_mod_u64(&abs_d, p);
        if dp == 0 {
            continue;
        }
        let inv = zym_core::Nmod::new(p).inv(dp)?;
        let mut mat: Vec<u64> = match &small {
            Some(vals) => vals
                .iter()
                .map(|&v| (v as i128).rem_euclid(p as i128) as u64)
                .collect(),
            None => ints.iter().map(|v| integer_mod_u64(v, p)).collect(),
        };
        let det_p = det_mod_prime_u64(&mut mat, n, p);
        let q_p = zym_core::Nmod::new(p).mul(det_p, inv);
        let bits = 64 - p.leading_zeros();
        if run.add(p, q_p, &two_q_bound, bits) {
            let q = run.finish(big).to_bigval(big);
            if q.den != 1 {
                return None;
            }
            let det = d_int * q.num;
            return Some(Coeff8::demote(zym_core::BigVal::from_integer(det), big));
        }
    }
    None
}

/// Scalar CPU multi-modular determinant with 59-bit primes.
pub fn det_modular_59(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    assert!(a.is_square(), "determinant requires a square matrix");
    let n = a.rows;
    if n == 0 {
        return Coeff8::ONE;
    }
    let Some(ints) = a.to_integer(big) else {
        return det_bareiss(a, big);
    };
    let mut max_abs = Integer::from(0u32);
    for v in &ints {
        let a = Integer::from(v.clone().unsigned_abs());
        if a > max_abs {
            max_abs = a.clone();
        }
    }
    if max_abs == 0 {
        return Coeff8::ZERO;
    }
    let two_bound = det_two_bound(&max_abs, n);
    // Inline coefficients skip the decimal-string reduction per prime.
    let small: Option<Vec<i64>> = a.data.iter().map(|c| c.as_small_int()).collect();

    let mut run = CrtRun::new();
    for &p in primes::primes_59bit_cached() {
        let mut mat: Vec<u64> = match &small {
            Some(vals) => vals
                .iter()
                .map(|&v| (v as i128).rem_euclid(p as i128) as u64)
                .collect(),
            None => ints.iter().map(|v| integer_mod_u64(v, p)).collect(),
        };
        let r = det_mod_prime_u64(&mut mat, n, p);
        let bits = 64 - p.leading_zeros();
        if run.add(p, r, &two_bound, bits) {
            return run.finish(big);
        }
    }
    run.finish(big)
}

/// Single-wave 30-bit CRT for moderate `n`: the Hadamard bound fixes how many
/// primes are needed, so reduce them all once and run every prime LU in one
/// persistent-pool batch. The chunked first/extra-batch flow (which pays a
/// dispatch per eight primes) remains for large matrices where the flat
/// reduction buffer would be too big.
fn det_modular_30_single_batch(
    ints: &[Integer],
    small: Option<&[i64]>,
    two_bound: &Integer,
    n: usize,
    big: &BigArena,
) -> Option<Coeff8> {
    let bits = two_bound.significant_bits() as usize;
    let need = bits / 30 + 3;
    if need > 70 {
        return None;
    }
    let mut primes: Vec<u64> = NTT_PRIMES_30.iter().map(|p| p.p as u64).collect();
    for p in primes::descending_primes(1u64 << 30, need + 8) {
        if !primes.contains(&p) {
            primes.push(p);
        }
        if primes.len() >= need {
            break;
        }
    }
    if primes.len() < need {
        return None;
    }
    primes.truncate(need);
    let np = primes.len();
    // One task per prime: reduce into a private buffer and run the SIMD LU in
    // place. The reduction thus overlaps the per-prime kernels instead of
    // forming a serial phase before the batch.
    let dets: Vec<u32> = if np > 1 {
        zym_core::map(np, |pi| {
            let p = primes[pi];
            let mut data = vec![0u32; n * n];
            reduce_into(ints, small, p, &mut data);
            zym_gpu::simd_lu::det_mod_prime_simd(p as u32, &mut data, n)
        })
    } else {
        let mut data = reduce_u32(ints, small, primes[0]);
        vec![zym_gpu::simd_lu::det_mod_prime_simd(
            primes[0] as u32,
            &mut data,
            n,
        )]
    };
    let mut run = CrtRun::new();
    for (pi, &p) in primes.iter().enumerate() {
        if run.add(p, dets[pi] as u64, two_bound, 30) {
            return Some(run.finish(big));
        }
    }
    Some(run.finish(big))
}

/// Dimension at or above which CRT primes are dispatched in thread-aligned
/// waves instead of the fixed eight-prime first batch followed by chunked
/// extra waves.
pub const PARALLEL_WAVE_MIN_DIM: usize = 100;

/// Upper bound on the number of primes the wave dispatcher will schedule; a
/// wider Hadamard bound falls back to the chunked extra-prime flow.
const MAX_WAVE_PRIMES: usize = 256;

/// Cached deterministic 30-bit primes, descending from `2^30` (the eight
/// fixed NTT primes used by the first batch are a separate, smaller list).
fn thirty_bit_primes(count: usize) -> &'static [u64] {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Vec<u64>> = OnceLock::new();
    let all = CACHE.get_or_init(|| primes::descending_primes(1u64 << 30, MAX_WAVE_PRIMES + 8));
    &all[..count.min(all.len())]
}

/// Reduces one integer entry modulo `p` (in `0..p`).
///
/// The benchmark matrices have `|v| < p`; those entries avoid a hardware
/// division entirely, which is what makes the reduction phase cheap next to
/// the modular LU.
#[inline]
fn reduce_i64_mod(v: i64, p: u64) -> u32 {
    let pi = p as i64;
    if v >= 0 {
        if v < pi {
            v as u32
        } else {
            (v % pi) as u32
        }
    } else if v > -pi {
        (v + pi) as u32
    } else {
        v.rem_euclid(pi) as u32
    }
}

/// Fills `buf` with the matrix reduced modulo `p`.
fn reduce_into(ints: &[Integer], small: Option<&[i64]>, p: u64, buf: &mut [u32]) {
    match small {
        Some(vals) => {
            for (dst, &v) in buf.iter_mut().zip(vals.iter()) {
                *dst = reduce_i64_mod(v, p);
            }
        }
        None => {
            for (dst, v) in buf.iter_mut().zip(ints.iter()) {
                *dst = integer_mod_u64(v, p) as u32;
            }
        }
    }
}

/// Thread-aligned prime waves for large matrices.
///
/// Each wave hands one prime to each available worker: the worker reduces the
/// matrix into its own `n x n` scratch buffer (reused across waves through the
/// buffer pool) and runs the AVX2 Montgomery LU in place. The CRT consumes the
/// wave's determinants in prime order and keeps the exact 100-bit stability
/// certificate. Returns `None` only when the Hadamard bound needs more primes
/// than [`MAX_WAVE_PRIMES`].
fn det_modular_30_waves(
    ints: &[Integer],
    small: Option<&[i64]>,
    two_bound: &Integer,
    n: usize,
    big: &BigArena,
    threads: usize,
) -> Option<Coeff8> {
    let bits = two_bound.significant_bits() as usize;
    let need = bits / 30 + 3;
    if need > MAX_WAVE_PRIMES {
        return None;
    }
    let mut primes: Vec<u64> = NTT_PRIMES_30.iter().map(|p| p.p as u64).collect();
    for &p in thirty_bit_primes(need.saturating_sub(primes.len()) + 8) {
        if !primes.contains(&p) {
            primes.push(p);
        }
        if primes.len() >= need {
            break;
        }
    }
    if primes.len() < need {
        return None;
    }
    let threads = threads.max(1);
    let pool: std::sync::Mutex<Vec<Vec<u32>>> =
        std::sync::Mutex::new((0..threads).map(|_| vec![0u32; n * n]).collect());
    let mut run = CrtRun::new();
    let mut start = 0usize;
    while start < primes.len() {
        let end = (start + threads).min(primes.len());
        let wave = &primes[start..end];
        // The persistent zym-core pool keeps its workers spinning between
        // waves; a Rayon dispatch per wave pays its park/wake latency on top
        // of the (short) per-prime kernels.
        let dets: Vec<u32> = zym_core::map(wave.len(), |i| {
            let p = wave[i];
            let mut buf = pool
                .lock()
                .expect("wave buffer pool")
                .pop()
                .unwrap_or_else(|| vec![0u32; n * n]);
            reduce_into(ints, small, p, &mut buf);
            let det = zym_gpu::simd_lu::det_mod_prime_simd(p as u32, &mut buf, n);
            pool.lock().expect("wave buffer pool").push(buf);
            det
        });
        for (pi, &p) in wave.iter().enumerate() {
            if run.add(p, dets[pi] as u64, two_bound, 30) {
                return Some(run.finish(big));
            }
        }
        start = end;
    }
    Some(run.finish(big))
}

/// Determinant-only CPU batch: skips the reduced-matrix export and runs every
/// prime through the general Montgomery AVX2 kernel. A singular prime
/// contributes the mathematically correct residue zero. Independent primes are
/// a natural parallel batch; the persistent zym-core pool avoids Rayon's wake
/// cost on short per-prime kernels.
fn det_batch_cpu(batch: &[zym_poly::fft::primes::NttPrime30], flat: &[u32], n: usize) -> Vec<u32> {
    let ps: Vec<u32> = batch.iter().map(|p| p.p).collect();
    let np = ps.len();
    if np > 1 && n >= PARALLEL_PRIME_MIN_DIM {
        zym_core::map(np, |pi| {
            zym_gpu::simd_lu::det_mod_batch_simd(
                &ps[pi..pi + 1],
                &flat[pi * n * n..(pi + 1) * n * n],
                n,
            )[0]
        })
    } else {
        zym_gpu::simd_lu::det_mod_batch_simd(&ps, flat, n)
    }
}

/// 30-bit batched multi-modular determinant (CPU SIMD or hardware GPU).
///
/// Projects onto the fixed 30-bit NTT primes, runs batched modular LU (a real
/// GPU device above [`GPU_LU_MIN_DIM`], otherwise the `wide::u32x8` SIMD
/// pipeline for `n >= 128`), CRTs the determinants, and stops when the result
/// has been stable for 100 bits or the Hadamard-size bound is reached.
pub fn det_modular_30(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    assert!(a.is_square(), "determinant requires a square matrix");
    let n = a.rows;
    if n == 0 {
        return Coeff8::ONE;
    }
    let Some(ints) = a.to_integer(big) else {
        // Rational matrices fall back to the fraction-free path; the modular
        // reduction is only defined for integers.
        return det_bareiss(a, big);
    };
    let mut max_abs = Integer::from(0u32);
    for v in &ints {
        let a = Integer::from(v.clone().unsigned_abs());
        if a > max_abs {
            max_abs = a.clone();
        }
    }
    if max_abs == 0 {
        return Coeff8::ZERO;
    }
    let two_bound = det_two_bound(&max_abs, n);

    let mut run = CrtRun::new();
    let mut used: Vec<u64> = Vec::new();

    // First batch: the eight known NTT primes, through the batched LU pipeline.
    let batch: Vec<_> = NTT_PRIMES_30.iter().copied().collect();
    let small: Option<Vec<i64>> = a.data.iter().map(|c| c.as_small_int()).collect();
    if n <= 96 {
        if let Some(out) = det_modular_30_single_batch(&ints, small.as_deref(), &two_bound, n, big)
        {
            return out;
        }
    }
    // Large matrices use thread-aligned prime waves: each worker reduces one
    // prime into a reused scratch buffer and runs the SIMD LU, so neither the
    // reduction nor a fixed eight-prime first batch leaves cores idle.
    if n >= PARALLEL_WAVE_MIN_DIM {
        let threads = zym_core::parallel::par_width().max(1);
        if let Some(out) =
            det_modular_30_waves(&ints, small.as_deref(), &two_bound, n, big, threads)
        {
            return out;
        }
    }
    let mut flat = vec![0u32; batch.len() * n * n];
    for (pi, prime) in batch.iter().enumerate() {
        let p = prime.p as u64;
        reduce_into(
            &ints,
            small.as_deref(),
            p,
            &mut flat[pi * n * n..(pi + 1) * n * n],
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    let dets: Vec<u32> = if n >= GPU_LU_MIN_DIM {
        let ctx = lu_context(n);
        match zym_gpu::mat_mod::batched_lu(ctx, &batch, &flat, n) {
            Ok(lu) => lu.determinants,
            Err(_) => {
                // A singular prime aborts the batch: evaluate each prime alone.
                let mut out = Vec::with_capacity(batch.len());
                for (pi, prime) in batch.iter().enumerate() {
                    let mut mat = flat[pi * n * n..(pi + 1) * n * n].to_vec();
                    out.push(det_mod_prime(&mut mat, n, prime.p as u64));
                }
                out
            }
        }
    } else {
        det_batch_cpu(&batch, &flat, n)
    };
    #[cfg(target_arch = "wasm32")]
    let dets: Vec<u32> = det_batch_cpu(&batch, &flat, n);
    for (pi, prime) in batch.iter().enumerate() {
        let p = prime.p as u64;
        used.push(p);
        if run.add(p, dets[pi] as u64, &two_bound, 30) {
            return run.finish(big);
        }
    }

    // Extra generated primes if the first batch was not enough (big entries).
    // Every prime is an arbitrary odd 30-bit prime with no Fourier structure;
    // the general Montgomery AVX2 batch kernel handles them all, so the extra
    // path runs at the same speed as the fixed-prime first batch.
    let extra: Vec<u64> = primes::descending_primes(1u64 << 30, 64)
        .into_iter()
        .filter(|p| !used.contains(p))
        .collect();
    let chunk_size = if n >= 96 {
        (zym_core::parallel::par_width().max(1) * 2).max(8)
    } else {
        8
    };
    let mut start = 0usize;
    while start < extra.len() {
        let end = (start + chunk_size).min(extra.len());
        let chunk = &extra[start..end];
        let mut flat = vec![0u32; chunk.len() * n * n];
        for (ci, &p) in chunk.iter().enumerate() {
            let mat = reduce_u32(&ints, small.as_deref(), p);
            flat[ci * n * n..(ci + 1) * n * n].copy_from_slice(&mat);
        }
        let ps: Vec<u32> = chunk.iter().map(|&p| p as u32).collect();
        let np = ps.len();
        let dets = if np > 1 && n >= PARALLEL_PRIME_MIN_DIM {
            zym_core::map(np, |pi| {
                zym_gpu::simd_lu::det_mod_batch_simd(
                    &ps[pi..pi + 1],
                    &flat[pi * n * n..(pi + 1) * n * n],
                    n,
                )[0]
            })
        } else {
            zym_gpu::simd_lu::det_mod_batch_simd(&ps, &flat, n)
        };
        for (ci, &p) in chunk.iter().enumerate() {
            used.push(p);
            if run.add(p, dets[ci] as u64, &two_bound, 30) {
                return run.finish(big);
            }
        }
        start = end;
    }
    run.finish(big)
}

/// Hadamard-style determinant bound: `2 * n! * max|A|^n`.
fn det_two_bound(max_abs: &Integer, n: usize) -> Integer {
    let mut bound = Integer::from(1u32);
    for i in 1..=n {
        bound *= Integer::from(i as u64);
    }
    bound *= max_abs.pow(n as u64);
    bound * Integer::from(2u32)
}

/// Running CRT state with the FLINT "stable for 100 bits" early stop.
struct CrtRun {
    acc: crate::crt::CrtAccumulator,
    stable_bits: u32,
}

impl CrtRun {
    fn new() -> Self {
        Self {
            acc: crate::crt::CrtAccumulator::new(),
            stable_bits: 0,
        }
    }

    fn add(&mut self, p: u64, r: u64, bound: &Integer, prime_bits: u32) -> bool {
        let old = self.acc.symmetric();
        if !self.acc.add_checked(r, p) {
            // Not coprime with the accumulated modulus: skip the prime.
            return false;
        }
        let new = self.acc.symmetric();
        if new != old {
            self.stable_bits = prime_bits;
        } else if new != 0 {
            self.stable_bits += prime_bits;
        } else {
            // Repeated zero residues do not prove `det == 0`; only the modulus
            // exceeding the Hadamard bound does.
            self.stable_bits = 0;
        }
        self.stable_bits >= CRT_STABLE_BITS || self.acc.modulus > *bound
    }

    fn finish(&self, big: &BigArena) -> Coeff8 {
        self.acc.to_coeff8(big)
    }
}

/// Reduces integer entries to `u32` residues, using the unpacked inline image
/// when available (no decimal-string conversion).
fn reduce_u32(ints: &[Integer], small: Option<&[i64]>, p: u64) -> Vec<u32> {
    let len = match small {
        Some(vals) => vals.len(),
        None => ints.len(),
    };
    let mut out = vec![0u32; len];
    reduce_into(ints, small, p, &mut out);
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn det_mod_prime(mat: &mut [u32], n: usize, p: u64) -> u32 {
    // Division-free modular multiplication for the O(n^3) elimination.
    let m = zym_core::Nmod::new(p);
    let mut det = 1u64;
    let mut sign = false;
    for col in 0..n {
        let Some(piv) = (col..n).find(|&r| mat[r * n + col] != 0) else {
            return 0;
        };
        if piv != col {
            for c in 0..n {
                mat.swap(piv * n + c, col * n + c);
            }
            sign = !sign;
        }
        let pivot = mat[col * n + col] as u64;
        det = m.mul(det, pivot);
        let inv = m.inv(pivot).expect("non-zero pivot");
        for r in col + 1..n {
            let factor = mat[r * n + col] as u64;
            if factor == 0 {
                continue;
            }
            let f = m.mul(factor, inv);
            for c in col..n {
                let sub = m.mul(f, mat[col * n + c] as u64);
                let cur = mat[r * n + c] as u64;
                mat[r * n + c] = m.sub(cur, sub) as u32;
            }
            mat[r * n + col] = 0;
        }
    }
    if sign {
        det = m.neg(det);
    }
    det as u32
}

/// 59-bit modular determinant: the blocked path takes over for large `n`.
fn det_mod_prime_u64(mat: &mut [u64], n: usize, p: u64) -> u64 {
    if n >= BLOCKED_U64_MIN_DIM {
        det_mod_prime_u64_blocked(mat, n, p)
    } else {
        det_mod_prime_u64_unblocked(mat, n, p)
    }
}

/// Dimension at or above which the blocked 59-bit kernel is used. A/B in
/// p4.2: the blocked panel + delayed-reduction GEMM wins from 32 rows.
const BLOCKED_U64_MIN_DIM: usize = 32;

/// Row-parallel trailing GEMM only above this dimension; below it the Rayon
/// fan-out dominates the 59-bit kernel itself.
const PARALLEL_U64_BLOCK_MIN_DIM: usize = 192;

/// Blocked 59-bit right-looking LU determinant.
///
/// Products are `< 2^118`, so a `u128` accumulator holds sixteen of them
/// before one conditional reduction. The panel factorisation keeps the raw
/// L multipliers (unit-diagonal L, unnormalised U), the upper strip is the
/// triangular solve `U12 = L11^-1 A12`, and the trailing update is the
/// delayed-reduction GEMM `C -= L21 U12` split across Rayon row chunks.
fn det_mod_prime_u64_blocked(mat: &mut [u64], n: usize, p: u64) -> u64 {
    const B: usize = 32;
    const ACC_LIMIT: usize = 16;
    let m = zym_core::Nmod::new(p);
    let p128 = p as u128;
    let mut det = 1u64;
    let mut sign = false;

    let mut k = 0usize;
    while k < n {
        let end = (k + B).min(n);
        // 1. Panel factorisation.
        for col in k..end {
            let Some(piv) = (col..n).find(|&r| mat[r * n + col] != 0) else {
                return 0;
            };
            if piv != col {
                for c in 0..n {
                    mat.swap(piv * n + c, col * n + c);
                }
                sign = !sign;
            }
            let pivot = mat[col * n + col];
            det = m.mul(det, pivot);
            let inv = m.inv(pivot).expect("non-zero pivot");
            for r in (col + 1)..n {
                let factor = mat[r * n + col];
                if factor == 0 {
                    continue;
                }
                let f = m.mul(factor, inv);
                mat[r * n + col] = f;
                for c in (col + 1)..end {
                    // Division-free Montgomery-style reduction; the old
                    // `u128 % p` cost a hardware divide per element.
                    let sub = m.mul(f, mat[col * n + c]);
                    mat[r * n + c] = m.sub(mat[r * n + c], sub);
                }
            }
        }

        // 2. Upper strip: forward substitution with delayed reduction.
        if end < n {
            let width = n - end;
            for r in k..end {
                let lrow = r * n + k;
                let dst = r * n + end;
                for c in 0..width {
                    let mut acc: u128 = 0;
                    let mut cnt = 0usize;
                    for t in k..r {
                        acc += mat[lrow + (t - k)] as u128 * mat[t * n + end + c] as u128;
                        cnt += 1;
                        if cnt == ACC_LIMIT {
                            acc %= p128;
                            cnt = 0;
                        }
                    }
                    let sub = (acc % p128) as u64;
                    mat[dst + c] = m.sub(mat[dst + c], sub);
                }
            }
        }

        // 3. Trailing GEMM: C -= L21 * U12.
        if end < n {
            let width = n - end;
            let u12: Vec<u64> = (k..end)
                .flat_map(|t| mat[t * n + end..t * n + n].iter().copied())
                .collect();
            let (_, tail) = mat.split_at_mut(end * n);
            let update_row = |row: &mut [u64]| {
                let (head, cells) = row.split_at_mut(end);
                let l = &head[k..end];
                for (c, cell) in cells.iter_mut().enumerate() {
                    let mut acc: u128 = 0;
                    let mut cnt = 0usize;
                    for (ti, &lv) in l.iter().enumerate() {
                        acc += lv as u128 * u12[ti * width + c] as u128;
                        cnt += 1;
                        if cnt == ACC_LIMIT {
                            acc %= p128;
                            cnt = 0;
                        }
                    }
                    let sub = (acc % p128) as u64;
                    *cell = m.sub(*cell, sub);
                }
            };
            // Row-parallel only for genuinely large matrices: a Rayon
            // fan-out costs ~1 ms on WSL2, more than the whole GEMM below
            // ~192 rows.
            if n >= PARALLEL_U64_BLOCK_MIN_DIM {
                let target = (zym_core::parallel::par_width().max(1) / 2).max(1);
                let min_len = width.div_ceil(target).max(8);
                tail.par_chunks_mut(n)
                    .with_min_len(min_len)
                    .for_each(update_row);
            } else {
                for row in tail.chunks_mut(n) {
                    update_row(row);
                }
            }
        }

        k = end;
    }
    if sign {
        det = m.neg(det);
    }
    det
}

/// 59-bit scalar modular determinant (values do not fit a `u32`).
fn det_mod_prime_u64_unblocked(mat: &mut [u64], n: usize, p: u64) -> u64 {
    let m = zym_core::Nmod::new(p);
    let mut det = 1u64;
    let mut sign = false;
    for col in 0..n {
        let Some(piv) = (col..n).find(|&r| mat[r * n + col] != 0) else {
            return 0;
        };
        if piv != col {
            for c in 0..n {
                mat.swap(piv * n + c, col * n + c);
            }
            sign = !sign;
        }
        let pivot = mat[col * n + col];
        det = m.mul(det, pivot);
        let inv = m.inv(pivot).expect("non-zero pivot");
        for r in col + 1..n {
            let factor = mat[r * n + col];
            if factor == 0 {
                continue;
            }
            let f = m.mul(factor, inv);
            for c in col..n {
                let sub = m.mul(f, mat[col * n + c]);
                let cur = mat[r * n + c];
                mat[r * n + c] = m.sub(cur, sub);
            }
            mat[r * n + col] = 0;
        }
    }
    if sign {
        det = m.neg(det);
    }
    det
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random_59_matrix(n: usize, seed: u64, p: u64) -> Vec<u64> {
        let mut state = seed;
        let mut a = vec![0u64; n * n];
        for slot in a.iter_mut() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *slot = (state >> 17) % (p - 1) + 1;
        }
        for i in 0..n {
            a[i * n + i] = (10_000 + i as u64) % p;
        }
        a
    }

    #[test]
    fn blocked_59bit_matches_scalar() {
        let p = zym_core::primes::primes_59bit(1)[0];
        for seed in [0x1234_5678_9abc_def0u64, 0xdead_beef_cafe_babe, 7] {
            for n in [2usize, 17, 64, 192, 200] {
                let a = random_59_matrix(n, seed, p);
                let mut b = a.clone();
                let mut c = a.clone();
                let scalar = det_mod_prime_u64_unblocked(&mut b, n, p);
                let blocked = det_mod_prime_u64_blocked(&mut c, n, p);
                assert_eq!(scalar, blocked, "seed={seed} n={n}");
                if n >= BLOCKED_U64_MIN_DIM {
                    let dispatched = det_mod_prime_u64(&mut a.clone(), n, p);
                    assert_eq!(scalar, dispatched, "dispatch seed={seed} n={n}");
                }
            }
        }
    }

    #[test]
    fn blocked_59bit_singular_is_zero() {
        let p = zym_core::primes::primes_59bit(1)[0];
        let n = 200usize;
        let mut a = random_59_matrix(n, 42, p);
        for c in 0..n {
            a[n + c] = a[c];
        }
        assert_eq!(det_mod_prime_u64_blocked(&mut a.clone(), n, p), 0);
        assert_eq!(det_mod_prime_u64(&mut a.clone(), n, p), 0);
    }

    /// Straight bareiss over local malachite integers, used as the
    /// differential reference for the dynamic i128/promotion kernel.
    fn reference_det(n: usize, vals: &[i64]) -> Integer {
        use malachite_base::num::arithmetic::traits::DivExact;
        let mut m: Vec<Integer> = vals.iter().map(|&v| Integer::from(v)).collect();
        let mut sign = Integer::from(1u32);
        let mut prev = Integer::from(1u32);
        for k in 0..n - 1 {
            if m[k * n + k] == 0 {
                let Some(piv) = (k + 1..n).find(|&r| m[r * n + k] != 0) else {
                    return Integer::from(0u32);
                };
                for c in 0..n {
                    m.swap(k * n + c, piv * n + c);
                }
                sign = -sign;
            }
            let piv = m[k * n + k].clone();
            for i in k + 1..n {
                let factor = m[i * n + k].clone();
                for j in k + 1..n {
                    let idx = i * n + j;
                    let num = &m[idx] * &piv - &factor * &m[k * n + j];
                    m[idx] = num.div_exact(&prev);
                }
                m[i * n + k] = Integer::from(0u32);
            }
            prev = piv;
        }
        sign * m[n * n - 1].clone()
    }

    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state
    }

    fn random_matrix(n: usize, seed: u64, bound: i64) -> (DenseMatrix, Vec<i64>) {
        let mut state = seed;
        let mut vals = Vec::with_capacity(n * n);
        for _ in 0..n * n {
            let span = (2 * bound + 1) as u64;
            vals.push((lcg(&mut state) % span) as i64 - bound);
        }
        let a = DenseMatrix::from_i64(n, n, &vals);
        (a, vals)
    }

    #[test]
    fn bareiss_dynamic_overflow_matches_integer_reference() {
        let big = BigArena::new();
        for &bound in &[9i64, 1_000, 1_000_000] {
            for n in [2usize, 5, 8, 12, 16] {
                for seed in [7u64, 0x1234_5678, 0xdead_beef] {
                    let (a, vals) = random_matrix(n, seed + n as u64, bound);
                    let expected = reference_det(n, &vals);
                    let got = det_bareiss(&a, &big);
                    assert!(
                        got.content_eq(Coeff8::demote(BigVal::from_integer(expected), &big), &big),
                        "bound={bound} n={n} seed={seed}"
                    );
                }
            }
        }
    }

    #[test]
    fn bareiss_i128_fast_path_matches_cofactor() {
        let big = BigArena::new();
        for n in [3usize, 4, 5] {
            for seed in [1u64, 99, 0xabc] {
                let (a, _) = random_matrix(n, seed, 9);
                assert!(det_bareiss(&a, &big).content_eq(det_cofactor(&a, &big), &big));
            }
        }
    }

    /// Deterministic diagonal matrix with a known determinant: entry `i+2`
    /// on the diagonal, small off-diagonal noise that cancels in the
    /// determinant (strictly upper-triangular noise leaves a triangular
    /// matrix).
    fn diagonal_reference(n: usize, seed: u64) -> (DenseMatrix, Integer) {
        let mut state = seed;
        let mut vals = vec![0i64; n * n];
        let mut expected = Integer::from(1u32);
        for i in 0..n {
            let d = (i as i64 % 5) + 2;
            vals[i * n + i] = d;
            expected *= Integer::from(d as u64);
            for j in i + 1..n {
                vals[i * n + j] = (lcg(&mut state) % 7) as i64 - 3;
            }
        }
        (DenseMatrix::from_i64(n, n, &vals), expected)
    }

    #[test]
    fn wave_det_matches_reference_on_one_and_many_threads() {
        let big = BigArena::new();
        for &n in &[64usize, 96, 128, 160] {
            let (a, expected) = diagonal_reference(n, 0xA11CE ^ n as u64);
            let ints = a.to_integer(&big).expect("integer matrix");
            let small: Vec<i64> = a.data.iter().map(|c| c.as_small_int().unwrap()).collect();
            let mut max_abs = Integer::from(0u32);
            for v in &ints {
                let abs = Integer::from(v.clone().unsigned_abs());
                if abs > max_abs {
                    max_abs = abs;
                }
            }
            let bound = det_two_bound(&max_abs, n);
            let want = Coeff8::demote(BigVal::from_integer(expected.clone()), &big);
            // Third, independent exact reference: the fraction-free Bareiss
            // kernel (whose i128 path, big-integer promotion and scalar
            // fallbacks are themselves differentially tested against a
            // malachite reference at n <= 16).
            assert!(
                det_bareiss(&a, &big).content_eq(want, &big),
                "n={n} Bareiss reference mismatch"
            );
            for &threads in &[1usize, 16] {
                let got = det_modular_30_waves(&ints, Some(&small), &bound, n, &big, threads)
                    .expect("wave path");
                assert!(
                    got.content_eq(want, &big),
                    "n={n} threads={threads} diagonal determinant mismatch"
                );
                assert!(
                    det_modular_30(&a, &big).content_eq(want, &big),
                    "n={n} full dispatch mismatch"
                );
            }

            // Singular: copy row 0 into row 1.
            let mut vals: Vec<i64> = small.clone();
            for j in 0..n {
                vals[n + j] = vals[j];
            }
            let singular = DenseMatrix::from_i64(n, n, &vals);
            assert!(det_modular_30_waves(
                &singular.to_integer(&big).unwrap(),
                Some(&vals),
                &bound,
                n,
                &big,
                16,
            )
            .unwrap()
            .content_eq(Coeff8::ZERO, &big));

            // Row swap: columns 0 and 1 carry different diagonal entries, so
            // swapping rows 0 and 1 flips the sign.
            let mut swapped = small.clone();
            for j in 0..n {
                swapped.swap(j, n + j);
            }
            let swapped_m = DenseMatrix::from_i64(n, n, &swapped);
            let swapped_ints = swapped_m.to_integer(&big).unwrap();
            let mut swapped_max = Integer::from(0u32);
            for v in &swapped_ints {
                let abs = Integer::from(v.clone().unsigned_abs());
                if abs > swapped_max {
                    swapped_max = abs;
                }
            }
            let swapped_bound = det_two_bound(&swapped_max, n);
            let neg = Coeff8::demote(
                BigVal::from_integer(Integer::from(0u32) - expected.clone()),
                &big,
            );
            let got =
                det_modular_30_waves(&swapped_ints, Some(&swapped), &swapped_bound, n, &big, 16)
                    .unwrap();
            assert!(
                got.content_eq(neg, &big),
                "n={n} row-swapped determinant must flip sign"
            );
        }
    }

    #[test]
    fn fast_reduction_matches_modulo() {
        for &p in &[998_244_353u64, 1_073_741_824 - 69] {
            for v in [
                0i64,
                1,
                -1,
                12_345,
                -12_345,
                p as i64 - 1,
                -(p as i64) + 1,
                p as i64,
                -(p as i64),
                (p as i64) * 3 + 7,
            ] {
                assert_eq!(
                    reduce_i64_mod(v, p),
                    v.rem_euclid(p as i64) as u32,
                    "v={v} p={p}"
                );
            }
        }
    }
}
