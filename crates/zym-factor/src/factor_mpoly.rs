//! Irreducible factorization over `Z[x_1, ..., x_n]`.
//!
//! * exact content and monomial factor extraction;
//! * Yun squarefree decomposition;
//! * content with respect to the main variable is factored recursively;
//! * a primitive polynomial that is quadratic in the main variable splits
//!   directly when its discriminant is an exact square of a polynomial;
//! * Wang's Leading Coefficient Correction: `lc(f)` is factored into
//!   irreducibles, and a deterministic evaluation point is chosen so
//!   `f(x, alpha)` stays squarefree and the prime-divisor condition assigns
//!   the true target leading coefficients `L_i` to the univariate factors;
//! * the univariate factors are lifted with those targets by
//!   [`crate::hensel::hensel_lift_multivariate`] (exact `Q[[z]]` lifting with
//!   truncation at the total degree of `f`) and recombined by exact division;
//! * if the LCC assignment is unavailable, the monic transformation
//!   `F(x) = lc(f)^(d-1) f(x / lc(f))` and the monic lifting path provide the
//!   fallback.
//!
//! Every returned factor is verified by exact division during recombination;
//! the debug build additionally checks `unit * prod f_i^e_i == input`.

use malachite_base::num::arithmetic::traits::{CheckedSqrt, UnsignedAbs};
use malachite_nz::integer::Integer;
use zym_core::{Arena, BigArena, BigVal, Coeff8};
use zym_poly::mpoly::MPoly;

use crate::factor::{factor_squarefree, Factorization};
use crate::factor_z::factor_univariate_z;
use crate::hensel::{deg_coeff, egcd_coeff, hensel_lift_multivariate};
use crate::zpoly;

/// Extension trait providing `MPoly::factor`.
pub trait FactorExt {
    fn factor(&self, arena: &Arena) -> Factorization;
}

impl FactorExt for MPoly {
    fn factor(&self, arena: &Arena) -> Factorization {
        factor_multivariate_z(self, arena)
    }
}

fn shift_main(p: &MPoly, main_var: usize, k: u64, arena: &Arena) -> MPoly {
    if k == 0 {
        return p.clone();
    }
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        vars[main_var] += k;
        out.push_term(&p.ctx.pack(&vars), p.coeffs[i]);
        vars[main_var] -= k;
    }
    out.normalize(arena);
    out
}

fn mul_repack(a: &MPoly, b: &MPoly, ctx: &zym_poly::ctx::MPolyCtx, arena: &Arena) -> MPoly {
    let m = zym_poly::mul_johnson(a, b, arena);
    m.repack_to_fit(ctx).unwrap_or(m)
}

fn add_repack(a: &MPoly, b: &MPoly, ctx: &zym_poly::ctx::MPolyCtx, arena: &Arena) -> MPoly {
    let s = zym_poly::add_polys(a, b, arena);
    s.repack_to_fit(ctx).unwrap_or(s)
}

fn pow_poly(a: &MPoly, k: u64, ctx: &zym_poly::ctx::MPolyCtx, arena: &Arena) -> MPoly {
    if k == 0 {
        return MPoly::one(ctx);
    }
    let mut acc = MPoly::one(ctx);
    let mut base = a.clone();
    let mut e = k;
    while e > 0 {
        if e & 1 == 1 {
            acc = mul_repack(&acc, &base, ctx, arena);
        }
        e >>= 1;
        if e > 0 {
            base = mul_repack(&base, &base, ctx, arena);
        }
    }
    acc
}

/// `F(x) = a^(d-1) f(x/a)`, monic in `main_var`.
fn monic_transform(f: &MPoly, main_var: usize, arena: &Arena) -> MPoly {
    let ctx = f.ctx.clone();
    let d = zpoly::deg_in_var(f, main_var);
    let a = zpoly::lc_in_var(f, main_var, arena);
    let terms = zpoly::coeff_terms(f, main_var, arena);
    let mut out = MPoly::zero(&ctx);
    for (e, coeff) in terms {
        if e == d {
            // Leading term: a * a^(-1) = 1.
            out = add_repack(
                &out,
                &shift_main(&MPoly::one(&ctx), main_var, e, arena),
                &ctx,
                arena,
            );
            continue;
        }
        let scale = pow_poly(&a, d - 1 - e, &ctx, arena);
        let c = mul_repack(&coeff, &scale, &ctx, arena);
        let shifted = shift_main(&c, main_var, e, arena);
        out = add_repack(&out, &shifted, &ctx, arena);
    }
    out.normalize(arena);
    out
}

/// `pp(H(a x))`: the inverse of the monic transformation for one factor.
fn map_back_factor(h: &MPoly, main_var: usize, a: &MPoly, arena: &Arena) -> MPoly {
    let ctx = h.ctx.clone();
    let mut out = MPoly::zero(&ctx);
    let mut vars = vec![0u64; h.ctx.nvars];
    for i in 0..h.len() {
        h.ctx.unpack(h.exps_of(i), &mut vars);
        let e = vars[main_var];
        let mut coeff = MPoly::constant(&ctx, h.coeffs[i]);
        if e > 0 {
            let scale = pow_poly(a, e, &ctx, arena);
            coeff = mul_repack(&coeff, &scale, &ctx, arena);
        }
        vars[main_var] = 0;
        let mono = MPoly::term_from_vars(&ctx, &vars, Coeff8::ONE);
        let main_mono = if e > 0 {
            let mut mv = vec![0u64; ctx.nvars];
            mv[main_var] = e;
            MPoly::term_from_vars(&ctx, &mv, Coeff8::ONE)
        } else {
            MPoly::one(&ctx)
        };
        let term = mul_repack(
            &coeff,
            &mul_repack(&mono, &main_mono, &ctx, arena),
            &ctx,
            arena,
        );
        out = add_repack(&out, &term, &ctx, arena);
    }
    out.normalize(arena);
    primitive_with_monomial(&out, arena)
}

/// Removes the scalar content *and* the common monomial factor, then
/// normalises the sign (the monic transformation can leave a spurious
/// monomial from the leading-coefficient factor `a`).
fn primitive_with_monomial(p: &MPoly, arena: &Arena) -> MPoly {
    if p.is_empty() {
        return p.clone();
    }
    let nvars = p.ctx.nvars;
    let mut mins = vec![u64::MAX; nvars];
    let mut vars = vec![0u64; nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for (j, &e) in vars.iter().enumerate() {
            mins[j] = mins[j].min(e);
        }
    }
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let mut reduced = Vec::with_capacity(nvars);
        for (j, &e) in vars.iter().enumerate() {
            reduced.push(e.saturating_sub(mins[j]));
        }
        out.push_term(&p.ctx.pack(&reduced), p.coeffs[i]);
    }
    out.normalize(arena);
    zpoly::primitive_positive(&out, arena)
}

fn eval_nonmain(p: &MPoly, main_var: usize, alpha: &[Coeff8], arena: &Arena) -> Vec<Coeff8> {
    let big: &BigArena = arena.big_for(p.ctx.region);
    let d = zpoly::deg_in_var(p, main_var) as usize;
    let mut out = vec![Coeff8::ZERO; d + 1];
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let mut c = p.coeffs[i];
        let mut ai = 0usize;
        for (j, &e) in vars.iter().enumerate() {
            if j == main_var {
                continue;
            }
            let a = alpha.get(ai).copied().unwrap_or(Coeff8::ZERO);
            ai += 1;
            if e > 0 {
                let mut pw = Coeff8::ONE;
                for _ in 0..e {
                    pw = pw.mul(a, big);
                }
                c = c.mul(pw, big);
            }
        }
        out[vars[main_var] as usize] = out[vars[main_var] as usize].add(c, big);
    }
    while out.last().map(|c| c.is_zero(big)).unwrap_or(false) {
        out.pop();
    }
    out
}

fn is_squarefree_coeff(d: &[Coeff8], big: &BigArena) -> bool {
    if d.len() <= 1 {
        return true;
    }
    let mut deriv = Vec::with_capacity(d.len() - 1);
    for (k, &c) in d.iter().enumerate().skip(1) {
        deriv.push(c.mul(Coeff8::from_i128(k as i128, big), big));
    }
    while deriv.last().map(|c| c.is_zero(big)).unwrap_or(false) {
        deriv.pop();
    }
    if deriv.is_empty() {
        return false;
    }
    let (g, _s, _t) = egcd_coeff(d, &deriv, big);
    deg_coeff(&g) == Some(0)
}

