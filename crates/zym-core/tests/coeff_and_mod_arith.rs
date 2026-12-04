//! Coefficient boundary transitions and modular arithmetic differential tests.

use zym_core::coeff::fp30::{
    fourier_reduction, mul_hi_lo_16, mul_hi_lo_shift, FourierPrime, Fp30, FOURIER_PRIMES,
    PRIME_469762049, PRIME_754974721, PRIME_998244353,
};
use zym_core::{BigArena, BigVal, Coeff8, Nmod, Red3Acc};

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
fn coeff8_inline_boundaries_and_demotion() {
    let big = BigArena::new();
    let max = Coeff8::from_small_int(Coeff8::COEFF_MAX).unwrap();
    let min = Coeff8::from_small_int(Coeff8::COEFF_MIN).unwrap();
    let one = Coeff8::ONE;

    // Positive overflow at 2^62 -> BigArena, then demote on subtraction.
    let over = max.add(one, &big);
    assert!(over.is_big(), "2^62 must be promoted");
    assert!(!over.is_small_int());
    let back = over.sub(one, &big);
    assert_eq!(back, max, "demotion must restore the inline value");
    assert!(!back.is_big());

    // Negative overflow at -(2^62) -> BigArena, then demote on addition.
    let under = min.sub(one, &big);
    assert!(under.is_big());
    let back = under.add(one, &big);
    assert_eq!(back, min);
    assert!(!back.is_big());

    // Multiplication overflow and exact division demotion.
    let two = Coeff8::from_small_int(2).unwrap();
    let big_max = (1i128 << 80) + 12345;
    let big_val = Coeff8::from_i128(big_max, &big);
    assert!(big_val.is_big());
    let doubled = big_val.mul(two, &big);
    assert!(doubled.is_big());
    let halved = doubled.div(two, &big).unwrap();
    assert!(halved.content_eq(big_val, &big));
    // Exact division demotes back to an inline integer.
    let demoted = doubled.div(big_val, &big).unwrap();
    assert_eq!(demoted, Coeff8::from_small_int(2).unwrap());

    // Big rational promotion and demotion.
    let pow62 = over; // 2^62
    let recip = one.div(pow62, &big).unwrap();
    assert!(recip.is_big());
    assert!(recip.is_big_rat());
    let restored = recip.mul(pow62, &big);
    assert_eq!(restored, one);
    assert!(!restored.is_big());

    // Small rational canonicalization with Stein GCD.
    let half = Coeff8::from_rat_i128(1, 2, &big).unwrap();
    let third = Coeff8::from_rat_i128(1, 3, &big).unwrap();
    assert_eq!(half.as_small_rat(), Some((1, 2)));
    let five_sixths = half.add(third, &big);
    assert_eq!(five_sixths.as_small_rat(), Some((5, 6)));
    let six = Coeff8::from_small_int(6).unwrap();
    assert_eq!(
        five_sixths.mul(six, &big),
        Coeff8::from_small_int(5).unwrap()
    );
    // (2/3) / (4/9) = 3/2
    let two_thirds = Coeff8::from_rat_i128(2, 3, &big).unwrap();
    let four_ninths = Coeff8::from_rat_i128(4, 9, &big).unwrap();
    assert_eq!(
        two_thirds.div(four_ninths, &big).unwrap().as_small_rat(),
        Some((3, 2))
    );
    // Reduction: 2/4 == 1/2
    assert_eq!(
        Coeff8::from_rat_i128(2, 4, &big).unwrap(),
        Coeff8::from_small_rat(1, 2).unwrap()
    );
    // Negative rational sign normalization.
    let neg_half = Coeff8::from_rat_i128(-1, 2, &big).unwrap();
    assert_eq!(neg_half.as_small_rat(), Some((-1, 2)));
    assert_eq!(neg_half.neg(&big).as_small_rat(), Some((1, 2)));

    // Big GCD and content-addressed hashing.
    let a = Coeff8::from_i128(1i128 << 90, &big);
    let b = Coeff8::from_i128(3i128 << 90, &big);
    let g = a.gcd(b, &big).expect("integers");
    assert!(g.content_eq(Coeff8::from_i128(1i128 << 90, &big), &big));

    let big2 = BigArena::new();
    let _ = Coeff8::from_i128(1i128 << 70, &big2);
    let same = Coeff8::from_i128(1i128 << 90, &big2);
    assert_eq!(a.hash_content(&big), same.hash_content(&big2));
}

