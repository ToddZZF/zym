//! `divides` entry-point tests: the single-word packed-key fast path, the
//! multivariate fallback and the injectivity of the packed monomial key.

use std::collections::HashSet;

use zym_core::{Arena, BigArena, Coeff8, Nmod};
use zym_poly::ctx::{MPolyCtx, Ordering};
use zym_poly::monomial::{monomial_add, monomial_cmp, monomial_divides, monomial_overflows};
use zym_poly::mpoly::{MPoly, NmodMPoly};
use zym_poly::mul::{mul_johnson, mul_johnson_nmod};

fn mpoly(ctx: &MPolyCtx, arena: &Arena, terms: &[(Vec<u64>, i64)]) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for (vars, c) in terms {
        p.push_term(&ctx.pack(vars), Coeff8::from_small_int_const(*c));
    }
    p.normalize(arena);
    p
}

fn nmod_poly(ctx: &MPolyCtx, m: Nmod, terms: &[(Vec<u64>, u64)]) -> NmodMPoly {
    let mut p = NmodMPoly::new(ctx.clone(), m);
    for (vars, c) in terms {
        p.push_term(&ctx.pack(vars), *c);
    }
    p.normalize();
    p
}

fn assert_same(a: &MPoly, b: &MPoly, big: &BigArena, what: &str) {
    assert_eq!(a.bits, b.bits, "{what}: packing width");
    assert_eq!(a.len(), b.len(), "{what}: term count");
    assert_eq!(a.exps, b.exps, "{what}: exponent stream");
    for (i, (x, y)) in a.coeffs.iter().zip(b.coeffs.iter()).enumerate() {
        assert!(x.content_eq(*y, big), "{what}: coefficient {i} differs");
    }
}

fn assert_same_nmod(a: &NmodMPoly, b: &NmodMPoly, what: &str) {
    assert_eq!(a.exps, b.exps, "{what}: exponent stream");
    assert_eq!(a.coeffs, b.coeffs, "{what}: coefficients");
}

fn vars_with(nvars: usize, index: usize, e: u64) -> Vec<u64> {
    let mut v = vec![0u64; nvars];
    v[index] = e;
    v
}

/// Small deterministic LCG so the property test is reproducible.
struct Lcg(u64);

impl Lcg {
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

fn random_poly(ctx: &MPolyCtx, arena: &Arena, rng: &mut Lcg, terms: usize, max_exp: u64) -> MPoly {
    let mut seen: HashSet<Vec<u64>> = HashSet::new();
    let mut p = MPoly::new(ctx.clone());
    while p.len() < terms {
        let vars: Vec<u64> = (0..ctx.nvars).map(|_| rng.below(max_exp + 1)).collect();
        if !seen.insert(vars.clone()) {
            continue;
        }
        let c = rng.below(9) as i64 + 1;
        p.push_term(&ctx.pack(&vars), Coeff8::from_small_int_const(c));
    }
    p.normalize(arena);
    p
}

#[test]
fn divides_packed_monomials_nvars_1_to_4() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    for (nvars, ord) in [
        (1usize, Ordering::Lex),
        (2, Ordering::DegRevLex),
        (3, Ordering::Lex),
        (4, Ordering::DegRevLex),
    ] {
        let ctx = MPolyCtx::new(nvars, ord);
        assert_eq!(ctx.words_per_exp, 1, "nvars={nvars} must use one word");
        let one = MPoly::one(&ctx);
        let zero = MPoly::zero(&ctx);
        let x3 = mpoly(&ctx, &arena, &[(vars_with(nvars, 0, 3), 1)]);
        let x7 = mpoly(&ctx, &arena, &[(vars_with(nvars, 0, 7), 1)]);
        let y2 = mpoly(&ctx, &arena, &[(vars_with(nvars, nvars - 1, 2), 1)]);
        let x3y2 = mpoly(
            &ctx,
            &arena,
            &[
                (vars_with(nvars, 0, 3), 1),
                (vars_with(nvars, nvars - 1, 2), 1),
            ],
        );

        // Unit divisor and zero dividend.
        assert_same(&x3.divides(&one, big).unwrap(), &x3, big, "unit divisor");
        assert!(zero.divides(&x3, big).unwrap().is_empty());
        assert!(x3.divides(&one, big).is_some());

        // x^7 / x^3 = x^4; the inverse direction is not a polynomial.
        let q = x7.divides(&x3, big).expect("x^3 divides x^7");
        let x4 = mpoly(&ctx, &arena, &[(vars_with(nvars, 0, 4), 1)]);
        assert_same(&q, &x4, big, &format!("nvars={nvars} monomial quotient"));
        assert!(x3.divides(&x7, big).is_none());

        // A binomial quotient: (x^3 + y^2) * x^3 divided by x^3.
        let bin = zym_poly::add_polys(&x3, &y2, &arena);
        let prod = mul_johnson(&bin, &x3, &arena);
        let q = prod.divides(&x3, big).expect("binomial multiple");
        assert_same(&q, &bin, big, &format!("nvars={nvars} binomial quotient"));
        let q = prod.divides(&bin, big).expect("monomial cofactor");
        assert_same(&q, &x3, big, &format!("nvars={nvars} cofactor"));

        // With two variables, y^2 does not divide x^3.
        if nvars > 1 {
            assert!(x3.divides(&y2, big).is_none());
        }
        assert!(x3y2.divides(&x3, big).is_none());

        // A perturbed multiple is rejected.
        let one_more = zym_poly::add_polys(&prod, &one, &arena);
        assert!(
            one_more.divides(&bin, big).is_none(),
            "nvars={nvars}: a*b + 1 must not be divisible by a"
        );
    }
}

