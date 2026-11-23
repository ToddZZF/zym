# Workspace gate report

- Generated: 2026-11-23T13:07:51+08:00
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
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv2/logs/cargo-test.log`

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
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv2/logs/cargo-check-all-targets.log`

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.08s
```

## cargo fmt --all --check

```text
$ cargo fmt --all --check
```

- Result: **PASS** (exit 0)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv2/logs/cargo-fmt-check.log`

```text
```

## wasm32 no-default-features check

```text
$ cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-jit -p zym-rules --no-default-features
```

- Result: **PASS** (exit 0)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv2/logs/cargo-check-wasm32.log`

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.05s
```

## cargo bench --bench p0_arena_intern

```text
$ cargo bench --bench p0_arena_intern
```

- Result: **PASS** (exit 0; zero-allocation assertions did not panic)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv2/logs/cargo-bench-p0-arena-intern.log`
- Note: the bench panics if the zero-allocation assertions fail.

```text
    Finished `bench` profile [optimized] target(s) in 0.07s
     Running benches/p0_arena_intern.rs (target/release/build/zym-benches/d07abe7b8b2c361d/out/p0_arena_intern-d07abe7b8b2c361d)
Gnuplot not found, using plotters backend
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 20.7s, or reduce sample count to 20.
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Collecting 100 samples in estimated 20.732 s (100 iterations)
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Analyzing
p0_arena_intern/add_cache_hit_1m_zero_alloc
                        time:   [208.67 ms 209.00 ms 209.38 ms]
                        change: [-5.7987% -5.5845% -5.3765%] (p = 0.00 < 0.05)
                        Performance has improved.
Found 9 outliers among 100 measurements (9.00%)
  1 (1.00%) high mild
  8 (8.00%) high severe
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 22.3s, or reduce sample count to 20.
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Collecting 100 samples in estimated 22.329 s (100 iterations)
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Analyzing
p0_arena_intern/mul_cache_hit_1m_zero_alloc
                        time:   [225.76 ms 226.21 ms 226.69 ms]
                        change: [-7.4718% -7.2583% -7.0371%] (p = 0.00 < 0.05)
                        Performance has improved.
Found 10 outliers among 100 measurements (10.00%)
  8 (8.00%) high mild
  2 (2.00%) high severe
Benchmarking p0_arena_intern/add_like_terms_1m
Benchmarking p0_arena_intern/add_like_terms_1m: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 57.6s, or reduce sample count to 10.
Benchmarking p0_arena_intern/add_like_terms_1m: Collecting 100 samples in estimated 57.621 s (100 iterations)
Benchmarking p0_arena_intern/add_like_terms_1m: Analyzing
p0_arena_intern/add_like_terms_1m
                        time:   [580.58 ms 581.72 ms 582.89 ms]
                        change: [-0.0988% +0.1443% +0.3948%] (p = 0.23 > 0.05)
                        No change in performance detected.
Found 1 outliers among 100 measurements (1.00%)
  1 (1.00%) high mild

```

## Kernel integrity

```text
$ find crates -type f \( -name "*.rs" -o -name "*.wgsl" \) | sort | xargs sha256sum
$ diff -u results-p5ab/kernel-hashes-before.txt <current hashes>
```

- Manifest: `/home/todd/Code/zym/benchmarks/compare/results-zv2/kernel-hashes-before.txt`
- Current hashes: `/home/todd/Code/zym/benchmarks/compare/results-zv2/logs/kernel-hashes-current.txt`
- Result: **PASS**

```text
KERNEL_EDITS: none
```

## Overall

**PASS** — every gate succeeded.

