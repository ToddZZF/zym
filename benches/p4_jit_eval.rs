//! Phase 4A benchmark: FlatProgram compilation and evaluation throughput.
//!
//! Prints compile time, instruction/slot counts, Gevals/s and ns/point for:
//!
//! 1. a ~50-op medium expression (trig + polynomial) at
//!    `n_pts = 16, 1024, 65536, 1_000_000` — scalar, AVX2/FMA 1t, AVX2/FMA 16t,
//!    plus the WGSL F32 GPU tier when a hardware adapter exists;
//! 2. a ~1,000-op multi-output DAG with a shared Fateman-style expansion,
//!    showing CPE and slot-reuse impact;
//! 3. a 50-stage RC-ladder MNA transfer function Bode sweep over 100,000
//!    frequency points.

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

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(RegionKind::Base, k, &[x])
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(RegionKind::Base, v)
}

fn powi(arena: &Arena, b: ExprId, k: i64) -> ExprId {
    let e = int(arena, k);
    arena.pow(RegionKind::Base, b, e)
}

/// ~50-op medium expression: trig, exp/log, and a cubic polynomial.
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

fn time_runs(runs: usize, mut f: impl FnMut()) -> f64 {
    f(); // warm up
    let t = Instant::now();
    for _ in 0..runs {
        f();
    }
    t.elapsed().as_secs_f64() / runs as f64
}

fn report(label: &str, n_pts: usize, secs: f64, total_evals: f64) {
    if secs <= 0.0 {
        println!("  {label:<22} {n_pts:>9} pts   (below timer resolution)");
        return;
    }
    let ns = secs * 1e9 / total_evals;
    let gev = total_evals / secs / 1e9;
    println!("  {label:<22} {n_pts:>9} pts   {gev:8.2} Gevals/s   {ns:8.3} ns/point");
}

fn medium_bench() {
    println!("== Medium expression (~50 ops, trig + polynomial) ==");
    let arena = Arena::new(64);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let expr = medium_expr(&arena, x, y);
    let t0 = Instant::now();
    let program = compile(&arena, &[x, y], &[expr], CompileOptions::default()).unwrap();
    let compile_ms = t0.elapsed().as_secs_f64() * 1e3;
    println!(
        "  compile {compile_ms:.3} ms   instrs {}   slots {}   inputs {}",
        program.instrs.len(),
        program.num_slots,
        program.n_inputs
    );

    let pool16 = rayon::ThreadPoolBuilder::new().num_threads(16).build().ok();

    for &n_pts in &[16usize, 1024, 65_536, 1_000_000] {
        let xs: Vec<f64> = (0..n_pts)
            .map(|i| 0.2 + 0.5 * ((i % 97) as f64) / 97.0)
            .collect();
        let ys: Vec<f64> = (0..n_pts)
            .map(|i| 0.3 + 0.4 * ((i % 89) as f64) / 89.0)
            .collect();
        let mut out = vec![0.0f64; n_pts];
        let incols: Vec<&[f64]> = vec![xs.as_slice(), ys.as_slice()];
        let runs = if n_pts >= 1_000_000 { 3 } else { 20 };

        // Tier-0 scalar reference at every batch size.
        let mut scratch = vec![0.0f64; program.scratch_len()];
        let mut point_in = vec![0.0f64; 2];
        let mut point_out = [0.0f64; 1];
        let scalar_runs = if n_pts >= 1_000_000 { 1 } else { runs };
        let secs = time_runs(scalar_runs, || {
            for p in 0..n_pts {
                point_in[0] = xs[p];
                point_in[1] = ys[p];
                eval_scalar(&program, &point_in, &mut point_out, &mut scratch).unwrap();
                out[p] = point_out[0];
            }
        });
        report("scalar (tier 0)", n_pts, secs, n_pts as f64);

        let secs = time_runs(runs, || {
            let mut cols: Vec<&mut [f64]> = vec![out.as_mut_slice()];
            eval_batch_8lane(&program, &incols, &mut cols).unwrap();
        });
        report("simd 8-lane 1t", n_pts, secs, n_pts as f64);

        if let Some(pool) = &pool16 {
            let secs = time_runs(runs, || {
                pool.install(|| {
                    let mut cols: Vec<&mut [f64]> = vec![out.as_mut_slice()];
                    eval_batch(&program, &incols, &mut cols).unwrap();
                });
            });
            report("simd 8-lane 16t", n_pts, secs, n_pts as f64);
        }

        {
            use zym_gpu::GpuContext;
            let ctx = GpuContext::new();
            if ctx.is_hardware() {
                if let Ok(gpu) = CompiledGpuEval::new(&ctx, &program, WgslProfile::F32) {
                    let secs = time_runs(runs, || {
                        let mut cols: Vec<&mut [f64]> = vec![out.as_mut_slice()];
                        gpu.eval_f64(&ctx, &incols, &mut cols).unwrap();
                    });
                    report("wgsl f32 gpu", n_pts, secs, n_pts as f64);
                }
            } else {
                println!(
                    "  {:<22} {n_pts:>9} pts   skipped (no hardware adapter)",
                    "wgsl f32 gpu"
                );
            }
        }
    }
    println!();
}

