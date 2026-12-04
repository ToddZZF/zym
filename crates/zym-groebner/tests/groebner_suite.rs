//! Core Gröbner-basis invariants and classic benchmark ideals.

use zym_groebner::{
    buchberger, eliminate, groebner_basis_f4_fp, groebner_basis_fp, groebner_basis_q,
    ideal_membership, normal_form, Field, FpField, MonomialOrder, Poly, QField,
};

const P: u64 = 998_244_353;

fn q(nvars: usize, order: MonomialOrder, terms: &[(Vec<u32>, i64)]) -> Poly<QField> {
    Poly::from_terms(
        nvars,
        order,
        QField,
        terms
            .iter()
            .map(|(e, c)| (e.clone(), zym_core::BigVal::from_i64(*c)))
            .collect(),
    )
}

fn e(exp: &[u32]) -> Vec<u32> {
    exp.to_vec()
}

fn assert_reduced_basis<F: Field>(basis: &[Poly<F>]) {
    for (i, g) in basis.iter().enumerate() {
        assert!(!g.is_zero(), "basis contains zero");
        assert!(g.is_monic(), "basis element {i} is not monic: {:?}", g);
        let others: Vec<Poly<F>> = basis
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != i)
            .map(|(_, p)| p.clone())
            .collect();
        let mut rem = g.reduce(&others);
        rem.make_monic();
        assert_eq!(
            rem, *g,
            "basis element {i} is not reduced w.r.t. the others"
        );
        for (j, h) in basis.iter().enumerate().skip(i + 1) {
            let s = g.spoly(h);
            assert!(
                s.reduce(basis).is_zero(),
                "S({i},{j}) does not reduce to zero"
            );
        }
    }
}

fn twisted_cubic_q() -> Vec<Poly<QField>> {
    vec![
        q(
            3,
            MonomialOrder::GRevLex,
            &[(e(&[2, 0, 0]), 1), (e(&[0, 1, 0]), -1)],
        ),
        q(
            3,
            MonomialOrder::GRevLex,
            &[(e(&[3, 0, 0]), 1), (e(&[0, 0, 1]), -1)],
        ),
    ]
}

fn circle_hyperbola_q() -> Vec<Poly<QField>> {
    vec![
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[2, 0]), 1), (e(&[0, 2]), 1), (e(&[0, 0]), -1)],
        ),
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[1, 1]), 1), (e(&[0, 0]), -1)],
        ),
    ]
}

fn katsura(n: usize, order: MonomialOrder) -> Vec<Poly<QField>> {
    let nv = n + 1;
    let mut out = Vec::new();
    // f0 = u0 + 2*u1 + ... + 2*un - 1
    let mut terms = vec![(e(&vec![0u32; nv]), -1i64)];
    for i in 0..nv {
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        terms.push((ex, if i == 0 { 1 } else { 2 }));
    }
    out.push(q(nv, order, &terms));
    for i in 0..n {
        let mut acc = vec![(e(&vec![0u32; nv]), 0i64)];
        // sum_{j=-n}^{n} u_|j| * u_|i-j|, with out-of-range indices treated
        // as zero; symmetric pairs are doubled.
        for j in -(n as i64)..=(n as i64) {
            let a = j.unsigned_abs() as usize;
            let d = i as i64 - j;
            let b = d.unsigned_abs() as usize;
            if a > n || b > n {
                continue;
            }
            let mut ex = vec![0u32; nv];
            ex[a] += 1;
            ex[b] += 1;
            let mut found = false;
            for (ex2, c) in acc.iter_mut() {
                if *ex2 == ex {
                    *c += 1;
                    found = true;
                    break;
                }
            }
            if !found {
                acc.push((ex, 1));
            }
        }
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        acc.push((ex, -1));
        out.push(q(nv, order, &acc));
    }
    out
}

