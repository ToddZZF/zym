//! Flat dense two-variable modular GCD kernel.
//!
//! Brown's recursion spends almost all of its time in two-variable images:
//! content extraction, the `gamma` leading-coefficient gcd, and every
//! evaluation-point gcd. The generic recursion allocates an `NmodMPoly` and
//! packs/unpacks exponents for each of those calls. This kernel converts the
//! two-variable window `(lo, hi)` once into a flat row-major array
//! (`lo` major, `hi` contiguous), runs the entire recursion with dense
//! coefficient vectors, and converts back once.
//!
//! Every dense operation mirrors the generic routines exactly:
//! * `content_hi` / `content_lo` are univariate GCDs of columns / rows;
//! * `gamma` is the univariate GCD of the leading `hi` columns;
//! * interpolation is Newton divided-difference per column;
//! * candidate gcds are certified by exact dense long division.
//!
//! `monic` normalisation depends on the monomial ordering, so acceptance and
//! output signs match the generic path.

use zym_core::Nmod;
use zym_poly::mpoly::NmodMPoly;
use zym_poly::Ordering;

use crate::nmod_ops::{interpolate, probe_alpha};

/// Largest dense box (`(deg_lo + 1) * (deg_hi + 1)`) handled by the kernel.
pub(crate) const MAX_DENSE2_CELLS: usize = 4096;

/// Dense bivariate polynomial slice (`DensePolyMod`): `rows` coefficients in
/// `lo`, `cols` in `hi`, row-major with `hi` contiguous.
#[derive(Clone, Debug)]
pub(crate) struct DensePolyMod {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<u64>,
}

impl DensePolyMod {
    fn zero(rows: usize, cols: usize) -> Self {
        Self {
            rows: rows.max(1),
            cols: cols.max(1),
            data: vec![0; rows.max(1) * cols.max(1)],
        }
    }

    fn is_zero(&self) -> bool {
        self.data.iter().all(|&c| c == 0)
    }

    fn deg_hi(&self) -> Option<usize> {
        for j in (0..self.cols).rev() {
            if (0..self.rows).any(|i| self.data[i * self.cols + j] != 0) {
                return Some(j);
            }
        }
        None
    }

    fn deg_lo(&self) -> Option<usize> {
        for i in (0..self.rows).rev() {
            if self.data[i * self.cols..(i + 1) * self.cols]
                .iter()
                .any(|&c| c != 0)
            {
                return Some(i);
            }
        }
        None
    }

    #[inline]
    fn row(&self, i: usize) -> &[u64] {
        &self.data[i * self.cols..(i + 1) * self.cols]
    }

    /// Writes column `j` into `out` (trimmed of trailing zeros), reusing its
    /// allocation. Column reads sit in every dense kernel loop, so they must
    /// not allocate per call.
    fn column_into(&self, j: usize, out: &mut Vec<u64>) {
        out.clear();
        if out.capacity() < self.rows {
            out.reserve(self.rows);
        }
        for i in 0..self.rows {
            out.push(self.data[i * self.cols + j]);
        }
        trim(out);
    }

    /// Evaluates the `lo` variable at `alpha` (Horner over rows), writing the
    /// univariate-in-`hi` result into `out`.
    fn eval_lo(&self, alpha: u64, m: Nmod, out: &mut Vec<u64>) {
        out.clear();
        let Some(dl) = self.deg_lo() else {
            return;
        };
        out.resize(self.cols, 0);
        for i in (0..=dl).rev() {
            let row = self.row(i);
            for (o, &c) in out.iter_mut().zip(row.iter()) {
                *o = m.add(m.mul(*o, alpha), c);
            }
        }
        trim(out);
    }

    /// Converts an `NmodMPoly` restricted to the variables `(lo, hi)`.
    fn from_nmod(p: &NmodMPoly, lo: usize, hi: usize) -> Option<Self> {
        let mut max_lo = 0usize;
        let mut max_hi = 0usize;
        let mut vars = vec![0u64; p.ctx.nvars];
        let mut entries = Vec::with_capacity(p.len());
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut vars);
            for (k, &e) in vars.iter().enumerate() {
                if k != lo && k != hi && e != 0 {
                    return None;
                }
            }
            let a = vars[lo] as usize;
            let b = vars[hi] as usize;
            max_lo = max_lo.max(a);
            max_hi = max_hi.max(b);
            entries.push((a, b, p.coeffs[i]));
        }
        let rows = max_lo + 1;
        let cols = max_hi + 1;
        if rows.saturating_mul(cols) > MAX_DENSE2_CELLS {
            return None;
        }
        let mut out = Self::zero(rows, cols);
        for (a, b, c) in entries {
            out.data[a * cols + b] = c;
        }
        Some(out)
    }

    /// Converts back into the polynomial context, mapping the dense axes onto
    /// the variables `(w0, w1)`. Returns `None` when an exponent no longer fits
    /// the context's guard-bit budget (the caller then keeps the generic path).
    fn to_nmod(&self, p: &NmodMPoly, w0: usize, w1: usize) -> Option<NmodMPoly> {
        let mut out = NmodMPoly::with_capacity(p.ctx.clone(), p.mod_ctx, self.data.len());
        let mut vars = vec![0u64; p.ctx.nvars];
        for i in 0..self.rows {
            for j in 0..self.cols {
                let c = self.data[i * self.cols + j];
                if c == 0 {
                    continue;
                }
                vars[w0] = i as u64;
                vars[w1] = j as u64;
                if !p.ctx.fits(&vars) {
                    return None;
                }
                out.push_term(&p.ctx.pack(&vars), c);
                vars[w0] = 0;
                vars[w1] = 0;
            }
        }
        out.normalize();
        Some(out)
    }
}

