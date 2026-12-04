//! precedence, exact numbers, LaTeX coverage, pretty
//! output, 1000-expression bidirectional round-trips, deep-DAG safety, error
//! spans and the zero-leak audit.

use zym_core::{
    Arena, ConstId, ExprId, ExtKind, ExtNode, FunKind, LogicOp, RegionKind, RelOp, SetOp, SpecialId,
};
use zym_syntax::{
    format_infix, format_infix_into, format_latex, format_latex_into, parse_infix, parse_latex,
    DisplayOrder, FormatConfig, LatexConfig, ParseConfig, ParseErrorKind,
};

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn parse_ok(arena: &Arena, src: &str) -> ExprId {
    match parse_infix(arena, src) {
        Ok(id) => id,
        Err(err) => panic!("infix parse of `{src}` failed: {err}"),
    }
}

fn latex_ok(arena: &Arena, src: &str) -> ExprId {
    match parse_latex(arena, src) {
        Ok(id) => id,
        Err(err) => panic!("latex parse of `{src}` failed: {err}"),
    }
}

fn id_and_hash(arena: &Arena, id: ExprId) -> (ExprId, u64) {
    (id, arena.meta(id).hash64)
}

fn dump_tree(arena: &Arena, id: ExprId, depth: usize, out: &mut String) {
    use std::fmt::Write as _;
    let pad = "  ".repeat(depth);
    let node = arena.node(id);
    let extra = if node.op() == zym_core::Op::Sym {
        format!(
            " name={:?}",
            arena.symbols.name(zym_core::SymbolId(node.payload))
        )
    } else {
        String::new()
    };
    let _ = writeln!(
        out,
        "{pad}{id:?} op={:?} flags={} ext={:?}{extra}",
        node.op(),
        node.flags,
        arena.ext_of(id)
    );
    if depth < 4 {
        for &child in arena.children_of(id) {
            dump_tree(arena, child, depth + 1, out);
        }
    }
}

// ---------------------------------------------------------------------------
// Precedence and associativity
// ---------------------------------------------------------------------------

#[test]
fn precedence_and_associativity() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let z = sym(&arena, "z");

    let two = arena.int(B, 2);
    let three = arena.int(B, 3);

    // -x^2 == -(x^2)
    let expected = arena.neg(B, arena.pow(B, x, two));
    assert_eq!(parse_ok(&arena, "-x^2"), expected);

    // -2^3 == -8
    assert_eq!(parse_ok(&arena, "-2^3"), arena.int(B, -8));

    // (-2)^2 == 4
    assert_eq!(parse_ok(&arena, "(-2)^2"), arena.int(B, 4));

    // a^b^c == a^(b^c)
    let expected = arena.pow(B, x, arena.pow(B, y, z));
    assert_eq!(parse_ok(&arena, "x^y^z"), expected);

    // a - b - c == (a - b) - c
    let expected = arena.sub(B, arena.sub(B, x, y), z);
    assert_eq!(parse_ok(&arena, "x - y - z"), expected);

    // a / b / c == (a / b) / c
    let inverse_y = arena.pow(B, y, arena.int(B, -1));
    let inverse_z = arena.pow(B, z, arena.int(B, -1));
    let expected = arena.mul(B, &[x, inverse_y, inverse_z]);
    assert_eq!(parse_ok(&arena, "x / y / z"), expected);

    // x^-2 == Pow(x, -2)
    let expected = arena.pow(B, x, arena.int(B, -2));
    assert_eq!(parse_ok(&arena, "x^-2"), expected);

    // x^-y^2 == Pow(x, -(y^2))
    let expected = arena.pow(B, x, arena.neg(B, arena.pow(B, y, two)));
    assert_eq!(parse_ok(&arena, "x^-y^2"), expected);

    // 2x + 3y
    let expected = arena.add(B, &[arena.mul(B, &[two, x]), arena.mul(B, &[three, y])]);
    assert_eq!(parse_ok(&arena, "2x + 3y"), expected);

    // (x+1)(x-1)
    let expected = arena.mul(
        B,
        &[
            arena.add(B, &[x, arena.int(B, 1)]),
            arena.add(B, &[x, arena.int(B, -1)]),
        ],
    );
    assert_eq!(parse_ok(&arena, "(x + 1)(x - 1)"), expected);

    // Ident(...) is always a call; 2(...) is multiplication.
    let call = parse_ok(&arena, "f(x + 1)");
    let expected_call =
        arena.intern_custom_fun(B, arena.symbol("f"), &[arena.add(B, &[x, arena.int(B, 1)])]);
    assert_eq!(call, expected_call);
    let product = parse_ok(&arena, "2(x + 1)");
    let expected_product = arena.mul(B, &[two, arena.add(B, &[x, arena.int(B, 1)])]);
    assert_eq!(product, expected_product);
    assert_ne!(call, product);

    // 1/(x*y) != (1/x)*y
    let reciprocal_product = parse_ok(&arena, "1/(x*y)");
    let product_reciprocal = parse_ok(&arena, "(1/x)*y");
    assert_ne!(reciprocal_product, product_reciprocal);

    // Implicit multiplication binds tighter than division on the left.
    let expected = arena.mul(B, &[x, y]);
    assert_eq!(parse_ok(&arena, "(x)(y)"), expected);
}

#[test]
fn implicit_multiplication_forms() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let two = arena.int(B, 2);
    let pi = arena.const_in_region(B, ConstId::Pi);
    let sin_x = arena.fun(B, FunKind::Sin, &[x]);

    assert_eq!(parse_ok(&arena, "2x"), arena.mul(B, &[two, x]));
    assert_eq!(parse_ok(&arena, "2 pi"), arena.mul(B, &[two, pi]));
    assert_eq!(parse_ok(&arena, "2sin(x)"), arena.mul(B, &[two, sin_x]));
    assert_eq!(
        parse_ok(&arena, "(x + 1)x"),
        arena.mul(B, &[arena.add(B, &[x, arena.int(B, 1)]), x])
    );
    // `x y` is not one of the allowed adjacent pairs.
    let err = parse_infix(&arena, "x y").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::TrailingTokens);
}

// ---------------------------------------------------------------------------
// Exact numbers
// ---------------------------------------------------------------------------

#[test]
fn exact_decimal_literals() {
    let arena = Arena::new(4);
    assert_eq!(parse_ok(&arena, "0.25"), arena.rat(B, 1, 4));
    assert_eq!(parse_ok(&arena, "1.5e-3"), arena.rat(B, 3, 2000));
    assert_eq!(parse_ok(&arena, "2e4"), arena.int(B, 20_000));
    assert_eq!(parse_ok(&arena, "0.2500"), arena.rat(B, 1, 4));
    assert_eq!(parse_ok(&arena, "1e-3"), arena.rat(B, 1, 1000));
    assert_eq!(parse_ok(&arena, "-0.5"), arena.rat(B, -1, 2));
}

#[test]
fn two_hundred_digit_integer_round_trips() {
    let arena = Arena::new(4);
    let digits: String = "1234567890".repeat(20);
    assert_eq!(digits.len(), 200);
    let parsed = parse_ok(&arena, &digits);
    let coeff = arena.coeff_of(parsed).expect("numeric leaf");
    assert!(coeff.is_big(), "200-digit integer must live in BigArena");
    assert_eq!(format_infix(&arena, parsed), digits);
    assert_eq!(parse_ok(&arena, &format_infix(&arena, parsed)), parsed);
}

