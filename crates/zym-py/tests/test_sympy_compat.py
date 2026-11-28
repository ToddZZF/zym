"""`zym.sympy_compat`: drop-in SymPy scripts, introspection, eigenvals, lambdify.

The same workload is executed through `zym.sympy_compat` and real `sympy`
wherever possible, and the results are compared exactly or numerically.
"""

import math
import os
import random
import subprocess
import sys
import time

import pytest

import zym
import zym.sympy_compat as sp


def _lazy_import_probe() -> None:
    code = (
        "import sys\n"
        "import zym, zym.sympy_compat as sp\n"
        "assert 'sympy' not in sys.modules, sorted(\n"
        "    name for name in sys.modules if 'sympy' in name\n"
        ")\n"
    )
    env = os.environ.copy()
    env["PYTHONPATH"] = os.pathsep.join(sys.path)
    subprocess.run([sys.executable, "-c", code], check=True, env=env)


def test_import_is_lazy():
    _lazy_import_probe()


# ----------------------------------------------------------------------
# The same script through both libraries
# ----------------------------------------------------------------------


def test_identical_calculus_script():
    import sympy as real

    def script(module):
        x, y = module.symbols("cmp_x cmp_y")
        f = module.expand((x + y) ** 3)
        d = module.diff(module.sin(x) * module.exp(x), x)
        i = module.integrate(x**2, x)
        roots = module.solve(x**2 - 4, x)
        return f, d, i, roots

    zf, zd, zi, zroots = script(sp)
    sf, sd, si, sroots = script(real)

    assert zym.verify_with_sympy(zf, sf).equivalent
    assert zym.verify_with_sympy(zd, sd).equivalent
    assert zym.verify_with_sympy(zi, si).equivalent
    def _complex_key(value):
        value = complex(value)
        return (value.real, value.imag)

    assert sorted((complex(r) for r in zroots), key=_complex_key) == sorted(
        (complex(r) for r in sroots), key=_complex_key
    )


def test_identical_equation_matrix_script():
    import sympy as real

    def script(module):
        x = module.symbols("eq_x")
        solutions = module.solve(module.Eq(x**2, 4), x)
        a, b, c, d = module.symbols("eq_a eq_b eq_c eq_d")
        M = module.Matrix([[a, b], [c, d]])
        return solutions, M.det(), M.inv()[0, 0]

    zsols, zdet, zinv = script(sp)
    ssols, sdet, sinv = script(real)

    def _complex_key(value):
        value = complex(value)
        return (value.real, value.imag)

    assert sorted((complex(r) for r in zsols), key=_complex_key) == sorted(
        (complex(r) for r in ssols), key=_complex_key
    )
    assert zym.verify_with_sympy(zdet, sdet).equivalent
    assert zym.verify_with_sympy(zinv, sinv).equivalent


# ----------------------------------------------------------------------
# Symbols, assumptions, singletons
# ----------------------------------------------------------------------


def test_solve_system_groebner_and_inert_doit():
    x, y, k = sp.symbols("sys_x sys_y sys_k")
    solutions = sp.solve([x + y - 3, x - y - 1], [x, y])
    assert len(solutions) == 1
    assert solutions[0][x] == 2 and solutions[0][y] == 1
    # Both SymPy calling conventions for the generators.
    assert len(sp.groebner([x**2 + y**2 - 1, x - y], x, y)) >= 2
    assert len(sp.groebner([x**2 + y**2 - 1, x - y], [x, y])) >= 2

    assert sp.Integral(x**2, (x, 0, 1)).doit() == sp.Rational(1, 3)
    assert sp.Sum(k, (k, 1, 10)).doit() == 55
    assert sp.Derivative(sp.sin(x), x).doit() == sp.cos(x)
    assert sp.Limit(sp.sin(x) / x, x, 0).doit() == 1
    assert sp.summation(k, (k, 1, 10)) == 55
    assert sp.diff(x**2 * y, x, y) == 2 * x


