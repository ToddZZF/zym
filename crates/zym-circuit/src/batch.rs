//! First-class batch primitives: parallel MNA solves, skeleton-cached batch
//! compilation and single-call multi-corner parameter grids.
//!
//! All loops stay in Rust. The only per-item work is the solver/compiler call
//! itself; no Python/JS boundary is crossed per corner or per expression.

use std::sync::Mutex;

use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_jit::{CompileOptions, CompiledExpr, FlatProgram, JitError, SkeletonCache};

use crate::netlist::{Netlist, NodeId};
use crate::semi_symbolic::{solve_semi_symbolic, SemiSymbolicTransfer};
use crate::symbolic::{solve_symbolic, SymbolicSolveOptions};
use crate::CircuitError;

/// Cache accounting for one [`compile_batch`] call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatchCompileStats {
    pub total: usize,
    pub hits: u64,
    pub misses: u64,
    pub fallbacks: u64,
}

impl BatchCompileStats {
    /// Fraction of expressions that reused a lowered skeleton template.
    pub fn hit_rate(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.hits as f64 / self.total as f64
        }
    }
}

/// Solves a batch of netlists symbolically in parallel.
///
/// Indices are preserved; a failing circuit reports its own error. Each task
/// uses a private arena and drops its scratch through the engine's scope guard.
pub fn solve_mna_batch(
    arena: &Arena,
    netlists: &[Netlist],
    freq: SymbolId,
    opts: SymbolicSolveOptions,
) -> Vec<Result<Vec<ExprId>, CircuitError>> {
    zym_core::map(netlists.len(), |i| {
        solve_symbolic(arena, &netlists[i], freq, opts)
    })
}

/// Solves a batch of netlists with the exact semi-symbolic tier in parallel.
pub fn solve_semi_symbolic_batch(
    arena: &Arena,
    netlists: &[Netlist],
    out_p: NodeId,
    out_n: NodeId,
) -> Vec<Result<SemiSymbolicTransfer, CircuitError>> {
    zym_core::map(netlists.len(), |i| {
        solve_semi_symbolic(arena, &netlists[i], out_p, out_n)
    })
}

/// Parallel batch compilation with one shared [`SkeletonCache`].
///
/// `exprs` share the same `vars` / `params` role lists. Isomorphic outputs with
/// different numeric literals reuse one lowered template (the literal slots are
/// patched), so 1,000 RC/RLC stages lower once.
pub fn compile_batch(
    arena: &Arena,
    exprs: &[ExprId],
    vars: &[SymbolId],
    params: &[SymbolId],
    opts: CompileOptions,
) -> (Vec<Result<CompiledExpr, JitError>>, BatchCompileStats) {
    let var_exprs: Vec<ExprId> = vars
        .iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect();
    let param_exprs: Vec<ExprId> = params
        .iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect();
    // A shared skeleton cache turns every isomorphic output after the first
    // into a constant patch of an already-lowered template. That path is so
    // cheap that serial cache hits beat contended parallel dispatch (measured
    // 1.1 ms vs 5.9 ms for 1,000 expressions), so the cache-hit fast path
    // stays single-threaded. [`compile_batch_parallel`] is available for cold
    // heterogeneous batches.
    let mut cache = SkeletonCache::new();
    let mut outputs = Vec::with_capacity(exprs.len());
    for &expr in exprs {
        outputs.push(cache.compile_multi(arena, &var_exprs, &param_exprs, &[expr], opts));
    }
    let stats = BatchCompileStats {
        total: exprs.len(),
        hits: cache.cache_hits(),
        misses: cache.cache_misses(),
        fallbacks: cache.fallbacks(),
    };
    (outputs, stats)
}

/// Parallel variant of [`compile_batch`] with one mutex-guarded shared cache.
///
/// Useful when the batch is mostly cold and lowering (not cache lookup) is the
/// bottleneck; a mostly-isomorphic batch is faster through the serial entry
/// point because skeleton hits are cheaper than a contended lock.
pub fn compile_batch_parallel(
    arena: &Arena,
    exprs: &[ExprId],
    vars: &[SymbolId],
    params: &[SymbolId],
    opts: CompileOptions,
) -> (Vec<Result<CompiledExpr, JitError>>, BatchCompileStats) {
    let var_exprs: Vec<ExprId> = vars
        .iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect();
    let param_exprs: Vec<ExprId> = params
        .iter()
        .map(|&s| arena.intern_sym(RegionKind::Base, s))
        .collect();
    let cache = Mutex::new(SkeletonCache::new());
    let outputs = zym_core::map(exprs.len(), |i| {
        let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.compile_multi(arena, &var_exprs, &param_exprs, &[exprs[i]], opts)
    });
    let cache = cache.into_inner().unwrap_or_else(|e| e.into_inner());
    let stats = BatchCompileStats {
        total: exprs.len(),
        hits: cache.cache_hits(),
        misses: cache.cache_misses(),
        fallbacks: cache.fallbacks(),
    };
    (outputs, stats)
}

#[cfg(not(target_arch = "wasm32"))]
fn thread_count(work: usize) -> usize {
    let configured = std::env::var("RAYON_NUM_THREADS")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        });
    configured.clamp(1, work.max(1))
}

/// Splits every output plane into per-corner `n_freq` windows.
fn corner_windows<'a>(
    planes: &mut [&'a mut [f64]],
    n_corners: usize,
    n_freq: usize,
) -> Vec<Vec<&'a mut [f64]>> {
    let mut rest: Vec<&'a mut [f64]> = Vec::with_capacity(planes.len());
    for slot in planes.iter_mut() {
        rest.push(std::mem::take(slot));
    }
    let mut corners = Vec::with_capacity(n_corners);
    for _ in 0..n_corners {
        let mut this = Vec::with_capacity(rest.len());
        for slot in rest.iter_mut() {
            let owned = std::mem::take(slot);
            let (head, tail) = owned.split_at_mut(n_freq);
            this.push(head);
            *slot = tail;
        }
        corners.push(this);
    }
    corners
}

