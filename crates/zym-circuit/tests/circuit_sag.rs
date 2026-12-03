//! Batch C3: SAG pruning + `fold_parallel` + Phase 7B JIT certification, and
//! exact asymptotic dominant-term truncation.

use std::collections::HashSet;
use std::time::Instant;

use zym_circuit::{
    asymptotic_dominant, sag_simplify, CircuitError, ElemValue, Netlist, NodeId, SagConfig, GND,
};
use zym_core::{Arena, ExprId, ExtKind, RegionKind, SymbolId};

const B: RegionKind = RegionKind::Base;

// ----------------------------------------------------------------------
// helpers
// ----------------------------------------------------------------------

fn sym(a: &Arena, name: &str) -> (SymbolId, ExprId) {
    let s = a.symbol(name);
    (s, a.intern_sym(B, s))
}

fn mul(a: &Arena, xs: &[ExprId]) -> ExprId {
    a.mul(B, xs)
}

fn add(a: &Arena, xs: &[ExprId]) -> ExprId {
    a.add(B, xs)
}

fn powi(a: &Arena, e: ExprId, k: i64) -> ExprId {
    a.pow(B, e, a.int(B, k))
}

/// Log-spaced frequency grid (rad/s).
fn log_grid(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| lo * (hi / lo).powf(i as f64 / (n - 1) as f64))
        .collect()
}

fn hz(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    log_grid(lo * std::f64::consts::TAU, hi * std::f64::consts::TAU, n)
}

fn has_parallel_node(arena: &Arena, root: ExprId) -> bool {
    let mut stack = vec![root];
    let mut seen: HashSet<ExprId> = HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if arena.ext_of(id).map(|e| e.kind) == Some(ExtKind::Parallel) {
            return true;
        }
        if !arena.node(id).is_leaf() {
            stack.extend(arena.children_of(id).iter().copied());
        }
    }
    false
}

fn eval_form(arena: &Arena, id: ExprId) -> ExprId {
    if arena.meta(id).feat_mask & zym_core::FeatFlags::HAS_PARALLEL != 0 {
        zym_rules::expand_parallel_ref(arena, id)
    } else {
        id
    }
}

/// Independent JIT Bode comparison of `original` vs `simplified` across every
/// corner on `s = j*omega`.
fn worst_errors(
    arena: &Arena,
    original: ExprId,
    simplified: ExprId,
    freq: SymbolId,
    params: &[SymbolId],
    corners: &[Vec<f64>],
    grid: &[f64],
) -> (f64, f64) {
    let simplified = eval_form(arena, simplified);
    let program =
        zym_jit::compile_multi(arena, &[original, simplified], &[freq], params).expect("compile");
    let n = grid.len();
    let zero = vec![0.0f64; n];
    let mut a_re = vec![0.0f64; n];
    let mut a_im = vec![0.0f64; n];
    let mut b_re = vec![0.0f64; n];
    let mut b_im = vec![0.0f64; n];
    let mut worst_db = 0.0f64;
    let mut worst_deg = 0.0f64;
    for corner in corners {
        program
            .eval_multi_complex_soa_real_params_into(
                &[&zero],
                &[grid],
                corner,
                &mut [&mut a_re, &mut b_re],
                &mut [&mut a_im, &mut b_im],
            )
            .expect("corner eval");
        let mut max_ref = 0.0f64;
        for j in 0..n {
            max_ref = max_ref.max(a_re[j].hypot(a_im[j]));
        }
        let floor2 = (1e-6 * max_ref).powi(2);
        for j in 0..n {
            let mo = a_re[j].hypot(a_im[j]).max(1e-300);
            let ms = b_re[j].hypot(b_im[j]).max(1e-300);
            let db = (20.0 * (ms / mo).log10()).abs();
            if db.is_finite() {
                worst_db = worst_db.max(db);
            }
            let ref2 = a_re[j] * a_re[j] + a_im[j] * a_im[j];
            if ref2 >= floor2 {
                let deg = (a_re[j] * b_im[j] - a_im[j] * b_re[j])
                    .atan2(a_re[j] * b_re[j] + a_im[j] * b_im[j])
                    .abs()
                    .to_degrees();
                worst_deg = worst_deg.max(deg);
            }
        }
    }
    (worst_db, worst_deg)
}

fn assert_no_scratch_leak(arena: &Arena) {
    assert_eq!(
        arena.region(RegionKind::Scratch).node_count(),
        0,
        "scratch region leaked"
    );
}

