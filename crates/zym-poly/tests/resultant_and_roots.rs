//! Phase 5B acceptance: resultants, discriminants, Sturm isolation,
//! interval refinement and Aberth–Ehrlich numerical roots.

use zym_core::{Arena, BigArena, Coeff8, ConstId, ExprId, ExtKind, Op, RegionKind};
use zym_poly::mpoly::MPoly;
use zym_poly::roots::{closed_form_roots, dense_coeffs_in, numerical_roots};
use zym_poly::{
    discriminant, isolate_real_roots, refine_root_interval, resultant, subresultants, Ordering,
};

fn b() -> RegionKind {
    RegionKind::Base
}

fn dense_poly(arena: &Arena, coeffs: &[i64]) -> MPoly {
    let x = arena.intern_sym(b(), arena.symbol("x"));
    let terms: Vec<ExprId> = coeffs
        .iter()
        .enumerate()
        .filter(|(_, &c)| c != 0)
        .map(|(e, &c)| {
            let ce = arena.int(b(), c);
            match e {
                0 => ce,
                1 => arena.mul(b(), &[ce, x]),
                _ => arena.mul(b(), &[ce, arena.pow(b(), x, arena.int(b(), e as i64))]),
            }
        })
        .collect();
    let expr = arena.add(b(), &terms);
    MPoly::from_dag(arena, expr, &[x], Ordering::Lex).unwrap()
}

fn multivar(arena: &Arena, vars: &[&str], build: impl FnOnce(&[ExprId]) -> ExprId) -> MPoly {
    let gens: Vec<ExprId> = vars
        .iter()
        .map(|v| arena.intern_sym(b(), arena.symbol(v)))
        .collect();
    let e = build(&gens);
    MPoly::from_dag(arena, e, &gens, Ordering::Lex).unwrap()
}

fn eval_dense(coeffs: &[Coeff8], x: Coeff8, big: &BigArena) -> Coeff8 {
    let mut acc = Coeff8::ZERO;
    for &c in coeffs.iter().rev() {
        acc = acc.mul(x, big).add(c, big);
    }
    acc
}

fn coeff_to_f64(c: Coeff8, big: &BigArena) -> f64 {
    if let Some(v) = c.as_small_int() {
        return v as f64;
    }
    if let Some((n, d)) = c.as_small_rat() {
        return n as f64 / d as f64;
    }
    let v = c.to_bigval(big);
    let n: f64 = v.num.to_string().parse().unwrap_or(f64::NAN);
    let d: f64 = v.den.to_string().parse().unwrap_or(f64::NAN);
    n / d
}

fn horner_f64(coeffs: &[f64], z: [f64; 2]) -> [f64; 2] {
    let mut acc = [0.0, 0.0];
    for &c in coeffs.iter().rev() {
        acc = [
            acc[0] * z[0] - acc[1] * z[1] + c,
            acc[0] * z[1] + acc[1] * z[0],
        ];
    }
    acc
}

#[test]
fn resultant_identities() {
    let arena = Arena::new(4);
    let x2_minus_1 = dense_poly(&arena, &[-1, 0, 1]);
    let x_minus_1 = dense_poly(&arena, &[-1, 1]);
    assert_eq!(
        resultant(&x2_minus_1, &x_minus_1, 0, &arena),
        MPoly::zero(&x2_minus_1.ctx)
    );

    // res(x^2 - a, x - b, x) = b^2 - a
    let pm = multivar(&arena, &["x", "a", "b"], |g| {
        arena.sub(b(), arena.pow(b(), g[0], arena.int(b(), 2)), g[1])
    });
    let qm = multivar(&arena, &["x", "a", "b"], |g| arena.sub(b(), g[0], g[2]));
    let r = resultant(&pm, &qm, 0, &arena);
    let expected = multivar(&arena, &["x", "a", "b"], |g| {
        arena.sub(b(), arena.pow(b(), g[2], arena.int(b(), 2)), g[1])
    });
    assert_eq!(
        r.to_dag(
            &arena,
            b(),
            &[
                arena.intern_sym(b(), arena.symbol("x")),
                arena.intern_sym(b(), arena.symbol("a")),
                arena.intern_sym(b(), arena.symbol("b")),
            ]
        ),
        expected.to_dag(
            &arena,
            b(),
            &[
                arena.intern_sym(b(), arena.symbol("x")),
                arena.intern_sym(b(), arena.symbol("a")),
                arena.intern_sym(b(), arena.symbol("b")),
            ]
        )
    );

    // Subresultant sequence: last non-zero is the degree-0 subresultant.
    let a = dense_poly(&arena, &[-2, 0, 0, 1]);
    let c = dense_poly(&arena, &[-1, 1]);
    let seq = subresultants(&a, &c, 0, &arena);
    assert!(!seq.is_empty());
    let last = seq.last().unwrap();
    assert!(last.max_per_var()[0] == 0, "constant subresultant");
}

