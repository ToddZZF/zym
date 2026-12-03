//! Core stamping / solver smoke tests (expanded by the C2 suite).

use zym_circuit::{
    solve_semi_symbolic, transfer_function, AcPlanOptions, ElemValue, Element, Netlist, NodeId,
    SparseAcPlan, SymbolicSolveOptions, GND,
};
use zym_core::{Arena, ExprId, RegionKind, SymbolId};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> SymbolId {
    arena.symbol(name)
}

fn assert_zero(arena: &Arena, e: ExprId) {
    let reduced = zym_rules::cancel(arena, e);
    assert!(
        zym_linalg::is_zero_rational_expr(arena, reduced),
        "expression is not zero"
    );
}

fn eval_poly(coeffs: &[malachite_nz::integer::Integer], s: [f64; 2]) -> [f64; 2] {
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

fn cdiv(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let d = b[0] * b[0] + b[1] * b[1];
    [
        (a[0] * b[0] + a[1] * b[1]) / d,
        (a[1] * b[0] - a[0] * b[1]) / d,
    ]
}

fn rc_lowpass(arena: &Arena) -> (Netlist, NodeId, SymbolId, SymbolId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    let r = sym(arena, "R");
    let c = sym(arena, "C");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, r);
    net.add_capacitor(out, GND, c);
    (net, out, r, c)
}

#[test]
fn symbolic_rc_lowpass() {
    let arena = Arena::new(2);
    let (net, out, r, c) = rc_lowpass(&arena);
    let s = sym(&arena, "s");
    let h = transfer_function(
        &arena,
        &net,
        out,
        GND,
        s,
        ExprId::ONE,
        SymbolicSolveOptions::default(),
    )
    .unwrap();
    let s_expr = arena.intern_sym(B, s);
    let r_expr = arena.intern_sym(B, r);
    let c_expr = arena.intern_sym(B, c);
    let denom = arena.add(B, &[ExprId::ONE, arena.mul(B, &[s_expr, r_expr, c_expr])]);
    let residual = arena.sub(B, arena.mul(B, &[h.expr, denom]), ExprId::ONE);
    assert_zero(&arena, residual);
}

#[test]
fn semi_symbolic_rc_lowpass() {
    let arena = Arena::new(2);
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, (1000, 1));
    net.add_capacitor(out, GND, (1, 1_000_000_000));
    let sys = zym_circuit::stamp::stamp_spoly(&net, &arena.base_big).unwrap();
    eprintln!("pattern: {:?}", sys.y.pattern());
    eprintln!(
        "rhs: {:?}",
        sys.j.iter().map(|p| p.terms.len()).collect::<Vec<_>>()
    );
    let plan = zym_linalg::MnaPlan::compile(&sys);
    eprintln!(
        "plan: {:?}",
        plan.as_ref()
            .map(|p| (p.row_perm.clone(), p.col_perm.clone(), p.fill_markowitz))
            .map_err(|e| format!("{e:?}"))
    );
    eprintln!(
        "direct: {:?}",
        zym_linalg::solve_transfer_function_with_report(&sys, 1, &arena)
            .map(|r| (r.primes_used, r.frequency_shift))
            .map_err(|e| format!("{e:?}"))
    );
    let p = plan.unwrap();
    eprintln!(
        "plan solve: {:?}",
        p.solve(&sys, 1, &arena)
            .map(|r| (r.primes_used, r.frequency_shift))
            .map_err(|e| format!("{e:?}"))
    );
    let tf = match solve_semi_symbolic(&arena, &net, out, GND) {
        Ok(t) => t,
        Err(e) => panic!("semi error: {e:?}"),
    };
    eprintln!("numer={:?} denom={:?}", tf.numer, tf.denom);
    assert!(tf.denom.len() >= 2, "H(s) must have an s term");
    for &omega in &[0.0, 10.0, 1000.0, 1.0e6] {
        let s = [0.0, omega];
        let numer = eval_poly(&tf.numer, s);
        let denom = eval_poly(&tf.denom, s);
        let h = cdiv(numer, denom);
        let expected = cdiv([1.0, 0.0], [1.0, omega * 1000.0 * 1.0e-9]);
        let scale = expected[0].abs().max(expected[1].abs()).max(1e-300);
        assert!(
            ((h[0] - expected[0]).powi(2) + (h[1] - expected[1]).powi(2)).sqrt() / scale < 1e-13,
            "omega={omega}: got {h:?}, expected {expected:?}"
        );
    }
}

#[test]
fn compiled_ac_rc_lowpass() {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, 1000.0);
    net.add_capacitor(out, GND, 1.0e-9);
    let plan = SparseAcPlan::compile(&net, AcPlanOptions::new(out, GND)).unwrap();
    for &omega in &[0.0, 10.0, 1000.0, 1.0e6] {
        let h = plan.solve_omega(omega).unwrap();
        let expected = cdiv([1.0, 0.0], [1.0, omega * 1000.0 * 1.0e-9]);
        assert!((h[0] - expected[0]).abs() < 1e-13);
        assert!((h[1] - expected[1]).abs() < 1e-13);
    }
    assert_eq!(plan.value_count(), net.elements().len());
}

#[test]
fn semi_symbolic_plan_reuses_topology() {
    let arena = Arena::new(2);
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let out = net.node("out");
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, out, (1000, 1));
    net.add_capacitor(out, GND, (1, 1_000_000_000));
    let plan = zym_circuit::SemiSymbolicPlan::compile(&arena, &net, out, GND).unwrap();
    let nominal = plan.solve(&arena).unwrap();
    let direct = solve_semi_symbolic(&arena, &net, out, GND).unwrap();
    assert_eq!(nominal.numer, direct.numer);
    assert_eq!(nominal.denom, direct.denom);
    // Re-solve with updated values on the same plan.
    let mut updated = net.clone();
    updated.apply_values(&[1.0, 2000.0, 2.0e-9]).unwrap();
    let via_plan = plan
        .solve_with_values(&arena, &[1.0, 2000.0, 2.0e-9])
        .unwrap();
    let fresh = solve_semi_symbolic(&arena, &updated, out, GND).unwrap();
    assert_eq!(via_plan.numer, fresh.numer);
    assert_eq!(via_plan.denom, fresh.denom);
}

#[test]
fn element_roundtrip_and_subcircuit() {
    let mut sub = zym_circuit::Subcircuit::new(2);
    let mid = sub.add_internal_node();
    sub.add_resistor(NodeId(0), mid, 1i64);
    sub.add_capacitor(mid, NodeId(1), 2i64);
    let mut net = Netlist::new();
    let a = net.node("a");
    let b = net.node("b");
    let first = net
        .instantiate(&sub, &[a, b], &[(1, ElemValue::Rational(5, 1))])
        .unwrap();
    assert_eq!(first, 0);
    assert_eq!(net.elements().len(), 2);
    match &net.elements()[1] {
        Element::Capacitor { val, .. } => {
            assert_eq!(*val, ElemValue::Rational(5, 1));
        }
        other => panic!("unexpected {other:?}"),
    }
}
