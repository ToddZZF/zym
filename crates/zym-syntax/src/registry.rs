//! Shared name tables: built-in functions, special functions, constants,
//! Greek letters, relations, logic connectives, set operations and the
//! structural escape constructors used by both the parsers and the printers.

use zym_core::{ConstId, FunKind, LogicOp, RelOp, SetOp, SpecialId};

/// All built-in function spellings accepted on input. `log`/`ln`,
/// `asin`/`arcsin` and `atan`/`arctan` are aliases for the same `FunKind`.
pub(crate) const BUILTIN_FUNS: &[(&str, FunKind)] = &[
    ("sin", FunKind::Sin),
    ("cos", FunKind::Cos),
    ("tan", FunKind::Tan),
    ("cot", FunKind::Cot),
    ("sec", FunKind::Sec),
    ("csc", FunKind::Csc),
    ("exp", FunKind::Exp),
    ("log", FunKind::Log),
    ("ln", FunKind::Log),
    ("sqrt", FunKind::Sqrt),
    ("abs", FunKind::Abs),
    ("sinh", FunKind::Sinh),
    ("cosh", FunKind::Cosh),
    ("tanh", FunKind::Tanh),
    ("asin", FunKind::Asin),
    ("arcsin", FunKind::Asin),
    ("atan", FunKind::Atan),
    ("arctan", FunKind::Atan),
];

/// Canonical built-in name used by the printers.
#[inline]
pub(crate) fn fun_name(f: FunKind) -> &'static str {
    f.name()
}

pub(crate) fn builtin_fun(name: &str) -> Option<FunKind> {
    BUILTIN_FUNS
        .iter()
        .find_map(|&(n, f)| if n == name { Some(f) } else { None })
}

/// LaTeX command name for a built-in function (``\sin``, ``\arcsin``, ...).
pub(crate) fn fun_latex_command(f: FunKind) -> &'static str {
    match f {
        FunKind::Sin => "sin",
        FunKind::Cos => "cos",
        FunKind::Tan => "tan",
        FunKind::Cot => "cot",
        FunKind::Sec => "sec",
        FunKind::Csc => "csc",
        FunKind::Exp => "exp",
        FunKind::Log => "log",
        FunKind::Sqrt => "sqrt",
        FunKind::Abs => "abs",
        FunKind::Sinh => "sinh",
        FunKind::Cosh => "cosh",
        FunKind::Tanh => "tanh",
        FunKind::Asin => "arcsin",
        FunKind::Atan => "arctan",
    }
}

/// Special functions keyed by their canonical (lower-case) spelling.
pub(crate) const SPECIAL_FUNS: &[(&str, SpecialId)] = &[
    ("gamma", SpecialId::Gamma),
    ("beta", SpecialId::Beta),
    ("digamma", SpecialId::Digamma),
    ("polygamma", SpecialId::PolyGamma),
    ("zeta", SpecialId::Zeta),
    ("erf", SpecialId::Erf),
    ("erfc", SpecialId::Erfc),
    ("besselj", SpecialId::BesselJ),
    ("bessely", SpecialId::BesselY),
    ("besseli", SpecialId::BesselI),
    ("besselk", SpecialId::BesselK),
    ("airyai", SpecialId::AiryAi),
    ("airybi", SpecialId::AiryBi),
    ("lambertw", SpecialId::LambertW),
    ("polylog", SpecialId::Polylog),
    ("li2", SpecialId::Li2),
    ("legendrep", SpecialId::LegendreP),
    ("chebyshevt", SpecialId::ChebyshevT),
    ("hermiteh", SpecialId::HermiteH),
    ("laguerrel", SpecialId::LaguerreL),
    ("elliptick", SpecialId::EllipticK),
    ("elliptice", SpecialId::EllipticE),
    ("hypergeometric", SpecialId::Hypergeometric),
];

pub(crate) fn special_fun(name: &str) -> Option<SpecialId> {
    SPECIAL_FUNS
        .iter()
        .find_map(|&(n, id)| if n == name { Some(id) } else { None })
}

pub(crate) fn special_name(id: SpecialId) -> &'static str {
    match id {
        SpecialId::Gamma => "gamma",
        SpecialId::Beta => "beta",
        SpecialId::Digamma => "digamma",
        SpecialId::PolyGamma => "polygamma",
        SpecialId::Zeta => "zeta",
        SpecialId::Erf => "erf",
        SpecialId::Erfc => "erfc",
        SpecialId::BesselJ => "besselj",
        SpecialId::BesselY => "bessely",
        SpecialId::BesselI => "besseli",
        SpecialId::BesselK => "besselk",
        SpecialId::AiryAi => "airyai",
        SpecialId::AiryBi => "airybi",
        SpecialId::LambertW => "lambertw",
        SpecialId::Polylog => "polylog",
        SpecialId::Li2 => "li2",
        SpecialId::LegendreP => "legendrep",
        SpecialId::ChebyshevT => "chebyshevt",
        SpecialId::HermiteH => "hermiteh",
        SpecialId::LaguerreL => "laguerrel",
        SpecialId::EllipticK => "elliptick",
        SpecialId::EllipticE => "elliptice",
        SpecialId::Hypergeometric => "hypergeometric",
    }
}

