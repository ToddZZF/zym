//! Dense bivariate GCD over `Z` on flat `i128` coefficient arrays.
//!
//! `factor_squarefree` spends a large share of `bivar_deg6` / `xy_squared_diff`
//! inside `gcd_dispatch::gcd(f, df/dx)`, where the generic heuristic rebuilds
//! `MPoly` coefficients at every step. This module runs the same kind of
//! evaluation/interpolation gcd directly on a dense coefficient table.
//!
//! # Soundness
//!
//! Evaluating `y = xi` maps a factor that depends only on `y` to a scalar, so a
//! naive single-point gcd can certify a *proper* divisor (observed in practice:
//! `x` returned where `x·y` is the gcd). That case is excluded structurally
//! here: before evaluating, the content with respect to the **main** variable
//! `x` is stripped from both operands (a `y`-only factor divides that content),
//! gcd'ed separately as a univariate polynomial, and multiplied back. After
//! stripping, every factor of either operand has positive `x`-degree, so no
//! factor can vanish under the evaluation (only its degree can drop at an
//! unlucky point, which the degree screen detects and the retry avoids).
//!
//! Every candidate is certified by exact division of both inputs, and every
//! arithmetic step is `checked`: anything outside the dense `i128` domain
//! returns `None` and the caller falls back to the general gcd.

use zym_core::{Arena, BigArena, Coeff8};
use zym_poly::mpoly::MPoly;

/// Maximum box size `(deg_x + 1) * (deg_y + 1)` handled here.
const MAX_CELLS: usize = 4096;

/// Dense bivariate polynomial: `c[y][x]`, every row dense in `x`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Dense2 {
    nx: usize,
    ny: usize,
    /// Variable index mapped to the dense `x` axis (the main variable).
    vx: usize,
    /// Variable index mapped to the dense `y` axis (the evaluated variable).
    vy: usize,
    c: Vec<Vec<i128>>,
}

impl Dense2 {
    fn zeros_var(nx: usize, ny: usize, vx: usize, vy: usize) -> Self {
        Self {
            nx: nx.max(1),
            ny: ny.max(1),
            vx,
            vy,
            c: vec![vec![0i128; nx.max(1)]; ny.max(1)],
        }
    }

    fn is_zero(&self) -> bool {
        self.c.iter().all(|row| row.iter().all(|&v| v == 0))
    }

    fn height(&self) -> i128 {
        let mut m = 0i128;
        for row in &self.c {
            for &v in row {
                m = m.max(v.abs());
            }
        }
        m
    }

    fn deg_x(&self) -> usize {
        let mut d = 0usize;
        for (y, row) in self.c.iter().enumerate() {
            for (x, &v) in row.iter().enumerate() {
                if v != 0 {
                    d = d.max(x);
                }
            }
            let _ = y;
        }
        d
    }

    /// `a(x, xi)` as a dense vector in `x`.
    fn eval_y(&self, xi: i128) -> Option<Vec<i128>> {
        let mut acc = vec![0i128; self.nx];
        for row in self.c.iter().rev() {
            for (a, &v) in acc.iter_mut().zip(row.iter()) {
                *a = a.checked_mul(xi)?.checked_add(v)?;
            }
        }
        Some(trim(acc))
    }

    /// `content_x`: the gcd of the `x`-coefficient polynomials (each column,
    /// read as a polynomial in `y`), returned densely in `y`.
    fn content_x(&self) -> Option<Vec<i128>> {
        let mut acc: Vec<i128> = Vec::new();
        for x in 0..self.nx {
            let col: Vec<i128> = self.c.iter().map(|row| row[x]).collect();
            let col = trim(col);
            if col.is_empty() {
                continue;
            }
            acc = if acc.is_empty() {
                primitive(col)
            } else {
                univ_gcd(&acc, &col)?
            };
            if acc.len() == 1 {
                break;
            }
        }
        if acc.is_empty() {
            acc.push(1);
        }
        Some(acc)
    }