def test_symbols_range_syntax_and_seq():
    r = sp.symbols("R1:5")
    assert isinstance(r, tuple) and [str(s) for s in r] == [
        "R1",
        "R2",
        "R3",
        "R4",
    ]
    letters = sp.symbols("a:d")
    assert [str(s) for s in letters] == ["a", "b", "c"]
    numbered = sp.symbols("x0:3")
    assert [str(s) for s in numbered] == ["x0", "x1", "x2"]
    stepped = sp.symbols("y1:7:2")
    assert [str(s) for s in stepped] == ["y1", "y3", "y5"]
    assert isinstance(sp.symbols("single_name"), zym.Expr)
    assert isinstance(sp.symbols("single_name", seq=True), tuple)
    assert isinstance(sp.symbols("single_name,"), tuple)


def test_symbol_assumptions_refine():
    p = sp.Symbol("compat_positive_symbol", positive=True)
    assert zym.parse("sqrt(compat_positive_symbol^2)").refine() == p
    with pytest.raises(ValueError):
        sp.Symbol("compat_positive_symbol", negative=True)


def test_singletons_and_constructors():
    assert sp.S.Half == sp.Rational(1, 2)
    assert sp.S.Pi is sp.pi
    assert sp.S.Exp1 is sp.E
    assert sp.S.ImaginaryUnit is sp.I
    assert sp.S.NegativeInfinity is sp.neg_oo
    assert sp.S(3) == sp.Integer(3)
    assert sp.sympify("x + 1") == sp.symbols("x") + 1
    assert sp.sympify(0.5) == sp.Float(0.5)
    assert sp.Parallel(sp.symbols("par_a"), sp.symbols("par_b")).is_Parallel


def test_eq_function_and_subclass_guard():
    x, y = sp.symbols("fn_x fn_y")
    equation = sp.Eq(x, y + 1)
    assert equation.is_Equality and equation.op_kind == "Relation"
    f = sp.Function("f")
    applied = f(x, y)
    assert applied.is_Function and applied.args == (x, y)
    assert applied.name == "f"
    assert applied.func(x, y) == applied

    class Custom(sp.Function):
        pass

    with pytest.raises(NotImplementedError):
        Custom("g")


# ----------------------------------------------------------------------
# Read-only AST introspection
# ----------------------------------------------------------------------


def test_op_kind_args_and_func():
    x, y = zym.symbols("ast_x ast_y")
    total = sp.Add(x, y, sp.Integer(1))
    product = sp.Mul(x, y)
    power = sp.Pow(x, 2)
    assert total.op_kind == "Add"
    assert product.op_kind == "Mul"
    assert power.op_kind == "Pow"
    assert x.op_kind == "Sym"
    assert sp.Integer(3).op_kind == "Int"
    assert sp.Rational(3, 4).op_kind == "Rat"
    assert sp.Float(0.5).op_kind == "Float"
    assert sp.pi.op_kind == "Const"
    assert sp.sin(x).op_kind == "Fun"
    assert sp.Eq(x, 1).op_kind == "Relation"
    assert zym.parallel(x, y).op_kind == "Parallel"

    assert set(total.args) == {x, y, sp.Integer(1)}
    assert sp.sin(x).args == (x,)
    assert x.args == ()
    assert sp.Integer(3).args == ()

    assert total.func is sp.Add
    assert product.func is sp.Mul
    assert power.func is sp.Pow
    assert sp.sin(x).func is sp.sin
    assert zym.parallel(x, y).func is sp.Parallel
    assert sp.Eq(x, 1).func is sp.Eq
    for node in (total, product, power, sp.sin(x), sp.Eq(x, 1), sp.Function("f")(x)):
        assert node.func(*node.args) == node


def test_predicates_and_leaf_getters():
    x = zym.symbols("pred_x")
    assert (x + 1).is_Add
    assert not (x + 1).is_Mul
    assert (x * 2).is_Mul
    assert (x**2).is_Pow
    assert x.is_Symbol
    assert sp.Integer(2).is_Integer and sp.Integer(2).is_Number
    assert sp.Rational(1, 2).is_Rational
    assert sp.Float(0.5).is_Float
    assert sp.sin(x).is_Function
    assert zym.parallel(x, 1).is_Parallel
    assert sp.Eq(x, 1).is_Equality
    assert x.is_Atom and sp.pi.is_Constant
    assert (x + 1).is_number is False and sp.Integer(2).is_number is True

    big = 10**50 + 7
    assert sp.Integer(big).as_int_str() == str(big)
    assert sp.Rational(-6, 4).as_rat_strs() == ("-3", "2")
    assert sp.Float(0.25).as_float() == 0.25
    assert x.sym_name() == "pred_x"
    assert sp.sin(x).fun_name() == "sin"
    assert sp.pi.const_name() == "pi"
    assert sp.Rational(-6, 4).p == -3 and sp.Rational(-6, 4).q == 2


