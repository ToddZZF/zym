//! Regression tests for the S6 dense-kernel fixes: the single-word packing
//! fast paths, the modular `u64`-product scatter, and the tightened exponent
//! bit budget.

use std::collections::HashSet;
use std::mem::size_of;

use zym_core::{Arena, Coeff8, Nmod, Node8};
use zym_poly::{
    add_polys, add_polys_nmod, mul, mul_array_nmod, mul_johnson, mul_naive_nmod, MPoly, MPolyCtx,
    NmodMPoly, Ordering as MonoOrder, BIT_WIDTHS,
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
        // Use high bits: LCG low bits have a short period.
        (self.next() >> 32) % n.max(1)
    }
}

fn random_poly(ctx: &MPolyCtx, arena: &Arena, terms: usize, max_exp: u64, seed: u64) -> MPoly {
    let mut rng = Lcg::new(seed);
    let mut seen: HashSet<Vec<u64>> = HashSet::new();
    let mut p = MPoly::with_capacity(ctx.clone(), terms);
    let mut vars = vec![0u64; ctx.nvars];
    let mut guard = 0usize;
    while p.len() < terms && guard < terms * 400 + 1000 {
        guard += 1;
        for v in vars.iter_mut() {
            *v = rng.below(max_exp + 1);
        }
        if !seen.insert(vars.clone()) {
            continue;
        }
        let c = (rng.below(9) + 1) as i64;
        p.push_term(&ctx.pack(&vars), Coeff8::from_small_int(c).unwrap());
    }
    p.normalize(arena);
    p
}

/// `(1 + x_0 + ... + x_{n-1})^d` built by repeated squaring, i.e. the exact
/// Fateman operand shape.
fn fateman_like(ctx: &MPolyCtx, arena: &Arena, d: u32) -> MPoly {
    let mut f = MPoly::constant(ctx, Coeff8::ONE);
    for v in 0..ctx.nvars {
        let mut vars = vec![0u64; ctx.nvars];
        vars[v] = 1;
        let term = MPoly::term_from_vars(ctx, &vars, Coeff8::ONE);
        f = add_polys(&f, &term, arena);
    }
    let mut acc = MPoly::constant(ctx, Coeff8::ONE);
    let mut base = f;
    let mut exp = d;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mul(&acc, &base, arena);
        }
        exp >>= 1;
        if exp > 0 {
            base = mul(&base, &base, arena);
        }
    }
    acc
}

#[test]
fn node_and_coefficient_stay_one_word() {
    assert_eq!(size_of::<Node8>(), 8);
    assert_eq!(size_of::<Coeff8>(), 8);
}

/// `pack_into`/`unpack` must agree with the allocating `pack` at every
/// supported width, for both the single-word fast path and the multi-word
/// generic path.
#[test]
fn pack_into_and_unpack_round_trip() {
    let mut rng = Lcg::new(0x5eed);
    for ord in [MonoOrder::Lex, MonoOrder::DegLex, MonoOrder::DegRevLex] {
        for bits in BIT_WIDTHS {
            // 1..=4 variables stay single-word at every width; 9 variables at
            // 8 bits additionally covers the multi-word path that shares the
            // precomputed word/shift tables.
            for nvars in [1usize, 2, 3, 4, 9] {
                let ctx = MPolyCtx::with_bits(nvars, ord, bits);
                let single = ctx.words_per_exp == 1;
                let limit = ctx.max_stored_exp();
                // Keep every field (and the degree sum) well below the guard
                // bit so the pack preconditions hold by construction.
                let cap = (limit / (nvars as u64 + 1)).max(1);
                let mut vars = vec![0u64; nvars];
                let mut out = vec![u64::MAX; ctx.words_per_exp];
                let mut back = vec![0u64; nvars];
                for _ in 0..64 {
                    // Poisoning `out` proves the fast path overwrites the word
                    // instead of OR-ing into stale bits.
                    out.fill(u64::MAX);
                    let mut degree = 0u64;
                    for v in vars.iter_mut() {
                        *v = rng.below(cap);
                        degree += *v;
                    }
                    if ord.has_degree_field() && degree >= limit {
                        continue;
                    }
                    ctx.pack_into(&vars, &mut out);
                    assert_eq!(
                        out,
                        ctx.pack(&vars),
                        "pack_into mismatch: nvars={nvars} bits={bits} ord={ord:?}"
                    );
                    if single {
                        assert_eq!(
                            ctx.pack_word(&vars),
                            out[0],
                            "pack_word mismatch: nvars={nvars} bits={bits} ord={ord:?}"
                        );
                    }
                    ctx.unpack(&out, &mut back);
                    assert_eq!(
                        back, vars,
                        "unpack mismatch: nvars={nvars} bits={bits} ord={ord:?}"
                    );
                    if ord.has_degree_field() {
                        assert_eq!(ctx.degree_of(&out), degree, "degree field");
                    } else {
                        assert_eq!(ctx.degree_of(&out), 0);
                    }
                }
            }
        }
    }
}