fn cyclic4(order: MonomialOrder) -> Vec<Poly<QField>> {
    let n = 4;
    let mut out = Vec::new();
    for d in 1..=n {
        let mut terms = Vec::new();
        for start in 0..n {
            let mut ex = vec![0u32; n];
            for k in 0..d {
                ex[(start + k) % n] = 1;
            }
            // cyclic sums are over consecutive variables; for d=4 the
            // product is x0*x1*x2*x3 for every start, so combine below.
            terms.push((ex, 1i64));
        }
        if d == n {
            // x0*x1*x2*x3 - 1
            let mut ex = vec![1u32; n];
            terms = vec![(ex.clone(), 1)];
            ex = vec![0u32; n];
            terms.push((ex, -1));
        }
        out.push(q(n, order, &terms));
    }
    out
}

#[test]
fn twisted_cubic_q_is_reduced_and_contains_relation() {
    let gens = twisted_cubic_q();
    let gb = groebner_basis_q(&gens);
    assert_reduced_basis(&gb);
    // x*y - z belongs to the ideal.
    let xy_z = q(
        3,
        MonomialOrder::GRevLex,
        &[(e(&[1, 1, 0]), 1), (e(&[0, 0, 1]), -1)],
    );
    assert!(ideal_membership(&xy_z, &gens, MonomialOrder::GRevLex));
}

