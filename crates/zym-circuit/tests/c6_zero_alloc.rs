//! Batch C6: the fixed-step transient hot loop performs zero heap allocations.
//!
//! This lives in its own integration-test binary so the global allocation
//! counter is not polluted by other tests running concurrently.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use zym_circuit::{
    DcSimdMode, InitialCondition, NonlinearNetlist, NonlinearTransientPlan, TransientConfig, GND,
};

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

/// An `R`-`C`-diode ladder driven by a pulse: one nonlinear device, one
/// capacitor and one resistor per stage, so the hot loop exercises the fused
/// Jacobian, the reactive companion stamps and the history updates.
fn ladder(stages: usize) -> (NonlinearNetlist, usize) {
    let mut net = NonlinearNetlist::new();
    let src = net.node("src");
    let p_vdd = net.param("vdd");
    net.add_vsrc_pulse(src, GND, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0);
    let _ = p_vdd;
    let mut prev = src;
    let mut last = src;
    for _ in 0..stages {
        let node = net.add_node();
        net.add_resistor(prev, node, 25.0);
        net.add_diode(node, GND, 1e-13, 0.025_852).expect("diode");
        net.add_capacitor(node, GND, 1e-13);
        prev = node;
        last = node;
    }
    (net, last.0 as usize - 1)
}

#[test]
fn transient_hot_loop_allocates_nothing() {
    let (net, probe) = ladder(20);
    let cfg = TransientConfig {
        method: zym_circuit::TransientMethod::Bdf2,
        ic: InitialCondition::DcOp,
        ..Default::default()
    };
    let plan = NonlinearTransientPlan::compile(&net, cfg).expect("plan");
    let n = plan.unknowns();
    let n_steps = 60usize;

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
        let mut out = vec![0.0f64; cases * (n_steps + 1)];
        let run = |out: &mut [f64]| {
            plan.solve_fixed_step_into(&corners, cases, None, 1e-9, n_steps, &[probe], out, mode)
                .expect("solve")
        };
        // Warm every thread-local scratch block and the native JIT kernels.
        for _ in 0..3 {
            run(&mut out);
        }
        ALLOCATIONS.store(0, Ordering::Relaxed);
        ACTIVE.store(true, Ordering::SeqCst);
        let stats = run(&mut out);
        ACTIVE.store(false, Ordering::SeqCst);
        let allocations = ALLOCATIONS.load(Ordering::Relaxed);
        assert_eq!(stats.fallback_steps, 0, "{mode:?} used the cold rescue");
        assert_eq!(stats.failed, 0, "{mode:?} not converged: {stats:?}");
        assert_eq!(stats.nan_count, 0, "{mode:?} produced NaNs");
        assert_eq!(probe < n, true, "probe inside the unknown vector");
        assert_eq!(out.len(), cases * (n_steps + 1), "waveform layout");
        assert_eq!(
            allocations, 0,
            "{mode:?} performed {allocations} heap allocation(s) in the transient loop"
        );
    }
}