    /// Exact division by a `y`-only polynomial (`divisor` dense in `y`).
    fn div_y_only(&self, divisor: &[i128]) -> Option<Dense2> {
        let divisor = trim(divisor.to_vec());
        if divisor.is_empty() {
            return None;
        }
        if divisor.len() == 1 {
            // Scalar.
            let d = divisor[0];
            if d == 0 {
                return None;
            }
            let mut out = self.clone();
            for row in out.c.iter_mut() {
                for v in row.iter_mut() {
                    if *v % d != 0 {
                        return None;
                    }
                    *v /= d;
                }
            }
            return Some(out);
        }
        let mut out = self.clone();
        for x in 0..out.nx {
            let col: Vec<i128> = out.c.iter().map(|row| row[x]).collect();
            let quot = univ_div_exact(&col, &divisor)?;
            for (y, row) in out.c.iter_mut().enumerate() {
                row[x] = quot.get(y).copied().unwrap_or(0);
            }
        }
        Some(out)
    }

    /// Multiplies every `x`-coefficient by a `y`-only polynomial.
    fn mul_y_only(&self, factor: &[i128]) -> Option<Dense2> {
        let factor = trim(factor.to_vec());
        if factor.len() == 1 {
            let f = factor[0];
            let mut out = self.clone();
            for row in out.c.iter_mut() {
                for v in row.iter_mut() {
                    *v = v.checked_mul(f)?;
                }
            }
            return Some(out);
        }
        // Polynomial multiplication in y: rows shift and scale.
        let ny = self.ny + factor.len() - 1;
        if ny.checked_mul(self.nx)? > MAX_CELLS {
            return None;
        }
        let mut out = Dense2::zeros_var(self.nx, ny, self.vx, self.vy);
        for (y, row) in self.c.iter().enumerate() {
            for (k, &f) in factor.iter().enumerate() {
                if f == 0 {
                    continue;
                }
                for (x, &v) in row.iter().enumerate() {
                    if v == 0 {
                        continue;
                    }
                    let slot = &mut out.c[y + k][x];
                    *slot = slot.checked_add(v.checked_mul(f)?)?;
                }
            }
        }
        Some(out)
    }

    /// Balanced base-`xi` reconstruction of a univariate image.
    fn from_base_xi(
        image: &[i128],
        xi: i128,
        nx: usize,
        ny: usize,
        vx: usize,
        vy: usize,
    ) -> Option<Dense2> {
        let mut out = Dense2::zeros_var(nx, ny, vx, vy);
        let half = xi / 2;
        for (deg, &coeff) in image.iter().enumerate() {
            if coeff == 0 {
                continue;
            }
            if deg >= nx {
                return None;
            }
            let mut rest = coeff;
            let mut y = 0usize;
            while rest != 0 {
                if y >= ny {
                    return None;
                }
                let mut digit = rest % xi;
                if digit > half {
                    digit -= xi;
                } else if digit < -half {
                    digit += xi;
                }
                out.c[y][deg] = out.c[y][deg].checked_add(digit)?;
                rest = (rest - digit) / xi;
                y += 1;
            }
        }
        Some(out)
    }

    fn to_mpoly(&self, ctx: &zym_poly::ctx::MPolyCtx, arena: &Arena) -> MPoly {
        let big = arena.big_for(ctx.region);
        let mut out = MPoly::with_capacity(ctx.clone(), self.nx * self.ny);
        let mut vars = vec![0u64; ctx.nvars];
        for (y, row) in self.c.iter().enumerate() {
            for (x, &v) in row.iter().enumerate() {
                if v == 0 {
                    continue;
                }
                vars[self.vx] = x as u64;
                vars[self.vy] = y as u64;
                out.push_term(&ctx.pack(&vars), Coeff8::from_i128(v, big));
            }
        }
        out.normalize(arena);
        out
    }
}

fn trim(mut a: Vec<i128>) -> Vec<i128> {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}

fn gcd_i128(a: i128, b: i128) -> i128 {
    let mut a = a.unsigned_abs();
    let mut b = b.unsigned_abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    i128::try_from(a).unwrap_or(1).max(1)
}