// ---------------------------------------------------------------------------
// LaTeX coverage
// ---------------------------------------------------------------------------

#[test]
fn latex_core_coverage() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let n = sym(&arena, "n");
    let k = sym(&arena, "k");
    let one = arena.int(B, 1);

    let num = arena.add(B, &[arena.pow(B, x, arena.int(B, 2)), arena.int(B, -1)]);
    let den = arena.add(B, &[x, one]);
    let expected = arena.mul(B, &[num, arena.pow(B, den, arena.int(B, -1))]);
    assert_eq!(latex_ok(&arena, r"\frac{x^2 - 1}{x + 1}"), expected);

    assert_eq!(latex_ok(&arena, r"\frac12"), arena.rat(B, 1, 2));
    assert_eq!(
        latex_ok(&arena, r"\frac 1 x"),
        arena.pow(B, x, arena.int(B, -1))
    );

    assert_eq!(
        latex_ok(&arena, r"\sqrt{x+1}"),
        arena.fun(B, FunKind::Sqrt, &[arena.add(B, &[x, one])])
    );
    assert_eq!(
        latex_ok(&arena, r"\sqrt[3]{x}"),
        arena.pow(B, x, arena.rat(B, 1, 3))
    );

    let sin_x = arena.fun(B, FunKind::Sin, &[x]);
    let cos_x = arena.fun(B, FunKind::Cos, &[x]);
    assert_eq!(
        latex_ok(&arena, r"\sin^2 x + \cos^2 x"),
        arena.add(
            B,
            &[
                arena.pow(B, sin_x, arena.int(B, 2)),
                arena.pow(B, cos_x, arena.int(B, 2)),
            ]
        )
    );
    assert_eq!(
        latex_ok(&arena, r"\sin x \cos x"),
        arena.mul(B, &[sin_x, cos_x])
    );

    let two_x = arena.mul(B, &[arena.int(B, 2), x]);
    assert_eq!(
        latex_ok(&arena, r"\sin 2x \cos 2x"),
        arena.mul(
            B,
            &[
                arena.fun(B, FunKind::Sin, &[two_x]),
                arena.fun(B, FunKind::Cos, &[two_x]),
            ]
        )
    );

    assert_eq!(
        latex_ok(&arena, r"\sin^{-1}(x)"),
        arena.fun(B, FunKind::Asin, &[x])
    );
    assert_eq!(
        latex_ok(&arena, r"\tan^{-1}(x)"),
        arena.fun(B, FunKind::Atan, &[x])
    );

    assert_eq!(
        latex_ok(&arena, r"\left|x - 1\right|"),
        arena.fun(B, FunKind::Abs, &[arena.add(B, &[x, arena.int(B, -1)])])
    );

    let alpha = sym(&arena, "alpha");
    let x1 = sym(&arena, "x_1");
    let y12 = sym(&arena, "y_12");
    assert_eq!(
        latex_ok(&arena, r"2\alpha x_1 y_{12}"),
        arena.mul(B, &[arena.int(B, 2), alpha, x1, y12])
    );
    assert_eq!(
        latex_ok(&arena, r"\mathit{foo} + 1"),
        arena.add(B, &[sym(&arena, "foo"), one])
    );

    // Ext forms.
    let integral = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Integral, 0, 0, 0),
        &[arena.pow(B, x, arena.int(B, 2)), x, arena.int(B, 0), one],
    );
    assert_eq!(latex_ok(&arena, r"\int_0^1 x^2 \, dx"), integral);

    let limit = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Limit, 0, 0, 0),
        &[
            arena.mul(B, &[sin_x, arena.pow(B, x, arena.int(B, -1))]),
            x,
            arena.int(B, 0),
        ],
    );
    assert_eq!(latex_ok(&arena, r"\lim_{x \to 0} \frac{\sin x}{x}"), limit);

    let sum = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Sum, 0, 0, 0),
        &[arena.pow(B, x, k), k, arena.int(B, 0), n],
    );
    assert_eq!(latex_ok(&arena, r"\sum_{k=0}^{n} x^k"), sum);

    let order = arena.intern_ext(B, ExtNode::new(ExtKind::Order, 0, 0, 0), &[x]);
    assert_eq!(latex_ok(&arena, r"\mathcal{O}(x)"), order);

    // Direction markers.
    let right = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Limit, 1, 0, 0),
        &[arena.fun(B, FunKind::Sin, &[x]), x, arena.int(B, 0)],
    );
    assert_eq!(latex_ok(&arena, r"\lim_{x \to 0^+} \sin x"), right);

    let negative_infinity = arena.neg(B, arena.const_in_region(B, ConstId::Infinity));
    let at_neg_inf = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Limit, 0, 0, 0),
        &[x, x, negative_infinity],
    );
    assert_eq!(latex_ok(&arena, r"\lim_{x \to -\infty} x"), at_neg_inf);
}

#[test]
fn latex_bare_order_and_function_power_arguments() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let one = arena.int(B, 1);
    let order_x = arena.intern_ext(B, ExtNode::new(ExtKind::Order, 0, 0, 0), &[x]);

    // Bare `O(expr)` is the same order term as `\mathcal{O}(expr)`.
    assert_eq!(latex_ok(&arena, r"O(x)"), order_x);
    assert_eq!(latex_ok(&arena, r"O\left(x\right)"), order_x);
    assert_eq!(latex_ok(&arena, r"\mathcal{O}(x)"), order_x);
    assert_eq!(latex_ok(&arena, r"\mathcal{O}\left(x\right)"), order_x);
    assert_eq!(
        parse_latex(&arena, &format_latex(&arena, order_x)).unwrap(),
        order_x
    );

    // `O` stays an ordinary symbol when it is not called, and subscripts win.
    assert_eq!(
        latex_ok(&arena, "O + 1"),
        arena.add(B, &[sym(&arena, "O"), one])
    );
    assert_eq!(latex_ok(&arena, "O_1"), sym(&arena, "O_1"));

    // A bare `O()` / `O(x, y)` is an arity error rather than a product.
    let err = parse_latex(&arena, "O()").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::WrongArity);
    let err = parse_latex(&arena, "O(x, y)").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::WrongArity);

    // Unparenthesized function arguments consume one power term.
    assert_eq!(
        latex_ok(&arena, r"\sin x^2"),
        arena.fun(B, FunKind::Sin, &[arena.pow(B, x, arena.int(B, 2))])
    );
    assert_eq!(
        latex_ok(&arena, r"\sin 2x"),
        arena.fun(B, FunKind::Sin, &[arena.mul(B, &[arena.int(B, 2), x])])
    );
}

#[test]
fn latex_multichar_and_known_symbols() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let xy = sym(&arena, "xy");

    assert_eq!(latex_ok(&arena, "xy"), arena.mul(B, &[x, y]));
    assert_eq!(
        latex_ok(&arena, "2xy"),
        arena.mul(B, &[arena.int(B, 2), x, y])
    );

    let mut cfg = LatexConfig::default();
    cfg.split_multichar_vars = false;
    assert_eq!(
        zym_syntax::parse_latex_with_config(&arena, "xy", &cfg).unwrap(),
        xy
    );

    let mut known = LatexConfig::default();
    known.known_symbols = &["xy"];
    assert_eq!(
        zym_syntax::parse_latex_with_config(&arena, "xy", &known).unwrap(),
        xy
    );

    // Subscripted runs stay intact.
    assert_eq!(latex_ok(&arena, "xy_1"), sym(&arena, "xy_1"));
    assert_eq!(latex_ok(&arena, r"\alpha_0"), sym(&arena, "alpha_0"));
    assert_eq!(latex_ok(&arena, r"R_{in}"), sym(&arena, "R_in"));
}

