//! Phase 6 microbenchmark: infix and LaTeX parse/format throughput using
//! buffer-reusing `_into` printers.

use std::time::Instant;

use zym_core::{Arena, ConstId, ExprId, ExtKind, ExtNode, FunKind, RegionKind};
use zym_poly::{mul, MPoly, Ordering};
use zym_syntax::{format_infix_into, format_latex_into, parse_infix, parse_latex, FormatConfig};

const B: RegionKind = RegionKind::Base;

fn report(label: &str, iters: u32, secs: f64, units: u64) {
    let per_iter = secs * 1e6 / iters as f64;
    let per_unit = secs * 1e9 / (iters as f64 * units as f64);
    println!("  {label:<38} {per_iter:>10.3} us/iter   {per_unit:>8.1} ns/expr   {iters:>6} iters");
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

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn build_corpus(arena: &Arena, count: usize) -> Vec<ExprId> {
    let mut rng = Rng(0x5A59_4D5F_5036_0001);
    let names = ["x", "y", "z", "alpha", "beta", "x_1", "R_in"];
    let mut syms = Vec::new();
    for name in names {
        syms.push(arena.intern_sym(B, arena.symbol(name)));
    }
    let funs = [
        FunKind::Sin,
        FunKind::Cos,
        FunKind::Tan,
        FunKind::Exp,
        FunKind::Log,
        FunKind::Sqrt,
        FunKind::Sinh,
        FunKind::Atan,
    ];
    let consts = [
        ConstId::Pi,
        ConstId::E,
        ConstId::I,
        ConstId::GoldenRatio,
        ConstId::Infinity,
    ];
    fn leaf(arena: &Arena, rng: &mut Rng, syms: &[ExprId], consts: &[ConstId]) -> ExprId {
        match rng.below(12) {
            0..=3 => arena.int(B, rng.below(21) as i64 - 10),
            4 => arena.rat(B, rng.below(11) as i64 - 5, rng.below(9) as i64 + 1),
            5..=9 => syms[rng.below(syms.len() as u64) as usize],
            _ => arena.const_in(B, consts[rng.below(consts.len() as u64) as usize]),
        }
    }
    fn expr(
        arena: &Arena,
        rng: &mut Rng,
        syms: &[ExprId],
        consts: &[ConstId],
        funs: &[FunKind],
        depth: u32,
    ) -> ExprId {
        if depth == 0 {
            return leaf(arena, rng, syms, consts);
        }
        match rng.below(10) {
            0 | 1 => {
                let a = expr(arena, rng, syms, consts, funs, depth - 1);
                let b = expr(arena, rng, syms, consts, funs, depth - 1);
                arena.add(B, &[a, b])
            }
            2 | 3 => {
                let a = expr(arena, rng, syms, consts, funs, depth - 1);
                let b = expr(arena, rng, syms, consts, funs, depth - 1);
                arena.mul(B, &[a, b])
            }
            4 => {
                let mut base = expr(arena, rng, syms, consts, funs, depth - 1);
                // `0^negative` is not a canonical Pow node; keep the corpus
                // inside the canonical fragment.
                while arena
                    .coeff_of(base)
                    .map(|c| arena.coeff_is_zero(B, c))
                    .unwrap_or(false)
                {
                    base = expr(arena, rng, syms, consts, funs, depth - 1);
                }
                let exp = match rng.below(3) {
                    0 => arena.int(B, rng.below(7) as i64 - 3),
                    1 => arena.int(B, rng.below(4) as i64),
                    _ => leaf(arena, rng, syms, consts),
                };
                arena.pow(B, base, exp)
            }
            5 | 6 | 7 => {
                let arg = expr(arena, rng, syms, consts, funs, depth - 1);
                let f = funs[rng.below(funs.len() as u64) as usize];
                arena.fun(B, f, &[arg])
            }
            8 => {
                let body = expr(arena, rng, syms, consts, funs, depth - 1);
                arena.intern_ext(
                    B,
                    ExtNode::new(ExtKind::Integral, 0, 0, 0),
                    &[body, syms[0]],
                )
            }
            _ => {
                let body = expr(arena, rng, syms, consts, funs, depth - 1);
                arena.intern_ext(
                    B,
                    ExtNode::new(ExtKind::Limit, 0, 0, 0),
                    &[body, syms[0], arena.int(B, 0)],
                )
            }
        }
    }
    (0..count)
        .map(|_| expr(arena, &mut rng, &syms, &consts, &funs, 3))
        .collect()
}

fn expanded_polynomial(arena: &Arena) -> ExprId {
    let one = arena.int(B, 1);
    let x = arena.intern_sym(B, arena.symbol("x"));
    let y = arena.intern_sym(B, arena.symbol("y"));
    let z = arena.intern_sym(B, arena.symbol("z"));
    let gens = [x, y, z];
    let base = arena.add(B, &[one, x, y, z]);
    let poly = MPoly::from_dag(arena, base, &gens, Ordering::DegRevLex).expect("polynomial");
    let p2 = mul(&poly, &poly, arena);
    let p4 = mul(&p2, &p2, arena);
    let p8 = mul(&p4, &p4, arena);
    p8.to_dag(arena, B, &gens)
}

fn deep_calculus_expr(arena: &Arena) -> ExprId {
    let one = arena.int(B, 1);
    let x = arena.intern_sym(B, arena.symbol("x"));
    let mut value = x;
    for depth in 0..96u32 {
        let inner = match depth % 3 {
            0 => arena.fun(B, FunKind::Sin, &[value]),
            1 => arena.fun(B, FunKind::Exp, &[value]),
            _ => arena.fun(B, FunKind::Cos, &[value]),
        };
        let sum = arena.add(B, &[one, inner]);
        value = arena.pow(B, sum, arena.int(B, -1));
    }
    let body = arena.add(B, &[value, arena.const_in(B, ConstId::Pi)]);
    let sum = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Sum, 0, 0, 0),
        &[body, x, arena.int(B, 0), x],
    );
    arena.intern_ext(B, ExtNode::new(ExtKind::Integral, 0, 0, 0), &[sum, x])
}

