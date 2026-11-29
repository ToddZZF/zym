//! Phase 4.5 acceptance: monotonic TRS soundness, zero-bloat properties,
//! skeleton normalization, branch-cut traps and scratch hygiene.

use std::collections::HashMap;

use zym_core::{Arena, ExprId, FunKind, NodeFlags, RegionKind, SymbolId};
use zym_rules::*;

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(RegionKind::Base, arena.symbol(name))
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(RegionKind::Base, v)
}

fn rat(arena: &Arena, n: i64, d: i64) -> ExprId {
    arena.rat(RegionKind::Base, n, d)
}

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(RegionKind::Base, k, &[x])
}

fn powi(arena: &Arena, x: ExprId, e: i64) -> ExprId {
    arena.pow(RegionKind::Base, x, int(arena, e))
}

fn contains_log_of_wild(p: &Pat) -> bool {
    match p {
        Pat::Wild(_) | Pat::Int(_) | Pat::Rat(_, _) => false,
        Pat::Add(items) | Pat::Mul(items) => items.iter().any(contains_log_of_wild),
        Pat::Pow(a, b) => contains_log_of_wild(a) || contains_log_of_wild(b),
        Pat::Fun(FunKind::Log, args) => args.iter().any(|a| matches!(a, Pat::Wild(_))),
        Pat::Fun(_, args) => args.iter().any(contains_log_of_wild),
    }
}

fn instantiate(arena: &Arena, region: RegionKind, p: &Pat, subst: &[ExprId]) -> ExprId {
    match p {
        Pat::Wild(s) => subst[*s as usize],
        Pat::Int(v) => arena.int(region, *v),
        Pat::Rat(n, d) => arena.rat(region, *n, *d),
        Pat::Add(items) => {
            let children: Vec<ExprId> = items
                .iter()
                .map(|p| instantiate(arena, region, p, subst))
                .collect();
            arena.add(region, &children)
        }
        Pat::Mul(items) => {
            let children: Vec<ExprId> = items
                .iter()
                .map(|p| instantiate(arena, region, p, subst))
                .collect();
            arena.mul(region, &children)
        }
        Pat::Pow(a, b) => {
            let base = instantiate(arena, region, a, subst);
            let exp = instantiate(arena, region, b, subst);
            arena.pow(region, base, exp)
        }
        Pat::Fun(kind, args) => {
            let children: Vec<ExprId> = args
                .iter()
                .map(|p| instantiate(arena, region, p, subst))
                .collect();
            arena.intern_fun(region, *kind, &children)
        }
    }
}

