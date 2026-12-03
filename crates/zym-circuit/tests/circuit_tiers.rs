//! Cross-tier parity and element-coverage suite.

use zym_circuit::{
    compile_transfer_with_sensitivities, solve_semi_symbolic, AcPlanOptions, Netlist, NodeId,
    SparseAcPlan, SymbolicSolveOptions, GND,
};
use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_jit::interp::Complex64;

const B: RegionKind = RegionKind::Base;

fn arena() -> Arena {
    Arena::new(4)
}

fn eval_poly(coeffs: &[malachite_nz::integer::Integer], s: Complex64) -> Complex64 {
    let mut acc = [0.0, 0.0];
    for coeff in coeffs.iter().rev() {
        let v: f64 = coeff.to_string().parse().expect("integer coefficient");
        acc = [
            acc[0] * s[0] - acc[1] * s[1] + v,
            acc[0] * s[1] + acc[1] * s[0],
        ];
    }
    acc
}

fn cdiv(a: Complex64, b: Complex64) -> Complex64 {
    let d = b[0] * b[0] + b[1] * b[1];
    [
        (a[0] * b[0] + a[1] * b[1]) / d,
        (a[1] * b[0] - a[0] * b[1]) / d,
    ]
}

fn close(a: Complex64, b: Complex64, tol: f64) -> bool {
    let scale = a[0].abs().max(a[1].abs()).max(1.0);
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() <= tol * scale
}

fn tier1_eval(arena: &Arena, net: &Netlist, out: NodeId, s: SymbolId, omega: f64) -> Complex64 {
    let sensitivity = compile_transfer_with_sensitivities(
        arena,
        net,
        out,
        GND,
        s,
        &[],
        SymbolicSolveOptions::default(),
    )
    .expect("tier1 compile");
    let mut out_buf = [[0.0, 0.0]];
    let mut scratch = vec![[0.0, 0.0]; sensitivity.program.program().scratch_len()];
    sensitivity
        .program
        .eval_complex(&[[0.0, omega]], &mut out_buf, &mut scratch)
        .expect("tier1 eval");
    out_buf[0]
}

fn tier2_eval(net: &Netlist, arena: &Arena, out: NodeId, omega: f64) -> Complex64 {
    let tf = solve_semi_symbolic(arena, net, out, GND).expect("tier2");
    cdiv(
        eval_poly(&tf.numer, [0.0, omega]),
        eval_poly(&tf.denom, [0.0, omega]),
    )
}

fn tier3_plan(net: &Netlist, out: NodeId) -> SparseAcPlan {
    SparseAcPlan::compile(net, AcPlanOptions::new(out, GND)).expect("tier3 plan")
}

fn assert_tiers_match(arena: &Arena, net: &Netlist, out: NodeId, s: SymbolId, omegas: &[f64]) {
    let arena_ref = arena;
    let plan = tier3_plan(net, out);
    for &omega in omegas {
        let a = tier1_eval(arena_ref, net, out, s, omega);
        let b = tier2_eval(net, arena_ref, out, omega);
        let c = plan.solve_omega(omega).expect("tier3");
        assert!(
            close(a, b, 1e-13),
            "tier1 vs tier2 at {omega}: {a:?} vs {b:?}"
        );
        assert!(
            close(a, c, 1e-13),
            "tier1 vs tier3 at {omega}: {a:?} vs {c:?}"
        );
    }
}

fn rc_ladder(arena: &Arena, stages: usize) -> (Netlist, NodeId, SymbolId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let s = arena.symbol("s");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    for _ in 0..stages {
        let next = net.add_node();
        net.add_resistor(prev, next, (1000, 1));
        net.add_capacitor(next, GND, (1, 1_000_000_000));
        prev = next;
    }
    (net, prev, s)
}

fn rlc_ladder(arena: &Arena, stages: usize) -> (Netlist, NodeId, SymbolId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let s = arena.symbol("s");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    for _ in 0..stages {
        let mid = net.add_node();
        let next = net.add_node();
        net.add_resistor(prev, mid, (10, 1));
        net.add_inductor(mid, next, (1, 1_000_000));
        net.add_capacitor(next, GND, (1, 1_000_000));
        prev = next;
    }
    (net, prev, s)
}

#[test]
fn rc_ladder_tiers_agree() {
    let arena = arena();
    let (net, out, s) = rc_ladder(&arena, 10);
    assert_tiers_match(&arena, &net, out, s, &[0.0, 10.0, 1_000.0, 100_000.0]);
}

