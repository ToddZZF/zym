//! Rust error → Python exception mapping.
//!
//! Every engine error surfaces as one of three exception types:
//!
//! * `ValueError`  — the request was well-formed but the arguments/input are
//!   semantically invalid (bad shape, unparsable text, non-polynomial input,
//!   singular matrix, ...);
//! * `TypeError`   — an argument has the wrong Python type;
//! * `RuntimeError`— an internal engine failure or an unsupported construct.

use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::PyErr;

/// Builds a `ValueError`.
#[inline]
pub fn value(msg: impl Into<String>) -> PyErr {
    PyValueError::new_err(msg.into())
}

/// Builds a `TypeError`.
#[inline]
pub fn type_err(msg: impl Into<String>) -> PyErr {
    PyTypeError::new_err(msg.into())
}

/// Builds a `RuntimeError`.
#[inline]
pub fn runtime(msg: impl Into<String>) -> PyErr {
    PyRuntimeError::new_err(msg.into())
}

/// Maps a JIT failure: argument mismatches are `ValueError`, unsupported or
/// internal states are `RuntimeError`.
pub fn from_jit(e: zym_jit::JitError) -> PyErr {
    use zym_jit::JitError as J;
    match &e {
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
        | J::OutOfRange(_) => value(e.to_string()),
        _ => runtime(e.to_string()),
    }
}

/// Maps a parse failure to `ValueError` (a syntax problem, not a type error).
pub fn from_parse(e: zym_syntax::ParseError) -> PyErr {
    value(e.to_string())
}

/// Maps a Gröbner failure to `ValueError`.
pub fn from_groebner(e: zym_groebner::GroebnerError) -> PyErr {
    value(format!("groebner: {e:?}"))
}

/// Maps an integer-form failure to `ValueError`.
pub fn from_int_forms(e: zym_linalg::IntFormsError) -> PyErr {
    value(format!("integer matrix form: {e:?}"))
}

/// Converts `pyo3`'s extraction failures on our own arguments into a clearer
/// `TypeError`.
pub fn expect_expr(what: &str) -> PyErr {
    type_err(format!("{what} must be a zym.Expr"))
}
