//! Poly-level access to the FLINT `fft_small`-style 50-bit FMA NTT.
//!
//! The kernel and the chunked `Natural`/`Integer` multiplier live in
//! `zym_core::coeff::sd_ntt` (zym-core cannot depend on zym-poly, which owns
//! the transform tables). This module re-exports them next to the FFT router
//! and keeps the prime table in `primes.rs` verified against the shared one.
//!
//! The multiplier is not wired into `BigVal::mul`: with malachite-nz 0.15 the
//! 50-bit f64 NTT is ~4-6x slower at 16 kbit-1 Mbit on this host, so the exact
//! fallback stays authoritative.

use zym_core::{Arena, Coeff8};

/// Minimum operand length for the 50-bit NTT polynomial multiplier; below it
/// Kronecker substitution is faster (measured crossover at ~1400 terms, see
/// the r6 report).
pub const UNIVAR_SD_NTT_MIN_LEN: usize = 1000;

use crate::fft::primes::NttPrime30;

pub use zym_core::coeff::sd_ntt::{
    convolve_residues, integer_mul_ntt, natural_mul_ntt, ntt_forward, ntt_inverse, sd_primes,
    SdPrime, BIGINT_NTT_MIN_BITS, SD_PRIMES,
};

use crate::mpoly::MPoly;

/// Densifies a one-variable `MPoly` of inline coefficients.
fn densify_univar(p: &MPoly) -> Option<(Vec<i64>, usize)> {
    let ctx = &p.ctx;
    let mask = ctx.field_mask();
    let shift = ctx.slot_shift(ctx.var_field[0]);
    let mut maxe = 0usize;
    for i in 0..p.len() {
        maxe = maxe.max(((p.exps[i] >> shift) & mask) as usize);
    }
    let mut dense = vec![0i64; maxe + 1];
    let mut seen = vec![false; maxe + 1];
    for i in 0..p.len() {
        let e = ((p.exps[i] >> shift) & mask) as usize;
        if seen[e] {
            return None;
        }
        seen[e] = true;
        dense[e] = p.coeffs[i].as_small_int()?;
    }
    Some((dense, maxe))
}

/// Minimum operand length for the exact single-prime 30-bit NTT path.
/// A/B: len 100 is faster through Kronecker, len 500/2000 through this path.
pub const UNIVAR_ZP_NTT_MIN_LEN: usize = 256;

/// Densifies a one-variable polynomial into residue coefficients for a 30-bit
/// NTT, returning `(dense, max_degree, max_abs_coefficient)`. Duplicate
/// exponents are added; inline coefficients below the prime are reduced with a
/// sign adjustment instead of a division.
fn dense_residues(p: &MPoly, pmod: u32) -> Option<(Vec<u32>, usize, u64)> {
    let ctx = &p.ctx;
    let mask = ctx.field_mask();
    let sh = ctx.slot_shift(ctx.var_field[0]);
    let mut maxe = 0usize;
    for i in 0..p.len() {
        let e = ((p.exps[i] >> sh) & mask) as usize;
        maxe = maxe.max(e);
    }
    let mut dense = vec![0u32; maxe + 1];
    let mut max_abs = 0u64;
    let pm64 = pmod as u64;
    for i in 0..p.len() {
        let e = ((p.exps[i] >> sh) & mask) as usize;
        let c = p.coeffs[i].as_small_int()?;
        let a = c.unsigned_abs();
        max_abs = max_abs.max(a);
        let r = if a < pm64 {
            if c >= 0 {
                c as u32
            } else {
                pmod - a as u32
            }
        } else {
            c.rem_euclid(pmod as i64) as u32
        };
        let slot = &mut dense[e];
        let s = *slot as u64 + r as u64;
        *slot = if s >= pm64 {
            (s - pm64) as u32
        } else {
            s as u32
        };
    }
    Some((dense, maxe, max_abs))
}

