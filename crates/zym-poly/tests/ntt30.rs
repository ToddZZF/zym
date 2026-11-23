//! CPU NTT, Stockham/radix-4 equivalence, and convolution tests.

use zym_core::Nmod;
use zym_poly::ctx::MPolyCtx;
use zym_poly::fft::ntt30::*;
use zym_poly::fft::primes::*;
use zym_poly::mpoly::{MPoly, NmodMPoly};
use zym_poly::mul::mul_naive_nmod;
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
        // Use high bits: the low bits of an LCG have a short period, which is
        // pathological for power-of-two moduli.
        (self.next() >> 32) % n
    }
}

#[test]
fn prime_tables_are_valid() {
    for prime in NTT_PRIMES_30.iter() {
        assert!(is_prime_u64(prime.p as u64), "p={} not prime", prime.p);
        let p = prime.p as u64;
        assert_eq!((p - 1).trailing_zeros(), prime.max_log);
        assert_eq!((p - 1) >> prime.max_log, prime.odd_part as u64);
        for &q in prime.odd_factors {
            assert_eq!(prime.odd_part as u64 % q as u64, 0);
            assert_ne!(
                pow_mod_u64(prime.root as u64, (p - 1) / q as u64, p),
                1,
                "root {} is not primitive for p={}",
                prime.root,
                prime.p
            );
        }
        assert_ne!(
            pow_mod_u64(prime.root as u64, (p - 1) / 2, p),
            1,
            "root must be a quadratic non-residue"
        );
        assert_eq!(prime.fp.p, prime.p);
    }

    for f in FLINT_FFT_SMALL_PRIMES.iter() {
        assert_eq!(f.odd * (1u64 << f.v2) + 1, f.p, "50-bit decomposition");
        assert!(is_prime_u64(f.p), "50-bit p={} not prime", f.p);
    }
}

fn naive_conv(a: &[u32], b: &[u32], p: u32) -> Vec<u32> {
    let mut out = vec![0u64; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = (out[i + j] + (x as u64 % p as u64) * (y as u64 % p as u64)) % p as u64;
        }
    }
    out.into_iter().map(|x| x as u32).collect()
}

#[test]
fn ntt_variants_match_and_roundtrip() {
    let mut rng = Lcg::new(0x4E54_5400_0000_0001);
    for prime in NTT_PRIMES_30.iter() {
        let p = prime.p as u64;
        for &n in &[2usize, 4, 8, 16, 256, 1024, 4096] {
            let input: Vec<u32> = (0..n).map(|_| rng.below(p) as u32).collect();

            let mut ct = input.clone();
            ntt_forward(&mut ct, prime);
            let mut inverse = ct.clone();
            ntt_inverse(&mut inverse, prime);
            assert_eq!(inverse, input, "CT roundtrip p={} n={}", prime.p, n);

            let st = stockham_radix2_forward(&input, prime);
            assert_eq!(st, ct, "Stockham forward p={} n={}", prime.p, n);
            let st_inv = stockham_radix2_inverse(&ct, prime);
            assert_eq!(st_inv, input, "Stockham inverse p={} n={}", prime.p, n);

            let mut r4 = input.clone();
            ntt_radix4_forward(&mut r4, prime);
            assert_eq!(r4, ct, "radix-4 forward p={} n={}", prime.p, n);
            ntt_radix4_inverse(&mut r4, prime);
            assert_eq!(r4, input, "radix-4 inverse p={} n={}", prime.p, n);

            let s4 = stockham_radix4_forward(&input, prime);
            assert_eq!(s4, ct, "radix-4 Stockham forward p={} n={}", prime.p, n);
            let s4_inv = stockham_radix4_inverse(&ct, prime);
            assert_eq!(
                s4_inv, input,
                "radix-4 Stockham inverse p={} n={}",
                prime.p, n
            );
        }
    }
}

#[test]
fn large_ntt_roundtrip() {
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let mut rng = Lcg::new(0x6553_6000_0000_0001);
    let n = 65_536usize;
    let input: Vec<u32> = (0..n).map(|_| rng.below(prime.p as u64) as u32).collect();
    let mut a = input.clone();
    ntt_forward(&mut a, prime);
    let st = stockham_radix2_forward(&input, prime);
    assert_eq!(a, st);
    ntt_inverse(&mut a, prime);
    assert_eq!(a, input);
}

#[test]
fn batched_ntt_matches_per_row() {
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let mut rng = Lcg::new(0xBA7C_4000_0000_0001);
    for &m in &[1usize, 16, 64] {
        let n = 256usize;
        let input: Vec<u32> = (0..m * n)
            .map(|_| rng.below(prime.p as u64) as u32)
            .collect();
        let mut batched = input.clone();
        ntt_batch_forward(&mut batched, m, n, prime);
        for row in 0..m {
            let expected = stockham_radix2_forward(&input[row * n..(row + 1) * n], prime);
            assert_eq!(
                &batched[row * n..(row + 1) * n],
                &expected[..],
                "batch row {row}"
            );
        }
        ntt_batch_inverse(&mut batched, m, n, prime);
        assert_eq!(batched, input, "batched roundtrip m={m}");
    }
}

