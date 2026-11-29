//! Permanent deterministic invariant gate for the whole rewrite surface.
//!
//! 300 seeded random DAGs (arithmetic, trig/exp/log/sqrt/abs, `Parallel`,
//! 0/1/2-argument custom functions and negative rationals) are pushed through
//! every public simplifier. For each result this suite checks:
//!
//! 1. the rewrite does not panic (the test itself would abort);
//! 2. `arena.is_canonical(result)`;
//! 3. `cost(simplify_fast(e)) <= cost(e)`;
//! 4. numerical preservation on three positive real points
//!    (`|a - b| <= 1e-9 * max(1, |a|, |b|)` when both values are defined);
//! 5. `reset_scratch()` leaves `scratch_nodes == 0`, `scratch_children == 0`
//!    and `scratch_big == 0`.
//!
//! The corpus is fully deterministic (fixed seeds); it is a regression alarm,
//! not a random stress test.

use std::collections::HashMap;

use zym_core::{Arena, ExprId, FunKind, Op, RegionKind, SymbolId};
use zym_rules::{
    cancel, expand, expand_parallel, fold_parallel, fu, radsimp, simplify, simplify_fast, together,
    trigsimp, MeasureMode,
};

const B: RegionKind = RegionKind::Base;
const CASES: usize = 300;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn rat(arena: &Arena, n: i64, d: i64) -> ExprId {
    arena.rat(B, n, d)
}

/// Small deterministic xorshift.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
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

    fn sign(&mut self) -> i64 {
        if self.next_u32() & 1 == 0 {
            1
        } else {
            -1
        }
    }
}

struct Corpus {
    vars: Vec<ExprId>,
    custom: Vec<SymbolId>,
    funs: [FunKind; 9],
}

impl Corpus {
    fn new(arena: &Arena) -> Self {
        let vars = ["x", "y", "z"]
            .iter()
            .map(|n| sym(arena, n))
            .collect::<Vec<_>>();
        let custom = vec![arena.symbol("g"), arena.symbol("h")];
        Self {
            vars,
            custom,
            funs: [
                FunKind::Sin,
                FunKind::Cos,
                FunKind::Tan,
                FunKind::Exp,
                FunKind::Log,
                FunKind::Sqrt,
                FunKind::Abs,
                FunKind::Sinh,
                FunKind::Atan,
            ],
        }
    }

    fn leaf(&self, arena: &Arena, rng: &mut Rng) -> ExprId {
        match rng.pick(6) {
            0 => int(arena, rng.sign() * (1 + rng.pick(7) as i64)),
            1 => {
                let n = rng.sign() * (1 + rng.pick(5) as i64);
                let d = 1 + rng.pick(5) as i64;
                rat(arena, n, d)
            }
            _ => self.vars[rng.pick(self.vars.len())],
        }
    }

    fn expr(&self, arena: &Arena, depth: u32, rng: &mut Rng) -> ExprId {
        if depth == 0 {
            return self.leaf(arena, rng);
        }
        let a = self.expr(arena, depth - 1, rng);
        let b = self.expr(arena, depth - 1, rng);
        match rng.pick(14) {
            0 => arena.add(B, &[a, b]),
            1 => arena.mul(B, &[a, b]),
            2 => arena.sub(B, a, b),
            3 => arena.neg(B, a),
            4 => {
                let k = [-3i64, -2, -1, 1, 2, 3][rng.pick(6)];
                arena.pow(B, a, int(arena, k))
            }
            5 => {
                let k = self.funs[rng.pick(self.funs.len())];
                arena.intern_fun(B, k, &[a])
            }
            6 => {
                let c = self.expr(arena, depth - 1, rng);
                arena.parallel(B, &[a, b, c])
            }
            7 => {
                let f = self.custom[rng.pick(self.custom.len())];
                arena.intern_custom_fun(B, f, &[])
            }
            8 => {
                let f = self.custom[rng.pick(self.custom.len())];
                arena.intern_custom_fun(B, f, &[a])
            }
            9 => {
                let f = self.custom[rng.pick(self.custom.len())];
                arena.intern_custom_fun(B, f, &[a, b])
            }
            10 => {
                let n = rng.sign() * (1 + rng.pick(4) as i64);
                let d = 1 + rng.pick(4) as i64;
                arena.mul(B, &[rat(arena, n, d), a])
            }
            11 => arena.add(B, &[a, b, self.expr(arena, depth - 1, rng)]),
            12 => {
                let k = self.funs[rng.pick(self.funs.len())];
                arena.intern_fun(B, k, &[arena.add(B, &[a, b])])
            }
            // A genuine fraction: a * b^-1.
            _ => arena.mul(B, &[a, arena.pow(B, b, int(arena, -1))]),
        }
    }
}

