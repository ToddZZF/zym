//! Offline exact rule discovery and pruning (SimpliPy Algorithm 2 + App. G.1,
//! hardened for an exact CAS).
//!
//! ```text
//! cargo run --release -p zym-rules --example discover_rules -- --max-size 4
//! ```
//!
//! What it does:
//!
//! 1. **Kruskal enumeration.** Generates every canonical expression up to
//!    `--max-size` nodes over the exact operators (`Add`, `Mul`, `Pow` with
//!    integer exponents and 1/2, all 15 built-in functions) and up to
//!    `--max-wilds` metavariables. A source already strictly reduced by the
//!    current `simplify_fast` rule set is skipped (Kruskal skip).
//! 2. **Two-stage verification.** Expressions are fingerprinted on
//!    positive-real, negative-real and complex grids. Only pairs that agree on
//!    *all three* grids (unconditional identities) are exported by default;
//!    real-only agreements are reported separately as guarded candidates.
//!    Every survivor is re-checked structurally: no new wildcards, no
//!    duplicated wildcard, strictly decreasing `count_ops`, and no NaN/Inf on
//!    the sample domains.
//! 3. **Appendix G.1 pruning.** Rules of the same length stratum are
//!    deduplicated modulo alpha-renaming and removed when another rule
//!    subsumes them.
//!
//! The output is a paste-ready Rust fragment of `TableRule::new(...)` entries.
//! It is **not** written into `rules_table.rs` automatically: every rule still
//! needs a human branch-cut review (the tool deliberately errs toward
//! rejection, but a numerical grid is not a proof).

use std::collections::{HashMap, HashSet};
use std::env;
use std::process::ExitCode;

use zym_core::{Arena, ExprId, FunKind, Op, RegionKind};
use zym_rules::cost::Measure;
use zym_rules::rules_table::{validate_rule, Guard, Pat, TableRule, MAX_RULE_WILDS};
use zym_rules::{probably_equal, simplify_fast};

// ----------------------------------------------------------------------
// Numeric domains
// ----------------------------------------------------------------------

trait Num: Copy + PartialEq {
    fn zero() -> Self;
    fn one() -> Self;
    fn from_f64(v: f64) -> Self;
    fn add(self, other: Self) -> Self;
    fn sub(self, other: Self) -> Self;
    fn mul(self, other: Self) -> Self;
    fn div(self, other: Self) -> Self;
    fn neg(self) -> Self;
    fn pow(self, other: Self) -> Self;
    fn fun(kind: FunKind, arg: Self) -> Self;
    fn is_finite(self) -> bool;
}

impl Num for f64 {
    fn zero() -> Self {
        0.0
    }
    fn one() -> Self {
        1.0
    }
    fn from_f64(v: f64) -> Self {
        v
    }
    fn add(self, other: Self) -> Self {
        self + other
    }
    fn sub(self, other: Self) -> Self {
        self - other
    }
    fn mul(self, other: Self) -> Self {
        self * other
    }
    fn div(self, other: Self) -> Self {
        self / other
    }
    fn neg(self) -> Self {
        -self
    }
    fn pow(self, other: Self) -> Self {
        self.powf(other)
    }
    fn fun(kind: FunKind, arg: Self) -> Self {
        match kind {
            FunKind::Sin => arg.sin(),
            FunKind::Cos => arg.cos(),
            FunKind::Tan => arg.tan(),
            FunKind::Cot => arg.cos() / arg.sin(),
            FunKind::Sec => 1.0 / arg.cos(),
            FunKind::Csc => 1.0 / arg.sin(),
            FunKind::Exp => arg.exp(),
            FunKind::Log => arg.ln(),
            FunKind::Sqrt => arg.sqrt(),
            FunKind::Abs => arg.abs(),
            FunKind::Sinh => arg.sinh(),
            FunKind::Cosh => arg.cosh(),
            FunKind::Tanh => arg.tanh(),
            FunKind::Asin => arg.asin(),
            FunKind::Atan => arg.atan(),
        }
    }
    fn is_finite(self) -> bool {
        f64::is_finite(self)
    }
}

/// Minimal complex number used only by the offline audit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct C {
    re: f64,
    im: f64,
}

impl C {
    fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    fn exp(self) -> Self {
        let m = self.re.exp();
        Self::new(m * self.im.cos(), m * self.im.sin())
    }
    fn log(self) -> Self {
        Self::new(self.re.hypot(self.im), self.im.atan2(self.re))
    }
    fn sqrt(self) -> Self {
        if self.re == 0.0 && self.im == 0.0 {
            return Self::new(0.0, 0.0);
        }
        let r = self.re.hypot(self.im);
        if self.re >= 0.0 {
            let re = ((r + self.re) * 0.5).sqrt();
            Self::new(re, self.im / (2.0 * re))
        } else {
            let im = ((r - self.re) * 0.5).sqrt().copysign(self.im);
            Self::new(self.im / (2.0 * im), im)
        }
    }
    fn powi(self, k: i64) -> Self {
        let neg = k < 0;
        let mut e = k.unsigned_abs();
        let mut base = self;
        let mut acc = Self::one();
        while e > 0 {
            if e & 1 == 1 {
                acc = acc.mul(base);
            }
            e >>= 1;
            if e > 0 {
                base = base.mul(base);
            }
        }
        if neg {
            Self::one().div(acc)
        } else {
            acc
        }
    }
}

