//! Single-prime modular factorization route for squarefree components.
//!
//! This is the `F_p` counterpart of the integer Wang-LCC route in
//! `factor_mpoly.rs`. For a primitive squarefree `f` whose leading
//! coefficient in the chosen main variable is a single term:
//!
//! 1. specialize the non-main variables at a small point `alpha` modulo a
//!    30-bit prime `p` and factor the univariate image over `F_p`;
//! 2. lift the univariate factorization to the full multivariate one with
//!    [`crate::nmod_lift::hensel_lift_multivariate_mod`];
//! 3. group the lifted factors into true factors by reconstructing each
//!    subset product with balanced residues and certifying it by exact
//!    division over `Z`;
//! 4. verify the complete factorization by multiplying the integer factors
//!    back.
//!
//! Every step is certified: the lift checks its own product against the
//! reduced input, each returned factor is an exact divisor of `f`, and the
//! final product must equal `f`. Any failure returns `None`, and the caller
//! falls back to the exact integer route, so the route is sound by
//! construction; it is only *complete* when one prime determines the
//! coefficients, which is the case for the small-coefficient inputs it is
//! used on.

use zym_core::{Arena, BigArena, Coeff8, Nmod};
use zym_poly::mpoly::{MPoly, NmodMPoly};

use crate::factor_fp;
use crate::nmod_lift::hensel_lift_multivariate_mod;
use crate::zpoly;

/// 30-bit primes used in order; a second prime is tried when the first is
/// unlucky (degenerate specialization) or its coefficients are too small to
/// determine the integer factors.
const PRIMES: [u64; 3] = [998_244_353, 1_004_535_809, 469_762_049];

fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("ZYM_MODULAR_FACTOR")
            .map(|v| v != "0")
            .unwrap_or(true)
    })
}

pub(crate) fn modular_factor_enabled() -> bool {
    enabled()
}

/// Tries to factor `f` through the modular route. `None` means the caller
/// must run the exact integer route.
pub(crate) fn try_modular_factor(f: &MPoly, main_var: usize, arena: &Arena) -> Option<Vec<MPoly>> {
    let big: &BigArena = &arena.base_big;
    if f.ctx.nvars < 2 || f.ctx.nvars > 5 || f.is_empty() || f.len() > 512 {
        return None;
    }
    let maxes = f.max_per_var_small();
    if maxes.iter().any(|&d| d > 1024) {
        return None;
    }
    for i in 0..f.len() {
        small_int(f.coeffs[i], big)?;
    }
    let d_main = zpoly::deg_in_var(f, main_var);
    if d_main < 2 {
        return None;
    }
    let lc = zpoly::lc_in_var(f, main_var, arena);
    if lc.is_empty() || lc.len() != 1 {
        // The trivial assignment used below needs a single-term leading
        // coefficient; multi-term leading coefficients take the exact LCC
        // route.
        return None;
    }
    for &p in &PRIMES {
        if let Some(factors) = try_one_prime(f, main_var, &lc, p, arena) {
            return Some(factors);
        }
    }
    None
}

/// Whole-pipeline entry: tries the modular route on a primitive squarefree
/// polynomial before the squarefree decomposition. The route's certificate
/// covers the multiplicities too (a repeated factor would make the
/// specialization's factorization carry a multiplicity and the route
/// declines), so a success skips the certificate and the decomposition
/// entirely.
///
/// The returned factors are complete for `f`: every one is irreducible or is
/// pushed through the normal component recursion by the caller.
pub(crate) fn try_modular_factorization(
    f: &MPoly,
    arena: &Arena,
    out: &mut Vec<(MPoly, u32)>,
) -> bool {
    if !enabled() {
        return false;
    }
    let big: &BigArena = &arena.base_big;
    if f.ctx.nvars < 2 || f.ctx.nvars > 5 || f.is_empty() {
        return false;
    }
    // Primitive positive input only; anything else keeps the general route.
    if f.coeffs[0].is_negative(big) || f.coeffs[0].is_zero(big) {
        return false;
    }
    let active: Vec<usize> = (0..f.ctx.nvars)
        .filter(|&j| zpoly::deg_in_var(f, j) > 0)
        .collect();
    if active.len() < 2 {
        return false;
    }
    let main_var = crate::factor_mpoly::choose_main_var(f, &active, arena);
    let lc = zpoly::lc_in_var(f, main_var, arena);
    if zpoly::is_constant(&lc) || lc.len() != 1 {
        return false;
    }
    let Some(factors) = try_modular_factor(f, main_var, arena) else {
        return false;
    };
    let start = out.len();
    let mut f_norm = f.clone();
    f_norm.normalize(arena);
    for g in factors {
        if zpoly::is_constant(&g) || g.is_empty() {
            continue;
        }
        let mut g_norm = g.clone();
        g_norm.normalize(arena);
        if g_norm == f_norm || crate::factor_mpoly::linear_and_primitive(&g, arena) {
            out.push((g, 1));
        } else {
            crate::factor_mpoly::factor_component(&g, 1, out, arena);
        }
    }
    // If the input had repeated factors, the route can only have succeeded by
    // returning the same polynomial more than once (the product certificate is
    // exact); fold such duplicates back into multiplicities so the component
    // list keeps the squarefree-decomposition semantics.
    let mut i = start;
    while i < out.len() {
        let mut j = i + 1;
        while j < out.len() {
            if out[i].0 == out[j].0 {
                let m = out[j].1;
                out[i].1 += m;
                out.remove(j);
            } else {
                j += 1;
            }
        }
        i += 1;
    }
    out.len() > start
}

