//! Adaptive arbitrary-precision evaluation.
//!
//! `evalf_mp` evaluates every maximal constant subtree to a `BigComplex` at a
//! working precision with guard bits, rewrites constant subexpressions back
//! into the arena, and preserves symbolic structure. Cancellation on `Add` is
//! measured in bits; when too much precision was lost the whole pass is
//! repeated with a doubled working precision.

use std::collections::HashMap;

use malachite_nz::natural::Natural;

use super::complex::BigComplex;
use super::float::{BigFloat, BigFloatVal};
use super::transcendental as tr;
use crate::arena::{Arena, RegionKind};
use crate::node::{ConstId, ExprId, ExtKind, FunKind, Op, SpecialId};

#[derive(Clone, Debug)]
struct ConstVal {
    z: BigComplex,
    /// Estimated number of significant bits lost by this computation.
    loss: u32,
}

impl ConstVal {
    fn exact(z: BigComplex) -> Self {
        Self { z, loss: 0 }
    }
}

#[derive(Clone)]
struct Eval {
    node: ExprId,
    val: Option<ConstVal>,
}

#[derive(Clone, Copy)]
enum Task {
    Visit(ExprId),
    Finish(ExprId),
}

/// Evaluates `root` to `prec_bits` binary digits and rewrites the maximal
/// constant subexpressions in `region`.
pub fn evalf_mp(
    arena: &Arena,
    region: RegionKind,
    root: ExprId,
    prec_bits: u32,
    chop: bool,
) -> ExprId {
    evalf_mp_with_root_eval(
        arena,
        region,
        root,
        prec_bits,
        chop,
        &mut |_, _, _, _, _| None,
    )
}

/// [`evalf_mp`] with a hook for evaluating `ExtKind::RootOf` nodes.
///
/// `zym-core` deliberately knows nothing about polynomial root finding, so the
/// closure is supplied by `zym-poly` / `zym-rules` where both the arena and
/// the high-precision root finder are available. The closure receives
/// `(poly, var, index, work_prec)` and returns `None` when the polynomial
/// still has free parameters, in which case the `RootOf` node is preserved
/// symbolically.
pub fn evalf_mp_with_root_eval<F>(
    arena: &Arena,
    region: RegionKind,
    root: ExprId,
    prec_bits: u32,
    chop: bool,
    root_eval: &mut F,
) -> ExprId
where
    F: FnMut(&Arena, ExprId, ExprId, usize, u32) -> Option<BigComplex>,
{
    let prec = prec_bits.max(53);
    let mut work = prec.saturating_add(32);
    let cap = prec.saturating_mul(8).saturating_add(256).max(work);
    loop {
        let (out, max_loss) = eval_pass(arena, region, root, prec, work, chop, root_eval);
        let too_much = max_loss > work.saturating_sub(prec.saturating_add(8));
        if too_much && work < cap {
            let next = work.saturating_mul(2).min(cap);
            if next > work {
                work = next;
                continue;
            }
        }
        return out;
    }
}

#[inline]
fn component_msb(v: &BigFloat) -> Option<i64> {
    match &v.val {
        BigFloatVal::Finite { .. } => v.msb_exp(),
        _ => None,
    }
}

fn emit_complex(
    arena: &Arena,
    region: RegionKind,
    z: &BigComplex,
    prec: u32,
    chop: bool,
) -> ExprId {
    if z.re.is_nan() || z.im.is_nan() {
        return arena.const_in_region(region, ConstId::NaN);
    }
    if !z.is_finite() {
        if z.im.is_zero() {
            if z.re.is_negative() {
                return arena.const_in_region(region, ConstId::NegInfinity);
            }
            if z.re.is_positive() {
                return arena.const_in_region(region, ConstId::Infinity);
            }
        }
        return arena.const_in_region(region, ConstId::NaN);
    }
    let tiny = BigFloat::from_natural(Natural::from(1u32), false, 8 - prec as i64, prec);
    let real = z.im.is_zero() || (chop && z.im.abs().cmp(&tiny) == std::cmp::Ordering::Less);
    if real {
        let re = z.re.round(prec);
        if re.is_zero() {
            return arena.intern_int(region, crate::coeff::Coeff8::ZERO);
        }
        return arena.bigfloat(region, re);
    }
    let re = arena.bigfloat(region, z.re.round(prec));
    let im = arena.bigfloat(region, z.im.round(prec));
    arena.complex_from_parts(region, re, im)
}