/// Reusable column buffers for one dense gcd.
///
/// The kernel reads the same columns repeatedly (content, leading-column
/// division, and `divide_dense2`), so every read fills a caller-owned buffer
/// instead of allocating. The struct is threaded through the whole dense
/// recursion and stays warm across evaluation points.
#[derive(Default)]
pub(crate) struct DenseScratch {
    /// Scratch for the column currently being read.
    col: Vec<u64>,
    /// Columns of the divisor in `divide_dense2`, indexed by `hi` degree.
    div: Vec<Vec<u64>>,
    /// Leading column (of the divisor or of a probe image).
    lead: Vec<u64>,
    /// Leading column of the dividend during the exact-division pre-check.
    f_lead: Vec<u64>,
}

/// Multiplies `p` by a polynomial in the `lo` variable (row convolution).
fn mul_rows(p: &DensePolyMod, q: &[u64], m: Nmod) -> DensePolyMod {
    let qlen = trimmed_len(q);
    if qlen == 0 {
        return DensePolyMod::zero(p.rows, p.cols);
    }
    let q = &q[..qlen];
    let mut out = DensePolyMod::zero(p.rows + qlen - 1, p.cols);
    for i in 0..p.rows {
        for (t, &c) in q.iter().enumerate() {
            if c == 0 {
                continue;
            }
            let dst = (i + t) * out.cols;
            let src = i * p.cols;
            for j in 0..p.cols {
                out.data[dst + j] = m.add(out.data[dst + j], m.mul(p.data[src + j], c));
            }
        }
    }
    out
}

/// Modular inverse via a 64-bit extended Euclidean walk.
///
/// `Nmod::inv` uses `i128` arithmetic, so every quotient is an out-of-line
/// 128-bit division. The Bezout coefficients stay below `n^2/4`, which fits
/// `i64` for the 30-bit primes used by the modular gcd, so the common case
/// runs entirely in 64-bit registers.
#[inline]
pub(crate) fn fast_inv(a: u64, m: Nmod) -> Option<u64> {
    let n = m.n;
    let a = a % n;
    if a == 0 {
        return None;
    }
    if n >= (1u64 << 31) {
        return m.inv(a);
    }
    let mut t: i64 = 0;
    let mut new_t: i64 = 1;
    let mut r: u64 = n;
    let mut new_r: u64 = a;
    while new_r != 0 {
        let q = r / new_r;
        let tn = t - (q as i64) * new_t;
        t = new_t;
        new_t = tn;
        let rn = r - q * new_r;
        r = new_r;
        new_r = rn;
    }
    if r != 1 {
        None
    } else {
        Some(t.rem_euclid(n as i64) as u64)
    }
}

fn trim(v: &mut Vec<u64>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

fn is_unit_poly(v: &[u64]) -> bool {
    v.len() == 1 && v[0] != 0
}

fn univar_deg(v: &[u64]) -> Option<usize> {
    v.iter().rposition(|&c| c != 0)
}

fn eval_univar(v: &[u64], alpha: u64, m: Nmod) -> u64 {
    let mut acc = 0u64;
    for &c in v.iter().rev() {
        acc = m.add(m.mul(acc, alpha), c);
    }
    acc
}

fn univar_mul(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len() - 1];
    for (i, &ca) in a.iter().enumerate() {
        if ca == 0 {
            continue;
        }
        for (j, &cb) in b.iter().enumerate() {
            out[i + j] = m.add(out[i + j], m.mul(ca, cb));
        }
    }
    trim(&mut out);
    out
}

/// `out = a mod b` for ascending dense vectors, reusing `out`'s allocation.
fn univar_rem_into(a: &[u64], b: &[u64], m: Nmod, out: &mut Vec<u64>) {
    out.clear();
    out.extend_from_slice(a);
    let db = b.len() - 1;
    if out.len() < b.len() {
        trim(out);
        return;
    }
    let lead_inv = fast_inv(b[db], m).expect("leading coefficient is invertible");
    let mut i = out.len() - 1;
    loop {
        let f = out[i];
        if f != 0 {
            let q = m.mul(f, lead_inv);
            let off = i - db;
            for k in 0..db {
                out[off + k] = m.sub(out[off + k], m.mul(q, b[k]));
            }
            out[i] = 0;
        }
        if i == db {
            break;
        }
        i -= 1;
    }
    trim(out);
}

/// Euclidean GCD without the final monic scaling.
///
/// Every caller in this module is insensitive to a nonzero scalar multiple:
/// contents divide exactly up to a unit, `gamma` only needs its degree and its
/// evaluation, and the returned gcd is monic-normalised exactly once at the
/// end. Skipping the per-call inversion removes the modular-inverse table walk
/// (and its 128-bit divisions) from the recursion's inner loops.
fn gcd_univar_raw(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    let mut r0 = a.to_vec();
    trim(&mut r0);
    let mut r1 = b.to_vec();
    trim(&mut r1);
    if r0.is_empty() {
        return r1;
    }
    if r1.is_empty() {
        return r0;
    }
    let mut scratch = Vec::new();
    let mut spare = Vec::new();
    while !r1.is_empty() {
        univar_rem_into(&r0, &r1, m, &mut scratch);
        std::mem::swap(&mut r0, &mut r1);
        std::mem::swap(&mut r1, &mut scratch);
        std::mem::swap(&mut scratch, &mut spare);
    }
    r0
}

