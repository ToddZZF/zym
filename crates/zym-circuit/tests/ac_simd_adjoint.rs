//! lockstep SIMD complex AC parity and exact adjoint sensitivities.

use zym_circuit::{AcPlanConfig, Netlist, NodeId, SimdMode, SparseAcPlan, GND};

fn rc_ladder(stages: usize, r: f64, c: f64) -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    for _ in 0..stages {
        let next = net.add_node();
        net.add_resistor(prev, next, r);
        net.add_capacitor(next, GND, c);
        prev = next;
    }
    (net, prev)
}

fn close(a: [f64; 2], b: [f64; 2], tol: f64) -> bool {
    let scale = (a[0].abs().max(a[1].abs()))
        .max(b[0].abs().max(b[1].abs()))
        .max(1.0);
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() <= tol * scale
}

#[test]
fn adjoint_matches_complex_step_rc() {
    let (net, out) = rc_ladder(3, 1000.0, 1e-9);
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect("plan");
    let n = plan.value_count();
    let values: Vec<[f64; 2]> = net
        .elements()
        .iter()
        .map(|e| [e.value().to_f64().unwrap(), 0.0])
        .collect();
    assert_eq!(values.len(), n);
    let omegas = [1.0, 1e3, 1e6];
    let elements: Vec<usize> = (0..n).collect();
    let sweep = plan.sweep_sensitivities(&omegas, &elements).expect("sens");
    // Central finite differences catch sign/factor errors in the derivative
    // stamps; the direct-method solve below is the exact reference.
    for (fi, &omega) in omegas.iter().enumerate() {
        let s = [0.0, omega];
        let direct = plan
            .direct_sensitivities_at(s, &elements)
            .expect("direct sens");
        for k in 0..n {
            let h = 1e-5 * values[k][0].abs().max(1e-12);
            let mut plus = values.clone();
            let mut minus = values.clone();
            plus[k][0] += h;
            minus[k][0] -= h;
            let vp = plan.solve_values_at(&plus, s).expect("fd+ solve");
            let vm = plan.solve_values_at(&minus, s).expect("fd- solve");
            let fd = [(vp[0] - vm[0]) / (2.0 * h), (vp[1] - vm[1]) / (2.0 * h)];
            let got = sweep.sens[k * omegas.len() + fi];
            let err = ((got[0] - fd[0]).powi(2) + (got[1] - fd[1]).powi(2)).sqrt();
            let scale = (got[0] * got[0] + got[1] * got[1])
                .sqrt()
                .max((fd[0] * fd[0] + fd[1] * fd[1]).sqrt())
                .max(1.0);
            assert!(
                err < 1e-4 * scale,
                "fd elem {k} omega {omega}: {got:?} vs {fd:?}"
            );
            assert!(
                close(got, direct[k], 1e-13),
                "direct elem {k} omega {omega}: {got:?} vs {:?}",
                direct[k]
            );
        }
    }
}

#[test]
fn simd_modes_match_scalar() {
    let (net, out) = rc_ladder(20, 1000.0, 1e-9);
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect("plan");
    let omegas: Vec<f64> = (0..67)
        .map(|i| 10f64.powf(-1.0 + i as f64 / 10.0))
        .collect();
    for mode in [SimdMode::Off, SimdMode::Avx2, SimdMode::Avx512] {
        if !mode.is_available() {
            continue;
        }
        let mut re = vec![0.0; omegas.len()];
        let mut im = vec![0.0; omegas.len()];
        plan.sweep_into_with_mode(&omegas, &mut re, &mut im, mode)
            .expect("sweep");
        let reference = plan.sweep(&omegas).expect("ref");
        for (i, value) in reference.iter().enumerate() {
            assert!(
                close([re[i], im[i]], *value, 1e-13),
                "{mode:?} freq {i}: {:?} vs {value:?}",
                [re[i], im[i]]
            );
        }
    }
}

