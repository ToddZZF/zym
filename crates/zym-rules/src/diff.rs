//! Symbolic differentiation and substitution.
//!
//! Every traversal is an explicit post-order stack with a flat memo; the
//! expression DAG is never walked recursively.

use std::cell::RefCell;

use hashbrown::HashMap;
use zym_core::{Arena, ExprId, ExtKind, FunKind, Op, RegionKind, SymbolId};

use crate::engine::rebuild_node;

fn const_i(arena: &Arena, region: RegionKind, v: i64) -> ExprId {
    arena.int(region, v)
}

fn d_zero() -> ExprId {
    ExprId::ZERO
}

/// Name of the inert marker used when no derivative rule is available yet.
const DERIVATIVE_SYMBOL: &str = "Derivative";

/// Small integer value of a leaf coefficient, resolved from the leaf's own
/// region so scratch-lived exponents read the right big-value arena.
fn int_const(arena: &Arena, id: ExprId) -> Option<i64> {
    match arena.op(id) {
        Op::Zero | Op::Int => {
            let big = if id.is_scratch() {
                &arena.scratch_big
            } else {
                &arena.base_big
            };
            arena.coeff_of(id)?.to_i64(big)
        }
        _ => None,
    }
}

/// Dense derivative memo over both regions. Node ids are dense indices, so a
/// flat table beats hashing for the small-to-medium DAGs differentiation sees.
///
/// The table is thread-local and generation-stamped: growing it is O(arena),
/// but subsequent calls only touch the nodes they visit, so differentiating
/// inside a long-lived arena stays O(subgraph).
#[derive(Default)]
struct DiffMemo {
    /// `stamp << 32 | value`: one load both tags and returns the memoised id.
    entries: Vec<u64>,
    generation: u32,
    base_nodes: usize,
}

thread_local! {
    static DIFF_MEMO: RefCell<DiffMemo> = const { RefCell::new(DiffMemo {
        entries: Vec::new(),
        generation: 0,
        base_nodes: 0,
    }) };
}

impl DiffMemo {
    fn begin(&mut self, arena: &Arena) {
        self.base_nodes = arena.base_node_count();
        let total = self.base_nodes + arena.scratch_node_count();
        if self.entries.len() < total {
            self.entries.resize(total, 0);
        }
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.entries.fill(0);
            self.generation = 1;
        }
    }

    #[inline(always)]
    fn key(&self, id: ExprId) -> usize {
        if id.is_scratch() {
            self.base_nodes + id.index()
        } else {
            id.index()
        }
    }

    #[inline(always)]
    fn get(&self, id: ExprId) -> Option<ExprId> {
        let key = self.key(id);
        match self.entries.get(key) {
            Some(&entry) if (entry >> 32) as u32 == self.generation => Some(ExprId(entry as u32)),
            _ => None,
        }
    }

    #[inline(always)]
    fn insert(&mut self, id: ExprId, out: ExprId) {
        let key = self.key(id);
        if key < self.entries.len() {
            self.entries[key] = ((self.generation as u64) << 32) | out.0 as u64;
        }
    }
}

