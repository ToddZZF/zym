//! Batch C3 benchmark: error-bounded SAG, `fold_parallel` recovery and
//! Phase 7B-certified post-SAG Bode sweeps.
//!
//! ```bash
//! cargo bench --bench c3_sag_asymptotic
//! ```

use std::time::Instant;

use zym_circuit::{
    asymptotic_dominant, sag_simplify, ElemValue, Netlist, NodeId, SagConfig, SagResult, GND,
};
use zym_core::{Arena, ExprId, RegionKind, SymbolId};

const B: RegionKind = RegionKind::Base;

fn sym(a: &Arena, name: &str) -> (SymbolId, ExprId) {
    let s = a.symbol(name);
    (s, a.intern_sym(B, s))
}

fn log_grid(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| lo * (hi / lo).powf(i as f64 / (n - 1) as f64))
        .collect()
}

fn time_best<F: FnMut()>(reps: usize, mut f: F) -> f64 {
    let mut best = f64::INFINITY;
    for _ in 0..reps {
        let start = Instant::now();
        f();
        best = best.min(start.elapsed().as_secs_f64());
    }
    best
}

fn lcg(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*seed >> 11) as f64) / ((1u64 << 53) as f64)
}

fn corners(nominal: &[f64], n: usize, seed: &mut u64) -> Vec<Vec<f64>> {
    (0..n)
        .map(|_| {
            nominal
                .iter()
                .map(|v| v * (0.9 + 0.2 * lcg(seed)))
                .collect()
        })
        .collect()
}

fn split(params: &[(SymbolId, f64)]) -> (Vec<SymbolId>, Vec<f64>) {
    (
        params.iter().map(|(s, _)| *s).collect(),
        params.iter().map(|(_, v)| *v).collect(),
    )
}

/// Additive term count of the flat `N / D` form.
fn term_count(a: &Arena, expr: ExprId) -> usize {
    let (n, d) = zym_rules::as_numer_denom_flat(a, expr);
    let count = |c: ExprId| {
        if c == ExprId::ZERO {
            0
        } else if a.op(c) == zym_core::Op::Add {
            a.children_of(c).len()
        } else {
            1
        }
    };
    count(n) + count(d)
}

// ----------------------------------------------------------------------
// circuit builders
// ----------------------------------------------------------------------

fn common_source(a: &Arena) -> (Netlist, NodeId, SymbolId, Vec<(SymbolId, f64)>) {
    let names = ["R_s", "g_m", "r_o", "R_L", "C_gd", "C_gs", "C_L"];
    let values = [1.0e2, 2.0e-3, 5.0e4, 2.0e3, 1.0e-14, 1.0e-13, 1.0e-12];
    let ids: Vec<SymbolId> = names.iter().map(|n| a.symbol(n)).collect();
    let s = a.symbol("s");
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
    (net, d, s, ids.into_iter().zip(values).collect())
}

