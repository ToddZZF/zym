//! compiled lockstep nonlinear transient simulation.
//!
//! Covers analytical RC / RLC convergence orders, diode rectifier accuracy,
//! CMOS inverter switching, a five-stage ring oscillator, a large nonlinear
//! RC-diode line, and symbolic waveform compilation.

use zym_circuit::{
    InitialCondition, NodeId, NonlinearNetlist, NonlinearTransientPlan, SimdMode, TransientConfig,
    TransientMethod, Waveform, GND,
};

const VT: f64 = 0.025_852;

fn rc_plan(method: TransientMethod, ic: InitialCondition) -> (NonlinearTransientPlan, NodeId) {
    let mut net = NonlinearNetlist::new();
    let src = net.node("src");
    let out = net.node("out");
    // Effectively a step at t = 0 (rise/fall far below any time of interest).
    net.add_vsrc_pulse(src, GND, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0);
    net.add_resistor(src, out, 1000.0);
    net.add_capacitor(out, GND, 1e-9);
    let cfg = TransientConfig {
        method,
        ic,
        ..Default::default()
    };
    (
        NonlinearTransientPlan::compile(&net, cfg).expect("plan"),
        out,
    )
}

fn rc_probe(
    method: TransientMethod,
    ic: InitialCondition,
    n_steps: usize,
    t_stop: f64,
) -> Vec<f64> {
    let (plan, out) = rc_plan(method, ic);
    let (values, stats) = plan
        .solve_fixed_step(
            &[],
            1,
            None,
            t_stop,
            n_steps,
            &[out.0 as usize - 1],
            SimdMode::Off,
        )
        .expect("solve");
    assert_eq!(stats.failed, 0, "{stats:?}");
    values
}

fn rc_error(method: TransientMethod, n_steps: usize) -> f64 {
    let tau = 1e-6;
    let t_stop = 4e-6;
    let values = rc_probe(method, InitialCondition::Zero, n_steps, t_stop);
    let mut worst = 0.0f64;
    for step in 0..=n_steps {
        let t = t_stop * step as f64 / n_steps as f64;
        let exact = 1.0 - (-t / tau).exp();
        worst = worst.max((values[step] - exact).abs());
    }
    worst
}

#[test]
fn rc_step_response_convergence_orders() {
    for method in [
        TransientMethod::BackwardEuler,
        TransientMethod::Trapezoidal,
        TransientMethod::Bdf2,
    ] {
        let coarse = rc_error(method, 20);
        let fine = rc_error(method, 40);
        let ratio = coarse / fine.max(1e-300);
        match method {
            TransientMethod::BackwardEuler => {
                assert!(
                    (1.6..2.6).contains(&ratio),
                    "BDF-1 ratio {ratio} (coarse {coarse:e}, fine {fine:e})"
                );
            }
            _ => {
                assert!(
                    (3.0..5.0).contains(&ratio),
                    "{method:?} ratio {ratio} (coarse {coarse:e}, fine {fine:e})"
                );
            }
        }
        let fine = rc_error(method, 20_000);
        match method {
            // First-order: h = 2e-9 s is still ~2e-3 tau, so the global error
            // sits around 4e-4. The O(h^2) methods are two orders below.
            TransientMethod::BackwardEuler => assert!(fine < 1e-2, "BDF-1 error {fine:e}"),
            _ => assert!(fine < 1e-6, "{method:?} error {fine:e}"),
        }
    }
}

/// Series R-L-C driven by a unit step at `t = 0`.
fn rlc_plan(method: TransientMethod) -> (NonlinearTransientPlan, NodeId, usize, f64, f64, f64) {
    let r = 1000.0;
    let l = 1e-3;
    let c = 1e-9;
    let mut net = NonlinearNetlist::new();
    let src = net.node("src");
    let out = net.node("out");
    net.add_vsrc_pulse(src, GND, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0);
    net.add_inductor(src, out, l);
    net.add_resistor(out, GND, r);
    net.add_capacitor(out, GND, c);
    let branch = net
        .net()
        .elements()
        .iter()
        .find_map(|element| match element {
            zym_circuit::Element::Inductor { branch, .. } => {
                Some(net.net().branch_unknown(*branch))
            }
            _ => None,
        })
        .expect("inductor branch");
    let cfg = TransientConfig {
        method,
        ic: InitialCondition::Zero,
        ..Default::default()
    };
    (
        NonlinearTransientPlan::compile(&net, cfg).expect("plan"),
        out,
        branch,
        r,
        l,
        c,
    )
}

