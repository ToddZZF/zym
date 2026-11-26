//! Tier-2 execution: compile the emitted WGSL once into a
//! `wgpu::ComputePipeline` and reuse pooled buffers for every dispatch.
//!
//! Dispatch discipline (mirrors `zym-gpu`):
//!
//! * one `CommandEncoder`, one `queue.submit`;
//! * `DeviceBufferPool` buffers for inputs, outputs, uniforms and staging;
//! * a single mapped staging readback per call;
//! * automatic CPU fallback on software adapters or when
//!   `n_pts < GPU_EVAL_MIN_PTS`.

use std::sync::mpsc;

use bytemuck::{Pod, Zeroable};
use zym_core::coeff::fp30::FourierPrime;
use zym_gpu::GpuContext;

use crate::eval_batch_f32_reference;
use crate::interp::eval_fp30;
use crate::ir::FlatProgram;
use crate::simd_eval;
use crate::wgsl_codegen::{emit_wgsl, WgslProfile};
use crate::{JitError, GPU_EVAL_MIN_PTS};

/// `FpCtx` uniform payload (8 x u32, 32 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct FpCtxUniform {
    pub p: u32,
    pub c: u32,
    pub npow: u32,
    pub rpow: u32,
    pub r: u32,
    pub rnpow: u32,
    /// `2^(2*rpow) mod p`, used by `frep()` in the shader.
    pub r2: u32,
    pub pad: u32,
}

impl FpCtxUniform {
    pub fn new(fp: &FourierPrime) -> Self {
        let r2 = ((1u64 << (2 * fp.rpow)) % fp.p as u64) as u32;
        Self {
            p: fp.p,
            c: fp.c,
            npow: fp.npow,
            rpow: fp.rpow,
            r: fp.r,
            rnpow: fp.rnpow,
            r2,
            pad: 0,
        }
    }
}

const _: () = assert!(std::mem::size_of::<FpCtxUniform>() == 32);

/// Uniform block: `{ n_pts, n_inputs, n_outputs, _pad } + FpCtx` (48 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct EvalParams {
    pub n_pts: u32,
    pub n_inputs: u32,
    pub n_outputs: u32,
    pub pad0: u32,
    pub fp: FpCtxUniform,
}

const _: () = assert!(std::mem::size_of::<EvalParams>() == 48);
const _: () = assert!(std::mem::size_of::<EvalParams>() % 16 == 0);

/// A compiled Tier-2 evaluator: shader text plus (on real devices) a reusable
/// compute pipeline and bind-group layout.
pub struct CompiledGpuEval {
    program: FlatProgram,
    profile: WgslProfile,
    shader: String,
    pipeline: Option<std::sync::Arc<wgpu::ComputePipeline>>,
    bgl: Option<std::sync::Arc<wgpu::BindGroupLayout>>,
}

impl std::fmt::Debug for CompiledGpuEval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompiledGpuEval")
            .field("profile", &self.profile)
            .field("pipeline", &self.pipeline.is_some())
            .field("shader_len", &self.shader.len())
            .finish()
    }
}

