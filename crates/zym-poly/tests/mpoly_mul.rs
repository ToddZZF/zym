//! Differential tests for polynomial multiplication and bit-packed monomials.

use std::collections::HashSet;

use zym_core::{Arena, Coeff8, Nmod, RegionKind};
use zym_poly::{
    add_polys, array_eligible, array_eligible_nmod, kronecker_prime, lex_sliced_eligible,
    max_dense_volume, monomial_add, monomial_cmp, monomial_divides, monomial_max, monomial_min,
    monomial_overflows, monomial_sub, mul_array, mul_array_nmod, mul_johnson, mul_johnson_nmod,
    mul_johnson_threaded, mul_johnson_threaded_nmod, mul_naive, mul_naive_nmod, mul_nmod, MPoly,
    MPolyCtx, NmodMPoly, Ordering as MonoOrder, PolyError, MAX_ARRAY_SIZE, MAX_DENSE_BYTES,
    MAX_DENSE_VOLUME_DEG_ORDER, MAX_DENSE_VOLUME_LEX, MAX_LEX_SIZE,
};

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

fn random_poly(ctx: &MPolyCtx, arena: &Arena, terms: usize, max_exp: u64, seed: u64) -> MPoly {
    let mut rng = Lcg::new(seed);
    let mut seen: HashSet<Vec<u64>> = HashSet::new();
    let mut p = MPoly::with_capacity(ctx.clone(), terms);
    let mut guard = 0usize;
    while p.len() < terms && guard < terms * 1000 {
        guard += 1;
        let vars: Vec<u64> = (0..ctx.nvars).map(|_| rng.below(max_exp + 1)).collect();
        let exp = ctx.pack(&vars);
        if !seen.insert(exp.clone()) {
            continue;
        }
        let c = (rng.below(9) + 1) as i64;
        p.push_term(&exp, Coeff8::from_small_int(c).unwrap());
    }
    p.normalize(arena);
    p
}

fn grid_poly(ctx: &MPolyCtx, arena: &Arena, max_exp: u64, seed: u64) -> MPoly {
    let mut rng = Lcg::new(seed);
    let mut p = MPoly::new(ctx.clone());
    let mut vars = vec![0u64; ctx.nvars];
    fn rec(
        k: usize,
        max_exp: u64,
        vars: &mut Vec<u64>,
        ctx: &MPolyCtx,
        p: &mut MPoly,
        rng: &mut Lcg,
    ) {
        if k == vars.len() {
            let c = (rng.below(9) + 1) as i64;
            p.push_term(&ctx.pack(vars), Coeff8::from_small_int(c).unwrap());
            return;
        }
        for e in 0..=max_exp {
            vars[k] = e;
            rec(k + 1, max_exp, vars, ctx, p, rng);
        }
    }
    rec(0, max_exp, &mut vars, ctx, &mut p, &mut rng);
    p.normalize(arena);
    p
}

fn assert_poly_eq(a: &MPoly, b: &MPoly, arena: &Arena, label: &str) {
    assert_eq!(a.bits, b.bits, "{label}: bit width");
    assert_eq!(a.words_per_exp, b.words_per_exp, "{label}: words");
    assert_eq!(a.len(), b.len(), "{label}: term count");
    for i in 0..a.len() {
        assert_eq!(
            a.exps_of(i),
            b.exps_of(i),
            "{label}: exponent mismatch at {i}"
        );
        assert!(
            a.coeffs[i].content_eq(b.coeffs[i], &arena.base_big),
            "{label}: coefficient mismatch at {i}"
        );
        if i > 0 {
            assert!(
                monomial_cmp(&a.ctx, a.exps_of(i - 1), a.exps_of(i)).is_gt(),
                "{label}: not strictly descending at {i}"
            );
        }
    }
}

fn assert_poly_eq_nmod(a: &NmodMPoly, b: &NmodMPoly, label: &str) {
    assert_eq!(a.bits, b.bits, "{label}: bit width");
    assert_eq!(a.len(), b.len(), "{label}: term count");
    for i in 0..a.len() {
        assert_eq!(a.exps_of(i), b.exps_of(i), "{label}: exps at {i}");
        assert_eq!(a.coeffs[i], b.coeffs[i], "{label}: coeff at {i}");
        if i > 0 {
            assert!(monomial_cmp(&a.ctx, a.exps_of(i - 1), a.exps_of(i)).is_gt());
        }
    }
}