/// The tightened budget must not change the product: a `d = 16` Fateman
/// product, which the old sum-only bound pushed to 16-bit fields, must match
/// the same kernel run on explicitly 16-bit (two-word) operands.
#[test]
fn tightened_budget_keeps_bit_identical_results() {
    let arena = Arena::new(8);
    let ctx = MPolyCtx::with_bits(4, MonoOrder::DegRevLex, 8);
    let m = Nmod::new(998_244_353);
    let f16 = fateman_like(&ctx, &arena, 16);
    let a = NmodMPoly::from_mpoly(&f16, m, &arena).unwrap();
    // f + 1, the Fateman benchmark's right operand.
    let fp1 = add_polys_nmod(&a, &NmodMPoly::one(&ctx, m), m);

    let narrow = mul_array_nmod(&a, &fp1);
    assert_eq!(narrow.bits, 8, "d=32 product must stay single-word");
    let wide = mul_array_nmod(&a.repack(16), &fp1.repack(16));
    assert_eq!(
        wide.bits, 16,
        "explicitly repacked operands stay at 16 bits"
    );
    assert!(wide.words_per_exp > 1);
    let wide = wide.repack(8);
    assert_eq!(narrow.exps, wide.exps);
    assert_eq!(narrow.coeffs, wide.coeffs);
}

/// The tightened budget must keep wide but low-degree products at their
/// current single-word width, and still upgrade when a field genuinely
/// overflows.
#[test]
fn wide_low_degree_products_keep_their_packing() {
    // Fateman d = 16 and d = 20: the per-variable sum bound (4 * 2d) exceeds
    // the guarded 8-bit field, but the real bounds are 2d per variable and 2d
    // for the total degree.
    let ctx = MPolyCtx::with_bits(4, MonoOrder::DegRevLex, 8);
    for d in [16u64, 20, 40] {
        let maxima = [d; 4];
        assert_eq!(
            ctx.required_bits_for_sums_with_deg(&maxima, &maxima, d, d),
            8,
            "d={d} must not repack to 16 bits"
        );
    }
    // The maxima-only test still bounds the degree by their sum (it has no
    // access to the true degrees), and the old code asked for 16 bits there.
    assert_eq!(ctx.required_bits_for_sums(&[16, 16, 16, 16], &[16; 4]), 16);
    assert_eq!(ctx.bits_for_max(&[32, 32, 32, 32]), 16);
    // A degree field that truly overflows still upgrades: 2 * 120 >= 128.
    let wide = MPolyCtx::with_bits(2, MonoOrder::DegRevLex, 8);
    assert_eq!(
        wide.required_bits_for_sums_with_deg(&[60, 60], &[60, 60], 120, 120),
        16
    );

    let arena = Arena::new(8);
    let f16 = fateman_like(&ctx, &arena, 16);
    assert_eq!(f16.bits, 8, "operand stays single-word");
    let prod = mul(&f16, &f16, &arena);
    assert_eq!(prod.bits, 8, "d=32 product stays single-word");
    // (1+x+y+z+t)^32 has every monomial of total degree <= 32 with positive
    // multinomial coefficients, so its term count is C(36, 4).
    assert_eq!(prod.len(), 58905);
    let coeff_of = |vars: &[u64]| -> Option<i64> {
        let packed = ctx.pack(vars);
        (0..prod.len())
            .find(|&i| prod.exps_of(i) == packed.as_slice())
            .map(|i| prod.coeffs[i].as_small_int().expect("small coefficient"))
    };
    assert_eq!(coeff_of(&[0, 0, 0, 0]), Some(1));
    assert_eq!(coeff_of(&[32, 0, 0, 0]), Some(1));
    assert_eq!(coeff_of(&[16, 16, 0, 0]), Some(601_080_390)); // C(32, 16)
    assert_eq!(coeff_of(&[8, 8, 8, 8]), Some(99_561_092_450_391_000)); // 32!/(8!)^4

    // The upgrade still happens for a genuinely dense-degree product:
    // x^60y^60 squared has degree 240, which does not fit the 8-bit degree
    // field even though each variable exponent (120) does.
    let a = MPoly::term_from_vars(&wide, &[60, 60], Coeff8::ONE);
    let r = mul(&a, &a, &arena);
    assert_eq!(r.bits, 16);
    assert_eq!(r.ctx.unpack_vec(r.exps_of(0)), vec![120, 120]);
}

