"""Symbolic surface: operators, parsing, formatting, simplification, calculus,
Gröbner bases, matrices, contexts, assumptions and zero-leak accounting."""

from fractions import Fraction

import pytest

import zym


def test_operators_and_coercion():
    x, y = zym.symbols("x y")
    assert str(x + y) == "x + y"
    assert str(2 * x) == "2*x"
    assert str(x * y) == "x*y"
    assert str(x**2) == "x^2"
    assert str(-x) == "-x"
    assert str(+x) == "x"
    assert x - y == zym.parse("x - y")
    assert x / y == zym.parse("x/y")
    # reflected forms
    assert 3 - x == zym.parse("3 - x")
    assert 2 / x == zym.parse("2/x")
    assert 2**x == zym.parse("2^x")
    # Fraction and float
    assert x + Fraction(1, 3) == zym.parse("x + 1/3")
    assert "0.5" in str(x + 0.5)
    assert zym.Float(0.25) == zym.Float(0.25)
    # arbitrary-precision ints
    big = 10**40 + 7
    assert zym.parse(str(big)) == zym.Integer(big)
    assert zym.Integer(big) + 1 == zym.Integer(big + 1)


def test_equality_and_hash():
    x, y = zym.symbols("x y")
    assert x + y == zym.parse("y + x")
    assert x + y != x - y
    assert hash(x + y) == hash(zym.parse("y + x"))
    assert (x == 1) is False
    assert zym.parse("2") == 2
    # Hash-consing means structural, not algebraic, equality.
    assert ((x - 1) * (x + 1)).expand() == x**2 - 1
    assert (x**2 - 1).factor() == (x - 1) * (x + 1)
    assert len({x, zym.parse("x"), x + y}) == 2
    # Distinct contexts never compare silently.
    other = zym.Context().symbols("x")
    with pytest.raises(ValueError):
        _ = x == other


def test_parse_and_latex_round_trip():
    x, y = zym.symbols("x y")
    e = zym.parse("x^2 + 2*x*y + y^2")
    assert e == ((x + y) ** 2).expand()
    assert zym.parse(e.to_infix()) == e
    assert zym.parse_latex(e.to_latex()) == e
    assert e._repr_latex_() == f"${e.to_latex()}$"
    assert zym.parse("2x") == 2 * x
    with pytest.raises(ValueError):
        zym.parse("2x", implicit_mul=False)
    with pytest.raises(ValueError):
        zym.parse("(x + 1")
    assert e.to_infix(canonical=True) == e.to_infix(canonical=True)


def test_simplifiers():
    x, y, a, b = zym.symbols("x y a b")
    assert (x + x).simplify() == 2 * x
    assert (x**2 - 1).factor() == (x - 1) * (x + 1)
    assert ((x**2 - 1) / (x - 1)).cancel() == x + 1
    assert ((x + 1) ** 2).expand() == x**2 + 2 * x + 1
    assert (1 / x + 1 / y).together() == zym.parse("(x + y)/(x*y)")
    assert (x * x).simplify_fast() == x**2
    assert zym.parse("sin(x)^2 + cos(x)^2").trigsimp() == 1
    assert zym.parse("log(x) + log(y)").logcombine(force=True) == zym.parse("log(x*y)")
    assert zym.parse("log(x*y)").expand_log(force=True) == zym.parse("log(x) + log(y)")
    assert zym.parse("x^a*x^b").powsimp() == zym.parse("x^(a + b)")
    assert zym.parse("(x^2)^(1/2)").powdenest(force=True) == x
    assert zym.parse("sqrt(3 + 2*sqrt(2))").sqrtdenest() == 1 + zym.parse("sqrt(2)")
    assert "sqrt(2)" in str(zym.parse("1/(1 + sqrt(2))").radsimp())
    assert zym.parse("x + 0.5").nsimplify() == zym.parse("x + 1/2")
    assert (1 / (x * (x + 1))).apart(x) == zym.parse("1/x - 1/(x + 1)")
    assert (x * y + x * y**2 + y).collect(y) == zym.parse("x*y^2 + (x + 1)*y")
    assert (x**2 - 4).solve(x).__len__() == 2


def test_substitution():
    x, y = zym.symbols("x y")
    e = x + y
    assert e.subs({x: 1}) == 1 + y
    assert e.subs({"x": 2, "y": 3}) == 5
    assert e.subs({x: y}) == 2 * y


def test_calculus():
    x, n = zym.symbols("x n")
    assert (x**3).diff(x) == 3 * x**2
    assert (x**3).diff(x, 2) == 6 * x
    assert (x**3).integrate(x) == zym.parse("x^4/4")
    assert zym.parse("x^2").integrate(x, 0, 1) == zym.parse("1/3")
    assert zym.parse("sin(x)").limit(x, 0) == 0
    assert zym.parse("sin(x)/x").limit(x, 0) == 1
    s = zym.parse("1/(1 - x)").series(x, 0, 4)
    assert s is not None and "O(x^4)" in str(s)
    assert zym.parse("n").summation(n, 1, 10) == 55
    assert set(zym.parse("x^2 - 4").solve(x)) == {zym.parse("2"), zym.parse("-2")}
    with pytest.raises(ValueError):
        zym.parse("x").integrate(x, 0)


def test_groebner_and_solve_system():
    x, y = zym.symbols("x y")
    f = x**2 + y**2 - 1
    g = x - y
    basis = zym.groebner([f, g], [x, y])
    assert len(basis) >= 2
    assert all(len(str(b)) > 0 for b in basis)
    sols = zym.solve_system([f, g], [x, y])
    assert len(sols) == 2
    for sol in sols:
        assert len(sol) == 2
    basis_fp = zym.groebner([f, g], [x, y], mod_p=65537)
    assert len(basis_fp) == len(basis)
    lex = zym.groebner([f, g], [x, y], order="lex")
    assert len(lex) >= 1
    with pytest.raises(ValueError):
        zym.groebner([f], [x], order="bogus")