#[test]
fn discriminant_of_quadratic_and_depressed_cubic() {
    let arena = Arena::new(4);
    // disc(a x^2 + b x + c) = b^2 - 4ac
    let p = multivar(&arena, &["x", "a", "b", "c"], |g| {
        arena.add(
            b(),
            &[
                arena.mul(b(), &[g[1], arena.pow(b(), g[0], arena.int(b(), 2))]),
                arena.mul(b(), &[g[2], g[0]]),
                g[3],
            ],
        )
    });
    let d = discriminant(&p, 0, &arena);
    let expected = multivar(&arena, &["x", "a", "b", "c"], |g| {
        arena.sub(
            b(),
            arena.pow(b(), g[2], arena.int(b(), 2)),
            arena.mul(b(), &[arena.int(b(), 4), g[1], g[3]]),
        )
    });
    let gens: Vec<ExprId> = ["x", "a", "b", "c"]
        .iter()
        .map(|v| arena.intern_sym(b(), arena.symbol(v)))
        .collect();
    assert_eq!(
        d.to_dag(&arena, b(), &gens),
        expected.to_dag(&arena, b(), &gens)
    );

    // disc(x^3 + p x + q) = -4 p^3 - 27 q^2
    let p = multivar(&arena, &["x", "p", "q"], |g| {
        arena.add(
            b(),
            &[
                arena.pow(b(), g[0], arena.int(b(), 3)),
                arena.mul(b(), &[g[1], g[0]]),
                g[2],
            ],
        )
    });
    let d = discriminant(&p, 0, &arena);
    let expected = multivar(&arena, &["x", "p", "q"], |g| {
        arena.sub(
            b(),
            arena.neg(
                b(),
                arena.mul(
                    b(),
                    &[arena.int(b(), 4), arena.pow(b(), g[1], arena.int(b(), 3))],
                ),
            ),
            arena.mul(
                b(),
                &[arena.int(b(), 27), arena.pow(b(), g[2], arena.int(b(), 2))],
            ),
        )
    });
    let gens: Vec<ExprId> = ["x", "p", "q"]
        .iter()
        .map(|v| arena.intern_sym(b(), arena.symbol(v)))
        .collect();
    assert_eq!(
        d.to_dag(&arena, b(), &gens),
        expected.to_dag(&arena, b(), &gens)
    );
}

#[test]
fn sturm_isolation_wilkinson_and_quartic() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let mut coeffs: Vec<i128> = vec![1];
    for k in 1..=8i64 {
        let mut next = vec![0i128; coeffs.len() + 1];
        for (i, &c) in coeffs.iter().enumerate() {
            next[i] -= c * k as i128;
            next[i + 1] += c;
        }
        coeffs = next;
    }
    let p = dense_poly(
        &arena,
        &coeffs.iter().map(|&c| c as i64).collect::<Vec<_>>(),
    );
    let dense = dense_coeffs_in(&p, 0, &arena).unwrap();
    let ivs = isolate_real_roots(&p, 0, &arena);
    assert_eq!(ivs.len(), 8, "{ivs:?}");
    for window in ivs.windows(2) {
        let (_, hi) = window[0];
        let (lo2, _) = window[1];
        assert!(hi.cmp_content(lo2, big) != std::cmp::Ordering::Greater);
    }
    for (lo, hi) in &ivs {
        if !lo.content_eq(*hi, big) {
            let fl = eval_dense(&dense, *lo, big).is_negative(big);
            let fh = eval_dense(&dense, *hi, big).is_negative(big);
            assert_ne!(fl, fh, "sign change in ({lo:?},{hi:?})");
        }
    }

    let q = dense_poly(&arena, &[-1, 0, 0, 0, 1]);
    let ivs = isolate_real_roots(&q, 0, &arena);
    assert_eq!(ivs.len(), 2);
    assert!(ivs[0].0.content_eq(ivs[0].1, big), "exact root -1");
    assert!(ivs[1].0.content_eq(ivs[1].1, big), "exact root 1");
}

