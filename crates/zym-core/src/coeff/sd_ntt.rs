//! FLINT `fft_small`-style 50-bit floating-point NTT and its use as the
//! big-integer multiplier above the limb threshold.
//!
//! The transform works directly on `f64` values in `[0, p)`, where `p` is one
//! of FLINT's eight 50-bit primes. Reduction uses the double-double Barrett
//! identity
//!
//! ```text
//! h = a*b;  l = fma(a, b, -h);
//! q = round(h * 1/p);
//! r = fma(-q, p, h) + l;
//! ```
//!
//! Every intermediate (`h - q*p` and `r`) is an integer below `2^51` and hence
//! exactly representable: the products themselves are rounded once, but the
//! FMA error term `l` recovers the low bits exactly, so `r == a*b - q*p` in
//! exact arithmetic. One conditional add/subtract brings the result back to
//! `[0, p)`.
//!
//! AVX2+FMA kernels process four lanes at a time behind
//! `is_x86_feature_detected!`; the scalar `f64::mul_add` path is the portable
//! fallback (and is what `wasm32` uses).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use malachite_base::num::arithmetic::traits::UnsignedAbs;
use malachite_base::num::logic::traits::SignificantBits;
use malachite_nz::integer::Integer;
use malachite_nz::natural::Natural;
use malachite_nz::platform::Limb;

/// One of FLINT's 50-bit `fft_small` primes, `p = odd * 2^v2 + 1`, plus a
/// verified primitive root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SdPrime {
    pub p: u64,
    pub v2: u32,
    pub odd: u64,
    pub root: u64,
}

/// The eight 50-bit primes from `docs/research/02-flint-core.md` §4.5.
pub const SD_PRIMES: [SdPrime; 8] = [
    SdPrime {
        p: 1_108_307_720_798_209,
        v2: 44,
        odd: 63,
        root: 0,
    },
    SdPrime {
        p: 659_706_976_665_601,
        v2: 43,
        odd: 75,
        root: 0,
    },
    SdPrime {
        p: 1_086_317_488_242_689,
        v2: 42,
        odd: 247,
        root: 0,
    },
    SdPrime {
        p: 910_395_627_798_529,
        v2: 42,
        odd: 207,
        root: 0,
    },
    SdPrime {
        p: 699_289_395_265_537,
        v2: 42,
        odd: 159,
        root: 0,
    },
    SdPrime {
        p: 1_022_545_813_831_681,
        v2: 41,
        odd: 465,
        root: 0,
    },
    SdPrime {
        p: 1_013_749_720_809_473,
        v2: 41,
        odd: 461,
        root: 0,
    },
    SdPrime {
        p: 868_614_185_943_041,
        v2: 41,
        odd: 395,
        root: 0,
    },
];

#[inline]
fn mul_mod_u64(a: u64, b: u64, p: u64) -> u64 {
    ((a as u128 * b as u128) % p as u128) as u64
}

fn pow_mod_u64(mut base: u64, mut exp: u64, p: u64) -> u64 {
    let mut acc = 1u64 % p;
    base %= p;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mul_mod_u64(acc, base, p);
        }
        base = mul_mod_u64(base, base, p);
        exp >>= 1;
    }
    acc
}

/// Distinct prime factors of the odd part (all are small by construction).
fn odd_factors(mut odd: u64) -> Vec<u64> {
    let mut out = Vec::new();
    let mut d = 2u64;
    while d * d <= odd {
        if odd % d == 0 {
            out.push(d);
            while odd % d == 0 {
                odd /= d;
            }
        }
        d += 1;
    }
    if odd > 1 {
        out.push(odd);
    }
    out
}

/// Finds the smallest primitive root of `p = odd * 2^v2 + 1`.
///
/// The test must cover every prime factor of `p - 1`, including 2: testing only
/// the odd part and `g^(odd) != 1` admits quadratic residues such as 2 for the
/// first fft_small prime.
fn primitive_root(spec: &SdPrime) -> u64 {
    let mut factors = odd_factors(spec.odd);
    factors.push(2);
    let order = spec.p - 1;
    let mut g = 2u64;
    'cand: loop {
        for &q in &factors {
            if pow_mod_u64(g, order / q, spec.p) == 1 {
                g += 1;
                continue 'cand;
            }
        }
        return g;
    }
}

/// The eight primes with primitive roots filled in (computed once).
pub fn sd_primes() -> &'static [SdPrime; 8] {
    static PRIMES: OnceLock<[SdPrime; 8]> = OnceLock::new();
    PRIMES.get_or_init(|| {
        let mut out = SD_PRIMES;
        for spec in out.iter_mut() {
            spec.root = primitive_root(spec);
        }
        out
    })
}

