//! `apart` output prints each partial fraction as one fraction with the
//! rational denominator merged (`16/(3*(x - 2))`), and the printed term
//! hash-conses with the directly parsed spelling.

use zym::prelude::*;
use zym::raw::zym_core::{ExprId, RegionKind};
use zym::raw::zym_rules;
use zym::raw::zym_syntax;

const B: RegionKind = RegionKind::Base;

fn apart(ctx: &Context, expr: &Expr, var: &str) -> Expr {
    let id = ctx.with_arena(|arena| zym_rules::apart(arena, expr.raw_id(), arena.symbol(var)));
    ctx.wrap_raw(id)
}

#[test]
fn apart_partial_fractions_format_with_merged_denominators() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let expr = (ctx.int(5) * &x * &x - ctx.int(4)) / (&x * &x - &x - ctx.int(2));

    let result = apart(&ctx, &expr, "x");
    assert_eq!(
        result.to_latex(),
        "\\frac{16}{3 \\left(x - 2\\right)} - \\frac{1}{3 \\left(x + 1\\right)} + 5"
    );
    assert_eq!(result.to_infix(), "16/(3*(x - 2)) - 1/(3*(x + 1)) + 5");

    // The whole decomposition still round-trips losslessly.
    let latex = result.to_latex();
    let infix = result.to_infix();
    let latex_rt = ctx.with_arena(|arena| zym_syntax::parse_latex(arena, &latex).unwrap());
    let infix_rt = ctx.with_arena(|arena| zym_syntax::parse_infix(arena, &infix).unwrap());
    assert_eq!(latex_rt, result.raw_id(), "latex round-trip `{latex}`");
    assert_eq!(infix_rt, result.raw_id(), "infix round-trip `{infix}`");
}

#[test]
fn apart_term_hash_conses_with_the_parsed_spelling() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let expr = (ctx.int(5) * &x * &x - ctx.int(4)) / (&x * &x - &x - ctx.int(2));
    let term = ctx.int(16) / (ctx.int(3) * (&x - ctx.int(2)));
    let parsed = ctx.with_arena(|arena| zym_syntax::parse_infix(arena, "16/(3*(x-2))").unwrap());
    assert_eq!(
        parsed,
        term.raw_id(),
        "parse spelling is the canonical term"
    );

    let result = apart(&ctx, &expr, "x");
    let contains_term =
        ctx.with_arena(|arena| arena.children_of(result.raw_id()).contains(&parsed));
    assert!(
        contains_term,
        "apart result does not contain the parsed term {:?}",
        parsed
    );

    // Same id means the difference cancels in one `add`.
    let diff = ctx.with_arena(|arena| arena.add(B, &[parsed, arena.neg(B, term.raw_id())]));
    assert_eq!(diff, ExprId::ZERO);
}
