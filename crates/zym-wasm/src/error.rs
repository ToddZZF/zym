//! Clean `JsError` mapping for every engine failure.
//!
//! JavaScript has one `Error` class, so the Python binding's three exception
//! classes collapse into a single `JsError`. Every message is prefixed with a
//! stable category so callers can distinguish a parse problem from an engine
//! limitation without parsing the prose:
//!
//! * `parse error: ...`   — unparsable infix / LaTeX text;
//! * `invalid argument:` — a well-formed request with invalid arguments
//!   (shape mismatch, foreign context, missing bound, ...);
//! * `engine error: ...` — an internal JIT/Gröbner/linalg failure.

use wasm_bindgen::JsError;

/// Crate-wide result alias: every exported entry point returns `JsError`.
pub(crate) type Result<T> = std::result::Result<T, JsError>;

/// Builds a `JsError` with `invalid argument: ` context.
#[inline]
pub(crate) fn invalid(msg: impl Into<String>) -> JsError {
    JsError::new(&format!("invalid argument: {}", msg.into()))
}

/// Builds a `JsError` from an already categorised message.
#[inline]
pub(crate) fn err(msg: impl Into<String>) -> JsError {
    JsError::new(&msg.into())
}

/// Maps a JIT failure. Argument-shape problems are reported as invalid
/// arguments; anything else is an engine failure.
pub(crate) fn from_jit(e: zym_jit::JitError) -> JsError {
    use zym_jit::JitError as J;
    let category = match &e {
        J::InputMismatch { .. }
        | J::ParamMismatch { .. }
        | J::OutputMismatch { .. }
        | J::ColumnLength { .. }
        | J::ScratchTooSmall { .. }
        | J::NoOutputs
        | J::DuplicateInput(_)
        | J::MissingInput(_)
        | J::MissingOutput(_)
        | J::NotLowered(_)
        | J::InexactConstant { .. }
        | J::NonInvertibleConstant(_)
        | J::OutOfRange(_) => "invalid argument",
        _ => "engine error",
    };
    JsError::new(&format!("{category}: {}", e))
}

/// Maps a parser failure.
pub(crate) fn from_parse(e: zym_syntax::ParseError) -> JsError {
    JsError::new(&format!("parse error: {e}"))
}

/// Maps a Gröbner failure.
#[cfg(feature = "groebner")]
pub(crate) fn from_groebner(e: zym_groebner::GroebnerError) -> JsError {
    JsError::new(&format!("invalid argument: groebner: {e:?}"))
}

/// Maps an integer-matrix form failure.
pub(crate) fn from_int_forms(e: zym_linalg::IntFormsError) -> JsError {
    JsError::new(&format!("invalid argument: integer matrix form: {e:?}"))
}

/// `expected a ZymExpr` style type error for a named argument.
pub(crate) fn expect_expr(what: &str) -> JsError {
    invalid(format!("{what} must be a ZymExpr"))
}