fn main() {
    let arena = Arena::new(8);
    let cfg = FormatConfig::default();

    let corpus = build_corpus(&arena, 10_000);
    let infix_texts: Vec<String> = corpus
        .iter()
        .map(|&id| zym_syntax::format_infix(&arena, id))
        .collect();
    let latex_texts: Vec<String> = corpus
        .iter()
        .map(|&id| zym_syntax::format_latex(&arena, id))
        .collect();
    let total_bytes: usize = infix_texts.iter().map(|s| s.len()).sum();

    println!(
        "p6_syntax: 10,000-expression corpus ({} KiB of infix text)",
        total_bytes / 1024
    );

    let mut buf = String::with_capacity(4096);
    let iters = 20u32;
    let secs = best_of(iters, || {
        for &id in &corpus {
            buf.clear();
            format_infix_into(&arena, id, &cfg, &mut buf);
        }
    });
    report("format_infix_10k", iters, secs, corpus.len() as u64);

    let secs = best_of(iters, || {
        for &id in &corpus {
            buf.clear();
            format_latex_into(&arena, id, &cfg, &mut buf);
        }
    });
    report("format_latex_10k", iters, secs, corpus.len() as u64);

    let secs = best_of(iters, || {
        for text in &infix_texts {
            std::hint::black_box(parse_infix(&arena, text).expect("round-trip"));
        }
    });
    report("parse_infix_10k", iters, secs, corpus.len() as u64);

    let secs = best_of(iters, || {
        for text in &latex_texts {
            std::hint::black_box(parse_latex(&arena, text).expect("round-trip"));
        }
    });
    report("parse_latex_10k", iters, secs, corpus.len() as u64);

    // Expanded (1 + x + y + z)^8.
    let poly = expanded_polynomial(&arena);
    let poly_terms = arena.children_of(poly).len();
    println!("p6_syntax: expanded (1+x+y+z)^8 (top-level children: {poly_terms})");
    let mut text = String::new();
    let secs = best_of(20, || {
        text.clear();
        format_infix_into(&arena, poly, &cfg, &mut text);
    });
    report("format_polynomial_8_infix", 20, secs, 1);
    let mut poly_tex = String::new();
    let secs = best_of(20, || {
        poly_tex.clear();
        format_latex_into(&arena, poly, &cfg, &mut poly_tex);
    });
    report("format_polynomial_8_latex", 20, secs, 1);
    let secs = best_of(20, || {
        std::hint::black_box(parse_infix(&arena, &text).expect("round-trip"));
    });
    report("parse_polynomial_8", 20, secs, 1);
    let tex = zym_syntax::format_latex(&arena, poly);
    let secs = best_of(20, || {
        std::hint::black_box(parse_latex(&arena, &tex).expect("round-trip"));
    });
    report("parse_latex_polynomial_8", 20, secs, 1);

    // Deeply nested calculus / rational tower.
    let deep = deep_calculus_expr(&arena);
    let mut deep_text = String::new();
    let secs = best_of(200, || {
        deep_text.clear();
        format_infix_into(&arena, deep, &cfg, &mut deep_text);
    });
    report("format_deep_calculus", 200, secs, 1);
    let secs = best_of(200, || {
        std::hint::black_box(parse_infix(&arena, &deep_text).expect("round-trip"));
    });
    report("parse_deep_calculus", 200, secs, 1);
    let deep_tex = zym_syntax::format_latex(&arena, deep);
    let secs = best_of(200, || {
        std::hint::black_box(parse_latex(&arena, &deep_tex).expect("round-trip"));
    });
    report("parse_latex_deep_calculus", 200, secs, 1);
}
