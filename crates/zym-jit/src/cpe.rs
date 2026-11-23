//! Common Pair Elimination (CPE), mirroring Symbolica's
//! `remove_common_pairs` (`src/evaluate/evaluator.rs:980-1120`).
//!
//! CPE runs on the *pre-binary* operand lists of n-ary `Add`/`Mul` nodes.
//! Operand pairs `(a, b)` that occur at least twice are promoted into shared
//! temporaries, which is exactly the redundancy global CSE cannot see: the
//! arena already shares identical subexpressions, but two different `Add`
//! nodes like `a + b + c` and `a + b + d` still recompute `a + b`.
//!
//! Both the pair cache ([`MAX_CPE_CACHE`]) and the iteration count
//! ([`MAX_CPE_ITERATIONS`]) are bounded so compilation time stays predictable
//! on very wide operand lists.

use hashbrown::{HashMap, HashSet};

use zym_core::{Arena, ExprId, Op};

use crate::ir::Opcode;

/// Maximum number of distinct operand pairs tracked per iteration.
pub const MAX_CPE_CACHE: usize = 100_000;
/// Maximum number of promotion rounds.
pub const MAX_CPE_ITERATIONS: usize = 8;
/// Hard cap on promoted temporaries so pathological inputs cannot explode.
pub const MAX_CPE_TEMPS: usize = 4096;
/// Below this many lowered SSA operations CPE cannot pay for its analysis.
pub const CPE_MIN_OPS: usize = 128;

/// A value referenced by a pre-binary operand list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Operand {
    /// An arena expression.
    Expr(ExprId),
    /// A promoted common pair.
    Temp(u32),
}

/// One promoted `(left, right)` pair.
#[derive(Clone, Debug)]
pub struct CpeTemp {
    pub op: Opcode,
    pub left: Operand,
    pub right: Operand,
}

/// Result of the CPE analysis: rewritten operand lists plus the promoted
/// temporaries (in creation order).
#[derive(Clone, Debug, Default)]
pub struct CpePlan {
    pub lists: HashMap<ExprId, Vec<Operand>>,
    pub temps: Vec<CpeTemp>,
}

type PairKey = (u8, Operand, Operand);

#[inline]
fn pair_key(op: Opcode, a: Operand, b: Operand) -> PairKey {
    let tag = match op {
        Opcode::Add => 0,
        _ => 1,
    };
    if a <= b {
        (tag, a, b)
    } else {
        (tag, b, a)
    }
}

struct Entry {
    id: ExprId,
    op: Opcode,
    list: Vec<Operand>,
}

/// Symbolica-style `remove_common_pairs`: promotes repeated `(a, b)` operand
/// pairs in n-ary `Add`/`Mul` nodes into shared temporaries.
///
/// This is the public entry point; the compiler calls it with the CPE flag
/// from [`crate::CompileOptions`].
pub fn eliminate_common_pairs(
    arena: &Arena,
    order: &[ExprId],
    folded: &HashMap<ExprId, f64>,
) -> CpePlan {
    plan(arena, order, &hashbrown::HashSet::new(), true, folded)
}