#[test]
fn sturm_isolation_quintic_and_multiple_roots() {
    let arena = Arena::new(4);
    let q = dense_poly(&arena, &[-1, -1, 0, 0, 0, 1]); // x^5 - x - 1
    let ivs = isolate_real_roots(&q, 0, &arena);
    assert_eq!(ivs.len(), 1);
    let (lo, hi) = ivs[0];
    assert!(lo.cmp_content(hi, &arena.base_big) != std::cmp::Ordering::Greater);

    // (x - 1)^2 (x + 2)^3: two distinct real roots after squarefree stripping.
    let p = dense_poly(&arena, &[8, -4, -10, 1, 4, 1]);
    let ivs = isolate_real_roots(&p, 0, &arena);
    assert_eq!(ivs.len(), 2, "{ivs:?}");
}

#[test]
fn refine_reaches_requested_precision() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let q = dense_poly(&arena, &[-1, -1, 0, 0, 0, 1]);
    let ivs = isolate_real_roots(&q, 0, &arena);
    let (c0, c1) = refine_root_interval(&q, ivs[0], 80, 0, &arena);
    let width = c1.sub(c0, big);
    let mut den = 1i128;
    for _ in 0..60 {
        den = den.checked_mul(2).expect("fits");
    }
    let threshold = Coeff8::from_rat_i128(1, den, big).unwrap();
    assert!(width.cmp_content(threshold, big) != std::cmp::Ordering::Greater);
    // The refined interval still brackets the unique real root.
    let dense = dense_coeffs_in(&q, 0, &arena).unwrap();
    if !c0.content_eq(c1, big) {
        assert_ne!(
            eval_dense(&dense, c0, big).is_negative(big),
            eval_dense(&dense, c1, big).is_negative(big)
        );
    }
}

#[test]
fn numerical_roots_residuals_and_vieta() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    fn pmul(a: &[i64], b: &[i64]) -> Vec<i64> {
        let mut out = vec![0i64; a.len() + b.len() - 1];
        for (i, &x) in a.iter().enumerate() {
            for (j, &y) in b.iter().enumerate() {
                out[i + j] += x * y;
            }
        }
        out
    }
    // Degrees 3..=10 with modest roots. These keep the absolute evaluation
    // residual of a machine-precision root below 1e-10.
    let mut cases: Vec<Vec<i64>> = Vec::new();
    let f1 = vec![-1i64, 1]; // x - 1
    let f2 = vec![-2, 1]; // x - 2
    let f3 = vec![-3, 1];
    let q1 = vec![-1, 0, 1];
    let q2 = vec![-2, 0, 1];
    let q3 = vec![-3, 0, 1];
    let q4 = vec![-4, 0, 1];
    let q5 = vec![-5, 0, 1];
    cases.push(pmul(&pmul(&f1, &f2), &f3)); // 3
    cases.push(q1.clone()); // 4: x^2-1 is degree 2; use x^4-1
    let x4m1 = pmul(&q1, &vec![1, 0, 1]); // (x^2-1)(x^2+1)
    cases[1] = x4m1;
    cases.push(pmul(&pmul(&q1, &q2), &f3)); // 5
    cases.push(pmul(&pmul(&q1, &q2), &q3)); // 6
    let xp2 = vec![2i64, 1];
    cases.push(pmul(&pmul(&pmul(&q1, &q2), &q3), &xp2)); // 7
    cases.push(pmul(&pmul(&q1, &q2), &pmul(&q3, &q4))); // 8
    let x = vec![0i64, 1];
    cases.push(pmul(&pmul(&pmul(&pmul(&q1, &q2), &q3), &q4), &x)); // 9
    cases.push(pmul(&pmul(&pmul(&q1, &q2), &pmul(&q3, &q4)), &q5)); // 10
    for (idx, coeffs) in cases.iter().enumerate() {
        let deg = idx + 3;
        let p = dense_poly(&arena, coeffs);
        let roots = numerical_roots(&p, 0, &arena);
        assert_eq!(roots.len(), deg, "degree {deg}");
        let dense = dense_coeffs_in(&p, 0, &arena).unwrap();
        let fcoeffs: Vec<f64> = dense.iter().map(|&c| coeff_to_f64(c, big)).collect();
        for r in &roots {
            let val = horner_f64(&fcoeffs, *r);
            let mag = (val[0] * val[0] + val[1] * val[1]).sqrt();
            assert!(mag < 1e-10, "degree {deg} residual {mag} at {r:?}");
        }
        // Vieta identities read from the coefficients.
        let lead = fcoeffs[deg];
        let expected_sum = -fcoeffs[deg - 1] / lead;
        let expected_prod = if deg % 2 == 0 {
            fcoeffs[0] / lead
        } else {
            -fcoeffs[0] / lead
        };
        let sum: f64 = roots.iter().map(|r| r[0]).sum();
        assert!(
            (sum - expected_sum).abs() <= 1e-9 * expected_sum.abs().max(1.0),
            "degree {deg} sum"
        );
        let mut prod = [1.0f64, 0.0f64];
        for r in &roots {
            prod = [
                prod[0] * r[0] - prod[1] * r[1],
                prod[0] * r[1] + prod[1] * r[0],
            ];
        }
        assert!(
            (prod[0] - expected_prod).abs() <= 1e-8 * expected_prod.abs().max(1.0)
                && prod[1].abs() <= 1e-8,
            "degree {deg} product {prod:?} expected {expected_prod}"
        );
    }
}

