//! Regression: a private (<= 8 shard) arena no longer eagerly reserves the
//! full 1024-slot chunk directory, and dropping a compact arena frees every
//! allocation it made.
//!
//! "Heap bytes before first use" is measured with a counting allocator. The
//! constructor still has to materialise the two mandatory `ZERO`/`ONE` nodes
//! (three chunk payloads, one per SoA column), so the directory claim is
//! stated separately: no allocation may be as large as an eagerly reserved
//! directory, and everything the constructor allocates below chunk-payload
//! scale must stay under 4 KiB.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};

use zym_core::{Arena, ChunkedVec, Coeff8, RegionKind};

struct CountingAlloc;

thread_local! {
    /// The counting allocator is process-wide, so recording is armed only on
    /// the thread running `measure`: allocations and frees performed by the
    /// test harness or a sibling test thread must not be attributed to the
    /// measured region.
    static TRACKING: Cell<bool> = const { Cell::new(false) };
}

fn tracking() -> bool {
    TRACKING.with(Cell::get)
}

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static SMALL_BYTES: AtomicUsize = AtomicUsize::new(0);
static EAGER_DIRS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicIsize = AtomicIsize::new(0);

/// Allocations at least this large are chunk payloads, not bookkeeping.
const CHUNK_PAYLOAD_FLOOR: usize = 256 * 1024;

/// Bytes of one eagerly reserved chunk directory: one pointer slot per
/// [`ChunkedVec`] chunk (`CAPACITY / SIZE` slots). The compact directory
/// starts at 16 slots instead.
fn eager_dir_bytes() -> usize {
    let chunks = ChunkedVec::<u8>::CAPACITY / ChunkedVec::<u8>::SIZE;
    chunks * std::mem::size_of::<*const ()>()
}

fn record_alloc(size: usize) {
    ALLOCS.fetch_add(1, Ordering::Relaxed);
    BYTES.fetch_add(size, Ordering::Relaxed);
    if size < CHUNK_PAYLOAD_FLOOR {
        SMALL_BYTES.fetch_add(size, Ordering::Relaxed);
    }
    if size == eager_dir_bytes() {
        EAGER_DIRS.fetch_add(1, Ordering::Relaxed);
    }
    LIVE.fetch_add(size as isize, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if tracking() && !ptr.is_null() {
            record_alloc(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if tracking() && !ptr.is_null() {
            record_alloc(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if tracking() {
            LIVE.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        }
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let out = System.realloc(ptr, layout, new_size);
        if tracking() && !out.is_null() {
            LIVE.fetch_add(
                new_size as isize - layout.size() as isize,
                Ordering::Relaxed,
            );
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(new_size, Ordering::Relaxed);
        }
        out
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// The counting allocator's counters are shared by the whole binary, so
/// measurements must not overlap with another test thread's measurement.
static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gate() -> std::sync::MutexGuard<'static, ()> {
    GATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs `f` with allocation accounting enabled and returns
/// `(allocations, bytes, bookkeeping bytes, eager directories, live delta)`.
fn measure<R>(f: impl FnOnce() -> R) -> (usize, usize, usize, usize, isize) {
    let live_before = LIVE.load(Ordering::Relaxed);
    ALLOCS.store(0, Ordering::Relaxed);
    BYTES.store(0, Ordering::Relaxed);
    SMALL_BYTES.store(0, Ordering::Relaxed);
    EAGER_DIRS.store(0, Ordering::Relaxed);
    TRACKING.with(|t| t.set(true));
    let out = f();
    TRACKING.with(|t| t.set(false));
    let live_after = LIVE.load(Ordering::Relaxed);
    std::hint::black_box(out);
    (
        ALLOCS.load(Ordering::Relaxed),
        BYTES.load(Ordering::Relaxed),
        SMALL_BYTES.load(Ordering::Relaxed),
        EAGER_DIRS.load(Ordering::Relaxed),
        live_after - live_before,
    )
}

#[test]
fn private_arena_construction_does_not_reserve_the_full_directory() {
    let _gate = gate();
    // Warm every lazily initialised runtime structure outside the measurement.
    drop(Arena::new(1));
    let dir = eager_dir_bytes();
    assert_eq!(dir, 8192, "one directory is 1024 pointer slots");

    let mut compact_bytes = Vec::new();
    for shards in 1..=8 {
        let (allocs, bytes, small, eager, _) = measure(|| Arena::new(shards));
        compact_bytes.push(bytes);
        assert_eq!(
            eager, 0,
            "Arena::new({shards}) still reserves a full {dir}-byte chunk directory"
        );
        assert!(
            small <= 4096,
            "Arena::new({shards}) allocated {small} bookkeeping bytes before first use"
        );
        assert!(
            allocs <= 40,
            "Arena::new({shards}) made {allocs} allocations"
        );
    }

    // The default multi-shard arena keeps its eager tables: the ten vectors of
    // the base and scratch regions reserve 1024 slots each.
    let (_, default_bytes, default_small, default_eager, _) = measure(|| Arena::new(16));
    assert_eq!(
        default_eager, 10,
        "the default arena no longer reserves its ten full directories"
    );
    assert!(default_small >= 9 * dir);
    assert!(
        default_bytes >= compact_bytes.iter().max().copied().unwrap() + 9 * dir,
        "private arenas do not save the directory bytes"
    );
}

/// The workload the leak test measures; also used to warm thread-local reuse
/// buffers so that only arena-owned allocations are accounted.
fn workload() {
    let arena = Arena::new(4);
    let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
    let one = arena.int(RegionKind::Base, 1);
    for k in 0..100 {
        std::hint::black_box(arena.intern_int(
            RegionKind::Base,
            Coeff8::from_i128(k as i128, &arena.base_big),
        ));
    }
    std::hint::black_box(arena.mul(RegionKind::Base, &[one, x]));
    // Materialise chunks past the initial 16-slot directory.
    let size = ChunkedVec::<Coeff8>::SIZE;
    arena.base.coeffs.set(19 * size + 1, Coeff8::ONE);
    drop(arena);
}

#[test]
fn dropping_a_compact_arena_frees_every_allocation() {
    let _gate = gate();
    workload();
    let (_, _, _, _, live) = measure(workload);
    assert_eq!(live, 0, "dropping a compact arena leaked {live} bytes");
}
