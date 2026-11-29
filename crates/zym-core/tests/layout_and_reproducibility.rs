//! Layout red lines, intern-order reproducibility, and scratch-region lifecycle.

use std::mem::{align_of, size_of};

use zym_core::*;

#[test]
fn exact_byte_layouts() {
    assert_eq!(size_of::<Node8>(), 8);
    assert_eq!(size_of::<ExprId>(), 4);
    assert_eq!(size_of::<Coeff8>(), 8);
    assert_eq!(size_of::<Slot8>(), 8);
    assert_eq!(size_of::<NodeMeta>(), 16);
    assert_eq!(size_of::<Nmod>(), 56);
    assert_eq!(size_of::<FourierPrime>(), 24);
    assert_eq!(size_of::<BigId>(), 4);
    assert_eq!(align_of::<Shard>(), 128);
}

fn sym_expr(arena: &mut Arena, name: &str) -> ExprId {
    let id = arena.symbol(name);
    arena.intern_sym(RegionKind::Base, id)
}

fn build_target(arena: &mut Arena, order: &[&str]) -> ExprId {
    for name in order {
        arena.symbol(name);
    }
    let x = sym_expr(arena, "x");
    let y = sym_expr(arena, "y");
    let z = sym_expr(arena, "z");
    let w = sym_expr(arena, "w");
    let two = arena.int(RegionKind::Base, 2);
    let two_y = arena.mul(RegionKind::Base, &[two, y]);
    let neg_z = arena.neg(RegionKind::Base, z);
    let left = arena.add(RegionKind::Base, &[x, two_y, neg_z]);
    let right = arena.add(RegionKind::Base, &[w, x, y]);
    arena.mul(RegionKind::Base, &[left, right])
}

fn sexpr(arena: &Arena, id: ExprId) -> String {
    match arena.op(id) {
        Op::Zero => "0".to_string(),
        Op::Int | Op::Rat => arena.coeff_of(id).unwrap().to_string_value(&arena.base_big),
        Op::Sym => {
            let sym = SymbolId(arena.node(id).payload);
            arena.symbols.name(sym).to_string()
        }
        Op::Fun => {
            let name = match arena.fun_kind(id) {
                Some(f) => f.name().to_string(),
                None => {
                    let sym = arena.fun_custom_symbol(id).unwrap();
                    arena.symbols.name(sym).to_string()
                }
            };
            let args: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| sexpr(arena, c))
                .collect();
            format!("({} {})", name, args.join(" "))
        }
        Op::Add => {
            let args: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| sexpr(arena, c))
                .collect();
            format!("(+ {})", args.join(" "))
        }
        Op::Mul => {
            let args: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| sexpr(arena, c))
                .collect();
            format!("(* {})", args.join(" "))
        }
        Op::Pow => {
            let args: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| sexpr(arena, c))
                .collect();
            format!("(^ {})", args.join(" "))
        }
        Op::Ext => {
            let ext = arena.ext_of(id).expect("extension record");
            let args: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| sexpr(arena, c))
                .collect();
            format!("({} {})", ext.kind.name(), args.join(" "))
        }
    }
}

#[test]
fn intern_order_independence() {
    let mut arena1 = Arena::new(8);
    let root1 = build_target(&mut arena1, &["x", "y", "z", "w"]);

    let mut arena2 = Arena::new(8);
    let root2 = build_target(&mut arena2, &["w", "z", "y", "x"]);

    // The symbol ids must differ, proving the test is meaningful.
    let sym_x1 = arena1
        .symbols
        .iter()
        .find(|(_, d)| d.name == "x")
        .unwrap()
        .0;
    let sym_x2 = arena2
        .symbols
        .iter()
        .find(|(_, d)| d.name == "x")
        .unwrap()
        .0;
    assert_ne!(sym_x1.0, sym_x2.0, "symbol ids should differ across arenas");

    // Content hash and full recursive structure must be identical.
    assert_eq!(
        arena1.meta(root1).hash64,
        arena2.meta(root2).hash64,
        "root hash64 must be intern-order independent"
    );
    assert_eq!(sexpr(&arena1, root1), sexpr(&arena2, root2));
    assert_eq!(arena1.meta(root1).n_ops, arena2.meta(root2).n_ops);
    assert_eq!(arena1.meta(root1).feat_mask, arena2.meta(root2).feat_mask);
}

