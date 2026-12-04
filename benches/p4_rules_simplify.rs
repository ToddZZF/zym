//! Phase 4B benchmark: Fu trig simplification, expand/cancel on rational
//! functions, AC pattern replacement on wide sums, and symbolic Jacobian
//! construction + `zym-jit` compilation.

use std::time::Instant;

use zym_core::{Arena, ExprId, FunKind, RegionKind, SymbolId};
use zym_rules::*;

fn sym(arena: &Arena, name: &str) -> ExprId {
    let s = arena.symbol(name);
    arena.intern_sym(RegionKind::Base, s)
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(RegionKind::Base, v)
}

fn rat(arena: &Arena, n: i64, d: i64) -> ExprId {
    arena.rat(RegionKind::Base, n, d)
}

fn add(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.add(RegionKind::Base, xs)
}

fn mul(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.mul(RegionKind::Base, xs)
}

fn pow(arena: &Arena, b: ExprId, e: ExprId) -> ExprId {
    arena.pow(RegionKind::Base, b, e)
}

fn powi(arena: &Arena, b: ExprId, k: i64) -> ExprId {
    pow(arena, b, int(arena, k))
}

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(RegionKind::Base, k, &[x])
}

fn sin(arena: &Arena, x: ExprId) -> ExprId {
    fun(arena, FunKind::Sin, x)
}

fn cos(arena: &Arena, x: ExprId) -> ExprId {
    fun(arena, FunKind::Cos, x)
}

fn neg(arena: &Arena, x: ExprId) -> ExprId {
    arena.neg(RegionKind::Base, x)
}

fn report(label: &str, iters: u32, secs: f64, extra: &str) {
    println!(
        "  {label:<34} {:>9.3} us/iter   {:>10} iters   {extra}",
        secs * 1e6 / iters as f64,
        iters
    );
}

fn time<F: FnMut()>(iters: u32, mut f: F) -> f64 {
    let t0 = Instant::now();
    for _ in 0..iters {
        f();
    }
    t0.elapsed().as_secs_f64()
}

fn trig_bench(arena: &Arena, x: ExprId, y: ExprId) {
    println!("== Fu trig simplification ==");

    // Morrie chain: cos(x) cos(2x) ... cos(256x) -> sin(512x)/(512 sin x).
    let mut morrie_factors = Vec::new();
    for k in 0..9 {
        let arg = mul(arena, &[int(arena, 1 << k), x]);
        morrie_factors.push(cos(arena, arg));
    }
    let morrie = mul(arena, &morrie_factors);
    let secs = time(50, || {
        let _ = fu(arena, morrie);
    });
    report("morrie (9 cos factors)", 50, secs, "fu");

    // Nested sum/product identities.
    let pythag = add(
        arena,
        &[powi(arena, sin(arena, x), 2), powi(arena, cos(arena, x), 2)],
    );
    let sec_tan = add(
        arena,
        &[
            powi(arena, fun(arena, FunKind::Sec, x), 2),
            neg(arena, powi(arena, fun(arena, FunKind::Tan, x), 2)),
        ],
    );
    let cos_add = add(
        arena,
        &[
            mul(arena, &[cos(arena, x), cos(arena, y)]),
            neg(arena, mul(arena, &[sin(arena, x), sin(arena, y)])),
        ],
    );
    let doubled = mul(
        arena,
        &[
            sin(arena, mul(arena, &[int(arena, 2), x])),
            pow(
                arena,
                mul(arena, &[int(arena, 2), cos(arena, x)]),
                int(arena, -1),
            ),
        ],
    );
    let nested = add(arena, &[pythag, sec_tan, cos_add, doubled]);
    let secs = time(200, || {
        let _ = fu(arena, nested);
    });
    report("nested identities (4 terms)", 200, secs, "fu");
    let secs = time(50, || {
        let _ = trigsimp(arena, nested);
    });
    report("nested identities (4 terms)", 50, secs, "trigsimp");
    let _ = rat(arena, 1, 2);
}

