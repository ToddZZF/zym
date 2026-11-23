//! Per-variable "gcd info" record mirroring FLINT's `mpoly_gcd_info_struct`:
//! min/max exponents, essential (always-present) variables, exponent
//! deflation strides, densities, and the float cost model used to order Brown
//! against Zippel.

use zym_core::{Arena, Coeff8};
use zym_poly::mpoly::{MPoly, NmodMPoly};

pub use crate::zpoly::content_and_pp;

/// Content plus primitive part of an integer polynomial.
#[derive(Clone, Debug)]
pub struct ContentPp {
    pub content: Coeff8,
    pub pp: MPoly,
}

/// Exponent deflation: `x_j -> x_j^shift_j * x_j^stride_j`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deflation {
    pub strides: Vec<u64>,
    pub shifts: Vec<u64>,
}

impl Deflation {
    pub fn is_trivial(&self) -> bool {
        self.strides.iter().all(|&s| s == 1) && self.shifts.iter().all(|&s| s == 0)
    }
}

/// Deflates a polynomial in `MPoly` form.
pub fn deflate_mpoly(p: &MPoly, arena: &Arena) -> (MPoly, Deflation) {
    let nvars = p.ctx.nvars;
    let mut strides = vec![1u64; nvars];
    let mut shifts = vec![0u64; nvars];
    if p.is_empty() {
        return (p.clone(), Deflation { strides, shifts });
    }
    let mut exp_rows: Vec<Vec<u64>> = Vec::with_capacity(p.len());
    let mut vars = vec![0u64; nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        exp_rows.push(vars.clone());
    }
    for j in 0..nvars {
        let min = exp_rows.iter().map(|e| e[j]).min().unwrap_or(0);
        let mut stride = 0u64;
        for e in &exp_rows {
            let d = e[j] - min;
            stride = gcd_u64(stride, d);
        }
        if stride == 0 {
            stride = 1;
        }
        shifts[j] = min;
        strides[j] = stride;
    }
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    for (i, e) in exp_rows.iter().enumerate() {
        let reduced: Vec<u64> = e
            .iter()
            .enumerate()
            .map(|(j, &v)| (v - shifts[j]) / strides[j])
            .collect();
        out.push_term(&p.ctx.pack(&reduced), p.coeffs[i]);
    }
    out.normalize(arena);
    (out, Deflation { strides, shifts })
}

/// Inflates a deflated polynomial back into the original exponent space.
pub fn inflate_mpoly(p: &MPoly, def: &Deflation, arena: &Arena) -> MPoly {
    let nvars = p.ctx.nvars;
    let mut out = MPoly::with_capacity(p.ctx.clone(), p.len());
    let mut vars = vec![0u64; nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for j in 0..nvars {
            vars[j] = vars[j] * def.strides[j] + def.shifts[j];
        }
        out.push_term(&p.ctx.pack(&vars), p.coeffs[i]);
    }
    out.normalize(arena);
    out
}

/// Deflates a polynomial in `NmodMPoly` form.
pub fn deflate_nmod(p: &NmodMPoly) -> (NmodMPoly, Deflation) {
    let nvars = p.ctx.nvars;
    let mut strides = vec![1u64; nvars];
    let mut shifts = vec![0u64; nvars];
    if p.is_empty() {
        return (p.clone(), Deflation { strides, shifts });
    }
    let mut exp_rows: Vec<Vec<u64>> = Vec::with_capacity(p.len());
    let mut vars = vec![0u64; nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        exp_rows.push(vars.clone());
    }
    for j in 0..nvars {
        let min = exp_rows.iter().map(|e| e[j]).min().unwrap_or(0);
        let mut stride = 0u64;
        for e in &exp_rows {
            stride = gcd_u64(stride, e[j] - min);
        }
        if stride == 0 {
            stride = 1;
        }
        shifts[j] = min;
        strides[j] = stride;
    }
    let mut out = NmodMPoly::with_capacity(p.ctx.clone(), p.mod_ctx, p.len());
    for (i, e) in exp_rows.iter().enumerate() {
        let reduced: Vec<u64> = e
            .iter()
            .enumerate()
            .map(|(j, &v)| (v - shifts[j]) / strides[j])
            .collect();
        out.push_term(&p.ctx.pack(&reduced), p.coeffs[i]);
    }
    out.normalize();
    (out, Deflation { strides, shifts })
}

/// Inflates a deflated `NmodMPoly`.
pub fn inflate_nmod(p: &NmodMPoly, def: &Deflation) -> NmodMPoly {
    let nvars = p.ctx.nvars;
    let mut out = NmodMPoly::with_capacity(p.ctx.clone(), p.mod_ctx, p.len());
    let mut vars = vec![0u64; nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for j in 0..nvars {
            vars[j] = vars[j] * def.strides[j] + def.shifts[j];
        }
        let packed = p.ctx.pack(&vars);
        out.push_term(&packed, p.coeffs[i]);
    }
    out.normalize();
    out
}