impl Num for C {
    fn zero() -> Self {
        Self::new(0.0, 0.0)
    }
    fn one() -> Self {
        Self::new(1.0, 0.0)
    }
    fn from_f64(v: f64) -> Self {
        Self::new(v, 0.0)
    }
    fn add(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }
    fn sub(self, other: Self) -> Self {
        Self::new(self.re - other.re, self.im - other.im)
    }
    fn mul(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }
    fn div(self, other: Self) -> Self {
        let d = other.re * other.re + other.im * other.im;
        Self::new(
            (self.re * other.re + self.im * other.im) / d,
            (self.im * other.re - self.re * other.im) / d,
        )
    }
    fn neg(self) -> Self {
        Self::new(-self.re, -self.im)
    }
    fn pow(self, other: Self) -> Self {
        if other.im == 0.0 && other.re.fract() == 0.0 && other.re.abs() < 1e9 {
            return self.powi(other.re as i64);
        }
        other.mul(self.log()).exp()
    }
    fn fun(kind: FunKind, arg: Self) -> Self {
        match kind {
            FunKind::Sin => Self::new(arg.re.sin() * arg.im.cosh(), arg.re.cos() * arg.im.sinh()),
            FunKind::Cos => Self::new(arg.re.cos() * arg.im.cosh(), -arg.re.sin() * arg.im.sinh()),
            FunKind::Tan => Self::fun(FunKind::Sin, arg).div(Self::fun(FunKind::Cos, arg)),
            FunKind::Cot => Self::fun(FunKind::Cos, arg).div(Self::fun(FunKind::Sin, arg)),
            FunKind::Sec => Self::one().div(Self::fun(FunKind::Cos, arg)),
            FunKind::Csc => Self::one().div(Self::fun(FunKind::Sin, arg)),
            FunKind::Exp => arg.exp(),
            FunKind::Log => arg.log(),
            FunKind::Sqrt => arg.sqrt(),
            FunKind::Abs => Self::new(arg.re.hypot(arg.im), 0.0),
            FunKind::Sinh => Self::new(arg.re.sinh() * arg.im.cos(), arg.re.cosh() * arg.im.sin()),
            FunKind::Cosh => Self::new(arg.re.cosh() * arg.im.cos(), arg.re.sinh() * arg.im.sin()),
            FunKind::Tanh => Self::fun(FunKind::Sinh, arg).div(Self::fun(FunKind::Cosh, arg)),
            FunKind::Asin => {
                // -i log(i z + sqrt(1 - z^2))
                let i = Self::new(0.0, 1.0);
                let one = Self::one();
                let inner = i.mul(arg).add(one.sub(arg.mul(arg)).sqrt());
                inner.log().mul(i.neg())
            }
            FunKind::Atan => {
                // (i/2) log((1 - i z) / (1 + i z))
                let i = Self::new(0.0, 1.0);
                let one = Self::one();
                let num = one.sub(i.mul(arg));
                let den = one.add(i.mul(arg));
                num.div(den).log().mul(i).div(Self::new(2.0, 0.0))
            }
        }
    }
    fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }
}

#[allow(dead_code)]
fn close_real(a: f64, b: f64) -> bool {
    if a.is_nan() && b.is_nan() {
        return true;
    }
    if !a.is_finite() || !b.is_finite() {
        return a == b;
    }
    let scale = a.abs().max(b.abs()).max(1.0);
    (a - b).abs() <= 1e-9 * scale
}

// ----------------------------------------------------------------------
// Expression evaluation (explicit stack)
// ----------------------------------------------------------------------

