//! Phase 6C.1 acceptance tests: fused multi-output lowering (shared CSE +
//! pinned output slots), per-sweep scalar `params` without recompilation,
//! zero-allocation real / complex-SoA / AoS-`complex128` batch kernels, L1 tile
//! and spin-pool chunk boundaries, and `naga`-validated multi-output WGSL.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_jit::*;

const B: RegionKind = RegionKind::Base;

// ----------------------------------------------------------------------
// Allocation counter
// ----------------------------------------------------------------------

struct CountingAlloc;

thread_local! {
    /// Allocations performed on this thread. `Cell` + const init keeps the
    /// counter itself allocation-free (no destructor to register).
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static ARMED: Cell<bool> = const { Cell::new(false) };
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ARMED.try_with(|a| a.get()).unwrap_or(false) {
            let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        }
        // SAFETY: `layout` is forwarded unchanged to the system allocator.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System.alloc` with the same `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Number of heap allocations performed on this thread while running `f`
/// (the first call warms the thread-local scratch buffers).
fn allocations_of(mut f: impl FnMut()) -> usize {
    f();
    ARMED.with(|a| a.set(true));
    ALLOCS.with(|c| c.set(0));
    f();
    ARMED.with(|a| a.set(false));
    ALLOCS.with(|c| c.get())
}

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn recip(arena: &Arena, x: ExprId) -> ExprId {
    arena.pow(B, x, int(arena, -1))
}

fn powi(arena: &Arena, x: ExprId, k: i64) -> ExprId {
    arena.pow(B, x, int(arena, k))
}

fn mul(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.mul(B, xs)
}

fn add(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.add(B, xs)
}

fn neg(arena: &Arena, x: ExprId) -> ExprId {
    arena.neg(B, x)
}

/// The programme is shared across threads: no interior mutability, no locks.
fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn flat_program_is_send_and_sync() {
    assert_send_sync::<FlatProgram>();
    assert_send_sync::<zym_jit::Instr8>();
}

fn assert_close(a: f64, b: f64, what: &str, n: usize) {
    if a == b {
        return;
    }
    assert!(
        a.is_finite() && b.is_finite(),
        "{what} (n={n}): non-finite result {a} vs {b}"
    );
    let scale = a.abs().max(b.abs()).max(1.0);
    let rel = (a - b).abs() / scale;
    assert!(rel < 1e-13, "{what} (n={n}): {a} vs {b}, rel err {rel:e}");
}

/// The three outputs of the parallel-RLC circuit and their symbols.
///
/// `D = 1/R1 + 1/(sL) + sC`, `H = 1/D`, `dH/dR1 = R1^-2 D^-2`,
/// `dH/dC = -s D^-2`: a shared `D`/`D^-2` impedance across all three outputs.
struct Rlc {
    s: SymbolId,
    r1: SymbolId,
    l: SymbolId,
    c: SymbolId,
    h: ExprId,
    dh_r1: ExprId,
    dh_c: ExprId,
}

fn parallel_rlc(arena: &Arena) -> Rlc {
    let s_sym = arena.symbol("s");
    let r1_sym = arena.symbol("R1");
    let l_sym = arena.symbol("L");
    let c_sym = arena.symbol("C");
    let s = arena.intern_sym(B, s_sym);
    let r1 = arena.intern_sym(B, r1_sym);
    let l = arena.intern_sym(B, l_sym);
    let c = arena.intern_sym(B, c_sym);

    let d = add(
        arena,
        &[
            recip(arena, r1),
            recip(arena, mul(arena, &[s, l])),
            mul(arena, &[s, c]),
        ],
    );
    let h = recip(arena, d);
    let d_sq = powi(arena, d, -2);
    let dh_r1 = mul(arena, &[powi(arena, r1, -2), d_sq]);
    let dh_c = neg(arena, mul(arena, &[s, d_sq]));
    Rlc {
        s: s_sym,
        r1: r1_sym,
        l: l_sym,
        c: c_sym,
        h,
        dh_r1,
        dh_c,
    }
}

/// Point counts that straddle every tile / vector / chunk boundary.
const SIZES: [usize; 10] = [0, 1, 7, 31, 32, 33, 64, 65, 1000, 10000];

fn s_values(n: usize) -> Vec<f64> {
    (0..n)
        .map(|p| 1.0 + 3.0 * (p as f64) / (n.max(1) as f64))
        .collect()
}

fn s_imag_values(n: usize) -> Vec<f64> {
    (0..n)
        .map(|p| 1e1 + 5e4 * (p as f64) / (n.max(1) as f64))
        .collect()
}

fn validate_wgsl(src: &str) {
    let module = naga::front::wgsl::parse_str(src)
        .unwrap_or_else(|e| panic!("WGSL parse failed: {e:?}\n---\n{src}"));
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .unwrap_or_else(|e| panic!("WGSL validation failed: {e:?}\n---\n{src}"));
}

// ----------------------------------------------------------------------
// 1. Multi-output CSE + output-slot liveness
// ----------------------------------------------------------------------

#[test]
fn multi_output_cse_reduces_instructions() {
    let arena = Arena::new(8);
    let rlc = parallel_rlc(&arena);
    let vars = [rlc.s];
    let params = [rlc.r1, rlc.l, rlc.c];

    let fused = compile_multi(&arena, &[rlc.h, rlc.dh_r1, rlc.dh_c], &vars, &params).unwrap();
    let h_only = compile_multi(&arena, &[rlc.h], &vars, &params).unwrap();
    let r1_only = compile_multi(&arena, &[rlc.dh_r1], &vars, &params).unwrap();
    let c_only = compile_multi(&arena, &[rlc.dh_c], &vars, &params).unwrap();

    let separate = h_only.ssa_count() + r1_only.ssa_count() + c_only.ssa_count();
    let fused_count = fused.ssa_count();
    assert!(
        fused_count < separate,
        "fused multi-output lowering did not share CSE: {fused_count} >= {separate}"
    );
    // The fused program must still emit each distinct DAG value once.
    assert_eq!(fused.output_slots.len(), 3);
    assert_eq!(fused.n_outputs(), 3);
    assert_eq!(fused.n_inputs, 1);
    assert_eq!(fused.n_params, 3);
    fused.validate().unwrap();

    // Pinned-liveness invariant: no instruction *after* an output's defining
    // instruction may write that output's slot, and distinct output values own
    // distinct slots. Without the end-of-program pin the linear scan would
    // recycle a finished output's slot for a later temporary.
    for (i, (&ssa, &slot)) in fused.output_ssa.iter().zip(&fused.output_slots).enumerate() {
        let def = ssa as usize;
        assert_eq!(
            fused.instrs[def].dst, slot,
            "output {i} definition mismatch"
        );
        for (later, ins) in fused.instrs[def + 1..].iter().enumerate() {
            assert_ne!(
                ins.dst,
                slot,
                "output {i} slot {slot} is clobbered by instruction {}",
                def + 1 + later
            );
        }
    }
    for i in 0..fused.output_ssa.len() {
        for j in (i + 1)..fused.output_ssa.len() {
            if fused.output_ssa[i] != fused.output_ssa[j] {
                assert_ne!(
                    fused.output_slots[i], fused.output_slots[j],
                    "outputs {i} and {j} alias one slot"
                );
            }
        }
    }
}

#[test]
fn multi_output_matches_independent_single_output_evals() {
    let arena = Arena::new(8);
    let rlc = parallel_rlc(&arena);

    // Fused programme: `s` is the per-point variable, component values are
    // per-sweep scalar params.
    let fused = compile_multi(
        &arena,
        &[rlc.h, rlc.dh_r1, rlc.dh_c],
        &[rlc.s],
        &[rlc.r1, rlc.l, rlc.c],
    )
    .unwrap();
    assert_eq!(fused.n_inputs, 1);
    assert_eq!(fused.n_params, 3);

    // Independent reference: three single-output programmes with all four
    // leaves as ordinary inputs.
    let ref_inputs = [
        arena.intern_sym(B, rlc.s),
        arena.intern_sym(B, rlc.r1),
        arena.intern_sym(B, rlc.l),
        arena.intern_sym(B, rlc.c),
    ];
    let opts = CompileOptions::default();
    let ref_progs = [
        compile(&arena, &ref_inputs, &[rlc.h], opts).unwrap(),
        compile(&arena, &ref_inputs, &[rlc.dh_r1], opts).unwrap(),
        compile(&arena, &ref_inputs, &[rlc.dh_c], opts).unwrap(),
    ];

    let (r1, l, c) = (50.0f64, 1e-3f64, 1e-6f64);
    let params = [r1, l, c];

    for &n in &SIZES {
        let s = s_values(n);
        let mut outs: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();

        {
            let mut out_refs: Vec<&mut [f64]> = outs.iter_mut().map(|o| o.as_mut_slice()).collect();
            fused
                .eval_multi_real_into(&[&s], &params, &mut out_refs)
                .unwrap();
        }

        // Single-output references, evaluated through the existing SoA batch
        // kernel with the component values as broadcast columns.
        let r1_col = vec![r1; n];
        let l_col = vec![l; n];
        let c_col = vec![c; n];
        for (k, prog) in ref_progs.iter().enumerate() {
            let mut expect = vec![0.0f64; n];
            prog.eval_batch(&[&s, &r1_col, &l_col, &c_col], &mut [expect.as_mut_slice()])
                .unwrap();
            for p in 0..n {
                assert_close(outs[k][p], expect[p], &format!("real output {k}"), n);
            }
        }
    }
}

// ----------------------------------------------------------------------
// 2. Scalar `params` sweeps without recompilation
// ----------------------------------------------------------------------

#[test]
fn params_sweep_reuses_one_program() {
    let arena = Arena::new(8);
    let rlc = parallel_rlc(&arena);
    let fused = compile_multi(
        &arena,
        &[rlc.h, rlc.dh_r1, rlc.dh_c],
        &[rlc.s],
        &[rlc.r1, rlc.l, rlc.c],
    )
    .unwrap();
    let ref_inputs = [
        arena.intern_sym(B, rlc.s),
        arena.intern_sym(B, rlc.r1),
        arena.intern_sym(B, rlc.l),
        arena.intern_sym(B, rlc.c),
    ];
    let opts = CompileOptions::default();
    let ref_progs = [
        compile(&arena, &ref_inputs, &[rlc.h], opts).unwrap(),
        compile(&arena, &ref_inputs, &[rlc.dh_r1], opts).unwrap(),
        compile(&arena, &ref_inputs, &[rlc.dh_c], opts).unwrap(),
    ];

    // The programme is immutable for the whole sweep.
    let instrs_before = fused.instrs.len();
    let n = 513usize;
    let s_re = s_values(n);
    let s_im = s_imag_values(n);

    for sweep in 0..10 {
        let r1 = 5.0 + 15.0 * sweep as f64;
        let l = 1e-3 * (1.0 + sweep as f64);
        let c = 1e-6 * (0.5 + 0.25 * sweep as f64);
        let params = [r1, l, c];

        let mut real_outs: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
        {
            let mut out_refs: Vec<&mut [f64]> =
                real_outs.iter_mut().map(|o| o.as_mut_slice()).collect();
            fused
                .eval_multi_real_into(&[&s_re], &params, &mut out_refs)
                .unwrap();
        }

        let mut soa_re: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
        let mut soa_im: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
        {
            let mut re_refs: Vec<&mut [f64]> =
                soa_re.iter_mut().map(|o| o.as_mut_slice()).collect();
            let mut im_refs: Vec<&mut [f64]> =
                soa_im.iter_mut().map(|o| o.as_mut_slice()).collect();
            fused
                .eval_multi_complex_soa_real_params_into(
                    &[&s_re],
                    &[&s_im],
                    &params,
                    &mut re_refs,
                    &mut im_refs,
                )
                .unwrap();
        }

        // AoS `complex128`: interleaved inputs and outputs.
        let s_aos: Vec<[f64; 2]> = (0..n).map(|p| [s_re[p], s_im[p]]).collect();
        let mut aos_outs: Vec<Vec<[f64; 2]>> = (0..3).map(|_| vec![[0.0f64; 2]; n]).collect();
        {
            let mut out_refs: Vec<&mut [[f64; 2]]> =
                aos_outs.iter_mut().map(|o| o.as_mut_slice()).collect();
            fused
                .eval_multi_complex_aos_into(&[&s_aos], &params, &mut out_refs)
                .unwrap();
        }

        // References.
        let r1_col = vec![r1; n];
        let l_col = vec![l; n];
        let c_col = vec![c; n];
        let zero = vec![0.0f64; n];
        for k in 0..3 {
            let mut expect = vec![0.0f64; n];
            ref_progs[k]
                .eval_batch(
                    &[&s_re, &r1_col, &l_col, &c_col],
                    &mut [expect.as_mut_slice()],
                )
                .unwrap();
            for p in 0..n {
                assert_close(
                    real_outs[k][p],
                    expect[p],
                    &format!("sweep {sweep} real {k}"),
                    n,
                );
            }

            let mut ere = vec![0.0f64; n];
            let mut eim = vec![0.0f64; n];
            ref_progs[k]
                .eval_complex_batch_soa(
                    &[&s_re, &r1_col, &l_col, &c_col],
                    &[&s_im, &zero, &zero, &zero],
                    &mut [ere.as_mut_slice()],
                    &mut [eim.as_mut_slice()],
                )
                .unwrap();
            for p in 0..n {
                assert_close(
                    soa_re[k][p],
                    ere[p],
                    &format!("sweep {sweep} soa re {k}"),
                    n,
                );
                assert_close(
                    soa_im[k][p],
                    eim[p],
                    &format!("sweep {sweep} soa im {k}"),
                    n,
                );
                assert_eq!(
                    aos_outs[k][p][0].to_bits(),
                    soa_re[k][p].to_bits(),
                    "sweep {sweep} AoS/SoA re mismatch at {p}"
                );
                assert_eq!(
                    aos_outs[k][p][1].to_bits(),
                    soa_im[k][p].to_bits(),
                    "sweep {sweep} AoS/SoA im mismatch at {p}"
                );
            }
        }
    }

    assert_eq!(
        fused.instrs.len(),
        instrs_before,
        "the immutable program changed during the sweep"
    );
}

#[test]
fn params_are_lock_free_across_threads() {
    let arena = Arena::new(8);
    let rlc = parallel_rlc(&arena);
    let fused = compile_multi(
        &arena,
        &[rlc.h, rlc.dh_r1, rlc.dh_c],
        &[rlc.s],
        &[rlc.r1, rlc.l, rlc.c],
    )
    .unwrap();
    let n = 4096usize;
    let s_re = s_values(n);
    let s_im = s_imag_values(n);

    let params: Vec<[f64; 3]> = (0..4)
        .map(|k| {
            [
                10.0 + 7.0 * k as f64,
                2e-3 * (1 + k) as f64,
                3e-7 * (1 + k) as f64,
            ]
        })
        .collect();

    // Serial answers first: (re[k][p], im[k][p]) per parameter vector.
    let mut expected: Vec<(Vec<Vec<f64>>, Vec<Vec<f64>>)> = Vec::new();
    for p in &params {
        let mut re: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
        let mut im: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
        {
            let mut re_refs: Vec<&mut [f64]> = re.iter_mut().map(|o| o.as_mut_slice()).collect();
            let mut im_refs: Vec<&mut [f64]> = im.iter_mut().map(|o| o.as_mut_slice()).collect();
            fused
                .eval_multi_complex_soa_real_params_into(
                    &[&s_re],
                    &[&s_im],
                    p,
                    &mut re_refs,
                    &mut im_refs,
                )
                .unwrap();
        }
        expected.push((re, im));
    }

    let program = &fused;
    std::thread::scope(|scope| {
        for (k, p) in params.iter().enumerate() {
            let s_re = &s_re;
            let s_im = &s_im;
            let (exp_re, exp_im) = &expected[k];
            scope.spawn(move || {
                let mut re: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
                let mut im: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
                let mut re_refs: Vec<&mut [f64]> =
                    re.iter_mut().map(|o| o.as_mut_slice()).collect();
                let mut im_refs: Vec<&mut [f64]> =
                    im.iter_mut().map(|o| o.as_mut_slice()).collect();
                program
                    .eval_multi_complex_soa_real_params_into(
                        &[s_re],
                        &[s_im],
                        p,
                        &mut re_refs,
                        &mut im_refs,
                    )
                    .unwrap();
                for k in 0..3 {
                    for q in 0..n {
                        assert_eq!(
                            re[k][q].to_bits(),
                            exp_re[k][q].to_bits(),
                            "concurrent params sweep diverged (re) at output {k} point {q}"
                        );
                        assert_eq!(
                            im[k][q].to_bits(),
                            exp_im[k][q].to_bits(),
                            "concurrent params sweep diverged (im) at output {k} point {q}"
                        );
                    }
                }
            });
        }
    });
}

// ----------------------------------------------------------------------
// 3. AoS `complex128` vs SoA parity across tile / chunk boundaries
// ----------------------------------------------------------------------

#[test]
fn aos_complex_matches_soa_bit_for_bit() {
    let arena = Arena::new(8);
    let rlc = parallel_rlc(&arena);
    let fused = compile_multi(
        &arena,
        &[rlc.h, rlc.dh_r1, rlc.dh_c],
        &[rlc.s],
        &[rlc.r1, rlc.l, rlc.c],
    )
    .unwrap();
    let params = [22.0f64, 4.7e-3, 2.2e-6];

    // 20001 points: crosses every 64-point tile and every 2048-point chunk.
    let n = 20_001usize;
    let s_re = s_values(n);
    let s_im = s_imag_values(n);
    let s_aos: Vec<[f64; 2]> = (0..n).map(|p| [s_re[p], s_im[p]]).collect();

    let mut soa_re: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
    let mut soa_im: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
    {
        let mut re_refs: Vec<&mut [f64]> = soa_re.iter_mut().map(|o| o.as_mut_slice()).collect();
        let mut im_refs: Vec<&mut [f64]> = soa_im.iter_mut().map(|o| o.as_mut_slice()).collect();
        fused
            .eval_multi_complex_soa_real_params_into(
                &[&s_re],
                &[&s_im],
                &params,
                &mut re_refs,
                &mut im_refs,
            )
            .unwrap();
    }

    let mut aos: Vec<Vec<[f64; 2]>> = (0..3).map(|_| vec![[0.0f64; 2]; n]).collect();
    {
        let mut refs: Vec<&mut [[f64; 2]]> = aos.iter_mut().map(|o| o.as_mut_slice()).collect();
        fused
            .eval_multi_complex_aos_into(&[&s_aos], &params, &mut refs)
            .unwrap();
    }

    // Full-batch AoS (may run on the pool) vs SoA direct.
    for k in 0..3 {
        for p in 0..n {
            assert_eq!(
                aos[k][p][0].to_bits(),
                soa_re[k][p].to_bits(),
                "AoS/SoA real mismatch at output {k} point {p}"
            );
            assert_eq!(
                aos[k][p][1].to_bits(),
                soa_im[k][p].to_bits(),
                "AoS/SoA imag mismatch at output {k} point {p}"
            );
        }
    }

    // The pre-existing untiled SoA kernel must agree bit for bit too: tiling
    // only changes the loop shape, never the per-point arithmetic.
    let mut base_re: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
    let mut base_im: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
    {
        // Same program, but with the three component values as inputs.
        let ref_inputs = [
            arena.intern_sym(B, rlc.s),
            arena.intern_sym(B, rlc.r1),
            arena.intern_sym(B, rlc.l),
            arena.intern_sym(B, rlc.c),
        ];
        let prog = compile(
            &arena,
            &ref_inputs,
            &[rlc.h, rlc.dh_r1, rlc.dh_c],
            CompileOptions::default(),
        )
        .unwrap();
        let r1_col = vec![params[0]; n];
        let l_col = vec![params[1]; n];
        let c_col = vec![params[2]; n];
        let zero = vec![0.0f64; n];
        let mut re_refs: Vec<&mut [f64]> = base_re.iter_mut().map(|o| o.as_mut_slice()).collect();
        let mut im_refs: Vec<&mut [f64]> = base_im.iter_mut().map(|o| o.as_mut_slice()).collect();
        prog.eval_complex_batch_soa(
            &[&s_re, &r1_col, &l_col, &c_col],
            &[&s_im, &zero, &zero, &zero],
            &mut re_refs,
            &mut im_refs,
        )
        .unwrap();
    }
    for k in 0..3 {
        for p in 0..n {
            assert_eq!(
                soa_re[k][p].to_bits(),
                base_re[k][p].to_bits(),
                "tiled SoA changed the result at output {k} point {p}"
            );
            assert_eq!(
                soa_im[k][p].to_bits(),
                base_im[k][p].to_bits(),
                "tiled SoA changed the result at output {k} point {p}"
            );
        }
    }

    // "1t == 16t": 640-point sub-calls (a multiple of the 64-point tile, and
    // far below `MULTI_WORK_THRESHOLD`, so each one runs serially on the
    // calling thread) must reproduce the full parallel batch exactly.
    let step = 640usize;
    let mut serial: Vec<Vec<[f64; 2]>> = (0..3).map(|_| vec![[0.0f64; 2]; n]).collect();
    let mut start = 0usize;
    while start < n {
        let end = (start + step).min(n);
        let vars: Vec<&[[f64; 2]]> = vec![&s_aos[start..end]];
        let mut refs: Vec<&mut [[f64; 2]]> =
            serial.iter_mut().map(|o| &mut o[start..end]).collect();
        fused
            .eval_multi_complex_aos_into(&vars, &params, &mut refs)
            .unwrap();
        start = end;
    }
    for k in 0..3 {
        for p in 0..n {
            assert_eq!(
                serial[k][p][0].to_bits(),
                aos[k][p][0].to_bits(),
                "serial/parallel divergence (re) at output {k} point {p}"
            );
            assert_eq!(
                serial[k][p][1].to_bits(),
                aos[k][p][1].to_bits(),
                "serial/parallel divergence (im) at output {k} point {p}"
            );
        }
    }
}

// ----------------------------------------------------------------------
// 4. WGSL emission for multi-output programmes with params
// ----------------------------------------------------------------------

#[test]
fn wgsl_multi_output_with_params_validates() {
    let arena = Arena::new(8);
    let rlc = parallel_rlc(&arena);
    let fused = compile_multi(
        &arena,
        &[rlc.h, rlc.dh_r1, rlc.dh_c],
        &[rlc.s],
        &[rlc.r1, rlc.l, rlc.c],
    )
    .unwrap();

    for profile in [WgslProfile::F32, WgslProfile::F64] {
        let src = emit_wgsl(&fused, profile).unwrap();
        assert!(
            src.contains("@group(0) @binding(3) var<storage, read> param_vals:"),
            "missing param binding for {profile:?}"
        );
        assert!(src.contains("s") && src.contains("param_vals["));
        for k in 0..3 {
            assert!(
                src.contains(&format!("outputs[{k}u * n + p] = ")),
                "output {k} is not written by the shader"
            );
        }
        validate_wgsl(&src);
    }

    // Parameterised programmes are not representable in the exact modular
    // profile (a param would have to be reduced mod p by the caller).
    assert!(emit_wgsl(
        &fused,
        WgslProfile::Fp30(zym_core::coeff::fp30::PRIME_469762049)
    )
    .is_err());

    // A single-output, parameter-free programme keeps the original shader
    // shape: no extra binding, exactly one output store.
    let all_vars = [rlc.s, rlc.r1, rlc.l, rlc.c];
    let plain = compile_multi(&arena, &[rlc.h], &all_vars, &[]).unwrap();
    assert_eq!(plain.n_params, 0);
    let src = emit_wgsl(&plain, WgslProfile::F32).unwrap();
    assert!(!src.contains("param_vals"));
    assert!(!src.contains("binding(3)"));
    assert_eq!(src.matches("outputs[0u * n + p] = ").count(), 1);
    assert!(!src.contains("outputs[1u"));
    validate_wgsl(&src);
}

// ----------------------------------------------------------------------
// 5. Zero-allocation evaluation
// ----------------------------------------------------------------------

#[test]
fn multi_output_evaluation_is_allocation_free() {
    let arena = Arena::new(8);
    let rlc = parallel_rlc(&arena);
    let fused = compile_multi(
        &arena,
        &[rlc.h, rlc.dh_r1, rlc.dh_c],
        &[rlc.s],
        &[rlc.r1, rlc.l, rlc.c],
    )
    .unwrap();
    let params = [33.0f64, 2.2e-3, 4.7e-6];

    // One 64-point tile keeps the batch on the calling thread, so the counter
    // observes every allocation the call itself makes. The argument slices are
    // built before arming (a `Vec<&mut [f64]>` argument table is the caller's
    // allocation, not the evaluator's).
    let n = L1_TILE_PTS;
    let s_re = s_values(n);
    let s_im = s_imag_values(n);
    let zero_im = vec![0.0f64; n];
    let s_aos: Vec<[f64; 2]> = (0..n).map(|p| [s_re[p], s_im[p]]).collect();

    let vars_re: [&[f64]; 1] = [&s_re];
    let vars_im: [&[f64]; 1] = [&s_im];
    let vars_im_zero: [&[f64]; 1] = [&zero_im];
    let vars_aos: [&[[f64; 2]]; 1] = [&s_aos];

    let mut outs: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
    let mut soa_re: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
    let mut soa_im: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; n]).collect();
    let mut aos: Vec<Vec<[f64; 2]>> = (0..3).map(|_| vec![[0.0f64; 2]; n]).collect();

    {
        let mut out_refs: Vec<&mut [f64]> = outs.iter_mut().map(|o| o.as_mut_slice()).collect();
        let allocs = allocations_of(|| {
            fused
                .eval_multi_real_into(&vars_re, &params, &mut out_refs)
                .unwrap();
        });
        assert_eq!(allocs, 0, "eval_multi_real_into allocated");
    }

    {
        let mut re_refs: Vec<&mut [f64]> = soa_re.iter_mut().map(|o| o.as_mut_slice()).collect();
        let mut im_refs: Vec<&mut [f64]> = soa_im.iter_mut().map(|o| o.as_mut_slice()).collect();
        let allocs = allocations_of(|| {
            fused
                .eval_multi_complex_soa_real_params_into(
                    &vars_re,
                    &vars_im,
                    &params,
                    &mut re_refs,
                    &mut im_refs,
                )
                .unwrap();
        });
        assert_eq!(
            allocs, 0,
            "eval_multi_complex_soa_real_params_into allocated"
        );
    }

    {
        let mut re_refs: Vec<&mut [f64]> = soa_re.iter_mut().map(|o| o.as_mut_slice()).collect();
        let mut im_refs: Vec<&mut [f64]> = soa_im.iter_mut().map(|o| o.as_mut_slice()).collect();
        let allocs = allocations_of(|| {
            fused
                .eval_multi_complex_soa_into(
                    &vars_re,
                    &vars_im_zero,
                    &params,
                    &params,
                    &mut re_refs,
                    &mut im_refs,
                )
                .unwrap();
        });
        assert_eq!(allocs, 0, "eval_multi_complex_soa_into allocated");
    }

    {
        let mut refs: Vec<&mut [[f64; 2]]> = aos.iter_mut().map(|o| o.as_mut_slice()).collect();
        let allocs = allocations_of(|| {
            fused
                .eval_multi_complex_aos_into(&vars_aos, &params, &mut refs)
                .unwrap();
        });
        assert_eq!(allocs, 0, "eval_multi_complex_aos_into allocated");
    }
}

