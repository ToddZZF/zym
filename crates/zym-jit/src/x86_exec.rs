//! W^X executable memory and the native kernel calling convention.
//!
//! This module is compiled only for `x86_64` on Linux, macOS and Windows. It
//! deliberately avoids `libc`/`region`/`memmap2`: the three OS calls it needs
//! are declared as plain `extern "C"` bindings. Pages are *never* mapped
//! simultaneously writable and executable:
//!
//! 1. `mmap(PROT_READ | PROT_WRITE)` / `VirtualAlloc(PAGE_READWRITE)`;
//! 2. copy the emitted instruction bytes;
//! 3. `mprotect(PROT_READ | PROT_EXEC)` / `VirtualProtect(PAGE_EXECUTE_READ)`.
//!
//! [`ExecBuf`] owns the mapping, is immutable after construction and unmaps it
//! in [`Drop`]. Any OS refusal (seccomp, hardened W^X policy, ...) is returned
//! as [`JitError::ExecMem`] so callers fall back to the interpreter instead of
//! panicking.

use std::ffi::c_void;

use crate::JitError;

/// Native vector ISA selected at runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeIsa {
    /// AVX2 + FMA, four `f64` lanes (`ymm0..ymm15`).
    Avx2,
    /// AVX-512F + AVX-512DQ + AVX-512VL, eight `f64` lanes (`zmm0..zmm31`).
    Avx512,
}

impl NativeIsa {
    /// `f64` lanes per full SIMD block.
    #[inline]
    pub const fn lane_width(self) -> usize {
        match self {
            Self::Avx2 => 4,
            Self::Avx512 => 8,
        }
    }

    /// Bytes of one register-sized vector.
    #[inline]
    pub const fn lane_bytes(self) -> usize {
        self.lane_width() * 8
    }

    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Avx2 => "avx2",
            Self::Avx512 => "avx512",
        }
    }
}

/// Reads `ZYM_NATIVE_JIT` (`off|avx2|avx512|auto`, default `auto`) and the
/// runtime CPU feature bits.
///
/// Returns `None` when the environment disables the native tier or the host
/// lacks the required features. `auto` prefers AVX-512.
pub fn detect_native_isa() -> Option<NativeIsa> {
    let mode = std::env::var("ZYM_NATIVE_JIT").ok();
    let mode = mode.as_deref().unwrap_or("auto").to_ascii_lowercase();
    match mode.as_str() {
        "off" | "0" | "false" | "no" => None,
        "avx2" => avx2_available().then_some(NativeIsa::Avx2),
        "avx512" | "avx-512" => avx512_available().then_some(NativeIsa::Avx512),
        // `auto` and unknown values fall back to the best available ISA; a
        // typo should not silently disable the tier.
        _ => {
            if avx512_available() {
                Some(NativeIsa::Avx512)
            } else if avx2_available() {
                Some(NativeIsa::Avx2)
            } else {
                None
            }
        }
    }
}

#[inline]
fn avx2_available() -> bool {
    std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
}

#[inline]
fn avx512_available() -> bool {
    std::arch::is_x86_feature_detected!("avx512f")
        && std::arch::is_x86_feature_detected!("avx512dq")
        && std::arch::is_x86_feature_detected!("avx512vl")
        && avx2_available()
}

/// Whether `isa` can run on this host.
#[inline]
pub fn native_isa_available(isa: NativeIsa) -> bool {
    match isa {
        NativeIsa::Avx2 => avx2_available(),
        NativeIsa::Avx512 => avx512_available(),
    }
}

/// One W^X executable code buffer.
///
/// The mapping is `RX` for its whole live range after [`ExecBuf::new`] returns;
/// it is `Send + Sync` because it is immutable from then on.
pub struct ExecBuf {
    ptr: *mut u8,
    len: usize,
}

// SAFETY: after construction the bytes are not writable and the mapping is
// never mutated or freed until `Drop`, which requires `&mut self` / ownership.
unsafe impl Send for ExecBuf {}
unsafe impl Sync for ExecBuf {}

impl std::fmt::Debug for ExecBuf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExecBuf")
            .field("addr", &format_args!("{:#x}", self.ptr as usize))
            .field("len", &self.len)
            .finish()
    }
}

/// Host page size used for the mapping length. `x86_64` Linux/macOS use 4 KiB;
/// Windows' allocation granularity is 64 KiB but `VirtualAlloc` page rounds.
const PAGE: usize = 4096;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod os {
    use super::*;

    pub const PROT_READ: i32 = 1;
    pub const PROT_WRITE: i32 = 2;
    pub const PROT_EXEC: i32 = 4;
    pub const MAP_PRIVATE: i32 = 0x0002;
    #[cfg(target_os = "linux")]
    pub const MAP_ANONYMOUS: i32 = 0x0020;
    #[cfg(target_os = "macos")]
    pub const MAP_ANONYMOUS: i32 = 0x1000;

    extern "C" {
        pub fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: i32,
            flags: i32,
            fd: i32,
            offset: i64,
        ) -> *mut c_void;
        pub fn mprotect(addr: *mut c_void, len: usize, prot: i32) -> i32;
        pub fn munmap(addr: *mut c_void, len: usize) -> i32;
    }
}

