//! P0 regression: custom-function rebuilds must never drop or shift arguments.
//!
//! `Arena::children_of` returns the logical `[args...]` view for custom
//! functions; physical storage is `[fun_sym_id, args...]`. A double slice of
//! `[1..]` used to silently turn `f(a)` into `f()` and `g(a, b)` into `g(b)`.

use zym_core::{Arena, Assumptions, ExprId, FunKind, Op, RegionKind, SymbolId};
use zym_rules::{
    alpha_canonicalize, expand, expand_parallel, extract_skeleton, fold_parallel, logcombine,
    match_pattern, powsimp, radsimp, replace_all, simplify, simplify_fast, simplify_fast_batch,
    simplify_ground, subs, Pattern, BATCH_PARALLEL_MIN_EXPRS,
};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn positive_sym(arena: &Arena, name: &str) -> ExprId {
    let sym = arena.symbol_with_assumptions(name, Assumptions::POSITIVE);
    arena.intern_sym(B, sym)
}

fn int(arena: &Arena, value: i64) -> ExprId {
    arena.int(B, value)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(B, args)
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(B, args)
}

fn pow(arena: &Arena, base: ExprId, exp: ExprId) -> ExprId {
    arena.pow(B, base, exp)
}

fn fun(arena: &Arena, kind: FunKind, arg: ExprId) -> ExprId {
    arena.intern_fun(B, kind, &[arg])
}

fn custom(arena: &Arena, name: &str, args: &[ExprId]) -> ExprId {
    arena.intern_custom_fun(B, arena.symbol(name), args)
}

/// `sin(x)^2 + cos(x)^2`, the canonical argument used by the original repro.
fn trig_identity(arena: &Arena, x: ExprId) -> ExprId {
    let two = int(arena, 2);
    let sin = fun(arena, FunKind::Sin, x);
    let cos = fun(arena, FunKind::Cos, x);
    add(arena, &[pow(arena, sin, two), pow(arena, cos, two)])
}

fn assert_custom(arena: &Arena, id: ExprId, name: &str, arity: usize, what: &str) {
    assert_eq!(arena.op(id), Op::Fun, "{what}: head is not Fun");
    let sym = arena.fun_custom_symbol(id);
    assert!(sym.is_some(), "{what}: custom function symbol lost");
    assert_eq!(
        arena.symbols.name(sym.expect("custom symbol")),
        name,
        "{what}: function name changed"
    );
    assert_eq!(
        arena.children_of(id).len(),
        arity,
        "{what}: custom function arity changed"
    );
}

// ----------------------------------------------------------------------
// simplify / simplify_fast / simplify_ground
// ----------------------------------------------------------------------

#[test]
fn simplify_keeps_one_argument() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let one = int(&arena, 1);
    let expr = custom(&arena, "f", &[trig_identity(&arena, x)]);
    let out = simplify(&arena, expr);
    assert_custom(&arena, out, "f", 1, "simplify(f(sin^2+cos^2))");
    assert_eq!(out, custom(&arena, "f", &[one]));
}

#[test]
fn simplify_keeps_two_arguments_without_left_shift() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let one = int(&arena, 1);
    let expr = custom(&arena, "g", &[trig_identity(&arena, x), y]);
    let out = simplify(&arena, expr);
    assert_custom(&arena, out, "g", 2, "simplify(g(sin^2+cos^2, y))");
    assert_eq!(out, custom(&arena, "g", &[one, y]));
    assert_eq!(arena.children_of(out)[1], y, "second argument shifted");
}

#[test]
fn simplify_keeps_zero_argument_function() {
    let arena = Arena::new(8);
    let h = custom(&arena, "h", &[]);
    let out = simplify(&arena, h);
    assert_custom(&arena, out, "h", 0, "simplify(h())");
    assert_eq!(out, h);
}

#[test]
fn simplify_keeps_nested_custom_arguments() {
    let arena = Arena::new(32);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let one = int(&arena, 1);
    let zero = int(&arena, 0);
    let inner = custom(
        &arena,
        "g",
        &[trig_identity(&arena, x), add(&arena, &[x, zero])],
    );
    let expr = custom(&arena, "f", &[inner, y]);
    let out = simplify(&arena, expr);
    let expected_inner = custom(&arena, "g", &[one, x]);
    let expected = custom(&arena, "f", &[expected_inner, y]);
    assert_custom(&arena, out, "f", 2, "nested simplify");
    assert_eq!(out, expected);
}

#[test]
fn simplify_fast_keeps_one_argument() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let one = int(&arena, 1);
    let expr = custom(&arena, "f", &[trig_identity(&arena, x)]);
    let out = simplify_fast(&arena, expr);
    assert_custom(&arena, out, "f", 1, "simplify_fast");
    assert_eq!(out, custom(&arena, "f", &[one]));
}

