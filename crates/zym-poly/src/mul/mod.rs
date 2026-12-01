//! Multiplication router and algorithm selection.

pub mod array;
pub mod hash;
pub mod johnson;
pub mod univar;
pub mod univar_ks;

use zym_core::{Arena, Nmod};

use crate::fft::ntt30::convolve_kronecker_nmod;
use crate::fft::primes::NttPrime30;
use crate::mpoly::{MPoly, NmodMPoly};

pub use array::{
    array_eligible, array_eligible_nmod, lex_sliced_eligible, max_dense_volume, mul_array,
    mul_array_nmod, mul_naive, mul_naive_nmod, MAX_ARRAY_SIZE, MAX_DENSE_BYTES,
    MAX_DENSE_VOLUME_DEG_ORDER, MAX_DENSE_VOLUME_LEX, MAX_LEX_SIZE,
};
pub use johnson::{mul_johnson, mul_johnson_nmod, mul_johnson_threaded, mul_johnson_threaded_nmod};

/// Largest Kronecker volume routed through the 30-bit NTT.
pub const MAX_KRONECKER_VOLUME: u128 = 1 << 20;
/// Only dense / semi-dense products are worth a Kronecker transform: the
/// output volume may exceed the pair count by at most this factor.
pub const MAX_KRONECKER_FILL: u128 = 16;

fn next_pow2_u128(n: u128) -> u128 {
    if n <= 1 {
        1
    } else {
        n.next_power_of_two()
    }
}

/// Returns the NTT prime when a modular product is eligible for the
/// Kronecker/NTT route.
pub fn kronecker_prime(a: &NmodMPoly, b: &NmodMPoly) -> Option<&'static NttPrime30> {
    if a.is_empty() || b.is_empty() {
        return None;
    }
    if a.mod_ctx != b.mod_ctx || a.mod_ctx.n > u32::MAX as u64 {
        return None;
    }
    if a.ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return None;
    }
    let prime = NttPrime30::by_p(a.mod_ctx.n as u32)?;
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    let mut volume: u128 = 1;
    for k in 0..a.ctx.nvars {
        volume = volume.checked_mul(amax[k] as u128 + bmax[k] as u128 + 1)?;
        if volume > MAX_KRONECKER_VOLUME {
            return None;
        }
    }
    let pairs = (a.len() as u128) * (b.len() as u128);
    if pairs == 0 || volume > pairs.saturating_mul(MAX_KRONECKER_FILL) {
        return None;
    }
    if next_pow2_u128(volume) > prime.max_len() as u128 {
        return None;
    }
    Some(prime)
}

/// FLINT-inspired multiplication router:
///
/// 1. tiny / very small (`min < 20 || max < 50`) -> single-threaded Johnson;
/// 2. dense/semi-dense 30-bit-prime products -> Kronecker NTT;
/// 3. locally dense single-word exact products -> array;
/// 4. large (`min >= 512`) -> 4t-division threaded Johnson;
/// 5. otherwise -> single-threaded Johnson.
pub fn mul(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    if let Some((a, b)) = MPoly::align_contexts(a, b) {
        return mul(&a, &b, arena);
    }
    assert_eq!(a.ctx, b.ctx, "polynomial contexts must match");
    if a.is_empty() || b.is_empty() {
        return MPoly::zero(&a.ctx);
    }
    // Dense one-variable integer products: the 50-bit NTT wins from ~1400
    // terms (measured against Kronecker substitution in the r6 report), then
    // FLINT's `fmpz_poly_mul_KS`.
    if a.ctx.nvars == 1 && a.len().min(b.len()) >= crate::fft::sd_ntt::UNIVAR_ZP_NTT_MIN_LEN {
        if let Some(out) = crate::fft::sd_ntt::mul_univar_zp_ntt_small(a, b) {
            return out;
        }
    }
    if a.ctx.nvars == 1 && a.len().min(b.len()) >= crate::fft::sd_ntt::UNIVAR_SD_NTT_MIN_LEN {
        if let Some(out) = crate::fft::sd_ntt::mul_univar_sd_ntt(a, b, arena) {
            return out;
        }
    }
    if let Some(out) = univar_ks::mul_univar_ks(a, b, arena) {
        return out;
    }
    let min = a.len().min(b.len());
    let max = a.len().max(b.len());
    if min < 20 || max < 50 {
        return mul_johnson(a, b, arena);
    }
    // For moderate degree-ordered products the eligibility geometry is the
    // same one `DegreeSlicePlan::build` recomputes; skip the duplicate pass
    // and let `mul_array` choose between the sliced, flat and Johnson
    // fallbacks. Large products keep the full up-front guard.
    let pairs = (a.len() as u128) * (b.len() as u128);
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    if a.ctx.ord.has_degree_field() && a.ctx.nvars >= 2 && pairs <= 2_000_000 {
        return array::mul_array_with_max(a, b, &amax, &bmax, arena);
    }
    if array::array_eligible_with_max(a, b, &amax, &bmax) {
        return array::mul_array_with_max(a, b, &amax, &bmax, arena);
    }
    if min >= 512 {
        return mul_johnson_threaded(a, b, arena);
    }
    mul_johnson(a, b, arena)
}