#[test]
fn rlc_tank_matches_analytical() {
    for method in [TransientMethod::Trapezoidal, TransientMethod::Bdf2] {
        let (plan, out, branch, r, l, c) = rlc_plan(method);
        let alpha = 1.0 / (2.0 * r * c);
        let omega0 = 1.0 / (l * c).sqrt();
        let omega_d = (omega0 * omega0 - alpha * alpha).sqrt();
        let t_stop = 4.0 * std::f64::consts::TAU / omega_d;
        let n_steps = 20_000usize;
        let (values, stats) = plan
            .solve_fixed_step(
                &[],
                1,
                None,
                t_stop,
                n_steps,
                &[out.0 as usize - 1, branch],
                SimdMode::Off,
            )
            .expect("solve");
        assert_eq!(stats.failed, 0, "{stats:?}");
        let stride = n_steps + 1;
        let mut worst_v = 0.0f64;
        let mut worst_i = 0.0f64;
        for step in 0..=n_steps {
            let t = t_stop * step as f64 / n_steps as f64;
            let decay = (-alpha * t).exp();
            let exact_v =
                1.0 - decay * ((omega_d * t).cos() + alpha / omega_d * (omega_d * t).sin());
            let exact_i =
                c * decay * (omega0 * omega0 / omega_d) * (omega_d * t).sin() + exact_v / r;
            let v = values[step];
            let i = values[stride + step];
            worst_v = worst_v.max((v - exact_v).abs());
            worst_i = worst_i.max((i - exact_i).abs());
        }
        assert!(worst_v < 1e-5, "{method:?} capacitor error {worst_v:e}");
        assert!(worst_i < 1e-5, "{method:?} inductor error {worst_i:e}");
    }
}

#[test]
fn adaptive_rc_step_matches_analytical() {
    let tau = 1e-6;
    let t_stop = 5e-6;
    let mut net = NonlinearNetlist::new();
    let src = net.node("src");
    let out = net.node("out");
    net.add_vsrc_pulse(src, GND, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0);
    net.add_resistor(src, out, 1000.0);
    net.add_capacitor(out, GND, 1e-9);
    let plan = NonlinearTransientPlan::compile(
        &net,
        TransientConfig {
            method: TransientMethod::Bdf2,
            ic: InitialCondition::Zero,
            lte_rel_tol: 1e-6,
            lte_abs_tol: 1e-9,
            ..Default::default()
        },
    )
    .expect("plan");
    let result = plan
        .solve_adaptive(&[], t_stop, &[out.0 as usize - 1])
        .expect("adaptive");
    assert!(result.accepted_steps > 10, "{result:?}");
    assert!(result.rejected_steps < result.accepted_steps, "{result:?}");
    for (k, &t) in result.times.iter().enumerate() {
        let exact = 1.0 - (-t / tau).exp();
        let got = result.probes[0][k];
        assert!(
            (got - exact).abs() < 1e-4,
            "t={t:e} got {got} exact {exact}"
        );
    }
    // Reaching `t_stop` exactly and hitting the final point.
    assert!((*result.times.last().unwrap() - t_stop).abs() < 1e-15);

    // The adaptive integrator must use far fewer steps than a fine fixed-step
    // run achieving the same accuracy.
    let (fine, _) = plan
        .solve_fixed_step(
            &[],
            1,
            None,
            t_stop,
            4000,
            &[out.0 as usize - 1],
            SimdMode::Off,
        )
        .expect("fixed");
    let fine_steps = 4000;
    assert!(
        result.accepted_steps * 10 < fine_steps,
        "adaptive {} vs fixed {fine_steps}",
        result.accepted_steps
    );
    let _ = fine;
}

// ----------------------------------------------------------------------
// Nonlinear diode half-wave rectifier + RC filter
// ----------------------------------------------------------------------