#[test]
fn simplify_ground_keeps_one_argument() {
    let arena = Arena::new(16);
    let four = int(&arena, 4);
    let two = int(&arena, 2);
    let sqrt4 = fun(&arena, FunKind::Sqrt, four);
    let expr = custom(&arena, "f", &[sqrt4]);
    let out = simplify_ground(&arena, expr);
    assert_custom(&arena, out, "f", 1, "simplify_ground");
    assert_eq!(out, custom(&arena, "f", &[two]));
}

#[test]
fn simplify_fast_batch_keeps_custom_arguments() {
    let mut arena = Arena::new(64);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let one = int(&arena, 1);
    let expr_f = custom(&arena, "f", &[trig_identity(&arena, x)]);
    let expr_g = custom(&arena, "g", &[trig_identity(&arena, x), y]);
    let expected_f = custom(&arena, "f", &[one]);
    let expected_g = custom(&arena, "g", &[one, y]);

    // Exercise both the serial fast path and the parallel (>=256) path.
    let inputs: Vec<ExprId> = (0..BATCH_PARALLEL_MIN_EXPRS + 8)
        .map(|i| if i % 2 == 0 { expr_f } else { expr_g })
        .collect();
    let out = simplify_fast_batch(&mut arena, &inputs);
    assert_eq!(out.len(), inputs.len());
    for (i, &id) in out.iter().enumerate() {
        if i % 2 == 0 {
            assert_custom(&arena, id, "f", 1, "batch simplify_fast(f)");
            assert_eq!(id, expected_f);
        } else {
            assert_custom(&arena, id, "g", 2, "batch simplify_fast(g)");
            assert_eq!(id, expected_g);
        }
    }
}

// ----------------------------------------------------------------------
// expand / subs / replace_all
// ----------------------------------------------------------------------

#[test]
fn expand_keeps_one_argument() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let one = int(&arena, 1);
    let two = int(&arena, 2);
    let square = pow(&arena, add(&arena, &[x, one]), two);
    let expr = custom(&arena, "f", &[square]);
    let out = expand(&arena, expr);
    let expected_arg = add(&arena, &[pow(&arena, x, two), mul(&arena, &[two, x]), one]);
    assert_custom(&arena, out, "f", 1, "expand");
    assert_eq!(out, custom(&arena, "f", &[expected_arg]));
}

#[test]
fn subs_keeps_one_and_two_arguments() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let z = sym(&arena, "z");
    let pairs = [(arena.symbol("x"), y)];

    let out = subs(&arena, custom(&arena, "f", &[x]), &pairs);
    assert_custom(&arena, out, "f", 1, "subs(f(x))");
    assert_eq!(out, custom(&arena, "f", &[y]));

    let out = subs(&arena, custom(&arena, "g", &[x, z]), &pairs);
    assert_custom(&arena, out, "g", 2, "subs(g(x, z))");
    assert_eq!(out, custom(&arena, "g", &[y, z]));
}

#[test]
fn replace_all_keeps_one_and_two_arguments() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let z = sym(&arena, "z");
    let pattern = Pattern::lit(x);
    let replace = |_arena: &Arena, _region: RegionKind, _binds: &[(u16, ExprId)]| y;

    let out = replace_all(&arena, B, custom(&arena, "f", &[x]), &pattern, replace, 1);
    assert_custom(&arena, out, "f", 1, "replace_all(f(x))");
    assert_eq!(out, custom(&arena, "f", &[y]));

    let out = replace_all(
        &arena,
        B,
        custom(&arena, "g", &[x, z]),
        &pattern,
        replace,
        1,
    );
    assert_custom(&arena, out, "g", 2, "replace_all(g(x, z))");
    assert_eq!(out, custom(&arena, "g", &[y, z]));
}

#[test]
fn pattern_matching_side_does_not_touch_custom_arity() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let expr = custom(&arena, "g", &[x, y]);

    // A literal pattern matches the whole custom call without rebuilding it.
    let binds = match_pattern(&arena, &Pattern::lit(expr), expr, 1_024);
    assert_eq!(binds.as_deref(), Some(&[][..]));
    assert_custom(&arena, expr, "g", 2, "literal match");

    // Builtin function patterns never reinterpret a custom head, so they
    // cannot bind or shift its arguments.
    let builtin = Pattern::Fun(FunKind::Sin, vec![Pattern::wild(0)]);
    assert!(match_pattern(&arena, &builtin, expr, 1_024).is_none());
    assert_custom(&arena, expr, "g", 2, "builtin pattern miss");
}

// ----------------------------------------------------------------------
// Circuit parallel rewrites
// ----------------------------------------------------------------------

