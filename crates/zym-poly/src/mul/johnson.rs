//! Johnson's min-heap multiplication and its 4t-division threaded variant.
//!
//! The smaller operand seeds one heap lane per term; lanes advance their cursor
//! through the larger operand. Every `(i, j)` pair is enumerated exactly once,
//! so time is `O(l_A l_B log min(l_A, l_B))` and extra space is
//! `O(min(l_A, l_B))`. Coefficients are accumulated in a 3-word `Red3Acc`
//! (modular) or with `Coeff8` arithmetic (exact).

use std::cmp::Ordering as CmpOrdering;

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use smallvec::SmallVec;
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;
use zym_core::{Arena, Coeff8, Nmod, Red3Acc};

use crate::ctx::MPolyCtx;
use crate::mpoly::{MPoly, NmodMPoly};

const INLINE_WORDS: usize = 4;

/// Heap entry keyed by the *transformed* monomial `(exp_a + exp_b) ^ cmpmask`,
/// so comparison is a plain lexicographic comparison of the stored words and no
/// per-entry ordering context is needed.
#[derive(Clone)]
struct HeapEntry {
    tkey: SmallVec<[u64; INLINE_WORDS]>,
    i: u32,
    j: u32,
}

impl HeapEntry {
    #[inline]
    fn same_key(&self, other: &[u64]) -> bool {
        self.tkey.as_slice() == other
    }
}

impl PartialEq for HeapEntry {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == CmpOrdering::Equal
    }
}

impl Eq for HeapEntry {}

impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        for w in (0..self.tkey.len()).rev() {
            let x = self.tkey[w];
            let y = other.tkey[w];
            if x != y {
                return x.cmp(&y);
            }
        }
        CmpOrdering::Equal
    }
}

/// Four-ary max-heap over `HeapEntry`.
///
/// A shallower tree (two levels hold 21 lanes, four hold 341) and one cache
/// line per node reduce pointer chasing compared with the binary heap while
/// preserving exactly the same pop order.
struct Heap4 {
    data: Vec<HeapEntry>,
}

impl Heap4 {
    fn with_capacity(cap: usize) -> Self {
        Self {
            data: Vec::with_capacity(cap),
        }
    }

    #[inline]
    fn peek(&self) -> Option<&HeapEntry> {
        self.data.first()
    }

    fn push(&mut self, entry: HeapEntry) {
        self.data.push(entry);
        let mut i = self.data.len() - 1;
        while i > 0 {
            let parent = (i - 1) / 4;
            if self.data[parent].cmp(&self.data[i]) != CmpOrdering::Less {
                break;
            }
            self.data.swap(parent, i);
            i = parent;
        }
    }

    fn pop(&mut self) -> Option<HeapEntry> {
        let last = self.data.len().checked_sub(1)?;
        self.data.swap(0, last);
        let out = self.data.pop();
        let n = self.data.len();
        let mut i = 0usize;
        loop {
            let first = 4 * i + 1;
            if first >= n {
                break;
            }
            let last_child = (first + 3).min(n - 1);
            let mut best = first;
            for c in first + 1..=last_child {
                if self.data[c].cmp(&self.data[best]) == CmpOrdering::Greater {
                    best = c;
                }
            }
            if self.data[i].cmp(&self.data[best]) != CmpOrdering::Less {
                break;
            }
            self.data.swap(i, best);
            i = best;
        }
        out
    }
}

fn push_lane(heap: &mut Heap4, ctx: &MPolyCtx, a: &MPoly, b: &MPoly, i: usize, j: usize) {
    let mut tkey: SmallVec<[u64; INLINE_WORDS]> = SmallVec::new();
    tkey.resize(ctx.words_per_exp, 0);
    for w in 0..ctx.words_per_exp {
        tkey[w] = a.exps_of(i)[w].wrapping_add(b.exps_of(j)[w]) ^ ctx.cmpmask[w];
    }
    heap.push(HeapEntry {
        tkey,
        i: i as u32,
        j: j as u32,
    });
}