/// GCD of the `hi`-coefficient columns, viewed as univariate polynomials in
/// `lo` (the content with respect to `hi`).
fn content_hi(p: &DensePolyMod, m: Nmod, col: &mut Vec<u64>) -> Vec<u64> {
    let Some(dh) = p.deg_hi() else {
        return Vec::new();
    };
    let mut acc: Vec<u64> = Vec::new();
    for j in 0..=dh {
        p.column_into(j, col);
        if col.is_empty() {
            continue;
        }
        if acc.is_empty() {
            std::mem::swap(&mut acc, col);
        } else {
            acc = gcd_univar_raw(&acc, col, m);
        }
        if is_unit_poly(&acc) {
            break;
        }
    }
    acc
}

/// GCD of the `lo`-coefficient rows, viewed as univariate polynomials in
/// `hi` (the content with respect to `lo`).
fn content_lo(p: &DensePolyMod, m: Nmod, row: &mut Vec<u64>) -> Vec<u64> {
    let Some(dl) = p.deg_lo() else {
        return Vec::new();
    };
    let mut acc: Vec<u64> = Vec::new();
    for i in 0..=dl {
        row.clear();
        row.extend_from_slice(p.row(i));
        trim(row);
        if row.is_empty() {
            continue;
        }
        if acc.is_empty() {
            std::mem::swap(&mut acc, row);
        } else {
            acc = gcd_univar_raw(&acc, row, m);
        }
        if is_unit_poly(&acc) {
            break;
        }
    }
    acc
}

/// Exact division by `g` with its leading inverse precomputed.
fn univar_div_exact_pre(f: &[u64], g: &[u64], dg: usize, inv: u64, m: Nmod) -> Option<Vec<u64>> {
    let mut r = f.to_vec();
    trim(&mut r);
    if dg == 0 {
        return if r.is_empty() { Some(Vec::new()) } else { None };
    }
    if r.is_empty() {
        return Some(Vec::new());
    }
    if r.len() < dg {
        return None;
    }
    let g = &g[..dg];
    let mut q = vec![0u64; r.len() - dg + 1];
    for k in (dg - 1..r.len()).rev() {
        let c = r[k];
        if c == 0 {
            continue;
        }
        let coef = m.mul(c, inv);
        let pos = k + 1 - dg;
        q[pos] = coef;
        for t in 0..dg {
            r[pos + t] = m.sub(r[pos + t], m.mul(coef, g[t]));
        }
    }
    if r.iter().any(|&c| c != 0) {
        None
    } else {
        Some(q)
    }
}

fn trimmed_len(g: &[u64]) -> usize {
    let mut dg = g.len();
    while dg > 0 && g[dg - 1] == 0 {
        dg -= 1;
    }
    dg
}

/// Divides every column by `d`; `None` when some column is not divisible.
fn divide_columns(
    p: &DensePolyMod,
    d: &[u64],
    m: Nmod,
    col: &mut Vec<u64>,
) -> Option<DensePolyMod> {
    let mut out = DensePolyMod::zero(p.rows, p.cols);
    let dg = trimmed_len(d);
    if dg == 0 {
        return None;
    }
    let inv = fast_inv(d[dg - 1], m)?;
    for j in 0..p.cols {
        p.column_into(j, col);
        if col.is_empty() {
            continue;
        }
        let q = univar_div_exact_pre(col, d, dg, inv, m)?;
        for (i, &c) in q.iter().enumerate() {
            if i >= out.rows {
                return None;
            }
            out.data[i * out.cols + j] = c;
        }
    }
    Some(out)
}

/// Cheap necessary conditions for `f / g` to be exact: both dense degrees must
/// fit and the leading `lo`-column of `g` must not be longer than `f`'s.
///
/// This only skips the row copy and the dense long division when the shapes
/// already disagree; the exact division — including leading-column
/// divisibility — still runs in [`divide_dense2`] for every candidate that
/// passes, so a non-divisor can never be certified here.
fn divides_dense2_precheck(f: &DensePolyMod, g: &DensePolyMod, sc: &mut DenseScratch) -> bool {
    let (Some(ef), Some(eg)) = (f.deg_hi(), g.deg_hi()) else {
        return false;
    };
    if eg > ef {
        return false;
    }
    let (Some(lf), Some(lg)) = (f.deg_lo(), g.deg_lo()) else {
        return false;
    };
    if lg > lf {
        return false;
    }
    f.column_into(ef, &mut sc.f_lead);
    g.column_into(eg, &mut sc.lead);
    let dg = trimmed_len(&sc.lead);
    dg != 0 && sc.f_lead.len() >= dg
}

