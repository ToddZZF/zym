//! Discrimination net: `O(1)` candidate selection by root head.
//!
//! Every rewrite rule is registered under its head `(Op, Option<FunKind>)`
//! (`docs/research/08-alkahest.md` §4.3, SimpliPy Algorithm 5). A rewrite pass
//! looks at the node's head once and only tests rules that can possibly fire.
//!
//! Three `O(1)` gates are applied before pattern matching starts:
//!
//! * `(meta.feat_mask & rule.req_feat_mask) == rule.req_feat_mask` — the
//!   subtree must contain every operator/function the pattern requires;
//! * `meta.n_ops >= rule.min_ops` — a pattern with fixed operations cannot
//!   match a smaller subtree;
//! * `rule.pattern_ops <= max_pattern_ops` — the caller's `L_max` budget.
//!
//! Inside each bucket rules are sorted by **decreasing `pattern_ops`**
//! (longest-pattern-first), so a specific identity is tried before a generic
//! one. Insertion is stable: equal-length rules keep registration order.

use hashbrown::HashMap;
use smallvec::SmallVec;
use zym_core::{Arena, ExprId, FunKind, Op};

/// Compact feature mask over a subtree's possible roots.
///
/// Bits `0..8` name the built-in operators; bits `8..16` categorise `Fun`
/// nodes into trig / hyperbolic / exponential / logarithmic / algebraic
/// families. `NodeKinds::of` is `O(1)` because the arena already aggregates
/// feature bits bottom-up into [`zym_core::FeatFlags`] (`NodeMeta::feat_mask`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NodeKinds(pub u32);

impl NodeKinds {
    pub const ZERO: Self = Self(1 << 0);
    pub const INT: Self = Self(1 << 1);
    pub const RAT: Self = Self(1 << 2);
    pub const SYM: Self = Self(1 << 3);
    pub const ADD: Self = Self(1 << 4);
    pub const MUL: Self = Self(1 << 5);
    pub const POW: Self = Self(1 << 6);
    pub const FUN: Self = Self(1 << 7);
    pub const TRIG: Self = Self(1 << 8);
    pub const HYPER: Self = Self(1 << 9);
    pub const EXP: Self = Self(1 << 10);
    pub const LOG: Self = Self(1 << 11);
    pub const SQRT: Self = Self(1 << 12);
    pub const ABS: Self = Self(1 << 13);
    pub const INV_TRIG: Self = Self(1 << 14);
    pub const CUSTOM_FUN: Self = Self(1 << 15);
    /// Semantic extension node (`Op::Ext`).
    pub const EXT: Self = Self(1 << 16);

    pub const ANY: Self = Self(u32::MAX);

    /// Category mask of a built-in function.
    #[inline(always)]
    pub const fn from_fun(kind: FunKind) -> Self {
        match kind {
            FunKind::Sin
            | FunKind::Cos
            | FunKind::Tan
            | FunKind::Cot
            | FunKind::Sec
            | FunKind::Csc => Self::TRIG,
            FunKind::Sinh | FunKind::Cosh | FunKind::Tanh => Self::HYPER,
            FunKind::Exp => Self::EXP,
            FunKind::Log => Self::LOG,
            FunKind::Sqrt => Self::SQRT,
            FunKind::Abs => Self::ABS,
            FunKind::Asin | FunKind::Atan => Self::INV_TRIG,
        }
    }

    /// Root kinds of a single node: the operator bit plus, for `Fun`, the
    /// function-family bit.
    #[inline(always)]
    pub fn of_node(arena: &Arena, id: ExprId) -> Self {
        match arena.op(id) {
            Op::Zero => Self::ZERO,
            Op::Int => Self::INT,
            Op::Rat => Self::RAT,
            Op::Sym => Self::SYM,
            Op::Add => Self::ADD,
            Op::Mul => Self::MUL,
            Op::Pow => Self::POW,
            Op::Fun => match arena.fun_kind(id) {
                Some(k) => Self(Self::FUN.0 | Self::from_fun(k).0),
                None => Self(Self::FUN.0 | Self::CUSTOM_FUN.0),
            },
            Op::Ext => Self::EXT,
        }
    }

