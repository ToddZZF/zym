//! Complexity measures.
//!
//! Zym follows SymPy's `(L(x), count_ops(x))` tuple for Fu and `simplify`, and
//! adds selectable measures in the spirit of SimpliPy's "one measure per mode"
//! (`design/UNIFIED_SIMPLICITY_MEASURE.md`):
//!
//! | mode | key | used by |
//! |------|-----|---------|
//! | [`MeasureMode::TrigOps`] | `(n_trig, n_ops)` | Fu and `trigsimp` |
//! | [`MeasureMode::Ops`] | `(n_ops, 0)` | [`crate::simplify_fast`] |
//! | [`MeasureMode::Nodes`] | `(n_ops, n_trig)` | tie-break fallback |
//!
//! Every component is read in `O(1)` from [`Arena::meta`](zym_core::Arena::meta),
//! which aggregates the subtree cost at node-interning time. `Nodes` uses the
//! trig count as its secondary key: `zym-core` stores no depth field, and
//! `n_trig` is the only O(1) nesting proxy available without changing the
//! 16-byte [`NodeMeta`](zym_core::NodeMeta) layout.
//!
//! `count_ops` remains the hard anti-bloat guard: every fast rewrite must not
//! increase `n_ops`, whatever the active mode's primary key is.

use zym_core::{Arena, ExprId};

/// Selectable simplicity measure. `Ord` compares the tuple produced by
/// [`MeasureMode::cost`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeasureMode {
    /// Lexicographic `(trig, ops)` — SymPy/Fu semantics.
    #[default]
    TrigOps,
    /// Pure `count_ops`.
    Ops,
    /// `(count_ops, trig)` tie-break used when a stable, structure-aware
    /// secondary key is wanted without a core layout change.
    Nodes,
}

impl MeasureMode {
    /// Reads the mode's cost tuple for `id` in `O(1)`.
    #[inline(always)]
    pub fn cost(self, arena: &Arena, id: ExprId) -> CostKey {
        let m = arena.meta(id);
        match self {
            Self::TrigOps => CostKey {
                primary: m.n_trig,
                secondary: m.n_ops,
            },
            Self::Ops => CostKey {
                primary: m.n_ops,
                secondary: 0,
            },
            Self::Nodes => CostKey {
                primary: m.n_ops,
                secondary: m.n_trig,
            },
        }
    }

    /// `candidate` strictly reduces the active measure relative to `original`.
    #[inline(always)]
    pub fn strictly_reduces(self, arena: &Arena, candidate: ExprId, original: ExprId) -> bool {
        self.cost(arena, candidate) < self.cost(arena, original)
    }

    /// Zero-bloat guard: the candidate must not increase either the active
    /// measure or `count_ops`.
    #[inline(always)]
    pub fn no_bloat(self, arena: &Arena, candidate: ExprId, original: ExprId) -> bool {
        self.cost(arena, candidate) <= self.cost(arena, original)
            && arena.meta(candidate).n_ops <= arena.meta(original).n_ops
    }

    /// Human-readable name for diagnostics and tests.
    pub const fn name(self) -> &'static str {
        match self {
            Self::TrigOps => "trig-ops",
            Self::Ops => "ops",
            Self::Nodes => "nodes",
        }
    }
}

/// Two-component cost key. Component meanings depend on the
/// [`MeasureMode`] (see the module docs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CostKey {
    pub primary: u16,
    pub secondary: u16,
}

impl CostKey {
    pub const ZERO: Self = Self {
        primary: 0,
        secondary: 0,
    };
}

/// Lexicographic `(trig, ops)` measure kept for SymPy/Fu compatibility.
/// `Ord` compares `trig` first, exactly like Python's tuple comparison in
/// `min(..., key=measure)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Measure {
    /// Number of trig atoms in the subtree (`L(x)`).
    pub trig: u16,
    /// SymPy `count_ops(x)` of the subtree.
    pub ops: u16,
}

impl Measure {
    pub const ZERO: Self = Self { trig: 0, ops: 0 };

    /// Reads the aggregate measure of `id` in `O(1)`.
    #[inline(always)]
    pub fn of(arena: &Arena, id: ExprId) -> Self {
        let m = arena.meta(id);
        Self {
            trig: m.n_trig,
            ops: m.n_ops,
        }
    }