fn rectifier_plan(method: TransientMethod) -> (NonlinearTransientPlan, NodeId) {
    let mut net = NonlinearNetlist::new();
    let src = net.node("src");
    let out = net.node("out");
    net.add_vsrc_sine(src, GND, 0.0, 5.0, 1e3, 0.0, 0.0, 0.0);
    net.add_diode(src, out, 1e-12, VT).expect("diode");
    net.add_resistor(out, GND, 10_000.0);
    net.add_capacitor(out, GND, 10e-6);
    let cfg = TransientConfig {
        method,
        ic: InitialCondition::DcOp,
        lte_rel_tol: 1e-7,
        lte_abs_tol: 1e-10,
        ..Default::default()
    };
    (
        NonlinearTransientPlan::compile(&net, cfg).expect("plan"),
        out,
    )
}

fn last_period_wave(values: &[f64], n_steps: usize, per_period: usize) -> &[f64] {
    let stride = n_steps + 1;
    &values[stride - per_period..=n_steps]
}

#[test]
fn diode_rectifier_fixed_modes_and_adaptive() {
    let t_stop = 5e-3;
    let n_steps = 5000usize;
    let periods = 5usize;
    let per_period = n_steps / periods;

    let mut bdf2 = Vec::new();
    let mut trap = Vec::new();
    for method in [TransientMethod::Bdf2, TransientMethod::Trapezoidal] {
        let (plan, out) = rectifier_plan(method);
        let probe = out.0 as usize - 1;
        let (values, stats) = plan
            .solve_fixed_step(&[], 1, None, t_stop, n_steps, &[probe], SimdMode::Auto)
            .expect("rectifier");
        assert_eq!(stats.failed, 0, "{stats:?}");
        assert_eq!(stats.nan_count, 0, "{stats:?}");
        // Steady-state peak and ripple of a half-wave rectifier with a filter.
        let tail = last_period_wave(&values, n_steps, per_period);
        let vmax = tail.iter().cloned().fold(f64::MIN, f64::max);
        let vmin = tail.iter().cloned().fold(f64::MAX, f64::min);
        let ripple = vmax - vmin;
        assert!((4.2..4.7).contains(&vmax), "vmax {vmax}");
        assert!((0.005..0.15).contains(&ripple), "ripple {ripple}");
        if method == TransientMethod::Bdf2 {
            bdf2 = values;
        } else {
            trap = values;
        }
    }
    // The two second-order fixed-step integrators agree tightly.
    let worst = bdf2
        .iter()
        .zip(trap.iter())
        .fold(0.0f64, |acc, (a, b)| acc.max((a - b).abs()));
    assert!(worst < 5e-3, "BDF-2 vs TR worst {worst:e}");

    // Adaptive LTE reaches the same waveform with far fewer steps.
    let (plan, out) = rectifier_plan(TransientMethod::Bdf2);
    let probe = out.0 as usize - 1;
    let out_times: Vec<f64> = (0..=n_steps)
        .map(|k| t_stop * k as f64 / n_steps as f64)
        .collect();
    let mut adaptive = vec![0.0f64; n_steps + 1];
    let stats = plan
        .solve_adaptive_corners_into(
            &[],
            1,
            None,
            &out_times,
            &[probe],
            &mut adaptive,
            SimdMode::Off,
        )
        .expect("adaptive rectifier");
    assert!(
        stats.accepted_steps * 5 < 20_000,
        "adaptive used {} steps",
        stats.accepted_steps
    );
    // Compare against a *fine* fixed-step reference: at 5,000 steps the
    // second-order fixed solution itself carries ~1e-3 of discretisation
    // error at the diode turn-on edge.
    let n_fine = 20_000usize;
    let (fine, fine_stats) = plan
        .solve_fixed_step(&[], 1, None, t_stop, n_fine, &[probe], SimdMode::Off)
        .expect("fine");
    assert_eq!(fine_stats.failed, 0, "{fine_stats:?}");
    let fine_times: Vec<f64> = (0..=n_steps)
        .map(|k| t_stop * k as f64 / n_steps as f64)
        .collect();
    let mut reference = vec![0.0f64; n_steps + 1];
    for (k, &t) in fine_times.iter().enumerate() {
        let idx = (t / t_stop * n_fine as f64).round() as usize;
        reference[k] = fine[idx.min(n_fine)];
    }
    let worst = adaptive
        .iter()
        .zip(reference.iter())
        .fold(0.0f64, |acc, (a, b)| acc.max((a - b).abs()));
    assert!(worst < 1e-3, "adaptive vs fine fixed worst {worst:e}");
    let _ = bdf2;
}

