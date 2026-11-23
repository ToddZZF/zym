//! Phase 5 benchmark: 50x50 sparse symbolic MNA RC-ladder transfer function.
//!
//! Prints the Markowitz fill reduction, FFT length, prime count, and the
//! end-to-end per-derivation time.

use std::time::Instant;

use zym_core::Arena;
use zym_linalg::{solve_transfer_function_with_report, MnaSystem, SPoly};

fn ladder(n: usize, big: &zym_core::BigArena) -> MnaSystem {
    let mut entries = Vec::new();
    for i in 0..n {
        let mut diag = SPoly::s();
        // Source conductance at node 0; series resistor to the right; shunt
        // capacitor on every node.
        diag = diag.add(&SPoly::constant(1), big);
        if i > 0 {
            diag = diag.add(&SPoly::constant(1), big);
        }
        entries.push((i, i, diag));
        if i + 1 < n {
            entries.push((i, i + 1, SPoly::constant(-1)));
            entries.push((i + 1, i, SPoly::constant(-1)));
        }
    }
    let mut j = vec![SPoly::zero(); n];
    j[0] = SPoly::constant(1);
    MnaSystem::from_entries(n, entries, j, big)
}

fn main() {
    let arena = Arena::new(4096);
    let big = &arena.base_big;
    let n = 50usize;
    let sys = ladder(n, big);
    println!("== 50x50 sparse circuit MNA transfer function ==");
    println!("matrix: {n} nodes, {} nonzeros", sys.y.nnz());
    let start = Instant::now();
    let report = solve_transfer_function_with_report(&sys, n - 1, &arena)
        .expect("50-node ladder transfer function");
    let elapsed = start.elapsed();
    println!(
        "solved in {:.1} ms  (fft_len {}, primes {}, plan ops {}, slots {})",
        elapsed.as_secs_f64() * 1000.0,
        report.fft_len,
        report.primes_used,
        report.plan_ops,
        report.plan_slots
    );
    println!(
        "fill: natural {} -> markowitz {}",
        report.fill_natural, report.fill_markowitz
    );
    let num_deg = report.transfer.num.max_per_var()[0];
    let den_deg = report.transfer.den.max_per_var()[0];
    println!("numerator degree {num_deg}, denominator degree {den_deg}");
    println!(
        "denominator leading coefficient {}",
        report.transfer.den.coeffs[0].to_string_value(big)
    );
}
