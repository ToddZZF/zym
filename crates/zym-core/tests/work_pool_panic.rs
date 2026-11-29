//! P0-14 regression: the dispatching thread must contain its own task panics.
//!
//! Workers already wrapped their calls in `catch_unwind`; the dispatcher used
//! to call the closure bare. Unwinding out of `for_each` dropped the stack
//! closure while pool workers could still dereference its pointer (UAF) and
//! left `finished` short of `n_tasks`. This test forces the dispatcher to own
//! task 0, panics there, and checks that:
//!
//! * the panic reaches the caller (no abort, no lost panic),
//! * every other task still ran exactly once (no shortened `finished`),
//! * the same pool is immediately reusable with exact results.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use zym_core::{for_each, map};

#[test]
fn dispatcher_and_worker_panics_are_contained_and_pool_recovers() {
    // Configure a multi-worker pool before its process-wide `OnceLock` is
    // initialised (this file has a single test, so nothing else races it).
    std::env::set_var("RAYON_NUM_THREADS", "4");

    let ran = AtomicUsize::new(0);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for_each(32, |i| {
            match i {
                // Owned by the dispatching thread: exercises the pre-loop call.
                0 => panic!("panic in dispatcher task 0"),
                // Claimed from the loop when the dispatcher's quota allows.
                5 => panic!("panic in dispatcher task 5"),
                _ => {
                    std::thread::sleep(Duration::from_millis(1));
                    ran.fetch_add(1, Ordering::Relaxed);
                }
            }
        });
    }));
    assert!(result.is_err(), "the task panic must reach the caller");

    // The dispatcher drains every task before unwinding, and a dispatcher
    // panic must not trigger the serial re-run (which would double the count).
    assert_eq!(
        ran.load(Ordering::Relaxed),
        30,
        "all 30 non-panicking tasks must run exactly once"
    );

    // The pool must be fully usable after the contained panic.
    let out = map(1000, |i| i * 3 + 1);
    assert_eq!(out.len(), 1000);
    for (i, v) in out.into_iter().enumerate() {
        assert_eq!(v, i * 3 + 1);
    }

    let hits = AtomicUsize::new(0);
    for_each(257, |i| {
        assert!(i < 257);
        hits.fetch_add(1, Ordering::Relaxed);
    });
    assert_eq!(hits.load(Ordering::Relaxed), 257);
}
