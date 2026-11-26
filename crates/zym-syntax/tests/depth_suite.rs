//! Practical nesting limits: ordinary deep inputs parse, depth-1000 input is
//! rejected without touching the system stack limit.

use zym_core::{Arena, FunKind, RegionKind};
use zym_syntax::{format_infix, format_latex, parse_infix, parse_latex, ParseErrorKind};

#[test]
fn deep_but_reasonable_inputs_parse() {
    let arena = Arena::new(4);
    let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
    let one = arena.int(RegionKind::Base, 1);

    let mut sin = x;
    let mut frac = x;
    // Near the configured default cap (`max_depth = 512`) without exceeding
    // it. The dev/test profile compiles this crate at opt-level 1, which keeps
    // debug frames small enough for ordinary 2 MiB test threads.
    for _ in 0..500 {
        sin = arena.fun(RegionKind::Base, FunKind::Sin, &[sin]);
        frac = arena.pow(
            RegionKind::Base,
            arena.add(RegionKind::Base, &[one, frac]),
            arena.int(RegionKind::Base, -1),
        );
    }
    let si = format_infix(&arena, sin);
    let sl = format_latex(&arena, sin);
    let fi = format_infix(&arena, frac);
    let fl = format_latex(&arena, frac);
    assert_eq!(parse_infix(&arena, &si).unwrap(), sin);
    assert_eq!(parse_latex(&arena, &sl).unwrap(), sin);
    assert_eq!(parse_infix(&arena, &fi).unwrap(), frac);
    assert_eq!(parse_latex(&arena, &fl).unwrap(), frac);

    // Depth 1000 is always rejected rather than overflowing.
    let mut deeper = x;
    for _ in 0..1000 {
        deeper = arena.fun(RegionKind::Base, FunKind::Sin, &[deeper]);
    }
    let text = format_infix(&arena, deeper);
    assert_eq!(
        parse_infix(&arena, &text).unwrap_err().kind,
        ParseErrorKind::DepthExceeded
    );
}
