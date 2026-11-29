//! Iterative associative-commutative pattern matcher (Symbolica style).
//!
//! * patterns are a small tree with wildcards (`Wild(u16, WildRestriction)`);
//! * `Add`/`Mul` matching is a multi-set search over the canonical operand list
//!   using a heap `SubSliceIterator` for wildcard groups and an explicit
//!   backtracking stack (`MatchStack` with `Checkpoint` truncation);
//! * nesting of AC sub-patterns is bounded by [`MAX_AC_DEPTH`];
//! * every attempt consumes from a configurable step budget
//!   ([`DEFAULT_MAX_STEPS`]), guaranteeing bounded worst-case latency.
//!
//! No expression traversal in this module recurses on the call stack: the
//! deterministic structural matcher and the bottom-up `replace_all` rewriter
//! both use `Vec<Frame>` work stacks. Only nested AC sub-patterns re-enter the
//! matcher, at most `MAX_AC_DEPTH = 6` levels deep.

use hashbrown::HashMap;
use zym_core::{Arena, ExprId, ExtKind, FeatFlags, FunKind, Op, RegionKind, SymbolId};

use crate::discr_net::NodeKinds;

/// Hard cap on nested AC-subpattern matching.
pub const MAX_AC_DEPTH: u8 = 6;

/// Default backtracking step budget per top-level match.
pub const DEFAULT_MAX_STEPS: usize = 4096;

/// Maximum number of distinct wildcard slots a compatibility bitmask tracks.
pub const MAX_WILD_SLOTS: usize = 64;

/// Restriction applied to a wildcard binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WildRestriction {
    /// Any expression.
    Any,
    /// An exact numeric constant (`Int`/`Rat`).
    Constant,
    /// An exact integer constant.
    Integer,
    /// A positive numeric constant.
    Positive,
    /// An expression that does not contain `SymbolId`.
    FreeOf(SymbolId),
}

/// Pattern tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pattern {
    Wild(u16, WildRestriction),
    Literal(ExprId),
    Add(Vec<Pattern>),
    Mul(Vec<Pattern>),
    Pow(Box<Pattern>, Box<Pattern>),
    Fun(FunKind, Vec<Pattern>),
}

impl Pattern {
    pub fn wild(slot: u16) -> Self {
        Self::Wild(slot, WildRestriction::Any)
    }

    pub fn wild_with(slot: u16, restriction: WildRestriction) -> Self {
        Self::Wild(slot, restriction)
    }

    pub fn lit(id: ExprId) -> Self {
        Self::Literal(id)
    }

    pub fn add(terms: Vec<Pattern>) -> Self {
        Self::Add(terms)
    }

    pub fn mul(factors: Vec<Pattern>) -> Self {
        Self::Mul(factors)
    }

    pub fn pow(base: Pattern, exp: Pattern) -> Self {
        Self::Pow(Box::new(base), Box::new(exp))
    }

    pub fn fun(kind: FunKind, args: Vec<Pattern>) -> Self {
        Self::Fun(kind, args)
    }
}

/// One entry of the matching log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchStackEntry {
    /// Marks a point the binding list can be truncated to.
    Checkpoint(usize),
    /// A committed wildcard binding.
    Bind(u16, ExprId),
}

/// Opaque backtracking marker returned by [`MatchStack::checkpoint`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkpoint(usize);

/// Binding log with truncation-based backtracking (no recursion).
#[derive(Clone, Debug, Default)]
pub struct MatchStack {
    entries: Vec<MatchStackEntry>,
    binds: Vec<(u16, ExprId)>,
}

impl MatchStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.binds.clear();
    }

    /// Records a checkpoint and returns a marker for [`Self::rollback`].
    pub fn checkpoint(&mut self) -> Checkpoint {
        let cp = Checkpoint(self.entries.len());
        self.entries
            .push(MatchStackEntry::Checkpoint(self.binds.len()));
        cp
    }

    /// Truncates every binding committed after `cp`.
    pub fn rollback(&mut self, cp: Checkpoint) {
        let mark = match self.entries.get(cp.0) {
            Some(MatchStackEntry::Checkpoint(m)) => *m,
            _ => 0,
        };
        self.entries.truncate(cp.0);
        self.binds.truncate(mark);
    }

    /// Commits a binding (the caller has already checked restrictions).
    pub fn push_bind(&mut self, slot: u16, expr: ExprId) {
        self.entries.push(MatchStackEntry::Bind(slot, expr));
        self.binds.push((slot, expr));
    }

    pub fn get(&self, slot: u16) -> Option<ExprId> {
        self.binds
            .iter()
            .rev()
            .find_map(|&(s, e)| if s == slot { Some(e) } else { None })
    }

    pub fn bindings(&self) -> &[(u16, ExprId)] {
        &self.binds
    }

    pub fn entries(&self) -> &[MatchStackEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.binds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.binds.is_empty()
    }
}

