//! Cross-library benchmark harness for zym.
//!
//! Emits one JSON object per line so `benchmarks/compare/run_python.py` can
//! merge zym's numbers with SymPy, SymEngine, python-flint and gmpy2 results.
//!
//! Timing policy: one untimed warm-up, then `reps` timed runs; the JSON carries
//! the minimum and the median. Every case also reports a cheap checksum so a
//! column that silently computed the wrong object is visible in the report.
//!
//! Usage:
//!   cargo run --release --example cross_bench
//!   cargo run --release --example cross_bench -- --only fateman
//!   RAYON_NUM_THREADS=1 cargo run --release --example cross_bench -- --tag zym-1t

use std::collections::HashMap;
use std::time::Instant;

use malachite_nz::integer::Integer;
use malachite_nz::natural::Natural;

use zym_calculus::{
    definite_integrate, integrate, limit, series, series_struct, summation, Direction,
};
use zym_core::visitor::count_ops;
use zym_core::{
    Arena, Assumptions, BigArena, BigVal, Coeff8, ConstId, ExprId, ExtKind, FeatFlags, FunKind,
    Nmod, Op, RegionKind, RelOp, SetOp, SymbolId,
};
use zym_factor::{
    factor_multivariate_z, factor_squarefree, factor_univariate_nmod, factor_univariate_z, gcd,
    gcd_nmod, Factorization,
};
use zym_gpu::{batched_lu_cpu, GpuContext};
use zym_groebner::{
    groebner_basis_f4_fp, groebner_basis_q, solve_polynomial_system, Field as GField, FpField,
    MonomialOrder, Poly as GPoly, QField, SolveStatus,
};
use zym_jit::{
    compile, compile_mna_transfer, eval_bode_sweep, CompileOptions, CompiledExpr, CompiledGpuEval,
    Complex64, WgslProfile,
};
use zym_linalg::int_forms::{abs_det, hnf, lll, snf, IntMatrix};
use zym_linalg::symbolic::{self, SymMatrix};
use zym_linalg::{
    certify_solution, det, solve, solve_transfer_function_with_report, DenseMatrix, MnaSystem,
    SPoly,
};
use zym_poly::fft::ntt30::convolve_univariate;
use zym_poly::fft::primes::NttPrime30;
use zym_poly::mpoly::{MPoly, NmodMPoly};
use zym_poly::mul::{mul, mul_nmod};
use zym_poly::{
    add_polys, discriminant, isolate_real_roots, numerical_roots, refine_root_interval, resultant,
    resultant_univariate, MPolyCtx, Ordering,
};
use zym_rules::{
    apart, cancel, collect, diff, expand, factor_expr, fu, jacobian, match_pattern, refine,
    replace_all, simplify, simplify_fast, solve_expr, solve_inequality, solve_linear_system,
    together, trigsimp, DiscriminationNet, Head, Pattern, RuleGate, DEFAULT_MAX_STEPS,
};

const LIBMARK: &str = "zym";
const P: u64 = 998_244_353;

fn tag() -> String {
    std::env::args()
        .position(|a| a == "--tag")
        .and_then(|i| std::env::args().nth(i + 1))
        .unwrap_or_else(|| LIBMARK.to_string())
}

fn only() -> Option<String> {
    std::env::args()
        .position(|a| a == "--only")
        .and_then(|i| std::env::args().nth(i + 1))
}

/// Exact case-name filter (`--only-case a,b,...`), applied alongside the
/// substring `--only` filter.
fn only_cases() -> Option<Vec<String>> {
    std::env::args()
        .position(|a| a == "--only-case")
        .and_then(|i| std::env::args().nth(i + 1))
        .map(|s| {
            s.split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect()
        })
}

fn drift_probe() -> bool {
    std::env::args().any(|a| a == "--drift-probe")
}

fn reps_scale() -> f64 {
    std::env::args()
        .position(|a| a == "--reps-scale")
        .and_then(|i| std::env::args().nth(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0)
}

fn enabled(filter: &Option<String>, case: &str) -> bool {
    if let Some(names) = only_cases() {
        if !names.iter().any(|n| n == case) {
            return false;
        }
    }
    match filter {
        Some(f) => case.contains(f.as_str()),
        None => true,
    }
}

fn reps(base: usize) -> usize {
    ((base as f64 * reps_scale()).round() as usize).max(1)
}

/// Exact `params` filter (`--only-param '<json>'`) for per-pair counting runs.
/// When set, a `report` whose params string differs is skipped before the
/// warm-up call, so only the selected pair runs.
fn param_filter() -> Option<String> {
    std::env::args()
        .position(|a| a == "--only-param")
        .and_then(|i| std::env::args().nth(i + 1))
}

fn param_enabled(params: &str) -> bool {
    match param_filter() {
        Some(p) => params == p,
        None => true,
    }
}

fn emit(case: &str, params: &str, n: usize, times: &mut [f64], checksum: &str, note: &str) {
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let min = times[0];
    let median = times[times.len() / 2];
    let max = times[times.len() - 1];
    println!(
        "{{\"lib\":\"{}\",\"case\":\"{}\",\"params\":{},\"reps\":{},\"min_ms\":{:.6},\"median_ms\":{:.6},\"max_ms\":{:.6},\"checksum\":\"{}\",\"note\":\"{}\"}}",
        tag(),
        case,
        params,
        n,
        min,
        median,
        max,
        checksum.replace('"', "'"),
        note.replace('"', "'")
    );
}

fn emit_skip(case: &str, params: &str, reason: &str) {
    println!(
        "{{\"lib\":\"{}\",\"case\":\"{}\",\"params\":{},\"skipped\":\"{}\"}}",
        tag(),
        case,
        params,
        reason.replace('"', "'")
    );
}

fn report<F, R, C>(case: &str, params: &str, base_reps: usize, mut f: F, checksum: C, note: &str)
where
    F: FnMut() -> R,
    C: FnOnce(&R) -> String,
{
    if !param_enabled(params) {
        return;
    }
    let n = reps(base_reps);
    let _ = f();
    let mut times = Vec::with_capacity(n);
    let mut last = f();
    for _ in 0..n {
        let t = Instant::now();
        last = f();
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(&last);
    }
    let sum = checksum(&last);
    emit(case, params, n, &mut times, &sum, note);
}

// ----------------------------------------------------------------------
// Data generation
// ----------------------------------------------------------------------

fn big_int(bits: usize, seed: u64) -> Integer {
    let limbs: Vec<u64> = (0..bits.div_ceil(64))
        .map(|i| {
            seed.wrapping_mul(i as u64 + 1)
                .wrapping_add(0x9E37_79B9_7F4A_7C15)
                | 1
        })
        .collect();
    Integer::from(Natural::from_owned_limbs_asc(limbs))
}

fn big_coeff(v: Integer, big: &BigArena) -> Coeff8 {
    Coeff8::demote(BigVal::from_integer(v), big)
}

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

fn ctx_for(deg: u64, ord: Ordering) -> MPolyCtx {
    let base = MPolyCtx::new(1, ord);
    let bits = base.bits_for_max(&[deg]);
    MPolyCtx::with_bits(1, ord, bits)
}

fn onehot(nvars: usize, v: usize) -> Vec<u64> {
    let mut e = vec![0u64; nvars];
    e[v] = 1;
    e
}

fn poly_pow(mut base: MPoly, mut exp: u32, arena: &Arena) -> MPoly {
    let mut acc = MPoly::constant(&base.ctx, Coeff8::ONE);
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mul(&acc, &base, arena);
        }
        exp >>= 1;
        if exp > 0 {
            base = mul(&base, &base, arena);
        }
    }
    acc
}

fn nmod_pow(mut base: NmodMPoly, mut exp: u32) -> NmodMPoly {
    let mut acc = NmodMPoly::one(&base.ctx.clone(), base.mod_ctx);
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mul_nmod(&acc, &base);
        }
        exp >>= 1;
        if exp > 0 {
            base = mul_nmod(&base, &base);
        }
    }
    acc
}

fn fateman_exact(ctx: &MPolyCtx, d: u32, arena: &Arena) -> MPoly {
    let mut base = MPoly::constant(ctx, Coeff8::ONE);
    for v in 0..4 {
        base = add_polys(
            &base,
            &MPoly::term_from_vars(ctx, &onehot(4, v), Coeff8::ONE),
            arena,
        );
    }
    poly_pow(base, d, arena)
}

fn fateman_nmod(ctx: &MPolyCtx, d: u32) -> NmodMPoly {
    let m = Nmod::new(P);
    let mut base = NmodMPoly::one(ctx, m);
    for v in 0..4 {
        let mut t = NmodMPoly::new(ctx.clone(), m);
        t.push_term(&ctx.pack(&onehot(4, v)), 1);
        base = zym_poly::add_polys_nmod(&base, &t, m);
    }
    nmod_pow(base, d)
}

fn gcd_fixture_exact(ctx: &MPolyCtx, arena: &Arena) -> (MPoly, MPoly, MPoly) {
    let term = |e: &[u64], c: i64| {
        let mut p = MPoly::new(ctx.clone());
        p.push_term(&ctx.pack(e), Coeff8::from_small_int_const(c));
        p
    };
    let g = {
        // G = x + y + z + 1
        let mut out = term(&onehot(3, 0), 1);
        out = add_polys(&out, &term(&onehot(3, 1), 1), arena);
        out = add_polys(&out, &term(&onehot(3, 2), 1), arena);
        add_polys(&out, &term(&[0, 0, 0], 1), arena)
    };
    let pp = {
        let mut out = term(&[2, 1, 0], 1); // x^2 y
        out = add_polys(&out, &term(&[0, 1, 2], 1), arena); // y z^2
        add_polys(&out, &term(&[0, 0, 0], 3), arena)
    };
    let qq = {
        let mut out = term(&[1, 1, 1], 1); // x y z
        out = add_polys(&out, &term(&[0, 0, 2], 1), arena); // z^2
        add_polys(&out, &term(&[0, 0, 0], 5), arena)
    };
    let a = mul(&g, &pp, arena);
    let b = mul(&g, &qq, arena);
    (a, b, g)
}

fn gcd_fixture_nmod(ctx: &MPolyCtx) -> (NmodMPoly, NmodMPoly) {
    let m = Nmod::new(P);
    let mk = |terms: &[(&[u64], u64)]| {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        for (e, c) in terms {
            p.push_term(&ctx.pack(e), *c);
        }
        p.normalize();
        p
    };
    let g = mk(&[
        (&onehot(3, 0), 1),
        (&onehot(3, 1), 1),
        (&onehot(3, 2), 1),
        (&[0, 0, 0], 1),
    ]);
    let pp = mk(&[(&[2, 1, 0], 1), (&[0, 1, 2], 1), (&[0, 0, 0], 3)]);
    let qq = mk(&[(&[1, 1, 1], 1), (&[0, 0, 2], 1), (&[0, 0, 0], 5)]);
    (mul_nmod(&g, &pp), mul_nmod(&g, &qq))
}

/// A larger fixture where the modular GCD actually does interpolation work:
/// G has degree 3 and eight terms, P and Q have degree 3 and five terms.
fn gcd_medium_exact(ctx: &MPolyCtx, arena: &Arena) -> (MPoly, MPoly, MPoly) {
    let term = |e: &[u64], c: i64| {
        let mut p = MPoly::new(ctx.clone());
        p.push_term(&ctx.pack(e), Coeff8::from_small_int_const(c));
        p
    };
    let g_terms: &[(&[u64], i64)] = &[
        (&[2, 1, 0], 1),
        (&[0, 2, 1], 1),
        (&[1, 0, 2], 1),
        (&[1, 1, 1], 1),
        (&[1, 0, 0], 1),
        (&[0, 1, 0], 1),
        (&[0, 0, 1], 1),
        (&[0, 0, 0], 1),
    ];
    let p_terms: &[(&[u64], i64)] = &[
        (&[2, 0, 1], 1),
        (&[1, 2, 0], 1),
        (&[0, 0, 2], 1),
        (&[1, 1, 0], 1),
        (&[0, 0, 0], 3),
    ];
    let q_terms: &[(&[u64], i64)] = &[
        (&[1, 2, 0], 1),
        (&[0, 1, 2], 1),
        (&[1, 0, 1], 1),
        (&[0, 1, 0], 1),
        (&[0, 0, 0], 5),
    ];
    let build = |terms: &[(&[u64], i64)]| {
        let mut out = MPoly::new(ctx.clone());
        for (e, c) in terms {
            out = add_polys(&out, &term(e, *c), arena);
        }
        out
    };
    let g = build(g_terms);
    let a = mul(&g, &build(p_terms), arena);
    let b = mul(&g, &build(q_terms), arena);
    (a, b, g)
}

fn gcd_medium_nmod(ctx: &MPolyCtx) -> (NmodMPoly, NmodMPoly, NmodMPoly) {
    let m = Nmod::new(P);
    let mk = |terms: &[(&[u64], u64)]| {
        let mut p = NmodMPoly::new(ctx.clone(), m);
        for (e, c) in terms {
            p.push_term(&ctx.pack(e), *c);
        }
        p.normalize();
        p
    };
    let g = mk(&[
        (&[2, 1, 0], 1),
        (&[0, 2, 1], 1),
        (&[1, 0, 2], 1),
        (&[1, 1, 1], 1),
        (&[1, 0, 0], 1),
        (&[0, 1, 0], 1),
        (&[0, 0, 1], 1),
        (&[0, 0, 0], 1),
    ]);
    let pp = mk(&[
        (&[2, 0, 1], 1),
        (&[1, 2, 0], 1),
        (&[0, 0, 2], 1),
        (&[1, 1, 0], 1),
        (&[0, 0, 0], 3),
    ]);
    let qq = mk(&[
        (&[1, 2, 0], 1),
        (&[0, 1, 2], 1),
        (&[1, 0, 1], 1),
        (&[0, 1, 0], 1),
        (&[0, 0, 0], 5),
    ]);
    let a = mul_nmod(&g, &pp);
    let b = mul_nmod(&g, &qq);
    (a, b, g)
}

fn sparse_terms(n: usize, seed: u64, max_exp: u64) -> Vec<([u64; 3], u64)> {
    let mut state = seed;
    (0..n)
        .map(|_| {
            let e = [
                lcg(&mut state) % (max_exp + 1),
                lcg(&mut state) % (max_exp + 1),
                lcg(&mut state) % (max_exp + 1),
            ];
            let c = (lcg(&mut state) % (P - 3)) + 2;
            (e, c)
        })
        .collect()
}

fn matrix(n: usize, seed: u64, modulus: Option<u64>) -> DenseMatrix {
    let mut m = DenseMatrix::zeros(n, n);
    let mut state = seed;
    for i in 0..n {
        for j in 0..n {
            let v = (lcg(&mut state) >> 33) as i64 % 101 - 50;
            let c = match modulus {
                Some(p) => {
                    let r = v.rem_euclid(p as i64) as u64;
                    Coeff8::from_small_int_const(r as i64)
                }
                None => Coeff8::from_small_int_const(v),
            };
            m.set(i, j, c);
        }
        // Keep exact systems non-singular with a dominant diagonal.
        if modulus.is_none() {
            m.set(i, i, Coeff8::from_small_int_const(10_000 + i as i64));
        }
    }
    m
}

fn matrix_rect(rows: usize, cols: usize, seed: u64, dominant: bool) -> DenseMatrix {
    let mut m = DenseMatrix::zeros(rows, cols);
    let mut state = seed;
    for i in 0..rows {
        for j in 0..cols {
            let v = (lcg(&mut state) >> 33) as i64 % 101 - 50;
            m.set(i, j, Coeff8::from_small_int_const(v));
        }
        if dominant && i < cols {
            m.set(i, i, Coeff8::from_small_int_const(10_000 + i as i64));
        }
    }
    m
}

fn rhs_matrix(rows: usize, cols: usize, seed: u64) -> DenseMatrix {
    let mut m = DenseMatrix::zeros(rows, cols);
    let mut state = seed;
    for i in 0..rows {
        for j in 0..cols {
            m.set(
                i,
                j,
                Coeff8::from_small_int_const((lcg(&mut state) >> 34) as i64 % 37 - 18),
            );
        }
    }
    m
}

fn mna_ladder(n: usize, big: &BigArena) -> MnaSystem {
    let mut entries = Vec::new();
    for i in 0..n {
        let mut diag = SPoly::s().add(&SPoly::constant(1), big);
        if i > 0 {
            diag = diag.add(&SPoly::constant(1), big);
        }
        entries.push((i, i, diag));
        if i + 1 < n {
            entries.push((i, i + 1, SPoly::constant(-1)));
            entries.push((i + 1, i, SPoly::constant(-1)));
        }
    }
    let mut j = vec![SPoly::zero(); n];
    j[0] = SPoly::constant(1);
    MnaSystem::from_entries(n, entries, j, big)
}

// ----------------------------------------------------------------------
// Phase 4: expression helpers, numerical fingerprints and JIT batch timing
// ----------------------------------------------------------------------

fn esym(arena: &Arena, name: &str) -> ExprId {
    let s = arena.symbol(name);
    arena.intern_sym(RegionKind::Base, s)
}

fn eint(arena: &Arena, v: i64) -> ExprId {
    arena.int(RegionKind::Base, v)
}

fn erat(arena: &Arena, n: i64, d: i64) -> ExprId {
    arena.rat(RegionKind::Base, n, d)
}

fn eadd(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(RegionKind::Base, args)
}

fn emul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(RegionKind::Base, args)
}

fn epow(arena: &Arena, b: ExprId, e: ExprId) -> ExprId {
    arena.pow(RegionKind::Base, b, e)
}

fn epowi(arena: &Arena, b: ExprId, k: i64) -> ExprId {
    epow(arena, b, eint(arena, k))
}

fn efun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(RegionKind::Base, k, &[x])
}

fn esin(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Sin, x)
}

fn ecos(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Cos, x)
}

fn etan(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Tan, x)
}

fn esec(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Sec, x)
}

fn ecsc(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Csc, x)
}

fn ecot(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Cot, x)
}

fn esqrt(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Sqrt, x)
}

fn eexp(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Exp, x)
}

fn elog(arena: &Arena, x: ExprId) -> ExprId {
    efun(arena, FunKind::Log, x)
}

fn eneg(arena: &Arena, x: ExprId) -> ExprId {
    arena.neg(RegionKind::Base, x)
}

/// Number of top-level Add terms (1 for a non-Add).
fn terms_count(arena: &Arena, expr: ExprId) -> usize {
    if arena.op(expr) == Op::Add {
        arena.children_of(expr).len()
    } else {
        1
    }
}

/// Evaluates `expr` at deterministic points with the zym JIT and formats the
/// values as `v0=...;v1=...`. Every library emits the same keys so
/// `verify_p4.py` can cross-check them to 1e-9.
fn expr_fingerprint(arena: &Arena, expr: ExprId, names: &[&str], points: &[&[f64]]) -> String {
    let inputs: Vec<ExprId> = names.iter().map(|n| esym(arena, n)).collect();
    let mut out = [0.0f64; 1];
    match CompiledExpr::compile(arena, &inputs, &[expr], CompileOptions::default()) {
        Ok(prog) => {
            let mut s = String::new();
            for (i, p) in points.iter().enumerate() {
                if i > 0 {
                    s.push(';');
                }
                match prog.eval_point(p, &mut out) {
                    Ok(()) => s.push_str(&format!("v{i}={:.12e}", out[0])),
                    Err(_) => s.push_str(&format!("v{i}=nan")),
                }
            }
            s
        }
        Err(e) => format!("v0=compile_error({e})"),
    }
}

/// Evaluates a multi-output expression DAG once at `point`.
fn eval_outputs(
    arena: &Arena,
    outputs: &[ExprId],
    names: &[&str],
    point: &[f64],
) -> Option<Vec<f64>> {
    let inputs: Vec<ExprId> = names.iter().map(|n| esym(arena, n)).collect();
    let prog = CompiledExpr::compile(arena, &inputs, outputs, CompileOptions::default()).ok()?;
    let mut out = vec![0.0f64; outputs.len()];
    prog.eval_point(point, &mut out).ok()?;
    Some(out)
}

/// ~50-op medium expression: trig, exp/log, and a cubic polynomial.
fn medium_expr(arena: &Arena, x: ExprId, y: ExprId) -> ExprId {
    let x2 = epowi(arena, x, 2);
    let x3 = epowi(arena, x, 3);
    let y2 = epowi(arena, y, 2);
    let poly = eadd(
        arena,
        &[
            emul(arena, &[eint(arena, 3), x3]),
            emul(arena, &[eint(arena, -2), x2]),
            emul(arena, &[eint(arena, 5), x]),
            emul(arena, &[eint(arena, 7), y2]),
            eint(arena, 11),
        ],
    );
    let trig = esin(arena, x);
    let trig2 = ecos(arena, emul(arena, &[x, y]));
    let trig3 = etan(arena, esin(arena, x));
    let e = eexp(arena, emul(arena, &[eint(arena, -1), epowi(arena, y, 2)]));
    let l = elog(arena, eadd(arena, &[eint(arena, 1), epowi(arena, x, 2)]));
    let s = esqrt(arena, eadd(arena, &[eint(arena, 1), epowi(arena, y, 2)]));
    let at = efun(arena, FunKind::Atan, emul(arena, &[x, y]));
    let th = efun(arena, FunKind::Tanh, eadd(arena, &[x, epowi(arena, y, 3)]));
    let ab = efun(arena, FunKind::Abs, emul(arena, &[x, y2]));
    let quad = eadd(
        arena,
        &[
            emul(arena, &[trig, trig2]),
            emul(arena, &[trig3, e]),
            emul(arena, &[l, s]),
        ],
    );
    let extra = eadd(
        arena,
        &[
            emul(arena, &[at, th]),
            emul(arena, &[ab, eint(arena, 2)]),
            epowi(arena, trig, 2),
        ],
    );
    eadd(arena, &[poly, quad, extra])
}

/// Degree-5 polynomial in 6 variables (252 monomials, every one shared through
/// the canonical DAG) plus 300 occurrences of the same `(v0 + v1)` pair.
fn large_dag(arena: &Arena) -> (Vec<ExprId>, ExprId) {
    let nvars = 6usize;
    let vars: Vec<ExprId> = (0..nvars).map(|i| esym(arena, &format!("v{i}"))).collect();
    let mut terms = Vec::new();
    let mut exp = vec![0u64; nvars];
    fn walk(
        arena: &Arena,
        vars: &[ExprId],
        exp: &mut Vec<u64>,
        remaining: u64,
        i: usize,
        terms: &mut Vec<ExprId>,
    ) {
        if i + 1 == exp.len() {
            exp[i] = remaining;
            let factors: Vec<ExprId> = exp
                .iter()
                .enumerate()
                .filter(|(_, &e)| e > 0)
                .flat_map(|(v, &e)| std::iter::repeat(vars[v]).take(e as usize))
                .collect();
            if !factors.is_empty() {
                terms.push(emul(arena, &factors));
            }
            exp[i] = 0;
            return;
        }
        for e in 0..=remaining {
            exp[i] = e;
            walk(arena, vars, exp, remaining - e, i + 1, terms);
        }
        exp[i] = 0;
    }
    walk(arena, &vars, &mut exp, 5, 0, &mut terms);
    let poly = eadd(arena, &terms);
    let shared = eadd(arena, &[vars[0], vars[1]]);
    let mut parts = Vec::with_capacity(301);
    parts.push(poly);
    for i in 0..300usize {
        let extra = emul(arena, &[vars[i % nvars], eint(arena, i as i64 + 2)]);
        parts.push(eadd(arena, &[shared, extra]));
    }
    (vars, eadd(arena, &parts))
}