#[test]
fn mul_algorithms_agree_sparse_all_orderings() {
    let arena = Arena::new(8);
    for ord in [MonoOrder::Lex, MonoOrder::DegLex, MonoOrder::DegRevLex] {
        let ctx = MPolyCtx::with_bits(3, ord, 8);
        let a = random_poly(&ctx, &arena, 30, 20, 11 + ord as u64);
        let b = random_poly(&ctx, &arena, 25, 20, 99 + ord as u64);

        let naive = mul_naive(&a, &b, &arena);
        let johnson = mul_johnson(&a, &b, &arena);
        let threaded = mul_johnson_threaded(&a, &b, &arena);
        let array = mul_array(&a, &b, &arena);

        assert_poly_eq(&naive, &johnson, &arena, "sparse johnson");
        assert_poly_eq(&naive, &threaded, &arena, "sparse threaded");
        assert_poly_eq(&naive, &array, &arena, "sparse array");
    }
}

#[test]
fn mul_algorithms_agree_dense_all_orderings() {
    let arena = Arena::new(8);
    for ord in [MonoOrder::Lex, MonoOrder::DegLex, MonoOrder::DegRevLex] {
        let ctx = MPolyCtx::with_bits(3, ord, 8);
        let a = grid_poly(&ctx, &arena, 4, 7 + ord as u64);
        let b = grid_poly(&ctx, &arena, 4, 13 + ord as u64);
        assert_eq!(a.len(), 125);
        let naive = mul_naive(&a, &b, &arena);
        let johnson = mul_johnson(&a, &b, &arena);
        let array = mul_array(&a, &b, &arena);
        assert_poly_eq(&naive, &johnson, &arena, "dense johnson");
        assert_poly_eq(&naive, &array, &arena, "dense array");
    }
}

#[test]
fn lex_sliced_array_matches_johnson_across_variable_counts() {
    let arena = Arena::new(8);
    for (nvars, max_exp, seed) in [(2usize, 8u64, 31u64), (3, 6, 32), (4, 4, 33), (5, 3, 34)] {
        let ctx = MPolyCtx::new(nvars, MonoOrder::Lex);
        let a = grid_poly(&ctx, &arena, max_exp, seed);
        let b = grid_poly(&ctx, &arena, max_exp, seed + 100);
        assert!(
            lex_sliced_eligible(&a, &b),
            "nvars={nvars} must use the sliced Lex accumulator"
        );

        let amax = a.max_per_var();
        let bmax = b.max_per_var();
        assert!(amax[0] as u128 + bmax[0] as u128 + 1 <= MAX_LEX_SIZE);
        let mut rest: u128 = 1;
        for k in 1..nvars {
            rest *= amax[k] as u128 + bmax[k] as u128 + 1;
        }
        assert!(rest <= MAX_ARRAY_SIZE, "rest volume {rest}");

        let sliced = mul_array(&a, &b, &arena);
        let heap = mul_johnson(&a, &b, &arena);
        assert_eq!(sliced.len(), heap.len(), "nvars={nvars} term count");
        assert_eq!(sliced.exps, heap.exps, "nvars={nvars} exponents");
        assert_eq!(sliced.coeffs, heap.coeffs, "nvars={nvars} coefficients");
    }
}

#[test]
fn lex_sliced_random_products_match_johnson() {
    let arena = Arena::new(8);
    for (nvars, max_exp, terms, seed) in [
        (2usize, 20u64, 80usize, 41u64),
        (3, 8, 90, 42),
        (4, 4, 60, 43),
        (5, 3, 50, 44),
    ] {
        let ctx = MPolyCtx::new(nvars, MonoOrder::Lex);
        let a = random_poly(&ctx, &arena, terms, max_exp, seed);
        let b = random_poly(&ctx, &arena, terms, max_exp, seed + 100);
        assert!(lex_sliced_eligible(&a, &b), "nvars={nvars}");
        let sliced = mul_array(&a, &b, &arena);
        let heap = mul_johnson(&a, &b, &arena);
        assert_eq!(sliced.len(), heap.len(), "nvars={nvars} term count");
        assert_eq!(sliced.exps, heap.exps, "nvars={nvars} exponents");
        assert_eq!(sliced.coeffs, heap.coeffs, "nvars={nvars} coefficients");
    }
}

#[test]
fn lex_slicing_respects_the_flint_limits() {
    let arena = Arena::new(4);
    // A single variable has no remaining dimensions to slice.
    let univariate = MPolyCtx::new(1, MonoOrder::Lex);
    let a = random_poly(&univariate, &arena, 40, 30, 51);
    let b = random_poly(&univariate, &arena, 40, 30, 52);
    assert!(!lex_sliced_eligible(&a, &b));
    assert_eq!(
        mul_array(&a, &b, &arena).exps,
        mul_johnson(&a, &b, &arena).exps
    );

    // Main-variable multiplier above MAX_LEX_SIZE: the sliced path declines,
    // but the flat Lex array still handles the small product.
    let wide = MPolyCtx::with_bits(1, MonoOrder::Lex, 16);
    let a = random_poly(&wide, &arena, 40, (MAX_LEX_SIZE as u64) + 10, 53);
    let b = random_poly(&wide, &arena, 40, (MAX_LEX_SIZE as u64) + 10, 54);
    assert!(!lex_sliced_eligible(&a, &b));
    assert_eq!(
        mul_array(&a, &b, &arena).exps,
        mul_johnson(&a, &b, &arena).exps
    );
}