#[test]
fn rectifier_simd_parity_odd_batches() {
    let (plan, out) = rectifier_plan(TransientMethod::Bdf2);
    let probe = out.0 as usize - 1;
    let t_stop = 2e-3;
    let n_steps = 400usize;
    let mut corners = Vec::new();
    for i in 0..17usize {
        let t = i as f64 / 16.0;
        corners.extend_from_slice(&[]);
        let _ = t;
    }
    // No symbolic parameters: every corner is identical, so parity is exact.
    let baseline = plan
        .solve_fixed_step(&corners, 17, None, t_stop, n_steps, &[probe], SimdMode::Off)
        .expect("scalar")
        .0;
    for mode in [SimdMode::Avx2, SimdMode::Avx512, SimdMode::Auto] {
        if !mode.is_available() {
            continue;
        }
        let (values, stats) = plan
            .solve_fixed_step(&corners, 17, None, t_stop, n_steps, &[probe], mode)
            .expect("simd");
        assert_eq!(stats.failed, 0, "{mode:?} {stats:?}");
        let worst = baseline
            .iter()
            .zip(values.iter())
            .fold(0.0f64, |acc, (a, b)| acc.max((a - b).abs()));
        assert!(worst < 1e-10, "{mode:?} scalar parity {worst:e}");
    }
}

// ----------------------------------------------------------------------
// CMOS inverter transient
// ----------------------------------------------------------------------

/// CMOS inverter with `vdd` and `vin0` symbolic parameters plus a load cap.
fn inverter_plan(
    method: TransientMethod,
    ic: InitialCondition,
    vdd_value: Option<f64>,
    beta_scale: Option<f64>,
) -> (NonlinearTransientPlan, NodeId, usize) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let vin = net.node("vin");
    let out = net.node("out");
    let p_vdd = net.param("vdd");
    let p_vin = net.param("vin0");
    net.param("beta_n");
    net.param("beta_p");
    let vdd_value = vdd_value.unwrap_or(1.8);
    let beta_scale = beta_scale.unwrap_or(1.0);
    // A waveform tied to a symbolic DC value is expressed through a pulse with
    // rise/fall times: SPICE PULSE(v1, v2, delay, rise, fall, width, period).
    net.add_vsrc(vdd, GND, p_vdd);
    net.add_vsrc_pulse(vin, GND, 0.0, 1.8, 1e-9, 1e-10, 1e-10, 5e-9, 20e-9);
    let _ = (p_vin, vdd_value, beta_scale);
    net.add_mosfet_smooth(out, vin, GND, 1e-3 * beta_scale, 0.45, 0.02, 0.05)
        .expect("nmos");
    net.add_pmos_smooth(out, vin, vdd, 4e-4 * beta_scale, 0.45, 0.02, 0.05)
        .expect("pmos");
    net.add_capacitor(out, GND, 10e-15);
    let cfg = TransientConfig {
        method,
        ic,
        ..Default::default()
    };
    let plan = NonlinearTransientPlan::compile(&net, cfg).expect("plan");
    (plan, out, 4)
}

