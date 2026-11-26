//! Alkahest leg of the cross-library benchmark.
//!
//! Standalone workspace (`[workspace]` in Cargo.toml) with a path dependency on
//! `alkahest-cas`. It mirrors the fixtures, `params` objects and checksum keys
//! of `examples/cross_bench.rs` for the families the alkahest public API can
//! express:
//!
//!   rules_expand, rules_cancel, rules_apart, rules_together,
//!   rules_factor_expr, diff_nested, jacobian_5var, trig_morrie,
//!   jit_eval_medium, jit_eval_large_dag, simplify_fast_10k
//!
//! A family, variant or tier the API cannot express is emitted as an explicit
//! `{"skipped": "..."}` record with the API-level reason; nothing is silently
//! dropped.
//!
//! Timing policy is the one in the harness contract: one untimed warm-up, then
//! `reps` timed runs, min/median/max in the JSON line. The campaign driver runs
//! one fresh process per repetition and reports the minimum over processes.
//!
//! Usage:
//!   ./run --tag alkahest --only-case rules_expand
//!   ./run --only-case diff_nested,jit_eval_medium

use std::collections::HashSet;
use std::time::Instant;

use alkahest_cas::jit::{compile_with, expr_subgraph_size, CompileConfig, CompileTier};
use alkahest_cas::kernel::{Domain, ExprData, ExprId, ExprPool};
use alkahest_cas::{
    apart, cancel, diff, factor_multivariate_z, jacobian, simplify, simplify_expanded,
    simplify_trig, together, together_parts, MultiPoly, MultiPolyFactorization,
};

const LIBMARK: &str = "alkahest";
/// Shared input corpus for `simplify_fast_10k`, fixed by the benchmark contract.
const CORPUS_PATH: &str =
    "/home/todd/Code/zym/benchmarks/compare/harnesses/corpus/simplify_10k.txt";

// ----------------------------------------------------------------------
// CLI filters and JSON emission (same shape as examples/cross_bench.rs)
// ----------------------------------------------------------------------

fn arg(name: &str) -> Option<String> {
    std::env::args()
        .position(|a| a == name)
        .and_then(|i| std::env::args().nth(i + 1))
}

fn tag() -> String {
    arg("--tag").unwrap_or_else(|| LIBMARK.to_string())
}

fn only() -> Option<String> {
    arg("--only")
}

/// Exact case-name filter (`--only-case a,b,...`), applied alongside the
/// substring `--only` filter.
fn only_cases() -> Option<Vec<String>> {
    arg("--only-case").map(|s| {
        s.split(',')
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect()
    })
}

fn enabled(case: &str) -> bool {
    if let Some(names) = only_cases() {
        if !names.iter().any(|n| n == case) {
            return false;
        }
    }
    match only() {
        Some(f) => case.contains(f.as_str()),
        None => true,
    }
}

fn reps(base: usize) -> usize {
    let scale: f64 = arg("--reps-scale")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0);
    ((base as f64 * scale).round() as usize).max(1)
}

/// Exact `params` filter (`--only-param '<json>'`) for per-pair counting runs.
fn param_enabled(params: &str) -> bool {
    match arg("--only-param") {
        Some(p) => params == p,
        None => true,
    }
}

fn emit(case: &str, params: &str, n: usize, times: &mut [f64], checksum: &str, note: &str) {
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "{{\"lib\":\"{}\",\"case\":\"{}\",\"params\":{},\"reps\":{},\"min_ms\":{:.6},\"median_ms\":{:.6},\"max_ms\":{:.6},\"checksum\":\"{}\",\"note\":\"{}\"}}",
        tag(),
        case,
        params,
        n,
        times[0],
        times[times.len() / 2],
        times[times.len() - 1],
        checksum.replace('"', "'"),
        note.replace('"', "'")
    );
}

fn emit_skip(case: &str, params: &str, reason: &str) {
    if !param_enabled(params) {
        return;
    }
    println!(
        "{{\"lib\":\"{}\",\"case\":\"{}\",\"params\":{},\"skipped\":\"{}\"}}",
        tag(),
        case,
        params,
        reason.replace('"', "'")
    );
}

fn report<F, R, C>(case: &str, params: &str, base_reps: usize, mut f: F, checksum: C, note: &str)
where
    F: FnMut() -> R,
    C: FnOnce(&R) -> String,
{
    if !param_enabled(params) {
        return;
    }
    let n = reps(base_reps);
    let _ = f();
    let mut times = Vec::with_capacity(n);
    let mut last = f();
    for _ in 0..n {
        let t = Instant::now();
        last = f();
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(&last);
    }
    let sum = checksum(&last);
    emit(case, params, n, &mut times, &sum, note);
}

/// Times `f` (which fills `out`) without allocating the output buffer per
/// repetition.
fn report_eval<F>(case: &str, params: &str, base_reps: usize, out: &mut [f64], mut f: F, note: &str)
where
    F: FnMut(&mut [f64]),
{
    if !param_enabled(params) {
        return;
    }
    let n = reps(base_reps);
    f(out);
    let mut times = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        f(out);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let sum: f64 = out.iter().sum();
    let first = out.first().copied().unwrap_or(0.0);
    let last = out.last().copied().unwrap_or(0.0);
    emit(
        case,
        params,
        n,
        &mut times,
        &format!("s={sum:.12e};v0={first:.12e};vlast={last:.12e}"),
        note,
    );
}

// ----------------------------------------------------------------------
// Expression helpers (public ExprPool API only)
// ----------------------------------------------------------------------

fn esym(pool: &ExprPool, name: &str) -> ExprId {
    pool.symbol(name, Domain::Real)
}