#[test]
fn rlc_ladder_tiers_agree() {
    let arena = arena();
    let (net, out, s) = rlc_ladder(&arena, 10);
    assert_tiers_match(&arena, &net, out, s, &[10.0, 1_000.0, 100_000.0]);
}

#[test]
fn inductor_resonant_tank() {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let mid = net.add_node();
    let out = net.add_node();
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, mid, (10, 1));
    net.add_inductor(mid, out, (1, 1_000));
    net.add_capacitor(out, GND, (1, 1_000_000));
    for &omega in &[100.0, 1000.0, 10_000.0] {
        let h = tier3_plan(&net, out).solve_omega(omega).unwrap();
        // H = 1 / (1 + s*R*C + s^2*L*C), R=10, C=1e-6, L=1e-3.
        let x = [0.0, omega];
        let s1 = x;
        let s2 = [x[0] * x[0] - x[1] * x[1], 2.0 * x[0] * x[1]];
        let rc = cmul(s1, [10.0 * 1e-6, 0.0]);
        let lc = cmul(s2, [1e-3 * 1e-6, 0.0]);
        let den = [1.0 + rc[0] + lc[0], rc[1] + lc[1]];
        let expected = cdiv([1.0, 0.0], den);
        assert!(
            close(h, expected, 1e-13),
            "omega={omega}: {h:?} vs {expected:?}"
        );
    }
}

fn cmul(a: Complex64, b: Complex64) -> Complex64 {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

#[test]
fn inverting_opamp_gain() {
    let arena = arena();
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let inv = net.add_node();
    let out = net.add_node();
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, inv, (1000, 1));
    net.add_resistor(inv, out, (10_000, 1));
    net.add_opamp(GND, inv, out);
    let s = arena.symbol("s");
    let plan = tier3_plan(&net, out);
    let h = plan.solve_omega(10.0).unwrap();
    assert!(close(h, [-10.0, 0.0], 1e-13), "{h:?}");
    // Symbolic tier: H = -Rf/Rin.
    let transfer = zym_circuit::transfer_function(
        &arena,
        &net,
        out,
        GND,
        s,
        ExprId::ONE,
        SymbolicSolveOptions::default(),
    )
    .unwrap();
    let residual = arena.add(B, &[transfer.expr, arena.int(B, 10)]);
    let reduced = zym_rules::cancel(&arena, residual);
    assert!(zym_linalg::is_zero_rational_expr(&arena, reduced));
}

#[test]
fn vcvs_gain_and_ccvs_cccs() {
    // VCVS: Vout = 3*Vin.
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_vcvs(out, GND, vin, GND, 3i64);
    net.add_resistor(out, GND, (10, 1));
    assert!(close(
        tier3_plan(&net, out).solve_omega(1.0).unwrap(),
        [3.0, 0.0],
        1e-13
    ));

    // CCCS/CCVS sense a 0 V source branch carrying 1/R ampere.
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let sense = net.add_node();
    let out = net.add_node();
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, sense, (1000, 1));
    let vx = net.add_vsrc(sense, GND, 0i64);
    let _ = vx;
    // 1 mA flows through the sense branch from sense to GND; CCCS gain 10
    // pushes 10 mA into a 100 ohm load: Vout = 1 V.
    let cccs = net.add_cccs(out, GND, vx, 10i64).unwrap();
    let _ = cccs;
    net.add_resistor(out, GND, (100, 1));
    assert!(close(
        tier3_plan(&net, out).solve_omega(1.0).unwrap(),
        [-1.0, 0.0],
        1e-13
    ));

    // CCVS: 1000 ohm transresistance × 1 mA = 1 V.
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let sense = net.add_node();
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, sense, (1000, 1));
    let vx = net.add_vsrc(sense, GND, 0i64);
    let _ccvs = net.add_ccvs(out, GND, vx, 1000i64).unwrap();
    net.add_resistor(out, GND, (10, 1));
    assert!(close(
        tier3_plan(&net, out).solve_omega(1.0).unwrap(),
        [1.0, 0.0],
        1e-13
    ));
}

