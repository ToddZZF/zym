//! Phase 7B A/B benchmark: interpreter vs AVX2 micro-JIT vs AVX-512 micro-JIT.
//!
//! Run once per thread configuration, e.g.
//!
//! ```text
//! RAYON_NUM_THREADS=1  cargo bench --bench p7b_native_jit
//! RAYON_NUM_THREADS=16 cargo bench --bench p7b_native_jit
//! ```
//!
//! Every measurement uses the public batch entry points (`eval_multi_*`), so
//! the numbers include dispatch, pointer-table construction, Rayon/pool
//! scheduling and the scalar tail — the same path production sessions take.

use std::time::Instant;

use zym_core::{Arena, ExprId, FunKind, RegionKind};
use zym_jit::*;

fn sym(arena: &Arena, name: &str) -> ExprId {
    let s = arena.symbol(name);
    arena.intern_sym(RegionKind::Base, s)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(RegionKind::Base, args)
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(RegionKind::Base, args)
}

fn rat(arena: &Arena, num: i64, den: i64) -> ExprId {
    arena.rat(RegionKind::Base, num, den)
}

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(RegionKind::Base, k, &[x])
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(RegionKind::Base, v)
}

fn powi(arena: &Arena, b: ExprId, k: i64) -> ExprId {
    arena.pow(RegionKind::Base, b, int(arena, k))
}

// ----------------------------------------------------------------------
// Program builders
// ----------------------------------------------------------------------

/// ~50-op mixed real DAG (trig + exp/log + cubic polynomial).
fn medium_expr(arena: &Arena, x: ExprId, y: ExprId) -> ExprId {
    let x2 = powi(arena, x, 2);
    let x3 = powi(arena, x, 3);
    let y2 = powi(arena, y, 2);
    let poly = add(
        arena,
        &[
            mul(arena, &[int(arena, 3), x3]),
            mul(arena, &[int(arena, -2), x2]),
            mul(arena, &[int(arena, 5), x]),
            mul(arena, &[int(arena, 7), y2]),
            int(arena, 11),
        ],
    );
    let trig = fun(arena, FunKind::Sin, x);
    let trig2 = fun(arena, FunKind::Cos, mul(arena, &[x, y]));
    let trig3 = fun(arena, FunKind::Tan, fun(arena, FunKind::Sin, x));
    let e = fun(
        arena,
        FunKind::Exp,
        mul(arena, &[int(arena, -1), powi(arena, y, 2)]),
    );
    let l = fun(
        arena,
        FunKind::Log,
        add(arena, &[int(arena, 1), powi(arena, x, 2)]),
    );
    let s = fun(
        arena,
        FunKind::Sqrt,
        add(arena, &[int(arena, 1), powi(arena, y, 2)]),
    );
    let at = fun(arena, FunKind::Atan, mul(arena, &[x, y]));
    let th = fun(arena, FunKind::Tanh, add(arena, &[x, powi(arena, y, 3)]));
    let ab = fun(arena, FunKind::Abs, mul(arena, &[x, y2]));
    let quad = add(
        arena,
        &[
            mul(arena, &[trig, trig2]),
            mul(arena, &[trig3, e]),
            mul(arena, &[l, s]),
        ],
    );
    let extra = add(
        arena,
        &[
            mul(arena, &[at, th]),
            mul(arena, &[ab, int(arena, 2)]),
            powi(arena, trig, 2),
        ],
    );
    add(arena, &[poly, quad, extra])
}

/// ~1,000-op shared polynomial DAG (degree-5 in six variables).
fn large_poly(arena: &Arena) -> (Vec<ExprId>, ExprId) {
    let nvars = 6usize;
    let vars: Vec<ExprId> = (0..nvars).map(|i| sym(arena, &format!("v{i}"))).collect();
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
                terms.push(mul(arena, &factors));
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
    // Add 300 shared `(v0 + v1 + c_i * v_j)` sums to push the lowered DAG to
    // ~1,000 instructions (the p4_jit_eval large-DAG shape).
    let mut outputs = vec![add(arena, &terms)];
    for i in 0..120usize {
        let extra = mul(arena, &[vars[i % nvars], int(arena, i as i64 + 2)]);
        let shared = add(arena, &[vars[0], vars[1], extra]);
        // Squaring keeps each sum as a distinct sub-DAG so CPE/n-ary
        // flattening cannot collapse the benchmark back to ~500 ops.
        outputs.push(mul(arena, &[shared, shared]));
    }
    (vars, add(arena, &outputs))
}

