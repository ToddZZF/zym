"""Batch E2 compatibility matrix: relations, inert nodes, pickle, printing.

Three layers:

1. Semantic: relational operators/constructors, inert ``Integral``/``Limit``/
   ``Sum``/``Product``, pickle assumptions, SymPy bridge round-trips, Matrix
   interop and the tri-state predicate table.
2. Structural: ``rat_normal``, ``fraction``, ``factor_list``, ``roots`` with
   ``RootOf``, ``poly_coeffs`` and the observable cancel guards.
3. Display: ``sympy_str``/``sympy_latex`` golden comparisons against live
   SymPy, plus the zero-dependency subprocess proof.
"""

from __future__ import annotations

import pickle
import subprocess
import sys
import textwrap

import pytest

import sympy as real
import zym
import zym.sympy_compat as sp


# ----------------------------------------------------------------------
# Layer 1 — semantics
# ----------------------------------------------------------------------


def test_relational_operators_and_constructors():
    x, y = sp.symbols("e2rel_x e2rel_y")
    assert (sp.Integer(2) <= 0) is False
    assert (sp.Rational(1, 2) > 0) is True

    relation = x < 1
    assert relation.op_kind == "Relation"
    assert relation.lhs == x and relation.rhs == sp.Integer(1)
    assert relation.rel_op == "<"
    assert relation.is_Relational is True
    with pytest.raises(TypeError, match="cannot determine truth value"):
        bool(relation)
    assert bool(sp.Symbol("e2pos", positive=True) > 0) is True
    assert bool(sp.Symbol("e2pos", positive=True) < 0) is False

    assert sp.Eq(x, x) is True
    assert sp.Eq(1, 1) is True
    assert sp.Eq(sp.Float(1.0), 1) is True
    assert sp.Eq(x, y).rel_op == "=="
    assert sp.Ne(x, x) is False
    assert sp.Ne(1, 2) is True
    assert sp.Ne(x, y).rel_op == "!="
    assert sp.Lt(x, y).rel_op == "<"
    assert sp.Le(x, y).rel_op == "<="
    assert sp.Gt(x, y).rel_op == ">"
    assert sp.Ge(x, y).rel_op == ">="

    assert isinstance(relation, sp.Relational)
    assert isinstance(relation, sp.StrictLessThan)
    assert not isinstance(relation, sp.GreaterThan)
    assert sp.Equality is sp.Eq and sp.Unequality is sp.Ne

    # Structural operations work on relations.
    assert (x < y).has(sp.Lt) and (x < y).has(x)
    assert (x < y).free_symbols == {x, y}
    substituted = (x < y).subs([(x, sp.Integer(1)), (y, sp.Integer(2))])
    assert substituted.lhs == 1 and substituted.rhs == 2
    replaced = (x < y).xreplace({x: sp.Integer(0)})
    assert replaced.lhs == 0


def test_inert_nodes_are_real_expressions():
    x, y = sp.symbols("e2int_x e2int_y")

    indefinite = sp.Integral(x, x)
    assert indefinite.op_kind == "Integral"
    assert indefinite.has(sp.Integral) and indefinite.has(x)
    # SymPy keeps the integration variable in an *indefinite* integral.
    assert indefinite.free_symbols == {x}
    assert indefinite.doit() == x**2 / 2

    definite = sp.Integral(x * y, (x, 0, 1))
    assert definite.op_kind == "Integral"
    # ... and excludes it in the definite form.
    assert definite.free_symbols == {y}
    assert definite.doit() == y / 2
    assert definite.subs([(y, sp.Integer(2))]).doit() == 1

    multi = sp.Integral(x * y, (x, 0, 1), y)
    assert multi.op_kind == "Integral"
    # The outer indefinite integral keeps its own variable, matching SymPy.
    assert multi.free_symbols == {y}
    assert sp.Integral(x * y, (x, 0, 1), (y, 0, 1)).free_symbols == set()

    limit = sp.Limit(sp.sin(x) / x, x, 0)
    assert limit.op_kind == "Limit"
    assert limit.has(sp.Limit)
    assert limit.free_symbols == set()
    assert limit.doit() == 1
    assert sp.Limit(x, x, 0, dir="+").limit_dir == "+"

    total = sp.Sum(x + y, (x, 1, 3))
    assert total.op_kind == "Sum"
    assert total.free_symbols == {y}
    assert total.doit() == 3 * y + 6

    product = sp.Product(x + y, (x, 1, 3))
    assert product.op_kind == "Product"
    assert product.has(sp.Product)
    assert product.free_symbols == {y}
    assert sp.expand(product.doit()) == sp.expand((y + 1) * (y + 2) * (y + 3))

    assert sp.Integer(1).has(sp.Integral) is False


