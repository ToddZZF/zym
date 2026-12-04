//! Canonical special-function constructors and exact value reduction.
//!
//! `ExtKind::Special`/`ConstId` records already exist in `zym-core`; this
//! module only builds them and reduces the values that are elementary
//! (Gamma at integers/half-integers, zeta at even integers, digamma and
//! polygamma at integers/halves/quarters/thirds, Dirichlet beta at odd
//! integers).

use zym_core::{Arena, Coeff8, ConstId, ExprId, ExtKind, ExtNode, Op, RegionKind, SpecialId};

use crate::util;

fn k() -> RegionKind {
    RegionKind::Base
}

pub(crate) fn pi(arena: &Arena) -> ExprId {
    arena.pi()
}

pub(crate) fn ln2(arena: &Arena) -> ExprId {
    arena.fun(k(), zym_core::FunKind::Log, &[arena.int(k(), 2)])
}

pub(crate) fn catalan(arena: &Arena) -> ExprId {
    arena.const_in_region(k(), ConstId::Catalan)
}

pub(crate) fn euler_gamma(arena: &Arena) -> ExprId {
    arena.const_in_region(k(), ConstId::EulerGamma)
}

pub(crate) fn rat(arena: &Arena, n: i128, d: i128) -> ExprId {
    util::build_rat(arena, k(), n, d)
}

pub(crate) fn add(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.add(k(), xs)
}

pub(crate) fn mul(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.mul(k(), xs)
}

pub(crate) fn div(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    util::div(arena, k(), a, b)
}

pub(crate) fn neg(arena: &Arena, a: ExprId) -> ExprId {
    arena.neg(k(), a)
}

pub(crate) fn pow(arena: &Arena, a: ExprId, e: i64) -> ExprId {
    arena.pow(k(), a, arena.int(k(), e))
}

/// `a^(num/den)`.
pub(crate) fn pow_rat(arena: &Arena, a: ExprId, num: i64, den: i64) -> ExprId {
    arena.pow(k(), a, arena.rat(k(), num, den))
}

pub(crate) fn log_expr(arena: &Arena, a: ExprId) -> ExprId {
    arena.fun(k(), zym_core::FunKind::Log, &[a])
}

pub(crate) fn sub_expr(arena: &Arena, a: ExprId, b: ExprId) -> ExprId {
    arena.sub(k(), a, b)
}

pub(crate) fn pi_pow(arena: &Arena, n: i64) -> ExprId {
    pow(arena, pi(arena), n)
}

fn special(arena: &Arena, id: SpecialId, args: &[ExprId]) -> ExprId {
    arena.intern_ext(k(), ExtNode::new(ExtKind::Special, id as u16, 0, 0), args)
}

pub(crate) fn zeta_node(arena: &Arena, s: ExprId) -> ExprId {
    special(arena, SpecialId::Zeta, &[s])
}

pub(crate) fn gamma_node(arena: &Arena, x: ExprId) -> ExprId {
    special(arena, SpecialId::Gamma, &[x])
}

pub(crate) fn polygamma_node(arena: &Arena, m: ExprId, x: ExprId) -> ExprId {
    special(arena, SpecialId::PolyGamma, &[m, x])
}

#[allow(dead_code)]
pub(crate) fn digamma_node(arena: &Arena, x: ExprId) -> ExprId {
    special(arena, SpecialId::Digamma, &[x])
}

fn factorial(n: u32) -> Option<i128> {
    let mut out: i128 = 1;
    for i in 2..=n {
        out = out.checked_mul(i as i128)?;
    }
    Some(out)
}

fn double_factorial_odd(n: u32) -> Option<i128> {
    let mut out: i128 = 1;
    let mut i = 1u32;
    while i <= n {
        out = out.checked_mul(i as i128)?;
        i += 2;
    }
    Some(out)
}

fn harmonic(arena: &Arena, n: u32, p: u32) -> ExprId {
    let mut terms = Vec::new();
    for i in 1..=n {
        let denom = pow(arena, rat(arena, i as i128, 1), p as i64);
        terms.push(div(arena, rat(arena, 1, 1), denom));
    }
    add(arena, &terms)
}

/// `zeta(2n)` via the Bernoulli formula.
fn zeta_even(arena: &Arena, n: u32) -> Option<ExprId> {
    // B_{2n} as an exact rational.
    let (bn, bd): (i128, i128) = match n {
        1 => (1, 6),
        2 => (-1, 30),
        3 => (1, 42),
        4 => (-1, 30),
        5 => (5, 66),
        6 => (-691, 2730),
        7 => (7, 6),
        8 => (-3617, 510),
        9 => (43867, 798),
        10 => (-174611, 330),
        _ => return None,
    };
    // zeta(2n) = (-1)^(n+1) B_{2n} (2 pi)^(2n) / (2 (2n)!)
    let sign = if n % 2 == 1 { 1 } else { -1 };
    let coeff_num = sign * bn;
    let coeff_den = bd * 2 * factorial(2 * n)?;
    let two_pi_pow = mul(
        arena,
        &[
            pow(arena, rat(arena, 2, 1), 2 * n as i64),
            pi_pow(arena, 2 * n as i64),
        ],
    );
    let coeff = rat(arena, coeff_num, coeff_den);
    Some(mul(arena, &[coeff, two_pi_pow]))
}

