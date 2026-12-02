//! Zym syntax: a fast, pure-Rust, bidirectional parser and printer for infix
//! math expressions and LaTeX.
//!
//! Both directions share one registry of names and one presentation view, so
//! every expression built by `zym-core` round-trips losslessly:
//!
//! ```text
//! parse_infix(arena, &format_infix(arena, id)) == Ok(id)
//! parse_latex(arena, &format_latex(arena, id)) == Ok(id)
//! ```
//!
//! # Example
//!
//! ```
//! use zym_core::{Arena, FunKind, RegionKind};
//! use zym_syntax::{format_infix, format_latex, parse_infix, parse_latex};
//!
//! let arena = Arena::new(4);
//! let x = arena.symbol("x");
//! let x = arena.intern_sym(RegionKind::Base, x);
//! let sin_x = arena.fun(RegionKind::Base, FunKind::Sin, &[x]);
//!
//! let text = format_infix(&arena, sin_x);
//! assert_eq!(text, "sin(x)");
//! assert_eq!(parse_infix(&arena, &text), Ok(sin_x));
//!
//! let tex = format_latex(&arena, sin_x);
//! assert_eq!(tex, "\\sin\\left(x\\right)");
//! assert_eq!(parse_latex(&arena, &tex), Ok(sin_x));
//! ```
//!
//! # Printers
//!
//! `format_infix` / `format_latex` are convenience wrappers; the `_into`
//! variants append to a caller-owned `String` so batch formatting reuses one
//! buffer. Both printers use an explicit heap task stack and are safe for
//! expressions thousands of levels deep.
//!
//! # Parsers
//!
//! `parse_infix` / `parse_latex` use a hand-written lexer and a
//! shunting-yard/Pratt core (no recursion for binary operators). Nesting is
//! capped by [`ParseConfig::max_depth`] / [`LatexConfig::max_depth`] (default
//! 512); deeper input returns [`ParseErrorKind::DepthExceeded`] instead of
//! overflowing the system stack.
//!
//! Because debug-build stack frames are much larger than release frames, the
//! parsers also enforce a hard stack-usage budget (1.4 MiB on native targets,
//! 256 KiB on `wasm32`). Inputs nested deep enough to approach that budget
//! return `DepthExceeded` early rather than risking a crash on small thread
//! stacks; release builds normally reach the full `max_depth`.
//!
//! # Numeric literals
//!
//! Decimal and scientific literals are converted directly to exact reduced
//! rationals (`0.25` -> `1/4`, `1.5e-3` -> `3/2000`, `2e4` -> `20000`).
//! `f64` is never involved. Exact powers of exact numbers are evaluated
//! exactly (`2^10` -> `1024`) because `zym-core` keeps `Pow` symbolic; the
//! printers emit pre-existing numeric `Pow` nodes through an explicit
//! `pow(base, exp)` escape so those nodes round-trip unchanged.

mod build;
pub mod error;
mod infix_fmt;
mod infix_parse;
mod latex_fmt;
mod latex_parse;
mod num;
mod registry;
mod view;

pub use error::{ParseError, ParseErrorKind};
pub use infix_fmt::{format_infix, format_infix_into, format_infix_with_config};
pub use infix_parse::{parse_infix, parse_infix_with_config};
pub use latex_fmt::{
    format_latex, format_latex_into, format_latex_with_config, format_latex_with_hook,
};
pub use latex_parse::{parse_latex, parse_latex_with_config};

/// Order in which commutative children are emitted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayOrder {
    /// Human-readable: positive terms first, descending degree, constants
    /// last in sums and numeric coefficients first in products.
    #[default]
    Pretty,
    /// Exact internal arena child order (zero sorting overhead).
    Canonical,
    /// SymPy-compatible ordering: descending total degree, then descending
    /// lexicographic exponent vectors over alphabetically sorted symbols.
    Sympy,
}

/// Configuration for [`parse_infix_with_config`].
///
/// The defaults treat `e`/`E` and `i`/`I` as the constants `E` and `I`.
/// Circuit users who need `i` as a net-current symbol should set
/// [`ParseConfig::i_as_constant`] to `false` (and likewise
/// [`FormatConfig::i_as_constant`] when formatting symbol `i`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseConfig {
    /// Enable adjacent-token implicit multiplication (`2x`, `2(x+1)`,
    /// `(x+1)(x-1)`, `(x+1)y`).
    pub implicit_mul: bool,
    /// Treat `e` and `E` as Euler's number instead of a symbol.
    pub e_as_constant: bool,
    /// Treat `i` and `I` as the imaginary unit instead of a symbol.
    pub i_as_constant: bool,
    /// Parse `||` as the circuit parallel operator (`ExtKind::Parallel`).
    ///
    /// With the default (`false`) `||` is logical Or and the lossless
    /// function form `parallel(a, b, ...)` is used for parallel nodes.
    pub circuit_parallel_op: bool,
    /// Maximum expression nesting depth before `DepthExceeded`.
    pub max_depth: usize,
}