/// Applies the derivative rule for one node, given child derivatives.
fn diff_node(
    arena: &Arena,
    region: RegionKind,
    id: ExprId,
    var: SymbolId,
    memo: &DiffMemo,
) -> ExprId {
    let node = arena.node(id);
    match node.op() {
        Op::Zero | Op::Int | Op::Rat => d_zero(),
        Op::Sym => {
            if node.payload == var.0 {
                ExprId::ONE
            } else {
                d_zero()
            }
        }
        Op::Add => {
            let ch = arena.children_of(id);
            if ch.len() == 2 {
                let d0 = memo.get(ch[0]).unwrap_or(ExprId::ZERO);
                let d1 = memo.get(ch[1]).unwrap_or(ExprId::ZERO);
                return match (d0 == ExprId::ZERO, d1 == ExprId::ZERO) {
                    (true, true) => ExprId::ZERO,
                    (true, false) => d1,
                    (false, true) => d0,
                    (false, false) => arena.add(region, &[d0, d1]),
                };
            }
            let terms: Vec<ExprId> = ch
                .iter()
                .map(|&c| memo.get(c).unwrap_or(ExprId::ZERO))
                .filter(|&d| d != ExprId::ZERO)
                .collect();
            arena.add(region, &terms)
        }
        Op::Mul => {
            let ch = arena.children_of(id);
            // Binary products are the overwhelming majority; write them
            // directly instead of materialising a terms vector plus one
            // trimmed factor vector per child.
            if ch.len() == 2 {
                let (a, b) = (ch[0], ch[1]);
                let da = memo.get(a).unwrap_or(ExprId::ZERO);
                let db = memo.get(b).unwrap_or(ExprId::ZERO);
                return match (da == ExprId::ZERO, db == ExprId::ZERO) {
                    (true, true) => ExprId::ZERO,
                    (true, false) => arena.mul(region, &[a, db]),
                    (false, true) => arena.mul(region, &[da, b]),
                    (false, false) => {
                        let t0 = arena.mul(region, &[da, b]);
                        let t1 = arena.mul(region, &[a, db]);
                        arena.add(region, &[t0, t1])
                    }
                };
            }
            let mut terms = Vec::new();
            let mut factors = Vec::with_capacity(ch.len());
            for i in 0..ch.len() {
                let di = memo.get(ch[i]).unwrap_or(ExprId::ZERO);
                if di == ExprId::ZERO {
                    continue;
                }
                factors.clear();
                for (j, &c) in ch.iter().enumerate() {
                    if i != j {
                        factors.push(c);
                    }
                }
                factors.push(di);
                terms.push(arena.mul(region, &factors));
            }
            arena.add(region, &terms)
        }
        Op::Pow => {
            let ch = arena.children_of(id);
            if ch.len() != 2 {
                return d_zero();
            }
            let (b, e) = (ch[0], ch[1]);
            let db = memo.get(b).unwrap_or(ExprId::ZERO);
            let de = memo.get(e).unwrap_or(ExprId::ZERO);
            if db == ExprId::ZERO && de == ExprId::ZERO {
                return d_zero();
            }
            if de == ExprId::ZERO {
                // d/dx b^e = e * b^(e-1) * b'
                if let Some(k) = int_const(arena, e) {
                    // Integer exponents need neither an `e - 1` node nor two
                    // separate canonical products.
                    match k {
                        0 => return ExprId::ZERO,
                        1 => return db,
                        _ => {
                            let p = arena.pow(region, b, arena.int(region, k - 1));
                            return arena.mul(region, &[e, p, db]);
                        }
                    }
                }
                let minus_one = const_i(arena, region, -1);
                let em1 = arena.add(region, &[e, minus_one]);
                let p = arena.pow(region, b, em1);
                arena.mul(region, &[e, p, db])
            } else {
                // d/dx b^e = b^e * (e' * log b + e * b'/b)
                let log_b = arena.intern_fun(region, FunKind::Log, &[b]);
                let t1 = arena.mul(region, &[de, log_b]);
                let minus_one = const_i(arena, region, -1);
                let binv = arena.pow(region, b, minus_one);
                let t2 = arena.mul(region, &[e, db, binv]);
                let inner = arena.add(region, &[t1, t2]);
                arena.mul(region, &[arena.pow(region, b, e), inner])
            }
        }
        Op::Fun => {
            let Some(kind) = arena.fun_kind(id) else {
                // Custom function: no chain rule is known. Return an inert
                // `Derivative(f(args), var)` marker when the variable occurs,
                // mirroring the `Op::Ext` wildcard branch, instead of
                // silently returning zero.
                if !depends_on(arena, id, var) {
                    return d_zero();
                }
                let func = arena.symbol(DERIVATIVE_SYMBOL);
                let var_expr = arena.intern_sym(region, var);
                return arena.intern_custom_fun(region, func, &[id, var_expr]);
            };
            let ch = arena.children_of(id);
            if ch.len() != 1 {
                return d_zero();
            }
            let u = ch[0];
            let du = memo.get(u).unwrap_or(ExprId::ZERO);
            if du == ExprId::ZERO {
                return d_zero();
            }
            let one = ExprId::ONE;
            let outer = match kind {
                FunKind::Sin => arena.intern_fun(region, FunKind::Cos, &[u]),
                FunKind::Cos => {
                    let s = arena.intern_fun(region, FunKind::Sin, &[u]);
                    arena.neg(region, s)
                }
                FunKind::Tan => {
                    let c = arena.intern_fun(region, FunKind::Cos, &[u]);
                    arena.pow(region, c, const_i(arena, region, -2))
                }
                FunKind::Cot => {
                    let s = arena.intern_fun(region, FunKind::Sin, &[u]);
                    let p = arena.pow(region, s, const_i(arena, region, -2));
                    arena.neg(region, p)
                }
                FunKind::Sec => {
                    let s = arena.intern_fun(region, FunKind::Sec, &[u]);
                    let t = arena.intern_fun(region, FunKind::Tan, &[u]);
                    arena.mul(region, &[s, t])
                }
                FunKind::Csc => {
                    let s = arena.intern_fun(region, FunKind::Csc, &[u]);
                    let c = arena.intern_fun(region, FunKind::Cot, &[u]);
                    let p = arena.mul(region, &[s, c]);
                    arena.neg(region, p)
                }
                FunKind::Exp => arena.intern_fun(region, FunKind::Exp, &[u]),
                FunKind::Log => arena.pow(region, u, const_i(arena, region, -1)),
                FunKind::Sqrt => {
                    // 1 / (2 sqrt(u))
                    let s = arena.intern_fun(region, FunKind::Sqrt, &[u]);
                    let inv = arena.pow(region, s, const_i(arena, region, -1));
                    arena.mul(region, &[arena.rat(region, 1, 2), inv])
                }
                FunKind::Abs => {
                    // sign(u) = abs(u)/u
                    let a = arena.intern_fun(region, FunKind::Abs, &[u]);
                    let inv = arena.pow(region, u, const_i(arena, region, -1));
                    arena.mul(region, &[a, inv])
                }
                FunKind::Sinh => arena.intern_fun(region, FunKind::Cosh, &[u]),
                FunKind::Cosh => arena.intern_fun(region, FunKind::Sinh, &[u]),
                FunKind::Tanh => {
                    let t = arena.intern_fun(region, FunKind::Tanh, &[u]);
                    let t2 = arena.pow(region, t, const_i(arena, region, 2));
                    let d = arena.add(region, &[one, arena.neg(region, t2)]);
                    d
                }
                FunKind::Asin => {
                    // 1 / sqrt(1 - u^2)
                    let u2 = arena.pow(region, u, const_i(arena, region, 2));
                    let d = arena.add(region, &[one, arena.neg(region, u2)]);
                    let s = arena.intern_fun(region, FunKind::Sqrt, &[d]);
                    arena.pow(region, s, const_i(arena, region, -1))
                }
                FunKind::Atan => {
                    // 1 / (1 + u^2)
                    let u2 = arena.pow(region, u, const_i(arena, region, 2));
                    let d = arena.add(region, &[one, u2]);
                    arena.pow(region, d, const_i(arena, region, -1))
                }
            };
            arena.mul(region, &[outer, du])
        }
        Op::Ext => {
            let ext = arena.ext_of(id).expect("extension record");
            match ext.kind {
                // Constants, float leaves and order terms are independent of
                // every variable.
                ExtKind::Const | ExtKind::Float | ExtKind::Order => d_zero(),
                ExtKind::Complex => {
                    let ch = arena.children_of(id);
                    if ch.len() == 2 {
                        let dre = memo.get(ch[0]).unwrap_or(ExprId::ZERO);
                        let dim = memo.get(ch[1]).unwrap_or(ExprId::ZERO);
                        arena.complex_from_parts(region, dre, dim)
                    } else {
                        d_zero()
                    }
                }
                ExtKind::Parallel => {
                    // P = 1 / sum_i 1/z_i  =>  dP = P^2 * sum_i dz_i / z_i^2.
                    // Keeping `P` compact avoids expanding the network.
                    let mut terms: Vec<ExprId> = Vec::new();
                    for &z in arena.children_of(id) {
                        let dz = memo.get(z).unwrap_or(ExprId::ZERO);
                        if dz == ExprId::ZERO {
                            continue;
                        }
                        let inv2 = arena.pow(region, z, const_i(arena, region, -2));
                        terms.push(arena.mul(region, &[dz, inv2]));
                    }
                    if terms.is_empty() {
                        d_zero()
                    } else {
                        let inner = arena.add(region, &terms);
                        let two = const_i(arena, region, 2);
                        let p2 = arena.pow(region, id, two);
                        arena.mul(region, &[p2, inner])
                    }
                }
                _ => {
                    if !depends_on(arena, id, var) {
                        d_zero()
                    } else {
                        // No closed-form derivative yet: keep an inert
                        // `Derivative(expr, var)` marker instead of panicking
                        // or inventing a value.
                        let func = arena.symbol(DERIVATIVE_SYMBOL);
                        let var_expr = arena.intern_sym(region, var);
                        arena.intern_custom_fun(region, func, &[id, var_expr])
                    }
                }
            }
        }
    }
}

