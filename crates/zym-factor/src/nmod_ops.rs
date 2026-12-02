//! Arithmetic helpers for `NmodMPoly` used by the modular gcd algorithms:
//! evaluation in one variable, coefficient extraction, exact division,
//! content/gcd recursion, and Newton interpolation.

use std::collections::BTreeMap;

use zym_core::Nmod;
use zym_poly::ctx::MPolyCtx;
use zym_poly::mpoly::{add_polys_nmod, NmodMPoly};

/// `a + b`.
pub fn add(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    add_polys_nmod(a, b, a.mod_ctx)
}

/// `a - b`.
pub fn sub(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    add(a, &neg(b))
}

/// `-a`.
pub fn neg(a: &NmodMPoly) -> NmodMPoly {
    let m = a.mod_ctx;
    let mut out = NmodMPoly::with_capacity(a.ctx.clone(), m, a.len());
    for i in 0..a.len() {
        out.push_term(a.exps_of(i), m.neg(a.coeffs[i]));
    }
    out
}

/// Multiplies every coefficient by `c`.
pub fn scalar_mul(a: &NmodMPoly, c: u64) -> NmodMPoly {
    a.scalar_mul(c)
}

/// Exact equality of terms and coefficients (contexts and moduli must match).
pub fn equal(a: &NmodMPoly, b: &NmodMPoly) -> bool {
    a.ctx == b.ctx && a.mod_ctx == b.mod_ctx && a.coeffs == b.coeffs && a.exps == b.exps
}

pub fn is_zero(a: &NmodMPoly) -> bool {
    a.is_empty()
}

pub fn is_constant(a: &NmodMPoly) -> bool {
    a.len() == 1 && a.exps.iter().all(|&e| e == 0)
}

/// Degree of `p` in `var` (0 for the zero polynomial).
pub fn deg_in_var(p: &NmodMPoly, var: usize) -> u64 {
    if p.is_empty() {
        return 0;
    }
    p.max_per_var()[var]
}

/// Splits `p` into `(exponent, coefficient polynomial)` pairs ordered by
/// descending exponent in `var`. Coefficient polynomials keep the same context
/// with the `var` exponent zeroed.
pub fn coeff_terms(p: &NmodMPoly, var: usize) -> Vec<(u64, NmodMPoly)> {
    let mut groups: BTreeMap<u64, NmodMPoly> = BTreeMap::new();
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let e = vars[var];
        vars[var] = 0;
        let packed = p.ctx.pack(&vars);
        vars[var] = e;
        let entry = groups
            .entry(e)
            .or_insert_with(|| NmodMPoly::new(p.ctx.clone(), p.mod_ctx));
        entry.push_term(&packed, p.coeffs[i]);
    }
    let mut out: Vec<(u64, NmodMPoly)> = groups.into_iter().collect();
    out.zym_stable_by(|a, b| b.0.cmp(&a.0));
    for (_, poly) in out.iter_mut() {
        poly.normalize();
    }
    out
}

/// Leading coefficient of `p` with respect to `var`.
pub fn lc_in_var(p: &NmodMPoly, var: usize) -> NmodMPoly {
    let d = deg_in_var(p, var);
    let mut out = NmodMPoly::new(p.ctx.clone(), p.mod_ctx);
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        if vars[var] == d {
            vars[var] = 0;
            out.push_term(&p.ctx.pack(&vars), p.coeffs[i]);
            vars[var] = d;
        }
    }
    out.normalize();
    out
}

/// Evaluates `p` at `var = alpha`, leaving the other variables untouched.
pub fn eval_var(p: &NmodMPoly, var: usize, alpha: u64) -> NmodMPoly {
    let m = p.mod_ctx;
    let alpha = alpha % m.n;
    let mut out = NmodMPoly::with_capacity(p.ctx.clone(), m, p.len());
    let mut vars = vec![0u64; p.ctx.nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let e = vars[var];
        let mut c = p.coeffs[i];
        if e > 0 {
            c = m.mul(c, m.pow(alpha, e));
        }
        if c == 0 {
            continue;
        }
        vars[var] = 0;
        let packed = p.ctx.pack(&vars);
        vars[var] = e;
        out.push_term(&packed, c);
    }
    out.normalize();
    out
}