#[test]
fn threaded_matches_single_threaded() {
    let arena = Arena::new(8);
    for ord in [MonoOrder::Lex, MonoOrder::DegRevLex] {
        let ctx = MPolyCtx::with_bits(2, ord, 8);
        let a = grid_poly(&ctx, &arena, 25, 3 + ord as u64);
        let b = grid_poly(&ctx, &arena, 25, 5 + ord as u64);
        assert!(a.len() >= 512);
        let naive = mul_naive(&a, &b, &arena);
        let johnson = mul_johnson(&a, &b, &arena);
        let threaded = mul_johnson_threaded(&a, &b, &arena);
        let array = mul_array(&a, &b, &arena);
        assert_poly_eq(&naive, &johnson, &arena, "676 johnson");
        assert_poly_eq(&naive, &threaded, &arena, "676 threaded");
        assert_poly_eq(&naive, &array, &arena, "676 array");
    }
}

#[test]
fn bit_width_auto_upgrades() {
    let arena = Arena::new(8);
    let one = Coeff8::from_small_int(1).unwrap();

    // 8 bits -> 16 bits: 100 + 100 = 200 > 127.
    let ctx8 = MPolyCtx::with_bits(2, MonoOrder::DegRevLex, 8);
    let mut a = MPoly::new(ctx8.clone());
    a.push_term(&ctx8.pack(&[100, 0]), one);
    let mut b = MPoly::new(ctx8.clone());
    b.push_term(&ctx8.pack(&[100, 0]), one);
    let r = mul_johnson(&a, &b, &arena);
    assert_eq!(r.bits, 16);
    assert_eq!(r.ctx.unpack_vec(r.exps_of(0)), vec![200, 0]);
    let r2 = mul_array(&a, &b, &arena);
    assert_eq!(r2.bits, 16);
    assert_poly_eq(&r, &r2, &arena, "upgrade 8->16");

    // 16 bits -> 21 bits: 20000 + 20000 = 40000 > 32767.
    let ctx16 = MPolyCtx::with_bits(1, MonoOrder::Lex, 16);
    let mut a = MPoly::new(ctx16.clone());
    a.push_term(&ctx16.pack(&[20_000]), one);
    let mut b = MPoly::new(ctx16.clone());
    b.push_term(&ctx16.pack(&[20_000]), one);
    let r = mul_johnson(&a, &b, &arena);
    assert_eq!(r.bits, 21);
    assert_eq!(r.ctx.unpack_vec(r.exps_of(0)), vec![40_000]);

    // Degree field overflow: 60+60 in each variable, total degree 240 > 127.
    let ctxd = MPolyCtx::with_bits(2, MonoOrder::DegLex, 8);
    let mut a = MPoly::new(ctxd.clone());
    a.push_term(&ctxd.pack(&[60, 60]), one);
    let mut b = MPoly::new(ctxd.clone());
    b.push_term(&ctxd.pack(&[60, 60]), one);
    let r = mul_johnson(&a, &b, &arena);
    assert_eq!(r.bits, 16);
    assert_eq!(r.ctx.unpack_vec(r.exps_of(0)), vec![120, 120]);
}

#[test]
fn nmod_multiplication_agrees() {
    let arena = Arena::new(8);
    let m = Nmod::new(998_244_353);
    for ord in [MonoOrder::Lex, MonoOrder::DegLex, MonoOrder::DegRevLex] {
        let ctx = MPolyCtx::with_bits(3, ord, 8);
        let a = random_poly(&ctx, &arena, 24, 12, 21 + ord as u64);
        let b = random_poly(&ctx, &arena, 27, 12, 31 + ord as u64);
        let an = NmodMPoly::from_mpoly(&a, m, &arena).unwrap();
        let bn = NmodMPoly::from_mpoly(&b, m, &arena).unwrap();
        let naive = mul_naive_nmod(&an, &bn);
        let johnson = mul_johnson_nmod(&an, &bn);
        let threaded = mul_johnson_threaded_nmod(&an, &bn);
        let array = mul_array_nmod(&an, &bn);
        assert_poly_eq_nmod(&naive, &johnson, "nmod johnson");
        assert_poly_eq_nmod(&naive, &threaded, "nmod threaded");
        assert_poly_eq_nmod(&naive, &array, "nmod array");
    }

    // Large polys trigger the actual threaded partition.
    let ctx = MPolyCtx::with_bits(2, MonoOrder::DegRevLex, 8);
    let a = grid_poly(&ctx, &arena, 24, 111);
    let b = grid_poly(&ctx, &arena, 24, 222);
    let an = NmodMPoly::from_mpoly(&a, m, &arena).unwrap();
    let bn = NmodMPoly::from_mpoly(&b, m, &arena).unwrap();
    let naive = mul_naive_nmod(&an, &bn);
    let threaded = mul_johnson_threaded_nmod(&an, &bn);
    assert_poly_eq_nmod(&naive, &threaded, "nmod large threaded");
}

