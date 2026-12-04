//! Batch C5 A/B benchmark: compiled lockstep AVX-512/AVX2 batch nonlinear DC
//! Newton and end-to-end DC -> AC linearization.
//!
//! Custom harness (no criterion) so exact release numbers are printed.
//!
//! ```bash
//! cargo bench --bench c5_nonlinear_dc
//! RAYON_NUM_THREADS=1 cargo bench --bench c5_nonlinear_dc
//! ZYM_DC_SIMD=avx2 cargo bench --bench c5_nonlinear_dc
//! ```

use std::time::Instant;

use zym_circuit::{
    AcPlanOptions, DcSimdMode, DcSolveConfig, NodeId, NonlinearDcPlan, NonlinearNetlist, GND,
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

fn mode_name(mode: DcSimdMode) -> &'static str {
    match mode {
        DcSimdMode::Off => "scalar",
        DcSimdMode::Avx2 => "avx2",
        DcSimdMode::Avx512 => "avx512",
        DcSimdMode::Auto => "auto",
    }
}

// ----------------------------------------------------------------------
// Circuits
// ----------------------------------------------------------------------

/// CMOS inverter with `vin0` and `vdd` as per-corner parameters.
fn cmos_inverter() -> (NonlinearNetlist, NodeId) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let vin = net.node("vin");
    let out = net.node("out");
    let p_vdd = net.param("vdd");
    let p_vin = net.param("vin0");
    net.add_vsrc(vdd, GND, p_vdd);
    net.add_vsrc(vin, GND, p_vin);
    net.add_mosfet_smooth(out, vin, GND, 1e-3, 0.45, 0.02, 0.05)
        .expect("nmos");
    net.add_pmos_smooth(out, vin, vdd, 4e-4, 0.45, 0.02, 0.05)
        .expect("pmos");
    (net, out)
}

/// Ten cascaded CMOS common-source stages with resistive loads. Parameters:
/// `vdd`, `vin0`, `beta`, `vth`, `rl`.
fn ten_stage_amp() -> (NonlinearNetlist, NodeId) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let vin = net.node("vin");
    let p_vdd = net.param("vdd");
    let p_vin = net.param("vin0");
    let p_beta = net.param("beta");
    let p_vth = net.param("vth");
    let p_rl = net.param("rl");
    net.add_vsrc(vdd, GND, p_vdd);
    net.add_vsrc(vin, GND, p_vin);
    let mut prev = vin;
    let mut last = vin;
    for _ in 0..10 {
        let out = net.add_node();
        net.add_resistor(vdd, out, p_rl);
        net.add_mosfet_smooth(out, prev, GND, p_beta, p_vth, 0.02, 0.05)
            .expect("nmos");
        prev = out;
        last = out;
    }
    (net, last)
}

/// 200-node / 401-element diode-resistor ladder. Parameters: `vdd`, `is`.
fn diode_mesh(stages: usize) -> (NonlinearNetlist, NodeId) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let p_vdd = net.param("vdd");
    let p_is = net.param("is");
    net.add_vsrc(vdd, GND, p_vdd);
    let mut prev = vdd;
    let mut last = vdd;
    for _ in 0..stages {
        let node = net.add_node();
        net.add_resistor(prev, node, 25.0);
        net.add_diode(node, GND, p_is, 0.025_852).expect("diode");
        prev = node;
        last = node;
    }
    (net, last)
}

/// Diode-loaded RC amplifier. Parameters: `vin0`, `r`, `c`, `is`, `nvt`.
fn diode_rc_amp() -> (NonlinearNetlist, NodeId, usize) {
    let mut net = NonlinearNetlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    let p_vin = net.param("vin0");
    let p_r = net.param("r");
    let p_c = net.param("c");
    let p_is = net.param("is");
    let p_nvt = net.param("nvt");
    let source = net.add_vsrc(vin, GND, p_vin);
    net.add_resistor(vin, out, p_r);
    net.add_diode(out, GND, p_is, p_nvt).expect("diode");
    net.add_capacitor(out, GND, p_c);
    (net, out, source)
}

fn amp_corners(n: usize) -> Vec<f64> {
    let mut corners = Vec::with_capacity(n * 5);
    for i in 0..n {
        let t = if n <= 1 {
            0.5
        } else {
            i as f64 / (n - 1) as f64
        };
        corners.extend_from_slice(&[
            1.6 + 0.4 * t,
            0.55 + 0.55 * t,
            8e-4 * (4.0f64).powf(t),
            0.40 + 0.10 * t,
            2200.0 * (4.0f64).powf(t),
        ]);
    }
    corners
}

