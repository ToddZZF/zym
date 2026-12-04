//! Batch C6 A/B benchmark: compiled lockstep AVX-512/AVX2 batch nonlinear
//! transient simulation, plus the adaptive LTE integrator.
//!
//! Custom harness (no criterion) so exact release numbers are printed.
//!
//! ```bash
//! cargo bench --bench c6_nonlinear_transient
//! RAYON_NUM_THREADS=1 cargo bench --bench c6_nonlinear_transient
//! RAYON_NUM_THREADS=16 cargo bench --bench c6_nonlinear_transient
//! ZYM_TRANSIENT_SIMD=avx2 cargo bench --bench c6_nonlinear_transient
//! ```

use std::time::Instant;

use zym_circuit::{
    InitialCondition, NonlinearNetlist, NonlinearTransientPlan, SimdMode, TransientConfig,
    TransientMethod, GND,
};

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

fn mode_name(mode: SimdMode) -> &'static str {
    match mode {
        SimdMode::Off => "scalar",
        SimdMode::Avx2 => "avx2",
        SimdMode::Avx512 => "avx512",
        SimdMode::Auto => "auto",
    }
}

// ----------------------------------------------------------------------
// Circuits
// ----------------------------------------------------------------------

/// CMOS inverter with `vdd`, `beta_n`, `beta_p` as per-corner parameters.
fn cmos_inverter() -> (NonlinearTransientPlan, usize) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let vin = net.node("vin");
    let out = net.node("out");
    let p_vdd = net.param("vdd");
    let p_bn = net.param("beta_n");
    let p_bp = net.param("beta_p");
    net.add_vsrc(vdd, GND, p_vdd);
    net.add_vsrc_pulse(vin, GND, 0.0, 1.8, 1e-9, 1e-10, 1e-10, 5e-9, 20e-9);
    net.add_mosfet_smooth(out, vin, GND, p_bn, 0.45, 0.02, 0.05)
        .expect("nmos");
    net.add_pmos_smooth(out, vin, vdd, p_bp, 0.45, 0.02, 0.05)
        .expect("pmos");
    net.add_capacitor(out, GND, 10e-15);
    let cfg = TransientConfig {
        method: TransientMethod::Bdf2,
        ic: InitialCondition::DcOp,
        ..Default::default()
    };
    let probe = out.0 as usize - 1;
    (
        NonlinearTransientPlan::compile(&net, cfg).expect("inverter plan"),
        probe,
    )
}

/// Five-stage CMOS ring oscillator with an explicit kick.
fn ring_oscillator() -> (NonlinearTransientPlan, usize) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let p_vdd = net.param("vdd");
    let p_bn = net.param("beta_n");
    let p_bp = net.param("beta_p");
    net.add_vsrc(vdd, GND, p_vdd);
    let outs: Vec<_> = (0..5).map(|_| net.add_node()).collect();
    for stage in 0..5 {
        let gate = if stage == 0 { outs[4] } else { outs[stage - 1] };
        net.add_mosfet_smooth(outs[stage], gate, GND, p_bn, 0.45, 0.02, 0.05)
            .expect("nmos");
        net.add_pmos_smooth(outs[stage], gate, vdd, p_bp, 0.45, 0.02, 0.05)
            .expect("pmos");
        net.add_capacitor(outs[stage], GND, 1e-13);
    }
    let n = net.unknowns();
    let mut ic = vec![0.0f64; n];
    ic[outs[0].0 as usize - 1] = 0.4;
    let cfg = TransientConfig {
        method: TransientMethod::Bdf2,
        ic: InitialCondition::Explicit(ic),
        ..Default::default()
    };
    let probe = outs[0].0 as usize - 1;
    (
        NonlinearTransientPlan::compile(&net, cfg).expect("ring plan"),
        probe,
    )
}

