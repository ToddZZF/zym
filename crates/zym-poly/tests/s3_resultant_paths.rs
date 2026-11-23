//! S3 acceptance: the Lazard–Ducos univariate resultant, the modular bivariate
//! resultant and the discriminant, all checked against an independent
//! fraction-free (Bareiss) Sylvester determinant implemented here on top of
//! `malachite-nz`. The reference shares no code with the library under test.

use malachite_nz::integer::Integer;
use zym_core::{Arena, BigArena, Coeff8};
use zym_poly::mpoly::MPoly;
use zym_poly::{discriminant, resultant, resultant_univariate, MPolyCtx, Ordering};

// ----------------------------------------------------------------------
// Independent reference: Bareiss determinant of the Sylvester matrix
// ----------------------------------------------------------------------

fn zero() -> Integer {
    Integer::from(0u32)
}

fn one() -> Integer {
    Integer::from(1u32)
}

fn trim(mut v: Vec<Integer>) -> Vec<Integer> {
    while v.last() == Some(&zero()) {
        v.pop();
    }
    v
}

fn pow_int(base: &Integer, mut e: u32) -> Integer {
    let mut acc = one();
    let mut b = base.clone();
    while e > 0 {
        if e & 1 == 1 {
            acc = acc * &b;
        }
        e >>= 1;
        if e > 0 {
            b = &b * &b;
        }
    }
    acc
}

fn sylvester_det(f: &[Integer], g: &[Integer]) -> Integer {
    let f = trim(f.to_vec());
    let g = trim(g.to_vec());
    if f.is_empty() || g.is_empty() {
        return zero();
    }
    let m = f.len() - 1;
    let n = g.len() - 1;
    if n == 0 {
        return pow_int(&g[0], m as u32);
    }
    if m == 0 {
        return pow_int(&f[0], n as u32);
    }
    let size = m + n;
    let mut mat = vec![vec![zero(); size]; size];
    for i in 0..n {
        for k in 0..=m {
            mat[i][i + k] = f[m - k].clone();
        }
    }
    for j in 0..m {
        for k in 0..=n {
            mat[n + j][j + k] = g[n - k].clone();
        }
    }
    let mut sign = 1i8;
    let mut prev = one();
    for k in 0..size - 1 {
        if mat[k][k] == zero() {
            let mut swap = None;
            for (i, row) in mat.iter().enumerate().skip(k + 1) {
                if row[k] != zero() {
                    swap = Some(i);
                    break;
                }
            }
            match swap {
                Some(i) => {
                    mat.swap(k, i);
                    sign = -sign;
                }
                None => return zero(),
            }
        }
        let pivot = mat[k][k].clone();
        for i in k + 1..size {
            let aik = mat[i][k].clone();
            for j in k + 1..size {
                let num = &mat[i][j] * &pivot - &aik * &mat[k][j];
                mat[i][j] = if k == 0 {
                    num
                } else {
                    let q = &num / &prev;
                    debug_assert_eq!(&q * &prev, num, "Bareiss division must be exact");
                    q
                };
            }
        }
        prev = pivot;
    }
    let det = mat[size - 1][size - 1].clone();
    if sign < 0 {
        -det
    } else {
        det
    }
}

/// `(-1)^(n(n-1)/2) res(f, f') / lc(f)` computed from the reference above.
fn discriminant_reference(f: &[Integer]) -> Integer {
    let f = trim(f.to_vec());
    let n = f.len().saturating_sub(1);
    if n == 0 {
        return zero();
    }
    let df: Vec<Integer> = f
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, c)| c * Integer::from(i as u32))
        .collect();
    let res = sylvester_det(&f, &df);
    let q = &res / &f[n];
    debug_assert_eq!(&q * &f[n], res, "lc must divide the discriminant result");
    if (n * (n - 1) / 2) % 2 == 1 {
        -q
    } else {
        q
    }
}

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

/// Dense univariate polynomial with the given ascending coefficients. A
/// trailing zero stays a zero *coefficient*: the library must see the reduced
/// formal degree.
fn dense_poly(arena: &Arena, coeffs: &[i128]) -> MPoly {
    let ctx = MPolyCtx::new(1, Ordering::Lex);
    let mut p = MPoly::with_capacity(ctx.clone(), coeffs.len());
    for (e, &c) in coeffs.iter().enumerate() {
        if c != 0 {
            p.push_term(&[e as u64], Coeff8::from_i128(c, &arena.base_big));
        }
    }
    p.normalize(arena);
    p
}

