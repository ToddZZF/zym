//! CPU NTT over 30-bit primes: radix-2/radix-4 Stockham, in-place
//! Cooley–Tukey, batched transforms, and univariate / Kronecker convolutions.
//!
//! This module is the bit-exact CPU reference for the Phase 2 WGSL kernels.

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use zym_core::coeff::fp30::fourier_reduction;
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;
use zym_core::Nmod;

use crate::ctx::MPolyCtx;
use crate::fft::primes::NttPrime30;
use crate::mpoly::NmodMPoly;

#[inline(always)]
pub fn add_mod(a: u32, b: u32, p: u32) -> u32 {
    let r = a.wrapping_add(b).wrapping_sub(p);
    let mask = 0u32.wrapping_sub(r >> 31);
    r.wrapping_add(mask & p)
}

#[inline(always)]
pub fn sub_mod(a: u32, b: u32, p: u32) -> u32 {
    let r = a.wrapping_sub(b);
    let mask = 0u32.wrapping_sub(r >> 31);
    r.wrapping_add(mask & p)
}

/// Lazy butterfly addition: inputs/output stay below `2p`.
#[inline(always)]
#[allow(dead_code)]
fn add_lazy(a: u32, b: u32, p: u32) -> u32 {
    let s = a.wrapping_add(b);
    if s >= 2 * p {
        s - 2 * p
    } else {
        s
    }
}

/// Lazy butterfly subtraction: inputs/output stay below `2p`.
#[inline(always)]
#[allow(dead_code)]
fn sub_lazy(a: u32, b: u32, p: u32) -> u32 {
    if a >= b {
        a - b
    } else {
        a + 2 * p - b
    }
}

#[inline(always)]
pub fn mul_mod(a: u32, b: u32, p: u32) -> u32 {
    (((a as u64) * (b as u64)) % (p as u64)) as u32
}

pub fn pow_mod(mut base: u32, mut exp: u64, p: u32) -> u32 {
    let mut acc = 1u32;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mul_mod(acc, base, p);
        }
        base = mul_mod(base, base, p);
        exp >>= 1;
    }
    acc
}

pub fn inv_mod(a: u32, p: u32) -> u32 {
    pow_mod(a, (p - 2) as u64, p)
}

#[inline]
fn check_len(n: usize, prime: &NttPrime30) {
    assert!(n.is_power_of_two(), "NTT length must be a power of two");
    assert!(
        n <= prime.max_len(),
        "NTT length {n} exceeds 2^{} for p={}",
        prime.max_log,
        prime.p
    );
}

fn bit_reverse(a: &mut [u32]) {
    let n = a.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            a.swap(i, j);
        }
    }
}

/// In-place Cooley–Tukey decimation-in-time forward NTT.
pub fn ntt_forward(a: &mut [u32], prime: &NttPrime30) {
    let n = a.len();
    check_len(n, prime);
    if n <= 1 {
        return;
    }
    let p = prime.p;
    let m = Nmod::new(p as u64);
    bit_reverse(a);
    let mut len = 2usize;
    while len <= n {
        let half = len / 2;
        let wlen = pow_mod(prime.root, (p as u64 - 1) / len as u64, p);
        let wlen_shoup = m.precompute_shoup(wlen as u64);
        for start in (0..n).step_by(len) {
            let mut w = 1u32;
            for j in 0..half {
                let u = a[start + j];
                let v = mul_mod(a[start + j + half], w, p);
                a[start + j] = add_mod(u, v, p);
                a[start + j + half] = sub_mod(u, v, p);
                w = m.mul_shoup(w as u64, wlen as u64, wlen_shoup) as u32;
            }
        }
        len <<= 1;
    }
}

/// In-place Cooley–Tukey inverse NTT (including the `n^-1` scaling).
pub fn ntt_inverse(a: &mut [u32], prime: &NttPrime30) {
    let n = a.len();
    check_len(n, prime);
    if n <= 1 {
        return;
    }
    let p = prime.p;
    let m = Nmod::new(p as u64);
    bit_reverse(a);
    let root_inv = inv_mod(prime.root, p);
    let mut len = 2usize;
    while len <= n {
        let half = len / 2;
        let wlen = pow_mod(root_inv, (p as u64 - 1) / len as u64, p);
        let wlen_shoup = m.precompute_shoup(wlen as u64);
        for start in (0..n).step_by(len) {
            let mut w = 1u32;
            for j in 0..half {
                let u = a[start + j];
                let v = mul_mod(a[start + j + half], w, p);
                a[start + j] = add_mod(u, v, p);
                a[start + j + half] = sub_mod(u, v, p);
                w = m.mul_shoup(w as u64, wlen as u64, wlen_shoup) as u32;
            }
        }
        len <<= 1;
    }
    let n_inv = inv_mod((n % p as usize) as u32, p);
    for x in a.iter_mut() {
        *x = mul_mod(*x, n_inv, p);
    }
}

// ----------------------------------------------------------------------
// AVX2 Montgomery DIT (x86_64 only, runtime detected)
// ----------------------------------------------------------------------

/// Whether the AVX2 NTT path is available on this CPU.
#[cfg(target_arch = "x86_64")]
pub fn ntt_avx2_available() -> bool {
    std::is_x86_feature_detected!("avx2")
}

#[cfg(target_arch = "x86_64")]
mod avx2_ntt {
    use super::*;
    use std::arch::x86_64::*;

    /// 32-bit Montgomery constants for the 30-bit prime.
    struct Mont {
        p: u32,
        np: u32,
        r2: u32,
        r: u32,
    }

    impl Mont {
        fn new(p: u32) -> Self {
            // R = 2^32 mod p, R2 = 2^64 mod p.
            let r = ((1u128 << 32) % p as u128) as u64;
            let r2 = ((r as u128 * r as u128) % p as u128) as u64;
            // -p^{-1} mod 2^32 by Newton lifting (p is odd).
            let mut inv = 1u32;
            for _ in 0..5 {
                inv = inv.wrapping_mul(2u32.wrapping_sub(p.wrapping_mul(inv)));
            }
            Self {
                p,
                np: inv.wrapping_neg(),
                r2: r2 as u32,
                r: r as u32,
            }
        }

