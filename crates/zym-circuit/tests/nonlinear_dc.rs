//! compiled nonlinear DC / PVT Newton and DC -> AC linearization.

use zym_circuit::{
    AcPlanConfig, DcSolveConfig, Netlist, NodeId, NonlinearDcPlan, NonlinearNetlist, SimdMode,
    SparseAcPlan, GND,
};

const VT: f64 = 0.025_852_0;
const IS: f64 = 1e-12;

/// Vdd -- R -- a -- diode -- GND
fn diode_circuit(vdd: f64, r: f64) -> (NonlinearNetlist, NodeId) {
    let mut net = NonlinearNetlist::new();
    let nvdd = net.node("vdd");
    let a = net.node("a");
    net.add_vsrc(nvdd, GND, vdd);
    net.add_resistor(nvdd, a, r);
    net.add_diode(a, GND, IS, 1.0 * VT).expect("diode");
    (net, a)
}

fn shockley(vd: f64) -> f64 {
    if vd / VT > 40.0 {
        let e = (40.0f64).exp();
        let pos = vd / VT - 40.0;
        IS * (e * (1.0 + pos) - 1.0)
    } else {
        IS * ((vd / VT).exp() - 1.0)
    }
}

#[test]
fn diode_resistor_kcl_forward_and_reverse() {
    for &vdd in &[-5.0, -0.1, 0.0, 0.6, 5.0, 10.0] {
        let (net, a) = diode_circuit(vdd, 1000.0);
        let plan = NonlinearDcPlan::compile(&net).expect("plan");
        let cfg = DcSolveConfig::default();
        let sol = plan.solve_single(&[], &cfg, SimdMode::Auto).expect("solve");
        let va = sol[a.0 as usize - 1];
        let kcl = (vdd - va) / 1000.0 - shockley(va);
        assert!(
            kcl.abs() < 1e-11,
            "vdd {vdd}: va={va}, kcl residual {kcl:e}"
        );
    }
}

#[test]
fn diode_simd_modes_match() {
    let (net, _) = diode_circuit(5.0, 1000.0);
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let cfg = DcSolveConfig::default();
    let scalar = plan.solve_single(&[], &cfg, SimdMode::Off).expect("scalar");
    for mode in [SimdMode::Avx2, SimdMode::Avx512, SimdMode::Auto] {
        let value = plan.solve_single(&[], &cfg, mode).expect("simd");
        for (a, b) in scalar.iter().zip(value.iter()) {
            assert!((a - b).abs() < 1e-11, "{mode:?}: {a} vs {b}");
        }
    }
}

fn inverter() -> (NonlinearNetlist, NodeId, NodeId) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let vin = net.node("vin");
    let out = net.node("out");
    let vsym = net.param("vin");
    net.add_vsrc(vdd, GND, 1.8);
    net.add_vsrc(vin, GND, vsym);
    net.add_mosfet_smooth(out, vin, GND, 1e-3, 0.45, 0.02, 0.05)
        .expect("nmos");
    net.add_pmos_smooth(out, vin, vdd, 4e-4, 0.45, 0.02, 0.05)
        .expect("pmos");
    (net, out, vin)
}