/// Ordered real evaluation (`Option`: `None` for unsupported custom functions
/// or non-real operations).
fn eval(arena: &Arena, expr: ExprId, point: &HashMap<u32, f64>) -> Option<f64> {
    let mut memo: HashMap<ExprId, f64> = HashMap::new();
    let mut stack: Vec<(ExprId, bool)> = vec![(expr, false)];
    while let Some((id, ready)) = stack.pop() {
        if memo.contains_key(&id) {
            continue;
        }
        let children = arena.children_of(id);
        if !ready {
            stack.push((id, true));
            for &c in children.iter().rev() {
                if !memo.contains_key(&c) {
                    stack.push((c, false));
                }
            }
            continue;
        }
        let value = match arena.op(id) {
            Op::Zero | Op::Int | Op::Rat => {
                let c = arena.coeff_of(id)?;
                zym_jit::coeff_to_f64(arena, c)
            }
            Op::Sym => *point.get(&arena.node(id).payload)?,
            Op::Add => children
                .iter()
                .try_fold(0.0, |acc, &c| memo.get(&c).map(|v| acc + v))?,
            Op::Mul => children
                .iter()
                .try_fold(1.0, |acc, &c| memo.get(&c).map(|v| acc * v))?,
            Op::Pow => {
                let b = *memo.get(&children[0])?;
                let e = *memo.get(&children[1])?;
                b.powf(e)
            }
            Op::Fun => {
                let x = *memo.get(children.first()?)?;
                match arena.fun_kind(id)? {
                    FunKind::Sin => x.sin(),
                    FunKind::Cos => x.cos(),
                    FunKind::Tan => x.tan(),
                    FunKind::Cot => x.cos() / x.sin(),
                    FunKind::Sec => 1.0 / x.cos(),
                    FunKind::Csc => 1.0 / x.sin(),
                    FunKind::Exp => x.exp(),
                    FunKind::Log => x.ln(),
                    FunKind::Sqrt => x.sqrt(),
                    FunKind::Abs => x.abs(),
                    FunKind::Sinh => x.sinh(),
                    FunKind::Cosh => x.cosh(),
                    FunKind::Tanh => x.tanh(),
                    FunKind::Asin => x.asin(),
                    FunKind::Atan => x.atan(),
                }
            }
            Op::Ext => {
                let ext = arena.ext_of(id)?;
                match ext.kind {
                    zym_core::ExtKind::Const => ext.const_id()?.to_f64(),
                    zym_core::ExtKind::Float => f64::from_bits(ext.aux_u64()),
                    zym_core::ExtKind::Parallel => {
                        if children.is_empty() {
                            return None;
                        }
                        let mut sum = 0.0;
                        for &c in children {
                            let z = *memo.get(&c)?;
                            if z == 0.0 {
                                return None;
                            }
                            sum += 1.0 / z;
                        }
                        if sum == 0.0 || !sum.is_finite() {
                            return None;
                        }
                        1.0 / sum
                    }
                    _ => return None,
                }
            }
        };
        memo.insert(id, value);
    }
    memo.get(&expr).copied()
}

fn close_enough(a: f64, b: f64) -> bool {
    let scale = a.abs().max(b.abs()).max(1.0);
    (a - b).abs() <= 1e-9 * scale
}

#[derive(Default)]
struct Features {
    parallel: usize,
    custom: [usize; 3],
    builtin: usize,
    negative_rational: usize,
    compared: usize,
}

fn scan_features(arena: &Arena, root: ExprId, f: &mut Features) {
    let mut seen: std::collections::HashSet<ExprId> = std::collections::HashSet::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        match arena.op(id) {
            Op::Rat => {
                if let Some(c) = arena.coeff_of(id) {
                    if c.is_negative(&arena.base_big) {
                        f.negative_rational += 1;
                    }
                }
            }
            Op::Fun => {
                if let Some(sym) = arena.fun_custom_symbol(id) {
                    match arena.children_of(id).len() {
                        0 => f.custom[0] += 1,
                        1 => f.custom[1] += 1,
                        2 => f.custom[2] += 1,
                        _ => {}
                    }
                    let _ = sym;
                } else {
                    f.builtin += 1;
                }
            }
            Op::Ext => {
                if arena.ext_of(id).map(|e| e.kind) == Some(zym_core::ExtKind::Parallel) {
                    f.parallel += 1;
                }
            }
            _ => {}
        }
        for &c in arena.children_of(id) {
            stack.push(c);
        }
    }
}

