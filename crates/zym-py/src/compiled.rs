//! [`CompiledProgram`] and [`SweepSession`]: zero-copy numerical evaluation.
//!
//! `compile()` lowers every output in one pass (shared CSE) into an immutable
//! [`FlatProgram`]; this module hands that program the caller's NumPy memory
//! directly through the CPython Buffer Protocol.
//!
//! ## Safety model
//!
//! 1. Every buffer passes [`crate::buffer_check`] first: exact PEP 3118 format,
//!    item size, C-contiguity, 8-byte alignment, 1-D `(N,)` / 2-D `(K, N)`
//!    shape, writability, byte-range overflow, and **byte-range disjointness**
//!    (each output against every input and every other output; read-only
//!    inputs may alias each other).
//! 2. The `Py_buffer` views are held for the duration of each call only. A
//!    `Py_buffer` does **not** pin a NumPy exporter: `ndarray.resize(...,
//!    refcheck=False)` may still move or free its data. A [`SweepSession`]
//!    therefore retains the original Python exporter objects and re-acquires
//!    fresh views (re-running every check) on every `run_params`, so a moved
//!    or resized array is either evaluated through its new pointer or rejected
//!    cleanly — a stale address is never dereferenced.
//! 3. Slices are only built for non-empty buffers, so a zero-length call never
//!    passes a raw pointer to `slice::from_raw_parts`.
//! 4. `SweepSession::run_params` takes `&mut self`, so a concurrent `close()`
//!    or second run from another Python thread is rejected by PyO3's borrow
//!    flag. Disjointness is checked per call: two sessions (or a session and a
//!    one-shot call) sharing the same output memory is the caller's
//!    responsibility, and so is another thread writing a buffer while the GIL
//!    is released.

use std::sync::Arc;

use pyo3::buffer::PyUntypedBuffer;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyList, PyTuple};
use smallvec::SmallVec;
use zym_core::Arena;
use zym_jit::{FlatProgram, WgslProfile};

use crate::buffer_check::{self, ByteRange, Checked, Elem, Role};
use crate::error::{from_jit, type_err, value};
use crate::expr::PyExpr;

/// Inline capacity for the per-call span tables (a programa with more than this
/// many columns still works, it just allocates).
const INLINE_COLS: usize = 8;

/// Inline capacity for the per-sweep parameter vector.
const INLINE_PARAMS: usize = 32;

/// A validated memory span: a raw address plus its byte length.
///
/// `Send`/`Sync` because the span is only ever dereferenced while the
/// `Py_buffer` views acquired for that same call are alive (see the module
/// docs); sessions never reuse spans across calls.
#[derive(Clone, Copy, Debug)]
struct Span {
    ptr: *mut u8,
    byte_len: usize,
}

// SAFETY: see the module-level safety model. Spans are plain addresses into
// memory described by the `PyBuffer` views live for this call; they are handed
// to the spin pool which writes disjoint point ranges only.
unsafe impl Send for Span {}
unsafe impl Sync for Span {}

#[inline]
unsafe fn slice_f64<'a>(span: Span, n: usize) -> &'a [f64] {
    if n == 0 {
        &[]
    } else {
        debug_assert!(span.byte_len >= n * 8);
        // SAFETY: the validator proved 8-byte alignment, `n * 8` bytes of
        // readable memory and no aliasing with any writable output.
        unsafe { std::slice::from_raw_parts(span.ptr as *const f64, n) }
    }
}

#[inline]
unsafe fn slice_f64_mut<'a>(span: Span, n: usize) -> &'a mut [f64] {
    if n == 0 {
        &mut []
    } else {
        debug_assert!(span.byte_len >= n * 8);
        // SAFETY: as above, plus the range is disjoint from every other slice
        // in this call (validator) and `&mut self` serialises session runs.
        unsafe { std::slice::from_raw_parts_mut(span.ptr as *mut f64, n) }
    }
}

#[inline]
unsafe fn slice_c128<'a>(span: Span, n: usize) -> &'a [[f64; 2]] {
    if n == 0 {
        &[]
    } else {
        debug_assert!(span.byte_len >= n * 16);
        // SAFETY: as for `slice_f64`; `[f64; 2]` needs 8-byte alignment.
        unsafe { std::slice::from_raw_parts(span.ptr as *const [f64; 2], n) }
    }
}

#[inline]
unsafe fn slice_c128_mut<'a>(span: Span, n: usize) -> &'a mut [[f64; 2]] {
    if n == 0 {
        &mut []
    } else {
        debug_assert!(span.byte_len >= n * 16);
        // SAFETY: as for `slice_f64_mut`.
        unsafe { std::slice::from_raw_parts_mut(span.ptr as *mut [f64; 2], n) }
    }
}

impl Span {
    fn new(checked: Checked) -> Self {
        Self {
            ptr: checked.range.start as *mut u8,
            byte_len: checked.range.len(),
        }
    }
}

/// Which kernel layout a validated call uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Real,
    /// Interleaved `complex128` inputs and outputs.
    ComplexAos,
    /// Separate real/imaginary planes.
    ComplexSoa,
}

/// A fully validated, `Send` snapshot of one call.
///
/// Rebuilding the slices from this snapshot costs nothing (no validation), which
/// is what lets a bound [`SweepSession`] re-run a sweep with new parameters.
#[derive(Clone, Debug)]
struct Binding {
    kind: Kind,
    n: usize,
    vars: SmallVec<[Span; INLINE_COLS]>,
    vars_im: SmallVec<[Span; INLINE_COLS]>,
    outs: SmallVec<[Span; INLINE_COLS]>,
    outs_im: SmallVec<[Span; INLINE_COLS]>,
}

