//! Phase 6A.2: overflow-safe `Hypot2` / `LogSumExp2` lowering and evaluation.

use zym_core::coeff::fp30::PRIME_469762049;
use zym_core::{Arena, ExprId, FunKind, RegionKind};
use zym_jit::*;

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn pow(arena: &Arena, base: ExprId, exp: ExprId) -> ExprId {
    arena.pow(B, base, exp)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(B, args)
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(B, args)
}

fn fun(arena: &Arena, kind: FunKind, x: ExprId) -> ExprId {
    arena.intern_fun(B, kind, &[x])
}

fn square(arena: &Arena, x: ExprId) -> ExprId {
    pow(arena, x, int(arena, 2))
}

fn half(arena: &Arena) -> ExprId {
    arena.rat(B, 1, 2)
}

fn compile(arena: &Arena, inputs: &[ExprId], out: ExprId) -> FlatProgram {
    Compiler::new(CompileOptions::default())
        .compile(arena, inputs, &[out])
        .expect("compile")
}

fn count(program: &FlatProgram, op: Opcode) -> usize {
    program
        .instrs
        .iter()
        .filter(|ins| ins.op_kind() == Some(op))
        .count()
}

fn eval_real(program: &FlatProgram, values: &[f64]) -> f64 {
    let mut out = [0.0f64];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    program.eval_scalar(values, &mut out, &mut scratch).unwrap();
    out[0]
}

fn eval_complex(program: &FlatProgram, values: &[[f64; 2]]) -> [f64; 2] {
    let mut out = [[0.0f64; 2]];
    let mut scratch = vec![[0.0f64; 2]; program.scratch_len()];
    program
        .eval_complex(values, &mut out, &mut scratch)
        .unwrap();
    out[0]
}

fn assert_rel(got: f64, want: f64, tol: f64, what: &str) {
    if got == want {
        return;
    }
    let scale = got.abs().max(want.abs()).max(1.0);
    assert!(
        (got - want).abs() <= tol * scale,
        "{what}: got {got:e}, want {want:e}"
    );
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
// Test-local complex helpers for naive comparisons
// ----------------------------------------------------------------------

fn c_add(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn c_mul(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

fn c_sqrt(a: [f64; 2]) -> [f64; 2] {
    if a[0] == 0.0 && a[1] == 0.0 {
        return [0.0, 0.0];
    }
    let r = a[0].hypot(a[1]);
    if a[0] >= 0.0 {
        let re = ((r + a[0]) * 0.5).sqrt();
        [re, a[1] / (2.0 * re)]
    } else {
        let im = ((r - a[0]) * 0.5).sqrt().copysign(a[1]);
        [a[1] / (2.0 * im), im]
    }
}

fn c_exp(a: [f64; 2]) -> [f64; 2] {
    let m = a[0].exp();
    [m * a[1].cos(), m * a[1].sin()]
}

fn c_log(a: [f64; 2]) -> [f64; 2] {
    [a[0].hypot(a[1]).ln(), a[1].atan2(a[0])]
}

// ----------------------------------------------------------------------
// Lowering recognition
// ----------------------------------------------------------------------

#[test]
fn hypot2_pattern_lowering() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let z = sym(&arena, "z");

    let two = fun(
        &arena,
        FunKind::Sqrt,
        add(&arena, &[square(&arena, x), square(&arena, y)]),
    );
    let program = compile(&arena, &[x, y], two);
    assert_eq!(count(&program, Opcode::Hypot2), 1);
    assert_eq!(count(&program, Opcode::Square), 0);
    assert_eq!(count(&program, Opcode::Sqrt), 0);
    assert_eq!(count(&program, Opcode::Add), 0);

    // Half-power form, three variables -> two Hypot2 instructions.
    let three = pow(
        &arena,
        add(
            &arena,
            &[square(&arena, x), square(&arena, y), square(&arena, z)],
        ),
        half(&arena),
    );
    let program = compile(&arena, &[x, y, z], three);
    assert_eq!(count(&program, Opcode::Hypot2), 2);
    assert_eq!(count(&program, Opcode::Square), 0);
    assert_eq!(count(&program, Opcode::Powf), 0);
    assert_eq!(count(&program, Opcode::Sqrt), 0);
}

#[test]
fn logsumexp2_pattern_lowering() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let c = sym(&arena, "c");
    let expr = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            &[
                fun(&arena, FunKind::Exp, a),
                fun(&arena, FunKind::Exp, b),
                fun(&arena, FunKind::Exp, c),
            ],
        ),
    );
    let program = compile(&arena, &[a, b, c], expr);
    assert_eq!(count(&program, Opcode::LogSumExp2), 2);
    assert_eq!(count(&program, Opcode::Exp), 0);
    assert_eq!(count(&program, Opcode::Log), 0);
    assert_eq!(count(&program, Opcode::Add), 0);
}