#[test]
fn divides_multivariate_fallback() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    // Nine variables at 8-bit fields need two exponent words, so this
    // exercises the general SmallVec-keyed loop.
    let nvars = 9usize;
    let ctx = MPolyCtx::new(nvars, Ordering::Lex);
    assert!(ctx.words_per_exp > 1, "expected a multi-word packing");
    let one = MPoly::one(&ctx);
    let zero = MPoly::zero(&ctx);
    let a = mpoly(
        &ctx,
        &arena,
        &[
            (vars_with(nvars, 0, 3), 1),
            (vars_with(nvars, nvars - 1, 2), 1),
        ],
    );
    let b = mpoly(
        &ctx,
        &arena,
        &[(vars_with(nvars, 1, 1), 1), (vars_with(nvars, 2, 1), 1)],
    );
    let prod = mul_johnson(&a, &b, &arena);
    assert_same(
        &prod.divides(&a, big).unwrap(),
        &b,
        big,
        "fallback cofactor",
    );
    assert_same(
        &prod.divides(&b, big).unwrap(),
        &a,
        big,
        "fallback cofactor b",
    );
    assert_same(&a.divides(&one, big).unwrap(), &a, big, "fallback unit");
    assert!(zero.divides(&a, big).unwrap().is_empty());
    assert!(a.divides(&b, big).is_none());
    let a_plus_one = zym_poly::add_polys(&prod, &one, &arena);
    assert!(a_plus_one.divides(&b, big).is_none());
}

/// Random products round-trip through the packed long division, including
/// multi-term divisors and the stale-heap-entry cancellations.
#[test]
fn divides_packed_random_products_round_trip() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let mut rng = Lcg(0x5EED_1234);
    for (nvars, ord) in [
        (2usize, Ordering::Lex),
        (3, Ordering::DegRevLex),
        (4, Ordering::Lex),
    ] {
        let ctx = MPolyCtx::new(nvars, ord);
        assert_eq!(ctx.words_per_exp, 1, "nvars={nvars}");
        for _case in 0..24 {
            let an = 1 + rng.below(4) as usize;
            let bn = 1 + rng.below(4) as usize;
            let a = random_poly(&ctx, &arena, &mut rng, an, 3);
            let b = random_poly(&ctx, &arena, &mut rng, bn, 3);
            let prod = mul_johnson(&a, &b, &arena);
            let q = prod
                .divides(&a, big)
                .unwrap_or_else(|| panic!("nvars={nvars} {ord:?}: a does not divide a*b"));
            assert_same(&mul_johnson(&q, &a, &arena), &prod, big, "q*a");
            let q = prod.divides(&b, big).expect("b does not divide a*b");
            assert_same(&mul_johnson(&q, &b, &arena), &prod, big, "q*b");
            let a_is_unit =
                a.len() == 1 && a.exps.iter().all(|&e| e == 0) && a.coeffs[0].is_one(big);
            if !a_is_unit {
                let perturbed = zym_poly::add_polys(&prod, &MPoly::one(&ctx), &arena);
                assert!(
                    perturbed.divides(&a, big).is_none(),
                    "nvars={nvars} {ord:?}: a*b + 1 divided by a"
                );
            }
        }
    }
}

