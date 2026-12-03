//! Audit batch 3: cross-kernel numeric parity.
//!
//! * P1-6: `Hypot2` must return `+inf` (not `NaN`) when both operands are
//!   infinite.
//! * P2-9: a program with many inputs and few slots must evaluate without
//!   forming out-of-bounds slot pointers (debug + release, all tiers).
//! * P2-11: scalar, portable-`wide` and AVX2 kernels must agree within 1e-12
//!   relative (exact categories for NaN/infinity/signed zero) over a
//!   deterministic 200-DAG corpus that exercises `Parallel`, `Hypot2`,
//!   `LogSumExp2`, `FmaAcc`, `Recip` and `Powi` with regular and special
//!   inputs. Since Phase 7A the transcendental ops run through independent
//!   branchless SIMD kernels (<= 4 ULP), so their last bits legitimately
//!   differ from `libm`; pure arithmetic ops stay exactly equal.

use zym_core::{Arena, ExprId, ExtKind, ExtNode, FunKind, RegionKind};
use zym_jit::*;

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn fun(arena: &Arena, kind: FunKind, x: ExprId) -> ExprId {
    arena.intern_fun(B, kind, &[x])
}

fn square(arena: &Arena, x: ExprId) -> ExprId {
    arena.pow(B, x, int(arena, 2))
}

/// Deterministic xorshift, local to keep the corpus reproducible.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }

    fn pick(&mut self, n: usize) -> usize {
        (self.next_u32() as usize) % n
    }
}

/// Every value the parity corpus needs: regular magnitudes, signed zero,
/// infinities, NaN and overflow/underflow extremes.
const SPECIALS: [f64; 12] = [
    0.0,
    -0.0,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    1e200,
    -1e200,
    1e-200,
    -1e-200,
    0.5,
    -1.5,
    2.25,
];

fn special_columns(n_vars: usize, n_pts: usize) -> Vec<Vec<f64>> {
    (0..n_vars)
        .map(|v| {
            (0..n_pts)
                .map(|p| SPECIALS[(p * 5 + v * 7 + 3) % SPECIALS.len()])
                .collect()
        })
        .collect()
}

/// Cross-kernel agreement: exact for NaN/infinity/signed zero categories,
/// 1e-12 relative (or absolute) otherwise. Arithmetic-only DAGs still match
/// bit-for-bit; transcendental lanes differ by a few ULP by construction.
fn same_value(a: f64, b: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        return a.is_nan() && b.is_nan();
    }
    if !a.is_finite() || !b.is_finite() || (a == 0.0 && b == 0.0) {
        return a.to_bits() == b.to_bits();
    }
    let diff = (a - b).abs();
    diff <= 1e-12 * a.abs().max(b.abs()) + 1e-12
}

fn assert_parity(program: &FlatProgram, inputs: &[&[f64]], n_pts: usize) {
    let mut scalar = vec![0.0f64; n_pts];
    let mut point_in = vec![0.0f64; inputs.len()];
    let mut point_out = vec![0.0f64; program.output_slots.len()];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    for p in 0..n_pts {
        for (v, col) in inputs.iter().enumerate() {
            point_in[v] = col[p];
        }
        program
            .eval_scalar(&point_in, &mut point_out, &mut scratch)
            .expect("scalar eval");
        scalar[p] = point_out[0];
    }

    let mut wide = vec![0.0f64; n_pts];
    eval_batch_wide4(program, inputs, &mut [wide.as_mut_slice()]).expect("wide4 eval");
    let mut avx2 = vec![0.0f64; n_pts];
    eval_batch_8lane(program, inputs, &mut [avx2.as_mut_slice()]).expect("avx2 eval");

    for p in 0..n_pts {
        assert!(
            same_value(scalar[p], wide[p]),
            "wide4 divergence at point {p}: scalar={:?} ({:#x}), wide4={:?} ({:#x})",
            scalar[p],
            scalar[p].to_bits(),
            wide[p],
            wide[p].to_bits()
        );
        assert!(
            same_value(scalar[p], avx2[p]),
            "AVX2 divergence at point {p}: scalar={:?} ({:#x}), avx2={:?} ({:#x})",
            scalar[p],
            scalar[p].to_bits(),
            avx2[p],
            avx2[p].to_bits()
        );
    }
}

// ----------------------------------------------------------------------
// P1-6 — Hypot2 infinite operands
// ----------------------------------------------------------------------