#[test]
fn cmos_inverter_transfer_curve() {
    let (net, out, _vin) = inverter();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let n = 100usize;
    let mut sweep = vec![0.0f64; n];
    for (i, value) in sweep.iter_mut().enumerate() {
        *value = 1.8 * i as f64 / (n - 1) as f64;
    }
    let cfg = DcSolveConfig::default();
    let mut sol = vec![0.0f64; n * plan.unknowns()];
    let result = plan
        .solve_dc_sweep_into(0, &sweep, &[0.0], &mut sol, &cfg, SimdMode::Auto)
        .expect("sweep");
    assert_eq!(result.failed, 0, "{result:?}");
    // Lockstep paths keep every point under 10 iterations; the scalar A/B
    // baseline restarts cold at each parallel chunk boundary.
    let max_iters = if SimdMode::Auto.width() > 1 { 10 } else { 13 };
    assert!(
        result.iterations.iter().all(|&it| it < max_iters),
        "iterations: {:?} residual {} fallbacks {}",
        result.iterations,
        result.max_residual,
        result.fallback_cases
    );
    assert!(
        result.avg_iterations < 8.0,
        "avg iterations {}",
        result.avg_iterations
    );
    assert!(
        result.max_residual < 1e-11,
        "residual {}",
        result.max_residual
    );
    let out_idx = out.0 as usize - 1;
    let vout: Vec<f64> = (0..n).map(|i| sol[i * plan.unknowns() + out_idx]).collect();
    for w in vout.windows(2) {
        assert!(w[1] <= w[0] + 1e-9, "non-monotonic: {} -> {}", w[0], w[1]);
    }
    assert!(vout[0] > 1.7, "vin=0 vout={}", vout[0]);
    assert!(vout[n - 1] < 0.1, "vin=1.8 vout={}", vout[n - 1]);
    let crossing = vout.iter().position(|&v| v < 0.9).expect("threshold");
    let vin_th = sweep[crossing];
    // Saturated-current balance: sqrt(bn)(Vin-Vth) = sqrt(bp)(Vdd-Vin-Vth).
    let s = (1e-3f64 / 4e-4).sqrt();
    let analytic = (1.8 + 0.45 * (s - 1.0)) / (s + 1.0);
    assert!(
        (vin_th - analytic).abs() < 0.03,
        "threshold {vin_th} vs analytic {analytic}"
    );
}

// ----------------------------------------------------------------------
// BJT common-emitter: DC balance and linearized AC gain vs finite difference
// ----------------------------------------------------------------------

fn bjt_ce() -> (NonlinearNetlist, NodeId, usize) {
    let mut net = NonlinearNetlist::new();
    let vcc = net.node("vcc");
    let vin = net.node("vin");
    let vout = net.node("vout");
    let vb = net.param("vb");
    net.add_vsrc(vcc, GND, 5.0);
    let source = net.add_vsrc(vin, GND, vb);
    net.add_resistor(vcc, vout, 2000.0);
    net.add_bjt_ebers_moll(vout, vin, GND, 1e-15, 100.0, 1.0, VT)
        .expect("bjt");
    (net, vout, source)
}

#[test]
fn bjt_ce_linearized_gain_matches_dc_perturbation() {
    let (net, out, source) = bjt_ce();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    // Tight tolerances keep the finite-difference reference below 1e-8.
    let cfg = DcSolveConfig {
        abs_tol_v: 1e-15,
        rel_tol_v: 1e-15,
        abs_tol_i: 1e-15,
        gmin: 0.0,
        ..DcSolveConfig::default()
    };
    let vb = 0.65;
    let dc = plan.solve_single(&[vb], &cfg, SimdMode::Auto).expect("dc");
    let out_idx = out.0 as usize - 1;
    let delta = 1e-4;
    let sample = |shift: f64| {
        plan.solve_single(&[vb + shift], &cfg, SimdMode::Auto)
            .expect("perturbed dc")[out_idx]
    };
    // Five-point central difference (O(h^4)) so the reference is far more
    // accurate than the 1e-8 comparison tolerance.
    let fd_gain = (sample(-2.0 * delta) - 8.0 * sample(-delta) + 8.0 * sample(delta)
        - sample(2.0 * delta))
        / (12.0 * delta);

    let mut options = AcPlanConfig::new(out, GND);
    options.excitation = Some(source);
    let ac = plan.linearize_ac_plan(&dc, &[vb], options).expect("ac");
    let gain = ac.solve_omega(1e-3).expect("gain");
    assert!(
        (gain[0] - fd_gain).abs() < 1e-8,
        "ac {} vs fd {}",
        gain[0],
        fd_gain
    );
    assert!(gain[1].abs() < 1e-12);
    assert!(fd_gain.abs() > 0.1, "gain too small: {fd_gain}");
}

// ----------------------------------------------------------------------
// MOSFET common source with Miller Cgd + CL: DC -> AC gain
// ----------------------------------------------------------------------

fn mosfet_cs() -> (NonlinearNetlist, NodeId, usize) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let vin = net.node("vin");
    let out = net.node("out");
    let vb = net.param("vin");
    net.add_vsrc(vdd, GND, 1.8);
    let source = net.add_vsrc(vin, GND, vb);
    net.add_resistor(vdd, out, 4700.0);
    net.add_mosfet_smooth(out, vin, GND, 2e-3, 0.5, 0.05, 0.05)
        .expect("nmos");
    net.add_capacitor(out, vin, 1e-12); // Miller Cgd
    net.add_capacitor(out, GND, 1e-11); // CL
    (net, out, source)
}

