//! Batched NTT and single-encoder convolution.
//!
//! Large transforms use a DIT layout: a global bit-reversal pass, workgroup-
//! fused inner stages in shared memory (segments of up to 2048 points), outer
//! DIT butterfly stages, and inverse scaling. All stages of a transform — and
//! the forward NTTs, pointwise multiply and inverse NTT of a convolution — are
//! recorded into one command encoder and submitted once, with a single mapped
//! readback.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use zym_core::coeff::fp30::{fourier_reduction, FourierPrime};
#[cfg(target_arch = "wasm32")]
use zym_core::serial_par::*;
use zym_poly::fft::ntt30::{
    from_fourier, inv_mod, mul_mod, ntt_forward, ntt_forward_fourier, ntt_inverse,
    ntt_inverse_fourier, pow_mod, to_fourier,
};
use zym_poly::fft::primes::NttPrime30;

use crate::context::GpuContext;
use crate::GpuError;

pub const STOCKHAM_NTT_SRC: &str = concat!(
    include_str!("../shaders/fp30_arith.wgsl"),
    "\n",
    include_str!("../shaders/stockham_ntt.wgsl")
);

const INNER_SEG: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NttDirection {
    Forward,
    Inverse,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct NttParams {
    n: u32,
    batches: u32,
    blocks: u32,
    half: u32,
    p: u32,
    r2: u32,
    rpow: u32,
    rnpow: u32,
    c: u32,
    npow: u32,
    r: u32,
    scale: u32,
    rows: u32,
    cols: u32,
    log_n: u32,
    w_n: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
    pad3: u32,
}

#[inline]
fn mont_mul(a: u32, b: u32, fp: &FourierPrime) -> u32 {
    fourier_reduction(a, b, fp)
}

fn mont_pow(base: u32, mut exp: u64, fp: &FourierPrime) -> u32 {
    let mut acc = fp.r;
    let mut b = base;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mont_mul(acc, b, fp);
        }
        b = mont_mul(b, b, fp);
        exp >>= 1;
    }
    acc
}

/// CPU-emulated batched NTT in the Montgomery/Fourier domain. Delegates to the
/// `zym-poly` stage-for-stage reference for `stockham_ntt.wgsl` and converts
/// the result back to normal residues.
pub fn cpu_ntt_batch(
    prime: &NttPrime30,
    m: usize,
    n: usize,
    direction: NttDirection,
    data: &mut [u32],
) {
    data.par_chunks_mut(n).for_each(|row| match direction {
        NttDirection::Forward => {
            ntt_forward_fourier(row, prime);
            from_fourier(row, prime);
        }
        NttDirection::Inverse => {
            to_fourier(row, prime);
            ntt_inverse_fourier(row, prime);
        }
    });
    let _ = m;
}

/// Runs a batched forward/inverse NTT, preferring the GPU and falling back to
/// the CPU emulation.
pub fn ntt_batch(
    ctx: &GpuContext,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    direction: NttDirection,
    data: &mut [u32],
) -> Result<(), GpuError> {
    validate_ntt(prime, m, n, data.len())?;
    if m == 0 || n == 0 {
        return Ok(());
    }
    if ctx.is_gpu() {
        let attempt = catch_unwind(AssertUnwindSafe(|| {
            gpu_ntt_batch(ctx, prime, m, n, direction, data)
        }));
        if let Ok(Ok(())) = attempt {
            return Ok(());
        }
    }
    cpu_ntt_batch(prime, m, n, direction, data);
    Ok(())
}

/// Runs only the WGSL pipeline, without fallback.
pub fn ntt_batch_gpu(
    ctx: &GpuContext,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    direction: NttDirection,
    data: &mut [u32],
) -> Result<(), GpuError> {
    validate_ntt(prime, m, n, data.len())?;
    if m == 0 || n == 0 {
        return Ok(());
    }
    gpu_ntt_batch(ctx, prime, m, n, direction, data)
}

