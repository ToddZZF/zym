//! Lockstep Montgomery replay of [`SparseLuPlan`] across frequency points.
//!
//! Every evaluation point of a modular MNA solve uses the exact same static
//! elimination schedule. This module batches `W = 8` (AVX2) or `W = 16`
//! (AVX-512) points into 32-bit Montgomery residues held in 64-bit lanes, so
//! each `vpmuludq` multiplies independent frequency points. Pivot inverses are
//! batched: one scalar `mod_inv` per pivot row produces all `W` lane inverses,
//! and a zero prefix product pinpoints the exact failing frequency index so the
//! Batch C1 prime-retry / Taylor-shift recovery is preserved unchanged.
//!
//! The scalar path in `mna_solver.rs` remains the reference (and is used for
//! short FFT lengths, non-x86 targets, and any detected singularity).

#![cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]

use std::sync::atomic::{AtomicU8, Ordering};

#[cfg(target_arch = "x86_64")]
use zym_core::Nmod;

use crate::sparse::etree::SparseLuPlan;

/// Diagnostic backend selection for the modular MNA replay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModMnaSimdMode {
    #[default]
    Auto,
    Off,
    Avx2,
    Avx512,
}

impl ModMnaSimdMode {
    /// Number of frequency points solved per SIMD block.
    pub fn width(self) -> usize {
        match self {
            Self::Avx2 => 8,
            Self::Avx512 => 16,
            _ => 1,
        }
    }
}

static MODE_OVERRIDE: AtomicU8 = AtomicU8::new(0);

/// Diagnostic process-wide override used by the parity tests / A-B harnesses.
///
/// `None` restores the environment-driven selection. This is intentionally a
/// single atomic so tests can pin one backend at a time without touching the
/// environment of other threads.
pub fn set_mod_mna_simd_mode(mode: Option<ModMnaSimdMode>) {
    let value = match mode {
        None | Some(ModMnaSimdMode::Auto) => 0,
        Some(ModMnaSimdMode::Off) => 1,
        Some(ModMnaSimdMode::Avx2) => 2,
        Some(ModMnaSimdMode::Avx512) => 3,
    };
    MODE_OVERRIDE.store(value, Ordering::Relaxed);
}

fn override_mode() -> Option<ModMnaSimdMode> {
    match MODE_OVERRIDE.load(Ordering::Relaxed) {
        1 => Some(ModMnaSimdMode::Off),
        2 => Some(ModMnaSimdMode::Avx2),
        3 => Some(ModMnaSimdMode::Avx512),
        _ => None,
    }
}

/// Resolves the runtime backend (`ZYM_MOD_MNA_SIMD=off|avx2|avx512|auto`).
pub fn mod_mna_simd_mode() -> ModMnaSimdMode {
    if let Some(mode) = override_mode() {
        return mode;
    }
    match std::env::var("ZYM_MOD_MNA_SIMD").as_deref() {
        Ok("off") | Ok("0") => ModMnaSimdMode::Off,
        Ok("avx2") => ModMnaSimdMode::Avx2,
        Ok("avx512") | Ok("avx-512") => ModMnaSimdMode::Avx512,
        _ => ModMnaSimdMode::Auto,
    }
}

fn resolve(mode: ModMnaSimdMode) -> Option<usize> {
    match mode {
        ModMnaSimdMode::Off => None,
        ModMnaSimdMode::Avx2 => {
            #[cfg(target_arch = "x86_64")]
            {
                if std::arch::is_x86_feature_detected!("avx2") {
                    return Some(8);
                }
            }
            None
        }
        ModMnaSimdMode::Avx512 => {
            #[cfg(target_arch = "x86_64")]
            {
                if std::arch::is_x86_feature_detected!("avx512f") {
                    return Some(16);
                }
            }
            None
        }
        ModMnaSimdMode::Auto => {
            #[cfg(target_arch = "x86_64")]
            {
                if std::arch::is_x86_feature_detected!("avx512f") {
                    return Some(16);
                }
                if std::arch::is_x86_feature_detected!("avx2") {
                    return Some(8);
                }
            }
            None
        }
    }
}