// ----------------------------------------------------------------------
// Closed forms (Cardano / Ferrari): exact roots for degrees 3 and 4
// ----------------------------------------------------------------------

/// Minimal complex evaluator for closed-form radical expressions.
fn eval_closed_form(arena: &Arena, id: ExprId) -> [f64; 2] {
    let big = &arena.base_big;
    match arena.op(id) {
        Op::Zero => [0.0, 0.0],
        Op::Int | Op::Rat => [coeff_to_f64(arena.coeff_of(id).unwrap(), big), 0.0],
        Op::Add => arena.children_of(id).iter().fold([0.0, 0.0], |acc, &c| {
            let v = eval_closed_form(arena, c);
            [acc[0] + v[0], acc[1] + v[1]]
        }),
        Op::Mul => arena.children_of(id).iter().fold([1.0, 0.0], |acc, &c| {
            let v = eval_closed_form(arena, c);
            [acc[0] * v[0] - acc[1] * v[1], acc[0] * v[1] + acc[1] * v[0]]
        }),
        Op::Pow => {
            let ch = arena.children_of(id);
            if ch.len() != 2 {
                panic!("pow arity");
            }
            let a = eval_closed_form(arena, ch[0]);
            let e = eval_closed_form(arena, ch[1]);
            cpow(a, e)
        }
        Op::Ext => {
            let ext = arena.ext_of(id).expect("extension record");
            match ext.kind {
                ExtKind::Const if ext.const_id() == Some(ConstId::I) => [0.0, 1.0],
                ExtKind::Complex => {
                    let ch = arena.children_of(id);
                    let re = eval_closed_form(arena, ch[0]);
                    let im = eval_closed_form(arena, ch[1]);
                    [re[0], im[0]]
                }
                other => panic!("unexpected extension in closed form: {other:?}"),
            }
        }
        other => panic!("unexpected op in closed form: {other:?}"),
    }
}

fn cpow(a: [f64; 2], e: [f64; 2]) -> [f64; 2] {
    if e[1] == 0.0 && a[1] == 0.0 && a[0] >= 0.0 {
        return [a[0].powf(e[0]), 0.0];
    }
    let lr = a[0].hypot(a[1]).ln();
    let li = a[1].atan2(a[0]);
    let er = (lr * e[0] - li * e[1]).exp();
    let ang = lr * e[1] + li * e[0];
    [er * ang.cos(), er * ang.sin()]
}