fn algebra_bench(arena: &Arena, x: ExprId, y: ExprId) {
    println!("== expand + cancel on multivariate rationals ==");
    let squares = mul(
        arena,
        &[
            add(arena, &[powi(arena, x, 2), neg(arena, powi(arena, y, 2))]),
            pow(arena, add(arena, &[x, neg(arena, y)]), int(arena, -1)),
        ],
    );
    let secs = time(200, || {
        let _ = expand(arena, squares);
    });
    report("expand (x^2-y^2)/(x-y)", 200, secs, "expand");
    let secs = time(100, || {
        let _ = cancel(arena, squares);
    });
    report("cancel (x^2-y^2)/(x-y)", 100, secs, "cancel");

    let cubes = mul(
        arena,
        &[
            add(arena, &[powi(arena, x, 3), neg(arena, powi(arena, y, 3))]),
            pow(arena, add(arena, &[x, neg(arena, y)]), int(arena, -1)),
        ],
    );
    let secs = time(50, || {
        let _ = cancel(arena, cubes);
    });
    report("cancel (x^3-y^3)/(x-y)", 50, secs, "cancel");

    let z = sym(arena, "z");
    let big_num = mul(
        arena,
        &[
            powi(arena, add(arena, &[x, y, z]), 3),
            add(arena, &[powi(arena, x, 2), neg(arena, powi(arena, y, 2))]),
        ],
    );
    let big = mul(
        arena,
        &[
            big_num,
            pow(
                arena,
                mul(
                    arena,
                    &[add(arena, &[x, neg(arena, y)]), add(arena, &[x, y, z])],
                ),
                int(arena, -1),
            ),
        ],
    );
    let secs = time(20, || {
        let _ = cancel(arena, big);
    });
    report("cancel 3-var rational (deg 5)", 20, secs, "cancel");
}

fn ac_bench(arena: &Arena) {
    println!("== AC pattern replacement on a 1,000-term sum ==");
    let mut terms = Vec::with_capacity(1000);
    for i in 0..1000 {
        let s = sym(arena, &format!("t{i}"));
        terms.push(mul(arena, &[int(arena, i as i64 + 1), s]));
    }
    let sum = add(arena, &terms);
    let pat = Pattern::add(vec![Pattern::wild(0), Pattern::wild(1)]);
    let secs = time(20, || {
        let _ = replace_all(
            arena,
            RegionKind::Scratch,
            sum,
            &pat,
            |arena, region, binds| arena.mul(region, &[binds[0].1, binds[1].1]),
            1,
        );
    });
    report("replace_all 2-wild / 1000 terms", 20, secs, "one round");

    let mut probe_terms = Vec::with_capacity(1000);
    for i in 0..1000 {
        probe_terms.push(sym(arena, &format!("p{i}")));
    }
    let probe_sum = add(arena, &probe_terms);
    let p3 = Pattern::add(vec![Pattern::wild(0), Pattern::wild(1), Pattern::wild(2)]);
    let t0 = Instant::now();
    let mut hits = 0usize;
    for _ in 0..20 {
        if match_pattern(arena, &p3, probe_sum, DEFAULT_MAX_STEPS).is_some() {
            hits += 1;
        }
    }
    let secs = t0.elapsed().as_secs_f64();
    report(
        "3-wild match / 1000 terms",
        20,
        secs,
        &format!("hits {hits}"),
    );
}

