//! rational-transform and cancellation regressions.
//!
//! Covers the five rational-function changes: the direct `(num, den)` split in
//! `apart`, denominator deduplication in `together`, the integer fraction-free
//! gcd in the dense `apart` arithmetic, the structural pre-cancellation in
//! `cancel`, and the `num_den` fast paths.

use zym_core::{Arena, ExprId, Op, RegionKind, SymbolId};
use zym_rules::{apart, cancel, rat_normal, together};

fn b() -> RegionKind {
    RegionKind::Base
}

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(b(), arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(b(), v)
}

fn rat(arena: &Arena, n: i64, d: i64) -> ExprId {
    arena.rat(b(), n, d)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(b(), args)
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(b(), args)
}

fn pow(arena: &Arena, base: ExprId, e: ExprId) -> ExprId {
    arena.pow(b(), base, e)
}

fn powi(arena: &Arena, base: ExprId, k: i64) -> ExprId {
    pow(arena, base, int(arena, k))
}

fn inv(arena: &Arena, e: ExprId) -> ExprId {
    powi(arena, e, -1)
}

fn x(arena: &Arena) -> ExprId {
    sym(arena, "x")
}

fn var(arena: &Arena) -> SymbolId {
    arena.symbol("x")
}

/// `(2x^2 + 3x + 4) / ((x-1)^2 (x^2+1))` and its denominator.
fn lowest_terms_rational(arena: &Arena) -> (ExprId, ExprId, ExprId) {
    let x = x(arena);
    let num = add(
        arena,
        &[
            mul(arena, &[int(arena, 2), powi(arena, x, 2)]),
            mul(arena, &[int(arena, 3), x]),
            int(arena, 4),
        ],
    );
    let den = mul(
        arena,
        &[
            powi(arena, add(arena, &[x, int(arena, -1)]), 2),
            add(arena, &[powi(arena, x, 2), int(arena, 1)]),
        ],
    );
    (mul(arena, &[num, inv(arena, den)]), num, den)
}

#[test]
fn together_keeps_a_reduced_rational_at_its_own_degree() {
    let arena = Arena::new(8);
    let (expr, num, den) = lowest_terms_rational(&arena);
    // The denominator is already the factored LCM of itself, so the combined
    // form is the input: no expansion of the denominator, no extra reciprocal.
    assert_eq!(together(&arena, expr), expr);
    // And the split it is built from is degree 2 over degree 4, not 14 over 16.
    let poly_deg = |e: ExprId| -> u64 {
        let gens = [x(&arena)];
        let p = zym_poly::mpoly::MPoly::from_dag(&arena, e, &gens, zym_poly::Ordering::Lex)
            .expect("polynomial");
        p.max_per_var()[0]
    };
    assert_eq!(poly_deg(num), 2);
    assert_eq!(poly_deg(den), 4);
}

#[test]
fn apart_of_a_lowest_terms_rational_matches_the_exact_decomposition() {
    let arena = Arena::new(8);
    let (expr, _, _) = lowest_terms_rational(&arena);
    let xv = x(&arena);
    let xm1 = add(&arena, &[xv, int(&arena, -1)]);
    let xp1sq = add(&arena, &[powi(&arena, xv, 2), int(&arena, 1)]);
    // 9/2/(x-1)^2 - 1/(x-1) + (x - 3/2)/(x^2+1)
    let expected = add(
        &arena,
        &[
            mul(&arena, &[rat(&arena, 9, 2), powi(&arena, xm1, -2)]),
            mul(&arena, &[int(&arena, -1), inv(&arena, xm1)]),
            mul(
                &arena,
                &[add(&arena, &[xv, rat(&arena, -3, 2)]), inv(&arena, xp1sq)],
            ),
        ],
    );
    assert_eq!(apart(&arena, expr, var(&arena)), expected);
}

#[test]
fn together_collects_repeated_denominators_once() {
    let arena = Arena::new(8);
    let x = x(&arena);
    let xm1 = add(&arena, &[x, int(&arena, -1)]);
    let xp1 = add(&arena, &[x, int(&arena, 1)]);
    // `(1 + x)/(x-1) + 1/(x+1)`; the `expand` inside `together` splits the
    // first term into `1/(x-1) + x/(x-1)`, so `x-1` is a denominator three
    // times over while it must stay a first power in the LCM.
    let expr = add(
        &arena,
        &[
            mul(
                &arena,
                &[add(&arena, &[int(&arena, 1), x]), inv(&arena, xm1)],
            ),
            inv(&arena, xp1),
        ],
    );
    // (1+x)(x+1) + x(x+1) + (x-1) over the LCM (x-1)(x+1); the canonical
    // `Add` then collects the two `x` terms, so the numerator is built from
    // the per-denominator products.
    let lcm = mul(&arena, &[xm1, xp1]);
    let expected = mul(
        &arena,
        &[
            add(&arena, &[xp1, mul(&arena, &[x, xp1]), xm1]),
            inv(&arena, lcm),
        ],
    );
    assert_eq!(together(&arena, expr), expected);
    // The combined fraction still equals the input.
    assert_eq!(
        cancel(&arena, arena.sub(b(), together(&arena, expr), expr)),
        ExprId::ZERO
    );
}