#[test]
fn commutative_construction_is_order_independent() {
    let mut arena = Arena::new(8);
    let x = sym_expr(&mut arena, "x");
    let y = sym_expr(&mut arena, "y");
    let z = sym_expr(&mut arena, "z");

    let a = arena.add(RegionKind::Base, &[x, y, z]);
    let b = arena.add(RegionKind::Base, &[z, y, x]);
    assert_eq!(a, b);

    let m1 = arena.mul(RegionKind::Base, &[x, y, z]);
    let m2 = arena.mul(RegionKind::Base, &[z, x, y]);
    assert_eq!(m1, m2);

    // Coefficient extraction and like-term merging.
    let two = arena.int(RegionKind::Base, 2);
    let three = arena.int(RegionKind::Base, 3);
    let two_x = arena.mul(RegionKind::Base, &[two, x]);
    let three_x = arena.mul(RegionKind::Base, &[three, x]);
    let sum = arena.add(RegionKind::Base, &[two_x, three_x]);
    let five = arena.int(RegionKind::Base, 5);
    let five_x = arena.mul(RegionKind::Base, &[five, x]);
    assert_eq!(sum, five_x);

    // x + 1 + x -> 2*x + 1
    let one = ExprId::ONE;
    let combined = arena.add(RegionKind::Base, &[x, one, x]);
    let expected = arena.add(RegionKind::Base, &[two_x, one]);
    assert_eq!(combined, expected);

    // x * x^2 -> x^3
    let two_exp = arena.int(RegionKind::Base, 2);
    let x2 = arena.pow(RegionKind::Base, x, two_exp);
    let x3 = arena.pow(RegionKind::Base, x, arena.int(RegionKind::Base, 3));
    assert_eq!(arena.mul(RegionKind::Base, &[x, x2]), x3);

    // Pow folding.
    let zero = ExprId::ZERO;
    assert_eq!(arena.pow(RegionKind::Base, x, zero), ExprId::ONE);
    assert_eq!(arena.pow(RegionKind::Base, x, one), x);
    assert_eq!(arena.pow(RegionKind::Base, zero, two_exp), ExprId::ZERO);
    assert_eq!(arena.pow(RegionKind::Base, one, x), ExprId::ONE);
    // 0^negative is undefined: a canonical NaN (never an unparseable
    // non-canonical Pow(0, -k)).
    let nan = arena.pow(RegionKind::Base, zero, arena.int(RegionKind::Base, -2));
    assert_eq!(arena.const_id(nan), Some(zym_core::ConstId::NaN));
    assert!(arena.is_canonical(nan));
    // 0^symbolic stays an inert, canonical power.
    let zero_pow_x = arena.pow(RegionKind::Base, zero, x);
    assert!(arena.is_canonical(zero_pow_x));
    assert_eq!(arena.children_of(zero_pow_x), &[zero, x]);
    // (x^2)^3 -> x^6
    let six = arena.int(RegionKind::Base, 6);
    let x6 = arena.pow(RegionKind::Base, x, six);
    assert_eq!(
        arena.pow(RegionKind::Base, x2, arena.int(RegionKind::Base, 3)),
        x6
    );
}

fn build_expansion(arena: &Arena, kind: RegionKind, x: ExprId, y: ExprId, z: ExprId) -> ExprId {
    let one = arena.int(kind, 1);
    let base = arena.add(kind, &[one, x, y, z]);
    let mut p = one;
    for _ in 0..4 {
        p = arena.mul(kind, &[p, base]);
    }
    p
}