fn eint(pool: &ExprPool, v: i64) -> ExprId {
    pool.integer(v)
}

fn erat(pool: &ExprPool, n: i64, d: i64) -> ExprId {
    pool.rational(n, d)
}

fn eadd(pool: &ExprPool, args: Vec<ExprId>) -> ExprId {
    pool.add(args)
}

fn emul(pool: &ExprPool, args: Vec<ExprId>) -> ExprId {
    pool.mul(args)
}

fn epow(pool: &ExprPool, base: ExprId, exp: ExprId) -> ExprId {
    pool.pow(base, exp)
}

fn epowi(pool: &ExprPool, base: ExprId, k: i64) -> ExprId {
    epow(pool, base, eint(pool, k))
}

fn efun(pool: &ExprPool, name: &str, args: Vec<ExprId>) -> ExprId {
    pool.func(name, args)
}

fn unary(pool: &ExprPool, name: &str, x: ExprId) -> ExprId {
    efun(pool, name, vec![x])
}

fn eneg(pool: &ExprPool, x: ExprId) -> ExprId {
    emul(pool, vec![eint(pool, -1), x])
}

/// Number of top-level Add terms (1 for a non-Add), matching
/// `terms_count` in examples/cross_bench.rs.
fn terms_count(pool: &ExprPool, expr: ExprId) -> usize {
    pool.with(expr, |d| match d {
        ExprData::Add(args) => args.len(),
        _ => 1,
    })
}

/// Reachable-node count of the result DAG (`ops` is informational).
fn ops_count(pool: &ExprPool, expr: ExprId) -> usize {
    expr_subgraph_size(expr, pool)
}

fn fmt_e(v: f64) -> String {
    if v.is_nan() {
        "nan".to_string()
    } else if v.is_infinite() {
        if v < 0.0 { "-inf" } else { "inf" }.to_string()
    } else {
        format!("{v:.12e}")
    }
}

/// Evaluate with the library's own compiled evaluator at one point.
///
/// `eval::eval_f64` only dispatches sin/cos/exp/log/sqrt (every other named
/// function is `UnsupportedFunction`), so it cannot evaluate derivatives that
/// contain tanh/sinh/cosh/abs/atan. Compiling through `jit::compile_with` and
/// calling the CPU tier is what the zym fixture does and supports them.
fn eval_at(pool: &ExprPool, expr: ExprId, names: &[&str], point: &[f64]) -> f64 {
    let inputs: Vec<ExprId> = names.iter().map(|n| esym(pool, n)).collect();
    match compile_with(expr, &inputs, pool, CompileConfig::for_batch(1024)) {
        Ok(prog) => prog.call(point),
        Err(_) => f64::NAN,
    }
}

/// `v0=...;v1=...` with `%.12e`, one key per point.
fn fingerprint(pool: &ExprPool, expr: ExprId, names: &[&str], points: &[&[f64]]) -> String {
    let mut s = String::new();
    for (i, point) in points.iter().enumerate() {
        if i > 0 {
            s.push(';');
        }
        s.push_str(&format!("v{i}={}", fmt_e(eval_at(pool, expr, names, point))));
    }
    s
}

/// True when `part` and `g` share a non-constant polynomial factor over
/// `vars` — the structural check that `cancel` actually removed `g`.
fn shares_factor_with(part: ExprId, g: ExprId, vars: &[ExprId], pool: &ExprPool) -> bool {
    let p = MultiPoly::from_symbolic(part, vars.to_vec(), pool);
    let gp = MultiPoly::from_symbolic(g, vars.to_vec(), pool);
    match (p, gp) {
        (Ok(p), Ok(gp)) => p
            .gcd(&gp)
            .map(|d| d.total_degree() > 0)
            .unwrap_or(false),
        _ => false,
    }
}

/// Contains `needle` anywhere in the expression DAG.
fn contains_node(pool: &ExprPool, root: ExprId, needle: ExprId) -> bool {
    let mut seen: HashSet<ExprId> = HashSet::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if id == needle {
            return true;
        }
        if !seen.insert(id) {
            continue;
        }
        pool.with(id, |d| match d {
            ExprData::Add(args) | ExprData::Mul(args) => {
                stack.extend(args.iter().copied());
            }
            ExprData::Pow { base, exp } => {
                stack.push(*base);
                stack.push(*exp);
            }
            ExprData::Func { args, .. } => stack.extend(args.iter().copied()),
            _ => {}
        });
    }
    false
}

// ----------------------------------------------------------------------
// Phase 4 Suite 1: trig simplification
// ----------------------------------------------------------------------

fn case_trig_morrie() {
    if !enabled("trig_morrie") {
        return;
    }
    let pool = ExprPool::new();
    let x = esym(&pool, "x");
    let expr = emul(
        &pool,
        vec![
            unary(&pool, "cos", x),
            unary(&pool, "cos", emul(&pool, vec![eint(&pool, 2), x])),
            unary(&pool, "cos", emul(&pool, vec![eint(&pool, 4), x])),
            unary(&pool, "cos", emul(&pool, vec![eint(&pool, 8), x])),
        ],
    );
    // zym's `fu` (Fu et al. trig simplification) has no counterpart on
    // alkahest's public surface: simplify_trig/simplify_trig_normal_form are
    // the only trig simplifiers, and neither is the Fu procedure.
    emit_skip(
        "trig_morrie",
        "{\"func\":\"fu\"}",
        "alkahest public API has no Fu algorithm; simplify_trig is rule-based trig simplification, not Fu",
    );
    report(
        "trig_morrie",
        "{\"func\":\"trigsimp\"}",
        10,
        || simplify_trig(expr, &pool).value,
        |out| {
            format!(
                "{};ops={};terms={}",
                fingerprint(&pool, *out, &["x"], &[&[0.37], &[1.11]]),
                ops_count(&pool, *out),
                terms_count(&pool, *out)
            )
        },
        "alkahest simplify_trig on cos(x)cos(2x)cos(4x)cos(8x)",
    );
}

