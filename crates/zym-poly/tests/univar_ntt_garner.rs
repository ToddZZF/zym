//! Regression tests for the one-variable multi-prime Garner CRT path used by
//! `mul_nmod` (via `mul_univar_nmod_ntt`).
//!
//! A temporary triage harness compared `mul_nmod` with the Johnson heap
//! reference (`mul_johnson_nmod`) for 64-term polynomials modulo
//! `1_000_000_007` and reported disagreements. These tests pin exact agreement
//! across:
//!
//! - an NTT-friendly 30-bit prime (`998_244_353`, single-prime path),
//! - a non-NTT 30-bit prime (`1_000_000_007`, multi-prime Garner path),
//! - a 59-bit prime (`2^59 - 55`),
//! - a near-max 62-bit prime (`2^62 - 57`),
//!
//! for sizes below, at, and above `UNIVAR_NTT_MIN_LEN` (64), including the
//! products that overflow the initial 8-bit exponent field and force the
//! `repack` recursion. The 59/62-bit moduli drive a CRT prime count whose
//! combined product exceeds `u128`, so the Garner reconstruction must never
//! materialise the full integer.

use zym_core::coeff::nmod::Nmod;
use zym_poly::ctx::MPolyCtx;
use zym_poly::mul::univar::mul_univar_nmod_ntt;
use zym_poly::{mul_johnson_nmod, mul_nmod, NmodMPoly, Ordering};

/// Deterministic input matching the original triage harness: a linear
/// congruential mix of the exponent, reduced into `[0, m)`.
///
/// The original harness pushed terms in ascending exponent order and never
/// normalised. `NmodMPoly` multiplication expects descending monomial order
/// (the Johnson heap merge relies on it), and `push_term` appends verbatim, so
/// the unnormalised harness made the *reference* produce `n^2` bogus terms
/// while the dense NTT path — which unpacks by exponent and does not care
/// about input order — stayed correct. Normalising here is what makes the
/// comparison meaningful.
fn build(ctx: &MPolyCtx, m: Nmod, n: usize, salt: u64) -> NmodMPoly {
    let mut p = NmodMPoly::with_capacity(ctx.clone(), m, n);
    for i in 0..n as u64 {
        let v = i
            .wrapping_mul(2_654_435_761)
            .wrapping_add(salt)
            .wrapping_mul(1_103_515_245)
            % m.n;
        p.push_term(&ctx.pack(&[i]), v);
    }
    p.normalize();
    p
}

/// Canonical `(exponent, coefficient)` terms, decoded through each
/// polynomial's own context so outputs repacked to a wider exponent field
/// still compare term-for-term.
fn terms(p: &NmodMPoly) -> Vec<(u64, u64)> {
    assert_eq!(p.words_per_exp, 1, "the sweep is univariate");
    let ctx = &p.ctx;
    let shift = ctx.slot_shift(ctx.var_field[0]);
    let mask = ctx.field_mask();
    (0..p.len())
        .map(|i| ((p.exps_of(i)[0] >> shift) & mask, p.coeffs[i]))
        .collect()
}

#[track_caller]
fn assert_poly_eq(got: &NmodMPoly, want: &NmodMPoly, label: &str) {
    let got_terms = terms(got);
    let want_terms = terms(want);
    if got_terms == want_terms {
        return;
    }
    let mut msg = format!(
        "{label}: mul_nmod returned {} terms, Johnson reference {} terms",
        got_terms.len(),
        want_terms.len()
    );
    for i in 0..got_terms.len().max(want_terms.len()).min(10) {
        let g = got_terms.get(i);
        let w = want_terms.get(i);
        if g != w {
            msg.push_str(&format!("\n  term {i}: got {g:?}, want {w:?}"));
        }
    }
    panic!("{msg}");
}

/// Terms pushed in ascending order without `normalize()` must be rejected by
/// the multiplication entry points in debug builds: the Johnson merge and the
/// descending-output invariants depend on that order.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "requires terms in descending monomial order")]
fn mul_nmod_rejects_unnormalized_input() {
    let ctx = MPolyCtx::new(1, Ordering::Lex);
    let m = Nmod::new(1_000_000_007);
    let mut p = NmodMPoly::with_capacity(ctx.clone(), m, 4);
    for i in 0..4u64 {
        p.push_term(&ctx.pack(&[i]), 1);
    }
    let _ = mul_nmod(&p, &p);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "requires terms in descending monomial order")]
fn mul_johnson_nmod_rejects_unnormalized_input() {
    let ctx = MPolyCtx::new(1, Ordering::Lex);
    let m = Nmod::new(1_000_000_007);
    let mut p = NmodMPoly::with_capacity(ctx.clone(), m, 4);
    for i in 0..4u64 {
        p.push_term(&ctx.pack(&[i]), 1);
    }
    let _ = mul_johnson_nmod(&p, &p);
}

/// The exact case from the deleted triage harness: two 64-term univariate
/// polynomials modulo `1_000_000_007` (so the single-prime path cannot apply
/// and Garner recombination over three 30-bit primes is required).
#[test]
fn t1_multi_prime_garner() {
    let ctx = MPolyCtx::new(1, Ordering::Lex);
    let m = Nmod::new(1_000_000_007);
    let a = build(&ctx, m, 64, 7);
    let b = build(&ctx, m, 64, 13);

    // This case must exercise the NTT/Garner path, not the Johnson fallback.
    let ntt = mul_univar_nmod_ntt(&a, &b)
        .expect("64-term dense univariate product must take the NTT path");
    let routed = mul_nmod(&a, &b);
    assert_poly_eq(&routed, &ntt, "mul_nmod vs direct NTT (triage case)");

    let johnson = mul_johnson_nmod(&a, &b);
    assert_poly_eq(&ntt, &johnson, "triage case");
    assert_eq!(johnson.len(), ntt.len());
}

/// Sweep the size boundary and every modulus class the CRT reconstruction
/// has to handle.
#[test]
fn mul_nmod_matches_johnson_across_sizes_and_moduli() {
    const MODULI: [(&str, u64); 4] = [
        ("ntt-prime-30", 998_244_353),
        ("non-ntt-prime-30", 1_000_000_007),
        ("prime-59", (1u64 << 59) - 55),
        ("prime-62", (1u64 << 62) - 57),
    ];
    const SIZES: [usize; 8] = [16, 32, 63, 64, 65, 128, 256, 512];

    for (prime_label, m) in MODULI {
        let mod_ctx = Nmod::new(m);
        for n in SIZES {
            // 8-bit exponent fields make products of degree >= 128 repack to
            // 16 bits; the larger inputs need 16 bits from the start.
            let ctx = if n <= 128 {
                MPolyCtx::new(1, Ordering::Lex)
            } else {
                MPolyCtx::with_bits(1, Ordering::Lex, 16)
            };
            let a = build(&ctx, mod_ctx, n, 7);
            let b = build(&ctx, mod_ctx, n, 13);
            assert_eq!(a.len(), n);
            assert_eq!(b.len(), n);

            if n >= 64 {
                assert!(
                    mul_univar_nmod_ntt(&a, &b).is_some(),
                    "n={n}, m={m}: expected the NTT path to be eligible"
                );
            }

            let got = mul_nmod(&a, &b);
            let want = mul_johnson_nmod(&a, &b);
            assert_poly_eq(&got, &want, &format!("m={m} ({prime_label}) n={n}"));
        }
    }
}