/// Exact one-variable product through a single 30-bit NTT prime.
///
/// Valid when `2 * min_len * max|a| * max|b| < p`: every true coefficient is
/// then below `p/2`, so the symmetric residue of the modular convolution is
/// the exact integer. The 1024/4096-point AVX2 transform is 1.5–3x faster
/// than both the 50-bit f64 NTT and Kronecker substitution at these lengths.
pub fn mul_univar_zp_ntt_small(a: &MPoly, b: &MPoly) -> Option<MPoly> {
    let ctx = &a.ctx;
    if ctx.nvars != 1 || b.ctx.nvars != 1 || ctx != &b.ctx {
        return None;
    }
    if ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return None;
    }
    if a.len().min(b.len()) < UNIVAR_ZP_NTT_MIN_LEN {
        return None;
    }
    let p: u32 = 998_244_353;
    let (da, dega, max_a) = dense_residues(a, p)?;
    let (db, degb, max_b) = dense_residues(b, p)?;
    let need = dega + degb + 1;
    if need > (1 << 24) {
        return None;
    }
    if max_a == 0 || max_b == 0 {
        return Some(MPoly::with_capacity(ctx.clone(), 0));
    }
    let bound = (da.len().min(db.len()) as u128)
        .checked_mul(max_a as u128)?
        .checked_mul(max_b as u128)?;
    if 2 * bound >= p as u128 {
        return None;
    }
    let prime = NttPrime30::by_p(p)?;
    if need > prime.max_len() {
        return None;
    }
    let conv = crate::fft::ntt30::convolve_univariate(&da, &db, prime);
    let shift = ctx.slot_shift(ctx.var_field[0]);
    let deg_slot = ctx.degree_slot();
    let mut out = MPoly::with_capacity(ctx.clone(), need);
    let half = p / 2;
    for k in (0..need).rev() {
        let r = conv[k];
        let v: i128 = if r > half {
            r as i128 - p as i128
        } else {
            r as i128
        };
        if v == 0 {
            continue;
        }
        let mut word = (k as u64) << shift;
        if let Some(slot) = deg_slot {
            word |= (k as u64) << ctx.slot_shift(slot);
        }
        out.exps.push(word);
        out.coeffs.push(Coeff8::from_small_int_const(v as i64));
    }
    out.normalize_empty_safe();
    Some(out)
}

