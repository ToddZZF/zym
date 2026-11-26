//! SimpliPy leg of the Phase-5D3 full-landscape cross-library benchmark.
//!
//! Clean-room black box: this harness links the *published* `simplipy-core` crate
//! (lib name `_core`) and touches nothing but its public `Engine` API. No zym crate
//! is linked; no simplipy source is copied into the zym tree.
//!
//! Families in scope for this leg (the Phase-5D3 plan):
//!   * `simplify_fast_10k` — measured (`Engine::ac_simplify_proj` over the shared corpus).
//!   * `rules_expand`, `rules_cancel`, `rules_apart`, `rules_together`,
//!     `rules_factor_expr`, `diff_nested`, `jacobian_5var`, `trig_morrie` — explicit
//!     skips: simplipy-core exposes no such entry point (it is a simplifier, not a
//!     general-purpose CAS rewrite suite).
//!
//! Output: JSONL on stdout only, one record per line, in the schema shared with
//! `examples/cross_bench.rs`:
//!   timing : {"lib","case","params","reps","min_ms","median_ms","max_ms","checksum","note"}
//!   skip   : {"lib","case","params","skipped"}
//! Diagnostics go to stderr so a stdout capture stays pure JSONL.
//!
//! Usage:
//!   ./run [--only-case <family>[,<family>...]] [--only <substr>] [--tag <tag>] [--reps <n>]
//!         [--reps-scale <f>] [--lib <tag>] [--corpus-path <file>] [--engine-dir <dir>]
//!         [--write-corpus] [--check-passes]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

// ---------------------------------------------------------------------------
// Corpus generator
//
// This is the generator of `benchmarks/p45_simplipy/src/main.rs` (zym's own harness),
// instantiated with the Phase-5D3 parameters fixed by the contract: one sequential
// SplitMix64 stream, seed 0x5EED5EED, depth 6, 10,000 expressions. The draw order is
// preserved exactly (short-circuit on depth==0, left-to-right recursion), because the
// corpus is defined by the stream, not by the shapes.
// ---------------------------------------------------------------------------

const SEED: u64 = 0x5EED_5EED;
const DEPTH: u32 = 6;
const N_EXPRS: usize = 10_000;

const FUNS: [&str; 11] = [
    "sin", "cos", "tan", "exp", "log", "abs", "sinh", "cosh", "tanh", "asin", "atan",
];

#[derive(Clone, Debug)]
enum Ast {
    Var(u8),
    Int(i64),
    Rat(i64, i64),
    Add(Box<Ast>, Box<Ast>),
    Mul(Box<Ast>, Box<Ast>),
    Pow(Box<Ast>, Box<Ast>),
    Fun(usize, Box<Ast>),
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
    // `depth == 0` short-circuits BEFORE the pick, exactly as in main.rs.
    if depth == 0 || rng.pick(100) < 16 {
        return match rng.pick(4) {
            0 => Ast::Var(rng.pick(3) as u8),
            1 => Ast::Int([-2, -1, 1, 2, 3][rng.pick(5)]),
            2 => Ast::Rat(1, 2),
            _ => Ast::Rat(2, 3),
        };
    }
    match rng.pick(100) {
        0..=31 => {
            let a = gen(rng, depth - 1);
            let b = gen(rng, depth - 1);
            Ast::Add(Box::new(a), Box::new(b))
        }
        32..=63 => {
            let a = gen(rng, depth - 1);
            let b = gen(rng, depth - 1);
            Ast::Mul(Box::new(a), Box::new(b))
        }
        64..=78 => {
            let base = gen(rng, depth - 1);
            let exp = Ast::Int([-2, -1, 2, 3][rng.pick(4)]);
            // The undefined 0^negative node is guarded in main.rs; a leaf Int is never
            // 0 there, so this arm reproduces it verbatim and never fires.
            if matches!(base, Ast::Int(0)) && matches!(exp, Ast::Int(e) if e < 0) {
                Ast::Pow(Box::new(base), Box::new(Ast::Int(2)))
            } else {
                Ast::Pow(Box::new(base), Box::new(exp))
            }
        }
        _ => {
            let f = rng.pick(FUNS.len());
            Ast::Fun(f, Box::new(gen(rng, depth - 1)))
        }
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
            out.push(FUNS[*k].into());
            render_prefix(a, out);
        }
    }
}

