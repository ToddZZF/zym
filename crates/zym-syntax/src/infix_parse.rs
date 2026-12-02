//! Hand-written infix lexer and Pratt parser.

use std::ops::Range;

use zym_core::{Arena, ExprId, ExtKind, ExtNode, LogicOp, RelOp, SetOp, SpecialId};

use crate::build::{self, Fault};
use crate::error::{ParseError, ParseErrorKind};
use crate::num;
use crate::registry::{self, const_keyword, infix_structural, Structural, INFIX_SET_KEYWORDS};
use crate::ParseConfig;

const LOGIC_BP: u8 = 1;
const REL_BP: u8 = 2;
const ADD_BP: u8 = 10;
/// Circuit parallel sits strictly between additive and multiplicative.
const PARALLEL_BP: u8 = 15;
const MUL_BP: u8 = 20;
const UNARY_BP: u8 = 30;
const POW_BP: u8 = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
enum TokKind {
    Number(String),
    Ident(String),
    /// `\name`: a raw symbol / user function even if `name` is reserved.
    EscapedIdent(String),
    /// Backtick-quoted raw name.
    RawName(String),
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    DoubleStar,
    /// `||` (circuit parallel, or logical Or outside circuit mode).
    DoublePipe,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Eof,
}

struct Token {
    kind: TokKind,
    span: Range<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prev {
    Number,
    RParen,
    Other,
}

fn lex(src: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let start = i;
        let byte = bytes[i];
        // Unicode identifiers (the bound variable `ξ` of root objects is the
        // canonical case): a leading alphabetic character or underscore,
        // followed by alphanumerics or underscores.
        if !byte.is_ascii() {
            let ch = src[i..].chars().next().expect("char boundary");
            if ch.is_alphabetic() || ch == '_' {
                let mut j = i + ch.len_utf8();
                while j < bytes.len() {
                    let next = src[j..].chars().next().expect("char boundary");
                    if next.is_alphanumeric() || next == '_' {
                        j += next.len_utf8();
                    } else {
                        break;
                    }
                }
                tokens.push(Token {
                    kind: TokKind::Ident(src[start..j].to_string()),
                    span: start..j,
                });
                i = j;
                continue;
            }
        }
        match byte {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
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
                if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                    let mut j = i + 1;
                    if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
                        j += 1;
                    }
                    let digits_start = j;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    if j > digits_start {
                        i = j;
                    }
                }
                tokens.push(Token {
                    kind: TokKind::Number(src[start..i].to_string()),
                    span: start..i,
                });
            }
            b'A'..=b'Z' | b'a'..=b'z' | b'_' => {
                i += 1;
                // Continuation may be Unicode (`R_α`, `ω_0` after an ASCII
                // prefix); the lexer and `is_plain_ident` agree on
                // `is_alphanumeric() || '_'`.
                while i < bytes.len() {
                    let ch = src[i..].chars().next().expect("char boundary");
                    if ch.is_alphanumeric() || ch == '_' {
                        i += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                tokens.push(Token {
                    kind: TokKind::Ident(src[start..i].to_string()),
                    span: start..i,
                });
            }
            b'\\' => {
                let mut j = i + 1;
                if j >= bytes.len() || !(bytes[j].is_ascii_alphabetic() || bytes[j] == b'_') {
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedToken,
                        start..(start + 1),
                        "a backslash must be followed by an identifier",
                    ));
                }
                j += 1;
                while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                    j += 1;
                }
                tokens.push(Token {
                    kind: TokKind::EscapedIdent(src[i + 1..j].to_string()),
                    span: start..j,
                });
                i = j;
            }
            b'`' => {
                let mut name = String::new();
                let mut j = i + 1;
                let mut closed = false;
                while j < bytes.len() {
                    match bytes[j] {
                        b'`' => {
                            closed = true;
                            j += 1;
                            break;
                        }
                        b'\\' if j + 1 < bytes.len() => {
                            let escaped = src[j + 1..].chars().next().expect("char");
                            name.push(escaped);
                            j += 1 + escaped.len_utf8();
                        }
                        _ => {
                            let ch = src[j..].chars().next().expect("char");
                            name.push(ch);
                            j += ch.len_utf8();
                        }
                    }
                }
                if !closed {
                    return Err(ParseError::new(
                        ParseErrorKind::UnclosedDelimiter,
                        start..bytes.len(),
                        "unterminated backtick-quoted name",
                    ));
                }
                tokens.push(Token {
                    kind: TokKind::RawName(name),
                    span: start..j,
                });
                i = j;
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
            b',' => {
                tokens.push(Token {
                    kind: TokKind::Comma,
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
                if i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    tokens.push(Token {
                        kind: TokKind::DoubleStar,
                        span: start..start + 2,
                    });
                    i += 2;
                } else {
                    tokens.push(Token {
                        kind: TokKind::Star,
                        span: start..start + 1,
                    });
                    i += 1;
                }
            }
            b'|' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'|' {
                    tokens.push(Token {
                        kind: TokKind::DoublePipe,
                        span: start..start + 2,
                    });
                    i += 2;
                } else {
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedToken,
                        start..start + 1,
                        "`|` must be doubled as `||`",
                    ));
                }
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
            b'=' => {
                let end = if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    i + 2
                } else {
                    i + 1
                };
                tokens.push(Token {
                    kind: TokKind::EqEq,
                    span: start..end,
                });
                i = end;
            }
            b'!' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    tokens.push(Token {
                        kind: TokKind::NotEq,
                        span: start..start + 2,
                    });
                    i += 2;
                } else {
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedToken,
                        start..start + 1,
                        "`!` must be followed by `=`",
                    ));
                }
            }
            b'<' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    tokens.push(Token {
                        kind: TokKind::Le,
                        span: start..start + 2,
                    });
                    i += 2;
                } else {
                    tokens.push(Token {
                        kind: TokKind::Lt,
                        span: start..start + 1,
                    });
                    i += 1;
                }
            }
            b'>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    tokens.push(Token {
                        kind: TokKind::Ge,
                        span: start..start + 2,
                    });
                    i += 2;
                } else {
                    tokens.push(Token {
                        kind: TokKind::Gt,
                        span: start..start + 1,
                    });
                    i += 1;
                }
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