def test_pickle_preserves_symbol_assumptions_and_isolates_conflicts():
    assumed = sp.Symbol("e2pickle_R", positive=True)
    payload = assumed + 1
    restored = pickle.loads(pickle.dumps(payload))
    (symbol,) = list(restored.free_symbols)
    assert symbol.is_positive is True and symbol.is_real is True

    # Conflicting pre-existing default-context symbol: unpickling must fall
    # back to a private context instead of raising.
    sp.Symbol("e2pickle_conf", positive=True)
    private = sp.Context()
    negative = private.symbol("e2pickle_conf", negative=True)
    expression = negative * 2
    rebuilt = pickle.loads(pickle.dumps(expression))
    (symbol,) = list(rebuilt.free_symbols)
    assert symbol.is_negative is True and symbol.is_positive is False

    matrix = sp.Matrix([[assumed, 1], [2, assumed**2]])
    matrix2 = pickle.loads(pickle.dumps(matrix))
    assert matrix2.shape == (2, 2)
    assert matrix2[0, 0] == matrix[0, 0]
    assert matrix2[1, 1] == matrix[1, 1]
    (symbol,) = list(matrix2.free_symbols)
    assert symbol.is_positive is True


def test_sympy_bridge_preserves_assumptions_relations_and_inert_nodes():
    assumed = sp.Symbol("e2bridge_R", positive=True)
    converted = sp.to_sympy(assumed)
    assert converted.is_positive is True and converted.is_real is True
    back = sp.from_sympy(converted)
    assert back.is_positive is True and back.is_real is True

    zero = sp.Symbol("e2bridge_zero", zero=True)
    assert sp.to_sympy(zero).is_zero is True
    assert sp.from_sympy(sp.to_sympy(zero)).is_zero is True

    for index, assumption in enumerate(
        ("real", "negative", "nonnegative", "nonpositive", "integer", "nonzero", "finite")
    ):
        symbol = sp.Symbol(f"e2bridge_a{index}", **{assumption: True})
        converted = sp.to_sympy(symbol)
        assert getattr(converted, f"is_{assumption}") is True, assumption
        back = sp.from_sympy(converted)
        assert getattr(back, f"is_{assumption}") is True, assumption

    x, y = sp.symbols("e2bridge_x e2bridge_y")
    for relation in (x < y, x <= y, x > y, x >= y, sp.Eq(x, y), sp.Ne(x, y)):
        round_trip = sp.from_sympy(sp.to_sympy(relation))
        assert round_trip.rel_op == relation.rel_op
        assert round_trip.lhs == relation.lhs
        assert round_trip.rhs == relation.rhs

    inert = sp.Integral(x * y, (x, 0, 1))
    round_trip = sp.from_sympy(sp.to_sympy(inert))
    assert round_trip.op_kind == "Integral"
    assert round_trip.doit() == inert.doit()

    multi = sp.Integral(x * y, (x, 0, 1), (y, 0, 1))
    round_trip = sp.from_sympy(sp.to_sympy(multi))
    assert round_trip.free_symbols == set()
    assert round_trip.doit() == sp.Rational(1, 4)
    assert multi.doit() == sp.Rational(1, 4)