fn small_int(c: Coeff8, big: &BigArena) -> Option<i64> {
    if let Some(v) = c.as_small_int() {
        return Some(v);
    }
    if let Some((n, d)) = c.as_small_rat() {
        return if d == 1 { Some(n as i64) } else { None };
    }
    let v = c.to_bigval(big);
    if v.den != 1 {
        return None;
    }
    i64::try_from(&v.num).ok()
}

fn try_one_prime(
    f: &MPoly,
    main_var: usize,
    lc: &MPoly,
    p: u64,
    arena: &Arena,
) -> Option<Vec<MPoly>> {
    let big: &BigArena = &arena.base_big;
    let m = Nmod::new(p);
    let d_main = zpoly::deg_in_var(f, main_var);
    let nz = f.ctx.nvars - 1;
    let alpha_values: [u64; 8] = [1, 2, 3, 4, 5, p - 1, p - 2, p - 3];
    let mut tries = 0usize;
    // Deterministic mixed-radix enumeration of small points.
    let mut idx = vec![0usize; nz];
    'points: loop {
        tries += 1;
        // Bound the wasted work when the prime is unlucky or the input is
        // outside the single-prime domain: a handful of points per prime is
        // enough for the route to succeed where it can, and a failure falls
        // back to the exact integer route quickly.
        if tries > 12 {
            return None;
        }
        let alpha: Vec<u64> = idx.iter().map(|&i| alpha_values[i]).collect();
        // Advance the mixed-radix counter.
        let advance = |idx: &mut Vec<usize>| -> bool {
            for slot in idx.iter_mut().rev() {
                *slot += 1;
                if *slot < alpha_values.len() {
                    return true;
                }
                *slot = 0;
            }
            false
        };
        let more = advance(&mut idx);
        // A vanishing leading-coefficient value makes the lift's initial
        // congruence impossible; reject the point before paying for the
        // univariate factorization.
        if eval_mod(lc, main_var, &alpha, p, big).and_then(|v| v.first().copied()) == Some(0) {
            if !more {
                break 'points;
            }
            continue;
        }
        // Degree-preserving, squarefree specialization.
        let dense = match {
            let _t = zym_core::timer("mod.eval");
            eval_mod(f, main_var, &alpha, p, big)
        } {
            Some(d) => d,
            None => {
                if !more {
                    break 'points;
                }
                continue;
            }
        };
        if dense.len() as u64 != d_main + 1 || !factor_fp::is_squarefree_dense(&dense, m) {
            if !more {
                break 'points;
            }
            continue;
        }
        let (unit, facs) = {
            let _t = zym_core::timer("mod.univar");
            factor_fp::factor_dense(&dense, m)
        };
        if facs.len() < 2 || facs.iter().any(|(_, mult)| *mult != 1) {
            if !more {
                break 'points;
            }
            continue;
        }
        // The lift's initial congruence needs the targets' product to be the
        // leading coefficient; put the whole leading coefficient on the
        // first factor and ones elsewhere. The caller peels the resulting
        // content and recurses, so the factorization stays complete.
        let mut l_targets = Vec::with_capacity(facs.len());
        l_targets.push(lc.clone());
        for _ in 1..facs.len() {
            l_targets.push(MPoly::one(&f.ctx));
        }
        let factors: Vec<MPoly> = facs
            .iter()
            .map(|(g, _)| univar_mpoly(g, main_var, &f.ctx, arena))
            .collect();
        let _ = unit;
        let lifted = match {
            let _t = zym_core::timer("mod.lift");
            hensel_lift_multivariate_mod(f, main_var, &alpha, &factors, &l_targets, p, arena)
        } {
            Some(v) => v,
            None => {
                if !more {
                    break 'points;
                }
                continue;
            }
        };
        if let Some(out) = {
            let _t = zym_core::timer("mod.recombine");
            recombine_and_certify(f, &lifted, p, arena)
        } {
            return Some(out);
        }
        if !more {
            break 'points;
        }
    }
    None
}