/// A chain with roughly `4 * iter` instructions, used for compile latency.
fn chain_dag(arena: &Arena, x: ExprId, iter: usize) -> ExprId {
    let mut acc = x;
    for i in 0..iter {
        let xi = add(arena, &[x, int(arena, i as i64 + 2)]);
        let s = fun(arena, FunKind::Sin, xi);
        acc = add(arena, &[acc, mul(arena, &[s, int(arena, i as i64 + 3)])]);
    }
    acc
}

fn rlc_program(arena: &Arena) -> FlatProgram {
    let s_sym = arena.symbol("s");
    let r1_sym = arena.symbol("R1");
    let l_sym = arena.symbol("L");
    let c_sym = arena.symbol("C");
    let s = arena.intern_sym(RegionKind::Base, s_sym);
    let r1 = arena.intern_sym(RegionKind::Base, r1_sym);
    let l = arena.intern_sym(RegionKind::Base, l_sym);
    let c = arena.intern_sym(RegionKind::Base, c_sym);
    let d = add(
        arena,
        &[
            powi(arena, r1, -1),
            powi(arena, mul(arena, &[s, l]), -1),
            mul(arena, &[s, c]),
        ],
    );
    let h = powi(arena, d, -1);
    let d_sq = powi(arena, d, -2);
    let dh_r1 = mul(arena, &[powi(arena, r1, -2), d_sq]);
    let dh_c = mul(arena, &[int(arena, -1), mul(arena, &[s, d_sq])]);
    compile_multi(arena, &[h, dh_r1, dh_c], &[s_sym], &[r1_sym, l_sym, c_sym]).unwrap()
}

fn network20_program(arena: &Arena) -> FlatProgram {
    let s_sym = arena.symbol("s");
    let s = arena.intern_sym(RegionKind::Base, s_sym);
    let terms: Vec<ExprId> = (1..=20)
        .map(|k| powi(arena, add(arena, &[s, int(arena, k)]), -1))
        .collect();
    compile_multi(arena, &[add(arena, &terms)], &[s_sym], &[]).unwrap()
}

fn waveform_program(arena: &Arena) -> FlatProgram {
    let t_sym = arena.symbol("t");
    let a_sym = arena.symbol("a");
    let w_sym = arena.symbol("w");
    let t = arena.intern_sym(RegionKind::Base, t_sym);
    let a = arena.intern_sym(RegionKind::Base, a_sym);
    let w = arena.intern_sym(RegionKind::Base, w_sym);
    let envelope = fun(arena, FunKind::Exp, mul(arena, &[int(arena, -1), a, t]));
    let carrier = add(
        arena,
        &[
            fun(arena, FunKind::Cos, mul(arena, &[w, t])),
            mul(
                arena,
                &[
                    rat(arena, 3, 10),
                    fun(arena, FunKind::Sin, mul(arena, &[w, t])),
                ],
            ),
        ],
    );
    compile_multi(
        arena,
        &[mul(arena, &[envelope, carrier])],
        &[t_sym],
        &[a_sym, w_sym],
    )
    .unwrap()
}

fn transmission_line_program(arena: &Arena) -> FlatProgram {
    let s_sym = arena.symbol("s");
    let tau_sym = arena.symbol("tau");
    let r_sym = arena.symbol("R");
    let c_sym = arena.symbol("C");
    let s = arena.intern_sym(RegionKind::Base, s_sym);
    let tau = arena.intern_sym(RegionKind::Base, tau_sym);
    let r = arena.intern_sym(RegionKind::Base, r_sym);
    let c = arena.intern_sym(RegionKind::Base, c_sym);
    let prop = fun(arena, FunKind::Exp, mul(arena, &[int(arena, -1), s, tau]));
    let load = add(arena, &[int(arena, 1), mul(arena, &[s, r, c])]);
    compile_multi(
        arena,
        &[mul(arena, &[prop, powi(arena, load, -1)])],
        &[s_sym],
        &[tau_sym, r_sym, c_sym],
    )
    .unwrap()
}