#[test]
fn latex_pm_is_rejected() {
    let arena = Arena::new(4);
    let err = parse_latex(&arena, r"x \pm y").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::Unsupported);
    assert_eq!(err.span, 2..5);
}

// ---------------------------------------------------------------------------
// Pretty output
// ---------------------------------------------------------------------------

#[test]
fn pretty_infix_output() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");

    let quadratic = arena.add(
        B,
        &[
            arena.pow(B, x, arena.int(B, 2)),
            arena.mul(B, &[arena.int(B, 2), x]),
            arena.int(B, 1),
        ],
    );
    assert_eq!(format_infix(&arena, quadratic), "x^2 + 2*x + 1");

    let difference = arena.sub(B, x, y);
    assert_eq!(format_infix(&arena, difference), "x - y");

    assert_eq!(format_infix(&arena, arena.neg(B, x)), "-x");

    let one_over_sum = arena.pow(B, arena.add(B, &[x, arena.int(B, 1)]), arena.int(B, -1));
    assert_eq!(format_infix(&arena, one_over_sum), "1/(x + 1)");

    let one_over_product = arena.pow(B, arena.mul(B, &[x, y]), arena.int(B, -1));
    assert_eq!(format_infix(&arena, one_over_product), "1/(x*y)");

    // No `+ -1*y` or `1*x` artefacts in any of the above.
    for id in [quadratic, difference, one_over_sum, one_over_product] {
        let text = format_infix(&arena, id);
        assert!(!text.contains("+ -"), "{text}");
        assert!(!text.contains("1*x"), "{text}");
        assert!(!text.contains("-1*x"), "{text}");
    }

    // Coefficient / denominator splits.
    let half_x = arena.mul(B, &[arena.rat(B, 1, 2), x]);
    assert_eq!(format_infix(&arena, half_x), "x/2");
    let minus_half_x = arena.mul(B, &[arena.rat(B, -1, 2), x]);
    assert_eq!(format_infix(&arena, minus_half_x), "-x/2");
    let two_thirds_x = arena.mul(B, &[arena.rat(B, 2, 3), x]);
    assert_eq!(format_infix(&arena, two_thirds_x), "2*x/3");
}

#[test]
fn base_wrapping_and_negative_terms() {
    let arena = Arena::new(4);
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let c = sym(&arena, "c");
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");

    // `x - 2*y` never prints as `x + -2*y`.
    let minus_two_y = arena.mul(B, &[arena.int(B, -2), y]);
    let expr = arena.add(B, &[x, minus_two_y]);
    assert_eq!(format_infix(&arena, expr), "x - 2*y");

    // Composite bases are parenthesized only when required.
    let nested = arena.pow(B, arena.pow(B, a, b), c);
    assert_eq!(format_infix(&arena, nested), "(a^b)^c");
    assert_eq!(format_latex(&arena, nested), r"\left(a^{b}\right)^{c}");

    let half = arena.rat(B, 1, 2);
    let half_pow = arena.pow(B, half, x);
    assert_eq!(format_infix(&arena, half_pow), "(1/2)^x");
    assert_eq!(
        parse_infix(&arena, &format_infix(&arena, half_pow)).unwrap(),
        half_pow
    );
    let tex = format_latex(&arena, half_pow);
    assert_eq!(parse_latex(&arena, &tex).unwrap(), half_pow, "{tex}");

    // A multi-factor denominator that is itself one factor.
    let a = sym(&arena, "a");
    let b = sym(&arena, "b");
    let cc = sym(&arena, "c");
    let d = sym(&arena, "d");
    let den = arena.mul(B, &[cc, arena.pow(B, d, arena.int(B, 2))]);
    let ratio = arena.mul(B, &[a, b, arena.pow(B, den, arena.int(B, -1))]);
    assert_eq!(format_infix(&arena, ratio), "a*b/(c*d^2)");
    assert_eq!(format_latex(&arena, ratio), r"\frac{a b}{c d^{2}}");
    assert_eq!(
        parse_infix(&arena, &format_infix(&arena, ratio)).unwrap(),
        ratio
    );
    assert_eq!(
        parse_latex(&arena, &format_latex(&arena, ratio)).unwrap(),
        ratio
    );

    // `-\sin(x)`, never `-1*sin(x)`.
    let sin_x = arena.fun(B, FunKind::Sin, &[x]);
    assert_eq!(format_infix(&arena, arena.neg(B, sin_x)), "-sin(x)");

    let square_of_sum = arena.pow(B, arena.add(B, &[x, y]), arena.int(B, 2));
    assert_eq!(format_infix(&arena, square_of_sum), "(x + y)^2");
    assert_eq!(
        format_latex(&arena, square_of_sum),
        r"\left(x + y\right)^{2}"
    );

    let neg_power_base = arena.pow(B, arena.neg(B, x), arena.int(B, 2));
    assert_eq!(format_infix(&arena, neg_power_base), "(-x)^2");
    let tex = format_latex(&arena, neg_power_base);
    assert!(tex.starts_with(r"\left(-x\right)^{2}"), "{tex}");
    assert_eq!(parse_latex(&arena, &tex).unwrap(), neg_power_base);
}

#[test]
fn pretty_latex_output() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let one = arena.int(B, 1);
    let num = arena.add(B, &[arena.pow(B, x, arena.int(B, 2)), arena.int(B, -1)]);
    let den = arena.add(B, &[x, one]);
    let ratio = arena.mul(B, &[num, arena.pow(B, den, arena.int(B, -1))]);
    assert_eq!(format_latex(&arena, ratio), r"\frac{x^{2} - 1}{x + 1}");

    let sqrt = arena.fun(B, FunKind::Sqrt, &[x]);
    assert_eq!(format_latex(&arena, sqrt), r"\sqrt{x}");

    let half_x = arena.mul(B, &[arena.rat(B, 1, 2), x]);
    assert_eq!(format_latex(&arena, half_x), r"\frac{x}{2}");
    let minus_half_x = arena.mul(B, &[arena.rat(B, -1, 2), x]);
    assert_eq!(format_latex(&arena, minus_half_x), r"-\frac{x}{2}");

    let one_over_sum = arena.pow(B, den, arena.int(B, -1));
    assert_eq!(format_latex(&arena, one_over_sum), r"\frac{1}{x + 1}");

    let xy = arena.mul(B, &[x, sym(&arena, "y")]);
    let one_over_xy = arena.pow(B, xy, arena.int(B, -1));
    assert_eq!(format_latex(&arena, one_over_xy), r"\frac{1}{x y}");

    // Numeric coefficient juxtaposition and `\cdot` between digits.
    let two_sin = arena.mul(B, &[arena.int(B, 2), arena.fun(B, FunKind::Sin, &[x])]);
    assert_eq!(format_latex(&arena, two_sin), r"2 \sin\left(x\right)");
    let power = arena.pow(B, arena.int(B, 3), x);
    let two_times_power = arena.mul(B, &[arena.int(B, 2), power]);
    assert_eq!(format_latex(&arena, two_times_power), r"2 \cdot 3^{x}");
}

