//! Compiled batch primitives: parallel solving, skeleton-cached compilation and the
//! multi-corner parameter grid.

use zym_circuit::{
    compile_batch, solve_mna_batch, solve_semi_symbolic_batch, sweep_param_grid_complex_soa,
    sweep_param_grid_real, Netlist, NodeId, GND,
};
use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_jit::{CompileConfig, FlatProgram};

const B: RegionKind = RegionKind::Base;

fn arena() -> Arena {
    Arena::new(2)
}

fn rc_net(arena: &Arena, r: i64, c: (i64, i64)) -> Netlist {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    let _ = arena;
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, r);
    net.add_capacitor(out, GND, c);
    net
}

#[test]
fn solve_batch_matches_single() {
    let arena = arena();
    let freq = arena.symbol("s");
    let nets: Vec<Netlist> = (0..100)
        .map(|i| rc_net(&arena, 100 + i as i64, (1, 1_000_000)))
        .collect();
    let batch = solve_mna_batch(&arena, &nets, freq, Default::default());
    assert_eq!(batch.len(), nets.len());
    for (i, result) in batch.into_iter().enumerate() {
        let single = zym_circuit::solve_symbolic(&arena, &nets[i], freq, Default::default())
            .expect("single");
        assert_eq!(result.expect("batch"), single);
    }
}

#[test]
fn solve_batch_leaves_no_scratch_nodes() {
    let arena = arena();
    let freq = arena.symbol("s");
    let nets: Vec<Netlist> = (0..1000)
        .map(|i| rc_net(&arena, 100 + i as i64, (1, 1_000_000)))
        .collect();
    let before_nodes = arena.scratch_node_count();
    let before_children = arena.scratch_children_count();
    let before_ext = arena.scratch_ext_count();
    let results = solve_mna_batch(&arena, &nets, freq, Default::default());
    assert_eq!(results.len(), nets.len());
    assert!(results.iter().all(|r| r.is_ok()));
    // Every solver works in a pooled private arena; the caller's scratch
    // region must be byte-for-byte untouched after 1,000 parallel solves.
    assert_eq!(arena.scratch_node_count(), before_nodes);
    assert_eq!(arena.scratch_children_count(), before_children);
    assert_eq!(arena.scratch_ext_count(), before_ext);
}

#[test]
fn semi_symbolic_batch_matches_single() {
    let arena = arena();
    let nets: Vec<Netlist> = (0..20)
        .map(|i| rc_net(&arena, 100 + i as i64, (1, 1_000_000)))
        .collect();
    let batch = solve_semi_symbolic_batch(&arena, &nets, NodeId(2), GND);
    for (i, result) in batch.into_iter().enumerate() {
        let single =
            zym_circuit::solve_semi_symbolic(&arena, &nets[i], NodeId(2), GND).expect("single");
        let result = result.expect("batch");
        assert_eq!(result.numer, single.numer);
        assert_eq!(result.denom, single.denom);
    }
}

fn isomorphic_exprs(arena: &Arena, s: SymbolId, n: usize) -> Vec<ExprId> {
    let s_expr = arena.intern_sym(B, s);
    (0..n)
        .map(|i| {
            let coeff = arena.int(B, (i + 1) as i64);
            let denom = arena.add(B, &[ExprId::ONE, arena.mul(B, &[s_expr, coeff])]);
            let minus_one = arena.int(B, -1);
            arena.pow(B, denom, minus_one)
        })
        .collect()
}

#[test]
fn compile_batch_reuses_skeleton_templates() {
    let arena = arena();
    let s = arena.symbol("s");
    let exprs = isomorphic_exprs(&arena, s, 1000);
    let (programs, stats) = compile_batch(&arena, &exprs, &[s], &[], CompileConfig::default());
    assert_eq!(programs.len(), 1000);
    assert!(
        stats.hit_rate() > 0.99,
        "hit rate {} (hits={}, misses={}, fallbacks={})",
        stats.hit_rate(),
        stats.hits,
        stats.misses,
        stats.fallbacks
    );
    // Evaluate a sample and compare with 1/(1 + s*K), s = j*1.
    for &i in &[0usize, 1, 17, 499, 999] {
        let program = programs[i].as_ref().expect("compile").program();
        let mut out = [[0.0, 0.0]];
        let mut scratch = vec![[0.0, 0.0]; program.scratch_len()];
        program
            .eval_complex_with_params(&[[0.0, 1.0]], &[], &mut out, &mut scratch)
            .expect("eval");
        let k = (i + 1) as f64;
        let den = [1.0, k];
        let expected = [
            den[0] / (den[0] * den[0] + den[1] * den[1]),
            -den[1] / (den[0] * den[0] + den[1] * den[1]),
        ];
        assert!((out[0][0] - expected[0]).abs() < 1e-15);
        assert!((out[0][1] - expected[1]).abs() < 1e-15);
    }
}