fn jacobian_bench(arena: &Arena) {
    println!("== Symbolic Jacobian construction + zym-jit compilation ==");
    let names = ["a", "b", "c", "d", "e"];
    let vars: Vec<SymbolId> = names.iter().map(|n| arena.symbol(n)).collect();
    let xs: Vec<ExprId> = names.iter().map(|n| sym(arena, n)).collect();
    let (a, b, c, d, e) = (xs[0], xs[1], xs[2], xs[3], xs[4]);
    let f1 = add(
        arena,
        &[
            mul(arena, &[a, b]),
            sin(arena, mul(arena, &[a, c])),
            fun(arena, FunKind::Exp, mul(arena, &[rat(arena, 3, 10), d])),
            powi(arena, c, 3),
        ],
    );
    let f2 = add(
        arena,
        &[
            fun(arena, FunKind::Log, add(arena, &[e, int(arena, 3)])),
            fun(arena, FunKind::Tanh, add(arena, &[a, e])),
            mul(arena, &[b, powi(arena, d, 2)]),
        ],
    );
    let exprs = [f1, f2];

    let t0 = Instant::now();
    let mut jac = Vec::new();
    for _ in 0..20 {
        jac = jacobian(arena, &exprs, &vars);
    }
    report(
        "jacobian 2x5 (explicit stack)",
        20,
        t0.elapsed().as_secs_f64(),
        &format!("{} entries", jac.iter().map(|r| r.len()).sum::<usize>()),
    );

    let flat: Vec<ExprId> = jac.iter().flat_map(|r| r.iter().copied()).collect();
    let t0 = Instant::now();
    let mut instrs = 0usize;
    for _ in 0..20 {
        let compiled = zym_jit::CompiledProgram::compile(
            arena,
            &xs,
            &flat,
            zym_jit::CompileOptions::default(),
        )
        .expect("compile jacobian");
        instrs = compiled.program().instrs.len();
    }
    report(
        "jacobian -> CompiledProgram",
        20,
        t0.elapsed().as_secs_f64(),
        &format!("{instrs} instrs"),
    );
}

/// Phase 4.5 corpus: a deterministic mix of ground folds, monotonic table
/// rules, inverse pairs and untouched control expressions.
fn phase45_corpus(arena: &Arena, x: ExprId, y: ExprId) -> Vec<ExprId> {
    let mut out = Vec::new();
    let one = int(arena, 1);
    let sinx = sin(arena, x);
    let cosx = cos(arena, x);
    let tanx = fun(arena, FunKind::Tan, x);
    let expx = fun(arena, FunKind::Exp, x);
    let logx = fun(arena, FunKind::Log, x);
    let coshx = fun(arena, FunKind::Cosh, x);
    let sinhx = fun(arena, FunKind::Sinh, x);

    out.push(add(arena, &[powi(arena, sinx, 2), powi(arena, cosx, 2)]));
    out.push(add(arena, &[one, neg(arena, powi(arena, sinx, 2))]));
    out.push(add(arena, &[one, powi(arena, tanx, 2)]));
    out.push(add(
        arena,
        &[
            powi(arena, fun(arena, FunKind::Sec, x), 2),
            neg(arena, powi(arena, tanx, 2)),
        ],
    ));
    out.push(add(
        arena,
        &[powi(arena, coshx, 2), neg(arena, powi(arena, sinhx, 2))],
    ));
    out.push(mul(arena, &[int(arena, 2), sinhx, coshx]));
    out.push(fun(arena, FunKind::Exp, logx));
    out.push(fun(arena, FunKind::Log, expx));
    out.push(fun(arena, FunKind::Tan, fun(arena, FunKind::Atan, x)));
    out.push(fun(arena, FunKind::Sqrt, powi(arena, x, 2)));
    out.push(fun(
        arena,
        FunKind::Abs,
        neg(arena, mul(arena, &[int(arena, 3), sinx])),
    ));
    out.push(fun(
        arena,
        FunKind::Sqrt,
        powi(arena, fun(arena, FunKind::Sin, x), 2),
    ));
    out.push(fun(arena, FunKind::Sqrt, int(arena, 4)));
    // Control expressions: nothing should fire, exercising the gates.
    out.push(add(
        arena,
        &[mul(arena, &[x, y]), sin(arena, add(arena, &[x, y]))],
    ));
    out.push(mul(
        arena,
        &[expx, fun(arena, FunKind::Sinh, add(arena, &[x, y]))],
    ));
    out
}

