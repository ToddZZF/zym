//! Resultants, discriminants and the Collins / Brown–Traub subresultant PRS.
//!
//! Everything is exact. The polynomial ring is `Z[x_1, ..., x_n]` (the
//! coefficients are `Coeff8` values backed by the arena), and the variable
//! `var` is the "main" variable of the resultant. The remaining variables are
//! the coefficient ring.
//!
//! The resultant recursion is the classical Euclidean one:
//!
//! ```text
//! res(a, b) = (-1)^(m n) lc(b)^(m - deg R) res(b, R),  R = a mod b,
//! ```
//!
//! rewritten with pseudo-remainders so that every division stays exact in the
//! coefficient ring. `subresultants` implements the Brown–Traub sequence from
//! the standard literature (Collins 1967; Brown–Traub 1971); the sequence's
//! last non-zero element is the resultant up to the conventional sign.
//!
//! Dense univariate pairs go through the Lazard–Ducos adjacent-degree chain,
//! which needs no content GCDs, with a stack-only `i128` kernel (literal zero
//! heap allocation) in front of it; bivariate pairs are interpolated from a
//! single 30/31-bit modular image whenever the certified coefficient bound
//! allows it. Both fast paths fall back to the exact general implementations
//! below: the primitive pseudo-remainder PRS and the exact integer
//! evaluation/interpolation of the resultant in `y`.

use malachite_nz::integer::Integer;
use smallvec::SmallVec;
use zym_core::{Arena, BigArena, Coeff8};

use crate::ctx::MPolyCtx;
use crate::mpoly::{add_polys, MPoly};
use crate::mul::mul_johnson;

// ----------------------------------------------------------------------
// Context helpers
// ----------------------------------------------------------------------

/// Widest guarded field width: every intermediate repacks into this context.
fn work_ctx(p: &MPoly) -> MPolyCtx {
    p.ctx.with_ord_bits(64)
}

fn norm(p: MPoly, ctx: &MPolyCtx) -> MPoly {
    if p.ctx == *ctx {
        p
    } else {
        p.repack_to_fit(ctx)
            .expect("resultant intermediates fit the 64-bit work context")
    }
}

fn neg(p: &MPoly, arena: &Arena, ctx: &MPolyCtx) -> MPoly {
    let big: &BigArena = arena.big_for(p.ctx.region);
    let mut out = MPoly::with_capacity(ctx.clone(), p.len());
    for i in 0..p.len() {
        out.push_term(p.exps_of(i), p.coeffs[i].neg(big));
    }
    out
}

fn add(a: &MPoly, b: &MPoly, arena: &Arena, ctx: &MPolyCtx) -> MPoly {
    let a = if a.ctx == *ctx {
        a.clone()
    } else {
        norm(a.clone(), ctx)
    };
    let b = if b.ctx == *ctx {
        b.clone()
    } else {
        norm(b.clone(), ctx)
    };
    norm(add_polys(&a, &b, arena), ctx)
}

fn sub(a: &MPoly, b: &MPoly, arena: &Arena, ctx: &MPolyCtx) -> MPoly {
    add(a, &neg(b, arena, ctx), arena, ctx)
}

fn mul(a: &MPoly, b: &MPoly, arena: &Arena, ctx: &MPolyCtx) -> MPoly {
    let a = if a.ctx == *ctx {
        a.clone()
    } else {
        norm(a.clone(), ctx)
    };
    let b = if b.ctx == *ctx {
        b.clone()
    } else {
        norm(b.clone(), ctx)
    };
    norm(mul_johnson(&a, &b, arena), ctx)
}

fn mul_pow(a: &MPoly, k: u64, arena: &Arena, ctx: &MPolyCtx) -> MPoly {
    if k == 0 {
        return MPoly::one(ctx);
    }
    let mut acc = MPoly::one(ctx);
    let mut base = if a.ctx == *ctx {
        a.clone()
    } else {
        norm(a.clone(), ctx)
    };
    let mut e = k;
    while e > 0 {
        if e & 1 == 1 {
            acc = mul(&acc, &base, arena, ctx);
        }
        e >>= 1;
        if e > 0 {
            base = mul(&base, &base, arena, ctx);
        }
    }
    acc
}

fn exact_div(a: &MPoly, b: &MPoly, ctx: &MPolyCtx, big: &BigArena) -> MPoly {
    let a = if a.ctx == *ctx {
        a.clone()
    } else {
        norm(a.clone(), ctx)
    };
    let b = if b.ctx == *ctx {
        b.clone()
    } else {
        norm(b.clone(), ctx)
    };
    let q = a
        .divides(&b, big)
        .expect("subresultant scale factor divides exactly");
    norm(q, ctx)
}

/// Degree of `p` in `var`; `None` for the zero polynomial.
fn deg(p: &MPoly, var: usize) -> Option<u64> {
    if p.is_empty() {
        None
    } else {
        Some(p.max_per_var()[var])
    }
}

/// Dense coefficient vector in `var` (ascending), with `var` zeroed in the
/// coefficient polynomials. All entries share `ctx`.
fn coeffs_of(p: &MPoly, var: usize, ctx: &MPolyCtx) -> Vec<MPoly> {
    let Some(d) = deg(p, var) else {
        return Vec::new();
    };
    let mut out: Vec<MPoly> = (0..=d as usize).map(|_| MPoly::zero(ctx)).collect();
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let e = vars[var] as usize;
        vars[var] = 0;
        let monomial = ctx.pack(&vars);
        vars[var] = e as u64;
        out[e].push_term(&monomial, p.coeffs[i]);
    }
    out
}

/// Reconstructs `sum_i c_i var^i`.
fn from_coeffs(cs: &[MPoly], var: usize, ctx: &MPolyCtx, arena: &Arena) -> MPoly {
    let mut out = MPoly::zero(ctx);
    let mut vars = vec![0u64; ctx.nvars];
    for (i, c) in cs.iter().enumerate() {
        if c.is_empty() {
            continue;
        }
        for t in 0..c.len() {
            c.ctx.unpack(c.exps_of(t), &mut vars);
            vars[var] += i as u64;
            let monomial = ctx.pack(&vars);
            vars[var] -= i as u64;
            out.push_term(&monomial, c.coeffs[t]);
        }
    }
    out.normalize(arena);
    norm(out, ctx)
}

fn trim_vec(mut v: Vec<MPoly>) -> Vec<MPoly> {
    while v.last().map(|p| p.is_empty()).unwrap_or(false) {
        v.pop();
    }
    v
}

fn lc(p: &MPoly, var: usize, ctx: &MPolyCtx) -> MPoly {
    let cs = coeffs_of(p, var, ctx);
    cs.last().cloned().unwrap_or_else(|| MPoly::zero(ctx))
}

/// Pseudo-remainder `lc(b)^(deg a - deg b + 1) * a mod b`, exactly as defined
/// in the subresultant literature.
fn pseudo_rem_vec(a: &[MPoly], b: &[MPoly], arena: &Arena, ctx: &MPolyCtx) -> Vec<MPoly> {
    let na = a.len().saturating_sub(1);
    let nb = b.len().saturating_sub(1);
    if b.is_empty() || a.is_empty() {
        return Vec::new();
    }
    if na < nb {
        return trim_vec(a.to_vec());
    }
    let delta = na - nb;
    let lc_b = &b[nb];
    let mut r = trim_vec(a.to_vec());
    let mut mults = 0usize;
    while r.len().saturating_sub(1) >= nb && !r.is_empty() {
        let d = r.len() - 1;
        let shift = d - nb;
        let lead = r[d].clone();
        // r <- lc_b * r - lead * x^shift * b
        let mut next: Vec<MPoly> = r.iter().map(|c| mul(c, lc_b, arena, ctx)).collect();
        for (i, bi) in b.iter().enumerate() {
            let term = mul(&lead, bi, arena, ctx);
            next[i + shift] = sub(&next[i + shift], &term, arena, ctx);
        }
        r = trim_vec(next);
        mults += 1;
        if r.is_empty() {
            break;
        }
    }
    if !r.is_empty() && mults < delta + 1 {
        let extra = (delta + 1 - mults) as u64;
        let scale = mul_pow(lc_b, extra, arena, ctx);
        r = r.iter().map(|c| mul(c, &scale, arena, ctx)).collect();
    }
    r
}

// ----------------------------------------------------------------------
// Fast dense paths: local `Integer` arithmetic, no arena churn
//
// Univariate inputs use the Bareiss fraction-free determinant of the
// Sylvester matrix (equivalent to the subresultant PRS result, but with no
// polynomial coefficient ring and no `MPoly`/`mul_johnson` calls). Bivariate
// inputs are reduced by exact evaluation/interpolation at non-degenerate
// integer points, where every point costs one dense univariate resultant.
// The arena is only touched once, when the final result is materialised.
// ----------------------------------------------------------------------

fn zi(v: i128) -> Integer {
    Integer::from(v)
}

fn zzero() -> Integer {
    Integer::from(0u32)
}

fn zone() -> Integer {
    Integer::from(1u32)
}

fn ztrim_int(mut v: Vec<Integer>) -> Vec<Integer> {
    let zero = zzero();
    while v.last().map(|c| c == &zero).unwrap_or(false) {
        v.pop();
    }
    v
}

fn zderiv_int(a: &[Integer]) -> Vec<Integer> {
    if a.len() <= 1 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(a.len() - 1);
    for (i, c) in a.iter().enumerate().skip(1) {
        out.push(c * zi(i as i128));
    }
    ztrim_int(out)
}

fn zpow_int(base: &Integer, mut e: u32) -> Integer {
    let mut acc = zone();
    let mut b = base.clone();
    while e > 0 {
        if e & 1 == 1 {
            acc = acc * &b;
        }
        e >>= 1;
        if e > 0 {
            b = &b * &b;
        }
    }
    acc
}

fn zdiv_exact_scalar(a: &Integer, b: &Integer) -> Option<Integer> {
    if b == &zzero() {
        return None;
    }
    if &(a % b) == &zzero() {
        Some(a / b)
    } else {
        None
    }
}

/// Fraction-free (Bareiss) determinant over Z.
#[cfg(test)]
fn det_bareiss(mut a: Vec<Vec<Integer>>) -> Integer {
    let n = a.len();
    if n == 0 {
        return zone();
    }
    let mut sign = 1i8;
    let mut prev = zone();
    for k in 0..n.saturating_sub(1) {
        if a[k][k] == zzero() {
            let mut swap = None;
            for (i, row) in a.iter().enumerate().skip(k + 1) {
                if row[k] != zzero() {
                    swap = Some(i);
                    break;
                }
            }
            match swap {
                Some(i) => {
                    a.swap(k, i);
                    sign = -sign;
                }
                None => return zzero(),
            }
        }
        let pivot = a[k][k].clone();
        for i in (k + 1)..n {
            let aik = a[i][k].clone();
            for j in (k + 1)..n {
                let num = &a[i][j] * &pivot - &aik * &a[k][j];
                a[i][j] = if k == 0 {
                    num
                } else {
                    zdiv_exact_scalar(&num, &prev).expect("Bareiss division is exact")
                };
            }
        }
        prev = pivot;
    }
    let det = a[n - 1][n - 1].clone();
    if sign < 0 {
        -det
    } else {
        det
    }
}

/// Reference implementation: Bareiss determinant of the Sylvester matrix.
#[cfg(test)]
fn zresultant_det(f: &[Integer], g: &[Integer]) -> Integer {
    let f = ztrim_int(f.to_vec());
    let g = ztrim_int(g.to_vec());
    if f.is_empty() || g.is_empty() {
        return zzero();
    }
    let m = f.len() - 1;
    let n = g.len() - 1;
    if n == 0 {
        return zpow_int(&g[0], m as u32);
    }
    if m == 0 {
        return zpow_int(&f[0], n as u32);
    }
    let size = m + n;
    let mut mat = vec![vec![zzero(); size]; size];
    for i in 0..n {
        for k in 0..=m {
            mat[i][i + k] = f[m - k].clone();
        }
    }
    for j in 0..m {
        for k in 0..=n {
            mat[n + j][j + k] = g[n - k].clone();
        }
    }
    det_bareiss(mat)
}

/// Pseudo-remainder together with the number of reduction steps performed
/// (the exponent `t` in `r = lc(b)^t a - q b`).
fn zpseudo_rem_count(a: &[Integer], b: &[Integer]) -> (Vec<Integer>, usize) {
    let a = ztrim_int(a.to_vec());
    if b.is_empty() || a.is_empty() {
        return (Vec::new(), 0);
    }
    let nb = b.len() - 1;
    let lb = b[nb].clone();
    let na = a.len() - 1;
    if na < nb {
        return (a, 0);
    }
    let delta = na - nb;
    let mut r = a;
    let mut mults = 0usize;
    while r.len() > nb {
        let dr = r.len() - 1;
        let lr = r[dr].clone();
        let shift = dr - nb;
        let mut nr = vec![zzero(); r.len()];
        for (i, c) in r.iter().enumerate() {
            nr[i] = c * &lb;
        }
        for (i, c) in b.iter().enumerate() {
            nr[i + shift] = &nr[i + shift] - &(&lr * c);
        }
        r = ztrim_int(nr);
        mults += 1;
        if r.is_empty() {
            break;
        }
    }
    if !r.is_empty() && mults < delta + 1 {
        let scale = zpow_int(&lb, (delta + 1 - mults) as u32);
        r = r.iter().map(|c| c * &scale).collect();
    }
    // After the padding scale the pseudo-remainder is exactly
    // `lc(b)^(deg a - deg b + 1) * a mod b`, so the resultant recursion must
    // use that exponent regardless of how many reduction steps ran.
    (r, delta + 1)
}

