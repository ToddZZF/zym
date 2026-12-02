//! Brown's dense modular GCD.
//!
//! Over `Z_p` the algorithm strips the content with respect to the main
//! variable, evaluates a lower variable at many points, recursively computes
//! the gcd of the images, normalises each image's main-variable leading
//! coefficient to `gamma(alpha) = gcd(lc(A), lc(B))(alpha)` (so the image is
//! the evaluation of `(gamma / lc(G)) * G`), interpolates, and divides out the
//! content to recover the primitive gcd. Verification is by exact trial
//! division, and unlucky evaluation points slide out of the window.
//!
//! Over `Z` the primitive parts are projected onto 30-bit primes; each `Z_p`
//! image is normalised to a monic gcd and multiplied by
//! `gamma = gcd(|lc(A)|, |lc(B)|)`, a fixed **scalar** because every monomial
//! carries a scalar coefficient. Scaled images are congruent to a fixed
//! integer multiple of the true gcd, so incremental CRT converges to
//! `(gamma / lc(G)) * G`; removing the content yields the primitive gcd. The
//! loop stops when the FLINT height test holds and trial division against both
//! inputs succeeds.

#[cfg(test)]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering as AtomicOrdering};

use malachite_base::num::arithmetic::traits::{Gcd, UnsignedAbs};
use malachite_nz::integer::Integer;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use zym_core::primes;
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;
use zym_core::{Arena, BigVal, Coeff8, Nmod};
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::{MPoly, NmodMPoly};

use crate::nmod_ops::{
    content_var, eval_var, interpolate_images, lc_in_var, monic, mul, normalize_image,
};
use crate::zpoly;

// ----------------------------------------------------------------------
// Z_p Brown
// ----------------------------------------------------------------------

/// Test hook: forces the generic `NmodMPoly` recursion so the dense kernel can
/// be compared against it on identical inputs.
#[cfg(test)]
pub(crate) static DISABLE_DENSE_KERNEL: AtomicBool = AtomicBool::new(false);

/// Test hook: counts interpolation candidates that skipped the content gcd
/// because the interpolant already has a unit coefficient in the main variable.
#[cfg(test)]
pub(crate) static UNIT_CONTENT_SHORTCUTS: AtomicUsize = AtomicUsize::new(0);

#[inline]
fn dense_kernel_enabled() -> bool {
    #[cfg(test)]
    {
        !DISABLE_DENSE_KERNEL.load(AtomicOrdering::Relaxed)
    }
    #[cfg(not(test))]
    {
        true
    }
}

/// GCD of two `Z_p` polynomials, normalised to monic.
pub fn gcd_brown_nmod(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    assert_eq!(a.ctx, b.ctx, "polynomial contexts must match");
    assert_eq!(a.mod_ctx, b.mod_ctx, "moduli must match");
    if a.ctx.nvars == 0 {
        return NmodMPoly::one(&a.ctx, a.mod_ctx);
    }
    if a.is_empty() {
        return monic(b);
    }
    if b.is_empty() {
        return monic(a);
    }
    // Two-variable inputs are the recursion's dominant leaf: the flat dense
    // kernel skips the support/permutation scans and the `MPolyCtx` round trip.
    if a.ctx.nvars == 2 && dense_kernel_enabled() {
        if let Some(g) = crate::dense_mod::gcd_window2(a, b, 0, 1) {
            return g;
        }
    }
    // A common one-variable support is the dense leaf case; skipping the
    // content/interpolation recursion here matters because `content_var`
    // calls this routine for every coefficient polynomial.
    if let Some(var) = single_support_var(a, b) {
        return zym_poly::div::univariate_gcd_in_var(a, b, var);
    }
    // Evaluate the lowest-degree variable first. The recursion always
    // evaluates `lo = 0` upward, so permuting the variables shortens the
    // interpolation window (`need`) whenever the degrees are unbalanced.
    if let Some(perm) = eval_permutation(a, b) {
        let ap = permute_vars(a, &perm);
        let bp = permute_vars(b, &perm);
        let g = gcd_rec(&ap, &bp, 0, a.ctx.nvars - 1);
        return unpermute_vars(&g, &perm);
    }
    gcd_rec(a, b, 0, a.ctx.nvars - 1)
}

/// Variable order that evaluates the lowest-degree common variable first.
/// Returns `None` when the identity order is already optimal.
pub(crate) fn eval_permutation(a: &NmodMPoly, b: &NmodMPoly) -> Option<Vec<usize>> {
    let n = a.ctx.nvars;
    let da = a.max_per_var();
    let db = b.max_per_var();
    let key = |v: usize| {
        if da[v] > 0 && db[v] > 0 {
            (0u8, da[v].min(db[v]), v)
        } else {
            (1u8, da[v].max(db[v]), v)
        }
    };
    let mut perm: Vec<usize> = (0..n).collect();
    perm.zym_unstable_by_key(|&v| key(v));
    if perm.iter().copied().eq(0..n) {
        None
    } else {
        Some(perm)
    }
}

/// Rewrites exponents through `perm` (`perm[new_var] = old_var`).
pub(crate) fn permute_vars(p: &NmodMPoly, perm: &[usize]) -> NmodMPoly {
    let ctx = &p.ctx;
    let mut out = NmodMPoly::with_capacity(ctx.clone(), p.mod_ctx, p.len());
    let mut old = vec![0u64; ctx.nvars];
    let mut new = vec![0u64; ctx.nvars];
    for i in 0..p.len() {
        ctx.unpack(p.exps_of(i), &mut old);
        for (dst, &src) in perm.iter().enumerate() {
            new[dst] = old[src];
        }
        out.push_term(&ctx.pack(&new), p.coeffs[i]);
    }
    out.normalize();
    out
}

