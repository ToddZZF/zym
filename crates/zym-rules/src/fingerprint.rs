//! Fast numerical fingerprinting for rewrite verification.
//!
//! Symbols are compiled to [`zym_jit::CompiledProgram`] and evaluated at
//! `K = 8` deterministic, non-degenerate sample points. Polynomial
//! expressions additionally get an exact `Fp30` modular check, which rejects
//! differences that floating-point rounding could hide.
//!
//! `probably_equal` is a *screen*: `true` means "no counterexample found",
//! not a proof. `is_definitely_nonzero` returns `true` only when a sample
//! provides a clear nonzero witness.

use zym_core::{Arena, ExprId, SymbolId, FOURIER_PRIMES};
use zym_jit::{CompileOptions, CompiledProgram};

use crate::diff::free_symbols;

/// Number of deterministic sample points.
pub const K: usize = 8;

/// Relative tolerance for the floating-point screen.
pub const REL_TOL: f64 = 1e-9;

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Deterministic non-degenerate sample points in `[0.37, 2.0)`.
pub fn sample_points(nvars: usize, seed: u64) -> Vec<Vec<f64>> {
    let mut state = seed | 1;
    (0..K)
        .map(|_| {
            (0..nvars)
                .map(|_| {
                    let v = (splitmix64(&mut state) >> 11) as f64 / (1u64 << 53) as f64;
                    0.37 + 1.63 * v
                })
                .collect()
        })
        .collect()
}

fn all_symbols(arena: &Arena, exprs: &[ExprId]) -> Vec<SymbolId> {
    let mut seen = hashbrown::HashSet::new();
    let mut out = Vec::new();
    for &e in exprs {
        for s in free_symbols(arena, e) {
            if seen.insert(s.0) {
                out.push(s);
            }
        }
    }
    out.zym_stable_by(|a, b| a.0.cmp(&b.0));
    out
}

fn compile_many(
    arena: &Arena,
    exprs: &[ExprId],
    syms: &[SymbolId],
    opts: CompileOptions,
) -> Option<CompiledProgram> {
    let gens: Vec<ExprId> = syms
        .iter()
        .map(|&s| arena.intern_sym(zym_core::RegionKind::Base, s))
        .collect();
    CompiledProgram::compile(arena, &gens, exprs, opts).ok()
}

fn close(a: f64, b: f64) -> bool {
    if a.is_nan() && b.is_nan() {
        return true;
    }
    if !a.is_finite() || !b.is_finite() {
        return a == b;
    }
    let scale = a.abs().max(b.abs()).max(1.0);
    (a - b).abs() <= REL_TOL * scale
}

/// Numerical screen: `true` when no sampled point distinguishes `a` from `b`.
pub fn probably_equal(arena: &Arena, a: ExprId, b: ExprId, vars: &[SymbolId]) -> bool {
    if a == b {
        return true;
    }
    let mut syms = vars.to_vec();
    for s in all_symbols(arena, &[a, b]) {
        if !syms.contains(&s) {
            syms.push(s);
        }
    }
    let opts = CompileOptions::default();
    let (Some(pa), Some(pb)) = (
        compile_many(arena, &[a], &syms, opts),
        compile_many(arena, &[b], &syms, opts),
    ) else {
        // Not numerically evaluable: cannot reject.
        return true;
    };
    let points = sample_points(syms.len(), 0xC0FF_EE12_3456_789A);
    let mut out_a = [0.0f64; 1];
    let mut out_b = [0.0f64; 1];
    for point in &points {
        if pa.eval_point(point, &mut out_a).is_err() || pb.eval_point(point, &mut out_b).is_err() {
            return true;
        }
        if !close(out_a[0], out_b[0]) {
            return false;
        }
    }

    // Exact modular cross-check for polynomial expressions.
    if let (Some(ma), Some(mb)) = (
        compile_many(
            arena,
            &[a],
            &syms,
            CompileOptions {
                fp30_prime: Some(FOURIER_PRIMES[0]),
                ..CompileOptions::default()
            },
        ),
        compile_many(
            arena,
            &[b],
            &syms,
            CompileOptions {
                fp30_prime: Some(FOURIER_PRIMES[0]),
                ..CompileOptions::default()
            },
        ),
    ) {
        if ma.program().supports_fp30 && mb.program().supports_fp30 {
            let fp = &FOURIER_PRIMES[0];
            let p = fp.p;
            for k in 0..K {
                let input: Vec<u32> = (0..syms.len())
                    .map(|i| (977 + 131 * k as u32 + 17 * i as u32) % p)
                    .collect();
                let mut ra = [0u32; 1];
                let mut rb = [0u32; 1];
                let mut sa = vec![0u32; ma.program().scratch_len()];
                let mut sb = vec![0u32; mb.program().scratch_len()];
                if ma
                    .program()
                    .eval_fp30(&input, &mut ra, &mut sa, fp)
                    .is_err()
                    || mb
                        .program()
                        .eval_fp30(&input, &mut rb, &mut sb, fp)
                        .is_err()
                {
                    break;
                }
                if ra[0] != rb[0] {
                    return false;
                }
            }
        }
    }
    true
}

