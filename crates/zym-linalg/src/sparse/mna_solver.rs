//! Heterogeneous symbolic circuit solver for MNA systems.
//!
//! Given a sparse `Y(s) in Z[s]^{n x n}` and excitation `j(s)`, the pipeline is
//! entirely modular:
//!
//! 1. Markowitz ordering + one-time [`SparseLuPlan`] compilation;
//! 2. degree bound `D_s`, FFT length `B = 2^ceil(log2(D_s + 1))`, and 30-bit
//!    Fourier primes `p = 1 (mod B)`;
//! 3. evaluate at `B` roots `shift * omega^j`, replay the compiled plan for
//!    every `(prime, j)` in parallel, and batched-inverse-NTT the solution and
//!    determinant values;
//! 4. CRT the polynomial coefficients and cancel `gcd(N, D)` with
//!    `zym-factor`, yielding the canonical rational transfer function.
//!
//! Verification is an exact polynomial identity `Y(s) N(s) == D(s) j(s)`, so
//! the result is certified, not merely reconstructed.

use std::collections::BTreeMap;

use zym_core::primes::{is_prime_u64, pow_mod_u64, primitive_root};
use zym_core::{Arena, BigArena, Coeff8};
use zym_factor::gcd as poly_gcd;
use zym_poly::ctx::{MPolyCtx, Ordering as MonoOrder};
use zym_poly::fft::ntt30::stockham_radix2_inverse;
use zym_poly::fft::primes::NTT_PRIMES_30;
use zym_poly::mpoly::MPoly;

use crate::crt::CrtAccumulator;
use crate::sparse::csr::CsrMatrix;
use crate::sparse::etree::{compile_with_ordering, SparseLuPlan, SparseSolveScratch};
use crate::sparse::ordering::{fill_for_order, markowitz_order, Ordering};
use crate::sparse::spoly::SPoly;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MnaError {
    NotSquare,
    RhsLength,
    StructurallySingular,
    DegreeTooLarge(u32),
    NoUsablePrime,
    SingularAllPoints,
    VerificationFailed,
    /// A cached topology plan was reused for a system with a different
    /// sparsity pattern.
    PatternMismatch,
}

/// Sparse MNA system `Y(s) V(s) = j(s)`.
#[derive(Clone, Debug)]
pub struct MnaSystem {
    pub y: CsrMatrix<SPoly>,
    pub j: Vec<SPoly>,
}

impl MnaSystem {
    pub fn from_entries(
        n: usize,
        entries: Vec<(usize, usize, SPoly)>,
        j: Vec<SPoly>,
        big: &BigArena,
    ) -> Self {
        assert_eq!(j.len(), n, "rhs length mismatch");
        let mut merged: BTreeMap<(usize, usize), SPoly> = BTreeMap::new();
        for (r, c, p) in entries {
            assert!(r < n && c < n, "entry index out of range");
            if p.is_zero(big) {
                continue;
            }
            merged
                .entry((r, c))
                .and_modify(|e| *e = e.add(&p, big))
                .or_insert(p);
        }
        let triplets: Vec<(usize, usize, SPoly)> = merged
            .into_iter()
            .filter(|(_, p)| !p.is_zero(big))
            .map(|((r, c), p)| (r, c, p))
            .collect();
        Self {
            y: CsrMatrix::from_triplets(n, n, triplets),
            j,
        }
    }

    pub fn n(&self) -> usize {
        self.y.rows
    }
}

/// Exact rational transfer function `N(s) / D(s)`.
#[derive(Clone, Debug)]
pub struct TransferFunction {
    pub num: MPoly,
    pub den: MPoly,
}

/// Diagnostics for the MNA pipeline.
#[derive(Clone, Debug)]
pub struct MnaReport {
    pub transfer: TransferFunction,
    pub fill_natural: usize,
    pub fill_markowitz: usize,
    pub plan_ops: usize,
    pub plan_slots: usize,
    pub fft_len: usize,
    pub primes_used: usize,
    /// Additive frequency shift `s = t + alpha` used for recovery (`0` when the
    /// direct evaluation points already worked).
    pub frequency_shift: i32,
    /// Primes skipped because a static pivot vanished at a sample point.
    pub primes_retried: usize,
    pub row_perm: Vec<usize>,
    pub col_perm: Vec<usize>,
}

