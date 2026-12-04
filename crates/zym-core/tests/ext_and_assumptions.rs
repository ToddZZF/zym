//! `Op::Ext`, constants, exact complex/float leaves,
//! relations, sets and the conservative assumption engine.

use std::mem::size_of;

use zym_core::{
    Arena, Assumptions, Coeff8, ConstId, ExprId, ExtKind, ExtNode, FunKind, Node8, NodeMeta, Op,
    Predicate, RegionKind, RelOp, ScratchScope, SetOp, Tri,
};

// ----------------------------------------------------------------------
// Layout red lines
// ----------------------------------------------------------------------

const _: () = assert!(size_of::<Node8>() == 8);
const _: () = assert!(size_of::<ExprId>() == 4);
const _: () = assert!(size_of::<Coeff8>() == 8);
const _: () = assert!(size_of::<NodeMeta>() == 16);
const _: () = assert!(size_of::<ExtNode>() == 16);

#[test]
fn op_encoding_maps_every_extension_byte() {
    for v in 0u8..=7 {
        assert_ne!(Op::from_u8(v), Op::Ext);
    }
    assert_eq!(Op::from_u8(8), Op::Ext);
    assert_eq!(Op::from_u8(42), Op::Ext);
    assert_eq!(Op::from_u8(255), Op::Ext);
    assert_eq!(Op::Ext as u8, 8);
}

// ----------------------------------------------------------------------
// Constants, complex and floats
// ----------------------------------------------------------------------

#[test]
fn constants_are_interned_once_with_fixed_ids() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    for c in ConstId::ALL {
        let id = arena.const_in_region(b, c);
        assert_eq!(id, arena.const_in_region(b, c));
        let ext = arena.ext_of(id).expect("extension record");
        assert_eq!(ext.kind, ExtKind::Const);
        assert_eq!(ConstId::from_u16(ext.sub), Some(c));
        assert_eq!(arena.const_id(id), Some(c));
    }
    assert_eq!(arena.pi(), arena.const_in_region(b, ConstId::Pi));
    assert_eq!(arena.euler_e(), arena.const_in_region(b, ConstId::E));
    assert_eq!(arena.imag_i(), arena.const_in_region(b, ConstId::I));
    assert_eq!(
        arena.infinity(),
        arena.const_in_region(b, ConstId::Infinity)
    );
    assert_eq!(
        arena.neg_infinity(),
        arena.const_in_region(b, ConstId::NegInfinity)
    );
    assert_eq!(arena.nan(), arena.const_in_region(b, ConstId::NaN));
    assert_eq!(
        arena.euler_gamma(),
        arena.const_in_region(b, ConstId::EulerGamma)
    );
    assert_eq!(arena.catalan(), arena.const_in_region(b, ConstId::Catalan));
    assert_eq!(
        arena.golden_ratio(),
        arena.const_in_region(b, ConstId::GoldenRatio)
    );
}

#[test]
fn imaginary_unit_folds_exactly() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    let i = arena.imag_i();
    assert_eq!(arena.pow(b, i, arena.int(b, 0)), ExprId::ONE);
    assert_eq!(arena.pow(b, i, arena.int(b, 1)), i);
    assert_eq!(arena.pow(b, i, arena.int(b, 2)), arena.int(b, -1));
    assert_eq!(arena.pow(b, i, arena.int(b, 3)), arena.neg(b, i));
    assert_eq!(arena.pow(b, i, arena.int(b, 4)), ExprId::ONE);
    assert_eq!(arena.pow(b, i, arena.int(b, -1)), arena.neg(b, i));
    assert_eq!(arena.pow(b, i, arena.int(b, -2)), arena.int(b, -1));
    assert_eq!(arena.pow(b, i, arena.int(b, -3)), i);
    assert_eq!(arena.pow(b, i, arena.int(b, -4)), ExprId::ONE);
    // The canonical Mul merges I*I through the power path.
    assert_eq!(arena.mul(b, &[i, i]), arena.int(b, -1));
    assert_eq!(arena.mul(b, &[i, i, i]), arena.neg(b, i));
}

