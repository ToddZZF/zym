//! Factorization-backed polynomial roots.
//!
//! `zym-factor` depends on `zym-poly` (not the other way around), so the
//! high-level entry point that factors the input lives here. Every irreducible
//! factor is solved independently:
//!
//! * degree 1 — exact rational root;
//! * degrees 2–4 — exact radical expressions (`Radical`);
//! * degree >= 5 — canonical `RootOf(poly, index)` extension nodes.
//!
//! `RootOf` indices follow a deterministic order: real roots ascending first,
//! then the non-real roots by `(re, im)`.

use zym_core::{Arena, ExprId, RegionKind, SymbolId};
use zym_poly::mpoly::MPoly;
pub use zym_poly::roots::PolyRoot;
use zym_poly::roots::{
    canonical_root_order, closed_form_roots, dense_coeffs_in, numerical_roots, root_of_node,
};

use crate::factor_z::factor_univariate_z;

fn base() -> RegionKind {
    RegionKind::Base
}

fn default_gens(arena: &Arena, nvars: usize) -> Vec<ExprId> {
    (0..nvars)
        .map(|i| {
            let name = format!("x{i}");
            arena.intern_sym(base(), arena.symbol(&name))
        })
        .collect()
}

/// Roots of `p` with multiplicities, using default generator expressions.
pub fn roots(p: &MPoly, var: usize, arena: &Arena) -> Vec<(PolyRoot, u32)> {
    let gens = default_gens(arena, p.ctx.nvars);
    roots_with_gens(p, var, &gens, arena)
}

/// Roots of `p` with multiplicities, expressed in the caller's generators.
pub fn roots_with_gens(
    p: &MPoly,
    var: usize,
    gens: &[ExprId],
    arena: &Arena,
) -> Vec<(PolyRoot, u32)> {
    let mut out: Vec<(PolyRoot, u32)> = Vec::new();
    let fac = factor_univariate_z(p, var, arena);
    let x_expr = gens
        .get(var)
        .copied()
        .unwrap_or_else(|| arena.intern_sym(base(), arena.symbol(&format!("x{var}"))));
    for (f, mult) in &fac.factors {
        let Some(dense) = dense_coeffs_in(f, var, arena) else {
            continue;
        };
        let Some(d) = dense.len().checked_sub(1) else {
            continue;
        };
        match d {
            0 => {}
            1 => {
                let big = &arena.base_big;
                if let Some(root) = dense[0].neg(big).div(dense[1], big) {
                    out.push((PolyRoot::Rational(root), *mult));
                }
            }
            2..=4 => {
                if let Some(exprs) = closed_form_roots(arena, &dense, x_expr) {
                    for e in exprs {
                        out.push((PolyRoot::Radical(e), *mult));
                    }
                } else if let Some(root_exprs) = root_of_roots(f, var, x_expr, arena) {
                    for e in root_exprs {
                        out.push((PolyRoot::RootOf(e), *mult));
                    }
                }
            }
            _ => {
                if let Some(root_exprs) = root_of_roots(f, var, x_expr, arena) {
                    for e in root_exprs {
                        out.push((PolyRoot::RootOf(e), *mult));
                    }
                }
            }
        }
    }
    out
}

fn root_of_roots(f: &MPoly, var: usize, x_expr: ExprId, arena: &Arena) -> Option<Vec<ExprId>> {
    let numeric = numerical_roots(f, var, arena);
    if numeric.is_empty() {
        return None;
    }
    let poly_expr = f.to_dag(arena, base(), &[x_expr]);
    let order = canonical_root_order(&numeric);
    let mut out = Vec::with_capacity(order.len());
    for (rank, _) in order.iter().enumerate() {
        out.push(root_of_node(arena, poly_expr, rank as u32));
    }
    Some(out)
}

/// Roots of an already-factored univariate polynomial.
pub fn roots_univariate_factored(
    factors: &[(MPoly, u32)],
    var: usize,
    gens: &[ExprId],
    arena: &Arena,
) -> Vec<(PolyRoot, u32)> {
    let ctx = factors
        .first()
        .map(|(f, _)| f.ctx.clone())
        .unwrap_or_else(|| zym_poly::ctx::MPolyCtx::new(1, zym_poly::Ordering::Lex));
    let mut out = Vec::new();
    let x_expr = gens
        .get(var)
        .copied()
        .unwrap_or_else(|| arena.intern_sym(base(), arena.symbol(&format!("x{var}"))));
    for (f, mult) in factors {
        let Some(dense) = dense_coeffs_in(f, var, arena) else {
            continue;
        };
        let Some(d) = dense.len().checked_sub(1) else {
            continue;
        };
        if d == 0 {
            continue;
        }
        if d == 1 {
            let big = &arena.base_big;
            if let Some(root) = dense[0].neg(big).div(dense[1], big) {
                out.push((PolyRoot::Rational(root), *mult));
            }
        } else if d <= 4 {
            if let Some(exprs) = closed_form_roots(arena, &dense, x_expr) {
                for e in exprs {
                    out.push((PolyRoot::Radical(e), *mult));
                }
            }
        } else if let Some(exprs) = root_of_roots(f, var, x_expr, arena) {
            for e in exprs {
                out.push((PolyRoot::RootOf(e), *mult));
            }
        }
    }
    let _ = ctx;
    out
}

/// Helper used by tests: the symbol of a univariate generator.
pub fn generator_symbol(arena: &Arena, name: &str) -> SymbolId {
    arena.symbol(name)
}