/// Enumerates contiguous unused sub-slices of an operand list.
///
/// Used to hand a wildcard group to a single wildcard while keeping the search
/// polynomial in the operand count. `min_left` reserves at least that many
/// unused operands for the remaining wildcards.
pub struct SubSliceIterator<'a> {
    terms: &'a [ExprId],
    used: &'a [bool],
    start: usize,
    len: usize,
    total_unused: usize,
    min_left: usize,
    done: bool,
}

impl<'a> SubSliceIterator<'a> {
    pub fn new(terms: &'a [ExprId], used: &'a [bool], min_left: usize) -> Self {
        let total_unused = used.iter().filter(|&&u| !u).count();
        Self {
            terms,
            used,
            start: 0,
            len: 0,
            total_unused,
            min_left,
            done: false,
        }
    }
}

impl Iterator for SubSliceIterator<'_> {
    /// `(start, end)` of a contiguous unused group.
    type Item = (usize, usize);

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let n = self.terms.len();
        loop {
            if self.start >= n {
                self.done = true;
                return None;
            }
            if self.len == 0 {
                if self.used[self.start] {
                    self.start += 1;
                    continue;
                }
                self.len = 1;
            } else if self.start + self.len >= n || self.used[self.start + self.len] {
                self.start += 1;
                self.len = 0;
                continue;
            } else {
                self.len += 1;
            }
            if self.total_unused >= self.len + self.min_left {
                return Some((self.start, self.start + self.len));
            }
        }
    }
}

/// Content equality across arena regions.
pub fn expr_eq(arena: &Arena, a: ExprId, b: ExprId) -> bool {
    if a == b {
        return true;
    }
    if arena.meta(a).hash64 != arena.meta(b).hash64 {
        return false;
    }
    arena.cmp_canonical(a, b) == std::cmp::Ordering::Equal
}

fn region_of(id: ExprId) -> RegionKind {
    if id.is_scratch() {
        RegionKind::Scratch
    } else {
        RegionKind::Base
    }
}

/// Numeric positive test used by `WildRestriction::Positive`.
pub fn is_positive_const(arena: &Arena, id: ExprId) -> bool {
    arena
        .coeff_of(id)
        .map(|c| arena.coeff_is_positive(region_of(id), c))
        .unwrap_or(false)
}

/// Explicit-stack `free_of` scan.
pub fn free_of(arena: &Arena, root: ExprId, sym: SymbolId) -> bool {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let node = arena.node(id);
        if node.op() == Op::Sym && node.payload == sym.0 {
            return false;
        }
        if !node.is_leaf() {
            for &c in arena.children_of(id) {
                stack.push(c);
            }
        }
    }
    true
}

fn tick_budget(steps: &mut usize, max_steps: usize) -> bool {
    if *steps >= max_steps {
        return false;
    }
    *steps += 1;
    true
}

/// The matcher. One instance owns a binding log and a step budget.
pub struct AcMatcher<'a> {
    pub arena: &'a Arena,
    pub max_steps: usize,
    pub max_ac_depth: u8,
    steps: usize,
    binds: MatchStack,
}

impl<'a> AcMatcher<'a> {
    pub fn new(arena: &'a Arena) -> Self {
        Self {
            arena,
            max_steps: DEFAULT_MAX_STEPS,
            max_ac_depth: MAX_AC_DEPTH,
            steps: 0,
            binds: MatchStack::new(),
        }
    }

    pub fn with_budget(arena: &'a Arena, max_steps: usize) -> Self {
        Self {
            max_steps,
            ..Self::new(arena)
        }
    }

    pub fn steps_used(&self) -> usize {
        self.steps
    }

    pub fn bindings(&self) -> &[(u16, ExprId)] {
        self.binds.bindings()
    }

