//! N1 compatibility + env-grammar checks for the unified SIMD mode.

use zym_core::{configured_num_threads, SimdMode};

#[test]
fn from_env_dual_reads_canonical_then_legacy_names() {
    // This integration-test binary has a single test, so mutating the process
    // environment cannot race another test.
    for name in [
        "ZYM_AC_SIMD",
        "ZYM_DC_SIMD",
        "ZYM_TRANSIENT_SIMD",
        "ZYM_TRAN_SIMD",
        "ZYM_MNA_SIMD",
        "ZYM_MOD_MNA_SIMD",
    ] {
        std::env::remove_var(name);
    }

    // Unset: automatic selection.
    assert_eq!(
        SimdMode::from_env("ZYM_TRANSIENT_SIMD", Some("ZYM_TRAN_SIMD")),
        SimdMode::Auto
    );

    // Legacy-only fallback.
    std::env::set_var("ZYM_TRAN_SIMD", "scalar");
    assert_eq!(
        SimdMode::from_env("ZYM_TRANSIENT_SIMD", Some("ZYM_TRAN_SIMD")),
        SimdMode::Off
    );

    // Canonical wins over the legacy name.
    std::env::set_var("ZYM_TRANSIENT_SIMD", "avx2");
    assert_eq!(
        SimdMode::from_env("ZYM_TRANSIENT_SIMD", Some("ZYM_TRAN_SIMD")),
        SimdMode::Avx2
    );

    // Same dual-read contract for the modular MNA variable.
    std::env::set_var("ZYM_MOD_MNA_SIMD", "avx-512");
    assert_eq!(
        SimdMode::from_env("ZYM_MNA_SIMD", Some("ZYM_MOD_MNA_SIMD")),
        SimdMode::Avx512
    );
    std::env::set_var("ZYM_MNA_SIMD", "scalar");
    assert_eq!(
        SimdMode::from_env("ZYM_MNA_SIMD", Some("ZYM_MOD_MNA_SIMD")),
        SimdMode::Off
    );

    // `scalar`, `off`, `0` and every ISA spelling are accepted uniformly.
    assert_eq!(SimdMode::parse("scalar"), SimdMode::Off);
    assert_eq!(SimdMode::parse("OFF"), SimdMode::Off);
    assert_eq!(SimdMode::parse("0"), SimdMode::Off);
    assert_eq!(SimdMode::parse("AVX2"), SimdMode::Avx2);
    assert_eq!(SimdMode::parse("avx-512"), SimdMode::Avx512);
    assert_eq!(SimdMode::parse("AVX512"), SimdMode::Avx512);
    assert_eq!(SimdMode::parse(" auto "), SimdMode::Auto);
    assert_eq!(SimdMode::parse("nonsense"), SimdMode::Auto);

    // The shared thread-count helper is a stable positive width.
    let threads = configured_num_threads();
    assert!(threads >= 1);
    assert_eq!(threads, configured_num_threads());
}
