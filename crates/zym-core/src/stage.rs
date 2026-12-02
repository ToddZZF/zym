//! Environment-gated stage timers (`ZYM_STAGE_TRACE=1`).
//!
//! Diagnostics only: when the variable is unset (the default) [`timer`]
//! returns `None`, nothing is recorded and no allocation happens, so the
//! timing instrumentation cannot perturb the instruction-count A/B ledger.
//! With `ZYM_STAGE_TRACE=1` every timer accumulates its inclusive wall time
//! and call count per stage name on the current thread; [`dump_stage_trace`]
//! prints one line per stage, sorted by total time.
//!
//! Timers nest: each one measures its own inclusive interval, so a parent
//! stage's total already contains its children. Use the counts and the
//! differences between nested rows to attribute cost.

use std::cell::RefCell;
use std::time::Instant;

thread_local! {
    static TRACE: RefCell<Vec<(&'static str, u128, u64)>> = const { RefCell::new(Vec::new()) };
}

/// Reads `ZYM_STAGE_TRACE` once per process.
pub fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("ZYM_STAGE_TRACE")
            .map(|v| v != "0")
            .unwrap_or(false)
    })
}

/// Starts an inclusive timer for `name`; `None` when tracing is disabled.
#[inline]
pub fn timer(name: &'static str) -> Option<StageTimer> {
    if !enabled() {
        return None;
    }
    Some(StageTimer {
        name,
        start: Instant::now(),
    })
}

/// RAII inclusive timer started by [`timer`].
pub struct StageTimer {
    name: &'static str,
    start: Instant,
}

impl Drop for StageTimer {
    fn drop(&mut self) {
        let ns = self.start.elapsed().as_nanos();
        let name = self.name;
        TRACE.with(|cell| {
            let mut v = cell.borrow_mut();
            match v.iter_mut().find(|(n, _, _)| *n == name) {
                Some((_, total, count)) => {
                    *total += ns;
                    *count += 1;
                }
                None => v.push((name, ns, 1)),
            }
        });
    }
}

/// Prints the accumulated table (one row per stage) to stderr. No output
/// when tracing never ran, so the dump is safe to call unconditionally.
pub fn dump_stage_trace(label: &str) {
    let rows = TRACE.with(|cell| std::mem::take(&mut *cell.borrow_mut()));
    if rows.is_empty() {
        return;
    }
    let mut rows = rows;
    rows.zym_stable_by(|a, b| b.1.cmp(&a.1));
    let grand: u128 = rows
        .iter()
        .filter(|(n, _, _)| *n == "factor_multivariate_z" || *n == "factor_expr")
        .map(|(_, t, _)| *t)
        .sum();
    eprintln!("== stage trace: {label} ==");
    eprintln!(
        "{:<44} {:>12} {:>10} {:>9} {:>9}",
        "stage", "total_ms", "calls", "us/call", "share"
    );
    for (name, total, count) in rows {
        let ms = total as f64 / 1.0e6;
        let us = if count > 0 {
            total as f64 / count as f64 / 1.0e3
        } else {
            0.0
        };
        let share = if grand > 0 {
            100.0 * total as f64 / grand as f64
        } else {
            0.0
        };
        eprintln!("{name:<44} {ms:>12.3} {count:>10} {us:>9.3} {share:>8.1}%");
    }
}

use crate::sort::ZymSort;
