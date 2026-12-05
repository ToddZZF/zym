//! rational normal form, finite rational limits,
//! `series_terms`, first-class `RootOf`, large linear systems, the parametric
//! triangular solver and the new ergonomic facade APIs.

use zym::prelude::*;
use zym::raw::zym_core::{ExprId, RegionKind};
use zym::raw::zym_rules;

fn x(ctx: &Context) -> Expr {
    ctx.symbol("x")
}

#[test]
fn rat_normal_flattens_nested_quotients_in_one_call() {
    let ctx = Context::new();
    let (a, b, c, eps) = (
        ctx.symbol("a"),
        ctx.symbol("b"),
        ctx.symbol("c"),
        ctx.symbol("eps"),
    );
    let nested = (&a / &eps) / (&b / &eps + &c);
    let expected = &a / (&b + &c * &eps);
    assert_eq!(nested.rat_normal(), expected);
}

#[test]
fn rat_normal_simplifies_double_reciprocal() {
    let ctx = Context::new();
    let a = ctx.symbol("a");
    let expr = ctx.int(1) / (ctx.int(-1) / (-&a - 1));
    assert_eq!(expr.rat_normal(), &a + 1);
}

#[test]
fn rat_normal_normalises_denominator_sign() {
    let ctx = Context::new();
    let (r, c, s) = (ctx.symbol("R"), ctx.symbol("C"), ctx.symbol("s"));
    let expr = ctx.int(-1) / (-1 - &r * &c * &s);
    assert_eq!(expr.rat_normal(), ctx.int(1) / (1 + &r * &c * &s));
}

#[test]
fn rat_normal_is_idempotent() {
    let ctx = Context::new();
    let (a, b, c, eps) = (
        ctx.symbol("a"),
        ctx.symbol("b"),
        ctx.symbol("c"),
        ctx.symbol("eps"),
    );
    let cases = [
        (&a / &eps) / (&b / &eps + &c),
        ctx.int(1) / (ctx.int(-1) / (-&a - 1)),
        ctx.int(-1) / (-1 - &a * &b * &c),
        (&a + &b) / (&a * &b) + &c / (&a + 1),
    ];
    for case in cases {
        let once = case.rat_normal();
        assert_eq!(once.clone().rat_normal(), once);
    }
}

#[test]
fn rat_normal_detects_hidden_zero() {
    let ctx = Context::new();
    let x = x(&ctx);
    let expr = (&x + 1).powi(2) - x.powi(2) - 2 * &x - 1;
    assert!(!expr.is_zero(), "not structurally zero");
    assert!(expr.is_zero_symbolic());
}

#[test]
fn is_zero_symbolic_preserves_transcendental_identities() {
    let ctx = Context::new();
    for text in [
        "(sin(x)^2 + cos(x)^2 - 1)/c",
        "(sin(x) + cos(x) - (sin(x) + cos(x)))/exp(x)",
    ] {
        let expr = ctx.parse(text).unwrap();
        assert!(
            expr.is_zero_symbolic(),
            "`{text}` must remain a symbolic zero"
        );
    }
}

#[test]
fn is_zero_symbolic_answers_the_hidden_zero_engine() {
    let ctx = Context::new();
    let expr = ctx.parse("(a + b - (a + b))/c").unwrap();
    assert!(expr.is_zero_symbolic());
    let nonzero = ctx.parse("(a + b - (a + b) + 1)/c").unwrap();
    assert!(!nonzero.is_zero_symbolic());
}

#[test]
fn finite_rational_limits_are_evaluated() {
    let ctx = Context::new();
    let (a, b) = (ctx.symbol("A"), ctx.symbol("B"));
    let x = x(&ctx);
    let first = (&a / (1 + &b / &x)).limit(&x, &ctx.int(0), LimitDir::Both);
    assert_eq!(first, ctx.int(0));
    let second = ((x.powi(2) - 1) / (&x - 1)).limit(&x, &ctx.int(1), LimitDir::Both);
    assert_eq!(second, ctx.int(2));
}

#[test]
fn series_terms_strips_the_order_term() {
    let ctx = Context::new();
    let x = x(&ctx);
    assert_eq!(x.exp().series_terms(&x, &ctx.int(0), 0), ctx.int(1));
    assert_eq!(x.sin().series_terms(&x, &ctx.int(0), 3), &x - x.powi(3) / 6);
}