    /// Subtree kinds aggregated from the arena's `feat_mask` (`O(1)`).
    pub fn of_subtree(arena: &Arena, id: ExprId) -> Self {
        let feat = arena.meta(id).feat_mask;
        let mut bits = 0u32;
        if feat & zym_core::FeatFlags::HAS_ADD != 0 {
            bits |= Self::ADD.0;
        }
        if feat & zym_core::FeatFlags::HAS_MUL != 0 {
            bits |= Self::MUL.0;
        }
        if feat & zym_core::FeatFlags::HAS_POW != 0 {
            bits |= Self::POW.0;
        }
        if feat & zym_core::FeatFlags::HAS_SYM != 0 {
            bits |= Self::SYM.0;
        }
        if feat & zym_core::FeatFlags::HAS_RAT != 0 {
            bits |= Self::RAT.0;
        }
        if feat & zym_core::FeatFlags::HAS_FUN != 0 {
            bits |= Self::FUN.0;
        }
        if feat & zym_core::FeatFlags::HAS_TRIG != 0 {
            bits |= Self::TRIG.0;
        }
        if feat & zym_core::FeatFlags::HAS_HYPER != 0 {
            bits |= Self::HYPER.0;
        }
        if feat & zym_core::FeatFlags::HAS_EXP != 0 {
            bits |= Self::EXP.0;
        }
        if feat & zym_core::FeatFlags::HAS_LOG != 0 {
            bits |= Self::LOG.0;
        }
        if feat & zym_core::FeatFlags::HAS_SQRT != 0 {
            bits |= Self::SQRT.0;
        }
        if feat & zym_core::FeatFlags::HAS_ABS != 0 {
            bits |= Self::ABS.0;
        }
        if feat & (zym_core::FeatFlags::HAS_ASIN | zym_core::FeatFlags::HAS_ATAN) != 0 {
            bits |= Self::INV_TRIG.0;
        }
        if feat & zym_core::FeatFlags::HAS_CUSTOM_FUN != 0 {
            bits |= Self::CUSTOM_FUN.0;
        }
        if feat & zym_core::FeatFlags::HAS_EXT != 0 {
            bits |= Self::EXT.0;
        }
        if feat == 0 {
            // Leaf integers and zero carry no feature bits.
            bits |= Self::INT.0;
        }
        Self(bits)
    }

    #[inline(always)]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[inline(always)]
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    #[inline(always)]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// `O(1)` gates attached to a rule at registration time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RuleGate {
    /// Feature bits every matching subtree must contain
    /// (`zym_core::FeatFlags` encoding).
    pub req_feat_mask: u32,
    /// Feature bits of which a matching subtree must contain at least one
    /// (`0` disables the test). This is the correct gate for aggregate masks
    /// such as [`zym_core::FeatFlags::HAS_ANY_TRIG`], where the six family
    /// bits are alternatives rather than simultaneous requirements.
    pub any_feat_mask: u32,
    /// Minimum `count_ops` a matching subtree can have.
    pub min_ops: u16,
    /// Structural operation count of the left-hand side pattern.
    pub pattern_ops: u16,
}

impl RuleGate {
    pub const NONE: Self = Self {
        req_feat_mask: 0,
        any_feat_mask: 0,
        min_ops: 0,
        pattern_ops: 0,
    };

    pub const fn new(req_feat_mask: u32, min_ops: u16, pattern_ops: u16) -> Self {
        Self {
            req_feat_mask,
            any_feat_mask: 0,
            min_ops,
            pattern_ops,
        }
    }

    /// Adds an "at least one of these features" requirement, e.g.
    /// `RuleGate::new(..).with_any_feat_mask(FeatFlags::HAS_ANY_TRIG)`.
    pub const fn with_any_feat_mask(mut self, mask: u32) -> Self {
        self.any_feat_mask = mask;
        self
    }

