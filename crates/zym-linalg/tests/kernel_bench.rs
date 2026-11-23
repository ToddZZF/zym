//! Temporary: compare u128-`%` vs division-free Nmod in modular kernels.
use std::collections::BTreeSet;
use std::time::Instant;
use zym_core::Nmod;
use zym_linalg::{compile_sparse_lu, SparseSolveScratch};

fn old_gj(aug: &mut [u32], n: usize, width: usize, piv_cols: usize, p: u64) -> Option<()> {
    let mul = |a: u32, b: u32| ((a as u64 * b as u64) % p) as u32;
    for col in 0..piv_cols {
        let piv = (col..n).find(|&r| aug[r * width + col] != 0)?;
        if piv != col {
            for c in 0..width {
                aug.swap(piv * width + c, col * width + c);
            }
        }
        let inv = zym_core::primes::pow_mod_u64(aug[col * width + col] as u64, p - 2, p) as u32;
        for c in col..width {
            aug[col * width + c] = mul(aug[col * width + c], inv);
        }
        for r in 0..n {
            if r == col {
                continue;
            }
            let f = aug[r * width + col];
            if f == 0 {
                continue;
            }
            for c in col..width {
                let sub = mul(f, aug[col * width + c]);
                let cur = aug[r * width + c];
                aug[r * width + c] = if cur >= sub {
                    cur - sub
                } else {
                    cur + p as u32 - sub
                };
            }
        }
    }
    Some(())
}

fn new_gj(aug: &mut [u32], n: usize, width: usize, piv_cols: usize, p: u64) -> Option<()> {
    let m = Nmod::new(p);
    for col in 0..piv_cols {
        let piv = (col..n).find(|&r| aug[r * width + col] != 0)?;
        if piv != col {
            for c in 0..width {
                aug.swap(piv * width + c, col * width + c);
            }
        }
        let inv = m.pow(aug[col * width + col] as u64, p - 2);
        for c in col..width {
            aug[col * width + c] = m.mul(aug[col * width + c] as u64, inv) as u32;
        }
        for r in 0..n {
            if r == col {
                continue;
            }
            let f = aug[r * width + col] as u64;
            if f == 0 {
                continue;
            }
            for c in col..width {
                let sub = m.mul(f, aug[col * width + c] as u64);
                aug[r * width + c] = m.sub(aug[r * width + c] as u64, sub) as u32;
            }
        }
    }
    Some(())
}

#[test]
#[ignore = "measurement harness; run with --ignored --nocapture"]
fn gauss_jordan_old_vs_new() {
    let p = 998_244_353u64;
    for (n, k) in [(32usize, 1usize), (32, 16), (128, 4), (256, 1)] {
        let width = n + k;
        let mut rng = 0x1234_5678u64;
        let mut base = vec![0u32; n * width];
        for v in base.iter_mut() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            *v = ((rng >> 33) as u32) % p as u32;
        }
        for i in 0..n {
            for j in 0..n {
                if j != i {
                    base[i * width + j] = 0;
                }
            }
            base[i * width + i] = 1;
        }
        let reps = if n >= 256 {
            5
        } else if n >= 128 {
            10
        } else {
            50
        };
        let mut old_out = base.clone();
        let t = Instant::now();
        for _ in 0..reps {
            old_out = base.clone();
            old_gj(&mut old_out, n, width, n, p).unwrap();
        }
        let old_ms = t.elapsed().as_secs_f64() * 1e3 / reps as f64;
        let mut new_out = base.clone();
        let t = Instant::now();
        for _ in 0..reps {
            new_out = base.clone();
            new_gj(&mut new_out, n, width, n, p).unwrap();
        }
        let new_ms = t.elapsed().as_secs_f64() * 1e3 / reps as f64;
        assert_eq!(old_out, new_out);
        println!(
            "gj n={n} k={k}: % {old_ms:.3} ms -> nmod {new_ms:.3} ms ({:.2}x)",
            old_ms / new_ms
        );
    }
}