impl Default for ParseConfig {
    fn default() -> Self {
        Self {
            implicit_mul: true,
            e_as_constant: true,
            i_as_constant: true,
            circuit_parallel_op: false,
            max_depth: 512,
        }
    }
}

impl ParseConfig {
    /// Circuit preset: `||` is `ExtKind::Parallel` and `i` is a symbol (a
    /// branch/loop current), while `e` stays Euler's number. Pair it with
    /// [`FormatConfig::circuit`] for lossless circuit round-trips.
    pub fn circuit() -> Self {
        Self {
            circuit_parallel_op: true,
            i_as_constant: false,
            ..Self::default()
        }
    }
}

/// Configuration for [`parse_latex_with_config`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LatexConfig<'a> {
    /// Split unescaped ASCII letter runs (`xy` -> `x*y`) unless the run is
    /// subscripted, a Greek command, wrapped in `\mathit`/`\text`, or listed
    /// in [`LatexConfig::known_symbols`].
    pub split_multichar_vars: bool,
    /// Treat `e`/`E`/`\mathrm{e}` as Euler's number.
    pub e_as_constant: bool,
    /// Treat `i`/`I`/`\mathrm{i}` as the imaginary unit.
    pub i_as_constant: bool,
    /// Maximum expression nesting depth before `DepthExceeded`.
    pub max_depth: usize,
    /// Multi-character names that must stay intact when splitting variables.
    pub known_symbols: &'a [&'a str],
}

impl<'a> Default for LatexConfig<'a> {
    fn default() -> Self {
        Self {
            split_multichar_vars: true,
            e_as_constant: true,
            i_as_constant: true,
            max_depth: 512,
            known_symbols: &[],
        }
    }
}

/// Configuration for the printers.
///
/// The constant toggles mirror [`ParseConfig`] so a formatted constant is
/// parsed back as the same leaf. `pretty_fractional_roots` is off by default
/// because `Fun(Sqrt, x)` and `Pow(x, 1/2)` are distinct `zym-core` nodes;
/// enabling it prints half powers as square roots (lossy by design).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormatConfig {
    pub order: DisplayOrder,
    pub pretty_fractional_roots: bool,
    pub e_as_constant: bool,
    pub i_as_constant: bool,
    /// Print `ExtKind::Parallel` as `a || b` instead of `parallel(a, b)`.
    ///
    /// Default `false`; see [`ParseConfig::circuit_parallel_op`]. LaTeX always
    /// prints `\parallel`, independent of this flag.
    pub circuit_parallel_op: bool,
    /// Print arbitrary-precision leaves as clean decimal/scientific numbers
    /// instead of the lossless `bigfloat(<prec>, <decimal>)` escape.
    ///
    /// Default `false`: the default output stays losslessly parseable. Facades
    /// that target human/SymPy-compatible display enable this flag.
    pub pretty_bigfloat: bool,
    /// Omit cosmetic spaces around `+`, `-`, `,` (and `||`): `a+b-c`,
    /// `f(x,y)` instead of `a + b - c`, `f(x, y)`.
    ///
    /// Default `false`. Parsing does not depend on whitespace, so compact
    /// output remains losslessly parseable.
    pub compact: bool,
    /// SymPy-style infix conventions: `**` instead of `^` and bare symbol
    /// names even when they collide with reserved keywords. Default `false`.
    pub sympy_style: bool,
    /// SymPy-style LaTeX symbol rendering (`C1` -> `C_{1}`, `Rl` -> `Rl`).
    /// Default `false`; the native LaTeX printer is unchanged.
    pub sympy_latex: bool,
}

impl Default for FormatConfig {
    fn default() -> Self {
        Self {
            order: DisplayOrder::Pretty,
            pretty_fractional_roots: false,
            e_as_constant: true,
            i_as_constant: true,
            circuit_parallel_op: false,
            pretty_bigfloat: false,
            compact: false,
            sympy_style: false,
            sympy_latex: false,
        }
    }
}

impl FormatConfig {
    /// Canonical child order with everything else at its default.
    pub fn canonical() -> Self {
        Self {
            order: DisplayOrder::Canonical,
            ..Self::default()
        }
    }

    /// Circuit preset: parallel nodes print as `a || b` and `i` as a symbol.
    pub fn circuit() -> Self {
        Self {
            circuit_parallel_op: true,
            i_as_constant: false,
            ..Self::default()
        }
    }
}