/// Computes the CPE plan for the given topological order.
pub(crate) fn plan(
    arena: &Arena,
    order: &[ExprId],
    fused: &hashbrown::HashSet<ExprId>,
    enable: bool,
    folded: &HashMap<ExprId, f64>,
) -> CpePlan {
    let mut entries: Vec<Entry> = Vec::new();
    if enable {
        for &id in order {
            if fused.contains(&id) {
                continue;
            }
            let op = arena.op(id);
            let code = match op {
                Op::Add => Opcode::Add,
                Op::Mul => Opcode::Mul,
                _ => continue,
            };
            let children = arena.children(id);
            if children.len() < 3 {
                // Two-operand lists can only repeat if the whole node repeats,
                // which hash-consing already shares.
                continue;
            }
            let list: Vec<Operand> = children.iter().map(|&c| Operand::Expr(c)).collect();
            entries.push(Entry { id, op: code, list });
        }
    }

    let mut temps: Vec<CpeTemp> = Vec::new();
    let mut pair_to_temp: HashMap<PairKey, u32> = HashMap::new();

    for _ in 0..MAX_CPE_ITERATIONS {
        if entries.is_empty() || temps.len() >= MAX_CPE_TEMPS {
            break;
        }

        // A pair can only repeat if both of its operands occur at least
        // twice. Precomputing operand frequencies turns the quadratic scan
        // over a wide `Add` (1,000+ distinct monomials) into a scan over the
        // few repeated operands only; without it, a single 1,362-operand node
        // costs ~1M useless pair probes per iteration.
        let mut freq: HashMap<Operand, u32> = HashMap::new();
        for entry in &entries {
            for &operand in &entry.list {
                if !is_const_operand(operand, arena, folded) {
                    *freq.entry(operand).or_insert(0) += 1;
                }
            }
        }
        let repeated = |operand: Operand| freq.get(&operand).copied().unwrap_or(0) >= 2;

        let mut counts: HashMap<PairKey, u32> = HashMap::new();
        let mut capped = false;
        'count: for entry in &entries {
            let n = entry.list.len();
            for i in 0..n {
                if !repeated(entry.list[i]) || is_const_operand(entry.list[i], arena, folded) {
                    continue;
                }
                for j in (i + 1)..n {
                    if !repeated(entry.list[j]) || is_const_operand(entry.list[j], arena, folded) {
                        continue;
                    }
                    let key = pair_key(entry.op, entry.list[i], entry.list[j]);
                    match counts.get_mut(&key) {
                        Some(c) => *c = c.saturating_add(1),
                        None => {
                            if counts.len() >= MAX_CPE_CACHE {
                                capped = true;
                                break 'count;
                            }
                            counts.insert(key, 1);
                        }
                    }
                }
            }
        }
        let _ = capped;

        // Deterministic promotion order.
        let mut promoted: Vec<PairKey> = counts
            .iter()
            .filter(|(k, &c)| c >= 2 && !pair_to_temp.contains_key(*k))
            .map(|(k, _)| *k)
            .collect();
        promoted.sort_unstable();
        if promoted.is_empty() {
            break;
        }
        for key in &promoted {
            if temps.len() >= MAX_CPE_TEMPS {
                break;
            }
            let (tag, left, right) = *key;
            let op = if tag == 0 { Opcode::Add } else { Opcode::Mul };
            let id = temps.len() as u32;
            temps.push(CpeTemp { op, left, right });
            pair_to_temp.insert(*key, id);
        }
        if pair_to_temp.is_empty() {
            break;
        }

        // Only operands that participate in a promoted pair can be replaced;
        // every other operand skips the forward scan entirely.
        let mut replaceable: HashSet<Operand> = HashSet::with_capacity(promoted.len() * 2);
        for (_, left, right) in &promoted {
            replaceable.insert(*left);
            replaceable.insert(*right);
        }

        // Rewrite every operand list with the promoted pairs.
        for entry in &mut entries {
            let mut used = vec![false; entry.list.len()];
            let mut next: Vec<Operand> = Vec::with_capacity(entry.list.len());
            for j in 0..entry.list.len() {
                if used[j] {
                    continue;
                }
                let left = entry.list[j];
                let mut replaced = false;
                if replaceable.contains(&left) && !is_const_operand(left, arena, folded) {
                    for i in (j + 1)..entry.list.len() {
                        if used[i]
                            || !replaceable.contains(&entry.list[i])
                            || is_const_operand(entry.list[i], arena, folded)
                        {
                            continue;
                        }
                        let key = pair_key(entry.op, left, entry.list[i]);
                        if let Some(&t) = pair_to_temp.get(&key) {
                            next.push(Operand::Temp(t));
                            used[j] = true;
                            used[i] = true;
                            replaced = true;
                            break;
                        }
                    }
                }
                if !replaced {
                    next.push(left);
                }
            }
            entry.list = next;
        }
    }

    let mut lists = HashMap::with_capacity(entries.len());
    for entry in entries {
        lists.insert(entry.id, entry.list);
    }
    CpePlan { lists, temps }
}

#[inline]
fn is_const_operand(op: Operand, arena: &Arena, folded: &HashMap<ExprId, f64>) -> bool {
    match op {
        Operand::Expr(id) => folded.contains_key(&id) || arena.coeff_of(id).is_some(),
        Operand::Temp(_) => false,
    }
}