fn rc_ladder_program() -> FlatProgram {
    use zym_core::BigArena;
    use zym_linalg::{solve_transfer_function, MnaSystem, SPoly};

    let n = 50usize;
    let big = BigArena::new();
    let mut entries = Vec::new();
    for i in 0..n {
        let mut diag = SPoly::s();
        diag = diag.add(&SPoly::constant(1), &big);
        if i > 0 {
            diag = diag.add(&SPoly::constant(1), &big);
        }
        entries.push((i, i, diag));
        if i + 1 < n {
            entries.push((i, i + 1, SPoly::constant(-1)));
            entries.push((i + 1, i, SPoly::constant(-1)));
        }
    }
    let mut j = vec![SPoly::zero(); n];
    j[0] = SPoly::constant(1);
    let sys = MnaSystem::from_entries(n, entries, j, &big);
    let arena = Arena::new(128);
    let tf = solve_transfer_function(&sys, n - 1, &arena).expect("ladder tf");
    compile_mna_transfer(&tf, &arena, CompileOptions::default())
        .expect("compile ladder")
        .program
}

// ----------------------------------------------------------------------
// Timing
// ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    Interpreter,
    Avx2,
    Avx512,
}

impl Variant {
    fn name(self) -> &'static str {
        match self {
            Self::Interpreter => "interp",
            Self::Avx2 => "avx2",
            Self::Avx512 => "avx512",
        }
    }
}

fn variants() -> Vec<Variant> {
    let mut out = vec![Variant::Interpreter];
    let avx2 =
        std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
    if avx2 {
        out.push(Variant::Avx2);
    }
    if avx2
        && std::arch::is_x86_feature_detected!("avx512f")
        && std::arch::is_x86_feature_detected!("avx512dq")
        && std::arch::is_x86_feature_detected!("avx512vl")
    {
        out.push(Variant::Avx512);
    }
    out
}

fn apply_variant(program: &FlatProgram, complex: bool, variant: Variant) {
    match variant {
        Variant::Interpreter => program.set_native_enabled(false),
        Variant::Avx2 => {
            program.set_native_enabled(true);
            program.set_native_isa(Some(NativeIsa::Avx2));
            let _ = program.prepare_native(complex);
        }
        Variant::Avx512 => {
            program.set_native_enabled(true);
            program.set_native_isa(Some(NativeIsa::Avx512));
            let _ = program.prepare_native(complex);
        }
    }
}

/// ns/point of one evaluation, choosing the repetition count adaptively.
fn time_ns_per_point(n_pts: usize, mut f: impl FnMut()) -> f64 {
    f();
    let t = Instant::now();
    f();
    let once = t.elapsed().as_secs_f64().max(1e-9);
    let runs = ((0.15 / once).ceil() as usize).clamp(1, 64);
    let t = Instant::now();
    for _ in 0..runs {
        f();
    }
    t.elapsed().as_secs_f64() / runs as f64 * 1e9 / n_pts as f64
}

fn threads_label() -> String {
    std::env::var("RAYON_NUM_THREADS").unwrap_or_else(|_| "auto".into())
}

fn print_results(label: &str, n_pts: usize, complex: bool, results: &[(Variant, f64)]) {
    let base = results
        .iter()
        .find(|(v, _)| *v == Variant::Interpreter)
        .map(|(_, ns)| *ns);
    for (variant, ns) in results {
        let speedup = base.map(|b| b / ns).unwrap_or(1.0);
        println!(
            "  {label:<28} n={n_pts:<8} {:>7}   {ns:9.4} ns/pt   {speedup:6.2}x   mode={}",
            variant.name(),
            if complex { "complex" } else { "real" }
        );
    }
}

// ----------------------------------------------------------------------
// Sections
// ----------------------------------------------------------------------

fn bench_real(
    label: &str,
    program: &FlatProgram,
    vars: &[Vec<f64>],
    params: &[f64],
    outs: usize,
    sizes: &[usize],
) {
    for &n in sizes {
        let vars: Vec<Vec<f64>> = vars
            .iter()
            .map(|c| c.iter().copied().take(n).collect())
            .collect();
        let mut out: Vec<Vec<f64>> = vec![vec![0.0f64; n]; outs];
        let mut results = Vec::new();
        for variant in variants() {
            apply_variant(program, false, variant);
            let ns = time_ns_per_point(n, || {
                let cols: Vec<&[f64]> = vars.iter().map(|c| c.as_slice()).collect();
                let mut o: Vec<&mut [f64]> = out.iter_mut().map(|c| c.as_mut_slice()).collect();
                program.eval_multi_real_into(&cols, params, &mut o).unwrap();
            });
            results.push((variant, ns));
        }
        print_results(label, n, false, &results);
    }
}