fn const_leaf(cid: ConstId, work: u32) -> Option<BigComplex> {
    Some(match cid {
        ConstId::Pi => BigComplex::from_real(tr::pi(work)),
        ConstId::E => BigComplex::from_real(tr::euler_e(work)),
        ConstId::I => BigComplex::i(work),
        ConstId::Infinity => BigComplex {
            re: BigFloat::infinity(work),
            im: BigFloat::zero(work),
        },
        ConstId::NegInfinity => BigComplex {
            re: BigFloat::neg_infinity(work),
            im: BigFloat::zero(work),
        },
        ConstId::NaN | ConstId::Zoo => BigComplex::nan(work),
        ConstId::GoldenRatio => {
            let five = BigFloat::from_i64(5, work);
            let s = five.sqrt(work);
            BigComplex::from_real(
                BigFloat::one(work)
                    .add(&s, work)
                    .div(&BigFloat::from_i64(2, work), work),
            )
        }
        ConstId::EulerGamma => BigComplex::from_real(tr::euler_gamma(work)),
        ConstId::Catalan => BigComplex::from_real(tr::catalan(work)),
    })
}

fn eval_fun(f: FunKind, z: &BigComplex, work: u32) -> Option<BigComplex> {
    Some(match f {
        FunKind::Sin => z.sin(work),
        FunKind::Cos => z.cos(work),
        FunKind::Tan => z.tan(work),
        FunKind::Cot => z.cot(work),
        FunKind::Sec => z.sec(work),
        FunKind::Csc => z.csc(work),
        FunKind::Exp => z.exp(work),
        FunKind::Log => z.ln(work),
        FunKind::Sqrt => z.sqrt(work),
        FunKind::Abs => BigComplex::from_real(z.abs(work)),
        FunKind::Sinh => z.sinh(work),
        FunKind::Cosh => z.cosh(work),
        FunKind::Tanh => z.tanh(work),
        FunKind::Asin => z.asin(work),
        FunKind::Atan => z.atan(work),
    })
}

fn add_const_vals(work: u32, vals: &[ConstVal]) -> ConstVal {
    let mut z = BigComplex::zero(work);
    for v in vals {
        z = z.add(&v.z, work);
    }
    let child_loss = vals.iter().map(|v| v.loss).max().unwrap_or(0);
    let mut lost = 0u32;
    if !z.is_zero() {
        // Cancellation of either component contributes.
        let re_max = vals.iter().filter_map(|v| component_msb(&v.z.re)).max();
        let im_max = vals.iter().filter_map(|v| component_msb(&v.z.im)).max();
        if let Some(m) = re_max {
            match component_msb(&z.re) {
                Some(r) => lost = lost.max(m.saturating_sub(r).max(0) as u32),
                None => lost = lost.max((m + 64).max(0) as u32),
            }
        }
        if let Some(m) = im_max {
            match component_msb(&z.im) {
                Some(r) => lost = lost.max(m.saturating_sub(r).max(0) as u32),
                None => lost = lost.max((m + 64).max(0) as u32),
            }
        }
    }
    ConstVal {
        z,
        loss: child_loss.saturating_add(lost),
    }
}

fn mul_const_vals(work: u32, vals: &[ConstVal]) -> ConstVal {
    let mut z = BigComplex::one(work);
    let mut loss = 0u32;
    for v in vals {
        z = z.mul(&v.z, work);
        loss = loss.max(v.loss);
    }
    ConstVal { z, loss }
}

fn eval_custom(name: &str, args: &[ConstVal], work: u32) -> Option<BigComplex> {
    match name {
        "re" if args.len() == 1 => Some(BigComplex::from_real(args[0].z.re.clone())),
        "im" if args.len() == 1 => Some(BigComplex::from_real(args[0].z.im.clone())),
        "conjugate" | "conj" if args.len() == 1 => Some(args[0].z.conj()),
        "arg" if args.len() == 1 => Some(BigComplex::from_real(args[0].z.arg(work))),
        "Max" if !args.is_empty() && args.iter().all(|v| v.z.im.is_zero()) => {
            let mut best = args[0].z.re.clone();
            for v in &args[1..] {
                if v.z.re.cmp(&best) == std::cmp::Ordering::Greater {
                    best = v.z.re.clone();
                }
            }
            Some(BigComplex::from_real(best))
        }
        _ => None,
    }
}

