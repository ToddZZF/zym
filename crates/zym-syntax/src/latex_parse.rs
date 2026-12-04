//! Hand-written LaTeX lexer and Pratt parser.

use std::ops::Range;

use zym_core::{Arena, ConstId, ExprId, ExtKind, ExtNode, FunKind, SetOp};

use crate::build::{self, Fault};
use crate::error::{ParseError, ParseErrorKind};
use crate::num;
use crate::registry::{
    builtin_fun, const_escape_name, fun_latex_command, is_greek, latex_structural, logic_from_name,
    rel_from_latex, special_fun, Structural,
};
use crate::LatexConfig;

const LOGIC_BP: u8 = 1;
const REL_BP: u8 = 2;
const ADD_BP: u8 = 10;
const SET_BP: u8 = 15;
/// `\parallel` sits strictly between additive and multiplicative.
const PARALLEL_BP: u8 = 15;
const MUL_BP: u8 = 20;
const UNARY_BP: u8 = 30;
const POW_BP: u8 = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
enum TokKind {
    /// A run of ASCII letters.
    Word(String),
    /// Digits with an optional decimal point.
    Num(String),
    /// `\name` or a control symbol such as `\,`.
    Cmd(String),
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Pipe,
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Underscore,
    Comma,
    Bang,
    Eq,
    Lt,
    Gt,
    Eof,
}

struct Token {
    kind: TokKind,
    span: Range<usize>,
}