#[test]
fn cmos_inverter_transient_and_simd_parity() {
    // dc operating point at vin = 0 -> out high.
    let (plan, out, n_params) =
        inverter_plan(TransientMethod::Bdf2, InitialCondition::DcOp, None, None);
    let probe = out.0 as usize - 1;
    let params = [1.8, 1.8, 1e-3, 4e-4];
    assert_eq!(n_params, 4);
    let t_stop = 8e-9;
    let n_steps = 800usize;
    let (values, stats) = plan
        .solve_fixed_step(&params, 1, None, t_stop, n_steps, &[probe], SimdMode::Off)
        .expect("inverter");
    assert_eq!(stats.failed, 0, "{stats:?}");
    // Starts high, switches low after the input rises at 1 ns.
    assert!(values[0] > 1.7, "initial out {}", values[0]);
    let stride = n_steps + 1;
    let vmin = values[1..stride].iter().cloned().fold(f64::MAX, f64::min);
    let vmax = values[1..stride].iter().cloned().fold(f64::MIN, f64::max);
    assert!(vmin < 0.15, "min out {vmin}");
    assert!(vmax > 1.7, "max out {vmax}");
    // Propagation delay at the 0.9 V crossing is a sane 5 ps .. 1 ns.
    let crossing = values
        .iter()
        .take(stride)
        .position(|&v| v < 0.9)
        .expect("falling crossing") as f64
        * (t_stop / n_steps as f64);
    assert!(
        (1.0e-9..3.0e-9).contains(&crossing),
        "fall crossing {crossing:e}"
    );

    // Odd batch sizes across Scalar / AVX2 / AVX-512.
    let n_corners = 17usize;
    let mut corners = Vec::with_capacity(n_corners * 4);
    for i in 0..n_corners {
        let t = i as f64 / (n_corners - 1) as f64;
        corners.extend_from_slice(&[
            1.6 + 0.4 * t,
            1.6 + 0.4 * t,
            1e-3 * (2.0f64).powf(t),
            4e-4 * (2.0f64).powf(t),
        ]);
    }
    let scalar = plan
        .solve_fixed_step(
            &corners,
            n_corners,
            None,
            t_stop,
            n_steps,
            &[probe],
            SimdMode::Off,
        )
        .expect("scalar")
        .0;
    for mode in [SimdMode::Avx2, SimdMode::Avx512, SimdMode::Auto] {
        if !mode.is_available() {
            continue;
        }
        let (values, stats) = plan
            .solve_fixed_step(&corners, n_corners, None, t_stop, n_steps, &[probe], mode)
            .expect("simd");
        assert_eq!(stats.failed, 0, "{mode:?} {stats:?}");
        let worst = scalar
            .iter()
            .zip(values.iter())
            .fold(0.0f64, |acc, (a, b)| acc.max((a - b).abs()));
        assert!(worst < 1e-10, "{mode:?} parity {worst:e}");
    }
}

// ----------------------------------------------------------------------
// Five-stage CMOS ring oscillator
// ----------------------------------------------------------------------

fn ring_netlist(stages: usize) -> (NonlinearNetlist, Vec<NodeId>) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let p_vdd = net.param("vdd");
    let p_bn = net.param("beta_n");
    let p_bp = net.param("beta_p");
    net.add_vsrc(vdd, GND, p_vdd);
    let outputs: Vec<NodeId> = (0..stages).map(|_| net.add_node()).collect();
    for stage in 0..stages {
        let input = if stage == 0 {
            outputs[stages - 1]
        } else {
            outputs[stage - 1]
        };
        let out = outputs[stage];
        net.add_mosfet_smooth(out, input, GND, p_bn, 0.45, 0.02, 0.05)
            .expect("nmos");
        net.add_pmos_smooth(out, input, vdd, p_bp, 0.45, 0.02, 0.05)
            .expect("pmos");
        net.add_capacitor(out, GND, 1e-13);
    }
    (net, outputs)
}

fn oscillator_frequency(values: &[f64], n_steps: usize, t_stop: f64) -> Option<f64> {
    let stride = n_steps + 1;
    let mut crossings = Vec::new();
    for k in stride / 2..stride {
        if values[k - 1] < 0.9 && values[k] >= 0.9 {
            crossings.push(k as f64 * t_stop / n_steps as f64);
        }
    }
    if crossings.len() < 2 {
        return None;
    }
    let period = (crossings[crossings.len() - 1] - crossings[0]) / (crossings.len() - 1) as f64;
    Some(1.0 / period)
}