#[test]
fn scratch_region_lifecycle() {
    let mut arena = Arena::new(8);
    let x = sym_expr(&mut arena, "x");
    let y = sym_expr(&mut arena, "y");
    let z = sym_expr(&mut arena, "z");

    let scratch_expr = build_expansion(&arena, RegionKind::Scratch, x, y, z);
    assert!(scratch_expr.is_scratch());
    assert!(arena.scratch_node_count() > 0);
    assert!(arena.scratch_children_count() > 0);

    let promoted = arena.promote_to_base(scratch_expr);
    assert!(promoted.is_base());

    // Rebuild the same expansion directly in the base region.
    let rebuilt = build_expansion(&arena, RegionKind::Base, x, y, z);
    assert_eq!(promoted, rebuilt, "promotion must intern the same content");
    assert_eq!(arena.meta(promoted).hash64, arena.meta(rebuilt).hash64);
    assert_eq!(sexpr(&arena, promoted), sexpr(&arena, rebuilt));

    // Every node of the promoted graph lives in the base region.
    for item in arena.pre_order(promoted) {
        let (id, _) = item.unwrap();
        assert!(!id.is_scratch(), "promoted graph leaked a scratch id");
    }

    let base_after_promote = arena.base_node_count();
    arena.reset_scratch();
    assert_eq!(arena.scratch_node_count(), 0, "leaked scratch nodes");
    assert_eq!(arena.scratch_children_count(), 0);
    assert_eq!(arena.base_node_count(), base_after_promote);

    // Base region integrity survives the reset.
    assert_eq!(arena.meta(promoted).hash64, arena.meta(rebuilt).hash64);
    assert_eq!(sexpr(&arena, promoted), sexpr(&arena, rebuilt));
}

#[test]
fn explicit_stack_traversal_and_depth_limit() {
    let mut arena = Arena::new(8);
    let x = sym_expr(&mut arena, "x");
    let mut deep = x;
    for _ in 0..5000 {
        deep = arena.fun(RegionKind::Base, FunKind::Sin, &[deep]);
    }
    assert_eq!(arena.expr_depth(deep), 5000);
    assert_eq!(arena.pre_order(deep).count(), 5001);
    assert_eq!(arena.post_order(deep).count(), 5001);

    let mut limited = arena.pre_order_limited(deep, 100);
    let mut saw_error = false;
    while let Some(item) = limited.next() {
        if let Err(VisitError::DepthLimitExceeded { limit }) = item {
            assert_eq!(limit, 100);
            saw_error = true;
            break;
        }
    }
    assert!(saw_error, "depth limit must be enforced iteratively");
}

#[test]
fn wide_nodes_and_saturated_metadata() {
    let mut arena = Arena::new(8);
    let x = sym_expr(&mut arena, "x");
    let mut args = Vec::with_capacity(70_000);
    for i in 1..=70_000i64 {
        let e = arena.int(RegionKind::Base, i);
        args.push(arena.pow(RegionKind::Base, x, e));
    }
    let sum = arena.add(RegionKind::Base, &args);
    let n = arena.node(sum);
    assert_eq!(
        n.arity, WIDE_ARITY,
        "70k children require the wide encoding"
    );
    assert_eq!(arena.children_of(sum).len(), 70_000);
    assert_eq!(arena.meta(sum).n_ops, u16::MAX, "n_ops must saturate");

    // Wide nodes are still canonical and hash-consed.
    args.reverse();
    let sum2 = arena.add(RegionKind::Base, &args);
    assert_eq!(sum, sum2);
}

