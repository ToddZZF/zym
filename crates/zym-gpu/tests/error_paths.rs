//! Error-path and degenerate-shape tests for the GPU facade. The CPU emulation
//! makes every validation branch reachable without a hardware adapter, which
//! is exactly the role `GpuContext::cpu()` was designed for.

use zym_core::Nmod;
use zym_gpu::{
    batch_convolution, batch_convolution_gpu, batch_ntt, batch_ntt_gpu, batched_lu, batched_matmul,
    GpuContext, GpuError, NttDirection,
};
use zym_poly::fft::primes::NttPrime30;
use zym_poly::mpoly::NmodMPoly;
use zym_poly::{MPolyCtx, Ordering};

fn prime() -> &'static NttPrime30 {
    NttPrime30::by_p(998_244_353).expect("built-in prime")
}

#[test]
fn batch_ntt_validates_length_and_shape() {
    let ctx = GpuContext::cpu();
    let p = prime();
    // Empty transform is a no-op, not an error.
    batch_ntt(&ctx, p, 0, 0, NttDirection::Forward, &mut []).unwrap();
    batch_ntt(&ctx, p, 0, 16, NttDirection::Forward, &mut []).unwrap();
    // Length must equal m * n.
    let mut data = vec![0u32; 7];
    assert_eq!(
        batch_ntt(&ctx, p, 2, 4, NttDirection::Forward, &mut data),
        Err(GpuError::LengthMismatch {
            expected: 8,
            got: 7
        })
    );
    // Transform length must be a power of two.
    let mut data = vec![0u32; 3];
    assert_eq!(
        batch_ntt(&ctx, p, 1, 3, NttDirection::Forward, &mut data),
        Err(GpuError::NonPowerOfTwo(3))
    );
    // And must fit the prime's 2-adic capacity. 1_004_535_809 has max_log 21.
    let small = NttPrime30::by_p(1_004_535_809).unwrap();
    let mut too_long = vec![0u32; 1 << 22];
    assert_eq!(
        batch_ntt(
            &ctx,
            small,
            1,
            1 << 22,
            NttDirection::Forward,
            &mut too_long
        ),
        Err(GpuError::TransformTooLarge {
            n: 1 << 22,
            max: 1 << 21
        })
    );
    // Without a device the GPU-only entry point reports Unavailable.
    let mut ok = vec![0u32; 8];
    assert_eq!(
        batch_ntt_gpu(&ctx, p, 1, 8, NttDirection::Forward, &mut ok),
        Err(GpuError::Unavailable)
    );
}

#[test]
fn batch_convolution_validates_both_operands() {
    let ctx = GpuContext::cpu();
    let p = prime();
    assert_eq!(
        batch_convolution(&ctx, p, 1, 4, &[1, 2, 3], &[1, 2, 3, 4]),
        Err(GpuError::LengthMismatch {
            expected: 4,
            got: 3
        })
    );
    assert_eq!(
        batch_convolution(&ctx, p, 1, 4, &[1, 2, 3, 4], &[1, 2, 3]),
        Err(GpuError::LengthMismatch {
            expected: 4,
            got: 3
        })
    );
    assert_eq!(
        batch_convolution(&ctx, p, 1, 3, &[1, 2, 3], &[1, 2, 3]),
        Err(GpuError::NonPowerOfTwo(3))
    );
    let mut empty = batch_convolution(&ctx, p, 0, 0, &[], &[]).unwrap();
    assert!(empty.is_empty());
    empty = batch_convolution(&ctx, p, 0, 8, &[], &[]).unwrap();
    assert!(empty.is_empty());
    // GPU-only entry: no device.
    assert_eq!(
        batch_convolution_gpu(&ctx, p, 1, 4, &[1, 2, 3, 4], &[1, 2, 3, 4]),
        Err(GpuError::Unavailable)
    );
    // The facade still produces a correct cyclic convolution through the CPU.
    let out = batch_convolution(&ctx, p, 1, 4, &[1, 2, 3, 4], &[0, 1, 0, 0]).unwrap();
    assert_eq!(out, vec![4, 1, 2, 3]);
}