#[test]
fn sensitivity_simd_modes_match_scalar() {
    let (net, out) = rc_ladder(10, 1000.0, 1e-9);
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect("plan");
    let omegas: Vec<f64> = (0..17).map(|i| 10f64.powf(i as f64 / 4.0)).collect();
    let elements: Vec<usize> = (0..plan.value_count()).collect();
    let mut ref_re = vec![0.0; omegas.len()];
    let mut ref_im = vec![0.0; omegas.len()];
    let mut ref_sre = vec![0.0; elements.len() * omegas.len()];
    let mut ref_sim = vec![0.0; elements.len() * omegas.len()];
    plan.sweep_sensitivities_into_with_mode(
        &omegas,
        &elements,
        &mut ref_re,
        &mut ref_im,
        &mut ref_sre,
        &mut ref_sim,
        SimdMode::Off,
    )
    .expect("scalar sens");
    for mode in [SimdMode::Avx2, SimdMode::Avx512] {
        if !mode.is_available() {
            continue;
        }
        let mut re = vec![0.0; omegas.len()];
        let mut im = vec![0.0; omegas.len()];
        let mut sre = vec![0.0; elements.len() * omegas.len()];
        let mut sim = vec![0.0; elements.len() * omegas.len()];
        plan.sweep_sensitivities_into_with_mode(
            &omegas, &elements, &mut re, &mut im, &mut sre, &mut sim, mode,
        )
        .expect("simd sens");
        for i in 0..omegas.len() {
            assert!(close([re[i], im[i]], [ref_re[i], ref_im[i]], 1e-13));
        }
        for k in 0..sre.len() {
            assert!(
                close([sre[k], sim[k]], [ref_sre[k], ref_sim[k]], 1e-13),
                "{mode:?} sens {k} (elem {}) : {:?} vs {:?}",
                k / omegas.len(),
                [sre[k], sim[k]],
                [ref_sre[k], ref_sim[k]]
            );
        }
    }
}

// ----------------------------------------------------------------------
// Topology coverage: active Sallen-Key, bridged-T, full small-signal set
// ----------------------------------------------------------------------

fn rlc_ladder() -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    net.add_vsrc(vin, GND, 1i64);
    let a = net.node("a");
    let b = net.node("b");
    let out = net.node("out");
    net.add_resistor(vin, a, 1000.0);
    net.add_inductor(a, b, 1e-3);
    net.add_capacitor(b, GND, 1e-9);
    net.add_resistor(b, out, 2000.0);
    net.add_capacitor(out, GND, 4.7e-9);
    net.add_resistor(out, GND, 10_000.0);
    (net, out)
}

fn sallen_key() -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let n1 = net.node("n1");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, n1, 1000.0);
    net.add_resistor(n1, out, 1000.0);
    net.add_capacitor(n1, GND, 1e-8);
    net.add_capacitor(out, n1, 1e-8);
    net.add_opamp(n1, out, out);
    net.add_resistor(out, GND, 10_000.0);
    (net, out)
}

fn bridged_t() -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let a = net.node("a");
    let b = net.node("b");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, a, 1000.0);
    net.add_resistor(a, out, 2000.0);
    net.add_resistor(vin, b, 3300.0);
    net.add_resistor(b, out, 4700.0);
    net.add_capacitor(a, b, 1e-9);
    net.add_capacitor(a, out, 2.2e-9);
    net.add_capacitor(out, GND, 3.3e-9);
    net.add_resistor(out, GND, 10_000.0);
    (net, out)
}

fn full_small_signal() -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let n1 = net.node("n1");
    let n2 = net.node("n2");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, n1, 1000.0);
    net.add_capacitor(n1, GND, 1e-9);
    let l = net.add_inductor(n1, n2, 1e-3);
    net.add_resistor(n2, GND, 2200.0);
    net.add_vccs(n2, GND, n1, GND, 0.002);
    net.add_vcvs(n2, out, n1, GND, 0.5);
    net.add_cccs(out, GND, l, 0.7).expect("cccs");
    net.add_ccvs(out, GND, l, 1e-3).expect("ccvs");
    net.add_resistor(out, GND, 4700.0);
    net.add_capacitor(out, GND, 2e-9);
    net.add_isrc(out, GND, 0.0);
    (net, out)
}

fn parity_circuits() -> Vec<(&'static str, Netlist, NodeId)> {
    let (net, out) = rlc_ladder();
    let (sk, sk_out) = sallen_key();
    let (bt, bt_out) = bridged_t();
    let (ss, ss_out) = full_small_signal();
    vec![
        ("rlc", net, out),
        ("sallen-key", sk, sk_out),
        ("bridged-t", bt, bt_out),
        ("small-signal", ss, ss_out),
    ]
}

