//! Batched modular matrix multiplication and resident Gaussian elimination.
//!
//! Layouts are `[prime][row][col]` with normal residues. The CPU emulation
//! performs delayed u64 accumulation (one reduction per output element) and
//! full in-place elimination. The GPU path encodes all tiles/pivot steps into
//! one command encoder and performs a single readback at the end.

use std::sync::Arc;

use zym_core::coeff::fp30::{fourier_reduction, FourierPrime};
use zym_poly::fft::ntt30::mul_mod;
use zym_poly::fft::primes::NttPrime30;

use crate::context::GpuContext;
use crate::{GpuError, LuResult};

#[inline]
fn mont_mul(a: u32, b: u32, fp: &FourierPrime) -> u32 {
    fourier_reduction(a, b, fp)
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MatParams {
    num_primes: u32,
    prime_index: u32,
    m: u32,
    k: u32,
    n: u32,
    p: u32,
    r2: u32,
    rpow: u32,
    rnpow: u32,
    c: u32,
    npow: u32,
    r: u32,
    pivot: u32,
    target_row: u32,
    pad0: u32,
    pad1: u32,
}

fn mat_params(
    prime: &NttPrime30,
    prime_index: usize,
    num_primes: usize,
    m: usize,
    k: usize,
    n: usize,
    pivot: usize,
    target: usize,
) -> MatParams {
    let fp = prime.fp;
    MatParams {
        num_primes: num_primes as u32,
        prime_index: prime_index as u32,
        m: m as u32,
        k: k as u32,
        n: n as u32,
        p: prime.p,
        r2: mul_mod(fp.r, fp.r, prime.p),
        rpow: fp.rpow,
        rnpow: fp.rnpow,
        c: fp.c,
        npow: fp.npow,
        r: fp.r,
        pivot: pivot as u32,
        target_row: target as u32,
        pad0: 0,
        pad1: 0,
    }
}

/// Batched `(num_primes, m, k) x (num_primes, k, n) -> (num_primes, m, n)`.
pub fn batched_matmul(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    a: &[u32],
    b: &[u32],
    m: usize,
    k: usize,
    n: usize,
) -> Result<Vec<u32>, GpuError> {
    let np = primes.len();
    if a.len() != np * m * k || b.len() != np * k * n {
        return Err(GpuError::LengthMismatch {
            expected: np * m * k + np * k * n,
            got: a.len() + b.len(),
        });
    }
    if ctx.is_gpu() {
        if let Ok(out) = gpu_batched_matmul(ctx, primes, a, b, m, k, n) {
            return Ok(out);
        }
    }
    batched_matmul_cpu(primes, a, b, m, k, n)
}

/// Runs only the WGSL GEMM pipeline, without fallback.
pub fn batched_matmul_gpu(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    a: &[u32],
    b: &[u32],
    m: usize,
    k: usize,
    n: usize,
) -> Result<Vec<u32>, GpuError> {
    let np = primes.len();
    if a.len() != np * m * k || b.len() != np * k * n {
        return Err(GpuError::LengthMismatch {
            expected: np * m * k + np * k * n,
            got: a.len() + b.len(),
        });
    }
    gpu_batched_matmul(ctx, primes, a, b, m, k, n)
}

pub fn batched_matmul_cpu(
    primes: &[NttPrime30],
    a: &[u32],
    b: &[u32],
    m: usize,
    k: usize,
    n: usize,
) -> Result<Vec<u32>, GpuError> {
    let np = primes.len();
    let mut out = vec![0u32; np * m * n];
    for (pi, prime) in primes.iter().enumerate() {
        let p = prime.p;
        let fp = &prime.fp;
        let a_base = pi * m * k;
        let b_base = pi * k * n;
        let c_base = pi * m * n;
        let a_mont: Vec<u32> = a[a_base..a_base + m * k]
            .iter()
            .map(|&x| mul_mod(x % p, fp.r, p))
            .collect();
        let b_mont: Vec<u32> = b[b_base..b_base + k * n]
            .iter()
            .map(|&x| mul_mod(x % p, fp.r, p))
            .collect();
        for i in 0..m {
            for j in 0..n {
                let mut acc: u64 = 0;
                for t in 0..k {
                    acc += mont_mul(a_mont[i * k + t], b_mont[t * n + j], fp) as u64;
                }
                out[c_base + i * n + j] = fourier_reduction((acc % p as u64) as u32, 1, fp);
            }
        }
    }
    Ok(out)
}

/// In-place batched Gaussian elimination with partial pivoting. All pivot steps
/// happen in one call, mirroring one command encoder on the GPU.
pub fn batched_lu(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    matrix: &[u32],
    n: usize,
) -> Result<LuResult, GpuError> {
    let np = primes.len();
    if matrix.len() != np * n * n {
        return Err(GpuError::LengthMismatch {
            expected: np * n * n,
            got: matrix.len(),
        });
    }
    if ctx.is_gpu() {
        match gpu_batched_lu(ctx, primes, matrix, n) {
            Ok(out) => return Ok(out),
            // A singular pivot is a mathematical result, not a backend
            // failure: report it instead of silently retrying on the CPU.
            Err(err @ GpuError::SingularMatrix { .. }) => return Err(err),
            Err(_) => {}
        }
    }
    batched_lu_cpu(primes, matrix, n)
}

/// Runs only the WGSL resident-LU pipeline, without fallback.
pub fn batched_lu_gpu(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    matrix: &[u32],
    n: usize,
) -> Result<LuResult, GpuError> {
    let np = primes.len();
    if matrix.len() != np * n * n {
        return Err(GpuError::LengthMismatch {
            expected: np * n * n,
            got: matrix.len(),
        });
    }
    gpu_batched_lu(ctx, primes, matrix, n)
}

pub fn batched_lu_cpu(
    primes: &[NttPrime30],
    matrix: &[u32],
    n: usize,
) -> Result<LuResult, GpuError> {
    let np = primes.len();
    // Measured crossover (see tests/mod_kernel_bench.rs):
    //   n=64:  scalar 0.89 ms  vs SIMD 1.38 ms
    //   n=128: scalar 6.92 ms  vs SIMD 2.67 ms  (2.6x)
    //   n=256: scalar 53.3 ms  vs SIMD 14.5 ms  (3.7x)
    // Small matrices pay for the Montgomery conversion and vector setup, so
    // they stay on the branchless u128 `%` kernel.
    const SIMD_LU_MIN_DIM: usize = 48;
    if n >= SIMD_LU_MIN_DIM {
        return crate::simd_lu::batched_lu_cpu_simd(primes, matrix, n);
    }
    let results: Vec<Result<(Vec<usize>, u32, Vec<u32>), GpuError>> = (0..np)
        .map(|pi| lu_one_prime(pi, &primes[pi], matrix, n))
        .collect();

    let mut pivots = Vec::with_capacity(np);
    let mut determinants = Vec::with_capacity(np);
    let mut reduced = Vec::with_capacity(np * n * n);
    for r in results {
        let (piv, det, data) = r?;
        pivots.push(piv);
        determinants.push(det);
        reduced.extend_from_slice(&data);
    }
    Ok(LuResult {
        pivots,
        determinants,
        reduced,
    })
}

/// One prime's in-place Gaussian elimination (normal residues, partial
/// pivoting). Returns `(pivot_rows, determinant, reduced matrix)`.
fn lu_one_prime(
    pi: usize,
    prime: &NttPrime30,
    matrix: &[u32],
    n: usize,
) -> Result<(Vec<usize>, u32, Vec<u32>), GpuError> {
    let p = prime.p;
    let mul = |a: u32, b: u32| -> u32 { ((a as u64 * b as u64) % p as u64) as u32 };
    let mut data = matrix[pi * n * n..(pi + 1) * n * n].to_vec();
    let mut pivots = Vec::with_capacity(n);
    let mut sign = 1u32;
    let mut det = 1u32;
    for col in 0..n {
        let Some(pivot_row) = (col..n).find(|&r| data[r * n + col] != 0) else {
            return Err(GpuError::SingularMatrix {
                prime: pi,
                column: col,
            });
        };
        if pivot_row != col {
            for c in 0..n {
                data.swap(pivot_row * n + c, col * n + c);
            }
            sign = if sign == 1 { p - 1 } else { 1 };
        }
        let pivot_val = data[col * n + col];
        det = mul(det, pivot_val);
        let inv = zym_poly::fft::ntt30::inv_mod(pivot_val, p);
        for c in 0..n {
            data[col * n + c] = mul(data[col * n + c], inv);
        }
        for r in (col + 1)..n {
            let factor = data[r * n + col];
            if factor == 0 {
                continue;
            }
            for c in col..n {
                let sub = mul(factor, data[col * n + c]);
                let cur = data[r * n + c];
                data[r * n + c] = if cur >= sub { cur - sub } else { cur + p - sub };
            }
            data[r * n + col] = 0;
        }
        pivots.push(pivot_row);
    }
    Ok((pivots, mul(det, sign), data))
}

struct MatPipelines {
    bgl: wgpu::BindGroupLayout,
    pipelines: Vec<wgpu::ComputePipeline>,
}

fn mat_layout(
    ctx: &GpuContext,
    cache_key: &'static str,
    label: &str,
    entries: &[&str],
) -> Result<Arc<MatPipelines>, GpuError> {
    ctx.cached(cache_key, |device| {
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[
                storage_entry(0, true),
                storage_entry(1, true),
                storage_entry(2, false),
                uniform_entry(3),
                storage_entry(4, false),
                storage_entry(5, false),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(crate::NMOD_GEMM_WGSL.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });
        let pipelines = entries
            .iter()
            .map(|entry| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: entry,
                    compilation_options: Default::default(),
                })
            })
            .collect();
        MatPipelines { bgl, pipelines }
    })
    .ok_or(GpuError::Unavailable)
}

