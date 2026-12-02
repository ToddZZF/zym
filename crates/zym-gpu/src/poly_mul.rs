//! GPU sparse polynomial multiplication: pair expansion, radix sort, segmented
//! reduction. The CPU emulation uses the same Montgomery products and a
//! stable sort over the output monomial order.

use zym_core::coeff::fp30::fourier_reduction;
use zym_core::{Nmod, Red3Acc};
use zym_poly::fft::ntt30::mul_mod;
use zym_poly::fft::primes::NttPrime30;
use zym_poly::monomial::monomial_add_into;
use zym_poly::mpoly::NmodMPoly;

use crate::context::GpuContext;
use crate::GpuError;

/// CPU-emulated sparse multiplication mirroring `poly_mul_radix.wgsl`.
pub fn sparse_mul_cpu(
    a: &NmodMPoly,
    b: &NmodMPoly,
    prime: &NttPrime30,
) -> Result<NmodMPoly, GpuError> {
    if a.is_empty() || b.is_empty() {
        return Ok(NmodMPoly::zero(&a.ctx, Nmod::new(prime.p as u64)));
    }
    let req = a
        .ctx
        .required_bits_for_sums(&a.max_per_var(), &b.max_per_var());
    if req > a.ctx.bits {
        return sparse_mul_cpu(&a.repack(req), &b.repack(req), prime);
    }
    let ctx = a.ctx.clone();
    let p = prime.p;
    let fp = prime.fp;
    let mut pairs: Vec<(Vec<u64>, u32)> = Vec::with_capacity(a.len() * b.len());
    let a_mont: Vec<u32> = a
        .coeffs
        .iter()
        .map(|&c| mul_mod((c % p as u64) as u32, fp.r, p))
        .collect();
    let b_mont: Vec<u32> = b
        .coeffs
        .iter()
        .map(|&c| mul_mod((c % p as u64) as u32, fp.r, p))
        .collect();
    for i in 0..a.len() {
        for j in 0..b.len() {
            let mut exp = vec![0u64; ctx.words_per_exp];
            monomial_add_into(&ctx, a.exps_of(i), b.exps_of(j), &mut exp);
            let val = fourier_reduction(a_mont[i], b_mont[j], &fp);
            pairs.push((exp, val));
        }
    }
    pairs.zym_unstable_by(|x, y| zym_poly::monomial::monomial_cmp(&ctx, &x.0, &y.0).reverse());

    let m = Nmod::new(p as u64);
    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, pairs.len());
    let mut i = 0;
    while i < pairs.len() {
        let mut j = i + 1;
        let mut acc = Red3Acc::new();
        acc.addmul(pairs[i].1 as u64, 1);
        while j < pairs.len() && pairs[j].0 == pairs[i].0 {
            acc.addmul(pairs[j].1 as u64, 1);
            j += 1;
        }
        let sum = m.reduce3(&acc);
        if sum != 0 {
            // Convert the Montgomery sum back to a normal residue.
            let normal = fourier_reduction(sum as u32, 1, &fp);
            out.push_term(&pairs[i].0, normal as u64);
        }
        i = j;
    }
    // The pairs were sorted by output monomial, so terms are already in
    // canonical order; normalize defensively.
    out.normalize();
    Ok(out)
}

/// Runs only the WGSL sparse-multiplication pipeline, without fallback.
pub fn sparse_mul_gpu(
    ctx: &GpuContext,
    a: &NmodMPoly,
    b: &NmodMPoly,
    prime: &NttPrime30,
) -> Result<NmodMPoly, GpuError> {
    if a.is_empty() || b.is_empty() {
        return Ok(NmodMPoly::zero(&a.ctx, Nmod::new(prime.p as u64)));
    }
    let req = a
        .ctx
        .required_bits_for_sums(&a.max_per_var(), &b.max_per_var());
    if req > a.ctx.bits {
        return sparse_mul_gpu(ctx, &a.repack(req), &b.repack(req), prime);
    }
    gpu_sparse_mul(ctx, a, b, prime)
}