/// Expanded degree-6 polynomial in 4 variables: 84 monomials, plus 300 shared
/// `(x1 + x2)` sums so CPE has repeated operand pairs to eliminate.
fn large_dag(arena: &Arena) -> (Vec<ExprId>, Vec<ExprId>) {
    let nvars = 6usize;
    let vars: Vec<ExprId> = (0..nvars).map(|i| sym(arena, &format!("v{i}"))).collect();
    let mut terms = Vec::new();
    // All monomials of total degree 5 in 6 variables: C(10, 5) = 252 terms.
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
    let poly = add(arena, &terms);
    let mut outputs = vec![poly];
    // 300 distinct `(v0 + v1 + c_i * v_j)` sums: every pair shares the
    // `(v0, v1)` operand pair, which is exactly what CPE promotes.
    for i in 0..300usize {
        let extra = mul(arena, &[vars[i % nvars], int(arena, i as i64 + 2)]);
        outputs.push(add(arena, &[vars[0], vars[1], extra]));
    }
    (vars, outputs)
}

fn large_bench() {
    println!("== Large expanded polynomial DAG (~1,000 ops, multi-output) ==");
    let arena = Arena::new(64);
    let (inputs, outputs) = large_dag(&arena);
    // Unique reachable DAG nodes (the pre-lowering "ops" count).
    let dag_nodes = {
        let mut seen = std::collections::HashSet::new();
        let mut stack: Vec<ExprId> = outputs.clone();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            stack.extend_from_slice(arena.children(id));
        }
        seen.len()
    };
    println!(
        "  DAG: {dag_nodes} unique nodes, {} inputs, {} outputs",
        inputs.len(),
        outputs.len()
    );
    let variants = [
        ("cpe+fma+reuse", CompileOptions::default()),
        (
            "no-cpe",
            CompileOptions {
                enable_cpe: false,
                ..CompileOptions::default()
            },
        ),
        (
            "no-reuse",
            CompileOptions {
                enable_slot_reuse: false,
                ..CompileOptions::default()
            },
        ),
        ("scalar-only", CompileOptions::scalar_only()),
    ];
    for (label, opts) in variants {
        let t0 = Instant::now();
        let program = compile(&arena, &inputs, &outputs, opts).unwrap();
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        println!(
            "  {label:<16} compile {ms:7.3} ms   instrs {:5}   slots {:5}   outputs {:4}",
            program.instrs.len(),
            program.num_slots,
            program.output_slots.len()
        );
    }
    println!();
}

fn mna_bench() {
    use zym_core::BigArena;
    use zym_linalg::{solve_transfer_function, MnaSystem, SPoly};

    // Phase 4A polish record: the scalar `eval_complex` loop measured 33.0 ms
    // (331 ns/pt) for this sweep; the vectorized SoA complex kernel measures
    // ~3.2 ms (32 ns/pt), against a target of < 4 ms.
    println!("== 50-stage RC ladder MNA transfer function, 100,000 Bode points ==");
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
    let t0 = Instant::now();
    let tf = solve_transfer_function(&sys, n - 1, &arena).expect("ladder transfer function");
    let solve_ms = t0.elapsed().as_secs_f64() * 1e3;
    let t0 = Instant::now();
    let compiled = compile_mna_transfer(&tf, &arena, CompileOptions::default()).unwrap();
    let compile_us = t0.elapsed().as_secs_f64() * 1e6;
    println!(
        "  solve {solve_ms:.2} ms   jit {compile_us:.1} us   degrees {}/{}   instrs {}   slots {}",
        compiled.num_degree,
        compiled.den_degree,
        compiled.program.instrs.len(),
        compiled.program.num_slots
    );

    const N_FREQ: usize = 100_000;
    let freqs: Vec<f64> = (0..N_FREQ)
        .map(|i| 10f64.powf(-2.0 + 7.0 * (i as f64) / (N_FREQ as f64 - 1.0)))
        .collect();
    let t0 = Instant::now();
    let sweep = eval_bode_sweep(&tf, &arena, &freqs).unwrap();
    let secs = t0.elapsed().as_secs_f64();
    let dc = sweep[0];
    println!(
        "  sweep {N_FREQ} points in {:.2} ms   {:.3} ns/point   H(10^-2 Hz) = {:.4}{:+.4}j",
        secs * 1e3,
        secs * 1e9 / N_FREQ as f64,
        dc[0],
        dc[1]
    );
    println!();
}

fn main() {
    println!("Zym Phase 4A — Flat SSA JIT evaluation");
    println!("SIMD kernel: {}", simd_kernel_name());
    println!();
    medium_bench();
    large_bench();
    mna_bench();
}