// ----------------------------------------------------------------------
// Phase 4 Suite 2: expand + cancel
// ----------------------------------------------------------------------

fn case_rules_expand() {
    if !enabled("rules_expand") {
        return;
    }
    let pool = ExprPool::new();
    let x = esym(&pool, "x");
    let y = esym(&pool, "y");
    let z = esym(&pool, "z");
    let base = eadd(&pool, vec![eint(&pool, 1), x, y, z]);
    for d in [8i64, 12] {
        let expr = epowi(&pool, base, d);
        let params = format!("{{\"d\":{d},\"vars\":4}}");
        let expected_terms = ((d + 1) * (d + 2) * (d + 3) / 6) as usize;
        let pre = simplify_expanded(expr, &pool).value;
        if terms_count(&pool, pre) != expected_terms {
            emit_skip(
                "rules_expand",
                &params,
                &format!(
                    "alkahest simplify_expanded returned {} top-level terms, not the full {expected_terms}-monomial expansion (expand bound declined)",
                    terms_count(&pool, pre)
                ),
            );
            continue;
        }
        let points: [&[f64]; 3] = [
            &[0.21, 0.34, 0.47],
            &[-0.53, 0.17, 0.61],
            &[1.3, 0.9, -0.7],
        ];
        report(
            "rules_expand",
            &params,
            if d <= 8 { 10 } else { 3 },
            || simplify_expanded(expr, &pool).value,
            |out| {
                format!(
                    "{};ops={};terms={}",
                    fingerprint(&pool, *out, &["x", "y", "z"], &points),
                    ops_count(&pool, *out),
                    terms_count(&pool, *out)
                )
            },
            "alkahest simplify_expanded: (1+x+y+z)^d",
        );
    }
}

fn case_rules_cancel() {
    if !enabled("rules_cancel") {
        return;
    }
    let pool = ExprPool::new();
    let x = esym(&pool, "x");
    let y = esym(&pool, "y");
    let z = esym(&pool, "z");
    let g = eadd(
        &pool,
        vec![
            epowi(&pool, x, 3),
            epowi(&pool, y, 3),
            epowi(&pool, z, 3),
            eint(&pool, 1),
        ],
    );
    let p = eadd(
        &pool,
        vec![
            emul(&pool, vec![epowi(&pool, x, 2), y]),
            epowi(&pool, z, 2),
            eint(&pool, 3),
        ],
    );
    let q = eadd(
        &pool,
        vec![
            emul(&pool, vec![x, epowi(&pool, y, 2)]),
            epowi(&pool, z, 3),
            eint(&pool, 5),
        ],
    );
    let num = emul(&pool, vec![p, g]);
    let den = emul(&pool, vec![q, g]);
    let expr = emul(&pool, vec![num, epow(&pool, den, eint(&pool, -1))]);
    let params = "{\"vars\":3,\"deg\":6}";
    let vars = vec![x, y, z];
    match cancel(expr, vars, &pool) {
        Ok(out) => {
            if contains_node(&pool, out, g) {
                emit_skip(
                    "rules_cancel",
                    params,
                    "alkahest poly::cancel returned an expression that still contains the common factor G",
                );
                return;
            }
            // The value checks below cannot see a no-op `cancel`, so verify
            // structurally that G divides neither the numerator nor the
            // denominator of the returned fraction.
            let survived = match together_parts(out, vec![x, y, z], &pool) {
                Ok((numer, denom)) => {
                    shares_factor_with(numer, g, &[x, y, z], &pool)
                        || shares_factor_with(denom, g, &[x, y, z], &pool)
                }
                Err(_) => false,
            };
            if survived {
                emit_skip(
                    "rules_cancel",
                    params,
                    "alkahest poly::cancel left the common factor G in the numerator/denominator (no-op cancel)",
                );
                return;
            }
            let points: [&[f64]; 3] = [
                &[0.21, 0.34, 0.47],
                &[-0.53, 0.17, 0.61],
                &[1.3, 0.9, -0.7],
            ];
            report(
                "rules_cancel",
                params,
                1,
                || cancel(expr, vec![x, y, z], &pool).expect("preflight cancel succeeded"),
                |out| {
                    format!(
                        "{};ops={};terms={}",
                        fingerprint(&pool, *out, &["x", "y", "z"], &points),
                        ops_count(&pool, *out),
                        terms_count(&pool, *out)
                    )
                },
                "alkahest poly::cancel((P*G)/(Q*G)) with vars [x,y,z]",
            );
        }
        Err(e) => emit_skip(
            "rules_cancel",
            params,
            &format!("alkahest poly::cancel failed: {e}"),
        ),
    }
}

// ----------------------------------------------------------------------
// Phase 4 Suite 4: differentiation + Jacobian
// ----------------------------------------------------------------------

