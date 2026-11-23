//! Zym GPU: `wgpu` compute pipelines for batched NTTs, sparse polynomial
//! multiplication, and batched modular linear algebra.
//!
//! Every public pipeline has a CPU-emulated path that mirrors the WGSL kernel
//! semantics, so the equivalence tests pass bit-exactly in headless
//! environments without a Vulkan/DX12/Metal driver.

#[cfg(not(target_arch = "wasm32"))]
pub mod batch_ntt;
#[cfg(not(target_arch = "wasm32"))]
pub mod buffer_pool;
#[cfg(not(target_arch = "wasm32"))]
pub mod context;
#[cfg(not(target_arch = "wasm32"))]
pub mod mat_mod;
#[cfg(not(target_arch = "wasm32"))]
pub mod poly_mul;
pub mod simd_lu;

use std::fmt;

#[cfg(not(target_arch = "wasm32"))]
pub use batch_ntt::{
    batch_convolution, batch_convolution_cpu, batch_convolution_gpu, batch_ntt, batch_ntt_gpu,
    cpu_batch_ntt, transpose_16x16, NttDirection, STOCKHAM_NTT_SRC,
};
#[cfg(not(target_arch = "wasm32"))]
pub use batch_ntt::{batch_ntt_four_step_gpu, staging_floor};
#[cfg(not(target_arch = "wasm32"))]
pub use buffer_pool::{
    BufferPool, CpuBufferPool, CpuPooledBuffer, DeviceBufferPool, GpuPooledBuffer,
};
#[cfg(not(target_arch = "wasm32"))]
pub use context::{AdapterSummary, Backend, GpuContext};
#[cfg(not(target_arch = "wasm32"))]
pub use mat_mod::{
    batched_lu, batched_lu_cpu, batched_lu_gpu, batched_matmul, batched_matmul_cpu,
    batched_matmul_gpu,
};
#[cfg(not(target_arch = "wasm32"))]
pub use poly_mul::{sparse_mul, sparse_mul_cpu, sparse_mul_gpu};
pub use simd_lu::batched_lu_cpu_simd;

pub const FP30_ARITH_WGSL: &str = include_str!("../shaders/fp30_arith.wgsl");
pub const POLY_MUL_WGSL: &str = concat!(
    include_str!("../shaders/fp30_arith.wgsl"),
    "\n",
    include_str!("../shaders/poly_mul_radix.wgsl")
);
pub const NMOD_GEMM_WGSL: &str = concat!(
    include_str!("../shaders/fp30_arith.wgsl"),
    "\n",
    include_str!("../shaders/nmod_gemm.wgsl")
);

/// Batched LU result shared by the GPU and CPU-emulated kernels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LuResult {
    pub pivots: Vec<Vec<usize>>,
    pub determinants: Vec<u32>,
    pub reduced: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GpuError {
    Unavailable,
    EmptyInput,
    LengthMismatch { expected: usize, got: usize },
    NonPowerOfTwo(usize),
    TransformTooLarge { n: usize, max: usize },
    UnsupportedPrime(u32),
    TooManyExponentWords(usize),
    SingularMatrix { prime: usize, column: usize },
    Backend(String),
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GpuError::Unavailable => write!(f, "no GPU backend available"),
            GpuError::EmptyInput => write!(f, "empty input"),
            GpuError::LengthMismatch { expected, got } => {
                write!(f, "length mismatch: expected {expected}, got {got}")
            }
            GpuError::NonPowerOfTwo(n) => write!(f, "NTT length {n} is not a power of two"),
            GpuError::TransformTooLarge { n, max } => {
                write!(f, "NTT length {n} exceeds maximum {max}")
            }
            GpuError::UnsupportedPrime(p) => write!(f, "unsupported prime {p}"),
            GpuError::TooManyExponentWords(w) => {
                write!(
                    f,
                    "GPU sparse multiplication supports at most 2 exponent words, got {w}"
                )
            }
            GpuError::SingularMatrix { prime, column } => {
                write!(f, "singular matrix at prime index {prime}, column {column}")
            }
            GpuError::Backend(msg) => write!(f, "gpu backend error: {msg}"),
        }
    }
}

impl std::error::Error for GpuError {}

pub type GpuResult<T> = Result<T, GpuError>;

/// Bridges the GPU sparse-multiply pipeline into the `zym-poly` router.
///
/// On a hardware adapter, large sparse single-word products of 30-bit-prime
/// polynomials are dispatched to [`sparse_mul`]; CPU-emulated and software
/// fallback contexts return `None` so `zym-poly` keeps its own CPU router.
#[cfg(not(target_arch = "wasm32"))]
impl zym_poly::mul::NmodMulBackend for GpuContext {
    fn sparse_mul(
        &self,
        a: &zym_poly::mpoly::NmodMPoly,
        b: &zym_poly::mpoly::NmodMPoly,
        prime: &zym_poly::fft::primes::NttPrime30,
    ) -> Option<zym_poly::mpoly::NmodMPoly> {
        if !self.is_accelerated() {
            return None;
        }
        crate::sparse_mul(self, a, b, prime).ok()
    }

    fn is_accelerated(&self) -> bool {
        // `AdapterSummary::fallback` marks llvmpipe / WARP-style software
        // devices; those are slower than the CPU router for sparse products.
        self.is_gpu() && self.adapter.as_ref().is_some_and(|a| !a.fallback)
    }
}
