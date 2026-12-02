"""Step 3 regressions discovered by migrating symbolic-circuit-tool.

Every test here failed (or was impossible) before the Step 3 compatibility
fixes: canonical fractions, arbitrary-precision numerator/denominator splits,
exact ordering comparisons, foreign-SymPy coercion, DAG-linear conversion,
pickle support, matrix RHS solving, and SymPy-style plain text.
"""

from __future__ import annotations

import pickle
import time

import pytest

import zym
import zym.sympy_compat as sp
from zym.sympy_bridge import to_sympy


def _real_sympy():
    sympy = pytest.importorskip("sympy")
    return sympy


def test_sympify_and_subs_accept_foreign_sympy_objects():
    real = _real_sympy()
    s = real.Symbol("s")
    raw = real.Mul(s + 1, real.Pow(s + 1, -1, evaluate=False), evaluate=False)
    assert sp.sympify(raw) == 1

    native_x = sp.Symbol("x")
    assert sp.sympify(real.Symbol("x")) == native_x
    # Two-argument `subs` must treat a foreign SymPy symbol as a scalar target.
    assert (native_x + 1).subs(real.Symbol("x"), real.Integer(2)) == 3
    assert (native_x + sp.Symbol("y")).subs(
        {native_x: 1, sp.Symbol("y"): 2}
    ) == 3


def test_cancel_keeps_canonical_fraction_and_handles_big_rationals():
    s, r, d = sp.symbols("s R d")
    cancelled = ((s + r) / (s + 2 * r)).cancel()
    numerator, denominator = sp.fraction(cancelled)
    assert numerator == s + r
    assert denominator == s + 2 * r

    # A 10**27 denominator must survive the numerator/denominator split; the
    # old i64 parse silently turned it into 1 and dropped the denominator.
    residual = (
        sp.Integer(7 * 10**18) * (d + 1)
        - sp.Integer(7 * 10**18) * d
        - sp.Integer(7 * 10**18)
    ) / sp.Integer(10**27)
    assert residual.cancel() == 0
    # A constant denominator is distributed (`x/D + 1/D`) exactly as SymPy
    # does; the fraction must stay mathematically identical, not be dropped.
    x = sp.Symbol("x")
    assert sp.cancel(((x + 1) / sp.Integer(10**27)).cancel() - (x + 1) / sp.Integer(10**27)) == 0


def test_cancel_large_fraction_guards_never_panic_and_stay_value_preserving():
    real = _real_sympy()
    x, y, z = sp.symbols("x y z")

    def build(count):
        return ((x + 1) * sum(y**i for i in range(count))) / (
            (x**2 - 1) * sum(z**i for i in range(count))
        )

    # Below the 400-term guard the exact GCD must still cancel `x + 1`.
    mid = build(90)
    mid_numerator, mid_denominator = sp.fraction(mid)
    mid_terms = len(sp.expand(mid_numerator).args) + len(sp.expand(mid_denominator).args)
    assert mid_terms < 400
    mid_out = mid.cancel()
    assert mid_out != mid
    assert real.simplify(real.sympify(mid_out) - real.sympify(mid)) == 0

    # Above 400 expanded terms (and unrelated to the panic that used to occur
    # while widening exponent fields) cancel returns the input untouched.
    large = build(210)
    large_numerator, large_denominator = sp.fraction(large)
    large_terms = len(sp.expand(large_numerator).args) + len(sp.expand(large_denominator).args)
    assert large_terms > 400
    large_out = large.cancel()
    assert large_out == large
    assert real.simplify(real.sympify(large_out) - real.sympify(large)) == 0

    # The 4096-operation early exit is also value-preserving.
    many = sp.Add(*[sp.Symbol(f"a{index}") for index in range(5000)])
    assert many.count_ops() > 4096
    assert many.cancel() == many


def test_numeric_ordering_is_exact_and_builds_symbolic_relations():
    assert (sp.Integer(2) <= 0) is False
    assert (sp.Rational(1, 2) > 0) is True
    # 10**-440 is non-zero even though its binary64 projection underflows.
    tiny = sp.N(sp.Rational(1, 10**400), 40)
    assert float(tiny) == 0.0
    assert (tiny <= 0) is False
    assert (tiny > 0) is True
    relation = sp.Symbol("x") <= 0
    assert relation.op_kind == "Relation"
    assert relation.rel_op == "<="
    with pytest.raises(TypeError):
        bool(relation)


def test_to_sympy_is_linear_in_shared_dag_nodes():
    real = _real_sympy()
    x = sp.Symbol("x")
    expression = x
    for _ in range(24):
        expression = expression + expression
    started = time.perf_counter()
    converted = to_sympy(expression)
    assert time.perf_counter() - started < 5.0
    assert converted == real.Integer(2**24) * real.Symbol("x")


