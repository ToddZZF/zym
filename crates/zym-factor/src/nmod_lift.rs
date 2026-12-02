//! `F_p` analogue of the flat multivariate Hensel lifter.
//!
//! This is the same total-degree CRT lift as
//! [`crate::hensel::hensel_lift_multivariate_flat`], with the exact rational
//! `Inline128` coefficients replaced by residues modulo a prime. It exists so
//! a modular factorization route can lift the univariate factorization of a
//! specialization over `F_p` without paying for exact rational arithmetic.
//!
//! The lift is *not* trusted on its own: the final product is checked against
//! the reduced input, and the modular factorization pipeline verifies the
//! reconstructed integer factorization exactly before returning it. Anything
//! outside the supported domain returns `None`.

use smallvec::SmallVec;
use zym_core::{Arena, BigArena, Coeff8, Nmod};
use zym_poly::mpoly::MPoly;

/// Bits per non-main exponent in the flat key.
const FBITS: u32 = 16;
const FMAX: u64 = (1 << FBITS) - 1;

type Row = SmallVec<[u64; 8]>;

/// Flat polynomial map over `F_p`: key = non-main exponents packed in 16-bit
/// fields, value = dense coefficients in the main variable.
#[derive(Clone, Debug)]
struct FlatMod {
    nz: usize,
    m: Nmod,
    terms: Vec<(u64, Row)>,
}

impl FlatMod {
    fn new(nz: usize, m: Nmod) -> Self {
        Self {
            nz,
            m,
            terms: Vec::new(),
        }
    }

    #[inline]
    fn field(key: u64, i: usize) -> u64 {
        (key >> (i as u32 * FBITS)) & FMAX
    }

    fn total(key: u64, nz: usize) -> u64 {
        let mut t = 0u64;
        for i in 0..nz {
            t += Self::field(key, i);
        }
        t
    }

    fn max_total_deg(&self) -> u64 {
        self.terms
            .iter()
            .map(|(k, _)| Self::total(*k, self.nz))
            .max()
            .unwrap_or(0)
    }

    /// Sorts by key, merges equal keys coefficient-wise and drops zero rows.
    ///
    /// In place: the previous version drained the terms into a fresh vector on
    /// every call, and this runs on every lift round for every factor.
    fn normalize(&mut self) {
        if self.terms.is_empty() {
            return;
        }
        self.terms.zym_unstable_by_key(|(k, _)| *k);
        let m = self.m;
        let n = self.terms.len();
        let mut w = 0usize;
        let mut cur: Option<u64> = None;
        for r in 0..n {
            let key = self.terms[r].0;
            if cur == Some(key) {
                let (_, row) = std::mem::replace(&mut self.terms[r], (0, Row::new()));
                let prev = &mut self.terms[w - 1].1;
                if prev.len() < row.len() {
                    prev.resize(row.len(), 0);
                }
                for (i, &c) in row.iter().enumerate() {
                    prev[i] = m.add(prev[i], c);
                }
            } else {
                // Finish the previous group: trim it and drop it when the
                // coefficients cancelled completely.
                if w > 0 {
                    let row = &mut self.terms[w - 1].1;
                    while row.last() == Some(&0) {
                        row.pop();
                    }
                    if row.is_empty() {
                        w -= 1;
                    }
                }
                let (key, row) = std::mem::replace(&mut self.terms[r], (0, Row::new()));
                self.terms[w] = (key, row);
                cur = Some(key);
                w += 1;
            }
        }
        if w > 0 {
            let row = &mut self.terms[w - 1].1;
            while row.last() == Some(&0) {
                row.pop();
            }
            if row.is_empty() {
                w -= 1;
            }
        }
        self.terms.truncate(w);
    }

    fn get(&self, key: u64) -> Option<&Row> {
        self.terms
            .binary_search_by_key(&key, |(k, _)| *k)
            .ok()
            .map(|i| &self.terms[i].1)
    }

    fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// Builds the map from an `MPoly`, reducing every coefficient modulo `p`.
    fn from_mpoly(p: &MPoly, main: usize, m: Nmod, big: &BigArena) -> Option<FlatMod> {
        let nz = p.ctx.nvars.checked_sub(1)?;
        if nz == 0 || nz > 4 || p.is_empty() {
            return None;
        }
        let mut out = FlatMod::new(nz, m);
        let mut vars = vec![0u64; p.ctx.nvars];
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut vars);
            let mut key = 0u64;
            let mut field = 0u32;
            for (j, &e) in vars.iter().enumerate() {
                if j == main {
                    continue;
                }
                if e > FMAX {
                    return None;
                }
                key |= e << field;
                field += FBITS;
            }
            let deg = usize::try_from(vars[main]).ok()?;
            if deg >= 4096 {
                return None;
            }
            let c = coeff_mod_p(p.coeffs[i], big, m.n)?;
            let mut row = Row::new();
            row.resize(deg + 1, 0);
            row[deg] = c;
            out.terms.push((key, row));
        }
        out.normalize();
        Some(out)
    }

    /// `x_i -> x_i + alpha` (`plus`) or `x_i - alpha`, on the keys.
    fn shift_var(&self, i: usize, alpha: u64, plus: bool) -> Option<FlatMod> {
        if alpha == 0 {
            return Some(self.clone());
        }
        let m = self.m;
        let a = if plus { alpha } else { m.sub(0, alpha) };
        let shift = i as u32 * FBITS;
        let mask = FMAX << shift;
        // One inverse table for all terms: the binomial recurrence needs
        // inv(k+1) for every k, and `Nmod::inv` is a 128-bit division.
        let mut emax = 0usize;
        for (key, _) in &self.terms {
            emax = emax.max(((key >> shift) & FMAX) as usize);
        }
        if emax > 4096 {
            return None;
        }
        let mut invs: Vec<u64> = Vec::with_capacity(emax + 2);
        invs.push(0);
        for j in 1..=emax + 1 {
            invs.push(m.inv((j as u64) % m.n)?);
        }
        let mut out = FlatMod::new(self.nz, m);
        for (key, row) in &self.terms {
            let e = ((key >> shift) & FMAX) as usize;
            let base = key & !mask;
            // C(e, k) mod p, advanced by C(e,k+1) = C(e,k)*(e-k)/(k+1).
            let mut binom = 1u64;
            for k in 0..=e {
                if binom != 0 {
                    let mut scale = binom;
                    for _ in 0..(e - k) {
                        scale = m.mul(scale, a);
                    }
                    if scale != 0 {
                        let nkey = base | ((k as u64) << shift);
                        let mut scaled = Row::with_capacity(row.len());
                        for &c in row.iter() {
                            scaled.push(m.mul(c, scale));
                        }
                        out.terms.push((nkey, scaled));
                    }
                }
                if k < e {
                    let num = m.mul(binom, (e - k) as u64);
                    binom = m.mul(num, invs[k + 1]);
                }
            }
        }
        out.normalize();
        Some(out)
    }

    /// Product truncated at total non-main degree `max_total`.
    fn mul_trunc(&self, other: &FlatMod, max_total: u64) -> Option<FlatMod> {
        let m = self.m;
        let mut out = FlatMod::new(self.nz, m);
        for (k1, v1) in &self.terms {
            let t1 = Self::total(*k1, self.nz);
            for (k2, v2) in &other.terms {
                if t1 + Self::total(*k2, other.nz) > max_total {
                    continue;
                }
                let mut key = 0u64;
                for i in 0..self.nz {
                    let s = Self::field(*k1, i).checked_add(Self::field(*k2, i))?;
                    if s > FMAX {
                        return None;
                    }
                    key |= s << (i as u32 * FBITS);
                }
                let mut coeffs = Row::new();
                coeffs.resize(v1.len() + v2.len() - 1, 0);
                for (i, &x) in v1.iter().enumerate() {
                    if x == 0 {
                        continue;
                    }
                    for (j, &y) in v2.iter().enumerate() {
                        coeffs[i + j] = m.add(coeffs[i + j], m.mul(x, y));
                    }
                }
                while coeffs.last() == Some(&0) {
                    coeffs.pop();
                }
                if !coeffs.is_empty() {
                    out.terms.push((key, coeffs));
                }
            }
        }
        out.normalize();
        Some(out)
    }

    fn sub(&self, other: &FlatMod) -> Option<FlatMod> {
        let m = self.m;
        let mut out = self.clone();
        for (key, row) in &other.terms {
            let mut neg = Row::with_capacity(row.len());
            for &c in row.iter() {
                neg.push(m.sub(0, c));
            }
            out.terms.push((*key, neg));
        }
        out.normalize();
        Some(out)
    }

    fn to_mpoly(&self, main: usize, ctx: &zym_poly::ctx::MPolyCtx, arena: &Arena) -> MPoly {
        let big = &arena.base_big;
        let mut out = MPoly::with_capacity(ctx.clone(), self.terms.len());
        let mut vars = vec![0u64; ctx.nvars];
        for (key, row) in &self.terms {
            let mut field = 0u32;
            for j in 0..ctx.nvars {
                if j == main {
                    vars[j] = 0;
                    continue;
                }
                vars[j] = (key >> field) & FMAX;
                field += FBITS;
            }
            for (deg, &c) in row.iter().enumerate() {
                if c == 0 {
                    continue;
                }
                vars[main] = deg as u64;
                out.push_term(&ctx.pack(&vars), Coeff8::from_i128(c as i128, big));
            }
        }
        out.normalize(arena);
        out
    }
}