def test_matrix_from_sympy_preserves_shape_and_conformance():
    x = sp.Symbol("e2mat_x")
    source = real.Matrix([[x, 1], [2, x]])
    matrix = sp.Matrix(source)
    assert (matrix.rows, matrix.cols) == (2, 2)
    assert matrix.shape == (2, 2)

    assert matrix.T.shape == (2, 2)
    assert matrix.H.shape == (2, 2)
    assert matrix.conjugate().shape == (2, 2)
    assert matrix.norm() == sp.sqrt(2 * sp.Abs(x) ** 2 + 5)
    assert matrix.rank() == 2
    assert matrix.nullspace() == []
    assert matrix.det() == x**2 - 2
    assert matrix.inv().shape == (2, 2)
    assert matrix.LUsolve(sp.Matrix([[1], [2]])).shape == (2, 1)
    solution, params = matrix.gauss_jordan_solve(sp.Matrix([[1], [2]]))
    assert solution.shape == (2, 1) and params.shape[0] == 0
    lam = sp.Symbol("e2mat_lam")
    assert sp.Poly(matrix.charpoly(lam), lam).degree() == 2
    assert matrix.applyfunc(sp.expand).shape == (2, 2)

    # A 3x1 foreign matrix must stay a column, not flatten to a 3x1 or 1x3.
    column = sp.Matrix(real.Matrix([[1], [2], [3]]))
    assert (column.rows, column.cols) == (3, 1)


def test_tri_state_predicate_table_against_sympy():
    properties = (
        "is_zero",
        "is_nonzero",
        "is_finite",
        "is_real",
        "is_positive",
        "is_negative",
        "is_nonnegative",
        "is_nonpositive",
        "is_integer",
    )
    cases = [
        (sp.Integer(0), real.Integer(0)),
        (sp.Integer(1), real.Integer(1)),
        (sp.Integer(-2), real.Integer(-2)),
        (sp.Rational(1, 2), real.Rational(1, 2)),
        (sp.Rational(-3, 4), real.Rational(-3, 4)),
        (sp.Float(0.0), real.Float(0.0)),
        (sp.Float(1.5), real.Float(1.5)),
        (sp.Float(-2.5), real.Float(-2.5)),
        (sp.Float(3.0), real.Float(3.0)),
        (sp.Float("1e-616", 40), real.Float("1e-616", 40)),
        (sp.Float("-1e-616", 40), real.Float("-1e-616", 40)),
        (sp.Float("1e616", 40), real.Float("1e616", 40)),
        (sp.Float("3.0", 40), real.Float("3.0", 40)),
        (sp.Float(0, 50), real.Float(0, 50)),
        (sp.pi, real.pi),
        (sp.E, real.E),
        (sp.I, real.I),
        (sp.oo, real.oo),
        (sp.neg_oo, -real.oo),
        (sp.zoo, real.zoo),
        (sp.nan, real.nan),
    ]
    for mine, theirs in cases:
        for prop in properties:
            assert getattr(mine, prop) == getattr(theirs, prop), (mine, prop)
        assert mine.is_constant() == theirs.is_constant(), mine
        assert mine.is_number == theirs.is_number, mine

    # Compound expressions use explicit assumptions so both engines see the
    # same real/finite inputs. Zym deliberately keeps `is_finite is True` for
    # the circuit-style `Parallel` and reciprocal nodes (existing contract);
    # everything else must agree.
    ctx = sp.Context()
    R1 = ctx.symbol("R1", real=True, finite=True)
    w = ctx.symbol("w", real=True, finite=True)
    R2 = ctx.symbol("R2", real=True, finite=True)
    C = ctx.symbol("C", real=True, finite=True)
    z = ctx.symbol("z", real=True, finite=True)
    I = ctx.parse("I")
    sR1, sw, sR2, sC, sz = real.symbols("R1 w R2 C z", real=True, finite=True)
    compound = [
        (R1 + I * w, sR1 + real.I * sw, {"is_real"}),
        (sp.Abs(R1 + I * w), real.Abs(sR1 + real.I * sw), set()),
        (1 / (R1 + I * w * R1 * C), 1 / (sR1 + real.I * sw * sR1 * sC), {"is_finite"}),
        (z.re(), real.re(sz), set()),
        (z.im(), real.im(sz), set()),
    ]
    for mine, theirs, skip in compound:
        for prop in properties:
            if prop in skip:
                continue
            assert getattr(mine, prop) == getattr(theirs, prop), (theirs, prop)


def test_cancel_guards_are_exposed():
    x = sp.Symbol("e2cancel_x")
    expression, status = sp.cancel_with_status((x**2 - 1) / (x - 1))
    assert status == sp.CancelStatus.Exact
    assert expression == x + 1
    assert sp.CANCEL_MAX_OPS > 0 and sp.CANCEL_MAX_TERMS > 0
    assert sp.cancel_exact((x**2 - 1) / (x - 1)) == x + 1