        /// Montgomery multiply without the final correction (`< 2p`).
        #[inline(always)]
        fn mul_lazy(&self, a: u32, b: u32) -> u32 {
            let t = (a as u64) * (b as u64);
            let m = (t as u32).wrapping_mul(self.np) as u64;
            ((t + m * self.p as u64) >> 32) as u32
        }

        #[inline(always)]
        fn mul(&self, a: u32, b: u32) -> u32 {
            let t = (a as u64) * (b as u64);
            let m = (t as u32).wrapping_mul(self.np) as u64;
            let r = ((t + m * self.p as u64) >> 32) as u32;
            if r >= self.p {
                r - self.p
            } else {
                r
            }
        }
    }

    #[inline(always)]
    unsafe fn mont_mul4(t: __m256i, pv: __m256i, npv: __m256i, mask: __m256i) -> __m256i {
        let m = _mm256_and_si256(_mm256_mul_epu32(t, npv), mask);
        let mp = _mm256_mul_epu32(m, pv);
        let r = _mm256_srli_epi64(_mm256_add_epi64(t, mp), 32);
        let pm1 = _mm256_sub_epi64(pv, _mm256_set1_epi64x(1));
        let ge = _mm256_cmpgt_epi64(r, pm1);
        _mm256_sub_epi64(r, _mm256_and_si256(ge, pv))
    }

    #[inline(always)]
    unsafe fn mont_mul8(
        a: __m256i,
        b: __m256i,
        pv: __m256i,
        npv: __m256i,
        mask: __m256i,
    ) -> __m256i {
        let even = _mm256_mul_epu32(a, b);
        let odd = _mm256_mul_epu32(_mm256_srli_epi64(a, 32), _mm256_srli_epi64(b, 32));
        let r_even = mont_mul4(even, pv, npv, mask);
        let r_odd = mont_mul4(odd, pv, npv, mask);
        _mm256_or_si256(r_even, _mm256_slli_epi64(r_odd, 32))
    }

    /// Generates the stage's `half` twiddles in Montgomery form, eight at a
    /// time. `tw[j] = wstep^j`; a group starting at `j0` is
    /// `w_j0 * [1, wstep, ..., wstep^7]`, so one vector Montgomery multiply
    /// produces eight entries and one scalar multiply advances the group.
    #[target_feature(enable = "avx2")]
    unsafe fn gen_twiddles(tw: &mut [u32], wstep: u32, m: &Mont) {
        let p64 = _mm256_set1_epi64x(m.p as i64);
        let npv = _mm256_set1_epi32(m.np as i32);
        let mask = _mm256_set1_epi64x(0xFFFF_FFFFu64 as i64);
        let mut lane = [0u32; 8];
        lane[0] = m.r;
        for t in 1..8 {
            lane[t] = m.mul(lane[t - 1], wstep);
        }
        let lanev = _mm256_loadu_si256(lane.as_ptr() as *const __m256i);
        let w8 = m.mul(lane[7], wstep);
        let mut w = m.r;
        let mut i = 0usize;
        while i + 8 <= tw.len() {
            let vw = _mm256_set1_epi32(w as i32);
            let y = mont_mul8(vw, lanev, p64, npv, mask);
            _mm256_storeu_si256(tw.as_mut_ptr().add(i) as *mut __m256i, y);
            w = m.mul(w, w8);
            i += 8;
        }
        while i < tw.len() {
            tw[i] = w;
            w = m.mul(w, wstep);
            i += 1;
        }
    }

    /// Multiplies every element by `factor` through the vector Montgomery
    /// kernel (used for the normal <-> Montgomery conversions).
    #[target_feature(enable = "avx2")]
    unsafe fn scale_slice(a: &mut [u32], factor: u32, m: &Mont) {
        let p64 = _mm256_set1_epi64x(m.p as i64);
        let npv = _mm256_set1_epi32(m.np as i32);
        let mask = _mm256_set1_epi64x(0xFFFF_FFFFu64 as i64);
        let fv = _mm256_set1_epi32(factor as i32);
        let mut i = 0usize;
        while i + 8 <= a.len() {
            let x = _mm256_loadu_si256(a.as_ptr().add(i) as *const __m256i);
            let y = mont_mul8(x, fv, p64, npv, mask);
            _mm256_storeu_si256(a.as_mut_ptr().add(i) as *mut __m256i, y);
            i += 8;
        }
        while i < a.len() {
            a[i] = m.mul(a[i], factor);
            i += 1;
        }
    }

    /// Montgomery multiply without the final correction: the result lies in
    /// `[0, 2p)` (Harvey lazy butterfly representation).
    #[inline(always)]
    unsafe fn frep_lazy_4(t: __m256i, p64v: __m256i, npv: __m256i, mask: __m256i) -> __m256i {
        let m = _mm256_and_si256(_mm256_mul_epu32(t, npv), mask);
        let mp = _mm256_mul_epu32(m, p64v);
        _mm256_srli_epi64::<32>(_mm256_add_epi64(t, mp))
    }

    #[inline(always)]
    unsafe fn mont_mul8_lazy(
        a: __m256i,
        b: __m256i,
        p64v: __m256i,
        npv: __m256i,
        mask: __m256i,
    ) -> __m256i {
        let even = _mm256_mul_epu32(a, b);
        let odd = _mm256_mul_epu32(_mm256_srli_epi64(a, 32), _mm256_srli_epi64(b, 32));
        let r_even = frep_lazy_4(even, p64v, npv, mask);
        let r_odd = frep_lazy_4(odd, p64v, npv, mask);
        _mm256_or_si256(r_even, _mm256_slli_epi64(r_odd, 32))
    }

