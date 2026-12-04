//! Canonical node construction shared by both parsers.
//!
//! Every node is built through the `zym-core` canonical constructors in the
//! base region, so `parse(format(id))` re-interns exactly the same node (and
//! therefore the same `ExprId` and `NodeMeta::hash64`).

use zym_core::{Arena, Coeff8, ConstId, ExprId, ExtKind, ExtNode, FunKind, RegionKind, SymbolId};

pub(crate) type Fault = &'static str;

type B = RegionKind;

#[inline]
pub(crate) fn sym_expr(arena: &Arena, name: &str) -> ExprId {
    let sym: SymbolId = arena.symbol(name);
    arena.intern_sym(B::Base, sym)
}

#[inline]
pub(crate) fn const_expr(arena: &Arena, id: ConstId) -> ExprId {
    arena.const_in_region(B::Base, id)
}

#[inline]
pub(crate) fn int_expr(arena: &Arena, value: i64) -> ExprId {
    arena.int(B::Base, value)
}

#[inline]
pub(crate) fn coeff_expr(arena: &Arena, coeff: Coeff8) -> ExprId {
    arena.intern_int(B::Base, coeff)
}

#[inline]
pub(crate) fn fun_expr(arena: &Arena, f: FunKind, arg: ExprId) -> ExprId {
    arena.intern_fun(B::Base, f, &[arg])
}

#[inline]
pub(crate) fn custom_fun_expr(arena: &Arena, name: &str, args: &[ExprId]) -> ExprId {
    let sym = arena.symbol(name);
    arena.intern_custom_fun(B::Base, sym, args)
}

#[inline]
pub(crate) fn ext_expr(
    arena: &Arena,
    kind: ExtKind,
    sub: u16,
    aux_lo: u32,
    aux_hi: u32,
    children: &[ExprId],
) -> ExprId {
    arena.intern_ext(B::Base, ExtNode::new(kind, sub, aux_lo, aux_hi), children)
}

/// Canonical `RootOf(poly, var, index)` node in the base region.
#[inline]
pub(crate) fn root_of_expr(arena: &Arena, poly: ExprId, var: ExprId, index: usize) -> ExprId {
    arena.root_of(B::Base, poly, var, index)
}

/// Exact `f64` leaf. Finite, non-negative-zero values go through
/// [`Arena::float`] so `has_float` is set; every other bit pattern (NaN,
/// infinities, `-0.0`) is interned directly to preserve the exact payload.
pub(crate) fn float_expr(arena: &Arena, value: f64) -> ExprId {
    if value.is_finite() && !(value == 0.0 && value.is_sign_negative()) {
        arena.float(B::Base, value)
    } else {
        arena.intern_ext(
            B::Base,
            ExtNode::with_aux_u64(ExtKind::Float, 0, value.to_bits()),
            &[],
        )
    }
}

/// Exact arbitrary-precision leaf.
pub(crate) fn bigfloat_expr(arena: &Arena, value: zym_core::BigFloat) -> ExprId {
    arena.bigfloat(B::Base, value)
}

#[inline]
pub(crate) fn add_expr(arena: &Arena, lhs: ExprId, rhs: ExprId) -> ExprId {
    arena.add(B::Base, &[lhs, rhs])
}

#[inline]
pub(crate) fn mul_expr(arena: &Arena, lhs: ExprId, rhs: ExprId) -> ExprId {
    arena.mul(B::Base, &[lhs, rhs])
}

/// Circuit parallel `lhs || rhs` (canonical `k`-ary flattening).
#[inline]
pub(crate) fn parallel_expr(arena: &Arena, args: &[ExprId]) -> ExprId {
    arena.parallel(B::Base, args)
}

#[inline]
pub(crate) fn neg_expr(arena: &Arena, x: ExprId) -> ExprId {
    arena.neg(B::Base, x)
}

/// Exact division. An exact numeric divisor becomes a coefficient (so `x/2`
/// lands on the same canonical `Mul` as `(1/2)*x`); otherwise the divisor is
/// raised to `-1`.
pub(crate) fn div_expr(arena: &Arena, lhs: ExprId, rhs: ExprId) -> Result<ExprId, Fault> {
    if let Some(coeff) = arena.coeff_of(rhs) {
        if arena.coeff_is_zero(B::Base, coeff) {
            return Err("division by zero");
        }
        let reciprocal = Coeff8::ONE
            .div(coeff, arena.big_for(B::Base))
            .ok_or("division by zero")?;
        let recip_id = arena.intern_int(B::Base, reciprocal);
        return Ok(arena.mul(B::Base, &[lhs, recip_id]));
    }
    let minus_one = arena.int(B::Base, -1);
    let inverse = pow_expr(arena, rhs, minus_one)?;
    Ok(arena.mul(B::Base, &[lhs, inverse]))
}

/// Power with exact evaluation of numeric bases and integer exponents.
///
/// `zym-core`'s `pow` never folds `2^3`; the parser must (the grammar tests
/// require `-2^3 == -8` and `(-2)^2 == 4`). Symbolic powers are left to the
/// canonical constructor, and zero bases are guarded because the core
/// canonical form forbids them.
pub(crate) fn pow_expr(arena: &Arena, base: ExprId, exp: ExprId) -> Result<ExprId, Fault> {
    if let Some(base_coeff) = arena.coeff_of(base) {
        if arena.coeff_is_zero(B::Base, base_coeff) {
            // Delegate the policy to the canonical constructor: `0^0 = 1`,
            // `0^positive = 0`, `0^negative = nan`, and a symbolic exponent
            // stays an inert `0^x` (which the canonical form now accepts).
            // Folding symbolic `0^(8 - y/2)` to 0 would silently lose the
            // exponent and break `parse(to_infix(...))`.
            return Ok(arena.pow(B::Base, base, exp));
        }
        if let Some(exp_coeff) = arena.coeff_of(exp) {
            if arena.coeff_is_one(B::Base, base_coeff) {
                return Ok(ExprId::ONE);
            }
            if let Some(k) = arena.coeff_to_i64(B::Base, exp_coeff) {
                if let Some(value) = crate::num::exact_pow(arena, base_coeff, k) {
                    return Ok(arena.intern_int(B::Base, value));
                }
            }
        }
    }
    Ok(arena.pow(B::Base, base, exp))
}