/// A compiled MNA topology plan.
///
/// The Markowitz ordering and static L/U slot schedule depend only on the
/// sparsity pattern, so one plan can be replayed for any numeric component
/// values with the same pattern (corner / Monte Carlo sweeps) without any
/// re-ordering or re-factorization.
#[derive(Clone, Debug)]
pub struct MnaPlan {
    pub n: usize,
    pub plan: SparseLuPlan,
    pub pattern: Vec<std::collections::BTreeSet<usize>>,
    pub row_perm: Vec<usize>,
    pub col_perm: Vec<usize>,
    pub fill_natural: usize,
    pub fill_markowitz: usize,
}

impl MnaPlan {
    /// Compiles the ordering and slot schedule for `sys`'s sparsity pattern.
    pub fn compile(sys: &MnaSystem) -> Result<Self, MnaError> {
        let n = sys.n();
        if n == 0 || sys.y.cols != n || sys.j.len() != n {
            return Err(if n == 0 || sys.y.cols != n {
                MnaError::NotSquare
            } else {
                MnaError::RhsLength
            });
        }
        let pattern = sys.y.pattern();
        let natural: Vec<usize> = (0..n).collect();
        let fill_natural = fill_for_order(&pattern, &natural, &natural);
        let Ordering {
            row_perm,
            col_perm,
            fill: fill_markowitz,
        } = markowitz_order(&pattern, n);
        if row_perm.len() != n || col_perm.len() != n {
            return Err(MnaError::StructurallySingular);
        }
        let plan = compile_with_ordering(
            &pattern,
            &Ordering {
                row_perm: row_perm.clone(),
                col_perm: col_perm.clone(),
                fill: fill_markowitz,
            },
        )
        .ok_or(MnaError::StructurallySingular)?;
        Ok(Self {
            n,
            plan,
            pattern,
            row_perm,
            col_perm,
            fill_natural,
            fill_markowitz,
        })
    }

    /// Replays the compiled plan on a system with the same pattern.
    pub fn solve(
        &self,
        sys: &MnaSystem,
        out_node: usize,
        arena: &Arena,
    ) -> Result<MnaReport, MnaError> {
        if sys.n() != self.n || sys.y.cols != self.n || sys.j.len() != self.n {
            return Err(MnaError::NotSquare);
        }
        if out_node >= self.n {
            return Err(MnaError::RhsLength);
        }
        if sys.y.pattern() != self.pattern {
            return Err(MnaError::PatternMismatch);
        }
        solve_with_plan(self, sys, out_node, arena)
    }
}

/// Deterministic additive shifts tried when every prime is singular at the
/// default evaluation points. Small integers keep the exact Taylor expansion
/// cheap; the first non-singular shift wins.
const FREQUENCY_SHIFTS: [i32; 8] = [1, -1, 2, -2, 3, 5, 7, 11];

/// Bounded prime-retry budget before the caller escalates to a frequency
/// shift (or reports structural singularity).
const MAX_PRIME_RETRIES: usize = 16;

/// A cached Fourier evaluation plan: FFT length plus the ordered 30-bit
/// primes/roots for that length. Reusing it across plan re-solves skips the
/// primality search and NTT-table filtering (a topology-reuse saving that is
/// independent of component values).
#[derive(Clone, Debug)]
pub struct FourierPlan {
    pub b: usize,
    pub primes: Vec<(u64, u64, bool)>,
    /// Number of primes the last successful solve needed. Subsequent
    /// value-only re-solves can skip the early (necessarily failing)
    /// certificate checks until this count is reached.
    pub verified_primes: usize,
}

impl FourierPlan {
    fn build(b: usize) -> Result<Self, MnaError> {
        let mut fourier = fourier_primes(b, 256);
        let mut seen = std::collections::HashSet::new();
        fourier.retain(|&(p, _, _)| seen.insert(p));
        if fourier.len() < 2 {
            return Err(MnaError::NoUsablePrime);
        }
        fourier.zym_stable_by_key(|&(p, _, known)| (!known, std::cmp::Reverse(p)));
        Ok(Self {
            b,
            primes: fourier,
            verified_primes: 0,
        })
    }
}

/// Solves for `V_out(s) / V_in(s)` with the MNA system's own excitation.
pub fn solve_transfer_function(
    sys: &MnaSystem,
    out_node: usize,
    arena: &Arena,
) -> Result<TransferFunction, MnaError> {
    solve_transfer_function_with_report(sys, out_node, arena).map(|r| r.transfer)
}