#[derive(Clone, Copy)]
enum OpKind {
    Negate,
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Parallel,
    Logic(LogicOp),
    Relation(RelOp),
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
    cfg: &'c ParseConfig,
    src: &'s str,
    tokens: Vec<Token>,
    pos: usize,
    prev: Prev,
    frames: usize,
    max_frames: usize,
    operands: Vec<ExprId>,
    ops: Vec<OpEntry>,
    stack_base: usize,
}

/// Parses an infix expression with the default configuration.
pub fn parse_infix(arena: &Arena, src: &str) -> Result<ExprId, ParseError> {
    parse_infix_with_config(arena, src, &ParseConfig::default())
}

/// Parses an infix expression.
pub fn parse_infix_with_config(
    arena: &Arena,
    src: &str,
    cfg: &ParseConfig,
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
        prev: Prev::Other,
        frames: 0,
        max_frames: cfg.max_depth.saturating_mul(8).max(1024),
        operands: Vec::with_capacity(8),
        ops: Vec::with_capacity(8),
        stack_base: 0,
    };
    let anchor = 0u8;
    parser.stack_base = &anchor as *const u8 as usize;
    let id = parser.parse_expr(0, 0)?;
    if !matches!(parser.peek().kind, TokKind::Eof) {
        let token = &parser.tokens[parser.pos];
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

impl Parser<'_, '_, '_> {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.pos].clone_taken();
        self.pos += 1;
        self.prev = match token.kind {
            TokKind::Number(_) => Prev::Number,
            TokKind::RParen => Prev::RParen,
            _ => Prev::Other,
        };
        token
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

    fn enter(&mut self, depth: usize) -> Result<(), ParseError> {
        if depth > self.cfg.max_depth {
            return Err(self.depth_error());
        }
        let probe = 0u8;
        let used = self.stack_base.abs_diff(&probe as *const u8 as usize);
        if used > self.stack_budget() {
            return Err(self.stack_error());
        }
        self.frames += 1;
        if self.frames > self.max_frames {
            return Err(self.depth_error());
        }
        Ok(())
    }

    fn expect(&mut self, kind: TokKind, what: &'static str) -> Result<Token, ParseError> {
        if std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(&kind) {
            Ok(self.advance())
        } else {
            Err(self.unexpected(what))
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

    fn parse_expr(&mut self, min_bp: u8, depth: usize) -> Result<ExprId, ParseError> {
        self.enter(depth)?;
        let operand_base = self.operands.len();
        let op_base = self.ops.len();
        if matches!(self.peek().kind, TokKind::Minus | TokKind::Plus) {
            self.parse_operand(depth)?;
        } else {
            let atom = self.parse_atom(depth)?;
            self.operands.push(atom);
        }
        loop {
            let Some(entry) = self.peek_binary(min_bp) else {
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
                return Err(ParseError::new(
                    ParseErrorKind::ChainedRelation,
                    entry.span,
                    "relations are non-associative; parenthesize an operand",
                ));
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
                let atom = self.parse_atom(depth)?;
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
        let atom = self.parse_atom(depth)?;
        self.operands.push(atom);
        Ok(())
    }

    fn peek_binary(&self, min_bp: u8) -> Option<OpEntry> {
        let span = self.peek().span.clone();
        let make = |kind: OpKind, lbp: u8, right_assoc: bool, implicit: bool| OpEntry {
            kind,
            lbp,
            right_assoc,
            implicit,
            span: span.clone(),
        };
        let entry = match &self.peek().kind {
            TokKind::Plus => make(OpKind::Add, ADD_BP, false, false),
            TokKind::Minus => make(OpKind::Sub, ADD_BP, false, false),
            TokKind::Star => make(OpKind::Mul, MUL_BP, false, false),
            TokKind::Slash => make(OpKind::Div, MUL_BP, false, false),
            TokKind::Caret | TokKind::DoubleStar => make(OpKind::Pow, POW_BP, true, false),
            TokKind::DoublePipe => {
                if self.cfg.circuit_parallel_op {
                    make(OpKind::Parallel, PARALLEL_BP, false, false)
                } else {
                    make(OpKind::Logic(LogicOp::Or), LOGIC_BP, false, false)
                }
            }
            TokKind::EqEq => make(OpKind::Relation(RelOp::Eq), REL_BP, false, false),
            TokKind::NotEq => make(OpKind::Relation(RelOp::Ne), REL_BP, false, false),
            TokKind::Lt => make(OpKind::Relation(RelOp::Lt), REL_BP, false, false),
            TokKind::Le => make(OpKind::Relation(RelOp::Le), REL_BP, false, false),
            TokKind::Gt => make(OpKind::Relation(RelOp::Gt), REL_BP, false, false),
            TokKind::Ge => make(OpKind::Relation(RelOp::Ge), REL_BP, false, false),
            TokKind::Ident(_) | TokKind::LParen
                if self.cfg.implicit_mul && self.implicit_mul_ahead() =>
            {
                make(OpKind::Mul, MUL_BP, false, true)
            }
            _ => return None,
        };
        if entry.lbp < min_bp {
            return None;
        }
        Some(entry)
    }

    fn consume_binary(&mut self, entry: &OpEntry) {
        if entry.implicit {
            return;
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
                    OpKind::Parallel => build::parallel_expr(self.arena, &[lhs, rhs]),
                    OpKind::Logic(op) => {
                        build::ext_expr(self.arena, ExtKind::Logic, op as u16, 0, 0, &[lhs, rhs])
                    }
                    OpKind::Relation(op) => {
                        build::ext_expr(self.arena, ExtKind::Relation, op as u16, 0, 0, &[lhs, rhs])
                    }
                    OpKind::Negate => unreachable!("handled above"),
                };
                self.operands.push(value);
            }
        }
        Ok(())
    }

    fn implicit_mul_ahead(&self) -> bool {
        let next = &self.peek().kind;
        matches!(next, TokKind::Ident(_) | TokKind::LParen)
            && matches!(self.prev, Prev::Number | Prev::RParen)
    }

    fn parse_atom(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        match self.peek().kind.clone() {
            TokKind::Number(text) => {
                let span = self.peek().span.clone();
                self.advance();
                let coeff = num::decimal_coeff(self.arena, &text).ok_or_else(|| {
                    ParseError::new(
                        ParseErrorKind::InvalidNumber,
                        span.clone(),
                        format!("`{text}` is not an exact decimal literal"),
                    )
                })?;
                Ok(build::coeff_expr(self.arena, coeff))
            }
            TokKind::Ident(name) => {
                let span = self.peek().span.clone();
                self.advance();
                if matches!(self.peek().kind, TokKind::LParen) {
                    self.parse_call(Head::resolve(&name), &name, span, depth)
                } else if let Some(&(_, op)) = INFIX_SET_KEYWORDS.iter().find(|(n, _)| *n == name) {
                    Ok(build::ext_expr(
                        self.arena,
                        ExtKind::Set,
                        op as u16,
                        0,
                        0,
                        &[],
                    ))
                } else if let Some(constant) =
                    const_keyword(&name, self.cfg.e_as_constant, self.cfg.i_as_constant)
                {
                    Ok(build::const_expr(self.arena, constant))
                } else {
                    Ok(build::sym_expr(self.arena, &name))
                }
            }
            TokKind::EscapedIdent(name) | TokKind::RawName(name) => {
                let span = self.peek().span.clone();
                self.advance();
                if matches!(self.peek().kind, TokKind::LParen) {
                    self.parse_call(Head::Custom, &name, span, depth)
                } else {
                    Ok(build::sym_expr(self.arena, &name))
                }
            }
            TokKind::LParen => self.parse_paren_or_interval(depth),
            TokKind::LBracket => self.parse_interval(false, depth),
            TokKind::LBrace => self.parse_finite_set(depth),
            _ => Err(self.unexpected("an expression")),
        }
    }

    fn parse_paren_or_interval(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let open = self.advance();
        if matches!(self.peek().kind, TokKind::RParen) {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedToken,
                self.peek().span.clone(),
                "empty parentheses are not an expression",
            ));
        }
        let first = self.parse_expr(0, depth + 1)?;
        if matches!(self.peek().kind, TokKind::Comma) {
            self.advance();
            let second = self.parse_expr(0, depth + 1)?;
            let right_open = match self.peek().kind {
                TokKind::RParen => true,
                TokKind::RBracket => false,
                _ => {
                    return Err(ParseError::new(
                        ParseErrorKind::UnclosedDelimiter,
                        open.span.clone(),
                        "interval opened with `(` is not closed by `)` or `]`",
                    ))
                }
            };
            self.advance();
            let aux = SetOp::INTERVAL_LEFT_OPEN
                | if right_open {
                    SetOp::INTERVAL_RIGHT_OPEN
                } else {
                    0
                };
            return Ok(build::ext_expr(
                self.arena,
                ExtKind::Set,
                SetOp::Interval as u16,
                aux,
                0,
                &[first, second],
            ));
        }
        if !matches!(self.peek().kind, TokKind::RParen) {
            return Err(ParseError::new(
                ParseErrorKind::UnclosedDelimiter,
                open.span.clone(),
                "unclosed `(`",
            ));
        }
        self.advance();
        Ok(first)
    }

    fn parse_interval(&mut self, left_open: bool, depth: usize) -> Result<ExprId, ParseError> {
        let open = self.advance();
        let first = self.parse_expr(0, depth + 1)?;
        if !matches!(self.peek().kind, TokKind::Comma) {
            return Err(ParseError::new(
                ParseErrorKind::UnexpectedToken,
                open.span.clone(),
                "expected `,` in an interval",
            ));
        }
        self.advance();
        let second = self.parse_expr(0, depth + 1)?;
        let right_open = match self.peek().kind {
            TokKind::RBracket => false,
            TokKind::RParen => true,
            _ => {
                return Err(ParseError::new(
                    ParseErrorKind::UnclosedDelimiter,
                    open.span.clone(),
                    "interval opened with `[` is not closed by `]` or `)`",
                ))
            }
        };
        self.advance();
        let mut aux = 0u32;
        if left_open {
            aux |= SetOp::INTERVAL_LEFT_OPEN;
        }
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

    fn parse_finite_set(&mut self, depth: usize) -> Result<ExprId, ParseError> {
        let open = self.advance();
        if matches!(self.peek().kind, TokKind::RBrace) {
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
        if !matches!(self.peek().kind, TokKind::RBrace) {
            return Err(ParseError::new(
                ParseErrorKind::UnclosedDelimiter,
                open.span.clone(),
                "unclosed `{`",
            ));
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

    fn parse_arg_list(&mut self, depth: usize) -> Result<Vec<ExprId>, ParseError> {
        let open = self.advance(); // '('
        let mut args = Vec::new();
        if matches!(self.peek().kind, TokKind::RParen) {
            self.advance();
            return Ok(args);
        }
        loop {
            args.push(self.parse_expr(0, depth + 1)?);
            if matches!(self.peek().kind, TokKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        if !matches!(self.peek().kind, TokKind::RParen) {
            return Err(ParseError::new(
                ParseErrorKind::UnclosedDelimiter,
                open.span,
                "unclosed function call",
            ));
        }
        self.advance();
        Ok(args)
    }

    fn parse_call(
        &mut self,
        head: Head,
        name: &str,
        span: Range<usize>,
        depth: usize,
    ) -> Result<ExprId, ParseError> {
        match head {
            Head::Builtin(fun) => {
                let args = self.parse_arg_list(depth)?;
                if args.len() != 1 {
                    return Err(ParseError::new(
                        ParseErrorKind::WrongArity,
                        span,
                        format!("`{name}` takes exactly one argument, found {}", args.len()),
                    ));
                }
                Ok(build::fun_expr(self.arena, fun, args[0]))
            }
            Head::Special(special) => {
                let args = self.parse_arg_list(depth)?;
                Ok(build::ext_expr(
                    self.arena,
                    ExtKind::Special,
                    special as u16,
                    0,
                    0,
                    &args,
                ))
            }
            Head::Structural(structural) => self.parse_structural(structural, name, span, depth),
            Head::Custom => {
                let args = self.parse_arg_list(depth)?;
                Ok(build::custom_fun_expr(self.arena, name, &args))
            }
        }
    }

    fn parse_structural(
        &mut self,
        structural: Structural,
        name: &str,
        span: Range<usize>,
        depth: usize,
    ) -> Result<ExprId, ParseError> {
        if structural == Structural::Float {
            let value = self.parse_float_literal(span.clone())?;
            return Ok(build::float_expr(self.arena, value));
        }
        if structural == Structural::BigFloat {
            let value = self.parse_bigfloat_literal(span.clone())?;
            return Ok(build::bigfloat_expr(self.arena, value));
        }
        let args = self.parse_arg_list(depth)?;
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
                // The escape must not numerically fold; only reject patterns
                // the canonical `Pow` type cannot represent.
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
            Structural::Float => unreachable!("handled above"),
            Structural::BigFloat => unreachable!("handled above"),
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
            Structural::Parallel => {
                if args.is_empty() {
                    return Err(arity_error(0));
                }
                Ok(build::parallel_expr(self.arena, &args))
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
            Structural::Limit | Structural::LimitRight | Structural::LimitLeft => {
                if args.len() != 3 {
                    return Err(arity_error(args.len()));
                }
                let sub = match structural {
                    Structural::Limit => 0,
                    Structural::LimitRight => 1,
                    _ => 2,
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
                // Legacy `RootOf(poly, index)` encoding.
                2 => Ok(build::ext_expr(self.arena, ExtKind::RootOf, 0, 0, 0, &args)),
                // Modern `RootOf(poly, var, index)` encoding.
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

    fn parse_float_literal(&mut self, span: Range<usize>) -> Result<f64, ParseError> {
        // `float(<f64 literal>)`: read the raw text between the parentheses so
        // exotic bit patterns (`-0.0`, `NaN`, `inf`, `1e300`) survive.
        let open = self.expect(TokKind::LParen, "`(`")?;
        let mut text = String::new();
        loop {
            match &self.peek().kind {
                TokKind::RParen => {
                    self.advance();
                    break;
                }
                TokKind::Eof => {
                    return Err(ParseError::new(
                        ParseErrorKind::UnclosedDelimiter,
                        open.span,
                        "unclosed `float(`",
                    ))
                }
                _ => {
                    let token = self.advance();
                    text.push_str(self.source_slice(&token.span));
                }
            }
        }
        text.retain(|c| !c.is_whitespace());
        let value = text.parse::<f64>().map_err(|_| {
            ParseError::new(
                ParseErrorKind::InvalidNumber,
                span,
                format!("`{text}` is not a valid f64 literal"),
            )
        })?;
        Ok(value)
    }

    fn parse_bigfloat_literal(
        &mut self,
        span: Range<usize>,
    ) -> Result<zym_core::BigFloat, ParseError> {
        // `bigfloat(<prec>, <decimal>)`: raw text preserves every digit.
        let open = self.expect(TokKind::LParen, "`(`")?;
        let mut text = String::new();
        loop {
            match &self.peek().kind {
                TokKind::RParen => {
                    self.advance();
                    break;
                }
                TokKind::Eof => {
                    return Err(ParseError::new(
                        ParseErrorKind::UnclosedDelimiter,
                        open.span,
                        "unclosed `bigfloat(`",
                    ))
                }
                _ => {
                    let token = self.advance();
                    text.push_str(self.source_slice(&token.span));
                }
            }
        }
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

    fn source_slice(&self, span: &Range<usize>) -> &str {
        &self.src[span.clone()]
    }
}

#[derive(Clone, Copy)]
enum Head {
    Builtin(zym_core::FunKind),
    Special(SpecialId),
    Structural(Structural),
    Custom,
}

impl Head {
    fn resolve(name: &str) -> Self {
        if let Some(fun) = registry::builtin_fun(name) {
            return Head::Builtin(fun);
        }
        if let Some(special) = registry::special_fun(name) {
            return Head::Special(special);
        }
        if let Some(structural) = infix_structural(name) {
            return Head::Structural(structural);
        }
        // A plain identifier that is not a known call head is a user function.
        Head::Custom
    }
}

impl Token {
    fn clone_taken(&self) -> Token {
        Token {
            kind: self.kind.clone(),
            span: self.span.clone(),
        }
    }
}
