//! Batch C1: Dulmage–Mendelsohn block decomposition and the parametric
//! coupled-nonlinear solver.

use std::time::Instant;

use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_rules::{
    cancel, dm_decompose, expand, rat_normal, simplify, solve_system_parametric_guarded, subs,
    ParametricSolveError,
};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> (SymbolId, ExprId) {
    let s = arena.symbol(name);
    (s, arena.intern_sym(B, s))
}

fn add(arena: &Arena, terms: &[ExprId]) -> ExprId {
    arena.add(B, terms)
}

fn mul(arena: &Arena, terms: &[ExprId]) -> ExprId {
    arena.mul(B, terms)
}

fn neg(arena: &Arena, x: ExprId) -> ExprId {
    arena.neg(B, x)
}

fn sub(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    arena.sub(B, a, b)
}

fn powi(arena: &Arena, x: ExprId, e: i64) -> ExprId {
    arena.pow(B, x, arena.int(B, e))
}

fn has_fun(arena: &Arena, root: ExprId) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if matches!(arena.op(id), zym_core::Op::Fun | zym_core::Op::Ext) {
            return true;
        }
        stack.extend_from_slice(arena.children_of(id));
    }
    false
}

fn probably_zero(arena: &Arena, e: ExprId) -> bool {
    zym_rules::probably_zero(arena, e, &zym_rules::free_symbols(arena, e))
}

fn zero(arena: &Arena, e: ExprId) -> bool {
    if e == ExprId::ZERO {
        return true;
    }
    let simplified = simplify(arena, e);
    if rat_normal(arena, simplified) == ExprId::ZERO {
        return true;
    }
    if has_fun(arena, simplified) {
        return probably_zero(arena, simplified);
    }
    let Ok(expanded) =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| expand(arena, simplified)))
    else {
        return probably_zero(arena, simplified);
    };
    let Ok(cancelled) =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cancel(arena, expanded)))
    else {
        return probably_zero(arena, simplified);
    };
    rat_normal(arena, cancelled) == ExprId::ZERO
}

#[test]
fn dm_decomposes_a_ten_unknown_circuit_into_small_blocks() {
    let arena = Arena::new(2);
    let (vdd_sym, vdd) = sym(&arena, "Vdd");
    let (k_sym, k) = sym(&arena, "k");
    let (vth_sym, vth) = sym(&arena, "Vth");
    let (rs_sym, rs) = sym(&arena, "Rs");

    let mut vars: Vec<SymbolId> = Vec::new();
    let mut var_exprs: Vec<ExprId> = Vec::new();
    let mut eqs: Vec<ExprId> = Vec::new();
    let mut prev = vdd;
    // Four independent affine 2x2 blocks in series.
    for j in 0..4 {
        let (v_sym, v) = sym(&arena, &format!("v{j}"));
        let (i_sym, i) = sym(&arena, &format!("i{j}"));
        let (_r_sym, r) = sym(&arena, &format!("R{j}"));
        // v + i*R - prev = 0, v - i*R2 = 0
        eqs.push(add(&arena, &[v, mul(&arena, &[i, r]), neg(&arena, prev)]));
        eqs.push(sub(&arena, v, mul(&arena, &[i, r])));
        vars.push(v_sym);
        vars.push(i_sym);
        var_exprs.push(v);
        var_exprs.push(i);
        prev = v;
    }
    // A 2x2 MOSFET square-law block that closes the chain.
    let (v4_sym, v4) = sym(&arena, "v4");
    let (i4_sym, i4) = sym(&arena, "i4");
    eqs.push(add(
        &arena,
        &[
            i4,
            neg(
                &arena,
                mul(&arena, &[k, powi(&arena, sub(&arena, v4, vth), 2)]),
            ),
        ],
    ));
    eqs.push(add(
        &arena,
        &[prev, neg(&arena, v4), neg(&arena, mul(&arena, &[i4, rs]))],
    ));
    vars.push(i4_sym);
    vars.push(v4_sym);
    var_exprs.push(i4);
    var_exprs.push(v4);

    assert_eq!(vars.len(), 10);
    assert_eq!(eqs.len(), 10);

    let incidence: Vec<Vec<usize>> = eqs
        .iter()
        .map(|&e| {
            vars.iter()
                .enumerate()
                .filter(|(_, &s)| zym_rules::depends_on(&arena, e, s))
                .map(|(i, _)| i)
                .collect()
        })
        .collect();
    let dm = dm_decompose(&incidence, vars.len());
    assert!(dm.max_block() <= 2, "blocks = {:?}", dm.blocks);

    let start = Instant::now();
    let branches = solve_system_parametric_guarded(&arena, &eqs, &vars).expect("DM solve");
    let elapsed = start.elapsed();
    eprintln!(
        "DM: {} blocks (max {}x{}), 10-unknown solve in {:?}",
        dm.blocks.len(),
        dm.max_block(),
        dm.max_block(),
        elapsed
    );
    assert!(
        elapsed.as_millis() < 2_500,
        "10-unknown DM solve took {elapsed:?}"
    );
    eprintln!("10-unknown branches: {}", branches.len());
    assert!(!branches.is_empty(), "expected the MOSFET branches");
    assert!(
        branches.len() <= 2,
        "quadratic block yields at most 2 branches"
    );
    for branch in &branches {
        assert!(!branch.non_degeneracy.is_empty());
        let pairs: Vec<(SymbolId, ExprId)> = branch
            .assignments
            .iter()
            .filter_map(|&(var, value)| {
                if arena.op(var) == zym_core::Op::Sym {
                    Some((SymbolId(arena.node(var).payload), value))
                } else {
                    None
                }
            })
            .collect();
        for &eq in &eqs {
            let residual = subs(&arena, eq, &pairs);
            assert!(zero(&arena, residual), "branch residual is not zero");
        }
    }
    let _ = (vdd_sym, k_sym, vth_sym, rs_sym);
    let _ = var_exprs;
}