    /// Applies every gate to a node's metadata in `O(1)`.
    #[inline(always)]
    pub fn admits(self, feat_mask: u32, n_ops: u16, max_pattern_ops: Option<u16>) -> bool {
        (feat_mask & self.req_feat_mask) == self.req_feat_mask
            && (self.any_feat_mask == 0 || feat_mask & self.any_feat_mask != 0)
            && n_ops >= self.min_ops
            && max_pattern_ops.map_or(true, |max| self.pattern_ops <= max)
    }
}

/// Exact rule head. `Fun` nodes additionally discriminate by [`FunKind`];
/// every other operator uses `fun: None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Head {
    pub op: Op,
    pub fun: Option<FunKind>,
}

impl Head {
    // Wildcard registration goes through `DiscriminationNet::insert_any`
    // rather than a sentinel head, so `Head::of_node` stays total.
    pub fn of_node(arena: &Arena, id: ExprId) -> Self {
        let op = arena.op(id);
        Self {
            op,
            fun: if op == Op::Fun {
                arena.fun_kind(id)
            } else {
                None
            },
        }
    }
}

/// Rule head key with an explicit wildcard bucket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum NetKey {
    Exact(Op, Option<FunKind>),
    Any,
}

#[derive(Clone, Copy, Debug)]
struct NetEntry<K> {
    key: K,
    gate: RuleGate,
}

/// Index of rules (or any payload) by their root head.
#[derive(Clone, Debug)]
pub struct DiscriminationNet<K: Copy + Eq> {
    exact: HashMap<NetKey, SmallVec<[NetEntry<K>; 4]>>,
}

impl<K: Copy + Eq> Default for DiscriminationNet<K> {
    fn default() -> Self {
        Self {
            exact: HashMap::new(),
        }
    }
}

impl<K: Copy + Eq> DiscriminationNet<K> {
    pub fn new() -> Self {
        Self {
            exact: HashMap::new(),
        }
    }

    fn push_stable(bucket: &mut SmallVec<[NetEntry<K>; 4]>, key: K, gate: RuleGate) {
        if bucket.iter().any(|e| e.key == key) {
            return;
        }
        // Longest-pattern-first, stable among equal lengths.
        let pos = bucket
            .iter()
            .position(|e| e.gate.pattern_ops < gate.pattern_ops)
            .unwrap_or(bucket.len());
        bucket.insert(pos, NetEntry { key, gate });
    }

    /// Registers `key` under `head` with the default (always-pass) gate.
    pub fn insert(&mut self, head: Head, key: K) {
        self.insert_gated(head, key, RuleGate::NONE);
    }

    /// Registers `key` under `head` with explicit `O(1)` gates.
    pub fn insert_gated(&mut self, head: Head, key: K, gate: RuleGate) {
        let bucket = self
            .exact
            .entry(NetKey::Exact(head.op, head.fun))
            .or_default();
        Self::push_stable(bucket, key, gate);
    }

    /// Registers a rule that must be considered for every node.
    pub fn insert_any(&mut self, key: K) {
        self.insert_any_gated(key, RuleGate::NONE);
    }

    /// Registers an every-node rule with explicit `O(1)` gates.
    pub fn insert_any_gated(&mut self, key: K, gate: RuleGate) {
        let bucket = self.exact.entry(NetKey::Any).or_default();
        Self::push_stable(bucket, key, gate);
    }

    /// Candidate list for `head`, including the wildcard bucket, in bucket
    /// order (longest patterns first). No metadata gating.
    pub fn candidates(&self, head: Head) -> Vec<K> {
        let mut out = Vec::new();
        self.candidates_gated_into(head, u32::MAX, u16::MAX, None, &mut out);
        out
    }

    /// Candidate list for `head` after the three `O(1)` gates.
    pub fn candidates_gated(
        &self,
        head: Head,
        feat_mask: u32,
        n_ops: u16,
        max_pattern_ops: Option<u16>,
    ) -> Vec<K> {
        let mut out = Vec::new();
        self.candidates_gated_into(head, feat_mask, n_ops, max_pattern_ops, &mut out);
        out
    }

