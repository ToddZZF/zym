//! wgpu context with a headless CPU-emulated fallback.
//!
//! Tries every backend and prefers a real hardware adapter over a software
//! rasterizer. If no device can be created (common in CI/headless
//! environments), the context switches to `Backend::Cpu`; every pipeline in
//! this crate has a CPU implementation mirroring the WGSL kernel semantics so
//! the equivalence tests are meaningful without a Vulkan/DX12 driver.
//!
//! Note that conformance-exempt drivers (Mesa's Dozen/D3D12 backend, for
//! example) only appear when the instance opts into
//! [`wgpu::InstanceFlags::ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER`]; wgpu-hal
//! hides them otherwise, which would leave a software rasterizer as the only
//! visible adapter on machines that do have a GPU.

use std::any::Any;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use crate::buffer_pool::BufferPool;

/// Returns `true` when the adapter is a software rasterizer rather than a
/// real GPU.
///
/// Vulkan reports software rasterizers as `DeviceType::Cpu` (llvmpipe,
/// lavapipe), but the GL/GLES backends have no device-type query at all and
/// report everything as `DeviceType::Other`. Fall back to matching the
/// well-known software renderer names in that case, otherwise Mesa's llvmpipe
/// would be mistaken for hardware and the dispatch heuristics would happily
/// offload work to it.
fn is_software_adapter(info: &wgpu::AdapterInfo) -> bool {
    if info.device_type == wgpu::DeviceType::Cpu {
        return true;
    }
    let name = info.name.to_ascii_lowercase();
    [
        "llvmpipe",
        "lavapipe",
        "softpipe",
        "warp",
        "software rasterizer",
        "software adapter",
    ]
    .iter()
    .any(|marker| name.contains(marker))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Gpu,
    Cpu,
}

#[derive(Clone, Debug)]
pub struct AdapterSummary {
    pub name: String,
    pub backend: String,
    pub device_type: String,
    pub fallback: bool,
}

pub struct GpuContext {
    pub backend: Backend,
    pub adapter: Option<AdapterSummary>,
    pub device: Option<wgpu::Device>,
    pub queue: Option<wgpu::Queue>,
    /// Whether the device was created with `wgpu::Features::SHADER_F64`.
    /// Only devices whose adapter advertises the feature request it, so an
    /// F64 shader on a downlevel adapter is a clean error instead of a panic
    /// or a pipeline-creation failure.
    pub shader_f64: bool,
    pub pool: BufferPool,
    /// Lazily built shader modules, bind-group layouts and compute pipelines,
    /// keyed by a static name. Warm dispatches then perform no shader
    /// compilation or pipeline creation at all.
    cache: Mutex<HashMap<&'static str, Arc<dyn Any + Send + Sync>>>,
}

impl GpuContext {
    /// Attempts to create a GPU context, falling back to CPU emulation.
    pub fn new() -> Self {
        match catch_unwind(AssertUnwindSafe(Self::try_gpu)) {
            Ok(Some(ctx)) => ctx,
            _ => Self::cpu(),
        }
    }