#[test]
fn mosfet_cs_linearized_gain_matches_dc_perturbation() {
    let (net, out, source) = mosfet_cs();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let cfg = DcSolveConfig {
        abs_tol_v: 1e-15,
        rel_tol_v: 1e-15,
        abs_tol_i: 1e-15,
        gmin: 0.0,
        ..DcSolveConfig::default()
    };
    let vb = 0.9;
    let dc = plan.solve_single(&[vb], &cfg, SimdMode::Auto).expect("dc");
    let out_idx = out.0 as usize - 1;
    let delta = 1e-4;
    let sample = |shift: f64| {
        plan.solve_single(&[vb + shift], &cfg, SimdMode::Auto)
            .expect("perturbed dc")[out_idx]
    };
    let fd_gain = (sample(-2.0 * delta) - 8.0 * sample(-delta) + 8.0 * sample(delta)
        - sample(2.0 * delta))
        / (12.0 * delta);
    let mut options = AcPlanConfig::new(out, GND);
    options.excitation = Some(source);
    let ac = plan.linearize_ac_plan(&dc, &[vb], options).expect("ac");
    // omega -> 0: capacitors open, gain is the DC small-signal gain.
    let gain = ac.solve_omega(1e-6).expect("gain");
    assert!(
        (gain[0] - fd_gain).abs() < 1e-8,
        "ac {} vs fd {}",
        gain[0],
        fd_gain
    );
    assert!(gain[1].abs() < 1e-10);
}

// ----------------------------------------------------------------------
// SIMD vs scalar parity over odd batch sizes
// ----------------------------------------------------------------------

fn parametrized_diode() -> (NonlinearNetlist, NodeId) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let a = net.node("a");
    let p_vdd = net.param("vdd");
    let p_r = net.param("r");
    let p_is = net.param("is");
    let p_nvt = net.param("nvt");
    net.add_vsrc(vdd, GND, p_vdd);
    net.add_resistor(vdd, a, p_r);
    net.add_diode(a, GND, p_is, p_nvt).expect("diode");
    (net, a)
}

fn parity_corners(n: usize, hard_first: bool) -> Vec<f64> {
    let mut corners = Vec::with_capacity(n * 4);
    for i in 0..n {
        let t = if n <= 1 {
            0.5
        } else {
            i as f64 / (n - 1) as f64
        };
        let vdd = -5.0 + 15.0 * t;
        let r = 100.0 * (1000.0f64).powf(t);
        let is = 1e-13 * (100.0f64).powf(t);
        let nvt = VT * (0.85 + 0.3 * t);
        corners.extend_from_slice(&[vdd, r, is, nvt]);
    }
    if hard_first && n > 0 {
        // A stiff, high-current corner: large forward bias and a tiny series
        // resistance. The solver must still match every other backend.
        corners[0..4].copy_from_slice(&[9.5, 5.0, 1e-8, 0.7 * VT]);
    }
    corners
}

#[test]
fn simd_modes_match_scalar_odd_batches() {
    let (net, _a) = parametrized_diode();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let cfg = DcSolveConfig::default();
    let n_unknowns = plan.unknowns();
    for &n_cases in &[1usize, 3, 4, 7, 8, 9, 17, 100] {
        let corners = parity_corners(n_cases, true);
        let mut reference = vec![0.0f64; n_cases * n_unknowns];
        let ref_result = plan
            .solve_batch_into(&corners, n_cases, &mut reference, &cfg, SimdMode::Off)
            .expect("scalar");
        assert_eq!(ref_result.failed, 0, "scalar n={n_cases}: {ref_result:?}");
        for mode in [SimdMode::Avx2, SimdMode::Avx512, SimdMode::Auto] {
            if !mode.is_available() {
                continue;
            }
            let mut got = vec![0.0f64; n_cases * n_unknowns];
            let result = plan
                .solve_batch_into(&corners, n_cases, &mut got, &cfg, mode)
                .expect("simd");
            assert_eq!(result.failed, 0, "{mode:?} n={n_cases}: {result:?}");
            let mut max_diff = 0.0f64;
            for (x, y) in reference.iter().zip(got.iter()) {
                max_diff = max_diff.max((x - y).abs());
            }
            assert!(
                max_diff < 1e-11,
                "{mode:?} n={n_cases}: max diff {max_diff:e}"
            );
        }
    }
}