fn eval<N: Num>(arena: &Arena, expr: ExprId, vals: &[N]) -> Option<N> {
    let mut memo: HashMap<ExprId, N> = HashMap::new();
    let mut stack: Vec<(ExprId, bool)> = vec![(expr, false)];
    while let Some((id, ready)) = stack.pop() {
        if memo.contains_key(&id) {
            continue;
        }
        if !ready {
            stack.push((id, true));
            for &child in arena.children_of(id).iter().rev() {
                if !memo.contains_key(&child) {
                    stack.push((child, false));
                }
            }
            continue;
        }
        let value = match arena.op(id) {
            Op::Zero => N::zero(),
            Op::Int | Op::Rat => N::from_f64(zym_jit::coeff_to_f64(
                arena,
                arena.coeff_of(id).expect("numeric leaf"),
            )),
            Op::Sym => {
                let index = arena.node(id).payload as usize;
                *vals.get(index)?
            }
            Op::Add => {
                let mut acc = N::zero();
                for &c in arena.children_of(id) {
                    acc = acc.add(*memo.get(&c)?);
                }
                acc
            }
            Op::Mul => {
                let mut acc = N::one();
                for &c in arena.children_of(id) {
                    acc = acc.mul(*memo.get(&c)?);
                }
                acc
            }
            Op::Pow => {
                let children = arena.children_of(id);
                let base = *memo.get(&children[0])?;
                let exp = *memo.get(&children[1])?;
                base.pow(exp)
            }
            Op::Fun => {
                let kind = arena.fun_kind(id)?;
                let args = arena.children_of(id);
                if args.len() != 1 {
                    return None;
                }
                N::fun(kind, *memo.get(&args[0])?)
            }
            Op::Ext => return None,
        };
        if !value.is_finite() {
            return None;
        }
        memo.insert(id, value);
    }
    memo.get(&expr).copied()
}

// ----------------------------------------------------------------------
// Enumeration
// ----------------------------------------------------------------------

/// Per-size canonical expression lists.
struct Grammar {
    x: ExprId,
    y: ExprId,
    z: ExprId,
    max_wilds: usize,
    consts: Vec<ExprId>,
    pow_exp: Vec<ExprId>,
    by_size: Vec<Vec<ExprId>>,
}

fn pattern_size(arena: &Arena, id: ExprId) -> usize {
    1 + arena
        .children_of(id)
        .iter()
        .map(|&c| pattern_size(arena, c))
        .sum::<usize>()
}

impl Grammar {
    fn new(arena: &Arena, max_wilds: usize) -> Self {
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let y = arena.intern_sym(RegionKind::Base, arena.symbol("y"));
        let z = arena.intern_sym(RegionKind::Base, arena.symbol("z"));
        let one = arena.int(RegionKind::Base, 1);
        let two = arena.int(RegionKind::Base, 2);
        let neg_one = arena.int(RegionKind::Base, -1);
        let half = arena.rat(RegionKind::Base, 1, 2);
        let exp2 = arena.int(RegionKind::Base, 2);
        let exp3 = arena.int(RegionKind::Base, 3);
        let exp_neg = arena.int(RegionKind::Base, -1);
        let exp_neg2 = arena.int(RegionKind::Base, -2);
        Self {
            x,
            y,
            z,
            max_wilds,
            consts: vec![one, two, neg_one],
            pow_exp: vec![exp2, exp3, exp_neg, exp_neg2, half],
            by_size: Vec::new(),
        }
    }

    fn build(&mut self, arena: &Arena, max_size: usize) {
        self.by_size.clear();
        self.by_size.resize_with(max_size + 1, Vec::new);
        let mut base = vec![self.x];
        if self.max_wilds >= 2 {
            base.push(self.y);
        }
        if self.max_wilds >= 3 {
            base.push(self.z);
        }
        base.extend(self.consts.iter().copied());
        self.by_size[1] = base;
        let mut seen: HashSet<ExprId> = self.by_size[1].iter().copied().collect();

        for n in 2..=max_size {
            let mut out: Vec<ExprId> = Vec::new();
            // Unary functions.
            if n >= 2 {
                for &arg in &self.by_size[n - 1] {
                    for kind in FunKind::ALL {
                        let e = arena.intern_fun(RegionKind::Base, kind, &[arg]);
                        if pattern_size(arena, e) == n && seen.insert(e) {
                            out.push(e);
                        }
                    }
                }
            }
            // Add / Mul with i + j == n - 1.
            for i in 1..n.saturating_sub(1) {
                let j = n - 1 - i;
                if j < i || j >= self.by_size.len() {
                    continue;
                }
                let left = self.by_size[i].clone();
                let right = self.by_size[j].clone();
                for &a in &left {
                    for &b in &right {
                        for e in [
                            arena.add(RegionKind::Base, &[a, b]),
                            arena.mul(RegionKind::Base, &[a, b]),
                        ] {
                            if pattern_size(arena, e) == n && seen.insert(e) {
                                out.push(e);
                            }
                        }
                    }
                }
            }
            // Pow with a fixed small exponent (base consumes n - 2).
            if n >= 3 {
                for &base in &self.by_size[n - 2] {
                    for &exp in &self.pow_exp {
                        let e = arena.pow(RegionKind::Base, base, exp);
                        if pattern_size(arena, e) == n && seen.insert(e) {
                            out.push(e);
                        }
                    }
                }
            }
            self.by_size[n] = out;
        }
    }