    #[inline(always)]
    unsafe fn add_lazy8(a: __m256i, b: __m256i, two_p: __m256i, sign: __m256i) -> __m256i {
        let s = _mm256_add_epi32(a, b);
        // Values are below `4p < 2^32`, so the comparison is unsigned.
        let ge = _mm256_cmpgt_epi32(
            _mm256_xor_si256(s, sign),
            _mm256_xor_si256(_mm256_sub_epi32(two_p, _mm256_set1_epi32(1)), sign),
        );
        _mm256_sub_epi32(s, _mm256_and_si256(ge, two_p))
    }

    #[inline(always)]
    unsafe fn sub_lazy8(a: __m256i, b: __m256i, two_p: __m256i) -> __m256i {
        let d = _mm256_sub_epi32(a, b);
        let neg = _mm256_cmpgt_epi32(_mm256_setzero_si256(), d);
        _mm256_add_epi32(d, _mm256_and_si256(neg, two_p))
    }

    /// Lazy variant of [`fused_stage`]: data stays in `[0, 2p)` and the
    /// Montgomery multiply's final conditional subtraction is deferred.
    #[target_feature(enable = "avx2")]
    unsafe fn fused_stage_lazy(
        a: &mut [u32],
        tw1: &[u32],
        tw2: &[u32],
        l: usize,
        h: usize,
        m: &Mont,
    ) {
        let p = m.p;
        let two_p = 2 * p;
        let two_pv = _mm256_set1_epi32(two_p as i32);
        let sign = _mm256_set1_epi32(i32::MIN);
        let p64 = _mm256_set1_epi64x(p as i64);
        let npv = _mm256_set1_epi32(m.np as i32);
        let mask = _mm256_set1_epi64x(0xFFFF_FFFFu64 as i64);
        for start in (0..a.len()).step_by(2 * l) {
            let (lo, hi) = a[start..start + 2 * l].split_at_mut(l);
            let mut j = 0usize;
            while j + 8 <= h {
                let x0 = _mm256_loadu_si256(lo.as_ptr().add(j) as *const __m256i);
                let x1 = _mm256_loadu_si256(lo.as_ptr().add(j + h) as *const __m256i);
                let y0 = _mm256_loadu_si256(hi.as_ptr().add(j) as *const __m256i);
                let y1 = _mm256_loadu_si256(hi.as_ptr().add(j + h) as *const __m256i);
                let t1 = _mm256_loadu_si256(tw1.as_ptr().add(j) as *const __m256i);
                let t = mont_mul8_lazy(x1, t1, p64, npv, mask);
                let b0 = add_lazy8(x0, t, two_pv, sign);
                let b1 = sub_lazy8(x0, t, two_pv);
                let u = mont_mul8_lazy(y1, t1, p64, npv, mask);
                let b2 = add_lazy8(y0, u, two_pv, sign);
                let b3 = sub_lazy8(y0, u, two_pv);
                let w2 = _mm256_loadu_si256(tw2.as_ptr().add(j) as *const __m256i);
                let v = mont_mul8_lazy(b2, w2, p64, npv, mask);
                let w3 = _mm256_loadu_si256(tw2.as_ptr().add(j + h) as *const __m256i);
                let w = mont_mul8_lazy(b3, w3, p64, npv, mask);
                _mm256_storeu_si256(
                    lo.as_mut_ptr().add(j) as *mut __m256i,
                    add_lazy8(b0, v, two_pv, sign),
                );
                _mm256_storeu_si256(
                    hi.as_mut_ptr().add(j) as *mut __m256i,
                    sub_lazy8(b0, v, two_pv),
                );
                _mm256_storeu_si256(
                    lo.as_mut_ptr().add(j + h) as *mut __m256i,
                    add_lazy8(b1, w, two_pv, sign),
                );
                _mm256_storeu_si256(
                    hi.as_mut_ptr().add(j + h) as *mut __m256i,
                    sub_lazy8(b1, w, two_pv),
                );
                j += 8;
            }
            while j < h {
                let t = m.mul_lazy(lo[j + h], tw1[j]);
                let b0 = add_lazy(lo[j], t, p);
                let b1 = sub_lazy(lo[j], t, p);
                let u = m.mul_lazy(hi[j + h], tw1[j]);
                let b2 = add_lazy(hi[j], u, p);
                let b3 = sub_lazy(hi[j], u, p);
                let v = m.mul_lazy(b2, tw2[j]);
                let w = m.mul_lazy(b3, tw2[j + h]);
                lo[j] = add_lazy(b0, v, p);
                hi[j] = sub_lazy(b0, v, p);
                lo[j + h] = add_lazy(b1, w, p);
                hi[j + h] = sub_lazy(b1, w, p);
                j += 1;
            }
        }
    }

    /// Lazy radix-2 stage: data stays in `[0, 2p)` and the multiply's final
    /// conditional subtraction is deferred.
    #[target_feature(enable = "avx2")]
    unsafe fn butterfly_stage_lazy(a: &mut [u32], tw: &[u32], len: usize, half: usize, m: &Mont) {
        let p = m.p;
        let two_p = 2 * p;
        let two_pv = _mm256_set1_epi32(two_p as i32);
        let sign = _mm256_set1_epi32(i32::MIN);
        let p64 = _mm256_set1_epi64x(p as i64);
        let npv = _mm256_set1_epi32(m.np as i32);
        let mask = _mm256_set1_epi64x(0xFFFF_FFFFu64 as i64);
        for start in (0..a.len()).step_by(len) {
            let (lo, hi) = a[start..start + len].split_at_mut(half);
            let mut j = 0usize;
            while j + 8 <= half {
                let u = _mm256_loadu_si256(lo.as_ptr().add(j) as *const __m256i);
                let v = mont_mul8_lazy(
                    _mm256_loadu_si256(hi.as_ptr().add(j) as *const __m256i),
                    _mm256_loadu_si256(tw.as_ptr().add(j) as *const __m256i),
                    p64,
                    npv,
                    mask,
                );
                _mm256_storeu_si256(
                    lo.as_mut_ptr().add(j) as *mut __m256i,
                    add_lazy8(u, v, two_pv, sign),
                );
                _mm256_storeu_si256(
                    hi.as_mut_ptr().add(j) as *mut __m256i,
                    sub_lazy8(u, v, two_pv),
                );
                j += 8;
            }
            while j < half {
                let v = m.mul_lazy(hi[j], tw[j]);
                let u = lo[j];
                lo[j] = add_lazy(u, v, p);
                hi[j] = sub_lazy(u, v, p);
                j += 1;
            }
        }
    }