/// Deterministic LCG in `[0, 1)`.
fn lcg(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*seed >> 11) as f64) / ((1u64 << 53) as f64)
}

// ----------------------------------------------------------------------
// circuits
// ----------------------------------------------------------------------

/// Common-source MOSFET: source resistance, output resistance, load, Miller
/// `C_gd`, `C_gs` and `C_L`.
fn common_source(arena: &Arena) -> (Netlist, NodeId, SymbolId, Vec<(SymbolId, f64)>) {
    let names = ["R_s", "g_m", "r_o", "R_L", "C_gd", "C_gs", "C_L"];
    let values = [1.0e2, 2.0e-3, 5.0e4, 2.0e3, 1.0e-14, 1.0e-13, 1.0e-12];
    let ids: Vec<SymbolId> = names.iter().map(|n| arena.symbol(n)).collect();
    let s = arena.symbol("s");
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let g = net.node("g");
    let d = net.node("d");
    let value = |i: usize| ElemValue::Sym(ids[i]);
    net.add_vsrc(vin, GND, 1i64);
    net.add_resistor(vin, g, value(0));
    net.add_resistor(d, GND, value(2));
    net.add_resistor(d, GND, value(3));
    net.add_vccs(d, GND, g, GND, value(1));
    net.add_capacitor(g, d, value(4));
    net.add_capacitor(g, GND, value(5));
    net.add_capacitor(d, GND, value(6));
    let params = ids.into_iter().zip(values).collect();
    (net, d, s, params)
}

/// `stages`-section RC ladder with a tiny parasitic shunt capacitor at every
/// node.
fn rc_ladder(arena: &Arena, stages: usize) -> (Netlist, NodeId, SymbolId, Vec<(SymbolId, f64)>) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let s = arena.symbol("s");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    let mut params = Vec::with_capacity(stages * 3);
    for i in 0..stages {
        let r = arena.symbol(&format!("R{i}"));
        let c = arena.symbol(&format!("C{i}"));
        let cp = arena.symbol(&format!("Cp{i}"));
        params.push((r, 1.0e3));
        params.push((c, 1.0e-9));
        params.push((cp, 1.0e-15));
        let next = net.add_node();
        net.add_resistor(prev, next, ElemValue::Sym(r));
        net.add_capacitor(next, GND, ElemValue::Sym(c));
        net.add_capacitor(next, GND, ElemValue::Sym(cp));
        prev = next;
    }
    (net, prev, s, params)
}

fn transfer(arena: &Arena, net: &Netlist, out: NodeId, freq: SymbolId) -> ExprId {
    zym_circuit::transfer_function(arena, net, out, GND, freq, ExprId::ONE, Default::default())
        .expect("symbolic transfer")
        .expr
}

fn split_params(params: &[(SymbolId, f64)]) -> (Vec<SymbolId>, Vec<f64>) {
    (
        params.iter().map(|(s, _)| *s).collect(),
        params.iter().map(|(_, v)| *v).collect(),
    )
}

// ----------------------------------------------------------------------
// SAG correctness
// ----------------------------------------------------------------------

#[test]
fn sag_rc_no_spurious_drops() {
    let a = Arena::new(4);
    let (s, s_id) = sym(&a, "s");
    let (r, r_id) = sym(&a, "R");
    let (c, c_id) = sym(&a, "C");
    let den = add(&a, &[ExprId::ONE, mul(&a, &[s_id, r_id, c_id])]);
    let h = powi(&a, den, -1);
    let cfg = SagConfig {
        omegas: hz(10.0, 1.0e8, 128),
        ..SagConfig::default()
    };
    let result = sag_simplify(&a, h, s, &[r, c], &[1e3, 1e-9], &cfg).expect("sag");
    assert_eq!(result.report.original_terms, 3);
    assert_eq!(result.report.kept_terms, 3);
    assert_eq!(result.report.dropped_terms, 0);
    assert!(result.report.max_mag_err_db <= 1e-12);
    assert!(result.report.max_phase_err_deg <= 1e-9);
    assert_eq!(result.report.verified_corners, 1);
    assert_no_scratch_leak(&a);
}