#[test]
fn negative_rational_coefficients_reduce_mod_p() {
    let arena = Arena::new(8);
    let ctx = MPolyCtx::with_bits(2, MonoOrder::Lex, 8);
    let mut p = MPoly::new(ctx.clone());
    p.push_term(&ctx.pack(&[1, 0]), Coeff8::from_small_int(-3).unwrap());
    p.push_term(
        &ctx.pack(&[0, 1]),
        Coeff8::from_rat_i128(1, 2, &arena.base_big).unwrap(),
    );
    p.normalize(&arena);
    let m = Nmod::new(998_244_353);
    let q = NmodMPoly::from_mpoly(&p, m, &arena).unwrap();
    // -3 mod p and 1/2 mod p
    let inv2 = m.inv(2).unwrap();
    let mut found_neg = false;
    let mut found_half = false;
    for i in 0..q.len() {
        let vars = q.ctx.unpack_vec(q.exps_of(i));
        if vars == vec![1, 0] {
            assert_eq!(q.coeffs[i], m.neg(3));
            found_neg = true;
        } else if vars == vec![0, 1] {
            assert_eq!(q.coeffs[i], inv2);
            found_half = true;
        }
    }
    assert!(found_neg && found_half);
}

#[test]
fn from_dag_roundtrip_and_errors() {
    let arena = Arena::new(8);
    let x = {
        let s = arena.symbol("x");
        arena.intern_sym(RegionKind::Base, s)
    };
    let y = {
        let s = arena.symbol("y");
        arena.intern_sym(RegionKind::Base, s)
    };
    let z = {
        let s = arena.symbol("z");
        arena.intern_sym(RegionKind::Base, s)
    };
    let t = {
        let s = arena.symbol("t");
        arena.intern_sym(RegionKind::Base, s)
    };
    let gens = [x, y, z, t];
    let one = arena.int(RegionKind::Base, 1);
    let sum = arena.add(RegionKind::Base, &[one, x, y, z, t]);
    let three = arena.int(RegionKind::Base, 3);
    let expr = arena.pow(RegionKind::Base, sum, three);

    let p = MPoly::from_dag(&arena, expr, &gens, MonoOrder::DegRevLex).unwrap();
    assert_eq!(p.len(), 35, "(1+x+y+z+t)^3 has 35 terms");
    let dag = p.to_dag(&arena, RegionKind::Base, &gens);
    let p2 = MPoly::from_dag(&arena, dag, &gens, MonoOrder::DegRevLex).unwrap();
    assert_poly_eq(&p, &p2, &arena, "dag roundtrip");

    let m = Nmod::new(998_244_353);
    let np = NmodMPoly::from_dag(&arena, expr, &gens, MonoOrder::DegRevLex, m).unwrap();
    let np2 = NmodMPoly::from_mpoly(&p, m, &arena).unwrap();
    assert_poly_eq_nmod(&np, &np2, "nmod dag reduction");

    // Addition consistency (x+y) + (y+z) = x + 2y + z.
    let a = random_poly(&MPolyCtx::with_bits(3, MonoOrder::Lex, 8), &arena, 20, 5, 1);
    let b = random_poly(&MPolyCtx::with_bits(3, MonoOrder::Lex, 8), &arena, 20, 5, 2);
    let s1 = add_polys(&a, &b, &arena);
    let s2 = add_polys(&b, &a, &arena);
    assert_poly_eq(&s1, &s2, &arena, "add commutativity");

    let non_poly = arena.fun(RegionKind::Base, zym_core::FunKind::Sin, &[x]);
    assert!(matches!(
        MPoly::from_dag(&arena, non_poly, &gens, MonoOrder::Lex),
        Err(PolyError::NonPolynomial)
    ));
}

