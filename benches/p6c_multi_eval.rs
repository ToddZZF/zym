//! Phase 6C.1 microbenchmark: fused multi-output `[H, dH/dR1, dH/dC]` complex
//! Bode sweeps over a parallel RLC tank.
//!
//! Measured:
//!
//! 1. three separate single-output parameterised evaluations vs one fused
//!    multi-output evaluation (shared `D` / `D^-2` computed once);
//! 2. the AoS `complex128` tiled adapter vs the SoA planes directly;
//! 3. the persistent spin pool vs the serial path, for the 1-thread / 16-thread
//!    gate (`RAYON_NUM_THREADS=1 cargo bench --bench p6c_multi_eval`).
//!
//! Run from the workspace root:
//!
//! ```text
//! cargo bench --bench p6c_multi_eval
//! RAYON_NUM_THREADS=1 cargo bench --bench p6c_multi_eval
//! RAYON_NUM_THREADS=16 cargo bench --bench p6c_multi_eval
//! ```

use std::time::Instant;

use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_jit::{compile_multi, FlatProgram};

const B: RegionKind = RegionKind::Base;

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn recip(arena: &Arena, x: ExprId) -> ExprId {
    arena.pow(B, x, int(arena, -1))
}

fn powi(arena: &Arena, x: ExprId, k: i64) -> ExprId {
    arena.pow(B, x, int(arena, k))
}

fn mul(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.mul(B, xs)
}

fn add(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.add(B, xs)
}

fn best_of<F: FnMut()>(iters: u32, mut f: F) -> f64 {
    let mut best = f64::INFINITY;
    for _ in 0..3 {
        let start = Instant::now();
        for _ in 0..iters {
            f();
        }
        best = best.min(start.elapsed().as_secs_f64() / iters as f64);
    }
    best
}

fn ms(secs: f64) -> String {
    format!("{:>8.3} ms", secs * 1e3)
}

fn max_rel(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(&x, &y)| {
            let scale = x.abs().max(y.abs()).max(1.0);
            (x - y).abs() / scale
        })
        .fold(0.0f64, f64::max)
}

struct Rlc {
    s: SymbolId,
    r1: SymbolId,
    l: SymbolId,
    c: SymbolId,
    h: ExprId,
    dh_r1: ExprId,
    dh_c: ExprId,
}

fn parallel_rlc(arena: &Arena) -> Rlc {
    let s = arena.symbol("s");
    let r1 = arena.symbol("R1");
    let l = arena.symbol("L");
    let c = arena.symbol("C");
    let s_x = arena.intern_sym(B, s);
    let r1_x = arena.intern_sym(B, r1);
    let l_x = arena.intern_sym(B, l);
    let c_x = arena.intern_sym(B, c);

    // D = 1/R1 + 1/(sL) + sC,  H = 1/D,
    // dH/dR1 = R1^-2 D^-2,      dH/dC = -s D^-2.
    let d = add(
        arena,
        &[
            recip(arena, r1_x),
            recip(arena, mul(arena, &[s_x, l_x])),
            mul(arena, &[s_x, c_x]),
        ],
    );
    let h = recip(arena, d);
    let d_sq = powi(arena, d, -2);
    let dh_r1 = mul(arena, &[powi(arena, r1_x, -2), d_sq]);
    let dh_c = arena.neg(B, mul(arena, &[s_x, d_sq]));
    Rlc {
        s,
        r1,
        l,
        c,
        h,
        dh_r1,
        dh_c,
    }
}

const PTS: usize = 100_000;

/// Three-output flattened destination planes.
struct Outs {
    re: Vec<Vec<f64>>,
    im: Vec<Vec<f64>>,
}

impl Outs {
    fn new(n: usize) -> Self {
        Self {
            re: (0..3).map(|_| vec![0.0f64; n]).collect(),
            im: (0..3).map(|_| vec![0.0f64; n]).collect(),
        }
    }
}

/// Evaluates `program`'s `K` outputs into planes `base..base + K` of `outs`.
fn eval_soa(
    program: &FlatProgram,
    s_re: &[f64],
    s_im: &[f64],
    params: &[f64],
    outs: &mut Outs,
    base: usize,
) {
    let k = program.n_outputs();
    let vars_re: [&[f64]; 1] = [s_re];
    let vars_im: [&[f64]; 1] = [s_im];
    let mut re_refs: Vec<&mut [f64]> = outs.re[base..base + k]
        .iter_mut()
        .map(|o| o.as_mut_slice())
        .collect();
    let mut im_refs: Vec<&mut [f64]> = outs.im[base..base + k]
        .iter_mut()
        .map(|o| o.as_mut_slice())
        .collect();
    program
        .eval_multi_complex_soa_real_params_into(
            &vars_re,
            &vars_im,
            params,
            &mut re_refs,
            &mut im_refs,
        )
        .unwrap();
}

fn eval_aos(program: &FlatProgram, s_aos: &[[f64; 2]], params: &[f64], outs: &mut [Vec<[f64; 2]>]) {
    let vars: [&[[f64; 2]]; 1] = [s_aos];
    let mut refs: Vec<&mut [[f64; 2]]> = outs.iter_mut().map(|o| o.as_mut_slice()).collect();
    program
        .eval_multi_complex_aos_into(&vars, params, &mut refs)
        .unwrap();
}