/// Minimal real evaluator with an explicit stack (no dependency on JIT here).
fn eval_real(arena: &Arena, expr: ExprId, point: &HashMap<u32, f64>) -> Option<f64> {
    let mut memo: HashMap<ExprId, f64> = HashMap::new();
    let mut stack = vec![(expr, false)];
    while let Some((id, ready)) = stack.pop() {
        if memo.contains_key(&id) {
            continue;
        }
        if !ready {
            stack.push((id, true));
            for &c in arena.children_of(id).iter().rev() {
                stack.push((c, false));
            }
            continue;
        }
        let value = match arena.op(id) {
            zym_core::Op::Zero => 0.0,
            zym_core::Op::Int | zym_core::Op::Rat => {
                zym_jit::coeff_to_f64(arena, arena.coeff_of(id)?)
            }
            zym_core::Op::Sym => *point.get(&arena.node(id).payload)?,
            zym_core::Op::Add => arena
                .children_of(id)
                .iter()
                .map(|&c| memo.get(&c).copied())
                .sum::<Option<f64>>()?,
            zym_core::Op::Mul => arena
                .children_of(id)
                .iter()
                .map(|&c| memo.get(&c).copied())
                .product::<Option<f64>>()?,
            zym_core::Op::Pow => {
                let children = arena.children_of(id);
                let b = *memo.get(&children[0])?;
                let e = *memo.get(&children[1])?;
                b.powf(e)
            }
            zym_core::Op::Fun => {
                let kind = arena.fun_kind(id)?;
                let x = *memo.get(&arena.children_of(id)[0])?;
                match kind {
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
            zym_core::Op::Ext => return None,
        };
        memo.insert(id, value);
    }
    let v = *memo.get(&expr)?;
    v.is_finite().then_some(v)
}

fn free_symbol_ids(arena: &Arena, ids: &[ExprId]) -> Vec<SymbolId> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<ExprId> = ids.to_vec();
    while let Some(id) = stack.pop() {
        if arena.op(id) == zym_core::Op::Sym {
            let s = SymbolId(arena.node(id).payload);
            if seen.insert(s.0) {
                out.push(s);
            }
        }
        stack.extend(arena.children_of(id).iter().copied());
    }
    out.sort_by_key(|s| s.0);
    out
}

fn close(a: f64, b: f64) -> bool {
    let scale = a.abs().max(b.abs()).max(1.0);
    (a - b).abs() <= 1e-10 * scale
}

// ----------------------------------------------------------------------
// Static validator + numerical soundness for every table rule
// ----------------------------------------------------------------------

#[test]
fn every_rule_passes_the_static_validator() {
    validate_all().unwrap_or_else(|(name, issue)| {
        panic!(
            "rule {name} violates the Stage-1 contract: {}",
            issue.describe()
        )
    });
}

#[test]
fn every_rule_is_numerically_sound_on_its_domain() {
    let arena = Arena::new(32);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let z = sym(&arena, "z");

    for rule in RULES {
        let max_slot = rule.lhs.max_slot().unwrap_or(0) as usize;
        let mut subst = vec![x, y, z, x, y, z, x, y];
        match rule.guard {
            Guard::ProvablyNonNeg => subst[0] = powi(&arena, x, 2),
            Guard::ProvablyInUnitInterval => subst[0] = fun(&arena, FunKind::Sin, x),
            Guard::None => {}
        }
        let lhs = instantiate(&arena, RegionKind::Base, &rule.lhs, &subst);
        let rhs = instantiate(&arena, RegionKind::Base, &rule.rhs, &subst);
        let out = apply_table_rule(
            &RuleCtx {
                arena: &arena,
                region: RegionKind::Scratch,
            },
            rule,
            lhs,
            true,
        )
        .unwrap_or_else(|| panic!("rule {} did not fire on its own pattern", rule.name));
        assert!(
            expr_eq(&arena, out, rhs),
            "rule {} built an unexpected rhs",
            rule.name
        );

        // Numeric equivalence. Rules that take `log(w)` of a wildcard use the
        // positive-real domain; everything else is checked on both signs.
        let positive_only = contains_log_of_wild(&rule.lhs);
        let points: &[(f64, f64, f64)] = if positive_only {
            &[(0.43, 1.27, 0.81), (1.91, 0.37, 2.33), (0.7, 2.9, 1.1)]
        } else {
            &[
                (0.43, 1.27, 0.81),
                (-0.71, 2.19, -1.33),
                (2.33, -1.07, 0.37),
            ]
        };
        let vars = free_symbol_ids(&arena, &[lhs, out]);
        let mut checked = 0usize;
        for &(xv, yv, zv) in points {
            let mut values: HashMap<u32, f64> = HashMap::new();
            values.insert(arena.symbol("x").0, xv);
            values.insert(arena.symbol("y").0, yv);
            values.insert(arena.symbol("z").0, zv);
            let (Some(a), Some(b)) = (
                eval_real(&arena, lhs, &values),
                eval_real(&arena, out, &values),
            ) else {
                continue;
            };
            assert!(
                close(a, b),
                "rule {}: lhs {a} vs rhs {b} at ({xv}, {yv}, {zv})",
                rule.name
            );
            checked += 1;
        }
        assert!(
            checked >= 2,
            "rule {}: fewer than two finite sample points (vars={})",
            rule.name,
            vars.len()
        );
        assert!(max_slot < 8);
    }
}

// ----------------------------------------------------------------------
// Branch-cut traps
// ----------------------------------------------------------------------

#[test]
fn branch_cut_traps_are_respected() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");

    // sqrt(x^2) -> |x| on the real branch; -3 must evaluate to 3.
    let x2 = powi(&arena, x, 2);
    let sqrt_x2 = fun(&arena, FunKind::Sqrt, x2);
    let abs_x = fun(&arena, FunKind::Abs, x);
    assert_eq!(simplify_fast(&arena, sqrt_x2), abs_x);
    let mut values = HashMap::new();
    values.insert(arena.symbol("x").0, -3.0);
    let v = eval_real(&arena, abs_x, &values).unwrap();
    assert!((v - 3.0).abs() < 1e-12);

    // The same rewrite is disabled when real assumptions are off.
    let complex_safe = simplify_fast_with_config(
        &arena,
        sqrt_x2,
        RewriteConfig {
            assume_real: false,
            ..RewriteConfig::fast()
        },
    );
    assert_eq!(complex_safe, sqrt_x2);

    // log(exp(x)) -> x is a real-branch identity.
    let expx = fun(&arena, FunKind::Exp, x);
    let log_expx = fun(&arena, FunKind::Log, expx);
    assert_eq!(simplify_fast(&arena, log_expx), x);
    let complex_safe = simplify_fast_with_config(
        &arena,
        log_expx,
        RewriteConfig {
            assume_real: false,
            ..RewriteConfig::fast()
        },
    );
    assert_eq!(complex_safe, log_expx);

    // asin(sin(x)) must NOT simplify to x: x = 2.5 is outside [-pi/2, pi/2].
    let asin_sin = fun(&arena, FunKind::Asin, fun(&arena, FunKind::Sin, x));
    let out = simplify_fast(&arena, asin_sin);
    assert_eq!(
        out, asin_sin,
        "asin(sin x) is not x outside the principal range"
    );
    let mut values = HashMap::new();
    values.insert(arena.symbol("x").0, 2.5);
    let v = eval_real(&arena, out, &values).unwrap();
    assert!((v - (std::f64::consts::PI - 2.5)).abs() < 1e-12);
}

