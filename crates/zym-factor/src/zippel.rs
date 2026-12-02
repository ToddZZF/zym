//! Zippel's sparse interpolation GCD.
//!
//! The recursive skeleton matches Brown's algorithm, but instead of
//! re-interpolating the whole support of every image, the support of the first
//! valid modular image is **locked** into [`Gmarks`] segments (terms grouped by
//! the exponent of the main variable). Subsequent images are evaluated at the
//! powers `beta^1, beta^2, ...`; an image whose support is not contained in the
//! locked support invalidates that beta group and a fresh base point is drawn.
//! Each segment is recovered by solving a small Vandermonde system
//! (Newton/Horner mixed form).
//!
//! Verification is still exact trial division. Whenever the support-locked
//! path cannot certify the result, the routine falls back to Brown's dense
//! interpolation, so the public entry points are always correct.

use zym_core::{Arena, Nmod};
use zym_poly::mpoly::{MPoly, NmodMPoly};

use crate::brown;
use crate::nmod_ops::{
    content_var, deg_in_var, eval_var, interpolate, lc_in_var, monic, mul, normalize_image,
};

/// Locked support: terms grouped into contiguous segments by their exponent in
/// `seg_var` (FLINT's `Gmarks`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gmarks {
    pub seg_var: usize,
    /// Start index of each segment in `exps`; the last entry is `exps.len()`.
    pub marks: Vec<usize>,
    pub exps: Vec<Vec<u64>>,
}

impl Gmarks {
    /// Builds the mark table from a locked support set (the `seg_var` exponent
    /// is zeroed because the support is taken after evaluation).
    pub fn fill(support: &[Vec<u64>], seg_var: usize) -> Self {
        let mut exps: Vec<Vec<u64>> = support.to_vec();
        exps.sort();
        exps.dedup();
        // Segment boundaries: group by the seg_var exponent, descending.
        exps.zym_stable_by(|a, b| b[seg_var].cmp(&a[seg_var]).then_with(|| a.cmp(b)));
        let mut marks = Vec::new();
        let mut last: Option<u64> = None;
        for (i, e) in exps.iter().enumerate() {
            if last != Some(e[seg_var]) {
                marks.push(i);
                last = Some(e[seg_var]);
            }
        }
        marks.push(exps.len());
        Self {
            seg_var,
            marks,
            exps,
        }
    }

    pub fn n_segments(&self) -> usize {
        self.marks.len().saturating_sub(1)
    }

    pub fn contains(&self, exp: &[u64]) -> bool {
        self.exps.iter().any(|e| e == exp)
    }
}

/// Sparse image: packed monomial -> coefficient, restricted to the locked
/// support (missing monomials are implicitly zero).
fn image_values(p: &NmodMPoly, var: usize, marks: &Gmarks) -> Option<Vec<(Vec<u64>, u64)>> {
    let mut out = Vec::with_capacity(p.len());
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        vars[var] = 0;
        if !marks.contains(&vars) {
            return None;
        }
        out.push((vars.clone(), p.coeffs[i]));
    }
    Some(out)
}

// ----------------------------------------------------------------------
// Z_p Zippel
// ----------------------------------------------------------------------

/// Sparse Zippel GCD over `Z_p`, normalised to monic. Falls back to Brown's
/// dense interpolation if the support-locked path cannot certify a candidate.
pub fn gcd_zippel_nmod(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    assert_eq!(a.ctx, b.ctx, "polynomial contexts must match");
    assert_eq!(a.mod_ctx, b.mod_ctx, "moduli must match");
    if a.ctx.nvars == 0 {
        return NmodMPoly::one(&a.ctx, a.mod_ctx);
    }
    if let Some(var) = crate::brown::single_support_var(a, b) {
        return zym_poly::div::univariate_gcd_in_var(a, b, var);
    }
    // The degree-based variable ordering is safe for the common low-dimensional
    // cases. At four or more variables the support-locking segments (which are
    // built around the original main variable) degenerate and the fixed beta
    // windows can exhaust their point budget, so those keep the input order.
    if a.ctx.nvars <= 3 {
        if let Some(perm) = crate::brown::eval_permutation(a, b) {
            // Only pay for the permutation when the degree spread is material.
            let da = a.max_per_var();
            let db = b.max_per_var();
            let score = |v: usize| {
                if da[v] > 0 && db[v] > 0 {
                    da[v].min(db[v])
                } else {
                    u64::MAX
                }
            };
            if perm[0] != 0 && score(perm[0]) + 1 < score(0) {
                let ap = crate::brown::permute_vars(a, &perm);
                let bp = crate::brown::permute_vars(b, &perm);
                let g = zippel_rec(&ap, &bp, 0, a.ctx.nvars - 1);
                let mut inv = vec![0usize; perm.len()];
                for (new, &old) in perm.iter().enumerate() {
                    inv[old] = new;
                }
                return crate::brown::permute_vars(&g, &inv);
            }
        }
    }
    zippel_rec(a, b, 0, a.ctx.nvars - 1)
}

