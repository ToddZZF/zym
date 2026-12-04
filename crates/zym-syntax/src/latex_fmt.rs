//! Explicit-stack LaTeX printer: `\frac`, `\sqrt`, `\left/\right`, braced
//! exponents and lossless symbol name rendering.

use std::fmt::Write as _;

use zym_core::{Arena, ConstId, ExprId, ExtKind, LogicOp, Op, RelOp, SetOp, SpecialId};

use crate::registry::{
    fun_latex_command, is_greek, is_plain_ident, latex_reserved_call, logic_name, rel_to_latex,
    special_name,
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

/// Formats `id` as LaTeX (`Pretty` order).
pub fn format_latex(arena: &Arena, id: ExprId) -> String {
    format_latex_with_config(arena, id, &FormatConfig::default())
}

/// Formats `id` as LaTeX with an explicit configuration.
pub fn format_latex_with_config(arena: &Arena, id: ExprId, cfg: &FormatConfig) -> String {
    let mut out = String::new();
    format_latex_into(arena, id, cfg, &mut out);
    out
}

/// Appends the LaTeX form of `id` to `out` (the buffer is not cleared).
pub fn format_latex_into(arena: &Arena, id: ExprId, cfg: &FormatConfig, out: &mut String) {
    format_latex_with_hook(arena, id, cfg, out, &mut |_, _| false);
}

/// [`format_latex_into`] with a pre-order replacement hook.
///
/// Before a node is rendered the hook receives `(id, out)`. Returning `true`
/// means the hook wrote the replacement text itself and the node's normal
/// rendering is skipped; returning `false` continues normally. A caller can
/// wrap a targeted subexpression by writing a prefix, rendering
/// [`format_latex`] for that id, and writing the suffix, then returning
/// `true` — no need to reimplement the printer.
///
/// `format_latex_into` delegates with a zero-sized no-op closure, so LLVM
/// monomorphizes the hook away (0 runtime overhead, 0 Wasm code bloat).
pub fn format_latex_with_hook<F>(
    arena: &Arena,
    id: ExprId,
    cfg: &FormatConfig,
    out: &mut String,
    hook: &mut F,
) where
    F: FnMut(ExprId, &mut String) -> bool,
{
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
                if hook(id, out) {
                    continue;
                }
                let show_neg = view::leading_neg(arena, id) && !abs;
                let wrap = prec_of(&ctx, id) < prec || (sens && show_neg);
                if wrap {
                    out.push_str("\\left(");
                }
                if show_neg {
                    out.push('-');
                }
                scratch.clear();
                expand_into(&ctx, id, &mut scratch, out);
                if wrap {
                    scratch.push(Task::Lit("\\right)"));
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
        // Fractions are self-delimiting in TeX.
        Op::Rat => ATOM,
        Op::Add => ADD,
        Op::Mul => MUL,
        Op::Pow => {
            if view::numeric_pow_escape(ctx.arena, id) {
                ATOM
            } else if ctx.cfg.pretty_fractional_roots && view::half_pow(ctx.arena, id).is_some() {
                ATOM
            } else if view::negative_pow_parts(ctx.arena, id).is_some() {
                ATOM
            } else {
                POW
            }
        }
        Op::Ext => match ctx.arena.ext_of(id).map(|e| e.kind) {
            Some(ExtKind::Relation) => REL,
            Some(ExtKind::Parallel) => PARALLEL,
            _ => ATOM,
        },
    }
}

fn expand_into(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    match ctx.arena.op(id) {
        Op::Zero => out.push('0'),
        Op::Int => {
            let coeff = ctx.arena.coeff_of(id).expect("integer leaf");
            let text = ctx.arena.coeff_to_string(coeff);
            out.push_str(text.strip_prefix('-').unwrap_or(&text));
        }
        Op::Rat => {
            let coeff = ctx.arena.coeff_of(id).expect("rational leaf");
            let parts = view::coeff_parts(ctx.arena, coeff);
            out.push_str("\\frac{");
            out.push_str(&parts.num);
            out.push_str("}{");
            out.push_str(parts.den.as_deref().unwrap_or("1"));
            out.push('}');
        }
        Op::Sym => write_symbol(ctx, id, out),
        Op::Fun => expand_fun(ctx, id, stack, out),
        Op::Add => expand_add(ctx, id, stack),
        Op::Mul => expand_mul(ctx, id, stack, out),
        Op::Pow => expand_pow(ctx, id, stack, out),
        Op::Ext => expand_ext(ctx, id, stack, out),
    }
}

/// Whether `name` (already split at a subscript) can be a single LaTeX token.
fn simple_name(ctx: &Ctx<'_>, name: &str, out: &mut String) -> bool {
    let mut chars = name.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        if (ch == 'e' || ch == 'E') && ctx.cfg.e_as_constant {
            return false;
        }
        if (ch == 'i' || ch == 'I') && ctx.cfg.i_as_constant {
            return false;
        }
        out.push(ch);
        return true;
    }
    if is_greek(name) && name != "pi" {
        out.push('\\');
        out.push_str(name);
        return true;
    }
    if is_plain_ident(name) {
        out.push_str("\\mathit{");
        out.push_str(name);
        out.push('}');
        return true;
    }
    false
}