#[test]
fn cancel_removes_a_cancelling_product_without_a_polynomial_gcd() {
    let arena = Arena::new(8);
    let x = x(&arena);
    let y = sym(&arena, "y");
    let xp1 = add(&arena, &[x, int(&arena, 1)]);
    let yp2 = add(&arena, &[y, int(&arena, 2)]);
    let prod = mul(&arena, &[xp1, yp2]);
    // A product times the inverse of the *product node* does not fold in the
    // canonical `Mul`; only the top-level factor cancellation sees it.
    let expr = mul(&arena, &[prod, inv(&arena, prod)]);
    assert_eq!(arena.op(expr), Op::Mul);
    assert_eq!(cancel(&arena, expr), ExprId::ONE);

    // Partial cancellation: (x+1)(x+2)/(x+1) -> x+2.
    let xp2 = add(&arena, &[x, int(&arena, 2)]);
    let num = mul(&arena, &[xp1, xp2]);
    let partial = mul(&arena, &[num, inv(&arena, xp1)]);
    assert_eq!(cancel(&arena, partial), xp2);
}

#[test]
fn cancel_structural_pass_handles_non_polynomial_bases() {
    let arena = Arena::new(8);
    let x = x(&arena);
    let s = arena.fun(b(), zym_core::FunKind::Sin, &[x]);
    let c = arena.fun(b(), zym_core::FunKind::Cos, &[x]);
    let prod = mul(&arena, &[s, c]);
    let expr = mul(&arena, &[prod, inv(&arena, prod)]);
    // No polynomial conversion is possible here, so the old path could not
    // reduce this at all.
    assert_eq!(cancel(&arena, expr), ExprId::ONE);
}

#[test]
fn apart_over_a_shared_denominator_matches_the_collected_split() {
    let arena = Arena::new(8);
    let x = x(&arena);
    let xm1 = add(&arena, &[x, int(&arena, -1)]);
    let x2p1 = add(&arena, &[powi(&arena, x, 2), int(&arena, 1)]);
    // `(1+x)/(x-1) + 1/(x^2+1)`: the inner product expands to two terms that
    // share the denominator `x-1`, so a naive product denominator would be
    // degree 9 and the decomposition would have to cancel it back first.
    let shared = add(
        &arena,
        &[
            mul(
                &arena,
                &[add(&arena, &[int(&arena, 1), x]), inv(&arena, xm1)],
            ),
            inv(&arena, x2p1),
        ],
    );
    // 1 + 2/(x-1) + 1/(x^2+1)
    let expected = add(
        &arena,
        &[
            int(&arena, 1),
            mul(&arena, &[int(&arena, 2), inv(&arena, xm1)]),
            inv(&arena, x2p1),
        ],
    );
    let got = apart(&arena, shared, var(&arena));
    assert_eq!(got, expected);
    // Collecting the sum first must not change the decomposition.
    assert_eq!(
        apart(&arena, together(&arena, shared), var(&arena)),
        expected
    );
}

#[test]
fn apart_cancels_an_integer_content_common_factor() {
    let arena = Arena::new(8);
    let x = x(&arena);
    // (2x+2)/((x-1)(x+1)) = 2/(x-1)
    let num = add(&arena, &[mul(&arena, &[int(&arena, 2), x]), int(&arena, 2)]);
    let den = mul(
        &arena,
        &[
            add(&arena, &[x, int(&arena, -1)]),
            add(&arena, &[x, int(&arena, 1)]),
        ],
    );
    let expr = mul(&arena, &[num, inv(&arena, den)]);
    let expected = mul(
        &arena,
        &[
            int(&arena, 2),
            inv(&arena, add(&arena, &[x, int(&arena, -1)])),
        ],
    );
    assert_eq!(apart(&arena, expr, var(&arena)), expected);
}

#[test]
fn cancel_and_together_still_reduce_the_tower_cases() {
    let arena = Arena::new(8);
    let x = x(&arena);
    let cases = [
        inv(&arena, add(&arena, &[powi(&arena, x, 2), int(&arena, -1)])),
        inv(&arena, add(&arena, &[powi(&arena, x, 3), int(&arena, -1)])),
    ];
    for e in cases {
        let t = together(&arena, e);
        assert_eq!(
            cancel(&arena, arena.sub(b(), t, e)),
            ExprId::ZERO,
            "together failed for {e:?}"
        );
        let a = apart(&arena, e, var(&arena));
        assert_eq!(
            cancel(&arena, arena.sub(b(), a, e)),
            ExprId::ZERO,
            "apart failed for {e:?}"
        );
    }
}

#[test]
fn together_merges_a_linear_denominator_with_its_multiple() {
    let arena = Arena::new(8);
    let x = x(&arena);
    let xm1 = add(&arena, &[x, int(&arena, -1)]);
    let xp1 = add(&arena, &[x, int(&arena, 1)]);
    let x2m1 = add(&arena, &[powi(&arena, x, 2), int(&arena, -1)]);
    // 1/(x-1) + 1/(x^2-1) = (x+2)/((x-1)(x+1)): the linear denominator is
    // irreducible by degree, so it is taken without a factorization and still
    // merges with the matching factor of `x^2-1`.
    let expr = add(&arena, &[inv(&arena, xm1), inv(&arena, x2m1)]);
    let expected = mul(
        &arena,
        &[
            add(&arena, &[x, int(&arena, 2)]),
            inv(&arena, mul(&arena, &[xm1, xp1])),
        ],
    );
    assert_eq!(together(&arena, expr), expected);
}

#[test]
fn rat_normal_collapses_a_hidden_zero_numerator_over_a_monomial() {
    let arena = Arena::new(8);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let c = sym(&arena, "c");
    // `a + b - (a + b)`: the parentheses keep the numerator unexpanded, so
    // the monomial fast path must not declare `(...)/c` coprime.
    let sum = add(&arena, &[a, b]);
    let num = add(&arena, &[a, b, mul(&arena, &[int(&arena, -1), sum])]);
    assert_eq!(arena.op(num), Op::Add, "the numerator stays unexpanded");
    let expr = mul(&arena, &[num, inv(&arena, c)]);
    assert_eq!(rat_normal(&arena, expr), ExprId::ZERO);
}