#[test]
fn coeff8_boundary_hashes_are_representation_independent() {
    let big = BigArena::new();
    let max = Coeff8::from_small_int(Coeff8::COEFF_MAX).unwrap();
    let min = Coeff8::from_small_int(Coeff8::COEFF_MIN).unwrap();

    // `+2^62` is the first value promoted into the `BigArena`; subtracting one
    // must demote it back to exactly the inline representation, including its
    // content hash (the two representations must never split hash-consing).
    let over = Coeff8::from_i128(Coeff8::COEFF_MAX as i128 + 1, &big);
    assert!(over.is_big(), "2^62 must live in the BigArena");
    let demoted = over.sub(Coeff8::ONE, &big);
    assert_eq!(demoted, max);
    assert!(!demoted.is_big());
    assert_eq!(demoted.hash_content(&big), max.hash_content(&big));

    // Symmetric negative boundary at `-(2^62)`.
    let under = Coeff8::from_i128(Coeff8::COEFF_MIN as i128 - 1, &big);
    assert!(under.is_big(), "-2^62 must live in the BigArena");
    let demoted = under.add(Coeff8::ONE, &big);
    assert_eq!(demoted, min);
    assert!(!demoted.is_big());
    assert_eq!(demoted.hash_content(&big), min.hash_content(&big));

    // Big division that lands back inline: 2^62 / 4 = 2^60.
    let four = Coeff8::from_small_int(4).unwrap();
    let quarter = over.div(four, &big).unwrap();
    let direct = Coeff8::from_i128(1i128 << 60, &big);
    assert_eq!(quarter, direct);
    assert!(!quarter.is_big());
    assert_eq!(quarter.hash_content(&big), direct.hash_content(&big));

    // Big rational arithmetic that collapses to an integer.
    let recip = Coeff8::ONE.div(over, &big).unwrap();
    assert!(recip.is_big_rat(), "1/2^62 must live in the BigArena");
    let back = recip.mul(over, &big);
    assert_eq!(back, Coeff8::ONE);
    assert!(!back.is_big());
    assert_eq!(back.hash_content(&big), Coeff8::ONE.hash_content(&big));

    // Small-rational numerator boundary: 2^29 overflows the 30-bit inline
    // numerator, and dividing by two returns to the inline range.
    let big_rat = Coeff8::from_rat_i128(1i128 << 29, 3, &big).unwrap();
    assert!(big_rat.is_big_rat());
    let half = big_rat
        .div(Coeff8::from_small_int(2).unwrap(), &big)
        .unwrap();
    let direct_rat = Coeff8::from_rat_i128(1i128 << 28, 3, &big).unwrap();
    assert_eq!(half, direct_rat);
    assert!(!half.is_big(), "2^28/3 fits the inline SmallRat form");
    assert_eq!(half.hash_content(&big), direct_rat.hash_content(&big));
}

#[test]
#[should_panic(expected = "inlineable value must be demoted to a Coeff8")]
fn big_arena_rejects_inlineable_values() {
    let big = BigArena::new();
    big.push(BigVal::from_i64(Coeff8::COEFF_MAX));
}

#[test]
fn nmod_matches_u128_reference() {
    let mut rng = Lcg::new(0x5A59_4D5F_0000_0001);
    for &p in &[
        998_244_353u64,
        4_294_967_291,
        (1u64 << 61) - 1,
        9_223_372_036_854_775_783, // largest 63-bit prime, 2^63 - 25
        2,                         // even modulus: norm must not be derived from d
        6,
        1u64 << 63,
        (1u64 << 63) + 2,
    ] {
        let m = Nmod::new(p);
        assert_eq!(m.norm(), p.leading_zeros() as u64);
        for _ in 0..100_000 {
            let a = rng.below(p);
            let b = rng.below(p);
            let ref_add = ((a as u128 + b as u128) % p as u128) as u64;
            let ref_sub = ((a as u128 + p as u128 - b as u128) % p as u128) as u64;
            let ref_mul = ((a as u128 * b as u128) % p as u128) as u64;
            assert_eq!(m.add(a, b), ref_add, "add p={p} a={a} b={b}");
            assert_eq!(m.sub(a, b), ref_sub, "sub p={p} a={a} b={b}");
            assert_eq!(m.mul(a, b), ref_mul, "mul p={p} a={a} b={b}");
            // Shoup fixed-multiplier path.
            let wp = m.precompute_shoup(b);
            assert_eq!(m.mul_shoup(a, b, wp), ref_mul, "shoup p={p}");
        }
    }
}