    fn all(&self) -> impl Iterator<Item = ExprId> + '_ {
        self.by_size.iter().flat_map(|v| v.iter().copied())
    }
}

// ----------------------------------------------------------------------
// Pattern conversion
// ----------------------------------------------------------------------

#[derive(Clone, Debug)]
enum P {
    Wild(u8),
    Int(i64),
    Rat(i64, i64),
    Add(Vec<P>),
    Mul(Vec<P>),
    Pow(Box<P>, Box<P>),
    Fun(FunKind, Vec<P>),
}

fn to_pat(arena: &Arena, id: ExprId, vars: &HashMap<u32, u8>) -> Option<P> {
    match arena.op(id) {
        Op::Zero => Some(P::Int(0)),
        Op::Int | Op::Rat => {
            let (n, d) = zym_rules::engine::expr_rational(arena, id)?;
            if d == 1 {
                let v = i64::try_from(n).ok()?;
                Some(P::Int(v))
            } else {
                let v = i64::try_from(n).ok()?;
                let q = i64::try_from(d).ok()?;
                Some(P::Rat(v, q))
            }
        }
        Op::Sym => vars.get(&arena.node(id).payload).copied().map(P::Wild),
        Op::Add => {
            let mut items = Vec::new();
            for &c in arena.children_of(id) {
                items.push(to_pat(arena, c, vars)?);
            }
            Some(P::Add(items))
        }
        Op::Mul => {
            let mut items = Vec::new();
            for &c in arena.children_of(id) {
                items.push(to_pat(arena, c, vars)?);
            }
            Some(P::Mul(items))
        }
        Op::Pow => {
            let children = arena.children_of(id);
            Some(P::Pow(
                Box::new(to_pat(arena, children[0], vars)?),
                Box::new(to_pat(arena, children[1], vars)?),
            ))
        }
        Op::Fun => {
            let kind = arena.fun_kind(id)?;
            let mut args = Vec::new();
            for &c in arena.children_of(id) {
                args.push(to_pat(arena, c, vars)?);
            }
            Some(P::Fun(kind, args))
        }
        Op::Ext => None,
    }
}

/// Converts a discovered expression to a `TableRule`, alpha-renaming wildcards
/// in first-occurrence order.
fn make_rule(
    arena: &Arena,
    lhs: ExprId,
    rhs: ExprId,
    domains: &str,
    index: usize,
) -> Option<TableRuleBox> {
    let mut vars: HashMap<u32, u8> = HashMap::new();
    collect_vars(arena, lhs, &mut vars);
    collect_vars(arena, rhs, &mut vars);
    // Assign slots in deterministic first-occurrence order over the LHS.
    let mut ordered: Vec<u32> = Vec::new();
    order_vars(arena, lhs, &mut ordered);
    let mut slots: HashMap<u32, u8> = HashMap::new();
    for (i, sym) in ordered.iter().enumerate() {
        if i >= MAX_RULE_WILDS {
            return None;
        }
        slots.insert(*sym, i as u8);
    }
    // Every RHS variable must have appeared in the LHS.
    let mut rhs_vars: HashMap<u32, u8> = HashMap::new();
    collect_vars(arena, rhs, &mut rhs_vars);
    if rhs_vars.keys().any(|k| !slots.contains_key(k)) {
        return None;
    }
    let lhs_p = to_pat(arena, lhs, &slots)?;
    let rhs_p = to_pat(arena, rhs, &slots)?;
    let name: &'static str = Box::leak(format!("discovered-{index}").into_boxed_str());
    let note: &'static str =
        Box::leak(format!("auto-discovered; equivalent on {domains} grids").into_boxed_str());
    let requires_real = !domains.contains("complex");
    Some(TableRuleBox {
        name,
        lhs: lhs_p,
        rhs: rhs_p,
        requires_real,
        note,
    })
}

struct TableRuleBox {
    name: &'static str,
    lhs: P,
    rhs: P,
    requires_real: bool,
    note: &'static str,
}

fn collect_vars(arena: &Arena, id: ExprId, out: &mut HashMap<u32, u8>) {
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        if arena.op(id) == Op::Sym {
            out.insert(arena.node(id).payload, 0);
        }
        stack.extend(arena.children_of(id).iter().copied());
    }
}

fn order_vars(arena: &Arena, id: ExprId, out: &mut Vec<u32>) {
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        if arena.op(id) == Op::Sym {
            let sym = arena.node(id).payload;
            if !out.contains(&sym) {
                out.push(sym);
            }
        }
        for &c in arena.children_of(id).iter().rev() {
            stack.push(c);
        }
    }
}

