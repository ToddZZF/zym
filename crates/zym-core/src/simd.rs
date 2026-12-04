//! Shared SIMD backend selection.
//!
//! The AC, nonlinear DC/transient and modular-MNA engines all expose the same
//! diagnostic override grammar (`off`, `scalar`, `avx2`, `avx512`, `auto`).
//! [`SimdMode`] is the single canonical enum; the historical per-module names
//! (`AcSimdMode`, `DcSimdMode`, `ModMnaSimdMode`) are deprecated type aliases
//! kept for source compatibility.

/// Diagnostic SIMD backend selection.
///
/// `Auto` (the default) selects AVX-512 when the CPU exposes it, then AVX2
/// with FMA, and otherwise the portable scalar path. Explicit `Avx2`/`Avx512`
/// requests fall back to scalar when the CPU cannot run them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SimdMode {
    /// Runtime ISA detection.
    #[default]
    Auto,
    /// Portable scalar path (also the `off`/`0`/`scalar` environment value).
    Off,
    /// AVX2 + FMA.
    Avx2,
    /// AVX-512F + AVX-512DQ + FMA.
    Avx512,
}

impl SimdMode {
    /// Parses the unified override grammar.
    ///
    /// Reads `primary` first and falls back to `legacy` when the canonical
    /// variable is unset. Values are case-insensitive: `auto`, `off`, `0`,
    /// `scalar`, `avx2`, `avx512` and `avx-512`; anything unrecognised (and an
    /// unset variable) selects [`SimdMode::Auto`].
    pub fn from_env(primary: &str, legacy: Option<&str>) -> Self {
        let value = match std::env::var(primary) {
            Ok(value) => value,
            Err(_) => match legacy {
                Some(legacy) => std::env::var(legacy).unwrap_or_default(),
                None => String::new(),
            },
        };
        Self::parse(&value)
    }

    /// Parses one override value (case-insensitive, surrounding whitespace
    /// ignored).
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "off" | "0" | "scalar" => Self::Off,
            "avx2" => Self::Avx2,
            "avx512" | "avx-512" => Self::Avx512,
            _ => Self::Auto,
        }
    }

    /// Whether the requested backend can execute on this CPU.
    ///
    /// `Auto` and `Off` always execute (the scalar fallback is portable).
    pub fn is_available(self) -> bool {
        match self {
            Self::Auto | Self::Off => true,
            #[cfg(target_arch = "x86_64")]
            Self::Avx2 => {
                std::arch::is_x86_feature_detected!("avx2")
                    && std::arch::is_x86_feature_detected!("fma")
            }
            #[cfg(target_arch = "x86_64")]
            Self::Avx512 => {
                std::arch::is_x86_feature_detected!("avx512f")
                    && std::arch::is_x86_feature_detected!("avx512dq")
                    && std::arch::is_x86_feature_detected!("fma")
            }
            #[cfg(not(target_arch = "x86_64"))]
            Self::Avx2 | Self::Avx512 => false,
        }
    }

    /// Lockstep lanes for the nonlinear DC/transient engines (`1`, `4` or `8`).
    ///
    /// `Auto` reports the host's preferred width; subsystem-specific
    /// environment overrides are applied by the owning engine.
    pub fn width(self) -> usize {
        match self {
            Self::Off => 1,
            Self::Avx2 => 4,
            Self::Avx512 => 8,
            Self::Auto => {
                #[cfg(target_arch = "x86_64")]
                {
                    if std::arch::is_x86_feature_detected!("avx512f")
                        && std::arch::is_x86_feature_detected!("avx512dq")
                        && std::arch::is_x86_feature_detected!("fma")
                    {
                        return 8;
                    }
                    if std::arch::is_x86_feature_detected!("avx2")
                        && std::arch::is_x86_feature_detected!("fma")
                    {
                        return 4;
                    }
                }
                1
            }
        }
    }
}
