//! Tight mixed-radix array scatter-add multiplication.
//!
//! Eligible when both operands use a single exponent word, the dense volume
//! `D = prod(deg_i(A) + deg_i(B) + 1)` stays under FLINT's ordering-dependent
//! bound (`5M` for DegLex/DegRevLex, `50M` for Lex), the per-buffer allocation
//! stays under 64 MiB, and the fill ratio `D / (l_A l_B)` stays below 10.
//!
//! For `Lex` the flat buffer is not the only option: following FLINT's
//! `_fmpz_mpoly_mul_array_LEX`, the main variable `x_0` is sliced out and only
//! the remaining variables `(x_1, ..., x_{n-1})` are materialised in the dense
//! accumulator (`<= MAX_ARRAY_SIZE` cells, with `x_0` multiplier
//! `<= MAX_LEX_SIZE`). Each output `x_0` slice crosses the corresponding input
//! groups independently, keeping every worker's working set cache-sized.

use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;
use zym_core::{Arena, Coeff8, Red3Acc};

use crate::ctx::{MPolyCtx, Ordering};
use crate::monomial::monomial_cmp;
use crate::mpoly::{MPoly, NmodMPoly};

/// FLINT's degree-ordered dense bound (`fmpz_mpoly/mul.c`).
pub const MAX_DENSE_VOLUME_DEG_ORDER: u128 = 5_000_000;
/// FLINT's Lex dense bound: Lex does not carry the total-degree field.
pub const MAX_DENSE_VOLUME_LEX: u128 = 50_000_000;
/// Hard cap for one dense accumulator allocation.
pub const MAX_DENSE_BYTES: u128 = 64 * 1024 * 1024;
pub const MAX_FILL_RATIO: u128 = 10;

/// FLINT's `MAX_ARRAY_SIZE`: largest dense accumulator over the non-main
/// variables in the sliced Lex path.
pub const MAX_ARRAY_SIZE: u128 = 300_000;
/// FLINT's `MAX_LEX_SIZE`: largest multiplier along the main variable `x_0`.
pub const MAX_LEX_SIZE: u128 = 300;

const COEFF8_BYTES: u128 = 8;
const U128_BYTES: u128 = 16;
const RED3_BYTES: u128 = 24;

/// Total working-set budget for all Rayon thread-local dense accumulators.
/// FLINT keeps its array buffers cache/OOM-friendly; the previous 512 MiB cap
/// let `fateman_zp` peak at 184 MB of transient scatter buffers.
const MAX_PARALLEL_BYTES: u128 = 64 * 1024 * 1024;

/// Largest number of full-volume accumulators that fit the total budget. The
/// merge step holds one additional buffer, so the budget is reserved for it.
#[inline]
fn accumulator_count(bytes_per_buffer: u128) -> usize {
    let usable = MAX_PARALLEL_BYTES.saturating_sub(bytes_per_buffer);
    (usable / bytes_per_buffer.max(1)) as usize + 1
}

/// Largest dense volume permitted for `ord` with an element size of
/// `element_bytes`, honoring both FLINT's ordering threshold and the 64 MiB
/// single-allocation cap.
#[inline]
pub fn max_dense_volume(ord: Ordering, element_bytes: u128) -> u128 {
    let ordering_cap = match ord {
        Ordering::Lex => MAX_DENSE_VOLUME_LEX,
        Ordering::DegLex | Ordering::DegRevLex => MAX_DENSE_VOLUME_DEG_ORDER,
    };
    ordering_cap.min(MAX_DENSE_BYTES / element_bytes)
}

/// Dense mixed-radix volume for the flat `Coeff8` accumulator, with the
/// per-variable maxima already computed.
fn dense_volume_with_max(
    ctx: &MPolyCtx,
    amax: &[u64],
    bmax: &[u64],
) -> Option<(u128, Vec<u64>, Vec<usize>)> {
    let n = ctx.nvars;
    let max_volume = max_dense_volume(ctx.ord, COEFF8_BYTES);
    let mut bounds = Vec::with_capacity(n);
    let mut strides = Vec::with_capacity(n);
    let mut volume: u128 = 1;
    for k in 0..n {
        let bound = (amax[k] as u128) + (bmax[k] as u128) + 1;
        bounds.push(bound as u64);
        strides.push(volume as usize);
        volume = volume.checked_mul(bound)?;
        if volume > max_volume {
            return None;
        }
    }
    Some((volume, bounds, strides))
}

// ----------------------------------------------------------------------
// FLINT-style Lex slicing along x_0
// ----------------------------------------------------------------------

/// Sliced-Lex geometry: `(x_0 multiplier, remaining-variable volume, full
/// volume)`.
///
/// Mirrors FLINT's `_fmpz_mpoly_mul_array_LEX`: the main variable multiplier
/// must fit `MAX_LEX_SIZE` and the accumulator over `x_1..x_{n-1}` must fit
/// `MAX_ARRAY_SIZE`. The usual fill-ratio guard keeps sparse products on the
/// Johnson path.
fn lex_slice_dimensions(a: &MPoly, b: &MPoly) -> Option<(u128, u128, u128)> {
    if a.ctx.ord != Ordering::Lex || a.ctx.nvars < 2 {
        return None;
    }
    if a.ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return None;
    }
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    lex_slice_dimensions_with_max(a, b, &amax, &bmax)
}

/// [`lex_slice_dimensions`] with the per-variable maxima already computed.
fn lex_slice_dimensions_with_max(
    a: &MPoly,
    b: &MPoly,
    amax: &[u64],
    bmax: &[u64],
) -> Option<(u128, u128, u128)> {
    if a.ctx.ord != Ordering::Lex || a.ctx.nvars < 2 {
        return None;
    }
    if a.ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return None;
    }
    let main = amax[0] as u128 + bmax[0] as u128 + 1;
    if main > MAX_LEX_SIZE {
        return None;
    }
    let mut rest: u128 = 1;
    for k in 1..a.ctx.nvars {
        rest = rest.checked_mul(amax[k] as u128 + bmax[k] as u128 + 1)?;
        if rest > MAX_ARRAY_SIZE {
            return None;
        }
    }
    let full = rest.checked_mul(main)?;
    let pairs = (a.len() as u128).checked_mul(b.len() as u128)?;
    if pairs == 0 || full / pairs >= MAX_FILL_RATIO {
        return None;
    }
    Some((main, rest, full))
}

/// Whether the sliced Lex accumulator applies to `(a, b)`.
pub fn lex_sliced_eligible(a: &MPoly, b: &MPoly) -> bool {
    lex_slice_dimensions(a, b).is_some()
}

/// Per-term data and group table for sliced Lex multiplication.
struct LexSlicePlan {
    /// Offset inside the remaining-variable accumulator.
    a_rest: Vec<u32>,
    b_rest: Vec<u32>,
    /// Grouped input term indices, indexed by main-variable exponent.
    a_groups: Vec<Vec<u32>>,
    b_groups: Vec<Vec<u32>>,
    /// Main-variable exponents of the output slices that have any pair.
    out_slices: Vec<u32>,
    max_a0: u32,
    max_b0: u32,
    rest_bounds: Vec<u64>,
    rest_strides: Vec<usize>,
    rest_volume: usize,
}

impl LexSlicePlan {
    fn build(a: &MPoly, b: &MPoly, amax: &[u64], bmax: &[u64]) -> Option<Self> {
        let (_, rest, _) = lex_slice_dimensions_with_max(a, b, amax, bmax)?;
        let n = a.ctx.nvars;
        let mut rest_bounds = Vec::with_capacity(n - 1);
        let mut rest_strides = Vec::with_capacity(n - 1);
        let mut volume = 1usize;
        for k in 1..n {
            let bound = (amax[k] + bmax[k] + 1) as usize;
            rest_bounds.push(bound as u64);
            rest_strides.push(volume);
            volume *= bound;
        }
        debug_assert_eq!(volume as u128, rest);

        let mut vars = vec![0u64; n];
        let mut a_rest = vec![0u32; a.len()];
        let max_a0 = amax[0] as usize;
        let mut a_groups: Vec<Vec<u32>> = vec![Vec::new(); max_a0 + 1];
        for i in 0..a.len() {
            a.ctx.unpack(a.exps_of(i), &mut vars);
            a_groups[vars[0] as usize].push(i as u32);
            let mut off = 0usize;
            for k in 1..n {
                off += vars[k] as usize * rest_strides[k - 1];
            }
            a_rest[i] = off as u32;
        }

        let mut b_rest = vec![0u32; b.len()];
        let max_b0 = bmax[0] as usize;
        let mut b_groups: Vec<Vec<u32>> = vec![Vec::new(); max_b0 + 1];
        for j in 0..b.len() {
            b.ctx.unpack(b.exps_of(j), &mut vars);
            b_groups[vars[0] as usize].push(j as u32);
            let mut off = 0usize;
            for k in 1..n {
                off += vars[k] as usize * rest_strides[k - 1];
            }
            b_rest[j] = off as u32;
        }

        let mut out_slices = Vec::new();
        for e in 0..=(max_a0 + max_b0) {
            let lo = e.saturating_sub(max_b0);
            let hi = e.min(max_a0);
            if (lo..=hi).any(|i| !a_groups[i].is_empty() && !b_groups[e - i].is_empty()) {
                out_slices.push(e as u32);
            }
        }
        if out_slices.is_empty() {
            return None;
        }

        Some(Self {
            a_rest,
            b_rest,
            a_groups,
            b_groups,
            out_slices,
            max_a0: max_a0 as u32,
            max_b0: max_b0 as u32,
            rest_bounds,
            rest_strides,
            rest_volume: volume,
        })
    }