/// The corpus, both as per-expression token vectors (the engine input) and as the
/// exact bytes of the shared fixture file.
///
/// Fixture convention: the shared `corpus/simplify_10k.txt` renders the prefix token
/// stream **one token per line**, so the file bytes are exactly the bytes the contract
/// hashes ("FNV-1a 64 of every rendered prefix line including its newline"). That file
/// is the fixture the zym leg parses, so this harness verifies its own independent
/// generation against it byte-for-byte instead of writing a second convention over it.
struct Corpus {
    exprs: Vec<Vec<String>>,
    /// FNV-1a 64 over the payload, 16 lowercase hex digits — the `corpus=` key.
    digest: u64,
    payload: Vec<u8>,
    token_count: usize,
}

impl Corpus {
    fn render() -> Corpus {
        let mut rng = Rng(SEED | 1); // main.rs feeds `seed | 1`; 0x5EED5EED is already odd.
        let mut exprs: Vec<Vec<String>> = Vec::with_capacity(N_EXPRS);
        let mut payload: Vec<u8> = Vec::with_capacity(720_000);
        let mut token_count = 0usize;
        for _ in 0..N_EXPRS {
            let ast = gen(&mut rng, DEPTH);
            let mut toks = Vec::new();
            render_prefix(&ast, &mut toks);
            for t in &toks {
                payload.extend_from_slice(t.as_bytes());
                payload.push(b'\n');
            }
            token_count += toks.len();
            exprs.push(toks);
        }
        let digest = fnv1a64(&payload);
        Corpus { exprs, digest, payload, token_count }
    }
}

// ---------------------------------------------------------------------------
// FNV-1a 64
// ---------------------------------------------------------------------------

const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

// ---------------------------------------------------------------------------
// JSONL emission (same key order and number format as examples/cross_bench.rs)
// ---------------------------------------------------------------------------

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn emit_skip(tag: &str, case: &str, params: &str, reason: &str) {
    println!(
        "{{\"lib\":\"{}\",\"case\":\"{}\",\"params\":{},\"skipped\":\"{}\"}}",
        json_escape(tag),
        case,
        params,
        json_escape(reason)
    );
}

fn emit(tag: &str, case: &str, params: &str, mut times: Vec<f64>, checksum: &str, note: &str) {
    let reps = times.len();
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let min = times[0];
    let median = times[reps / 2];
    let max = times[reps - 1];
    println!(
        "{{\"lib\":\"{}\",\"case\":\"{}\",\"params\":{},\"reps\":{},\"min_ms\":{:.6},\"median_ms\":{:.6},\"max_ms\":{:.6},\"checksum\":\"{}\",\"note\":\"{}\"}}",
        json_escape(tag),
        case,
        params,
        reps,
        min,
        median,
        max,
        json_escape(checksum),
        json_escape(note)
    );
}

// ---------------------------------------------------------------------------
// Case: simplify_fast_10k
// ---------------------------------------------------------------------------

const CASE_10K: &str = "simplify_fast_10k";
/// Params of the one `simplify_fast_10k` record, byte-identical to zym's
/// (`examples/cross_bench.rs`: `const PARAMS: &str = "{\"variant\":\"splitmix64_d6\"}"`).
const PARAMS_10K: &str = "{\"variant\":\"splitmix64_d6\"}";
/// simplipy's own FFI default for `ac_simplify` (`max_passes=48`); the pass loop stops
/// early at the fixpoint, so this is the library's documented default, not a tuning knob.
const MAX_PASSES: usize = 48;
const DEFAULT_ENGINE_DIR: &str = "/home/todd/Code/simplipy/assets/engines/acj-4";

fn corpus_file_path() -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    here.parent()
        .map(|p| p.join("corpus"))
        .unwrap_or_else(|| here.clone())
        .join("simplify_10k.txt")
}