// ---------------------------------------------------------------------------
// Bidirectional round-trip property test
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

struct Gen<'a> {
    arena: &'a Arena,
    rng: Rng,
    symbols: Vec<ExprId>,
    functions: Vec<FunKind>,
}

impl<'a> Gen<'a> {
    fn new(arena: &'a Arena, seed: u64) -> Self {
        let mut symbols = Vec::new();
        for name in [
            "x", "y", "z", "alpha", "beta", "foo", "x0", "x_1", "y_12", "R_in", "alpha_0",
        ] {
            symbols.push(sym(arena, name));
        }
        Self {
            arena,
            rng: Rng(seed | 1),
            symbols,
            functions: FunKind::ALL.to_vec(),
        }
    }

    fn leaf(&mut self) -> ExprId {
        let arena = self.arena;
        match self.rng.below(10) {
            0 => arena.int(B, self.rng.below(21) as i64 - 10),
            1 => arena.rat(
                B,
                self.rng.below(11) as i64 - 5,
                self.rng.below(9) as i64 + 1,
            ),
            2 => arena.const_in_region(
                B,
                [
                    ConstId::Pi,
                    ConstId::E,
                    ConstId::I,
                    ConstId::Infinity,
                    ConstId::NegInfinity,
                    ConstId::NaN,
                    ConstId::EulerGamma,
                    ConstId::Catalan,
                    ConstId::GoldenRatio,
                ][self.rng.below(9) as usize],
            ),
            3..=8 => {
                let idx = self.rng.below(self.symbols.len() as u64) as usize;
                self.symbols[idx]
            }
            _ => arena.float(B, (self.rng.below(1000) as f64) / 8.0),
        }
    }

    fn expr(&mut self, depth: u32) -> ExprId {
        if depth == 0 {
            return self.leaf();
        }
        let arena = self.arena;
        match self.rng.below(12) {
            0 | 1 => {
                let a = self.expr(depth - 1);
                let b = self.expr(depth - 1);
                arena.add(B, &[a, b])
            }
            2 | 3 => {
                let a = self.expr(depth - 1);
                let b = self.expr(depth - 1);
                arena.mul(B, &[a, b])
            }
            4 => {
                let base = self.nonzero(depth - 1);
                let exp = match self.rng.below(3) {
                    0 => arena.int(B, self.rng.below(9) as i64 - 4),
                    1 => arena.int(B, self.rng.below(5) as i64),
                    _ => self.expr(depth - 1),
                };
                arena.pow(B, base, exp)
            }
            5 => {
                let arg = self.expr(depth - 1);
                let f = self.functions[self.rng.below(self.functions.len() as u64) as usize];
                arena.fun(B, f, &[arg])
            }
            6 => {
                let a = self.expr(depth - 1);
                let b = self.expr(depth - 1);
                let f = arena.symbol(if self.rng.below(2) == 0 { "f" } else { "g" });
                arena.intern_custom_fun(B, f, &[a, b])
            }
            7 => {
                let body = self.expr(depth - 1);
                let var = self.symbols[self.rng.below(self.symbols.len() as u64) as usize];
                let lo = self.leaf();
                let hi = self.leaf();
                arena.intern_ext(B, ExtNode::new(ExtKind::Sum, 0, 0, 0), &[body, var, lo, hi])
            }
            8 => {
                let body = self.expr(depth - 1);
                let var = self.symbols[self.rng.below(self.symbols.len() as u64) as usize];
                let point = self.leaf();
                let dir = self.rng.below(3) as u16;
                arena.intern_ext(
                    B,
                    ExtNode::new(ExtKind::Limit, dir, 0, 0),
                    &[body, var, point],
                )
            }
            9 => {
                let body = self.expr(depth - 1);
                let var = self.symbols[self.rng.below(self.symbols.len() as u64) as usize];
                if self.rng.below(2) == 0 {
                    arena.intern_ext(B, ExtNode::new(ExtKind::Integral, 0, 0, 0), &[body, var])
                } else {
                    let lo = self.leaf();
                    let hi = self.leaf();
                    arena.intern_ext(
                        B,
                        ExtNode::new(ExtKind::Integral, 0, 0, 0),
                        &[body, var, lo, hi],
                    )
                }
            }
            10 => {
                let a = self.expr(depth - 1);
                let b = self.expr(depth - 1);
                let op = [
                    RelOp::Eq,
                    RelOp::Ne,
                    RelOp::Lt,
                    RelOp::Le,
                    RelOp::Gt,
                    RelOp::Ge,
                ][self.rng.below(6) as usize];
                arena.intern_ext(B, ExtNode::new(ExtKind::Relation, op as u16, 0, 0), &[a, b])
            }
            _ => {
                let arg = self.expr(depth - 1);
                match self.rng.below(9) {
                    0 => arena.intern_ext(B, ExtNode::new(ExtKind::Order, 0, 0, 0), &[arg]),
                    1 => {
                        let other = self.leaf();
                        arena.intern_ext(
                            B,
                            ExtNode::new(ExtKind::Set, SetOp::Interval as u16, 0, 0),
                            &[arg, other],
                        )
                    }
                    2 => arena.intern_ext(
                        B,
                        ExtNode::new(ExtKind::Set, SetOp::FiniteSet as u16, 0, 0),
                        &[arg, self.leaf()],
                    ),
                    3 => arena.intern_ext(
                        B,
                        ExtNode::new(ExtKind::Special, SpecialId::Erf as u16, 0, 0),
                        &[arg],
                    ),
                    4 => arena.intern_ext(
                        B,
                        ExtNode::new(ExtKind::Logic, LogicOp::And as u16, 0, 0),
                        &[arg, self.leaf()],
                    ),
                    5 => arena.intern_ext(
                        B,
                        ExtNode::new(ExtKind::RootOf, 0, 0, 0),
                        &[arg, self.leaf()],
                    ),
                    6 => arena.intern_ext(
                        B,
                        ExtNode::new(ExtKind::Piecewise, 0, 0, 0),
                        &[arg, self.leaf()],
                    ),
                    7 => arena.parallel(B, &[arg, self.leaf()]),
                    _ => arena.intern_ext(
                        B,
                        ExtNode::new(ExtKind::Complex, 0, 0, 0),
                        &[arg, self.leaf()],
                    ),
                }
            }
        }
    }

    fn nonzero(&mut self, depth: u32) -> ExprId {
        loop {
            let id = self.expr(depth);
            if let Some(coeff) = self.arena.coeff_of(id) {
                if self.arena.coeff_is_zero(B, coeff) {
                    continue;
                }
            }
            return id;
        }
    }
}