#[test]
fn simd_parity_across_topologies_and_lengths() {
    for (name, net, out) in parity_circuits() {
        let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect(name);
        for n_freq in [1usize, 3, 4, 5, 7, 8, 9, 15, 16, 17, 63, 64, 65, 1000] {
            let omegas: Vec<f64> = (0..n_freq)
                .map(|i| 10f64.powf(-2.0 + 8.0 * i as f64 / n_freq.max(1) as f64))
                .collect();
            let reference = plan.sweep(&omegas).expect("reference");
            for mode in [SimdMode::Avx2, SimdMode::Avx512] {
                if !mode.is_available() {
                    continue;
                }
                let mut re = vec![0.0; n_freq];
                let mut im = vec![0.0; n_freq];
                plan.sweep_into_with_mode(&omegas, &mut re, &mut im, mode)
                    .unwrap_or_else(|e| panic!("{name} {mode:?} n={n_freq}: {e}"));
                for i in 0..n_freq {
                    assert!(
                        close([re[i], im[i]], reference[i], 1e-13),
                        "{name} {mode:?} n={n_freq} i={i}: {:?} vs {:?}",
                        [re[i], im[i]],
                        reference[i]
                    );
                }
            }
        }
    }
}

#[test]
fn extreme_scale_pivots_use_smith_fallback() {
    // R = 1e-200 gives G = 1e200; the fast path rejects the range and the
    // Smith-scaled reciprocal keeps the solve finite.
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, 1e-200);
    net.add_resistor(out, GND, 1.0);
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect("plan");
    let omegas = [0.0, 1.0, 1e6];
    let reference = plan.sweep(&omegas).expect("scalar");
    for value in &reference {
        assert!(value[0].is_finite() && value[1].is_finite());
    }
    for mode in [SimdMode::Avx2, SimdMode::Avx512] {
        if !mode.is_available() {
            continue;
        }
        let mut re = vec![0.0; omegas.len()];
        let mut im = vec![0.0; omegas.len()];
        plan.sweep_into_with_mode(&omegas, &mut re, &mut im, mode)
            .expect("simd");
        for (i, expected) in reference.iter().enumerate() {
            assert!(close([re[i], im[i]], *expected, 1e-12), "{mode:?} {i}");
        }
    }
}

#[test]
fn singular_frequency_reports_exact_lane() {
    let mut net = Netlist::new();
    let out = net.node("out");
    let src = net.add_isrc(GND, out, 1.0);
    let _ = src;
    net.add_capacitor(out, GND, 1.0);
    net.add_inductor(out, GND, 1.0);
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect("plan");
    // det(Y) has a root at omega = 1 for this parallel LC.
    assert!(plan.solve_omega(1.0).is_err());
    for lane in 0..8usize {
        let mut omegas = vec![10.0; 16];
        omegas[lane] = 1.0;
        for mode in [SimdMode::Avx2, SimdMode::Avx512] {
            if !mode.is_available() {
                continue;
            }
            let width = match mode {
                SimdMode::Avx2 => 4,
                SimdMode::Avx512 => 8,
                _ => 1,
            };
            if lane >= width {
                continue;
            }
            let mut re = vec![0.0; omegas.len()];
            let mut im = vec![0.0; omegas.len()];
            match plan.sweep_into_with_mode(&omegas, &mut re, &mut im, mode) {
                Err(zym_circuit::AcSweepError::SingularAtFreq(i)) => {
                    assert_eq!(i, lane, "{mode:?} lane {lane}");
                }
                other => panic!("{mode:?} lane {lane}: expected singular, got {other:?}"),
            }
        }
    }
}