#[test]
fn monomial_operations_single_and_multi_word() {
    let mut rng = Lcg::new(0xABCD_1234);
    for (nvars, bits) in [(3usize, 8u8), (10usize, 8u8), (3, 21)] {
        let ctx = MPolyCtx::with_bits(nvars, MonoOrder::Lex, bits);
        let max = (1u64 << (bits - 1)) - 1;
        for _ in 0..2000 {
            let a_vars: Vec<u64> = (0..nvars).map(|_| rng.below(max + 1)).collect();
            let b_vars: Vec<u64> = (0..nvars).map(|_| rng.below(max + 1)).collect();
            let a = ctx.pack(&a_vars);
            let b = ctx.pack(&b_vars);
            assert_eq!(a.len(), ctx.words_per_exp);

            let sum = monomial_add(&ctx, &a, &b);
            let mut expect_sum = vec![0u64; nvars];
            let mut overflow = false;
            for k in 0..nvars {
                let s = a_vars[k] + b_vars[k];
                if s >= (1u64 << (bits - 1)) {
                    overflow = true;
                }
                expect_sum[k] = s;
            }
            if !overflow {
                assert_eq!(ctx.unpack_vec(&sum), expect_sum);
                assert!(!monomial_overflows(&ctx, &sum));
            } else {
                assert!(monomial_overflows(&ctx, &sum));
            }

            if !overflow {
                let diff = monomial_sub(&ctx, &sum, &a);
                assert_eq!(ctx.unpack_vec(&diff), b_vars);
            }

            // Divisibility is field-wise <=.
            let divides = a_vars.iter().zip(&b_vars).all(|(&x, &y)| x >= y);
            assert_eq!(monomial_divides(&ctx, &a, &b), divides);

            let mx = monomial_max(&ctx, &a, &b);
            let mn = monomial_min(&ctx, &a, &b);
            let expect_mx: Vec<u64> = a_vars
                .iter()
                .zip(&b_vars)
                .map(|(&x, &y)| x.max(y))
                .collect();
            let expect_mn: Vec<u64> = a_vars
                .iter()
                .zip(&b_vars)
                .map(|(&x, &y)| x.min(y))
                .collect();
            assert_eq!(ctx.unpack_vec(&mx), expect_mx);
            assert_eq!(ctx.unpack_vec(&mn), expect_mn);

            // Lex order: compare x_0 first, then x_1, ...
            let ref_cmp = a_vars.cmp(&b_vars);
            assert_eq!(monomial_cmp(&ctx, &a, &b), ref_cmp);
        }
    }
}

#[test]
fn degrevlex_ordering_is_degree_then_reverse_lex() {
    let ctx = MPolyCtx::with_bits(3, MonoOrder::DegRevLex, 8);
    let p1 = ctx.pack(&[1, 1, 0]); // x y
    let p2 = ctx.pack(&[2, 0, 0]); // x^2
    let p3 = ctx.pack(&[0, 2, 0]); // y^2
    let p4 = ctx.pack(&[0, 0, 2]); // z^2
                                   // Same total degree: reverse-lex means the monomial with the largest
                                   // exponent in the *last* variable is smallest, so x^2 > xy > y^2 > z^2.
    assert!(monomial_cmp(&ctx, &p2, &p1).is_gt());
    assert!(monomial_cmp(&ctx, &p1, &p3).is_gt());
    assert!(monomial_cmp(&ctx, &p3, &p4).is_gt());
    // Higher total degree is always greater.
    let high = ctx.pack(&[2, 1, 0]);
    assert!(monomial_cmp(&ctx, &high, &p2).is_gt());
}

#[test]
fn nmod_scalar_mul_matches_per_term_product() {
    let arena = Arena::new(8);
    let ctx = MPolyCtx::with_bits(2, MonoOrder::DegRevLex, 8);
    let m = Nmod::new(998_244_353);
    let p = random_poly(&ctx, &arena, 30, 6, 0x5C01);
    let ap = NmodMPoly::from_mpoly(&p, m, &arena).unwrap();
    for &scalar in &[0u64, 1, 2, 7, 123_456, m.n - 1] {
        let expected: Vec<u64> = ap.coeffs.iter().map(|&c| m.mul(c, scalar % m.n)).collect();
        let got = ap.scalar_mul(scalar);
        let mut nonzero_expected = Vec::new();
        for (i, &c) in expected.iter().enumerate() {
            if c != 0 {
                nonzero_expected.push((ap.exps_of(i).to_vec(), c));
            }
        }
        assert_eq!(got.len(), nonzero_expected.len(), "scalar {scalar} len");
        for (i, (exps, c)) in nonzero_expected.iter().enumerate() {
            assert_eq!(got.exps_of(i), exps.as_slice(), "scalar {scalar} exps");
            assert_eq!(got.coeffs[i], *c, "scalar {scalar} coeff");
        }
        let mut assigned = ap.clone();
        assigned.scalar_mul_assign(scalar);
        assert_poly_eq_nmod(&assigned, &ap.scalar_mul(scalar), "scalar_mul_assign");
    }
}

