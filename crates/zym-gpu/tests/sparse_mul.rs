//! GPU sparse polynomial multiplication against CPU Johnson heap multiplication.

use std::collections::HashSet;

use zym_core::Nmod;
use zym_gpu::{sparse_mul, sparse_mul_gpu, GpuContext};
use zym_poly::ctx::MPolyCtx;
use zym_poly::fft::primes::NttPrime30;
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

#[test]
fn gpu_sparse_mul_matches_johnson() {
    let ctx = GpuContext::new();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let m = Nmod::new(prime.p as u64);
    let poly_ctx = MPolyCtx::with_bits(3, MonoOrder::DegRevLex, 8);
    for seed in 0..6u64 {
        let a = random_poly(&poly_ctx, m, 20, 9, 10 + seed);
        let b = random_poly(&poly_ctx, m, 17, 9, 50 + seed);
        let gpu = if ctx.is_gpu() {
            sparse_mul_gpu(&ctx, &a, &b, prime).unwrap()
        } else {
            sparse_mul(&ctx, &a, &b, prime).unwrap()
        };
        let cpu = mul_johnson_nmod(&a, &b);
        assert_eq!(gpu.len(), cpu.len(), "seed {seed} term count");
        for i in 0..gpu.len() {
            assert_eq!(gpu.exps_of(i), cpu.exps_of(i), "seed {seed} exps {i}");
            assert_eq!(gpu.coeffs[i], cpu.coeffs[i], "seed {seed} coeff {i}");
        }
    }
}

#[test]
fn mul_with_backend_routes_large_sparse_products() {
    let ctx = GpuContext::new();
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let m = Nmod::new(prime.p as u64);
    let poly_ctx = MPolyCtx::with_bits(3, MonoOrder::DegRevLex, 8);

    // Large and genuinely sparse: the output volume far exceeds the pair
    // count, so `mul_with_backend` dispatches to the GPU pipeline on a live
    // adapter and falls back to the CPU router otherwise.
    let a = random_poly(&poly_ctx, m, 130, 40, 0xBEEF);
    let b = random_poly(&poly_ctx, m, 120, 40, 0xCAFE);
    let routed = a.mul_with_backend(&b, &ctx);
    let expected = mul_johnson_nmod(&a, &b);
    assert_eq!(routed.len(), expected.len(), "routed term count");
    for i in 0..routed.len() {
        assert_eq!(routed.exps_of(i), expected.exps_of(i), "exps {i}");
        assert_eq!(routed.coeffs[i], expected.coeffs[i], "coeff {i}");
    }

    // Small inputs never reach an external backend.
    let small_a = random_poly(&poly_ctx, m, 8, 5, 1);
    let small_b = random_poly(&poly_ctx, m, 7, 5, 2);
    let routed = small_a.mul_with_backend(&small_b, &ctx);
    let expected = zym_poly::mul::mul_nmod(&small_a, &small_b);
    for i in 0..routed.len() {
        assert_eq!(routed.exps_of(i), expected.exps_of(i));
        assert_eq!(routed.coeffs[i], expected.coeffs[i]);
    }
}
