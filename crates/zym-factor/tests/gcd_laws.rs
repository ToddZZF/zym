//! GCD algebraic laws and squarefree degeneracies, following the invariant
//! style used by SymPy's hypothesis tests and FLINT's GCD/factor tests:
//! symmetry, unit scaling, zero identities, divisor certificates, and
//! reconstruction of squarefree decompositions.

use zym_core::{Arena, BigArena, Coeff8, Nmod};
use zym_factor::zpoly;
use zym_factor::{factor_squarefree, gcd, gcd_nmod};
use zym_poly::mpoly::{MPoly, NmodMPoly};
use zym_poly::mul::{mul_johnson, mul_johnson_nmod};
use zym_poly::{MPolyCtx, Ordering};

fn poly(ctx: &MPolyCtx, arena: &Arena, terms: &[(&[u64], i64)]) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for (exp, c) in terms {
        p.push_term(&ctx.pack(exp), Coeff8::from_small_int_const(*c));
    }
    p.normalize(arena);
    p
}

fn vars(n: usize, exp: &[(usize, u64)]) -> Vec<u64> {
    let mut v = vec![0u64; n];
    for &(i, e) in exp {
        v[i] = e;
    }
    v
}

fn poly_eq(a: &MPoly, b: &MPoly, big: &BigArena) -> bool {
    a.exps == b.exps
        && a.coeffs.len() == b.coeffs.len()
        && a.coeffs
            .iter()
            .zip(b.coeffs.iter())
            .all(|(&x, &y)| x.content_eq(y, big))
}

/// `gcd(0, 0) = 0`, `gcd(0, f)` is the primitive positive part of `f`
/// (FLINT's canonical zero/GCD convention).
#[test]
fn gcd_zero_identities() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let zero = MPoly::zero(&ctx);
    let f = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 2)]), -1), (&vars(3, &[(1, 1)]), 2)],
    );
    assert!(gcd(&zero, &zero, &arena).is_empty());
    let g = gcd(&zero, &f, &arena);
    let expected = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 2)]), 1), (&vars(3, &[(1, 1)]), -2)],
    );
    assert!(
        poly_eq(&g, &expected, big),
        "gcd(0,f) must normalise the sign"
    );
    assert!(poly_eq(&gcd(&f, &zero, &arena), &expected, big));
    // gcd(f, f) is f up to the same canonical unit normalisation.
    assert!(poly_eq(&gcd(&f, &f, &arena), &expected, big));
}

/// `gcd(a, b) = gcd(b, a)` and scaling by a nonzero rational unit does not
/// change the GCD over Q.
#[test]
fn gcd_symmetry_and_unit_scaling() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let g = poly(
        &ctx,
        &arena,
        &[
            (&vars(3, &[(0, 1)]), 1),
            (&vars(3, &[(1, 1)]), 1),
            (&vars(3, &[]), -2),
        ],
    );
    let p = poly(
        &ctx,
        &arena,
        &[
            (&vars(3, &[(0, 2)]), 1),
            (&vars(3, &[(1, 1), (2, 1)]), -1),
            (&vars(3, &[]), 3),
        ],
    );
    let q = poly(
        &ctx,
        &arena,
        &[
            (&vars(3, &[(0, 1), (1, 1)]), 1),
            (&vars(3, &[(2, 1)]), 1),
            (&vars(3, &[]), 1),
        ],
    );
    let f = mul_johnson(&g, &p, &arena);
    let h = mul_johnson(&g, &q, &arena);
    let d = gcd(&f, &h, &arena);
    assert!(poly_eq(&d, &g, big), "gcd(GP,GQ) must be G for coprime P,Q");
    assert!(
        poly_eq(&gcd(&h, &f, &arena), &d, big),
        "gcd must be symmetric"
    );
    // 6 is a unit in Q: gcd(6f, h) = gcd(f, h).
    let scaled = zpoly::scalar_mul(&f, Coeff8::from_small_int_const(6), big);
    assert!(poly_eq(&gcd(&scaled, &h, &arena), &d, big));
    // Both inputs are certified divisible by the result.
    assert!(f.divides(&d, big).is_some());
    assert!(h.divides(&d, big).is_some());
}

/// The "add a constant multiple" identity: for `c != 0`,
/// `gcd(f, f + c*g) = gcd(f, g)`.
#[test]
fn gcd_is_invariant_under_constant_multiple_addition() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let g = poly(
        &ctx,
        &arena,
        &[
            (&vars(3, &[(0, 1)]), 1),
            (&vars(3, &[(1, 1)]), 1),
            (&vars(3, &[]), -2),
        ],
    );
    let p = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(0, 2)]), 1), (&vars(3, &[]), 3)],
    );
    let q = poly(
        &ctx,
        &arena,
        &[(&vars(3, &[(1, 2)]), 1), (&vars(3, &[(2, 1)]), -1)],
    );
    let f = mul_johnson(&g, &p, &arena);
    let h = mul_johnson(&g, &q, &arena);
    let expected = gcd(&f, &h, &arena);
    let shifted = {
        let c = zpoly::scalar_mul(&h, Coeff8::from_small_int_const(7), big);
        zym_poly::add_polys(&f, &c, &arena)
    };
    assert!(poly_eq(&gcd(&f, &shifted, &arena), &expected, big));
}

