//! Persistent, size-classed buffer pool.
//!
//! `DeviceBufferPool` caches `wgpu::Buffer`s by power-of-two size class and
//! usage flags; `CpuBufferPool` provides the same reuse semantics for the
//! headless CPU-emulated backend so the buffer-reuse gate is testable without a
//! GPU.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use wgpu::{Buffer, BufferUsages, Device};

const MIN_CLASS: u64 = 256;
const MAX_FREE_PER_CLASS: usize = 32;

#[inline]
pub fn size_class(size: u64) -> u64 {
    size.max(MIN_CLASS).next_power_of_two()
}

#[derive(Default)]
struct Inner {
    free: HashMap<(u64, u32), Vec<Buffer>>,
    created: usize,
    reused: usize,
}

/// Pool of `wgpu::Buffer`s keyed by `(size class, usage bits)`.
pub struct DeviceBufferPool {
    inner: Mutex<Inner>,
}

impl Default for DeviceBufferPool {
    fn default() -> Self {
        Self::new()
    }
}

impl DeviceBufferPool {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
        }
    }

    pub fn acquire(
        self: &Arc<Self>,
        device: &Device,
        size: u64,
        usage: BufferUsages,
    ) -> GpuPooledBuffer {
        let class = size_class(size);
        let key = (class, usage.bits());
        let mut inner = self.inner.lock().unwrap();
        if let Some(list) = inner.free.get_mut(&key) {
            if let Some(buffer) = list.pop() {
                inner.reused += 1;
                return GpuPooledBuffer {
                    pool: Arc::clone(self),
                    buffer: Some(buffer),
                    class,
                    usage,
                };
            }
        }
        inner.created += 1;
        let effective = if usage.intersects(BufferUsages::MAP_READ | BufferUsages::MAP_WRITE) {
            usage
        } else {
            usage | BufferUsages::COPY_DST | BufferUsages::COPY_SRC
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("zym-gpu pooled buffer"),
            size: class,
            usage: effective,
            mapped_at_creation: false,
        });
        GpuPooledBuffer {
            pool: Arc::clone(self),
            buffer: Some(buffer),
            class,
            usage,
        }
    }

    pub fn created(&self) -> usize {
        self.inner.lock().unwrap().created
    }

    pub fn reused(&self) -> usize {
        self.inner.lock().unwrap().reused
    }

    pub fn acquire_uniform(self: &Arc<Self>, device: &Device, size: u64) -> GpuPooledBuffer {
        self.acquire(device, size, BufferUsages::UNIFORM | BufferUsages::COPY_DST)
    }

    pub fn acquire_staging(self: &Arc<Self>, device: &Device, size: u64) -> GpuPooledBuffer {
        self.acquire(
            device,
            size,
            BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        )
    }

    fn release(&self, buffer: Buffer, class: u64, usage: BufferUsages) {
        let mut inner = self.inner.lock().unwrap();
        let list = inner.free.entry((class, usage.bits())).or_default();
        if list.len() < MAX_FREE_PER_CLASS {
            list.push(buffer);
        }
    }
}

/// RAII handle that returns its `wgpu::Buffer` to the pool on drop.
pub struct GpuPooledBuffer {
    pool: Arc<DeviceBufferPool>,
    buffer: Option<Buffer>,
    class: u64,
    usage: BufferUsages,
}

impl GpuPooledBuffer {
    pub fn buffer(&self) -> &Buffer {
        self.buffer
            .as_ref()
            .expect("pooled buffer already released")
    }

    /// Drops the underlying `wgpu::Buffer` instead of returning it to the
    /// pool.
    ///
    /// A readback failure (failed `map_async`, device loss, cancelled wait)
    /// leaves the buffer in an unknown state: it may still be referenced by an
    /// in-flight submission or a pending map. Recycling it would let the next
    /// dispatch write into memory the GPU is still using, so failure paths call
    /// this and allocate a fresh buffer next time.
    pub fn discard(&mut self) {
        self.buffer = None;
    }
}

impl Drop for GpuPooledBuffer {
    fn drop(&mut self) {
        if let Some(buffer) = self.buffer.take() {
            self.pool.release(buffer, self.class, self.usage);
        }
    }
}

#[derive(Default)]
struct CpuInner {
    free: HashMap<usize, Vec<Vec<u8>>>,
    created: AtomicUsize,
    reused: AtomicUsize,
}

/// CPU mirror of the device pool: reuses byte vectors by size class.
pub struct CpuBufferPool {
    inner: Mutex<CpuInner>,
}

impl Default for CpuBufferPool {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuBufferPool {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(CpuInner::default()),
        }
    }

    pub fn acquire(self: &Arc<Self>, size: usize) -> CpuPooledBuffer {
        let class = size_class(size as u64) as usize;
        let mut inner = self.inner.lock().unwrap();
        if let Some(list) = inner.free.get_mut(&class) {
            if let Some(bytes) = list.pop() {
                inner.reused.fetch_add(1, Ordering::Relaxed);
                return CpuPooledBuffer {
                    pool: Arc::clone(self),
                    bytes,
                    class,
                };
            }
        }
        inner.created.fetch_add(1, Ordering::Relaxed);
        CpuPooledBuffer {
            pool: Arc::clone(self),
            bytes: vec![0u8; class],
            class,
        }
    }

    pub fn created(&self) -> usize {
        self.inner.lock().unwrap().created.load(Ordering::Relaxed)
    }

    pub fn reused(&self) -> usize {
        self.inner.lock().unwrap().reused.load(Ordering::Relaxed)
    }
}

pub struct CpuPooledBuffer {
    pool: Arc<CpuBufferPool>,
    bytes: Vec<u8>,
    class: usize,
}

impl CpuPooledBuffer {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn as_bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes
    }
}

impl Drop for CpuPooledBuffer {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.bytes);
        bytes.iter_mut().for_each(|b| *b = 0);
        let mut inner = self.pool.inner.lock().unwrap();
        let list = inner.free.entry(self.class).or_default();
        if list.len() < MAX_FREE_PER_CLASS {
            list.push(bytes);
        }
    }
}

/// Unified pool facade used by the pipelines and the reuse test.
#[derive(Default)]
pub struct BufferPool {
    pub gpu: Arc<DeviceBufferPool>,
    pub cpu: Arc<CpuBufferPool>,
}

impl BufferPool {
    pub fn new() -> Self {
        Self {
            gpu: Arc::new(DeviceBufferPool::new()),
            cpu: Arc::new(CpuBufferPool::new()),
        }
    }

    pub fn created(&self) -> usize {
        self.gpu.created() + self.cpu.created()
    }

    pub fn reused(&self) -> usize {
        self.gpu.reused() + self.cpu.reused()
    }

    pub fn acquire_uniform(&self, device: &Device, size: u64) -> GpuPooledBuffer {
        self.gpu
            .acquire(device, size, BufferUsages::UNIFORM | BufferUsages::COPY_DST)
    }

    pub fn acquire_staging(&self, device: &Device, size: u64) -> GpuPooledBuffer {
        self.gpu.acquire(
            device,
            size,
            BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        )
    }
}