impl Binding {
    /// Runs the fused multi-output kernel into the bound memory.
    fn eval(
        &self,
        program: &FlatProgram,
        params: &[f64],
        params_im: Option<&[f64]>,
    ) -> Result<(), zym_jit::JitError> {
        let n = self.n;
        match self.kind {
            Kind::Real => {
                let vars: SmallVec<[&[f64]; INLINE_COLS]> = self
                    .vars
                    .iter()
                    .map(|&s| unsafe { slice_f64(s, n) })
                    .collect();
                let mut outs: SmallVec<[&mut [f64]; INLINE_COLS]> = self
                    .outs
                    .iter()
                    .map(|&s| unsafe { slice_f64_mut(s, n) })
                    .collect();
                program.eval_multi_real_into(&vars, params, &mut outs)
            }
            Kind::ComplexAos => {
                let vars: SmallVec<[&[[f64; 2]]; INLINE_COLS]> = self
                    .vars
                    .iter()
                    .map(|&s| unsafe { slice_c128(s, n) })
                    .collect();
                let mut outs: SmallVec<[&mut [[f64; 2]]; INLINE_COLS]> = self
                    .outs
                    .iter()
                    .map(|&s| unsafe { slice_c128_mut(s, n) })
                    .collect();
                program.eval_multi_complex_aos_into(&vars, params, &mut outs)
            }
            Kind::ComplexSoa => {
                let vars_re: SmallVec<[&[f64]; INLINE_COLS]> = self
                    .vars
                    .iter()
                    .map(|&s| unsafe { slice_f64(s, n) })
                    .collect();
                let vars_im: SmallVec<[&[f64]; INLINE_COLS]> = self
                    .vars_im
                    .iter()
                    .map(|&s| unsafe { slice_f64(s, n) })
                    .collect();
                let mut outs_re: SmallVec<[&mut [f64]; INLINE_COLS]> = self
                    .outs
                    .iter()
                    .map(|&s| unsafe { slice_f64_mut(s, n) })
                    .collect();
                let mut outs_im: SmallVec<[&mut [f64]; INLINE_COLS]> = self
                    .outs_im
                    .iter()
                    .map(|&s| unsafe { slice_f64_mut(s, n) })
                    .collect();
                match params_im {
                    Some(im) => program.eval_multi_complex_soa_into(
                        &vars_re,
                        &vars_im,
                        params,
                        im,
                        &mut outs_re,
                        &mut outs_im,
                    ),
                    None => program.eval_multi_complex_soa_real_params_into(
                        &vars_re,
                        &vars_im,
                        params,
                        &mut outs_re,
                        &mut outs_im,
                    ),
                }
            }
        }
    }

    /// Runs `n_corners` blocks of `n_freq` points with a per-corner parameter
    /// vector, reusing the same bound spans and kernel.
    fn eval_param_grid(
        &self,
        program: &FlatProgram,
        param_grid: &[f64],
        n_corners: usize,
        n_freq: usize,
    ) -> Result<(), zym_jit::JitError> {
        if n_corners.checked_mul(n_freq) != Some(self.n) {
            return Err(zym_jit::JitError::ColumnLength {
                column: 0,
                expected: n_freq,
                got: self.n,
            });
        }
        let n_params = program.n_params();
        if param_grid.len() != n_corners * n_params {
            return Err(zym_jit::JitError::ParamMismatch {
                expected: n_corners * n_params,
                got: param_grid.len(),
            });
        }
        let item = match self.kind {
            Kind::ComplexAos => 16,
            Kind::Real | Kind::ComplexSoa => 8,
        };
        let stride = n_freq * item;
        for corner in 0..n_corners {
            let offset = corner * stride;
            let shift = |spans: &SmallVec<[Span; INLINE_COLS]>| {
                spans
                    .iter()
                    .map(|s| Span {
                        ptr: unsafe { s.ptr.add(offset) },
                        byte_len: stride,
                    })
                    .collect::<SmallVec<[Span; INLINE_COLS]>>()
            };
            let sub = Binding {
                kind: self.kind,
                n: n_freq,
                vars: shift(&self.vars),
                vars_im: shift(&self.vars_im),
                outs: shift(&self.outs),
                outs_im: shift(&self.outs_im),
            };
            let params = &param_grid[corner * n_params..(corner + 1) * n_params];
            sub.eval(program, params, None)?;
        }
        Ok(())
    }
    /// Grid variant where the vector input planes hold one shared
    /// `n_freq`-point block and only the output planes are corner-major.
    fn eval_param_grid_shared_vars(
        &self,
        program: &FlatProgram,
        param_grid: &[f64],
        n_corners: usize,
        n_freq: usize,
    ) -> Result<(), zym_jit::JitError> {
        if n_corners.checked_mul(n_freq) != Some(self.n) {
            return Err(zym_jit::JitError::ColumnLength {
                column: 0,
                expected: n_freq,
                got: self.n,
            });
        }
        let n_params = program.n_params();
        if param_grid.len() != n_corners * n_params {
            return Err(zym_jit::JitError::ParamMismatch {
                expected: n_corners * n_params,
                got: param_grid.len(),
            });
        }
        let stride = n_freq * 8;
        let vars: SmallVec<[Span; INLINE_COLS]> = self
            .vars
            .iter()
            .map(|s| Span {
                ptr: s.ptr,
                byte_len: stride,
            })
            .collect();
        let vars_im: SmallVec<[Span; INLINE_COLS]> = self
            .vars_im
            .iter()
            .map(|s| Span {
                ptr: s.ptr,
                byte_len: stride,
            })
            .collect();
        for corner in 0..n_corners {
            let offset = corner * stride;
            let shift = |spans: &SmallVec<[Span; INLINE_COLS]>| {
                spans
                    .iter()
                    .map(|s| Span {
                        ptr: unsafe { s.ptr.add(offset) },
                        byte_len: stride,
                    })
                    .collect::<SmallVec<[Span; INLINE_COLS]>>()
            };
            let sub = Binding {
                kind: self.kind,
                n: n_freq,
                vars: vars.clone(),
                vars_im: vars_im.clone(),
                outs: shift(&self.outs),
                outs_im: shift(&self.outs_im),
            };
            let params = &param_grid[corner * n_params..(corner + 1) * n_params];
            sub.eval(program, params, None)?;
        }
        Ok(())
    }
}

// ----------------------------------------------------------------------
// Buffer collection and validation
// ----------------------------------------------------------------------

/// Collects the buffers of one argument.
///
/// A bare buffer object is accepted when the argument holds a single column
/// (so `eval_into([s], out)` and `eval_into(s, out)` both work for `n_vars = 1`);
/// otherwise `obj` must be a sequence of buffer objects. `None` is accepted for
/// a zero-column argument.
/// Buffer views plus the exporter objects they were acquired from.
type Acquired = (
    SmallVec<[PyUntypedBuffer; INLINE_COLS]>,
    SmallVec<[Py<PyAny>; INLINE_COLS]>,
);

