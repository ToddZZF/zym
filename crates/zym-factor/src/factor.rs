//! Squarefree factorization (Yun's algorithm, multivariate form).
//!
//! For a primitive `f` in characteristic zero whose content with respect to a
//! variable `x_j` is constant, every irreducible factor of `f` depends on
//! `x_j`, and
//!
//! ```text
//! g = gcd(f, df/dx_j) = prod_i h_i^(m_i - 1)
//! ```
//!
//! when `f = prod_i h_i^(m_i)` with the `h_i` irreducible. A single partial
//! derivative therefore replaces the gcd with all partials; the content in
//! `x_j` is peeled off first, recursively decomposed and merged back by
//! multiplicity. Repeating the peeling step on `g` yields
//!
//! ```text
//! w_j = prod_{m_i >= j} h_i,   f_j = w_j / w_{j+1} = prod_{m_i = j} h_i,
//! f = c * prod_j f_j^j.
//! ```
//!
//! This is exactly Yun's squarefree decomposition expressed through
//! multivariate GCDs; no univariate factorisation is involved.

use std::collections::BTreeMap;

use zym_core::{Arena, BigArena, Coeff8, Nmod};
use zym_poly::mpoly::{MPoly, NmodMPoly};

use crate::gcd_dispatch::gcd;
use crate::zpoly;

/// Canonical irreducible factorization of a polynomial over `Z`.
///
/// `unit` is the exact content times sign, so every factor is primitive with a
/// positive leading coefficient. The factor list is sorted deterministically
/// by `(total degree, lexicographic term order)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Factorization {
    pub unit: Coeff8,
    pub factors: Vec<(MPoly, u32)>,
}

impl Factorization {
    /// Multiplies the factors back together (used by tests and debug checks).
    pub fn reconstruct(&self, arena: &Arena) -> MPoly {
        let ctx = if let Some((f, _)) = self.factors.first() {
            f.ctx.clone()
        } else {
            zym_poly::ctx::MPolyCtx::new(1, zym_poly::Ordering::Lex)
        };
        let mut out = MPoly::constant(&ctx, self.unit);
        for (f, m) in &self.factors {
            let mut acc = MPoly::one(&ctx);
            for _ in 0..*m {
                acc = zym_poly::mul_johnson(&acc, f, arena);
            }
            out = zym_poly::mul_johnson(&out, &acc, arena);
        }
        out.normalize(arena);
        out
    }
}

/// Canonical factorization over `F_p`: `unit * prod factors[i]^e`.
#[derive(Clone, Debug)]
pub struct NmodFactorization {
    pub unit: u64,
    /// Monic irreducible factors with multiplicities, sorted by
    /// `(degree, coefficient vector)`.
    pub factors: Vec<(NmodMPoly, u32)>,
}

impl PartialEq for NmodFactorization {
    fn eq(&self, other: &Self) -> bool {
        self.unit == other.unit
            && self.factors.len() == other.factors.len()
            && self
                .factors
                .iter()
                .zip(other.factors.iter())
                .all(|(a, b)| a.0 == b.0 && a.1 == b.1)
    }
}

impl Eq for NmodFactorization {}

/// The decomposition `f = content * prod factors[i].0 ^ factors[i].1`.
#[derive(Clone, Debug)]
pub struct SquarefreeFactors {
    pub content: Coeff8,
    /// `(squarefree component, multiplicity)` in increasing multiplicity order.
    pub factors: Vec<(MPoly, u32)>,
}

/// Prime used by [`squarefree_certificate`]; a 30-bit prime keeps every
/// product inside a `u64`.
const CERT_PRIME: u64 = 998_244_353;

/// Deterministic evaluation points in `F_p` (nonzero, small, distinct).
const CERT_POINTS: [u64; 3] = [2, 3, 5];

/// Reduces an integer coefficient modulo `p`; `None` for a non-integral or
/// unrepresentable coefficient.
fn coeff_mod_p(c: Coeff8, p: u64, big: &BigArena) -> Option<u64> {
    let p128 = p as i128;
    if let Some(v) = c.as_small_int() {
        return Some(((v as i128).rem_euclid(p128)) as u64);
    }
    if let Some((n, d)) = c.as_small_rat() {
        return if d == 1 {
            Some(((n as i128).rem_euclid(p128)) as u64)
        } else {
            None
        };
    }
    let v = c.to_bigval(big);
    if v.den != 1 {
        return None;
    }
    let m = i128::try_from(&v.num).ok()?;
    Some(m.rem_euclid(p128) as u64)
}