    /// Number of Rayon chunks: one accumulator per chunk, bounded by the
    /// total parallel working-set budget.
    fn chunk_count(&self, element_bytes: usize) -> usize {
        let bytes = (self.rest_volume as u128) * element_bytes as u128;
        let max_buffers = accumulator_count(bytes).max(1);
        zym_core::parallel::par_width()
            .max(1)
            .min(max_buffers)
            .min(self.out_slices.len())
            .max(1)
    }

    /// Converts a dense accumulator index plus the output `x_0` exponent back
    /// into a packed monomial.
    #[inline]
    fn push_term(
        &self,
        ctx: &MPolyCtx,
        e0: u32,
        idx: usize,
        coeff: Coeff8,
        vars: &mut [u64],
        out: &mut SliceTerms,
    ) {
        vars[0] = e0 as u64;
        for k in 1..ctx.nvars {
            vars[k] = (idx / self.rest_strides[k - 1]) as u64 % self.rest_bounds[k - 1];
        }
        out.exps.extend_from_slice(&ctx.pack(vars));
        out.coeffs.push(coeff);
    }
}

#[derive(Default)]
struct SliceTerms {
    exps: Vec<u64>,
    coeffs: Vec<Coeff8>,
}

fn finish_slice_terms(ctx: &MPolyCtx, arena: &Arena, partials: Vec<Option<SliceTerms>>) -> MPoly {
    let mut out = MPoly::with_capacity(ctx.clone(), 0);
    for terms in partials.into_iter().flatten() {
        out.exps.extend_from_slice(&terms.exps);
        out.coeffs.extend_from_slice(&terms.coeffs);
    }
    out.normalize(arena);
    out
}

/// i128 accumulator path. Returns `None` when any partial sum overflows and
/// the exact `Coeff8` path must take over.
fn lex_sliced_i128(a: &MPoly, b: &MPoly, plan: &LexSlicePlan, arena: &Arena) -> Option<MPoly> {
    let ctx = &a.ctx;
    let big = arena.big_for(ctx.region);
    let a_small: Vec<i128> = a
        .coeffs
        .iter()
        .map(|c| c.as_small_int().expect("small input") as i128)
        .collect();
    let b_small: Vec<i128> = b
        .coeffs
        .iter()
        .map(|c| c.as_small_int().expect("small input") as i128)
        .collect();
    let chunks = plan.chunk_count(core::mem::size_of::<i128>());
    let per_chunk = plan.out_slices.len().div_ceil(chunks);

    let partials: Vec<Option<SliceTerms>> = (0..chunks)
        .into_par_iter()
        .map(|chunk| {
            let start = chunk * per_chunk;
            let end = ((chunk + 1) * per_chunk).min(plan.out_slices.len());
            if start >= end {
                return Some(SliceTerms::default());
            }
            let mut dense = vec![0i128; plan.rest_volume];
            let mut touched: Vec<u32> = Vec::new();
            let mut terms = SliceTerms::default();
            let mut vars = vec![0u64; ctx.nvars];

            for &e0 in &plan.out_slices[start..end] {
                let lo = e0.saturating_sub(plan.max_b0);
                let hi = e0.min(plan.max_a0);
                for i in lo..=hi {
                    let j = e0 - i;
                    let ag = &plan.a_groups[i as usize];
                    let bg = &plan.b_groups[j as usize];
                    if ag.is_empty() || bg.is_empty() {
                        continue;
                    }
                    for &ai in ag {
                        let ca = a_small[ai as usize];
                        let abase = plan.a_rest[ai as usize] as usize;
                        for &bj in bg {
                            let idx = abase + plan.b_rest[bj as usize] as usize;
                            dense[idx] = dense[idx].checked_add(ca * b_small[bj as usize])?;
                            touched.push(idx as u32);
                        }
                    }
                }
                for &tid in touched.iter() {
                    let idx = tid as usize;
                    let v = dense[idx];
                    if v == 0 {
                        continue;
                    }
                    dense[idx] = 0;
                    plan.push_term(
                        ctx,
                        e0,
                        idx,
                        Coeff8::from_i128(v, big),
                        &mut vars,
                        &mut terms,
                    );
                }
                touched.clear();
            }
            Some(terms)
        })
        .collect();

    if partials.iter().any(Option::is_none) {
        return None;
    }
    Some(finish_slice_terms(ctx, arena, partials))
}

/// Exact `Coeff8` accumulator path (big coefficients or i128 overflow).
fn lex_sliced_coeff8(a: &MPoly, b: &MPoly, plan: &LexSlicePlan, arena: &Arena) -> MPoly {
    let ctx = &a.ctx;
    let big = arena.big_for(ctx.region);
    let chunks = plan.chunk_count(core::mem::size_of::<Coeff8>());
    let per_chunk = plan.out_slices.len().div_ceil(chunks);

    let partials: Vec<SliceTerms> = (0..chunks)
        .into_par_iter()
        .map(|chunk| {
            let start = chunk * per_chunk;
            let end = ((chunk + 1) * per_chunk).min(plan.out_slices.len());
            if start >= end {
                return SliceTerms::default();
            }
            let mut dense = vec![Coeff8::ZERO; plan.rest_volume];
            let mut touched: Vec<u32> = Vec::new();
            let mut terms = SliceTerms::default();
            let mut vars = vec![0u64; ctx.nvars];

            for &e0 in &plan.out_slices[start..end] {
                let lo = e0.saturating_sub(plan.max_b0);
                let hi = e0.min(plan.max_a0);
                for i in lo..=hi {
                    let j = e0 - i;
                    let ag = &plan.a_groups[i as usize];
                    let bg = &plan.b_groups[j as usize];
                    if ag.is_empty() || bg.is_empty() {
                        continue;
                    }
                    for &ai in ag {
                        let ca = a.coeffs[ai as usize];
                        let abase = plan.a_rest[ai as usize] as usize;
                        for &bj in bg {
                            let idx = abase + plan.b_rest[bj as usize] as usize;
                            let prod = ca.mul(b.coeffs[bj as usize], big);
                            dense[idx] = dense[idx].add(prod, big);
                            touched.push(idx as u32);
                        }
                    }
                }
                for &tid in touched.iter() {
                    let idx = tid as usize;
                    let coeff = dense[idx];
                    if coeff.is_zero(big) {
                        continue;
                    }
                    dense[idx] = Coeff8::ZERO;
                    plan.push_term(ctx, e0, idx, coeff, &mut vars, &mut terms);
                }
                touched.clear();
            }
            terms
        })
        .collect();

    let some_partials = partials.into_iter().map(Some).collect();
    finish_slice_terms(ctx, arena, some_partials)
}

/// Multiplication through the sliced Lex accumulator. Returns `None` when the
/// input is not slice-eligible.
fn mul_array_lex_sliced(
    a: &MPoly,
    b: &MPoly,
    amax: &[u64],
    bmax: &[u64],
    arena: &Arena,
) -> Option<MPoly> {
    let plan = LexSlicePlan::build(a, b, amax, bmax)?;
    let small_inputs = a.coeffs.iter().all(|c| c.as_small_int().is_some())
        && b.coeffs.iter().all(|c| c.as_small_int().is_some());
    if small_inputs {
        if let Some(out) = lex_sliced_i128(a, b, &plan, arena) {
            return Some(out);
        }
    }
    Some(lex_sliced_coeff8(a, b, &plan, arena))
}

// ----------------------------------------------------------------------
// Degree-sliced accumulators for DegLex / DegRevLex
// ----------------------------------------------------------------------

/// Largest dense accumulator (in cells) over the variables that remain after
/// one variable is eliminated through the total-degree field. 4-variable
/// `d = 20` products land at `41^3 = 68,921` cells (1.1 MiB per `u128`
/// buffer), so every worker's scatter buffer stays cache-sized.
pub const MAX_DEGREE_SLICE_CELLS: u128 = 1 << 20;

/// Minimum pair work assigned to one pool chunk. p4.2 A/B: 30k balances the
/// 245k-pair d=8 product over 8 workers while keeping per-chunk overhead low;
/// 200k left d=8 at a single chunk.
const SLICE_PAIRS_PER_CHUNK: u64 = 30_000;

