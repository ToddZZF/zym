//! Phase 6A.1: bidirectional circuit parallel syntax (`||` and `\parallel`).

use zym_core::{Arena, ExprId, ExtKind, ExtNode, FunKind, LogicOp, RegionKind};
use zym_syntax::{
    format_infix, format_infix_with_config, format_latex, format_latex_with_config, parse_infix,
    parse_infix_with_config, parse_latex, parse_latex_with_config, FormatConfig, ParseConfig,
};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn mul(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.mul(B, args)
}

fn add(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.add(B, args)
}

fn frac(arena: &Arena, num: ExprId, den: ExprId) -> ExprId {
    let m1 = arena.int(B, -1);
    let inv = arena.pow(B, den, m1);
    arena.mul(B, &[num, inv])
}

fn circuit_parse(arena: &Arena, src: &str) -> ExprId {
    parse_infix_with_config(arena, src, &ParseConfig::circuit()).unwrap_or_else(|e| {
        panic!("circuit parse failed for `{src}`: {e}");
    })
}

fn circuit_format(arena: &Arena, id: ExprId) -> String {
    format_infix_with_config(arena, id, &FormatConfig::circuit())
}

#[test]
fn infix_circuit_operator_parses_and_formats() {
    let arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let r3 = sym(&arena, "R3");
    let p2 = arena.parallel(B, &[r1, r2]);

    assert_eq!(circuit_parse(&arena, "R1 || R2"), p2);
    assert_eq!(circuit_parse(&arena, "R2 || R1"), p2);

    let p3 = arena.parallel(B, &[r1, r2, r3]);
    assert_eq!(circuit_parse(&arena, "R1 || R2 || R3"), p3);

    let text = circuit_format(&arena, p3);
    assert_eq!(text.matches(" || ").count(), 2, "{text}");
    assert_eq!(
        parse_infix_with_config(&arena, &text, &ParseConfig::circuit()).unwrap(),
        p3
    );
}

#[test]
fn infix_circuit_precedence_is_between_add_and_mul() {
    let arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let r3 = sym(&arena, "R3");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let gm = sym(&arena, "gm");

    // R1 + R2 || R3 == R1 + (R2 || R3)
    assert_eq!(
        circuit_parse(&arena, "R1 + R2 || R3"),
        add(&arena, &[r1, arena.parallel(B, &[r2, r3])])
    );

    // R || 1/(s*C) == R || (1/(s*C))
    let sc = mul(&arena, &[s, c]);
    let one_over_sc = frac(&arena, int_one(&arena), sc);
    assert_eq!(
        circuit_parse(&arena, "R1 || 1/(s*C)"),
        arena.parallel(B, &[r1, one_over_sc])
    );

    // gm*(R1 || R2) keeps the product outside.
    assert_eq!(
        circuit_parse(&arena, "gm*(R1 || R2)"),
        mul(&arena, &[gm, arena.parallel(B, &[r1, r2])])
    );

    // (R1 || R2)^2 keeps the power outside.
    let p = arena.parallel(B, &[r1, r2]);
    let two = arena.int(B, 2);
    assert_eq!(circuit_parse(&arena, "(R1 || R2)^2"), arena.pow(B, p, two));
}

fn int_one(arena: &Arena) -> ExprId {
    arena.int(B, 1)
}

#[test]
fn infix_circuit_formatting_parenthesizes_branches() {
    let arena = Arena::new(4);
    let r = sym(&arena, "R");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let l = sym(&arena, "L");
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let gm = sym(&arena, "gm");

    let sc = mul(&arena, &[s, c]);
    let one_over_sc = frac(&arena, int_one(&arena), sc);
    let p = arena.parallel(B, &[r, one_over_sc]);
    let text = circuit_format(&arena, p);
    assert!(text.contains(" || "), "{text}");
    assert!(
        text.contains("(1/"),
        "fractional branch must be parenthesized: {text}"
    );
    assert_eq!(
        parse_infix_with_config(&arena, &text, &ParseConfig::circuit()).unwrap(),
        p
    );

    let sl = mul(&arena, &[s, l]);
    let series = add(&arena, &[r2, sl]);
    let pn = arena.parallel(B, &[r1, series]);
    let text = circuit_format(&arena, pn);
    assert!(
        text.contains(" || (") && text.contains(" + "),
        "additive branch must be parenthesized: {text}"
    );
    assert_eq!(
        parse_infix_with_config(&arena, &text, &ParseConfig::circuit()).unwrap(),
        pn
    );

    let gain = mul(&arena, &[gm, arena.parallel(B, &[r1, r2])]);
    let text = circuit_format(&arena, gain);
    assert!(text.contains("gm*("), "{text}");
}

#[test]
fn default_config_keeps_lossless_parallel_function_form() {
    let arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let p = arena.parallel(B, &[r1, r2]);
    let text = format_infix(&arena, p);
    assert!(text.starts_with("parallel("), "{text}");
    assert_eq!(parse_infix(&arena, &text).unwrap(), p);
    // And the `||` alias still means logical Or outside circuit mode.
    let or = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Logic, LogicOp::Or as u16, 0, 0),
        &[r1, r2],
    );
    assert_eq!(parse_infix(&arena, "R1 || R2").unwrap(), or);
}

