//! Bit-exact batched NTT equivalence: GPU pipeline (or CPU emulation) against
//! the CPU reference in `zym_poly::fft::ntt30`.

use zym_gpu::{ntt_batch, ntt_batch_gpu, ntt_four_step_batch_gpu, GpuContext, NttDirection};
use zym_poly::fft::ntt30::ntt_batch_forward;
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
fn batched_ntt_is_bit_exact_with_cpu_reference() {
    let ctx = GpuContext::new();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let mut rng = Lcg::new(0x4E54_5445_5354_0001);
    for &m in &[1usize, 16, 64] {
        for &n in &[256usize, 1024, 65_536] {
            let input: Vec<u32> = (0..m * n)
                .map(|_| rng.below(prime.p as u64) as u32)
                .collect();

            let mut reference = input.clone();
            ntt_batch_forward(&mut reference, m, n, prime);

            let mut gpu = input.clone();
            if ctx.is_gpu() {
                ntt_batch_gpu(&ctx, prime, m, n, NttDirection::Forward, &mut gpu).unwrap();
            } else {
                ntt_batch(&ctx, prime, m, n, NttDirection::Forward, &mut gpu).unwrap();
            }
            assert_eq!(gpu, reference, "forward m={m} n={n}");

            if ctx.is_gpu() {
                ntt_batch_gpu(&ctx, prime, m, n, NttDirection::Inverse, &mut gpu).unwrap();
            } else {
                ntt_batch(&ctx, prime, m, n, NttDirection::Inverse, &mut gpu).unwrap();
            }
            assert_eq!(gpu, input, "inverse m={m} n={n}");
        }
    }
}

#[test]
fn cpu_emulated_ntt_is_bit_exact() {
    let ctx = GpuContext::cpu();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let mut rng = Lcg::new(0xC0DE_0001);
    for &(m, n) in &[(3usize, 256usize), (16, 1024)] {
        let input: Vec<u32> = (0..m * n)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();
        let mut reference = input.clone();
        ntt_batch_forward(&mut reference, m, n, prime);
        let mut cpu = input.clone();
        ntt_batch(&ctx, prime, m, n, NttDirection::Forward, &mut cpu).unwrap();
        assert_eq!(cpu, reference, "CPU emulated forward m={m} n={n}");
        ntt_batch(&ctx, prime, m, n, NttDirection::Inverse, &mut cpu).unwrap();
        assert_eq!(cpu, input, "CPU emulated inverse m={m} n={n}");
    }
}

#[test]
fn fourier_ntt30_reference_matches_gpu_arithmetic() {
    use zym_core::coeff::fp30::fourier_reduction;
    use zym_poly::fft::ntt30::{
        from_fourier, mont_mul, ntt_batch_forward_fourier, ntt_batch_inverse_fourier, to_fourier,
    };

    let ctx = GpuContext::new();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let mut rng = Lcg::new(0xF0A1_2E03_0000_0001);

    // The CPU Montgomery product and the fp30/WGSL reduction must agree
    // residue-for-residue.
    for _ in 0..10_000 {
        let a = rng.below(prime.p as u64) as u32;
        let b = rng.below(prime.p as u64) as u32;
        assert_eq!(
            mont_mul(a, b, prime),
            fourier_reduction(a, b, &prime.fp),
            "Montgomery product mismatch"
        );
    }

    for &(m, n) in &[(1usize, 256usize), (4, 1024), (7, 65_536)] {
        let input: Vec<u32> = (0..m * n)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();

        let mut gpu_forward = input.clone();
        if ctx.is_gpu() {
            ntt_batch_gpu(&ctx, prime, m, n, NttDirection::Forward, &mut gpu_forward).unwrap();
        } else {
            ntt_batch(&ctx, prime, m, n, NttDirection::Forward, &mut gpu_forward).unwrap();
        }
        let mut cpu_fourier = input.clone();
        ntt_batch_forward_fourier(&mut cpu_fourier, m, n, prime);
        for row in cpu_fourier.chunks_mut(n) {
            from_fourier(row, prime);
        }
        assert_eq!(gpu_forward, cpu_fourier, "forward m={m} n={n}");

        let mut gpu_inverse = input.clone();
        if ctx.is_gpu() {
            ntt_batch_gpu(&ctx, prime, m, n, NttDirection::Inverse, &mut gpu_inverse).unwrap();
        } else {
            ntt_batch(&ctx, prime, m, n, NttDirection::Inverse, &mut gpu_inverse).unwrap();
        }
        let mut cpu_inverse = input.clone();
        for row in cpu_inverse.chunks_mut(n) {
            to_fourier(row, prime);
        }
        ntt_batch_inverse_fourier(&mut cpu_inverse, m, n, prime);
        assert_eq!(gpu_inverse, cpu_inverse, "inverse m={m} n={n}");
    }
}

/// Differential test for the four-step (Bailey) plan: it must produce exactly
/// the same residues as the DIT plan and the CPU reference. The plan is
/// disabled by default (`FOUR_STEP_ENABLED = false`) because it measured
/// slower on the WSL2 `dzn` host, so this test forces it through the dedicated
/// entry point.
#[test]
fn four_step_ntt_is_bit_exact_with_cpu_reference() {
    let ctx = GpuContext::new();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let mut rng = Lcg::new(0xF0_1234_5678);
    for &(m, n) in &[(1usize, 16_384usize), (2, 65_536)] {
        let input: Vec<u32> = (0..m * n)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();
        let mut reference = input.clone();
        ntt_batch_forward(&mut reference, m, n, prime);

        if ctx.is_gpu() {
            let mut fwd = input.clone();
            ntt_four_step_batch_gpu(&ctx, prime, m, n, NttDirection::Forward, &mut fwd)
                .expect("four-step forward");
            assert_eq!(fwd, reference, "four-step forward m={m} n={n}");

            let mut back = fwd.clone();
            ntt_four_step_batch_gpu(&ctx, prime, m, n, NttDirection::Inverse, &mut back)
                .expect("four-step inverse");
            assert_eq!(back, input, "four-step inverse m={m} n={n}");

            let mut dit = input.clone();
            ntt_batch_gpu(&ctx, prime, m, n, NttDirection::Forward, &mut dit).unwrap();
            assert_eq!(fwd, dit, "four-step vs DIT m={m} n={n}");
        }
    }
}
