//! Packed-monomial F4 engine for small prime fields.
//!
//! This is the fast path used by [`crate::f4::groebner_basis_f4_fp`] when the
//! system has at most eight variables, every exponent fits one byte, and the
//! modulus fits 32 bits. Monomials are packed into a `u64` (one byte per
//! variable) so GRevLex comparison, divisibility, `lcm`, quotients and
//! multiplication avoid per-monomial heap allocation.
//!
//! The Macaulay-matrix reduction follows Faugère's A/B/C/D partition:
//! symbolic preprocessing produces reducer rows whose leading monomials are
//! pivot columns; S-polynomial rows are reduced against those pivots first
//! (the C block), and only the reduced non-pivot block (D) is row-echelonised
//! to extract new basis elements.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use foldhash::fast::FixedState;
use hashbrown::HashSet;

type FastSet<T> = HashSet<T, FixedState>;

#[inline]
fn fast_set<T>() -> FastSet<T> {
    FastSet::with_hasher(FixedState::default())
}

/// Word-sized modular arithmetic for `p < 2^32`.
///
/// `a * b < 2^64` there, so one Barrett fold ([`Mod::reduce`]) replaces the
/// `__umodti3` 128-bit remainder the scalar sparse loops used to pay per
/// entry. The packed C/D blocks use [`Mont`] instead.
#[derive(Clone, Copy)]
pub(crate) struct Mod {
    pub(crate) p: u64,
    /// `floor(2^64 / p)`.
    inv64: u64,
}

impl Mod {
    #[inline]
    pub(crate) fn new(p: u64) -> Option<Self> {
        if p < 2 || p >= (1u64 << 32) {
            return None;
        }
        Some(Self {
            p,
            inv64: ((1u128 << 64) / (p as u128)) as u64,
        })
    }

    /// Barrett reduction of a product below `2^64` into `[0, p)`.
    #[inline(always)]
    pub(crate) fn reduce(self, w: u64) -> u64 {
        let q = (((w as u128) * (self.inv64 as u128)) >> 64) as u64;
        let r = w.wrapping_sub(q.wrapping_mul(self.p));
        if r >= self.p {
            r - self.p
        } else {
            r
        }
    }

    #[inline(always)]
    pub(crate) fn mul(self, a: u64, b: u64) -> u64 {
        debug_assert!(a < self.p && b < self.p);
        self.reduce(a * b)
    }

    /// Modular exponentiation over [`Mod::mul`] (no 128-bit remainder).
    #[inline]
    pub(crate) fn pow(self, mut base: u64, mut exp: u64) -> u64 {
        base %= self.p;
        let mut acc = 1u64 % self.p;
        while exp > 0 {
            if exp & 1 == 1 {
                acc = self.mul(acc, base);
            }
            base = self.mul(base, base);
            exp >>= 1;
        }
        acc
    }

    #[inline]
    pub(crate) fn inv(self, a: u64) -> u64 {
        debug_assert!(a != 0);
        self.pow(a, self.p - 2)
    }
}

/// Montgomery arithmetic with `R = 2^32` for the packed `u32` dense rows.
///
/// Values in the C/D blocks live in the Montgomery domain (`x * R mod p`), so
/// an AXPY `dst -= f * src` is one Montgomery multiply per entry and the
/// vector kernel needs only 32x32->64 products (`vpmuludq`). The domain is
/// internal: reducers are converted once when their dense row is built and D
/// rows are converted back when they become sparse basis terms.
#[derive(Clone, Copy, Debug)]
struct Mont {
    p: u32,
    /// `-p^{-1} mod 2^32`.
    nprime: u32,
    /// `2^64 mod p` (the Montgomery form of one).
    r2: u32,
}

impl Mont {
    fn new(p: u64) -> Option<Self> {
        // `p < 2^31` keeps `a*b + m*p < 2^64` in the vector kernel without an
        // extra carry step; larger odd moduli use the scalar Shoup path.
        if p < 3 || p >= (1u64 << 31) || p & 1 == 0 {
            return None;
        }
        let p32 = p as u32;
        // Newton iteration: p * inv == 1 (mod 2^32).
        let mut inv = p32;
        for _ in 0..5 {
            inv = inv.wrapping_mul(2u32.wrapping_sub(p32.wrapping_mul(inv)));
        }
        Some(Self {
            p: p32,
            nprime: inv.wrapping_neg(),
            r2: ((1u128 << 64) % (p as u128)) as u32,
        })
    }

    /// `a * b * R^{-1} mod p` for `a, b < p`.
    #[inline(always)]
    fn mul(self, a: u32, b: u32) -> u32 {
        let t = (a as u64) * (b as u64);
        let m = (t as u32).wrapping_mul(self.nprime);
        // t + m*p is divisible by 2^32; split it without overflowing u64.
        let mp = (m as u64) * (self.p as u64);
        let carry = ((t as u32) != 0) as u64;
        let u = ((t >> 32) + (mp >> 32) + carry) as u32;
        if u >= self.p {
            u - self.p
        } else {
            u
        }
    }

    #[inline(always)]
    fn to_domain(self, x: u32) -> u32 {
        self.mul(x, self.r2)
    }

    #[inline(always)]
    fn from_domain(self, x: u32) -> u32 {
        self.mul(x, 1)
    }
}

/// Scalar `dst -= f * src` in the Montgomery domain (`f` is Montgomery too).
fn mont_axpy_scalar(dst: &mut [u32], src: &[u32], f: u32, mont: &Mont) {
    debug_assert_eq!(dst.len(), src.len());
    let p = mont.p;
    for (d, &s) in dst.iter_mut().zip(src.iter()) {
        let sub = mont.mul(s, f);
        *d = if *d >= sub { *d - sub } else { *d + p - sub };
    }
}

/// `dst -= f * src` with `R = 2^32` Montgomery multiplication, eight `u32`
/// lanes per iteration. Correct for `p < 2^31`, where `a*b + m*p < 2^64`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn mont_axpy_avx2(dst: &mut [u32], src: &[u32], f: u32, mont: &Mont) {
    use std::arch::x86_64::*;
    debug_assert_eq!(dst.len(), src.len());
    let p = mont.p;
    let nprime = mont.nprime;
    let mask32 = _mm256_set1_epi64x(0xffff_ffff);
    let vp = _mm256_set1_epi64x(p as i64);
    let vf = _mm256_set1_epi64x(f as i64);
    let vnp = _mm256_set1_epi64x(nprime as i64);
    let zero = _mm256_setzero_si256();
    let one = _mm256_set1_epi64x(1);
    let mut i = 0usize;
    while i + 8 <= dst.len() {
        let d8 = _mm256_loadu_si256(dst.as_ptr().add(i) as *const __m256i);
        let s8 = _mm256_loadu_si256(src.as_ptr().add(i) as *const __m256i);
        // Even lanes (u32 indices i, i+2, i+4, i+6).
        let te = _mm256_mul_epu32(s8, vf);
        let me = _mm256_and_si256(_mm256_mul_epu32(te, vnp), mask32);
        let se = _mm256_add_epi64(te, _mm256_mul_epu32(me, vp));
        let ue = _mm256_srli_epi64(se, 32);
        let ge = _mm256_cmpgt_epi64(ue, _mm256_sub_epi64(vp, one));
        let re = _mm256_sub_epi64(ue, _mm256_and_si256(ge, vp));
        // Odd lanes (u32 indices i+1, i+3, i+5, i+7).
        let so8 = _mm256_srli_epi64(s8, 32);
        let to = _mm256_mul_epu32(so8, vf);
        let mo = _mm256_and_si256(_mm256_mul_epu32(to, vnp), mask32);
        let so = _mm256_add_epi64(to, _mm256_mul_epu32(mo, vp));
        let uo = _mm256_srli_epi64(so, 32);
        let go = _mm256_cmpgt_epi64(uo, _mm256_sub_epi64(vp, one));
        let ro = _mm256_sub_epi64(uo, _mm256_and_si256(go, vp));
        // dst - r mod p, lane-wise, then repack even|odd<<32.
        let de = _mm256_and_si256(d8, mask32);
        let dd = _mm256_sub_epi64(de, re);
        let dn = _mm256_cmpgt_epi64(zero, dd);
        let de = _mm256_add_epi64(dd, _mm256_and_si256(dn, vp));
        let do_ = _mm256_srli_epi64(d8, 32);
        let dd2 = _mm256_sub_epi64(do_, ro);
        let dn2 = _mm256_cmpgt_epi64(zero, dd2);
        let dof = _mm256_add_epi64(dd2, _mm256_and_si256(dn2, vp));
        let out = _mm256_or_si256(de, _mm256_slli_epi64(dof, 32));
        _mm256_storeu_si256(dst.as_mut_ptr().add(i) as *mut __m256i, out);
        i += 8;
    }
    while i < dst.len() {
        let sub = mont.mul(src[i], f);
        dst[i] = if dst[i] >= sub {
            dst[i] - sub
        } else {
            dst[i] + p - sub
        };
        i += 1;
    }
}

