//! Radix-partitioned hash scatter-add for sparse products with dense output.
//!
//! The dense array kernel is ideal when the packed exponent box is small, but
//! its cost includes one scan over the full output volume. Sparse inputs whose
//! product covers most of a large box (the `sparse_mul_zp` regime) pay that scan
//! for little benefit. This kernel instead streams the `l_A * l_B` pairs once:
//!
//! 1. every pair's packed output monomial is bucket-sorted by the top bits of
//!    the ordering key, so each bucket holds a contiguous key range;
//! 2. one Rayon task per bucket accumulates into a flat open-addressing table
//!    reused per thread, sized exactly from the parallel count pass;
//! 3. each bucket emits its nonzero entries sorted descending;
//! 4. concatenating buckets from highest key range to lowest is globally
//!    sorted, so no cross-bucket merge is needed.
//!
//! For 30-bit primes the partition buffers are stored as SoA (`keys: Vec<u64>`
//! + `vals: Vec<u32>`), i.e. 12 bytes per pair instead of a 16-byte padded
//! struct: the scatter and bucket-read passes move 25% less DRAM traffic. The
//! per-thread accumulation tables and emission buffers live in `thread_local`
//! storage, so repeated multiplications reuse them instead of re-faulting
//! freshly zeroed pages.
//!
//! The result is bit-identical to the array kernel.

use std::cell::RefCell;

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;

use crate::mpoly::NmodMPoly;

/// Minimum pair count before the partition buffers are worth allocating.
pub const HASH_MIN_PAIRS: u128 = 100_000;
/// Largest pair stream buffered (12 bytes per pair for 30-bit primes).
const HASH_MAX_PAIRS: u128 = 4_000_000;
/// Target pairs per partition bucket (keeps a bucket's table in L2).
const HASH_PAIRS_PER_BUCKET: u128 = 4096;
/// Maximum number of buckets.
const HASH_MAX_BUCKETS: usize = 256;
/// Above this RSS safety valve (bytes of pair buffers) the caller falls back
/// to Johnson: the partitioned kernel is performance-first, but it must not
/// exhaust memory on hosts that cannot hold the pair stream.
const HASH_OOM_BYTES: u128 = 2 * 1024 * 1024 * 1024;

/// One open-addressing slot. `key == u64::MAX` marks an empty slot; a valid
/// packed ordering key can never be all-ones because the top guard bit of the
/// highest used exponent field is always zero.
#[derive(Clone, Copy)]
struct Slot {
    key: u64,
    val: u64,
}

const EMPTY: Slot = Slot {
    key: u64::MAX,
    val: 0,
};

/// Scatter-buffer value storage: `u32` for 30-bit moduli (12-byte SoA pairs),
/// `u64` for wider moduli.
trait Val: Copy + Default + Send + Sync + 'static {
    fn from_u64(v: u64) -> Self;
    fn to_u64(self) -> u64;
}

impl Val for u32 {
    #[inline(always)]
    fn from_u64(v: u64) -> Self {
        v as u32
    }
    #[inline(always)]
    fn to_u64(self) -> u64 {
        self as u64
    }
}

impl Val for u64 {
    #[inline(always)]
    fn from_u64(v: u64) -> Self {
        v
    }
    #[inline(always)]
    fn to_u64(self) -> u64 {
        self
    }
}

/// Per-thread reuse state for the bucket phase. Tables and touched lists stay
/// alive across multiplications; only the emitted (key, value) vectors are
/// handed to the caller each call.
#[derive(Default)]
struct HashScratch {
    table: Vec<Slot>,
    touched: Vec<u32>,
    entries: Vec<(u64, u64)>,
}

thread_local! {
    static HASH_SCRATCH: RefCell<HashScratch> = RefCell::new(HashScratch::default());
}

/// Bucket count for a pair count: a power of two no larger than 256.
fn bucket_count(pairs: u128) -> usize {
    let want = (pairs / HASH_PAIRS_PER_BUCKET).max(1);
    let mut b = 1usize;
    while b < want as usize && b < HASH_MAX_BUCKETS {
        b <<= 1;
    }
    b
}

/// Wrapper that lets disjoint raw writes proceed from several Rayon tasks.
struct SendPtr<T>(*mut T);
unsafe impl<T> Send for SendPtr<T> {}
unsafe impl<T> Sync for SendPtr<T> {}