/// Exact one-variable integer polynomial product through the 50-bit f64 NTTs
/// (one prime when the convolution bound fits, two otherwise).
///
/// This is the polynomial-level counterpart of the big-integer multiplier and
/// is A/B-tested against Kronecker substitution in the r6 report.
pub fn mul_univar_sd_ntt(a: &MPoly, b: &MPoly, arena: &Arena) -> Option<MPoly> {
    let ctx = &a.ctx;
    if ctx.nvars != 1 || b.ctx.nvars != 1 || ctx != &b.ctx {
        return None;
    }
    if ctx.words_per_exp != 1 || b.ctx.words_per_exp != 1 {
        return None;
    }
    if a.len().min(b.len()) < crate::mul::univar_ks::UNIVAR_KS_MIN_LEN {
        return None;
    }
    let req = ctx.required_bits_for_sums(&a.max_per_var(), &b.max_per_var());
    if req > ctx.bits {
        return mul_univar_sd_ntt(&a.repack(req), &b.repack(req), arena);
    }
    let (da, dega) = densify_univar(a)?;
    let (db, degb) = densify_univar(b)?;
    let need = dega + degb + 1;
    if need as u128 > 4 * (a.len() + b.len()) as u128 {
        return None;
    }
    let max_a = da.iter().map(|&c| c.unsigned_abs()).max().unwrap_or(0) as u128;
    let max_b = db.iter().map(|&c| c.unsigned_abs()).max().unwrap_or(0) as u128;
    let bound = (da.len().min(db.len()) as u128)
        .saturating_mul(max_a)
        .saturating_mul(max_b);
    if max_a == 0 || max_b == 0 {
        return Some(MPoly::with_capacity(ctx.clone(), 0));
    }
    let n = need.next_power_of_two();
    let primes = sd_primes();
    let p0 = &primes[0];
    if (n as u64) > (1u64 << p0.v2) {
        return None;
    }
    let to_res = |coeffs: &[i64], p: u64| -> Vec<u64> {
        // Inline coefficients are i64 and the SD primes are ~50 bits, so the
        // usual case needs no division at all; only out-of-range values fall
        // back to `rem_euclid`.
        let pi = p as i64;
        coeffs
            .iter()
            .map(|&c| {
                let a = c.unsigned_abs();
                if a < p {
                    if c >= 0 {
                        c as u64
                    } else {
                        p - a
                    }
                } else {
                    c.rem_euclid(pi) as u64
                }
            })
            .collect()
    };
    let sym = |r: u64, p: u64| -> i128 {
        if r > p / 2 {
            r as i128 - p as i128
        } else {
            r as i128
        }
    };

    let digits: Vec<i128> = if 2 * bound < p0.p as u128 {
        let ra = to_res(&da, p0.p);
        let rb = to_res(&db, p0.p);
        let conv = convolve_residues(&ra, &rb, p0);
        conv.iter().map(|&r| sym(r, p0.p)).collect()
    } else {
        let p1 = &primes[1];
        if 2 * bound >= p0.p as u128 * p1.p as u128 {
            return None;
        }
        let c0 = convolve_residues(&to_res(&da, p0.p), &to_res(&db, p0.p), p0);
        let c1 = convolve_residues(&to_res(&da, p1.p), &to_res(&db, p1.p), p1);
        // Garner CRT; `p0 * p1 < 2^100` and the true digit fits i64.
        let inv = {
            // inverse of p0 mod p1 via Fermat (both prime)
            let mut acc = 1u128;
            let mut base = (p0.p % p1.p) as u128;
            let mut e = p1.p - 2;
            let m = p1.p as u128;
            while e > 0 {
                if e & 1 == 1 {
                    acc = acc * base % m;
                }
                base = base * base % m;
                e >>= 1;
            }
            acc
        };
        let m1 = p1.p as u128;
        let mut out = Vec::with_capacity(need);
        for i in 0..need {
            let r0 = c0[i] as u128;
            let r1 = c1[i] as u128;
            let diff = (r1 + m1 - r0 % m1) % m1;
            let t = diff * inv % m1;
            let value = r0 + p0.p as u128 * t;
            let p_all = p0.p as u128 * m1;
            let signed = if value > p_all / 2 {
                value as i128 - p_all as i128
            } else {
                value as i128
            };
            out.push(signed);
        }
        out
    };

    let shift = ctx.slot_shift(ctx.var_field[0]);
    let deg_slot = ctx.degree_slot();
    let mut out = MPoly::with_capacity(ctx.clone(), 0);
    out.coeffs.reserve(need);
    out.exps.reserve(need);
    for (k, &value) in digits.iter().enumerate().rev() {
        if value == 0 {
            continue;
        }
        let mut word = (k as u64) << shift;
        if let Some(slot) = deg_slot {
            word |= (k as u64) << ctx.slot_shift(slot);
        }
        out.exps.push(word);
        out.coeffs
            .push(Coeff8::from_i128(value, &arena.big_for(ctx.region)));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::primes::FLINT_FFT_SMALL_PRIMES;

    fn poly_fixture(ctx: &crate::ctx::MPolyCtx, len: usize, seed: u64, arena: &Arena) -> MPoly {
        let mut state = seed;
        let mut p = MPoly::new(ctx.clone());
        for i in 0..len {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let c = ((state >> 33) as i64 % 101) - 50;
            p.push_term(&ctx.pack(&[i as u64]), Coeff8::from_small_int_const(c));
        }
        p.normalize(arena);
        p
    }

    /// A/B of the 50-bit NTT polynomial multiplier against Kronecker
    /// substitution on the `univar_mul_z` fixtures. Run with
    /// `cargo test -p zym-poly --release --lib -- --ignored --nocapture
    /// univar_sd_ntt_vs_ks`.
    #[test]
    #[ignore]
    fn univar_sd_ntt_vs_ks() {
        let arena = Arena::new(1024);
        for len in [500usize, 800, 1000, 1200, 1500, 2000, 3000, 4000] {
            let deg = 2 * len as u64 - 2;
            let base = crate::ctx::MPolyCtx::new(1, crate::ctx::Ordering::DegRevLex);
            let bits = base.bits_for_max(&[deg]);
            let ctx = crate::ctx::MPolyCtx::with_bits(1, crate::ctx::Ordering::DegRevLex, bits);
            let a = poly_fixture(&ctx, len, 0xC0FF_EE00, &arena);
            let b = poly_fixture(&ctx, len, 0xC0FF_EE01, &arena);
            let ks = crate::mul::univar_ks::mul_univar_ks(&a, &b, &arena).expect("KS applies");
            let ntt = mul_univar_sd_ntt(&a, &b, &arena).expect("sd_ntt applies");
            assert_eq!(ks.exps, ntt.exps, "len={len} exponents");
            assert_eq!(ks.coeffs.len(), ntt.coeffs.len(), "len={len} length");
            for (x, y) in ks.coeffs.iter().zip(ntt.coeffs.iter()) {
                assert!(
                    x.content_eq(*y, &arena.big_for(ctx.region)),
                    "len={len} coefficient"
                );
            }
            let time = |f: &dyn Fn() -> Option<MPoly>| {
                let mut best = f64::INFINITY;
                for _ in 0..10 {
                    let t = std::time::Instant::now();
                    let out = f();
                    let dt = t.elapsed().as_secs_f64() * 1e3;
                    std::hint::black_box(out.map(|p| p.len()));
                    if dt < best {
                        best = dt;
                    }
                }
                best
            };
            let t_ks = time(&|| crate::mul::univar_ks::mul_univar_ks(&a, &b, &arena));
            let t_ntt = time(&|| mul_univar_sd_ntt(&a, &b, &arena));
            eprintln!("len={len} KS={t_ks:.4} ms sd_ntt={t_ntt:.4} ms");
        }
    }

    /// `primes.rs` predates the shared table; keep the two in lockstep.
    #[test]
    fn local_prime_table_matches_shared_table() {
        assert_eq!(FLINT_FFT_SMALL_PRIMES.len(), SD_PRIMES.len());
        for (local, shared) in FLINT_FFT_SMALL_PRIMES.iter().zip(SD_PRIMES.iter()) {
            assert_eq!(local.p, shared.p);
            assert_eq!(local.v2, shared.v2);
            assert_eq!(local.odd, shared.odd);
        }
        for spec in sd_primes() {
            assert_ne!(spec.root, 0);
        }
    }

    #[test]
    fn primes_have_full_order_roots() {
        for spec in sd_primes().iter() {
            assert_eq!(pow_mod_test(spec.root, spec.p - 1, spec.p), 1);
            let mut odd = spec.odd;
            let mut d = 2u64;
            while d * d <= odd {
                if odd % d == 0 {
                    assert_ne!(pow_mod_test(spec.root, (spec.p - 1) / d, spec.p), 1);
                    while odd % d == 0 {
                        odd /= d;
                    }
                }
                d += 1;
            }
            if odd > 1 {
                assert_ne!(pow_mod_test(spec.root, (spec.p - 1) / odd, spec.p), 1);
            }
            assert_ne!(pow_mod_test(spec.root, (spec.p - 1) / 2, spec.p), 1);
        }
    }

    fn pow_mod_test(mut base: u64, mut exp: u64, p: u64) -> u64 {
        let mut acc = 1u64 % p;
        base %= p;
        while exp > 0 {
            if exp & 1 == 1 {
                acc = ((acc as u128 * base as u128) % p as u128) as u64;
            }
            base = ((base as u128 * base as u128) % p as u128) as u64;
            exp >>= 1;
        }
        acc
    }

    #[test]
    fn ntt_roundtrip_and_convolution() {
        let prime = &sd_primes()[0];
        let n = 1024usize;
        let mut state = 0xdead_beefu64;
        let orig: Vec<f64> = (0..n)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                (state % prime.p) as f64
            })
            .collect();
        let mut buf = orig.clone();
        ntt_forward(&mut buf, prime);
        ntt_inverse(&mut buf, prime);
        assert_eq!(buf, orig, "forward/inverse roundtrip");

        let a: Vec<u64> = (0..37)
            .map(|i| (i as u64 * 1_000_003 + 7) % prime.p)
            .collect();
        let b: Vec<u64> = (0..45)
            .map(|i| (i as u64 * 999_983 + 11) % prime.p)
            .collect();
        let got = convolve_residues(&a, &b, prime);
        for k in 0..a.len() + b.len() - 1 {
            let mut want = 0u128;
            for i in 0..a.len() {
                if k >= i && k - i < b.len() {
                    want += a[i] as u128 * b[k - i] as u128;
                }
            }
            assert_eq!(got[k] as u128, want % prime.p as u128, "coefficient {k}");
        }
    }

    #[test]
    fn natural_mul_matches_malachite() {
        use malachite_nz::natural::Natural;
        let mut state = 0x5eed_1234u64;
        for bits in [BIGINT_NTT_MIN_BITS as usize + 128, 65_536, 131_072] {
            let mk = |seed: u64| {
                let mut s = seed;
                let mut bytes = vec![0u8; bits / 8];
                for byte in bytes.iter_mut() {
                    s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
                    *byte = (s >> 33) as u8;
                }
                Natural::from_owned_limbs_asc(
                    bytes
                        .chunks(core::mem::size_of::<u64>())
                        .map(|c| {
                            let mut v = 0u128;
                            for (i, &b) in c.iter().enumerate() {
                                v |= (b as u128) << (8 * i);
                            }
                            v as u64
                        })
                        .collect(),
                )
            };
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let a = mk(state);
            let b = mk(state.wrapping_mul(17));
            let want = &a * &b;
            let got = natural_mul_ntt(&a, &b).expect("above threshold");
            assert_eq!(got, want, "bits={bits}");
        }
    }

    #[test]
    fn integer_sign_handling() {
        use malachite_nz::integer::Integer;
        use malachite_nz::natural::Natural;
        // 600 scaled limbs plus a high set limb: comfortably above 15 kbit.
        let mut limbs = vec![0x9E37_79B9_7F4A_7C15u64; 600];
        limbs.push(0x1234_5678);
        let big = Natural::from_owned_limbs_asc(limbs);
        let neg = -Integer::from(big.clone());
        let pos = Integer::from(big);
        let want = &neg * &pos;
        let got = integer_mul_ntt(&neg, &pos).expect("eligible");
        assert_eq!(got, want);
    }
}

