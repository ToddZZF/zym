//! Explicit-stack infix printer with minimal parentheses.

use std::fmt::Write as _;

use zym_core::{Arena, ConstId, ExprId, ExtKind, LogicOp, Op, RelOp, SetOp, SpecialId};

use crate::registry::{
    const_name, fun_name, infix_reserved_call, infix_reserved_symbol, is_plain_ident, logic_name,
    rel_to_infix, special_name, INFIX_SET_KEYWORDS,
};
use crate::view::{self, DenItem};
use crate::FormatConfig;

const REL: u8 = 2;
const ADD: u8 = 10;
const PARALLEL: u8 = 15;
const MUL: u8 = 20;
const POW: u8 = 40;
const ATOM: u8 = 50;

const INTERVAL_FLAGS: u32 = SetOp::INTERVAL_LEFT_OPEN | SetOp::INTERVAL_RIGHT_OPEN;

enum Task {
    /// Print a child expression with the given precedence requirement.
    Node {
        id: ExprId,
        abs: bool,
        prec: u8,
        sens: bool,
    },
    Lit(&'static str),
    Owned(String),
}

struct Ctx<'a> {
    arena: &'a Arena,
    cfg: &'a FormatConfig,
}

/// Formats `id` as an infix expression (`Pretty` order).
pub fn format_infix(arena: &Arena, id: ExprId) -> String {
    format_infix_with_config(arena, id, &FormatConfig::default())
}

/// Formats `id` as an infix expression with an explicit configuration.
pub fn format_infix_with_config(arena: &Arena, id: ExprId, cfg: &FormatConfig) -> String {
    let mut out = String::new();
    format_infix_into(arena, id, cfg, &mut out);
    out
}

/// Appends the infix form of `id` to `out` (the buffer is not cleared).
pub fn format_infix_into(arena: &Arena, id: ExprId, cfg: &FormatConfig, out: &mut String) {
    let start = out.len();
    format_infix_core(arena, id, cfg, out);
    if cfg.compact {
        compact_in_place(out, start);
    }
}

/// Drops cosmetic spaces in the region `out[start..]`.
fn compact_in_place(out: &mut String, start: usize) {
    let tail = &out[start..];
    if !tail.contains(" + ")
        && !tail.contains(" - ")
        && !tail.contains(", ")
        && !tail.contains(" || ")
    {
        return;
    }
    let mut compact = tail.to_string();
    for (from, to) in [(" || ", "||"), (" + ", "+"), (" - ", "-"), (", ", ",")] {
        compact = compact.replace(from, to);
    }
    out.truncate(start);
    out.push_str(&compact);
}

fn format_infix_core(arena: &Arena, id: ExprId, cfg: &FormatConfig, out: &mut String) {
    let ctx = Ctx { arena, cfg };
    let mut stack: Vec<Task> = Vec::with_capacity(32);
    let mut scratch: Vec<Task> = Vec::with_capacity(32);
    stack.push(Task::Node {
        id,
        abs: false,
        prec: 0,
        sens: false,
    });
    while let Some(task) = stack.pop() {
        match task {
            Task::Lit(text) => out.push_str(text),
            Task::Owned(text) => out.push_str(&text),
            Task::Node {
                id,
                abs,
                prec,
                sens,
            } => {
                let show_neg = view::leading_neg(arena, id) && !abs;
                let my_prec = prec_of(&ctx, id);
                let wrap = my_prec < prec || (sens && show_neg);
                if wrap {
                    out.push('(');
                }
                if show_neg {
                    out.push('-');
                }
                scratch.clear();
                expand_into(&ctx, id, &mut scratch, out);
                if wrap {
                    scratch.push(Task::Lit(")"));
                }
                while let Some(task) = scratch.pop() {
                    stack.push(task);
                }
            }
        }
    }
}

/// Appends tasks in execution order; the enclosing `Task::Node` handler
/// reverses the finished tail once before putting it on the work stack.
fn push_seq(stack: &mut Vec<Task>, tasks: Vec<Task>) {
    stack.extend(tasks);
}