fn alpha_point(attempt: usize, nz: usize) -> Vec<Coeff8> {
    // Deterministic pseudo-random coordinates. The first attempts use distinct
    // primes: with a monomial leading coefficient (the common RC-product
    // case) Wang's prime-divisor condition then holds for every factor of the
    // specialization at once. Later attempts widen the coordinate bound
    // geometrically and keep the absolute values distinct, so symmetric
    // parameter names (`R1`/`R2`, `C1`/`C2`) cannot collapse distinct factors
    // into repeated roots.
    const PRIMES: [i64; 32] = [
        2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89,
        97, 101, 103, 107, 109, 113, 127, 131,
    ];
    let mut out = Vec::with_capacity(nz);
    if attempt < PRIMES.len() {
        // Rotate through the prime table; every coordinate gets a distinct
        // prime and no coordinate is ±1.
        let offset = attempt % PRIMES.len();
        for j in 0..nz {
            let prime = PRIMES[(j + offset) % PRIMES.len()];
            out.push(Coeff8::from_small_int_const(if j % 2 == 0 {
                prime
            } else {
                -prime
            }));
        }
        return out;
    }
    // Geometric widening: 4, 16, 128, 2048, then the same window re-seeded by
    // the attempt counter. SplitMix64 provides the deterministic stream.
    let stage = (attempt - PRIMES.len()) / 64;
    let bound: i64 = match stage {
        0 => 4,
        1 => 16,
        2 => 128,
        _ => 2048,
    };
    let mut state = (attempt as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xD1B5_4A32_D192_ED03);
    let mut used: Vec<i64> = Vec::with_capacity(nz);
    while out.len() < nz {
        state = splitmix64(state);
        let magnitude = 1 + (state >> 11) as i64 % bound;
        let negative = (state >> 7) & 1 == 1;
        let value = if negative { -magnitude } else { magnitude };
        if used.contains(&value.abs()) {
            continue;
        }
        used.push(value.abs());
        out.push(Coeff8::from_small_int_const(value));
    }
    out
}

/// SplitMix64: a tiny deterministic 64-bit mixer for evaluation coordinates.
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Value of `p` at the integer point `(base, base+1, base+2, ...)`, or `None`
/// when a coefficient is not a small integer or the evaluation overflows.
/// Used as a sound necessary condition before an exact division: if
/// `cand | rem` in `Z[x]`, then `cand(pt) | rem(pt)` in `Z`.
fn eval_at_point(p: &MPoly, base: i128) -> Option<i128> {
    let mut acc = 0i128;
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let c = p.coeffs[i].as_small_int()? as i128;
        let mut t = c;
        for (j, &e) in vars.iter().enumerate() {
            let b = base + j as i128;
            for _ in 0..e {
                t = t.checked_mul(b)?;
            }
        }
        acc = acc.checked_add(t)?;
    }
    Some(acc)
}

struct RecSearch<'a> {
    rem: &'a MPoly,
    lifted: &'a [MPoly],
    avail: &'a [bool],
    main_var: usize,
    max_deg: u64,
    arena: &'a Arena,
    /// `rem` evaluated at the fixed lattice point.
    rem_point: Option<i128>,
    /// Each lifted factor evaluated at the same point; the candidate product's
    /// value is the product of its factors' values, so the filter costs one
    /// multiplication per DFS node.
    lifted_point: &'a [Option<i128>],
}

impl<'a> RecSearch<'a> {
    fn dfs(
        &self,
        idx: usize,
        product: Option<MPoly>,
        product_point: Option<i128>,
    ) -> Option<(Vec<usize>, MPoly)> {
        if let Some(ref p) = product {
            if zpoly::deg_in_var(p, self.main_var) <= self.max_deg {
                // Sound one-point filter: a genuine divisor must divide the
                // remainder's value at every point.
                let passes = match (self.rem_point, product_point) {
                    (Some(r), Some(c)) => c == 0 || r % c == 0,
                    _ => true,
                };
                if passes {
                    let big = self.arena.big_for(self.rem.ctx.region);
                    if self.rem.divides(p, big).is_some() {
                        return Some((Vec::new(), p.clone()));
                    }
                }
            }
        }
        if idx >= self.lifted.len() {
            return None;
        }
        if !self.avail[idx] {
            return self.dfs(idx + 1, product, product_point);
        }
        let include = match (&product, product_point) {
            (Some(p), ev) => {
                let q = zym_poly::mul_johnson(p, &self.lifted[idx], self.arena);
                if zpoly::deg_in_var(&q, self.main_var) > self.max_deg {
                    None
                } else {
                    let q_ev = match (ev, self.lifted_point[idx]) {
                        (Some(a), Some(b)) => a.checked_mul(b),
                        _ => None,
                    };
                    Some((q, q_ev))
                }
            }
            (None, _) => Some((self.lifted[idx].clone(), self.lifted_point[idx])),
        };
        if let Some((q, q_ev)) = include {
            if let Some((mut idxs, prod)) = self.dfs(idx + 1, Some(q), q_ev) {
                idxs.push(idx);
                return Some((idxs, prod));
            }
        }
        self.dfs(idx + 1, product, product_point)
    }
}

fn recombine_monic(f: &MPoly, main_var: usize, lifted: &[MPoly], arena: &Arena) -> Vec<MPoly> {
    let big = arena.big_for(f.ctx.region);
    let mut rem = f.clone();
    let mut avail = vec![true; lifted.len()];
    let mut out: Vec<MPoly> = Vec::new();
    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > lifted.len() + 8 {
            break;
        }
        let d = zpoly::deg_in_var(&rem, main_var);
        if d == 0 {
            break;
        }
        let max_deg = d / 2;
        const SEARCH_POINT: i128 = 3;
        let lifted_point: Vec<Option<i128>> = lifted
            .iter()
            .map(|l| eval_at_point(l, SEARCH_POINT))
            .collect();
        let search = RecSearch {
            rem: &rem,
            lifted,
            avail: &avail,
            main_var,
            max_deg,
            arena,
            rem_point: eval_at_point(&rem, SEARCH_POINT),
            lifted_point: &lifted_point,
        };
        let Some((idxs, cand)) = search.dfs(0, None, Some(1)) else {
            break;
        };
        let Some(q) = rem.divides(&cand, big) else {
            break;
        };
        out.push(cand);
        rem = q;
        for i in idxs {
            avail[i] = false;
        }
    }
    if zpoly::deg_in_var(&rem, main_var) > 0 {
        out.push(rem);
    }
    out
}

fn eval_scalar_nonmain(
    p: &MPoly,
    main_var: usize,
    alpha: &[Coeff8],
    arena: &Arena,
) -> Option<Coeff8> {
    let big = arena.big_for(p.ctx.region);
    let mut acc = Coeff8::ZERO;
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let mut c = p.coeffs[i];
        let mut ai = 0usize;
        for (j, &e) in vars.iter().enumerate() {
            if j == main_var {
                if e != 0 {
                    return None;
                }
                continue;
            }
            let a = alpha.get(ai).copied().unwrap_or(Coeff8::ZERO);
            ai += 1;
            if e > 0 {
                let mut pw = Coeff8::ONE;
                for _ in 0..e {
                    pw = pw.mul(a, big);
                }
                c = c.mul(pw, big);
            }
        }
        acc = acc.add(c, big);
    }
    Some(acc)
}

/// Wang's prime-divisor condition: every irreducible leading-coefficient factor
/// `c_i(alpha)` must contribute a prime that divides no other `c_j(alpha)`.
/// This makes the assignment of the univariate leading coefficients to the
/// modular factors unique. The monic transformation used by
/// `monic_transform` then normalizes those targets to 1.
fn wang_lcc_ok(lc_factors: &[MPoly], main_var: usize, alpha: &[Coeff8], arena: &Arena) -> bool {
    let big = arena.big_for(lc_factors[0].ctx.region);
    let mut values: Vec<u128> = Vec::with_capacity(lc_factors.len());
    for c in lc_factors {
        let Some(v) = eval_scalar_nonmain(c, main_var, alpha, arena) else {
            return false;
        };
        let Some(int) = v.to_integer(big) else {
            return false;
        };
        let Ok(x) = i128::try_from(&int) else {
            return false;
        };
        if x == 0 {
            return false;
        }
        values.push(x.unsigned_abs());
    }
    for i in 0..values.len() {
        let mut v = values[i];
        let mut ok = false;
        let mut d = 2u128;
        while d * d <= v {
            if v % d == 0 {
                let distinct = values
                    .iter()
                    .enumerate()
                    .all(|(j, &w)| j == i || w % d != 0);
                if distinct {
                    ok = true;
                    break;
                }
                while v % d == 0 {
                    v /= d;
                }
            }
            d += if d == 2 { 1 } else { 2 };
        }
        if !ok && v > 1 {
            ok = values
                .iter()
                .enumerate()
                .all(|(j, &w)| j == i || w % v != 0);
        }
        if !ok {
            return false;
        }
    }
    true
}