/// `zeta(k)` for positive integer `k`: even values reduce exactly, odd values
/// stay as the canonical special node.
pub(crate) fn zeta(arena: &Arena, s: u32) -> ExprId {
    if s == 0 {
        return rat(arena, -1, 2);
    }
    if s % 2 == 0 {
        if let Some(v) = zeta_even(arena, s / 2) {
            return v;
        }
    }
    zeta_node(arena, arena.int(k(), s as i64))
}

/// Dirichlet eta at a positive integer.
pub(crate) fn eta(arena: &Arena, k: u32) -> Option<ExprId> {
    if k == 1 {
        return Some(ln2(arena));
    }
    // (1 - 2^(1-k)) zeta(k)
    let (n, d) = match k {
        2 => (1, 2),
        _ => {
            let denom = 1i128 << (k - 1);
            (denom - 1, denom)
        }
    };
    Some(mul(arena, &[rat(arena, n, d), zeta(arena, k)]))
}

/// Dirichlet beta at a positive integer.
pub(crate) fn beta(arena: &Arena, s: u32) -> Option<ExprId> {
    if s == 2 {
        return Some(catalan(arena));
    }
    if s % 2 == 0 {
        return None;
    }
    let n = (s - 1) / 2;
    let euler: i128 = match n {
        0 => 1,
        1 => -1,
        2 => 5,
        3 => -61,
        4 => 1385,
        5 => -50521,
        _ => return None,
    };
    // beta(2n+1) = (-1)^n E_{2n} pi^(2n+1) / (2^(2n+2) (2n)!)
    let sign = if n % 2 == 0 { 1 } else { -1 };
    let num = sign * euler;
    let den = (1i128 << (2 * n + 2)) * factorial(2 * n)?;
    Some(mul(arena, &[rat(arena, num, den), pi_pow(arena, s as i64)]))
}

/// `Gamma(q)` at positive integers and half-integers.
pub(crate) fn gamma(arena: &Arena, q: ExprId) -> ExprId {
    if let Some((n, d)) = util::rational(arena, q) {
        if d == 1 && n >= 1 && n <= 30 {
            if let Some(f) = factorial((n - 1) as u32) {
                return arena.intern_int(k(), Coeff8::from_i128(f, &arena.base_big));
            }
        }
        if d == 2 && n >= 1 && n % 2 == 1 {
            let kk = ((n - 1) / 2) as u32;
            let df = if kk == 0 {
                Some(1)
            } else {
                double_factorial_odd(2 * kk - 1)
            };
            if let (Some(df), Some(pow2)) = (df, 1i128.checked_shl(kk)) {
                let coeff = rat(arena, df, pow2);
                let sp = arena.fun(k(), zym_core::FunKind::Sqrt, &[pi(arena)]);
                return mul(arena, &[coeff, sp]);
            }
        }
    }
    gamma_node(arena, q)
}

