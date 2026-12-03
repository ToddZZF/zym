//! Batch C4 A/B benchmark: lockstep SIMD sparse AC + exact adjoint
//! sensitivities + lockstep modular MNA.
//!
//! Custom harness (no criterion) so the exact release numbers are printed.
//!
//! ```bash
//! cargo bench --bench c4_simd_sparse_ac
//! RAYON_NUM_THREADS=1 cargo bench --bench c4_simd_sparse_ac
//! ZYM_AC_SIMD=avx2 ZYM_MOD_MNA_SIMD=avx2 cargo bench --bench c4_simd_sparse_ac
//! ```

use std::time::Instant;

use zym_circuit::{AcPlanOptions, AcSimdMode, Netlist, NodeId, SparseAcPlan, GND};
use zym_core::Arena;

fn best<F: FnMut()>(iters: usize, mut f: F) -> f64 {
    let mut best = f64::INFINITY;
    for _ in 0..iters {
        let start = Instant::now();
        f();
        best = best.min(start.elapsed().as_secs_f64());
    }
    best
}

fn ms(seconds: f64) -> f64 {
    seconds * 1e3
}

/// 500 stages => 1 Vsrc + 500 R + 500 C = 1,001 elements, 502 unknowns.
fn rc_ladder(stages: usize) -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    for _ in 0..stages {
        let next = net.add_node();
        net.add_resistor(prev, next, 1000.0);
        net.add_capacitor(next, GND, 1.0e-9);
        prev = next;
    }
    (net, prev)
}

/// Realistic rational-valued ladder: R = 3/2, C = 2/5. The exact pipeline
/// clears the denominators per row, so several 30-bit primes are needed even
/// though the component values are small.
fn rational_rc_ladder(stages: usize) -> (Netlist, NodeId) {
    let mut net = Netlist::new();
    let vin = net.node("vin");
    net.add_vsrc(vin, GND, 1i64);
    let mut prev = vin;
    for _ in 0..stages {
        let next = net.add_node();
        net.add_resistor(prev, next, (3, 2));
        net.add_capacitor(next, GND, (2, 5));
        prev = next;
    }
    (net, prev)
}

fn mode_name(mode: AcSimdMode) -> &'static str {
    match mode {
        AcSimdMode::Off => "scalar",
        AcSimdMode::Avx2 => "avx2",
        AcSimdMode::Avx512 => "avx512",
        AcSimdMode::Auto => "auto",
    }
}

