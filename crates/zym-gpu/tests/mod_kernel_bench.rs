//! Measurement harness: u128-`%` vs hybrid scalar vs `wide` SIMD modular LU.
//! Run with `cargo test -p zym-gpu --release --test mod_kernel_bench -- --ignored --nocapture`.
use std::time::Instant;
use zym_gpu::batched_lu_cpu_simd;
use zym_gpu::mat_mod::batched_lu_cpu;
use zym_poly::fft::primes::NTT_PRIMES_30;

fn old_lu(primes: &[zym_poly::fft::primes::NttPrime30], matrix: &[u32], n: usize) -> Vec<u32> {
    let np = primes.len();
    let mut data = matrix.to_vec();
    let mut dets = vec![0u32; np];
    for (pi, prime) in primes.iter().enumerate() {
        let p = prime.p;
        let base = pi * n * n;
        let mul = |a: u32, b: u32| ((a as u64 * b as u64) % p as u64) as u32;
        let mut sign = 1u32;
        let mut det = 1u32;
        for col in 0..n {
            let Some(prow) = (col..n).find(|&r| data[base + r * n + col] != 0) else {
                panic!("singular")
            };
            if prow != col {
                for c in 0..n {
                    data.swap(base + prow * n + c, base + col * n + c);
                }
                sign = if sign == 1 { p - 1 } else { 1 };
            }
            let pv = data[base + col * n + col];
            det = mul(det, pv);
            let inv = zym_poly::fft::ntt30::inv_mod(pv, p);
            for c in 0..n {
                data[base + col * n + c] = mul(data[base + col * n + c], inv);
            }
            for r in (col + 1)..n {
                let f = data[base + r * n + col];
                if f == 0 {
                    continue;
                }
                for c in col..n {
                    let sub = mul(f, data[base + col * n + c]);
                    let cur = data[base + r * n + c];
                    data[base + r * n + c] = if cur >= sub { cur - sub } else { cur + p - sub };
                }
                data[base + r * n + col] = 0;
            }
        }
        dets[pi] = mul(det, sign);
    }
    data
}

#[test]
#[ignore = "measurement harness; run with --ignored --nocapture"]
fn lu_kernel_old_vs_new() {
    let primes = &NTT_PRIMES_30[..6];
    for n in [32usize, 64, 128, 256] {
        let mut rng = 0x1234_5678_9abc_def0u64;
        let mut matrix = vec![0u32; primes.len() * n * n];
        for (pi, p) in primes.iter().enumerate() {
            for i in 0..n * n {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                matrix[pi * n * n + i] = ((rng >> 33) as u32) % p.p;
            }
            // Diagonally dominant so each prime is non-singular.
            for d in 0..n {
                matrix[pi * n * n + d * n + d] = p.p - 1;
            }
        }
        let reps = if n >= 256 {
            3
        } else if n >= 128 {
            5
        } else {
            10
        };
        let t = Instant::now();
        let mut old_out = Vec::new();
        for _ in 0..reps {
            old_out = old_lu(primes, &matrix, n);
        }
        let old_ms = t.elapsed().as_secs_f64() * 1e3 / reps as f64;

        let t = Instant::now();
        let mut hyb = None;
        for _ in 0..reps {
            hyb = Some(batched_lu_cpu(primes, &matrix, n).unwrap());
        }
        let hyb_ms = t.elapsed().as_secs_f64() * 1e3 / reps as f64;

        let t = Instant::now();
        let mut simd = None;
        for _ in 0..reps {
            simd = Some(batched_lu_cpu_simd(primes, &matrix, n).unwrap());
        }
        let simd_ms = t.elapsed().as_secs_f64() * 1e3 / reps as f64;

        let hyb = hyb.unwrap();
        let simd = simd.unwrap();
        assert_eq!(old_out, hyb.reduced, "u128% vs hybrid");
        assert_eq!(hyb.reduced, simd.reduced, "hybrid vs simd reduced");
        assert_eq!(hyb.determinants, simd.determinants, "hybrid vs simd det");
        println!(
            "n={n}: u128-% {old_ms:.2} ms | hybrid {hyb_ms:.2} ms ({:.2}x) | wide-SIMD {simd_ms:.2} ms ({:.2}x)"
            , old_ms / hyb_ms, old_ms / simd_ms
        );
    }
}
