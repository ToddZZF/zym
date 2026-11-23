//! `MPoly::from_dag` entry-point tests: the dense post-order memo, shared
//! subexpressions, the monomial-power fast path and the error paths.
//!
//! The reference here is a deliberately slow conversion that recurses into
//! the DAG without memoising, so every shared subexpression is expanded again
//! and every power goes through generic multiplication. It is only usable on
//! the tiny DAGs below, which is exactly the point.

use zym_core::{Arena, BigArena, Coeff8, ExprId, FunKind, NodeFlags, Op, RegionKind};
use zym_poly::ctx::{MPolyCtx, Ordering};
use zym_poly::mpoly::{add_polys, MPoly, PolyError};
use zym_poly::mul::mul;

const BASE: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    let s = arena.symbol(name);
    arena.intern_sym(BASE, s)
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(BASE, v)
}

fn pow(arena: &Arena, base: ExprId, e: i64) -> ExprId {
    let e = int(arena, e);
    arena.pow(BASE, base, e)
}

fn add(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.add(BASE, xs)
}

fn mul_expr(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.mul(BASE, xs)
}

/// Recursive, non-memoising reference conversion. Powers expand by repeated
/// multiplication, so this only terminates quickly on small exponents.
fn slow_from_dag(
    arena: &Arena,
    root: ExprId,
    gens: &[ExprId],
    ord: Ordering,
) -> Result<MPoly, PolyError> {
    fn eval(
        arena: &Arena,
        id: ExprId,
        gens: &[ExprId],
        ctx: &MPolyCtx,
    ) -> Result<MPoly, PolyError> {
        match arena.op(id) {
            Op::Zero => Ok(MPoly::zero(ctx)),
            Op::Int | Op::Rat => Ok(MPoly::constant(ctx, arena.coeff_of(id).unwrap())),
            Op::Sym => {
                let gi = gens
                    .iter()
                    .position(|&g| g == id)
                    .ok_or(PolyError::SymbolNotAGenerator)?;
                let mut vars = vec![0u64; gens.len()];
                vars[gi] = 1;
                Ok(MPoly::term_from_vars(ctx, &vars, Coeff8::ONE))
            }
            Op::Add => {
                let mut acc = MPoly::zero(ctx);
                for &c in arena.children_of(id) {
                    acc = add_polys(&acc, &eval(arena, c, gens, ctx)?, arena);
                }
                Ok(acc)
            }
            Op::Mul => {
                let mut acc = MPoly::one(ctx);
                for &c in arena.children_of(id) {
                    acc = mul(&acc, &eval(arena, c, gens, ctx)?, arena);
                }
                Ok(acc)
            }
            Op::Pow => {
                let ch = arena.children_of(id);
                let exp_coeff = arena.coeff_of(ch[1]).ok_or(PolyError::NonPolynomial)?;
                let e = exp_coeff
                    .to_i64(&arena.base_big)
                    .ok_or(PolyError::NonPolynomial)?;
                if e < 0 {
                    return Err(PolyError::NegativeExponent);
                }
                let base = eval(arena, ch[0], gens, ctx)?;
                let mut acc = MPoly::one(ctx);
                for _ in 0..e {
                    acc = mul(&acc, &base, arena);
                }
                Ok(acc)
            }
            Op::Fun | Op::Ext => Err(PolyError::NonPolynomial),
        }
    }
    let ctx = MPolyCtx::new(gens.len(), ord);
    let mut out = eval(arena, root, gens, &ctx)?;
    out.normalize(arena);
    Ok(out)
}

/// Term-stream comparison that is insensitive to the coefficient's internal
/// representation.
fn assert_same_poly(a: &MPoly, b: &MPoly, big: &BigArena, what: &str) {
    assert_eq!(a.bits, b.bits, "{what}: packing width");
    assert_eq!(a.len(), b.len(), "{what}: term count");
    assert_eq!(a.exps, b.exps, "{what}: exponent stream");
    for (i, (x, y)) in a.coeffs.iter().zip(b.coeffs.iter()).enumerate() {
        assert!(x.content_eq(*y, big), "{what}: coefficient {i} differs");
    }
}

#[test]
fn from_dag_matches_slow_expansion_with_sharing() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let z = sym(&arena, "z");
    let gens = [x, y, z];

    // g and p are each reachable along several paths; the conversion must
    // memoise them exactly once, the reference expands them again per visit.
    let g = add(
        &arena,
        &[
            pow(&arena, x, 3),
            pow(&arena, y, 3),
            pow(&arena, z, 3),
            int(&arena, 1),
        ],
    );
    let p = add(
        &arena,
        &[
            mul_expr(&arena, &[pow(&arena, x, 2), y]),
            pow(&arena, z, 2),
            int(&arena, 3),
        ],
    );
    let q = add(
        &arena,
        &[
            mul_expr(&arena, &[x, pow(&arena, y, 2)]),
            pow(&arena, z, 3),
            int(&arena, 5),
        ],
    );
    let root = add(
        &arena,
        &[
            mul_expr(&arena, &[p, g]),
            mul_expr(&arena, &[q, g]),
            pow(&arena, p, 2),
            pow(&arena, g, 2),
        ],
    );

    for ord in [Ordering::Lex, Ordering::DegRevLex] {
        let fast = MPoly::from_dag(&arena, root, &gens, ord).expect("polynomial DAG");
        let slow = slow_from_dag(&arena, root, &gens, ord).expect("polynomial DAG");
        assert_same_poly(&fast, &slow, &arena.base_big, &format!("{ord:?}"));
    }

    // A hand-computed spot check: (x^3 + 1)^2 = x^6 + 2x^3 + 1.
    let gx = add(&arena, &[pow(&arena, x, 3), int(&arena, 1)]);
    let g2 = pow(&arena, gx, 2);
    let p_g2 = MPoly::from_dag(&arena, g2, &[x], Ordering::Lex).unwrap();
    let ctx = MPolyCtx::new(1, Ordering::Lex);
    let mut expect = MPoly::new(ctx.clone());
    expect.push_term(&ctx.pack(&[6]), Coeff8::from_small_int_const(1));
    expect.push_term(&ctx.pack(&[3]), Coeff8::from_small_int_const(2));
    expect.push_term(&ctx.pack(&[0]), Coeff8::from_small_int_const(1));
    expect.normalize(&arena);
    assert_same_poly(&p_g2, &expect, &arena.base_big, "hand-computed g^2");
}