/// Scalar reduction: `a*b*R^-1`-free Barrett via FMA, result in `[0, p)`.
#[inline(always)]
fn mulmod_f64(a: f64, b: f64, p: f64, inv_p: f64) -> f64 {
    let h = a * b;
    let l = a.mul_add(b, -h);
    let q = (h * inv_p).round();
    let r = (-q).mul_add(p, h) + l;
    if r < 0.0 {
        r + p
    } else if r >= p {
        r - p
    } else {
        r
    }
}

/// Per-stage twiddle tables (contiguous, one `Vec` per radix-2 stage).
struct TwiddleTables {
    fwd: Vec<Vec<f64>>,
    inv: Vec<Vec<f64>>,
}

/// Cache keyed by the exact prime and transform length. `log_n` alone would
/// alias a non-power-of-two length with a valid one sharing its bit width.
type TwCache = Mutex<HashMap<(u64, usize), Arc<TwiddleTables>>>;

fn twiddle_cache() -> &'static TwCache {
    static CACHE: OnceLock<TwCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn build_twiddles(prime: &SdPrime, n: usize, log_n: u32) -> TwiddleTables {
    let p = prime.p as f64;
    let inv_p = 1.0 / p;
    let mut fwd = Vec::with_capacity(log_n as usize);
    let mut inv = Vec::with_capacity(log_n as usize);
    let mut len = 2usize;
    // Stage `s` (block length `len`) uses `w_len = root^((p-1)/len)`.
    while len <= n {
        let half = len / 2;
        let w = pow_mod_u64(prime.root, (prime.p - 1) / len as u64, prime.p);
        let w_inv = pow_mod_u64(w, prime.p - 2, prime.p);
        let mut tf = Vec::with_capacity(half);
        let mut ti = Vec::with_capacity(half);
        let mut cur_f = 1.0f64;
        let mut cur_i = 1.0f64;
        let wf = w as f64;
        let wi = w_inv as f64;
        for _ in 0..half {
            tf.push(cur_f);
            ti.push(cur_i);
            cur_f = mulmod_f64(cur_f, wf, p, inv_p);
            cur_i = mulmod_f64(cur_i, wi, p, inv_p);
        }
        fwd.push(tf);
        inv.push(ti);
        len <<= 1;
    }
    TwiddleTables { fwd, inv }
}

fn cached_twiddles(prime: &SdPrime, n: usize) -> Arc<TwiddleTables> {
    debug_assert!(n > 0 && n.is_power_of_two());
    let log_n = n.trailing_zeros();
    let mut cache = twiddle_cache().lock().expect("twiddle cache poisoned");
    cache
        .entry((prime.p, n))
        .or_insert_with(|| Arc::new(build_twiddles(prime, n, log_n)))
        .clone()
}

fn bit_reverse(a: &mut [f64], log_n: u32) {
    let n = a.len();
    for i in 0..n {
        let j = (i as u64).reverse_bits().wrapping_shr(64 - log_n) as usize;
        if i < j {
            a.swap(i, j);
        }
    }
}