#[test]
fn coefficient_power_is_not_lowered_to_hypot2() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");

    // `sqrt(4*x^2 + y^2)` must keep the naive shape; only
    // `Pow(x, Int(2))` with a unit coefficient is safe.
    let expr = fun(
        &arena,
        FunKind::Sqrt,
        add(
            &arena,
            &[
                mul(&arena, &[int(&arena, 4), square(&arena, x)]),
                square(&arena, y),
            ],
        ),
    );
    let program = compile(&arena, &[x, y], expr);
    assert_eq!(count(&program, Opcode::Hypot2), 0);
    let got = eval_real(&program, &[3.0, 4.0]);
    assert_rel(got, 52.0f64.sqrt(), 1e-15, "sqrt(4*9 + 16)");

    // A negative coefficient must not turn into a norm: sqrt(-9 + 16).
    let neg = fun(
        &arena,
        FunKind::Sqrt,
        add(
            &arena,
            &[
                mul(&arena, &[int(&arena, -1), square(&arena, x)]),
                square(&arena, y),
            ],
        ),
    );
    let program = compile(&arena, &[x, y], neg);
    assert_eq!(count(&program, Opcode::Hypot2), 0);
    assert_rel(
        eval_real(&program, &[3.0, 4.0]),
        7.0f64.sqrt(),
        1e-15,
        "sqrt(-9 + 16)",
    );
}

#[test]
fn fp30_rejects_stable_opcodes() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let hypot = fun(
        &arena,
        FunKind::Sqrt,
        add(&arena, &[square(&arena, x), square(&arena, y)]),
    );
    let lse = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            &[fun(&arena, FunKind::Exp, x), fun(&arena, FunKind::Exp, y)],
        ),
    );
    let opts = CompileOptions::default().with_fp30(PRIME_469762049);
    for expr in [hypot, lse] {
        let err = Compiler::new(opts)
            .compile(&arena, &[x, y], &[expr])
            .expect_err("fp30 must reject stable transcendental lowering");
        assert!(matches!(err, JitError::UnsupportedOp { .. }), "{err:?}");
    }
}

// ----------------------------------------------------------------------
// Real extreme-range accuracy
// ----------------------------------------------------------------------

#[test]
fn real_hypot2_extreme_range_all_backends() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let expr = fun(
        &arena,
        FunKind::Sqrt,
        add(&arena, &[square(&arena, x), square(&arena, y)]),
    );
    let program = compile(&arena, &[x, y], expr);
    assert_eq!(count(&program, Opcode::Hypot2), 1);

    let points = [
        (3e200, 4e200, 5e200),
        (3e-200, 4e-200, 5e-200),
        (0.0, 0.0, 0.0),
        (f64::INFINITY, 1.0, f64::INFINITY),
        (f64::NAN, 1.0, f64::NAN),
        (-3.0, -4.0, 5.0),
    ];
    for (a, b, want) in points {
        let got = eval_real(&program, &[a, b]);
        if want.is_nan() {
            assert!(got.is_nan(), "hypot({a}, {b}) = {got}, want NaN");
        } else {
            assert_rel(got, want, 1e-15, "scalar hypot");
        }
    }

    // Repeat the edge cases to fill the AVX2 unrolled (32-point) block.
    let batched: Vec<(f64, f64, f64)> = points.iter().copied().cycle().take(36).collect();
    let cols: Vec<Vec<f64>> = vec![
        batched.iter().map(|p| p.0).collect(),
        batched.iter().map(|p| p.1).collect(),
    ];
    let refs: Vec<&[f64]> = cols.iter().map(|c| c.as_slice()).collect();
    let mut out = vec![0.0f64; batched.len()];
    eval_batch_wide4(&program, &refs, &mut [&mut out]).unwrap();
    for (i, &(a, b, want)) in batched.iter().enumerate() {
        if want.is_nan() {
            assert!(out[i].is_nan(), "wide4 hypot({a}, {b}) = {}", out[i]);
        } else {
            assert_rel(out[i], want, 1e-15, "wide4 hypot");
        }
    }

    // AVX2 (or its wide4 fallback); 36 points exercise the 32-point block.
    let mut out8 = vec![0.0f64; batched.len()];
    eval_batch_8lane(&program, &refs, &mut [&mut out8]).unwrap();
    for (i, &(a, b, want)) in batched.iter().enumerate() {
        if want.is_nan() {
            assert!(out8[i].is_nan(), "8lane hypot({a}, {b}) = {}", out8[i]);
        } else {
            assert_rel(out8[i], want, 1e-15, "8lane hypot");
        }
    }
}