#[test]
fn exact_complex_constructor_agrees_with_literals() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    let i = arena.imag_i();
    let literal = arena.add(b, &[arena.int(b, 1), arena.mul(b, &[arena.int(b, 2), i])]);
    let constructed = arena.complex(
        b,
        Coeff8::from_small_int_const(1),
        Coeff8::from_small_int_const(2),
    );
    assert_eq!(literal, constructed);
    assert_eq!(
        arena.complex(
            b,
            Coeff8::from_small_int_const(7),
            Coeff8::from_small_int_const(0)
        ),
        arena.int(b, 7)
    );
    assert_eq!(
        arena.complex_from_parts(b, arena.int(b, 0), arena.int(b, 1)),
        i
    );
}

#[test]
fn non_finite_constants_also_fold_numerically() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    assert_eq!(
        arena.add(b, &[arena.infinity(), arena.int(b, 1)]),
        arena.infinity()
    );
    assert_eq!(arena.mul(b, &[ExprId::ZERO, arena.infinity()]), arena.nan());
}

#[test]
fn float_leaves_are_canonical_and_fold() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    assert_eq!(arena.float(b, -0.0), arena.float(b, 0.0));
    assert_eq!(arena.float(b, f64::NAN), arena.nan());
    assert_eq!(arena.float(b, f64::INFINITY), arena.infinity());
    assert_eq!(arena.float(b, f64::NEG_INFINITY), arena.neg_infinity());

    let leaf = arena.float(b, 1.5);
    let ext = arena.ext_of(leaf).expect("float ext");
    assert_eq!(ext.kind, ExtKind::Float);
    assert_eq!(arena.float_value(leaf), Some(1.5));
    assert_eq!(arena.node(leaf).flags & zym_core::NodeFlags::EXACT, 0);

    assert_eq!(arena.add(b, &[leaf, arena.int(b, 2)]), arena.float(b, 3.5));
    assert_eq!(
        arena.mul(b, &[arena.float(b, 2.0), arena.rat(b, 1, 2)]),
        arena.float(b, 1.0)
    );
    assert_eq!(
        arena.add(b, &[arena.float(b, 1.0), arena.float(b, 2.0)]),
        arena.float(b, 3.0)
    );
    assert_eq!(
        arena.add(b, &[arena.infinity(), arena.int(b, 1)]),
        arena.infinity()
    );
    assert_eq!(arena.add(b, &[arena.nan(), arena.int(b, 1)]), arena.nan());
    assert_eq!(
        arena.mul(b, &[ExprId::ZERO, arena.infinity()]),
        arena.nan(),
        "0 * oo is indeterminate, not zero"
    );

    // Exactness is preserved when no Float participates.
    assert_eq!(
        arena.add(b, &[arena.rat(b, 1, 3), arena.rat(b, 2, 3)]),
        ExprId::ONE
    );
}

// ----------------------------------------------------------------------
// Hashing and canonical ordering
// ----------------------------------------------------------------------

fn build_hash_fixture(arena: &Arena, reverse: bool) -> Vec<ExprId> {
    let b = RegionKind::Base;
    let mut ids = Vec::new();
    if reverse {
        // Interleave unrelated nodes first so symbol/node ids differ.
        let _ = arena.symbol("unrelated");
        ids.push(arena.float(b, 1.25));
    }
    let pi = arena.pi();
    let complex = arena.complex(
        b,
        Coeff8::from_small_int_const(1),
        Coeff8::from_small_int_const(2),
    );
    let rel = arena.relation(b, RelOp::Lt, complex, pi);
    let lo = arena.int(b, -2);
    let hi = arena.int(b, 2);
    let iv = arena.interval(b, lo, hi, true, true);
    let one = arena.int(b, 1);
    let two = arena.int(b, 2);
    let ext_complex = arena.intern_ext(b, ExtNode::new(ExtKind::Complex, 0, 0, 0), &[one, two]);
    if !reverse {
        ids.push(arena.float(b, 1.25));
    }
    ids.push(pi);
    ids.push(complex);
    ids.push(rel);
    ids.push(iv);
    ids.push(ext_complex);
    ids
}