#[test]
fn sag_drops_tiny_parasitic() {
    let a = Arena::new(4);
    let (s, s_id) = sym(&a, "s");
    let (r, r_id) = sym(&a, "R");
    let (c, c_id) = sym(&a, "C");
    let (cp, cp_id) = sym(&a, "Cp");
    let den = add(
        &a,
        &[
            ExprId::ONE,
            mul(&a, &[s_id, r_id, c_id]),
            mul(&a, &[powi(&a, s_id, 2), r_id, r_id, c_id, cp_id]),
        ],
    );
    let h = powi(&a, den, -1);
    let cfg = SagConfig {
        omegas: hz(10.0, 1.0e8, 128),
        ..SagConfig::default()
    };
    let result = sag_simplify(&a, h, s, &[r, c, cp], &[1e3, 1e-9, 1e-18], &cfg).expect("sag");
    assert!(
        result.report.dropped_terms >= 1,
        "the tiny s^2 term should drop"
    );
    assert!(result.report.kept_terms < result.report.original_terms);
    assert!(result.report.max_mag_err_db <= 0.5);
    assert!(result.report.max_phase_err_deg <= 2.0);
    assert_no_scratch_leak(&a);
}

#[test]
fn sag_common_source_mosfet_monte_carlo() {
    let a = Arena::new(4);
    let (net, out, s, params) = common_source(&a);
    let h = transfer(&a, &net, out, s);
    let (param_ids, nominal) = split_params(&params);
    let cfg = SagConfig {
        omegas: hz(10.0, 1.0e8, 256),
        max_mag_err_db: 0.5,
        max_phase_err_deg: 2.0,
        ..SagConfig::default()
    };
    let result = sag_simplify(&a, h, s, &param_ids, &nominal, &cfg).expect("sag");
    assert!(
        result.report.kept_terms < result.report.original_terms,
        "expected term reduction, got {} -> {}",
        result.report.original_terms,
        result.report.kept_terms
    );
    assert!(result.report.dropped_terms >= 3);
    assert!(result.report.max_mag_err_db <= 0.5);
    assert!(result.report.max_phase_err_deg <= 2.0);
    assert_eq!(result.report.verified_corners, 1);
    assert_eq!(result.report.worst_omega, 0.0);

    // Independent verification: 20 random +/-10% corners, not used by pruning.
    let mut seed = 0x5eed_1234_9876_abcu64;
    let corners: Vec<Vec<f64>> = (0..20)
        .map(|_| {
            nominal
                .iter()
                .map(|v| v * (0.9 + 0.2 * lcg(&mut seed)))
                .collect()
        })
        .collect();
    let (worst_db, worst_deg) =
        worst_errors(&a, h, result.expr, s, &param_ids, &corners, &cfg.omegas);
    eprintln!(
        "MOSFET SAG: {} -> {} terms, certified {:.4} dB / {:.4} deg, MC {:.4} dB / {:.4} deg",
        result.report.original_terms,
        result.report.kept_terms,
        result.report.max_mag_err_db,
        result.report.max_phase_err_deg,
        worst_db,
        worst_deg
    );
    assert!(
        worst_db <= 0.5 + 1e-9,
        "Monte Carlo magnitude {worst_db} dB"
    );
    assert!(worst_deg <= 2.0 + 1e-9, "Monte Carlo phase {worst_deg} deg");
    assert_no_scratch_leak(&a);
}

#[test]
fn sag_five_stage_parasitic_ladder() {
    let a = Arena::new(4);
    let (net, out, s, params) = rc_ladder(&a, 5);
    let h = transfer(&a, &net, out, s);
    let (param_ids, nominal) = split_params(&params);
    let cfg = SagConfig {
        omegas: log_grid(1e2, 1e8, 256),
        max_mag_err_db: 0.2,
        max_phase_err_deg: 1.0,
        ..SagConfig::default()
    };
    let start = Instant::now();
    let result = sag_simplify(&a, h, s, &param_ids, &nominal, &cfg).expect("sag");
    let elapsed = start.elapsed();
    eprintln!(
        "ladder SAG: {} -> {} terms ({:.1}% dropped), ops {} -> {}, {:.3} ms, {:.4} dB / {:.4} deg",
        result.report.original_terms,
        result.report.kept_terms,
        100.0 * result.report.dropped_terms as f64 / result.report.original_terms as f64,
        result.report.original_ops,
        result.report.simplified_ops,
        elapsed.as_secs_f64() * 1e3,
        result.report.max_mag_err_db,
        result.report.max_phase_err_deg
    );
    assert!(
        result.report.original_terms >= 100,
        "expected hundreds of terms, got {}",
        result.report.original_terms
    );
    let dropped_pct =
        100.0 * result.report.dropped_terms as f64 / result.report.original_terms as f64;
    assert!(
        dropped_pct > 70.0,
        "expected >70% pruning, got {dropped_pct:.1}%"
    );
    assert!(result.report.max_mag_err_db <= 0.2);
    assert!(result.report.max_phase_err_deg <= 1.0);
    if !cfg!(debug_assertions) {
        assert!(
            elapsed.as_millis() < 250,
            "release SAG latency {} ms",
            elapsed.as_millis()
        );
    }

    // Independent verification on the pruning grid (already covered by the
    // built-in certification, repeated here through a fresh programme).
    let (worst_db, worst_deg) = worst_errors(
        &a,
        h,
        result.expr,
        s,
        &param_ids,
        std::slice::from_ref(&nominal),
        &cfg.omegas,
    );
    assert!(worst_db <= 0.2 + 1e-9);
    assert!(worst_deg <= 1.0 + 1e-9);
    assert_no_scratch_leak(&a);
}