fn validate_ntt(prime: &NttPrime30, m: usize, n: usize, len: usize) -> Result<(), GpuError> {
    if len != m.saturating_mul(n) {
        return Err(GpuError::LengthMismatch {
            expected: m.saturating_mul(n),
            got: len,
        });
    }
    if n == 0 || m == 0 {
        return Ok(());
    }
    if !n.is_power_of_two() {
        return Err(GpuError::NonPowerOfTwo(n));
    }
    if n > prime.max_len() {
        return Err(GpuError::TransformTooLarge {
            n,
            max: prime.max_len(),
        });
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum PlanPipe {
    BitReverse,
    FusedInner,
    Stage,
    Scale,
    Pointwise,
    FourStep1,
    FourStep2,
}

struct PlanDispatch {
    pipe: PlanPipe,
    bg: wgpu::BindGroup,
    workgroups: (u32, u32, u32),
}

struct DitPlan {
    dispatches: Vec<PlanDispatch>,
    /// Uniform and twiddle buffers referenced by the bind groups above; kept
    /// alive (and pooled on drop) for the lifetime of the plan.
    _keep: Vec<crate::GpuPooledBuffer>,
}

/// Factorisation for the four-step NTT: `N = R * C` with one workgroup per
/// row/column transform. `R = 256` keeps the pass-2 transforms full-width
/// while `C` stays within the 2048-point shared-memory segment.
fn four_step_dims(n: usize, force: bool) -> Option<(usize, usize)> {
    // The five-dispatch four-step plan is bit-exact but measured slower than
    // the DIT plan on this host's WSL2 `dzn` stack, both end-to-end and in
    // device-resident compute time (r6 Exp 6); it stays available behind this
    // constant for hardware whose transpose/dispatch costs differ.
    const FOUR_STEP_ENABLED: bool = false;
    const FOUR_STEP_MIN: usize = 16_384;
    if !(FOUR_STEP_ENABLED || force) || n < FOUR_STEP_MIN {
        return None;
    }
    let rows = 256usize;
    if n % rows != 0 {
        return None;
    }
    let cols = n / rows;
    if !cols.is_power_of_two() || cols > 2048 {
        return None;
    }
    Some((rows, cols))
}

/// Cache of the four-step twiddle table `omega^(k1*r)` per (prime, n, inverse).
fn four_step_twiddles(
    prime: &NttPrime30,
    n: usize,
    inverse: bool,
    rows: usize,
    cols: usize,
) -> std::sync::Arc<Vec<u32>> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(u32, usize, bool), Arc<Vec<u32>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().expect("four-step cache poisoned");
    guard
        .entry((prime.p, n, inverse))
        .or_insert_with(|| {
            let fp = prime.fp;
            let w_n = root_for(prime, n, inverse);
            // omega^(c*p) stored at [c*rows + p], matching pass1's layout.
            let mut table = vec![0u32; rows * cols];
            for c in 0..cols {
                let base = mont_pow(w_n, c as u64, &fp);
                let mut cur = fp.r;
                for p in 0..rows {
                    table[c * rows + p] = cur;
                    cur = mont_mul(cur, base, &fp);
                }
            }
            Arc::new(table)
        })
        .clone()
}

/// Builds the two-dispatch four-step plan: fused length-C DFTs with twiddles
/// (transposed writes), then fused length-R DFTs with the inverse scale, into
/// natural order. No bit-reversal pass and no intermediate transposes.
#[allow(clippy::too_many_arguments)]
fn build_four_step_plan(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pool: &Arc<crate::DeviceBufferPool>,
    layouts: &Layouts,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    rows: usize,
    cols: usize,
    inverse: bool,
    input: &wgpu::Buffer,
    scratch: &wgpu::Buffer,
) -> DitPlan {
    let fp = prime.fp;
    let p = prime.p;
    let log_rows = rows.trailing_zeros();
    let log_cols = cols.trailing_zeros();
    let mut dispatches = Vec::new();
    let mut keep = Vec::new();

    // [omega^(c2*p) : n][stage table for rows][stage table for cols]
    let mut tw_vals = four_step_twiddles(prime, n, inverse, rows, cols)
        .as_ref()
        .clone();
    let w_rows = root_for(prime, rows, inverse);
    let w_cols = root_for(prime, cols, inverse);
    let build_stage = |len: usize, w_root: u32| -> Vec<u32> {
        let mut t = vec![0u32; len - 1];
        let mut off = 0usize;
        let mut l = 2usize;
        while l <= len {
            let half = l / 2;
            let wstep = mont_pow(w_root, (len / l) as u64, &fp);
            t[off] = fp.r;
            for j in 1..half {
                t[off + j] = mont_mul(t[off + j - 1], wstep, &fp);
            }
            off += half;
            l <<= 1;
        }
        t
    };
    let stage_rows = build_stage(rows, w_rows);
    let stage_cols = build_stage(cols, w_cols);
    let tw_off_rows = n;
    let tw_off_cols = n + stage_rows.len();
    tw_vals.extend_from_slice(&stage_rows);
    tw_vals.extend_from_slice(&stage_cols);
    let tw_buf = pool.acquire(
        device,
        (tw_vals.len() * 4) as u64,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    );
    queue.write_buffer(tw_buf.buffer(), 0, bytemuck::cast_slice(&tw_vals));

    let make_ubo = |params: NttParams| {
        let ubo = pool.acquire_uniform(device, core::mem::size_of::<NttParams>() as u64);
        queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
        ubo
    };

    // Pass 1: one workgroup per (c2, batch).
    let mut p1 = base_params(rows, m, prime, 0, log_rows);
    p1.rows = rows as u32;
    p1.cols = cols as u32;
    p1.pad0 = tw_off_rows as u32;
    let ubo1 = make_ubo(p1);
    let bg1 = bind(
        device,
        &layouts.ntt,
        &[
            (0, input),
            (1, scratch),
            (2, tw_buf.buffer()),
            (3, ubo1.buffer()),
        ],
    );
    dispatches.push(PlanDispatch {
        pipe: PlanPipe::FourStep1,
        bg: bg1,
        workgroups: (cols as u32, m as u32, 1),
    });
    keep.push(ubo1);

    // Pass 2: one workgroup per (p, batch), inverse scale fused.
    let mut p2 = base_params(cols, m, prime, 0, log_cols);
    p2.rows = rows as u32;
    p2.cols = cols as u32;
    p2.pad0 = tw_off_cols as u32;
    if inverse {
        let n_inv = inv_mod((n % p as usize) as u32, p);
        p2.scale = mul_mod(n_inv, fp.r, p);
    }
    let ubo2 = make_ubo(p2);
    let bg2 = bind(
        device,
        &layouts.ntt,
        &[
            (0, scratch),
            (1, input),
            (2, tw_buf.buffer()),
            (3, ubo2.buffer()),
        ],
    );
    dispatches.push(PlanDispatch {
        pipe: PlanPipe::FourStep2,
        bg: bg2,
        workgroups: (rows as u32, m as u32, 1),
    });
    keep.push(ubo2);
    keep.push(tw_buf);

    DitPlan {
        dispatches,
        _keep: keep,
    }
}

/// Grid shape for a 1-D dispatch, spilling into y when the workgroup count
/// exceeds the per-dimension limit of 65535.
fn dispatch_1d(total_threads: u64, per_wg: u64) -> (u32, u32, u32) {
    let groups = total_threads.div_ceil(per_wg);
    if groups <= 65_535 {
        (groups as u32, 1, 1)
    } else {
        let x = 65_535u32;
        let y = groups.div_ceil(x as u64) as u32;
        (x, y, 1)
    }
}

struct Pipelines {
    bit_reverse: wgpu::ComputePipeline,
    fused_inner: wgpu::ComputePipeline,
    stage: wgpu::ComputePipeline,
    scale: wgpu::ComputePipeline,
    pointwise: wgpu::ComputePipeline,
    transpose: wgpu::ComputePipeline,
    four_step_pass1: wgpu::ComputePipeline,
    four_step_pass2: wgpu::ComputePipeline,
}

struct Layouts {
    ntt: wgpu::BindGroupLayout,
    dit: wgpu::BindGroupLayout,
    scale: wgpu::BindGroupLayout,
    pointwise: wgpu::BindGroupLayout,
    transpose: wgpu::BindGroupLayout,
}

fn create_layouts(device: &wgpu::Device) -> Layouts {
    let ntt = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("zym-ntt-bgl"),
        entries: &[
            storage_entry(0, true),
            storage_entry(1, false),
            storage_entry(2, true),
            uniform_entry(3),
        ],
    });
    let dit = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("zym-dit-bgl"),
        entries: &[
            storage_entry(1, false),
            storage_entry(2, true),
            uniform_entry(3),
        ],
    });
    let scale = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("zym-scale-bgl"),
        entries: &[storage_entry(1, false), uniform_entry(3)],
    });
    let pointwise = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("zym-pointwise-bgl"),
        entries: &[
            storage_entry(0, true),
            storage_entry(1, false),
            uniform_entry(3),
            storage_entry(4, true),
        ],
    });
    let transpose = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("zym-transpose-bgl"),
        entries: &[
            storage_entry(0, true),
            storage_entry(1, false),
            uniform_entry(3),
        ],
    });
    Layouts {
        ntt,
        dit,
        scale,
        pointwise,
        transpose,
    }
}

