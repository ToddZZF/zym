//! Phase 3 benchmark: Brown vs Zippel on 3-variable sparse/dense GCDs, plus
//! 32x32 exact determinant (multi-modular) and Dixon solve timings.
//!
//! A small hand-rolled harness is used (matching the earlier phases) so the
//! iteration counts can be tailored and the suite stays fast.

use std::time::Instant;

use zym_core::{Arena, Coeff8};
use zym_factor::{gcd_brown, gcd_zippel};
use zym_linalg::{
    det, det_modular, det_modular_30, det_modular_59, solve_dixon, solve_multi_mod, DenseMatrix,
};
use zym_poly::ctx::{MPolyCtx, Ordering};
use zym_poly::mpoly::MPoly;
use zym_poly::mul::mul_johnson;

fn poly(ctx: &MPolyCtx, arena: &Arena, terms: &[(&[u64], i64)]) -> MPoly {
    let mut p = MPoly::new(ctx.clone());
    for (exp, c) in terms {
        p.push_term(&ctx.pack(exp), Coeff8::from_small_int_const(*c));
    }
    p.normalize(arena);
    p
}

fn sparse_case(arena: &Arena) -> (MPoly, MPoly) {
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let g = poly(
        &ctx,
        arena,
        &[
            (&[1, 0, 0], 1_000_003),
            (&[0, 1, 0], -999_983),
            (&[0, 0, 0], 7),
        ],
    );
    let p = poly(
        &ctx,
        arena,
        &[(&[0, 2, 0], 5), (&[0, 0, 1], -11), (&[0, 0, 0], 3)],
    );
    let q = poly(
        &ctx,
        arena,
        &[(&[1, 1, 0], 13), (&[0, 1, 1], -17), (&[0, 0, 0], 2)],
    );
    let pg = mul_johnson(&p, &g, arena);
    let qg = mul_johnson(&q, &g, arena);
    (pg, qg)
}

fn dense_case(arena: &Arena) -> (MPoly, MPoly) {
    let ctx = MPolyCtx::new(3, Ordering::DegRevLex);
    let g = poly(
        &ctx,
        arena,
        &[
            (&[2, 0, 0], 1_000_003),
            (&[0, 2, 0], -999_983),
            (&[0, 0, 2], 997_991),
            (&[1, 1, 0], 991),
            (&[1, 0, 1], -977),
            (&[0, 1, 1], 953),
            (&[1, 0, 0], 941),
            (&[0, 1, 0], -937),
            (&[0, 0, 1], 929),
            (&[0, 0, 0], -919),
        ],
    );
    let p = poly(
        &ctx,
        arena,
        &[
            (&[1, 0, 0], 3),
            (&[0, 1, 0], 5),
            (&[0, 0, 1], 7),
            (&[0, 0, 0], 11),
        ],
    );
    let q = poly(
        &ctx,
        arena,
        &[
            (&[1, 0, 0], -13),
            (&[0, 1, 0], 17),
            (&[0, 0, 1], 19),
            (&[0, 0, 0], -23),
        ],
    );
    let pg = mul_johnson(&p, &g, arena);
    let qg = mul_johnson(&q, &g, arena);
    (pg, qg)
}

fn time_avg(label: &str, iters: u32, mut f: impl FnMut()) {
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed = start.elapsed();
    println!(
        "{label:<34} {:>10.3} ms/iter  ({iters} iters)",
        elapsed.as_secs_f64() * 1000.0 / iters as f64
    );
}