    /// Gated candidates appended to a reusable buffer (no allocation when the
    /// buffer has capacity).
    pub fn candidates_gated_into(
        &self,
        head: Head,
        feat_mask: u32,
        n_ops: u16,
        max_pattern_ops: Option<u16>,
        out: &mut Vec<K>,
    ) {
        let mut emit = |bucket: &SmallVec<[NetEntry<K>; 4]>| {
            for entry in bucket {
                if entry.gate.admits(feat_mask, n_ops, max_pattern_ops) {
                    out.push(entry.key);
                }
            }
        };
        if let Some(any) = self.exact.get(&NetKey::Any) {
            emit(any);
        }
        if let Some(list) = self.exact.get(&NetKey::Exact(head.op, head.fun)) {
            emit(list);
        }
        if head.fun.is_some() {
            // Rules registered by operator only (e.g. `Op::Fun`) still apply
            // to every concrete function head.
            if let Some(list) = self.exact.get(&NetKey::Exact(head.op, None)) {
                emit(list);
            }
        }
    }

    /// `O(1)` emptiness check after the head lookup, used to skip a rule
    /// sweep entirely.
    pub fn has_candidates(&self, head: Head) -> bool {
        self.exact.contains_key(&NetKey::Any)
            || self.exact.contains_key(&NetKey::Exact(head.op, head.fun))
            || (head.fun.is_some() && self.exact.contains_key(&NetKey::Exact(head.op, None)))
    }

    pub fn len(&self) -> usize {
        self.exact.values().map(|v| v.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.exact.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zym_core::{FeatFlags, RegionKind};

    #[test]
    fn net_indexes_by_head() {
        let arena = Arena::new(2);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let sinx = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);
        let mut net: DiscriminationNet<u16> = DiscriminationNet::new();
        net.insert(Head::of_node(&arena, sinx), 7);
        net.insert_any(1);
        assert_eq!(net.candidates(Head::of_node(&arena, sinx)), vec![1, 7]);
        assert_eq!(net.candidates(Head::of_node(&arena, x)), vec![1]);
        assert!(NodeKinds::of_node(&arena, sinx).contains(NodeKinds::TRIG));
        assert!(NodeKinds::of_subtree(&arena, sinx).contains(NodeKinds::TRIG));
    }

    #[test]
    fn gated_net_filters_in_o1_and_sorts_longest_first() {
        let arena = Arena::new(2);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let sinx = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);
        let head = Head::of_node(&arena, sinx);
        let mut net: DiscriminationNet<u16> = DiscriminationNet::new();
        net.insert_gated(head, 10, RuleGate::new(FeatFlags::HAS_SIN, 1, 1));
        net.insert_gated(
            head,
            11,
            RuleGate::new(FeatFlags::HAS_SIN | FeatFlags::HAS_POW, 2, 5),
        );
        net.insert_gated(head, 12, RuleGate::new(FeatFlags::HAS_SIN, 1, 3));
        let meta = arena.meta(sinx);
        // Longest pattern first (rule 11 requires HAS_POW and is filtered out
        // by the feature gate here).
        assert_eq!(
            net.candidates_gated(head, meta.feat_mask, meta.n_ops, None),
            vec![12, 10]
        );
        // Budget rejects length-3 rules.
        assert_eq!(
            net.candidates_gated(head, meta.feat_mask, meta.n_ops, Some(2)),
            vec![10]
        );
        // Feature gate rejects the rule requiring HAS_POW.
        assert_eq!(
            net.candidates_gated(head, FeatFlags::HAS_SIN, 2, None),
            vec![12, 10]
        );
        // Size gate: rule 11 needs two fixed ops on a one-op node.
        assert_eq!(
            net.candidates_gated(head, FeatFlags::HAS_SIN | FeatFlags::HAS_POW, 1, None),
            vec![12, 10]
        );
        // With enough ops, the longest rule comes first.
        assert_eq!(
            net.candidates_gated(head, FeatFlags::HAS_SIN | FeatFlags::HAS_POW, 5, None),
            vec![11, 12, 10]
        );
        assert!(meta.n_ops >= 1);
    }
}