#[test]
fn circle_hyperbola_q_and_fp_match_invariants() {
    let gb = groebner_basis_q(&circle_hyperbola_q());
    assert_reduced_basis(&gb);
    let gens_fp: Vec<_> = circle_hyperbola_q()
        .iter()
        .map(|p| {
            let field = FpField::new(P);
            Poly::from_terms(
                p.nvars,
                p.order,
                field.clone(),
                p.terms
                    .iter()
                    .map(|t| {
                        (
                            t.exp.clone(),
                            field.from_i64(t.coeff.to_i64_checked().unwrap()),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let gb_fp = groebner_basis_fp(&gens_fp);
    assert_reduced_basis(&gb_fp);
}

#[test]
fn katsura3_q_and_fp_match_invariants() {
    let gens = katsura(3, MonomialOrder::GRevLex);
    let gb = groebner_basis_q(&gens);
    assert_reduced_basis(&gb);
    let field = FpField::new(P);
    let gens_fp: Vec<_> = gens
        .iter()
        .map(|p| {
            Poly::from_terms(
                p.nvars,
                p.order,
                field.clone(),
                p.terms
                    .iter()
                    .map(|t| {
                        (
                            t.exp.clone(),
                            field.from_i64(t.coeff.to_i64_checked().unwrap()),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let gb_fp = groebner_basis_fp(&gens_fp);
    assert_reduced_basis(&gb_fp);
}

#[test]
fn cyclic4_q_is_reduced() {
    let gens = cyclic4(MonomialOrder::GRevLex);
    let gb = groebner_basis_q(&gens);
    assert_reduced_basis(&gb);
}

#[test]
fn f4_matches_buchberger_on_classics() {
    let field = FpField::new(P);
    let mp = |gens: &[Poly<QField>]| -> Vec<Poly<FpField>> {
        gens.iter()
            .map(|p| {
                Poly::from_terms(
                    p.nvars,
                    p.order,
                    field.clone(),
                    p.terms
                        .iter()
                        .map(|t| {
                            (
                                t.exp.clone(),
                                field.from_i64(t.coeff.to_i64_checked().unwrap()),
                            )
                        })
                        .collect(),
                )
            })
            .collect()
    };
    for gens in [
        mp(&twisted_cubic_q()),
        mp(&circle_hyperbola_q()),
        mp(&katsura(3, MonomialOrder::GRevLex)),
        mp(&cyclic4(MonomialOrder::GRevLex)),
    ] {
        let b = groebner_basis_fp(&gens);
        let f = groebner_basis_f4_fp(&gens);
        assert_eq!(b, f, "F4 and Buchberger differ");
    }
}

#[test]
fn elimination_yields_intersection_only() {
    let gens = circle_hyperbola_q();
    let elim = eliminate(&gens, &[0]);
    assert!(!elim.is_empty());
    for p in &elim {
        assert!(
            p.terms.iter().all(|t| t.exp[0] == 0),
            "eliminated polynomial still contains x0"
        );
    }
    // The elimination ideal is generated by y^4 - y^2 + 1 (up to a scalar).
    assert_eq!(elim.len(), 1, "unexpected elimination basis: {elim:?}");
    let p = &elim[0];
    assert_eq!(p.terms[0].exp, vec![0, 4]);

    // Eliminating y (a non-prefix variable) yields x^4 - x^2 + 1.
    let elim_y = eliminate(&gens, &[1]);
    assert_eq!(elim_y.len(), 1);
    assert_eq!(elim_y[0].terms[0].exp, vec![4, 0]);
}

#[test]
fn inconsistent_ideal_is_unit() {
    let gens = vec![
        q(1, MonomialOrder::GRevLex, &[(e(&[1]), 1), (e(&[0]), -1)]),
        q(1, MonomialOrder::GRevLex, &[(e(&[1]), 1), (e(&[0]), -2)]),
    ];
    let gb = groebner_basis_q(&gens);
    assert_eq!(gb.len(), 1);
    assert!(gb[0].is_nonzero_constant());
    let zero = q(1, MonomialOrder::GRevLex, &[(e(&[0]), 0)]);
    assert!(ideal_membership(&zero, &gens, MonomialOrder::GRevLex));
    let one = q(1, MonomialOrder::GRevLex, &[(e(&[0]), 1)]);
    assert!(ideal_membership(&one, &gens, MonomialOrder::GRevLex));
}

#[test]
fn normal_form_is_stable() {
    let gens = circle_hyperbola_q();
    let gb = buchberger(&gens);
    let f = q(
        2,
        MonomialOrder::GRevLex,
        &[(e(&[3, 1]), 2), (e(&[0, 2]), -3), (e(&[0, 0]), 7)],
    );
    let r = normal_form(&f, &gb, MonomialOrder::GRevLex);
    assert!(r.reduce(&gb) == r);
}

fn reorder<F: Field>(p: &Poly<F>, order: MonomialOrder) -> Poly<F> {
    Poly::from_terms(
        p.nvars,
        order,
        p.field.clone(),
        p.terms
            .iter()
            .map(|t| (t.exp.clone(), t.coeff.clone()))
            .collect(),
    )
}

fn to_order<F: Field>(gens: &[Poly<F>], order: MonomialOrder) -> Vec<Poly<F>> {
    gens.iter().map(|p| reorder(p, order)).collect()
}

#[test]
fn fglm_matches_direct_lex_over_q() {
    for gens in [
        circle_hyperbola_q(),
        katsura(3, MonomialOrder::GRevLex),
        katsura(4, MonomialOrder::GRevLex),
    ] {
        let src = groebner_basis_q(&gens);
        let via_fglm = zym_groebner::fglm_to_lex(&src).unwrap();
        let direct = groebner_basis_q(&to_order(&gens, MonomialOrder::Lex));
        assert_eq!(via_fglm, direct, "FGLM mismatch");
    }
}

#[test]
fn fglm_matches_direct_lex_over_fp() {
    let field = FpField::new(P);
    for gens_q in [circle_hyperbola_q(), katsura(3, MonomialOrder::GRevLex)] {
        let gens: Vec<Poly<FpField>> = gens_q
            .iter()
            .map(|p| {
                Poly::from_terms(
                    p.nvars,
                    p.order,
                    field.clone(),
                    p.terms
                        .iter()
                        .map(|t| {
                            (
                                t.exp.clone(),
                                field.from_i64(t.coeff.to_i64_checked().unwrap()),
                            )
                        })
                        .collect(),
                )
            })
            .collect();
        let src = groebner_basis_fp(&gens);
        let via_fglm = zym_groebner::fglm_to_lex(&src).unwrap();
        let direct = groebner_basis_fp(&to_order(&gens, MonomialOrder::Lex));
        assert_eq!(via_fglm, direct, "FGLM mismatch over F_p");
    }
}

fn eval_q_at(p: &Poly<QField>, values: &[zym_core::BigVal]) -> zym_core::BigVal {
    let mut acc = zym_core::BigVal::zero();
    for t in p.terms.iter() {
        let mut term = t.coeff.clone();
        for (j, &e) in t.exp.iter().enumerate() {
            for _ in 0..e {
                term = term.mul_borrowed(&values[j]);
            }
        }
        acc = acc.add_borrowed(&term);
    }
    acc
}

fn rational_solution(arena: &zym_core::Arena, values: &[i64]) -> Vec<zym_core::ExprId> {
    values
        .iter()
        .map(|&v| arena.int(zym_core::RegionKind::Base, v))
        .collect()
}

#[test]
fn solver_inconsistent_and_positive_dimensional() {
    let arena = zym_core::Arena::new(4);
    let gens = vec![
        q(1, MonomialOrder::GRevLex, &[(e(&[1]), 1), (e(&[0]), -1)]),
        q(1, MonomialOrder::GRevLex, &[(e(&[1]), 1), (e(&[0]), -2)]),
    ];
    assert_eq!(
        zym_groebner::solve_polynomial_system_auto(&gens, &arena),
        zym_groebner::SolveStatus::Inconsistent
    );
    let xy = vec![q(2, MonomialOrder::GRevLex, &[(e(&[1, 1]), 1)])];
    assert_eq!(
        zym_groebner::solve_polynomial_system_auto(&xy, &arena),
        zym_groebner::SolveStatus::PositiveDimensional
    );
    assert_eq!(
        zym_groebner::solve_polynomial_system_auto(&cyclic4(MonomialOrder::GRevLex), &arena),
        zym_groebner::SolveStatus::PositiveDimensional
    );
}

#[test]
fn solver_unit_circle_system() {
    let arena = zym_core::Arena::new(4);
    let gens = vec![
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[2, 0]), 1), (e(&[0, 0]), -1)],
        ),
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[0, 2]), 1), (e(&[0, 0]), -1)],
        ),
    ];
    let zym_groebner::SolveStatus::ZeroDimensional(solutions) =
        zym_groebner::solve_polynomial_system_auto(&gens, &arena)
    else {
        panic!("expected finite solutions");
    };
    assert_eq!(solutions.len(), 4);
    let expected = [
        rational_solution(&arena, &[1, 1]),
        rational_solution(&arena, &[1, -1]),
        rational_solution(&arena, &[-1, 1]),
        rational_solution(&arena, &[-1, -1]),
    ];
    for sol in &solutions {
        assert!(expected.contains(sol), "unexpected solution: {sol:?}");
        let vals: Vec<_> = sol
            .iter()
            .map(|&id| {
                let c = arena.coeff_of(id).unwrap();
                c.to_bigval(arena.big_of_coeff(c))
            })
            .collect();
        for g in &gens {
            assert!(
                eval_q_at(g, &vals).is_zero(),
                "solution does not satisfy input"
            );
        }
    }
}

#[test]
fn solver_sum_and_product() {
    let arena = zym_core::Arena::new(4);
    // x + y = 3, x*y = 2
    let gens = vec![
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[1, 0]), 1), (e(&[0, 1]), 1), (e(&[0, 0]), -3)],
        ),
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[1, 1]), 1), (e(&[0, 0]), -2)],
        ),
    ];
    let zym_groebner::SolveStatus::ZeroDimensional(mut solutions) =
        zym_groebner::solve_polynomial_system_auto(&gens, &arena)
    else {
        panic!("expected finite solutions");
    };
    let mut expected = vec![
        rational_solution(&arena, &[1, 2]),
        rational_solution(&arena, &[2, 1]),
    ];
    solutions.sort_by_key(|s| s[0].0);
    expected.sort_by_key(|s| s[0].0);
    assert_eq!(solutions, expected);
    for sol in &solutions {
        let vals: Vec<_> = sol
            .iter()
            .map(|&id| {
                let c = arena.coeff_of(id).unwrap();
                c.to_bigval(arena.big_of_coeff(c))
            })
            .collect();
        for g in &gens {
            assert!(eval_q_at(g, &vals).is_zero());
        }
    }
}