fn collect_buffers(
    obj: Option<&Bound<'_, PyAny>>,
    expected: usize,
    what: &str,
) -> PyResult<Acquired> {
    let mut views: SmallVec<[PyUntypedBuffer; INLINE_COLS]> = SmallVec::new();
    let mut exports: SmallVec<[Py<PyAny>; INLINE_COLS]> = SmallVec::new();
    let Some(obj) = obj else {
        return Ok((views, exports));
    };
    if obj.is_none() {
        return Ok((views, exports));
    }
    // A single buffer object may hold every column (2-D `(K, N)` outputs, or
    // the single column of a one-variable programme). Trying the buffer
    // protocol first also keeps a plain 1-D array from being iterated into
    // scalar elements, which would produce a confusing error.
    if let Ok(buf) = PyUntypedBuffer::get(obj) {
        views.push(buf);
        exports.push(obj.clone().unbind());
        return Ok((views, exports));
    }
    for item in obj.try_iter()? {
        let item = item?;
        if item.is_none() {
            continue;
        }
        if exports.len() >= expected {
            return Err(value(format!(
                "expected {expected} {what} buffer(s), got more than {expected}"
            )));
        }
        views.push(buffer_check::get_buffer(&item)?);
        exports.push(item.unbind());
    }
    Ok((views, exports))
}

/// Collects a flat `f64` list (list, tuple or iterable of numbers).
fn collect_f64_list(obj: &Bound<'_, PyAny>, what: &str) -> PyResult<Vec<f64>> {
    let mut out = Vec::new();
    for item in obj.try_iter()? {
        out.push(
            item?
                .extract::<f64>()
                .map_err(|_| type_err(format!("{what} must contain floats")))?,
        );
    }
    Ok(out)
}