/// Exact dense long division `f / g` (both bivariate), by descending `hi`
/// degree over the ring of univariate `lo` polynomials.
fn divide_dense2(
    f: &DensePolyMod,
    g: &DensePolyMod,
    m: Nmod,
    sc: &mut DenseScratch,
) -> Option<DensePolyMod> {
    let Some(eg) = g.deg_hi() else {
        return None;
    };
    let Some(ef) = f.deg_hi() else {
        return if g.is_zero() {
            None
        } else {
            Some(DensePolyMod::zero(f.rows, f.cols))
        };
    };
    if eg > ef {
        return None;
    }
    if g.deg_lo().unwrap() > f.deg_lo().unwrap() {
        return None;
    }
    let rows = f.rows.max(g.rows);
    let mut r = DensePolyMod::zero(rows, f.cols.max(ef + 1));
    for i in 0..f.rows {
        for j in 0..f.cols {
            r.data[i * r.cols + j] = f.data[i * f.cols + j];
        }
    }
    g.column_into(eg, &mut sc.lead);
    let dglead = trimmed_len(&sc.lead);
    let lead_inv = fast_inv(sc.lead[dglead - 1], m)?;
    let q_cols = ef - eg + 1;
    let mut q = DensePolyMod::zero(rows, q_cols);
    if sc.div.len() < eg + 1 {
        sc.div.resize_with(eg + 1, Vec::new);
    }
    for j in 0..=eg {
        g.column_into(j, &mut sc.div[j]);
    }
    for k in (eg..=ef).rev() {
        r.column_into(k, &mut sc.col);
        if sc.col.is_empty() {
            continue;
        }
        let qk = univar_div_exact_pre(&sc.col, &sc.lead, dglead, lead_inv, m)?;
        for (j, gj) in sc.div[..=eg].iter().enumerate() {
            if gj.is_empty() {
                continue;
            }
            let prod = univar_mul(&qk, gj, m);
            if prod.len() > r.rows {
                return None;
            }
            let target = k - eg + j;
            for (i, &c) in prod.iter().enumerate() {
                r.data[i * r.cols + target] = m.sub(r.data[i * r.cols + target], c);
            }
        }
        for (i, &c) in qk.iter().enumerate() {
            q.data[i * q_cols + (k - eg)] = c;
        }
    }
    if r.data.iter().any(|&c| c != 0) {
        return None;
    }
    Some(q)
}

/// Scalar-normalises `p` so the coefficient of the leading monomial (in the
/// context ordering) is one.
fn monic2(mut p: DensePolyMod, ord: Ordering, m: Nmod) -> DensePolyMod {
    let Some((li, lj)) = lead_position(&p, ord) else {
        return p;
    };
    let lead = p.data[li * p.cols + lj];
    if lead != 1 {
        let inv = fast_inv(lead, m).expect("leading coefficient is invertible");
        for c in p.data.iter_mut() {
            *c = m.mul(*c, inv);
        }
    }
    p
}

fn lead_position(p: &DensePolyMod, ord: Ordering) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for i in 0..p.rows {
        for j in 0..p.cols {
            if p.data[i * p.cols + j] == 0 {
                continue;
            }
            best = Some(match best {
                None => (i, j),
                Some((bi, bj)) => {
                    let better = match ord {
                        Ordering::Lex => i > bi || (i == bi && j > bj),
                        Ordering::DegLex => (i + j > bi + bj) || (i + j == bi + bj && i > bi),
                        Ordering::DegRevLex => (i + j > bi + bj) || (i + j == bi + bj && j < bj),
                    };
                    if better {
                        (i, j)
                    } else {
                        (bi, bj)
                    }
                }
            });
        }
    }
    best
}

fn interpolate_columns(xs: &[u64], images: &[Vec<u64>], cols: usize, m: Nmod) -> DensePolyMod {
    let need = xs.len();
    let mut out = DensePolyMod::zero(need, cols);
    let mut ys = vec![0u64; need];
    for j in 0..cols {
        let mut any = false;
        for (k, img) in images.iter().enumerate() {
            let v = img.get(j).copied().unwrap_or(0);
            ys[k] = v;
            any |= v != 0;
        }
        if !any {
            continue;
        }
        let coeffs = interpolate(xs, &ys, m);
        for (i, &c) in coeffs.iter().enumerate() {
            if c != 0 {
                out.data[i * cols + j] = c;
            }
        }
    }
    out
}

/// Evaluates the `hi` variable at `alpha` (Horner over columns), writing the
/// univariate-in-`lo` result into `out`.
fn eval_hi(p: &DensePolyMod, alpha: u64, m: Nmod, out: &mut Vec<u64>) {
    out.clear();
    let Some(dh) = p.deg_hi() else {
        return;
    };
    out.resize(p.rows, 0);
    for j in (0..=dh).rev() {
        for i in 0..p.rows {
            out[i] = m.add(m.mul(out[i], alpha), p.data[i * p.cols + j]);
        }
    }
    trim(out);
}

/// Tight bound on `deg_lo(gcd(a, b))` from a univariate-`lo` image at a random
/// `hi` evaluation.
///
/// An unlucky point can collapse the degree; the caller then widens the
/// interpolation window again, and every candidate is still certified by the
/// exact dense divisions. Returns `None` when the field is too small or the
/// image degenerates.
fn probe_deg_lo(a: &DensePolyMod, b: &DensePolyMod, m: Nmod) -> Option<usize> {
    if let Some(forced) = crate::nmod_ops::forced_deg_bound() {
        return Some(forced);
    }
    if m.n < 8 {
        return None;
    }
    let salt =
        (a.rows as u64) << 48 ^ (a.cols as u64) << 32 ^ (b.rows as u64) << 16 ^ b.cols as u64;
    let mut ea = Vec::new();
    let mut eb = Vec::new();
    let alpha = probe_alpha(m, salt, 0);
    eval_hi(a, alpha, m, &mut ea);
    eval_hi(b, alpha, m, &mut eb);
    if ea.is_empty() || eb.is_empty() {
        return None;
    }
    Some(univar_deg(&gcd_univar_raw(&ea, &eb, m)).unwrap_or(0))
}