fn bench_complex(
    label: &str,
    program: &FlatProgram,
    in_re: &[f64],
    in_im: &[f64],
    params: &[f64],
    outs: usize,
    sizes: &[usize],
) {
    for &n in sizes {
        let re = &in_re[..n];
        let im = &in_im[..n];
        let mut ore: Vec<Vec<f64>> = vec![vec![0.0f64; n]; outs];
        let mut oim: Vec<Vec<f64>> = vec![vec![0.0f64; n]; outs];
        let mut results = Vec::new();
        for variant in variants() {
            apply_variant(program, true, variant);
            let ns = time_ns_per_point(n, || {
                let vr: Vec<&[f64]> = vec![re];
                let vi: Vec<&[f64]> = vec![im];
                let mut or_: Vec<&mut [f64]> = ore.iter_mut().map(|c| c.as_mut_slice()).collect();
                let mut oi: Vec<&mut [f64]> = oim.iter_mut().map(|c| c.as_mut_slice()).collect();
                program
                    .eval_multi_complex_soa_real_params_into(&vr, &vi, params, &mut or_, &mut oi)
                    .unwrap();
            });
            results.push((variant, ns));
        }
        print_results(label, n, true, &results);
    }
}

fn bench_complex_no_params(
    label: &str,
    program: &FlatProgram,
    omega: &[f64],
    outs: usize,
    sizes: &[usize],
) {
    for &n in sizes {
        let zeros = vec![0.0f64; n];
        let im = &omega[..n];
        let mut ore: Vec<Vec<f64>> = vec![vec![0.0f64; n]; outs];
        let mut oim: Vec<Vec<f64>> = vec![vec![0.0f64; n]; outs];
        let mut results = Vec::new();
        for variant in variants() {
            apply_variant(program, true, variant);
            let ns = time_ns_per_point(n, || {
                let vr: Vec<&[f64]> = vec![&zeros];
                let vi: Vec<&[f64]> = vec![im];
                let mut or_: Vec<&mut [f64]> = ore.iter_mut().map(|c| c.as_mut_slice()).collect();
                let mut oi: Vec<&mut [f64]> = oim.iter_mut().map(|c| c.as_mut_slice()).collect();
                program
                    .eval_multi_complex_soa_real_params_into(&vr, &vi, &[], &mut or_, &mut oi)
                    .unwrap();
            });
            results.push((variant, ns));
        }
        print_results(label, n, true, &results);
    }
}

fn compile_latency() {
    println!("\n== Compile latency (emit + mmap + mprotect, us) ==");
    let arena = Arena::new(64);
    let x_sym = arena.symbol("x");
    let x = arena.intern_sym(RegionKind::Base, x_sym);
    for &(target, iter) in &[
        (15usize, 3usize),
        (50, 12),
        (100, 25),
        (500, 125),
        (1000, 250),
    ] {
        let expr = chain_dag(&arena, x, iter);
        let program = compile_multi(&arena, &[expr], &[x_sym], &[]).unwrap();
        print!(
            "  target {target:>5} ops (actual {:>5}):",
            program.instrs.len()
        );
        for isa in [NativeIsa::Avx2, NativeIsa::Avx512] {
            if !jit_isa_available(isa) {
                print!("   {:<7} unavailable", isa.name());
                continue;
            }
            let reps = if program.instrs.len() > 500 { 5 } else { 20 };
            let mut best = f64::INFINITY;
            for _ in 0..reps {
                let t = Instant::now();
                let kernel = NativeKernel::compile_with_isa(&program, isa, NativeMode::Real)
                    .unwrap()
                    .unwrap();
                let us = t.elapsed().as_secs_f64() * 1e6;
                best = best.min(us);
                drop(kernel);
            }
            print!("   {:<7} {best:7.2} us", isa.name());
        }
        println!();
    }
}

fn jit_isa_available(isa: NativeIsa) -> bool {
    match isa {
        NativeIsa::Avx2 => {
            std::arch::is_x86_feature_detected!("avx2")
                && std::arch::is_x86_feature_detected!("fma")
        }
        NativeIsa::Avx512 => {
            std::arch::is_x86_feature_detected!("avx512f")
                && std::arch::is_x86_feature_detected!("avx512dq")
                && std::arch::is_x86_feature_detected!("avx512vl")
        }
    }
}