fn main() {
    let threads = std::env::var("RAYON_NUM_THREADS").unwrap_or_else(|_| "default".into());
    println!("== Batch C4 SIMD sparse AC / adjoint / modular MNA (threads={threads}) ==");

    // ------------------------------------------------------------------
    // Tier 3: 1,001-element compiled SparseAcPlan
    // ------------------------------------------------------------------
    let (net, out) = rc_ladder(500);
    let plan = SparseAcPlan::compile(&net, AcPlanOptions::new(out, GND)).expect("plan");
    println!(
        "\n-- Tier 3 SparseAcPlan: {} elements, {} unknowns, {} slots, fill {} --",
        net.elements().len(),
        plan.unknowns(),
        plan.slots(),
        plan.fill()
    );

    let n_freq_small = 1000usize;
    let n_freq_big = 10_000usize;
    let omegas_small: Vec<f64> = (0..n_freq_small)
        .map(|i| 1.0 + i as f64 * (1.0e5 / n_freq_small as f64))
        .collect();
    let omegas_big: Vec<f64> = (0..n_freq_big)
        .map(|i| 1.0 + i as f64 * (1.0e5 / n_freq_big as f64))
        .collect();

    let modes = [AcSimdMode::Off, AcSimdMode::Avx2, AcSimdMode::Avx512];
    let mut base_1k = 0.0;
    for mode in modes {
        if !mode.is_available() {
            println!("  {:<7} unavailable", mode_name(mode));
            continue;
        }
        let mut re = vec![0.0; n_freq_small];
        let mut im = vec![0.0; n_freq_small];
        let elapsed = best(3, || {
            plan.sweep_into_with_mode(&omegas_small, &mut re, &mut im, mode)
                .unwrap();
        });
        if mode == AcSimdMode::Off {
            base_1k = elapsed;
        }
        println!(
            "  1,000 freqs {:<7}: {:8.3} ms total, {:6.3} us/freq, {:5.2}x vs scalar",
            mode_name(mode),
            ms(elapsed),
            elapsed * 1e6 / n_freq_small as f64,
            if elapsed > 0.0 {
                base_1k / elapsed
            } else {
                0.0
            }
        );
        let mut re = vec![0.0; n_freq_big];
        let mut im = vec![0.0; n_freq_big];
        let elapsed = best(3, || {
            plan.sweep_into_with_mode(&omegas_big, &mut re, &mut im, mode)
                .unwrap();
        });
        println!(
            "  10,000 freqs {:<6}: {:8.3} ms total, {:6.3} us/freq",
            mode_name(mode),
            ms(elapsed),
            elapsed * 1e6 / n_freq_big as f64
        );
    }

    // 100 Monte Carlo corners x 1,000 frequencies = 100k LU solves.
    let n_values = plan.value_count();
    let base: Vec<f64> = net
        .elements()
        .iter()
        .map(|e| e.value().as_f64().unwrap_or(0.0))
        .collect();
    let mut corners = Vec::with_capacity(100 * n_values);
    for corner in 0..100usize {
        let factor = 1.0 + 0.001 * corner as f64;
        for &value in &base {
            corners.push(value * factor);
        }
    }
    let omegas: Vec<f64> = (0..1000).map(|i| 1.0 + i as f64 * 100.0).collect();
    let mut base_corner = 0.0;
    for mode in modes {
        if !mode.is_available() {
            continue;
        }
        let mut re = vec![0.0; 100 * omegas.len()];
        let mut im = vec![0.0; 100 * omegas.len()];
        let elapsed = best(2, || {
            plan.sweep_corners_into_with_mode(&corners, 100, &omegas, &mut re, &mut im, mode)
                .unwrap();
        });
        if mode == AcSimdMode::Off {
            base_corner = elapsed;
        }
        println!(
            "  100 corners x 1,000 freqs {:<7}: {:8.3} ms, {:6.3} us/solve, {:5.2}x",
            mode_name(mode),
            ms(elapsed),
            elapsed * 1e6 / 100_000.0,
            if elapsed > 0.0 {
                base_corner / elapsed
            } else {
                0.0
            }
        );
    }

    // ------------------------------------------------------------------
    // O(1) exact adjoint sensitivities: ALL 1,001 gradients x 1,000 freqs
    // ------------------------------------------------------------------
    println!("\n-- exact adjoint sensitivities (1,001 elements x 1,000 freqs) --");
    let elements: Vec<usize> = (0..plan.value_count()).collect();
    let mut re = vec![0.0; omegas_small.len()];
    let mut im = vec![0.0; omegas_small.len()];
    let mut sre = vec![0.0; elements.len() * omegas_small.len()];
    let mut sim = vec![0.0; elements.len() * omegas_small.len()];
    let primal = best(3, || {
        plan.sweep_into_with_mode(&omegas_small, &mut re, &mut im, AcSimdMode::Auto)
            .unwrap();
    });
    let one = [0usize];
    let adjoint_only = best(2, || {
        plan.sweep_with_sensitivities_into(
            &omegas_small,
            &one,
            &mut re,
            &mut im,
            &mut sre[..omegas_small.len()],
            &mut sim[..omegas_small.len()],
        )
        .unwrap();
    });
    println!(
        "  adjoint only (1 elem): {:8.3} ms, overhead {:.2}x primal",
        ms(adjoint_only),
        adjoint_only / primal
    );
    for count in [1usize, 101, 301, 501, 701, 901, 1001] {
        let subset: Vec<usize> = (0..count).collect();
        let mut sr = vec![0.0; count * omegas_small.len()];
        let mut si = vec![0.0; count * omegas_small.len()];
        let elapsed = best(2, || {
            plan.sweep_with_sensitivities_into(
                &omegas_small,
                &subset,
                &mut re,
                &mut im,
                &mut sr,
                &mut si,
            )
            .unwrap();
        });
        println!(
            "  {count:>4} elements: {:8.3} ms, overhead {:.2}x",
            ms(elapsed),
            elapsed / primal
        );
    }
    let adjoint = best(2, || {
        plan.sweep_with_sensitivities_into(
            &omegas_small,
            &elements,
            &mut re,
            &mut im,
            &mut sre,
            &mut sim,
        )
        .unwrap();
    });
    println!(
        "  primal only        : {:8.3} ms ({:6.3} us/freq)",
        ms(primal),
        primal * 1e6 / omegas_small.len() as f64
    );
    println!(
        "  primal + 1,001 sens: {:8.3} ms ({:6.3} us/freq), overhead {:.2}x primal",
        ms(adjoint),
        adjoint * 1e6 / omegas_small.len() as f64,
        adjoint / primal
    );
    println!(
        "  vs 1,001 finite-difference sweeps: {:.0}x faster",
        1001.0 * primal / adjoint
    );

    // ------------------------------------------------------------------
    // 5,000-element mega circuit x 1,000 frequencies
    // ------------------------------------------------------------------
    let (mega, mega_out) = rc_ladder(2500);
    let mega_plan =
        SparseAcPlan::compile(&mega, AcPlanOptions::new(mega_out, GND)).expect("mega plan");
    let mut re = vec![0.0; omegas_small.len()];
    let mut im = vec![0.0; omegas_small.len()];
    let elapsed = best(2, || {
        mega_plan
            .sweep_into(&omegas_small, &mut re, &mut im)
            .unwrap();
    });
    println!(
        "\n-- 5,000-element mega circuit: {} unknowns, {} slots --\n  1,000 freqs: {:8.3} ms ({:6.3} us/freq)",
        mega_plan.unknowns(),
        mega_plan.slots(),
        ms(elapsed),
        elapsed * 1e6 / omegas_small.len() as f64
    );

    // ------------------------------------------------------------------
    // Tier 2: exact semi-symbolic H(s), 50/100/200-stage ladders
    // ------------------------------------------------------------------
    println!("\n-- Tier 2 modular SparseLuPlan: reusable exact H(s) --");
    let arena = Arena::new(4);
    for stages in [50usize, 100, 200] {
        let (net, out) = rational_rc_ladder(stages);
        let plan = match zym_circuit::SemiSymbolicPlan::compile(&arena, &net, out, GND) {
            Ok(plan) => plan,
            Err(e) => {
                println!("  {stages:>3}-stage: compile failed: {e}");
                continue;
            }
        };
        let _ = plan.solve(&arena).unwrap();
        let elapsed = best(3, || {
            let _ = plan.solve(&arena).unwrap();
        });
        println!(
            "  {stages:>3}-stage RC: reusable solve {:8.3} ms",
            ms(elapsed)
        );
    }
}
