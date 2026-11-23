//! Feature-gated native-codegen stub (`cranelift` feature).
//!
//! The Cranelift crates are not part of this workspace's offline registry
//! cache, so the feature deliberately links no new dependencies. The stub keeps
//! the tier plumbing in place and reports the backend as unavailable instead of
//! breaking offline builds.

use crate::{FlatProgram, JitError};

/// Whether a real Cranelift backend is linked into this build.
pub const AVAILABLE: bool = false;

/// Attempts to compile a program to native code.
///
/// Always returns [`JitError::UnsupportedOp`] until the optional Cranelift
/// dependency is wired in; callers keep falling back to Tier 0/1/2.
pub fn compile_native(_program: &FlatProgram) -> Result<(), JitError> {
    Err(JitError::UnsupportedOp {
        op: "cranelift backend is not linked (feature stub)",
    })
}