#[test]
fn stiff_corner_continuation_does_not_fail_fast_path() {
    let (net, _a) = parametrized_diode();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    // A deliberately small fast-path budget: the stiff first case cannot
    // reach the operating point, so it must be rescued by continuation while
    // its easy neighbours still converge on the lockstep path.
    let cfg = DcSolveConfig {
        max_iters: 6,
        ..DcSolveConfig::default()
    };
    let n_cases = 8usize;
    let mut corners = parity_corners(n_cases, false);
    corners[0..4].copy_from_slice(&[10.0, 1.0, 1e-8, 0.7 * VT]);
    let mut out = vec![0.0f64; n_cases * plan.unknowns()];
    let result = plan
        .solve_batch_into(&corners, n_cases, &mut out, &cfg, SimdMode::Auto)
        .expect("solve");
    assert_eq!(result.failed, 0, "{result:?}");
    assert!(
        result.fallback_cases >= 1,
        "expected a continuation fallback, got {result:?}"
    );
}

// ----------------------------------------------------------------------
// End-to-end DC -> AC corners vs a manually linearized netlist
// ----------------------------------------------------------------------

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

#[test]
fn dc_then_ac_corners_matches_manual_linearization_and_adjoint() {
    let (net, out, source) = diode_rc_amp();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let n_corners = 8usize;
    let mut corners = Vec::with_capacity(n_corners * 5);
    for i in 0..n_corners {
        let t = i as f64 / (n_corners - 1) as f64;
        corners.extend_from_slice(&[
            1.0 + 4.0 * t,               // vin0
            200.0 * (50.0f64).powf(t),   // r
            1e-12 * (1000.0f64).powf(t), // c
            1e-12 * (10.0f64).powf(t),   // is
            VT * (0.9 + 0.2 * t),        // nvt
        ]);
    }
    let omegas = [1e-3, 1.0, 1e2, 1e5, 1e7];
    let mut options = AcPlanConfig::new(out, GND);
    options.excitation = Some(source);
    let cfg = DcSolveConfig::default();
    let result = plan
        .dc_then_ac_corners(&corners, n_corners, &omegas, options, &cfg, SimdMode::Auto)
        .expect("dc->ac");
    assert_eq!(result.dc.failed, 0, "{:?}", result.dc);
    assert!(result.dc.max_residual < 1e-11);

    let out_idx = out.0 as usize - 1;
    let n_freq = omegas.len();
    for corner in 0..n_corners {
        let params = &corners[corner * 5..(corner + 1) * 5];
        let (vin0, r, c, is, nvt) = (params[0], params[1], params[2], params[3], params[4]);
        let vout = result.dc_solutions[corner * plan.unknowns() + out_idx];
        let gd = is / nvt * (vout / nvt).exp();

        let mut manual = Netlist::new();
        let mvin = manual.node("vin");
        let mout = manual.node("out");
        let msrc = manual.add_vsrc(mvin, GND, vin0);
        manual.add_resistor(mvin, mout, r);
        manual.add_capacitor(mout, GND, c);
        manual.add_vccs(mout, GND, mout, GND, gd);
        let mut manual_options = AcPlanConfig::new(mout, GND);
        manual_options.excitation = Some(msrc);
        let manual_plan = SparseAcPlan::compile(&manual, manual_options).expect("manual ac");
        let mut re = vec![0.0f64; n_freq];
        let mut im = vec![0.0f64; n_freq];
        manual_plan
            .sweep_into(&omegas, &mut re, &mut im)
            .expect("manual sweep");
        for f in 0..n_freq {
            let got_re = result.ac_re[corner * n_freq + f];
            let got_im = result.ac_im[corner * n_freq + f];
            assert!(
                (got_re - re[f]).abs() < 1e-12 && (got_im - im[f]).abs() < 1e-12,
                "corner {corner} freq {f}: ({got_re},{got_im}) vs ({},{})",
                re[f],
                im[f]
            );
        }
        // Exact graded-adjoint sensitivities on the same DC-linearized plan.
        let elements: Vec<usize> = (0..manual_plan.value_count()).collect();
        let sweep = manual_plan
            .sweep_sensitivities(&omegas, &elements)
            .expect("adjoint");
        for f in 0..n_freq {
            let s = [0.0, omegas[f]];
            let direct = manual_plan
                .direct_sensitivities_at(s, &elements)
                .expect("direct");
            for (k, &value) in direct.iter().enumerate() {
                let got = sweep.sens[k * n_freq + f];
                let scale = value[0].abs().max(value[1].abs()).max(1.0);
                assert!(
                    (got[0] - value[0]).abs() < 1e-11 * scale
                        && (got[1] - value[1]).abs() < 1e-11 * scale,
                    "adjoint corner {corner} freq {f} elem {k}: {got:?} vs {value:?}"
                );
            }
        }
    }
}

