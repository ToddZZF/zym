//! Phase 7A benchmark: scattered transcendental ops before/after the
//! branchless SIMD math kernels.
//!
//! Reports, for 100k and 1M points:
//!
//! * micro ops `exp/log/sin/cos/atan/tanh/powf/LogSumExp2`;
//! * a damped RLC transient waveform `exp(-a t) (cos(w t) + 0.3 sin(w t))`;
//! * a diode/BJT exponential network fused with a 4-argument `LogSumExp2`;
//! * a complex transmission-line Bode sweep `exp(-s tau) / (1 + s R C)`.
//!
//! Each workload is timed single-threaded through `eval_batch_8lane`, through
//! the portable `wide::f64x4` kernel (`eval_batch_wide4`), and 16-threaded
//! through `eval_batch` on a dedicated Rayon pool (matching `p4_jit_eval`).
//!
//! Run `RAYON_NUM_THREADS=1 cargo bench --bench p7a_simd_math` for the
//! apples-to-apples single-thread column.

use std::time::Instant;

use zym_core::{Arena, ExprId, FunKind, RegionKind};
use zym_jit::*;

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn float(arena: &Arena, v: f64) -> ExprId {
    arena.float(B, v)
}

fn mul(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    arena.mul(B, &[a, b])
}

fn add(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    arena.add(B, &[a, b])
}

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(B, k, &[x])
}

fn time_runs(runs: usize, mut f: impl FnMut()) -> f64 {
    f();
    let t = Instant::now();
    for _ in 0..runs {
        f();
    }
    t.elapsed().as_secs_f64() / runs as f64
}

fn report(label: &str, kernel: &str, n_pts: usize, secs: f64) {
    let ns = secs * 1e9 / n_pts as f64;
    println!("P7A {label} {kernel} {n_pts} {:.6} ns/point", ns);
}

/// Builds `f` over one input `x` and runs the three kernel variants.
fn micro_op(
    arena: &Arena,
    label: &str,
    n_pts: usize,
    pool16: Option<&rayon::ThreadPool>,
    expr: ExprId,
    inputs: &[ExprId],
    n_inputs: usize,
) {
    let program = compile(arena, inputs, &[expr], CompileOptions::default()).unwrap();
    let cols: Vec<Vec<f64>> = (0..n_inputs)
        .map(|v| {
            (0..n_pts)
                .map(|i| {
                    let t = i as f64 / n_pts as f64;
                    // Deterministic mix: mostly normal, some micro/large.
                    let base = 0.05 + 1.7 * t + 0.031 * v as f64;
                    if i % 97 == 0 {
                        base * 1e-6
                    } else if i % 89 == 0 {
                        base * 1e4
                    } else {
                        base
                    }
                })
                .collect()
        })
        .collect();
    let refs: Vec<&[f64]> = cols.iter().map(|c| c.as_slice()).collect();
    let mut out = vec![0.0f64; n_pts];

    let runs = if n_pts >= 1_000_000 { 5 } else { 20 };
    let secs = time_runs(runs, || {
        eval_batch_8lane(&program, &refs, &mut [out.as_mut_slice()]).unwrap();
    });
    report(label, "avx2-1t", n_pts, secs);

    let secs = time_runs(runs, || {
        eval_batch_wide4(&program, &refs, &mut [out.as_mut_slice()]).unwrap();
    });
    report(label, "wide4-1t", n_pts, secs);

    if let Some(pool) = pool16 {
        let secs = time_runs(runs, || {
            pool.install(|| {
                eval_batch(&program, &refs, &mut [out.as_mut_slice()]).unwrap();
            });
        });
        report(label, "avx2-16t", n_pts, secs);
    }
}