#[test]
fn meta_aggregation_matches_sympy_count_ops() {
    let mut arena = Arena::new(8);
    let x = sym_expr(&mut arena, "x");
    let one = ExprId::ONE;

    // x + 1 -> 1 ADD.
    let e = arena.add(RegionKind::Base, &[x, one]);
    assert_eq!(arena.meta(e).n_ops, 1);

    // 2*x + 3 -> 1 MUL + 1 ADD = 2.
    let two = arena.int(RegionKind::Base, 2);
    let three = arena.int(RegionKind::Base, 3);
    let two_x = arena.mul(RegionKind::Base, &[two, x]);
    let e = arena.add(RegionKind::Base, &[two_x, three]);
    assert_eq!(arena.meta(e).n_ops, 2);

    // sin(x)*x + sin(x)^2 -> ADD + MUL + POW + 2*SIN = 5, L(x) = 2.
    let sinx = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);
    let term1 = arena.mul(RegionKind::Base, &[sinx, x]);
    let sinx2 = arena.pow(RegionKind::Base, sinx, two);
    let e = arena.add(RegionKind::Base, &[term1, sinx2]);
    assert_eq!(arena.meta(e).n_ops, 5);
    assert_eq!(arena.meta(e).n_trig, 2);
    assert_ne!(arena.meta(e).feat_mask & FeatFlags::HAS_SIN, 0);
    assert_ne!(arena.meta(e).feat_mask & FeatFlags::HAS_TRIG, 0);

    // Negative integers cost one NEG.
    let minus_one = arena.int(RegionKind::Base, -1);
    assert_eq!(arena.meta(minus_one).n_ops, 1);
    // Rationals cost NEG for a negative numerator and DIV for den != 1.
    let neg_half = arena.rat(RegionKind::Base, -1, 2);
    assert_eq!(arena.meta(neg_half).n_ops, 2);

    // SMALL_INT_EXP is set exactly for symbol bases with small integer exponents.
    let sq = arena.pow(RegionKind::Base, x, two);
    assert_ne!(arena.node(sq).flags & NodeFlags::SMALL_INT_EXP, 0);
    let sum2 = arena.add(RegionKind::Base, &[x, one]);
    let weird = arena.pow(RegionKind::Base, sum2, two);
    assert_eq!(arena.node(weird).flags & NodeFlags::SMALL_INT_EXP, 0);
}

#[test]
fn custom_functions_break_the_16_function_limit() {
    use std::collections::HashSet;

    let mut arena = Arena::new(8);
    let x = sym_expr(&mut arena, "x");
    assert_eq!(FunKind::ALL.len(), 15, "15 built-in fast-path ids");

    // Built-ins 0..=14 are fast-path nibbles.
    let mut builtin_hashes = HashSet::new();
    for f in FunKind::ALL {
        let e = arena.fun(RegionKind::Base, f, &[x]);
        assert_eq!(arena.fun_kind(e), Some(f));
        assert_eq!(arena.children_of(e), &[x]);
        assert!(builtin_hashes.insert(arena.meta(e).hash64));
    }

    // 20 user-defined functions: the high-nibble escape removes the 16 limit.
    let mut custom_ids = HashSet::new();
    let mut custom_hashes = HashSet::new();
    let mut by_name = Vec::new();
    for i in 0..20 {
        let name = format!("custom_fun_{i}");
        let sym = arena.symbol(&name);
        let e = arena.fun(RegionKind::Base, sym, &[x]);
        assert_eq!(e, arena.fun_custom(RegionKind::Base, sym, &[x]));
        assert_eq!(arena.fun_kind(e), None);
        assert_eq!(arena.fun_custom_symbol(e), Some(sym));
        assert_eq!(arena.children_of(e), &[x]);
        assert_eq!(arena.node(e).arity, 1);
        assert_ne!(arena.meta(e).feat_mask & FeatFlags::HAS_CUSTOM_FUN, 0);
        assert!(custom_ids.insert(e));
        assert!(custom_hashes.insert(arena.meta(e).hash64));
        by_name.push((name, sym, e));
    }
    assert_eq!(custom_ids.len(), 20);

    // A second arena registering the same names in reverse order must produce
    // the same content hash for the same user function.
    let mut arena2 = Arena::new(8);
    for i in (0..20).rev() {
        arena2.symbol(&format!("custom_fun_{i}"));
    }
    let x2 = sym_expr(&mut arena2, "x");
    let sym2 = arena2.symbol("custom_fun_7");
    let e2 = arena2.fun_custom(RegionKind::Base, sym2, &[x2]);
    let e1 = by_name[7].2;
    assert_eq!(arena.meta(e1).hash64, arena2.meta(e2).hash64);
    assert_eq!(sexpr(&arena, e1), sexpr(&arena2, e2));

    // Scratch custom functions promote to base like any other node.
    let sym5 = by_name[5].1;
    let scratch = arena.fun_custom(RegionKind::Scratch, sym5, &[x]);
    let promoted = arena.promote_to_base(scratch);
    assert!(promoted.is_base());
    assert_eq!(promoted, by_name[5].2);
    arena.reset_scratch();
    assert_eq!(arena.scratch_node_count(), 0);

    // Extra args are stored after the function symbol and remain canonical.
    let y = sym_expr(&mut arena, "y");
    let twarg = arena.fun_custom(RegionKind::Base, sym5, &[x, y]);
    assert_eq!(arena.children_of(twarg), &[x, y]);
    assert_eq!(arena.node(twarg).arity, 2);
}