/// Provably sound one-point-per-variable squarefree certificate.
///
/// For every active variable `x_j` the other variables are specialized at a
/// deterministic point of `F_p`, giving a univariate image. The certificate
/// passes only when some point (i) preserves `deg_{x_j}` and (ii) yields a
/// squarefree image (`gcd(f, f') == 1` over `F_p`).
///
/// Soundness: if `f = g^2 h` with `g` non-constant then `g` has positive degree
/// in at least one active `x_j`. Degree preservation gives
/// `lc_{x_j}(f)(alpha) != 0`, and `lc(f) = lc(g)^2 lc(h)`, so `lc(g)(alpha) != 0`
/// and `deg(g(alpha)) = deg(g) >= 1`; hence `g(alpha) | gcd(f(alpha), f'(alpha))`
/// and the image is not squarefree. No degree-preserving point can pass for
/// that `j`, so a passing certificate proves `f` squarefree. Failing to certify
/// only means the caller runs the general Yun decomposition.
fn squarefree_certificate(f: &MPoly, big: &BigArena) -> bool {
    let ctx = &f.ctx;
    if f.len() < 2 {
        return false;
    }
    let maxes = f.max_per_var_small();
    let active: Vec<usize> = (0..ctx.nvars).filter(|&j| maxes[j] > 0).collect();
    if active.len() < 2 {
        return false;
    }
    // The certificate packs its own 16-bit-per-variable key, so it does not
    // depend on the caller's field width (the factor pipeline works in 64-bit
    // fields, i.e. several words per exponent vector).
    const CBITS: u32 = 16;
    const CMAX: u64 = (1 << CBITS) - 1;
    if maxes.iter().any(|&d| d > CMAX) || ctx.nvars > 4 {
        return false;
    }
    // One tabulation of (packed exponents, coefficient mod p); with a
    // single-word packing the exponent vector *is* a `u64`, so this allocates
    // nothing per term.
    let mut terms: Vec<(u64, u64)> = Vec::with_capacity(f.len());
    let m = Nmod::new(CERT_PRIME);
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..f.len() {
        let Some(c) = coeff_mod_p(f.coeffs[i], CERT_PRIME, big) else {
            return false;
        };
        if c != 0 {
            ctx.unpack(f.exps_of(i), &mut vars);
            let mut key = 0u64;
            for (v, &e) in vars.iter().enumerate() {
                key |= e << (v as u32 * CBITS);
            }
            terms.push((key, c));
        }
    }
    if terms.is_empty() {
        return false;
    }
    for &j in &active {
        let dj = maxes[j] as usize;
        let mut certified = false;
        for &pt in &CERT_POINTS {
            // Build the univariate image x_j -> t, others -> pt^(index+1).
            let mut dense = vec![0u64; dj + 1];
            for (key, c) in &terms {
                let mut cc = *c;
                let mut k = 0usize;
                for v in 0..ctx.nvars {
                    let e = (key >> (v as u32 * CBITS)) & CMAX;
                    if v == j {
                        continue;
                    }
                    if e == 0 {
                        k += 1;
                        continue;
                    }
                    // The k-th non-main variable is evaluated at pt^(k+1),
                    // raised to its exponent.
                    let b = zym_core::primes::pow_mod_u64(pt, k as u64 + 1, CERT_PRIME);
                    let mut pw = 1u64;
                    for _ in 0..e {
                        pw = m.mul(pw, b);
                    }
                    cc = m.mul(cc, pw);
                    k += 1;
                }
                let ej = ((key >> (j as u32 * CBITS)) & CMAX) as usize;
                dense[ej] = m.add(dense[ej], cc);
            }
            while dense.last() == Some(&0) {
                dense.pop();
            }
            let dbg = std::env::var_os("ZYM_CERT_TRACE").is_some();
            if dense.len() != dj + 1 {
                if dbg {
                    eprintln!(
                        "cert: var {j} pt {pt} degree drop {} != {}",
                        dense.len(),
                        dj + 1
                    );
                }
                continue; // degree dropped: try another point
            }
            // gcd(f, f') == 1 over F_p?
            let mut deriv = vec![0u64; dense.len().saturating_sub(1)];
            for (e, &c) in dense.iter().enumerate().skip(1) {
                deriv[e - 1] = m.mul(c, (e as u64) % CERT_PRIME);
            }
            while deriv.last() == Some(&0) {
                deriv.pop();
            }
            if deriv.is_empty() {
                continue; // constant image: no information, try another point
            }
            let g = zym_poly::div::univar_gcd_dense_mod(&dense, &deriv, m);
            if dbg {
                eprintln!(
                    "cert: var {j} pt {pt} gcd degree {}",
                    g.len().saturating_sub(1)
                );
            }
            if g.len() == 1 && g[0] != 0 {
                certified = true;
                break;
            }
            // A degree-preserving image that is not squarefree is not proof of
            // anything (a squarefree input can specialize badly), but declining
            // here is sound and keeps the failure cost to one gcd. Try another
            // point only when the degree dropped, where the image carries no
            // information about this variable.
            return false;
        }
        if !certified {
            return false;
        }
    }
    true
}