#[test]
fn thousand_expression_round_trip() {
    let arena = Arena::new(8);
    let mut gen = Gen::new(&arena, 0x5A59_4D5F_5359_4E54);
    let mut checked = 0usize;
    let mut sample = Vec::new();
    while checked < 1000 {
        let id = gen.expr(4);
        sample.push(id);
        checked += 1;
    }
    let configs = [FormatConfig::default(), FormatConfig::canonical()];
    for &cfg in &configs {
        for &id in &sample {
            let infix = zym_syntax::format_infix_with_config(&arena, id, &cfg);
            let reparsed = parse_infix(&arena, &infix).unwrap_or_else(|err| {
                panic!(
                    "infix round-trip failed ({:?}): {err}\n  {infix}",
                    cfg.order
                )
            });
            assert_eq!(
                id_and_hash(&arena, reparsed),
                id_and_hash(&arena, id),
                "infix mismatch ({:?}) for `{infix}`",
                cfg.order
            );

            let latex = zym_syntax::format_latex_with_config(&arena, id, &cfg);
            let reparsed = parse_latex(&arena, &latex).unwrap_or_else(|err| {
                panic!(
                    "latex round-trip failed ({:?}): {err}\n  {latex}",
                    cfg.order
                )
            });
            if id_and_hash(&arena, reparsed) != id_and_hash(&arena, id) {
                let mut report = format!("latex mismatch ({:?}) for `{latex}`\n", cfg.order);
                report.push_str("ORIGINAL:\n");
                dump_tree(&arena, id, 0, &mut report);
                report.push_str("REPARSED:\n");
                dump_tree(&arena, reparsed, 0, &mut report);
                panic!("{report}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Deep DAG safety
// ---------------------------------------------------------------------------

#[test]
fn deep_dag_formatting_and_parse_depth_cap() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");

    let mut nested_sin = x;
    for _ in 0..1000 {
        nested_sin = arena.fun(B, FunKind::Sin, &[nested_sin]);
    }
    let infix = format_infix(&arena, nested_sin);
    let latex = format_latex(&arena, nested_sin);
    assert!(infix.starts_with("sin(sin("));
    assert!(latex.starts_with("\\sin\\left(\\sin\\left("));

    let err = parse_infix(&arena, &infix).unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::DepthExceeded);
    let err = parse_latex(&arena, &latex).unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::DepthExceeded);

    let mut nested_ratio = x;
    let one = arena.int(B, 1);
    for _ in 0..1000 {
        nested_ratio = arena.pow(B, arena.add(B, &[one, nested_ratio]), arena.int(B, -1));
    }
    let infix = format_infix(&arena, nested_ratio);
    let latex = format_latex(&arena, nested_ratio);
    // Pretty order puts constants last, so the tower reads
    // `1/(1/(... + 1) + 1)`.
    assert!(infix.starts_with("1/(1/(1/("), "{infix}");
    assert!(
        latex.starts_with("\\frac{1}{\\frac{1}{\\frac{1}{"),
        "{latex}"
    );

    let err = parse_infix(&arena, &infix).unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::DepthExceeded);
    let err = parse_latex(&arena, &latex).unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::DepthExceeded);
}

#[test]
fn pathologically_flat_inputs_do_not_overflow() {
    let arena = Arena::new(4);
    let mut flat = String::new();
    for i in 0..20_000 {
        if i > 0 {
            flat.push('+');
        }
        flat.push('x');
    }
    let id = parse_ok(&arena, &flat);
    assert_eq!(format_infix(&arena, id), "20000*x");
}

// ---------------------------------------------------------------------------
// Error diagnostics
// ---------------------------------------------------------------------------

#[test]
fn infix_error_spans() {
    let arena = Arena::new(4);

    let err = parse_infix(&arena, "").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::EmptyInput);
    assert_eq!(err.span, 0..0);

    let err = parse_infix(&arena, "   ").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::EmptyInput);
    assert_eq!(err.span, 0..3);

    let err = parse_infix(&arena, "(x + 1").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::UnclosedDelimiter);
    assert_eq!(err.span, 0..1);

    let err = parse_infix(&arena, "sin(x, y)").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::WrongArity);
    assert_eq!(err.span, 0..3);

    let err = parse_infix(&arena, "x y").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::TrailingTokens);
    assert_eq!(err.span, 2..3);

    let err = parse_infix(&arena, "*x").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(err.span, 0..1);

    let err = parse_infix(&arena, "1/0").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::DivisionByZero);
    assert_eq!(err.span, 1..2);

    let err = parse_infix(&arena, "1 == 2 == 3").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::ChainedRelation);
    assert_eq!(err.span, 7..9);

    let err = parse_infix(&arena, "`unterminated").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::UnclosedDelimiter);
    assert_eq!(err.span, 0..13);
}

#[test]
fn latex_error_spans() {
    let arena = Arena::new(4);

    let err = parse_latex(&arena, r"\frac{1}{").unwrap_err();
    assert!(matches!(
        err.kind,
        ParseErrorKind::UnclosedDelimiter | ParseErrorKind::UnexpectedEof
    ));

    let err = parse_latex(&arena, r"\sin(x, y)").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::WrongArity);

    let err = parse_latex(&arena, r"\right)").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(err.span, 0..6);

    let err = parse_latex(&arena, r"\unknowncmd").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(err.span, 0..11);
}

// ---------------------------------------------------------------------------
// Zero-leak audit
// ---------------------------------------------------------------------------

#[test]
fn parse_and_format_leave_no_big_or_scratch_state() {
    let arena = Arena::new(4);
    let big_before = arena.base_big.len();

    let inline_inputs = ["2*x^3 - 1/2", "sin(x)^2 + cos(x)^2", "1/(x*y) + 3.25"];
    for _ in 0..1000 {
        for src in inline_inputs {
            let id = parse_ok(&arena, src);
            let _ = format_infix(&arena, id);
            let _ = format_latex(&arena, id);
        }
        let id = latex_ok(&arena, r"\frac{x^{2} - 1}{x + 1}");
        let _ = format_infix(&arena, id);
        let _ = format_latex(&arena, id);
    }
    assert_eq!(arena.base_big.len(), big_before, "base BigArena grew");
    assert_eq!(arena.scratch_node_count(), 0);

    // Formatting a BigArena-backed expression is also side-effect free.
    let digits = "9".repeat(200);
    let big = parse_ok(&arena, &digits);
    let big_after_parse = arena.base_big.len();
    assert!(big_after_parse > big_before);
    let mut buf = String::new();
    for _ in 0..1000 {
        buf.clear();
        format_infix_into(&arena, big, &FormatConfig::default(), &mut buf);
        assert_eq!(buf, digits);
        buf.clear();
        format_latex_into(&arena, big, &FormatConfig::default(), &mut buf);
        assert_eq!(buf, digits);
    }
    assert_eq!(
        arena.base_big.len(),
        big_after_parse,
        "format touched BigArena"
    );
    assert_eq!(arena.scratch_node_count(), 0);
}

#[test]
fn display_order_variants_are_both_lossless() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let id = arena.add(
        B,
        &[
            arena.pow(B, x, arena.int(B, 2)),
            arena.mul(B, &[arena.int(B, -3), x, y]),
            arena.int(B, 7),
        ],
    );
    for order in [DisplayOrder::Pretty, DisplayOrder::Canonical] {
        let cfg = FormatConfig {
            order,
            ..FormatConfig::default()
        };
        let text = zym_syntax::format_infix_with_config(&arena, id, &cfg);
        assert_eq!(parse_infix(&arena, &text).unwrap(), id, "{text}");
        let tex = zym_syntax::format_latex_with_config(&arena, id, &cfg);
        assert_eq!(parse_latex(&arena, &tex).unwrap(), id, "{tex}");
    }
}