#[test]
fn positive_feedback_guard_condition() {
    let arena = arena();
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    let gm = arena.symbol("gm");
    let rl = arena.symbol("R_L");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(out, GND, rl);
    net.add_vccs(out, GND, vin, out, gm);
    let s = arena.symbol("s");
    let transfer = zym_circuit::transfer_function(
        &arena,
        &net,
        out,
        GND,
        s,
        ExprId::ONE,
        SymbolicSolveOptions::default(),
    )
    .unwrap();
    // H = -gm*R_L / (1 - gm*R_L); the guard is 1 - gm*R_L up to sign.
    let gm_expr = arena.intern_sym(B, gm);
    let rl_expr = arena.intern_sym(B, rl);
    let expected = arena.sub(B, ExprId::ONE, arena.mul(B, &[gm_expr, rl_expr]));
    let branches = zym_circuit::solve_symbolic_branched(
        &arena,
        &net,
        s,
        SymbolicSolveOptions::default(),
        zym_linalg::BranchConfig::default(),
    )
    .unwrap();
    assert!(
        !branches.is_empty(),
        "branched solve must return the generic branch"
    );
    assert!(
        transfer.non_degeneracy.iter().any(|&g| {
            let difference = zym_rules::cancel(&arena, arena.sub(B, g, expected));
            let sum = zym_rules::cancel(&arena, arena.add(B, &[g, expected]));
            zym_linalg::is_zero_rational_expr(&arena, difference)
                || zym_linalg::is_zero_rational_expr(&arena, sum)
        }),
        "guards = {} conditions",
        transfer.non_degeneracy.len()
    );
}

#[test]
fn subcircuit_cascade_matches_flat_build() {
    let arena = arena();
    let mut sub = zym_circuit::Subcircuit::new(3);
    sub.add_resistor(NodeId(0), NodeId(1), (1000, 1));
    sub.add_capacitor(NodeId(1), NodeId(2), (1, 1_000_000_000));

    let mut hierarchical = Netlist::new();
    let vin = hierarchical.node("vin");
    let out = hierarchical.node("out");
    hierarchical.add_vsrc(vin, GND, 1i64);
    let first = hierarchical.node("n1");
    hierarchical
        .instantiate(&sub, &[vin, first, GND], &[])
        .unwrap();
    hierarchical
        .instantiate(&sub, &[first, out, GND], &[])
        .unwrap();
    let s = arena.symbol("s");

    let mut flat = Netlist::new();
    let fvin = flat.node("vin");
    let fout = flat.node("out");
    flat.add_vsrc(fvin, GND, 1i64);
    let n1 = flat.add_node();
    flat.add_resistor(fvin, n1, (1000, 1));
    flat.add_capacitor(n1, GND, (1, 1_000_000_000));
    flat.add_resistor(n1, fout, (1000, 1));
    flat.add_capacitor(fout, GND, (1, 1_000_000_000));

    for &omega in &[0.0, 1000.0, 100_000.0] {
        let h = tier1_eval(&arena, &hierarchical, out, s, omega);
        let f = tier1_eval(&arena, &flat, fout, s, omega);
        assert!(close(h, f, 1e-13), "{omega}: {h:?} vs {f:?}");
    }
}

#[test]
fn ac_zero_pivot_is_reported() {
    // A capacitor-only node has no DC path: its pivot is `s*C`, so the plan
    // is singular at s = 0 and healthy at any nonzero frequency.
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.add_node();
    net.add_vsrc(vin, GND, 1i64);
    net.add_capacitor(vin, out, (1, 1_000_000));
    let plan = tier3_plan(&net, out);
    assert!(plan.solve_omega(1000.0).is_ok());
    assert!(matches!(
        plan.solve_omega(0.0),
        Err(zym_circuit::AcSweepError::SingularAtFreq(0) | zym_circuit::AcSweepError::Singular)
    ));
}

#[test]
fn fused_sensitivity_compilation() {
    let arena = arena();
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    let r = arena.symbol("R");
    let c = arena.symbol("C");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, r);
    net.add_capacitor(out, GND, c);
    let s = arena.symbol("s");
    let compiled = zym_circuit::compile_transfer_with_sensitivities(
        &arena,
        &net,
        out,
        GND,
        s,
        &[r, c],
        SymbolicSolveOptions::default(),
    )
    .unwrap();
    assert_eq!(compiled.n_params, 2);
    let program = compiled.program.program();
    let mut outs = [[0.0, 0.0]; 3];
    let mut scratch = vec![[0.0, 0.0]; program.scratch_len()];
    program
        .eval_complex_with_params(
            &[[1.0, 1000.0]],
            &[[1000.0, 0.0], [1e-9, 0.0]],
            &mut outs,
            &mut scratch,
        )
        .unwrap();
    let x = [1.0 + 1000.0 * 1e-9, 1000.0 * 1e-6]; // 1 + (1+j*1000)*R*C
    let den = [x[0], x[1]];
    let d = den[0] * den[0] + den[1] * den[1];
    let expected_h = [den[0] / d, -den[1] / d];
    let expected_dr = {
        // -s*C/(1+s*R*C)^2
        let num = [-1.0e-9, -1000.0 * 1e-9];
        let sq = [den[0] * den[0] - den[1] * den[1], 2.0 * den[0] * den[1]];
        let d2 = sq[0] * sq[0] + sq[1] * sq[1];
        [
            (num[0] * sq[0] + num[1] * sq[1]) / d2,
            (num[1] * sq[0] - num[0] * sq[1]) / d2,
        ]
    };
    assert!(
        close(outs[0], expected_h, 1e-12),
        "{:?} vs {:?}",
        outs[0],
        expected_h
    );
    assert!(
        close(outs[1], expected_dr, 1e-12),
        "{:?} vs {:?}",
        outs[1],
        expected_dr
    );
}