#[test]
fn nmod_router_routes_dense_products_to_kronecker() {
    let arena = Arena::new(8);
    let prime = *zym_poly::fft::primes::NttPrime30::by_p(469_762_049).unwrap();
    let m = Nmod::new(prime.p as u64);
    let ctx = MPolyCtx::with_bits(3, MonoOrder::DegRevLex, 8);
    let a = grid_poly(&ctx, &arena, 3, 0x1234);
    let b = grid_poly(&ctx, &arena, 3, 0x5678);
    let an = NmodMPoly::from_mpoly(&a, m, &arena).unwrap();
    let bn = NmodMPoly::from_mpoly(&b, m, &arena).unwrap();

    assert!(
        kronecker_prime(&an, &bn).is_some(),
        "dense 30-bit-prime product must be Kronecker-eligible"
    );
    let got = mul_nmod(&an, &bn);
    let expected = mul_naive_nmod(&an, &bn);
    assert_poly_eq_nmod(&got, &expected, "kronecker router");

    // A modulus outside the NTT prime table must fall back to the CPU paths.
    let other = Nmod::new(1_000_000_007);
    let ao = NmodMPoly::from_mpoly(&a, other, &arena).unwrap();
    let bo = NmodMPoly::from_mpoly(&b, other, &arena).unwrap();
    assert!(kronecker_prime(&ao, &bo).is_none());
    assert_poly_eq_nmod(
        &mul_nmod(&ao, &bo),
        &mul_naive_nmod(&ao, &bo),
        "non-NTT prime fallback",
    );
}

#[test]
fn array_eligibility_uses_single_word_and_flint_caps() {
    // FLINT's ordering split plus the 64 MiB single-allocation ceiling.
    assert_eq!(
        max_dense_volume(MonoOrder::DegLex, 8),
        MAX_DENSE_VOLUME_DEG_ORDER
    );
    assert_eq!(
        max_dense_volume(MonoOrder::DegRevLex, 8),
        MAX_DENSE_VOLUME_DEG_ORDER
    );
    assert_eq!(max_dense_volume(MonoOrder::Lex, 8), MAX_DENSE_BYTES / 8);
    assert!(max_dense_volume(MonoOrder::Lex, 8) > MAX_DENSE_VOLUME_DEG_ORDER);
    assert_eq!(max_dense_volume(MonoOrder::Lex, 16), MAX_DENSE_BYTES / 16);
    assert_eq!(max_dense_volume(MonoOrder::Lex, 24), MAX_DENSE_BYTES / 24);
    assert_eq!(MAX_DENSE_VOLUME_LEX, 50_000_000);

    // 9 variables at 8 bits needs two 64-bit words even though `bits` stays
    // below the old `bits <= 37` proxy; the array path must refuse it.
    let ctx = MPolyCtx::with_bits(9, MonoOrder::Lex, 8);
    assert!(ctx.words_per_exp > 1);
    let mut vars = [0u64; 9];
    vars[0] = 1;
    let exp = ctx.pack(&vars);
    let one = Coeff8::from_small_int(1).unwrap();
    let mut a = MPoly::new(ctx.clone());
    let mut b = MPoly::new(ctx.clone());
    a.push_term(&exp, one);
    b.push_term(&exp, one);
    a.normalize(&Arena::new(8));
    b.normalize(&Arena::new(8));
    assert!(!array_eligible(&a, &b));
    let m = Nmod::new(998_244_353);
    let an = NmodMPoly::from_mpoly(&a, m, &a_arena()).unwrap();
    let bn = NmodMPoly::from_mpoly(&b, m, &a_arena()).unwrap();
    assert!(!array_eligible_nmod(&an, &bn));
}

fn a_arena() -> Arena {
    Arena::new(8)
}