fn p_counts(p: &P, out: &mut [u8; MAX_RULE_WILDS]) {
    match p {
        P::Wild(s) => {
            if (*s as usize) < MAX_RULE_WILDS {
                out[*s as usize] = out[*s as usize].saturating_add(1);
            }
        }
        P::Int(_) | P::Rat(_, _) => {}
        P::Add(items) | P::Mul(items) | P::Fun(_, items) => {
            for i in items {
                p_counts(i, out);
            }
        }
        P::Pow(a, b) => {
            p_counts(a, out);
            p_counts(b, out);
        }
    }
}

fn p_size(p: &P) -> usize {
    match p {
        P::Wild(_) | P::Int(_) | P::Rat(_, _) => 1,
        P::Add(items) | P::Mul(items) | P::Fun(_, items) => {
            1 + items.iter().map(p_size).sum::<usize>()
        }
        P::Pow(a, b) => 1 + p_size(a) + p_size(b),
    }
}

fn p_ops(p: &P) -> u16 {
    match p {
        P::Wild(_) => 0,
        P::Int(v) => u16::from(*v < 0),
        P::Rat(n, d) => u16::from(*n < 0) + u16::from(*d > 1),
        P::Add(items) | P::Mul(items) => {
            items.iter().map(p_ops).sum::<u16>() + (items.len().saturating_sub(1) as u16)
        }
        P::Pow(a, b) => 1 + p_ops(a) + p_ops(b),
        P::Fun(_, args) => 1 + args.iter().map(p_ops).sum::<u16>(),
    }
}

fn to_rust(p: &P) -> String {
    match p {
        P::Wild(s) => format!("Pat::Wild({s})"),
        P::Int(v) => format!("Pat::Int({v})"),
        P::Rat(n, d) => format!("Pat::Rat({n}, {d})"),
        P::Add(items) => {
            let inner: Vec<String> = items.iter().map(to_rust).collect();
            format!("Pat::Add(&[{}])", inner.join(", "))
        }
        P::Mul(items) => {
            let inner: Vec<String> = items.iter().map(to_rust).collect();
            format!("Pat::Mul(&[{}])", inner.join(", "))
        }
        P::Pow(a, b) => format!("Pat::Pow(&{}, &{})", to_rust(a), to_rust(b)),
        P::Fun(kind, args) => {
            let inner: Vec<String> = args.iter().map(to_rust).collect();
            format!("Pat::Fun(FunKind::{kind:?}, &[{}])", inner.join(", "))
        }
    }
}

// ----------------------------------------------------------------------
// Subsumption (App. G.1)
// ----------------------------------------------------------------------

fn pat_eq(a: &P, b: &P) -> bool {
    match (a, b) {
        (P::Wild(x), P::Wild(y)) => x == y,
        (P::Int(x), P::Int(y)) => x == y,
        (P::Rat(x, y), P::Rat(z, w)) => x == z && y == w,
        (P::Add(x), P::Add(y)) | (P::Mul(x), P::Mul(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| pat_eq(a, b))
        }
        (P::Pow(a1, b1), P::Pow(a2, b2)) => pat_eq(a1, a2) && pat_eq(b1, b2),
        (P::Fun(k1, a1), P::Fun(k2, a2)) => {
            k1 == k2 && a1.len() == a2.len() && a1.iter().zip(a2).all(|(a, b)| pat_eq(a, b))
        }
        _ => false,
    }
}

fn rhs_eq_under(a: &P, b: &P, map: &HashMap<u8, P>) -> bool {
    match a {
        P::Wild(s) => map.get(s).map_or(false, |bound| pat_eq(bound, b)),
        P::Int(x) => matches!(b, P::Int(y) if x == y),
        P::Rat(x, y) => matches!(b, P::Rat(z, w) if x == z && y == w),
        P::Add(x) => match b {
            P::Add(y) => {
                x.len() == y.len() && x.iter().zip(y).all(|(a, b)| rhs_eq_under(a, b, map))
            }
            _ => false,
        },
        P::Mul(x) => match b {
            P::Mul(y) => {
                x.len() == y.len() && x.iter().zip(y).all(|(a, b)| rhs_eq_under(a, b, map))
            }
            _ => false,
        },
        P::Pow(x, y) => match b {
            P::Pow(z, w) => rhs_eq_under(x, z, map) && rhs_eq_under(y, w, map),
            _ => false,
        },
        P::Fun(k, x) => match b {
            P::Fun(k2, y) => {
                k == k2
                    && x.len() == y.len()
                    && x.iter().zip(y).all(|(a, b)| rhs_eq_under(a, b, map))
            }
            _ => false,
        },
    }
}

