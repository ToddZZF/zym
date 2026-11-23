//! Explicit-stack DAG traversals.
//!
//! Every traversal in Zym uses a heap-allocated `Vec<Frame>`; no recursive
//! system-stack walk is allowed. Iterators enforce a configurable depth limit
//! (`MAX_EXPR_DEPTH` by default) and report `VisitError::DepthLimitExceeded`
//! instead of overflowing the stack.
//!
//! `Op::Ext` nodes need no special case here: composite extensions expose
//! their children through [`Arena::children_of`] (backed by
//! `ExtNode::first_child`), while extension leaves have no children. The
//! iterators therefore visit extension subtrees exactly like ordinary nodes.

use crate::arena::Arena;
use crate::node::ExprId;

pub const MAX_EXPR_DEPTH: u32 = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisitError {
    DepthLimitExceeded { limit: u32 },
}

#[derive(Debug)]
struct PreFrame {
    id: ExprId,
    depth: u32,
}

/// Pre-order iterator over a DAG, yielding `(ExprId, depth)`.
pub struct PreOrderIter<'a> {
    arena: &'a Arena,
    stack: Vec<PreFrame>,
    limit: u32,
    failed: bool,
}

impl<'a> PreOrderIter<'a> {
    fn new(arena: &'a Arena, root: ExprId, limit: u32) -> Self {
        Self {
            arena,
            stack: vec![PreFrame { id: root, depth: 0 }],
            limit,
            failed: false,
        }
    }
}

impl Iterator for PreOrderIter<'_> {
    type Item = Result<(ExprId, u32), VisitError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed {
            return None;
        }
        let frame = self.stack.pop()?;
        if frame.depth > self.limit {
            self.failed = true;
            return Some(Err(VisitError::DepthLimitExceeded { limit: self.limit }));
        }
        let children = self.arena.children_of(frame.id);
        for &c in children.iter().rev() {
            self.stack.push(PreFrame {
                id: c,
                depth: frame.depth + 1,
            });
        }
        Some(Ok((frame.id, frame.depth)))
    }
}

#[derive(Debug)]
struct PostFrame {
    id: ExprId,
    next_child: usize,
    depth: u32,
}

/// Post-order iterator over a DAG, yielding children before parents. Shared
/// subexpressions are yielded once per occurrence path.
pub struct PostOrderIter<'a> {
    arena: &'a Arena,
    stack: Vec<PostFrame>,
    limit: u32,
    failed: bool,
}

impl<'a> PostOrderIter<'a> {
    fn new(arena: &'a Arena, root: ExprId, limit: u32) -> Self {
        Self {
            arena,
            stack: vec![PostFrame {
                id: root,
                next_child: 0,
                depth: 0,
            }],
            limit,
            failed: false,
        }
    }
}

impl Iterator for PostOrderIter<'_> {
    type Item = Result<(ExprId, u32), VisitError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed {
            return None;
        }
        loop {
            let top = self.stack.last_mut()?;
            if top.depth > self.limit {
                self.failed = true;
                return Some(Err(VisitError::DepthLimitExceeded { limit: self.limit }));
            }
            let id = top.id;
            let idx = top.next_child;
            let depth = top.depth;
            let child = {
                let children = self.arena.children_of(id);
                if idx < children.len() {
                    Some(children[idx])
                } else {
                    None
                }
            };
            match child {
                Some(c) => {
                    self.stack.last_mut().unwrap().next_child += 1;
                    self.stack.push(PostFrame {
                        id: c,
                        next_child: 0,
                        depth: depth + 1,
                    });
                }
                None => {
                    self.stack.pop();
                    return Some(Ok((id, depth)));
                }
            }
        }
    }
}

/// SymPy-style `count_ops` cost of the subtree rooted at `root`.
///
/// The per-node weights are computed once in [`Arena::compute_meta`] and
/// aggregated into [`NodeMeta::n_ops`](crate::NodeMeta::n_ops); this helper
/// simply reads the root's aggregate so there is exactly one implementation of
/// the SymPy rules in the crate.
#[inline]
pub fn count_ops(arena: &Arena, root: ExprId) -> u32 {
    arena.meta(root).n_ops as u32
}

impl Arena {
    pub fn pre_order(&self, root: ExprId) -> PreOrderIter<'_> {
        PreOrderIter::new(self, root, MAX_EXPR_DEPTH)
    }

    pub fn pre_order_limited(&self, root: ExprId, limit: u32) -> PreOrderIter<'_> {
        PreOrderIter::new(self, root, limit)
    }

    pub fn post_order(&self, root: ExprId) -> PostOrderIter<'_> {
        PostOrderIter::new(self, root, MAX_EXPR_DEPTH)
    }

    pub fn post_order_limited(&self, root: ExprId, limit: u32) -> PostOrderIter<'_> {
        PostOrderIter::new(self, root, limit)
    }

    pub fn count_ops(&self, root: ExprId) -> u32 {
        count_ops(self, root)
    }

    /// Maximum depth of the DAG rooted at `root`, computed iteratively.
    pub fn expr_depth(&self, root: ExprId) -> u32 {
        let mut max_depth = 0;
        for item in self.pre_order(root) {
            match item {
                Ok((_, d)) => max_depth = max_depth.max(d),
                Err(_) => return u32::MAX,
            }
        }
        max_depth
    }
}