#[test]
fn sag_fold_parallel_synergy() {
    let a = Arena::new(4);
    let (s, s_id) = sym(&a, "s");
    let (r1, r1_id) = sym(&a, "R1");
    let (r2, r2_id) = sym(&a, "R2");
    let (cp, cp_id) = sym(&a, "Cp");
    let num = mul(&a, &[r1_id, r2_id]);
    let den = add(&a, &[r1_id, r2_id, mul(&a, &[s_id, cp_id, r1_id, r2_id])]);
    let h = mul(&a, &[num, powi(&a, den, -1)]);
    let base = SagConfig {
        omegas: log_grid(1e2, 1e6, 128),
        ..SagConfig::default()
    };
    let folded = sag_simplify(&a, h, s, &[r1, r2, cp], &[1e3, 1e3, 1e-15], &base).expect("sag");
    let plain = sag_simplify(
        &a,
        h,
        s,
        &[r1, r2, cp],
        &[1e3, 1e3, 1e-15],
        &SagConfig {
            fold_parallel: false,
            ..base.clone()
        },
    )
    .expect("sag");
    assert!(folded.report.dropped_terms >= 1);
    assert!(
        has_parallel_node(&a, folded.expr),
        "fold_parallel must recover R1 || R2"
    );
    assert!(
        !has_parallel_node(&a, plain.expr),
        "fold_parallel=false must not emit Parallel nodes"
    );
    assert!(folded.report.max_mag_err_db <= 0.5);
    assert!(folded.report.max_phase_err_deg <= 2.0);
    assert!(plain.report.max_mag_err_db <= 0.5);

    // Exact Bode parity between the folded and unfolded forms.
    let (db, deg) = worst_errors(
        &a,
        eval_form(&a, plain.expr),
        folded.expr,
        s,
        &[r1, r2, cp],
        &[vec![1e3, 1e3, 1e-15]],
        &base.omegas,
    );
    assert!(db <= 1e-9, "fold changed the response by {db} dB");
    assert!(deg <= 1e-9, "fold changed the phase by {deg} deg");
    assert_no_scratch_leak(&a);
}

#[test]
fn sag_eight_pvt_corners() {
    let a = Arena::new(4);
    let (net, out, s, params) = common_source(&a);
    let h = transfer(&a, &net, out, s);
    let (param_ids, nominal) = split_params(&params);
    let mut seed = 0x00c0_ffee_1234_5678u64;
    let corners: Vec<Vec<f64>> = (0..8)
        .map(|_| {
            nominal
                .iter()
                .map(|v| v * (0.8 + 0.4 * lcg(&mut seed)))
                .collect()
        })
        .collect();
    let cfg = SagConfig {
        omegas: hz(10.0, 1.0e8, 192),
        extra_corners: corners.clone(),
        ..SagConfig::default()
    };
    let result = sag_simplify(&a, h, s, &param_ids, &nominal, &cfg).expect("sag");
    eprintln!(
        "PVT SAG: {} -> {} terms, {} corners, {:.4} dB / {:.4} deg",
        result.report.original_terms,
        result.report.kept_terms,
        result.report.verified_corners,
        result.report.max_mag_err_db,
        result.report.max_phase_err_deg
    );
    assert_eq!(result.report.verified_corners, 9);
    assert!(result.report.kept_terms < result.report.original_terms);
    assert!(result.report.max_mag_err_db <= 0.5);
    assert!(result.report.max_phase_err_deg <= 2.0);

    // The same eight corners checked again with an independent programme.
    let (worst_db, worst_deg) =
        worst_errors(&a, h, result.expr, s, &param_ids, &corners, &cfg.omegas);
    assert!(
        worst_db <= 0.5 + 1e-9,
        "8-corner magnitude error {worst_db} dB"
    );
    assert!(
        worst_deg <= 2.0 + 1e-9,
        "8-corner phase error {worst_deg} deg"
    );
    assert_no_scratch_leak(&a);
}

