//! N1 compatibility: canonical circuit names and their deprecated aliases.

#![allow(deprecated)]

use zym_circuit::{
    AcPlanOptions, DcSimdMode, DcSolveConfig, Netlist, NodeId, NonlinearDcPlan, NonlinearNetlist,
    SimdMode, SparseAcPlan, GND,
};

fn diode_netlist() -> (NonlinearNetlist, NodeId) {
    let mut net = NonlinearNetlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    let p_vin = net.param("vin0");
    let p_r = net.param("r");
    let p_is = net.param("is");
    let p_nvt = net.param("nvt");
    net.add_vsrc(vin, GND, p_vin);
    net.add_resistor(vin, out, p_r);
    net.add_diode(out, GND, p_is, p_nvt).expect("diode");
    (net, out)
}

fn rc_netlist() -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, 1000.0);
    net.add_capacitor(out, GND, 1e-9);
    (net, out)
}

#[test]
fn simd_mode_aliases_still_name_the_unified_enum() {
    let _: DcSimdMode = SimdMode::Auto;
    let _: DcSimdMode = zym_circuit::DcSimdMode::Off;
    let _: zym_circuit::AcSimdMode = SimdMode::Avx2;
    assert_eq!(SimdMode::Off.width(), 1);
}

#[test]
fn linearize_to_ac_forwards_to_linearize_ac_plan() {
    let (net, out) = diode_netlist();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let config = DcSolveConfig::default();
    let params = [1.0, 1000.0, 1e-12, 0.025_852_0];
    let dc = plan
        .solve_single(&params, &config, SimdMode::Auto)
        .expect("dc");
    let options = AcPlanOptions::new(out, GND);
    let canonical = plan
        .linearize_ac_plan(&dc, &params, options)
        .expect("canonical");
    let legacy = plan.linearize_to_ac(&dc, &params, options).expect("legacy");
    let omegas = [1.0, 1e3, 1e6];
    assert_eq!(
        canonical.sweep(&omegas).expect("canonical sweep"),
        legacy.sweep(&omegas).expect("legacy sweep")
    );
}

#[test]
fn solve_batch_into_status_forwards_to_with_status() {
    let (net, _out) = diode_netlist();
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let config = DcSolveConfig::default();
    let params = [1.0, 1000.0, 1e-12, 0.025_852_0];
    let n = plan.unknowns();

    let mut canonical_out = vec![0.0f64; n];
    let mut iterations = vec![0usize; 1];
    let mut residuals = vec![f64::INFINITY; 1];
    let mut converged = vec![false; 1];
    let canonical = plan
        .solve_batch_into_with_status(
            &params,
            1,
            None,
            &mut canonical_out,
            &mut iterations,
            &mut residuals,
            &mut converged,
            &config,
            SimdMode::Auto,
        )
        .expect("canonical");

    let mut legacy_out = vec![0.0f64; n];
    let mut iterations = vec![0usize; 1];
    let mut residuals = vec![f64::INFINITY; 1];
    let mut converged = vec![false; 1];
    let legacy = plan
        .solve_batch_into_status(
            &params,
            1,
            None,
            &mut legacy_out,
            &mut iterations,
            &mut residuals,
            &mut converged,
            &config,
            SimdMode::Auto,
        )
        .expect("legacy");
    assert_eq!(canonical, legacy);
    assert_eq!(canonical_out, legacy_out);
}

#[test]
fn sensitivity_and_complex_corner_aliases_forward() {
    let (net, out) = rc_netlist();
    let plan = SparseAcPlan::compile(&net, AcPlanOptions::new(out, GND)).expect("plan");
    let omegas = [1.0, 10.0, 1e3, 1e6];

    let canonical = plan.sweep_sensitivities(&omegas, &[]).expect("canonical");
    let legacy = plan.sweep_with_sensitivities(&omegas, &[]).expect("legacy");
    assert_eq!(canonical.values, legacy.values);
    assert_eq!(canonical.sens, legacy.sens);

    let n = canonical.elements.len() * omegas.len();
    let mut out_re = vec![0.0; omegas.len()];
    let mut out_im = vec![0.0; omegas.len()];
    let mut sens_re = vec![0.0; n];
    let mut sens_im = vec![0.0; n];
    plan.sweep_sensitivities_into(
        &omegas,
        &[],
        &mut out_re,
        &mut out_im,
        &mut sens_re,
        &mut sens_im,
    )
    .expect("canonical into");
    let mut legacy_re = vec![0.0; omegas.len()];
    let mut legacy_im = vec![0.0; omegas.len()];
    let mut legacy_sens_re = vec![0.0; n];
    let mut legacy_sens_im = vec![0.0; n];
    plan.sweep_with_sensitivities_into(
        &omegas,
        &[],
        &mut legacy_re,
        &mut legacy_im,
        &mut legacy_sens_re,
        &mut legacy_sens_im,
    )
    .expect("legacy into");
    assert_eq!(out_re, legacy_re);
    assert_eq!(out_im, legacy_im);
    assert_eq!(sens_re, legacy_sens_re);
    assert_eq!(sens_im, legacy_sens_im);

    // Explicit-mode alias.
    plan.sweep_with_sensitivities_into_mode(
        &omegas,
        &[],
        &mut legacy_re,
        &mut legacy_im,
        &mut legacy_sens_re,
        &mut legacy_sens_im,
        SimdMode::Off,
    )
    .expect("legacy into mode");

    let points = [[0.0, 1.0], [0.0, 10.0]];
    let mut canonical_points = [[0.0, 0.0]; 4];
    let mut legacy_points = [[0.0, 0.0]; 4];
    let corners = [1.0, 1000.0, 1e-9, 1.0, 2000.0, 2e-9];
    let values_per_corner = plan.value_count();
    let corners: Vec<f64> = corners
        .iter()
        .cycle()
        .take(2 * values_per_corner)
        .copied()
        .collect();
    plan.sweep_complex_corners_into(&corners, 2, &points, &mut canonical_points)
        .expect("canonical corners");
    plan.sweep_corners_complex_into(&corners, 2, &points, &mut legacy_points)
        .expect("legacy corners");
    assert_eq!(canonical_points, legacy_points);
}