/// One full pass over the corpus. Returns `(processed, nodes)`.
fn sweep(engine: &_core::Engine, corpus: &Corpus, passes: usize) -> (usize, usize) {
    let mut processed = 0usize;
    let mut nodes = 0usize;
    for toks in &corpus.exprs {
        let out = engine.ac_simplify_proj(
            toks,
            passes,
            _core::engine::RuleMode::Default,
            _core::engine::AcForm::Explicit,
        );
        match out {
            Some(o) => {
                processed += 1;
                nodes += o.len();
            }
            None => {}
        }
    }
    (processed, nodes)
}

fn run_simplify_fast_10k(
    tag: &str,
    corpus: &Corpus,
    reps: usize,
    passes: usize,
    engine_dir: &Path,
    check_passes: bool,
) {
    let cfg = engine_dir.join("config.yaml");
    let rules = engine_dir.join("rules.json");
    let engine = match _core::Engine::from_paths(
        cfg.to_str().unwrap_or_default(),
        rules.to_str().unwrap_or_default(),
    ) {
        Ok(e) => e,
        Err(e) => {
            emit_skip(
                tag,
                CASE_10K,
                PARAMS_10K,
                &format!(
                    "simplipy-core Engine::from_paths({}) failed: {e}",
                    engine_dir.display()
                ),
            );
            return;
        }
    };

    // Untimed warm-up: one full pass over the corpus.
    let warm = sweep(&engine, corpus, passes);
    eprintln!(
        "simplify_fast_10k: warm-up done (processed={}, nodes={})",
        warm.0, warm.1
    );

    if check_passes {
        // Honesty check on the pass bound: the library documents early exit at the
        // fixpoint, so the FFI default (48) and the p45 fast bound (5) must agree.
        let five = sweep(&engine, corpus, 5);
        let mut same = five == warm;
        for (i, toks) in corpus.exprs.iter().enumerate() {
            let a = engine.ac_simplify_proj(
                toks,
                5,
                _core::engine::RuleMode::Default,
                _core::engine::AcForm::Explicit,
            );
            let b = engine.ac_simplify_proj(
                toks,
                passes,
                _core::engine::RuleMode::Default,
                _core::engine::AcForm::Explicit,
            );
            if a != b {
                eprintln!("--check-passes: expression {i} differs between 5 and {passes} passes");
                same = false;
                break;
            }
        }
        eprintln!(
            "--check-passes: max_passes=5 vs {passes}: {}",
            if same { "identical outputs" } else { "DIFFERENT outputs" }
        );
    }

    let mut times = Vec::with_capacity(reps);
    let mut last = warm;
    for _ in 0..reps {
        let t0 = Instant::now();
        last = sweep(&engine, corpus, passes);
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(&last);
    }

    let checksum = format!(
        "n={};ok={};corpus={:016x};nodes={}",
        corpus.exprs.len(),
        last.0,
        corpus.digest,
        last.1
    );
    emit(
        tag,
        CASE_10K,
        PARAMS_10K,
        times,
        &checksum,
        "SimpliPy ac_simplify (acj-4, RuleMode::Default, AcForm::Explicit) over the shared 10k corpus",
    );
}