#[test]
fn logic_or_function_form_is_unbroken() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let or = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Logic, LogicOp::Or as u16, 0, 0),
        &[x, y],
    );
    let text = format_infix(&arena, or);
    assert_eq!(text, "or(x, y)");
    assert_eq!(parse_infix(&arena, &text).unwrap(), or);
    // LaTeX `\lor` is still logical Or; `\parallel` is parallel.
    assert_eq!(parse_latex(&arena, "x \\lor y").unwrap(), or);
    let tex = format_latex(&arena, or);
    assert_eq!(tex, "\\operatorname{or}\\left(x, y\\right)");
}

#[test]
fn latex_parallel_is_bidirectional() {
    let arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let l = sym(&arena, "L");

    let p2 = arena.parallel(B, &[r1, r2]);
    let tex = format_latex(&arena, p2);
    assert!(tex.contains("\\parallel"), "{tex}");
    assert_eq!(parse_latex(&arena, &tex).unwrap(), p2);

    let sc = mul(&arena, &[s, c]);
    let one_over_sc = frac(&arena, int_one(&arena), sc);
    let p = arena.parallel(B, &[r1, one_over_sc]);
    let tex = format_latex(&arena, p);
    assert!(tex.contains("\\parallel"));
    assert!(tex.contains("\\frac"), "{tex}");
    assert_eq!(parse_latex(&arena, &tex).unwrap(), p);

    let r1_tex = sym(&arena, "R_1");
    let one_over_sc_tex = frac(&arena, int_one(&arena), mul(&arena, &[s, c]));
    assert_eq!(
        parse_latex(&arena, "R_{1} \\parallel \\frac{1}{s C}").unwrap(),
        arena.parallel(B, &[r1_tex, one_over_sc_tex])
    );

    let sl = mul(&arena, &[s, l]);
    let series = add(&arena, &[r2, sl]);
    let pn = arena.parallel(B, &[r1, series]);
    let tex = format_latex(&arena, pn);
    assert!(tex.contains("\\left("), "{tex}");
    assert_eq!(parse_latex(&arena, &tex).unwrap(), pn);

    let gm = sym(&arena, "gm");
    let gain = mul(&arena, &[gm, arena.parallel(B, &[r1, r2])]);
    let tex = format_latex(&arena, gain);
    assert!(tex.contains("\\left("), "{tex}");
    assert_eq!(parse_latex(&arena, &tex).unwrap(), gain);
}

#[test]
fn latex_parallel_precedence_matches_infix() {
    let arena = Arena::new(4);
    let t1 = sym(&arena, "R_1");
    let t2 = sym(&arena, "R_2");
    let t3 = sym(&arena, "R_3");
    assert_eq!(
        parse_latex(&arena, "R_{1} + R_{2} \\parallel R_{3}").unwrap(),
        add(&arena, &[t1, arena.parallel(B, &[t2, t3])])
    );
    assert_eq!(
        parse_latex(&arena, "R_{1} \\parallel R_{2} \\parallel R_{3}").unwrap(),
        arena.parallel(B, &[t1, t2, t3])
    );
}

#[test]
fn all_forms_round_trip_in_both_configs() {
    let arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let r3 = sym(&arena, "R3");
    let s = sym(&arena, "s");
    let c = sym(&arena, "C");
    let l = sym(&arena, "L");
    let gm = sym(&arena, "gm");

    let sc = mul(&arena, &[s, c]);
    let one_over_sc = frac(&arena, int_one(&arena), sc);
    let sl = mul(&arena, &[s, l]);
    let series = add(&arena, &[r2, sl]);
    let nested = arena.parallel(B, &[r1, series, one_over_sc]);

    let exprs = [
        arena.parallel(B, &[r1, r2]),
        arena.parallel(B, &[r1, r2, r3]),
        arena.parallel(B, &[r1, one_over_sc]),
        arena.parallel(B, &[r1, series]),
        mul(&arena, &[gm, arena.parallel(B, &[r1, r2])]),
        arena.pow(B, arena.parallel(B, &[r1, r2]), arena.int(B, 2)),
        add(&arena, &[r1, arena.parallel(B, &[r2, r3])]),
        nested,
    ];
    let circuit_parse_cfg = ParseConfig::circuit();
    let circuit_fmt_cfg = FormatConfig::circuit();
    for id in exprs {
        let default_text = format_infix(&arena, id);
        assert_eq!(
            parse_infix(&arena, &default_text).unwrap(),
            id,
            "{default_text}"
        );
        let circuit_text = format_infix_with_config(&arena, id, &circuit_fmt_cfg);
        assert_eq!(
            parse_infix_with_config(&arena, &circuit_text, &circuit_parse_cfg).unwrap(),
            id,
            "{circuit_text}"
        );
        let tex = format_latex(&arena, id);
        assert_eq!(parse_latex(&arena, &tex).unwrap(), id, "{tex}");
        let tex_cfg = format_latex_with_config(&arena, id, &circuit_fmt_cfg);
        assert_eq!(
            parse_latex_with_config(&arena, &tex_cfg, &zym_syntax::LatexConfig::default()).unwrap(),
            id,
            "{tex_cfg}"
        );
    }
}

#[test]
fn sqrt_precedence_is_above_parallel() {
    let arena = Arena::new(4);
    let r1 = sym(&arena, "R1");
    let r2 = sym(&arena, "R2");
    let x = sym(&arena, "x");
    let sqrt_x = arena.intern_fun(B, FunKind::Sqrt, &[x]);
    let expected = arena.parallel(B, &[r1, arena.parallel(B, &[r2, sqrt_x])]);
    assert_eq!(circuit_parse(&arena, "R1 || (R2 || sqrt(x))"), expected);
    assert_eq!(circuit_parse(&arena, "R1 || R2 || sqrt(x)"), expected);
}