fn fast_bench(arena: &Arena, x: ExprId, y: ExprId) {
    println!("== Phase 4.5 monotonic Stage-1 ==");
    let corpus = phase45_corpus(arena, x, y);
    let full = RewriteConfig::fast();
    let l4 = RewriteConfig::fast().with_max_pattern_ops(4);
    let mut sink = ExprId::ZERO;
    let secs = time(200, || {
        for &e in &corpus {
            sink = simplify_fast_with_config(arena, e, full);
        }
    });
    report(
        "simplify_fast full table",
        200 * corpus.len() as u32,
        secs,
        &format!("sink {}", sink.0),
    );
    let secs = time(200, || {
        for &e in &corpus {
            sink = simplify_fast_with_config(arena, e, l4);
        }
    });
    report(
        "simplify_fast Lmax=4",
        200 * corpus.len() as u32,
        secs,
        &format!("sink {}", sink.0),
    );

    // Ground-cache path: repeated closed radicals and special values.
    let mut grounds = Vec::new();
    for k in 0..16 {
        let arg = int(arena, (k + 1) * (k + 1));
        grounds.push(fun(arena, FunKind::Sqrt, arg));
    }
    let secs = time(500, || {
        for &e in &grounds {
            sink = simplify_fast(arena, e);
        }
    });
    report(
        "simplify_fast ground cache",
        500 * grounds.len() as u32,
        secs,
        &format!("sink {}", sink.0),
    );
}

fn skeleton_cache_bench(arena: &Arena) {
    use zym_jit::{CompileOptions, CompiledProgram, SkeletonCache};

    println!("== zym-jit skeleton cache ==");
    let x = sym(arena, "x");
    let y = sym(arena, "y");
    let n = 1_000usize;
    let mut exprs = Vec::with_capacity(n);
    let mut inputs = Vec::with_capacity(n);
    for i in 0..n {
        let c = int(arena, (i as i64 % 97) + 2);
        let d = int(arena, (i as i64 % 89) + 3);
        let e = add(
            arena,
            &[
                mul(
                    arena,
                    &[
                        c,
                        sin(arena, mul(arena, &[int(arena, ((i % 5) + 1) as i64), x])),
                    ],
                ),
                mul(arena, &[d, fun(arena, FunKind::Exp, y)]),
            ],
        );
        exprs.push(e);
        inputs.push((x, y));
    }

    let t0 = Instant::now();
    let mut instrs = 0usize;
    for (i, &e) in exprs.iter().enumerate() {
        let (x, y) = inputs[i];
        let compiled = CompiledProgram::compile(arena, &[x, y], &[e], CompileOptions::default())
            .expect("fresh skeleton compile");
        instrs = compiled.program().instrs.len();
    }
    report(
        "fresh compile (1,000)",
        n as u32,
        t0.elapsed().as_secs_f64(),
        &format!("{instrs} instrs"),
    );

    let mut cache = SkeletonCache::new();
    let t0 = Instant::now();
    for (i, &e) in exprs.iter().enumerate() {
        let (x, y) = inputs[i];
        let compiled = cache
            .compile(arena, &[x, y], &[e], CompileOptions::default())
            .expect("cached skeleton compile");
        instrs = compiled.program().instrs.len();
    }
    report(
        "SkeletonCache (1,000)",
        n as u32,
        t0.elapsed().as_secs_f64(),
        &format!(
            "hits {} misses {} instrs {}",
            cache.cache_hits(),
            cache.cache_misses(),
            instrs
        ),
    );
}

fn main() {
    println!("Zym Phase 4B/4.5 — symbolic rules, Fu trig, algebra and solver routing");
    println!();
    let arena = Arena::new(64);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    trig_bench(&arena, x, y);
    println!();
    algebra_bench(&arena, x, y);
    println!();
    ac_bench(&arena);
    println!();
    jacobian_bench(&arena);
    println!();
    fast_bench(&arena, x, y);
    println!();
    skeleton_cache_bench(&arena);
}