/// Diode half-wave rectifier: `r`, `c` are per-corner parameters.
fn rectifier() -> (NonlinearTransientPlan, usize) {
    let mut net = NonlinearNetlist::new();
    let src = net.node("src");
    let out = net.node("out");
    let p_r = net.param("r");
    let p_c = net.param("c");
    net.add_vsrc_sine(src, GND, 0.0, 5.0, 1e3, 0.0, 0.0, 0.0);
    net.add_diode(src, out, 1e-12, 0.025_852).expect("diode");
    net.add_resistor(out, GND, p_r);
    net.add_capacitor(out, GND, p_c);
    let cfg = TransientConfig {
        method: TransientMethod::Bdf2,
        ic: InitialCondition::DcOp,
        lte_rel_tol: 1e-5,
        lte_abs_tol: 1e-9,
        ..Default::default()
    };
    let probe = out.0 as usize - 1;
    (
        NonlinearTransientPlan::compile(&net, cfg).expect("rectifier plan"),
        probe,
    )
}

/// 100-node `R`-`C`-diode transmission line. Parameters: `vdd`, `is`.
fn diode_line(stages: usize) -> (NonlinearTransientPlan, usize) {
    let mut net = NonlinearNetlist::new();
    let src = net.node("src");
    let p_is = net.param("is");
    let p_r = net.param("r");
    net.add_vsrc_pulse(src, GND, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0);
    let mut prev = src;
    let mut last = src;
    for _ in 0..stages {
        let node = net.add_node();
        net.add_resistor(prev, node, p_r);
        net.add_diode(node, GND, p_is, 0.025_852).expect("diode");
        net.add_capacitor(node, GND, 1e-13);
        prev = node;
        last = node;
    }
    let cfg = TransientConfig {
        method: TransientMethod::Bdf2,
        ic: InitialCondition::DcOp,
        ..Default::default()
    };
    (
        NonlinearTransientPlan::compile(&net, cfg).expect("line plan"),
        last.0 as usize - 1,
    )
}

fn corners_triple(n: usize, a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Vec<f64> {
    let mut out = Vec::with_capacity(n * 3);
    for i in 0..n {
        let t = if n <= 1 {
            0.5
        } else {
            i as f64 / (n - 1) as f64
        };
        out.extend_from_slice(&[
            a.0 + (a.1 - a.0) * t,
            b.0 * (b.1 / b.0).powf(t),
            c.0 * (c.1 / c.0).powf(t),
        ]);
    }
    out
}

fn corners_pair(n: usize, a: (f64, f64), b: (f64, f64)) -> Vec<f64> {
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = if n <= 1 {
            0.5
        } else {
            i as f64 / (n - 1) as f64
        };
        out.extend_from_slice(&[a.0 * (a.1 / a.0).powf(t), b.0 + (b.1 - b.0) * t]);
    }
    out
}

fn report(
    mode: SimdMode,
    elapsed: f64,
    steps: usize,
    n_corners: usize,
    stats: &zym_circuit::TransientBatchResult,
    base: &mut f64,
) {
    if mode == SimdMode::Off {
        *base = elapsed;
    }
    println!(
        "  {:<7} {:9.3} ms  {:7.2} ns/corner-step  {:5.2} iters  {:5.2}x vs scalar  failed {} fallbacks {}",
        mode_name(mode),
        ms(elapsed),
        elapsed * 1e9 / (n_corners * steps) as f64,
        stats.avg_newton_iters,
        if elapsed > 0.0 { *base / elapsed } else { 0.0 },
        stats.failed,
        stats.fallback_steps,
    );
}

