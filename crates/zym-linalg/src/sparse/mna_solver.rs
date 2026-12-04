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
use std::time::Instant;

use malachite_nz::integer::Integer;
use zym_core::primes::{is_prime_u64, pow_mod_u64, primitive_root};
use zym_core::{Arena, BigArena, Coeff8};
use zym_factor::gcd as poly_gcd;
use zym_poly::ctx::{MPolyCtx, Ordering as MonoOrder};
use zym_poly::fft::ntt30::stockham_radix2_inverse;
use zym_poly::fft::primes::NTT_PRIMES_30;
use zym_poly::mpoly::MPoly;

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

/// Env-gated (`ZYM_STAGE_TRACE=1`) stage breakdown for the modular pipeline.
///
/// Disabled by default: the only steady-state cost is one relaxed atomic load
/// per checked segment. Timings are accumulated in nanoseconds.
#[derive(Default)]
struct StageTrace {
    enabled: bool,
    eval_ns: u128,
    lu_ns: u128,
    inv_ntt_ns: u128,
    crt_ns: u128,
    cert_ns: u128,
    cancel_ns: u128,
    /// Number of reconstruction + certificate attempts.
    attempts: usize,
}

impl StageTrace {
    fn new() -> Self {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let enabled = *ON.get_or_init(|| match std::env::var("ZYM_STAGE_TRACE") {
            Ok(v) => v != "0" && !v.is_empty(),
            Err(_) => false,
        });
        Self {
            enabled,
            ..Self::default()
        }
    }

    #[inline]
    fn now(&self) -> Option<Instant> {
        self.enabled.then(Instant::now)
    }

