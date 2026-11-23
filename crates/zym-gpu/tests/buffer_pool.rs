//! Persistent buffer pool reuse. On a GPU, 50 consecutive single-encoder
//! convolutions (N > 2048, with outer DIT stages and a pointwise multiply)
//! must not allocate any new pooled buffers after the first iteration. In
//! headless CPU-emulation mode the same reuse semantics are checked on virtual
//! buffers.

use zym_gpu::buffer_pool::CpuPooledBuffer;
use zym_gpu::{batch_convolution, GpuContext};
use zym_poly::fft::primes::NttPrime30;

#[test]
fn buffer_pool_allocates_nothing_after_warmup() {
    let ctx = GpuContext::new();
    if ctx.is_gpu() {
        let prime = NttPrime30::by_p(469_762_049).unwrap();
        let n = 4096usize;
        let mut a = vec![0u32; n];
        let mut b = vec![0u32; n];
        let mut created_after_first = 0usize;
        for iteration in 0..50 {
            // Delta inputs: the cyclic convolution is 2 * delta.
            a.fill(0);
            a[0] = 1;
            b.fill(0);
            b[0] = 2;
            let out = batch_convolution(&ctx, prime, 1, n, &a, &b).unwrap();
            assert_eq!(out[0], 2, "convolution result at iteration {iteration}");
            assert!(out[1..].iter().all(|&x| x == 0));
            if iteration == 0 {
                created_after_first = ctx.pool.created();
                assert!(created_after_first > 0, "the pipeline must use the pool");
            } else {
                assert_eq!(
                    ctx.pool.created(),
                    created_after_first,
                    "new pool buffers allocated at iteration {iteration}"
                );
            }
        }
        assert!(ctx.pool.reused() > 0);
    } else {
        let sizes = [64usize * 65_536 * 4, 65_536 * 4, 2048 * 4, 256];
        let mut created_after_first = 0usize;
        for iteration in 0..50 {
            let mut leases: Vec<CpuPooledBuffer> = Vec::new();
            for _ in 0..2 {
                for &size in &sizes {
                    leases.push(ctx.pool.cpu.acquire(size));
                }
            }
            drop(leases);
            if iteration == 0 {
                created_after_first = ctx.pool.created();
                assert!(created_after_first > 0);
            } else {
                assert_eq!(ctx.pool.created(), created_after_first);
            }
        }
        assert!(ctx.pool.reused() > 0);
    }
}