/// Splits `R_in` into `("R", "in")` when the parts are LaTeX-representable.
fn split_subscript(name: &str) -> Option<(&str, &str)> {
    let idx = name.find('_')?;
    if idx == 0 || idx + 1 >= name.len() {
        return None;
    }
    let base = &name[..idx];
    let sub = &name[idx + 1..];
    if !sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    if !(base.len() == 1 && base.as_bytes()[0].is_ascii_alphabetic())
        && !(is_plain_ident(base) && base.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    {
        return None;
    }
    Some((base, sub))
}

fn write_text_escaped(out: &mut String, text: &str) {
    for ch in text.chars() {
        if ch == '}' || ch == '{' || ch == '\\' {
            out.push('\\');
        }
        out.push(ch);
    }
}

/// Render a symbol base the way SymPy does: Greek commands, bare
/// multi-letter ASCII identifiers (no `\mathit{...}`), else `\text{...}`.
fn sympy_simple_name(name: &str, out: &mut String) -> bool {
    if is_greek(name) {
        out.push('\\');
        out.push_str(name);
        return true;
    }
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic()) {
        out.push_str(name);
        return true;
    }
    if let Some(first) = name.chars().next() {
        if first.is_ascii_alphabetic() && name.chars().all(|c| c.is_ascii_alphanumeric()) {
            out.push_str(name);
            return true;
        }
    }
    false
}

fn write_sympy_symbol(name: &str, out: &mut String) {
    if let Some((base, sub)) = split_subscript(name) {
        let mut rendered = String::new();
        if sympy_simple_name(base, &mut rendered) {
            out.push_str(&rendered);
            out.push_str("_{");
            out.push_str(sub);
            out.push('}');
            return;
        }
    }
    // Trailing digits: `C1` -> `C_{1}`, `Vout1` -> `Vout_{1}`.
    let digit_start = name
        .char_indices()
        .rev()
        .take_while(|(_, ch)| ch.is_ascii_digit())
        .last()
        .map(|(i, _)| i);
    if let Some(start) = digit_start {
        let (base, digits) = name.split_at(start);
        let mut rendered = String::new();
        if !base.is_empty() && sympy_simple_name(base, &mut rendered) {
            out.push_str(&rendered);
            out.push_str("_{");
            out.push_str(digits);
            out.push('}');
            return;
        }
    }
    let mut rendered = String::new();
    if sympy_simple_name(name, &mut rendered) {
        out.push_str(&rendered);
        return;
    }
    out.push_str("\\text{");
    write_text_escaped(out, name);
    out.push('}');
}