fn case_diff_nested() {
    if !enabled("diff_nested") {
        return;
    }
    let pool = ExprPool::new();
    let x = esym(&pool, "x");
    let y = esym(&pool, "y");
    let z = esym(&pool, "z");
    let inner = eadd(
        &pool,
        vec![
            unary(&pool, "sin", emul(&pool, vec![x, y])),
            unary(
                &pool,
                "log",
                eadd(
                    &pool,
                    vec![eint(&pool, 1), epowi(&pool, x, 2), epowi(&pool, z, 2)],
                ),
            ),
        ],
    );
    let den = unary(
        &pool,
        "sqrt",
        eadd(
            &pool,
            vec![
                eint(&pool, 1),
                epowi(&pool, unary(&pool, "cos", emul(&pool, vec![y, z])), 2),
            ],
        ),
    );
    let expr = emul(
        &pool,
        vec![unary(&pool, "exp", inner), epow(&pool, den, eint(&pool, -1))],
    );
    for order in [1i64, 2] {
        let params = format!("{{\"order\":{order},\"var\":\"x\"}}");
        let preflight = {
            let d1 = diff(expr, x, &pool).map(|d| d.value);
            match d1 {
                Ok(d1) if order == 1 => Ok(d1),
                Ok(d1) => diff(d1, x, &pool).map(|d| d.value),
                Err(e) => Err(e),
            }
        };
        if preflight.is_err() {
            emit_skip(
                "diff_nested",
                &params,
                &format!("alkahest diff failed: {}", preflight.unwrap_err()),
            );
            continue;
        }
        report(
            "diff_nested",
            &params,
            if order == 1 { 5 } else { 2 },
            || {
                let d1 = diff(expr, x, &pool).expect("preflight diff succeeded").value;
                if order == 1 {
                    d1
                } else {
                    diff(d1, x, &pool)
                        .expect("preflight second derivative succeeded")
                        .value
                }
            },
            |out| {
                format!(
                    "{};ops={}",
                    fingerprint(
                        &pool,
                        *out,
                        &["x", "y", "z"],
                        &[&[0.31, 0.47, 0.29], &[0.13, -0.27, 0.62]]
                    ),
                    ops_count(&pool, *out)
                )
            },
            "alkahest diff d/dx of exp(sin(xy)+log(1+x^2+z^2))/sqrt(1+cos(yz)^2)",
        );
    }
}

fn jacobian_fixture(pool: &ExprPool) -> (Vec<ExprId>, Vec<ExprId>) {
    let names = ["u", "v", "w", "p", "q"];
    let xs: Vec<ExprId> = names.iter().map(|n| esym(pool, n)).collect();
    let (u, v, w, p, q) = (xs[0], xs[1], xs[2], xs[3], xs[4]);
    let f1 = eadd(
        pool,
        vec![
            emul(pool, vec![u, v]),
            unary(pool, "sin", emul(pool, vec![u, w])),
            unary(pool, "exp", emul(pool, vec![erat(pool, 3, 10), p])),
            eneg(pool, unary(pool, "log", eadd(pool, vec![q, eint(pool, 3)]))),
            epowi(pool, w, 3),
            unary(pool, "tanh", eadd(pool, vec![u, q])),
        ],
    );
    let f2 = eadd(
        pool,
        vec![
            unary(pool, "cos", emul(pool, vec![u, v])),
            unary(pool, "sinh", w),
            emul(pool, vec![epowi(pool, p, 2), q]),
            epow(
                pool,
                eadd(pool, vec![eint(pool, 1), epowi(pool, q, 2)]),
                eint(pool, -1),
            ),
        ],
    );
    let f3 = eadd(
        pool,
        vec![
            emul(
                pool,
                vec![
                    unary(pool, "exp", eneg(pool, epowi(pool, u, 2))),
                    unary(pool, "cos", emul(pool, vec![p, q])),
                ],
            ),
            unary(
                pool,
                "log",
                eadd(pool, vec![eint(pool, 2), epowi(pool, v, 2)]),
            ),
        ],
    );
    let f4 = eadd(
        pool,
        vec![
            unary(
                pool,
                "sqrt",
                eadd(
                    pool,
                    vec![eint(pool, 1), epowi(pool, u, 2), epowi(pool, v, 2)],
                ),
            ),
            unary(pool, "atan", emul(pool, vec![w, p])),
            epowi(pool, q, 3),
        ],
    );
    let f5 = eadd(
        pool,
        vec![
            unary(pool, "tanh", emul(pool, vec![u, v, w])),
            unary(pool, "sin", eadd(pool, vec![p, q])),
            unary(pool, "exp", emul(pool, vec![q, erat(pool, 1, 5)])),
            epowi(pool, u, 2),
        ],
    );
    (vec![f1, f2, f3, f4, f5], xs)
}

fn case_jacobian_5var() {
    if !enabled("jacobian_5var") {
        return;
    }
    let pool = ExprPool::new();
    let (fs, vars) = jacobian_fixture(&pool);
    match jacobian(&fs, &vars, &pool) {
        Ok(pre) => {
            let point = [0.37f64, 0.83, 1.21, 0.64, 0.52];
            let names = ["u", "v", "w", "p", "q"];
            let _ = pre;
            report(
                "jacobian_5var",
                "{\"vars\":5,\"entries\":25}",
                5,
                || {
                    jacobian(&fs, &vars, &pool)
                        .expect("preflight jacobian succeeded")
                },
                |jac| {
                    let mut s = String::new();
                    for i in 0..5usize {
                        for j in 0..5usize {
                            if i + j > 0 {
                                s.push(';');
                            }
                            let value = eval_at(&pool, jac.get(i, j), &names, &point);
                            s.push_str(&format!("j{}={}", i * 5 + j, fmt_e(value)));
                        }
                    }
                    let ops: usize = (0..5)
                        .flat_map(|i| (0..5).map(move |j| (i, j)))
                        .map(|(i, j)| ops_count(&pool, jac.get(i, j)))
                        .sum();
                    format!("{s};ops={ops}")
                },
                "alkahest matrix::jacobian, full 5x5",
            );
        }
        Err(e) => emit_skip(
            "jacobian_5var",
            "{\"vars\":5,\"entries\":25}",
            &format!("alkahest matrix::jacobian failed: {e}"),
        ),
    }
}