fn create_pipelines(device: &wgpu::Device, layouts: &Layouts) -> Pipelines {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("zym-stockham-ntt"),
        source: wgpu::ShaderSource::Wgsl(STOCKHAM_NTT_SRC.into()),
    });
    let make = |entry: &str, layout: &wgpu::BindGroupLayout| {
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: &[layout],
            push_constant_ranges: &[],
        });
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: entry,
            compilation_options: Default::default(),
        })
    };
    Pipelines {
        bit_reverse: make("bit_reverse", &layouts.ntt),
        fused_inner: make("fused_ntt", &layouts.dit),
        stage: make("dit_stage", &layouts.dit),
        scale: make("dit_scale", &layouts.scale),
        pointwise: make("pointwise", &layouts.pointwise),
        transpose: make("transpose_16x16", &layouts.transpose),
        four_step_pass1: make("four_step_pass1", &layouts.ntt),
        four_step_pass2: make("four_step_pass2", &layouts.ntt),
    }
}

fn base_params(n: usize, m: usize, prime: &NttPrime30, w_n_m: u32, log_n: u32) -> NttParams {
    let fp = prime.fp;
    NttParams {
        n: n as u32,
        batches: m as u32,
        blocks: 0,
        half: 0,
        p: prime.p,
        r2: mul_mod(fp.r, fp.r, prime.p),
        rpow: fp.rpow,
        rnpow: fp.rnpow,
        c: fp.c,
        npow: fp.npow,
        r: fp.r,
        scale: 0,
        rows: 0,
        cols: 0,
        log_n,
        w_n: w_n_m,
        pad0: 0,
        pad1: 0,
        pad2: 0,
        pad3: 0,
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    entries: &[(u32, &wgpu::Buffer)],
) -> wgpu::BindGroup {
    let mapped: Vec<wgpu::BindGroupEntry> = entries
        .iter()
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("zym-ntt-bind"),
        layout,
        entries: &mapped,
    })
}

