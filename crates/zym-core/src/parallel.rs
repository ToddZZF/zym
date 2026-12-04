//! Small persistent work pool for short parallel batches.
//!
//! Rayon (and freshly spawned threads) park their workers between jobs; on
//! WSL2 waking 16 of them costs hundreds of microseconds, which is larger than
//! a 30-prime batched LU or a sub-millisecond JIT evaluation. This pool keeps a
//! few workers spinning briefly between jobs and backs off to timed parks when
//! idle, so back-to-back dispatches cost tens of microseconds instead.
//!
//! Jobs live in a ring of slots. A dispatch returns as soon as every *task*
//! has finished; it does not wait for idle workers to check in. A slot is only
//! reused once every worker has acknowledged an epoch at least `SLOTS` old, so
//! a late worker can never read a re-used closure pointer.
//!
//! `RAYON_NUM_THREADS` is honoured (the benchmark's 1-thread leg sets it), so
//! single-threaded runs remain single-threaded.

use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::Thread;
use std::time::Duration;

/// Number of job slots. A slot is recycled only after every worker has moved
/// several epochs past it.
const SLOTS: usize = 32;
/// Upper bound on pool width (`acks` is a fixed array).
const MAX_WORKERS: usize = 64;
/// Spin rounds before a worker starts timed parking (~0.15 ms on a modern
/// CPU). This keeps back-to-back dispatches (benchmark reps, `pow` chains)
/// hot without waking parked threads.
const IDLE_SPINS: u32 = 20_000;
/// Spin rounds the dispatcher waits for progress before stealing another task.
const STEAL_SPINS: u32 = 4_000;

struct Slot {
    epoch: AtomicU64,
    data: AtomicPtr<()>,
    call: AtomicUsize,
    n_tasks: AtomicUsize,
    next: AtomicUsize,
    finished: AtomicUsize,
    crashed: AtomicBool,
}

impl Slot {
    fn new() -> Self {
        Self {
            epoch: AtomicU64::new(0),
            data: AtomicPtr::new(std::ptr::null_mut()),
            call: AtomicUsize::new(0),
            n_tasks: AtomicUsize::new(0),
            next: AtomicUsize::new(0),
            finished: AtomicUsize::new(0),
            crashed: AtomicBool::new(false),
        }
    }
}

/// Process-wide worker pool. The dispatching thread participates as a worker.
struct WorkPool {
    slots: Vec<Slot>,
    epoch: AtomicU64,
    /// Highest epoch each spawned worker has finished observing.
    acks: [AtomicU64; MAX_WORKERS],
    /// Whether a worker is inside `park_timeout` and needs an explicit unpark.
    parked: [AtomicBool; MAX_WORKERS],
    worker_count: AtomicUsize,
    threads: Mutex<Vec<Thread>>,
    dispatch: Mutex<()>,
}

// SAFETY: slot payloads are written by the dispatcher before the slot epoch is
// published, and a slot is recycled only after every worker has acknowledged an
// epoch at least `SLOTS` older, so no worker can still read it. The closure and
// output storage are kept alive until `finished == n_tasks`, which the
// dispatcher observes before returning; late workers find no unclaimed task and
// never dereference the closure.
unsafe impl Send for WorkPool {}
unsafe impl Sync for WorkPool {}