// ----------------------------------------------------------------------
// Phase 4 Suite 5: compiled evaluation
// ----------------------------------------------------------------------

/// ~50-op medium expression, exactly the fixture in examples/cross_bench.rs.
fn medium_expr(pool: &ExprPool, x: ExprId, y: ExprId) -> ExprId {
    let x2 = epowi(pool, x, 2);
    let x3 = epowi(pool, x, 3);
    let y2 = epowi(pool, y, 2);
    let poly = eadd(
        pool,
        vec![
            emul(pool, vec![eint(pool, 3), x3]),
            emul(pool, vec![eint(pool, -2), x2]),
            emul(pool, vec![eint(pool, 5), x]),
            emul(pool, vec![eint(pool, 7), y2]),
            eint(pool, 11),
        ],
    );
    let trig = unary(pool, "sin", x);
    let trig2 = unary(pool, "cos", emul(pool, vec![x, y]));
    let trig3 = unary(pool, "tan", unary(pool, "sin", x));
    let e = unary(
        pool,
        "exp",
        emul(pool, vec![eint(pool, -1), epowi(pool, y, 2)]),
    );
    let l = unary(
        pool,
        "log",
        eadd(pool, vec![eint(pool, 1), epowi(pool, x, 2)]),
    );
    let s = unary(
        pool,
        "sqrt",
        eadd(pool, vec![eint(pool, 1), epowi(pool, y, 2)]),
    );
    let at = unary(pool, "atan", emul(pool, vec![x, y]));
    let th = unary(
        pool,
        "tanh",
        eadd(pool, vec![x, epowi(pool, y, 3)]),
    );
    let ab = unary(pool, "abs", emul(pool, vec![x, y2]));
    let quad = eadd(
        pool,
        vec![
            emul(pool, vec![trig, trig2]),
            emul(pool, vec![trig3, e]),
            emul(pool, vec![l, s]),
        ],
    );
    let extra = eadd(
        pool,
        vec![
            emul(pool, vec![at, th]),
            emul(pool, vec![ab, eint(pool, 2)]),
            epowi(pool, trig, 2),
        ],
    );
    eadd(pool, vec![poly, quad, extra])
}

/// Degree-5 polynomial in 6 variables (252 monomials, shared through the
/// canonical DAG) plus 300 occurrences of the same `(v0 + v1)` pair.
fn large_dag(pool: &ExprPool) -> (Vec<ExprId>, ExprId) {
    fn walk(
        pool: &ExprPool,
        vars: &[ExprId],
        exp: &mut Vec<u64>,
        remaining: u64,
        i: usize,
        terms: &mut Vec<ExprId>,
    ) {
        if i + 1 == exp.len() {
            exp[i] = remaining;
            let factors: Vec<ExprId> = exp
                .iter()
                .enumerate()
                .filter(|(_, &e)| e > 0)
                .flat_map(|(v, &e)| std::iter::repeat(vars[v]).take(e as usize))
                .collect();
            if !factors.is_empty() {
                terms.push(emul(pool, factors));
            }
            exp[i] = 0;
            return;
        }
        for e in 0..=remaining {
            exp[i] = e;
            walk(pool, vars, exp, remaining - e, i + 1, terms);
        }
        exp[i] = 0;
    }

    let nvars = 6usize;
    let vars: Vec<ExprId> = (0..nvars).map(|i| esym(pool, &format!("v{i}"))).collect();
    let mut terms = Vec::new();
    let mut exp = vec![0u64; nvars];
    walk(pool, &vars, &mut exp, 5, 0, &mut terms);
    let poly = eadd(pool, terms);
    let shared = eadd(pool, vec![vars[0], vars[1]]);
    let mut parts = Vec::with_capacity(301);
    parts.push(poly);
    for i in 0..300usize {
        let extra = emul(pool, vec![vars[i % nvars], eint(pool, i as i64 + 2)]);
        parts.push(eadd(pool, vec![shared, extra]));
    }
    (vars, eadd(pool, parts))
}

fn compile_checksum(prog: &alkahest_cas::jit::CompiledFn, outputs: usize) -> String {
    format!(
        "instrs=na;slots=na;outputs={};inputs={}",
        outputs, prog.n_inputs
    )
}

fn case_jit_eval_medium() {
    if !enabled("jit_eval_medium") {
        return;
    }
    let pool = ExprPool::new();
    let x = esym(&pool, "x");
    let y = esym(&pool, "y");
    let expr = medium_expr(&pool, x, y);
    let inputs = vec![x, y];
    // Force the CPU codegen tier: with the default config a ~50-node
    // expression and no batch hint selects the interpreter, which would time
    // interpreter setup instead of the "cpu" compile tier zym measures.
    let medium_compile = |pool: &ExprPool| {
        compile_with(expr, &inputs, pool, CompileConfig::for_batch(1024))
    };
    match medium_compile(&pool) {
        Ok(pre) => {
            let _ = pre;
        }
        Err(e) => {
            emit_skip(
                "jit_eval_medium",
                "{\"phase\":\"compile\",\"tier\":\"cpu\"}",
                &format!("alkahest jit::compile_with failed: {e}"),
            );
            return;
        }
    }
    report(
        "jit_eval_medium",
        "{\"phase\":\"compile\",\"tier\":\"cpu\"}",
        20,
        || medium_compile(&pool).expect("preflight compile succeeded"),
        |prog| compile_checksum(prog, 1),
        "alkahest jit::compile_with(for_batch(1024)) of the ~50-op medium expression",
    );
    // One program for every batch size, as in the zym fixture.
    let prog = compile_with(
        expr,
        &inputs,
        &pool,
        CompileConfig::for_batch(1_000_000),
    )
    .expect("medium expression compiles for batch evaluation");
    let tier = format!("{:?}", prog.tier);
    for n_pts in [1024usize, 65_536, 1_000_000] {
        let xs: Vec<f64> = (0..n_pts)
            .map(|i| 0.2 + 0.5 * ((i % 97) as f64) / 97.0)
            .collect();
        let ys: Vec<f64> = (0..n_pts)
            .map(|i| 0.3 + 0.4 * ((i % 89) as f64) / 89.0)
            .collect();
        let incols: Vec<&[f64]> = vec![xs.as_slice(), ys.as_slice()];
        let mut out = vec![0.0f64; n_pts];
        let base_reps = if n_pts >= 1_000_000 {
            2
        } else if n_pts >= 65_536 {
            5
        } else {
            50
        };
        report_eval(
            "jit_eval_medium",
            &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"cpu\"}}"),
            base_reps,
            &mut out,
            |o| {
                prog.call_batch(&incols, o);
            },
            &format!("alkahest CompiledFn::call_batch (tier {tier})"),
        );
        if n_pts >= 4096 {
            emit_skip(
                "jit_eval_medium",
                &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"),
                "alkahest's batch GPU path needs the cuda feature (LLVM 21 + CUDA driver); this host has neither, so the leg is a CPU-only build",
            );
        }
    }
}