#[inline]
fn accumulate(
    e: &HeapEntry,
    small: &MPoly,
    large: &MPoly,
    iacc: &mut i128,
    small_only: &mut bool,
    sum: &mut Coeff8,
    big: &zym_core::BigArena,
) {
    let ca = small.coeffs[e.i as usize];
    let cb = large.coeffs[e.j as usize];
    if *small_only {
        if let (Some(a), Some(b)) = (ca.as_small_int(), cb.as_small_int()) {
            let prod = (a as i128) * (b as i128);
            if let Some(v) = iacc.checked_add(prod) {
                *iacc = v;
                return;
            }
        }
        // Leaving the i128 fast path (a non-inline coefficient appeared, or
        // the accumulated sum overflowed): flush what has been accumulated so
        // far before adding this product through the exact `Coeff8` path.
        *sum = sum.add(Coeff8::from_i128(*iacc, big), big);
        *small_only = false;
    }
    *sum = sum.add(ca.mul(cb, big), big);
}

/// Single-threaded Johnson heap multiplication with automatic bit-width
/// upgrading.
pub fn mul_johnson(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    if let Some((a, b)) = MPoly::align_contexts(a, b) {
        return mul_johnson(&a, &b, arena);
    }
    if a.is_empty() || b.is_empty() {
        return MPoly::zero(&a.ctx);
    }
    let ctx = a.ctx.clone();
    assert_eq!(a.ctx, b.ctx, "polynomial contexts must match");
    let req = ctx.required_bits_for_sums(&a.max_per_var_small(), &b.max_per_var_small());
    if req > ctx.bits {
        return mul_johnson(&a.repack(req), &b.repack(req), arena);
    }
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    johnson_rows(small, large, 0, small.len(), arena)
}

fn johnson_rows(
    small: &MPoly,
    large: &MPoly,
    row_start: usize,
    row_end: usize,
    arena: &Arena,
) -> MPoly {
    let ctx = &small.ctx;
    let big = arena.big_for(ctx.region);
    let cap = ((row_end - row_start).saturating_mul(large.len())).min(1 << 20);
    let mut out = MPoly::with_capacity(ctx.clone(), cap);
    if row_start >= row_end || large.is_empty() {
        return out;
    }
    let mut heap: Heap4 = Heap4::with_capacity(row_end - row_start);
    for i in row_start..row_end {
        push_lane(&mut heap, ctx, small, large, i, 0);
    }

    while let Some(first) = heap.pop() {
        let tkey = first.tkey.clone();
        let mut iacc: i128 = 0;
        let mut small_only = true;
        let mut sum = Coeff8::ZERO;

        let mut e = first;
        loop {
            accumulate(&e, small, large, &mut iacc, &mut small_only, &mut sum, big);
            let j = e.j as usize + 1;
            if j < large.len() {
                push_lane(&mut heap, ctx, small, large, e.i as usize, j);
            }
            match heap.peek() {
                Some(top) if top.same_key(&tkey) => e = heap.pop().unwrap(),
                _ => break,
            }
        }

        let total = if small_only {
            Coeff8::from_i128(iacc, big)
        } else {
            sum
        };
        if !total.is_zero(big) {
            let mut raw: SmallVec<[u64; INLINE_WORDS]> = tkey.clone();
            for w in 0..ctx.words_per_exp {
                raw[w] ^= ctx.cmpmask[w];
            }
            out.push_term(&raw, total);
        }
    }
    out
}

