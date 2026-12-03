//! Batch R1 regression gate: native opaque-atom rational engine and
//! factored-denominator `together` / `cancel` / `rat_normal`.
//!
//! The numeric checks mirror the Gravica benchmark: every rewritten
//! expression is evaluated at three deterministic points with an independent
//! f64 interpreter and compared against the original.

use std::collections::HashMap;

use zym_core::{Arena, ExprId, FunKind, Op, RegionKind};
use zym_rules::{cancel, diff, rat_normal, together};

const B: RegionKind = RegionKind::Base;

fn sym(a: &Arena, name: &str) -> ExprId {
    a.intern_sym(B, a.symbol(name))
}

fn int(a: &Arena, v: i64) -> ExprId {
    a.int(B, v)
}

fn add(a: &Arena, xs: &[ExprId]) -> ExprId {
    a.add(B, xs)
}

fn mul(a: &Arena, xs: &[ExprId]) -> ExprId {
    a.mul(B, xs)
}

fn powi(a: &Arena, base: ExprId, k: i64) -> ExprId {
    a.pow(B, base, int(a, k))
}

fn inv(a: &Arena, e: ExprId) -> ExprId {
    powi(a, e, -1)
}

fn fun(a: &Arena, k: FunKind, x: ExprId) -> ExprId {
    a.intern_fun(B, k, &[x])
}

fn sin(a: &Arena, x: ExprId) -> ExprId {
    fun(a, FunKind::Sin, x)
}

fn cos(a: &Arena, x: ExprId) -> ExprId {
    fun(a, FunKind::Cos, x)
}

fn exp(a: &Arena, x: ExprId) -> ExprId {
    fun(a, FunKind::Exp, x)
}

fn custom(a: &Arena, name: &str, args: &[ExprId]) -> ExprId {
    a.intern_custom_fun(B, a.symbol(name), args)
}

// ----------------------------------------------------------------------
// Independent numeric evaluator
// ----------------------------------------------------------------------

/// `a(t) = 1 + t + t²/2`, so its first derivative is `1 + t` and the second
/// is `1`. Derivatives are supplied as inert custom-function values.
fn a_value(t: f64) -> f64 {
    1.0 + t + 0.5 * t * t
}