/// Multiplies two single-word modular polynomials through the partitioned hash
/// kernel. Returns `None` when the packing width forbids the fast key addition.
pub fn mul_hash_nmod(a: &NmodMPoly, b: &NmodMPoly) -> Option<NmodMPoly> {
    if a.is_empty() || b.is_empty() {
        return None;
    }
    if a.ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return None;
    }
    if a.ctx != b.ctx || a.mod_ctx != b.mod_ctx {
        return None;
    }
    let ctx = a.ctx.clone();
    let m = a.mod_ctx;
    let nvars = ctx.nvars;

    // Repack so that the packed-word addition cannot overflow a field.
    let req = ctx.required_bits_for_sums(&a.max_per_var(), &b.max_per_var());
    if req > ctx.bits {
        return mul_hash_nmod(&a.repack(req), &b.repack(req));
    }

    let pairs = (a.len() as u128) * (b.len() as u128);
    if pairs < HASH_MIN_PAIRS || pairs > HASH_MAX_PAIRS {
        return None;
    }
    // Performance-first memory policy: the pair stream is the working set the
    // 8-core parallel kernel needs. Only an extreme element-count blows past
    // the OOM valve.
    if pairs * 12 > HASH_OOM_BYTES {
        return None;
    }
    // Pre-extract the packed words; adding two packed words is exact once the
    // context has room for the exponent sums.
    let mut vars = vec![0u64; nvars];
    let mut a_keys = Vec::with_capacity(a.len());
    for i in 0..a.len() {
        ctx.unpack(a.exps_of(i), &mut vars);
        a_keys.push(ctx.pack_word(&vars));
    }
    let mut b_keys = Vec::with_capacity(b.len());
    for j in 0..b.len() {
        ctx.unpack(b.exps_of(j), &mut vars);
        b_keys.push(ctx.pack_word(&vars));
    }

    let cmpmask = ctx.cmpmask[0];
    let threads = zym_core::parallel::par_width().max(1);
    let chunks = threads.min(a.len().max(1)).max(1);
    let rows_per = a.len().div_ceil(chunks);

    // Ordered buckets with *equal-count* boundaries. Fixed top-bit buckets are
    // badly skewed under a degree-major ordering (the degree field occupies the
    // top bits and its range is narrow), which collapses the bucket parallelism
    // into one giant bucket. A 12-bit histogram over the ordering key gives
    // quantile boundaries that keep the partition ordered (so concatenating
    // buckets still needs no merge) while balancing the work.
    let key_bits = ((ctx.nfields * ctx.bits as usize) as u32).min(64);
    let buckets = bucket_count(pairs);
    const BIN_BITS: u32 = 12;
    let bin_shift = key_bits.saturating_sub(BIN_BITS);
    // `cmpmask` sets the padding above the used fields to 1, so the ordering
    // key must be masked to its used width before binning (otherwise small
    // contexts overflow the histogram).
    let used_mask = if key_bits == 64 {
        u64::MAX
    } else {
        (1u64 << key_bits) - 1
    };
    let bins = 1usize << BIN_BITS;
    let hist: Vec<u64> = (0..chunks)
        .into_par_iter()
        .map(|chunk| {
            let start = chunk * rows_per;
            let end = ((chunk + 1) * rows_per).min(a.len());
            let mut local = vec![0u64; bins];
            for i in start..end {
                let pa = a_keys[i];
                for &pb in b_keys.iter() {
                    let okey = (pa.wrapping_add(pb)) ^ cmpmask;
                    local[((okey & used_mask) >> bin_shift) as usize] += 1;
                }
            }
            local
        })
        .reduce(
            || vec![0u64; bins],
            |mut x, y| {
                for (a, b) in x.iter_mut().zip(y.iter()) {
                    *a += b;
                }
                x
            },
        );
    let total: u64 = hist.iter().sum();
    // `bounds[b]` is the first histogram bin of bucket `b`; boundaries are
    // strictly increasing so the per-pair bucket lookup is a clean
    // `partition_point`.
    let mut bounds: Vec<usize> = Vec::with_capacity(buckets);
    bounds.push(0);
    let mut cum = 0u64;
    let mut bidx = 1usize;
    for (bin, &count) in hist.iter().enumerate() {
        cum += count;
        while bidx < buckets && cum >= total * bidx as u64 / buckets as u64 {
            // Degenerate empty bin runs cannot move the boundary; placing it on
            // the current bin keeps the lookup monotone.
            bounds.push(bin);
            bidx += 1;
        }
    }
    while bounds.len() < buckets {
        bounds.push(bins.saturating_sub(1));
    }
    let bucket_of = |okey: u64| -> usize {
        let bin = ((okey & used_mask) >> bin_shift) as usize;
        bounds.partition_point(|&start| start <= bin) - 1
    };

    // Phase 1: per-chunk bucket counts.
    let counts: Vec<Vec<u32>> = (0..chunks)
        .into_par_iter()
        .map(|chunk| {
            let start = chunk * rows_per;
            let end = ((chunk + 1) * rows_per).min(a.len());
            let mut local = vec![0u32; buckets];
            for i in start..end {
                let pa = a_keys[i];
                for &pb in b_keys.iter() {
                    let okey = (pa.wrapping_add(pb)) ^ cmpmask;
                    local[bucket_of(okey)] += 1;
                }
            }
            local
        })
        .collect();

    // Global bucket starts and per-(chunk, bucket) write offsets.
    let mut bucket_start = vec![0usize; buckets + 1];
    for bkt in 0..buckets {
        let mut total = 0usize;
        for c in 0..chunks {
            total += counts[c][bkt] as usize;
        }
        bucket_start[bkt + 1] = bucket_start[bkt] + total;
    }
    let total_pairs = bucket_start[buckets];
    let mut cursors = vec![vec![0usize; buckets]; chunks];
    {
        let mut cursor = bucket_start.clone();
        for c in 0..chunks {
            for bkt in 0..buckets {
                cursors[c][bkt] = cursor[bkt];
                cursor[bkt] += counts[c][bkt] as usize;
            }
        }
    }

    let vals_narrow = m.n <= u32::MAX as u64;
    // Phase 2: scatter pairs into disjoint bucket segments. 30-bit moduli use
    // SoA storage (u64 key + u32 value) so the pass moves 12 bytes per pair
    // instead of 16; wider moduli store the full u64 value.
    let partials = if vals_narrow {
        scatter_and_accumulate::<u32>(
            &a_keys,
            &b_keys,
            &a.coeffs,
            &b.coeffs,
            &bucket_start,
            &cursors,
            rows_per,
            chunks,
            &bounds,
            bin_shift,
            used_mask,
            cmpmask,
            total_pairs,
            m,
        )
    } else {
        scatter_and_accumulate::<u64>(
            &a_keys,
            &b_keys,
            &a.coeffs,
            &b.coeffs,
            &bucket_start,
            &cursors,
            rows_per,
            chunks,
            &bounds,
            bin_shift,
            used_mask,
            cmpmask,
            total_pairs,
            m,
        )
    };
    // Buckets cover disjoint, ordered key ranges: descending bucket order is
    // the descending monomial order of the product.
    let mut count = 0usize;
    for (e, _) in &partials {
        count += e.len();
    }
    let mut out = NmodMPoly::with_capacity(ctx, m, count);
    for (exps, coeffs) in partials.into_iter().rev() {
        out.exps.extend_from_slice(&exps);
        out.coeffs.extend_from_slice(&coeffs);
    }
    debug_assert!(out.coeffs.iter().all(|&c| c != 0));
    out.normalize();
    Some(out)
}