/// Builds the complete dispatch plan for one batched transform:
/// bit-reversal, fused inner DIT stages, outer DIT stages, and inverse scaling.
fn build_dit_plan(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pool: &Arc<crate::DeviceBufferPool>,
    layouts: &Layouts,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    w_n_m: u32,
    input: &wgpu::Buffer,
    scratch: &wgpu::Buffer,
    inverse: bool,
) -> DitPlan {
    let fp = prime.fp;
    let p = prime.p;
    let log_n = n.trailing_zeros();
    let mut dispatches = Vec::new();
    let mut keep = Vec::new();

    // 1. Bit-reversal permutation input -> scratch.
    let mut params = base_params(n, m, prime, w_n_m, log_n);
    let ubo = pool.acquire_uniform(device, core::mem::size_of::<NttParams>() as u64);
    queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
    let bg = bind(
        device,
        &layouts.ntt,
        &[(0, input), (1, scratch), (2, input), (3, ubo.buffer())],
    );
    dispatches.push(PlanDispatch {
        pipe: PlanPipe::BitReverse,
        bg,
        workgroups: dispatch_1d((m * n) as u64, 64),
    });
    keep.push(ubo);

    // 2. Fused inner DIT stages len = 2..seg, one workgroup per segment.
    let seg = n.min(INNER_SEG);
    let log_seg = seg.trailing_zeros();
    let segments = n / seg;
    let mut tw_inner = vec![0u32; seg - 1];
    let mut off = 0usize;
    let mut len = 2usize;
    while len <= seg {
        let half = len / 2;
        let wstep = mont_pow(w_n_m, (n / len) as u64, &fp);
        tw_inner[off] = fp.r;
        for j in 1..half {
            tw_inner[off + j] = mont_mul(tw_inner[off + j - 1], wstep, &fp);
        }
        off += half;
        len <<= 1;
    }
    let tw_buf = pool.acquire(
        device,
        ((tw_inner.len().max(1)) * 4) as u64,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    );
    queue.write_buffer(tw_buf.buffer(), 0, bytemuck::cast_slice(&tw_inner));
    params = base_params(seg, m * segments, prime, w_n_m, log_seg);
    let ubo = pool.acquire_uniform(device, core::mem::size_of::<NttParams>() as u64);
    queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
    let bg = bind(
        device,
        &layouts.dit,
        &[(1, scratch), (2, tw_buf.buffer()), (3, ubo.buffer())],
    );
    dispatches.push(PlanDispatch {
        pipe: PlanPipe::FusedInner,
        bg,
        workgroups: ((m * segments) as u32, 1, 1),
    });
    keep.push(tw_buf);
    keep.push(ubo);

    // 3. Outer DIT stages len = 2*seg .. n.
    let mut len = seg * 2;
    while len <= n {
        let half = len / 2;
        let wstep = mont_pow(w_n_m, (n / len) as u64, &fp);
        let mut tw = vec![0u32; half];
        tw[0] = fp.r;
        for j in 1..half {
            tw[j] = mont_mul(tw[j - 1], wstep, &fp);
        }
        let tw_buf = pool.acquire(
            device,
            (tw.len() * 4) as u64,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );
        queue.write_buffer(tw_buf.buffer(), 0, bytemuck::cast_slice(&tw));
        let mut params = base_params(n, m, prime, w_n_m, log_n);
        params.half = half as u32;
        let ubo = pool.acquire_uniform(device, core::mem::size_of::<NttParams>() as u64);
        queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
        let bg = bind(
            device,
            &layouts.dit,
            &[(1, scratch), (2, tw_buf.buffer()), (3, ubo.buffer())],
        );
        dispatches.push(PlanDispatch {
            pipe: PlanPipe::Stage,
            bg,
            workgroups: dispatch_1d((m * n / 2) as u64, 64),
        });
        keep.push(tw_buf);
        keep.push(ubo);
        len <<= 1;
    }

    // 4. Inverse N^-1 scaling.
    if inverse {
        let n_inv = inv_mod((n % p as usize) as u32, p);
        let n_inv_m = mul_mod(n_inv, fp.r, p);
        let mut params = base_params(n, m, prime, w_n_m, log_n);
        params.scale = n_inv_m;
        let ubo = pool.acquire_uniform(device, core::mem::size_of::<NttParams>() as u64);
        queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
        let bg = bind(device, &layouts.scale, &[(1, scratch), (3, ubo.buffer())]);
        dispatches.push(PlanDispatch {
            pipe: PlanPipe::Scale,
            bg,
            workgroups: dispatch_1d((m * n) as u64, 256),
        });
        keep.push(ubo);
    }

    DitPlan {
        dispatches,
        _keep: keep,
    }
}