#[test]
fn root_of_round_trips_and_approximates() {
    let ctx = Context::new();
    let x = x(&ctx);
    let poly = x.powi(5) - &x - 1;
    let root = Expr::root_of(&poly, &x, 0);
    let (poly2, var2, index) = root.root_of_parts().expect("RootOf parts");
    assert_eq!(poly2, poly);
    assert_eq!(var2, x);
    assert_eq!(index, 0);
    // Infix round-trip.
    let text = root.to_infix();
    assert_eq!(ctx.parse(&text).unwrap(), root);

    let approx = root.root_approx(40).expect("root approximation");
    let residual = (approx.powi(5) - &approx - 1).evalf_mp(50);
    assert_small(&ctx, &residual, "1e-37");

    let shifted = (&root + 1).evalf_mp(40);
    assert!(!shifted.to_infix().contains("RootOf"));
    let offset_residual = (&shifted - &approx - 1).evalf_mp(50);
    assert_small(&ctx, &offset_residual, "1e-36");

    // A parametric RootOf is preserved symbolically (never fabricated) and
    // `root_approx` reports a clean error instead of panicking.
    let a = ctx.symbol("a");
    let parametric = Expr::root_of(&(&a * x.powi(2) - 1), &x, 0);
    assert!((&parametric + 1).evalf_mp(40).to_infix().contains("RootOf"));
    assert!(parametric.root_approx(40).is_err());
}

fn assert_small(ctx: &Context, expr: &Expr, tol: &str) {
    let ok = ctx.with_arena(|arena| {
        let id = expr.raw_id();
        let value = if let Some(v) = arena.bigfloat_of(id) {
            v.abs()
        } else if id == ExprId::ZERO {
            zym::mp::BigFloat::zero(160)
        } else {
            panic!("expected a numeric residual, got {:?}", expr.to_infix());
        };
        let threshold = zym::mp::BigFloat::parse_decimal(tol, 200).unwrap();
        value.cmp(&threshold) == std::cmp::Ordering::Less
    });
    assert!(ok, "residual {} exceeds {tol}", expr.to_infix());
}

#[test]
fn linear_systems_above_three_symbolic_unknowns() {
    for n in [5usize, 7] {
        let ctx = Context::new();
        let a = ctx.symbol("a");
        let vars: Vec<Expr> = (0..n).map(|i| ctx.symbol(&format!("x{i}"))).collect();
        let mut eqs = Vec::with_capacity(n);
        for i in 0..n {
            let next = (i + 1) % n;
            eqs.push(&vars[i] + &a * &vars[next] - ctx.int((i + 1) as i64));
        }
        let raw_eqs: Vec<ExprId> = eqs.iter().map(|e| e.raw_id()).collect();
        let raw_vars: Vec<zym::raw::zym_core::SymbolId> = vars
            .iter()
            .map(|v| {
                ctx.with_arena(|arena| zym::raw::zym_core::SymbolId(arena.node(v.raw_id()).payload))
            })
            .collect();
        let values =
            ctx.with_arena(|arena| zym_rules::solve_linear_system(arena, &raw_eqs, &raw_vars));
        let values = values.unwrap_or_else(|| panic!("n = {n} symbolic system not solved"));
        assert_eq!(values.len(), n);
        let pairs: Vec<(zym::raw::zym_core::SymbolId, ExprId)> = raw_vars
            .iter()
            .copied()
            .zip(values.iter().copied())
            .collect();
        for (ei, eq) in raw_eqs.iter().enumerate() {
            let (residual, text) = ctx.with_arena(|arena| {
                let substituted = zym_rules::subs(arena, *eq, &pairs);
                let normalized = zym_rules::rat_normal(arena, substituted);
                (normalized, zym_syntax::format_infix(arena, normalized))
            });
            assert_eq!(residual, ExprId::ZERO, "n = {n} eq{ei} residual: {text}");
        }
    }
}

#[test]
fn parametric_mosfet_style_system_solves_triangularly() {
    let ctx = Context::new();
    let names = ["v1", "v2", "Id", "Vdd", "R", "k", "Vth"];
    let symbols: Vec<Expr> = names.iter().map(|n| ctx.symbol(n)).collect();
    let (v1, v2, id, vdd, r, k, vth) = (
        &symbols[0],
        &symbols[1],
        &symbols[2],
        &symbols[3],
        &symbols[4],
        &symbols[5],
        &symbols[6],
    );
    let eqs = [v1 - vdd, v2 - v1 + id * r, k * (v2 - vth).powi(2) - id];
    let solutions = ctx
        .solve_parametric(&eqs, &[v1.clone(), v2.clone(), id.clone()])
        .expect("parametric MOSFET system");
    assert_eq!(solutions.len(), 2, "quadratic in Id must branch");
    let mut ids = Vec::new();
    for solution in &solutions {
        assert_eq!(solution.len(), 3);
        let pairs: Vec<(Expr, Expr)> = solution.clone();
        for eq in &eqs {
            let mut residual = eq.clone();
            for (var, value) in &pairs {
                residual = residual.subs(&[(var.clone(), value.clone())]);
            }
            // The quadratic branch carries a square root (an opaque atom for
            // `rat_normal`), so verify numerically at a representative point.
            let evaluated = residual
                .subs(&[
                    (vdd.clone(), ctx.int(5)),
                    (r.clone(), ctx.int(1)),
                    (k.clone(), ctx.int(1)),
                    (vth.clone(), ctx.int(1)),
                ])
                .evalf()
                .expect("numeric residual");
            assert!(evaluated.abs() < 1e-9, "residual {evaluated}");
        }
        let v1_value = pairs.iter().find(|(v, _)| v == v1).map(|(_, v)| v).unwrap();
        assert_eq!(v1_value, vdd);
        ids.push(
            pairs
                .iter()
                .find(|(v, _)| v == id)
                .map(|(_, v)| v.clone())
                .unwrap(),
        );
    }
    assert_ne!(ids[0], ids[1], "two distinct operating points");
}