    /// Forward/inverse DFT through fused radix-4 DIT stages (same result as

    /// [`transform`], fewer multiplies and memory passes).
    /// One fused radix-4 pair (`len`, `2*len`) or a single radix-2 stage.
    struct StageTw {
        len: usize,
        half: usize,
        fused: bool,
        tw1: Vec<u32>,
        tw2: Vec<u32>,
    }

    thread_local! {
        static TW_CACHE: std::cell::RefCell<
            std::collections::HashMap<(u32, usize, bool), std::sync::Arc<Vec<StageTw>>>,
        > = std::cell::RefCell::new(std::collections::HashMap::new());
    }

    /// Per-stage twiddles, cached by `(prime, n, inverse)`. A convolve runs
    /// three transforms of the same size, and benchmark reps repeat it, so
    /// regenerating `pow_mod`/`gen_twiddles` and the stage buffers every time
    /// was a measurable share of a 512/1024-point transform.
    fn stage_twiddles(prime: &NttPrime30, n: usize, inverse: bool) -> std::sync::Arc<Vec<StageTw>> {
        let key = (prime.p, n, inverse);
        if let Some(v) = TW_CACHE.with(|c| c.borrow().get(&key).cloned()) {
            return v;
        }
        let p = prime.p;
        let m = Mont::new(p);
        let root = if inverse {
            inv_mod(prime.root, p)
        } else {
            prime.root
        };
        let mut stages = Vec::new();
        let mut len = 4usize;
        while len <= n {
            if 2 * len <= n {
                let l = len;
                let h = l / 2;
                let wl = pow_mod(root, (p as u64 - 1) / l as u64, p);
                let w2 = pow_mod(root, (p as u64 - 1) / (2 * l) as u64, p);
                let wl_m = m.mul(wl, m.r2);
                let w2_m = m.mul(w2, m.r2);
                let mut tw1 = vec![0u32; h];
                let mut tw2 = vec![0u32; l];
                unsafe { gen_twiddles(&mut tw1, wl_m, &m) };
                unsafe { gen_twiddles(&mut tw2, w2_m, &m) };
                stages.push(StageTw {
                    len: l,
                    half: h,
                    fused: true,
                    tw1,
                    tw2,
                });
                len = 4 * l;
            } else {
                let half = len / 2;
                let wlen = pow_mod(root, (p as u64 - 1) / len as u64, p);
                let wlen_m = m.mul(wlen, m.r2);
                let mut tw1 = vec![0u32; half];
                unsafe { gen_twiddles(&mut tw1, wlen_m, &m) };
                stages.push(StageTw {
                    len,
                    half,
                    fused: false,
                    tw1,
                    tw2: Vec::new(),
                });
                len *= 2;
            }
        }
        let v = std::sync::Arc::new(stages);
        // Bound the per-thread cache; large transforms are rebuilt locally.
        if n <= (1 << 16) {
            TW_CACHE.with(|c| {
                let mut map = c.borrow_mut();
                if map.len() >= 12 {
                    map.clear();
                }
                map.insert(key, v.clone());
            });
        }
        v
    }

    pub fn transform(input: &[u32], prime: &NttPrime30, inverse: bool) -> Vec<u32> {
        let n = input.len();
        let p = prime.p;
        let m = Mont::new(p);
        let mut a: Vec<u32> = input
            .iter()
            .map(|&x| {
                if x < p {
                    x
                } else {
                    (x as u64 % p as u64) as u32
                }
            })
            .collect();
        unsafe { scale_slice(&mut a, m.r2, &m) };
        if n > 1 {
            bit_reverse(&mut a);
            // First radix-2 stage (twiddle 1).
            for chunk in a.chunks_exact_mut(2) {
                let u = chunk[0];
                let v = chunk[1];
                chunk[0] = add_lazy(u, v, p);
                chunk[1] = sub_lazy(u, v, p);
            }
            let stages = stage_twiddles(prime, n, inverse);
            for st in stages.iter() {
                if st.fused {
                    unsafe { fused_stage_lazy(&mut a, &st.tw1, &st.tw2, st.len, st.half, &m) };
                } else {
                    unsafe { butterfly_stage_lazy(&mut a, &st.tw1, st.len, st.half, &m) };
                }
            }
            let factor = if inverse {
                inv_mod((n % p as usize) as u32, p)
            } else {
                1
            };
            unsafe { scale_slice(&mut a, factor, &m) };
        } else {
            unsafe { scale_slice(&mut a, 1, &m) };
        }
        a
    }
}