fn storage_entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn gpu_batched_matmul(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    a: &[u32],
    b: &[u32],
    m: usize,
    k: usize,
    n: usize,
) -> Result<Vec<u32>, GpuError> {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    match catch_unwind(AssertUnwindSafe(|| {
        gpu_batched_matmul_inner(ctx, primes, a, b, m, k, n)
    })) {
        Ok(r) => r,
        Err(_) => Err(GpuError::Unavailable),
    }
}

fn gpu_batched_matmul_inner(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    a: &[u32],
    b: &[u32],
    m: usize,
    k: usize,
    n: usize,
) -> Result<Vec<u32>, GpuError> {
    let device = ctx.device().ok_or(GpuError::Unavailable)?;
    let queue = ctx.queue().ok_or(GpuError::Unavailable)?;
    let np = primes.len();
    let bundle = mat_layout(ctx, "zym-gemm-pipelines", "zym-gemm", &["gemm"])?;
    let bgl = &bundle.bgl;
    let pipeline = &bundle.pipelines[0];
    let pool = Arc::clone(&ctx.pool.gpu);
    let storage =
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let a_buf = pool.acquire(device, (np * m * k * 4) as u64, storage);
    let b_buf = pool.acquire(device, (np * k * n * 4) as u64, storage);
    let c_buf = pool.acquire(device, (np * m * n * 4) as u64, storage);
    let dummy = pool.acquire(device, 4, storage);
    let dummy_state = pool.acquire(device, 4, storage);
    let pivots = pool.acquire(device, (np * n * 4) as u64, storage);

    let mut a_mont = vec![0u32; np * m * k];
    let mut b_mont = vec![0u32; np * k * n];
    for (pi, prime) in primes.iter().enumerate() {
        let fp = &prime.fp;
        for i in 0..m * k {
            a_mont[pi * m * k + i] = mul_mod(a[pi * m * k + i] % prime.p, fp.r, prime.p);
        }
        for i in 0..k * n {
            b_mont[pi * k * n + i] = mul_mod(b[pi * k * n + i] % prime.p, fp.r, prime.p);
        }
    }
    queue.write_buffer(a_buf.buffer(), 0, bytemuck::cast_slice(&a_mont));
    queue.write_buffer(b_buf.buffer(), 0, bytemuck::cast_slice(&b_mont));
    queue.write_buffer(c_buf.buffer(), 0, &vec![0u8; np * m * n * 4]);

    let mut uniforms = Vec::with_capacity(np);
    let mut bind_groups = Vec::with_capacity(np);
    for (pi, prime) in primes.iter().enumerate() {
        let params = mat_params(prime, pi, np, m, k, n, 0, 0);
        let ubo = pool.acquire_uniform(device, core::mem::size_of::<MatParams>() as u64);
        queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
        bind_groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("zym-gemm-bind"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: a_buf.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: b_buf.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: c_buf.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: ubo.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: pivots.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: dummy_state.buffer().as_entire_binding(),
                },
            ],
        }));
        uniforms.push(ubo);
    }
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zym-gemm-encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("zym-gemm-pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        for bg in bind_groups.iter() {
            pass.set_bind_group(0, bg, &[]);
            pass.dispatch_workgroups(
                (n as u64).div_ceil(16) as u32,
                (m as u64).div_ceil(16) as u32,
                1,
            );
        }
    }
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("zym-gemm-staging"),
        size: (np * m * n * 4) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(c_buf.buffer(), 0, &staging, 0, (np * m * n * 4) as u64);
    queue.submit(Some(encoder.finish()));
    let mapped = map_staging(device, &staging)?;
    // The WGSL `gemm` entry already applies inv_frep before writing C.
    let out: Vec<u32> = bytemuck::cast_slice(&mapped).to_vec();
    drop(mapped);
    staging.unmap();
    let _ = (uniforms, dummy);
    Ok(out)
}