fn eval_pass<F>(
    arena: &Arena,
    region: RegionKind,
    root: ExprId,
    prec: u32,
    work: u32,
    chop: bool,
    root_eval: &mut F,
) -> (ExprId, u32)
where
    F: FnMut(&Arena, ExprId, ExprId, usize, u32) -> Option<BigComplex>,
{
    let mut memo: HashMap<ExprId, Eval> = HashMap::new();
    let mut stack: Vec<Task> = Vec::new();
    stack.push(Task::Visit(root));
    let mut max_loss = 0u32;

    while let Some(task) = stack.pop() {
        match task {
            Task::Visit(id) => {
                if memo.contains_key(&id) {
                    continue;
                }
                let n = arena.node(id);
                if n.arity == 0 {
                    let eval = eval_leaf(arena, region, id, n, prec, work, chop);
                    if let Some(v) = &eval.val {
                        max_loss = max_loss.max(v.loss);
                    }
                    memo.insert(id, eval);
                } else {
                    stack.push(Task::Finish(id));
                    for &c in arena.children_of(id).iter().rev() {
                        stack.push(Task::Visit(c));
                    }
                }
            }
            Task::Finish(id) => {
                if memo.contains_key(&id) {
                    continue;
                }
                let n = arena.node(id);
                // A `RootOf` node is not evaluated from its children: the
                // polynomial still contains its own variable. Delegate to the
                // supplied numerical root hook instead (no-op in `zym-core`).
                if n.op() == Op::Ext && arena.ext_of(id).map(|e| e.kind) == Some(ExtKind::RootOf) {
                    if let Some((poly, var, index)) = arena.root_of_parts(id) {
                        if let Some(z) = root_eval(arena, poly, var, index, work) {
                            let node = emit_complex(arena, region, &z, prec, chop);
                            memo.insert(
                                id,
                                Eval {
                                    node,
                                    val: Some(ConstVal::exact(z)),
                                },
                            );
                            continue;
                        }
                    }
                }
                let children = arena.children_of(id);
                let mut evals: Vec<Eval> = Vec::with_capacity(children.len());
                let mut all_const = true;
                for &c in children {
                    let e = memo
                        .get(&c)
                        .cloned()
                        .expect("child evaluated before parent");
                    if e.val.is_none() {
                        all_const = false;
                    }
                    evals.push(e);
                }
                let kids: Vec<ExprId> = evals.iter().map(|e| e.node).collect();
                if all_const {
                    let vals: Vec<ConstVal> = evals
                        .iter()
                        .map(|e| e.val.clone().expect("checked above"))
                        .collect();
                    if let Some(val) = eval_node(arena, id, n.op(), &vals, work) {
                        max_loss = max_loss.max(val.loss);
                        let node = emit_complex(arena, region, &val.z, prec, chop);
                        memo.insert(
                            id,
                            Eval {
                                node,
                                val: Some(val),
                            },
                        );
                        continue;
                    }
                }
                let node = rebuild(arena, region, id, n.op(), &kids);
                memo.insert(id, Eval { node, val: None });
            }
        }
    }

    let out = memo.get(&root).expect("root evaluated").node;
    (out, max_loss)
}