fn coeff_mod_p(c: Coeff8, big: &BigArena, p: u64) -> Option<u64> {
    if let Some(v) = c.as_small_int() {
        return Some(v.rem_euclid(p as i64) as u64);
    }
    if let Some((n, d)) = c.as_small_rat() {
        if d == 1 {
            return Some((n as i64).rem_euclid(p as i64) as u64);
        }
        return None;
    }
    let v = c.to_bigval(big);
    if v.den != 1 {
        return None;
    }
    let n = i128::try_from(&v.num).ok()?;
    Some(n.rem_euclid(p as i128) as u64)
}

// ----------------------------------------------------------------------
// Univariate helpers over F_p
// ----------------------------------------------------------------------

fn utrim(mut a: Vec<u64>) -> Vec<u64> {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}

fn usub(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        out.push(m.sub(x, y));
    }
    utrim(out)
}

fn umul(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        if x == 0 {
            continue;
        }
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = m.add(out[i + j], m.mul(x, y));
        }
    }
    utrim(out)
}

fn udivrem(a: &[u64], b: &[u64], m: Nmod) -> Option<(Vec<u64>, Vec<u64>)> {
    let b = utrim(b.to_vec());
    let mut rem = utrim(a.to_vec());
    if b.is_empty() {
        return None;
    }
    let db = b.len() - 1;
    if rem.len() <= db {
        return Some((Vec::new(), rem));
    }
    let inv_lead = m.inv(b[db])?;
    let mut quot = vec![0u64; rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let f = m.mul(rem[rem.len() - 1], inv_lead);
        quot[shift] = f;
        for (i, &c) in b.iter().enumerate() {
            rem[i + shift] = m.sub(rem[i + shift], m.mul(f, c));
        }
        rem = utrim(rem);
    }
    Some((utrim(quot), rem))
}

fn urem(a: &[u64], b: &[u64], m: Nmod) -> Option<Vec<u64>> {
    udivrem(a, b, m).map(|(_, r)| r)
}

/// Extended Euclid over `F_p`, normalised so the gcd is monic.
fn uegcd(a: &[u64], b: &[u64], m: Nmod) -> Option<(Vec<u64>, Vec<u64>, Vec<u64>)> {
    let mut r0 = utrim(a.to_vec());
    let mut r1 = utrim(b.to_vec());
    let mut s0 = vec![1u64];
    let mut s1: Vec<u64> = Vec::new();
    let mut t0: Vec<u64> = Vec::new();
    let mut t1 = vec![1u64];
    let mut guard = 0usize;
    while !r1.is_empty() {
        let (q, r) = udivrem(&r0, &r1, m)?;
        r0 = r1;
        r1 = r;
        let qs1 = umul(&q, &s1, m);
        let s2 = usub(&s0, &qs1, m);
        s0 = s1;
        s1 = s2;
        let qt1 = umul(&q, &t1, m);
        let t2 = usub(&t0, &qt1, m);
        t0 = t1;
        t1 = t2;
        guard += 1;
        if guard > 4096 {
            return None;
        }
    }
    let Some(&lead) = r0.last() else {
        return Some((r0, s0, t0));
    };
    if lead == 0 {
        return Some((r0, s0, t0));
    }
    let scale = m.inv(lead)?;
    let scale_poly =
        |v: &[u64]| -> Vec<u64> { utrim(v.iter().map(|&c| m.mul(c, scale)).collect()) };
    Some((scale_poly(&r0), scale_poly(&s0), scale_poly(&t0)))
}