/// Sparse polynomial multiplication. Uses the WGSL pipeline when a GPU is
/// available; otherwise the CPU emulation. Both produce identical residues.
pub fn sparse_mul(
    ctx: &GpuContext,
    a: &NmodMPoly,
    b: &NmodMPoly,
    prime: &NttPrime30,
) -> Result<NmodMPoly, GpuError> {
    if a.ctx != b.ctx {
        return Err(GpuError::LengthMismatch {
            expected: a.ctx.nvars,
            got: b.ctx.nvars,
        });
    }
    if a.is_empty() || b.is_empty() {
        return Ok(NmodMPoly::zero(&a.ctx, Nmod::new(prime.p as u64)));
    }
    let req = a
        .ctx
        .required_bits_for_sums(&a.max_per_var(), &b.max_per_var());
    if req > a.ctx.bits {
        return sparse_mul(ctx, &a.repack(req), &b.repack(req), prime);
    }
    if ctx.is_gpu() && a.ctx.words_per_exp == 1 {
        // The GPU path is encoded in one command encoder in `gpu_sparse_mul`;
        // any backend failure falls through to the CPU emulation.
        if let Ok(result) = gpu_sparse_mul(ctx, a, b, prime) {
            return Ok(result);
        }
    }
    sparse_mul_cpu(a, b, prime)
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PolyParams {
    len_a: u32,
    len_b: u32,
    pairs: u32,
    p: u32,
    r2: u32,
    rpow: u32,
    rnpow: u32,
    c: u32,
    npow: u32,
    r: u32,
    shift: u32,
    key_word: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
    pad3: u32,
}

fn gpu_sparse_mul(
    ctx: &GpuContext,
    a: &NmodMPoly,
    b: &NmodMPoly,
    prime: &NttPrime30,
) -> Result<NmodMPoly, GpuError> {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    match catch_unwind(AssertUnwindSafe(|| gpu_sparse_mul_inner(ctx, a, b, prime))) {
        Ok(result) => result,
        Err(_) => Err(GpuError::Unavailable),
    }
}

fn gpu_sparse_mul_inner(
    ctx: &GpuContext,
    a: &NmodMPoly,
    b: &NmodMPoly,
    prime: &NttPrime30,
) -> Result<NmodMPoly, GpuError> {
    use std::sync::Arc;

    let device = ctx.device().ok_or(GpuError::Unavailable)?;
    let queue = ctx.queue().ok_or(GpuError::Unavailable)?;
    let pairs = a.len() * b.len();
    if pairs == 0 {
        return Ok(NmodMPoly::zero(&a.ctx, Nmod::new(prime.p as u64)));
    }
    let fp = prime.fp;
    let p = prime.p;
    if a.ctx.words_per_exp != 1 {
        return Err(GpuError::TooManyExponentWords(a.ctx.words_per_exp));
    }
    if pairs > u32::MAX as usize {
        return Err(GpuError::Backend("pair count exceeds u32".into()));
    }

    struct PolyPipelines {
        bgl: wgpu::BindGroupLayout,
        pair: wgpu::ComputePipeline,
        hist: wgpu::ComputePipeline,
        prefix: wgpu::ComputePipeline,
        scatter: wgpu::ComputePipeline,
        reduce: wgpu::ComputePipeline,
    }
    let bundle = ctx
        .cached("zym-poly-mul-pipelines", |device| {
            let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("zym-poly-bgl"),
                entries: &[
                    storage_entry(0, true),
                    storage_entry(1, true),
                    storage_entry(2, false),
                    storage_entry(3, false),
                    storage_entry(4, false),
                    uniform_entry(5),
                    storage_entry(6, false),
                    storage_entry(7, false),
                ],
            });
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("zym-poly-mul"),
                source: wgpu::ShaderSource::Wgsl(crate::POLY_MUL_WGSL.into()),
            });
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("zym-poly-layout"),
                bind_group_layouts: &[&bgl],
                push_constant_ranges: &[],
            });
            let make_pipeline = |entry: &str| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: entry,
                    compilation_options: Default::default(),
                })
            };
            PolyPipelines {
                bgl,
                pair: make_pipeline("pair_expand"),
                hist: make_pipeline("radix_histogram"),
                prefix: make_pipeline("radix_prefix"),
                scatter: make_pipeline("radix_scatter"),
                reduce: make_pipeline("segmented_reduce"),
            }
        })
        .ok_or(GpuError::Unavailable)?;
    let bgl = &bundle.bgl;
    let pair_pipeline = &bundle.pair;
    let hist_pipeline = &bundle.hist;
    let prefix_pipeline = &bundle.prefix;
    let scatter_pipeline = &bundle.scatter;
    let reduce_pipeline = &bundle.reduce;

    let pool = Arc::clone(&ctx.pool.gpu);
    let storage =
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let bytes = |n: usize| (n.max(1) * 4) as u64;

    let a_data = pool.acquire(device, bytes(3 * a.len()), storage);
    let b_data = pool.acquire(device, bytes(3 * b.len()), storage);
    let keys = pool.acquire(device, bytes(3 * pairs), storage);
    let out = pool.acquire(device, bytes(3 * pairs), storage);
    let compact = pool.acquire(device, bytes(3 * pairs), storage);
    let hist = pool.acquire(device, 512 * 4, storage);
    let count = pool.acquire(device, 4, storage);

    let mut a_pack = vec![0u32; 3 * a.len()];
    let mut b_pack = vec![0u32; 3 * b.len()];
    for i in 0..a.len() {
        a_pack[i] = mul_mod((a.coeffs[i] % p as u64) as u32, fp.r, p);
        let e = a.exps_of(i)[0];
        a_pack[a.len() + i] = e as u32;
        a_pack[2 * a.len() + i] = (e >> 32) as u32;
    }
    for j in 0..b.len() {
        b_pack[j] = mul_mod((b.coeffs[j] % p as u64) as u32, fp.r, p);
        let e = b.exps_of(j)[0];
        b_pack[b.len() + j] = e as u32;
        b_pack[2 * b.len() + j] = (e >> 32) as u32;
    }
    queue.write_buffer(a_data.buffer(), 0, bytemuck::cast_slice(&a_pack));
    queue.write_buffer(b_data.buffer(), 0, bytemuck::cast_slice(&b_pack));
    queue.write_buffer(hist.buffer(), 0, &vec![0u8; 2048]);
    queue.write_buffer(count.buffer(), 0, &[0u8; 4]);

    let r2 = mul_mod(fp.r, fp.r, p);
    let base_params = PolyParams {
        len_a: a.len() as u32,
        len_b: b.len() as u32,
        pairs: pairs as u32,
        p,
        r2,
        rpow: fp.rpow,
        rnpow: fp.rnpow,
        c: fp.c,
        npow: fp.npow,
        r: fp.r,
        shift: 0,
        key_word: 0,
        pad0: 0,
        pad1: 0,
        pad2: 0,
        pad3: 0,
    };
    let make_ubo = |params: PolyParams| -> crate::GpuPooledBuffer {
        let ubo = pool.acquire_uniform(device, core::mem::size_of::<PolyParams>() as u64);
        queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));
        ubo
    };
    let make_bind = |keys: &wgpu::Buffer, out: &wgpu::Buffer, ubo: &crate::GpuPooledBuffer| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("zym-poly-bind"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: a_data.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: b_data.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: keys.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: out.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: compact.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: ubo.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: hist.buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: count.buffer().as_entire_binding(),
                },
            ],
        })
    };

    // Active-bit early exit: the packed output exponent (and therefore the
    // ordering key) only occupies `active_bits`; sorting the zero high bytes is
    // pure dispatch overhead. Compute the maximum output monomial from the
    // per-variable exponent sums, exactly as `pair_expand` does.
    let ma = a.max_per_var();
    let mb = b.max_per_var();
    let max_exps: Vec<u64> = ma.iter().zip(mb.iter()).map(|(x, y)| x + y).collect();
    let max_key = a.ctx.pack(&max_exps)[0];
    let active_bits = 64 - max_key.leading_zeros();
    let passes = ((active_bits + 7) / 8).clamp(1, 8);

    let pair_ubo = make_ubo(base_params);
    let pair_bg = make_bind(keys.buffer(), out.buffer(), &pair_ubo);
    let mut sort_uniforms: Vec<crate::GpuPooledBuffer> = Vec::new();
    let mut sort_bind_groups: Vec<wgpu::BindGroup> = Vec::new();
    for pass in 0..passes {
        let word = pass / 4;
        let byte = pass % 4;
        let ubo = make_ubo(PolyParams {
            shift: byte * 8,
            key_word: word,
            ..base_params
        });
        let bg = if pass % 2 == 0 {
            make_bind(keys.buffer(), out.buffer(), &ubo)
        } else {
            make_bind(out.buffer(), keys.buffer(), &ubo)
        };
        sort_uniforms.push(ubo);
        sort_bind_groups.push(bg);
    }
    let reduce_ubo = make_ubo(base_params);
    let reduce_bg = make_bind(keys.buffer(), out.buffer(), &reduce_ubo);

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zym-poly-encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("zym-poly-pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pair_pipeline);
        pass.set_bind_group(0, &pair_bg, &[]);
        pass.dispatch_workgroups((pairs as u64).div_ceil(64) as u32, 1, 1);
        for bg in sort_bind_groups.iter() {
            pass.set_pipeline(hist_pipeline);
            pass.set_bind_group(0, bg, &[]);
            pass.dispatch_workgroups((pairs as u64).div_ceil(256) as u32, 1, 1);
            pass.set_pipeline(prefix_pipeline);
            pass.set_bind_group(0, bg, &[]);
            pass.dispatch_workgroups(1, 1, 1);
            pass.set_pipeline(scatter_pipeline);
            pass.set_bind_group(0, bg, &[]);
            pass.dispatch_workgroups((pairs as u64).div_ceil(64) as u32, 1, 1);
        }
        pass.set_pipeline(reduce_pipeline);
        pass.set_bind_group(0, &reduce_bg, &[]);
        pass.dispatch_workgroups((pairs as u64).div_ceil(64) as u32, 1, 1);
    }

    let bytes_read = pairs * 3 * 4 + 4;
    let staging = pool.acquire_staging(device, bytes_read as u64);
    encoder.copy_buffer_to_buffer(
        compact.buffer(),
        0,
        staging.buffer(),
        0,
        (pairs * 12) as u64,
    );
    encoder.copy_buffer_to_buffer(count.buffer(), 0, staging.buffer(), (pairs * 12) as u64, 4);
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
    let all: &[u32] = bytemuck::cast_slice(&mapped);
    let count = (all[pairs * 3] as usize).min(pairs);
    let mut terms: Vec<(Vec<u64>, u64)> = Vec::with_capacity(count);
    for i in 0..count {
        let exp = vec![(all[i] as u64) | ((all[pairs + i] as u64) << 32)];
        let coeff = all[2 * pairs + i] as u64;
        if coeff != 0 {
            terms.push((exp, coeff));
        }
    }
    drop(mapped);
    staging.buffer().unmap();
    terms.zym_unstable_by(|x, y| zym_poly::monomial::monomial_cmp(&a.ctx, &x.0, &y.0).reverse());
    let m = Nmod::new(p as u64);
    let mut out_poly = NmodMPoly::with_capacity(a.ctx.clone(), m, terms.len());
    for (exp, coeff) in terms {
        out_poly.push_term(&exp, coeff);
    }
    out_poly.normalize();
    Ok(out_poly)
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

use zym_core::sort::ZymSort;
