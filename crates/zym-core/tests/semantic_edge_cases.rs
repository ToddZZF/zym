//! Semantic corner cases for the coefficient and modular kernels, mirroring
//! the edge cases FLINT exercises (tiny/composite moduli, zero exponents,
//! reduction boundaries) and SymPy/SymEngine (gcd of zero, unit signs).

use zym_core::{Coeff8, Nmod, Red3Acc};

/// `Nmod` documents `n > 1` as a hard precondition; make that contract
/// executable instead of relying on the doc comment.
#[test]
#[should_panic(expected = "modulus must be greater than one")]
fn nmod_modulus_one_panics() {
    let _ = Nmod::new(1);
}

/// FLINT's `nmod` tests run over tiny primes, so `p = 2` and composite moduli
/// must be handled by the generic path rather than assumed away.
#[test]
fn nmod_tiny_and_composite_moduli_match_wide_reference() {
    const MODULI: [u64; 15] = [2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 31, 32, 33, 97];
    for n in MODULI {
        let m = Nmod::new(n);
        for a in 0..n {
            assert_eq!(m.neg(a), (n - a) % n, "neg({a}) mod {n}");
            for b in 0..n {
                assert_eq!(m.add(a, b), (a + b) % n, "add({a},{b}) mod {n}");
                assert_eq!(m.sub(a, b), (a + n - b) % n, "sub({a},{b}) mod {n}");
                assert_eq!(
                    m.mul(a, b),
                    ((a as u128 * b as u128) % n as u128) as u64,
                    "mul({a},{b}) mod {n}"
                );
            }
        }
        // Inverse exists exactly for units; composite moduli must report the
        // non-units instead of returning a bogus residue.
        for a in 0..n {
            let inv = m.inv(a);
            let expected = (1..n.max(2)).find(|&b| (a * b) % n == 1 % n);
            match (inv, expected) {
                (Some(x), Some(y)) => {
                    assert_eq!((a * x) % n, 1, "inv({a}) mod {n}");
                    assert_eq!((a * y) % n, 1);
                }
                (None, None) => {}
                (got, want) => panic!("inv({a}) mod {n}: got {:?}, expected {:?}", got, want),
            }
        }
    }
}

/// `x^0 = 1 (mod n)` and `0^k = 0 (mod n)` for `k > 0`, including `p = 2`.
#[test]
fn nmod_pow_zero_and_one_exponents() {
    for n in [
        2u64,
        3,
        4,
        5,
        7,
        15,
        16,
        97,
        (1u64 << 31) - 1,
        (1u64 << 61) - 1,
    ] {
        let m = Nmod::new(n);
        for a in [0u64, 1, 2, n / 2, n - 1] {
            let a = a % n;
            assert_eq!(m.pow(a, 0), 1, "pow({a},0) mod {n}");
            if a == 0 {
                for e in [1u64, 2, 3, 17] {
                    assert_eq!(m.pow(0, e), 0, "pow(0,{e}) mod {n}");
                }
            }
            // Compare against binary exponentiation in u128.
            let mut acc: u64 = 1;
            let mut b = a;
            let mut exp = 37u64;
            while exp > 0 {
                if exp & 1 == 1 {
                    acc = ((acc as u128 * b as u128) % n as u128) as u64;
                }
                b = ((b as u128 * b as u128) % n as u128) as u64;
                exp >>= 1;
            }
            assert_eq!(m.pow(a, 37), acc, "pow({a},37) mod {n}");
        }
    }
}

/// `reduce_word` must be exact for every 64-bit modulus, including moduli
/// above `2^63` where `floor(2^64 / n) == 1`.
#[test]
fn nmod_reduce_word_boundaries() {
    let moduli = [
        2u64,
        3,
        u32::MAX as u64,
        (1u64 << 32) + 15,
        (1u64 << 63) - 25,
        (1u64 << 63) + 1,
        u64::MAX - 58,
        u64::MAX,
    ];
    for n in moduli {
        if n <= 1 {
            continue;
        }
        let m = Nmod::new(n);
        let values = [0u64, 1, n - 1, n, n.wrapping_add(1), u64::MAX / 2, u64::MAX];
        for w in values {
            assert_eq!(m.reduce_word(w), w % n, "reduce_word({w}) mod {n}");
        }
    }
}

/// A full `Red3Acc` is an additive accumulator: folding many maximal products
/// must match the modular sum of the individual products.
#[test]
fn red3_full_accumulator_matches_reference() {
    for n in [2u64, 3, 97, 998_244_353, (1u64 << 61) - 1, u64::MAX - 58] {
        let m = Nmod::new(n);
        let mut acc = Red3Acc::new();
        let mut expect: u128 = 0;
        let terms = [
            (u64::MAX, u64::MAX),
            (u64::MAX - 1, 12345),
            (0, u64::MAX),
            (1, 1),
            (n - 1, n - 1),
            (u64::MAX / 3, u64::MAX / 5),
        ];
        for _ in 0..8 {
            for &(a, b) in terms.iter() {
                acc.addmul(a, b);
                expect = (expect + (a as u128 * b as u128) % n as u128) % n as u128;
            }
        }
        assert_eq!(m.reduce3(&acc), expect as u64, "reduce3 mod {n}");
        acc.reset();
        assert_eq!(m.reduce3(&acc), 0);
    }
}

/// SymPy/SymEngine require `gcd(0, 0) = 0`, `gcd(0, x) = |x|`, and a
/// non-negative result for integer arguments.
#[test]
fn coeff_gcd_zero_and_sign_conventions() {
    let arena = zym_core::BigArena::new();
    let big = &arena;
    let c = |v: i64| Coeff8::from_small_int_const(v);
    assert_eq!(c(0).gcd(c(0), big), Some(c(0)));
    assert_eq!(c(0).gcd(c(12), big), Some(c(12)));
    assert_eq!(c(12).gcd(c(0), big), Some(c(12)));
    assert_eq!(c(-12).gcd(c(18), big), Some(c(6)));
    assert_eq!(c(12).gcd(c(-18), big), Some(c(6)));
    assert_eq!(c(-12).gcd(c(-18), big), Some(c(6)));
    assert_eq!(c(0).gcd(c(-5), big), Some(c(5)));
    // Non-integers have no integer gcd.
    let half = Coeff8::from_small_rat(1, 2).unwrap();
    assert_eq!(half.gcd(c(2), big), None);
    assert_eq!(c(2).gcd(half, big), None);
}