fn case_jit_eval_large_dag() {
    if !enabled("jit_eval_large_dag") {
        return;
    }
    let pool = ExprPool::new();
    let (inputs, output) = large_dag(&pool);
    let default_compile = |pool: &ExprPool| {
        compile_with(output, &inputs, pool, CompileConfig::for_batch(65_536))
    };
    if default_compile(&pool).is_err() {
        emit_skip(
            "jit_eval_large_dag",
            "{\"phase\":\"compile\",\"variant\":\"default\"}",
            "alkahest jit::compile_with failed on the shared-pair DAG",
        );
        return;
    }
    report(
        "jit_eval_large_dag",
        "{\"phase\":\"compile\",\"variant\":\"default\"}",
        5,
        || default_compile(&pool).expect("preflight compile succeeded"),
        |prog| compile_checksum(prog, 1),
        "alkahest jit::compile_with(for_batch(65536)), default CompileConfig tier selection",
    );
    emit_skip(
        "jit_eval_large_dag",
        "{\"phase\":\"compile\",\"variant\":\"nocpe\"}",
        "alkahest CompileConfig has no common-pair-elimination toggle (only expected_evals/force_tier)",
    );
    emit_skip(
        "jit_eval_large_dag",
        "{\"phase\":\"compile\",\"variant\":\"noreuse\"}",
        "alkahest CompileConfig has no slot-reuse toggle (only expected_evals/force_tier)",
    );
    report(
        "jit_eval_large_dag",
        "{\"phase\":\"compile\",\"variant\":\"scalar\"}",
        5,
        || {
            compile_with(
                output,
                &inputs,
                &pool,
                CompileConfig {
                    expected_evals: None,
                    force_tier: Some(CompileTier::Interpreter),
                },
            )
            .expect("interpreter tier compile succeeded")
        },
        |prog| compile_checksum(prog, 1),
        "alkahest CompileConfig force_tier=Interpreter (scalar tree-walk; zym's scalar tier still emits native scalar code)",
    );
    let prog = compile_with(output, &inputs, &pool, CompileConfig::for_batch(65_536))
        .expect("large DAG compiles for batch evaluation");
    let tier = format!("{:?}", prog.tier);
    let n_pts = 65_536usize;
    let mut data: Vec<Vec<f64>> = Vec::with_capacity(inputs.len());
    for j in 0..inputs.len() {
        let period = 89 + 7 * j;
        data.push(
            (0..n_pts)
                .map(|i| 0.1 * (j as f64 + 1.0) + 0.3 * ((i % period) as f64) / period as f64)
                .collect(),
        );
    }
    let incols: Vec<&[f64]> = data.iter().map(|v| v.as_slice()).collect();
    let mut out = vec![0.0f64; n_pts];
    report_eval(
        "jit_eval_large_dag",
        &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"cpu\"}}"),
        5,
        &mut out,
        |o| {
            prog.call_batch(&incols, o);
        },
        &format!("alkahest CompiledFn::call_batch (tier {tier})"),
    );
    emit_skip(
        "jit_eval_large_dag",
        &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"),
        "alkahest's batch GPU path needs the cuda feature (LLVM 21 + CUDA driver); this host has neither, so the leg is a CPU-only build",
    );
}

// ----------------------------------------------------------------------
// Phase 4 Suite 6: factor / apart / together
// ----------------------------------------------------------------------

fn factored_expr(f: &MultiPolyFactorization, pool: &ExprPool) -> ExprId {
    let mut factors: Vec<ExprId> = Vec::with_capacity(f.factors.len() + 1);
    let unit = f.unit.to_string();
    if unit != "1" {
        let unit: i64 = unit
            .parse()
            .expect("integer unit fits i64 for this fixture");
        factors.push(eint(pool, unit));
    }
    for (base, exp) in &f.factors {
        let e = base.to_expr(pool);
        factors.push(if *exp == 1 {
            e
        } else {
            epow(pool, e, pool.integer(*exp))
        });
    }
    emul(pool, factors)
}