impl CompiledGpuEval {
    /// Emits the shader and builds the pipeline (when a device is present).
    pub fn new(
        ctx: &GpuContext,
        program: &FlatProgram,
        profile: WgslProfile,
    ) -> Result<Self, JitError> {
        if program.n_params > 0 {
            // The shader binds `param_vals` at `@binding(3)`; the pipeline below
            // only declares bindings 0..=2. Scalar sweeps belong to the CPU
            // multi-output kernels (`eval_multi_*_into`) rather than a silently
            // wrong GPU evaluation.
            return Err(JitError::UnsupportedOp {
                op: "scalar params on the GPU tier",
            });
        }
        let shader = emit_wgsl(program, profile)?;
        let (pipeline, bgl) = match ctx.device() {
            Some(device) => {
                let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("zym-jit-eval-bgl"),
                    entries: &[
                        storage_entry(0, true),
                        storage_entry(1, false),
                        uniform_entry(2),
                    ],
                });
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("zym-jit-eval"),
                    bind_group_layouts: &[&bgl],
                    push_constant_ranges: &[],
                });
                let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("zym-jit-eval"),
                    source: wgpu::ShaderSource::Wgsl(shader.as_str().into()),
                });
                let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("zym-jit-eval"),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: "main",
                    compilation_options: Default::default(),
                });
                (
                    Some(std::sync::Arc::new(pipeline)),
                    Some(std::sync::Arc::new(bgl)),
                )
            }
            None => (None, None),
        };
        Ok(Self {
            program: program.clone(),
            profile,
            shader,
            pipeline,
            bgl,
        })
    }

    pub fn shader(&self) -> &str {
        &self.shader
    }

    pub fn profile(&self) -> WgslProfile {
        self.profile
    }

    pub fn program(&self) -> &FlatProgram {
        &self.program
    }

    /// Reuses the compiled WGSL pipeline/shader with a new `FlatProgram`.
    ///
    /// The skeleton cache only calls this for programs with the same
    /// instruction shape (same skeleton key), so the shader text and pipeline
    /// stay valid; only the constant pool changes.
    pub fn with_program(&self, program: FlatProgram) -> Self {
        Self {
            program,
            profile: self.profile,
            shader: self.shader.clone(),
            pipeline: self.pipeline.clone(),
            bgl: self.bgl.clone(),
        }
    }

    /// Evaluates `f64` SoA columns. Falls back to the CPU when the adapter is
    /// software, the batch is small, or no device exists.
    pub fn eval_f64(
        &self,
        ctx: &GpuContext,
        inputs: &[&[f64]],
        outputs: &mut [&mut [f64]],
    ) -> Result<(), JitError> {
        self.program.validate()?;
        if inputs.len() != self.program.n_inputs {
            return Err(JitError::InputMismatch {
                expected: self.program.n_inputs,
                got: inputs.len(),
            });
        }
        if outputs.len() != self.program.output_slots.len() {
            return Err(JitError::OutputMismatch {
                expected: self.program.output_slots.len(),
                got: outputs.len(),
            });
        }
        let n_pts = inputs.first().map(|c| c.len()).unwrap_or(0);
        for (i, c) in inputs.iter().enumerate() {
            if c.len() != n_pts {
                return Err(JitError::ColumnLength {
                    column: i,
                    expected: n_pts,
                    got: c.len(),
                });
            }
        }
        for (i, c) in outputs.iter().enumerate() {
            if c.len() != n_pts {
                return Err(JitError::ColumnLength {
                    column: i,
                    expected: n_pts,
                    got: c.len(),
                });
            }
        }
        if n_pts == 0 {
            return Ok(());
        }
        let gpu = self.pipeline.is_some()
            && self.bgl.is_some()
            && ctx.is_hardware()
            && n_pts >= GPU_EVAL_MIN_PTS;
        if !gpu {
            return self.cpu_f64(inputs, outputs, n_pts);
        }
        match self.profile {
            WgslProfile::F32 => {
                let mut in_f32: Vec<f32> = vec![0.0; self.program.n_inputs * n_pts];
                for (v, col) in inputs.iter().enumerate() {
                    for (p, &x) in col.iter().enumerate() {
                        in_f32[v * n_pts + p] = x as f32;
                    }
                }
                let bytes = dispatch(
                    ctx,
                    self,
                    bytemuck::cast_slice(&in_f32),
                    (self.program.output_slots.len() * n_pts * 4) as u64,
                    n_pts,
                    self.params(n_pts),
                )?;
                let out: &[f32] = bytemuck::cast_slice(&bytes);
                for (o, col) in outputs.iter_mut().enumerate() {
                    for (p, dst) in col.iter_mut().enumerate() {
                        *dst = out[o * n_pts + p] as f64;
                    }
                }
            }
            WgslProfile::F64 => {
                let mut in_f64: Vec<f64> = vec![0.0; self.program.n_inputs * n_pts];
                for (v, col) in inputs.iter().enumerate() {
                    in_f64[v * n_pts..(v + 1) * n_pts].copy_from_slice(col);
                }
                let bytes = dispatch(
                    ctx,
                    self,
                    bytemuck::cast_slice(&in_f64),
                    (self.program.output_slots.len() * n_pts * 8) as u64,
                    n_pts,
                    self.params(n_pts),
                )?;
                let out: &[f64] = bytemuck::cast_slice(&bytes);
                for (o, col) in outputs.iter_mut().enumerate() {
                    col.copy_from_slice(&out[o * n_pts..(o + 1) * n_pts]);
                }
            }
            WgslProfile::Fp30(_) => {
                // Integer-only domain: use `eval_fp30` with u32 columns.
                let mut iv: Vec<u32> = vec![0; self.program.n_inputs * n_pts];
                for (v, col) in inputs.iter().enumerate() {
                    for (p, &x) in col.iter().enumerate() {
                        iv[v * n_pts + p] = x as i64 as u32;
                    }
                }
                let mut ov: Vec<u32> = vec![0; self.program.output_slots.len() * n_pts];
                self.eval_fp30(ctx, &iv, &mut ov, n_pts)?;
                for (o, col) in outputs.iter_mut().enumerate() {
                    for (p, dst) in col.iter_mut().enumerate() {
                        *dst = ov[o * n_pts + p] as f64;
                    }
                }
            }
        }
        Ok(())
    }

    fn cpu_f64(
        &self,
        inputs: &[&[f64]],
        outputs: &mut [&mut [f64]],
        n_pts: usize,
    ) -> Result<(), JitError> {
        if matches!(self.profile, WgslProfile::F32) {
            let mut in_f32: Vec<f32> = vec![0.0; inputs.len() * n_pts];
            for (v, col) in inputs.iter().enumerate() {
                for (p, &x) in col.iter().enumerate() {
                    in_f32[v * n_pts + p] = x as f32;
                }
            }
            let mut out_f32: Vec<f32> = vec![0.0; outputs.len() * n_pts];
            {
                let cols_in: Vec<&[f32]> = in_f32.chunks(n_pts).collect();
                let mut cols_out: Vec<&mut [f32]> = out_f32.chunks_mut(n_pts).collect();
                eval_batch_f32_reference(&self.program, &cols_in, &mut cols_out)?;
            }
            for (o, col) in outputs.iter_mut().enumerate() {
                for (p, dst) in col.iter_mut().enumerate() {
                    *dst = out_f32[o * n_pts + p] as f64;
                }
            }
            return Ok(());
        }
        simd_eval::eval_batch(&self.program, inputs, outputs)
    }

    /// Evaluates exact modular SoA columns. `inputs`/`outputs` are canonical
    /// residues, flattened as `value[column * n_pts + point]`.
    pub fn eval_fp30(
        &self,
        ctx: &GpuContext,
        inputs: &[u32],
        outputs: &mut [u32],
        n_pts: usize,
    ) -> Result<(), JitError> {
        let WgslProfile::Fp30(fp) = self.profile else {
            return Err(JitError::UnsupportedOp {
                op: "eval_fp30 requires the Fp30 profile",
            });
        };
        self.program.validate()?;
        if inputs.len() != self.program.n_inputs * n_pts {
            return Err(JitError::InputMismatch {
                expected: self.program.n_inputs * n_pts,
                got: inputs.len(),
            });
        }
        if outputs.len() != self.program.output_slots.len() * n_pts {
            return Err(JitError::OutputMismatch {
                expected: self.program.output_slots.len() * n_pts,
                got: outputs.len(),
            });
        }
        if n_pts == 0 {
            return Ok(());
        }
        let gpu = self.pipeline.is_some()
            && self.bgl.is_some()
            && ctx.is_hardware()
            && n_pts >= GPU_EVAL_MIN_PTS;
        if gpu {
            let mut params = self.params(n_pts);
            params.fp = FpCtxUniform::new(&fp);
            let bytes = dispatch(
                ctx,
                self,
                bytemuck::cast_slice(inputs),
                (outputs.len() * 4) as u64,
                n_pts,
                params,
            )?;
            let out: &[u32] = bytemuck::cast_slice(&bytes);
            outputs.copy_from_slice(&out[..outputs.len()]);
            return Ok(());
        }
        // CPU fallback: exact Montgomery evaluation.
        let mut scratch = vec![0u32; self.program.scratch_len()];
        let mut point_in = vec![0u32; self.program.n_inputs];
        let mut point_out = vec![0u32; self.program.output_slots.len()];
        for p in 0..n_pts {
            for v in 0..self.program.n_inputs {
                point_in[v] = inputs[v * n_pts + p];
            }
            eval_fp30(&self.program, &point_in, &mut point_out, &mut scratch, &fp)?;
            for (o, &value) in point_out.iter().enumerate() {
                outputs[o * n_pts + p] = value;
            }
        }
        Ok(())
    }

    fn params(&self, n_pts: usize) -> EvalParams {
        EvalParams {
            n_pts: n_pts as u32,
            n_inputs: self.program.n_inputs as u32,
            n_outputs: self.program.output_slots.len() as u32,
            pad0: 0,
            fp: FpCtxUniform::default(),
        }
    }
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