fn lex(src: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let start = i;
        let byte = bytes[i];
        match byte {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'0'..=b'9' => {
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'.' {
                    let mut j = i + 1;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    if j > i + 1 {
                        i = j;
                    }
                }
                tokens.push(Token {
                    kind: TokKind::Num(src[start..i].to_string()),
                    span: start..i,
                });
            }
            b'A'..=b'Z' | b'a'..=b'z' => {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                tokens.push(Token {
                    kind: TokKind::Word(src[start..i].to_string()),
                    span: start..i,
                });
            }
            b'\\' => {
                if i + 1 >= bytes.len() {
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedEof,
                        start..bytes.len(),
                        "trailing backslash",
                    ));
                }
                let next = bytes[i + 1];
                if next.is_ascii_alphabetic() {
                    let mut j = i + 2;
                    while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                        j += 1;
                    }
                    let name = &src[i + 1..j];
                    i = j;
                    if is_ignorable_command(name) {
                        continue;
                    }
                    tokens.push(Token {
                        kind: TokKind::Cmd(name.to_string()),
                        span: start..i,
                    });
                } else {
                    let ch = src[i + 1..].chars().next().expect("char");
                    i += 1 + ch.len_utf8();
                    let name = ch.to_string();
                    if is_ignorable_control(&name) {
                        continue;
                    }
                    tokens.push(Token {
                        kind: TokKind::Cmd(name),
                        span: start..i,
                    });
                }
            }
            b'(' => {
                tokens.push(Token {
                    kind: TokKind::LParen,
                    span: start..start + 1,
                });
                i += 1;
            }
            b')' => {
                tokens.push(Token {
                    kind: TokKind::RParen,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'[' => {
                tokens.push(Token {
                    kind: TokKind::LBracket,
                    span: start..start + 1,
                });
                i += 1;
            }
            b']' => {
                tokens.push(Token {
                    kind: TokKind::RBracket,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'{' => {
                tokens.push(Token {
                    kind: TokKind::LBrace,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'}' => {
                tokens.push(Token {
                    kind: TokKind::RBrace,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'|' => {
                tokens.push(Token {
                    kind: TokKind::Pipe,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'+' => {
                tokens.push(Token {
                    kind: TokKind::Plus,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'-' => {
                tokens.push(Token {
                    kind: TokKind::Minus,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'*' => {
                tokens.push(Token {
                    kind: TokKind::Star,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'/' => {
                tokens.push(Token {
                    kind: TokKind::Slash,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'^' => {
                tokens.push(Token {
                    kind: TokKind::Caret,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'_' => {
                tokens.push(Token {
                    kind: TokKind::Underscore,
                    span: start..start + 1,
                });
                i += 1;
            }
            b',' => {
                tokens.push(Token {
                    kind: TokKind::Comma,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'!' => {
                tokens.push(Token {
                    kind: TokKind::Bang,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'=' => {
                tokens.push(Token {
                    kind: TokKind::Eq,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'<' => {
                tokens.push(Token {
                    kind: TokKind::Lt,
                    span: start..start + 1,
                });
                i += 1;
            }
            b'>' => {
                tokens.push(Token {
                    kind: TokKind::Gt,
                    span: start..start + 1,
                });
                i += 1;
            }
            _ => {
                let ch = src[start..].chars().next().expect("char");
                return Err(ParseError::new(
                    ParseErrorKind::UnexpectedToken,
                    start..start + ch.len_utf8(),
                    format!("unexpected character `{ch}`"),
                ));
            }
        }
    }
    tokens.push(Token {
        kind: TokKind::Eof,
        span: src.len()..src.len(),
    });
    Ok(tokens)
}

fn is_ignorable_command(name: &str) -> bool {
    matches!(
        name,
        "quad" | "qquad" | "textstyle" | "displaystyle" | "scriptstyle" | "scriptscriptstyle"
    )
}

fn is_ignorable_control(name: &str) -> bool {
    matches!(name, "," | ";" | ":" | "!" | " ")
}

/// Unwraps `\text{...}`, `\mathit{...}` and `\mathrm{...}` names that the
/// printer uses to escape reserved function names.
fn strip_text_wrapper(raw: &str) -> Option<String> {
    for prefix in ["\\text{", "\\mathit{", "\\mathrm{"] {
        if let Some(rest) = raw.strip_prefix(prefix) {
            if let Some(inner) = rest.strip_suffix('}') {
                return Some(inner.to_string());
            }
        }
    }
    None
}

/// Commands that produce an atom (and therefore start an implicit product).
fn atom_command(name: &str) -> bool {
    is_greek(name)
        || builtin_fun(name).is_some()
        || matches!(
            name,
            "pi" | "infty"
                | "frac"
                | "dfrac"
                | "tfrac"
                | "sqrt"
                | "left"
                | "operatorname"
                | "mathit"
                | "mathrm"
                | "text"
                | "mathcal"
                | "mathbb"
                | "emptyset"
                | "varnothing"
                | "int"
                | "lim"
                | "sum"
                | "prod"
                | "{"
        )
}

/// Commands whose argument is parsed by the unparenthesized-argument rule and
/// therefore terminate an unparenthesized function argument.
fn prefix_function_command(name: &str) -> bool {
    builtin_fun(name).is_some() || matches!(name, "operatorname" | "int" | "lim" | "sum" | "prod")
}

#[derive(Clone, Copy)]
enum OpKind {
    Negate,
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Relation(zym_core::RelOp),
    Logic(zym_core::LogicOp),
    Set(SetOp),
    Parallel,
}

#[derive(Clone)]
struct OpEntry {
    kind: OpKind,
    lbp: u8,
    right_assoc: bool,
    implicit: bool,
    span: Range<usize>,
}

struct Parser<'a, 'c, 's> {
    arena: &'a Arena,
    cfg: &'c LatexConfig<'c>,
    src: &'s str,
    tokens: Vec<Token>,
    pos: usize,
    frames: usize,
    max_frames: usize,
    integral_depth: u32,
    operands: Vec<ExprId>,
    ops: Vec<OpEntry>,
    stack_base: usize,
}

/// Parses a LaTeX expression with the default configuration.
pub fn parse_latex(arena: &Arena, src: &str) -> Result<ExprId, ParseError> {
    parse_latex_with_config(arena, src, &LatexConfig::default())
}

/// Parses a LaTeX expression.
pub fn parse_latex_with_config(
    arena: &Arena,
    src: &str,
    cfg: &LatexConfig<'_>,
) -> Result<ExprId, ParseError> {
    let tokens = lex(src)?;
    if tokens.len() == 1 {
        return Err(ParseError::empty(src.len()));
    }
    let mut parser = Parser {
        arena,
        cfg,
        src,
        tokens,
        pos: 0,
        frames: 0,
        max_frames: cfg.max_depth.saturating_mul(8).max(1024),
        integral_depth: 0,
        operands: Vec::with_capacity(8),
        ops: Vec::with_capacity(8),
        stack_base: 0,
    };
    let anchor = 0u8;
    parser.stack_base = &anchor as *const u8 as usize;
    let id = parser.parse_expr(0, 0)?;
    if !parser.at_eof() {
        let token = parser.peek();
        return Err(ParseError::new(
            ParseErrorKind::TrailingTokens,
            token.span.clone(),
            "unexpected trailing tokens after the expression",
        ));
    }
    Ok(id)
}

fn fault(error: Fault, span: Range<usize>) -> ParseError {
    let kind = match error {
        "division by zero" => ParseErrorKind::DivisionByZero,
        _ => ParseErrorKind::Unsupported,
    };
    ParseError::new(kind, span, error)
}

impl<'a, 'c, 's> Parser<'a, 'c, 's> {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_at(&self, offset: usize) -> &Token {
        let idx = (self.pos + offset).min(self.tokens.len() - 1);
        &self.tokens[idx]
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek().kind, TokKind::Eof)
    }

    fn token_kind(&self) -> TokKind {
        self.peek().kind.clone()
    }

    fn advance(&mut self) -> Token {
        let token = Token {
            kind: self.tokens[self.pos].kind.clone(),
            span: self.tokens[self.pos].span.clone(),
        };
        self.pos += 1;
        token
    }

    fn eat(&mut self, kind: &TokKind) -> bool {
        if std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn eat_cmd(&mut self, name: &str) -> bool {
        if matches!(&self.peek().kind, TokKind::Cmd(n) if n == name) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokKind, what: &'static str) -> Result<Token, ParseError> {
        if std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind) {
            Ok(self.advance())
        } else {
            Err(self.unexpected(what))
        }
    }

    fn expect_cmd(&mut self, name: &str) -> Result<Token, ParseError> {
        if matches!(&self.peek().kind, TokKind::Cmd(n) if n == name) {
            Ok(self.advance())
        } else {
            Err(self.unexpected("a LaTeX command"))
        }
    }

    fn unexpected(&self, what: &'static str) -> ParseError {
        let token = self.peek();
        if matches!(token.kind, TokKind::Eof) {
            ParseError::new(
                ParseErrorKind::UnexpectedEof,
                token.span.clone(),
                format!("expected {what}, found end of input"),
            )
        } else {
            ParseError::new(
                ParseErrorKind::UnexpectedToken,
                token.span.clone(),
                format!("expected {what}"),
            )
        }
    }

    #[inline(always)]
    fn stack_budget(&self) -> usize {
        if cfg!(target_arch = "wasm32") {
            256 * 1024
        } else {
            1400 * 1024
        }
    }

    #[cold]
    fn stack_error(&self) -> ParseError {
        ParseError::new(
            ParseErrorKind::DepthExceeded,
            self.peek().span.clone(),
            format!(
                "expression nesting exceeds the parser's safe stack budget (max_depth = {})",
                self.cfg.max_depth
            ),
        )
    }

    fn depth_error(&self) -> ParseError {
        ParseError::depth_exceeded(self.peek().span.clone(), self.cfg.max_depth)
    }

    #[cold]
    fn error_chained_relation(&self, span: Range<usize>) -> ParseError {
        ParseError::new(
            ParseErrorKind::ChainedRelation,
            span,
            "relations are non-associative; parenthesize an operand",
        )
    }

    #[cold]
    fn error_bang_without_eq(&self, span: Range<usize>) -> ParseError {
        ParseError::new(
            ParseErrorKind::UnexpectedToken,
            span,
            "`!` must be followed by `=`",
        )
    }

    #[cold]
    fn error_pm(&self, name: &str) -> ParseError {
        ParseError::new(
            ParseErrorKind::Unsupported,
            self.peek().span.clone(),
            format!("`\\{name}` has no exact canonical representation"),
        )
    }

    fn enter(&mut self, depth: usize) -> Result<(), ParseError> {
        // Hard stack-usage guard: debug-build frames differ from release
        // frames, so the logical depth cap alone cannot promise that the
        // system stack survives. This keeps the parser safe on small
        // (2 MiB test / wasm) stacks by returning `DepthExceeded` early.
        let probe = 0u8;
        let used = self.stack_base.abs_diff(&probe as *const u8 as usize);
        if used > self.stack_budget() {
            return Err(self.stack_error());
        }
        if depth > self.cfg.max_depth {
            return Err(self.depth_error());
        }
        self.frames += 1;
        if self.frames > self.max_frames {
            return Err(self.depth_error());
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Pratt core
    // ------------------------------------------------------------------

    fn parse_expr(&mut self, min_bp: u8, depth: usize) -> Result<ExprId, ParseError> {
        self.enter(depth)?;
        let operand_base = self.operands.len();
        let op_base = self.ops.len();
        if matches!(self.peek().kind, TokKind::Minus | TokKind::Plus) {
            self.parse_operand(depth)?;
        } else {
            let atom = self.parse_primary(depth)?;
            self.operands.push(atom);
        }
        loop {
            let Some(entry) = self.peek_binary(min_bp)? else {
                break;
            };
            if matches!(entry.kind, OpKind::Relation(_))
                && self.ops.len() > op_base
                && self
                    .ops
                    .last()
                    .map(|top| matches!(top.kind, OpKind::Relation(_)) && top.lbp >= entry.lbp)
                    .unwrap_or(false)
            {
                return Err(self.error_chained_relation(entry.span));
            }
            while self.ops.len() > op_base {
                let top = self.ops.last().expect("operator stack");
                let both_additive = matches!(top.kind, OpKind::Add | OpKind::Sub)
                    && matches!(entry.kind, OpKind::Add | OpKind::Sub);
                let reduce = if both_additive {
                    // Defer: equal-precedence additions are flattened into a
                    // single n-ary `Add` at the next higher-precedence push
                    // or at the end of the expression.
                    top.lbp > entry.lbp
                } else {
                    top.lbp > entry.lbp || (top.lbp == entry.lbp && !entry.right_assoc)
                };
                if !reduce {
                    break;
                }
                if !self.flush_add_chain(op_base)? {
                    self.reduce_top()?;
                }
            }
            self.consume_binary(&entry);
            self.ops.push(entry);
            if matches!(self.peek().kind, TokKind::Minus | TokKind::Plus) {
                self.parse_operand(depth)?;
            } else {
                let atom = self.parse_primary(depth)?;
                self.operands.push(atom);
            }
        }
        while self.ops.len() > op_base {
            if !self.flush_add_chain(op_base)? {
                self.reduce_top()?;
            }
        }
        self.frames -= 1;
        let result = self.operands[operand_base];
        self.operands.truncate(operand_base);
        self.ops.truncate(op_base);
        Ok(result)
    }

    fn parse_operand(&mut self, depth: usize) -> Result<(), ParseError> {
        loop {
            match self.peek().kind {
                TokKind::Minus => {
                    let span = self.peek().span.clone();
                    self.advance();
                    self.ops.push(OpEntry {
                        kind: OpKind::Negate,
                        lbp: UNARY_BP,
                        right_assoc: true,
                        implicit: false,
                        span,
                    });
                }
                TokKind::Plus => {
                    self.advance();
                }
                _ => break,
            }
        }
        let atom = self.parse_primary(depth)?;
        self.operands.push(atom);
        Ok(())
    }

    /// Classifies the next infix operator without consuming it. Implicit
    /// multiplication is reported as a `Mul` entry with `implicit = true`.
    fn peek_binary(&self, min_bp: u8) -> Result<Option<OpEntry>, ParseError> {
        let span = self.peek().span.clone();
        let make = |kind: OpKind, lbp: u8, right_assoc: bool, implicit: bool| OpEntry {
            kind,
            lbp,
            right_assoc,
            implicit,
            span: span.clone(),
        };
        let differential = self.integral_depth > 0 && self.at_differential_start();
        let entry = match &self.peek().kind {
            TokKind::Cmd(name) if name == "pm" || name == "mp" => return Err(self.error_pm(name)),
            TokKind::Plus => make(OpKind::Add, ADD_BP, false, false),
            TokKind::Minus => make(OpKind::Sub, ADD_BP, false, false),
            TokKind::Star => make(OpKind::Mul, MUL_BP, false, false),
            TokKind::Slash => make(OpKind::Div, MUL_BP, false, false),
            TokKind::Caret => make(OpKind::Pow, POW_BP, true, false),
            TokKind::Eq => make(OpKind::Relation(zym_core::RelOp::Eq), REL_BP, false, false),
            TokKind::Lt => make(OpKind::Relation(zym_core::RelOp::Lt), REL_BP, false, false),
            TokKind::Gt => make(OpKind::Relation(zym_core::RelOp::Gt), REL_BP, false, false),
            TokKind::Bang => {
                if !matches!(self.peek_at(1).kind, TokKind::Eq) {
                    return Err(self.error_bang_without_eq(span));
                }
                make(OpKind::Relation(zym_core::RelOp::Ne), REL_BP, false, false)
            }
            TokKind::Cmd(name) => {
                if let Some(op) = rel_from_latex(name) {
                    make(OpKind::Relation(op), REL_BP, false, false)
                } else if name == "cdot" || name == "times" {
                    make(OpKind::Mul, MUL_BP, false, false)
                } else if name == "div" {
                    make(OpKind::Div, MUL_BP, false, false)
                } else if name == "parallel" {
                    make(OpKind::Parallel, PARALLEL_BP, false, false)
                } else if let Some(op) = logic_from_name(match name.as_str() {
                    "land" | "wedge" => "and",
                    "lor" | "vee" => "or",
                    "oplus" => "xor",
                    "implies" | "Rightarrow" => "implies",
                    _ => "",
                }) {
                    make(OpKind::Logic(op), LOGIC_BP, false, false)
                } else if name == "cup" || name == "cap" {
                    let op = if name == "cup" {
                        SetOp::Union
                    } else {
                        SetOp::Intersection
                    };
                    make(OpKind::Set(op), SET_BP, false, false)
                } else if atom_command(name) && !differential {
                    make(OpKind::Mul, MUL_BP, false, true)
                } else {
                    return Ok(None);
                }
            }
            TokKind::Word(_)
            | TokKind::Num(_)
            | TokKind::LBrace
            | TokKind::LParen
            | TokKind::LBracket
            | TokKind::Pipe
                if !differential =>
            {
                make(OpKind::Mul, MUL_BP, false, true)
            }
            _ => return Ok(None),
        };
        if entry.lbp < min_bp {
            return Ok(None);
        }
        Ok(Some(entry))
    }

    fn consume_binary(&mut self, entry: &OpEntry) {
        if entry.implicit {
            return;
        }
        if matches!(self.peek().kind, TokKind::Bang) {
            self.advance();
        }
        self.advance();
    }

    /// Collapses a run of deferred `+`/`-` operators into one n-ary
    /// [`Arena::add`]. This keeps `a + b + ... + z` linear instead of
    /// re-canonicalizing the growing sum at every `+`.
    fn flush_add_chain(&mut self, op_base: usize) -> Result<bool, ParseError> {
        let available = self.ops.len() - op_base;
        if available == 0 {
            return Ok(false);
        }
        if !matches!(
            self.ops.last().expect("operator").kind,
            OpKind::Add | OpKind::Sub
        ) {
            return Ok(false);
        }
        let mut count = 1usize;
        while count < available {
            let idx = self.ops.len() - 1 - count;
            if matches!(self.ops[idx].kind, OpKind::Add | OpKind::Sub) {
                count += 1;
            } else {
                break;
            }
        }
        let first_operand = self.operands.len() - (count + 1);
        let mut terms: Vec<ExprId> = Vec::with_capacity(count + 1);
        terms.push(self.operands[first_operand]);
        for i in 0..count {
            let entry = &self.ops[self.ops.len() - count + i];
            let value = self.operands[first_operand + 1 + i];
            if matches!(entry.kind, OpKind::Sub) {
                terms.push(build::neg_expr(self.arena, value));
            } else {
                terms.push(value);
            }
        }
        self.operands.truncate(first_operand);
        let sum = self.arena.add(zym_core::RegionKind::Base, &terms);
        self.operands.push(sum);
        self.ops.truncate(self.ops.len() - count);
        Ok(true)
    }

    fn reduce_top(&mut self) -> Result<(), ParseError> {
        let entry = self.ops.pop().expect("operator stack");
        match entry.kind {
            OpKind::Negate => {
                let value = self.operands.pop().expect("operand stack");
                self.operands.push(build::neg_expr(self.arena, value));
            }
            kind => {
                let rhs = self.operands.pop().expect("operand stack");
                let lhs = self.operands.pop().expect("operand stack");
                let value = match kind {
                    OpKind::Add => build::add_expr(self.arena, lhs, rhs),
                    OpKind::Sub => {
                        let negated = build::neg_expr(self.arena, rhs);
                        build::add_expr(self.arena, lhs, negated)
                    }
                    OpKind::Mul => build::mul_expr(self.arena, lhs, rhs),
                    OpKind::Div => {
                        build::div_expr(self.arena, lhs, rhs).map_err(|e| fault(e, entry.span))?
                    }
                    OpKind::Pow => {
                        build::pow_expr(self.arena, lhs, rhs).map_err(|e| fault(e, entry.span))?
                    }
                    OpKind::Relation(op) => self.build_relation(op, lhs, rhs),
                    OpKind::Logic(op) => {
                        build::ext_expr(self.arena, ExtKind::Logic, op as u16, 0, 0, &[lhs, rhs])
                    }
                    OpKind::Set(op) => {
                        build::ext_expr(self.arena, ExtKind::Set, op as u16, 0, 0, &[lhs, rhs])
                    }
                    OpKind::Parallel => build::parallel_expr(self.arena, &[lhs, rhs]),
                    OpKind::Negate => unreachable!("handled above"),
                };
                self.operands.push(value);
            }
        }
        Ok(())
    }

    fn build_relation(&self, op: zym_core::RelOp, lhs: ExprId, rhs: ExprId) -> ExprId {
        build::ext_expr(self.arena, ExtKind::Relation, op as u16, 0, 0, &[lhs, rhs])
    }

    fn parse_exponent(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        if matches!(self.peek().kind, TokKind::LBrace) {
            self.parse_braced(depth)
        } else {
            self.parse_expr(POW_BP - 1, depth)
        }
    }

    fn parse_braced(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let open = self.expect(&TokKind::LBrace, "`{`")?;
        let inner = self.parse_expr(0, depth + 1)?;
        if !self.eat(&TokKind::RBrace) {
            return Err(ParseError::new(
                ParseErrorKind::UnclosedDelimiter,
                open.span,
                "unclosed `{`",
            ));
        }
        Ok(inner)
    }

    fn parse_primary(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        match self.token_kind() {
            TokKind::Num(text) => self.number_atom(text),
            TokKind::Word(_) => self.parse_word_atom(depth),
            TokKind::Cmd(name) => {
                if name == "sqrt" {
                    self.advance();
                    self.parse_sqrt(depth)
                } else if let Some(fun) = builtin_fun(&name) {
                    let span = self.peek().span.clone();
                    self.advance();
                    self.parse_builtin_now(fun, span, depth)
                } else if let Some(special) = special_fun(&name) {
                    if self.call_group_ahead() {
                        let span = self.peek().span.clone();
                        self.advance();
                        self.parse_special_now(special, span, depth)
                    } else {
                        self.parse_command(&name, depth)
                    }
                } else if matches!(name.as_str(), "frac" | "dfrac" | "tfrac") {
                    self.advance();
                    self.parse_frac(depth)
                } else {
                    self.parse_command(&name, depth)
                }
            }
            TokKind::LBrace => self.parse_braced(depth),
            TokKind::LParen => self.parse_paren_group(depth),
            TokKind::LBracket => self.parse_bracket_group(depth),
            TokKind::Pipe => self.parse_abs(depth),
            _ => Err(self.unexpected("an expression")),
        }
    }

    fn number_atom(&mut self, text: String) -> Result<ExprId, ParseError> {
        let span = self.peek().span.clone();
        self.advance();
        let coeff = num::decimal_coeff(self.arena, &text)
            .ok_or_else(|| self.error_invalid_number(&text, span))?;
        Ok(build::coeff_expr(self.arena, coeff))
    }

    #[cold]
    fn error_invalid_number(&self, text: &str, span: Range<usize>) -> ParseError {
        ParseError::new(
            ParseErrorKind::InvalidNumber,
            span,
            format!("`{text}` is not an exact decimal literal"),
        )
    }

    fn parse_abs(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let open = self.advance();
        let inner = self.parse_expr(0, depth + 1)?;
        if !self.eat(&TokKind::Pipe) {
            return Err(self.error_unclosed(open.span, "unclosed `|`"));
        }
        Ok(build::fun_expr(self.arena, FunKind::Abs, inner))
    }

    #[cold]
    fn error_unclosed(&self, span: Range<usize>, message: &'static str) -> ParseError {
        ParseError::new(ParseErrorKind::UnclosedDelimiter, span, message)
    }

    // ------------------------------------------------------------------
    // Symbols and names
    // ------------------------------------------------------------------

    fn parse_word_atom(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let token = self.advance();
        let TokKind::Word(word) = token.kind else {
            unreachable!("caller checked");
        };
        if matches!(self.peek().kind, TokKind::Underscore) {
            let name = self.apply_subscript(word)?;
            return Ok(build::sym_expr(self.arena, &name));
        }
        // `G` is Catalan's constant in the standard LaTeX notation; a
        // subscripted `G_1` remains a symbol.
        if word == "G" {
            return Ok(build::const_expr(self.arena, ConstId::Catalan));
        }
        // Bare Big-O notation: `O(expr)` is the order term, exactly like
        // `\mathcal{O}(expr)`. A subscripted `O_1` stays a symbol (handled
        // above), and a lone `O` stays a symbol too.
        if word == "O" && self.call_group_ahead() {
            return self.parse_order_call(depth, token.span);
        }
        if self.cfg.split_multichar_vars
            && word.len() > 1
            && !self.cfg.known_symbols.iter().any(|&known| known == word)
        {
            // Split the run into single-letter atoms and only consume the
            // first one; the rest re-enter the token stream so powers bind to
            // the last letter (`xy^2` == `x*y^2`).
            let bytes = word.as_bytes();
            self.tokens[self.pos - 1] = Token {
                kind: TokKind::Word(word[..1].to_string()),
                span: token.span.start..token.span.start + 1,
            };
            for (i, &b) in bytes.iter().enumerate().skip(1) {
                self.tokens.insert(
                    self.pos + i - 1,
                    Token {
                        kind: TokKind::Word((b as char).to_string()),
                        span: token.span.start + i..token.span.start + i + 1,
                    },
                );
            }
            return self.parse_word_atom_single(&word[..1]);
        }
        self.parse_word_atom_single(&word)
    }

    /// Whether the next tokens open a parenthesized argument list (`(`, or
    /// `\left(`).
    fn call_group_ahead(&self) -> bool {
        matches!(self.peek().kind, TokKind::LParen)
            || (matches!(&self.peek().kind, TokKind::Cmd(n) if n == "left")
                && matches!(self.peek_at(1).kind, TokKind::LParen))
    }

    /// Parses `O(expr)` / `O\left(expr\right)` as an [`ExtKind::Order`] node.
    fn parse_order_call(&mut self, depth: usize, span: Range<usize>) -> Result<ExprId, ParseError> {
        let args = self.parse_call_args(depth)?.ok_or_else(|| {
            ParseError::new(
                ParseErrorKind::UnexpectedToken,
                span.clone(),
                "expected a parenthesized argument after `O`",
            )
        })?;
        if args.len() != 1 {
            return Err(ParseError::new(
                ParseErrorKind::WrongArity,
                span,
                format!("`O(...)` takes exactly one argument, found {}", args.len()),
            ));
        }
        Ok(build::ext_expr(self.arena, ExtKind::Order, 0, 0, 0, &args))
    }

    fn parse_word_atom_single(&mut self, word: &str) -> Result<ExprId, ParseError> {
        if matches!(self.peek().kind, TokKind::Underscore) {
            let name = self.apply_subscript(word.to_string())?;
            return Ok(build::sym_expr(self.arena, &name));
        }
        let is_e = word == "e" || word == "E";
        let is_i = word == "i" || word == "I";
        if is_e && self.cfg.e_as_constant {
            return Ok(build::const_expr(self.arena, ConstId::E));
        }
        if is_i && self.cfg.i_as_constant {
            return Ok(build::const_expr(self.arena, ConstId::I));
        }
        Ok(build::sym_expr(self.arena, word))
    }

    /// Consumes `_` plus its subscript token and returns `base_sub`.
    fn apply_subscript(&mut self, base: String) -> Result<String, ParseError> {
        self.expect(&TokKind::Underscore, "`_`")?;
        let sub = self.parse_subscript_text()?;
        Ok(format!("{base}_{sub}"))
    }

    fn parse_subscript_text(&mut self) -> Result<String, ParseError> {
        match self.token_kind() {
            TokKind::LBrace => {
                let span = self.read_raw_group_span()?;
                let raw = self.unescape_raw(&span);
                if raw.is_empty() || !raw.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err(ParseError::new(
                        ParseErrorKind::Unsupported,
                        span,
                        "subscripts must be plain names (`x_{12}`, `R_{in}`)",
                    ));
                }
                Ok(raw)
            }
            TokKind::Word(word) => {
                self.advance();
                Ok(word)
            }
            TokKind::Num(text) => {
                self.advance();
                Ok(text)
            }
            TokKind::Cmd(name) if is_greek(&name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(self.unexpected("a subscript")),
        }
    }

    /// Reads a `{...}` raw group and returns the byte span of its contents
    /// (without braces), consuming through the matching `}`.
    fn read_raw_group_span(&mut self) -> Result<Range<usize>, ParseError> {
        let open = self.expect(&TokKind::LBrace, "`{`")?;
        let start = open.span.end;
        let mut depth = 1usize;
        loop {
            match self.peek().kind {
                TokKind::LBrace => {
                    depth += 1;
                    self.advance();
                }
                TokKind::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        let end = self.peek().span.start;
                        self.advance();
                        return Ok(start..end);
                    }
                    self.advance();
                }
                TokKind::Eof => {
                    return Err(ParseError::new(
                        ParseErrorKind::UnclosedDelimiter,
                        open.span,
                        "unclosed `{`",
                    ))
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn unescape_raw(&self, span: &Range<usize>) -> String {
        let raw = &self.src[span.clone()];
        let mut out = String::with_capacity(raw.len());
        let mut chars = raw.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    // Escaped punctuation becomes the literal character;
                    // commands such as `\text` keep their backslash.
                    Some(next)
                        if matches!(next, '\\' | '{' | '}' | '%' | '^' | '_' | '&' | '$' | '#') =>
                    {
                        out.push(next)
                    }
                    Some(next) => {
                        out.push('\\');
                        out.push(next);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(ch);
            }
        }
        out
    }

    fn parse_text_symbol(&mut self, command: &str) -> Result<ExprId, ParseError> {
        let span = self.read_raw_group_span()?;
        let content = self.unescape_raw(&span);
        let mut name = content;
        if matches!(self.peek().kind, TokKind::Underscore) {
            name = self.apply_subscript(name)?;
        }
        if command == "mathrm" {
            if matches!(name.as_str(), "e" | "E") && self.cfg.e_as_constant {
                return Ok(build::const_expr(self.arena, ConstId::E));
            }
            if matches!(name.as_str(), "i" | "I") && self.cfg.i_as_constant {
                return Ok(build::const_expr(self.arena, ConstId::I));
            }
        }
        Ok(build::sym_expr(self.arena, &name))
    }

    fn parse_var_symbol(&mut self) -> Result<ExprId, ParseError> {
        let name = match self.token_kind() {
            TokKind::Word(word) => {
                self.advance();
                word
            }
            TokKind::Cmd(name) if is_greek(&name) || name == "pi" || name == "infty" => {
                self.advance();
                name
            }
            TokKind::Cmd(name) if matches!(name.as_str(), "mathit" | "mathrm" | "text") => {
                self.advance();
                let span = self.read_raw_group_span()?;
                self.unescape_raw(&span)
            }
            _ => return Err(self.unexpected("a variable name")),
        };
        if matches!(self.peek().kind, TokKind::Underscore) {
            let full = self.apply_subscript(name)?;
            return Ok(build::sym_expr(self.arena, &full));
        }
        Ok(build::sym_expr(self.arena, &name))
    }

    // ------------------------------------------------------------------
    // Commands
    // ------------------------------------------------------------------

    fn parse_command(&mut self, name: &str, depth: usize) -> Result<ExprId, ParseError> {
        if name == "gamma" || name == "eulergamma" || name == "EulerGamma" {
            self.advance();
            return Ok(build::const_expr(self.arena, ConstId::EulerGamma));
        }
        if name == "catalan" || name == "Catalan" {
            self.advance();
            return Ok(build::const_expr(self.arena, ConstId::Catalan));
        }
        if is_greek(name) || name == "pi" || name == "infty" {
            return self.parse_greek_command(name);
        }
        match name {
            "frac" | "dfrac" | "tfrac" => {
                self.advance();
                self.parse_frac(depth)
            }
            "sqrt" => {
                self.advance();
                self.parse_sqrt(depth)
            }
            "left" => self.parse_left_right(depth),
            "right" => Err(self.error_right_without_left()),
            "operatorname" => self.parse_operatorname(depth),
            "mathit" | "mathrm" | "text" => {
                self.advance();
                self.parse_text_symbol(name)
            }
            "mathcal" => {
                self.advance();
                self.parse_cal_letter(depth)
            }
            "mathbb" => {
                self.advance();
                self.parse_bb_letter()
            }
            "emptyset" | "varnothing" => {
                self.advance();
                Ok(self.set_leaf(SetOp::Empty))
            }
            "{" => {
                self.advance();
                self.parse_finite_set_body(depth)
            }
            "int" => {
                self.advance();
                self.parse_integral(depth)
            }
            "lim" => {
                self.advance();
                self.parse_limit(depth)
            }
            "sum" => {
                self.advance();
                self.parse_sum_product(true, depth)
            }
            "prod" => {
                self.advance();
                self.parse_sum_product(false, depth)
            }
            "pm" | "mp" => Err(self.error_pm(name)),
            _ => Err(self.error_unknown_command(name)),
        }
    }

    fn parse_greek_command(&mut self, name: &str) -> Result<ExprId, ParseError> {
        self.advance();
        if matches!(self.peek().kind, TokKind::Underscore) {
            let full = self.apply_subscript(name.to_string())?;
            return Ok(build::sym_expr(self.arena, &full));
        }
        Ok(match name {
            "pi" => build::const_expr(self.arena, ConstId::Pi),
            "infty" => build::const_expr(self.arena, ConstId::Infinity),
            other => build::sym_expr(self.arena, other),
        })
    }

    fn parse_frac(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        // Braced arguments are by far the common case; parsing them inline
        // keeps the recursive stack short for deep `\frac` towers.
        let num = if matches!(self.peek().kind, TokKind::LBrace) {
            let open = self.advance();
            let inner = self.parse_expr(0, depth + 1)?;
            if !self.eat(&TokKind::RBrace) {
                return Err(self.error_unclosed(open.span, "unclosed `{`"));
            }
            inner
        } else {
            self.parse_tex_arg(depth)?
        };
        let den = if matches!(self.peek().kind, TokKind::LBrace) {
            let open = self.advance();
            let inner = self.parse_expr(0, depth + 1)?;
            if !self.eat(&TokKind::RBrace) {
                return Err(self.error_unclosed(open.span, "unclosed `{`"));
            }
            inner
        } else {
            self.parse_tex_arg(depth)?
        };
        let span = self.peek().span.clone();
        build::div_expr(self.arena, num, den).map_err(|e| fault(e, span))
    }

    fn parse_cal_letter(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let span = self.read_raw_group_span()?;
        if self.unescape_raw(&span) != "O" {
            return Err(self.error_cal_letter(span));
        }
        let arg = self.parse_function_arg(depth)?;
        Ok(build::ext_expr(self.arena, ExtKind::Order, 0, 0, 0, &[arg]))
    }

    fn parse_bb_letter(&mut self) -> Result<ExprId, ParseError> {
        let span = self.read_raw_group_span()?;
        if self.unescape_raw(&span) != "U" {
            return Err(self.error_bb_letter(span));
        }
        Ok(self.set_leaf(SetOp::Universal))
    }

    #[inline]
    fn set_leaf(&self, op: SetOp) -> ExprId {
        build::ext_expr(self.arena, ExtKind::Set, op as u16, 0, 0, &[])
    }

    #[cold]
    fn error_right_without_left(&self) -> ParseError {
        ParseError::new(
            ParseErrorKind::UnexpectedToken,
            self.peek().span.clone(),
            "`\\right` without a matching `\\left`",
        )
    }

    #[cold]
    fn error_cal_letter(&self, span: Range<usize>) -> ParseError {
        ParseError::new(
            ParseErrorKind::Unsupported,
            span,
            "only `\\mathcal{O}` is supported",
        )
    }

    #[cold]
    fn error_bb_letter(&self, span: Range<usize>) -> ParseError {
        ParseError::new(
            ParseErrorKind::Unsupported,
            span,
            "only `\\mathbb{U}` (the universal set) is supported",
        )
    }

    #[cold]
    fn error_unknown_command(&self, name: &str) -> ParseError {
        ParseError::new(
            ParseErrorKind::UnexpectedToken,
            self.peek().span.clone(),
            format!("unsupported LaTeX command `\\{name}`"),
        )
    }

    fn parse_tex_arg(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        match self.token_kind() {
            TokKind::LBrace => self.parse_braced(depth),
            TokKind::Num(text) => {
                let token = self.advance();
                if text.len() > 1 && text.bytes().all(|b| b.is_ascii_digit()) {
                    self.tokens.insert(
                        self.pos,
                        Token {
                            kind: TokKind::Num(text[1..].to_string()),
                            span: token.span.start + 1..token.span.end,
                        },
                    );
                }
                let coeff = num::decimal_coeff(self.arena, &text[..1]).ok_or_else(|| {
                    ParseError::new(
                        ParseErrorKind::InvalidNumber,
                        token.span.clone(),
                        "invalid fraction argument",
                    )
                })?;
                Ok(build::coeff_expr(self.arena, coeff))
            }
            TokKind::Word(word) if word.len() > 1 => {
                let token = self.advance();
                self.tokens.insert(
                    self.pos,
                    Token {
                        kind: TokKind::Word(word[1..].to_string()),
                        span: token.span.start + 1..token.span.end,
                    },
                );
                let name = &word[..1];
                let coeff_or_sym = if matches!(name, "e") && self.cfg.e_as_constant {
                    build::const_expr(self.arena, ConstId::E)
                } else if matches!(name, "i") && self.cfg.i_as_constant {
                    build::const_expr(self.arena, ConstId::I)
                } else {
                    build::sym_expr(self.arena, name)
                };
                Ok(coeff_or_sym)
            }
            _ => self.parse_primary(depth),
        }
    }

    fn parse_sqrt(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let mut index = None;
        if self.eat(&TokKind::LBracket) {
            let inner = self.parse_expr(0, depth + 1)?;
            if !self.eat(&TokKind::RBracket) {
                return Err(self.unexpected("`]`"));
            }
            index = Some(inner);
        }
        let arg = self.parse_tex_arg(depth)?;
        match index {
            Some(index) => {
                let one = build::int_expr(self.arena, 1);
                let root = build::div_expr(self.arena, one, index)
                    .map_err(|e| fault(e, self.peek().span.clone()))?;
                build::pow_expr(self.arena, arg, root)
                    .map_err(|e| fault(e, self.peek().span.clone()))
            }
            None => Ok(build::fun_expr(self.arena, FunKind::Sqrt, arg)),
        }
    }

    fn is_neg_one(&self, id: ExprId) -> bool {
        self.arena
            .coeff_of(id)
            .map(|c| self.arena.coeff_to_i64(crate::view::coeff_region(c), c) == Some(-1))
            .unwrap_or(false)
    }

    /// Built-in function application: optional power shorthand, then the
    /// argument.
    fn parse_builtin_now(
        &mut self,
        fun: FunKind,
        name_span: Range<usize>,
        depth: usize,
    ) -> Result<ExprId, ParseError> {
        let prefix_exp = if self.eat(&TokKind::Caret) {
            Some(self.parse_exponent(depth)?)
        } else {
            None
        };
        // Parenthesized calls are argument lists (`\sin(x, y)` is an arity
        // error, not an interval), while `{...}` and bare terms are single
        // unparenthesized arguments.
        let args = match self.parse_call_args(depth)? {
            Some(args) => args,
            None => vec![self.parse_function_arg(depth)?],
        };
        if args.len() != 1 {
            return Err(ParseError::new(
                ParseErrorKind::WrongArity,
                name_span,
                format!(
                    "`\\{}` takes exactly one argument, found {}",
                    fun_latex_command(fun),
                    args.len()
                ),
            ));
        }
        let arg = args[0];
        match prefix_exp {
            None => Ok(build::fun_expr(self.arena, fun, arg)),
            Some(exp) => {
                if self.is_neg_one(exp) {
                    match fun {
                        FunKind::Sin => return Ok(build::fun_expr(self.arena, FunKind::Asin, arg)),
                        FunKind::Tan => return Ok(build::fun_expr(self.arena, FunKind::Atan, arg)),
                        _ => {}
                    }
                }
                let base = build::fun_expr(self.arena, fun, arg);
                build::pow_expr(self.arena, base, exp)
                    .map_err(|e| fault(e, self.peek().span.clone()))
            }
        }
    }

    fn parse_special_now(
        &mut self,
        special: zym_core::SpecialId,
        name_span: Range<usize>,
        depth: usize,
    ) -> Result<ExprId, ParseError> {
        let args = self.parse_call_args(depth)?.ok_or_else(|| {
            ParseError::new(
                ParseErrorKind::UnexpectedToken,
                name_span.clone(),
                "expected a parenthesized argument list",
            )
        })?;
        Ok(build::ext_expr(
            self.arena,
            ExtKind::Special,
            special as u16,
            0,
            0,
            &args,
        ))
    }

    fn parse_function_arg(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        match self.token_kind() {
            TokKind::LParen => return self.parse_paren_group(depth),
            TokKind::LBrace => return self.parse_braced(depth),
            TokKind::Pipe => return self.parse_abs(depth),
            TokKind::Cmd(n) if n == "left" => {
                // The dominant LaTeX form is `\sin\left(...\right)`; parse
                // that plain group without another dispatch frame.
                if matches!(self.peek_at(1).kind, TokKind::LParen) {
                    let span = self.peek().span.clone();
                    self.advance();
                    self.advance();
                    let inner = self.parse_expr(0, depth + 1)?;
                    self.expect_cmd("right")?;
                    if !self.eat(&TokKind::RParen) {
                        return Err(self.error_unclosed(span, "mismatched `\\right` delimiter"));
                    }
                    return Ok(inner);
                }
                if matches!(self.peek_at(1).kind, TokKind::LBracket | TokKind::Pipe) {
                    return self.parse_left_right(depth);
                }
            }
            _ => {}
        }
        // Unparenthesized argument: a single multiplicative/power term that
        // stops before another prefix function, an operator or a delimiter.
        let mut acc = self.parse_arg_unit(depth)?;
        loop {
            if self.integral_depth > 0 && self.at_differential_start() {
                break;
            }
            let starts = match &self.peek().kind {
                TokKind::Word(_)
                | TokKind::Num(_)
                | TokKind::LBrace
                | TokKind::LParen
                | TokKind::LBracket
                | TokKind::Pipe => true,
                TokKind::Cmd(name) => atom_command(name) && !prefix_function_command(name),
                _ => false,
            };
            if !starts {
                break;
            }
            let rhs = self.parse_arg_unit(depth)?;
            acc = build::mul_expr(self.arena, acc, rhs);
        }
        Ok(acc)
    }

    fn parse_arg_unit(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let base = self.parse_primary(depth)?;
        if matches!(self.peek().kind, TokKind::Caret) {
            let span = self.peek().span.clone();
            self.advance();
            let exp = self.parse_exponent(depth)?;
            return build::pow_expr(self.arena, base, exp).map_err(|e| fault(e, span));
        }
        Ok(base)
    }

    // ------------------------------------------------------------------
    // Delimiter groups, sets and intervals
    // ------------------------------------------------------------------

    fn parse_paren_group(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let open = self.advance();
        if matches!(self.peek().kind, TokKind::RParen) {
            return Err(self.error_empty_parens());
        }
        let first = self.parse_expr(0, depth + 1)?;
        if matches!(self.peek().kind, TokKind::Comma) {
            return self.finish_paren_interval(open, first, depth);
        }
        if !self.eat(&TokKind::RParen) {
            return Err(self.error_unclosed(open.span, "unclosed `(`"));
        }
        Ok(first)
    }

    #[inline(never)]
    fn finish_paren_interval(
        &mut self,
        open: Token,
        first: ExprId,
        depth: usize,
    ) -> Result<ExprId, ParseError> {
        self.advance(); // ','
        let second = self.parse_expr(0, depth + 1)?;
        let right_open = match self.peek().kind {
            TokKind::RParen => true,
            TokKind::RBracket => false,
            _ => return Err(self.error_unclosed(open.span, "interval is not closed by `)` or `]`")),
        };
        self.advance();
        let mut aux = SetOp::INTERVAL_LEFT_OPEN;
        if right_open {
            aux |= SetOp::INTERVAL_RIGHT_OPEN;
        }
        Ok(build::ext_expr(
            self.arena,
            ExtKind::Set,
            SetOp::Interval as u16,
            aux,
            0,
            &[first, second],
        ))
    }

    #[cold]
    fn error_empty_parens(&self) -> ParseError {
        ParseError::new(
            ParseErrorKind::UnexpectedToken,
            self.peek().span.clone(),
            "empty parentheses are not an expression",
        )
    }

    fn parse_bracket_group(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let open = self.advance();
        let first = self.parse_expr(0, depth + 1)?;
        if matches!(self.peek().kind, TokKind::Comma) {
            self.advance();
            let second = self.parse_expr(0, depth + 1)?;
            let right_open = match self.peek().kind {
                TokKind::RBracket => false,
                TokKind::RParen => true,
                _ => {
                    return Err(ParseError::new(
                        ParseErrorKind::UnclosedDelimiter,
                        open.span,
                        "interval is not closed by `]` or `)`",
                    ))
                }
            };
            self.advance();
            let mut aux = 0u32;
            if right_open {
                aux |= SetOp::INTERVAL_RIGHT_OPEN;
            }
            return Ok(build::ext_expr(
                self.arena,
                ExtKind::Set,
                SetOp::Interval as u16,
                aux,
                0,
                &[first, second],
            ));
        }
        if !self.eat(&TokKind::RBracket) {
            return Err(ParseError::new(
                ParseErrorKind::UnclosedDelimiter,
                open.span,
                "unclosed `[`",
            ));
        }
        Ok(first)
    }

    fn parse_finite_set_body(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        if matches!(self.peek().kind, TokKind::RBrace)
            || matches!(&self.peek().kind, TokKind::Cmd(n) if n == "}")
        {
            self.advance();
            return Ok(build::ext_expr(
                self.arena,
                ExtKind::Set,
                SetOp::Empty as u16,
                0,
                0,
                &[],
            ));
        }
        let mut items = Vec::new();
        loop {
            items.push(self.parse_expr(0, depth + 1)?);
            if matches!(self.peek().kind, TokKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        let closed = matches!(self.peek().kind, TokKind::RBrace)
            || matches!(&self.peek().kind, TokKind::Cmd(n) if n == "}");
        if !closed {
            return Err(self.unexpected("`}`"));
        }
        self.advance();
        Ok(build::ext_expr(
            self.arena,
            ExtKind::Set,
            SetOp::FiniteSet as u16,
            0,
            0,
            &items,
        ))
    }

    fn parse_left_right(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let left = self.advance();
        match self.token_kind() {
            TokKind::LParen => {
                self.advance();
                self.parse_lr_group(left, false, depth)
            }
            TokKind::LBracket => {
                self.advance();
                self.parse_lr_group(left, true, depth)
            }
            TokKind::Pipe => {
                self.advance();
                self.parse_lr_abs(left, depth)
            }
            TokKind::Cmd(name) if name == "{" => {
                self.advance();
                self.parse_lr_set(left, depth)
            }
            TokKind::Cmd(name) if name == "|" || name == "lvert" || name == "rvert" => {
                self.advance();
                self.parse_lr_abs(left, depth)
            }
            _ => Err(self.error_expected_left_delim()),
        }
    }

    #[cold]
    fn error_expected_left_delim(&self) -> ParseError {
        ParseError::new(
            ParseErrorKind::UnexpectedToken,
            self.peek().span.clone(),
            "expected a delimiter after `\\left`",
        )
    }

    #[inline(never)]
    fn parse_lr_abs(&mut self, left: Token, depth: usize) -> Result<ExprId, ParseError> {
        let inner = self.parse_expr(0, depth + 1)?;
        self.expect_cmd("right")?;
        let closed = matches!(self.peek().kind, TokKind::Pipe)
            || matches!(&self.peek().kind, TokKind::Cmd(n) if n == "|" || n == "rvert");
        if !closed {
            return Err(self.error_unclosed(left.span, "`\\left|` is not closed by `\\right|`"));
        }
        self.advance();
        Ok(build::fun_expr(self.arena, FunKind::Abs, inner))
    }

    #[inline(never)]
    fn parse_lr_set(&mut self, left: Token, depth: usize) -> Result<ExprId, ParseError> {
        if matches!(&self.peek().kind, TokKind::Cmd(n) if n == "right")
            && matches!(&self.peek_at(1).kind, TokKind::Cmd(n) if n == "}")
        {
            self.advance();
            self.advance();
            return Ok(self.set_leaf(SetOp::Empty));
        }
        let mut items = Vec::new();
        loop {
            items.push(self.parse_expr(0, depth + 1)?);
            if matches!(self.peek().kind, TokKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        self.expect_cmd("right")?;
        if !matches!(&self.peek().kind, TokKind::Cmd(n) if n == "}") {
            return Err(self.error_unclosed(left.span, "`\\left\\{` is not closed by `\\right\\}`"));
        }
        self.advance();
        Ok(build::ext_expr(
            self.arena,
            ExtKind::Set,
            SetOp::FiniteSet as u16,
            0,
            0,
            &items,
        ))
    }

    #[inline(never)]
    fn parse_lr_group(
        &mut self,
        left: Token,
        bracket: bool,
        depth: usize,
    ) -> Result<ExprId, ParseError> {
        let first = self.parse_expr(0, depth + 1)?;
        if matches!(self.peek().kind, TokKind::Comma) {
            self.advance();
            let second = self.parse_expr(0, depth + 1)?;
            self.expect_cmd("right")?;
            let right_open = match self.peek().kind {
                TokKind::RParen => true,
                TokKind::RBracket => false,
                _ => {
                    return Err(self.error_unclosed(
                        left.span,
                        "interval is not closed by `\\right)` or `\\right]`",
                    ))
                }
            };
            self.advance();
            let mut aux = 0u32;
            if !bracket {
                aux |= SetOp::INTERVAL_LEFT_OPEN;
            }
            if right_open {
                aux |= SetOp::INTERVAL_RIGHT_OPEN;
            }
            return Ok(build::ext_expr(
                self.arena,
                ExtKind::Set,
                SetOp::Interval as u16,
                aux,
                0,
                &[first, second],
            ));
        }
        self.expect_cmd("right")?;
        let closes = if bracket {
            matches!(self.peek().kind, TokKind::RBracket)
        } else {
            matches!(self.peek().kind, TokKind::RParen)
        };
        if !closes {
            return Err(self.error_unclosed(left.span, "mismatched `\\right` delimiter"));
        }
        self.advance();
        Ok(first)
    }

    // ------------------------------------------------------------------
    // Calls and structural escapes
    // ------------------------------------------------------------------

    /// If the next tokens open a parenthesized argument list, consumes the
    /// opener and returns true.
    fn eat_call_open(&mut self) -> Result<Option<bool>, ParseError> {
        if self.eat(&TokKind::LParen) {
            return Ok(Some(false));
        }
        if matches!(&self.peek().kind, TokKind::Cmd(n) if n == "left")
            && matches!(self.peek_at(1).kind, TokKind::LParen)
        {
            self.advance();
            self.advance();
            return Ok(Some(true));
        }
        Ok(None)
    }

    fn eat_call_close(&mut self, left_right: bool) -> Result<(), ParseError> {
        if left_right {
            self.expect_cmd("right")?;
            if !self.eat(&TokKind::RParen) {
                return Err(self.unexpected("`)`"));
            }
        } else if !self.eat(&TokKind::RParen) {
            return Err(self.unexpected("`)`"));
        }
        Ok(())
    }

    fn parse_call_args(&mut self, depth: usize) -> Result<Option<Vec<ExprId>>, ParseError> {
        let Some(left_right) = self.eat_call_open()? else {
            return Ok(None);
        };
        let mut args = Vec::new();
        let empty = if left_right {
            matches!(&self.peek().kind, TokKind::Cmd(n) if n == "right")
        } else {
            matches!(self.peek().kind, TokKind::RParen)
        };
        if empty {
            self.eat_call_close(left_right)?;
            return Ok(Some(args));
        }
        loop {
            args.push(self.parse_expr(0, depth + 1)?);
            if matches!(self.peek().kind, TokKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        self.eat_call_close(left_right)?;
        Ok(Some(args))
    }

    fn parse_operatorname(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let cmd = self.advance(); // \operatorname
                                  // Read the whole `{...}` group as raw text so names with digits
                                  // (`li2`, `besselj1`) and names wrapped in `\text{...}` both work.
        let span = self.read_raw_group_span()?;
        let raw = self.unescape_raw(&span);
        let (name, forced_custom) = if let Some(inner) = strip_text_wrapper(&raw) {
            (inner, true)
        } else {
            (raw, false)
        };
        if name.is_empty() {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedToken,
                span,
                "expected a function name inside `\\operatorname{...}`",
            ));
        }
        if !forced_custom {
            if let Some(constant) = const_escape_name(&name) {
                let call_ahead = matches!(self.peek().kind, TokKind::LParen)
                    || (matches!(&self.peek().kind, TokKind::Cmd(n) if n == "left")
                        && matches!(self.peek_at(1).kind, TokKind::LParen));
                if !call_ahead {
                    return Ok(build::const_expr(self.arena, constant));
                }
            }
        }
        let head = if forced_custom {
            Head::Custom
        } else if let Some(fun) = builtin_fun(&name) {
            Head::Builtin(fun)
        } else if let Some(special) = special_fun(&name) {
            Head::Special(special)
        } else if let Some(structural) = latex_structural(&name) {
            Head::Structural(structural)
        } else {
            Head::Custom
        };
        if head == Head::Structural(Structural::Float) {
            let value = self.parse_float_call(span.clone())?;
            return Ok(build::float_expr(self.arena, value));
        }
        if head == Head::Structural(Structural::BigFloat) {
            let value = self.parse_bigfloat_call(span.clone())?;
            return Ok(build::bigfloat_expr(self.arena, value));
        }
        let args = match self.parse_call_args(depth)? {
            Some(args) => args,
            None => vec![self.parse_function_arg(depth)?],
        };
        match head {
            Head::Builtin(fun) => {
                if args.len() != 1 {
                    return Err(ParseError::new(
                        ParseErrorKind::WrongArity,
                        cmd.span,
                        format!(
                            "`\\operatorname{{{name}}}` takes exactly one argument, found {}",
                            args.len()
                        ),
                    ));
                }
                Ok(build::fun_expr(self.arena, fun, args[0]))
            }
            Head::Special(special) => Ok(build::ext_expr(
                self.arena,
                ExtKind::Special,
                special as u16,
                0,
                0,
                &args,
            )),
            Head::Structural(structural) => {
                self.build_structural(structural, &name, cmd.span, args)
            }
            Head::Custom => Ok(build::custom_fun_expr(self.arena, &name, &args)),
        }
    }

    fn parse_float_call(&mut self, span: Range<usize>) -> Result<f64, ParseError> {
        let left_right = self.eat_call_open()?;
        let Some(left_right) = left_right else {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedToken,
                self.peek().span.clone(),
                "`float` expects a parenthesized number",
            ));
        };
        let start = self.peek().span.start;
        let end = loop {
            match &self.peek().kind {
                TokKind::RParen => break self.peek().span.start,
                TokKind::Cmd(n) if left_right && n == "right" => break self.peek().span.start,
                TokKind::Eof => {
                    return Err(ParseError::new(
                        ParseErrorKind::UnclosedDelimiter,
                        span,
                        "unclosed `float(`",
                    ))
                }
                _ => {
                    self.advance();
                }
            }
        };
        let text = self.src[start..end].trim().to_string();
        self.eat_call_close(left_right)?;
        text.parse::<f64>().map_err(|_| {
            ParseError::new(
                ParseErrorKind::InvalidNumber,
                span,
                format!("`{text}` is not a valid f64 literal"),
            )
        })
    }

    fn parse_bigfloat_call(
        &mut self,
        span: Range<usize>,
    ) -> Result<zym_core::BigFloat, ParseError> {
        let left_right = self.eat_call_open()?;
        let Some(left_right) = left_right else {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedToken,
                self.peek().span.clone(),
                "`bigfloat` expects a parenthesized number",
            ));
        };
        let start = self.peek().span.start;
        let end = loop {
            match &self.peek().kind {
                TokKind::RParen => break self.peek().span.start,
                TokKind::Cmd(n) if left_right && n == "right" => break self.peek().span.start,
                TokKind::Eof => {
                    return Err(ParseError::new(
                        ParseErrorKind::UnclosedDelimiter,
                        span,
                        "unclosed `bigfloat(`",
                    ))
                }
                _ => {
                    self.advance();
                }
            }
        };
        let text = self.src[start..end].trim().to_string();
        self.eat_call_close(left_right)?;
        let (prec_text, value_text) = text.split_once(',').ok_or_else(|| {
            ParseError::new(
                ParseErrorKind::InvalidNumber,
                span.clone(),
                "`bigfloat` expects `bigfloat(<bits>, <decimal>)`",
            )
        })?;
        let prec: u32 = prec_text.trim().parse().map_err(|_| {
            ParseError::new(
                ParseErrorKind::InvalidNumber,
                span.clone(),
                "`bigfloat` precision must be an integer",
            )
        })?;
        zym_core::BigFloat::parse_decimal(value_text.trim(), prec).map_err(|_| {
            ParseError::new(
                ParseErrorKind::InvalidNumber,
                span.clone(),
                format!(
                    "`{}` is not a valid arbitrary-precision literal",
                    value_text.trim()
                ),
            )
        })
    }

    fn build_structural(
        &mut self,
        structural: Structural,
        name: &str,
        span: Range<usize>,
        args: Vec<ExprId>,
    ) -> Result<ExprId, ParseError> {
        let arity_error = |found: usize| {
            ParseError::new(
                ParseErrorKind::WrongArity,
                span.clone(),
                format!("`{name}` takes a different number of arguments (found {found})"),
            )
        };
        match structural {
            Structural::Pow => {
                if args.len() != 2 {
                    return Err(arity_error(args.len()));
                }
                if let Some(base_coeff) = self.arena.coeff_of(args[0]) {
                    if self
                        .arena
                        .coeff_is_zero(crate::view::coeff_region(base_coeff), base_coeff)
                    {
                        return Err(ParseError::new(
                            ParseErrorKind::Unsupported,
                            span,
                            "the canonical Pow node cannot have a zero base",
                        ));
                    }
                }
                Ok(self.arena.pow(zym_core::RegionKind::Base, args[0], args[1]))
            }
            Structural::Float | Structural::BigFloat => {
                unreachable!("handled before argument parsing")
            }
            Structural::Parallel => {
                if args.is_empty() {
                    return Err(arity_error(0));
                }
                Ok(build::parallel_expr(self.arena, &args))
            }
            Structural::Ext => {
                if args.len() < 4 {
                    return Err(arity_error(args.len()));
                }
                let kind = self.ext_u64(args[0], &span)?;
                let sub = self.ext_u64(args[1], &span)?;
                let aux_lo = self.ext_u64(args[2], &span)?;
                let aux_hi = self.ext_u64(args[3], &span)?;
                if kind > u8::MAX as u64
                    || sub > u16::MAX as u64
                    || aux_lo > u32::MAX as u64
                    || aux_hi > u32::MAX as u64
                {
                    return Err(ParseError::new(
                        ParseErrorKind::InvalidExt,
                        span,
                        "extension escape fields are out of range",
                    ));
                }
                let ext = ExtNode::new(
                    ExtKind::from_u8(kind as u8),
                    sub as u16,
                    aux_lo as u32,
                    aux_hi as u32,
                );
                Ok(self
                    .arena
                    .intern_ext(zym_core::RegionKind::Base, ext, &args[4..]))
            }
            Structural::Piecewise => Ok(build::ext_expr(
                self.arena,
                ExtKind::Piecewise,
                0,
                0,
                0,
                &args,
            )),
            Structural::Union | Structural::Intersection => {
                let op = if structural == Structural::Union {
                    SetOp::Union
                } else {
                    SetOp::Intersection
                };
                Ok(build::ext_expr(
                    self.arena,
                    ExtKind::Set,
                    op as u16,
                    0,
                    0,
                    &args,
                ))
            }
            Structural::Complement => {
                if args.len() != 1 {
                    return Err(arity_error(args.len()));
                }
                Ok(build::ext_expr(
                    self.arena,
                    ExtKind::Set,
                    SetOp::Complement as u16,
                    0,
                    0,
                    &args,
                ))
            }
            Structural::Integral => {
                if args.len() != 2 && args.len() != 4 {
                    return Err(arity_error(args.len()));
                }
                Ok(build::ext_expr(
                    self.arena,
                    ExtKind::Integral,
                    0,
                    0,
                    0,
                    &args,
                ))
            }
            Structural::Limit => {
                if args.len() != 3 {
                    return Err(arity_error(args.len()));
                }
                Ok(build::ext_expr(self.arena, ExtKind::Limit, 0, 0, 0, &args))
            }
            Structural::LimitRight | Structural::LimitLeft => {
                if args.len() != 3 {
                    return Err(arity_error(args.len()));
                }
                let sub = if structural == Structural::LimitRight {
                    1
                } else {
                    2
                };
                Ok(build::ext_expr(
                    self.arena,
                    ExtKind::Limit,
                    sub,
                    0,
                    0,
                    &args,
                ))
            }
            Structural::Sum | Structural::Product => {
                if args.len() != 4 {
                    return Err(arity_error(args.len()));
                }
                let kind = if structural == Structural::Sum {
                    ExtKind::Sum
                } else {
                    ExtKind::Product
                };
                Ok(build::ext_expr(self.arena, kind, 0, 0, 0, &args))
            }
            Structural::Order => {
                if args.len() != 1 {
                    return Err(arity_error(args.len()));
                }
                Ok(build::ext_expr(self.arena, ExtKind::Order, 0, 0, 0, &args))
            }
            Structural::RootOf => match args.len() {
                2 => Ok(build::ext_expr(self.arena, ExtKind::RootOf, 0, 0, 0, &args)),
                3 => {
                    let index = self
                        .arena
                        .coeff_of(args[2])
                        .and_then(|c| {
                            self.arena.coeff_to_i64(
                                if args[2].is_scratch() {
                                    zym_core::RegionKind::Scratch
                                } else {
                                    zym_core::RegionKind::Base
                                },
                                c,
                            )
                        })
                        .filter(|k| *k >= 0)
                        .ok_or_else(|| {
                            ParseError::new(
                                ParseErrorKind::UnexpectedToken,
                                0..0,
                                "RootOf index must be a non-negative integer",
                            )
                        })?;
                    Ok(build::root_of_expr(
                        self.arena,
                        args[0],
                        args[1],
                        index as usize,
                    ))
                }
                other => Err(arity_error(other)),
            },
            Structural::Complex => {
                if args.len() != 2 {
                    return Err(arity_error(args.len()));
                }
                Ok(build::ext_expr(
                    self.arena,
                    ExtKind::Complex,
                    0,
                    0,
                    0,
                    &args,
                ))
            }
            Structural::Logic(op) => Ok(build::ext_expr(
                self.arena,
                ExtKind::Logic,
                op as u16,
                0,
                0,
                &args,
            )),
        }
    }

    fn ext_u64(&self, id: ExprId, span: &Range<usize>) -> Result<u64, ParseError> {
        let coeff = self.arena.coeff_of(id).ok_or_else(|| {
            ParseError::new(
                ParseErrorKind::InvalidExt,
                span.clone(),
                "extension escape arguments must be exact integers",
            )
        })?;
        let value = self
            .arena
            .coeff_to_i64(crate::view::coeff_region(coeff), coeff)
            .filter(|v| *v >= 0)
            .ok_or_else(|| {
                ParseError::new(
                    ParseErrorKind::InvalidExt,
                    span.clone(),
                    "extension escape fields must be non-negative integers",
                )
            })?;
        Ok(value as u64)
    }

    // ------------------------------------------------------------------
    // Calculus forms
    // ------------------------------------------------------------------

    fn parse_integral(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let mut lower = None;
        let mut upper = None;
        loop {
            if self.eat(&TokKind::Underscore) {
                lower = Some(self.parse_tex_arg(depth)?);
            } else if self.eat(&TokKind::Caret) {
                upper = Some(self.parse_tex_arg(depth)?);
            } else {
                break;
            }
        }
        self.integral_depth += 1;
        let body_result = self.parse_expr(0, depth + 1);
        self.integral_depth -= 1;
        let body = body_result?;
        let var = self.expect_differential()?;
        let children: Vec<ExprId> = match (lower, upper) {
            (Some(lo), Some(hi)) => vec![body, var, lo, hi],
            (None, None) => vec![body, var],
            _ => {
                return Err(ParseError::new(
                    ParseErrorKind::Unsupported,
                    self.peek().span.clone(),
                    "an integral needs both bounds or neither",
                ))
            }
        };
        Ok(build::ext_expr(
            self.arena,
            ExtKind::Integral,
            0,
            0,
            0,
            &children,
        ))
    }

    fn at_differential_start(&self) -> bool {
        self.looks_like_differential(0)
    }

    fn looks_like_differential(&self, offset: usize) -> bool {
        match &self.peek_at(offset).kind {
            TokKind::Word(word) => {
                if word == "d" {
                    self.var_token_at(offset + 1)
                } else {
                    word.len() == 2
                        && word.as_bytes()[0] == b'd'
                        && (word.as_bytes()[1] as char).is_ascii_alphabetic()
                }
            }
            TokKind::Cmd(name) if name == "d" => self.var_token_at(offset + 1),
            TokKind::Cmd(name) if name == "mathrm" => {
                if !matches!(self.peek_at(offset + 1).kind, TokKind::LBrace) {
                    return false;
                }
                let mut cursor = offset + 2;
                let mut content = String::new();
                loop {
                    match &self.peek_at(cursor).kind {
                        TokKind::RBrace => break,
                        TokKind::Word(w) => content.push_str(w),
                        TokKind::Eof => return false,
                        _ => content.push_str("?"),
                    }
                    cursor += 1;
                }
                content == "d" && self.var_token_at(cursor + 1)
            }
            _ => false,
        }
    }

    fn var_token_at(&self, offset: usize) -> bool {
        match &self.peek_at(offset).kind {
            TokKind::Word(w) => !w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic()),
            TokKind::Cmd(name) => {
                is_greek(name)
                    || matches!(name.as_str(), "pi" | "infty" | "mathit" | "mathrm" | "text")
            }
            _ => false,
        }
    }

    fn expect_differential(&mut self) -> Result<ExprId, ParseError> {
        match self.token_kind() {
            TokKind::Word(word) if word == "d" => {
                self.advance();
                self.parse_var_symbol()
            }
            TokKind::Word(word)
                if word.len() == 2
                    && word.as_bytes()[0] == b'd'
                    && (word.as_bytes()[1] as char).is_ascii_alphabetic() =>
            {
                let token = self.advance();
                let name = &word[1..];
                let _ = token;
                Ok(build::sym_expr(self.arena, name))
            }
            TokKind::Cmd(name) if name == "d" => {
                self.advance();
                self.parse_var_symbol()
            }
            TokKind::Cmd(name) if name == "mathrm" => {
                self.advance();
                let span = self.read_raw_group_span()?;
                if self.unescape_raw(&span) != "d" {
                    return Err(ParseError::new(
                        ParseErrorKind::Unsupported,
                        span,
                        "expected a differential `\\mathrm{d}`",
                    ));
                }
                self.parse_var_symbol()
            }
            _ => Err(ParseError::new(
                ParseErrorKind::UnexpectedToken,
                self.peek().span.clone(),
                "expected a differential such as `dx` or `\\,d x`",
            )),
        }
    }

    /// Body of a prefix construct (`\lim`, `\sum`, `\prod`). A leading
    /// group is taken as the whole body, so the printer can delimit bodies
    /// with `\left(...\right)` and avoid greedy ambiguity.
    fn parse_prefixed_body(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        match self.token_kind() {
            TokKind::LParen => self.parse_paren_group(depth),
            TokKind::LBrace => self.parse_braced(depth),
            TokKind::Cmd(n) if n == "left" && matches!(self.peek_at(1).kind, TokKind::LParen) => {
                self.parse_left_right(depth)
            }
            _ => self.parse_expr(0, depth + 1),
        }
    }

    fn parse_limit(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        if !self.eat(&TokKind::Underscore) {
            return Err(ParseError::new(
                ParseErrorKind::Unsupported,
                self.peek().span.clone(),
                "`\\lim` requires a subscript (`\\lim_{x \\to a}`)",
            ));
        }
        let open = self.expect(&TokKind::LBrace, "`{`")?;
        let var = self.parse_var_symbol()?;
        if !(self.eat_cmd("to") || self.eat_cmd("rightarrow")) {
            return Err(self.unexpected("`\\to`"));
        }
        let point = self.parse_limit_point(depth)?;
        let direction = if matches!(self.peek().kind, TokKind::Caret) {
            self.advance();
            self.parse_limit_direction()?
        } else {
            0u16
        };
        if !self.eat(&TokKind::RBrace) {
            return Err(ParseError::new(
                ParseErrorKind::UnclosedDelimiter,
                open.span,
                "unclosed `\\lim_{`",
            ));
        }
        let body = self.parse_prefixed_body(depth)?;
        Ok(build::ext_expr(
            self.arena,
            ExtKind::Limit,
            direction,
            0,
            0,
            &[body, var, point],
        ))
    }

    fn parse_limit_point(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let negative = if self.eat(&TokKind::Minus) {
            true
        } else {
            self.eat(&TokKind::Plus);
            false
        };
        let base = self.parse_primary(depth)?;
        let mut point = if negative {
            build::neg_expr(self.arena, base)
        } else {
            base
        };
        if matches!(self.peek().kind, TokKind::Caret) && !self.direction_ahead() {
            let span = self.peek().span.clone();
            self.advance();
            let exp = self.parse_exponent(depth)?;
            point = build::pow_expr(self.arena, point, exp).map_err(|e| fault(e, span))?;
        }
        Ok(point)
    }

    fn direction_ahead(&self) -> bool {
        match self.peek_at(1).kind {
            TokKind::Plus | TokKind::Minus => true,
            TokKind::LBrace => {
                matches!(self.peek_at(2).kind, TokKind::Plus | TokKind::Minus)
                    && matches!(self.peek_at(3).kind, TokKind::RBrace)
            }
            _ => false,
        }
    }

    fn parse_limit_direction(&mut self) -> Result<u16, ParseError> {
        let braced = self.eat(&TokKind::LBrace);
        let direction = match self.peek().kind {
            TokKind::Plus => {
                self.advance();
                1
            }
            TokKind::Minus => {
                self.advance();
                2
            }
            _ => return Err(self.unexpected("`+` or `-`")),
        };
        if braced && !self.eat(&TokKind::RBrace) {
            return Err(self.unexpected("`}`"));
        }
        Ok(direction)
    }

    fn parse_sum_product(&mut self, is_sum: bool, depth: usize) -> Result<ExprId, ParseError> {
        let mut lower = None;
        let mut upper = None;
        loop {
            if self.eat(&TokKind::Underscore) {
                lower = Some(self.parse_sum_lower(depth)?);
            } else if self.eat(&TokKind::Caret) {
                upper = Some(self.parse_tex_arg(depth)?);
            } else {
                break;
            }
        }
        let Some((var, lo)) = lower else {
            return Err(ParseError::new(
                ParseErrorKind::Unsupported,
                self.peek().span.clone(),
                "a summation needs a lower bound (`\\sum_{k=a}^{b}`)",
            ));
        };
        let Some(hi) = upper else {
            return Err(ParseError::new(
                ParseErrorKind::Unsupported,
                self.peek().span.clone(),
                "a summation needs an upper bound (`\\sum_{k=a}^{b}`)",
            ));
        };
        let body = self.parse_prefixed_body(depth)?;
        let kind = if is_sum {
            ExtKind::Sum
        } else {
            ExtKind::Product
        };
        Ok(build::ext_expr(
            self.arena,
            kind,
            0,
            0,
            0,
            &[body, var, lo, hi],
        ))
    }

    fn parse_sum_lower(&mut self, depth: usize) -> Result<(ExprId, ExprId), ParseError> {
        let open = self.expect(&TokKind::LBrace, "`{`")?;
        let var = self.parse_var_symbol()?;
        if !self.eat(&TokKind::Eq) {
            return Err(self.unexpected("`=`"));
        }
        let lo = self.parse_expr(0, depth + 1)?;
        if !self.eat(&TokKind::RBrace) {
            return Err(ParseError::new(
                ParseErrorKind::UnclosedDelimiter,
                open.span,
                "unclosed summation lower bound",
            ));
        }
        Ok((var, lo))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Head {
    Builtin(FunKind),
    Special(zym_core::SpecialId),
    Structural(Structural),
    Custom,
}