fn zcontent_int(a: &[Integer]) -> Integer {
    use malachite_base::num::arithmetic::traits::{Gcd, UnsignedAbs};
    let mut acc: Option<malachite_nz::natural::Natural> = None;
    for c in a {
        let ac = c.clone().unsigned_abs();
        acc = Some(match acc {
            None => ac,
            Some(g) => g.gcd(&ac),
        });
    }
    match acc {
        Some(g) => Integer::from(g),
        None => zone(),
    }
}

/// Resultant of dense integer polynomials (ascending coefficients) via a
/// primitive pseudo-remainder recursion (the scalar form of the subresultant
/// PRS). Every intermediate lives on the stack as a `Vec<Integer>`; content
/// removal after each pseudo-remainder keeps the coefficients small.
///
/// This is the general fallback: the Lazard–Ducos chain below handles the
/// common adjacent-degree case without any content GCD, but a degree gap makes
/// its normalisation constants non-trivial, so those inputs stay here.
fn zresultant_primitive(f: &[Integer], g: &[Integer]) -> Integer {
    let f = ztrim_int(f.to_vec());
    let g = ztrim_int(g.to_vec());
    if f.is_empty() || g.is_empty() {
        return zzero();
    }
    let m = f.len() - 1;
    let n = g.len() - 1;
    if n == 0 {
        return zpow_int(&g[0], m as u32);
    }
    if m == 0 {
        return zpow_int(&f[0], n as u32);
    }
    if m < n {
        let inner = zresultant_primitive(&g, &f);
        return if (m * n) % 2 == 1 { -inner } else { inner };
    }
    let (rem, steps) = zpseudo_rem_count(&f, &g);
    if rem.is_empty() {
        return zzero();
    }
    let content = zcontent_int(&rem);
    let rem0: Vec<Integer> = if content > zone() {
        rem.iter().map(|x| x / &content).collect()
    } else {
        rem
    };
    let r = rem0.len() - 1;
    let inner = zresultant_primitive(&g, &rem0);
    let lc_g = g[n].clone();
    // prem = lc_g^steps f mod g. With `r = deg(prem)`:
    //   res(f, g) = (-1)^(mn) lc_g^(m - r - steps n) res(g, prem),
    // and dividing the remainder by its (positive) content scales the inner
    // resultant by content^deg(g).
    let p = m as i64 - r as i64 - steps as i64 * n as i64;
    let mut out = inner * zpow_int(&content, n as u32);
    if p >= 0 {
        out = out * zpow_int(&lc_g, p as u32);
    } else {
        let d = zpow_int(&lc_g, (-p) as u32);
        out = zdiv_exact_scalar(&out, &d).expect("resultant scale division is exact");
    }
    if (m * n) % 2 == 1 {
        -out
    } else {
        out
    }
}

// ----------------------------------------------------------------------
// Lazard–Ducos adjacent-degree subresultant chain
//
// The subresultant PRS normalises the pseudo-remainder by the constant
// `beta_i`, so no content GCD is needed. What is left is coefficient growth
// from the `lc(b)^(delta + 1)` scaling of the pseudo-remainder. For adjacent
// degrees (`delta = 1`) the subresultant constants collapse to `beta_1 = 1`
// and `beta_i = lc(S_{i-1})^2` (the `psi_i = -lc(S_{i-1})` recurrence, whose
// powers are all exponent one), and the scaling factor of step `i` is exactly
// consumed by `beta_i`, so every element after the first is a *subresultant*:
// the last non-zero element of the chain is the resultant up to the sign
// convention of the chain.
//
// The chain therefore performs one pseudo-remainder (no division at all) and
// then one pseudo-remainder plus one exact scalar division per degree step.
// When the degree drops by more than one (`delta > 1` at the start or a gap in
// the remainder), the powers in `beta_i`/`psi_i` no longer telescope and the
// caller falls back to `zresultant_primitive`.
// ----------------------------------------------------------------------

/// Adjacent-degree subresultant chain of `a`, `b` with `deg a > deg b >= 1`.
///
/// Returns `None` when the chain is not regular (a degree gap), i.e. when the
/// subresultant normalisation is more involved than the adjacent case.
fn zresultant_chain(a: &[Integer], b: &[Integer]) -> Option<Integer> {
    let mut prev = a.to_vec();
    let mut cur = b.to_vec();
    let mut first = true;
    loop {
        let Some(pdeg) = prev.len().checked_sub(1) else {
            return Some(zzero());
        };
        let Some(cdeg) = cur.len().checked_sub(1) else {
            return Some(zzero());
        };
        if cdeg == 0 {
            // res(prev, constant) = constant^deg(prev).
            return Some(zpow_int(&cur[0], pdeg as u32));
        }
        // Only adjacent drops keep the chain normalisation exponent-free.
        if pdeg != cdeg + 1 {
            return None;
        }
        let gamma_prev = prev[pdeg].clone();
        // beta_1 = (-1)^(delta + 1) = 1 for delta = 1; afterwards psi_i is
        // -gamma_{i-1}, so beta_i = -gamma_{i-1} psi_i = gamma_{i-1}^2.
        let beta = if first {
            None
        } else {
            Some(&gamma_prev * &gamma_prev)
        };
        let (rem, _) = zpseudo_rem_count(&prev, &cur);
        if rem.is_empty() {
            return Some(zzero());
        }
        if rem.len() != cdeg {
            // The pseudo-remainder skipped a degree. `zpseudo_rem_count` also
            // padded it with `lc^extra` in that case, so both the normalisation
            // and the scaling are out of the adjacent regime.
            return None;
        }
        let next: Vec<Integer> = if beta.is_none() {
            rem
        } else {
            let beta = beta.expect("checked above");
            let mut ok = true;
            let out: Vec<Integer> = rem
                .iter()
                .map(|c| match zdiv_exact_scalar(c, &beta) {
                    Some(q) => q,
                    None => {
                        ok = false;
                        c.clone()
                    }
                })
                .collect();
            if !ok {
                return None;
            }
            out
        };
        prev = cur;
        cur = next;
        first = false;
    }
}

/// Resultant of dense integer polynomials (ascending coefficients).
///
/// Uses the Lazard–Ducos adjacent-degree chain when the degree sequence is
/// regular and the primitive pseudo-remainder recursion otherwise.
fn zresultant_univariate(f: &[Integer], g: &[Integer]) -> Integer {
    let f = ztrim_int(f.to_vec());
    let g = ztrim_int(g.to_vec());
    if f.is_empty() || g.is_empty() {
        return zzero();
    }
    let m = f.len() - 1;
    let n = g.len() - 1;
    if n == 0 {
        return zpow_int(&g[0], m as u32);
    }
    if m == 0 {
        return zpow_int(&f[0], n as u32);
    }
    let (f, g, sign) = if m < n {
        let s = if (m * n) % 2 == 1 { -1 } else { 1 };
        (g, f, s)
    } else {
        (f, g, 1)
    };
    let m = f.len() - 1;
    if m == g.len() - 1 {
        // Equal degrees: `C = alpha g - lc(g) f` drops a degree. With
        // alpha = lc(f), res(f, alpha g) = alpha^m res(f, g), and reducing
        // alpha g modulo f scales by lc(f)^(m - deg C), so
        //   res(f, g) = res(f, C) / alpha^deg(C).
        // Taking the equal-degree case through the unequal-degree chain keeps
        // the chain normalisation exponent-free.
        use malachite_base::num::arithmetic::traits::Pow;
        let alpha = f[m].clone();
        let h = g[m].clone();
        let c: Vec<Integer> = (0..=m).map(|j| &g[j] * &alpha - &f[j] * &h).collect();
        let c = ztrim_int(c);
        if c.is_empty() {
            return zzero();
        }
        let Some(inner) = zresultant_chain(&f, &c) else {
            return zresultant_primitive(&f, &g) * Integer::from(sign);
        };
        let dc = c.len() - 1;
        let out = if dc == 0 {
            inner
        } else {
            let scale = alpha.pow(dc as u64);
            match zdiv_exact_scalar(&inner, &scale) {
                Some(q) => q,
                None => return zresultant_primitive(&f, &g) * Integer::from(sign),
            }
        };
        return if sign < 0 { -out } else { out };
    }
    let out = match zresultant_chain(&f, &g) {
        Some(r) => r,
        None => zresultant_primitive(&f, &g),
    };
    if sign < 0 {
        -out
    } else {
        out
    }
}

fn coeff_from_integer(v: Integer, big: &BigArena) -> Coeff8 {
    if let Ok(i) = i128::try_from(&v) {
        return Coeff8::from_i128(i, big);
    }
    match zym_core::BigVal::from_parts(v, zone()) {
        Some(b) => Coeff8::demote(b, big),
        None => Coeff8::ZERO,
    }
}

/// Dense integer coefficients in `var`, or `None` when other variables or
/// non-integral coefficients occur.
fn dense_univar_int(p: &MPoly, var: usize, big: &BigArena) -> Option<Vec<Integer>> {
    if p.is_empty() {
        return None;
    }
    let mut out: Vec<Integer> = Vec::new();
    let mut vars = vec![0u64; p.ctx.nvars];
    let one = zone();
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for (j, &e) in vars.iter().enumerate() {
            if j != var && e != 0 {
                return None;
            }
        }
        let v = p.coeffs[i].to_bigval(big);
        if v.den != one {
            return None;
        }
        let e = vars[var] as usize;
        if out.len() <= e {
            out.resize(e + 1, zzero());
        }
        out[e] = out[e].clone() + v.num;
    }
    Some(ztrim_int(out))
}

// ----------------------------------------------------------------------
// Stack-only i128 kernel
//
// Degrees up to 16 in the fast paths above run entirely in `i128` with
// `SmallVec` buffers, so a deg-6/deg-8 resultant or discriminant performs no
// heap allocation at all. Any overflow, degree gap or oversized input reports
// back to the caller, which repeats the computation with `Integer`.
// ----------------------------------------------------------------------

/// Largest dense length the stack-only kernel accepts: every buffer stays
/// inline in its `SmallVec`, so no heap allocation can occur.
const SMALL_MAX_LEN: usize = 17;

type SmallPoly = SmallVec<[i128; SMALL_MAX_LEN]>;

/// Result of the stack-only kernel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SmallResult {
    /// The exact value.
    Value(i128),
    /// The adjacent-degree chain saw a degree gap; the arbitrary-precision
    /// path (which handles the general normalisation) must be used.
    Gap,
    /// An `i128` operation overflowed; the arbitrary-precision path must be
    /// used.
    Overflow,
}

#[inline]
fn small_mul(a: i128, b: i128) -> Option<i128> {
    a.checked_mul(b)
}

fn small_trim(v: &mut SmallPoly) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

/// `base^e` in `i128`, reporting overflow.
fn small_pow(base: i128, mut e: u32) -> SmallResult {
    let mut acc: i128 = 1;
    let mut b = base;
    while e > 0 {
        if e & 1 == 1 {
            match small_mul(acc, b) {
                Some(v) => acc = v,
                None => return SmallResult::Overflow,
            }
        }
        e >>= 1;
        if e > 0 {
            match small_mul(b, b) {
                Some(v) => b = v,
                None => return SmallResult::Overflow,
            }
        }
    }
    SmallResult::Value(acc)
}

/// Pseudo-remainder `lc(b)^(deg a - deg b + 1) * a mod b` in `i128`.
fn small_pseudo_rem(a: &[i128], b: &[i128]) -> Option<SmallPoly> {
    let nb = b.len().checked_sub(1)?;
    if a.is_empty() {
        return Some(SmallPoly::new());
    }
    let na = a.len() - 1;
    if na < nb {
        return Some(a.iter().copied().collect());
    }
    let delta = na - nb;
    let h = b[nb];
    let mut r: SmallPoly = a.iter().copied().collect();
    let mut mults = 0usize;
    while r.len() > nb && !r.is_empty() {
        let dr = r.len() - 1;
        let lr = r[dr];
        let shift = dr - nb;
        // In-place pseudo-reduction: `r_i <- r_i * h - lr * b_{i-shift}` reads
        // only its own slot, so no per-row buffer (and no copy) is needed.
        let old_len = r.len();
        r.resize(old_len + shift, 0);
        for (i, slot) in r.iter_mut().enumerate() {
            let lhs = small_mul(*slot, h)?;
            let rhs = if i >= shift && i - shift < b.len() {
                small_mul(lr, b[i - shift])?
            } else {
                0
            };
            *slot = lhs.checked_sub(rhs)?;
        }
        small_trim(&mut r);
        mults += 1;
        if r.is_empty() {
            break;
        }
    }
    if !r.is_empty() && mults < delta + 1 {
        let extra = (delta + 1 - mults) as u32;
        let scale = match small_pow(h, extra) {
            SmallResult::Value(v) => v,
            _ => return None,
        };
        for c in r.iter_mut() {
            *c = small_mul(*c, scale)?;
        }
    }
    Some(r)
}