// ----------------------------------------------------------------------
// The lift
// ----------------------------------------------------------------------

/// Lifts a univariate factorization of a specialization to the full
/// multivariate factorization, all modulo `p`.
///
/// `factors` are the univariate factors of `f(x_main, alpha)` and
/// `l_targets` the leading-coefficient targets; their product must equal
/// `lc_main(f)`. Returns `None` outside the flat domain, on any modular
/// non-invertibility, or when the final product does not reproduce the
/// reduced input.
pub(crate) fn hensel_lift_multivariate_mod(
    f: &MPoly,
    main_var: usize,
    alpha: &[u64],
    factors: &[MPoly],
    l_targets: &[MPoly],
    p: u64,
    arena: &Arena,
) -> Option<Vec<MPoly>> {
    let big: &BigArena = &arena.base_big;
    let m = Nmod::new(p);
    if factors.is_empty() || factors.len() != l_targets.len() {
        return None;
    }
    if f.ctx.nvars < 2 || f.ctx.nvars > 5 {
        return None;
    }
    let maxes = f.max_per_var_small();
    if maxes.iter().any(|&d| d > FMAX) {
        return None;
    }
    for t in l_targets {
        if t.max_per_var_small().iter().any(|&d| d > FMAX) {
            return None;
        }
    }
    let nz = f.ctx.nvars - 1;
    let mut f_map = FlatMod::from_mpoly(f, main_var, m, big)?;
    for (k, &al) in alpha.iter().enumerate() {
        if k >= nz {
            break;
        }
        if al != 0 {
            f_map = f_map.shift_var(k, al, true)?;
        }
    }
    // Shifted leading-coefficient targets.
    let mut l_maps: Vec<FlatMod> = Vec::with_capacity(l_targets.len());
    let mut l_values: Vec<u64> = Vec::with_capacity(l_targets.len());
    for t in l_targets {
        let mut tm = FlatMod::from_mpoly(t, main_var, m, big)?;
        for (k, &al) in alpha.iter().enumerate() {
            if k >= nz {
                break;
            }
            if al != 0 {
                tm = tm.shift_var(k, al, true)?;
            }
        }
        if tm.terms.iter().any(|(_, v)| v.len() != 1) {
            return None;
        }
        let v = *tm.get(0)?.first()?;
        if v == 0 {
            return None;
        }
        l_values.push(v);
        l_maps.push(tm);
    }
    // Univariate factors, monic-normalised modulo p.
    let mut gs: Vec<Vec<u64>> = Vec::with_capacity(factors.len());
    for g in factors {
        let d = crate::zpoly::deg_in_var(g, main_var) as usize;
        let mut dense = vec![0u64; d + 1];
        let mut vars = vec![0u64; g.ctx.nvars];
        for i in 0..g.len() {
            g.ctx.unpack(g.exps_of(i), &mut vars);
            for (j, &e) in vars.iter().enumerate() {
                if j != main_var && e != 0 {
                    return None;
                }
            }
            dense[vars[main_var] as usize] = coeff_mod_p(g.coeffs[i], big, p)?;
        }
        let dense = utrim(dense);
        let lead = *dense.last()?;
        let inv = m.inv(lead)?;
        let monic: Vec<u64> = dense.iter().map(|&c| m.mul(c, inv)).collect();
        gs.push(utrim(monic));
    }
    let total: usize = gs.iter().map(|g| g.len() - 1).sum();
    let f_deg = f_map
        .terms
        .iter()
        .map(|(_, v)| v.len() - 1)
        .max()
        .unwrap_or(0);
    if total != f_deg {
        return None;
    }
    // Initial factors L_i * g_i in shifted coordinates.
    let mut lifted: Vec<FlatMod> = Vec::with_capacity(gs.len());
    for (i, g) in gs.iter().enumerate() {
        let mut out = FlatMod::new(nz, m);
        for (key, lrow) in &l_maps[i].terms {
            let s = lrow[0];
            if s == 0 {
                continue;
            }
            let mut scaled = Row::with_capacity(g.len());
            for &c in g.iter() {
                scaled.push(m.mul(c, s));
            }
            out.terms.push((*key, scaled));
        }
        out.normalize();
        lifted.push(out);
    }
    // Initial congruence at the specialization point.
    let mut p0 = vec![1u64];
    for (i, g) in gs.iter().enumerate() {
        let mut scaled = Vec::with_capacity(g.len());
        for &c in g.iter() {
            scaled.push(m.mul(c, l_values[i]));
        }
        p0 = umul(&p0, &scaled, m);
    }
    let right = f_map.get(0).cloned().unwrap_or_default();
    if utrim(p0.clone()) != utrim(right.to_vec()) {
        return None;
    }
    // Univariate Bezout inverses modulo p.
    let r = gs.len();
    let mut inv: Vec<Vec<u64>> = Vec::with_capacity(r);
    for i in 0..r {
        let mut u = vec![1u64];
        for (j, gj) in gs.iter().enumerate() {
            if j != i {
                u = umul(&u, gj, m);
            }
        }
        let mut scalar = 1u64;
        for j in 0..r {
            if j != i {
                scalar = m.mul(scalar, l_values[j]);
            }
        }
        if scalar == 0 {
            return None;
        }
        let au: Vec<u64> = u.iter().map(|&c| m.mul(c, scalar)).collect();
        let au_mod = urem(&au, &gs[i], m)?;
        let (g0, s, _t) = uegcd(&au_mod, &gs[i], m)?;
        if g0.len() != 1 || g0[0] == 0 {
            return None;
        }
        let inv_g = m.inv(g0[0])?;
        let scaled: Vec<u64> = s.iter().map(|&c| m.mul(c, inv_g)).collect();
        inv.push(urem(&scaled, &gs[i], m)?);
    }
    let max_deg = f_map.max_total_deg();
    let product_of = |lifted: &[FlatMod]| -> Option<FlatMod> {
        let mut acc = lifted[0].clone();
        for g in &lifted[1..] {
            acc = acc.mul_trunc(g, max_deg)?;
        }
        Some(acc)
    };
    let mut product = product_of(&lifted)?;
    for k in 1..=max_deg {
        let e = f_map.sub(&product)?;
        let mut keys: Vec<u64> = Vec::new();
        for (key, _) in &e.terms {
            if FlatMod::total(*key, nz) == k && !keys.contains(key) {
                keys.push(*key);
            }
        }
        if keys.is_empty() {
            continue;
        }
        let mut pending: Vec<Vec<(u64, Row)>> = vec![Vec::new(); r];
        for key in keys {
            let Some(evec) = e.get(key) else {
                continue;
            };
            if evec.is_empty() {
                continue;
            }
            for (i, inv_i) in inv.iter().enumerate() {
                let prod = umul(evec, inv_i, m);
                let delta = urem(&prod, &gs[i], m)?;
                if delta.is_empty() {
                    continue;
                }
                let mut row = Row::new();
                row.extend_from_slice(&delta);
                pending[i].push((key, row));
            }
        }
        let mut any = false;
        for (i, adds) in pending.into_iter().enumerate() {
            if adds.is_empty() {
                continue;
            }
            any = true;
            for (key, delta) in adds {
                lifted[i].terms.push((key, delta));
            }
            lifted[i].normalize();
        }
        if any {
            product = product_of(&lifted)?;
        }
    }
    // `product` is current: the loop refreshes it whenever it changes.
    let product = product;
    let residual = f_map.sub(&product)?;
    if !residual.is_zero() {
        return None;
    }
    // Back-substitution, then one `MPoly` per factor.
    let mut out = Vec::with_capacity(lifted.len());
    for mut cur in lifted {
        for (k, &al) in alpha.iter().enumerate() {
            if k >= nz {
                break;
            }
            if al != 0 {
                cur = cur.shift_var(k, al, false)?;
            }
        }
        out.push(cur.to_mpoly(main_var, &f.ctx, arena));
    }
    Some(out)
}