fn child(id: ExprId, prec: u8, sens: bool) -> Task {
    Task::Node {
        id,
        abs: false,
        prec,
        sens,
    }
}

fn prec_of(ctx: &Ctx<'_>, id: ExprId) -> u8 {
    match ctx.arena.op(id) {
        Op::Zero | Op::Int | Op::Sym | Op::Fun => ATOM,
        Op::Rat => MUL,
        Op::Add => ADD,
        Op::Mul => MUL,
        Op::Pow => {
            if view::numeric_pow_escape(ctx.arena, id) {
                ATOM
            } else if ctx.cfg.pretty_fractional_roots && view::half_pow(ctx.arena, id).is_some() {
                ATOM
            } else if view::negative_pow_parts(ctx.arena, id).is_some() {
                MUL
            } else {
                POW
            }
        }
        Op::Ext => match ctx.arena.ext_of(id).map(|e| e.kind) {
            Some(ExtKind::Relation) => REL,
            Some(ExtKind::Parallel) if ctx.cfg.circuit_parallel_op => PARALLEL,
            _ => ATOM,
        },
    }
}

/// Whether `id` prints with a denominator (so a `||` branch should be
/// parenthesized for visual clarity).
fn has_denominator(arena: &Arena, id: ExprId) -> bool {
    match arena.op(id) {
        Op::Pow => view::negative_pow_parts(arena, id).is_some(),
        Op::Mul => arena
            .children_of(id)
            .iter()
            .any(|&c| view::negative_pow_parts(arena, c).is_some()),
        _ => false,
    }
}

fn expand_into(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    match ctx.arena.op(id) {
        Op::Zero => out.push('0'),
        Op::Int | Op::Rat => {
            let coeff = ctx.arena.coeff_of(id).expect("numeric leaf");
            let text = ctx.arena.coeff_to_string(coeff);
            out.push_str(text.strip_prefix('-').unwrap_or(&text));
        }
        Op::Sym => write_symbol(ctx, id, out),
        Op::Fun => expand_fun(ctx, id, stack, out),
        Op::Add => expand_add(ctx, id, stack),
        Op::Mul => expand_mul(ctx, id, stack, out),
        Op::Pow => expand_pow(ctx, id, stack, out),
        Op::Ext => expand_ext(ctx, id, stack, out),
    }
}

fn pow_op(cfg: &FormatConfig) -> &'static str {
    if cfg.sympy_style {
        "**"
    } else {
        "^"
    }
}

fn write_symbol(ctx: &Ctx<'_>, id: ExprId, out: &mut String) {
    let name = view::sym_name(ctx.arena, id);
    if ctx.cfg.sympy_style {
        // SymPy prints the symbol name verbatim, even when it collides with a
        // Zym reserved keyword.
        out.push_str(name);
        return;
    }
    if is_plain_ident(name)
        && !infix_reserved_symbol(name, ctx.cfg.e_as_constant, ctx.cfg.i_as_constant)
    {
        out.push_str(name);
    } else {
        out.push('`');
        write_raw_escaped(out, name);
        out.push('`');
    }
}

fn write_raw_escaped(out: &mut String, text: &str) {
    for ch in text.chars() {
        if ch == '`' || ch == '\\' {
            out.push('\\');
        }
        out.push(ch);
    }
}

fn write_custom_fun_name(name: &str, out: &mut String, sympy_style: bool) {
    if sympy_style {
        out.push_str(name);
        return;
    }
    if is_plain_ident(name) && !infix_reserved_call(name) {
        out.push_str(name);
    } else if is_plain_ident(name) {
        out.push('\\');
        out.push_str(name);
    } else {
        out.push('`');
        write_raw_escaped(out, name);
        out.push('`');
    }
}