#[test]
fn from_dag_repeated_and_nested_powers() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let z = sym(&arena, "z");
    let gens = [x, y, z];

    let xy = mul_expr(&arena, &[x, y]);
    // (x^2)^3 is normally folded by the canonical constructor; build the
    // nested power directly so the conversion has to handle it.
    let x2 = pow(&arena, x, 2);
    let nested = arena.intern_node(BASE, Op::Pow, NodeFlags::EXACT, &[x2, int(&arena, 3)]);
    let expr = add(
        &arena,
        &[
            pow(&arena, x, 7),
            pow(&arena, y, 5),
            pow(&arena, z, 4),
            nested,
            pow(&arena, xy, 3),
        ],
    );

    let fast = MPoly::from_dag(&arena, expr, &gens, Ordering::Lex).unwrap();
    let slow = slow_from_dag(&arena, expr, &gens, Ordering::Lex).unwrap();
    assert_same_poly(&fast, &slow, &arena.base_big, "repeated powers");

    // x^7 + y^5 + z^4 + x^6 + x^3 y^3
    let ctx = MPolyCtx::new(3, Ordering::Lex);
    let mut expect = MPoly::new(ctx.clone());
    for (exp, c) in [
        ([7u64, 0, 0], 1i64),
        ([0, 5, 0], 1),
        ([0, 0, 4], 1),
        ([6, 0, 0], 1),
        ([3, 3, 0], 1),
    ] {
        expect.push_term(&ctx.pack(&exp), Coeff8::from_small_int_const(c));
    }
    expect.normalize(&arena);
    assert_same_poly(&fast, &expect, &arena.base_big, "hand-computed powers");

    // x^7 * x^5 = x^12 via the shared subexpression path.
    let prod = mul_expr(&arena, &[pow(&arena, x, 7), pow(&arena, x, 5)]);
    let p = MPoly::from_dag(&arena, prod, &gens, Ordering::Lex).unwrap();
    assert_eq!(p.len(), 1);
    let mut vars = [0u64; 3];
    p.ctx.unpack(p.exps_of(0), &mut vars);
    assert_eq!(vars, [12, 0, 0]);
}

#[test]
fn from_dag_rejects_opaque_functions_and_bad_generators() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");

    let f = arena.fun(BASE, FunKind::Sin, &[x]);
    let root = add(&arena, &[f, y]);
    assert!(matches!(
        MPoly::from_dag(&arena, root, &[x, y], Ordering::Lex),
        Err(PolyError::NonPolynomial)
    ));

    // A symbol that is not one of the generators.
    assert!(matches!(
        MPoly::from_dag(&arena, x, &[y], Ordering::Lex),
        Err(PolyError::SymbolNotAGenerator)
    ));

    // A negative exponent.
    let neg = pow(&arena, x, -2);
    assert!(matches!(
        MPoly::from_dag(&arena, neg, &[x], Ordering::Lex),
        Err(PolyError::NegativeExponent)
    ));
}

/// A raw left-deep chain is the deepest expression the iterative post-order
/// conversion has to survive; it must not recurse per node.
#[test]
fn from_dag_handles_deep_raw_chain() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let depth = 4096usize;
    let mut root = int(&arena, 1);
    for _ in 0..depth {
        root = arena.intern_node(
            BASE,
            Op::Add,
            NodeFlags::COMMUTATIVE | NodeFlags::EXACT,
            &[root, x],
        );
    }
    let p = MPoly::from_dag(&arena, root, &[x], Ordering::Lex).expect("deep polynomial DAG");
    let ctx = MPolyCtx::new(1, Ordering::Lex);
    let mut expect = MPoly::new(ctx.clone());
    expect.push_term(&ctx.pack(&[1]), Coeff8::from_small_int_const(depth as i64));
    expect.push_term(&ctx.pack(&[0]), Coeff8::from_small_int_const(1));
    expect.normalize(&arena);
    assert_same_poly(&p, &expect, &arena.base_big, "deep chain");
}

/// The iterative post-order traversal keeps the crate-wide expression depth
/// limit: past it the conversion reports `ExponentTooLarge` instead of
/// overflowing a stack.
#[test]
fn from_dag_reports_the_expression_depth_limit() {
    let arena = Arena::new(8);
    let x = sym(&arena, "x");
    let mut root = x;
    for _ in 0..(zym_core::MAX_EXPR_DEPTH as usize + 8) {
        root = arena.intern_node(
            BASE,
            Op::Add,
            NodeFlags::COMMUTATIVE | NodeFlags::EXACT,
            &[root, x],
        );
    }
    assert!(matches!(
        MPoly::from_dag(&arena, root, &[x], Ordering::Lex),
        Err(PolyError::ExponentTooLarge)
    ));
}