#[test]
fn compile_batch_with_symbolic_params_hits_cache() {
    let arena = arena();
    let s = arena.symbol("s");
    let p = arena.symbol("p");
    let s_expr = arena.intern_sym(B, s);
    let p_expr = arena.intern_sym(B, p);
    let exprs: Vec<ExprId> = (0..1000)
        .map(|i| {
            let k = arena.int(B, (i + 1) as i64);
            let coeff = arena.mul(B, &[p_expr, k]);
            let denom = arena.add(B, &[ExprId::ONE, arena.mul(B, &[s_expr, coeff])]);
            arena.pow(B, denom, arena.int(B, -1))
        })
        .collect();
    let (programs, stats) = compile_batch(&arena, &exprs, &[s], &[p], CompileConfig::default());
    assert!(programs.iter().all(|p| p.is_ok()));
    assert!(
        stats.hit_rate() > 0.99,
        "hits={} misses={} fallbacks={}",
        stats.hits,
        stats.misses,
        stats.fallbacks
    );
}

#[test]
fn sweep_param_grid_complex_matches_per_corner_loop() {
    let arena = arena();
    let s = arena.symbol("s");
    let p0 = arena.symbol("p0");
    let p1 = arena.symbol("p1");
    let s_expr = arena.intern_sym(B, s);
    let p0_expr = arena.intern_sym(B, p0);
    let p1_expr = arena.intern_sym(B, p1);
    let denom = arena.add(B, &[ExprId::ONE, arena.mul(B, &[s_expr, p0_expr])]);
    let h0 = arena.pow(B, denom, arena.int(B, -1));
    let h1 = arena.mul(B, &[p1_expr, h0]);
    let program: FlatProgram =
        zym_jit::compile_multi(&arena, &[h0, h1], &[s], &[p0, p1]).expect("compile");

    let n_freq = 64usize;
    let n_corners = 100usize;
    let omegas: Vec<f64> = (0..n_freq).map(|i| 10.0 + i as f64 * 10.0).collect();
    let s_re: Vec<f64> = vec![0.0; n_freq];
    let s_im: Vec<f64> = omegas.clone();
    let grid: Vec<f64> = (0..n_corners)
        .flat_map(|c| [0.001 * (c + 1) as f64, 2.0 + c as f64])
        .collect();

    let mut out_re = vec![vec![0.0f64; n_corners * n_freq]; 2];
    let mut out_im = vec![vec![0.0f64; n_corners * n_freq]; 2];
    {
        let mut a: Vec<&mut [f64]> = out_re.iter_mut().map(|v| v.as_mut_slice()).collect();
        let mut b: Vec<&mut [f64]> = out_im.iter_mut().map(|v| v.as_mut_slice()).collect();
        sweep_param_grid_complex_soa(
            &program,
            &[s_re.as_slice()],
            &[s_im.as_slice()],
            &grid,
            n_corners,
            &mut a,
            &mut b,
        )
        .expect("grid");
    }
    // Per-corner reference using the same kernel.
    for corner in 0..n_corners {
        let params = &grid[corner * 2..(corner + 1) * 2];
        let mut r = vec![vec![0.0f64; n_freq]; 2];
        let mut i = vec![vec![0.0f64; n_freq]; 2];
        let mut a: Vec<&mut [f64]> = r.iter_mut().map(|v| v.as_mut_slice()).collect();
        let mut b: Vec<&mut [f64]> = i.iter_mut().map(|v| v.as_mut_slice()).collect();
        program
            .eval_multi_complex_soa_real_params_into(
                &[s_re.as_slice()],
                &[s_im.as_slice()],
                params,
                &mut a,
                &mut b,
            )
            .expect("corner");
        for k in 0..2 {
            for f in 0..n_freq {
                assert_eq!(out_re[k][corner * n_freq + f], r[k][f]);
                assert_eq!(out_im[k][corner * n_freq + f], i[k][f]);
            }
        }
    }
}

#[test]
fn sweep_param_grid_real_matches_per_corner_loop() {
    let arena = arena();
    let x = arena.symbol("x");
    let a = arena.symbol("a");
    let x_expr = arena.intern_sym(B, x);
    let a_expr = arena.intern_sym(B, a);
    // out = a*x + 1
    let out = arena.add(B, &[arena.mul(B, &[a_expr, x_expr]), ExprId::ONE]);
    let program = zym_jit::compile_multi(&arena, &[out], &[x], &[a]).expect("compile");
    let n_freq = 32usize;
    let n_corners = 20usize;
    let xs: Vec<f64> = (0..n_freq).map(|i| i as f64).collect();
    let grid: Vec<f64> = (0..n_corners).map(|c| c as f64 + 0.5).collect();
    let mut outs = vec![vec![0.0f64; n_corners * n_freq]];
    {
        let mut a: Vec<&mut [f64]> = outs.iter_mut().map(|v| v.as_mut_slice()).collect();
        sweep_param_grid_real(&program, &[xs.as_slice()], &grid, n_corners, &mut a).expect("grid");
    }
    for corner in 0..n_corners {
        let a = grid[corner];
        for f in 0..n_freq {
            assert_eq!(outs[0][corner * n_freq + f], a * xs[f] + 1.0);
        }
    }
}