fn main() {
    println!(
        "Phase 7B native micro-JIT A/B (threads={})",
        threads_label()
    );
    println!(
        "cpu: avx2={} avx512={}  auto={:?}",
        jit_isa_available(NativeIsa::Avx2),
        jit_isa_available(NativeIsa::Avx512),
        detect_native_isa()
    );

    let sizes_100k_1m = [100_000usize, 1_000_000];

    println!("\n== 1. 50-stage RC ladder Bode (complex SoA, 102 instrs) ==");
    {
        let program = rc_ladder_program();
        let n = 1_000_000;
        let omega: Vec<f64> = (0..n)
            .map(|i| 10f64.powf(-2.0 + 7.0 * (i as f64) / (n as f64 - 1.0)))
            .collect();
        bench_complex_no_params("rc_ladder50", &program, &omega, 2, &[100_000, 1_000_000]);
    }

    println!("\n== 2. RLC 3-output Bode [H, dH/dR1, dH/dC] (complex SoA) ==");
    {
        let arena = Arena::new(32);
        let program = rlc_program(&arena);
        let n = 1_000_000;
        let re: Vec<f64> = (0..n)
            .map(|i| 10.0 + 1e4 * (i as f64) / (n as f64))
            .collect();
        let im: Vec<f64> = (0..n)
            .map(|i| 1.0 + 5e5 * (i as f64) / (n as f64))
            .collect();
        bench_complex(
            "rlc3_bode",
            &program,
            &re,
            &im,
            &[1e3, 2e-3, 3e-9],
            3,
            &[100_000, 1_000_000],
        );
    }

    println!("\n== 2b. Pure-algebraic real probes ==");
    {
        let arena = Arena::new(32);
        let x = sym(&arena, "x");
        let y = sym(&arena, "y");
        let xy = mul(&arena, &[x, y]);
        let num = add(&arena, &[xy, int(&arena, 1)]);
        let den = arena.sub(RegionKind::Base, x, y);
        let q = mul(&arena, &[num, powi(&arena, den, -1)]);
        let simple =
            compile_multi(&arena, &[q], &[arena.symbol("x"), arena.symbol("y")], &[]).unwrap();
        let n = 1_000_000;
        let xs: Vec<f64> = (0..n)
            .map(|i| 0.1 + 0.9 * (i as f64) / (n as f64))
            .collect();
        let ys: Vec<f64> = (0..n)
            .map(|i| -0.5 + 1.0 * (i as f64) / (n as f64))
            .collect();
        bench_real(
            "rational_simple",
            &simple,
            &[xs.clone(), ys.clone()],
            &[],
            1,
            &[100_000, 1_000_000],
        );

        let xsym = arena.symbol("x");
        let x = arena.intern_sym(RegionKind::Base, xsym);
        let mut poly = int(&arena, 1);
        for k in 1..=12 {
            poly = add(
                &arena,
                &[poly, mul(&arena, &[powi(&arena, x, k), int(&arena, k + 2)])],
            );
        }
        let p12 = compile_multi(&arena, &[poly], &[xsym], &[]).unwrap();
        bench_real("poly12", &p12, &[xs.clone()], &[], 1, &[100_000, 1_000_000]);

        // 20-output Jacobian of sum_k 1/(x+k): pure algebra, ~20 live slots.
        let terms: Vec<ExprId> = (1..=20)
            .map(|k| powi(&arena, add(&arena, &[x, int(&arena, k)]), -1))
            .collect();
        let jac = compile_multi(&arena, &terms, &[xsym], &[]).unwrap();
        bench_real("jacobian20", &jac, &[xs], &[], 20, &[100_000, 1_000_000]);
    }

    println!("\n== 3. Medium ~40-op mixed real DAG ==");
    {
        let arena = Arena::new(32);
        let x = sym(&arena, "x");
        let y = sym(&arena, "y");
        let expr = medium_expr(&arena, x, y);
        let program = compile_multi(
            &arena,
            &[expr],
            &[arena.symbol("x"), arena.symbol("y")],
            &[],
        )
        .unwrap();
        let n = 1_000_000;
        let xs: Vec<f64> = (0..n)
            .map(|i| 0.1 + 0.9 * (i as f64) / (n as f64))
            .collect();
        let ys: Vec<f64> = (0..n)
            .map(|i| -0.5 + 1.0 * (i as f64) / (n as f64))
            .collect();
        bench_real("medium40", &program, &[xs, ys], &[], 1, &sizes_100k_1m);
    }

    println!("\n== 4. Large ~1,000-op shared polynomial DAG ==");
    {
        let arena = Arena::new(128);
        let (vars, expr) = large_poly(&arena);
        let syms: Vec<zym_core::SymbolId> =
            (0..6).map(|i| arena.symbol(&format!("v{i}"))).collect();
        let program = compile_multi(&arena, &[expr], &syms, &[]).unwrap();
        println!(
            "  ({} instructions, {} slots)",
            program.instrs.len(),
            program.num_slots
        );
        let n = 1_000_000;
        let cols: Vec<Vec<f64>> = (0..vars.len())
            .map(|k| {
                (0..n)
                    .map(|i| {
                        let t = i as f64 / n as f64;
                        0.2 + 0.01 * (k as f64) + 0.05 * t
                    })
                    .collect()
            })
            .collect();
        bench_real("large1000", &program, &cols, &[], 1, &sizes_100k_1m);
    }

    println!("\n== 5. High-order 20-branch rational network (complex, 20 live slots) ==");
    {
        let arena = Arena::new(32);
        let program = network20_program(&arena);
        let n = 1_000_000;
        let re: Vec<f64> = (0..n)
            .map(|i| 1.0 + 20.0 * (i as f64) / (n as f64))
            .collect();
        let im: Vec<f64> = (0..n)
            .map(|i| 0.5 + 50.0 * (i as f64) / (n as f64))
            .collect();
        bench_complex(
            "network20",
            &program,
            &re,
            &im,
            &[],
            1,
            &[100_000, 1_000_000],
        );
    }

    println!("\n== 6a. Damped waveform (real) ==");
    {
        let arena = Arena::new(32);
        let program = waveform_program(&arena);
        let n = 1_000_000;
        let t: Vec<f64> = (0..n).map(|i| 2.0 * (i as f64) / (n as f64)).collect();
        bench_real("waveform", &program, &[t], &[1.5, 6.0], 1, &sizes_100k_1m);
    }

    println!("\n== 6b. Complex transmission line ==");
    {
        let arena = Arena::new(32);
        let program = transmission_line_program(&arena);
        let n = 1_000_000;
        let re: Vec<f64> = (0..n)
            .map(|i| 0.1 + 2.0 * (i as f64) / (n as f64))
            .collect();
        let im: Vec<f64> = (0..n)
            .map(|i| 0.1 + 100.0 * (i as f64) / (n as f64))
            .collect();
        bench_complex(
            "txline",
            &program,
            &re,
            &im,
            &[2e-9, 50.0, 1e-12],
            1,
            &sizes_100k_1m,
        );
    }

    compile_latency();

    println!("\n== Raw kernel throughput (single-threaded, no dispatch) ==");
    {
        let arena = Arena::new(32);
        let x = sym(&arena, "x");
        let y = sym(&arena, "y");
        let expr = medium_expr(&arena, x, y);
        let program = compile_multi(
            &arena,
            &[expr],
            &[arena.symbol("x"), arena.symbol("y")],
            &[],
        )
        .unwrap();
        let n = 1_000_000;
        let xs: Vec<f64> = (0..n)
            .map(|i| 0.1 + 0.9 * (i as f64) / (n as f64))
            .collect();
        let ys: Vec<f64> = (0..n)
            .map(|i| -0.5 + 1.0 * (i as f64) / (n as f64))
            .collect();
        let vars: Vec<*const f64> = vec![xs.as_ptr(), ys.as_ptr()];
        let mut out = vec![0.0f64; n];
        let outs: Vec<*mut f64> = vec![out.as_mut_ptr()];
        for isa in [NativeIsa::Avx2, NativeIsa::Avx512] {
            if !jit_isa_available(isa) {
                continue;
            }
            let kernel = NativeKernel::compile_with_isa(&program, isa, NativeMode::Real)
                .unwrap()
                .unwrap();
            let lanes = kernel.lane_width();
            let ns = time_ns_per_point(n, || {
                // SAFETY: the buffers cover n points.
                unsafe { kernel.run_real(&vars, &outs, std::ptr::null(), n / lanes) };
            });
            println!("  raw_medium40 n={n} {:<7} {ns:9.4} ns/pt", isa.name());
        }
    }
}