#[cfg(target_arch = "x86_64")]
fn fma_enabled() -> bool {
    use std::sync::OnceLock;
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| {
        std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma")
    })
}

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use std::arch::x86_64::*;

    /// Four-lane lazy Barrett multiplication. A twiddle is `< p` and the data
    /// lanes stay in `[0, 2p)`, so the exact difference `a*b - q*p` is below
    /// `p` in magnitude and only the negative branch needs correcting. The
    /// result is in `[0, p)`.
    #[inline(always)]
    unsafe fn mulmod4(a: __m256d, b: __m256d, pv: __m256d, invv: __m256d) -> __m256d {
        let zero = _mm256_setzero_pd();
        let h = _mm256_mul_pd(a, b);
        let l = _mm256_fmsub_pd(a, b, h);
        let q = _mm256_round_pd(
            _mm256_mul_pd(h, invv),
            _MM_FROUND_TO_NEAREST_INT | _MM_FROUND_NO_EXC,
        );
        let r = _mm256_fnmadd_pd(q, pv, h);
        let s = _mm256_add_pd(r, l);
        let neg = _mm256_cmp_pd(s, zero, _CMP_LT_OQ);
        // Masked add: fewer uops than a blendv on Zen 4.
        _mm256_add_pd(s, _mm256_and_pd(neg, pv))
    }

    /// Lazy add: result in `[0, 2p)` (one conditional subtract).
    #[inline(always)]
    unsafe fn addmod4(a: __m256d, b: __m256d, pv: __m256d) -> __m256d {
        let s = _mm256_add_pd(a, b);
        let ge = _mm256_cmp_pd(s, pv, _CMP_GE_OQ);
        _mm256_sub_pd(s, _mm256_and_pd(ge, pv))
    }

    /// Lazy subtract: result in `[0, 2p)` (one conditional add).
    #[inline(always)]
    unsafe fn submod4(a: __m256d, b: __m256d, pv: __m256d) -> __m256d {
        let d = _mm256_sub_pd(a, b);
        let neg = _mm256_cmp_pd(d, _mm256_setzero_pd(), _CMP_LT_OQ);
        _mm256_add_pd(d, _mm256_and_pd(neg, pv))
    }

    /// One fused radix-4 block: two radix-2 stages over a 2L block, four
    /// independent multiplication chains per iteration and half the data
    /// traffic of two separate passes.
    #[inline(always)]
    unsafe fn fused4(
        a: *mut f64,
        b: usize,
        len: usize,
        h: usize,
        j: usize,
        wa: *const f64,
        wb: *const f64,
        pv: __m256d,
        invv: __m256d,
    ) {
        let x0 = _mm256_loadu_pd(a.add(b + j));
        let x1 = _mm256_loadu_pd(a.add(b + j + h));
        let x2 = _mm256_loadu_pd(a.add(b + len + j));
        let x3 = _mm256_loadu_pd(a.add(b + len + j + h));
        let wav = _mm256_loadu_pd(wa.add(j));
        let wb0 = _mm256_loadu_pd(wb.add(j));
        let wb1 = _mm256_loadu_pd(wb.add(j + h));
        // Stage A: u + wA*v and u - wA*v for both L-blocks.
        let v1 = mulmod4(wav, x1, pv, invv);
        let v3 = mulmod4(wav, x3, pv, invv);
        let a0 = addmod4(x0, v1, pv);
        let a1 = submod4(x0, v1, pv);
        let a2 = addmod4(x2, v3, pv);
        let a3 = submod4(x2, v3, pv);
        // Stage B: the same pattern with the 2L-block twiddles.
        let c0 = mulmod4(wb0, a2, pv, invv);
        let c1 = mulmod4(wb1, a3, pv, invv);
        let y0 = addmod4(a0, c0, pv);
        let y2 = submod4(a0, c0, pv);
        let y1 = addmod4(a1, c1, pv);
        let y3 = submod4(a1, c1, pv);
        _mm256_storeu_pd(a.add(b + j), y0);
        _mm256_storeu_pd(a.add(b + j + h), y1);
        _mm256_storeu_pd(a.add(b + len + j), y2);
        _mm256_storeu_pd(a.add(b + len + j + h), y3);
    }

    /// Fused radix-4 transform core shared by the forward and inverse kernels.
    #[inline(always)]
    unsafe fn transform(a: &mut [f64], tw: &[Vec<f64>], p: f64) {
        let n = a.len();
        let pv = _mm256_set1_pd(p);
        let invv = _mm256_set1_pd(1.0 / p);
        super::bit_reverse(a, n.trailing_zeros());
        let ptr = a.as_mut_ptr();
        let inv_p = 1.0 / p;
        let stages = tw.len();
        let mut s = 0usize;
        let mut len = 2usize;
        while s + 1 < stages {
            let h = len / 2;
            let l2 = len * 2;
            let wa = tw[s].as_ptr();
            let wb = tw[s + 1].as_ptr();
            let mut b = 0usize;
            while b < n {
                let mut j = 0usize;
                while j + 8 <= h {
                    fused4(ptr, b, len, h, j, wa, wb, pv, invv);
                    fused4(ptr, b, len, h, j + 4, wa, wb, pv, invv);
                    j += 8;
                }
                while j + 4 <= h {
                    fused4(ptr, b, len, h, j, wa, wb, pv, invv);
                    j += 4;
                }
                while j < h {
                    let x0 = *ptr.add(b + j);
                    let x1 = *ptr.add(b + j + h);
                    let x2 = *ptr.add(b + len + j);
                    let x3 = *ptr.add(b + len + j + h);
                    let wav = *wa.add(j);
                    let v1 = super::mulmod_f64(wav, x1, p, inv_p);
                    let v3 = super::mulmod_f64(wav, x3, p, inv_p);
                    let a0 = if x0 + v1 >= p { x0 + v1 - p } else { x0 + v1 };
                    let a1 = if x0 >= v1 { x0 - v1 } else { x0 + p - v1 };
                    let a2 = if x2 + v3 >= p { x2 + v3 - p } else { x2 + v3 };
                    let a3 = if x2 >= v3 { x2 - v3 } else { x2 + p - v3 };
                    let c0 = super::mulmod_f64(*wb.add(j), a2, p, inv_p);
                    let c1 = super::mulmod_f64(*wb.add(j + h), a3, p, inv_p);
                    let y0 = if a0 + c0 >= p { a0 + c0 - p } else { a0 + c0 };
                    let y2 = if a0 >= c0 { a0 - c0 } else { a0 + p - c0 };
                    let y1 = if a1 + c1 >= p { a1 + c1 - p } else { a1 + c1 };
                    let y3 = if a1 >= c1 { a1 - c1 } else { a1 + p - c1 };
                    *ptr.add(b + j) = y0;
                    *ptr.add(b + j + h) = y1;
                    *ptr.add(b + len + j) = y2;
                    *ptr.add(b + len + j + h) = y3;
                    j += 1;
                }
                b += l2;
            }
            s += 2;
            // Each fused pass consumes two radix-2 stages, i.e. the block
            // length grows by 4x: next L = 2 * (2L) = 4L.
            len <<= 2;
        }
        // Odd stage count: finish with the remaining radix-2 stage (len == n).
        if s < stages {
            let table = &tw[s];
            let half = len / 2;
            let mut b = 0usize;
            while b < n {
                let mut j = 0usize;
                while j + 4 <= half {
                    let w = _mm256_loadu_pd(table.as_ptr().add(j));
                    let u = _mm256_loadu_pd(ptr.add(b + j));
                    let v = _mm256_loadu_pd(ptr.add(b + j + half));
                    let t = mulmod4(w, v, pv, invv);
                    _mm256_storeu_pd(ptr.add(b + j), addmod4(u, t, pv));
                    _mm256_storeu_pd(ptr.add(b + j + half), submod4(u, t, pv));
                    j += 4;
                }
                while j < half {
                    let t = super::mulmod_f64(table[j], *ptr.add(b + j + half), p, inv_p);
                    let u = *ptr.add(b + j);
                    *ptr.add(b + j) = if u + t >= p { u + t - p } else { u + t };
                    *ptr.add(b + j + half) = if u >= t { u - t } else { u + p - t };
                    j += 1;
                }
                b += len;
            }
        }
    }

    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn forward(a: &mut [f64], tw: &[Vec<f64>], p: f64) {
        transform(a, tw, p);
    }

    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn inverse(a: &mut [f64], tw: &[Vec<f64>], p: f64) {
        let n = a.len();
        let pv = _mm256_set1_pd(p);
        let invv = _mm256_set1_pd(1.0 / p);
        transform(a, tw, p);
        let n_inv = super::pow_mod_u64(n as u64 % p as u64, p as u64 - 2, p as u64) as f64;
        let nv = _mm256_set1_pd(n_inv);
        let mut i = 0usize;
        while i + 4 <= n {
            let x = _mm256_loadu_pd(a.as_ptr().add(i));
            let y = mulmod4(x, nv, pv, invv);
            _mm256_storeu_pd(a.as_mut_ptr().add(i), y);
            i += 4;
        }
        while i < n {
            a[i] = super::mulmod_f64(a[i], n_inv, p, 1.0 / p);
            i += 1;
        }
    }

    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn pointwise(a: &mut [f64], b: &[f64], p: f64) {
        let n = a.len();
        let pv = _mm256_set1_pd(p);
        let invv = _mm256_set1_pd(1.0 / p);
        let mut i = 0usize;
        while i + 4 <= n {
            let x = _mm256_loadu_pd(a.as_ptr().add(i));
            let y = _mm256_loadu_pd(b.as_ptr().add(i));
            _mm256_storeu_pd(a.as_mut_ptr().add(i), mulmod4(x, y, pv, invv));
            i += 4;
        }
        while i < n {
            a[i] = super::mulmod_f64(a[i], b[i], p, 1.0 / p);
            i += 1;
        }
    }
}

