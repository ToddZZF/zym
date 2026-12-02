//! Exact linear system solvers: Cramer, fraction-free LU, multi-modular CRT +
//! rational reconstruction, and Dixon's `p`-adic lifting.

use malachite_base::num::arithmetic::traits::{AddMulAssign, DivExactAssign, Gcd, UnsignedAbs};
use malachite_base::num::logic::traits::SignificantBits;
use malachite_nz::integer::Integer;
use malachite_nz::natural::Natural;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use zym_core::primes;
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;
use zym_core::{BigArena, BigVal, Coeff8};

use crate::crt::{integer_mod_u64, integer_to_coeff8, reconstruct_rational, symmetric};
use crate::dense::det::det_cofactor;
use crate::dense::matrix::DenseMatrix;

pub const CRAMER_MAX: usize = 3;
/// Fraction-free LU with the dynamic 128-bit/local-integer kernel now wins up
/// to 12x12 for narrow right-hand sides; the p4.2 A/B against the multi-modular
/// solver is recorded in `docs/compare/benchmark-2026-11-21-p42.md`.
pub const FFLU_MAX: usize = 12;
/// Below this dimension the multi-modular solver (single-shot CRT) beats both
/// fraction-free and Dixon for every right-hand-side count.
pub const MULTI_MOD_ALWAYS_MAX: usize = 24;

/// Solves `A X = B` exactly, returning `(X, den)` with `A X == den B` and
/// `den > 0`.
pub fn solve(a: &DenseMatrix, b: &DenseMatrix, big: &BigArena) -> Option<(DenseMatrix, Coeff8)> {
    assert!(a.is_square(), "solve requires a square matrix");
    assert_eq!(a.rows, b.rows, "right-hand side has the wrong row count");
    let n = a.rows;
    let cols = b.cols;
    if n <= CRAMER_MAX {
        solve_cramer(a, b, big)
    } else {
        // Tiny systems with a small Hadamard bound: two 62-bit primes plus a
        // u128 CRT recover the determinant and Cramer numerators exactly.
        if let Some(out) = solve_two_prime_small(a, b, big) {
            return Some(out);
        }
        if n <= FFLU_MAX {
            solve_fflu(a, b, big)
        } else if n <= MULTI_MOD_ALWAYS_MAX || 4 * cols >= n {
            solve_multi_mod(a, b, big)
        } else {
            solve_dixon(a, b, big)
        }
    }
}

/// Small systems via Cramer's rule.
pub fn solve_cramer(
    a: &DenseMatrix,
    b: &DenseMatrix,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let n = a.rows;
    if n == 0 {
        return Some((DenseMatrix::zeros(0, b.cols), Coeff8::ONE));
    }
    let det_a = det_cofactor(a, big);
    if det_a.is_zero(big) {
        return None;
    }
    let mut nums: Vec<Coeff8> = vec![Coeff8::ZERO; n * b.cols];
    for j in 0..b.cols {
        for i in 0..n {
            let mut ai = a.clone();
            for r in 0..n {
                ai.set(r, i, b.get(r, j));
            }
            let d = det_cofactor(&ai, big);
            nums[i * b.cols + j] = d.div(det_a, big)?;
        }
    }
    let (ints, den) = integerize(nums, big)?;
    let x = matrix_from_flat(&ints, n, b.cols, big);
    Some((x, integer_to_coeff8(den, big)))
}

enum SmallFflu {
    Done(Vec<i128>),
    /// The active block outgrew the `i128` product budget; continue from step
    /// `k` in a local `Vec<Integer>` workspace.
    Promote {
        m: Vec<i128>,
        k: usize,
        prev: i128,
    },
    /// An unexpected `i128` overflow (non-small inputs take the generic path
    /// directly, so this only guards arithmetic that the per-step budget check
    /// should already have excluded).
    Singular,
    Fallback,
}

/// Same product-budget rule as `det_bareiss`: both products plus the
/// subtraction fit when every active entry has at most 62 bits.
const I128_FFLU_MAX_BITS: u32 = 62;

fn augmented_small(a: &DenseMatrix, b: &DenseMatrix) -> Option<Vec<i128>> {
    let n = a.rows;
    let k = b.cols;
    let width = n + k;
    let mut m = Vec::with_capacity(n * width);
    for r in 0..n {
        for c in 0..n {
            m.push(a.get(r, c).as_small_int()? as i128);
        }
        for c in 0..k {
            m.push(b.get(r, c).as_small_int()? as i128);
        }
    }
    Some(m)
}

fn augmented_integers(a: &DenseMatrix, b: &DenseMatrix, big: &BigArena) -> Option<Vec<Integer>> {
    let n = a.rows;
    let k = b.cols;
    let width = n + k;
    let mut m = Vec::with_capacity(n * width);
    for r in 0..n {
        for c in 0..n {
            m.push(a.get(r, c).to_integer(big)?);
        }
        for c in 0..k {
            m.push(b.get(r, c).to_integer(big)?);
        }
    }
    Some(m)
}

fn fflu_active_max_bits(m: &[i128], n: usize, width: usize, k: usize) -> u32 {
    let mut max_bits = 1u32;
    for i in k..n {
        for j in k..width {
            let v = m[i * width + j];
            if v != 0 {
                let bits = 128u32 - v.unsigned_abs().leading_zeros();
                max_bits = max_bits.max(bits);
            }
        }
    }
    max_bits
}

fn fflu_small(m: &mut [i128], n: usize, width: usize) -> SmallFflu {
    let mut prev = 1i128;
    for k in 0..n - 1 {
        if m[k * width + k] == 0 {
            let Some(piv) = (k + 1..n).find(|&r| m[r * width + k] != 0) else {
                return SmallFflu::Singular;
            };
            for c in 0..width {
                m.swap(k * width + c, piv * width + c);
            }
        }
        if fflu_active_max_bits(m, n, width, k) > I128_FFLU_MAX_BITS {
            return SmallFflu::Promote {
                m: m.to_vec(),
                k,
                prev,
            };
        }
        let piv = m[k * width + k];
        for i in k + 1..n {
            let factor = m[i * width + k];
            for j in k + 1..width {
                let Some(prod_a) = m[i * width + j].checked_mul(piv) else {
                    return SmallFflu::Fallback;
                };
                let Some(prod_b) = factor.checked_mul(m[k * width + j]) else {
                    return SmallFflu::Fallback;
                };
                let Some(num) = prod_a.checked_sub(prod_b) else {
                    return SmallFflu::Fallback;
                };
                m[i * width + j] = if prev == 1 { num } else { num / prev };
            }
            m[i * width + k] = 0;
        }
        prev = piv;
    }
    SmallFflu::Done(m.to_vec())
}

/// Big-integer continuation of the augmented elimination. Works entirely on a
/// local `Vec<Integer>` (no global `BigArena` interning).
fn fflu_big(
    mut m: Vec<Integer>,
    n: usize,
    width: usize,
    start_k: usize,
    mut prev: Integer,
) -> Option<Vec<Integer>> {
    // Two reused buffers keep the inner loop allocation-free.
    let mut num = Integer::from(0u32);
    let mut tmp = Integer::from(0u32);
    for k in start_k..n - 1 {
        if m[k * width + k] == 0 {
            let Some(piv) = (k + 1..n).find(|&r| m[r * width + k] != 0) else {
                return None;
            };
            for c in 0..width {
                m.swap(k * width + c, piv * width + c);
            }
        }
        let piv = m[k * width + k].clone();
        for i in k + 1..n {
            let factor = m[i * width + k].clone();
            for j in k + 1..width {
                let idx = i * width + j;
                num.clone_from(&m[idx]);
                num *= &piv;
                tmp.clone_from(&m[k * width + j]);
                tmp *= &factor;
                num -= &tmp;
                num.div_exact_assign(&prev);
                std::mem::swap(&mut m[idx], &mut num);
            }
            m[i * width + k] = Integer::from(0u32);
        }
        prev = piv;
    }
    Some(m)
}

enum SmallFinish {
    Done(Option<(DenseMatrix, Coeff8)>),
    Overflow,
}

fn reduce_i128(num: i128, den: i128) -> Option<(i128, i128)> {
    if den == 0 {
        return None;
    }
    let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
    if num == 0 {
        return Some((0, 1));
    }
    let g = gcd_u128(num.unsigned_abs(), den as u128) as i128;
    Some((num / g, den / g))
}

/// Divides a common factor out of `(numerators, denominator)`, matching the
/// primitive form produced by the modular solver.
fn reduce_common_denominator(flat: &mut [Integer], common: &mut Integer) {
    let mut g = common.clone();
    for v in flat.iter() {
        let gv = Integer::from(g.clone().unsigned_abs().gcd(v.clone().unsigned_abs()));
        g = gv;
    }
    if g != 0 && g != 1 {
        *common = &*common / &g;
        for v in flat.iter_mut() {
            *v = &*v / &g;
        }
    }
}

/// Rational back substitution entirely in `i128` with lcm-based addition.
/// Returns `Overflow` when a cross-product leaves the 128-bit range, in which
/// case the caller repeats the substitution with local `BigVal`s.
fn finish_fflu_i128(aug: &[i128], n: usize, width: usize, big: &BigArena) -> SmallFinish {
    let k = width - n;
    let mut xs = vec![(0i128, 1i128); n * k];
    for i in (0..n).rev() {
        let diag = aug[i * width + i];
        if diag == 0 {
            return SmallFinish::Done(None);
        }
        for c in 0..k {
            let mut num = aug[i * width + n + c];
            let mut den = 1i128;
            for j in i + 1..n {
                let en = aug[i * width + j];
                if en == 0 {
                    continue;
                }
                let (xn, xd) = xs[j * k + c];
                let g = gcd_u128(den.unsigned_abs(), xd.unsigned_abs()) as i128;
                let Some(l) = (den / g).checked_mul(xd) else {
                    return SmallFinish::Overflow;
                };
                let Some(a) = num.checked_mul(l / den) else {
                    return SmallFinish::Overflow;
                };
                let Some(p) = en.checked_mul(xn) else {
                    return SmallFinish::Overflow;
                };
                let Some(b) = p.checked_mul(l / xd) else {
                    return SmallFinish::Overflow;
                };
                let Some(diff) = a.checked_sub(b) else {
                    return SmallFinish::Overflow;
                };
                let Some(reduced) = reduce_i128(diff, l) else {
                    return SmallFinish::Done(None);
                };
                num = reduced.0;
                den = reduced.1;
            }
            let Some(d2) = den.checked_mul(diag) else {
                return SmallFinish::Overflow;
            };
            let Some(reduced) = reduce_i128(num, d2) else {
                return SmallFinish::Done(None);
            };
            xs[i * k + c] = reduced;
        }
    }
    let mut common = 1i128;
    for &(_, d) in &xs {
        let g = gcd_u128(common.unsigned_abs(), d.unsigned_abs()) as i128;
        let Some(m) = (common / g).checked_mul(d) else {
            return SmallFinish::Overflow;
        };
        common = m;
    }
    let mut flat: Vec<Integer> = Vec::with_capacity(n * k);
    for &(num, den) in &xs {
        let Some(m) = num.checked_mul(common / den) else {
            return SmallFinish::Overflow;
        };
        flat.push(Integer::from(m));
    }
    let mut common = Integer::from(common);
    reduce_common_denominator(&mut flat, &mut common);
    let xm = matrix_from_flat(&flat, n, k, big);
    SmallFinish::Done(Some((xm, integer_to_coeff8(common, big))))
}