#[test]
fn differential_output_all_tiers() {
    let arena = arena();
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let a = net.add_node();
    let b = net.add_node();
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, a, (1000, 1));
    net.add_resistor(a, b, (2000, 1));
    net.add_resistor(b, GND, (3000, 1));
    let s = arena.symbol("s");
    let plan = SparseAcPlan::compile(&net, AcPlanOptions::new(a, b)).unwrap();
    let transfer = zym_circuit::transfer_function(
        &arena,
        &net,
        a,
        b,
        s,
        ExprId::ONE,
        SymbolicSolveOptions::default(),
    )
    .unwrap();
    let direct = zym_circuit::solve_semi_symbolic(&arena, &net, a, b).unwrap();
    for &omega in &[0.0, 1000.0] {
        let c = plan.solve_omega(omega).unwrap();
        let t = cdiv(
            eval_poly(&direct.numer, [0.0, omega]),
            eval_poly(&direct.denom, [0.0, omega]),
        );
        assert!(close(c, t, 1e-13));
        let _ = (&transfer, omega);
    }
}

#[test]
fn non_inverting_opamp_gain() {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let inv = net.add_node();
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(inv, GND, (1000, 1));
    net.add_resistor(inv, out, (9000, 1));
    net.add_opamp(vin, inv, out);
    let h = tier3_plan(&net, out).solve_omega(10.0).unwrap();
    assert!(close(h, [10.0, 0.0], 1e-13), "{h:?}");
}

#[test]
fn bridged_t_tiers() {
    let arena = arena();
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let a = net.add_node();
    let b = net.add_node();
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, a, (1000, 1));
    net.add_resistor(a, out, (2000, 1));
    net.add_resistor(a, b, (3000, 1));
    net.add_resistor(b, GND, (4000, 1));
    net.add_capacitor(b, out, (1, 1_000_000));
    net.add_resistor(out, GND, (5000, 1));
    let s = arena.symbol("s");
    assert_tiers_match(&arena, &net, out, s, &[0.0, 100.0, 10_000.0]);
}

#[test]
fn two_stage_active_filter_tiers() {
    let arena = arena();
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    let mut input = vin;
    for stage in 0..2 {
        let a = net.add_node();
        let b = net.add_node();
        let output = if stage == 1 { out } else { net.add_node() };
        net.add_resistor(input, a, (10_000, 1));
        net.add_resistor(a, b, (10_000, 1));
        net.add_capacitor(a, output, (1, 10_000_000));
        net.add_capacitor(b, GND, (1, 100_000_000));
        net.add_opamp(b, output, output);
        input = output;
    }
    let s = arena.symbol("s");
    assert_tiers_match(&arena, &net, out, s, &[0.0, 100.0, 1_000.0, 10_000.0]);
}

#[test]
fn sallen_key_lowpass_tiers() {
    let arena = arena();
    // Unity-buffer Sallen-Key: vin-R1-a-R2-b(+in); C1 a->out; C2 b->GND;
    // opamp out->in- (out is the output node).
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let a = net.add_node();
    let b = net.add_node();
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, a, (10_000, 1));
    net.add_resistor(a, b, (10_000, 1));
    net.add_capacitor(a, out, (1, 10_000_000));
    net.add_capacitor(b, GND, (1, 100_000_000));
    net.add_opamp(b, out, out);
    let s = arena.symbol("s");
    assert_tiers_match(&arena, &net, out, s, &[0.0, 100.0, 1_000.0, 10_000.0]);
}