#[test]
fn extension_hashes_are_independent_of_interning_order() {
    let arena1 = Arena::new(4);
    let arena2 = Arena::new(4);
    let a = build_hash_fixture(&arena1, false);
    let b = build_hash_fixture(&arena2, true);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b.iter()) {
        assert_eq!(
            arena1.meta(*x).hash64,
            arena2.meta(*y).hash64,
            "hash mismatch for {:?}",
            arena1.op(*x)
        );
        assert_eq!(arena1.op(*x), arena2.op(*y));
        if arena1.op(*x) == Op::Ext {
            let ex = arena1.ext_of(*x).unwrap();
            let ey = arena2.ext_of(*y).unwrap();
            assert_eq!(ex.kind, ey.kind);
            assert_eq!(ex.sub, ey.sub);
            assert_eq!(ex.aux_lo, ey.aux_lo);
            assert_eq!(ex.aux_hi, ey.aux_hi);
            assert_eq!(
                arena1.meta(*x).hash64,
                arena1.compute_ext_hash64(arena1.node(*x).flags, &ex, arena1.children_of(*x))
            );
            assert_eq!(
                arena1.meta(*x).hash64,
                arena1.compute_hash64(
                    Op::Ext,
                    arena1.node(*x).flags,
                    ex.content_key(),
                    arena1.children_of(*x)
                )
            );
        }
    }
}

// ----------------------------------------------------------------------
// Relations and sets
// ----------------------------------------------------------------------

#[test]
fn relation_and_set_constructors() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    let x = arena.intern_sym(b, arena.symbol("x"));
    let rel = arena.relation(b, RelOp::Ge, x, arena.int(b, 1));
    assert_eq!(arena.ext_of(rel).unwrap().kind, ExtKind::Relation);
    assert_eq!(arena.ext_of(rel).unwrap().sub, RelOp::Ge as u16);
    assert_eq!(arena.children_of(rel), &[x, arena.int(b, 1)]);

    let iv = arena.interval(b, arena.int(b, -2), arena.int(b, 2), true, false);
    let ext = arena.ext_of(iv).unwrap();
    assert_eq!(ext.kind, ExtKind::Set);
    assert_eq!(ext.sub, SetOp::Interval as u16);
    assert_eq!(
        ext.aux_lo & SetOp::INTERVAL_LEFT_OPEN,
        SetOp::INTERVAL_LEFT_OPEN
    );
    assert_eq!(ext.aux_lo & SetOp::INTERVAL_RIGHT_OPEN, 0);

    let fs1 = arena.finite_set(b, &[arena.int(b, 2), arena.int(b, 1)]);
    let fs2 = arena.finite_set(b, &[arena.int(b, 1), arena.int(b, 2)]);
    assert_eq!(fs1, fs2, "finite sets are content-sorted");

    let empty = arena.empty_set();
    let univ = arena.universal_set();
    assert_eq!(arena.ext_of(empty).unwrap().sub, SetOp::Empty as u16);
    assert_eq!(arena.ext_of(univ).unwrap().sub, SetOp::Universal as u16);
    assert_eq!(arena.set_union(b, &[iv, empty]), iv);
    assert_eq!(arena.set_union(b, &[arena.set_union(b, &[iv]), iv]), iv);
    assert_eq!(arena.set_intersection(b, &[]), univ);
    assert_eq!(arena.set_intersection(b, &[iv, iv]), iv);
}

// ----------------------------------------------------------------------
// Assumptions
// ----------------------------------------------------------------------