/// Back substitution over Q on the eliminated augmented matrix.
///
/// Cramer's rule gives `x_i = y_i / det` with integer `y_i`, where `det` is
/// the final Bareiss pivot. The recurrence below therefore needs one exact
/// integer division per row instead of rational arithmetic with a GCD after
/// every operation; only the final `y_i / det` reductions take a GCD.
fn finish_fflu(
    aug: Vec<Integer>,
    n: usize,
    width: usize,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let k = width - n;
    let at = |i: usize, j: usize| &aug[i * width + j];
    let det = at(n - 1, n - 1).clone();
    if det == 0 {
        return None;
    }
    let mut y = vec![Integer::from(0u32); n * k];
    for c in 0..k {
        y[(n - 1) * k + c] = at(n - 1, n + c).clone();
    }
    let mut acc = Integer::from(0u32);
    let mut tmp = Integer::from(0u32);
    for i in (0..n - 1).rev() {
        let uii = at(i, i);
        if *uii == 0 {
            return None;
        }
        for c in 0..k {
            acc.clone_from(at(i, n + c));
            acc *= &det;
            for j in i + 1..n {
                tmp.clone_from(at(i, j));
                tmp *= &y[j * k + c];
                acc -= &tmp;
            }
            acc.div_exact_assign(uii);
            y[i * k + c] = acc.clone();
        }
    }
    // Reduce y_i / det and put every entry over one positive denominator.
    let mut common = Integer::from(1u32);
    let mut reduced: Vec<(Integer, Integer)> = Vec::with_capacity(n * k);
    for v in &y {
        let g = Integer::from(v.clone().unsigned_abs().gcd(det.clone().unsigned_abs()));
        let (mut num, mut den) = (v / &g, &det / &g);
        if den < 0 {
            num = -num;
            den = -den;
        }
        let lcm_g = Integer::from(
            common
                .clone()
                .unsigned_abs()
                .gcd(den.clone().unsigned_abs()),
        );
        common = (&common / lcm_g) * &den;
        reduced.push((num, den));
    }
    let mut flat = Vec::with_capacity(n * k);
    for (num, den) in reduced {
        flat.push(num * (&common / den));
    }
    reduce_common_denominator(&mut flat, &mut common);
    let xm = matrix_from_flat(&flat, n, k, big);
    Some((xm, integer_to_coeff8(common, big)))
}

/// Fraction-free LU (Bareiss on the augmented system) plus exact rational
/// back substitution.
///
/// The elimination starts in `i128` and promotes the active block to a local
/// `Vec<Integer>` workspace only when the next step's products would overflow;
/// rational inputs take the generic [`Coeff8`] path below.
pub fn solve_fflu(
    a: &DenseMatrix,
    b: &DenseMatrix,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let n = a.rows;
    if n == 0 {
        return Some((DenseMatrix::zeros(0, b.cols), Coeff8::ONE));
    }
    let width = n + b.cols;
    if let Some(mut small) = augmented_small(a, b) {
        match fflu_small(&mut small, n, width) {
            SmallFflu::Done(m) => match finish_fflu_i128(&m, n, width, big) {
                SmallFinish::Done(result) => return result,
                SmallFinish::Overflow => {
                    let ints: Vec<Integer> = m.into_iter().map(Integer::from).collect();
                    return finish_fflu(ints, n, width, big);
                }
            },
            SmallFflu::Promote { m, k, prev } => {
                let ints: Vec<Integer> = m.into_iter().map(Integer::from).collect();
                let done = fflu_big(ints, n, width, k, Integer::from(prev))?;
                return finish_fflu(done, n, width, big);
            }
            SmallFflu::Singular => return None,
            SmallFflu::Fallback => {}
        }
    }
    // Integer inputs that do not fit inline still use the local workspace.
    if let Some(m) = augmented_integers(a, b, big) {
        let done = fflu_big(m, n, width, 0, Integer::from(1u32))?;
        return finish_fflu(done, n, width, big);
    }
    solve_fflu_coeff8(a, b, big)
}

/// Generic fraction-free LU for rational inputs.
fn solve_fflu_coeff8(
    a: &DenseMatrix,
    b: &DenseMatrix,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let n = a.rows;
    let k = b.cols;
    let width = n + k;
    let mut aug = DenseMatrix::zeros(n, width);
    for r in 0..n {
        for c in 0..n {
            aug.set(r, c, a.get(r, c));
        }
        for c in 0..k {
            aug.set(r, n + c, b.get(r, c));
        }
    }
    let mut prev = Coeff8::ONE;
    for col in 0..n - 1 {
        if aug.get(col, col).is_zero(big) {
            let Some(piv) = (col + 1..n).find(|&r| !aug.get(r, col).is_zero(big)) else {
                return None;
            };
            for c in 0..width {
                let t = aug.get(col, c);
                aug.set(col, c, aug.get(piv, c));
                aug.set(piv, c, t);
            }
        }
        let piv = aug.get(col, col);
        for r in col + 1..n {
            let factor = aug.get(r, col);
            for c in col + 1..width {
                let num = aug
                    .get(r, c)
                    .mul(piv, big)
                    .sub(factor.mul(aug.get(col, c), big), big);
                let val = num.div(prev, big)?;
                aug.set(r, c, val);
            }
            aug.set(r, col, Coeff8::ZERO);
        }
        prev = piv;
    }
    // Back substitution over Q.
    let mut x = vec![Coeff8::ZERO; n * k];
    for i in (0..n).rev() {
        let diag = aug.get(i, i);
        if diag.is_zero(big) {
            return None;
        }
        for c in 0..k {
            let mut acc = aug.get(i, n + c);
            for j in i + 1..n {
                acc = acc.sub(aug.get(i, j).mul(x[j * k + c], big), big);
            }
            x[i * k + c] = acc.div(diag, big)?;
        }
    }
    let (ints, den) = integerize(x, big)?;
    let xm = matrix_from_flat(&ints, n, k, big);
    Some((xm, integer_to_coeff8(den, big)))
}

/// Two 62-bit primes: `2^62 - 57` and `2^62 - 117`. Their product exceeds
/// `2^124`, enough to reconstruct determinants and Cramer numerators whose
/// Hadamard bound is below ~2^123.
const TWO_PRIME_62: [u64; 2] = [4_611_686_018_427_387_847, 4_611_686_018_427_387_787];

/// Solves one prime and returns `(x, det)` with `det` equal to the product of
/// the LU diagonals (sign from row swaps omitted on purpose: the numerator
/// `x * det` carries the same sign, so `y / det` is unchanged).
fn solve_mod_prime_small(
    a: &[i64],
    b: &[i64],
    n: usize,
    k: usize,
    p: u64,
    y: &mut [u64],
    out: &mut [u64],
    acc: &mut [u128],
) -> Option<(Vec<u64>, u64)> {
    let m = zym_core::Nmod::new(p);
    let lu = Lu59::factor_from_i64(a, n, p)?;
    let mut det = 1u64;
    for i in 0..n {
        det = m.mul(det, lu.lu[i * n + i]);
    }
    let mut br = vec![0u64; n * k];
    for (dst, &v) in br.iter_mut().zip(b.iter()) {
        *dst = zym_core::reduce_i64_mod(v, p);
    }
    lu.solve(n, k, &br, y, out, acc);
    // The Cramer numerator is `det * x mod p`.
    for v in out.iter_mut() {
        *v = m.mul(*v, det);
    }
    Some((out.to_vec(), det))
}

/// Small exact solve through two 62-bit primes. The Hadamard bound proves
/// that `det` and every Cramer numerator are below `M/2`, so a single u128
/// CRT recovers them exactly — no rational reconstruction, no big integers.
fn solve_two_prime_small(
    a: &DenseMatrix,
    b: &DenseMatrix,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let n = a.rows;
    let k = b.cols;
    if !(4..=12).contains(&n) || k == 0 || k > 4 {
        return None;
    }
    let a_small: Vec<i64> = a
        .data
        .iter()
        .map(|c| c.as_small_int())
        .collect::<Option<Vec<_>>>()?;
    let b_small: Vec<i64> = b
        .data
        .iter()
        .map(|c| c.as_small_int())
        .collect::<Option<Vec<_>>>()?;
    // Hadamard bounds for `A` and for each Cramer matrix (one column replaced
    // by b): replacing a column changes a row norm to at most
    // `sqrt(row_norm^2 + ||b||^2)`. Integer bit lengths give a conservative
    // log2 bound without any f64 logarithms.
    let mut b_sq: u128 = 0;
    for &v in &b_small {
        let a = v.unsigned_abs() as u128;
        b_sq = b_sq.checked_add(a.checked_mul(a)?)?;
    }
    let b_bits = 128u32 - b_sq.leading_zeros();
    let mut bound_bits = 0usize;
    for i in 0..n {
        let mut row_sq: u128 = 0;
        for j in 0..n {
            let a = a_small[i * n + j].unsigned_abs() as u128;
            row_sq = row_sq.checked_add(a.checked_mul(a)?)?;
        }
        if row_sq == 0 {
            return None;
        }
        // sqrt(row_sq + b_sq) <= sqrt(2) * max(sqrt(row_sq), sqrt(b_sq)).
        let bits = (128u32 - row_sq.leading_zeros()).max(b_bits);
        bound_bits += (bits as usize + 3) / 2;
    }
    if bound_bits + 1 >= 122 {
        return None;
    }
    let (p1, p2) = (TWO_PRIME_62[0], TWO_PRIME_62[1]);
    let mut ybuf = vec![0u64; n * k];
    let mut outbuf = vec![0u64; n * k];
    let mut acc = vec![0u128; k];
    let (x1, d1) = solve_mod_prime_small(
        &a_small,
        &b_small,
        n,
        k,
        p1,
        &mut ybuf,
        &mut outbuf,
        &mut acc,
    )?;
    let (x2, d2) = solve_mod_prime_small(
        &a_small,
        &b_small,
        n,
        k,
        p2,
        &mut ybuf,
        &mut outbuf,
        &mut acc,
    )?;
    if d1 == 0 || d2 == 0 {
        return None;
    }
    let inv = zym_core::Nmod::new(p2).inv(p1 % p2)?;
    let m = p1 as u128 * p2 as u128;
    let p2_128 = p2 as u128;
    let crt = |r1: u64, r2: u64| -> u128 {
        let diff = (r2 as u128 + p2_128 - (r1 as u128 % p2_128)) % p2_128;
        let t = (diff * inv as u128) % p2_128;
        r1 as u128 + p1 as u128 * t
    };
    let signed = |r: u128| -> i128 {
        if r > m / 2 {
            (r as i128).wrapping_sub(m as i128)
        } else {
            r as i128
        }
    };
    let det = signed(crt(d1, d2));
    if det == 0 {
        return None;
    }
    let mut ys: Vec<i128> = Vec::with_capacity(n * k);
    for idx in 0..n * k {
        ys.push(signed(crt(x1[idx], x2[idx])));
    }
    // One gcd pass keeps the returned pair primitive without the per-entry
    // rational reductions of the generic path.
    let mut g = det.unsigned_abs();
    for &y in &ys {
        g = gcd_u128(g, y.unsigned_abs() as u128);
    }
    let g = g as i128;
    let (det, sign) = if det < 0 {
        (-det, -1i128)
    } else {
        (det, 1i128)
    };
    let det_i = if g == 0 { det } else { det / g };
    let mut flat: Vec<Integer> = Vec::with_capacity(n * k);
    for &y in &ys {
        let scaled = if g == 0 { y } else { (y / g) * sign };
        flat.push(Integer::from(scaled));
    }
    let common = Integer::from(det_i);
    let xm = matrix_from_flat(&flat, n, k, big);
    Some((xm, integer_to_coeff8(common, big)))
}

/// Number of primes per reconstruction cycle used to derive the blind-probe
/// fallback cadence (`batch / 16`, FLINT's probe schedule).
pub const MULTI_MOD_PROBE_BATCH: usize = 32;