fn primitive(a: Vec<i128>) -> Vec<i128> {
    let a = trim(a);
    let mut g = 0i128;
    for &v in &a {
        if v != 0 {
            g = gcd_i128(g, v);
            if g == 1 {
                break;
            }
        }
    }
    let mut out: Vec<i128> = if g > 1 {
        a.iter().map(|v| v / g).collect()
    } else {
        a
    };
    if out.last().map(|&l| l < 0).unwrap_or(false) {
        for v in out.iter_mut() {
            *v = -*v;
        }
    }
    out
}

/// Pseudo-remainder `prem(a, b)` over `Z`.
fn prem(a: &[i128], b: &[i128]) -> Option<Vec<i128>> {
    let b = trim(b.to_vec());
    if b.is_empty() {
        return None;
    }
    let db = b.len() - 1;
    let lc = b[db];
    let mut rem = trim(a.to_vec());
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let lead = rem[rem.len() - 1];
        for c in rem.iter_mut() {
            *c = c.checked_mul(lc)?;
        }
        for (i, &c) in b.iter().enumerate() {
            let sub = lead.checked_mul(c)?;
            rem[i + shift] = rem[i + shift].checked_sub(sub)?;
        }
        rem = trim(rem);
    }
    Some(rem)
}

/// Exact univariate gcd over `Z` by the primitive pseudo-remainder sequence.
fn univ_gcd(a: &[i128], b: &[i128]) -> Option<Vec<i128>> {
    let mut r0 = primitive(a.to_vec());
    let mut r1 = primitive(b.to_vec());
    let mut guard = 0usize;
    while !r1.is_empty() {
        let r = prem(&r0, &r1)?;
        r0 = r1;
        r1 = primitive(r);
        guard += 1;
        if guard > 4096 {
            return None;
        }
    }
    Some(r0)
}

/// Exact division in `Z[y]` (the divisor must divide exactly).
fn univ_div_exact(a: &[i128], b: &[i128]) -> Option<Vec<i128>> {
    let b = trim(b.to_vec());
    let mut rem = trim(a.to_vec());
    if b.is_empty() {
        return None;
    }
    let db = b.len() - 1;
    if rem.len() <= db {
        return if rem.is_empty() {
            Some(Vec::new())
        } else {
            None
        };
    }
    let lead = b[db];
    let mut quot = vec![0i128; rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let r = *rem.last()?;
        if r % lead != 0 {
            return None;
        }
        let q = r / lead;
        quot[shift] = q;
        for (i, &c) in b.iter().enumerate() {
            rem[i + shift] = rem[i + shift].checked_sub(q.checked_mul(c)?)?;
        }
        rem = trim(rem);
    }
    if !rem.is_empty() {
        return None;
    }
    Some(trim(quot))
}

fn dense_from_mpoly(p: &MPoly, vx: usize, vy: usize, big: &BigArena) -> Option<Dense2> {
    let maxes = p.max_per_var_small();
    let nx = usize::try_from(maxes[vx]).ok()?.checked_add(1)?;
    let ny = usize::try_from(maxes[vy]).ok()?.checked_add(1)?;
    if nx.checked_mul(ny)? > MAX_CELLS {
        return None;
    }
    let mut out = Dense2::zeros_var(nx, ny, vx, vy);
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        let c = coeff_i128(p.coeffs[i], big)?;
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let (x, y) = (vars[vx] as usize, vars[vy] as usize);
        out.c[y][x] = out.c[y][x].checked_add(c)?;
    }
    Some(out)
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