fn main() {
    println!("Phase 6C.1 multi-output JIT evaluation");
    println!("======================================");
    let threads = std::env::var("RAYON_NUM_THREADS").unwrap_or_else(|_| "auto".into());
    println!(
        "  RAYON_NUM_THREADS={threads}   n_pts={PTS}   kernel={}",
        zym_jit::simd_kernel_name()
    );

    let arena = Arena::new(16);
    let rlc = parallel_rlc(&arena);
    let fused = compile_multi(
        &arena,
        &[rlc.h, rlc.dh_r1, rlc.dh_c],
        &[rlc.s],
        &[rlc.r1, rlc.l, rlc.c],
    )
    .unwrap();
    let h_only = compile_multi(&arena, &[rlc.h], &[rlc.s], &[rlc.r1, rlc.l, rlc.c]).unwrap();
    let r1_only = compile_multi(&arena, &[rlc.dh_r1], &[rlc.s], &[rlc.r1, rlc.l, rlc.c]).unwrap();
    let c_only = compile_multi(&arena, &[rlc.dh_c], &[rlc.s], &[rlc.r1, rlc.l, rlc.c]).unwrap();

    let separate_instrs = h_only.ssa_count() + r1_only.ssa_count() + c_only.ssa_count();
    println!(
        "  fused instrs: {}   separate: {} (H {} + dH/dR1 {} + dH/dC {})   saved: {} ({:.0}%)",
        fused.ssa_count(),
        separate_instrs,
        h_only.ssa_count(),
        r1_only.ssa_count(),
        c_only.ssa_count(),
        separate_instrs - fused.ssa_count(),
        100.0 * (separate_instrs - fused.ssa_count()) as f64 / separate_instrs as f64
    );
    println!(
        "  slots: {}   vars: {}   params: {}   outputs: {}",
        fused.num_slots,
        fused.n_vars(),
        fused.n_params(),
        fused.n_outputs()
    );
    println!();

    // ------------------------------------------------------------------
    // Sweep inputs: s = j*omega over a 100k-point log grid.
    // ------------------------------------------------------------------
    let s_re = vec![0.0f64; PTS];
    let s_im: Vec<f64> = (0..PTS)
        .map(|i| std::f64::consts::TAU * 10.0 * 1.000_13f64.powi(i as i32))
        .collect();
    let s_aos: Vec<[f64; 2]> = (0..PTS).map(|i| [s_re[i], s_im[i]]).collect();
    let params = [22.0f64, 4.7e-3, 2.2e-6];

    // ------------------------------------------------------------------
    // 1. Three separate single-output evaluations vs one fused evaluation.
    // ------------------------------------------------------------------
    let mut fused_out = Outs::new(PTS);
    let mut sep_out = Outs::new(PTS);
    // Three separate single-output programmes, each writing its own plane:
    // identical kernels and params mechanism, only the fusion differs.
    let separate_secs = best_of(20, || {
        eval_soa(&h_only, &s_re, &s_im, &params, &mut sep_out, 0);
        eval_soa(&r1_only, &s_re, &s_im, &params, &mut sep_out, 1);
        eval_soa(&c_only, &s_re, &s_im, &params, &mut sep_out, 2);
    });
    let fused_secs = best_of(20, || {
        eval_soa(&fused, &s_re, &s_im, &params, &mut fused_out, 0)
    });
    println!("complex Bode sweep, 3 outputs, 100k points");
    println!(
        "  3 separate single-output evals       {}",
        ms(separate_secs)
    );
    println!(
        "  1 fused multi-output eval           {}   speedup {:.2}x",
        ms(fused_secs),
        separate_secs / fused_secs
    );

    let mut worst = 0.0f64;
    for k in 0..3 {
        worst = worst.max(max_rel(&fused_out.re[k], &sep_out.re[k]));
        worst = worst.max(max_rel(&fused_out.im[k], &sep_out.im[k]));
    }
    println!("  fused vs separate max rel err       {worst:.2e}");
    assert!(worst < 1e-12, "fused/separate mismatch: {worst:e}");

    // ------------------------------------------------------------------
    // 2. AoS `complex128` tiled adapter vs the SoA planes.
    // ------------------------------------------------------------------
    let mut aos_out: Vec<Vec<[f64; 2]>> = (0..3).map(|_| vec![[0.0f64; 2]; PTS]).collect();
    let aos_secs = best_of(20, || eval_aos(&fused, &s_aos, &params, &mut aos_out));
    let mut aos_worst = 0.0f64;
    for k in 0..3 {
        for p in 0..PTS {
            aos_worst = aos_worst.max((aos_out[k][p][0] - fused_out.re[k][p]).abs());
            aos_worst = aos_worst.max((aos_out[k][p][1] - fused_out.im[k][p]).abs());
        }
    }
    println!(
        "  AoS complex128 adapter (tiled)      {}   ({:.2}x SoA, max abs diff {:.1e})",
        ms(aos_secs),
        aos_secs / fused_secs,
        aos_worst
    );
    assert_eq!(aos_worst, 0.0, "AoS adapter is not bit-identical to SoA");

    // ------------------------------------------------------------------
    // 3. Serial (no dispatch) vs the persistent spin pool.
    // ------------------------------------------------------------------
    // 640-point sub-calls stay below `MULTI_WORK_THRESHOLD`, so each one runs
    // on the calling thread: the 1-thread reference for this process.
    let serial_secs = best_of(20, || {
        let mut start = 0usize;
        while start < PTS {
            let end = (start + 640).min(PTS);
            let vars: [&[[f64; 2]]; 1] = [&s_aos[start..end]];
            let mut refs: Vec<&mut [[f64; 2]]> =
                aos_out.iter_mut().map(|o| &mut o[start..end]).collect();
            fused
                .eval_multi_complex_aos_into(&vars, &params, &mut refs)
                .unwrap();
            start = end;
        }
    });
    println!("  serial chunks (no pool dispatch)    {}", ms(serial_secs));
    println!(
        "  full batch (spin pool)             {}   speedup {:.2}x",
        ms(aos_secs),
        serial_secs / aos_secs
    );
}
