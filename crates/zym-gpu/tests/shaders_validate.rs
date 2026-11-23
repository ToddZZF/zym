//! Validates every WGSL shader with naga, even in headless CI where no GPU
//! adapter exists.

use zym_gpu::{FP30_ARITH_WGSL, NMOD_GEMM_WGSL, POLY_MUL_WGSL, STOCKHAM_NTT_SRC};

fn validate(name: &str, source: &str) {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{name}: WGSL parse failed: {e:?}"));
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: WGSL validation failed: {e:?}"));
}

#[test]
fn all_shaders_parse_and_validate() {
    validate("fp30_arith.wgsl", FP30_ARITH_WGSL);
    validate("stockham_ntt.wgsl", STOCKHAM_NTT_SRC);
    validate("poly_mul_radix.wgsl", POLY_MUL_WGSL);
    validate("nmod_gemm.wgsl", NMOD_GEMM_WGSL);
}