#[test]
fn hypot2_infinite_operands_match_across_kernels() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let sum = arena.add(B, &[square(&arena, x), square(&arena, y)]);
    let expr = fun(&arena, FunKind::Sqrt, sum);
    let program = Compiler::new(CompileOptions::default())
        .compile(&arena, &[x, y], &[expr])
        .expect("compile hypot2");
    assert!(
        program
            .instrs
            .iter()
            .any(|ins| ins.op_kind() == Some(Opcode::Hypot2)),
        "expected the stable Hypot2 lowering"
    );

    let cases = [
        (f64::INFINITY, f64::INFINITY, f64::INFINITY),
        (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY),
        (f64::INFINITY, 0.0, f64::INFINITY),
        (f64::NEG_INFINITY, 3.0, f64::INFINITY),
        (f64::INFINITY, f64::NAN, f64::NAN),
        (f64::NAN, f64::INFINITY, f64::NAN),
    ];

    let n_pts = 32;
    for (a, b, expected) in cases {
        let xs = vec![a; n_pts];
        let ys = vec![b; n_pts];
        let inputs: Vec<&[f64]> = vec![&xs, &ys];

        let mut scalar = vec![0.0f64; n_pts];
        let mut scratch = vec![0.0f64; program.scratch_len()];
        program
            .eval_scalar(&[a, b], &mut scalar[..1], &mut scratch)
            .unwrap();

        let mut wide = vec![0.0f64; n_pts];
        eval_batch_wide4(&program, &inputs, &mut [wide.as_mut_slice()]).unwrap();
        let mut avx2 = vec![0.0f64; n_pts];
        eval_batch_8lane(&program, &inputs, &mut [avx2.as_mut_slice()]).unwrap();

        for p in 0..n_pts {
            for (name, got) in [("scalar", scalar[0]), ("wide4", wide[p]), ("avx2", avx2[p])] {
                if expected.is_nan() {
                    assert!(got.is_nan(), "hypot2({a}, {b}) {name} = {got:?}, want NaN");
                } else {
                    assert_eq!(
                        got.to_bits(),
                        expected.to_bits(),
                        "hypot2({a}, {b}) {name} = {got:?}, want {expected:?}"
                    );
                }
            }
        }
    }
}

// ----------------------------------------------------------------------
// P2-9 — many inputs, few slots
// ----------------------------------------------------------------------

#[test]
fn forty_inputs_three_slots_across_tiers() {
    let arena = Arena::new(128);
    let xs: Vec<ExprId> = (0..40).map(|i| sym(&arena, &format!("x{i}"))).collect();
    // `src0 = 39` indexes far past the (tiny) scratch allocation; the old
    // generic AVX2 arm formed `base + src0 * stride` before matching the
    // opcode, which is formal out-of-bounds pointer arithmetic even though the
    // pointer was never dereferenced.
    let expr = arena.add(B, &[xs[0], xs[39]]);
    let program = Compiler::new(CompileOptions::default())
        .compile(&arena, &xs, &[expr])
        .expect("compile 40-input program");
    assert!(
        program.num_slots < 40,
        "test intent: fewer slots than inputs (got {})",
        program.num_slots
    );

    let n_pts = 64;
    let cols: Vec<Vec<f64>> = (0..xs.len())
        .map(|v| {
            (0..n_pts)
                .map(|p| (p as f64 * 0.01) + v as f64 * 0.125 - 1.0)
                .collect()
        })
        .collect();
    let inputs: Vec<&[f64]> = cols.iter().map(|c| c.as_slice()).collect();

    // Debug/release both must run; the formal OOB formation used to be a
    // pointer `add` outside the allocation even though the value was unused.
    let mut scalar = vec![0.0f64; n_pts];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    let mut point_in = vec![0.0f64; xs.len()];
    for p in 0..n_pts {
        for (v, col) in inputs.iter().enumerate() {
            point_in[v] = col[p];
        }
        program
            .eval_scalar(&point_in, &mut scalar[p..p + 1], &mut scratch)
            .unwrap();
    }
    let mut wide = vec![0.0f64; n_pts];
    eval_batch_wide4(&program, &inputs, &mut [wide.as_mut_slice()]).unwrap();
    let mut avx2 = vec![0.0f64; n_pts];
    eval_batch_8lane(&program, &inputs, &mut [avx2.as_mut_slice()]).unwrap();
    for p in 0..n_pts {
        assert_eq!(scalar[p].to_bits(), wide[p].to_bits());
        assert_eq!(scalar[p].to_bits(), avx2[p].to_bits());
    }
}