#[test]
fn sparse_mul_rejects_mismatched_contexts_and_supports_multiword_exponents() {
    let ctx = GpuContext::cpu();
    let p = prime();
    let m = Nmod::new(p.p as u64);
    let c2 = MPolyCtx::new(2, Ordering::DegRevLex);
    let c3 = MPolyCtx::new(3, Ordering::DegRevLex);
    let mut a = NmodMPoly::new(c2.clone(), m);
    a.push_term(&c2.pack(&[1, 0]), 1);
    let mut b = NmodMPoly::new(c3.clone(), m);
    b.push_term(&c3.pack(&[1, 0, 0]), 1);
    assert!(matches!(
        zym_gpu::sparse_mul(&ctx, &a, &b, p),
        Err(GpuError::LengthMismatch {
            expected: 2,
            got: 3
        })
    ));

    // 20 variables at the minimum 8-bit width pack into three words; the CPU
    // emulation must still multiply them correctly (the GPU kernel would
    // reject them with TooManyExponentWords).
    let wide = MPolyCtx::with_bits(20, Ordering::DegRevLex, 8);
    assert_eq!(wide.words_per_exp, 3);
    let mut wa = NmodMPoly::new(wide.clone(), m);
    wa.push_term(
        &wide.pack(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        2,
    );
    let mut wb = NmodMPoly::new(wide.clone(), m);
    wb.push_term(
        &wide.pack(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]),
        5,
    );
    let prod = zym_gpu::sparse_mul_cpu(&wa, &wb, p).expect("CPU path supports three words");
    assert_eq!(prod.len(), 1);
    assert_eq!(prod.coeffs[0], 10);
    let exps = prod.ctx.unpack_vec(prod.exps_of(0));
    assert_eq!(exps[0], 1);
    assert_eq!(exps[19], 2);
    assert!(exps[1..19].iter().all(|&e| e == 0));
}

#[test]
fn batched_linalg_validates_dimensions() {
    let ctx = GpuContext::cpu();
    let p = prime();
    let primes = [*p];
    // GEMM: wrong operand lengths are reported, not indexed out of bounds.
    assert_eq!(
        batched_matmul(&ctx, &primes, &[1, 2, 3], &[1, 2, 3], 2, 2, 2),
        Err(GpuError::LengthMismatch {
            expected: 8,
            got: 6,
        })
    );
    // LU: length must be num_primes * n * n.
    assert_eq!(
        batched_lu(&ctx, &primes, &[1, 2, 3], 2),
        Err(GpuError::LengthMismatch {
            expected: 4,
            got: 3
        })
    );
    // n = 0: empty elimination, determinant one.
    let out = batched_lu(&ctx, &primes, &[], 0).expect("0x0 LU");
    assert_eq!(out.determinants, vec![1]);
    assert!(out.pivots[0].is_empty());
    assert!(out.reduced.is_empty());
    // Singular input is a mathematical result, not a backend failure.
    let singular = [1u32, 2, 2, 4];
    match batched_lu(&ctx, &primes, &singular, 2) {
        Err(GpuError::SingularMatrix { prime: 0, .. }) => {}
        other => panic!("expected SingularMatrix, got {other:?}"),
    }
}

#[test]
fn gpu_error_display_covers_every_variant() {
    let variants = [
        GpuError::Unavailable,
        GpuError::EmptyInput,
        GpuError::LengthMismatch {
            expected: 2,
            got: 1,
        },
        GpuError::NonPowerOfTwo(3),
        GpuError::TransformTooLarge { n: 8, max: 4 },
        GpuError::UnsupportedPrime(12345),
        GpuError::TooManyExponentWords(3),
        GpuError::SingularMatrix {
            prime: 1,
            column: 2,
        },
        GpuError::Backend("driver lost".into()),
    ];
    for e in variants {
        let s = e.to_string();
        assert!(!s.is_empty(), "Display must not be empty for {e:?}");
    }
}