#[test]
fn circuit_parallel_rewrites_keep_custom_arguments() {
    let mut arena = Arena::new(32);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let y = sym(&arena, "y");

    let sum = add(&arena, &[r1, r2]);
    let product = mul(&arena, &[r1, r2]);
    let impedance = mul(&arena, &[product, pow(&arena, sum, int(&arena, -1))]);
    let expr = custom(&arena, "f", &[impedance, y]);

    let folded = fold_parallel(&mut arena, expr);
    let parallel = arena.parallel(B, &[r1, r2]);
    let expected_folded = custom(&arena, "f", &[parallel, y]);
    assert_custom(&arena, folded, "f", 2, "fold_parallel");
    assert_eq!(folded, expected_folded);

    let expanded = expand_parallel(&mut arena, folded);
    let inverse = add(
        &arena,
        &[
            pow(&arena, r1, int(&arena, -1)),
            pow(&arena, r2, int(&arena, -1)),
        ],
    );
    let rational = pow(&arena, inverse, int(&arena, -1));
    let expected_expanded = custom(&arena, "f", &[rational, y]);
    assert_custom(&arena, expanded, "f", 2, "expand_parallel");
    assert_eq!(expanded, expected_expanded);
    assert_eq!(arena.children_of(expanded)[1], y);

    // Round-trip back to the compact parallel form.
    let refolded = fold_parallel(&mut arena, expanded);
    assert_custom(&arena, refolded, "f", 2, "fold_parallel round-trip");
    assert_eq!(refolded, expected_folded);
}

// ----------------------------------------------------------------------
// simp_extra family
// ----------------------------------------------------------------------

#[test]
fn powsimp_keeps_custom_arguments() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let y = sym(&arena, "y");
    let combined = mul(&arena, &[pow(&arena, x, a), pow(&arena, x, b)]);
    let expr = custom(&arena, "f", &[combined, y]);
    let out = powsimp(&arena, expr, Assumptions::NONE, false);
    let expected_argument = pow(&arena, x, add(&arena, &[a, b]));
    assert_custom(&arena, out, "f", 2, "powsimp");
    assert_eq!(out, custom(&arena, "f", &[expected_argument, y]));
}

#[test]
fn logcombine_keeps_custom_arguments() {
    let arena = Arena::new(16);
    let x = positive_sym(&arena, "x");
    let y = positive_sym(&arena, "y");
    let z = sym(&arena, "z");
    let logs = add(
        &arena,
        &[fun(&arena, FunKind::Log, x), fun(&arena, FunKind::Log, y)],
    );
    let expr = custom(&arena, "f", &[logs, z]);
    let out = logcombine(&arena, expr, Assumptions::NONE, false);
    let expected_log = fun(&arena, FunKind::Log, mul(&arena, &[x, y]));
    assert_custom(&arena, out, "f", 2, "logcombine");
    assert_eq!(out, custom(&arena, "f", &[expected_log, z]));
}

#[test]
fn radsimp_keeps_custom_arguments() {
    let arena = Arena::new(16);
    let a = sym(&arena, "a");
    let y = sym(&arena, "y");
    let sqrt_a = fun(&arena, FunKind::Sqrt, a);
    let reciprocal = pow(&arena, sqrt_a, int(&arena, -1));
    let expr = custom(&arena, "f", &[reciprocal, y]);
    let out = radsimp(&arena, expr);
    let expected_argument = mul(&arena, &[sqrt_a, pow(&arena, a, int(&arena, -1))]);
    assert_custom(&arena, out, "f", 2, "radsimp");
    assert_eq!(out, custom(&arena, "f", &[expected_argument, y]));
}

// ----------------------------------------------------------------------
// Skeleton helpers
// ----------------------------------------------------------------------

#[test]
fn alpha_canonicalize_preserves_arity() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let expr = custom(&arena, "f", &[x]);
    let (out, vars) = alpha_canonicalize(&arena, expr);
    assert_eq!(vars.len(), 1, "alpha_canonicalize lost the variable slot");
    assert!(arena.fun_custom_symbol(out).is_some());
    assert_eq!(
        arena.children_of(out).len(),
        1,
        "alpha_canonicalize dropped the custom argument"
    );
}

#[test]
fn extract_skeleton_preserves_arity() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let expr = custom(&arena, "g", &[x, y]);
    let skeleton = extract_skeleton(&arena, expr);
    assert!(arena.fun_custom_symbol(skeleton.skeleton_expr).is_some());
    assert_eq!(
        arena.children_of(skeleton.skeleton_expr).len(),
        2,
        "extract_skeleton dropped or shifted a custom argument"
    );
    assert_eq!(skeleton.vars.len(), 2);
}

// ----------------------------------------------------------------------
// Symbol id spelling escape hatch
// ----------------------------------------------------------------------

#[test]
fn custom_function_symbol_helper_is_consistent() {
    let arena = Arena::new(8);
    let f: SymbolId = arena.symbol("f");
    let x = sym(&arena, "x");
    let expr = arena.intern_custom_fun(B, f, &[x]);
    assert_eq!(arena.fun_custom_symbol(expr), Some(f));
    assert_eq!(arena.children_of(expr), &[x]);
}