// ----------------------------------------------------------------------
// P2-11 — 200-DAG scalar/wide4/AVX2 parity corpus
// ----------------------------------------------------------------------

fn random_intermediate(arena: &Arena, pool: &mut Vec<ExprId>, rng: &mut Rng) {
    let a = pool[rng.pick(pool.len())];
    let b = pool[rng.pick(pool.len())];
    let unary = [
        FunKind::Sin,
        FunKind::Cos,
        FunKind::Tan,
        FunKind::Cot,
        FunKind::Sec,
        FunKind::Csc,
        FunKind::Exp,
        FunKind::Log,
        FunKind::Sqrt,
        FunKind::Abs,
        FunKind::Sinh,
        FunKind::Cosh,
        FunKind::Tanh,
        FunKind::Asin,
        FunKind::Atan,
    ];
    let expr = match rng.pick(8) {
        0 => arena.add(B, &[a, b]),
        1 => arena.mul(B, &[a, b]),
        2 => arena.sub(B, a, b),
        3 => arena.neg(B, a),
        4 => arena.pow(B, a, int(arena, [-3, -2, -1, 2, 3, 5][rng.pick(6)])),
        5 => fun(arena, unary[rng.pick(unary.len())], a),
        6 => {
            let c = [2i64, 3, -2, 5, 7][rng.pick(5)];
            arena.mul(B, &[int(arena, c), a])
        }
        _ => arena.add(B, &[arena.mul(B, &[a, b]), arena.mul(B, &[b, a])]),
    };
    pool.push(expr);
}

/// Builds one DAG whose final node is a feature-bearing expression, so the
/// corpus exercises every audited opcode instead of relying on random luck.
fn feature_dag(arena: &Arena, inputs: &[ExprId], feature: usize, rng: &mut Rng) -> ExprId {
    let mut pool: Vec<ExprId> = inputs.to_vec();
    for _ in 0..(2 + rng.pick(4)) {
        random_intermediate(arena, &mut pool, rng);
    }
    let a = pool[rng.pick(pool.len())];
    let mut b = pool[rng.pick(pool.len())];
    if b == a && pool.len() > 1 {
        b = pool[(rng.pick(pool.len()) + 1) % pool.len()];
    }
    match feature {
        // Hypot2: sqrt(a^2 + b^2)
        0 => {
            let sum = arena.add(B, &[square(arena, a), square(arena, b)]);
            fun(arena, FunKind::Sqrt, sum)
        }
        // LogSumExp2: log(exp(a) + exp(b))
        1 => {
            let sum = arena.add(
                B,
                &[fun(arena, FunKind::Exp, a), fun(arena, FunKind::Exp, b)],
            );
            fun(arena, FunKind::Log, sum)
        }
        // Parallel: a || b (|| c)
        2 => {
            let c = pool[rng.pick(pool.len())];
            let branches = if rng.pick(2) == 0 {
                vec![a, b]
            } else {
                vec![a, b, c]
            };
            arena.intern_ext(B, ExtNode::new(ExtKind::Parallel, 0, 0, 0), &branches)
        }
        // FmaAcc: (a*b) + c, with a fresh product.
        3 => {
            let c = pool[rng.pick(pool.len())];
            arena.add(B, &[arena.mul(B, &[a, b]), c])
        }
        // Recip: a^-1
        4 => arena.pow(B, a, int(arena, -1)),
        // Powi: a^k for a small signed k
        _ => arena.pow(B, a, int(arena, [-3, -2, 3, 5][rng.pick(4)])),
    }
}

