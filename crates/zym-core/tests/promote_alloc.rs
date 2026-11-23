//! `promote_to_base` must be allocation-free after its first call.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use zym_core::{Arena, Coeff8, RegionKind};

struct CountingAllocator;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn promote_to_base_reuses_its_thread_local_scratch() {
    let arena = Arena::new(4);
    let x = arena.intern_sym(RegionKind::Scratch, arena.symbol("x"));
    let y = arena.intern_sym(RegionKind::Scratch, arena.symbol("y"));
    let one = arena.intern_int(RegionKind::Scratch, Coeff8::ONE);
    let sum = arena.add(RegionKind::Scratch, &[one, x, y]);
    let squared = arena.mul(RegionKind::Scratch, &[sum, sum]);
    let exponent = arena.int(RegionKind::Scratch, 3);
    let root = arena.pow(RegionKind::Scratch, squared, exponent);

    // Warm up the base intern table, the flat memo and every reusable buffer.
    let first = arena.promote_to_base(root);
    assert!(!first.is_scratch());
    assert_eq!(arena.promote_to_base(root), first);

    let before = ALLOCATIONS.load(Ordering::Relaxed);
    let second = arena.promote_to_base(root);
    let after = ALLOCATIONS.load(Ordering::Relaxed);

    assert_eq!(second, first);
    assert_eq!(
        after,
        before,
        "steady-state promote_to_base performed {} heap allocation(s)",
        after - before
    );
}