#[test]
fn thousand_element_adjoint_all_types_complex_step() {
    let (mut net, out) = rc_ladder(500, 1000.0, 1e-9);
    // Add one of every remaining element type to the 1,001-element ladder,
    // each with its own loaded output node so the MNA system stays regular.
    let l = net.add_inductor(out, GND, 1e-3);
    let ctrl = NodeId(1);
    let o1 = net.add_node();
    net.add_vccs(o1, GND, ctrl, GND, 2e-3);
    net.add_resistor(o1, GND, 1000.0);
    let o2 = net.add_node();
    net.add_vcvs(o2, GND, ctrl, GND, 0.5);
    net.add_resistor(o2, GND, 1000.0);
    let o3 = net.add_node();
    net.add_cccs(o3, GND, l, 0.7).expect("cccs");
    net.add_resistor(o3, GND, 1000.0);
    let o4 = net.add_node();
    net.add_ccvs(o4, GND, l, 1e-3).expect("ccvs");
    net.add_resistor(o4, GND, 1000.0);
    let o5 = net.add_node();
    net.add_isrc(o5, GND, 0.0);
    net.add_resistor(o5, GND, 1000.0);
    // Explicit conductance from the driven input to the loaded output:
    // `vin --G-- out`, with `out --R-- GND` as the load.
    let vin = net.node_by_name("vin").expect("vin");
    let g_elem = net.add_conductance(vin, out, 5e-2);
    net.add_resistor(out, GND, 4700.0);
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect("plan");
    let n = plan.value_count();
    let elements: Vec<usize> = (0..n).collect();
    let omegas = [1.0, 1e3, 1e6];
    let sweep = plan
        .sweep_sensitivities(&omegas, &elements)
        .expect("adjoint");
    for (fi, &omega) in omegas.iter().enumerate() {
        let s = [0.0, omega];
        // Central complex-step limit: `Y dx = dJ - dY x` is the h -> 0
        // limit of the central complex-step difference and evaluates it
        // without the subtractive cancellation that limits real FD.
        let complex_step = plan
            .direct_sensitivities_at(s, &elements)
            .expect("complex-step limit");
        for k in 0..n {
            let got = sweep.sens[k * omegas.len() + fi];
            let scale = (got[0] * got[0] + got[1] * got[1])
                .sqrt()
                .max(
                    (complex_step[k][0] * complex_step[k][0]
                        + complex_step[k][1] * complex_step[k][1])
                        .sqrt(),
                )
                .max(1.0);
            let err = ((got[0] - complex_step[k][0]).powi(2)
                + (got[1] - complex_step[k][1]).powi(2))
            .sqrt();
            assert!(
                err <= 1e-11 * scale,
                "complex-step elem {k} omega {omega}: {got:?} vs {:?}",
                complex_step[k]
            );
            if k == g_elem {
                let mag = (complex_step[k][0] * complex_step[k][0]
                    + complex_step[k][1] * complex_step[k][1])
                    .sqrt();
                assert!(
                    mag > 1e-12,
                    "conductance gradient must be exercised, got {mag:e}"
                );
                let rel = err / mag.max(1e-300);
                assert!(
                    err <= 1e-11 * scale && rel <= 1e-11,
                    "Conductance (G) elem {g_elem} omega {omega}: abs {err:e} rel {rel:e}",
                );
            }
        }
    }
}

#[test]
fn adjoint_matches_tier1_symbolic_derivatives() {
    use zym_circuit::{compile_transfer_with_sensitivities, SymbolicSolveConfig};
    use zym_core::Arena;

    let arena = Arena::new(4);
    let r = arena.symbol("R");
    let c = arena.symbol("C");
    let l = arena.symbol("L");
    let gm = arena.symbol("gm");
    let s = arena.symbol("s");
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let n1 = net.node("n1");
    let n2 = net.node("n2");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, n1, r);
    net.add_capacitor(n1, GND, c);
    net.add_inductor(n1, n2, l);
    net.add_vccs(n2, GND, n1, GND, gm);
    net.add_resistor(n2, GND, 100i64);
    let compiled = compile_transfer_with_sensitivities(
        &arena,
        &net,
        n2,
        GND,
        s,
        &[r, c, l, gm],
        SymbolicSolveConfig::default(),
    )
    .expect("tier1");
    let program = compiled.program.program();
    let mut scratch = vec![[0.0, 0.0]; program.scratch_len()];

    let numeric = {
        let mut net = Netlist::new();
        let vin = net.node("vin");
        let n1 = net.node("n1");
        let n2 = net.node("n2");
        net.add_vsrc(vin, GND, 1i64);
        net.add_resistor(vin, n1, 1000.0);
        net.add_capacitor(n1, GND, 1e-9);
        net.add_inductor(n1, n2, 1e-3);
        net.add_vccs(n2, GND, n1, GND, 0.01);
        net.add_resistor(n2, GND, 100.0);
        (net, n2)
    };
    let plan = SparseAcPlan::compile(&numeric.0, AcPlanConfig::new(numeric.1, GND)).expect("plan");
    let omegas = [1.0, 1e3, 1e6];
    let elements = [1usize, 2, 3, 4];
    let sweep = plan
        .sweep_sensitivities(&omegas, &elements)
        .expect("adjoint");
    for (fi, &omega) in omegas.iter().enumerate() {
        let mut outs = vec![[0.0, 0.0]; 5];
        program
            .eval_complex_with_params(
                &[[0.0, omega]],
                &[[1000.0, 0.0], [1e-9, 0.0], [1e-3, 0.0], [0.01, 0.0]],
                &mut outs,
                &mut scratch,
            )
            .expect("tier1 eval");
        assert!(close(outs[0], sweep.values[fi], 1e-10), "H {omega}");
        for (param, _elem) in [r, c, l, gm].iter().enumerate() {
            let got = sweep.sens[param * omegas.len() + fi];
            let expected = outs[param + 1];
            let scale = (got[0] * got[0] + got[1] * got[1])
                .sqrt()
                .max((expected[0] * expected[0] + expected[1] * expected[1]).sqrt())
                .max(1.0);
            let err = ((got[0] - expected[0]).powi(2) + (got[1] - expected[1]).powi(2)).sqrt();
            assert!(
                err <= 1e-9 * scale,
                "param {param} omega {omega}: {got:?} vs {expected:?}"
            );
        }
    }
}