fn case_rules_factor_expr() {
    if !enabled("rules_factor_expr") {
        return;
    }
    let pool = ExprPool::new();
    let x = esym(&pool, "x");
    let y = esym(&pool, "y");
    let x12 = eadd(&pool, vec![epowi(&pool, x, 12), eint(&pool, -1)]);
    let xy_sq = emul(
        &pool,
        vec![
            epowi(&pool, eadd(&pool, vec![x, y]), 2),
            eadd(&pool, vec![x, eneg(&pool, y)]),
        ],
    );
    let variants = [
        ("x12_minus_1", x12, "x^12-1"),
        ("xy_squared_diff", xy_sq, "(x+y)^2 (x-y)"),
    ];
    for (variant, expr, label) in variants {
        let params = format!("{{\"variant\":\"{variant}\",\"p\":0}}");
        let vars = vec![x, y];
        let preflight = MultiPoly::from_symbolic(expr, vars.clone(), &pool)
            .map_err(|e| format!("MultiPoly::from_symbolic failed: {e}"))
            .and_then(|mp| {
                factor_multivariate_z(&mp)
                    .map_err(|e| format!("factor_multivariate_z failed: {e}"))
            });
        let pre = match preflight {
            Ok(f) => f,
            Err(reason) => {
                emit_skip("rules_factor_expr", &params, &reason);
                continue;
            }
        };
        if pre.factors.len() < 2 {
            emit_skip(
                "rules_factor_expr",
                &params,
                &format!(
                    "alkahest factor_multivariate_z returned {} factor(s): the fixture was not factored",
                    pre.factors.len()
                ),
            );
            continue;
        }
        report(
            "rules_factor_expr",
            &params,
            5,
            || {
                let mp = MultiPoly::from_symbolic(expr, vars.clone(), &pool)
                    .expect("preflight from_symbolic succeeded");
                let f = factor_multivariate_z(&mp).expect("preflight factorization succeeded");
                let out = factored_expr(&f, &pool);
                (f, out)
            },
            |(f, out)| {
                let mut pairs: Vec<(u32, u32)> = f
                    .factors
                    .iter()
                    .map(|(base, m)| (base.total_degree(), *m))
                    .collect();
                pairs.sort_unstable();
                let sig = pairs
                    .iter()
                    .map(|(d, m)| format!("{d}:{m}"))
                    .collect::<Vec<_>>()
                    .join(",");
                let value = eval_at(&pool, *out, &["x", "y"], &[2.0, 3.0]);
                let val = if value.is_finite()
                    && value.fract() == 0.0
                    && value.abs() < 9.0e15
                {
                    format!("{}", value as i64)
                } else {
                    fmt_e(value)
                };
                format!(
                    "n_factors={};sig={};val={};terms={}",
                    f.factors.len(),
                    sig,
                    val,
                    terms_count(&pool, *out)
                )
            },
            &format!(
                "alkahest MultiPoly::from_symbolic + factor_multivariate_z + MultiPoly::to_expr on {label}"
            ),
        );
    }
}

fn case_rules_apart() {
    if !enabled("rules_apart") {
        return;
    }
    let pool = ExprPool::new();
    let x = esym(&pool, "x");
    let a1_num = eadd(
        &pool,
        vec![
            emul(&pool, vec![eint(&pool, 2), epowi(&pool, x, 2)]),
            emul(&pool, vec![eint(&pool, 3), x]),
            eint(&pool, 4),
        ],
    );
    let a1_den = emul(
        &pool,
        vec![
            epowi(&pool, eadd(&pool, vec![x, eint(&pool, -1)]), 2),
            eadd(&pool, vec![epowi(&pool, x, 2), eint(&pool, 1)]),
        ],
    );
    let a1 = emul(&pool, vec![a1_num, epow(&pool, a1_den, eint(&pool, -1))]);
    let a2 = epow(
        &pool,
        eadd(&pool, vec![epowi(&pool, x, 4), eint(&pool, -1)]),
        eint(&pool, -1),
    );
    let points: [&[f64]; 3] = [&[0.5], &[3.0], &[-2.0]];
    let variants = [("a1", a1), ("a2", a2)];
    for (variant, expr) in variants {
        let params = format!("{{\"variant\":\"{variant}\",\"p\":0}}");
        match apart(expr, x, &pool) {
            Ok(pre) => {
                if terms_count(&pool, pre) < 2 {
                    emit_skip(
                        "rules_apart",
                        &params,
                        "alkahest poly::apart returned the input as a single term (no decomposition)",
                    );
                    continue;
                }
                report(
                    "rules_apart",
                    &params,
                    5,
                    || apart(expr, x, &pool).expect("preflight apart succeeded"),
                    |out| {
                        format!(
                            "terms={};{}",
                            terms_count(&pool, *out),
                            fingerprint(&pool, *out, &["x"], &points)
                        )
                    },
                    "alkahest poly::apart over Q",
                );
            }
            Err(e) => emit_skip(
                "rules_apart",
                &params,
                &format!("alkahest poly::apart failed: {e}"),
            ),
        }
    }
}

