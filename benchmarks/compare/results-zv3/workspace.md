# Workspace gate report

- Generated: 2026-11-23T18:06:50+08:00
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
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv3/logs/cargo-test.log`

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
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv3/logs/cargo-check-all-targets.log`

```text
    Checking zym-factor v0.1.0 (/home/todd/Code/zym/crates/zym-factor)
    Checking zym-linalg v0.1.0 (/home/todd/Code/zym/crates/zym-linalg)
    Checking zym-jit v0.1.0 (/home/todd/Code/zym/crates/zym-jit)
    Checking zym-rules v0.1.0 (/home/todd/Code/zym/crates/zym-rules)
    Checking zym-benches v0.1.0 (/home/todd/Code/zym)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.67s
```

## cargo fmt --all --check

```text
$ cargo fmt --all --check
```

- Result: **PASS** (exit 0)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv3/logs/cargo-fmt-check.log`

```text
```

## wasm32 no-default-features check

```text
$ cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules --no-default-features
```

- Result: **PASS** (exit 0)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv3/logs/cargo-check-wasm32.log`

```text
    Checking zym-factor v0.1.0 (/home/todd/Code/zym/crates/zym-factor)
    Checking zym-rules v0.1.0 (/home/todd/Code/zym/crates/zym-rules)
    Checking zym-linalg v0.1.0 (/home/todd/Code/zym/crates/zym-linalg)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.67s
```

## cargo bench --bench p0_arena_intern

```text
$ cargo bench --bench p0_arena_intern
```

- Result: **PASS** (exit 0; zero-allocation assertions did not panic)
- Log: `/home/todd/Code/zym/benchmarks/compare/results-zv3/logs/cargo-bench-p0-arena-intern.log`
- Note: the bench panics if the zero-allocation assertions fail.

```text
   Compiling zym-benches v0.1.0 (/home/todd/Code/zym)
    Finished `bench` profile [optimized] target(s) in 6.85s
     Running benches/p0_arena_intern.rs (target/release/build/zym-benches/d0534513638c713c/out/p0_arena_intern-d0534513638c713c)
Gnuplot not found, using plotters backend
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 21.6s, or reduce sample count to 20.
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Collecting 100 samples in estimated 21.566 s (100 iterations)
Benchmarking p0_arena_intern/add_cache_hit_1m_zero_alloc: Analyzing
p0_arena_intern/add_cache_hit_1m_zero_alloc
                        time:   [213.93 ms 214.53 ms 215.22 ms]
                        change: [-4.4979% -3.8302% -3.1756%] (p = 0.00 < 0.05)
                        Performance has improved.
Found 13 outliers among 100 measurements (13.00%)
  3 (3.00%) high mild
  10 (10.00%) high severe
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 22.6s, or reduce sample count to 20.
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Collecting 100 samples in estimated 22.640 s (100 iterations)
Benchmarking p0_arena_intern/mul_cache_hit_1m_zero_alloc: Analyzing
p0_arena_intern/mul_cache_hit_1m_zero_alloc
                        time:   [224.39 ms 224.56 ms 224.76 ms]
                        change: [-2.9488% -2.6830% -2.4537%] (p = 0.00 < 0.05)
                        Performance has improved.
Found 13 outliers among 100 measurements (13.00%)
  5 (5.00%) low mild
  4 (4.00%) high mild
  4 (4.00%) high severe
Benchmarking p0_arena_intern/add_like_terms_1m
Benchmarking p0_arena_intern/add_like_terms_1m: Warming up for 3.0000 s

Warning: Unable to complete 100 samples in 5.0s. You may wish to increase target time to 55.9s, or reduce sample count to 10.
Benchmarking p0_arena_intern/add_like_terms_1m: Collecting 100 samples in estimated 55.911 s (100 iterations)
Benchmarking p0_arena_intern/add_like_terms_1m: Analyzing
p0_arena_intern/add_like_terms_1m
                        time:   [556.17 ms 556.65 ms 557.16 ms]
                        change: [-6.0928% -5.8726% -5.6681%] (p = 0.00 < 0.05)
                        Performance has improved.
Found 5 outliers among 100 measurements (5.00%)
  4 (4.00%) high mild
  1 (1.00%) high severe

```

## Kernel integrity

```text
$ find crates -type f \( -name "*.rs" -o -name "*.wgsl" \) | sort | xargs sha256sum
$ diff -u results-p5ab/kernel-hashes-before.txt <current hashes>
```

- Manifest: `/home/todd/Code/zym/benchmarks/compare/results-zv3/kernel-hashes-before.txt`
- Current hashes: `/home/todd/Code/zym/benchmarks/compare/results-zv3/logs/kernel-hashes-current.txt`
- Result: **PASS**

```text
KERNEL_EDITS: none
```

## Overall

**PASS** — every gate succeeded.

