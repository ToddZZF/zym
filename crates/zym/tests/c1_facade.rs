//! Batch C1 facade tests: guarded matrix solves, singular branching and the
//! DM-decomposed parametric solver.

use zym::prelude::*;
use zym::BranchOutcome;

fn zero_expr(ctx: &Context) -> Expr {
    ctx.zero()
}

fn assert_zero(e: &Expr) {
    assert_eq!(
        e.cancel().simplify(),
        e.context().zero(),
        "expected zero after rational cancellation"
    );
}

#[test]
fn matrix_solve_guarded_amplifier() {
    let ctx = Context::new();
    let gm = ctx.symbol("gm");
    let rl = ctx.symbol("R_L");
    let vin = ctx.symbol("Vin");
    let one = ctx.one();
    // [[1, gm*R_L], [1, 1]] x = [0, Vin]
    let a = Matrix::new(
        &ctx,
        vec![vec![one.clone(), &gm * &rl], vec![one.clone(), one.clone()]],
    )
    .unwrap();
    let b = Matrix::new(&ctx, vec![vec![ctx.zero()], vec![vin.clone()]]).unwrap();
    let guarded = a.solve_guarded(&b).unwrap().expect("generic solution");
    assert_eq!(guarded.solution.len(), 2);
    assert_eq!(guarded.non_degeneracy.len(), 1);
    let expected = &ctx.one() - &gm * &rl;
    let guard = &guarded.non_degeneracy[0];
    assert!(
        (guard + &expected).simplify() == ctx.zero()
            || (guard - &expected).simplify() == ctx.zero()
    );

    let branches = a.solve_branched(&b, zym::BranchConfig::default()).unwrap();
    assert!(branches.len() >= 2);
    assert!(matches!(branches[0].outcome, BranchOutcome::Unique(_)));
    assert!(branches[0].equal_zero.is_empty());
    assert!(branches
        .iter()
        .skip(1)
        .any(|b| matches!(b.outcome, BranchOutcome::Inconsistent)));
}

#[test]
fn matrix_solve_guarded_reports_singular_matrix() {
    let ctx = Context::new();
    let s = ctx.symbol("s");
    let a = Matrix::new(
        &ctx,
        vec![vec![s.clone(), s.clone()], vec![s.clone(), s.clone()]],
    )
    .unwrap();
    let b = Matrix::new(&ctx, vec![vec![ctx.one()], vec![ctx.zero()]]).unwrap();
    // The generic system is structurally singular for every s.
    let guarded = a.solve_guarded(&b).unwrap();
    assert!(guarded.is_none());
    let branches = a.solve_branched(&b, zym::BranchConfig::default()).unwrap();
    assert_eq!(branches.len(), 1);
    assert!(matches!(
        branches[0].outcome,
        BranchOutcome::Inconsistent | BranchOutcome::Underdetermined { .. }
    ));
}

#[test]
fn context_solve_parametric_guarded_mosfet() {
    let ctx = Context::new();
    let i = ctx.symbol("I");
    let v = ctx.symbol("Vgs");
    let k = ctx.symbol("k");
    let vth = ctx.symbol("Vth");
    let rs = ctx.symbol("Rs");
    let vg = ctx.symbol("Vg");
    let e1 = &i - &k * (&v - &vth).powi(2);
    let e2 = &v + &i * &rs - &vg;
    let branches = ctx
        .solve_parametric_guarded(&[e1.clone(), e2.clone()], &[i.clone(), v.clone()])
        .unwrap();
    assert_eq!(branches.len(), 2);
    for branch in &branches {
        assert_eq!(branch.assignments.len(), 2);
        assert!(!branch.non_degeneracy.is_empty());
        for (var, _value) in &branch.assignments {
            assert!(var == &i || var == &v);
        }
        let _ = (&e1, &e2, zero_expr(&ctx));
    }
}

#[test]
fn context_solve_parametric_guarded_inconsistent() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let y = ctx.symbol("y");
    let one = ctx.one();
    let two = ctx.int(2);
    let e0 = &x + &y - &one;
    let e1 = &x - &y;
    let e2 = &x + &y - &two;
    let branches = ctx
        .solve_parametric_guarded(&[e0, e1, e2], &[x, y])
        .unwrap();
    assert!(branches.is_empty());
}

#[test]
fn guarded_api_is_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<zym::GuardedSolution>();
    assert_send_sync::<zym::SolveBranch>();
    assert_send_sync::<zym::ParametricBranch>();
}

#[test]
fn parameter_free_three_variable_core_falls_back_to_f4() {
    // One irreducible 3x3 cycle of degree 4 in every variable: the DM router
    // declines it, so the facade wires the F4/FGLM engine (which `zym-rules`
    // must never depend on).
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let y = ctx.symbol("y");
    let z = ctx.symbol("z");
    let e0 = x.powi(4) + &y;
    let e1 = y.powi(4) + &z;
    let e2 = z.powi(4) + &x;
    let branches = ctx
        .solve_parametric_guarded(&[e0, e1, e2], &[x.clone(), y.clone(), z.clone()])
        .expect("F4 fallback");
    assert!(!branches.is_empty());
    for branch in &branches {
        assert_eq!(branch.assignments.len(), 3);
    }
}

#[test]
fn guard_conditions_substitute_to_zero() {
    let ctx = Context::new();
    let a = ctx.symbol("a");
    let b = ctx.symbol("b");
    let m = Matrix::new(
        &ctx,
        vec![vec![a.clone(), ctx.one()], vec![ctx.one(), b.clone()]],
    )
    .unwrap();
    let rhs = Matrix::new(&ctx, vec![vec![ctx.one()], vec![ctx.zero()]]).unwrap();
    let g = m.solve_guarded(&rhs).unwrap().unwrap();
    let (x, y) = (&g.solution[0], &g.solution[1]);
    for (row, expected) in [(0usize, ctx.one()), (1usize, ctx.zero())] {
        let lhs = &m.get(row, 0) * x + &m.get(row, 1) * y;
        assert_zero(&(lhs - expected));
    }
}