#[test]
fn real_hypot2_four_variables() {
    let arena = Arena::new(4);
    let vars: Vec<ExprId> = ["a", "b", "c", "d"]
        .iter()
        .map(|n| sym(&arena, n))
        .collect();
    let expr = fun(
        &arena,
        FunKind::Sqrt,
        add(
            &arena,
            &vars.iter().map(|&v| square(&arena, v)).collect::<Vec<_>>(),
        ),
    );
    let program = compile(&arena, &vars, expr);
    assert_eq!(count(&program, Opcode::Hypot2), 3);
    let got = eval_real(&program, &[1e200, 1e200, 1e200, 1e200]);
    assert_rel(got, 2e200, 1e-15, "four-var hypot");
}

#[test]
fn real_logsumexp2_extreme_range_all_backends() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let expr = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            &[fun(&arena, FunKind::Exp, a), fun(&arena, FunKind::Exp, b)],
        ),
    );
    let program = compile(&arena, &[a, b], expr);
    assert_eq!(count(&program, Opcode::LogSumExp2), 1);
    let ln2 = std::f64::consts::LN_2;

    let points = [
        (1000.0, 1000.0, 1000.0 + ln2),
        (-1000.0, -1000.0, -1000.0 + ln2),
        (1000.0, -1000.0, 1000.0),
        (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
        (f64::INFINITY, 0.0, f64::INFINITY),
        (f64::NAN, 0.0, f64::NAN),
    ];
    for (x, y, want) in points {
        let got = eval_real(&program, &[x, y]);
        if want.is_nan() {
            assert!(got.is_nan(), "lse({x}, {y}) = {got}, want NaN");
        } else {
            assert_rel(got, want, 1e-15, "scalar lse");
        }
    }

    let batched: Vec<(f64, f64, f64)> = points.iter().copied().cycle().take(36).collect();
    let cols: Vec<Vec<f64>> = vec![
        batched.iter().map(|p| p.0).collect(),
        batched.iter().map(|p| p.1).collect(),
    ];
    let refs: Vec<&[f64]> = cols.iter().map(|c| c.as_slice()).collect();
    let mut out = vec![0.0f64; batched.len()];
    eval_batch_wide4(&program, &refs, &mut [&mut out]).unwrap();
    for (i, &(x, y, want)) in batched.iter().enumerate() {
        if want.is_nan() {
            assert!(out[i].is_nan(), "wide4 lse({x}, {y}) = {}", out[i]);
        } else {
            assert_rel(out[i], want, 1e-15, "wide4 lse");
        }
    }
    let mut out8 = vec![0.0f64; batched.len()];
    eval_batch_8lane(&program, &refs, &mut [&mut out8]).unwrap();
    for (i, &(x, y, want)) in batched.iter().enumerate() {
        if want.is_nan() {
            assert!(out8[i].is_nan(), "8lane lse({x}, {y}) = {}", out8[i]);
        } else {
            assert_rel(out8[i], want, 1e-15, "8lane lse");
        }
    }
}

#[test]
fn real_logsumexp2_four_variables() {
    let arena = Arena::new(4);
    let vars: Vec<ExprId> = ["a", "b", "c", "d"]
        .iter()
        .map(|n| sym(&arena, n))
        .collect();
    let expr = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            &vars
                .iter()
                .map(|&v| fun(&arena, FunKind::Exp, v))
                .collect::<Vec<_>>(),
        ),
    );
    let program = compile(&arena, &vars, expr);
    assert_eq!(count(&program, Opcode::LogSumExp2), 3);
    let got = eval_real(&program, &[800.0, 800.0, 800.0, 800.0]);
    assert_rel(got, 800.0 + 4.0f64.ln(), 1e-15, "four-var lse");
}