#[test]
fn cancel_status_is_observable_and_exact_cancel_bypasses_guards() {
    let ctx = Context::new();
    let x = x(&ctx);
    let (plain, status) = ((&x.powi(2) - 1) / (&x - 1)).cancel_with_status();
    assert_eq!(status, zym_rules::CancelStatus::Exact);
    assert_eq!(plain, &x + 1);

    // 210 + 210 terms exceeds CANCEL_MAX_TERMS but stays under the op limit.
    let dense = |offset: i64| -> Expr {
        let terms: Vec<Expr> = (0..210)
            .map(|i| x.powi(i) * ctx.int(offset + i as i64))
            .collect();
        terms.iter().cloned().fold(ctx.int(0), |acc, t| acc + t)
    };
    let flawed = (dense(1) * &x + 1) / (dense(2) * &x + 1);
    let (_, status) = flawed.cancel_with_status();
    assert_eq!(status, zym_rules::CancelStatus::SkippedTermsLimit);
    // The exact path runs the GCD (and may or may not find a factor) instead
    // of returning the input untouched.
    let exact = flawed.cancel_exact();
    assert_ne!(exact, flawed);

    // `cancel_exact` really cancels a shared factor that the guarded path
    // skipped: the expanded `(x + 1)*P / (x + 1)` reduces back to `P`.
    let p: Expr = (0..420)
        .map(|i| x.powi(i) * ctx.int(i as i64 + 1))
        .fold(ctx.int(0), |acc, term| acc + term);
    let expanded_ratio = ((&x + 1) * &p).expand() / (&x + 1);
    let (_, status) = expanded_ratio.cancel_with_status();
    assert_eq!(status, zym_rules::CancelStatus::SkippedTermsLimit);
    assert_eq!(expanded_ratio.cancel_exact().expand(), p.expand());

    // Thousands of terms trips the op guard before the term guard.
    let huge: Vec<Expr> = (0..2200)
        .map(|i| x.powi(i) * ctx.int(i as i64 + 1))
        .collect();
    let huge = huge.iter().cloned().fold(ctx.int(0), |acc, t| acc + t) / &x;
    let (_, status) = huge.cancel_with_status();
    assert_eq!(status, zym_rules::CancelStatus::SkippedOpsLimit);
}

#[test]
fn as_rational_is_lossless_and_fresh_symbols_never_collide() {
    let ctx = Context::new();
    let small = ctx.parse("3/4").unwrap();
    assert_eq!(small.as_rational(), Some(("3".into(), "4".into())));
    let big = "123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012";
    let text = format!("{big}/7");
    let parsed = ctx.parse(&text).unwrap();
    let (num, den) = parsed.as_rational().unwrap();
    assert_eq!(num, big);
    assert_eq!(den, "7");

    let _t = ctx.symbol("t");
    let _t0 = ctx.symbol("t0");
    let fresh = ctx.fresh_symbol("t");
    let name = fresh.to_infix();
    assert_ne!(name, "t");
    assert_ne!(name, "t0");
    assert_eq!(fresh.free_symbols(), vec![fresh.clone()]);
    // A second call gives a different fresh symbol.
    assert_ne!(ctx.fresh_symbol("t"), fresh);
}

#[test]
fn shared_engine_helpers_are_wired() {
    let ctx = Context::new();
    let x = x(&ctx);
    let (a, b) = (ctx.symbol("a"), ctx.symbol("b"));

    // xreplace is structural and simultaneous.
    let expr = (&x + &a) * &x;
    let replaced = expr.xreplace(&[(x.clone(), b.clone()), (a.clone(), ctx.int(1))]);
    assert_eq!(replaced, (&b + 1) * &b);

    // poly_coeffs returns symbolic descending coefficients.
    let poly = &a * x.powi(2) + &b * &x + 3;
    assert_eq!(
        poly.poly_coeffs(&x).unwrap(),
        vec![a.clone(), b.clone(), ctx.int(3)]
    );

    // factor_list / roots_with_multiplicity agree on (x - 1)^2 (x + 2).
    let factored = (&x - 1).powi(2) * (&x + 2);
    let (unit, factors) = factored.factor_list();
    assert_eq!(unit, ctx.int(1));
    assert_eq!(factors.len(), 2);
    let roots = factored.roots_with_multiplicity(&x);
    assert_eq!(roots.len(), 2);
    assert!(roots.contains(&(ctx.int(1), 2)));
    assert!(roots.contains(&(ctx.int(-2), 1)));
}

#[test]
fn root_of_capacity_guard_api_exists() {
    let arena = zym::raw::zym_core::Arena::new(2);
    assert!(arena.has_headroom(0));
    // Keep the region helper referenced: `has_headroom` covers both regions.
    let _ = RegionKind::Base;
}