fn rc_ladder(a: &Arena, stages: usize) -> (Netlist, NodeId, SymbolId, Vec<(SymbolId, f64)>) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    let s = a.symbol("s");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    let mut params = Vec::with_capacity(stages * 3);
    for i in 0..stages {
        let r = a.symbol(&format!("R{i}"));
        let c = a.symbol(&format!("C{i}"));
        let cp = a.symbol(&format!("Cp{i}"));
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

fn transfer(a: &Arena, net: &Netlist, out: NodeId, s: SymbolId) -> ExprId {
    zym_circuit::transfer_function(a, net, out, GND, s, ExprId::ONE, Default::default())
        .expect("symbolic transfer")
        .expr
}

/// `per_coeff * 9 * 2`-term synthetic rational: degree-8 numerator and
/// denominator whose coefficients are sums of distinct monomials drawn from
/// disjoint symbol groups; half of them carry a tiny `eps` factor and are
/// droppable. Disjoint groups keep `N` and `D` coprime.
fn synthetic_rational(
    a: &Arena,
    params: &[ExprId; 12],
    eps: ExprId,
    s: ExprId,
    per_coeff: usize,
) -> ExprId {
    let mut combos = Vec::new();
    for i in 0..6 {
        for j in i..6 {
            for k in j..6 {
                combos.push((i, j, k));
            }
        }
    }
    let mut dcombos = Vec::new();
    for i in 6..12 {
        for j in i..12 {
            for k in j..12 {
                dcombos.push((i, j, k));
            }
        }
    }
    let mut powers: Vec<ExprId> = Vec::with_capacity(9);
    powers.push(ExprId::ONE);
    for k in 1..9 {
        powers.push(a.pow(B, s, a.int(B, k as i64)));
    }
    let mut num_terms = Vec::new();
    let mut den_terms = Vec::new();
    for k in 0..9usize {
        let mut n_terms = Vec::new();
        let mut d_terms = Vec::new();
        for m in 0..per_coeff {
            let (i, j, l) = combos[(k * 7 + m) % combos.len()];
            let mut factors = vec![params[i], params[j], params[l]];
            if m % 2 == 0 {
                factors.push(eps);
            }
            n_terms.push(a.mul(B, &factors));
            let (i, j, l) = dcombos[(k * 11 + m + 3) % dcombos.len()];
            let mut factors = vec![params[i], params[j], params[l]];
            if m % 2 == 0 {
                factors.push(eps);
            }
            d_terms.push(a.mul(B, &factors));
        }
        let n_coeff = a.add(B, &n_terms);
        let d_coeff = a.add(B, &d_terms);
        num_terms.push(a.mul(B, &[n_coeff, powers[k]]));
        den_terms.push(a.mul(B, &[d_coeff, powers[k]]));
    }
    let num = a.add(B, &num_terms);
    let den = a.add(B, &den_terms);
    a.mul(B, &[num, a.pow(B, den, a.int(B, -1))])
}

// ----------------------------------------------------------------------
// reporting
// ----------------------------------------------------------------------

fn device_isa() -> String {
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    ))]
    {
        format!("{:?}", zym_jit::detect_native_isa())
    }
    #[cfg(not(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    )))]
    {
        "not-available".into()
    }
}

fn report_sag(label: &str, wall_ms: f64, result: &SagResult) {
    let r = &result.report;
    let ratio = if r.original_terms == 0 {
        1.0
    } else {
        r.kept_terms as f64 / r.original_terms as f64
    };
    let us_per_trial = if r.drop_trials == 0 {
        0.0
    } else {
        r.prune_us / r.drop_trials as f64
    };
    println!(
        "  {label:<26} {wall_ms:8.3} ms  terms {:>5} -> {:>4} ({:5.1}% kept)  ops {:>5} -> {:>4}  \
         {us_per_trial:7.2} us/trial x {:>5} trials ({:8.1} us)  cert {:7.4} dB / {:7.4} deg  corners {}",
        r.original_terms,
        r.kept_terms,
        100.0 * ratio,
        r.original_ops,
        r.simplified_ops,
        r.drop_trials,
        r.prune_us,
        r.max_mag_err_db,
        r.max_phase_err_deg,
        r.verified_corners
    );
}

// ----------------------------------------------------------------------
// benchmarks
// ----------------------------------------------------------------------