fn write_symbol(ctx: &Ctx<'_>, id: ExprId, out: &mut String) {
    let name = view::sym_name(ctx.arena, id);
    if ctx.cfg.sympy_latex {
        write_sympy_symbol(name, out);
        return;
    }
    if let Some((base, sub)) = split_subscript(name) {
        let mut rendered = String::new();
        if simple_name(ctx, base, &mut rendered) {
            out.push_str(&rendered);
            out.push_str("_{");
            out.push_str(sub);
            out.push('}');
            return;
        }
    }
    let mut rendered = String::new();
    if simple_name(ctx, name, &mut rendered) {
        out.push_str(&rendered);
        return;
    }
    out.push_str("\\text{");
    write_text_escaped(out, name);
    out.push('}');
}

fn write_operatorname(out: &mut String, name: &str) {
    out.push_str("\\operatorname{");
    if is_plain_ident(name) && !latex_reserved_call(name) {
        out.push_str(name);
    } else {
        out.push_str("\\text{");
        write_text_escaped(out, name);
        out.push('}');
    }
    out.push('}');
}

fn expand_fun(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    let args = ctx.arena.children_of(id);
    if let Some(fun) = ctx.arena.fun_kind(id) {
        match fun {
            zym_core::FunKind::Sqrt => {
                out.push_str("\\sqrt{");
                push_seq(stack, vec![child(args[0], 0, false), Task::Lit("}")]);
            }
            zym_core::FunKind::Abs => {
                out.push_str("\\left|");
                push_seq(stack, vec![child(args[0], 0, false), Task::Lit("\\right|")]);
            }
            _ => {
                out.push('\\');
                out.push_str(fun_latex_command(fun));
                out.push_str("\\left(");
                push_seq(stack, vec![child(args[0], 0, false), Task::Lit("\\right)")]);
            }
        }
        return;
    }
    if let Some(sym) = ctx.arena.fun_custom_symbol(id) {
        let name = ctx.arena.symbols.name(sym);
        write_operatorname(out, name);
        out.push_str("\\left(");
        let mut tasks = Vec::new();
        for (i, &arg) in args.iter().enumerate() {
            if i > 0 {
                tasks.push(Task::Lit(", "));
            }
            tasks.push(child(arg, 0, false));
        }
        tasks.push(Task::Lit("\\right)"));
        push_seq(stack, tasks);
        return;
    }
    out.push_str("\\operatorname{fun}\\left(");
    let mut tasks = Vec::new();
    for (i, &arg) in args.iter().enumerate() {
        if i > 0 {
            tasks.push(Task::Lit(", "));
        }
        tasks.push(child(arg, 0, false));
    }
    tasks.push(Task::Lit("\\right)"));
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

fn starts_with_digit(ctx: &Ctx<'_>, id: ExprId) -> bool {
    if view::numeric_pow_escape(ctx.arena, id) || view::negative_pow_parts(ctx.arena, id).is_some()
    {
        return false;
    }
    if ctx.cfg.pretty_fractional_roots && view::half_pow(ctx.arena, id).is_some() {
        return false;
    }
    let mut cur = id;
    for _ in 0..8 {
        match ctx.arena.op(cur) {
            Op::Int => return true,
            Op::Pow => {
                let children = ctx.arena.children_of(cur);
                if children.len() != 2 {
                    return false;
                }
                cur = children[0];
            }
            _ => return false,
        }
    }
    false
}

/// A denominator item in printed form.
enum DenRender {
    Factor(DenItem),
    Number(String),
}

fn push_den_render(tasks: &mut Vec<Task>, item: &DenRender) {
    match item {
        DenRender::Factor(den) => {
            if den.exp == 1 {
                tasks.push(child(den.base, 0, false));
            } else {
                tasks.push(child(den.base, ATOM, true));
            }
            if den.exp > 1 {
                tasks.push(Task::Lit("^{"));
                tasks.push(Task::Owned(den.exp.to_string()));
                tasks.push(Task::Lit("}"));
            }
        }
        DenRender::Number(text) => tasks.push(Task::Owned(text.clone())),
    }
}

/// Renders one symbolic denominator item with an explicit base precedence.
///
/// Used when a rational coefficient denominator is merged in front of it:
/// `base_prec = MUL` parenthesizes sums (`3 \left(x - 2\right)`) but keeps
/// products bare (`3 x y`).
fn push_den_item_at(tasks: &mut Vec<Task>, item: &DenItem, base_prec: u8) {
    if item.exp == 1 {
        tasks.push(child(item.base, base_prec, true));
    } else {
        tasks.push(child(item.base, ATOM, true));
        tasks.push(Task::Lit("^{"));
        tasks.push(Task::Owned(item.exp.to_string()));
        tasks.push(Task::Lit("}"));
    }
}

fn build_num_tasks(ctx: &Ctx<'_>, view: &view::MulView, in_frac: bool) -> Vec<Task> {
    let show_coeff = match &view.coeff {
        Some(parts) => parts.num != "1" || (view.num.is_empty() && view.den.is_empty()),
        None => false,
    };
    // A lone numerator factor is fully delimited by the `\frac` braces, so a
    // sum or relation can stay bare. With a coefficient or several factors,
    // juxtaposition would otherwise re-associate (`2 y = x0` parses as
    // `(2*y) = x0`), so every non-atomic factor is parenthesized.
    let solo = in_frac && !show_coeff && view.num.len() == 1;
    let mut tasks = Vec::new();
    let mut wrote = false;
    let mut last_digits = false;
    if show_coeff {
        if let Some(parts) = &view.coeff {
            tasks.push(Task::Owned(parts.num.clone()));
            wrote = true;
            last_digits = true;
        }
    }
    for &factor in &view.num {
        if wrote {
            if last_digits && starts_with_digit(ctx, factor) {
                tasks.push(Task::Lit(" \\cdot "));
            } else {
                tasks.push(Task::Lit(" "));
            }
        }
        let prec = if solo { 0 } else { MUL + 1 };
        tasks.push(child(factor, prec, true));
        wrote = true;
        last_digits = false;
    }
    tasks
}

fn expand_mul(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, _out: &mut String) {
    let view = view::mul_view(ctx.arena, id, ctx.cfg.order);
    let coeff_den = view.coeff.as_ref().and_then(|parts| parts.den.clone());
    if let (Some(coefficient_den), Some(first)) = (coeff_den.as_deref(), view.den.first()) {
        // Merge a rational coefficient denominator into the primary fraction
        // instead of chaining it after the symbolic denominators:
        // `\frac{16}{3 (x - 2)}`, not `\frac{16}{x - 2} \frac{1}{3}`. Any
        // further denominator factors stay chained so `1/(a*b)` and `1/a/b`
        // keep distinct printed forms.
        let mut num = build_num_tasks(ctx, &view, true);
        if num.is_empty() {
            num.push(Task::Lit("1"));
        }
        let mut tasks: Vec<Task> = Vec::with_capacity(num.len() + view.den.len() * 6 + 4);
        tasks.push(Task::Lit("\\frac{"));
        tasks.extend(num);
        tasks.push(Task::Lit("}{"));
        tasks.push(Task::Owned(coefficient_den.to_owned()));
        if starts_with_digit(ctx, first.base) {
            // `3 \cdot 2^{x}`, never `32^{x}`.
            tasks.push(Task::Lit(" \\cdot "));
        } else {
            tasks.push(Task::Lit(" "));
        }
        push_den_item_at(&mut tasks, first, MUL);
        tasks.push(Task::Lit("}"));
        for item in &view.den[1..] {
            tasks.push(Task::Lit(" \\frac{1}{"));
            push_den_render(&mut tasks, &DenRender::Factor(*item));
            tasks.push(Task::Lit("}"));
        }
        push_seq(stack, tasks);
        return;
    }
    let mut dens: Vec<DenRender> = Vec::with_capacity(view.den.len() + 1);
    for item in &view.den {
        dens.push(DenRender::Factor(*item));
    }
    if let Some(parts) = &view.coeff {
        if let Some(den) = &parts.den {
            dens.push(DenRender::Number(den.clone()));
        }
    }
    if dens.is_empty() {
        let mut tasks = build_num_tasks(ctx, &view, false);
        if tasks.is_empty() {
            tasks.push(Task::Lit("1"));
        }
        push_seq(stack, tasks);
        return;
    }
    let mut num = build_num_tasks(ctx, &view, true);
    if num.is_empty() {
        num.push(Task::Lit("1"));
    }
    let mut out_tasks: Vec<Task> = Vec::with_capacity(num.len() + dens.len() * 6 + 4);
    out_tasks.push(Task::Lit("\\frac{"));
    out_tasks.extend(num);
    out_tasks.push(Task::Lit("}{"));
    push_den_render(&mut out_tasks, &dens[0]);
    out_tasks.push(Task::Lit("}"));
    // More than one denominator factor: chained fractions keep the exact
    // factor structure (`1/(a*b)` is one factor, `1/a/b` is two).
    for item in &dens[1..] {
        out_tasks.push(Task::Lit(" \\frac{1}{"));
        push_den_render(&mut out_tasks, item);
        out_tasks.push(Task::Lit("}"));
    }
    push_seq(stack, out_tasks);
}

fn expand_pow(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    let children = ctx.arena.children_of(id);
    if view::numeric_pow_escape(ctx.arena, id) {
        out.push_str("\\operatorname{pow}\\left(");
        push_seq(
            stack,
            vec![
                child(children[0], 0, false),
                Task::Lit(", "),
                child(children[1], 0, false),
                Task::Lit("\\right)"),
            ],
        );
        return;
    }
    if ctx.cfg.pretty_fractional_roots {
        if let Some(base) = view::half_pow(ctx.arena, id) {
            out.push_str("\\sqrt{");
            push_seq(stack, vec![child(base, 0, false), Task::Lit("}")]);
            return;
        }
    }
    if let Some((base, exp)) = view::negative_pow_parts(ctx.arena, id) {
        out.push_str("\\frac{1}{");
        let mut tasks = Vec::new();
        if exp == 1 {
            tasks.push(child(base, 0, false));
        } else {
            tasks.push(child(base, ATOM, true));
        }
        if exp > 1 {
            tasks.push(Task::Lit("^{"));
            tasks.push(Task::Owned(exp.to_string()));
            tasks.push(Task::Lit("}"));
        }
        tasks.push(Task::Lit("}"));
        push_seq(stack, tasks);
        return;
    }
    let mut tasks = Vec::with_capacity(4);
    tasks.push(child(children[0], ATOM, true));
    tasks.push(Task::Lit("^{"));
    tasks.push(child(children[1], 0, false));
    tasks.push(Task::Lit("}"));
    push_seq(stack, tasks);
}

fn write_const(ctx: &Ctx<'_>, id: ConstId, out: &mut String) {
    match id {
        ConstId::Pi => out.push_str("\\pi"),
        ConstId::Infinity => out.push_str("\\infty"),
        ConstId::Zoo => out.push_str("\\tilde{\\infty}"),
        ConstId::E => {
            if ctx.cfg.e_as_constant {
                out.push('e');
            } else {
                out.push_str("\\operatorname{const_e}");
            }
        }
        ConstId::I => {
            if ctx.cfg.i_as_constant {
                out.push('i');
            } else {
                out.push_str("\\operatorname{const_i}");
            }
        }
        ConstId::EulerGamma => out.push_str("\\gamma"),
        ConstId::Catalan => out.push('G'),
        other => {
            out.push_str("\\operatorname{");
            out.push_str(match other {
                ConstId::NegInfinity => "neginfinity",
                ConstId::NaN => "nan",
                ConstId::EulerGamma => "eulergamma",
                ConstId::Catalan => "catalan",
                ConstId::GoldenRatio => "goldenratio",
                _ => "const",
            });
            out.push('}');
        }
    }
}

fn push_opname_args(
    stack: &mut Vec<Task>,
    name: &'static str,
    children: &[ExprId],
    out: &mut String,
) {
    out.push_str("\\operatorname{");
    out.push_str(name);
    out.push_str("}\\left(");
    let mut tasks = Vec::new();
    for (i, &child_id) in children.iter().enumerate() {
        if i > 0 {
            tasks.push(Task::Lit(", "));
        }
        tasks.push(child(child_id, 0, false));
    }
    tasks.push(Task::Lit("\\right)"));
    push_seq(stack, tasks);
}

fn expand_ext(ctx: &Ctx<'_>, id: ExprId, stack: &mut Vec<Task>, out: &mut String) {
    let arena = ctx.arena;
    let Some(ext) = arena.ext_of(id) else {
        out.push_str("\\operatorname{ext}\\left(0, 0, 0, 0\\right)");
        return;
    };
    let children = arena.children_of(id);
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
                        out.push_str(&pretty_bigfloat_latex(bf, dps));
                        return;
                    }
                    out.push_str("\\operatorname{bigfloat}\\left(");
                    out.push_str(&bf.prec.to_string());
                    out.push_str(", ");
                    out.push_str(&bf.to_decimal_string(dps));
                    out.push_str("\\right)");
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
                out.push_str("\\operatorname{float}\\left(");
                out.push_str(&text);
                out.push_str("\\right)");
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Relation => {
            if children.len() == 2 && ext.aux_lo == 0 && ext.aux_hi == 0 {
                if let Some(op) = RelOp::from_u16(ext.sub) {
                    let mut tasks = Vec::with_capacity(5);
                    tasks.push(child(children[0], REL + 1, false));
                    tasks.push(Task::Lit(" "));
                    tasks.push(Task::Lit(rel_to_latex(op)));
                    tasks.push(Task::Lit(" "));
                    tasks.push(child(children[1], REL + 1, false));
                    push_seq(stack, tasks);
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Logic => {
            if ext.aux_lo == 0 && ext.aux_hi == 0 {
                if let Some(op) = LogicOp::from_u16(ext.sub) {
                    push_opname_args(stack, logic_name(op), children, out);
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Parallel => {
            if ext.aux_u64() == 0 && !children.is_empty() {
                let mut tasks = Vec::with_capacity(children.len() * 2);
                for (i, &arg) in children.iter().enumerate() {
                    if i > 0 {
                        tasks.push(Task::Lit(" \\parallel "));
                    }
                    tasks.push(child(arg, PARALLEL + 1, false));
                }
                push_seq(stack, tasks);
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
                push_opname_args(stack, "piecewise", children, out);
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Integral => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 {
                match children.len() {
                    2 => {
                        out.push_str("\\int ");
                        push_seq(
                            stack,
                            vec![
                                child(children[0], 0, false),
                                Task::Lit(" \\, d "),
                                child(children[1], 0, false),
                            ],
                        );
                        return;
                    }
                    4 => {
                        out.push_str("\\int_{");
                        push_seq(
                            stack,
                            vec![
                                child(children[2], 0, false),
                                Task::Lit("}^{"),
                                child(children[3], 0, false),
                                Task::Lit("} "),
                                child(children[0], 0, false),
                                Task::Lit(" \\, d "),
                                child(children[1], 0, false),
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
                let dir = match ext.sub {
                    0 => Some(""),
                    1 => Some("^{+}"),
                    2 => Some("^{-}"),
                    _ => None,
                };
                if let Some(dir) = dir {
                    out.push_str("\\lim_{");
                    let mut tasks = Vec::with_capacity(8);
                    tasks.push(child(children[1], 0, false));
                    tasks.push(Task::Lit(" \\to "));
                    tasks.push(child(children[2], ATOM, true));
                    tasks.push(Task::Lit(dir));
                    tasks.push(Task::Lit("} \\left("));
                    tasks.push(child(children[0], 0, false));
                    tasks.push(Task::Lit("\\right)"));
                    push_seq(stack, tasks);
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Sum | ExtKind::Product => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 4 {
                out.push_str(if ext.kind == ExtKind::Sum {
                    "\\sum_{"
                } else {
                    "\\prod_{"
                });
                push_seq(
                    stack,
                    vec![
                        child(children[1], 0, false),
                        Task::Lit(" = "),
                        child(children[2], 0, false),
                        Task::Lit("}^{"),
                        child(children[3], 0, false),
                        Task::Lit("} \\left("),
                        child(children[0], 0, false),
                        Task::Lit("\\right)"),
                    ],
                );
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::RootOf => {
            if ext.sub == 1 && children.len() == 2 {
                out.push_str("\\operatorname{RootOf}\\left(");
                push_seq(
                    stack,
                    vec![
                        child(children[0], 0, false),
                        Task::Lit(", "),
                        child(children[1], 0, false),
                        Task::Lit(", "),
                        Task::Owned(ext.aux_u64().to_string()),
                        Task::Lit("\\right)"),
                    ],
                );
                return;
            }
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 2 {
                push_opname_args(stack, "RootOf", children, out);
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Complex => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 2 {
                push_opname_args(stack, "Complex", children, out);
                return;
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Special => {
            if ext.aux_lo == 0 && ext.aux_hi == 0 {
                if let Some(special) = SpecialId::from_u16(ext.sub) {
                    push_opname_args(stack, special_name(special), children, out);
                    return;
                }
            }
            write_generic(ext, children, stack, out);
        }
        ExtKind::Order => {
            if ext.sub == 0 && ext.aux_lo == 0 && ext.aux_hi == 0 && children.len() == 1 {
                out.push_str("\\mathcal{O}\\left(");
                push_seq(
                    stack,
                    vec![child(children[0], 0, false), Task::Lit("\\right)")],
                );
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
    let Some(op) = SetOp::from_u16(sub) else {
        return false;
    };
    match op {
        SetOp::Empty => {
            if children.is_empty() && aux_lo == 0 {
                out.push_str("\\emptyset");
                return true;
            }
            false
        }
        SetOp::Universal => {
            if children.is_empty() && aux_lo == 0 {
                out.push_str("\\mathbb{U}");
                return true;
            }
            false
        }
        SetOp::FiniteSet => {
            if aux_lo != 0 || children.is_empty() {
                return false;
            }
            out.push_str("\\left\\{");
            let mut tasks = Vec::new();
            for (i, &arg) in children.iter().enumerate() {
                if i > 0 {
                    tasks.push(Task::Lit(", "));
                }
                tasks.push(child(arg, 0, false));
            }
            tasks.push(Task::Lit("\\right\\}"));
            push_seq(stack, tasks);
            true
        }
        SetOp::Interval => {
            if children.len() != 2 || aux_lo & !INTERVAL_FLAGS != 0 {
                return false;
            }
            let left_open = aux_lo & SetOp::INTERVAL_LEFT_OPEN != 0;
            let right_open = aux_lo & SetOp::INTERVAL_RIGHT_OPEN != 0;
            out.push_str(if left_open { "\\left(" } else { "\\left[" });
            push_seq(
                stack,
                vec![
                    child(children[0], 0, false),
                    Task::Lit(", "),
                    child(children[1], 0, false),
                    Task::Lit(if right_open { "\\right)" } else { "\\right]" }),
                ],
            );
            true
        }
        SetOp::Union | SetOp::Intersection => {
            if aux_lo != 0 || children.len() < 2 {
                return false;
            }
            push_opname_args(
                stack,
                if op == SetOp::Union {
                    "union"
                } else {
                    "intersection"
                },
                children,
                out,
            );
            true
        }
        SetOp::Complement => {
            if aux_lo != 0 || children.len() != 1 {
                return false;
            }
            push_opname_args(stack, "complement", children, out);
            true
        }
    }
}

fn write_generic(
    ext: zym_core::ExtNode,
    children: &[ExprId],
    stack: &mut Vec<Task>,
    out: &mut String,
) {
    out.push_str("\\operatorname{ext}\\left(");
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
    tasks.push(Task::Lit("\\right)"));
    push_seq(stack, tasks);
}

/// Human/SymPy-compatible LaTeX spelling of a BigFloat decimal.
fn pretty_bigfloat_latex(bf: &zym_core::BigFloat, dps: u32) -> String {
    let text = bf.to_decimal_string(dps);
    match text.split_once('e') {
        Some((mantissa, exponent)) => {
            format!("{mantissa} \\times 10^{{{exponent}}}")
        }
        None => text,
    }
}