/// Solves and returns the fill-in / plan diagnostics used by the benchmarks.
///
/// A zero pivot at any evaluation point first skips the unlucky prime. When no
/// prime survives, the system is re-solved on exactly shifted inputs
/// `Y(t + alpha), j(t + alpha)`; the recovered `N(t), D(t)` are shifted back
/// and certified against the original `Y(s) N(s) == D(s) j(s)` identity.
/// A truly singular system returns [`MnaError::StructurallySingular`] — never a
/// silently corrupted transfer function.
pub fn solve_transfer_function_with_report(
    sys: &MnaSystem,
    out_node: usize,
    arena: &Arena,
) -> Result<MnaReport, MnaError> {
    let plan = MnaPlan::compile(sys)?;
    solve_with_plan(&plan, sys, out_node, arena)
}

/// Solves a system with an already-compiled [`MnaPlan`].
pub fn solve_with_plan(
    plan: &MnaPlan,
    sys: &MnaSystem,
    out_node: usize,
    arena: &Arena,
) -> Result<MnaReport, MnaError> {
    let mut fourier = None;
    solve_with_plan_cached(plan, sys, out_node, arena, &mut fourier)
}

/// Cached variant of [`solve_with_plan`]: the FFT length and prime list are
/// reused when `fourier` already holds a plan for the same degree.
pub fn solve_with_plan_cached(
    plan: &MnaPlan,
    sys: &MnaSystem,
    out_node: usize,
    arena: &Arena,
    fourier: &mut Option<FourierPlan>,
) -> Result<MnaReport, MnaError> {
    let n = sys.n();
    if n != plan.n || sys.y.cols != n || sys.j.len() != n {
        return Err(MnaError::NotSquare);
    }
    if out_node >= n {
        return Err(MnaError::RhsLength);
    }
    if sys.y.pattern() != plan.pattern {
        return Err(MnaError::PatternMismatch);
    }
    match run_pipeline(plan, sys, out_node, arena, 0, fourier) {
        Ok(report) => Ok(report),
        Err(MnaError::SingularAllPoints) => {
            let big = &arena.base_big;
            for &alpha in &FREQUENCY_SHIFTS {
                let Some(shifted) = shift_system(sys, alpha, big) else {
                    continue;
                };
                let Ok(report) = run_pipeline(plan, &shifted, out_node, arena, alpha, fourier)
                else {
                    continue;
                };
                // Shift the recovered transfer function back to `s` and
                // certify it against the *original* system, so an incorrect
                // shift can never leak out.
                let Some(num) = mpoly_to_spoly(&report.transfer.num, big) else {
                    continue;
                };
                let Some(den) = mpoly_to_spoly(&report.transfer.den, big) else {
                    continue;
                };
                let (Some(num), Some(den)) = (
                    num.taylor_shift(-(alpha as i64), big),
                    den.taylor_shift(-(alpha as i64), big),
                ) else {
                    continue;
                };
                let Some(transfer) = certify_polys(sys, vec![num], den, out_node, arena) else {
                    continue;
                };
                return Ok(MnaReport {
                    transfer,
                    frequency_shift: alpha,
                    primes_retried: report.primes_retried,
                    ..report
                });
            }
            Err(MnaError::StructurallySingular)
        }
        Err(e) => Err(e),
    }
}