/// Dense univariate image of `f` at `alpha`, modulo `p`.
fn eval_mod(f: &MPoly, main: usize, alpha: &[u64], p: u64, big: &BigArena) -> Option<Vec<u64>> {
    let m = Nmod::new(p);
    let d = zpoly::deg_in_var(f, main) as usize;
    let mut dense = vec![0u64; d + 1];
    let mut vars = vec![0u64; f.ctx.nvars];
    for i in 0..f.len() {
        let c = small_int(f.coeffs[i], big)?;
        f.ctx.unpack(f.exps_of(i), &mut vars);
        let mut val = c.rem_euclid(p as i64) as u64;
        let mut k = 0usize;
        for (j, &e) in vars.iter().enumerate() {
            if j == main {
                continue;
            }
            let mut pw = 1u64;
            for _ in 0..e {
                pw = m.mul(pw, alpha[k]);
            }
            val = m.mul(val, pw);
            k += 1;
        }
        let deg = vars[main] as usize;
        dense[deg] = m.add(dense[deg], val);
    }
    Some(dense)
}

fn univar_mpoly(
    coeffs: &[u64],
    main: usize,
    ctx: &zym_poly::ctx::MPolyCtx,
    arena: &Arena,
) -> MPoly {
    let big = &arena.base_big;
    let mut out = MPoly::with_capacity(ctx.clone(), coeffs.len());
    let mut vars = vec![0u64; ctx.nvars];
    for (e, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        vars[main] = e as u64;
        out.push_term(&ctx.pack(&vars), Coeff8::from_i128(c as i128, big));
        vars[main] = 0;
    }
    out.normalize(arena);
    out
}

fn to_nmod(p: &MPoly, m: Nmod, big: &BigArena) -> Option<NmodMPoly> {
    let mut out = NmodMPoly::with_capacity(p.ctx.clone(), m, p.len());
    for i in 0..p.len() {
        let c = small_int(p.coeffs[i], big)?;
        out.push_term(p.exps_of(i), c.rem_euclid(m.n as i64) as u64);
    }
    out.normalize();
    Some(out)
}

/// Balanced residues modulo `p`, as an integer polynomial.
fn reconstruct(p: &NmodMPoly, arena: &Arena) -> MPoly {
    let big = &arena.base_big;
    let n = p.mod_ctx.n;
    let half = n / 2;
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    for i in 0..p.len() {
        let c = p.coeffs[i];
        let v = if c > half {
            c as i128 - n as i128
        } else {
            c as i128
        };
        out.push_term(p.exps_of(i), Coeff8::from_i128(v, big));
    }
    out.normalize(arena);
    out
}