fn micro_bench(pool16: Option<&rayon::ThreadPool>) {
    println!("== P7A micro ops ==");
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");

    let ops: [(&str, FunKind); 6] = [
        ("exp", FunKind::Exp),
        ("log", FunKind::Log),
        ("sin", FunKind::Sin),
        ("cos", FunKind::Cos),
        ("atan", FunKind::Atan),
        ("tanh", FunKind::Tanh),
    ];
    for &n_pts in &[100_000usize, 1_000_000] {
        for (label, kind) in ops {
            let expr = fun(&arena, kind, x);
            micro_op(&arena, label, n_pts, pool16, expr, &[x], 1);
        }
        // powf(x, 1.7)
        let expr = arena.pow(B, x, float(&arena, 1.7));
        micro_op(&arena, "powf", n_pts, pool16, expr, &[x], 1);
        // log(exp(x) + exp(y)) -> LogSumExp2
        let expr = fun(
            &arena,
            FunKind::Log,
            add(
                &arena,
                fun(&arena, FunKind::Exp, x),
                fun(&arena, FunKind::Exp, y),
            ),
        );
        micro_op(&arena, "lse2", n_pts, pool16, expr, &[x, y], 2);
    }
}

fn waveform_expr(arena: &Arena, t: ExprId, a: ExprId, w: ExprId) -> ExprId {
    let e = fun(arena, FunKind::Exp, mul(arena, arena.neg(B, a), t));
    let c = fun(arena, FunKind::Cos, mul(arena, w, t));
    let s = fun(arena, FunKind::Sin, mul(arena, w, t));
    mul(arena, e, add(arena, c, mul(arena, float(arena, 0.3), s)))
}

fn waveform_bench(pool16: Option<&rayon::ThreadPool>) {
    println!("== P7A damped waveform ==");
    let arena = Arena::new(16);
    let t = sym(&arena, "t");
    let a = sym(&arena, "a");
    let w = sym(&arena, "w");
    let expr = waveform_expr(&arena, t, a, w);

    for &n_pts in &[100_000usize, 1_000_000] {
        let ts: Vec<f64> = (0..n_pts).map(|i| 10.0 * i as f64 / n_pts as f64).collect();
        let program = compile(&arena, &[t, a, w], &[expr], CompileOptions::default()).unwrap();
        let aa = vec![0.35f64; n_pts];
        let ww = vec![6.28f64; n_pts];
        let refs: Vec<&[f64]> = vec![&ts, &aa, &ww];
        let mut out = vec![0.0f64; n_pts];
        let runs = if n_pts >= 1_000_000 { 5 } else { 20 };

        let secs = time_runs(runs, || {
            eval_batch_8lane(&program, &refs, &mut [out.as_mut_slice()]).unwrap();
        });
        report("waveform", "avx2-1t", n_pts, secs);
        let secs = time_runs(runs, || {
            eval_batch_wide4(&program, &refs, &mut [out.as_mut_slice()]).unwrap();
        });
        report("waveform", "wide4-1t", n_pts, secs);
        if let Some(pool) = pool16 {
            let secs = time_runs(runs, || {
                pool.install(|| {
                    eval_batch(&program, &refs, &mut [out.as_mut_slice()]).unwrap();
                });
            });
            report("waveform", "avx2-16t", n_pts, secs);
        }
    }
}