/// Materializes a possibly-iterable argument exactly once into a stable list.
///
/// A single buffer object is kept as one item; a `None` argument is empty. The
/// list is what all subsequent passes iterate, so a caller's generator is never
/// consumed twice.
fn materialize_buffers(obj: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<Py<PyAny>>> {
    let Some(obj) = obj else {
        return Ok(Vec::new());
    };
    if obj.is_none() {
        return Ok(Vec::new());
    }
    if PyUntypedBuffer::get(obj).is_ok() {
        return Ok(vec![obj.clone().unbind()]);
    }
    let mut out = Vec::new();
    for item in obj.try_iter()? {
        let item = item?;
        if !item.is_none() {
            out.push(item.unbind());
        }
    }
    Ok(out)
}

/// Materializes an `Expr` or an iterable of outputs exactly once.
fn materialize_exprs(obj: &Bound<'_, PyAny>) -> PyResult<Vec<Py<PyAny>>> {
    if obj.cast::<PyExpr>().is_ok() {
        return Ok(vec![obj.clone().unbind()]);
    }
    let mut out = Vec::new();
    for item in obj.try_iter()? {
        out.push(item?.unbind());
    }
    Ok(out)
}

/// Expands `K` input planes (one buffer per variable).
fn expand_inputs(
    bufs: &[PyUntypedBuffer],
    expected: usize,
    elem: Elem,
    what: &str,
) -> PyResult<SmallVec<[Checked; INLINE_COLS]>> {
    if bufs.len() != expected {
        return Err(value(format!(
            "expected {expected} {what} buffer(s), got {}",
            bufs.len()
        )));
    }
    let mut out = SmallVec::new();
    for b in bufs {
        out.push(buffer_check::check_py_buffer(b, elem, Role::Input)?);
    }
    Ok(out)
}

/// Expands the output side into exactly `k` row descriptors.
///
/// Accepts either one buffer (`(N,)` for a single-output program, `(K, N)`
/// otherwise) or `K` separate `(N,)` buffers.
fn expand_outputs(
    bufs: &[PyUntypedBuffer],
    k: usize,
    elem: Elem,
    what: &str,
) -> PyResult<SmallVec<[Checked; INLINE_COLS]>> {
    let mut out: SmallVec<[Checked; INLINE_COLS]> = SmallVec::new();
    if bufs.len() == 1 {
        let checked = buffer_check::check_py_buffer(&bufs[0], elem, Role::Output { n_outputs: k })?;
        if checked.rows == 1 {
            out.push(checked);
        } else {
            for row in 0..k {
                out.push(Checked {
                    range: checked.row_range(row, elem),
                    n: checked.n,
                    rows: 1,
                });
            }
        }
        return Ok(out);
    }
    if bufs.len() != k {
        return Err(value(format!(
            "expected 1 or {k} {what} buffer(s), got {}",
            bufs.len()
        )));
    }
    for b in bufs {
        out.push(buffer_check::check_py_buffer(
            b,
            elem,
            Role::Output { n_outputs: 1 },
        )?);
    }
    Ok(out)
}

/// Validates one whole call and produces its `Send` snapshot.
fn validate(
    program: &FlatProgram,
    kind: Kind,
    vars: &[PyUntypedBuffer],
    vars_im: &[PyUntypedBuffer],
    outs: &[PyUntypedBuffer],
    outs_im: &[PyUntypedBuffer],
) -> PyResult<Binding> {
    let n_vars = program.n_vars();
    let n_outs = program.n_outputs();
    let (elem_in, elem_out, soa) = match kind {
        Kind::Real => (Elem::F64, Elem::F64, false),
        Kind::ComplexAos => (Elem::Complex128, Elem::Complex128, false),
        Kind::ComplexSoa => (Elem::F64, Elem::F64, true),
    };
    let in_planes = expand_inputs(vars, n_vars, elem_in, "input")?;
    let out_planes = expand_outputs(outs, n_outs, elem_out, "output")?;
    let in_planes_im = if soa {
        expand_inputs(vars_im, n_vars, elem_in, "imaginary input")?
    } else {
        if !vars_im.is_empty() {
            return Err(value("this entry point takes no imaginary input planes"));
        }
        SmallVec::new()
    };
    let out_planes_im = if soa {
        expand_outputs(outs_im, n_outs, elem_out, "imaginary output")?
    } else {
        if !outs_im.is_empty() {
            return Err(value("this entry point takes no imaginary output planes"));
        }
        SmallVec::new()
    };

    // All buffers describe the same point count.
    let mut n: Option<usize> = None;
    let mut merge = |ni: usize, what: &str| -> PyResult<()> {
        match n {
            None => {
                n = Some(ni);
                Ok(())
            }
            Some(expect) if ni != expect => {
                Err(value(format!("{what} has {ni} points, expected {expect}")))
            }
            Some(_) => Ok(()),
        }
    };
    for (i, c) in in_planes.iter().enumerate() {
        merge(c.n, &format!("input {i}"))?;
    }
    for (i, c) in in_planes_im.iter().enumerate() {
        merge(c.n, &format!("imaginary input {i}"))?;
    }
    for (i, c) in out_planes.iter().enumerate() {
        merge(c.n, &format!("output {i}"))?;
    }
    for (i, c) in out_planes_im.iter().enumerate() {
        merge(c.n, &format!("imaginary output {i}"))?;
    }
    let n = n.unwrap_or(0);

    let out_ranges: SmallVec<[ByteRange; INLINE_COLS]> = out_planes
        .iter()
        .chain(out_planes_im.iter())
        .map(|c| c.range)
        .collect();
    let in_ranges: SmallVec<[ByteRange; INLINE_COLS]> = in_planes
        .iter()
        .chain(in_planes_im.iter())
        .map(|c| c.range)
        .collect();
    buffer_check::check_disjoint(&out_ranges, &in_ranges).map_err(value)?;

    Ok(Binding {
        kind,
        n,
        vars: in_planes.iter().map(|c| Span::new(*c)).collect(),
        vars_im: in_planes_im.iter().map(|c| Span::new(*c)).collect(),
        outs: out_planes.iter().map(|c| Span::new(*c)).collect(),
        outs_im: out_planes_im.iter().map(|c| Span::new(*c)).collect(),
    })
}

/// Collects a small `params` sequence into a stack vector while the GIL is
/// still held, so a caller may even pass a slice of an output buffer.
fn collect_params(
    obj: Option<&Bound<'_, PyAny>>,
    expected: usize,
    what: &str,
) -> PyResult<SmallVec<[f64; INLINE_PARAMS]>> {
    let mut out: SmallVec<[f64; INLINE_PARAMS]> = SmallVec::new();
    if let Some(obj) = obj {
        if !obj.is_none() {
            for item in obj.try_iter()? {
                // Bound the consumption: an infinite iterable must error, not
                // hang or exhaust memory.
                if out.len() == expected {
                    return Err(value(format!(
                        "expected {expected} {what} value(s), got more than {expected}"
                    )));
                }
                out.push(item?.extract::<f64>()?);
            }
        }
    }
    if out.len() != expected {
        return Err(value(format!(
            "expected {expected} {what} value(s), got {}",
            out.len()
        )));
    }
    Ok(out)
}

// ----------------------------------------------------------------------
// CompiledProgram
// ----------------------------------------------------------------------

/// A compiled multi-output numerical program.
///
/// The programme is immutable: the same object can be evaluated concurrently
/// from any number of Python threads with different `params`.
#[pyclass(name = "CompiledProgram", module = "zym", frozen)]
pub struct CompiledProgram {
    pub(crate) program: Arc<FlatProgram>,
}

impl CompiledProgram {
    pub(crate) fn new(program: FlatProgram) -> Self {
        Self {
            program: Arc::new(program),
        }
    }

    /// Validates and snapshots a single call, keeping its `Py_buffer` views
    /// alive for one evaluation.
    fn prepare(
        &self,
        kind: Kind,
        vars: Option<&Bound<'_, PyAny>>,
        vars_im: Option<&Bound<'_, PyAny>>,
        outs: &Bound<'_, PyAny>,
        outs_im: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<(SmallVec<[PyUntypedBuffer; INLINE_COLS]>, Binding)> {
        let (in_bufs, in_exports) = collect_buffers(vars, self.program.n_vars(), "input")?;
        let (in_im_bufs, in_im_exports) =
            collect_buffers(vars_im, self.program.n_vars(), "imaginary input")?;
        let (out_bufs, out_exports) =
            collect_buffers(Some(outs), self.program.n_outputs(), "output")?;
        let (out_im_bufs, out_im_exports) =
            collect_buffers(outs_im, self.program.n_outputs(), "imaginary output")?;
        let bound = validate(
            &self.program,
            kind,
            &in_bufs,
            &in_im_bufs,
            &out_bufs,
            &out_im_bufs,
        )?;
        let mut pinned: SmallVec<[PyUntypedBuffer; INLINE_COLS]> = SmallVec::new();
        pinned.extend(in_bufs);
        pinned.extend(in_im_bufs);
        pinned.extend(out_bufs);
        pinned.extend(out_im_bufs);
        // The exporter objects only need to live as long as the views for a
        // one-shot call; `pinned` owns the views and dropping it releases
        // them before the exporters go out of scope.
        drop((in_exports, in_im_exports, out_exports, out_im_exports));
        Ok((pinned, bound))
    }

    /// Validates a grid call where vars are one shared block and outputs are
    /// `n_corners` blocks.
    fn prepare_grid(
        &self,
        kind: Kind,
        n_corners: usize,
        vars: Option<&Bound<'_, PyAny>>,
        vars_im: Option<&Bound<'_, PyAny>>,
        outs: &Bound<'_, PyAny>,
        outs_im: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<(SmallVec<[PyUntypedBuffer; INLINE_COLS]>, Binding, usize)> {
        let (in_bufs, in_exports) = collect_buffers(vars, self.program.n_vars(), "input")?;
        let (in_im_bufs, in_im_exports) =
            collect_buffers(vars_im, self.program.n_vars(), "imaginary input")?;
        let (out_bufs, out_exports) =
            collect_buffers(Some(outs), self.program.n_outputs(), "output")?;
        let (out_im_bufs, out_im_exports) =
            collect_buffers(outs_im, self.program.n_outputs(), "imaginary output")?;
        let in_planes = expand_inputs(&in_bufs, self.program.n_vars(), Elem::F64, "input")?;
        let in_planes_im = expand_inputs(
            &in_im_bufs,
            self.program.n_vars(),
            Elem::F64,
            "imaginary input",
        )?;
        let n_freq = in_planes.first().map(|p| p.n).unwrap_or(0);
        if in_planes.iter().any(|p| p.n != n_freq) || in_planes_im.iter().any(|p| p.n != n_freq) {
            return Err(value("all input planes must have the same point count"));
        }
        let n_total = n_freq
            .checked_mul(n_corners)
            .ok_or_else(|| value("corner point count overflow"))?;
        let out_planes = expand_outputs(&out_bufs, self.program.n_outputs(), Elem::F64, "output")?;
        let out_planes_im = expand_outputs(
            &out_im_bufs,
            self.program.n_outputs(),
            Elem::F64,
            "imaginary output",
        )?;
        if out_planes.iter().any(|p| p.n != n_total) || out_planes_im.iter().any(|p| p.n != n_total)
        {
            return Err(value(format!(
                "output planes must hold {n_total} points (n_corners * n_freq)"
            )));
        }
        let _ = kind;
        let bound = Binding {
            kind: Kind::ComplexSoa,
            n: n_total,
            vars: in_planes.iter().map(|p| Span::new(*p)).collect(),
            vars_im: in_planes_im.iter().map(|p| Span::new(*p)).collect(),
            outs: out_planes.iter().map(|p| Span::new(*p)).collect(),
            outs_im: out_planes_im.iter().map(|p| Span::new(*p)).collect(),
        };
        let mut pinned: SmallVec<[PyUntypedBuffer; INLINE_COLS]> = SmallVec::new();
        pinned.extend(in_bufs);
        pinned.extend(in_im_bufs);
        pinned.extend(out_bufs);
        pinned.extend(out_im_bufs);
        drop((in_exports, in_im_exports, out_exports, out_im_exports));
        Ok((pinned, bound, n_freq))
    }

    /// Collects the exporter objects for a [`SweepSession`] and validates the
    /// initial binding.
    ///
    /// The `Py_buffer` views are intentionally dropped after validation: a
    /// held view does not stop NumPy from moving the data, so every
    /// `run_params` re-acquires and re-validates them instead.
    fn prepare_session(
        &self,
        kind: Kind,
        vars: Option<&Bound<'_, PyAny>>,
        vars_im: Option<&Bound<'_, PyAny>>,
        outs: &Bound<'_, PyAny>,
        outs_im: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<(Exporters, Binding)> {
        let (in_bufs, in_exports) = collect_buffers(vars, self.program.n_vars(), "input")?;
        let (in_im_bufs, in_im_exports) =
            collect_buffers(vars_im, self.program.n_vars(), "imaginary input")?;
        let (out_bufs, out_exports) =
            collect_buffers(Some(outs), self.program.n_outputs(), "output")?;
        let (out_im_bufs, out_im_exports) =
            collect_buffers(outs_im, self.program.n_outputs(), "imaginary output")?;
        let bound = validate(
            &self.program,
            kind,
            &in_bufs,
            &in_im_bufs,
            &out_bufs,
            &out_im_bufs,
        )?;
        drop((in_bufs, in_im_bufs, out_bufs, out_im_bufs));
        Ok((
            Exporters {
                vars: in_exports,
                vars_im: in_im_exports,
                outs: out_exports,
                outs_im: out_im_exports,
            },
            bound,
        ))
    }
}

/// The Python buffer-exporter objects retained by a [`SweepSession`].
///
/// Keeping the objects alive is enough to keep them from being garbage
/// collected; the memory itself is re-validated through fresh
/// [`PyUntypedBuffer`] views on every run.
struct Exporters {
    vars: SmallVec<[Py<PyAny>; INLINE_COLS]>,
    vars_im: SmallVec<[Py<PyAny>; INLINE_COLS]>,
    outs: SmallVec<[Py<PyAny>; INLINE_COLS]>,
    outs_im: SmallVec<[Py<PyAny>; INLINE_COLS]>,
}

impl Exporters {
    /// Re-acquires a fresh `Py_buffer` view for every retained exporter.
    ///
    /// The returned views must stay alive for the whole evaluation; dropping
    /// them releases the CPython buffer references.
    fn acquire(&self, py: Python<'_>) -> PyResult<Acquired4> {
        fn acquire_group(
            py: Python<'_>,
            objs: &[Py<PyAny>],
        ) -> PyResult<SmallVec<[PyUntypedBuffer; INLINE_COLS]>> {
            let mut views: SmallVec<[PyUntypedBuffer; INLINE_COLS]> = SmallVec::new();
            for obj in objs {
                views.push(buffer_check::get_buffer(obj.bind(py))?);
            }
            Ok(views)
        }
        Ok((
            acquire_group(py, &self.vars)?,
            acquire_group(py, &self.vars_im)?,
            acquire_group(py, &self.outs)?,
            acquire_group(py, &self.outs_im)?,
        ))
    }

    fn clear(&mut self) {
        self.vars.clear();
        self.vars_im.clear();
        self.outs.clear();
        self.outs_im.clear();
    }
}

type Acquired4 = (
    SmallVec<[PyUntypedBuffer; INLINE_COLS]>,
    SmallVec<[PyUntypedBuffer; INLINE_COLS]>,
    SmallVec<[PyUntypedBuffer; INLINE_COLS]>,
    SmallVec<[PyUntypedBuffer; INLINE_COLS]>,
);

#[pymethods]
impl CompiledProgram {
    fn __repr__(&self) -> String {
        format!(
            "<zym.CompiledProgram: {} output(s), {} var(s), {} param(s), {} instruction(s)>",
            self.program.n_outputs(),
            self.program.n_vars(),
            self.program.n_params(),
            self.program.ssa_count()
        )
    }

    /// Number of fused outputs (`K`).
    #[getter]
    fn num_outputs(&self) -> usize {
        self.program.n_outputs()
    }

    /// Number of per-point vector inputs.
    #[getter]
    fn num_vars(&self) -> usize {
        self.program.n_vars()
    }

    /// Number of per-sweep scalar parameters.
    #[getter]
    fn num_params(&self) -> usize {
        self.program.n_params()
    }

    /// Whether the programme reads per-sweep parameters.
    #[getter]
    fn has_params(&self) -> bool {
        self.program.has_params()
    }

    /// Number of flattened three-address instructions.
    #[getter]
    fn num_instructions(&self) -> usize {
        self.program.ssa_count()
    }

    /// WGSL source for the Tier-2 GPU path.
    #[pyo3(signature = (precision="f32"))]
    fn emit_wgsl(&self, precision: &str) -> PyResult<String> {
        let profile = match precision {
            "f32" => WgslProfile::F32,
            "f64" => WgslProfile::F64,
            other => {
                return Err(value(format!(
                    "precision must be \"f32\" or \"f64\", got {other:?}"
                )))
            }
        };
        zym_jit::emit_wgsl(&self.program, profile).map_err(from_jit)
    }

    /// `float64` evaluation into a caller-owned buffer.
    #[pyo3(signature = (vars, out, params=None))]
    fn eval_into(
        &self,
        py: Python<'_>,
        vars: Option<&Bound<'_, PyAny>>,
        out: &Bound<'_, PyAny>,
        params: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let params = collect_params(params, self.program.n_params(), "params")?;
        let (_pinned, bound) = self.prepare(Kind::Real, vars, None, out, None)?;
        let program = Arc::clone(&self.program);
        py.detach(move || bound.eval(&program, &params, None).map_err(from_jit))
    }

    /// `complex128` evaluation (interleaved real/imaginary) into a caller-owned
    /// buffer.
    #[pyo3(signature = (vars, out, params=None))]
    fn eval_complex_into(
        &self,
        py: Python<'_>,
        vars: Option<&Bound<'_, PyAny>>,
        out: &Bound<'_, PyAny>,
        params: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let params = collect_params(params, self.program.n_params(), "params")?;
        let (_pinned, bound) = self.prepare(Kind::ComplexAos, vars, None, out, None)?;
        let program = Arc::clone(&self.program);
        py.detach(move || bound.eval(&program, &params, None).map_err(from_jit))
    }

    /// Complex SoA evaluation into separate real/imaginary planes.
    ///
    /// `params_im` selects the complex-parameter kernel; when it is `None` the
    /// real-only parameter kernel is used (the usual case for R/L/C values).
    #[pyo3(signature = (vars_re, vars_im, out_re, out_im, params=None, *, params_im=None))]
    fn eval_complex_soa_into(
        &self,
        py: Python<'_>,
        vars_re: Option<&Bound<'_, PyAny>>,
        vars_im: Option<&Bound<'_, PyAny>>,
        out_re: &Bound<'_, PyAny>,
        out_im: &Bound<'_, PyAny>,
        params: Option<&Bound<'_, PyAny>>,
        params_im: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let params = collect_params(params, self.program.n_params(), "params")?;
        let params_im = match params_im {
            Some(_) => Some(collect_params(
                params_im,
                self.program.n_params(),
                "imaginary params",
            )?),
            None => None,
        };
        let (_pinned, bound) =
            self.prepare(Kind::ComplexSoa, vars_re, vars_im, out_re, Some(out_im))?;
        let program = Arc::clone(&self.program);
        py.detach(move || {
            bound
                .eval(&program, &params, params_im.as_deref())
                .map_err(from_jit)
        })
    }

    /// One-call multi-corner complex SoA grid.
    ///
    /// `vars_re` / `vars_im` are the shared frequency columns; `param_grid`
    /// is corner-major `n_corners * n_params`; each output buffer is
    /// `n_corners * n_freq`.
    #[pyo3(signature = (vars_re, vars_im, out_re, out_im, param_grid, n_corners))]
    fn sweep_param_grid_into(
        &self,
        py: Python<'_>,
        vars_re: &Bound<'_, PyAny>,
        vars_im: &Bound<'_, PyAny>,
        out_re: &Bound<'_, PyAny>,
        out_im: &Bound<'_, PyAny>,
        param_grid: &Bound<'_, PyAny>,
        n_corners: usize,
    ) -> PyResult<()> {
        let params = collect_f64_list(param_grid, "param_grid")?;
        let (_pinned, bound, n_freq) = self.prepare_grid(
            Kind::ComplexSoa,
            n_corners,
            Some(vars_re),
            Some(vars_im),
            out_re,
            Some(out_im),
        )?;
        let program = Arc::clone(&self.program);
        py.detach(move || {
            bound
                .eval_param_grid_shared_vars(&program, &params, n_corners, n_freq)
                .map_err(from_jit)
        })
    }

    /// Allocating `float64` convenience wrapper.
    ///
    /// Returns one array for a single-output programme, a tuple of arrays
    /// otherwise. Uses NumPy when importable and `array.array('d')` otherwise.
    #[pyo3(signature = (vars, params=None))]
    fn eval(
        &self,
        py: Python<'_>,
        vars: Option<&Bound<'_, PyAny>>,
        params: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        // Materialize `vars` once: a generator cannot be probed and then
        // iterated again (it would silently look like zero columns).
        let items = materialize_buffers(vars)?;
        let n = self.discover_n_items(py, &items, Elem::F64)?;
        let outs = alloc_zeros(py, self.program.n_outputs(), n, false)?;
        let vars = PyList::new(py, items.iter().map(|b| b.clone_ref(py)))?;
        let list = PyList::new(py, outs.iter().map(|b| b.clone_ref(py)))?;
        self.eval_into(py, Some(vars.as_any()), list.as_any(), params)?;
        finish_outputs(py, outs)
    }

    /// Allocating `complex128` convenience wrapper.
    #[pyo3(signature = (vars, params=None))]
    fn eval_complex(
        &self,
        py: Python<'_>,
        vars: Option<&Bound<'_, PyAny>>,
        params: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let items = materialize_buffers(vars)?;
        let n = self.discover_n_items(py, &items, Elem::Complex128)?;
        let outs = alloc_zeros(py, self.program.n_outputs(), n, true)?;
        let vars = PyList::new(py, items.iter().map(|b| b.clone_ref(py)))?;
        let list = PyList::new(py, outs.iter().map(|b| b.clone_ref(py)))?;
        self.eval_complex_into(py, Some(vars.as_any()), list.as_any(), params)?;
        finish_outputs(py, outs)
    }

    /// Pins a real `(vars, out)` pair for repeated parameter sweeps.
    #[pyo3(signature = (vars, out))]
    fn bind_real(
        &self,
        vars: Option<&Bound<'_, PyAny>>,
        out: &Bound<'_, PyAny>,
    ) -> PyResult<SweepSession> {
        let (exporters, bound) = self.prepare_session(Kind::Real, vars, None, out, None)?;
        Ok(SweepSession::new(
            Arc::clone(&self.program),
            exporters,
            bound,
        ))
    }

    /// Pins a `complex128` `(vars, out)` pair for repeated parameter sweeps.
    #[pyo3(signature = (vars, out))]
    fn bind_complex(
        &self,
        vars: Option<&Bound<'_, PyAny>>,
        out: &Bound<'_, PyAny>,
    ) -> PyResult<SweepSession> {
        let (exporters, bound) = self.prepare_session(Kind::ComplexAos, vars, None, out, None)?;
        Ok(SweepSession::new(
            Arc::clone(&self.program),
            exporters,
            bound,
        ))
    }

    /// Pins a complex SoA quadruple for repeated parameter sweeps.
    #[pyo3(signature = (vars_re, vars_im, out_re, out_im))]
    fn bind_complex_soa(
        &self,
        vars_re: Option<&Bound<'_, PyAny>>,
        vars_im: Option<&Bound<'_, PyAny>>,
        out_re: &Bound<'_, PyAny>,
        out_im: &Bound<'_, PyAny>,
    ) -> PyResult<SweepSession> {
        let (exporters, bound) =
            self.prepare_session(Kind::ComplexSoa, vars_re, vars_im, out_re, Some(out_im))?;
        Ok(SweepSession::new(
            Arc::clone(&self.program),
            exporters,
            bound,
        ))
    }

    /// Canonical name for the real `float64` evaluation ([`Self::eval`]).
    #[pyo3(signature = (vars, params=None))]
    fn eval_real(
        &self,
        py: Python<'_>,
        vars: Option<&Bound<'_, PyAny>>,
        params: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        self.eval(py, vars, params)
    }

    /// Canonical name for [`Self::bind_real`].
    #[pyo3(signature = (vars, out))]
    fn create_real_session(
        &self,
        vars: Option<&Bound<'_, PyAny>>,
        out: &Bound<'_, PyAny>,
    ) -> PyResult<SweepSession> {
        self.bind_real(vars, out)
    }

    /// Canonical name for [`Self::bind_complex`].
    #[pyo3(signature = (vars, out))]
    fn create_complex_session(
        &self,
        vars: Option<&Bound<'_, PyAny>>,
        out: &Bound<'_, PyAny>,
    ) -> PyResult<SweepSession> {
        self.bind_complex(vars, out)
    }

    /// Canonical name for [`Self::bind_complex_soa`].
    #[pyo3(signature = (vars_re, vars_im, out_re, out_im))]
    fn create_complex_soa_session(
        &self,
        vars_re: Option<&Bound<'_, PyAny>>,
        vars_im: Option<&Bound<'_, PyAny>>,
        out_re: &Bound<'_, PyAny>,
        out_im: &Bound<'_, PyAny>,
    ) -> PyResult<SweepSession> {
        self.bind_complex_soa(vars_re, vars_im, out_re, out_im)
    }
}

impl CompiledProgram {
    /// Point count implied by already-materialized input exporters.
    fn discover_n_items(&self, py: Python<'_>, items: &[Py<PyAny>], elem: Elem) -> PyResult<usize> {
        if let Some(first) = items.first() {
            let view = buffer_check::get_buffer(first.bind(py))?;
            return Ok(buffer_check::check_py_buffer(&view, elem, Role::Input)?.n);
        }
        // No variables (a parameter-only programme): every point is identical,
        // so a single point is the only useful batch size.
        Err(value(
            "cannot infer the point count without any input buffer; use the *_into methods",
        ))
    }
}

/// Allocates `k` zeroed 1-D output buffers (NumPy when available).
fn alloc_zeros(py: Python<'_>, k: usize, n: usize, complex: bool) -> PyResult<Vec<Py<PyAny>>> {
    if let Ok(np) = py.import("numpy") {
        let zeros = np.getattr("zeros")?;
        let mut out = Vec::with_capacity(k);
        for _ in 0..k {
            let arr = if complex {
                zeros.call(
                    (n,),
                    Some(&{
                        let d = pyo3::types::PyDict::new(py);
                        d.set_item("dtype", np.getattr("complex128")?)?;
                        d
                    }),
                )?
            } else {
                zeros.call1((n,))?
            };
            out.push(arr.unbind());
        }
        return Ok(out);
    }
    let array = py.import("array")?;
    if complex {
        // No `array` typecode for complex values; build Python complex lists.
        let mut out = Vec::with_capacity(k);
        for _ in 0..k {
            let lst = pyo3::types::PyList::empty(py);
            out.push(lst.into_any().unbind());
        }
        return Ok(out);
    }
    let mut out = Vec::with_capacity(k);
    for _ in 0..k {
        let zeros = vec![0.0f64; n];
        let arr = array.call_method1("array", ("d", zeros))?;
        out.push(arr.unbind());
    }
    Ok(out)
}

/// Packs the allocated 1-D buffers into the documented return shape.
fn finish_outputs(py: Python<'_>, mut outs: Vec<Py<PyAny>>) -> PyResult<Py<PyAny>> {
    if outs.len() == 1 {
        return Ok(outs.pop().expect("one output"));
    }
    Ok(PyTuple::new(py, outs)?.into_any().unbind())
}

// ----------------------------------------------------------------------
// SweepSession
// ----------------------------------------------------------------------

/// A bound [`CompiledProgram`] + buffer exporters for repeated parameter
/// sweeps.
///
/// The exporter objects are retained, but the actual memory is re-acquired and
/// re-validated (alignment, format, C-contiguity, shape, writability,
/// disjointness) on **every** `run_params`. This is required because holding a
/// `Py_buffer` does not stop a NumPy array from being resized or moved; it
/// costs about a hundred nanoseconds per buffer and prevents a stale-pointer
/// write. The class is `unsendable`, and `run_params`/`close` take
/// `&mut self`, so PyO3 rejects concurrent cross-thread use.
#[pyclass(name = "SweepSession", module = "zym", unsendable)]
pub struct SweepSession {
    program: Arc<FlatProgram>,
    /// Retained buffer-exporting Python objects (inputs and outputs).
    exporters: Exporters,
    /// Last validated snapshot; also carries the point count and layout.
    bound: Binding,
    closed: bool,
}

impl SweepSession {
    fn new(program: Arc<FlatProgram>, exporters: Exporters, bound: Binding) -> Self {
        // Long-lived session: compile the native kernel once at creation.
        #[cfg(all(
            target_arch = "x86_64",
            any(target_os = "linux", target_os = "macos", target_os = "windows")
        ))]
        {
            if bound.n >= 64 {
                let _ = program.prepare_native_auto(bound.kind != Kind::Real);
            }
        }
        Self {
            program,
            exporters,
            bound,
            closed: false,
        }
    }

    fn ensure_open(&self) -> PyResult<()> {
        if self.closed {
            Err(value("SweepSession is closed"))
        } else {
            Ok(())
        }
    }
}

#[pymethods]
impl SweepSession {
    fn __repr__(&self) -> String {
        format!(
            "<zym.SweepSession: {} output(s), {} var(s), {} param(s), {} point(s), {}>",
            self.program.n_outputs(),
            self.program.n_vars(),
            self.program.n_params(),
            self.bound.n,
            if self.closed { "closed" } else { "open" }
        )
    }

    #[getter]
    fn num_points(&self) -> usize {
        self.bound.n
    }

    #[getter]
    fn closed(&self) -> bool {
        self.closed
    }

    fn __enter__(slf: PyRefMut<'_, Self>) -> PyRefMut<'_, Self> {
        slf
    }

    fn __exit__(
        &mut self,
        py: Python<'_>,
        _ty: &Bound<'_, PyAny>,
        _val: &Bound<'_, PyAny>,
        _tb: &Bound<'_, PyAny>,
    ) -> PyResult<bool> {
        self.close(py)?;
        Ok(false)
    }

    /// Releases the retained buffer-exporter objects. Idempotent.
    fn close(&mut self, _py: Python<'_>) -> PyResult<()> {
        self.closed = true;
        self.exporters.clear();
        Ok(())
    }

    /// One-call multi-corner grid over the bound planes.
    ///
    /// The pinned points are `n_corners` blocks of `n_freq` points and
    /// `param_grid` is corner-major `n_corners * n_params`.
    #[pyo3(signature = (param_grid, n_corners, n_freq))]
    fn run_param_grid(
        &mut self,
        py: Python<'_>,
        param_grid: &Bound<'_, PyAny>,
        n_corners: usize,
        n_freq: usize,
    ) -> PyResult<()> {
        self.ensure_open()?;
        let params = collect_f64_list(param_grid, "param_grid")?;
        let (in_vars, in_vars_im, out_vars, out_vars_im) = self.exporters.acquire(py)?;
        let bound = validate(
            &self.program,
            self.bound.kind,
            &in_vars,
            &in_vars_im,
            &out_vars,
            &out_vars_im,
        )?;
        self.bound = bound.clone();
        let program = Arc::clone(&self.program);
        py.detach(move || {
            bound
                .eval_param_grid(&program, &params, n_corners, n_freq)
                .map_err(from_jit)
        })
    }

    /// Re-evaluates the bound buffers with a new parameter vector.
    #[pyo3(signature = (params=None, *, params_im=None))]
    fn run_params(
        &mut self,
        py: Python<'_>,
        params: Option<&Bound<'_, PyAny>>,
        params_im: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.ensure_open()?;
        // Copy the (small) parameter vectors while the GIL is held: a caller
        // may pass a slice of the bound output buffer without any aliasing.
        let params = collect_params(params, self.program.n_params(), "params")?;
        let params_im = match params_im {
            Some(o) => Some(collect_params(
                Some(o),
                self.program.n_params(),
                "imaginary params",
            )?),
            None => None,
        };
        if params_im.is_some() && self.bound.kind != Kind::ComplexSoa {
            return Err(value(
                "params_im is only meaningful for a bind_complex_soa() session",
            ));
        }
        // A `Py_buffer` does not pin NumPy memory: `ndarray.resize(...,
        // refcheck=False)` can move/free it. Re-acquire fresh views from the
        // retained exporter objects and re-run every check before touching any
        // span. The views are locals and stay alive until this call (including
        // the `detach` region) returns.
        let (in_vars, in_vars_im, out_vars, out_vars_im) = self.exporters.acquire(py)?;
        let bound = validate(
            &self.program,
            self.bound.kind,
            &in_vars,
            &in_vars_im,
            &out_vars,
            &out_vars_im,
        )?;
        // Publish the fresh point count/shape for `num_points`/`__repr__`.
        self.bound = bound;
        let eval = self.bound.clone();
        let program = Arc::clone(&self.program);
        let result = py.detach(move || {
            eval.eval(&program, &params, params_im.as_deref())
                .map_err(from_jit)
        });
        // Explicitly release the re-acquired buffer views after the kernel has
        // finished (and before Python can run arbitrary code again).
        drop((in_vars, in_vars_im, out_vars, out_vars_im));
        result
    }
}

impl Drop for SweepSession {
    fn drop(&mut self) {
        // Idempotent: `close()` drains the vector, so this is a no-op when the
        // user closed the session explicitly.
        self.closed = true;
    }
}

// ----------------------------------------------------------------------
// zym.compile
// ----------------------------------------------------------------------

/// Materializes a symbol argument (`Expr`, name, or iterable of either) once.
fn materialize_symbol_args<'py>(
    obj: Option<&Bound<'py, PyAny>>,
) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let Some(obj) = obj else {
        return Ok(Vec::new());
    };
    if obj.is_none() {
        return Ok(Vec::new());
    }
    if obj.cast::<PyExpr>().is_ok() || obj.extract::<String>().is_ok() {
        return Ok(vec![obj.clone()]);
    }
    obj.try_iter()?.collect()
}