/// `psi(x)` / `psi^(m)(x)` exact reductions at integers, halves, quarters and
/// thirds. Unsupported arguments return the canonical node.
pub(crate) fn polygamma(arena: &Arena, m: u32, x: ExprId) -> ExprId {
    let Some((num, den)) = util::rational(arena, x) else {
        return polygamma_node(arena, arena.int(k(), m as i64), x);
    };
    if den == 1 && num >= 1 && num <= 32 {
        let n = num as u32;
        if m == 0 {
            let hm1 = harmonic(arena, n - 1, 1);
            return add(arena, &[neg(arena, euler_gamma(arena)), hm1]);
        }
        let sign = if m % 2 == 1 { 1 } else { -1 };
        let fact = factorial(m).unwrap_or(1);
        let z = zeta(arena, m + 1);
        let hm = harmonic(arena, n - 1, m + 1);
        let body = add(arena, &[z, neg(arena, hm)]);
        return mul(arena, &[rat(arena, sign * fact, 1), body]);
    }
    // half-integers: n + 1/2 = (2n+1)/2
    if den == 2 && num >= 1 && num % 2 == 1 {
        let n = ((num - 1) / 2) as u32;
        let two_ln2 = mul(arena, &[rat(arena, 2, 1), ln2(arena)]);
        if m == 0 {
            let mut odd_sum = Vec::new();
            for i in 1..=n {
                odd_sum.push(div(
                    arena,
                    rat(arena, 2, 1),
                    rat(arena, (2 * i - 1) as i128, 1),
                ));
            }
            let mut terms = vec![neg(arena, euler_gamma(arena)), neg(arena, two_ln2)];
            terms.extend(odd_sum);
            return add(arena, &terms);
        }
        let sign = if m % 2 == 1 { 1 } else { -1 };
        let fact = factorial(m).unwrap_or(1);
        let two_pow = (1i128 << (m + 1)) - 1;
        return mul(
            arena,
            &[rat(arena, sign * fact * two_pow, 1), zeta(arena, m + 1)],
        );
    }
    // quarter values
    if den == 4 && (num == 1 || num == 3) {
        let quarter = if num == 1 { 1 } else { 3 };
        if m == 0 {
            let half_pi = mul(arena, &[rat(arena, 1, 2), pi(arena)]);
            let three_ln2 = mul(arena, &[rat(arena, 3, 1), ln2(arena)]);
            return if quarter == 1 {
                add(
                    arena,
                    &[
                        neg(arena, euler_gamma(arena)),
                        neg(arena, half_pi),
                        neg(arena, three_ln2),
                    ],
                )
            } else {
                add(
                    arena,
                    &[
                        neg(arena, euler_gamma(arena)),
                        half_pi,
                        neg(arena, three_ln2),
                    ],
                )
            };
        }
        if m == 1 {
            let pi2 = pi_pow(arena, 2);
            let eight_g = mul(arena, &[rat(arena, 8, 1), catalan(arena)]);
            return if quarter == 1 {
                add(arena, &[pi2, eight_g])
            } else {
                add(arena, &[pi2, neg(arena, eight_g)])
            };
        }
    }
    // third values
    if den == 3 && (num == 1 || num == 2) {
        let third = if num == 1 { 1 } else { 2 };
        if m == 0 {
            let sqrt3 = arena.fun(k(), zym_core::FunKind::Sqrt, &[arena.int(k(), 3)]);
            let term = div(arena, mul(arena, &[rat(arena, 1, 2), pi(arena)]), sqrt3);
            let three_half_ln3 = mul(
                arena,
                &[
                    rat(arena, 3, 2),
                    arena.fun(k(), zym_core::FunKind::Log, &[arena.int(k(), 3)]),
                ],
            );
            return if third == 1 {
                add(
                    arena,
                    &[
                        neg(arena, euler_gamma(arena)),
                        neg(arena, term),
                        neg(arena, three_half_ln3),
                    ],
                )
            } else {
                add(
                    arena,
                    &[
                        neg(arena, euler_gamma(arena)),
                        term,
                        neg(arena, three_half_ln3),
                    ],
                )
            };
        }
    }
    polygamma_node(arena, arena.int(k(), m as i64), x)
}