/// The modular pipeline for one fixed polynomial system (possibly already
/// frequency-shifted by the caller).
fn run_pipeline(
    mna_plan: &MnaPlan,
    sys: &MnaSystem,
    out_node: usize,
    arena: &Arena,
    frequency_shift: i32,
    fourier_cache: &mut Option<FourierPlan>,
) -> Result<MnaReport, MnaError> {
    let n = mna_plan.n;
    let big = &arena.base_big;
    let plan = &mna_plan.plan;
    let fill_natural = mna_plan.fill_natural;
    let fill_markowitz = mna_plan.fill_markowitz;

    let d_s = degree_bound(sys);
    if d_s > 100_000 {
        return Err(MnaError::DegreeTooLarge(d_s));
    }
    let b = ((d_s as usize + 1).next_power_of_two()).max(2);
    if b > (1usize << 22) {
        return Err(MnaError::DegreeTooLarge(d_s));
    }

    if fourier_cache.as_ref().map(|f| f.b) != Some(b) {
        *fourier_cache = Some(FourierPlan::build(b)?);
    }
    let fourier = &fourier_cache.as_ref().expect("just populated").primes;

    let mut den_acc: Vec<CrtAccumulator> = (0..b).map(|_| CrtAccumulator::new()).collect();
    let mut num_acc: Vec<Vec<CrtAccumulator>> = (0..n)
        .map(|_| (0..b).map(|_| CrtAccumulator::new()).collect())
        .collect();
    let mut primes_used = 0usize;
    let mut primes_retried = 0usize;
    let mut last_singular_point: Option<usize> = None;
    let mut same_point_failures = 0usize;

    for &(p, root, known_prime) in fourier {
        let omega = pow_mod_u64(root, (p - 1) / b as u64, p);
        let solved = match solve_prime(sys, &plan, p, omega, b, big) {
            Ok(solved) => solved,
            Err(PrimeFailure::Reduce) => continue,
            Err(PrimeFailure::ZeroPivot(point)) => {
                primes_retried += 1;
                // Stage 1: an unlucky prime is skipped and the next 30-bit
                // Fourier prime is drawn. Stage 2 only escalates once several
                // consecutive primes vanish at the same frequency point, which
                // is the signature of a genuine algebraic pivot root.
                if last_singular_point == Some(point) {
                    same_point_failures += 1;
                } else {
                    last_singular_point = Some(point);
                    same_point_failures = 1;
                }
                if (same_point_failures >= 3 && primes_used == 0)
                    || primes_retried >= MAX_PRIME_RETRIES
                {
                    return Err(MnaError::SingularAllPoints);
                }
                continue;
            }
        };
        primes_used += 1;
        same_point_failures = 0;
        last_singular_point = None;
        // Recover N_i and D coefficients mod p.
        let mut den_coeffs =
            inverse_ntt_scaled(&solved.det, b, p, omega, solved.shift, known_prime);
        let mut num_coeffs: Vec<Vec<u64>> = Vec::with_capacity(n);
        for i in 0..n {
            num_coeffs.push(inverse_ntt_scaled(
                &solved.num[i],
                b,
                p,
                omega,
                solved.shift,
                known_prime,
            ));
        }
        // Coefficient-wise CRT is thread-safe but the accumulators are tiny
        // big-integer values; measurements show Rayon overhead dominates here
        // (a parallel version ran 8x slower on the 50-node ladder), so the
        // stage stays sequential.
        for k in 0..b {
            den_acc[k].add(den_coeffs[k], p);
        }
        den_coeffs.clear();
        for i in 0..n {
            for k in 0..b {
                num_acc[i][k].add(num_coeffs[i][k], p);
            }
        }
        let hint = fourier_cache
            .as_ref()
            .map(|f| f.verified_primes)
            .unwrap_or(0);
        if primes_used < 2
            || (hint > 0 && primes_used < hint)
            || (primes_used >= 4 && primes_used % 4 != 0)
        {
            continue;
        }
        if let Some(tf) = try_verify(&den_acc, &num_acc, sys, out_node, arena) {
            if let Some(cache) = fourier_cache.as_mut() {
                cache.verified_primes = primes_used;
            }
            return Ok(MnaReport {
                transfer: tf,
                fill_natural,
                fill_markowitz,
                plan_ops: plan.ops.len(),
                plan_slots: plan.n_slots,
                fft_len: b,
                primes_used,
                frequency_shift,
                primes_retried,
                row_perm: mna_plan.row_perm.clone(),
                col_perm: mna_plan.col_perm.clone(),
            });
        }
    }
    if primes_used == 0 {
        return Err(MnaError::SingularAllPoints);
    }
    Err(MnaError::VerificationFailed)
}

struct PrimeSolution {
    /// `det(Y(s_j))` for `j = 0..B`.
    det: Vec<u64>,
    /// `x_i(s_j) * det(Y(s_j))`, the numerator evaluations.
    num: Vec<Vec<u64>>,
    shift: u64,
}

enum PrimeFailure {
    /// A static elimination slot had a zero pivot at this frequency index for
    /// every multiplicative evaluation base.
    ZeroPivot(usize),
    /// A coefficient could not be reduced modulo this prime (rational
    /// denominator vanishes); the prime is simply unusable.
    Reduce,
}