#[test]
fn differential_output_adjoint_matches_direct() {
    let (net, _out) = bridged_t();
    let a = net.node_by_name("a").expect("a");
    let b = net.node_by_name("b").expect("b");
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(a, b)).expect("differential plan");
    let elements: Vec<usize> = (0..plan.value_count()).collect();
    let omegas = [10.0, 1e3, 1e6];
    let sweep = plan
        .sweep_sensitivities(&omegas, &elements)
        .expect("adjoint");
    for (fi, &omega) in omegas.iter().enumerate() {
        let direct = plan
            .direct_sensitivities_at([0.0, omega], &elements)
            .expect("direct");
        for k in 0..elements.len() {
            let got = sweep.sens[k * omegas.len() + fi];
            let scale = (got[0] * got[0] + got[1] * got[1])
                .sqrt()
                .max((direct[k][0] * direct[k][0] + direct[k][1] * direct[k][1]).sqrt())
                .max(1.0);
            let err = ((got[0] - direct[k][0]).powi(2) + (got[1] - direct[k][1]).powi(2)).sqrt();
            assert!(err <= 1e-11 * scale, "elem {k} omega {omega}");
        }
    }
}

#[test]
fn tiny_pivots_use_smith_fallback() {
    // R = 1e200 gives G = 1e-200; the pivot magnitude is below the fast-path
    // range, so the cold Smith branch must still produce a finite solve.
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, 1e200);
    net.add_resistor(out, GND, 1.0);
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect("plan");
    let reference = plan.sweep(&[0.0, 1.0, 1e6]).expect("scalar");
    for value in &reference {
        assert!(value[0].is_finite() && value[1].is_finite());
    }
    for mode in [SimdMode::Avx2, SimdMode::Avx512] {
        if !mode.is_available() {
            continue;
        }
        let omegas = [0.0, 1.0, 1e6];
        let mut re = vec![0.0; omegas.len()];
        let mut im = vec![0.0; omegas.len()];
        plan.sweep_into_with_mode(&omegas, &mut re, &mut im, mode)
            .expect("simd");
        for (i, expected) in reference.iter().enumerate() {
            assert!(close([re[i], im[i]], *expected, 1e-12));
        }
    }
}

#[test]
fn canonical_sensitivity_and_complex_corner_entry_points() {
    let (net, out) = rc_ladder(2, 1000.0, 1e-9);
    let plan = SparseAcPlan::compile(&net, AcPlanConfig::new(out, GND)).expect("plan");
    let omegas = [1.0, 10.0, 1e3, 1e6];

    // `sweep_sensitivities_into` matches the allocating `sweep_sensitivities`.
    let canonical = plan.sweep_sensitivities(&omegas, &[]).expect("sens");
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
    .expect("sens into");
    for (i, value) in canonical.values.iter().enumerate() {
        assert!(close([out_re[i], out_im[i]], *value, 1e-12));
    }
    assert_eq!(sens_re.len(), n);
    assert_eq!(sens_im.len(), n);

    // `sweep_complex_corners_into` evaluates every corner against every point.
    let points = [[0.0, 1.0], [0.0, 10.0]];
    let values_per_corner = plan.value_count();
    let corners: Vec<f64> = [1.0, 1000.0, 1e-9, 1.0, 2000.0, 2e-9]
        .iter()
        .cycle()
        .take(2 * values_per_corner)
        .copied()
        .collect();
    let mut corner_points = [[0.0, 0.0]; 4];
    plan.sweep_complex_corners_into(&corners, 2, &points, &mut corner_points)
        .expect("complex corners");
    for value in &corner_points {
        assert!(value[0].is_finite() && value[1].is_finite());
    }
}

#[test]
fn simd_mode_width_reports_the_engine_lane_count() {
    assert_eq!(SimdMode::Off.width(), 1);
    assert_eq!(SimdMode::Avx2.width(), 4);
    assert_eq!(SimdMode::Avx512.width(), 8);
    assert!(SimdMode::Auto.width() >= 1);
}