/// Adjacent-degree subresultant chain in `i128`; mirrors `zresultant_chain`.
fn small_resultant_chain(a: &[i128], b: &[i128]) -> SmallResult {
    let mut prev: SmallPoly = a.iter().copied().collect();
    let mut cur: SmallPoly = b.iter().copied().collect();
    let mut first = true;
    loop {
        if prev.is_empty() || cur.is_empty() {
            return SmallResult::Value(0);
        }
        let pdeg = prev.len() - 1;
        let cdeg = cur.len() - 1;
        if cdeg == 0 {
            return small_pow(cur[0], pdeg as u32);
        }
        if pdeg != cdeg + 1 {
            return SmallResult::Gap;
        }
        let gamma_prev = prev[pdeg];
        let beta = if first {
            1
        } else {
            match small_mul(gamma_prev, gamma_prev) {
                Some(v) => v,
                None => return SmallResult::Overflow,
            }
        };
        let rem = match small_pseudo_rem(&prev, &cur) {
            Some(r) => r,
            None => return SmallResult::Overflow,
        };
        if rem.is_empty() {
            return SmallResult::Value(0);
        }
        if rem.len() != cdeg {
            return SmallResult::Gap;
        }
        let next: SmallPoly = if beta == 1 {
            rem
        } else {
            // One `i128` division per coefficient: the quotient times `beta`
            // proves exactness, avoiding a second (remainder) division.
            let mut out: SmallPoly = SmallVec::with_capacity(rem.len());
            for &c in rem.iter() {
                let q = c / beta;
                if q.wrapping_mul(beta) != c {
                    return SmallResult::Gap;
                }
                out.push(q);
            }
            out
        };
        prev = cur;
        cur = next;
        first = false;
    }
}

/// Resultant of dense `i128` polynomials; mirrors `zresultant_univariate`.
fn small_resultant(f: &[i128], g: &[i128]) -> SmallResult {
    let mut fv: SmallPoly = f.iter().copied().collect();
    let mut gv: SmallPoly = g.iter().copied().collect();
    small_trim(&mut fv);
    small_trim(&mut gv);
    if fv.is_empty() || gv.is_empty() {
        return SmallResult::Value(0);
    }
    let m = fv.len() - 1;
    let n = gv.len() - 1;
    if n == 0 {
        return small_pow(gv[0], m as u32);
    }
    if m == 0 {
        return small_pow(fv[0], n as u32);
    }
    let mut flip = false;
    if m < n {
        // res(f, g) = (-1)^(m n) res(g, f).
        std::mem::swap(&mut fv, &mut gv);
        flip = (m * n) % 2 == 1;
    }
    let out = match small_resultant_ordered(&fv, &gv) {
        SmallResult::Value(v) => v,
        other => return other,
    };
    match out.checked_neg() {
        Some(neg) if flip => SmallResult::Value(neg),
        Some(_) => SmallResult::Value(out),
        None => SmallResult::Overflow,
    }
}

/// `res(f, g)` for `deg f >= deg g`, i.e. without the argument-order sign.
fn small_resultant_ordered(fv: &[i128], gv: &[i128]) -> SmallResult {
    let m = fv.len() - 1;
    if m == gv.len() - 1 {
        // Equal degrees: reduce `lc(f) g` modulo `f`, then undo the scaling.
        let alpha = fv[m];
        let h = gv[m];
        let mut c: SmallPoly = SmallVec::new();
        for j in 0..=m {
            let lhs = match small_mul(gv[j], alpha) {
                Some(v) => v,
                None => return SmallResult::Overflow,
            };
            let rhs = match small_mul(fv[j], h) {
                Some(v) => v,
                None => return SmallResult::Overflow,
            };
            c.push(match lhs.checked_sub(rhs) {
                Some(v) => v,
                None => return SmallResult::Overflow,
            });
        }
        small_trim(&mut c);
        if c.is_empty() {
            return SmallResult::Value(0);
        }
        let dc = c.len() - 1;
        let inner = match small_resultant_chain(fv, &c) {
            SmallResult::Value(v) => v,
            other => return other,
        };
        if dc == 0 {
            return SmallResult::Value(inner);
        }
        let scale = match small_pow(alpha, dc as u32) {
            SmallResult::Value(v) => v,
            other => return other,
        };
        if scale == 0 || inner % scale != 0 {
            return SmallResult::Gap;
        }
        return SmallResult::Value(inner / scale);
    }
    small_resultant_chain(fv, gv)
}

/// Discriminant `(-1)^(n(n-1)/2) res(f, f') / lc(f)` in `i128`.
fn small_discriminant(f: &[i128]) -> SmallResult {
    if f.len() < 2 {
        return SmallResult::Value(0);
    }
    let n = f.len() - 1;
    let mut d: SmallPoly = SmallVec::new();
    for (i, &c) in f.iter().enumerate().skip(1) {
        let m = match small_mul(c, i as i128) {
            Some(v) => v,
            None => return SmallResult::Overflow,
        };
        d.push(m);
    }
    small_trim(&mut d);
    let res = match small_resultant(f, &d) {
        SmallResult::Value(v) => v,
        other => return other,
    };
    let lead = f[n];
    if lead == 0 || res % lead != 0 {
        return SmallResult::Gap;
    }
    let q = res / lead;
    SmallResult::Value(if (n * (n - 1) / 2) % 2 == 1 { -q } else { q })
}

/// Dense `i128` coefficients in `var`, or `None` when the polynomial has other
/// variables, non-inline coefficients, or exceeds the stack-only capacity.
fn dense_univar_small(p: &MPoly, var: usize) -> Option<SmallPoly> {
    if p.is_empty() || p.ctx.nvars > 8 {
        return None;
    }
    let mut out: SmallPoly = SmallVec::new();
    let mut vars: SmallVec<[u64; 8]> = SmallVec::new();
    vars.resize(p.ctx.nvars, 0);
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for (j, &e) in vars.iter().enumerate() {
            if j != var && e != 0 {
                return None;
            }
        }
        let c = p.coeffs[i].as_small_int()? as i128;
        let e = vars[var] as usize;
        if e >= SMALL_MAX_LEN {
            return None;
        }
        if out.len() <= e {
            out.resize(e + 1, 0);
        }
        out[e] = out[e].checked_add(c)?;
    }
    small_trim(&mut out);
    Some(out)
}

/// Dense bivariate coefficients: `rows[e_var][e_other]`, for a two-variable
/// polynomial with integral coefficients.
fn dense_bivariate_int(
    p: &MPoly,
    var: usize,
    big: &BigArena,
) -> Option<(usize, Vec<Vec<Integer>>)> {
    if p.is_empty() || p.ctx.nvars != 2 || var >= 2 {
        return None;
    }
    let other = 1 - var;
    let one = zone();
    let mut rows: Vec<Vec<Integer>> = Vec::new();
    let mut vars = [0u64; 2];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let v = p.coeffs[i].to_bigval(big);
        if v.den != one {
            return None;
        }
        let e = vars[var] as usize;
        let eo = vars[other] as usize;
        if rows.len() <= e {
            rows.resize(e + 1, Vec::new());
        }
        if rows[e].len() <= eo {
            rows[e].resize(eo + 1, zzero());
        }
        rows[e][eo] = rows[e][eo].clone() + v.num;
    }
    while rows.last().map(|r| r.is_empty()).unwrap_or(false) {
        rows.pop();
    }
    for r in rows.iter_mut() {
        while r.last().map(|c| c == &zzero()).unwrap_or(false) {
            r.pop();
        }
    }
    Some((other, rows))
}

fn poly_eval_int(c: &[Integer], y: &Integer) -> Integer {
    let mut acc = zzero();
    for v in c.iter().rev() {
        acc = acc * y + v;
    }
    acc
}

fn zresultant_bivariate(f: &[Vec<Integer>], g: &[Vec<Integer>]) -> Vec<Integer> {
    let m = f.len() - 1;
    let n = g.len() - 1;
    let deg_y_f = f.iter().map(|c| c.len()).max().unwrap_or(1) - 1;
    let deg_y_g = g.iter().map(|c| c.len()).max().unwrap_or(1) - 1;
    let bound = m * deg_y_g + n * deg_y_f;
    let lc_f = &f[m];
    let lc_g = &g[n];
    // Resultant degrees are bounded by `bound`; pick `bound + 1` consecutive
    // integer points where neither leading coefficient vanishes so that the
    // evaluated polynomials keep their formal degrees.
    let width = bound + 1;
    let mut start = 0i64;
    'search: for s in 0..(4 * width as i64 + 16) {
        for t in 0..width {
            let y = zi((s + t as i64) as i128);
            if poly_eval_int(lc_f, &y) == zzero() || poly_eval_int(lc_g, &y) == zzero() {
                continue 'search;
            }
        }
        start = s;
        break;
    }
    let mut values = Vec::with_capacity(width);
    for t in 0..width {
        let y = zi((start + t as i64) as i128);
        let fe: Vec<Integer> = f.iter().map(|c| poly_eval_int(c, &y)).collect();
        let ge: Vec<Integer> = g.iter().map(|c| poly_eval_int(c, &y)).collect();
        values.push(zresultant_univariate(&fe, &ge));
    }
    interpolate_newton(&values, start)
}

/// Newton interpolation of `values[i] = P(start + i)`, returned as ascending
/// monomial coefficients. Exact over the integers.
fn interpolate_newton(values: &[Integer], start: i64) -> Vec<Integer> {
    let width = values.len();
    if width == 0 {
        return Vec::new();
    }
    // Forward differences: P(start + t) = sum_k diff[k] * C(t, k).
    let mut diff = Vec::with_capacity(width);
    let mut table = values.to_vec();
    for _ in 0..width {
        diff.push(table[0].clone());
        for i in 0..(table.len() - 1) {
            table[i] = &table[i + 1] - &table[i];
        }
        table.pop();
    }
    // Convert the binomial basis at `start` to monomials in `y` using the
    // falling factorials (y - start)(y - start - 1)... .
    let mut acc = vec![zzero()];
    let mut falling = vec![zone()];
    let mut factorial = zone();
    for (k, d) in diff.iter().enumerate() {
        if k > 0 {
            factorial = factorial * zi(k as i128);
        }
        // diff[k] = k! * (coefficient of the falling factorial), so converting
        // the binomial basis to falling factorials divides by k!.
        let coeff = d / &factorial;
        if falling.len() > acc.len() {
            acc.resize(falling.len(), zzero());
        }
        for (i, c) in falling.iter().enumerate() {
            acc[i] = &acc[i] + &(&coeff * c);
        }
        // falling *= (y - (start + k))
        let shift = zi((start + k as i64) as i128);
        let mut next = vec![zzero(); falling.len() + 1];
        for (i, c) in falling.iter().enumerate() {
            next[i] = &next[i] - &(c * &shift);
            next[i + 1] = &next[i + 1] + c;
        }
        falling = next;
    }
    ztrim_int(acc)
}

fn mpoly_from_ycoeffs(
    coeffs: &[Integer],
    var: usize,
    other: usize,
    ctx: &MPolyCtx,
    arena: &Arena,
) -> MPoly {
    let mut out = MPoly::zero(ctx);
    let mut vars = vec![0u64; ctx.nvars];
    for (j, c) in coeffs.iter().enumerate() {
        if *c == zzero() {
            continue;
        }
        vars[var] = 0;
        vars[other] = j as u64;
        let exp = ctx.pack(&vars);
        out.push_term(
            &exp,
            coeff_from_integer(c.clone(), &arena.big_for(ctx.region)),
        );
    }
    out.normalize(arena);
    out
}

// ----------------------------------------------------------------------
// Modular bivariate resultant
//
// The exact interpolation path evaluates the resultant at one integer point
// per coefficient bound, `bound + 1` points in the worst case. Almost all of
// that width is waste: the resultant's degree in `y` is bounded by the
// maximum `y`-degree of a perfect matching of the Sylvester matrix, which for
// the benchmark pair is 25 instead of 40. Every image is then cheap: `u64`
// Ducos in `F_p` and Newton interpolation with batched inversions.
//
// The lift is a local symmetric Garner CRT. `p^2 < 2^63` keeps every product
// of residues in a `u64`; the number of primes follows the certified
// coefficient bound `2 * ||f||_1^deg_x(g) * ||g||_1^deg_x(f)`.
// ----------------------------------------------------------------------

/// Primes just above `2^30`: `p^2 < 2^63` (so `u64` products are safe) and
/// `p > 2^30` (so one image covers any coefficient bound below `2^30`).
const S3_PRIMES: [u64; 8] = [
    1_610_612_831,
    1_610_612_807,
    1_610_612_803,
    1_610_612_771,
    1_610_612_747,
    1_610_612_741,
    1_073_741_953,
    1_073_741_939,
];

#[inline]
fn fp_mul(a: u64, b: u64, p: u64) -> u64 {
    // Every prime is < 2^31, so a*b < 2^62 and the product cannot overflow.
    (a * b) % p
}

#[inline]
fn fp_add(a: u64, b: u64, p: u64) -> u64 {
    let s = a + b;
    if s >= p {
        s - p
    } else {
        s
    }
}

#[inline]
fn fp_sub(a: u64, b: u64, p: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        a + p - b
    }
}

fn fp_pow(mut base: u64, mut e: u64, p: u64) -> u64 {
    let mut acc = 1u64;
    base %= p;
    while e > 0 {
        if e & 1 == 1 {
            acc = fp_mul(acc, base, p);
        }
        e >>= 1;
        if e > 0 {
            base = fp_mul(base, base, p);
        }
    }
    acc
}