/// Differentiates `expr` with respect to `var`, interning the result in
/// `region`.
pub fn diff_in_region(arena: &Arena, region: RegionKind, expr: ExprId, var: SymbolId) -> ExprId {
    let mut memo = DIFF_MEMO.with(|cell| std::mem::take(&mut *cell.borrow_mut()));
    memo.begin(arena);
    let mut stack: Vec<(ExprId, usize)> = vec![(expr, 0)];
    while let Some(&(id, next)) = stack.last() {
        let children = arena.children_of(id);
        if next < children.len() {
            let c = children[next];
            stack.last_mut().expect("non-empty").1 += 1;
            if c != id && memo.get(c).is_none() {
                stack.push((c, 0));
            }
            continue;
        }
        stack.pop();
        let d = diff_node(arena, region, id, var, &memo);
        memo.insert(id, d);
    }
    let result = memo.get(expr).unwrap_or(ExprId::ZERO);
    DIFF_MEMO.with(|cell| *cell.borrow_mut() = memo);
    result
}

/// Differentiates `expr` with respect to `var` (base region result).
///
/// Differentiates `expr` with respect to `var` (base region result).
///
/// Derivative nodes are interned in the base region: for a single
/// differentiation almost every intermediate is part of the final derivative
/// subgraph, so a scratch scope plus promotion copies the same nodes and only
/// adds the scope mutex.
pub fn diff(arena: &Arena, expr: ExprId, var: SymbolId) -> ExprId {
    diff_in_region(arena, RegionKind::Base, expr, var)
}

