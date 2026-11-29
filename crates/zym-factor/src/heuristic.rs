//! Char–Geddes–Gonnet integer heuristic GCD.
//!
//! This mirrors Symbolica's `heuristic_gcd` (`src/poly/gcd.rs:6042`): choose a
//! common variable, substitute it with a large integer `xi`, recursively take
//! the gcd of the images, then reconstruct the variable's coefficients from
//! their balanced base-`xi` digits. The outermost candidate is certified by
//! exact trial division against both inputs; the inner levels use a cheap
//! degree screen because the outer reconstruction verifies their images.
//! Unlucky evaluations retry with a larger `xi`, and the caller falls back to
//! the modular algorithms when no retry succeeds.
//!
//! Evaluating one variable at a time keeps the big integers small for the
//! small/medium inputs where the heuristic wins; the bit estimate mirrors
//! Symbolica's `HEURISTIC_GCD_MAX_EVALUATED_COEFFICIENT_BITS`.

use malachite_base::num::arithmetic::traits::{DivMod, Gcd, UnsignedAbs};
use malachite_base::num::logic::traits::SignificantBits;
use malachite_nz::integer::Integer;
use zym_core::{Arena, BigArena, BigVal, Coeff8};
use zym_poly::mpoly::MPoly;

use crate::zpoly;

/// Upper bound on an estimated evaluated coefficient (Symbolica: 32,768 bits).
pub const HEURISTIC_GCD_MAX_BITS: u64 = 32_768;

const MAX_RETRIES: usize = 6;

/// Multiples used to pick a fresh evaluation point after a failed attempt
/// (Symbolica's `73794 / 27011` ≈ 2.73).
const RETRY_NUM: u32 = 73_794;
const RETRY_DEN: u32 = 27_011;

/// Attempts the heuristic GCD. Returns a primitive gcd certified to divide
/// both inputs, or `None` when the heuristic is unavailable or fails.
pub fn gcd_heuristic_z(a: &MPoly, b: &MPoly, arena: &Arena) -> Option<MPoly> {
    let big = arena.big_for(a.ctx.region);
    if a.ctx.nvars != b.ctx.nvars || a.is_empty() || b.is_empty() {
        return None;
    }
    let g = heuristic_rec(a, b, arena, true)?;
    let g = zpoly::primitive_positive(&g, arena);
    if g.is_empty() {
        return None;
    }
    let _ = big;
    Some(g)
}

/// Content-preserving recursive driver. Every level divides both operands by
/// the gcd of their contents, computes the primitive candidate, and multiplies
/// it back: a factor that appears as a numeric content at a deeper level must
/// survive so the parent's base-`xi` reconstruction can recover it as a
/// non-constant factor.
///
/// `verify` is set only for the outermost level. Inner levels replace the two
/// exact trial divisions by a cheap degree screen: their candidate is
/// reconstructed into the parent, whose own (outermost) trial division
/// certifies the full result.
fn heuristic_rec(a: &MPoly, b: &MPoly, arena: &Arena, verify: bool) -> Option<MPoly> {
    let big = arena.big_for(a.ctx.region);
    if a.is_empty() {
        return Some(b.clone());
    }
    if b.is_empty() {
        return Some(a.clone());
    }
    let _tc = zym_core::timer("heu.content");
    let ca = zpoly::content(a, big);
    let cb = zpoly::content(b, big);
    let cg = ca.gcd(cb, big)?;
    let (aw, bw) = if cg.as_small_int() == Some(1) {
        (a.clone(), b.clone())
    } else if cg.is_zero(big) {
        return None;
    } else {
        (
            zpoly::scalar_div(a, cg, big)?,
            zpoly::scalar_div(b, cg, big)?,
        )
    };
    drop(_tc);
    let inner = heuristic_core(&aw, &bw, arena, verify)?;
    Some(zpoly::scalar_mul(&inner, cg, big))
}