fn zippel_rec(a: &NmodMPoly, b: &NmodMPoly, lo: usize, hi: usize) -> NmodMPoly {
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
    // Dense leaf: only `hi` remains, so content extraction is overhead.
    if lo == hi {
        return zym_poly::div::univariate_gcd_in_var(a, b, hi);
    }
    let ca = content_var(a, hi);
    let cb = content_var(b, hi);
    let ap = a.divides(&ca).expect("content divides");
    let bp = b.divides(&cb).expect("content divides");
    let cg = if lo == hi {
        NmodMPoly::one(&ctx, m)
    } else {
        zippel_rec(&ca, &cb, lo, hi - 1)
    };
    let pg = if ap.len() == 1 || bp.len() == 1 {
        NmodMPoly::one(&ctx, m)
    } else if lo == hi {
        zym_poly::div::univariate_gcd_in_var(&ap, &bp, hi)
    } else {
        match zippel_primitive(&ap, &bp, lo, hi) {
            Some(g) => g,
            None => brown::gcd_brown_nmod(&ap, &bp),
        }
    };
    let pg = pg
        .repack_to_fit(&ctx)
        .expect("zippel image fits the input context");
    monic(&mul(&cg, &pg))
}

fn zippel_primitive(a: &NmodMPoly, b: &NmodMPoly, lo: usize, hi: usize) -> Option<NmodMPoly> {
    let m = a.mod_ctx;
    if deg_in_var(a, lo) == 0 && deg_in_var(b, lo) == 0 {
        return Some(zippel_rec(a, b, lo + 1, hi));
    }
    if deg_in_var(a, lo) == 0 {
        let cb = content_var(b, lo);
        return Some(zippel_rec(a, &cb, lo + 1, hi));
    }
    if deg_in_var(b, lo) == 0 {
        let ca = content_var(a, lo);
        return Some(zippel_rec(&ca, b, lo + 1, hi));
    }
    let gamma = {
        let ga = lc_in_var(a, hi);
        let gb = lc_in_var(b, hi);
        zippel_rec(&ga, &gb, lo, hi - 1)
    };
    let d = deg_in_var(a, lo).min(deg_in_var(b, lo)) as usize;
    let need = 2 * d + 2;

    // Try up to 10 distinct beta bases. Each base contributes the point
    // sequence beta^1, beta^2, ...
    let mut beta = 2u64;
    let mut groups = 0u32;
    while groups < 10 && beta + 64 < m.n {
        groups += 1;
        let Some(points) = power_points(beta, need + 8, m) else {
            beta += 1;
            continue;
        };
        let mut alphas: Vec<u64> = Vec::with_capacity(need);
        let mut images: Vec<NmodMPoly> = Vec::with_capacity(need);
        let mut marks: Option<Gmarks> = None;
        for &alpha in &points {
            let a_eval = eval_var(a, lo, alpha);
            let b_eval = eval_var(b, lo, alpha);
            let gamma_alpha = eval_var(&gamma, lo, alpha);
            if a_eval.is_empty()
                || b_eval.is_empty()
                || gamma_alpha.is_empty()
                || deg_in_var(&a_eval, hi) != deg_in_var(a, hi)
                || deg_in_var(&b_eval, hi) != deg_in_var(b, hi)
            {
                continue;
            }
            let g_img = zippel_rec(&a_eval, &b_eval, lo + 1, hi);
            let Some(image) = normalize_image(&g_img, &gamma_alpha, hi) else {
                continue;
            };
            // Support locking.
            let img_support = support_of(&image, lo);
            match &marks {
                None => {
                    marks = Some(Gmarks::fill(&img_support, hi));
                }
                Some(existing) => {
                    if img_support.iter().any(|e| !existing.contains(e)) {
                        // Support mismatch: discard the whole beta group.
                        break;
                    }
                }
            }
            alphas.push(alpha);
            images.push(image);
            if images.len() == need {
                let mm = marks.as_ref().expect("locked support");
                if let Some(h) = interpolate_locked(&images, &alphas, lo, hi, mm, m) {
                    if let Some(g) = certify_candidate(&h, a, b, hi) {
                        return Some(g);
                    }
                }
                // Fall back to a sliding sparse window over the locked support.
                if let Some(hm) = marks.clone() {
                    for start in 1..images.len() {
                        if start + need > images.len() {
                            break;
                        }
                        if let Some(h) =
                            interpolate_locked(&images[start..], &alphas[start..], lo, hi, &hm, m)
                        {
                            if let Some(g) = certify_candidate(&h, a, b, hi) {
                                return Some(g);
                            }
                        }
                    }
                }
                break;
            }
        }
        beta += 1;
    }
    None
}