#[cfg(target_arch = "x86_64")]
fn avx2_available() -> bool {
    static AVX2: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVX2.get_or_init(|| std::arch::is_x86_feature_detected!("avx2"))
}

#[inline]
fn mont_axpy(dst: &mut [u32], src: &[u32], f: u32, mont: &Mont) {
    #[cfg(target_arch = "x86_64")]
    {
        if avx2_available() {
            // SAFETY: guarded by the runtime AVX2 feature test.
            unsafe { mont_axpy_avx2(dst, src, f, mont) };
            return;
        }
    }
    mont_axpy_scalar(dst, src, f, mont);
}

/// `dst -= f * src` in the plain domain (used for `p == 2`, where the
/// Montgomery radix is not invertible).
fn plain_axpy(dst: &mut [u32], src: &[u32], f: u32, m: Mod) {
    debug_assert_eq!(dst.len(), src.len());
    for (d, &s) in dst.iter_mut().zip(src.iter()) {
        let sub = m.mul(s as u64, f as u64) as u32;
        *d = if *d >= sub {
            *d - sub
        } else {
            *d + m.p as u32 - sub
        };
    }
}

use crate::monomial::MonomialOrder;
use crate::poly::{FpField, Poly};

pub(crate) type Mono = u64;

#[derive(Clone, Copy, Debug)]
pub(crate) struct MonoCtx {
    n: usize,
    order: MonomialOrder,
    first_k: usize,
}

impl MonoCtx {
    pub(crate) fn new(n: usize, order: MonomialOrder) -> Option<Self> {
        if n == 0 || n > 8 {
            return None;
        }
        let first_k = match order {
            MonomialOrder::Block { first_k } => first_k.min(n),
            _ => 0,
        };
        Some(Self { n, order, first_k })
    }

    #[inline(always)]
    fn byte(&self, m: Mono, i: usize) -> u64 {
        (m >> (8 * i)) & 0xff
    }

    #[inline(always)]
    pub(crate) fn degree(&self, m: Mono) -> u32 {
        // Sum the eight bytes without carries across 16-bit lanes.
        let a = m & 0x00ff_00ff_00ff_00ff;
        let b = (m >> 8) & 0x00ff_00ff_00ff_00ff;
        let s = a + b;
        let c = (s & 0x0000_ffff_0000_ffff) + ((s >> 16) & 0x0000_ffff_0000_ffff);
        ((c & 0xffff_ffff) + (c >> 32)) as u32
    }

    #[inline]
    fn cmp_lex(&self, a: Mono, b: Mono) -> Ordering {
        for i in 0..self.n {
            match self.byte(a, i).cmp(&self.byte(b, i)) {
                Ordering::Equal => {}
                other => return other,
            }
        }
        Ordering::Equal
    }

    fn cmp_grevlex_range(&self, a: Mono, b: Mono, start: usize, end: usize) -> Ordering {
        let da: u32 = (start..end).map(|i| self.byte(a, i) as u32).sum();
        let db: u32 = (start..end).map(|i| self.byte(b, i) as u32).sum();
        match da.cmp(&db) {
            Ordering::Equal => {}
            other => return other,
        }
        for i in (start..end).rev() {
            match self.byte(a, i).cmp(&self.byte(b, i)) {
                Ordering::Equal => {}
                Ordering::Greater => return Ordering::Less,
                Ordering::Less => return Ordering::Greater,
            }
        }
        Ordering::Equal
    }

    #[inline]
    pub(crate) fn cmp(&self, a: Mono, b: Mono) -> Ordering {
        match self.order {
            MonomialOrder::Lex => self.cmp_lex(a, b),
            MonomialOrder::GrLex => match self.degree(a).cmp(&self.degree(b)) {
                Ordering::Equal => self.cmp_lex(a, b),
                other => other,
            },
            // Reverse-lex on the packed bytes *is* a numeric comparison: the
            // highest packed byte is the last variable, so the larger packed
            // word is the smaller grevlex monomial.
            MonomialOrder::GRevLex => match self.degree(a).cmp(&self.degree(b)) {
                Ordering::Equal => b.cmp(&a),
                other => other,
            },
            MonomialOrder::Block { .. } => {
                let k = self.first_k;
                match self.cmp_grevlex_range(a, b, 0, k) {
                    Ordering::Equal => self.cmp_grevlex_range(a, b, k, self.n),
                    other => other,
                }
            }
        }
    }

    #[inline]
    pub(crate) fn divides(&self, a: Mono, b: Mono) -> bool {
        // Byte-wise `a <= b` via the SWAR borrow trick: a byte of `b - a`
        // borrowed exactly when `a`'s byte is larger.
        let d = b.wrapping_sub(a);
        let borrow = ((!b & a) | ((!b | a) & d)) & 0x8080_8080_8080_8080;
        if borrow != 0 {
            return false;
        }
        // Bytes above `n` are zero in both, so the trick above is exact for
        // the packed region; the loop remains as a debug cross-check.
        debug_assert!((0..self.n).all(|i| self.byte(a, i) <= self.byte(b, i)));
        true
    }

    #[inline]
    pub(crate) fn lcm(&self, a: Mono, b: Mono) -> Mono {
        let mut out = 0u64;
        for i in 0..self.n {
            let x = self.byte(a, i).max(self.byte(b, i));
            out |= x << (8 * i);
        }
        out
    }

    #[inline]
    pub(crate) fn quotient(&self, a: Mono, b: Mono) -> Mono {
        let mut out = 0u64;
        for i in 0..self.n {
            out |= (self.byte(a, i) - self.byte(b, i)) << (8 * i);
        }
        out
    }