fn set_pipeline<'a>(pass: &mut wgpu::ComputePass<'a>, pipelines: &'a Pipelines, pipe: PlanPipe) {
    pass.set_pipeline(match pipe {
        PlanPipe::BitReverse => &pipelines.bit_reverse,
        PlanPipe::FusedInner => &pipelines.fused_inner,
        PlanPipe::Stage => &pipelines.stage,
        PlanPipe::Scale => &pipelines.scale,
        PlanPipe::Pointwise => &pipelines.pointwise,
        PlanPipe::FourStep1 => &pipelines.four_step_pass1,
        PlanPipe::FourStep2 => &pipelines.four_step_pass2,
    });
}

fn encode_plan<'a>(pass: &mut wgpu::ComputePass<'a>, pipelines: &'a Pipelines, plan: &'a DitPlan) {
    for dispatch in plan.dispatches.iter() {
        set_pipeline(pass, pipelines, dispatch.pipe);
        pass.set_bind_group(0, &dispatch.bg, &[]);
        let (x, y, z) = dispatch.workgroups;
        pass.dispatch_workgroups(x, y, z);
    }
}

fn root_for(prime: &NttPrime30, n: usize, inverse: bool) -> u32 {
    let p = prime.p;
    let root = if inverse {
        inv_mod(prime.root, p)
    } else {
        prime.root
    };
    let w_n = pow_mod(root, (p as u64 - 1) / n as u64, p);
    mul_mod(w_n, prime.fp.r, p)
}

fn readback(
    pool: &Arc<crate::DeviceBufferPool>,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: wgpu::CommandEncoder,
    final_buf: &wgpu::Buffer,
    bytes: u64,
) -> Result<Vec<u8>, GpuError> {
    let staging = pool.acquire_staging(device, bytes);
    let mut encoder = encoder;
    encoder.copy_buffer_to_buffer(final_buf, 0, staging.buffer(), 0, bytes);
    queue.submit(Some(encoder.finish()));
    let slice = staging.buffer().slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv()
        .map_err(|e| GpuError::Backend(e.to_string()))?
        .map_err(|e| GpuError::Backend(e.to_string()))?;
    let mapped = slice.get_mapped_range();
    // The pool rounds allocations up to a size class; expose only the
    // requested payload.
    let bytes_out = mapped[..bytes as usize].to_vec();
    drop(mapped);
    staging.buffer().unmap();
    Ok(bytes_out)
}