/// Lower-case Greek command names (also the canonical symbol names).
pub(crate) const GREEK_LOWER: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi",
    "psi", "omega",
];

/// Upper-case Greek command names.
pub(crate) const GREEK_UPPER: &[&str] = &[
    "Gamma", "Delta", "Theta", "Lambda", "Xi", "Pi", "Sigma", "Phi", "Psi", "Omega",
];

/// Whether `name` is a Greek letter name that the LaTeX printer emits as a
/// command (``alpha`` -> ``\alpha``).
pub(crate) fn is_greek(name: &str) -> bool {
    GREEK_LOWER.contains(&name) || GREEK_UPPER.contains(&name)
}

/// Resolves a bare keyword to an exact constant. `e`/`E` and `i`/`I` are
/// constants only when the corresponding toggle is enabled; `const_e` and
/// `const_i` always resolve so a printer can still emit a `ConstId` leaf when
/// the toggle is off.
pub(crate) fn const_keyword(
    name: &str,
    e_as_constant: bool,
    i_as_constant: bool,
) -> Option<ConstId> {
    match name {
        "pi" => Some(ConstId::Pi),
        "oo" | "inf" | "infinity" => Some(ConstId::Infinity),
        "neginfinity" => Some(ConstId::NegInfinity),
        "nan" => Some(ConstId::NaN),
        "zoo" | "complexinfinity" => Some(ConstId::Zoo),
        "eulergamma" => Some(ConstId::EulerGamma),
        "catalan" => Some(ConstId::Catalan),
        "goldenratio" => Some(ConstId::GoldenRatio),
        "const_e" => Some(ConstId::E),
        "const_i" => Some(ConstId::I),
        "e" | "E" if e_as_constant => Some(ConstId::E),
        "i" | "I" if i_as_constant => Some(ConstId::I),
        _ => None,
    }
}

/// Constant spellings that are reserved regardless of the `e`/`i` toggles.
pub(crate) fn const_escape_name(name: &str) -> Option<ConstId> {
    match name {
        "pi" => Some(ConstId::Pi),
        "oo" | "inf" | "infinity" => Some(ConstId::Infinity),
        "neginfinity" => Some(ConstId::NegInfinity),
        "nan" => Some(ConstId::NaN),
        "zoo" | "complexinfinity" => Some(ConstId::Zoo),
        "eulergamma" => Some(ConstId::EulerGamma),
        "catalan" => Some(ConstId::Catalan),
        "goldenratio" => Some(ConstId::GoldenRatio),
        "const_e" => Some(ConstId::E),
        "const_i" => Some(ConstId::I),
        _ => None,
    }
}

/// Canonical (infix) keyword for a constant.
pub(crate) fn const_name(id: ConstId) -> &'static str {
    match id {
        ConstId::Pi => "pi",
        ConstId::E => "e",
        ConstId::I => "i",
        ConstId::Infinity => "oo",
        ConstId::NegInfinity => "neginfinity",
        ConstId::NaN => "nan",
        ConstId::Zoo => "zoo",
        ConstId::EulerGamma => "eulergamma",
        ConstId::Catalan => "catalan",
        ConstId::GoldenRatio => "goldenratio",
    }
}

/// Symbol keyword for the two set leaves.
pub(crate) const INFIX_SET_KEYWORDS: &[(&str, SetOp)] = &[
    ("empty_set", SetOp::Empty),
    ("universal_set", SetOp::Universal),
];

/// Names that can never be printed bare as an infix symbol.
pub(crate) fn infix_reserved_symbol(name: &str, e_as_constant: bool, i_as_constant: bool) -> bool {
    const_keyword(name, e_as_constant, i_as_constant).is_some()
        || INFIX_SET_KEYWORDS.iter().any(|&(n, _)| n == name)
}

pub(crate) fn rel_to_infix(op: RelOp) -> &'static str {
    match op {
        RelOp::Eq => "==",
        RelOp::Ne => "!=",
        RelOp::Lt => "<",
        RelOp::Le => "<=",
        RelOp::Gt => ">",
        RelOp::Ge => ">=",
    }
}

pub(crate) fn rel_to_latex(op: RelOp) -> &'static str {
    match op {
        RelOp::Eq => "=",
        RelOp::Ne => "\\ne",
        RelOp::Lt => "<",
        RelOp::Le => "\\le",
        RelOp::Gt => ">",
        RelOp::Ge => "\\ge",
    }
}

pub(crate) fn rel_from_latex(name: &str) -> Option<RelOp> {
    match name {
        "ne" | "neq" => Some(RelOp::Ne),
        "le" | "leq" => Some(RelOp::Le),
        "ge" | "geq" => Some(RelOp::Ge),
        "lt" => Some(RelOp::Lt),
        "gt" => Some(RelOp::Gt),
        _ => None,
    }
}