fn main() {
    println!("Batch C3 — SAG / asymptotic / Phase 7B certification benchmark");
    println!("native ISA: {}\n", device_isa());

    let a = Arena::new(8);
    let mut seed = 0x1234_5678_9abc_def0u64;

    // ------------------------------------------------------------------
    // 1. CMOS Miller amplifier, nominal + 8 corners
    // ------------------------------------------------------------------
    let (net, out, s, params) = common_source(&a);
    let h = transfer(&a, &net, out, s);
    let (param_ids, nominal) = split(&params);
    let cfg = SagConfig {
        omegas: log_grid(
            2.0 * std::f64::consts::PI * 10.0,
            2.0 * std::f64::consts::PI * 1.0e8,
            256,
        ),
        extra_corners: corners(&nominal, 8, &mut seed),
        ..SagConfig::default()
    };
    let mut mosfet = sag_simplify(&a, h, s, &param_ids, &nominal, &cfg).expect("mosfet sag");
    let wall = time_best(5, || {
        mosfet = sag_simplify(&a, h, s, &param_ids, &nominal, &cfg).expect("mosfet sag");
    });
    report_sag("CMOS Miller (256f/9c)", wall * 1e3, &mosfet);

    // ------------------------------------------------------------------
    // 2. 4-stage parasitic RC ladder (~150 terms), nominal + 8 corners
    // ------------------------------------------------------------------
    let (net, out, s2, params) = rc_ladder(&a, 4);
    let h2 = transfer(&a, &net, out, s2);
    let (param_ids2, nominal2) = split(&params);
    let cfg2 = SagConfig {
        omegas: log_grid(1e2, 1e8, 256),
        max_mag_err_db: 0.2,
        max_phase_err_deg: 1.0,
        extra_corners: corners(&nominal2, 8, &mut seed),
        ..SagConfig::default()
    };
    let mut ladder = sag_simplify(&a, h2, s2, &param_ids2, &nominal2, &cfg2).expect("ladder sag");
    let wall = time_best(5, || {
        ladder = sag_simplify(&a, h2, s2, &param_ids2, &nominal2, &cfg2).expect("ladder sag");
    });
    report_sag("RC ladder 4-stage (256f/9c)", wall * 1e3, &ladder);

    // 5-stage variant for the post-SAG sweep comparison (~600 terms).
    let (net5, out5, s5, params5) = rc_ladder(&a, 5);
    let h5 = transfer(&a, &net5, out5, s5);
    let (param_ids5, nominal5) = split(&params5);
    let cfg5 = SagConfig {
        omegas: log_grid(1e2, 1e8, 256),
        max_mag_err_db: 0.2,
        max_phase_err_deg: 1.0,
        extra_corners: corners(&nominal5, 8, &mut seed),
        ..SagConfig::default()
    };
    let mut ladder5 = sag_simplify(&a, h5, s5, &param_ids5, &nominal5, &cfg5).expect("ladder5 sag");
    let wall5 = time_best(3, || {
        ladder5 = sag_simplify(&a, h5, s5, &param_ids5, &nominal5, &cfg5).expect("ladder5 sag");
    });
    report_sag("RC ladder 5-stage (256f/9c)", wall5 * 1e3, &ladder5);

    // ------------------------------------------------------------------
    // 3. Large synthetic rational (900 terms, degree 8, 256 freqs)
    // ------------------------------------------------------------------
    let synth_syms: Vec<(SymbolId, ExprId)> = (0..12).map(|i| sym(&a, &format!("a{i}"))).collect();
    let (s_sym, s_id) = sym(&a, "s_synth");
    let (eps_sym, eps_id) = sym(&a, "eps");
    let param_exprs: [ExprId; 12] = std::array::from_fn(|i| synth_syms[i].1);
    let synth = synthetic_rational(&a, &param_exprs, eps_id, s_id, 28);
    let mut synth_ids: Vec<SymbolId> = synth_syms.iter().map(|(s, _)| *s).collect();
    synth_ids.push(eps_sym);
    let mut synth_nominal = vec![1.0f64; 12];
    synth_nominal.push(1.0e-12);
    let cfg_synth = SagConfig {
        omegas: log_grid(1.0, 1e6, 256),
        ..SagConfig::default()
    };
    let mut synth_result =
        sag_simplify(&a, synth, s_sym, &synth_ids, &synth_nominal, &cfg_synth).expect("synth sag");
    let synth_wall = time_best(3, || {
        synth_result = sag_simplify(&a, synth, s_sym, &synth_ids, &synth_nominal, &cfg_synth)
            .expect("synth sag");
    });
    report_sag(
        "synthetic 504-term (256f/1c)",
        synth_wall * 1e3,
        &synth_result,
    );

    // ------------------------------------------------------------------
    // 4. Asymptotic dominant-term latency
    // ------------------------------------------------------------------
    println!("\nAsymptotic dominant-term truncation");
    let mut weights: Vec<(SymbolId, i32)> = synth_syms.iter().map(|(s, _)| (*s, 0)).collect();
    weights.push((eps_sym, 1));
    let asym_wall = time_best(20, || {
        asymptotic_dominant(&a, synth, &weights, 0, true).expect("synth asymptotic");
    });
    let asym_out = asymptotic_dominant(&a, synth, &weights, 0, true).expect("synth asymptotic");
    println!(
        "  synthetic 504-term         {:9.3} us/iter  -> {} terms",
        asym_wall * 1e6,
        term_count(&a, asym_out)
    );
    assert!(
        asym_wall < 50e-3,
        "asymptotic on the synthetic rational must stay below 50 ms"
    );

    let ladder_weights: Vec<(SymbolId, i32)> = param_ids2
        .iter()
        .enumerate()
        .map(|(i, &sym)| (sym, if i % 3 == 2 { 1 } else { 0 }))
        .collect();
    let ladder_asym = time_best(50, || {
        asymptotic_dominant(&a, h2, &ladder_weights, 0, true).expect("ladder asymptotic");
    });
    let ladder_asym_out =
        asymptotic_dominant(&a, h2, &ladder_weights, 0, true).expect("ladder asymptotic");
    println!(
        "  RC ladder 4-stage          {:9.3} us/iter  -> {} terms",
        ladder_asym * 1e6,
        term_count(&a, ladder_asym_out)
    );
    assert!(
        ladder_asym < 1e-3,
        "asymptotic on the ladder must be sub-ms"
    );

    // A transfer function that has already been flattened (the common SAG
    // output shape) skips the input expansion entirely.
    let flat_ladder = {
        let (n, d) = zym_rules::as_numer_denom_flat(&a, h2);
        if d == ExprId::ONE {
            n
        } else {
            a.mul(B, &[n, a.pow(B, d, a.int(B, -1))])
        }
    };
    let flat_asym = time_best(50, || {
        asymptotic_dominant(&a, flat_ladder, &ladder_weights, 0, true).expect("flat asymptotic");
    });
    let flat_out =
        asymptotic_dominant(&a, flat_ladder, &ladder_weights, 0, true).expect("flat asymptotic");
    println!(
        "  RC ladder 4-stage (flat)   {:9.3} us/iter  -> {} terms",
        flat_asym * 1e6,
        term_count(&a, flat_out)
    );
    assert!(flat_asym < 1e-3, "flat ladder asymptotic must be sub-ms");

    let all_zero: Vec<(SymbolId, i32)> = param_ids2.iter().map(|&s| (s, 0)).collect();
    let ladder_full = time_best(50, || {
        asymptotic_dominant(&a, h2, &all_zero, 0, true).expect("ladder asymptotic");
    });
    println!(
        "  RC ladder 4-stage order-1  {:9.3} us/iter",
        ladder_full * 1e6
    );

    // ------------------------------------------------------------------
    // 5. Post-SAG 100k-point Bode sweep speedup
    // ------------------------------------------------------------------
    println!("\nPost-SAG 100k-point Phase 7B complex sweep");
    let simp_eval = if a.meta(ladder5.expr).feat_mask & zym_core::FeatFlags::HAS_PARALLEL != 0 {
        zym_rules::expand_parallel_ref(&a, ladder5.expr)
    } else {
        ladder5.expr
    };
    let original_prog =
        zym_jit::compile_multi(&a, &[h5], &[s5], &param_ids5).expect("compile original");
    let simplified_prog =
        zym_jit::compile_multi(&a, &[simp_eval], &[s5], &param_ids5).expect("compile simplified");
    const N: usize = 100_000;
    let s_im: Vec<f64> = (0..N)
        .map(|i| 1e2 * (1e8f64 / 1e2).powf(i as f64 / (N - 1) as f64))
        .collect();
    let s_re = vec![0.0f64; N];
    let mut re = vec![0.0f64; N];
    let mut im = vec![0.0f64; N];
    let mut run = |program: &zym_jit::FlatProgram| -> f64 {
        let mut best = f64::INFINITY;
        for _ in 0..6 {
            let start = Instant::now();
            program
                .eval_multi_complex_soa_real_params_into(
                    &[&s_re],
                    &[&s_im],
                    &nominal5,
                    &mut [&mut re[..]],
                    &mut [&mut im[..]],
                )
                .expect("sweep");
            best = best.min(start.elapsed().as_secs_f64());
        }
        best * 1e3
    };
    let original_ms = run(&original_prog);
    let simplified_ms = run(&simplified_prog);
    let original_isa = original_prog
        .cached_native(true)
        .map(|k| format!("{:?}", k.isa()))
        .unwrap_or_else(|| "interpreter".into());
    println!(
        "  original   ({} ops): {:8.3} ms   ({})",
        ladder5.report.original_ops, original_ms, original_isa
    );
    println!(
        "  simplified ({} ops): {:8.3} ms   speedup {:.2}x",
        ladder5.report.simplified_ops,
        simplified_ms,
        original_ms / simplified_ms
    );
    assert!(
        simplified_ms < original_ms,
        "SAG-simplified sweep must be faster"
    );

    println!("\nAll Batch C3 benchmarks complete.");
}