// ----------------------------------------------------------------------
// Complex correctness and stability
// ----------------------------------------------------------------------

#[test]
fn complex_hypot2_extreme_range() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let expr = fun(
        &arena,
        FunKind::Sqrt,
        add(&arena, &[square(&arena, x), square(&arena, y)]),
    );
    let program = compile(&arena, &[x, y], expr);

    let got = eval_complex(&program, &[[3e200, 0.0], [4e200, 0.0]]);
    assert_rel(got[0], 5e200, 1e-15, "complex hypot real part");
    assert_rel(got[1], 0.0, 1e-15, "complex hypot imag part");

    let got = eval_complex(&program, &[[1e200, 0.0], [0.0, 1e200]]);
    assert_eq!(
        got,
        [0.0, 0.0],
        "sqrt((1e200)^2 + (1e200 i)^2) must be zero"
    );

    let got = eval_complex(&program, &[[3e-200, 0.0], [4e-200, 0.0]]);
    assert_rel(got[0], 5e-200, 1e-15, "complex hypot underflow");

    // 32-point complex SoA batch (AVX2 block when available).
    let n = 32usize;
    let a_re = vec![3e200f64; n];
    let a_im = vec![0.0f64; n];
    let b_re = vec![4e200f64; n];
    let b_im = vec![0.0f64; n];
    let mut out_re = vec![0.0f64; n];
    let mut out_im = vec![0.0f64; n];
    program
        .eval_complex_batch_soa(
            &[&a_re, &b_re],
            &[&a_im, &b_im],
            &mut [&mut out_re],
            &mut [&mut out_im],
        )
        .unwrap();
    for i in 0..n {
        assert_rel(out_re[i], 5e200, 1e-15, "SoA extreme hypot re");
        assert_rel(out_im[i], 0.0, 1e-15, "SoA extreme hypot im");
    }

    let a_re = vec![1e200f64; n];
    let b_im = vec![1e200f64; n];
    let b_re = vec![0.0f64; n];
    let a_im = vec![0.0f64; n];
    program
        .eval_complex_batch_soa(
            &[&a_re, &b_re],
            &[&a_im, &b_im],
            &mut [&mut out_re],
            &mut [&mut out_im],
        )
        .unwrap();
    for i in 0..n {
        assert_eq!(
            [out_re[i], out_im[i]],
            [0.0, 0.0],
            "SoA i-axis hypot lane {i}"
        );
    }
}

#[test]
fn complex_hypot2_matches_naive_general_points() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let expr = fun(
        &arena,
        FunKind::Sqrt,
        add(&arena, &[square(&arena, x), square(&arena, y)]),
    );
    let program = compile(&arena, &[x, y], expr);

    let points = [
        ([1.0, 2.0], [3.0, -1.0]),
        ([-2.0, 0.5], [0.25, 1.5]),
        ([2.5, -3.0], [-1.0, -0.5]),
        ([0.0, 1.0], [1.0, 0.0]),
    ];
    let batched: Vec<([f64; 2], [f64; 2])> = points.iter().copied().cycle().take(32).collect();
    let mut re_cols: Vec<Vec<f64>> = vec![Vec::new(), Vec::new()];
    let mut im_cols: Vec<Vec<f64>> = vec![Vec::new(), Vec::new()];
    let mut want = Vec::new();
    for &(z1, z2) in &batched {
        let got = eval_complex(&program, &[z1, z2]);
        let naive = c_sqrt(c_add(c_mul(z1, z1), c_mul(z2, z2)));
        assert_rel(got[0], naive[0], 1e-13, "complex hypot re");
        assert_rel(got[1], naive[1], 1e-13, "complex hypot im");
        re_cols[0].push(z1[0]);
        im_cols[0].push(z1[1]);
        re_cols[1].push(z2[0]);
        im_cols[1].push(z2[1]);
        want.push(naive);
    }

    let in_re: Vec<&[f64]> = re_cols.iter().map(|c| c.as_slice()).collect();
    let in_im: Vec<&[f64]> = im_cols.iter().map(|c| c.as_slice()).collect();
    let mut out_re = vec![0.0f64; batched.len()];
    let mut out_im = vec![0.0f64; batched.len()];
    program
        .eval_complex_batch_soa(&in_re, &in_im, &mut [&mut out_re], &mut [&mut out_im])
        .unwrap();
    for i in 0..batched.len() {
        assert_rel(out_re[i], want[i][0], 1e-13, "SoA complex hypot re");
        assert_rel(out_im[i], want[i][1], 1e-13, "SoA complex hypot im");
    }
}