fn solve_prime(
    sys: &MnaSystem,
    plan: &SparseLuPlan,
    p: u64,
    omega: u64,
    b: usize,
    big: &BigArena,
) -> Result<PrimeSolution, PrimeFailure> {
    let n = sys.n();
    // Reduce every matrix entry and rhs polynomial to dense coefficients
    // modulo `p` exactly once per prime. The per-point evaluation then costs
    // one Horner pass per entry instead of a big-integer reduction.
    let y_dense: Vec<Vec<u64>> = sys
        .y
        .values
        .iter()
        .map(|q| q.to_dense_mod(p, big))
        .collect::<Option<Vec<_>>>()
        .ok_or(PrimeFailure::Reduce)?;
    let j_dense: Vec<Vec<u64>> = sys
        .j
        .iter()
        .map(|q| q.to_dense_mod(p, big))
        .collect::<Option<Vec<_>>>()
        .ok_or(PrimeFailure::Reduce)?;

    let mode = crate::sparse::mna_simd::mod_mna_simd_mode();
    let use_simd =
        mode != zym_core::SimdMode::Off && b >= crate::sparse::mna_simd::mod_mna_width(mode);
    let entry_poly: Vec<u32> = if use_simd {
        let mut out = Vec::with_capacity(plan.input_map.len());
        for &(r, c, _) in &plan.input_map {
            let found = sys
                .y
                .row_range(r)
                .find(|&idx| sys.y.col_idx[idx] == c)
                .ok_or(PrimeFailure::Reduce)?;
            out.push(found as u32);
        }
        out
    } else {
        Vec::new()
    };

    let mut first_failing_point = None;
    for base in 0..12u64 {
        let shift = 2 + base;
        if shift % p == 0 {
            continue;
        }
        let points: Vec<u64> = (0..b)
            .map(|j| mul_mod(shift, pow_mod_u64(omega, j as u64, p), p))
            .collect();
        // Small systems: the per-point replay is a few microseconds, and
        // Rayon's task overhead made 20 nodes 3.2x slower than sequential.
        // Parallelize only when the plan is large enough to pay for it.
        let parallel = n >= 40 || plan.ops.len().saturating_mul(b) >= 2048;
        let simd = if use_simd {
            crate::sparse::mna_simd::solve_points(
                plan,
                mode,
                &y_dense,
                &j_dense,
                &entry_poly,
                &points,
                p,
                parallel,
            )
        } else {
            None
        };
        // The lockstep kernel reports the exact failing frequency of the
        // zero pivot, so prime retry / Taylor-shift recovery can skip the base
        // immediately (no wasteful scalar re-solve).
        if let Some(Err(point)) = simd {
            first_failing_point.get_or_insert(point);
            continue;
        }
        let results: Vec<Option<(Vec<u64>, u64)>> = match simd {
            Some(Ok(solved)) if solved.det.len() == b => (0..b)
                .map(|i| Some((solved.x[i * n..(i + 1) * n].to_vec(), solved.det[i])))
                .collect(),
            // Unavailable backend (short FFT / non-x86): scalar path.
            _ => solve_points_scalar(plan, sys, &y_dense, &j_dense, p, &points, n, parallel),
        };
        if let Some(j) = results.iter().position(|r| r.is_none()) {
            // A static elimination slot hit a zero pivot. `solve_mod_into`
            // never inverts a zero: the failure is explicit, so the caller can
            // retry a different evaluation base, a different prime, or finally
            // an additive frequency shift.
            first_failing_point.get_or_insert(j);
            continue;
        }
        let mut det = Vec::with_capacity(b);
        let mut num = vec![Vec::with_capacity(b); n];
        for r in results.into_iter() {
            let (x, d) = r.expect("checked above");
            det.push(d);
            for i in 0..n {
                num[i].push(mul_mod(x[i], d, p));
            }
        }
        return Ok(PrimeSolution { det, num, shift });
    }
    Err(PrimeFailure::ZeroPivot(first_failing_point.unwrap_or(0)))
}

