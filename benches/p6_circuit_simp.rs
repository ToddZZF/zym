//! Phase 6A.1 microbenchmark: circuit folding and native `Parallel` JIT
//! evaluation (compact `ExtKind::Parallel` vs the expanded rational form).

use std::time::Instant;

use zym_core::{Arena, ExprId, RegionKind};
use zym_jit::{CompileOptions, Compiler, FlatProgram};
use zym_rules::{expand_parallel, fold_parallel, fold_parallel_with_config, ParallelConfig};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(B, args)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(B, args)
}

fn frac(arena: &Arena, num: ExprId, den: ExprId) -> ExprId {
    let inv = arena.pow(B, den, int(arena, -1));
    arena.mul(B, &[num, inv])
}

fn best_of<F: FnMut()>(iters: u32, mut f: F) -> f64 {
    let mut best = f64::INFINITY;
    for _ in 0..3 {
        let start = Instant::now();
        for _ in 0..iters {
            f();
        }
        let secs = start.elapsed().as_secs_f64();
        best = best.min(secs);
    }
    best
}

fn report(label: &str, iters: u32, secs: f64) {
    println!(
        "  {label:<44} {:>10.3} us/op   {iters:>7} iters",
        secs * 1e6 / iters as f64
    );
}

fn main() {
    println!("Phase 6A.1 circuit parallel benchmarks");
    println!("=====================================");

    // --------------------------------------------------------------
    // fold_parallel on representative impedance networks
    // --------------------------------------------------------------
    let mut arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let r3 = sym(&arena, "R3");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let l = sym(&arena, "L");
    let gm = sym(&arena, "gm");

    let two = frac(&arena, mul(&arena, &[r1, r2]), add(&arena, &[r1, r2]));
    let three = frac(
        &arena,
        mul(&arena, &[r1, r2, r3]),
        add(
            &arena,
            &[
                mul(&arena, &[r1, r2]),
                mul(&arena, &[r2, r3]),
                mul(&arena, &[r3, r1]),
            ],
        ),
    );
    let rc = frac(
        &arena,
        r1,
        add(&arena, &[int(&arena, 1), mul(&arena, &[s, r1, c])]),
    );
    let rlc = frac(
        &arena,
        r1,
        add(
            &arena,
            &[r2, mul(&arena, &[s, l]), mul(&arena, &[s, c, r1, r2])],
        ),
    );
    let composite = frac(
        &arena,
        mul(&arena, &[gm, r1, r2]),
        add(&arena, &[r1, r2, mul(&arena, &[s, c, r1, r2])]),
    );

    let verify = ParallelConfig {
        verify: true,
        ..ParallelConfig::default()
    };
    for (label, expr, iters) in [
        ("fold_parallel 2-branch R1R2/(R1+R2)", two, 2000u32),
        ("fold_parallel 3-branch resistor cube", three, 2000),
        ("fold_parallel RC R/(1+sRC)", rc, 2000),
        ("fold_parallel RLC composite", rlc, 1000),
        ("fold_parallel gain * R1*R2/(R1+R2)", composite, 1000),
    ] {
        let secs = best_of(iters, || {
            let _ = fold_parallel(&mut arena, expr);
        });
        report(label, iters, secs);
    }
    // Verified folding (exact rational cross-check) costs more.
    let secs = best_of(200, || {
        let _ = fold_parallel_with_config(&mut arena, rlc, &verify);
    });
    report("fold_parallel RLC (exact verification)", 200, secs);

    let p = arena.parallel(B, &[r1, r2, r3]);
    let secs = best_of(2000, || {
        let _ = expand_parallel(&mut arena, p);
    });
    report("expand_parallel 3-branch", 2000, secs);

    // --------------------------------------------------------------
    // 100k-point complex Bode sweep: 8-branch parallel vs rational N/D
    // --------------------------------------------------------------
    let arena = Arena::new(4);
    let mut inputs = Vec::new();
    for name in ["R1", "R2", "R3", "R4", "R5", "R6", "L", "C", "s"] {
        inputs.push(sym(&arena, name));
    }
    let branches = [
        inputs[0],
        inputs[1],
        inputs[2],
        inputs[3],
        inputs[4],
        inputs[5],
        mul(&arena, &[inputs[8], inputs[6]]),
        frac(&arena, int(&arena, 1), mul(&arena, &[inputs[8], inputs[7]])),
    ];
    let parallel = arena.parallel(B, &branches);
    let n = branches.len();
    let mut den_terms = Vec::with_capacity(n);
    for skip in 0..n {
        let factors: Vec<ExprId> = branches
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != skip)
            .map(|(_, &id)| id)
            .collect();
        den_terms.push(mul(&arena, &factors));
    }
    let rational = frac(&arena, mul(&arena, &branches), add(&arena, &den_terms));

    let opts = CompileOptions::default();
    let p_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[parallel])
        .unwrap();
    let r_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[rational])
        .unwrap();
    println!(
        "  parallel SSA instrs: {}   rational SSA instrs: {}",
        p_prog.ssa_count(),
        r_prog.ssa_count()
    );

    const PTS: usize = 100_000;
    fn sweep(prog: &FlatProgram, pts: usize) -> (f64, Vec<f64>, Vec<f64>) {
        let real = |v: f64| vec![v; pts];
        let r = [
            real(10.0),
            real(22.0),
            real(33.0),
            real(47.0),
            real(68.0),
            real(91.0),
        ];
        let l = real(1e-3);
        let c = real(1e-6);
        let s_re = vec![0.0f64; pts];
        let s_im: Vec<f64> = (0..pts)
            .map(|i| std::f64::consts::TAU * (10.0 * 1.000_05f64.powi(i as i32)))
            .collect();
        let zero = vec![0.0f64; pts];
        let in_re: Vec<&[f64]> = vec![&r[0], &r[1], &r[2], &r[3], &r[4], &r[5], &l, &c, &s_re];
        let in_im: Vec<&[f64]> = vec![
            &zero, &zero, &zero, &zero, &zero, &zero, &zero, &zero, &s_im,
        ];
        let mut out_re = vec![0.0f64; pts];
        let mut out_im = vec![0.0f64; pts];
        let start = Instant::now();
        prog.eval_complex_batch_soa(&in_re, &in_im, &mut [&mut out_re], &mut [&mut out_im])
            .unwrap();
        (start.elapsed().as_secs_f64(), out_re, out_im)
    }

    let (mut p_best, mut p_re, mut p_im) = (f64::INFINITY, Vec::new(), Vec::new());
    for _ in 0..3 {
        let (secs, re, im) = sweep(&p_prog, PTS);
        if secs < p_best {
            p_best = secs;
            p_re = re;
            p_im = im;
        }
    }
    let (mut r_best, mut r_re, mut r_im) = (f64::INFINITY, Vec::new(), Vec::new());
    for _ in 0..3 {
        let (secs, re, im) = sweep(&r_prog, PTS);
        if secs < r_best {
            r_best = secs;
            r_re = re;
            r_im = im;
        }
    }
    let mut max_rel = 0.0f64;
    for i in 0..PTS {
        let dr = (p_re[i] - r_re[i]).abs();
        let di = (p_im[i] - r_im[i]).abs();
        let scale = p_re[i]
            .abs()
            .max(r_re[i].abs())
            .max(p_im[i].abs())
            .max(r_im[i].abs())
            .max(1.0);
        max_rel = max_rel.max(dr.max(di) / scale);
    }
    println!(
        "  complex Bode sweep 100k pts   parallel {:>8.3} ms   rational {:>8.3} ms   speedup {:.2}x   max_rel {:.2e}",
        p_best * 1e3,
        r_best * 1e3,
        r_best / p_best,
        max_rel
    );

    // Real-input batch over the same network: reciprocal-heavy lowering vs
    // the one-division rational form.
    fn real_sweep(prog: &FlatProgram, pts: usize) -> f64 {
        let real = |v: f64| vec![v; pts];
        let r = [
            real(10.0),
            real(22.0),
            real(33.0),
            real(47.0),
            real(68.0),
            real(91.0),
        ];
        let l = real(1e-3);
        let c = real(1e-6);
        let s: Vec<f64> = (0..pts)
            .map(|i| 1.0 + 999.0 * i as f64 / pts as f64)
            .collect();
        let in_refs: Vec<&[f64]> = vec![&r[0], &r[1], &r[2], &r[3], &r[4], &r[5], &l, &c, &s];
        let mut out = vec![0.0f64; pts];
        let start = Instant::now();
        prog.eval_batch(&in_refs, &mut [&mut out]).unwrap();
        start.elapsed().as_secs_f64()
    }
    let (mut pr, mut rr) = (f64::INFINITY, f64::INFINITY);
    for _ in 0..3 {
        pr = pr.min(real_sweep(&p_prog, PTS));
        rr = rr.min(real_sweep(&r_prog, PTS));
    }
    println!(
        "  real batch sweep 100k pts     parallel {:>8.3} ms   rational {:>8.3} ms   speedup {:.2}x",
        pr * 1e3,
        rr * 1e3,
        rr / pr
    );
    assert!(
        max_rel < 1e-12,
        "parallel vs rational mismatch: {max_rel:e}"
    );
}