#[test]
fn nmod_inverse_and_red3() {
    let p = 998_244_353u64;
    let m = Nmod::new(p);
    let mut rng = Lcg::new(42);
    for _ in 0..10_000 {
        let a = rng.below(p - 1) + 1;
        let inv = m.inv(a).expect("field element invertible");
        assert_eq!(m.mul(a, inv), 1);
    }

    for _ in 0..10_000 {
        let mut acc = Red3Acc::new();
        let mut reference: u128 = 0;
        for _ in 0..16 {
            let a = rng.below(p);
            let b = rng.below(p);
            acc.addmul(a, b);
            reference += a as u128 * b as u128;
        }
        assert_eq!(m.reduce3(&acc), (reference % p as u128) as u64);
    }
}

#[test]
fn fp30_branchless_and_fourier_reduction() {
    let mut rng = Lcg::new(0xFEE1_DEAD_BEEF_0001);

    // mul_hi_lo_16 is a pure-u32 32x32 -> 64 multiply.
    for _ in 0..100_000 {
        let a = rng.next() as u32;
        let b = rng.next() as u32;
        let (hi, lo) = mul_hi_lo_16(a, b);
        let refv = (a as u64) * (b as u64);
        assert_eq!(((hi as u64) << 32) | lo as u64, refv);
    }

    for fp in FOURIER_PRIMES.iter() {
        assert_eq!(FourierPrime::from_p(fp.p), *fp, "constant table mismatch");
        let p = fp.p as u64;
        let r = (1u64 << fp.rpow) % p;
        let inv_r = Nmod::new(p).inv(r).unwrap();
        let rmask = (1u64 << fp.rpow) - 1;

        for _ in 0..100_000 {
            let a = rng.below(p) as u32;
            let b = rng.below(p) as u32;
            let fa = Fp30(a);
            let fb = Fp30(b);
            assert_eq!(
                fa.add(fb, fp.p).0 as u64,
                (a as u64 + b as u64) % p,
                "add p={}",
                fp.p
            );
            assert_eq!(
                fa.sub(fb, fp.p).0 as u64,
                (a as u64 + p - b as u64) % p,
                "sub p={}",
                fp.p
            );
            assert_eq!(fa.mul(fb, fp.p).0 as u64, (a as u64 * b as u64) % p);

            let refv = a as u64 * b as u64;
            let (q, lo) = mul_hi_lo_shift(a, b, fp.rpow);
            assert_eq!(q as u64, refv >> fp.rpow);
            assert_eq!(lo as u64, refv & rmask);

            let expected = ((refv % p) * inv_r) % p;
            assert_eq!(
                fourier_reduction(a, b, fp) as u64,
                expected,
                "fourier_reduction p={} a={} b={}",
                fp.p,
                a,
                b
            );
        }

        // Cross-check the precomputed constants against the three named primes.
        assert_eq!(fp.r, r as u32);
        assert_eq!(fp.rnpow, fp.rpow - fp.npow);
        assert_eq!(fp.c, (fp.p - 1) >> fp.npow);
    }

    assert_eq!(PRIME_469762049.p, 469_762_049);
    assert_eq!(PRIME_998244353.p, 998_244_353);
    assert_eq!(PRIME_754974721.p, 754_974_721);
    assert_eq!(PRIME_469762049.npow, 26);
    assert_eq!(PRIME_469762049.c, 7);
    assert_eq!(PRIME_469762049.rpow, 29);
    assert_eq!(PRIME_469762049.r, 67_108_863);
    assert_eq!(PRIME_469762049.rnpow, 3);
    assert_eq!(PRIME_998244353.npow, 23);
    assert_eq!(PRIME_998244353.c, 119);
    assert_eq!(PRIME_998244353.rnpow, 7);
    assert_eq!(PRIME_754974721.npow, 24);
    assert_eq!(PRIME_754974721.c, 45);
    assert_eq!(PRIME_754974721.rnpow, 6);
}

#[test]
fn coeff8_div_by_zero_and_gcd() {
    let big = BigArena::new();
    assert!(Coeff8::ONE.div(Coeff8::ZERO, &big).is_none());
    assert_eq!(
        Coeff8::from_small_int(12)
            .unwrap()
            .gcd(Coeff8::from_small_int(18).unwrap(), &big)
            .unwrap(),
        Coeff8::from_small_int(6).unwrap()
    );
    assert!(Coeff8::from_rat_i128(1, 2, &big)
        .unwrap()
        .gcd(Coeff8::ONE, &big)
        .is_none());
}