#[test]
fn divides_rational_and_non_integral_quotients() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::Lex);
    let x = vars_with(2, 0, 1);
    let half = Coeff8::from_rat_i128(1, 2, big).unwrap();
    let mut a = MPoly::new(ctx.clone());
    a.push_term(&ctx.pack(&x), Coeff8::ONE);
    a.push_term(&ctx.pack(&[0, 0]), half);
    a.normalize(&arena);
    let mut b = MPoly::new(ctx.clone());
    b.push_term(&ctx.pack(&x), Coeff8::ONE);
    b.push_term(&ctx.pack(&[0, 0]), half.neg(big));
    b.normalize(&arena);
    let prod = mul_johnson(&a, &b, &arena);
    // Over Q the division is exact even though the coefficients are not all
    // integers.
    assert_same(
        &prod.divides(&a, big).unwrap(),
        &b,
        big,
        "rational cofactor",
    );
    assert_same(
        &prod.divides(&b, big).unwrap(),
        &a,
        big,
        "rational cofactor b",
    );

    // x + 1 = (1/2)(2x + 2): the quotient exists over Q but not over Z, and
    // the all-integer inputs must reject it.
    let num = mpoly(&ctx, &arena, &[(x.clone(), 1), (vec![0, 0], 1)]);
    let den = mpoly(&ctx, &arena, &[(x.clone(), 2), (vec![0, 0], 2)]);
    assert!(num.divides(&den, big).is_none());
}

#[test]
fn nmod_divides_packed_monomials() {
    let m = Nmod::new(998_244_353);
    for nvars in [1usize, 2, 3, 4] {
        let ctx = MPolyCtx::new(nvars, Ordering::DegRevLex);
        assert_eq!(ctx.words_per_exp, 1, "nvars={nvars} must use one word");
        let one = NmodMPoly::one(&ctx, m);
        let zero = NmodMPoly::zero(&ctx, m);
        let x3 = nmod_poly(&ctx, m, &[(vars_with(nvars, 0, 3), 1)]);
        let x7 = nmod_poly(&ctx, m, &[(vars_with(nvars, 0, 7), 1)]);
        let bin = nmod_poly(
            &ctx,
            m,
            &[
                (vars_with(nvars, 0, 3), 2),
                (vars_with(nvars, nvars - 1, 2), 5),
            ],
        );
        let prod = mul_johnson_nmod(&bin, &x3);
        let q = prod.divides(&x3).expect("x^3 divides (2x^3+5y^2)x^3");
        assert_same_nmod(&q, &bin, &format!("nvars={nvars} nmod cofactor"));
        assert_same_nmod(&x3.divides(&one).unwrap(), &x3, "nmod unit");
        assert!(zero.divides(&x3).unwrap().is_empty());
        assert!(x3.divides(&x7).is_none());
        let x4 = nmod_poly(&ctx, m, &[(vars_with(nvars, 0, 4), 1)]);
        assert_same_nmod(&x7.divides(&x3).unwrap(), &x4, "nmod monomial quotient");
        let perturbed = zym_poly::add_polys_nmod(&prod, &one, m);
        assert!(perturbed.divides(&bin).is_none());
    }
}

#[test]
fn packed_keys_are_injective() {
    for (nvars, ord) in [
        (1usize, Ordering::Lex),
        (2, Ordering::DegLex),
        (3, Ordering::DegRevLex),
        (4, Ordering::Lex),
        (9, Ordering::Lex),
    ] {
        let ctx = MPolyCtx::new(nvars, ord);
        let radix: u64 = if nvars <= 4 { 5 } else { 3 };
        let count = radix.pow(nvars as u32);
        let mut seen: HashSet<Vec<u64>> = HashSet::new();
        let mut vars = vec![0u64; nvars];
        for code in 0..count {
            let mut rest = code;
            for v in vars.iter_mut() {
                *v = rest % radix;
                rest /= radix;
            }
            assert_eq!(rest, 0);
            let packed = ctx.pack(&vars);
            let masked: Vec<u64> = packed
                .iter()
                .zip(ctx.cmpmask.iter())
                .map(|(&e, &k)| e ^ k)
                .collect();
            assert!(
                seen.insert(masked),
                "nvars={nvars} {ord:?}: distinct exponent vectors shared a packed key"
            );
            if ctx.words_per_exp == 1 {
                // The fast path replaces slice helpers by single-word
                // arithmetic; both must agree for every pair in the grid.
                let a = packed[0];
                let mask = ctx.cmpmask[0];
                for other in 0..count {
                    let mut rest = other;
                    for v in vars.iter_mut() {
                        *v = rest % radix;
                        rest /= radix;
                    }
                    let b = ctx.pack(&vars)[0];
                    assert_eq!(
                        monomial_cmp(&ctx, &packed, &[b]),
                        (a ^ mask).cmp(&(b ^ mask))
                    );
                    assert_eq!(
                        monomial_divides(&ctx, &packed, &[b]),
                        a.wrapping_sub(b) & ctx.overflow_mask[0] == 0
                    );
                    let sum = monomial_add(&ctx, &packed, &[b]);
                    if !monomial_overflows(&ctx, &sum) {
                        assert_eq!(sum[0], a.wrapping_add(b));
                    }
                }
            }
        }
    }
}