/// Both modular scatter widths must reproduce the naive product: moduli below
/// `2^32` take the `u64`-product path, larger ones the unreduced `u128` one,
/// and both are reached through the degree-sliced accumulator here.
#[test]
fn modular_scatter_matches_naive_for_narrow_and_wide_moduli() {
    let arena = Arena::new(8);
    for p in [
        998_244_353u64,    // narrow
        4_294_967_291,     // largest prime below 2^32: narrow
        1_099_511_628_211, // 2^40 - 141: wide
    ] {
        let m = Nmod::new(p);
        for ord in [MonoOrder::DegLex, MonoOrder::DegRevLex] {
            let ctx = MPolyCtx::with_bits(4, ord, 8);
            let a = random_poly(&ctx, &arena, 150, 5, 0x51 + ord as u64);
            let b = random_poly(&ctx, &arena, 120, 4, 0x91 + ord as u64);
            let an = NmodMPoly::from_mpoly(&a, m, &arena).unwrap();
            let bn = NmodMPoly::from_mpoly(&b, m, &arena).unwrap();
            let got = mul_array_nmod(&an, &bn);
            let naive = mul_naive_nmod(&an, &bn);
            assert_eq!(got.bits, naive.bits, "p={p} ord={ord:?}");
            assert_eq!(got.exps, naive.exps, "p={p} ord={ord:?}");
            assert_eq!(got.coeffs, naive.coeffs, "p={p} ord={ord:?}");
        }
    }
}

/// The modular accumulator must agree with reducing the exact integer
/// product: this checks the unreduced scatter (and the `u64` product in
/// particular) against exact arithmetic rather than another modular kernel.
#[test]
fn modular_scatter_matches_exact_reduction() {
    let arena = Arena::new(8);
    for p in [998_244_353u64, 4_294_967_291, 1_099_511_628_211] {
        let m = Nmod::new(p);
        let ctx = MPolyCtx::with_bits(3, MonoOrder::DegRevLex, 8);
        let a = random_poly(&ctx, &arena, 90, 4, 0x31);
        let b = random_poly(&ctx, &arena, 70, 3, 0x71);
        let expected = NmodMPoly::from_mpoly(&mul_johnson(&a, &b, &arena), m, &arena).unwrap();
        let an = NmodMPoly::from_mpoly(&a, m, &arena).unwrap();
        let bn = NmodMPoly::from_mpoly(&b, m, &arena).unwrap();
        let got = mul_array_nmod(&an, &bn);
        assert_eq!(got.bits, expected.bits, "p={p}");
        assert_eq!(got.exps, expected.exps, "p={p}");
        assert_eq!(got.coeffs, expected.coeffs, "p={p}");
    }
}