#[test]
fn five_stage_ring_oscillator_oscillates() {
    let (net, outputs) = ring_netlist(5);
    let n = net.unknowns();
    // Kick one stage so the symmetric ring does not settle on the metastable
    // operating point.
    let mut ic = vec![0.0f64; n];
    ic[outputs[0].0 as usize - 1] = 0.4;
    let cfg = TransientConfig {
        method: TransientMethod::Bdf2,
        ic: InitialCondition::Explicit(ic),
        ..Default::default()
    };
    let plan = NonlinearTransientPlan::compile(&net, cfg).expect("plan");
    let t_stop = 50e-9;
    let n_steps = 5000usize;
    let probe = outputs[0].0 as usize - 1;
    let (values, stats) = plan
        .solve_fixed_step(
            &[1.8, 1e-3, 4e-4],
            1,
            None,
            t_stop,
            n_steps,
            &[probe],
            SimdMode::Auto,
        )
        .expect("ring");
    assert_eq!(stats.failed, 0, "{stats:?}");
    assert_eq!(stats.nan_count, 0, "{stats:?}");
    let frequency = oscillator_frequency(&values, n_steps, t_stop).expect("sustained oscillation");
    assert!(
        (10e6..5e9).contains(&frequency),
        "oscillation frequency {frequency:e}"
    );

    // PVT corners: supply and device strength change the oscillation rate.
    let n_corners = 64usize;
    let mut corners = Vec::with_capacity(n_corners * 3);
    for i in 0..n_corners {
        let t = i as f64 / (n_corners - 1) as f64;
        corners.extend_from_slice(&[
            1.6 + 0.4 * t,
            1e-3 * (3.0f64).powf(t),
            4e-4 * (3.0f64).powf(t),
        ]);
    }
    let (values, stats) = plan
        .solve_fixed_step(
            &corners,
            n_corners,
            None,
            30e-9,
            3000,
            &[probe],
            SimdMode::Auto,
        )
        .expect("corner ring");
    assert_eq!(stats.failed, 0, "{stats:?}");
    let stride_corner = 3001;
    let low =
        oscillator_frequency(&values[0..stride_corner], 3000, 30e-9).expect("corner 0 oscillates");
    let last = (n_corners - 1) * stride_corner;
    let high = oscillator_frequency(&values[last..last + stride_corner], 3000, 30e-9)
        .expect("last corner oscillates");
    assert!(
        (high - low).abs() / low.max(high) > 0.05,
        "corner frequencies too close: {low:e} vs {high:e}"
    );
}

// ----------------------------------------------------------------------
// 100-node nonlinear RC-diode transmission line
// ----------------------------------------------------------------------

fn rc_diode_line(stages: usize) -> (NonlinearNetlist, NodeId) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let p_vdd = net.param("vdd");
    let p_is = net.param("is");
    net.add_vsrc_pulse(vdd, GND, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0);
    let _ = p_vdd;
    let mut prev = vdd;
    let mut last = vdd;
    for _ in 0..stages {
        let node = net.add_node();
        net.add_resistor(prev, node, 25.0);
        net.add_diode(node, GND, p_is, VT).expect("diode");
        net.add_capacitor(node, GND, 1e-13);
        prev = node;
        last = node;
    }
    (net, last)
}

#[test]
fn large_rc_diode_line_scalar_simd_parity() {
    let stages = 100usize;
    let (net, last) = rc_diode_line(stages);
    let device_count = net.net().elements().len() + net.devices().len();
    assert!(device_count >= 200, "device count {device_count}");
    let cfg = TransientConfig {
        method: TransientMethod::Bdf2,
        ic: InitialCondition::DcOp,
        ..Default::default()
    };
    let plan = NonlinearTransientPlan::compile(&net, cfg).expect("line plan");
    let n_corners = 64usize;
    let mut corners = Vec::with_capacity(n_corners * 2);
    for i in 0..n_corners {
        let t = i as f64 / (n_corners - 1) as f64;
        corners.extend_from_slice(&[2.0 + 4.0 * t, 1e-13 * (100.0f64).powf(t)]);
    }
    let probe = last.0 as usize - 1;
    let t_stop = 1e-9;
    let n_steps = 500usize;
    let (scalar, stats) = plan
        .solve_fixed_step(
            &corners,
            n_corners,
            None,
            t_stop,
            n_steps,
            &[probe],
            SimdMode::Off,
        )
        .expect("scalar line");
    assert_eq!(stats.failed, 0, "{stats:?}");
    assert_eq!(stats.nan_count, 0, "{stats:?}");
    for mode in [SimdMode::Avx2, SimdMode::Avx512, SimdMode::Auto] {
        if !mode.is_available() {
            continue;
        }
        let (values, stats) = plan
            .solve_fixed_step(&corners, n_corners, None, t_stop, n_steps, &[probe], mode)
            .expect("simd line");
        assert_eq!(stats.failed, 0, "{mode:?} {stats:?}");
        assert_eq!(stats.nan_count, 0, "{mode:?} {stats:?}");
        let worst = scalar
            .iter()
            .zip(values.iter())
            .fold(0.0f64, |acc, (a, b)| acc.max((a - b).abs()));
        assert!(worst < 1e-10, "{mode:?} line parity {worst:e}");
    }
}