/// Brown's primitive-part recursion on a two-variable window.
fn primitive2(
    a: &DensePolyMod,
    b: &DensePolyMod,
    ord: Ordering,
    m: Nmod,
    sc: &mut DenseScratch,
) -> Option<DensePolyMod> {
    let la = a.deg_lo();
    let lb = b.deg_lo();
    match (la, lb) {
        (Some(0), Some(0)) => {
            let g = gcd_univar_raw(a.row(0), b.row(0), m);
            let mut out = DensePolyMod::zero(1, a.cols.max(b.cols));
            for (j, &c) in g.iter().enumerate() {
                out.data[j] = c;
            }
            return Some(monic2(out, ord, m));
        }
        (Some(0), _) => {
            let cb = content_lo(b, m, &mut sc.col);
            let g = gcd_univar_raw(a.row(0), &cb, m);
            let mut out = DensePolyMod::zero(1, a.cols.max(b.cols));
            for (j, &c) in g.iter().enumerate() {
                out.data[j] = c;
            }
            return Some(monic2(out, ord, m));
        }
        (_, Some(0)) => {
            let ca = content_lo(a, m, &mut sc.col);
            let g = gcd_univar_raw(&ca, b.row(0), m);
            let mut out = DensePolyMod::zero(1, a.cols.max(b.cols));
            for (j, &c) in g.iter().enumerate() {
                out.data[j] = c;
            }
            return Some(monic2(out, ord, m));
        }
        _ => {}
    }
    let ha = a.deg_hi().expect("nonzero polynomial");
    let hb = b.deg_hi().expect("nonzero polynomial");
    let gamma = {
        a.column_into(ha, &mut sc.lead);
        b.column_into(hb, &mut sc.f_lead);
        gcd_univar_raw(&sc.lead, &sc.f_lead, m)
    };
    let d = la.expect("nonzero").min(lb.expect("nonzero"));
    let gamma_deg = gamma.len().saturating_sub(1);
    let need_max = gamma_deg + d + 1;
    // A probe of the true gcd degree shrinks the window; an unlucky probe point
    // only costs windows, because every candidate is still certified by exact
    // division and the window grows back one point at a time.
    let probe = if d == 0 { None } else { probe_deg_lo(a, b, m) };
    let mut need = match probe {
        Some(probe) => (gamma_deg + probe + 1).min(need_max),
        None => need_max,
    };
    let cols = a.cols.max(b.cols);
    let mut alphas: Vec<u64> = Vec::with_capacity(need_max);
    let mut images: Vec<Vec<u64>> = Vec::with_capacity(need_max);
    let budget = (need_max * 6 + 256) as u64;
    let mut alpha = 2u64;
    let mut tried = 0u64;
    let mut start = 0usize;
    let mut stalls = 0usize;
    let mut ea: Vec<u64> = Vec::new();
    let mut eb: Vec<u64> = Vec::new();
    while alpha < m.n && tried < budget {
        tried += 1;
        a.eval_lo(alpha, m, &mut ea);
        b.eval_lo(alpha, m, &mut eb);
        let ga = eval_univar(&gamma, alpha, m);
        alpha += 1;
        if ga == 0 || univar_deg(&ea) != Some(ha) || univar_deg(&eb) != Some(hb) {
            continue;
        }
        let mut image = gcd_univar_raw(&ea, &eb, m);
        if image.is_empty() {
            continue;
        }
        // The raw Euclid result is only defined up to a scalar; normalise its
        // leading `hi` coefficient to `gamma(alpha)` exactly like the generic
        // `normalize_image` does.
        let image_lc = *image.last().expect("non-empty");
        let inv_lc = fast_inv(image_lc, m).expect("leading coefficient is invertible");
        let factor = m.mul(ga, inv_lc);
        if factor == 0 {
            continue;
        }
        for c in image.iter_mut() {
            *c = m.mul(*c, factor);
        }
        alphas.push(alpha - 1);
        images.push(image);

        while start + need <= images.len() {
            let h = interpolate_columns(
                &alphas[start..start + need],
                &images[start..start + need],
                cols,
                m,
            );
            start += 1;
            if !h.is_zero() {
                let ch = content_hi(&h, m, &mut sc.col);
                if let Some(g) = divide_columns(&h, &ch, m, &mut sc.col) {
                    let g = monic2(g, ord, m);
                    // Degrees and the leading column's extent are cheap
                    // necessary conditions; the exact divisions below stay
                    // mandatory.
                    if divides_dense2_precheck(a, &g, sc)
                        && divides_dense2_precheck(b, &g, sc)
                        && divide_dense2(a, &g, m, sc).is_some()
                        && divide_dense2(b, &g, m, sc).is_some()
                    {
                        return Some(g);
                    }
                }
            }
            stalls += 1;
            if stalls > need && need < need_max {
                // The probe (or the points) underestimated the interpolated
                // degree: widen the window and keep sliding.
                need += 1;
                stalls = 0;
            }
        }
        if start > 1024 {
            alphas.drain(..start);
            images.drain(..start);
            start = 0;
        }
    }
    // Exhausting the point budget means the field is small relative to the
    // degree; the content gcd is a correct common divisor (the caller retries
    // with another prime in the Z case). Mirrors the generic fallback.
    let ca = content_hi(a, m, &mut sc.col);
    let cb = content_hi(b, m, &mut sc.col);
    let g = gcd_univar_raw(&ca, &cb, m);
    let mut out = DensePolyMod::zero(a.rows.max(b.rows).max(g.len()), 1);
    for (i, &c) in g.iter().enumerate() {
        out.data[i] = c;
    }
    Some(monic2(out, ord, m))
}