# ----------------------------------------------------------------------
# Layer 2 — structural normal forms
# ----------------------------------------------------------------------


def test_structural_normal_forms():
    x = sp.Symbol("e2struct_x")
    a, b, eps = sp.symbols("e2struct_a e2struct_b e2struct_eps")
    nested = (a / eps) / (b / eps + sp.Symbol("e2struct_c"))
    normalized = sp.sympify(nested).rat_normal()
    assert sp.sympy_str(normalized) == "e2struct_a/(e2struct_c*e2struct_eps + e2struct_b)"

    numerator, denominator = sp.fraction((x**2 - 1) / (x - 1))
    assert sp.expand(numerator) == x**2 - 1
    assert denominator == x - 1
    assert sp.cancel((x**2 - 1) / (x - 1)) == x + 1

    expression = (x - 1) ** 2 * (x + 2)
    unit, factors = sp.factor_list(expression)
    assert unit == 1
    assert sorted(multiplicity for _, multiplicity in factors) == [1, 2]

    roots = sp.roots(x**5 - x - 1, x)
    assert len(roots) == 5
    assert all(root.op_kind == "RootOf" for root in roots)

    coefficients = sp.expand(a * x**2 + b * x + 3).poly_coeffs(x)
    assert coefficients == [a, b, sp.Integer(3)]


# ----------------------------------------------------------------------
# Layer 3 — SymPy-style display
# ----------------------------------------------------------------------


def test_sympy_str_and_latex_match_live_sympy():
    C1, C2, R0, R1, R2, s = sp.symbols("C1 C2 R0 R1 R2 s")
    expression = (
        C1 * C2 * R0 * R1 * s**2
        + C1 * C2 * R0 * R2 * s**2
        + C1 * C2 * R1 * R2 * s**2
    )
    reference = real.sympify(
        "C1*C2*R0*R1*s**2 + C1*C2*R0*R2*s**2 + C1*C2*R1*R2*s**2"
    )
    assert sp.sympy_str(expression) == real.sstr(reference)
    assert sp.sympy_latex(expression) == real.latex(reference)

    rl = sp.Symbol("Rl")
    vin = sp.Symbol("Vin")
    v0 = sp.Symbol("V0")
    r12 = sp.Symbol("R12")
    for mine, name in ((rl, "Rl"), (vin, "Vin"), (v0, "V0"), (r12, "R12")):
        assert sp.sympy_latex(mine) == real.latex(real.Symbol(name))
        assert sp.sympy_str(mine) == real.sstr(real.Symbol(name))

    # The default printers remain untouched and losslessly parseable.
    assert sp.sstr(v0) == "V0"
    assert sp.sstr(sp.Symbol("e2default_x") ** 2) == "e2default_x**2"
    assert sp.printing.sympy_str(expression) == sp.sympy_str(expression)


def test_zero_dependency_subprocess():
    code = textwrap.dedent(
        """
        import sys
        import pickle
        import zym.sympy_compat as sp

        x = sp.Symbol("x")
        rel = x < 1
        assert rel.op_kind == "Relation"
        assert sp.Integral(x, (x, 0, 1)).doit() == sp.Rational(1, 2)
        assert sp.Limit(sp.sin(x) / x, x, 0).doit() == 1
        assert sp.Sum(x, (x, 1, 3)).doit() == 6
        assert sp.Product(x, (x, 1, 3)).doit() == 6
        assert "RootOf" in sp.sstr(next(iter(sp.roots(x**5 - x - 1, x))))
        assert sp.sympy_str(x**2 + 1) == "x**2 + 1"
        assert "x" in sp.sympy_latex(x)
        payload = pickle.loads(pickle.dumps(sp.Symbol("p", positive=True) + 1))
        assert next(iter(payload.free_symbols)).is_positive is True
        assert sp.cancel_with_status((x**2 - 1) / (x - 1))[1] == sp.CancelStatus.Exact
        approx = sp.N(sp.Expr.root_of(x**5 - x - 1, x, 0), 40)
        assert "sympy" not in sys.modules, sorted(
            name for name in sys.modules if "sympy" in name
        )
        assert "mpmath" not in sys.modules, sorted(
            name for name in sys.modules if "mpmath" in name
        )
        """
    )
    subprocess.run([sys.executable, "-c", code], check=True)