#[test]
fn mul_with_backend_dispatches_large_sparse_products() {
    use std::cell::Cell;
    use zym_poly::fft::primes::NttPrime30;
    use zym_poly::mul::NmodMulBackend;

    struct MockBackend {
        calls: Cell<usize>,
        accelerated: bool,
    }
    impl NmodMulBackend for MockBackend {
        fn sparse_mul(
            &self,
            a: &NmodMPoly,
            b: &NmodMPoly,
            _prime: &NttPrime30,
        ) -> Option<NmodMPoly> {
            self.calls.set(self.calls.get() + 1);
            Some(mul_naive_nmod(a, b))
        }
        fn is_accelerated(&self) -> bool {
            self.accelerated
        }
    }

    let arena = Arena::new(8);
    let prime = NttPrime30::by_p(469_762_049).unwrap();
    let m = Nmod::new(prime.p as u64);
    let ctx = MPolyCtx::with_bits(3, MonoOrder::DegRevLex, 16);
    let a = random_poly(&ctx, &arena, 90, 40, 0x0BAD);
    let b = random_poly(&ctx, &arena, 80, 40, 0x0F00);
    let an = NmodMPoly::from_mpoly(&a, m, &arena).unwrap();
    let bn = NmodMPoly::from_mpoly(&b, m, &arena).unwrap();
    let expected = mul_naive_nmod(&an, &bn);

    let backend = MockBackend {
        calls: Cell::new(0),
        accelerated: true,
    };
    let got = an.mul_with_backend(&bn, &backend);
    assert_eq!(backend.calls.get(), 1, "large sparse product must dispatch");
    assert_poly_eq_nmod(&got, &expected, "mock backend result");

    // A non-accelerated backend is never consulted.
    let skipped = MockBackend {
        calls: Cell::new(0),
        accelerated: false,
    };
    let got = an.mul_with_backend(&bn, &skipped);
    assert_eq!(skipped.calls.get(), 0);
    assert_poly_eq_nmod(&got, &expected, "CPU fallback result");

    // Small products also stay on the CPU router.
    let small_a = random_poly(&ctx, &arena, 8, 5, 1);
    let small_b = random_poly(&ctx, &arena, 7, 5, 2);
    let san = NmodMPoly::from_mpoly(&small_a, m, &arena).unwrap();
    let sbn = NmodMPoly::from_mpoly(&small_b, m, &arena).unwrap();
    let _ = san.mul_with_backend(&sbn, &backend);
    assert_eq!(backend.calls.get(), 1, "small product must not dispatch");
}

#[test]
fn degree_sliced_array_matches_johnson_across_variable_counts() {
    // Regression coverage for the DegLex/DegRevLex degree-sliced accumulator:
    // 2 to 5 variables, both the exact `MPoly` and modular `NmodMPoly` paths,
    // compared against the Johnson heap.
    let arena = Arena::new(8);
    let m = Nmod::new(998_244_353);
    for ord in [MonoOrder::DegLex, MonoOrder::DegRevLex] {
        for (nvars, max_exp, terms, seed) in [
            (2usize, 12u64, 100usize, 0x51u64),
            (3, 8, 140, 0x52),
            (4, 5, 160, 0x53),
            (5, 3, 120, 0x54),
        ] {
            let ctx = MPolyCtx::new(nvars, ord);
            let a = random_poly(&ctx, &arena, terms, max_exp, seed);
            let b = random_poly(&ctx, &arena, terms, max_exp, seed + 100);
            let heap = mul_johnson(&a, &b, &arena);
            let sliced = mul_array(&a, &b, &arena);
            assert_poly_eq(&heap, &sliced, &arena, "exact degree-sliced");

            let an = NmodMPoly::from_mpoly(&a, m, &arena).unwrap();
            let bn = NmodMPoly::from_mpoly(&b, m, &arena).unwrap();
            let heap = mul_johnson_nmod(&an, &bn);
            let sliced = mul_array_nmod(&an, &bn);
            assert_poly_eq_nmod(&heap, &sliced, "nmod degree-sliced");
        }
    }
}

fn scaled_grid_poly(
    ctx: &MPolyCtx,
    arena: &Arena,
    rows: u64,
    cols: u64,
    coeff: i64,
    scale: i64,
) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..rows {
        for j in 0..cols {
            vars[0] = i;
            vars[1] = j;
            let c = coeff.wrapping_add(scale.wrapping_mul((i * cols + j) as i64));
            if c != 0 {
                p.push_term(&ctx.pack(&vars), Coeff8::from_small_int(c).unwrap());
            }
        }
    }
    p.normalize(arena);
    p
}

/// The accumulator-width dispatch is a single budget, so these three tests
/// pin the boundaries: i64 accumulator, i64 overflow but i128-safe, and past
/// i128 (which must fall back to the generic exact path).
#[test]
fn array_i64_accumulator_matches_johnson() {
    let arena = Arena::new(4);
    let ctx = MPolyCtx::new(2, MonoOrder::DegRevLex);
    // max|a| = max|b| ≈ 2^20, 25 products/cell -> 2^45, well inside i64.
    let a = scaled_grid_poly(&ctx, &arena, 5, 5, 1 << 20, 3);
    let b = scaled_grid_poly(&ctx, &arena, 5, 5, (1 << 20) - 1, -5);
    let heap = mul_johnson(&a, &b, &arena);
    let array = mul_array(&a, &b, &arena);
    assert_poly_eq(&heap, &array, &arena, "i64 accumulator");
}