/// Modular router with the same thresholds plus the Kronecker/NTT route.
///
/// The dense array path is tried before Kronecker: for every volume the
/// current Kronecker cap admits, the dense accumulator fits the 64 MiB budget
/// and benchmarks 3–9x faster (the shared-memory scatter-add is threaded and
/// avoids transform setup). Kronecker remains for the sparse-but-large-volume
/// regime the array path rejects on fill ratio.
pub fn mul_nmod(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    debug_assert!(
        johnson::is_strictly_descending_nmod(a) && johnson::is_strictly_descending_nmod(b),
        "mul_nmod requires terms in descending monomial order; call normalize() first"
    );
    if a.is_empty() || b.is_empty() {
        return NmodMPoly::zero(&a.ctx, a.mod_ctx);
    }
    // FLINT's `fmpz_mpoly_mul.c:232-236`: dense one-variable products are
    // polynomial multiplications, not sparse scatter-adds. This check must
    // precede `array_eligible_nmod`, whose fill-ratio heuristic routes
    // 65,536-term products into an O(n^2) accumulator.
    if let Some(out) = univar::mul_univar_nmod_ntt(a, b) {
        return out;
    }
    let min = a.len().min(b.len());
    let max = a.len().max(b.len());
    if min < 20 || max < 50 {
        return mul_johnson_nmod(a, b);
    }
    // Sparse inputs with a large dense box (dense output or not) stream the
    // pairs into cache-sized hash partitions instead of scanning the box.
    if hash::hash_preferred(a, b) {
        if let Some(out) = hash::mul_hash_nmod(a, b) {
            return out;
        }
    }
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    if array::array_eligible_nmod_with_max(a, b, &amax, &bmax) {
        return array::mul_array_nmod_with_max(a, b, &amax, &bmax);
    }
    if let Some(prime) = kronecker_prime(a, b) {
        if let Some(out) = convolve_kronecker_nmod(a, b, prime) {
            return out;
        }
    }
    if min >= 512 {
        return mul_johnson_threaded_nmod(a, b);
    }
    mul_johnson_nmod(a, b)
}

/// Pluggable acceleration backend for sparse modular products.
///
/// `zym-poly` cannot depend on `zym-gpu`, so the trait lives here and
/// `zym-gpu::GpuContext` implements it. Returning `None` means "this backend
/// cannot handle the input"; the caller falls back to the CPU router.
pub trait NmodMulBackend {
    fn sparse_mul(&self, a: &NmodMPoly, b: &NmodMPoly, prime: &NttPrime30) -> Option<NmodMPoly>;

    /// Whether the backend can accelerate anything at all (e.g. a hardware
    /// GPU adapter rather than the CPU emulation).
    fn is_accelerated(&self) -> bool {
        false
    }
}

/// Minimum pair count worth sending to an external sparse backend.
pub const SPARSE_BACKEND_MIN_PAIRS: usize = 4096;

fn output_volume(a: &NmodMPoly, b: &NmodMPoly) -> Option<u128> {
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    let mut volume: u128 = 1;
    for k in 0..a.ctx.nvars {
        volume = volume.checked_mul(amax[k] as u128 + bmax[k] as u128 + 1)?;
    }
    Some(volume)
}

impl NmodMPoly {
    /// Multiplies with an optional external backend (GPU sparse multiply),
    /// falling back to the CPU router when the input is small, dense, or the
    /// backend declines.
    pub fn mul_with_backend<B: NmodMulBackend + ?Sized>(&self, rhs: &Self, backend: &B) -> Self {
        if self.is_empty() || rhs.is_empty() {
            return Self::zero(&self.ctx, self.mod_ctx);
        }
        if self.ctx.words_per_exp == 1
            && rhs.ctx.words_per_exp == 1
            && self.mod_ctx == rhs.mod_ctx
            && self.mod_ctx.n <= u32::MAX as u64
        {
            if let Some(prime) = NttPrime30::by_p(self.mod_ctx.n as u32) {
                let pairs = self.len().saturating_mul(rhs.len());
                let sparse = output_volume(self, rhs).map_or(true, |volume| {
                    volume > MAX_KRONECKER_VOLUME
                        || volume > MAX_KRONECKER_FILL.saturating_mul(pairs as u128)
                });
                if pairs >= SPARSE_BACKEND_MIN_PAIRS && sparse && backend.is_accelerated() {
                    if let Some(out) = backend.sparse_mul(self, rhs, prime) {
                        return out;
                    }
                }
            }
        }
        mul_nmod(self, rhs)
    }
}

/// Convenience: converts an `MPoly` product to a modular image.
pub fn mul_mod_image(a: &MPoly, b: &MPoly, arena: &Arena, m: Nmod) -> NmodMPoly {
    let ca = NmodMPoly::from_mpoly(a, m, arena).expect("coefficients invertible mod p");
    let cb = NmodMPoly::from_mpoly(b, m, arena).expect("coefficients invertible mod p");
    mul_nmod(&ca, &cb)
}
