//! Deterministic 64-bit primality testing and prime generation used by the
//! multi-modular GCD and linear-algebra pipelines.
//!
//! The Miller–Rabin witness set below is the standard deterministic set for
//! `n < 2^64` (Jaeschke / Sorenson–Webster), so no probabilistic retries are
//! needed.

#[inline]
pub fn mul_mod_u64(a: u64, b: u64, m: u64) -> u64 {
    ((a as u128 * b as u128) % (m as u128)) as u64
}

pub fn pow_mod_u64(mut base: u64, mut exp: u64, m: u64) -> u64 {
    if m == 1 {
        return 0;
    }
    base %= m;
    let mut acc = 1u64;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mul_mod_u64(acc, base, m);
        }
        base = mul_mod_u64(base, base, m);
        exp >>= 1;
    }
    acc
}

/// Deterministic primality test for every `u64`.
pub fn is_prime_u64(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for p in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        if n == p {
            return true;
        }
        if n % p == 0 {
            return false;
        }
    }
    let d = n - 1;
    let s = d.trailing_zeros();
    let d = d >> s;
    // Deterministic witnesses for the full 64-bit range.
    for a in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        let mut x = pow_mod_u64(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        let mut composite = true;
        for _ in 1..s {
            x = mul_mod_u64(x, x, n);
            if x == n - 1 {
                composite = false;
                break;
            }
        }
        if composite {
            return false;
        }
    }
    true
}

/// Smallest prime `>= n` (with `next_prime(0) = 2`).
pub fn next_prime(n: u64) -> u64 {
    if n <= 2 {
        return 2;
    }
    let mut cand = if n % 2 == 0 { n + 1 } else { n };
    while !is_prime_u64(cand) {
        cand += 2;
    }
    cand
}

/// Largest prime `<= n`, or `None` for `n < 2`.
pub fn prev_prime(n: u64) -> Option<u64> {
    if n < 2 {
        return None;
    }
    if n == 2 {
        return Some(2);
    }
    let mut cand = if n % 2 == 0 { n - 1 } else { n };
    loop {
        if is_prime_u64(cand) {
            return Some(cand);
        }
        if cand <= 3 {
            return Some(2);
        }
        cand -= 2;
    }
}

/// Primitive root of the multiplicative group of prime `p`.
pub fn primitive_root(p: u64) -> u64 {
    if p == 2 {
        return 1;
    }
    let mut factors = Vec::new();
    let mut phi = p - 1;
    let mut d = 2u64;
    while d * d <= phi {
        if phi % d == 0 {
            factors.push(d);
            while phi % d == 0 {
                phi /= d;
            }
        }
        d += if d == 2 { 1 } else { 2 };
    }
    if phi > 1 {
        factors.push(phi);
    }
    'outer: for g in 2..p {
        for &q in &factors {
            if pow_mod_u64(g, (p - 1) / q, p) == 1 {
                continue 'outer;
            }
        }
        return g;
    }
    2
}

/// Generates `count` distinct primes descending from `start`, using
/// `start - 1` as the initial upper bound.
///
/// The result is cached per thread by `start`: the modular GCD and
/// multi-modular linear-algebra pipelines request the same batch once per
/// operation, and regenerating it with Miller–Rabin would dominate small
/// symbolic solves.
pub fn descending_primes(start: u64, count: usize) -> Vec<u64> {
    std::thread_local! {
        static CACHE: std::cell::RefCell<Vec<(u64, Vec<u64>)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, list)) = cache.iter().find(|(cached, _)| *cached == start) {
            if list.len() >= count {
                return list[..count].to_vec();
            }
        }
        let mut out = Vec::with_capacity(count.max(8));
        let mut cur = start.saturating_sub(1);
        while out.len() < count {
            match prev_prime(cur) {
                Some(p) => {
                    out.push(p);
                    cur = p - 1;
                }
                None => break,
            }
        }
        match cache.iter_mut().find(|(cached, _)| *cached == start) {
            Some((_, list)) => *list = out.clone(),
            None => cache.push((start, out.clone())),
        }
        out
    })
}

/// Generates `count` distinct primes ascending from `start`, skipping any
/// prime present in `skip`.
pub fn ascending_primes(start: u64, count: usize, skip: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(count);
    let mut cand = next_prime(start);
    while out.len() < count {
        if !skip.contains(&cand) {
            out.push(cand);
        }
        cand = next_prime(cand + 1);
    }
    out
}

/// A batch of 30-bit primes suitable for word-sized multi-modular work. The
/// sequence is deterministic and starts just below `2^30`.
pub fn primes_30bit(count: usize) -> Vec<u64> {
    descending_primes(1u64 << 30, count)
}

/// FLINT's `NMOD_MAT_OPTIMAL_MODULUS_BITS`: scalar CPU LU/solve uses 59-bit
/// primes, roughly halving the prime count versus 30-bit primes.
pub const NMOD_MAT_OPTIMAL_MODULUS_BITS: u32 = 59;

/// Largest 59-bit prime considered (the generator descends from it).
pub const MODULUS_59BIT_TOP: u64 = 1u64 << NMOD_MAT_OPTIMAL_MODULUS_BITS;

/// A batch of 59-bit primes for scalar CPU modular linear algebra.
pub fn primes_59bit(count: usize) -> Vec<u64> {
    descending_primes(MODULUS_59BIT_TOP, count)
}

/// Cached deterministic 59-bit prime list. Multi-modular det/solve call this
/// once per operation; generating the list with Miller–Rabin every time would
/// dominate small matrices.
pub fn primes_59bit_cached() -> &'static [u64] {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Vec<u64>> = OnceLock::new();
    CACHE.get_or_init(|| primes_59bit(128)).as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primality() {
        assert!(is_prime_u64(2));
        assert!(is_prime_u64(998_244_353));
        assert!(!is_prime_u64(1_000_000_000));
        assert!(is_prime_u64(18_446_744_073_709_551_557));
    }

    #[test]
    fn neighbours() {
        assert_eq!(next_prime(100), 101);
        assert_eq!(prev_prime(100), Some(97));
        assert_eq!(prev_prime(2), Some(2));
        assert_eq!(next_prime(0), 2);
    }

    #[test]
    fn thirty_bit_batch_is_prime_and_distinct() {
        let ps = primes_30bit(16);
        assert_eq!(ps.len(), 16);
        for (i, &p) in ps.iter().enumerate() {
            assert!(p < (1u64 << 30));
            assert!(is_prime_u64(p));
            for &q in &ps[..i] {
                assert_ne!(p, q);
            }
        }
    }

    #[test]
    fn fifty_nine_bit_batch_is_prime_and_distinct() {
        let ps = primes_59bit(16);
        assert_eq!(ps.len(), 16);
        for (i, &p) in ps.iter().enumerate() {
            assert!(p < (1u64 << 59));
            assert_eq!(64 - p.leading_zeros(), 59, "prime {p} must be 59-bit");
            assert!(is_prime_u64(p));
            for &q in &ps[..i] {
                assert_ne!(p, q);
            }
        }
    }

    #[test]
    fn primitive_roots() {
        for &p in &[3u64, 5, 17, 998_244_353] {
            let g = primitive_root(p);
            assert!(g > 1 && g < p);
            assert_eq!(pow_mod_u64(g, p - 1, p), 1);
        }
    }
}
