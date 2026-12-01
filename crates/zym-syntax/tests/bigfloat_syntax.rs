//! Lossless syntax round-trip for arbitrary-precision leaves.

use zym_core::{BigFloat, ExtKind, RegionKind};
use zym_syntax::{format_infix, format_latex, parse_infix, parse_latex};

fn value(text: &str, prec: u32) -> BigFloat {
    BigFloat::parse_decimal(text, prec).expect("literal")
}

#[test]
fn bigfloat_infix_and_latex_roundtrip() {
    let arena = zym_core::Arena::new(4);
    for (text, prec) in [
        ("3.141592653589793238462643383279502884197", 136u32),
        ("-1.380649e-23", 136),
        ("1e500", 170),
        (
            "2.71828182845904523536028747135266249775724709369995957496697",
            350,
        ),
    ] {
        let v = value(text, prec);
        let id = arena.bigfloat(RegionKind::Base, v.clone());
        let ext = arena.ext_of(id).expect("extension leaf");
        assert_eq!(ext.kind, ExtKind::BigFloat);

        let infix = format_infix(&arena, id);
        assert!(infix.starts_with("bigfloat("), "{infix}");
        let back = parse_infix(&arena, &infix).expect("infix parses");
        assert_eq!(arena.bigfloat_of(back), Some(&v), "infix {infix}");

        let latex = format_latex(&arena, id);
        assert!(
            latex.contains(&format!("bigfloat")),
            "latex missing bigfloat escape: {latex}"
        );
        let back_latex = parse_latex(&arena, &latex).expect("latex parses");
        assert_eq!(arena.bigfloat_of(back_latex), Some(&v), "latex {latex}");
    }
}

#[test]
fn pretty_bigfloat_mode_has_no_escape() {
    let arena = zym_core::Arena::new(2);
    let v = value("1.380649e-23", 136);
    let id = arena.bigfloat(RegionKind::Base, v);
    let cfg = zym_syntax::FormatConfig {
        pretty_bigfloat: true,
        ..zym_syntax::FormatConfig::default()
    };
    let infix = zym_syntax::format_infix_with_config(&arena, id, &cfg);
    assert_eq!(infix, "1.380649e-23");
    let latex = zym_syntax::format_latex_with_config(&arena, id, &cfg);
    assert_eq!(latex, "1.380649 \\times 10^{-23}");
}
