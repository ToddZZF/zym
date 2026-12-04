//! Single-encoder GPU convolution versus the CPU cyclic-convolution reference.

use zym_gpu::{
    convolution_batch, convolution_batch_cpu, convolution_batch_gpu, transpose_16x16, GpuContext,
};
use zym_poly::fft::primes::NttPrime30;

struct Lcg(u64);
impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 32) % n
    }
}

#[test]
fn single_encoder_convolution_matches_cpu() {
    let ctx = GpuContext::new();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let mut rng = Lcg::new(0xC0_11_5E_00_01);
    // 4096 and 65536 exercise the outer DIT stage above the 2048-point fused
    // inner transform.
    for &(m, n) in &[(1usize, 256usize), (2, 4096), (1, 65_536), (3, 8192)] {
        let a: Vec<u32> = (0..m * n)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();
        let b: Vec<u32> = (0..m * n)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();
        let expected = convolution_batch_cpu(prime, m, n, &a, &b);
        let got = if ctx.is_gpu() {
            convolution_batch_gpu(&ctx, prime, m, n, &a, &b).unwrap()
        } else {
            convolution_batch(&ctx, prime, m, n, &a, &b).unwrap()
        };
        assert_eq!(got, expected, "convolution m={m} n={n}");
    }
}

#[test]
fn convolution_facade_cpu_fallback_is_exact() {
    let ctx = GpuContext::cpu();
    let prime = NttPrime30::by_p(998_244_353).unwrap();
    let n = 2048usize;
    let mut a = vec![0u32; n];
    let mut b = vec![0u32; n];
    a[0] = 5;
    a[3] = 7;
    b[0] = 11;
    b[1] = 13;
    let expected = convolution_batch_cpu(prime, 1, n, &a, &b);
    let got = convolution_batch(&ctx, prime, 1, n, &a, &b).unwrap();
    assert_eq!(got, expected);
    assert_eq!(got[0], 55);
    assert_eq!(got[1], 65);
    assert_eq!(got[3], 77);
    assert_eq!(got[4], 91);
}

#[test]
fn transpose_16x16_matches_cpu() {
    let ctx = GpuContext::new();
    for &(rows, cols) in &[
        (16usize, 16usize),
        (16, 32),
        (32, 16),
        (37, 23),
        (1, 17),
        (17, 1),
        (70, 40),
    ] {
        let data: Vec<u32> = (0..rows * cols).map(|i| i as u32 * 3 + 1).collect();
        let mut expected = vec![0u32; rows * cols];
        for r in 0..rows {
            for c in 0..cols {
                expected[c * rows + r] = data[r * cols + c];
            }
        }
        let got = transpose_16x16(&ctx, rows, cols, &data).unwrap();
        assert_eq!(got, expected, "transpose rows={rows} cols={cols}");
    }
}