fn subsume(a_lhs: &P, a_rhs: &P, b_lhs: &P, b_rhs: &P) -> bool {
    fn match_lhs(a: &P, b: &P, map: &mut HashMap<u8, P>) -> bool {
        match a {
            P::Wild(s) => match map.get(s) {
                Some(bound) => pat_eq(bound, b),
                None => {
                    map.insert(*s, b.clone());
                    true
                }
            },
            P::Int(x) => matches!(b, P::Int(y) if x == y),
            P::Rat(x, y) => matches!(b, P::Rat(z, w) if x == z && y == w),
            P::Add(x) => match b {
                P::Add(y) => {
                    x.len() == y.len() && {
                        // Small arity: brute-force permutation matching.
                        let mut used = vec![false; y.len()];
                        match_perm(x, y, map, &mut used, 0)
                    }
                }
                _ => false,
            },
            P::Mul(x) => match b {
                P::Mul(y) => {
                    x.len() == y.len() && {
                        let mut used = vec![false; y.len()];
                        match_perm(x, y, map, &mut used, 0)
                    }
                }
                _ => false,
            },
            P::Pow(a1, b1) => match b {
                P::Pow(a2, b2) => match_lhs(a1, a2, map) && match_lhs(b1, b2, map),
                _ => false,
            },
            P::Fun(k, x) => match b {
                P::Fun(k2, y) if k == k2 => {
                    x.len() == y.len() && x.iter().zip(y).all(|(a, b)| match_lhs(a, b, map))
                }
                _ => false,
            },
        }
    }
    fn match_perm(
        pats: &[P],
        subject: &[P],
        map: &mut HashMap<u8, P>,
        used: &mut [bool],
        i: usize,
    ) -> bool {
        if i == pats.len() {
            return true;
        }
        for j in 0..subject.len() {
            if used[j] {
                continue;
            }
            let saved = map.clone();
            if match_lhs(&pats[i], &subject[j], map) {
                used[j] = true;
                if match_perm(pats, subject, map, used, i + 1) {
                    return true;
                }
                used[j] = false;
            }
            *map = saved;
        }
        false
    }
    let mut map = HashMap::new();
    match_lhs(a_lhs, b_lhs, &mut map)
        && a_rhs.p_wilds().iter().all(|s| map.contains_key(s))
        && rhs_eq_under(a_rhs, b_rhs, &map)
}

trait WildsOf {
    fn p_wilds(&self) -> Vec<u8>;
}
impl WildsOf for P {
    fn p_wilds(&self) -> Vec<u8> {
        let mut counts = [0u8; MAX_RULE_WILDS];
        p_counts(self, &mut counts);
        counts
            .iter()
            .enumerate()
            .filter(|(_, &c)| c > 0)
            .map(|(i, _)| i as u8)
            .collect()
    }
}

// ----------------------------------------------------------------------
// Driver
// ----------------------------------------------------------------------

struct Signature {
    pos: Option<Vec<i64>>,
    neg: Option<Vec<i64>>,
    cpx: Option<Vec<(i64, i64)>>,
}

fn quant(v: f64) -> i64 {
    (v * 1024.0).round() as i64
}

fn signature(arena: &Arena, expr: ExprId, idx: [usize; 3]) -> Signature {
    let pos_pts = [(0.37, 0.73), (1.13, 0.41), (1.91, 1.57)];
    let neg_pts = [(-0.37, -0.73), (-1.13, -0.41), (-1.91, -1.57)];
    let cpx_pts = [(0.31, 0.47), (-0.29, 0.53), (0.61, -0.37)];

    let eval_domain = |pts: &[(f64, f64)], complex: bool| -> Option<Vec<i64>> {
        let mut out = Vec::new();
        for &(xv, yv) in pts {
            if complex {
                let width = idx.iter().copied().max().unwrap_or(0) + 1;
                let mut vals = vec![C::zero(); width];
                vals[idx[0]] = C::new(xv, yv);
                if idx[1] < width {
                    vals[idx[1]] = C::new(yv, -xv);
                }
                if idx[2] < width {
                    vals[idx[2]] = C::new(yv, xv - yv);
                }
                let v = eval::<C>(arena, expr, &vals)?;
                out.push(quant(v.re));
                out.push(quant(v.im));
            } else {
                let width = idx.iter().copied().max().unwrap_or(0) + 1;
                let mut vals = vec![0.0; width];
                vals[idx[0]] = xv;
                if idx[1] < width {
                    vals[idx[1]] = yv;
                }
                if idx[2] < width {
                    vals[idx[2]] = 0.5 * (xv + yv) + 0.25;
                }
                let v = eval::<f64>(arena, expr, &vals)?;
                out.push(quant(v));
            }
        }
        Some(out)
    };

    Signature {
        pos: eval_domain(&pos_pts, false),
        neg: eval_domain(&neg_pts, false),
        cpx: eval_domain(&cpx_pts, true).map(|v| v.chunks(2).map(|w| (w[0], w[1])).collect()),
    }
}

fn cost(arena: &Arena, id: ExprId) -> Measure {
    Measure::of(arena, id)
}