#[cfg(target_os = "windows")]
mod os {
    use super::*;

    pub const MEM_COMMIT: u32 = 0x0000_1000;
    pub const MEM_RESERVE: u32 = 0x0000_2000;
    pub const MEM_RELEASE: u32 = 0x0000_8000;
    pub const PAGE_READWRITE: u32 = 0x04;
    pub const PAGE_EXECUTE_READ: u32 = 0x20;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn VirtualAlloc(
            lp_address: *mut c_void,
            dw_size: usize,
            fl_allocation_type: u32,
            fl_protect: u32,
        ) -> *mut c_void;
        pub fn VirtualProtect(
            lp_address: *mut c_void,
            dw_size: usize,
            fl_new_protect: u32,
            lp_fl_old_protect: *mut u32,
        ) -> i32;
        pub fn FlushInstructionCache(
            h_process: *mut c_void,
            lp_base_address: *const c_void,
            dw_size: usize,
        ) -> i32;
        pub fn VirtualFree(lp_address: *mut c_void, dw_size: usize, dw_free_type: u32) -> i32;
        pub fn GetCurrentProcess() -> *mut c_void;
    }
}

impl ExecBuf {
    /// Allocates a page-rounded executable buffer and copies `code` into it.
    ///
    /// The pages are writable only during the copy and become read+execute
    /// before this function returns.
    pub fn new(code: &[u8]) -> Result<Self, JitError> {
        if code.is_empty() {
            return Err(JitError::ExecMem("empty code buffer".into()));
        }
        let len = code.len().div_ceil(PAGE) * PAGE;

        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            use os::*;
            // SAFETY: anonymous private mapping; the returned pointer is
            // checked against MAP_FAILED before use.
            let ptr = unsafe {
                mmap(
                    std::ptr::null_mut(),
                    len,
                    PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS,
                    -1,
                    0,
                )
            };
            if ptr.is_null() || ptr as isize == -1 {
                return Err(JitError::ExecMem(format!("mmap({len} bytes, RW) failed")));
            }
            let ptr = ptr.cast::<u8>();
            // SAFETY: `ptr` maps `len` writable bytes and `code.len() <= len`.
            unsafe {
                std::ptr::copy_nonoverlapping(code.as_ptr(), ptr, code.len());
                let rc = mprotect(ptr.cast::<c_void>(), len, PROT_READ | PROT_EXEC);
                if rc != 0 {
                    let _ = munmap(ptr.cast::<c_void>(), len);
                    return Err(JitError::ExecMem(format!(
                        "mprotect({len} bytes, RX) failed ({rc})"
                    )));
                }
            }
            Ok(Self { ptr, len })
        }

        #[cfg(target_os = "windows")]
        {
            use os::*;
            // SAFETY: reserve+commit fresh private pages.
            let ptr = unsafe {
                VirtualAlloc(
                    std::ptr::null_mut(),
                    len,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_READWRITE,
                )
            };
            if ptr.is_null() {
                return Err(JitError::ExecMem(format!(
                    "VirtualAlloc({len} bytes, RW) failed"
                )));
            }
            let ptr = ptr.cast::<u8>();
            // SAFETY: `ptr` owns `len` committed bytes and `code.len() <= len`.
            unsafe {
                std::ptr::copy_nonoverlapping(code.as_ptr(), ptr, code.len());
                let mut old = 0u32;
                let ok = VirtualProtect(ptr.cast::<c_void>(), len, PAGE_EXECUTE_READ, &mut old);
                if ok == 0 {
                    let _ = VirtualFree(ptr.cast::<c_void>(), 0, MEM_RELEASE);
                    return Err(JitError::ExecMem(format!(
                        "VirtualProtect({len} bytes, RX) failed"
                    )));
                }
                let _ = FlushInstructionCache(GetCurrentProcess(), ptr.cast::<c_void>(), len);
            }
            Ok(Self { ptr, len })
        }
    }

    /// Base address of the executable mapping.
    #[inline]
    pub fn as_ptr(&self) -> *const u8 {
        self.ptr
    }

    /// Mapping length in bytes.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Drop for ExecBuf {
    fn drop(&mut self) {
        if self.ptr.is_null() {
            return;
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            // SAFETY: `self.ptr`/`self.len` are exactly the values returned by
            // `mmap` for this allocation.
            unsafe {
                let _ = os::munmap(self.ptr.cast::<c_void>(), self.len);
            }
        }
        #[cfg(target_os = "windows")]
        {
            // SAFETY: as above for `VirtualAlloc`.
            unsafe {
                let _ = os::VirtualFree(self.ptr.cast::<c_void>(), 0, os::MEM_RELEASE);
            }
        }
        self.ptr = std::ptr::null_mut();
        self.len = 0;
    }
}