#[test]
fn complex_logsumexp2_extreme_range() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let expr = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            &[fun(&arena, FunKind::Exp, a), fun(&arena, FunKind::Exp, b)],
        ),
    );
    let program = compile(&arena, &[a, b], expr);
    let ln2 = std::f64::consts::LN_2;

    let got = eval_complex(&program, &[[1000.0, 0.5], [1000.0, 0.5]]);
    assert_rel(got[0], 1000.0 + ln2, 1e-15, "complex lse re");
    assert_rel(got[1], 0.5, 1e-15, "complex lse im");

    let got = eval_complex(
        &program,
        &[[f64::NEG_INFINITY, 0.0], [f64::NEG_INFINITY, 0.0]],
    );
    assert_eq!(got, [f64::NEG_INFINITY, 0.0]);

    let n = 32usize;
    let a_re = vec![1000.0f64; n];
    let a_im = vec![0.5f64; n];
    let b_re = vec![1000.0f64; n];
    let b_im = vec![0.5f64; n];
    let mut out_re = vec![0.0f64; n];
    let mut out_im = vec![0.0f64; n];
    program
        .eval_complex_batch_soa(
            &[&a_re, &b_re],
            &[&a_im, &b_im],
            &mut [&mut out_re],
            &mut [&mut out_im],
        )
        .unwrap();
    for i in 0..n {
        assert_rel(out_re[i], 1000.0 + ln2, 1e-15, "SoA extreme lse re");
        assert_rel(out_im[i], 0.5, 1e-15, "SoA extreme lse im");
    }
}

#[test]
fn complex_logsumexp2_matches_naive_general_points() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let expr = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            &[fun(&arena, FunKind::Exp, a), fun(&arena, FunKind::Exp, b)],
        ),
    );
    let program = compile(&arena, &[a, b], expr);

    let points = [
        ([1.0, 0.5], [2.0, -1.0]),
        ([-1.5, 2.0], [0.5, 0.25]),
        ([3.0, -0.75], [-2.0, 1.25]),
        ([0.0, 0.0], [0.0, 0.0]),
    ];
    let batched: Vec<([f64; 2], [f64; 2])> = points.iter().copied().cycle().take(32).collect();
    let mut re_cols: Vec<Vec<f64>> = vec![Vec::new(), Vec::new()];
    let mut im_cols: Vec<Vec<f64>> = vec![Vec::new(), Vec::new()];
    let mut want = Vec::new();
    for &(z1, z2) in &batched {
        let got = eval_complex(&program, &[z1, z2]);
        let naive = c_log(c_add(c_exp(z1), c_exp(z2)));
        assert_rel(got[0], naive[0], 1e-13, "complex lse re");
        assert_rel(got[1], naive[1], 1e-13, "complex lse im");
        re_cols[0].push(z1[0]);
        im_cols[0].push(z1[1]);
        re_cols[1].push(z2[0]);
        im_cols[1].push(z2[1]);
        want.push(naive);
    }

    let in_re: Vec<&[f64]> = re_cols.iter().map(|c| c.as_slice()).collect();
    let in_im: Vec<&[f64]> = im_cols.iter().map(|c| c.as_slice()).collect();
    let mut out_re = vec![0.0f64; batched.len()];
    let mut out_im = vec![0.0f64; batched.len()];
    program
        .eval_complex_batch_soa(&in_re, &in_im, &mut [&mut out_re], &mut [&mut out_im])
        .unwrap();
    for i in 0..batched.len() {
        assert_rel(out_re[i], want[i][0], 1e-13, "SoA complex lse re");
        assert_rel(out_im[i], want[i][1], 1e-13, "SoA complex lse im");
    }
}