def test_sympy_protocol_and_pickle_roundtrip():
    real = _real_sympy()
    s = sp.Symbol("s")
    expression = (s + 1) / (s + 2)
    assert real.sympify(expression) == (real.Symbol("s") + 1) / (
        real.Symbol("s") + 2
    )
    assert pickle.loads(pickle.dumps(expression)) == expression

    matrix = sp.Matrix([[s, 1], [0, 2]])
    rebuilt = pickle.loads(pickle.dumps(matrix))
    assert rebuilt.tolist() == matrix.tolist()
    assert real.sympify(matrix) == real.Matrix(
        [[real.Symbol("s"), 1], [0, 2]]
    )


def test_matrix_sympy_api_free_symbols_equality_and_det_method():
    real = _real_sympy()
    a = sp.Symbol("a")
    matrix = sp.Matrix([[a, 0], [0, 4]])
    assert matrix.free_symbols == {a}
    assert isinstance(matrix, sp.MatrixBase)
    assert matrix == real.Matrix([[real.Symbol("a"), 0], [0, 4]])
    assert sp.Matrix([[1, 2], [3, 4]]).det(method="domain-ge") == -2


def test_lu_and_gauss_jordan_solve_multi_column_rhs():
    real = _real_sympy()
    a = sp.Matrix([[2, 1], [1, 3]])
    b = sp.Matrix([[1, 2], [3, 4]])
    solved = a.LUsolve(b)
    expected = real.Matrix([[2, 1], [1, 3]]).LUsolve(
        real.Matrix([[1, 2], [3, 4]])
    )
    assert solved.tolist() == [
        [sp.sympify(entry) for entry in row] for row in expected.tolist()
    ]

    singular = sp.Matrix([[1, 2], [2, 4]])
    rhs = sp.Matrix([[1, 2], [2, 4]])
    values, params, free = singular.gauss_jordan_solve(rhs, freevar=True)
    assert free == [1]
    assert values.shape == (2, 2)
    assert params.shape == (1, 2)
    assert (singular * values - rhs).applyfunc(sp.expand).is_zero_matrix


def test_has_accepts_foreign_sympy_constants_and_inert_limit_kind():
    real = _real_sympy()
    assert sp.Integer(0).has(real.nan) is False
    assert sp.nan.has(real.nan) is True
    x = sp.Symbol("x")
    limit = sp.limit(sp.sin(1 / x), x, 0)
    assert limit.has(sp.Limit) is True
    assert sp.Integer(1).has(sp.Limit) is False


def test_subs_after_full_substitution_is_not_left_untouched():
    x, y = sp.symbols("x y")
    assert (x + y).subs({x: 1, y: 2}) == 3
    # The old Pow rebuild refusal kept the original symbols instead of NaN.
    assert (1 / (x + y)).subs({x: 0, y: 0}) == sp.nan


def test_count_ops_visual_poly_eval_and_foreign_generators():
    real = _real_sympy()
    x = sp.Symbol("x")
    assert sp.count_ops(x + 1, visual=False) == sp.count_ops(x + 1)
    assert sp.Poly(x**2 - 1, real.Symbol("x")).degree() == 2
    assert sp.Poly(x**2 - 1, x).eval(2) == 3


def test_sstr_and_symbolic_text_match_sympy_conventions():
    real = _real_sympy()
    x = sp.Symbol("x")
    assert sp.sstr(x**2) == "x**2"
    assert sp.sstr(sp.Symbol("nan")) == "nan"
    assert str(sp.I) == "I"
    assert real.sstr(sp.N(sp.Rational(1, 3), 30)).startswith("0.3333333")

    a, s, b = sp.symbols("a s b")
    grouped = sp.sstr(1 / ((a + s) * (b + s)))
    assert grouped == "1/((a + s)*(b + s))"


def test_evalf_positional_precision_and_bigfloat_zero_detection():
    assert float(sp.Integer(1).evalf(25)) == 1.0
    third = sp.N(sp.Rational(1, 3), 40)
    assert abs(float(third) - 1 / 3) < 1e-15

    tiny = sp.N(sp.Rational(1, 10**400), 40)
    assert tiny.is_zero is False
    assert sp.Integer(0).is_zero is True
    assert sp.Float(0.0).is_zero is True


def test_transcendental_nonfinite_re_im_matches_sympy():
    assert sp.re(sp.nan) == sp.nan
    assert sp.im(sp.nan) == sp.nan
    assert sp.re(sp.zoo) == sp.nan
    assert sp.conjugate(sp.nan) == sp.nan