/// Inverse in `F_p` by the extended Euclidean algorithm (one `i128` division
/// per step, no exponentiation).
fn fp_inv(a: u64, p: u64) -> u64 {
    let (mut t, mut newt) = (0i128, 1i128);
    let (mut r, mut newr) = (p as i128, (a % p) as i128);
    while newr != 0 {
        let q = r / newr;
        let t2 = t - q * newt;
        t = newt;
        newt = t2;
        let r2 = r - q * newr;
        r = newr;
        newr = r2;
    }
    if r != 1 {
        // Only reachable for a non-invertible residue; the caller treats the
        // image as unlucky.
        return 0;
    }
    let p = p as i128;
    let t = t % p;
    (if t < 0 { t + p } else { t }) as u64
}

/// Resultant of dense `F_p` polynomials (ascending coefficients).
///
/// Over a field the content of a remainder is a unit, so the pseudo-remainder
/// recursion collapses to the Euclidean one with a single scalar power:
/// with `R = a mod b` of degree `r`,
///   `res(a, b) = (-1)^(m n) lc(b)^(m - r) res(b, R)`.
fn fp_resultant(f: &[u64], g: &[u64], p: u64) -> u64 {
    let mut f: Vec<u64> = {
        let mut v = f.to_vec();
        while v.last() == Some(&0) {
            v.pop();
        }
        v
    };
    let mut g: Vec<u64> = {
        let mut v = g.to_vec();
        while v.last() == Some(&0) {
            v.pop();
        }
        v
    };
    let mut acc = 1u64;
    let mut flip = false;
    loop {
        if f.is_empty() || g.is_empty() {
            return 0;
        }
        let m = f.len() - 1;
        let n = g.len() - 1;
        if n == 0 {
            acc = fp_mul(acc, fp_pow(g[0], m as u64, p), p);
            return if flip { fp_sub(0, acc, p) } else { acc };
        }
        if m == 0 {
            acc = fp_mul(acc, fp_pow(f[0], n as u64, p), p);
            return if flip { fp_sub(0, acc, p) } else { acc };
        }
        if m < n {
            std::mem::swap(&mut f, &mut g);
            if (m * n) % 2 == 1 {
                flip = !flip;
            }
            continue;
        }
        // R = f mod g over F_p; the leading term cancels exactly.
        let inv_lc = fp_inv(g[n], p);
        if inv_lc == 0 {
            return 0;
        }
        let mut r = f;
        while r.len() > n && !r.is_empty() {
            let before = r.len();
            let shift = before - 1 - n;
            let factor = fp_mul(r[before - 1], inv_lc, p);
            for i in 0..g.len() {
                r[i + shift] = fp_sub(r[i + shift], fp_mul(factor, g[i], p), p);
            }
            // The top coefficient is now `lc(r) - factor*lc(g) = 0`.
            while r.last() == Some(&0) {
                r.pop();
            }
            if r.len() >= before {
                // Defensive: a non-cancelling leading term would loop forever.
                return 0;
            }
        }
        if r.is_empty() {
            return 0;
        }
        let rr = r.len() - 1;
        acc = fp_mul(acc, fp_pow(g[n], (m - rr) as u64, p), p);
        if (m * n) % 2 == 1 {
            flip = !flip;
        }
        f = g;
        g = r;
    }
}

fn fp_eval(c: &[u64], y: u64, p: u64) -> u64 {
    let mut acc = 0u64;
    for &v in c.iter().rev() {
        acc = fp_add(fp_mul(acc, y, p), v, p);
    }
    acc
}

/// Newton interpolation of `values[i] = R(start + i)` over `F_p`, returned as
/// ascending monomial coefficients. `1/k!` is obtained by one batched
/// inversion of the factorial prefix products.
fn fp_interpolate(values: &[u64], start: u64, p: u64) -> Vec<u64> {
    let width = values.len();
    if width == 0 {
        return Vec::new();
    }
    let mut diff = Vec::with_capacity(width);
    let mut table = values.to_vec();
    for _ in 0..width {
        diff.push(table[0]);
        for i in 0..table.len() - 1 {
            table[i] = fp_sub(table[i + 1], table[i], p);
        }
        table.pop();
    }
    let mut fact = Vec::with_capacity(width);
    let mut f = 1u64;
    for k in 0..width {
        if k > 0 {
            f = fp_mul(f, k as u64, p);
        }
        fact.push(f);
    }
    let mut prefix = Vec::with_capacity(width);
    let mut acc = 1u64;
    for &fc in fact.iter() {
        prefix.push(acc);
        acc = fp_mul(acc, fc, p);
    }
    let mut inv = vec![0u64; width];
    let mut inv_acc = if acc == 0 { 0 } else { fp_inv(acc, p) };
    for k in (0..width).rev() {
        inv[k] = fp_mul(inv_acc, prefix[k], p);
        inv_acc = fp_mul(inv_acc, fact[k], p);
    }
    // sum_k (diff[k] / k!) * z(z-1)...(z-k+1), z = y - start
    let mut poly = vec![0u64];
    let mut falling = vec![1u64];
    for k in 0..width {
        let c = fp_mul(diff[k], inv[k], p);
        if poly.len() < falling.len() {
            poly.resize(falling.len(), 0);
        }
        for (i, &fc) in falling.iter().enumerate() {
            poly[i] = fp_add(poly[i], fp_mul(c, fc, p), p);
        }
        if k + 1 < width {
            let mut next = vec![0u64; falling.len() + 1];
            for (i, &fc) in falling.iter().enumerate() {
                next[i] = fp_sub(next[i], fp_mul(fc, k as u64, p), p);
                next[i + 1] = fp_add(next[i + 1], fc, p);
            }
            falling = next;
        }
    }
    // Expand in y by Horner evaluation at the symbolic point (y - start).
    let mut out = vec![*poly.last().expect("non-empty")];
    for j in (0..poly.len() - 1).rev() {
        let mut next = vec![0u64; out.len() + 1];
        for (i, &c) in out.iter().enumerate() {
            next[i + 1] = fp_add(next[i + 1], c, p);
            next[i] = fp_sub(next[i], fp_mul(c, start, p), p);
        }
        next[0] = fp_add(next[0], poly[j], p);
        out = next;
    }
    out
}

/// `c mod p` as a `u64` residue.
fn int_mod_u64(c: &Integer, p: u64) -> u64 {
    if let Ok(v) = i128::try_from(c) {
        let m = v % (p as i128);
        return (if m < 0 { m + p as i128 } else { m }) as u64;
    }
    let pi = Integer::from(p);
    let r = c % &pi;
    let r = if r < zzero() { r + &pi } else { r };
    u64::try_from(&r).unwrap_or(0)
}

/// Upper bound on `deg_y res_x(f, g)`, from the Sylvester determinant: every
/// term of the expansion selects one entry per row and column, so the degree
/// is at most the maximum total `y`-degree of a perfect matching of the
/// Sylvester matrix (the Newton-polytope bound in the `y` direction).
///
/// `None` means every perfect matching runs through a structurally zero
/// entry, i.e. the resultant is identically zero.
///
/// With `m + n <= 12` a subset DP over the assignment is cheap; above that the
/// cheap per-row bound `m deg_y(g) + n deg_y(f)` is returned instead.
fn bivariate_y_bound(f: &[Vec<Integer>], g: &[Vec<Integer>]) -> Option<usize> {
    let m = f.len() - 1;
    let n = g.len() - 1;
    let dmax = |rows: &[Vec<Integer>]| {
        rows.iter()
            .map(|r| r.len().saturating_sub(1))
            .max()
            .unwrap_or(0)
    };
    let naive = m * dmax(g) + n * dmax(f);
    let k = m + n;
    if k == 0 || k > 12 {
        return Some(naive);
    }
    const NEG: i32 = i32::MIN / 4;
    let mut w = vec![NEG; k * k];
    for i in 0..n {
        for s in 0..=m {
            if !f[m - s].is_empty() {
                w[i * k + i + s] = (f[m - s].len() - 1) as i32;
            }
        }
    }
    for j in 0..m {
        for s in 0..=n {
            if !g[n - s].is_empty() {
                w[(n + j) * k + j + s] = (g[n - s].len() - 1) as i32;
            }
        }
    }
    let full = 1usize << k;
    let mut dp = vec![NEG; full];
    dp[0] = 0;
    for mask in 0..full {
        if dp[mask] == NEG {
            continue;
        }
        let row = mask.count_ones() as usize;
        if row == k {
            continue;
        }
        for c in 0..k {
            if mask >> c & 1 == 1 {
                continue;
            }
            let wt = w[row * k + c];
            if wt == NEG {
                continue;
            }
            let v = dp[mask] + wt;
            if v > dp[mask | (1 << c)] {
                dp[mask | (1 << c)] = v;
            }
        }
    }
    let best = dp[full - 1];
    if best == NEG {
        None
    } else {
        Some((best as usize).min(naive))
    }
}

/// `||f||_1` over all bivariate coefficients.
fn bivariate_norm1(rows: &[Vec<Integer>]) -> Integer {
    let mut acc = zzero();
    for r in rows {
        for c in r {
            acc = acc + (if *c < zzero() { -c.clone() } else { c.clone() });
        }
    }
    acc
}

/// Certified bound on every coefficient of `res_x(f, g)`:
/// `2 * ||f||_1^deg_x(g) * ||g||_1^deg_x(f)`.
///
/// For a complex `y` on the unit circle each `x`-coefficient of `f(., y)` is
/// bounded by its `1`-norm, so Hadamard's inequality on the Sylvester matrix
/// gives `|R(y)| <= ||f||_1^deg_x(g) ||g||_1^deg_x(f)` there; Cauchy's
/// coefficient estimate then bounds every coefficient by the same number, and
/// the factor two covers the signed symmetric lift.
///
/// `None` when the bound exceeds 62 bits: too many primes, so the caller uses
/// the exact path instead.
fn bivariate_coeff_bound(f: &[Vec<Integer>], g: &[Vec<Integer>]) -> Option<Integer> {
    use malachite_base::num::logic::traits::SignificantBits;
    let m = f.len() - 1;
    let n = g.len() - 1;
    let nf = bivariate_norm1(f);
    let ng = bivariate_norm1(g);
    if nf == zzero() || ng == zzero() {
        return None;
    }
    let bits = nf.unsigned_abs_ref().significant_bits() * n as u64
        + ng.unsigned_abs_ref().significant_bits() * m as u64
        + 1;
    if bits > 62 {
        return None;
    }
    use malachite_base::num::arithmetic::traits::Pow;
    let b = nf.pow(n as u64) * ng.pow(m as u64);
    Some(b * Integer::from(2u32))
}

/// One modular image of `res_x(f, g)` as a polynomial in `y`.
///
/// `f`/`g` are `[x-exponent][y-exponent]` residues. The evaluation window is
/// shifted until neither leading `x`-coefficient vanishes, so every sample
/// point keeps the formal degrees. `None` when no such window exists (the
/// caller treats the prime as unlucky).
fn bivariate_image_fp(f: &[Vec<u64>], g: &[Vec<u64>], width: usize, p: u64) -> Option<Vec<u64>> {
    let m = f.len() - 1;
    let n = g.len() - 1;
    let lc_f = &f[m];
    let lc_g = &g[n];
    let limit = 2 * width + lc_f.len() + lc_g.len() + 16;
    let mut start = None;
    'search: for s in 0..limit {
        for t in 0..width {
            let y = (s + t) as u64;
            if fp_eval(lc_f, y, p) == 0 || fp_eval(lc_g, y, p) == 0 {
                continue 'search;
            }
        }
        start = Some(s as u64);
        break;
    }
    let start = start?;
    let mut values = Vec::with_capacity(width);
    for t in 0..width {
        let y = start + t as u64;
        let fe: Vec<u64> = f.iter().map(|row| fp_eval(row, y, p)).collect();
        let ge: Vec<u64> = g.iter().map(|row| fp_eval(row, y, p)).collect();
        values.push(fp_resultant(&fe, &ge, p));
    }
    Some(fp_interpolate(&values, start, p))
}

/// Symmetric Garner CRT over the already-reduced images.
///
/// `moduli` are the primes that produced `images`; the caller guarantees their
/// product exceeds twice the coefficient bound, so the symmetric remainder is
/// the true integer coefficient.
fn crt_lift(images: &[Vec<u64>], moduli: &[u64], len: usize) -> Vec<Integer> {
    let mut acc: Vec<Integer> = vec![zzero(); len];
    let mut modulus = Integer::from(1u32);
    for (img, &p) in images.iter().zip(moduli.iter()) {
        let pi = Integer::from(p);
        let minv = fp_inv(int_mod_u64(&(&modulus % &pi), p), p);
        for k in 0..len {
            let cur = int_mod_u64(&acc[k], p);
            let diff = fp_sub(img[k] % p, cur, p);
            let t = fp_mul(diff, minv, p);
            if t != 0 {
                acc[k] = &acc[k] + &modulus * Integer::from(t);
            }
        }
        modulus = &modulus * &pi;
    }
    let half = &modulus / Integer::from(2u32);
    for v in acc.iter_mut() {
        if *v > half {
            *v = v.clone() - &modulus;
        }
    }
    acc
}

/// Drops trailing zero coefficients (and trailing empty rows) from an
/// `[x-exponent][y-exponent]` coefficient table.
fn trim_rows(rows: &[Vec<Integer>]) -> Vec<Vec<Integer>> {
    let mut out: Vec<Vec<Integer>> = rows
        .iter()
        .map(|r| {
            let mut r = r.clone();
            while r.last() == Some(&zzero()) {
                r.pop();
            }
            r
        })
        .collect();
    while out.last().map(|r| r.is_empty()).unwrap_or(false) {
        out.pop();
    }
    out
}