/// 4t-division threaded Johnson multiplication.
///
/// Divisions partition the *output monomials* into `4t` rank bands whose
/// boundaries follow FLINT's `((d + 1) / 4t)^2 * l_A * l_B` targets, estimated
/// from deterministic uniform samples of the pair grid. Within a division each
/// row of `A` only scans the contiguous column range whose output monomials
/// fall in that band, so divisions produce disjoint, globally ordered outputs:
/// concatenation needs no merge and duplicate monomials cannot inflate the
/// intermediate results.
pub fn mul_johnson_threaded(a: &MPoly, b: &MPoly, arena: &Arena) -> MPoly {
    if let Some((a, b)) = MPoly::align_contexts(a, b) {
        return mul_johnson_threaded(&a, &b, arena);
    }
    if a.is_empty() || b.is_empty() {
        return MPoly::zero(&a.ctx);
    }
    let ctx = a.ctx.clone();
    let req = ctx.required_bits_for_sums(&a.max_per_var_small(), &b.max_per_var_small());
    if req > ctx.bits {
        return mul_johnson_threaded(&a.repack(req), &b.repack(req), arena);
    }
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if small.len().min(large.len()) < 512 {
        return johnson_rows(small, large, 0, small.len(), arena);
    }

    // FLINT caps the thread count at min(l_A, l_B) / 512; below that the
    // staircase overhead outweighs parallelism.
    let threads = zym_core::parallel::par_width()
        .min(small.len().min(large.len()) / 512)
        .max(1);
    let ndivs = (4 * threads).min(small.len()).max(1);
    let thresholds = rank_thresholds(&small.ctx, small, large, ndivs);

    let parts: Vec<MPoly> = (0..ndivs)
        .into_par_iter()
        .map(|d| {
            let (hi, lo) = band_bounds(&thresholds, d, ndivs);
            johnson_band(small, large, hi, lo, arena)
        })
        .collect();

    let total: usize = parts.iter().map(|p| p.len()).sum();
    let mut out = MPoly::with_capacity(ctx, total);
    for p in parts.iter() {
        for i in 0..p.len() {
            out.push_term(p.exps_of(i), p.coeffs[i]);
        }
    }
    debug_assert!(is_strictly_descending(&out));
    out
}

fn band_bounds<'t>(
    thresholds: &'t [Vec<u64>],
    d: usize,
    ndivs: usize,
) -> (Option<&'t [u64]>, Option<&'t [u64]>) {
    let hi = if d == 0 {
        None
    } else {
        Some(thresholds[d - 1].as_slice())
    };
    let lo = if d + 1 == ndivs {
        None
    } else {
        Some(thresholds[d].as_slice())
    };
    (hi, lo)
}

/// Threshold monomials `t_d = a[row_d] + b[0]` for divisions `1..ndivs`.
fn rank_thresholds(ctx: &MPolyCtx, small: &MPoly, large: &MPoly, ndivs: usize) -> Vec<Vec<u64>> {
    let mut out = Vec::with_capacity(ndivs.saturating_sub(1));
    if ndivs <= 1 {
        return out;
    }
    for d in 1..ndivs {
        let frac = d as f64 / ndivs as f64;
        let row = ((frac * frac) * small.len() as f64).round() as usize;
        let row = row.min(small.len() - 1);
        let mut t = vec![0u64; ctx.words_per_exp];
        for w in 0..ctx.words_per_exp {
            t[w] = small.exps_of(row)[w].wrapping_add(large.exps_of(0)[w]);
        }
        out.push(t);
    }
    out
}

fn is_strictly_descending(p: &MPoly) -> bool {
    for i in 1..p.len() {
        if !crate::monomial::monomial_cmp(&p.ctx, p.exps_of(i - 1), p.exps_of(i)).is_gt() {
            return false;
        }
    }
    true
}

