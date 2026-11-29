//! Tier-2 execution: compile the emitted WGSL once into a
//! `wgpu::ComputePipeline` and reuse pooled buffers for every dispatch.
//!
//! Dispatch discipline (mirrors `zym-gpu`):
//!
//! * one `CommandEncoder`, one `queue.submit`;
//! * `DeviceBufferPool` buffers for inputs, outputs, constants, uniforms and
//!   staging;
//! * constants travel in a runtime storage buffer, so the compiled pipeline is
//!   keyed by the instruction shape only and isomorphic programmes with
//!   different literal values can share it;
//! * a single mapped staging readback per call;
//! * automatic CPU fallback on software adapters or when
//!   `n_pts < GPU_EVAL_MIN_PTS`.

use std::sync::mpsc;

use bytemuck::{Pod, Zeroable};
use zym_core::coeff::fp30::FourierPrime;
use zym_gpu::buffer_pool::GpuPooledBuffer;
use zym_gpu::GpuContext;

use crate::eval_batch_f32_reference;
use crate::interp::eval_fp30;
use crate::ir::FlatProgram;
use crate::simd_eval;
use crate::wgsl_codegen::{emit_wgsl_device, WgslProfile};
use crate::{JitError, GPU_EVAL_MIN_PTS};

/// WGSL `@workgroup_size(256)`.
pub const GPU_WORKGROUP_SIZE: u64 = 256;
/// Maximum dispatch count along one axis (WebGPU limit).
pub const GPU_MAX_DISPATCH: u32 = 65_535;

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