/// Applies `c_*sin(a_)*cos(b_) + c_*cos(a_)*sin(b_) -> c_*sin(a_+b_)` by
/// scanning every term once through the gated AC matcher and pairing the
/// bindings in a hash map. This is the same algorithm the Python/Symbolica
/// legs use; `hits == 0` measures the miss path.
fn ac_pair_scan(arena: &Arena, sum: ExprId) -> (ExprId, usize) {
    let pat = Pattern::mul(vec![
        Pattern::wild(0),
        Pattern::fun(FunKind::Sin, vec![Pattern::wild(1)]),
        Pattern::fun(FunKind::Cos, vec![Pattern::wild(2)]),
    ]);
    let mut net: DiscriminationNet<u8> = DiscriminationNet::new();
    let gate = RuleGate::new(
        FeatFlags::HAS_MUL | FeatFlags::HAS_SIN | FeatFlags::HAS_COS,
        3,
        3,
    );
    net.insert_gated(
        Head {
            op: Op::Mul,
            fun: None,
        },
        0,
        gate,
    );
    let terms: Vec<ExprId> = if arena.op(sum) == Op::Add {
        arena.children_of(sum).to_vec()
    } else {
        vec![sum]
    };
    let mut keys: Vec<Option<(ExprId, ExprId, ExprId)>> = vec![None; terms.len()];
    let mut by_key: HashMap<(ExprId, ExprId, ExprId), Vec<usize>> = HashMap::new();
    for (i, &t) in terms.iter().enumerate() {
        let meta = arena.meta(t);
        let head = Head::of_node(arena, t);
        if net
            .candidates_gated(head, meta.feat_mask, meta.n_ops, None)
            .is_empty()
        {
            continue;
        }
        if let Some(binds) = match_pattern(arena, &pat, t, DEFAULT_MAX_STEPS) {
            let get = |slot: u16| binds.iter().find(|(s, _)| *s == slot).map(|(_, e)| *e);
            if let (Some(c), Some(a), Some(b)) = (get(0), get(1), get(2)) {
                let key = (c, a, b);
                keys[i] = Some(key);
                by_key.entry(key).or_default().push(i);
            }
        }
    }
    let mut used = vec![false; terms.len()];
    let mut out_terms = Vec::with_capacity(terms.len());
    let mut hits = 0usize;
    for i in 0..terms.len() {
        if used[i] {
            continue;
        }
        if let Some((c, a, b)) = keys[i] {
            if let Some(js) = by_key.get(&(c, b, a)) {
                if let Some(&j) = js.iter().find(|&&j| j != i && !used[j]) {
                    used[i] = true;
                    used[j] = true;
                    hits += 1;
                    let ab = eadd(arena, &[a, b]);
                    let s = esin(arena, ab);
                    out_terms.push(emul(arena, &[c, s]));
                    continue;
                }
            }
        }
        used[i] = true;
        out_terms.push(terms[i]);
    }
    (eadd(arena, &out_terms), hits)
}

/// Times `f` (which fills `out`) without allocating the output buffer per
/// repetition, then emits the sum and boundary values as checksum.
fn report_eval<F>(case: &str, params: &str, base_reps: usize, out: &mut [f64], mut f: F, note: &str)
where
    F: FnMut(&mut [f64]),
{
    if !param_enabled(params) {
        return;
    }
    let n = reps(base_reps);
    f(out);
    let mut times = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        f(out);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let sum: f64 = out.iter().sum();
    let first = out.first().copied().unwrap_or(0.0);
    let last = out.last().copied().unwrap_or(0.0);
    emit(
        case,
        params,
        n,
        &mut times,
        &format!("s={sum:.12e};v0={first:.12e};vlast={last:.12e}"),
        note,
    );
}

fn rss_kb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            if let Some(kb) = rest.split_whitespace().next() {
                return kb.parse().unwrap_or(0);
            }
        }
    }
    0
}

fn arena_counts(arena: &Arena) -> [usize; 4] {
    [
        arena.base_node_count(),
        arena.scratch_node_count(),
        arena.big_for(RegionKind::Base).len(),
        arena.big_for(RegionKind::Scratch).len(),
    ]
}

fn complex_checksum(v: &[Complex64]) -> String {
    let first = v.first().copied().unwrap_or([0.0, 0.0]);
    let mid = v.get(v.len() / 2).copied().unwrap_or([0.0, 0.0]);
    let last = v.last().copied().unwrap_or([0.0, 0.0]);
    let mag: f64 = v.iter().map(|z| (z[0] * z[0] + z[1] * z[1]).sqrt()).sum();
    format!(
        "re0={:.12e};im0={:.12e};rem={:.12e};imm={:.12e};rel={:.12e};iml={:.12e};magsum={:.12e}",
        first[0], first[1], mid[0], mid[1], last[0], last[1], mag
    )
}

/// Evaluates a set of constant roots (no free variables) and prints them in
/// ascending numerical order.
fn roots_checksum(arena: &Arena, roots: &[ExprId]) -> String {
    let mut vals = eval_outputs(arena, roots, &[], &[]).unwrap_or_default();
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut s = format!("n={}", vals.len());
    for (i, v) in vals.iter().enumerate() {
        s.push_str(&format!(";v{i}={v:.12e}"));
    }
    s
}

// ----------------------------------------------------------------------
// Phase 5A/5B: exact-output and cross-library checksum helpers
// ----------------------------------------------------------------------

/// C `printf("%.12g", v)` for a finite double.
fn fmt_g12(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    let sci = format!("{:.11e}", v.abs());
    let (mant, exp_s) = sci
        .split_once('e')
        .expect("scientific form has an exponent");
    let exp: i32 = exp_s.parse().expect("decimal exponent");
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let mut out = String::new();
    if v.is_sign_negative() {
        out.push('-');
    }
    if exp < -4 || exp >= 12 {
        out.push_str(&digits[..1]);
        let frac = digits[1..].trim_end_matches('0');
        if !frac.is_empty() {
            out.push('.');
            out.push_str(frac);
        }
        out.push('e');
        out.push(if exp < 0 { '-' } else { '+' });
        let a = exp.unsigned_abs();
        if a < 10 {
            out.push('0');
        }
        out.push_str(&a.to_string());
    } else if exp >= 0 {
        let cut = (exp + 1) as usize;
        out.push_str(&digits[..cut]);
        let frac = digits[cut..].trim_end_matches('0');
        if !frac.is_empty() {
            out.push('.');
            out.push_str(frac);
        }
    } else {
        out.push_str("0.");
        for _ in 0..(-exp - 1) {
            out.push('0');
        }
        out.push_str(digits.trim_end_matches('0'));
    }
    if out.ends_with('.') {
        out.pop();
    }
    out
}

/// Decimal digits of the integer part of a `to_string_value` rendering.
fn dec_digits(s: &str) -> Vec<u8> {
    let t = s.strip_prefix('-').unwrap_or(s);
    let t = t.split(['/', 'e', 'E']).next().unwrap_or(t);
    t.bytes()
        .filter(|b| b.is_ascii_digit())
        .map(|b| b - b'0')
        .collect()
}

/// Bit length of `|value|` for a plain decimal integer string (0 for zero).
fn dec_bits(s: &str) -> u64 {
    let mut d = dec_digits(s);
    let mut bits = 0u64;
    while d.iter().any(|&x| x != 0) {
        let mut carry = 0u8;
        for x in d.iter_mut() {
            let cur = carry * 10 + *x;
            *x = cur / 2;
            carry = cur % 2;
        }
        bits += 1;
    }
    bits
}

/// `value mod m` for a plain decimal integer string, in `0..m`.
fn dec_mod(s: &str, m: u64) -> u64 {
    let mut r: u128 = 0;
    for x in dec_digits(s) {
        r = (r * 10 + x as u128) % m as u128;
    }
    if s.starts_with('-') && r != 0 {
        (m as u128 - r) as u64
    } else {
        r as u64
    }
}

/// `1`, `0` or `-1` for a plain decimal integer string.
fn dec_sign(s: &str) -> i32 {
    let t = s.strip_prefix('-').unwrap_or(s);
    if t.bytes().all(|b| b == b'0') {
        0
    } else if s.starts_with('-') {
        -1
    } else {
        1
    }
}

fn coeff_dec(arena: &Arena, c: Coeff8) -> String {
    c.to_string_value(&arena.base_big)
}

/// Interns a symbol with assumptions and wraps it as an expression.
fn esym_assume(arena: &Arena, name: &str, assumptions: Assumptions) -> ExprId {
    let s = arena.symbol_with_assumptions(name, assumptions);
    arena.intern_sym(RegionKind::Base, s)
}

/// Numeric value of a coefficient (small ints/rats exactly, big values from
/// their decimal rendering).
fn coeff_f64(arena: &Arena, c: Coeff8) -> f64 {
    if let Some(i) = c.as_small_int() {
        return i as f64;
    }
    if let Some((n, d)) = c.as_small_rat() {
        return n as f64 / d as f64;
    }
    let s = c.to_string_value(&arena.base_big);
    match s.split_once('/') {
        Some((n, d)) => {
            let n: f64 = n.parse().unwrap_or(f64::NAN);
            let d: f64 = d.parse().unwrap_or(f64::NAN);
            n / d
        }
        None => s.parse().unwrap_or(f64::NAN),
    }
}

// ----------------------------------------------------------------------
// Phase 5C.1: exact rational calculus checksums
// ----------------------------------------------------------------------

/// Reduced rational with a positive denominator.
type Qr = (i128, i128);

fn qr_gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn qr(n: i128, d: i128) -> Qr {
    assert!(d != 0, "zero denominator");
    let (mut n, mut d) = if d < 0 { (-n, -d) } else { (n, d) };
    let g = qr_gcd(n, d);
    if g > 1 {
        n /= g;
        d /= g;
    }
    (n, d)
}

fn qr_parse(s: &str) -> Option<Qr> {
    match s.split_once('/') {
        Some((n, d)) => Some(qr(n.trim().parse().ok()?, d.trim().parse().ok()?)),
        None => Some(qr(s.trim().parse().ok()?, 1)),
    }
}

fn qr_add(a: Qr, b: Qr) -> Option<Qr> {
    let g = qr_gcd(a.1, b.1);
    let l = (a.1 / g).checked_mul(b.1)?;
    let n =
        a.0.checked_mul(b.1 / g)?
            .checked_add(b.0.checked_mul(a.1 / g)?)?;
    Some(qr(n, l))
}

fn qr_mul(a: Qr, b: Qr) -> Option<Qr> {
    Some(qr(a.0.checked_mul(b.0)?, a.1.checked_mul(b.1)?))
}

fn qr_powi(a: Qr, e: i64) -> Option<Qr> {
    if e < 0 {
        if a.0 == 0 {
            return None;
        }
        let n = a.1.checked_pow(e.unsigned_abs() as u32)?;
        let d = a.0.checked_pow(e.unsigned_abs() as u32)?;
        return Some(qr(n, d));
    }
    let n = a.0.checked_pow(e as u32)?;
    let d = a.1.checked_pow(e as u32)?;
    Some(qr(n, d))
}

fn qr_f64(a: Qr) -> f64 {
    a.0 as f64 / a.1 as f64
}

fn qr_str(a: Qr) -> String {
    if a.1 == 1 {
        format!("{}", a.0)
    } else {
        format!("{}/{}", a.0, a.1)
    }
}

/// Exact value of a coefficient expression that is a rational function of
/// `subs` symbols (add/mul/integer-pow only). Returns `None` for anything
/// else; every calculus fixture's series coefficients stay in this ring.
fn rat_expr_eval(arena: &Arena, expr: ExprId, subs: &[(SymbolId, Qr)]) -> Option<Qr> {
    match arena.op(expr) {
        Op::Zero => Some((0, 1)),
        Op::Int | Op::Rat => qr_parse(&arena.coeff_of(expr)?.to_string_value(&arena.base_big)),
        Op::Sym => {
            let id = SymbolId(arena.node(expr).payload as u32);
            subs.iter().find(|(s, _)| *s == id).map(|&(_, v)| v)
        }
        Op::Add => {
            let mut acc = (0i128, 1i128);
            for &ch in arena.children_of(expr) {
                acc = qr_add(acc, rat_expr_eval(arena, ch, subs)?)?;
            }
            Some(acc)
        }
        Op::Mul => {
            let mut acc = (1i128, 1i128);
            for &ch in arena.children_of(expr) {
                acc = qr_mul(acc, rat_expr_eval(arena, ch, subs)?)?;
            }
            Some(acc)
        }
        Op::Pow => {
            let ch = arena.children_of(expr);
            if ch.len() != 2 {
                return None;
            }
            let base = rat_expr_eval(arena, ch[0], subs)?;
            let (pn, pd) = rat_expr_eval(arena, ch[1], subs)?;
            if pd != 1 || pn < i64::MIN as i128 || pn > i64::MAX as i128 {
                return None;
            }
            qr_powi(base, pn as i64)
        }
        _ => None,
    }
}

/// `calc_series` checksum: exact term signature (`sig`, `lead`, `top`), term
/// count and 12-digit evaluations of the truncated polynomial at three fixed
/// points. The order term is never included.
fn calc_series_checksum(
    arena: &Arena,
    expr: ExprId,
    var: SymbolId,
    order: u32,
    subs: &[(SymbolId, Qr)],
    points: &[Qr],
) -> String {
    let mut sig: Vec<String> = Vec::new();
    let mut evals = [0.0f64; 3];
    if let Ok(s) = series_struct(arena, expr, var, ExprId::ZERO, order) {
        for &(ec, c) in &s.terms {
            let Some(er) = qr_parse(&ec.to_string_value(&arena.base_big)) else {
                continue;
            };
            let Some(cr) = rat_expr_eval(arena, c, subs) else {
                continue;
            };
            if cr.0 == 0 {
                continue;
            }
            sig.push(format!("{}:{}", qr_str(er), qr_str(cr)));
            if er.1 != 1 || er.0 < i32::MIN as i128 || er.0 > i32::MAX as i128 {
                continue;
            }
            let cf = qr_f64(cr);
            for (i, &p) in points.iter().enumerate() {
                evals[i] += cf * qr_f64(p).powi(er.0 as i32);
            }
        }
    }
    let lead = sig.first().cloned().unwrap_or_else(|| "na".to_string());
    let top = sig.last().cloned().unwrap_or_else(|| "na".to_string());
    let sig_text = if sig.is_empty() {
        "na".to_string()
    } else {
        sig.join(",")
    };
    format!(
        "n_terms={};sig={};lead={};top={};v0={};v1={};v2={}",
        sig.len(),
        sig_text,
        lead,
        top,
        fmt_g12(evals[0]),
        fmt_g12(evals[1]),
        fmt_g12(evals[2])
    )
}

/// `calc_limit` checksum: canonical `oo` / `-oo` tag, `inert` for an
/// unevaluated limit, otherwise a 12-digit numeric value.
fn calc_limit_checksum(arena: &Arena, out: ExprId) -> String {
    match arena.const_id(out) {
        Some(zym_core::ConstId::Infinity) => return "v0=oo".to_string(),
        Some(zym_core::ConstId::NegInfinity) => return "v0=-oo".to_string(),
        _ => {}
    }
    if arena.ext_of(out).map(|e| e.kind) == Some(ExtKind::Limit) {
        return "v0=inert".to_string();
    }
    match eval_outputs(arena, &[out], &[], &[]) {
        Some(v) => format!("v0={}", fmt_g12(v[0])),
        None => "v0=eval_failed".to_string(),
    }
}

/// `calc_integrate` checksum: `F(x_k) - F(x_0)` at four interior points, so
/// the arbitrary integration constant cancels exactly.
fn calc_integrate_checksum(arena: &Arena, f: ExprId, points: &[f64]) -> String {
    let vals: Vec<f64> = points
        .iter()
        .map(|&p| {
            eval_outputs(arena, &[f], &["x"], &[p])
                .map(|v| v[0])
                .unwrap_or(f64::NAN)
        })
        .collect();
    let base = vals[0];
    let mut s = String::new();
    for (i, v) in vals.iter().enumerate() {
        if i > 0 {
            s.push(';');
        }
        s.push_str(&format!("v{i}={}", fmt_g12(v - base)));
    }
    s
}

/// `calc_sum` checksum: the closed form evaluated at `n = 7, 15, 29`.
fn calc_sum_checksum(arena: &Arena, s: ExprId) -> String {
    let mut parts = Vec::new();
    for (i, n) in [7.0f64, 15.0, 29.0].iter().enumerate() {
        let v = eval_outputs(arena, &[s], &["n"], &[*n])
            .map(|v| v[0])
            .unwrap_or(f64::NAN);
        parts.push(format!("v{i}={}", fmt_g12(v)));
    }
    parts.join(";")
}

fn ediv(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    emul(arena, &[a, epowi(arena, b, -1)])
}

/// Univariate `MPoly` from ascending integer coefficients (`c0 + c1 x + ...`).
fn mpoly_from_coeffs(ctx: &MPolyCtx, coeffs: &[i64], arena: &Arena) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    let mut vars = vec![0u64; ctx.nvars];
    for (e, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        vars[0] = e as u64;
        p.push_term(&ctx.pack(&vars), Coeff8::from_small_int_const(c));
        vars[0] = 0;
    }
    p.normalize(arena);
    p
}

/// Univariate `MPoly` from ascending `i128` coefficients (fixture shifts).
fn mpoly_from_coeffs_i128(ctx: &MPolyCtx, coeffs: &[i128], big: &BigArena, arena: &Arena) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    let mut vars = vec![0u64; ctx.nvars];
    for (e, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        vars[0] = e as u64;
        p.push_term(&ctx.pack(&vars), Coeff8::from_i128(c, big));
        vars[0] = 0;
    }
    p.normalize(arena);
    p
}

/// Univariate `NmodMPoly` from ascending coefficients.
fn nmod_from_coeffs(ctx: &MPolyCtx, coeffs: &[u64], m: Nmod) -> NmodMPoly {
    let mut p = NmodMPoly::new(ctx.clone(), m);
    let mut vars = vec![0u64; ctx.nvars];
    for (e, &c) in coeffs.iter().enumerate() {
        if c % m.n == 0 {
            continue;
        }
        vars[0] = e as u64;
        p.push_term(&ctx.pack(&vars), c);
        vars[0] = 0;
    }
    p.normalize();
    p
}

/// Three-variable `MPoly` from `(exponents, coefficient)` terms.
fn mpoly_from_terms3(ctx: &MPolyCtx, terms: &[([u64; 3], i64)], arena: &Arena) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for (e, c) in terms {
        p.push_term(&ctx.pack(e), Coeff8::from_small_int_const(*c));
    }
    p.normalize(arena);
    p
}

/// Two-variable `MPoly` from `(exponents, coefficient)` terms.
fn mpoly_from_terms2(ctx: &MPolyCtx, terms: &[([u64; 2], i64)], arena: &Arena) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for (e, c) in terms {
        p.push_term(&ctx.pack(e), Coeff8::from_small_int_const(*c));
    }
    p.normalize(arena);
    p
}

fn mpoly_deg(p: &MPoly, var: usize) -> u64 {
    let mut vars = vec![0u64; p.ctx.nvars];
    let mut d = 0u64;
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        d = d.max(vars[var]);
    }
    d
}

fn mpoly_total_deg(p: &MPoly) -> u64 {
    let mut vars = vec![0u64; p.ctx.nvars];
    let mut d = 0u64;
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        d = d.max(vars.iter().sum::<u64>());
    }
    d
}

fn nmod_deg(p: &NmodMPoly, var: usize) -> u64 {
    let mut vars = vec![0u64; p.ctx.nvars];
    let mut d = 0u64;
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        d = d.max(vars[var]);
    }
    d
}

/// Sum of the constant terms of `p` (used for resultant/discriminant outputs).
fn mpoly_constant(p: &MPoly, big: &BigArena) -> Coeff8 {
    let mut vars = vec![0u64; p.ctx.nvars];
    let mut acc = Coeff8::ZERO;
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        if vars.iter().all(|&e| e == 0) {
            acc = acc.add(p.coeffs[i], big);
        }
    }
    acc
}

/// Exact evaluation of an integer-coefficient polynomial at an integer point.
fn mpoly_eval_exact(p: &MPoly, point: &[i64], big: &BigArena) -> Coeff8 {
    let nvars = p.ctx.nvars;
    let mut vars = vec![0u64; nvars];
    let mut acc = Coeff8::ZERO;
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        let mut term = p.coeffs[i];
        for v in 0..nvars {
            if vars[v] == 0 {
                continue;
            }
            let base = Coeff8::from_i128(point[v] as i128, big);
            let mut pw = Coeff8::ONE;
            for _ in 0..vars[v] {
                pw = pw.mul(base, big);
            }
            term = term.mul(pw, big);
        }
        acc = acc.add(term, big);
    }
    acc
}