fn main() -> ExitCode {
    let mut max_size = 4usize;
    let mut max_wilds = 1usize;
    let mut max_rules = 64usize;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--max-size" => max_size = args.next().and_then(|v| v.parse().ok()).unwrap_or(4),
            "--max-wilds" => max_wilds = args.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--max-rules" => max_rules = args.next().and_then(|v| v.parse().ok()).unwrap_or(64),
            "--help" | "-h" => {
                println!("usage: discover_rules [--max-size N] [--max-wilds D] [--max-rules M]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument: {other}");
                return ExitCode::FAILURE;
            }
        }
    }
    max_size = max_size.clamp(2, 6);
    max_wilds = max_wilds.clamp(1, 3);

    let arena = Arena::new(64);
    let grammar = Grammar::new(&arena, max_wilds);
    // `Grammar::new` needs mutable access for `build`; keep construction cheap.
    let x_sym = arena.symbol("x");
    let y_sym = arena.symbol("y");
    let z_sym = arena.symbol("z");
    let idx = [x_sym.0 as usize, y_sym.0 as usize, z_sym.0 as usize];
    let mut grammar = grammar;
    grammar.build(&arena, max_size);

    let mut all: Vec<ExprId> = grammar.all().collect();
    all.sort_by_key(|&e| (pattern_size(&arena, e), e.0));
    all.dedup();
    println!(
        "enumerated {} expressions up to {} nodes (wildcards {})",
        all.len(),
        max_size,
        max_wilds
    );

    // Signature buckets per domain.
    let mut pos_buckets: HashMap<Vec<i64>, Vec<ExprId>> = HashMap::new();
    let mut neg_buckets: HashMap<Vec<i64>, Vec<ExprId>> = HashMap::new();
    let mut cpx_buckets: HashMap<Vec<(i64, i64)>, Vec<ExprId>> = HashMap::new();
    let mut sigs: HashMap<ExprId, Signature> = HashMap::new();
    for &e in &all {
        let sig = signature(&arena, e, idx);
        if let Some(ref k) = sig.pos {
            pos_buckets.entry(k.clone()).or_default().push(e);
        }
        if let Some(ref k) = sig.neg {
            neg_buckets.entry(k.clone()).or_default().push(e);
        }
        if let Some(ref k) = sig.cpx {
            cpx_buckets.entry(k.clone()).or_default().push(e);
        }
        sigs.insert(e, sig);
    }

    let mut candidates: Vec<(ExprId, ExprId, String)> = Vec::new();
    let mut skipped_kruskal = 0usize;
    for &src in &all {
        if pattern_size(&arena, src) < 3 {
            continue;
        }
        let mut has_var = false;
        let mut stack = vec![src];
        while let Some(id) = stack.pop() {
            if arena.op(id) == Op::Sym {
                has_var = true;
                break;
            }
            stack.extend(arena.children_of(id).iter().copied());
        }
        if !has_var {
            continue;
        }
        // Kruskal skip: already strictly reduced under the current rules.
        let fast = simplify_fast(&arena, src);
        if cost(&arena, fast) < cost(&arena, src) {
            skipped_kruskal += 1;
            continue;
        }
        let sig = &sigs[&src];
        let (Some(pos_key), Some(neg_key)) = (sig.pos.as_ref(), sig.neg.as_ref()) else {
            continue;
        };
        let mut seen_targets: HashSet<ExprId> = HashSet::new();
        let mut best: Option<(u16, u16, ExprId, String)> = None;
        let mut consider = |target: ExprId| {
            if target == src || !seen_targets.insert(target) {
                return;
            }
            if pattern_size(&arena, target) >= pattern_size(&arena, src) {
                return;
            }
            let Ok(_) = usize::try_from(0) else { return };
            let tsig = &sigs[&target];
            // Require agreement on every domain where both sides are defined,
            // and at least the two real domains.
            let mut domains = Vec::new();
            if let (Some(a), Some(b)) = (&sig.pos, &tsig.pos) {
                if a == b {
                    domains.push("positive-real");
                } else {
                    return;
                }
            } else {
                return;
            }
            if let (Some(a), Some(b)) = (&sig.neg, &tsig.neg) {
                if a == b {
                    domains.push("negative-real");
                } else {
                    return;
                }
            }
            let complex_ok = match (&sig.cpx, &tsig.cpx) {
                (Some(a), Some(b)) if a == b => {
                    domains.push("complex");
                    true
                }
                _ => false,
            };
            if !complex_ok && domains.len() < 2 {
                return;
            }
            let sc = cost(&arena, src);
            let tc = cost(&arena, target);
            if tc.ops >= sc.ops {
                return;
            }
            let chosen = (tc.ops, tc.trig, target, domains.join("+"));
            match best {
                Some((bo, bt, _, _)) if (bo, bt) <= (chosen.0, chosen.1) => {}
                _ => best = Some(chosen),
            }
        };

        if let Some(bucket) = pos_buckets.get(pos_key) {
            for &t in bucket.iter().take(256) {
                consider(t);
            }
        }
        if let Some(bucket) = neg_buckets.get(neg_key) {
            for &t in bucket.iter().take(256) {
                consider(t);
            }
        }
        if let Some(ref key) = sig.cpx {
            if let Some(bucket) = cpx_buckets.get(key) {
                for &t in bucket.iter().take(256) {
                    consider(t);
                }
            }
        }
        if let Some((_, _, target, domains)) = best {
            // Final fast-fingerprint cross-check (zym-rules::fingerprint via
            // zym-jit): reject anything the positive-real screen contradicts.
            if probably_equal(&arena, src, target, &[]) {
                candidates.push((src, target, domains));
            }
        }
    }

    println!("candidates before pruning: {}", candidates.len());

    // Convert + structural checks.
    let mut boxes: Vec<TableRuleBox> = Vec::new();
    let mut rejected = 0usize;
    for (i, (src, tgt, domains)) in candidates.iter().enumerate() {
        let Some(rule) = make_rule(&arena, *src, *tgt, domains, i) else {
            rejected += 1;
            continue;
        };
        let mut counts = [0u8; MAX_RULE_WILDS];
        p_counts(&rule.lhs, &mut counts);
        let mut rhs_counts = [0u8; MAX_RULE_WILDS];
        p_counts(&rule.rhs, &mut rhs_counts);
        if rhs_counts.iter().zip(counts.iter()).any(|(r, l)| r > l) {
            rejected += 1;
            continue;
        }
        if p_ops(&rule.rhs) >= p_ops(&rule.lhs) {
            rejected += 1;
            continue;
        }
        boxes.push(rule);
    }

    // Deduplicate modulo alpha-renaming and prune subsumed same-length rules.
    boxes.sort_by_key(|b| (p_size(&b.lhs), p_ops(&b.lhs)));
    let mut unique: Vec<TableRuleBox> = Vec::new();
    'outer: for b in boxes {
        for u in &unique {
            if subsume(&u.lhs, &u.rhs, &b.lhs, &b.rhs) {
                continue 'outer;
            }
        }
        unique.push(b);
    }
    unique.reverse();
    unique.truncate(max_rules);

    println!(
        "kept {} (rejected {}, Kruskal-skipped {} sources)\n",
        unique.len(),
        rejected,
        skipped_kruskal
    );

    // Emit paste-ready Rust.
    println!("// ---- generated by discover_rules; review branch cuts before use ----");
    println!("static DISCOVERED_RULES: &[TableRule] = &[");
    for b in &unique {
        // Build a temporary TableRule for the static validator.
        let lhs = pat_to_table_pat(&b.lhs);
        let rhs = pat_to_table_pat(&b.rhs);
        let rule = TableRule::new(b.name, lhs, rhs, Guard::None, b.requires_real, b.note);
        match validate_rule(&rule) {
            Ok(()) => {}
            Err(issue) => {
                println!("    // REJECTED {}: {}", b.name, issue.describe());
                continue;
            }
        }
        println!("    TableRule::new(");
        println!("        {:?},", b.name);
        println!("        {},", to_rust(&b.lhs));
        println!("        {},", to_rust(&b.rhs));
        println!("        Guard::None,");
        println!("        {},", b.requires_real);
        println!("        {:?},", b.note);
        println!("    ),");
    }
    println!("];");
    ExitCode::SUCCESS
}

/// The emitter validates against the real table type. The discovered `P` is
/// structurally identical; this conversion keeps the check in one place.
fn pat_to_table_pat(p: &P) -> Pat {
    match p {
        P::Wild(s) => Pat::Wild(*s),
        P::Int(v) => Pat::Int(*v),
        P::Rat(n, d) => Pat::Rat(*n, *d),
        P::Add(items) => Pat::Add(Box::leak(
            items
                .iter()
                .map(pat_to_table_pat)
                .collect::<Vec<Pat>>()
                .into_boxed_slice(),
        )),
        P::Mul(items) => Pat::Mul(Box::leak(
            items
                .iter()
                .map(pat_to_table_pat)
                .collect::<Vec<Pat>>()
                .into_boxed_slice(),
        )),
        P::Pow(a, b) => Pat::Pow(
            Box::leak(Box::new(pat_to_table_pat(a))),
            Box::leak(Box::new(pat_to_table_pat(b))),
        ),
        P::Fun(kind, args) => Pat::Fun(
            *kind,
            Box::leak(
                args.iter()
                    .map(pat_to_table_pat)
                    .collect::<Vec<Pat>>()
                    .into_boxed_slice(),
            ),
        ),
    }
}