/// Groups the lifted modular factors into exact integer factors.
///
/// Every subset product is reconstructed with balanced residues and must
/// divide `f` exactly over `Z`; the final product must reproduce `f`. Any
/// failure returns `None`.
fn recombine_and_certify(f: &MPoly, lifted: &[MPoly], p: u64, arena: &Arena) -> Option<Vec<MPoly>> {
    let big: &BigArena = &arena.base_big;
    let m = Nmod::new(p);
    if lifted.len() < 2 || lifted.len() > 10 {
        return None;
    }
    let mods: Vec<NmodMPoly> = lifted
        .iter()
        .map(|g| to_nmod(g, m, big))
        .collect::<Option<Vec<_>>>()?;
    let mut remaining: Vec<usize> = (0..mods.len()).collect();
    let mut rem_poly = f.clone();
    rem_poly.normalize(arena);
    let mut out: Vec<MPoly> = Vec::new();
    while remaining.len() > 1 {
        let mut found: Option<(Vec<usize>, MPoly)> = None;
        // Subsets of `remaining` that contain its first element; this finds
        // the true factor containing that element and never duplicates work.
        let n = remaining.len();
        for mask in 1u32..(1u32 << n) {
            if mask & 1 == 0 || mask == (1u32 << n) - 1 {
                continue;
            }
            let subset: Vec<usize> = (0..n)
                .filter(|&i| mask & (1 << i) != 0)
                .map(|i| remaining[i])
                .collect();
            let mut prod = mods[subset[0]].clone();
            for &i in &subset[1..] {
                prod = zym_poly::mul::mul_johnson_nmod(&prod, &mods[i]);
                prod.normalize();
            }
            let cand = reconstruct(&prod, arena);
            if cand.is_empty() || zpoly::is_constant(&cand) {
                continue;
            }
            if let Some(q) = rem_poly.divides(&cand, big) {
                found = Some((subset, cand));
                let _ = q;
                break;
            }
        }
        let (subset, cand) = found?;
        // Recompute the quotient (the search above only needed its existence).
        let q = rem_poly.divides(&cand, big)?;
        out.push(cand);
        rem_poly = q;
        remaining.retain(|i| !subset.contains(i));
    }
    // The last remaining factor must equal the remaining quotient.
    let last = reconstruct(&mods[remaining[0]], arena);
    if last.is_empty() || rem_poly != last {
        return None;
    }
    out.push(last);
    // Canonical sign/content: every factor of a primitive polynomial is
    // primitive (Gauss), so this only fixes the sign. The product of
    // positive-leading factors is positive-leading, exactly like `f`, so the
    // certificate below still has to hold after the normalisation.
    let out: Vec<MPoly> = out
        .into_iter()
        .map(|g| zpoly::primitive_positive(&g, arena))
        .collect();
    // Final certificate: the integer factors multiply back to `f`.
    let mut acc = MPoly::one(&f.ctx);
    for g in &out {
        acc = zym_poly::mul_johnson(&acc, g, arena);
        acc = acc.repack_to_fit(&f.ctx).unwrap_or(acc);
    }
    acc.normalize(arena);
    let mut target = f.clone();
    target.normalize(arena);
    if acc != target {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod modular_factor_tests {
    use super::*;
    use zym_poly::ctx::MPolyCtx;
    use zym_poly::Ordering;

    fn build(ctx: &MPolyCtx, arena: &Arena, terms: &[(&[u64], i64)]) -> MPoly {
        let big = &arena.base_big;
        let mut p = MPoly::zero(ctx);
        for (e, c) in terms {
            p.push_term(&ctx.pack(e), Coeff8::from_i128(*c as i128, big));
        }
        p.normalize(arena);
        p
    }

    fn check_factorization(f: &MPoly, factors: &[MPoly], arena: &Arena) {
        let mut acc = MPoly::one(&f.ctx);
        for g in factors {
            acc = zym_poly::mul_johnson(&acc, g, arena);
            acc = acc.repack_to_fit(&f.ctx).unwrap_or(acc);
        }
        acc.normalize(arena);
        let mut target = f.clone();
        target.normalize(arena);
        assert_eq!(acc, target, "factors do not multiply back to f");
    }

    #[test]
    fn trivariate_product_through_modular_route() {
        let arena = Arena::new(8);
        let ctx = MPolyCtx::new(3, Ordering::Lex);
        // (2xy - z^2 + 3)(x^2 + yz + 1)(y + z - 2)
        let a = build(
            &ctx,
            &arena,
            &[(&[1, 1, 0], 2), (&[0, 0, 2], -1), (&[0, 0, 0], 3)],
        );
        let b = build(
            &ctx,
            &arena,
            &[(&[2, 0, 0], 1), (&[0, 1, 1], 1), (&[0, 0, 0], 1)],
        );
        let c = build(
            &ctx,
            &arena,
            &[(&[0, 1, 0], 1), (&[0, 0, 1], 1), (&[0, 0, 0], -2)],
        );
        let f = zym_poly::mul_johnson(&zym_poly::mul_johnson(&a, &b, &arena), &c, &arena);
        let f = f.repack_to_fit(&ctx).unwrap_or(f);
        let mut f = f;
        f.normalize(&arena);
        let factors = try_modular_factor(&f, 2, &arena).expect("modular route");
        check_factorization(&f, &factors, &arena);
        // Each returned factor must be an exact divisor.
        let big = &arena.base_big;
        for g in &factors {
            assert!(
                f.divides(g, big).is_some(),
                "returned factor is not a divisor"
            );
        }
        assert!(factors.len() >= 2);
    }

    #[test]
    fn bivariate_product_through_modular_route() {
        let arena = Arena::new(8);
        let ctx = MPolyCtx::new(2, Ordering::Lex);
        let a = build(&ctx, &arena, &[(&[2, 0], 1), (&[0, 2], 1), (&[0, 0], -1)]);
        let b = build(&ctx, &arena, &[(&[1, 0], 1), (&[0, 1], 2), (&[0, 0], 3)]);
        let f = zym_poly::mul_johnson(&a, &b, &arena);
        let f = f.repack_to_fit(&ctx).unwrap_or(f);
        let mut f = f;
        f.normalize(&arena);
        let factors = try_modular_factor(&f, 0, &arena).expect("modular route");
        check_factorization(&f, &factors, &arena);
    }
}