/// Runs Johnson's heap over the pairs whose output monomials lie in
/// `[lo, hi)` (either bound may be absent).
fn johnson_band(
    small: &MPoly,
    large: &MPoly,
    hi: Option<&[u64]>,
    lo: Option<&[u64]>,
    arena: &Arena,
) -> MPoly {
    let ctx = &small.ctx;
    let big = arena.big_for(ctx.region);
    let mut out = MPoly::with_capacity(ctx.clone(), 0);
    let mut heap: Heap4 = Heap4::with_capacity(small.len());
    let mut ends = vec![0u32; small.len()];
    let mut buf: SmallVec<[u64; INLINE_WORDS]> = SmallVec::new();

    // Both boundaries move monotonically to the right as rows descend, so a
    // single sweep (a staircase) computes every row's column range in
    // O(l_A + l_B) instead of O(l_A log l_B).
    // key(i, j) = a_i + b_j descends with j and with i. The first column whose
    // key falls below a threshold therefore moves left as rows descend, so both
    // staircase pointers sweep left exactly once.
    let mut j_start = large.len();
    let mut j_end = large.len();
    buf.resize(ctx.words_per_exp, 0);
    for i in 0..small.len() {
        let a = small.exps_of(i);
        match hi {
            None => j_start = 0,
            Some(t) => {
                while j_start > 0 {
                    for w in 0..ctx.words_per_exp {
                        buf[w] = a[w].wrapping_add(large.exps_of(j_start - 1)[w]);
                    }
                    if crate::monomial::monomial_cmp(ctx, &buf, t) != CmpOrdering::Less {
                        break;
                    }
                    j_start -= 1;
                }
            }
        }
        match lo {
            None => j_end = large.len(),
            Some(t) => {
                while j_end > 0 {
                    for w in 0..ctx.words_per_exp {
                        buf[w] = a[w].wrapping_add(large.exps_of(j_end - 1)[w]);
                    }
                    if crate::monomial::monomial_cmp(ctx, &buf, t) != CmpOrdering::Less {
                        break;
                    }
                    j_end -= 1;
                }
            }
        }
        let end = j_end.min(large.len());
        ends[i] = end as u32;
        if j_start < end {
            push_lane(&mut heap, ctx, small, large, i, j_start);
        }
    }

    while let Some(first) = heap.pop() {
        let tkey = first.tkey.clone();
        let mut iacc: i128 = 0;
        let mut small_only = true;
        let mut sum = Coeff8::ZERO;

        let mut e = first;
        loop {
            accumulate(&e, small, large, &mut iacc, &mut small_only, &mut sum, big);
            let j = e.j as usize + 1;
            if j < ends[e.i as usize] as usize {
                push_lane(&mut heap, ctx, small, large, e.i as usize, j);
            }
            match heap.peek() {
                Some(top) if top.same_key(&tkey) => e = heap.pop().unwrap(),
                _ => break,
            }
        }

        let total = if small_only {
            Coeff8::from_i128(iacc, big)
        } else {
            sum
        };
        if !total.is_zero(big) {
            let mut raw: SmallVec<[u64; INLINE_WORDS]> = tkey.clone();
            for w in 0..ctx.words_per_exp {
                raw[w] ^= ctx.cmpmask[w];
            }
            out.push_term(&raw, total);
        }
    }
    out
}

// ----------------------------------------------------------------------
// Modular (Nmod) variants
// ----------------------------------------------------------------------

pub fn mul_johnson_nmod(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    debug_assert!(
        is_strictly_descending_nmod(a) && is_strictly_descending_nmod(b),
        "mul_johnson_nmod requires terms in descending monomial order; call normalize() first"
    );
    if a.is_empty() || b.is_empty() {
        return NmodMPoly::zero(&a.ctx, a.mod_ctx);
    }
    let ctx = a.ctx.clone();
    let m = a.mod_ctx;
    let req = ctx.required_bits_for_sums(&a.max_per_var_small(), &b.max_per_var_small());
    if req > ctx.bits {
        return mul_johnson_nmod(&a.repack(req), &b.repack(req));
    }
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    johnson_rows_nmod(small, large, 0, small.len(), m)
}