/// Geometry of a degree-sliced product.
///
/// The total degree of an output monomial is the sum of the input terms'
/// degrees, which both `DegLex` and `DegRevLex` already store in the MSB
/// degree field. Output slices are therefore disjoint and globally ordered by
/// degree. Inside a slice the *least significant* variable of the ordering is
/// determined by the degree (`x_0` for `DegRevLex`, `x_{n-1}` for `DegLex`),
/// so a dense accumulator over the remaining variables uniquely represents the
/// slice and must only be scanned in the direction that reproduces the
/// monomial order.
struct DegreeSliceGeometry {
    /// Variable determined by the output degree.
    elim: usize,
    /// Remaining variables, most significant first in the monomial order.
    sig_vars: Vec<usize>,
    /// Bound (`deg_A + deg_B + 1`) of each remaining variable.
    bounds: Vec<u64>,
    /// Mixed-radix strides over `sig_vars`.
    strides: Vec<usize>,
    inner_volume: usize,
    /// `true`: scan cells in increasing index order (`DegRevLex`);
    /// `false`: scan in decreasing order (`DegLex`).
    forward: bool,
}

fn degree_slice_geometry(
    ord: Ordering,
    nvars: usize,
    a_max: &[u64],
    b_max: &[u64],
    a_len: usize,
    b_len: usize,
) -> Option<DegreeSliceGeometry> {
    if !ord.has_degree_field() || nvars < 2 {
        return None;
    }
    let mut bounds = Vec::with_capacity(nvars);
    let mut full: u128 = 1;
    for k in 0..nvars {
        let bound = (a_max[k] as u128)
            .checked_add(b_max[k] as u128)?
            .checked_add(1)?;
        bounds.push(bound as u64);
        full = full.checked_mul(bound)?;
    }
    let pairs = (a_len as u128).checked_mul(b_len as u128)?;
    if pairs == 0 || full / pairs >= MAX_FILL_RATIO {
        return None;
    }
    // The eliminated variable must be the least significant one so that a
    // plain buffer scan emits monomials in descending order (no merge sort).
    let elim = if ord == Ordering::DegRevLex {
        0
    } else {
        nvars - 1
    };
    let inner_volume = full / bounds[elim] as u128;
    if inner_volume > MAX_DEGREE_SLICE_CELLS {
        return None;
    }
    let mut sig_vars = Vec::with_capacity(nvars - 1);
    let indexes: Vec<usize> = if ord == Ordering::DegRevLex {
        (0..nvars).rev().collect()
    } else {
        (0..nvars).collect()
    };
    for k in indexes {
        if k != elim {
            sig_vars.push(k);
        }
    }
    let mut inner_bounds = Vec::with_capacity(nvars - 1);
    for &k in &sig_vars {
        inner_bounds.push(bounds[k]);
    }
    let m = sig_vars.len();
    let mut strides = vec![0usize; m];
    let mut acc: usize = 1;
    for t in (0..m).rev() {
        strides[t] = acc;
        acc = acc.checked_mul(inner_bounds[t] as usize)?;
    }
    Some(DegreeSliceGeometry {
        elim,
        sig_vars,
        bounds: inner_bounds,
        strides,
        inner_volume: acc,
        forward: ord == Ordering::DegRevLex,
    })
}

/// Exponent reads shared by `MPoly` and `NmodMPoly` for plan construction.
trait SliceSource {
    fn slice_len(&self) -> usize;
    fn slice_unpack(&self, i: usize, vars: &mut [u64]);
    fn slice_degree(&self, i: usize) -> u64;
}

impl SliceSource for MPoly {
    fn slice_len(&self) -> usize {
        self.len()
    }
    fn slice_unpack(&self, i: usize, vars: &mut [u64]) {
        self.ctx.unpack(self.exps_of(i), vars);
    }
    fn slice_degree(&self, i: usize) -> u64 {
        self.ctx.degree_of(self.exps_of(i))
    }
}

impl SliceSource for NmodMPoly {
    fn slice_len(&self) -> usize {
        self.len()
    }
    fn slice_unpack(&self, i: usize, vars: &mut [u64]) {
        self.ctx.unpack(self.exps_of(i), vars);
    }
    fn slice_degree(&self, i: usize) -> u64 {
        self.ctx.degree_of(self.exps_of(i))
    }
}

/// Term groups and dense offsets for a degree-sliced product.
struct DegreeSlicePlan {
    geom: DegreeSliceGeometry,
    a_inner: Vec<u32>,
    b_inner: Vec<u32>,
    a_groups: Vec<Vec<u32>>,
    b_groups: Vec<Vec<u32>>,
    /// Output total degrees that receive at least one product, ascending.
    out_slices: Vec<u32>,
    /// Number of input pairs feeding each entry of `out_slices`.
    pair_counts: Vec<u64>,
    max_a_deg: u32,
    max_b_deg: u32,
}

impl DegreeSlicePlan {
    fn build<A: SliceSource, B: SliceSource>(
        a: &A,
        b: &B,
        ord: Ordering,
        nvars: usize,
        a_max: &[u64],
        b_max: &[u64],
    ) -> Option<Self> {
        let geom = degree_slice_geometry(ord, nvars, a_max, b_max, a.slice_len(), b.slice_len())?;
        let mut vars = vec![0u64; nvars];
        let mut a_inner = vec![0u32; a.slice_len()];
        let mut a_degs = vec![0u32; a.slice_len()];
        let mut max_a_deg = 0u32;
        for i in 0..a.slice_len() {
            a.slice_unpack(i, &mut vars);
            let mut off = 0usize;
            for (t, &k) in geom.sig_vars.iter().enumerate() {
                off += vars[k] as usize * geom.strides[t];
            }
            debug_assert!(off < geom.inner_volume);
            a_inner[i] = off as u32;
            let d = a.slice_degree(i) as u32;
            a_degs[i] = d;
            max_a_deg = max_a_deg.max(d);
        }
        let mut b_inner = vec![0u32; b.slice_len()];
        let mut b_degs = vec![0u32; b.slice_len()];
        let mut max_b_deg = 0u32;
        for j in 0..b.slice_len() {
            b.slice_unpack(j, &mut vars);
            let mut off = 0usize;
            for (t, &k) in geom.sig_vars.iter().enumerate() {
                off += vars[k] as usize * geom.strides[t];
            }
            debug_assert!(off < geom.inner_volume);
            b_inner[j] = off as u32;
            let d = b.slice_degree(j) as u32;
            b_degs[j] = d;
            max_b_deg = max_b_deg.max(d);
        }
        let mut a_groups: Vec<Vec<u32>> = vec![Vec::new(); max_a_deg as usize + 1];
        for (i, &d) in a_degs.iter().enumerate() {
            a_groups[d as usize].push(i as u32);
        }
        let mut b_groups: Vec<Vec<u32>> = vec![Vec::new(); max_b_deg as usize + 1];
        for (j, &d) in b_degs.iter().enumerate() {
            b_groups[d as usize].push(j as u32);
        }
        let mut out_slices = Vec::new();
        let mut pair_counts = Vec::new();
        for s in 0..=(max_a_deg + max_b_deg) {
            let lo = s.saturating_sub(max_b_deg);
            let hi = s.min(max_a_deg);
            let mut count = 0u64;
            for da in lo..=hi {
                let ag = &a_groups[da as usize];
                let bg = &b_groups[(s - da) as usize];
                if ag.is_empty() || bg.is_empty() {
                    continue;
                }
                count += ag.len() as u64 * bg.len() as u64;
            }
            if count > 0 {
                out_slices.push(s);
                pair_counts.push(count);
            }
        }
        if out_slices.is_empty() {
            return None;
        }
        Some(Self {
            geom,
            a_inner,
            b_inner,
            a_groups,
            b_groups,
            out_slices,
            pair_counts,
            max_a_deg,
            max_b_deg,
        })
    }

    fn total_pairs(&self) -> u64 {
        self.pair_counts.iter().sum()
    }

    /// Contiguous output-slice ranges with roughly equal pair work.
    fn chunk_ranges(&self, chunks: usize) -> Vec<(usize, usize)> {
        let n = self.out_slices.len();
        let chunks = chunks.max(1).min(n);
        if chunks <= 1 {
            return vec![(0, n)];
        }
        let total = self.total_pairs();
        let mut prefix = Vec::with_capacity(n);
        let mut acc = 0u64;
        for &c in &self.pair_counts {
            acc += c;
            prefix.push(acc);
        }
        let mut ranges = Vec::with_capacity(chunks);
        let mut start = 0usize;
        for c in 1..chunks {
            // Target boundary after `c` chunks of work.
            let target = ((total as u128 * c as u128) / chunks as u128) as u64;
            // Keep at least one slice for every remaining chunk.
            let max_end = n - (chunks - c);
            let mut end = start + 1;
            while end < max_end && prefix[end - 1] < target {
                end += 1;
            }
            ranges.push((start, end));
            start = end;
        }
        ranges.push((start, n));
        ranges
    }

