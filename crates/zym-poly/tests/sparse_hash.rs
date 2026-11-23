//! Differential tests for the radix-partitioned hash sparse multiplication.

use std::collections::HashSet;

use zym_core::Nmod;
use zym_poly::mpoly::NmodMPoly;
use zym_poly::mul::hash::{mul_hash_nmod, HASH_MIN_PAIRS};
use zym_poly::{monomial_cmp, mul_johnson_nmod, mul_naive_nmod, MPolyCtx, Ordering};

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
        (self.next() >> 33) % n
    }
}

fn random_poly(ctx: &MPolyCtx, m: Nmod, terms: usize, max_exp: u64, seed: u64) -> NmodMPoly {
    let mut rng = Lcg::new(seed);
    let mut p = NmodMPoly::new(ctx.clone(), m);
    let mut seen: HashSet<Vec<u64>> = HashSet::new();
    let mut guard = 0usize;
    while p.len() < terms && guard < terms * 200 {
        guard += 1;
        let e: Vec<u64> = (0..ctx.nvars).map(|_| rng.below(max_exp + 1)).collect();
        if !seen.insert(e.clone()) {
            continue;
        }
        let c = rng.below(m.n - 1) + 1;
        p.push_term(&ctx.pack(&e), c);
    }
    p.normalize();
    p
}

fn same(a: &NmodMPoly, b: &NmodMPoly, label: &str) {
    assert_eq!(a.len(), b.len(), "{label}: term count");
    assert_eq!(a.exps, b.exps, "{label}: exponents");
    assert_eq!(a.coeffs, b.coeffs, "{label}: coefficients");
}

#[test]
fn hash_matches_johnson_across_orders_and_small_moduli() {
    // The small modulus (101) forces frequent coefficient cancellations and
    // zero outputs, exercising tombstone-free slot reuse.
    let m = Nmod::new(101);
    for ord in [Ordering::DegLex, Ordering::DegRevLex, Ordering::Lex] {
        let base = MPolyCtx::new(3, ord);
        let bits = base.bits_for_max(&[160, 160, 160]);
        let ctx = MPolyCtx::with_bits(3, ord, bits);
        let a = random_poly(&ctx, m, 420, 80, 0xA11 + ord as u64);
        let b = random_poly(&ctx, m, 420, 80, 0xB22 + ord as u64);
        assert!(
            (a.len() * b.len()) as u128 >= HASH_MIN_PAIRS,
            "fixture must reach the hash threshold"
        );
        let hash = mul_hash_nmod(&a, &b).expect("hash path applies");
        let johnson = mul_johnson_nmod(&a, &b);
        same(&hash, &johnson, &format!("ord={ord:?}"));
        for i in 1..hash.len() {
            assert!(monomial_cmp(&hash.ctx, hash.exps_of(i - 1), hash.exps_of(i)).is_gt());
        }
        assert!(hash.coeffs.iter().all(|&c| c != 0));
    }
}

#[test]
fn hash_matches_naive_on_a_small_case() {
    // A pair count just above the threshold keeps the naive reference cheap.
    let m = Nmod::new(998_244_353);
    let base = MPolyCtx::new(2, Ordering::DegRevLex);
    let bits = base.bits_for_max(&[400, 400]);
    let ctx = MPolyCtx::with_bits(2, Ordering::DegRevLex, bits);
    let a = random_poly(&ctx, m, 320, 150, 0xC33);
    let b = random_poly(&ctx, m, 320, 150, 0xD44);
    let hash = mul_hash_nmod(&a, &b).expect("hash path applies");
    let naive = mul_naive_nmod(&a, &b);
    same(&hash, &naive, "hash vs naive");
}

#[test]
fn hash_declines_below_threshold() {
    let m = Nmod::new(998_244_353);
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let a = random_poly(&ctx, m, 20, 5, 1);
    let b = random_poly(&ctx, m, 20, 5, 2);
    assert!(mul_hash_nmod(&a, &b).is_none());
}
