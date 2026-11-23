//! P2 benchmark: CPU vs GPU (or the CPU-emulated GPU fallback) for the
//! batched NTT, sparse polynomial multiplication, and 8-prime modular GEMM.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use zym_core::Nmod;
use zym_gpu::{
    batch_ntt, batched_matmul, batched_matmul_cpu, sparse_mul, sparse_mul_cpu, staging_floor,
    GpuContext, NttDirection,
};
use zym_poly::ctx::MPolyCtx;
use zym_poly::fft::ntt30::ntt_batch_forward;
use zym_poly::fft::primes::{NttPrime30, NTT_PRIMES_30_BATCH8};
use zym_poly::mpoly::NmodMPoly;
use zym_poly::mul::mul_johnson_nmod;
use zym_poly::Ordering as MonoOrder;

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

fn fmt(d: Duration) -> String {
    format!("{:>10.2}", d.as_secs_f64() * 1e3)
}

fn random_poly(ctx: &MPolyCtx, m: Nmod, terms: usize, max_exp: u64, seed: u64) -> NmodMPoly {
    let mut rng = Lcg::new(seed);
    let mut seen = HashSet::new();
    let mut p = NmodMPoly::new(ctx.clone(), m);
    while p.len() < terms {
        let vars: Vec<u64> = (0..ctx.nvars).map(|_| rng.below(max_exp + 1)).collect();
        let exp = ctx.pack(&vars);
        if !seen.insert(exp.clone()) {
            continue;
        }
        p.push_term(&exp, rng.below(m.n - 1) + 1);
    }
    p.normalize();
    p
}