/// Substitution/interpolation step over content-divided operands. Returns a
/// primitive candidate; the outermost level (`verify`) certifies it by trial
/// division, while inner levels only run the degree screen.
fn heuristic_core(a: &MPoly, b: &MPoly, arena: &Arena, verify: bool) -> Option<MPoly> {
    let big = arena.big_for(a.ctx.region);
    if a.is_empty() || b.is_empty() {
        return Some(MPoly::constant(&a.ctx, Coeff8::ONE));
    }
    let da = a.max_per_var();
    let db = b.max_per_var();
    let support_a: Vec<usize> = (0..a.ctx.nvars).filter(|&v| da[v] > 0).collect();
    let support_b: Vec<usize> = (0..b.ctx.nvars).filter(|&v| db[v] > 0).collect();
    if support_a.is_empty() || support_b.is_empty() {
        return Some(MPoly::constant(&a.ctx, Coeff8::ONE));
    }
    let common: Vec<usize> = support_a.iter().copied().filter(|v| db[*v] > 0).collect();

    // Dense leaf: both operands are univariate in the same variable.
    if support_a.len() == 1 && support_b.len() == 1 && support_a[0] == support_b[0] {
        return univariate_heuristic(a, b, support_a[0], arena, verify);
    }
    if common.is_empty() {
        // Primitive operands with disjoint variable supports are coprime.
        return Some(MPoly::constant(&a.ctx, Coeff8::ONE));
    }

    // Evaluate the lowest-degree common variable first (the task's variable
    // reordering rule); ties keep the lowest index for determinism.
    let var = *common
        .iter()
        .min_by_key(|&&v| (da[v].min(db[v]), v))
        .expect("non-empty common support");

    let max_a = max_abs_coeff(a, big)?;
    let max_b = max_abs_coeff(b, big)?;
    let min_max = if max_a < max_b {
        max_a.clone()
    } else {
        max_b.clone()
    };
    let mut xi = min_max * Integer::from(2u32) + Integer::from(2u32);
    if xi <= Integer::from(2u32) {
        xi = Integer::from(3u32);
    }
    // Reused by the inner-level degree screen; the outermost level certifies
    // by exact division instead.
    let mut dg: Vec<u64> = Vec::new();

    for _ in 0..MAX_RETRIES {
        let xi_bits = xi.significant_bits();
        if estimate_eval_bits(a, var, &max_a, xi_bits) > HEURISTIC_GCD_MAX_BITS
            || estimate_eval_bits(b, var, &max_b, xi_bits) > HEURISTIC_GCD_MAX_BITS
        {
            return None;
        }
        let _te = zym_core::timer("heu.evalrec");
        let aa = eval_var_big(a, var, &xi, arena)?;
        let bb = eval_var_big(b, var, &xi, arena)?;
        let gamma = heuristic_rec(&aa, &bb, arena, false)?;
        drop(_te);
        let _ti = zym_core::timer("heu.interp");
        let candidate = interpolate_var(&gamma, var, &xi, &a.ctx, arena)?;
        drop(_ti);
        let g = zpoly::primitive_positive(&candidate, arena);
        if !g.is_empty() {
            if verify {
                let _tv = zym_core::timer("heu.verify");
                if a.divides(&g, big).is_some() && b.divides(&g, big).is_some() {
                    return Some(g);
                }
            } else {
                // A common divisor cannot exceed either operand's degree in
                // any variable; the outermost level runs the trial divisions.
                if dg.len() != a.ctx.nvars {
                    dg.resize(a.ctx.nvars, 0);
                }
                g.max_per_var_into(&mut dg);
                if (0..dg.len()).all(|v| dg[v] <= da[v].min(db[v])) {
                    return Some(g);
                }
            }
        }
        xi = (&xi * Integer::from(RETRY_NUM)) / Integer::from(RETRY_DEN);
    }
    None
}

/// One-variable heuristic: evaluate both sides at `xi`, integer-gcd the
/// values, and reconstruct the balanced base-`xi` coefficients.
fn univariate_heuristic(
    a: &MPoly,
    b: &MPoly,
    var: usize,
    arena: &Arena,
    verify: bool,
) -> Option<MPoly> {
    let big = arena.big_for(a.ctx.region);
    let ca = dense_int_coeffs(a, var, big)?;
    let cb = dense_int_coeffs(b, var, big)?;
    let max_a = ca
        .iter()
        .map(|v| Integer::from(v.clone().unsigned_abs()))
        .max()
        .unwrap_or_else(|| Integer::from(0u32));
    let max_b = cb
        .iter()
        .map(|v| Integer::from(v.clone().unsigned_abs()))
        .max()
        .unwrap_or_else(|| Integer::from(0u32));
    let min_max = if max_a < max_b { max_a } else { max_b };
    let mut xi = min_max * Integer::from(2u32) + Integer::from(2u32);
    if xi <= Integer::from(2u32) {
        xi = Integer::from(3u32);
    }

    for _ in 0..MAX_RETRIES {
        let a_val = horner_eval(&ca, &xi);
        let b_val = horner_eval(&cb, &xi);
        let g_int = Integer::from(
            a_val
                .clone()
                .unsigned_abs()
                .gcd(b_val.clone().unsigned_abs()),
        );
        if g_int == 0 {
            return None;
        }
        let candidate = interpolate_integer(&g_int, var, &xi, &a.ctx, arena)?;
        let g = zpoly::primitive_positive(&candidate, arena);
        if !g.is_empty() {
            let fits_degrees = zpoly::deg_in_var(&g, var)
                <= zpoly::deg_in_var(a, var).min(zpoly::deg_in_var(b, var));
            let certified = if verify {
                a.divides(&g, big).is_some() && b.divides(&g, big).is_some()
            } else {
                fits_degrees
            };
            if certified {
                return Some(g);
            }
        }
        xi = (&xi * Integer::from(RETRY_NUM)) / Integer::from(RETRY_DEN);
    }
    None
}

fn estimate_eval_bits(p: &MPoly, var: usize, max_coeff: &Integer, xi_bits: u64) -> u64 {
    let deg = zpoly::deg_in_var(p, var);
    max_coeff
        .significant_bits()
        .saturating_add(xi_bits.saturating_mul(deg))
        .saturating_add(ceil_log2_usize(p.len().max(1)))
}