fn factor_monic_multivariate(
    f: &MPoly,
    main_var: usize,
    lc_factors: &[MPoly],
    arena: &Arena,
) -> Vec<MPoly> {
    let _stage = zym_core::timer("fmp.monic");
    let big = arena.big_for(f.ctx.region);
    let d = zpoly::deg_in_var(f, main_var);
    if d <= 1 {
        return vec![f.clone()];
    }
    let nz = f.ctx.nvars - 1;
    let mut chosen: Option<(Vec<Coeff8>, Vec<MPoly>)> = None;
    for attempt in 0..2048usize {
        let alpha = alpha_point(attempt, nz);
        let dense = eval_nonmain(f, main_var, &alpha, arena);
        if dense.len() as u64 != d + 1 {
            continue;
        }
        if !is_squarefree_coeff(&dense, big) {
            continue;
        }
        if !lc_factors.is_empty() && !wang_lcc_ok(lc_factors, main_var, &alpha, arena) {
            continue;
        }
        let univar = {
            let mut out = MPoly::with_capacity(f.ctx.clone(), dense.len());
            let mut vars = vec![0u64; f.ctx.nvars];
            for (e, &c) in dense.iter().enumerate() {
                if c.is_zero(big) {
                    continue;
                }
                vars[main_var] = e as u64;
                out.push_term(&f.ctx.pack(&vars), c);
                vars[main_var] = 0;
            }
            out.normalize(arena);
            out
        };
        let fac = factor_univariate_z(&univar, main_var, arena);
        let mut factors = Vec::new();
        let mut ok = true;
        for (g, m) in &fac.factors {
            if *m != 1 {
                ok = false;
                break;
            }
            factors.push(g.clone());
        }
        if !ok {
            continue;
        }
        if factors.len() == 1 {
            return vec![f.clone()];
        }
        chosen = Some((alpha, factors));
        break;
    }
    let Some((alpha, factors)) = chosen else {
        // No usable specialization: returning the input as a single factor is
        // a valid (possibly incomplete) factorization, never a crash.
        return vec![f.clone()];
    };
    let ones = vec![MPoly::one(&f.ctx); factors.len()];
    let lifted = match hensel_lift_multivariate(f, main_var, &alpha, &factors, &ones, arena) {
        Ok(v) => v,
        Err(_) => return vec![f.clone()],
    };
    let raw = recombine_monic(f, main_var, &lifted, arena);
    let mut out: Vec<MPoly> = Vec::new();
    for h in raw {
        let hd = zpoly::deg_in_var(&h, main_var);
        if hd <= 1 || h == *f {
            out.push(h);
        } else {
            out.extend(factor_monic_multivariate(&h, main_var, &[], arena));
        }
    }
    out
}

fn univar_from_dense(
    dense: &[Coeff8],
    main_var: usize,
    ctx: &zym_poly::ctx::MPolyCtx,
    arena: &Arena,
) -> MPoly {
    let mut out = MPoly::with_capacity(ctx.clone(), dense.len());
    let mut vars = vec![0u64; ctx.nvars];
    for (e, &c) in dense.iter().enumerate() {
        if c.is_zero(&arena.big_for(ctx.region)) {
            continue;
        }
        vars[main_var] = e as u64;
        out.push_term(&ctx.pack(&vars), c);
        vars[main_var] = 0;
    }
    out.normalize(arena);
    out
}

fn coeff_i128(c: Coeff8, big: &BigArena) -> Option<i128> {
    if let Some(v) = c.as_small_int() {
        return Some(v as i128);
    }
    if let Some((n, d)) = c.as_small_rat() {
        return if d == 1 { Some(n as i128) } else { None };
    }
    let v = c.to_bigval(big);
    if v.den != 1 {
        return None;
    }
    i128::try_from(&v.num).ok()
}

fn valuation(mut v: u128, q: u128) -> u32 {
    let mut k = 0;
    while v % q == 0 {
        v /= q;
        k += 1;
    }
    k
}

fn distinguishing_prime(v: u128, others: &[u128]) -> Option<u128> {
    let mut x = v;
    let mut d = 2u128;
    while d * d <= x {
        if x % d == 0 {
            if others.iter().all(|&w| w % d != 0) {
                return Some(d);
            }
            while x % d == 0 {
                x /= d;
            }
        }
        d += if d == 2 { 1 } else { 2 };
    }
    if x > 1 && others.iter().all(|&w| w % x != 0) {
        return Some(x);
    }
    None
}

/// Assigns Wang's true leading coefficients to the univariate factors from the
/// p-adic valuations of the distinguishing primes of the irreducible factors of
/// `a = lc(f)`. The scalar content `a_unit` is placed on one univariate factor;
/// every placement is tried until the leading-coefficient product matches `a`
/// exactly and the specializations match the primitive factor lcs.
fn assign_lcc_targets(
    a: &MPoly,
    a_unit: Coeff8,
    a_factors: &[(MPoly, u32)],
    univar: &[MPoly],
    main_var: usize,
    alpha: &[Coeff8],
    arena: &Arena,
) -> Option<Vec<Vec<MPoly>>> {
    let big = arena.big_for(a.ctx.region);
    if a_factors.is_empty() || univar.is_empty() {
        return None;
    }
    // c_j(alpha), their absolute values and distinguishing primes.
    let mut values = Vec::with_capacity(a_factors.len());
    for (c, _) in a_factors {
        let v = eval_scalar_nonmain(c, main_var, alpha, arena)?;
        let int = v.to_integer(big)?;
        let abs = i128::try_from(&int).ok()?.unsigned_abs();
        if abs == 0 {
            return None;
        }
        values.push(abs);
    }
    let mut primes = Vec::with_capacity(values.len());
    for (j, &v) in values.iter().enumerate() {
        let others: Vec<u128> = values
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != j)
            .map(|(_, &w)| w)
            .collect();
        primes.push(distinguishing_prime(v, &others)?);
    }
    // Leading coefficients of the primitive univariate factors.
    let mut lc = Vec::with_capacity(univar.len());
    for u in univar {
        let dense = zym_poly::roots::dense_coeffs_in(u, main_var, arena)?;
        let lead = *dense.last()?;
        let v = coeff_i128(lead, big)?;
        if v <= 0 {
            return None;
        }
        lc.push(v as u128);
    }
    let unit_abs = {
        let int = a_unit.to_integer(big)?;
        let v = i128::try_from(&int).ok()?.unsigned_abs();
        if v == 0 {
            return None;
        }
        v
    };
    let ctx = a.ctx.clone();
    let mut a_norm = a.clone();
    a_norm.normalize(arena);
    let unit_expr = MPoly::constant(&ctx, a_unit);
    // The unit of `lc(f)`'s factorization may be -1, and it must still be
    // placed on one target (the targets' product has to equal `lc(f)` exactly,
    // sign included). Every target is a candidate when the unit is a sign, and
    // only divisors of `unit_abs` otherwise.
    let placements: Vec<Option<usize>> = if a_unit.is_one(big) {
        vec![None]
    } else {
        (0..univar.len())
            .filter(|&i| unit_abs == 1 || lc[i] % unit_abs == 0)
            .map(Some)
            .collect()
    };
    let mut solutions: Vec<Vec<MPoly>> = Vec::new();
    for placement in placements {
        let mut adjusted = lc.clone();
        if let Some(i) = placement {
            adjusted[i] /= unit_abs;
        }
        let mut targets = vec![MPoly::one(&ctx); univar.len()];
        let mut ok = true;
        for (j, (c, e_j)) in a_factors.iter().enumerate() {
            let q = primes[j];
            let t = valuation(values[j], q);
            if t == 0 {
                ok = false;
                break;
            }
            let mut assigned_total = 0u32;
            for (i, &l_i) in adjusted.iter().enumerate() {
                let k = valuation(l_i, q);
                if k % t != 0 {
                    ok = false;
                    break;
                }
                let copies = k / t;
                if copies == 0 {
                    continue;
                }
                if copies > *e_j {
                    ok = false;
                    break;
                }
                assigned_total += copies;
                for _ in 0..copies {
                    targets[i] = mul_repack(&targets[i], c, &ctx, arena);
                }
            }
            if !ok || assigned_total != *e_j {
                ok = false;
                break;
            }
        }
        if !ok {
            continue;
        }
        if let Some(i) = placement {
            targets[i] = mul_repack(&targets[i], &unit_expr, &ctx, arena);
        }
        let mut prod = MPoly::one(&ctx);
        for l in &targets {
            prod = mul_repack(&prod, l, &ctx, arena);
        }
        prod.normalize(arena);
        if prod != a_norm {
            continue;
        }
        let mut values_ok = true;
        for (i, l) in targets.iter().enumerate() {
            let Some(v) = eval_scalar_nonmain(l, main_var, alpha, arena) else {
                values_ok = false;
                break;
            };
            let Some(int) = v.to_integer(big) else {
                values_ok = false;
                break;
            };
            let abs = i128::try_from(&int).ok().map(|x| x.unsigned_abs());
            if abs != Some(lc[i]) {
                values_ok = false;
                break;
            }
        }
        if values_ok {
            solutions.push(targets);
        }
    }
    if solutions.is_empty() {
        None
    } else {
        Some(solutions)
    }
}