#[test]
fn solver_circle_hyperbola_has_four_exact_solutions() {
    let arena = zym_core::Arena::new(4);
    let gens = circle_hyperbola_q();
    let zym_groebner::SolveStatus::ZeroDimensional(solutions) =
        zym_groebner::solve_polynomial_system_auto(&gens, &arena)
    else {
        panic!("expected finite solutions");
    };
    assert_eq!(solutions.len(), 4);
    for s in &solutions {
        assert_eq!(s.len(), 2);
    }
}

fn expr_int(arena: &zym_core::Arena, v: i64) -> zym_core::ExprId {
    arena.int(zym_core::RegionKind::Base, v)
}

fn expr_sym(arena: &zym_core::Arena, name: &str) -> zym_core::ExprId {
    let s = arena.symbol(name);
    arena.intern_sym(zym_core::RegionKind::Base, s)
}

fn expr_mul(arena: &zym_core::Arena, factors: &[zym_core::ExprId]) -> zym_core::ExprId {
    arena.mul(zym_core::RegionKind::Base, factors)
}

fn expr_add(arena: &zym_core::Arena, terms: &[zym_core::ExprId]) -> zym_core::ExprId {
    arena.add(zym_core::RegionKind::Base, terms)
}

#[test]
fn expr_bridge_groebner_and_membership() {
    let arena = zym_core::Arena::new(4);
    let x = expr_sym(&arena, "x");
    let y = expr_sym(&arena, "y");
    let x2 = expr_mul(&arena, &[x, x]);
    let y2 = expr_mul(&arena, &[y, y]);
    let one = expr_int(&arena, 1);
    let circle = expr_add(
        &arena,
        &[x2, y2, arena.neg(zym_core::RegionKind::Base, one)],
    );
    let xy = expr_mul(&arena, &[x, y]);
    let hyperbola = expr_add(&arena, &[xy, arena.neg(zym_core::RegionKind::Base, one)]);
    let gb =
        zym_groebner::groebner_basis_expr(&arena, &[circle, hyperbola], MonomialOrder::GRevLex)
            .unwrap();
    assert_eq!(gb.len(), 3, "unexpected basis size: {gb:?}");
    for g in [circle, hyperbola] {
        let nf = zym_groebner::normal_form_expr(&arena, g, &gb, MonomialOrder::GRevLex).unwrap();
        assert_eq!(nf, zym_core::ExprId::ZERO);
        assert!(
            zym_groebner::ideal_membership_expr(&arena, g, &gb, MonomialOrder::GRevLex).unwrap()
        );
    }
    // x-y^2 is not in the circle/hyperbola ideal.
    let x_minus_y2 = expr_add(&arena, &[x, arena.neg(zym_core::RegionKind::Base, y2)]);
    assert!(!zym_groebner::ideal_membership_expr(
        &arena,
        x_minus_y2,
        &[circle, hyperbola],
        MonomialOrder::GRevLex
    )
    .unwrap());
}