/// Modular bivariate resultant with an explicit prime list (the test hook for
/// the unlucky-prime and multi-image CRT paths).
fn zresultant_bivariate_modular_with(
    f: &[Vec<Integer>],
    g: &[Vec<Integer>],
    primes: &[u64],
) -> Option<Vec<Integer>> {
    // Normalise the row layout the way `dense_bivariate_int` does: a row is
    // the coefficient of one power of `x`, and trailing zero rows do not
    // change the formal degree.
    let f = trim_rows(f);
    let g = trim_rows(g);
    let (f, g) = (f.as_slice(), g.as_slice());
    // An infeasible matching means every determinant term is structurally
    // zero, i.e. the resultant vanishes identically.
    let Some(y_bound) = bivariate_y_bound(f, g) else {
        return Some(Vec::new());
    };
    let width = y_bound + 1;
    let bound = bivariate_coeff_bound(f, g)?;
    let m = f.len() - 1;
    let n = g.len() - 1;
    let mut images: Vec<Vec<u64>> = Vec::new();
    let mut moduli: Vec<u64> = Vec::new();
    let mut product = Integer::from(1u32);
    for &p in primes {
        if product > bound {
            break;
        }
        let fp: Vec<Vec<u64>> = f
            .iter()
            .map(|row| row.iter().map(|c| int_mod_u64(c, p)).collect())
            .collect();
        let gp: Vec<Vec<u64>> = g
            .iter()
            .map(|row| row.iter().map(|c| int_mod_u64(c, p)).collect())
            .collect();
        // An unlucky prime divides every coefficient of a leading x-coefficient
        // and would silently change the degree in x.
        if fp[m].iter().all(|&c| c == 0) || gp[n].iter().all(|&c| c == 0) {
            continue;
        }
        let Some(image) = bivariate_image_fp(&fp, &gp, width, p) else {
            continue;
        };
        images.push(image);
        moduli.push(p);
        product = product * Integer::from(p);
    }
    if images.is_empty() || product <= bound {
        return None;
    }
    let mut out = crt_lift(&images, &moduli, width);
    // The matching bound can overshoot the true degree; normalise the tail so
    // the coefficient vector matches the exact path.
    while out.last() == Some(&zzero()) {
        out.pop();
    }
    Some(out)
}

/// Modular bivariate resultant with the default prime list; `None` when the
/// bound cannot be certified and the exact path must be used.
fn zresultant_bivariate_modular(f: &[Vec<Integer>], g: &[Vec<Integer>]) -> Option<Vec<Integer>> {
    zresultant_bivariate_modular_with(f, g, &S3_PRIMES)
}

// ----------------------------------------------------------------------
// Resultant
// ----------------------------------------------------------------------

fn resultant_rec(a: &MPoly, b: &MPoly, var: usize, arena: &Arena, ctx: &MPolyCtx) -> MPoly {
    let (Some(m), Some(n)) = (deg(a, var), deg(b, var)) else {
        return MPoly::zero(ctx);
    };
    if n == 0 {
        // res(a, constant b) = b^m.
        let bv = if b.ctx == *ctx {
            b.clone()
        } else {
            norm(b.clone(), ctx)
        };
        return mul_pow(&bv, m, arena, ctx);
    }
    if m == 0 {
        let av = if a.ctx == *ctx {
            a.clone()
        } else {
            norm(a.clone(), ctx)
        };
        return mul_pow(&av, n, arena, ctx);
    }
    if m < n {
        let inner = resultant_rec(b, a, var, arena, ctx);
        return if (m * n) % 2 == 0 {
            inner
        } else {
            neg(&inner, arena, ctx)
        };
    }
    let av = coeffs_of(a, var, ctx);
    let bv = coeffs_of(b, var, ctx);
    let prem = pseudo_rem_vec(&av, &bv, arena, ctx);
    if prem.is_empty() {
        return MPoly::zero(ctx);
    }
    let r = (prem.len() - 1) as u64;
    let inner = resultant_rec(
        &from_coeffs(&bv, var, ctx, arena),
        &from_coeffs(&prem, var, ctx, arena),
        var,
        arena,
        ctx,
    );
    let lc_b = &bv[bv.len() - 1];
    // p = m - r - (m - n + 1) n can be negative; the division is exact.
    let p = m as i64 - r as i64 - ((m - n + 1) * n) as i64;
    let scaled = if p >= 0 {
        mul_pow(lc_b, p as u64, arena, ctx)
    } else {
        let d = mul_pow(lc_b, (-p) as u64, arena, ctx);
        exact_div(&inner, &d, ctx, &arena.big_for(ctx.region))
    };
    let out = if p >= 0 {
        mul(&inner, &scaled, arena, ctx)
    } else {
        scaled
    };
    if (m * n) % 2 == 0 {
        out
    } else {
        neg(&out, arena, ctx)
    }
}

fn minimize(p: MPoly, target: &MPolyCtx) -> MPoly {
    if p.ctx == *target {
        return p;
    }
    match p.repack_to_fit(target) {
        Some(q) => q,
        None => p,
    }
}

/// Resultant of `a` and `b` with respect to `var`.
///
/// The result is a polynomial free of `var`; the zero polynomial is returned
/// when the two inputs share a common factor in `var` (or one is zero).
pub fn resultant(a: &MPoly, b: &MPoly, var: usize, arena: &Arena) -> MPoly {
    assert_eq!(
        a.ctx.nvars, b.ctx.nvars,
        "resultant: variable count mismatch"
    );
    assert_eq!(
        a.ctx.ord, b.ctx.ord,
        "resultant: monomial ordering mismatch"
    );
    assert!(var < a.ctx.nvars, "resultant: variable out of range");
    assert_eq!(
        a.ctx.region, b.ctx.region,
        "resultant: coefficient regions must match"
    );
    if a.is_empty() || b.is_empty() {
        return MPoly::zero(&a.ctx);
    }
    let big = &arena.big_for(a.ctx.region);
    if let (Some(fa), Some(fb)) = (dense_univar_small(a, var), dense_univar_small(b, var)) {
        if let SmallResult::Value(v) = small_resultant(&fa, &fb) {
            return MPoly::constant(&a.ctx, Coeff8::from_i128(v, big));
        }
    }
    if let (Some(fa), Some(fb)) = (dense_univar_int(a, var, big), dense_univar_int(b, var, big)) {
        let r = zresultant_univariate(&fa, &fb);
        return MPoly::constant(&a.ctx, coeff_from_integer(r, big));
    }
    if let (Some((oa, fa)), Some((ob, fb))) = (
        dense_bivariate_int(a, var, big),
        dense_bivariate_int(b, var, big),
    ) {
        if oa == ob {
            // Interpolation costs one univariate resultant per point; keep it
            // for the dense low-degree cases where it wins, and let the
            // general subresultant path handle very high bidegrees.
            let deg_y = |rows: &[Vec<Integer>]| rows.iter().map(|r| r.len()).max().unwrap_or(1) - 1;
            let bound = (fa.len() - 1) * deg_y(&fb) + (fb.len() - 1) * deg_y(&fa);
            if bound <= 256 {
                // One 30/31-bit modular image (plus light CRT) covers the
                // certified coefficient bound in the common case; the exact
                // evaluation/interpolation path is the certified fallback.
                if let Some(ry) = zresultant_bivariate_modular(&fa, &fb) {
                    return mpoly_from_ycoeffs(&ry, var, oa, &a.ctx, arena);
                }
                let ry = zresultant_bivariate(&fa, &fb);
                return mpoly_from_ycoeffs(&ry, var, oa, &a.ctx, arena);
            }
        }
    }
    let ctx = work_ctx(a);
    let aw = if a.ctx == ctx {
        a.clone()
    } else {
        norm(a.clone(), &ctx)
    };
    let bw = if b.ctx == ctx {
        b.clone()
    } else {
        norm(b.clone(), &ctx)
    };
    let out = resultant_rec(&aw, &bw, var, arena, &ctx);
    minimize(out, &a.ctx)
}

/// Convenience wrapper for a univariate resultant: asserts the result is a
/// constant and returns its coefficient.
pub fn resultant_univariate(a: &MPoly, b: &MPoly, var: usize, arena: &Arena) -> Coeff8 {
    let r = resultant(a, b, var, arena);
    if r.is_empty() {
        return Coeff8::ZERO;
    }
    if r.len() == 1 && r.exps_of(0).iter().all(|&e| e == 0) {
        return r.coeffs[0];
    }
    debug_assert!(
        false,
        "resultant_univariate called on a result with residual variables"
    );
    Coeff8::ZERO
}

// ----------------------------------------------------------------------
// Discriminant
// ----------------------------------------------------------------------

/// Formal derivative with respect to `var`.
fn derivative(p: &MPoly, var: usize, arena: &Arena, ctx: &MPolyCtx) -> MPoly {
    let p = if p.ctx == *ctx {
        p.clone()
    } else {
        norm(p.clone(), ctx)
    };
    let mut out = MPoly::with_capacity(ctx.clone(), p.len());
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..p.len() {
        ctx.unpack(p.exps_of(i), &mut vars);
        let e = vars[var];
        if e == 0 {
            continue;
        }
        let c = p.coeffs[i].mul(
            Coeff8::from_i128(e as i128, &arena.big_for(ctx.region)),
            &arena.big_for(ctx.region),
        );
        if c.is_zero(&arena.big_for(ctx.region)) {
            continue;
        }
        vars[var] = e - 1;
        out.push_term(&ctx.pack(&vars), c);
        vars[var] = e;
    }
    out.normalize(arena);
    out
}

/// Discriminant `(-1)^(n(n-1)/2) res(a, a') / lc(a)` with respect to `var`.
pub fn discriminant(a: &MPoly, var: usize, arena: &Arena) -> MPoly {
    assert!(var < a.ctx.nvars, "discriminant: variable out of range");
    let big = arena.big_for(a.ctx.region);
    let Some(n) = deg(a, var) else {
        return MPoly::zero(&a.ctx);
    };
    if n == 0 {
        return MPoly::zero(&a.ctx);
    }
    if let Some(fa) = dense_univar_small(a, var) {
        if fa.len() >= 2 {
            if let SmallResult::Value(v) = small_discriminant(&fa) {
                return MPoly::constant(&a.ctx, Coeff8::from_i128(v, big));
            }
        }
    }
    if let Some(fa) = dense_univar_int(a, var, big) {
        if fa.len() >= 2 {
            let n = fa.len() - 1;
            let da = zderiv_int(&fa);
            let res = zresultant_univariate(&fa, &da);
            let lead = fa[n].clone();
            let q = zdiv_exact_scalar(&res, &lead)
                .expect("discriminant: resultant is divisible by the leading coefficient");
            let val = if (n * (n - 1) / 2) % 2 == 1 { -q } else { q };
            return MPoly::constant(&a.ctx, coeff_from_integer(val, big));
        }
    }
    let ctx = work_ctx(a);
    let da = derivative(a, var, arena, &ctx);
    let res = resultant(a, &da, var, arena);
    let res = if res.ctx == ctx { res } else { norm(res, &ctx) };
    let lead = lc(a, var, &ctx);
    let q = exact_div(&res, &lead, &ctx, big);
    let out = if (n * (n - 1) / 2) % 2 == 1 {
        neg(&q, arena, &ctx)
    } else {
        q
    };
    minimize(out, &a.ctx)
}

// ----------------------------------------------------------------------
// Subresultant PRS (Brown–Traub)
// ----------------------------------------------------------------------

/// Collins / Brown–Traub subresultant pseudo-remainder sequence of `a` and `b`
/// with respect to `var`.
///
/// The returned list starts with the (possibly swapped) inputs and ends with
/// the last non-zero subresultant; a zero remainder is never included.
pub fn subresultants(a: &MPoly, b: &MPoly, var: usize, arena: &Arena) -> Vec<MPoly> {
    assert_eq!(
        a.ctx.nvars, b.ctx.nvars,
        "subresultants: variable count mismatch"
    );
    assert_eq!(
        a.ctx.ord, b.ctx.ord,
        "subresultants: monomial ordering mismatch"
    );
    assert!(var < a.ctx.nvars, "subresultants: variable out of range");
    let ctx = work_ctx(a);
    let mut r_prev = coeffs_of(a, var, &ctx);
    let mut r_cur = coeffs_of(b, var, &ctx);
    if r_prev.is_empty() {
        return Vec::new();
    }
    let mut out = vec![from_coeffs(&r_prev, var, &ctx, arena)];
    if r_cur.is_empty() {
        return out;
    }
    out.push(from_coeffs(&r_cur, var, &ctx, arena));

    let big = &arena.big_for(a.ctx.region);
    let mut gamma_prev = MPoly::zero(&ctx);
    let mut psi = MPoly::zero(&ctx);
    let mut d_prev: i64 = 0;
    let mut i: u64 = 1;
    while !r_cur.is_empty() {
        let d_i = (r_prev.len() as i64 - 1) - (r_cur.len() as i64 - 1);
        let gamma_i = r_cur[r_cur.len() - 1].clone();
        let beta = if i == 1 {
            psi = MPoly::constant(&ctx, Coeff8::from_small_int_const(-1));
            if (d_i + 1) % 2 == 0 {
                MPoly::one(&ctx)
            } else {
                MPoly::constant(&ctx, Coeff8::from_small_int_const(-1))
            }
        } else {
            // psi_i = (-gamma_{i-1})^{d_{i-1}} / psi_{i-1}^{d_{i-1}-1}
            let num = mul_pow(&neg(&gamma_prev, arena, &ctx), d_prev as u64, arena, &ctx);
            let den = mul_pow(&psi, (d_prev - 1).max(0) as u64, arena, &ctx);
            psi = exact_div(&num, &den, &ctx, big);
            let psi_pow = mul_pow(&psi, d_i.max(0) as u64, arena, &ctx);
            mul(&neg(&gamma_prev, arena, &ctx), &psi_pow, arena, &ctx)
        };
        let prem = pseudo_rem_vec(&r_prev, &r_cur, arena, &ctx);
        if prem.is_empty() {
            break;
        }
        let next = exact_div(&from_coeffs(&prem, var, &ctx, arena), &beta, &ctx, big);
        let next_vec = coeffs_of(&next, var, &ctx);
        if next_vec.is_empty() {
            break;
        }
        out.push(next);
        gamma_prev = gamma_i;
        d_prev = d_i;
        r_prev = r_cur;
        r_cur = next_vec;
        i += 1;
    }
    out.into_iter().map(|p| minimize(p, &a.ctx)).collect()
}

