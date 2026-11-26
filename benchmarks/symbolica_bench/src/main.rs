//! Symbolica leg of the cross-library benchmark.
//!
//! Symbolica is used as a standalone workspace because it pins a newer
//! `numerica`/`graphica` than the local registry mirror provides; the
//! `[patch.crates-io]` entries point at the checkout's vendored workspace
//! members. It runs single-threaded (the unrestricted multi-core build needs a
//! license); compare it against the `zym-1t` column.

use std::collections::HashMap;
use std::time::Instant;

use std::sync::Arc;
use symbolica::domains::float::FloatField;
use symbolica::domains::rational::{Rational, RationalField};
use symbolica::evaluate::ExpressionEvaluator;
use symbolica::poly::groebner::{GroebnerBasis, PolynomialSolution};
use symbolica::poly::polynomial::MultivariatePolynomial;
use symbolica::poly::series::SeriesDepth;
use symbolica::poly::{GrevLexOrder, LexOrder, PolyVariable};
use symbolica::prelude::*;

type ZPoly = MultivariatePolynomial<IntegerRing, u16>;
type FpPoly = MultivariatePolynomial<Zp, u16>;
type QGrev = MultivariatePolynomial<RationalField, u16, GrevLexOrder>;
type QLex = MultivariatePolynomial<RationalField, u16, LexOrder>;
type FpGrev = MultivariatePolynomial<Zp, u16, GrevLexOrder>;

const P: u32 = 998_244_353;

fn tag() -> String {
    std::env::args()
        .position(|a| a == "--tag")
        .and_then(|i| std::env::args().nth(i + 1))
        .unwrap_or_else(|| "symbolica".to_string())
}

fn only() -> Option<String> {
    std::env::args()
        .position(|a| a == "--only")
        .and_then(|i| std::env::args().nth(i + 1))
}

/// Exact case-name filter: `--only-case a[,b,...]`. Runs alongside the
/// substring `--only`; when both are given, a case must satisfy both.
fn only_case() -> Option<Vec<String>> {
    std::env::args()
        .position(|a| a == "--only-case")
        .and_then(|i| std::env::args().nth(i + 1))
        .map(|s| s.split(',').map(|c| c.trim().to_string()).collect())
}

fn enabled(case: &str) -> bool {
    if let Some(names) = only_case() {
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
    let scale: f64 = std::env::args()
        .position(|a| a == "--reps-scale")
        .and_then(|i| std::env::args().nth(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0);
    ((base as f64 * scale).round() as usize).max(1)
}

/// Exact `params` filter (`--only-param '<json>'`) for per-pair counting runs.
fn param_filter() -> Option<String> {
    std::env::args()
        .position(|a| a == "--only-param")
        .and_then(|i| std::env::args().nth(i + 1))
}

fn param_enabled(params: &str) -> bool {
    match param_filter() {
        Some(p) => params == p,
        None => true,
    }
}

fn report(case: &str, params: &str, n: usize, times: &mut [f64], checksum: String, note: &str) {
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
        checksum,
        note
    );
}

fn timed<T>(
    case: &str,
    params: &str,
    base_reps: usize,
    mut f: impl FnMut() -> T,
    checksum: impl FnOnce(&T) -> String,
    note: &str,
) {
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
    report(case, params, n, &mut times, sum, note);
}

fn emit_skip(case: &str, params: &str, reason: &str) {
    println!(
        "{{\"lib\":\"{}\",\"case\":\"{}\",\"params\":{},\"skipped\":\"{}\"}}",
        tag(),
        case,
        params,
        reason.replace('"', "'")
    );
}

/// Times a batch evaluator that fills `out` in place (no per-rep allocation).
fn timed_out<F>(case: &str, params: &str, base_reps: usize, out: &mut [f64], mut f: F, note: &str)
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
    report(
        case,
        params,
        n,
        &mut times,
        format!(
            "s={sum:.12e};v0={:.12e};vlast={:.12e}",
            out[0],
            out[out.len() - 1]
        ),
        note,
    );
}

fn parse_atom(s: &str) -> Atom {
    Atom::parse(s, "zym_bench", ParseSettings::default()).expect("valid Symbolica expression")
}

/// Symbol in the same namespace as [`parse_atom`], so derivatives and pattern
/// wildcards bind to the expression's symbols.
fn atom_symbol(name: &str) -> Symbol {
    match parse_atom(name).as_view() {
        AtomView::Var(v) => v.get_symbol(),
        _ => unreachable!("expected a variable"),
    }
}

fn atom_eval(expr: &Atom, map: &HashMap<Atom, f64>) -> f64 {
    expr.evaluate(map).unwrap_or(f64::NAN)
}

fn expr_checksum(expr: &Atom, names: &[&str], points: &[&[f64]]) -> String {
    let vars: Vec<Atom> = names.iter().map(|n| parse_atom(n)).collect();
    let mut s = String::new();
    for (i, point) in points.iter().enumerate() {
        let mut map = HashMap::new();
        for (v, &x) in vars.iter().zip(point.iter()) {
            map.insert(v.clone(), x);
        }
        let value = atom_eval(expr, &map);
        if i > 0 {
            s.push(';');
        }
        s.push_str(&format!("v{i}={value:.12e}"));
    }
    s
}

fn add_terms(expr: &Atom) -> usize {
    match expr.as_view() {
        AtomView::Add(a) => a.iter().count(),
        _ => 1,
    }
}

fn build_evaluator(expr: &Atom, vars: &[Atom]) -> ExpressionEvaluator<f64> {
    expr.evaluator(vars)
        .build()
        .expect("evaluator")
        .map_coeff(&|c| c.re.to_f64())
}