/// Multi-modular solve: per-prime `Z_p` solutions over 59-bit primes, a
/// single scalar CRT probe, and a single-shot full CRT + exact certificate
/// once the probe reconstructs. Per-prime solutions are kept in flat `u64`
/// buffers, so the incremental phase performs no per-entry big-integer work.
pub fn solve_multi_mod(
    a: &DenseMatrix,
    b: &DenseMatrix,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let n = a.rows;
    let k = b.cols;
    let a_int = a.to_integer(big)?;
    let b_int = b.to_integer(big)?;
    let entries = n * k;
    // Small entries take the `rem_euclid` reduction instead of the decimal
    // string conversion used for general integers.
    let a_small: Option<Vec<i64>> = a.data.iter().map(|c| c.as_small_int()).collect();
    let b_small: Option<Vec<i64>> = b.data.iter().map(|c| c.as_small_int()).collect();

    // The probe is the *only* incremental CRT accumulator: the full-matrix
    // CRT runs once, after the probe has reconstructed a denominator.
    let mut probe = crate::crt::CrtAccumulator::new();
    let weights = probe_weights_u64(entries);
    let mut modulus = Integer::from(1u32);
    let mut used = 0usize;
    let mut primes_used: Vec<u64> = Vec::new();
    let mut residues: Vec<Vec<u64>> = Vec::new();

    // FLINT's `NMOD_MAT_OPTIMAL_MODULUS_BITS`: 59-bit primes roughly halve
    // the number of CRT updates versus 30-bit primes.
    let prime_list: &[u64] = primes::primes_59bit_cached();

    let work = n.saturating_mul(n).saturating_mul(k.max(1));
    // Per-prime kernels below this size are cheaper on one thread than a
    // Rayon fan-out per batch; above it the batches use every core.
    let chunk = if work >= 1 << 16 {
        zym_core::parallel::par_width().max(1)
    } else {
        1
    };
    let mut seq_scratch = if chunk <= 1 {
        Some(ModSolveScratch::new(n, k))
    } else {
        None
    };
    let mut idx = 0usize;
    // In the parallel regime the whole worker pool is filled from the first
    // batch; the sequential regime ramps up so an early solution stops soon.
    let mut batch_size = 1;
    let mut last_full_attempt = 0usize;
    // First full-matrix attempt once the probe's denominator is reconstructable
    // and the modulus has some headroom for similarly sized numerators.
    let mut next_attempt_bits: u64 = 256;
    // The modular determinant is the exact common denominator of the solution
    // (Cramer's rule), so it is CRT'd as a single scalar and used for the
    // single-shot numerator pass instead of per-entry reconstruction.
    let mut det_acc = crate::crt::CrtAccumulator::new();
    let mut det_value = Integer::from(0u32);
    let mut det_bits = 0u64;
    let mut det_stable_bits = 0u32;

    while idx < prime_list.len() {
        // Sequential mode computes one prime per iteration so the gate can stop
        // exactly at the prime that certifies the solution; the pooled regime
        // fills the worker pool up front.
        let take = if chunk > 1 {
            batch_size.max(chunk).min(prime_list.len() - idx)
        } else {
            1
        };
        let end = idx + take;
        let compute = |scratch: &mut ModSolveScratch, p: u64| {
            ModSolveScratch::reduce_into(&a_int, a_small.as_deref(), p, &mut scratch.ap);
            ModSolveScratch::reduce_into(&b_int, b_small.as_deref(), p, &mut scratch.bp);
            let det = scratch.solve_mod_p(n, k, p)?;
            Some((scratch.x.clone(), det))
        };
        // Small systems keep the whole prime scan on one thread: a per-batch
        // Rayon fan-out costs more than the 16x16 LU it parallelises.
        let batch: Vec<Option<(Vec<u64>, u64)>> = if chunk > 1 {
            prime_list[idx..end]
                .par_iter()
                .map_init(
                    || ModSolveScratch::new(n, k),
                    |scratch, &p| compute(scratch, p),
                )
                .collect()
        } else {
            prime_list[idx..end]
                .iter()
                .map(|&p| compute(seq_scratch.as_mut().expect("sequential scratch"), p))
                .collect()
        };
        for (off, sol) in batch.into_iter().enumerate() {
            let p = prime_list[idx + off];
            let Some((xp, det_p)) = sol else {
                continue;
            };
            let s = weighted_sum(&weights, &xp, p);
            if !probe.add_checked(s, p) {
                // Distinct primes cannot share a factor; skip an inconsistent
                // prime rather than combining mismatched moduli.
                continue;
            }
            used += 1;
            primes_used.push(p);
            residues.push(xp);
            modulus = &modulus * Integer::from(p);

            // Track the modular determinant; once its symmetric value is
            // stable for 64 bits it is the exact common denominator.
            if det_acc.add_checked(det_p, p) {
                let new = det_acc.symmetric();
                if new == det_value {
                    det_stable_bits += 64;
                } else {
                    det_stable_bits = 64;
                    det_bits = new.significant_bits();
                    det_value = new;
                }
            }

            // Probe gate: a scalar reconstruction tells us that denominators
            // have appeared, and the determinant gives the exact common
            // denominator for the single-shot numerator pass.
            if used >= 2 && used >= last_full_attempt + 2 {
                if det_stable_bits >= 64 {
                    let m_bits = modulus.significant_bits();
                    // The determinant is the exact common denominator, so the
                    // only requirement is that it is recovered exactly (modulus
                    // beyond `|det|`) plus enough headroom for the numerators;
                    // the norm-bound certificate decides whether the shot is
                    // valid, and a miss just retries with more primes.
                    let target = det_bits + 16;
                    if m_bits >= target.max(next_attempt_bits) {
                        if let Some(res) = single_shot_crt(
                            &a_int,
                            &b_int,
                            &residues,
                            &primes_used,
                            &modulus,
                            Some(&det_value),
                            n,
                            k,
                            big,
                        ) {
                            return Some(res);
                        }
                        last_full_attempt = used;
                        next_attempt_bits = m_bits + 128;
                    }
                }
            }
        }

        idx = end;
        batch_size = (batch_size * 2).min(MULTI_MOD_PROBE_BATCH);
    }

    if used >= 2 {
        single_shot_crt(
            &a_int,
            &b_int,
            &residues,
            &primes_used,
            &modulus,
            None,
            n,
            k,
            big,
        )
    } else {
        None
    }
}

#[inline]
fn weighted_sum(weights: &[u64], x: &[u64], p: u64) -> u64 {
    let mut s: u128 = 0;
    let p128 = p as u128;
    for (&u, &xi) in weights.iter().zip(x.iter()) {
        s += (u as u128) * (xi as u128);
        if s >> 126 != 0 {
            s %= p128;
        }
    }
    (s % p128) as u64
}

/// Single-shot Garner CRT for every entry.
///
/// The accumulated-modulus inverses and `M_j mod p_i` values depend only on
/// the prime list, so they are precomputed once; each entry then performs only
/// small-integer work plus one big-integer multiply-add per prime.
fn crt_entries(residues: &[Vec<u64>], primes_used: &[u64], entries: usize) -> Vec<Integer> {
    let k = primes_used.len();
    debug_assert_eq!(residues.len(), k);
    // pm[j][i] = prod_{t<j} p_t mod p_i; pm[i][i] feeds the Garner inverse.
    let mut pm = vec![vec![0u64; k]; k];
    for i in 0..k {
        let pi = primes_used[i];
        let pi128 = pi as u128;
        let mut prod: u64 = 1 % pi;
        for j in 0..k {
            pm[j][i] = prod;
            prod = ((prod as u128 * (primes_used[j] as u128 % pi128)) % pi128) as u64;
        }
    }
    let inv: Vec<u64> = (0..k)
        .map(|i| {
            zym_core::Nmod::new(primes_used[i])
                .inv(pm[i][i])
                .expect("distinct primes")
        })
        .collect();
    let mut prefix: Vec<Integer> = Vec::with_capacity(k);
    let mut acc = Integer::from(1u32);
    for &p in primes_used {
        prefix.push(acc.clone());
        acc *= Integer::from(p);
    }

    let combine = |e: usize| -> Integer {
        let mut stack = [0u64; 128];
        let mut heap;
        let deltas: &mut [u64] = if k <= stack.len() {
            &mut stack[..k]
        } else {
            heap = vec![0u64; k];
            &mut heap[..]
        };
        let mut x = Integer::from(0u32);
        for i in 0..k {
            let pi = primes_used[i];
            let pi128 = pi as u128;
            // Products are below `2^118`; 256 of them fit the 128-bit
            // accumulator, so the inner Garner sum reduces once instead of
            // once per digit.
            let mut s: u128 = 0;
            for j in 0..i {
                s += (pm[j][i] as u128) * (deltas[j] as u128);
                if s >> 126 != 0 {
                    s %= pi128;
                }
            }
            let cur = (s % pi128) as u64;
            let diff = (residues[i][e] + pi - cur) % pi;
            let t = ((diff as u128 * inv[i] as u128) % pi128) as u64;
            deltas[i] = t;
            if t != 0 {
                // In-place multiply-add: avoids one temporary allocation per
                // (entry, prime) pair.
                x.add_mul_assign(&prefix[i], &Integer::from(t));
            }
        }
        x
    };
    // Small entry counts stay inline: the Rayon fan-out would dominate.
    if entries >= 4096 {
        (0..entries).into_par_iter().map(combine).collect()
    } else {
        (0..entries).map(combine).collect()
    }
}

/// Combines the stored per-prime residues in one pass and certifies the
/// solution. `common_den` is the probe-recovered denominator when available.
#[allow(clippy::too_many_arguments)]
fn single_shot_crt(
    a_int: &[Integer],
    b_int: &[Integer],
    residues: &[Vec<u64>],
    primes_used: &[u64],
    modulus: &Integer,
    common_den: Option<&Integer>,
    n: usize,
    k: usize,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let entries = n * k;
    let syms = crt_entries(residues, primes_used, entries);
    if let Some(den) = common_den {
        // The probe recovers the reduced denominator of one linear
        // combination, which need not be the common denominator of every
        // entry; fall through to per-entry reconstruction when it fails.
        if let Some(res) = build_with_denominator(a_int, b_int, &syms, den, modulus, n, k, big) {
            return Some(res);
        }
    }
    let mut rats: Vec<(Integer, Integer)> = Vec::with_capacity(entries);
    for x in syms {
        let x = symmetric(&x, modulus);
        rats.push(reconstruct_rational(&x, modulus, 16)?);
    }
    build_and_certify(a_int, b_int, &rats, n, k, modulus, big)
}

/// Dixon's `p`-adic lifting with a maintained residual, binary-counter digit
/// accumulation, and a small-weight linear probe that triggers rational
/// reconstruction early.
pub fn solve_dixon(
    a: &DenseMatrix,
    b: &DenseMatrix,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    if let Some(res) = solve_dixon_small(a, b, big) {
        return Some(res);
    }
    solve_dixon_generic(a, b, big)
}