/// Complete dense two-variable `gcd_rec(lo, hi)` body.
fn gcd_dense2(
    a: &DensePolyMod,
    b: &DensePolyMod,
    ord: Ordering,
    m: Nmod,
    sc: &mut DenseScratch,
) -> Option<DensePolyMod> {
    if a.is_zero() {
        return Some(monic2(b.clone(), ord, m));
    }
    if b.is_zero() {
        return Some(monic2(a.clone(), ord, m));
    }
    let ca = content_hi(a, m, &mut sc.col);
    let cb = content_hi(b, m, &mut sc.col);
    let ap = if is_unit_poly(&ca) {
        a.clone()
    } else {
        divide_columns(a, &ca, m, &mut sc.col)?
    };
    let bp = if is_unit_poly(&cb) {
        b.clone()
    } else {
        divide_columns(b, &cb, m, &mut sc.col)?
    };
    let cg = if is_unit_poly(&ca) || is_unit_poly(&cb) {
        vec![1u64]
    } else {
        gcd_univar_raw(&ca, &cb, m)
    };
    let pg = primitive2(&ap, &bp, ord, m, sc)?;
    let res = if is_unit_poly(&cg) {
        pg
    } else {
        mul_rows(&pg, &cg, m)
    };
    Some(monic2(res, ord, m))
}

/// Dense fast path for a two-variable recursion window. Returns `None` when the
/// window is too large for the dense box (or the inputs are not restricted to
/// it), so the caller keeps the generic recursion.
pub(crate) fn gcd_window2(a: &NmodMPoly, b: &NmodMPoly, lo: usize, hi: usize) -> Option<NmodMPoly> {
    assert_eq!(lo + 1, hi);
    let da = DensePolyMod::from_nmod(a, lo, hi)?;
    let db = DensePolyMod::from_nmod(b, lo, hi)?;
    let ord = a.ctx.ord;
    let m = a.mod_ctx;
    let mut sc = DenseScratch::default();
    let g = gcd_dense2(&da, &db, ord, m, &mut sc)?;
    g.to_nmod(a, lo, hi)
}

/// Reusable per-thread buffers for the dense evaluation step.
///
/// `gcd_primitive` creates one and hands it to every evaluation point. The
/// per-polynomial evaluation plans (dense box, gather list, evaluation degree)
/// are built once, so no evaluation point revisits the packed exponents, and
/// the column buffers stay warm across points.
pub(crate) struct BrownScratch {
    pow: Vec<u64>,
    plans: Vec<EvalPlan>,
    dense: DenseScratch,
}

impl BrownScratch {
    pub(crate) fn new() -> Self {
        Self {
            pow: Vec::new(),
            plans: Vec::with_capacity(3),
            dense: DenseScratch::default(),
        }
    }
}

/// Evaluation plan for one operand of the dense three-variable step: the dense
/// `(w0, w1)` box, the largest `eval` exponent, and the gather list
/// `(eval-exp, w0-exp, w1-exp, coefficient)`.
struct EvalPlan {
    rows: usize,
    cols: usize,
    max_eval: usize,
    entries: Vec<(usize, usize, usize, u64)>,
}

impl EvalPlan {
    /// Restricts `p` to the variables `(eval, w0, w1)`. Returns `None` when
    /// another variable occurs or the dense box is too large for the kernel.
    fn new(p: &NmodMPoly, eval: usize, w0: usize, w1: usize) -> Option<Self> {
        let mut rows = 1usize;
        let mut cols = 1usize;
        let mut max_eval = 0usize;
        let mut entries = Vec::with_capacity(p.len());
        let mut vars = vec![0u64; p.ctx.nvars];
        for i in 0..p.len() {
            p.ctx.unpack(p.exps_of(i), &mut vars);
            for (k, &e) in vars.iter().enumerate() {
                if k != eval && k != w0 && k != w1 && e != 0 {
                    return None;
                }
            }
            let e = vars[eval] as usize;
            let a = vars[w0] as usize;
            let b = vars[w1] as usize;
            rows = rows.max(a + 1);
            cols = cols.max(b + 1);
            max_eval = max_eval.max(e);
            entries.push((e, a, b, p.coeffs[i]));
        }
        if rows.saturating_mul(cols) > MAX_DENSE2_CELLS {
            return None;
        }
        Some(Self {
            rows,
            cols,
            max_eval,
            entries,
        })
    }

    /// Evaluates at `eval = alpha`, reusing `pow` for the power table.
    fn eval(&self, alpha: u64, m: Nmod, pow: &mut Vec<u64>) -> DensePolyMod {
        pow.clear();
        pow.push(1);
        for i in 1..self.max_eval + 1 {
            let next = m.mul(pow[i - 1], alpha);
            pow.push(next);
        }
        let mut out = DensePolyMod::zero(self.rows, self.cols);
        for &(e, i, j, c) in &self.entries {
            let scaled = m.mul(c, pow[e]);
            out.data[i * self.cols + j] = m.add(out.data[i * self.cols + j], scaled);
        }
        out
    }
}

/// Builds the evaluation plans for `(a, b, gamma)` over the window
/// `(lo..=hi)`. Returns `false` when an operand leaves the window or its dense
/// box is too large, so the caller keeps the generic recursion.
pub(crate) fn plan_window2(
    a: &NmodMPoly,
    b: &NmodMPoly,
    gamma: &NmodMPoly,
    lo: usize,
    hi: usize,
    scratch: &mut BrownScratch,
) -> bool {
    scratch.plans.clear();
    for p in [a, b, gamma] {
        match EvalPlan::new(p, lo, lo + 1, hi) {
            Some(plan) => scratch.plans.push(plan),
            None => {
                scratch.plans.clear();
                return false;
            }
        }
    }
    true
}