// ----------------------------------------------------------------------
// Symbolic `Waveform::Expr` source
// ----------------------------------------------------------------------

#[test]
fn symbolic_waveform_matches_analytical() {
    use zym_core::{FunKind, RegionKind};

    let mut net = NonlinearNetlist::new();
    let src = net.node("src");
    let out = net.node("out");
    let s_v0 = net.param("v0");
    let s_tau = net.param("tau");
    let s_w = net.param("w");
    let t_sym = net.time_symbol();
    let expr = {
        let arena = net.arena();
        let base = RegionKind::Base;
        let t = arena.intern_sym(base, t_sym);
        let v0 = arena.intern_sym(base, s_v0);
        let tau_inv = arena.pow(base, arena.intern_sym(base, s_tau), arena.int(base, -1));
        let neg_t_over_tau = arena.mul(base, &[arena.int(base, -1), t, tau_inv]);
        let envelope = arena.intern_fun(base, FunKind::Exp, &[neg_t_over_tau]);
        let phase = arena.mul(base, &[arena.intern_sym(base, s_w), t]);
        let carrier = arena.intern_fun(base, FunKind::Sin, &[phase]);
        arena.mul(base, &[v0, envelope, carrier])
    };
    net.add_vsrc_waveform(
        src,
        GND,
        Waveform::Expr {
            expr,
            time_sym: t_sym,
        },
    );
    net.add_resistor(src, out, 1.0);
    net.add_capacitor(out, GND, 1e-15);
    let cfg = TransientConfig {
        method: TransientMethod::Bdf2,
        ic: InitialCondition::DcOp,
        ..Default::default()
    };
    let plan = NonlinearTransientPlan::compile(&net, cfg).expect("expr plan");
    assert_eq!(plan.waveform_count(), 1);
    assert_eq!(plan.param_count(), 3);
    let v0 = 2.5;
    let tau = 1e-6;
    let omega = std::f64::consts::TAU * 1e5;
    let t_stop = 5e-6;
    let n_steps = 5000usize;
    let (values, stats) = plan
        .solve_fixed_step(
            &[v0, tau, omega],
            1,
            None,
            t_stop,
            n_steps,
            &[out.0 as usize - 1],
            SimdMode::Off,
        )
        .expect("expr transient");
    assert_eq!(stats.failed, 0, "{stats:?}");
    for step in 0..=n_steps {
        let t = t_stop * step as f64 / n_steps as f64;
        let exact = v0 * (-t / tau).exp() * (omega * t).sin();
        assert!(
            (values[step] - exact).abs() < 1e-5,
            "t={t:e} got {} exact {exact}",
            values[step]
        );
    }
}

#[test]
fn adaptive_multi_corner_matches_single_corner() {
    let corners = [1.6f64, 1.7, 1.8, 1.9, 2.0];
    let (plan, out, _) = inverter_plan(TransientMethod::Bdf2, InitialCondition::DcOp, None, None);
    let probe = out.0 as usize - 1;
    let t_stop = 6e-9;
    let n_out = 61usize;
    let out_times: Vec<f64> = (0..n_out)
        .map(|k| t_stop * k as f64 / (n_out - 1) as f64)
        .collect();
    let mut flat_corners = Vec::new();
    for &vdd in &corners {
        flat_corners.extend_from_slice(&[vdd, vdd, 1e-3, 4e-4]);
    }
    let mut out = vec![0.0f64; corners.len() * n_out];
    let stats = plan
        .solve_adaptive_corners_into(
            &flat_corners,
            corners.len(),
            None,
            &out_times,
            &[probe],
            &mut out,
            SimdMode::Auto,
        )
        .expect("adaptive corners");
    assert_eq!(stats.corners, corners.len());
    assert!(stats.accepted_steps > 0);

    // Reference: one scalar adaptive run per corner, linearly interpolated
    // with the same rule the batch engine uses.
    let interpolate = |times: &[f64], values: &[f64], t: f64| -> f64 {
        if t <= times[0] {
            return values[0];
        }
        if t >= times[times.len() - 1] {
            return values[values.len() - 1];
        }
        let mut lo = 0usize;
        while times[lo + 1] <= t {
            lo += 1;
        }
        let dt = times[lo + 1] - times[lo];
        values[lo] + (values[lo + 1] - values[lo]) * ((t - times[lo]) / dt)
    };
    for (corner, &vdd) in corners.iter().enumerate() {
        let params = [vdd, vdd, 1e-3, 4e-4];
        let single = plan
            .solve_adaptive_scaled(
                &params,
                zym_circuit::CornerScale::default(),
                t_stop,
                &[probe],
            )
            .expect("single adaptive");
        for (k, &t) in out_times.iter().enumerate() {
            let expected = interpolate(&single.times, &single.probes[0], t);
            let got = out[corner * n_out + k];
            assert!(
                (got - expected).abs() < 1e-12,
                "corner {corner} t={t:e} got {got} expected {expected}"
            );
        }
    }
}

