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

use zym_core::{Arena, BigArena, Coeff8};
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

/// Yields `f = c * prod_i f_i^i` with every `f_i` squarefree and primitive
/// with a positive leading coefficient.
pub fn factor_squarefree(f: &MPoly, arena: &Arena) -> SquarefreeFactors {
    let big: &BigArena = &arena.base_big;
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
        // `var_content` is primitive positive, so its scalar content is one.
        debug_assert!(inner.content.is_one(big));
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
            let g = gcd(&work, &d, arena);
            if g.is_empty() {
                MPoly::constant(&work.ctx, Coeff8::ONE)
            } else {
                g
            }
        }
    };
    let mut radical = work.divides(&g, big).expect("radical divides f");
    radical = zpoly::primitive_positive(&radical, arena);
    let mut work_factors = Vec::new();
    let mut multiplicity: u32 = 1;
    while !radical.is_empty() && !zpoly::is_constant(&radical) {
        let y = gcd(&radical, &g, arena);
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
    SquarefreeFactors {
        content,
        factors: merge_components(factors, work_factors, arena),
    }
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