fn eval_leaf(
    arena: &Arena,
    region: RegionKind,
    id: ExprId,
    n: crate::node::Node8,
    prec: u32,
    work: u32,
    chop: bool,
) -> Eval {
    let value = match n.op() {
        Op::Zero => Some(BigComplex::zero(work)),
        Op::Int | Op::Rat => {
            let c = arena.coeff_of(id).expect("numeric leaf");
            Some(BigComplex::from_real(BigFloat::from_coeff8(
                c,
                arena.big_of_coeff(c),
                work,
            )))
        }
        Op::Ext => {
            let ext = arena.ext_of(id).expect("extension leaf");
            match ext.kind {
                ExtKind::Float => Some(BigComplex::from_real(BigFloat::from_f64(
                    f64::from_bits(ext.aux_u64()),
                    work,
                ))),
                ExtKind::BigFloat => arena
                    .bigfloat_of(id)
                    .map(|bf| BigComplex::from_real(bf.round(work))),
                ExtKind::Const => ConstId::from_u16(ext.sub).and_then(|cid| const_leaf(cid, work)),
                _ => None,
            }
        }
        _ => None,
    };
    match value {
        Some(z) => {
            let node = emit_complex(arena, region, &z, prec, chop);
            Eval {
                node,
                val: Some(ConstVal::exact(z)),
            }
        }
        None => Eval {
            node: id,
            val: None,
        },
    }
}

/// Evaluates real-argument special functions at arbitrary precision.
fn eval_special(sid: SpecialId, vals: &[ConstVal], work: u32) -> Option<BigComplex> {
    let real = |v: &ConstVal| -> Option<BigFloat> {
        if v.z.im.is_zero() && v.z.re.is_finite() {
            Some(v.z.re.clone())
        } else {
            None
        }
    };
    let out = match sid {
        SpecialId::Gamma => {
            if vals.len() != 1 {
                return None;
            }
            tr::gamma_positive(&real(&vals[0])?, work)?
        }
        SpecialId::Zeta => {
            if vals.len() != 1 {
                return None;
            }
            tr::zeta_real(&real(&vals[0])?, work)?
        }
        SpecialId::Digamma => {
            if vals.len() != 1 {
                return None;
            }
            tr::digamma_positive(&real(&vals[0])?, work)?
        }
        SpecialId::PolyGamma => {
            if vals.len() != 2 {
                return None;
            }
            let m = vals[0].z.re.to_i64()?;
            if !(0..=64).contains(&m) {
                return None;
            }
            tr::polygamma_positive(m as u32, &real(&vals[1])?, work)?
        }
        SpecialId::Beta => {
            if vals.len() != 2 {
                return None;
            }
            let a = real(&vals[0])?;
            let b = real(&vals[1])?;
            let ga = tr::gamma_positive(&a, work)?;
            let gb = tr::gamma_positive(&b, work)?;
            let sab = a.add(&b, work);
            let gab = tr::gamma_positive(&sab, work)?;
            ga.mul(&gb, work).div(&gab, work)
        }
        _ => return None,
    };
    Some(BigComplex::from_real(out))
}

