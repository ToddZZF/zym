//! Fu trigonometric simplification and the `trigsimp`/`simplify` front ends.

pub mod fu;
pub mod trigsimp;

pub use fu::{fu, fu_with, FuDb, FuRuleIds};
pub use trigsimp::{simplify, trigsimp, FAST_PATTERN_COUNT, SIMPLIFY_RATIO};