fn unpermute_vars(p: &NmodMPoly, perm: &[usize]) -> NmodMPoly {
    let mut inv = vec![0usize; perm.len()];
    for (new, &old) in perm.iter().enumerate() {
        inv[old] = new;
    }
    permute_vars(p, &inv)
}

/// Returns the unique variable both operands depend on, when each operand is
/// univariate in the same variable (the dense leaf case).
pub(crate) fn single_support_var(a: &NmodMPoly, b: &NmodMPoly) -> Option<usize> {
    fn support(p: &NmodMPoly) -> Option<usize> {
        let mut found: Option<usize> = None;
        let mut vars = vec![0u64; p.ctx.nvars];
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut vars);
            for (v, &e) in vars.iter().enumerate() {
                if e != 0 {
                    match found {
                        None => found = Some(v),
                        Some(f) if f == v => {}
                        Some(_) => return None,
                    }
                }
            }
        }
        found
    }
    let sa = support(a)?;
    let sb = support(b)?;
    (sa == sb).then_some(sa)
}

fn is_unit(p: &NmodMPoly) -> bool {
    p.len() == 1 && p.exps.iter().all(|&e| e == 0)
}

fn gcd_rec(a: &NmodMPoly, b: &NmodMPoly, lo: usize, hi: usize) -> NmodMPoly {
    let m = a.mod_ctx;
    let ctx = a.ctx.clone();
    if a.is_empty() {
        return monic(b);
    }
    if b.is_empty() {
        return monic(a);
    }
    if hi < lo {
        return NmodMPoly::one(&ctx, m);
    }
    // Leaf: only `hi` remains, so both operands are univariate in it. The
    // content with respect to `hi` is a field unit and the exact division by
    // it is pure overhead.
    if lo == hi {
        return zym_poly::div::univariate_gcd_in_var(a, b, hi);
    }
    // Two-variable windows are the recursion's hot spot (content, `gamma`, and
    // every evaluation-point gcd). A flat dense kernel avoids the per-call
    // `NmodMPoly`/`MPolyCtx` allocation and bit-packing; it declines inputs
    // whose dense box is too large, leaving the generic path in charge.
    if hi == lo + 1 && dense_kernel_enabled() {
        if let Some(g) = crate::dense_mod::gcd_window2(a, b, lo, hi) {
            return g;
        }
    }
    let ca = if has_unit_coefficient_in(a, hi) {
        NmodMPoly::one(&ctx, m)
    } else {
        content_var(a, hi)
    };
    // A unit content forces the joint content to be a unit as well; skip the
    // second (and often most expensive) content computation.
    let cb = if is_unit(&ca) || has_unit_coefficient_in(b, hi) {
        NmodMPoly::one(&ctx, m)
    } else {
        content_var(b, hi)
    };
    let ap = if is_unit(&ca) {
        a.clone()
    } else {
        a.divides(&ca).expect("content divides the polynomial")
    };
    let bp = if is_unit(&cb) {
        b.clone()
    } else {
        b.divides(&cb).expect("content divides the polynomial")
    };
    let cg = if is_unit(&ca) || is_unit(&cb) {
        NmodMPoly::one(&ctx, m)
    } else {
        gcd_rec(&ca, &cb, lo, hi - 1)
    };
    let pg = if is_unit(&ap) || is_unit(&bp) {
        NmodMPoly::one(&ctx, m)
    } else {
        gcd_primitive(&ap, &bp, lo, hi)
    };
    // Evaluation/interpolation may widen the packing; the gcd itself divides
    // the inputs, so it always fits the original context.
    let pg = pg
        .repack_to_fit(&ctx)
        .expect("gcdn image fits the input context");
    if is_unit(&cg) {
        monic(&pg)
    } else {
        monic(&mul(&cg, &pg))
    }
}

/// Per-variable maximum exponent without allocating a `max_per_var` vector.
#[inline]
fn max_exp_in_var(p: &NmodMPoly, var: usize) -> u64 {
    let mask = p.ctx.field_mask();
    let sh = p.ctx.slot_shift(p.ctx.var_field[var]);
    p.exps.iter().map(|&w| (w >> sh) & mask).max().unwrap_or(0)
}

/// Whether the content with respect to `var` is a unit.
///
/// A term that is a pure power of `var` contributes a constant coefficient
/// polynomial, so it is a unit — but only when it is the *only* term with
/// that `var` exponent (otherwise the coefficient polynomial is a sum and can
/// be non-constant).
#[inline]
fn has_unit_coefficient_in(p: &NmodMPoly, var: usize) -> bool {
    let mask = p.ctx.field_mask();
    let var_sh = p.ctx.slot_shift(p.ctx.var_field[var]);
    let exp_in = |i: usize| {
        (p.exps[i * p.words_per_exp + p.ctx.slot_word(p.ctx.var_field[var])] >> var_sh) & mask
    };
    let pure = |i: usize| {
        for (v, &field) in p.ctx.var_field.iter().enumerate() {
            if v == var {
                continue;
            }
            let sh = p.ctx.slot_shift(field);
            let word = p.exps[i * p.words_per_exp + p.ctx.slot_word(field)];
            if ((word >> sh) & mask) != 0 {
                return false;
            }
        }
        true
    };
    for i in 0..p.len() {
        if !pure(i) {
            continue;
        }
        let e = exp_in(i);
        if (0..p.len()).all(|j| j == i || exp_in(j) != e) {
            return true;
        }
    }
    false
}