fn expand_fun(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    let args = ctx.arena.children_of(id);
    if let Some(fun) = ctx.arena.fun_kind(id) {
        out.push_str(fun_name(fun));
    } else if let Some(sym) = ctx.arena.fun_custom_symbol(id) {
        let name = ctx.arena.symbols.name(sym);
        write_custom_fun_name(name, out, ctx.cfg.sympy_style);
    } else {
        out.push_str("fun");
    }
    out.push('(');
    let mut tasks = Vec::with_capacity(args.len() * 2 + 1);
    for (i, &arg) in args.iter().enumerate() {
        if i > 0 {
            tasks.push(Task::Lit(", "));
        }
        tasks.push(child(arg, 0, false));
    }
    tasks.push(Task::Lit(")"));
    push_seq(stack, tasks);
}

fn expand_add(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>) {
    let terms = view::add_terms(ctx.arena, id, ctx.cfg.order);
    let mut tasks = Vec::with_capacity(terms.len() * 2);
    for (i, term) in terms.iter().enumerate() {
        if i > 0 {
            tasks.push(Task::Lit(if term.neg { " - " } else { " + " }));
        } else if term.neg {
            tasks.push(Task::Lit("-"));
        }
        tasks.push(Task::Node {
            id: term.id,
            abs: term.neg,
            prec: ADD,
            sens: false,
        });
    }
    push_seq(stack, tasks);
}

fn expand_mul(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    let view = view::mul_view(ctx.arena, id, ctx.cfg.order);
    let coefficient_den = view.coeff.as_ref().and_then(|parts| parts.den.clone());
    if let (Some(coefficient_den), Some(first)) = (coefficient_den.as_deref(), view.den.first()) {
        // Merge the rational coefficient denominator in front of the first
        // symbolic denominator: `16/(3*(x - 2))`, not `16/((x - 2)*3)`.
        // Remaining denominator factors stay chained (`1/(3*x)/y`) so
        // `1/(a*b)` and `1/a/b` keep distinct printed forms.
        let mut tasks: Vec<Task> = Vec::with_capacity(view.num.len() + view.den.len() * 3 + 6);
        let mut has_num = false;
        if let Some(parts) = &view.coeff {
            let show = parts.num != "1" || (view.num.is_empty() && view.den.is_empty());
            if show {
                out.push_str(&parts.num);
                has_num = true;
            }
        }
        for &factor in &view.num {
            if has_num {
                tasks.push(Task::Lit("*"));
            }
            has_num = true;
            tasks.push(child(factor, MUL + 1, true));
        }
        if !has_num {
            tasks.push(Task::Lit("1"));
        }
        tasks.push(Task::Lit("/("));
        tasks.push(Task::Owned(coefficient_den.to_owned()));
        tasks.push(Task::Lit("*"));
        push_den_item_at(&mut tasks, first, MUL, pow_op(ctx.cfg));
        tasks.push(Task::Lit(")"));
        for item in &view.den[1..] {
            tasks.push(Task::Lit("/"));
            push_den_item(&mut tasks, item, pow_op(ctx.cfg));
        }
        push_seq(stack, tasks);
        return;
    }
    let mut tasks: Vec<Task> = Vec::with_capacity(view.num.len() + view.den.len() * 3 + 4);
    let mut has_num = false;
    if let Some(parts) = &view.coeff {
        let show = parts.num != "1" || (view.num.is_empty() && view.den.is_empty());
        if show {
            out.push_str(&parts.num);
            has_num = true;
        }
    }
    for &factor in &view.num {
        if has_num {
            tasks.push(Task::Lit("*"));
        }
        has_num = true;
        tasks.push(child(factor, MUL + 1, true));
    }
    if !has_num {
        tasks.push(Task::Lit("1"));
    }
    let coefficient_den = view.coeff.as_ref().and_then(|parts| parts.den.clone());
    let denominator_count = view.den.len() + usize::from(coefficient_den.is_some());
    if denominator_count == 1 {
        // A single denominator factor keeps the compact `numerator/denominator`
        // form (`x/(a + s)`).
        tasks.push(Task::Lit("/"));
        if let Some(item) = view.den.first() {
            push_den_item(&mut tasks, item, pow_op(ctx.cfg));
        } else if let Some(den) = &coefficient_den {
            tasks.push(Task::Owned(den.clone()));
        }
    } else if denominator_count > 1 {
        // SymPy groups several denominator factors into one parenthesised
        // product: `1/((a + s)*(b + s))`, not `1/(a + s)/(b + s)`.
        tasks.push(Task::Lit("/"));
        tasks.push(Task::Lit("("));
        let mut first = true;
        for item in &view.den {
            if !first {
                tasks.push(Task::Lit("*"));
            }
            first = false;
            push_den_item(&mut tasks, item, pow_op(ctx.cfg));
        }
        if let Some(den) = &coefficient_den {
            if !first {
                tasks.push(Task::Lit("*"));
            }
            tasks.push(Task::Owned(den.clone()));
        }
        tasks.push(Task::Lit(")"));
    }
    push_seq(stack, tasks);
}