/// Minimal subset recombination for lifted factors that are not necessarily
/// monic: subsets are enumerated by increasing size, so the first exact divisor
/// is a single irreducible factor.
fn recombine_subsets(f: &MPoly, main_var: usize, lifted: &[MPoly], arena: &Arena) -> Vec<MPoly> {
    let _stage = zym_core::timer("fmp.lcc.recombine");
    let big: &BigArena = arena.big_for(f.ctx.region);
    let n = lifted.len();
    let mut avail = vec![true; n];
    let mut rem = f.clone();
    let mut out = Vec::new();
    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > n + 8 {
            break;
        }
        let d = zpoly::deg_in_var(&rem, main_var);
        if d == 0 {
            break;
        }
        let remaining = avail.iter().filter(|&&a| a).count();
        if remaining == 0 {
            break;
        }
        let d_rem = zpoly::deg_in_var(&rem, main_var);
        let mut found: Option<(Vec<usize>, MPoly)> = None;
        for size in 1..remaining {
            for mask in 0u32..(1u32 << n) {
                if mask.count_ones() as usize != size {
                    continue;
                }
                if (0..n).any(|i| mask & (1 << i) != 0 && !avail[i]) {
                    continue;
                }
                let mut cand = MPoly::one(&f.ctx);
                let mut idxs = Vec::with_capacity(size);
                for (i, l) in lifted.iter().enumerate() {
                    if mask & (1 << i) != 0 {
                        cand = mul_repack(&cand, l, &f.ctx, arena);
                        idxs.push(i);
                    }
                }
                if zpoly::deg_in_var(&cand, main_var) > d_rem / 2 {
                    continue;
                }
                if rem.divides(&cand, big).is_some() {
                    found = Some((idxs, cand));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let Some((indices, cand)) = found else {
            break;
        };
        let Some(q) = rem.divides(&cand, big) else {
            break;
        };
        out.push(zpoly::primitive_positive(&cand, arena));
        rem = q;
        for i in indices {
            avail[i] = false;
        }
    }
    if zpoly::deg_in_var(&rem, main_var) > 0 {
        out.push(zpoly::primitive_positive(&rem, arena));
    }
    out
}

/// Exact polynomial square root over `Z[x_1, ..., x_n]`: returns `r` with
/// `r * r == p` when `p` is a perfect square, otherwise `None`.
///
/// In a monomial order the leading monomial of a square is the square of the
/// leading monomial, so the leading term of `r` is fixed. The remaining terms
/// follow one at a time from the leading term of `p - r_partial^2`, which must
/// equal `2 * lead(r) * lead(next term)`; each accepted term cancels the
/// current leading term of the remainder, so at most `|p|` terms are possible.
fn exact_poly_sqrt(p: &MPoly, arena: &Arena) -> Option<MPoly> {
    let big = arena.big_for(p.ctx.region);
    if p.is_empty() {
        return Some(MPoly::zero(&p.ctx));
    }
    let ctx = p.ctx.clone();
    let nvars = ctx.nvars;
    let mut rem = p.clone();
    rem.normalize(arena);
    let mut root = MPoly::zero(&ctx);
    let mut vars = vec![0u64; nvars];
    let mut lead_vars = vec![0u64; nvars];
    for _ in 0..=p.len() {
        if rem.is_empty() {
            return Some(root);
        }
        let rem_coeff = rem.coeffs[0];
        ctx.unpack(rem.exps_of(0), &mut vars);
        let term = if root.is_empty() {
            // The leading term itself must be a square: even exponents and a
            // non-negative integer coefficient with an integral square root.
            let v = rem_coeff.to_bigval(big);
            if v.den != 1 || v.num < Integer::from(0u32) {
                return None;
            }
            let n = v.num.unsigned_abs();
            let s = n.checked_sqrt()?;
            let mut half = vec![0u64; nvars];
            for (h, &e) in half.iter_mut().zip(vars.iter()) {
                if e % 2 != 0 {
                    return None;
                }
                *h = e / 2;
            }
            let c = Coeff8::demote(BigVal::from_integer(Integer::from(s)), big);
            MPoly::term_from_vars(&ctx, &half, c)
        } else {
            ctx.unpack(root.exps_of(0), &mut lead_vars);
            let mut t_vars = vec![0u64; nvars];
            for (t, (&e, &l)) in t_vars.iter_mut().zip(vars.iter().zip(lead_vars.iter())) {
                if e < l {
                    return None;
                }
                *t = e - l;
            }
            let two_lead = root.coeffs[0].mul(Coeff8::from_i128(2, big), big);
            let c = rem_coeff.div(two_lead, big)?;
            if !c.is_integer(big) {
                return None;
            }
            MPoly::term_from_vars(&ctx, &t_vars, c)
        };
        root = add_repack(&root, &term, &ctx, arena);
        let sq = mul_repack(&root, &root, &ctx, arena);
        rem = add_repack(p, &zpoly::neg(&sq, big), &ctx, arena);
    }
    None
}

/// Splits a primitive polynomial that is quadratic in `main_var` when its
/// discriminant is an exact square.
///
/// Writing `f = a x^2 + b x + c` and `Delta = b^2 - 4 a c = s^2`, we have
/// `(a x + u)(a x + v) = a f` with `u = (b + s)/2` and `v = (b - s)/2`.
/// Since `b^2 - s^2 = 4 a c`, `b` and `s` have the same parity, so `u` and `v`
/// are integral. Dividing each candidate by `gcd(a, u)` resp. `gcd(a, v)` and
/// taking primitive parts removes the shared content; the product is verified
/// against `f` before the split is accepted, so a non-integral reconstruction
/// falls back to the lifting paths.
fn try_quadratic_split(f: &MPoly, main_var: usize, arena: &Arena) -> Option<(MPoly, MPoly)> {
    let _stage = zym_core::timer("fmp.quad_split");
    let big: &BigArena = arena.big_for(f.ctx.region);
    if zpoly::deg_in_var(f, main_var) != 2 {
        return None;
    }
    let ctx = f.ctx.clone();
    let a = zpoly::lc_in_var(f, main_var, arena);
    let b = zpoly::coeff_in_var(f, main_var, 1, arena);
    let c = zpoly::coeff_in_var(f, main_var, 0, arena);
    if a.is_empty() || c.is_empty() {
        return None;
    }
    let b2 = mul_repack(&b, &b, &ctx, arena);
    let ac = mul_repack(&a, &c, &ctx, arena);
    let four = MPoly::constant(&ctx, Coeff8::from_i128(4, big));
    let four_ac = mul_repack(&four, &ac, &ctx, arena);
    let delta = add_repack(&b2, &zpoly::neg(&four_ac, big), &ctx, arena);
    if delta.is_empty() {
        // A vanishing discriminant is a repeated root, not a squarefree split.
        return None;
    }
    let s = exact_poly_sqrt(&delta, arena)?;
    if s.is_empty() {
        return None;
    }
    let two = Coeff8::from_i128(2, big);
    let u = zpoly::scalar_div(&add_repack(&b, &s, &ctx, arena), two, big)?;
    let v = zpoly::scalar_div(&add_repack(&b, &zpoly::neg(&s, big), &ctx, arena), two, big)?;
    if u.is_empty() || v.is_empty() {
        return None;
    }
    let g1 = crate::gcd_dispatch::gcd(&a, &u, arena);
    let g2 = crate::gcd_dispatch::gcd(&a, &v, arena);
    let ax = shift_main(&a, main_var, 1, arena);
    let p = add_repack(&ax, &u, &ctx, arena);
    let q = add_repack(&ax, &v, &ctx, arena);
    let f1 = zpoly::primitive_positive(&p.divides(&g1, big)?, arena);
    let f2 = zpoly::primitive_positive(&q.divides(&g2, big)?, arena);
    if zpoly::is_constant(&f1) || zpoly::is_constant(&f2) {
        return None;
    }
    let prod = {
        let mut prod = mul_repack(&f1, &f2, &ctx, arena);
        prod.normalize(arena);
        prod
    };
    let mut target = f.clone();
    target.normalize(arena);
    if prod == target {
        Some((f1, f2))
    } else {
        None
    }
}

/// Deterministic specialization points for screening a Wang LCC assignment.
/// The values avoid `0` and the small integers used by [`alpha_point`] so the
/// screen never reuses the lifting point.
fn screen_point(attempt: usize, nz: usize) -> Vec<Coeff8> {
    const VALUES: [i64; 8] = [17, -19, 23, -29, 31, -37, 41, -43];
    (0..nz)
        .map(|j| Coeff8::from_small_int_const(VALUES[(attempt + j) % VALUES.len()]))
        .collect()
}

/// Cheap necessary condition for a Wang LCC assignment, evaluated before the
/// `2^n` subset recombination. A correct assignment makes every lifted factor
/// divide `primitive`, so its specialization at a point where it does not
/// vanish must divide the specialization of `primitive` (exact univariate
/// division). A failed division proves the assignment wrong; points where no
/// factor can be tested never reject.
fn lcc_specialization_screen(
    primitive: &MPoly,
    main_var: usize,
    lifted: &[MPoly],
    arena: &Arena,
) -> bool {
    let big = arena.big_for(primitive.ctx.region);
    let nz = primitive.ctx.nvars - 1;
    for attempt in 0..8usize {
        let beta = screen_point(attempt, nz);
        let fd = eval_nonmain(primitive, main_var, &beta, arena);
        if fd.is_empty() {
            continue;
        }
        let f_beta = univar_from_dense(&fd, main_var, &primitive.ctx, arena);
        let mut tested = false;
        let mut ok = true;
        for g in lifted {
            let gd = eval_nonmain(g, main_var, &beta, arena);
            if gd.is_empty() {
                continue;
            }
            tested = true;
            let g_beta = univar_from_dense(&gd, main_var, &primitive.ctx, arena);
            if f_beta.divides(&g_beta, big).is_none() {
                ok = false;
                break;
            }
        }
        if tested {
            return ok;
        }
    }
    true
}

fn try_lcc_factorization(
    primitive: &MPoly,
    main_var: usize,
    a: &MPoly,
    a_factors: &[(MPoly, u32)],
    a_unit: Coeff8,
    arena: &Arena,
) -> Option<Vec<MPoly>> {
    let _stage = zym_core::timer("fmp.lcc");
    let big = arena.big_for(primitive.ctx.region);
    let d = zpoly::deg_in_var(primitive, main_var);
    let nz = primitive.ctx.nvars - 1;
    for attempt in 0..4096usize {
        let alpha = alpha_point(attempt, nz);
        let dense = {
            let _t = zym_core::timer("fmp.lcc.eval");
            eval_nonmain(primitive, main_var, &alpha, arena)
        };
        let dbg = std::env::var_os("ZYM_FMP_TRACE").is_some() && attempt < 64;
        if dbg {
            let mut g: i128 = 0;
            let mut all_int = true;
            for c in &dense {
                match coeff_i128(*c, big) {
                    Some(v) => {
                        let a = v.abs();
                        g = gcd_i128_local(g, a);
                    }
                    None => all_int = false,
                }
            }
            let al: Vec<i64> = alpha
                .iter()
                .map(|c| c.as_small_int().unwrap_or(0))
                .collect();
            eprintln!(
                "lcc attempt {attempt} alpha={al:?} deg_ok={} content={} int={all_int} sf=?",
                dense.len() as u64 == d + 1,
                g
            );
        }
        if dense.len() as u64 != d + 1 || dense[d as usize].is_zero(big) {
            continue;
        }
        if !is_squarefree_coeff(&dense, big) {
            continue;
        }
        let univar = univar_from_dense(&dense, main_var, &primitive.ctx, arena);
        let fac = {
            let _t = zym_core::timer("fmp.lcc.univar");
            factor_univariate_z(&univar, main_var, arena)
        };
        let unit = fac.unit;
        let mut factors = Vec::with_capacity(fac.factors.len());
        let mut ok = true;
        for (u, m) in &fac.factors {
            if *m != 1 {
                ok = false;
                break;
            }
            factors.push(u.clone());
        }
        if !ok || factors.is_empty() {
            continue;
        }
        if factors.len() == 1 {
            // An irreducible univariate specialization (degrees are preserved
            // because every factor lc is nonzero at alpha) proves that the
            // primitive input is irreducible. The specialization's leading
            // coefficient may be any non-zero rational — it is the unit of the
            // univariate factorization — so it does not restrict the
            // conclusion.
            return Some(vec![zpoly::primitive_positive(primitive, arena)]);
        }
        // The assignment path below needs a positive leading coefficient at
        // the evaluation point and a primitive specialization. Neither is
        // required by the irreducibility conclusion above, so they are tested
        // only now.
        let Some(av) = eval_scalar_nonmain(a, main_var, &alpha, arena) else {
            continue;
        };
        let Some(ai) = av.to_integer(big) else {
            continue;
        };
        if i128::try_from(&ai).ok().unwrap_or(0) <= 0 {
            continue;
        }
        {
            let mut content: i128 = 0;
            let mut integral = true;
            for &c in &dense {
                match coeff_i128(c, big) {
                    Some(v) => content = gcd_i128_local(content, v.abs()),
                    None => {
                        integral = false;
                        break;
                    }
                }
            }
            if !integral || content != 1 || !unit.is_one(big) {
                continue;
            }
        }
        let Some(assignments) = ({
            let _t = zym_core::timer("fmp.lcc.assign");
            assign_lcc_targets(a, a_unit, a_factors, &factors, main_var, &alpha, arena)
        }) else {
            continue;
        };
        // Pre-screen the candidates before paying for lifting and
        // recombination. Duplicate target vectors repeat the identical lift,
        // and a lifted factor that fails the specialization division test
        // cannot come from the true assignment; both screens only discard
        // candidates that provably cannot succeed.
        let screen = assignments.len() > 1;
        let mut seen: Vec<Vec<MPoly>> = Vec::new();
        for targets in assignments {
            if screen {
                if seen.contains(&targets) {
                    continue;
                }
                seen.push(targets.clone());
            }
            let Ok(lifted) = ({
                let _t = zym_core::timer("fmp.lcc.hensel");
                hensel_lift_multivariate(primitive, main_var, &alpha, &factors, &targets, arena)
            }) else {
                continue;
            };
            if screen && !lcc_specialization_screen(primitive, main_var, &lifted, arena) {
                continue;
            }
            let recombined = recombine_subsets(primitive, main_var, &lifted, arena);
            // Accept only a complete factorization into at least two factors.
            let mut prod = MPoly::one(&primitive.ctx);
            for g in &recombined {
                prod = mul_repack(&prod, g, &primitive.ctx, arena);
            }
            prod.normalize(arena);
            let mut pprim = primitive.clone();
            pprim.normalize(arena);
            if prod == pprim && recombined.len() >= 2 {
                return Some(recombined);
            }
        }
    }
    None
}

/// Main-variable score `(lc term count, lc total degree, degree in the
/// variable, index)` ascending.
///
/// A constant or single-monomial leading coefficient is preferred over a
/// multi-term one, which avoids Wang's leading-coefficient correction (and the
/// monic-transform fallback) whenever a simpler variable order exists; among
/// equally simple leading coefficients the lower degree wins because the lift
/// cost grows with it. Ties keep the lowest index for determinism.
pub(crate) fn choose_main_var(p: &MPoly, active: &[usize], arena: &Arena) -> usize {
    // A/B switch for the ledger: `ZYM_MAIN_DEGREE_FIRST=1` restores the
    // degree-first order that zv4 used before the objective's score was put in.
    let degree_first = std::env::var_os("ZYM_MAIN_DEGREE_FIRST").is_some();
    *active
        .iter()
        .min_by_key(|&&j| {
            let lc = zpoly::lc_in_var(p, j, arena);
            let lc_terms = lc.len();
            let lc_deg: u64 = lc.max_per_var_small().iter().sum();
            if degree_first {
                let lc_nonconst = !zpoly::is_constant(&lc);
                (zpoly::deg_in_var(p, j), u64::from(lc_nonconst), 0, j)
            } else {
                (lc_terms as u64, lc_deg, zpoly::deg_in_var(p, j), j)
            }
        })
        .expect("non-empty")
}

/// `Some(D)` when every term has total degree `D > 0`.
fn homogeneous_degree(p: &MPoly) -> Option<u64> {
    if p.is_empty() {
        return None;
    }
    let mut degree: Option<u64> = None;
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let d: u64 = vars.iter().sum();
        match degree {
            None => degree = Some(d),
            Some(e) if e == d => {}
            _ => return None,
        }
    }
    match degree {
        Some(d) if d > 0 => Some(d),
        _ => None,
    }
}

/// `f(x_1, ..., x_h = 1, ...)` in the same context (the `x_h` exponent is
/// dropped from every term).
fn dehomogenize(p: &MPoly, h: usize, arena: &Arena) -> MPoly {
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        vars[h] = 0;
        out.push_term(&p.ctx.pack(&vars), p.coeffs[i]);
    }
    out.normalize(arena);
    out
}