fn custom_value(arena: &Arena, id: ExprId, env: &HashMap<u32, f64>) -> Option<f64> {
    let name = arena.fun_custom_symbol(id)?;
    let args = arena.children_of(id);
    match arena.symbols.name(name) {
        "a" => {
            let t = eval(arena, *args.first()?, env)?;
            Some(a_value(t))
        }
        "Derivative" => {
            let inner = *args.first()?;
            let t = eval(arena, *args.get(1)?, env)?;
            if arena.op(inner) == Op::Fun
                && arena
                    .fun_custom_symbol(inner)
                    .map(|s| arena.symbols.name(s) == "a")
                    .unwrap_or(false)
            {
                Some(1.0 + t)
            } else if arena.op(inner) == Op::Fun {
                // Second derivative of `a`: every other custom derivative is
                // given a fixed symbolic value so the point check stays total.
                Some(1.0)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn eval(arena: &Arena, root: ExprId, env: &HashMap<u32, f64>) -> Option<f64> {
    let mut memo: HashMap<ExprId, f64> = HashMap::new();
    let mut stack: Vec<(ExprId, bool)> = vec![(root, false)];
    while let Some((id, ready)) = stack.pop() {
        if memo.contains_key(&id) {
            continue;
        }
        let children = arena.children_of(id);
        if !ready {
            stack.push((id, true));
            for &c in children.iter().rev() {
                if !memo.contains_key(&c) {
                    stack.push((c, false));
                }
            }
            continue;
        }
        let value = match arena.op(id) {
            Op::Zero | Op::Int | Op::Rat => {
                let c = arena.coeff_of(id)?;
                zym_jit::coeff_to_f64(arena, c)
            }
            Op::Sym => *env.get(&arena.node(id).payload)?,
            Op::Add => children
                .iter()
                .try_fold(0.0, |acc, &c| memo.get(&c).map(|v| acc + v))?,
            Op::Mul => children
                .iter()
                .try_fold(1.0, |acc, &c| memo.get(&c).map(|v| acc * v))?,
            Op::Pow => memo.get(&children[0])?.powf(*memo.get(&children[1])?),
            Op::Fun => {
                if let Some(v) = custom_value(arena, id, env) {
                    v
                } else {
                    let x = *memo.get(children.first()?)?;
                    match arena.fun_kind(id)? {
                        FunKind::Sin => x.sin(),
                        FunKind::Cos => x.cos(),
                        FunKind::Tan => x.tan(),
                        FunKind::Exp => x.exp(),
                        FunKind::Log => x.ln(),
                        FunKind::Sqrt => x.sqrt(),
                        _ => return None,
                    }
                }
            }
            Op::Ext => return None,
        };
        memo.insert(id, value);
    }
    memo.get(&root).copied()
}

fn assert_same_value(arena: &Arena, original: ExprId, rewritten: ExprId, vars: &[ExprId]) {
    for point_index in 0..3 {
        let mut env = HashMap::new();
        for (i, &v) in vars.iter().enumerate() {
            // Deterministic distinct positive points; custom functions are
            // only evaluated for their own argument, so every value stays in
            // a benign range.
            env.insert(
                arena.node(v).payload,
                0.37 + 0.41 * point_index as f64 + 0.13 * i as f64,
            );
        }
        let Some(a) = eval(arena, original, &env) else {
            continue;
        };
        let b = eval(arena, rewritten, &env)
            .unwrap_or_else(|| panic!("rewrite lost a defined value at point {point_index}"));
        assert!(
            (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0),
            "value mismatch: {a} vs {b} at point {point_index}"
        );
    }
}

// ----------------------------------------------------------------------
// Native opaque-atom cancellation
// ----------------------------------------------------------------------

#[test]
fn opaque_atoms_cancel_natively() {
    let a = Arena::new(8);
    let t = sym(&a, "t");
    let x = sym(&a, "x");
    let st = sin(&a, t);
    let a_t = custom(&a, "a", &[t]);
    let d_a = diff(&a, a_t, a.symbol("t"));
    let d2_a = diff(&a, d_a, a.symbol("t"));
    let ex = exp(&a, x);
    let symbols_before = a.symbols.len();

    // (sin(t)^2 - 1)/(sin(t) - 1) = sin(t) + 1
    let e = mul(
        &a,
        &[
            a.sub(B, powi(&a, st, 2), ExprId::ONE),
            inv(&a, a.sub(B, st, ExprId::ONE)),
        ],
    );
    assert_eq!(cancel(&a, e), add(&a, &[st, ExprId::ONE]));
    assert_same_value(&a, e, cancel(&a, e), &[t, x]);

    // (a(t)^2 - 1)/(a(t) - 1) = a(t) + 1
    let e = mul(
        &a,
        &[
            a.sub(B, powi(&a, a_t, 2), ExprId::ONE),
            inv(&a, a.sub(B, a_t, ExprId::ONE)),
        ],
    );
    assert_eq!(cancel(&a, e), add(&a, &[a_t, ExprId::ONE]));
    assert_same_value(&a, e, cancel(&a, e), &[t]);

    // (a'^2 a - a)/(a (a' - 1)) = a' + 1
    let e = mul(
        &a,
        &[
            a.sub(B, mul(&a, &[powi(&a, d_a, 2), a_t]), a_t),
            inv(&a, mul(&a, &[a_t, a.sub(B, d_a, ExprId::ONE)])),
        ],
    );
    assert_eq!(cancel(&a, e), add(&a, &[d_a, ExprId::ONE]));
    assert_same_value(&a, e, cancel(&a, e), &[t]);

    // (exp(x)^2 - 1)/(exp(x) + 1) = exp(x) - 1
    let e = mul(
        &a,
        &[
            a.sub(B, powi(&a, ex, 2), ExprId::ONE),
            inv(&a, add(&a, &[ex, ExprId::ONE])),
        ],
    );
    assert_eq!(cancel(&a, e), a.sub(B, ex, ExprId::ONE));
    assert_same_value(&a, e, cancel(&a, e), &[x]);

    // No temporary symbols were registered anywhere.
    assert_eq!(a.symbols.len(), symbols_before, "symbol table polluted");

    // And the derivative nodes themselves stay untouched opaque atoms.
    assert_eq!(a.op(d2_a), Op::Fun);
}

#[test]
fn opaque_atoms_are_stable_under_rat_normal() {
    let a = Arena::new(8);
    let t = sym(&a, "t");
    let a_t = custom(&a, "a", &[t]);
    let d_a = diff(&a, a_t, a.symbol("t"));
    let d2_a = diff(&a, d_a, a.symbol("t"));

    // A FLRW Ricci-shaped raw expression: `(-3 a'' a)/a^2 -> -3 a''/a`.
    let raw = mul(&a, &[int(&a, -3), d2_a, inv(&a, powi(&a, a_t, 2)), a_t]);
    let expected = mul(&a, &[int(&a, -3), d2_a, inv(&a, a_t)]);
    let got = rat_normal(&a, raw);
    assert_eq!(got, expected);
    assert_eq!(rat_normal(&a, got), got);

    // Nested fractions with atoms.
    let nested = mul(
        &a,
        &[
            add(&a, &[a_t, ExprId::ONE]),
            inv(&a, add(&a, &[inv(&a, d_a), ExprId::ONE])),
        ],
    );
    let once = rat_normal(&a, nested);
    assert_eq!(rat_normal(&a, once), once);
    assert_same_value(&a, nested, once, &[t]);
}

// ----------------------------------------------------------------------
// Factored-denominator together / cancel
// ----------------------------------------------------------------------

#[test]
fn together_merges_opposite_sign_denominators_without_gcd() {
    let a = Arena::new(8);
    let x = sym(&a, "x");
    let onemx = a.sub(B, ExprId::ONE, x);
    let xm1 = a.sub(B, x, ExprId::ONE);
    let expr = add(&a, &[inv(&a, onemx), inv(&a, xm1)]);
    assert_eq!(together(&a, expr), ExprId::ZERO);
    assert_eq!(cancel(&a, expr), ExprId::ZERO);
}

#[test]
fn together_keeps_kerr_denominators_factored() {
    let a = Arena::new(8);
    let r = sym(&a, "r");
    let theta = sym(&a, "theta");
    let rs = sym(&a, "r_s");
    let aa = sym(&a, "a");
    let p = sym(&a, "P");
    let q = sym(&a, "Q");
    let a2 = powi(&a, aa, 2);
    let sigma = add(
        &a,
        &[powi(&a, r, 2), mul(&a, &[a2, powi(&a, cos(&a, theta), 2)])],
    );
    let delta = add(&a, &[powi(&a, r, 2), a.neg(B, mul(&a, &[rs, r])), a2]);
    let expr = add(
        &a,
        &[
            mul(&a, &[p, inv(&a, mul(&a, &[powi(&a, sigma, 2), delta]))]),
            mul(&a, &[q, inv(&a, mul(&a, &[sigma, powi(&a, delta, 2)]))]),
        ],
    );
    let den = mul(&a, &[powi(&a, sigma, 2), powi(&a, delta, 2)]);
    let num = add(&a, &[mul(&a, &[p, delta]), mul(&a, &[q, sigma])]);
    let expected = mul(&a, &[num, inv(&a, den)]);
    let got = together(&a, expr);
    assert_eq!(got, expected);
    assert_same_value(&a, expr, got, &[r, theta, rs, aa, p, q]);

    // The denominator stayed a product of the two squared generators rather
    // than an expanded polynomial.
    let Op::Mul = a.op(got) else {
        panic!("together did not return a quotient");
    };
    let den_pow = a
        .children_of(got)
        .iter()
        .copied()
        .find(|&c| a.op(c) == Op::Pow && a.coeff_of(a.children_of(c)[1]).is_some())
        .expect("factored denominator power");
    let den_base = a.children_of(den_pow)[0];
    assert_eq!(a.op(den_base), Op::Mul);
    assert!(a
        .children_of(den_base)
        .iter()
        .any(|&c| c == powi(&a, sigma, 2)));
    assert!(a
        .children_of(den_base)
        .iter()
        .any(|&c| c == powi(&a, delta, 2)));
}

#[test]
fn cancel_reduces_factored_kerr_style_ratio() {
    let a = Arena::new(8);
    let r = sym(&a, "r");
    let theta = sym(&a, "theta");
    let rs = sym(&a, "r_s");
    let aa = sym(&a, "a");
    let p = sym(&a, "P");
    let a2 = powi(&a, aa, 2);
    let sigma = add(
        &a,
        &[powi(&a, r, 2), mul(&a, &[a2, powi(&a, cos(&a, theta), 2)])],
    );
    let delta = add(&a, &[powi(&a, r, 2), a.neg(B, mul(&a, &[rs, r])), a2]);
    // (Σ Δ P) / (Σ^3 Δ^2) = P / (Σ^2 Δ)
    let expr = mul(
        &a,
        &[
            sigma,
            delta,
            p,
            inv(&a, mul(&a, &[powi(&a, sigma, 3), powi(&a, delta, 2)])),
        ],
    );
    let expected = mul(&a, &[p, inv(&a, mul(&a, &[powi(&a, sigma, 2), delta]))]);
    let got = cancel(&a, expr);
    assert_eq!(got, expected);
    assert_same_value(&a, expr, got, &[r, theta, rs, aa, p]);
}

#[test]
fn flrw_ricci_rat_normal_is_native_and_idempotent() {
    let a = Arena::new(8);
    let t = sym(&a, "t");
    let a_t = custom(&a, "a", &[t]);
    let d_a = diff(&a, a_t, a.symbol("t"));
    let d2_a = diff(&a, d_a, a.symbol("t"));
    let expected = mul(&a, &[int(&a, -3), d2_a, inv(&a, a_t)]);
    let cases = [
        expected,
        mul(&a, &[int(&a, -3), d2_a, inv(&a, a_t), a_t, inv(&a, a_t)]),
        mul(&a, &[int(&a, -3), d2_a, inv(&a, powi(&a, a_t, 2)), a_t]),
        add(
            &a,
            &[
                expected,
                mul(&a, &[a_t, inv(&a, add(&a, &[a_t, ExprId::ONE])), a_t]),
            ],
        ),
    ];
    for case in cases {
        let once = rat_normal(&a, case);
        assert_eq!(rat_normal(&a, once), once, "rat_normal is not idempotent");
        assert_same_value(&a, case, once, &[t]);
    }
}

// ----------------------------------------------------------------------
// Numerical equivalence on Schwarzschild / FLRW / RN / Kerr expressions
// ----------------------------------------------------------------------

#[test]
fn metric_expressions_keep_their_value() {
    let a = Arena::new(8);
    let t = sym(&a, "t");
    let r = sym(&a, "r");
    let theta = sym(&a, "theta");
    let rs = sym(&a, "r_s");
    let rq = sym(&a, "r_q");
    let k = sym(&a, "k");
    let aa = sym(&a, "a");
    let a2 = powi(&a, aa, 2);
    let a_t = custom(&a, "a", &[t]);
    let d_a = diff(&a, a_t, a.symbol("t"));

    // Schwarzschild: f = 1 - r_s/r, Γ^t_tr = f'/(2f) = r_s/(2 r^2 f).
    let f = a.sub(B, ExprId::ONE, mul(&a, &[rs, inv(&a, r)]));
    let schwarz = mul(
        &a,
        &[rs, a.rat(B, 1, 2), inv(&a, powi(&a, r, 2)), inv(&a, f)],
    );

    // FLRW: first-kind component -a a'/(1 - k r²) and the Ricci component.
    let flrw_christoffel = mul(
        &a,
        &[
            a.neg(B, mul(&a, &[a_t, d_a])),
            inv(&a, a.sub(B, ExprId::ONE, mul(&a, &[k, powi(&a, r, 2)]))),
        ],
    );

    // Reissner-Nordström: f = 1 - r_s/r + r_q²/r², Γ^r_tt = f f'/2.
    let f_rn = add(
        &a,
        &[
            ExprId::ONE,
            a.neg(B, mul(&a, &[rs, inv(&a, r)])),
            mul(&a, &[powi(&a, rq, 2), inv(&a, powi(&a, r, 2))]),
        ],
    );
    let fp_rn = add(
        &a,
        &[
            mul(&a, &[rs, inv(&a, powi(&a, r, 2))]),
            a.neg(
                B,
                mul(&a, &[int(&a, 2), powi(&a, rq, 2), inv(&a, powi(&a, r, 3))]),
            ),
        ],
    );
    let rn_christoffel = mul(&a, &[a.rat(B, 1, 2), f_rn, fp_rn]);

    // Kerr: Γ^r_tt = r_s Δ (a² cos²θ - r²)/(2 Σ³).
    let sigma = add(
        &a,
        &[powi(&a, r, 2), mul(&a, &[a2, powi(&a, cos(&a, theta), 2)])],
    );
    let delta = add(&a, &[powi(&a, r, 2), a.neg(B, mul(&a, &[rs, r])), a2]);
    let kerr = mul(
        &a,
        &[
            rs,
            delta,
            a.rat(B, 1, 2),
            add(
                &a,
                &[
                    mul(&a, &[a2, powi(&a, cos(&a, theta), 2)]),
                    a.neg(B, powi(&a, r, 2)),
                ],
            ),
            inv(&a, powi(&a, sigma, 3)),
        ],
    );
    let cases: [(&str, ExprId, &[ExprId]); 4] = [
        ("schwarzschild", schwarz, &[r, rs]),
        ("flrw", flrw_christoffel, &[t, r, k]),
        ("rn", rn_christoffel, &[r, rs, rq]),
        ("kerr", kerr, &[r, theta, rs, aa]),
    ];
    for (name, expr, vars) in cases {
        let simplified = cancel(&a, together(&a, expr));
        assert_same_value(&a, expr, simplified, vars);
        let residual = cancel(&a, a.sub(B, together(&a, expr), expr));
        let mut env = HashMap::new();
        for (i, &v) in vars.iter().enumerate() {
            env.insert(a.node(v).payload, 0.77 + 0.31 * i as f64);
        }
        if let (Some(before), Some(after)) = (eval(&a, expr, &env), eval(&a, residual, &env)) {
            assert!(
                after.abs() <= 1e-9 * before.abs().max(1.0),
                "{name}: together residual {after} (value {before})"
            );
        }
    }
}

// ----------------------------------------------------------------------
// Scratch hygiene
// ----------------------------------------------------------------------

#[test]
fn fast_paths_promote_scratch_and_do_not_pollute_symbols() {
    let mut arena = Arena::new(8);
    let x = sym(&arena, "x");
    let t = sym(&arena, "t");
    let st = sin(&arena, t);
    let symbols_before = arena.symbols.len();

    // A scratch expression through the polynomial fast exit. The scope stays
    // alive across the calls so the id cannot be reclaimed underneath us.
    let _scope = zym_core::ScratchScope::enter(&arena);
    let scratch = arena.add(RegionKind::Scratch, &[x, ExprId::ONE]);
    let out = cancel(&arena, scratch);
    assert!(!out.is_scratch(), "cancel returned a scratch node");
    let out = together(&arena, scratch);
    assert!(!out.is_scratch(), "together returned a scratch node");

    // Opaque cancellation never registers a temporary symbol.
    let e = mul(
        &arena,
        &[
            arena.sub(B, powi(&arena, st, 2), ExprId::ONE),
            inv(&arena, arena.sub(B, st, ExprId::ONE)),
        ],
    );
    let _ = cancel(&arena, e);
    let _ = together(&arena, e);
    let _ = rat_normal(&arena, e);
    assert_eq!(arena.symbols.len(), symbols_before);
    drop(_scope);
    arena.reset_scratch();
    assert_eq!(arena.scratch_node_count(), 0, "scratch nodes leaked");
}