/// The subset of a compiled plan the modular replay needs.
pub(crate) struct ModSched<'a> {
    pub n: usize,
    pub n_slots: usize,
    pub pivot_slots: &'a [usize],
    pub pivot_ops: &'a [std::ops::Range<usize>],
    pub ops: &'a [crate::sparse::etree::SparseElimOp],
    pub src_slots: &'a [usize],
    pub dst_slots: &'a [usize],
    pub u_rows: &'a [Vec<(usize, usize)>],
    pub row_perm: &'a [usize],
    pub col_perm: &'a [usize],
    pub odd_permutation: bool,
    pub input_map: &'a [(usize, usize, usize)],
}

impl<'a> ModSched<'a> {
    pub(crate) fn new(plan: &'a SparseLuPlan) -> Self {
        Self {
            n: plan.n,
            n_slots: plan.n_slots,
            pivot_slots: &plan.pivot_slots,
            pivot_ops: &plan.pivot_ops,
            ops: &plan.ops,
            src_slots: &plan.src_slots,
            dst_slots: &plan.dst_slots,
            u_rows: &plan.u_rows,
            row_perm: &plan.row_perm,
            col_perm: &plan.col_perm,
            odd_permutation: plan.odd_permutation,
            input_map: &plan.input_map,
        }
    }
}

/// Reusable Montgomery scratch (sized for 16 lanes; kernels use their W prefix).
#[derive(Clone, Debug, Default)]
pub(crate) struct ModScratch {
    vals: Vec<u64>,
    rhs: Vec<u64>,
    x: Vec<u64>,
    inv: Vec<u64>,
    xout: Vec<u64>,
    last_dets: [u64; 16],
}

impl ModScratch {
    pub(crate) fn new(n_slots: usize, n: usize) -> Self {
        Self {
            vals: vec![0; n_slots * 16],
            rhs: vec![0; n * 16],
            x: vec![0; n * 16],
            inv: vec![0; n * 16],
            xout: vec![0; 16 * n],
            last_dets: [0; 16],
        }
    }

    fn ensure(&mut self, n_slots: usize, n: usize) {
        if self.vals.len() < n_slots * 16 {
            self.vals.resize(n_slots * 16, 0);
        }
        if self.rhs.len() < n * 16 {
            self.rhs.resize(n * 16, 0);
        }
        if self.x.len() < n * 16 {
            self.x.resize(n * 16, 0);
        }
        if self.inv.len() < n * 16 {
            self.inv.resize(n * 16, 0);
        }
        if self.xout.len() < 16 * n {
            self.xout.resize(16 * n, 0);
        }
    }
}

#[inline]
pub(crate) fn mont_mul_scalar(a: u64, b: u64, p: u64, pprime: u32) -> u64 {
    let t = a * b;
    let m = (t as u32).wrapping_mul(pprime) as u64;
    let u = (t + m * p) >> 32;
    if u >= p {
        u - p
    } else {
        u
    }
}

#[inline]
fn mul_mod(a: u64, b: u64, p: u64) -> u64 {
    ((a as u128 * b as u128) % p as u128) as u64
}

#[inline]
fn horner(coeffs: &[u64], x: u64, p: u64) -> u64 {
    let mut acc = 0u64;
    for &c in coeffs.iter().rev() {
        acc = mul_mod(acc, x, p);
        acc += c;
        if acc >= p {
            acc -= p;
        }
    }
    acc
}

/// Precomputed Montgomery constants for one 30-bit prime.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MontParams {
    pub p: u64,
    pub pprime: u32,
    pub r: u64,
    pub r2: u64,
}

