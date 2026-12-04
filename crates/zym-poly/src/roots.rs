//! Exact real-root isolation (Sturm), interval refinement, numerical roots
//! (Aberth–Ehrlich) and factorization-free closed forms for degrees 1–4.
//!
//! The closed-form routines build canonical arena expressions (`Cardano` for
//! cubics, `Ferrari` + resolvent cubic for quartics) using `ConstId::I` for the
//! complex cube roots. They intentionally do not factor the input; the
//! factorization-backed `roots` entry point lives in `zym-factor`, keeping the
//! crate DAG acyclic.

use malachite_base::num::arithmetic::traits::{Abs, Gcd, UnsignedAbs};
use malachite_nz::integer::Integer;
use zym_core::{Arena, BigArena, BigVal, Coeff8, ConstId, ExprId, ExtKind, ExtNode, RegionKind};

use crate::mpoly::MPoly;

// ----------------------------------------------------------------------
// Dense univariate representation over Q
// ----------------------------------------------------------------------

fn base() -> RegionKind {
    RegionKind::Base
}

fn trim(mut v: Vec<Coeff8>, big: &BigArena) -> Vec<Coeff8> {
    while v.last().map(|c| c.is_zero(big)).unwrap_or(false) {
        v.pop();
    }
    v
}

fn deg(v: &[Coeff8]) -> Option<usize> {
    if v.is_empty() {
        None
    } else {
        Some(v.len() - 1)
    }
}

/// Dense coefficient extraction for a polynomial that is univariate in `var`.
pub fn dense_coeffs_in(p: &MPoly, var: usize, arena: &Arena) -> Option<Vec<Coeff8>> {
    let big: &BigArena = arena.big_for(p.ctx.region);
    let mut out: Vec<Coeff8> = Vec::new();
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for (j, &e) in vars.iter().enumerate() {
            if j != var && e != 0 {
                return None;
            }
        }
        let e = vars[var] as usize;
        if out.len() <= e {
            out.resize(e + 1, Coeff8::ZERO);
        }
        // Monomials are unique after normalisation, so the common case is a
        // zero slot: assigning the stored coefficient directly avoids a
        // `BigVal` add/demote round trip (and thus a `base_big` append).
        out[e] = if out[e].is_zero(big) {
            p.coeffs[i]
        } else {
            out[e].add(p.coeffs[i], big)
        };
    }
    Some(trim(out, big))
}

fn coeff_to_f64(c: Coeff8, big: &BigArena) -> f64 {
    if let Some(v) = c.as_small_int() {
        return v as f64;
    }
    if let Some((n, d)) = c.as_small_rat() {
        return n as f64 / d as f64;
    }
    let v = c.to_bigval(big);
    let n: f64 = v.num.to_string().parse().unwrap_or(f64::NAN);
    let d: f64 = v.den.to_string().parse().unwrap_or(f64::NAN);
    n / d
}

// ----------------------------------------------------------------------
// Exact Sturm isolation over Z
//
// Isolation and refinement never touch the arena: every intermediate
// coefficient is a function-local `Integer`, so the append-only `base_big`
// arena cannot grow no matter how many calls run. Only the final isolating
// endpoints are converted to `Coeff8` once, and normal-width dyadic values
// stay inline.
// ----------------------------------------------------------------------

/// Exact rational `num / den` with `den > 0` and `gcd(num, den) = 1`.
#[derive(Clone, Debug)]
struct QRat {
    num: Integer,
    den: Integer,
}

fn zint(v: i128) -> Integer {
    Integer::from(v)
}

fn zzero() -> Integer {
    Integer::from(0u32)
}

fn zone() -> Integer {
    Integer::from(1u32)
}

impl QRat {
    fn new(mut num: Integer, mut den: Integer) -> Self {
        if den < zzero() {
            num = -num;
            den = -den;
        }
        let g = Integer::from(num.clone().unsigned_abs().gcd(den.clone().unsigned_abs()));
        if g > zone() {
            num = num / &g;
            den = den / &g;
        }
        if num == zzero() {
            den = zone();
        }
        Self { num, den }
    }

    fn integer(v: Integer) -> Self {
        Self {
            num: v,
            den: zone(),
        }
    }

    fn cmp_val(&self, other: &Self) -> std::cmp::Ordering {
        (&self.num * &other.den).cmp(&(&other.num * &self.den))
    }

    fn same(&self, other: &Self) -> bool {
        self.num == other.num && self.den == other.den
    }

    fn neg(&self) -> Self {
        Self {
            num: -self.num.clone(),
            den: self.den.clone(),
        }
    }

    fn add(&self, other: &Self) -> Self {
        QRat::new(
            &self.num * &other.den + &other.num * &self.den,
            &self.den * &other.den,
        )
    }

    fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }

    fn mul(&self, other: &Self) -> Self {
        QRat::new(&self.num * &other.num, &self.den * &other.den)
    }

    fn mid(&self, other: &Self) -> Self {
        self.add(other).mul(&QRat::new(zone(), zint(2)))
    }
}

fn qrat_floor(r: &QRat) -> Integer {
    let q = &r.num / &r.den;
    if &r.num % &r.den < zzero() {
        q - zone()
    } else {
        q
    }
}

fn qrat_ceil(r: &QRat) -> Integer {
    let q = &r.num / &r.den;
    if &r.num % &r.den > zzero() {
        q + zone()
    } else {
        q
    }
}