#[test]
fn default_configs_document_their_toggles() {
    let cfg = ParseConfig::default();
    assert!(cfg.implicit_mul);
    assert!(cfg.e_as_constant);
    assert!(cfg.i_as_constant);
    assert_eq!(cfg.max_depth, 512);

    let latex = LatexConfig::default();
    assert!(latex.split_multichar_vars);
    assert!(latex.known_symbols.is_empty());

    let fmt = FormatConfig::default();
    assert_eq!(fmt.order, DisplayOrder::Pretty);
    assert!(!fmt.pretty_fractional_roots);
    assert!(fmt.e_as_constant);
    assert!(fmt.i_as_constant);
}

// ---------------------------------------------------------------------------
// Explicit extension coverage: every ExtKind, every escape, config toggles
// ---------------------------------------------------------------------------

#[test]
fn every_ext_kind_round_trips() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let one = arena.int(B, 1);
    let zero = arena.int(B, 0);
    let body = arena.add(B, &[x, one]);

    let mut nodes: Vec<ExprId> = Vec::new();
    // Const leaves (all 9).
    for id in [
        ConstId::Pi,
        ConstId::E,
        ConstId::I,
        ConstId::Infinity,
        ConstId::NegInfinity,
        ConstId::NaN,
        ConstId::EulerGamma,
        ConstId::Catalan,
        ConstId::GoldenRatio,
    ] {
        nodes.push(arena.const_in_region(B, id));
    }
    // Float leaves, including exotic bit patterns.
    for value in [
        0.5f64,
        -0.0,
        -2.25,
        1e300,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        nodes.push(arena.float(B, value));
    }
    // Relations (all 6).
    for op in [
        RelOp::Eq,
        RelOp::Ne,
        RelOp::Lt,
        RelOp::Le,
        RelOp::Gt,
        RelOp::Ge,
    ] {
        nodes.push(arena.intern_ext(
            B,
            ExtNode::new(ExtKind::Relation, op as u16, 0, 0),
            &[body, y],
        ));
    }
    // Logic (all 5).
    for (op, args) in [
        (LogicOp::And, vec![x, y]),
        (LogicOp::Or, vec![x, y, zero]),
        (LogicOp::Not, vec![x]),
        (LogicOp::Xor, vec![x, y]),
        (LogicOp::Implies, vec![x, y]),
    ] {
        nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Logic, op as u16, 0, 0), &args));
    }
    // Sets (all 7 variants plus interval flag combinations).
    for op in [
        SetOp::Empty,
        SetOp::Universal,
        SetOp::FiniteSet,
        SetOp::Union,
        SetOp::Intersection,
        SetOp::Complement,
    ] {
        let args: Vec<ExprId> = match op {
            SetOp::Empty | SetOp::Universal => vec![],
            SetOp::FiniteSet | SetOp::Union | SetOp::Intersection => vec![x, y],
            SetOp::Complement => vec![x],
            SetOp::Interval => unreachable!(),
        };
        nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Set, op as u16, 0, 0), &args));
    }
    for flags in 0u32..4 {
        nodes.push(arena.intern_ext(
            B,
            ExtNode::new(ExtKind::Set, SetOp::Interval as u16, flags, 0),
            &[zero, one],
        ));
    }
    // Circuit parallel (2- and 3-branch canonical forms).
    nodes.push(arena.parallel(B, &[x, y]));
    nodes.push(arena.parallel(B, &[x, y, body]));

    // Piecewise / Integral / Limit / Sum / Product / RootOf / Complex / Order.
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Piecewise, 0, 0, 0), &[body, x, y]));
    for args in [vec![body, x], vec![body, x, zero, one]] {
        nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Integral, 0, 0, 0), &args));
    }
    for dir in 0u16..3 {
        nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Limit, dir, 0, 0), &[body, x, zero]));
    }
    for kind in [ExtKind::Sum, ExtKind::Product] {
        nodes.push(arena.intern_ext(B, ExtNode::new(kind, 0, 0, 0), &[body, x, zero, y]));
    }
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::RootOf, 0, 0, 0), &[body, one]));
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Complex, 0, 0, 0), &[body, y]));
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Order, 0, 0, 0), &[body]));
    // Special functions (all 23) with one and two arguments.
    for id in SpecialId::from_u16(0)
        .into_iter()
        .chain((1u16..23).filter_map(SpecialId::from_u16))
    {
        nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Special, id as u16, 0, 0), &[body]));
    }
    nodes.push(arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Special, SpecialId::PolyGamma as u16, 0, 0),
        &[one, x],
    ));
    // Non-canonical extension records fall back to the generic `ext(...)`
    // escape and must still round-trip exactly.
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Integral, 7, 0, 0), &[body, x]));
    nodes.push(arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Set, SetOp::Interval as u16, 9, 0),
        &[zero, one],
    ));
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Const, 99, 0, 0), &[]));
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Order, 0, 3, 5), &[body]));
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Logic, 42, 0, 0), &[x, y]));
    nodes.push(arena.intern_ext(B, ExtNode::new(ExtKind::Piecewise, 1, 0, 0), &[x, y]));

    for &id in &nodes {
        for cfg in [FormatConfig::default(), FormatConfig::canonical()] {
            let infix = zym_syntax::format_infix_with_config(&arena, id, &cfg);
            assert_eq!(
                parse_infix(&arena, &infix).unwrap_or_else(|e| panic!("{e}: {infix}")),
                id,
                "infix `{infix}`"
            );
            let tex = zym_syntax::format_latex_with_config(&arena, id, &cfg);
            assert_eq!(
                parse_latex(&arena, &tex).unwrap_or_else(|e| panic!("{e}: {tex}")),
                id,
                "latex `{tex}`"
            );
        }
    }
}

#[test]
fn reserved_names_escapes_and_toggles() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");

    // Custom functions whose names collide with built-ins / constants /
    // structural constructors must be escaped and round-trip as custom.
    for name in ["sin", "pi", "pow", "limit", "O", "union", "ext", "float"] {
        let id = arena.intern_custom_fun(B, arena.symbol(name), &[x]);
        for cfg in [FormatConfig::default(), FormatConfig::canonical()] {
            let infix = zym_syntax::format_infix_with_config(&arena, id, &cfg);
            assert_eq!(parse_infix(&arena, &infix).unwrap(), id, "infix `{infix}`");
            let tex = zym_syntax::format_latex_with_config(&arena, id, &cfg);
            assert_eq!(parse_latex(&arena, &tex).unwrap(), id, "latex `{tex}`");
        }
    }

    // Symbols with reserved/colliding or exotic names.
    for name in [
        "pi",
        "e",
        "i",
        "E",
        "I",
        "sin",
        "empty_set",
        "2y",
        "a b",
        "x_y_z",
        "_x",
    ] {
        let id = sym(&arena, name);
        let infix = format_infix(&arena, id);
        assert_eq!(
            parse_infix(&arena, &infix).unwrap(),
            id,
            "infix `{name}` -> `{infix}`"
        );
        let tex = format_latex(&arena, id);
        assert_eq!(
            parse_latex(&arena, &tex).unwrap(),
            id,
            "latex `{name}` -> `{tex}`"
        );
    }

    // `e`/`i` toggles: constants by default, symbols when disabled.
    let e_letter = sym(&arena, "e");
    let e_const = arena.const_in_region(B, ConstId::E);
    assert_ne!(e_letter, e_const);
    let infix_default = format_infix(&arena, e_letter);
    assert_eq!(parse_infix(&arena, &infix_default).unwrap(), e_letter);
    assert_eq!(parse_infix(&arena, "e").unwrap(), e_const);
    let no_const = ParseConfig {
        e_as_constant: false,
        i_as_constant: false,
        ..ParseConfig::default()
    };
    assert_eq!(
        zym_syntax::parse_infix_with_config(&arena, "e", &no_const).unwrap(),
        e_letter
    );
    let fmt_no_const = FormatConfig {
        e_as_constant: false,
        i_as_constant: false,
        ..FormatConfig::default()
    };
    let text = zym_syntax::format_infix_with_config(&arena, e_const, &fmt_no_const);
    assert_eq!(
        zym_syntax::parse_infix_with_config(&arena, &text, &no_const).unwrap(),
        e_const
    );
    let tex = zym_syntax::format_latex_with_config(&arena, e_const, &fmt_no_const);
    let latex_no_const = LatexConfig {
        e_as_constant: false,
        i_as_constant: false,
        ..LatexConfig::default()
    };
    assert_eq!(
        zym_syntax::parse_latex_with_config(&arena, &tex, &latex_no_const).unwrap(),
        e_const
    );
}