/// Radix-2 Stockham forward transform (decimation in frequency). The
/// iteration pairs the two halves of each block and applies the stage
/// twiddles to the differences; the final output is in natural order.
pub fn stockham_radix2_forward(input: &[u32], prime: &NttPrime30) -> Vec<u32> {
    let n = input.len();
    check_len(n, prime);
    #[cfg(target_arch = "x86_64")]
    if n >= 16 && ntt_avx2_available() {
        return avx2_ntt::transform(input, prime, false);
    }
    if n <= 1 {
        return input.to_vec();
    }
    let p = prime.p;
    let m = Nmod::new(p as u64);
    let w_n = pow_mod(prime.root, (p as u64 - 1) / n as u64, p);
    let mut src = input.to_vec();
    let mut dst = vec![0u32; n];
    let mut blocks = 1usize;
    let mut half = n / 2;
    while half >= 1 {
        let wstep = pow_mod(w_n, blocks as u64, p);
        let wstep_shoup = m.precompute_shoup(wstep as u64);
        let split = n / 2;
        for k in 0..blocks {
            let base_in = k * 2 * half;
            let base_out = k * half;
            let mut w = 1u32;
            for j in 0..half {
                let a = src[base_in + j];
                let b = src[base_in + j + half];
                dst[base_out + j] = add_mod(a, b, p);
                dst[base_out + j + split] = mul_mod(sub_mod(a, b, p), w, p);
                w = m.mul_shoup(w as u64, wstep as u64, wstep_shoup) as u32;
            }
        }
        std::mem::swap(&mut src, &mut dst);
        blocks <<= 1;
        half >>= 1;
    }
    src
}

/// Radix-2 Stockham inverse transform.
pub fn stockham_radix2_inverse(input: &[u32], prime: &NttPrime30) -> Vec<u32> {
    let n = input.len();
    check_len(n, prime);
    #[cfg(target_arch = "x86_64")]
    if n >= 16 && ntt_avx2_available() {
        return avx2_ntt::transform(input, prime, true);
    }
    if n <= 1 {
        return input.to_vec();
    }
    let p = prime.p;
    let m = Nmod::new(p as u64);
    let root_inv = inv_mod(prime.root, p);
    let w_n = pow_mod(root_inv, (p as u64 - 1) / n as u64, p);
    let mut src = input.to_vec();
    let mut dst = vec![0u32; n];
    let mut blocks = 1usize;
    let mut half = n / 2;
    while half >= 1 {
        let wstep = pow_mod(w_n, blocks as u64, p);
        let wstep_shoup = m.precompute_shoup(wstep as u64);
        let split = n / 2;
        for k in 0..blocks {
            let base_in = k * 2 * half;
            let base_out = k * half;
            let mut w = 1u32;
            for j in 0..half {
                let a = src[base_in + j];
                let b = src[base_in + j + half];
                dst[base_out + j] = add_mod(a, b, p);
                dst[base_out + j + split] = mul_mod(sub_mod(a, b, p), w, p);
                w = m.mul_shoup(w as u64, wstep as u64, wstep_shoup) as u32;
            }
        }
        std::mem::swap(&mut src, &mut dst);
        blocks <<= 1;
        half >>= 1;
    }
    let n_inv = inv_mod((n % p as usize) as u32, p);
    for x in src.iter_mut() {
        *x = mul_mod(*x, n_inv, p);
    }
    src
}

/// Radix-4 Stockham forward transform for lengths `4^k` (falls back to the
/// radix-2 Stockham for odd powers of two).
pub fn stockham_radix4_forward(input: &[u32], prime: &NttPrime30) -> Vec<u32> {
    let n = input.len();
    check_len(n, prime);
    if n <= 1 {
        return input.to_vec();
    }
    if n.trailing_zeros() % 2 != 0 || n < 4 {
        return stockham_radix2_forward(input, prime);
    }
    let p = prime.p;
    let m = Nmod::new(p as u64);
    let w_n = pow_mod(prime.root, (p as u64 - 1) / n as u64, p);
    let imag = pow_mod(prime.root, (p as u64 - 1) / 4, p);
    let mut src = input.to_vec();
    let mut dst = vec![0u32; n];
    let mut blocks = 1usize;
    let mut quarter = n / 4;
    let split = n / 4;
    while quarter >= 1 {
        let wstep = pow_mod(w_n, blocks as u64, p);
        let wstep_shoup = m.precompute_shoup(wstep as u64);
        for k in 0..blocks {
            let base_in = k * 4 * quarter;
            let base_out = k * quarter;
            let mut w1 = 1u32;
            for j in 0..quarter {
                let a0 = src[base_in + j];
                let a1 = src[base_in + quarter + j];
                let a2 = src[base_in + 2 * quarter + j];
                let a3 = src[base_in + 3 * quarter + j];
                let t0 = add_mod(a0, a2, p);
                let t1 = sub_mod(a0, a2, p);
                let t2 = add_mod(a1, a3, p);
                let t3 = mul_mod(sub_mod(a1, a3, p), imag, p);
                let x0 = add_mod(t0, t2, p);
                let x1 = add_mod(t1, t3, p);
                let x2 = sub_mod(t0, t2, p);
                let x3 = sub_mod(t1, t3, p);
                dst[base_out + j] = x0;
                dst[base_out + j + split] = mul_mod(x1, w1, p);
                let w2 = mul_mod(w1, w1, p);
                dst[base_out + j + 2 * split] = mul_mod(x2, w2, p);
                dst[base_out + j + 3 * split] = mul_mod(x3, mul_mod(w2, w1, p), p);
                w1 = m.mul_shoup(w1 as u64, wstep as u64, wstep_shoup) as u32;
            }
        }
        std::mem::swap(&mut src, &mut dst);
        blocks *= 4;
        quarter /= 4;
    }
    src
}