#[test]
fn mosfet_square_law_two_variable_block() {
    let arena = Arena::new(2);
    let (i_sym, i) = sym(&arena, "I");
    let (v_sym, v) = sym(&arena, "Vgs");
    let (k_sym, k) = sym(&arena, "k");
    let (vth_sym, vth) = sym(&arena, "Vth");
    let (rs_sym, rs) = sym(&arena, "Rs");
    let (vg_sym, vg) = sym(&arena, "Vg");
    let e1 = sub(
        &arena,
        i,
        mul(&arena, &[k, powi(&arena, sub(&arena, v, vth), 2)]),
    );
    let e2 = add(&arena, &[v, mul(&arena, &[i, rs]), neg(&arena, vg)]);
    let branches =
        solve_system_parametric_guarded(&arena, &[e1, e2], &[i_sym, v_sym]).expect("2-var solve");
    eprintln!("MOSFET branches: {}", branches.len());
    assert_eq!(branches.len(), 2, "two MOSFET operating points");
    for branch in &branches {
        assert!(!branch.non_degeneracy.is_empty());
        let pairs: Vec<(SymbolId, ExprId)> = branch
            .assignments
            .iter()
            .filter_map(|&(var, value)| {
                if arena.op(var) == zym_core::Op::Sym {
                    Some((SymbolId(arena.node(var).payload), value))
                } else {
                    None
                }
            })
            .collect();
        assert!(zero(&arena, subs(&arena, e1, &pairs)));
        assert!(zero(&arena, subs(&arena, e2, &pairs)));
    }
    let _ = (k_sym, vth_sym, rs_sym, vg_sym);
}