/// Numerical screen: `f` is obviously not the zero function.
pub fn is_definitely_nonzero(arena: &Arena, f: ExprId, vars: &[SymbolId]) -> bool {
    if f == ExprId::ZERO {
        return false;
    }
    let mut syms = vars.to_vec();
    for s in all_symbols(arena, &[f]) {
        if !syms.contains(&s) {
            syms.push(s);
        }
    }
    let opts = CompileOptions::default();
    let Some(pf) = compile_many(arena, &[f], &syms, opts) else {
        return false;
    };
    let points = sample_points(syms.len(), 0xDEAD_BEEF_1234_5678);
    let mut out = [0.0f64; 1];
    for point in &points {
        if pf.eval_point(point, &mut out).is_err() {
            return false;
        }
        if out[0].is_finite() && out[0].abs() > 1e-6 {
            return true;
        }
    }

    if let Some(mf) = compile_many(
        arena,
        &[f],
        &syms,
        CompileOptions {
            fp30_prime: Some(FOURIER_PRIMES[0]),
            ..CompileOptions::default()
        },
    ) {
        if mf.program().supports_fp30 {
            let fp = &FOURIER_PRIMES[0];
            let p = fp.p;
            for k in 0..K {
                let input: Vec<u32> = (0..syms.len())
                    .map(|i| (1009 + 97 * k as u32 + 29 * i as u32) % p)
                    .collect();
                let mut r = [0u32; 1];
                let mut scratch = vec![0u32; mf.program().scratch_len()];
                if mf
                    .program()
                    .eval_fp30(&input, &mut r, &mut scratch, fp)
                    .is_ok()
                    && r[0] != 0
                {
                    return true;
                }
            }
        }
    }
    false
}

/// `false` only when a sample proves `f` nonzero; `true` means "possibly zero".
pub fn probably_zero(arena: &Arena, f: ExprId, vars: &[SymbolId]) -> bool {
    !is_definitely_nonzero(arena, f, vars)
}

/// Probability-style equality with an explicit variable list; identical to
/// [`probably_equal`] but returns `Some(false)` only when both are compilable.
pub fn definitely_different(arena: &Arena, a: ExprId, b: ExprId, vars: &[SymbolId]) -> bool {
    !probably_equal(arena, a, b, vars)
}

use zym_core::sort::ZymSort;
#[cfg(test)]
mod tests {
    use super::*;
    use zym_core::{FunKind, RegionKind};

    #[test]
    fn trig_identity_screen() {
        let arena = Arena::new(4);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let two_x = arena.mul(RegionKind::Base, &[arena.int(RegionKind::Base, 2), x]);
        let sin2x = arena.fun(RegionKind::Base, FunKind::Sin, &[two_x]);
        let sx = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);
        let cx = arena.fun(RegionKind::Base, FunKind::Cos, &[x]);
        let rhs = arena.mul(RegionKind::Base, &[arena.int(RegionKind::Base, 2), sx, cx]);
        let vars = [arena.symbol("x")];
        assert!(probably_equal(&arena, sin2x, rhs, &vars));
        let wrong = arena.add(RegionKind::Base, &[rhs, arena.int(RegionKind::Base, 1)]);
        assert!(!probably_equal(&arena, sin2x, wrong, &vars));
        assert!(!is_definitely_nonzero(
            &arena,
            arena.add(RegionKind::Base, &[sx, arena.neg(RegionKind::Base, sx)]),
            &vars
        ));
        assert!(is_definitely_nonzero(&arena, wrong, &vars));
    }
}