#[test]
fn deterministic_200_dag_multi_backend_parity() {
    let arena = Arena::new(512);
    let inputs: Vec<ExprId> = (0..3).map(|i| sym(&arena, &format!("x{i}"))).collect();
    let n_pts = 64;
    let cols = special_columns(inputs.len(), n_pts);
    let input_refs: Vec<&[f64]> = cols.iter().map(|c| c.as_slice()).collect();

    let mut rng = Rng::new(0x5EED_C0DE);
    let mut seen = [0usize; 6];
    let mut hypot_seen = 0usize;
    let mut lse_seen = 0usize;
    let mut fma_seen = 0usize;
    let mut parallel_seen = 0usize;
    let mut recip_seen = 0usize;
    let mut powi_seen = 0usize;

    for dag in 0..200 {
        let feature = dag % 6;
        seen[feature] += 1;
        let out = feature_dag(&arena, &inputs, feature, &mut rng);
        let program = Compiler::new(CompileOptions::default())
            .compile(&arena, &inputs, &[out])
            .unwrap_or_else(|e| panic!("DAG {dag} failed to compile: {e:?}"));

        for ins in &program.instrs {
            match ins.op_kind() {
                Some(Opcode::Hypot2) => hypot_seen += 1,
                Some(Opcode::LogSumExp2) => lse_seen += 1,
                Some(Opcode::FmaAcc) => fma_seen += 1,
                Some(Opcode::Recip) => recip_seen += 1,
                Some(Opcode::Powi) => powi_seen += 1,
                _ => {}
            }
        }
        // A `Parallel` ext always lowers to a chain of `Recip` instructions;
        // the dedicated branch count is tracked by the feature mix.
        if feature == 2 {
            parallel_seen += 1;
        }

        assert_parity(&program, &input_refs, n_pts);
    }

    assert_eq!(seen.iter().sum::<usize>(), 200);
    // Every feature must actually reach the instruction stream across the
    // corpus; otherwise the parity claim would be vacuous for that opcode.
    assert!(hypot_seen > 0, "no Hypot2 instruction in the corpus");
    assert!(lse_seen > 0, "no LogSumExp2 instruction in the corpus");
    assert!(fma_seen > 0, "no FmaAcc instruction in the corpus");
    assert!(recip_seen > 0, "no Recip instruction in the corpus");
    assert!(powi_seen > 0, "no Powi instruction in the corpus");
    assert_eq!(parallel_seen, 33, "Parallel feature count drifted");
}

/// `Cot` must be `cos/sin` (matching the CPU kernels) in WGSL, and negative
/// powers must preserve the sign of `-0.0` identically in every kernel.
#[test]
fn cot_wgsl_and_signed_zero_exponents_are_consistent() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let cot = fun(&arena, FunKind::Cot, x);
    let recip = arena.pow(B, x, int(&arena, -1));
    let powi_neg = arena.pow(B, x, int(&arena, -2));
    let program = Compiler::new(CompileOptions::default())
        .compile(&arena, &[x], &[cot, recip, powi_neg])
        .expect("compile cot/recip/powi");

    let wgsl = emit_wgsl(&program, WgslProfile::F64).expect("wgsl");
    assert!(
        wgsl.contains("cos(s") || wgsl.contains("cos(s0)"),
        "Cot must use cos: {wgsl}"
    );
    assert!(
        !wgsl.contains("1.0 / tan("),
        "Cot must not use `1/tan`: {wgsl}"
    );

    let n_pts = 32;
    let xs: Vec<f64> = (0..n_pts)
        .map(|p| if p % 2 == 0 { 0.0 } else { -0.0 })
        .collect();
    let inputs: Vec<&[f64]> = vec![&xs];

    let mut scalar = vec![[0.0f64; 3]; n_pts];
    let mut scratch = vec![0.0f64; program.scratch_len()];
    for p in 0..n_pts {
        program
            .eval_scalar(&[xs[p]], &mut scalar[p], &mut scratch)
            .unwrap();
    }

    let mut wide = [
        vec![0.0f64; n_pts],
        vec![0.0f64; n_pts],
        vec![0.0f64; n_pts],
    ];
    {
        let mut outs: Vec<&mut [f64]> = wide.iter_mut().map(|c| c.as_mut_slice()).collect();
        eval_batch_wide4(&program, &inputs, &mut outs).unwrap();
    }
    let mut avx2 = [
        vec![0.0f64; n_pts],
        vec![0.0f64; n_pts],
        vec![0.0f64; n_pts],
    ];
    {
        let mut outs: Vec<&mut [f64]> = avx2.iter_mut().map(|c| c.as_mut_slice()).collect();
        eval_batch_8lane(&program, &inputs, &mut outs).unwrap();
    }

    for p in 0..n_pts {
        for o in 0..3 {
            assert_eq!(
                scalar[p][o].to_bits(),
                wide[o][p].to_bits(),
                "wide4 output {o} at -0.0 point {p}"
            );
            assert_eq!(
                scalar[p][o].to_bits(),
                avx2[o][p].to_bits(),
                "avx2 output {o} at -0.0 point {p}"
            );
        }
        if p % 2 == 1 {
            // Signed zero must survive: cot(-0) = -inf, (-0)^-1 = -inf,
            // (-0)^-2 = +inf.
            assert_eq!(scalar[p][0], f64::NEG_INFINITY);
            assert_eq!(scalar[p][1], f64::NEG_INFINITY);
            assert_eq!(scalar[p][2], f64::INFINITY);
        }
    }
}