def test_as_numer_denom():
    x, y = zym.symbols("nd_x nd_y")
    assert (x / y).as_numer_denom() == (x, y)
    assert sp.Rational(3, 2).as_numer_denom() == (
        sp.Integer(3),
        sp.Integer(2),
    )
    numerator, denominator = (1 / (x * (x + 1))).as_numer_denom()
    assert numerator == 1
    assert denominator == x * (x + 1)
    assert (x + 1).as_numer_denom() == (x + 1, sp.Integer(1))


def test_evalf_and_polymorphic_subs():
    x, y = zym.symbols("evalf_x evalf_y")
    assert sp.sqrt(2).evalf() == pytest.approx(math.sqrt(2), rel=1e-15)
    assert sp.pi.evalf() == pytest.approx(math.pi, rel=1e-15)
    assert sp.E.evalf() == pytest.approx(math.e, rel=1e-15)
    assert sp.I.evalf() == 1j
    assert (x**2 + y).evalf({x: 2, y: 3}) == 7
    assert x.evalf() == x  # free symbol stays symbolic

    assert (x + y).subs({x: 1, y: 2}) == 3
    assert (x + y).subs(x, 1) == y + 1
    assert (x + y).subs([(x, 1), (y, 2)]) == 3
    assert (x + y).subs([x, y], [3, 4]) == 7
    assert float(sp.sqrt(2)) == pytest.approx(math.sqrt(2))
    assert complex(sp.I) == 1j
    assert int(sp.Integer(7)) == 7
    assert abs(x).is_Function


# ----------------------------------------------------------------------
# Matrices
# ----------------------------------------------------------------------


def test_matrix_ergonomics():
    x = zym.symbols("m_x")
    a = sp.Matrix([[1, 2], [3, 4]])
    b = sp.Matrix([[1, 0], [0, 1]])
    assert a[0, 1] == 2 and a[-1, -1] == 4
    assert a.T.tolist() == [[1, 3], [2, 4]]
    assert (a + b).tolist() == [[2, 2], [3, 5]]
    assert (a - b).tolist() == [[0, 2], [3, 3]]
    assert (a * b).tolist() == [[1, 2], [3, 4]]
    assert (a @ b).tolist() == [[1, 2], [3, 4]]
    assert (a * 2).tolist() == [[2, 4], [6, 8]]
    assert (2 * a).tolist() == [[2, 4], [6, 8]]
    assert (-a).tolist() == [[-1, -2], [-3, -4]]
    assert a == sp.Matrix([[1, 2], [3, 4]])
    assert a != b

    symbolic = sp.Matrix([[x * x, 0], [0, x]])
    assert symbolic.simplify()[0, 0] == x**2
    substituted = symbolic.subs({x: 2}).simplify()
    assert substituted.tolist() == [[4, 0], [0, 2]]
    assert symbolic.applyfunc(lambda entry: entry + 1).tolist() == [
        [x * x + 1, 1],
        [1, x + 1],
    ]

    assert sp.Matrix([x, 2]).shape == (2, 1)
    assert sp.Matrix(2, 3, [1, 2, 3, 4, 5, 6]).tolist() == [
        [1, 2, 3],
        [4, 5, 6],
    ]
    assert sp.Matrix([]).shape == (0, 0)
    assert sp.eye(2).tolist() == [[1, 0], [0, 1]]
    assert sp.zeros(2, 3).shape == (2, 3)
    assert sp.ones(2).tolist() == [[1, 1], [1, 1]]
    assert sp.diag(1, 2, 3).tolist() == [[1, 0, 0], [0, 2, 0], [0, 0, 3]]