/// Portable scalar replay (also the fallback for SIMD pivot failures).
fn solve_points_scalar(
    plan: &SparseLuPlan,
    sys: &MnaSystem,
    y_dense: &[Vec<u64>],
    j_dense: &[Vec<u64>],
    p: u64,
    points: &[u64],
    n: usize,
    parallel: bool,
) -> Vec<Option<(Vec<u64>, u64)>> {
    let run = |scratch: &mut SparseSolveScratch,
               dense: &mut [u64],
               rhs: &mut [u64],
               s: u64|
     -> Option<(Vec<u64>, u64)> {
        dense.fill(0);
        for r in 0..n {
            for idx in sys.y.row_range(r) {
                let c = sys.y.col_idx[idx];
                dense[r * n + c] = horner(&y_dense[idx], s, p);
            }
        }
        for i in 0..n {
            rhs[i] = horner(&j_dense[i], s, p);
        }
        plan.solve_mod_into(|r, c| dense[r * n + c], rhs, p, scratch)?;
        Some((scratch.x.clone(), scratch.det))
    };
    let results: Vec<Option<(Vec<u64>, u64)>> = if parallel {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use rayon::prelude::*;
            points
                .par_iter()
                .map_init(
                    || (SparseSolveScratch::new(n), vec![0u64; n * n], vec![0u64; n]),
                    |(scratch, dense, rhs), &s| run(scratch, dense, rhs, s),
                )
                .collect()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut scratch = SparseSolveScratch::new(n);
            let mut dense = vec![0u64; n * n];
            let mut rhs = vec![0u64; n];
            points
                .iter()
                .map(|&s| run(&mut scratch, &mut dense, &mut rhs, s))
                .collect()
        }
    } else {
        let mut scratch = SparseSolveScratch::new(n);
        let mut dense = vec![0u64; n * n];
        let mut rhs = vec![0u64; n];
        points
            .iter()
            .map(|&s| run(&mut scratch, &mut dense, &mut rhs, s))
            .collect()
    };
    results
}

/// Dense Horner evaluation of an ascending-degree coefficient vector.
#[inline]
fn horner(coeffs: &[u64], x: u64, p: u64) -> u64 {
    let mut acc = 0u64;
    for &c in coeffs.iter().rev() {
        acc = (acc as u128 * x as u128 % p as u128) as u64;
        acc += c;
        if acc >= p {
            acc -= p;
        }
    }
    acc
}

fn degree_bound(sys: &MnaSystem) -> u32 {
    let n = sys.n();
    // |det| degree is bounded by the smaller of the row-wise and column-wise
    // sums of the per-line maximum degrees.
    let mut row_bound = 0u64;
    for r in 0..n {
        let m = sys
            .y
            .row_values(r)
            .iter()
            .map(|p| p.degree().unwrap_or(0) as u64)
            .max()
            .unwrap_or(0);
        row_bound += m;
    }
    let mut col_max = vec![0u64; n];
    for r in 0..n {
        for (idx, &c) in sys.y.row_cols(r).iter().enumerate() {
            let d = sys.y.row_values(r)[idx].degree().unwrap_or(0) as u64;
            col_max[c] = col_max[c].max(d);
        }
    }
    let col_bound: u64 = col_max.iter().sum();
    let d = row_bound.min(col_bound);
    let rhs = sys
        .j
        .iter()
        .map(|p| p.degree().unwrap_or(0) as u64)
        .max()
        .unwrap_or(0);
    (d + rhs) as u32
}

/// Finds 30-bit primes `p == 1 (mod B)` with a primitive `B`-th root of unity.
fn fourier_primes(b: usize, count: usize) -> Vec<(u64, u64, bool)> {
    let mut out = Vec::with_capacity(count);
    let log_b = b.trailing_zeros();
    for prime in NTT_PRIMES_30.iter() {
        if log_b <= prime.max_log {
            out.push((prime.p as u64, prime.root as u64, true));
        }
    }
    let mut k = ((1u64 << 30) - 1) / b as u64;
    while out.len() < count && k > 1 {
        let p = k * b as u64 + 1;
        if p < (1u64 << 30) && is_prime_u64(p) {
            let g = primitive_root(p);
            let root = pow_mod_u64(g, (p - 1) / b as u64, p);
            if root != 1 {
                out.push((p, g, false));
                let _ = root;
            }
        }
        k -= 1;
    }
    out
}