#[test]
fn scratch_big_arena_is_reclaimed_on_reset() {
    let mut arena = Arena::new(8);
    let _x = sym_expr(&mut arena, "x");

    let p40 = 1i64 << 40;
    let a = arena.int(RegionKind::Scratch, p40);
    // 2^40 * 2^40 = 2^80, which no longer fits inline and goes to scratch_big.
    let b = arena.mul(RegionKind::Scratch, &[a, a]);
    let scratch_big_before = arena.scratch_big.len();
    assert!(scratch_big_before > 0, "scratch big value expected");
    assert_eq!(arena.base_big.len(), 0);
    let scratch_coeff = arena.coeff_of(b).unwrap();
    assert!(scratch_coeff.is_scratch_big());

    // Promotion copies the value into base_big and retags the coefficient.
    let promoted = arena.promote_to_base(b);
    assert_eq!(arena.scratch_big.len(), scratch_big_before);
    assert!(arena.base_big.len() > 0, "promotion must populate base_big");
    let base_coeff = arena.coeff_of(promoted).unwrap();
    assert!(base_coeff.is_big() && !base_coeff.is_scratch_big());
    assert!(arena.coeff_eq(base_coeff, scratch_coeff));

    // Mixing a base big coefficient into a scratch computation normalizes it
    // into scratch_big without touching the base value.
    let two = arena.int(RegionKind::Scratch, 2);
    let mixed = arena.mul(RegionKind::Scratch, &[promoted, two]);
    let mixed_coeff = arena.coeff_of(mixed).unwrap();
    assert!(mixed_coeff.is_scratch_big());
    assert!(!arena.coeff_eq(mixed_coeff, base_coeff));
    let base_len_before_reset = arena.base_big.len();

    arena.reset_scratch();
    assert_eq!(arena.scratch_node_count(), 0);
    assert_eq!(arena.scratch_big.len(), 0, "scratch_big must be reclaimed");
    assert_eq!(arena.base_big.len(), base_len_before_reset);
    // The promoted base coefficient is still readable after the reset.
    let base_coeff_after = arena.coeff_of(promoted).unwrap();
    assert!(!base_coeff_after.is_scratch_big());
    assert_eq!(
        arena
            .coeff_to_string(base_coeff_after)
            .parse::<u128>()
            .unwrap(),
        1u128 << 80
    );
}