fn forward_scalar(a: &mut [f64], tw: &[Vec<f64>], p: f64) {
    let n = a.len();
    let inv_p = 1.0 / p;
    bit_reverse(a, n.trailing_zeros());
    let mut len = 2usize;
    for table in tw.iter() {
        let half = len / 2;
        let mut start = 0usize;
        while start < n {
            for j in 0..half {
                let t = mulmod_f64(table[j], a[start + j + half], p, inv_p);
                let u = a[start + j];
                a[start + j] = if u + t >= p { u + t - p } else { u + t };
                a[start + j + half] = if u >= t { u - t } else { u + p - t };
            }
            start += len;
        }
        len <<= 1;
    }
}

fn inverse_scalar(a: &mut [f64], tw: &[Vec<f64>], p: f64) {
    let n = a.len();
    let inv_p = 1.0 / p;
    forward_scalar(a, tw, p);
    let n_inv = pow_mod_u64(n as u64 % p as u64, p as u64 - 2, p as u64) as f64;
    for x in a.iter_mut() {
        *x = mulmod_f64(*x, n_inv, p, inv_p);
    }
}

/// Enforces the public transform contract in release builds too: the AVX2
/// kernels address blocks by power-of-two strides and write raw pointers, so
/// a non-power-of-two length is out-of-bounds UB rather than a wrong result.
#[inline]
fn assert_transform_len(n: usize, prime: &SdPrime) {
    assert!(
        n > 0 && n.is_power_of_two() && (n as u64) <= (1u64 << prime.v2),
        "NTT length {n} must be a non-zero power of two dividing {}.p - 1 \
         (at most 2^{})",
        prime.p,
        prime.v2
    );
}

