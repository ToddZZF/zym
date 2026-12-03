//! 1,000+-element compiled AC scale test and corner-plan reuse.

use zym_circuit::{AcPlanOptions, Netlist, SparseAcPlan, GND};
use zym_jit::interp::Complex64;

fn cadd(a: Complex64, b: Complex64) -> Complex64 {
    [a[0] + b[0], a[1] + b[1]]
}
fn cinv(a: Complex64) -> Complex64 {
    let d = a[0] * a[0] + a[1] * a[1];
    [a[0] / d, -a[1] / d]
}
fn cmul(a: Complex64, b: Complex64) -> Complex64 {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}
fn cdiv(a: Complex64, b: Complex64) -> Complex64 {
    cmul(a, cinv(b))
}

/// 500 stages: 500 series R + 500 shunt C (1,001 elements including the
/// source), 501 nodes, 502 MNA unknowns.
fn big_rc_ladder() -> (Netlist, usize) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    for _ in 0..500 {
        let next = net.add_node();
        net.add_resistor(prev, next, 1000.0);
        net.add_capacitor(next, GND, 1.0e-9);
        prev = next;
    }
    (net, prev.0 as usize)
}

fn analytic_rc_ladder(omega: f64, stages: usize) -> Complex64 {
    let s = [0.0, omega];
    let zc = cinv(cmul(s, [1.0e-9, 0.0]));
    let mut z = zc;
    let mut h = [1.0, 0.0];
    for _ in 0..stages {
        let den = cadd([1000.0, 0.0], z);
        h = cmul(h, cdiv(z, den));
        z = cinv(cadd(cinv(zc), cinv(cadd([1000.0, 0.0], z))));
    }
    h
}

fn close(a: Complex64, b: Complex64, tol: f64) -> bool {
    let scale = a[0].abs().max(a[1].abs()).max(1e-300);
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() / scale <= tol
}

#[test]
fn thousand_element_plan_and_sweep() {
    let (net, out) = big_rc_ladder();
    assert!(net.elements().len() >= 1000);
    assert!(net.unknowns() >= 500);
    let options = AcPlanOptions::new(zym_circuit::NodeId(out as u32), GND);
    let start = std::time::Instant::now();
    let plan = SparseAcPlan::compile(&net, options).expect("plan");
    let compile = start.elapsed();
    eprintln!(
        "1k-device plan: {} unknowns, {} slots, {} fill, {:.3} ms",
        plan.unknowns(),
        plan.slots(),
        plan.fill(),
        compile.as_secs_f64() * 1e3
    );
    assert!(compile.as_millis() < 10_000);

    let omegas: Vec<f64> = (0..1000)
        .map(|i| 10f64.powf(6.0 * i as f64 / 999.0))
        .collect();
    let start = std::time::Instant::now();
    let values = plan.sweep(&omegas).expect("sweep");
    let elapsed = start.elapsed();
    eprintln!(
        "1k-device 1000-frequency sweep: {:.3} ms ({:.3} us/freq)",
        elapsed.as_secs_f64() * 1e3,
        elapsed.as_secs_f64() * 1e6 / omegas.len() as f64
    );
    for (i, value) in values.iter().enumerate() {
        assert!(value[0].is_finite() && value[1].is_finite(), "NaN at {i}");
    }
    for &omega in &[1.0, 10.0, 100.0] {
        let exact = analytic_rc_ladder(omega, 500);
        let got = plan.solve_omega(omega).expect("solve");
        assert!(
            close(got, exact, 1e-10),
            "omega={omega}: {got:?} vs {exact:?}"
        );
    }
}

#[test]
fn corner_sweep_reuses_plan_and_matches_fresh_plan() {
    let (net, out) = big_rc_ladder();
    let out = zym_circuit::NodeId(out as u32);
    let plan = SparseAcPlan::compile(&net, AcPlanOptions::new(out, GND)).expect("plan");
    let plan_ptr = plan.sparse_plan() as *const _;

    let n_values = plan.value_count();
    // One nominal corner and one +1% corner over every R/C value.
    let nominal: Vec<f64> = net
        .elements()
        .iter()
        .map(|e| e.value().as_f64().unwrap_or(0.0))
        .collect();
    let perturbed: Vec<f64> = nominal.iter().map(|v| v * 1.01).collect();
    let mut corners = Vec::with_capacity(n_values * 2);
    corners.extend_from_slice(&nominal);
    corners.extend_from_slice(&perturbed);

    let omegas: Vec<f64> = (0..64).map(|i| 10f64.powf(i as f64 / 10.0)).collect();
    let swept = plan.sweep_corners(&corners, 2, &omegas).expect("corners");
    assert_eq!(swept.len(), 2 * omegas.len());
    // The compiled topology plan is untouched by the corner sweep.
    assert_eq!(plan_ptr, plan.sparse_plan() as *const _);
    for value in &swept {
        assert!(value[0].is_finite() && value[1].is_finite());
    }

    // Fresh plan with the perturbed values must agree for the second corner.
    let mut perturbed_net = net.clone();
    perturbed_net.apply_values(&perturbed).unwrap();
    let fresh = SparseAcPlan::compile(&perturbed_net, AcPlanOptions::new(out, GND)).expect("fresh");
    for (i, &omega) in omegas.iter().enumerate() {
        let a = swept[omegas.len() + i];
        let b = fresh.solve_omega(omega).expect("fresh solve");
        assert!(
            close(a, b, 1e-12),
            "corner mismatch at {omega}: {a:?} vs {b:?}"
        );
    }
}

#[test]
fn hundred_corner_thousand_frequency_sweep_has_no_nans() {
    let (net, out) = big_rc_ladder();
    let out = zym_circuit::NodeId(out as u32);
    let plan = SparseAcPlan::compile(&net, AcPlanOptions::new(out, GND)).expect("plan");
    let n_values = plan.value_count();
    let base: Vec<f64> = net
        .elements()
        .iter()
        .map(|e| e.value().as_f64().unwrap_or(0.0))
        .collect();
    let mut corners = Vec::with_capacity(100 * n_values);
    for corner in 0..100usize {
        let factor = 1.0 + 0.0001 * corner as f64;
        for &value in &base {
            corners.push(value * factor);
        }
    }
    let omegas: Vec<f64> = (0..1000).map(|i| 1.0 + i as f64 * 10.0).collect();
    let start = std::time::Instant::now();
    let swept = plan.sweep_corners(&corners, 100, &omegas).expect("corners");
    eprintln!(
        "1k-device 100 corners x 1000 freqs (100k solves): {:.1} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    assert_eq!(swept.len(), 100 * 1000);
    for (i, value) in swept.iter().enumerate() {
        assert!(
            value[0].is_finite() && value[1].is_finite(),
            "NaN/inf at corner/freq {i}"
        );
    }
    // Each corner applies a common scalar factor, so the low-frequency gain is
    // essentially unchanged; verify the first corner against the analytic
    // nominal ladder at a few points.
    for &i in &[0usize, 10, 500] {
        let omega = omegas[i];
        let exact = analytic_rc_ladder(omega, 500);
        assert!(close(swept[i], exact, 1e-9), "i={i}");
    }
}