fn inverse_ntt_scaled(
    values: &[u64],
    b: usize,
    p: u64,
    omega: u64,
    shift: u64,
    known_prime: bool,
) -> Vec<u64> {
    let raw: Vec<u64> = if known_prime {
        if let Some(prime) = NTT_PRIMES_30.iter().find(|pr| pr.p as u64 == p) {
            let data: Vec<u32> = values.iter().map(|&v| v as u32).collect();
            stockham_radix2_inverse(&data, prime)
                .into_iter()
                .map(|v| v as u64)
                .collect()
        } else {
            local_inverse_ntt(values, p, omega)
        }
    } else {
        local_inverse_ntt(values, p, omega)
    };
    // values were P(shift * omega^j); the inverse transform yields
    // a_k = c_k * shift^k, so multiply by shift^{-k}.
    let inv_shift = pow_mod_u64(shift % p, p - 2, p);
    let mut out = Vec::with_capacity(b);
    let mut cur = 1u64;
    for k in 0..b.min(raw.len()) {
        out.push(mul_mod(raw[k], cur, p));
        cur = mul_mod(cur, inv_shift, p);
    }
    out.resize(b, 0);
    out
}

fn local_inverse_ntt(values: &[u64], p: u64, omega: u64) -> Vec<u64> {
    let n = values.len();
    if n == 1 {
        return values.to_vec();
    }
    let w = pow_mod_u64(omega, p - 2, p);
    let mut a = values.to_vec();
    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let wlen = pow_mod_u64(w, (n / len) as u64, p);
        for i in (0..n).step_by(len) {
            let mut wk = 1u64;
            for k in 0..len / 2 {
                let u = a[i + k];
                let v = mul_mod(a[i + k + len / 2], wk, p);
                a[i + k] = add_mod(u, v, p);
                a[i + k + len / 2] = sub_mod(u, v, p);
                wk = mul_mod(wk, wlen, p);
            }
        }
        len <<= 1;
    }
    let inv_n = pow_mod_u64(n as u64 % p, p - 2, p);
    for v in a.iter_mut() {
        *v = mul_mod(*v, inv_n, p);
    }
    a
}

fn try_verify(
    den_acc: &[CrtAccumulator],
    num_acc: &[Vec<CrtAccumulator>],
    sys: &MnaSystem,
    out_node: usize,
    arena: &Arena,
) -> Option<TransferFunction> {
    let big = &arena.base_big;
    let den_coeffs: Vec<_> = den_acc.iter().map(|a| a.symmetric()).collect();
    if den_coeffs.iter().all(|c| *c == 0) {
        return None;
    }
    let den = SPoly::from_integer_coeffs(&den_coeffs, big);
    let mut num_polys = Vec::with_capacity(num_acc.len());
    for accs in num_acc {
        let coeffs: Vec<_> = accs.iter().map(|a| a.symmetric()).collect();
        num_polys.push(SPoly::from_integer_coeffs(&coeffs, big));
    }
    certify_polys(sys, num_polys, den, out_node, arena)
}

/// Verifies the exact polynomial certificate `Y(s) N(s) == D(s) j(s)` on
/// every row, then cancels and normalises the requested numerator.
fn certify_polys(
    sys: &MnaSystem,
    num_polys: Vec<SPoly>,
    den: SPoly,
    out_node: usize,
    arena: &Arena,
) -> Option<TransferFunction> {
    let big = &arena.base_big;
    if num_polys.len() != sys.n() || out_node >= num_polys.len() {
        return None;
    }
    // Exact polynomial certificate: Y(s) N(s) == D(s) j(s) for every row.
    let n = sys.n();
    for i in 0..n {
        let mut lhs = SPoly::zero();
        for (idx, &c) in sys.y.row_cols(i).iter().enumerate() {
            let prod = sys.y.row_values(i)[idx].mul(&num_polys[c], big);
            lhs = lhs.add(&prod, big);
        }
        let rhs = den.mul(&sys.j[i], big);
        if !lhs.equals(&rhs, big) {
            return None;
        }
    }
    // Numerator and denominator must share one monomial context; use the
    // wider of the two degrees.
    let max_deg = num_polys[out_node]
        .degree()
        .into_iter()
        .chain(den.degree())
        .max()
        .unwrap_or(0) as u64;
    let base = MPolyCtx::new(1, MonoOrder::DegRevLex);
    let bits = base.bits_for_max(&[max_deg]);
    let num = spoly_to_mpoly(&num_polys[out_node], bits, arena);
    let den = spoly_to_mpoly(&den, bits, arena);
    Some(cancel_and_normalize(num, den, arena))
}