/// Zero-allocation fast path for systems whose entries are all inline
/// `SmallInt` and small enough that the residual stays in `i64`:
///
/// * one **59-bit** prime (`p ≈ 2^59`) halves the number of lifting steps
///   compared to the 30-bit generic path;
/// * `A` is factored once (`A = P^-1 L U`, `O(n^3/3)`) and each digit is one
///   forward/back substitution (`O(n^2 k)`) instead of an explicit inverse;
/// * the residual is a flat `Vec<i64>` updated with `i128` dot products and an
///   exact `i128` division — zero `BigInt` allocations per lifting step;
/// * digit vectors are materialized only at reconstruction probes, and when
///   the lifting modulus is below `2^127` the probe runs a pure `u128`
///   Euclidean rational reconstruction before touching `malachite-nz`.
///
/// Returns `None` when the fast path is not applicable or does not
/// reconstruct, in which case the caller falls back to the generic lifter.
fn solve_dixon_small(
    a: &DenseMatrix,
    b: &DenseMatrix,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let n = a.rows;
    let k = b.cols;
    if n == 0 || k == 0 {
        return None;
    }
    let a_small: Vec<i64> = a
        .data
        .iter()
        .map(|c| c.as_small_int())
        .collect::<Option<_>>()?;
    let b_small: Vec<i64> = b
        .data
        .iter()
        .map(|c| c.as_small_int())
        .collect::<Option<_>>()?;
    // The lifting bound: |r_{t+1}| <= |r_t|/p + n * ||A||_inf, so keeping
    // n*||A||_inf + ||b||_inf below 2^60 keeps every residual in i64 and every
    // i128 dot product far from overflow.
    let mut max_a: i64 = 0;
    for &v in &a_small {
        max_a = max_a.max(v.unsigned_abs() as i64);
    }
    let mut max_b: i64 = 0;
    for &v in &b_small {
        max_b = max_b.max(v.unsigned_abs() as i64);
    }
    let bound = (n as u128) * (max_a as u128) + (max_b as u128);
    if bound >= (1u128 << 60) {
        return None;
    }

    // Find a 59-bit prime where A is invertible.
    let mut chosen: Option<Lu59> = None;
    let mut ap: Vec<u64> = Vec::with_capacity(n * n);
    for &p in primes::primes_59bit_cached() {
        ap.clear();
        ap.extend(
            a_small
                .iter()
                .map(|&v| (v as i128).rem_euclid(p as i128) as u64),
        );
        if let Some(lu) = Lu59::factor(&ap, n, p) {
            chosen = Some(lu);
            break;
        }
    }
    let factors = chosen?;
    let p = factors.p;
    let p_int = Integer::from(p);

    let mut rhs: Vec<u64> = b_small
        .iter()
        .map(|&v| (v as i128).rem_euclid(p as i128) as u64)
        .collect();
    let mut y = vec![0u64; n * k];
    let mut out = vec![0u64; n * k];
    let mut acc = vec![0u128; k];
    factors.solve(n, k, &rhs, &mut y, &mut out, &mut acc);

    // r = (B - A y_0) / p in flat i64.
    let mut r = vec![0i64; n * k];
    if !residual_step(&a_small, &out, Some(&b_small), n, k, p, &mut r) {
        return None;
    }

    // Exact lifted value `x = sum y_t p^t`, maintained incrementally: one
    // big-integer scale-and-add per entry per step (no re-materialization at
    // probes).
    let entries = n * k;
    let mut x_acc: Vec<Integer> = out.iter().map(|&v| Integer::from(v)).collect();
    let mut p_pow = p_int.clone();
    let mut digits = 1usize;

    let weights = probe_weights(entries);
    let max_steps = 160usize;
    let mut a_int: Option<Vec<Integer>> = None;
    let mut b_int: Option<Vec<Integer>> = None;

    let mut step = 1usize;
    while step < max_steps {
        step += 1;
        rhs.clear();
        rhs.extend(r.iter().map(|&v| (v as i128).rem_euclid(p as i128) as u64));
        factors.solve(n, k, &rhs, &mut y, &mut out, &mut acc);
        if !residual_step(&a_small, &out, None, n, k, p, &mut r) {
            return None;
        }
        let scaled: Vec<Integer> = out.iter().map(|&v| Integer::from(v) * &p_pow).collect();
        for (xa, s) in x_acc.iter_mut().zip(scaled.iter()) {
            *xa += s;
        }
        p_pow *= &p_int;
        digits += 1;

        // Probe on a log-spaced schedule: reconstruction can only succeed
        // once `p^digits > 2 |num| |den|`, and each false probe performs
        // Euclidean reconstructions, so denser probing is pure waste.
        let probe = matches!(digits, 2 | 8 | 12 | 16 | 24 | 32 | 48 | 64 | 96 | 128 | 160);
        if probe {
            let ai =
                a_int.get_or_insert_with(|| a_small.iter().map(|&v| Integer::from(v)).collect());
            let bi =
                b_int.get_or_insert_with(|| b_small.iter().map(|&v| Integer::from(v)).collect());
            if let Some(res) = fast_probe(ai, bi, &x_acc, &weights, &p_pow, n, k, big) {
                return Some(res);
            }
        }
    }
    None
}

/// `(r - A y) / p` (or `(b - A y) / p` when `b` is supplied) with exact
/// division checked in `i128`. Returns `false` if the division is inexact or a
/// residual leaves the `i64` range.
fn residual_step(
    a_small: &[i64],
    y: &[u64],
    b: Option<&[i64]>,
    n: usize,
    k: usize,
    p: u64,
    r: &mut [i64],
) -> bool {
    let p_i = p as i128;
    let mut dot = vec![0i128; k];
    for i in 0..n {
        for v in dot.iter_mut() {
            *v = 0;
        }
        for t in 0..n {
            let av = a_small[i * n + t] as i128;
            if av == 0 {
                continue;
            }
            for j in 0..k {
                dot[j] += av * (y[t * k + j] as i128);
            }
        }
        for j in 0..k {
            let cur = match b {
                Some(b) => b[i * k + j] as i128,
                None => r[i * k + j] as i128,
            };
            let num = cur - dot[j];
            if num.rem_euclid(p_i) != 0 {
                return false;
            }
            let q = num / p_i;
            if q < i64::MIN as i128 || q > i64::MAX as i128 {
                return false;
            }
            r[i * k + j] = q as i64;
        }
    }
    true
}

/// One 59-bit prime's reused Doolittle LU factorization.
struct Lu59 {
    lu: Vec<u64>,
    perm: Vec<usize>,
    diag_inv: Vec<u64>,
    p: u64,
    /// Division-free modular context for the elimination products.
    m: zym_core::Nmod,
}

impl Lu59 {
    fn factor(a: &[u64], n: usize, p: u64) -> Option<Self> {
        Self::factor_in_place(a.to_vec(), n, p)
    }

    /// Reduces a small-integer matrix straight into the LU buffer, avoiding
    /// the intermediate `u64` copy used by [`Self::factor`].
    fn factor_from_i64(a: &[i64], n: usize, p: u64) -> Option<Self> {
        let mut lu = vec![0u64; n * n];
        for (dst, &v) in lu.iter_mut().zip(a.iter()) {
            *dst = zym_core::reduce_i64_mod(v, p);
        }
        Self::factor_in_place(lu, n, p)
    }

    fn factor_in_place(mut lu: Vec<u64>, n: usize, p: u64) -> Option<Self> {
        let m = zym_core::Nmod::new(p);
        let mut perm: Vec<usize> = (0..n).collect();
        let mut diag_inv = Vec::with_capacity(n);
        for col in 0..n {
            let piv = (col..n).find(|&r| lu[r * n + col] != 0)?;
            if piv != col {
                for c in 0..n {
                    lu.swap(piv * n + c, col * n + c);
                }
                perm.swap(piv, col);
            }
            let diag = lu[col * n + col];
            let inv = m.inv(diag).expect("non-zero pivot");
            diag_inv.push(inv);
            for r in (col + 1)..n {
                let f = m.mul(lu[r * n + col], inv);
                lu[r * n + col] = f;
                if f == 0 {
                    continue;
                }
                for c in (col + 1)..n {
                    let sub = m.mul(f, lu[col * n + c]);
                    lu[r * n + c] = sub_mod_59(lu[r * n + c], sub, p);
                }
            }
        }
        Some(Self {
            lu,
            perm,
            diag_inv,
            p,
            m,
        })
    }

    fn solve(
        &self,
        n: usize,
        k: usize,
        rhs: &[u64],
        y: &mut [u64],
        out: &mut [u64],
        acc: &mut [u128],
    ) {
        let p = self.p;
        let p128 = p as u128;
        for i in 0..n {
            for v in acc.iter_mut() {
                *v = 0;
            }
            for t in 0..i {
                let l = self.lu[i * n + t] as u128;
                if l == 0 {
                    continue;
                }
                let row = t * k;
                for j in 0..k {
                    acc[j] += l * y[row + j] as u128;
                    if acc[j] >> 127 != 0 {
                        acc[j] %= p128;
                    }
                }
            }
            let src = self.perm[i] * k;
            for j in 0..k {
                let sub = (acc[j] % p128) as u64;
                y[i * k + j] = sub_mod_59(rhs[src + j], sub, p);
            }
        }
        for i in (0..n).rev() {
            for v in acc.iter_mut() {
                *v = 0;
            }
            for t in (i + 1)..n {
                let u = self.lu[i * n + t] as u128;
                if u == 0 {
                    continue;
                }
                let row = t * k;
                for j in 0..k {
                    acc[j] += u * out[row + j] as u128;
                    if acc[j] >> 127 != 0 {
                        acc[j] %= p128;
                    }
                }
            }
            let inv = self.diag_inv[i];
            for j in 0..k {
                let sub = (acc[j] % p128) as u64;
                let diff = sub_mod_59(y[i * k + j], sub, p);
                out[i * k + j] = self.m.mul(diff, inv);
            }
        }
    }
}

#[inline]
fn sub_mod_59(a: u64, b: u64, p: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        a + p - b
    }
}

/// Reconstruction probe used by [`solve_dixon_small`].
///
/// Two reconstructions are attempted, mirroring the generic lifter: first the
/// scalar weighted probe (whose denominator is the reduced denominator of one
/// linear combination), then per-coordinate reconstruction with an lcm
/// denominator. A candidate is accepted only when the exact norm-bound
/// certificate `n·||A||∞·||nums||∞ + den·||B||∞ < M` holds: any congruent
/// candidate inside that bound is a true integer solution, so false
/// reconstructions are rejected without an `O(n^3)` big-integer product.
#[allow(clippy::too_many_arguments)]
fn fast_probe(
    a_int: &[Integer],
    b_int: &[Integer],
    x: &[Integer],
    weights: &[Integer],
    modulus: &Integer,
    n: usize,
    k: usize,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let m_bits = modulus.significant_bits();
    if m_bits <= 127 {
        let m = u128::try_from(modulus).ok()?;
        let x_mod: Vec<u128> = x
            .iter()
            .map(|v| u128::try_from(v).ok())
            .collect::<Option<_>>()?;
        return probe_u128(a_int, b_int, &x_mod, weights, m, n, k, big, modulus);
    }

    // Common-denominator scalar probe.
    let mut s = Integer::from(0u32);
    for (u, v) in weights.iter().zip(x.iter()) {
        s += u * v;
    }
    if let Some((_, den)) = reconstruct_rational(&symmetric(&s, modulus), modulus, 4) {
        let nums: Vec<Integer> = x
            .iter()
            .map(|v| symmetric(&(v.clone() * &den), modulus))
            .collect();
        if norm_bound_holds(a_int, b_int, &nums, &den, n, modulus) {
            if let Some(res) = certify_ints(a_int, b_int, &nums, &den, n, k, Some(modulus), big) {
                return Some(res);
            }
        }
    }

    // Per-coordinate denominators: the scalar probe's denominator can be a
    // proper divisor of the solution's common denominator. Reconstruct entries
    // one at a time, growing their lcm, and try to certify as soon as it is
    // large enough. In practice two or three entries span the common
    // denominator, so this rarely touches every coordinate.
    let mut l = Integer::from(1u32);
    for v in x {
        let (_, den) = reconstruct_rational(v, modulus, 4)?;
        if den <= 0 {
            return None;
        }
        let g = Integer::from(l.clone().unsigned_abs().gcd(den.clone().unsigned_abs()));
        l = (&l / g) * &den;
        let nums: Vec<Integer> = x
            .iter()
            .map(|v| symmetric(&(v.clone() * &l), modulus))
            .collect();
        if norm_bound_holds(a_int, b_int, &nums, &l, n, modulus) {
            if let Some(res) = certify_ints(a_int, b_int, &nums, &l, n, k, Some(modulus), big) {
                return Some(res);
            }
        }
    }
    None
}