    fn chunk_count(&self, element_bytes: u128) -> usize {
        let bytes = (self.geom.inner_volume as u128) * element_bytes;
        let max_buffers = accumulator_count(bytes).max(1);
        let work_chunks = ((self.total_pairs() / SLICE_PAIRS_PER_CHUNK) as usize).max(1);
        zym_core::parallel::par_width()
            .max(1)
            .min(max_buffers)
            .min(self.out_slices.len())
            .min(work_chunks)
            .max(1)
    }
}

#[derive(Default)]
struct SliceTermsNmod {
    exps: Vec<u64>,
    coeffs: Vec<u64>,
}

/// Per-chunk state that turns a non-zero accumulator cell back into a packed
/// monomial.
///
/// The accumulator scans test every cell, but only a small minority survive,
/// so the exponent reconstruction (one division and one modulo per remaining
/// variable) plus the pack lives in `#[cold]` methods that the scan loops call
/// only for non-zero cells.
struct SliceEmitter<'a> {
    ctx: &'a MPolyCtx,
    geom: &'a DegreeSliceGeometry,
    vars: Vec<u64>,
    exp_buf: Vec<u64>,
    /// Total degree of the slice currently being emitted.
    degree: u64,
}

impl<'a> SliceEmitter<'a> {
    fn new(ctx: &'a MPolyCtx, geom: &'a DegreeSliceGeometry) -> Self {
        Self {
            ctx,
            geom,
            vars: vec![0u64; ctx.nvars],
            exp_buf: vec![0u64; ctx.words_per_exp],
            degree: 0,
        }
    }

    /// Packs the monomial of cell `idx` into `self.exp_buf`.
    #[cold]
    fn pack_cell(&mut self, idx: usize) {
        let mut sum = 0u64;
        for t in 0..self.geom.sig_vars.len() {
            let e = (idx / self.geom.strides[t]) as u64 % self.geom.bounds[t];
            self.vars[self.geom.sig_vars[t]] = e;
            sum += e;
        }
        self.vars[self.geom.elim] = self.degree - sum;
        self.ctx.pack_into(&self.vars, &mut self.exp_buf);
    }

    /// Appends one exact accumulator cell as a term.
    #[cold]
    fn emit_exact(&mut self, terms: &mut SliceTerms, idx: usize, value: i128, arena: &Arena) {
        self.pack_cell(idx);
        terms.exps.extend_from_slice(&self.exp_buf);
        terms
            .coeffs
            .push(Coeff8::from_i128(value, arena.big_for(self.ctx.region)));
    }

    /// Appends one modular accumulator cell as a term; cells whose reduction
    /// vanishes are dropped.
    #[cold]
    fn emit_nmod(&mut self, terms: &mut SliceTermsNmod, idx: usize, value: u128, modulo: u128) {
        let c = (value % modulo) as u64;
        if c == 0 {
            return;
        }
        self.pack_cell(idx);
        terms.exps.extend_from_slice(&self.exp_buf);
        terms.coeffs.push(c);
    }
}

/// Scatter-adds one `a_chunk × b_chunk` tile into a `u128` accumulator.
///
/// `U32` selects the narrow product path used when `n <= u32::MAX`: both
/// coefficients are then below `2^32`, so their product fits a `u64` and the
/// 128-bit multiply disappears. `TRACK` additionally records cells that were
/// still zero in the sparse bitmap.
///
/// # Safety
///
/// Every index in `a_chunk`/`b_chunk` must be in bounds for the paired arrays,
/// and `abase + b_inner[bj]` must stay below the accumulator length.
#[inline(always)]
unsafe fn scatter_nmod_tile<const U32: bool, const TRACK: bool>(
    a_chunk: &[u32],
    b_chunk: &[u32],
    a_coeffs: &[u64],
    b_coeffs: &[u64],
    a_inner: &[u32],
    b_inner: &[u32],
    dense_ptr: *mut u128,
    bm_ptr: *mut u64,
) {
    for &ai in a_chunk {
        let ai = ai as usize;
        let ca = *a_coeffs.get_unchecked(ai);
        let abase = *a_inner.get_unchecked(ai) as usize;
        for &bj in b_chunk {
            let bj = bj as usize;
            let idx = abase + *b_inner.get_unchecked(bj) as usize;
            let cb = *b_coeffs.get_unchecked(bj);
            // `n <= u32::MAX` keeps both factors below 2^32, so the product
            // fits a `u64`; the wide path keeps the unreduced `u128` product.
            let prod = if U32 {
                ((ca as u64) * (cb as u64)) as u128
            } else {
                (ca as u128) * (cb as u128)
            };
            let cell = dense_ptr.add(idx);
            if TRACK && *cell == 0 {
                *bm_ptr.add(idx >> 6) |= 1u64 << (idx & 63);
            }
            *cell += prod;
        }
    }
}

fn degree_sliced_nmod(a: &NmodMPoly, b: &NmodMPoly, plan: &DegreeSlicePlan) -> NmodMPoly {
    let ctx = &a.ctx;
    let m = a.mod_ctx;
    let geom = &plan.geom;
    let modulo = m.n as u128;
    let chunks = plan.chunk_count(core::mem::size_of::<u128>() as u128);
    let ranges = plan.chunk_ranges(chunks);

    let partials: Vec<SliceTermsNmod> = ranges
        .into_par_iter()
        .map(|(start, end)| {
            let mut dense = vec![0u128; geom.inner_volume];
            // Bitmap of cells touched by the current slice: emission visits
            // only nonzeros instead of scanning the whole inner volume for
            // every output degree (an O(slices * volume) pass that dominated
            // the sparse-product profile).
            let bitmap_words = geom.inner_volume.div_ceil(64);
            // Allocated lazily: densely covered products never need the touched
            // tracking, so they pay neither the memory nor the setup.
            let mut bitmap: Vec<u64> = Vec::new();
            let mut touched: Vec<u32> = Vec::new();
            let mut terms = SliceTermsNmod::default();
            let mut emitter = SliceEmitter::new(ctx, geom);
            // Both coefficients of the narrow path stay below 2^32, so their
            // unreduced product fits a `u64`.
            let narrow = m.n <= u32::MAX as u64;
            // Descending output degree so chunk concatenation needs no merge.
            for si in (start..end).rev() {
                let s = plan.out_slices[si];
                emitter.degree = s as u64;
                // Track touched cells only when this slice is sparse relative
                // to the inner volume; dense slices are cheaper to sweep.
                let sparse = plan.pair_counts[si].saturating_mul(4) < geom.inner_volume as u64;
                let lo = s.saturating_sub(plan.max_b_deg);
                let hi = s.min(plan.max_a_deg);
                if sparse && bitmap.is_empty() {
                    bitmap = vec![0u64; bitmap_words];
                }
                for da in lo..=hi {
                    let ag = &plan.a_groups[da as usize];
                    let bg = &plan.b_groups[(s - da) as usize];
                    if ag.is_empty() || bg.is_empty() {
                        continue;
                    }
                    // Indices come from the plan (inner indices below
                    // `inner_volume`, coefficient indices below the input
                    // lengths), so the unchecked accesses mirror the exact
                    // kernel's.
                    let dense_ptr = dense.as_mut_ptr();
                    let bm_ptr = bitmap.as_mut_ptr();
                    let a_inner = plan.a_inner.as_slice();
                    let b_inner = plan.b_inner.as_slice();
                    let a_coeffs = a.coeffs.as_slice();
                    let b_coeffs = b.coeffs.as_slice();
                    for a_chunk in group_chunks(ag) {
                        for b_chunk in group_chunks(bg) {
                            // SAFETY: see above; `dense` is not resized here.
                            unsafe {
                                match (narrow, sparse) {
                                    (true, true) => scatter_nmod_tile::<true, true>(
                                        a_chunk, b_chunk, a_coeffs, b_coeffs, a_inner, b_inner,
                                        dense_ptr, bm_ptr,
                                    ),
                                    (true, false) => scatter_nmod_tile::<true, false>(
                                        a_chunk, b_chunk, a_coeffs, b_coeffs, a_inner, b_inner,
                                        dense_ptr, bm_ptr,
                                    ),
                                    (false, true) => scatter_nmod_tile::<false, true>(
                                        a_chunk, b_chunk, a_coeffs, b_coeffs, a_inner, b_inner,
                                        dense_ptr, bm_ptr,
                                    ),
                                    (false, false) => scatter_nmod_tile::<false, false>(
                                        a_chunk, b_chunk, a_coeffs, b_coeffs, a_inner, b_inner,
                                        dense_ptr, bm_ptr,
                                    ),
                                }
                            }
                        }
                    }
                }
                if sparse {
                    touched.clear();
                    for (w, &word) in bitmap.iter().enumerate() {
                        let mut bits = word;
                        while bits != 0 {
                            let b = bits.trailing_zeros() as usize;
                            bits &= bits - 1;
                            touched.push((w * 64 + b) as u32);
                        }
                    }
                    if geom.forward {
                        for &idx in &touched {
                            let idx = idx as usize;
                            let v = dense[idx];
                            if v != 0 {
                                dense[idx] = 0;
                                emitter.emit_nmod(&mut terms, idx, v, modulo);
                            }
                        }
                    } else {
                        for &idx in touched.iter().rev() {
                            let idx = idx as usize;
                            let v = dense[idx];
                            if v != 0 {
                                dense[idx] = 0;
                                emitter.emit_nmod(&mut terms, idx, v, modulo);
                            }
                        }
                    }
                    bitmap.fill(0);
                } else if geom.forward {
                    for idx in 0..geom.inner_volume {
                        let v = dense[idx];
                        if v != 0 {
                            dense[idx] = 0;
                            emitter.emit_nmod(&mut terms, idx, v, modulo);
                        }
                    }
                } else {
                    for idx in (0..geom.inner_volume).rev() {
                        let v = dense[idx];
                        if v != 0 {
                            dense[idx] = 0;
                            emitter.emit_nmod(&mut terms, idx, v, modulo);
                        }
                    }
                }
            }
            terms
        })
        .collect();

    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, 0);
    for terms in partials.into_iter().rev() {
        out.exps.extend_from_slice(&terms.exps);
        out.coeffs.extend_from_slice(&terms.coeffs);
    }
    out.normalize();
    out
}

