//! Batch C5: the compiled Newton hot loop performs zero heap allocations.
//!
//! This lives in its own integration-test binary so the global allocation
//! counter is not polluted by other tests running concurrently.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use zym_circuit::{DcSimdMode, DcSolveConfig, NonlinearDcPlan, NonlinearNetlist, GND};

struct CountingAllocator;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ACTIVE.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if ACTIVE.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        System.alloc_zeroed(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if ACTIVE.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        System.realloc(ptr, layout, new_size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

fn ladder(stages: usize) -> NonlinearNetlist {
    let mut net = NonlinearNetlist::new();
    let vdd = net.node("vdd");
    let p_vdd = net.param("vdd");
    net.add_vsrc(vdd, GND, p_vdd);
    let mut prev = vdd;
    for _ in 0..stages {
        let node = net.add_node();
        net.add_resistor(prev, node, 25.0);
        net.add_diode(node, GND, 1e-13, 0.025_852).expect("diode");
        prev = node;
    }
    net
}

#[test]
fn newton_hot_loop_allocates_nothing() {
    let net = ladder(30);
    let plan = NonlinearDcPlan::compile(&net).expect("plan");
    let cfg = DcSolveConfig::default();
    let n = plan.unknowns();

    for &(mode, cases) in &[
        (DcSimdMode::Off, 1usize),
        (DcSimdMode::Avx2, 4usize),
        (DcSimdMode::Avx512, 8usize),
        (DcSimdMode::Auto, 8usize),
    ] {
        if !mode.is_available() {
            continue;
        }
        let corners: Vec<f64> = (0..cases).map(|i| 2.0 + 0.25 * i as f64).collect();
        let mut out = vec![0.0f64; cases * n];
        let mut iterations = vec![0usize; cases];
        let mut residuals = vec![f64::INFINITY; cases];
        let mut converged = vec![false; cases];
        let run = |out: &mut [f64],
                   iterations: &mut [usize],
                   residuals: &mut [f64],
                   converged: &mut [bool]| {
            plan.solve_batch_into_status(
                &corners, cases, None, out, iterations, residuals, converged, &cfg, mode,
            )
            .expect("solve")
        };
        // Warm every thread-local scratch block and the native/interpreted
        // evaluator before taking the measurement.
        for _ in 0..3 {
            run(&mut out, &mut iterations, &mut residuals, &mut converged);
        }
        ALLOCATIONS.store(0, Ordering::Relaxed);
        ACTIVE.store(true, Ordering::SeqCst);
        let fallbacks = run(&mut out, &mut iterations, &mut residuals, &mut converged);
        ACTIVE.store(false, Ordering::SeqCst);
        let allocations = ALLOCATIONS.load(Ordering::Relaxed);
        assert_eq!(fallbacks, 0, "{mode:?} used the cold fallback");
        assert!(converged.iter().all(|&ok| ok), "{mode:?} not converged");
        assert_eq!(
            allocations, 0,
            "{mode:?} performed {allocations} heap allocation(s) in the Newton loop"
        );
    }
}