fn support_of(p: &NmodMPoly, var: usize) -> Vec<Vec<u64>> {
    let mut vars = vec![0u64; p.ctx.nvars];
    let mut out = Vec::with_capacity(p.len());
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        vars[var] = 0;
        out.push(vars.clone());
    }
    out
}

/// Removes the main-variable content from an interpolated candidate and
/// verifies it by exact trial division. The candidate is shrunk back to the
/// input packing first because interpolation may have widened it.
fn certify_candidate(h: &NmodMPoly, a: &NmodMPoly, b: &NmodMPoly, hi: usize) -> Option<NmodMPoly> {
    let ch = content_var(h, hi);
    let g = h.divides(&ch)?;
    let g = monic(&g);
    let g = g.repack_to_fit(&a.ctx)?;
    if a.divides(&g).is_some() && b.divides(&g).is_some() {
        Some(g)
    } else {
        None
    }
}

/// Distinct positive powers `beta^1 .. beta^n mod p` (up to a cycle). Returns
/// `None` if fewer than `n` distinct values exist.
fn power_points(beta: u64, n: usize, m: Nmod) -> Option<Vec<u64>> {
    let mut out = Vec::with_capacity(n);
    let mut cur = 1u64;
    for _ in 0..n {
        cur = m.mul(cur, beta);
        if cur == 0 || out.contains(&cur) {
            return None;
        }
        out.push(cur);
    }
    Some(out)
}

fn interpolate_locked(
    images: &[NmodMPoly],
    alphas: &[u64],
    var: usize,
    seg_var: usize,
    marks: &Gmarks,
    m: Nmod,
) -> Option<NmodMPoly> {
    let n = images.len();
    if n == 0 || n > alphas.len() {
        return None;
    }
    let ctx = images[0].ctx.clone();
    let mut terms: Vec<(Vec<u64>, u64)> = Vec::new();
    // Per-segment Vandermonde solve. The values of each support monomial form
    // a column; Newton interpolation solves the system in O(n^2). The images
    // are exactly normalised (their main-variable leading coefficient is
    // gamma(alpha)), so no additional scaling system is required.
    let mut key_count = 0usize;
    for seg in 0..marks.n_segments() {
        let slice = &marks.exps[marks.marks[seg]..marks.marks[seg + 1]];
        if slice.is_empty() {
            continue;
        }
        let mut rows: Vec<Vec<u64>> = Vec::with_capacity(n);
        for img in images.iter().take(n) {
            let vals = image_values(img, var, marks)?;
            let mut row = vec![0u64; slice.len()];
            for (j, mon) in slice.iter().enumerate() {
                row[j] = vals
                    .iter()
                    .find(|(e, _)| e == mon)
                    .map(|(_, c)| *c)
                    .unwrap_or(0);
            }
            rows.push(row);
        }
        // Solve each monomial independently.
        for (j, mon) in slice.iter().enumerate() {
            let values: Vec<u64> = rows.iter().map(|r| r[j]).collect();
            let coeffs = interpolate(&alphas[..n], &values, m);
            for (deg, &c) in coeffs.iter().enumerate() {
                if c != 0 {
                    let mut e = mon.clone();
                    e[var] = deg as u64;
                    terms.push((e, c));
                }
            }
            key_count += 1;
        }
    }
    if key_count == 0 {
        return None;
    }
    let _ = seg_var;
    Some(crate::nmod_ops::pack_terms_nmod(&ctx, terms, m))
}

// ----------------------------------------------------------------------
// Z Zippel wrapper
// ----------------------------------------------------------------------

/// GCD over `Q` using the sparse Zippel image generator at every prime.
pub fn gcd_zippel_z(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    brown::gcd_z_core(a, b, arena, true)
}

use zym_core::sort::ZymSort;