    #[inline]
    pub(crate) fn mul(&self, a: Mono, b: Mono) -> Option<Mono> {
        // Byte-wise addition with carry detection: a normal 64-bit add already
        // produces the per-byte sums (the carry out of a byte lands in the
        // next byte), and `((a & b) | ((a | b) & !sum)) & 0x80..` flags every
        // byte that overflowed.
        let sum = a.wrapping_add(b);
        let carry = ((a & b) | ((a | b) & !sum)) & 0x8080_8080_8080_8080;
        if carry != 0 {
            return None;
        }
        debug_assert!((0..self.n).all(|i| {
            let s = self.byte(a, i) + self.byte(b, i);
            s <= 0xff && self.byte(sum, i) == s
        }));
        Some(sum)
    }

    pub(crate) fn pack(&self, exp: &[u32]) -> Option<Mono> {
        if exp.len() != self.n {
            return None;
        }
        let mut out = 0u64;
        for (i, &e) in exp.iter().enumerate() {
            if e > 0xff {
                return None;
            }
            out |= (e as u64) << (8 * i);
        }
        Some(out)
    }

    pub(crate) fn unpack(&self, m: Mono) -> Vec<u32> {
        (0..self.n).map(|i| self.byte(m, i) as u32).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FTerm {
    m: Mono,
    c: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FastPoly {
    terms: Vec<FTerm>,
}

/// Effective worker width for the batch kernels.
///
/// Mirrors `zym_core`'s persistent-pool policy (`RAYON_NUM_THREADS` when set
/// and non-zero, otherwise the host parallelism). Reading it here keeps
/// microsecond-scale batches on the serial path without initialising a pool.
fn worker_width() -> usize {
    static WIDTH: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *WIDTH.get_or_init(|| {
        if let Ok(v) = std::env::var("RAYON_NUM_THREADS") {
            if let Ok(n) = v.parse::<usize>() {
                if n > 0 {
                    return n;
                }
            }
        }
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    })
}

/// Lowest number of S rows handed to one C-block worker. Splitting below this
/// re-reads the whole reducer set per row for no concurrency gain.
const MIN_S_ROWS_PER_CHUNK: usize = 8;

/// Minimum AXPY work (`u32` updates) before the C block is distributed.
/// A pool dispatch that lands after the workers parked costs several hundred
/// microseconds, which a sub-millisecond C block cannot repay.
const MIN_C_OPS: usize = 3_000_000;

/// Cap on C-block workers: beyond this the reducer slices are re-read for
/// diminishing returns.
const MAX_C_CHUNKS: usize = 12;

#[inline]
pub(crate) fn add_mod(a: u64, b: u64, p: u64) -> u64 {
    let s = a + b;
    if s >= p {
        s - p
    } else {
        s
    }
}

#[inline]
pub(crate) fn sub_mod(a: u64, b: u64, p: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        a + p - b
    }
}

/// Environment-gated stage accounting (`ZYM_F4F_DEBUG`), read once per
/// process. With the variable unset the only cost is one atomic load per
/// timer site.
fn debug_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("ZYM_F4F_DEBUG").is_some())
}

#[derive(Default, Clone, Copy)]
struct StageStats {
    spoly: u128,
    pre: u128,
    build: u128,
    cblock: u128,
    dblock: u128,
    additions: u128,
    reduce: u128,
    batches: u64,
}

thread_local! {
    static STAGES: std::cell::RefCell<StageStats> = const {
        std::cell::RefCell::new(StageStats {
            spoly: 0,
            pre: 0,
            build: 0,
            cblock: 0,
            dblock: 0,
            additions: 0,
            reduce: 0,
            batches: 0,
        })
    };
}

#[inline]
fn dbg_now() -> Option<std::time::Instant> {
    if debug_on() {
        Some(std::time::Instant::now())
    } else {
        None
    }
}

#[inline]
fn dbg_add(which: fn(&mut StageStats) -> &mut u128, t: Option<std::time::Instant>) {
    if let Some(t) = t {
        STAGES.with(|s| *which(&mut s.borrow_mut()) += t.elapsed().as_nanos());
    }
}

fn dbg_dump() {
    if !debug_on() {
        return;
    }
    STAGES.with(|s| {
        let s = s.borrow();
        eprintln!(
            "f4 stages: batches={} spoly={}ns pre={}ns build={}ns C={}ns D={}ns add={}ns \
             reduce={}ns",
            s.batches, s.spoly, s.pre, s.build, s.cblock, s.dblock, s.additions, s.reduce
        );
    });
}

impl FastPoly {
    fn zero() -> Self {
        Self { terms: Vec::new() }
    }

    fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    fn lt(&self) -> Option<FTerm> {
        self.terms.first().copied()
    }

    fn normalize(&mut self, ctx: &MonoCtx, m: Mod) {
        if self.terms.len() <= 1 {
            if let Some(t) = self.terms.first() {
                if t.c == 0 {
                    self.terms.clear();
                }
            }
            return;
        }
        self.terms.zym_stable_by(|a, b| ctx.cmp(b.m, a.m));
        let mut out: Vec<FTerm> = Vec::with_capacity(self.terms.len());
        for t in self.terms.drain(..) {
            if let Some(last) = out.last_mut() {
                if last.m == t.m {
                    last.c = add_mod(last.c, t.c, m.p);
                    continue;
                }
            }
            out.push(t);
        }
        out.retain(|t| t.c != 0);
        self.terms = out;
    }

    fn make_monic(&mut self, m: Mod) -> Option<()> {
        let Some(lt) = self.lt() else {
            return Some(());
        };
        if lt.c == 1 {
            return Some(());
        }
        let inv = m.inv(lt.c);
        for t in self.terms.iter_mut() {
            t.c = m.mul(t.c, inv);
        }
        Some(())
    }

    fn mul_monomial(&self, mono: Mono, coeff: u64, ctx: &MonoCtx, m: Mod) -> Option<Self> {
        if coeff == 0 {
            return Some(Self::zero());
        }
        let mut terms = Vec::with_capacity(self.terms.len());
        for t in self.terms.iter() {
            let mm = ctx.mul(t.m, mono)?;
            terms.push(FTerm {
                m: mm,
                c: m.mul(t.c, coeff),
            });
        }
        Some(Self { terms })
    }

    /// `self - coeff * monomial * g`, used by the division loop.
    fn sub_scaled(
        &self,
        g: &FastPoly,
        mono: Mono,
        coeff: u64,
        ctx: &MonoCtx,
        m: Mod,
    ) -> Option<Self> {
        let mut out = Vec::with_capacity(self.terms.len() + g.terms.len());
        let mut i = 0usize;
        let mut j = 0usize;
        while i < self.terms.len() && j < g.terms.len() {
            let t = g.terms[j];
            let gm = ctx.mul(t.m, mono)?;
            let c = sub_mod(0, m.mul(t.c, coeff), m.p);
            match ctx.cmp(self.terms[i].m, gm) {
                Ordering::Greater => {
                    out.push(self.terms[i]);
                    i += 1;
                }
                Ordering::Less => {
                    out.push(FTerm { m: gm, c });
                    j += 1;
                }
                Ordering::Equal => {
                    let sum = add_mod(self.terms[i].c, c, m.p);
                    if sum != 0 {
                        out.push(FTerm { m: gm, c: sum });
                    }
                    i += 1;
                    j += 1;
                }
            }
        }
        while i < self.terms.len() {
            out.push(self.terms[i]);
            i += 1;
        }
        while j < g.terms.len() {
            let t = g.terms[j];
            let gm = ctx.mul(t.m, mono)?;
            out.push(FTerm {
                m: gm,
                c: sub_mod(0, m.mul(t.c, coeff), m.p),
            });
            j += 1;
        }
        out.retain(|t| t.c != 0);
        Some(Self { terms: out })
    }

