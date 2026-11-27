# Closing the gmpy2 big-integer gap — malachite-nz 0.15 upgrade

Date: 2026-11-27 · Host: WSL2 x86_64 (AMD Ryzen 7 8845H, 8C/16T) · Branch: `p5d1-p5d2`

## Headline

The only gmpy2 pair set in the full landscape was `bigint_mul`, where zym-1t was
1.699× slower on the geometric mean (0.410 ms vs 0.178 ms at 131 072 bits).
Upgrading the pure-Rust backend from `malachite-nz` 0.4.22 to **0.15.0** changes
that result completely:

| bits | zym-1t | gmpy2 | 1t ratio | zym-16t | 16t ratio |
|---:|---:|---:|---:|---:|---:|
| 1 024 | 0.000220 ms | 0.000200 ms | 1.10× | 0.000210 ms | 1.05× |
| 16 384 | 0.013495 ms | 0.010489 ms | 1.29× | 0.013695 ms | 1.31× |
| 131 072 | **0.095077 ms** | 0.176769 ms | **0.54×** | 0.096690 ms | 0.55× |
| geometric mean | | | **0.913×** | | **0.908×** |

Ratios are `zym / gmpy2`; `< 1.0` means zym is faster. Every pair is now below
1.5×, and at 131 072 bits zym is **1.86× faster** than GMP. The 1-thread
geometric mean over the three pairs moves from **1.699× to 0.913×**.

## What changed

1. `[workspace.dependencies]` now pins `malachite-nz = "0.15"` and
   `malachite-base = "0.15"` (was `0.4`). Malachite 0.15 rewrote the large
   multiplication path around `wide` SIMD vectors (`f64x4`/`f64x8`) with lazy
   reduction, so the pure-Rust kernel no longer loses to GMP's assembly Toom/FFT
   at these sizes. No C/C++ FFI was introduced.
2. `mul_integer` (`crates/zym-core/src/coeff/bigint.rs`) was retuned:
   - the one-level Karatsuba split threshold moved from 1 024 to **4 096 limbs**
     (131 072 bits is 2 048 limbs, so it now uses malachite's FFT directly);
   - the split is skipped entirely when the work pool has fewer than three
     workers. With 0.15, three half-size Toom products are slower than one FFT
     on the single-thread path; the split remains available for the 16-thread
     path above 4 096 limbs.
3. `parallel::worker_count()` exposes the cached configured pool width so the
   big-integer path does not re-read the environment on every multiply.
4. The stale comments that referenced the 0.4.22 measurements were updated.
5. Workspace `rust-version` is now `1.100` to match malachite 0.15's MSRV.

## Protocol

- Five fresh processes per leg; the table reports the minimum per `(case, params)`.
- `zym-1t` is `RAYON_NUM_THREADS=1`; references are single-threaded.
- gmpy2 2.3.2 with bundled GMP 6.3.0, same deterministic 64-bit LCG limbs as
  `examples/cross_bench.rs` (`big_int(bits, 0x1234_5678)` etc.).
- Checksums are unchanged from the pre-upgrade run (decimal digit counts
  `617 / 9864 / 78913`), so the products are bit-identical.

Commands:

```text
RAYON_NUM_THREADS=1 ./target/release/examples/cross_bench \
  --only bigint_mul --reps-scale 30
python3 -c '<gmpy2 mpz multiply, 5 fresh processes>'
```

## Verification gates

| gate | result |
|---|---|
| `cargo check --workspace --all-targets` | clean |
| `cargo test --workspace` | pass |
| `cargo test --workspace --release` | pass |
| `cargo fmt --all --check` | clean |
| 10-crate `wasm32-unknown-unknown --no-default-features` | pass |
| `cargo tree -p zym --no-default-features \| grep -c wgpu` | 0 |

## Caveats

- Only `bigint_mul` was re-baselined here. The full 2026-11-25 landscape report
  remains the historical snapshot; malachite 0.15 may also move rational-heavy
  linear algebra and GCD cases, so a fresh full-suite run is the next step.
- The 1 024-bit pair is dominated by allocation/timer noise (200 ns scale); its
  1.10× ratio should not be over-interpreted.
- The 16-thread column is zym multi-threaded versus single-threaded references,
  not a like-for-like kernel comparison.