    /// Matches `pattern` against `subject`, returning the bindings on success.
    pub fn match_pattern(
        &mut self,
        pattern: &Pattern,
        subject: ExprId,
    ) -> Option<&[(u16, ExprId)]> {
        self.steps = 0;
        self.binds.clear();
        if self.match_single(pattern, subject, 0) {
            Some(self.binds.bindings())
        } else {
            None
        }
    }

    /// Matches and returns an owned binding vector.
    pub fn match_pattern_owned(
        &mut self,
        pattern: &Pattern,
        subject: ExprId,
    ) -> Option<Vec<(u16, ExprId)>> {
        self.match_pattern(pattern, subject).map(|b| b.to_vec())
    }

    fn tick(&mut self) -> bool {
        tick_budget(&mut self.steps, self.max_steps)
    }

    fn bind_checked(&mut self, slot: u16, expr: ExprId, restriction: &WildRestriction) -> bool {
        if (slot as usize) >= MAX_WILD_SLOTS {
            return false;
        }
        if let Some(prev) = self.binds.get(slot) {
            return expr_eq(self.arena, prev, expr);
        }
        if !self.check_restriction(restriction, expr) {
            return false;
        }
        self.binds.push_bind(slot, expr);
        true
    }

    fn check_restriction(&self, restriction: &WildRestriction, expr: ExprId) -> bool {
        match restriction {
            WildRestriction::Any => true,
            WildRestriction::Constant => self.arena.coeff_of(expr).is_some(),
            WildRestriction::Integer => self
                .arena
                .coeff_of(expr)
                .map(|c| self.arena.coeff_is_integer(region_of(expr), c))
                .unwrap_or(false),
            WildRestriction::Positive => is_positive_const(self.arena, expr),
            WildRestriction::FreeOf(sym) => free_of(self.arena, expr, *sym),
        }
    }