    fn sub(&self, other: &FastPoly, ctx: &MonoCtx, m: Mod) -> Option<Self> {
        self.sub_scaled(other, 0u64, 1, ctx, m)
    }

    fn spoly(&self, g: &FastPoly, ctx: &MonoCtx, m: Mod) -> Option<Self> {
        let (Some(a), Some(b)) = (self.lt(), g.lt()) else {
            return Some(Self::zero());
        };
        let l = ctx.lcm(a.m, b.m);
        let mf = ctx.quotient(l, a.m);
        let mg = ctx.quotient(l, b.m);
        // Basis polynomials are monic, so the usual leading-coefficient
        // inversion drops out; keep the general form for safety.
        let cf = if a.c == 1 { 1 } else { m.inv(a.c) };
        let cg = if b.c == 1 { 1 } else { m.inv(b.c) };
        let left = self.mul_monomial(mf, cf, ctx, m)?;
        let right = g.mul_monomial(mg, cg, ctx, m)?;
        left.sub(&right, ctx, m)
    }

    fn reduce_excluding(
        &self,
        basis: &[FastPoly],
        skip: Option<usize>,
        ctx: &MonoCtx,
        m: Mod,
    ) -> Option<Self> {
        if self.is_zero() {
            return Some(Self::zero());
        }
        // Sequential division with a moving head: irreducible leading terms
        // are appended to `rem`, reducible ones are cancelled by merging the
        // scaled basis multiple into `cur`. Two buffers are reused, so a step
        // allocates nothing and the trailing `remove(0)` shift is gone.
        let mut cur: Vec<FTerm> = self.terms.clone();
        let mut next: Vec<FTerm> = Vec::with_capacity(cur.len());
        let mut rem: Vec<FTerm> = Vec::with_capacity(cur.len());
        let mut head = 0usize;
        while head < cur.len() {
            let lt = cur[head];
            let mut hit = None;
            for (gi, g) in basis.iter().enumerate() {
                if Some(gi) == skip {
                    continue;
                }
                let Some(glt) = g.lt() else { continue };
                if ctx.divides(glt.m, lt.m) {
                    let mono = ctx.quotient(lt.m, glt.m);
                    let coeff = if glt.c == 1 {
                        lt.c
                    } else {
                        m.mul(lt.c, m.inv(glt.c))
                    };
                    hit = Some((g, mono, coeff));
                    break;
                }
            }
            match hit {
                None => {
                    rem.push(lt);
                    head += 1;
                }
                Some((g, mono, coeff)) => {
                    // cur[head..] - coeff * mono * g, merged in one pass.
                    next.clear();
                    let tail = &cur[head..];
                    let mut i = 0usize;
                    let mut j = 0usize;
                    while i < tail.len() && j < g.terms.len() {
                        let t = g.terms[j];
                        let gm = ctx.mul(t.m, mono)?;
                        let c = sub_mod(0, m.mul(t.c, coeff), m.p);
                        match ctx.cmp(tail[i].m, gm) {
                            Ordering::Greater => {
                                next.push(tail[i]);
                                i += 1;
                            }
                            Ordering::Less => {
                                next.push(FTerm { m: gm, c });
                                j += 1;
                            }
                            Ordering::Equal => {
                                let sum = add_mod(tail[i].c, c, m.p);
                                if sum != 0 {
                                    next.push(FTerm { m: gm, c: sum });
                                }
                                i += 1;
                                j += 1;
                            }
                        }
                    }
                    while i < tail.len() {
                        next.push(tail[i]);
                        i += 1;
                    }
                    while j < g.terms.len() {
                        let t = g.terms[j];
                        let gm = ctx.mul(t.m, mono)?;
                        next.push(FTerm {
                            m: gm,
                            c: sub_mod(0, m.mul(t.c, coeff), m.p),
                        });
                        j += 1;
                    }
                    std::mem::swap(&mut cur, &mut next);
                    head = 0;
                }
            }
        }
        cur.clear();
        cur.extend_from_slice(&rem);
        Some(Self { terms: cur })
    }

    fn from_poly(poly: &Poly<FpField>, ctx: &MonoCtx, m: Mod) -> Option<Self> {
        let mut terms = Vec::with_capacity(poly.len());
        for t in poly.terms.iter() {
            let mm = ctx.pack(&t.exp)?;
            terms.push(FTerm {
                m: mm,
                c: t.coeff % m.p,
            });
        }
        let mut out = Self { terms };
        out.normalize(ctx, m);
        Some(out)
    }

    fn to_poly(&self, ctx: &MonoCtx, nvars: usize, order: MonomialOrder, p: u64) -> Poly<FpField> {
        let field = FpField { p };
        let terms = self.terms.iter().map(|t| (ctx.unpack(t.m), t.c)).collect();
        Poly::from_terms(nvars, order, field, terms)
    }

    fn degree(&self, ctx: &MonoCtx) -> u64 {
        self.terms
            .iter()
            .map(|t| ctx.degree(t.m) as u64)
            .max()
            .unwrap_or(0)
    }
}

/// Open-addressing `packed monomial -> column` index.
///
/// The C/D blocks build one of these per Macaulay batch; a flat probe table
/// avoids the per-lookup hasher call and the indirection of `hashbrown` in
/// this allocation-heavy inner loop.
struct ColIndex {
    shift: u32,
    mask: usize,
    keys: Vec<Mono>,
    vals: Vec<u32>,
    used: Vec<bool>,
}

impl ColIndex {
    fn new(columns: &[Mono]) -> Self {
        let cap = (columns.len() * 2).next_power_of_two().max(16);
        let shift = 64 - cap.trailing_zeros();
        let mask = cap - 1;
        let mut out = Self {
            shift,
            mask,
            keys: vec![0; cap],
            vals: vec![0; cap],
            used: vec![false; cap],
        };
        for (i, &m) in columns.iter().enumerate() {
            let mut h = out.slot(m);
            while out.used[h] {
                h = (h + 1) & mask;
            }
            out.used[h] = true;
            out.keys[h] = m;
            out.vals[h] = i as u32;
        }
        out
    }

    #[inline(always)]
    fn slot(&self, m: Mono) -> usize {
        ((m.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> self.shift) as usize) & self.mask
    }