/// Cache-blocking width for the pair loops. Both index ranges are blocked so
/// a tile's accumulator lines stay resident while it is updated.
const ACC_BLOCK: usize = 128;

/// Splits a group into cache-sized slices; small groups yield one full slice
/// with no chunk-iterator state.
#[inline(always)]
fn group_chunks(group: &[u32]) -> impl Iterator<Item = &[u32]> {
    let block = if group.len() <= ACC_BLOCK {
        group.len().max(1)
    } else {
        ACC_BLOCK
    };
    group.chunks(block)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExactAcc {
    I64,
    I128,
}

/// Chooses the accumulator width from a single conservative budget:
/// `max|a| * max|b| * min(len_a, len_b)`. Each output cell receives at most
/// `min(len_a, len_b)` products, so this bounds every cell (and every partial
/// sum) without any per-pair overflow branch.
fn exact_acc_kind(a: &MPoly, b: &MPoly) -> Option<ExactAcc> {
    let mut amax = 0u128;
    for c in &a.coeffs {
        amax = amax.max(c.as_small_int()?.unsigned_abs() as u128);
    }
    let mut bmax = 0u128;
    for c in &b.coeffs {
        bmax = bmax.max(c.as_small_int()?.unsigned_abs() as u128);
    }
    let min_len = a.len().min(b.len()) as u128;
    let budget = amax.checked_mul(bmax)?.checked_mul(min_len)?;
    if budget <= i64::MAX as u128 {
        Some(ExactAcc::I64)
    } else if budget <= i128::MAX as u128 {
        Some(ExactAcc::I128)
    } else {
        None
    }
}

macro_rules! degree_sliced_exact {
    ($name:ident, $ty:ty) => {
        /// Degree-sliced exact accumulation. The accumulator width was chosen
        /// by [`exact_acc_kind`], so `+=` is branch-free and cannot overflow.
        fn $name(a: &MPoly, b: &MPoly, plan: &DegreeSlicePlan, arena: &Arena) -> MPoly {
            let ctx = &a.ctx;
            let geom = &plan.geom;
            let a_small: Vec<$ty> = a
                .coeffs
                .iter()
                .map(|c| c.as_small_int().expect("small input") as $ty)
                .collect();
            let b_small: Vec<$ty> = b
                .coeffs
                .iter()
                .map(|c| c.as_small_int().expect("small input") as $ty)
                .collect();
            let chunks = plan.chunk_count(core::mem::size_of::<$ty>() as u128);
            let ranges = plan.chunk_ranges(chunks);
            let partials: Vec<SliceTerms> = zym_core::map(ranges.len(), |ri| {
                let (start, end) = ranges[ri];
                let mut dense = vec![0 as $ty; geom.inner_volume];
                let bitmap_words = geom.inner_volume.div_ceil(64);
                let mut bitmap: Vec<u64> = Vec::new();
                let mut touched: Vec<u32> = Vec::new();
                let mut terms = SliceTerms::default();
                let est: usize = (start..end)
                    .map(|si| plan.pair_counts[si].min(geom.inner_volume as u64) as usize)
                    .sum::<usize>()
                    .min(1 << 16);
                terms.exps.reserve(est * ctx.words_per_exp);
                terms.coeffs.reserve(est);
                let mut emitter = SliceEmitter::new(ctx, geom);
                for si in (start..end).rev() {
                    let s = plan.out_slices[si];
                    emitter.degree = s as u64;
                    // Track touched cells only for sparse slices; dense
                    // ones are cheaper to sweep in index order.
                    let sparse = plan.pair_counts[si].saturating_mul(4) < geom.inner_volume as u64;
                    let lo = s.saturating_sub(plan.max_b_deg);
                    let hi = s.min(plan.max_a_deg);
                    for da in lo..=hi {
                        let ag = &plan.a_groups[da as usize];
                        let bg = &plan.b_groups[(s - da) as usize];
                        if ag.is_empty() || bg.is_empty() {
                            continue;
                        }
                        if sparse && bitmap.is_empty() {
                            bitmap = vec![0u64; bitmap_words];
                        }
                        let dense_ptr = dense.as_mut_ptr();
                        let bm_ptr = bitmap.as_mut_ptr();
                        let a_inner = plan.a_inner.as_slice();
                        let b_inner = plan.b_inner.as_slice();
                        // Indices come from the plan (inner indices below
                        // `inner_volume`, coefficient indices below the
                        // input lengths), so the unchecked accesses below
                        // are the same loads the safe version performs.
                        if sparse {
                            for a_chunk in group_chunks(ag) {
                                for b_chunk in group_chunks(bg) {
                                    for &ai in a_chunk {
                                        let ca = unsafe { *a_small.get_unchecked(ai as usize) };
                                        let abase =
                                            unsafe { *a_inner.get_unchecked(ai as usize) } as usize;
                                        for &bj in b_chunk {
                                            let idx = abase
                                                + unsafe { *b_inner.get_unchecked(bj as usize) }
                                                    as usize;
                                            let cb = unsafe { *b_small.get_unchecked(bj as usize) };
                                            unsafe {
                                                let cell = dense_ptr.add(idx);
                                                if *cell == 0 {
                                                    *bm_ptr.add(idx >> 6) |= 1u64 << (idx & 63);
                                                }
                                                *cell += ca * cb;
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            for a_chunk in group_chunks(ag) {
                                for b_chunk in group_chunks(bg) {
                                    for &ai in a_chunk {
                                        let ca = unsafe { *a_small.get_unchecked(ai as usize) };
                                        let abase =
                                            unsafe { *a_inner.get_unchecked(ai as usize) } as usize;
                                        for &bj in b_chunk {
                                            let idx = abase
                                                + unsafe { *b_inner.get_unchecked(bj as usize) }
                                                    as usize;
                                            let cb = unsafe { *b_small.get_unchecked(bj as usize) };
                                            unsafe {
                                                let cell = dense_ptr.add(idx);
                                                *cell += ca * cb;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // The zero test stays inline; only surviving cells pay for
                    // the out-of-line exponent/coefficient conversion.
                    if sparse {
                        touched.clear();
                        for (w, &word) in bitmap.iter().enumerate() {
                            let mut bits = word;
                            while bits != 0 {
                                let b = bits.trailing_zeros() as usize;
                                bits &= bits - 1;
                                touched.push((w * 64 + b) as u32);
                            }
                        }
                        if geom.forward {
                            for &idx in &touched {
                                let idx = idx as usize;
                                let v = dense[idx];
                                if v != 0 {
                                    dense[idx] = 0;
                                    emitter.emit_exact(&mut terms, idx, v as i128, arena);
                                }
                            }
                        } else {
                            for &idx in touched.iter().rev() {
                                let idx = idx as usize;
                                let v = dense[idx];
                                if v != 0 {
                                    dense[idx] = 0;
                                    emitter.emit_exact(&mut terms, idx, v as i128, arena);
                                }
                            }
                        }
                        bitmap.fill(0);
                    } else if geom.forward {
                        for idx in 0..geom.inner_volume {
                            let v = dense[idx];
                            if v != 0 {
                                dense[idx] = 0;
                                emitter.emit_exact(&mut terms, idx, v as i128, arena);
                            }
                        }
                    } else {
                        for idx in (0..geom.inner_volume).rev() {
                            let v = dense[idx];
                            if v != 0 {
                                dense[idx] = 0;
                                emitter.emit_exact(&mut terms, idx, v as i128, arena);
                            }
                        }
                    }
                }
                terms
            });

            let total_terms: usize = partials.iter().map(|t| t.coeffs.len()).sum();
            let mut out = MPoly::with_capacity(ctx.clone(), total_terms);
            for terms in partials.into_iter().rev() {
                out.exps.extend_from_slice(&terms.exps);
                out.coeffs.extend_from_slice(&terms.coeffs);
            }
            // The array kernel emits monomials in strictly descending order
            // with no zero coefficients, so only the O(1) length sweep is
            // needed (the debug build still proves the ordering).
            debug_assert!((1..out.len())
                .all(|i| { monomial_cmp(ctx, out.exps_of(i - 1), out.exps_of(i)).is_gt() }));
            out.normalize_empty_safe();
            out
        }
    };
}

degree_sliced_exact!(degree_sliced_i64, i64);
degree_sliced_exact!(degree_sliced_i128, i128);

/// Degree-sliced kernel with the per-variable maxima already computed by the
/// caller (`mul_array` needs them for the repack check anyway).
fn mul_array_degree_sliced_with_max(
    a: &MPoly,
    b: &MPoly,
    amax: &[u64],
    bmax: &[u64],
    arena: &Arena,
) -> Option<MPoly> {
    let plan = DegreeSlicePlan::build(a, b, a.ctx.ord, a.ctx.nvars, amax, bmax)?;
    match exact_acc_kind(a, b)? {
        ExactAcc::I64 => Some(degree_sliced_i64(a, b, &plan, arena)),
        ExactAcc::I128 => Some(degree_sliced_i128(a, b, &plan, arena)),
    }
}

fn mul_array_degree_sliced_nmod(
    a: &NmodMPoly,
    b: &NmodMPoly,
    amax: &[u64],
    bmax: &[u64],
) -> Option<NmodMPoly> {
    if !a.ctx.ord.has_degree_field() {
        return None;
    }
    let min_len = a.len().min(b.len()) as u128;
    let nm1 = (a.mod_ctx.n - 1) as u128;
    let u128_safe = min_len
        .checked_mul(nm1)
        .and_then(|v| v.checked_mul(nm1))
        .map(|v| v < u128::MAX)
        .unwrap_or(false);
    if !u128_safe {
        return None;
    }
    let plan = DegreeSlicePlan::build(a, b, a.ctx.ord, a.ctx.nvars, amax, bmax)?;
    Some(degree_sliced_nmod(a, b, &plan))
}

/// Whether the array path is applicable.
pub fn array_eligible(a: &MPoly, b: &MPoly) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    array_eligible_with_max(a, b, &amax, &bmax)
}

/// [`array_eligible`] with the per-variable maxima already computed.
pub(crate) fn array_eligible_with_max(a: &MPoly, b: &MPoly, amax: &[u64], bmax: &[u64]) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    // The degree-sliced accumulator repacks exponents itself, so it does not
    // require a single-word input layout.
    if a.ctx.ord.has_degree_field() && a.ctx.nvars >= 2 {
        if degree_slice_geometry(a.ctx.ord, a.ctx.nvars, amax, bmax, a.len(), b.len()).is_some() {
            return true;
        }
    }
    // The flat accumulator needs a single-word exponent vector. `bits <= 37`
    // only approximates it and admits multi-word layouts.
    if a.ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return false;
    }
    if lex_slice_dimensions_with_max(a, b, amax, bmax).is_some() {
        return true;
    }
    let Some((volume, _, _)) = dense_volume_with_max(&a.ctx, amax, bmax) else {
        return false;
    };
    let pairs = (a.len() as u128) * (b.len() as u128);
    if pairs == 0 {
        return false;
    }
    volume / pairs < MAX_FILL_RATIO
}

pub fn array_eligible_nmod(a: &NmodMPoly, b: &NmodMPoly) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    array_eligible_nmod_with_max(a, b, &amax, &bmax)
}

/// [`array_eligible_nmod`] with the per-variable maxima already computed.
pub(crate) fn array_eligible_nmod_with_max(
    a: &NmodMPoly,
    b: &NmodMPoly,
    amax: &[u64],
    bmax: &[u64],
) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let n = a.ctx.nvars;
    // The degree-sliced accumulator repacks exponents itself, so it does not
    // require a single-word input layout.
    if a.ctx.ord.has_degree_field()
        && n >= 2
        && degree_slice_geometry(a.ctx.ord, n, amax, bmax, a.len(), b.len()).is_some()
    {
        let min_len = a.len().min(b.len()) as u128;
        let nm1 = (a.mod_ctx.n - 1) as u128;
        let u128_safe = min_len
            .checked_mul(nm1)
            .and_then(|v| v.checked_mul(nm1))
            .map(|v| v < u128::MAX)
            .unwrap_or(false);
        if u128_safe {
            return true;
        }
    }
    if a.ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return false;
    }
    let max_volume = max_dense_volume(a.ctx.ord, U128_BYTES);
    let mut volume: u128 = 1;
    for k in 0..n {
        volume = match volume.checked_mul((amax[k] as u128) + (bmax[k] as u128) + 1) {
            Some(v) if v <= max_volume => v,
            _ => return false,
        };
    }
    let pairs = (a.len() as u128) * (b.len() as u128);
    pairs > 0 && volume / pairs < MAX_FILL_RATIO
}

/// Exponent width needed to hold the product of `a` and `b`.
///
/// Degree orderings store the true total degree of every term, so the degree
/// bound is the operands' maximum degree instead of the sum of their
/// per-variable maxima; that keeps `d >= 16` Fateman products at their input
/// width instead of repacking both operands to 16-bit fields.
fn required_product_bits<A: SliceSource, B: SliceSource>(
    ctx: &MPolyCtx,
    a: &A,
    b: &B,
    a_max: &[u64],
    b_max: &[u64],
) -> u8 {
    if ctx.ord.has_degree_field() {
        let a_deg = (0..a.slice_len())
            .map(|i| a.slice_degree(i))
            .max()
            .unwrap_or(0);
        let b_deg = (0..b.slice_len())
            .map(|i| b.slice_degree(i))
            .max()
            .unwrap_or(0);
        ctx.required_bits_for_sums_with_deg(a_max, b_max, a_deg, b_deg)
    } else {
        ctx.required_bits_for_sums(a_max, b_max)
    }
}

/// Scatter-add multiplication with `Coeff8` coefficients.
pub fn mul_array(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    if a.is_empty() || b.is_empty() {
        return MPoly::zero(&a.ctx);
    }
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    mul_array_with_max(a, b, &amax, &bmax, arena)
}

/// [`mul_array`] with the per-variable maxima already computed; the caller
/// keeps them across the eligibility check and the repack test.
pub(crate) fn mul_array_with_max(
    a: &MPoly,
    b: &MPoly,
    amax: &[u64],
    bmax: &[u64],
    arena: &Arena,
) -> MPoly {
    if let Some((a, b)) = MPoly::align_contexts(a, b) {
        let amax = a.max_per_var();
        let bmax = b.max_per_var();
        return mul_array_with_max(&a, &b, &amax, &bmax, arena);
    }
    if a.is_empty() || b.is_empty() {
        return MPoly::zero(&a.ctx);
    }
    let ctx = a.ctx.clone();
    let big = arena.big_for(ctx.region);
    let req = required_product_bits(&ctx, a, b, amax, bmax);
    if req > ctx.bits {
        return mul_array_with_max(&a.repack(req), &b.repack(req), amax, bmax, arena);
    }
    // Lex products use FLINT's x_0-sliced accumulator when the FLINT limits
    // (MAX_LEX_SIZE / MAX_ARRAY_SIZE) admit it; otherwise fall through to the
    // flat buffer (or Johnson when even that is too large).
    if ctx.ord == Ordering::Lex {
        if let Some(out) = mul_array_lex_sliced(a, b, amax, bmax, arena) {
            return out;
        }
    }
    // Degree orderings carry the total degree, so output slices are disjoint
    // and globally ordered; this keeps every worker's scatter buffer small
    // enough for the full thread count.
    if ctx.ord.has_degree_field() {
        if let Some(out) = mul_array_degree_sliced_with_max(a, b, amax, bmax, arena) {
            return out;
        }
    }
    let Some((volume, bounds, strides)) = dense_volume_with_max(&a.ctx, amax, bmax) else {
        return super::johnson::mul_johnson(a, b, arena);
    };
    let n = ctx.nvars;
    let d = volume as usize;

    let mut a_vars = vec![0u64; a.len() * n];
    let mut b_vars = vec![0u64; b.len() * n];
    let mut a_off = vec![0usize; a.len()];
    let mut b_off = vec![0usize; b.len()];
    for i in 0..a.len() {
        ctx.unpack(a.exps_of(i), &mut a_vars[i * n..(i + 1) * n]);
        let mut off = 0usize;
        for k in 0..n {
            off += a_vars[i * n + k] as usize * strides[k];
        }
        a_off[i] = off;
    }
    for j in 0..b.len() {
        ctx.unpack(b.exps_of(j), &mut b_vars[j * n..(j + 1) * n]);
        let mut off = 0usize;
        for k in 0..n {
            off += b_vars[j * n + k] as usize * strides[k];
        }
        b_off[j] = off;
    }

    let mut out = MPoly::with_capacity(ctx.clone(), 0);
    let mut vars = vec![0u64; n];

    let small_inputs = a.coeffs.iter().all(|c| c.as_small_int().is_some())
        && b.coeffs.iter().all(|c| c.as_small_int().is_some());

    if small_inputs {
        // Signed i128 accumulator: only the final nonzero slots touch
        // BigArena, drastically reducing allocations for dense products.
        // Large pair counts are split into Rayon row chunks with private
        // buffers and merged with overflow detection, matching the modular
        // array path. Coefficients are unpacked once so the inner pair loop
        // performs no `Coeff8` tag checks.
        let a_small: Vec<i64> = a
            .coeffs
            .iter()
            .map(|c| c.as_small_int().expect("small input"))
            .collect();
        let b_small: Vec<i64> = b
            .coeffs
            .iter()
            .map(|c| c.as_small_int().expect("small input"))
            .collect();
        let bytes_per_buffer = (d as u128) * core::mem::size_of::<i128>() as u128;
        let max_buffers = accumulator_count(bytes_per_buffer).max(1);
        let threads = zym_core::parallel::par_width().max(1);
        let pairs = (a.len() as u128) * (b.len() as u128);
        let work_chunks = ((pairs / 4_000_000) as usize).max(1);
        let chunks = threads
            .min(max_buffers)
            .min(a.len())
            .min(work_chunks)
            .max(1);
        let rows_per = a.len().div_ceil(chunks);

        let locals: Vec<Option<Vec<i128>>> = (0..chunks)
            .into_par_iter()
            .map(|chunk| {
                let start = chunk * rows_per;
                let end = ((chunk + 1) * rows_per).min(a.len());
                if start >= end {
                    return Some(Vec::new());
                }
                let mut dense = vec![0i128; d];
                for i in start..end {
                    let ca = a_small[i] as i128;
                    let base_off = a_off[i];
                    for j in 0..b.len() {
                        let idx = base_off + b_off[j];
                        match dense[idx].checked_add(ca * b_small[j] as i128) {
                            Some(v) => dense[idx] = v,
                            None => return None,
                        }
                    }
                }
                Some(dense)
            })
            .collect();

        if locals.iter().all(|chunk| chunk.is_some()) {
            let mut partials = locals
                .into_iter()
                .map(Option::unwrap)
                .filter(|v| v.len() == d);
            let mut dense = partials.next().unwrap_or_else(|| vec![0i128; d]);
            let rest: Vec<Vec<i128>> = partials.collect();
            let overflowed = AtomicBool::new(false);
            if !rest.is_empty() {
                let rest_ref: &[Vec<i128>] = &rest;
                dense.par_iter_mut().enumerate().for_each(|(idx, cell)| {
                    let mut v = *cell;
                    for other in rest_ref {
                        match v.checked_add(other[idx]) {
                            Some(sum) => v = sum,
                            None => {
                                overflowed.store(true, AtomicOrdering::Relaxed);
                                return;
                            }
                        }
                    }
                    *cell = v;
                });
            }
            if !overflowed.load(AtomicOrdering::Relaxed) {
                for (idx, &v) in dense.iter().enumerate() {
                    if v == 0 {
                        continue;
                    }
                    for k in 0..n {
                        vars[k] = (idx / strides[k]) as u64 % bounds[k];
                    }
                    let packed = ctx.pack(&vars);
                    out.push_term(&packed, Coeff8::from_i128(v, big));
                }
                out.normalize(arena);
                return out;
            }
        }
    }

    // General path: exact `Coeff8` accumulation (big inputs or i128 overflow).
    let mut dense = vec![Coeff8::ZERO; d];
    for i in 0..a.len() {
        for j in 0..b.len() {
            let idx = a_off[i] + b_off[j];
            let prod = a.coeffs[i].mul(b.coeffs[j], big);
            dense[idx] = dense[idx].add(prod, big);
        }
    }
    for (idx, &c) in dense.iter().enumerate() {
        if c.is_zero(big) {
            continue;
        }
        for k in 0..n {
            vars[k] = (idx / strides[k]) as u64 % bounds[k];
        }
        let packed = ctx.pack(&vars);
        out.push_term(&packed, c);
    }
    out.normalize(arena);
    out
}

/// Scatter-add multiplication modulo a word-sized prime.
///
/// Follows FLINT's `nmod_mpoly_mul_array`: every pair contributes an
/// **unreduced** 128-bit product to a dense accumulator and the modulus is
/// applied exactly once per output monomial. For the common `n < 2^32` case the
/// accumulator is a `u128`; otherwise a `Red3Acc` is used. The dense scatter is
/// split into Rayon row chunks, each with a private accumulator, and the
/// partial buffers are reduced in parallel.
pub fn mul_array_nmod(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    if a.is_empty() || b.is_empty() {
        return NmodMPoly::zero(&a.ctx, a.mod_ctx);
    }
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    mul_array_nmod_with_max(a, b, &amax, &bmax)
}

/// [`mul_array_nmod`] with the per-variable maxima already computed.
pub(crate) fn mul_array_nmod_with_max(
    a: &NmodMPoly,
    b: &NmodMPoly,
    amax: &[u64],
    bmax: &[u64],
) -> NmodMPoly {
    if a.is_empty() || b.is_empty() {
        return NmodMPoly::zero(&a.ctx, a.mod_ctx);
    }
    let ctx = a.ctx.clone();
    let m = a.mod_ctx;
    let req = required_product_bits(&ctx, a, b, amax, bmax);
    if req > ctx.bits {
        return mul_array_nmod_with_max(&a.repack(req), &b.repack(req), amax, bmax);
    }

    let n = ctx.nvars;
    if ctx.ord.has_degree_field() {
        if let Some(out) = mul_array_degree_sliced_nmod(a, b, amax, bmax) {
            return out;
        }
    }
    // The accumulator element size selects the effective volume cap: `u128`
    // for small moduli, 24-byte `Red3Acc` otherwise.
    let min_len = a.len().min(b.len()) as u128;
    let nm1 = (m.n - 1) as u128;
    let u128_safe = min_len
        .checked_mul(nm1)
        .and_then(|v| v.checked_mul(nm1))
        .map(|v| v < u128::MAX)
        .unwrap_or(false);
    let element_bytes = if u128_safe { U128_BYTES } else { RED3_BYTES };
    let max_volume = max_dense_volume(ctx.ord, element_bytes);
    let mut bounds = Vec::with_capacity(n);
    let mut strides = Vec::with_capacity(n);
    let mut volume: u128 = 1;
    for k in 0..n {
        let bound = (amax[k] as u128) + (bmax[k] as u128) + 1;
        bounds.push(bound as u64);
        strides.push(volume as usize);
        volume = match volume.checked_mul(bound) {
            Some(v) if v <= max_volume => v,
            _ => return super::johnson::mul_johnson_nmod(a, b),
        };
    }
    let d = volume as usize;

    let mut a_vars = vec![0u64; a.len() * n];
    let mut b_vars = vec![0u64; b.len() * n];
    let mut a_off = vec![0usize; a.len()];
    let mut b_off = vec![0usize; b.len()];
    for i in 0..a.len() {
        ctx.unpack(a.exps_of(i), &mut a_vars[i * n..(i + 1) * n]);
        let mut off = 0usize;
        for k in 0..n {
            off += a_vars[i * n + k] as usize * strides[k];
        }
        a_off[i] = off;
    }
    for j in 0..b.len() {
        ctx.unpack(b.exps_of(j), &mut b_vars[j * n..(j + 1) * n]);
        let mut off = 0usize;
        for k in 0..n {
            off += b_vars[j * n + k] as usize * strides[k];
        }
        b_off[j] = off;
    }

    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, 0);
    let mut vars = vec![0u64; n];

    // A given output monomial receives at most min(l_A, l_B) products, so this
    // bound is exactly what is needed for an overflow-free u128 accumulator.
    if u128_safe {
        let bytes_per_buffer = (d as u128) * core::mem::size_of::<u128>() as u128;
        let max_buffers = accumulator_count(bytes_per_buffer).max(1);
        let threads = zym_core::parallel::par_width().max(1);
        // Small dense volumes are dominated by buffer zeroing/reduction; only
        // split rows once there is enough pair work per chunk.
        let pairs = (a.len() as u128) * (b.len() as u128);
        let work_chunks = ((pairs / 4_000_000) as usize).max(1);
        let chunks = threads
            .min(max_buffers)
            .min(a.len())
            .min(work_chunks)
            .max(1);
        let rows_per = a.len().div_ceil(chunks);
        let bcoeff: Vec<u128> = b.coeffs.iter().map(|&c| c as u128).collect();

        let locals: Vec<Vec<u128>> = (0..chunks)
            .into_par_iter()
            .map(|chunk| {
                let start = chunk * rows_per;
                let end = ((chunk + 1) * rows_per).min(a.len());
                if start >= end {
                    return Vec::new();
                }
                let mut dense = vec![0u128; d];
                for i in start..end {
                    let ca = a.coeffs[i] as u128;
                    let base_off = a_off[i];
                    for j in 0..b.len() {
                        let idx = base_off + b_off[j];
                        dense[idx] += ca * bcoeff[j];
                    }
                }
                dense
            })
            .collect();

        let mut locals = locals.into_iter().filter(|v| v.len() == d);
        let mut dense = locals.next().unwrap_or_else(|| vec![0u128; d]);
        let rest: Vec<Vec<u128>> = locals.collect();
        if !rest.is_empty() {
            let rest_ref: &[Vec<u128>] = &rest;
            dense.par_iter_mut().enumerate().for_each(|(idx, cell)| {
                let mut v = *cell;
                for other in rest_ref {
                    v += other[idx];
                }
                *cell = v;
            });
        }

        let n128 = m.n as u128;
        for idx in 0..d {
            let v = dense[idx];
            if v == 0 {
                continue;
            }
            let c = (v % n128) as u64;
            if c == 0 {
                continue;
            }
            for k in 0..n {
                vars[k] = (idx / strides[k]) as u64 % bounds[k];
            }
            let packed = ctx.pack(&vars);
            out.push_term(&packed, c);
        }
    } else {
        // Large modulus: 192-bit unreduced accumulators.
        let mut dense = vec![Red3Acc::new(); d];
        for i in 0..a.len() {
            for j in 0..b.len() {
                let idx = a_off[i] + b_off[j];
                dense[idx].addmul(a.coeffs[i], b.coeffs[j]);
            }
        }
        for idx in 0..d {
            let c = m.reduce3(&dense[idx]);
            if c == 0 {
                continue;
            }
            for k in 0..n {
                vars[k] = (idx / strides[k]) as u64 % bounds[k];
            }
            let packed = ctx.pack(&vars);
            out.push_term(&packed, c);
        }
    }

    out.normalize();
    out
}

/// Naive pairwise reference multiplication (for tests and differential
/// verification).
///
/// The product can need a wider exponent field than either operand (a degree
/// > 127 in an 8-bit context sets the guard bit). Exactly like the production
/// `mul` router, this helper repacks both operands before multiplying so the
/// result is always a valid encoding for its context.
pub fn mul_naive(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    if a.is_empty() || b.is_empty() {
        return MPoly::zero(&a.ctx);
    }
    let ctx = a.ctx.clone();
    let amax = a.max_per_var();
    let bmax = b.max_per_var();
    let req = required_product_bits(&ctx, a, b, &amax, &bmax);
    if req > ctx.bits {
        return mul_naive(&a.repack(req), &b.repack(req), arena);
    }
    let big = arena.big_for(ctx.region);
    let mut out = MPoly::with_capacity(ctx.clone(), a.len() * b.len());
    for i in 0..a.len() {
        for j in 0..b.len() {
            let mut exp = vec![0u64; ctx.words_per_exp];
            crate::monomial::monomial_add_into(&ctx, a.exps_of(i), b.exps_of(j), &mut exp);
            let c = a.coeffs[i].mul(b.coeffs[j], big);
            if !c.is_zero(big) {
                out.push_term(&exp, c);
            }
        }
    }
    out.normalize(arena);
    out
}

/// Naive pairwise reference multiplication modulo a prime.
pub fn mul_naive_nmod(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    let ctx = a.ctx.clone();
    let m = a.mod_ctx;
    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, a.len() * b.len());
    for i in 0..a.len() {
        for j in 0..b.len() {
            let mut exp = vec![0u64; ctx.words_per_exp];
            crate::monomial::monomial_add_into(&ctx, a.exps_of(i), b.exps_of(j), &mut exp);
            let c = m.mul(a.coeffs[i], b.coeffs[j]);
            if c != 0 {
                out.push_term(&exp, c);
            }
        }
    }
    out.normalize();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::Ordering;
    use zym_core::{Arena, Coeff8, Nmod};

    struct Lcg(u64);

    impl Lcg {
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

    fn random_poly(ctx: &MPolyCtx, arena: &Arena, terms: usize, max_exp: u64, seed: u64) -> MPoly {
        let mut rng = Lcg(seed);
        let mut p = MPoly::with_capacity(ctx.clone(), terms);
        let mut vars = vec![0u64; ctx.nvars];
        let mut guard = 0usize;
        while p.len() < terms && guard < terms * 200 + 1000 {
            guard += 1;
            for v in vars.iter_mut() {
                *v = rng.below(max_exp + 1);
            }
            let exp = ctx.pack(&vars);
            // Keep exponents unique so the input is normalized.
            if p.exps
                .chunks_exact(ctx.words_per_exp)
                .any(|e| e == &exp[..])
            {
                continue;
            }
            let c = (rng.below(9) + 1) as i64;
            p.push_term(&exp, Coeff8::from_small_int(c).unwrap());
        }
        p.normalize(arena);
        p
    }

    fn same_poly(a: &MPoly, b: &MPoly, arena: &Arena) -> bool {
        a.bits == b.bits
            && a.exps == b.exps
            && a.coeffs
                .iter()
                .zip(b.coeffs.iter())
                .all(|(&x, &y)| x.content_eq(y, &arena.big_for(a.ctx.region)))
    }

    fn same_nmod(a: &NmodMPoly, b: &NmodMPoly) -> bool {
        a.bits == b.bits && a.exps == b.exps && a.coeffs == b.coeffs
    }

    #[test]
    fn degree_sliced_matches_johnson_for_2_to_5_variables() {
        let arena = Arena::new(8);
        let nmod = Nmod::new(998_244_353);
        for ord in [Ordering::DegLex, Ordering::DegRevLex] {
            for (nvars, max_exp, terms, seed) in [
                (2usize, 12u64, 100usize, 0x51u64),
                (3, 8, 140, 0x52),
                (4, 5, 160, 0x53),
                (5, 3, 120, 0x54),
            ] {
                let ctx = MPolyCtx::new(nvars, ord);
                let a = random_poly(&ctx, &arena, terms, max_exp, seed);
                let b = random_poly(&ctx, &arena, terms, max_exp, seed + 100);

                let amax = a.max_per_var();
                let bmax = b.max_per_var();
                assert!(
                    degree_slice_geometry(ord, nvars, &amax, &bmax, a.len(), b.len()).is_some(),
                    "ord={ord:?} nvars={nvars} must be slice-eligible"
                );
                let plan = DegreeSlicePlan::build(&a, &b, ord, nvars, &amax, &bmax)
                    .expect("plan must build");
                let sliced = degree_sliced_i128(&a, &b, &plan, &arena);
                let heap = crate::mul::johnson::mul_johnson(&a, &b, &arena);
                assert!(
                    same_poly(&sliced, &heap, &arena),
                    "exact sliced mismatch: ord={ord:?} nvars={nvars}"
                );

                let an = NmodMPoly::from_mpoly(&a, nmod, &arena).unwrap();
                let bn = NmodMPoly::from_mpoly(&b, nmod, &arena).unwrap();
                let plan = DegreeSlicePlan::build(&an, &bn, ord, nvars, &amax, &bmax)
                    .expect("nmod plan must build");
                let sliced = degree_sliced_nmod(&an, &bn, &plan);
                let heap = crate::mul::johnson::mul_johnson_nmod(&an, &bn);
                assert!(
                    same_nmod(&sliced, &heap),
                    "nmod sliced mismatch: ord={ord:?} nvars={nvars}"
                );
            }
        }
    }

    #[test]
    fn degree_sliced_products_are_sorted_and_complete() {
        let arena = Arena::new(8);
        let nmod = Nmod::new(1_000_000_007);
        for ord in [Ordering::DegLex, Ordering::DegRevLex] {
            let ctx = MPolyCtx::new(4, ord);
            let a = random_poly(&ctx, &arena, 300, 6, 0xA1);
            let b = random_poly(&ctx, &arena, 260, 6, 0xB2);
            let an = NmodMPoly::from_mpoly(&a, nmod, &arena).unwrap();
            let bn = NmodMPoly::from_mpoly(&b, nmod, &arena).unwrap();
            let got = mul_array_nmod(&an, &bn);
            let expected = crate::mul::johnson::mul_johnson_nmod(&an, &bn);
            assert!(same_nmod(&got, &expected), "ord={ord:?}");
            // Output is strictly descending in the monomial order.
            for i in 1..got.len() {
                assert!(
                    crate::monomial::monomial_cmp(&ctx, got.exps_of(i - 1), got.exps_of(i)).is_gt()
                );
            }
        }
    }

    #[test]
    fn degree_sliced_falls_back_when_inner_volume_is_too_large() {
        // 6 variables at degree 3 have an inner volume of 7^5 = 16,807 cells,
        // which is under the cap; push the per-variable bound past the cap by
        // using wide exponents while keeping the product small.
        let amax = vec![200u64; 6];
        let bmax = vec![200u64; 6];
        assert!(degree_slice_geometry(Ordering::DegRevLex, 6, &amax, &bmax, 2, 2).is_none());
        assert!(degree_slice_geometry(Ordering::Lex, 6, &amax, &bmax, 2, 2).is_none());
        assert!(degree_slice_geometry(Ordering::DegRevLex, 1, &[3], &[3], 2, 2).is_none());
    }
}