// ----------------------------------------------------------------------
// Lazard–Ducos / modular-path tests
// ----------------------------------------------------------------------

#[cfg(test)]
mod lazard_ducos_tests {
    use super::*;
    use crate::ctx::Ordering;

    fn int_vec(v: &[i128]) -> Vec<Integer> {
        v.iter().map(|&x| Integer::from(x)).collect()
    }

    /// Dense univariate `MPoly` with the given ascending `i128` coefficients.
    fn mpoly_dense(arena: &Arena, coeffs: &[i128]) -> MPoly {
        let ctx = MPolyCtx::new(1, Ordering::Lex);
        let mut p = MPoly::with_capacity(ctx.clone(), coeffs.len());
        for (e, &c) in coeffs.iter().enumerate() {
            if c != 0 {
                p.push_term(&[e as u64], Coeff8::from_i128(c, &arena.base_big));
            }
        }
        p.normalize(arena);
        p
    }

    /// Constant term of a dense result; the zero polynomial has none.
    fn poly_scalar(p: &MPoly, big: &BigArena) -> Integer {
        if p.is_empty() {
            return zzero();
        }
        coeff_integer(p.coeffs[0], big)
    }

    fn coeff_integer(c: Coeff8, big: &BigArena) -> Integer {
        let v = c.to_bigval(big);
        assert_eq!(v.den, zone(), "integral coefficient");
        v.num
    }

    fn trim_i128(v: &mut Vec<i128>) {
        while v.last() == Some(&0) {
            v.pop();
        }
    }

    /// Deterministic LCG shared by the fuzz tests.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 11
        }

        fn coeff(&mut self, mag: i128) -> i128 {
            (self.next() as i128 % (2 * mag + 1)) - mag
        }
    }

    /// Dense product of two ascending coefficient vectors (checked).
    fn mul_dense(a: &[i128], b: &[i128]) -> Option<Vec<i128>> {
        if a.is_empty() || b.is_empty() {
            return Some(Vec::new());
        }
        let mut out = vec![0i128; a.len() + b.len() - 1];
        for (i, &x) in a.iter().enumerate() {
            if x == 0 {
                continue;
            }
            for (j, &y) in b.iter().enumerate() {
                out[i + j] = out[i + j].checked_add(x.checked_mul(y)?)?;
            }
        }
        trim_i128(&mut out);
        Some(out)
    }

    /// Exactly `rounds` random rounds of univariate resultant/discriminant
    /// comparisons against the Bareiss Sylvester determinant: degrees 2..=10,
    /// repeated roots, dropped leading terms and coefficients past 62 bits.
    #[test]
    fn fuzz_resultant_and_discriminant_against_bareiss() {
        let arena = Arena::new(4);
        let big = &arena.base_big;
        let mut rng = Rng(0x5eed_1234_9abc_def1);
        let rounds = 500;
        let mut seen_zero = false;
        let mut seen_huge = false;
        let mut seen_small_kernel = false;
        for round in 0..rounds {
            let m = 2 + (rng.next() % 9) as usize; // 2..=10
            let n = 1 + (rng.next() % 9) as usize;
            let mut f: Vec<i128> = (0..m).map(|_| rng.coeff(4)).collect();
            let mut g: Vec<i128> = (0..n).map(|_| rng.coeff(4)).collect();
            f.push(1 + (rng.next() % 3) as i128);
            g.push(1 + (rng.next() % 3) as i128);
            match round % 5 {
                0 => {}
                1 => {
                    // Repeated root: f = h (x - r)^2, g = f (x - s) so the
                    // resultant vanishes too.
                    let r = (rng.next() % 7) as i128 - 3;
                    let s = (rng.next() % 7) as i128 - 3;
                    let h: Vec<i128> = (0..2).map(|_| rng.coeff(3)).collect();
                    let h = {
                        let mut v = h;
                        v.push(1);
                        v
                    };
                    if let Some(sq) = mul_dense(&mul_dense(&vec![-r, 1], &vec![-r, 1]).unwrap(), &h)
                    {
                        f = sq.clone();
                        if let Some(gg) = mul_dense(&f, &vec![-s, 1]) {
                            g = gg;
                        }
                    }
                }
                2 => {
                    // A zero interior coefficient; the explicit zero leading
                    // coefficient is appended after trimming below.
                    if f.len() > 1 {
                        f[0] = 0;
                    }
                }
                3 => {
                    // Coefficients past the 62-bit inline range.
                    let shift = 10i128.pow(1 + (rng.next() % 22) as u32);
                    let mut ok = true;
                    for c in f.iter_mut() {
                        match c.checked_mul(shift) {
                            Some(v) => *c = v,
                            None => ok = false,
                        }
                    }
                    for c in g.iter_mut() {
                        match c.checked_mul(shift) {
                            Some(v) => *c = v,
                            None => ok = false,
                        }
                    }
                    if !ok {
                        continue;
                    }
                    seen_huge = true;
                }
                _ => {
                    // Shared factor: g picks up f's content-free factor.
                    if let Some(gg) = mul_dense(&g, &vec![-1, 1]) {
                        g = gg;
                    }
                }
            }
            trim_i128(&mut f);
            trim_i128(&mut g);
            if f.is_empty() || g.is_empty() {
                continue;
            }
            let fv = int_vec(&f);
            let gv = int_vec(&g);
            let want = zresultant_det(&fv, &gv);
            // Zero leading coefficients: an untrimmed top slot must not change
            // the degree the algorithm sees.
            let mut fz = f.clone();
            fz.push(0);
            let mut gz = g.clone();
            gz.push(0);
            gz.push(0);
            let az = mpoly_dense(&arena, &fz);
            let bz = mpoly_dense(&arena, &gz);
            assert_eq!(
                coeff_integer(resultant_univariate(&az, &bz, 0, &arena), big),
                want,
                "round {round}: zero leading coefficient changed the resultant"
            );
            if want == zzero() {
                seen_zero = true;
            }
            // 1. Integer PRS path (chain or primitive fallback).
            assert_eq!(
                zresultant_univariate(&fv, &gv),
                want,
                "round {round}: f={f:?} g={g:?}"
            );
            // 2. Public MPoly path, covering the stack-only i128 kernel.
            let a = mpoly_dense(&arena, &f);
            let b = mpoly_dense(&arena, &g);
            let r = resultant_univariate(&a, &b, 0, &arena);
            assert_eq!(coeff_integer(r, big), want, "round {round}: MPoly path");
            if f.len() <= SMALL_MAX_LEN {
                seen_small_kernel = true;
            }
            if f.len() - 1 < g.len() - 1 && ((f.len() - 1) * (g.len() - 1)) % 2 == 1 {
                eprintln!(
                    "swap-odd round {round} m={} n={} small={:?}",
                    f.len() - 1,
                    g.len() - 1,
                    small_resultant(&f, &g)
                );
            }
            // 3. Discriminant against the same determinant.
            if f.len() >= 3 {
                let df = zderiv_int(&fv);
                let res = zresultant_det(&fv, &df);
                let deg = f.len() - 1;
                let q = zdiv_exact_scalar(&res, &fv[deg]).expect("lc divides the resultant");
                let want_disc = if (deg * (deg - 1) / 2) % 2 == 1 {
                    -q
                } else {
                    q
                };
                let disc = discriminant(&a, 0, &arena);
                assert_eq!(
                    poly_scalar(&disc, big),
                    want_disc,
                    "round {round}: discriminant f={f:?}"
                );
                if let SmallResult::Value(v) = small_discriminant(&f) {
                    assert_eq!(Integer::from(v), want_disc, "round {round}: small disc");
                }
            }
        }
        assert!(seen_zero, "fuzz must cover vanishing resultants");
        assert!(seen_huge, "fuzz must cover coefficients past 62 bits");
        assert!(seen_small_kernel, "fuzz must cover the stack-only kernel");
    }

    /// Unequal degrees with an odd product need the `(-1)^(mn)` swap sign; the
    /// stack-only kernel must match the `Integer` chain whenever it commits to
    /// a value.
    #[test]
    fn swap_sign_is_exact() {
        let f = [1i128, 2];
        let g = [3i128, -1, 4, 5];
        let want = zresultant_univariate(&int_vec(&f), &int_vec(&g));
        assert_eq!(want, Integer::from(31), "res(1 + 2x, 3 - x + 4x^2 + 5x^3)");
        let arena = Arena::new(4);
        let a = mpoly_dense(&arena, &f);
        let b = mpoly_dense(&arena, &g);
        assert_eq!(
            coeff_integer(resultant_univariate(&a, &b, 0, &arena), &arena.base_big),
            want,
            "public path must apply the swap sign"
        );
        if let SmallResult::Value(v) = small_resultant(&f, &g) {
            assert_eq!(Integer::from(v), want, "i128 kernel swap sign");
        }
        // Equal-degree inputs route through the `lc(f) g - lc(g) f` reduction.
        for (p, q) in [
            (vec![1i128, -5, 3], vec![-1i128, 5, 2]),
            (vec![4i128, -2, 7], vec![-3i128, 1, 9]),
            (vec![2i128, 1, 0, 5], vec![-1i128, 3, 2, 4]),
        ] {
            let want = zresultant_univariate(&int_vec(&p), &int_vec(&q));
            let ap = mpoly_dense(&arena, &p);
            let bq = mpoly_dense(&arena, &q);
            assert_eq!(
                coeff_integer(resultant_univariate(&ap, &bq, 0, &arena), &arena.base_big),
                want,
                "public equal-degree resultant p={p:?} q={q:?}"
            );
            if let SmallResult::Value(v) = small_resultant(&p, &q) {
                assert_eq!(
                    Integer::from(v),
                    want,
                    "i128 kernel equal degree {p:?} {q:?}"
                );
            }
        }
    }

    /// The stack-only kernel and the `Integer` chain must agree whenever the
    /// kernel does not overflow.
    #[test]
    fn small_kernel_matches_integer_path() {
        let mut rng = Rng(0x1234_5678_9abc_def0);
        let mut checked = 0;
        for _ in 0..400 {
            let m = 2 + (rng.next() % 6) as usize;
            let n = 1 + (rng.next() % 6) as usize;
            let mut f: Vec<i128> = (0..m).map(|_| rng.coeff(6)).collect();
            let mut g: Vec<i128> = (0..n).map(|_| rng.coeff(6)).collect();
            f.push(1 + (rng.next() % 3) as i128);
            g.push(1 + (rng.next() % 3) as i128);
            let fv = int_vec(&f);
            let gv = int_vec(&g);
            let want = zresultant_univariate(&fv, &gv);
            // Subresultant coefficients of degree-6/7 inputs can outgrow i128,
            // so only the rounds that stay inside it are compared here.
            if let SmallResult::Value(v) = small_resultant(&f, &g) {
                checked += 1;
                assert_eq!(
                    Integer::from(v),
                    want,
                    "i128 kernel disagreed with the Integer chain: f={f:?} g={g:?}"
                );
            }
            if f.len() >= 3 {
                let df = zderiv_int(&fv);
                let res = zresultant_univariate(&fv, &df);
                let deg = f.len() - 1;
                let q = zdiv_exact_scalar(&res, &fv[deg]).unwrap();
                let want_disc = if (deg * (deg - 1) / 2) % 2 == 1 {
                    -q
                } else {
                    q
                };
                if let SmallResult::Value(v) = small_discriminant(&f) {
                    assert_eq!(Integer::from(v), want_disc, "small discriminant f={f:?}");
                }
            }
        }
        assert!(
            checked >= 100,
            "expected a healthy share of rounds inside i128, got {checked}"
        );
    }
}

#[cfg(test)]
mod modular_bivariate_tests {
    use super::*;

    fn rows(v: &[&[i128]]) -> Vec<Vec<Integer>> {
        v.iter()
            .map(|r| r.iter().map(|&x| Integer::from(x)).collect())
            .collect()
    }