/// Verify the shared corpus fixture against this harness's own generation of it.
/// Never clobbers a file another leg owns: a mismatch is reported, not overwritten.
fn check_corpus_file(path: &Path, corpus: &Corpus) {
    match fs::read(path) {
        Ok(existing) => {
            if existing == corpus.payload {
                eprintln!(
                    "corpus: {} matches this harness's generator byte-for-byte \
                     (tokens={}, bytes={}, digest={:016x})",
                    path.display(),
                    corpus.token_count,
                    corpus.payload.len(),
                    fnv1a64(&existing)
                );
            } else {
                eprintln!(
                    "corpus: WARNING {} DIFFERS from this harness's generator \
                     (file bytes={}, file digest={:016x}, generated bytes={}, generated digest={:016x}); \
                     the file was left untouched and the generated stream is used",
                    path.display(),
                    existing.len(),
                    fnv1a64(&existing),
                    corpus.payload.len(),
                    corpus.digest
                );
            }
        }
        Err(e) => {
            eprintln!(
                "corpus: {} is not readable ({e}); writing this harness's generation \
                 (tokens={}, bytes={}, digest={:016x})",
                path.display(),
                corpus.token_count,
                corpus.payload.len(),
                corpus.digest
            );
            if let Some(dir) = path.parent() {
                let _ = fs::create_dir_all(dir);
            }
            if let Err(e) = fs::write(path, &corpus.payload) {
                eprintln!("corpus: write to {} failed: {e}", path.display());
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Domain-E families this library cannot express: one honest skip per params object,
// value for value, so the skip groups with the legs that do implement the family.
// ---------------------------------------------------------------------------

struct SkipCase {
    case: &'static str,
    params: &'static str,
    reason: &'static str,
}

const SKIP_CASES: &[SkipCase] = &[
    SkipCase {
        case: "rules_expand",
        params: "{\"d\":8,\"vars\":4}",
        reason: "simplipy-core has no expand() entry point; its public API is ac_simplify plus notation conversion",
    },
    SkipCase {
        case: "rules_expand",
        params: "{\"d\":12,\"vars\":4}",
        reason: "simplipy-core has no expand() entry point; its public API is ac_simplify plus notation conversion",
    },
    SkipCase {
        case: "rules_cancel",
        params: "{\"vars\":3,\"deg\":6}",
        reason: "simplipy-core has no cancel() entry point; its public API is ac_simplify plus notation conversion",
    },
    SkipCase {
        case: "rules_apart",
        params: "{\"variant\":\"a1\",\"p\":0}",
        reason: "simplipy-core has no apart()/partial-fraction entry point",
    },
    SkipCase {
        case: "rules_apart",
        params: "{\"variant\":\"a2\",\"p\":0}",
        reason: "simplipy-core has no apart()/partial-fraction entry point",
    },
    SkipCase {
        case: "rules_together",
        params: "{\"variant\":\"four_terms\",\"p\":0}",
        reason: "simplipy-core has no together() entry point; its public API is ac_simplify plus notation conversion",
    },
    SkipCase {
        case: "rules_factor_expr",
        params: "{\"variant\":\"x12_minus_1\",\"p\":0}",
        reason: "simplipy-core has no factor() entry point; its public API is ac_simplify plus notation conversion",
    },
    SkipCase {
        case: "rules_factor_expr",
        params: "{\"variant\":\"xy_squared_diff\",\"p\":0}",
        reason: "simplipy-core has no factor() entry point; its public API is ac_simplify plus notation conversion",
    },
    SkipCase {
        case: "diff_nested",
        params: "{\"order\":1,\"var\":\"x\"}",
        reason: "simplipy-core has no differentiation entry point",
    },
    SkipCase {
        case: "diff_nested",
        params: "{\"order\":2,\"var\":\"x\"}",
        reason: "simplipy-core has no differentiation entry point",
    },
    SkipCase {
        case: "jacobian_5var",
        params: "{\"vars\":5,\"entries\":25}",
        reason: "simplipy-core has no differentiation/Jacobian entry point",
    },
    SkipCase {
        case: "trig_morrie",
        params: "{\"func\":\"fu\"}",
        reason: "simplipy-core has no fu entry point; the Engine only runs its learned AC rewrite set",
    },
    SkipCase {
        case: "trig_morrie",
        params: "{\"func\":\"trigsimp\"}",
        reason: "simplipy-core has no trigsimp entry point; the Engine only runs its learned AC rewrite set",
    },
];

// ---------------------------------------------------------------------------
// Driver
// ---------------------------------------------------------------------------

fn usage() -> &'static str {
    "usage: run [--only-case <family>[,<family>...]] [--only <substr>] [--tag <tag>] [--reps <n>]\n\
     \x20          [--reps-scale <f>] [--lib <tag>]\n\
     \x20          [--corpus-path <file>] [--engine-dir <dir>]\n\
     \x20          [--write-corpus] [--check-passes]"
}

/// Consume the argv slot after `arg` as its value; `i` is advanced past it.
fn take_value(args: &[String], i: &mut usize, arg: &str) -> Option<String> {
    if *i + 1 < args.len() {
        *i += 1;
        Some(args[*i].clone())
    } else {
        eprintln!("missing value for {arg}");
        None
    }
}

fn main() -> ExitCode {
    // `--only-case` is the exact-name filter fixed by the harness contract; `--only` is
    // run_python.py's legacy substring filter, kept so either driver style works.
    let mut only_exact: Option<Vec<String>> = None;
    let mut only_sub: Option<String> = None;
    let mut tag = String::from("simplipy");
    let mut reps: usize = 3;
    let mut reps_scale: f64 = 1.0;
    let mut engine_dir = PathBuf::from(
        env::var("SIMPLIPY_ENGINE_DIR").unwrap_or_else(|_| DEFAULT_ENGINE_DIR.to_string()),
    );
    let mut corpus_path = corpus_file_path();
    let mut write_corpus_only = false;
    let mut check_passes = false;

    let args: Vec<String> = env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].clone();
        match arg.as_str() {
            "--only-case" => {
                let Some(v) = take_value(&args, &mut i, &arg) else {
                    return ExitCode::from(2);
                };
                only_exact = Some(
                    v.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
            }
            "--only" => {
                let Some(v) = take_value(&args, &mut i, &arg) else {
                    return ExitCode::from(2);
                };
                only_sub = Some(v);
            }
            "--tag" | "--lib" => {
                let Some(v) = take_value(&args, &mut i, &arg) else {
                    return ExitCode::from(2);
                };
                tag = v;
            }
            "--reps-scale" => {
                let Some(v) = take_value(&args, &mut i, &arg) else {
                    return ExitCode::from(2);
                };
                match v.parse::<f64>() {
                    Ok(s) if s > 0.0 && s.is_finite() => reps_scale = s,
                    _ => {
                        eprintln!("--reps-scale expects a positive number, got {v:?}");
                        return ExitCode::from(2);
                    }
                }
            }
            "--reps" => {
                let Some(v) = take_value(&args, &mut i, &arg) else {
                    return ExitCode::from(2);
                };
                match v.parse::<usize>() {
                    Ok(n) if n >= 1 => reps = n,
                    _ => {
                        eprintln!("--reps expects a positive integer, got {v:?}");
                        return ExitCode::from(2);
                    }
                }
            }
            "--corpus-path" => {
                let Some(v) = take_value(&args, &mut i, &arg) else {
                    return ExitCode::from(2);
                };
                corpus_path = PathBuf::from(v);
            }
            "--engine-dir" => {
                let Some(v) = take_value(&args, &mut i, &arg) else {
                    return ExitCode::from(2);
                };
                engine_dir = PathBuf::from(v);
            }
            "--write-corpus" => write_corpus_only = true,
            "--check-passes" => check_passes = true,
            "-h" | "--help" => {
                eprintln!("{}", usage());
                return ExitCode::SUCCESS;
            }
            other => {
                // A campaign leg must not die on a flag it does not know (the driver is
                // shared by ten legs); warn on stderr and keep going.
                eprintln!("warning: ignoring unknown argument {other:?}\n{}", usage());
            }
        }
        i += 1;
    }

    let enabled = |case: &str| {
        if let Some(list) = &only_exact {
            return list.iter().any(|c| c == case);
        }
        if let Some(sub) = &only_sub {
            return case.contains(sub.as_str());
        }
        true
    };

    let reps = (((reps as f64) * reps_scale).round() as usize).max(1);

    // The corpus is only built when this leg has something to do with it.
    let need_corpus = write_corpus_only || enabled(CASE_10K);
    let corpus = if need_corpus {
        let c = Corpus::render();
        eprintln!(
            "corpus: generated {} expressions, {} tokens, {} bytes, digest={:016x}",
            c.exprs.len(),
            c.token_count,
            c.payload.len(),
            c.digest
        );
        Some(c)
    } else {
        None
    };

    if write_corpus_only {
        let c = corpus.as_ref().expect("corpus built");
        check_corpus_file(&corpus_path, c);
        return ExitCode::SUCCESS;
    }

    if enabled(CASE_10K) {
        let c = corpus.as_ref().expect("corpus built");
        check_corpus_file(&corpus_path, c);
        run_simplify_fast_10k(&tag, c, reps, MAX_PASSES, &engine_dir, check_passes);
    }

    for skip in SKIP_CASES {
        if enabled(skip.case) {
            emit_skip(&tag, skip.case, skip.params, skip.reason);
        }
    }

    ExitCode::SUCCESS
}