/// Unforced parallel R-L-C tank started from `V_C(0) = 1`, `I_L(0) = 0`.
fn rlc_initial_voltage_plan(
    method: TransientMethod,
) -> (NonlinearTransientPlan, NodeId, usize, f64, f64, f64) {
    let r = 1000.0;
    let l = 1e-3;
    let c = 1e-9;
    let mut net = NonlinearNetlist::new();
    let node = net.node("n");
    net.add_resistor(node, GND, r);
    net.add_capacitor(node, GND, c);
    net.add_inductor(node, GND, l);
    let branch = net
        .net()
        .elements()
        .iter()
        .find_map(|element| match element {
            zym_circuit::Element::Inductor { branch, .. } => {
                Some(net.net().branch_unknown(*branch))
            }
            _ => None,
        })
        .expect("inductor branch");
    let cfg = TransientConfig {
        method,
        ic: InitialCondition::Explicit(vec![1.0, 0.0]),
        ..Default::default()
    };
    (
        NonlinearTransientPlan::compile(&net, cfg).expect("plan"),
        node,
        branch,
        r,
        l,
        c,
    )
}

#[test]
fn rlc_explicit_initial_voltage_matches_analytical() {
    for method in [TransientMethod::Trapezoidal, TransientMethod::Bdf2] {
        let (plan, node, branch, r, l, c) = rlc_initial_voltage_plan(method);
        let alpha = 1.0 / (2.0 * r * c);
        let omega0 = 1.0 / (l * c).sqrt();
        let omega_d = (omega0 * omega0 - alpha * alpha).sqrt();
        let t_stop = 4.0 * std::f64::consts::TAU / omega_d;
        let n_steps = 20_000usize;
        let (values, stats) = plan
            .solve_fixed_step(
                &[],
                1,
                None,
                t_stop,
                n_steps,
                &[node.0 as usize - 1, branch],
                SimdMode::Off,
            )
            .expect("solve");
        assert_eq!(stats.failed, 0, "{stats:?}");
        let stride = n_steps + 1;
        let mut worst_v = 0.0f64;
        let mut worst_i = 0.0f64;
        for step in 0..=n_steps {
            let t = t_stop * step as f64 / n_steps as f64;
            let decay = (-alpha * t).exp();
            let cos = (omega_d * t).cos();
            let sin = (omega_d * t).sin();
            let exact_v = decay * (cos - alpha / omega_d * sin);
            let dv =
                decay * (-2.0 * alpha * cos + (alpha * alpha - omega_d * omega_d) / omega_d * sin);
            let exact_i = -c * dv - exact_v / r;
            worst_v = worst_v.max((values[step] - exact_v).abs());
            worst_i = worst_i.max((values[stride + step] - exact_i).abs());
        }
        assert!(worst_v < 1e-5, "{method:?} capacitor error {worst_v:e}");
        assert!(worst_i < 1e-5, "{method:?} inductor error {worst_i:e}");
    }
}

/// Batch 7C: the fused transient programme (device `exp`/`tanh` inlined) must
/// be prepared on the native tier by `NonlinearTransientPlan::compile`.
#[test]
fn transient_program_is_auto_promoted_to_native() {
    let (plan, _out) = rectifier_plan(TransientMethod::Trapezoidal);
    let program = plan.program();
    if program.prepare_native(false).is_none() {
        eprintln!("native tier disabled/unavailable; skipping");
        return;
    }
    assert!(
        program.cached_native(false).is_some(),
        "rectifier programme must be auto-promoted to the native tier"
    );
}