/// Bivariate `sum_{i,j} rows[i][j] x^i y^j`.
fn bivariate_poly(arena: &Arena, rows: &[&[i128]]) -> MPoly {
    let ctx = MPolyCtx::new(2, Ordering::Lex);
    let mut p = MPoly::with_capacity(ctx.clone(), 8);
    for (i, row) in rows.iter().enumerate() {
        for (j, &c) in row.iter().enumerate() {
            if c != 0 {
                let exp = ctx.pack(&[i as u64, j as u64]);
                p.push_term(&exp, Coeff8::from_i128(c, &arena.base_big));
            }
        }
    }
    p.normalize(arena);
    p
}

fn coeff_integer(c: Coeff8, big: &BigArena) -> Integer {
    let v = c.to_bigval(big);
    assert_eq!(v.den, one(), "integral coefficient");
    v.num
}

fn poly_scalar(p: &MPoly, big: &BigArena) -> Integer {
    if p.is_empty() {
        return zero();
    }
    coeff_integer(p.coeffs[0], big)
}

fn eval_row(row: &[i128], y: &Integer) -> Integer {
    let mut acc = zero();
    for &c in row.iter().rev() {
        acc = acc * y + Integer::from(c);
    }
    acc
}

fn eval_coeffs(coeffs: &[Integer], y: &Integer) -> Integer {
    let mut acc = zero();
    for c in coeffs.iter().rev() {
        acc = acc * y + c;
    }
    acc
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 11
    }

    fn coeff(&mut self, mag: i128) -> i128 {
        (self.next() as i128 % (2 * mag + 1)) - mag
    }
}

fn trim_i128(v: &mut Vec<i128>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

fn mul_dense(a: &[i128], b: &[i128]) -> Option<Vec<i128>> {
    if a.is_empty() || b.is_empty() {
        return Some(Vec::new());
    }
    let mut out = vec![0i128; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = out[i + j].checked_add(x.checked_mul(y)?)?;
        }
    }
    trim_i128(&mut out);
    Some(out)
}

// ----------------------------------------------------------------------
// Tests
// ----------------------------------------------------------------------