#[test]
fn expr_bridge_fp_and_solver() {
    let arena = zym_core::Arena::new(4);
    let x = expr_sym(&arena, "x");
    let y = expr_sym(&arena, "y");
    let three = expr_int(&arena, 3);
    let two = expr_int(&arena, 2);
    let sum = expr_add(
        &arena,
        &[x, y, arena.neg(zym_core::RegionKind::Base, three)],
    );
    let prod = expr_add(
        &arena,
        &[
            expr_mul(&arena, &[x, y]),
            arena.neg(zym_core::RegionKind::Base, two),
        ],
    );
    let gb_fp =
        zym_groebner::groebner_basis_expr_fp(&arena, &[sum, prod], MonomialOrder::GRevLex, P)
            .unwrap();
    assert_eq!(gb_fp.len(), 2);
    let status = zym_groebner::solve_poly_system_expr(&arena, &[sum, prod], &[x, y]).unwrap();
    let zym_groebner::SolveStatus::ZeroDimensional(solutions) = status else {
        panic!("expected finite solutions");
    };
    assert_eq!(solutions.len(), 2);
    for s in solutions {
        assert_eq!(s.len(), 2);
        for v in s {
            assert!(v == expr_int(&arena, 1) || v == expr_int(&arena, 2));
        }
    }
}