#[allow(clippy::too_many_arguments)]
fn scatter_and_accumulate<V: Val>(
    a_keys: &[u64],
    b_keys: &[u64],
    a_coeffs: &[u64],
    b_coeffs: &[u64],
    bucket_start: &[usize],
    cursors: &[Vec<usize>],
    rows_per: usize,
    chunks: usize,
    bounds: &[usize],
    bin_shift: u32,
    used_mask: u64,
    cmpmask: u64,
    total_pairs: usize,
    m: zym_core::Nmod,
) -> Vec<(Vec<u64>, Vec<u64>)> {
    let buckets = bucket_start.len() - 1;
    let mut keys: Vec<u64> = vec![0u64; total_pairs];
    let mut values: Vec<V> = vec![V::default(); total_pairs];
    let keys_dst = SendPtr(keys.as_mut_ptr());
    let vals_dst = SendPtr(values.as_mut_ptr());
    let (keys_dst, vals_dst) = (&keys_dst, &vals_dst);
    (0..chunks).into_par_iter().for_each(|chunk| {
        let start = chunk * rows_per;
        let end = ((chunk + 1) * rows_per).min(a_keys.len());
        let mut cur = cursors[chunk].clone();
        for i in start..end {
            let pa = a_keys[i];
            let ca = a_coeffs[i];
            for j in 0..b_keys.len() {
                let okey = (pa.wrapping_add(b_keys[j])) ^ cmpmask;
                let bin = ((okey & used_mask) >> bin_shift) as usize;
                let bkt = bounds.partition_point(|&start| start <= bin) - 1;
                let slot = cur[bkt];
                cur[bkt] += 1;
                // SAFETY: `slot` lies in this chunk's exclusive segment for
                // bucket `bkt`, and the per-chunk segments are disjoint.
                unsafe {
                    keys_dst.0.add(slot).write(okey);
                    vals_dst
                        .0
                        .add(slot)
                        .write(V::from_u64(m.mul(ca, b_coeffs[j])));
                }
            }
        }
    });

    // Phase 3: per-bucket accumulation + sorted emission with `thread_local`
    // scratch tables. Only the touched slots are cleared between buckets, so
    // the exact-size tables never trigger a full-table scrub.
    (0..buckets)
        .into_par_iter()
        .map(|bkt| {
            let lo = bucket_start[bkt];
            let hi = bucket_start[bkt + 1];
            let count = hi - lo;
            if count == 0 {
                return (Vec::new(), Vec::new());
            }
            let slots = (count * 2).next_power_of_two().max(8);
            let mask = slots - 1;
            HASH_SCRATCH.with(|cell| {
                let mut scratch = cell.borrow_mut();
                if scratch.table.len() < slots {
                    scratch.table.resize(slots, EMPTY);
                }
                scratch.touched.clear();
                scratch.entries.clear();
                for idx in lo..hi {
                    let pair_key = keys[idx];
                    let pair_val = values[idx].to_u64();
                    let mut h =
                        ((pair_key.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 32) as usize & mask;
                    loop {
                        let slot = &mut scratch.table[h];
                        if slot.key == u64::MAX {
                            slot.key = pair_key;
                            slot.val = pair_val;
                            scratch.touched.push(h as u32);
                            break;
                        }
                        if slot.key == pair_key {
                            slot.val = m.add(slot.val, pair_val);
                            break;
                        }
                        h = (h + 1) & mask;
                    }
                }
                for k in 0..scratch.touched.len() {
                    let h = scratch.touched[k] as usize;
                    let slot = scratch.table[h];
                    if slot.val != 0 {
                        scratch.entries.push((slot.key, slot.val));
                    }
                    // Touched slots are unique, so clearing them here leaves
                    // the table all-empty for the next bucket without a scrub.
                    scratch.table[h] = EMPTY;
                }
                scratch.touched.clear();
                scratch.entries.zym_unstable_by(|x, y| y.0.cmp(&x.0));
                let mut out_exps = Vec::with_capacity(scratch.entries.len());
                let mut out_coeffs = Vec::with_capacity(scratch.entries.len());
                for &(okey, c) in &scratch.entries {
                    out_exps.push(okey ^ cmpmask);
                    out_coeffs.push(c);
                }
                (out_exps, out_coeffs)
            })
        })
        .collect()
}

/// Heuristic: the dense degree-sliced array kernel costs roughly one scan over
/// `(max total degree + 1) * inner_volume` cells, while the hash kernel streams
/// the pairs once. Prefer the hash kernel when the scan is much larger.
pub fn hash_preferred(a: &NmodMPoly, b: &NmodMPoly) -> bool {
    if a.ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 || a.ctx != b.ctx {
        return false;
    }
    let pairs = (a.len() as u128) * (b.len() as u128);
    if pairs < HASH_MIN_PAIRS || pairs > HASH_MAX_PAIRS {
        return false;
    }
    let ctx = &a.ctx;
    let ma = a.max_per_var();
    let mb = b.max_per_var();
    let n = ctx.nvars;
    // Identical elimination choice to the degree-sliced array path.
    let elim = if ctx.ord == crate::ctx::Ordering::DegRevLex {
        0
    } else {
        n.saturating_sub(1)
    };
    let mut inner: u128 = 1;
    let mut max_deg: u64 = 0;
    for k in 0..n {
        max_deg = max_deg.saturating_add(ma[k] + mb[k]);
        if k == elim {
            continue;
        }
        match inner.checked_mul(ma[k] as u128 + mb[k] as u128 + 1) {
            Some(v) => inner = v,
            None => return false,
        }
    }
    let scan = (max_deg as u128 + 1).saturating_mul(inner);
    scan > pairs.saturating_mul(4)
}

use zym_core::sort::ZymSort;