fn mesh_corners(n: usize) -> Vec<f64> {
    let mut corners = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = if n <= 1 {
            0.5
        } else {
            i as f64 / (n - 1) as f64
        };
        corners.extend_from_slice(&[2.0 + 4.0 * t, 1e-13 * (100.0f64).powf(t)]);
    }
    corners
}

fn rc_corners(n: usize) -> Vec<f64> {
    let mut corners = Vec::with_capacity(n * 5);
    for i in 0..n {
        let t = if n <= 1 {
            0.5
        } else {
            i as f64 / (n - 1) as f64
        };
        corners.extend_from_slice(&[
            1.0 + 4.0 * t,
            200.0 * (50.0f64).powf(t),
            1e-12 * (1000.0f64).powf(t),
            1e-12 * (10.0f64).powf(t),
            0.025_852 * (0.9 + 0.2 * t),
        ]);
    }
    corners
}

fn main() {
    let threads = std::env::var("RAYON_NUM_THREADS").unwrap_or_else(|_| "default".into());
    println!("== Batch C5 nonlinear DC / PVT + DC->AC (threads={threads}) ==");
    let cfg = DcSolveConfig::default();
    let modes = [DcSimdMode::Off, DcSimdMode::Avx2, DcSimdMode::Avx512];

    // ------------------------------------------------------------------
    // 1. CMOS inverter 1,000-point DC transfer sweep: cold vs warm start
    // ------------------------------------------------------------------
    {
        let n_pts = 1000usize;
        let (net, _out) = cmos_inverter();
        let plan = NonlinearDcPlan::compile(&net).expect("plan");
        let n = plan.unknowns();
        let vdd = 1.8;
        let mut corners = Vec::with_capacity(n_pts * 2);
        let mut sweep = Vec::with_capacity(n_pts);
        for i in 0..n_pts {
            let vin = 1.8 * i as f64 / (n_pts - 1) as f64;
            corners.extend_from_slice(&[vdd, vin]);
            sweep.push(vin);
        }
        let mut out = vec![0.0f64; n_pts * n];
        println!(
            "\n-- CMOS inverter DC sweep: {n_pts} points, {n} unknowns, {} slots --",
            plan.slots()
        );
        let mut base_cold = 0.0;
        let mut base_warm = 0.0;
        for mode in modes {
            if !mode.is_available() {
                println!("  {:<7} unavailable", mode_name(mode));
                continue;
            }
            let cold_result = plan
                .solve_batch_into(&corners, n_pts, &mut out, &cfg, mode)
                .expect("cold");
            let cold = best(5, || {
                plan.solve_batch_into(&corners, n_pts, &mut out, &cfg, mode)
                    .unwrap();
            });
            let warm_result = plan
                .solve_dc_sweep_into(1, &sweep, &[vdd, 0.0], &mut out, &cfg, mode)
                .expect("warm");
            let warm = best(5, || {
                plan.solve_dc_sweep_into(1, &sweep, &[vdd, 0.0], &mut out, &cfg, mode)
                    .unwrap();
            });
            if mode == DcSimdMode::Off {
                base_cold = cold;
                base_warm = warm;
            }
            println!(
                "  {:<7} cold {:8.3} ms ({:6.3} us/pt, {:5.2} iters)  warm {:8.3} ms ({:6.3} us/pt, {:5.2} iters)  speedup cold {:4.2}x warm {:4.2}x",
                mode_name(mode),
                ms(cold),
                cold * 1e6 / n_pts as f64,
                cold_result.avg_iterations,
                ms(warm),
                warm * 1e6 / n_pts as f64,
                warm_result.avg_iterations,
                if cold > 0.0 { base_cold / cold } else { 0.0 },
                if warm > 0.0 { base_warm / warm } else { 0.0 },
            );
        }
    }

    // ------------------------------------------------------------------
    // 2. 10-stage amplifier x 1,000 PVT corners
    // ------------------------------------------------------------------
    {
        let n_cases = 1000usize;
        let (net, _out) = ten_stage_amp();
        let plan = NonlinearDcPlan::compile(&net).expect("plan");
        let n = plan.unknowns();
        let corners = amp_corners(n_cases);
        let mut out = vec![0.0f64; n_cases * n];
        println!(
            "\n-- 10-stage CMOS amplifier x {n_cases} PVT corners: {} nonlinear devices, {n} unknowns, {} slots --",
            plan.device_count(),
            plan.slots()
        );
        let mut base = 0.0;
        for mode in modes {
            if !mode.is_available() {
                println!("  {:<7} unavailable", mode_name(mode));
                continue;
            }
            let result = plan
                .solve_batch_into(&corners, n_cases, &mut out, &cfg, mode)
                .expect("solve");
            let elapsed = best(5, || {
                plan.solve_batch_into(&corners, n_cases, &mut out, &cfg, mode)
                    .unwrap();
            });
            if mode == DcSimdMode::Off {
                base = elapsed;
            }
            println!(
                "  {:<7} {:8.3} ms total, {:6.3} us/corner, {:5.2} iters, {:5.2}x vs scalar, failed {}",
                mode_name(mode),
                ms(elapsed),
                elapsed * 1e6 / n_cases as f64,
                result.avg_iterations,
                if elapsed > 0.0 { base / elapsed } else { 0.0 },
                result.failed
            );
        }
    }

    // ------------------------------------------------------------------
    // 3. 200-node / 400-device diode mesh x 256 corners
    // ------------------------------------------------------------------
    {
        let stages = 200usize;
        let n_cases = 256usize;
        let (net, _out) = diode_mesh(stages);
        let plan = NonlinearDcPlan::compile(&net).expect("plan");
        let n = plan.unknowns();
        let device_count = net.net().elements().len() + net.devices().len();
        let corners = mesh_corners(n_cases);
        let mut out = vec![0.0f64; n_cases * n];
        println!(
            "\n-- 200-node diode mesh x {n_cases} corners: {device_count} elements, {n} unknowns, {} slots, fill {} --",
            plan.slots(),
            plan.fill()
        );
        let mut base = 0.0;
        for mode in modes {
            if !mode.is_available() {
                println!("  {:<7} unavailable", mode_name(mode));
                continue;
            }
            let result = plan
                .solve_batch_into(&corners, n_cases, &mut out, &cfg, mode)
                .expect("solve");
            let elapsed = best(3, || {
                plan.solve_batch_into(&corners, n_cases, &mut out, &cfg, mode)
                    .unwrap();
            });
            if mode == DcSimdMode::Off {
                base = elapsed;
            }
            println!(
                "  {:<7} {:8.3} ms total, {:6.3} us/corner, {:5.2} iters, {:5.2}x vs scalar, failed {}",
                mode_name(mode),
                ms(elapsed),
                elapsed * 1e6 / n_cases as f64,
                result.avg_iterations,
                if elapsed > 0.0 { base / elapsed } else { 0.0 },
                result.failed
            );
        }
    }

    // ------------------------------------------------------------------
    // 4. End-to-end dc_then_ac_corners: 256 corners x 256 frequencies
    // ------------------------------------------------------------------
    {
        let n_corners = 256usize;
        let n_freq = 256usize;
        let (net, out, source) = diode_rc_amp();
        let plan = NonlinearDcPlan::compile(&net).expect("plan");
        let corners = rc_corners(n_corners);
        let omegas: Vec<f64> = (0..n_freq)
            .map(|i| 10f64.powf(-2.0 + 10.0 * i as f64 / (n_freq - 1) as f64))
            .collect();
        let mut options = AcPlanOptions::new(out, GND);
        options.excitation = Some(source);
        println!("\n-- dc_then_ac_corners: {n_corners} PVT corners x {n_freq} frequencies --");
        let result = plan
            .dc_then_ac_corners(
                &corners,
                n_corners,
                &omegas,
                options,
                &cfg,
                DcSimdMode::Auto,
            )
            .expect("dc->ac");
        let elapsed = best(3, || {
            plan.dc_then_ac_corners(
                &corners,
                n_corners,
                &omegas,
                options,
                &cfg,
                DcSimdMode::Auto,
            )
            .unwrap();
        });
        println!(
            "  total {:8.3} ms ({:6.3} us/corner), dc failed {}, Bode points {}",
            ms(elapsed),
            elapsed * 1e6 / n_corners as f64,
            result.dc.failed,
            n_corners * n_freq
        );
    }
}
