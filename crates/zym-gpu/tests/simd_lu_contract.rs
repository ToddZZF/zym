//! P1-15 regression: the safe public LU entry points must validate their
//! slice length before the AVX2 kernels run.
//!
//! Before the contract, `det_mod_prime_simd(192, short_slice, 192)` reached
//! `gemm_row` with a 32-element final row and `width = 160`, so the 16/8-lane
//! stores overran the allocation (SIGSEGV). These tests run in debug and
//! release: the checks are plain `assert!`/`checked_mul`, not `debug_assert!`.

use zym_gpu::simd_lu::{det_mod_batch_simd, det_mod_prime_simd};

const P: u32 = 998_244_353;

/// Independent `u128 % p` elimination reference with partial pivoting.
fn reference(mut a: Vec<u32>, n: usize, p: u32) -> u32 {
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

/// The exact audit trigger: `n = 192`, `len = 191*192 + 32`, identity-like
/// panel so the trailing GEMM used to write 32 bytes past the allocation.
#[test]
#[should_panic(expected = "det_mod_prime_simd: expected")]
fn short_slice_for_audit_trigger_panics() {
    let n = 192usize;
    let mut data = vec![0u32; 191 * n + 32];
    for c in 0..32 {
        data[c * n + c] = 1;
    }
    det_mod_prime_simd(P, &mut data, n);
}

/// `n * n` must be checked; `usize::MAX * usize::MAX` must not wrap to a
/// small length that could satisfy a bogus slice comparison.
#[test]
#[should_panic(expected = "matrix dimension overflow")]
fn dimension_overflow_panics() {
    let mut data: Vec<u32> = Vec::new();
    det_mod_prime_simd(P, &mut data, usize::MAX);
}

#[test]
#[should_panic(expected = "det_mod_batch_simd: expected")]
fn batch_short_slice_panics() {
    let n = 8usize;
    let mut matrices = vec![0u32; n * n - 1];
    det_mod_batch_simd(&[P], &mut matrices, n);
}

#[test]
#[should_panic]
fn invalid_prime_precondition_panics() {
    // Even modulus: Montgomery arithmetic requires an odd prime below 2^31.
    let mut data = vec![1u32; 1];
    det_mod_prime_simd(4, &mut data, 1);
}

/// Valid dimensions must stay in-bounds and match an independent reference.
/// The list covers every block/lane tail: 0 (empty), 1, 15/16/31/32/33
/// (8- and 16-lane tails around a 32-wide panel), 64 and the blocked path at
/// 192.
#[test]
fn valid_dimensions_match_reference() {
    let mut state = 0x1234_5678_9abc_def0u64;
    for n in [0usize, 1, 15, 16, 31, 32, 33, 64, 192] {
        let mut data = vec![0u32; n * n];
        for v in data.iter_mut() {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            *v = ((state >> 33) as u32) % P;
        }
        let want = reference(data.clone(), n, P);
        let got = det_mod_prime_simd(P, &mut data, n);
        assert_eq!(got, want, "random matrix n={n}");
    }

    for n in [0usize, 1, 192] {
        let mut identity = vec![0u32; n * n];
        for d in 0..n {
            identity[d * n + d] = 1;
        }
        assert_eq!(det_mod_prime_simd(P, &mut identity, n), 1, "identity n={n}");
    }
}
