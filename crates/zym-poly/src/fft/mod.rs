//! CPU FFT/NTT kernels and the prime tables used by the GPU pipelines.

pub mod ntt30;
pub mod primes;
pub mod sd_ntt;

pub use ntt30::{
    add_mod, convolve_kronecker_nmod, convolve_univariate, from_fourier, inv_mod, mul_mod,
    ntt_batch_forward, ntt_batch_inverse, ntt_forward, ntt_inverse, ntt_radix4_forward,
    ntt_radix4_inverse, pow_mod, stockham_radix2_forward, stockham_radix2_inverse,
    stockham_radix4_forward, stockham_radix4_inverse, sub_mod, to_fourier,
};
pub use primes::{
    is_prime_u64, mul_mod_u64, pow_mod_u64, FftSmallPrime, NttPrime30, EXTRA_NTT_PRIMES_30,
    FLINT_FFT_SMALL_PRIMES, NTT_PRIMES_30, NTT_PRIMES_30_BATCH8,
};