/// Gathers `p` as a dense univariate polynomial in `lo` after evaluating every
/// variable of `(lo, hi]` at its `alphas` entry.
///
/// Unlike repeated [`eval_var`], this never re-packs exponents: it unpacks each
/// term once, scales the coefficient by the cached per-variable power, and
/// accumulates into the `lo` exponent slot.
fn univariate_image_lo(p: &NmodMPoly, lo: usize, alphas: &[u64], m: Nmod) -> Vec<u64> {
    // Per evaluated variable, the powers `alpha^0 .. alpha^max_exp`, sized
    // once; the `lo` slots are pre-sized too, so the gather never grows.
    let mut pows: Vec<Vec<u64>> = Vec::with_capacity(alphas.len());
    for (k, &alpha) in alphas.iter().enumerate() {
        let max_e = max_exp_in_var(p, lo + 1 + k) as usize;
        let mut table = Vec::with_capacity(max_e + 1);
        table.push(1);
        for i in 1..=max_e {
            let next = m.mul(table[i - 1], alpha);
            table.push(next);
        }
        pows.push(table);
    }
    let mut out = vec![0u64; max_exp_in_var(p, lo) as usize + 1];
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let mut c = p.coeffs[i];
        for (k, table) in pows.iter().enumerate() {
            let e = vars[lo + 1 + k] as usize;
            if e != 0 {
                c = m.mul(c, table[e]);
            }
        }
        if c == 0 {
            continue;
        }
        let dl = vars[lo] as usize;
        out[dl] = m.add(out[dl], c);
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

/// Tight bound on `deg_lo(gcd(a, b))` from a random univariate-`lo` image of
/// the window `(lo, hi)`.
///
/// The probe evaluates every other variable of the window at a deterministic
/// pseudo-random point and takes the univariate gcd in `lo`. An unlucky point
/// can under-state the true degree; the caller then widens the interpolation
/// window again after repeated certification failures, and every returned
/// candidate is still certified by exact trial division of both operands.
fn probe_deg_lo(a: &NmodMPoly, b: &NmodMPoly, lo: usize, hi: usize) -> Option<usize> {
    if let Some(forced) = crate::nmod_ops::forced_deg_bound() {
        return Some(forced);
    }
    let m = a.mod_ctx;
    if m.n < 8 || hi <= lo {
        return None;
    }
    let salt = ((a.len() as u64) << 40) ^ ((b.len() as u64) << 20) ^ ((lo as u64) << 8) ^ hi as u64;
    let mut alphas = vec![0u64; hi - lo];
    for (k, alpha) in alphas.iter_mut().enumerate() {
        *alpha = crate::nmod_ops::probe_alpha(m, salt, (lo + 1 + k) as u64);
    }
    let ae = univariate_image_lo(a, lo, &alphas, m);
    let be = univariate_image_lo(b, lo, &alphas, m);
    if ae.is_empty() || be.is_empty() {
        return None;
    }
    let g = zym_poly::div::univar_gcd_dense_mod(&ae, &be, m);
    Some(g.len().saturating_sub(1))
}

fn gcd_primitive(a: &NmodMPoly, b: &NmodMPoly, lo: usize, hi: usize) -> NmodMPoly {
    let m = a.mod_ctx;
    let ctx = a.ctx.clone();
    let dlo_a = max_exp_in_var(a, lo);
    let dlo_b = max_exp_in_var(b, lo);
    if dlo_a == 0 && dlo_b == 0 {
        return gcd_rec(a, b, lo + 1, hi);
    }
    if dlo_a == 0 {
        let cb = content_var(b, lo);
        return gcd_rec(a, &cb, lo + 1, hi);
    }
    if dlo_b == 0 {
        let ca = content_var(a, lo);
        return gcd_rec(&ca, b, lo + 1, hi);
    }

    let gamma = {
        let ga = lc_in_var(a, hi);
        let gb = lc_in_var(b, hi);
        gcd_rec(&ga, &gb, lo, hi - 1)
    };
    let d = dlo_a.min(dlo_b) as usize;
    // `H = (gamma / lc(G)) * G` has evaluation-variable degree at most
    // `deg_lo(gamma) + deg_lo(G) <= deg_lo(gamma) + d`, so the worst-case point
    // count is that sum plus one.
    let gamma_deg = max_exp_in_var(&gamma, lo) as usize;
    let need_max = gamma_deg + d + 1;
    // A random univariate image usually shows the true gcd degree, which is
    // smaller than `d`. An unlucky point can only under-state it: every
    // candidate is still certified by exact trial division, and repeated
    // failures grow the window back one point at a time up to `need_max`.
    let probe = if d == 0 {
        None
    } else {
        probe_deg_lo(a, b, lo, hi)
    };
    let mut need = match probe {
        Some(probe) => (gamma_deg + probe + 1).min(need_max),
        None => need_max,
    };

    let mut alphas: Vec<u64> = Vec::with_capacity(need_max);
    let mut images: Vec<NmodMPoly> = Vec::with_capacity(need_max);
    let budget = (need_max * 6 + 256) as u64;
    let mut alpha = 2u64;
    let mut tried = 0u64;
    let mut start = 0usize;
    let mut stalls = 0usize;
    // A three-variable window evaluates straight into a flat dense image: the
    // per-point `NmodMPoly` creation, exponent packing, image gcd conversion,
    // and leading-coefficient division all collapse into one dense pass. The
    // evaluation plans are built once and reused by every point.
    let mut brown_scratch = crate::dense_mod::BrownScratch::new();
    let dense_eval = hi == lo + 2
        && dense_kernel_enabled()
        && crate::dense_mod::plan_window2(a, b, &gamma, lo, hi, &mut brown_scratch);
    while alpha < m.n && tried < budget {
        tried += 1;
        let image = if dense_eval {
            crate::dense_mod::eval_image_window2(a, b, lo, hi, alpha, &mut brown_scratch)
        } else {
            let a_eval = eval_var(a, lo, alpha);
            let b_eval = eval_var(b, lo, alpha);
            let gamma_alpha = eval_var(&gamma, lo, alpha);
            if a_eval.is_empty()
                || b_eval.is_empty()
                || gamma_alpha.is_empty()
                || max_exp_in_var(&a_eval, hi) != max_exp_in_var(a, hi)
                || max_exp_in_var(&b_eval, hi) != max_exp_in_var(b, hi)
            {
                None
            } else {
                normalize_image(&gcd_rec(&a_eval, &b_eval, lo + 1, hi), &gamma_alpha, hi)
            }
        };
        alpha += 1;
        let Some(image) = image else {
            continue;
        };
        alphas.push(alpha - 1);
        images.push(image);

        while start + need <= images.len() {
            let h = interpolate_images(
                &images[start..start + need],
                &alphas[start..start + need],
                lo,
                m,
            );
            start += 1;
            if !h.is_empty() {
                // A unit content leaves the interpolant primitive already:
                // dividing by it only rescales, so `monic(h)` is the same
                // candidate without the content gcd and exact division.
                let primitive = if has_unit_coefficient_in(&h, hi) {
                    #[cfg(test)]
                    UNIT_CONTENT_SHORTCUTS.fetch_add(1, AtomicOrdering::Relaxed);
                    Some(h)
                } else {
                    let ch = content_var(&h, hi);
                    h.divides(&ch)
                };
                if let Some(g) = primitive {
                    let g = monic(&g);
                    // The interpolant can use a wider packing than the inputs;
                    // the true gcd fits the input context, so shrink before
                    // trial division.
                    let g = g.repack_to_fit(&a.ctx);
                    if let Some(g) = g {
                        if a.divides(&g).is_some() && b.divides(&g).is_some() {
                            return g;
                        }
                    }
                }
            }
            stalls += 1;
            if stalls > need && need < need_max {
                // The probe (or the points) under-stated the interpolated
                // degree: widen the window and keep sliding.
                need += 1;
                stalls = 0;
            }
        }
        if start > 1024 {
            alphas.drain(..start);
            images.drain(..start);
            start = 0;
        }
    }
    // Exhausting the point budget means the field is small relative to the
    // degree. The content gcd is a correct common divisor; the caller (Z
    // Brown) then retries with another prime.
    let ca = content_var(a, hi);
    let cb = content_var(b, hi);
    debug_assert!(ca.ctx == ctx);
    let fallback = gcd_rec(&ca, &cb, lo, hi - 1);
    let _ = ctx;
    monic(&fallback)
}

// ----------------------------------------------------------------------
// Z Brown
// ----------------------------------------------------------------------

/// GCD over `Q` of two integer (or rational) polynomials using Brown's dense
/// interpolation. The result is primitive with a positive leading coefficient.
pub fn gcd_brown_z(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    gcd_z_core(a, b, arena, false)
}

/// Shared multi-prime driver for Brown (`sparse = false`) and Zippel
/// (`sparse = true`).
pub fn gcd_z_core(a: &MPoly, b: &MPoly, arena: &Arena, sparse: bool) -> MPoly {
    let big = &arena.big_for(a.ctx.region);
    if a.is_empty() {
        return zpoly::primitive_positive(b, arena);
    }
    if b.is_empty() {
        return zpoly::primitive_positive(a, arena);
    }
    let ap = sanitize(a, arena);
    let bp = sanitize(b, arena);
    if zpoly::is_constant(&ap) || zpoly::is_constant(&bp) {
        return MPoly::constant(&a.ctx, Coeff8::ONE);
    }
    if zpoly::scalar_multiple(&ap, &bp, big).is_some() {
        return ap;
    }
    let hi = a.ctx.nvars - 1;

    let Some(lca) = leading_abs_integer(&ap, big) else {
        return fallback_unavailable(&ap, &bp, arena, !sparse);
    };
    let Some(lcb) = leading_abs_integer(&bp, big) else {
        return fallback_unavailable(&ap, &bp, arena, !sparse);
    };
    let gamma_int = Integer::from(lca.clone().unsigned_abs().gcd(lcb.clone().unsigned_abs()));
    let (Ok(gamma), Ok(lca_u), Ok(lcb_u)) = (
        u64::try_from(&gamma_int),
        u64::try_from(&lca),
        u64::try_from(&lcb),
    ) else {
        return fallback_unavailable(&ap, &bp, arena, !sparse);
    };
    if gamma == 0 {
        return fallback_unavailable(&ap, &bp, arena, !sparse);
    }

    let (anm, ans) = zpoly::height(&ap, big);
    let (bnm, bns) = zpoly::height(&bp, big);

    let prime_list = primes::descending_primes(1u64 << 30, 96);
    let mut crt = CrtState::new(a.ctx.clone());
    let mut cur_deg: Option<u64> = None;

    // Primes dividing the leading-coefficient gcd cannot be used (the image
    // normalisation would vanish); filtering is CRT-independent.
    let candidates: Vec<u64> = prime_list
        .into_iter()
        .filter(|&p| gamma % p != 0 && lca_u % p != 0 && lcb_u % p != 0)
        .collect();
    let a_hi_deg = zpoly::deg_in_var(&ap, hi);
    let b_hi_deg = zpoly::deg_in_var(&bp, hi);

    // The `Z_p` image gcds are independent of the CRT state, so large inputs
    // evaluate a chunk of primes in parallel and then fold the images into the
    // CRT in order (preserving the degree-drop reset and early-termination
    // rules). Small inputs stay sequential: an image gcd already uses Rayon
    // internally, and outer parallelism measured 2–3x slower for the 3-variable
    // benchmark cases (see `p3_modular_gcd_linalg`).
    const PARALLEL_GCD_MIN_TERMS: usize = 1024;
    let chunk = if a.len().max(b.len()) >= PARALLEL_GCD_MIN_TERMS {
        zym_core::parallel::par_width().max(1)
    } else {
        1
    };
    let mut idx = 0usize;
    while idx < candidates.len() {
        let end = (idx + chunk).min(candidates.len());
        let images: Vec<Option<NmodMPoly>> = candidates[idx..end]
            .par_iter()
            .map(|&p| {
                let m = Nmod::new(p);
                let ap_p = zpoly::reduce_mod(&ap, m, arena)?;
                let bp_p = zpoly::reduce_mod(&bp, m, arena)?;
                if max_exp_in_var(&ap_p, hi) != a_hi_deg || max_exp_in_var(&bp_p, hi) != b_hi_deg {
                    return None;
                }
                let mut gp = if sparse {
                    crate::zippel::gcd_zippel_nmod(&ap_p, &bp_p)
                } else {
                    gcd_brown_nmod(&ap_p, &bp_p)
                };
                if gp.is_empty() {
                    return None;
                }
                // Monic image scaled to the fixed scalar normalisation.
                gp = gp.scalar_mul(gamma % p);
                Some(gp)
            })
            .collect();
        for (off, image) in images.into_iter().enumerate() {
            let p = candidates[idx + off];
            let Some(gp) = image else {
                continue;
            };
            let g_deg = max_exp_in_var(&gp, hi);
            if let Some(cur) = cur_deg {
                if g_deg != cur {
                    crt = CrtState::new(a.ctx.clone());
                }
            }
            cur_deg = Some(g_deg);
            crt.add_image(&gp, p);

            let (gnm, gns) = crt.heights();
            let two = Integer::from(2u32);
            let lhs_a = (&ans * &gnm).min(&anm * &gns) * &two;
            let lhs_b = (&bns * &gnm).min(&bnm * &gns) * &two;
            if lhs_a < crt.modulus && lhs_b < crt.modulus {
                let candidate = crt.candidate(arena);
                let g = zpoly::primitive_positive(&candidate, arena);
                if !g.is_empty() && ap.divides(&g, big).is_some() && bp.divides(&g, big).is_some() {
                    return g;
                }
            }
        }
        idx = end;
    }

    let candidate = crt.candidate(arena);
    let g = zpoly::primitive_positive(&candidate, arena);
    if !g.is_empty() && ap.divides(&g, big).is_some() && bp.divides(&g, big).is_some() {
        return g;
    }
    fallback_unavailable(&ap, &bp, arena, !sparse)
}

fn fallback_unavailable(a: &MPoly, b: &MPoly, arena: &Arena, allow_zippel: bool) -> MPoly {
    let big = &arena.big_for(a.ctx.region);
    if allow_zippel {
        let zip = crate::zippel::gcd_zippel_z(a, b, arena);
        if !zip.is_empty() && a.divides(&zip, big).is_some() && b.divides(&zip, big).is_some() {
            return zip;
        }
    }
    // Highest variable that occurs in either operand; when it is absent from
    // both, content extraction would not reduce the dimension.
    let da = a.max_per_var();
    let db = b.max_per_var();
    let mut hi = None;
    for j in 0..a.ctx.nvars {
        if da[j] > 0 || db[j] > 0 {
            hi = Some(j);
        }
    }
    let Some(hi) = hi else {
        return MPoly::constant(&a.ctx, Coeff8::ONE);
    };
    let ca = zpoly::content_var(a, hi, arena);
    let cb = zpoly::content_var(b, hi, arena);
    if ca.len() == a.len() && cb.len() == b.len() {
        // A single active variable: exact dense Euclidean gcd.
        return crate::gcd_dispatch::univariate_gcd_z_public(a, b, hi, arena);
    }
    crate::gcd_dispatch::gcd(&ca, &cb, arena)
}

fn sanitize(p: &MPoly, arena: &Arena) -> MPoly {
    let cleared =
        zpoly::clear_denominators(p, arena.big_for(p.ctx.region)).unwrap_or_else(|| p.clone());
    zpoly::primitive_positive(&cleared, arena)
}

fn leading_abs_integer(p: &MPoly, big: &zym_core::BigArena) -> Option<Integer> {
    if p.is_empty() {
        return Some(Integer::from(0u32));
    }
    let v = p.coeffs[0].to_bigval(big);
    if v.den != 1 {
        return None;
    }
    Some(Integer::from(v.num.unsigned_abs()))
}

/// Incremental CRT accumulator over packed monomials.
struct CrtState {
    ctx: MPolyCtx,
    modulus: Integer,
    terms: BTreeMap<Vec<u64>, Integer>,
}

impl CrtState {
    fn new(ctx: MPolyCtx) -> Self {
        Self {
            ctx,
            modulus: Integer::from(1u32),
            terms: BTreeMap::new(),
        }
    }

    fn add_image(&mut self, gp: &NmodMPoly, p: u64) {
        let m_mod_p = integer_mod_u64(&self.modulus, p);
        let Some(inv) = inv_mod_u64(m_mod_p, p) else {
            return;
        };
        let mut present: BTreeSet<Vec<u64>> = BTreeSet::new();
        for i in 0..gp.len() {
            let key = gp.exps_of(i).to_vec();
            present.insert(key.clone());
            self.insert_residue(key, gp.coeffs[i], p, inv);
        }
        let missing: Vec<Vec<u64>> = self
            .terms
            .keys()
            .filter(|k| !present.contains(*k))
            .cloned()
            .collect();
        for key in missing {
            self.insert_residue(key, 0, p, inv);
        }
        self.modulus *= Integer::from(p);
    }

    fn insert_residue(&mut self, key: Vec<u64>, r: u64, p: u64, inv_m: u64) {
        match self.terms.get(&key).cloned() {
            None => {
                if r != 0 {
                    self.terms.insert(key, Integer::from(r));
                }
            }
            Some(v) => {
                let v_mod = integer_mod_u64(&v, p);
                let delta = ((r + p - v_mod) % p) as u128 * inv_m as u128 % p as u128;
                let v = v + self.modulus.clone() * Integer::from(delta as u64);
                self.terms.insert(key, v);
            }
        }
    }

    fn heights(&self) -> (Integer, Integer) {
        let mut max = Integer::from(0u32);
        let mut sum = Integer::from(0u32);
        for v in self.terms.values() {
            let sym = self.symmetric(v);
            let a = Integer::from(sym.unsigned_abs());
            if a > max {
                max = a.clone();
            }
            sum += a;
        }
        (max, sum)
    }

    fn symmetric(&self, v: &Integer) -> Integer {
        if &self.modulus - v < *v {
            v.clone() - &self.modulus
        } else {
            v.clone()
        }
    }

    fn candidate(&self, arena: &Arena) -> MPoly {
        let mut out = MPoly::with_capacity(self.ctx.clone(), self.terms.len());
        for (key, v) in &self.terms {
            let sym = self.symmetric(v);
            if sym == 0 {
                continue;
            }
            let c = Coeff8::demote(BigVal::from_integer(sym), arena.big_for(self.ctx.region));
            out.push_term(key, c);
        }
        out.normalize(arena);
        out
    }
}

fn integer_mod_u64(v: &Integer, p: u64) -> u64 {
    let s = v.to_string();
    let neg = s.starts_with('-');
    let mut acc: u64 = 0;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            acc = (((acc as u128) * 10 + (b - b'0') as u128) % (p as u128)) as u64;
        }
    }
    if neg && acc != 0 {
        p - acc
    } else {
        acc
    }
}