/// Dense `normalize_image`: scales `image` so its leading `hi` coefficient
/// equals `target` (a polynomial in the window's `lo` variable).
fn normalize_image_dense(
    image: &DensePolyMod,
    target: &DensePolyMod,
    m: Nmod,
    sc: &mut DenseScratch,
) -> Option<DensePolyMod> {
    let dh = image.deg_hi()?;
    image.column_into(dh, &mut sc.col);
    if sc.col.is_empty() {
        return None;
    }
    debug_assert!(target.deg_hi().map_or(true, |d| d == 0));
    // `target` is a polynomial in the window's `lo` variable (the parent
    // leading coefficient never involves `hi`), stored as column zero.
    target.column_into(0, &mut sc.lead);
    if sc.col.len() == 1 {
        let inv = fast_inv(sc.col[0], m)?;
        for c in sc.lead.iter_mut() {
            *c = m.mul(*c, inv);
        }
        Some(mul_rows(image, &sc.lead, m))
    } else {
        let dg = trimmed_len(&sc.col);
        let inv = fast_inv(sc.col[dg - 1], m)?;
        let q = univar_div_exact_pre(&sc.lead, &sc.col, dg, inv, m)?;
        Some(mul_rows(image, &q, m))
    }
}

/// One dense evaluation point of the three-variable primitive recursion:
/// evaluates `a` and `b` (and their leading-coefficient target) at
/// `lo = alpha` with the plans built by [`plan_window2`], takes the
/// two-variable gcd over `(lo + 1, hi)`, and normalises its leading
/// coefficient to `gamma(alpha)`.
pub(crate) fn eval_image_window2(
    a: &NmodMPoly,
    b: &NmodMPoly,
    lo: usize,
    hi: usize,
    alpha: u64,
    scratch: &mut BrownScratch,
) -> Option<NmodMPoly> {
    debug_assert_eq!(scratch.plans.len(), 3);
    let m = a.mod_ctx;
    let BrownScratch { pow, plans, dense } = scratch;
    let da = plans[0].eval(alpha, m, pow);
    let db = plans[1].eval(alpha, m, pow);
    let dg = plans[2].eval(alpha, m, pow);
    if da.is_zero() || db.is_zero() || dg.is_zero() {
        return None;
    }
    // Unlucky evaluation points drop the main-variable degree.
    let ha = hi_exp(a, hi);
    let hb = hi_exp(b, hi);
    if Some(da.deg_hi()? as u64) != ha || Some(db.deg_hi()? as u64) != hb {
        return None;
    }
    let g = gcd_dense2(&da, &db, a.ctx.ord, m, dense)?;
    let img = normalize_image_dense(&g, &dg, m, dense)?;
    img.to_nmod(a, lo + 1, hi)
}

/// Maximum exponent of `p` in `var`.
fn hi_exp(p: &NmodMPoly, var: usize) -> Option<u64> {
    if p.is_empty() {
        return Some(0);
    }
    let mask = p.ctx.field_mask();
    let sh = p.ctx.slot_shift(p.ctx.var_field[var]);
    let w = p.ctx.slot_word(p.ctx.var_field[var]);
    p.exps
        .chunks_exact(p.words_per_exp)
        .map(|e| (e[w] >> sh) & mask)
        .max()
}

#[cfg(test)]
mod tests {
    //! Dense-kernel invariants that the integration tests cannot reach: column
    //! reads must reuse the caller's buffer, the exact-division pre-check must
    //! never accept a non-division, and the degree probe must recover the
    //! gcd's `lo` degree.

    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    use super::*;
    use zym_poly::mul_johnson_nmod;
    use zym_poly::MPolyCtx;

    /// Forwards to the system allocator and counts allocations made by the
    /// measuring thread only, so unit tests running in parallel cannot perturb
    /// the count.
    struct CountingAlloc;

    thread_local! {
        static ARMED: Cell<bool> = const { Cell::new(false) };
        static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    }