/// 500 rounds: public resultants and discriminants against the independent
/// Bareiss determinant at degrees 2..=10, with repeated roots, zero leading
/// coefficients and coefficients far past the inline range.
#[test]
fn fuzz_resultant_and_discriminant_against_bareiss() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let mut rng = Rng(0xc0ff_ee12_3456_789a);
    let mut zero_results = 0;
    let mut huge = 0;
    let mut repeated = 0;
    for round in 0..500 {
        let m = 2 + (rng.next() % 9) as usize; // 2..=10
        let n = 1 + (rng.next() % 9) as usize;
        let mut f: Vec<i128> = (0..m).map(|_| rng.coeff(4)).collect();
        let mut g: Vec<i128> = (0..n).map(|_| rng.coeff(4)).collect();
        f.push(1 + (rng.next() % 3) as i128);
        g.push(1 + (rng.next() % 3) as i128);
        match round % 5 {
            0 => {}
            1 => {
                // Repeated roots: f = h (x - r)^2 and g = f (x - s), so both the
                // resultant and the discriminant vanish.
                let r = (rng.next() % 7) as i128 - 3;
                let s = (rng.next() % 7) as i128 - 3;
                let mut h: Vec<i128> = (0..2).map(|_| rng.coeff(3)).collect();
                h.push(1);
                let sq = mul_dense(&mul_dense(&[-r, 1], &[-r, 1]).unwrap(), &h).unwrap();
                f = sq;
                g = mul_dense(&f, &vec![-s, 1]).unwrap();
                repeated += 1;
            }
            2 => {
                if f.len() > 1 {
                    f[0] = 0;
                }
            }
            3 => {
                // Coefficients past the 62-bit inline range.
                let shift = 10i128.pow(1 + (rng.next() % 22) as u32);
                let mut ok = true;
                for c in f.iter_mut() {
                    match c.checked_mul(shift) {
                        Some(v) => *c = v,
                        None => ok = false,
                    }
                }
                for c in g.iter_mut() {
                    match c.checked_mul(shift) {
                        Some(v) => *c = v,
                        None => ok = false,
                    }
                }
                if !ok {
                    continue;
                }
                huge += 1;
            }
            _ => {
                g = mul_dense(&g, &vec![-1, 1]).unwrap();
            }
        }
        trim_i128(&mut f);
        trim_i128(&mut g);
        if f.is_empty() || g.is_empty() {
            continue;
        }
        let fv: Vec<Integer> = f.iter().map(|&c| Integer::from(c)).collect();
        let gv: Vec<Integer> = g.iter().map(|&c| Integer::from(c)).collect();
        let a = dense_poly(&arena, &f);
        let b = dense_poly(&arena, &g);
        // 1. Univariate resultant through the public API.
        let want = sylvester_det(&fv, &gv);
        if want == zero() {
            zero_results += 1;
        }
        assert_eq!(
            coeff_integer(resultant_univariate(&a, &b, 0, &arena), big),
            want,
            "round {round}: f={f:?} g={g:?}"
        );
        // 2. Zero leading coefficients must not change the answer.
        let mut fz = f.clone();
        fz.push(0);
        let mut gz = g.clone();
        gz.push(0);
        gz.push(0);
        assert_eq!(
            coeff_integer(
                resultant_univariate(
                    &dense_poly(&arena, &fz),
                    &dense_poly(&arena, &gz),
                    0,
                    &arena
                ),
                big
            ),
            want,
            "round {round}: zero leading coefficient"
        );
        // 3. Discriminant.
        if f.len() >= 3 {
            let want_disc = discriminant_reference(&fv);
            let d = discriminant(&a, 0, &arena);
            assert_eq!(
                poly_scalar(&d, big),
                want_disc,
                "round {round}: discriminant f={f:?}"
            );
        }
    }
    assert!(zero_results > 0, "fuzz must cover vanishing resultants");
    assert!(huge > 0, "fuzz must cover coefficients past 62 bits");
    assert!(repeated > 0, "fuzz must cover repeated roots");
}

/// The public bivariate path (one modular image here) must agree with the
/// univariate resultant of the evaluations at every sample point, and with the
/// documented checksum of the benchmark pair.
#[test]
fn bivariate_resultant_matches_evaluation_reference() {
    let arena = Arena::new(4);
    let big = &arena.base_big;
    let f_rows: &[&[i128]] = &[
        &[-1, 3, 0, 0, 0, 1],
        &[0, 0, 0, 0, -2],
        &[1],
        &[0, 0, 1],
        &[],
        &[1],
    ];
    let g_rows: &[&[i128]] = &[&[-2, 0, 0, 0, 1], &[0, 1, 0, -1], &[], &[2], &[0, 1]];
    let f = bivariate_poly(&arena, f_rows);
    let g = bivariate_poly(&arena, g_rows);
    let r = resultant(&f, &g, 0, &arena);
    // Degree 25 in y with 26 non-zero terms, as recorded by cross_bench.
    let max_y = r.max_per_var()[1];
    assert_eq!(max_y, 25, "resultant degree in y");
    assert_eq!(r.len(), 26, "resultant term count");
    // Dense coefficients of R(y) in y.
    let mut dense = vec![zero(); (max_y + 1) as usize];
    let mut vars = vec![0u64; 2];
    for i in 0..r.len() {
        r.ctx.unpack(r.exps_of(i), &mut vars);
        dense[vars[1] as usize] = coeff_integer(r.coeffs[i], big);
    }
    // Evaluation reference: R(y0) = res_x(f(x, y0), g(x, y0)) via Bareiss.
    for y in [-5i128, -2, 0, 1, 3, 5, 17, 100] {
        let yv = Integer::from(y);
        let fe: Vec<Integer> = f_rows.iter().map(|row| eval_row(row, &yv)).collect();
        let ge: Vec<Integer> = g_rows.iter().map(|row| eval_row(row, &yv)).collect();
        let want = sylvester_det(&fe, &ge);
        assert_eq!(eval_coeffs(&dense, &yv), want, "evaluation at y={y}");
    }
    // The documented R(5) from the benchmark checksum.
    assert_eq!(
        eval_coeffs(&dense, &Integer::from(5)),
        Integer::from(682_989_035_855_219_656i128)
    );
}