fn eval_node(arena: &Arena, id: ExprId, op: Op, vals: &[ConstVal], work: u32) -> Option<ConstVal> {
    match op {
        Op::Add => Some(add_const_vals(work, vals)),
        Op::Mul => Some(mul_const_vals(work, vals)),
        Op::Pow => {
            if vals.len() != 2 {
                return None;
            }
            let base = &vals[0];
            let exp = &vals[1];
            let z = base.z.pow(&exp.z, work);
            let loss = base
                .loss
                .saturating_mul(exp.z.re.abs().to_i64().unwrap_or(4).unsigned_abs().min(64) as u32)
                .max(exp.loss);
            Some(ConstVal { z, loss })
        }
        Op::Fun => {
            if let Some(f) = arena.fun_kind(id) {
                if vals.len() != 1 {
                    return None;
                }
                let z = eval_fun(f, &vals[0].z, work)?;
                return Some(ConstVal {
                    z,
                    loss: vals[0].loss,
                });
            }
            let sym = arena.fun_custom_symbol(id)?;
            let name = arena.symbols.name(sym);
            let z = eval_custom(name, vals, work)?;
            Some(ConstVal {
                z,
                loss: vals.iter().map(|v| v.loss).max().unwrap_or(0),
            })
        }
        Op::Ext => {
            let ext = arena.ext_of(id)?;
            match ext.kind {
                ExtKind::Complex => {
                    if vals.len() != 2 {
                        return None;
                    }
                    let z = BigComplex::new(vals[0].z.re.clone(), vals[1].z.im.clone());
                    Some(ConstVal {
                        z,
                        loss: vals.iter().map(|v| v.loss).max().unwrap_or(0),
                    })
                }
                ExtKind::Parallel => {
                    // 1 / sum(1/z_k); a zero branch shorts the network.
                    if vals.iter().any(|v| v.z.is_zero()) {
                        return Some(ConstVal::exact(BigComplex::zero(work)));
                    }
                    let mut sum = BigComplex::zero(work);
                    for v in vals {
                        sum = sum.add(&v.z.recip(work), work);
                    }
                    Some(ConstVal {
                        z: sum.recip(work),
                        loss: vals.iter().map(|v| v.loss).max().unwrap_or(0),
                    })
                }
                ExtKind::Const => {
                    let cid = ConstId::from_u16(ext.sub)?;
                    const_leaf(cid, work).map(ConstVal::exact)
                }
                ExtKind::Special => {
                    let sid = SpecialId::from_u16(ext.sub)?;
                    let z = eval_special(sid, vals, work)?;
                    Some(ConstVal {
                        z,
                        loss: vals.iter().map(|v| v.loss).max().unwrap_or(0),
                    })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn rebuild(arena: &Arena, region: RegionKind, id: ExprId, op: Op, kids: &[ExprId]) -> ExprId {
    match op {
        Op::Add => arena.add(region, kids),
        Op::Mul => arena.mul(region, kids),
        Op::Pow => {
            if kids.len() == 2 {
                arena.pow(region, kids[0], kids[1])
            } else {
                id
            }
        }
        Op::Fun => {
            if let Some(f) = arena.fun_kind(id) {
                arena.fun(region, f, kids)
            } else if let Some(sym) = arena.fun_custom_symbol(id) {
                arena.intern_custom_fun(region, sym, kids)
            } else {
                id
            }
        }
        Op::Ext => {
            if let Some(ext) = arena.ext_of(id) {
                arena.intern_ext(region, ext, kids)
            } else {
                id
            }
        }
        Op::Sym | Op::Zero | Op::Int | Op::Rat => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::ScratchScope;
    use crate::coeff::{BigVal, Coeff8};
    use malachite_nz::integer::Integer;
    use std::str::FromStr;

    fn scratch_rat(arena: &Arena, num: i128, den: i128) -> ExprId {
        let c = Coeff8::from_rat_i128(num, den, arena.big_for(RegionKind::Scratch))
            .expect("valid rational");
        arena.intern_int(RegionKind::Scratch, c)
    }

    fn result_value(arena: &Arena, id: ExprId) -> BigFloat {
        if let Some(bf) = arena.bigfloat_of(id) {
            return bf.clone();
        }
        if let Some(v) = arena.float_value(id) {
            return BigFloat::from_f64(v, 136);
        }
        if let Some(c) = arena.const_id(id) {
            if c == ConstId::NaN {
                panic!("evalf produced NaN");
            }
        }
        panic!("expected a real numeric result, got {:?}", arena.op(id));
    }

    fn close_to(a: &BigFloat, text: &str, prec: u32) {
        let b = BigFloat::parse_decimal(text, prec).unwrap();
        let d = a.sub(&b, prec).abs();
        let tol = BigFloat::parse_decimal("1e-38", prec).unwrap();
        assert!(
            d.cmp(&tol) == std::cmp::Ordering::Less,
            "{} vs {}: {}",
            a.to_decimal_string(12),
            b.to_decimal_string(12),
            d.to_decimal_string(12)
        );
    }

    #[test]
    fn cancellation_add_is_recovered() {
        let arena = Arena::new(4);
        let one = arena.intern_int(RegionKind::Scratch, Coeff8::ONE);
        let tiny = scratch_rat(&arena, 1, 1_000_000_000_000_000_000_000_000_000_000);
        let sum = arena.add(RegionKind::Scratch, &[one, tiny]);
        let neg_one = scratch_rat(&arena, -1, 1);
        let expr = arena.add(RegionKind::Scratch, &[sum, neg_one]);
        let out = evalf_mp(&arena, RegionKind::Scratch, expr, 136, true);
        let v = result_value(&arena, out);
        close_to(&v, "1e-30", 136);
    }

    #[test]
    fn sqrt_cancellation_is_recovered() {
        let arena = Arena::new(4);
        let big = Integer::from_str("10000000000000000000000000000000000000001").unwrap();
        let big = Coeff8::demote(
            BigVal::from_integer(big),
            arena.big_for(RegionKind::Scratch),
        );
        let n = arena.intern_int(RegionKind::Scratch, big);
        let root = arena.fun(RegionKind::Scratch, FunKind::Sqrt, &[n]);
        let ten20 = Integer::from_str("100000000000000000000").unwrap();
        let ten20 = Coeff8::demote(
            BigVal::from_integer(ten20),
            arena.big_for(RegionKind::Scratch),
        );
        let t = arena.intern_int(RegionKind::Scratch, ten20);
        let expr = arena.sub(RegionKind::Scratch, root, t);
        let out = evalf_mp(&arena, RegionKind::Scratch, expr, 136, true);
        let v = result_value(&arena, out);
        close_to(&v, "5e-21", 136);
    }

    #[test]
    fn partial_evaluation_preserves_symbols() {
        let arena = Arena::new(4);
        let x = arena.intern_sym(RegionKind::Scratch, arena.symbol("x"));
        let pi = arena.const_in_region(RegionKind::Scratch, ConstId::Pi);
        let pix = arena.mul(RegionKind::Scratch, &[pi, x]);
        let third = scratch_rat(&arena, 1, 3);
        let expr = arena.add(RegionKind::Scratch, &[pix, third]);
        let out = evalf_mp(&arena, RegionKind::Scratch, expr, 136, true);
        assert!(!arena.is_bigfloat(out));
        let mut has_big = false;
        let mut has_x = false;
        let mut stack = vec![out];
        while let Some(id) = stack.pop() {
            if arena.is_bigfloat(id) {
                has_big = true;
            }
            if arena.op(id) == Op::Sym {
                has_x = true;
            }
            stack.extend_from_slice(arena.children_of(id));
        }
        assert!(has_big && has_x);
    }

    #[test]
    fn scratch_reset_leaves_no_bigfloats() {
        let arena = Arena::new(4);
        {
            let _scope = ScratchScope::enter(&arena);
            for _ in 0..200 {
                let one = arena.intern_int(RegionKind::Scratch, Coeff8::ONE);
                let third = scratch_rat(&arena, 1, 3);
                let expr = arena.add(RegionKind::Scratch, &[one, third]);
                let _ = evalf_mp(&arena, RegionKind::Scratch, expr, 136, true);
            }
        }
        assert_eq!(arena.scratch_bigfloat_count(), 0);
        assert_eq!(arena.scratch_node_count(), 0);
        assert_eq!(arena.base_bigfloat_count(), 0);
    }
    #[test]
    fn special_values_high_precision() {
        use crate::node::SpecialId;
        let arena = Arena::new(4);
        let k = RegionKind::Base;
        // zeta(3)
        let three = arena.int(k, 3);
        let z = arena.intern_ext(
            k,
            crate::node::ExtNode::new(ExtKind::Special, SpecialId::Zeta as u16, 0, 0),
            &[three],
        );
        let out = evalf_mp(&arena, k, z, 160, false);
        let s = arena
            .bigfloat_of(out)
            .map(|b| b.to_decimal_string(30))
            .unwrap_or_default();
        assert!(
            s.starts_with("1.20205690315959428539973816151"),
            "zeta3={s}"
        );
        // Catalan
        let c = arena.const_in_region(k, ConstId::Catalan);
        let out = evalf_mp(&arena, k, c, 160, false);
        let s = arena
            .bigfloat_of(out)
            .map(|b| b.to_decimal_string(30))
            .unwrap_or_default();
        assert!(s.starts_with("0.91596559417721901505460351493"), "G={s}");
        // gamma(1/2) = sqrt(pi)
        let half = arena.rat(k, 1, 2);
        let g = arena.intern_ext(
            k,
            crate::node::ExtNode::new(ExtKind::Special, SpecialId::Gamma as u16, 0, 0),
            &[half],
        );
        let out = evalf_mp(&arena, k, g, 160, false);
        let s = arena
            .bigfloat_of(out)
            .map(|b| b.to_decimal_string(30))
            .unwrap_or_default();
        assert!(
            s.starts_with("1.77245385090551602729816748334"),
            "gamma(1/2)={s}"
        );
    }
}