/// `u128` counterpart of [`fast_probe`] for lifting moduli below `2^127`.
#[allow(clippy::too_many_arguments)]
fn probe_u128(
    a_int: &[Integer],
    b_int: &[Integer],
    x: &[u128],
    weights: &[Integer],
    m: u128,
    n: usize,
    k: usize,
    big: &BigArena,
    modulus: &Integer,
) -> Option<(DenseMatrix, Coeff8)> {
    let entries = n * k;
    let mut s: u128 = 0;
    for (i, &xv) in x.iter().enumerate() {
        let w = u64::try_from(&weights[i]).ok()? as u128;
        s = add_mod_u128(s, mul_small_mod_u128(xv, w, m), m);
    }
    if let Some((_, den)) = reconstruct_rational_u128(s, m) {
        let den_i = Integer::from(den);
        let mut nums = vec![Integer::from(0u32); entries];
        for (i, &xv) in x.iter().enumerate() {
            let prod = mul_mod_u128(xv, den, m);
            let sym = sym_u128(prod, m);
            nums[i] = Integer::from(sym);
        }
        if norm_bound_holds(a_int, b_int, &nums, &den_i, n, modulus) {
            if let Some(res) = certify_ints(a_int, b_int, &nums, &den_i, n, k, Some(modulus), big) {
                return Some(res);
            }
        }
    }
    // Per-coordinate u128 reconstruction.
    let mut l: u128 = 1;
    let mut rats: Vec<(i128, u128)> = Vec::with_capacity(entries);
    for &xv in x {
        let (num, den) = reconstruct_rational_u128(xv, m)?;
        l = l / gcd_u128(l, den) * den;
        if l > (i128::MAX as u128) {
            return None;
        }
        rats.push((num, den));
    }
    let mut nums = vec![Integer::from(0u32); entries];
    for (i, (num, den)) in rats.into_iter().enumerate() {
        let scale = (l / den) as i128;
        let v = num.checked_mul(scale)?;
        nums[i] = Integer::from(v);
    }
    let l_i = Integer::from(l);
    if !norm_bound_holds(a_int, b_int, &nums, &l_i, n, modulus) {
        return None;
    }
    certify_ints(a_int, b_int, &nums, &l_i, n, k, Some(modulus), big)
}

#[inline]
fn sym_u128(v: u128, m: u128) -> i128 {
    if v > m / 2 {
        (v as i128) - (m as i128)
    } else {
        v as i128
    }
}

#[inline]
fn add_mod_u128(a: u128, b: u128, m: u128) -> u128 {
    if a >= m - b {
        a - (m - b)
    } else {
        a + b
    }
}

fn mul_mod_u128(mut a: u128, mut b: u128, m: u128) -> u128 {
    let mut res = 0u128;
    a %= m;
    while b > 0 {
        if b & 1 == 1 {
            res = add_mod_u128(res, a, m);
        }
        a = add_mod_u128(a, a, m);
        b >>= 1;
    }
    res
}

#[inline]
fn mul_small_mod_u128(x: u128, w: u128, m: u128) -> u128 {
    // Probe weights are 4-bit, so four conditional doublings are enough.
    let mut acc = 0u128;
    let mut add = x;
    let mut bit = 0u32;
    let mut w = w;
    while w > 0 {
        if w & 1 == 1 {
            acc = add_mod_u128(acc, add, m);
        }
        add = add_mod_u128(add, add, m);
        w >>= 1;
        bit += 1;
        debug_assert!(bit <= 4);
    }
    acc
}

fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Rational reconstruction in pure `u128` (valid for odd `m < 2^127`).
fn reconstruct_rational_u128(a: u128, m: u128) -> Option<(i128, u128)> {
    if m < 4 || m > (i128::MAX as u128) {
        return None;
    }
    let x = if a > m / 2 {
        (a as i128) - (m as i128)
    } else {
        a as i128
    };
    if x == 0 {
        return Some((0, 1));
    }
    let mm = m as i128;
    let bound = isqrt_u128(m / 2) as i128;
    let mut r0 = mm;
    let mut r1 = x;
    let mut t0: i128 = 0;
    let mut t1: i128 = 1;
    while r1 != 0 && (r1 > bound || r1 < -bound) {
        let q = r0 / r1;
        let nr = r0.checked_sub(q.checked_mul(r1)?)?;
        let nt = t0.checked_sub(q.checked_mul(t1)?)?;
        r0 = r1;
        r1 = nr;
        t0 = t1;
        t1 = nt;
        if t1 > bound || t1 < -bound {
            return None;
        }
    }
    if r1 == 0 || t1 == 0 {
        return None;
    }
    let (num, den) = if t1 < 0 { (-r1, -t1) } else { (r1, t1) };
    let den = den as u128;
    if den == 0 || den > bound as u128 || num.unsigned_abs() > bound as u128 {
        return None;
    }
    if gcd_u128(num.unsigned_abs(), den) != 1 {
        return None;
    }
    // Consistency: `num ≡ a * den (mod m)`.
    if mul_mod_u128(a, den, m) != num.rem_euclid(m as i128) as u128 {
        return None;
    }
    Some((num, den))
}

fn solve_dixon_generic(
    a: &DenseMatrix,
    b: &DenseMatrix,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let n = a.rows;
    let k = b.cols;
    let a_int = a.to_integer(big)?;
    let b_int = b.to_integer(big)?;
    // Dense small-integer fast path for the residual matvec: the hot loop then
    // runs in i128 with no Coeff8 tag checks or BigArena lookups.
    let a_small: Option<Vec<i64>> = a.data.iter().map(|c| c.as_small_int()).collect();

    // Find a prime where A is invertible.
    let mut chosen: Option<(u64, Vec<u64>)> = None;
    for &p in &primes::descending_primes(1u64 << 30, 64) {
        let ap: Vec<u64> = a_int.iter().map(|v| integer_mod_u64(v, p)).collect();
        if let Some(inv) = invert_mod_p(&ap, n, p) {
            chosen = Some((p, inv));
            break;
        }
    }
    let (p, a_inv) = chosen?;
    let p_int = Integer::from(p);

    // y_0 = A^{-1} B mod p.
    let bp: Vec<u64> = b_int.iter().map(|v| integer_mod_u64(v, p)).collect();
    let y0 = matmul_mod_p(&a_inv, &bp, n, n, k, p);
    let mut levels: Vec<Option<Vec<Integer>>> = Vec::new();
    let mut p_pow = Integer::from(1u32);
    merge_block(&mut levels, scale_int(&y0, &p_pow), n * k);

    // r = (B - A y_0) / p.
    let ay0 = matmul_maybe_small(&a_int, a_small.as_deref(), &y0, n, k);
    let mut r: Vec<Integer> = b_int.iter().zip(ay0.iter()).map(|(b, ay)| b - ay).collect();
    if !div_exact(&mut r, &p_int) {
        return None;
    }

    let weights = probe_weights(n * k);
    let max_digits = 160usize;
    // One reusable materialisation buffer: every probe used to allocate a
    // fresh `Vec<Integer>` of `n*k` growing big integers.
    let mut probe_buf: Vec<Integer> = Vec::with_capacity(n * k);
    // Reused `r mod p` image: the lifting loop otherwise allocates one `n*k`
    // vector per digit.
    let mut r_mod: Vec<u64> = Vec::with_capacity(n * k);
    let mut step = 0usize;
    while step < max_digits {
        step += 1;
        p_pow *= &p_int;
        // y_t = A^{-1} (r mod p) mod p
        r_mod.clear();
        r_mod.extend(r.iter().map(|v| integer_mod_u64(v, p)));
        let y = matmul_mod_p(&a_inv, &r_mod, n, n, k, p);
        merge_block(&mut levels, scale_int(&y, &p_pow), n * k);
        // r = (r - A y) / p
        let ay = matmul_maybe_small(&a_int, a_small.as_deref(), &y, n, k);
        for i in 0..r.len() {
            r[i] -= &ay[i];
        }
        if !div_exact(&mut r, &p_int) {
            return None;
        }
        let m = &p_pow * &p_int; // p^{step+1}
                                 // Probe every digit for the first 32 digits, then thin out as the
                                 // p-adic precision (and the probe cost) grows.
        let probe_interval = (step / 16).max(1);
        if step >= 4 && step % probe_interval == 0 {
            if let Some(res) = try_probe(
                &a_int,
                &b_int,
                &levels,
                &weights,
                &m,
                n,
                k,
                big,
                &mut probe_buf,
            ) {
                return Some(res);
            }
        }
    }
    // Final direct reconstruction attempt.
    let m = &p_pow * &p_int;
    try_probe(
        &a_int,
        &b_int,
        &levels,
        &weights,
        &m,
        n,
        k,
        big,
        &mut probe_buf,
    )
}

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

fn merge_block(levels: &mut Vec<Option<Vec<Integer>>>, mut block: Vec<Integer>, _len: usize) {
    let mut j = 0usize;
    while j < levels.len() {
        if levels[j].is_none() {
            levels[j] = Some(block);
            return;
        }
        let existing = levels[j].take().unwrap();
        for (a, b) in block.iter_mut().zip(existing.iter()) {
            *a += b;
        }
        j += 1;
    }
    levels.push(Some(block));
}

/// Sums the binary-counter digit blocks into a reusable buffer.
fn materialize_into(levels: &[Option<Vec<Integer>>], len: usize, out: &mut Vec<Integer>) {
    out.clear();
    out.resize(len, Integer::from(0u32));
    for lvl in levels.iter().flatten() {
        for (a, b) in out.iter_mut().zip(lvl.iter()) {
            *a += b;
        }
    }
}

fn try_probe(
    a_int: &[Integer],
    b_int: &[Integer],
    levels: &[Option<Vec<Integer>>],
    weights: &[Integer],
    modulus: &Integer,
    n: usize,
    k: usize,
    big: &BigArena,
    probe_buf: &mut Vec<Integer>,
) -> Option<(DenseMatrix, Coeff8)> {
    materialize_into(levels, n * k, probe_buf);
    let x: &[Integer] = probe_buf;
    // s = sum u_i x_i mod M
    let mut s = Integer::from(0u32);
    for (u, v) in weights.iter().zip(x.iter()) {
        s += u * v;
    }
    let s_mod = symmetric(&s, modulus);
    if let Some((_num, den)) = reconstruct_rational(&s_mod, modulus, 30) {
        if let Some(res) = build_with_denominator(a_int, b_int, x, &den, modulus, n, k, big) {
            return Some(res);
        }
    }
    // Direct per-coordinate reconstruction.
    let mut rats = Vec::with_capacity(n * k);
    for v in x {
        let v = symmetric(v, modulus);
        rats.push(reconstruct_rational(&v, modulus, 12)?);
    }
    build_and_certify(a_int, b_int, &rats, n, k, modulus, big)
}

fn build_with_denominator(
    a_int: &[Integer],
    b_int: &[Integer],
    x: &[Integer],
    den: &Integer,
    modulus: &Integer,
    n: usize,
    k: usize,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let nums: Vec<Integer> = if x.len() >= 1024 {
        x.par_iter()
            .map(|v| symmetric(&(v * den), modulus))
            .collect()
    } else {
        x.iter().map(|v| symmetric(&(v * den), modulus)).collect()
    };
    certify_ints(a_int, b_int, &nums, den, n, k, Some(modulus), big)
}

fn build_and_certify(
    a_int: &[Integer],
    b_int: &[Integer],
    rats: &[(Integer, Integer)],
    n: usize,
    k: usize,
    modulus: &Integer,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    let mut l = Integer::from(1u32);
    for (_, d) in rats {
        let g = Integer::from(l.clone().unsigned_abs().gcd(d.clone().unsigned_abs()));
        l = (&l / g) * d.clone();
    }
    let mut nums = Vec::with_capacity(rats.len());
    for (num, den) in rats {
        nums.push(num * (&l / den));
    }
    certify_ints(a_int, b_int, &nums, &l, n, k, Some(modulus), big)
}

#[cfg(test)]
thread_local! {
    /// Number of certificates that took the norm-bound shortcut on this
    /// thread. Kept per-thread rather than process-global because the fast-path
    /// tests below exercise `certify_ints` concurrently, and a shared counter
    /// would attribute their hits to the test inspecting it.
    static NORM_BOUND_HITS: std::cell::Cell<usize> = std::cell::Cell::new(0);
}

