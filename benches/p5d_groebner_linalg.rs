//! Phase 5D microbenchmark: Gröbner engines, FGLM, symbolic matrices and
//! exact integer normal forms.

use std::time::Instant;

use zym_core::{Arena, BigVal, ExprId, RegionKind};
use zym_groebner::{
    fglm_to_lex, groebner_basis_f4_fp, groebner_basis_fp, groebner_basis_q, Field, FpField,
    MonomialOrder, Poly, QField,
};
use zym_linalg::int_forms::{hnf, lll, snf, IntMatrix};
use zym_linalg::symbolic::{self, SymMatrix};

const P: u64 = 998_244_353;

fn report(label: &str, iters: u32, secs: f64) {
    println!(
        "  {label:<40} {:>10.3} us/iter   {:>8} iters",
        secs * 1e6 / iters as f64,
        iters
    );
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

fn qpoly(n: usize, order: MonomialOrder, terms: &[(Vec<u32>, i64)]) -> Poly<QField> {
    Poly::from_terms(
        n,
        order,
        QField,
        terms
            .iter()
            .map(|(e, c)| (e.clone(), BigVal::from_i64(*c)))
            .collect(),
    )
}

fn to_fp(gens: &[Poly<QField>]) -> Vec<Poly<FpField>> {
    let field = FpField::new(P);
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
}

fn katsura(n: usize, order: MonomialOrder) -> Vec<Poly<QField>> {
    let nv = n + 1;
    let mut out = Vec::new();
    let mut terms = vec![(vec![0u32; nv], -1i64)];
    for i in 0..nv {
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        terms.push((ex, if i == 0 { 1 } else { 2 }));
    }
    out.push(qpoly(nv, order, &terms));
    for i in 0..n {
        let mut acc: Vec<(Vec<u32>, i64)> = vec![(vec![0u32; nv], 0)];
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
            if let Some(slot) = acc.iter_mut().find(|(e, _)| *e == ex) {
                slot.1 += 1;
            } else {
                acc.push((ex, 1));
            }
        }
        let mut ex = vec![0u32; nv];
        ex[i] = 1;
        acc.push((ex, -1));
        out.push(qpoly(nv, order, &acc));
    }
    out
}

fn cyclic(n: usize, order: MonomialOrder) -> Vec<Poly<QField>> {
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
            let ex = vec![1u32; n];
            terms = vec![(ex, 1), (vec![0u32; n], -1)];
        }
        out.push(qpoly(n, order, &terms));
    }
    out
}

fn int(a: &Arena, v: i64) -> ExprId {
    a.int(RegionKind::Base, v)
}

fn sym(a: &Arena, name: &str) -> ExprId {
    let s = a.symbol(name);
    a.intern_sym(RegionKind::Base, s)
}

fn add(a: &Arena, xs: &[ExprId]) -> ExprId {
    a.add(RegionKind::Base, xs)
}

/// FNV-1a digest of an `F_p` basis: every monomial exponent and coefficient,
/// in the basis order the engine returns. Printed so the 1-thread and
/// 16-thread runs can be compared byte-for-byte.
fn fp_basis_digest(basis: &[Poly<FpField>]) -> u64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    let mut step = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    step(&(basis.len() as u64).to_le_bytes());
    for poly in basis {
        step(&(poly.terms.len() as u64).to_le_bytes());
        for term in &poly.terms {
            for e in &term.exp {
                step(&e.to_le_bytes());
            }
            step(&term.coeff.to_le_bytes());
        }
    }
    hash
}