fn zsign(v: &Integer) -> i8 {
    match v.cmp(&zzero()) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

fn ztrim(mut v: Vec<Integer>) -> Vec<Integer> {
    let zero = zzero();
    while v.last().map(|c| c == &zero).unwrap_or(false) {
        v.pop();
    }
    v
}

fn zneg(v: &[Integer]) -> Vec<Integer> {
    v.iter().map(|c| -c.clone()).collect()
}

fn zderiv(a: &[Integer]) -> Vec<Integer> {
    if a.len() <= 1 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(a.len() - 1);
    for (i, c) in a.iter().enumerate().skip(1) {
        out.push(c * zint(i as i128));
    }
    ztrim(out)
}

fn zcontent(a: &[Integer]) -> Integer {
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

/// Pseudo-remainder of `a` by `b`. Returns `(r, neg)` where
/// `r = lc(b)^t * a - q b` and `neg` records whether `lc(b)^t < 0`.
fn zpseudo_rem(a: &[Integer], b: &[Integer]) -> (Vec<Integer>, bool) {
    let db = b.len() - 1;
    let lb = b[db].clone();
    let mut r = a.to_vec();
    let mut steps = 0u32;
    while r.len() > db {
        let dr = r.len() - 1;
        let lr = r[dr].clone();
        let shift = dr - db;
        let mut nr = vec![zzero(); r.len()];
        for (i, c) in r.iter().enumerate() {
            nr[i] = c * &lb;
        }
        for (i, c) in b.iter().enumerate() {
            nr[i + shift] = &nr[i + shift] - &(&lr * c);
        }
        r = ztrim(nr);
        steps += 1;
        if r.is_empty() {
            break;
        }
    }
    (r, lb < zzero() && steps % 2 == 1)
}

/// Exact polynomial division over Z; `None` when the quotient is not integral.
fn zdiv_exact(a: &[Integer], b: &[Integer]) -> Option<Vec<Integer>> {
    let b = ztrim(b.to_vec());
    if b.is_empty() {
        return None;
    }
    let db = b.len() - 1;
    let lb = b[db].clone();
    let zero = zzero();
    let mut rem = ztrim(a.to_vec());
    if rem.len() <= db {
        return if rem.is_empty() {
            Some(Vec::new())
        } else {
            None
        };
    }
    let mut quot = vec![zero.clone(); rem.len() - db];
    while rem.len() > db {
        let shift = rem.len() - 1 - db;
        let lr = rem[rem.len() - 1].clone();
        if &lr % &lb != zero {
            return None;
        }
        let f = &lr / &lb;
        quot[shift] = f.clone();
        for (i, c) in b.iter().enumerate() {
            rem[i + shift] = &rem[i + shift] - &(&f * c);
        }
        rem = ztrim(rem);
    }
    if rem.is_empty() {
        Some(ztrim(quot))
    } else {
        None
    }
}

/// Primitive part with positive leading coefficient.
fn zprimitive(v: Vec<Integer>) -> Vec<Integer> {
    let mut v = ztrim(v);
    if v.is_empty() {
        return v;
    }
    let c = zcontent(&v);
    if c > zone() {
        v = v.iter().map(|x| x / &c).collect();
    }
    if v.last().map(|l| l < &zzero()).unwrap_or(false) {
        v = zneg(&v);
    }
    ztrim(v)
}

fn zgcd(a: &[Integer], b: &[Integer]) -> Vec<Integer> {
    let mut r0 = zprimitive(a.to_vec());
    let mut r1 = zprimitive(b.to_vec());
    while !r1.is_empty() {
        let (r, _) = zpseudo_rem(&r0, &r1);
        r0 = std::mem::take(&mut r1);
        r1 = zprimitive(r);
    }
    r0
}

/// Squarefree part of an integer polynomial: `p / gcd(p, p')`.
fn squarefree_part_z(p: &[Integer]) -> Vec<Integer> {
    let p = zprimitive(p.to_vec());
    if p.len() <= 1 {
        return p;
    }
    let dp = zderiv(&p);
    if dp.is_empty() {
        return p;
    }
    let g = zgcd(&p, &dp);
    if g.len() <= 1 {
        return p;
    }
    match zdiv_exact(&p, &g) {
        Some(q) => zprimitive(q),
        None => p,
    }
}

/// Primitive Sturm sequence. Each entry is a positive multiple of the
/// classical rational Sturm remainder, so sign variations are preserved.
fn sturm_sequence_z(p: &[Integer]) -> Vec<Vec<Integer>> {
    let p = zprimitive(p.to_vec());
    if p.len() <= 1 {
        return vec![p];
    }
    let mut seq = vec![p.clone(), zderiv(&p)];
    loop {
        let n = seq.len();
        if seq[n - 1].len() <= 1 {
            break;
        }
        let (r, l_neg) = zpseudo_rem(&seq[n - 2], &seq[n - 1]);
        let r = ztrim(r);
        if r.is_empty() {
            break;
        }
        // prem = L * rem with L = lc^steps; the true Sturm next is -rem.
        let mut next = if l_neg { r } else { zneg(&r) };
        let cont = zcontent(&next);
        if cont > zone() {
            next = next.iter().map(|c| c / &cont).collect();
        }
        if next.is_empty() {
            break;
        }
        seq.push(next);
    }
    seq
}

/// Sign of `p(x)` for `x = num/den` (`den > 0`), without any division:
/// computes `sum_i c_i num^i den^(d-i)` by weighted Horner.
fn zeval_sign(p: &[Integer], x: &QRat) -> i8 {
    if p.is_empty() {
        return 0;
    }
    let d = p.len() - 1;
    let mut acc = p[d].clone();
    if d > 0 {
        let mut weight = zone();
        for i in (0..d).rev() {
            weight = weight * &x.den;
            acc = acc * &x.num + &p[i] * &weight;
        }
    }
    zsign(&acc)
}

fn variations_z(seq: &[Vec<Integer>], x: &QRat) -> usize {
    let mut count = 0usize;
    let mut prev = 0i8;
    for p in seq {
        let s = zeval_sign(p, x);
        if s == 0 {
            continue;
        }
        if prev != 0 && s != prev {
            count += 1;
        }
        prev = s;
    }
    count
}

/// Narrows a one-root interval until its width is at most 1, so that an
/// exact integer root can be probed directly. Returns `(r, r)` when a midpoint
/// turns out to be an exact root.
fn narrow_single(
    q: &[Integer],
    seq: &[Vec<Integer>],
    mut lo: QRat,
    mut vlo: usize,
    mut hi: QRat,
) -> (QRat, QRat) {
    let one = QRat::integer(zone());
    let mut guard = 0usize;
    while hi.sub(&lo).cmp_val(&one) == std::cmp::Ordering::Greater && guard < 256 {
        guard += 1;
        let mid = lo.mid(&hi);
        if zeval_sign(q, &mid) == 0 {
            return (mid.clone(), mid);
        }
        let vmid = variations_z(seq, &mid);
        if vlo as i64 - vmid as i64 >= 1 {
            hi = mid;
        } else {
            lo = mid;
            vlo = vmid;
        }
    }
    (lo, hi)
}

fn cauchy_bound_z(p: &[Integer]) -> Integer {
    let n = p.len() - 1;
    let lead = p[n].clone().abs();
    if lead == zzero() {
        return zone();
    }
    let mut max = zzero();
    for c in &p[..n] {
        let a = c.clone().abs();
        let q = (&a + &lead - zone()) / &lead;
        if q > max {
            max = q;
        }
    }
    max + zone()
}

/// Exact rational roots of a primitive integer polynomial (small
/// constant/leading coefficients only; the rest are found by bisection).
fn zrational_roots(p: &[Integer]) -> Vec<QRat> {
    let mut out: Vec<QRat> = Vec::new();
    let mut pp = p.to_vec();
    let zero = zzero();
    if !pp.is_empty() && pp[0] == zero {
        out.push(QRat::integer(zero.clone()));
        pp.remove(0);
        pp = ztrim(pp);
    }
    if pp.len() <= 1 {
        return out;
    }
    let Some(a0) = integer_to_i128(&pp[0]) else {
        return out;
    };
    let Some(an) = integer_to_i128(&pp[pp.len() - 1]) else {
        return out;
    };
    if an == 0 {
        return out;
    }
    let ps = divisors_i128(a0);
    let qs = divisors_i128(an);
    if ps.is_empty() || qs.is_empty() || ps.len() * qs.len() * 2 > 8192 {
        return out;
    }
    // Modular sieve: a true rational root makes `sum c_i num^i den^(d-i)`
    // vanish modulo every prime. Rejecting candidates with a few small primes
    // turns the O(divisors) exact Horner evaluations into a handful.
    const SIEVE_MODS: [u64; 4] = [2, 3, 5, 7];
    let coeffs_mod: Vec<Vec<u64>> = SIEVE_MODS
        .iter()
        .map(|&m| pp.iter().map(|c| zmod(c, m)).collect())
        .collect();
    if qs.len() == 1 && qs[0] == 1 {
        // Monic integer case: the only possible roots are ±divisors of the
        // constant term. A cheap modular sieve rejects almost all candidates,
        // and the Horner evaluation stays in `i128` for moderate coefficients.
        let small: Option<Vec<i64>> = pp
            .iter()
            .map(|c| c.to_string().parse::<i64>().ok())
            .collect();
        for &nn in &ps {
            for sgn in [1i128, -1] {
                let ni = sgn * nn;
                if !passes_sieve_int(&coeffs_mod, ni) {
                    continue;
                }
                let zero = match &small {
                    Some(cs) => match eval_i128_zero(cs, ni) {
                        Some(z) => z,
                        None => zeval_int_zero(&pp, &zint(ni)),
                    },
                    None => zeval_int_zero(&pp, &zint(ni)),
                };
                if zero {
                    out.push(QRat::integer(zint(ni)));
                }
            }
        }
        return out;
    }
    'candidate: for &nn in &ps {
        for &dd in &qs {
            for sgn in [1i128, -1] {
                let r = QRat::new(zint(sgn * nn), zint(dd));
                if !passes_sieve_i128(&r.num, &r.den, &coeffs_mod) {
                    continue 'candidate;
                }
                if zeval_sign(&pp, &r) == 0 && !out.iter().any(|o| o.same(&r)) {
                    out.push(r);
                }
            }
        }
    }
    out
}

fn zmod(v: &Integer, m: u64) -> u64 {
    let mv = Integer::from(m);
    let r = v % &mv;
    let x: i128 = r.to_string().parse().unwrap_or(0);
    let m = m as i128;
    (((x % m) + m) % m) as u64
}

/// Rejects a rational-root candidate that fails any modular evaluation.
/// `i128` Horner returning `None` on overflow (caller falls back to `Integer`).
fn eval_i128_zero(coeffs: &[i64], num: i128) -> Option<bool> {
    let mut acc: i128 = 0;
    for &c in coeffs.iter().rev() {
        acc = acc.checked_mul(num)?.checked_add(c as i128)?;
    }
    Some(acc == 0)
}

fn zeval_int_zero(p: &[Integer], num: &Integer) -> bool {
    let mut acc = Integer::from(0u32);
    for c in p.iter().rev() {
        acc = acc * num + c;
    }
    acc == Integer::from(0u32)
}

fn passes_sieve_int(coeffs_mod: &[Vec<u64>], num: i128) -> bool {
    const SIEVE_MODS: [u64; 4] = [2, 3, 5, 7];
    for (mi, &m) in SIEVE_MODS.iter().enumerate() {
        let cm = &coeffs_mod[mi];
        let mm = m as i128;
        let nmod = (((num % mm) + mm) % mm) as u64;
        let mut acc = cm[cm.len() - 1] % m;
        for i in (0..cm.len() - 1).rev() {
            acc = ((acc as u128 * nmod as u128 + cm[i] as u128) % m as u128) as u64;
        }
        if acc % m != 0 {
            return false;
        }
    }
    true
}

fn passes_sieve_i128(num: &Integer, den: &Integer, coeffs_mod: &[Vec<u64>]) -> bool {
    const SIEVE_MODS: [u64; 4] = [2, 3, 5, 7];
    let Ok(n_signed) = num.to_string().parse::<i128>() else {
        return true;
    };
    let Ok(d_signed) = den.to_string().parse::<i128>() else {
        return true;
    };
    for (mi, &m) in SIEVE_MODS.iter().enumerate() {
        let cm = &coeffs_mod[mi];
        let d = cm.len() - 1;
        let mm = m as i128;
        let nmod = (((n_signed % mm) + mm) % mm) as u64;
        let dmod = (((d_signed % mm) + mm) % mm) as u64;
        // Weighted Horner for sum_i c_i n^i d^(deg-i), highest degree first.
        let mut acc = cm[d] % m;
        let mut weight = 1u64;
        for i in (0..d).rev() {
            weight = ((weight as u128 * dmod as u128) % m as u128) as u64;
            acc =
                ((acc as u128 * nmod as u128 + cm[i] as u128 * weight as u128) % m as u128) as u64;
        }
        if acc % m != 0 {
            return false;
        }
    }
    true
}

fn coeff_to_qrat(c: Coeff8, big: &BigArena) -> QRat {
    let v = c.to_bigval(big);
    QRat::new(v.num, v.den)
}

fn qrat_to_coeff(r: &QRat, big: &BigArena) -> Coeff8 {
    let one_int = zone();
    if r.den == one_int {
        if let Some(v) = integer_to_i128(&r.num) {
            return Coeff8::from_i128(v, big);
        }
    } else if let (Some(n), Some(d)) = (integer_to_i128(&r.num), integer_to_i128(&r.den)) {
        if let Some(c) = Coeff8::from_rat_i128(n, d, big) {
            return c;
        }
    }
    match BigVal::from_parts(r.num.clone(), r.den.clone()) {
        Some(v) => Coeff8::demote(v, big),
        None => Coeff8::ZERO,
    }
}

fn integer_to_i128(v: &Integer) -> Option<i128> {
    v.to_string().parse().ok()
}

/// Isolates every real root of `p` (multiplicities ignored).
///
/// The returned intervals `(lo, hi)` are disjoint, `p(lo) != 0` and
/// `p(hi) != 0` unless `lo == hi`, in which case the interval is an exact
/// rational root.
pub fn isolate_real_roots(p: &MPoly, var: usize, arena: &Arena) -> Vec<(Coeff8, Coeff8)> {
    let big: &BigArena = arena.big_for(p.ctx.region);
    let Some(dense) = dense_coeffs_in(p, var, arena) else {
        return Vec::new();
    };
    if dense.len() <= 1 {
        return Vec::new();
    }
    let Some(ints) = integer_scaling(&dense, big) else {
        return Vec::new();
    };
    let q = squarefree_part_z(&ints);
    if q.len() <= 1 {
        return Vec::new();
    }
    let rational_roots = zrational_roots(&q);
    // If the divisor scan already recovered every root (common for integer
    // fixtures such as Wilkinson-8), no Sturm sequence is needed at all.
    if rational_roots.len() == q.len() - 1 {
        let mut out: Vec<(QRat, QRat)> =
            rational_roots.into_iter().map(|r| (r.clone(), r)).collect();
        out.zym_stable_by(|a, b| a.0.cmp_val(&b.0));
        return out
            .into_iter()
            .map(|(lo, hi)| (qrat_to_coeff(&lo, big), qrat_to_coeff(&hi, big)))
            .collect();
    }
    let seq = sturm_sequence_z(&q);
    let mut used_rational = vec![false; rational_roots.len()];
    let bound = cauchy_bound_z(&q);
    let lo0 = QRat::integer(-bound.clone());
    let hi0 = QRat::integer(bound);
    let vlo0 = variations_z(&seq, &lo0);
    let vhi0 = variations_z(&seq, &hi0);
    let mut out: Vec<(QRat, QRat)> = Vec::new();
    // Each endpoint carries its cached Sturm variation count; every split then
    // costs one variation evaluation instead of two.
    let mut stack: Vec<(QRat, usize, QRat, usize)> = vec![(lo0, vlo0, hi0, vhi0)];
    let mut guard = 0usize;
    while let Some((lo, vlo, hi, vhi)) = stack.pop() {
        guard += 1;
        if guard > 1_000_000 {
            break;
        }
        let count = vlo as i64 - vhi as i64;
        if count <= 0 {
            continue;
        }
        if count == 1 {
            let (lo, hi) = narrow_single(&q, &seq, lo, vlo, hi);
            if lo.same(&hi) {
                out.push((lo.clone(), lo));
                continue;
            }
            let mut exact = None;
            for (ri, r) in rational_roots.iter().enumerate() {
                if used_rational[ri] {
                    continue;
                }
                let after_lo = lo.cmp_val(r) == std::cmp::Ordering::Less;
                let before_hi = hi.cmp_val(r) != std::cmp::Ordering::Less;
                if after_lo && before_hi {
                    used_rational[ri] = true;
                    exact = Some(r.clone());
                    break;
                }
            }
            // Probe integer roots directly: the rational-root divisor scan
            // gives up on large constant terms, but an isolating interval of
            // width <= 1 contains at most two candidate integers.
            if exact.is_none() {
                let ilo = qrat_ceil(&lo);
                let ihi = qrat_floor(&hi);
                if ihi >= ilo && (&ihi - &ilo) <= zint(64) {
                    let mut t = ilo;
                    loop {
                        let r = QRat::integer(t.clone());
                        if zeval_sign(&q, &r) == 0 {
                            exact = Some(r);
                            break;
                        }
                        if t == ihi {
                            break;
                        }
                        t += zone();
                    }
                }
            }
            if let Some(r) = exact {
                out.push((r.clone(), r));
            } else if zeval_sign(&q, &hi) == 0 {
                out.push((hi.clone(), hi));
            } else {
                out.push((lo, hi));
            }
            continue;
        }
        let mid = lo.mid(&hi);
        if mid.cmp_val(&lo) != std::cmp::Ordering::Greater {
            out.push((lo, hi));
            continue;
        }
        let vmid = variations_z(&seq, &mid);
        if zeval_sign(&q, &mid) == 0 {
            out.push((mid.clone(), mid.clone()));
            // Find a small rational window containing only this exact root.
            let mut h = QRat::integer(zone());
            let half = QRat::new(zone(), zint(2));
            let mut found = false;
            for _ in 0..4096 {
                let l = mid.sub(&h);
                let r = mid.add(&h);
                if zeval_sign(&q, &l) != 0 && zeval_sign(&q, &r) != 0 {
                    let vl = variations_z(&seq, &l);
                    let vr = variations_z(&seq, &r);
                    if vl as i64 - vr as i64 == 1 {
                        stack.push((lo.clone(), vlo, l, vl));
                        stack.push((r, vr, hi.clone(), vhi));
                        found = true;
                        break;
                    }
                }
                h = h.mul(&half);
            }
            if !found {
                stack.push((lo, vlo, mid.clone(), vmid));
                stack.push((mid, vmid, hi, vhi));
            }
        } else {
            stack.push((lo, vlo, mid.clone(), vmid));
            stack.push((mid, vmid, hi, vhi));
        }
    }
    out.zym_stable_by(|a, b| a.0.cmp_val(&b.0).then_with(|| a.1.cmp_val(&b.1)));
    out.dedup_by(|a, b| a.0.same(&b.0) && a.1.same(&b.1));
    out.into_iter()
        .map(|(lo, hi)| (qrat_to_coeff(&lo, big), qrat_to_coeff(&hi, big)))
        .collect()
}

/// Refines an isolating interval to width `<= 2^(-tol_bits)`.
pub fn refine_root_interval(
    p: &MPoly,
    interval: (Coeff8, Coeff8),
    tol_bits: u32,
    var: usize,
    arena: &Arena,
) -> (Coeff8, Coeff8) {
    let big: &BigArena = arena.big_for(p.ctx.region);
    if interval.0.content_eq(interval.1, big) {
        return interval;
    }
    let Some(dense) = dense_coeffs_in(p, var, arena) else {
        return interval;
    };
    if dense.len() <= 1 {
        return interval;
    }
    let Some(ints) = integer_scaling(&dense, big) else {
        return interval;
    };
    let q = squarefree_part_z(&ints);
    if q.len() <= 1 {
        return interval;
    }
    let seq = sturm_sequence_z(&q);
    let mut lo = coeff_to_qrat(interval.0, big);
    let mut hi = coeff_to_qrat(interval.1, big);
    let mut den = zone();
    for _ in 0..tol_bits {
        den = den * zint(2);
    }
    let threshold = QRat::new(zone(), den);
    let mut guard = 0usize;
    loop {
        guard += 1;
        if guard > 100_000 {
            break;
        }
        let width = hi.sub(&lo);
        if width.cmp_val(&threshold) != std::cmp::Ordering::Greater {
            break;
        }
        let mid = lo.mid(&hi);
        if mid.cmp_val(&lo) != std::cmp::Ordering::Greater {
            break;
        }
        if zeval_sign(&q, &mid) == 0 {
            lo = mid.clone();
            hi = mid;
            break;
        }
        let left = variations_z(&seq, &lo) as i64 - variations_z(&seq, &mid) as i64;
        if left >= 1 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    (qrat_to_coeff(&lo, big), qrat_to_coeff(&hi, big))
}

fn divisors_i128(v: i128) -> Vec<i128> {
    let v = v.abs();
    if v == 0 || v > 100_000_000 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut i = 1i128;
    while i * i <= v {
        if v % i == 0 {
            out.push(i);
            if i * i != v {
                out.push(v / i);
            }
        }
        i += 1;
    }
    out.sort_unstable();
    out
}

/// Clears denominators of a dense rational polynomial, giving integers with
/// the same roots.
fn integer_scaling(q: &[Coeff8], big: &BigArena) -> Option<Vec<Integer>> {
    let mut lcm = Integer::from(1u32);
    let mut vals = Vec::with_capacity(q.len());
    for &c in q {
        let v = c.to_bigval(big);
        let g = Integer::from(lcm.clone().unsigned_abs().gcd(v.den.clone().unsigned_abs()));
        lcm = (&lcm / &g) * v.den.clone();
        vals.push(v);
    }
    let mut ints = Vec::with_capacity(vals.len());
    for v in vals {
        let factor = &lcm / &v.den;
        ints.push(v.num * factor);
    }
    Some(ints)
}

// ----------------------------------------------------------------------
// Numerical roots (Aberth–Ehrlich)
// ----------------------------------------------------------------------

type C64 = [f64; 2];

fn cadd(a: C64, b: C64) -> C64 {
    [a[0] + b[0], a[1] + b[1]]
}
fn csub(a: C64, b: C64) -> C64 {
    [a[0] - b[0], a[1] - b[1]]
}
fn cmul(a: C64, b: C64) -> C64 {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}
fn cdiv(a: C64, b: C64) -> C64 {
    let d = b[0] * b[0] + b[1] * b[1];
    if d == 0.0 {
        [f64::NAN, f64::NAN]
    } else {
        [
            (a[0] * b[0] + a[1] * b[1]) / d,
            (a[1] * b[0] - a[0] * b[1]) / d,
        ]
    }
}
fn cabs2(a: C64) -> f64 {
    a[0] * a[0] + a[1] * a[1]
}

use zym_core::sort::ZymSort;
#[cfg(test)]
fn horner_complex(coeffs: &[f64], z: C64) -> C64 {
    let mut acc = [0.0, 0.0];
    for &c in coeffs.iter().rev() {
        acc = cmul(acc, z);
        acc = cadd(acc, [c, 0.0]);
    }
    acc
}

/// Evaluates `p(z)` and `p'(z)` in a single Horner pass.
///
/// The simultaneous recurrence `d <- d*z + p; p <- p*z + c_i` costs two
/// complex multiply-adds per coefficient, half of what two separate Horner
/// sweeps pay, and both results are bit-identical to [`horner_complex`].
#[inline]
fn horner_complex_with_deriv(coeffs: &[f64], z: C64) -> (C64, C64) {
    let mut p = [0.0, 0.0];
    let mut dp = [0.0, 0.0];
    for &c in coeffs.iter().rev() {
        let ndp = cadd(cmul(dp, z), p);
        let np = cadd(cmul(p, z), [c, 0.0]);
        dp = ndp;
        p = np;
    }
    (p, dp)
}

/// Numerical approximations of every root, sorted by `(re, im)`.
pub fn numerical_roots(p: &MPoly, var: usize, arena: &Arena) -> Vec<[f64; 2]> {
    let big: &BigArena = arena.big_for(p.ctx.region);
    let Some(dense) = dense_coeffs_in(p, var, arena) else {
        return Vec::new();
    };
    let Some(d) = deg(&dense) else {
        return Vec::new();
    };
    if d == 0 {
        return Vec::new();
    }
    let coeffs: Vec<f64> = dense.iter().map(|&c| coeff_to_f64(c, big)).collect();
    let n = d;
    let lead = coeffs[n];
    if lead == 0.0 || !lead.is_finite() {
        return Vec::new();
    }
    // Fujiwara bound: 2 * max_i (|c_i / c_n|)^(1/(n-i)). Much tighter than the
    // Cauchy bound for sparse polynomials and keeps the initial circle close
    // to the roots; the extra phase/radius jitter breaks the rotational
    // symmetry that would otherwise make a symmetric starting set converge in
    // lock-step.
    let mut radius = 0.0f64;
    for (i, &c) in coeffs[..n].iter().enumerate() {
        let v = (c / lead).abs();
        if v.is_finite() && v > 0.0 {
            let r = 2.0 * v.powf(1.0 / (n - i) as f64);
            if r.is_finite() && r > radius {
                radius = r;
            }
        }
    }
    if !(radius.is_finite() && radius > 0.0) {
        radius = 1.0;
    }
    let mut z: Vec<C64> = (0..n)
        .map(|k| {
            let theta = 2.0 * std::f64::consts::PI * (k as f64) / (n as f64) + 0.1234567;
            let r = radius * (1.0 + 0.07 * ((k as f64) * 1.7 + 0.31).sin());
            [r * theta.cos(), r * theta.sin()]
        })
        .collect();
    // Pairwise reciprocals: `1/(z_k - z_j)` for `j != k` is the negative of
    // `1/(z_j - z_k)`, so one complex division per unordered pair replaces the
    // two the Aberth sum performs per ordered pair. Negation is exact, so the
    // values (and their summation order) are unchanged.
    let mut inv = vec![[0.0f64; 2]; n * n];
    for _ in 0..500 {
        let mut max_delta = 0.0f64;
        let mut scale = 1.0f64;
        for k in 0..n {
            for j in (k + 1)..n {
                let r = cdiv([1.0, 0.0], csub(z[k], z[j]));
                inv[k * n + j] = r;
                inv[j * n + k] = [-r[0], -r[1]];
            }
        }
        for k in 0..n {
            let (pz, dpz) = horner_complex_with_deriv(&coeffs, z[k]);
            let ratio = cdiv(pz, dpz);
            let mut sum = [0.0, 0.0];
            for j in 0..n {
                if j != k {
                    sum = cadd(sum, inv[k * n + j]);
                }
            }
            let denom = csub([1.0, 0.0], cmul(ratio, sum));
            let delta = cdiv(ratio, denom);
            if delta[0].is_finite() && delta[1].is_finite() {
                z[k] = csub(z[k], delta);
                let norm = cabs2(delta);
                if norm > max_delta {
                    max_delta = norm;
                }
                let mag = cabs2(z[k]);
                if mag > scale {
                    scale = mag;
                }
            }
        }
        // Relative stopping rule: the fixed absolute floor (~1e-30) is
        // unreachable for well-separated roots and would waste iterations.
        if max_delta < 1e-28 * scale {
            break;
        }
    }
    // Newton polish (simple roots) to squeeze out the last few digits; stop as
    // soon as a full pass no longer moves any root at the f64 floor.
    for _ in 0..3 {
        let mut max_delta = 0.0f64;
        for k in 0..n {
            let (pz, dpz) = horner_complex_with_deriv(&coeffs, z[k]);
            let delta = cdiv(pz, dpz);
            if delta[0].is_finite() && delta[1].is_finite() {
                z[k] = csub(z[k], delta);
                max_delta = max_delta.max(cabs2(delta));
            }
        }
        if max_delta < 1e-30 {
            break;
        }
    }
    z.zym_stable_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    z
}

// ----------------------------------------------------------------------
// Closed forms (Cardano / Ferrari)
// ----------------------------------------------------------------------

/// Exact closed-form roots for a polynomial of degree 1–4.
///
/// `coeffs` is the ascending dense coefficient vector and `x_expr` the arena
/// expression for the unknown. The returned vector has `deg` entries.
pub fn closed_form_roots(arena: &Arena, coeffs: &[Coeff8], x_expr: ExprId) -> Option<Vec<ExprId>> {
    closed_form_roots_in(arena, base(), coeffs, x_expr)
}

/// [`closed_form_roots`] with coefficients owned by `region`.
pub fn closed_form_roots_in(
    arena: &Arena,
    region: RegionKind,
    coeffs: &[Coeff8],
    x_expr: ExprId,
) -> Option<Vec<ExprId>> {
    let big: &BigArena = arena.big_for(region);
    let c = trim(coeffs.to_vec(), big);
    // Strip leading zeros.
    let mut c = c;
    while c.last().map(|v| v.is_zero(big)).unwrap_or(false) {
        c.pop();
    }
    let n = c.len().checked_sub(1)?;
    match n {
        0 => Some(Vec::new()),
        1 => {
            let root = coeff_expr(arena, region, c[0].neg(big)).div_expr(
                arena,
                region,
                coeff_expr(arena, region, c[1]),
            );
            Some(vec![root])
        }
        2 => Some(quadratic_roots(arena, region, c[0], c[1], c[2])),
        3 => Some(cardano_roots(arena, region, c[0], c[1], c[2], c[3], x_expr)),
        4 => ferrari_roots(arena, region, &c, x_expr),
        _ => None,
    }
}

fn coeff_expr(arena: &Arena, region: RegionKind, c: Coeff8) -> ExprId {
    arena.intern_int(region, c)
}

trait DivExpr {
    fn div_expr(&self, arena: &Arena, region: RegionKind, den: ExprId) -> ExprId;
}

impl DivExpr for ExprId {
    fn div_expr(&self, arena: &Arena, region: RegionKind, den: ExprId) -> ExprId {
        if den == ExprId::ONE {
            *self
        } else {
            arena.mul(
                region,
                &[*self, arena.pow(region, den, arena.int(region, -1))],
            )
        }
    }
}

/// `sqrt(arg)` as the principal branch expression.
fn sqrt_expr(arena: &Arena, region: RegionKind, arg: ExprId) -> ExprId {
    arena.pow(region, arg, arena.rat(region, 1, 2))
}

fn cbrt_expr(arena: &Arena, region: RegionKind, arg: ExprId) -> ExprId {
    arena.pow(region, arg, arena.rat(region, 1, 3))
}

/// Primitive cube-root-of-unity `w = (-1 + sqrt(3) i) / 2`.
fn omega(arena: &Arena, region: RegionKind) -> ExprId {
    let i = arena.const_in_region(region, ConstId::I);
    let sqrt3 = sqrt_expr(arena, region, arena.int(region, 3));
    let im = arena.mul(region, &[arena.rat(region, 1, 2), i, sqrt3]);
    arena.add(region, &[arena.rat(region, -1, 2), im])
}

fn quadratic_roots(
    arena: &Arena,
    region: RegionKind,
    c: Coeff8,
    b: Coeff8,
    a: Coeff8,
) -> Vec<ExprId> {
    let big: &BigArena = arena.big_for(region);
    let disc = b
        .mul(b, big)
        .sub(c.mul(a, big).mul(Coeff8::from_small_int_const(4), big), big);
    let disc_expr = coeff_expr(arena, region, disc);
    let sq = sqrt_expr(arena, region, disc_expr);
    let neg_b = coeff_expr(arena, region, b.neg(big));
    let two_a = coeff_expr(arena, region, a.mul(Coeff8::from_small_int_const(2), big));
    let plus = arena.add(region, &[neg_b, sq]);
    let minus = arena.sub(region, neg_b, sq);
    let r1 = plus.div_expr(arena, region, two_a);
    if disc.is_zero(big) {
        vec![r1]
    } else {
        let r2 = minus.div_expr(arena, region, two_a);
        vec![r1, r2]
    }
}

fn cardano_roots(
    arena: &Arena,
    region: RegionKind,
    d0: Coeff8,
    c0: Coeff8,
    b0: Coeff8,
    a0: Coeff8,
    x_expr: ExprId,
) -> Vec<ExprId> {
    let base = || region;
    let big: &BigArena = arena.big_for(region);
    // Depressed cubic t^3 + p t + q after x = t - b/(3a).
    let b = rational_div(b0, a0, big);
    let c = rational_div(c0, a0, big);
    let d = rational_div(d0, a0, big);
    let three = Coeff8::from_small_int_const(3);
    let p = c.sub(b.mul(b, big).div(three, big).unwrap_or(Coeff8::ZERO), big);
    let q = b
        .mul(b, big)
        .mul(b, big)
        .mul(Coeff8::from_small_int_const(2), big)
        .div(Coeff8::from_small_int_const(27), big)
        .unwrap_or(Coeff8::ZERO)
        .sub(b.mul(c, big).div(three, big).unwrap_or(Coeff8::ZERO), big)
        .add(d, big);
    let two = Coeff8::from_small_int_const(2);
    let delta = q
        .mul(q, big)
        .div(two.mul(two, big), big)
        .unwrap_or(Coeff8::ZERO)
        .add(
            p.mul(p, big)
                .mul(p, big)
                .div(three.mul(three, big).mul(three, big), big)
                .unwrap_or(Coeff8::ZERO),
            big,
        );
    let sqrt_delta = sqrt_expr(arena, region, coeff_expr(arena, region, delta));
    let neg_half_q = coeff_expr(arena, region, q.neg(big)).div_expr(
        arena,
        region,
        coeff_expr(arena, region, two),
    );
    let u = cbrt_expr(arena, region, arena.add(base(), &[neg_half_q, sqrt_delta]));
    // Principal cube roots of the two conjugate operands can pick incompatible
    // branches; the classical normalization `u v = -p/3` is branch-safe.
    let v = if p.is_zero(big) {
        cbrt_expr(arena, region, arena.sub(base(), neg_half_q, sqrt_delta))
    } else {
        let neg_p_over_3 = coeff_expr(arena, region, p.neg(big)).div_expr(
            arena,
            region,
            coeff_expr(arena, region, three),
        );
        arena.mul(
            base(),
            &[neg_p_over_3, arena.pow(base(), u, arena.int(base(), -1))],
        )
    };
    let w = omega(arena, region);
    let w2 = arena.pow(base(), w, arena.int(base(), 2));
    // t_k = w^k u + w^(2k) v
    let t0 = arena.add(base(), &[u, v]);
    let wu = arena.mul(base(), &[w, u]);
    let w2v = arena.mul(base(), &[w2, v]);
    let t1 = arena.add(base(), &[wu, w2v]);
    let w2u = arena.mul(base(), &[w2, u]);
    let wv = arena.mul(base(), &[w, v]);
    let t2 = arena.add(base(), &[w2u, wv]);
    let shift =
        coeff_expr(arena, region, b).div_expr(arena, region, coeff_expr(arena, region, three));
    let _ = x_expr;
    vec![
        arena.sub(base(), t0, shift),
        arena.sub(base(), t1, shift),
        arena.sub(base(), t2, shift),
    ]
}

fn rational_div(a: Coeff8, b: Coeff8, big: &BigArena) -> Coeff8 {
    a.div(b, big).unwrap_or(Coeff8::ZERO)
}

/// Real cube root expression: preserves the sign of a rational argument.
fn real_cbrt_expr(arena: &Arena, region: RegionKind, v: Coeff8) -> ExprId {
    let base = || region;
    let big = arena.big_for(region);
    if v.is_negative(big) {
        arena.neg(
            base(),
            cbrt_expr(arena, region, coeff_expr(arena, region, v.neg(big))),
        )
    } else {
        cbrt_expr(arena, region, coeff_expr(arena, region, v))
    }
}

/// Chooses which Cardano branch `k` of the depressed resolvent cubic
/// `z^3 + cap_p z + cap_q = 0` to emit. The corresponding root is
/// `y_k = p/3 + w^k u + w^(2k) v`; we prefer the real branch with the largest
/// `y_k - p` (the square of the factor's linear coefficient).
fn select_resolvent_root(
    p: Coeff8,
    cap_p: Coeff8,
    cap_q: Coeff8,
    delta: Coeff8,
    big: &BigArena,
) -> usize {
    let pf = coeff_to_f64(p, big);
    let capf = coeff_to_f64(cap_p, big);
    let capqf = coeff_to_f64(cap_q, big);
    let deltaf = coeff_to_f64(delta, big);
    if !(pf.is_finite() && capf.is_finite() && capqf.is_finite() && deltaf.is_finite()) {
        return 0;
    }
    if capf == 0.0 {
        return 0;
    }
    let a = -capqf / 2.0;
    let b = deltaf.max(0.0).sqrt();
    let (ure, uim) = if deltaf < 0.0 {
        let r = (a * a + b * b).sqrt();
        let r3 = r.powf(1.0 / 3.0);
        let th = b.atan2(a) / 3.0;
        (r3 * th.cos(), r3 * th.sin())
    } else {
        let x = a + b;
        let s = if x < 0.0 { -1.0 } else { 1.0 };
        (s * x.abs().powf(1.0 / 3.0), 0.0)
    };
    // v = (-cap_p/3) / u
    let qq = -capf / 3.0;
    let den = ure * ure + uim * uim;
    let (vre, vim) = if den == 0.0 {
        (0.0, 0.0)
    } else {
        (qq * ure / den, -qq * uim / den)
    };
    let mut best = 0usize;
    let mut best_w = f64::NEG_INFINITY;
    for k in 0..3usize {
        let th = 2.0 * std::f64::consts::PI * (k as f64) / 3.0;
        let (wr, wi) = (th.cos(), th.sin());
        let (w2r, w2i) = (wr * wr - wi * wi, 2.0 * wr * wi);
        let zre = (wr * ure - wi * uim) + (w2r * vre - w2i * vim);
        let zim = (wr * uim + wi * ure) + (w2r * vim + w2i * vre);
        if zim.abs() > 1e-7 * zre.abs().max(1.0) {
            continue;
        }
        let y = pf / 3.0 + zre;
        let w = y - pf;
        if w > best_w {
            best_w = w;
            best = k;
        }
    }
    best
}

fn ferrari_roots(
    arena: &Arena,
    region: RegionKind,
    c: &[Coeff8],
    x_expr: ExprId,
) -> Option<Vec<ExprId>> {
    let base = || region;
    let big: &BigArena = arena.big_for(region);
    let a = c[4];
    let b = rational_div(c[3], a, big);
    let cc = rational_div(c[2], a, big);
    let d = rational_div(c[1], a, big);
    let e = rational_div(c[0], a, big);
    let four = Coeff8::from_small_int_const(4);
    let eight = Coeff8::from_small_int_const(8);
    let sixteen = Coeff8::from_small_int_const(16);
    let two = Coeff8::from_small_int_const(2);
    let three = Coeff8::from_small_int_const(3);
    let div_or = |x: Coeff8, y: Coeff8| x.div(y, big).unwrap_or(Coeff8::ZERO);
    // Depressed quartic t^4 + p t^2 + q t + r.
    let p = cc.sub(div_or(b.mul(b, big).mul(three, big), eight), big);
    let q = d
        .sub(div_or(b.mul(cc, big), two), big)
        .add(div_or(b.mul(b, big).mul(b, big), eight), big);
    let r = e
        .sub(div_or(b.mul(d, big), four), big)
        .add(div_or(b.mul(b, big).mul(cc, big), sixteen), big)
        .sub(
            div_or(
                b.mul(b, big).mul(b, big).mul(b, big).mul(three, big),
                Coeff8::from_small_int_const(256),
            ),
            big,
        );
    let shift = div_or(b, four);
    let shift_expr = coeff_expr(arena, region, shift);
    let make = |expr: ExprId| arena.sub(base(), expr, shift_expr);
    if q.is_zero(big) {
        // Biquadratic: t^2 = u with u^2 + p u + r = 0.
        let disc = p.mul(p, big).sub(r.mul(four, big), big);
        let sq = sqrt_expr(arena, region, coeff_expr(arena, region, disc));
        let neg_p = coeff_expr(arena, region, p.neg(big));
        let two_ = coeff_expr(arena, region, two);
        let u1 = arena
            .add(base(), &[neg_p, sq])
            .div_expr(arena, region, two_);
        let u2 = arena.sub(base(), neg_p, sq).div_expr(arena, region, two_);
        let roots = [
            sqrt_expr(arena, region, u1),
            arena.neg(base(), sqrt_expr(arena, region, u1)),
            sqrt_expr(arena, region, u2),
            arena.neg(base(), sqrt_expr(arena, region, u2)),
        ];
        return Some(roots.iter().map(|&t| make(t)).collect());
    }
    // Resolvent cubic. Writing the depressed quartic as
    //   (t^2 + alpha t + beta)(t^2 - alpha t + gamma),
    // we have p = beta + gamma - alpha^2, q = alpha (gamma - beta) and
    // r = beta gamma. With y = beta + gamma = p + alpha^2 this gives
    //   y^3 - p y^2 - 4 r y + (4 p r - q^2) = 0.
    // Depressing with y = z + p/3 yields z^3 + cap_p z + cap_q = 0.
    let q2 = q.mul(q, big);
    let p2 = p.mul(p, big);
    let cap_p = r.neg(big).mul(four, big).sub(div_or(p2, three), big);
    let cap_q = p2
        .mul(p, big)
        .mul(two, big)
        .neg(big)
        .div(three.mul(three, big).mul(three, big), big)
        .unwrap_or(Coeff8::ZERO)
        .add(div_or(p.mul(r, big).mul(eight, big), three), big)
        .sub(q2, big);
    let delta = cap_q
        .mul(cap_q, big)
        .div(four, big)
        .unwrap_or(Coeff8::ZERO)
        .add(
            cap_p
                .mul(cap_p, big)
                .mul(cap_p, big)
                .div(Coeff8::from_small_int_const(27), big)
                .unwrap_or(Coeff8::ZERO),
            big,
        );
    // Pick the Cardano branch whose resolvent root maximizes y - p = alpha^2:
    // a positive value keeps the two quadratic factors real, which is both
    // the stable branch and the one that avoids dividing by a vanishing
    // alpha. (alpha = 0 only when q = 0, handled separately above.)
    let k = select_resolvent_root(p, cap_p, cap_q, delta, big);
    let sqrt_delta = sqrt_expr(arena, region, coeff_expr(arena, region, delta));
    let third_p = div_or(p, three);
    let (u, v) = if cap_p.is_zero(big) {
        // z^3 = -cap_q: the real root is u = cbrt(-cap_q), v = 0.
        (real_cbrt_expr(arena, region, cap_q.neg(big)), ExprId::ZERO)
    } else {
        let neg_half_cq = coeff_expr(arena, region, cap_q.neg(big)).div_expr(
            arena,
            region,
            coeff_expr(arena, region, two),
        );
        let operand = arena.add(base(), &[neg_half_cq, sqrt_delta]);
        let u = if delta.is_negative(big) {
            // Casus irreducibilis: principal complex cube roots, whose
            // imaginary parts cancel in u + v.
            cbrt_expr(arena, region, operand)
        } else {
            // Real branch: cbrt keeps the sign of its argument, while a
            // principal complex root would leave a spurious imaginary part.
            let op_f = -coeff_to_f64(cap_q, big) / 2.0 + coeff_to_f64(delta, big).max(0.0).sqrt();
            if op_f < 0.0 {
                arena.neg(base(), cbrt_expr(arena, region, arena.neg(base(), operand)))
            } else {
                cbrt_expr(arena, region, operand)
            }
        };
        let neg_cap_p_over_3 = coeff_expr(arena, region, cap_p.neg(big)).div_expr(
            arena,
            region,
            coeff_expr(arena, region, three),
        );
        let v = arena.mul(
            base(),
            &[
                neg_cap_p_over_3,
                arena.pow(base(), u, arena.int(base(), -1)),
            ],
        );
        (u, v)
    };
    let w = omega(arena, region);
    let w2 = arena.pow(base(), w, arena.int(base(), 2));
    let z = match k {
        0 => arena.add(base(), &[u, v]),
        1 => arena.add(
            base(),
            &[arena.mul(base(), &[w, u]), arena.mul(base(), &[w2, v])],
        ),
        _ => arena.add(
            base(),
            &[arena.mul(base(), &[w2, u]), arena.mul(base(), &[w, v])],
        ),
    };
    let y = arena.add(base(), &[z, coeff_expr(arena, region, third_p)]);
    let z = arena.sub(base(), y, coeff_expr(arena, region, p));
    let alpha = sqrt_expr(arena, region, z);
    let q_expr = coeff_expr(arena, region, q);
    let q_over_alpha = arena.mul(
        base(),
        &[q_expr, arena.pow(base(), alpha, arena.int(base(), -1))],
    );
    let beta = div2(arena, region, arena.sub(base(), y, q_over_alpha));
    let gamma = div2(arena, region, arena.add(base(), &[y, q_over_alpha]));
    let alpha2 = arena.mul(base(), &[alpha, alpha]);
    let s1 = sqrt_expr(
        arena,
        region,
        arena.sub(
            base(),
            alpha2,
            coeff_expr(arena, region, four).mul_expr(arena, region, beta),
        ),
    );
    let s2 = sqrt_expr(
        arena,
        region,
        arena.sub(
            base(),
            alpha2,
            coeff_expr(arena, region, four).mul_expr(arena, region, gamma),
        ),
    );
    let neg_alpha = arena.neg(base(), alpha);
    let t1 = div2(arena, region, arena.add(base(), &[neg_alpha, s1]));
    let t2 = div2(arena, region, arena.sub(base(), neg_alpha, s1));
    let t3 = div2(arena, region, arena.add(base(), &[alpha, s2]));
    let t4 = div2(arena, region, arena.sub(base(), alpha, s2));
    let _ = x_expr;
    Some(vec![make(t1), make(t2), make(t3), make(t4)])
}

fn div2(arena: &Arena, region: RegionKind, e: ExprId) -> ExprId {
    e.div_expr(arena, region, arena.int(region, 2))
}

trait MulExpr {
    fn mul_expr(&self, arena: &Arena, region: RegionKind, other: ExprId) -> ExprId;
}

impl MulExpr for ExprId {
    fn mul_expr(&self, arena: &Arena, region: RegionKind, other: ExprId) -> ExprId {
        arena.mul(region, &[*self, other])
    }
}

// ----------------------------------------------------------------------
// PolyRoot
// ----------------------------------------------------------------------

/// A root of a univariate polynomial, in decreasing order of exactness.
#[derive(Clone, Debug)]
pub enum PolyRoot {
    /// Exact rational root.
    Rational(Coeff8),
    /// Exact radical expression (Cardano / Ferrari / quadratic formula).
    Radical(ExprId),
    /// Canonical `RootOf(poly, index)` extension node.
    RootOf(ExprId),
    /// Numerical approximation `[re, im]`.
    Numeric([f64; 2]),
}

/// Builds a canonical `RootOf(poly, index)` node in the legacy two-child
/// encoding (the variable is inferred from the polynomial).
pub fn root_of_node(arena: &Arena, poly: ExprId, index: u32) -> ExprId {
    let idx = arena.int(base(), index as i64);
    arena.intern_ext(base(), ExtNode::new(ExtKind::RootOf, 0, 0, 0), &[poly, idx])
}

/// Builds the modern `RootOf(poly, var, index)` node (children `[poly, var]`,
/// index in the extension auxiliary field).
pub fn root_of_node_with_var(arena: &Arena, poly: ExprId, var: ExprId, index: u32) -> ExprId {
    arena.root_of(base(), poly, var, index as usize)
}

/// Canonical `RootOf` ordering: real roots ascending first, then non-real
/// roots by `(re, im)`.
pub fn canonical_root_order(roots: &[[f64; 2]]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..roots.len()).collect();
    idx.zym_stable_by(|&a, &b| {
        let ra = roots[a];
        let rb = roots[b];
        let a_real = ra[1].abs() < 1e-9;
        let b_real = rb[1].abs() < 1e-9;
        b_real
            .cmp(&a_real)
            .then(ra[0].total_cmp(&rb[0]))
            .then(ra[1].total_cmp(&rb[1]))
    });
    idx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::Ordering;
    use zym_core::RegionKind;

    fn univar(arena: &Arena, name: &str, coeffs: &[(i64, u32)]) -> MPoly {
        let g = arena.intern_sym(RegionKind::Base, arena.symbol(name));
        // coeffs: (coefficient, exponent)
        let terms: Vec<ExprId> = coeffs
            .iter()
            .map(|&(c, e)| {
                let ce = arena.int(RegionKind::Base, c);
                let pe = arena.int(RegionKind::Base, e as i64);
                if e == 0 {
                    ce
                } else if e == 1 {
                    arena.mul(RegionKind::Base, &[ce, g])
                } else {
                    arena.mul(RegionKind::Base, &[ce, arena.pow(RegionKind::Base, g, pe)])
                }
            })
            .collect();
        let e = arena.add(RegionKind::Base, &terms);
        MPoly::from_dag(arena, e, &[g], Ordering::Lex).unwrap()
    }

    fn eval_dense(v: &[Coeff8], x: &Coeff8, big: &BigArena) -> f64 {
        let xf = coeff_to_f64(*x, big);
        v.iter()
            .rev()
            .fold(0.0, |acc, &c| acc * xf + coeff_to_f64(c, big))
    }

    #[test]
    fn isolate_wilkinson_8() {
        let arena = Arena::new(4);
        // (x-1)...(x-8)
        let mut coeffs: Vec<i128> = vec![1];
        for k in 1..=8i64 {
            let mut next = vec![0i128; coeffs.len() + 1];
            for (i, &c) in coeffs.iter().enumerate() {
                next[i] -= c * k as i128;
                next[i + 1] += c;
            }
            coeffs = next;
        }
        let big = &arena.base_big;
        let dense: Vec<Coeff8> = coeffs.iter().map(|&c| Coeff8::from_i128(c, big)).collect();
        let p = univar(
            &arena,
            "x",
            &coeffs
                .iter()
                .enumerate()
                .map(|(i, &c)| (c as i64, i as u32))
                .collect::<Vec<_>>(),
        );
        let ivs = isolate_real_roots(&p, 0, &arena);
        assert_eq!(ivs.len(), 8, "intervals: {ivs:?}");
        for (lo, hi) in &ivs {
            assert!(lo.cmp_content(*hi, big) != std::cmp::Ordering::Greater);
            if !lo.content_eq(*hi, big) {
                let fl = eval_dense(&dense, lo, big);
                let fh = eval_dense(&dense, hi, big);
                assert!(fl * fh < 0.0, "no sign change in ({lo:?},{hi:?})");
            }
        }
    }

    #[test]
    fn isolate_quartic_and_quintic() {
        let arena = Arena::new(4);
        let p = univar(&arena, "x", &[(-1, 0), (0, 1), (0, 2), (0, 3), (1, 4)]);
        let ivs = isolate_real_roots(&p, 0, &arena);
        assert_eq!(ivs.len(), 2);
        let q = univar(
            &arena,
            "x",
            &[(-1, 0), (-1, 1), (0, 2), (0, 3), (0, 4), (1, 5)],
        );
        let ivs = isolate_real_roots(&q, 0, &arena);
        assert_eq!(ivs.len(), 1);
    }

    #[test]
    fn isolate_multiple_roots() {
        let arena = Arena::new(4);
        // x^2 (x - 1)
        let p = univar(&arena, "x", &[(0, 0), (0, 1), (-1, 2), (1, 3)]);
        let ivs = isolate_real_roots(&p, 0, &arena);
        assert_eq!(ivs.len(), 2);
    }

    #[test]
    fn refine_narrows_the_interval() {
        let arena = Arena::new(4);
        let p = univar(
            &arena,
            "x",
            &[(-1, 0), (-1, 1), (0, 2), (0, 3), (0, 4), (1, 5)],
        );
        let ivs = isolate_real_roots(&p, 0, &arena);
        let (lo, hi) = refine_root_interval(&p, ivs[0], 40, 0, &arena);
        let big = &arena.base_big;
        let width = hi.sub(lo, big);
        let mut den = Integer::from(1u32);
        for _ in 0..40 {
            den = den * Integer::from(2u32);
        }
        let threshold = Coeff8::demote(BigVal::from_parts(Integer::from(1u32), den).unwrap(), big);
        assert!(width.cmp_content(threshold, big) != std::cmp::Ordering::Greater);
    }

    #[test]
    fn numeric_roots_vieta_and_residual() {
        let arena = Arena::new(4);
        let p = univar(&arena, "x", &[(-6, 0), (11, 1), (-6, 2), (1, 3)]); // (x-1)(x-2)(x-3)
        let rs = numerical_roots(&p, 0, &arena);
        assert_eq!(rs.len(), 3);
        let big = &arena.base_big;
        let dense = dense_coeffs_in(&p, 0, &arena).unwrap();
        for r in &rs {
            let z = [r[0], r[1]];
            let val = horner_complex(
                &dense
                    .iter()
                    .map(|&c| coeff_to_f64(c, big))
                    .collect::<Vec<_>>(),
                z,
            );
            assert!(cabs2(val).sqrt() < 1e-10);
        }
        let sum: f64 = rs.iter().map(|r| r[0]).sum();
        assert!((sum - 6.0).abs() < 1e-9);
        let prod: f64 = rs.iter().map(|r| r[0]).product();
        assert!((prod - 6.0).abs() < 1e-9);
    }
}