    fn bench_pair() -> (Vec<Vec<Integer>>, Vec<Vec<Integer>>) {
        // The cross_bench `bivar_deg5` fixture.
        (
            rows(&[
                &[-1, 3, 0, 0, 0, 1],
                &[0, 0, 0, 0, -2],
                &[1],
                &[0, 0, 1],
                &[],
                &[1],
            ]),
            rows(&[&[-2, 0, 0, 0, 1], &[0, 1, 0, -1], &[], &[2], &[0, 1]]),
        )
    }

    #[test]
    fn degree_probe_is_tight_and_certified() {
        let (f, g) = bench_pair();
        // The naive bound is 5*4 + 4*5 = 40; the Sylvester assignment bound is
        // the true degree 25.
        assert_eq!(bivariate_y_bound(&f, &g), Some(25));
        let bound = bivariate_coeff_bound(&f, &g).expect("certified bound");
        // 2 * 10^4 * 8^5.
        assert_eq!(bound, Integer::from(655_360_000i64));
    }

    /// The modular path must reproduce the exact evaluation/interpolation path
    /// for random small bivariate pairs, one image and multi-image alike.
    #[test]
    fn modular_matches_exact_interpolation() {
        let mut state = 0xdead_beef_cafe_1234u64;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as i64
        };
        for round in 0..120 {
            let m = 1 + (next().unsigned_abs() % 4) as usize;
            let n = 1 + (next().unsigned_abs() % 4) as usize;
            let mk = |rng: &mut dyn FnMut() -> i64, deg: usize| {
                let mut v: Vec<Vec<Integer>> = Vec::with_capacity(deg + 1);
                for _ in 0..=deg {
                    let len = (rng().unsigned_abs() % 4) as usize;
                    let row: Vec<Integer> =
                        (0..len).map(|_| Integer::from((rng() % 11) - 5)).collect();
                    v.push(row);
                }
                // Keep the formal x-degrees: a non-zero leading x-coefficient.
                if v[deg].is_empty() {
                    v[deg] = vec![Integer::from(1)];
                }
                v
            };
            let f = mk(&mut next, m);
            let g = mk(&mut next, n);
            let want = zresultant_bivariate(&f, &g);
            let got = zresultant_bivariate_modular(&f, &g)
                .unwrap_or_else(|| panic!("round {round}: bound not certifiable"));
            assert_eq!(got, want, "round {round}: modular != exact");
        }
    }

    /// An unlucky prime (one that kills a leading x-coefficient) must be
    /// skipped, and a bound beyond one prime must be lifted by CRT.
    #[test]
    fn unlucky_prime_and_crt_paths() {
        // lc_x(f) = 6 = 2 * 3: both 2 and 3 are unlucky primes.
        let f = rows(&[&[1, 1], &[6]]);
        let g = rows(&[&[2, 0, 1], &[-1, 3], &[5]]);
        let want = zresultant_bivariate(&f, &g);
        // Every real prime in the list is > 2^30, so this case is certified by
        // a single image after skipping the two composite-friendly residues.
        let got = zresultant_bivariate_modular_with(&f, &g, &[2, 3, S3_PRIMES[6]])
            .expect("certified with the second real prime");
        assert_eq!(got, want, "unlucky-prime skip changed the result");
        // A single real prime still suffices.
        assert_eq!(
            zresultant_bivariate_modular_with(&f, &g, &[S3_PRIMES[6]]).unwrap(),
            want
        );

        // CRT lift: scaling the coefficients by 10^4 pushes the certified
        // bound past one 31-bit prime, so two images are required.
        let scale = |rows: &Vec<Vec<Integer>>| -> Vec<Vec<Integer>> {
            rows.iter()
                .map(|r| r.iter().map(|c| c * Integer::from(10_000i32)).collect())
                .collect()
        };
        let f2 = scale(&f);
        let g2 = scale(&g);
        let bound2 = bivariate_coeff_bound(&f2, &g2).expect("certified bound");
        assert!(
            bound2 > Integer::from(S3_PRIMES[0]),
            "test needs a two-image bound, got {bound2}"
        );
        let want2 = zresultant_bivariate(&f2, &g2);
        assert_eq!(
            zresultant_bivariate_modular_with(&f2, &g2, &[S3_PRIMES[0]]),
            None,
            "a single prime must not certify the larger bound"
        );
        assert_eq!(
            zresultant_bivariate_modular_with(&f2, &g2, &S3_PRIMES[..2]).unwrap(),
            want2,
            "CRT lift disagreed with the exact path"
        );
    }

    /// `res_x(f, g)` evaluated at integer points must equal the univariate
    /// resultant of the evaluations.
    #[test]
    fn modular_result_evaluates_to_univariate_resultants() {
        let (f, g) = bench_pair();
        let r = zresultant_bivariate_modular(&f, &g).expect("bench pair is certified");
        assert_eq!(r.len(), 26, "degree 25");
        assert_eq!(r, zresultant_bivariate(&f, &g));
        for y in [-3i128, -1, 0, 1, 5, 11] {
            let yv = Integer::from(y);
            let fe: Vec<Integer> = f.iter().map(|row| poly_eval_int(row, &yv)).collect();
            let ge: Vec<Integer> = g.iter().map(|row| poly_eval_int(row, &yv)).collect();
            assert_eq!(
                poly_eval_int(&r, &yv),
                zresultant_univariate(&fe, &ge),
                "evaluation at y={y}"
            );
        }
    }
}

#[cfg(test)]
mod small_kernel_alloc_tests {
    use super::*;
    use crate::ctx::Ordering;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    struct CountingAlloc;

    // Thread-local so that the other tests running in parallel (each on its own
    // thread) cannot pollute the count. `const` initialisation keeps thread
    // local access allocation-free and destructor-free.
    thread_local! {
        static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
        static TRACKING: Cell<bool> = const { Cell::new(false) };
    }