#[cfg(test)]
mod ks_packing_tests {
    use super::*;
    use crate::ctx::{MPolyCtx, Ordering};

    fn build(ctx: &MPolyCtx, coeffs: &[i64], arena: &Arena) -> MPoly {
        let mut p = MPoly::new(ctx.clone());
        for (i, &c) in coeffs.iter().enumerate() {
            p.push_term(&ctx.pack(&[i as u64]), Coeff8::from_small_int_const(c));
        }
        p.normalize(arena);
        p
    }

    /// The signed Kronecker packing used to be off for negative coefficients;
    /// every coefficient must match the naive convolution exactly.
    #[test]
    fn ks_matches_naive_convolution() {
        let arena = Arena::new(512);
        for ord in [Ordering::Lex, Ordering::DegRevLex] {
            for len in [32usize, 100] {
                let base = MPolyCtx::new(1, ord);
                let bits = base.bits_for_max(&[(2 * len - 2) as u64]);
                let ctx = MPolyCtx::with_bits(1, ord, bits);
                let mut state = 0x1234_5678u64 ^ len as u64;
                let mut gen = || {
                    let mut v = Vec::with_capacity(len);
                    for _ in 0..len {
                        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                        v.push(((state >> 33) as i64 % 101) - 50);
                    }
                    v
                };
                let ca = gen();
                let cb = gen();
                let a = build(&ctx, &ca, &arena);
                let b = build(&ctx, &cb, &arena);
                let mut want = vec![0i64; 2 * len - 1];
                for i in 0..len {
                    for j in 0..len {
                        want[i + j] += ca[i] * cb[j];
                    }
                }
                let ks = crate::mul::univar_ks::mul_univar_ks(&a, &b, &arena).expect("KS");
                let shift = ctx.slot_shift(ctx.var_field[0]);
                let mask = ctx.field_mask();
                for i in 0..ks.len() {
                    let deg = ((ks.exps[i] >> shift) & mask) as usize;
                    assert_eq!(
                        ks.coeffs[i].as_small_int().unwrap(),
                        want[deg],
                        "order={ord:?} len={len} degree={deg}"
                    );
                }
            }
        }
    }
}
