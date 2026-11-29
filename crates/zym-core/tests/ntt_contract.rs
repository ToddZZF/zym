//! P0-15 regression: the NTT power-of-two contract is release-enforced.
//!
//! `ntt_forward`/`ntt_inverse` used to rely on `debug_assert!`, so a release
//! build accepted `n = 6` and `avx2::transform` stored past the slice. The
//! twiddle cache was also keyed by `log_n`, letting a non-power-of-two length
//! alias a valid table. These tests run in both profiles.

use std::panic::{catch_unwind, AssertUnwindSafe};

use zym_core::coeff::sd_ntt::{ntt_forward, ntt_inverse, sd_primes, SdPrime};

fn prime() -> &'static SdPrime {
    &sd_primes()[0]
}

macro_rules! invalid_length {
    ($name:ident, $len:expr, $f:ident) => {
        #[test]
        #[should_panic(expected = "must be a non-zero power of two")]
        fn $name() {
            let mut data = vec![0.0f64; $len];
            $f(&mut data, prime());
        }
    };
}

invalid_length!(forward_rejects_0, 0, ntt_forward);
invalid_length!(forward_rejects_3, 3, ntt_forward);
invalid_length!(forward_rejects_6, 6, ntt_forward);
invalid_length!(forward_rejects_10, 10, ntt_forward);
invalid_length!(forward_rejects_12, 12, ntt_forward);
invalid_length!(forward_rejects_20, 20, ntt_forward);

invalid_length!(inverse_rejects_0, 0, ntt_inverse);
invalid_length!(inverse_rejects_3, 3, ntt_inverse);
invalid_length!(inverse_rejects_6, 6, ntt_inverse);
invalid_length!(inverse_rejects_10, 10, ntt_inverse);
invalid_length!(inverse_rejects_12, 12, ntt_inverse);
invalid_length!(inverse_rejects_20, 20, ntt_inverse);

/// A length above the prime's root-of-unity order is rejected even when it is
/// a power of two.
#[test]
#[should_panic(expected = "must be a non-zero power of two")]
fn length_above_root_order_is_rejected() {
    // `p = 7`, `v2 = 1`: only lengths 1 and 2 divide `p - 1`.
    let tiny = SdPrime {
        p: 7,
        v2: 1,
        odd: 3,
        root: 3,
    };
    let mut data = vec![0.0f64; 4];
    ntt_forward(&mut data, &tiny);
}

/// Panics on invalid lengths must not poison the shared twiddle cache: valid
/// power-of-two transforms immediately afterwards must round-trip exactly.
#[test]
fn valid_transforms_after_panics_round_trip() {
    for _ in 0..8 {
        for bad in [6usize, 10, 12, 20] {
            let mut data = vec![0.0f64; bad];
            let res = catch_unwind(AssertUnwindSafe(|| ntt_forward(&mut data, prime())));
            assert!(res.is_err(), "n={bad} must be rejected");
            let mut data = vec![0.0f64; bad];
            let res = catch_unwind(AssertUnwindSafe(|| ntt_inverse(&mut data, prime())));
            assert!(res.is_err(), "n={bad} must be rejected (inverse)");
        }
    }

    let p = prime();
    for &n in &[4usize, 8, 16] {
        let orig: Vec<f64> = (0..n)
            .map(|i| ((i as u64 * 1_000_003 + 7) % p.p) as f64)
            .collect();
        let mut buf = orig.clone();
        ntt_forward(&mut buf, p);
        ntt_inverse(&mut buf, p);
        assert_eq!(buf, orig, "round-trip n={n}");
    }
}