impl MontParams {
    pub(crate) fn new(p: u64) -> Self {
        debug_assert!(p < (1u64 << 32) && p & 1 == 1);
        let r = (1u64 << 32) % p;
        let r2 = mul_mod(r, r, p);
        let mut inv = p as u32;
        for _ in 0..5 {
            inv = inv.wrapping_mul(2u32.wrapping_sub((p as u32).wrapping_mul(inv)));
        }
        Self {
            p,
            pprime: inv.wrapping_neg(),
            r,
            r2,
        }
    }
}

/// Batched normal-domain solutions (point-major) and determinants.
#[derive(Clone, Debug)]
pub(crate) struct PointSolutions {
    pub x: Vec<u64>,
    pub det: Vec<u64>,
}

/// Solves `points` in lockstep. Returns the exact failing point index when a
/// static pivot vanishes at any point.
#[allow(clippy::too_many_arguments)]
pub(crate) fn solve_points(
    plan: &SparseLuPlan,
    mode: ModMnaSimdMode,
    y_dense: &[Vec<u64>],
    j_dense: &[Vec<u64>],
    entry_poly: &[u32],
    points: &[u64],
    p: u64,
    parallel: bool,
) -> Option<Result<PointSolutions, usize>> {
    #[cfg(target_arch = "wasm32")]
    let _ = parallel;
    let width = resolve(mode)?;
    if points.len() < width {
        return None;
    }
    let params = MontParams::new(p);
    let sched = ModSched::new(plan);
    let n = plan.n;
    let n_slots = plan.n_slots;
    let blocks = points.len() / width;
    let kernel = if width == 16 {
        Kernel::Avx512
    } else {
        Kernel::Avx2
    };

    let run_block = |block: usize, scratch: &mut ModScratch| -> Result<(usize, usize), usize> {
        scratch.ensure(n_slots, n);
        let start = block * width;
        let pts = &points[start..start + width];
        let res = unsafe {
            solve_block(
                kernel, &sched, y_dense, j_dense, entry_poly, pts, &params, scratch,
            )
        };
        match res {
            Ok(()) => Ok((width, start)),
            Err(lane) => Err(start + lane),
        }
    };

    let mut x_all = vec![0u64; points.len() * n];
    let mut det_all = vec![0u64; points.len()];
    #[cfg(not(target_arch = "wasm32"))]
    if parallel {
        use rayon::prelude::*;
        let seed = ModScratch::new(n_slots, n);
        // SAFETY: block `b` writes only `[b*width, (b+1)*width)` in both
        // buffers; the vectors are preallocated and never reallocated during
        // the scoped parallel section.
        let x_addr = x_all.as_mut_ptr() as usize;
        let det_addr = det_all.as_mut_ptr() as usize;
        let results: Vec<Result<(), usize>> = (0..blocks)
            .into_par_iter()
            .map_init(
                || seed.clone(),
                |scratch, block| match run_block(block, scratch) {
                    Ok((width, start)) => {
                        unsafe {
                            std::ptr::copy_nonoverlapping(
                                scratch.xout.as_ptr(),
                                (x_addr as *mut u64).add(start * n),
                                width * n,
                            );
                            std::ptr::copy_nonoverlapping(
                                scratch.last_dets.as_ptr(),
                                (det_addr as *mut u64).add(start),
                                width,
                            );
                        }
                        Ok(())
                    }
                    Err(point) => Err(point),
                },
            )
            .collect();
        for result in results {
            if let Err(point) = result {
                return Some(Err(point));
            }
        }
    } else {
        let mut scratch = ModScratch::new(n_slots, n);
        for block in 0..blocks {
            match run_block(block, &mut scratch) {
                Ok((width, start)) => {
                    x_all[start * n..(start + width) * n]
                        .copy_from_slice(&scratch.xout[..width * n]);
                    det_all[start..start + width].copy_from_slice(&scratch.last_dets[..width]);
                }
                Err(point) => return Some(Err(point)),
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let mut scratch = ModScratch::new(n_slots, n);
        for block in 0..blocks {
            match run_block(block, &mut scratch) {
                Ok((width, start)) => {
                    x_all[start * n..(start + width) * n]
                        .copy_from_slice(&scratch.xout[..width * n]);
                    det_all[start..start + width].copy_from_slice(&scratch.last_dets[..width]);
                }
                Err(point) => return Some(Err(point)),
            }
        }
    }

    // Scalar tail points.
    if blocks * width < points.len() {
        let mut scratch = crate::sparse::etree::SparseSolveScratch::new(n);
        let mut dense = vec![0u64; n * n];
        let mut rhs = vec![0u64; n];
        for (idx, &s) in points.iter().enumerate().skip(blocks * width) {
            dense.fill(0);
            for k in 0..entry_poly.len() {
                let (r, c, _) = plan.input_map[k];
                dense[r * n + c] = horner(&y_dense[entry_poly[k] as usize], s, p);
            }
            for i in 0..n {
                rhs[i] = horner(&j_dense[i], s, p);
            }
            if plan
                .solve_mod_into(|r, c| dense[r * n + c], &rhs, p, &mut scratch)
                .is_none()
            {
                return Some(Err(idx));
            }
            x_all[idx * n..(idx + 1) * n].copy_from_slice(&scratch.x);
            det_all[idx] = scratch.det;
        }
    }
    Some(Ok(PointSolutions {
        x: x_all,
        det: det_all,
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kernel {
    Avx2,
    Avx512,
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::*;
    use std::arch::x86_64::*;

    trait MontOps: Copy {
        const W: usize;
        const LANES: usize;
        type V: Copy;

        unsafe fn loadu(p: *const u64) -> Self::V;
        unsafe fn storeu(p: *mut u64, v: Self::V);
        unsafe fn splat(x: u64) -> Self::V;
        unsafe fn sub_mod(a: Self::V, b: Self::V, p: Self::V) -> Self::V;
        unsafe fn mont_mul(
            a: Self::V,
            b: Self::V,
            p: Self::V,
            pp: Self::V,
            mask: Self::V,
        ) -> Self::V;
    }

    #[derive(Clone, Copy)]
    struct Avx2;
    impl MontOps for Avx2 {
        const W: usize = 8;
        const LANES: usize = 4;
        type V = __m256i;

        #[target_feature(enable = "avx2")]
        unsafe fn loadu(p: *const u64) -> Self::V {
            _mm256_loadu_si256(p as *const __m256i)
        }
        #[target_feature(enable = "avx2")]
        unsafe fn storeu(p: *mut u64, v: Self::V) {
            _mm256_storeu_si256(p as *mut __m256i, v)
        }
        #[target_feature(enable = "avx2")]
        unsafe fn splat(x: u64) -> Self::V {
            _mm256_set1_epi64x(x as i64)
        }
        #[target_feature(enable = "avx2")]
        unsafe fn sub_mod(a: Self::V, b: Self::V, p: Self::V) -> Self::V {
            let v = _mm256_sub_epi64(a, b);
            let mask = _mm256_cmpgt_epi64(_mm256_setzero_si256(), v);
            _mm256_add_epi64(v, _mm256_and_si256(mask, p))
        }
        #[target_feature(enable = "avx2")]
        unsafe fn mont_mul(
            a: Self::V,
            b: Self::V,
            p: Self::V,
            pp: Self::V,
            mask: Self::V,
        ) -> Self::V {
            let t = _mm256_mul_epu32(a, b);
            let m = _mm256_and_si256(_mm256_mul_epu32(t, pp), mask);
            let u = _mm256_srli_epi64(_mm256_add_epi64(t, _mm256_mul_epu32(m, p)), 32);
            let v = _mm256_sub_epi64(u, p);
            let under = _mm256_cmpgt_epi64(_mm256_setzero_si256(), v);
            _mm256_add_epi64(v, _mm256_and_si256(under, p))
        }
    }

    #[derive(Clone, Copy)]
    struct Avx512;
    impl MontOps for Avx512 {
        const W: usize = 16;
        const LANES: usize = 8;
        type V = __m512i;

        #[target_feature(enable = "avx512f")]
        unsafe fn loadu(p: *const u64) -> Self::V {
            _mm512_loadu_si512(p as *const i32 as *const __m512i)
        }
        #[target_feature(enable = "avx512f")]
        unsafe fn storeu(p: *mut u64, v: Self::V) {
            _mm512_storeu_si512(p as *mut i32 as *mut __m512i, v)
        }
        #[target_feature(enable = "avx512f")]
        unsafe fn splat(x: u64) -> Self::V {
            _mm512_set1_epi64(x as i64)
        }
        #[target_feature(enable = "avx512f")]
        unsafe fn sub_mod(a: Self::V, b: Self::V, p: Self::V) -> Self::V {
            let v = _mm512_sub_epi64(a, b);
            let mask = _mm512_cmpgt_epi64_mask(_mm512_setzero_si512(), v);
            _mm512_mask_add_epi64(v, mask, v, p)
        }
        #[target_feature(enable = "avx512f")]
        unsafe fn mont_mul(
            a: Self::V,
            b: Self::V,
            p: Self::V,
            pp: Self::V,
            mask: Self::V,
        ) -> Self::V {
            let t = _mm512_mul_epu32(a, b);
            let m = _mm512_and_si512(_mm512_mul_epu32(t, pp), mask);
            let u = _mm512_srli_epi64(_mm512_add_epi64(t, _mm512_mul_epu32(m, p)), 32);
            let v = _mm512_sub_epi64(u, p);
            let under = _mm512_cmpgt_epi64_mask(_mm512_setzero_si512(), v);
            _mm512_mask_add_epi64(v, under, v, p)
        }
    }

    macro_rules! mont2 {
        ($k:ty, $a0:expr, $a1:expr, $b0:expr, $b1:expr, $p:expr, $pp:expr, $mask:expr) => {{
            (
                <$k>::mont_mul($a0, $b0, $p, $pp, $mask),
                <$k>::mont_mul($a1, $b1, $p, $pp, $mask),
            )
        }};
    }

    macro_rules! define_mod_kernel {
        ($name:ident, $k:ty, $feat:literal) => {
            #[allow(clippy::too_many_arguments)]
            #[target_feature(enable = $feat)]
            pub(crate) unsafe fn $name(
                sched: &ModSched<'_>,
                y_dense: &[Vec<u64>],
                j_dense: &[Vec<u64>],
                entry_poly: &[u32],
                points: &[u64],
                params: &MontParams,
                scratch: &mut ModScratch,
            ) -> Result<(), usize> {
                type K = $k;
                const W: usize = <$k>::W;
                const L: usize = <$k>::LANES;
                let n = sched.n;
                let ns = sched.n_slots;
                let p = params.p;
                let pprime = params.pprime;
                let pv = <K>::splat(p);
                let ppv = <K>::splat(pprime as u64);
                let mask32 = <K>::splat(0xffff_ffff);
                let one = <K>::splat(1);

                scratch.ensure(ns, n);
                let vals = &mut scratch.vals;
                let rhs = &mut scratch.rhs;
                let x = &mut scratch.x;
                let inv = &mut scratch.inv;

                // Materialise the matrix and RHS for all W points in
                // Montgomery form.
                for (k, &(_, _, slot)) in sched.input_map.iter().enumerate() {
                    let poly = &y_dense[entry_poly[k] as usize];
                    for lane in 0..W {
                        let v = horner(poly, points[lane], p);
                        vals[slot * W + lane] = mont_mul_scalar(v, params.r2, p, pprime);
                    }
                }
                for i in 0..n {
                    // The elimination schedule works in permuted row order.
                    let poly = &j_dense[sched.row_perm[i]];
                    for lane in 0..W {
                        let v = horner(poly, points[lane], p);
                        rhs[i * W + lane] = mont_mul_scalar(v, params.r2, p, pprime);
                    }
                }

                let nm = Nmod::new(p);
                let mut det0 = <K>::splat(params.r);
                let mut det1 = det0;
                let mut pivots = [0u64; 16];
                let mut pref = [0u64; 16];
                let mut normals = [0u64; 16];
                let mut invs = [0u64; 16];

                for (g, group) in sched.pivot_ops.iter().enumerate() {
                    let ps = sched.pivot_slots[g];
                    let a0 = <K>::loadu(vals.as_ptr().add(ps * W));
                    let a1 = <K>::loadu(vals.as_ptr().add(ps * W + L));
                    <K>::storeu(pivots.as_mut_ptr(), a0);
                    <K>::storeu(pivots.as_mut_ptr().add(L), a1);

                    // Normal-domain prefix products: one inverse for all
                    // lanes. (`pivots` itself stays in Montgomery form.)
                    for lane in 0..W {
                        normals[lane] = mont_mul_scalar(pivots[lane], 1, p, pprime);
                    }
                    pref[0] = normals[0];
                    for lane in 1..W {
                        pref[lane] = mul_mod(pref[lane - 1], normals[lane], p);
                    }
                    if pref[W - 1] == 0 {
                        for (lane, &v) in pivots.iter().enumerate().take(W) {
                            if v == 0 {
                                return Err(lane);
                            }
                        }
                        return Err(0);
                    }
                    let mut back = nm.pow(pref[W - 1], p - 2);
                    for lane in (0..W).rev() {
                        let prev = if lane == 0 { 1 } else { pref[lane - 1] };
                        // `prev * back` is the normal inverse; lift it to a
                        // Montgomery inverse by multiplying by R.
                        invs[lane] = mul_mod(mul_mod(prev, back, p), params.r, p);
                        back = mul_mod(back, normals[lane], p);
                    }
                    let ir0 = <K>::loadu(invs.as_ptr());
                    let ir1 = <K>::loadu(invs.as_ptr().add(L));
                    <K>::storeu(inv.as_mut_ptr().add(g * W), ir0);
                    <K>::storeu(inv.as_mut_ptr().add(g * W + L), ir1);

                    let (d0, d1) = mont2!(K, det0, det1, a0, a1, pv, ppv, mask32);
                    det0 = d0;
                    det1 = d1;

                    for opidx in group.clone() {
                        let op = &sched.ops[opidx];
                        let fs = op.factor_slot;
                        let f0 = <K>::loadu(vals.as_ptr().add(fs * W));
                        let f1 = <K>::loadu(vals.as_ptr().add(fs * W + L));
                        let (l0, l1) = mont2!(K, f0, f1, ir0, ir1, pv, ppv, mask32);
                        <K>::storeu(vals.as_mut_ptr().add(fs * W), l0);
                        <K>::storeu(vals.as_mut_ptr().add(fs * W + L), l1);
                        let len = op.src_row_slots.end - op.src_row_slots.start;
                        for j in 0..len {
                            let src = sched.src_slots[op.src_row_slots.start + j];
                            let dst = sched.dst_slots[op.dst_row_slots.start + j];
                            let s0 = <K>::loadu(vals.as_ptr().add(src * W));
                            let s1 = <K>::loadu(vals.as_ptr().add(src * W + L));
                            let (v0, v1) = mont2!(K, l0, l1, s0, s1, pv, ppv, mask32);
                            let d0 = <K>::loadu(vals.as_ptr().add(dst * W));
                            let d1 = <K>::loadu(vals.as_ptr().add(dst * W + L));
                            <K>::storeu(vals.as_mut_ptr().add(dst * W), <K>::sub_mod(d0, v0, pv));
                            <K>::storeu(
                                vals.as_mut_ptr().add(dst * W + L),
                                <K>::sub_mod(d1, v1, pv),
                            );
                        }
                        let r0 = <K>::loadu(rhs.as_ptr().add(op.pivot_row * W));
                        let r1 = <K>::loadu(rhs.as_ptr().add(op.pivot_row * W + L));
                        let (v0, v1) = mont2!(K, l0, l1, r0, r1, pv, ppv, mask32);
                        let d0 = <K>::loadu(rhs.as_ptr().add(op.dst_row * W));
                        let d1 = <K>::loadu(rhs.as_ptr().add(op.dst_row * W + L));
                        <K>::storeu(
                            rhs.as_mut_ptr().add(op.dst_row * W),
                            <K>::sub_mod(d0, v0, pv),
                        );
                        <K>::storeu(
                            rhs.as_mut_ptr().add(op.dst_row * W + L),
                            <K>::sub_mod(d1, v1, pv),
                        );
                    }
                }

                // Back-substitution, reusing the batched pivot inverses.
                for i in (0..n).rev() {
                    let mut ar0 = <K>::loadu(rhs.as_ptr().add(i * W));
                    let mut ar1 = <K>::loadu(rhs.as_ptr().add(i * W + L));
                    for &(c, slot) in &sched.u_rows[i] {
                        let v0 = <K>::loadu(vals.as_ptr().add(slot * W));
                        let v1 = <K>::loadu(vals.as_ptr().add(slot * W + L));
                        let x0 = <K>::loadu(x.as_ptr().add(c * W));
                        let x1 = <K>::loadu(x.as_ptr().add(c * W + L));
                        let (p0, p1) = mont2!(K, v0, v1, x0, x1, pv, ppv, mask32);
                        ar0 = <K>::sub_mod(ar0, p0, pv);
                        ar1 = <K>::sub_mod(ar1, p1, pv);
                    }
                    let ir0 = <K>::loadu(inv.as_ptr().add(i * W));
                    let ir1 = <K>::loadu(inv.as_ptr().add(i * W + L));
                    let (x0, x1) = mont2!(K, ar0, ar1, ir0, ir1, pv, ppv, mask32);
                    <K>::storeu(x.as_mut_ptr().add(i * W), x0);
                    <K>::storeu(x.as_mut_ptr().add(i * W + L), x1);
                }

                // Convert to normal domain, apply the permutation sign, and
                // transpose the solution into point-major output.
                let d0n = <K>::mont_mul(det0, one, pv, ppv, mask32);
                let d1n = <K>::mont_mul(det1, one, pv, ppv, mask32);
                let mut dets = [0u64; 16];
                <K>::storeu(dets.as_mut_ptr(), d0n);
                <K>::storeu(dets.as_mut_ptr().add(L), d1n);
                for lane in 0..W {
                    let mut d = dets[lane];
                    if sched.odd_permutation && d != 0 {
                        d = p - d;
                    }
                    scratch.last_dets[lane] = d;
                }
                let mut xbuf = [0u64; 16];
                for i in 0..n {
                    let x0 = <K>::loadu(x.as_ptr().add(i * W));
                    let x1 = <K>::loadu(x.as_ptr().add(i * W + L));
                    let (n0, n1) = mont2!(K, x0, x1, one, one, pv, ppv, mask32);
                    <K>::storeu(xbuf.as_mut_ptr(), n0);
                    <K>::storeu(xbuf.as_mut_ptr().add(L), n1);
                    for lane in 0..W {
                        scratch.xout[lane * n + sched.col_perm[i]] = xbuf[lane];
                    }
                }
                Ok(())
            }
        };
    }

    define_mod_kernel!(solve_mod_avx2, Avx2, "avx2");
    define_mod_kernel!(solve_mod_avx512, Avx512, "avx512f");

    #[cfg(test)]
    mod inner_tests {
        use super::*;

        #[test]
        fn avx2_mont_ops_match_scalar() {
            if !std::arch::is_x86_feature_detected!("avx2") {
                return;
            }
            let p = 1_004_535_809u64;
            let params = MontParams::new(p);
            let a_vals = [1u64, 2, 123_456_789, 999_999_937];
            let b_vals = [5u64, 987_654_321, 77_777, 4];
            let a: Vec<u64> = a_vals
                .iter()
                .map(|&v| mont_mul_scalar(v, params.r2, p, params.pprime))
                .collect();
            let b: Vec<u64> = b_vals
                .iter()
                .map(|&v| mont_mul_scalar(v, params.r2, p, params.pprime))
                .collect();
            let mut out = [0u64; 4];
            let mut sub = [0u64; 4];
            unsafe {
                let av = Avx2::loadu(a.as_ptr());
                let bv = Avx2::loadu(b.as_ptr());
                let pv = Avx2::splat(p);
                let ppv = Avx2::splat(params.pprime as u64);
                let mask = Avx2::splat(0xffff_ffff);
                let r = Avx2::mont_mul(av, bv, pv, ppv, mask);
                Avx2::storeu(out.as_mut_ptr(), r);
                let s = Avx2::sub_mod(av, bv, pv);
                Avx2::storeu(sub.as_mut_ptr(), s);
            }
            for i in 0..4 {
                let expected = mont_mul_scalar(a[i], b[i], p, params.pprime);
                assert_eq!(out[i], expected, "lane {i}");
                let expected_sub = {
                    let d = a[i] as i64 - b[i] as i64;
                    if d < 0 {
                        (d + p as i64) as u64
                    } else {
                        d as u64
                    }
                };
                assert_eq!(sub[i], expected_sub, "sub lane {i}");
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn solve_block(
    kernel: Kernel,
    sched: &ModSched<'_>,
    y_dense: &[Vec<u64>],
    j_dense: &[Vec<u64>],
    entry_poly: &[u32],
    points: &[u64],
    params: &MontParams,
    scratch: &mut ModScratch,
) -> Result<(), usize> {
    #[cfg(target_arch = "x86_64")]
    {
        match kernel {
            Kernel::Avx2 => {
                x86::solve_mod_avx2(sched, y_dense, j_dense, entry_poly, points, params, scratch)
            }
            Kernel::Avx512 => {
                x86::solve_mod_avx512(sched, y_dense, j_dense, entry_poly, points, params, scratch)
            }
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = (
            kernel, sched, y_dense, j_dense, entry_poly, points, params, scratch,
        );
        unreachable!("SIMD modular MNA is x86_64-only")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montgomery_roundtrip_and_batch_inverse() {
        let p = 1_004_535_809u64;
        let params = MontParams::new(p);
        let vals = [1u64, 2, 123_456_789, 999_999_937, 42, 7, 555_555_555, 3];
        let a: Vec<u64> = vals
            .iter()
            .map(|&v| mont_mul_scalar(v, params.r2, p, params.pprime))
            .collect();
        for (i, &v) in vals.iter().enumerate() {
            assert_eq!(mont_mul_scalar(a[i], 1, p, params.pprime), v);
        }
        // Batch inverse, mirroring the AVX2/AVX-512 kernels.
        let mut pref = [0u64; 8];
        pref[0] = vals[0];
        for i in 1..8 {
            pref[i] = mul_mod(pref[i - 1], vals[i], p);
        }
        let mut back = Nmod::new(p).pow(pref[7], p - 2);
        let mut invs = [0u64; 8];
        for i in (0..8).rev() {
            let prev = if i == 0 { 1 } else { pref[i - 1] };
            invs[i] = mul_mod(mul_mod(prev, back, p), params.r, p);
            back = mul_mod(back, vals[i], p);
        }
        for i in 0..8 {
            let expected = Nmod::new(p).pow(vals[i], p - 2);
            let expected_mont = mont_mul_scalar(expected, params.r2, p, params.pprime);
            assert_eq!(invs[i], expected_mont, "lane {i}");
        }
    }
}