// ----------------------------------------------------------------------
// Large nonlinear networks
// ----------------------------------------------------------------------

#[test]
fn large_diode_resistor_mesh_stress() {
    let stages = 200usize;
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let p_vdd = net.param("vdd");
    net.add_vsrc(vdd, GND, p_vdd);
    let mut prev = vdd;
    let mut nodes = Vec::new();
    for _ in 0..stages {
        let node = net.add_node();
        net.add_resistor(prev, node, 25.0);
        net.add_diode(node, GND, 1e-13, VT).expect("diode");
        prev = node;
        nodes.push(node);
    }
    let device_count = net.net().elements().len() + net.devices().len();
    assert!(device_count >= 400, "{device_count} devices");
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    assert!(plan.unknowns() >= 200);
    let n_cases = 4usize;
    let corners: Vec<f64> = (0..n_cases).map(|i| 2.0 + i as f64).collect();
    let mut out = vec![0.0f64; n_cases * plan.unknowns()];
    let cfg = DcSolveConfig::default();
    let result = plan
        .solve_batch_into(&corners, n_cases, &mut out, &cfg, SimdMode::Auto)
        .expect("solve");
    assert_eq!(result.failed, 0, "{result:?}");
    assert!(
        result.max_residual < 1e-10,
        "residual {}",
        result.max_residual
    );
    // The far end of the ladder is still a forward-biased diode stack.
    let last = nodes[stages - 1].0 as usize - 1;
    assert!(out[last] > 0.0 && out[last] < 3.0, "tail {}", out[last]);
}

#[test]
fn cascaded_cmos_chain_stress() {
    let stages = 120usize;
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let vin = net.node("vin");
    let p_vin = net.param("vin");
    net.add_vsrc(vdd, GND, 1.8);
    net.add_vsrc(vin, GND, p_vin);
    let mut prev = vin;
    for _ in 0..stages {
        let out = net.add_node();
        net.add_mosfet_smooth(out, prev, GND, 1e-3, 0.45, 0.02, 0.05)
            .expect("nmos");
        net.add_pmos_smooth(out, prev, vdd, 4e-4, 0.45, 0.02, 0.05)
            .expect("pmos");
        prev = out;
    }
    assert!(
        net.devices().len() >= 200,
        "{} devices",
        net.devices().len()
    );
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let corners = [0.0f64, 0.2, 0.9, 1.5, 1.8];
    let mut out = vec![0.0f64; corners.len() * plan.unknowns()];
    let cfg = DcSolveConfig::default();
    let result = plan
        .solve_batch_into(&corners, corners.len(), &mut out, &cfg, SimdMode::Auto)
        .expect("solve");
    assert_eq!(result.failed, 0, "{result:?}");
    assert!(
        result.max_residual < 1e-10,
        "residual {}",
        result.max_residual
    );
}

#[test]
fn dc_inductor_is_a_short_and_capacitor_is_open() {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let a = net.node("a");
    net.add_vsrc(vdd, GND, 10.0);
    net.add_resistor(vdd, a, 100.0);
    net.add_inductor(a, GND, 1e-3);
    net.add_capacitor(a, GND, 1e-6);
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let sol = plan
        .solve_single(&[], &DcSolveConfig::default(), SimdMode::Auto)
        .expect("solve");
    let n_nodes = net.nodes() as usize - 1;
    let va = sol[a.0 as usize - 1];
    let i_l = sol[n_nodes + 1];
    assert!(va.abs() < 1e-12, "inductor voltage {va}");
    assert!((i_l - 0.1).abs() < 1e-12, "inductor current {i_l}");
}