/// Divides by the coefficient of the largest monomial, producing a monic
/// polynomial (a canonical gcd representative over a field).
pub fn monic(p: &NmodMPoly) -> NmodMPoly {
    if p.is_empty() {
        return p.clone();
    }
    let m = p.mod_ctx;
    let lead = p.coeffs[0];
    match m.inv(lead) {
        Some(inv) => p.scalar_mul(inv),
        None => p.clone(),
    }
}

/// Content of `p` viewed as a polynomial in `var`: the gcd of its coefficient
/// polynomials.
pub fn content_var(p: &NmodMPoly, var: usize) -> NmodMPoly {
    let coeffs = coeff_terms(p, var);
    if coeffs.is_empty() {
        return NmodMPoly::zero(&p.ctx, p.mod_ctx);
    }
    let mut acc = monic(&coeffs[0].1);
    for (_, c) in coeffs.iter().skip(1) {
        if acc.len() == 1 && acc.exps.iter().all(|&e| e == 0) && acc.coeffs[0] == 1 {
            // Content is already the unit: nothing to gain from more gcds.
            break;
        }
        acc = monic(&crate::brown::gcd_brown_nmod(&acc, c));
    }
    acc
}

/// Multiplies `p` by `factor` (exact polynomial product).
pub fn mul(p: &NmodMPoly, q: &NmodMPoly) -> NmodMPoly {
    zym_poly::mul::mul_johnson_nmod(p, q)
}

/// Exact division; `None` when the remainder is non-zero.
pub fn divides(p: &NmodMPoly, q: &NmodMPoly) -> Option<NmodMPoly> {
    p.divides(q)
}

/// Batched modular inversion (Montgomery's trick): one field inversion plus
/// two multiplications per entry, instead of one extended-Euclid walk each.
///
/// Returns `None` when any entry is zero (or not invertible).
pub(crate) fn batch_inv(values: &[u64], m: Nmod) -> Option<Vec<u64>> {
    let n = values.len();
    let mut prefix = vec![1u64; n];
    let mut acc = 1u64;
    for (i, &v) in values.iter().enumerate() {
        if v == 0 {
            return None;
        }
        prefix[i] = acc;
        acc = m.mul(acc, v);
    }
    let mut inv = crate::dense_mod::fast_inv(acc, m)?;
    let mut out = vec![0u64; n];
    for i in (0..n).rev() {
        out[i] = m.mul(inv, prefix[i]);
        inv = m.mul(inv, values[i]);
    }
    Some(out)
}

/// Newton divided-difference interpolation of `ys` at distinct `xs`.
/// Returns dense coefficients in ascending degree order.
pub fn interpolate(xs: &[u64], ys: &[u64], m: Nmod) -> Vec<u64> {
    let n = xs.len();
    assert_eq!(ys.len(), n);
    if n == 0 {
        return Vec::new();
    }
    // The divided-difference denominators depend only on `xs`, so they are
    // inverted as one batch: a single extended-Euclid walk (64-bit for the
    // modular-gcd primes) replaces `n (n - 1) / 2` i128 inversions.
    let mut dens = Vec::with_capacity(n * (n - 1) / 2);
    for j in 1..n {
        for i in (j..n).rev() {
            dens.push(m.sub(xs[i], xs[i - j]));
        }
    }
    let invs = batch_inv(&dens, m).expect("interpolation points must be distinct");
    let mut dd = ys.to_vec();
    let mut k = 0usize;
    for j in 1..n {
        for i in (j..n).rev() {
            dd[i] = m.mul(m.sub(dd[i], dd[i - 1]), invs[k]);
            k += 1;
        }
    }
    // Horner in the Newton basis: P = a_{n-1}; for k = n-2..0:
    // P = P * (x - xs[k]) + a_k.
    let mut poly = vec![dd[n - 1]];
    for k in (0..n - 1).rev() {
        let mut next = vec![0u64; poly.len() + 1];
        for (i, &c) in poly.iter().enumerate() {
            next[i + 1] = m.add(next[i + 1], c);
            next[i] = m.sub(next[i], m.mul(c, xs[k]));
        }
        next[0] = m.add(next[0], dd[k]);
        while next.last() == Some(&0) {
            next.pop();
        }
        poly = next;
    }
    poly
}