fn johnson_rows_nmod(
    small: &NmodMPoly,
    large: &NmodMPoly,
    row_start: usize,
    row_end: usize,
    m: Nmod,
) -> NmodMPoly {
    let ctx = &small.ctx;
    let cap = ((row_end - row_start).saturating_mul(large.len())).min(1 << 20);
    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, cap);
    if row_start >= row_end || large.is_empty() {
        return out;
    }
    let mut heap: Heap4 = Heap4::with_capacity(row_end - row_start);
    for i in row_start..row_end {
        push_lane_nmod(&mut heap, ctx, small, large, i, 0);
    }

    while let Some(first) = heap.pop() {
        let tkey = first.tkey.clone();
        let mut acc = Red3Acc::new();
        let mut e = first;
        loop {
            acc.addmul(small.coeffs[e.i as usize], large.coeffs[e.j as usize]);
            let j = e.j as usize + 1;
            if j < large.len() {
                push_lane_nmod(&mut heap, ctx, small, large, e.i as usize, j);
            }
            match heap.peek() {
                Some(top) if top.same_key(&tkey) => e = heap.pop().unwrap(),
                _ => break,
            }
        }
        let sum = m.reduce3(&acc);
        if sum != 0 {
            let mut raw: SmallVec<[u64; INLINE_WORDS]> = tkey.clone();
            for w in 0..ctx.words_per_exp {
                raw[w] ^= ctx.cmpmask[w];
            }
            out.push_term(&raw, sum);
        }
    }
    out
}

fn push_lane_nmod(
    heap: &mut Heap4,
    ctx: &MPolyCtx,
    a: &NmodMPoly,
    b: &NmodMPoly,
    i: usize,
    j: usize,
) {
    let mut tkey: SmallVec<[u64; INLINE_WORDS]> = SmallVec::new();
    tkey.resize(ctx.words_per_exp, 0);
    for w in 0..ctx.words_per_exp {
        tkey[w] = a.exps_of(i)[w].wrapping_add(b.exps_of(j)[w]) ^ ctx.cmpmask[w];
    }
    heap.push(HeapEntry {
        tkey,
        i: i as u32,
        j: j as u32,
    });
}

pub fn mul_johnson_threaded_nmod(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    if a.is_empty() || b.is_empty() {
        return NmodMPoly::zero(&a.ctx, a.mod_ctx);
    }
    let ctx = a.ctx.clone();
    let m = a.mod_ctx;
    let req = ctx.required_bits_for_sums(&a.max_per_var_small(), &b.max_per_var_small());
    if req > ctx.bits {
        return mul_johnson_threaded_nmod(&a.repack(req), &b.repack(req));
    }
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if small.len().min(large.len()) < 512 {
        return johnson_rows_nmod(small, large, 0, small.len(), m);
    }

    let threads = zym_core::parallel::par_width()
        .min(small.len().min(large.len()) / 512)
        .max(1);
    let ndivs = (4 * threads).min(small.len()).max(1);
    let thresholds = rank_thresholds_nmod(&small.ctx, small, large, ndivs);

    let parts: Vec<NmodMPoly> = (0..ndivs)
        .into_par_iter()
        .map(|d| {
            let (hi, lo) = band_bounds_nmod(&thresholds, d, ndivs);
            johnson_band_nmod(small, large, hi, lo, m)
        })
        .collect();

    let total: usize = parts.iter().map(|p| p.len()).sum();
    let mut out = NmodMPoly::with_capacity(ctx, m, total);
    for p in parts.iter() {
        for i in 0..p.len() {
            out.push_term(p.exps_of(i), p.coeffs[i]);
        }
    }
    debug_assert!(is_strictly_descending_nmod(&out));
    out
}

fn band_bounds_nmod<'t>(
    thresholds: &'t [Vec<u64>],
    d: usize,
    ndivs: usize,
) -> (Option<&'t [u64]>, Option<&'t [u64]>) {
    let hi = if d == 0 {
        None
    } else {
        Some(thresholds[d - 1].as_slice())
    };
    let lo = if d + 1 == ndivs {
        None
    } else {
        Some(thresholds[d].as_slice())
    };
    (hi, lo)
}