/// In-place forward NTT over `[0, p)` values (length must be a power of two
/// and divide `p - 1`).
pub fn ntt_forward(a: &mut [f64], prime: &SdPrime) {
    let n = a.len();
    assert_transform_len(n, prime);
    let tw = cached_twiddles(prime, n);
    let p = prime.p as f64;
    #[cfg(target_arch = "x86_64")]
    if fma_enabled() {
        unsafe {
            avx2::forward(a, &tw.fwd, p);
        }
        return;
    }
    forward_scalar(a, &tw.fwd, p);
}

/// In-place inverse NTT (includes the `n^-1` scaling).
pub fn ntt_inverse(a: &mut [f64], prime: &SdPrime) {
    let n = a.len();
    assert_transform_len(n, prime);
    let tw = cached_twiddles(prime, n);
    let p = prime.p as f64;
    #[cfg(target_arch = "x86_64")]
    if fma_enabled() {
        unsafe {
            avx2::inverse(a, &tw.inv, p);
        }
        return;
    }
    inverse_scalar(a, &tw.inv, p);
}

/// Cyclic convolution of two residue vectors modulo `prime`, length
/// `next_pow2(a.len() + b.len() - 1)`; the caller must ensure that length is
/// at least `a.len() + b.len() - 1` so the convolution is linear.
pub fn convolve_residues(a: &[u64], b: &[u64], prime: &SdPrime) -> Vec<u64> {
    let need = a.len() + b.len() - 1;
    let n = need.next_power_of_two();
    let p = prime.p as f64;
    let mut fa: Vec<f64> = vec![0.0; n];
    let mut fb: Vec<f64> = vec![0.0; n];
    for (dst, &v) in fa.iter_mut().zip(a) {
        *dst = v as f64;
    }
    for (dst, &v) in fb.iter_mut().zip(b) {
        *dst = v as f64;
    }
    ntt_forward(&mut fa, prime);
    ntt_forward(&mut fb, prime);
    #[cfg(target_arch = "x86_64")]
    if fma_enabled() {
        unsafe {
            avx2::pointwise(&mut fa, &fb, p);
        }
    } else {
        let inv_p = 1.0 / p;
        for (x, &y) in fa.iter_mut().zip(fb.iter()) {
            *x = mulmod_f64(*x, y, p, inv_p);
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let inv_p = 1.0 / p;
        for (x, &y) in fa.iter_mut().zip(fb.iter()) {
            *x = mulmod_f64(*x, y, p, inv_p);
        }
    }
    ntt_inverse(&mut fa, prime);
    fa.iter().map(|&v| v as u64).collect()
}

fn bits_per_limb() -> u32 {
    (core::mem::size_of::<Limb>() * 8) as u32
}

/// Splits a natural number into little-endian `chunk_bits`-wide chunks.
fn chunks_from_natural(n: &Natural, chunk_bits: u32) -> Vec<u64> {
    let chunk_mask = (1u64 << chunk_bits) - 1;
    let limbs = n.to_limbs_asc();
    let mut out =
        Vec::with_capacity((limbs.len() * bits_per_limb() as usize / chunk_bits as usize) + 1);
    let mut acc: u128 = 0;
    let mut acc_bits = 0u32;
    for limb in limbs {
        acc |= (limb as u128) << acc_bits;
        acc_bits += bits_per_limb();
        while acc_bits >= chunk_bits {
            out.push((acc as u64) & chunk_mask);
            acc >>= chunk_bits;
            acc_bits -= chunk_bits;
        }
    }
    while acc_bits > 0 {
        out.push((acc as u64) & chunk_mask);
        acc >>= chunk_bits;
        acc_bits = acc_bits.saturating_sub(chunk_bits);
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

/// Rebuilds a natural number from little-endian `chunk_bits`-wide chunks
/// (already carry propagated).
fn natural_from_chunks(chunks: &[u64], chunk_bits: u32) -> Natural {
    let mut limbs: Vec<Limb> =
        Vec::with_capacity((chunks.len() * chunk_bits as usize / bits_per_limb() as usize) + 1);
    let mut acc: u128 = 0;
    let mut acc_bits = 0u32;
    let lpl = bits_per_limb();
    for &c in chunks {
        acc |= (c as u128) << acc_bits;
        acc_bits += chunk_bits;
        while acc_bits >= lpl {
            limbs.push(acc as Limb);
            acc >>= lpl;
            acc_bits -= lpl;
        }
    }
    if acc_bits > 0 {
        limbs.push(acc as Limb);
    }
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
    if limbs.is_empty() {
        Natural::from(0u32)
    } else {
        Natural::from_owned_limbs_asc(limbs)
    }
}

/// Limb-count threshold (64-bit limbs) above which the NTT replaces
/// malachite's multiplication; mirrors FLINT Zen 4's
/// `FLINT_FFT_SMALL_MUL_THRESHOLD = 240` (measured again in r6).
pub const BIGINT_NTT_MIN_BITS: u64 = 240 * 64;

/// Exact product through two 50-bit NTT primes, or `None` when either operand
/// is below the threshold / outside the supported size.
pub fn natural_mul_ntt(a: &Natural, b: &Natural) -> Option<Natural> {
    let a_bits = a.significant_bits();
    let b_bits = b.significant_bits();
    if a_bits.min(b_bits) < BIGINT_NTT_MIN_BITS {
        return None;
    }
    let primes = sd_primes();
    let p0 = &primes[0];
    // 16-bit chunks with one 50-bit prime: the raw convolution coefficient is
    // at most `min_chunks * (2^16 - 1)^2 < 2^50`, so a single transform set
    // suffices (three transforms total instead of six).
    const FAST_BITS: u32 = 16;
    let fast_mask = (1u128 << (2 * FAST_BITS)) - 1;
    let chunks_a = chunks_from_natural(a, FAST_BITS);
    let chunks_b = chunks_from_natural(b, FAST_BITS);
    if chunks_a.is_empty() || chunks_b.is_empty() {
        return Some(Natural::from(0u32));
    }
    let min_chunks = chunks_a.len().min(chunks_b.len()) as u128;
    if min_chunks.saturating_mul(fast_mask) < p0.p as u128 {
        let need = chunks_a.len() + chunks_b.len() - 1;
        let n = need.next_power_of_two();
        if (n as u64) > (1u64 << p0.v2) {
            return None;
        }
        let c0 = convolve_residues(&chunks_a, &chunks_b, p0);
        let mut out_chunks: Vec<u64> = Vec::with_capacity(need + 2);
        let mut carry: u128 = 0;
        let mask = (1u128 << FAST_BITS) - 1;
        for &r in c0.iter().take(need) {
            let v = r as u128 + carry;
            out_chunks.push((v & mask) as u64);
            carry = v >> FAST_BITS;
        }
        while carry > 0 {
            out_chunks.push((carry & mask) as u64);
            carry >>= FAST_BITS;
        }
        return Some(natural_from_chunks(&out_chunks, FAST_BITS));
    }

    // Fallback: 24-bit chunks + two primes (coefficients up to `p0 * p1`).
    const WIDE_BITS: u32 = 24;
    let wide_mask = (1u128 << (2 * WIDE_BITS)) - 1;
    let chunks_a = chunks_from_natural(a, WIDE_BITS);
    let chunks_b = chunks_from_natural(b, WIDE_BITS);
    let min_chunks = chunks_a.len().min(chunks_b.len()) as u128;
    if min_chunks.saturating_mul(wide_mask) >= (1u128 << 99) {
        return None;
    }
    let need = chunks_a.len() + chunks_b.len() - 1;
    let n = need.next_power_of_two();
    let p1 = &primes[1];
    if (n as u64) > (1u64 << p0.v2) {
        return None;
    }
    let c0 = convolve_residues(&chunks_a, &chunks_b, p0);
    let c1 = convolve_residues(&chunks_a, &chunks_b, p1);
    let inv = pow_mod_u64(p0.p % p1.p, p1.p - 2, p1.p);
    let p0_128 = p0.p as u128;
    let p1_128 = p1.p as u128;
    let mut out_chunks: Vec<u64> = Vec::with_capacity(need + 2);
    let mut carry: u128 = 0;
    let mask = (1u128 << WIDE_BITS) - 1;
    for i in 0..need {
        let r0 = c0[i] as u128;
        let r1 = c1[i] as u128;
        let diff = (r1 + p1_128 - (r0 % p1_128)) % p1_128;
        let t = (diff * inv as u128) % p1_128;
        let v = r0 + p0_128 * t + carry;
        out_chunks.push((v & mask) as u64);
        carry = v >> WIDE_BITS;
    }
    while carry > 0 {
        out_chunks.push((carry & mask) as u64);
        carry >>= WIDE_BITS;
    }
    Some(natural_from_chunks(&out_chunks, WIDE_BITS))
}

/// Signed big-integer product through the NTT path, or `None` when ineligible.
pub fn integer_mul_ntt(a: &Integer, b: &Integer) -> Option<Integer> {
    let neg = (*a < Integer::from(0u32)) != (*b < Integer::from(0u32));
    let na = a.clone().unsigned_abs();
    let nb = b.clone().unsigned_abs();
    let p = natural_mul_ntt(&na, &nb)?;
    let out = Integer::from(p);
    Some(if neg { -out } else { out })
}

#[cfg(test)]
mod tests {
    use super::*;
    use malachite_base::num::arithmetic::traits::Pow;

    #[test]
    fn primes_have_full_order_roots() {
        for spec in sd_primes().iter() {
            assert_eq!(pow_mod_u64(spec.root, spec.p - 1, spec.p), 1);
            for &q in &odd_factors(spec.odd) {
                assert_ne!(pow_mod_u64(spec.root, (spec.p - 1) / q, spec.p), 1);
            }
            assert_ne!(pow_mod_u64(spec.root, (spec.p - 1) / 2, spec.p), 1);
        }
    }

    #[test]
    fn scalar_mulmod_matches_integer_arithmetic() {
        let primes = sd_primes();
        let mut state = 0x1234_5678u64;
        for prime in primes.iter() {
            let p = prime.p as f64;
            let inv_p = 1.0 / p;
            for _ in 0..10_000 {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let a = state % prime.p;
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let b = state % prime.p;
                let got = mulmod_f64(a as f64, b as f64, p, inv_p) as u64;
                assert_eq!(got, ((a as u128 * b as u128) % prime.p as u128) as u64);
            }
        }
    }

    #[test]
    fn ntt_roundtrip_and_convolution() {
        let primes = sd_primes();
        let prime = &primes[0];
        let n = 1024usize;
        let mut state = 0xdead_beefu64;
        let orig: Vec<f64> = (0..n)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                (state % prime.p) as f64
            })
            .collect();
        let mut buf = orig.clone();
        ntt_forward(&mut buf, prime);
        ntt_inverse(&mut buf, prime);
        assert_eq!(buf, orig, "forward/inverse roundtrip");

        let a: Vec<u64> = (0..37)
            .map(|i| (i as u64 * 1_000_003 + 7) % prime.p)
            .collect();
        let b: Vec<u64> = (0..45)
            .map(|i| (i as u64 * 999_983 + 11) % prime.p)
            .collect();
        let got = convolve_residues(&a, &b, prime);
        for k in 0..a.len() + b.len() - 1 {
            let mut want = 0u128;
            for i in 0..a.len() {
                if k >= i && k - i < b.len() {
                    want += a[i] as u128 * b[k - i] as u128;
                }
            }
            assert_eq!(got[k] as u128, want % prime.p as u128, "coefficient {k}");
        }
    }

    #[test]
    fn natural_mul_matches_malachite() {
        let mut state = 0x5eed_1234u64;
        for bits in [BIGINT_NTT_MIN_BITS as usize + 128, 65_536, 131_072] {
            let mk = |seed: u64| {
                let mut s = seed;
                let mut bytes = vec![0u8; bits / 8];
                for byte in bytes.iter_mut() {
                    s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
                    *byte = (s >> 33) as u8;
                }
                Natural::from_owned_limbs_asc(
                    bytes
                        .chunks(core::mem::size_of::<Limb>())
                        .map(|c| {
                            let mut v = 0u128;
                            for (i, &b) in c.iter().enumerate() {
                                v |= (b as u128) << (8 * i);
                            }
                            v as Limb
                        })
                        .collect(),
                )
            };
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let a = mk(state);
            let b = mk(state.wrapping_mul(17));
            let want = &a * &b;
            let got = natural_mul_ntt(&a, &b).expect("above threshold");
            assert_eq!(got, want, "bits={bits}");
        }
    }

    #[test]
    fn integer_sign_handling() {
        let big = Natural::from(3u32).pow(40_000);
        let neg = -Integer::from(big.clone());
        let pos = Integer::from(big.clone());
        let want = &neg * &pos;
        let got = integer_mul_ntt(&neg, &pos).expect("eligible");
        assert_eq!(got, want);
    }
}

#[cfg(test)]
mod fused_radix4_tests {
    use super::*;

    /// The fused radix-4 core (which pairs two radix-2 stages and unrolls the
    /// twiddle loads) must match the plain radix-2 scalar reference for even
    /// and odd stage counts.
    #[test]
    fn fused_matches_radix2() {
        let prime = &sd_primes()[0];
        let p = prime.p as f64;
        for &n in &[2usize, 4, 8, 16, 32, 2048] {
            let mut state = 0x1234u64;
            let orig: Vec<f64> = (0..n)
                .map(|_| {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    (state % prime.p) as f64
                })
                .collect();
            let tw = cached_twiddles(prime, n);
            let mut a = orig.clone();
            forward_scalar(&mut a, &tw.fwd, p);
            let mut b = orig.clone();
            ntt_forward(&mut b, prime);
            let diff = a.iter().zip(b.iter()).filter(|(x, y)| x != y).count();
            eprintln!("n={n} diff={diff}");
            if diff > 0 {
                for i in 0..n.min(16) {
                    eprintln!("  [{i}] ref={} got={}", a[i], b[i]);
                }
                panic!("mismatch n={n}");
            }
        }
    }
}

#[cfg(test)]
mod perf_ab {
    use super::*;

    fn big(seed: u64, bits: usize) -> Natural {
        let mut state = seed;
        let mut bytes = vec![0u8; bits / 8];
        for b in bytes.iter_mut() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            *b = (state >> 33) as u8;
        }
        let limbs: Vec<u64> = bytes
            .chunks(8)
            .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
            .collect();
        Natural::from_owned_limbs_asc(limbs)
    }

    /// Transform microbenchmark (n = 16384, the 131072-bit chunking length).
    #[test]
    #[ignore]
    fn transform_timing() {
        let prime = &sd_primes()[0];
        let n = 16_384usize;
        let mut a: Vec<f64> = (0..n)
            .map(|i| ((i * 977 + 13) as u64 % prime.p) as f64)
            .collect();
        ntt_forward(&mut a, prime);
        let t = std::time::Instant::now();
        for _ in 0..20 {
            ntt_forward(&mut a, prime);
        }
        let dt = t.elapsed() / 20;
        eprintln!(
            "ntt_forward n={n}: {dt:?} ({:.3} ns/butterfly)",
            dt.as_secs_f64() * 1e9 / ((n as f64 / 2.0) * (n.trailing_zeros() as f64))
        );
    }

    /// Big-integer multiplier A/B: NTT vs malachite-nz.
    #[test]
    #[ignore]
    fn bigint_ntt_vs_malachite() {
        for bits in [16_384usize, 65_536, 131_072, 262_144] {
            let a = big(0x1234_5678, bits);
            let b = big(0x9abc_def0, bits);
            let want = &a * &b;
            let got = natural_mul_ntt(&a, &b).expect("eligible");
            assert_eq!(got, want, "bits={bits}");
            let reps = if bits >= 65_536 { 15 } else { 10 };
            let time = |f: &dyn Fn() -> Natural| {
                let mut best = f64::INFINITY;
                for _ in 0..reps {
                    let t = std::time::Instant::now();
                    let v = f();
                    let dt = t.elapsed().as_secs_f64() * 1e3;
                    std::hint::black_box(v);
                    if dt < best {
                        best = dt;
                    }
                }
                best
            };
            let t_ntt = time(&|| natural_mul_ntt(&a, &b).unwrap());
            let t_mal = time(&|| &a * &b);
            eprintln!("bits={bits} sd_ntt={t_ntt:.4} ms malachite={t_mal:.4} ms");
        }
    }
}