/// `max |v_i|` over a vector of integers (zero for the empty vector).
fn max_abs(v: &[Integer]) -> Integer {
    let mut m = Integer::from(0u32);
    for x in v {
        let a = Integer::from(x.clone().unsigned_abs());
        if a > m {
            m = a;
        }
    }
    m
}

/// FLINT's `solve_dixon_den` norm-bound certificate.
///
/// The candidate satisfies `A * nums == den * B (mod M)`. Every entry of
/// `A * nums - den * B` is bounded by `n * ||A||_inf * ||nums||_inf +
/// den * ||B||_inf`; when that is strictly below `M` the residual is zero as
/// an integer, so the full big-integer matrix multiplication can be skipped.
fn norm_bound_holds(
    a_int: &[Integer],
    b_int: &[Integer],
    nums: &[Integer],
    den: &Integer,
    n: usize,
    modulus: &Integer,
) -> bool {
    if *den <= 0 {
        return false;
    }
    let amax = max_abs(a_int);
    if amax == 0 {
        return true;
    }
    let zmax = max_abs(nums);
    if zmax == 0 {
        // The solution is identically zero; the residual is `-den * B` whose
        // bound is just the second term.
        let bmax = max_abs(b_int);
        let bound = den.clone() * bmax;
        return bound < *modulus;
    }
    let bmax = max_abs(b_int);
    let bound = Integer::from(n as u64) * amax * zmax + den.clone() * bmax;
    bound < *modulus
}

fn certify_ints(
    a_int: &[Integer],
    b_int: &[Integer],
    nums: &[Integer],
    den: &Integer,
    n: usize,
    k: usize,
    modulus: Option<&Integer>,
    big: &BigArena,
) -> Option<(DenseMatrix, Coeff8)> {
    if *den == 0 {
        return None;
    }
    let (nums, den) = if *den < 0 {
        (nums.iter().map(|v| -v.clone()).collect(), -den.clone())
    } else {
        (nums.to_vec(), den.clone())
    };
    let certified = match modulus {
        Some(m) => norm_bound_holds(a_int, b_int, &nums, &den, n, m),
        None => false,
    };
    #[cfg(test)]
    if certified {
        NORM_BOUND_HITS.with(|hits| hits.set(hits.get() + 1));
    }
    if !certified {
        let lhs = matmul_int(a_int, &nums, n, n, k);
        let rhs: Vec<Integer> = b_int.iter().map(|v| v.clone() * &den).collect();
        if lhs != rhs {
            return None;
        }
    }
    let x = DenseMatrix::from_integer(n, k, nums, big);
    Some((x, integer_to_coeff8(den, big)))
}

fn integerize(mut values: Vec<Coeff8>, big: &BigArena) -> Option<(Vec<Integer>, Integer)> {
    let mut den = Integer::from(1u32);
    let vals: Vec<BigVal> = values.iter().map(|&c| c.to_bigval(big)).collect();
    for v in &vals {
        let g = Integer::from(den.clone().unsigned_abs().gcd(v.den.clone().unsigned_abs()));
        den = (&den / g) * v.den.clone();
    }
    let mut out = Vec::with_capacity(vals.len());
    for v in vals {
        out.push(v.num * (&den / v.den));
    }
    values.clear();
    Some((out, den))
}

fn matrix_from_flat(ints: &[Integer], rows: usize, cols: usize, big: &BigArena) -> DenseMatrix {
    DenseMatrix::from_integer(rows, cols, ints.to_vec(), big)
}

fn int_from_u64(v: &[u64]) -> Vec<Integer> {
    v.iter().map(|&x| Integer::from(x)).collect()
}

fn scale_int(v: &[u64], s: &Integer) -> Vec<Integer> {
    v.iter().map(|&x| Integer::from(x) * s).collect()
}

fn div_exact(v: &mut [Integer], d: &Integer) -> bool {
    for x in v.iter_mut() {
        let q = &*x / d;
        if &q * d != *x {
            return false;
        }
        *x = q;
    }
    true
}

/// `A * y` for a small-integer `A` (i128 accumulation) or a general integer
/// matrix (big-integer fallback).
fn matmul_maybe_small(
    a_int: &[Integer],
    a_small: Option<&[i64]>,
    y: &[u64],
    n: usize,
    k: usize,
) -> Vec<Integer> {
    match a_small {
        Some(a) => {
            let mut out = vec![Integer::from(0u32); n * k];
            let mut acc = vec![0i128; k];
            for i in 0..n {
                acc.iter_mut().for_each(|v| *v = 0);
                for t in 0..n {
                    let av = a[i * n + t] as i128;
                    if av == 0 {
                        continue;
                    }
                    let row = &y[t * k..(t + 1) * k];
                    for j in 0..k {
                        acc[j] += av * row[j] as i128;
                    }
                }
                for j in 0..k {
                    out[i * k + j] = int128_to_integer(acc[j]);
                }
            }
            out
        }
        None => matmul_int(a_int, &int_from_u64(y), n, n, k),
    }
}

#[inline]
fn int128_to_integer(v: i128) -> Integer {
    match i64::try_from(v) {
        Ok(x) => Integer::from(x),
        Err(_) => {
            let neg = v < 0;
            Integer::from_sign_and_abs(!neg, Natural::from(v.unsigned_abs()))
        }
    }
}

fn matmul_int(a: &[Integer], x: &[Integer], n: usize, m: usize, k: usize) -> Vec<Integer> {
    let mut out = vec![Integer::from(0u32); n * k];
    for i in 0..n {
        for t in 0..m {
            let av = &a[i * m + t];
            if *av == 0 {
                continue;
            }
            for j in 0..k {
                out[i * k + j] += av * &x[t * k + j];
            }
        }
    }
    out
}

fn probe_weights(len: usize) -> Vec<Integer> {
    // Signed ±1 weights keep the probe's numerator roughly at the scale of a
    // single entry (a positive 0..15 combination can be 100x larger, which
    // forces several extra lifting digits before reconstruction is possible).
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            Integer::from(((state >> 40) & 3) as i32 - 2)
        })
        .collect()
}

/// Fixed deterministic 4-bit probe weights for the multi-modular scalar probe.
fn probe_weights_u64(len: usize) -> Vec<u64> {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 40) & 0xF
        })
        .collect()
}

fn matmul_mod_p(a: &[u64], b: &[u64], n: usize, m: usize, k: usize, p: u64) -> Vec<u64> {
    // Delay reduction: a row of products is accumulated in `u128` and reduced
    // once per output element. With 59-bit primes a product is < 2^118, so we
    // reduce whenever the accumulator would leave the safe 127-bit window.
    let mut out = vec![0u64; n * k];
    let mut acc = vec![0u128; k];
    for i in 0..n {
        acc.iter_mut().for_each(|v| *v = 0);
        for t in 0..m {
            let av = a[i * m + t] as u128;
            if av == 0 {
                continue;
            }
            let row = &b[t * k..(t + 1) * k];
            for j in 0..k {
                acc[j] += av * row[j] as u128;
                if acc[j] >> 127 != 0 {
                    acc[j] %= p as u128;
                }
            }
        }
        for j in 0..k {
            out[i * k + j] = (acc[j] % p as u128) as u64;
        }
    }
    out
}

fn invert_mod_p(a: &[u64], n: usize, p: u64) -> Option<Vec<u64>> {
    let width = 2 * n;
    let mut aug = vec![0u64; n * width];
    for i in 0..n {
        for j in 0..n {
            aug[i * width + j] = a[i * n + j];
        }
        aug[i * width + n + i] = 1;
    }
    gauss_jordan(&mut aug, n, width, n, p)?;
    let mut inv = vec![0u64; n * n];
    for i in 0..n {
        for j in 0..n {
            inv[i * n + j] = aug[i * width + n + j];
        }
    }
    Some(inv)
}

/// 64-bit-prime Montgomery arithmetic with `R = 2^64` and Barrett reduction
/// for delay-accumulated dot products.
///
/// A `u128 % p` compiles to the `__umodti3` software routine; the Montgomery
/// product uses two `mulx`-style 64x64->128 products and no division, and
/// [`Mod59::reduce`] applies a precomputed reciprocal to an accumulated sum.
#[derive(Clone, Copy)]
struct Mod59 {
    p: u64,
    ninv: u64,
    /// `R^2 mod p`.
    r2: u64,
    /// `floor(2^128 / p)` (Barrett reciprocal).
    mu: u128,
}

impl Mod59 {
    #[inline]
    fn new(p: u64) -> Self {
        let mut inv = 1u64;
        for _ in 0..6 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(p.wrapping_mul(inv)));
        }
        let r = ((1u128 << 64) % p as u128) as u64;
        let r2 = ((r as u128 * r as u128) % p as u128) as u64;
        Self {
            p,
            ninv: inv.wrapping_neg(),
            r2,
            mu: u128::MAX / p as u128,
        }
    }

    #[inline(always)]
    fn mul(&self, a: u64, b: u64) -> u64 {
        let t = a as u128 * b as u128;
        let m = (t as u64).wrapping_mul(self.ninv);
        let r = ((t + (m as u128) * (self.p as u128)) >> 64) as u64;
        if r >= self.p {
            r - self.p
        } else {
            r
        }
    }

    #[inline(always)]
    fn to_mont(&self, x: u64) -> u64 {
        self.mul(x, self.r2)
    }

    #[inline(always)]
    fn from_mont(&self, x: u64) -> u64 {
        self.mul(x, 1)
    }

    /// Multiplicative inverse of a non-zero Montgomery value via extended
    /// GCD on the normal residue.
    #[inline]
    fn inv(&self, a: u64) -> u64 {
        let x = self.from_mont(a);
        let inv = zym_core::Nmod::new(self.p)
            .inv(x)
            .expect("non-zero residue below the prime");
        self.to_mont(inv)
    }

    /// Barrett reduction of a delay-accumulated sum.
    #[inline(always)]
    fn reduce(&self, x: u128) -> u64 {
        let q = mul_hi_u128(x, self.mu);
        let mut r = x - q * (self.p as u128);
        let p = self.p as u128;
        if r >= p {
            r -= p;
        }
        if r >= p {
            r -= p;
        }
        r as u64
    }
}

/// High 128 bits of a 128x128-bit product.
#[inline(always)]
fn mul_hi_u128(a: u128, b: u128) -> u128 {
    const M: u128 = u64::MAX as u128;
    let a0 = a & M;
    let a1 = a >> 64;
    let b0 = b & M;
    let b1 = b >> 64;
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let mid = (p00 >> 64) + (p01 & M) + (p10 & M);
    let lo = (p00 & M) + ((mid & M) << 64);
    let carry = u128::from(lo < (p00 & M));
    p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64) + carry
}

/// Per-thread workspace reused across primes in `solve_multi_mod`.
///
/// Every buffer is allocated once per Rayon worker; a prime's reduction, LU
/// factorisation, and triangular solves then perform no heap allocation of
/// their own (the returned solution is cloned into the residue list).
struct ModSolveScratch {
    ap: Vec<u64>,
    bp: Vec<u64>,
    lu: Vec<u64>,
    perm: Vec<usize>,
    acc: Vec<u128>,
    dot: Vec<u128>,
    y: Vec<u64>,
    x: Vec<u64>,
    diag: Vec<u64>,
}

impl ModSolveScratch {
    fn new(n: usize, k: usize) -> Self {
        Self {
            ap: Vec::with_capacity(n * n),
            bp: Vec::with_capacity(n * k),
            lu: vec![0u64; n * n],
            perm: vec![0usize; n],
            acc: vec![0u128; k],
            dot: vec![0u128; k],
            y: vec![0u64; n * k],
            x: vec![0u64; n * k],
            diag: vec![0u64; n],
        }
    }