fn main() {
    let arena = Arena::new(256);
    let big = &arena.base_big;

    let (sparse_pg, sparse_qg) = sparse_case(&arena);
    let (dense_pg, dense_qg) = dense_case(&arena);

    println!("== 3-variable modular GCD (Brown vs Zippel) ==");
    time_avg("Brown  sparse", 50, || {
        std::hint::black_box(gcd_brown(
            std::hint::black_box(&sparse_pg),
            std::hint::black_box(&sparse_qg),
            &arena,
        ));
    });
    time_avg("Zippel sparse", 50, || {
        std::hint::black_box(gcd_zippel(
            std::hint::black_box(&sparse_pg),
            std::hint::black_box(&sparse_qg),
            &arena,
        ));
    });
    time_avg("Brown  dense", 20, || {
        std::hint::black_box(gcd_brown(
            std::hint::black_box(&dense_pg),
            std::hint::black_box(&dense_qg),
            &arena,
        ));
    });
    time_avg("Zippel dense", 20, || {
        std::hint::black_box(gcd_zippel(
            std::hint::black_box(&dense_pg),
            std::hint::black_box(&dense_qg),
            &arena,
        ));
    });

    println!("== exact linear algebra: 59-bit scalar vs 30-bit batched ==");
    // Warm the deterministic 59-bit prime cache so the first timing does not
    // include one-time Miller-Rabin generation.
    let _ = zym_core::primes::primes_59bit_cached();
    for n in [32usize, 64] {
        let a = nonsingular(n, 0xDEAD_BEEF ^ n as u64, big);
        let iters = if n >= 64 { 2 } else { 5 };
        time_avg(&format!("det_modular_59 {n}x{n}"), iters, || {
            std::hint::black_box(det_modular_59(std::hint::black_box(&a), big));
        });
        time_avg(&format!("det_modular_30 {n}x{n}"), iters, || {
            std::hint::black_box(det_modular_30(std::hint::black_box(&a), big));
        });
        time_avg(&format!("det_modular {n}x{n}"), iters, || {
            std::hint::black_box(det_modular(std::hint::black_box(&a), big));
        });
        let rhs_vals: Vec<i64> = (0..n).map(|i| (i as i64 % 7) - 3).collect();
        let b = DenseMatrix::from_i64(n, 1, &rhs_vals);
        time_avg(
            &format!("solve_multi_mod {n}x{n}"),
            if n >= 64 { 1 } else { 3 },
            || {
                std::hint::black_box(solve_multi_mod(
                    std::hint::black_box(&a),
                    std::hint::black_box(&b),
                    big,
                ));
            },
        );
        time_avg(&format!("solve_dixon {n}x{n}"), iters, || {
            std::hint::black_box(solve_dixon(
                std::hint::black_box(&a),
                std::hint::black_box(&b),
                big,
            ));
        });
    }

    println!("== 59-bit scalar vs 30-bit SIMD/GPU crossover ==");
    for n in [128usize, 256] {
        let a = nonsingular(n, 0xDEAD_BEEF ^ n as u64, big);
        time_avg(&format!("det_modular_59 {n}x{n}"), 1, || {
            std::hint::black_box(det_modular_59(std::hint::black_box(&a), big));
        });
        time_avg(&format!("det_modular_30 {n}x{n}"), 1, || {
            std::hint::black_box(det_modular_30(std::hint::black_box(&a), big));
        });
    }

    println!("== 32x32 rref / inv ==");
    let n = 32usize;
    let a = nonsingular(n, 0xDEAD_BEEF, big);
    time_avg("inv 32x32", 3, || {
        std::hint::black_box(a.inv(big));
    });
    // Rank 31 forces the modular rref path with a non-trivial certificate
    // (a full-rank 32x32 hits the identity short-circuit).
    let mut rank31 = a.clone();
    for c in 0..n {
        let v = rank31.get(0, c).add(rank31.get(1, c), big);
        rank31.set(31, c, v);
    }
    time_avg("rref 32x32 rank31", 3, || {
        std::hint::black_box(rank31.rref(big));
    });
    time_avg("rank 32x32 rank31", 3, || {
        std::hint::black_box(rank31.rank(big));
    });
    time_avg("det dispatch 32x32", 3, || {
        std::hint::black_box(det(std::hint::black_box(&a), big));
    });
}

/// Deterministic, diagonally dominant (hence nonsingular) integer matrix.
fn nonsingular(n: usize, seed: u64, big: &zym_core::BigArena) -> DenseMatrix {
    let mut seed = seed;
    let mut vals = Vec::with_capacity(n * n);
    for _ in 0..n * n {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        vals.push((((seed >> 33) % 19) as i64) - 9);
    }
    let mut a = DenseMatrix::from_i64(n, n, &vals);
    for i in 0..n {
        let cur = a.get(i, i).to_i64(big).unwrap_or(0);
        a.set(i, i, Coeff8::from_small_int_const(cur + 100));
    }
    a
}
