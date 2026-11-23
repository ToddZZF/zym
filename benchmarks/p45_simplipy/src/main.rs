//! Head-to-head: `zym-rules` Stage-1 vs SimpliPy's Rust engine on the same
//! exact random corpus.
//!
//! ```text
//! cargo run --release -- --engine zym --n 2000
//! cargo run --release -- --engine simplipy --n 2000
//! ```
//!
//! Each process prints per-expression mean/median wall time, strict
//! simplification %, bloat %, failures, and process RSS (`VmRSS`).

use std::env;
use std::time::Instant;

use zym_core::{Arena, ExprId, FunKind, RegionKind};
use zym_rules::{simplify, simplify_fast, simplify_fast_with_config, MeasureMode, RewriteConfig};

// ----------------------------------------------------------------------
// Corpus
// ----------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Ast {
    Var(u8),
    Int(i64),
    Rat(i64, i64),
    Add(Box<Ast>, Box<Ast>),
    Mul(Box<Ast>, Box<Ast>),
    Pow(Box<Ast>, Box<Ast>),
    Fun(FunKind, Box<Ast>),
}

const FUNS: [FunKind; 11] = [
    FunKind::Sin,
    FunKind::Cos,
    FunKind::Tan,
    FunKind::Exp,
    FunKind::Log,
    FunKind::Abs,
    FunKind::Sinh,
    FunKind::Cosh,
    FunKind::Tanh,
    FunKind::Asin,
    FunKind::Atan,
];

fn fun_token(kind: FunKind) -> &'static str {
    match kind {
        FunKind::Sin => "sin",
        FunKind::Cos => "cos",
        FunKind::Tan => "tan",
        FunKind::Exp => "exp",
        FunKind::Log => "log",
        FunKind::Abs => "abs",
        FunKind::Sinh => "sinh",
        FunKind::Cosh => "cosh",
        FunKind::Tanh => "tanh",
        FunKind::Asin => "asin",
        FunKind::Atan => "atan",
        _ => unreachable!(),
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn gen(rng: &mut Rng, depth: u32) -> Ast {
    if depth == 0 || rng.pick(100) < 16 {
        return match rng.pick(4) {
            0 => Ast::Var(rng.pick(3) as u8),
            1 => Ast::Int([-2, -1, 1, 2, 3][rng.pick(5)]),
            2 => Ast::Rat(1, 2),
            _ => Ast::Rat(2, 3),
        };
    }
    match rng.pick(100) {
        0..=31 => Ast::Add(
            Box::new(gen(rng, depth - 1)),
            Box::new(gen(rng, depth - 1)),
        ),
        32..=63 => Ast::Mul(
            Box::new(gen(rng, depth - 1)),
            Box::new(gen(rng, depth - 1)),
        ),
        64..=78 => {
            let base = gen(rng, depth - 1);
            let exp = Ast::Int([-2, -1, 2, 3][rng.pick(4)]);
            // Avoid the undefined 0^negative node in both systems.
            if matches!(base, Ast::Int(0)) && matches!(exp, Ast::Int(e) if e < 0) {
                Ast::Pow(Box::new(base), Box::new(Ast::Int(2)))
            } else {
                Ast::Pow(Box::new(base), Box::new(exp))
            }
        }
        _ => Ast::Fun(
            FUNS[rng.pick(FUNS.len())],
            Box::new(gen(rng, depth - 1)),
        ),
    }
}

fn render_prefix(ast: &Ast, out: &mut Vec<String>) {
    match ast {
        Ast::Var(i) => out.push(format!("x{i}")),
        Ast::Int(v) => out.push(v.to_string()),
        Ast::Rat(n, d) => out.push(format!("{n}/{d}")),
        Ast::Add(a, b) => {
            out.push("+".into());
            render_prefix(a, out);
            render_prefix(b, out);
        }
        Ast::Mul(a, b) => {
            out.push("*".into());
            render_prefix(a, out);
            render_prefix(b, out);
        }
        Ast::Pow(a, b) => {
            out.push("pow".into());
            render_prefix(a, out);
            render_prefix(b, out);
        }
        Ast::Fun(k, a) => {
            out.push(fun_token(*k).into());
            render_prefix(a, out);
        }
    }
}

fn build_zym(arena: &Arena, ast: &Ast) -> ExprId {
    let r = RegionKind::Base;
    match ast {
        Ast::Var(i) => arena.intern_sym(r, arena.symbol(&format!("x{i}"))),
        Ast::Int(v) => arena.int(r, *v),
        Ast::Rat(n, d) => arena.rat(r, *n, *d),
        Ast::Add(a, b) => {
            let a = build_zym(arena, a);
            let b = build_zym(arena, b);
            arena.add(r, &[a, b])
        }
        Ast::Mul(a, b) => {
            let a = build_zym(arena, a);
            let b = build_zym(arena, b);
            arena.mul(r, &[a, b])
        }
        Ast::Pow(a, b) => {
            let a = build_zym(arena, a);
            let b = build_zym(arena, b);
            arena.pow(r, a, b)
        }
        Ast::Fun(k, a) => {
            let a = build_zym(arena, a);
            arena.fun(r, *k, &[a])
        }
    }
}

fn zym_tokens(arena: &Arena, id: ExprId) -> usize {
    1 + arena
        .children_of(id)
        .iter()
        .map(|&c| zym_tokens(arena, c))
        .sum::<usize>()
}

fn rss_kb() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

fn stats(mut times: Vec<f64>) -> (f64, f64) {
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    let median = times[times.len() / 2];
    (mean, median)
}

struct Metrics {
    total: usize,
    strict: usize,
    bloat: usize,
    failed: usize,
    in_tokens: usize,
    out_tokens: usize,
}

fn report(label: &str, m: &Metrics, times: Vec<f64>, elapsed: f64, rss0: Option<u64>, rss1: Option<u64>) {
    let (mean, median) = stats(times);
    let total = m.total.max(1);
    println!(
        "{label:<22} total {:>8.2} ms | mean {:>7.2} us | median {:>7.2} us | strict {:>6.2}% | bloat {:>5.2}% | failed {} | tokens {} -> {} | RSS {} -> {} MB",
        elapsed * 1e3,
        mean * 1e6,
        median * 1e6,
        100.0 * m.strict as f64 / total as f64,
        100.0 * m.bloat as f64 / total as f64,
        m.failed,
        m.in_tokens,
        m.out_tokens,
        rss0.map(|v| v / 1024).unwrap_or(0),
        rss1.map(|v| v / 1024).unwrap_or(0),
    );
}

fn main() {
    let mut engine = String::from("zym");
    let mut n = 2_000usize;
    let mut seed = 0xD15C_0BEE_2026u64;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--engine" => engine = args.next().unwrap_or(engine),
            "--n" => n = args.next().and_then(|v| v.parse().ok()).unwrap_or(n),
            "--seed" => seed = args.next().and_then(|v| v.parse().ok()).unwrap_or(seed),
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
    }

    let mut rng = Rng(seed | 1);
    let corpus: Vec<Ast> = (0..n).map(|_| gen(&mut rng, 4)).collect();
    let rss_start = rss_kb();

    match engine.as_str() {
        "zym" => run_zym(&corpus, rss_start),
        "simplipy" => run_simplipy(&corpus, rss_start),
        other => {
            eprintln!("unknown engine {other} (zym|simplipy)");
            std::process::exit(2);
        }
    }
}