#[test]
fn sag_rejects_pathological_expansion() {
    let a = Arena::new(4);
    let (s, _s_id) = sym(&a, "s");
    let ids: Vec<ExprId> = (0..8).map(|i| sym(&a, &format!("x{i}")).1).collect();
    let sum = add(&a, &ids);
    let monstrous = powi(&a, sum, 32);
    let h = powi(&a, add(&a, &[ExprId::ONE, monstrous]), -1);
    let params: Vec<SymbolId> = (0..8).map(|i| a.symbol(&format!("x{i}"))).collect();
    let cfg = SagConfig::default();
    let err = sag_simplify(&a, h, s, &params, &[1.0; 8], &cfg)
        .expect_err("pathological expansion must be rejected");
    assert_eq!(err, CircuitError::CapacityExceeded);

    let err = asymptotic_dominant(&a, h, &[], 0, true)
        .expect_err("pathological expansion must be rejected");
    assert_eq!(err, CircuitError::CapacityExceeded);
}

// ----------------------------------------------------------------------
// asymptotic dominant-term truncation
// ----------------------------------------------------------------------

#[test]
fn asymptotic_finite_gain_opamp() {
    let a = Arena::new(4);
    let (a0, a0_id) = sym(&a, "A_0");
    let (rf, rf_id) = sym(&a, "R_f");
    let (rin, rin_id) = sym(&a, "R_in");

    // H = (-Rf/Rin) * A0 / (A0 + 1 + Rf/Rin)
    let num = a.neg(B, mul(&a, &[rf_id, a0_id, powi(&a, rin_id, -1)]));
    let den = add(
        &a,
        &[a0_id, ExprId::ONE, mul(&a, &[rf_id, powi(&a, rin_id, -1)])],
    );
    let h = mul(&a, &[num, powi(&a, den, -1)]);

    let leading = asymptotic_dominant(&a, h, &[(a0, -1)], 0, true).expect("leading");
    let expected = a.neg(B, mul(&a, &[rf_id, powi(&a, rin_id, -1)]));
    assert_eq!(leading, expected, "A0 -> oo must yield -Rf/Rin");

    let first = asymptotic_dominant(&a, h, &[(a0, -1)], 1, true).expect("first order");
    let program = zym_jit::compile_multi(&a, &[h, first], &[], &[a0, rf, rin]).expect("compile");
    let params = [1.0e6, 1.0e3, 1.0e3];
    let mut out_h = [0.0f64];
    let mut out_first = [0.0f64];
    program
        .eval_multi_real_into(&[], &params, &mut [&mut out_h[..], &mut out_first[..]])
        .expect("multi eval");
    let exact = -1.0e6 / (1.0e6 + 1.0 + 1.0);
    assert!((out_h[0] - exact).abs() < 1e-12, "H {}", out_h[0]);
    assert!(
        (out_first[0] - exact).abs() < 1e-12,
        "first-order correction lost: {}",
        out_first[0]
    );
    assert_no_scratch_leak(&a);
}