/// Radix-4 Stockham inverse transform.
pub fn stockham_radix4_inverse(input: &[u32], prime: &NttPrime30) -> Vec<u32> {
    let n = input.len();
    check_len(n, prime);
    if n <= 1 {
        return input.to_vec();
    }
    if n.trailing_zeros() % 2 != 0 || n < 4 {
        return stockham_radix2_inverse(input, prime);
    }
    let p = prime.p;
    let m = Nmod::new(p as u64);
    let root_inv = inv_mod(prime.root, p);
    let w_n = pow_mod(root_inv, (p as u64 - 1) / n as u64, p);
    let imag = pow_mod(root_inv, (p as u64 - 1) / 4, p);
    let mut src = input.to_vec();
    let mut dst = vec![0u32; n];
    let mut blocks = 1usize;
    let mut quarter = n / 4;
    let split = n / 4;
    while quarter >= 1 {
        let wstep = pow_mod(w_n, blocks as u64, p);
        let wstep_shoup = m.precompute_shoup(wstep as u64);
        for k in 0..blocks {
            let base_in = k * 4 * quarter;
            let base_out = k * quarter;
            let mut w1 = 1u32;
            for j in 0..quarter {
                let a0 = src[base_in + j];
                let a1 = src[base_in + quarter + j];
                let a2 = src[base_in + 2 * quarter + j];
                let a3 = src[base_in + 3 * quarter + j];
                let t0 = add_mod(a0, a2, p);
                let t1 = sub_mod(a0, a2, p);
                let t2 = add_mod(a1, a3, p);
                let t3 = mul_mod(sub_mod(a1, a3, p), imag, p);
                let x0 = add_mod(t0, t2, p);
                let x1 = add_mod(t1, t3, p);
                let x2 = sub_mod(t0, t2, p);
                let x3 = sub_mod(t1, t3, p);
                dst[base_out + j] = x0;
                dst[base_out + j + split] = mul_mod(x1, w1, p);
                let w2 = mul_mod(w1, w1, p);
                dst[base_out + j + 2 * split] = mul_mod(x2, w2, p);
                dst[base_out + j + 3 * split] = mul_mod(x3, mul_mod(w2, w1, p), p);
                w1 = m.mul_shoup(w1 as u64, wstep as u64, wstep_shoup) as u32;
            }
        }
        std::mem::swap(&mut src, &mut dst);
        blocks *= 4;
        quarter /= 4;
    }
    let n_inv = inv_mod((n % p as usize) as u32, p);
    for x in src.iter_mut() {
        *x = mul_mod(*x, n_inv, p);
    }
    src
}

fn digit_reverse_base4(a: &mut [u32]) {
    let n = a.len();
    let log4 = (n.trailing_zeros() / 2) as usize;
    for i in 0..n {
        let mut x = i;
        let mut r = 0usize;
        for _ in 0..log4 {
            r = (r << 2) | (x & 3);
            x >>= 2;
        }
        if i < r {
            a.swap(i, r);
        }
    }
}

/// In-place radix-4 decimation-in-time NTT for lengths `4^k`.
pub fn ntt_radix4_forward(a: &mut [u32], prime: &NttPrime30) {
    let n = a.len();
    check_len(n, prime);
    if n <= 2 {
        ntt_forward(a, prime);
        return;
    }
    assert_eq!(n % 4, 0, "radix-4 NTT requires a multiple of four");
    if n.trailing_zeros() % 2 != 0 {
        // Odd power of two: one radix-2 Stockham stage is not compatible with
        // the base-4 digit reversal, so use the reference transform.
        ntt_forward(a, prime);
        return;
    }
    let p = prime.p;
    digit_reverse_base4(a);
    let imag = pow_mod(prime.root, (p as u64 - 1) / 4, p);
    let mut len = 4usize;
    while len <= n {
        let quarter = len / 4;
        let wlen = pow_mod(prime.root, (p as u64 - 1) / len as u64, p);
        let mut tw = vec![1u32; quarter.max(1)];
        for j in 1..quarter {
            tw[j] = mul_mod(tw[j - 1], wlen, p);
        }
        for start in (0..n).step_by(len) {
            for j in 0..quarter {
                let w1 = tw[j];
                let w2 = mul_mod(w1, w1, p);
                let w3 = mul_mod(w2, w1, p);
                let a0 = a[start + j];
                let a1 = mul_mod(a[start + j + quarter], w1, p);
                let a2 = mul_mod(a[start + j + 2 * quarter], w2, p);
                let a3 = mul_mod(a[start + j + 3 * quarter], w3, p);
                let t0 = add_mod(a0, a2, p);
                let t1 = sub_mod(a0, a2, p);
                let t2 = add_mod(a1, a3, p);
                let t3 = mul_mod(sub_mod(a1, a3, p), imag, p);
                a[start + j] = add_mod(t0, t2, p);
                a[start + j + quarter] = add_mod(t1, t3, p);
                a[start + j + 2 * quarter] = sub_mod(t0, t2, p);
                a[start + j + 3 * quarter] = sub_mod(t1, t3, p);
            }
        }
        len <<= 2;
    }
}

/// In-place radix-4 inverse NTT for lengths `4^k`.
pub fn ntt_radix4_inverse(a: &mut [u32], prime: &NttPrime30) {
    let n = a.len();
    check_len(n, prime);
    if n <= 2 || n.trailing_zeros() % 2 != 0 {
        ntt_inverse(a, prime);
        return;
    }
    let p = prime.p;
    digit_reverse_base4(a);
    let root_inv = inv_mod(prime.root, p);
    let imag_inv = pow_mod(root_inv, (p as u64 - 1) / 4, p);
    let mut len = 4usize;
    while len <= n {
        let quarter = len / 4;
        let wlen = pow_mod(root_inv, (p as u64 - 1) / len as u64, p);
        let mut tw = vec![1u32; quarter.max(1)];
        for j in 1..quarter {
            tw[j] = mul_mod(tw[j - 1], wlen, p);
        }
        for start in (0..n).step_by(len) {
            for j in 0..quarter {
                let w1 = tw[j];
                let w2 = mul_mod(w1, w1, p);
                let w3 = mul_mod(w2, w1, p);
                let a0 = a[start + j];
                let a1 = mul_mod(a[start + j + quarter], w1, p);
                let a2 = mul_mod(a[start + j + 2 * quarter], w2, p);
                let a3 = mul_mod(a[start + j + 3 * quarter], w3, p);
                let t0 = add_mod(a0, a2, p);
                let t1 = sub_mod(a0, a2, p);
                let t2 = add_mod(a1, a3, p);
                let t3 = mul_mod(sub_mod(a1, a3, p), imag_inv, p);
                a[start + j] = add_mod(t0, t2, p);
                a[start + j + quarter] = add_mod(t1, t3, p);
                a[start + j + 2 * quarter] = sub_mod(t0, t2, p);
                a[start + j + 3 * quarter] = sub_mod(t1, t3, p);
            }
        }
        len <<= 2;
    }
    let n_inv = inv_mod((n % p as usize) as u32, p);
    for x in a.iter_mut() {
        *x = mul_mod(*x, n_inv, p);
    }
}