#[test]
fn f32_reference_evaluator_covers_stable_ops() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let hypot = fun(
        &arena,
        FunKind::Sqrt,
        add(&arena, &[square(&arena, x), square(&arena, y)]),
    );
    let program = compile(&arena, &[x, y], hypot);
    let xs = [3e20f32, 0.0, -3.0, 1.0];
    let ys = [4e20f32, 0.0, -4.0, f32::INFINITY];
    let (xr, yr): (Vec<f32>, Vec<f32>) = (xs.to_vec(), ys.to_vec());
    let mut out = vec![0.0f32; xs.len()];
    eval_batch_f32_reference(&program, &[&xr, &yr], &mut [&mut out]).unwrap();
    for i in 0..xs.len() {
        let want = if xs[i].is_nan() || ys[i].is_nan() {
            f32::NAN
        } else {
            let hi = xs[i].abs().max(ys[i].abs());
            let lo = xs[i].abs().min(ys[i].abs());
            if hi == 0.0 {
                0.0
            } else if !hi.is_finite() {
                hi
            } else {
                let r = lo / hi;
                hi * (1.0 + r * r).sqrt()
            }
        };
        if want.is_nan() {
            assert!(out[i].is_nan());
        } else {
            assert_rel(out[i] as f64, want as f64, 1e-6, "f32 hypot");
        }
    }

    let lse = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            &[fun(&arena, FunKind::Exp, x), fun(&arena, FunKind::Exp, y)],
        ),
    );
    let program = compile(&arena, &[x, y], lse);
    let xs = [100.0f32, -100.0, 0.0, f32::NEG_INFINITY];
    let ys = [100.0f32, -100.0, 0.0, f32::NEG_INFINITY];
    let (xr, yr): (Vec<f32>, Vec<f32>) = (xs.to_vec(), ys.to_vec());
    let mut out = vec![0.0f32; xs.len()];
    eval_batch_f32_reference(&program, &[&xr, &yr], &mut [&mut out]).unwrap();
    let ln2 = std::f32::consts::LN_2;
    let want = [100.0 + ln2, -100.0 + ln2, ln2, f32::NEG_INFINITY];
    for i in 0..xs.len() {
        assert_rel(out[i] as f64, want[i] as f64, 1e-6, "f32 lse");
    }
}

// ----------------------------------------------------------------------
// WGSL emission
// ----------------------------------------------------------------------

#[test]
fn wgsl_emits_stable_helpers_only_when_used() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let hypot = fun(
        &arena,
        FunKind::Sqrt,
        add(&arena, &[square(&arena, x), square(&arena, y)]),
    );
    let lse = fun(
        &arena,
        FunKind::Log,
        add(
            &arena,
            &[fun(&arena, FunKind::Exp, x), fun(&arena, FunKind::Exp, y)],
        ),
    );

    let hypot_program = compile(&arena, &[x, y], hypot);
    for profile in [WgslProfile::F32, WgslProfile::F64] {
        let src = emit_wgsl(&hypot_program, profile).unwrap();
        assert!(src.contains("fn zym_hypot2("), "missing hypot helper");
        assert!(!src.contains("zyn_lse2") && !src.contains("fn zym_lse2("));
        assert!(src.contains("zym_hypot2(s"));
        validate_wgsl(&src);
    }

    let lse_program = compile(&arena, &[x, y], lse);
    for profile in [WgslProfile::F32, WgslProfile::F64] {
        let src = emit_wgsl(&lse_program, profile).unwrap();
        assert!(src.contains("fn zym_lse2("), "missing lse helper");
        assert!(!src.contains("fn zym_hypot2("));
        assert!(src.contains("zym_lse2(s"));
        validate_wgsl(&src);
    }

    // Programs without stable ops keep the old shader text exactly.
    let plain = add(&arena, &[fun(&arena, FunKind::Sin, x), y]);
    let plain_program = compile(&arena, &[x, y], plain);
    let src = emit_wgsl(&plain_program, WgslProfile::F64).unwrap();
    assert!(!src.contains("zym_hypot2"));
    assert!(!src.contains("zym_lse2"));
    validate_wgsl(&src);
}

#[test]
fn wgsl_fp30_rejects_stable_instructions() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let hypot = fun(
        &arena,
        FunKind::Sqrt,
        add(&arena, &[square(&arena, x), square(&arena, y)]),
    );
    let program = compile(&arena, &[x, y], hypot);
    let err = emit_wgsl(&program, WgslProfile::Fp30(PRIME_469762049)).unwrap_err();
    assert!(matches!(err, JitError::UnsupportedOp { .. }), "{err:?}");
}