    /// Reduces an integer vector modulo `p` into `out`, using the unpacked
    /// small-integer image when available.
    fn reduce_into(ints: &[Integer], small: Option<&[i64]>, p: u64, out: &mut Vec<u64>) {
        out.clear();
        match small {
            Some(vals) => out.extend(
                vals.iter()
                    .map(|&v| (v as i128).rem_euclid(p as i128) as u64),
            ),
            None => out.extend(ints.iter().map(|v| integer_mod_u64(v, p))),
        }
    }

    /// Solves `A x = B mod p` for the current `ap`/`bp` buffers (Doolittle LU
    /// with partial pivoting), writing the solution into `self.x` and returning
    /// the modular determinant.
    fn solve_mod_p(&mut self, n: usize, k: usize, p: u64) -> Option<u64> {
        let Self {
            ap,
            bp,
            lu,
            perm,
            acc,
            dot,
            y,
            x,
            diag,
        } = self;
        debug_assert_eq!(ap.len(), n * n);
        debug_assert_eq!(bp.len(), n * k);
        let mf = Mod59::new(p);
        // `n * (p-1)^2 < 2^127` means the delay accumulator can never overflow
        // within one triangular solve, so the per-product guard is skipped.
        let acc_safe = (p as u128)
            .saturating_mul(p as u128)
            .saturating_mul(n as u128)
            < (1u128 << 127);

        // Doolittle LU in Montgomery form: two muls per inner update, no
        // `u128 %` divisions.
        lu.clear();
        lu.extend(ap.iter().map(|&v| mf.to_mont(v)));
        for (i, slot) in perm.iter_mut().enumerate() {
            *slot = i;
        }
        let mut det = 1u64;
        let mut negate = false;
        for col in 0..n {
            let piv = (col..n).find(|&r| lu[r * n + col] != 0)?;
            if piv != col {
                for c in 0..n {
                    lu.swap(piv * n + c, col * n + c);
                }
                perm.swap(piv, col);
                negate = !negate;
            }
            let diag_m = lu[col * n + col];
            det = ((det as u128 * mf.from_mont(diag_m) as u128) % p as u128) as u64;
            let inv_m = mf.inv(diag_m);
            diag[col] = inv_m;
            for r in col + 1..n {
                let f = mf.mul(lu[r * n + col], inv_m);
                lu[r * n + col] = f;
                if f == 0 {
                    continue;
                }
                for c in col + 1..n {
                    let sub = mf.mul(f, lu[col * n + c]);
                    let cur = lu[r * n + c];
                    lu[r * n + c] = if cur >= sub { cur - sub } else { cur + p - sub };
                }
            }
        }

        // Right-hand side into Montgomery form.
        for v in bp.iter_mut() {
            *v = mf.to_mont(*v);
        }

        // Forward substitution: L y = P b (unit diagonal).
        for i in 0..n {
            for v in acc.iter_mut() {
                *v = 0;
            }
            for t in 0..i {
                let l = lu[i * n + t] as u128;
                if l == 0 {
                    continue;
                }
                let row = t * k;
                for j in 0..k {
                    acc[j] += l * y[row + j] as u128;
                    if !acc_safe && acc[j] >> 127 != 0 {
                        acc[j] = mf.reduce(acc[j]) as u128;
                    }
                }
            }
            let src = perm[i] * k;
            let row = i * k;
            for j in 0..k {
                // The accumulator holds raw products of Montgomery values,
                // i.e. `R^2 * sum`; one Montgomery reduction restores `mont(sum)`.
                let sub = mf.from_mont(mf.reduce(acc[j]));
                y[row + j] = if bp[src + j] >= sub {
                    bp[src + j] - sub
                } else {
                    bp[src + j] + p - sub
                };
            }
        }

        // Back substitution: U x = y.
        for i in (0..n).rev() {
            for v in dot.iter_mut() {
                *v = 0;
            }
            for t in i + 1..n {
                let u = lu[i * n + t] as u128;
                if u == 0 {
                    continue;
                }
                let row = t * k;
                for j in 0..k {
                    dot[j] += u * x[row + j] as u128;
                    if !acc_safe && dot[j] >> 127 != 0 {
                        dot[j] = mf.reduce(dot[j]) as u128;
                    }
                }
            }
            let inv = diag[i];
            for j in 0..k {
                let sub = mf.from_mont(mf.reduce(dot[j]));
                let diff = if y[i * k + j] >= sub {
                    y[i * k + j] - sub
                } else {
                    y[i * k + j] + p - sub
                };
                x[i * k + j] = mf.mul(diff, inv);
            }
        }

        // Back to normal residues for the CRT residues list.
        for v in x.iter_mut() {
            *v = mf.from_mont(*v);
        }
        if negate {
            det = if det == 0 { 0 } else { p - det };
        }
        Some(det)
    }
}

/// Reduces `aug` (n x width, first `pivot_cols` columns form the system) and
/// requires a full-rank leading block.
fn gauss_jordan(aug: &mut [u64], n: usize, width: usize, pivot_cols: usize, p: u64) -> Option<()> {
    // Division-free field arithmetic in the O(n^2 * width) elimination.
    let m = zym_core::Nmod::new(p);
    for col in 0..pivot_cols {
        let piv = (col..n).find(|&r| aug[r * width + col] != 0)?;
        if piv != col {
            for c in 0..width {
                aug.swap(piv * width + c, col * width + c);
            }
        }
        let inv = m.inv(aug[col * width + col]).expect("non-zero pivot");
        for c in col..width {
            aug[col * width + c] = m.mul(aug[col * width + c], inv);
        }
        for r in 0..n {
            if r == col {
                continue;
            }
            let f = aug[r * width + col];
            if f == 0 {
                continue;
            }
            for c in col..width {
                let sub = m.mul(f, aug[col * width + c]);
                aug[r * width + c] = m.sub(aug[r * width + c], sub);
            }
        }
    }
    Some(())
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
        fn range(&mut self, lo: i64, hi: i64) -> i64 {
            lo + ((self.next() >> 33) % ((hi - lo + 1) as u64)) as i64
        }
    }

    /// `A * Z` exactly (Z has `k` columns).
    fn matvec(a: &[Integer], z: &[Integer], n: usize, k: usize) -> Vec<Integer> {
        let mut out = vec![Integer::from(0u32); n * k];
        for i in 0..n {
            for t in 0..n {
                for j in 0..k {
                    out[i * k + j] += &a[i * n + t] * &z[t * k + j];
                }
            }
        }
        out
    }

    fn residual_bound(
        a: &[Integer],
        b: &[Integer],
        nums: &[Integer],
        den: &Integer,
        n: usize,
    ) -> Integer {
        Integer::from(n as u64) * max_abs(a) * max_abs(nums) + den.clone() * max_abs(b)
    }

    fn run_case(n: usize, k: usize, scale_bits: u32, seed: u64) {
        let big = BigArena::new();
        let mut rng = Rng(seed);
        let scale = Integer::from(1u32) << scale_bits;
        let mut a: Vec<Integer> = (0..n * n)
            .map(|_| Integer::from(rng.range(-40, 40)) * &scale)
            .collect();
        // Keep A non-singular by making the diagonal dominant.
        for i in 0..n {
            a[i * n + i] += Integer::from(10_000u32) * &scale;
        }
        let z: Vec<Integer> = (0..n * k)
            .map(|_| Integer::from(rng.range(-30, 30)) * &scale)
            .collect();
        let b = matvec(&a, &z, n, k);
        let den = Integer::from(1u32);

        // The candidate is exact, so every modulus must certify it.
        let huge =
            (residual_bound(&a, &b, &z, &den, n) + Integer::from(1u32)) * Integer::from(4u32);
        NORM_BOUND_HITS.with(|hits| hits.set(0));
        let certified = certify_ints(&a, &b, &z, &den, n, k, Some(&huge), &big);
        assert!(certified.is_some(), "exact candidate must certify");
        assert!(
            NORM_BOUND_HITS.with(|hits| hits.get()) >= 1,
            "large modulus must use the norm-bound certificate"
        );

        // The norm test's premise: residual zero iff the bound is below M.
        let bound = residual_bound(&a, &b, &z, &den, n);
        assert!(bound < huge);
        let tight = bound.clone() + Integer::from(1u32);
        assert!(norm_bound_holds(&a, &b, &z, &den, n, &tight));
        let too_small = bound.clone() / Integer::from(2u32);
        assert!(!norm_bound_holds(&a, &b, &z, &den, n, &too_small));

        // Explicit path: with a small modulus the certificate falls back to
        // `A * Z == den * B`, which still accepts the exact candidate.
        NORM_BOUND_HITS.with(|hits| hits.set(0));
        let explicit = certify_ints(&a, &b, &z, &den, n, k, Some(&small_modulus(&bound)), &big);
        assert!(explicit.is_some(), "explicit matmul must accept");
        assert_eq!(
            NORM_BOUND_HITS.with(|hits| hits.get()),
            0,
            "small modulus must not use the norm bound"
        );

        // A congruent-but-wrong candidate cannot slip through: its norm is at
        // least M, so the bound fails and the explicit product rejects it.
        let m = tight.clone();
        let mut wrong = z.clone();
        wrong[0] += &m;
        let wrong_bound = residual_bound(&a, &b, &wrong, &den, n);
        assert!(!norm_bound_holds(&a, &b, &wrong, &den, n, &m));
        assert!(wrong_bound >= m);
        let rejected = certify_ints(&a, &b, &wrong, &den, n, k, Some(&m), &big);
        assert!(
            rejected.is_none(),
            "wrong congruent candidate must be rejected"
        );
    }

    fn small_modulus(bound: &Integer) -> Integer {
        // Just below the bound: forces the explicit product path.
        (bound.clone() / Integer::from(2u32)).max(Integer::from(2u32))
    }

    #[test]
    fn norm_bound_certificate_small_entries() {
        run_case(4, 1, 0, 0xA11CE);
        run_case(6, 3, 0, 0xB0B);
    }

    #[test]
    fn norm_bound_certificate_large_entries() {
        run_case(5, 2, 80, 0xC0FFEE);
        run_case(6, 1, 160, 0xDEADBEEF);
    }
}

#[cfg(test)]
mod mod59_tests {
    use super::*;

    #[test]
    fn barrett_matches_division() {
        let mut state = 0x1234_5678u64;
        for &p in &[
            576_460_752_303_423_433u64,
            65_537,
            998_244_353,
            3,
            1_000_003,
        ] {
            let mf = Mod59::new(p);
            for _ in 0..5000 {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let hi = state as u128;
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let x = (hi << 64) | state as u128;
                assert_eq!(mf.reduce(x), (x % p as u128) as u64, "p={p} x={x}");
            }
        }
    }

    #[test]
    fn mont59_product_matches_division() {
        let mut state = 0xdead_beefu64;
        for &p in &[576_460_752_303_423_433u64, 998_244_353, 1_000_003] {
            let mf = Mod59::new(p);
            for _ in 0..5000 {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let a = state % p;
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let b = state % p;
                let got = mf.from_mont(mf.mul(mf.to_mont(a), mf.to_mont(b)));
                assert_eq!(got as u128, a as u128 * b as u128 % p as u128, "p={p}");
            }
        }
    }

