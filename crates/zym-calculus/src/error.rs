//! Error type shared by the calculus engines.

/// Failure of an exact calculus transformation.
///
/// Every variant means "no exact answer could be established"; the public
/// entry points translate it into an inert extension node rather than
/// inventing a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalculusError {
    /// The construct is outside the supported (exact) fragment.
    Unsupported(&'static str),
    /// An expression that had to be a polynomial (in the working variable)
    /// was not one.
    NotPolynomial,
    /// Copying into the private working arena failed.
    CopyFailed,
    /// A recursion/expansion budget was exhausted.
    DepthExceeded,
    /// A definite integral crosses an interior pole.
    InteriorPole,
    /// The summation has no hypergeometric closed form.
    NoClosedForm,
}

impl std::fmt::Display for CalculusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(what) => write!(f, "unsupported: {what}"),
            Self::NotPolynomial => write!(f, "not a polynomial in the working variable"),
            Self::CopyFailed => write!(f, "expression could not be copied into the working arena"),
            Self::DepthExceeded => write!(f, "recursion depth exhausted"),
            Self::InteriorPole => write!(f, "integral crosses an interior pole"),
            Self::NoClosedForm => write!(f, "no closed form exists in the supported fragment"),
        }
    }
}

impl std::error::Error for CalculusError {}