fn constant_checksum(values: &[Atom], weighted: bool) -> String {
    let mut vals: Vec<f64> = values
        .iter()
        .map(|v| atom_eval(v, &HashMap::new()))
        .filter(|v| v.is_finite())
        .collect();
    if weighted {
        let s: f64 = vals.iter().sum();
        let w: f64 = vals
            .iter()
            .enumerate()
            .map(|(i, v)| v * (i as f64 + 1.0))
            .sum();
        let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        return format!(
            "n={};s={s:.12e};w={w:.12e};min={min:.12e};max={max:.12e};v0={:.12e};v15={:.12e}",
            vals.len(),
            vals.first().copied().unwrap_or(0.0),
            vals.last().copied().unwrap_or(0.0)
        );
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let body = vals
        .iter()
        .enumerate()
        .map(|(i, v)| format!("v{i}={v:.12e}"))
        .collect::<Vec<_>>()
        .join(";");
    format!("n={};{body}", vals.len())
}

fn solution_atoms(set: &SolutionSet) -> Vec<Atom> {
    set.iter()
        .filter_map(|s| s.iter().next().map(|(_, a)| a.clone()))
        .collect()
}

fn solve_values(eqs: &[Atom], vars: &[Atom]) -> Option<Vec<Atom>> {
    let set = Atom::solve(eqs).wrt(vars).ok()?;
    let sol = set.get(0)?;
    let mut out = Vec::with_capacity(vars.len());
    for var in vars {
        let value = sol
            .iter()
            .find(|(pv, _)| pv.to_atom() == var.clone())
            .map(|(_, a)| a.clone())?;
        out.push(value);
    }
    Some(out)
}

fn large_dag_string() -> String {
    fn walk(exp: &mut [u64], i: usize, remaining: u64, out: &mut Vec<String>) {
        if i + 1 == exp.len() {
            exp[i] = remaining;
            let factors: Vec<String> = exp
                .iter()
                .enumerate()
                .filter(|(_, &e)| e > 0)
                .flat_map(|(v, &e)| std::iter::repeat(format!("v{v}")).take(e as usize))
                .collect();
            if !factors.is_empty() {
                out.push(factors.join("*"));
            }
            exp[i] = 0;
            return;
        }
        for e in 0..=remaining {
            exp[i] = e;
            walk(exp, i + 1, remaining - e, out);
        }
        exp[i] = 0;
    }
    let mut monomials = Vec::new();
    let mut exp = vec![0u64; 6];
    walk(&mut exp, 0, 5, &mut monomials);
    let mut parts = vec![monomials.join("+")];
    for i in 0..300usize {
        parts.push(format!("(v0+v1+{}*v{})", i + 2, i % 6));
    }
    parts.join("+")
}

fn pair_scan(expr: &Atom) -> (Atom, usize) {
    let pat = parse_atom("c_*sin(a_)*cos(b_)");
    let terms: Vec<Atom> = match expr.as_view() {
        AtomView::Add(a) => a.iter().map(|v| v.to_owned()).collect(),
        _ => vec![expr.clone()],
    };
    let c_sym = atom_symbol("c_");
    let a_sym = atom_symbol("a_");
    let b_sym = atom_symbol("b_");
    let mut keys: Vec<Option<(Atom, Atom, Atom)>> = vec![None; terms.len()];
    let mut by_key: HashMap<(Atom, Atom, Atom), Vec<usize>> = HashMap::new();
    for (i, term) in terms.iter().enumerate() {
        let builder = term.replace(pat.clone());
        if let Some(m) = builder.match_iter().next() {
            if let (Some(c), Some(a), Some(b)) = (m.get(&c_sym), m.get(&a_sym), m.get(&b_sym)) {
                let key = (c.clone(), a.clone(), b.clone());
                keys[i] = Some(key.clone());
                by_key.entry(key).or_default().push(i);
            }
        }
    }
    let mut used = vec![false; terms.len()];
    let mut out_terms = Vec::with_capacity(terms.len());
    let mut hits = 0usize;
    for i in 0..terms.len() {
        if used[i] {
            continue;
        }
        if let Some((c, a, b)) = &keys[i] {
            if let Some(js) = by_key.get(&(c.clone(), b.clone(), a.clone())) {
                if let Some(&j) = js.iter().find(|&&j| j != i && !used[j]) {
                    used[i] = true;
                    used[j] = true;
                    hits += 1;
                    let sin_sym = symbol!("sin");
                    out_terms.push(c.clone() * function!(sin_sym, a.clone() + b.clone()));
                    continue;
                }
            }
        }
        used[i] = true;
        out_terms.push(terms[i].clone());
    }
    let mut total = Atom::num(0);
    for t in out_terms {
        total = total + t;
    }
    (total, hits)
}

fn parse_z(expr: &str) -> ZPoly {
    Atom::parse(expr, "zym_bench", ParseSettings::default())
        .expect("valid Symbolica expression")
        .to_polynomial(&Z, None)
}

fn parse_fp(expr: &str, zp: &Zp) -> FpPoly {
    Atom::parse(expr, "zym_bench", ParseSettings::default())
        .expect("valid Symbolica expression")
        .to_polynomial(zp, None)
}

fn univar_string(len: usize, mult: i64, add: i64) -> String {
    let mut s = String::new();
    for i in 0..len {
        let c = ((i as i64 * mult + add) % 201 + 201) % 201 - 100;
        if i == 0 {
            s.push_str(&format!("{c}"));
        } else if c >= 0 {
            s.push_str(&format!("+{c}*x^{i}"));
        } else {
            s.push_str(&format!("{c}*x^{i}"));
        }
    }
    s
}

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

fn sparse_string(n: usize, seed: u64) -> String {
    let mut state = seed;
    let mut s = String::new();
    for i in 0..n {
        let e0 = lcg(&mut state) % 201;
        let e1 = lcg(&mut state) % 201;
        let e2 = lcg(&mut state) % 201;
        let c = (lcg(&mut state) % (P as u64 - 3)) + 2;
        if i > 0 {
            s.push('+');
        }
        s.push_str(&format!("{c}*x^{e0}*y^{e1}*z^{e2}"));
    }
    s
}

// ----------------------------------------------------------------------
// Phase 5A/5B helpers
//
// Float checksums use C's `%.12g` convention. Rust has no `%g`, so
// `fmt_g12` reproduces it: 12 significant digits, scientific notation when
// the decimal exponent is < -4 or >= 12, trailing zeros stripped.
// ----------------------------------------------------------------------

fn trim_trailing_zeros(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

fn fmt_g12(x: f64) -> String {
    if x.is_nan() {
        return "nan".to_string();
    }
    if x.is_infinite() {
        return if x < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    let sci = format!("{x:.11e}");
    let (mant, exp_s) = sci.split_once('e').expect("scientific format");
    let exp: i32 = exp_s.parse().expect("exponent");
    if exp < -4 || exp >= 12 {
        let mant = trim_trailing_zeros(mant);
        format!("{mant}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
    } else {
        let decimals = (11 - exp).max(0) as usize;
        trim_trailing_zeros(&format!("{x:.decimals$}"))
    }
}

/// Build a polynomial expression string (in one variable) from ascending
/// coefficients. Zero coefficients are skipped; the value is unchanged.
fn coeffs_string(c: &[i64], var: &str) -> String {
    let mut s = String::new();
    for (i, &v) in c.iter().enumerate() {
        if v == 0 {
            continue;
        }
        if v < 0 {
            s.push('-');
        } else if !s.is_empty() {
            s.push('+');
        }
        let m = v.unsigned_abs();
        match i {
            0 => s.push_str(&m.to_string()),
            1 => s.push_str(&format!("{m}*{var}")),
            _ => s.push_str(&format!("{m}*{var}^{i}")),
        }
    }
    if s.is_empty() {
        s.push('0');
    }
    s
}

fn zpoly_from_coeffs(c: &[i64]) -> ZPoly {
    parse_z(&coeffs_string(c, "x"))
}

fn fppoly_from_coeffs(c: &[i64], zp: &Zp) -> FpPoly {
    parse_fp(&coeffs_string(c, "x"), zp)
}

fn variable_index(p: &ZPoly, name: &str) -> usize {
    p.variables()
        .iter()
        .position(|v| v.to_string() == name)
        .unwrap_or_else(|| panic!("variable {name} not present"))
}

fn q_int(v: i64) -> Rational {
    Rational::new(v as i128, 1i128)
}

/// Exact evaluation of an integer polynomial at named integer points.
/// Unlisted variables are set to zero.
fn exact_eval_named(p: &ZPoly, point: &[(&str, i64)]) -> Rational {
    let nvars = p.variables().len();
    let mut vals = vec![q_int(0); nvars];
    for (name, v) in point {
        if let Some(i) = p.variables().iter().position(|pv| pv.to_string() == *name) {
            vals[i] = q_int(*v);
        }
    }
    p.evaluate(|c| c.to_rational(), &vals)
}

fn rat_decimal(r: &Rational) -> String {
    if r.is_integer() {
        r.numerator().to_string()
    } else {
        format!("{}/{}", r.numerator(), r.denominator())
    }
}

// ----------------------------------------------------------------------
// Phase 5C.1: series checksum (shared format with zym / SymPy / SymEngine)
// ----------------------------------------------------------------------

fn atom_rational(a: &Atom) -> Option<Rational> {
    Rational::try_from(a.as_view()).ok()
}

/// Integer exponent of a `coefficient_list` key (`1`, `x`, `x^k`).
fn key_power(key: &Atom, x: &Atom) -> Option<i64> {
    match key.as_view() {
        AtomView::Num(_) => {
            let r = atom_rational(key)?;
            if r == Rational::new(1i128, 1i128) {
                Some(0)
            } else {
                None
            }
        }
        AtomView::Var(v) => {
            if &Atom::from(v.get_symbol()) == x {
                Some(1)
            } else {
                None
            }
        }
        AtomView::Pow(p) => {
            let (base, exp) = p.get_base_exp();
            if &Atom::from(base) != x {
                return None;
            }
            let r = Rational::try_from(exp).ok()?;
            if !r.is_integer() {
                return None;
            }
            r.numerator().to_string().parse().ok()
        }
        _ => None,
    }
}

/// Exact term signature plus 12-digit evaluations at the three fixed points,
/// for terms strictly below `order`.
fn calc_series_checksum(out: &Atom, x: &Atom, order: i64, points: &[Rational]) -> String {
    let ex = out.expand();
    let mut terms: Vec<(i64, Rational, String)> = Vec::new();
    for (key, coeff) in ex.coefficient_list::<i16>(std::slice::from_ref(x)) {
        let Some(e) = key_power(&key, x) else {
            continue;
        };
        if e >= order {
            continue;
        }
        let Some(c) = atom_rational(&coeff) else {
            continue;
        };
        if c.is_zero() {
            continue;
        }
        let text = rat_decimal(&c);
        terms.push((e, c, text));
    }
    terms.sort_by_key(|t| t.0);
    let sig: Vec<String> = terms
        .iter()
        .map(|(e, _, text)| format!("{e}:{text}"))
        .collect();
    let mut vals = [0.0f64; 3];
    for (i, p) in points.iter().enumerate() {
        for (e, c, _) in &terms {
            vals[i] += c.to_f64() * p.to_f64().powi(*e as i32);
        }
    }
    format!(
        "n_terms={};sig={};lead={};top={};v0={};v1={};v2={}",
        terms.len(),
        if sig.is_empty() {
            "na".to_string()
        } else {
            sig.join(",")
        },
        sig.first().cloned().unwrap_or_else(|| "na".to_string()),
        sig.last().cloned().unwrap_or_else(|| "na".to_string()),
        fmt_g12(vals[0]),
        fmt_g12(vals[1]),
        fmt_g12(vals[2])
    )
}

fn total_degree<F: Ring>(p: &MultivariatePolynomial<F, u16>) -> usize {
    let mut best = 0usize;
    for t in p {
        let d: usize = t.exponents.iter().map(|e| e.to_u32() as usize).sum();
        best = best.max(d);
    }
    best
}

fn sig_string(entries: &[(usize, usize)]) -> String {
    let mut v = entries.to_vec();
    v.sort_unstable();
    v.iter()
        .map(|(d, m)| format!("{d}:{m}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// True when the coefficient of the lexicographically leading monomial is
/// negative. The order is fixed by variable name (x > y > z > t > others), so
/// it does not depend on Symbolica's per-process variable indexing.
fn lex_leading_negative(p: &ZPoly) -> bool {
    let names: Vec<String> = p.variables().iter().map(|v| v.to_string()).collect();
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_by_key(|&i| match names[i].as_str() {
        "x" => (0usize, String::new()),
        "y" => (1, String::new()),
        "z" => (2, String::new()),
        "t" => (3, String::new()),
        other => (4, other.to_string()),
    });
    let mut best_exp: Option<Vec<u32>> = None;
    let mut best_neg = false;
    for t in p {
        let exps: Vec<u32> = t.exponents.iter().map(|e| e.to_u32()).collect();
        let better = match &best_exp {
            None => true,
            Some(be) => {
                let mut cmp = std::cmp::Ordering::Equal;
                for &i in &order {
                    if exps[i] != be[i] {
                        cmp = exps[i].cmp(&be[i]);
                        break;
                    }
                }
                cmp == std::cmp::Ordering::Greater
            }
        };
        if better {
            best_exp = Some(exps);
            best_neg = t.coefficient.is_negative();
        }
    }
    best_neg
}

/// Signed integer content: positive gcd of the coefficients, negated when the
/// leading term is negative. This is the same unit convention FLINT/SymPy
/// report.
fn poly_content(p: &ZPoly) -> Integer {
    let mut g = Integer::from(0i128);
    for t in p {
        g = g.gcd(&t.coefficient.abs());
    }
    if g.is_zero() {
        return g;
    }
    if lex_leading_negative(p) {
        g = -g;
    }
    g
}

/// Split Symbolica's integer factor list into its unit and nonconstant
/// factors. `collect_factorization` folds the numeric content into a single
/// constant entry, but it may distribute signs into the factors; each factor
/// is normalized to a positive lex-leading coefficient and the unit is taken
/// from the input's signed content, so the reconstruction is unchanged.
fn z_factor_parts(p: &ZPoly, fl: &[(ZPoly, usize)]) -> (Integer, Vec<(ZPoly, usize)>) {
    let mut out = Vec::new();
    for (f, m) in fl {
        if f.is_constant() {
            continue;
        }
        let f = if lex_leading_negative(f) {
            -f.clone()
        } else {
            f.clone()
        };
        out.push((f, *m));
    }
    (poly_content(p), out)
}

fn int_sign(x: &Integer) -> i32 {
    if x.is_zero() {
        0
    } else if x.is_negative() {
        -1
    } else {
        1
    }
}

fn dec_mod_p(dec: &str, p: u64) -> u64 {
    let (neg, digits) = match dec.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, dec),
    };
    let mut r: u64 = 0;
    for b in digits.bytes() {
        r = ((r as u128 * 10 + (b - b'0') as u128) % p as u128) as u64;
    }
    if neg && r != 0 {
        p - r
    } else {
        r
    }
}

fn int_mod_p(x: &Integer, p: u64) -> u64 {
    dec_mod_p(&x.to_string(), p)
}

fn eval_mod(coeffs: &[i64], x: i64, p: u64) -> u64 {
    let mut acc: u64 = 0;
    for &c in coeffs.iter().rev() {
        let cc = c.rem_euclid(p as i64) as u128;
        acc = ((acc as u128 * x as u128 + cc) % p as u128) as u64;
    }
    acc
}

/// Refine an isolating interval by exact rational bisection until its width is
/// at most `tol`, then return the midpoint as an f64. The polynomial must be
/// square-free on the interval (the caller passes one irreducible factor).
fn refine_interval(
    mut lo: Rational,
    mut hi: Rational,
    f: &UnivariatePolynomial<RationalField>,
    tol: &Rational,
) -> f64 {
    if hi < lo {
        std::mem::swap(&mut lo, &mut hi);
    }
    if lo == hi {
        return lo.to_f64();
    }
    let half = Rational::new(1i128, 2i128);
    if f.evaluate(&lo).is_zero() {
        return lo.to_f64();
    }
    let mut flo = f.evaluate(&lo);
    while &hi - &lo > *tol {
        let mid = (&lo + &hi) * half.clone();
        let fm = f.evaluate(&mid);
        if fm.is_zero() {
            return mid.to_f64();
        }
        if fm.is_negative() == flo.is_negative() {
            lo = mid;
        } else {
            hi = mid;
        }
        flo = f.evaluate(&lo);
    }
    ((&lo + &hi) * half).to_f64()
}

/// Evaluate an expression at float points with `%.12g` formatting, emitting
/// `v0=...;v1=...` in order.
fn eval_points_g(expr: &Atom, names: &[&str], points: &[&[f64]]) -> String {
    let vars: Vec<Atom> = names.iter().map(|n| parse_atom(n)).collect();
    let mut parts = Vec::with_capacity(points.len());
    for (i, point) in points.iter().enumerate() {
        let mut map = HashMap::new();
        for (v, &x) in vars.iter().zip(point.iter()) {
            map.insert(v.clone(), x);
        }
        parts.push(format!("v{i}={}", fmt_g12(atom_eval(expr, &map))));
    }
    parts.join(";")
}

/// Decompose a factored expression into (base, integer multiplicity) pairs.
fn mul_factor_parts(expr: &Atom) -> Vec<(Atom, u32)> {
    match expr.as_view() {
        AtomView::Mul(m) => {
            let mut out = Vec::new();
            for child in m.iter() {
                out.extend(mul_factor_parts(&child.to_owned()));
            }
            out
        }
        AtomView::Pow(p) => {
            let (base, exp) = p.get_base_exp();
            let e = atom_eval(&exp.to_owned(), &HashMap::new());
            if e.is_finite() && e.fract() == 0.0 && (1.0..=1_000_000.0).contains(&e) {
                if e > 1.0 {
                    vec![(base.to_owned(), e as u32)]
                } else {
                    vec![(base.to_owned(), 1)]
                }
            } else {
                vec![(expr.clone(), 1)]
            }
        }
        AtomView::Num(_) => vec![],
        _ => vec![(expr.clone(), 1)],
    }
}

fn distinct_x_powers(expr: &Atom, xname: &str) -> usize {
    let terms: Vec<Atom> = match expr.as_view() {
        AtomView::Add(a) => a.iter().map(|v| v.to_owned()).collect(),
        _ => vec![expr.clone()],
    };
    let mut set = std::collections::BTreeSet::new();
    for t in terms {
        let p: ZPoly = t.to_polynomial(&Z, None);
        let d = match p.variables().iter().position(|pv| pv.to_string() == xname) {
            Some(xi) => p.degree(xi).to_u32(),
            None => 0,
        };
        set.insert(d);
    }
    set.len()
}

// ----------------------------------------------------------------------
// Phase 5D.1 Gröbner fixtures and signatures
// ----------------------------------------------------------------------

fn p51_katsura(n: usize) -> Vec<Vec<(Vec<u32>, i64)>> {
    let nv = n + 1;
    let mut out = Vec::new();
    let mut terms = vec![(vec![0u32; nv], -1i64)];
    for i in 0..nv {
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        terms.push((ex, if i == 0 { 1 } else { 2 }));
    }
    out.push(terms);
    for i in 0..n {
        let mut acc: Vec<(Vec<u32>, i64)> = vec![(vec![0u32; nv], 0)];
        for j in -(n as i64)..=(n as i64) {
            let a = j.unsigned_abs() as usize;
            let b = (i as i64 - j).unsigned_abs() as usize;
            if a > n || b > n {
                continue;
            }
            let mut ex = vec![0u32; nv];
            ex[a] += 1;
            ex[b] += 1;
            if let Some(slot) = acc.iter_mut().find(|(e, _)| *e == ex) {
                slot.1 += 1;
            } else {
                acc.push((ex, 1));
            }
        }
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        acc.push((ex, -1));
        out.push(acc);
    }
    out
}

/// `katsura(n)` exactly as the `solve_poly_system` contract states it:
/// `f0 = u0 + 2*u1 + ... + 2*un - 1` and
/// `f_i = sum_{j=-n..n} u_|j| * u_|i-j| - u_i` for `i = 1..=n`.
/// This is deliberately not the older [`p51_katsura`] fixture used by the
/// `groebner_*` families, whose equations are indexed `0..n-1`.
fn p51_katsura_std(n: usize) -> Vec<Vec<(Vec<u32>, i64)>> {
    let nv = n + 1;
    let mut out = Vec::new();
    let mut terms = vec![(vec![0u32; nv], -1i64)];
    for i in 0..nv {
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        terms.push((ex, if i == 0 { 1 } else { 2 }));
    }
    out.push(terms);
    for i in 1..=n {
        let mut acc: Vec<(Vec<u32>, i64)> = Vec::new();
        for j in -(n as i64)..=(n as i64) {
            let a = j.unsigned_abs() as usize;
            let b = (i as i64 - j).unsigned_abs() as usize;
            if a > n || b > n {
                continue;
            }
            let mut ex = vec![0u32; nv];
            ex[a] += 1;
            ex[b] += 1;
            if let Some(slot) = acc.iter_mut().find(|(e, _)| *e == ex) {
                slot.1 += 1;
            } else {
                acc.push((ex, 1));
            }
        }
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        acc.push((ex, -1));
        out.push(acc);
    }
    out
}

fn p51_cyclic(n: usize) -> Vec<Vec<(Vec<u32>, i64)>> {
    let mut out = Vec::new();
    for d in 1..=n {
        let mut terms = Vec::new();
        for start in 0..n {
            let mut ex = vec![0u32; n];
            for k in 0..d {
                ex[(start + k) % n] = 1;
            }
            terms.push((ex, 1i64));
        }
        if d == n {
            terms = vec![(vec![1u32; n], 1), (vec![0u32; n], -1)];
        }
        out.push(terms);
    }
    out
}

fn p51_expr(terms: &[(Vec<u32>, i64)], n: usize) -> String {
    p51_expr_named(terms, n, "x")
}

fn p51_expr_named(terms: &[(Vec<u32>, i64)], n: usize, prefix: &str) -> String {
    let mut parts = Vec::new();
    for (ex, c) in terms {
        if *c == 0 {
            continue;
        }
        let mut factors = Vec::new();
        if c.abs() != 1 {
            factors.push(c.abs().to_string());
        }
        for (i, &e) in ex.iter().enumerate().take(n) {
            if e == 1 {
                factors.push(format!("{prefix}{i}"));
            } else if e > 1 {
                factors.push(format!("{prefix}{i}^{e}"));
            }
        }
        let body = if factors.is_empty() {
            "1".to_string()
        } else {
            factors.join("*")
        };
        parts.push(if *c < 0 { format!("-{body}") } else { body });
    }
    parts.join("+")
}

fn p51_vars(n: usize) -> Arc<Vec<PolyVariable>> {
    Arc::new(
        (0..n)
            .map(|i| parse_atom(&format!("x{i}")).try_into().unwrap())
            .collect(),
    )
}

fn p51_vars_named(names: &[&str]) -> Arc<Vec<PolyVariable>> {
    Arc::new(
        names
            .iter()
            .map(|n| parse_atom(n).try_into().unwrap())
            .collect(),
    )
}

fn p51_grevlex_key(exp: &[u32]) -> (u64, Vec<i64>) {
    (
        exp.iter().map(|&e| e as u64).sum(),
        exp.iter().rev().map(|&e| -(e as i64)).collect(),
    )
}

fn p51_poly_sig<F: Ring>(
    p: &MultivariatePolynomial<F, u16, GrevLexOrder>,
    idx: &HashMap<String, usize>,
    fmt: &dyn Fn(&F::Element) -> String,
) -> (Vec<u32>, String) {
    let n = idx.len();
    let mut terms: Vec<(Vec<u32>, String)> = Vec::with_capacity(p.nterms());
    let mut exps = Vec::with_capacity(n);
    for i in 0..p.nterms() {
        exps.clear();
        exps.resize(n, 0u32);
        for (j, v) in p.variables().iter().enumerate() {
            let name = v.to_string();
            if let Some(&k) = idx.get(&name) {
                exps[k] = p.exponents(i)[j] as u32;
            }
        }
        terms.push((exps.clone(), fmt(&p.coefficients[i])));
    }
    terms.sort_by(|a, b| a.0.cmp(&b.0));
    let lm = terms
        .iter()
        .max_by(|a, b| p51_grevlex_key(&a.0).cmp(&p51_grevlex_key(&b.0)))
        .map(|t| t.0.clone())
        .unwrap_or_default();
    let sig = terms
        .into_iter()
        .map(|(e, c)| {
            let m = e
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",");
            format!("{c}@{m}")
        })
        .collect::<Vec<_>>()
        .join("+");
    (lm, sig)
}

fn p51_basis_sig<F: Ring>(
    basis: &[MultivariatePolynomial<F, u16, GrevLexOrder>],
    idx: &HashMap<String, usize>,
    fmt: &dyn Fn(&F::Element) -> String,
) -> String {
    let mut rows: Vec<(Vec<u32>, String)> =
        basis.iter().map(|p| p51_poly_sig(p, idx, fmt)).collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter()
        .map(|(_, s)| s)
        .collect::<Vec<_>>()
        .join("|")
}

// ----------------------------------------------------------------------
// Phase 5D.2: zero-dimensional polynomial systems over Q
//
// Symbolica's public Gröbner API is exact: F4 over GRevLex, FGLM to Lex,
// then `GroebnerBasis::solve`, which returns every solution in an algebraic
// extension of Q. There is no numeric evaluator for `root(...)` atoms, so
// the checksum evaluates each returned algebraic number here by finding the
// roots of its minimal polynomial (the same Aberth solver the numerical
// roots family uses) and selecting the embedding index in Symbolica's
// canonical order: real roots increasing, then nonreal by (Re, Im).
// ----------------------------------------------------------------------

/// Exact solutions of a zero-dimensional system over Q.
fn symbolica_solve_exact(
    gens: &[Atom],
    names: &[&str],
) -> Result<Vec<PolynomialSolution<RationalField>>, String> {
    let vars = p51_vars_named(names);
    let ideal: Vec<QGrev> = gens
        .iter()
        .map(|g| {
            g.to_polynomial(&Q, Some(vars.clone()))
                .reorder::<GrevLexOrder>()
        })
        .collect();
    let lex = GroebnerBasis::new(&ideal, false).change_order::<LexOrder>()?;
    lex.solve()
}

fn canonical_root_key(re: f64, im: f64) -> (u8, f64, f64) {
    let nonreal = im.abs() > 1e-6 * (1.0 + re.abs());
    (u8::from(nonreal), re, im)
}

/// Numeric value of an exact algebraic number produced by
/// `AlgebraicExtension::element_to_atom_simplified`.
fn algebraic_atom_numeric(atom: &Atom) -> Result<(f64, f64), String> {
    if let Some(r) = atom_rational(atom) {
        return Ok((r.to_f64(), 0.0));
    }
    let root = Root::<RationalField>::try_from(atom.as_view())
        .map_err(|e| format!("not a rational or root-of atom: {e}"))?;
    let (poly, index) = root.into_parts();
    let active: Vec<usize> = (0..poly.nvars()).filter(|&i| poly.degree(i) > 0).collect();
    if active.len() != 1 {
        return Err(format!(
            "root polynomial has {} active variables",
            active.len()
        ));
    }
    let u = poly.to_univariate_from_univariate(active[0]);
    let mut max_c = 0.0f64;
    for c in u.coefficients() {
        let v = c.to_f64().abs();
        if !v.is_finite() {
            return Err("minimal-polynomial coefficient does not fit f64".to_string());
        }
        max_c = max_c.max(v);
    }
    if max_c == 0.0 {
        return Err("zero minimal polynomial".to_string());
    }
    // Scale to unit max coefficient: the roots are unchanged and the Aberth
    // iteration avoids overflow for primitive elements with large heights.
    let uf = u.map_coeff(
        |c| Complex::new(F64(c.to_f64() / max_c), F64(0.0)),
        FloatField::<Complex<F64>>::new(),
    );
    let roots = uf.roots(2000, &F64(1e-16)).unwrap_or_else(|r| r);
    let mut found: Vec<(f64, f64)> = roots.iter().map(|z| (z.re.0, z.im.0)).collect();
    found.sort_by(|a, b| {
        canonical_root_key(a.0, a.1)
            .partial_cmp(&canonical_root_key(b.0, b.1))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if found.len() != u.degree() as usize {
        return Err(format!(
            "expected {} roots of the minimal polynomial, found {}",
            u.degree(),
            found.len()
        ));
    }
    found
        .get(index)
        .copied()
        .ok_or_else(|| format!("root index {index} out of bounds for {} roots", found.len()))
}

/// `n_real=<distinct real solutions>;r0=...;r1=...` in ascending
/// lexicographic order of the solution tuples, coordinates flattened.
/// Mirrors zym's `solve_poly_system_sig`: complex tuples are dropped,
/// branches whose relative residual exceeds 1e-6 are dropped, and near-equal
/// tuples collapse to one solution.
fn solve_poly_checksum(
    solutions: &[PolynomialSolution<RationalField>],
    names: &[&str],
    polys: &[QLex],
) -> Result<String, String> {
    let vars: Vec<PolyVariable> = names
        .iter()
        .map(|n| parse_atom(n).try_into().unwrap())
        .collect();
    let mut points: Vec<Vec<f64>> = Vec::new();
    for sol in solutions {
        let field = sol.field();
        let mut coords = Vec::with_capacity(vars.len());
        let mut is_real = true;
        for var in &vars {
            let value = sol
                .get(var)
                .ok_or_else(|| format!("solution has no value for {var}"))?;
            let atom = field.element_to_atom_simplified(value);
            let (re, im) = algebraic_atom_numeric(&atom)?;
            if !re.is_finite() || !im.is_finite() || im.abs() > 1e-9 * (1.0 + re.abs()) {
                is_real = false;
                break;
            }
            coords.push(re);
        }
        if !is_real {
            continue;
        }
        let residual = polys
            .iter()
            .map(|p| poly_relative_residual(p, &coords))
            .fold(0.0f64, f64::max);
        if !(residual <= 1e-6) {
            continue;
        }
        points.push(coords);
    }
    points.sort_by(|a, b| {
        for (x, y) in a.iter().zip(b.iter()) {
            let ord = x.total_cmp(y);
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
        }
        std::cmp::Ordering::Equal
    });
    let mut distinct: Vec<Vec<f64>> = Vec::new();
    for p in points {
        let duplicate = distinct
            .last()
            .map(|q| {
                q.iter()
                    .zip(p.iter())
                    .all(|(a, b)| (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs())))
            })
            .unwrap_or(false);
        if !duplicate {
            distinct.push(p);
        }
    }
    let mut out = format!("n_real={}", distinct.len());
    let mut index = 0usize;
    for p in &distinct {
        for &v in p {
            out.push_str(&format!(";r{index}={}", fmt_sig15(v)));
            index += 1;
        }
    }
    Ok(out)
}

/// 15 significant digits in the same shape zym's fixture emits
/// (`{:.14e}`, with exact zero printed as `0`).
fn fmt_sig15(v: f64) -> String {
    if v == 0.0 {
        "0".to_string()
    } else {
        format!("{v:.14e}")
    }
}

/// Scale-free residual `|sum a_i x^e| / sum |a_i x^e|` of a Q-polynomial.
fn poly_relative_residual(p: &QLex, point: &[f64]) -> f64 {
    let mut sum = 0.0f64;
    let mut scale = 0.0f64;
    for t in p {
        let mut term = t.coefficient.to_f64();
        for (j, &e) in t.exponents.iter().enumerate() {
            for _ in 0..e {
                term *= point[j];
            }
        }
        sum += term;
        scale += term.abs();
    }
    if scale == 0.0 {
        0.0
    } else {
        sum.abs() / scale
    }
}

// ----------------------------------------------------------------------
// Phase 5D.2: simplify_fast_10k over the shared prefix corpus
//
// The corpus is the file every leg must consume,
// benchmarks/compare/harnesses/corpus/simplify_10k.txt: the 10,000 prefix
// token streams of benchmarks/p45_simplipy/src/main.rs (single SplitMix64
// stream, seed 0x5EED5EED, depth 6), one token per line. Symbolica has no
// general `simplify` front end; its atoms are canonicalized by construction,
// so the measured pass is token -> Atom construction (constant folding and
// like-term collection happen here) followed by `Atom::expand_num`, which
// distributes numeric factors. `nodes` counts the resulting Atom tree.
// ----------------------------------------------------------------------

fn corpus_path() -> std::path::PathBuf {
    match std::env::var("SIMPLIFY_10K_CORPUS") {
        Ok(p) => std::path::PathBuf::from(p),
        Err(_) => std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../compare/harnesses/corpus/simplify_10k.txt"
        )),
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

const SIMPLIFY_FUNS: [&str; 11] = [
    "sin", "cos", "tan", "exp", "log", "abs", "sinh", "cosh", "tanh", "asin", "atan",
];

fn prefix_arity(tok: &str) -> usize {
    match tok {
        "+" | "*" | "pow" => 2,
        t if SIMPLIFY_FUNS.contains(&t) => 1,
        _ => 0,
    }
}

/// Group a flat prefix token stream into (start, end) expression spans.
fn prefix_groups(tokens: &[&str]) -> Result<Vec<(usize, usize)>, String> {
    let mut out = Vec::new();
    let mut need = 0i64;
    let mut start = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        if need == 0 {
            start = i;
            need = 1;
        }
        need -= 1;
        need += prefix_arity(tok) as i64;
        if need == 0 {
            out.push((start, i + 1));
        }
    }
    if need != 0 {
        return Err("truncated prefix stream".to_string());
    }
    Ok(out)
}

fn simplify_fun_atom(name: &str, arg: Atom) -> Atom {
    match name {
        "sin" => function!(symbol!("sin"), arg),
        "cos" => function!(symbol!("cos"), arg),
        "tan" => function!(symbol!("tan"), arg),
        "exp" => function!(symbol!("exp"), arg),
        "log" => function!(symbol!("log"), arg),
        "abs" => function!(symbol!("abs"), arg),
        "sinh" => function!(symbol!("sinh"), arg),
        "cosh" => function!(symbol!("cosh"), arg),
        "tanh" => function!(symbol!("tanh"), arg),
        "asin" => function!(symbol!("asin"), arg),
        "atan" => function!(symbol!("atan"), arg),
        _ => unreachable!("unknown corpus function {name}"),
    }
}

fn build_prefix_atom(
    tokens: &[&str],
    pos: &mut usize,
    vars: &mut HashMap<String, Atom>,
) -> Result<Atom, String> {
    let tok = *tokens
        .get(*pos)
        .ok_or_else(|| "token stream ended early".to_string())?;
    *pos += 1;
    match tok {
        "+" => {
            let a = build_prefix_atom(tokens, pos, vars)?;
            let b = build_prefix_atom(tokens, pos, vars)?;
            Ok(a + b)
        }
        "*" => {
            let a = build_prefix_atom(tokens, pos, vars)?;
            let b = build_prefix_atom(tokens, pos, vars)?;
            Ok(a * b)
        }
        "pow" => {
            let a = build_prefix_atom(tokens, pos, vars)?;
            let b = build_prefix_atom(tokens, pos, vars)?;
            Ok(a.pow(b))
        }
        t if SIMPLIFY_FUNS.contains(&t) => {
            let a = build_prefix_atom(tokens, pos, vars)?;
            Ok(simplify_fun_atom(t, a))
        }
        t if t.starts_with('x') => Ok(vars
            .entry(t.to_string())
            .or_insert_with(|| parse_atom(t))
            .clone()),
        t if t.contains('/') => {
            let (num, den) = t
                .split_once('/')
                .ok_or_else(|| format!("bad rational token {t}"))?;
            let n: i64 = num.parse().map_err(|_| format!("bad numerator {t}"))?;
            let d: i64 = den.parse().map_err(|_| format!("bad denominator {t}"))?;
            Ok(Atom::num((n, d)))
        }
        t => {
            let v: i64 = t.parse().map_err(|_| format!("bad token {t}"))?;
            Ok(Atom::num(v))
        }
    }
}

fn atom_nodes(expr: &Atom) -> usize {
    match expr.as_view() {
        AtomView::Num(_) | AtomView::Var(_) => 1,
        AtomView::Add(a) => 1 + a.iter().map(|c| atom_nodes(&c.to_owned())).sum::<usize>(),
        AtomView::Mul(m) => 1 + m.iter().map(|c| atom_nodes(&c.to_owned())).sum::<usize>(),
        AtomView::Pow(p) => {
            let (base, exp) = p.get_base_exp();
            1 + atom_nodes(&base.to_owned()) + atom_nodes(&exp.to_owned())
        }
        AtomView::Fun(f) => 1 + f.iter().map(|c| atom_nodes(&c.to_owned())).sum::<usize>(),
    }
}

/// Process every expression span once; returns (processed, node total).
fn run_simplify_corpus(tokens: &[&str], groups: &[(usize, usize)]) -> (usize, u64) {
    let mut vars: HashMap<String, Atom> = HashMap::new();
    let mut ok = 0usize;
    let mut nodes = 0u64;
    for &(start, end) in groups {
        let mut pos = start;
        if let Ok(expr) = build_prefix_atom(tokens, &mut pos, &mut vars) {
            if pos == end {
                let out = expr.expand_num();
                nodes += atom_nodes(&out) as u64;
                ok += 1;
            }
        }
    }
    (ok, nodes)
}

/// The shared `bigint_mul` fixture: little-endian 64-bit limbs
/// `seed*(i+1) + 0x9E3779B97F4A7C15 | 1`, `ceil(bits/64)` of them.
fn symbolica_big_int(bits: usize, seed: u64) -> Integer {
    let mut value = Integer::from(0u64);
    for i in 0..bits.div_ceil(64) {
        let limb = seed
            .wrapping_mul(i as u64 + 1)
            .wrapping_add(0x9E37_79B9_7F4A_7C15)
            | 1;
        value = (value << 64u32) + Integer::from(limb);
    }
    value
}

fn main() {
    let zp = Zp::new(P);

    // ------------------------------------------------------------------
    // Phase 5D.2: big integers
    // ------------------------------------------------------------------
    if enabled("bigint_mul") {
        for bits in [1024usize, 16_384, 131_072] {
            let a = symbolica_big_int(bits, 0x1234_5678);
            let b = symbolica_big_int(bits, 0x9abc_def0);
            timed(
                "bigint_mul",
                &format!("{{\"bits\":{bits}}}"),
                if bits < 4096 { 20 } else { 10 },
                || &a * &b,
                |c| format!("{}", c.to_string().len()),
                "Symbolica Integer (malachite backend) multiply",
            );
        }
    }

    if enabled("fateman_z") {
        for d in [8u32, 10, 12, 14] {
            let f = parse_z(&format!("(1+x+y+z+t)^{d}"));
            let fp1 = parse_z(&format!("(1+x+y+z+t)^{d}+1"));
            timed(
                "fateman_z",
                &format!("{{\"d\":{d},\"in_terms\":{}}}", f.nterms()),
                if d <= 10 { 5 } else { 2 },
                || &f * &fp1,
                |c| format!("{}", c.nterms()),
                "Symbolica integer polynomial multiply",
            );
        }
    }

    if enabled("fateman_zp") {
        for d in [10u32, 15, 20] {
            let f = parse_fp(&format!("(1+x+y+z+t)^{d}"), &zp);
            let fp1 = parse_fp(&format!("(1+x+y+z+t)^{d}+1"), &zp);
            timed(
                "fateman_zp",
                &format!("{{\"d\":{d},\"p\":{P},\"in_terms\":{}}}", f.nterms()),
                if d <= 15 { 5 } else { 2 },
                || &f * &fp1,
                |c| format!("{}", c.nterms()),
                "Symbolica finite-field polynomial multiply",
            );
        }
    }

    if enabled("univar_mul_z") {
        for len in [100usize, 500, 2000] {
            let a = parse_z(&univar_string(len, 37, 11));
            let b = parse_z(&univar_string(len, 91, 7));
            timed(
                "univar_mul_z",
                &format!("{{\"len\":{len}}}"),
                if len <= 500 { 10 } else { 3 },
                || &a * &b,
                |c| format!("{}", c.nterms()),
                "Symbolica univariate integer multiply",
            );
        }
    }

    if enabled("sparse_mul_zp") {
        for (terms, seed_a, seed_b, base) in [
            (1000usize, 0xA1u64, 0xB2u64, 5usize),
            (4000, 0xC3, 0xD4, 2),
        ] {
            let a = parse_fp(&sparse_string(terms, seed_a), &zp);
            let b = parse_fp(&sparse_string(terms, seed_b), &zp);
            timed(
                "sparse_mul_zp",
                &format!("{{\"vars\":3,\"terms\":{terms},\"p\":{P}}}"),
                base,
                || &a * &b,
                |c| format!("{}", c.nterms()),
                "Symbolica sparse finite-field multiply",
            );
        }
    }

    if enabled("gcd_z") || enabled("gcd_zp") {
        let fixtures = [
            ("small", "x+y+z+1", "x^2*y+y*z^2+3", "x*y*z+z^2+5"),
            (
                "medium",
                "x^2*y+y^2*z+z^2*x+x*y*z+x+y+z+1",
                "x^2*z+y^2*x+z^2+x*y+3",
                "x*y^2+y*z^2+x*z+y+5",
            ),
        ];
        for (label, g_str, p_str, q_str) in fixtures {
            let g = parse_z(g_str);
            let a = &g * &parse_z(p_str);
            let b = &g * &parse_z(q_str);
            if enabled("gcd_z") {
                timed(
                    "gcd_z",
                    &format!(
                        "{{\"size\":\"{label}\",\"vars\":3,\"a_terms\":{},\"b_terms\":{}}}",
                        a.nterms(),
                        b.nterms()
                    ),
                    if label == "small" { 10 } else { 5 },
                    || a.gcd(&b),
                    |d| format!("{}", d.nterms()),
                    "Symbolica integer GCD",
                );
            }
            let gf = parse_fp(g_str, &zp);
            let af = &gf * &parse_fp(p_str, &zp);
            let bf = &gf * &parse_fp(q_str, &zp);
            if enabled("gcd_zp") {
                timed(
                    "gcd_zp",
                    &format!(
                        "{{\"size\":\"{label}\",\"vars\":3,\"p\":{P},\"a_terms\":{},\"b_terms\":{}}}",
                        af.nterms(),
                        bf.nterms()
                    ),
                    if label == "small" { 20 } else { 5 },
                    || af.gcd(&bf),
                    |d| format!("{}", d.nterms()),
                    "Symbolica finite-field GCD",
                );
            }
        }
    }

    // ------------------------------------------------------------------
    // Phase 5C.1: power series (limit/integrate/summation are absent)
    // ------------------------------------------------------------------
    if enabled("calc_series") {
        let xs = atom_symbol("x");
        let xa = Atom::from(xs);
        let points = [
            Rational::new(13i128, 100i128),
            Rational::new(-21i128, 100i128),
            Rational::new(37i128, 100i128),
        ];
        let cases: [(&str, u32, &str); 6] = [
            ("exp_sin_12", 12, "exp(sin(x))"),
            ("tan_16", 16, "tan(x)"),
            ("inv_sin_laurent_12", 12, "1/sin(x)"),
            ("log_cos_12", 12, "log(cos(x))"),
            ("sqrt_1_plus_sin_10", 10, "sqrt(1+sin(x))"),
            ("symbolic_param_8", 8, "exp(a*x)*sin(b*x)"),
        ];
        for (variant, order, text) in cases {
            let mut expr = parse_atom(text);
            if variant == "symbolic_param_8" {
                expr = expr.replace_multiple([
                    Replacement::new(parse_atom("a"), Atom::num((17i64, 10i64))),
                    Replacement::new(parse_atom("b"), Atom::num((9i64, 10i64))),
                ]);
            }
            let depth = SeriesDepth::absolute((order - 1) as i64);
            timed(
                "calc_series",
                &format!("{{\"variant\":\"{variant}\"}}"),
                3,
                || {
                    expr.series(xs, 0, depth.clone())
                        .expect("series expansion")
                        .to_atom()
                },
                |out| calc_series_checksum(out, &xa, order as i64, &points),
                "Symbolica Atom::series absolute depth order-1; exact \
                 coefficients + 3-point evaluations",
            );
        }
    }

    for (case, variants, reason) in [
        (
            "calc_limit",
            &[
                "sin_over_x",
                "tan_minus_sin",
                "euler_e",
                "gruntz_exp_ratio",
                "x_log_x",
            ][..],
            "Symbolica 3.0.2 has no limit/gruntz API",
        ),
        (
            "calc_integrate",
            &[
                "rational_x4",
                "rational_hermite",
                "ibp_x2_sin",
                "ibp_exp_cos",
                "def_improper_atan",
            ][..],
            "Symbolica 3.0.2 has no symbolic integration API",
        ),
        (
            "calc_sum",
            &["poly_k3", "gosper_telescope", "gosper_k_2k"][..],
            "Symbolica 3.0.2 has no Gosper/summation API",
        ),
    ] {
        if enabled(case) {
            for variant in variants {
                emit_skip(case, &format!("{{\"variant\":\"{variant}\"}}"), reason);
            }
        }
    }

    // ------------------------------------------------------------------
    // Phase 4 parity suites
    // ------------------------------------------------------------------
    // Params mirror the measuring legs so skipped groups merge with the
    // zym/FLINT/SymPy records instead of becoming phantom unverified groups.
    let skip_variants: &[(&str, &[&str])] = &[
        (
            "trig_morrie",
            &["{\"func\":\"fu\"}", "{\"func\":\"trigsimp\"}"],
        ),
        (
            "trig_nested",
            &[
                "{\"func\":\"fu\"}",
                "{\"func\":\"trigsimp\"}",
                "{\"func\":\"simplify\"}",
            ],
        ),
        (
            "trig_identities_batch",
            &[
                "{\"func\":\"fu\",\"n\":10}",
                "{\"func\":\"trigsimp\",\"n\":10}",
            ],
        ),
        (
            "simplify_nontrig_fastskip",
            &[
                "{\"func\":\"fu\",\"terms\":500}",
                "{\"func\":\"trigsimp\",\"terms\":500}",
            ],
        ),
    ];
    for (case, variants) in skip_variants {
        if enabled(case) {
            for params in *variants {
                emit_skip(
                    case,
                    params,
                    "Symbolica has no Fu/trigsimp/simplify front end",
                );
            }
        }
    }

    if enabled("rules_expand") {
        for d in [8u32, 12] {
            let expr = parse_atom(&format!("(1+x+y+z)^{d}"));
            timed(
                "rules_expand",
                &format!("{{\"d\":{d},\"vars\":4}}"),
                if d <= 8 { 10 } else { 3 },
                || expr.expand(),
                |out| {
                    format!(
                        "{};ops=na;terms={}",
                        expr_checksum(
                            out,
                            &["x", "y", "z"],
                            &[&[0.21, 0.34, 0.47], &[-0.53, 0.17, 0.61], &[1.3, 0.9, -0.7],]
                        ),
                        add_terms(out)
                    )
                },
                "Symbolica Atom::expand",
            );
        }
    }

    if enabled("rules_cancel") {
        timed(
            "rules_cancel",
            "{\"vars\":3,\"deg\":6}",
            1,
            || {
                parse_atom("((x^2*y+z^2+3)*(x^3+y^3+z^3+1))/((x*y^2+z^3+5)*(x^3+y^3+z^3+1))")
                    .cancel()
            },
            |out| {
                format!(
                    "{};ops=na;terms={}",
                    expr_checksum(
                        out,
                        &["x", "y", "z"],
                        &[&[0.21, 0.34, 0.47], &[-0.53, 0.17, 0.61], &[1.3, 0.9, -0.7]]
                    ),
                    add_terms(out)
                )
            },
            "Symbolica parse+normalize+cancel (parser cancels G early)",
        );
    }

    if enabled("ac_replace_sum") {
        let mut hit_terms = Vec::new();
        for i in 0..500usize {
            let a = format!("(x+{}/1000)", i + 1);
            let c = i + 2;
            hit_terms.push(format!("{c}*sin({a})*cos(y)"));
            hit_terms.push(format!("{c}*cos({a})*sin(y)"));
        }
        let hit_sum = parse_atom(&hit_terms.join("+"));
        let mut miss_terms = Vec::new();
        for i in 0..1000usize {
            miss_terms.push(format!("{}*sin((x+{}/1000))*cos(y)", i + 1, i + 1));
        }
        let miss_sum = parse_atom(&miss_terms.join("+"));
        for (_label, expr, expected, base) in
            [("hit", hit_sum, 500usize, 5usize), ("miss", miss_sum, 0, 3)]
        {
            timed(
                "ac_replace_sum",
                &format!("{{\"rule\":\"pair\",\"terms\":1000,\"hits\":{expected}}}"),
                base,
                || pair_scan(&expr),
                |(out, hits)| {
                    format!(
                        "hits={hits};{};ops=na",
                        expr_checksum(out, &["x", "y"], &[&[0.37, 0.83], &[1.11, -0.41]])
                    )
                },
                "Symbolica match_iter pair scan",
            );
        }

        let mut pow_hit = Vec::new();
        let mut pow_miss = Vec::new();
        for i in 0..1000usize {
            pow_hit.push(format!("sin((x+{}/1000))^2", i + 1));
            pow_miss.push(format!("cos((x+{}/1000))^2", i + 1));
        }
        let pow_hit = parse_atom(&pow_hit.join("+"));
        let pow_miss = parse_atom(&pow_miss.join("+"));
        let pat = parse_atom("sin(x_)^2");
        let rhs = parse_atom("1-cos(x_)^2");
        for (expr, expected) in [(pow_hit, 1000usize), (pow_miss, 0)] {
            timed(
                "ac_replace_sum",
                &format!("{{\"rule\":\"pow\",\"terms\":1000,\"hits\":{expected}}}"),
                3,
                || {
                    let mut builder = expr.replace(pat.clone());
                    builder.with(rhs.clone())
                },
                |out| {
                    format!(
                        "hits={expected};{};ops=na",
                        expr_checksum(out, &["x"], &[&[0.37], &[1.11]])
                    )
                },
                "Symbolica replace_all sin(x_)^2",
            );
        }
    }

    if enabled("diff_nested") {
        let expr = parse_atom("exp(sin(x*y)+log(1+x^2+z^2))/sqrt(1+cos(y*z)^2)");
        let x = atom_symbol("x");
        for (order, base) in [(1usize, 5usize), (2, 2)] {
            timed(
                "diff_nested",
                &format!("{{\"order\":{order},\"var\":\"x\"}}"),
                base,
                || {
                    let mut d = expr.clone();
                    for _ in 0..order {
                        d = d.derivative(x);
                    }
                    d
                },
                |out| {
                    format!(
                        "{};ops=na",
                        expr_checksum(
                            out,
                            &["x", "y", "z"],
                            &[&[0.31, 0.47, 0.29], &[0.13, -0.27, 0.62]]
                        )
                    )
                },
                "Symbolica Atom::derivative",
            );
        }
    }

    if enabled("jacobian_5var") {
        let names = ["u", "v", "w", "p", "q"];
        let vars: Vec<Atom> = names.iter().map(|n| parse_atom(n)).collect();
        let var_syms = [
            atom_symbol("u"),
            atom_symbol("v"),
            atom_symbol("w"),
            atom_symbol("p"),
            atom_symbol("q"),
        ];
        let fs: Vec<Atom> = [
            "u*v+sin(u*w)+exp(3*p/10)-log(q+3)+w^3+tanh(u+q)",
            "cos(u*v)+sinh(w)+p^2*q+1/(1+q^2)",
            "exp(-u^2)*cos(p*q)+log(2+v^2)",
            "sqrt(1+u^2+v^2)+atan(w*p)+q^3",
            "tanh(u*v*w)+sin(p+q)+exp(q/5)+u^2",
        ]
        .iter()
        .map(|s| parse_atom(s))
        .collect();
        let point = [0.37f64, 0.83, 1.21, 0.64, 0.52];
        timed(
            "jacobian_5var",
            "{\"vars\":5,\"entries\":25}",
            5,
            || {
                let mut flat = Vec::with_capacity(25);
                for f in &fs {
                    for v in &var_syms {
                        flat.push(f.derivative(v.clone()));
                    }
                }
                flat
            },
            |flat| {
                let mut map = HashMap::new();
                for (v, &x) in vars.iter().zip(point.iter()) {
                    map.insert(v.clone(), x);
                }
                let body = flat
                    .iter()
                    .enumerate()
                    .map(|(i, e)| format!("j{i}={:.12e}", atom_eval(e, &map)))
                    .collect::<Vec<_>>()
                    .join(";");
                format!("{body};ops=na")
            },
            "Symbolica 25 derivative calls",
        );
    }

    if enabled("jit_eval_medium") {
        let expr = parse_atom(
            "3*x^3-2*x^2+5*x+7*y^2+11+sin(x)*cos(x*y)+tan(sin(x))*exp(-y^2)+log(1+x^2)*sqrt(1+y^2)+atan(x*y)*tanh(x+y^3)+abs(x*y^2)*2+sin(x)^2",
        );
        let vars = [parse_atom("x"), parse_atom("y")];
        timed(
            "jit_eval_medium",
            "{\"phase\":\"compile\",\"tier\":\"cpu\"}",
            5,
            || build_evaluator(&expr, &vars),
            |_| "instrs=na;slots=na;backend=symbolica-evaluator".to_string(),
            "Symbolica optimized ExpressionEvaluator<f64>",
        );
        let mut ev = build_evaluator(&expr, &vars);
        for n_pts in [1024usize, 65_536, 1_000_000] {
            let xs: Vec<f64> = (0..n_pts)
                .map(|i| 0.2 + 0.5 * ((i % 97) as f64) / 97.0)
                .collect();
            let ys: Vec<f64> = (0..n_pts)
                .map(|i| 0.3 + 0.4 * ((i % 89) as f64) / 89.0)
                .collect();
            let mut out = vec![0.0f64; n_pts];
            timed_out(
                "jit_eval_medium",
                &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"cpu\"}}"),
                if n_pts >= 1_000_000 {
                    2
                } else if n_pts >= 65_536 {
                    5
                } else {
                    50
                },
                &mut out,
                |o| {
                    for i in 0..n_pts {
                        o[i] = ev.evaluate_single(&[xs[i], ys[i]]);
                    }
                },
                "Symbolica scalar evaluator loop",
            );
        }
        for n_pts in [65_536usize, 1_000_000] {
            emit_skip(
                "jit_eval_medium",
                &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"),
                "Symbolica 3.0.2 exposes no GPU/WebGPU batch evaluator; only the CPU \
                 ExpressionEvaluator is available",
            );
        }
    }

    if enabled("jit_eval_large_dag") {
        let expr = parse_atom(&large_dag_string());
        let vars: Vec<Atom> = (0..6).map(|i| parse_atom(&format!("v{i}"))).collect();
        timed(
            "jit_eval_large_dag",
            "{\"phase\":\"compile\",\"variant\":\"default\"}",
            3,
            || build_evaluator(&expr, &vars),
            |_| "instrs=na;slots=na;backend=symbolica-evaluator".to_string(),
            "Symbolica evaluator for the shared-pair DAG",
        );
        let mut ev = build_evaluator(&expr, &vars);
        let n_pts = 65_536usize;
        let data: Vec<Vec<f64>> = (0..6)
            .map(|j| {
                let period = 89 + 7 * j;
                (0..n_pts)
                    .map(|i| 0.1 * (j as f64 + 1.0) + 0.3 * ((i % period) as f64) / period as f64)
                    .collect()
            })
            .collect();
        let mut out = vec![0.0f64; n_pts];
        timed_out(
            "jit_eval_large_dag",
            &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"cpu\"}}"),
            5,
            &mut out,
            |o| {
                for i in 0..n_pts {
                    o[i] = ev.evaluate_single(&[
                        data[0][i], data[1][i], data[2][i], data[3][i], data[4][i], data[5][i],
                    ]);
                }
            },
            "Symbolica scalar evaluator loop on ~1,000 ops",
        );
        for variant in ["nocpe", "noreuse", "scalar"] {
            emit_skip(
                "jit_eval_large_dag",
                &format!("{{\"phase\":\"compile\",\"variant\":\"{variant}\"}}"),
                "Symbolica's ExpressionEvaluator has a single compile path; no CPE/reuse/\
                 scalar variants exist to measure",
            );
        }
        emit_skip(
            "jit_eval_large_dag",
            &format!("{{\"phase\":\"eval\",\"n_pts\":{n_pts},\"tier\":\"gpu-f32\"}}"),
            "Symbolica 3.0.2 exposes no GPU/WebGPU batch evaluator; only the CPU \
             ExpressionEvaluator is available",
        );
    }

    if enabled("jit_bode_50stage") {
        for params in [
            "{\"phase\":\"solve\",\"nodes\":50}",
            "{\"phase\":\"compile\",\"nodes\":50}",
            "{\"phase\":\"sweep\",\"n_freq\":100000}",
            "{\"phase\":\"end2end\",\"n_freq\":100000}",
        ] {
            emit_skip(
                "jit_bode_50stage",
                params,
                "Symbolica path does not expose an MNA ladder builder, a transfer-function \
                 compiler or a complex batch evaluator",
            );
        }
    }

    if enabled("solve_univar") {
        let x = parse_atom("x");
        for (label, text) in [
            ("quad", "x^2-5*x+6"),
            ("factored5", "(x-1)*(x-2)*(x-3)*(x-4)*(x-5)"),
        ] {
            let eq = parse_atom(text);
            timed(
                "solve_univar",
                &format!("{{\"eq\":\"{label}\"}}"),
                10,
                || {
                    Atom::solve(std::slice::from_ref(&eq))
                        .wrt(std::slice::from_ref(&x))
                        .ok()
                        .map(|set| solution_atoms(&set))
                },
                |vals| constant_checksum(vals.as_deref().unwrap_or(&[]), false),
                "Symbolica Atom::solve",
            );
        }
        let e1 = parse_atom("exp(x)-3");
        let e2 = parse_atom("log(x)-5");
        let solve_exp_log = || {
            let mut vals = Vec::new();
            for eq in [&e1, &e2] {
                if let Ok(set) = Atom::solve(std::slice::from_ref(eq)).wrt(std::slice::from_ref(&x))
                {
                    for s in set.iter() {
                        if let Some((_, a)) = s.iter().next() {
                            vals.push(a.clone());
                        }
                    }
                }
            }
            vals
        };
        if solve_exp_log().is_empty() {
            emit_skip(
                "solve_univar",
                "{\"eq\":\"exp_log\"}",
                "Symbolica Atom::solve returns no branches for transcendental isolation",
            );
        } else {
            timed(
                "solve_univar",
                "{\"eq\":\"exp_log\"}",
                10,
                solve_exp_log,
                |vals| constant_checksum(vals, false),
                "Symbolica exp/log isolation",
            );
        }
    }

    if enabled("solve_lin_sys_16") {
        let vars: Vec<Atom> = (0..16).map(|i| parse_atom(&format!("v{i}"))).collect();
        let build = |diag_base: i64| -> Vec<Atom> {
            let mut eqs = Vec::with_capacity(16);
            for i in 0..16usize {
                let comp = i / 8;
                let local = i % 8;
                let mut terms = vec![format!("{}*v{i}", diag_base + i as i64)];
                if local + 1 < 8 {
                    terms.push(format!("v{}", i + 1));
                    terms.push(format!("2*v{i}"));
                }
                if local + 3 < 8 {
                    terms.push(format!("-v{}", i + 3));
                }
                let b = ((comp as i64 * 8 + local as i64) * 7 + 3) % 11 - 5;
                terms.push(format!("{}", -b));
                eqs.push(parse_atom(&terms.join("+")));
            }
            eqs
        };
        for (regime, diag_base, base) in [("small", 10i64, 5usize), ("large", 10_000, 1)] {
            let eqs = build(diag_base);
            timed(
                "solve_lin_sys_16",
                &format!(
                    "{{\"vars\":16,\"components\":2,\"component_size\":8,\"regime\":\"{regime}\"}}"
                ),
                base,
                || solve_values(&eqs, &vars),
                |sol| match sol {
                    Some(vals) => constant_checksum(vals, true),
                    None => "n=0".to_string(),
                },
                "Symbolica Atom::solve linear system",
            );
        }
    }

    // ------------------------------------------------------------------
    // Phase 5A/5B parity suites
    //
    // Base repetitions follow the catalog: 5 for cheap cases, 3 for
    // degree >= 20 or exact big-integer output.
    // ------------------------------------------------------------------

    if enabled("factor_fp") {
        let fixtures: [(&str, i64, &[i64]); 4] = [
            (
                "deg20_p998244353",
                998_244_353,
                &[
                    249964945, 668811272, 635716658, 300684202, 852387096, 23165217, 985920411,
                    288240712, 135891660, 550722938, 811684686, 700310243, 660492823, 914903503,
                    827348088, 258127141, 800162840, 287824407, 931622020, 809351723, 1,
                ],
            ),
            (
                "deg40_p998244353",
                998_244_353,
                &[
                    534099514, 769667083, 266553322, 162798068, 938666405, 829591444, 923542682,
                    43684076, 326733940, 490887197, 169525620, 108754817, 957355555, 388022525,
                    437521037, 747266647, 145046641, 116097140, 416615662, 601499422, 890324958,
                    252892918, 89069592, 728480576, 536678695, 845966686, 550501891, 986753506,
                    237419715, 892484050, 228353367, 333297162, 123115287, 434984486, 194409225,
                    498941584, 703209758, 862658768, 452093202, 269939587, 1,
                ],
            ),
            (
                "deg20_p65537",
                65_537,
                &[
                    65203, 38826, 5422, 50803, 61034, 17028, 44114, 29139, 50551, 52165, 44727,
                    44220, 24446, 29794, 21211, 63522, 53976, 31795, 37488, 47497, 1,
                ],
            ),
            (
                "deg40_p65537",
                65_537,
                &[
                    15145, 15520, 15816, 43689, 35188, 40931, 51322, 25928, 52809, 17659, 23392,
                    34430, 64730, 50576, 57014, 4360, 20948, 18740, 53241, 23084, 21623, 39428,
                    5879, 19768, 10160, 17356, 47466, 31386, 28820, 13784, 33306, 18790, 4378,
                    22880, 63176, 35259, 21443, 33446, 62969, 4204, 1,
                ],
            ),
        ];
        for (variant, p, coeffs) in fixtures {
            let zp = Zp::new(p as u32);
            let f = fppoly_from_coeffs(coeffs, &zp);
            timed(
                "factor_fp",
                &format!("{{\"variant\":\"{variant}\",\"p\":{p}}}"),
                3,
                || f.factor(),
                |fl| {
                    let mut entries = Vec::new();
                    for (fac, m) in fl {
                        if fac.is_constant() {
                            continue;
                        }
                        entries.push((total_degree(fac), *m));
                    }
                    format!(
                        "n_factors={};sig={};fx7={}",
                        entries.len(),
                        sig_string(&entries),
                        eval_mod(coeffs, 7, p as u64)
                    )
                },
                "Symbolica MultivariatePolynomial<Zp>::factor over F_p",
            );
        }
    }

    if enabled("factor_z") {
        let mut cyclo = vec![0i64; 25];
        cyclo[0] = -1;
        cyclo[24] = 1;
        let fixtures: Vec<(&str, Vec<i64>)> = vec![
            ("cyclotomic_24", cyclo),
            (
                "non_monic_prod",
                vec![-60, 284, -255, -368, 459, -102, 36, 216],
            ),
            (
                "swinnerton_dyer_s3",
                vec![576, 0, -960, 0, 352, 0, -40, 0, 1],
            ),
            (
                "swinnerton_dyer_s4",
                vec![
                    46225, 0, -5596840, 0, 13950764, 0, -7453176, 0, 1513334, 0, -141912, 0, 6476,
                    0, -136, 0, 1,
                ],
            ),
        ];
        for (variant, coeffs) in fixtures {
            let f = zpoly_from_coeffs(&coeffs);
            timed(
                "factor_z",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                3,
                || f.factor(),
                |fl| {
                    let (unit, facts) = z_factor_parts(&f, fl);
                    let entries: Vec<(usize, usize)> = facts
                        .iter()
                        .map(|(fac, m)| (total_degree(fac), *m))
                        .collect();
                    let mut evals: Vec<Rational> = facts
                        .iter()
                        .map(|(fac, _)| exact_eval_named(fac, &[("x", 13)]))
                        .collect();
                    evals.sort();
                    format!(
                        "unit={};n_factors={};sig={};evals={}",
                        unit,
                        facts.len(),
                        sig_string(&entries),
                        evals
                            .iter()
                            .map(rat_decimal)
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                },
                "Symbolica integer factorization; unit is the signed content, factor sign normalized",
            );
        }
    }

    if enabled("factor_mpoly") {
        for (variant, text) in [
            ("bivar_deg6", "(x^2+y^2-1)*(x+2*y+3)^2*(2*x-y+1)"),
            ("trivar_lcc", "(2*x*y-z^2+3)*(x^2+y*z+1)*(y+z-2)"),
        ] {
            let f = parse_z(text);
            timed(
                "factor_mpoly",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                3,
                || f.factor(),
                |fl| {
                    let (unit, facts) = z_factor_parts(&f, fl);
                    let entries: Vec<(usize, usize)> = facts
                        .iter()
                        .map(|(fac, m)| (total_degree(fac), *m))
                        .collect();
                    let mut evals: Vec<Rational> = facts
                        .iter()
                        .map(|(fac, _)| {
                            exact_eval_named(fac, &[("x", 3), ("y", 5), ("z", 7)])
                        })
                        .collect();
                    evals.sort();
                    format!(
                        "unit={};n_factors={};sig={};evals={}",
                        unit,
                        facts.len(),
                        sig_string(&entries),
                        evals
                            .iter()
                            .map(rat_decimal)
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                },
                "Symbolica multivariate integer factorization; unit is the signed content, factor sign normalized",
            );
        }
    }

    if enabled("resultant_z") {
        let f = zpoly_from_coeffs(&[3, -5, 2, 4, -7, 1, -3, 2, 1]);
        let g = zpoly_from_coeffs(&[-7, 2, -3, 6, 1, -2, 4, -1, 3]);
        let fu = f.to_univariate_from_univariate(variable_index(&f, "x"));
        let gu = g.to_univariate_from_univariate(variable_index(&g, "x"));
        timed(
            "resultant_z",
            "{\"variant\":\"univar_deg8\",\"p\":0}",
            3,
            || fu.resultant(&gu),
            |res| {
                format!(
                    "sign={};bits={};modp={};res={}",
                    int_sign(res),
                    res.significant_bits(),
                    int_mod_p(res, P as u64),
                    res
                )
            },
            "Symbolica UnivariatePolynomial<IntegerRing>::resultant (Lazard-Ducos)",
        );

        let f = parse_z("x^5+x^3*y^2-2*x*y^4+y^5+x^2+3*y-1");
        let g = parse_z("x^4*y+2*x^3-x*y^3+y^4+x*y-2");
        let fu = f.to_univariate(variable_index(&f, "x"));
        let gu = g.to_univariate(variable_index(&g, "x"));
        timed(
            "resultant_z",
            "{\"variant\":\"bivar_deg5\",\"p\":0}",
            3,
            || fu.resultant_crt(&gu),
            |res| {
                let yi = variable_index(res, "y");
                let deg = res.degree(yi).to_u32();
                let mut bits = 0u64;
                for t in res {
                    bits = bits.max(t.coefficient.significant_bits());
                }
                let eval5 = exact_eval_named(res, &[("y", 5)]);
                format!(
                    "deg={deg};bits={bits};eval5={};n_terms={}",
                    rat_decimal(&eval5),
                    res.nterms()
                )
            },
            "Symbolica resultant_crt on UnivariatePolynomial<PolynomialRing<IntegerRing>>",
        );
    }

    if enabled("discriminant_z") {
        for (variant, coeffs) in [
            ("deg6", vec![-3i64, 1, 4, 0, -5, 0, 1]),
            ("deg8", vec![7i64, 1, -1, 0, 2, 0, -3, 0, 1]),
        ] {
            let p = zpoly_from_coeffs(&coeffs);
            let u = p.to_univariate_from_univariate(0);
            timed(
                "discriminant_z",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                3,
                || {
                    let d = u.derivative();
                    let res = u.resultant(&d);
                    let n = u.degree() as i64;
                    let signed = if (n * (n - 1) / 2) % 2 == 0 {
                        res
                    } else {
                        -res
                    };
                    Z.quot(&signed, &u.lcoeff())
                },
                |disc| {
                    format!(
                        "sign={};bits={};modp={};disc={}",
                        int_sign(disc),
                        disc.significant_bits(),
                        int_mod_p(disc, P as u64),
                        disc
                    )
                },
                "No Symbolica discriminant API: computed as (-1)^(n(n-1)/2) res(f,f')/lc(f)",
            );
        }
    }

    if enabled("isolate_real_roots") {
        let fixtures: [(&str, Vec<i64>); 3] = [
            (
                "wilkinson_8",
                vec![40320, -109584, 118124, -67284, 22449, -4536, 546, -36, 1],
            ),
            ("quintic", vec![-1, -1, 0, 0, 0, 1]),
            (
                "deg12_mixed",
                vec![
                    600, -110, 435, -743, -41, -452, 156, 166, 16, -14, -15, 1, 1,
                ],
            ),
        ];
        for (variant, coeffs) in fixtures {
            let p = zpoly_from_coeffs(&coeffs);
            timed(
                "isolate_real_roots",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || {
                    // Isolate each irreducible factor separately: a shared
                    // endpoint with another factor's root would otherwise be
                    // mistaken for this interval's root during refinement.
                    let mut mids: Vec<f64> = Vec::new();
                    for (fac, _) in p.factor() {
                        if fac.is_constant() {
                            continue;
                        }
                        let u = fac.to_univariate_from_univariate(variable_index(&fac, "x"));
                        let ur = u.map_coeff(|c| c.to_rational(), Q);
                        let tol = Rational::new(1i128, 16_777_216i128);
                        for (lo, hi, _) in u.isolate_real_root_intervals() {
                            mids.push(refine_interval(lo, hi, &ur, &tol));
                        }
                    }
                    mids.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    mids
                },
                |mids| {
                    let body = mids
                        .iter()
                        .enumerate()
                        .map(|(i, m)| format!("m{i}={m:.9}"))
                        .collect::<Vec<_>>()
                        .join(";");
                    format!("n_real={};{body}", mids.len())
                },
                "Symbolica per-factor isolate_real_root_intervals + exact rational bisection to width 2^-24",
            );
        }
    }

    if enabled("numerical_roots") {
        let fixtures: [(&str, Vec<i64>); 2] = [
            ("deg10", vec![31, -29, 23, -19, 17, -13, 11, -7, 5, -3, 1]),
            (
                "deg20",
                vec![
                    -14400, 0, 0, 0, 21076, 0, 0, 0, -7645, 0, 0, 0, 1023, 0, 0, 0, -55, 0, 0, 0, 1,
                ],
            ),
        ];
        for (variant, coeffs) in fixtures {
            let p = zpoly_from_coeffs(&coeffs);
            let u = p.to_univariate_from_univariate(0);
            let uf = u.map_coeff(
                |c| Complex::new(F64(c.to_rational().to_f64()), F64(0.0)),
                FloatField::<Complex<F64>>::new(),
            );
            // Double-double evaluation for the residual: f64 Horner at a root
            // loses the small value to cancellation.
            let ufd = u.map_coeff(
                |c| {
                    Complex::new(
                        DoubleFloat::from(c.to_rational().to_f64()),
                        DoubleFloat::from(0.0),
                    )
                },
                FloatField::from_rep(Complex::new(DoubleFloat::from(0.0), DoubleFloat::from(0.0))),
            );
            let degree = u.degree();
            timed(
                "numerical_roots",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                if degree >= 20 { 3 } else { 5 },
                || uf.roots(1000, &F64(1e-15)).unwrap_or_else(|r| r),
                |roots| {
                    let mut sre = 0.0;
                    let mut sabs = 0.0;
                    let mut sim = 0.0;
                    let mut sabsim = 0.0;
                    let mut maxres = 0.0f64;
                    for r in roots {
                        let re = r.re.0;
                        let im = r.im.0;
                        sre += re;
                        sabs += re.abs();
                        sim += im;
                        sabsim += im.abs();
                        let z = Complex::new(DoubleFloat::from(re), DoubleFloat::from(im));
                        let val = ufd.evaluate(&z);
                        let n2 = (val.re * val.re + val.im * val.im).to_f64();
                        maxres = maxres.max(n2.sqrt());
                    }
                    format!(
                        "n={degree};sre={};sabs={};sim={};sabsim={};maxres={}",
                        fmt_g12(sre),
                        fmt_g12(sabs),
                        fmt_g12(sim),
                        fmt_g12(sabsim),
                        fmt_g12(maxres)
                    )
                },
                "Symbolica UnivariatePolynomial<FloatField<Complex<F64>>>::roots (Aberth); residual in double-double",
            );
        }
    }

    if enabled("solve_poly_higher") {
        let x = parse_atom("x");
        for (variant, text) in [
            ("cubic", "x^3-3*x-1"),
            ("quartic_factorable", "x^4-5*x^2+4"),
            ("quartic_irreducible", "x^4+x^3-4*x^2-4*x+1"),
        ] {
            let eq = parse_atom(text);
            timed(
                "solve_poly_higher",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || {
                    let mut vals: Vec<f64> = Atom::solve(std::slice::from_ref(&eq))
                        .wrt(std::slice::from_ref(&x))
                        .map(|set| {
                            set.iter()
                                .filter_map(|s| {
                                    s.iter().next().map(|(_, a)| atom_eval(a, &HashMap::new()))
                                })
                                .filter(|v| v.is_finite())
                                .collect()
                        })
                        .unwrap_or_default();
                    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    vals
                },
                |vals| {
                    let body = vals
                        .iter()
                        .enumerate()
                        .map(|(i, v)| format!("r{i}={v:.12}"))
                        .collect::<Vec<_>>()
                        .join(";");
                    format!("n={};{body}", vals.len())
                },
                "Symbolica Atom::solve; each returned root evaluated numerically",
            );
        }
    }

    if enabled("solve_inequality") {
        for variant in ["quad_x2_lt_4", "product", "quintic"] {
            emit_skip(
                "solve_inequality",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                "Symbolica 3.0.2 has no inequality solver API (AtomCore::solve handles equations only)",
            );
        }
    }

    if enabled("rules_factor_expr") {
        for (variant, text) in [
            ("x12_minus_1", "x^12-1"),
            ("xy_squared_diff", "(x+y)^2*(x-y)"),
        ] {
            let expr = parse_atom(text);
            timed(
                "rules_factor_expr",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || expr.factor(),
                |out| {
                    let mut entries = Vec::new();
                    for (base, m) in mul_factor_parts(out) {
                        let p = base.to_polynomial(&Z, None);
                        let d = total_degree(&p);
                        if d > 0 {
                            entries.push((d, m as usize));
                        }
                    }
                    let p = out.to_polynomial(&Z, None);
                    let val = exact_eval_named(&p, &[("x", 2), ("y", 3)]);
                    format!(
                        "n_factors={};sig={};val={};terms={}",
                        entries.len(),
                        sig_string(&entries),
                        rat_decimal(&val),
                        add_terms(out)
                    )
                },
                "Symbolica Atom::factor; signature from the returned Mul/Pow form",
            );
        }
    }

    if enabled("rules_apart") {
        let xs = atom_symbol("x");
        for (variant, text) in [
            ("a1", "(2*x^2+3*x+4)/((x-1)^2*(x^2+1))"),
            ("a2", "1/(x^4-1)"),
        ] {
            let expr = parse_atom(text);
            timed(
                "rules_apart",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                5,
                || expr.apart(xs),
                |out| {
                    format!(
                        "terms={};{}",
                        add_terms(out),
                        eval_points_g(out, &["x"], &[&[0.5], &[3.0], &[-2.0]])
                    )
                },
                "Symbolica Atom::apart in x",
            );
        }
    }

    if enabled("rules_collect") {
        let mut terms = Vec::with_capacity(50);
        for i in 0..50usize {
            let c = (7 * i as i64) % 11 - 5;
            terms.push(format!("({c})*x^{}*y^{}*z^{}", i % 4, i % 3, i % 5));
        }
        let expr = parse_atom(&terms.join("+"));
        let xs = atom_symbol("x");
        timed(
            "rules_collect",
            "{\"variant\":\"three_var_50\",\"p\":0}",
            5,
            || expr.collect::<u8>(xs),
            |out| {
                format!(
                    "ngroups={};{}",
                    distinct_x_powers(out, "x"),
                    eval_points_g(
                        out,
                        &["x", "y", "z"],
                        &[&[2.0, 3.0, 5.0], &[-1.0, 2.0, -3.0]]
                    )
                )
            },
            "Symbolica Atom::collect in x of the explicit 50-term sum",
        );
    }

    if enabled("rules_together") {
        let expr = parse_atom("1/(x-1)+1/(x+1)+1/(x-2)+x/(x^2+3)");
        timed(
            "rules_together",
            "{\"variant\":\"four_terms\",\"p\":0}",
            5,
            || expr.together(),
            |out| {
                format!(
                    "terms={};{}",
                    add_terms(out),
                    eval_points_g(out, &["x"], &[&[0.5], &[1.5], &[3.0]])
                )
            },
            "Symbolica Atom::together",
        );
    }

    if enabled("rules_refine") {
        for variant in ["pos", "neg_x", "neg_y"] {
            emit_skip(
                "rules_refine",
                &format!("{{\"variant\":\"{variant}\",\"p\":0}}"),
                "Symbolica 3.0.2 exposes no assumption-aware refine API (no AtomCore::refine with POSITIVE/NEGATIVE/REAL assumptions)",
            );
        }
    }

    // ------------------------------------------------------------------
    // Phase 5D.1: Gröbner bases over F_p and Q
    // ------------------------------------------------------------------
    if enabled("groebner_fp") {
        let zp = Zp::new(P);
        let cases = [
            ("katsura4_fp", p51_katsura(4), 5usize),
            ("cyclic4_fp", p51_cyclic(4), 4usize),
            ("katsura5_fp", p51_katsura(5), 6usize),
        ];
        for (variant, terms, nv) in cases {
            let vars = p51_vars(nv);
            let ideal: Vec<FpGrev> = terms
                .iter()
                .map(|t| {
                    parse_atom(&p51_expr(t, nv))
                        .to_polynomial(&zp, Some(vars.clone()))
                        .reorder::<GrevLexOrder>()
                })
                .collect();
            let idx: HashMap<String, usize> = (0..nv).map(|i| (format!("x{i}"), i)).collect();
            timed(
                "groebner_fp",
                &format!("{{\"variant\":\"{variant}\",\"p\":{P}}}"),
                3,
                || GroebnerBasis::new(&ideal, false).system,
                |sys| {
                    format!(
                        "sig={}",
                        p51_basis_sig(sys, &idx, &|c| zp.to_integer(c).to_string())
                    )
                },
                "Symbolica GroebnerBasis over F_p; canonical term signature",
            );
        }
    }

    if enabled("groebner_q") {
        let cases = [
            ("katsura3_q", p51_katsura(3), 4usize),
            ("cyclic4_q", p51_cyclic(4), 4usize),
            ("katsura4_q", p51_katsura(4), 5usize),
        ];
        for (variant, terms, nv) in cases {
            let vars = p51_vars(nv);
            let ideal: Vec<QGrev> = terms
                .iter()
                .map(|t| {
                    parse_atom(&p51_expr(t, nv))
                        .to_polynomial(&Q, Some(vars.clone()))
                        .reorder::<GrevLexOrder>()
                })
                .collect();
            let idx: HashMap<String, usize> = (0..nv).map(|i| (format!("x{i}"), i)).collect();
            timed(
                "groebner_q",
                &format!("{{\"variant\":\"{variant}\"}}"),
                2,
                || GroebnerBasis::new(&ideal, false).system,
                |sys| {
                    format!(
                        "sig={}",
                        p51_basis_sig(sys, &idx, &|c: &Rational| rat_decimal(c))
                    )
                },
                "Symbolica GroebnerBasis over Q; canonical rational signature",
            );
        }
    }

    if enabled("solve_poly_system") {
        let mut systems: Vec<(&str, Vec<Atom>, Vec<&'static str>)> = Vec::new();
        {
            let n = 3usize;
            let gens: Vec<Atom> = p51_katsura_std(n)
                .iter()
                .map(|t| parse_atom(&p51_expr_named(t, n + 1, "u")))
                .collect();
            systems.push(("katsura3", gens, vec!["u0", "u1", "u2", "u3"]));
        }
        systems.push((
            "circle_hyperbola",
            vec![parse_atom("x^2+y^2-1"), parse_atom("x*y-1")],
            vec!["x", "y"],
        ));
        for (variant, gens, names) in systems {
            let params = format!("{{\"variant\":\"{variant}\"}}");
            let vars = p51_vars_named(&names);
            let polys: Vec<QLex> = gens
                .iter()
                .map(|g| g.to_polynomial(&Q, Some(vars.clone())))
                .collect();
            match symbolica_solve_exact(&gens, &names) {
                Err(e) => emit_skip(
                    "solve_poly_system",
                    &params,
                    &format!("Symbolica GroebnerBasis::solve failed: {e}"),
                ),
                Ok(sols) => {
                    if let Err(e) = solve_poly_checksum(&sols, &names, &polys) {
                        emit_skip(
                            "solve_poly_system",
                            &params,
                            &format!(
                                "Symbolica 3.0.2 has no numeric evaluator for algebraic \
                                 solutions; evaluating the returned root(...) atoms failed: {e}"
                            ),
                        );
                        continue;
                    }
                    timed(
                        "solve_poly_system",
                        &params,
                        2,
                        || symbolica_solve_exact(&gens, &names),
                        |res| match res {
                            Ok(sols) => solve_poly_checksum(sols, &names, &polys)
                                .unwrap_or_else(|e| format!("error={e}")),
                            Err(e) => format!("error={e}"),
                        },
                        "Symbolica F4 (GRevLex) + FGLM + exact algebraic solve; \
                         numeric checksum evaluation untimed; single-threaded \
                         unlicensed build",
                    );
                }
            }
        }
    }

    if enabled("simplify_fast_10k") {
        let params = "{\"variant\":\"splitmix64_d6\"}";
        let path = corpus_path();
        match std::fs::read(&path) {
            Err(e) => emit_skip(
                "simplify_fast_10k",
                params,
                &format!("shared corpus {} is unreadable: {e}", path.display()),
            ),
            Ok(bytes) => {
                let digest = fnv1a64(&bytes);
                match std::str::from_utf8(&bytes) {
                    Err(e) => emit_skip(
                        "simplify_fast_10k",
                        params,
                        &format!("shared corpus {} is not UTF-8: {e}", path.display()),
                    ),
                    Ok(text) => {
                        let tokens: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
                        match prefix_groups(&tokens) {
                            Err(e) => emit_skip(
                                "simplify_fast_10k",
                                params,
                                &format!("shared corpus {} is malformed: {e}", path.display()),
                            ),
                            Ok(groups) => {
                                let n_expr = groups.len();
                                timed(
                                    "simplify_fast_10k",
                                    params,
                                    1,
                                    || run_simplify_corpus(&tokens, &groups),
                                    |(ok, nodes)| {
                                        format!(
                                            "n={n_expr};ok={ok};corpus={digest:016x};nodes={nodes}"
                                        )
                                    },
                                    "Symbolica canonical Atom construction + expand_num over \
                                     the shared 10k prefix corpus; single-threaded \
                                     unlicensed build",
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    if enabled("det_z") {
        for n in [8usize, 16, 32, 48, 64, 96, 128] {
            emit_skip(
                "det_z",
                &format!("{{\"n\":{n}}}"),
                "Symbolica 3.0.2 exposes no matrix type or integer determinant API \
                 (its public surface has no dense linear algebra; Atom::solve is an \
                 equation solver, not a determinant kernel)",
            );
        }
    }
    if enabled("solve_q") {
        for n in [8usize, 16, 32, 64] {
            emit_skip(
                "solve_q",
                &format!("{{\"n\":{n},\"rhs_cols\":1}}"),
                "Symbolica 3.0.2 exposes no matrix solve/LU API and no exact \
                 rational solution certificate; Atom::solve is a symbolic equation \
                 solver, not the matrix kernel this case measures",
            );
        }
    }
    if enabled("sym_matrix") {
        for variant in ["det_4x4", "solve_4x4", "charpoly_4x4"] {
            emit_skip(
                "sym_matrix",
                &format!("{{\"variant\":\"{variant}\"}}"),
                "Symbolica 3.0.2 exposes no general symbolic-matrix det/solve/charpoly API in this harness",
            );
        }
    }
    if enabled("int_forms") {
        for variant in ["hnf_8x8", "snf_6x6", "lll_10x10"] {
            emit_skip(
                "int_forms",
                &format!("{{\"variant\":\"{variant}\"}}"),
                "Symbolica 3.0.2 exposes no integer HNF/SNF/LLL API in this harness",
            );
        }
    }
}