fn gpu_batched_lu(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    matrix: &[u32],
    n: usize,
) -> Result<LuResult, GpuError> {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    match catch_unwind(AssertUnwindSafe(|| {
        gpu_batched_lu_inner(ctx, primes, matrix, n)
    })) {
        Ok(r) => r,
        Err(_) => Err(GpuError::Unavailable),
    }
}

fn gpu_batched_lu_inner(
    ctx: &GpuContext,
    primes: &[NttPrime30],
    matrix: &[u32],
    n: usize,
) -> Result<LuResult, GpuError> {
    let device = ctx.device().ok_or(GpuError::Unavailable)?;
    let queue = ctx.queue().ok_or(GpuError::Unavailable)?;
    let np = primes.len();
    let bundle = mat_layout(
        ctx,
        "zym-lu-pipelines",
        "zym-lu",
        &["normalize_row", "lu_row_update"],
    )?;
    let bgl = &bundle.bgl;
    let update = &bundle.pipelines[1];
    let normalize = &bundle.pipelines[0];
    let pool = Arc::clone(&ctx.pool.gpu);
    let storage =
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let c_buf = pool.acquire(device, (np * n * n * 4) as u64, storage);
    let dummy = pool.acquire(device, 4, storage);
    // First half: normal pivot values; second half: selected pivot rows.
    let pivots_buf = pool.acquire(device, (2 * np * n * 4) as u64, storage);
    let lu_state_buf = pool.acquire(device, (np * 2 * 4) as u64, storage);
    let mut data = vec![0u32; np * n * n];
    for (pi, prime) in primes.iter().enumerate() {
        let fp = &prime.fp;
        for i in 0..n * n {
            data[pi * n * n + i] = mul_mod(matrix[pi * n * n + i] % prime.p, fp.r, prime.p);
        }
    }
    queue.write_buffer(c_buf.buffer(), 0, bytemuck::cast_slice(&data));
    queue.write_buffer(pivots_buf.buffer(), 0, &vec![0u8; 2 * np * n * 4]);
    queue.write_buffer(lu_state_buf.buffer(), 0, &vec![0u8; np * 2 * 4]);

    let mut uniforms: Vec<crate::GpuPooledBuffer> = Vec::new();
    let mut dispatches: Vec<(bool, wgpu::BindGroup)> = Vec::new();
    let make_bind = |ubo: &crate::GpuPooledBuffer| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("zym-lu-bind"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: dummy.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: dummy.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: c_buf.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: ubo.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: pivots_buf.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: lu_state_buf.buffer().as_entire_binding(),
                },
            ],
        })
    };
    let push = |uniforms: &mut Vec<crate::GpuPooledBuffer>,
                dispatches: &mut Vec<(bool, wgpu::BindGroup)>,
                is_normalize: bool,
                params: MatParams| {
        let ubo = pool.acquire_uniform(device, core::mem::size_of::<MatParams>() as u64);
        queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
        dispatches.push((is_normalize, make_bind(&ubo)));
        uniforms.push(ubo);
    };
    for pivot in 0..n {
        for (pi, prime) in primes.iter().enumerate() {
            push(
                &mut uniforms,
                &mut dispatches,
                true,
                mat_params(prime, pi, np, n, n, n, pivot, 0),
            );
        }
        for target in (pivot + 1)..n {
            for (pi, prime) in primes.iter().enumerate() {
                push(
                    &mut uniforms,
                    &mut dispatches,
                    false,
                    mat_params(prime, pi, np, n, n, n, pivot, target),
                );
            }
        }
    }
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zym-lu-encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("zym-lu-pass"),
            timestamp_writes: None,
        });
        for (is_normalize, bg) in dispatches.iter() {
            pass.set_pipeline(if *is_normalize { &normalize } else { &update });
            pass.set_bind_group(0, bg, &[]);
            if *is_normalize {
                // Pivot selection must see one consistent workgroup: it scans
                // the column, broadcasts the pivot row and swaps cooperatively.
                pass.dispatch_workgroups(1, 1, 1);
            } else {
                pass.dispatch_workgroups((n as u64).div_ceil(64) as u32, 1, 1);
            }
        }
    }
    let c_bytes = np * n * n * 4;
    let pivots_bytes = 2 * np * n * 4;
    let state_bytes = np * 2 * 4;
    let staging = pool.acquire_staging(device, (c_bytes + pivots_bytes + state_bytes) as u64);
    encoder.copy_buffer_to_buffer(c_buf.buffer(), 0, staging.buffer(), 0, c_bytes as u64);
    encoder.copy_buffer_to_buffer(
        pivots_buf.buffer(),
        0,
        staging.buffer(),
        c_bytes as u64,
        pivots_bytes as u64,
    );
    encoder.copy_buffer_to_buffer(
        lu_state_buf.buffer(),
        0,
        staging.buffer(),
        (c_bytes + pivots_bytes) as u64,
        state_bytes as u64,
    );
    queue.submit(Some(encoder.finish()));
    let mapped = map_staging(device, staging.buffer())?;
    let all: &[u32] = bytemuck::cast_slice(&mapped);
    let mut reduced = all[..np * n * n].to_vec();
    let pivot_vals: Vec<u32> = all[np * n * n..np * n * n + np * n].to_vec();
    let pivot_rows: Vec<u32> = all[np * n * n + np * n..np * n * n + 2 * np * n].to_vec();
    let state: Vec<u32> = all[np * n * n + 2 * np * n..].to_vec();
    drop(mapped);
    staging.buffer().unmap();

    for (pi, _) in primes.iter().enumerate() {
        let singular_col = state[pi * 2 + 1];
        if singular_col != 0 {
            return Err(GpuError::SingularMatrix {
                prime: pi,
                column: (singular_col - 1) as usize,
            });
        }
    }

    for (pi, prime) in primes.iter().enumerate() {
        let fp = &prime.fp;
        for i in 0..n * n {
            reduced[pi * n * n + i] = fourier_reduction(reduced[pi * n * n + i], 1, fp);
        }
    }
    let mut determinants = vec![0u32; np];
    let mut pivots_out = vec![Vec::with_capacity(n); np];
    for (pi, prime) in primes.iter().enumerate() {
        let p = prime.p;
        let mut det = 1u32;
        for col in 0..n {
            det = mul_mod(det, pivot_vals[pi * n + col] % p, p);
            pivots_out[pi].push(pivot_rows[pi * n + col] as usize);
        }
        // `lu_state[2*pi]` is the row-swap parity: an odd permutation flips the
        // determinant's sign.
        if state[pi * 2] & 1 != 0 {
            det = if det == 0 { 0 } else { p - det };
        }
        determinants[pi] = det;
    }
    let _ = (uniforms, dispatches);
    Ok(LuResult {
        pivots: pivots_out,
        determinants,
        reduced,
    })
}

fn map_staging<'a>(
    device: &wgpu::Device,
    staging: &'a wgpu::Buffer,
) -> Result<wgpu::BufferView<'a>, GpuError> {
    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv()
        .map_err(|e| GpuError::Backend(e.to_string()))?
        .map_err(|e| GpuError::Backend(e.to_string()))?;
    Ok(slice.get_mapped_range())
}