fn gpu_ntt_batch(
    ctx: &GpuContext,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    direction: NttDirection,
    data: &mut [u32],
) -> Result<(), GpuError> {
    gpu_ntt_batch_impl(ctx, prime, m, n, direction, data, false)
}

/// Runs the batched transform through the four-step Bailey plan (tests and
/// experiment harnesses). Falls back to the DIT plan for lengths the
/// factorisation does not support.
pub fn ntt_four_step_batch_gpu(
    ctx: &GpuContext,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    direction: NttDirection,
    data: &mut [u32],
) -> Result<(), GpuError> {
    validate_ntt(prime, m, n, data.len())?;
    if m == 0 || n == 0 {
        return Ok(());
    }
    gpu_ntt_batch_impl(ctx, prime, m, n, direction, data, true)
}

fn gpu_ntt_batch_impl(
    ctx: &GpuContext,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    direction: NttDirection,
    data: &mut [u32],
    force_four_step: bool,
) -> Result<(), GpuError> {
    let device = ctx.device().ok_or(GpuError::Unavailable)?;
    let queue = ctx.queue().ok_or(GpuError::Unavailable)?;
    let bundle = ctx
        .cached("zym-ntt-bundle", |device| {
            let layouts = create_layouts(device);
            let pipelines = create_pipelines(device, &layouts);
            (layouts, pipelines)
        })
        .ok_or(GpuError::Unavailable)?;
    let layouts = &bundle.0;
    let pipelines = &bundle.1;
    let pool = Arc::clone(&ctx.pool.gpu);
    let data_bytes = (m * n * 4) as u64;
    let storage =
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let buf0 = pool.acquire(device, data_bytes, storage);
    let buf1 = pool.acquire(device, data_bytes, storage);
    let mut input = data.to_vec();
    to_fourier(&mut input, prime);
    queue.write_buffer(buf0.buffer(), 0, bytemuck::cast_slice(&input));

    let inverse = direction == NttDirection::Inverse;
    let mut readback_buf = buf1.buffer();
    let plan = if let Some((rows, cols)) = four_step_dims(n, force_four_step) {
        let plan = build_four_step_plan(
            device,
            queue,
            &pool,
            &layouts,
            prime,
            m,
            n,
            rows,
            cols,
            inverse,
            buf0.buffer(),
            buf1.buffer(),
        );
        readback_buf = buf0.buffer();
        plan
    } else {
        let w_n_m = root_for(prime, n, inverse);
        build_dit_plan(
            device,
            queue,
            &pool,
            &layouts,
            prime,
            m,
            n,
            w_n_m,
            buf0.buffer(),
            buf1.buffer(),
            inverse,
        )
    };
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zym-ntt-encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("zym-ntt-pass"),
            timestamp_writes: None,
        });
        encode_plan(&mut pass, &pipelines, &plan);
    }
    let bytes = readback(&pool, device, queue, encoder, readback_buf, data_bytes)?;
    data.copy_from_slice(bytemuck::cast_slice(&bytes));
    from_fourier(data, prime);
    drop(plan);
    Ok(())
}

/// CPU cyclic convolution via the normal NTT (reference for the GPU path).
pub fn convolution_batch_cpu(
    prime: &NttPrime30,
    m: usize,
    n: usize,
    a: &[u32],
    b: &[u32],
) -> Vec<u32> {
    let mut out = vec![0u32; m * n];
    for row in 0..m {
        let mut fa = a[row * n..(row + 1) * n].to_vec();
        let mut fb = b[row * n..(row + 1) * n].to_vec();
        ntt_forward(&mut fa, prime);
        ntt_forward(&mut fb, prime);
        for k in 0..n {
            fa[k] = mul_mod(fa[k], fb[k], prime.p);
        }
        ntt_inverse(&mut fa, prime);
        out[row * n..(row + 1) * n].copy_from_slice(&fa);
    }
    out
}