fn main() {
    let threads = std::env::var("RAYON_NUM_THREADS").unwrap_or_else(|_| "auto".into());
    let tran_env = std::env::var("ZYM_TRANSIENT_SIMD")
        .or_else(|_| std::env::var("ZYM_TRAN_SIMD"))
        .unwrap_or_else(|_| "auto".into());
    println!(
        "== Batch C6 nonlinear transient (threads={threads}, ZYM_TRANSIENT_SIMD={tran_env}) =="
    );
    let modes = [
        SimdMode::Off,
        SimdMode::Avx2,
        SimdMode::Avx512,
        SimdMode::Auto,
    ];

    // ------------------------------------------------------------------
    // 1. CMOS inverter x 256 PVT corners x 1,000 steps
    // ------------------------------------------------------------------
    {
        let n_corners = 256usize;
        let n_steps = 1000usize;
        let t_stop = 8e-9;
        let (plan, probe) = cmos_inverter();
        let corners = corners_triple(n_corners, (1.6, 2.0), (0.5e-3, 2e-3), (0.2e-3, 0.8e-3));
        let mut out = vec![0.0f64; n_corners * (n_steps + 1)];
        println!(
            "\n-- CMOS inverter x {n_corners} PVT corners x {n_steps} steps: {} unknowns, {} slots, fill {}",
            plan.unknowns(),
            plan.slots(),
            plan.fill()
        );
        let mut base = 0.0;
        for mode in modes {
            if !mode.is_available() {
                println!("  {:<7} unavailable", mode_name(mode));
                continue;
            }
            let stats = plan
                .solve_fixed_step_into(
                    &corners,
                    n_corners,
                    None,
                    t_stop,
                    n_steps,
                    &[probe],
                    &mut out,
                    mode,
                )
                .expect("solve");
            let elapsed = best(5, || {
                plan.solve_fixed_step_into(
                    &corners,
                    n_corners,
                    None,
                    t_stop,
                    n_steps,
                    &[probe],
                    &mut out,
                    mode,
                )
                .unwrap();
            });
            report(mode, elapsed, n_steps, n_corners, &stats, &mut base);
        }
    }

    // ------------------------------------------------------------------
    // 2. 5-stage ring oscillator x 256 corners x 1,000 steps
    // ------------------------------------------------------------------
    {
        let n_corners = 256usize;
        let n_steps = 1000usize;
        let t_stop = 30e-9;
        let (plan, probe) = ring_oscillator();
        let corners = corners_triple(n_corners, (1.6, 2.0), (0.5e-3, 2e-3), (0.2e-3, 0.8e-3));
        let mut out = vec![0.0f64; n_corners * (n_steps + 1)];
        println!(
            "\n-- 5-stage ring oscillator x {n_corners} corners x {n_steps} steps: {} unknowns, {} slots",
            plan.unknowns(),
            plan.slots()
        );
        let mut base = 0.0;
        for mode in modes {
            if !mode.is_available() {
                println!("  {:<7} unavailable", mode_name(mode));
                continue;
            }
            let stats = plan
                .solve_fixed_step_into(
                    &corners,
                    n_corners,
                    None,
                    t_stop,
                    n_steps,
                    &[probe],
                    &mut out,
                    mode,
                )
                .expect("solve");
            let elapsed = best(5, || {
                plan.solve_fixed_step_into(
                    &corners,
                    n_corners,
                    None,
                    t_stop,
                    n_steps,
                    &[probe],
                    &mut out,
                    mode,
                )
                .unwrap();
            });
            report(mode, elapsed, n_steps, n_corners, &stats, &mut base);
        }
    }

    // ------------------------------------------------------------------
    // 3. Diode rectifier x 256 corners, fixed-step vs adaptive LTE
    // ------------------------------------------------------------------
    {
        let n_corners = 256usize;
        let n_steps = 1000usize;
        let t_stop = 5e-3;
        let (plan, probe) = rectifier();
        let corners = corners_pair(n_corners, (5e3, 2e4), (5e-6, 2e-5));
        let mut out = vec![0.0f64; n_corners * (n_steps + 1)];
        println!(
            "\n-- Diode rectifier x {n_corners} corners, {n_steps} fixed steps ({} unknowns)",
            plan.unknowns()
        );
        let mut base = 0.0;
        for mode in modes {
            if !mode.is_available() {
                println!("  {:<7} unavailable", mode_name(mode));
                continue;
            }
            let stats = plan
                .solve_fixed_step_into(
                    &corners,
                    n_corners,
                    None,
                    t_stop,
                    n_steps,
                    &[probe],
                    &mut out,
                    mode,
                )
                .expect("solve");
            let elapsed = best(3, || {
                plan.solve_fixed_step_into(
                    &corners,
                    n_corners,
                    None,
                    t_stop,
                    n_steps,
                    &[probe],
                    &mut out,
                    mode,
                )
                .unwrap();
            });
            report(mode, elapsed, n_steps, n_corners, &stats, &mut base);
        }

        // Adaptive LTE on 32 corners, compared with a 20,000-step reference.
        let adaptive_corners = 32usize;
        let sub = &corners[..adaptive_corners * 2];
        let n_out = 501usize;
        let out_times: Vec<f64> = (0..n_out)
            .map(|k| t_stop * k as f64 / (n_out - 1) as f64)
            .collect();
        let mut adaptive = vec![0.0f64; n_corners * n_out];
        let stats = plan
            .solve_adaptive_corners_into(
                sub,
                adaptive_corners,
                None,
                &out_times,
                &[probe],
                &mut adaptive,
                SimdMode::Auto,
            )
            .expect("adaptive");
        let elapsed = best(3, || {
            plan.solve_adaptive_corners_into(
                sub,
                adaptive_corners,
                None,
                &out_times,
                &[probe],
                &mut adaptive,
                SimdMode::Auto,
            )
            .unwrap();
        });
        // Fine fixed-step reference at 20,000 steps.
        let n_fine = 20_000usize;
        let mut fine = vec![0.0f64; adaptive_corners * (n_fine + 1)];
        plan.solve_fixed_step_into(
            sub,
            adaptive_corners,
            None,
            t_stop,
            n_fine,
            &[probe],
            &mut fine,
            SimdMode::Avx512,
        )
        .expect("fine");
        let mut worst = 0.0f64;
        for corner in 0..adaptive_corners {
            for k in 0..n_out {
                let t = out_times[k];
                let idx = (t / t_stop * n_fine as f64).round() as usize;
                let reference = fine[corner * (n_fine + 1) + idx.min(n_fine)];
                worst = worst.max((adaptive[corner * n_out + k] - reference).abs());
            }
        }
        let per_corner = stats.accepted_steps as f64 / adaptive_corners as f64;
        println!(
            "  adaptive {:9.3} ms  {:7.0} steps/corner ({} rejected total)  E={:.2e}  {:.0}x fewer than {} fixed steps",
            ms(elapsed),
            per_corner,
            stats.rejected_steps,
            worst,
            n_fine as f64 / per_corner.max(1.0),
            n_fine,
        );
    }

    // ------------------------------------------------------------------
    // 4. 100-node / 500-device nonlinear RC-diode line x 64 corners
    // ------------------------------------------------------------------
    {
        let stages = 100usize;
        let n_corners = 64usize;
        let n_steps = 500usize;
        let t_stop = 1e-9;
        let (plan, probe) = diode_line(stages);
        let corners = corners_pair(n_corners, (1e-13, 1e-11), (10.0, 40.0));
        let mut out = vec![0.0f64; n_corners * (n_steps + 1)];
        println!(
            "\n-- 100-node RC-diode line x {n_corners} corners x {n_steps} steps: {} unknowns, {} slots, fill {}",
            plan.unknowns(),
            plan.slots(),
            plan.fill()
        );
        let mut base = 0.0;
        for mode in modes {
            if !mode.is_available() {
                println!("  {:<7} unavailable", mode_name(mode));
                continue;
            }
            let stats = plan
                .solve_fixed_step_into(
                    &corners,
                    n_corners,
                    None,
                    t_stop,
                    n_steps,
                    &[probe],
                    &mut out,
                    mode,
                )
                .expect("solve");
            let elapsed = best(3, || {
                plan.solve_fixed_step_into(
                    &corners,
                    n_corners,
                    None,
                    t_stop,
                    n_steps,
                    &[probe],
                    &mut out,
                    mode,
                )
                .unwrap();
            });
            report(mode, elapsed, n_steps, n_corners, &stats, &mut base);
        }
    }
}