def test_eigenvals_matches_sympy():
    import sympy as real

    # Symbolic 2x2: compare numerically at random points.
    a, b, c, d = sp.symbols("eig_a eig_b eig_c eig_d")
    ours_matrix = sp.Matrix([[a, b], [c, d]])
    real_matrix = real.Matrix(
        [[real.Symbol("eig_a"), real.Symbol("eig_b")],
         [real.Symbol("eig_c"), real.Symbol("eig_d")]]
    )
    ours = list(ours_matrix.eigenvals())
    theirs = list(real_matrix.eigenvals())
    assert len(ours) == len(theirs) == 2
    rng = random.Random(3)
    for _ in range(6):
        values = {
            name: real.Rational(rng.choice([-3, -1, 1, 2, 3]), rng.choice([1, 2]))
            for name in ("eig_a", "eig_b", "eig_c", "eig_d")
        }
        zym_point = {
            a: zym.Rational(values["eig_a"].p, values["eig_a"].q),
            b: zym.Rational(values["eig_b"].p, values["eig_b"].q),
            c: zym.Rational(values["eig_c"].p, values["eig_c"].q),
            d: zym.Rational(values["eig_d"].p, values["eig_d"].q),
        }
        real_point = {
            real.Symbol(name): value for name, value in values.items()
        }
        got = sorted(
            (complex(root.evalf(zym_point)) for root in ours),
            key=lambda z: (z.real, z.imag),
        )
        want = sorted(
            (complex(root.subs(real_point).evalf()) for root in theirs),
            key=lambda z: (z.real, z.imag),
        )
        assert all(abs(g - w) < 1e-9 for g, w in zip(got, want))

    # Integer 3x3 cases, compared exactly against SymPy's multiplicity dict.
    cases = [
        ([[2, 1, 0], [0, 2, 1], [0, 0, 3]], "triangular"),
        ([[2, 1, 0], [1, 2, 0], [0, 0, 3]], "symmetric"),
        ([[2, 1, 0], [0, 2, 1], [0, 0, 2]], "defective"),
    ]
    for rows, label in cases:
        got = zym.Matrix(rows).eigenvals()
        want = real.Matrix(rows).eigenvals()
        assert {int(k): v for k, v in got.items()} == {
            int(k): int(v) for k, v in want.items()
        }, label

    # 1x1 and 0x0.
    assert zym.Matrix([[5]]).eigenvals() == {sp.Integer(5): 1}
    assert zym.Matrix([]).eigenvals() == {}

    # Irreducible degree-5 companion matrix (x^5 - x + 1) -> clear error.
    companion = zym.Matrix(
        [[0, 1, 0, 0, 0], [0, 0, 1, 0, 0], [0, 0, 0, 1, 0], [0, 0, 0, 0, 1], [-1, 1, 0, 0, 0]]
    )
    with pytest.raises(NotImplementedError, match="degree >= 5"):
        companion.eigenvals()


def test_eigenvals_zero_big_leak():
    context = zym.Context()
    a, b, c, d = context.symbols("leak_a leak_b leak_c leak_d")
    matrix = zym.Matrix([[a, b], [c, d]])
    before = context.stats()
    for _ in range(50):
        matrix.eigenvals()
    after = context.stats()
    assert after["base_big"] - before["base_big"] == 0
    assert after["scratch_nodes"] == 0


# ----------------------------------------------------------------------
# lambdify
# ----------------------------------------------------------------------