/// Batched forward NTT (`I_m ⊗ DFT_n`) using the radix-2 Stockham transform.
pub fn ntt_batch_forward(data: &mut [u32], m: usize, n: usize, prime: &NttPrime30) {
    assert_eq!(data.len(), m * n);
    check_len(n, prime);
    data.par_chunks_mut(n).for_each(|row| {
        let out = stockham_radix2_forward(row, prime);
        row.copy_from_slice(&out);
    });
}

/// Batched inverse NTT (`I_m ⊗ DFT_n^-1`).
pub fn ntt_batch_inverse(data: &mut [u32], m: usize, n: usize, prime: &NttPrime30) {
    assert_eq!(data.len(), m * n);
    check_len(n, prime);
    data.par_chunks_mut(n).for_each(|row| {
        let out = stockham_radix2_inverse(row, prime);
        row.copy_from_slice(&out);
    });
}

fn next_pow2(mut n: usize) -> usize {
    if n <= 1 {
        return 1;
    }
    n -= 1;
    // Spread the highest set bit through all lower bits in a `u64` so the
    // sequence compiles on 32-bit targets (where `usize >> 32` is an
    // arithmetic-overflow error) as well.
    let mut v = n as u64;
    v |= v >> 1;
    v |= v >> 2;
    v |= v >> 4;
    v |= v >> 8;
    v |= v >> 16;
    v |= v >> 32;
    (v as usize) + 1
}

/// Univariate convolution over a 30-bit NTT prime.
pub fn convolve_univariate(a: &[u32], b: &[u32], prime: &NttPrime30) -> Vec<u32> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let p = prime.p;
    let need = a.len() + b.len() - 1;
    let n = next_pow2(need);
    check_len(n, prime);
    let mut fa = vec![0u32; n];
    let mut fb = vec![0u32; n];
    // Inputs are normally already reduced; only pay for the division when one
    // is not.
    for (i, &x) in a.iter().enumerate() {
        fa[i] = if x < p {
            x
        } else {
            (x as u64 % p as u64) as u32
        };
    }
    for (i, &x) in b.iter().enumerate() {
        fb[i] = if x < p {
            x
        } else {
            (x as u64 % p as u64) as u32
        };
    }
    let fa = stockham_radix2_forward(&fa, prime);
    let fb = stockham_radix2_forward(&fb, prime);
    let prod: Vec<u32> = fa
        .iter()
        .zip(fb.iter())
        .map(|(&x, &y)| mul_mod(x, y, p))
        .collect();
    let mut out = stockham_radix2_inverse(&prod, prime);
    out.truncate(need);
    out
}

/// Kronecker-flattened multivariate convolution of two modular polynomials.
/// Returns `None` when the flattened volume does not fit the prime's transform
/// length.
pub fn convolve_kronecker_nmod(
    a: &NmodMPoly,
    b: &NmodMPoly,
    prime: &NttPrime30,
) -> Option<NmodMPoly> {
    if a.is_empty() || b.is_empty() {
        return Some(NmodMPoly::zero(&a.ctx, zym_core::Nmod::new(prime.p as u64)));
    }
    // The flattened dense index needs the *sum* of the per-variable degrees,
    // which may overflow the input guard bit.
    let req = a
        .ctx
        .required_bits_for_sums(&a.max_per_var(), &b.max_per_var());
    if req > a.ctx.bits {
        return convolve_kronecker_nmod(&a.repack(req), &b.repack(req), prime);
    }
    let ctx: MPolyCtx = a.ctx.clone();
    let nvars = ctx.nvars;
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    let mut bounds = Vec::with_capacity(nvars);
    let mut strides = Vec::with_capacity(nvars);
    let mut volume: u128 = 1;
    for k in 0..nvars {
        let bound = amax[k] as u128 + bmax[k] as u128 + 1;
        bounds.push(bound as u64);
        strides.push(volume as usize);
        volume = volume.checked_mul(bound)?;
    }
    let n = next_pow2(volume as usize);
    if n > prime.max_len() {
        return None;
    }
    let p = prime.p;
    let mut fa = vec![0u32; n];
    let mut fb = vec![0u32; n];
    let mut vars = vec![0u64; nvars];
    for i in 0..a.len() {
        ctx.unpack(a.exps_of(i), &mut vars);
        let mut idx = 0usize;
        for k in 0..nvars {
            idx += vars[k] as usize * strides[k];
        }
        fa[idx] = add_mod(fa[idx], (a.coeffs[i] % p as u64) as u32, p);
    }
    for j in 0..b.len() {
        ctx.unpack(b.exps_of(j), &mut vars);
        let mut idx = 0usize;
        for k in 0..nvars {
            idx += vars[k] as usize * strides[k];
        }
        fb[idx] = add_mod(fb[idx], (b.coeffs[j] % p as u64) as u32, p);
    }
    let fa = stockham_radix2_forward(&fa, prime);
    let fb = stockham_radix2_forward(&fb, prime);
    let prod: Vec<u32> = fa
        .iter()
        .zip(fb.iter())
        .map(|(&x, &y)| mul_mod(x, y, p))
        .collect();
    let dense = stockham_radix2_inverse(&prod, prime);

    let m = zym_core::Nmod::new(p as u64);
    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, 0);
    for (idx, &c) in dense.iter().enumerate().take(volume as usize) {
        if c == 0 {
            continue;
        }
        for k in 0..nvars {
            vars[k] = (idx / strides[k]) as u64 % bounds[k];
        }
        let packed = ctx.pack(&vars);
        out.push_term(&packed, c as u64);
    }
    out.normalize();
    Some(out)
}