/// Jacobian matrix `J[i][j] = d exprs[i] / d vars[j]`.
pub fn jacobian(arena: &Arena, exprs: &[ExprId], vars: &[SymbolId]) -> Vec<Vec<ExprId>> {
    exprs
        .iter()
        .map(|&e| vars.iter().map(|&v| diff(arena, e, v)).collect())
        .collect()
}

/// Simultaneous substitution of symbols by expressions.
///
/// Uses an explicit post-order stack and a flat memo; substituted expressions
/// are not re-scanned, matching SymPy's simultaneous `subs` semantics.
pub fn subs(arena: &Arena, expr: ExprId, pairs: &[(SymbolId, ExprId)]) -> ExprId {
    let map: HashMap<u32, ExprId> = pairs.iter().map(|&(s, e)| (s.0, e)).collect();
    let region = RegionKind::Base;
    let mut memo: HashMap<ExprId, ExprId> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = vec![(expr, 0)];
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
        let node = arena.node(id);
        let out = if node.op() == Op::Sym {
            map.get(&node.payload).copied().unwrap_or(id)
        } else if node.is_leaf() {
            id
        } else {
            let mut changed = false;
            let mut new_children = Vec::with_capacity(children.len());
            for &c in children {
                let nc = memo.get(&c).copied().unwrap_or(c);
                if nc != c {
                    changed = true;
                }
                new_children.push(nc);
            }
            if changed {
                let rebuilt = rebuild_node(arena, region, id, &new_children);
                // `rebuild_node` deliberately refuses `0^-k` so rewrite rules
                // never invent an undefined tower. A substitution, however,
                // must reflect the user's replacement: `1/(x+y)` with x = y = 0
                // is `zoo`/NaN, not the untouched original expression.
                if rebuilt == id && arena.op(id) == Op::Pow && new_children.len() == 2 {
                    arena.pow(region, new_children[0], new_children[1])
                } else {
                    rebuilt
                }
            } else {
                id
            }
        };
        memo.insert(id, out);
    }
    memo.get(&expr).copied().unwrap_or(expr)
}