fn run_zym(corpus: &[Ast], rss_start: Option<u64>) {
    let arena = Arena::new(256);
    let rss_init = rss_kb();

    // Warm the interner and the static rule database.
    let _ = simplify_fast(&arena, build_zym(&arena, &corpus[0]));

    let mut fast_full = Metrics {
        total: corpus.len(),
        strict: 0,
        bloat: 0,
        failed: 0,
        in_tokens: 0,
        out_tokens: 0,
    };
    let mut fast_l4 = Metrics {
        total: corpus.len(),
        strict: 0,
        bloat: 0,
        failed: 0,
        in_tokens: 0,
        out_tokens: 0,
    };
    let mut full = Metrics {
        total: corpus.len(),
        strict: 0,
        bloat: 0,
        failed: 0,
        in_tokens: 0,
        out_tokens: 0,
    };
    let mut t_full = Vec::with_capacity(corpus.len());
    let mut t_l4 = Vec::with_capacity(corpus.len());
    let mut t_simplify = Vec::with_capacity(corpus.len());
    let l4 = RewriteConfig::fast().with_max_pattern_ops(4);

    let start_full = Instant::now();
    for ast in corpus {
        let mut raw = Vec::new();
        render_prefix(ast, &mut raw);
        let before = raw.len();
        let expr = build_zym(&arena, ast);
        let t = Instant::now();
        let out = simplify_fast(&arena, expr);
        t_full.push(t.elapsed().as_secs_f64());
        let after = zym_tokens(&arena, out);
        fast_full.in_tokens += before;
        fast_full.out_tokens += after;
        match after.cmp(&before) {
            std::cmp::Ordering::Less => fast_full.strict += 1,
            std::cmp::Ordering::Greater => fast_full.bloat += 1,
            _ => {}
        }
        assert!(MeasureMode::Ops.cost(&arena, out) <= MeasureMode::Ops.cost(&arena, expr));
    }
    let elapsed_full = start_full.elapsed().as_secs_f64();

    let start_l4 = Instant::now();
    for ast in corpus {
        let mut raw = Vec::new();
        render_prefix(ast, &mut raw);
        let before = raw.len();
        let expr = build_zym(&arena, ast);
        let t = Instant::now();
        let out = simplify_fast_with_config(&arena, expr, l4);
        t_l4.push(t.elapsed().as_secs_f64());
        let after = zym_tokens(&arena, out);
        fast_l4.in_tokens += before;
        fast_l4.out_tokens += after;
        match after.cmp(&before) {
            std::cmp::Ordering::Less => fast_l4.strict += 1,
            std::cmp::Ordering::Greater => fast_l4.bloat += 1,
            _ => {}
        }
    }
    let elapsed_l4 = start_l4.elapsed().as_secs_f64();

    let start_simplify = Instant::now();
    for ast in corpus {
        let mut raw = Vec::new();
        render_prefix(ast, &mut raw);
        let before = raw.len();
        let expr = build_zym(&arena, ast);
        let t = Instant::now();
        let out = simplify(&arena, expr);
        t_simplify.push(t.elapsed().as_secs_f64());
        let after = zym_tokens(&arena, out);
        full.in_tokens += before;
        full.out_tokens += after;
        match after.cmp(&before) {
            std::cmp::Ordering::Less => full.strict += 1,
            std::cmp::Ordering::Greater => full.bloat += 1,
            std::cmp::Ordering::Equal => {}
        }
    }
    let elapsed_simplify = start_simplify.elapsed().as_secs_f64();

    let rss_end = rss_kb();
    println!("engine: zym-rules (n = {})", corpus.len());
    report("simplify_fast full", &fast_full, t_full, elapsed_full, rss_init, rss_end);
    report("simplify_fast Lmax=4", &fast_l4, t_l4, elapsed_l4, rss_init, rss_end);
    report("simplify", &full, t_simplify, elapsed_simplify, rss_init, rss_end);
    println!(
        "RSS start {} MB, after table/interner {} MB, after corpus {} MB",
        rss_start.map(|v| v / 1024).unwrap_or(0),
        rss_init.map(|v| v / 1024).unwrap_or(0),
        rss_end.map(|v| v / 1024).unwrap_or(0),
    );
}