    #[test]
    fn mont_solve_matches_independent_reference() {
        use zym_core::Nmod;
        let p = primes::primes_59bit_cached()[0];
        for n in [3usize, 8, 17, 32] {
            let k = 4usize;
            let mut state = 0x5eedu64 ^ n as u64;
            let mut a = vec![0u64; n * n];
            for v in a.iter_mut() {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                *v = state % p;
            }
            for i in 0..n {
                a[i * n + i] = (a[i * n + i] + 1) % p;
            }
            let mut b = vec![0u64; n * k];
            for v in b.iter_mut() {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                *v = state % p;
            }
            let mut scratch = ModSolveScratch::new(n, k);
            scratch.ap.extend_from_slice(&a);
            scratch.bp.extend_from_slice(&b);
            let det = scratch.solve_mod_p(n, k, p).expect("nonsingular");
            // Reference: plain Gauss-Jordan with u128 %.
            let m = Nmod::new(p);
            let mut det_ref = 1u64;
            let mut aug = vec![0u64; n * (n + k)];
            for i in 0..n {
                aug[i * (n + k)..i * (n + k) + n].copy_from_slice(&a[i * n..(i + 1) * n]);
                aug[i * (n + k) + n..(i + 1) * (n + k)].copy_from_slice(&b[i * k..(i + 1) * k]);
            }
            for col in 0..n {
                let piv = (col..n).find(|&r| aug[r * (n + k) + col] != 0).unwrap();
                if piv != col {
                    for c in 0..n + k {
                        aug.swap(piv * (n + k) + c, col * (n + k) + c);
                    }
                    det_ref = if det_ref == 0 { 0 } else { p - det_ref };
                }
                det_ref = m.mul(det_ref, aug[col * (n + k) + col]);
                let inv = m.inv(aug[col * (n + k) + col]).unwrap();
                for c in col..n + k {
                    aug[col * (n + k) + c] = m.mul(aug[col * (n + k) + c], inv);
                }
                for r in 0..n {
                    if r == col {
                        continue;
                    }
                    let f = aug[r * (n + k) + col];
                    if f == 0 {
                        continue;
                    }
                    for c in col..n + k {
                        let sub = m.mul(f, aug[col * (n + k) + c]);
                        aug[r * (n + k) + c] = m.sub(aug[r * (n + k) + c], sub);
                    }
                }
            }
            assert_eq!(det, det_ref, "n={n} det");
            for i in 0..n {
                for j in 0..k {
                    assert_eq!(
                        scratch.x[i * k + j],
                        aug[i * (n + k) + n + j],
                        "n={n} x[{i}][{j}]"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod fast_path_tests {
    use super::*;

    fn dominant(n: usize, seed: u64) -> DenseMatrix {
        let mut state = seed;
        let mut vals = Vec::with_capacity(n * n);
        for _ in 0..n * n {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            vals.push(((state >> 33) as i64 % 19) - 9);
        }
        let mut a = DenseMatrix::from_i64(n, n, &vals);
        for i in 0..n {
            a.set(i, i, Coeff8::from_small_int_const(10_000 + i as i64));
        }
        a
    }

    fn rhs(n: usize, seed: u64) -> DenseMatrix {
        let mut state = seed;
        let vals: Vec<i64> = (0..n)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                ((state >> 34) as i64 % 37) - 18
            })
            .collect();
        DenseMatrix::from_i64(n, 1, &vals)
    }

    fn wide_dominant(n: usize, seed: u64, bound: i64) -> DenseMatrix {
        let mut state = seed;
        let span = (2 * bound + 1) as u64;
        let mut vals = Vec::with_capacity(n * n);
        for _ in 0..n * n {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            vals.push((state % span) as i64 - bound);
        }
        let mut a = DenseMatrix::from_i64(n, n, &vals);
        for i in 0..n {
            a.set(i, i, Coeff8::from_small_int_const(10_000 + i as i64));
        }
        a
    }

    /// The dynamic i128/local-integer FFLU must agree with the multi-modular
    /// solver across the small-n crossover, including matrices whose Bareiss
    /// products overflow i128 mid-elimination.
    #[test]
    fn fflu_dynamic_matches_multi_mod_small() {
        let big = BigArena::new();
        for &bound in &[9i64, 1_000_000] {
            for n in [5usize, 6, 8, 10, 12, 16] {
                for seed in [3u64, 0x5151, 0xfeed] {
                    let a = wide_dominant(n, seed, bound);
                    let b = rhs(n, seed ^ 0x99);
                    let r1 = solve_fflu(&a, &b, &big);
                    let r2 = solve_multi_mod(&a, &b, &big);
                    match (r1, r2) {
                        (Some((x1, d1)), Some((x2, d2))) => {
                            for i in 0..n {
                                let lhs = x1.get(i, 0).mul(d2, &big);
                                let rhs = x2.get(i, 0).mul(d1, &big);
                                assert!(
                                    lhs.content_eq(rhs, &big),
                                    "bound={bound} n={n} seed={seed} row {i}"
                                );
                            }
                            // The modular solver may return a
                            // non-primitive (X, den) pair; the row-wise
                            // cross-multiplication above is the contract.
                            for i in 0..n {
                                let mut acc = Coeff8::ZERO;
                                for j in 0..n {
                                    acc = acc.add(a.get(i, j).mul(x1.get(j, 0), &big), &big);
                                }
                                assert!(
                                    acc.content_eq(b.get(i, 0).mul(d1, &big), &big),
                                    "certificate bound={bound} n={n} seed={seed}"
                                );
                            }
                        }
                        (None, None) => {}
                        (l, r) => panic!(
                            "fflu/multimod disagree bound={bound} n={n} seed={seed}: {:?} {:?}",
                            l.is_some(),
                            r.is_some()
                        ),
                    }
                }
            }
        }
    }

    /// The two-prime u128 path must agree with the fraction-free reference,
    /// and large entries (whose Hadamard bound exceeds 2^122) must fall back
    /// to the generic solvers rather than reconstruct incorrectly.
    #[test]
    fn two_prime_small_matches_fflu_and_falls_back() {
        let big = BigArena::new();
        for n in [5usize, 6, 8, 10, 12] {
            for seed in [11u64, 0x777, 0xbeef] {
                let a = wide_dominant(n, seed, 20);
                let b = rhs(n, seed ^ 0x55);
                let (x1, d1) = solve(&a, &b, &big).expect("solve");
                let (x2, d2) = solve_fflu(&a, &b, &big).expect("fflu");
                for i in 0..n {
                    let lhs = x1.get(i, 0).mul(d2, &big);
                    let rhs_v = x2.get(i, 0).mul(d1, &big);
                    assert!(lhs.content_eq(rhs_v, &big), "n={n} seed={seed} row {i}");
                }
                for i in 0..n {
                    let mut acc = Coeff8::ZERO;
                    for j in 0..n {
                        acc = acc.add(a.get(i, j).mul(x1.get(j, 0), &big), &big);
                    }
                    assert!(
                        acc.content_eq(b.get(i, 0).mul(d1, &big), &big),
                        "certificate n={n} seed={seed} row {i}"
                    );
                }
            }
        }
        // Entries up to 1e12 push the bound past 2^122: the two-prime path
        // declines and the generic dispatch still certifies.
        let a = wide_dominant(8, 0x1234, 1_000_000_000_000);
        let b = rhs(8, 0x4321);
        let (x, den) = solve(&a, &b, &big).expect("fallback solve");
        assert!(certify_ints_solution(&a, &b, &x, den, &big));
    }

    fn certify_ints_solution(
        a: &DenseMatrix,
        b: &DenseMatrix,
        x: &DenseMatrix,
        den: Coeff8,
        big: &BigArena,
    ) -> bool {
        for i in 0..a.rows {
            let mut acc = Coeff8::ZERO;
            for j in 0..a.rows {
                acc = acc.add(a.get(i, j).mul(x.get(j, 0), big), big);
            }
            if !acc.content_eq(b.get(i, 0).mul(den, big), big) {
                return false;
            }
        }
        true
    }

    /// The zero-allocation 59-bit lifter must agree with the fraction-free
    /// reference across the measured crossover sizes.
    #[test]
    fn dixon_matches_fflu_across_sizes() {
        let big = BigArena::new();
        for n in [12usize, 16, 20, 24, 32] {
            let a = dominant(n, 0xA11CE + n as u64);
            let b = rhs(n, 0xB0B + n as u64);
            let (x1, d1) = solve_fflu(&a, &b, &big).expect("fflu solves");
            let (x2, d2) = solve_dixon(&a, &b, &big).expect("dixon solves");
            for i in 0..n {
                // x1/d1 == x2/d2  <=>  x1*d2 == x2*d1.
                let lhs = x1.get(i, 0).mul(d2, &big);
                let rhs = x2.get(i, 0).mul(d1, &big);
                assert!(lhs.content_eq(rhs, &big), "n={n} row {i}");
            }
            // And the certificate holds for the returned pair.
            for i in 0..n {
                let mut acc = Coeff8::ZERO;
                for j in 0..n {
                    acc = acc.add(a.get(i, j).mul(x2.get(j, 0), &big), &big);
                }
                assert!(acc.content_eq(b.get(i, 0).mul(d2, &big), &big), "n={n}");
            }
        }
    }

    /// Timing probe for the `solve_fflu` vs 59-bit Dixon crossover. Run with
    /// `cargo test -p zym-linalg --release --lib -- --ignored --nocapture
    /// dixon_vs_fflu`.
    #[test]
    #[ignore]
    fn dixon_vs_fflu_timings() {
        let big = BigArena::new();
        for n in [4usize, 5, 6, 8, 10, 12, 16, 20, 24, 32] {
            let a = dominant(n, 0xA11CE + n as u64);
            let b = rhs(n, 0xB0B + n as u64);
            let time = |f: &dyn Fn() -> Option<(DenseMatrix, Coeff8)>| {
                let mut best = f64::INFINITY;
                for _ in 0..5 {
                    let t = std::time::Instant::now();
                    let out = f();
                    let dt = t.elapsed().as_secs_f64() * 1e3;
                    std::hint::black_box(out.is_some());
                    if dt < best {
                        best = dt;
                    }
                }
                best
            };
            let fflu = time(&|| solve_fflu(&a, &b, &big));
            let dixon = time(&|| solve_dixon(&a, &b, &big));
            let bm = {
                let mut state = 0xB0B + n as u64;
                let vals: Vec<i64> = (0..n * n)
                    .map(|_| {
                        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                        ((state >> 34) as i64 % 37) - 18
                    })
                    .collect();
                DenseMatrix::from_i64(n, n, &vals)
            };
            let fflu_m = time(&|| solve_fflu(&a, &bm, &big));
            let dixon_m = time(&|| solve_dixon(&a, &bm, &big));
            let multi = time(&|| solve_multi_mod(&a, &b, &big));
            let multi_m = time(&|| solve_multi_mod(&a, &bm, &big));
            eprintln!(
                "n={n} k=1: fflu={fflu:.4} dixon={dixon:.4} multi={multi:.4} | k=n: fflu={fflu_m:.4} dixon={dixon_m:.4} multi={multi_m:.4}"
            );
        }
    }

    /// Entries large enough that `n*||A||∞ >= 2^60` must fall back to the
    /// generic BigInt lifter without changing the result.
    #[test]
    fn dixon_large_entries_fall_back() {
        let big = BigArena::new();
        let n = 16usize;
        let mut a = DenseMatrix::zeros(n, n);
        let scale = Coeff8::from_small_int_const(1i64 << 40);
        for i in 0..n {
            for j in 0..n {
                let v = ((i * 7 + j * 13) as i64 % 5) - 2;
                a.set(i, j, Coeff8::from_small_int_const(v).mul(scale, &big));
            }
            a.set(
                i,
                i,
                Coeff8::from_small_int_const(1i64 << 58).add(
                    Coeff8::from_small_int_const(i as i64).mul(scale, &big),
                    &big,
                ),
            );
        }
        // n * 2^58 > 2^60 declines the zero-allocation path; the generic
        // BigInt lifter must return the same solution.
        let b = rhs(n, 0xD00D);
        let (x1, d1) = solve_fflu(&a, &b, &big).expect("fflu solves");
        let (x2, d2) = solve_dixon(&a, &b, &big).expect("dixon solves");
        for i in 0..n {
            let lhs = x1.get(i, 0).mul(d2, &big);
            let rhs_v = x2.get(i, 0).mul(d1, &big);
            assert!(lhs.content_eq(rhs_v, &big), "row {i}");
        }
    }
}
