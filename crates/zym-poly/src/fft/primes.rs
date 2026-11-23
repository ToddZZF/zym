//! NTT prime tables used by the CPU reference and the GPU pipelines.

use zym_core::coeff::fp30::FourierPrime;

/// A 30-bit NTT prime with a primitive root and its Fourier/Montgomery
/// parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NttPrime30 {
    pub p: u32,
    /// Primitive root of the full multiplicative group.
    pub root: u32,
    /// Maximum transform length is `2^max_log`.
    pub max_log: u32,
    /// Odd part of `p - 1`.
    pub odd_part: u32,
    /// Distinct prime factors of `odd_part` (for primitive-root checks).
    pub odd_factors: &'static [u32],
    pub fp: FourierPrime,
}

/// The six standard 30-bit NTT primes. All roots are verified in the test
/// suite: `g^((p-1)/q) != 1` for every prime factor `q` of `p-1`.
pub const NTT_PRIMES_30: [NttPrime30; 6] = [
    NttPrime30 {
        p: 998_244_353,
        root: 3,
        max_log: 23,
        odd_part: 119,
        odd_factors: &[7, 17],
        fp: FourierPrime::from_p(998_244_353),
    },
    NttPrime30 {
        p: 1_004_535_809,
        root: 3,
        max_log: 21,
        odd_part: 479,
        odd_factors: &[479],
        fp: FourierPrime::from_p(1_004_535_809),
    },
    NttPrime30 {
        p: 469_762_049,
        root: 3,
        max_log: 26,
        odd_part: 7,
        odd_factors: &[7],
        fp: FourierPrime::from_p(469_762_049),
    },
    NttPrime30 {
        p: 167_772_161,
        root: 3,
        max_log: 25,
        odd_part: 5,
        odd_factors: &[5],
        fp: FourierPrime::from_p(167_772_161),
    },
    NttPrime30 {
        p: 754_974_721,
        root: 11,
        max_log: 24,
        odd_part: 45,
        odd_factors: &[3, 5],
        fp: FourierPrime::from_p(754_974_721),
    },
    NttPrime30 {
        p: 897_581_057,
        root: 3,
        max_log: 23,
        odd_part: 107,
        odd_factors: &[107],
        fp: FourierPrime::from_p(897_581_057),
    },
];

/// Two additional 30-bit primes used by the batched 8-prime GPU tests.
pub const EXTRA_NTT_PRIMES_30: [NttPrime30; 2] = [
    NttPrime30 {
        p: 985_661_441,
        root: 3,
        max_log: 22,
        odd_part: 235,
        odd_factors: &[5, 47],
        fp: FourierPrime::from_p(985_661_441),
    },
    NttPrime30 {
        p: 943_718_401,
        root: 7,
        max_log: 22,
        odd_part: 225,
        odd_factors: &[3, 5],
        fp: FourierPrime::from_p(943_718_401),
    },
];

/// The six standard primes followed by two extras, for 8-prime batching.
pub const NTT_PRIMES_30_BATCH8: [NttPrime30; 8] = [
    NTT_PRIMES_30[0],
    NTT_PRIMES_30[1],
    NTT_PRIMES_30[2],
    NTT_PRIMES_30[3],
    NTT_PRIMES_30[4],
    NTT_PRIMES_30[5],
    EXTRA_NTT_PRIMES_30[0],
    EXTRA_NTT_PRIMES_30[1],
];

impl NttPrime30 {
    #[inline]
    pub const fn max_len(&self) -> usize {
        1usize << self.max_log
    }

    pub fn by_p(p: u32) -> Option<&'static NttPrime30> {
        NTT_PRIMES_30
            .iter()
            .chain(EXTRA_NTT_PRIMES_30.iter())
            .find(|x| x.p == p)
    }
}

/// One of FLINT `fft_small`'s 50-bit primes, `p = odd * 2^v2 + 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FftSmallPrime {
    pub p: u64,
    pub v2: u32,
    pub odd: u64,
}

/// FLINT's eight 50-bit floating-point NTT primes (`02-flint-core.md` §4.5).
pub const FLINT_FFT_SMALL_PRIMES: [FftSmallPrime; 8] = [
    FftSmallPrime {
        p: 1_108_307_720_798_209,
        v2: 44,
        odd: 63,
    },
    FftSmallPrime {
        p: 659_706_976_665_601,
        v2: 43,
        odd: 75,
    },
    FftSmallPrime {
        p: 1_086_317_488_242_689,
        v2: 42,
        odd: 247,
    },
    FftSmallPrime {
        p: 910_395_627_798_529,
        v2: 42,
        odd: 207,
    },
    FftSmallPrime {
        p: 699_289_395_265_537,
        v2: 42,
        odd: 159,
    },
    FftSmallPrime {
        p: 1_022_545_813_831_681,
        v2: 41,
        odd: 465,
    },
    FftSmallPrime {
        p: 1_013_749_720_809_473,
        v2: 41,
        odd: 461,
    },
    FftSmallPrime {
        p: 868_614_185_943_041,
        v2: 41,
        odd: 395,
    },
];

/// Deterministic Miller–Rabin for 64-bit integers (enough for the 50-bit
/// table and the 30-bit primes).
pub fn is_prime_u64(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for &p in &[2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        if n % p == 0 {
            return n == p;
        }
    }
    let mut d = n - 1;
    let mut s = 0u32;
    while d & 1 == 0 {
        d >>= 1;
        s += 1;
    }
    'witness: for &a in &[2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        let mut x = pow_mod_u64(a % n, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mul_mod_u64(x, x, n);
            if x == n - 1 {
                continue 'witness;
            }
        }
        return false;
    }
    true
}

#[inline]
pub fn mul_mod_u64(a: u64, b: u64, n: u64) -> u64 {
    ((a as u128 * b as u128) % n as u128) as u64
}

#[inline]
pub fn pow_mod_u64(mut base: u64, mut exp: u64, n: u64) -> u64 {
    let mut acc = 1u64 % n;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mul_mod_u64(acc, base, n);
        }
        base = mul_mod_u64(base, base, n);
        exp >>= 1;
    }
    acc
}