fn case_rules_together() {
    if !enabled("rules_together") {
        return;
    }
    let pool = ExprPool::new();
    let x = esym(&pool, "x");
    let expr = eadd(
        &pool,
        vec![
            epow(&pool, eadd(&pool, vec![x, eint(&pool, -1)]), eint(&pool, -1)),
            epow(&pool, eadd(&pool, vec![x, eint(&pool, 1)]), eint(&pool, -1)),
            epow(&pool, eadd(&pool, vec![x, eint(&pool, -2)]), eint(&pool, -1)),
            emul(
                &pool,
                vec![
                    x,
                    epow(
                        &pool,
                        eadd(&pool, vec![epowi(&pool, x, 2), eint(&pool, 3)]),
                        eint(&pool, -1),
                    ),
                ],
            ),
        ],
    );
    let params = "{\"variant\":\"four_terms\",\"p\":0}";
    match together(expr, vec![x], &pool) {
        Ok(pre) => {
            if terms_count(&pool, pre) != 1 {
                emit_skip(
                    "rules_together",
                    params,
                    &format!(
                        "alkahest poly::together returned {} top-level terms, not one combined fraction",
                        terms_count(&pool, pre)
                    ),
                );
                return;
            }
            let points: [&[f64]; 3] = [&[0.5], &[1.5], &[3.0]];
            report(
                "rules_together",
                params,
                5,
                || together(expr, vec![x], &pool).expect("preflight together succeeded"),
                |out| {
                    format!(
                        "terms={};{}",
                        terms_count(&pool, *out),
                        fingerprint(&pool, *out, &["x"], &points)
                    )
                },
                "alkahest poly::together over 1/(x-1)+1/(x+1)+1/(x-2)+x/(x^2+3)",
            );
        }
        Err(e) => emit_skip(
            "rules_together",
            params,
            &format!("alkahest poly::together failed: {e}"),
        ),
    }
}

// ----------------------------------------------------------------------
// simplify_fast_10k: shared corpus, 10,000 generated expressions
// ----------------------------------------------------------------------

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn unary_arity(tok: &str) -> Option<usize> {
    match tok {
        "sin" | "cos" | "tan" | "exp" | "log" | "abs" | "sinh" | "cosh" | "tanh" | "asin"
        | "atan" => Some(1),
        _ => None,
    }
}

/// Parse one expression from the corpus prefix token stream.
fn parse_corpus_expr(pool: &ExprPool, tokens: &[&str], pos: &mut usize) -> Option<ExprId> {
    let tok = *tokens.get(*pos)?;
    *pos += 1;
    if let Some(arity) = unary_arity(tok) {
        debug_assert_eq!(arity, 1);
        let arg = parse_corpus_expr(pool, tokens, pos)?;
        return Some(efun(pool, tok, vec![arg]));
    }
    match tok {
        "+" => {
            let a = parse_corpus_expr(pool, tokens, pos)?;
            let b = parse_corpus_expr(pool, tokens, pos)?;
            Some(eadd(pool, vec![a, b]))
        }
        "*" => {
            let a = parse_corpus_expr(pool, tokens, pos)?;
            let b = parse_corpus_expr(pool, tokens, pos)?;
            Some(emul(pool, vec![a, b]))
        }
        "pow" => {
            let base = parse_corpus_expr(pool, tokens, pos)?;
            let exp_tok = *tokens.get(*pos)?;
            *pos += 1;
            let exp: i64 = exp_tok.parse().ok()?;
            Some(epowi(pool, base, exp))
        }
        "1/2" => Some(erat(pool, 1, 2)),
        "2/3" => Some(erat(pool, 2, 3)),
        t if t.starts_with('x') && t[1..].chars().all(|c| c.is_ascii_digit()) => {
            Some(esym(pool, t))
        }
        t => t.parse::<i64>().ok().map(|v| eint(pool, v)),
    }
}

fn case_simplify_fast_10k() {
    if !enabled("simplify_fast_10k") {
        return;
    }
    let params = "{\"variant\":\"splitmix64_d6\"}";
    let bytes = match std::fs::read(CORPUS_PATH) {
        Ok(b) => b,
        Err(e) => {
            emit_skip(
                "simplify_fast_10k",
                params,
                &format!("corpus not readable at {CORPUS_PATH}: {e}"),
            );
            return;
        }
    };
    let corpus_hash = fnv1a64(&bytes);
    let text = String::from_utf8_lossy(&bytes);
    let tokens: Vec<&str> = text.split('\n').filter(|t| !t.is_empty()).collect();
    let pool = ExprPool::new();
    // Parse the whole corpus once, outside the timed region: the contract times
    // simplification of the 10k expressions, not corpus tokenization.
    let mut exprs: Vec<ExprId> = Vec::with_capacity(10_000);
    let mut pos = 0usize;
    while pos < tokens.len() {
        match parse_corpus_expr(&pool, &tokens, &mut pos) {
            Some(e) => exprs.push(e),
            None => break,
        }
    }
    if exprs.len() != 10_000 {
        emit_skip(
            "simplify_fast_10k",
            params,
            &format!(
                "recovered {} expressions from the corpus, contract fixes 10000",
                exprs.len()
            ),
        );
        return;
    }
    if !param_enabled(params) {
        return;
    }
    let n = reps(1);
    // One untimed warm-up pass, then `reps` timed passes.
    let mut last: Vec<ExprId> = Vec::with_capacity(exprs.len());
    let run = |pool: &ExprPool, last: &mut Vec<ExprId>| {
        last.clear();
        for &e in &exprs {
            last.push(simplify(e, pool).value);
        }
    };
    run(&pool, &mut last);
    let mut times = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        run(&pool, &mut last);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(&last);
    }
    let ok = last.len();
    let nodes: usize = last.iter().map(|&e| expr_subgraph_size(e, &pool)).sum();
    emit(
        "simplify_fast_10k",
        params,
        n,
        &mut times,
        &format!("n=10000;ok={ok};corpus={corpus_hash:016x};nodes={nodes}"),
        "alkahest simplify() over the shared 10k prefix-token corpus (corpus parse untimed)",
    );
}

// ----------------------------------------------------------------------
// main
// ----------------------------------------------------------------------

fn main() {
    case_trig_morrie();
    case_rules_expand();
    case_rules_cancel();
    case_diff_nested();
    case_jacobian_5var();
    case_jit_eval_medium();
    case_jit_eval_large_dag();
    case_rules_factor_expr();
    case_rules_apart();
    case_rules_together();
    case_simplify_fast_10k();
}