/// Dispatch grid for `n_pts` points.
///
/// The shader flattens `gid.x + gid.y * (65535 * 256)`, so a 2-D dispatch
/// covers every point exactly once. Returns `None` when the point count needs
/// more than `65535 * 65535` workgroups (the largest WebGPU grid).
pub fn dispatch_grid(n_pts: usize) -> Option<(u32, u32)> {
    let groups = (n_pts as u64).div_ceil(GPU_WORKGROUP_SIZE);
    if groups <= GPU_MAX_DISPATCH as u64 {
        return Some((groups as u32, 1));
    }
    let y = groups.div_ceil(GPU_MAX_DISPATCH as u64);
    if y > GPU_MAX_DISPATCH as u64 {
        return None;
    }
    Some((GPU_MAX_DISPATCH, y as u32))
}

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
            // The shader binds `param_vals` at `@binding(3)`; the device
            // pipeline below only declares the constant/status layout. Scalar
            // sweeps belong to the CPU multi-output kernels
            // (`eval_multi_*_into`) rather than a silently wrong GPU
            // evaluation.
            return Err(JitError::UnsupportedOp {
                op: "scalar params on the GPU tier",
            });
        }
        if matches!(profile, WgslProfile::F64)
            && ctx.device().is_some()
            && !ctx.supports_shader_f64()
        {
            // Requesting an F64 pipeline on a downlevel adapter must be a
            // clean error, never a panic or a device-loss abort.
            return Err(JitError::UnsupportedOp {
                op: "F64 GPU pipeline requires the adapter SHADER_F64 feature",
            });
        }
        let shader = emit_wgsl_device(program, profile)?;
        let (pipeline, bgl) = match ctx.device() {
            Some(device) => {
                let mut entries = vec![
                    storage_entry(0, true),
                    storage_entry(1, false),
                    uniform_entry(2),
                    storage_entry(4, true),
                ];
                if profile.is_modular() {
                    entries.push(storage_entry(5, false));
                }
                let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("zym-jit-eval-bgl"),
                    entries: &entries,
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
                // Pipeline creation is the first point where an adapter can
                // reject an otherwise-naga-valid shader (for example the
                // dzn/WSL D3D12 driver advertises SHADER_F64 but fails to
                // allocate an F64 pipeline). Capture the validation error so
                // callers get `JitError` instead of a wgpu panic.
                device.push_error_scope(wgpu::ErrorFilter::Validation);
                let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("zym-jit-eval"),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: "main",
                    compilation_options: Default::default(),
                });
                if let Some(err) = block_on_device(device, device.pop_error_scope()) {
                    return Err(JitError::Gpu(format!(
                        "compute pipeline creation failed: {err}"
                    )));
                }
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
    /// instruction shape (same skeleton key). Numeric literals are read from
    /// the `const_vals` storage buffer at dispatch time, so a different
    /// constant pool can never evaluate stale values.
    pub fn with_program(&self, program: FlatProgram) -> Self {
        debug_assert_eq!(
            program.instrs, self.program.instrs,
            "with_program requires an identical instruction stream"
        );
        debug_assert_eq!(program.num_slots, self.program.num_slots);
        debug_assert_eq!(program.output_slots.len(), self.program.output_slots.len());
        Self {
            program,
            profile: self.profile,
            shader: self.shader.clone(),
            pipeline: self.pipeline.clone(),
            bgl: self.bgl.clone(),
        }
    }

    /// Serializes this program's constants for the shader's `const_vals`
    /// array, in the profile's element type.
    fn const_bytes(&self) -> Vec<u8> {
        match self.profile {
            WgslProfile::F32 => self
                .program
                .consts
                .iter()
                .flat_map(|&v| (v as f32).to_ne_bytes())
                .collect(),
            WgslProfile::F64 => self
                .program
                .consts
                .iter()
                .flat_map(|v| v.to_ne_bytes())
                .collect(),
            WgslProfile::Fp30(_) => self
                .program
                .fp30_consts
                .iter()
                .flat_map(|v| v.to_ne_bytes())
                .collect(),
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
        // Constant-only programmes take their point count from the outputs.
        let n_pts = inputs
            .iter()
            .map(|c| c.len())
            .chain(outputs.iter().map(|c| c.len()))
            .max()
            .unwrap_or(0);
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

/// Minimal executor for wgpu's error-scope future (no `pollster` dependency).
fn block_on_device<F: std::future::Future>(device: &wgpu::Device, future: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    const VTABLE: RawWakerVTable =
        RawWakerVTable::new(|p| RawWaker::new(p, &VTABLE), |_| {}, |_| {}, |_| {});
    // SAFETY: the vtable functions neither read nor free the data pointer.
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => {
                device.poll(wgpu::Maintain::Poll);
                std::thread::yield_now();
            }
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

/// Maps a pooled buffer and copies `len` bytes out.
///
/// On failure the buffer is discarded (never recycled): a failed or cancelled
/// map may leave it in use by an in-flight submission.
fn read_back(
    device: &wgpu::Device,
    buffer: &mut GpuPooledBuffer,
    len: u64,
) -> Result<Vec<u8>, JitError> {
    let result = {
        let slice = buffer.buffer().slice(..len);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::Maintain::Wait);
        match rx.recv() {
            Ok(Ok(())) => {
                // `map_async` succeeded; the mapped range is valid until
                // `unmap`.
                let range = slice.get_mapped_range();
                let out = range[..len as usize].to_vec();
                drop(range);
                buffer.buffer().unmap();
                Ok(out)
            }
            Ok(Err(e)) => Err(e.to_string()),
            Err(e) => Err(e.to_string()),
        }
    };
    match result {
        Ok(out) => Ok(out),
        Err(e) => {
            // Never recycle a buffer whose map failed: it may still be in
            // flight or hold a pending map.
            buffer.discard();
            Err(JitError::Gpu(e))
        }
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

    let (grid_x, grid_y) = dispatch_grid(n_pts).ok_or(JitError::TooLarge {
        what: "GPU dispatch groups",
        count: n_pts.div_ceil(GPU_WORKGROUP_SIZE as usize),
    })?;
    if grid_x == 0 {
        return Ok(Vec::new());
    }

    let const_bytes = eval.const_bytes();
    let in_bytes = input_bytes.len().max(4) as u64;
    let out_bytes = output_bytes.max(4);
    let const_size = const_bytes.len().max(4) as u64;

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
    let const_buf = pool.acquire(
        device,
        const_size,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    );
    let ubo = pool.acquire_uniform(device, std::mem::size_of::<EvalParams>() as u64);
    if !input_bytes.is_empty() {
        queue.write_buffer(in_buf.buffer(), 0, input_bytes);
    }
    if !const_bytes.is_empty() {
        queue.write_buffer(const_buf.buffer(), 0, &const_bytes);
    }
    queue.write_buffer(ubo.buffer(), 0, bytemuck::bytes_of(&params));

    let with_status = eval.profile.is_modular();
    let status_buf = with_status.then(|| {
        let buf = pool.acquire(
            device,
            4,
            wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
        );
        queue.write_buffer(buf.buffer(), 0, &0u32.to_ne_bytes());
        buf
    });

    let mut entries = vec![
        wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(in_buf.buffer().as_entire_buffer_binding()),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::Buffer(out_buf.buffer().as_entire_buffer_binding()),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::Buffer(ubo.buffer().as_entire_buffer_binding()),
        },
        wgpu::BindGroupEntry {
            binding: 4,
            resource: wgpu::BindingResource::Buffer(const_buf.buffer().as_entire_buffer_binding()),
        },
    ];
    if let Some(status) = status_buf.as_ref() {
        entries.push(wgpu::BindGroupEntry {
            binding: 5,
            resource: wgpu::BindingResource::Buffer(status.buffer().as_entire_buffer_binding()),
        });
    }

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("zym-jit-eval-bg"),
        layout: bgl,
        entries: &entries,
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
        pass.dispatch_workgroups(grid_x, grid_y, 1);
    }

    let mut staging = pool.acquire_staging(device, out_bytes);
    encoder.copy_buffer_to_buffer(out_buf.buffer(), 0, staging.buffer(), 0, out_bytes);
    let mut status_staging = status_buf.as_ref().map(|_| pool.acquire_staging(device, 4));
    if let (Some(status), Some(status_staging)) = (status_buf.as_ref(), status_staging.as_mut()) {
        encoder.copy_buffer_to_buffer(status.buffer(), 0, status_staging.buffer(), 0, 4);
    }
    queue.submit(Some(encoder.finish()));

    if let Some(status_staging) = status_staging.as_mut() {
        let flag = read_back(device, status_staging, 4)?;
        let flag = u32::from_ne_bytes(flag[..4].try_into().expect("4-byte status"));
        if flag != 0 {
            // Match `interp::eval_fp30`: a zero divisor is an error even
            // though the modular result `0` is representable.
            staging.discard();
            return Err(JitError::DivisionByZero);
        }
    }
    read_back(device, &mut staging, out_bytes)
}