#[test]
fn array_i128_accumulator_matches_johnson() {
    let arena = Arena::new(4);
    let ctx = MPolyCtx::new(2, MonoOrder::DegRevLex);
    // Products are ≈ 2^80 and cells receive up to 25 of them: above i64,
    // below i128.
    let a = scaled_grid_poly(&ctx, &arena, 5, 5, 1 << 40, 7);
    let b = scaled_grid_poly(&ctx, &arena, 5, 5, (1 << 40) - 3, -11);
    let heap = mul_johnson(&a, &b, &arena);
    let array = mul_array(&a, &b, &arena);
    assert_poly_eq(&heap, &array, &arena, "i128 accumulator");
}

#[test]
fn array_past_i128_budget_falls_back_exactly() {
    let arena = Arena::new(4);
    let ctx = MPolyCtx::new(2, MonoOrder::DegRevLex);
    // 16 terms per side with coefficients at the inline limit: a cell can
    // receive 16 products of ≈ 2^124, i.e. the budget exceeds i128::MAX and
    // the router must use the generic exact fallback.
    let max = Coeff8::COEFF_MAX;
    let a = scaled_grid_poly(&ctx, &arena, 4, 4, max, -1);
    let b = scaled_grid_poly(&ctx, &arena, 4, 4, max - 1, -3);
    let heap = mul_johnson(&a, &b, &arena);
    let array = mul_array(&a, &b, &arena);
    assert_poly_eq(&heap, &array, &arena, "post-i128 fallback");
    // Every coefficient is genuinely past the 128-bit budget.
    assert!(array.coeffs.iter().any(|c| c.is_big()
        && c.to_string_value(&arena.base_big)
            .trim_start_matches('-')
            .len()
            > 30));
}

#[test]
fn exact_single_prime_ntt_matches_johnson_and_falls_back() {
    let arena = Arena::new(8);
    // Small coefficients keep 2*len*max_a*max_b below the 30-bit prime and
    // route through the new exact single-prime NTT; the large-coefficient
    // case exceeds that bound and must fall back to Kronecker/Johnson.
    for (len, coeff_max) in [
        (300usize, 50i64),
        (500, 50),
        (700, 50),
        (1000, 50),
        (2000, 50),
        (500, 30_000),
    ] {
        let base = MPolyCtx::new(1, MonoOrder::DegRevLex);
        let bits = base.bits_for_max(&[(2 * len) as u64]);
        let ctx = MPolyCtx::with_bits(1, MonoOrder::DegRevLex, bits);
        let mut rng = Lcg::new(0x9E37_0000 + len as u64);
        let mut build = || {
            let mut p = MPoly::new(ctx.clone());
            let span = (2 * coeff_max + 1) as u64;
            for e in 0..len {
                let c = (rng.below(span) as i64) - coeff_max;
                if c != 0 {
                    p.push_term(&ctx.pack(&[e as u64]), Coeff8::from_small_int(c).unwrap());
                }
            }
            p.normalize(&arena);
            p
        };
        let a = build();
        let b = build();
        let want = mul_johnson(&a, &b, &arena);
        let got = zym_poly::mul(&a, &b, &arena);
        assert_poly_eq(&want, &got, &arena, &format!("len={len} coeff={coeff_max}"));
    }
}

/// P1-12: `mul_naive` must widen the exponent field when the product degree
/// would touch the 8-bit guard bit (the same repack the production router
/// performs).
#[test]
fn mul_naive_repacks_guard_field_overflow() {
    let arena = Arena::new(8);
    let ctx = MPolyCtx::with_bits(1, MonoOrder::DegLex, 8);
    let mut a = MPoly::new(ctx.clone());
    let mut b = MPoly::new(ctx.clone());
    for i in 0..101u64 {
        a.push_term(&ctx.pack(&[i]), Coeff8::from_small_int_const(1));
        b.push_term(&ctx.pack(&[i + 1]), Coeff8::from_small_int_const(1));
    }
    a.normalize(&arena);
    b.normalize(&arena);
    assert_eq!(a.bits, 8);
    assert_eq!(b.bits, 8);

    let naive = mul_naive(&a, &b, &arena);
    let array = mul_array(&a, &b, &arena);
    assert_eq!(naive.bits, 16, "degree-201 product needs a 16-bit field");
    assert_poly_eq(&naive, &array, &arena, "mul_naive repack");
}