    #[inline(always)]
    fn get(&self, m: Mono) -> Option<u32> {
        let mut h = self.slot(m);
        loop {
            if !self.used[h] {
                return None;
            }
            if self.keys[h] == m {
                return Some(self.vals[h]);
            }
            h = (h + 1) & self.mask;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FastPair {
    sugar: u64,
    lcm_deg: u32,
    lcm: Mono,
    i: usize,
    j: usize,
}

impl PartialOrd for FastPair {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FastPair {
    fn cmp(&self, other: &Self) -> Ordering {
        self.sugar
            .cmp(&other.sugar)
            .then_with(|| self.lcm_deg.cmp(&other.lcm_deg))
            .then_with(|| self.lcm.cmp(&other.lcm))
            .then_with(|| self.i.cmp(&other.i))
            .then_with(|| self.j.cmp(&other.j))
    }
}

#[inline]
fn pair_key(i: usize, j: usize) -> (usize, usize) {
    if i < j {
        (i, j)
    } else {
        (j, i)
    }
}

struct FastF4 {
    ctx: MonoCtx,
    m: Mod,
    /// Montgomery domain for the packed `u32` C/D blocks (`None` for p == 2).
    mont: Option<Mont>,
    basis: Vec<FastPoly>,
    sugars: Vec<u64>,
    pending: BinaryHeap<Reverse<FastPair>>,
    zero_pairs: FastSet<(usize, usize)>,
}

impl FastF4 {
    fn new(ctx: MonoCtx, m: Mod) -> Self {
        Self {
            ctx,
            m,
            mont: Mont::new(m.p),
            basis: Vec::new(),
            sugars: Vec::new(),
            pending: BinaryHeap::new(),
            zero_pairs: fast_set(),
        }
    }

    #[inline]
    fn to_domain(&self, x: u32) -> u32 {
        match self.mont {
            Some(mont) => mont.to_domain(x),
            None => x,
        }
    }

    #[inline]
    fn from_domain(&self, x: u32) -> u32 {
        match self.mont {
            Some(mont) => mont.from_domain(x),
            None => x,
        }
    }

    #[inline]
    fn axpy(&self, dst: &mut [u32], src: &[u32], f: u32) {
        match self.mont {
            Some(mont) => mont_axpy(dst, src, f, &mont),
            None => plain_axpy(dst, src, f, self.m),
        }
    }

    /// Reciprocal of a domain pivot, in the same domain.
    fn domain_inv(&self, value: u32) -> u32 {
        match self.mont {
            Some(mont) => {
                let normal = mont.from_domain(value) as u64;
                let inv = self.m.inv(normal) as u32;
                mont.to_domain(inv)
            }
            None => self.m.inv(value as u64) as u32,
        }
    }

    fn chain_is_zero(&self, i: usize, j: usize, l: Mono) -> bool {
        for k in 0..self.basis.len() {
            if k == i || k == j {
                continue;
            }
            let Some(lm) = self.basis[k].lt() else {
                continue;
            };
            if !self.ctx.divides(lm.m, l) {
                continue;
            }
            if self.zero_pairs.contains(&pair_key(i, k))
                && self.zero_pairs.contains(&pair_key(k, j))
            {
                return true;
            }
        }
        false
    }

    fn add_pairs(&mut self, idx: usize) {
        let lmi = self.basis[idx].lt().expect("non-zero basis").m;
        for k in 0..idx {
            let lmk = self.basis[k].lt().expect("non-zero basis").m;
            let l = self.ctx.lcm(lmk, lmi);
            let key = pair_key(k, idx);
            if self.ctx.divide_coprime(lmk, lmi) || self.chain_is_zero(k, idx, l) {
                self.zero_pairs.insert(key);
                continue;
            }
            let sugar = self.sugars[k]
                .max(self.sugars[idx])
                .max(self.ctx.degree(l) as u64);
            self.pending.push(Reverse(FastPair {
                sugar,
                lcm_deg: self.ctx.degree(l),
                lcm: l,
                i: k,
                j: idx,
            }));
        }
    }

    fn insert_initial(&mut self, mut h: FastPoly) -> Option<()> {
        h = h.reduce_excluding(&self.basis, None, &self.ctx, self.m)?;
        if h.is_zero() {
            return Some(());
        }
        h.make_monic(self.m)?;
        let idx = self.basis.len();
        let sugar = h.degree(&self.ctx);
        self.basis.push(h);
        self.sugars.push(sugar);
        self.add_pairs(idx);
        Some(())
    }

    /// Dense Montgomery row, plus its first and last non-zero columns.
    ///
    /// Terms are sorted by the monomial order and the columns are sorted the
    /// same way, so the first term lands on the smallest column index and the
    /// last on the largest: both bounds come from the term list without a
    /// whole-row scan. Coefficients are converted once as they are stored.
    fn dense_row_domain(
        &self,
        row: &FastPoly,
        col_of: &ColIndex,
        nc: usize,
    ) -> Option<(Vec<u32>, usize, usize)> {
        if row.terms.is_empty() {
            return None;
        }
        let mut v = vec![0u32; nc];
        let mut first = usize::MAX;
        let mut last = 0usize;
        for t in row.terms.iter() {
            let c = col_of.get(t.m)? as usize;
            v[c] = self.to_domain(t.c as u32);
            if c < first {
                first = c;
            }
            if c > last {
                last = c;
            }
        }
        Some((v, first, last))
    }

    /// Dense Montgomery row of `mq * basis[gi]`, built from the basis terms
    /// directly so the sparse multiple is never materialised.
    fn dense_basis_multiple_domain(
        &self,
        gi: usize,
        mq: Mono,
        col_of: &ColIndex,
        nc: usize,
    ) -> Option<(Vec<u32>, usize, usize)> {
        let terms = &self.basis[gi].terms;
        if terms.is_empty() {
            return None;
        }
        let mut v = vec![0u32; nc];
        let mut first = usize::MAX;
        let mut last = 0usize;
        for t in terms.iter() {
            let mm = self.ctx.mul(t.m, mq)?;
            let c = col_of.get(mm)? as usize;
            v[c] = self.to_domain(t.c as u32);
            if c < first {
                first = c;
            }
            if c > last {
                last = c;
            }
        }
        Some((v, first, last))
    }

    #[inline]
    fn domain_mul(&self, a: u32, b: u32) -> u32 {
        match self.mont {
            Some(mont) => mont.mul(a, b),
            None => self.m.mul(a as u64, b as u64) as u32,
        }
    }

    fn reduce_batch(&mut self, batch: &[FastPair]) -> Option<bool> {
        let t_spoly = dbg_now();
        let mut s_rows: Vec<FastPoly> = Vec::with_capacity(batch.len());
        for pair in batch {
            let s = self.basis[pair.i].spoly(&self.basis[pair.j], &self.ctx, self.m)?;
            if s.is_zero() {
                self.zero_pairs.insert(pair_key(pair.i, pair.j));
            } else {
                s_rows.push(s);
            }
        }
        if dbg_now_enabled(t_spoly) {
            STAGES.with(|s| s.borrow_mut().batches += 1);
        }
        dbg_add(|s| &mut s.spoly, t_spoly);
        if s_rows.is_empty() {
            return Some(false);
        }

        // Symbolic preprocessing: one reducer row per reducible monomial.
        let t_pre = dbg_now();
        let mut columns: FastSet<Mono> = fast_set();
        let mut queue: Vec<Mono> = Vec::new();
        for row in s_rows.iter() {
            for t in row.terms.iter() {
                if columns.insert(t.m) {
                    queue.push(t.m);
                }
            }
        }
        // Reducers are kept as `(basis index, monomial quotient)`: the dense
        // row is built from the basis terms in one pass, skipping both the
        // intermediate sparse multiple and its allocation.
        let mut reducers: Vec<(usize, Mono)> = Vec::new();
        while let Some(mono) = queue.pop() {
            let mut chosen = None;
            for (gi, g) in self.basis.iter().enumerate() {
                if let Some(lt) = g.lt() {
                    if self.ctx.divides(lt.m, mono) {
                        chosen = Some((gi, lt.m));
                        break;
                    }
                }
            }
            let Some((gi, lm)) = chosen else { continue };
            let mq = self.ctx.quotient(mono, lm);
            for t in self.basis[gi].terms.iter() {
                let mm = self.ctx.mul(t.m, mq)?;
                if columns.insert(mm) {
                    queue.push(mm);
                }
            }
            reducers.push((gi, mq));
        }
        dbg_add(|s| &mut s.pre, t_pre);

        let t_build = dbg_now();
        let mut columns: Vec<Mono> = columns.into_iter().collect();
        // GRevLex order is (degree, reverse packed byte order): the sort can
        // use a key instead of the comparator closure at every probe.
        match self.ctx.order {
            MonomialOrder::GRevLex => {
                columns.zym_unstable_by_key(|&m| (std::cmp::Reverse(self.ctx.degree(m)), m))
            }
            _ => columns.zym_stable_by(|a, b| self.ctx.cmp(*b, *a)),
        }
        let nc = columns.len();
        // Flat open-addressing index: a packed-monomial hash + linear probe is
        // around three times faster than a `HashMap` here, and the build stage
        // is a quarter of the batch time.
        let col_of = ColIndex::new(&columns);

        // A: reducer rows, every pivot normalised to one and then converted to
        // the Montgomery domain. `pivot_last[c]` is the last non-zero column
        // of the pivot row, so the C/D updates stop at the active span.
        //
        // The rows are independent, but A/B on katsura-5 showed a pool
        // dispatch per batch costing more than the whole build: the stage is
        // ~0.25 ms of work and the workers park between batches, so the wake
        // alone outweighs the fan-out. Kept serial deliberately.
        let width = worker_width();
        let mut reducer_pivots: Vec<Option<Vec<u32>>> = vec![None; nc];
        let mut pivot_last: Vec<u32> = vec![0; nc];
        let mut pivot_cols: Vec<u32> = Vec::new();
        for &(gi, mq) in reducers.iter() {
            let (mut dense, pivot, last) = self.dense_basis_multiple_domain(gi, mq, &col_of, nc)?;
            // Reducer rows are monic multiples of monic basis elements, so the
            // pivot is one and no inversion is needed.
            if self.from_domain(dense[pivot]) != 1 {
                let inv = self.domain_inv(dense[pivot]);
                for v in dense[pivot..].iter_mut() {
                    *v = self.domain_mul(*v, inv);
                }
            }
            reducer_pivots[pivot] = Some(dense);
            pivot_last[pivot] = last as u32;
            pivot_cols.push(pivot as u32);
        }
        pivot_cols.sort_unstable();
        dbg_add(|s| &mut s.build, t_build);

        // B/C: clear every pivot column of the S rows using A. The AXPY is a
        // branchless Montgomery kernel (AVX2 on x86_64, scalar elsewhere).
        let t_c = dbg_now();
        let mut pending: Vec<(Vec<u32>, usize)> = Vec::with_capacity(s_rows.len());
        for row in s_rows.iter() {
            if let Some((dense, first, _last)) = self.dense_row_domain(row, &col_of, nc) {
                pending.push((dense, first));
            }
        }
        // Column-major: a reducer row is loaded once and applied to every S
        // row (the row-major order re-read a 270 KB reducer set for each row).
        // A reducer for column `c` has no terms in columns `< c`, so clearing
        // pivot columns in increasing order is equivalent to the row-major
        // sweep.
        let total_c_ops: usize = pivot_cols
            .iter()
            .map(|&c| {
                let c = c as usize;
                (pivot_last[c] as usize + 1 - c) * pending.len()
            })
            .sum();
        let c_parallel =
            width > 1 && pending.len() >= 2 * MIN_S_ROWS_PER_CHUNK && total_c_ops >= MIN_C_OPS;
        let c_width = usize::from(c_parallel) * width;
        self.clear_s_rows(
            &mut pending,
            &pivot_cols,
            &reducer_pivots,
            &pivot_last,
            c_width,
        );
        if debug_on() {
            let c_us = t_c
                .map(|t| t.elapsed().as_nanos() as f64 / 1e3)
                .unwrap_or(0.0);
            eprintln!(
                "f4 batch: s_rows={} reducers={} cols={} pivots={} cops={} c_par={c_parallel} c_us={c_us:.1}",
                s_rows.len(),
                reducers.len(),
                nc,
                pivot_cols.len(),
                total_c_ops
            );
        }
        let mut d_rows: Vec<Vec<u32>> = Vec::with_capacity(pending.len());
        for (dense, _) in pending {
            if dense.iter().any(|&v| v != 0) {
                d_rows.push(dense);
            }
        }
        dbg_add(|s| &mut s.cblock, t_c);

        // D: echelonise the non-pivot block.
        let t_d = dbg_now();
        let mut pivots: Vec<Option<Vec<u32>>> = vec![None; nc];
        let mut pivots_last: Vec<u32> = vec![0; nc];
        let mut additions: Vec<FastPoly> = Vec::new();
        for mut row in d_rows {
            let Some(first) = row.iter().position(|&v| v != 0) else {
                continue;
            };
            let mut last = row.iter().rposition(|&v| v != 0).expect("non-zero row");
            // `last` grows as pivot rows reach past the current span, so this
            // must be a while loop (a `for ..=last` range would freeze it).
            let mut c = first;
            while c <= last {
                if reducer_pivots[c].is_some() {
                    c += 1;
                    continue;
                }
                let Some(pr) = pivots[c].as_ref() else {
                    c += 1;
                    continue;
                };
                let f = row[c];
                if f != 0 {
                    let pl = pivots_last[c] as usize;
                    self.axpy(&mut row[c..=pl], &pr[c..=pl], f);
                    if pl > last {
                        last = pl;
                    }
                }
                c += 1;
            }
            let Some(pivot) = row.iter().position(|&v| v != 0) else {
                continue;
            };
            if self.from_domain(row[pivot]) != 1 {
                let inv = self.domain_inv(row[pivot]);
                for v in row[pivot..].iter_mut() {
                    *v = self.domain_mul(*v, inv);
                }
            }
            let lead = columns[pivot];
            if self.basis.iter().any(|g| {
                g.lt()
                    .map(|lt| self.ctx.divides(lt.m, lead))
                    .unwrap_or(false)
            }) {
                pivots_last[pivot] = row.iter().rposition(|&v| v != 0).unwrap_or(pivot) as u32;
                pivots[pivot] = Some(row);
                continue;
            }
            let terms: Vec<FTerm> = row
                .iter()
                .enumerate()
                .filter(|&(_, &v)| v != 0)
                .map(|(i, &c)| FTerm {
                    m: columns[i],
                    c: self.from_domain(c) as u64,
                })
                .collect();
            let last_nz = row.iter().rposition(|&v| v != 0).unwrap_or(pivot);
            pivots_last[pivot] = last_nz as u32;
            pivots[pivot] = Some(row);
            let mut poly = FastPoly { terms };
            poly.make_monic(self.m)?;
            poly = poly.reduce_excluding(&self.basis, None, &self.ctx, self.m)?;
            if poly.is_zero() {
                continue;
            }
            let mut already = false;
            for a in additions.iter() {
                if a.lt().map(|t| t.m) == poly.lt().map(|t| t.m) {
                    already = true;
                    break;
                }
            }
            if !already {
                additions.push(poly);
            }
        }
        dbg_add(|s| &mut s.dblock, t_d);

        let t_add = dbg_now();
        for mut h in additions {
            h = h.reduce_excluding(&self.basis, None, &self.ctx, self.m)?;
            if h.is_zero() {
                continue;
            }
            h.make_monic(self.m)?;
            if h.terms.len() == 1 && h.terms[0].m == 0 {
                self.basis.clear();
                self.basis.push(h);
                dbg_add(|s| &mut s.additions, t_add);
                return Some(true);
            }
            let idx = self.basis.len();
            let sugar = h.degree(&self.ctx);
            self.basis.push(h);
            self.sugars.push(sugar);
            self.add_pairs(idx);
        }
        dbg_add(|s| &mut s.additions, t_add);
        Some(false)
    }

    /// Clears every pivot column of the pending S rows in place.
    ///
    /// `width <= 1` runs the column-major sweep inline; `width > 1` partitions
    /// the rows over the persistent pool. Rows are independent, and each row
    /// sees the same ascending pivot-column order either way, so the result is
    /// byte-identical. Returns `true` when the work was distributed.
    fn clear_s_rows(
        &self,
        pending: &mut Vec<(Vec<u32>, usize)>,
        pivot_cols: &[u32],
        reducer_pivots: &[Option<Vec<u32>>],
        pivot_last: &[u32],
        width: usize,
    ) -> bool {
        if width <= 1 || pending.len() < 2 * MIN_S_ROWS_PER_CHUNK {
            // Serial path kept inline: this is the 1-thread baseline every
            // scoring leg measures, and a closure indirection here costs a
            // measurable slice of the sub-millisecond katsura-4/5 batches.
            for &c32 in pivot_cols.iter() {
                let c = c32 as usize;
                let pr = reducer_pivots[c].as_ref().expect("pivot column");
                let pl = pivot_last[c] as usize;
                for (dense, first) in pending.iter_mut() {
                    if *first > c {
                        continue;
                    }
                    let f = dense[c];
                    if f != 0 {
                        self.axpy(&mut dense[c..=pl], &pr[c..=pl], f);
                    }
                }
            }
            return false;
        }
        // Row-partitioned clearing: each worker owns an interleaved subset of
        // S rows and runs the same column-major sweep over it. The original
        // order is restored before the D block, which keeps the basis
        // insertion byte-identical.
        //
        // Rows are balanced by estimated AXPY work: a row's cost is the summed
        // span of the pivot columns at or after its leading column, and that
        // varies by more than an order of magnitude across a batch. Longest-
        // processing-time first onto the least-loaded chunk; ties break on the
        // chunk index, so the assignment is deterministic.
        let n_rows = pending.len();
        let n_chunks = width
            .min(MAX_C_CHUNKS)
            .max(1)
            .min(n_rows.div_ceil(MIN_S_ROWS_PER_CHUNK).max(1));
        let mut span = Vec::with_capacity(pivot_cols.len());
        for &c32 in pivot_cols.iter() {
            let c = c32 as usize;
            span.push(pivot_last[c] as usize + 1 - c);
        }
        let mut suffix = vec![0usize; span.len() + 1];
        for j in (0..span.len()).rev() {
            suffix[j] = suffix[j + 1] + span[j];
        }
        let mut plan: Vec<(usize, usize)> = pending
            .iter()
            .enumerate()
            .map(|(idx, (_, first))| {
                let j = pivot_cols.partition_point(|&c| (c as usize) < *first);
                (suffix[j], idx)
            })
            .collect();
        plan.zym_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut load = vec![0usize; n_chunks];
        let mut assign = vec![0usize; n_rows];
        for (work, idx) in plan.iter() {
            let mut best = 0usize;
            for k in 1..n_chunks {
                if load[k] < load[best] {
                    best = k;
                }
            }
            load[best] += *work;
            assign[*idx] = best;
        }
        let mut chunks: Vec<Option<(Vec<usize>, Vec<(Vec<u32>, usize)>)>> = (0..n_chunks)
            .map(|_| Some((Vec::new(), Vec::new())))
            .collect();
        for (idx, row) in pending.drain(..).enumerate() {
            let k = assign[idx];
            if let Some((order, rows)) = chunks[k].as_mut() {
                order.push(idx);
                rows.push(row);
            }
        }
        let chunks = std::sync::Mutex::new(chunks);
        let cleared: Vec<(Vec<usize>, Vec<(Vec<u32>, usize)>)> = zym_core::map(n_chunks, |k| {
            let (order, mut rows) = chunks
                .lock()
                .expect("F4 row chunk")
                .get_mut(k)
                .and_then(|slot| slot.take())
                .expect("F4 row chunk present");
            for &c32 in pivot_cols.iter() {
                let c = c32 as usize;
                let pr = reducer_pivots[c].as_ref().expect("pivot column");
                let pl = pivot_last[c] as usize;
                for (dense, first) in rows.iter_mut() {
                    if *first > c {
                        continue;
                    }
                    let f = dense[c];
                    if f != 0 {
                        self.axpy(&mut dense[c..=pl], &pr[c..=pl], f);
                    }
                }
            }
            (order, rows)
        });
        let mut restored: Vec<Option<(Vec<u32>, usize)>> = (0..n_rows).map(|_| None).collect();
        for (order, rows) in cleared {
            for (idx, row) in order.into_iter().zip(rows) {
                restored[idx] = Some(row);
            }
        }
        *pending = restored
            .into_iter()
            .map(|row| row.expect("cleared S row"))
            .collect();
        true
    }

    fn run(mut self) -> Option<Vec<Poly<FpField>>> {
        let t_run = dbg_now();
        while let Some(Reverse(first)) = self.pending.pop() {
            let mut batch = vec![first];
            let sugar = batch[0].sugar;
            while let Some(Reverse(next)) = self.pending.peek() {
                if next.sugar != sugar {
                    break;
                }
                batch.push(self.pending.pop().expect("peeked").0);
            }
            batch.retain(|p| {
                !self.zero_pairs.contains(&pair_key(p.i, p.j))
                    && !self.chain_is_zero(p.i, p.j, p.lcm)
            });
            if batch.is_empty() {
                continue;
            }
            if self.reduce_batch(&batch)? {
                let fast = interreduce_fast(self.basis, &self.ctx, self.m)?;
                let out = to_polys(fast, &self.ctx, self.m);
                dbg_dump();
                return Some(out);
            }
        }
        let fast = interreduce_fast(self.basis, &self.ctx, self.m)?;
        let out = to_polys(fast, &self.ctx, self.m);
        if let Some(t) = t_run {
            STAGES.with(|s| s.borrow_mut().reduce += t.elapsed().as_nanos());
        }
        dbg_dump();
        Some(out)
    }
}

/// `true` when a stage timer was started (i.e. debugging is on).
#[inline]
fn dbg_now_enabled(t: Option<std::time::Instant>) -> bool {
    t.is_some()
}

fn to_polys(basis: Vec<FastPoly>, ctx: &MonoCtx, m: Mod) -> Vec<Poly<FpField>> {
    basis
        .iter()
        .map(|poly| poly.to_poly(ctx, ctx.n, ctx.order, m.p))
        .collect()
}

fn interreduce_fast(mut basis: Vec<FastPoly>, ctx: &MonoCtx, m: Mod) -> Option<Vec<FastPoly>> {
    basis.retain(|poly| !poly.is_zero());
    let mut changed = true;
    while changed {
        changed = false;
        for poly in basis.iter_mut() {
            poly.make_monic(m);
        }
        let mut next: Vec<FastPoly> = Vec::with_capacity(basis.len());
        for i in 0..basis.len() {
            let mut r = basis[i].reduce_excluding(&basis, Some(i), ctx, m)?;
            if r.is_zero() {
                changed = true;
                continue;
            }
            r.make_monic(m);
            if r != basis[i] {
                changed = true;
            }
            next.push(r);
        }
        basis = next;
        if basis.is_empty() {
            break;
        }
    }
    basis.zym_stable_by(|a, b| {
        let am = a.lt().map(|t| t.m).unwrap_or(0);
        let bm = b.lt().map(|t| t.m).unwrap_or(0);
        ctx.cmp(am, bm)
    });
    Some(basis)
}

impl MonoCtx {
    #[inline]
    pub(crate) fn divide_coprime(&self, a: Mono, b: Mono) -> bool {
        for i in 0..self.n {
            if self.byte(a, i) != 0 && self.byte(b, i) != 0 {
                return false;
            }
        }
        true
    }
}

/// Runs the packed F4 fast path. Returns `None` when the input is outside the
/// supported shape (more than eight variables, exponents above 255, modulus
/// above 32 bits, or an exponent overflow during the computation).
pub fn try_f4_fast(gens: &[Poly<FpField>]) -> Option<Vec<Poly<FpField>>> {
    let Some(first) = gens.first() else {
        return Some(Vec::new());
    };
    let m = Mod::new(first.field.p)?;
    let ctx = MonoCtx::new(first.nvars, first.order)?;
    let mut run = FastF4::new(ctx, m);
    for g in gens {
        let f = FastPoly::from_poly(g, &ctx, m)?;
        run.insert_initial(f)?;
        if run.basis.len() == 1 && run.basis[0].terms.len() == 1 && run.basis[0].terms[0].m == 0 {
            dbg_dump();
            return Some(vec![run.basis[0].to_poly(
                &ctx,
                first.nvars,
                first.order,
                first.field.p,
            )]);
        }
    }
    run.run()
}

use zym_core::sort::ZymSort;
#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state >> 33
    }

    /// The SWAR `mul`/`divides` must agree with the byte-loop reference on
    /// every variable count and a large random sample, including overflow and
    /// non-divisibility cases.
    #[test]
    fn clear_s_rows_is_identical_on_one_and_many_workers() {
        let ctx = MonoCtx::new(4, MonomialOrder::GRevLex).unwrap();
        let m = Mod::new(998_244_353).unwrap();
        let f4 = FastF4::new(ctx, m);
        let nc = 19usize;
        let pivot_cols: Vec<u32> = (0..nc as u32).step_by(3).collect();
        let mut reducer_pivots: Vec<Option<Vec<u32>>> = vec![None; nc];
        let mut pivot_last = vec![0u32; nc];
        let mut state = 0xCAFE_F00D_u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as u32 % 998_244_353
        };
        for &c in pivot_cols.iter() {
            let c = c as usize;
            let last = (c + 3 + (c % 4)).min(nc - 1);
            let mut row = vec![0u32; nc];
            for (j, v) in row.iter_mut().enumerate().skip(c) {
                *v = f4.to_domain(next() % 1_000);
                if j == c {
                    *v = f4.to_domain(1);
                }
            }
            reducer_pivots[c] = Some(row);
            pivot_last[c] = last as u32;
        }
        let rows: Vec<(Vec<u32>, usize)> = (0..24)
            .map(|i| {
                let first = (i % 5) * 2;
                let mut dense = vec![0u32; nc];
                for (j, v) in dense.iter_mut().enumerate().skip(first) {
                    *v = f4.to_domain(next() % 1_000);
                    let _ = j;
                }
                (dense, first)
            })
            .collect();
        let mut serial = rows.clone();
        let mut parallel = rows.clone();
        assert!(!f4.clear_s_rows(&mut serial, &pivot_cols, &reducer_pivots, &pivot_last, 1,));
        assert!(f4.clear_s_rows(&mut parallel, &pivot_cols, &reducer_pivots, &pivot_last, 8,));
        assert_eq!(serial, parallel, "parallel C block changed the rows");
        assert!(
            serial.iter().zip(rows.iter()).any(|(a, b)| a.0 != b.0),
            "the clearing pass must actually modify rows"
        );
    }

    #[test]
    fn swar_monomial_ops_match_byte_loop() {
        let mut state = 0x5eed_1234_9abc_def1u64;
        for n in 1..=8usize {
            for _ in 0..20_000 {
                let mut a = 0u64;
                let mut b = 0u64;
                for i in 0..n {
                    let ea = lcg(&mut state) % 256;
                    let eb = lcg(&mut state) % 256;
                    a |= ea << (8 * i);
                    b |= eb << (8 * i);
                }
                // mul: reference is the byte loop with overflow.
                let mut want_mul = Some(0u64);
                for i in 0..n {
                    let s = (a >> (8 * i) & 0xff) + (b >> (8 * i) & 0xff);
                    if s > 0xff {
                        want_mul = None;
                        break;
                    }
                    want_mul = Some(want_mul.unwrap() | (s << (8 * i)));
                }
                // divides: reference is per-byte `<=`.
                let want_div = (0..n).all(|i| (a >> (8 * i) & 0xff) <= (b >> (8 * i) & 0xff));
                for ctx in [MonoCtx::new(n, MonomialOrder::GRevLex).unwrap()] {
                    assert_eq!(ctx.mul(a, b), want_mul, "n={n} a={a:x} b={b:x}");
                    assert_eq!(ctx.divides(a, b), want_div, "n={n} a={a:x} b={b:x}");
                }
            }
        }
    }

    /// The packed GRevLex comparison must agree with the definition: degree
    /// first, then reverse-lex (larger later variable wins toward *smaller*).
    #[test]
    fn packed_grevlex_matches_reference() {
        let mut state = 0xabcdef_0123_4567u64;
        for n in 1..=8usize {
            let ctx = MonoCtx::new(n, MonomialOrder::GRevLex).unwrap();
            for _ in 0..20_000 {
                let mut a = 0u64;
                let mut b = 0u64;
                for i in 0..n {
                    a |= (lcg(&mut state) % 5) << (8 * i);
                    b |= (lcg(&mut state) % 5) << (8 * i);
                }
                let da: u32 = (0..n).map(|i| (a >> (8 * i) & 0xff) as u32).sum();
                let db: u32 = (0..n).map(|i| (b >> (8 * i) & 0xff) as u32).sum();
                let want = match da.cmp(&db) {
                    std::cmp::Ordering::Equal => {
                        let mut ord = std::cmp::Ordering::Equal;
                        for i in (0..n).rev() {
                            let ea = a >> (8 * i) & 0xff;
                            let eb = b >> (8 * i) & 0xff;
                            match ea.cmp(&eb) {
                                std::cmp::Ordering::Equal => {}
                                std::cmp::Ordering::Greater => {
                                    ord = std::cmp::Ordering::Less;
                                    break;
                                }
                                std::cmp::Ordering::Less => {
                                    ord = std::cmp::Ordering::Greater;
                                    break;
                                }
                            }
                        }
                        ord
                    }
                    other => other,
                };
                assert_eq!(ctx.cmp(a, b), want, "n={n} a={a:x} b={b:x}");
            }
        }
    }

    /// The keyed GRevLex column sort must produce exactly the comparator
    /// order used by the generic path.
    #[test]
    fn keyed_grevlex_sort_matches_comparator() {
        let mut state = 0x1234_5678_9abc_def0u64;
        for n in 1..=8usize {
            let ctx = MonoCtx::new(n, MonomialOrder::GRevLex).unwrap();
            let mut v: Vec<Mono> = (0..500)
                .map(|_| {
                    let mut m = 0u64;
                    for i in 0..n {
                        m |= (lcg(&mut state) % 6) << (8 * i);
                    }
                    m
                })
                .collect();
            let mut keyed = v.clone();
            keyed.sort_unstable_by_key(|&m| (std::cmp::Reverse(ctx.degree(m)), m));
            v.sort_by(|a, b| ctx.cmp(*b, *a));
            assert_eq!(keyed, v, "n={n}");
        }
    }
}