impl WorkPool {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            slots: (0..SLOTS).map(|_| Slot::new()).collect(),
            epoch: AtomicU64::new(0),
            acks: std::array::from_fn(|_| AtomicU64::new(0)),
            parked: std::array::from_fn(|_| AtomicBool::new(false)),
            worker_count: AtomicUsize::new(0),
            threads: Mutex::new(Vec::new()),
            dispatch: Mutex::new(()),
        })
    }

    fn spawn_workers(self: &Arc<Self>, total: usize) {
        for wid in 1..total.min(MAX_WORKERS) {
            let pool = Arc::clone(self);
            match std::thread::Builder::new()
                .name(format!("zym-pool-{wid}"))
                .spawn(move || pool.worker_loop(wid))
            {
                Ok(handle) => {
                    self.threads
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .push(handle.thread().clone());
                    self.worker_count.fetch_add(1, Ordering::Release);
                }
                Err(_) => break,
            }
        }
    }

    /// Unparks the workers that are actually sleeping; spinning workers see
    /// the new epoch on their next loop iteration and need no syscall.
    fn unpark_parked(&self) {
        let workers = self.worker_count.load(Ordering::Acquire) as usize;
        let handles = self
            .threads
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for wid in 1..=workers.min(handles.len()) {
            if self.parked[wid].load(Ordering::Acquire) {
                handles[wid - 1].unpark();
            }
        }
    }

    fn worker_loop(&self, wid: usize) {
        // Publish the starting epoch so a dispatcher recycling a slot is never
        // blocked on a worker that has not run yet.
        let mut seen = self.epoch.load(Ordering::Acquire);
        self.acks[wid].store(seen, Ordering::Release);
        let mut idle: u32 = 0;
        let mut park_us: u64 = 200;
        loop {
            let epoch = self.epoch.load(Ordering::Acquire);
            if epoch <= seen {
                idle += 1;
                if idle <= IDLE_SPINS {
                    std::hint::spin_loop();
                } else {
                    // Publish the parked state, then re-check the epoch so a
                    // dispatcher that scanned before the store cannot miss
                    // this worker (it will see the new epoch instead).
                    self.parked[wid].store(true, Ordering::Release);
                    if self.epoch.load(Ordering::Acquire) > seen {
                        self.parked[wid].store(false, Ordering::Release);
                        continue;
                    }
                    std::thread::park_timeout(Duration::from_micros(park_us));
                    self.parked[wid].store(false, Ordering::Release);
                    park_us = (park_us * 4).min(50_000);
                }
                continue;
            }
            seen = epoch;
            idle = 0;
            park_us = 200;
            let slot = &self.slots[(epoch as usize) % SLOTS];
            if slot.epoch.load(Ordering::Acquire) != epoch {
                // Missed this job (the ring moved on, or the dispatcher is
                // still publishing); acknowledge and skip.
                self.acks[wid].store(epoch, Ordering::Release);
                continue;
            }
            let n_tasks = slot.n_tasks.load(Ordering::Relaxed);
            let data = slot.data.load(Ordering::Relaxed);
            let call: unsafe fn(*const (), usize) =
                unsafe { std::mem::transmute(slot.call.load(Ordering::Relaxed)) };
            loop {
                let i = slot.next.fetch_add(1, Ordering::Relaxed);
                if i >= n_tasks {
                    break;
                }
                let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
                    call(data, i);
                }))
                .is_ok();
                // Publish the crash before `finished`. The counter increments
                // are `AcqRel`, so the modification-order chain carries every
                // worker's release store to the dispatcher's final `finished`
                // load; otherwise a panic on a non-last task could be missed
                // and `map` could read an uninitialised slot.
                if !ok {
                    slot.crashed.store(true, Ordering::Release);
                }
                slot.finished.fetch_add(1, Ordering::AcqRel);
                if !ok {
                    break;
                }
            }
            self.acks[wid].store(epoch, Ordering::Release);
        }
    }

    /// Waits until every spawned worker has acknowledged `epoch`.
    ///
    /// Only used on the panic path: the caller is about to drop the stack
    /// closure `F`, so no worker may still be able to dereference `data`.
    fn wait_for_acks(&self, epoch: u64) {
        let workers = self.worker_count.load(Ordering::Acquire) as usize;
        loop {
            let mut ready = true;
            for ack in self.acks.iter().take(workers + 1).skip(1) {
                if ack.load(Ordering::Acquire) < epoch {
                    ready = false;
                    break;
                }
            }
            if ready {
                break;
            }
            self.unpark_parked();
            std::thread::sleep(Duration::from_micros(50));
        }
    }

    fn run<F: Fn(usize) + Sync>(&self, n_tasks: usize, f: &F) {
        if n_tasks == 0 {
            return;
        }
        let _guard = self
            .dispatch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let epoch = self.epoch.load(Ordering::Acquire) + 1;
        let slot = &self.slots[(epoch as usize) % SLOTS];
        // The slot must be free of any worker that could still be reading it.
        if epoch > SLOTS as u64 {
            let need = epoch - SLOTS as u64;
            loop {
                let mut ready = true;
                let workers = self.worker_count.load(Ordering::Acquire) as usize;
                for ack in self.acks.iter().take(workers + 1).skip(1) {
                    if ack.load(Ordering::Acquire) < need {
                        ready = false;
                        break;
                    }
                }
                if ready {
                    break;
                }
                self.unpark_parked();
                std::thread::sleep(Duration::from_micros(50));
            }
        }
        unsafe fn call_fn<F: Fn(usize) + Sync>(data: *const (), i: usize) {
            // SAFETY: the dispatcher keeps `f` alive until every task has
            // finished; each task index is claimed exactly once.
            unsafe { (*(data as *const F))(i) };
        }
        let data = f as *const F as *const ();
        let call: unsafe fn(*const (), usize) = call_fn::<F>;
        slot.data.store(data as *mut (), Ordering::Relaxed);
        slot.call.store(call as usize, Ordering::Relaxed);
        slot.n_tasks.store(n_tasks, Ordering::Relaxed);
        // Task 0 is reserved for the dispatching thread: `next` is published
        // before the epoch, so workers always start at task 1 and the
        // dispatcher's first call is deterministic (panic-path coverage).
        slot.next.store(1, Ordering::Relaxed);
        slot.finished.store(0, Ordering::Relaxed);
        slot.crashed.store(false, Ordering::Relaxed);
        slot.epoch.store(epoch, Ordering::Release);
        self.epoch.store(epoch, Ordering::Release);

        let workers = self.worker_count.load(Ordering::Acquire) as usize;
        self.unpark_parked();

        // The dispatcher's own call must be contained exactly like a worker's.
        // Unwinding here would drop `f` while workers still dereference `data`.
        let mut crashed: Option<Box<dyn std::any::Any + Send>> = None;
        let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            call(data, 0);
        }));
        if first.is_err() {
            slot.crashed.store(true, Ordering::Release);
        }
        slot.finished.fetch_add(1, Ordering::AcqRel);
        if let Err(payload) = first {
            crashed = Some(payload);
        }

        // The dispatcher takes a fair share and then steals only if the
        // remaining tasks stop making progress.
        let quota = (n_tasks / (workers + 1)).max(1);
        let mut mine = 1usize;
        loop {
            let finished = slot.finished.load(Ordering::Acquire);
            if finished >= n_tasks {
                break;
            }
            if mine < quota {
                let i = slot.next.fetch_add(1, Ordering::Relaxed);
                if i < n_tasks {
                    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
                        call(data, i);
                    }));
                    if res.is_err() {
                        slot.crashed.store(true, Ordering::Release);
                    }
                    slot.finished.fetch_add(1, Ordering::AcqRel);
                    mine += 1;
                    if let Err(payload) = res {
                        if crashed.is_none() {
                            crashed = Some(payload);
                        }
                    }
                    continue;
                }
            }
            for _ in 0..STEAL_SPINS {
                std::hint::spin_loop();
            }
            if slot.finished.load(Ordering::Acquire) == finished {
                let i = slot.next.fetch_add(1, Ordering::Relaxed);
                if i < n_tasks {
                    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
                        call(data, i);
                    }));
                    if res.is_err() {
                        slot.crashed.store(true, Ordering::Release);
                    }
                    slot.finished.fetch_add(1, Ordering::AcqRel);
                    if let Err(payload) = res {
                        if crashed.is_none() {
                            crashed = Some(payload);
                        }
                    }
                } else {
                    std::thread::yield_now();
                }
            }
        }
        if slot.crashed.load(Ordering::Acquire) {
            // All tasks have finished, but a worker may still be between its
            // last task and its acknowledgement. Wait for the epoch to be
            // acknowledged before `f` is dropped, then propagate the panic.
            self.wait_for_acks(epoch);
            if let Some(payload) = crashed {
                std::panic::resume_unwind(payload);
            }
            for i in 0..n_tasks {
                f(i);
            }
            panic!("a zym work-pool task panicked; batch re-computed serially");
        }
    }
}

