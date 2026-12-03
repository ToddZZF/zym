//! Batch C2 circuit-scale benchmark (custom harness; prints exact release
//! numbers instead of criterion statistics).
//!
//! ```bash
//! cargo bench --bench c2_circuit_scale                 # default thread count
//! RAYON_NUM_THREADS=1 cargo bench --bench c2_circuit_scale
//! ```

use std::time::Instant;

use zym_circuit::{
    compile_batch, solve_mna_batch, solve_semi_symbolic, solve_symbolic_guarded,
    stamp::stamp_spoly, stamp::stamp_symbolic, AcPlanOptions, Netlist, NodeId, SemiSymbolicPlan,
    SparseAcPlan, SymbolicSolveOptions, GND,
};
use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_jit::CompileOptions;

const B: RegionKind = RegionKind::Base;

fn best<F: FnMut()>(iters: usize, mut f: F) -> f64 {
    let mut best = f64::INFINITY;
    for _ in 0..iters {
        let start = Instant::now();
        f();
        best = best.min(start.elapsed().as_secs_f64());
    }
    best
}

fn ms(seconds: f64) -> f64 {
    seconds * 1e3
}

fn symbolic_rc(arena: &Arena, stages: usize) -> (Netlist, NodeId, SymbolId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let r = arena.symbol("R");
    let c = arena.symbol("C");
    let s = arena.symbol("s");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    for _ in 0..stages {
        let next = net.add_node();
        net.add_resistor(prev, next, r);
        net.add_capacitor(next, GND, c);
        prev = next;
    }
    (net, prev, s)
}

fn numeric_rc(stages: usize, r: f64, c: f64) -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    for _ in 0..stages {
        let next = net.add_node();
        net.add_resistor(prev, next, r);
        net.add_capacitor(next, GND, c);
        prev = next;
    }
    (net, prev)
}

