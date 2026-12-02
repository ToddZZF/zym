//! The unified [`ZymError`] returned by every fallible facade entry point.
//!
//! Symbolic work in the facade is deliberately *infallible* where the engine is
//! infallible (rewrites, calculus, formatting). The fallible surface is:
//!
//! * parsing (syntax errors),
//! * numeric compilation and evaluation (JIT lowering / buffer mismatches),
//! * exact linear algebra (`rref`, `solve`, `inv`, `eigenvals`),
//! * Gröbner bases and polynomial-system solving,
//! * integer matrix forms (`hnf` / `snf` / `lll`),
//! * cross-context misuse ([`ZymError::ForeignContext`]).
//!
//! ```rust
//! use zym::prelude::*;
//!
//! let ctx = Context::new();
//! let x = ctx.symbol("x");
//! let other = Context::new();
//! let y = other.symbol("y");
//! // Fallible combination across arenas reports `ForeignContext`...
//! assert_eq!(x.try_add(&y).unwrap_err(), ZymError::ForeignContext);
//! // ...and `import_expr` fixes it.
//! assert_eq!(ctx.import_expr(&y), ctx.symbol("y"));
//! ```

use std::fmt;

use zym_jit::JitError;

/// Every failure mode of the `zym` facade.
#[derive(Clone, Debug, PartialEq)]
pub enum ZymError {
    /// Two [`crate::Expr`]s (or [`crate::Matrix`]es) from different
    /// [`crate::Context`]s were combined.
    ///
    /// Copy one side across with [`crate::Context::import_expr`].
    ForeignContext,
    /// The text could not be parsed.
    Parse(String),
    /// Numeric lowering or evaluation failed.
    Jit(JitError),
    /// The Gröbner engine failed.
    Groebner(String),
    /// Integer normal-form computation failed.
    IntForms(String),
    /// A matrix/vector argument had an invalid shape.
    Shape(String),
    /// The request was well-formed but semantically invalid.
    Value(String),
    /// The arena would run out of capacity for the requested operation.
    ///
    /// Returned by long-running entry points instead of panicking inside
    /// interning when a pathological blow-up exhausts the chunked arena.
    CapacityExceeded,
    /// `eigenvals()` hit an irreducible characteristic factor of degree >= 5,
    /// which has no general closed form; use `charpoly()` instead.
    UnsupportedDegree5,
}

impl ZymError {
    /// Builds a [`ZymError::Value`] from anything printable.
    #[inline]
    pub fn value(msg: impl Into<String>) -> Self {
        Self::Value(msg.into())
    }
}

impl fmt::Display for ZymError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ForeignContext => write!(
                f,
                "expressions from different Contexts cannot be combined; \
                 copy one into the target context with `ctx.import_expr(&expr)`"
            ),
            Self::Parse(msg) => write!(f, "parse error: {msg}"),
            Self::Jit(e) => write!(f, "numeric evaluation error: {e}"),
            Self::Groebner(msg) => write!(f, "groebner: {msg}"),
            Self::IntForms(msg) => write!(f, "integer matrix form: {msg}"),
            Self::Shape(msg) => write!(f, "shape mismatch: {msg}"),
            Self::Value(msg) => write!(f, "{msg}"),
            Self::CapacityExceeded => write!(
                f,
                "expression arena capacity exceeded; the operation was aborted \
                 instead of panicking"
            ),
            Self::UnsupportedDegree5 => write!(
                f,
                "irreducible characteristic factor of degree >= 5; \
                 use charpoly() instead of eigenvals()"
            ),
        }
    }
}

impl std::error::Error for ZymError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Jit(e) => Some(e),
            _ => None,
        }
    }
}

impl From<JitError> for ZymError {
    #[inline]
    fn from(e: JitError) -> Self {
        Self::Jit(e)
    }
}

impl From<zym_syntax::ParseError> for ZymError {
    #[inline]
    fn from(e: zym_syntax::ParseError) -> Self {
        Self::Parse(e.to_string())
    }
}

impl From<zym_groebner::GroebnerError> for ZymError {
    #[inline]
    fn from(e: zym_groebner::GroebnerError) -> Self {
        Self::Groebner(format!("{e:?}"))
    }
}

impl From<zym_linalg::IntFormsError> for ZymError {
    #[inline]
    fn from(e: zym_linalg::IntFormsError) -> Self {
        Self::IntForms(format!("{e:?}"))
    }
}
