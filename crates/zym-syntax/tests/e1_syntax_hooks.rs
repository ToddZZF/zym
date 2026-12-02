//! Batch E1 syntax upgrades: Unicode/backtick round-trip, compact printing,
//! the LaTeX replacement hook and the modern `RootOf(poly, var, index)` form.

use zym_core::{Arena, ExprId, ExtKind, ExtNode, RegionKind};
use zym_syntax::{
    format_infix, format_infix_with_config, format_latex, format_latex_with_hook, parse_infix,
    parse_infix_with_config, parse_latex, FormatConfig, ParseConfig,
};

fn arena() -> Arena {
    Arena::new(2)
}

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(RegionKind::Base, arena.symbol(name))
}

#[test]
fn unicode_symbols_round_trip_both_ways() {
    let arena = arena();
    for text in ["ξ", "`ξ`", "ω_0", "R_α", "`foo bar`"] {
        let parsed = parse_infix(&arena, text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let printed = format_infix(&arena, parsed);
        let reparsed = parse_infix(&arena, &printed)
            .unwrap_or_else(|e| panic!("round-trip `{text}` printed `{printed}`: {e}"));
        assert_eq!(reparsed, parsed, "{text} -> {printed}");
    }
    // The canonical root variable form `RootOf(x^5 - x - 1, x, 0)`.
    let x = sym(&arena, "x");
    let poly = arena.sub(
        RegionKind::Base,
        arena.pow(RegionKind::Base, x, arena.int(RegionKind::Base, 5)),
        x,
    );
    let poly = arena.sub(RegionKind::Base, poly, arena.int(RegionKind::Base, 1));
    let root = arena.root_of(RegionKind::Base, poly, x, 2);
    let printed = format_infix(&arena, root);
    assert!(printed.contains("RootOf("), "{printed}");
    assert_eq!(parse_infix(&arena, &printed).unwrap(), root);
    let latex = format_latex(&arena, root);
    assert_eq!(parse_latex(&arena, &latex).unwrap(), root);
    let (poly2, var2, index) = arena.root_of_parts(root).unwrap();
    assert_eq!((poly2, var2, index), (poly, x, 2));

    // Legacy two-child RootOf nodes printed/parsed by older callers keep
    // working (the variable is inferred from the polynomial).
    let legacy = arena.intern_ext(
        RegionKind::Base,
        ExtNode::new(ExtKind::RootOf, 0, 0, 0),
        &[poly, arena.int(RegionKind::Base, 0)],
    );
    let text = format_infix(&arena, legacy);
    assert_eq!(parse_infix(&arena, &text).unwrap(), legacy);
    assert_eq!(arena.root_of_parts(legacy).unwrap(), (poly, x, 0));
}

#[test]
fn compact_mode_omits_cosmetic_spaces() {
    let arena = arena();
    let (a, b, c) = (sym(&arena, "a"), sym(&arena, "b"), sym(&arena, "c"));
    let expr = arena.sub(RegionKind::Base, arena.add(RegionKind::Base, &[a, b]), c);
    let compact = FormatConfig {
        compact: true,
        ..FormatConfig::default()
    };
    assert_eq!(format_infix_with_config(&arena, expr, &compact), "a+b-c");
    assert_eq!(
        parse_infix(&arena, &format_infix_with_config(&arena, expr, &compact)).unwrap(),
        expr
    );

    let f = arena.intern_custom_fun(RegionKind::Base, arena.symbol("f"), &[a, b]);
    assert_eq!(format_infix_with_config(&arena, f, &compact), "f(a,b)");
    assert_eq!(
        parse_infix_with_config(
            &arena,
            &format_infix_with_config(&arena, f, &compact),
            &ParseConfig::default()
        )
        .unwrap(),
        f
    );
}

#[test]
fn latex_hook_replaces_targeted_subexpressions() {
    let arena = arena();
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let sum = arena.add(RegionKind::Base, &[x, y]);
    let expr = arena.mul(RegionKind::Base, &[sum, arena.int(RegionKind::Base, 2)]);
    let mut out = String::new();
    let mut calls = 0usize;
    format_latex_with_hook(
        &arena,
        expr,
        &FormatConfig::default(),
        &mut out,
        &mut |id, out| {
            calls += 1;
            if id == y {
                out.push_str("\\class{occ-1}{");
                out.push_str(&format_latex(&arena, id));
                out.push('}');
                true
            } else {
                false
            }
        },
    );
    assert!(calls > 0);
    assert!(out.contains("\\class{occ-1}{y}"), "{out}");
    // The no-hook path is unchanged.
    assert_eq!(format_latex(&arena, expr), "2 \\left(x + y\\right)");
}
