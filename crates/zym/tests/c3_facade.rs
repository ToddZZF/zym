//! Batch C3 facade test: `zym::circuit` re-exports and end-to-end SAG.

use zym::circuit::{asymptotic_dominant, sag_simplify, SagConfig, SagReport, SagResult};
use zym::prelude::*;
use zym::raw::zym_core::SymbolId;

fn symbol_id(ctx: &Context, expr: &Expr) -> SymbolId {
    ctx.with_arena(|arena| SymbolId(arena.node(expr.raw_id()).payload))
}

#[test]
fn c3_sag_and_asymptotic_are_exported_under_zym_circuit() {
    let ctx = Context::new();
    let s = ctx.symbol("s");
    let r = ctx.symbol("R");
    let c = ctx.symbol("C");
    let cp = ctx.symbol("Cp");
    let one = ctx.one();
    let h = one.clone() / (one.clone() + &s * &r * &c + &s * &s * &r * &r * &c * &cp);

    let (sid, rid, cid, cpid) = (
        symbol_id(&ctx, &s),
        symbol_id(&ctx, &r),
        symbol_id(&ctx, &c),
        symbol_id(&ctx, &cp),
    );
    // 128 log-spaced rad/s from 100 to 1e8.
    let omegas: Vec<f64> = (0..128)
        .map(|i| 1e2 * (1e8f64 / 1e2).powf(i as f64 / 127.0))
        .collect();
    let result: SagResult = ctx
        .with_arena(|arena| {
            sag_simplify(
                arena,
                h.raw_id(),
                sid,
                &[rid, cid, cpid],
                &[1.0e3, 1.0e-9, 1.0e-18],
                &SagConfig {
                    omegas,
                    ..SagConfig::default()
                },
            )
        })
        .expect("sag via zym::circuit");
    let report: &SagReport = &result.report;
    assert!(report.dropped_terms >= 1);
    assert!(report.kept_terms < report.original_terms);
    assert!(report.max_mag_err_db <= 0.5);
    assert!(report.max_phase_err_deg <= 2.0);

    // Asymptotic export: finite-gain inverting amplifier.
    let a0 = ctx.symbol("A_0");
    let rf = ctx.symbol("R_f");
    let rin = ctx.symbol("R_in");
    let gain = &rf / &rin;
    let amp = (gain.clone() * &a0) / (&a0 + one.clone() + gain.clone());
    let h = -&amp;
    let a0_sym = symbol_id(&ctx, &a0);
    let leading = ctx
        .with_arena(|arena| asymptotic_dominant(arena, h.raw_id(), &[(a0_sym, -1)], 0, true))
        .expect("asymptotic via zym::circuit");
    assert_ne!(leading, zym::raw::zym_core::ExprId::ZERO);
    assert_ne!(leading, h.raw_id());
}