// ----------------------------------------------------------------------
// 6. Argument validation and edge cases
// ----------------------------------------------------------------------

#[test]
fn multi_output_argument_validation() {
    let arena = Arena::new(8);
    let rlc = parallel_rlc(&arena);
    let fused = compile_multi(
        &arena,
        &[rlc.h, rlc.dh_r1, rlc.dh_c],
        &[rlc.s],
        &[rlc.r1, rlc.l, rlc.c],
    )
    .unwrap();
    let params = [10.0f64, 1e-3, 1e-6];

    // n == 0 is a clean no-op.
    let empty: Vec<f64> = Vec::new();
    let mut no_out: Vec<Vec<f64>> = (0..3).map(|_| Vec::new()).collect();
    {
        let mut refs: Vec<&mut [f64]> = no_out.iter_mut().map(|o| o.as_mut_slice()).collect();
        fused
            .eval_multi_real_into(&[&empty], &params, &mut refs)
            .unwrap();
    }

    // Wrong var count.
    let s = s_values(4);
    let mut outs: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; 4]).collect();
    let mut refs: Vec<&mut [f64]> = outs.iter_mut().map(|o| o.as_mut_slice()).collect();
    assert!(matches!(
        fused.eval_multi_real_into(&[&s, &s], &params, &mut refs),
        Err(JitError::InputMismatch { .. })
    ));
    // Wrong params count.
    assert!(matches!(
        fused.eval_multi_real_into(&[&s], &params[..2], &mut refs),
        Err(JitError::ParamMismatch { .. })
    ));
    // Wrong output count.
    assert!(matches!(
        fused.eval_multi_real_into(&[&s], &params, &mut refs[..2]),
        Err(JitError::OutputMismatch { .. })
    ));
    // Ragged columns.
    let short = s_values(3);
    assert!(matches!(
        fused.eval_multi_real_into(&[&short], &params, &mut refs),
        Err(JitError::ColumnLength { .. })
    ));

    // A parameter-free evaluator must refuse a parameterised programme rather
    // than reading garbage.
    let mut scratch = vec![0.0f64; fused.scratch_len()];
    let mut single = [0.0f64; 3];
    assert!(matches!(
        fused.eval_scalar(&[1.0], &mut single, &mut scratch),
        Err(JitError::ParamMismatch { .. })
    ));
    fused
        .eval_scalar_with_params(&[1.0], &params, &mut single, &mut scratch)
        .unwrap();
    assert!(single[0].is_finite() && single[0] != 0.0);

    // And the existing SoA batch entry points reject params too.
    {
        let mut refs: Vec<&mut [f64]> = outs.iter_mut().map(|o| o.as_mut_slice()).collect();
        assert!(matches!(
            fused.eval_batch(&[&s], &mut refs),
            Err(JitError::ParamMismatch { .. })
        ));
    }
    {
        let mut o_re: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; 4]).collect();
        let mut o_im: Vec<Vec<f64>> = (0..3).map(|_| vec![0.0f64; 4]).collect();
        let mut rr: Vec<&mut [f64]> = o_re.iter_mut().map(|o| o.as_mut_slice()).collect();
        let mut ir: Vec<&mut [f64]> = o_im.iter_mut().map(|o| o.as_mut_slice()).collect();
        assert!(matches!(
            fused.eval_complex_batch_soa(&[&s], &[&s], &mut rr, &mut ir),
            Err(JitError::ParamMismatch { .. })
        ));
    }
}

/// `compile(...)` (the pre-6C single-input API) must keep its exact behaviour:
/// parameters are simply absent and every lowered programme is unchanged.
#[test]
fn legacy_compile_is_unchanged() {
    let arena = Arena::new(8);
    let x = arena.intern_sym(B, arena.symbol("x"));
    let expr = add(
        &arena,
        &[powi(&arena, x, 2), mul(&arena, &[int(&arena, 3), x])],
    );
    let legacy = compile(&arena, &[x], &[expr], CompileOptions::default()).unwrap();
    let split = compile_multi(&arena, &[expr], &[arena.symbol("x")], &[]).unwrap();
    assert_eq!(legacy.instrs, split.instrs);
    assert_eq!(legacy.n_inputs, split.n_inputs);
    assert_eq!(legacy.n_params, 0);
    assert_eq!(split.n_params, 0);
    // Round trip through the scalar evaluator: 16 + 12 = 28.
    let mut out = [0.0f64];
    let mut scratch = vec![0.0f64; legacy.scratch_len()];
    legacy.eval_scalar(&[4.0], &mut out, &mut scratch).unwrap();
    assert!((out[0] - 28.0).abs() < 1e-12, "got {}", out[0]);
}