/// Configured worker width (including the dispatching thread).
///
/// Parses `RAYON_NUM_THREADS` when it holds a positive integer, otherwise
/// falls back to [`std::thread::available_parallelism`]. The value is clamped
/// to the pool's fixed `1..=MAX_WORKERS` range and cached once, so callers can
/// cheaply decide whether a hand-written parallel split is worth it.
pub fn configured_num_threads() -> usize {
    static WIDTH: OnceLock<usize> = OnceLock::new();
    *WIDTH.get_or_init(|| {
        if let Ok(v) = std::env::var("RAYON_NUM_THREADS") {
            if let Ok(n) = v.trim().parse::<usize>() {
                if n > 0 {
                    return n.min(MAX_WORKERS);
                }
            }
        }
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .clamp(1, MAX_WORKERS)
    })
}

/// Configured pool width (including the dispatching thread), cached once.
///
/// Callers use this to decide whether a hand-written split is worth it: with
/// fewer than three workers the extra sub-products are pure overhead.
pub(crate) fn worker_count() -> usize {
    configured_num_threads()
}

fn global_pool() -> Option<Arc<WorkPool>> {
    static POOL: OnceLock<Option<Arc<WorkPool>>> = OnceLock::new();
    POOL.get_or_init(|| {
        let total = configured_num_threads();
        if total <= 1 {
            return None;
        }
        let pool = WorkPool::new();
        pool.spawn_workers(total);
        Some(pool)
    })
    .clone()
}