#[test]
fn assumption_closure_and_conflicts() {
    let pos = Assumptions::POSITIVE.closed().unwrap();
    for p in [
        Assumptions::NONNEGATIVE,
        Assumptions::NONZERO,
        Assumptions::REAL,
        Assumptions::COMPLEX,
        Assumptions::FINITE,
    ] {
        assert!(pos.contains(p), "POSITIVE must imply {p:?}");
    }
    let int = Assumptions::INTEGER.closed().unwrap();
    for p in [
        Assumptions::RATIONAL,
        Assumptions::REAL,
        Assumptions::COMPLEX,
        Assumptions::FINITE,
    ] {
        assert!(int.contains(p));
    }
    let even = Assumptions::EVEN.closed().unwrap();
    assert!(even.contains(Assumptions::INTEGER));
    assert!(even.contains(Assumptions::REAL));

    assert!((Assumptions::POSITIVE | Assumptions::NEGATIVE)
        .closed()
        .is_err());
    assert!((Assumptions::EVEN | Assumptions::ODD).closed().is_err());
    assert!((Assumptions::POSITIVE | Assumptions::NONPOSITIVE)
        .closed()
        .is_err());
    assert!(
        (Assumptions::NONZERO | Assumptions::NONNEGATIVE | Assumptions::NONPOSITIVE)
            .closed()
            .is_err()
    );
}

#[test]
#[should_panic(expected = "contradictory")]
fn contradictory_symbol_assumptions_panic() {
    let arena = Arena::new(4);
    arena.symbol_with_assumptions("bad", Assumptions::POSITIVE | Assumptions::NEGATIVE);
}

#[test]
fn symbol_assumptions_drive_ask() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    let x = arena.symbol_with_assumptions("x", Assumptions::POSITIVE);
    let xs = arena.intern_sym(b, x);
    assert_eq!(
        arena.symbol_assumptions(x),
        Assumptions::POSITIVE.closed().unwrap()
    );
    assert_eq!(arena.ask(xs, Predicate::Positive), Tri::True);
    assert_eq!(arena.ask(xs, Predicate::Real), Tri::True);
    assert_eq!(arena.ask(xs, Predicate::NonZero), Tri::True);
    // SymPy: `Symbol("x", positive=True).is_negative is False`.
    assert_eq!(arena.ask(xs, Predicate::Negative), Tri::False);

    let plain = arena.intern_sym(b, arena.symbol("y"));
    assert_eq!(arena.ask(plain, Predicate::Positive), Tri::Unknown);
    assert_eq!(arena.ask(plain, Predicate::Real), Tri::Unknown);
    assert!(!arena.ask(plain, Predicate::Positive).is_true());
}