/// Deterministic pseudo-random evaluation point for the gcd degree probes.
/// `salt` distinguishes polynomial shapes and `stream` distinct probes, so the
/// probe is reproducible while staying decorrelated from the interpolation
/// window (which starts at 2).
pub(crate) fn probe_alpha(m: Nmod, salt: u64, stream: u64) -> u64 {
    let mut z = salt
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(stream.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(m.n);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    z % m.n
}

/// Test hook: forces every degree probe to report this bound, so tests can
/// exercise the unlucky-probe fallback deterministically. `usize::MAX`
/// disables the override.
use zym_core::sort::ZymSort;
#[cfg(test)]
pub(crate) static FORCED_DEG_BOUND: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(usize::MAX);

/// Serialises unit tests that use the process-wide gcd test hooks (the forced
/// probe bound, the dense-kernel switch, and the shortcut counter).
#[cfg(test)]
pub(crate) static GCD_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The forced degree bound, when a test installed one.
#[inline]
pub(crate) fn forced_deg_bound() -> Option<usize> {
    #[cfg(test)]
    {
        match FORCED_DEG_BOUND.load(std::sync::atomic::Ordering::Relaxed) {
            usize::MAX => None,
            bound => Some(bound),
        }
    }
    #[cfg(not(test))]
    {
        None
    }
}

/// Packs a term list into the smallest width that can hold every exponent
/// (including the total-degree field). Interpolation can create exponents up
/// to twice the input degree, which may exceed the input context's guard-bit
/// budget, so the output context is widened instead of silently corrupting
/// the monomial packing.
pub(crate) fn pack_terms_nmod(ctx: &MPolyCtx, terms: Vec<(Vec<u64>, u64)>, m: Nmod) -> NmodMPoly {
    let mut maxes = vec![0u64; ctx.nvars];
    for (e, _) in &terms {
        for (j, &v) in e.iter().enumerate() {
            maxes[j] = maxes[j].max(v);
        }
    }
    let bits = ctx.bits_for_max(&maxes).max(ctx.bits);
    let out_ctx = ctx.with_ord_bits(bits);
    let mut out = NmodMPoly::with_capacity(out_ctx.clone(), m, terms.len());
    for (e, c) in terms {
        out.push_term(&out_ctx.pack(&e), c);
    }
    out.normalize();
    out
}

/// Interpolates a set of polynomial images in `var`.
///
/// All images must live in the same context with the `var` exponent zero.
/// The support is the union of the image supports; a monomial missing from an
/// image is treated as a zero value at that point. The result may use a wider
/// packing than the inputs when the interpolated degree needs it.
pub fn interpolate_images(images: &[NmodMPoly], xs: &[u64], var: usize, m: Nmod) -> NmodMPoly {
    if images.is_empty() {
        return NmodMPoly::zero(&MPolyCtx::new(1, zym_poly::Ordering::DegRevLex), m);
    }
    let ctx = images[0].ctx.clone();
    let nvars = ctx.nvars;
    // key: unpacked variable exponents with `var` zeroed.
    let mut support: BTreeMap<Vec<u64>, Vec<u64>> = BTreeMap::new();
    let mut vars = vec![0u64; nvars];
    for (k, img) in images.iter().enumerate() {
        for i in 0..img.len() {
            ctx.unpack(img.exps_of(i), &mut vars);
            vars[var] = 0;
            let key = vars.clone();
            support.entry(key).or_insert_with(|| vec![0u64; xs.len()])[k] = img.coeffs[i];
        }
    }
    let mut terms: Vec<(Vec<u64>, u64)> = Vec::with_capacity(support.len() * xs.len());
    for (mut key, values) in support {
        let coeffs = interpolate(xs, &values, m);
        for (deg, &c) in coeffs.iter().enumerate() {
            if c != 0 {
                key[var] = deg as u64;
                terms.push((key.clone(), c));
            }
        }
    }
    pack_terms_nmod(&ctx, terms, m)
}

/// Scales a monic image so that its leading coefficient in `main_var` equals
/// `target_lc(alpha)`. Returns `None` when the leading coefficient does not
/// divide the target (an unlucky evaluation point).
pub fn normalize_image(
    image: &NmodMPoly,
    target_lc: &NmodMPoly,
    main_var: usize,
) -> Option<NmodMPoly> {
    let m = image.mod_ctx;
    let lc = lc_in_var(image, main_var);
    if lc.is_empty() {
        return None;
    }
    if is_unit(&lc) {
        // A unit (constant) leading coefficient scales by `target_lc / lc`,
        // not merely by `target_lc`: the constant may be a non-trivial unit.
        let inv = m.inv(lc.coeffs[0])?;
        let q = target_lc.scalar_mul(inv);
        return Some(mul(image, &q));
    }
    let q = target_lc.divides(&lc)?;
    Some(mul(image, &q))
}

fn is_unit(p: &NmodMPoly) -> bool {
    p.len() == 1 && p.exps.iter().all(|&e| e == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn batch_inv_matches_individual_inversion() {
        let m = Nmod::new(998_244_353);
        let mut rng = Rng(0x5175_u64);
        for len in 0..48usize {
            let values: Vec<u64> = (0..len).map(|_| rng.below(m.n - 1) + 1).collect();
            let batched = batch_inv(&values, m).expect("nonzero entries are invertible");
            assert_eq!(batched.len(), values.len());
            for (&v, &inv) in values.iter().zip(batched.iter()) {
                assert_eq!(m.mul(v, inv), 1, "batch inverse of {v} is wrong");
                assert_eq!(
                    Some(inv),
                    m.inv(v),
                    "batch inverse must equal individual inversion"
                );
                assert_eq!(Some(inv), crate::dense_mod::fast_inv(v, m));
            }
        }
        // A zero entry is not invertible, so the batch must decline.
        assert!(batch_inv(&[3, 0, 5], m).is_none());
        assert!(batch_inv(&[], m).is_some());
    }

    #[test]
    fn interpolate_reconstructs_known_polynomials() {
        let m = Nmod::new(998_244_353);
        let mut rng = Rng(0x1A7E_u64);
        for deg in 0..10usize {
            let coeffs: Vec<u64> = (0..=deg).map(|_| rng.below(m.n)).collect();
            // Non-consecutive distinct points exercise the arbitrary-spacing
            // denominators of the divided differences.
            let mut xs = Vec::with_capacity(deg + 1);
            let mut x = 2u64;
            while xs.len() <= deg {
                xs.push(x);
                x += 1 + rng.below(3);
            }
            let ys: Vec<u64> = xs
                .iter()
                .map(|&x| {
                    let mut acc = 0u64;
                    for &c in coeffs.iter().rev() {
                        acc = m.add(m.mul(acc, x), c);
                    }
                    acc
                })
                .collect();
            let got = interpolate(&xs, &ys, m);
            let mut want = coeffs;
            while want.last() == Some(&0) {
                want.pop();
            }
            assert_eq!(got, want, "degree {deg}");
        }
    }
}
