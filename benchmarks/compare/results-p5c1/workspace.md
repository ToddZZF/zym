# Workspace gate report

- Generated: 2026-11-24T17:39:06+08:00
- Root: `/home/todd/Code/zym`
- Host: Linux 6.18.58.1-microsoft-standard-WSL2 x86_64 GNU/Linux
- rustc: rustc 1.100.0 (0ef1bc386 2026-11-09)
- cargo: cargo 1.100.0 (3acc79c0c 2026-11-05)
- nproc: 16
- RAYON_NUM_THREADS: unset
- python: 3.14.4
- flint: 0.9.0
- sympy: 1.14.0
- numpy: 2.3.5
- gmpy2: 2.3.2

## cargo test --workspace --release

```text
$ cargo test --workspace --release
```

- Result: **PASS** (exit 0)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-p5c1/logs/cargo-test.log`

```text
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests zym_factor

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests zym_gpu

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests zym_jit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests zym_linalg

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests zym_poly

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests zym_rules

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```

## cargo check --workspace --all-targets

```text
$ cargo check --workspace --all-targets
```

- Result: **PASS** (exit 0)
- Warnings: **0** (cargo 'generated N warnings' sum 0; '^warning:' lines 0)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-p5c1/logs/cargo-check-all-targets.log`

```text
    Checking zym-calculus v0.1.0 (/home/todd/Code/zym/crates/zym-calculus)
    Checking zym-benches v0.1.0 (/home/todd/Code/zym)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.49s
```

## cargo fmt --all --check

```text
$ cargo fmt --all --check
```

- Result: **PASS** (exit 0)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-p5c1/logs/cargo-fmt-check.log`

```text
```

## wasm32 no-default-features check

```text
$ cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus --no-default-features
```

- Result: **PASS** (exit 0)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-p5c1/logs/cargo-check-wasm32.log`

```text
    Checking zym-calculus v0.1.0 (/home/todd/Code/zym/crates/zym-calculus)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.20s
```

## cargo bench --bench p0_arena_intern

```text
$ cargo bench --bench p0_arena_intern
```

- Result: **PASS** (exit 0; zero-allocation assertions did not panic)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-p5c1/logs/cargo-bench-p0-arena-intern.log`
- Note: the bench panics if the zero-allocation assertions fail.

```text
   Compiling zym-benches v0.1.0 (/home/todd/Code/zym)
    Finished `bench` profile [optimized] target(s) in 7.25s
     Running benches/p0_arena_intern.rs (target/release/build/zym-benches/d8a50f9c94130d36/out/p0_arena_intern-d8a50f9c94130d36)
Gnuplot not found, using plotters backend
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 22.2s, or reduce sample count to 20.
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Collecting 100 samples in estimated 22.206 s (100 iterations)
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Analyzing
p0_arena_intern/add_cache_hit_1m_zero_alloc
                        time:   [218.44 ms 218.87 ms 219.34 ms]
                        change: [+0.0298% +0.2631% +0.5120%] (p = 0.03 < 0.05)
                        Change within noise threshold.
Found 7 outliers among 100 measurements (7.00%)
  5 (5.00%) high mild
  2 (2.00%) high severe
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 22.1s, or reduce sample count to 20.
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Collecting 100 samples in estimated 22.100 s (100 iterations)
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Analyzing
p0_arena_intern/mul_cache_hit_1m_zero_alloc
                        time:   [232.33 ms 232.76 ms 233.24 ms]
                        change: [+4.9230% +5.1215% +5.3664%] (p = 0.00 < 0.05)
                        Performance has regressed.
Found 12 outliers among 100 measurements (12.00%)
  7 (7.00%) high mild
  5 (5.00%) high severe
Benchmarking p0_arena_intern/add_like_terms_1m
Benchmarking p0_arena_intern/add_like_terms_1m: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 57.2s, or reduce sample count to 10.
Benchmarking p0_arena_intern/add_like_terms_1m: Collecting 100 samples in estimated 57.183 s (100 iterations)
Benchmarking p0_arena_intern/add_like_terms_1m: Analyzing
p0_arena_intern/add_like_terms_1m
                        time:   [571.69 ms 572.54 ms 573.50 ms]
                        change: [+16.095% +16.323% +16.512%] (p = 0.00 < 0.05)
                        Performance has regressed.
Found 7 outliers among 100 measurements (7.00%)
  6 (6.00%) high mild
  1 (1.00%) high severe

```

## Kernel integrity

```text
$ find crates -type f \( -name "*.rs" -o -name "*.wgsl" \) | sort | xargs sha256sum
$ diff -u results-p5ab/kernel-hashes-before.txt <current hashes>
```

- Manifest: `/home/todd/Code/zym/benchmarks/compare/results-p5c1/kernel-hashes-before.txt`
- Current hashes: `/home/todd/Code/zym/benchmarks/compare/results-p5c1/logs/kernel-hashes-current.txt`
- Result: **PASS**

```text
KERNEL_EDITS: none
```

## Overall

**PASS** — every gate succeeded.

