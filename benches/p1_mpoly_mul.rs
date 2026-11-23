//! P1 benchmark: Fateman's classic `f * (f + 1)` with
//! `f = (1 + x + y + z + t)^d` (four variables) for d = 10, 15, 20, in both
//! `MPoly` (exact `Coeff8`) and `NmodMPoly`.
//!
//! A small custom harness is used instead of Criterion so the iteration count
//! can be tailored per degree; the router chooses the dense array path for
//! these dense products and the whole suite stays under a couple of minutes.

use std::time::{Duration, Instant};

use zym_core::{Arena, Coeff8, Nmod, RegionKind};
use zym_poly::{add_polys, mul, mul_nmod, MPoly, MPolyCtx, NmodMPoly, Ordering as MonoOrder};

const PRIME: u64 = 998_244_353;

fn fateman(deg: i64, ord: MonoOrder) -> (Arena, MPoly, MPoly) {
    let arena = Arena::new(16);
    let mut gens = Vec::new();
    for name in ["x", "y", "z", "t"] {
        let s = arena.symbol(name);
        gens.push(arena.intern_sym(RegionKind::Base, s));
    }
    let one = arena.int(RegionKind::Base, 1);
    let base = arena.add(RegionKind::Base, &[one, gens[0], gens[1], gens[2], gens[3]]);
    let exp = arena.int(RegionKind::Base, deg);
    let expr = arena.pow(RegionKind::Base, base, exp);

    let f = MPoly::from_dag(&arena, expr, &gens, ord).expect("Fateman polynomial is a polynomial");
    let ctx: MPolyCtx = f.ctx.clone();
    let one_poly = MPoly::constant(&ctx, Coeff8::ONE);
    let f_plus_1 = add_polys(&f, &one_poly, &arena);
    // The exact Fateman inputs fit inline; this makes clearing the big-number
    // side arena between iterations safe.
    assert!(f.coeffs.iter().all(|c| !c.is_big()));
    assert!(f_plus_1.coeffs.iter().all(|c| !c.is_big()));
    (arena, f, f_plus_1)
}

fn expected_terms(deg: i64) -> usize {
    // Number of monomials of degree <= 2d in 4 variables: C(2d+4, 4).
    let n = 2 * deg + 4;
    let mut v: u128 = 1;
    for k in 1..=4u128 {
        v = v * (n as u128 - (4 - k)) / k;
    }
    v as usize
}

fn reps_for(deg: i64) -> usize {
    if deg >= 20 {
        3
    } else if deg >= 15 {
        5
    } else {
        20
    }
}

fn main() {
    for (ord, degrees) in [
        (MonoOrder::DegRevLex, &[10i64, 15, 20][..]),
        // Lex exercises the FLINT-style x_0-sliced array accumulator.
        (MonoOrder::Lex, &[10i64, 15][..]),
    ] {
        println!("P1: Fateman f*(f+1), f=(1+x+y+z+t)^d, {ord:?}, exact vs mod {PRIME}");
        println!(
            "{:<6} {:<8} {:>10} {:>8} {:>12} {:>14}",
            "deg", "domain", "terms", "reps", "mean ms", "Mpair/s"
        );

        for &deg in degrees {
            let (arena, f, f1) = fateman(deg, ord);
            let pairs = (f.len() as u128) * (f1.len() as u128);
            let expected = expected_terms(deg);
            let reps = reps_for(deg);

            // Exact coefficients through the multiplication router.
            let mut total = Duration::ZERO;
            for _ in 0..reps {
                let t = Instant::now();
                let r = mul(&f, &f1, &arena);
                let dt = t.elapsed();
                assert_eq!(r.len(), expected, "exact term count");
                drop(r);
                arena.base_big.clear();
                total += dt;
            }
            let mean = total / reps.max(1) as u32;
            println!(
                "{:<6} {:<8} {:>10} {:>8} {:>12.2} {:>14.2}",
                deg,
                "Coeff8",
                expected,
                reps,
                mean.as_secs_f64() * 1e3,
                pairs as f64 / mean.as_secs_f64() / 1e6
            );

            // Modular coefficients through the same router.
            let m = Nmod::new(PRIME);
            let nf = NmodMPoly::from_mpoly(&f, m, &arena).unwrap();
            let nf1 = NmodMPoly::from_mpoly(&f1, m, &arena).unwrap();
            let mut total = Duration::ZERO;
            for _ in 0..reps {
                let t = Instant::now();
                let r = mul_nmod(&nf, &nf1);
                let dt = t.elapsed();
                assert_eq!(r.len(), expected, "nmod term count");
                drop(r);
                total += dt;
            }
            let mean = total / reps.max(1) as u32;
            println!(
                "{:<6} {:<8} {:>10} {:>8} {:>12.2} {:>14.2}",
                deg,
                "Nmod",
                expected,
                reps,
                mean.as_secs_f64() * 1e3,
                pairs as f64 / mean.as_secs_f64() / 1e6
            );
        }
    }
}
