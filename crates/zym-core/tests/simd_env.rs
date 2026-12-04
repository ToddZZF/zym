//! Environment-grammar checks for the unified SIMD mode.

use zym_core::{configured_num_threads, SimdMode};

#[test]
fn from_env_reads_one_canonical_variable_per_knob() {
    // This integration-test binary has a single test, so mutating the process
    // environment cannot race another test.
    for name in [
        "ZYM_AC_SIMD",
        "ZYM_DC_SIMD",
        "ZYM_TRANSIENT_SIMD",
        "ZYM_MNA_SIMD",
    ] {
        std::env::remove_var(name);
    }

    // Unset: automatic selection.
    assert_eq!(SimdMode::from_env("ZYM_TRANSIENT_SIMD"), SimdMode::Auto);
    assert_eq!(SimdMode::from_env("ZYM_MNA_SIMD"), SimdMode::Auto);

    // Each knob is read independently from its own canonical variable.
    std::env::set_var("ZYM_TRANSIENT_SIMD", "avx2");
    assert_eq!(SimdMode::from_env("ZYM_TRANSIENT_SIMD"), SimdMode::Avx2);
    assert_eq!(SimdMode::from_env("ZYM_MNA_SIMD"), SimdMode::Auto);

    std::env::set_var("ZYM_MNA_SIMD", "avx-512");
    assert_eq!(SimdMode::from_env("ZYM_MNA_SIMD"), SimdMode::Avx512);

    std::env::set_var("ZYM_MNA_SIMD", "scalar");
    assert_eq!(SimdMode::from_env("ZYM_MNA_SIMD"), SimdMode::Off);

    std::env::set_var("ZYM_AC_SIMD", "off");
    assert_eq!(SimdMode::from_env("ZYM_AC_SIMD"), SimdMode::Off);
    std::env::set_var("ZYM_DC_SIMD", "avx512");
    assert_eq!(SimdMode::from_env("ZYM_DC_SIMD"), SimdMode::Avx512);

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