/// Runs `f(0)..f(n_tasks - 1)` on the persistent pool (or inline when the
/// configured width is one). The pool is not reentrant: do not call this from
/// inside a pool task.
pub fn for_each<F: Fn(usize) + Sync>(n_tasks: usize, f: F) {
    if n_tasks <= 1 {
        for i in 0..n_tasks {
            f(i);
        }
        return;
    }
    match global_pool() {
        Some(pool) => pool.run(n_tasks, &f),
        None => {
            for i in 0..n_tasks {
                f(i);
            }
        }
    }
}

/// `(0..n_tasks).map(f)` on the persistent pool. Task results are written to
/// disjoint slots, so no locking or result channel is needed.
pub fn map<T: Send, F: Fn(usize) -> T + Sync>(n_tasks: usize, f: F) -> Vec<T> {
    struct Slot<T>(UnsafeCell<MaybeUninit<T>>);
    // SAFETY: each task index is claimed once, so no two workers touch the
    // same slot.
    unsafe impl<T: Send> Sync for Slot<T> {}

    if n_tasks == 0 {
        return Vec::new();
    }
    let slots: Vec<Slot<T>> = (0..n_tasks)
        .map(|_| Slot(UnsafeCell::new(MaybeUninit::uninit())))
        .collect();
    {
        let slots = &slots;
        for_each(n_tasks, |i| unsafe {
            (*slots[i].0.get()).write(f(i));
        });
    }
    slots
        .into_iter()
        .map(|s| unsafe { s.0.into_inner().assume_init() })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_preserves_order_and_values() {
        let out = map(1000, |i| i * i + 1);
        for (i, v) in out.into_iter().enumerate() {
            assert_eq!(v, i * i + 1);
        }
    }

    #[test]
    fn for_each_visits_every_index_once() {
        let hits = std::sync::atomic::AtomicUsize::new(0);
        for_each(257, |i| {
            assert!(i < 257);
            hits.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(hits.load(Ordering::Relaxed), 257);
    }

    #[test]
    fn back_to_back_jobs_are_all_accounted() {
        for _ in 0..64 {
            let sum = map(64, |i| i as u64).into_iter().sum::<u64>();
            assert_eq!(sum, (0..64).sum::<u64>());
        }
    }

    #[test]
    fn single_task_and_empty_map() {
        assert!(map(0, |i| i).is_empty());
        assert_eq!(map(1, |i| i + 7), vec![7]);
    }
}

/// Rayon worker width on native targets, `1` on `wasm32`.
///
/// Engine crates use this for heuristic thresholds (`par_iter` is never
/// compiled on `wasm32`), so the same constants compile on both targets.
#[cfg(not(target_arch = "wasm32"))]
#[inline]
pub fn par_width() -> usize {
    rayon::current_num_threads()
}

/// Rayon worker width on native targets, `1` on `wasm32`.
#[cfg(target_arch = "wasm32")]
#[inline]
pub const fn par_width() -> usize {
    1
}