fn main() {
    let ctx = GpuContext::new();
    println!("P2 backend={:?} adapter={:?}", ctx.backend, ctx.adapter);
    println!("{:<34} {:>12} {:>12}", "benchmark", "cpu ms", "gpu ms");

    // Batched NTT: 64 x 65536 points over p = 469762049.
    {
        let prime = NttPrime30::by_p(469_762_049).unwrap();
        let m = 64usize;
        let n = 65_536usize;
        let mut rng = Lcg::new(0x7070_4E55);
        let input: Vec<u32> = (0..m * n)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();
        let mut cpu = input.clone();
        let t = Instant::now();
        ntt_batch_forward(&mut cpu, m, n, prime);
        let cpu_dt = t.elapsed();
        let mut gpu = input.clone();
        let t = Instant::now();
        batch_ntt(&ctx, prime, m, n, NttDirection::Forward, &mut gpu).unwrap();
        let gpu_dt = t.elapsed();
        let mut gpu_warm_buf = input.clone();
        let t = Instant::now();
        batch_ntt(&ctx, prime, m, n, NttDirection::Forward, &mut gpu_warm_buf).unwrap();
        let gpu_warm = t.elapsed();
        assert_eq!(cpu, gpu);
        assert_eq!(gpu, gpu_warm_buf);
        let mut back = gpu.clone();
        let t = Instant::now();
        batch_ntt(&ctx, prime, m, n, NttDirection::Inverse, &mut back).unwrap();
        let gpu_inv = t.elapsed();
        assert_eq!(back, input);
        let mut back2 = gpu.clone();
        let t = Instant::now();
        batch_ntt(&ctx, prime, m, n, NttDirection::Inverse, &mut back2).unwrap();
        let gpu_inv_warm = t.elapsed();
        assert_eq!(back2, input);
        // H2D + D2H staging floor with the same pooled buffers: subtracting it
        // from the warm end-to-end time approximates the device-resident
        // compute cost and separates WGSL kernel time from WSL2 `dzn` transfer
        // latency.
        let bytes = m * n * 4;
        let t = Instant::now();
        staging_floor(&ctx, bytes).unwrap();
        let floor_dt = t.elapsed();
        let t = Instant::now();
        staging_floor(&ctx, bytes).unwrap();
        let floor_warm = t.elapsed();
        println!(
            "{:<34} {} {} (warm {}) (inverse {} / warm {})",
            "ntt_batch 64 x 65536",
            fmt(cpu_dt),
            fmt(gpu_dt),
            fmt(gpu_warm),
            fmt(gpu_inv),
            fmt(gpu_inv_warm)
        );
        println!(
            "{:<34} {:>12} {:>12} (warm {})",
            "staging_floor (H2D+D2H)",
            fmt(floor_dt),
            fmt(floor_warm),
            fmt(floor_warm)
        );
        let compute_only = gpu_warm.saturating_sub(floor_warm);
        println!(
            "{:<34} {:>12} {:>12}",
            "ntt_batch compute-only est.",
            fmt(compute_only),
            fmt(compute_only)
        );
    }

    // Sparse polynomial multiplication, 1000 x 1000 terms.
    {
        let prime = NttPrime30::by_p(469_762_049).unwrap();
        let m = Nmod::new(prime.p as u64);
        // 16-bit fields keep exponent sums below the guard bit for max_exp=200.
        let poly_ctx = MPolyCtx::with_bits(3, MonoOrder::DegRevLex, 16);
        let a = random_poly(&poly_ctx, m, 1000, 200, 11);
        let b = random_poly(&poly_ctx, m, 1000, 200, 22);
        let t = Instant::now();
        let cpu = mul_johnson_nmod(&a, &b);
        let cpu_dt = t.elapsed();
        let t = Instant::now();
        let gpu = sparse_mul(&ctx, &a, &b, prime).unwrap();
        let gpu_dt = t.elapsed();
        let t = Instant::now();
        let gpu_warm_res = sparse_mul(&ctx, &a, &b, prime).unwrap();
        let gpu_warm = t.elapsed();
        assert_eq!(cpu.len(), gpu.len());
        for i in 0..cpu.len() {
            assert_eq!(cpu.exps_of(i), gpu.exps_of(i));
            assert_eq!(cpu.coeffs[i], gpu.coeffs[i]);
            assert_eq!(gpu_warm_res.exps_of(i), gpu.exps_of(i));
            assert_eq!(gpu_warm_res.coeffs[i], gpu.coeffs[i]);
        }
        let _ = sparse_mul_cpu(&a, &b, prime).unwrap();
        println!(
            "{:<34} {} {} (warm {})",
            "sparse_mul 1000 x 1000",
            fmt(cpu_dt),
            fmt(gpu_dt),
            fmt(gpu_warm)
        );
    }

    // Batched 8 x 256 x 256 modular GEMM.
    {
        let primes = &NTT_PRIMES_30_BATCH8;
        let np = primes.len();
        let dim = 256usize;
        let mut rng = Lcg::new(0x6E4D_8);
        let mut a = Vec::with_capacity(np * dim * dim);
        let mut b = Vec::with_capacity(np * dim * dim);
        for prime in primes {
            a.extend((0..dim * dim).map(|_| rng.below(prime.p as u64) as u32));
            b.extend((0..dim * dim).map(|_| rng.below(prime.p as u64) as u32));
        }
        let t = Instant::now();
        let cpu = batched_matmul_cpu(primes, &a, &b, dim, dim, dim).unwrap();
        let cpu_dt = t.elapsed();
        let t = Instant::now();
        let gpu = batched_matmul(&ctx, primes, &a, &b, dim, dim, dim).unwrap();
        let gpu_dt = t.elapsed();
        let t = Instant::now();
        let gpu_warm_res = batched_matmul(&ctx, primes, &a, &b, dim, dim, dim).unwrap();
        let gpu_warm = t.elapsed();
        assert_eq!(cpu, gpu);
        assert_eq!(cpu, gpu_warm_res);
        println!(
            "{:<34} {} {} (warm {})",
            "gemm 8 x 256 x 256 x 256",
            fmt(cpu_dt),
            fmt(gpu_dt),
            fmt(gpu_warm)
        );
    }
}