fn diode_bench(pool16: Option<&rayon::ThreadPool>) {
    println!("== P7A diode + 4-arg LogSumExp2 ==");
    let arena = Arena::new(32);
    let v = sym(&arena, "v");
    let is = sym(&arena, "is");
    let vt = sym(&arena, "vt");

    // Is * (exp(v/Vt) - 1)
    let inv_vt = arena.pow(B, vt, int(&arena, -1));
    let diode = mul(
        &arena,
        is,
        add(
            &arena,
            fun(&arena, FunKind::Exp, mul(&arena, v, inv_vt)),
            int(&arena, -1),
        ),
    );
    // log(exp(v) + exp(-v) + exp(2v) + exp(-2v)) as a balanced LSE2 tree.
    let lse_a = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            fun(&arena, FunKind::Exp, v),
            fun(&arena, FunKind::Exp, arena.neg(B, v)),
        ),
    );
    let two_v = mul(&arena, int(&arena, 2), v);
    let lse_b = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            fun(&arena, FunKind::Exp, two_v),
            fun(&arena, FunKind::Exp, arena.neg(B, two_v)),
        ),
    );
    let lse = add(&arena, lse_a, lse_b);

    let program = compile(
        &arena,
        &[v, is, vt],
        &[diode, lse],
        CompileOptions::default(),
    )
    .unwrap();
    for &n_pts in &[100_000usize, 1_000_000] {
        let vs: Vec<f64> = (0..n_pts)
            .map(|i| -0.6 + 1.2 * i as f64 / n_pts as f64)
            .collect();
        let iss = vec![1e-12f64; n_pts];
        let vts = vec![0.026f64; n_pts];
        let refs: Vec<&[f64]> = vec![&vs, &iss, &vts];
        let mut o1 = vec![0.0f64; n_pts];
        let mut o2 = vec![0.0f64; n_pts];
        let runs = if n_pts >= 1_000_000 { 5 } else { 20 };

        let secs = time_runs(runs, || {
            eval_batch_8lane(&program, &refs, &mut [o1.as_mut_slice(), o2.as_mut_slice()]).unwrap();
        });
        report("diode_lse", "avx2-1t", n_pts, secs);
        let secs = time_runs(runs, || {
            eval_batch_wide4(&program, &refs, &mut [o1.as_mut_slice(), o2.as_mut_slice()]).unwrap();
        });
        report("diode_lse", "wide4-1t", n_pts, secs);
        if let Some(pool) = pool16 {
            let secs = time_runs(runs, || {
                pool.install(|| {
                    eval_batch(&program, &refs, &mut [o1.as_mut_slice(), o2.as_mut_slice()])
                        .unwrap();
                });
            });
            report("diode_lse", "avx2-16t", n_pts, secs);
        }
    }
}

fn transmission_line_bench(pool16: Option<&rayon::ThreadPool>) {
    println!("== P7A complex transmission line ==");
    let arena = Arena::new(16);
    let s = sym(&arena, "s");
    let tau = float(&arena, 2.5e-3);
    let rc = float(&arena, 1.0e-3);
    // exp(-s*tau) / (1 + s*rc)
    let delay = fun(&arena, FunKind::Exp, mul(&arena, arena.neg(B, s), tau));
    let den = add(&arena, int(&arena, 1), mul(&arena, s, rc));
    let inv_den = arena.pow(B, den, int(&arena, -1));
    let expr = mul(&arena, delay, inv_den);
    let program = compile(&arena, &[s], &[expr], CompileOptions::default()).unwrap();

    for &n_pts in &[100_000usize, 1_000_000] {
        let omegas: Vec<f64> = (0..n_pts)
            .map(|i| 10f64.powf(-2.0 + 7.0 * i as f64 / n_pts as f64))
            .collect();
        let zero = vec![0.0f64; n_pts];
        let in_re: Vec<&[f64]> = vec![&zero];
        let in_im: Vec<&[f64]> = vec![&omegas];
        let mut out_re = vec![0.0f64; n_pts];
        let mut out_im = vec![0.0f64; n_pts];
        let runs = if n_pts >= 1_000_000 { 5 } else { 20 };

        let secs = time_runs(runs, || {
            program
                .eval_complex_batch_soa(
                    &in_re,
                    &in_im,
                    &mut [out_re.as_mut_slice()],
                    &mut [out_im.as_mut_slice()],
                )
                .unwrap();
        });
        report("txline_complex", "avx2-1t", n_pts, secs);

        if let Some(pool) = pool16 {
            let secs = time_runs(runs, || {
                pool.install(|| {
                    program
                        .eval_complex_batch_soa(
                            &in_re,
                            &in_im,
                            &mut [out_re.as_mut_slice()],
                            &mut [out_im.as_mut_slice()],
                        )
                        .unwrap();
                });
            });
            report("txline_complex", "avx2-16t", n_pts, secs);
        }
    }
}

fn main() {
    println!(
        "P7A SIMD transcendental benchmark — kernel {}",
        simd_kernel_name()
    );
    let pool16 = rayon::ThreadPoolBuilder::new().num_threads(16).build().ok();
    micro_bench(pool16.as_ref());
    waveform_bench(pool16.as_ref());
    diode_bench(pool16.as_ref());
    transmission_line_bench(pool16.as_ref());
}