    unsafe impl GlobalAlloc for CountingAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if ARMED.with(Cell::get) {
                ALLOCATIONS.with(|c| c.set(c.get() + 1));
            }
            System.alloc(layout)
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            System.dealloc(ptr, layout)
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            if ARMED.with(Cell::get) {
                ALLOCATIONS.with(|c| c.set(c.get() + 1));
            }
            System.realloc(ptr, layout, new_size)
        }
    }

    #[global_allocator]
    static GLOBAL: CountingAlloc = CountingAlloc;

    /// Runs `f` with allocation counting armed on this thread.
    fn count_allocations<T>(f: impl FnOnce() -> T) -> (usize, T) {
        ALLOCATIONS.with(|c| c.set(0));
        ARMED.with(|a| a.set(true));
        let out = f();
        ARMED.with(|a| a.set(false));
        (ALLOCATIONS.with(Cell::get), out)
    }

    fn dense(rows: usize, cols: usize, entries: &[(usize, usize, u64)]) -> DensePolyMod {
        let mut p = DensePolyMod::zero(rows, cols);
        for &(i, j, c) in entries {
            p.data[i * cols + j] = c;
        }
        p
    }

    fn mk(ctx: &MPolyCtx, m: Nmod, terms: &[(&[u64], i64)]) -> NmodMPoly {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        for (e, c) in terms {
            p.push_term(&ctx.pack(e), (*c).rem_euclid(m.n as i64) as u64);
        }
        p.normalize();
        p
    }

    #[test]
    fn column_into_reuses_the_caller_buffer() {
        let p = dense(
            4,
            3,
            &[
                (0, 0, 1),
                (0, 1, 2),
                (1, 0, 4),
                (1, 1, 5),
                (2, 0, 7),
                (2, 1, 8),
                (3, 0, 10),
                (3, 1, 11),
            ],
        );
        let mut buf = Vec::new();
        p.column_into(1, &mut buf); // warm up: the only allocation
        let (allocs, ()) = count_allocations(|| {
            for j in 0..8 {
                p.column_into(j % p.cols, &mut buf);
            }
        });
        assert_eq!(allocs, 0, "column_into must not allocate once warm");
        assert_eq!(buf, vec![2, 5, 8, 11]);

        // A zero column trims to empty in the same buffer.
        let (allocs, ()) = count_allocations(|| p.column_into(2, &mut buf));
        assert_eq!(allocs, 0);
        assert!(buf.is_empty());
    }

    #[test]
    fn division_precheck_never_accepts_a_non_division() {
        let m = Nmod::new(998_244_353);
        let mut sc = DenseScratch::default();
        // g = 1 + y + x + x y and f = (1 + 2 y) g: the exact division must be
        // recognised by both the pre-check and the division.
        let g = dense(2, 2, &[(0, 0, 1), (0, 1, 1), (1, 0, 1), (1, 1, 1)]);
        let f = dense(
            2,
            3,
            &[
                (0, 0, 1),
                (0, 1, 3),
                (0, 2, 2),
                (1, 0, 1),
                (1, 1, 3),
                (1, 2, 2),
            ],
        );
        assert!(divides_dense2_precheck(&f, &g, &mut sc));
        let q = divide_dense2(&f, &g, m, &mut sc).expect("exact quotient");
        assert_eq!((q.rows, q.cols), (2, 2));
        assert_eq!(q.data, vec![1, 2, 0, 0]);

        // g2's leading `lo`-column (1 + x) cannot divide f2's (1), so the
        // pre-check rejects before the row copy.
        let g2 = dense(2, 2, &[(0, 0, 1), (0, 1, 1), (1, 1, 1)]);
        let f2 = dense(2, 2, &[(0, 1, 1), (1, 0, 1)]);
        assert!(!divides_dense2_precheck(&f2, &g2, &mut sc));
        assert!(divide_dense2(&f2, &g2, m, &mut sc).is_none());

        // The shapes fit here, so the pre-check lets the candidate through,
        // but the exact division still rejects it.
        let g3 = dense(1, 2, &[(0, 0, 1), (0, 1, 2)]);
        let f3 = dense(1, 2, &[(0, 0, 1), (0, 1, 1)]);
        assert!(divides_dense2_precheck(&f3, &g3, &mut sc));
        assert!(divide_dense2(&f3, &g3, m, &mut sc).is_none());
    }

    #[test]
    fn probe_recovers_the_gcd_degree_in_lo() {
        let _guard = crate::nmod_ops::GCD_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
        let m = Nmod::new(998_244_353);
        // G = 3 x^2 y + 5 x + 7 y^2 + 11: deg_lo(G) = 2 while both operands
        // have `lo` degree 3 or more, so the probe must find the tight bound.
        let g = mk(
            &ctx,
            m,
            &[(&[2, 1], 3), (&[1, 0], 5), (&[0, 2], 7), (&[0, 0], 11)],
        );
        let p = mk(&ctx, m, &[(&[1, 1], 2), (&[0, 0], 5)]);
        let q = mk(&ctx, m, &[(&[2, 0], 13), (&[0, 1], 17), (&[0, 0], 19)]);
        let a = mul_johnson_nmod(&g, &p);
        let b = mul_johnson_nmod(&g, &q);
        let da = DensePolyMod::from_nmod(&a, 0, 1).expect("two-variable window");
        let db = DensePolyMod::from_nmod(&b, 0, 1).expect("two-variable window");
        assert_eq!(probe_deg_lo(&da, &db, m), Some(2));
        assert!(da.deg_lo().expect("nonzero") > 2);
    }

    #[test]
    fn probe_shrinks_the_dense_window_from_five_to_four() {
        let _guard = crate::nmod_ops::GCD_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
        let m = Nmod::new(998_244_353);
        // G = x y^2 + x^2 + 1: deg_lo(G) = 2 and lc_hi(G) = x (deg_lo 1); the
        // cofactors add one `x` degree, so the trivial window is 1 + 3 + 1 = 5
        // and the probed one is 1 + 2 + 1 = 4 — the same shrink as the
        // three-variable window of the `gcd_zp` medium fixture.
        let g = mk(&ctx, m, &[(&[1, 2], 1), (&[2, 0], 1), (&[0, 0], 1)]);
        let p = mk(&ctx, m, &[(&[1, 0], 1), (&[0, 1], 1), (&[0, 0], 2)]);
        let q = mk(&ctx, m, &[(&[1, 1], 1), (&[0, 0], 3)]);
        let a = mul_johnson_nmod(&g, &p);
        let b = mul_johnson_nmod(&g, &q);
        let da = DensePolyMod::from_nmod(&a, 0, 1).expect("two-variable window");
        let db = DensePolyMod::from_nmod(&b, 0, 1).expect("two-variable window");

        // `primitive2`'s window computation: gamma is the gcd of the leading
        // `hi` columns, `d` the smaller `lo` degree.
        let mut ca = Vec::new();
        let mut cb = Vec::new();
        da.column_into(da.deg_hi().expect("nonzero"), &mut ca);
        db.column_into(db.deg_hi().expect("nonzero"), &mut cb);
        let gamma_deg = gcd_univar_raw(&ca, &cb, m).len() - 1;
        let d = da
            .deg_lo()
            .expect("nonzero")
            .min(db.deg_lo().expect("nonzero"));
        let probe = probe_deg_lo(&da, &db, m).expect("probe");
        assert_eq!((gamma_deg, d, probe), (1, 3, 2));
        assert_eq!(gamma_deg + d + 1, 5, "trivial window");
        assert_eq!(gamma_deg + probe + 1, 4, "probed window");
    }
}