fn run_simplipy(corpus: &[Ast], rss_start: Option<u64>) {
    use _core::engine::{AcForm, Engine, RuleMode};

    let engine = Engine::from_paths(
        "/home/todd/Code/simplipy/assets/engines/acj-4/config.yaml",
        "/home/todd/Code/simplipy/assets/engines/acj-4/rules.json",
    )
    .expect("SimpliPy engine assets");
    let rss_init = rss_kb();

    let mut m = Metrics {
        total: corpus.len(),
        strict: 0,
        bloat: 0,
        failed: 0,
        in_tokens: 0,
        out_tokens: 0,
    };
    let mut times = Vec::with_capacity(corpus.len());
    let start = Instant::now();
    for ast in corpus {
        let mut tokens = Vec::new();
        render_prefix(ast, &mut tokens);
        let before = tokens.len();
        let t = Instant::now();
        let out = engine.ac_simplify_proj(&tokens, 5, RuleMode::Default, AcForm::Explicit);
        times.push(t.elapsed().as_secs_f64());
        m.in_tokens += before;
        match out {
            Some(output) => {
                let after = output.len();
                m.out_tokens += after;
                match after.cmp(&before) {
                    std::cmp::Ordering::Less => m.strict += 1,
                    std::cmp::Ordering::Greater => m.bloat += 1,
                    _ => {}
                }
            }
            None => m.failed += 1,
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    let rss_end = rss_kb();
    println!("engine: simplipy-core Default mode (n = {})", corpus.len());
    report("ac_simplify", &m, times, elapsed, rss_init, rss_end);
    println!(
        "RSS start {} MB, after engine/assets {} MB, after corpus {} MB",
        rss_start.map(|v| v / 1024).unwrap_or(0),
        rss_init.map(|v| v / 1024).unwrap_or(0),
        rss_end.map(|v| v / 1024).unwrap_or(0),
    );
}
