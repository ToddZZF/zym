//! Parser diagnostics: a structured error kind, a UTF-8 byte span and a
//! human-readable message.

use std::fmt;
use std::ops::Range;

/// Classification of a parse failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParseErrorKind {
    /// The input contained no tokens (or only whitespace/style commands).
    EmptyInput,
    /// A token appeared where the grammar did not allow it.
    UnexpectedToken,
    /// The input ended while an operand or delimiter was still expected.
    UnexpectedEof,
    /// A group, call or bracket was not closed; the span points at the opener.
    UnclosedDelimiter,
    /// The explicit nesting cap (`max_depth`) was exceeded.
    DepthExceeded,
    /// A built-in function was applied to the wrong number of arguments.
    WrongArity,
    /// The whole input parsed as an expression but tokens were left over.
    TrailingTokens,
    /// A construct that the arena cannot represent (`\pm`, `0^-1`, ...).
    Unsupported,
    /// A numeric literal could not be converted to an exact rational.
    InvalidNumber,
    /// Division by the exact constant zero.
    DivisionByZero,
    /// `a == b == c`: relations are non-associative and need parentheses.
    ChainedRelation,
    /// An extension escape carried out-of-range fields.
    InvalidExt,
}

/// A parse failure with an exact byte span into the source text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    /// UTF-8 byte range in the input that triggered the error.
    pub span: Range<usize>,
    pub message: String,
}

impl ParseError {
    pub fn new(kind: ParseErrorKind, span: Range<usize>, message: impl Into<String>) -> Self {
        Self {
            kind,
            span,
            message: message.into(),
        }
    }

    /// Error for an input that produced no tokens.
    pub fn empty(len: usize) -> Self {
        Self::new(
            ParseErrorKind::EmptyInput,
            0..len,
            "expected an expression, found empty input",
        )
    }

    /// Error for a nesting depth beyond the configured cap.
    pub fn depth_exceeded(span: Range<usize>, limit: usize) -> Self {
        Self::new(
            ParseErrorKind::DepthExceeded,
            span,
            format!("expression nesting exceeds the configured max_depth of {limit}"),
        )
    }

    #[inline]
    pub fn is_depth_exceeded(&self) -> bool {
        self.kind == ParseErrorKind::DepthExceeded
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} at bytes {}..{}: {}",
            self.kind, self.span.start, self.span.end, self.message
        )
    }
}

impl std::error::Error for ParseError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_mentions_kind_span_and_message() {
        let err = ParseError::depth_exceeded(3..9, 512);
        let text = err.to_string();
        assert!(text.contains("DepthExceeded"));
        assert!(text.contains("3..9"));
        assert!(text.contains("512"));
        assert!(err.is_depth_exceeded());
    }
}