    fn report(&self, label: &str, b: usize, primes: usize) {
        if !self.enabled {
            return;
        }
        let ms = |ns: u128| ns as f64 / 1e6;
        let total = ms(self.eval_ns + self.lu_ns + self.inv_ntt_ns + self.crt_ns + self.cert_ns);
        eprintln!(
            "[stage {label}] b={b} primes={primes} attempts={} total={total:9.3} ms | \
             eval_ntt={:8.3} mod_lu={:8.3} inv_ntt={:8.3} crt={:8.3} cert={:8.3} cancel={:8.3}",
            self.attempts,
            ms(self.eval_ns),
            ms(self.lu_ns),
            ms(self.inv_ntt_ns),
            ms(self.crt_ns),
            ms(self.cert_ns),
            ms(self.cancel_ns),
        );
    }
}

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
                let mut trace = StageTrace::new();
                let Some(transfer) =
                    certify_polys(sys, vec![num], den, out_node, arena, &mut trace)
                else {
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

    let mut crt = CrtState::new(b, n);
    let mut primes_used = 0usize;
    let mut primes_retried = 0usize;
    let mut last_singular_point: Option<usize> = None;
    let mut same_point_failures = 0usize;
    let mut trace = StageTrace::new();

    for &(p, root, known_prime) in fourier {
        let omega = pow_mod_u64(root, (p - 1) / b as u64, p);
        let solved = match solve_prime(sys, &plan, p, omega, b, big, &mut trace) {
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
        let t_inv = trace.now();
        let mut residues = inverse_ntt_scaled_all(
            &solved.det,
            &solved.num,
            b,
            p,
            omega,
            solved.shift,
            known_prime,
        );
        if let Some(t) = t_inv {
            trace.inv_ntt_ns += t.elapsed().as_nanos();
        }
        // Garner-update every coefficient's big-integer CRT value. The running
        // modulus (and the inverse shared by all coefficients) is advanced once
        // per prime, so the per-coefficient step is one big-by-small remainder
        // plus one big-by-small multiply-add.
        let t_crt = trace.now();
        crt.add_prime(p, &mut residues);
        if let Some(t) = t_crt {
            trace.crt_ns += t.elapsed().as_nanos();
        }
        let hint = fourier_cache
            .as_ref()
            .map(|f| f.verified_primes)
            .unwrap_or(0);
        // Stabilization gate: the CRT residues of a hand-picked set of
        // denominator coefficients must agree across two consecutive primes
        // before the (expensive) full reconstruction + exact certificate runs.
        // A false positive costs one failed certificate; the exact identity is
        // still the only thing that can return `Some`.
        if !crt.should_attempt(primes_used, hint) {
            continue;
        }
        let t_cert = trace.now();
        trace.attempts += 1;
        let verified = crt.attempt(sys, out_node, arena, &mut trace);
        if let Some(t) = t_cert {
            trace.cert_ns += t.elapsed().as_nanos();
        }
        if let Some(tf) = verified {
            trace.report("rational-ladder", b, primes_used);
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
        crt.note_failed_attempt(primes_used);
    }
    if primes_used == 0 {
        return Err(MnaError::SingularAllPoints);
    }
    trace.report("rational-ladder (failed)", b, primes_used);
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

#[allow(clippy::too_many_arguments)]
fn solve_prime(
    sys: &MnaSystem,
    plan: &SparseLuPlan,
    p: u64,
    omega: u64,
    b: usize,
    big: &BigArena,
    trace: &mut StageTrace,
) -> Result<PrimeSolution, PrimeFailure> {
    let n = sys.n();
    let t_eval = trace.now();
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
    if let Some(t) = t_eval {
        trace.eval_ns += t.elapsed().as_nanos();
    }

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
        let t_lu = trace.now();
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
            if let Some(t) = t_lu {
                trace.lu_ns += t.elapsed().as_nanos();
            }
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
        if let Some(t) = t_lu {
            trace.lu_ns += t.elapsed().as_nanos();
        }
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

// ----------------------------------------------------------------------
// Streaming multi-modular reconstruction
// ----------------------------------------------------------------------

/// Coefficients per worker task during CRT updates and reconstruction.
const CRT_BLOCK: usize = 512;
/// Minimum coefficient count before the per-prime update fans out.
const CRT_PARALLEL_MIN: usize = 4096;

/// `v mod p` for a non-negative big integer and a `u64` modulus.
#[inline]
fn big_mod_u64(v: &Integer, p: u64) -> u64 {
    if let Ok(small) = i64::try_from(v) {
        let m = small % (p as i64);
        return (if m < 0 { m + p as i64 } else { m }) as u64;
    }
    let pi = Integer::from(p);
    let r = v % &pi;
    u64::try_from(&r).unwrap_or(0)
}

/// Symmetric representative of `v` in `(-M/2, M/2]` when `0 <= v < M`.
///
/// The Garner recurrence keeps every value in `[0, M)`, so the centered form is
/// one comparison and one conditional subtraction -- no big division.
#[inline]
fn symmetric_in(v: &Integer, m: &Integer, half: &Integer) -> Integer {
    if v > half {
        v - m
    } else {
        v.clone()
    }
}

/// Streaming Garner CRT over every numerator/denominator coefficient.
///
/// Each coefficient is an independent big integer, but the Garner step only
/// needs the *shared* running modulus `M = prod primes` and its inverse modulo
/// the incoming prime, so updating one coefficient costs a big-by-small
/// remainder plus a big-by-small multiply-add -- no per-coefficient extended
/// GCD, no modulus clone. Per-prime updates and the final reconstruction fan
/// out over coefficient blocks on `zym_core::parallel`'s persistent pool, which
/// removes the serial Amdahl bottleneck of the old accumulator loop.
///
/// Exactness is unchanged: reconstruction is only a guess, and the algebraic
/// certificate `Y(s) N(s) == D(s) j(s)` is still the sole path that returns a
/// transfer function. A stabilized probe merely decides *when* to attempt it.
struct CrtState {
    b: usize,
    n: usize,
    total: usize,
    blocks: Vec<std::sync::Mutex<Vec<Integer>>>,
    block_len: usize,
    /// Running modulus `prod primes`.
    prefix: Integer,
    primes_used: usize,
    /// Denominator coefficient indices used as reconstruction probes.
    probes: Vec<usize>,
    probe_prev: Vec<Option<Integer>>,
    probe_stable: bool,
    /// Next prime count at which an exact certificate may be attempted.
    next_attempt: usize,
}

impl CrtState {
    fn new(b: usize, n: usize) -> Self {
        let total = (n + 1) * b;
        let block_len = CRT_BLOCK;
        let n_blocks = total.div_ceil(block_len);
        let blocks = (0..n_blocks)
            .map(|t| {
                let lo = t * block_len;
                let hi = (lo + block_len).min(total);
                std::sync::Mutex::new((lo..hi).map(|_| Integer::from(0u32)).collect())
            })
            .collect();
        // Spread the probes over the denominator (and the output numerator's
        // row) so the trigger tracks the tallest coefficient instead of one
        // arbitrarily chosen end. Flat layout: `[D | N_0 | .. | N_{n-1}]`.
        let mut probes: Vec<usize> = (0..16).map(|j| (j * b) / 16).collect();
        if n > 0 {
            let row = b; // N_0 roofline probe; every row shares the heights.
            probes.extend((0..4).map(|j| row + (j * b) / 4));
        }
        probes.push(b.saturating_sub(1));
        probes.retain(|&k| k < total);
        probes.sort_unstable();
        probes.dedup();
        Self {
            b,
            n,
            total,
            blocks,
            block_len,
            prefix: Integer::from(1u32),
            primes_used: 0,
            probe_prev: vec![None; probes.len()],
            probes,
            probe_stable: false,
            next_attempt: 2,
        }
    }

    /// Clone of the current CRT value of flat coefficient `k` (diagnostics).
    fn value(&self, k: usize) -> Integer {
        let t = k / self.block_len;
        let j = k % self.block_len;
        self.blocks[t]
            .lock()
            .expect("crt block")
            .get(j)
            .cloned()
            .unwrap_or_default()
    }

    /// Folds one prime's residues into every coefficient.
    ///
    /// `residues` uses the flat layout `[D | N_0 | .. | N_{n-1}]`, each of
    /// length `b`.
    fn add_prime(&mut self, p: u64, residues: &[u64]) {
        debug_assert_eq!(residues.len(), self.total);
        let first = self.primes_used == 0;
        // `inv = M^-1 mod p` (Fermat: p is prime). Shared by all coefficients.
        let inv = if first {
            0
        } else {
            let pm = big_mod_u64(&self.prefix, p);
            pow_mod_u64(pm, p - 2, p)
        };
        let prefix = &self.prefix;
        let block_len = self.block_len;
        let total = self.total;
        let update = |vals: &mut Vec<Integer>, t: usize| {
            let lo = t * block_len;
            let hi = (lo + block_len).min(total);
            for k in lo..hi {
                let r = residues[k];
                let v = &mut vals[k - lo];
                if first {
                    *v = Integer::from(r);
                    continue;
                }
                let delta = mul_mod(sub_mod(r, big_mod_u64(v, p), p), inv, p);
                if delta != 0 {
                    *v += prefix * Integer::from(delta);
                }
            }
        };
        if total >= CRT_PARALLEL_MIN && self.blocks.len() > 1 {
            zym_core::parallel::map(self.blocks.len(), |t| {
                let mut vals = self.blocks[t].lock().expect("crt block");
                update(&mut vals, t);
            });
        } else {
            for t in 0..self.blocks.len() {
                let mut vals = self.blocks[t].lock().expect("crt block");
                update(&mut vals, t);
            }
        }
        self.prefix = &self.prefix * Integer::from(p);
        self.primes_used += 1;
        // Stabilization probe: a coefficient whose centered value is unchanged
        // after the modulus grew by >= 30 bits is reconstructible *for that
        // coefficient* (its height fits in M/2). The exact certificate decides
        // for the rest.
        let half = &self.prefix >> 1u32;
        let mut stable = true;
        for i in 0..self.probes.len() {
            let sym = symmetric_in(&self.value(self.probes[i]), &self.prefix, &half);
            if self.probe_prev[i].as_ref() != Some(&sym) {
                stable = false;
            }
            self.probe_prev[i] = Some(sym);
        }
        self.probe_stable = stable;
    }

    /// Whether the (expensive) reconstruction + certificate should run now.
    fn should_attempt(&self, primes_used: usize, hint: usize) -> bool {
        let base = self.next_attempt.max(hint);
        if primes_used < 2 || primes_used < base {
            return false;
        }
        if self.probe_stable {
            return true;
        }
        // Safety valve: a pathological height spread may keep a probe moving,
        // so fall back to a sparse periodic attempt once enough primes have
        // accumulated for any realistic coefficient height. Every attempt is
        // harmless (the certificate rejects incomplete reconstructions).
        primes_used >= base.max(32) && primes_used % 8 == 0
    }

    /// Records a rejected certificate and backs off before the next attempt.
    fn note_failed_attempt(&mut self, primes_used: usize) {
        self.next_attempt = primes_used + 2;
    }

    /// Reconstructs every coefficient and runs the exact certificate.
    fn attempt(
        &self,
        sys: &MnaSystem,
        out_node: usize,
        arena: &Arena,
        trace: &mut StageTrace,
    ) -> Option<TransferFunction> {
        let (den_coeffs, num_coeffs) = self.reconstruct();
        if den_coeffs.iter().all(|c| *c == 0) {
            return None;
        }
        let big = &arena.base_big;
        let den = SPoly::from_integer_coeffs(&den_coeffs, big);
        // Serial: every coefficient is interned in the shared arena, so a
        // fan-out would serialize on its write lock anyway.
        let num_polys: Vec<SPoly> = num_coeffs
            .iter()
            .map(|c| SPoly::from_integer_coeffs(c, big))
            .collect();
        certify_polys(sys, num_polys, den, out_node, arena, trace)
    }

    /// Centered reconstruction of every coefficient (parallel over blocks).
    fn reconstruct(&self) -> (Vec<Integer>, Vec<Vec<Integer>>) {
        let m = &self.prefix;
        let half = m >> 1u32;
        let block_len = self.block_len;
        let total = self.total;
        let work = |t: usize| -> Vec<Integer> {
            let vals = self.blocks[t].lock().expect("crt block");
            let lo = t * block_len;
            let hi = (lo + block_len).min(total);
            vals[..hi - lo]
                .iter()
                .map(|v| symmetric_in(v, m, &half))
                .collect()
        };
        let parts: Vec<Vec<Integer>> = if total >= CRT_PARALLEL_MIN && self.blocks.len() > 1 {
            zym_core::parallel::map(self.blocks.len(), work)
        } else {
            (0..self.blocks.len()).map(work).collect()
        };
        let mut flat = Vec::with_capacity(total);
        for part in parts {
            flat.extend(part);
        }
        let rest = flat.split_off(self.b);
        let den = flat;
        let mut num = Vec::with_capacity(self.n);
        let mut iter = rest.into_iter();
        for _ in 0..self.n {
            num.push(iter.by_ref().take(self.b).collect());
        }
        (den, num)
    }
}

/// Inverse-NTTs the determinant and every numerator row for one prime.
///
/// Returns the residues in the flat layout `[D | N_0 | .. | N_{n-1}]` consumed
/// by [`CrtState`]. The rows are independent, so wide systems transform them on
/// the shared pool instead of serially.
#[allow(clippy::too_many_arguments)]
fn inverse_ntt_scaled_all(
    det: &[u64],
    num: &[Vec<u64>],
    b: usize,
    p: u64,
    omega: u64,
    shift: u64,
    known_prime: bool,
) -> Vec<u64> {
    let rows = num.len() + 1;
    let total = rows * b;
    if total >= CRT_PARALLEL_MIN && rows > 1 {
        let out: Vec<Vec<u64>> = zym_core::parallel::map(rows, |i| {
            let src = if i == 0 { det } else { &num[i - 1] };
            inverse_ntt_scaled(src, b, p, omega, shift, known_prime)
        });
        let mut flat = Vec::with_capacity(total);
        for row in out {
            flat.extend_from_slice(&row);
        }
        flat
    } else {
        let mut flat = Vec::with_capacity(total);
        flat.extend_from_slice(&inverse_ntt_scaled(det, b, p, omega, shift, known_prime));
        for row in num {
            flat.extend_from_slice(&inverse_ntt_scaled(row, b, p, omega, shift, known_prime));
        }
        flat
    }
}

/// Verifies the exact polynomial certificate `Y(s) N(s) == D(s) j(s)` on
/// every row, then cancels and normalises the requested numerator.
fn certify_polys(
    sys: &MnaSystem,
    num_polys: Vec<SPoly>,
    den: SPoly,
    out_node: usize,
    arena: &Arena,
    trace: &mut StageTrace,
) -> Option<TransferFunction> {
    let big = &arena.base_big;
    if num_polys.len() != sys.n() || out_node >= num_polys.len() {
        return None;
    }
    // Exact polynomial certificate: `Y(s) N(s) == D(s) j(s)` for every row.
    //
    // The rows are independent, but every product interns its coefficients in
    // the shared `BigArena`, whose single write lock turns a 16-thread fan-out
    // into a lock convoy (measured ~8x slower than serial on the 200-stage
    // ladder). The check therefore stays serial and stops at the first
    // mismatching row, which makes a rejected reconstruction cheap.
    let n = sys.n();
    let check_row = |i: usize| -> bool {
        let mut lhs = SPoly::zero();
        for (idx, &c) in sys.y.row_cols(i).iter().enumerate() {
            let prod = sys.y.row_values(i)[idx].mul(&num_polys[c], big);
            lhs = lhs.add(&prod, big);
        }
        let rhs = den.mul(&sys.j[i], big);
        lhs.equals(&rhs, big)
    };
    if !(0..n).all(check_row) {
        return None;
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
    let t_cancel = trace.now();
    let tf = cancel_and_normalize(num, den, arena);
    if let Some(t) = t_cancel {
        trace.cancel_ns += t.elapsed().as_nanos();
    }
    Some(tf)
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

/// Whether a univariate `MPoly` represents a scalar (empty or degree zero).
fn mpoly_is_constant(p: &MPoly) -> bool {
    p.is_empty() || (p.len() == 1 && p.exps_of(0).iter().all(|&e| e == 0))
}

/// Dense mod-`prime` image of a univariate `MPoly`, or `None` when a
/// coefficient is not an integer or the degree is implausibly large.
fn mpoly_dense_mod(p: &MPoly, prime: u64, big: &BigArena) -> Option<Vec<u64>> {
    if p.ctx.nvars != 1 || p.bits > 20 {
        return None;
    }
    let mut dense: Vec<u64> = Vec::with_capacity(p.len());
    for i in 0..p.len() {
        let e = p.exps_of(i)[0] as usize;
        if e > (1 << 20) {
            return None;
        }
        let c = p.coeff_of(i).to_integer(big)?;
        let r = big_mod_u64(&c, prime);
        if dense.len() <= e {
            dense.resize(e + 1, 0);
        }
        dense[e] = add_mod(dense[e], r, prime);
    }
    while dense.last() == Some(&0) {
        dense.pop();
    }
    Some(dense)
}

/// Whether `gcd(a, b) == 1` in `F_p[s]` (both inputs dense and non-zero).
fn poly_gcd_mod_is_one(a: &[u64], b: &[u64], p: u64) -> bool {
    let mut a = a.to_vec();
    let mut b = b.to_vec();
    while !b.is_empty() {
        let inv_lc = pow_mod_u64(b[b.len() - 1], p - 2, p);
        while !a.is_empty() && a.len() >= b.len() {
            let shift = a.len() - b.len();
            let f = mul_mod(a[a.len() - 1], inv_lc, p);
            if f != 0 {
                for i in 0..b.len() {
                    a[shift + i] = sub_mod(a[shift + i], mul_mod(f, b[i], p), p);
                }
            }
            while a.last() == Some(&0) {
                a.pop();
            }
        }
        std::mem::swap(&mut a, &mut b);
    }
    a.len() == 1
}

/// One-prime coprime pre-check for the cancellation step.
///
/// If the reductions of `num` and `den` modulo a 30-bit prime are coprime then
/// their exact `Z[s]` gcd is 1 (any common factor over `Z` would reduce to a
/// common factor modulo `p`). Two primes are tried so a single unlucky
/// collision does not force the expensive integer GCD. A `false` result only
/// means "could not prove it": the caller then runs the exact GCD.
fn modular_coprime(num: &MPoly, den: &MPoly, big: &BigArena) -> bool {
    // The pre-check is O(deg^2) modular work; huge degrees go straight to the
    // exact GCD instead of paying for a check that may not conclude.
    if num.len() > 512 || den.len() > 512 {
        return false;
    }
    for prime in [1_000_000_007u64, 998_244_353u64] {
        let (Some(a), Some(b)) = (
            mpoly_dense_mod(num, prime, big),
            mpoly_dense_mod(den, prime, big),
        ) else {
            continue;
        };
        if a.is_empty() || b.is_empty() {
            continue;
        }
        if poly_gcd_mod_is_one(&a, &b, prime) {
            return true;
        }
    }
    false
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
    // Constant-numerator / constant-denominator transfer functions (every
    // ladder voltage ratio) have gcd 1 by inspection, and a one-prime coprime
    // check proves the same for the rest without the exact integer GCD.
    let trivial_gcd = mpoly_is_constant(&num) || mpoly_is_constant(&den);
    let (mut num, mut den) = if trivial_gcd {
        (num, den)
    } else if modular_coprime(&num, &den, big) {
        (num, den)
    } else {
        let g = poly_gcd(&num, &den, arena);
        if g.is_empty() {
            (num, den)
        } else {
            (
                num.divides(&g, big).unwrap_or(num),
                den.divides(&g, big).unwrap_or(den),
            )
        }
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
