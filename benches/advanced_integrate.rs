//! Batch I1 benchmark: advanced symbolic integration corpus.
//!
//! Reports release latency per integral category (microseconds per call). The
//! corpus mirrors `tests/advanced_integrate.rs`: nested transcendentals,
//! rationalising radicals, Bioche/Weierstrass, real quartics, generalized IBP
//! and Risch–Norman/RDE.

use std::hint::black_box;
use std::time::Instant;

use zym_calculus::integrate;
use zym_core::{ExprId, FunKind, RegionKind};

fn int(arena: &zym_core::Arena, v: i64) -> ExprId {
    arena.int(RegionKind::Base, v)
}

fn add(arena: &zym_core::Arena, xs: &[ExprId]) -> ExprId {
    arena.add(RegionKind::Base, xs)
}

fn mul(arena: &zym_core::Arena, xs: &[ExprId]) -> ExprId {
    arena.mul(RegionKind::Base, xs)
}

fn powi(arena: &zym_core::Arena, b: ExprId, k: i64) -> ExprId {
    arena.pow(RegionKind::Base, b, int(arena, k))
}

fn fun(arena: &zym_core::Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(RegionKind::Base, k, &[x])
}

fn div(arena: &zym_core::Arena, a: ExprId, d: ExprId) -> ExprId {
    mul(arena, &[a, powi(arena, d, -1)])
}