// ----------------------------------------------------------------------
// Randomized property test: 2,000 DAGs, zero bloat, preservation,
// idempotence, scratch hygiene.
// ----------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn random_expr(arena: &Arena, rng: &mut Rng, depth: u32, vars: &[ExprId]) -> ExprId {
    if depth == 0 || rng.pick(100) < 18 {
        return match rng.pick(3) {
            0 => int(arena, [-2, -1, 1, 2, 3][rng.pick(5)]),
            1 => rat(arena, 1, 2),
            _ => vars[rng.pick(vars.len())],
        };
    }
    match rng.pick(100) {
        0..=34 => {
            let a = random_expr(arena, rng, depth - 1, vars);
            let b = random_expr(arena, rng, depth - 1, vars);
            arena.add(RegionKind::Base, &[a, b])
        }
        35..=64 => {
            let a = random_expr(arena, rng, depth - 1, vars);
            let b = random_expr(arena, rng, depth - 1, vars);
            arena.mul(RegionKind::Base, &[a, b])
        }
        65..=79 => {
            let a = random_expr(arena, rng, depth - 1, vars);
            let e = [-2, -1, 2, 3][rng.pick(4)];
            // `0^negative` is undefined; keep the structural base non-zero so
            // the canonical constructor is exercised on a valid node.
            let base = if e < 0 && arena.op(a) == zym_core::Op::Zero {
                arena.add(RegionKind::Base, &[a, int(arena, 1)])
            } else {
                a
            };
            powi(arena, base, e)
        }
        _ => {
            let a = random_expr(arena, rng, depth - 1, vars);
            fun(arena, FunKind::ALL[rng.pick(FunKind::ALL.len())], a)
        }
    }
}