def test_matrices():
    x, y = zym.symbols("x y")
    m = zym.Matrix([[x, 1], [1, x]])
    assert m.shape == (2, 2)
    assert m.det() == x**2 - 1
    assert zym.Matrix([[1, 0], [0, 1]]).det() == 1
    assert zym.Matrix([[1, 2], [3, 4]]).charpoly(y) == zym.parse("y^2 - 5*y - 2")
    sol = m.solve([1, 0])
    assert len(sol) == 2
    inv = m.inv()
    assert inv.shape == (2, 2)
    assert m.to_latex().startswith("\\left[\\begin{matrix}")
    rref, pivots = zym.Matrix([[1, 2], [2, 4]]).rref()
    assert pivots == [0]
    assert rref[1, 0] == 0
    with pytest.raises(ValueError):
        zym.Matrix([[1, 2], [2, 4]]).inv()  # singular
    with pytest.raises(ValueError):
        zym.Matrix([[1, 2], [3]])

    im = zym.IntMatrix([[2, 4], [6, 8]])
    assert im.det() == -8
    h, u = im.hnf()
    assert h.shape == (2, 2) and u.shape == (2, 2)
    s, uu, vv = im.snf()
    assert s.tolist() == [[2, 0], [0, 4]]
    basis, transform = zym.IntMatrix([[1, 0], [0, 1]]).lll()
    assert basis.tolist() == [[1, 0], [0, 1]]
    assert transform.tolist() == [[1, 0], [0, 1]]
    assert zym.IntMatrix([[1, 2], [3, 4]]).tolist() == [[1, 2], [3, 4]]
    assert zym.IntMatrix([[1, 2]]).det() is None
    with pytest.raises(TypeError):
        zym.IntMatrix([[1.5]])


def test_contexts_are_isolated():
    with zym.Context() as ctx:
        x, y = ctx.symbols("x y")
        assert ctx.parse("x + y") == x + y
        e = ctx.parse("x^2 - 1")
        assert e.factor() == (x - 1) * (x + 1)
        # A foreign expression cannot be combined.
        gx = zym.symbols("x")
        with pytest.raises(ValueError):
            _ = x + gx
        # ... but it can be imported.
        imported = ctx.import_expr(gx)
        assert (imported + y) is not None
        assert ctx.stats()["base_nodes"] > 0
    # The default context still works afterwards.
    assert zym.parse("1 + 1") == 2


def test_assumptions():
    with zym.Context() as ctx:
        with ctx.assuming(positive=True, real=True):
            p = ctx.symbol("p")
        assert ctx.parse("sqrt(p^2)").refine() == p
        # Contradictory or unknown assumptions are rejected eagerly.
        with pytest.raises(ValueError):
            ctx.assuming(positive=True, negative=True)
        with pytest.raises(ValueError):
            ctx.assuming(bogus=True)


def test_symbols_argument_forms():
    one = zym.symbols("q")
    assert isinstance(one, zym.Expr)
    many = zym.symbols("a b, c")
    assert isinstance(many, tuple) and len(many) == 3
    with pytest.raises(ValueError):
        zym.symbols("")


def test_public_api_surface():
    """Every documented entry point is exported by the extension module."""
    expected = [
        "Expr",
        "Context",
        "Assuming",
        "CompiledProgram",
        "SweepSession",
        "Matrix",
        "IntMatrix",
        "symbols",
        "parse",
        "parse_latex",
        "default_context",
        "parallel",
        "Float",
        "Rational",
        "Integer",
        "simplify_batch",
        "groebner",
        "solve_system",
        "compile",
        "pi",
        "E",
        "I",
        "oo",
        "__version__",
    ]
    missing = [name for name in expected if not hasattr(zym, name)]
    assert not missing, missing
    methods = [
        "simplify",
        "simplify_fast",
        "expand",
        "cancel",
        "factor",
        "apart",
        "together",
        "collect",
        "trigsimp",
        "fu",
        "powsimp",
        "powdenest",
        "logcombine",
        "expand_log",
        "radsimp",
        "sqrtdenest",
        "nsimplify",
        "fold_parallel",
        "expand_parallel",
        "subs",
        "refine",
        "diff",
        "series",
        "limit",
        "integrate",
        "summation",
        "solve",
        "to_infix",
        "to_latex",
        "_repr_latex_",
        "parallel",
        "free_symbols",
    ]
    for name in methods:
        assert hasattr(zym.Expr, name), name
    for name in [
        "eval_into",
        "eval_complex_into",
        "eval_complex_soa_into",
        "eval",
        "eval_complex",
        "bind_real",
        "bind_complex",
        "bind_complex_soa",
        "emit_wgsl",
    ]:
        assert hasattr(zym.CompiledProgram, name), name
    for name in ["run_params", "close", "num_points", "closed"]:
        assert getattr(zym.SweepSession, name, None) is not None, name


def test_zero_leak_accounting():
    ctx = zym.Context()
    x, s = ctx.symbols("x s")
    H = ctx.parse("x/(1 + s*x)")
    before = ctx.stats()
    for _ in range(1000):
        e = ctx.parse("x^2 + 2*x + 1")
        e.simplify()
        H.fold_parallel()
        ctx.parse("x^2").integrate(x)
        e.to_latex()
    after = ctx.stats()
    assert after["base_big"] - before["base_big"] == 0
    assert after["scratch_nodes"] == 0