fn poly_eval_z(coeffs: &[f64], z: [f64; 2]) -> [f64; 2] {
    let mut acc = [0.0, 0.0];
    for &c in coeffs.iter().rev() {
        acc = [
            acc[0] * z[0] - acc[1] * z[1] + c,
            acc[0] * z[1] + acc[1] * z[0],
        ];
    }
    acc
}

/// Every closed-form root of degree 3–4 must satisfy `|p(r)| < 1e-10` under
/// complex evaluation, and the roots must reproduce all Vieta identities.
#[test]
fn closed_form_roots_residuals_and_vieta() {
    // (label, ascending coefficients, expected real-root count)
    let cases: &[(&str, &[i64], usize)] = &[
        // F1: four distinct real roots, casus irreducibilis resolvent.
        ("quartic_4real_casus", &[1, -4, -4, 1, 1], 4),
        // Biquadratic (q = 0) with four real roots.
        ("quartic_biquadratic_4real", &[4, 0, -5, 0, 1], 4),
        // Biquadratic (q = 0) with four complex roots.
        ("quartic_biquadratic_4complex", &[1, 0, 0, 0, 1], 0),
        // Two real roots and one complex-conjugate pair (q != 0).
        ("quartic_2real_2complex", &[-1, -1, 0, 1, 1], 2),
        // Four complex roots (cyclotomic Phi_5).
        ("quartic_4complex", &[1, 1, 1, 1, 1], 0),
        // Non-monic, four real roots.
        ("quartic_nonmonic_4real", &[2, 2, -8, -8, 2], 4),
        // Non-monic, four complex roots.
        ("quartic_nonmonic_4complex", &[2, -3, 5, -7, 11], 0),
        // Repeated roots: (x - 1)^2 (x^2 + 1).
        ("quartic_repeated", &[1, -2, 2, -2, 1], 2),
        // Two real + complex pair, all distinct: (x^2 - 1)(x^2 + 2x + 5).
        ("quartic_2real_2complex_distinct", &[-5, -2, 4, 2, 1], 2),
        // Cubic in casus irreducibilis (Cardano must stay branch-safe).
        ("cubic_3real_casus", &[-1, -3, 0, 1], 3),
    ];
    let arena = Arena::new(4);
    let big = &arena.base_big;
    for &(label, coeffs, real_count) in cases {
        let deg = coeffs.len() - 1;
        let dense: Vec<Coeff8> = coeffs
            .iter()
            .map(|&c| Coeff8::from_i128(c as i128, big))
            .collect();
        let x = arena.intern_sym(b(), arena.symbol("x"));
        let roots = closed_form_roots(&arena, &dense, x)
            .unwrap_or_else(|| panic!("{label}: no closed form"));
        assert_eq!(roots.len(), deg, "{label}: root count");
        let fcoeffs: Vec<f64> = coeffs.iter().map(|&c| c as f64).collect();
        let lead = fcoeffs[deg];
        let mut sum = [0.0f64, 0.0];
        let mut prod = [1.0f64, 0.0];
        let mut real_roots = 0usize;
        for (i, &r) in roots.iter().enumerate() {
            let z = eval_closed_form(&arena, r);
            assert!(
                z[0].is_finite() && z[1].is_finite(),
                "{label}: root {i} evaluated to {z:?}"
            );
            let val = poly_eval_z(&fcoeffs, z);
            let mag = val[0].hypot(val[1]);
            assert!(mag < 1e-10, "{label}: root {i} residual {mag} at {z:?}");
            sum = [sum[0] + z[0], sum[1] + z[1]];
            prod = [
                prod[0] * z[0] - prod[1] * z[1],
                prod[0] * z[1] + prod[1] * z[0],
            ];
            if z[1].abs() < 1e-8 * z[0].abs().max(1.0) {
                real_roots += 1;
            }
        }
        assert_eq!(real_roots, real_count, "{label}: real root count");
        // sum r_i = -c_{n-1}/c_n
        let expected_sum = -fcoeffs[deg - 1] / lead;
        assert!(
            (sum[0] - expected_sum).abs() <= 1e-9 * expected_sum.abs().max(1.0)
                && sum[1].abs() <= 1e-9,
            "{label}: sum {sum:?} != {expected_sum}"
        );
        // prod r_i = (-1)^n c_0 / c_n
        let expected_prod = if deg % 2 == 0 {
            fcoeffs[0] / lead
        } else {
            -fcoeffs[0] / lead
        };
        assert!(
            (prod[0] - expected_prod).abs() <= 1e-9 * expected_prod.abs().max(1.0)
                && prod[1].abs() <= 1e-9,
            "{label}: product {prod:?} != {expected_prod}"
        );
        // sum of pairwise products = c_{n-2}/c_n
        let mut pairwise = [0.0f64, 0.0];
        let zs: Vec<[f64; 2]> = roots.iter().map(|&r| eval_closed_form(&arena, r)).collect();
        for i in 0..deg {
            for j in (i + 1)..deg {
                pairwise = [
                    pairwise[0] + zs[i][0] * zs[j][0] - zs[i][1] * zs[j][1],
                    pairwise[1] + zs[i][0] * zs[j][1] + zs[i][1] * zs[j][0],
                ];
            }
        }
        let expected_pair = fcoeffs[deg - 2] / lead;
        assert!(
            (pairwise[0] - expected_pair).abs() <= 1e-8 * expected_pair.abs().max(1.0)
                && pairwise[1].abs() <= 1e-8,
            "{label}: pairwise {pairwise:?} != {expected_pair}"
        );
    }
}