fn gcd_u64(a: u64, b: u64) -> u64 {
    if a == 0 {
        return b;
    }
    if b == 0 {
        return a;
    }
    let mut a = a;
    let mut b = b;
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// The structural record consumed by the fast-path dispatcher and the cost
/// model.
#[derive(Clone, Debug)]
pub struct GcdInfo {
    pub nvars: usize,
    pub a_min: Vec<u64>,
    pub a_max: Vec<u64>,
    pub b_min: Vec<u64>,
    pub b_max: Vec<u64>,
    /// Variables appearing in each operand.
    pub a_support_vars: Vec<usize>,
    pub b_support_vars: Vec<usize>,
    /// Variables occupying every term of each operand.
    pub a_ess_vars: Vec<usize>,
    pub b_ess_vars: Vec<usize>,
    pub a_deflate: Deflation,
    pub b_deflate: Deflation,
    pub a_density: f64,
    pub b_density: f64,
    pub brown_time: f64,
    pub zippel_time: f64,
}

impl GcdInfo {
    pub fn new(a: &MPoly, b: &MPoly, arena: &Arena) -> Self {
        let nvars = a.ctx.nvars;
        let (a_min, a_max, a_support_vars, a_ess_vars) = structure(a, nvars);
        let (b_min, b_max, b_support_vars, b_ess_vars) = structure(b, nvars);
        let (_, a_def) = deflate_mpoly(a, arena);
        let (_, b_def) = deflate_mpoly(b, arena);
        let a_density = density(&a_max, a.len());
        let b_density = density(&b_max, b.len());
        let (brown_time, zippel_time) = cost_model(&a_max, &b_max, a_density, b_density);
        Self {
            nvars,
            a_min,
            a_max,
            b_min,
            b_max,
            a_support_vars,
            b_support_vars,
            a_ess_vars,
            b_ess_vars,
            a_deflate: a_def,
            b_deflate: b_def,
            a_density,
            b_density,
            brown_time,
            zippel_time,
        }
    }

    /// Number of variables left after deflating both operands.
    pub fn deflated_nvars(&self) -> usize {
        self.a_deflate
            .strides
            .iter()
            .zip(self.b_deflate.strides.iter())
            .filter(|(&sa, &sb)| sa > 1 || sb > 1)
            .count()
    }

    /// Zippel wins when the operands are genuinely sparse; otherwise Brown's
    /// predictable dense cost is preferred (FLINT's `0.01` strong gate).
    pub fn prefer_zippel(&self) -> bool {
        let mvars = self.nvars as f64;
        self.zippel_time < self.brown_time
            && (mvars * (self.a_density + self.b_density) < 1.0
                || self.zippel_time < 0.01 * self.brown_time)
    }
}

fn structure(p: &MPoly, nvars: usize) -> (Vec<u64>, Vec<u64>, Vec<usize>, Vec<usize>) {
    if p.is_empty() {
        return (vec![0; nvars], vec![0; nvars], Vec::new(), Vec::new());
    }
    let mut min = vec![u64::MAX; nvars];
    let mut max = vec![0u64; nvars];
    let mut vars = vec![0u64; nvars];
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        for j in 0..nvars {
            min[j] = min[j].min(vars[j]);
            max[j] = max[j].max(vars[j]);
        }
    }
    let mut support = Vec::new();
    let mut ess = Vec::new();
    for j in 0..nvars {
        if max[j] > 0 {
            support.push(j);
        }
        if min[j] > 0 {
            ess.push(j);
        }
        if min[j] == u64::MAX {
            min[j] = 0;
        }
    }
    (min, max, support, ess)
}

fn density(max: &[u64], len: usize) -> f64 {
    if len == 0 {
        return 0.0;
    }
    let volume: f64 = max.iter().map(|&d| (d + 1) as f64).product();
    len as f64 / volume.max(1.0)
}

fn cost_model(a_max: &[u64], b_max: &[u64], da: f64, db: f64) -> (f64, f64) {
    let te: f64 = a_max
        .iter()
        .zip(b_max.iter())
        .map(|(&x, &y)| (1 + x.max(y)) as f64)
        .product();
    let tg: f64 = a_max
        .iter()
        .zip(b_max.iter())
        .map(|(&x, &y)| {
            let d = x.min(y) as f64;
            1.0 + d + 0.005 * d * d
        })
        .product();
    let ta: f64 = a_max.iter().map(|&x| (1 + x) as f64).product();
    let tb: f64 = b_max.iter().map(|&y| (1 + y) as f64).product();
    let brown_time = 0.005 * te * (da + db) + 0.004 * (tg + ta * da + tb * db);
    // FLINT keeps the Zippel estimate deliberately optimistic.
    let zippel_time = 0.3456;
    (brown_time, zippel_time)
}