/// One-call multi-corner × multi-frequency complex SoA sweep.
///
/// `param_grid` is `n_corners * program.n_params()`. Every output plane is
/// `n_corners * n_freq` (corner-major). Corners are dispatched across the
/// persistent worker pool on native targets and sequentially on wasm.
pub fn sweep_param_grid_complex_soa(
    program: &FlatProgram,
    vars_re: &[&[f64]],
    vars_im: &[&[f64]],
    param_grid: &[f64],
    n_corners: usize,
    outs_re: &mut [&mut [f64]],
    outs_im: &mut [&mut [f64]],
) -> Result<(), JitError> {
    let n_params = program.n_params();
    if param_grid.len() != n_corners * n_params {
        return Err(JitError::ParamMismatch {
            expected: n_corners * n_params,
            got: param_grid.len(),
        });
    }
    let n_freq = vars_re.first().map(|s| s.len()).unwrap_or(0);
    if vars_im.iter().any(|s| s.len() != n_freq)
        || outs_re.iter().any(|s| s.len() < n_corners * n_freq)
        || outs_im.iter().any(|s| s.len() < n_corners * n_freq)
    {
        return Err(JitError::OutputMismatch {
            expected: n_corners * n_freq,
            got: outs_re.first().map(|s| s.len()).unwrap_or(0),
        });
    }
    if n_corners == 0 || n_freq == 0 {
        return Ok(());
    }
    let mut corners_re = corner_windows(outs_re, n_corners, n_freq);
    let mut corners_im = corner_windows(outs_im, n_corners, n_freq);
    let body = |corner: usize,
                out_re: &mut [&mut [f64]],
                out_im: &mut [&mut [f64]]|
     -> Result<(), JitError> {
        let params = &param_grid[corner * n_params..(corner + 1) * n_params];
        program.eval_multi_complex_soa_real_params_into(vars_re, vars_im, params, out_re, out_im)
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        let workers = thread_count(n_corners);
        if workers <= 1 {
            for corner in 0..n_corners {
                body(corner, &mut corners_re[corner], &mut corners_im[corner])?;
            }
            return Ok(());
        }
        let per_worker = n_corners.div_ceil(workers);
        std::thread::scope(|scope| -> Result<(), JitError> {
            let mut handles = Vec::new();
            for (chunk, params) in corners_re
                .chunks_mut(per_worker)
                .zip(corners_im.chunks_mut(per_worker))
                .zip(param_grid.chunks(per_worker * n_params))
            {
                let program = program;
                handles.push(scope.spawn(move || -> Result<(), JitError> {
                    for local in 0..chunk.0.len() {
                        let params = &params[local * n_params..(local + 1) * n_params];
                        program.eval_multi_complex_soa_real_params_into(
                            vars_re,
                            vars_im,
                            params,
                            &mut chunk.0[local],
                            &mut chunk.1[local],
                        )?;
                    }
                    Ok(())
                }));
            }
            for handle in handles {
                handle.join().map_err(|_| JitError::NoOutputs)??;
            }
            Ok(())
        })?;
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    {
        for corner in 0..n_corners {
            body(corner, &mut corners_re[corner], &mut corners_im[corner])?;
        }
        Ok(())
    }
}

/// One-call multi-corner × multi-frequency real sweep.
pub fn sweep_param_grid_real(
    program: &FlatProgram,
    vars: &[&[f64]],
    param_grid: &[f64],
    n_corners: usize,
    outs: &mut [&mut [f64]],
) -> Result<(), JitError> {
    let n_params = program.n_params();
    if param_grid.len() != n_corners * n_params {
        return Err(JitError::ParamMismatch {
            expected: n_corners * n_params,
            got: param_grid.len(),
        });
    }
    let n_freq = vars.first().map(|s| s.len()).unwrap_or(0);
    if outs.iter().any(|s| s.len() < n_corners * n_freq) {
        return Err(JitError::OutputMismatch {
            expected: n_corners * n_freq,
            got: outs.first().map(|s| s.len()).unwrap_or(0),
        });
    }
    if n_corners == 0 || n_freq == 0 {
        return Ok(());
    }
    let mut corners = corner_windows(outs, n_corners, n_freq);
    let body = |corner: usize, out: &mut [&mut [f64]]| -> Result<(), JitError> {
        let params = &param_grid[corner * n_params..(corner + 1) * n_params];
        program.eval_multi_real_into(vars, params, out)
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        let workers = thread_count(n_corners);
        if workers <= 1 {
            for corner in 0..n_corners {
                body(corner, &mut corners[corner])?;
            }
            return Ok(());
        }
        let per_worker = n_corners.div_ceil(workers);
        std::thread::scope(|scope| -> Result<(), JitError> {
            let mut handles = Vec::new();
            for (chunk, params) in corners
                .chunks_mut(per_worker)
                .zip(param_grid.chunks(per_worker * n_params))
            {
                let program = program;
                handles.push(scope.spawn(move || -> Result<(), JitError> {
                    for local in 0..chunk.len() {
                        let params = &params[local * n_params..(local + 1) * n_params];
                        program.eval_multi_real_into(vars, params, &mut chunk[local])?;
                    }
                    Ok(())
                }));
            }
            for handle in handles {
                handle.join().map_err(|_| JitError::NoOutputs)??;
            }
            Ok(())
        })?;
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    {
        for corner in 0..n_corners {
            body(corner, &mut corners[corner])?;
        }
        Ok(())
    }
}
