//! Memory/time probe for Dixon lifting and multi-modular CRT.
//! Run one configuration per process, e.g.
//! `N=64 MODE=dixon <binary> --ignored --nocapture`, under `/usr/bin/time -v`.
use std::time::Instant;

use zym_core::Arena;
use zym_linalg::{certify_solution, det_modular, solve_dixon, solve_multi_mod, DenseMatrix};

fn rng(seed: &mut u64) -> i64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (((*seed >> 33) % 11) as i64) - 5
}

fn random_matrix(n: usize, seed: &mut u64) -> DenseMatrix {
    let mut vals = vec![0i64; n * n];
    for i in 0..n {
        for j in 0..n {
            vals[i * n + j] = rng(seed);
        }
        vals[i * n + i] += 100; // well-conditioned enough for an exact solve
    }
    DenseMatrix::from_i64(n, n, &vals)
}

#[test]
#[ignore = "memory probe; run one configuration per process"]
fn dixon_memory_probe() {
    let n: usize = std::env::var("N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(48);
    let mode = std::env::var("MODE").unwrap_or_else(|_| "dixon".to_string());
    let arena = Arena::new(64);
    let big = &arena.base_big;
    let mut seed = 0x1234_5678u64;
    let a = random_matrix(n, &mut seed);
    let k = if n >= 64 { 1 } else { 1 };
    let b = DenseMatrix::from_i64(
        n,
        k,
        &(0..n).map(|i| (i as i64 % 7) - 3).collect::<Vec<_>>(),
    );
    let t = Instant::now();
    match mode.as_str() {
        "dixon" => {
            let (x, den) = solve_dixon(&a, &b, big).expect("dixon solve");
            assert!(certify_solution(&a, &b, &x, den, big));
            println!(
                "dixon n={n} k={k}: {:.2} ms, den digits {}",
                t.elapsed().as_secs_f64() * 1e3,
                den.to_string_value(big).len()
            );
        }
        "multi" => {
            let (x, den) = solve_multi_mod(&a, &b, big).expect("multi-mod solve");
            assert!(certify_solution(&a, &b, &x, den, big));
            println!(
                "multi n={n} k={k}: {:.2} ms",
                t.elapsed().as_secs_f64() * 1e3
            );
        }
        _ => {
            let d = det_modular(&a, big);
            println!(
                "det n={n}: {:.2} ms, det digits {}",
                t.elapsed().as_secs_f64() * 1e3,
                d.to_string_value(big).len()
            );
        }
    }
}