#[test]
fn sqrt_and_half_power_are_distinct() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let sqrt = arena.fun(B, FunKind::Sqrt, &[x]);
    let half = arena.pow(B, x, arena.rat(B, 1, 2));
    assert_ne!(sqrt, half);
    assert_eq!(format_infix(&arena, sqrt), "sqrt(x)");
    assert_eq!(format_infix(&arena, half), "x^(1/2)");
    assert_eq!(format_latex(&arena, sqrt), r"\sqrt{x}");
    assert_eq!(format_latex(&arena, half), r"x^{\frac{1}{2}}");
    assert_eq!(
        parse_infix(&arena, &format_infix(&arena, sqrt)).unwrap(),
        sqrt
    );
    assert_eq!(
        parse_infix(&arena, &format_infix(&arena, half)).unwrap(),
        half
    );

    // `pretty_fractional_roots` is opt-in and lossy by design.
    let cfg = FormatConfig {
        pretty_fractional_roots: true,
        ..FormatConfig::default()
    };
    assert_eq!(
        zym_syntax::format_infix_with_config(&arena, half, &cfg),
        "sqrt(x)"
    );
    let exp_half = arena.pow(B, arena.const_in_region(B, ConstId::E), arena.rat(B, 1, 2));
    let exp_x = arena.fun(B, FunKind::Exp, &[x]);
    assert_ne!(exp_half, exp_x);
    assert_eq!(format_infix(&arena, exp_x), "exp(x)");
    assert_eq!(format_infix(&arena, exp_half), "e^(1/2)");
}

#[test]
fn escaped_extension_round_trips() {
    let arena = Arena::new(4);
    // `ext(kind, sub, aux_lo, aux_hi, ...)` keeps unrepresentable records.
    let ext = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Integral, 3, 1, 2),
        &[arena.int(B, 5), arena.int(B, 7)],
    );
    let text = format_infix(&arena, ext);
    assert!(text.starts_with("ext("), "{text}");
    assert_eq!(parse_infix(&arena, &text).unwrap(), ext);
    let tex = format_latex(&arena, ext);
    assert!(tex.contains("\\operatorname{ext}"), "{tex}");
    assert_eq!(parse_latex(&arena, &tex).unwrap(), ext);

    // Numeric Pow nodes that are *not* folded (a huge exponent is refused by
    // the constant-folding bit-size guard) are preserved through `pow(...)`.
    let power = arena.pow(B, arena.int(B, 2), arena.int(B, 1_000_000));
    let text = format_infix(&arena, power);
    assert_eq!(text, "pow(2, 1000000)");
    assert_eq!(parse_infix(&arena, &text).unwrap(), power);
    let tex = format_latex(&arena, power);
    assert_eq!(parse_latex(&arena, &tex).unwrap(), power);
    // Small numeric powers fold exactly at construction.
    assert_eq!(
        arena.pow(B, arena.int(B, 2), arena.int(B, 3)),
        arena.int(B, 8)
    );
    // A written `2^3` still folds exactly.
    assert_eq!(parse_infix(&arena, "2^3").unwrap(), arena.int(B, 8));
}

#[test]
fn unicode_and_whitespace_errors_have_exact_spans() {
    let arena = Arena::new(4);
    // Alphabetic Unicode identifiers are accepted, so the canonical bound
    // variable of a root object (`ξ`) round-trips through the printer.
    let xi = parse_infix(&arena, "ξ + 1").unwrap();
    assert_eq!(xi, arena.add(B, &[sym(&arena, "ξ"), arena.int(B, 1)]));
    let err = parse_infix(&arena, "x + §").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(err.span, 4..6);
    let err = parse_infix(&arena, "1..2").unwrap_err();
    assert_eq!(err.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(err.span, 1..2);
}

#[test]
fn latex_integral_and_greek_variants() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let one = arena.int(B, 1);
    let sin_x = arena.fun(B, FunKind::Sin, &[x]);

    // `dx`, `\,dx`, `\mathrm{d}x` and spaced forms all parse identically.
    let expected = arena.intern_ext(B, ExtNode::new(ExtKind::Integral, 0, 0, 0), &[sin_x, x]);
    for src in [
        r"\int \sin x \, dx",
        r"\int \sin x dx",
        r"\int \sin x \mathrm{d}x",
        r"\int \sin x \mathrm{d} x",
        r"\int \sin x \, d x",
    ] {
        assert_eq!(latex_ok(&arena, src), expected, "{src}");
    }

    let definite = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Integral, 0, 0, 0),
        &[sin_x, x, arena.int(B, 0), one],
    );
    assert_eq!(latex_ok(&arena, r"\int_0^1 \sin x \, dx"), definite);
    assert_eq!(latex_ok(&arena, r"\int^{1}_{0} \sin x \, dx"), definite);

    // Upper- and lower-case Greek commands are single symbols.
    assert_eq!(latex_ok(&arena, r"\Gamma + \Delta"), {
        let gamma = sym(&arena, "Gamma");
        let delta = sym(&arena, "Delta");
        arena.add(B, &[gamma, delta])
    });
    assert_eq!(
        latex_ok(&arena, r"\pi"),
        arena.const_in_region(B, ConstId::Pi)
    );
    assert_eq!(
        latex_ok(&arena, r"\infty"),
        arena.const_in_region(B, ConstId::Infinity)
    );

    // Function aliases.
    assert_eq!(latex_ok(&arena, r"\ln x"), arena.fun(B, FunKind::Log, &[x]));
    assert_eq!(
        latex_ok(&arena, r"\arcsin x"),
        arena.fun(B, FunKind::Asin, &[x])
    );
    assert_eq!(
        latex_ok(&arena, r"\arctan x"),
        arena.fun(B, FunKind::Atan, &[x])
    );
    assert_eq!(
        latex_ok(&arena, r"\exp(x)"),
        arena.fun(B, FunKind::Exp, &[x])
    );

    // `\cos \pi x` is `cos(pi*x)` and `\cos^{3}(2x)` is `cos(2x)^3`.
    assert_eq!(
        latex_ok(&arena, r"\cos \pi x"),
        arena.fun(
            B,
            FunKind::Cos,
            &[arena.mul(B, &[arena.const_in_region(B, ConstId::Pi), x])]
        )
    );
    let two_x = arena.mul(B, &[arena.int(B, 2), x]);
    assert_eq!(
        latex_ok(&arena, r"\cos^{3}(2x)"),
        arena.pow(B, arena.fun(B, FunKind::Cos, &[two_x]), arena.int(B, 3))
    );

    // Intervals and set forms.
    let interval = arena.intern_ext(
        B,
        ExtNode::new(
            ExtKind::Set,
            SetOp::Interval as u16,
            SetOp::INTERVAL_LEFT_OPEN,
            0,
        ),
        &[arena.int(B, 0), one],
    );
    assert_eq!(latex_ok(&arena, r"\left(0, 1\right]"), interval);
    let union = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Set, SetOp::Union as u16, 0, 0),
        &[x, sym(&arena, "y")],
    );
    assert_eq!(
        latex_ok(&arena, r"\operatorname{union}\left(x, y\right)"),
        union
    );
    assert_eq!(latex_ok(&arena, r"x \cup y"), union);
    let finite = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Set, SetOp::FiniteSet as u16, 0, 0),
        &[x, sym(&arena, "y")],
    );
    assert_eq!(latex_ok(&arena, r"\left\{x, y\right\}"), finite);
    assert_eq!(
        latex_ok(&arena, r"\emptyset"),
        arena.intern_ext(
            B,
            ExtNode::new(ExtKind::Set, SetOp::Empty as u16, 0, 0),
            &[]
        )
    );

    // Operatorname names with digits stay intact.
    let li2 = arena.intern_ext(
        B,
        ExtNode::new(ExtKind::Special, SpecialId::Li2 as u16, 0, 0),
        &[x],
    );
    assert_eq!(latex_ok(&arena, r"\operatorname{li2}\left(x\right)"), li2);
}