#[test]
fn randomized_simplify_fast_is_sound_and_bloat_free() {
    let mut arena = Arena::new(64);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let vars = [x, y];
    let mut rng = Rng(0x5EED_4A11_2026);
    let points = [(0.61, 1.37), (-0.83, 2.11), (1.77, -0.49)];

    for i in 0..2_000 {
        let expr = random_expr(&arena, &mut rng, 4, &vars);
        let before = MeasureMode::Ops.cost(&arena, expr);
        let before_ops = arena.meta(expr).n_ops;
        let out = simplify_fast(&arena, expr);
        let after = MeasureMode::Ops.cost(&arena, out);
        assert!(
            after <= before && arena.meta(out).n_ops <= before_ops,
            "iteration {i}: bloat {:?} -> {:?}",
            before,
            after
        );

        // Numerical preservation on every point where both are defined.
        let mut values = HashMap::new();
        for &(xv, yv) in &points {
            values.insert(arena.symbol("x").0, xv);
            values.insert(arena.symbol("y").0, yv);
            if let (Some(a), Some(b)) = (
                eval_real(&arena, expr, &values),
                eval_real(&arena, out, &values),
            ) {
                assert!(close(a, b), "iteration {i}: {a} vs {b} at ({xv}, {yv})");
            }
        }

        // Idempotence.
        let again = simplify_fast(&arena, out);
        assert!(
            expr_eq(&arena, again, out),
            "iteration {i}: simplify_fast is not idempotent"
        );
    }

    // An explicit reset returns the scratch region to zero.
    arena.reset_scratch();
    assert_eq!(arena.scratch_node_count(), 0);
    assert_eq!(arena.scratch_children_count(), 0);
}

#[test]
fn repeated_calls_do_not_accumulate_scratch_nodes() {
    let mut arena = Arena::new(32);
    let x = sym(&arena, "x");
    let expr = arena.add(
        RegionKind::Base,
        &[
            powi(&arena, fun(&arena, FunKind::Sin, x), 2),
            powi(&arena, fun(&arena, FunKind::Cos, x), 2),
        ],
    );
    // Warm the hash-consed scratch interner.
    let first = simplify_fast(&arena, expr);
    let baseline = arena.scratch_node_count();
    for _ in 0..2_000 {
        let out = simplify_fast(&arena, expr);
        assert!(expr_eq(&arena, out, first));
        assert_eq!(
            arena.scratch_node_count(),
            baseline,
            "identical inputs must reuse scratch nodes"
        );
    }
    arena.reset_scratch();
    assert_eq!(arena.scratch_node_count(), 0);
}

#[test]
fn l_max_budget_never_bloats_and_still_simplifies() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let sinx = fun(&arena, FunKind::Sin, x);
    let cosx = fun(&arena, FunKind::Cos, x);
    let expr = arena.add(
        RegionKind::Base,
        &[powi(&arena, sinx, 2), powi(&arena, cosx, 2)],
    );
    for l_max in [2u16, 3, 4, 5] {
        let out = simplify_fast_with_config(
            &arena,
            expr,
            RewriteConfig::fast().with_max_pattern_ops(l_max),
        );
        assert!(MeasureMode::Ops.cost(&arena, out) <= MeasureMode::Ops.cost(&arena, expr));
    }
    // L_max = 5 admits the Pythagorean rule (pattern_ops = 5).
    let out =
        simplify_fast_with_config(&arena, expr, RewriteConfig::fast().with_max_pattern_ops(5));
    assert_eq!(out, int(&arena, 1));
}

// ----------------------------------------------------------------------
// Skeleton normalization
// ----------------------------------------------------------------------