    /// Forces the CPU-emulated backend (used by deterministic tests).
    pub fn cpu() -> Self {
        Self {
            backend: Backend::Cpu,
            adapter: None,
            device: None,
            queue: None,
            shader_f64: false,
            pool: BufferPool::new(),
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn try_gpu() -> Option<Self> {
        // `ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER` keeps conformance-exempt
        // drivers visible. Without it wgpu-hal hides any adapter whose
        // `conformanceVersion` is 0.0.0.0 — that is exactly how Mesa's Dozen
        // (the D3D12 Vulkan driver used under WSL2) reports itself, so the
        // real GPU silently disappeared and only llvmpipe was left.
        let flags = wgpu::InstanceFlags::ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER;

        // The sparse-multiply pipeline needs 7 storage buffers; the baseline
        // WebGPU limit is 8, while downlevel defaults are lower.
        let descriptor = |features: wgpu::Features| wgpu::DeviceDescriptor {
            label: Some("zym-gpu device"),
            required_features: features,
            required_limits: wgpu::Limits {
                max_storage_buffers_per_shader_stage: 8,
                ..wgpu::Limits::downlevel_defaults()
            },
        };

        // Prefer the stable native backends over GL/ANGLE. `Backends::all()`
        // is still attempted last, satisfying the "try every backend" rule for
        // platforms where only one of these is available.
        let candidates = [
            wgpu::Backends::VULKAN,
            wgpu::Backends::METAL,
            wgpu::Backends::DX12,
            wgpu::Backends::GL,
        ];
        let mut software: Option<Self> = None;
        for backends in candidates {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends,
                flags,
                ..Default::default()
            });
            let mut adapters = instance.enumerate_adapters(backends);
            // Hardware adapters first: a software rasterizer exposed by one
            // backend must not shadow a real GPU exposed by another.
            adapters.zym_stable_by_key(|adapter| is_software_adapter(&adapter.get_info()) as u8);
            for adapter in adapters {
                let info = adapter.get_info();
                let software_adapter = is_software_adapter(&info);
                if software_adapter && software.is_some() {
                    continue;
                }
                let shader_f64 = adapter.features().contains(wgpu::Features::SHADER_F64);
                let mut required = wgpu::Features::empty();
                if shader_f64 {
                    required |= wgpu::Features::SHADER_F64;
                }
                let Ok((device, queue)) =
                    pollster::block_on(adapter.request_device(&descriptor(required), None))
                else {
                    continue;
                };
                let ctx = Self {
                    backend: Backend::Gpu,
                    adapter: Some(AdapterSummary {
                        name: info.name.clone(),
                        backend: format!("{:?}", info.backend),
                        device_type: format!("{:?}", info.device_type),
                        fallback: software_adapter,
                    }),
                    device: Some(device),
                    queue: Some(queue),
                    shader_f64,
                    pool: BufferPool::new(),
                    cache: Mutex::new(HashMap::new()),
                };
                if !software_adapter {
                    return Some(ctx);
                }
                software.get_or_insert(ctx);
            }
        }
        // Last resort: one instance with every backend enabled, in case a
        // platform exposes an adapter through a combination that the
        // per-backend instances above missed.
        if software.is_none() {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::all(),
                flags,
                ..Default::default()
            });
            let opts = wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            };
            if let Some(adapter) = pollster::block_on(instance.request_adapter(&opts)) {
                let info = adapter.get_info();
                let shader_f64 = adapter.features().contains(wgpu::Features::SHADER_F64);
                let mut required = wgpu::Features::empty();
                if shader_f64 {
                    required |= wgpu::Features::SHADER_F64;
                }
                if let Ok((device, queue)) =
                    pollster::block_on(adapter.request_device(&descriptor(required), None))
                {
                    let software_adapter = is_software_adapter(&info);
                    software = Some(Self {
                        backend: Backend::Gpu,
                        adapter: Some(AdapterSummary {
                            name: info.name.clone(),
                            backend: format!("{:?}", info.backend),
                            device_type: format!("{:?}", info.device_type),
                            fallback: software_adapter,
                        }),
                        device: Some(device),
                        queue: Some(queue),
                        shader_f64,
                        pool: BufferPool::new(),
                        cache: Mutex::new(HashMap::new()),
                    });
                }
            }
        }
        software
    }

    #[inline]
    pub fn is_gpu(&self) -> bool {
        self.backend == Backend::Gpu
    }

    /// Whether the selected adapter is a real hardware device. Software
    /// rasterizers (llvmpipe, WARP) report `DeviceType::Cpu`; for small or
    /// bandwidth-bound kernels they are slower than the CPU router, so
    /// latency-sensitive dispatch sites gate on this instead of [`is_gpu`].
    #[inline]
    pub fn is_hardware(&self) -> bool {
        self.is_gpu() && self.adapter.as_ref().is_some_and(|a| !a.fallback)
    }

    /// Whether the live device supports `f64` shader arithmetic.
    ///
    /// `false` on the CPU-emulated backend and on adapters without
    /// `wgpu::Features::SHADER_F64`; callers that need an F64 pipeline turn
    /// that into [`crate::Error`] instead of panicking inside wgpu.
    #[inline]
    pub fn supports_shader_f64(&self) -> bool {
        self.shader_f64
    }

    #[inline]
    pub fn device(&self) -> Option<&wgpu::Device> {
        self.device.as_ref()
    }

    #[inline]
    pub fn queue(&self) -> Option<&wgpu::Queue> {
        self.queue.as_ref()
    }

    /// Returns a lazily built, process-wide-for-this-context resource.
    ///
    /// `build` runs at most once per key; subsequent calls return the cached
    /// value. The returned `Arc` keeps a pipeline bundle alive for the
    /// duration of a dispatch.
    pub fn cached<T, F>(&self, key: &'static str, build: F) -> Option<Arc<T>>
    where
        T: Any + Send + Sync,
        F: FnOnce(&wgpu::Device) -> T,
    {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(value) = cache.get(key) {
            return value.clone().downcast::<T>().ok();
        }
        let device = self.device.as_ref()?;
        let value = Arc::new(build(device));
        cache.insert(key, value.clone());
        Some(value)
    }

    /// Creates a compute pipeline from embedded WGSL source.
    pub fn compute_pipeline(
        &self,
        label: &str,
        wgsl: &str,
        entry: &str,
        bind_group_layouts: &[&wgpu::BindGroupLayout],
    ) -> Option<(wgpu::ShaderModule, wgpu::ComputePipeline)> {
        let device = self.device.as_ref()?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts,
            push_constant_ranges: &[],
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            module: &module,
            entry_point: entry,
            compilation_options: Default::default(),
        });
        Some((module, pipeline))
    }
}

impl Default for GpuContext {
    fn default() -> Self {
        Self::new()
    }
}

use zym_core::sort::ZymSort;