#[test]
fn asymptotic_common_source_dominant_pole() {
    let a = Arena::new(4);
    let (s_sym, s_id) = sym(&a, "s");
    let (gm, gm_id) = sym(&a, "g_m");
    let (ro, ro_id) = sym(&a, "r_o");
    let (_rl, rl_id) = sym(&a, "R_L");
    let (_cl, cl_id) = sym(&a, "C_L");
    let (cgd, cgd_id) = sym(&a, "C_gd");
    let (cgs, cgs_id) = sym(&a, "C_gs");
    let num = mul(&a, &[gm_id, ro_id, rl_id]);
    let den = add(
        &a,
        &[
            ro_id,
            rl_id,
            mul(&a, &[s_id, cl_id, ro_id, rl_id]),
            mul(&a, &[s_id, cgd_id, gm_id, ro_id, rl_id]),
            mul(&a, &[s_id, cgs_id, ro_id, rl_id]),
        ],
    );
    let h = mul(&a, &[num, powi(&a, den, -1)]);
    let weights = [(gm, -1), (ro, -1), (cgd, 1), (cgs, 1)];

    let leading = asymptotic_dominant(&a, h, &weights, 0, false).expect("leading");
    // gm*RL / (1 + s*RL*(CL + Cgd*gm))
    let expected_den = add(
        &a,
        &[
            ExprId::ONE,
            mul(
                &a,
                &[s_id, rl_id, add(&a, &[cl_id, mul(&a, &[cgd_id, gm_id])])],
            ),
        ],
    );
    let expected = zym_rules::rat_normal(&a, mul(&a, &[gm_id, rl_id, powi(&a, expected_den, -1)]));
    // The denominator shape is not canonicalised identically (`1 + s*R*C`
    // versus the expanded flat sum), so compare the Bode response.
    let omegas = [1e3f64, 1e6, 1e8];
    let zero = vec![0.0f64; omegas.len()];
    let prog = zym_jit::compile_multi(&a, &[leading, expected], &[s_sym], &[gm, ro, _rl, _cl, cgd])
        .expect("compare compile");
    let values = [2.0e-3, 5.0e4, 2.0e3, 1.0e-12, 1.0e-14];
    let mut a_re = vec![0.0f64; omegas.len()];
    let mut a_im = vec![0.0f64; omegas.len()];
    let mut b_re = vec![0.0f64; omegas.len()];
    let mut b_im = vec![0.0f64; omegas.len()];
    prog.eval_multi_complex_soa_real_params_into(
        &[&zero],
        &[&omegas],
        &values,
        &mut [&mut a_re, &mut b_re],
        &mut [&mut a_im, &mut b_im],
    )
    .expect("compare eval");
    for j in 0..omegas.len() {
        let scale = a_re[j].hypot(a_im[j]).max(1e-300);
        let err = (a_re[j] - b_re[j]).hypot(a_im[j] - b_im[j]);
        assert!(err / scale < 1e-12, "leading form mismatch at {j}");
    }

    let first = asymptotic_dominant(&a, h, &weights, 1, false).expect("first order");
    assert_eq!(
        first,
        zym_rules::rat_normal(&a, h),
        "order_keep=1 keeps every O(eps) correction"
    );
    assert_no_scratch_leak(&a);
}

#[test]
fn asymptotic_rlc_parasitic() {
    let a = Arena::new(4);
    let (_s, s_id) = sym(&a, "s");
    let (_r, r_id) = sym(&a, "R");
    let (_l, l_id) = sym(&a, "L");
    let (_c, c_id) = sym(&a, "C");
    let (lp, lp_id) = sym(&a, "Lp");
    let (cp, cp_id) = sym(&a, "Cp");
    let ideal = add(
        &a,
        &[
            ExprId::ONE,
            mul(&a, &[s_id, r_id, c_id]),
            mul(&a, &[powi(&a, s_id, 2), l_id, c_id]),
        ],
    );
    let parasitic = mul(&a, &[powi(&a, s_id, 3), lp_id, l_id, cp_id, c_id]);
    let h = powi(&a, add(&a, &[ideal, parasitic]), -1);

    let leading = asymptotic_dominant(&a, h, &[(lp, 1), (cp, 1)], 0, true).expect("leading");
    let expected = zym_rules::rat_normal(&a, powi(&a, ideal, -1));
    assert_eq!(leading, expected, "tiny Lp/Cp must vanish at leading order");

    let corrected = asymptotic_dominant(&a, h, &[(lp, 1), (cp, 1)], 3, true).expect("order 3");
    assert_eq!(corrected, zym_rules::rat_normal(&a, h));
    assert_no_scratch_leak(&a);
}

// ----------------------------------------------------------------------
// layout red lines (Batch C3 must not move the node sizes)
// ----------------------------------------------------------------------

#[test]
fn core_layout_unchanged() {
    assert_eq!(std::mem::size_of::<zym_core::Node8>(), 8);
    assert_eq!(std::mem::size_of::<zym_core::ExtNode>(), 16);
    assert_eq!(std::mem::size_of::<zym_jit::Instr8>(), 8);
}