fn ceil_log2_usize(n: usize) -> u64 {
    if n <= 1 {
        0
    } else {
        (usize::BITS - (n - 1).leading_zeros()) as u64
    }
}

fn max_abs_coeff(p: &MPoly, big: &BigArena) -> Option<Integer> {
    let mut max = Integer::from(0u32);
    for &c in &p.coeffs {
        let v = c.to_bigval(big);
        if v.den != 1 {
            return None;
        }
        let a = Integer::from(v.num.unsigned_abs());
        if a > max {
            max = a;
        }
    }
    Some(max)
}

/// Dense ascending integer coefficients of a polynomial with a single
/// variable `var`.
fn dense_int_coeffs(p: &MPoly, var: usize, big: &BigArena) -> Option<Vec<Integer>> {
    let ctx = &p.ctx;
    let mut dense: Vec<Integer> = Vec::new();
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..p.len() {
        ctx.unpack(p.exps_of(i), &mut vars);
        let mut deg = 0usize;
        for (v, &e) in vars.iter().enumerate() {
            if v == var {
                deg = e as usize;
            } else if e != 0 {
                return None;
            }
        }
        let v = p.coeffs[i].to_bigval(big);
        if v.den != 1 {
            return None;
        }
        if dense.len() <= deg {
            dense.resize_with(deg + 1, || Integer::from(0u32));
        }
        dense[deg] += v.num;
    }
    while dense.last().is_some_and(|v| *v == 0) {
        dense.pop();
    }
    Some(dense)
}

fn horner_eval(coeffs: &[Integer], x: &Integer) -> Integer {
    let mut acc = Integer::from(0u32);
    for c in coeffs.iter().rev() {
        acc *= x;
        acc += c;
    }
    acc
}

/// Substitutes `var = xi`, produced as the constant-coefficient image in the
/// remaining variables.
fn eval_var_big(p: &MPoly, var: usize, xi: &Integer, arena: &Arena) -> Option<MPoly> {
    let big = arena.big_for(p.ctx.region);
    let ctx = p.ctx.clone();
    let max_deg = zpoly::deg_in_var(p, var) as usize;
    let xi_c = Coeff8::demote(BigVal::from_integer(xi.clone()), big);
    if xi_c.is_zero(big) {
        return None;
    }
    let mut powers = Vec::with_capacity(max_deg + 1);
    powers.push(Coeff8::ONE);
    for e in 1..=max_deg {
        powers.push(powers[e - 1].mul(xi_c, big));
    }
    let mut out = MPoly::with_capacity(ctx.clone(), p.len());
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let e = vars[var] as usize;
        vars[var] = 0;
        let c = p.coeffs[i].mul(powers[e], big);
        out.push_term(&ctx.pack(&vars), c);
    }
    out.normalize(arena);
    Some(out)
}

/// Expands each coefficient of `gamma` into balanced base-`xi` digits,
/// placing digit `k` at exponent `k` of `var`.
fn interpolate_var(
    gamma: &MPoly,
    var: usize,
    xi: &Integer,
    ctx: &zym_poly::MPolyCtx,
    arena: &Arena,
) -> Option<MPoly> {
    let big = arena.big_for(gamma.ctx.region);
    let mut out = MPoly::with_capacity(ctx.clone(), 0);
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..gamma.len() {
        gamma.ctx.unpack(gamma.exps_of(i), &mut vars);
        let v = gamma.coeffs[i].to_bigval(big);
        if v.den != 1 {
            return None;
        }
        expand_digits(&v.num, var, xi, ctx, big, &mut vars, &mut out);
    }
    out.normalize(arena);
    Some(out)
}

fn interpolate_integer(
    g: &Integer,
    var: usize,
    xi: &Integer,
    ctx: &zym_poly::MPolyCtx,
    arena: &Arena,
) -> Option<MPoly> {
    let big = arena.big_for(ctx.region);
    let mut out = MPoly::with_capacity(ctx.clone(), 0);
    let mut vars = vec![0u64; ctx.nvars];
    expand_digits(g, var, xi, ctx, big, &mut vars, &mut out);
    out.normalize(arena);
    Some(out)
}

fn expand_digits(
    value: &Integer,
    var: usize,
    xi: &Integer,
    ctx: &zym_poly::MPolyCtx,
    big: &BigArena,
    vars: &mut [u64],
    out: &mut MPoly,
) {
    let half = xi / Integer::from(2u32);
    let mut coeff = value.clone();
    let mut e: u64 = 0;
    while coeff != 0 {
        let (mut quotient, mut digit) = coeff.div_mod(xi);
        // Balanced representative in (-xi/2, xi/2].
        if digit > half {
            digit -= xi;
            quotient += Integer::from(1u32);
        }
        if digit != 0 {
            vars[var] = e;
            out.push_term(
                &ctx.pack(vars),
                Coeff8::demote(BigVal::from_integer(digit), big),
            );
        }
        coeff = quotient;
        e += 1;
    }
    vars[var] = 0;
}