fn push_den_item(tasks: &mut Vec<Task>, item: &DenItem, pow_op: &'static str) {
    if item.exp == 1 {
        tasks.push(child(item.base, MUL + 1, true));
    } else {
        tasks.push(child(item.base, ATOM, true));
        tasks.push(Task::Lit(pow_op));
        tasks.push(Task::Owned(item.exp.to_string()));
    }
}

/// Renders one denominator item with an explicit base precedence.
///
/// Used when a rational coefficient denominator is merged in front of it:
/// `base_prec = MUL` parenthesizes sums (`3*(x - 2)`) but keeps products bare
/// (`3*x*y`).
fn push_den_item_at(tasks: &mut Vec<Task>, item: &DenItem, base_prec: u8, pow_op: &'static str) {
    if item.exp == 1 {
        tasks.push(child(item.base, base_prec, true));
    } else {
        tasks.push(child(item.base, ATOM, true));
        tasks.push(Task::Lit(pow_op));
        tasks.push(Task::Owned(item.exp.to_string()));
    }
}

fn expand_pow(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    let children = ctx.arena.children_of(id);
    if view::numeric_pow_escape(ctx.arena, id) {
        if ctx.cfg.sympy_style {
            push_seq(
                stack,
                vec![
                    child(children[0], ATOM, true),
                    Task::Lit("**"),
                    child(children[1], POW, true),
                ],
            );
            return;
        }
        out.push_str("pow(");
        push_seq(
            stack,
            vec![
                child(children[0], 0, false),
                Task::Lit(", "),
                child(children[1], 0, false),
                Task::Lit(")"),
            ],
        );
        return;
    }
    if ctx.cfg.pretty_fractional_roots {
        if let Some(base) = view::half_pow(ctx.arena, id) {
            out.push_str("sqrt(");
            push_seq(stack, vec![child(base, 0, false), Task::Lit(")")]);
            return;
        }
    }
    if let Some((base, exp)) = view::negative_pow_parts(ctx.arena, id) {
        out.push_str("1/");
        let mut tasks = Vec::new();
        if exp == 1 {
            tasks.push(child(base, MUL + 1, true));
        } else {
            tasks.push(child(base, ATOM, true));
            tasks.push(Task::Lit(pow_op(ctx.cfg)));
            tasks.push(Task::Owned(exp.to_string()));
        }
        push_seq(stack, tasks);
        return;
    }
    // a^b with the base wrapped when it is composite or signed, and the
    // exponent parenthesized unless it is atomic or a power.
    let mut tasks = Vec::with_capacity(4);
    tasks.push(child(children[0], ATOM, true));
    tasks.push(Task::Lit(pow_op(ctx.cfg)));
    tasks.push(child(children[1], POW, true));
    push_seq(stack, tasks);
}

fn write_const(ctx: &Ctx<'_>, id: ConstId, out: &mut String) {
    match id {
        ConstId::E if !ctx.cfg.e_as_constant => out.push_str("const_e"),
        ConstId::I if !ctx.cfg.i_as_constant => out.push_str("const_i"),
        _ => out.push_str(const_name(id)),
    }
}