#[test]
fn univariate_convolution_matches_naive() {
    let mut rng = Lcg::new(0xC0FF_EE00_0000_0001);
    for prime in NTT_PRIMES_30.iter() {
        let p = prime.p as u64;
        for &(la, lb) in &[(1usize, 1usize), (5, 7), (17, 23), (64, 64), (100, 37)] {
            let a: Vec<u32> = (0..la).map(|_| rng.below(p) as u32).collect();
            let b: Vec<u32> = (0..lb).map(|_| rng.below(p) as u32).collect();
            let got = convolve_univariate(&a, &b, prime);
            let expected = naive_conv(&a, &b, prime.p);
            assert_eq!(got, expected, "conv p={} la={} lb={}", prime.p, la, lb);
        }
    }
}

fn random_poly(ctx: &MPolyCtx, nmod: Nmod, terms: usize, max_exp: u64, seed: u64) -> NmodMPoly {
    let mut rng = Lcg::new(seed);
    let mut seen = std::collections::HashSet::new();
    let mut p = NmodMPoly::new(ctx.clone(), nmod);
    let mut n = 0;
    while n < terms {
        let vars: Vec<u64> = (0..ctx.nvars).map(|_| rng.below(max_exp + 1)).collect();
        let exp = ctx.pack(&vars);
        if !seen.insert(exp.clone()) {
            continue;
        }
        let c = rng.below(nmod.n - 1) + 1;
        p.push_term(&exp, c);
        n += 1;
    }
    p.normalize();
    p
}

#[test]
fn kronecker_convolution_matches_naive() {
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let m = Nmod::new(prime.p as u64);
    let ctx = MPolyCtx::with_bits(3, MonoOrder::DegRevLex, 8);
    for seed in 0..5u64 {
        eprintln!("  seed {seed}: random a");
        let a = random_poly(&ctx, m, 12, 7, 100 + seed);
        eprintln!("  seed {seed}: random b");
        let b = random_poly(&ctx, m, 10, 7, 200 + seed);
        eprintln!("  seed {seed}: kronecker");
        let got = convolve_kronecker_nmod(&a, &b, prime).unwrap();
        eprintln!("  seed {seed}: naive");
        let expected = mul_naive_nmod(&a, &b);
        assert_eq!(got.len(), expected.len(), "term count seed {seed}");
        for i in 0..got.len() {
            assert_eq!(got.exps_of(i), expected.exps_of(i), "exps seed {seed}");
            assert_eq!(got.coeffs[i], expected.coeffs[i], "coeff seed {seed}");
        }
    }
}

#[test]
fn fourier_representation_roundtrip() {
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let mut rng = Lcg::new(0xF00D_0000_0000_0001);
    let mut data: Vec<u32> = (0..256).map(|_| rng.below(prime.p as u64) as u32).collect();
    let original = data.clone();
    to_fourier(&mut data, prime);
    from_fourier(&mut data, prime);
    assert_eq!(data, original);
}

#[test]
fn mpoly_import_is_available() {
    // Keep the MPoly type referenced so the test crate exercises both SoA forms.
    let _ = MPoly::new(MPolyCtx::with_bits(1, MonoOrder::Lex, 8));
}

#[test]
fn fourier_ntt_is_bit_exact_with_normal_reference() {
    let mut rng = Lcg::new(0xF0F0_1234_0000_0001);
    for prime in NTT_PRIMES_30.iter() {
        let p = prime.p as u64;
        for &(m, n) in &[(1usize, 8usize), (3, 256), (5, 1024)] {
            let input: Vec<u32> = (0..m * n).map(|_| rng.below(p) as u32).collect();

            let mut normal = input.clone();
            ntt_batch_forward(&mut normal, m, n, prime);

            // Fourier-domain reference leaves each row in Montgomery form.
            let mut fourier = input.clone();
            ntt_batch_forward_fourier(&mut fourier, m, n, prime);
            let mut back = fourier.clone();
            for row in back.chunks_mut(n) {
                from_fourier(row, prime);
            }
            assert_eq!(back, normal, "forward p={} m={} n={}", prime.p, m, n);

            // Inverse Fourier path consumes Fourier values and returns normal.
            let mut roundtrip = fourier.clone();
            ntt_batch_inverse_fourier(&mut roundtrip, m, n, prime);
            assert_eq!(roundtrip, input, "inverse p={} m={} n={}", prime.p, m, n);
        }
    }
}