/// Single-encoder dispatch + single readback.
fn dispatch(
    ctx: &GpuContext,
    eval: &CompiledGpuEval,
    input_bytes: &[u8],
    output_bytes: u64,
    n_pts: usize,
    params: EvalParams,
) -> Result<Vec<u8>, JitError> {
    let device = ctx.device().ok_or(JitError::GpuUnavailable)?;
    let queue = ctx.queue().ok_or(JitError::GpuUnavailable)?;
    let pipeline = eval.pipeline.as_ref().ok_or(JitError::GpuUnavailable)?;
    let bgl = eval.bgl.as_ref().ok_or(JitError::GpuUnavailable)?;
    let pool = std::sync::Arc::clone(&ctx.pool.gpu);

    let in_bytes = input_bytes.len().max(4) as u64;
    let out_bytes = output_bytes.max(4);
    let in_buf = pool.acquire(
        device,
        in_bytes,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    );
    let out_buf = pool.acquire(
        device,
        out_bytes,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    );
    let ubo = pool.acquire_uniform(device, std::mem::size_of::<EvalParams>() as u64);
    if !input_bytes.is_empty() {
        queue.write_buffer(in_buf.buffer(), 0, input_bytes);
    }
    queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("zym-jit-eval-bg"),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(in_buf.buffer().as_entire_buffer_binding()),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Buffer(
                    out_buf.buffer().as_entire_buffer_binding(),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(ubo.buffer().as_entire_buffer_binding()),
            },
        ],
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zym-jit-eval-encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("zym-jit-eval-pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        let groups = (n_pts as u64).div_ceil(256);
        if groups <= 65_535 {
            pass.dispatch_workgroups(groups as u32, 1, 1);
        } else {
            let x = 65_535u32;
            let y = groups.div_ceil(x as u64) as u32;
            pass.dispatch_workgroups(x, y, 1);
        }
    }

    let staging = pool.acquire_staging(device, out_bytes);
    encoder.copy_buffer_to_buffer(out_buf.buffer(), 0, staging.buffer(), 0, out_bytes);
    queue.submit(Some(encoder.finish()));

    let slice = staging.buffer().slice(..out_bytes);
    let (tx, rx) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv()
        .map_err(|e| JitError::Gpu(e.to_string()))?
        .map_err(|e| JitError::Gpu(e.to_string()))?;
    let mapped = slice.get_mapped_range();
    let out = mapped[..out_bytes as usize].to_vec();
    drop(mapped);
    staging.buffer().unmap();
    Ok(out)
}