    // SAFETY: forwards to the system allocator; the counters are `Cell`s on the
    // allocating thread, touched with `try_with` so teardown never panics.
    unsafe impl GlobalAlloc for CountingAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            count();
            System.alloc(layout)
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            System.dealloc(ptr, layout)
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            count();
            System.realloc(ptr, layout, new_size)
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            count();
            System.alloc_zeroed(layout)
        }
    }

    fn count() {
        let _ = TRACKING.try_with(|t| {
            if t.get() {
                let _ = ALLOCATIONS.try_with(|a| a.set(a.get() + 1));
            }
        });
    }

    #[global_allocator]
    static GLOBAL: CountingAlloc = CountingAlloc;

    fn tracked_allocations(f: impl FnOnce()) -> usize {
        ALLOCATIONS.with(|a| a.set(0));
        TRACKING.with(|t| t.set(true));
        f();
        TRACKING.with(|t| t.set(false));
        ALLOCATIONS.with(|a| a.get())
    }

    /// The stack-only kernel allocates nothing: the deg-6/deg-8 discriminant
    /// and the degree-8 resultant fixtures stay inside inline `SmallVec`s and
    /// `i128` arithmetic.
    #[test]
    fn small_kernel_makes_no_heap_allocations() {
        let f8 = [3i128, -5, 2, 4, -7, 1, -3, 2, 1];
        let g8 = [-7i128, 2, -3, 6, 1, -2, 4, -1, 3];
        let disc6 = [-3i128, 1, 4, 0, -5, 0, 1];
        let disc8 = [7i128, 1, -1, 0, 2, 0, -3, 0, 1];
        let arena = Arena::new(4);
        let ctx = MPolyCtx::new(1, Ordering::Lex);
        let mut a = MPoly::with_capacity(ctx.clone(), f8.len());
        for (e, &c) in f8.iter().enumerate() {
            a.push_term(&[e as u64], Coeff8::from_i128(c, &arena.base_big));
        }
        a.normalize(&arena);
        // Warm up (SmallVec capacity growth never happens above, but the arena
        // lazily initialises its tables on first use).
        let _ = small_resultant(&f8, &g8);
        let _ = small_discriminant(&disc6);
        let _ = small_discriminant(&disc8);
        let _ = dense_univar_small(&a, 0);
        let allocs = tracked_allocations(|| {
            for _ in 0..64 {
                let r = small_resultant(&f8, &g8);
                let d1 = small_discriminant(&disc6);
                let d2 = small_discriminant(&disc8);
                let e = dense_univar_small(&a, 0).expect("dense small extraction");
                std::hint::black_box((&r, &d1, &d2, &e));
            }
        });
        assert_eq!(allocs, 0, "stack-only kernel allocated on the heap");
        // Sanity: the kernels produce the documented values.
        match small_resultant(&f8, &g8) {
            SmallResult::Value(v) => assert_eq!(v, 644_821_329_943),
            _ => panic!("resultant spilled out of the stack-only kernel"),
        }
        match small_discriminant(&disc8) {
            SmallResult::Value(v) => assert_eq!(v, 5_073_587_599_585),
            _ => panic!("discriminant spilled out of the stack-only kernel"),
        }
        match small_discriminant(&disc6) {
            SmallResult::Value(v) => assert_eq!(v, 44_006_581),
            _ => panic!("discriminant spilled out of the stack-only kernel"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::Ordering;
    use zym_core::{ExprId, RegionKind};

    fn poly(arena: &Arena, vars: &[&str], build: impl Fn(&[ExprId]) -> ExprId) -> MPoly {
        let gens: Vec<ExprId> = vars
            .iter()
            .map(|v| arena.intern_sym(RegionKind::Base, arena.symbol(v)))
            .collect();
        let e = build(&gens);
        MPoly::from_dag(arena, e, &gens, Ordering::Lex).expect("polynomial")
    }

    #[test]
    fn resultant_basic_univariate() {
        let arena = Arena::new(4);
        let a = poly(&arena, &["x"], |g| {
            arena.sub(
                RegionKind::Base,
                arena.pow(RegionKind::Base, g[0], arena.int(RegionKind::Base, 2)),
                arena.int(RegionKind::Base, 1),
            )
        });
        let b = poly(&arena, &["x"], |g| {
            arena.sub(RegionKind::Base, g[0], arena.int(RegionKind::Base, 1))
        });
        let r = resultant_univariate(&a, &b, 0, &arena);
        assert_eq!(r.as_small_int(), Some(0));
    }

    #[test]
    fn resultant_multivariate_identity() {
        let arena = Arena::new(4);
        // res(x^2 - a, x - b, x) = b^2 - a
        let va = arena.symbol("a");
        let vb = arena.symbol("b");
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let ae = arena.intern_sym(RegionKind::Base, va);
        let be = arena.intern_sym(RegionKind::Base, vb);
        let gens = vec![x, ae, be];
        let p = arena.sub(
            RegionKind::Base,
            arena.pow(RegionKind::Base, x, arena.int(RegionKind::Base, 2)),
            ae,
        );
        let q = arena.sub(RegionKind::Base, x, be);
        let pm = MPoly::from_dag(&arena, p, &gens, Ordering::Lex).unwrap();
        let qm = MPoly::from_dag(&arena, q, &gens, Ordering::Lex).unwrap();
        let r = resultant(&pm, &qm, 0, &arena);
        let expected = arena.sub(
            RegionKind::Base,
            arena.pow(RegionKind::Base, be, arena.int(RegionKind::Base, 2)),
            ae,
        );
        let em = MPoly::from_dag(&arena, expected, &gens, Ordering::Lex).unwrap();
        assert_eq!(
            r.to_dag(&arena, RegionKind::Base, &gens),
            em.to_dag(&arena, RegionKind::Base, &gens)
        );
    }

    #[test]
    fn discriminant_of_quadratic_and_cubic() {
        let arena = Arena::new(4);
        let va = arena.symbol("a");
        let vb = arena.symbol("b");
        let vc = arena.symbol("c");
        let ae = arena.intern_sym(RegionKind::Base, va);
        let be = arena.intern_sym(RegionKind::Base, vb);
        let ce = arena.intern_sym(RegionKind::Base, vc);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let gens = vec![x, ae, be, ce];
        let p = arena.add(
            RegionKind::Base,
            &[
                arena.mul(
                    RegionKind::Base,
                    &[
                        ae,
                        arena.pow(RegionKind::Base, x, arena.int(RegionKind::Base, 2)),
                    ],
                ),
                arena.mul(RegionKind::Base, &[be, x]),
                ce,
            ],
        );
        let pm = MPoly::from_dag(&arena, p, &gens, Ordering::Lex).unwrap();
        let d = discriminant(&pm, 0, &arena);
        let expected = arena.sub(
            RegionKind::Base,
            arena.pow(RegionKind::Base, be, arena.int(RegionKind::Base, 2)),
            arena.mul(RegionKind::Base, &[arena.int(RegionKind::Base, 4), ae, ce]),
        );
        let em = MPoly::from_dag(&arena, expected, &gens, Ordering::Lex).unwrap();
        assert_eq!(
            d.to_dag(&arena, RegionKind::Base, &gens),
            em.to_dag(&arena, RegionKind::Base, &gens)
        );
    }
}

#[cfg(test)]
mod nonmonic_tests {
    use super::*;
    use crate::ctx::Ordering;
    use zym_core::{ExprId, RegionKind};

    fn dense(arena: &Arena, coeffs: &[i64]) -> MPoly {
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let terms: Vec<ExprId> = coeffs
            .iter()
            .enumerate()
            .filter(|(_, &c)| c != 0)
            .map(|(e, &c)| {
                let ce = arena.int(RegionKind::Base, c);
                match e {
                    0 => ce,
                    1 => arena.mul(RegionKind::Base, &[ce, x]),
                    _ => arena.mul(
                        RegionKind::Base,
                        &[
                            ce,
                            arena.pow(RegionKind::Base, x, arena.int(RegionKind::Base, e as i64)),
                        ],
                    ),
                }
            })
            .collect();
        MPoly::from_dag(
            arena,
            arena.add(RegionKind::Base, &terms),
            &[x],
            Ordering::Lex,
        )
        .unwrap()
    }

    #[test]
    fn nonmonic_resultant_values() {
        let arena = Arena::new(4);
        let a = dense(&arena, &[1, 3, 2]); // 2x^2 + 3x + 1
        let b = dense(&arena, &[3, 4]); // 4x + 3
        assert_eq!(
            resultant_univariate(&a, &b, 0, &arena).as_small_int(),
            Some(-2)
        );
        let c = dense(&arena, &[-2, 1, 3]); // 3x^2 + x - 2
        let d = dense(&arena, &[1, 6]); // 6x + 1
                                        // A(-1/6) * lc(B)^2
                                        // A = (3x+? ) roots 2/3 and -1: A(-1/6) = 3/36 - 1/6 - 2 = 1/12 - 2/12 - 24/12 = -25/12
                                        // res = (-1)^2 * 6^2 * (-25/12) = -75
        assert_eq!(
            resultant_univariate(&c, &d, 0, &arena).as_small_int(),
            Some(-75)
        );
        let disc = discriminant(&a, 0, &arena);
        assert_eq!(disc.coeffs[0].as_small_int(), Some(1));
        let disc = discriminant(&c, 0, &arena);
        assert_eq!(disc.coeffs[0].as_small_int(), Some(1 + 24));
    }
}

#[cfg(test)]
mod quad_resultant_tests {
    use super::*;
    use crate::ctx::Ordering;
    use zym_core::{ExprId, RegionKind};

    #[test]
    fn general_quadratic_resultant_is_divisible() {
        let arena = Arena::new(4);
        let vars = ["x", "a", "b", "c"];
        let gens: Vec<ExprId> = vars
            .iter()
            .map(|v| arena.intern_sym(RegionKind::Base, arena.symbol(v)))
            .collect();
        let p = arena.add(
            RegionKind::Base,
            &[
                arena.mul(
                    RegionKind::Base,
                    &[
                        gens[1],
                        arena.pow(RegionKind::Base, gens[0], arena.int(RegionKind::Base, 2)),
                    ],
                ),
                arena.mul(RegionKind::Base, &[gens[2], gens[0]]),
                gens[3],
            ],
        );
        let dp = arena.add(
            RegionKind::Base,
            &[
                arena.mul(
                    RegionKind::Base,
                    &[arena.int(RegionKind::Base, 2), gens[1], gens[0]],
                ),
                gens[2],
            ],
        );
        let pm = MPoly::from_dag(&arena, p, &gens, Ordering::Lex).unwrap();
        let dpm = MPoly::from_dag(&arena, dp, &gens, Ordering::Lex).unwrap();
        let r = resultant(&pm, &dpm, 0, &arena);
        let expected = arena.mul(
            RegionKind::Base,
            &[
                gens[1],
                arena.sub(
                    RegionKind::Base,
                    arena.mul(
                        RegionKind::Base,
                        &[arena.int(RegionKind::Base, 4), gens[1], gens[3]],
                    ),
                    arena.pow(RegionKind::Base, gens[2], arena.int(RegionKind::Base, 2)),
                ),
            ],
        );
        let em = MPoly::from_dag(&arena, expected, &gens, Ordering::Lex).unwrap();
        assert_eq!(
            r.to_dag(&arena, RegionKind::Base, &gens),
            em.to_dag(&arena, RegionKind::Base, &gens)
        );
        let d = discriminant(&pm, 0, &arena);
        let expected_disc = MPoly::from_dag(
            &arena,
            arena.sub(
                RegionKind::Base,
                arena.pow(RegionKind::Base, gens[2], arena.int(RegionKind::Base, 2)),
                arena.mul(
                    RegionKind::Base,
                    &[arena.int(RegionKind::Base, 4), gens[1], gens[3]],
                ),
            ),
            &gens,
            Ordering::Lex,
        )
        .unwrap();
        assert_eq!(
            d.to_dag(&arena, RegionKind::Base, &gens),
            expected_disc.to_dag(&arena, RegionKind::Base, &gens)
        );
    }
}

#[cfg(test)]
mod fast_path_tests {
    use super::*;

    fn ci(v: i128) -> Vec<Integer> {
        v.to_string()
            .split(' ')
            .map(|s| Integer::from(s.parse::<i128>().unwrap()))
            .collect()
    }

    fn from_i128s(v: &[i128]) -> Vec<Integer> {
        v.iter().map(|&x| Integer::from(x)).collect()
    }

    #[test]
    fn prs_matches_bareiss_determinant() {
        let cases: &[(&[i128], &[i128])] = &[
            (&[1, 3, 2], &[3, 4]),
            (&[-2, 1, 3], &[1, 6]),
            (&[1, -4, -4, 1, 1], &[1, 2, 3]),
            (
                &[3, -5, 2, 4, -7, 1, -3, 2, 1],
                &[-7, 2, -3, 6, 1, -2, 4, -1, 3],
            ),
            (&[1, 0, -1], &[1, -1]),
            (&[1, -1], &[1, 0, 1]),
            (&[5], &[1, 2, 3, 4]),
            (&[0, 0, 1], &[2, 0, 3, 1]),
        ];
        for (f, g) in cases {
            let fv = from_i128s(f);
            let gv = from_i128s(g);
            let rec = zresultant_univariate(&fv, &gv);
            let det = zresultant_det(&fv, &gv);
            assert_eq!(rec, det, "f={f:?} g={g:?}");
        }
        // Exact derivative pairs from the benchmark fixtures exercise the
        // recursive path where the pseudo-remainder degree drops by more than
        // one per step.
        let fixtures: &[&[i128]] = &[
            &[-3, 1, 4, 0, -5, 0, 1],
            &[7, 1, -1, 0, 2, 0, -3, 0, 1],
            &[40320, -109584, 118124, -67284, 22449, -4536, 546, -36, 1],
            &[1, -4, -4, 1, 1],
        ];
        for f in fixtures {
            let fv = from_i128s(f);
            let dv: Vec<Integer> = fv
                .iter()
                .enumerate()
                .skip(1)
                .map(|(i, c)| c * Integer::from(i as u32))
                .collect();
            let rec = zresultant_univariate(&fv, &dv);
            let det = zresultant_det(&fv, &dv);
            assert_eq!(rec, det, "derivative pair f={f:?}");
        }
        // Deterministic fuzz over small coefficients and mixed degrees.
        let mut state = 0x1234_5678_9abc_def0u64;
        let next = |state: &mut u64| -> i128 {
            *state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((*state >> 33) as i128 % 19) - 9
        };
        for round in 0..400 {
            let m = 1 + (next(&mut state).unsigned_abs() % 8) as usize;
            let n = 1 + (next(&mut state).unsigned_abs() % 8) as usize;
            let fv: Vec<Integer> = (0..=m).map(|_| Integer::from(next(&mut state))).collect();
            let gv: Vec<Integer> = (0..=n).map(|_| Integer::from(next(&mut state))).collect();
            let fv = ztrim_int(fv);
            let gv = ztrim_int(gv);
            let rec = zresultant_univariate(&fv, &gv);
            let det = zresultant_det(&fv, &gv);
            assert_eq!(rec, det, "fuzz round {round}");
        }
        let _ = ci(0);
    }
}

#[cfg(test)]
mod bivariate_tests {
    use super::*;

    #[test]
    fn newton_interpolation_recovers_polynomials() {
        // P(y) = y^3 - 2y + 5 sampled at 0..=4.
        let p = |y: i128| y * y * y - 2 * y + 5;
        let values: Vec<Integer> = (0..=4).map(|i| Integer::from(p(i))).collect();
        assert_eq!(
            interpolate_newton(&values, 0),
            vec![
                Integer::from(5),
                Integer::from(-2),
                Integer::from(0),
                Integer::from(1),
            ]
        );
        // Same polynomial sampled at -3..=3.
        let values: Vec<Integer> = (-3..=3).map(|i| Integer::from(p(i))).collect();
        assert_eq!(
            interpolate_newton(&values, -3),
            vec![
                Integer::from(5),
                Integer::from(-2),
                Integer::from(0),
                Integer::from(1),
            ]
        );
    }

    fn z(v: &[i128]) -> Vec<Integer> {
        v.iter().map(|&x| Integer::from(x)).collect()
    }

    #[test]
    fn small_bivariate_resultants_match_sympy() {
        let cases: &[(Vec<Vec<Integer>>, Vec<Vec<Integer>>, Vec<Integer>)] = &[
            // res_x(x - y, x - 2y) = -y
            (
                vec![z(&[0, -1]), z(&[1])],
                vec![z(&[0, -2]), z(&[1])],
                z(&[0, -1]),
            ),
            // res_x(x^2 - y, x - y) = y^2 - y
            (
                vec![z(&[0, -1]), vec![], z(&[1])],
                vec![z(&[0, -1]), z(&[1])],
                z(&[0, -1, 1]),
            ),
            // res_x(x^2 y + 1, x y - 1) = y^2 + y
            (
                vec![z(&[1]), vec![], z(&[0, 1])],
                vec![z(&[-1]), z(&[0, 1])],
                z(&[0, 1, 1]),
            ),
            // res_x(x^2 + y, x y + 1) = y^3 + 1
            (
                vec![z(&[0, 1]), vec![], z(&[1])],
                vec![z(&[1]), z(&[0, 1])],
                z(&[1, 0, 0, 1]),
            ),
        ];
        for (i, (f, g, want)) in cases.iter().enumerate() {
            let got = zresultant_bivariate(f, g);
            assert_eq!(&got, want, "case {i}");
        }
    }

    #[test]
    fn simple_bivariate_resultants() {
        // Exact reference for the benchmark pair, obtained from SymPy:
        // R(y) has degree 25 and R(5) = 682989035855219656.
        // f = x^5 + x^3 y^2 - 2 x y^4 + y^5 + x^2 + 3y - 1
        let f: Vec<Vec<Integer>> = vec![
            vec![
                Integer::from(-1),
                Integer::from(3),
                Integer::from(0),
                Integer::from(0),
                Integer::from(0),
                Integer::from(1),
            ], // x^0
            vec![
                Integer::from(0),
                Integer::from(0),
                Integer::from(0),
                Integer::from(0),
                Integer::from(-2),
            ], // x^1
            vec![Integer::from(1)],                                     // x^2
            vec![Integer::from(0), Integer::from(0), Integer::from(1)], // x^3
            vec![],                                                     // x^4
            vec![Integer::from(1)],                                     // x^5
        ];
        // g = y x^4 + 2 x^3 - y^3 x + y^4 + y x - 2
        let g: Vec<Vec<Integer>> = vec![
            vec![
                Integer::from(-2),
                Integer::from(0),
                Integer::from(0),
                Integer::from(0),
                Integer::from(1),
            ], // x^0
            vec![
                Integer::from(0),
                Integer::from(1),
                Integer::from(0),
                Integer::from(-1),
            ], // x^1
            vec![],                                   // x^2
            vec![Integer::from(2)],                   // x^3
            vec![Integer::from(0), Integer::from(1)], // x^4
        ];
        let r = zresultant_bivariate(&f, &g);
        assert_eq!(r.len(), 26, "degree 25");
        let eval5: Integer = r
            .iter()
            .rev()
            .fold(Integer::from(0), |acc, c| acc * Integer::from(5) + c);
        assert_eq!(eval5, Integer::from(682989035855219656i128));
    }
}

#[cfg(test)]
mod bivariate_node_tests {
    use super::*;

    fn eval_poly(c: &[Vec<Integer>], y: i128) -> Vec<Integer> {
        let yv = Integer::from(y);
        c.iter().map(|row| poly_eval_int(row, &yv)).collect()
    }

    #[test]
    fn univariate_node_values_match_sympy() {
        let f: Vec<Vec<Integer>> = vec![
            vec![
                Integer::from(-1),
                Integer::from(3),
                Integer::from(0),
                Integer::from(0),
                Integer::from(0),
                Integer::from(1),
            ],
            vec![
                Integer::from(0),
                Integer::from(0),
                Integer::from(0),
                Integer::from(0),
                Integer::from(-2),
            ],
            vec![Integer::from(1)],
            vec![Integer::from(0), Integer::from(0), Integer::from(1)],
            vec![],
            vec![Integer::from(1)],
        ];
        let g: Vec<Vec<Integer>> = vec![
            vec![
                Integer::from(-2),
                Integer::from(0),
                Integer::from(0),
                Integer::from(0),
                Integer::from(1),
            ],
            vec![
                Integer::from(0),
                Integer::from(1),
                Integer::from(0),
                Integer::from(-1),
            ],
            vec![],
            vec![Integer::from(2)],
            vec![Integer::from(0), Integer::from(1)],
        ];
        for (y0, expect) in [
            (0i128, -224i128),
            (1, -1672),
            (2, 260440480),
            (5, 682989035855219656),
        ] {
            let fe = eval_poly(&f, y0);
            let ge = eval_poly(&g, y0);
            let want = Integer::from(expect);
            let got = zresultant_univariate(&fe, &ge);
            let det = zresultant_det(&fe, &ge);
            assert_eq!(det, want, "bareiss node y={y0}");
            assert_eq!(got, want, "recursive node y={y0}");
        }
    }
}