#[test]
fn raw_float_bits_round_trip() {
    let arena = Arena::new(4);
    for bits in [
        0.0f64.to_bits(),
        (-0.0f64).to_bits(),
        1.5f64.to_bits(),
        f64::INFINITY.to_bits(),
        f64::NEG_INFINITY.to_bits(),
        f64::NAN.to_bits(),
    ] {
        let id = arena.intern_ext(B, ExtNode::with_aux_u64(ExtKind::Float, 0, bits), &[]);
        for cfg in [FormatConfig::default(), FormatConfig::canonical()] {
            let infix = zym_syntax::format_infix_with_config(&arena, id, &cfg);
            assert_eq!(parse_infix(&arena, &infix).unwrap(), id, "{infix}");
            let tex = zym_syntax::format_latex_with_config(&arena, id, &cfg);
            assert_eq!(parse_latex(&arena, &tex).unwrap(), id, "{tex}");
        }
    }
}

#[test]
fn config_and_operator_aliases() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");

    // `**` is power, right-associative, exactly like `^`.
    assert_eq!(parse_ok(&arena, "x**y"), arena.pow(B, x, y));
    assert_eq!(
        parse_ok(&arena, "x**y**x"),
        arena.pow(B, x, arena.pow(B, y, x))
    );
    assert_eq!(parse_ok(&arena, "2**10"), arena.int(B, 1024));

    // Constant aliases.
    assert_eq!(
        parse_ok(&arena, "oo"),
        arena.const_in_region(B, ConstId::Infinity)
    );
    assert_eq!(
        parse_ok(&arena, "inf"),
        arena.const_in_region(B, ConstId::Infinity)
    );
    assert_eq!(
        parse_ok(&arena, "infinity"),
        arena.const_in_region(B, ConstId::Infinity)
    );
    assert_eq!(
        parse_ok(&arena, "eulergamma"),
        arena.const_in_region(B, ConstId::EulerGamma)
    );

    // Assignment-style single `=` is accepted as equality.
    assert_eq!(
        parse_ok(&arena, "x = y"),
        arena.intern_ext(
            B,
            ExtNode::new(ExtKind::Relation, RelOp::Eq as u16, 0, 0),
            &[x, y]
        )
    );

    // `\mathrm{e}`/`\mathrm{i}` follow the toggles.
    let e_const = arena.const_in_region(B, ConstId::E);
    let mut cfg = LatexConfig::default();
    cfg.e_as_constant = false;
    let no_const = zym_syntax::parse_latex_with_config(&arena, r"\mathrm{e}", &cfg).unwrap();
    assert_eq!(no_const, sym(&arena, "e"));
    let mut cfg_on = LatexConfig::default();
    cfg_on.e_as_constant = true;
    assert_eq!(
        zym_syntax::parse_latex_with_config(&arena, r"\mathrm{e}", &cfg_on).unwrap(),
        e_const
    );
}

#[test]
fn custom_function_arities_round_trip() {
    let arena = Arena::new(4);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let z = sym(&arena, "z");
    let f = arena.symbol("f");
    for args in [vec![], vec![x], vec![x, y], vec![x, y, z]] {
        let id = arena.intern_custom_fun(B, f, &args);
        assert!(arena.fun_custom_symbol(id).is_some());
        for cfg in [FormatConfig::default(), FormatConfig::canonical()] {
            let infix = zym_syntax::format_infix_with_config(&arena, id, &cfg);
            assert_eq!(parse_infix(&arena, &infix).unwrap(), id, "{infix}");
            let tex = zym_syntax::format_latex_with_config(&arena, id, &cfg);
            assert_eq!(parse_latex(&arena, &tex).unwrap(), id, "{tex}");
        }
    }
    // Unparenthesized LaTeX function application binds one term.
    assert_eq!(
        latex_ok(&arena, r"\operatorname{f} x"),
        arena.intern_custom_fun(B, f, &[x])
    );
    assert_eq!(
        latex_ok(&arena, r"\operatorname{f} 2x"),
        arena.intern_custom_fun(B, f, &[arena.mul(B, &[arena.int(B, 2), x])])
    );
}

/// P2-3: a zero base with a symbolic exponent must round-trip instead of being
/// folded to `0` (which would lose the exponent's possible non-positive values).
#[test]
fn zero_to_symbolic_power_round_trips() {
    let arena = Arena::new(16);
    let y = sym(&arena, "y");
    let eight = arena.int(B, 8);
    let half = arena.rat(B, 1, 2);
    let y_half = arena.mul(B, &[half, y]);
    let exp = arena.sub(B, eight, y_half);
    let pow = arena.pow(B, ExprId::ZERO, exp);
    assert!(arena.is_canonical(pow), "0^(symbolic) must be canonical");
    assert_eq!(arena.op(pow), zym_core::Op::Pow);
    let text = format_infix(&arena, pow);
    let reparsed = parse_ok(&arena, &text);
    assert_eq!(
        reparsed, pow,
        "0^x round-trip changed the expression: {text}"
    );

    // 0^negative folds to the same canonical NaN that `to_infix`/`parse` round
    // trip through.
    let nan = arena.pow(B, ExprId::ZERO, arena.int(B, -1));
    assert_eq!(arena.const_id(nan), Some(ConstId::NaN));
    assert!(arena.is_canonical(nan));
    let nan_text = format_infix(&arena, nan);
    assert_eq!(
        parse_ok(&arena, &nan_text),
        nan,
        "nan round-trip: {nan_text}"
    );
}