fn old_plan_solve(
    plan: &zym_linalg::SparseLuPlan,
    entries: impl Fn(usize, usize) -> u64,
    rhs_orig: &[u64],
    p: u64,
) -> Option<(Vec<u64>, u64)> {
    let mul = |a: u64, b: u64| ((a as u128 * b as u128) % p as u128) as u64;
    let sub = |a: u64, b: u64| if a >= b { a - b } else { a + p - b };
    let n = plan.n;
    let mut vals = vec![0u64; plan.n_slots];
    for &(r, c, slot) in &plan.input_map {
        vals[slot] = entries(r, c) % p;
    }
    let mut rhs = vec![0u64; n];
    for k in 0..n {
        rhs[k] = rhs_orig[plan.row_perm[k]] % p;
    }
    let mut det = 1u64;
    for (gi, group) in plan.pivot_ops.iter().enumerate() {
        let piv = vals[plan.pivot_slots[gi]];
        if piv == 0 {
            return None;
        }
        det = mul(det, piv);
        let inv = zym_core::primes::pow_mod_u64(piv, p - 2, p);
        for op in &plan.ops[group.clone()] {
            let factor = mul(vals[op.factor_slot], inv);
            vals[op.factor_slot] = factor;
            for (s, d) in op.src_row_slots.clone().zip(op.dst_row_slots.clone()) {
                vals[plan.dst_slots[d]] = sub(
                    vals[plan.dst_slots[d]],
                    mul(factor, vals[plan.src_slots[s]]),
                );
            }
            rhs[op.dst_row] = sub(rhs[op.dst_row], mul(factor, rhs[op.pivot_row]));
        }
    }
    if plan.odd_permutation {
        det = p - det;
    }
    let mut xp = vec![0u64; n];
    for i in (0..n).rev() {
        let mut acc = rhs[i];
        for &(c, slot) in &plan.u_rows[i] {
            acc = sub(acc, mul(vals[slot], xp[c]));
        }
        xp[i] = mul(
            acc,
            zym_core::primes::pow_mod_u64(vals[plan.pivot_slots[i]], p - 2, p),
        );
    }
    let mut x = vec![0u64; n];
    for (k, &c) in plan.col_perm.iter().enumerate() {
        x[c] = xp[k];
    }
    Some((x, det))
}

#[test]
#[ignore = "measurement harness; run with --ignored --nocapture"]
fn sparse_solve_old_vs_new() {
    let p = 998_244_353u64;
    for n in [8usize, 32, 64] {
        let pattern: Vec<BTreeSet<usize>> = (0..n)
            .map(|r| {
                let mut s = BTreeSet::new();
                s.insert(r);
                if r + 1 < n {
                    s.insert(r + 1);
                }
                if r > 0 {
                    s.insert(r - 1);
                }
                s
            })
            .collect();
        let plan = compile_sparse_lu(
            &pattern,
            &(0..n).collect::<Vec<_>>(),
            &(0..n).collect::<Vec<_>>(),
        )
        .unwrap();
        let mut vals = vec![0u64; n * n];
        let mut rng = 0xdead_beefu64;
        for r in 0..n {
            for &c in &pattern[r] {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                vals[r * n + c] = ((rng >> 33) as u64) % p;
            }
            vals[r * n + r] = p - 1;
        }
        let mut rhs = vec![0u64; n];
        rhs[0] = 1;
        let reps = if n >= 64 { 200 } else { 1000 };
        let mut scratch = SparseSolveScratch::new(n);
        let t = Instant::now();
        for _ in 0..reps {
            scratch = SparseSolveScratch::new(n);
            old_plan_solve(&plan, |r, c| vals[r * n + c], &rhs, p).unwrap();
        }
        let old_us = t.elapsed().as_secs_f64() * 1e6 / reps as f64;
        let t = Instant::now();
        for _ in 0..reps {
            plan.solve_mod_into(|r, c| vals[r * n + c], &rhs, p, &mut scratch)
                .unwrap();
        }
        let new_us = t.elapsed().as_secs_f64() * 1e6 / reps as f64;
        let old = old_plan_solve(&plan, |r, c| vals[r * n + c], &rhs, p).unwrap();
        plan.solve_mod_into(|r, c| vals[r * n + c], &rhs, p, &mut scratch)
            .unwrap();
        assert_eq!(old.0, scratch.x);
        assert_eq!(old.1, scratch.det);
        println!(
            "sparse n={n}: % {old_us:.2} us -> nmod {new_us:.2} us ({:.2}x)",
            old_us / new_us
        );
    }
}