#[test]
fn count_ops_matches_sympy_mul_add_absorption() {
    let mut arena = Arena::new(8);
    let x = sym_expr(&mut arena, "x");
    let y = sym_expr(&mut arena, "y");
    let one = arena.int(RegionKind::Base, 1);
    let two = arena.int(RegionKind::Base, 2);
    let neg_one = arena.int(RegionKind::Base, -1);
    let half = arena.rat(RegionKind::Base, 1, 2);
    let neg_half = arena.rat(RegionKind::Base, -1, 2);
    let two_thirds = arena.rat(RegionKind::Base, 2, 3);

    let check = |e: ExprId, expected: u32| {
        assert_eq!(
            arena.meta(e).n_ops as u32,
            expected,
            "NodeMeta::n_ops for {e:?}"
        );
        assert_eq!(arena.count_ops(e), expected, "Arena::count_ops for {e:?}");
    };

    // Positive integer coefficient: one MUL edge.
    check(arena.mul(RegionKind::Base, &[two, x]), 1);
    // x/2: DIV absorbs the MUL edge.
    check(arena.mul(RegionKind::Base, &[half, x]), 1);
    // -x: NEG absorbs the MUL edge.
    check(arena.mul(RegionKind::Base, &[neg_one, x]), 1);
    // -x/2: NEG + DIV.
    check(arena.mul(RegionKind::Base, &[neg_half, x]), 2);
    // (2/3)*x: DIV plus the numerator's integer MUL edge.
    check(arena.mul(RegionKind::Base, &[two_thirds, x]), 2);
    // x**2: one POW.
    check(arena.pow(RegionKind::Base, x, two), 1);
    // sin(x): one function application.
    check(arena.fun(RegionKind::Base, FunKind::Sin, &[x]), 1);
    // x + y: one ADD.
    check(arena.add(RegionKind::Base, &[x, y]), 1);
    // -x - y: ADD + NEG (all terms negative).
    let neg_x = arena.mul(RegionKind::Base, &[neg_one, x]);
    let neg_y = arena.mul(RegionKind::Base, &[neg_one, y]);
    let neg_sum = arena.add(RegionKind::Base, &[neg_x, neg_y]);
    check(neg_sum, 3);
    // Sanity: a non-negative mixed sum does not add the all-negative NEG.
    check(arena.add(RegionKind::Base, &[x, neg_y]), 1);
    let _ = one;
}

#[test]
fn symbol_attributes_are_immutable_after_registration() {
    let arena = Arena::new(8);
    let id = arena.symbol_with_attrs("x", SymbolAttributes::LINEAR);
    let hash = arena.symbols.hash64(id);
    // Re-registering with the same mask or with 0 is allowed.
    assert_eq!(arena.symbol_with_attrs("x", SymbolAttributes::LINEAR), id);
    assert_eq!(arena.symbol("x"), id);
    assert_eq!(arena.symbols.hash64(id), hash);
    arena.symbols.set_attrs(id, SymbolAttributes::LINEAR);
    assert_eq!(arena.symbols.hash64(id), hash);
}

#[test]
#[should_panic(expected = "attributes are immutable")]
fn conflicting_symbol_attributes_panic() {
    let arena = Arena::new(8);
    arena.symbol_with_attrs("x", SymbolAttributes::LINEAR);
    arena.symbol_with_attrs("x", SymbolAttributes::SYMMETRIC);
}

#[test]
fn chunked_vec_failed_reserve_does_not_poison_the_counter() {
    let vec: ChunkedVec<u32> = ChunkedVec::new();
    let cap = ChunkedVec::<u32>::CAPACITY;
    assert_eq!(vec.reserve(cap - 1), 0);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| vec.reserve(2)));
    assert!(failed.is_err());
    // The counter was not advanced past CAPACITY, so the last slot is usable.
    assert_eq!(vec.reserve(1), cap - 1);
}

#[test]
fn symbolic_nested_powers_remain_canonical() {
    let arena = Arena::new(4);
    let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
    let y = arena.intern_sym(RegionKind::Base, arena.symbol("y"));
    // `x^y` has a symbolic exponent, so `(x^y)^2` cannot be flattened and must
    // still pass the debug canonical checker.
    let inner = arena.pow(RegionKind::Base, x, y);
    let outer = arena.pow(RegionKind::Base, inner, arena.int(RegionKind::Base, 2));
    assert_eq!(arena.op(outer), Op::Pow);
    assert_eq!(arena.children_of(outer)[0], inner);
    assert!(arena.is_canonical(outer));

    // With a constant inner exponent the same shape folds to `x^6`.
    let constant_inner = arena.pow(RegionKind::Base, x, arena.int(RegionKind::Base, 3));
    let folded = arena.pow(
        RegionKind::Base,
        constant_inner,
        arena.int(RegionKind::Base, 2),
    );
    assert_eq!(arena.children_of(folded)[0], x);
    assert!(arena.is_canonical(folded));
}