    /// `self` is strictly better (smaller) than `other`.
    #[inline(always)]
    pub fn is_better_than(self, other: Self) -> bool {
        self < other
    }

    /// The smaller measure, keeping the left-hand side on ties (the
    /// "original-first" tie-break used by SymPy's `min`).
    #[inline(always)]
    pub fn min_original_first(self, other: Self) -> Self {
        if other < self {
            other
        } else {
            self
        }
    }

    /// Projects the measure to the [`MeasureMode::TrigOps`] cost key.
    #[inline(always)]
    pub fn key(self) -> CostKey {
        CostKey {
            primary: self.trig,
            secondary: self.ops,
        }
    }
}

/// Picks the strictly smallest measure among `candidates`, preserving the
/// first occurrence on ties (SymPy `min` semantics).
#[inline]
pub fn best_measure(arena: &Arena, candidates: &[ExprId]) -> Option<(usize, Measure)> {
    let mut best: Option<(usize, Measure)> = None;
    for (i, &id) in candidates.iter().enumerate() {
        let m = Measure::of(arena, id);
        match best {
            Some((_, bm)) if bm <= m => {}
            _ => best = Some((i, m)),
        }
    }
    best
}

/// Picks the strictly smallest candidate under `mode`, preserving the first
/// occurrence on ties.
#[inline]
pub fn best_cost(arena: &Arena, mode: MeasureMode, candidates: &[ExprId]) -> Option<usize> {
    let mut best: Option<(usize, CostKey)> = None;
    for (i, &id) in candidates.iter().enumerate() {
        let c = mode.cost(arena, id);
        match best {
            Some((_, bc)) if bc <= c => {}
            _ => best = Some((i, c)),
        }
    }
    best.map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zym_core::{FunKind, RegionKind};

    #[test]
    fn measure_reads_meta_and_orders_lexicographically() {
        let arena = Arena::new(2);
        let s = arena.symbol("x");
        let x = arena.intern_sym(RegionKind::Base, s);
        let sinx = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);
        let sin2 = arena.pow(RegionKind::Base, sinx, arena.int(RegionKind::Base, 2));
        let m_sin = Measure::of(&arena, sinx);
        let m_pow = Measure::of(&arena, sin2);
        assert_eq!(m_sin.trig, 1);
        assert_eq!(m_pow.trig, 1);
        assert!(m_sin < m_pow);
        assert_eq!(Measure::ZERO.min_original_first(m_sin), Measure::ZERO);
    }

    #[test]
    fn selectable_modes_use_the_documented_keys() {
        let arena = Arena::new(2);
        let s = arena.symbol("x");
        let x = arena.intern_sym(RegionKind::Base, s);
        let sinx = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);

        let trig = MeasureMode::TrigOps.cost(&arena, sinx);
        let ops = MeasureMode::Ops.cost(&arena, sinx);
        let nodes = MeasureMode::Nodes.cost(&arena, sinx);
        assert_eq!(
            trig,
            CostKey {
                primary: 1,
                secondary: 1
            }
        );
        assert_eq!(
            ops,
            CostKey {
                primary: 1,
                secondary: 0
            }
        );
        assert_eq!(
            nodes,
            CostKey {
                primary: 1,
                secondary: 1
            }
        );

        // A constant has no trig and no ops; every mode prefers it.
        let one = arena.int(RegionKind::Base, 1);
        assert!(MeasureMode::Ops.cost(&arena, one) < ops);
        assert!(MeasureMode::Ops.strictly_reduces(&arena, one, sinx));
        assert!(MeasureMode::Ops.no_bloat(&arena, one, sinx));
        assert!(!MeasureMode::Ops.no_bloat(&arena, sinx, one));
    }

    #[test]
    fn best_cost_keeps_the_first_on_ties() {
        let arena = Arena::new(2);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let sinx = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);
        let one = arena.int(RegionKind::Base, 1);
        // `sin(x)` costs one op; `x` and `1` both cost zero, so the first
        // zero-cost candidate (index 1) wins.
        assert_eq!(
            best_cost(&arena, MeasureMode::Ops, &[sinx, x, one]),
            Some(1)
        );
        assert_eq!(best_cost(&arena, MeasureMode::Ops, &[x, one]), Some(0));
    }
}