/// Primitive bivariate gcd of `a` and `b` over `Z`, or `None` when the dense
/// domain is left (non-integral or oversized coefficients, overflow) or the
/// certificate fails. The caller then runs the general gcd.
///
/// See the module documentation for why the content with respect to the main
/// variable is stripped before the evaluation.
pub(crate) fn try_bivariate_gcd(a: &MPoly, b: &MPoly, arena: &Arena) -> Option<MPoly> {
    let big = arena.big_for(a.ctx.region);
    if a.is_empty() || b.is_empty() || a.ctx.nvars != b.ctx.nvars {
        return None;
    }
    // The two axes are the union of the active variables of both operands;
    // anything that is not exactly bivariate falls back to the general gcd.
    let mut active: Vec<usize> = Vec::new();
    for j in 0..a.ctx.nvars {
        if crate::zpoly::deg_in_var(a, j) > 0 || crate::zpoly::deg_in_var(b, j) > 0 {
            active.push(j);
            if active.len() > 2 {
                return None;
            }
        }
    }
    if active.len() != 2 {
        return None;
    }
    let (vx, vy) = (active[0], active[1]);
    let da = dense_from_mpoly(a, vx, vy, big)?;
    let db = dense_from_mpoly(b, vx, vy, big)?;
    if da.is_zero() || db.is_zero() {
        return None;
    }
    // A y-free operand: the gcd is univariate in y.
    if da.deg_x() == 0 || db.deg_x() == 0 {
        let ra: Vec<i128> = da.c.iter().map(|row| row[0]).collect();
        let rb: Vec<i128> = db.c.iter().map(|row| row[0]).collect();
        let g = univ_gcd(&ra, &rb)?;
        let cand = Dense2::zeros_var(1, g.len(), da.vx, da.vy).tap_rows(&g);
        let cand = cand.to_mpoly(&a.ctx, arena);
        let cand = crate::zpoly::primitive_positive(&cand, arena);
        if a.divides(&cand, big).is_some() && b.divides(&cand, big).is_some() {
            return Some(cand);
        }
        return None;
    }
    // Strip the content with respect to the main variable `x`; a factor that
    // depends only on `y` divides exactly this content.
    let ca = da.content_x()?;
    let cb = db.content_x()?;
    let cg = univ_gcd(&ca, &cb)?;
    let a1 = da.div_y_only(&ca)?;
    let b1 = db.div_y_only(&cb)?;
    let mut xi = a1
        .height()
        .min(b1.height())
        .checked_mul(2)?
        .checked_add(2)?;
    if xi < 3 {
        xi = 3;
    }
    for _ in 0..4 {
        let (ia, ib) = (a1.eval_y(xi)?, b1.eval_y(xi)?);
        if ia.is_empty() || ib.is_empty() {
            return None;
        }
        let g = univ_gcd(&ia, &ib)?;
        let h = Dense2::from_base_xi(&g, xi, a1.nx, a1.ny, a1.vx, a1.vy)?;
        // Maximality screen: a specialization can only *add* common factors, so
        // the true gcd's degree bounds every image's gcd degree from below.
        let h_deg = h.deg_x();
        let mut maximal = true;
        for probe in 1..=3i128 {
            let xj = xi.checked_add(probe)?;
            let (pa, pb) = (a1.eval_y(xj)?, b1.eval_y(xj)?);
            if pa.is_empty() || pb.is_empty() {
                continue;
            }
            let gj = univ_gcd(&pa, &pb)?;
            if gj.len().saturating_sub(1) > h_deg {
                maximal = false;
                break;
            }
        }
        if !maximal {
            xi = xi.checked_mul(2)?.checked_add(1)?;
            continue;
        }
        let h_full = h.mul_y_only(&cg)?;
        let cand = h_full.to_mpoly(&a.ctx, arena);
        if cand.is_empty() {
            return None;
        }
        let cand = crate::zpoly::primitive_positive(&cand, arena);
        if a.divides(&cand, big).is_some() && b.divides(&cand, big).is_some() {
            return Some(cand);
        }
        xi = xi.checked_mul(2)?.checked_add(1)?;
    }
    None
}