    /// Deterministic (non-searching) structural match, driven by a heap task
    /// stack. AC sub-patterns re-enter [`Self::match_ac`] at most
    /// `max_ac_depth` levels deep.
    fn match_single(&mut self, pattern: &Pattern, subject: ExprId, depth: u8) -> bool {
        let mut tasks: Vec<(&Pattern, ExprId)> = vec![(pattern, subject)];
        while let Some((pat, subj)) = tasks.pop() {
            if !self.tick() {
                return false;
            }
            match pat {
                Pattern::Wild(slot, restriction) => {
                    if !self.bind_checked(*slot, subj, restriction) {
                        return false;
                    }
                }
                Pattern::Literal(id) => {
                    if !expr_eq(self.arena, *id, subj) {
                        return false;
                    }
                }
                Pattern::Pow(pb, pe) => {
                    if self.arena.op(subj) != Op::Pow {
                        return false;
                    }
                    let ch = self.arena.children_of(subj);
                    if ch.len() != 2 {
                        return false;
                    }
                    tasks.push((pe, ch[1]));
                    tasks.push((pb, ch[0]));
                }
                Pattern::Fun(kind, args) => {
                    if self.arena.op(subj) != Op::Fun || self.arena.fun_kind(subj) != Some(*kind) {
                        return false;
                    }
                    let ch = self.arena.children_of(subj);
                    if ch.len() != args.len() {
                        return false;
                    }
                    for (a, &c) in args.iter().zip(ch.iter()).rev() {
                        tasks.push((a, c));
                    }
                }
                Pattern::Add(items) => {
                    if self.arena.op(subj) != Op::Add || depth >= self.max_ac_depth {
                        return false;
                    }
                    if !self.match_ac(items, subj, depth + 1, Op::Add) {
                        return false;
                    }
                }
                Pattern::Mul(items) => {
                    if self.arena.op(subj) != Op::Mul || depth >= self.max_ac_depth {
                        return false;
                    }
                    if !self.match_ac(items, subj, depth + 1, Op::Mul) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Flattens same-op AC pattern elements, mirroring canonical `Add`/`Mul`
    /// flattening of the subject.
    fn flatten_ac(items: &[Pattern], op: Op, out: &mut Vec<Pattern>) -> bool {
        for item in items {
            match (op, item) {
                (Op::Add, Pattern::Add(inner)) => {
                    if inner.len() > 1024 {
                        return false;
                    }
                    Self::flatten_ac(inner, op, out);
                }
                (Op::Mul, Pattern::Mul(inner)) => {
                    if inner.len() > 1024 {
                        return false;
                    }
                    Self::flatten_ac(inner, op, out);
                }
                _ => out.push(item.clone()),
            }
        }
        true
    }

    /// Compatibility bitmask: `bit i` of `flags[i / 64]` is set when wildcard
    /// slot `i` can possibly match somewhere inside `subject`. `FreeOf`
    /// restrictions are checked once per AC node rather than once per group.
    fn compatibility_mask(&self, pats: &[Pattern], subject: ExprId) -> Vec<u64> {
        let mut mask = vec![0u64; MAX_WILD_SLOTS.div_ceil(64)];
        let kinds = NodeKinds::of_subtree(self.arena, subject);
        let has_sym = kinds.contains(NodeKinds::SYM);
        // A numeric wildcard can only bind an operand that is itself a
        // numeric constant (a combined group of constants folds into one).
        let mut has_const_operand = false;
        let mut has_positive_operand = false;
        for &c in self.arena.children_of(subject) {
            if self.arena.coeff_of(c).is_some() {
                has_const_operand = true;
                if is_positive_const(self.arena, c) {
                    has_positive_operand = true;
                }
            }
        }
        let mut visit = vec![pats];
        let mut stack: Vec<&Pattern> = Vec::new();
        while let Some(list) = visit.pop() {
            for p in list {
                stack.push(p);
            }
            while let Some(p) = stack.pop() {
                match p {
                    Pattern::Wild(slot, restriction) => {
                        let idx = *slot as usize;
                        if idx >= MAX_WILD_SLOTS {
                            continue;
                        }
                        let ok = match restriction {
                            WildRestriction::Any => true,
                            WildRestriction::Constant | WildRestriction::Integer => {
                                has_const_operand || !has_sym
                            }
                            WildRestriction::Positive => has_positive_operand || !has_sym,
                            WildRestriction::FreeOf(sym) => self
                                .arena
                                .children_of(subject)
                                .iter()
                                .any(|&c| free_of(self.arena, c, *sym)),
                        };
                        if ok {
                            mask[idx / 64] |= 1u64 << (idx % 64);
                        }
                    }
                    Pattern::Add(inner) | Pattern::Mul(inner) => visit.push(inner),
                    Pattern::Pow(b, e) => {
                        stack.push(b);
                        stack.push(e);
                    }
                    Pattern::Fun(_, args) => {
                        for a in args {
                            stack.push(a);
                        }
                    }
                    Pattern::Literal(_) => {}
                }
            }
        }
        mask
    }

    fn wild_allowed(compat: &[u64], slot: u16, restriction: &WildRestriction) -> bool {
        // `Any` needs no compatibility bit; restricted slots must be set.
        if matches!(restriction, WildRestriction::Any) {
            return true;
        }
        let idx = slot as usize;
        idx < MAX_WILD_SLOTS && (compat[idx / 64] & (1u64 << (idx % 64))) != 0
    }

    /// AC multi-set matching with checkpoint backtracking.
    ///
    /// Fixed patterns each consume one operand (searched in operand order);
    /// wildcards then partition the remaining operands into contiguous groups.
    fn match_ac(&mut self, items: &[Pattern], subject: ExprId, depth: u8, op: Op) -> bool {
        if depth > self.max_ac_depth {
            return false;
        }
        let mut flat: Vec<Pattern> = Vec::with_capacity(items.len());
        if !Self::flatten_ac(items, op, &mut flat) {
            return false;
        }

        let subj: Vec<ExprId> = self.arena.children_of(subject).to_vec();
        let n = subj.len();
        let compat = self.compatibility_mask(&flat, subject);

        let mut singles: Vec<&Pattern> = Vec::new();
        let mut wilds: Vec<(u16, WildRestriction)> = Vec::new();
        for p in &flat {
            match p {
                Pattern::Wild(slot, restriction) => {
                    if !Self::wild_allowed(&compat, *slot, restriction) {
                        return false;
                    }
                    wilds.push((*slot, *restriction));
                }
                other => singles.push(other),
            }
        }
        if singles.len() > n {
            return false;
        }
        if wilds.is_empty() && singles.len() != n {
            return false;
        }

        let used_flag = vec![false; n];
        let mut used = used_flag;
        let mut chosen = vec![usize::MAX; singles.len()];
        let mut marks: Vec<Checkpoint> = vec![Checkpoint(0); singles.len()];
        let mut si = 0usize;
        let mut cursor = 0usize;

        loop {
            if si == singles.len() {
                let done = if wilds.is_empty() {
                    used.iter().all(|&u| u)
                } else {
                    self.assign_wilds(&subj, &used, &wilds, &compat, op)
                };
                if done {
                    return true;
                }
                if si == 0 {
                    return false;
                }
                si -= 1;
                cursor = chosen[si] + 1;
                used[chosen[si]] = false;
                self.binds.rollback(marks[si]);
                continue;
            }

            let mut placed = false;
            while cursor < n {
                if !used[cursor] {
                    if !self.tick() {
                        return false;
                    }
                    let cp = self.binds.checkpoint();
                    if self.match_single(singles[si], subj[cursor], depth) {
                        used[cursor] = true;
                        chosen[si] = cursor;
                        marks[si] = cp;
                        si += 1;
                        cursor = 0;
                        placed = true;
                        break;
                    }
                    self.binds.rollback(cp);
                }
                cursor += 1;
            }

            if placed {
                continue;
            }

            if si == 0 {
                return false;
            }
            si -= 1;
            cursor = chosen[si] + 1;
            used[chosen[si]] = false;
            self.binds.rollback(marks[si]);
        }
    }

    fn assign_wilds(
        &mut self,
        subj: &[ExprId],
        used: &[bool],
        wilds: &[(u16, WildRestriction)],
        compat: &[u64],
        op: Op,
    ) -> bool {
        let w = wilds.len();
        if w == 0 {
            return used.iter().all(|&u| u);
        }
        let rem: Vec<usize> = (0..subj.len()).filter(|&i| !used[i]).collect();
        let r = rem.len();
        if r < w {
            return false;
        }
        if w == 1 {
            // A single wildcard must consume every remaining operand.
            let (slot, restriction) = wilds[0];
            if !Self::wild_allowed(compat, slot, &restriction) || !self.tick() {
                return false;
            }
            return self.bind_group(subj, &rem, slot, &restriction, op);
        }

        // First wildcard: enumerate contiguous sub-slices of the compacted
        // remaining operand list (Symbolica's `SubSliceIterator`).
        let compact: Vec<ExprId> = rem.iter().map(|&i| subj[i]).collect();
        let cused = vec![false; compact.len()];
        for (s, e) in SubSliceIterator::new(&compact, &cused, w - 1) {
            if !self.tick() {
                return false;
            }
            let cp = self.binds.checkpoint();
            let (slot0, restriction0) = wilds[0];
            if Self::wild_allowed(compat, slot0, &restriction0)
                && self.bind_group(subj, &rem[s..e], slot0, &restriction0, op)
            {
                // Partition the rest into the remaining w-1 contiguous groups.
                let rest: Vec<usize> = (0..s).chain(e..r).collect();
                if rest.len() >= w - 1 {
                    let mut cuts: Vec<usize> = (1..(w - 1)).collect();
                    loop {
                        if !self.tick() {
                            return false;
                        }
                        let cp2 = self.binds.checkpoint();
                        let mut ok = true;
                        let mut start = 0usize;
                        for wi in 1..w {
                            let end = if wi + 1 == w {
                                rest.len()
                            } else {
                                cuts[wi - 1]
                            };
                            let (slot, restriction) = wilds[wi];
                            if !Self::wild_allowed(compat, slot, &restriction)
                                || !self.bind_group(subj, &rest[start..end], slot, &restriction, op)
                            {
                                ok = false;
                                break;
                            }
                            start = end;
                        }
                        if ok {
                            return true;
                        }
                        self.binds.rollback(cp2);
                        if !next_composition(&mut cuts, rest.len()) {
                            break;
                        }
                    }
                }
            }
            self.binds.rollback(cp);
        }
        false
    }

    fn bind_group(
        &mut self,
        subj: &[ExprId],
        group: &[usize],
        slot: u16,
        restriction: &WildRestriction,
        op: Op,
    ) -> bool {
        if group.is_empty() {
            return false;
        }
        let expr = if group.len() == 1 {
            subj[group[0]]
        } else {
            let ids: Vec<ExprId> = group.iter().map(|&i| subj[i]).collect();
            match op {
                Op::Add => self.arena.add(RegionKind::Scratch, &ids),
                Op::Mul => self.arena.mul(RegionKind::Scratch, &ids),
                _ => return false,
            }
        };
        self.bind_checked(slot, expr, restriction)
    }
}

/// Advances `cuts` (strictly increasing group ends in `1..r`) to the next
/// composition of `r` into `cuts.len() + 1` positive parts.
fn next_composition(cuts: &mut [usize], r: usize) -> bool {
    let k = cuts.len();
    if k == 0 {
        return false;
    }
    let mut i = k;
    loop {
        if i == 0 {
            return false;
        }
        i -= 1;
        let max_val = r - (k - i);
        if cuts[i] < max_val {
            cuts[i] += 1;
            for j in i + 1..k {
                cuts[j] = cuts[j - 1] + 1;
            }
            return true;
        }
    }
}

/// Convenience wrapper over [`AcMatcher`].
pub fn match_pattern(
    arena: &Arena,
    pattern: &Pattern,
    subject: ExprId,
    max_steps: usize,
) -> Option<Vec<(u16, ExprId)>> {
    let mut matcher = AcMatcher::with_budget(arena, max_steps);
    matcher.match_pattern_owned(pattern, subject)
}

/// Rebuilds `id` with new children from `memo`, returning the canonical
/// replacement. Unchanged subtrees return the original id.
fn rebuild_with_memo(
    arena: &Arena,
    region: RegionKind,
    id: ExprId,
    memo: &HashMap<ExprId, ExprId>,
) -> ExprId {
    let node = arena.node(id);
    if node.is_leaf() {
        return id;
    }
    let children = arena.children_of(id);
    // Most nodes are unchanged by a single-term rule; scan before allocating
    // the replacement child vector.
    let mut changed = false;
    for &c in children {
        if let Some(&nc) = memo.get(&c) {
            if nc != c {
                changed = true;
                break;
            }
        }
    }
    if !changed {
        return id;
    }
    let new_children: Vec<ExprId> = children
        .iter()
        .map(|&c| memo.get(&c).copied().unwrap_or(c))
        .collect();
    match node.op() {
        Op::Add => arena.add(region, &new_children),
        Op::Mul => arena.mul(region, &new_children),
        Op::Pow => {
            if new_children.len() == 2 {
                crate::engine::try_pow(arena, region, new_children[0], new_children[1])
                    .unwrap_or(id)
            } else {
                id
            }
        }
        Op::Fun => match arena.fun_kind(id) {
            Some(kind) => arena.intern_fun(region, kind, &new_children),
            None => match arena.fun_custom_symbol(id) {
                // `new_children` came from `children_of`, i.e. the logical
                // `[args...]` view; physical storage adds the function symbol.
                Some(sym) => arena.intern_custom_fun(region, sym, &new_children),
                None => id,
            },
        },
        Op::Ext => match arena.ext_of(id) {
            Some(ext)
                if ext.kind == ExtKind::Parallel
                    && ext.aux_u64() == 0
                    && new_children.len() >= 2 =>
            {
                arena.parallel(region, &new_children)
            }
            Some(ext) if new_children.len() == children.len() => {
                arena.intern_ext(region, ext, &new_children)
            }
            _ => id,
        },
        _ => id,
    }
}

/// `O(1)` precomputed gate for a `replace_all` pattern.
///
/// A pattern can only match at (or below) a node whose head, aggregated
/// features and operation count are compatible. Computing this once lets the
/// bottom-up traversal discard whole subtrees without allocating matcher
/// state: the miss case for `sin(x_)^2` over a `cos`-only sum becomes one
/// feature-mask test at the root.
struct PatternGate {
    head: Option<(Op, Option<FunKind>)>,
    req_feat_mask: u32,
    min_ops: u16,
}

impl PatternGate {
    fn of(arena: &Arena, pattern: &Pattern) -> Self {
        fn walk(
            pattern: &Pattern,
            arena: &Arena,
            feat: &mut u32,
            ops: &mut u16,
        ) -> Option<(Op, Option<FunKind>)> {
            match pattern {
                Pattern::Wild(..) => None,
                Pattern::Literal(id) => {
                    *feat |= arena.meta(*id).feat_mask;
                    *ops = ops.saturating_add(arena.meta(*id).n_ops);
                    Some(head_of_literal(arena, *id))
                }
                Pattern::Add(parts) => {
                    *feat |= FeatFlags::HAS_ADD;
                    *ops = ops.saturating_add(1);
                    for p in parts {
                        walk(p, arena, feat, ops);
                    }
                    Some((Op::Add, None))
                }
                Pattern::Mul(parts) => {
                    *feat |= FeatFlags::HAS_MUL;
                    *ops = ops.saturating_add(1);
                    for p in parts {
                        walk(p, arena, feat, ops);
                    }
                    Some((Op::Mul, None))
                }
                Pattern::Pow(base, exp) => {
                    *feat |= FeatFlags::HAS_POW;
                    *ops = ops.saturating_add(1);
                    walk(base, arena, feat, ops);
                    walk(exp, arena, feat, ops);
                    Some((Op::Pow, None))
                }
                Pattern::Fun(kind, args) => {
                    *feat |= FeatFlags::HAS_FUN | fun_feat(*kind);
                    *ops = ops.saturating_add(1);
                    for p in args {
                        walk(p, arena, feat, ops);
                    }
                    Some((Op::Fun, Some(*kind)))
                }
            }
        }

        let mut req_feat_mask = 0;
        let mut min_ops = 0;
        let head = walk(pattern, arena, &mut req_feat_mask, &mut min_ops);
        Self {
            head,
            req_feat_mask,
            min_ops,
        }
    }

    /// Whether a match rooted at `id` is still possible.
    #[inline]
    fn admits_node(&self, arena: &Arena, id: ExprId) -> bool {
        let meta = arena.meta(id);
        FeatFlags::has_all(meta.feat_mask, self.req_feat_mask)
            && meta.n_ops >= self.min_ops
            && self.head_matches(arena, id)
    }

    /// Whether a match can occur anywhere in the subtree rooted at `id`.
    /// This is the conservative test used to prune traversal.
    #[inline]
    fn admits_subtree(&self, arena: &Arena, id: ExprId) -> bool {
        FeatFlags::has_all(arena.meta(id).feat_mask, self.req_feat_mask)
            && arena.meta(id).n_ops >= self.min_ops
    }

    #[inline]
    fn head_matches(&self, arena: &Arena, id: ExprId) -> bool {
        let Some((op, fun)) = self.head else {
            return true;
        };
        if arena.op(id) != op {
            return false;
        }
        match fun {
            Some(expected) => arena.fun_kind(id) == Some(expected),
            None => true,
        }
    }
}

#[inline]
fn fun_feat(kind: FunKind) -> u32 {
    kind.feat_bit()
}

#[inline]
fn head_of_literal(arena: &Arena, id: ExprId) -> (Op, Option<FunKind>) {
    let op = arena.op(id);
    let fun = if op == Op::Fun {
        arena.fun_kind(id)
    } else {
        None
    };
    (op, fun)
}

/// Bottom-up "apply everywhere" rewrite: rebuilds the DAG with an explicit
/// post-order stack, matches `pattern` at every rebuilt node and replaces it
/// with `rhs_builder`. Repeats up to `max_rounds` or until a fixed point.
///
/// The pattern's head/feature/operation gate is computed once and used to
/// prune whole subtrees (`meta.feat_mask` is an `O(1)` aggregate) and to skip
/// the matcher on nodes whose head cannot match. One [`AcMatcher`] is reused
/// for the entire traversal.
///
/// Intermediate nodes are interned in `region`; the caller can run
/// [`Arena::promote_to_base`] on the final result.
pub fn replace_all<F>(
    arena: &Arena,
    region: RegionKind,
    expr: ExprId,
    pattern: &Pattern,
    rhs_builder: F,
    max_rounds: usize,
) -> ExprId
where
    F: Fn(&Arena, RegionKind, &[(u16, ExprId)]) -> ExprId,
{
    let gate = PatternGate::of(arena, pattern);
    let mut matcher = AcMatcher::with_budget(arena, DEFAULT_MAX_STEPS);
    let mut memo: HashMap<ExprId, ExprId> = HashMap::new();
    let mut stack: Vec<(ExprId, usize)> = Vec::new();
    let mut current = expr;
    for _ in 0..max_rounds {
        // A miss at the root means no node in the tree can match.
        if !gate.admits_subtree(arena, current) {
            break;
        }
        memo.clear();
        stack.clear();
        stack.push((current, 0));
        while let Some(&(id, next)) = stack.last() {
            let children = arena.children_of(id);
            if next < children.len() {
                let child = children[next];
                stack.last_mut().expect("non-empty").1 += 1;
                if child != id && !memo.contains_key(&child) && gate.admits_subtree(arena, child) {
                    stack.push((child, 0));
                }
            } else {
                stack.pop();
                let rebuilt = rebuild_with_memo(arena, region, id, &memo);
                let replaced = if gate.admits_node(arena, rebuilt) {
                    match matcher.match_pattern(pattern, rebuilt) {
                        Some(binds) => rhs_builder(arena, region, binds),
                        None => rebuilt,
                    }
                } else {
                    rebuilt
                };
                memo.insert(id, replaced);
            }
        }
        let next = memo.get(&current).copied().unwrap_or(current);
        if next == current {
            break;
        }
        current = next;
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;
    use zym_core::RegionKind as RK;

    fn setup() -> (Arena, ExprId, ExprId, ExprId) {
        let arena = Arena::new(4);
        let x = arena.intern_sym(RK::Base, arena.symbol("x"));
        let y = arena.intern_sym(RK::Base, arena.symbol("y"));
        let z = arena.intern_sym(RK::Base, arena.symbol("z"));
        (arena, x, y, z)
    }

    #[test]
    fn ac_commutative_matching() {
        let (arena, x, y, _) = setup();
        let sum = arena.add(RK::Base, &[x, y]);
        let pat = Pattern::add(vec![Pattern::wild(0), Pattern::lit(y)]);
        let binds = match_pattern(&arena, &pat, sum, 128).expect("match");
        assert_eq!(binds.len(), 1);
        assert!(expr_eq(&arena, binds[0].1, x));
    }

    #[test]
    fn ac_wildcard_partitions_remaining() {
        let (arena, x, y, z) = setup();
        let sum = arena.add(RK::Base, &[x, y, z]);
        // Two wildcards split the three terms into non-empty groups.
        let pat = Pattern::add(vec![Pattern::wild(0), Pattern::wild(1)]);
        let binds = match_pattern(&arena, &pat, sum, 512).expect("match");
        assert_eq!(binds.len(), 2);
        assert_ne!(binds[0].1, binds[1].1);
    }

    #[test]
    fn restrictions_are_enforced() {
        let (arena, x, _y, _) = setup();
        let two = arena.int(RK::Base, 2);
        let sum = arena.add(RK::Base, &[x, two]);
        let pat = Pattern::add(vec![
            Pattern::wild_with(0, WildRestriction::Integer),
            Pattern::wild(1),
        ]);
        let binds = match_pattern(&arena, &pat, sum, 128).expect("match");
        assert_eq!(binds.len(), 2);
        // The integer wildcard must have taken the constant.
        let int_bind = binds.iter().find(|(s, _)| *s == 0).unwrap().1;
        assert_eq!(int_bind, two);

        let sym_y = arena.symbol("y");
        let pat2 = Pattern::add(vec![
            Pattern::wild_with(0, WildRestriction::FreeOf(sym_y)),
            Pattern::wild(1),
        ]);
        let binds = match_pattern(&arena, &pat2, sum, 128).expect("free-of match");
        let free_bind = binds.iter().find(|(s, _)| *s == 0).unwrap().1;
        assert!(free_of(&arena, free_bind, sym_y));
    }

    #[test]
    fn budget_terminates_wide_ac_search() {
        let arena = Arena::new(2);
        let mut terms = Vec::new();
        for i in 0..200 {
            let s = arena.symbol(&format!("w{i}"));
            terms.push(arena.intern_sym(RK::Base, s));
        }
        let sum = arena.add(RK::Base, &terms);
        let pat = Pattern::add(vec![Pattern::wild(0), Pattern::wild(1), Pattern::wild(2)]);
        assert!(match_pattern(&arena, &pat, sum, 1).is_none());
    }

    #[test]
    fn replace_all_rewrites_bottom_up() {
        let (arena, x, y, _) = setup();
        let sum = arena.add(RK::Base, &[x, y]);
        let pat = Pattern::add(vec![Pattern::wild(0), Pattern::wild(1)]);
        // Replace every two-term sum by a product of its bindings.
        let out = replace_all(
            &arena,
            RK::Scratch,
            sum,
            &pat,
            |arena, region, binds| {
                let a = binds[0].1;
                let b = binds[1].1;
                arena.mul(region, &[a, b])
            },
            2,
        );
        let base = arena.promote_to_base(out);
        let expected = arena.mul(RK::Base, &[x, y]);
        assert_eq!(base, expected);
    }
}