#[test]
fn circle_hyperbola_biquadratic_block() {
    let arena = Arena::new(2);
    let (x_sym, x) = sym(&arena, "x");
    let (y_sym, y) = sym(&arena, "y");
    let (r_sym, r) = sym(&arena, "r");
    let (p_sym, p) = sym(&arena, "p");
    let f = add(
        &arena,
        &[
            powi(&arena, x, 2),
            powi(&arena, y, 2),
            neg(&arena, powi(&arena, r, 2)),
        ],
    );
    let g = sub(&arena, mul(&arena, &[x, y]), p);
    let branches =
        solve_system_parametric_guarded(&arena, &[f, g], &[x_sym, y_sym]).expect("2-var solve");
    eprintln!("circle-hyperbola branches: {}", branches.len());
    assert!(
        branches.len() >= 2,
        "expected exact circle-hyperbola branches, got {}",
        branches.len()
    );
    for branch in &branches {
        let pairs: Vec<(SymbolId, ExprId)> = branch
            .assignments
            .iter()
            .filter_map(|&(var, value)| {
                if arena.op(var) == zym_core::Op::Sym {
                    Some((SymbolId(arena.node(var).payload), value))
                } else {
                    None
                }
            })
            .collect();
        assert!(
            zym_rules::probably_zero(
                &arena,
                subs(&arena, f, &pairs),
                &zym_rules::free_symbols(&arena, f)
            ),
            "circle closed-form root failed"
        );
        assert!(
            zym_rules::probably_zero(
                &arena,
                subs(&arena, g, &pairs),
                &zym_rules::free_symbols(&arena, g)
            ),
            "hyperbola closed-form root failed"
        );
    }
    let _ = (r_sym, p_sym);
}

#[test]
fn three_variable_sequential_resultant() {
    let arena = Arena::new(2);
    let (x_sym, x) = sym(&arena, "x");
    let (y_sym, y) = sym(&arena, "y");
    let (z_sym, z) = sym(&arena, "z");
    let (a_sym, a) = sym(&arena, "a");
    let e1 = add(&arena, &[x, mul(&arena, &[y, z]), neg(&arena, a)]);
    let e2 = sub(&arena, powi(&arena, y, 2), add(&arena, &[x, ExprId::ONE]));
    let e3 = sub(&arena, sub(&arena, z, y), ExprId::ONE);
    let branches = solve_system_parametric_guarded(&arena, &[e1, e2, e3], &[x_sym, y_sym, z_sym])
        .expect("3-var sequential resultant");
    eprintln!("3-var branches: {}", branches.len());
    assert_eq!(branches.len(), 2, "quadratic in y");
    for branch in &branches {
        let pairs: Vec<(SymbolId, ExprId)> = branch
            .assignments
            .iter()
            .filter_map(|&(var, value)| {
                if arena.op(var) == zym_core::Op::Sym {
                    Some((SymbolId(arena.node(var).payload), value))
                } else {
                    None
                }
            })
            .collect();
        for eq in [e1, e2, e3] {
            assert!(zero(&arena, subs(&arena, eq, &pairs)));
        }
    }
    let _ = a_sym;
}

#[test]
fn over_constrained_inconsistency_is_empty() {
    let arena = Arena::new(2);
    let (xs, x) = sym(&arena, "x");
    let (ys, y) = sym(&arena, "y");
    let e0 = sub(&arena, add(&arena, &[x, y]), ExprId::ONE);
    let e1 = sub(&arena, x, y);
    let e2 = sub(&arena, add(&arena, &[x, y]), arena.int(B, 2));
    let branches =
        solve_system_parametric_guarded(&arena, &[e0, e1, e2], &[xs, ys]).expect("over system");
    assert!(branches.is_empty());
}

#[test]
fn dense_four_variable_block_hits_the_capacity_guard_quickly() {
    let arena = Arena::new(2);
    let names = ["x", "y", "z", "w"];
    let mut vars = Vec::new();
    let mut exprs = Vec::new();
    for name in names {
        let (s, e) = sym(&arena, name);
        vars.push(s);
        exprs.push(e);
    }
    let (a_sym, a) = sym(&arena, "a");
    let mut eqs = Vec::new();
    for i in 0..4 {
        let mut terms = Vec::new();
        for j in 0..4 {
            terms.push(powi(&arena, exprs[j], 2));
            terms.push(mul(&arena, &[exprs[i], exprs[j]]));
        }
        terms.push(neg(&arena, a));
        eqs.push(add(&arena, &terms));
    }
    let start = Instant::now();
    let result = solve_system_parametric_guarded(&arena, &eqs, &vars);
    assert!(matches!(
        result,
        Err(ParametricSolveError::CapacityExceeded)
    ));
    assert!(start.elapsed().as_millis() < 1_000, "must fail fast");
    let _ = a_sym;
}