fn check_preserved(
    arena: &Arena,
    original: ExprId,
    rewritten: ExprId,
    vars: &[ExprId],
    points: &[[f64; 3]],
    label: &str,
    case: usize,
    features: &mut Features,
) {
    let names: Vec<u32> = vars.iter().map(|&v| arena.node(v).payload).collect();
    for point in points {
        let mut env: HashMap<u32, f64> = HashMap::with_capacity(3);
        for (i, &name) in names.iter().enumerate() {
            env.insert(name, point[i]);
        }
        let Some(a) = eval(arena, original, &env) else {
            continue;
        };
        let b = eval(arena, rewritten, &env);
        if !a.is_finite() {
            continue;
        }
        let Some(b) = b else {
            panic!("case {case} {label}: rewrite lost a defined value at {point:?}");
        };
        assert!(
            b.is_finite() && close_enough(a, b),
            "case {case} {label}: {a} vs {b} at {point:?}"
        );
        features.compared += 1;
    }
}

#[test]
fn audit_invariants_random_rewrite_corpus() {
    let mut arena = Arena::new(1024);
    let corpus = Corpus::new(&arena);
    let mut rng = Rng::new(0xA0D1_7B47_C0DE_0001);
    let points = [[0.37, 0.61, 1.23], [1.11, 0.29, 0.77], [2.07, 1.43, 0.31]];
    let mut features = Features::default();

    for case in 0..CASES {
        let depth = 2 + rng.pick(3) as u32; // 2..=4
        let expr = corpus.expr(&arena, depth, &mut rng);
        scan_features(&arena, expr, &mut features);
        let before = MeasureMode::Ops.cost(&arena, expr);

        let fast = simplify_fast(&arena, expr);
        let after = MeasureMode::Ops.cost(&arena, fast);
        assert!(
            after <= before,
            "case {case}: simplify_fast bloat {before:?} -> {after:?}"
        );

        let mut outputs: Vec<(&str, ExprId)> = Vec::with_capacity(9);
        outputs.push(("simplify", simplify(&arena, expr)));
        outputs.push(("simplify_fast", fast));
        outputs.push(("expand", expand(&arena, expr)));
        outputs.push(("cancel", cancel(&arena, expr)));
        outputs.push(("trigsimp", trigsimp(&arena, expr)));
        outputs.push(("fu", fu(&arena, expr)));
        outputs.push(("radsimp", radsimp(&arena, expr)));
        outputs.push(("together", together(&arena, expr)));
        outputs.push(("fold_parallel", fold_parallel(&mut arena, expr)));
        for (label, out) in outputs {
            assert!(
                arena.is_canonical(out),
                "case {case}: {label} returned a non-canonical node"
            );
            check_preserved(
                &arena,
                expr,
                out,
                &corpus.vars,
                &points,
                label,
                case,
                &mut features,
            );
        }
        let expanded_parallel = expand_parallel(&mut arena, expr);
        assert!(
            arena.is_canonical(expanded_parallel),
            "case {case}: expand_parallel returned a non-canonical node"
        );
        check_preserved(
            &arena,
            expr,
            expanded_parallel,
            &corpus.vars,
            &points,
            "expand_parallel",
            case,
            &mut features,
        );

        // Bound the base arena: the scratch region is reset every 50 cases so
        // the corpus cannot accumulate unbounded internal state.
        if case % 50 == 49 {
            arena.reset_scratch();
        }
    }

    // Coverage: the corpus must actually contain every required feature, and
    // the numeric check must have compared real values (not skipped them all).
    assert!(features.parallel > 0, "corpus has no Parallel node");
    assert!(
        features.custom[0] > 0,
        "corpus has no 0-arg custom function"
    );
    assert!(
        features.custom[1] > 0,
        "corpus has no 1-arg custom function"
    );
    assert!(
        features.custom[2] > 0,
        "corpus has no 2-arg custom function"
    );
    assert!(features.builtin > 0, "corpus has no built-in function");
    assert!(
        features.negative_rational > 0,
        "corpus has no negative rational"
    );
    assert!(
        features.compared > 100,
        "numeric preservation was vacuous ({} comparisons)",
        features.compared
    );

    // The explicit zero-leak invariant.
    arena.reset_scratch();
    assert_eq!(arena.scratch_node_count(), 0, "scratch nodes leaked");
    assert_eq!(arena.scratch_children_count(), 0, "scratch children leaked");
    assert_eq!(arena.scratch_big.len(), 0, "scratch_big leaked");
}