fn inv_mod_u64(a: u64, p: u64) -> Option<u64> {
    let a = a % p;
    if a == 0 {
        return None;
    }
    let mut t: i128 = 0;
    let mut new_t: i128 = 1;
    let mut r: i128 = p as i128;
    let mut new_r: i128 = a as i128;
    while new_r != 0 {
        let q = r / new_r;
        let tn = t - q * new_t;
        t = new_t;
        new_t = tn;
        let rn = r - q * new_r;
        r = new_r;
        new_r = rn;
    }
    if r != 1 {
        return None;
    }
    Some(t.rem_euclid(p as i128) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zym_poly::mul_nmod;

    struct Rng(u64);

    impl Rng {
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

    fn random_poly(nvars: usize, terms: usize, max_exp: u64, seed: u64) -> NmodMPoly {
        let ctx = MPolyCtx::new(nvars, zym_poly::Ordering::DegRevLex);
        let m = Nmod::new(998_244_353);
        let mut rng = Rng(seed);
        let mut p = NmodMPoly::new(ctx.clone(), m);
        let mut seen: Vec<Vec<u64>> = Vec::new();
        let mut guard = 0usize;
        while p.len() < terms && guard < terms * 100 {
            guard += 1;
            let e: Vec<u64> = (0..nvars).map(|_| rng.below(max_exp + 1)).collect();
            if seen.contains(&e) {
                continue;
            }
            seen.push(e.clone());
            let c = rng.below(200) + 1;
            p.push_term(&ctx.pack(&e), c);
        }
        p.normalize();
        p
    }

    fn run_both(a: &NmodMPoly, b: &NmodMPoly) -> (NmodMPoly, NmodMPoly) {
        DISABLE_DENSE_KERNEL.store(false, AtomicOrdering::Relaxed);
        let dense = gcd_brown_nmod(a, b);
        DISABLE_DENSE_KERNEL.store(true, AtomicOrdering::Relaxed);
        let generic = gcd_brown_nmod(a, b);
        DISABLE_DENSE_KERNEL.store(false, AtomicOrdering::Relaxed);
        (dense, generic)
    }

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        crate::nmod_ops::GCD_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Three-variable fixture whose gcd is `g` and whose inputs have a smaller
    /// `lo`-degree than the gcd's evaluation-variable bound.
    fn probe_fixture() -> (NmodMPoly, NmodMPoly, NmodMPoly) {
        let ctx = MPolyCtx::new(3, zym_poly::Ordering::DegRevLex);
        let m = Nmod::new(998_244_353);
        let mk = |terms: &[(&[u64], i64)]| {
            let mut p = NmodMPoly::new(ctx.clone(), m);
            for (e, c) in terms {
                p.push_term(&ctx.pack(e), (*c).rem_euclid(m.n as i64) as u64);
            }
            p.normalize();
            p
        };
        // G = x^2 y + x z + 1 (deg_0 G = 2); P and Q add one `x` degree each.
        let g = mk(&[(&[2, 1, 0], 1), (&[1, 0, 1], 1), (&[0, 0, 0], 1)]);
        let p = mk(&[(&[1, 1, 0], 1), (&[0, 0, 1], 1)]);
        let q = mk(&[(&[1, 0, 0], 1), (&[0, 1, 1], 1), (&[0, 0, 0], 3)]);
        let a = mul_nmod(&g, &p);
        let b = mul_nmod(&g, &q);
        (a, b, g)
    }

    #[test]
    fn degree_probe_is_tight_and_below_the_trivial_bound() {
        let _guard = lock();
        let (a, b, g) = probe_fixture();
        let probe = probe_deg_lo(&a, &b, 0, 2).expect("probe must produce an image");
        assert_eq!(probe, max_exp_in_var(&g, 0) as usize);
        assert!(
            probe < max_exp_in_var(&a, 0).min(max_exp_in_var(&b, 0)) as usize,
            "fixture must leave room for a tighter window"
        );
    }

    #[test]
    fn unit_coefficient_skips_content_extraction() {
        let _guard = lock();
        // G = z^2 + x y + 1 is monic in the main variable and gamma is a unit,
        // so the interpolant has a pure `z` coefficient and the content gcd is
        // provably a unit.
        let ctx = MPolyCtx::new(3, zym_poly::Ordering::DegRevLex);
        let m = Nmod::new(998_244_353);
        let mk = |terms: &[(&[u64], i64)]| {
            let mut p = NmodMPoly::new(ctx.clone(), m);
            for (e, c) in terms {
                p.push_term(&ctx.pack(e), (*c).rem_euclid(m.n as i64) as u64);
            }
            p.normalize();
            p
        };
        let g = mk(&[(&[0, 0, 2], 1), (&[1, 1, 0], 1), (&[0, 0, 0], 1)]);
        let p = mk(&[(&[0, 0, 2], 1), (&[1, 1, 0], 1)]);
        let q = mk(&[(&[0, 0, 2], 1), (&[1, 0, 0], 1), (&[0, 0, 0], 3)]);
        let a = mul_nmod(&g, &p);
        let b = mul_nmod(&g, &q);
        let expected = monic(&g);
        let before = UNIT_CONTENT_SHORTCUTS.load(AtomicOrdering::Relaxed);
        let (dense, generic) = run_both(&a, &b);
        let after = UNIT_CONTENT_SHORTCUTS.load(AtomicOrdering::Relaxed);
        assert!(
            after > before,
            "the unit-coefficient shortcut must be taken"
        );
        for got in [&dense, &generic] {
            assert_eq!(got.exps, expected.exps);
            assert_eq!(got.coeffs, expected.coeffs);
            assert!(a.divides(got).is_some());
            assert!(b.divides(got).is_some());
        }
    }

    #[test]
    fn benchmark_fixture_window_shrinks_from_five_to_four() {
        let _guard = lock();
        // The `gcd_zp` medium fixture: gamma = gcd(lc_z a, lc_z b) has degree 1
        // in `x`, both operands have `x`-degree 3, and the gcd itself has
        // `x`-degree 2 (the probe's bound), so the interpolation window is
        // 1 + 2 + 1 = 4 points instead of the trivial 1 + 3 + 1 = 5.
        let ctx = MPolyCtx::new(3, zym_poly::Ordering::DegRevLex);
        let m = Nmod::new(998_244_353);
        let mk = |terms: &[(&[u64], i64)]| {
            let mut p = NmodMPoly::new(ctx.clone(), m);
            for (e, c) in terms {
                p.push_term(&ctx.pack(e), (*c).rem_euclid(m.n as i64) as u64);
            }
            p.normalize();
            p
        };
        let g = mk(&[
            (&[2, 1, 0], 1),
            (&[0, 2, 1], 1),
            (&[1, 0, 2], 1),
            (&[1, 1, 1], 1),
            (&[1, 0, 0], 1),
            (&[0, 1, 0], 1),
            (&[0, 0, 1], 1),
            (&[0, 0, 0], 1),
        ]);
        let p = mk(&[
            (&[2, 0, 1], 1),
            (&[1, 2, 0], 1),
            (&[0, 0, 2], 1),
            (&[1, 1, 0], 1),
            (&[0, 0, 0], 3),
        ]);
        let q = mk(&[
            (&[1, 2, 0], 1),
            (&[0, 1, 2], 1),
            (&[1, 0, 1], 1),
            (&[0, 1, 0], 1),
            (&[0, 0, 0], 5),
        ]);
        let a = mul_nmod(&g, &p);
        let b = mul_nmod(&g, &q);
        assert!(
            eval_permutation(&a, &b).is_none(),
            "fixture keeps the order"
        );
        assert!(
            is_unit(&content_var(&a, 2)) && is_unit(&content_var(&b, 2)),
            "the `z` content is a unit, so gcd_primitive sees `a` and `b`"
        );
        let probe = probe_deg_lo(&a, &b, 0, 2).expect("probe");
        let d = max_exp_in_var(&a, 0).min(max_exp_in_var(&b, 0)) as usize;
        let gamma = {
            let ga = lc_in_var(&a, 2);
            let gb = lc_in_var(&b, 2);
            gcd_rec(&ga, &gb, 0, 1)
        };
        let gamma_deg = max_exp_in_var(&gamma, 0) as usize;
        assert_eq!((gamma_deg, d, probe), (1, 3, 2));
        assert_eq!(gamma_deg + d + 1, 5, "trivial window");
        assert_eq!(gamma_deg + probe + 1, 4, "probed window");
    }

    #[test]
    fn unlucky_probe_falls_back_to_the_safe_window() {
        let _guard = lock();
        // A forced probe of degree zero makes every window start too small;
        // the candidate certification must reject them all until the window
        // has grown back to the proven bound.
        let (a3, b3, g3) = probe_fixture();
        let ctx = MPolyCtx::new(2, zym_poly::Ordering::DegRevLex);
        let m = Nmod::new(998_244_353);
        let mk = |terms: &[(&[u64], i64)]| {
            let mut p = NmodMPoly::new(ctx.clone(), m);
            for (e, c) in terms {
                p.push_term(&ctx.pack(e), (*c).rem_euclid(m.n as i64) as u64);
            }
            p.normalize();
            p
        };
        let g2 = mk(&[(&[2, 1], 3), (&[1, 0], 5), (&[0, 2], 7), (&[0, 0], 11)]);
        let p2 = mk(&[(&[1, 1], 2), (&[0, 0], 5)]);
        let q2 = mk(&[(&[2, 0], 13), (&[0, 1], 17), (&[0, 0], 19)]);
        let a2 = mul_nmod(&g2, &p2);
        let b2 = mul_nmod(&g2, &q2);

        crate::nmod_ops::FORCED_DEG_BOUND.store(0, AtomicOrdering::Relaxed);
        let got3 = gcd_brown_nmod(&a3, &b3);
        let got2 = gcd_brown_nmod(&a2, &b2);
        crate::nmod_ops::FORCED_DEG_BOUND.store(usize::MAX, AtomicOrdering::Relaxed);

        assert_eq!(got3.exps, monic(&g3).exps, "three-variable fallback");
        assert_eq!(got3.coeffs, monic(&g3).coeffs, "three-variable fallback");
        assert_eq!(got2.exps, monic(&g2).exps, "two-variable fallback");
        assert_eq!(got2.coeffs, monic(&g2).coeffs, "two-variable fallback");
        assert!(a3.divides(&got3).is_some() && b3.divides(&got3).is_some());
        assert!(a2.divides(&got2).is_some() && b2.divides(&got2).is_some());
    }

    #[test]
    fn dense_kernel_matches_generic_recursion() {
        let _guard = lock();
        for (nvars, max_exp, terms, seed) in [
            (2usize, 4u64, 9usize, 0x71u64),
            (2, 6, 13, 0x72),
            (3, 3, 11, 0x73),
            (3, 4, 15, 0x74),
            (3, 5, 20, 0x75),
        ] {
            for offset in 0..3u64 {
                let g = random_poly(nvars, terms, max_exp, seed + offset * 7);
                let p = random_poly(nvars, terms, max_exp, seed + 100 + offset * 11);
                let q = random_poly(nvars, terms, max_exp, seed + 200 + offset * 13);
                let a = mul_nmod(&g, &p);
                let b = mul_nmod(&g, &q);
                let (dense, generic) = run_both(&a, &b);
                assert_eq!(
                    dense.exps, generic.exps,
                    "exponents nvars={nvars} seed={seed}+{offset}"
                );
                assert_eq!(
                    dense.coeffs, generic.coeffs,
                    "coefficients nvars={nvars} seed={seed}+{offset}"
                );
                assert!(a.divides(&dense).is_some());
                assert!(b.divides(&dense).is_some());
            }
        }
    }

    #[test]
    fn dense_kernel_matches_generic_on_edge_cases() {
        let _guard = lock();
        // Non-monic leading coefficient that vanishes at the first evaluation
        // point, degree drops, and a univariate operand.
        let ctx = MPolyCtx::new(2, zym_poly::Ordering::DegRevLex);
        let m = Nmod::new(998_244_353);
        let mk = |terms: &[(&[u64], i64)]| {
            let mut p = NmodMPoly::new(ctx.clone(), m);
            for (e, c) in terms {
                p.push_term(&ctx.pack(e), (*c).rem_euclid(m.n as i64) as u64);
            }
            p.normalize();
            p
        };
        let g = mk(&[(&[1, 1], 1), (&[0, 1], -2), (&[0, 0], 1)]);
        let p = mk(&[(&[2, 0], 3), (&[1, 1], 5), (&[0, 0], 7)]);
        let q = mk(&[(&[1, 0], 11), (&[0, 2], 13), (&[0, 0], 17)]);
        let a = mul_nmod(&g, &p);
        let b = mul_nmod(&g, &q);
        let (dense, generic) = run_both(&a, &b);
        assert_eq!(dense.exps, generic.exps);
        assert_eq!(dense.coeffs, generic.coeffs);
        assert_eq!(dense.exps, crate::nmod_ops::monic(&g).exps);

        let univar = mk(&[(&[2, 0], 3), (&[1, 0], 5), (&[0, 0], 7)]);
        let a = mul_nmod(&univar, &p);
        let b = mul_nmod(&univar, &q);
        let (dense, generic) = run_both(&a, &b);
        assert_eq!(dense.exps, generic.exps);
        assert_eq!(dense.coeffs, generic.coeffs);
    }
}

use zym_core::sort::ZymSort;