/// Runtime escape hatch for the A/B ledger: `ZYM_SF_CERT=0` disables the
/// modular squarefree certificate (default on). Read once per process.
fn cert_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("ZYM_SF_CERT")
            .map(|v| v != "0")
            .unwrap_or(true)
    })
}

/// Yields `f = c * prod_i f_i^i` with every `f_i` squarefree and primitive
/// with a positive leading coefficient.
/// Multivariate gcd used by the squarefree decomposition. In exactly two
/// variables the certified dense bivariate gcd is tried first (it strips the
/// content with respect to the main variable before evaluating, so factors
/// depending only on the evaluation variable survive); everything else falls
/// back to the general Brown/Zippel gcd.
/// Reads `ZYM_BGCD` once per process (default on).
fn bgcd_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("ZYM_BGCD")
            .map(|v| v != "0")
            .unwrap_or(true)
    })
}

fn squarefree_gcd(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    // A/B switch: `ZYM_BGCD=0` restores the general gcd.
    if bgcd_enabled() {
        if let Some(g) = crate::bgcd::try_bivariate_gcd(a, b, arena) {
            return g;
        }
    }
    gcd(a, b, arena)
}

pub fn factor_squarefree(f: &MPoly, arena: &Arena) -> SquarefreeFactors {
    let _stage = zym_core::timer("fsf");
    let big: &BigArena = arena.big_for(f.ctx.region);
    let cleared = zpoly::clear_denominators(f, big).unwrap_or_else(|| f.clone());
    if cleared.is_empty() {
        return SquarefreeFactors {
            content: Coeff8::ZERO,
            factors: Vec::new(),
        };
    }
    let (mut content, pp) = zpoly::content_and_pp(&cleared, big);
    let w = if pp.is_empty() {
        pp
    } else if pp.coeffs[0].is_negative(big) {
        content = content.neg(big);
        zpoly::neg(&pp, big)
    } else {
        pp
    };
    if zpoly::is_constant(&w) {
        return SquarefreeFactors {
            content,
            factors: Vec::new(),
        };
    }
    // Provably sound squarefree certificate: when every active variable admits
    // a degree-preserving squarefree specialization modulo a prime, `w` is
    // squarefree and needs neither a multivariate gcd nor a division.
    if cert_enabled() {
        let _t = zym_core::timer("fsf.cert");
        if squarefree_certificate(&w, big) {
            zym_core::timer("fsf.cert.pass").map(drop);
            return SquarefreeFactors {
                content,
                factors: vec![(w, 1)],
            };
        }
        zym_core::timer("fsf.cert.fail").map(drop);
    }

    // Split off the content with respect to the lowest-degree active
    // variable. The remaining polynomial is primitive in that variable, so
    // every one of its irreducible factors depends on it and the gcd with a
    // single partial derivative already equals `prod h_i^(m_i - 1)`.
    let active_var = (0..w.ctx.nvars)
        .filter(|&j| zpoly::deg_in_var(&w, j) > 0)
        .min_by_key(|&j| (zpoly::deg_in_var(&w, j), j))
        .expect("non-constant polynomial has an active variable");
    let var_content = if w.ctx.nvars == 1 {
        // A univariate primitive polynomial already has content one.
        MPoly::one(&w.ctx)
    } else {
        zpoly::content_var(&w, active_var, arena)
    };
    let mut factors = Vec::new();
    let work = if zpoly::is_constant(&var_content) {
        w
    } else {
        let inner = factor_squarefree(&var_content, arena);
        // `var_content` is primitive in the integer-content sense, but its
        // squarefree components may still be monic-normalised; fold the exact
        // scalar recovered by the recursive call back into `content`.
        content = content.mul(inner.content, big);
        factors = inner.factors;
        w.divides(&var_content, big)
            .expect("variable content divides the polynomial")
    };

    // Yun's recurrence on the multivariate radical:
    //   g = gcd(f, df/dx_j)      = prod h_i^(m_i - 1)
    //   w = f / g                = prod h_i (the radical)
    //   loop: y = gcd(w, g); z = w / y gives the multiplicity-i component,
    //         then w <- y, g <- g / y.
    let mut g = {
        let d = zpoly::derivative(&work, active_var, arena);
        if d.is_empty() {
            MPoly::constant(&work.ctx, Coeff8::ONE)
        } else {
            let g = {
                let _t = zym_core::timer("fsf.gcd");
                squarefree_gcd(&work, &d, arena)
            };
            if g.is_empty() {
                MPoly::constant(&work.ctx, Coeff8::ONE)
            } else {
                g
            }
        }
    };
    let mut radical = {
        let _t = zym_core::timer("fsf.divides");
        work.divides(&g, big).expect("radical divides f")
    };
    radical = zpoly::primitive_positive(&radical, arena);
    let mut work_factors = Vec::new();
    let mut multiplicity: u32 = 1;
    while !radical.is_empty() && !zpoly::is_constant(&radical) {
        let y = squarefree_gcd(&radical, &g, arena);
        let z = radical.divides(&y, big).expect("component divides radical");
        let z = zpoly::primitive_positive(&z, arena);
        if !zpoly::is_constant(&z) && !z.is_empty() {
            work_factors.push((z, multiplicity));
        }
        g = if y.is_empty() || zpoly::is_constant(&y) {
            MPoly::constant(&radical.ctx, Coeff8::ONE)
        } else {
            zpoly::primitive_positive(
                &g.divides(&y, big).expect("quotient of the gcd chain"),
                arena,
            )
        };
        radical = zpoly::primitive_positive(&y, arena);
        multiplicity += 1;
        if multiplicity > 10_000 {
            break;
        }
    }
    let factors = merge_components(factors, work_factors, arena);
    // Derive the scalar from the exact product: the Yun components are
    // primitive (and often monic), so the contents divided out above are not
    // recoverable from `content` alone. `exact_unit` makes
    // `content * prod(f_i^m_i) == f` hold identically, including rational
    // inputs where `clear_denominators` introduced a scale.
    let content = match zpoly::exact_unit(f, &factors, arena) {
        Some(c) => c,
        None => {
            debug_assert!(false, "squarefree factorization reconstruction failed");
            content
        }
    };
    SquarefreeFactors { content, factors }
}

/// Merges two component lists ordered by increasing multiplicity, multiplying
/// the squarefree components that share a multiplicity.
fn merge_components(
    first: Vec<(MPoly, u32)>,
    second: Vec<(MPoly, u32)>,
    arena: &Arena,
) -> Vec<(MPoly, u32)> {
    if first.is_empty() {
        return second;
    }
    if second.is_empty() {
        return first;
    }
    let mut merged: BTreeMap<u32, MPoly> = BTreeMap::new();
    for (comp, multiplicity) in first.into_iter().chain(second) {
        let p = match merged.remove(&multiplicity) {
            Some(prev) => zym_poly::mul_johnson(&prev, &comp, arena),
            None => comp,
        };
        merged.insert(multiplicity, p);
    }
    merged
        .into_iter()
        .map(|(multiplicity, mut comp)| {
            comp.normalize(arena);
            (comp, multiplicity)
        })
        .collect()
}