fn main() {
    println!("p5d_groebner_linalg");

    let kat3 = katsura(3, MonomialOrder::GRevLex);
    let kat4 = katsura(4, MonomialOrder::GRevLex);
    let kat5 = katsura(5, MonomialOrder::GRevLex);
    let kat6 = katsura(6, MonomialOrder::GRevLex);
    let cyc4 = cyclic(4, MonomialOrder::GRevLex);
    let cyc3 = cyclic(3, MonomialOrder::GRevLex);
    let kat4_fp = to_fp(&kat4);
    let kat5_fp = to_fp(&kat5);
    let kat6_fp = to_fp(&kat6);
    let cyc4_fp = to_fp(&cyc4);
    let kat3_gb = groebner_basis_q(&kat3);
    let cyc4_gb = groebner_basis_q(&cyc4);
    let cyc3_gb = groebner_basis_q(&cyc3);

    report(
        "groebner_fp Buchberger Katsura-4",
        20,
        best_of(20, || {
            std::hint::black_box(groebner_basis_fp(std::hint::black_box(&kat4_fp)));
        }),
    );
    report(
        "groebner_fp F4 Katsura-4",
        20,
        best_of(20, || {
            std::hint::black_box(groebner_basis_f4_fp(std::hint::black_box(&kat4_fp)));
        }),
    );
    report(
        "groebner_fp Buchberger Cyclic-4",
        20,
        best_of(20, || {
            std::hint::black_box(groebner_basis_fp(std::hint::black_box(&cyc4_fp)));
        }),
    );
    report(
        "groebner_fp F4 Cyclic-4",
        20,
        best_of(20, || {
            std::hint::black_box(groebner_basis_f4_fp(std::hint::black_box(&cyc4_fp)));
        }),
    );
    report(
        "groebner_fp Buchberger Katsura-5",
        3,
        best_of(3, || {
            std::hint::black_box(groebner_basis_fp(std::hint::black_box(&kat5_fp)));
        }),
    );
    report(
        "groebner_fp F4 Katsura-5",
        20,
        best_of(20, || {
            std::hint::black_box(groebner_basis_f4_fp(std::hint::black_box(&kat5_fp)));
        }),
    );
    report(
        "groebner_fp F4 Katsura-6",
        5,
        best_of(5, || {
            std::hint::black_box(groebner_basis_f4_fp(std::hint::black_box(&kat6_fp)));
        }),
    );
    for (label, gens) in [("Katsura-5", &kat5_fp), ("Katsura-6", &kat6_fp)] {
        let basis = groebner_basis_f4_fp(gens);
        println!(
            "  groebner_fp F4 {label} basis: terms={} digest={:016x}",
            basis.len(),
            fp_basis_digest(&basis)
        );
    }
    report(
        "groebner_q Katsura-3",
        20,
        best_of(20, || {
            std::hint::black_box(groebner_basis_q(std::hint::black_box(&kat3)));
        }),
    );
    report(
        "groebner_q Cyclic-4",
        20,
        best_of(20, || {
            std::hint::black_box(groebner_basis_q(std::hint::black_box(&cyc4)));
        }),
    );

    report(
        "fglm Katsura-3 grevlex->lex",
        50,
        best_of(50, || {
            std::hint::black_box(fglm_to_lex(std::hint::black_box(&kat3_gb)).ok());
        }),
    );
    let kat4_gb = groebner_basis_q(&kat4);
    report(
        "fglm Katsura-4 grevlex->lex",
        10,
        best_of(10, || {
            std::hint::black_box(fglm_to_lex(std::hint::black_box(&kat4_gb)).ok());
        }),
    );
    report(
        "fglm Cyclic-3 grevlex->lex",
        100,
        best_of(100, || {
            std::hint::black_box(fglm_to_lex(std::hint::black_box(&cyc3_gb)).ok());
        }),
    );
    // Cyclic-4 is positive-dimensional: no GRevLex -> Lex FGLM conversion
    // exists (the quotient algebra is infinite-dimensional). This is an
    // impossibility, not a skipped measurement; we time the exact
    // dimension-check rejection. Cyclic-3 above is the valid cyclic case.
    report(
        "fglm Cyclic-4 (N/A: positive-dimensional)",
        100,
        best_of(100, || {
            std::hint::black_box(fglm_to_lex(std::hint::black_box(&cyc4_gb)).ok());
        }),
    );

    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let c = sym(&arena, "c");
    let d = sym(&arena, "d");
    let m = SymMatrix::new(
        4,
        4,
        vec![
            a,
            int(&arena, 1),
            int(&arena, 0),
            int(&arena, 2),
            int(&arena, 1),
            b,
            int(&arena, 3),
            int(&arena, 0),
            int(&arena, 0),
            int(&arena, 2),
            c,
            int(&arena, 1),
            int(&arena, 3),
            int(&arena, 0),
            int(&arena, 1),
            d,
        ],
    );
    let rhs: Vec<ExprId> = (0..4)
        .map(|i| {
            let mut terms = Vec::new();
            for j in 0..4 {
                terms.push(m.get(i, j));
            }
            add(&arena, &terms)
        })
        .collect();
    let var = sym(&arena, "lambda");
    report(
        "sym_matrix 4x4 det",
        20,
        best_of(20, || {
            std::hint::black_box(symbolic::det(&arena, std::hint::black_box(&m)));
        }),
    );
    report(
        "sym_matrix 4x4 solve",
        10,
        best_of(10, || {
            std::hint::black_box(symbolic::solve(
                &arena,
                std::hint::black_box(&m),
                std::hint::black_box(&rhs),
            ));
        }),
    );
    report(
        "sym_matrix 4x4 charpoly",
        10,
        best_of(10, || {
            std::hint::black_box(symbolic::charpoly(&arena, std::hint::black_box(&m), var));
        }),
    );

    let mut hnf_vals = Vec::with_capacity(64);
    for i in 0..8usize {
        for j in 0..8usize {
            let v = if i == j {
                10_000 + (i as i64) * 37
            } else {
                ((i as i64 * 17 + j as i64 * 31 + 5) % 97) - 48
            };
            hnf_vals.push(v);
        }
    }
    let hmat = IntMatrix::from_i64(8, 8, &hnf_vals);
    report(
        "int_forms 8x8 hnf",
        20,
        best_of(20, || {
            std::hint::black_box(hnf(std::hint::black_box(&hmat)));
        }),
    );

    let mut snf_vals = Vec::with_capacity(36);
    for i in 0..6usize {
        for j in 0..6usize {
            let v = ((i as i64 * 53 + j as i64 * 29 + 11) % 211) - 105;
            snf_vals.push(v);
        }
    }
    let smat = IntMatrix::from_i64(6, 6, &snf_vals);
    report(
        "int_forms 6x6 snf",
        5,
        best_of(5, || {
            std::hint::black_box(snf(std::hint::black_box(&smat)));
        }),
    );

    let mut lll_vals = Vec::with_capacity(100);
    for i in 0..10usize {
        for j in 0..10usize {
            let v = if j > i {
                0
            } else if i == j {
                1_000_000 + (i as i64) * 1237
            } else {
                ((i as i64 * 37 + j as i64 * 11) % 17) - 8
            };
            lll_vals.push(v);
        }
    }
    let lmat = IntMatrix::from_i64(10, 10, &lll_vals);
    let lll_res = lll(&lmat).expect("independent");
    report(
        "int_forms 10x10 lll",
        5,
        best_of(5, || {
            std::hint::black_box(lll(std::hint::black_box(&lmat)).ok());
        }),
    );
    println!(
        "  lll reduced 10x10: det(U) abs = {:?}",
        zym_linalg::int_forms::abs_det(&lll_res.transform)
            .map(|v| v.to_string())
            .unwrap_or_else(|| "n/a".to_string())
    );
}
