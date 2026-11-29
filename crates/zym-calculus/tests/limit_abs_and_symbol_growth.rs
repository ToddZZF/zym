//! P0-13 regression: directional `abs` limits and bounded internal symbols.
//!
//! `limit(abs(x)/x, x, 0)` used to recurse through L'Hôpital/series until the
//! process-wide (never reclaimed) symbol table hit its 1,048,576-entry cap.
//! The fix rewrites `abs(u)` from the known one-sided sign, caps the recursive
//! work per public call, and reuses a deterministic pool of helper symbols.

use std::time::{Duration, Instant};

use zym_calculus::{limit, series_struct, Direction};
use zym_core::{Arena, ExprId, ExtKind, FunKind, RegionKind, SymbolId};

const B: RegionKind = RegionKind::Base;

fn build() -> (Arena, SymbolId, ExprId) {
    let arena = Arena::new(4);
    let x = arena.symbol("x");
    let xe = arena.intern_sym(B, x);
    (arena, x, xe)
}

fn abs_ratio(arena: &Arena, inner: ExprId) -> ExprId {
    let abs = arena.fun(B, FunKind::Abs, &[inner]);
    let inv = arena.pow(B, inner, arena.int(B, -1));
    arena.mul(B, &[abs, inv])
}

fn ext_kind(arena: &Arena, e: ExprId) -> Option<ExtKind> {
    arena.ext_of(e).map(|x| x.kind)
}

#[test]
fn abs_over_x_at_zero_is_one_sided() {
    let (arena, x, xe) = build();
    let zero = arena.int(B, 0);
    let expr = abs_ratio(&arena, xe);

    let right = limit(&arena, expr, x, zero, Direction::Right);
    assert_eq!(right, arena.int(B, 1), "abs(x)/x as x -> 0+");

    let left = limit(&arena, expr, x, zero, Direction::Left);
    assert_eq!(left, arena.int(B, -1), "abs(x)/x as x -> 0-");

    // Warm the local arenas with a trivial two-sided limit, then require the
    // unequal-sided case to be decided in microseconds (was 8-11 seconds).
    let _ = limit(&arena, xe, x, zero, Direction::Both);
    let start = Instant::now();
    let both = limit(&arena, expr, x, zero, Direction::Both);
    let elapsed = start.elapsed();
    assert_eq!(
        ext_kind(&arena, both),
        Some(ExtKind::Limit),
        "unequal one-sided limits must stay inert"
    );
    assert!(
        elapsed < Duration::from_millis(50),
        "two-sided abs limit took {elapsed:?}"
    );
}

#[test]
fn abs_over_shifted_linear_at_two() {
    let (arena, x, xe) = build();
    let two = arena.int(B, 2);
    let shifted = arena.sub(B, xe, two);
    let expr = abs_ratio(&arena, shifted);

    assert_eq!(
        limit(&arena, expr, x, two, Direction::Right),
        arena.int(B, 1),
        "abs(x-2)/(x-2) as x -> 2+"
    );
    assert_eq!(
        limit(&arena, expr, x, two, Direction::Left),
        arena.int(B, -1),
        "abs(x-2)/(x-2) as x -> 2-"
    );
}

/// 200 repeated `limit`/`series` calls (including hard and inert cases) must
/// not add a single symbol or big-arena value after the first warm-up pass.
#[test]
fn repeated_limits_and_series_keep_arena_state_flat() {
    let (arena, x, xe) = build();
    let zero = arena.int(B, 0);
    let two = arena.int(B, 2);
    let inv_x = arena.pow(B, xe, arena.int(B, -1));
    let sin_x = arena.fun(B, FunKind::Sin, &[xe]);
    let sin_over_x = arena.mul(B, &[sin_x, inv_x]);
    let abs_x = abs_ratio(&arena, xe);
    let shifted = arena.sub(B, xe, two);
    let abs_shifted = abs_ratio(&arena, shifted);
    let exp_neg_inv = arena.fun(B, FunKind::Exp, &[arena.neg(B, inv_x)]);

    let cases = [
        (sin_over_x, zero, Direction::Both),
        (abs_x, zero, Direction::Right),
        (abs_x, zero, Direction::Left),
        (abs_x, zero, Direction::Both),
        (abs_shifted, two, Direction::Right),
        (abs_shifted, two, Direction::Left),
        (exp_neg_inv, zero, Direction::Right),
        (inv_x, zero, Direction::Both),
    ];
    let series_exprs = [sin_x, exp_neg_inv, inv_x];

    let one_pass = |arena: &Arena| {
        for &(expr, point, dir) in &cases {
            std::hint::black_box(limit(arena, expr, x, point, dir));
        }
        for &expr in &series_exprs {
            let _ = std::hint::black_box(series_struct(arena, expr, x, zero, 8));
        }
    };

    one_pass(&arena);
    let symbols = arena.symbols.len();
    let big = arena.base_big.len();
    for _ in 0..200 {
        one_pass(&arena);
    }
    assert_eq!(
        arena.symbols.len(),
        symbols,
        "repeated limit/series minted new symbols"
    );
    assert_eq!(
        arena.base_big.len(),
        big,
        "repeated limit/series grew the base big arena"
    );
}