/// Single-encoder cyclic convolution: forward NTTs of both inputs, a WGSL
/// pointwise multiply, inverse NTT and N^-1 scaling, all in one submission.
pub fn convolution_batch(
    ctx: &GpuContext,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    a: &[u32],
    b: &[u32],
) -> Result<Vec<u32>, GpuError> {
    if a.len() != m * n || b.len() != m * n {
        return Err(GpuError::LengthMismatch {
            expected: m * n,
            got: a.len().min(b.len()),
        });
    }
    validate_ntt(prime, m, n, a.len())?;
    if m == 0 || n == 0 {
        return Ok(Vec::new());
    }
    if ctx.is_gpu() {
        let attempt = catch_unwind(AssertUnwindSafe(|| {
            gpu_convolution_batch(ctx, prime, m, n, a, b)
        }));
        if let Ok(Ok(out)) = attempt {
            return Ok(out);
        }
    }
    Ok(convolution_batch_cpu(prime, m, n, a, b))
}

/// GPU-only convolution, without fallback.
pub fn convolution_batch_gpu(
    ctx: &GpuContext,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    a: &[u32],
    b: &[u32],
) -> Result<Vec<u32>, GpuError> {
    if a.len() != m * n || b.len() != m * n {
        return Err(GpuError::LengthMismatch {
            expected: m * n,
            got: a.len().min(b.len()),
        });
    }
    validate_ntt(prime, m, n, a.len())?;
    if m == 0 || n == 0 {
        return Ok(Vec::new());
    }
    gpu_convolution_batch(ctx, prime, m, n, a, b)
}

fn gpu_convolution_batch(
    ctx: &GpuContext,
    prime: &NttPrime30,
    m: usize,
    n: usize,
    a: &[u32],
    b: &[u32],
) -> Result<Vec<u32>, GpuError> {
    let device = ctx.device().ok_or(GpuError::Unavailable)?;
    let queue = ctx.queue().ok_or(GpuError::Unavailable)?;
    let bundle = ctx
        .cached("zym-ntt-bundle", |device| {
            let layouts = create_layouts(device);
            let pipelines = create_pipelines(device, &layouts);
            (layouts, pipelines)
        })
        .ok_or(GpuError::Unavailable)?;
    let layouts = &bundle.0;
    let pipelines = &bundle.1;
    let pool = Arc::clone(&ctx.pool.gpu);
    let bytes = (m * n * 4) as u64;
    let storage =
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let a0 = pool.acquire(device, bytes, storage);
    let a1 = pool.acquire(device, bytes, storage);
    let b0 = pool.acquire(device, bytes, storage);
    let b1 = pool.acquire(device, bytes, storage);
    let c0 = pool.acquire(device, bytes, storage);
    let c1 = pool.acquire(device, bytes, storage);
    let mut a_mont = a.to_vec();
    let mut b_mont = b.to_vec();
    to_fourier(&mut a_mont, prime);
    to_fourier(&mut b_mont, prime);
    queue.write_buffer(a0.buffer(), 0, bytemuck::cast_slice(&a_mont));
    queue.write_buffer(b0.buffer(), 0, bytemuck::cast_slice(&b_mont));

    let w_f = root_for(prime, n, false);
    let w_i = root_for(prime, n, true);
    let plan_a = build_dit_plan(
        device,
        queue,
        &pool,
        &layouts,
        prime,
        m,
        n,
        w_f,
        a0.buffer(),
        a1.buffer(),
        false,
    );
    let plan_b = build_dit_plan(
        device,
        queue,
        &pool,
        &layouts,
        prime,
        m,
        n,
        w_f,
        b0.buffer(),
        b1.buffer(),
        false,
    );

    // Pointwise multiply a1 * b1 -> c0.
    let point_params = base_params(n, m, prime, w_f, n.trailing_zeros());
    let ubo = pool.acquire_uniform(device, core::mem::size_of::<NttParams>() as u64);
    queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&point_params));
    let point_bg = bind(
        device,
        &layouts.pointwise,
        &[
            (0, a1.buffer()),
            (1, c0.buffer()),
            (3, ubo.buffer()),
            (4, b1.buffer()),
        ],
    );
    let point_dispatch = PlanDispatch {
        pipe: PlanPipe::Pointwise,
        bg: point_bg,
        workgroups: dispatch_1d((m * n) as u64, 64),
    };

    let plan_inv = build_dit_plan(
        device,
        queue,
        &pool,
        &layouts,
        prime,
        m,
        n,
        w_i,
        c0.buffer(),
        c1.buffer(),
        true,
    );

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zym-convolution-encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("zym-convolution-pass"),
            timestamp_writes: None,
        });
        encode_plan(&mut pass, &pipelines, &plan_a);
        encode_plan(&mut pass, &pipelines, &plan_b);
        set_pipeline(&mut pass, &pipelines, PlanPipe::Pointwise);
        pass.set_bind_group(0, &point_dispatch.bg, &[]);
        let (x, y, z) = point_dispatch.workgroups;
        pass.dispatch_workgroups(x, y, z);
        encode_plan(&mut pass, &pipelines, &plan_inv);
    }
    let bytes_out = readback(&pool, device, queue, encoder, c1.buffer(), bytes)?;
    let mut out: Vec<u32> = bytemuck::cast_slice(&bytes_out).to_vec();
    from_fourier(&mut out, prime);
    drop(plan_a);
    drop(plan_b);
    drop(plan_inv);
    drop(ubo);
    Ok(out)
}

