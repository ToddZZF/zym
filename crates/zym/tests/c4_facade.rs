//! Batch C4 facade coverage: the compiled AC plan and exact adjoint
//! sensitivities are reachable directly from the `zym` crate root.

use zym::{AcPlanOptions, Netlist, SimdMode, SparseAcPlan, GND};

#[test]
fn facade_exposes_adjoint_sweep() {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, 1000.0);
    net.add_capacitor(out, GND, 1e-9);
    let plan = SparseAcPlan::compile(&net, AcPlanOptions::new(out, GND)).expect("plan");
    let omegas = [1.0, 1e3, 1e6];
    let elements = [0usize, 1, 2];
    let sweep = plan
        .sweep_sensitivities(&omegas, &elements)
        .expect("adjoint sweep");
    assert_eq!(sweep.values.len(), omegas.len());
    assert_eq!(sweep.sens.len(), elements.len() * omegas.len());
    for (i, omega) in omegas.iter().enumerate() {
        let expected = [
            1.0 / (1.0 + omega * omega * 1e-12),
            -omega * 1e-6 / (1.0 + omega * omega * 1e-12),
        ];
        let got = sweep.values[i];
        assert!((got[0] - expected[0]).abs() < 1e-12);
        assert!((got[1] - expected[1]).abs() < 1e-12);
    }
    // The active-source derivative is the transfer function itself.
    for i in 0..omegas.len() {
        assert!((sweep.sens[i][0] - sweep.values[i][0]).abs() < 1e-12);
        assert!((sweep.sens[i][1] - sweep.values[i][1]).abs() < 1e-12);
    }
    let mut re = vec![0.0; omegas.len()];
    let mut im = vec![0.0; omegas.len()];
    let mut sre = vec![0.0; elements.len() * omegas.len()];
    let mut sim = vec![0.0; elements.len() * omegas.len()];
    plan.sweep_sensitivities_into_with_mode(
        &omegas,
        &elements,
        &mut re,
        &mut im,
        &mut sre,
        &mut sim,
        SimdMode::Off,
    )
    .expect("scalar adjoint");
    assert!((re[1] - sweep.values[1][0]).abs() < 1e-13);
    assert!((sim[1] - sweep.values[1][1]).abs() < 1e-13);
}