/// Re-homogenizes `g` to total degree `deg(g)` in the variables of `ctx` by
/// multiplying every term by `x_h^(deg(g) - deg(term))`.
fn rehomogenize(
    g: &MPoly,
    h: usize,
    ctx: &zym_poly::ctx::MPolyCtx,
    arena: &Arena,
) -> Option<MPoly> {
    let mut total = 0u64;
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..g.len() {
        g.ctx.unpack(g.exps_of(i), &mut vars);
        total = total.max(vars.iter().sum::<u64>());
    }
    let mut out = MPoly::with_capacity(ctx.clone(), g.len());
    for i in 0..g.len() {
        g.ctx.unpack(g.exps_of(i), &mut vars);
        let term_deg: u64 = vars.iter().sum();
        vars[h] += total - term_deg;
        if !ctx.fits(&vars) {
            return None;
        }
        out.push_term(&ctx.pack(&vars), g.coeffs[i]);
    }
    out.normalize(arena);
    Some(zpoly::primitive_positive(&out, arena))
}

fn gcd_i128_local(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn dbg_last_reason() -> bool {
    std::env::var_os("ZYM_FMP_TRACE").is_some()
}

/// `true` when `p` is primitive with respect to some variable in which it is
/// linear. Such a polynomial is irreducible: a factorisation `p = g h` would
/// split the degree one between the factors, so one of them would be
/// independent of that variable and divide `p`'s content in it, which is a
/// constant.
pub(crate) fn linear_and_primitive(p: &MPoly, arena: &Arena) -> bool {
    for j in 0..p.ctx.nvars {
        if zpoly::deg_in_var(p, j) != 1 {
            continue;
        }
        if zpoly::is_constant(&zpoly::content_var(p, j, arena)) {
            return true;
        }
    }
    false
}

pub(crate) fn factor_component(
    comp: &MPoly,
    mult: u32,
    out: &mut Vec<(MPoly, u32)>,
    arena: &Arena,
) {
    let _stage = zym_core::timer("fmp.component");
    let big: &BigArena = arena.big_for(comp.ctx.region);
    if comp.is_empty() || zpoly::is_constant(comp) {
        return;
    }
    let active: Vec<usize> = (0..comp.ctx.nvars)
        .filter(|&j| zpoly::deg_in_var(comp, j) > 0)
        .collect();
    if active.is_empty() {
        return;
    }
    if active.len() == 1 {
        let fac = factor_univariate_z(comp, active[0], arena);
        for (g, m) in fac.factors {
            out.push((g, m * mult));
        }
        return;
    }
    // Per-variable content pre-splitting. The content of `comp` with respect
    // to `x_k` is the GCD of the coefficients of `x_k^j`; it is a product of
    // the irreducible factors that do not involve `x_k`. Whenever it is
    // non-constant the polynomial factors exactly as `content * primitive`
    // into coprime pieces, so recursing on both is a sound split. Separable
    // circuit products such as `(R1*C1*s + 1)*(R2*C2*s + 1)*...` peel off
    // here in microseconds, without ever choosing an evaluation point.
    // Variables are tried in ascending degree: a variable of degree one gives
    // the cheapest coefficient GCD.
    {
        let _t = zym_core::timer("fmp.vcontent");
        let mut order: Vec<usize> = active.clone();
        order.zym_stable_by_key(|&j| (zpoly::deg_in_var(comp, j), j));
        for var in order {
            let content = zpoly::content_var(comp, var, arena);
            if content.is_empty() || zpoly::is_constant(&content) {
                continue;
            }
            let Some(quotient) = comp.divides(&content, big) else {
                continue;
            };
            if quotient.is_empty() || zpoly::is_constant(&quotient) {
                continue;
            }
            factor_component(&content, mult, out, arena);
            factor_component(&quotient, mult, out, arena);
            return;
        }
    }
    // Main variable: leading-coefficient complexity first, then degree.
    let main_var = {
        let _t = zym_core::timer("fmp.choose");
        choose_main_var(comp, &active, arena)
    };
    // Modular route on the whole component: its certificate covers the
    // content too, so a success skips the main-variable content gcd entirely.
    if crate::modular_factor::modular_factor_enabled() && comp.ctx.nvars <= 5 {
        // Exact quadratic-discriminant split first: for a primitive quadratic
        // whose discriminant is a perfect square this factors in polynomial
        // arithmetic, while the modular/Hensel route below can spend
        // milliseconds lifting. Separable circuit products such as
        // `(R1*C1*s + 1)*(R2*C2*s + 1)` hit this case (discriminant
        // `(R1*C1 - R2*C2)^2`) and previously fell through to multivariate
        // Hensel, a measured 31x cliff over the 3-stage shape.
        for &v in &active {
            if zpoly::deg_in_var(comp, v) != 2 {
                continue;
            }
            if let Some((g1, g2)) = try_quadratic_split(comp, v, arena) {
                factor_component(&g1, mult, out, arena);
                factor_component(&g2, mult, out, arena);
                return;
            }
        }
        let lc_full = zpoly::lc_in_var(comp, main_var, arena);
        if !zpoly::is_constant(&lc_full) {
            if let Some(factors) = crate::modular_factor::try_modular_factor(comp, main_var, arena)
            {
                let mut comp_norm = comp.clone();
                comp_norm.normalize(arena);
                for g in factors {
                    if zpoly::is_constant(&g) || g.is_empty() {
                        continue;
                    }
                    let mut g_norm = g.clone();
                    g_norm.normalize(arena);
                    if g_norm == comp_norm || linear_and_primitive(&g, arena) {
                        out.push((g, mult));
                    } else {
                        factor_component(&g, mult, out, arena);
                    }
                }
                return;
            }
        }
    }
    let content = {
        let _t = zym_core::timer("fmp.cvars");
        zpoly::content_var(comp, main_var, arena)
    };
    let primitive = if zpoly::is_constant(&content) {
        comp.clone()
    } else {
        comp.divides(&content, big)
            .expect("content divides the polynomial")
    };
    if !zpoly::is_constant(&content) {
        let c_fac = factor_multivariate_z_inner(&content, arena);
        for (g, m) in c_fac.factors {
            out.push((g, m * mult));
        }
    }
    if zpoly::is_constant(&primitive) {
        return;
    }
    let d = zpoly::deg_in_var(&primitive, main_var);
    if d <= 1 {
        out.push((zpoly::primitive_positive(&primitive, arena), mult));
        return;
    }
    let active_p: Vec<usize> = (0..primitive.ctx.nvars)
        .filter(|&j| zpoly::deg_in_var(&primitive, j) > 0)
        .collect();
    // Homogeneous dehomogenization: setting one variable to 1 drops a
    // dimension; for two variables the image is univariate and goes straight
    // to the univariate kernel. Every irreducible factor of a homogeneous
    // polynomial is homogeneous, so re-homogenizing each returned factor to
    // its own total degree reconstructs the factorization exactly.
    if active_p.len() >= 2 {
        let _t = zym_core::timer("fmp.homog");
        if let Some(_deg) = homogeneous_degree(&primitive) {
            let h = *active_p
                .iter()
                .max_by_key(|&&j| (zpoly::deg_in_var(&primitive, j), std::cmp::Reverse(j)))
                .expect("non-empty");
            let dehom = dehomogenize(&primitive, h, arena);
            let fac = factor_multivariate_z_inner(&dehom, arena);
            if fac.unit.is_one(big) {
                let mut parts: Vec<(MPoly, u32)> = Vec::with_capacity(fac.factors.len());
                let mut ok = true;
                for (g, m) in fac.factors {
                    match rehomogenize(&g, h, &primitive.ctx, arena) {
                        Some(r) if !zpoly::is_constant(&r) => parts.push((r, m * mult)),
                        Some(_) => {}
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    out.extend(parts);
                    return;
                }
            }
        }
    }
    // Exact quadratic discriminant split: try every active variable that
    // occurs quadratically, not only the main variable. A primitive quadratic
    // whose discriminant is a perfect square splits into two factors linear in
    // that variable without Wang LCC or Hensel lifting.
    {
        let _t = zym_core::timer("fmp.quad");
        for &v in &active_p {
            if zpoly::deg_in_var(&primitive, v) != 2 {
                continue;
            }
            if let Some((g1, g2)) = try_quadratic_split(&primitive, v, arena) {
                factor_component(&g1, mult, out, arena);
                factor_component(&g2, mult, out, arena);
                return;
            }
        }
    }
    let a = zpoly::lc_in_var(&primitive, main_var, arena);
    // Modular route: factor the specialization over F_p, lift modulo p,
    // reconstruct the integer factors with balanced residues and certify each
    // by exact division. Every returned factor divides the input and the
    // product is checked against it, so a success is a proven factorization;
    // any failure falls through to the exact integer routes below.
    // The route competes with the exact Wang-LCC path (non-constant leading
    // coefficient); a constant leading coefficient already takes the cheap
    // monic transform below.
    if !zpoly::is_constant(&a) && crate::modular_factor::modular_factor_enabled() {
        if let Some(factors) =
            crate::modular_factor::try_modular_factor(&primitive, main_var, arena)
        {
            let mut prim_norm = primitive.clone();
            prim_norm.normalize(arena);
            for g in factors {
                if zpoly::is_constant(&g) || g.is_empty() {
                    continue;
                }
                let mut g_norm = g.clone();
                g_norm.normalize(arena);
                if g_norm == prim_norm || linear_and_primitive(&g, arena) {
                    out.push((g, mult));
                } else {
                    factor_component(&g, mult, out, arena);
                }
            }
            return;
        }
    }
    // Wang's Leading Coefficient Correction: factor the true leading
    // coefficient, assign the irreducible factors to the univariate factors
    // via the prime-divisor condition, and lift with those exact targets.
    if !zpoly::is_constant(&a) {
        let a_fac = factor_multivariate_z_inner(&a, arena);
        if dbg_last_reason() {
            eprintln!("lcc: LCC succeeded for main_var={main_var}");
        }
        if let Some(factors) =
            try_lcc_factorization(&primitive, main_var, &a, &a_fac.factors, a_fac.unit, arena)
        {
            // Recombination can only recover the groups of lifted factors that
            // the chosen specialization resolves; when the specialization is
            // coarser than the true factorization a returned factor may still be
            // reducible. Recursing (exactly like the monic path) guarantees
            // irreducible output.
            // `try_lcc_factorization` returns the input itself when an
            // irreducible specialization proves it irreducible; that result
            // must not be re-entered.
            let mut prim_norm = primitive.clone();
            prim_norm.normalize(arena);
            for g in factors {
                if zpoly::is_constant(&g) || g.is_empty() {
                    continue;
                }
                let mut g_norm = g.clone();
                g_norm.normalize(arena);
                if g_norm == prim_norm || linear_and_primitive(&g, arena) {
                    out.push((g, mult));
                } else {
                    factor_component(&g, mult, out, arena);
                }
            }
            return;
        }
    }
    // Fallback: monic transformation (equivalent target normalization).
    let lc_factors: Vec<MPoly> = if zpoly::is_constant(&a) {
        Vec::new()
    } else {
        let lc_fac = factor_multivariate_z_inner(&a, arena);
        lc_fac.factors.into_iter().map(|(f, _)| f).collect()
    };
    let f_monic = monic_transform(&primitive, main_var, arena);
    let monic_factors = factor_monic_multivariate(&f_monic, main_var, &lc_factors, arena);
    for h in monic_factors {
        let mapped = map_back_factor(&h, main_var, &a, arena);
        if zpoly::is_constant(&mapped) || mapped.is_empty() {
            continue;
        }
        out.push((mapped, mult));
    }
}

/// The unique variable of positive degree when `f` is univariate, i.e. exactly
/// one variable occurs with a non-zero exponent. Constants and the empty
/// polynomial yield `None`; they need no univariate kernel.
fn univariate_var(f: &MPoly) -> Option<usize> {
    let ctx = &f.ctx;
    let fpm = ctx.fields_per_word;
    let bits = ctx.bits as usize;
    let mask = ctx.field_mask();
    let mut found: Option<usize> = None;
    for i in 0..f.len() {
        let words = f.exps_of(i);
        for j in 0..ctx.nvars {
            let slot = ctx.var_field[j];
            let e = (words[slot / fpm] >> ((slot % fpm) * bits)) & mask;
            if e == 0 {
                continue;
            }
            match found {
                None => found = Some(j),
                Some(v) if v == j => {}
                Some(_) => return None,
            }
        }
    }
    found
}

/// Full irreducible factorization over `Z[x_1, ..., x_n]`.
/// Irreducible factorization over `Z[x_1, ..., x_n]`.
///
/// A univariate input (exactly one variable of positive degree) is handed
/// straight to [`factor_univariate_z`]: that kernel already performs the
/// scalar/monomial content split, the squarefree decomposition and the
/// deterministic sort, and it only writes the unit and the final factors, so
/// the private arena and its export round-trip would add nothing.
///
/// For genuinely multivariate input the computation runs in a private arena:
/// every intermediate `MPoly` coefficient (including those produced by
/// `mul_johnson` inside the Wang / Zassenhaus / Hensel pipeline) lives outside
/// the caller's `base_big`. Only the final factors are copied back, and a
/// coefficient is promoted to the caller's arena only when it cannot be
/// demoted inline.
pub fn factor_multivariate_z(f: &MPoly, arena: &Arena) -> Factorization {
    let _stage = zym_core::timer("factor_multivariate_z");
    if let Some(var) = univariate_var(f) {
        return factor_univariate_z(f, var, arena);
    }
    let local = zym_core::private_arena();
    let localized = copy_mpoly_between(f, arena, &local);
    let fac = factor_multivariate_z_inner(&localized, &local);
    export_factorization(fac, &local, arena)
}

fn copy_mpoly_between(p: &MPoly, src: &Arena, dst: &Arena) -> MPoly {
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    for i in 0..p.len() {
        let c = p.coeffs[i];
        let c = if c.is_big() {
            let v = src
                .big_of_coeff(c)
                .get(c.big_id().expect("big coefficient"))
                .as_ref()
                .clone();
            Coeff8::demote(v, dst.big_for(zym_core::RegionKind::Base))
        } else {
            c
        };
        out.push_term(p.exps_of(i), c);
    }
    out
}

fn export_factorization(fac: Factorization, src: &Arena, dst: &Arena) -> Factorization {
    let unit = if fac.unit.is_big() {
        let v = src
            .big_of_coeff(fac.unit)
            .get(fac.unit.big_id().expect("big unit"))
            .as_ref()
            .clone();
        Coeff8::demote(v, dst.big_for(zym_core::RegionKind::Base))
    } else {
        fac.unit
    };
    let factors = fac
        .factors
        .into_iter()
        .map(|(p, m)| (copy_mpoly_between(&p, src, dst), m))
        .collect();
    Factorization { unit, factors }
}

fn factor_multivariate_z_inner(f: &MPoly, arena: &Arena) -> Factorization {
    if f.bits >= 64 {
        return factor_multivariate_z_impl(f, arena);
    }
    // Working width: every intermediate degree in the pipeline is bounded by
    // `(deg + 1)^2` — the monic transform raises the leading coefficient,
    // whose degree is at most `deg - deg_main`, to the power `deg_main - 1`,
    // and its inverse map raises it to at most `deg_main`; every other step
    // only multiplies or divides polynomials of degree at most `deg`. Pick the
    // narrowest standard guarded width that covers that bound: narrower fields
    // keep exponent vectors in one 64-bit word, which makes every `MPoly`
    // operation in the pipeline cheaper. The fixed 64-bit width was the
    // conservative default.
    let total_deg: u64 = f.max_per_var_small().iter().sum();
    let side = total_deg.saturating_add(1);
    let need = side.saturating_mul(side);
    let wide_bits = if need < (1 << 15) {
        16
    } else if need < (1 << 20) {
        21
    } else {
        64
    };
    let wide = {
        let _t = zym_core::timer("fmp.repack");
        f.repack(wide_bits)
    };
    let mut fac = factor_multivariate_z_impl(&wide, arena);
    let target = &f.ctx;
    let _t = zym_core::timer("fmp.unrepack");
    for (p, _) in fac.factors.iter_mut() {
        if let Some(q) = p.clone().repack_to_fit(target) {
            *p = q;
        }
    }
    let _ = &arena;
    fac
}

fn factor_multivariate_z_impl(f: &MPoly, arena: &Arena) -> Factorization {
    let _stage = zym_core::timer("fmp.entry");
    let big: &BigArena = arena.big_for(f.ctx.region);
    let cleared = {
        let _t = zym_core::timer("fmp.clear");
        zpoly::clear_denominators(f, big).unwrap_or_else(|| f.clone())
    };
    if cleared.is_empty() {
        return Factorization {
            unit: Coeff8::ZERO,
            factors: Vec::new(),
        };
    }
    let (mut content, mut pp) = {
        let _t = zym_core::timer("fmp.content");
        zpoly::content_and_pp(&cleared, big)
    };
    if pp.is_empty() {
        return Factorization {
            unit: Coeff8::ZERO,
            factors: Vec::new(),
        };
    }
    if pp.coeffs[0].is_negative(big) {
        content = content.neg(big);
        pp = zpoly::neg(&pp, big);
    }
    let lcm = if cleared != *f {
        zpoly::scalar_multiple(&cleared, f, big).unwrap_or(Coeff8::ONE)
    } else {
        Coeff8::ONE
    };
    let mut unit = content.div(lcm, big).unwrap_or(content);
    let mut out: Vec<(MPoly, u32)> = Vec::new();

    // Monomial content.
    let nvars = pp.ctx.nvars;
    let mut min_exp = vec![u64::MAX; nvars];
    let mut vars = vec![0u64; nvars];
    for i in 0..pp.len() {
        pp.ctx.unpack(pp.exps_of(i), &mut vars);
        for (j, &e) in vars.iter().enumerate() {
            min_exp[j] = min_exp[j].min(e);
        }
    }
    let mut monomial = pp.clone();
    for (j, &e) in min_exp.iter().enumerate() {
        if e != 0 && e != u64::MAX {
            let mut v = vec![0u64; nvars];
            v[j] = e;
            let term = MPoly::term_from_vars(&pp.ctx, &v, Coeff8::ONE);
            if let Some(q) = monomial.divides(&term, big) {
                monomial = q;
            }
            let mut v1 = vec![0u64; nvars];
            v1[j] = 1;
            out.push((MPoly::term_from_vars(&pp.ctx, &v1, Coeff8::ONE), e as u32));
        }
    }
    // Exact quadratic-discriminant split before the top-level modular route.
    // `try_modular_factorization` only accepts up to five variables, and for a
    // separable quadratic (for example the two-stage RC product, whose
    // discriminant is `(R1*C1 - R2*C2)^2`) it would spend milliseconds in
    // multivariate Hensel. The squarefree decomposition supplies the correct
    // multiplicities, and any component that does not split falls back to the
    // modular route unchanged.
    let mut modular_handled = false;
    if !zpoly::is_constant(&monomial) && !monomial.is_empty() && nvars <= 5 {
        let mut has_quadratic = false;
        for v in 0..nvars {
            if zpoly::deg_in_var(&monomial, v) == 2 {
                has_quadratic = true;
                break;
            }
        }
        if has_quadratic {
            let _t = zym_core::timer("fmp.quad_entry");
            let sf = factor_squarefree(&monomial, arena);
            let mut parts: Vec<(MPoly, u32)> = Vec::new();
            let mut complete = true;
            for (comp, mult) in &sf.factors {
                let mut split = false;
                for v in 0..nvars {
                    if zpoly::deg_in_var(comp, v) != 2 {
                        continue;
                    }
                    if let Some((g1, g2)) = try_quadratic_split(comp, v, arena) {
                        factor_component(&g1, *mult, &mut parts, arena);
                        factor_component(&g2, *mult, &mut parts, arena);
                        split = true;
                        break;
                    }
                }
                if !split {
                    complete = false;
                    break;
                }
            }
            if complete {
                unit = unit.mul(sf.content, big);
                out.extend(parts);
                modular_handled = true;
            }
        }
    }
    if !modular_handled && !zpoly::is_constant(&monomial) && !monomial.is_empty() {
        // The modular route certifies the whole polynomial, multiplicities
        // included, so a success skips the squarefree decomposition and its
        // certificate.
        let _t = zym_core::timer("fmp.modular_entry");
        modular_handled =
            crate::modular_factor::try_modular_factorization(&monomial, arena, &mut out);
    }
    if !modular_handled {
        if !zpoly::is_constant(&monomial) && !monomial.is_empty() {
            let sf = {
                let _t = zym_core::timer("fmp.squarefree");
                factor_squarefree(&monomial, arena)
            };
            unit = unit.mul(sf.content, big);
            for (comp, mult) in sf.factors {
                factor_component(&comp, mult, &mut out, arena);
            }
        } else if zpoly::is_constant(&monomial) {
            unit = unit.mul(monomial.coeffs[0], big);
        }
    }
    out.retain(|(p, _)| !zpoly::is_constant(p) && !p.is_empty());
    // The total degree is part of the ordering; cache it once per factor in a
    // reused buffer instead of recomputing two fresh vectors per comparison.
    let mut degrees = vec![0u64; pp.ctx.nvars];
    {
        let _sort = zym_core::timer("fmp.sort");
        let ord = pp.ctx.ord;
        let nvars = pp.ctx.nvars;
        // The historical order is the one the fixed 64-bit working context
        // produced: `Lex` compares the packed words from the last variable to
        // the first, degree orderings compare the variables forward with the
        // total degree last. Reproduce that order from the unpacked
        // exponents, so it no longer depends on the working field width.
        out.zym_stable_by_cached_key(|(p, m)| {
            if degrees.len() != p.ctx.nvars {
                degrees.resize(p.ctx.nvars, 0);
            }
            p.max_per_var_into(&mut degrees);
            let total: u64 = degrees.iter().sum();
            let mut vars = vec![0u64; nvars];
            let mut key: Vec<u64> = Vec::with_capacity(p.len() * (nvars + 1));
            for i in 0..p.len() {
                p.ctx.unpack(p.exps_of(i), &mut vars);
                match ord {
                    zym_poly::Ordering::Lex => key.extend(vars.iter().rev()),
                    _ => {
                        key.extend(vars.iter());
                        key.push(vars.iter().sum::<u64>());
                    }
                }
            }
            (total, key, *m)
        });
    }
    // Recover the exact scalar from the product. The modular/squarefree/
    // monic-normalisation paths may have moved content around (or dropped a
    // non-monic component's leading coefficient), so accumulating `unit`
    // through the stages is not reliable. `exact_unit` enforces
    // `f == unit * prod(f_i^m_i)` by construction.
    if let Some(exact) = zpoly::exact_unit(f, &out, arena) {
        unit = exact;
    }
    {
        let _t = zym_core::timer("fmp.verify");
        debug_assert!(
            verify(&unit, &out, f, arena),
            "multivariate factorization reconstruction failed"
        );
    }
    Factorization { unit, factors: out }
}

fn verify(unit: &Coeff8, factors: &[(MPoly, u32)], f: &MPoly, arena: &Arena) -> bool {
    let big: &BigArena = arena.big_for(f.ctx.region);
    let ctx = f.ctx.clone();
    let mut acc = MPoly::constant(&ctx, *unit);
    for (p, m) in factors {
        let mut q = MPoly::one(&ctx);
        for _ in 0..*m {
            q = mul_repack(&q, p, &ctx, arena);
        }
        acc = mul_repack(&acc, &q, &ctx, arena);
    }
    acc.normalize(arena);
    let mut target = f.clone();
    target.normalize(arena);
    acc == target
        || zpoly::scalar_multiple(&acc, &target, big)
            .map(|c| c.is_one(big))
            .unwrap_or(false)
}

use zym_core::sort::ZymSort;