/// Exact additive shift `Y(s) -> Y(t + alpha)`, `j(s) -> j(t + alpha)`.
///
/// Used only after the direct evaluation points failed at every prime. The
/// exact Taylor shift is `O(deg^2)` big-integer work; a system too large for
/// that budget returns `None` and the caller reports structural singularity
/// rather than attempting an unverified recovery.
fn shift_system(sys: &MnaSystem, alpha: i32, big: &BigArena) -> Option<MnaSystem> {
    if alpha == 0 {
        return Some(sys.clone());
    }
    let mut entries = Vec::with_capacity(sys.y.nnz());
    for r in 0..sys.y.rows {
        for idx in sys.y.row_range(r) {
            let c = sys.y.col_idx[idx];
            let shifted = sys.y.values[idx].taylor_shift(alpha as i64, big)?;
            entries.push((r, c, shifted));
        }
    }
    let j = sys
        .j
        .iter()
        .map(|p| p.taylor_shift(alpha as i64, big))
        .collect::<Option<Vec<_>>>()?;
    Some(MnaSystem::from_entries(sys.y.rows, entries, j, big))
}

/// Univariate `MPoly` (one generator) to the sparse circuit representation.
fn mpoly_to_spoly(p: &MPoly, big: &BigArena) -> Option<SPoly> {
    if p.ctx.nvars != 1 {
        return None;
    }
    let mut vars = vec![0u64; 1];
    let mut terms = Vec::with_capacity(p.len());
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        terms.push((vars[0] as u32, p.coeff_of(i)));
    }
    Some(SPoly::from_terms(terms, big))
}

fn spoly_to_mpoly(p: &SPoly, bits: u8, arena: &Arena) -> MPoly {
    // Densities can exceed the default 8-bit guarded field (degree >= 128),
    // so callers pass the smallest width that stores both operands.
    let ctx = MPolyCtx::with_bits(1, MonoOrder::DegRevLex, bits);
    let mut out = MPoly::with_capacity(ctx.clone(), p.terms.len());
    for &(d, c) in &p.terms {
        out.push_term(&ctx.pack(&[d as u64]), c);
    }
    out.normalize(arena);
    out
}

fn cancel_and_normalize(num: MPoly, den: MPoly, arena: &Arena) -> TransferFunction {
    let big = &arena.base_big;
    if num.is_empty() {
        let ctx = MPolyCtx::new(1, MonoOrder::DegRevLex);
        return TransferFunction {
            num: MPoly::zero(&ctx),
            den: MPoly::constant(&ctx, Coeff8::ONE),
        };
    }
    let g = poly_gcd(&num, &den, arena);
    let (mut num, mut den) = if g.is_empty() {
        (num, den)
    } else {
        (
            num.divides(&g, big).unwrap_or(num),
            den.divides(&g, big).unwrap_or(den),
        )
    };
    // Normalize the *pair*: dividing the numerator and denominator by their
    // common scalar content preserves the rational function. Normalizing each
    // side independently would silently rescale `N/D` whenever a constant
    // numerator has content > 1 (a DC gain of 1e6 became 1).
    let (num_content, _) = zym_factor::zpoly::content_and_pp(&num, big);
    let (den_content, _) = zym_factor::zpoly::content_and_pp(&den, big);
    let common = if num_content.is_zero(big) || den_content.is_zero(big) {
        Coeff8::ONE
    } else {
        num_content.gcd(den_content, big).unwrap_or(Coeff8::ONE)
    };
    if !common.is_zero(big) && !common.is_one(big) {
        if let Some(inv) = Coeff8::ONE.div(common, big) {
            num = zym_factor::zpoly::scalar_mul(&num, inv, big);
            den = zym_factor::zpoly::scalar_mul(&den, inv, big);
        }
    }
    if !den.is_empty() && den.coeffs[0].is_negative(big) {
        num = zym_factor::zpoly::neg(&num, big);
        den = zym_factor::zpoly::neg(&den, big);
    }
    TransferFunction { num, den }
}

#[inline]
fn mul_mod(a: u64, b: u64, p: u64) -> u64 {
    ((a as u128 * b as u128) % p as u128) as u64
}

#[inline]
fn add_mod(a: u64, b: u64, p: u64) -> u64 {
    let s = a + b;
    if s >= p {
        s - p
    } else {
        s
    }
}

#[inline]
fn sub_mod(a: u64, b: u64, p: u64) -> u64 {
    if a >= b {
        a - b
    } else {
        a + p - b
    }
}

use zym_core::sort::ZymSort;