#[test]
fn alpha_canonicalization_dedups_renamed_expressions() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let e1 = arena.add(
        RegionKind::Base,
        &[
            fun(&arena, FunKind::Sin, x),
            arena.mul(RegionKind::Base, &[int(&arena, 2), y]),
        ],
    );
    let e2 = arena.add(
        RegionKind::Base,
        &[
            fun(&arena, FunKind::Sin, a),
            arena.mul(RegionKind::Base, &[int(&arena, 2), b]),
        ],
    );
    let (c1, v1) = alpha_canonicalize(&arena, e1);
    let (c2, v2) = alpha_canonicalize(&arena, e2);
    assert_eq!(c1, c2);
    assert_eq!(v1.len(), 2);
    assert_eq!(v2.len(), 2);
}

#[test]
fn extract_skeleton_masks_coefficients_not_topology() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let e1 = arena.mul(
        RegionKind::Base,
        &[int(&arena, 2), fun(&arena, FunKind::Exp, x), y],
    );
    let e2 = arena.mul(
        RegionKind::Base,
        &[rat(&arena, 3, 2), fun(&arena, FunKind::Exp, y), x],
    );
    let s1 = extract_skeleton(&arena, e1);
    let s2 = extract_skeleton(&arena, e2);
    assert_eq!(s1.skeleton_hash, s2.skeleton_hash);
    assert_eq!(s1.consts.len(), 1);
    assert_eq!(s1.vars.len(), 2);
    assert_eq!(s1.vars.len(), s2.vars.len());
    assert_eq!(arena.op(s1.skeleton_expr), zym_core::Op::Mul);
}

/// P2-2: `Float` and numeric `Const` extension leaves participate in literal
/// masking, so two expressions that differ only in those values share a
/// skeleton hash.
#[test]
fn extract_skeleton_masks_float_and_const_ext_leaves() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let f1 = arena.float(RegionKind::Base, 1.5);
    let f2 = arena.float(RegionKind::Base, 2.5);
    let s1 = extract_skeleton(&arena, arena.add(RegionKind::Base, &[x, f1]));
    let s2 = extract_skeleton(&arena, arena.add(RegionKind::Base, &[x, f2]));
    assert_eq!(s1.skeleton_hash, s2.skeleton_hash);
    assert_eq!(s1.skeleton_expr, s2.skeleton_expr);
    assert_eq!(s1.consts, vec![1.5]);
    assert_eq!(s2.consts, vec![2.5]);

    let pi = arena.const_in(RegionKind::Base, zym_core::ConstId::Pi);
    let e = arena.const_in(RegionKind::Base, zym_core::ConstId::E);
    let p1 = extract_skeleton(&arena, arena.mul(RegionKind::Base, &[x, pi]));
    let p2 = extract_skeleton(&arena, arena.mul(RegionKind::Base, &[x, e]));
    assert_eq!(p1.skeleton_hash, p2.skeleton_hash);
    assert_eq!(p1.consts.len(), 1);
    assert_eq!(p2.consts.len(), 1);
}

/// P2-13: masking a `Pow` exponent must clear the stale `SMALL_INT_EXP` bit so
/// the skeleton hashes like a structurally rebuilt `Pow(sym, sym)`.
#[test]
fn skeleton_pow_exponent_flags_match_canonical_nodes() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let pow = arena.pow(RegionKind::Base, x, arena.int(RegionKind::Base, 2));
    assert_ne!(arena.node(pow).flags & NodeFlags::SMALL_INT_EXP, 0);
    let sk = extract_skeleton(&arena, pow);
    assert_eq!(
        arena.node(sk.skeleton_expr).flags & NodeFlags::SMALL_INT_EXP,
        0,
        "skeleton Pow kept a stale SMALL_INT_EXP"
    );
    // Structurally equal canonical node built from the masked leaves.
    let rebuilt = arena.pow(
        RegionKind::Base,
        sym(&arena, "$sk_v0"),
        sym(&arena, "$sk_c"),
    );
    assert_eq!(
        arena.meta(sk.skeleton_expr).hash64,
        arena.meta(rebuilt).hash64
    );
}