/// Explicit-stack dependency test: does `expr` contain `sym`?
pub fn depends_on(arena: &Arena, expr: ExprId, sym: SymbolId) -> bool {
    let mut stack = vec![expr];
    while let Some(id) = stack.pop() {
        let node = arena.node(id);
        if node.op() == Op::Sym && node.payload == sym.0 {
            return true;
        }
        if !node.is_leaf() {
            for &c in arena.children_of(id) {
                stack.push(c);
            }
        }
    }
    false
}

/// Symbols occurring in `expr`, in first-visit order.
pub fn free_symbols(arena: &Arena, expr: ExprId) -> Vec<SymbolId> {
    let mut seen = hashbrown::HashSet::new();
    let mut out = Vec::new();
    let mut stack = vec![expr];
    while let Some(id) = stack.pop() {
        let node = arena.node(id);
        if node.op() == Op::Sym && seen.insert(node.payload) {
            out.push(SymbolId(node.payload));
        }
        if !node.is_leaf() {
            for &c in arena.children_of(id) {
                stack.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_and_chain_rules() {
        let arena = Arena::new(4);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let sx = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);
        let expr = arena.mul(RegionKind::Base, &[x, sx]);
        let d = diff(&arena, expr, arena.symbol("x"));
        // d(x sin x) = sin x + x cos x
        let cosx = arena.fun(RegionKind::Base, FunKind::Cos, &[x]);
        let expected = arena.add(
            RegionKind::Base,
            &[sx, arena.mul(RegionKind::Base, &[x, cosx])],
        );
        assert_eq!(d, expected);
    }

    #[test]
    fn power_and_exp_rules() {
        let arena = Arena::new(4);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let e = arena.fun(RegionKind::Base, FunKind::Exp, &[x]);
        let d = diff(&arena, e, arena.symbol("x"));
        assert_eq!(d, e);

        let two = arena.int(RegionKind::Base, 2);
        let x2 = arena.pow(RegionKind::Base, x, two);
        let d2 = diff(&arena, x2, arena.symbol("x"));
        let expected = arena.mul(RegionKind::Base, &[two, x]);
        assert_eq!(d2, expected);
    }

    #[test]
    fn subs_is_dag_wide() {
        let arena = Arena::new(4);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let y = arena.intern_sym(RegionKind::Base, arena.symbol("y"));
        let sum = arena.add(RegionKind::Base, &[x, y]);
        let expr = arena.mul(RegionKind::Base, &[sum, sum]);
        let out = subs(
            &arena,
            expr,
            &[(arena.symbol("y"), arena.int(RegionKind::Base, 1))],
        );
        let expected = arena.pow(
            RegionKind::Base,
            arena.add(RegionKind::Base, &[x, arena.int(RegionKind::Base, 1)]),
            arena.int(RegionKind::Base, 2),
        );
        assert_eq!(out, expected);
    }
}