#[test]
fn ask_propagates_structurally() {
    let arena = Arena::new(8);
    let b = RegionKind::Base;
    let x = arena.intern_sym(b, arena.symbol_with_assumptions("x", Assumptions::POSITIVE));
    let y = arena.intern_sym(b, arena.symbol_with_assumptions("y", Assumptions::POSITIVE));
    let n = arena.intern_sym(b, arena.symbol_with_assumptions("n", Assumptions::INTEGER));
    let r = arena.intern_sym(b, arena.symbol_with_assumptions("r", Assumptions::REAL));

    // Add
    let sum = arena.add(b, &[x, y]);
    assert_eq!(arena.ask(sum, Predicate::Positive), Tri::True);
    assert_eq!(
        arena.ask(arena.add(b, &[n, n]), Predicate::Integer),
        Tri::True
    );
    assert_eq!(arena.ask(arena.add(b, &[x, r]), Predicate::Real), Tri::True);

    // Mul sign product and nonzero propagation.
    let ny = arena.intern_sym(
        b,
        arena.symbol_with_assumptions("ny", Assumptions::NEGATIVE),
    );
    assert_eq!(
        arena.ask(arena.mul(b, &[x, y]), Predicate::Positive),
        Tri::True
    );
    assert_eq!(
        arena.ask(arena.mul(b, &[x, ny]), Predicate::Negative),
        Tri::True
    );
    assert_eq!(
        arena.ask(arena.mul(b, &[ny, ny]), Predicate::Positive),
        Tri::True
    );
    assert_eq!(
        arena.ask(arena.mul(b, &[x, y]), Predicate::NonZero),
        Tri::True
    );
    // `n` is only known to be an integer, not nonzero, so the product with it
    // must stay Unknown for NONZERO.
    assert_eq!(
        arena.ask(arena.mul(b, &[x, y, n]), Predicate::NonZero),
        Tri::Unknown
    );

    // Pow: x^2 for a real x is nonnegative; a positive base to a real power is
    // positive.
    let real_sq = arena.pow(b, r, arena.int(b, 2));
    assert_eq!(arena.ask(real_sq, Predicate::NonNegative), Tri::True);
    assert_eq!(arena.ask(real_sq, Predicate::Real), Tri::True);
    let pos_pow = arena.pow(b, x, r);
    assert_eq!(arena.ask(pos_pow, Predicate::Positive), Tri::True);

    // Fun
    let exp_r = arena.intern_fun(b, FunKind::Exp, &[r]);
    assert_eq!(arena.ask(exp_r, Predicate::Positive), Tri::True);
    assert_eq!(arena.ask(exp_r, Predicate::Finite), Tri::True);
    let abs_x = arena.intern_fun(b, FunKind::Abs, &[x]);
    assert_eq!(arena.ask(abs_x, Predicate::NonNegative), Tri::True);
    assert_eq!(arena.ask(abs_x, Predicate::Positive), Tri::True);
    let sqrt_x = arena.intern_fun(b, FunKind::Sqrt, &[x]);
    assert_eq!(arena.ask(sqrt_x, Predicate::NonNegative), Tri::True);
    let sin_r = arena.intern_fun(b, FunKind::Sin, &[r]);
    assert_eq!(arena.ask(sin_r, Predicate::Real), Tri::True);
    assert_eq!(arena.ask(sin_r, Predicate::Finite), Tri::True);

    // Numeric leaves
    let five = arena.int(b, 5);
    assert_eq!(arena.ask(five, Predicate::Odd), Tri::True);
    assert_eq!(arena.ask(five, Predicate::Even), Tri::False);
    let half = arena.rat(b, 1, 2);
    assert_eq!(arena.ask(half, Predicate::Rational), Tri::True);
    assert_eq!(arena.ask(half, Predicate::Integer), Tri::False);
    let minus_half = arena.rat(b, -1, 2);
    assert_eq!(arena.ask(minus_half, Predicate::Negative), Tri::True);

    // Constants
    let pi = arena.pi();
    assert_eq!(arena.ask(pi, Predicate::Positive), Tri::True);
    assert_eq!(arena.ask(pi, Predicate::Real), Tri::True);
    assert_eq!(arena.ask(arena.imag_i(), Predicate::Real), Tri::False);
    assert_eq!(arena.ask(arena.imag_i(), Predicate::Complex), Tri::True);
    assert_eq!(arena.ask(arena.imag_i(), Predicate::Finite), Tri::True);
    assert_eq!(arena.ask(arena.infinity(), Predicate::Finite), Tri::False);
    assert_eq!(arena.ask(arena.infinity(), Predicate::Positive), Tri::True);
    assert_eq!(arena.ask(arena.nan(), Predicate::Finite), Tri::False);
}

#[test]
fn float_leaf_facts() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    let f = arena.float(b, 2.5);
    assert_eq!(arena.ask(f, Predicate::Real), Tri::True);
    assert_eq!(arena.ask(f, Predicate::Positive), Tri::True);
    assert_eq!(arena.ask(f, Predicate::Finite), Tri::True);
    // SymPy: `Float(2.5).is_integer is False`.
    assert_eq!(arena.ask(f, Predicate::Integer), Tri::False);
    let z = arena.float(b, 0.0);
    assert_eq!(arena.ask(z, Predicate::NonZero), Tri::False);
}