#[inline(always)]
pub fn mont_mul(a: u32, b: u32, prime: &NttPrime30) -> u32 {
    fourier_reduction(a, b, &prime.fp)
}

/// Montgomery-domain exponentiation; `acc` starts at the Montgomery one `R`,
/// exactly like `pow_mont` in `shaders/fp30_arith.wgsl`.
pub fn mont_pow(base: u32, mut exp: u64, prime: &NttPrime30) -> u32 {
    let fp = &prime.fp;
    let mut acc = fp.r;
    let mut b = base;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mont_mul(acc, b, prime);
        }
        b = mont_mul(b, b, prime);
        exp >>= 1;
    }
    acc
}

/// Radix-2 Stockham DIF transform over Montgomery-represented values.
///
/// This is the stage-for-stage reference for `stockham_ntt.wgsl`: every
/// butterfly product is `fourier_reduction`, the twiddles start at `R`, and
/// the inverse applies a Montgomery-scaled `n^-1`.
fn mont_stockham_dif(row: &mut [u32], prime: &NttPrime30, inverse: bool) {
    let n = row.len();
    if n <= 1 {
        return;
    }
    let p = prime.p;
    let fp = &prime.fp;
    let root = if inverse {
        inv_mod(prime.root, p)
    } else {
        prime.root
    };
    let w_n = pow_mod(root, (p as u64 - 1) / n as u64, p);
    let w_n_m = mul_mod(w_n, fp.r, p);
    let mut src = row.to_vec();
    let mut dst = vec![0u32; n];
    let mut blocks = 1usize;
    let mut half = n / 2;
    while half >= 1 {
        let wstep_m = mont_pow(w_n_m, blocks as u64, prime);
        let split = n / 2;
        for k in 0..blocks {
            let base_in = k * 2 * half;
            let base_out = k * half;
            let mut w = fp.r;
            for j in 0..half {
                let a = src[base_in + j];
                let b = src[base_in + j + half];
                dst[base_out + j] = add_mod(a, b, p);
                let diff = sub_mod(a, b, p);
                dst[base_out + j + split] = mont_mul(diff, w, prime);
                w = mont_mul(w, wstep_m, prime);
            }
        }
        std::mem::swap(&mut src, &mut dst);
        blocks <<= 1;
        half >>= 1;
    }
    if inverse {
        let n_inv = inv_mod((n % p as usize) as u32, p);
        let n_inv_m = mul_mod(n_inv, fp.r, p);
        for x in src.iter_mut() {
            *x = mont_mul(*x, n_inv_m, prime);
        }
    }
    row.copy_from_slice(&src);
}

/// Normal residues in, Montgomery/Fourier representation out.
pub fn stockham_radix2_forward_fourier(input: &[u32], prime: &NttPrime30) -> Vec<u32> {
    check_len(input.len(), prime);
    let mut out = input.to_vec();
    to_fourier(&mut out, prime);
    mont_stockham_dif(&mut out, prime, false);
    out
}

/// Montgomery/Fourier representation in, normal residues out.
pub fn stockham_radix2_inverse_fourier(input: &[u32], prime: &NttPrime30) -> Vec<u32> {
    check_len(input.len(), prime);
    let mut out = input.to_vec();
    mont_stockham_dif(&mut out, prime, true);
    from_fourier(&mut out, prime);
    out
}

/// In-place Fourier-domain forward NTT: normal input, Fourier output.
pub fn ntt_forward_fourier(a: &mut [u32], prime: &NttPrime30) {
    check_len(a.len(), prime);
    to_fourier(a, prime);
    mont_stockham_dif(a, prime, false);
}

/// In-place Fourier-domain inverse NTT: Fourier input, normal output.
pub fn ntt_inverse_fourier(a: &mut [u32], prime: &NttPrime30) {
    check_len(a.len(), prime);
    mont_stockham_dif(a, prime, true);
    from_fourier(a, prime);
}

/// Batched Fourier-domain forward NTT (normal in, Fourier out per row).
pub fn ntt_batch_forward_fourier(data: &mut [u32], m: usize, n: usize, prime: &NttPrime30) {
    assert_eq!(data.len(), m * n);
    check_len(n, prime);
    data.par_chunks_mut(n).for_each(|row| {
        let out = stockham_radix2_forward_fourier(row, prime);
        row.copy_from_slice(&out);
    });
}

/// Batched Fourier-domain inverse NTT (Fourier in, normal out per row).
pub fn ntt_batch_inverse_fourier(data: &mut [u32], m: usize, n: usize, prime: &NttPrime30) {
    assert_eq!(data.len(), m * n);
    check_len(n, prime);
    data.par_chunks_mut(n).for_each(|row| {
        let out = stockham_radix2_inverse_fourier(row, prime);
        row.copy_from_slice(&out);
    });
}

/// Converts a polynomial's coefficients into Montgomery/Fourier representation.
///
/// Uses the same `fourier_reduction(x, R^2)` sequence as `frep()` in
/// `shaders/fp30_arith.wgsl`.
pub fn to_fourier(data: &mut [u32], prime: &NttPrime30) {
    let fp = &prime.fp;
    let r2 = mul_mod(fp.r, fp.r, prime.p);
    for x in data.iter_mut() {
        *x = fourier_reduction(*x % prime.p, r2, fp);
    }
}

/// Converts back from Montgomery/Fourier representation, matching `inv_frep()`.
pub fn from_fourier(data: &mut [u32], prime: &NttPrime30) {
    let fp = &prime.fp;
    for x in data.iter_mut() {
        *x = fourier_reduction(*x, 1, fp);
    }
}