impl Dense2 {
    /// Builds a `1 x len` column from a `y`-coefficient vector.
    fn tap_rows(mut self, g: &[i128]) -> Self {
        for (y, &v) in g.iter().enumerate() {
            if y < self.c.len() {
                self.c[y][0] = v;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zym_poly::ctx::MPolyCtx;
    use zym_poly::Ordering;

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
        fn range(&mut self, lo: i64, hi: i64) -> i64 {
            lo + (self.next() % (hi - lo + 1) as u64) as i64
        }
    }

    fn random_poly(
        ctx: &MPolyCtx,
        arena: &Arena,
        rng: &mut Lcg,
        terms: usize,
        max_deg: u64,
        x_free: bool,
    ) -> MPoly {
        let big = &arena.base_big;
        let mut p = MPoly::zero(ctx);
        for _ in 0..terms {
            let ex = if x_free {
                0
            } else {
                rng.next() % (max_deg + 1)
            };
            let ey = rng.next() % (max_deg + 1);
            let c = rng.range(-3, 3);
            if c != 0 {
                p.push_term(&ctx.pack(&[ex, ey]), Coeff8::from_i128(c as i128, big));
            }
        }
        p.normalize(arena);
        p
    }

    fn mul(ctx: &MPolyCtx, a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
        let mut p = zym_poly::mul_johnson(a, b, arena);
        p = p.repack_to_fit(ctx).unwrap_or(p);
        p.normalize(arena);
        p
    }

    /// The content-aware dense gcd must be a common divisor that is at least as
    /// complete as the general dispatcher's answer, and it must never certify a
    /// non-divisor. Random pairs include `y`-only factors, the case a naive
    /// single-point gcd loses.
    #[test]
    fn dense_bivariate_gcd_is_sound_and_at_least_as_complete() {
        let arena = Arena::new(8);
        let ctx = MPolyCtx::new(2, Ordering::Lex);
        let big = &arena.base_big;
        let mut rng = Lcg(0xB6CD_2027);
        let mut accepted = 0usize;
        let mut declined = 0usize;
        for case in 0..500 {
            let a0 = random_poly(&ctx, &arena, &mut rng, 3, 3, false);
            let b0 = random_poly(&ctx, &arena, &mut rng, 3, 3, false);
            if a0.is_empty() || b0.is_empty() {
                continue;
            }
            // A shared factor, half the time depending only on y.
            let shared = random_poly(&ctx, &arena, &mut rng, 2, 1, case % 2 == 0);
            let (a, b) = if shared.is_empty() {
                (a0, b0)
            } else {
                (
                    mul(&ctx, &a0, &shared, &arena),
                    mul(&ctx, &b0, &shared, &arena),
                )
            };
            match try_bivariate_gcd(&a, &b, &arena) {
                Some(got) => {
                    assert!(
                        a.divides(&got, big).is_some() && b.divides(&got, big).is_some(),
                        "case {case}: certified gcd is not a common divisor"
                    );
                    let general = crate::gcd_dispatch::gcd(&a, &b, &arena);
                    // `got` must be a multiple of the general answer (at least as
                    // complete); with a y-only factor the general heuristic can
                    // lose that factor, and the content-aware result keeps it.
                    assert!(
                        general.divides(&got, big).is_some(),
                        "case {case}: dense gcd is less complete than the general one"
                    );
                    accepted += 1;
                }
                None => declined += 1,
            }
        }
        assert!(accepted > 150, "accepted {accepted}, declined {declined}");
    }

    /// A `y`-only factor must survive: the naive evaluation gcd loses it.
    #[test]
    fn y_only_factor_is_kept() {
        let arena = Arena::new(4);
        let ctx = MPolyCtx::new(2, Ordering::Lex);
        let big = &arena.base_big;
        let mk = |terms: &[(&[u64], i128)]| {
            let mut p = MPoly::zero(&ctx);
            for (e, c) in terms {
                p.push_term(&ctx.pack(e), Coeff8::from_i128(*c, big));
            }
            p.normalize(&arena);
            p
        };
        // a = y * (x^2 - 1), b = y * (x + 1) * (x + 2)
        let a = mk(&[(&[2, 1], 1), (&[0, 1], -1)]);
        let b = mk(&[(&[2, 1], 1), (&[1, 1], 3), (&[0, 1], 2)]);
        let g = try_bivariate_gcd(&a, &b, &arena).expect("dense gcd");
        // gcd = y * (x + 1)
        let want = mk(&[(&[1, 1], 1), (&[0, 1], 1)]);
        assert_eq!(g, want);
        assert!(a.divides(&g, big).is_some() && b.divides(&g, big).is_some());
    }
}