// ----------------------------------------------------------------------
// Leak regressions: kernels must not append to the global base BigArena
// ----------------------------------------------------------------------

fn binom_i(n: u32, k: u32) -> i128 {
    let mut r = 1i128;
    for i in 0..k {
        r = r * (n - i) as i128 / (i + 1) as i128;
    }
    r
}

fn pow_i(b: i128, e: u32) -> i128 {
    let mut r = 1i128;
    for _ in 0..e {
        r *= b;
    }
    r
}

/// Binomial shift `p(x) -> p(x + k)` in ascending coefficients.
fn shift_coeffs(coeffs: &[i128], k: i128) -> Vec<i128> {
    let n = coeffs.len();
    let mut out = vec![0i128; n];
    for (i, &c) in coeffs.iter().enumerate() {
        if c == 0 {
            continue;
        }
        for j in 0..=i {
            out[j] += c * binom_i(i as u32, j as u32) * pow_i(k, (i - j) as u32);
        }
    }
    out
}

fn dense_i128(arena: &Arena, coeffs: &[i128]) -> MPoly {
    let x = arena.intern_sym(b(), arena.symbol("x"));
    let big = &arena.base_big;
    let terms: Vec<ExprId> = coeffs
        .iter()
        .enumerate()
        .filter(|(_, &c)| c != 0)
        .map(|(e, &c)| {
            let ce = arena.intern_int(b(), Coeff8::from_i128(c, big));
            match e {
                0 => ce,
                1 => arena.mul(b(), &[ce, x]),
                _ => arena.mul(b(), &[ce, arena.pow(b(), x, arena.int(b(), e as i64))]),
            }
        })
        .collect();
    MPoly::from_dag(arena, arena.add(b(), &terms), &[x], Ordering::Lex).unwrap()
}

#[test]
fn isolation_and_resultant_do_not_grow_base_big() {
    let arena = Arena::new(4);
    let wilk: Vec<i128> = vec![40320, -109584, 118124, -67284, 22449, -4536, 546, -36, 1];
    let f8: Vec<i128> = vec![3, -5, 2, 4, -7, 1, -3, 2, 1];
    let g8: Vec<i128> = vec![-7, 2, -3, 6, 1, -2, 4, -1, 3];
    let mut isolating = Vec::new();
    let mut pairs = Vec::new();
    for k in 0..200i128 {
        isolating.push(dense_i128(&arena, &shift_coeffs(&wilk, k)));
        pairs.push((
            dense_i128(&arena, &shift_coeffs(&f8, k)),
            dense_i128(&arena, &shift_coeffs(&g8, k)),
        ));
    }
    let before = arena.base_big.len();
    for p in &isolating {
        std::hint::black_box(isolate_real_roots(p, 0, &arena));
    }
    assert_eq!(
        arena.base_big.len(),
        before,
        "isolate_real_roots appended BigVals"
    );
    for (f, g) in &pairs {
        std::hint::black_box(zym_poly::resultant_univariate(f, g, 0, &arena));
    }
    assert_eq!(arena.base_big.len(), before, "resultant appended BigVals");
}