/// Logic connectives and their canonical function-form spellings.
pub(crate) fn logic_from_name(name: &str) -> Option<LogicOp> {
    match name {
        "and" => Some(LogicOp::And),
        "or" => Some(LogicOp::Or),
        "not" => Some(LogicOp::Not),
        "xor" => Some(LogicOp::Xor),
        "implies" => Some(LogicOp::Implies),
        _ => None,
    }
}

pub(crate) fn logic_name(op: LogicOp) -> &'static str {
    match op {
        LogicOp::And => "and",
        LogicOp::Or => "or",
        LogicOp::Not => "not",
        LogicOp::Xor => "xor",
        LogicOp::Implies => "implies",
    }
}

/// Structural constructor escape spellings shared by both syntaxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Structural {
    /// Exact `Pow` construction that never numerically folds.
    Pow,
    /// Exact `ExtKind::Float` leaf from an `f64` literal.
    Float,
    /// Arbitrary-precision leaf: `bigfloat(<prec>, <decimal>)`.
    BigFloat,
    /// Generic extension record `(kind, sub, aux_lo, aux_hi, children...)`.
    Ext,
    Piecewise,
    Union,
    Intersection,
    Complement,
    Integral,
    Limit,
    LimitRight,
    LimitLeft,
    Sum,
    Product,
    Order,
    RootOf,
    Complex,
    /// Circuit parallel operator `parallel(z1, z2, ...)`.
    Parallel,
    /// Logic connective with the given opcode.
    Logic(LogicOp),
}

pub(crate) fn infix_structural(name: &str) -> Option<Structural> {
    if let Some(op) = logic_from_name(name) {
        return Some(Structural::Logic(op));
    }
    Some(match name {
        "pow" => Structural::Pow,
        "float" => Structural::Float,
        "bigfloat" => Structural::BigFloat,
        "ext" => Structural::Ext,
        "piecewise" => Structural::Piecewise,
        "union" => Structural::Union,
        "intersection" => Structural::Intersection,
        "complement" => Structural::Complement,
        "integral" => Structural::Integral,
        "limit" => Structural::Limit,
        "limit_right" => Structural::LimitRight,
        "limit_left" => Structural::LimitLeft,
        "sum" => Structural::Sum,
        "product" => Structural::Product,
        "O" => Structural::Order,
        "RootOf" => Structural::RootOf,
        "Complex" => Structural::Complex,
        "parallel" => Structural::Parallel,
        _ => return None,
    })
}

pub(crate) fn latex_structural(name: &str) -> Option<Structural> {
    if let Some(op) = logic_from_name(name) {
        return Some(Structural::Logic(op));
    }
    Some(match name {
        "pow" => Structural::Pow,
        "float" => Structural::Float,
        "bigfloat" => Structural::BigFloat,
        "ext" => Structural::Ext,
        "piecewise" => Structural::Piecewise,
        "union" => Structural::Union,
        "intersection" => Structural::Intersection,
        "complement" => Structural::Complement,
        "integral" => Structural::Integral,
        "limit" => Structural::Limit,
        "sum" => Structural::Sum,
        "product" => Structural::Product,
        "Order" => Structural::Order,
        "RootOf" => Structural::RootOf,
        "Complex" => Structural::Complex,
        "parallel" => Structural::Parallel,
        _ => return None,
    })
}

/// Whether `name` is reserved as a function-call head in the infix syntax.
pub(crate) fn infix_reserved_call(name: &str) -> bool {
    builtin_fun(name).is_some() || special_fun(name).is_some() || infix_structural(name).is_some()
}

/// Whether `name` is reserved inside ``\operatorname{...}``.
pub(crate) fn latex_reserved_call(name: &str) -> bool {
    builtin_fun(name).is_some() || special_fun(name).is_some() || latex_structural(name).is_some()
}

/// An identifier that the infix lexer accepts without quoting.
pub(crate) fn is_plain_ident(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_resolve_to_the_same_kind() {
        assert_eq!(builtin_fun("ln"), Some(FunKind::Log));
        assert_eq!(builtin_fun("arcsin"), Some(FunKind::Asin));
        assert_eq!(builtin_fun("arctan"), Some(FunKind::Atan));
        assert_eq!(builtin_fun("nope"), None);
    }

    #[test]
    fn constants_respect_toggles() {
        assert_eq!(const_keyword("e", true, true), Some(ConstId::E));
        assert_eq!(const_keyword("e", false, true), None);
        assert_eq!(const_keyword("const_e", false, false), Some(ConstId::E));
        assert_eq!(const_keyword("I", true, false), None);
    }

    #[test]
    fn plain_ident_rules() {
        assert!(is_plain_ident("x_1"));
        assert!(!is_plain_ident("1x"));
        assert!(!is_plain_ident("a b"));
        assert!(!is_plain_ident(""));
    }
}