#[test]
fn expr_bridge_has_zero_base_big_delta() {
    let arena = zym_core::Arena::new(4);
    let x = expr_sym(&arena, "x");
    let y = expr_sym(&arena, "y");
    for k in 1..200i64 {
        let c = expr_int(&arena, k);
        let x2 = expr_mul(&arena, &[x, x]);
        let y2 = expr_mul(&arena, &[y, y]);
        let f = expr_add(&arena, &[x2, y2, arena.neg(zym_core::RegionKind::Base, c)]);
        let g = expr_add(
            &arena,
            &[
                expr_mul(&arena, &[x, y]),
                arena.neg(zym_core::RegionKind::Base, expr_int(&arena, 1)),
            ],
        );
        let before = arena.base_big.len();
        let gb =
            zym_groebner::groebner_basis_expr(&arena, &[f, g], MonomialOrder::GRevLex).unwrap();
        assert_eq!(arena.base_big.len(), before, "base_big grew in call {k}");
        assert!(!gb.is_empty());
        let _ = zym_groebner::normal_form_expr(&arena, f, &gb, MonomialOrder::GRevLex).unwrap();
        assert_eq!(arena.base_big.len(), before, "normal_form grew base_big");
    }
}

#[test]
fn katsura4_q_and_fp_match_invariants() {
    let gens = katsura(4, MonomialOrder::GRevLex);
    let gb = groebner_basis_q(&gens);
    assert!(!gb.is_empty());
    assert_reduced_basis(&gb);
    let field = FpField::new(P);
    let gens_fp: Vec<_> = gens
        .iter()
        .map(|p| {
            Poly::from_terms(
                p.nvars,
                p.order,
                field.clone(),
                p.terms
                    .iter()
                    .map(|t| {
                        (
                            t.exp.clone(),
                            field.from_i64(t.coeff.to_i64_checked().unwrap()),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let gb_fp = groebner_basis_fp(&gens_fp);
    assert_reduced_basis(&gb_fp);
    assert_eq!(gb.len(), gb_fp.len());
}

#[test]
fn cyclic4_fp_matches_q_structure() {
    let field = FpField::new(P);
    let gens: Vec<_> = cyclic4(MonomialOrder::GRevLex)
        .iter()
        .map(|p| {
            Poly::from_terms(
                p.nvars,
                p.order,
                field.clone(),
                p.terms
                    .iter()
                    .map(|t| {
                        (
                            t.exp.clone(),
                            field.from_i64(t.coeff.to_i64_checked().unwrap()),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let gb = groebner_basis_fp(&gens);
    assert_reduced_basis(&gb);
    let f4 = zym_groebner::groebner_basis_f4_fp(&gens);
    assert_eq!(gb, f4);
}

fn f4_matches_buchberger_on_katsura(n: usize) {
    let field = FpField::new(P);
    let gens: Vec<_> = katsura(n, MonomialOrder::GRevLex)
        .iter()
        .map(|p| {
            Poly::from_terms(
                p.nvars,
                p.order,
                field.clone(),
                p.terms
                    .iter()
                    .map(|t| {
                        (
                            t.exp.clone(),
                            field.from_i64(t.coeff.to_i64_checked().unwrap()),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let b = groebner_basis_fp(&gens);
    let f = groebner_basis_f4_fp(&gens);
    assert_eq!(b, f);
    assert_reduced_basis(&f);
}

#[test]
fn f4_matches_buchberger_on_katsura4() {
    f4_matches_buchberger_on_katsura(4);
}

#[test]
fn f4_matches_buchberger_on_katsura5() {
    f4_matches_buchberger_on_katsura(5);
}

/// Katsura-6 (7 variables, the largest ideal that still fits the packed
/// `MonoCtx` fast path) has no Buchberger reference locally: the S-polynomial
/// zero-reduction check is the Gröbner certificate, and the second run pins
/// the deterministic result (the C block distributes over the pool whenever
/// the batch is large enough).
#[test]
fn f4_katsura6_is_a_reduced_groebner_basis() {
    let field = FpField::new(P);
    let gens: Vec<_> = katsura(6, MonomialOrder::GRevLex)
        .iter()
        .map(|p| {
            Poly::from_terms(
                p.nvars,
                p.order,
                field.clone(),
                p.terms
                    .iter()
                    .map(|t| {
                        (
                            t.exp.clone(),
                            field.from_i64(t.coeff.to_i64_checked().unwrap()),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let f4 = groebner_basis_f4_fp(&gens);
    assert_reduced_basis(&f4);
    assert_eq!(f4, groebner_basis_f4_fp(&gens));
}

#[test]
fn monomial_orders_differ_as_expected() {
    use std::cmp::Ordering;
    use zym_groebner::monomial::{divides, lcm, pure_power};
    let x0 = [1u32, 0];
    let x1sq = [0u32, 2];
    assert_eq!(MonomialOrder::Lex.cmp(&x0, &x1sq), Ordering::Greater);
    assert_eq!(MonomialOrder::GrLex.cmp(&x0, &x1sq), Ordering::Less);
    assert_eq!(MonomialOrder::GRevLex.cmp(&x0, &x1sq), Ordering::Less);
    let a = [0u32, 2, 0];
    let b = [0u32, 1, 1];
    let block = MonomialOrder::Block { first_k: 1 };
    assert_eq!(block.cmp(&a, &[1, 0, 0]), Ordering::Less);
    assert_eq!(block.cmp(&a, &b), Ordering::Greater);
    assert!(divides(&[1, 0], &[2, 3]));
    assert!(!divides(&[0, 2], &[2, 1]));
    assert_eq!(lcm(&[2, 1], &[1, 3]), vec![2, 3]);
    assert_eq!(pure_power(&[0, 3]), Some((1, 3)));
    assert_eq!(pure_power(&[1, 1]), None);
}

#[test]
fn reference_circle_basis_exact() {
    let gb = groebner_basis_q(&circle_hyperbola_q());
    assert_eq!(gb.len(), 3);
    // Canonical output order is ascending leading monomial.
    // x*y - 1
    assert_eq!(gb[0].terms[0].exp, vec![1, 1]);
    assert_eq!(gb[0].terms[1].exp, vec![0, 0]);
    // x^2 + y^2 - 1
    assert_eq!(gb[1].terms[0].exp, vec![2, 0]);
    // y^3 + x - y
    assert_eq!(gb[2].terms[0].exp, vec![0, 3]);
    assert_eq!(gb[2].terms[1].exp, vec![1, 0]);
    assert_eq!(gb[2].terms[2].exp, vec![0, 1]);
}

fn show_expr(arena: &zym_core::Arena, id: zym_core::ExprId) -> String {
    use zym_core::Op;
    match arena.op(id) {
        Op::Zero => "0".into(),
        Op::Int | Op::Rat => arena.coeff_to_string(arena.coeff_of(id).unwrap()),
        Op::Sym => arena
            .symbols
            .name(zym_core::SymbolId(arena.node(id).payload))
            .to_string(),
        Op::Add | Op::Mul => {
            let op = if arena.op(id) == Op::Add { "+" } else { "*" };
            let parts: Vec<String> = arena
                .children_of(id)
                .iter()
                .map(|&c| show_expr(arena, c))
                .collect();
            format!("({})", parts.join(op))
        }
        Op::Pow => {
            let ch = arena.children_of(id);
            format!("({}^{})", show_expr(arena, ch[0]), show_expr(arena, ch[1]))
        }
        Op::Fun => "fun".into(),
        Op::Ext => "ext".into(),
    }
}

fn eval_poly_expr(
    arena: &zym_core::Arena,
    p: &Poly<QField>,
    vals: &[zym_core::ExprId],
) -> zym_core::ExprId {
    let kind = zym_core::RegionKind::Base;
    let mut terms = Vec::new();
    for t in p.terms.iter() {
        let c = zym_core::Coeff8::demote(t.coeff.clone(), &arena.base_big);
        let mut factors = vec![arena.intern_int(kind, c)];
        for (j, &e) in t.exp.iter().enumerate() {
            if e == 0 {
                continue;
            }
            let mut v = zym_core::ExprId::ONE;
            for _ in 0..e {
                v = arena.mul(kind, &[v, vals[j]]);
            }
            factors.push(v);
        }
        terms.push(arena.mul(kind, &factors));
    }
    arena.add(kind, &terms)
}

#[test]
fn solver_real_radicals_verified_by_substitution() {
    let arena = zym_core::Arena::new(4);
    // x^2 = 2, y^2 = 3: four exact real solutions with radical coordinates.
    let gens = vec![
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[2, 0]), 1), (e(&[0, 0]), -2)],
        ),
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[0, 2]), 1), (e(&[0, 0]), -3)],
        ),
    ];
    let zym_groebner::SolveStatus::ZeroDimensional(solutions) =
        zym_groebner::solve_polynomial_system_auto(&gens, &arena)
    else {
        panic!("expected finite solutions");
    };
    assert_eq!(solutions.len(), 4);
    for sol in &solutions {
        assert_eq!(sol.len(), 2);
        for g in &gens {
            let v = zym_rules::cancel(&arena, eval_poly_expr(&arena, g, sol));
            assert_eq!(
                v,
                zym_core::ExprId::ZERO,
                "solution [{}] does not satisfy the system (residual [{}])",
                sol.iter()
                    .map(|&e| show_expr(&arena, e))
                    .collect::<Vec<_>>()
                    .join(", "),
                show_expr(&arena, v)
            );
        }
    }
}

#[test]
fn twisted_cubic_fp_invariants() {
    let field = FpField::new(P);
    let gens: Vec<_> = twisted_cubic_q()
        .iter()
        .map(|p| {
            Poly::from_terms(
                p.nvars,
                p.order,
                field.clone(),
                p.terms
                    .iter()
                    .map(|t| {
                        (
                            t.exp.clone(),
                            field.from_i64(t.coeff.to_i64_checked().unwrap()),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let gb = groebner_basis_fp(&gens);
    assert_eq!(gb.len(), 3);
    assert_reduced_basis(&gb);
    let f4 = zym_groebner::groebner_basis_f4_fp(&gens);
    assert_eq!(gb, f4);
}

#[test]
fn solver_katsura3_yields_eight_exact_solutions() {
    let arena = zym_core::Arena::new(4);
    let gens = katsura(3, MonomialOrder::GRevLex);
    let status = zym_groebner::solve_polynomial_system_auto(&gens, &arena);
    let zym_groebner::SolveStatus::ZeroDimensional(solutions) = status else {
        panic!("Katsura-3 is zero-dimensional");
    };
    // Reference Lex basis: u3*(3u3-1)*(sextic), so the ideal has degree 8.
    assert_eq!(solutions.len(), 8);
    for s in &solutions {
        assert_eq!(s.len(), 4);
    }
}

#[test]
fn solver_explicit_variable_api() {
    let arena = zym_core::Arena::new(4);
    let x = expr_sym(&arena, "x");
    let y = expr_sym(&arena, "y");
    let gens = vec![
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[1, 0]), 1), (e(&[0, 1]), 1), (e(&[0, 0]), -3)],
        ),
        q(
            2,
            MonomialOrder::GRevLex,
            &[(e(&[1, 1]), 1), (e(&[0, 0]), -2)],
        ),
    ];
    let zym_groebner::SolveStatus::ZeroDimensional(solutions) =
        zym_groebner::solve_polynomial_system(&gens, &[x, y], &arena)
    else {
        panic!("expected finite solutions");
    };
    assert_eq!(solutions.len(), 2);
    for s in &solutions {
        assert_eq!(s.len(), 2);
        for v in s {
            assert!(v == &expr_int(&arena, 1) || v == &expr_int(&arena, 2));
        }
    }
}
