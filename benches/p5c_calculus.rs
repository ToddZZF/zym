//! Phase 5C benchmark: formal series, Gruntz limits, symbolic integration and
//! Gosper summation.

use std::time::Instant;

use zym_calculus::{integrate, limit, series, summation, Direction};
use zym_core::{Arena, ConstId, ExprId, FunKind, RegionKind};

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(RegionKind::Base, v)
}

fn add(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.add(RegionKind::Base, xs)
}

fn mul(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.mul(RegionKind::Base, xs)
}

fn powi(arena: &Arena, b: ExprId, k: i64) -> ExprId {
    arena.pow(RegionKind::Base, b, int(arena, k))
}

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(RegionKind::Base, k, &[x])
}

fn div(arena: &Arena, a: ExprId, d: ExprId) -> ExprId {
    mul(arena, &[a, powi(arena, d, -1)])
}

fn report(label: &str, iters: u32, secs: f64) {
    println!(
        "  {label:<34} {:>9.3} us/iter   {:>10} iters",
        secs * 1e6 / iters as f64,
        iters
    );
}

fn best_of<F: FnMut()>(iters: u32, mut f: F) -> f64 {
    let mut best = f64::INFINITY;
    for _ in 0..3 {
        let start = Instant::now();
        for _ in 0..iters {
            f();
        }
        let secs = start.elapsed().as_secs_f64();
        if secs < best {
            best = secs;
        }
    }
    best
}

fn main() {
    println!("p5c_calculus");
    let arena = Arena::new(4);
    let x = arena.symbol("x");
    let xe = arena.intern_sym(RegionKind::Base, x);
    let n = arena.symbol("n");
    let ne = arena.intern_sym(RegionKind::Base, n);
    let k = arena.symbol("k");
    let ke = arena.intern_sym(RegionKind::Base, k);
    let zero = int(&arena, 0);
    let one = int(&arena, 1);
    let oo = arena.const_in(RegionKind::Base, ConstId::Infinity);

    // series(exp(sin(x)), x, 0, 12)
    let exp_sin = fun(&arena, FunKind::Exp, fun(&arena, FunKind::Sin, xe));
    report(
        "series exp(sin(x)) O(x^12)",
        200,
        best_of(200, || {
            std::hint::black_box(series(&arena, exp_sin, x, zero, 12));
        }),
    );

    // limit((1 + 1/x)^x, x, oo)
    let pow_expr = arena.pow(
        RegionKind::Base,
        add(&arena, &[one, powi(&arena, xe, -1)]),
        xe,
    );
    report(
        "limit (1+1/x)^x -> e",
        100,
        best_of(100, || {
            std::hint::black_box(limit(&arena, pow_expr, x, oo, Direction::Right));
        }),
    );

    // integrate((x^4+1)/(x^4-1), x)
    let quartic = div(
        &arena,
        add(&arena, &[powi(&arena, xe, 4), one]),
        add(&arena, &[powi(&arena, xe, 4), int(&arena, -1)]),
    );
    report(
        "integrate (x^4+1)/(x^4-1)",
        50,
        best_of(50, || {
            std::hint::black_box(integrate(&arena, quartic, x));
        }),
    );

    // integrate(x^2 sin(x), x)
    let x2_sin = mul(
        &arena,
        &[powi(&arena, xe, 2), fun(&arena, FunKind::Sin, xe)],
    );
    report(
        "integrate x^2 sin(x)",
        200,
        best_of(200, || {
            std::hint::black_box(integrate(&arena, x2_sin, x));
        }),
    );

    // summation(1/(k(k+1)), k, 1, n)
    let term = div(&arena, one, mul(&arena, &[ke, add(&arena, &[ke, one])]));
    report(
        "sum 1/(k(k+1)) Gosper",
        200,
        best_of(200, || {
            std::hint::black_box(summation(&arena, term, k, one, ne));
        }),
    );
}