/// Measures the pure host<->device staging floor for `bytes` of payload:
/// upload, device copy, and mapped readback with the same pooling the NTT path
/// uses. The p2 benchmark subtracts this from the end-to-end NTT time to
/// report device-resident compute.
pub fn staging_floor(ctx: &GpuContext, bytes: usize) -> Result<(), GpuError> {
    let device = ctx.device().ok_or(GpuError::Unavailable)?;
    let queue = ctx.queue().ok_or(GpuError::Unavailable)?;
    let pool = Arc::clone(&ctx.pool.gpu);
    let storage =
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let src = pool.acquire(device, bytes as u64, storage);
    let dst = pool.acquire(device, bytes as u64, storage);
    let payload = vec![0u8; bytes];
    queue.write_buffer(src.buffer(), 0, &payload);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zym-staging-floor"),
    });
    encoder.copy_buffer_to_buffer(src.buffer(), 0, dst.buffer(), 0, bytes as u64);
    readback(&pool, device, queue, encoder, dst.buffer(), bytes as u64)?;
    Ok(())
}

/// 16x16 tiled transpose (WGSL kernel) with a CPU fallback.
pub fn transpose_16x16(
    ctx: &GpuContext,
    rows: usize,
    cols: usize,
    data: &[u32],
) -> Result<Vec<u32>, GpuError> {
    if data.len() != rows * cols {
        return Err(GpuError::LengthMismatch {
            expected: rows * cols,
            got: data.len(),
        });
    }
    if rows == 0 || cols == 0 {
        return Ok(Vec::new());
    }
    if ctx.is_gpu() {
        let attempt = catch_unwind(AssertUnwindSafe(|| gpu_transpose(ctx, rows, cols, data)));
        if let Ok(Ok(out)) = attempt {
            return Ok(out);
        }
    }
    let mut out = vec![0u32; rows * cols];
    for r in 0..rows {
        for c in 0..cols {
            out[c * rows + r] = data[r * cols + c];
        }
    }
    Ok(out)
}

fn gpu_transpose(
    ctx: &GpuContext,
    rows: usize,
    cols: usize,
    data: &[u32],
) -> Result<Vec<u32>, GpuError> {
    let device = ctx.device().ok_or(GpuError::Unavailable)?;
    let queue = ctx.queue().ok_or(GpuError::Unavailable)?;
    let bundle = ctx
        .cached("zym-ntt-bundle", |device| {
            let layouts = create_layouts(device);
            let pipelines = create_pipelines(device, &layouts);
            (layouts, pipelines)
        })
        .ok_or(GpuError::Unavailable)?;
    let layouts = &bundle.0;
    let pipelines = &bundle.1;
    let pool = Arc::clone(&ctx.pool.gpu);
    let bytes = (rows * cols * 4) as u64;
    let storage =
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let src = pool.acquire(device, bytes, storage);
    let dst = pool.acquire(device, bytes, storage);
    queue.write_buffer(src.buffer(), 0, bytemuck::cast_slice(data));
    let mut params: NttParams = bytemuck::Zeroable::zeroed();
    params.rows = rows as u32;
    params.cols = cols as u32;
    let ubo = pool.acquire_uniform(device, core::mem::size_of::<NttParams>() as u64);
    queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
    let bg = bind(
        device,
        &layouts.transpose,
        &[(0, src.buffer()), (1, dst.buffer()), (3, ubo.buffer())],
    );
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zym-transpose-encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("zym-transpose-pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipelines.transpose);
        pass.set_bind_group(0, &bg, &[]);
        pass.dispatch_workgroups(
            (cols as u64).div_ceil(16) as u32,
            (rows as u64).div_ceil(16) as u32,
            1,
        );
    }
    let bytes_out = readback(&pool, device, queue, encoder, dst.buffer(), bytes)?;
    Ok(bytemuck::cast_slice(&bytes_out).to_vec())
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