// ----------------------------------------------------------------------
// MOSFET common-source with Miller Cgd + CL: end-to-end DC -> AC corners
// ----------------------------------------------------------------------

fn mosfet_cs_pvt() -> (NonlinearNetlist, NodeId, usize) {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let vin = net.node("vin");
    let out = net.node("out");
    let p_vdd = net.param("vdd");
    let p_vin = net.param("vin0");
    let p_beta = net.param("beta");
    let p_vth = net.param("vth");
    let p_lambda = net.param("lambda");
    let p_rl = net.param("rl");
    let p_cgd = net.param("cgd");
    let p_cl = net.param("cl");
    net.add_vsrc(vdd, GND, p_vdd);
    let source = net.add_vsrc(vin, GND, p_vin);
    net.add_resistor(vdd, out, p_rl);
    net.add_mosfet_smooth(out, vin, GND, p_beta, p_vth, p_lambda, 0.05)
        .expect("nmos");
    net.add_capacitor(out, vin, p_cgd);
    net.add_capacitor(out, GND, p_cl);
    (net, out, source)
}

/// Exact small-signal derivatives of the smooth level-1 NMOS model used by
/// `add_mosfet_smooth` (independent analytic reference).
fn mosfet_ss(vgs: f64, vds: f64, beta: f64, vth: f64, lambda: f64, delta: f64) -> (f64, f64) {
    let arg = vgs - vth;
    let root = (arg * arg + delta * delta).sqrt();
    let vov = 0.5 * (arg + root);
    let dvov_dvgs = 0.5 * (1.0 + arg / root);
    let dv = vds - vov;
    let root2 = (dv * dv + delta * delta).sqrt();
    let vdse = 0.5 * (vds + vov - root2);
    let dvdse_dvds = 0.5 * (1.0 - dv / root2);
    let dvdse_dvov = 0.5 * (1.0 + dv / root2);
    let body = vov * vdse - 0.5 * vdse * vdse;
    let clm = 1.0 + lambda * vds;
    let gm = beta * (vdse + (vov - vdse) * dvdse_dvov) * dvov_dvgs * clm;
    let gds = beta * ((vov - vdse) * dvdse_dvds * clm + body * lambda);
    (gm, gds)
}

#[test]
fn mosfet_cs_dc_then_ac_corners_matches_manual_netlist() {
    let (net, out, source) = mosfet_cs_pvt();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let n_corners = 8usize;
    let n_params = 8usize;
    let mut corners = Vec::with_capacity(n_corners * n_params);
    for i in 0..n_corners {
        let t = i as f64 / (n_corners - 1) as f64;
        corners.extend_from_slice(&[
            1.8,                       // vdd
            0.62 + 0.30 * t,           // vin0
            1e-3 * (3.0f64).powf(t),   // beta
            0.45 + 0.10 * t,           // vth
            0.02 + 0.06 * t,           // lambda
            2200.0 * (3.0f64).powf(t), // rl
            2e-13 * (10.0f64).powf(t), // cgd
            5e-12 * (4.0f64).powf(t),  // cl
        ]);
    }
    let omegas = [1e-3, 1.0, 1e2, 1e5, 1e7];
    let mut options = AcPlanConfig::new(out, GND);
    options.excitation = Some(source);
    let cfg = DcSolveConfig::default();
    let result = plan
        .dc_then_ac_corners(&corners, n_corners, &omegas, options, &cfg, SimdMode::Auto)
        .expect("dc->ac");
    assert_eq!(result.dc.failed, 0, "{:?}", result.dc);
    assert!(result.dc.max_residual < 1e-11);

    let out_idx = out.0 as usize - 1;
    let n_freq = omegas.len();
    for corner in 0..n_corners {
        let p = &corners[corner * n_params..(corner + 1) * n_params];
        let (vdd, vin0, beta, vth, lambda, rl, cgd, cl) =
            (p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]);
        let vout = result.dc_solutions[corner * plan.unknowns() + out_idx];
        let (gm, gds) = mosfet_ss(vin0, vout, beta, vth, lambda, 0.05);

        // The fused symbolic derivatives must agree with the analytic model.
        let mut outs = vec![0.0f64; plan.output_count()];
        plan.eval_outputs_into(
            &result.dc_solutions[corner * plan.unknowns()..(corner + 1) * plan.unknowns()],
            &p,
            1,
            SimdMode::Auto,
            &mut outs,
        )
        .expect("eval");
        assert!(
            (outs[1] - gm).abs() <= 1e-9 * gm.abs().max(1e-12),
            "corner {corner}: symbolic gm {} vs analytic {gm}",
            outs[1]
        );
        assert!(
            (outs[2] - gds).abs() <= 1e-9 * gds.abs().max(1e-12),
            "corner {corner}: symbolic gds {} vs analytic {gds}",
            outs[2]
        );

        let mut manual = Netlist::new();
        let mvdd = manual.node("vdd");
        let mvin = manual.node("vin");
        let mout = manual.node("out");
        manual.add_vsrc(mvdd, GND, vdd);
        let msrc = manual.add_vsrc(mvin, GND, vin0);
        manual.add_resistor(mvdd, mout, rl);
        manual.add_vccs(mout, GND, mvin, GND, gm);
        manual.add_vccs(mout, GND, mout, GND, gds);
        manual.add_capacitor(mout, mvin, cgd);
        manual.add_capacitor(mout, GND, cl);
        let mut manual_options = AcPlanConfig::new(mout, GND);
        manual_options.excitation = Some(msrc);
        let manual_plan = SparseAcPlan::compile(&manual, manual_options).expect("manual ac");
        let mut re = vec![0.0f64; n_freq];
        let mut im = vec![0.0f64; n_freq];
        manual_plan
            .sweep_into(&omegas, &mut re, &mut im)
            .expect("manual sweep");
        for f in 0..n_freq {
            let got_re = result.ac_re[corner * n_freq + f];
            let got_im = result.ac_im[corner * n_freq + f];
            assert!(
                (got_re - re[f]).abs() < 1e-12 && (got_im - im[f]).abs() < 1e-12,
                "corner {corner} freq {f}: ({got_re},{got_im}) vs ({},{})",
                re[f],
                im[f]
            );
        }
    }
}