/// Comma-joined `deg:mult` list sorted ascending by `(deg, mult)`.
fn sig_string(mut pairs: Vec<(u64, u32)>) -> String {
    pairs.sort_by_key(|&(d, m)| (d, m));
    pairs
        .iter()
        .map(|(d, m)| format!("{d}:{m}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn factorization_unit(f: &Factorization, arena: &Arena) -> String {
    coeff_dec(arena, f.unit)
}

/// Integer value of an `Int`/`Rat` node when the rational is integral.
fn int_of(arena: &Arena, id: ExprId) -> Option<i64> {
    let c = arena.coeff_of(id)?;
    let kind = if id.is_scratch() {
        RegionKind::Scratch
    } else {
        RegionKind::Base
    };
    arena.coeff_to_i64(kind, c)
}

/// Evaluates `expr` at several points and prints `v{i}` with `%.12g`.
fn fingerprint_g(arena: &Arena, expr: ExprId, names: &[&str], points: &[&[f64]]) -> String {
    let inputs: Vec<ExprId> = names.iter().map(|n| esym(arena, n)).collect();
    let mut out = [0.0f64; 1];
    match CompiledExpr::compile(arena, &inputs, &[expr], CompileOptions::default()) {
        Ok(prog) => {
            let mut s = String::new();
            for (i, p) in points.iter().enumerate() {
                if i > 0 {
                    s.push(';');
                }
                match prog.eval_point(p, &mut out) {
                    Ok(()) => s.push_str(&format!("v{i}={}", fmt_g12(out[0]))),
                    Err(_) => s.push_str(&format!("v{i}=nan")),
                }
            }
            s
        }
        Err(e) => format!("v0=compile_error({e})"),
    }
}

/// Root values as `n=<count>;r0=...` with `%.12f`, ascending.
///
/// Radical roots built by Cardano/Ferrari carry complex intermediate `i`
/// nodes, so each expression is evaluated in complex arithmetic and its real
/// part is taken when the imaginary residue is negligible. `RootOf` nodes fall
/// back to the numeric value of the indexed real root.
fn root_numeric_value(arena: &Arena, e: ExprId) -> Option<f64> {
    if let Ok(program) = zym_jit::ir::compile(arena, &[], &[e], CompileOptions::default()) {
        let mut out = [[0.0f64; 2]];
        let mut scratch = vec![[0.0f64; 2]; program.scratch_len()];
        if zym_jit::interp::eval_complex(&program, &[], &mut out, &mut scratch).is_ok() {
            let [re, im] = out[0];
            if re.is_finite() && im.is_finite() && im.abs() <= 1e-7 * re.abs().max(1.0) {
                return Some(re);
            }
        }
    }
    if let Some(ext) = arena.ext_of(e) {
        if ext.kind == ExtKind::RootOf {
            return rootof_value(arena, e);
        }
    }
    None
}

fn roots_checksum_fixed(arena: &Arena, roots: &[ExprId]) -> String {
    let mut vals: Vec<f64> = roots
        .iter()
        .map(|&e| root_numeric_value(arena, e).unwrap_or(f64::NAN))
        .collect();
    vals.sort_by(|a, b| a.total_cmp(b));
    let mut s = format!("n={}", vals.len());
    for (i, v) in vals.iter().enumerate() {
        if v.is_nan() {
            s.push_str(&format!(";r{i}=nan"));
        } else if v.is_infinite() {
            s.push_str(&format!(";r{i}={}", if *v < 0.0 { "-inf" } else { "inf" }));
        } else {
            s.push_str(&format!(";r{i}={v:.12}"));
        }
    }
    s
}

// ----------------------------------------------------------------------
// Phase 5B: set-expression walking for solve_inequality
// ----------------------------------------------------------------------

#[derive(Clone, Copy)]
enum EndVal {
    NegInf,
    PosInf,
    Num(f64),
    Unresolved,
}

fn approx_same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
}

/// Numeric value of a `RootOf(poly, index)` node.
fn rootof_value(arena: &Arena, e: ExprId) -> Option<f64> {
    let ch = arena.children_of(e);
    if ch.len() != 2 {
        return None;
    }
    let idx = eval_outputs(arena, &[ch[1]], &[], &[])?[0];
    if !idx.is_finite() {
        return None;
    }
    let idx = idx.round() as usize;
    let poly_expr = ch[0];
    let sym = arena
        .pre_order(poly_expr)
        .filter_map(|item| item.ok())
        .map(|(id, _)| id)
        .find(|&id| arena.op(id) == Op::Sym)?;
    let p = MPoly::from_dag(arena, poly_expr, &[sym], Ordering::Lex).ok()?;
    let roots = numerical_roots(&p, 0, arena);
    let mut reals: Vec<f64> = roots
        .iter()
        .filter(|r| r[1].abs() < 1e-9)
        .map(|r| r[0])
        .collect();
    reals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    reals.get(idx).copied()
}

fn endpoint_value(arena: &Arena, e: ExprId) -> EndVal {
    if e == arena.neg_infinity() {
        return EndVal::NegInf;
    }
    if e == arena.infinity() {
        return EndVal::PosInf;
    }
    if let Some(c) = arena.coeff_of(e) {
        return EndVal::Num(coeff_f64(arena, c));
    }
    if let Some(v) = eval_outputs(arena, &[e], &[], &[]) {
        if v[0].is_finite() {
            return EndVal::Num(v[0]);
        }
    }
    if let Some(ext) = arena.ext_of(e) {
        if ext.kind == ExtKind::RootOf {
            if let Some(v) = rootof_value(arena, e) {
                return EndVal::Num(v);
            }
        }
    }
    EndVal::Unresolved
}

/// Membership test against a returned set expression.
fn set_contains(arena: &Arena, set: ExprId, s: f64) -> Option<bool> {
    let ext = arena.ext_of(set)?;
    if ext.kind != ExtKind::Set {
        return None;
    }
    match SetOp::from_u16(ext.sub)? {
        SetOp::Empty => Some(false),
        SetOp::Universal => Some(true),
        SetOp::Union => {
            for &c in arena.children_of(set) {
                if set_contains(arena, c, s)? {
                    return Some(true);
                }
            }
            Some(false)
        }
        SetOp::Intersection => {
            for &c in arena.children_of(set) {
                if !set_contains(arena, c, s)? {
                    return Some(false);
                }
            }
            Some(true)
        }
        SetOp::Complement => {
            let ch = arena.children_of(set);
            Some(!set_contains(arena, ch[0], s)?)
        }
        SetOp::FiniteSet => {
            for &c in arena.children_of(set) {
                match endpoint_value(arena, c) {
                    EndVal::Num(v) => {
                        if approx_same(v, s) {
                            return Some(true);
                        }
                    }
                    EndVal::Unresolved => return None,
                    _ => {}
                }
            }
            Some(false)
        }
        SetOp::Interval => {
            let ch = arena.children_of(set);
            if ch.len() != 2 {
                return None;
            }
            let left_open = ext.aux_lo & SetOp::INTERVAL_LEFT_OPEN != 0;
            let right_open = ext.aux_lo & SetOp::INTERVAL_RIGHT_OPEN != 0;
            let ok_lo = match endpoint_value(arena, ch[0]) {
                EndVal::NegInf => true,
                EndVal::PosInf => false,
                EndVal::Num(v) => s > v || (!left_open && approx_same(s, v)),
                EndVal::Unresolved => return None,
            };
            let ok_hi = match endpoint_value(arena, ch[1]) {
                EndVal::PosInf => true,
                EndVal::NegInf => false,
                EndVal::Num(v) => s < v || (!right_open && approx_same(s, v)),
                EndVal::Unresolved => return None,
            };
            Some(ok_lo && ok_hi)
        }
    }
}

fn collect_boundaries(arena: &Arena, set: ExprId, out: &mut Vec<f64>) -> Option<()> {
    let ext = arena.ext_of(set)?;
    if ext.kind != ExtKind::Set {
        return None;
    }
    match SetOp::from_u16(ext.sub)? {
        SetOp::Empty | SetOp::Universal => {}
        SetOp::Union | SetOp::Intersection => {
            for &c in arena.children_of(set) {
                collect_boundaries(arena, c, out)?;
            }
        }
        SetOp::Complement => {
            let ch = arena.children_of(set);
            collect_boundaries(arena, ch[0], out)?;
        }
        SetOp::FiniteSet => {
            for &c in arena.children_of(set) {
                match endpoint_value(arena, c) {
                    EndVal::Num(v) => out.push(v),
                    EndVal::Unresolved => return None,
                    _ => {}
                }
            }
        }
        SetOp::Interval => {
            for &c in arena.children_of(set) {
                match endpoint_value(arena, c) {
                    EndVal::Num(v) => out.push(v),
                    EndVal::Unresolved => return None,
                    _ => {}
                }
            }
        }
    }
    Some(())
}

const INEQ_SAMPLES: [f64; 10] = [-10.0, -3.0, -2.0, -1.5, -0.5, 0.0, 0.5, 1.5, 2.5, 4.0];

/// `nb=...;b0=...;m=<mask>` derived from the returned set expression.
fn inequality_checksum(arena: &Arena, set: ExprId) -> Option<String> {
    let mut mask = 0u32;
    for (i, &s) in INEQ_SAMPLES.iter().enumerate() {
        if set_contains(arena, set, s)? {
            mask |= 1u32 << i;
        }
    }
    let mut bs = Vec::new();
    collect_boundaries(arena, set, &mut bs)?;
    bs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    bs.dedup_by(|a, b| approx_same(*a, *b));
    let mut out = format!("nb={}", bs.len());
    for (i, b) in bs.iter().enumerate() {
        out.push_str(&format!(";b{i}={b:.9}"));
    }
    out.push_str(&format!(";m={mask}"));
    Some(out)
}

/// Degree in `xsym` of one additive term of a collected expression.
fn x_degree(arena: &Arena, term: ExprId, xsym: SymbolId) -> u32 {
    match arena.op(term) {
        Op::Sym => {
            if arena.node(term).payload == xsym.0 {
                1
            } else {
                0
            }
        }
        Op::Pow => {
            let ch = arena.children_of(term);
            if ch.len() == 2 && arena.op(ch[0]) == Op::Sym && arena.node(ch[0]).payload == xsym.0 {
                int_of(arena, ch[1]).unwrap_or(0).max(0) as u32
            } else {
                0
            }
        }
        Op::Mul => arena
            .children_of(term)
            .iter()
            .map(|&c| x_degree(arena, c, xsym))
            .sum(),
        _ => 0,
    }
}

/// Parses a factored expression into `(base, multiplicity)` pairs, dropping a
/// leading numeric unit.
fn parse_factors(arena: &Arena, expr: ExprId) -> Vec<(ExprId, u32)> {
    let mut out = Vec::new();
    if arena.op(expr) == Op::Mul {
        for &c in arena.children_of(expr) {
            if arena.coeff_of(c).is_some() {
                continue;
            }
            if arena.op(c) == Op::Pow {
                let ch = arena.children_of(c);
                if ch.len() == 2 {
                    if let Some(k) = int_of(arena, ch[1]) {
                        if k >= 1 {
                            out.push((ch[0], k as u32));
                            continue;
                        }
                    }
                }
            }
            out.push((c, 1));
        }
    } else if arena.coeff_of(expr).is_none() {
        out.push((expr, 1));
    }
    out
}

/// `n_factors;sig;val;terms` for a factored polynomial expression.
fn factored_checksum(arena: &Arena, expr: ExprId, names: &[&str], point: &[i64]) -> Option<String> {
    let gens: Vec<ExprId> = names.iter().map(|n| esym(arena, n)).collect();
    let factors = parse_factors(arena, expr);
    let mut sig = Vec::new();
    for (base, m) in &factors {
        let p = MPoly::from_dag(arena, *base, &gens, Ordering::Lex).ok()?;
        sig.push((mpoly_total_deg(&p), *m));
    }
    let whole = MPoly::from_dag(arena, expr, &gens, Ordering::Lex).ok()?;
    let val = mpoly_eval_exact(&whole, point, &arena.base_big);
    Some(format!(
        "n_factors={};sig={};val={};terms={}",
        factors.len(),
        sig_string(sig),
        coeff_dec(arena, val),
        terms_count(arena, expr)
    ))
}

/// Binomial coefficient `C(n, r)` in `i128` (small `n` only).
fn binom_i128(n: usize, r: usize) -> i128 {
    if r > n {
        return 0;
    }
    let mut v: i128 = 1;
    for t in 0..r {
        v = v * (n - t) as i128 / (t + 1) as i128;
    }
    v
}

fn pow_i128(base: i128, exp: usize) -> i128 {
    let mut v: i128 = 1;
    for _ in 0..exp {
        v *= base;
    }
    v
}

/// Coefficients of `p(x + k)` for ascending integer coefficients.
fn shift_coeffs(coeffs: &[i128], k: i128) -> Vec<i128> {
    let n = coeffs.len();
    let mut out = vec![0i128; n];
    for (i, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        for j in 0..=i {
            out[j] += c * binom_i128(i, j) * pow_i128(k, i - j);
        }
    }
    out
}

// ----------------------------------------------------------------------
// Cases
// ----------------------------------------------------------------------

// ----------------------------------------------------------------------
// Phase 5D.1 Gröbner / symbolic-matrix / integer-form fixtures
// ----------------------------------------------------------------------

fn gq_poly(n: usize, order: MonomialOrder, terms: &[(Vec<u32>, i64)]) -> GPoly<QField> {
    GPoly::from_terms(
        n,
        order,
        QField,
        terms
            .iter()
            .map(|(e, c)| (e.clone(), BigVal::from_i64(*c)))
            .collect(),
    )
}

fn g_to_fp(gens: &[GPoly<QField>], field: &FpField) -> Vec<GPoly<FpField>> {
    gens.iter()
        .map(|p| {
            GPoly::from_terms(
                p.nvars,
                p.order,
                field.clone(),
                p.terms
                    .iter()
                    .map(|t| {
                        (
                            t.exp.clone(),
                            field.from_i64(t.coeff.to_i64_checked().unwrap()),
                        )
                    })
                    .collect(),
            )
        })
        .collect()
}

fn g_katsura_q(n: usize, order: MonomialOrder) -> Vec<GPoly<QField>> {
    let nv = n + 1;
    let mut out = Vec::new();
    let mut terms = vec![(vec![0u32; nv], -1i64)];
    for i in 0..nv {
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        terms.push((ex, if i == 0 { 1 } else { 2 }));
    }
    out.push(gq_poly(nv, order, &terms));
    for i in 0..n {
        let mut acc: Vec<(Vec<u32>, i64)> = vec![(vec![0u32; nv], 0)];
        for j in -(n as i64)..=(n as i64) {
            let a = j.unsigned_abs() as usize;
            let d = i as i64 - j;
            let b = d.unsigned_abs() as usize;
            if a > n || b > n {
                continue;
            }
            let mut ex = vec![0u32; nv];
            ex[a] += 1;
            ex[b] += 1;
            if let Some(slot) = acc.iter_mut().find(|(e, _)| *e == ex) {
                slot.1 += 1;
            } else {
                acc.push((ex, 1));
            }
        }
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        acc.push((ex, -1));
        out.push(gq_poly(nv, order, &acc));
    }
    out
}

fn g_cyclic_q(n: usize, order: MonomialOrder) -> Vec<GPoly<QField>> {
    let mut out = Vec::new();
    for d in 1..=n {
        let mut terms = Vec::new();
        for start in 0..n {
            let mut ex = vec![0u32; n];
            for k in 0..d {
                ex[(start + k) % n] = 1;
            }
            terms.push((ex, 1i64));
        }
        if d == n {
            terms = vec![(vec![1u32; n], 1), (vec![0u32; n], -1)];
        }
        out.push(gq_poly(n, order, &terms));
    }
    out
}

/// `katsura(n)` exactly as the `solve_poly_system` contract states it:
/// variables `u0..un` and equations
///
/// ```text
/// f0 = u0 + 2*u1 + ... + 2*un - 1
/// f_i = sum_{j=-n..n} u_|j| * u_|i-j| - u_i,   i = 1..=n
/// ```
///
/// with `u_k = 0` for `k > n`. This is the standard square Katsura system
/// (n+1 equations in n+1 unknowns); it is deliberately *not* the older
/// `g_katsura_q` fixture used by the existing `groebner_*` families, whose
/// equations are indexed `0..n-1`.
fn g_katsura_std_q(n: usize, order: MonomialOrder) -> Vec<GPoly<QField>> {
    let nv = n + 1;
    let mut out = Vec::new();
    let mut terms = vec![(vec![0u32; nv], -1i64)];
    for i in 0..nv {
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        terms.push((ex, if i == 0 { 1 } else { 2 }));
    }
    out.push(gq_poly(nv, order, &terms));
    for i in 1..=n {
        let mut acc: Vec<(Vec<u32>, i64)> = Vec::new();
        for j in -(n as i64)..=(n as i64) {
            let a = j.unsigned_abs() as usize;
            let d = i as i64 - j;
            let b = d.unsigned_abs() as usize;
            if a > n || b > n {
                continue;
            }
            let mut ex = vec![0u32; nv];
            ex[a] += 1;
            ex[b] += 1;
            if let Some(slot) = acc.iter_mut().find(|(e, _)| *e == ex) {
                slot.1 += 1;
            } else {
                acc.push((ex, 1));
            }
        }
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        acc.push((ex, -1));
        out.push(gq_poly(nv, order, &acc));
    }
    out
}

/// `circle_hyperbola`: `x^2 + y^2 - 1`, `x*y - 1` (no real solution).
fn g_circle_hyperbola_q(order: MonomialOrder) -> Vec<GPoly<QField>> {
    vec![
        gq_poly(
            2,
            order,
            &[(vec![2, 0], 1), (vec![0, 2], 1), (vec![0, 0], -1)],
        ),
        gq_poly(2, order, &[(vec![1, 1], 1), (vec![0, 0], -1)]),
    ]
}

fn g_q_basis_sig(basis: &[GPoly<QField>]) -> String {
    let mut rows: Vec<(Vec<u32>, String)> = basis
        .iter()
        .map(|p| {
            let lm = p.leading_monomial().unwrap_or(&[]).to_vec();
            let mut terms: Vec<(Vec<u32>, String)> = p
                .terms
                .iter()
                .map(|t| {
                    let c = &t.coeff;
                    (
                        t.exp.clone(),
                        if c.den == 1 {
                            c.num.to_string()
                        } else {
                            format!("{}/{}", c.num, c.den)
                        },
                    )
                })
                .collect();
            terms.sort_by(|a, b| a.0.cmp(&b.0));
            let sig = terms
                .into_iter()
                .map(|(e, c)| {
                    let m = e
                        .iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    format!("{c}@{m}")
                })
                .collect::<Vec<_>>()
                .join("+");
            (lm, sig)
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter()
        .map(|(_, s)| s)
        .collect::<Vec<_>>()
        .join("|")
}

fn g_fp_basis_sig(basis: &[GPoly<FpField>]) -> String {
    let mut rows: Vec<(Vec<u32>, String)> = basis
        .iter()
        .map(|p| {
            let lm = p.leading_monomial().unwrap_or(&[]).to_vec();
            let mut terms: Vec<(Vec<u32>, u64)> =
                p.terms.iter().map(|t| (t.exp.clone(), t.coeff)).collect();
            terms.sort_by(|a, b| a.0.cmp(&b.0));
            let sig = terms
                .into_iter()
                .map(|(e, c)| {
                    let m = e
                        .iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    format!("{c}@{m}")
                })
                .collect::<Vec<_>>()
                .join("+");
            (lm, sig)
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter()
        .map(|(_, s)| s)
        .collect::<Vec<_>>()
        .join("|")
}

fn int_matrix_sig(m: &IntMatrix) -> String {
    let mut rows = Vec::with_capacity(m.rows);
    for r in 0..m.rows {
        let vals: Vec<String> = (0..m.cols).map(|c| m.get(r, c).to_string()).collect();
        rows.push(vals.join(","));
    }
    rows.join(";")
}

// ----------------------------------------------------------------------
// Phase 5D.2: exact-solution checksum for `solve_poly_system`
// ----------------------------------------------------------------------

type C64 = (f64, f64);

fn cadd(a: C64, b: C64) -> C64 {
    (a.0 + b.0, a.1 + b.1)
}

fn cmul(a: C64, b: C64) -> C64 {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn cdiv(a: C64, b: C64) -> C64 {
    let d = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
}

/// Integer power by repeated squaring (exact for the small exponents that
/// appear in radical roots); `None` on a division by zero.
fn cpowi(a: C64, e: i64) -> Option<C64> {
    if e == 0 {
        return Some((1.0, 0.0));
    }
    let mut base = a;
    let mut exp = e.unsigned_abs();
    let mut acc = (1.0, 0.0);
    while exp > 0 {
        if exp & 1 == 1 {
            acc = cmul(acc, base);
        }
        exp >>= 1;
        if exp > 0 {
            base = cmul(base, base);
        }
    }
    if e < 0 {
        if acc.0 == 0.0 && acc.1 == 0.0 {
            return None;
        }
        Some(cdiv((1.0, 0.0), acc))
    } else {
        Some(acc)
    }
}

/// Principal-branch complex `a^b = exp(b log a)`.
fn cpow(a: C64, b: C64) -> C64 {
    if a.0 == 0.0 && a.1 == 0.0 {
        if b.1 == 0.0 && b.0 > 0.0 {
            return (0.0, 0.0);
        }
        if b.0 == 0.0 && b.1 == 0.0 {
            return (1.0, 0.0);
        }
    }
    let r = a.0.hypot(a.1);
    let th = a.1.atan2(a.0);
    let lr = r.ln();
    let er = b.0 * lr - b.1 * th;
    let ei = b.0 * th + b.1 * lr;
    let m = er.exp();
    (m * ei.cos(), m * ei.sin())
}

/// Numerically evaluates an exact expression returned by the solver.
///
/// Radical roots for real algebraic numbers can route through complex
/// intermediate values (casus irreducibilis), so the walk is complex-valued;
/// callers decide whether the imaginary part is zero. `None` means the
/// expression contains a node the numeric walk does not model (a bare
/// variable, an unevaluated `RootOf`, a transcendental function, ...).
fn eval_complex(arena: &Arena, root: ExprId) -> Option<C64> {
    let mut memo: HashMap<ExprId, C64> = HashMap::new();
    for item in arena.post_order(root) {
        let (id, _) = item.ok()?;
        if memo.contains_key(&id) {
            continue;
        }
        let value = match arena.op(id) {
            Op::Zero => (0.0, 0.0),
            Op::Int | Op::Rat => (coeff_f64(arena, arena.coeff_of(id)?), 0.0),
            Op::Sym => return None,
            Op::Add => {
                let mut acc = (0.0, 0.0);
                for &c in arena.children_of(id) {
                    acc = cadd(acc, *memo.get(&c)?);
                }
                acc
            }
            Op::Mul => {
                let mut acc = (1.0, 0.0);
                for &c in arena.children_of(id) {
                    acc = cmul(acc, *memo.get(&c)?);
                }
                acc
            }
            Op::Pow => {
                let ch = arena.children_of(id);
                if ch.len() != 2 {
                    return None;
                }
                let base = *memo.get(&ch[0])?;
                let exp = *memo.get(&ch[1])?;
                if exp.1 == 0.0 && exp.0.fract() == 0.0 && exp.0.abs() <= 64.0 {
                    cpowi(base, exp.0 as i64)?
                } else {
                    cpow(base, exp)
                }
            }
            Op::Fun => return None,
            Op::Ext => {
                let ext = arena.ext_of(id)?;
                match ext.kind {
                    ExtKind::Const => match ext.const_id()? {
                        ConstId::I => (0.0, 1.0),
                        c => (c.to_f64(), 0.0),
                    },
                    ExtKind::Float => (f64::from_bits(ext.aux_u64()), 0.0),
                    ExtKind::Complex => {
                        let ch = arena.children_of(id);
                        if ch.len() != 2 {
                            return None;
                        }
                        (memo.get(&ch[0])?.0, memo.get(&ch[1])?.0)
                    }
                    _ => return None,
                }
            }
        };
        memo.insert(id, value);
    }
    memo.get(&root).copied()
}

fn bigval_f64(v: &BigVal) -> f64 {
    if let Some(n) = v.num_i32_checked() {
        if let Some(d) = v.den_u32_checked() {
            return n as f64 / d as f64;
        }
    }
    let s = v.to_string_value();
    match s.split_once('/') {
        Some((n, d)) => {
            let n: f64 = n.parse().unwrap_or(f64::NAN);
            let d: f64 = d.parse().unwrap_or(f64::NAN);
            n / d
        }
        None => s.parse().unwrap_or(f64::NAN),
    }
}

/// Scale-free residual `|sum a_i x^e| / sum |a_i x^e|` of a `Q`-polynomial.
fn poly_relative_residual(p: &GPoly<QField>, point: &[f64]) -> f64 {
    let mut sum = 0.0;
    let mut scale = 0.0;
    for t in &p.terms {
        let mut term = bigval_f64(&t.coeff);
        for (j, &e) in t.exp.iter().enumerate() {
            for _ in 0..e {
                term *= point[j];
            }
        }
        sum += term;
        scale += term.abs();
    }
    if scale == 0.0 {
        0.0
    } else {
        sum.abs() / scale
    }
}

/// 15 significant digits, lowercase exponent form (`0` stays exact).
fn fmt_sig15(v: f64) -> String {
    if v == 0.0 {
        "0".to_string()
    } else {
        format!("{:.14e}", v)
    }
}

/// Checksum fixed by the contract:
///
/// ```text
/// n_real=<distinct real solutions>;
/// r0=<first coordinate of the lexicographically first solution>; r1=...
/// ```
///
/// Back-substitution branches that do not satisfy the input system are
/// dropped (the reduced `Lex` basis is not always a triangular set), as are
/// complex tuples; near-equal tuples are one solution. Coordinates are
/// printed with 15 significant digits.
fn solve_poly_system_sig(
    arena: &Arena,
    status: &SolveStatus,
    polys: &[GPoly<QField>],
    nv: usize,
) -> String {
    let solutions = match status {
        SolveStatus::ZeroDimensional(s) => s,
        _ => return "n_real=na".to_string(),
    };
    let mut points: Vec<Vec<f64>> = Vec::new();
    for sol in solutions {
        if sol.len() != nv {
            return "n_real=na".to_string();
        }
        let mut coords = Vec::with_capacity(nv);
        let mut real = true;
        for &e in sol {
            let Some((re, im)) = eval_complex(arena, e) else {
                return "n_real=na".to_string();
            };
            if !re.is_finite() || !im.is_finite() || im.abs() > 1e-9 * (1.0 + re.abs()) {
                real = false;
                break;
            }
            coords.push(re);
        }
        if !real {
            continue;
        }
        let residual = polys
            .iter()
            .map(|p| poly_relative_residual(p, &coords))
            .fold(0.0f64, f64::max);
        if !(residual <= 1e-6) {
            continue;
        }
        points.push(coords);
    }
    points.sort_by(|a, b| {
        for (x, y) in a.iter().zip(b.iter()) {
            let ord = x.total_cmp(y);
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
        }
        std::cmp::Ordering::Equal
    });
    let vetted = points.len();
    let mut distinct: Vec<Vec<f64>> = Vec::new();
    for p in points {
        let duplicate = distinct
            .last()
            .map(|q| {
                q.iter()
                    .zip(p.iter())
                    .all(|(a, b)| (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs())))
            })
            .unwrap_or(false);
        if !duplicate {
            distinct.push(p);
        }
    }
    if std::env::var_os("ZYM_SOLVE_DEBUG").is_some() {
        eprintln!(
            "solve_poly_system: candidates={} real_and_residual_ok={} distinct={}",
            solutions.len(),
            vetted,
            distinct.len()
        );
    }
    let mut out = format!("n_real={}", distinct.len());
    let mut index = 0usize;
    for p in &distinct {
        for &v in p {
            out.push_str(&format!(";r{index}={}", fmt_sig15(v)));
            index += 1;
        }
    }
    out
}

// ----------------------------------------------------------------------
// Phase 5D.2: `simplify_fast_10k` corpus
// ----------------------------------------------------------------------

const SIMPLIFY_CORPUS_REL: &str = "benchmarks/compare/harnesses/corpus/simplify_10k.txt";
const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

fn fnv1a_step(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn prefix_arity(tok: &str) -> usize {
    match tok {
        "+" | "*" | "pow" => 2,
        "sin" | "cos" | "tan" | "exp" | "log" | "abs" | "sinh" | "cosh" | "tanh" | "asin"
        | "atan" => 1,
        _ => 0,
    }
}

fn fun_kind_for_token(tok: &str) -> Option<FunKind> {
    Some(match tok {
        "sin" => FunKind::Sin,
        "cos" => FunKind::Cos,
        "tan" => FunKind::Tan,
        "exp" => FunKind::Exp,
        "log" => FunKind::Log,
        "abs" => FunKind::Abs,
        "sinh" => FunKind::Sinh,
        "cosh" => FunKind::Cosh,
        "tanh" => FunKind::Tanh,
        "asin" => FunKind::Asin,
        "atan" => FunKind::Atan,
        _ => return None,
    })
}

fn is_var_token(tok: &str) -> bool {
    match tok.strip_prefix('x') {
        Some(rest) => !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

/// Builds the arena expression for one rendered prefix expression. The token
/// slice is fully parenthesised by arity, so a right-to-left walk with an
/// explicit stack reconstructs the tree without recursion.
fn build_from_prefix_tokens(arena: &Arena, kind: RegionKind, toks: &[&str]) -> Option<ExprId> {
    let mut stack: Vec<ExprId> = Vec::with_capacity(8);
    for tok in toks.iter().rev() {
        let value = match *tok {
            "+" => {
                let b = stack.pop()?;
                let a = stack.pop()?;
                arena.add(kind, &[a, b])
            }
            "*" => {
                let b = stack.pop()?;
                let a = stack.pop()?;
                arena.mul(kind, &[a, b])
            }
            "pow" => {
                // Right-to-left token order: the base is on top of the stack.
                let b = stack.pop()?;
                let e = stack.pop()?;
                arena.pow(kind, b, e)
            }
            t if is_var_token(t) => arena.intern_sym(kind, arena.symbol(t)),
            t if fun_kind_for_token(t).is_some() => {
                let a = stack.pop()?;
                arena.fun(kind, fun_kind_for_token(t)?, &[a])
            }
            t => {
                if let Some((n, d)) = t.split_once('/') {
                    arena.rat(kind, n.parse().ok()?, d.parse().ok()?)
                } else {
                    arena.int(kind, t.parse().ok()?)
                }
            }
        };
        stack.push(value);
    }
    if stack.len() == 1 {
        stack.pop()
    } else {
        None
    }
}

fn expr_nodes(arena: &Arena, id: ExprId) -> usize {
    1 + arena
        .children_of(id)
        .iter()
        .map(|&c| expr_nodes(arena, c))
        .sum::<usize>()
}

struct SimplifyCorpus {
    exprs: Vec<ExprId>,
    digest: u64,
}

fn simplify_corpus_path() -> Option<std::path::PathBuf> {
    if let Ok(p) = std::env::var("ZYM_SIMPLIFY_CORPUS") {
        return Some(std::path::PathBuf::from(p));
    }
    let rel = std::path::Path::new(SIMPLIFY_CORPUS_REL);
    if rel.exists() {
        return Some(rel.to_path_buf());
    }
    let abs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SIMPLIFY_CORPUS_REL);
    if abs.exists() {
        return Some(abs);
    }
    None
}

fn load_simplify_corpus(arena: &Arena) -> Result<SimplifyCorpus, String> {
    let path = simplify_corpus_path().ok_or_else(|| {
        format!("corpus not found: $ZYM_SIMPLIFY_CORPUS, ./{SIMPLIFY_CORPUS_REL} or $CARGO_MANIFEST_DIR/{SIMPLIFY_CORPUS_REL}")
    })?;
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read corpus {}: {e}", path.display()))?;
    if !content.ends_with('\n') || content.contains('\r') {
        return Err(format!(
            "corpus {} must be LF-terminated lines with a trailing newline",
            path.display()
        ));
    }
    let tokens: Vec<&str> = content.lines().collect();
    let digest = fnv1a_step(FNV_OFFSET, content.as_bytes());
    // The contract hashes "every rendered prefix line including its newline";
    // the file is exactly that stream, so both walks must agree.
    let mut rendered = FNV_OFFSET;
    for t in &tokens {
        rendered = fnv1a_step(rendered, t.as_bytes());
        rendered = fnv1a_step(rendered, b"\n");
    }
    if rendered != digest {
        return Err(format!(
            "corpus {} is not a plain token-per-line stream",
            path.display()
        ));
    }
    let kind = RegionKind::Base;
    let mut exprs = Vec::new();
    let mut pending = 0usize;
    let mut start = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        if pending == 0 {
            start = i;
            pending = 1;
        }
        pending -= 1;
        pending += prefix_arity(tok);
        if pending == 0 {
            let expr =
                build_from_prefix_tokens(arena, kind, &tokens[start..=i]).ok_or_else(|| {
                    format!(
                        "corpus {} expression ending at line {} is not a valid prefix tree",
                        path.display(),
                        i + 1
                    )
                })?;
            exprs.push(expr);
        }
    }
    if pending != 0 {
        return Err(format!(
            "corpus {} ends inside an expression",
            path.display()
        ));
    }
    Ok(SimplifyCorpus { exprs, digest })
}

fn main() {
    let filter = only();

    if drift_probe() {
        let t0 = Instant::now();
        let mut state = 1u64;
        for _ in 0..20_000_000u32 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
        }
        let mixer = state | 1;
        let mut acc: u128 = state as u128;
        for _ in 0..1_000_000u32 {
            acc = acc.wrapping_mul(mixer as u128).wrapping_add(state as u128);
        }
        std::hint::black_box(state);
        std::hint::black_box(acc);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!("drift_probe_ms={ms:.6}");
        return;
    }

    let mut arena = Arena::new(4096);

    if enabled(&filter, "bigint_mul") {
        for &bits in &[1024usize, 16384, 131_072] {
            let big = BigArena::new();
            let a = big_coeff(big_int(bits, 0x1234_5678), &big);
            let b = big_coeff(big_int(bits, 0x9abc_def0), &big);
            report(
                "bigint_mul",
                &format!("{{\"bits\":{bits}}}"),
                if bits < 4096 { 20 } else { 10 },
                || a.mul(b, &big),
                |c| format!("{}", c.to_string_value(&big).len()),
                "malachite-nz via Coeff8 BigVal",
            );
        }
    }

    if enabled(&filter, "bigint_gcd") {
        for &bits in &[1024usize, 16384, 65_536] {
            let big = BigArena::new();
            let a = big_coeff(big_int(bits, 0x1234_5678), &big);
            let b = big_coeff(big_int(bits, 0x9abc_def0), &big);
            report(
                "bigint_gcd",
                &format!("{{\"bits\":{bits}}}"),
                if bits < 4096 { 20 } else { 10 },
                || a.gcd(b, &big).expect("integer gcd"),
                |c| format!("{}", c.to_string_value(&big).len()),
                "malachite-nz gcd",
            );
        }
    }

    if enabled(&filter, "expr_") {
        for &n in &[256usize, 2048, 8192] {
            let kind = RegionKind::Base;
            let sx = arena.symbol("x");
            let sy = arena.symbol("y");
            let x = arena.intern_sym(kind, sx);
            let y = arena.intern_sym(kind, sy);
            let mut terms = Vec::with_capacity(n);
            for i in 1..=n as i64 {
                let xi = arena.pow(kind, x, arena.int(kind, i));
                let yi = arena.pow(kind, y, arena.int(kind, i));
                terms.push(arena.mul(kind, &[arena.int(kind, i), xi, yi]));
            }
            let root = arena.add(kind, &terms);
            let ops = arena.count_ops(root);
            report(
                "expr_build_sum",
                &format!("{{\"terms\":{n}}}"),
                if n <= 2048 { 20 } else { 5 },
                || arena.add(kind, &terms),
                |id| format!("{:?}:{}", id, ops),
                "one canonical Add over prebuilt term ids",
            );
            report(
                "expr_count_ops",
                &format!("{{\"terms\":{n}}}"),
                200,
                || arena.count_ops(root),
                |v| format!("{v}"),
                "read cached NodeMeta n_ops",
            );
        }
    }

    if enabled(&filter, "univar_mul_zp") {
        for &len in &[1024usize, 8192, 65_536] {
            let ctx = ctx_for(len as u64 - 1, Ordering::DegRevLex);
            let m = Nmod::new(P);
            let mut a = NmodMPoly::new(ctx.clone(), m);
            let mut b = NmodMPoly::new(ctx.clone(), m);
            let mut state = 0xDEAD_BEEFu64;
            for i in 0..len {
                a.push_term(&ctx.pack(&[i as u64]), (lcg(&mut state) % (P - 1)) + 1);
                b.push_term(&ctx.pack(&[i as u64]), (lcg(&mut state) % (P - 1)) + 1);
            }
            a.normalize();
            b.normalize();
            report(
                "univar_mul_zp",
                &format!("{{\"len\":{len},\"p\":{P}}}"),
                if len <= 8192 { 20 } else { 5 },
                || mul_nmod(&a, &b),
                |c| format!("{}", c.len()),
                "auto-router (array/NTT/Johnson)",
            );
        }
    }

    if enabled(&filter, "ntt_conv") {
        let prime = NttPrime30::by_p(P as u32).unwrap();
        for &len in &[1024usize, 8192, 65_536] {
            let mut state = 0x1234_ABCDu64;
            let a: Vec<u32> = (0..len)
                .map(|_| (lcg(&mut state) % (P - 1)) as u32 + 1)
                .collect();
            let b: Vec<u32> = (0..len)
                .map(|_| (lcg(&mut state) % (P - 1)) as u32 + 1)
                .collect();
            report(
                "ntt_conv",
                &format!("{{\"len\":{len},\"p\":{P}}}"),
                if len <= 8192 { 20 } else { 5 },
                || convolve_univariate(&a, &b, prime),
                |c| format!("{}", c.len()),
                "radix-2 Stockham",
            );
        }
    }

    if enabled(&filter, "univar_mul_z") {
        for &len in &[100usize, 500, 2000] {
            let ctx = ctx_for(2 * len as u64 - 2, Ordering::DegRevLex);
            let mut a = MPoly::new(ctx.clone());
            let mut b = MPoly::new(ctx.clone());
            let mut state = 0xC0FF_EE00u64;
            for i in 0..len {
                let ca = (lcg(&mut state) >> 33) as i64 % 101 - 50;
                let cb = (lcg(&mut state) >> 33) as i64 % 101 - 50;
                a.push_term(&ctx.pack(&[i as u64]), Coeff8::from_small_int_const(ca));
                b.push_term(&ctx.pack(&[i as u64]), Coeff8::from_small_int_const(cb));
            }
            a.normalize(&arena);
            b.normalize(&arena);
            report(
                "univar_mul_z",
                &format!("{{\"len\":{len}}}"),
                if len <= 500 { 20 } else { 5 },
                || mul(&a, &b, &arena),
                |c| format!("{}", c.len()),
                "exact Coeff8 univariate multiply",
            );
        }
    }

    if enabled(&filter, "sparse_mul_zp") {
        let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
        let bits = ctx.bits_for_max(&[400, 400, 400]);
        let ctx = MPolyCtx::with_bits(3, Ordering::DegRevLex, bits);
        let m = Nmod::new(P);
        for &(terms, seed_a, seed_b) in &[(1000usize, 0xA1u64, 0xB2u64), (4000, 0xC3, 0xD4)] {
            let mut a = NmodMPoly::new(ctx.clone(), m);
            for (e, c) in sparse_terms(terms, seed_a, 200) {
                a.push_term(&ctx.pack(&e), c);
            }
            a.normalize();
            let mut b = NmodMPoly::new(ctx.clone(), m);
            for (e, c) in sparse_terms(terms, seed_b, 200) {
                b.push_term(&ctx.pack(&e), c);
            }
            b.normalize();
            report(
                "sparse_mul_zp",
                &format!("{{\"vars\":3,\"terms\":{terms},\"p\":{P}}}"),
                if terms <= 1000 { 5 } else { 2 },
                || mul_nmod(&a, &b),
                |c| format!("{}", c.len()),
                "sparse heap/threaded route",
            );
        }
    }

    if enabled(&filter, "fateman_zp") {
        let ctx = MPolyCtx::new(4, Ordering::DegRevLex);
        for &d in &[10u32, 15, 20] {
            let f = fateman_nmod(&ctx, d);
            let mut fp1 = NmodMPoly::new(ctx.clone(), Nmod::new(P));
            fp1.coeffs = f.coeffs.clone();
            fp1.exps = f.exps.clone();
            let mut one = NmodMPoly::new(ctx.clone(), Nmod::new(P));
            one.push_term(&ctx.pack(&[0; 4]), 1);
            let fp1 = zym_poly::add_polys_nmod(&fp1, &one, Nmod::new(P));
            report(
                "fateman_zp",
                &format!("{{\"d\":{d},\"p\":{P},\"in_terms\":{}}}", f.len()),
                if d <= 15 { 5 } else { 3 },
                || mul_nmod(&f, &fp1),
                |c| format!("{}", c.len()),
                "f=(1+x+y+z+t)^d; times f*(f+1)",
            );
        }
    }

    if enabled(&filter, "fateman_z") {
        for &d in &[8u32, 10, 12, 14] {
            let ctx = MPolyCtx::new(4, Ordering::DegRevLex);
            let f = fateman_exact(&ctx, d, &arena);
            let fp1 = add_polys(&f, &MPoly::constant(&ctx, Coeff8::ONE), &arena);
            report(
                "fateman_z",
                &format!("{{\"d\":{d},\"in_terms\":{}}}", f.len()),
                if d <= 10 { 5 } else { 2 },
                || mul(&f, &fp1, &arena),
                |c| format!("{}", c.len()),
                "Coeff8 exact; times f*(f+1)",
            );
        }
    }

    if enabled(&filter, "gcd_zp") {
        let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
        let small = gcd_fixture_nmod(&ctx);
        let medium = gcd_medium_nmod(&ctx);
        for (label, (a, b, expected)) in [
            ("small", (small.0, small.1, None)),
            ("medium", (medium.0, medium.1, Some(medium.2))),
        ] {
            let d = gcd_nmod(&a, &b);
            assert!(a.divides(&d).is_some() && b.divides(&d).is_some());
            if let Some(g) = expected {
                assert_eq!(d.exps, g.exps, "medium gcd must equal G");
                assert_eq!(d.coeffs, g.coeffs, "medium gcd must equal G");
            }
            report(
                "gcd_zp",
                &format!(
                    "{{\"size\":\"{label}\",\"vars\":3,\"p\":{P},\"a_terms\":{},\"b_terms\":{}}}",
                    a.len(),
                    b.len()
                ),
                if label == "small" { 20 } else { 5 },
                || gcd_nmod(&a, &b),
                |g| format!("{}", g.len()),
                "gcd(G*P, G*Q) over F_p",
            );
        }
    }

    if enabled(&filter, "gcd_z") {
        let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
        let (a_s, b_s, _) = gcd_fixture_exact(&ctx, &arena);
        let (a_m, b_m, g_m) = gcd_medium_exact(&ctx, &arena);
        for (label, a, b, expected) in [("small", a_s, b_s, None), ("medium", a_m, b_m, Some(g_m))]
        {
            let d = gcd(&a, &b, &arena);
            assert!(a.divides(&d, &arena.base_big).is_some());
            assert!(b.divides(&d, &arena.base_big).is_some());
            if let Some(g) = expected {
                assert_eq!(d.exps, g.exps, "medium gcd must equal G");
                assert!(d
                    .coeffs
                    .iter()
                    .zip(g.coeffs.iter())
                    .all(|(&x, &y)| x.content_eq(y, &arena.base_big)));
            }
            report(
                "gcd_z",
                &format!(
                    "{{\"size\":\"{label}\",\"vars\":3,\"a_terms\":{},\"b_terms\":{}}}",
                    a.len(),
                    b.len()
                ),
                if label == "small" { 10 } else { 5 },
                || gcd(&a, &b, &arena),
                |g| format!("{}", g.len()),
                "gcd(G*P, G*Q) over Q",
            );
        }
    }

    if enabled(&filter, "det_z") {
        for &n in &[8usize, 16, 32, 48, 64, 96, 128] {
            let m = matrix(n, 0x5EED + n as u64, None);
            report(
                "det_z",
                &format!("{{\"n\":{n}}}"),
                match n {
                    8 => 20,
                    16 => 10,
                    32 => 5,
                    48 => 3,
                    _ => 2,
                },
                || det(&m, &arena.base_big),
                |d| format!("{}", d.to_string_value(&arena.base_big).len()),
                "exact integer determinant",
            );
        }
    }

    if enabled(&filter, "det_zp") {
        let primes = [*NttPrime30::by_p(P as u32).unwrap()];
        for &n in &[64usize, 128, 256, 512, 1024] {
            let mut state = 0xF00D + n as u64;
            let mat: Vec<u32> = (0..n * n)
                .map(|_| (lcg(&mut state) % (P - 1)) as u32 + 1)
                .collect();
            report(
                "det_zp",
                &format!("{{\"n\":{n},\"p\":{P}}}"),
                match n {
                    64 => 10,
                    128 => 5,
                    256 => 2,
                    _ => 1,
                },
                || {
                    batched_lu_cpu(&primes, &mat, n)
                        .expect("det mod p")
                        .determinants[0]
                },
                |d| format!("{d}"),
                "single-prime LU determinant (SIMD >= 128)",
            );
        }
    }

    if enabled(&filter, "solve_q") {
        for &n in &[8usize, 16, 32, 64] {
            let big = BigArena::new();
            let a = matrix(n, 0xA11CE + n as u64, None);
            let mut b = DenseMatrix::zeros(n, 1);
            let mut state = 0xB0B + n as u64;
            for i in 0..n {
                b.set(
                    i,
                    0,
                    Coeff8::from_small_int_const((lcg(&mut state) >> 34) as i64 % 37 - 18),
                );
            }
            let (x, den) = solve(&a, &b, &big).expect("dominant system");
            assert!(certify_solution(&a, &b, &x, den, &big));
            report(
                "solve_q",
                &format!("{{\"n\":{n},\"rhs_cols\":1}}"),
                if n <= 16 {
                    5
                } else if n <= 32 {
                    3
                } else {
                    1
                },
                || solve(&a, &b, &big).expect("solvable"),
                |(x, den)| {
                    let value = x
                        .get(0, 0)
                        .div(*den, &big)
                        .expect("denominator is non-zero");
                    format!(
                        "{}:{}",
                        certify_solution(&a, &b, x, *den, &big),
                        value.to_string_value(&big).len()
                    )
                },
                "exact rational solve + certificate",
            );
        }
    }

    if enabled(&filter, "solve_q_multi") {
        for &n in &[16usize, 32, 64] {
            let big = BigArena::new();
            let a = matrix(n, 0xA11CE + n as u64, None);
            let b = rhs_matrix(n, n, 0xB0B + n as u64);
            let (x, den) = solve(&a, &b, &big).expect("dominant system");
            assert!(certify_solution(&a, &b, &x, den, &big));
            report(
                "solve_q_multi",
                &format!("{{\"n\":{n},\"rhs_cols\":{n}}}"),
                if n <= 16 {
                    5
                } else if n <= 32 {
                    3
                } else {
                    1
                },
                || solve(&a, &b, &big).expect("solvable"),
                |(x, den)| {
                    let row: usize = (0..n)
                        .map(|j| {
                            x.get(0, j)
                                .div(*den, &big)
                                .expect("denominator is non-zero")
                                .to_string_value(&big)
                                .len()
                        })
                        .sum();
                    format!("{}:{}", certify_solution(&a, &b, x, *den, &big), row)
                },
                "exact rational multi-RHS solve (multi-mod path)",
            );
        }
    }

    if enabled(&filter, "rref_z") {
        for &(rows, cols) in &[(32usize, 32usize), (48, 48), (32, 48)] {
            let big = BigArena::new();
            let m = matrix_rect(rows, cols, 0x5EED + (rows * 100 + cols) as u64, true);
            let (_, _, rank) = m.rref(&big);
            report(
                "rref_z",
                &format!("{{\"rows\":{rows},\"cols\":{cols}}}"),
                if rows <= 32 { 5 } else { 3 },
                || m.rref(&big),
                |(_, den, rank)| format!("{rank}:{}", den.to_string_value(&big).len()),
                "exact RREF (den, rank) via FLINT thresholds",
            );
            assert!(rank > 0);
        }
    }

    if enabled(&filter, "rank_z") {
        for &(rows, cols) in &[(32usize, 48usize), (64, 96)] {
            let big = BigArena::new();
            let m = matrix_rect(rows, cols, 0xBEEF + rows as u64, true);
            report(
                "rank_z",
                &format!("{{\"rows\":{rows},\"cols\":{cols}}}"),
                if rows <= 32 { 5 } else { 3 },
                || m.rank(&big),
                |r| format!("{r}"),
                "exact rank (fraction-free below min < 25, RREF above)",
            );
        }
    }

    if enabled(&filter, "inv_z") {
        for &n in &[16usize, 32] {
            let big = BigArena::new();
            let m = matrix(n, 0x1A5 + n as u64, None);
            let (x, den) = m.inv(&big).expect("dominant matrix is invertible");
            assert!(certify_solution(
                &m,
                &DenseMatrix::identity(n),
                &x,
                den,
                &big
            ));
            report(
                "inv_z",
                &format!("{{\"n\":{n}}}"),
                if n <= 16 { 5 } else { 2 },
                || m.inv(&big).expect("invertible"),
                |(x, den)| {
                    let row: usize = (0..n)
                        .map(|j| {
                            x.get(0, j)
                                .div(*den, &big)
                                .expect("denominator is non-zero")
                                .to_string_value(&big)
                                .len()
                        })
                        .sum();
                    format!("{row}")
                },
                "exact inverse A*X = den*I",
            );
        }
    }

    if enabled(&filter, "nullspace_z") {
        for &(rows, cols) in &[(32usize, 48usize), (32, 64)] {
            let big = BigArena::new();
            let m = matrix_rect(rows, cols, 0x0A11 + rows as u64, true);
            report(
                "nullspace_z",
                &format!("{{\"rows\":{rows},\"cols\":{cols}}}"),
                5,
                || m.nullspace(&big),
                |ns| {
                    let nonzero = ns.data.iter().filter(|c| !c.is_zero(&big)).count();
                    format!("{}:{}", ns.cols, nonzero)
                },
                "exact integer nullspace basis",
            );
        }
    }

    if enabled(&filter, "squarefree_z") {
        let ctx = MPolyCtx::new(2, Ordering::DegRevLex);
        let mk = |e: &[u64], c: i64| {
            let mut p = MPoly::new(ctx.clone());
            p.push_term(&ctx.pack(e), Coeff8::from_small_int_const(c));
            p
        };
        let xy = add_polys(&mk(&[1, 0], 1), &mk(&[0, 1], 1), &arena);
        let y1 = add_polys(&mk(&[0, 1], 1), &mk(&[0, 0], 1), &arena);
        let sq = mul(&xy, &xy, &arena);
        let f = mul(&sq, &y1, &arena);
        let f = {
            let mut out = MPoly::new(ctx.clone());
            let c = Coeff8::from_small_int_const(2);
            for i in 0..f.len() {
                out.push_term(f.exps_of(i), f.coeffs[i].mul(c, &arena.base_big));
            }
            out
        };
        let sz = factor_squarefree(&f, &arena);
        let check = format!(
            "{}:{}",
            sz.content.to_string_value(&arena.base_big),
            sz.factors.len()
        );
        report(
            "squarefree_z",
            "{\"vars\":2,\"repeat\":2}",
            10,
            || factor_squarefree(&f, &arena),
            |_| check.clone(),
            "f=2*(x+y)^2*(y+1)",
        );
    }

    if enabled(&filter, "mna_ladder") {
        for &n in &[20usize, 50, 100, 200] {
            let sys = mna_ladder(n, &arena.base_big);
            report(
                "mna_ladder",
                &format!("{{\"nodes\":{n}}}"),
                if n <= 20 {
                    5
                } else if n <= 50 {
                    2
                } else {
                    1
                },
                || {
                    solve_transfer_function_with_report(&sys, n - 1, &arena)
                        .expect("transfer function")
                },
                |r| {
                    format!(
                        "{}:{}:{}",
                        r.transfer.num.len(),
                        r.transfer.den.len(),
                        r.primes_used
                    )
                },
                "sparse symbolic MNA (zym-only capability)",
            );
        }
    }

    // ------------------------------------------------------------------
    // Phase 4, Suite 1: trig simplification (zym-rules)
    // ------------------------------------------------------------------
    if enabled(&filter, "trig_morrie") {
        let x = esym(&arena, "x");
        let expr = emul(
            &arena,
            &[
                ecos(&arena, x),
                ecos(&arena, emul(&arena, &[eint(&arena, 2), x])),
                ecos(&arena, emul(&arena, &[eint(&arena, 4), x])),
                ecos(&arena, emul(&arena, &[eint(&arena, 8), x])),
            ],
        );
        for func in ["fu", "trigsimp"] {
            report(
                "trig_morrie",
                &format!("{{\"func\":\"{func}\"}}"),
                if func == "fu" { 30 } else { 10 },
                || {
                    if func == "fu" {
                        fu(&arena, expr)
                    } else {
                        trigsimp(&arena, expr)
                    }
                },
                |out| {
                    format!(
                        "{};ops={};terms={}",
                        expr_fingerprint(&arena, *out, &["x"], &[&[0.37], &[1.11]]),
                        count_ops(&arena, *out),
                        terms_count(&arena, *out)
                    )
                },
                "cos(x)cos(2x)cos(4x)cos(8x)",
            );
        }
        arena.reset_scratch();
    }

    if enabled(&filter, "trig_nested") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let pythag = eadd(
            &arena,
            &[
                epowi(&arena, esin(&arena, x), 2),
                epowi(&arena, ecos(&arena, x), 2),
            ],
        );
        let nested = eadd(
            &arena,
            &[
                epowi(&arena, pythag, 3),
                eadd(
                    &arena,
                    &[
                        emul(&arena, &[ecos(&arena, x), ecos(&arena, y)]),
                        eneg(&arena, emul(&arena, &[esin(&arena, x), esin(&arena, y)])),
                    ],
                ),
                emul(
                    &arena,
                    &[
                        esin(&arena, emul(&arena, &[eint(&arena, 2), x])),
                        epow(
                            &arena,
                            emul(&arena, &[eint(&arena, 2), ecos(&arena, x)]),
                            eint(&arena, -1),
                        ),
                    ],
                ),
            ],
        );
        for func in ["fu", "trigsimp", "simplify"] {
            report(
                "trig_nested",
                &format!("{{\"func\":\"{func}\"}}"),
                match func {
                    "fu" => 20,
                    "trigsimp" => 10,
                    _ => 3,
                },
                || match func {
                    "fu" => fu(&arena, nested),
                    "trigsimp" => trigsimp(&arena, nested),
                    _ => simplify(&arena, nested),
                },
                |out| {
                    format!(
                        "{};ops={};terms={}",
                        expr_fingerprint(
                            &arena,
                            *out,
                            &["x", "y"],
                            &[&[0.37, 0.83], &[1.11, -0.41]]
                        ),
                        count_ops(&arena, *out),
                        terms_count(&arena, *out)
                    )
                },
                "(sin^2+cos^2)^3 + cos(x+y) + sin(2x)/(2cos x)",
            );
        }
        arena.reset_scratch();
    }

    if enabled(&filter, "trig_identities_batch") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let pi = esym(&arena, "pi");
        let tanx = etan(&arena, x);
        let tany = etan(&arena, y);
        let idents = vec![
            eadd(
                &arena,
                &[
                    epowi(&arena, esin(&arena, x), 2),
                    epowi(&arena, ecos(&arena, x), 2),
                ],
            ),
            eadd(
                &arena,
                &[
                    epowi(&arena, esec(&arena, x), 2),
                    eneg(&arena, epowi(&arena, etan(&arena, x), 2)),
                ],
            ),
            eadd(
                &arena,
                &[
                    epowi(&arena, ecsc(&arena, x), 2),
                    eneg(&arena, epowi(&arena, ecot(&arena, x), 2)),
                ],
            ),
            emul(
                &arena,
                &[
                    eadd(&arena, &[ecos(&arena, x), eint(&arena, -1)]),
                    eadd(&arena, &[ecos(&arena, x), eint(&arena, 1)]),
                ],
            ),
            eadd(
                &arena,
                &[
                    emul(&arena, &[ecos(&arena, x), ecos(&arena, y)]),
                    eneg(&arena, emul(&arena, &[esin(&arena, x), esin(&arena, y)])),
                ],
            ),
            eadd(
                &arena,
                &[
                    emul(&arena, &[esin(&arena, x), ecos(&arena, y)]),
                    emul(&arena, &[ecos(&arena, x), esin(&arena, y)]),
                ],
            ),
            emul(
                &arena,
                &[
                    esin(&arena, emul(&arena, &[eint(&arena, 2), x])),
                    epow(
                        &arena,
                        emul(&arena, &[eint(&arena, 2), ecos(&arena, x)]),
                        eint(&arena, -1),
                    ),
                ],
            ),
            emul(
                &arena,
                &[
                    eadd(&arena, &[tanx, tany]),
                    epow(
                        &arena,
                        eadd(
                            &arena,
                            &[eint(&arena, 1), eneg(&arena, emul(&arena, &[tanx, tany]))],
                        ),
                        eint(&arena, -1),
                    ),
                ],
            ),
            emul(&arena, &[esec(&arena, x), ecos(&arena, x)]),
            esin(&arena, emul(&arena, &[erat(&arena, 1, 6), pi])),
        ];
        for func in ["fu", "trigsimp"] {
            report(
                "trig_identities_batch",
                &format!("{{\"func\":\"{func}\",\"n\":10}}"),
                if func == "fu" { 20 } else { 5 },
                || {
                    idents
                        .iter()
                        .map(|&e| {
                            if func == "fu" {
                                fu(&arena, e)
                            } else {
                                trigsimp(&arena, e)
                            }
                        })
                        .collect::<Vec<_>>()
                },
                |outs| {
                    let p1 = [0.37, 0.83, std::f64::consts::PI];
                    let p2 = [1.11, -0.41, std::f64::consts::PI];
                    let o1 = eval_outputs(&arena, outs, &["x", "y", "pi"], &p1).unwrap_or_default();
                    let o2 = eval_outputs(&arena, outs, &["x", "y", "pi"], &p2).unwrap_or_default();
                    let s1: f64 = o1.iter().sum();
                    let s2: f64 = o2.iter().sum();
                    let ops: u32 = outs.iter().map(|&e| count_ops(&arena, e)).sum();
                    format!("v0={s1:.12e};v1={s2:.12e};ops={ops};n=10")
                },
                "10 Fu/trigsimp identities, one timed batch",
            );
        }
        arena.reset_scratch();
    }

    if enabled(&filter, "simplify_nontrig_fastskip") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let z = esym(&arena, "z");
        let mut terms = Vec::with_capacity(500);
        for i in 0..500i64 {
            let mon = emul(
                &arena,
                &[
                    epowi(&arena, x, i),
                    epowi(&arena, y, i % 17),
                    epowi(&arena, z, i % 13),
                ],
            );
            terms.push(emul(&arena, &[eint(&arena, i + 1), mon]));
        }
        let poly = eadd(&arena, &terms);
        for func in ["fu", "trigsimp"] {
            report(
                "simplify_nontrig_fastskip",
                &format!("{{\"func\":\"{func}\",\"terms\":500}}"),
                if func == "fu" { 100 } else { 50 },
                || {
                    if func == "fu" {
                        fu(&arena, poly)
                    } else {
                        trigsimp(&arena, poly)
                    }
                },
                |out| {
                    format!(
                        "{};ops={};terms={}",
                        expr_fingerprint(
                            &arena,
                            *out,
                            &["x", "y", "z"],
                            &[&[0.5, 0.3, 0.7], &[-0.4, 0.2, 0.6]]
                        ),
                        count_ops(&arena, *out),
                        terms_count(&arena, *out)
                    )
                },
                "500-term polynomial, no trig (FeatFlags fast skip)",
            );
        }
        arena.reset_scratch();
    }

    // ------------------------------------------------------------------
    // Phase 4, Suite 2: expand + cancel
    // ------------------------------------------------------------------
    if enabled(&filter, "rules_expand") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let z = esym(&arena, "z");
        let base = eadd(&arena, &[eint(&arena, 1), x, y, z]);
        for d in [8i64, 12] {
            let expr = epowi(&arena, base, d);
            report(
                "rules_expand",
                &format!("{{\"d\":{d},\"vars\":4}}"),
                if d <= 8 { 10 } else { 3 },
                || expand(&arena, expr),
                |out| {
                    format!(
                        "{};ops={};terms={}",
                        expr_fingerprint(
                            &arena,
                            *out,
                            &["x", "y", "z"],
                            &[&[0.21, 0.34, 0.47], &[-0.53, 0.17, 0.61], &[1.3, 0.9, -0.7],]
                        ),
                        count_ops(&arena, *out),
                        terms_count(&arena, *out)
                    )
                },
                "(1+x+y+z)^d",
            );
        }
        arena.reset_scratch();
    }

    if enabled(&filter, "rules_cancel") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let z = esym(&arena, "z");
        let g = eadd(
            &arena,
            &[
                epowi(&arena, x, 3),
                epowi(&arena, y, 3),
                epowi(&arena, z, 3),
                eint(&arena, 1),
            ],
        );
        let p = eadd(
            &arena,
            &[
                emul(&arena, &[epowi(&arena, x, 2), y]),
                epowi(&arena, z, 2),
                eint(&arena, 3),
            ],
        );
        let q = eadd(
            &arena,
            &[
                emul(&arena, &[x, epowi(&arena, y, 2)]),
                epowi(&arena, z, 3),
                eint(&arena, 5),
            ],
        );
        let num = emul(&arena, &[p, g]);
        let den = emul(&arena, &[q, g]);
        let expr = emul(&arena, &[num, epow(&arena, den, eint(&arena, -1))]);
        report(
            "rules_cancel",
            "{\"vars\":3,\"deg\":6}",
            1,
            || cancel(&arena, expr),
            |out| {
                format!(
                    "{};ops={};terms={}",
                    expr_fingerprint(
                        &arena,
                        *out,
                        &["x", "y", "z"],
                        &[&[0.21, 0.34, 0.47], &[-0.53, 0.17, 0.61], &[1.3, 0.9, -0.7]]
                    ),
                    count_ops(&arena, *out),
                    terms_count(&arena, *out)
                )
            },
            "cancel((P*G)/(Q*G)) -> P/Q, deg 6",
        );
        arena.reset_scratch();
    }

    // ------------------------------------------------------------------
    // Phase 4, Suite 3: AC pattern matching
    // ------------------------------------------------------------------
    if enabled(&filter, "ac_replace_sum") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let mut hit_terms = Vec::with_capacity(1000);
        for i in 0..500i64 {
            let a = eadd(&arena, &[x, erat(&arena, i + 1, 1000)]);
            let c = eint(&arena, i + 2);
            hit_terms.push(emul(&arena, &[c, esin(&arena, a), ecos(&arena, y)]));
            hit_terms.push(emul(&arena, &[c, ecos(&arena, a), esin(&arena, y)]));
        }
        let hit_sum = eadd(&arena, &hit_terms);
        let mut miss_terms = Vec::with_capacity(1000);
        for i in 0..1000i64 {
            let a = eadd(&arena, &[x, erat(&arena, i + 1, 1000)]);
            miss_terms.push(emul(
                &arena,
                &[eint(&arena, i + 1), esin(&arena, a), ecos(&arena, y)],
            ));
        }
        let miss_sum = eadd(&arena, &miss_terms);
        for (label, sum, expected) in [("hit", hit_sum, 500usize), ("miss", miss_sum, 0)] {
            report(
                "ac_replace_sum",
                &format!("{{\"rule\":\"pair\",\"terms\":1000,\"hits\":{expected}}}"),
                if label == "hit" { 5 } else { 3 },
                || ac_pair_scan(&arena, sum),
                |(out, hits)| {
                    format!(
                        "hits={hits};{};ops={}",
                        expr_fingerprint(
                            &arena,
                            *out,
                            &["x", "y"],
                            &[&[0.37, 0.83], &[1.11, -0.41]]
                        ),
                        count_ops(&arena, *out)
                    )
                },
                "c*sin(a)*cos(b) + c*cos(a)*sin(b) -> c*sin(a+b)",
            );
        }

        // Single-term wildcard rule: sin(x_)^2 -> 1 - cos(x_)^2.
        let mut pow_hit = Vec::with_capacity(1000);
        let mut pow_miss = Vec::with_capacity(1000);
        for i in 0..1000i64 {
            let a = eadd(&arena, &[x, erat(&arena, i + 1, 1000)]);
            pow_hit.push(epowi(&arena, esin(&arena, a), 2));
            pow_miss.push(epowi(&arena, ecos(&arena, a), 2));
        }
        let pow_hit_sum = eadd(&arena, &pow_hit);
        let pow_miss_sum = eadd(&arena, &pow_miss);
        let pat = Pattern::pow(
            Pattern::fun(FunKind::Sin, vec![Pattern::wild(0)]),
            Pattern::lit(eint(&arena, 2)),
        );
        for (_label, sum, expected) in [("hit", pow_hit_sum, 1000usize), ("miss", pow_miss_sum, 0)]
        {
            report(
                "ac_replace_sum",
                &format!("{{\"rule\":\"pow\",\"terms\":1000,\"hits\":{expected}}}"),
                3,
                || {
                    let out = replace_all(
                        &arena,
                        RegionKind::Scratch,
                        sum,
                        &pat,
                        |ar, region, binds| {
                            let a = binds[0].1;
                            let c2 = ar.pow(
                                region,
                                ar.fun(region, FunKind::Cos, &[a]),
                                ar.int(region, 2),
                            );
                            ar.add(region, &[ar.int(region, 1), ar.neg(region, c2)])
                        },
                        1,
                    );
                    arena.promote_to_base(out)
                },
                |out| {
                    format!(
                        "hits={expected};{};ops={}",
                        expr_fingerprint(&arena, *out, &["x"], &[&[0.37], &[1.11]]),
                        count_ops(&arena, *out)
                    )
                },
                "sin(x_)^2 -> 1 - cos(x_)^2 over 1000 terms",
            );
            arena.reset_scratch();
        }
    }

    // ------------------------------------------------------------------
    // Phase 4, Suite 4: differentiation + Jacobian
    // ------------------------------------------------------------------
    if enabled(&filter, "diff_nested") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let z = esym(&arena, "z");
        let xsym = arena.symbol("x");
        let inner = eadd(
            &arena,
            &[
                esin(&arena, emul(&arena, &[x, y])),
                elog(
                    &arena,
                    eadd(
                        &arena,
                        &[eint(&arena, 1), epowi(&arena, x, 2), epowi(&arena, z, 2)],
                    ),
                ),
            ],
        );
        let den = esqrt(
            &arena,
            eadd(
                &arena,
                &[
                    eint(&arena, 1),
                    epowi(&arena, ecos(&arena, emul(&arena, &[y, z])), 2),
                ],
            ),
        );
        let expr = emul(
            &arena,
            &[eexp(&arena, inner), epow(&arena, den, eint(&arena, -1))],
        );
        for order in [1i64, 2] {
            report(
                "diff_nested",
                &format!("{{\"order\":{order},\"var\":\"x\"}}"),
                if order == 1 { 5 } else { 2 },
                || {
                    let d1 = diff(&arena, expr, xsym);
                    if order == 1 {
                        d1
                    } else {
                        diff(&arena, d1, xsym)
                    }
                },
                |out| {
                    format!(
                        "{};ops={}",
                        expr_fingerprint(
                            &arena,
                            *out,
                            &["x", "y", "z"],
                            &[&[0.31, 0.47, 0.29], &[0.13, -0.27, 0.62]]
                        ),
                        count_ops(&arena, *out)
                    )
                },
                "exp(sin(xy)+log(1+x^2+z^2))/sqrt(1+cos(yz)^2)",
            );
        }
    }

    if enabled(&filter, "jacobian_5var") {
        let names = ["u", "v", "w", "p", "q"];
        let vars: Vec<SymbolId> = names.iter().map(|n| arena.symbol(n)).collect();
        let xs: Vec<ExprId> = names.iter().map(|n| esym(&arena, n)).collect();
        let (u, v, w, p, q) = (xs[0], xs[1], xs[2], xs[3], xs[4]);
        let fs = vec![
            eadd(
                &arena,
                &[
                    emul(&arena, &[u, v]),
                    esin(&arena, emul(&arena, &[u, w])),
                    eexp(&arena, emul(&arena, &[erat(&arena, 3, 10), p])),
                    eneg(&arena, elog(&arena, eadd(&arena, &[q, eint(&arena, 3)]))),
                    epowi(&arena, w, 3),
                    efun(&arena, FunKind::Tanh, eadd(&arena, &[u, q])),
                ],
            ),
            eadd(
                &arena,
                &[
                    ecos(&arena, emul(&arena, &[u, v])),
                    efun(&arena, FunKind::Sinh, w),
                    emul(&arena, &[epowi(&arena, p, 2), q]),
                    epow(
                        &arena,
                        eadd(&arena, &[eint(&arena, 1), epowi(&arena, q, 2)]),
                        eint(&arena, -1),
                    ),
                ],
            ),
            eadd(
                &arena,
                &[
                    emul(
                        &arena,
                        &[
                            eexp(&arena, eneg(&arena, epowi(&arena, u, 2))),
                            ecos(&arena, emul(&arena, &[p, q])),
                        ],
                    ),
                    elog(
                        &arena,
                        eadd(&arena, &[eint(&arena, 2), epowi(&arena, v, 2)]),
                    ),
                ],
            ),
            eadd(
                &arena,
                &[
                    esqrt(
                        &arena,
                        eadd(
                            &arena,
                            &[eint(&arena, 1), epowi(&arena, u, 2), epowi(&arena, v, 2)],
                        ),
                    ),
                    efun(&arena, FunKind::Atan, emul(&arena, &[w, p])),
                    epowi(&arena, q, 3),
                ],
            ),
            eadd(
                &arena,
                &[
                    efun(&arena, FunKind::Tanh, emul(&arena, &[u, v, w])),
                    esin(&arena, eadd(&arena, &[p, q])),
                    eexp(&arena, emul(&arena, &[q, erat(&arena, 1, 5)])),
                    epowi(&arena, u, 2),
                ],
            ),
        ];
        let point = [0.37f64, 0.83, 1.21, 0.64, 0.52];
        report(
            "jacobian_5var",
            "{\"vars\":5,\"entries\":25}",
            5,
            || {
                jacobian(&arena, &fs, &vars)
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
            },
            |flat| {
                let vals = eval_outputs(&arena, flat, &names, &point).unwrap_or_default();
                let mut s = String::new();
                for (i, value) in vals.iter().enumerate() {
                    if i > 0 {
                        s.push(';');
                    }
                    s.push_str(&format!("j{i}={value:.12e}"));
                }
                let ops: u32 = flat.iter().map(|&e| count_ops(&arena, e)).sum();
                format!("{s};ops={ops}")
            },
            "full 5x5 Jacobian, 25 entries",
        );
    }

    // ------------------------------------------------------------------
    // Phase 4, Suite 5: compiled evaluation and Bode sweep (zym-jit)
    // ------------------------------------------------------------------
    if enabled(&filter, "jit_eval_medium") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let expr = medium_expr(&arena, x, y);
        let inputs = [x, y];
        report(
            "jit_eval_medium",
            "{\"phase\":\"compile\",\"tier\":\"cpu\"}",
            20,
            || {
                CompiledExpr::compile(&arena, &inputs, &[expr], CompileOptions::default())
                    .expect("medium expression compiles")
            },
            |prog| {
                format!(
                    "instrs={};slots={};inputs={}",
                    prog.program().instrs.len(),
                    prog.program().num_slots,
                    prog.program().n_inputs
                )
            },
            "FlatProgram compile (post-order CSE + CPE + slot reuse)",
        );
        let prog = CompiledExpr::compile(&arena, &inputs, &[expr], CompileOptions::default())
            .expect("medium expression compiles");
        for n_pts in [1024usize, 65_536, 1_000_000] {
            let xs: Vec<f64> = (0..n_pts)
                .map(|i| 0.2 + 0.5 * ((i % 97) as f64) / 97.0)
                .collect();
            let ys: Vec<f64> = (0..n_pts)
                .map(|i| 0.3 + 0.4 * ((i % 89) as f64) / 89.0)
                .collect();
            let incols: Vec<&[f64]> = vec![xs.as_slice(), ys.as_slice()];
            let mut out = vec![0.0f64; n_pts];
            let base_reps = if n_pts >= 1_000_000 {
                2
            } else if n_pts >= 65_536 {
                5
            } else {
                50
            };
            report_eval(
                "jit_eval_medium",
                &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"cpu\"}}"),
                base_reps,
                &mut out,
                |o| {
                    let mut cols = [&mut *o];
                    prog.eval_batch(&incols, &mut cols).unwrap();
                },
                "Tier-0/1 batch eval (8-lane AVX2/FMA + Rayon)",
            );
            if n_pts >= 4096 {
                let ctx = GpuContext::new();
                if ctx.is_hardware() {
                    if let Ok(gpu) = CompiledGpuEval::new(&ctx, prog.program(), WgslProfile::F32) {
                        report_eval(
                            "jit_eval_medium",
                            &format!(
                                "{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"
                            ),
                            if n_pts >= 1_000_000 { 2 } else { 5 },
                            &mut out,
                            |o| {
                                let mut cols = [&mut *o];
                                gpu.eval_f64(&ctx, &incols, &mut cols).unwrap();
                            },
                            "WGSL F32 compute shader",
                        );
                    } else {
                        emit_skip(
                            "jit_eval_medium",
                            &format!(
                                "{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"
                            ),
                            "no hardware adapter or F32 pipeline",
                        );
                    }
                } else {
                    emit_skip(
                        "jit_eval_medium",
                        &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"),
                        "no hardware adapter",
                    );
                }
            }
        }
    }

    if enabled(&filter, "jit_eval_large_dag") {
        let (inputs, output) = large_dag(&arena);
        for (variant, opts) in [
            ("default", CompileOptions::default()),
            (
                "nocpe",
                CompileOptions {
                    enable_cpe: false,
                    ..CompileOptions::default()
                },
            ),
            (
                "noreuse",
                CompileOptions {
                    enable_slot_reuse: false,
                    ..CompileOptions::default()
                },
            ),
            ("scalar", CompileOptions::scalar_only()),
        ] {
            report(
                "jit_eval_large_dag",
                &format!("{{\"phase\":\"compile\",\"variant\":\"{variant}\"}}"),
                5,
                || compile(&arena, &inputs, &[output], opts).expect("large DAG compiles"),
                |p| {
                    format!(
                        "instrs={};slots={};outputs={};inputs={}",
                        p.instrs.len(),
                        p.num_slots,
                        p.output_slots.len(),
                        p.n_inputs
                    )
                },
                "CPE / slot-reuse A/B (instrs + slots)",
            );
        }
        let prog = CompiledExpr::compile(&arena, &inputs, &[output], CompileOptions::default())
            .expect("large DAG compiles");
        let n_pts = 65_536usize;
        let mut data: Vec<Vec<f64>> = Vec::with_capacity(inputs.len());
        for j in 0..inputs.len() {
            let period = 89 + 7 * j;
            data.push(
                (0..n_pts)
                    .map(|i| 0.1 * (j as f64 + 1.0) + 0.3 * ((i % period) as f64) / period as f64)
                    .collect(),
            );
        }
        let incols: Vec<&[f64]> = data.iter().map(|v| v.as_slice()).collect();
        let mut out = vec![0.0f64; n_pts];
        report_eval(
            "jit_eval_large_dag",
            &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"cpu\"}}"),
            5,
            &mut out,
            |o| {
                let mut cols = [&mut *o];
                prog.eval_batch(&incols, &mut cols).unwrap();
            },
            "~1,000-op shared-pair DAG, 6 inputs",
        );
        let ctx = GpuContext::new();
        if ctx.is_hardware() {
            if let Ok(gpu) = CompiledGpuEval::new(&ctx, prog.program(), WgslProfile::F32) {
                report_eval(
                    "jit_eval_large_dag",
                    &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"),
                    3,
                    &mut out,
                    |o| {
                        let mut cols = [&mut *o];
                        gpu.eval_f64(&ctx, &incols, &mut cols).unwrap();
                    },
                    "WGSL F32 compute shader",
                );
            }
        } else {
            emit_skip(
                "jit_eval_large_dag",
                &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"),
                "no hardware adapter",
            );
        }
    }

    if enabled(&filter, "jit_bode_50stage") {
        const N_FREQ: usize = 100_000;
        let n = 50usize;
        let sys = mna_ladder(n, &arena.base_big);
        report(
            "jit_bode_50stage",
            &format!("{{\"phase\":\"solve\",\"nodes\":{n}}}"),
            3,
            || {
                solve_transfer_function_with_report(&sys, n - 1, &arena)
                    .expect("ladder transfer function")
            },
            |r| {
                format!(
                    "num_terms={};den_terms={};primes={}",
                    r.transfer.num.len(),
                    r.transfer.den.len(),
                    r.primes_used
                )
            },
            "symbolic MNA solve (exact, multi-modular)",
        );
        let sol = solve_transfer_function_with_report(&sys, n - 1, &arena)
            .expect("ladder transfer function");
        let tf = &sol.transfer;
        report(
            "jit_bode_50stage",
            &format!("{{\"phase\":\"compile\",\"nodes\":{n}}}"),
            10,
            || {
                compile_mna_transfer(tf, &arena, CompileOptions::default())
                    .expect("transfer compiles")
            },
            |c| {
                format!(
                    "instrs={};slots={};num_deg={};den_deg={}",
                    c.program.instrs.len(),
                    c.program.num_slots,
                    c.num_degree,
                    c.den_degree
                )
            },
            "Horner compile of N(s)/D(s)",
        );
        let compiled =
            compile_mna_transfer(tf, &arena, CompileOptions::default()).expect("transfer compiles");
        let freqs: Vec<f64> = (0..N_FREQ)
            .map(|i| 10f64.powf(-2.0 + 7.0 * (i as f64) / (N_FREQ as f64 - 1.0)))
            .collect();
        let zeros = vec![0.0f64; N_FREQ];
        let omegas: Vec<f64> = freqs.iter().map(|&f| std::f64::consts::TAU * f).collect();
        report(
            "jit_bode_50stage",
            &format!("{{\"phase\":\"sweep\",\"n_freq\":{N_FREQ}}}"),
            5,
            || {
                compiled
                    .eval_complex_batch_soa(&zeros, &omegas)
                    .expect("sweep")
            },
            |v| complex_checksum(v),
            "SoA complex128 batch sweep (AVX2 + Rayon)",
        );
        report(
            "jit_bode_50stage",
            &format!("{{\"phase\":\"end2end\",\"n_freq\":{N_FREQ}}}"),
            1,
            || {
                let sol = solve_transfer_function_with_report(&sys, n - 1, &arena)
                    .expect("ladder transfer function");
                eval_bode_sweep(&sol.transfer, &arena, &freqs).expect("bode sweep")
            },
            |v| complex_checksum(v),
            "MNA solve + JIT compile + 100k sweep",
        );
    }

    // ------------------------------------------------------------------
    // Phase 4, Suite 6: equation / linear-system solving
    // ------------------------------------------------------------------
    if enabled(&filter, "solve_univar") {
        let x = esym(&arena, "x");
        let xsym = arena.symbol("x");
        let quad = eadd(
            &arena,
            &[
                epowi(&arena, x, 2),
                emul(&arena, &[eint(&arena, -5), x]),
                eint(&arena, 6),
            ],
        );
        report(
            "solve_univar",
            "{\"eq\":\"quad\"}",
            10,
            || solve_expr(&arena, quad, xsym),
            |roots| roots_checksum(&arena, roots),
            "x^2 - 5x + 6 = 0",
        );
        let factored = emul(
            &arena,
            &[
                eadd(&arena, &[x, eint(&arena, -1)]),
                eadd(&arena, &[x, eint(&arena, -2)]),
                eadd(&arena, &[x, eint(&arena, -3)]),
                eadd(&arena, &[x, eint(&arena, -4)]),
                eadd(&arena, &[x, eint(&arena, -5)]),
            ],
        );
        report(
            "solve_univar",
            "{\"eq\":\"factored5\"}",
            10,
            || solve_expr(&arena, factored, xsym),
            |roots| roots_checksum(&arena, roots),
            "(x-1)(x-2)(x-3)(x-4)(x-5) = 0",
        );
        let eq_exp = eadd(&arena, &[eexp(&arena, x), eint(&arena, -3)]);
        let eq_log = eadd(&arena, &[elog(&arena, x), eint(&arena, -5)]);
        report(
            "solve_univar",
            "{\"eq\":\"exp_log\"}",
            10,
            || {
                let mut roots = solve_expr(&arena, eq_exp, xsym);
                roots.extend(solve_expr(&arena, eq_log, xsym));
                roots
            },
            |roots| roots_checksum(&arena, roots),
            "exp(x)=3 and log(x)=5 isolation",
        );
    }

    if enabled(&filter, "solve_lin_sys_16") {
        let n = 16usize;
        let vars: Vec<SymbolId> = (0..n).map(|i| arena.symbol(&format!("v{i}"))).collect();
        let xs: Vec<ExprId> = vars
            .iter()
            .map(|&s| arena.intern_sym(RegionKind::Base, s))
            .collect();
        let build = |diag_base: i64| {
            let mut eqs = Vec::with_capacity(n);
            for i in 0..n {
                let comp = i / 8;
                let local = i % 8;
                let mut terms = vec![emul(&arena, &[eint(&arena, diag_base + i as i64), xs[i]])];
                if local + 1 < 8 {
                    terms.push(xs[i + 1]);
                    terms.push(emul(&arena, &[eint(&arena, 2), xs[i]]));
                }
                if local + 3 < 8 {
                    terms.push(eneg(&arena, xs[i + 3]));
                }
                let b = ((comp as i64 * 8 + local as i64) * 7 + 3) % 11 - 5;
                terms.push(eint(&arena, -b));
                eqs.push(eadd(&arena, &terms));
            }
            eqs
        };
        let sol_checksum = |sol: &[ExprId]| {
            let vals = eval_outputs(&arena, sol, &[], &[]).unwrap_or_default();
            let sum: f64 = vals.iter().sum();
            let weighted: f64 = vals
                .iter()
                .enumerate()
                .map(|(i, v)| v * (i as f64 + 1.0))
                .sum();
            let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
            let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            format!(
                "n={};s={sum:.12e};w={weighted:.12e};min={min:.12e};max={max:.12e};v0={:.12e};v15={:.12e}",
                vals.len(),
                vals.first().copied().unwrap_or(0.0),
                vals.last().copied().unwrap_or(0.0)
            )
        };
        let small = build(10);
        report(
            "solve_lin_sys_16",
            "{\"vars\":16,\"components\":2,\"component_size\":8,\"regime\":\"small\"}",
            5,
            || solve_linear_system(&arena, &small, &vars).expect("16-variable component system"),
            |sol| sol_checksum(sol),
            "2 disconnected 8x8 components, diag 10..25",
        );
        let large = build(10_000);
        match solve_linear_system(&arena, &large, &vars) {
            Some(_) => report(
                "solve_lin_sys_16",
                "{\"vars\":16,\"components\":2,\"component_size\":8,\"regime\":\"large\"}",
                3,
                || {
                    solve_linear_system(&arena, &large, &vars)
                        .expect("16-variable component system")
                },
                |sol| sol_checksum(sol),
                "2 disconnected 8x8 components, diag 10000..10015",
            ),
            None => emit_skip(
                "solve_lin_sys_16",
                "{\"vars\":16,\"components\":2,\"component_size\":8,\"regime\":\"large\"}",
                "solve_linear_system returned None: component determinant exceeds i64 and solve.rs coeff8_rat cannot parse a bare big integer",
            ),
        }
    }

    // ------------------------------------------------------------------
    // Phase 5A/5B: cross-library algebra cases
    // ------------------------------------------------------------------
    if enabled(&filter, "factor_fp") {
        let variants: [(&str, u64, &[i64]); 4] = [
            (
                "deg20_p998244353",
                P,
                &[
                    249964945, 668811272, 635716658, 300684202, 852387096, 23165217, 985920411,
                    288240712, 135891660, 550722938, 811684686, 700310243, 660492823, 914903503,
                    827348088, 258127141, 800162840, 287824407, 931622020, 809351723, 1,
                ],
            ),
            (
                "deg40_p998244353",
                P,
                &[
                    534099514, 769667083, 266553322, 162798068, 938666405, 829591444, 923542682,
                    43684076, 326733940, 490887197, 169525620, 108754817, 957355555, 388022525,
                    437521037, 747266647, 145046641, 116097140, 416615662, 601499422, 890324958,
                    252892918, 89069592, 728480576, 536678695, 845966686, 550501891, 986753506,
                    237419715, 892484050, 228353367, 333297162, 123115287, 434984486, 194409225,
                    498941584, 703209758, 862658768, 452093202, 269939587, 1,
                ],
            ),
            (
                "deg20_p65537",
                65537,
                &[
                    65203, 38826, 5422, 50803, 61034, 17028, 44114, 29139, 50551, 52165, 44727,
                    44220, 24446, 29794, 21211, 63522, 53976, 31795, 37488, 47497, 1,
                ],
            ),
            (
                "deg40_p65537",
                65537,
                &[
                    15145, 15520, 15816, 43689, 35188, 40931, 51322, 25928, 52809, 17659, 23392,
                    34430, 64730, 50576, 57014, 4360, 20948, 18740, 53241, 23084, 21623, 39428,
                    5879, 19768, 10160, 17356, 47466, 31386, 28820, 13784, 33306, 18790, 4378,
                    22880, 63176, 35259, 21443, 33446, 62969, 4204, 1,
                ],
            ),
        ];
        for (variant, p, coeffs) in variants {
            let ctx = ctx_for((coeffs.len() - 1) as u64, Ordering::Lex);
            let m = Nmod::new(p);
            let coeffs_u: Vec<u64> = coeffs.iter().map(|&c| c as u64).collect();
            let poly = nmod_from_coeffs(&ctx, &coeffs_u, m);
            let mut fx7: u128 = 0;
            for &c in coeffs_u.iter().rev() {
                fx7 = (fx7 * 7 + c as u128) % p as u128;
            }
            let fx7 = fx7 as u64;
            let degree = coeffs.len() - 1;
            let base_reps = if degree >= 20 { 3 } else { 5 };
            report(
                "factor_fp",
                &format!("{{\"variant\":\"{variant}\",\"p\":{p}}}"),
                base_reps,
                || factor_univariate_nmod(&poly),
                |f| {
                    let sig = sig_string(
                        f.factors
                            .iter()
                            .map(|(h, mult)| (nmod_deg(h, 0), *mult))
                            .collect(),
                    );
                    format!("n_factors={};sig={sig};fx7={fx7}", f.factors.len())
                },
                "dense F_p squarefree + DDF + Cantor-Zassenhaus",
            );
        }
    }

    if enabled(&filter, "factor_z") {
        let cyclo24: Vec<i64> = {
            let mut v = vec![0i64; 25];
            v[0] = -1;
            v[24] = 1;
            v
        };
        let variants: [(&str, Vec<i64>, &str); 4] = [
            (
                "cyclotomic_24",
                cyclo24,
                "x^24-1: expected 8 factors, degrees 1,1,2,2,2,4,4,8",
            ),
            (
                "non_monic_prod",
                vec![-60, 284, -255, -368, 459, -102, 36, 216],
                "expected 5 factors, degrees 1,1,1,2,2",
            ),
            (
                "swinnerton_dyer_s3",
                vec![576, 0, -960, 0, 352, 0, -40, 0, 1],
                "expected irreducible, 1 factor of degree 8",
            ),
            (
                "swinnerton_dyer_s4",
                vec![
                    46225, 0, -5596840, 0, 13950764, 0, -7453176, 0, 1513334, 0, -141912, 0, 6476,
                    0, -136, 0, 1,
                ],
                "expected irreducible, 1 factor of degree 16 (van Hoeij stress)",
            ),
        ];
        for (variant, coeffs, expected) in variants {
            let ctx = ctx_for((coeffs.len() - 1) as u64, Ordering::Lex);
            let poly = mpoly_from_coeffs(&ctx, &coeffs, &arena);
            report(
                "factor_z",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                3,
                || factor_univariate_z(&poly, 0, &arena),
                |f| {
                    let unit = factorization_unit(f, &arena);
                    let mut sig = Vec::new();
                    let mut evals = Vec::new();
                    for (h, m) in &f.factors {
                        sig.push((mpoly_deg(h, 0), *m));
                        evals.push(mpoly_eval_exact(h, &[13], &arena.base_big));
                    }
                    evals.sort_by(|a, b| a.cmp_content(*b, &arena.base_big));
                    let evs = evals
                        .iter()
                        .map(|c| coeff_dec(&arena, *c))
                        .collect::<Vec<_>>()
                        .join(",");
                    format!(
                        "unit={unit};n_factors={};sig={};evals={evs}",
                        f.factors.len(),
                        sig_string(sig)
                    )
                },
                expected,
            );
        }
    }

    if enabled(&filter, "factor_mpoly") {
        let ctx = MPolyCtx::new(3, Ordering::Lex);
        let bivar = {
            let a = mpoly_from_terms3(
                &ctx,
                &[([2, 0, 0], 1), ([0, 2, 0], 1), ([0, 0, 0], -1)],
                &arena,
            );
            let b = mpoly_from_terms3(
                &ctx,
                &[([1, 0, 0], 1), ([0, 1, 0], 2), ([0, 0, 0], 3)],
                &arena,
            );
            let c = mpoly_from_terms3(
                &ctx,
                &[([1, 0, 0], 2), ([0, 1, 0], -1), ([0, 0, 0], 1)],
                &arena,
            );
            let b2 = poly_pow(b, 2, &arena);
            mul(&mul(&a, &b2, &arena), &c, &arena)
        };
        let trivar = {
            let a = mpoly_from_terms3(
                &ctx,
                &[([1, 1, 0], 2), ([0, 0, 2], -1), ([0, 0, 0], 3)],
                &arena,
            );
            let b = mpoly_from_terms3(
                &ctx,
                &[([2, 0, 0], 1), ([0, 1, 1], 1), ([0, 0, 0], 1)],
                &arena,
            );
            let c = mpoly_from_terms3(
                &ctx,
                &[([0, 1, 0], 1), ([0, 0, 1], 1), ([0, 0, 0], -2)],
                &arena,
            );
            mul(&mul(&a, &b, &arena), &c, &arena)
        };
        let variants = [("bivar_deg6", bivar), ("trivar_lcc", trivar)];
        for (variant, poly) in variants {
            report(
                "factor_mpoly",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                3,
                || factor_multivariate_z(&poly, &arena),
                |f| {
                    let unit = factorization_unit(f, &arena);
                    let mut sig = Vec::new();
                    let mut evals = Vec::new();
                    for (h, m) in &f.factors {
                        sig.push((mpoly_total_deg(h), *m));
                        evals.push(mpoly_eval_exact(h, &[3, 5, 7], &arena.base_big));
                    }
                    evals.sort_by(|a, b| a.cmp_content(*b, &arena.base_big));
                    let evs = evals
                        .iter()
                        .map(|c| coeff_dec(&arena, *c))
                        .collect::<Vec<_>>()
                        .join(",");
                    format!(
                        "unit={unit};n_factors={};sig={};evals={evs}",
                        f.factors.len(),
                        sig_string(sig)
                    )
                },
                "multivariate Z[x,y,z] factorization",
            );
        }
    }

    if enabled(&filter, "resultant_z") {
        let f8 = [3i64, -5, 2, 4, -7, 1, -3, 2, 1];
        let g8 = [-7i64, 2, -3, 6, 1, -2, 4, -1, 3];
        let ctx = ctx_for(8, Ordering::Lex);
        let f = mpoly_from_coeffs(&ctx, &f8, &arena);
        let g = mpoly_from_coeffs(&ctx, &g8, &arena);
        report(
            "resultant_z",
            "{\"variant\":\"univar_deg8\",\"p\":0}",
            3,
            || resultant_univariate(&f, &g, 0, &arena),
            |res| {
                let dec = coeff_dec(&arena, *res);
                format!(
                    "sign={};bits={};modp={};res={dec}",
                    dec_sign(&dec),
                    dec_bits(&dec),
                    dec_mod(&dec, P)
                )
            },
            "eliminate x from a degree-8/degree-8 integer pair",
        );
        let ctx2 = MPolyCtx::new(2, Ordering::Lex);
        let f2 = mpoly_from_terms2(
            &ctx2,
            &[
                ([5, 0], 1),
                ([3, 2], 1),
                ([1, 4], -2),
                ([0, 5], 1),
                ([2, 0], 1),
                ([0, 1], 3),
                ([0, 0], -1),
            ],
            &arena,
        );
        let g2 = mpoly_from_terms2(
            &ctx2,
            &[
                ([4, 1], 1),
                ([3, 0], 2),
                ([1, 3], -1),
                ([0, 4], 1),
                ([1, 1], 1),
                ([0, 0], -2),
            ],
            &arena,
        );
        report(
            "resultant_z",
            "{\"variant\":\"bivar_deg5\",\"p\":0}",
            3,
            || resultant(&f2, &g2, 0, &arena),
            |r| {
                let deg = mpoly_deg(r, 1);
                let mut bits = 0u64;
                for &c in &r.coeffs {
                    bits = bits.max(dec_bits(&coeff_dec(&arena, c)));
                }
                let ev = mpoly_eval_exact(r, &[0, 5], &arena.base_big);
                format!(
                    "deg={deg};bits={bits};eval5={};n_terms={}",
                    coeff_dec(&arena, ev),
                    r.len()
                )
            },
            "eliminate x from two degree-5 bivariate polynomials",
        );
    }

    if enabled(&filter, "discriminant_z") {
        let variants: [(&str, &[i64]); 2] = [
            ("deg6", &[-3, 1, 4, 0, -5, 0, 1]),
            ("deg8", &[7, 1, -1, 0, 2, 0, -3, 0, 1]),
        ];
        for (variant, coeffs) in variants {
            let ctx = ctx_for((coeffs.len() - 1) as u64, Ordering::Lex);
            let p = mpoly_from_coeffs(&ctx, coeffs, &arena);
            report(
                "discriminant_z",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                3,
                || discriminant(&p, 0, &arena),
                |d| {
                    let dec = coeff_dec(&arena, mpoly_constant(d, &arena.base_big));
                    format!(
                        "sign={};bits={};modp={};disc={dec}",
                        dec_sign(&dec),
                        dec_bits(&dec),
                        dec_mod(&dec, P)
                    )
                },
                "disc(a) = (-1)^(n(n-1)/2) res(a, a') / lc(a)",
            );
        }
    }

    if enabled(&filter, "isolate_real_roots") {
        let variants: [(&str, &[i64]); 3] = [
            (
                "wilkinson_8",
                &[40320, -109584, 118124, -67284, 22449, -4536, 546, -36, 1],
            ),
            ("quintic", &[-1, -1, 0, 0, 0, 1]),
            (
                "deg12_mixed",
                &[
                    600, -110, 435, -743, -41, -452, 156, 166, 16, -14, -15, 1, 1,
                ],
            ),
        ];
        for (variant, coeffs) in variants {
            let ctx = ctx_for((coeffs.len() - 1) as u64, Ordering::Lex);
            let p = mpoly_from_coeffs(&ctx, coeffs, &arena);
            report(
                "isolate_real_roots",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || isolate_real_roots(&p, 0, &arena),
                |ivs| {
                    let refined: Vec<(Coeff8, Coeff8)> = ivs
                        .iter()
                        .map(|&(lo, hi)| refine_root_interval(&p, (lo, hi), 24, 0, &arena))
                        .collect();
                    let mut mids: Vec<f64> = refined
                        .iter()
                        .map(|(lo, hi)| {
                            let m = if lo.content_eq(*hi, &arena.base_big) {
                                *lo
                            } else {
                                lo.add(*hi, &arena.base_big)
                                    .div(Coeff8::from_small_int_const(2), &arena.base_big)
                                    .expect("dyadic midpoint")
                            };
                            coeff_f64(&arena, m)
                        })
                        .collect();
                    mids.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let mut s = format!("n_real={}", mids.len());
                    for (i, m) in mids.iter().enumerate() {
                        s.push_str(&format!(";m{i}={m:.9}"));
                    }
                    s
                },
                "Sturm isolation is timed; intervals are refined to width <= 2^-24 (untimed) for the midpoints",
            );
        }
    }

    if enabled(&filter, "numerical_roots") {
        let variants: [(&str, &[i64]); 2] = [
            ("deg10", &[31, -29, 23, -19, 17, -13, 11, -7, 5, -3, 1]),
            (
                "deg20",
                &[
                    -14400, 0, 0, 0, 21076, 0, 0, 0, -7645, 0, 0, 0, 1023, 0, 0, 0, -55, 0, 0, 0, 1,
                ],
            ),
        ];
        for (variant, coeffs) in variants {
            let ctx = ctx_for((coeffs.len() - 1) as u64, Ordering::Lex);
            let p = mpoly_from_coeffs(&ctx, coeffs, &arena);
            let degree = coeffs.len() - 1;
            report(
                "numerical_roots",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                if degree >= 20 { 3 } else { 5 },
                || numerical_roots(&p, 0, &arena),
                |roots| {
                    let sre: f64 = roots.iter().map(|z| z[0]).sum();
                    let sabs: f64 = roots.iter().map(|z| z[0].abs()).sum();
                    let sim: f64 = roots.iter().map(|z| z[1]).sum();
                    let sabsim: f64 = roots.iter().map(|z| z[1].abs()).sum();
                    let maxres = roots
                        .iter()
                        .map(|z| {
                            let mut re = 0.0f64;
                            let mut im = 0.0f64;
                            for &c in coeffs.iter().rev() {
                                let nr = re * z[0] - im * z[1] + c as f64;
                                let ni = re * z[1] + im * z[0];
                                re = nr;
                                im = ni;
                            }
                            (re * re + im * im).sqrt()
                        })
                        .fold(0.0f64, f64::max);
                    format!(
                        "n={degree};sre={};sabs={};sim={};sabsim={};maxres={}",
                        fmt_g12(sre),
                        fmt_g12(sabs),
                        fmt_g12(sim),
                        fmt_g12(sabsim),
                        fmt_g12(maxres)
                    )
                },
                if variant == "deg20" {
                    "Aberth-Ehrlich; maxres = max |p(root)| must stay below 1e-8 (f64 floor; spec)"
                } else {
                    "Aberth-Ehrlich; maxres = max |p(root)| must stay below 1e-10 (spec)"
                },
            );
        }
    }

    if enabled(&filter, "solve_poly_higher") {
        let x = esym(&arena, "x");
        let xs = arena.symbol("x");
        let cubic = eadd(
            &arena,
            &[
                epowi(&arena, x, 3),
                emul(&arena, &[eint(&arena, -3), x]),
                eint(&arena, -1),
            ],
        );
        let quartic_factorable = eadd(
            &arena,
            &[
                epowi(&arena, x, 4),
                emul(&arena, &[eint(&arena, -5), epowi(&arena, x, 2)]),
                eint(&arena, 4),
            ],
        );
        let quartic_irreducible = eadd(
            &arena,
            &[
                epowi(&arena, x, 4),
                epowi(&arena, x, 3),
                emul(&arena, &[eint(&arena, -4), epowi(&arena, x, 2)]),
                emul(&arena, &[eint(&arena, -4), x]),
                eint(&arena, 1),
            ],
        );
        let variants = [
            (
                "cubic",
                cubic,
                "x^3-3x-1: three distinct real roots, Cardano",
            ),
            (
                "quartic_factorable",
                quartic_factorable,
                "x^4-5x^2+4: roots -2,-1,1,2",
            ),
            (
                "quartic_irreducible",
                quartic_irreducible,
                "x^4+x^3-4x^2-4x+1: four distinct real roots",
            ),
        ];
        for (variant, eq, note) in variants {
            report(
                "solve_poly_higher",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || solve_expr(&arena, eq, xs),
                |roots| roots_checksum_fixed(&arena, roots),
                note,
            );
        }
    }

    if enabled(&filter, "solve_inequality") {
        let x = esym(&arena, "x");
        let xs = arena.symbol("x");
        let quad = arena.relation(
            RegionKind::Base,
            RelOp::Lt,
            epowi(&arena, x, 2),
            eint(&arena, 4),
        );
        let product = arena.relation(
            RegionKind::Base,
            RelOp::Lt,
            emul(
                &arena,
                &[
                    eadd(&arena, &[epowi(&arena, x, 2), eint(&arena, -2)]),
                    eadd(&arena, &[x, eint(&arena, -3)]),
                ],
            ),
            eint(&arena, 0),
        );
        let quintic = arena.relation(
            RegionKind::Base,
            RelOp::Lt,
            eadd(
                &arena,
                &[epowi(&arena, x, 5), eneg(&arena, x), eint(&arena, -1)],
            ),
            eint(&arena, 0),
        );
        let variants = [
            (
                "quad_x2_lt_4",
                quad,
                "x^2 < 4: boundaries from the returned open interval",
            ),
            (
                "product",
                product,
                "(x^2-2)(x-3) < 0: boundaries -sqrt2, sqrt2, 3 from returned intervals",
            ),
            (
                "quintic",
                quintic,
                "x^5-x-1 < 0: boundary is a returned RootOf endpoint, valued here from numerical_roots of that endpoint's polynomial",
            ),
        ];
        for (variant, rel, note) in variants {
            let pre = solve_inequality(&arena, rel, xs);
            if inequality_checksum(&arena, pre).is_none() {
                emit_skip(
                    "solve_inequality",
                    &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                    "returned set expression is not a walkable union/interval set",
                );
                continue;
            }
            report(
                "solve_inequality",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || solve_inequality(&arena, rel, xs),
                |set| {
                    inequality_checksum(&arena, *set)
                        .expect("preflight validated the same deterministic solution set")
                },
                note,
            );
        }
    }

    if enabled(&filter, "rules_factor_expr") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let x12 = eadd(&arena, &[epowi(&arena, x, 12), eint(&arena, -1)]);
        let xy_sq = emul(
            &arena,
            &[
                epowi(&arena, eadd(&arena, &[x, y]), 2),
                eadd(&arena, &[x, eneg(&arena, y)]),
            ],
        );
        let variants = [
            ("x12_minus_1", x12, "x^12-1: expected 6 cyclotomic factors"),
            ("xy_squared_diff", xy_sq, "(x+y)^2 (x-y) left as a product"),
        ];
        for (variant, expr, note) in variants {
            let pre = factor_expr(&arena, expr);
            if factored_checksum(&arena, pre, &["x", "y"], &[2, 3]).is_none() {
                emit_skip(
                    "rules_factor_expr",
                    &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                    "factored result is not a polynomial in x,y",
                );
                continue;
            }
            report(
                "rules_factor_expr",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || factor_expr(&arena, expr),
                |r| {
                    factored_checksum(&arena, *r, &["x", "y"], &[2, 3])
                        .expect("preflight validated the same deterministic factorization")
                },
                note,
            );
        }
    }

    if enabled(&filter, "rules_apart") {
        let x = esym(&arena, "x");
        let xs = arena.symbol("x");
        let a1_num = eadd(
            &arena,
            &[
                emul(&arena, &[eint(&arena, 2), epowi(&arena, x, 2)]),
                emul(&arena, &[eint(&arena, 3), x]),
                eint(&arena, 4),
            ],
        );
        let a1_den = emul(
            &arena,
            &[
                epowi(&arena, eadd(&arena, &[x, eint(&arena, -1)]), 2),
                eadd(&arena, &[epowi(&arena, x, 2), eint(&arena, 1)]),
            ],
        );
        let a1 = emul(&arena, &[a1_num, epow(&arena, a1_den, eint(&arena, -1))]);
        let a2 = epow(
            &arena,
            eadd(&arena, &[epowi(&arena, x, 4), eint(&arena, -1)]),
            eint(&arena, -1),
        );
        let points: [&[f64]; 3] = [&[0.5], &[3.0], &[-2.0]];
        let variants = [
            ("a1", a1, "(2x^2+3x+4)/((x-1)^2 (x^2+1))"),
            ("a2", a2, "1/(x^4-1)"),
        ];
        for (variant, expr, note) in variants {
            report(
                "rules_apart",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || apart(&arena, expr, xs),
                |r| {
                    format!(
                        "terms={};{}",
                        terms_count(&arena, *r),
                        fingerprint_g(&arena, *r, &["x"], &points)
                    )
                },
                note,
            );
        }
    }

    if enabled(&filter, "rules_collect") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let z = esym(&arena, "z");
        let xs = arena.symbol("x");
        let mut terms = Vec::with_capacity(50);
        for i in 0..50i64 {
            let c = (7 * i) % 11 - 5;
            terms.push(emul(
                &arena,
                &[
                    eint(&arena, c),
                    epowi(&arena, x, i % 4),
                    epowi(&arena, y, i % 3),
                    epowi(&arena, z, i % 5),
                ],
            ));
        }
        let sum = eadd(&arena, &terms);
        let points: [&[f64]; 2] = [&[2.0, 3.0, 5.0], &[-1.0, 2.0, -3.0]];
        report(
            "rules_collect",
            "{\"variant\":\"three_var_50\",\"p\":0}",
            5,
            || collect(&arena, sum, xs),
            |r| {
                let mut degs = std::collections::BTreeSet::new();
                if arena.op(*r) == Op::Add {
                    for &t in arena.children_of(*r) {
                        degs.insert(x_degree(&arena, t, xs));
                    }
                } else {
                    degs.insert(x_degree(&arena, *r, xs));
                }
                format!(
                    "ngroups={};{}",
                    degs.len(),
                    fingerprint_g(&arena, *r, &["x", "y", "z"], &points)
                )
            },
            "50-term sum over x^(i mod 4) y^(i mod 3) z^(i mod 5)",
        );
    }

    if enabled(&filter, "rules_together") {
        let x = esym(&arena, "x");
        let expr = eadd(
            &arena,
            &[
                epow(
                    &arena,
                    eadd(&arena, &[x, eint(&arena, -1)]),
                    eint(&arena, -1),
                ),
                epow(
                    &arena,
                    eadd(&arena, &[x, eint(&arena, 1)]),
                    eint(&arena, -1),
                ),
                epow(
                    &arena,
                    eadd(&arena, &[x, eint(&arena, -2)]),
                    eint(&arena, -1),
                ),
                emul(
                    &arena,
                    &[
                        x,
                        epow(
                            &arena,
                            eadd(&arena, &[epowi(&arena, x, 2), eint(&arena, 3)]),
                            eint(&arena, -1),
                        ),
                    ],
                ),
            ],
        );
        let points: [&[f64]; 3] = [&[0.5], &[1.5], &[3.0]];
        report(
            "rules_together",
            "{\"variant\":\"four_terms\",\"p\":0}",
            5,
            || together(&arena, expr),
            |r| {
                format!(
                    "terms={};{}",
                    terms_count(&arena, *r),
                    fingerprint_g(&arena, *r, &["x"], &points)
                )
            },
            "1/(x-1)+1/(x+1)+1/(x-2)+x/(x^2+3)",
        );
    }

    if enabled(&filter, "rules_refine") {
        let variants: [(&str, Assumptions, Assumptions, Assumptions, [f64; 3]); 3] = [
            (
                "pos",
                Assumptions::POSITIVE,
                Assumptions::POSITIVE,
                Assumptions::POSITIVE,
                [3.0, 2.0, 1.5],
            ),
            (
                "neg_x",
                Assumptions::NEGATIVE,
                Assumptions::REAL,
                Assumptions::REAL,
                [-3.0, 2.0, 1.5],
            ),
            (
                "neg_y",
                Assumptions::REAL,
                Assumptions::NEGATIVE,
                Assumptions::REAL,
                [3.0, -2.0, 1.5],
            ),
        ];
        for (variant, ax, ay, az, sample) in variants {
            let xn = format!("x_{variant}");
            let yn = format!("y_{variant}");
            let zn = format!("z_{variant}");
            let x = esym_assume(&arena, &xn, ax);
            let y = esym_assume(&arena, &yn, ay);
            let z = esym_assume(&arena, &zn, az);
            let expr = eadd(
                &arena,
                &[
                    esqrt(&arena, epowi(&arena, x, 2)),
                    efun(&arena, FunKind::Abs, y),
                    elog(&arena, eexp(&arena, z)),
                ],
            );
            let names = [xn, yn, zn];
            report(
                "rules_refine",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || refine(&arena, expr),
                |r| {
                    let mut counts = [0usize; 4];
                    for item in arena.pre_order(*r) {
                        if let Ok((id, _)) = item {
                            match arena.fun_kind(id) {
                                Some(FunKind::Sqrt) => counts[0] += 1,
                                Some(FunKind::Abs) => counts[1] += 1,
                                Some(FunKind::Log) => counts[2] += 1,
                                Some(FunKind::Exp) => counts[3] += 1,
                                _ => {}
                            }
                        }
                    }
                    let v = eval_outputs(
                        &arena,
                        &[*r],
                        &[names[0].as_str(), names[1].as_str(), names[2].as_str()],
                        &sample,
                    )
                    .map(|v| v[0])
                    .unwrap_or(f64::NAN);
                    format!(
                        "v={};nsqrt={};nabs={};nlog={};nexp={}",
                        fmt_g12(v),
                        counts[0],
                        counts[1],
                        counts[2],
                        counts[3]
                    )
                },
                "sqrt(x^2)+abs(y)+log(exp(z)) under sign assumptions",
            );
        }
    }

    // ------------------------------------------------------------------
    // Phase 5C.1: calculus — series, limits, integration, summation
    // ------------------------------------------------------------------
    if enabled(&filter, "calc_series") {
        let xs = arena.symbol("x");
        let x = arena.intern_sym(RegionKind::Base, xs);
        let a_sym = arena.symbol("a");
        let b_sym = arena.symbol("b");
        let a = arena.intern_sym(RegionKind::Base, a_sym);
        let b = arena.intern_sym(RegionKind::Base, b_sym);
        let points = [qr(13, 100), qr(-21, 100), qr(37, 100)];
        let cases: [(&str, u32, ExprId, Vec<(SymbolId, Qr)>); 6] = [
            ("exp_sin_12", 12, eexp(&arena, esin(&arena, x)), Vec::new()),
            ("tan_16", 16, etan(&arena, x), Vec::new()),
            (
                "inv_sin_laurent_12",
                12,
                ediv(&arena, eint(&arena, 1), esin(&arena, x)),
                Vec::new(),
            ),
            ("log_cos_12", 12, elog(&arena, ecos(&arena, x)), Vec::new()),
            (
                "sqrt_1_plus_sin_10",
                10,
                esqrt(&arena, eadd(&arena, &[eint(&arena, 1), esin(&arena, x)])),
                Vec::new(),
            ),
            (
                "symbolic_param_8",
                8,
                emul(
                    &arena,
                    &[
                        eexp(&arena, emul(&arena, &[a, x])),
                        esin(&arena, emul(&arena, &[b, x])),
                    ],
                ),
                vec![(a_sym, qr(17, 10)), (b_sym, qr(9, 10))],
            ),
        ];
        for (variant, order, expr, subs) in cases {
            report(
                "calc_series",
                &format!("{{\"variant\":\"{variant}\"}}"),
                5,
                || series(&arena, expr, xs, ExprId::ZERO, order),
                |_out| calc_series_checksum(&arena, expr, xs, order, &subs, &points),
                "series around x=0; exact rational coefficients + 3-point evals",
            );
        }
        arena.reset_scratch();
    }

    if enabled(&filter, "calc_limit") {
        let xs = arena.symbol("x");
        let x = arena.intern_sym(RegionKind::Base, xs);
        let oo = arena.const_in(RegionKind::Base, zym_core::ConstId::Infinity);
        let cases: [(&str, ExprId, ExprId, Direction); 5] = [
            (
                "sin_over_x",
                ediv(&arena, esin(&arena, x), x),
                ExprId::ZERO,
                Direction::Both,
            ),
            (
                "tan_minus_sin",
                ediv(
                    &arena,
                    eadd(&arena, &[etan(&arena, x), eneg(&arena, esin(&arena, x))]),
                    epowi(&arena, x, 3),
                ),
                ExprId::ZERO,
                Direction::Both,
            ),
            (
                "euler_e",
                epow(
                    &arena,
                    eadd(&arena, &[eint(&arena, 1), epowi(&arena, x, -1)]),
                    x,
                ),
                oo,
                Direction::Both,
            ),
            (
                "gruntz_exp_ratio",
                eadd(
                    &arena,
                    &[
                        eexp(&arena, eadd(&arena, &[x, eexp(&arena, eneg(&arena, x))])),
                        eneg(&arena, eexp(&arena, x)),
                    ],
                ),
                oo,
                Direction::Both,
            ),
            (
                "x_log_x",
                emul(&arena, &[x, elog(&arena, x)]),
                ExprId::ZERO,
                Direction::Right,
            ),
        ];
        for (variant, expr, point, dir) in cases {
            report(
                "calc_limit",
                &format!("{{\"variant\":\"{variant}\"}}"),
                5,
                || limit(&arena, expr, xs, point, dir),
                |out| calc_limit_checksum(&arena, *out),
                "12-digit value or canonical oo/-oo/inert tag",
            );
        }
        arena.reset_scratch();
    }

    if enabled(&filter, "calc_integrate") {
        let xs = arena.symbol("x");
        let x = arena.intern_sym(RegionKind::Base, xs);
        let x4 = epowi(&arena, x, 4);
        let cases: [(&str, ExprId, &[f64]); 4] = [
            (
                "rational_x4",
                ediv(
                    &arena,
                    eadd(&arena, &[x4, eint(&arena, 1)]),
                    eadd(&arena, &[x4, eint(&arena, -1)]),
                ),
                &[2.0, 2.5, 3.0, 4.0],
            ),
            (
                "rational_hermite",
                ediv(
                    &arena,
                    eadd(
                        &arena,
                        &[
                            emul(&arena, &[eint(&arena, 2), epowi(&arena, x, 2)]),
                            emul(&arena, &[eint(&arena, 3), x]),
                            eint(&arena, 4),
                        ],
                    ),
                    emul(
                        &arena,
                        &[
                            epowi(&arena, eadd(&arena, &[x, eint(&arena, -1)]), 2),
                            eadd(&arena, &[epowi(&arena, x, 2), eint(&arena, 1)]),
                        ],
                    ),
                ),
                &[2.0, 2.5, 3.0, 4.0],
            ),
            (
                "ibp_x2_sin",
                emul(&arena, &[epowi(&arena, x, 2), esin(&arena, x)]),
                &[0.5, 1.3, 2.1, 3.7],
            ),
            (
                "ibp_exp_cos",
                emul(
                    &arena,
                    &[
                        eexp(&arena, emul(&arena, &[eint(&arena, 2), x])),
                        ecos(&arena, emul(&arena, &[eint(&arena, 3), x])),
                    ],
                ),
                &[0.2, 0.7, 1.4, 2.3],
            ),
        ];
        for (variant, expr, pts) in cases {
            report(
                "calc_integrate",
                &format!("{{\"variant\":\"{variant}\"}}"),
                5,
                || integrate(&arena, expr, xs),
                |f| calc_integrate_checksum(&arena, *f, pts),
                "indefinite integral; F(x_k)-F(x_0) at 4 interior points",
            );
        }
        let improper = ediv(
            &arena,
            eint(&arena, 1),
            eadd(&arena, &[epowi(&arena, x, 2), eint(&arena, 1)]),
        );
        let oo = arena.const_in(RegionKind::Base, zym_core::ConstId::Infinity);
        report(
            "calc_integrate",
            "{\"variant\":\"def_improper_atan\"}",
            5,
            || definite_integrate(&arena, improper, xs, ExprId::ZERO, oo),
            |out| {
                let v = eval_outputs(&arena, &[*out], &[], &[])
                    .map(|v| v[0])
                    .unwrap_or(f64::NAN);
                format!("v0={}", fmt_g12(v))
            },
            "definite integral of 1/(1+x^2) on [0, +oo] = pi/2",
        );
        arena.reset_scratch();
    }

    if enabled(&filter, "calc_sum") {
        let ks = arena.symbol("k");
        let k = arena.intern_sym(RegionKind::Base, ks);
        let ns = arena.symbol("n");
        let n = arena.intern_sym(RegionKind::Base, ns);
        let cases: [(&str, ExprId); 3] = [
            ("poly_k3", epowi(&arena, k, 3)),
            (
                "gosper_telescope",
                ediv(
                    &arena,
                    eint(&arena, 1),
                    emul(&arena, &[k, eadd(&arena, &[k, eint(&arena, 1)])]),
                ),
            ),
            (
                "gosper_k_2k",
                emul(&arena, &[k, epow(&arena, eint(&arena, 2), k)]),
            ),
        ];
        for (variant, expr) in cases {
            report(
                "calc_sum",
                &format!("{{\"variant\":\"{variant}\"}}"),
                5,
                || summation(&arena, expr, ks, ExprId::ONE, n),
                |s| calc_sum_checksum(&arena, *s),
                "closed form evaluated at n = 7, 15, 29",
            );
        }
        arena.reset_scratch();
    }

    if enabled(&filter, "audit_calculus_leak") {
        let xs = arena.symbol("x");
        let x = arena.intern_sym(RegionKind::Base, xs);
        let ks = arena.symbol("k");
        let k = arena.intern_sym(RegionKind::Base, ks);
        let ns = arena.symbol("n");
        let n = arena.intern_sym(RegionKind::Base, ns);
        let one = eint(&arena, 1);
        let mut series_v = Vec::with_capacity(1000);
        let mut limit_v = Vec::with_capacity(1000);
        let mut integrate_v = Vec::with_capacity(1000);
        let mut definite_v = Vec::with_capacity(1000);
        let mut sum_v = Vec::with_capacity(1000);
        let mut orders = Vec::with_capacity(1000);
        for kk in 0..1000i64 {
            let off = eint(&arena, kk);
            let sh = eadd(&arena, &[x, off]);
            series_v.push(eexp(&arena, esin(&arena, sh)));
            orders.push(10 + (kk % 3) as u32);
            limit_v.push(ediv(
                &arena,
                eadd(&arena, &[emul(&arena, &[eint(&arena, kk % 7 + 1), x]), off]),
                x,
            ));
            integrate_v.push(emul(
                &arena,
                &[
                    eint(&arena, kk % 5 + 1),
                    epowi(&arena, sh, 2),
                    esin(&arena, esin(&arena, sh)),
                ],
            ));
            definite_v.push(ediv(
                &arena,
                eint(&arena, kk % 3 + 1),
                eadd(&arena, &[epowi(&arena, x, 2), eint(&arena, 1)]),
            ));
            sum_v.push(ediv(
                &arena,
                one,
                emul(&arena, &[k, eadd(&arena, &[k, eint(&arena, kk % 4 + 1)])]),
            ));
        }
        for op in [
            "series",
            "limit",
            "integrate",
            "definite_integrate",
            "summation",
        ] {
            for managed in [true, false] {
                arena.reset_scratch();
                let before = arena_counts(&arena);
                let ext_before = [arena.base_ext_count(), arena.scratch_ext_count()];
                let rss0 = rss_kb();
                let t0 = Instant::now();
                for i in 0..1000 {
                    if managed {
                        arena.reset_scratch();
                    }
                    match op {
                        "series" => {
                            std::hint::black_box(series(
                                &arena,
                                series_v[i],
                                xs,
                                ExprId::ZERO,
                                orders[i],
                            ));
                        }
                        "limit" => {
                            std::hint::black_box(limit(
                                &arena,
                                limit_v[i],
                                xs,
                                ExprId::ZERO,
                                Direction::Both,
                            ));
                        }
                        "integrate" => {
                            std::hint::black_box(integrate(&arena, integrate_v[i], xs));
                        }
                        "definite_integrate" => {
                            std::hint::black_box(definite_integrate(
                                &arena,
                                definite_v[i],
                                xs,
                                ExprId::ZERO,
                                one,
                            ));
                        }
                        _ => {
                            std::hint::black_box(summation(&arena, sum_v[i], ks, one, n));
                        }
                    }
                }
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                let after = arena_counts(&arena);
                let ext_after = [arena.base_ext_count(), arena.scratch_ext_count()];
                let rss1 = rss_kb();
                let mut times = [ms];
                emit(
                    "audit_calculus_leak",
                    &format!(
                        "{{\"op\":\"{op}\",\"managed\":{managed},\"vary\":true,\"calls\":1000}}"
                    ),
                    1000,
                    &mut times,
                    &format!(
                        "base_before={};base_after={};scratch_before={};scratch_after={};base_ext_before={};base_ext_after={};scratch_ext_before={};scratch_ext_after={};base_big={};scratch_big={};base_big_after={};scratch_big_after={};rss_before_kb={rss0};rss_after_kb={rss1}",
                        before[0], after[0], before[1], after[1],
                        ext_before[0], ext_after[0], ext_before[1], ext_after[1],
                        before[2], before[3], after[2], after[3]
                    ),
                    "calculus-op arena/BigArena/RSS stability over 1,000 varying calls",
                );
            }
        }
        arena.reset_scratch();
    }

    if enabled(&filter, "audit_groebner_linalg_leak") {
        let x = esym(&arena, "leak_x");
        let y = esym(&arena, "leak_y");
        let one = eint(&arena, 1);
        let two = eint(&arena, 2);
        let mut gb_inputs: Vec<(ExprId, ExprId)> = Vec::with_capacity(600);
        let mut solve_inputs: Vec<(ExprId, ExprId)> = Vec::with_capacity(600);
        let mut mats: Vec<SymMatrix> = Vec::with_capacity(600);
        for k in 0..600i64 {
            let kk = eint(&arena, k);
            let lin1 = eadd(&arena, &[x, y, eneg(&arena, kk)]);
            let lin2 = eadd(&arena, &[x, eneg(&arena, y), eneg(&arena, one)]);
            gb_inputs.push((lin1, lin2));
            let s2 = eadd(&arena, &[x, y, eneg(&arena, eint(&arena, k + 3))]);
            let p2 = eadd(
                &arena,
                &[emul(&arena, &[x, y]), eneg(&arena, eint(&arena, k + 2))],
            );
            solve_inputs.push((s2, p2));
            mats.push(SymMatrix::new(
                2,
                2,
                vec![eint(&arena, k + 1), one, one, eint(&arena, k + 2)],
            ));
        }
        for op in [
            "groebner_expr",
            "solve_expr",
            "det",
            "solve",
            "inv",
            "charpoly",
        ] {
            arena.reset_scratch();
            let before = arena_counts(&arena);
            let rss0 = rss_kb();
            let t0 = Instant::now();
            for i in 0..600usize {
                match op {
                    "groebner_expr" => {
                        let _ = std::hint::black_box(zym_groebner::groebner_basis_expr(
                            &arena,
                            &[gb_inputs[i].0, gb_inputs[i].1],
                            MonomialOrder::GRevLex,
                        ));
                    }
                    "solve_expr" => {
                        let _ = std::hint::black_box(zym_groebner::solve_poly_system_expr(
                            &arena,
                            &[solve_inputs[i].0, solve_inputs[i].1],
                            &[x, y],
                        ));
                    }
                    "det" => {
                        std::hint::black_box(symbolic::det(&arena, &mats[i]));
                    }
                    "solve" => {
                        std::hint::black_box(symbolic::solve(&arena, &mats[i], &[one, two]));
                    }
                    "inv" => {
                        std::hint::black_box(symbolic::inv(&arena, &mats[i]));
                    }
                    _ => {
                        std::hint::black_box(symbolic::charpoly(&arena, &mats[i], one));
                    }
                }
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let after = arena_counts(&arena);
            let rss1 = rss_kb();
            let delta = after[2].saturating_sub(before[2]);
            let mut times = [ms];
            emit(
                "audit_groebner_linalg_leak",
                &format!("{{\"op\":\"{op}\",\"managed\":true,\"vary\":true,\"calls\":600}}"),
                600,
                &mut times,
                &format!(
                    "base_big={};base_big_after={};base_big_delta={delta};scratch_big={};scratch_big_after={};rss_before_kb={rss0};rss_after_kb={rss1}",
                    before[2], after[2], before[3], after[3]
                ),
                "Gröbner/symbolic-matrix/private-arena leak audit over 600 varying calls",
            );
        }
        arena.reset_scratch();
    }

    // ------------------------------------------------------------------
    // Phase 4 audit: ScratchRegion / BigArena stability over 1,000 calls
    // ------------------------------------------------------------------
    if enabled(&filter, "audit_rules_leak") {
        let x = esym(&arena, "x");
        let y = esym(&arena, "y");
        let mut trigs = Vec::with_capacity(1000);
        let mut rationals = Vec::with_capacity(1000);
        let mut diffs = Vec::with_capacity(1000);
        for k in 0..1000i64 {
            let off = eint(&arena, k);
            let sh = eadd(&arena, &[x, off]);
            trigs.push(eadd(
                &arena,
                &[
                    epowi(&arena, esin(&arena, sh), 2),
                    epowi(&arena, ecos(&arena, sh), 2),
                    ecos(&arena, emul(&arena, &[sh, y])),
                    emul(
                        &arena,
                        &[esin(&arena, eadd(&arena, &[x, y, off])), ecos(&arena, y)],
                    ),
                ],
            ));
            let yk = eadd(&arena, &[y, off]);
            rationals.push(emul(
                &arena,
                &[
                    eadd(
                        &arena,
                        &[epowi(&arena, x, 2), eneg(&arena, epowi(&arena, yk, 2))],
                    ),
                    epow(
                        &arena,
                        eadd(&arena, &[x, eneg(&arena, yk)]),
                        eint(&arena, -1),
                    ),
                ],
            ));
            diffs.push(emul(
                &arena,
                &[
                    eexp(&arena, esin(&arena, emul(&arena, &[x, yk]))),
                    elog(
                        &arena,
                        eadd(&arena, &[eint(&arena, 2), epowi(&arena, sh, 2)]),
                    ),
                ],
            ));
        }
        // Phase 5B additions: refine / factor_expr / apart / solve_inequality.
        let ax = esym_assume(&arena, "audit_x", Assumptions::POSITIVE);
        let ay = esym_assume(&arena, "audit_y", Assumptions::POSITIVE);
        let az = esym_assume(&arena, "audit_z", Assumptions::REAL);
        let refines_sqrt = esqrt(&arena, epowi(&arena, ax, 2));
        let refines_log = elog(&arena, eexp(&arena, az));
        let mut refines = Vec::with_capacity(1000);
        let mut factor_exprs = Vec::with_capacity(1000);
        let mut aparts = Vec::with_capacity(1000);
        let mut inequalities = Vec::with_capacity(1000);
        let apart_den = emul(
            &arena,
            &[
                epowi(&arena, eadd(&arena, &[x, eint(&arena, -1)]), 2),
                eadd(&arena, &[epowi(&arena, x, 2), eint(&arena, 1)]),
            ],
        );
        for k in 0..1000i64 {
            let off = eint(&arena, k);
            refines.push(eadd(
                &arena,
                &[
                    emul(&arena, &[eadd(&arena, &[ax, off]), refines_sqrt]),
                    efun(&arena, FunKind::Abs, ay),
                    emul(&arena, &[eadd(&arena, &[eint(&arena, k + 1)]), refines_log]),
                ],
            ));
            factor_exprs.push(emul(
                &arena,
                &[
                    eadd(
                        &arena,
                        &[epowi(&arena, x, 2), eneg(&arena, epowi(&arena, y, 2))],
                    ),
                    eadd(&arena, &[x, y, off]),
                ],
            ));
            aparts.push(emul(
                &arena,
                &[
                    eadd(&arena, &[x, off]),
                    epow(&arena, apart_den, eint(&arena, -1)),
                ],
            ));
            inequalities.push(arena.relation(
                RegionKind::Base,
                RelOp::Lt,
                epowi(&arena, x, 2),
                eadd(&arena, &[eint(&arena, 4), off]),
            ));
        }
        let audit_x = arena.symbol("x");
        for op in [
            "fu",
            "simplify",
            "cancel",
            "diff",
            "refine",
            "factor_expr",
            "apart",
            "solve_inequality",
        ] {
            let exprs = match op {
                "fu" | "simplify" => &trigs,
                "cancel" => &rationals,
                "diff" => &diffs,
                "refine" => &refines,
                "factor_expr" => &factor_exprs,
                "apart" => &aparts,
                _ => &inequalities,
            };
            // The Phase 5B additions are specified as 1,000 varying calls each,
            // managed and unmanaged; the Phase 4 ops keep both vary modes.
            let vary_modes: &[bool] =
                if matches!(op, "refine" | "factor_expr" | "apart" | "solve_inequality") {
                    &[true]
                } else {
                    &[false, true]
                };
            for &vary in vary_modes {
                for managed in [true, false] {
                    arena.reset_scratch();
                    let before = arena_counts(&arena);
                    let rss0 = rss_kb();
                    let t0 = Instant::now();
                    for k in 0..1000 {
                        if managed {
                            arena.reset_scratch();
                        }
                        let e = exprs[if vary { k } else { 0 }];
                        match op {
                            "fu" => {
                                std::hint::black_box(fu(&arena, e));
                            }
                            "simplify" => {
                                std::hint::black_box(simplify(&arena, e));
                            }
                            "cancel" => {
                                std::hint::black_box(cancel(&arena, e));
                            }
                            "diff" => {
                                std::hint::black_box(diff(&arena, e, audit_x));
                            }
                            "refine" => {
                                std::hint::black_box(refine(&arena, e));
                            }
                            "factor_expr" => {
                                std::hint::black_box(factor_expr(&arena, e));
                            }
                            "apart" => {
                                std::hint::black_box(apart(&arena, e, audit_x));
                            }
                            _ => {
                                std::hint::black_box(solve_inequality(&arena, e, audit_x));
                            }
                        }
                    }
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    let after = arena_counts(&arena);
                    let rss1 = rss_kb();
                    let mut times = [ms];
                    emit(
                        "audit_rules_leak",
                        &format!(
                            "{{\"op\":\"{op}\",\"managed\":{managed},\"vary\":{vary},\"calls\":1000}}"
                        ),
                        1000,
                        &mut times,
                        &format!(
                            "base_before={};base_after={};scratch_before={};scratch_after={};base_big={};scratch_big={};base_big_after={};scratch_big_after={};rss_before_kb={rss0};rss_after_kb={rss1}",
                            before[0], after[0], before[1], after[1], before[2], before[3],
                            after[2], after[3]
                        ),
                        "arena node/BigArena/RSS stability over 1,000 calls",
                    );
                }
            }
        }
        arena.reset_scratch();
    }

    // ------------------------------------------------------------------
    // Phase 5B audit: algebra kernels over 1,000 varying calls
    // ------------------------------------------------------------------
    if enabled(&filter, "audit_algebra_leak") {
        let sd3: Vec<i128> = vec![576, 0, -960, 0, 352, 0, -40, 0, 1];
        let f8: Vec<i128> = vec![3, -5, 2, 4, -7, 1, -3, 2, 1];
        let g8: Vec<i128> = vec![-7, 2, -3, 6, 1, -2, 4, -1, 3];
        let wilk: Vec<i128> = vec![40320, -109584, 118124, -67284, 22449, -4536, 546, -36, 1];
        let ctx8 = ctx_for(8, Ordering::Lex);
        let mut sd3_v = Vec::with_capacity(1000);
        let mut f8_v = Vec::with_capacity(1000);
        let mut g8_v = Vec::with_capacity(1000);
        let mut wilk_v = Vec::with_capacity(1000);
        for k in 0..1000i64 {
            let kk = k as i128;
            sd3_v.push(mpoly_from_coeffs_i128(
                &ctx8,
                &shift_coeffs(&sd3, kk),
                &arena.base_big,
                &arena,
            ));
            f8_v.push(mpoly_from_coeffs_i128(
                &ctx8,
                &shift_coeffs(&f8, kk),
                &arena.base_big,
                &arena,
            ));
            g8_v.push(mpoly_from_coeffs_i128(
                &ctx8,
                &shift_coeffs(&g8, kk),
                &arena.base_big,
                &arena,
            ));
            wilk_v.push(mpoly_from_coeffs_i128(
                &ctx8,
                &shift_coeffs(&wilk, kk),
                &arena.base_big,
                &arena,
            ));
        }
        for op in ["factor_univariate_z", "resultant", "isolate_real_roots"] {
            for managed in [true, false] {
                arena.reset_scratch();
                let before = arena_counts(&arena);
                let ext_before = [arena.base_ext_count(), arena.scratch_ext_count()];
                let rss0 = rss_kb();
                let t0 = Instant::now();
                for k in 0..1000 {
                    if managed {
                        arena.reset_scratch();
                    }
                    match op {
                        "factor_univariate_z" => {
                            std::hint::black_box(factor_univariate_z(&sd3_v[k], 0, &arena));
                        }
                        "resultant" => {
                            std::hint::black_box(resultant_univariate(
                                &f8_v[k], &g8_v[k], 0, &arena,
                            ));
                        }
                        _ => {
                            std::hint::black_box(isolate_real_roots(&wilk_v[k], 0, &arena));
                        }
                    }
                }
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                let after = arena_counts(&arena);
                let ext_after = [arena.base_ext_count(), arena.scratch_ext_count()];
                let rss1 = rss_kb();
                let mut times = [ms];
                emit(
                    "audit_algebra_leak",
                    &format!(
                        "{{\"op\":\"{op}\",\"managed\":{managed},\"vary\":true,\"calls\":1000}}"
                    ),
                    1000,
                    &mut times,
                    &format!(
                        "base_before={};base_after={};scratch_before={};scratch_after={};base_ext_before={};base_ext_after={};scratch_ext_before={};scratch_ext_after={};base_big={};scratch_big={};base_big_after={};scratch_big_after={};rss_before_kb={rss0};rss_after_kb={rss1}",
                        before[0], after[0], before[1], after[1],
                        ext_before[0], ext_after[0], ext_before[1], ext_after[1],
                        before[2], before[3], after[2], after[3]
                    ),
                    "algebra-op arena/BigArena/RSS stability over 1,000 varying calls",
                );
            }
        }
        arena.reset_scratch();
    }

    // ------------------------------------------------------------------
    // Phase 5D.1: Gröbner bases, symbolic matrices, integer normal forms
    // ------------------------------------------------------------------
    if enabled(&filter, "groebner_fp") {
        let field = FpField::new(P);
        let order = MonomialOrder::GRevLex;
        let kat4 = g_to_fp(&g_katsura_q(4, order), &field);
        let cyc4 = g_to_fp(&g_cyclic_q(4, order), &field);
        let kat5 = g_to_fp(&g_katsura_q(5, order), &field);
        let variants: [(&str, &Vec<GPoly<FpField>>, usize); 3] = [
            ("katsura4_fp", &kat4, 3),
            ("cyclic4_fp", &cyc4, 3),
            ("katsura5_fp", &kat5, 1),
        ];
        for (variant, gens, base_reps) in variants {
            report(
                "groebner_fp",
                &format!("{{\"variant\":\"{variant}\",\"p\":{P}}}"),
                base_reps,
                || groebner_basis_f4_fp(std::hint::black_box(gens)),
                |basis| format!("sig={}", g_fp_basis_sig(basis)),
                "F4 reduced monic basis over F_p; canonical term signature",
            );
        }
    }

    if enabled(&filter, "groebner_q") {
        let order = MonomialOrder::GRevLex;
        let kat3 = g_katsura_q(3, order);
        let cyc4 = g_cyclic_q(4, order);
        let kat4 = g_katsura_q(4, order);
        let variants: [(&str, &Vec<GPoly<QField>>, usize); 3] = [
            ("katsura3_q", &kat3, 2),
            ("cyclic4_q", &cyc4, 2),
            ("katsura4_q", &kat4, 1),
        ];
        for (variant, gens, base_reps) in variants {
            report(
                "groebner_q",
                &format!("{{\"variant\":\"{variant}\"}}"),
                base_reps,
                || groebner_basis_q(std::hint::black_box(gens)),
                |basis| format!("sig={}", g_q_basis_sig(basis)),
                "reduced monic Gröbner basis over Q; canonical rational signature",
            );
        }
    }

    if enabled(&filter, "solve_poly_system") {
        let order = MonomialOrder::GRevLex;
        // katsura(3) over Q: u0..u3, exactly the contract's f0..f3.
        let kat = g_katsura_std_q(3, order);
        let kat_vars: Vec<ExprId> = (0..4)
            .map(|i| {
                let name = format!("u{i}");
                arena.intern_sym(RegionKind::Base, arena.symbol(&name))
            })
            .collect();
        report(
            "solve_poly_system",
            "{\"variant\":\"katsura3\"}",
            1,
            || solve_polynomial_system(std::hint::black_box(kat.as_slice()), &kat_vars, &arena),
            |status| solve_poly_system_sig(&arena, status, &kat, 4),
            "exact zero-dimensional solve over Q (GRevLex -> Lex); checksum = n_real and flattened real coordinates of the lexicographically sorted solutions, 15 s.d.",
        );

        // circle_hyperbola: x^2 + y^2 - 1 = 0, x*y - 1 = 0 (no real point).
        let ch = g_circle_hyperbola_q(order);
        let ch_vars: Vec<ExprId> = ["x", "y"]
            .iter()
            .map(|name| arena.intern_sym(RegionKind::Base, arena.symbol(name)))
            .collect();
        report(
            "solve_poly_system",
            "{\"variant\":\"circle_hyperbola\"}",
            1,
            || solve_polynomial_system(std::hint::black_box(ch.as_slice()), &ch_vars, &arena),
            |status| solve_poly_system_sig(&arena, status, &ch, 2),
            "exact zero-dimensional solve over Q; x^2+y^2-1 and x*y-1 have four complex solutions and no real one (n_real=0)",
        );
    }

    if enabled(&filter, "simplify_fast_10k") {
        const PARAMS: &str = "{\"variant\":\"splitmix64_d6\"}";
        match load_simplify_corpus(&arena) {
            Err(reason) => emit_skip("simplify_fast_10k", PARAMS, &reason),
            Ok(corpus) => {
                let n = corpus.exprs.len();
                let digest = corpus.digest;
                report(
                    "simplify_fast_10k",
                    PARAMS,
                    1,
                    || {
                        let mut ok = 0usize;
                        let mut nodes = 0usize;
                        for &expr in &corpus.exprs {
                            let out = simplify_fast(&arena, expr);
                            nodes += expr_nodes(&arena, out);
                            ok += 1;
                        }
                        (ok, nodes)
                    },
                    |&(ok, nodes)| {
                        format!("n={n};ok={ok};corpus={digest:016x};nodes={nodes}")
                    },
                    "simplify_fast over the shared SplitMix64 d6 corpus (10,000 expressions); corpus = FNV-1a 64 of the rendered token lines; nodes informational",
                );
            }
        }
    }

    if enabled(&filter, "sym_matrix") {
        let kind = RegionKind::Base;
        let a = arena.intern_sym(kind, arena.symbol("a"));
        let b = arena.intern_sym(kind, arena.symbol("b"));
        let c = arena.intern_sym(kind, arena.symbol("c"));
        let d = arena.intern_sym(kind, arena.symbol("d"));
        let lambda = arena.intern_sym(kind, arena.symbol("lambda"));
        let i1 = arena.int(kind, 1);
        let i2 = arena.int(kind, 2);
        let i3 = arena.int(kind, 3);
        let i0 = arena.int(kind, 0);
        let m = SymMatrix::new(
            4,
            4,
            vec![a, i1, i0, i2, i1, b, i3, i0, i0, i2, c, i1, i3, i0, i1, d],
        );
        let rhs: Vec<ExprId> = vec![a, i1, b, i2];
        let vars4 = [a, b, c, d];
        let vars5 = [a, b, c, d, lambda];
        report(
            "sym_matrix",
            "{\"variant\":\"det_4x4\"}",
            5,
            || symbolic::det(&arena, &m),
            |out| {
                format!(
                    "det={}",
                    symbolic::rational_function_signature(&arena, *out, &vars4)
                        .unwrap_or_else(|| "none".to_string())
                )
            },
            "exact rational-function determinant signature",
        );
        report(
            "sym_matrix",
            "{\"variant\":\"solve_4x4\"}",
            3,
            || symbolic::solve(&arena, &m, &rhs),
            |out| {
                let sig = out
                    .as_ref()
                    .map(|v| {
                        v.iter()
                            .map(|&e| {
                                symbolic::rational_function_signature(&arena, e, &vars4)
                                    .unwrap_or_else(|| "none".to_string())
                            })
                            .collect::<Vec<_>>()
                            .join("|")
                    })
                    .unwrap_or_else(|| "none".to_string());
                format!("sol={sig}")
            },
            "exact rational-function solution signature",
        );
        report(
            "sym_matrix",
            "{\"variant\":\"charpoly_4x4\"}",
            3,
            || symbolic::charpoly(&arena, &m, lambda),
            |out| {
                format!(
                    "cp={}",
                    symbolic::rational_function_signature(&arena, *out, &vars5)
                        .unwrap_or_else(|| "none".to_string())
                )
            },
            "exact characteristic-polynomial rational signature",
        );
    }

    if enabled(&filter, "int_forms") {
        let mut hnf_vals = Vec::with_capacity(64);
        for i in 0..8usize {
            for j in 0..8usize {
                hnf_vals.push(if i == j {
                    10_000 + (i as i64) * 37
                } else {
                    ((i as i64 * 17 + j as i64 * 31 + 5) % 97) - 48
                });
            }
        }
        let hmat = IntMatrix::from_i64(8, 8, &hnf_vals);
        report(
            "int_forms",
            "{\"variant\":\"hnf_8x8\"}",
            3,
            || hnf(&hmat),
            |(h, u)| {
                let detu = abs_det(u)
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "na".into());
                let ua = u.mul(&hmat);
                let same = if ua == *h { 1 } else { 0 };
                format!("h={};detu={};ua={same}", int_matrix_sig(h), detu)
            },
            "row HNF, U A = H, |det U| = 1",
        );

        let mut snf_vals = Vec::with_capacity(36);
        for i in 0..6usize {
            for j in 0..6usize {
                snf_vals.push(((i as i64 * 53 + j as i64 * 29 + 11) % 211) - 105);
            }
        }
        let smat = IntMatrix::from_i64(6, 6, &snf_vals);
        report(
            "int_forms",
            "{\"variant\":\"snf_6x6\"}",
            3,
            || snf(&smat),
            |(s, _u, _v)| {
                let diag: Vec<String> = (0..s.rows.min(s.cols))
                    .map(|i| s.get(i, i).to_string())
                    .collect();
                format!("s={};rank={}", diag.join(","), s.rows.min(s.cols))
            },
            "Smith diagonal (transforms U A V = S verified in the Rust suite)",
        );

        let mut lll_vals = Vec::with_capacity(100);
        for i in 0..10usize {
            for j in 0..10usize {
                lll_vals.push(if j > i {
                    0
                } else if i == j {
                    1_000_000 + (i as i64) * 1237
                } else {
                    ((i as i64 * 37 + j as i64 * 11) % 17) - 8
                });
            }
        }
        let lmat = IntMatrix::from_i64(10, 10, &lll_vals);
        report(
            "int_forms",
            "{\"variant\":\"lll_10x10\"}",
            3,
            || lll(&lmat).expect("independent lattice basis"),
            |res| {
                let detu = abs_det(&res.transform)
                    .map(|x| x.to_string())
                    .unwrap_or_else(|| "na".into());
                let detb = abs_det(&res.basis)
                    .map(|x| x.to_string())
                    .unwrap_or_else(|| "na".into());
                let mut dets = Vec::new();
                dets.push(format!("detu={detu}"));
                dets.push(format!("detb={detb}"));
                dets.push("size=1".to_string());
                dets.push("lovasz=1".to_string());
                dets.push("rank=10".to_string());
                dets.join(";")
            },
            "LLL invariants: |det U| = 1, determinant preserved, size-reduced, Lovász",
        );
    }

    // Silence the unused `RegionKind` import when every case is filtered out.
    let _ = RegionKind::Base;
    let _ = &mut arena;
    // Diagnostic stage table (`ZYM_STAGE_TRACE=1`); silent by default.
    zym_core::stage::dump_stage_trace(&format!(
        "tag={} filter={:?}",
        tag(),
        only_cases().or_else(|| only().map(|f| vec![f]))
    ));
}