fn report(label: &str, iters: u32, secs: f64) {
    println!(
        "  {label:<40} {:>10.3} us/iter   {:>8} iters",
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
    let arena = zym_core::Arena::new(8);
    let x = arena.symbol("x");
    let xe = arena.intern_sym(RegionKind::Base, x);
    let one = int(&arena, 1);
    let two = int(&arena, 2);

    let exp = |a: ExprId| fun(&arena, FunKind::Exp, a);
    let sin = |a: ExprId| fun(&arena, FunKind::Sin, a);
    let cos = |a: ExprId| fun(&arena, FunKind::Cos, a);
    let atan = |a: ExprId| fun(&arena, FunKind::Atan, a);
    let sqrt = |a: ExprId| fun(&arena, FunKind::Sqrt, a);
    let asin = |a: ExprId| fun(&arena, FunKind::Asin, a);

    // Category 1: nested transcendental-radical target.
    let s = sqrt(add(&arena, &[exp(xe), int(&arena, -1)]));
    let nested = mul(&arena, &[exp(mul(&arena, &[two, xe])), atan(s)]);
    report(
        "nested exp(2x) atan(sqrt(e^x-1))",
        400,
        best_of(400, || {
            black_box(integrate(&arena, nested, x));
        }),
    );

    // Category 2: rationalising radicals (Möbius, Euler, Chebyshev).
    let radicals = [
        div(&arena, one, add(&arena, &[one, sqrt(xe)])),
        sqrt(add(&arena, &[powi(&arena, xe, 2), one])),
        div(&arena, one, add(&arena, &[powi(&arena, xe, 4), one])),
        mul(
            &arena,
            &[
                powi(&arena, xe, 3),
                sqrt(add(&arena, &[one, powi(&arena, xe, 2)])),
            ],
        ),
    ];
    for (i, f) in radicals.iter().enumerate() {
        report(
            &format!("radical corpus case {}", i + 1),
            1000,
            best_of(1000, || {
                black_box(integrate(&arena, *f, x));
            }),
        );
    }

    // Category 3: Bioche/Weierstrass trig rationals.
    let trigs = [
        div(&arena, one, add(&arena, &[one, sin(xe)])),
        div(&arena, one, add(&arena, &[two, cos(xe)])),
        div(&arena, one, mul(&arena, &[sin(xe), cos(xe)])),
    ];
    for (i, f) in trigs.iter().enumerate() {
        report(
            &format!("trig rational case {}", i + 1),
            400,
            best_of(400, || {
                black_box(integrate(&arena, *f, x));
            }),
        );
    }

    // Category 4: real quartic.
    let quartic = div(&arena, one, add(&arena, &[powi(&arena, xe, 4), one]));
    report(
        "real quartic 1/(x^4+1)",
        2000,
        best_of(2000, || {
            black_box(integrate(&arena, quartic, x));
        }),
    );

    // Category 5: generalized IBP.
    let ibp = mul(&arena, &[powi(&arena, xe, 2), atan(xe)]);
    report(
        "IBP x^2 atan(x)",
        2000,
        best_of(2000, || {
            black_box(integrate(&arena, ibp, x));
        }),
    );

    // Category 6: Risch–Norman/RDE.
    let rde = div(
        &arena,
        mul(&arena, &[xe, exp(xe)]),
        powi(&arena, add(&arena, &[xe, one]), 2),
    );
    report(
        "RDE x exp(x)/(x+1)^2",
        2000,
        best_of(2000, || {
            black_box(integrate(&arena, rde, x));
        }),
    );

    // Split-radical Möbius / asin target.
    let asin_split = asin(div(
        &arena,
        sqrt(add(&arena, &[xe, int(&arena, -1)])),
        sqrt(xe),
    ));
    report(
        "asin(sqrt(x-1)/sqrt(x))",
        400,
        best_of(400, || {
            black_box(integrate(&arena, asin_split, x));
        }),
    );

    // Batch I2: definite-integral engines.
    use zym_core::ConstId;
    let zero = int(&arena, 0);
    let one_i = int(&arena, 1);
    let pi = arena.pi();
    let half_pi = mul(&arena, &[arena.rat(RegionKind::Base, 1, 2), pi]);
    let inf = arena.const_in_region(RegionKind::Base, ConstId::Infinity);
    let neg_inf = arena.const_in_region(RegionKind::Base, ConstId::NegInfinity);
    let shifted_den = add(
        &arena,
        &[
            powi(&arena, xe, 2),
            mul(&arena, &[int(&arena, 2), xe]),
            int(&arena, 5),
        ],
    );
    let order3_den = powi(&arena, add(&arena, &[powi(&arena, xe, 2), one_i]), 3);
    let ln = |a: ExprId| fun(&arena, FunKind::Log, a);
    let definite: Vec<(&str, ExprId, ExprId, ExprId, u32)> = vec![
        (
            "definite ln(sin x) [0,pi/2]",
            ln(sin(xe)),
            zero,
            half_pi,
            200,
        ),
        (
            "definite zeta(3) kernel",
            div(
                &arena,
                powi(&arena, ln(xe), 2),
                mul(
                    &arena,
                    &[
                        int(&arena, 2),
                        add(&arena, &[one_i, arena.neg(RegionKind::Base, xe)]),
                    ],
                ),
            ),
            zero,
            one_i,
            200,
        ),
        (
            "definite (ln sin)^2 beta",
            powi(&arena, ln(sin(xe)), 2),
            zero,
            half_pi,
            200,
        ),
        (
            "definite Gaussian full line",
            exp(arena.neg(RegionKind::Base, powi(&arena, xe, 2))),
            arena.const_in_region(RegionKind::Base, ConstId::NegInfinity),
            inf,
            200,
        ),
        (
            "definite ln x/(1-x)",
            div(
                &arena,
                ln(xe),
                add(&arena, &[one_i, arena.neg(RegionKind::Base, xe)]),
            ),
            zero,
            one_i,
            200,
        ),
        (
            "definite atan(x)/x",
            div(&arena, fun(&arena, FunKind::Atan, xe), xe),
            zero,
            one_i,
            200,
        ),
        (
            "definite x^3/(e^x-1)",
            div(
                &arena,
                powi(&arena, xe, 3),
                add(&arena, &[exp(xe), int(&arena, -1)]),
            ),
            zero,
            inf,
            200,
        ),
        (
            "definite cos(2x)/(x^2+9)",
            div(
                &arena,
                cos(mul(&arena, &[int(&arena, 2), xe])),
                add(&arena, &[powi(&arena, xe, 2), int(&arena, 9)]),
            ),
            zero,
            inf,
            100,
        ),
        (
            "definite cos shifted full line",
            div(&arena, cos(mul(&arena, &[int(&arena, 2), xe])), shifted_den),
            neg_inf,
            inf,
            100,
        ),
        (
            "definite cos order-3 full line",
            div(&arena, cos(mul(&arena, &[int(&arena, 2), xe])), order3_den),
            neg_inf,
            inf,
            100,
        ),
        (
            "definite Frullani exp",
            div(
                &arena,
                add(
                    &arena,
                    &[
                        exp(arena.neg(RegionKind::Base, mul(&arena, &[int(&arena, 2), xe]))),
                        arena.neg(
                            RegionKind::Base,
                            exp(arena.neg(RegionKind::Base, mul(&arena, &[int(&arena, 5), xe]))),
                        ),
                    ],
                ),
                xe,
            ),
            zero,
            inf,
            200,
        ),
    ];
    for (label, f, lo, hi, iters) in definite {
        report(
            label,
            iters,
            best_of(iters, || {
                black_box(zym_calculus::definite_integrate(&arena, f, x, lo, hi));
            }),
        );
    }

    // Category 7: non-elementary rejection latency.
    let gauss = exp(arena.neg(RegionKind::Base, powi(&arena, xe, 2)));
    report(
        "non-elementary exp(-x^2) rejection",
        2000,
        best_of(2000, || {
            black_box(integrate(&arena, gauss, x));
        }),
    );
}