#[test]
fn solve_batch_into_with_status_reports_per_case_convergence() {
    let (net, _a) = diode_circuit(1.0, 1000.0);
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let config = DcSolveConfig::default();
    // `diode_circuit` bakes the values in, so the netlist has no parameters.
    let params: [f64; 0] = [];
    let n = plan.unknowns();

    let mut out = vec![0.0f64; n];
    let mut iterations = vec![0usize; 1];
    let mut residuals = vec![f64::INFINITY; 1];
    let mut converged = vec![false; 1];
    let fallback_cases = plan
        .solve_batch_into_with_status(
            &params,
            1,
            None,
            &mut out,
            &mut iterations,
            &mut residuals,
            &mut converged,
            &config,
            SimdMode::Auto,
        )
        .expect("status solve");

    let (expected, batch) = plan
        .solve_batch(&params, 1, &config, SimdMode::Auto)
        .expect("alloc solve");
    assert_eq!(fallback_cases, batch.fallback_cases);
    assert!(converged[0], "the single diode case must converge");
    assert!(iterations[0] > 0, "Newton must take at least one iteration");
    assert!(residuals[0] < 1e-9, "residual {} too large", residuals[0]);

    // The status buffers agree with the allocating solve's per-case reports.
    assert_eq!(out, expected);
    assert_eq!(iterations, batch.iterations);
    assert_eq!(converged, batch.converged_mask);
}

/// Batch 7C: the diode (`exp`) device programme must be compiled by the native
/// tier automatically after a solve, i.e. `auto_profitable` accepts a programme
/// whose only transcendental is inlined.
#[test]
fn diode_device_program_is_auto_promoted_to_native() {
    let (net, _a) = diode_circuit(0.6, 1000.0);
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let program = plan.program();
    if program.prepare_native(false).is_none() {
        eprintln!("native tier disabled/unavailable; skipping");
        return;
    }
    // `NonlinearDcPlan::compile` prepares the auto tier eagerly; the diode
    // programme must therefore already carry a cached native kernel.
    assert!(
        program.cached_native(false).is_some(),
        "diode exp programme must be auto-promoted at plan compile time"
    );
    let cfg = DcSolveConfig::default();
    let _ = plan.solve_single(&[], &cfg, SimdMode::Auto).expect("solve");
    assert!(
        program.cached_native(false).is_some(),
        "diode exp programme must be auto-promoted to the native tier"
    );
}
