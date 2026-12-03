//! C1 fast-path A/B harness: non-singular MNA solve throughput.
//!
//! Run with `cargo run --release --example c1_mna_bench`. The same file is
//! copied into a pristine `HEAD` worktree to measure the pre-C1 baseline.

use std::time::Instant;

use zym_core::Arena;
use zym_linalg::{solve_transfer_function, MnaSystem, SPoly};

fn main() {
    let arena = Arena::new(2);
    let big = &arena.base_big;
    let n = 6usize;
    let sc = SPoly::s().mul(&SPoly::constant(1), big);
    let diag = sc.add(&SPoly::constant(3), big);
    let off = sc.neg(big);
    let mut entries = Vec::new();
    for i in 0..n {
        entries.push((i, i, diag.clone()));
        if i + 1 < n {
            entries.push((i, i + 1, off.clone()));
            entries.push((i + 1, i, off.clone()));
        }
    }
    let mut rhs = vec![SPoly::zero(); n];
    rhs[0] = SPoly::constant(1);
    let sys = MnaSystem::from_entries(n, entries, rhs, big);

    for _ in 0..20 {
        solve_transfer_function(&sys, 0, &arena).expect("warmup");
    }
    let mut best = f64::INFINITY;
    let mut worst = 0.0f64;
    for _ in 0..300 {
        let t = Instant::now();
        solve_transfer_function(&sys, 0, &arena).expect("solve");
        let dt = t.elapsed().as_secs_f64();
        best = best.min(dt);
        worst = worst.max(dt);
    }
    println!(
        "mna n={n} best {:.4} ms worst {:.4} ms",
        best * 1e3,
        worst * 1e3
    );
}