fn rank_thresholds_nmod(
    ctx: &MPolyCtx,
    small: &NmodMPoly,
    large: &NmodMPoly,
    ndivs: usize,
) -> Vec<Vec<u64>> {
    let mut out = Vec::with_capacity(ndivs.saturating_sub(1));
    if ndivs <= 1 {
        return out;
    }
    for d in 1..ndivs {
        let frac = d as f64 / ndivs as f64;
        let row = ((frac * frac) * small.len() as f64).round() as usize;
        let row = row.min(small.len() - 1);
        let mut t = vec![0u64; ctx.words_per_exp];
        for w in 0..ctx.words_per_exp {
            t[w] = small.exps_of(row)[w].wrapping_add(large.exps_of(0)[w]);
        }
        out.push(t);
    }
    out
}

pub(crate) fn is_strictly_descending_nmod(p: &NmodMPoly) -> bool {
    for i in 1..p.len() {
        if !crate::monomial::monomial_cmp(&p.ctx, p.exps_of(i - 1), p.exps_of(i)).is_gt() {
            return false;
        }
    }
    true
}

fn johnson_band_nmod(
    small: &NmodMPoly,
    large: &NmodMPoly,
    hi: Option<&[u64]>,
    lo: Option<&[u64]>,
    m: Nmod,
) -> NmodMPoly {
    let ctx = &small.ctx;
    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, 0);
    let mut heap: Heap4 = Heap4::with_capacity(small.len());
    let mut ends = vec![0u32; small.len()];
    let mut buf: SmallVec<[u64; INLINE_WORDS]> = SmallVec::new();

    let mut j_start = large.len();
    let mut j_end = large.len();
    buf.resize(ctx.words_per_exp, 0);
    for i in 0..small.len() {
        let a = small.exps_of(i);
        match hi {
            None => j_start = 0,
            Some(t) => {
                while j_start > 0 {
                    for w in 0..ctx.words_per_exp {
                        buf[w] = a[w].wrapping_add(large.exps_of(j_start - 1)[w]);
                    }
                    if crate::monomial::monomial_cmp(ctx, &buf, t) != CmpOrdering::Less {
                        break;
                    }
                    j_start -= 1;
                }
            }
        }
        match lo {
            None => j_end = large.len(),
            Some(t) => {
                while j_end > 0 {
                    for w in 0..ctx.words_per_exp {
                        buf[w] = a[w].wrapping_add(large.exps_of(j_end - 1)[w]);
                    }
                    if crate::monomial::monomial_cmp(ctx, &buf, t) != CmpOrdering::Less {
                        break;
                    }
                    j_end -= 1;
                }
            }
        }
        let end = j_end.min(large.len());
        ends[i] = end as u32;
        if j_start < end {
            push_lane_nmod(&mut heap, ctx, small, large, i, j_start);
        }
    }

    while let Some(first) = heap.pop() {
        let tkey = first.tkey.clone();
        let mut acc = Red3Acc::new();
        let mut e = first;
        loop {
            acc.addmul(small.coeffs[e.i as usize], large.coeffs[e.j as usize]);
            let j = e.j as usize + 1;
            if j < ends[e.i as usize] as usize {
                push_lane_nmod(&mut heap, ctx, small, large, e.i as usize, j);
            }
            match heap.peek() {
                Some(top) if top.same_key(&tkey) => e = heap.pop().unwrap(),
                _ => break,
            }
        }
        let sum = m.reduce3(&acc);
        if sum != 0 {
            let mut raw: SmallVec<[u64; INLINE_WORDS]> = tkey.clone();
            for w in 0..ctx.words_per_exp {
                raw[w] ^= ctx.cmpmask[w];
            }
            out.push_term(&raw, sum);
        }
    }
    out
}