// ----------------------------------------------------------------------
// SkeletonCache sign safety
// ----------------------------------------------------------------------

#[test]
fn skeleton_constant_swap_never_creates_hypot2() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");

    let build = |c: i64| {
        fun(
            &arena,
            FunKind::Sqrt,
            add(
                &arena,
                &[
                    mul(&arena, &[int(&arena, c), square(&arena, x)]),
                    square(&arena, y),
                ],
            ),
        )
    };
    // Same shape, different patchable coefficient.
    let e4 = build(4);
    let e9 = build(9);
    let fresh9 = CompiledProgram::compile(&arena, &[x, y], &[e9], CompileOptions::default())
        .expect("fresh compile");
    let eneg = build(-4);
    let fresh_neg = CompiledProgram::compile(&arena, &[x, y], &[eneg], CompileOptions::default())
        .expect("fresh negative compile");

    let mut cache = SkeletonCache::new();
    let cached4 = cache
        .compile(&arena, &[x, y], &[e4], CompileOptions::default())
        .expect("cached first");
    let cached9 = cache
        .compile(&arena, &[x, y], &[e9], CompileOptions::default())
        .expect("cached second");
    assert_eq!(
        cache.cache_hits(),
        1,
        "coefficient-only difference must reuse the skeleton"
    );
    let p4 = cached4.program();
    let p9 = cached9.program();
    assert_eq!(count(p4, Opcode::Hypot2), 0);
    assert_eq!(count(p9, Opcode::Hypot2), 0);

    let values = [3.0f64, 4.0];
    let mut a = [0.0f64];
    let mut b = [0.0f64];
    cached9.eval_point(&values, &mut a).expect("cached eval");
    fresh9.eval_point(&values, &mut b).expect("fresh eval");
    assert_eq!(a[0].to_bits(), b[0].to_bits());
    assert_rel(a[0], 9.0f64.mul_add(9.0, 16.0).sqrt(), 1e-15, "c*(x^2)+y^2");

    // A patched negative coefficient must stay on the generic `Sqrt` path.
    let cached_neg = cache
        .compile(&arena, &[x, y], &[eneg], CompileOptions::default())
        .expect("cached negative");
    assert_eq!(count(cached_neg.program(), Opcode::Hypot2), 0);
    let mut n = [0.0f64];
    let mut f = [0.0f64];
    cached_neg
        .eval_point(&values, &mut n)
        .expect("cached neg eval");
    fresh_neg
        .eval_point(&values, &mut f)
        .expect("fresh neg eval");
    assert_eq!(n[0].to_bits(), f[0].to_bits());
    assert!(n[0].is_nan(), "sqrt(-4*9 + 16) must stay NaN, got {}", n[0]);
}

#[test]
fn skeleton_hypot2_shape_is_reused() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let u = sym(&arena, "u");
    let v = sym(&arena, "v");
    let build = |p: ExprId, q: ExprId| {
        fun(
            &arena,
            FunKind::Sqrt,
            add(&arena, &[square(&arena, p), square(&arena, q)]),
        )
    };
    let e1 = build(x, y);
    let e2 = build(u, v);
    let mut cache = SkeletonCache::new();
    let c1 = cache
        .compile(&arena, &[x, y], &[e1], CompileOptions::default())
        .expect("compile 1");
    let c2 = cache
        .compile(&arena, &[u, v], &[e2], CompileOptions::default())
        .expect("compile 2");
    assert_eq!(
        cache.cache_hits(),
        1,
        "isomorphic hypot must reuse skeleton"
    );
    assert_eq!(count(c1.program(), Opcode::Hypot2), 1);
    assert_eq!(count(c2.program(), Opcode::Hypot2), 1);

    let xs = [3e200f64, 3.0, 0.0];
    let ys = [4e200f64, 4.0, 0.0];
    let mut o1 = [0.0f64];
    let mut o2 = [0.0f64];
    for i in 0..xs.len() {
        c1.eval_point(&[xs[i], ys[i]], &mut o1).unwrap();
        c2.eval_point(&[xs[i], ys[i]], &mut o2).unwrap();
        assert_eq!(o1[0].to_bits(), o2[0].to_bits());
    }
}