/// Resolves materialized symbol arguments into `SymbolId`s under one lock.
fn resolve_symbols(
    arena: &Arena,
    ctx: &Arc<crate::context::CtxState>,
    items: &[Bound<'_, PyAny>],
) -> PyResult<Vec<zym_core::SymbolId>> {
    items
        .iter()
        .map(|item| crate::expr::coerce_symbol(arena, ctx, item))
        .collect()
}

/// `zym.compile(outputs, vars, params=None)`.
#[pyfunction]
#[pyo3(signature = (outputs, vars=None, params=None))]
pub fn compile(
    py: Python<'_>,
    outputs: &Bound<'_, PyAny>,
    vars: Option<&Bound<'_, PyAny>>,
    params: Option<&Bound<'_, PyAny>>,
) -> PyResult<CompiledProgram> {
    // Materialize the outputs exactly once: probing `.next()` on a generator
    // would silently drop its first expression.
    let items = materialize_exprs(outputs)?;
    if items.is_empty() {
        return Err(value("compile() needs at least one output"));
    }
    let ctx = {
        let first = items[0]
            .bind(py)
            .cast::<PyExpr>()
            .map_err(|_| type_err("outputs must be an Expr or a sequence of Expr"))?;
        Arc::clone(&first.get().ctx)
    };
    // Every Python callback (`__float__`, `__iter__`, ...) happens before the
    // arena lock; the lock only interns already-extracted values.
    let var_items = materialize_symbol_args(vars)?;
    let param_items = materialize_symbol_args(params)?;
    let pending: Vec<crate::expr::Coerced> = items
        .iter()
        .map(|item| crate::expr::prepare(&ctx, item.bind(py)))
        .collect::<PyResult<_>>()?;
    let (out_ids, var_syms, param_syms) = {
        let arena = ctx.read()?;
        let out_ids = crate::expr::mount_all(&arena, &pending)?;
        let var_syms = resolve_symbols(&arena, &ctx, &var_items)?;
        let param_syms = resolve_symbols(&arena, &ctx, &param_items)?;
        (out_ids, var_syms, param_syms)
    };

    let program = py.detach(move || -> PyResult<FlatProgram> {
        let arena = ctx.read()?;
        zym_jit::compile_multi(&arena, &out_ids, &var_syms, &param_syms).map_err(from_jit)
    })?;
    Ok(CompiledProgram::new(program))
}