fn main() {
    let threads = std::env::var("RAYON_NUM_THREADS").unwrap_or_else(|_| "default".into());
    println!("== Batch C2 circuit scale (threads={threads}) ==");

    // ------------------------------------------------------------------
    // Tier 1: symbolic MNA on 7/16-stage RC ladders
    // ------------------------------------------------------------------
    println!("\n-- Tier 1: symbolic MNA --");
    let arena = Arena::new(4);
    for stages in [7usize, 16] {
        let (net, _out, s) = symbolic_rc(&arena, stages);
        let stamp = best(3, || {
            let _ = stamp_symbolic(&arena, &net, s, Default::default()).unwrap();
        });
        let solve = best(3, || {
            let _ =
                solve_symbolic_guarded(&arena, &net, s, SymbolicSolveOptions::default()).unwrap();
        });
        let branch_stamp = best(3, || {
            let _ = stamp_symbolic(&arena, &net, s, zym_circuit::ResistorStamp::Branch).unwrap();
        });
        let branch_solve = best(3, || {
            let _ = solve_symbolic_guarded(
                &arena,
                &net,
                s,
                SymbolicSolveOptions {
                    resistor: zym_circuit::ResistorStamp::Branch,
                },
            )
            .unwrap();
        });
        println!(
            "  {stages:>2}-stage RC: conductance stamp {:.3} ms / solve {:.3} ms | branch stamp {:.3} ms / solve {:.3} ms",
            ms(stamp),
            ms(solve),
            ms(branch_stamp),
            ms(branch_solve)
        );
    }

    // ------------------------------------------------------------------
    // Tier 2: exact semi-symbolic H(s)
    // ------------------------------------------------------------------
    println!("\n-- Tier 2: semi-symbolic exact H(s) --");
    // Unit-normalized component values keep the exact integer coefficients
    // small; unit scaling leaves every transfer function unchanged.
    for stages in [50usize, 100, 200] {
        let (net, out) = numeric_rc(stages, 1.0, 1.0);
        let big = &arena.base_big;
        let stamp = best(3, || {
            let _ = stamp_spoly(&net, big).unwrap();
        });
        let plan = SemiSymbolicPlan::compile(&arena, &net, out, GND).unwrap();
        let plan_time = best(3, || {
            let _ = SemiSymbolicPlan::compile(&arena, &net, out, GND).unwrap();
        });
        // Warm the plan once (it learns the required prime count), then
        // measure the cached re-solve before the repeated full-solve loop so
        // thermal drift does not bias the comparison.
        let first = plan.solve(&arena).unwrap();
        let second = best(5, || {
            let _ = plan.solve(&arena).unwrap();
        });
        let total = best(5, || {
            let _ = solve_semi_symbolic(&arena, &net, out, GND).unwrap();
        });
        println!(
            "  {stages:>3}-stage RC: stamp {:.3} ms, plan {:.3} ms, full solve {:.3} ms, reusable plan solve {:.3} ms ({:.2}x, order {}, fill {})",
            ms(stamp),
            ms(plan_time),
            ms(total),
            ms(second),
            total / second,
            first.order(),
            first.report.fill_markowitz
        );
    }

    // ------------------------------------------------------------------
    // Tier 3: compiled complex AC on 1,000+ devices
    // ------------------------------------------------------------------
    println!("\n-- Tier 3: compiled SparseAcPlan (1,001 elements) --");
    let (big_net, big_out) = numeric_rc(500, 1000.0, 1.0e-9);
    let plan = SparseAcPlan::compile(&big_net, AcPlanOptions::new(big_out, GND)).unwrap();
    let compile = best(3, || {
        let _ = SparseAcPlan::compile(&big_net, AcPlanOptions::new(big_out, GND)).unwrap();
    });
    println!(
        "  plan compile {:.1} ms ({} unknowns, {} slots, fill {})",
        ms(compile),
        plan.unknowns(),
        plan.slots(),
        plan.fill()
    );
    for n_freq in [1000usize, 10_000] {
        let omegas: Vec<f64> = (0..n_freq)
            .map(|i| 1.0 + i as f64 * (1.0e5 / n_freq as f64))
            .collect();
        let elapsed = best(3, || {
            let _ = plan.sweep(&omegas).unwrap();
        });
        println!(
            "  {n_freq:>5} freqs: {:.1} ms total, {:.3} us/freq",
            ms(elapsed),
            elapsed * 1e6 / n_freq as f64
        );
    }
    let n_values = plan.value_count();
    let base: Vec<f64> = big_net
        .elements()
        .iter()
        .map(|e| e.value().as_f64().unwrap_or(0.0))
        .collect();
    let mut corners = Vec::with_capacity(100 * n_values);
    for corner in 0..100usize {
        let factor = 1.0 + 0.001 * corner as f64;
        for &value in &base {
            corners.push(value * factor);
        }
    }
    let omegas: Vec<f64> = (0..1000).map(|i| 1.0 + i as f64 * 100.0).collect();
    let elapsed = best(2, || {
        let _ = plan.sweep_corners(&corners, 100, &omegas).unwrap();
    });
    println!(
        "  100 corners x 1000 freqs (100k LU solves): {:.1} ms, {:.2} us/solve",
        ms(elapsed),
        elapsed * 1e6 / 100_000.0
    );

    // ------------------------------------------------------------------
    // Batch primitives
    // ------------------------------------------------------------------
    println!("\n-- batch primitives --");
    let medium: Vec<Netlist> = (0..1000)
        .map(|i| {
            let (net, _) = numeric_rc(16 - (i % 3), 1000.0, 1.0e-9);
            net
        })
        .collect();
    let s = arena.symbol("s");
    let batch = best(3, || {
        let _ = solve_mna_batch(&arena, &medium, s, SymbolicSolveOptions::default());
    });
    println!("  solve_mna_batch 1000 circuits: {:.1} ms", ms(batch));

    let freq = arena.symbol("s");
    let freq_expr = arena.intern_sym(B, freq);
    let exprs: Vec<ExprId> = (0..1000)
        .map(|i| {
            let k = arena.int(B, (i + 1) as i64);
            let denom = arena.add(B, &[ExprId::ONE, arena.mul(B, &[freq_expr, k])]);
            arena.pow(B, denom, arena.int(B, -1))
        })
        .collect();
    let start = Instant::now();
    let (programs, stats) = compile_batch(&arena, &exprs, &[freq], &[], CompileOptions::default());
    let batch_compile = start.elapsed().as_secs_f64();
    println!(
        "  compile_batch 1000 isomorphic: {:.3} ms, hits {}/{} ({:.2}%), fallbacks {}",
        ms(batch_compile),
        stats.hits,
        stats.total,
        100.0 * stats.hit_rate(),
        stats.fallbacks
    );
    assert!(programs.iter().all(|p| p.is_ok()));
    // Cold baseline: one fresh skeleton cache per expression (no reuse).
    let cold_start = Instant::now();
    for &expr in &exprs {
        let (one, _) = compile_batch(&arena, &[expr], &[freq], &[], CompileOptions::default());
        assert!(one[0].is_ok());
    }
    let cold = cold_start.elapsed().as_secs_f64();
    // Parallel entry point over the same isomorphic batch.
    let par_start = Instant::now();
    let (par, par_stats) = zym_circuit::compile_batch_parallel(
        &arena,
        &exprs,
        &[freq],
        &[],
        CompileOptions::default(),
    );
    let parallel = par_start.elapsed().as_secs_f64();
    assert!(par.iter().all(|p| p.is_ok()));
    println!(
        "  compile_batch cold 1000: {:.1} ms -> warm {:.3} ms ({:.1}x); parallel warm {:.3} ms, hits {:.2}%",
        ms(cold),
        ms(batch_compile),
        cold / batch_compile,
        ms(parallel),
        100.0 * par_stats.hit_rate()
    );

    // 1000 corners x 1024 freqs x 3 outputs.
    let p0 = arena.symbol("p0");
    let p1 = arena.symbol("p1");
    let p1_expr = arena.intern_sym(B, p1);
    let p0_expr = arena.intern_sym(B, p0);
    let denom = arena.add(B, &[ExprId::ONE, arena.mul(B, &[freq_expr, p0_expr])]);
    let h0 = arena.pow(B, denom, arena.int(B, -1));
    let h1 = arena.mul(B, &[p1_expr, h0]);
    let h2 = arena.mul(B, &[p0_expr, h0]);
    let program = zym_jit::compile_multi(&arena, &[h0, h1, h2], &[freq], &[p0, p1]).unwrap();
    let n_corners = 1000usize;
    let n_freq = 1024usize;
    let s_re = vec![0.0f64; n_freq];
    let s_im: Vec<f64> = (0..n_freq).map(|i| 1.0 + i as f64).collect();
    let grid: Vec<f64> = (0..n_corners)
        .flat_map(|c| [1e-4 * (c + 1) as f64, 1.0 + c as f64])
        .collect();
    let mut outs_re = vec![vec![0.0f64; n_corners * n_freq]; 3];
    let mut outs_im = vec![vec![0.0f64; n_corners * n_freq]; 3];
    let start = Instant::now();
    {
        let mut a: Vec<&mut [f64]> = outs_re.iter_mut().map(|v| v.as_mut_slice()).collect();
        let mut b: Vec<&mut [f64]> = outs_im.iter_mut().map(|v| v.as_mut_slice()).collect();
        zym_circuit::sweep_param_grid_complex_soa(
            &program,
            &[s_re.as_slice()],
            &[s_im.as_slice()],
            &grid,
            n_corners,
            &mut a,
            &mut b,
        )
        .unwrap();
    }
    let grid_time = start.elapsed().as_secs_f64();
    println!(
        "  sweep_param_grid 1000 corners x 1024 freqs x 3 outs: {:.1} ms ({:.2} M point-outputs/s)",
        ms(grid_time),
        (n_corners * n_freq * 3) as f64 / grid_time / 1e6
    );
}
