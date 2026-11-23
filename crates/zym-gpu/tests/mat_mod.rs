//! Batched modular GEMM and resident LU against independent CPU references.

use zym_gpu::{
    batched_lu, batched_lu_cpu, batched_lu_gpu, batched_matmul_cpu, batched_matmul_gpu, GpuContext,
};
use zym_poly::fft::primes::{NttPrime30, NTT_PRIMES_30_BATCH8};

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

fn naive_matmul(a: &[u32], b: &[u32], p: u32, m: usize, k: usize, n: usize) -> Vec<u32> {
    let mut out = vec![0u32; m * n];
    for i in 0..m {
        for j in 0..n {
            let mut acc: u64 = 0;
            for t in 0..k {
                acc += (a[i * k + t] as u64) * (b[t * n + j] as u64);
            }
            out[i * n + j] = (acc % p as u64) as u32;
        }
    }
    out
}

#[test]
fn batched_gemm_matches_naive() {
    let ctx = GpuContext::new();
    let primes = &NTT_PRIMES_30_BATCH8;
    let (m, k, n) = (12usize, 10usize, 9usize);
    let mut rng = Lcg::new(0x6E4D_0001);
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut expected = Vec::new();
    for prime in primes {
        let av: Vec<u32> = (0..m * k)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();
        let bv: Vec<u32> = (0..k * n)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();
        expected.extend(naive_matmul(&av, &bv, prime.p, m, k, n));
        a.extend(av);
        b.extend(bv);
    }
    let got = if ctx.is_gpu() {
        batched_matmul_gpu(&ctx, primes, &a, &b, m, k, n).unwrap()
    } else {
        batched_matmul_cpu(primes, &a, &b, m, k, n).unwrap()
    };
    assert_eq!(got.len(), expected.len());
    for i in 0..got.len() {
        if got[i] != expected[i] {
            panic!(
                "gemm mismatch at flat {i} (prime {}, row {}, col {}): got {} expected {}",
                i / (m * n),
                (i % (m * n)) / n,
                i % n,
                got[i],
                expected[i]
            );
        }
    }
}

fn lu_matrix(rng: &mut Lcg, p: u32, n: usize) -> (Vec<u32>, u32) {
    let mut l = vec![0u64; n * n];
    let mut u = vec![0u64; n * n];
    for i in 0..n {
        l[i * n + i] = 1;
        for j in 0..i {
            l[i * n + j] = rng.below(p as u64) as u64;
        }
        u[i * n + i] = rng.below(p as u64 - 1) + 1;
        for j in (i + 1)..n {
            u[i * n + j] = rng.below(p as u64) as u64;
        }
    }
    let mut a = vec![0u32; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut acc = 0u64;
            for k in 0..n {
                acc = (acc + l[i * n + k] * u[k * n + j]) % p as u64;
            }
            a[i * n + j] = acc as u32;
        }
    }
    let det = (0..n).fold(1u64, |acc, i| acc * u[i * n + i] % p as u64) as u32;
    (a, det)
}

#[test]
fn batched_resident_lu_matches_determinants() {
    let ctx = GpuContext::new();
    let primes = &NTT_PRIMES_30_BATCH8;
    let n = 5usize;
    let mut rng = Lcg::new(0x1041_0001);
    let mut matrix = Vec::new();
    let mut expected_dets = Vec::new();
    for prime in primes {
        let (a, det) = lu_matrix(&mut rng, prime.p, n);
        matrix.extend(a);
        expected_dets.push(det);
    }
    let cpu = batched_lu_cpu(primes, &matrix, n).unwrap();
    assert_eq!(cpu.determinants, expected_dets);
    for result in [&cpu] {
        for (pi, _) in primes.iter().enumerate() {
            let base = pi * n * n;
            for r in 0..n {
                assert_eq!(result.reduced[base + r * n + r], 1);
                for c in 0..r {
                    assert_eq!(result.reduced[base + r * n + c], 0);
                }
            }
        }
    }
    if ctx.is_gpu() {
        let gpu = batched_lu_gpu(&ctx, primes, &matrix, n).unwrap();
        assert_eq!(gpu.determinants, expected_dets);
        assert_eq!(gpu.reduced, cpu.reduced);
        assert_eq!(gpu.pivots, cpu.pivots);
    } else {
        let _ = batched_lu(&ctx, primes, &matrix, n).unwrap();
    }
}

#[test]
fn prime_batch_is_eight_distinct_primes() {
    let mut ps: Vec<u32> = NTT_PRIMES_30_BATCH8.iter().map(|p| p.p).collect();
    ps.sort_unstable();
    ps.dedup();
    assert_eq!(ps.len(), 8);
    for p in NTT_PRIMES_30_BATCH8.iter() {
        assert_eq!(p.fp.p, p.p);
        assert!(NttPrime30::by_p(p.p).is_some() || p.p == 985_661_441 || p.p == 943_718_401);
    }
}

fn gpu_lu_if_available(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    matrix: &[u32],
    n: usize,
) -> Option<zym_gpu::LuResult> {
    match batched_lu_gpu(ctx, primes, matrix, n) {
        Ok(result) => Some(result),
        Err(zym_gpu::GpuError::Unavailable) if !ctx.is_gpu() => None,
        Err(err) => panic!("GPU LU pipeline failed: {err:?}"),
    }
}

#[test]
fn resident_lu_row_swap_matches_cpu_determinant() {
    let ctx = GpuContext::new();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let n = 3usize;
    // A[0,0] == 0 forces a row swap; det = -1 = p - 1.
    let matrix: Vec<u32> = vec![0, 1, 0, 1, 0, 0, 0, 0, 1];
    let cpu = batched_lu_cpu(&[*prime], &matrix, n).unwrap();
    assert_eq!(cpu.determinants, vec![prime.p - 1]);
    assert_eq!(cpu.pivots, vec![vec![1, 1, 2]]);

    if let Some(gpu) = gpu_lu_if_available(&ctx, &[*prime], &matrix, n) {
        assert_eq!(gpu.determinants, cpu.determinants, "det with row swap");
        assert_eq!(gpu.pivots, cpu.pivots, "pivot rows with row swap");
        assert_eq!(gpu.reduced, cpu.reduced, "reduced form with row swap");
    }
}

#[test]
fn resident_lu_singular_matrix_matches_cpu_error() {
    let ctx = GpuContext::new();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let n = 3usize;
    // Row 1 = 2 * row 0, so the matrix is rank deficient.
    let matrix: Vec<u32> = vec![1, 2, 3, 2, 4, 6, 0, 1, 1];
    let cpu_err = batched_lu_cpu(&[*prime], &matrix, n).unwrap_err();
    let zym_gpu::GpuError::SingularMatrix {
        prime: cpu_prime,
        column: cpu_column,
    } = cpu_err
    else {
        panic!("CPU LU must report SingularMatrix, got {cpu_err:?}");
    };

    match batched_lu_gpu(&ctx, &[*prime], &matrix, n) {
        Ok(result) => panic!("GPU LU must report SingularMatrix, got {result:?}"),
        Err(zym_gpu::GpuError::SingularMatrix { prime: p, column }) => {
            assert_eq!((p, column), (cpu_prime, cpu_column));
        }
        Err(zym_gpu::GpuError::Unavailable) => {
            assert!(
                !ctx.is_gpu(),
                "unexpected Unavailable on a live GPU adapter"
            );
        }
        Err(err) => panic!("unexpected GPU LU error: {err:?}"),
    }
}