def test_lambdify_bode_100k_and_sweep_regression():
    import numpy as np
    import sympy as real

    s, R1, R2, C, gm = sp.symbols("bode_s bode_R1 bode_R2 bode_C bode_gm")
    H = gm * R1 * R2 / (R1 + R2 + s * C * R1 * R2)
    derivatives = [H, sp.diff(H, R1), sp.diff(H, C)]
    zym_func = sp.lambdify((s, R1, R2, C, gm), derivatives)

    n = 100_000
    omega = 2 * np.pi * np.logspace(0, 6, n)
    s_array = np.zeros(n, dtype=np.complex128)
    s_array.imag = omega
    params = (1e-3, 1e3, 1e-9, 2e-3)
    got = zym_func(s_array, *params)

    rs, r_r1, r_r2, r_c, r_gm = real.symbols("rs rR1 rR2 rC rgm")
    H_real = r_gm * r_r1 * r_r2 / (
        r_r1 + r_r2 + rs * r_c * r_r1 * r_r2
    )
    reference_func = real.lambdify(
        (rs, r_r1, r_r2, r_c, r_gm),
        [H_real, real.diff(H_real, r_r1), real.diff(H_real, r_c)],
        "numpy",
    )
    reference = reference_func(s_array, *params)
    for value, want in zip(got, reference):
        rel = np.max(np.abs(value - want) / np.maximum(np.abs(want), 1e-300))
        assert rel < 1e-13, rel

    # Zero-copy SweepSession must keep its Phase 6C.2 speed.
    program = zym.compile(derivatives, vars=[s], params=[R1, R2, C, gm])
    out = np.zeros((3, n), dtype=np.complex128)
    with program.bind_complex([s_array], out) as session:
        session.run_params(list(params))
        timings = []
        for _ in range(7):
            start = time.perf_counter()
            session.run_params(list(params))
            timings.append(time.perf_counter() - start)
    best_ms = min(timings) * 1e3
    print(f"\nSweepSession.run_params 100k: {best_ms:.3f} ms")
    assert best_ms < 2.0, best_ms
    for row in range(3):
        rel = np.max(
            np.abs(out[row] - reference[row])
            / np.maximum(np.abs(reference[row]), 1e-300)
        )
        assert rel < 1e-13, rel


def test_lambdify_scalar_array_and_out():
    import numpy as np

    x, y = sp.symbols("lam_x lam_y")
    f = sp.lambdify((x, y), x * y + 1)

    # All-scalar call.
    assert f(2.0, 3.0) == pytest.approx(7.0)
    # Real array with scalar parameter.
    values = np.array([1.0, 2.0, 3.0])
    assert np.allclose(f(values, 2.0), [3.0, 5.0, 7.0])
    # Complex array.
    complex_values = np.array([1j, 2j], dtype=np.complex128)
    assert np.allclose(f(complex_values, 1.0), [1 + 1j, 1 + 2j])
    # Complex scalar.
    assert f(1j, 2.0) == pytest.approx(1 + 2j)

    # out= writes in place.
    target = np.zeros(3)
    returned = f(values, 2.0, out=target)
    assert returned is target
    assert np.allclose(target, [3.0, 5.0, 7.0])

    # Multi-output and Matrix outputs.
    multi = sp.lambdify([x], [x**2, x + 1])(np.array([2.0, 3.0]))
    assert np.allclose(multi[0], [4.0, 9.0])
    assert np.allclose(multi[1], [3.0, 4.0])
    matrix = sp.lambdify([x], sp.Matrix([[x, 1], [0, x]]))(2.0)
    assert matrix == [[2.0, 1.0], [0.0, 2.0]]

    with pytest.raises(NotImplementedError):
        sp.lambdify([x], x, modules={"sin": math.sin})


def test_custom_function_rewrites_preserve_arguments():
    x, y = sp.symbols("cfr_x cfr_y")
    f = sp.Function("cfr_f")
    g = sp.Function("cfr_g")
    h = sp.Function("cfr_h")
    one = sp.Integer(1)

    identity = sp.sin(x) ** 2 + sp.cos(x) ** 2

    assert sp.simplify(f(identity)) == f(one)
    assert sp.simplify(g(identity, y)) == g(one, y)
    assert sp.simplify(h()) == h()
    assert g(x, y).subs(x, 2) == g(sp.Integer(2), y)

    nested = f(g(identity, x), y)
    assert sp.simplify(nested) == f(g(one, x), y)


def test_custom_function_bridge_round_trip_arity():
    x, y = sp.symbols("cfb_x cfb_y")
    f = sp.Function("cfb_f")
    g = sp.Function("cfb_g")
    h = sp.Function("cfb_h")

    for expr in (h(), f(x), g(x, y)):
        converted = zym.to_sympy(expr)
        restored = zym.from_sympy(converted)
        assert restored == expr
        assert len(restored.args) == len(expr.args)