fn expand_ext(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    let arena = ctx.arena;
    let Some(ext) = arena.ext_of(id) else {
        out.push_str("ext(0, 0, 0, 0)");
        return;
    };
    let children = arena.children_of(id);
    if ctx.cfg.sympy_style {
        match ext.kind {
            ExtKind::Integral if children.len() == 2 || children.len() == 4 => {
                out.push_str("Integral(");
                let mut tasks = vec![child(children[0], 0, false)];
                if children.len() == 2 {
                    tasks.push(Task::Lit(", "));
                    tasks.push(child(children[1], 0, false));
                } else {
                    tasks.push(Task::Lit(", ("));
                    tasks.push(child(children[1], 0, false));
                    tasks.push(Task::Lit(", "));
                    tasks.push(child(children[2], 0, false));
                    tasks.push(Task::Lit(", "));
                    tasks.push(child(children[3], 0, false));
                    tasks.push(Task::Lit(")"));
                }
                tasks.push(Task::Lit(")"));
                push_seq(stack, tasks);
                return;
            }
            ExtKind::Sum | ExtKind::Product if children.len() == 4 => {
                out.push_str(if ext.kind == ExtKind::Sum {
                    "Sum("
                } else {
                    "Product("
                });
                push_seq(
                    stack,
                    vec![
                        child(children[0], 0, false),
                        Task::Lit(", ("),
                        child(children[1], 0, false),
                        Task::Lit(", "),
                        child(children[2], 0, false),
                        Task::Lit(", "),
                        child(children[3], 0, false),
                        Task::Lit("))"),
                    ],
                );
                return;
            }
            ExtKind::Limit if children.len() == 3 => {
                out.push_str("Limit(");
                push_seq(
                    stack,
                    vec![
                        child(children[0], 0, false),
                        Task::Lit(", "),
                        child(children[1], 0, false),
                        Task::Lit(", "),
                        child(children[2], 0, false),
                        Task::Lit(", dir='"),
                        Task::Lit(match ext.sub {
                            1 => "+",
                            2 => "-",
                            _ => "+-",
                        }),
                        Task::Lit("')"),
                    ],
                );
                return;
            }
            _ => {}
        }
    }
    match ext.kind {
        ExtKind::Const => {
            if children.is_empty() && ext.aux_lo == 0 && ext.aux_hi == 0 {
                if let Some(cid) = ConstId::from_u16(ext.sub) {
                    write_const(ctx, cid, out);
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::BigFloat => {
            if children.is_empty() {
                if let Some(bf) = arena.bigfloat_of(id) {
                    let dps = zym_core::prec_to_dps(bf.prec);
                    if ctx.cfg.pretty_bigfloat {
                        out.push_str(&bf.to_decimal_string(dps));
                        return;
                    }
                    out.push_str("bigfloat(");
                    out.push_str(&bf.prec.to_string());
                    out.push_str(", ");
                    out.push_str(&bf.to_decimal_string(dps));
                    out.push(')');
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Float => {
            if children.is_empty() && ext.sub == 0 {
                let value = f64::from_bits(ext.aux_u64());
                let mut text = String::new();
                let _ = write!(text, "{value:?}");
                out.push_str("float(");
                out.push_str(&text);
                out.push(')');
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Relation => {
            if children.len() == 2 && ext.aux_lo == 0 && ext.aux_hi == 0 {
                if let Some(op) = RelOp::from_u16(ext.sub) {
                    push_seq(
                        stack,
                        vec![
                            Task::Lit("("),
                            child(children[0], REL + 1, false),
                            Task::Lit(rel_to_infix(op)),
                            child(children[1], REL + 1, false),
                            Task::Lit(")"),
                        ],
                    );
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Logic => {
            if ext.aux_lo == 0 && ext.aux_hi == 0 {
                if let Some(op) = LogicOp::from_u16(ext.sub) {
                    out.push_str(logic_name(op));
                    out.push('(');
                    let mut tasks = Vec::new();
                    for (i, &arg) in children.iter().enumerate() {
                        if i > 0 {
                            tasks.push(Task::Lit(", "));
                        }
                        tasks.push(child(arg, 0, false));
                    }
                    tasks.push(Task::Lit(")"));
                    push_seq(stack, tasks);
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Parallel => {
            if ext.aux_u64() == 0 && !children.is_empty() {
                if ctx.cfg.circuit_parallel_op {
                    let mut tasks = Vec::with_capacity(children.len() * 2);
                    for (i, &arg) in children.iter().enumerate() {
                        if i > 0 {
                            tasks.push(Task::Lit(" || "));
                        }
                        let prec = if has_denominator(arena, arg) {
                            MUL + 1
                        } else {
                            PARALLEL + 1
                        };
                        tasks.push(child(arg, prec, false));
                    }
                    push_seq(stack, tasks);
                } else {
                    out.push_str("parallel(");
                    let mut tasks = Vec::with_capacity(children.len() * 2 + 1);
                    for (i, &arg) in children.iter().enumerate() {
                        if i > 0 {
                            tasks.push(Task::Lit(", "));
                        }
                        tasks.push(child(arg, 0, false));
                    }
                    tasks.push(Task::Lit(")"));
                    push_seq(stack, tasks);
                }
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Set => {
            if expand_set(ext.sub, ext.aux_lo, ext.aux_hi, children, stack, out) {
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Piecewise => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 {
                out.push_str("piecewise(");
                let mut tasks = Vec::new();
                for (i, &arg) in children.iter().enumerate() {
                    if i > 0 {
                        tasks.push(Task::Lit(", "));
                    }
                    tasks.push(child(arg, 0, false));
                }
                tasks.push(Task::Lit(")"));
                push_seq(stack, tasks);
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Integral => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 {
                match children.len() {
                    2 => {
                        out.push_str("integral(");
                        push_seq(
                            stack,
                            vec![
                                child(children[0], 0, false),
                                Task::Lit(", "),
                                child(children[1], 0, false),
                                Task::Lit(")"),
                            ],
                        );
                        return;
                    }
                    4 => {
                        out.push_str("integral(");
                        push_seq(
                            stack,
                            vec![
                                child(children[0], 0, false),
                                Task::Lit(", "),
                                child(children[1], 0, false),
                                Task::Lit(", "),
                                child(children[2], 0, false),
                                Task::Lit(", "),
                                child(children[3], 0, false),
                                Task::Lit(")"),
                            ],
                        );
                        return;
                    }
                    _ => {}
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Limit => {
            if ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 3 {
                let name = match ext.sub {
                    0 => Some("limit("),
                    1 => Some("limit_right("),
                    2 => Some("limit_left("),
                    _ => None,
                };
                if let Some(name) = name {
                    out.push_str(name);
                    push_seq(
                        stack,
                        vec![
                            child(children[0], 0, false),
                            Task::Lit(", "),
                            child(children[1], 0, false),
                            Task::Lit(", "),
                            child(children[2], 0, false),
                            Task::Lit(")"),
                        ],
                    );
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Sum | ExtKind::Product => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 4 {
                out.push_str(if ext.kind == ExtKind::Sum {
                    "sum("
                } else {
                    "product("
                });
                push_seq(
                    stack,
                    vec![
                        child(children[0], 0, false),
                        Task::Lit(", "),
                        child(children[1], 0, false),
                        Task::Lit(", "),
                        child(children[2], 0, false),
                        Task::Lit(", "),
                        child(children[3], 0, false),
                        Task::Lit(")"),
                    ],
                );
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::RootOf => {
            // Modern `RootOf(poly, var, index)` encoding: children `[poly,var]`
            // with the index in the auxiliary field.
            if ext.sub == 1 && children.len() == 2 {
                out.push_str("RootOf(");
                push_seq(
                    stack,
                    vec![
                        child(children[0], 0, false),
                        Task::Lit(", "),
                        child(children[1], 0, false),
                        Task::Lit(", "),
                        Task::Owned(ext.aux_u64().to_string()),
                        Task::Lit(")"),
                    ],
                );
                return;
            }
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 2 {
                out.push_str("RootOf(");
                push_seq(
                    stack,
                    vec![
                        child(children[0], 0, false),
                        Task::Lit(", "),
                        child(children[1], 0, false),
                        Task::Lit(")"),
                    ],
                );
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Complex => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 2 {
                out.push_str("Complex(");
                push_seq(
                    stack,
                    vec![
                        child(children[0], 0, false),
                        Task::Lit(", "),
                        child(children[1], 0, false),
                        Task::Lit(")"),
                    ],
                );
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Special => {
            if ext.aux_lo == 0 && ext.aux_hi == 0 {
                if let Some(special) = SpecialId::from_u16(ext.sub) {
                    out.push_str(special_name(special));
                    out.push('(');
                    let mut tasks = Vec::new();
                    for (i, &arg) in children.iter().enumerate() {
                        if i > 0 {
                            tasks.push(Task::Lit(", "));
                        }
                        tasks.push(child(arg, 0, false));
                    }
                    tasks.push(Task::Lit(")"));
                    push_seq(stack, tasks);
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Order => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 1 {
                out.push_str("O(");
                push_seq(stack, vec![child(children[0], 0, false), Task::Lit(")")]);
                return;
            }
            write_generic(ext, children, stack, out);
        }
    }
}

fn expand_set(
    sub: u16,
    aux_lo: u32,
    aux_hi: u32,
    children: &[ExprId],
    stack: &mut Vec<Task>,
    out: &mut String,
) -> bool {
    if aux_hi != 0 {
        return false;
    }
    if let Some(&(name, _)) = INFIX_SET_KEYWORDS.iter().find(|(_, op)| *op as u16 == sub) {
        if children.is_empty() && aux_lo == 0 {
            out.push_str(name);
            return true;
        }
        return false;
    }
    let Some(op) = SetOp::from_u16(sub) else {
        return false;
    };
    match op {
        SetOp::FiniteSet => {
            if aux_lo != 0 || children.is_empty() {
                return false;
            }
            out.push('{');
            let mut tasks = Vec::new();
            for (i, &arg) in children.iter().enumerate() {
                if i > 0 {
                    tasks.push(Task::Lit(", "));
                }
                tasks.push(child(arg, 0, false));
            }
            tasks.push(Task::Lit("}"));
            push_seq(stack, tasks);
            true
        }
        SetOp::Interval => {
            if children.len() != 2 || aux_lo & !INTERVAL_FLAGS != 0 {
                return false;
            }
            let left_open = aux_lo & SetOp::INTERVAL_LEFT_OPEN != 0;
            let right_open = aux_lo & SetOp::INTERVAL_RIGHT_OPEN != 0;
            out.push(if left_open { '(' } else { '[' });
            push_seq(
                stack,
                vec![
                    child(children[0], 0, false),
                    Task::Lit(", "),
                    child(children[1], 0, false),
                    Task::Lit(if right_open { ")" } else { "]" }),
                ],
            );
            true
        }
        SetOp::Union | SetOp::Intersection => {
            if aux_lo != 0 || children.len() < 2 {
                return false;
            }
            out.push_str(if op == SetOp::Union {
                "union("
            } else {
                "intersection("
            });
            let mut tasks = Vec::new();
            for (i, &arg) in children.iter().enumerate() {
                if i > 0 {
                    tasks.push(Task::Lit(", "));
                }
                tasks.push(child(arg, 0, false));
            }
            tasks.push(Task::Lit(")"));
            push_seq(stack, tasks);
            true
        }
        SetOp::Complement => {
            if aux_lo != 0 || children.len() != 1 {
                return false;
            }
            out.push_str("complement(");
            push_seq(stack, vec![child(children[0], 0, false), Task::Lit(")")]);
            true
        }
        SetOp::Empty | SetOp::Universal => false,
    }
}

fn write_generic(
    ext: zym_core::ExtNode,
    children: &[ExprId],
    stack: &mut Vec<Task>,
    out: &mut String,
) {
    out.push_str("ext(");
    let _ = write!(
        out,
        "{}, {}, {}, {}",
        ext.kind as u8, ext.sub, ext.aux_lo, ext.aux_hi
    );
    let mut tasks = Vec::with_capacity(children.len() * 2 + 1);
    for &arg in children {
        tasks.push(Task::Lit(", "));
        tasks.push(child(arg, 0, false));
    }
    tasks.push(Task::Lit(")"));
    push_seq(stack, tasks);
}