#[test]
fn division_free_red3_matches_reference_for_wide_moduli() {
    let mut rng = Lcg::new(0xB4E7_7E00_0000_0001);
    for &p in &[
        998_244_353u64,
        4_294_967_291,
        (1u64 << 62) + 57,
        (1u64 << 63) - 25,
        1u64 << 63,
        (1u64 << 63) + 1_234_567,
        u64::MAX - 58,
    ] {
        let m = Nmod::new(p);
        assert_eq!(m.norm(), p.leading_zeros() as u64);

        for _ in 0..20_000 {
            let w = rng.next();
            assert_eq!(m.reduce_word(w), (w as u128 % p as u128) as u64);

            let acc = Red3Acc {
                w: [rng.next(), rng.next(), rng.next()],
            };
            let n = p as u128;
            let b64 = (1u128 << 64) % n;
            let mut reference = (acc.w[2] % p) as u128;
            reference = (reference * b64 + (acc.w[1] % p) as u128) % n;
            reference = (reference * b64 + (acc.w[0] % p) as u128) % n;
            assert_eq!(
                m.reduce3(&acc),
                reference as u64,
                "reduce3 mismatch p={p} w={:?}",
                acc.w
            );
        }
    }
}

#[test]
fn i64_reduction_handles_wide_moduli() {
    // Moduli above i64::MAX would wrap if reduced through `m as i64`.
    for &m in &[
        2u64,
        3,
        1_000_000_007,
        u64::MAX - 58, // largest prime below 2^64
        (1u64 << 63) + 1,
    ] {
        for &v in &[0i64, 1, -1, 123_456_789, -123_456_789, i64::MIN, i64::MAX] {
            let got = zym_core::reduce_i64_mod(v, m);
            let expect = ((v as i128).rem_euclid(m as i128)) as u64;
            assert_eq!(got, expect, "v={v} m={m}");
        }
    }
}

#[test]
fn rational_construction_survives_i128_extremes() {
    let big = BigArena::new();
    // -i128::MIN overflows a naive `-num`; the value is exactly 2^127.
    let c = Coeff8::from_rat_i128(i128::MIN, -1, &big).expect("finite rational");
    assert!(c.is_big() || c.to_i64(&big).is_none());
    let v = c.to_bigval(&big);
    assert_eq!(v.den, 1);
    assert_eq!(v.num.to_string(), (1u128 << 127).to_string());
    // Denominator i128::MIN must normalise to a positive denominator.
    let c = Coeff8::from_rat_i128(1, i128::MIN, &big).expect("finite rational");
    let v = c.to_bigval(&big);
    assert!(v.den > 0);
    assert_eq!(v.num.to_string(), "-1");
    assert_eq!(v.den.to_string(), (1u128 << 127).to_string());
}

#[test]
fn bigval_borrow_ops_match_owned_paths() {
    let big = BigArena::new();
    // Force both operands through the big arena (well beyond the inline
    // 62-bit window), then compare the borrow-based methods against the
    // canonicalizing ones.
    let a = Coeff8::from_i128(i128::from(u64::MAX) * 3, &big);
    let ia = a.to_bigval(&big);
    let ib = Coeff8::from_small_int(1_000_003).unwrap().to_bigval(&big);

    let sum_ref = ia.add_borrowed(&ib);
    assert_eq!(sum_ref, ia.add(&ib));
    let diff_ref = ia.sub_borrowed(&ib);
    assert_eq!(diff_ref, ia.sub(&ib));
    let prod_ref = ia.mul_borrowed(&ib);
    assert_eq!(prod_ref, ia.mul(&ib));

    // (a*b)/b must be exact and equal to a.
    let q = prod_ref.div_exact_borrowed(&ib).expect("exact division");
    assert_eq!(q, ia);

    // Non-integral quotients are rejected, and integer division avoids the
    // rational GCD path.
    assert!(ia.div_exact_borrowed(&ib).is_none());
    let one = BigVal::one();
    let two = BigVal::from_i64(2);
    assert_eq!(one.mul_borrowed(&two), two);
}

#[test]
fn coeff8_div_exact_is_exact_only() {
    let big = BigArena::new();
    let twelve = Coeff8::from_small_int(12).unwrap();
    let four = Coeff8::from_small_int(4).unwrap();
    let five = Coeff8::from_small_int(5).unwrap();
    assert_eq!(twelve.div_exact(four, &big).unwrap().to_i64(&big), Some(3));
    assert!(twelve.div_exact(five, &big).is_none());
    assert!(twelve.div_exact(Coeff8::ZERO, &big).is_none());

    // Big integer x big integer, exact and inexact.
    let a = Coeff8::from_i128(1i128 << 100, &big);
    let b = Coeff8::from_i128(1i128 << 40, &big);
    assert_eq!(a.div_exact(b, &big).unwrap().to_i64(&big), Some(1i64 << 60));
    let c = Coeff8::from_small_int(3).unwrap();
    assert!(a.div_exact(c, &big).is_none());
}