/// Modular GCD is monic, symmetric, and divides both operands.
#[test]
fn nmod_gcd_is_monic_and_symmetric() {
    let m = Nmod::new(998_244_353);
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let mk = |terms: &[(&[u64], u64)]| {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        for (exp, c) in terms {
            p.push_term(&ctx.pack(exp), *c);
        }
        p.normalize();
        p
    };
    let g = mk(&[
        (&vars(3, &[(0, 1)]), 1),
        (&vars(3, &[(1, 1)]), 1),
        (&vars(3, &[]), m.n - 2),
    ]);
    let p = mk(&[(&vars(3, &[(0, 2)]), 1), (&vars(3, &[(2, 1)]), 3)]);
    let q = mk(&[(&vars(3, &[(1, 2)]), 1), (&vars(3, &[(2, 1)]), m.n - 5)]);
    let f = mul_johnson_nmod(&g, &p);
    let h = mul_johnson_nmod(&g, &q);
    let d = gcd_nmod(&f, &h);
    // gcd_nmod normalises the leading coefficient to one.
    assert_eq!(d.coeffs.first().copied(), Some(1));
    assert!(f.divides(&d).is_some(), "gcd must divide the first operand");
    assert!(
        h.divides(&d).is_some(),
        "gcd must divide the second operand"
    );
    let d2 = gcd_nmod(&h, &f);
    assert_eq!(d.exps, d2.exps);
    assert_eq!(d.coeffs, d2.coeffs);
    assert!(gcd_nmod(&NmodMPoly::zero(&ctx, m), &f)
        .divides(&f)
        .is_some());
}

/// Zero and constant inputs have no squarefree factors; the content carries
/// the entire value.
#[test]
fn squarefree_zero_and_constant_inputs() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let zero = MPoly::zero(&ctx);
    let sz = factor_squarefree(&zero, &arena);
    assert!(sz.factors.is_empty());
    assert!(sz.content.content_eq(Coeff8::ZERO, big));

    let six = MPoly::constant(&ctx, Coeff8::from_small_int_const(6));
    let sc = factor_squarefree(&six, &arena);
    assert!(sc.factors.is_empty());
    assert!(sc.content.content_eq(Coeff8::from_small_int_const(6), big));
}

/// `f = content * prod factor_i^multiplicity_i` must reconstruct exactly, and
/// repeated calls must produce identical decompositions (FLINT's determinism
/// requirement).
#[test]
fn squarefree_reconstruction_and_determinism() {
    let arena = Arena::new(8);
    let big = &arena.base_big;
    let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
    let base = poly(
        &ctx,
        &arena,
        &[(&vars(2, &[(0, 1)]), 1), (&vars(2, &[(1, 1)]), 1)],
    );
    let other = poly(
        &ctx,
        &arena,
        &[(&vars(2, &[(1, 1)]), 1), (&vars(2, &[]), 1)],
    );
    // f = 2 * (x + y)^2 * (y + 1)
    let squared = mul_johnson(&base, &base, &arena);
    let product = mul_johnson(&squared, &other, &arena);
    let f = zpoly::scalar_mul(&product, Coeff8::from_small_int_const(2), big);

    let first = factor_squarefree(&f, &arena);
    assert!(first
        .content
        .content_eq(Coeff8::from_small_int_const(2), big));
    assert_eq!(first.factors.len(), 2);
    let mults: Vec<u32> = first.factors.iter().map(|(_, e)| *e).collect();
    assert_eq!(mults, vec![1, 2], "factors are listed by multiplicity");

    // Reconstruct.
    let mut acc = MPoly::constant(&ctx, first.content);
    for (fac, mult) in &first.factors {
        for _ in 0..*mult {
            acc = mul_johnson(&acc, fac, &arena);
        }
    }
    assert!(
        poly_eq(&acc, &f, big),
        "squarefree decomposition must expand to f"
    );

    for _ in 0..2 {
        let again = factor_squarefree(&f, &arena);
        assert!(again.content.content_eq(first.content, big));
        assert_eq!(again.factors.len(), first.factors.len());
        for ((fa, ea), (fb, eb)) in again.factors.iter().zip(first.factors.iter()) {
            assert_eq!(ea, eb);
            assert!(poly_eq(fa, fb, big), "factorisation must be deterministic");
        }
    }
}