/// Recursively reduces every supported special node in `expr`.
pub(crate) fn reduce(arena: &Arena, expr: ExprId) -> ExprId {
    let mut memo: hashbrown::HashMap<ExprId, ExprId> = hashbrown::HashMap::new();
    let mut stack = vec![(expr, 0usize)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            let c = children[next];
            stack.last_mut().expect("non-empty").1 += 1;
            if c != id && !memo.contains_key(&c) {
                stack.push((c, 0));
            }
            continue;
        }
        stack.pop();
        let mut kids: Vec<ExprId> = Vec::with_capacity(children.len());
        let mut changed = false;
        for &c in children {
            let nc = memo.get(&c).copied().unwrap_or(c);
            changed |= nc != c;
            kids.push(nc);
        }
        let node = if changed {
            zym_rules::rebuild_node(arena, k(), id, &kids)
        } else {
            id
        };
        // Gamma(p) Gamma(1-p) = pi / sin(pi p).
        if arena.op(node) == Op::Mul {
            let mut gamma_args: Vec<(usize, (i128, i128))> = Vec::new();
            for (i, &c) in kids.iter().enumerate() {
                if let Some(ext) = arena.ext_of(c) {
                    if ext.kind == ExtKind::Special
                        && SpecialId::from_u16(ext.sub) == Some(SpecialId::Gamma)
                    {
                        let ch = arena.children_of(c);
                        if ch.len() == 1 {
                            if let Some(r) = util::rational(arena, ch[0]) {
                                gamma_args.push((i, r));
                            }
                        }
                    }
                }
            }
            if gamma_args.len() == 2 {
                let (i0, (p0n, p0d)) = gamma_args[0];
                let (i1, (p1n, p1d)) = gamma_args[1];
                if p0n * p1d + p1n * p0d == p0d * p1d && p0n > 0 && p0n < p0d {
                    let p = rat(arena, p0n, p0d);
                    let ppi = mul(arena, &[pi(arena), p]);
                    let s = arena.fun(k(), zym_core::FunKind::Sin, &[ppi]);
                    let reflection = div(arena, pi(arena), s);
                    let mut rest: Vec<ExprId> = Vec::new();
                    for (i, &c) in kids.iter().enumerate() {
                        if i != i0 && i != i1 {
                            rest.push(c);
                        }
                    }
                    rest.push(reflection);
                    memo.insert(id, arena.mul(k(), &rest));
                    continue;
                }
            }
        }
        let out = if let Some(ext) = arena.ext_of(node) {
            if ext.kind == ExtKind::Special {
                match SpecialId::from_u16(ext.sub) {
                    Some(SpecialId::Gamma) if kids.len() == 1 => gamma(arena, kids[0]),
                    Some(SpecialId::Zeta) if kids.len() == 1 => {
                        if let Some((n, d)) = util::rational(arena, kids[0]) {
                            if d == 1 && n > 0 {
                                zeta(arena, n as u32)
                            } else {
                                node
                            }
                        } else {
                            node
                        }
                    }
                    Some(SpecialId::Digamma) if kids.len() == 1 => polygamma(arena, 0, kids[0]),
                    Some(SpecialId::PolyGamma) if kids.len() == 2 => {
                        if let Some((m, d)) = util::rational(arena, kids[0]) {
                            if d == 1 && m >= 0 && m <= 32 {
                                polygamma(arena, m as u32, kids[1])
                            } else {
                                node
                            }
                        } else {
                            node
                        }
                    }
                    _ => node,
                }
            } else {
                node
            }
        } else {
            node
        };
        memo.insert(id, out);
    }
    memo.get(&expr).copied().unwrap_or(expr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zym_core::{Arena, FunKind, RegionKind};

    fn value(arena: &Arena, e: ExprId) -> f64 {
        let out = zym_core::evalf_mp(arena, RegionKind::Base, e, 160, false);
        if let Some(v) = arena.bigfloat_of(out) {
            return v.to_f64();
        }
        if let Some(c) = arena.coeff_of(out) {
            if let Some(v) = c.as_small_int() {
                return v as f64;
            }
            if let Some((n, d)) = c.as_small_rat() {
                return n as f64 / d as f64;
            }
        }
        f64::NAN
    }

    fn close(name: &str, got: f64, want: f64) {
        assert!((got - want).abs() < 1e-12, "{name}: {got} vs {want}");
    }

    #[test]
    fn exact_special_reductions() {
        let arena = Arena::new(4);
        close(
            "zeta2",
            value(&arena, zeta(&arena, 2)),
            std::f64::consts::PI.powi(2) / 6.0,
        );
        close(
            "zeta4",
            value(&arena, zeta(&arena, 4)),
            std::f64::consts::PI.powi(4) / 90.0,
        );
        close(
            "zeta6",
            value(&arena, zeta(&arena, 6)),
            std::f64::consts::PI.powi(6) / 945.0,
        );
        close(
            "gamma(7/2)",
            value(&arena, gamma(&arena, rat(&arena, 7, 2))),
            15.0 * std::f64::consts::PI.sqrt() / 8.0,
        );
        close(
            "digamma(1)",
            value(&arena, polygamma(&arena, 0, rat(&arena, 1, 1))),
            -0.5772156649015329,
        );
        close(
            "digamma(1/2)",
            value(&arena, polygamma(&arena, 0, rat(&arena, 1, 2))),
            -0.5772156649015329 - 2.0 * 2f64.ln(),
        );
        close(
            "psi1(1/4)",
            value(&arena, polygamma(&arena, 1, rat(&arena, 1, 4))),
            std::f64::consts::PI.powi(2) + 8.0 * 0.91596559417721901505,
        );
        close(
            "beta(3)",
            value(&arena, beta(&arena, 3).unwrap()),
            std::f64::consts::PI.powi(3) / 32.0,
        );
        close(
            "beta(5)",
            value(&arena, beta(&arena, 5).unwrap()),
            5.0 * std::f64::consts::PI.powi(5) / 1536.0,
        );
        // Gamma reflection: Gamma(1/3) Gamma(2/3) = pi/sin(pi/3) = 2 pi/sqrt(3).
        let g13 = gamma_node(&arena, rat(&arena, 1, 3));
        let g23 = gamma_node(&arena, rat(&arena, 2, 3));
        let reflected = reduce(&arena, mul(&arena, &[g13, g23]));
        close(
            "gamma reflection",
            value(&arena, reflected),
            2.0 * std::f64::consts::PI / 3f64.sqrt(),
        );
        // Sanity: the reducer leaves odd zeta canonical but evaluates it.
        let z3 = reduce(&arena, zeta(&arena, 3));
        close("zeta3", value(&arena, z3), 1.2020569031595942854);
        let _ = arena.fun(RegionKind::Base, FunKind::Log, &[ExprId::ONE]);
    }
}