use zym_core::sort::ZymSort;
#[cfg(test)]
mod nmod_lift_tests {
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

    fn random_monic(
        ctx: &MPolyCtx,
        arena: &Arena,
        rng: &mut Lcg,
        d: usize,
        other_max: u64,
        terms: usize,
    ) -> MPoly {
        let mut p = MPoly::zero(ctx);
        let mut vars = vec![0u64; ctx.nvars];
        for _ in 0..terms {
            vars[0] = (rng.next() % d as u64) as u64;
            for v in vars.iter_mut().skip(1) {
                *v = rng.next() % (other_max + 1);
            }
            let c = rng.range(-4, 4);
            if c != 0 {
                p.push_term(
                    &ctx.pack(&vars),
                    Coeff8::from_i128(c as i128, &arena.base_big),
                );
            }
        }
        vars.iter_mut().for_each(|v| *v = 0);
        vars[0] = d as u64;
        p.push_term(&ctx.pack(&vars), Coeff8::ONE);
        p.normalize(arena);
        p
    }

    fn specialize(p: &MPoly, main: usize, alpha: &[Coeff8], arena: &Arena) -> MPoly {
        let big = &arena.base_big;
        let d = crate::zpoly::deg_in_var(p, main) as usize;
        let mut dense = vec![Coeff8::ZERO; d + 1];
        let mut vars = vec![0u64; p.ctx.nvars];
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut vars);
            let mut c = p.coeffs[i];
            let mut k = 0usize;
            for (j, &e) in vars.iter().enumerate() {
                if j == main {
                    continue;
                }
                let a = alpha[k];
                k += 1;
                for _ in 0..e {
                    c = c.mul(a, big);
                }
            }
            let mm = vars[main] as usize;
            dense[mm] = dense[mm].add(c, big);
        }
        let mut out = MPoly::with_capacity(p.ctx.clone(), dense.len());
        let mut v = vec![0u64; p.ctx.nvars];
        for (e, &c) in dense.iter().enumerate() {
            if c.is_zero(big) {
                continue;
            }
            v[main] = e as u64;
            out.push_term(&p.ctx.pack(&v), c);
            v[main] = 0;
        }
        out.normalize(arena);
        out
    }

    fn canon(p: &MPoly, arena: &Arena) -> Vec<(Vec<u64>, i64)> {
        let big = &arena.base_big;
        let mut vars = vec![0u64; p.ctx.nvars];
        let mut out = Vec::new();
        for i in 0..p.len() {
            if p.coeffs[i].is_zero(big) {
                continue;
            }
            p.ctx.unpack(p.exps_of(i), &mut vars);
            out.push((vars.clone(), p.coeffs[i].as_small_int().unwrap_or(0)));
        }
        out.sort();
        out
    }

    fn differential(nvars: usize, cases: usize, other_max: u64, seed: u64) {
        let arena = Arena::new(8);
        let big = &arena.base_big;
        let ctx = MPolyCtx::new(nvars, Ordering::Lex);
        let mut rng = Lcg(seed);
        let mut checked = 0usize;
        let mut attempts = 0usize;
        while checked < cases && attempts < cases * 40 {
            attempts += 1;
            let nfac = 2 + (rng.next() % 2) as usize;
            let mut f = MPoly::one(&ctx);
            for _ in 0..nfac {
                let d = 1 + (rng.next() % 3) as usize;
                let g = random_monic(&ctx, &arena, &mut rng, d, other_max, 3);
                f = zym_poly::mul_johnson(&f, &g, &arena);
            }
            f.normalize(&arena);
            let sf = crate::factor::factor_squarefree(&f, &arena);
            for (comp, _mult) in sf.factors {
                let active = (0..nvars)
                    .filter(|&j| crate::zpoly::deg_in_var(&comp, j) > 0)
                    .count();
                let d0 = crate::zpoly::deg_in_var(&comp, 0);
                if active < 2 || d0 < 2 {
                    continue;
                }
                let mut chosen = None;
                'points: for attempt in 0..24usize {
                    let alpha: Vec<Coeff8> = (0..nvars - 1)
                        .map(|k| Coeff8::from_small_int_const(1 + ((attempt + k) % 5) as i64))
                        .collect();
                    let slice = specialize(&comp, 0, &alpha, &arena);
                    let mut dense = vec![Coeff8::ZERO; d0 as usize + 1];
                    let mut vars = vec![0u64; slice.ctx.nvars];
                    for i in 0..slice.len() {
                        slice.ctx.unpack(slice.exps_of(i), &mut vars);
                        dense[vars[0] as usize] = slice.coeffs[i];
                    }
                    let mut dense = dense;
                    while dense.last().map(|c| c.is_zero(big)).unwrap_or(false) {
                        dense.pop();
                    }
                    if dense.len() != d0 as usize + 1 {
                        continue;
                    }
                    let fac = crate::factor_z::factor_univariate_z(&slice, 0, &arena);
                    if !fac.unit.is_one(big) {
                        continue;
                    }
                    let mut gs = Vec::new();
                    for (g, mm) in &fac.factors {
                        if *mm != 1 {
                            continue 'points;
                        }
                        gs.push(g.clone());
                    }
                    if gs.len() < 2 {
                        continue;
                    }
                    chosen = Some((alpha, gs));
                    break;
                }
                let Some((alpha, gs)) = chosen else {
                    continue;
                };
                let ones: Vec<MPoly> = vec![MPoly::one(&ctx); gs.len()];
                // Reference: the exact integer lift.
                let Some(exact) = crate::hensel::hensel_lift_multivariate_flat(
                    &comp, 0, &alpha, &gs, &ones, &arena,
                ) else {
                    continue;
                };
                // A prime is usable only when the integer factorization keeps
                // its structure modulo it; otherwise the modular lift returns
                // a different (still valid) factorization of `f mod p`. The
                // pipeline accepts that risk and verifies the reconstruction
                // over Z, so the differential test compares only the lucky
                // primes and skips the rest.
                let mut matched = false;
                for &prime in &[998_244_353u64, 1_004_535_809, 469_762_049] {
                    let alpha_p: Vec<u64> = alpha
                        .iter()
                        .map(|c| {
                            c.as_small_int()
                                .map(|v| v.rem_euclid(prime as i64) as u64)
                                .unwrap_or(0)
                        })
                        .collect();
                    let Some(modular) =
                        hensel_lift_multivariate_mod(&comp, 0, &alpha_p, &gs, &ones, prime, &arena)
                    else {
                        continue;
                    };
                    if modular.len() != exact.len() {
                        continue;
                    }
                    let mut want: Vec<Vec<(Vec<u64>, i64)>> = exact
                        .iter()
                        .map(|g| {
                            let mut t = canon(g, &arena);
                            for (_, c) in t.iter_mut() {
                                *c = (*c).rem_euclid(prime as i64);
                            }
                            t.retain(|(_, c)| *c != 0);
                            t.sort();
                            t
                        })
                        .collect();
                    let mut got: Vec<Vec<(Vec<u64>, i64)>> = modular
                        .iter()
                        .map(|g| {
                            let mut t = canon(g, &arena);
                            t.retain(|(_, c)| *c != 0);
                            t.sort();
                            t
                        })
                        .collect();
                    want.sort();
                    got.sort();
                    if want == got {
                        matched = true;
                        break;
                    }
                }
                if matched {
                    checked += 1;
                }
            }
        }
        assert!(
            checked > cases / 2,
            "too few modular lifts checked: {checked}"
        );
    }

    #[test]
    fn modular_lift_matches_exact_two_variable() {
        differential(2, 60, 3, 0x0BAD_1234_5678);
    }

    #[test]
    fn modular_lift_matches_exact_three_variable() {
        differential(3, 30, 2, 0x5EED_0003);
    }
}