// ----------------------------------------------------------------------
// Unified calling convention
// ----------------------------------------------------------------------

/// Arguments passed in one register to the emitted code (`rdi`).
///
/// The JIT reads this structure with fixed offsets, so the layout is frozen by
/// `#[repr(C)]`. All pointers point at the *start of the current chunk*; the
/// kernel advances by `lane_width` lanes per block internally.
#[repr(C)]
pub struct JitCallArgs {
    /// `[n_vars]` real input plane pointers.
    pub vars: *const *const f64,
    /// `[n_vars]` imaginary input plane pointers (complex SoA only).
    pub vars_im: *const *const f64,
    /// `[n_outs]` real output plane pointers.
    pub outs: *const *mut f64,
    /// `[n_outs]` imaginary output plane pointers (complex SoA only).
    pub outs_im: *const *mut f64,
    /// Real params `[n_params]`, or interleaved `[re, im]` pairs when
    /// `params_complex != 0`.
    pub params: *const f64,
    /// f64 constant pool (currently unused: constants are materialized as
    /// immediates, but the field keeps the ABI extensible).
    pub consts: *const f64,
    /// Vector transcendentals and exact cold-path helpers.
    pub helpers: *const JitHelperTable,
    /// Number of full SIMD blocks to evaluate.
    pub n_blocks: usize,
    /// `0` = real params, `1` = interleaved complex params.
    pub params_complex: u32,
    /// Phase 7A transcendental constant pool (`[crate::jit_math]`), loaded once
    /// into `rbx` by the kernel prologue. Trailing so the offsets of every
    /// earlier field stay stable.
    pub math_consts: *const f64,
}

/// JIT entry point: one argument register, no return value.
pub type JitEntryFn = unsafe extern "sysv64" fn(*const JitCallArgs);

/// Four-lane real unary helper: `out[0..4] = f(in[0..4])`.
pub type UnaryHelper = unsafe extern "sysv64" fn(inp: *const f64, out: *mut f64);

/// Four-lane real binary helper: `out[0..4] = f(a[0..4], b[0..4])`.
pub type BinaryHelper = unsafe extern "sysv64" fn(a: *const f64, b: *const f64, out: *mut f64);

/// Four-lane complex unary helper with an opcode tag for the generic path.
pub type ComplexUnaryHelper = unsafe extern "sysv64" fn(
    op: u32,
    re: *const f64,
    im: *const f64,
    out_re: *mut f64,
    out_im: *mut f64,
);

/// Four-lane complex value helper (`re`, `im` in, `re`, `im` out).
pub type ComplexPairHelper =
    unsafe extern "sysv64" fn(re: *const f64, im: *const f64, out_re: *mut f64, out_im: *mut f64);

/// Four-lane complex binary helper with an opcode tag.
#[allow(clippy::type_complexity)]
pub type ComplexBinaryHelper = unsafe extern "sysv64" fn(
    op: u32,
    a_re: *const f64,
    a_im: *const f64,
    b_re: *const f64,
    b_im: *const f64,
    out_re: *mut f64,
    out_im: *mut f64,
);

/// Exact overflow/underflow-safe complex division over `lanes` points.
pub type CdivHelper = unsafe extern "sysv64" fn(
    a_re: *const f64,
    a_im: *const f64,
    b_re: *const f64,
    b_im: *const f64,
    out_re: *mut f64,
    out_im: *mut f64,
    lanes: usize,
);

/// All external functions the emitted code may call.
///
/// Function pointers are `extern "sysv64"`, matching the JIT's own convention
/// on every supported OS (including Windows).
#[repr(C)]
pub struct JitHelperTable {
    pub sin: UnaryHelper,
    pub cos: UnaryHelper,
    pub tan: UnaryHelper,
    pub cot: UnaryHelper,
    pub sec: UnaryHelper,
    pub csc: UnaryHelper,
    pub exp: UnaryHelper,
    pub log: UnaryHelper,
    pub sinh: UnaryHelper,
    pub cosh: UnaryHelper,
    pub tanh: UnaryHelper,
    pub asin: UnaryHelper,
    pub atan: UnaryHelper,
    pub powf: BinaryHelper,
    pub hypot2: BinaryHelper,
    pub logsumexp2: BinaryHelper,
    /// Fast complex `exp`/`sin`/`cos` (Phase 7A kernels) and exact `log`.
    pub complex_exp: ComplexPairHelper,
    pub complex_sin: ComplexPairHelper,
    pub complex_cos: ComplexPairHelper,
    pub complex_log: ComplexPairHelper,
    /// Generic lane-wise complex unary fallback (`op` is an [`Opcode`] tag).
    pub complex_unary: ComplexUnaryHelper,
    pub complex_binary: ComplexBinaryHelper,
    pub cdiv_cold: CdivHelper,
}