#[test]
fn traversal_visits_extension_children_in_order() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    let one = arena.int(b, 1);
    let two = arena.int(b, 2);
    let rel = arena.relation(b, RelOp::Le, one, two);

    let pre: Vec<ExprId> = arena
        .pre_order(rel)
        .map(|r| r.expect("pre-order").0)
        .collect();
    assert_eq!(pre.first(), Some(&rel));
    assert!(pre.contains(&one) && pre.contains(&two));

    let post: Vec<ExprId> = arena
        .post_order(rel)
        .map(|r| r.expect("post-order").0)
        .collect();
    assert_eq!(post.last(), Some(&rel));
    assert!(post.contains(&one) && post.contains(&two));

    // Explicit ExtKind::Complex nodes are ordinary composite nodes for every
    // traversal.
    let cx = arena.intern_ext(b, ExtNode::new(ExtKind::Complex, 0, 0, 0), &[one, two]);
    let pre: Vec<ExprId> = arena
        .pre_order(cx)
        .map(|r| r.expect("pre-order").0)
        .collect();
    assert_eq!(pre, vec![cx, one, two]);
    assert_eq!(arena.children_of(cx), &[one, two]);
    assert_eq!(arena.ext_of(cx).unwrap().kind, ExtKind::Complex);
}

// ----------------------------------------------------------------------
// Scratch-region reclamation
// ----------------------------------------------------------------------

#[test]
fn ext_scratch_entries_are_reclaimed() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    let x = arena.intern_sym(b, arena.symbol("x"));
    {
        let _scope = ScratchScope::enter(&arena);
        for i in 0..1000i64 {
            let s = RegionKind::Scratch;
            let re = arena.int(s, i);
            let im = arena.int(s, i + 1);
            let c = arena.complex(s, arena.coeff_of(re).unwrap(), arena.coeff_of(im).unwrap());
            let lo = arena.int(s, -i - 1);
            let hi = arena.int(s, i + 1);
            let iv = arena.interval(s, lo, hi, true, false);
            let rel = arena.relation(s, RelOp::Lt, c, iv);
            let _ = arena.ask(rel, Predicate::Real);
            let promoted = arena.promote_to_base(rel);
            assert!(promoted.is_base());
            assert_eq!(
                arena.meta(promoted).hash64,
                arena.meta(rel).hash64,
                "promotion must preserve content identity"
            );
            let _ = x;
        }
        assert!(arena.scratch_ext_count() > 0);
    }
    assert_eq!(arena.scratch_ext_count(), 0);
    assert_eq!(arena.scratch_node_count(), 0);
    assert_eq!(arena.scratch_children_count(), 0);
    // Promotion populated the base side table.
    assert!(arena.base_ext_count() > 0);
}

#[test]
fn promoted_ext_nodes_stay_structurally_valid() {
    let arena = Arena::new(4);
    let b = RegionKind::Base;
    let one = arena.int(b, 1);
    let two = arena.int(b, 2);
    let promoted = {
        let _scope = ScratchScope::enter(&arena);
        let s = RegionKind::Scratch;
        let rel = arena.relation(
            s,
            RelOp::Le,
            arena.complex(
                s,
                arena.coeff_of(one).unwrap(),
                arena.coeff_of(two).unwrap(),
            ),
            arena.const_in_region(s, ConstId::Pi),
        );
        let base = arena.promote_to_base(rel);
        assert_eq!(arena.op(base), Op::Ext);
        assert_eq!(arena.ext_of(base).unwrap().kind, ExtKind::Relation);
        assert_eq!(arena.children_of(base).len(), 2);
        base
    };
    assert!(promoted.is_base());
    assert_eq!(arena.ext_of(promoted).unwrap().sub, RelOp::Le as u16);
}
