"""Step 1 regression + SymPy-compatibility surface for ``zym.sympy_compat`` v2.

Covers the four engine fixes (infinity arithmetic, constant folding, symbolic
quadratics, strict singular rejection), the mutable/sliceable matrix used by
MNA stamping and sampled-data blocks, exact `Rational`/`Float` parsing, the
`Poly`/`factor_list`/`roots` surface, tri-state predicates and the new
`matrices` submodules — cross-checked against real SymPy where possible.
"""

import math
import os
import subprocess
import sys
from decimal import Decimal
from fractions import Fraction

import pytest

import zym
import zym.sympy_compat as sp
from zym.sympy_compat import Poly, PolynomialError
from zym.sympy_compat.matrices.exceptions import NonInvertibleMatrixError


# ----------------------------------------------------------------------
# 1. Engine fixes
# ----------------------------------------------------------------------


def test_infinity_arithmetic_is_extended_real():
    assert sp.oo - sp.oo == sp.nan
    assert sp.oo + sp.oo == sp.oo
    assert sp.neg_oo - sp.oo == sp.neg_oo
    assert sp.oo + 1 == sp.oo
    x = sp.Symbol("inf_x")
    assert sp.oo - x == sp.oo
    assert sp.Integer(0) * sp.oo == sp.nan
    assert sp.oo / sp.oo == sp.nan
    assert sp.oo * -1 == sp.neg_oo
    assert (-sp.oo) * -1 == sp.oo
    assert sp.oo ** -1 == 0
    assert sp.oo ** 2 == sp.oo


def test_constant_folding_on_construction_and_subs():
    x = sp.Symbol("fold_x")
    assert (x**2).subs(x, 3) == 9
    assert (1 / x).subs(x, 2) == sp.Rational(1, 2)
    assert sp.Pow(3, 2) == 9
    assert sp.Pow(2, -1) == sp.Rational(1, 2)
    assert sp.Pow(sp.Rational(2, 3), -2) == sp.Rational(9, 4)
    assert sp.Pow(-2, 3) == -8
    assert sp.Abs(-3) == 3
    assert sp.Abs(sp.Rational(-2, 5)) == sp.Rational(2, 5)
    assert sp.Abs(0) == 0
    assert sp.Abs(3 + 4 * sp.I) == 5
    assert sp.sqrt(-1) == sp.I
    assert sp.sqrt(-4) == 2 * sp.I
    assert sp.sqrt(4) == 2
    assert sp.sqrt(sp.Rational(1, 4)) == sp.Rational(1, 2)
    # Huge exponents are refused instead of materialised.
    huge = sp.Pow(2, 1_000_000)
    assert huge.op_kind == "Pow"


def test_symbolic_quadratic_matches_sympy():
    import sympy as real

    x, a, b = sp.symbols("quad_x quad_a quad_b")
    roots = sp.solve(x**2 + a * x + b, x)
    assert len(roots) == 2

    rx, ra, rb = real.symbols("quad_x quad_a quad_b")
    expected = real.solve(rx**2 + ra * rx + rb, rx)
    assert len(expected) == 2

    for av, bv in [(2, -3), (-5, 4), (0, -9), (3, 1)]:
        ours = sorted(
            (complex(root.subs({a: av, b: bv})) for root in roots),
            key=lambda value: (value.real, value.imag),
        )
        theirs = sorted(
            (complex(root.subs({ra: av, rb: bv}).evalf()) for root in expected),
            key=lambda value: (value.real, value.imag),
        )
        for got, want in zip(ours, theirs):
            assert got == pytest.approx(want, rel=1e-12, abs=1e-12)

    # The leading coefficient stays symbolic too.
    general = sp.solve(a * x**2 + b * x + 1, x)
    assert len(general) == 2
    for root in general:
        residual = a * root**2 + b * root + 1
        for av, bv in [(2, 1), (-3, 2), (5, -4)]:
            value = complex(residual.subs({a: av, b: bv}))
            assert value == pytest.approx(0j, abs=1e-12)


def test_strict_singular_rejection_and_gauss_jordan():
    singular = sp.Matrix([[1, 1], [2, 2]])
    with pytest.raises(NonInvertibleMatrixError):
        singular.solve(sp.Matrix([1, 2]))
    with pytest.raises(NonInvertibleMatrixError):
        singular.LUsolve(sp.Matrix([1, 2]))
    # A list RHS keeps the backwards-compatible calling convention.
    full = sp.Matrix([[2, 1], [1, 3]])
    assert full.solve([1, 2]) == (
        sp.Rational(1, 5),
        sp.Rational(3, 5),
    )

    solution, params = singular.gauss_jordan_solve(sp.Matrix([1, 2]))
    assert solution.shape == (2, 1) and params.shape == (1, 1)
    tau = params[0, 0]
    assert solution[0, 0] == 1 - tau and solution[1, 0] == tau
    product = singular * solution
    assert product[0, 0] == 1
    assert product[1, 0].expand() == 2

    solution, params, free = singular.gauss_jordan_solve(
        sp.Matrix([1, 2]), freevar=True
    )
    assert free == [1]

    with pytest.raises(ValueError, match="System has no solution"):
        singular.gauss_jordan_solve(sp.Matrix([1, 1]))

    # Full-rank systems have no free parameters.
    _, params = full.gauss_jordan_solve(sp.Matrix([1, 2]))
    assert params.shape == (0, 1)


# ----------------------------------------------------------------------
# 2. Import surface / exact constructors
# ----------------------------------------------------------------------


def test_matrices_submodule_and_exceptions():
    from zym.sympy_compat import matrices
    from zym.sympy_compat.matrices import diag as m_diag
    from zym.sympy_compat.matrices import eye as m_eye
    from zym.sympy_compat.matrices import ones as m_ones
    from zym.sympy_compat.matrices import zeros as m_zeros

    assert sp.Matrix is matrices.Matrix is zym.Matrix
    assert matrices.MatrixBase is zym.Matrix
    assert matrices.MutableDenseMatrix is zym.Matrix
    assert issubclass(NonInvertibleMatrixError, ValueError)
    assert matrices.exceptions.NonInvertibleMatrixError is NonInvertibleMatrixError
    assert issubclass(sp.PolynomialError, ValueError)
    assert issubclass(sp.PoleError, ValueError)

    # The constructors are shared objects, importable from either path.
    assert m_eye is sp.eye and m_zeros is sp.zeros
    assert m_ones is sp.ones and m_diag is sp.diag
    assert m_eye(2).tolist() == [[1, 0], [0, 1]]
    assert m_zeros(2, 3).tolist() == [[0, 0, 0], [0, 0, 0]]
    assert m_ones(2, 1).tolist() == [[1], [1]]
    assert m_diag(1, 2, 3).tolist() == [[1, 0, 0], [0, 2, 0], [0, 0, 3]]


def test_sstr_uses_sympy_power_syntax():
    x = sp.Symbol("x")
    # Native formatting keeps ``^``; the compat helper switches to SymPy ``**``.
    assert str(x**2) == "x^2"
    assert sp.sstr(x**2) == "x**2"
    assert sp.sstr((x + 1) ** 2) == "(x + 1)**2"
    assert sp.sstr(sp.Integer(3)) == "3"


def test_rational_parses_decimal_strings_exactly():
    tiny = sp.Rational("1.380649e-23")
    assert tiny.p == 1380649
    assert tiny.q == 10**29
    assert sp.Rational("0.1") == sp.Rational(1, 10)
    assert sp.Rational("3/4") == sp.Rational(3, 4)
    assert sp.Rational(Fraction(6, 8)) == sp.Rational(3, 4)
    assert sp.Rational(Decimal("0.25")) == sp.Rational(1, 4)
    assert sp.Rational(7) == 7
    assert sp.Rational(2, 4) == sp.Rational(1, 2)


def test_float_strings_and_precision_metadata():
    value = sp.Float("1e-12")
    assert value.op_kind == "Float"
    assert value.as_float() == pytest.approx(1e-12)
    precise = sp.Float(1, 50)
    assert precise._dps == 50
    assert precise._prec >= 160
    assert sp.Float("3.14", 40)._dps == 40
    assert sp.Float(0.5) == sp.Float("0.5")


def test_log_base_zoo_and_singletons():
    assert sp.log(sp.Integer(100), 10).evalf() == pytest.approx(2.0)
    assert sp.S.ComplexInfinity is sp.zoo
    assert sp.zoo == sp.zoo
    assert zym.parse("zoo") == sp.zoo
    assert "tilde" in sp.zoo.to_latex()
    zoo_cases = [
        (sp.zoo + 1, sp.zoo),
        (sp.zoo * 2, sp.zoo),
        (sp.zoo * sp.zoo, sp.zoo),
        (sp.Integer(0) * sp.zoo, sp.nan),
        (sp.zoo + sp.oo, sp.nan),
        (1 / sp.zoo, 0),
        (sp.zoo**-1, 0),
        (sp.zoo**2, sp.zoo),
    ]
    for got, want in zoo_cases:
        assert got == want


# ----------------------------------------------------------------------
# 3. Expression introspection
# ----------------------------------------------------------------------


def test_free_symbols_set_algebra():
    x, y, z = sp.symbols("fss_x fss_y fss_z")
    left = (x + y).free_symbols
    right = (y + z).free_symbols
    assert isinstance(left, set)
    assert left | right == {x, y, z}
    assert left & right == {y}
    assert left - right == {x}
    assert {x}.issubset(left)
    assert (x + 1).free_symbols == {x}
    assert sp.Integer(5).free_symbols == set()


def test_has_xreplace_count_ops_fraction_preorder():
    x, y, a = sp.symbols("hx_x hx_y hx_a")
    value = 3 + 4 * sp.I
    assert value.has(sp.I)
    assert (x + sp.Float(1.5)).has(sp.Float)
    assert sp.sin(x).has(sp.sin)
    assert (x**2).has(sp.Pow) and (x**2).has(sp.Symbol)
    assert not (x + 1).has(sp.Float)

    assert (x**2 + x).xreplace({x**2: a}) == a + x
    assert (x + y).xreplace({x: a}) == a + y

    assert sp.count_ops(x**2 + 1) == (x**2 + 1).count_ops()
    assert sp.fraction(1 / (x + 1)) == (sp.Integer(1), x + 1)
    assert sp.fraction(sp.Rational(3, 2)) == (3, 2)

    traversed = list(sp.preorder_traversal(x + 1))
    assert traversed[0] == x + 1
    assert set(traversed) == {x + 1, x, sp.Integer(1)}

    ordered = sorted([x, sp.Integer(2), sp.pi], key=sp.default_sort_key)
    assert ordered[0] == 2


def test_dummy_is_unique():
    first = sp.Dummy()
    second = sp.Dummy()
    assert first != second
    assert str(first).startswith("_Dummy_")
    named = sp.Dummy("q")
    assert str(named).startswith("_q_")


def test_tri_state_predicates():
    x = sp.Symbol("pred2_x")
    positive = sp.Symbol("pred2_positive", positive=True)
    assert sp.Integer(0).is_zero is True
    assert sp.Integer(2).is_zero is False
    assert x.is_zero is None
    assert positive.is_zero is False

    assert sp.oo.is_finite is False
    assert sp.neg_oo.is_finite is False
    assert sp.zoo.is_finite is False
    # SymPy 1.14: nan predicates are Unknown, not False.
    assert sp.nan.is_finite is None
    assert x.is_finite is True
    assert (1 / x).is_finite is True
    assert (sp.Integer(1) / sp.Integer(0)).is_finite is False

    assert sp.Integer(3).is_real is True
    assert sp.pi.is_real is True
    assert sp.I.is_real is False
    assert (3 + 4 * sp.I).is_real is False
    assert x.is_real is None
    assert sp.Symbol("pred2_real", real=True).is_real is True

    assert sp.Integer(2).is_positive is True
    assert sp.Integer(-2).is_positive is False
    assert sp.I.is_positive is False
    assert positive.is_positive is True
    assert x.is_positive is None


def test_re_im_conjugate_arg_max():
    value = 3 + 4 * sp.I
    assert sp.re(value) == 3
    assert sp.im(value) == 4
    assert sp.conjugate(value) == 3 - 4 * sp.I
    assert sp.re(sp.Rational(-2, 5)) == sp.Rational(-2, 5)
    assert sp.im(sp.Rational(-2, 5)) == 0
    assert sp.arg(-1) == sp.pi
    assert sp.arg(sp.I) == sp.pi / 2
    assert sp.arg(5) == 0
    assert sp.Max(1, 3, 2) == 3
    assert sp.Max(sp.Rational(1, 3), sp.Rational(1, 2)) == sp.Rational(1, 2)

    x = sp.Symbol("ri_x")
    assert sp.re(x).op_kind == "Fun"
    assert sp.im(x).fun_name() == "im"
    assert sp.conjugate(x).fun_name() == "conjugate"
    assert sp.arg(x).fun_name() == "arg"
    assert sp.Max(x, 1).fun_name() == "Max"


# ----------------------------------------------------------------------
# 4. Mutable / sliceable matrix (MNA stamping + sampled-data blocks)
# ----------------------------------------------------------------------


def test_mna_stamping_and_indexing():
    G1, G2, s, C1 = sp.symbols("mna_G1 mna_G2 mna_s mna_C1")
    matrix = sp.zeros(4, 4)
    matrix[0, 0] += G1 + s * C1
    matrix[0, 0] += G1
    matrix[1, 1] = G2
    assert matrix[0, 0] == 2 * G1 + s * C1
    assert matrix[1, 1] == G2
    assert matrix[5] == G2  # flat row-major index
    assert matrix[-1, -1] == 0

    matrix[2, 2] = 3
    matrix[3, 3] = 4
    assert matrix[0, :].tolist() == [[2 * G1 + s * C1, 0, 0, 0]]
    assert matrix[:, 1].tolist() == [[0], [G2], [0], [0]]
    block = sp.Matrix([[1, 2], [3, 4]])
    matrix[:2, :2] = block
    assert matrix[:2, :2] == block
    assert matrix[0:2, 1:4:2].tolist() == [[2, 0], [4, 0]]
    with pytest.raises(ValueError):
        matrix[:2, :2] = sp.Matrix([[1, 2, 3]])

    assert matrix.row(0) == sp.Matrix([[1, 2, 0, 0]])
    assert matrix.col(0) == sp.Matrix([[1], [3], [0], [0]])
    assert matrix.row_join(sp.zeros(4, 1)).shape == (4, 5)
    assert matrix.col_join(sp.zeros(1, 4)).shape == (5, 4)
    assert matrix.transpose() == matrix.T
    assert matrix.copy()[0, 0] == 1
    assert sp.zeros(2, 2).is_zero_matrix
    assert not matrix.is_zero_matrix

    # Mutation is copy-on-access, never aliased.
    clone = matrix.copy()
    clone[0, 0] = 99
    assert matrix[0, 0] == 1

    # Structural replacement over entries (used by linear_system.py).
    replaced = matrix.xreplace({matrix[0, 1]: G2})
    assert replaced[0, 1] == G2


def test_matrix_solve_matches_sympy():
    import sympy as real

    entries = [
        [2, 1, 0, 0],
        [1, 3, 1, 0],
        [0, 1, 4, 1],
        [0, 0, 1, 5],
    ]
    rhs = [1, 2, 3, 4]
    ours = sp.Matrix(entries).LUsolve(sp.Matrix(rhs))
    theirs = real.Matrix(entries).LUsolve(real.Matrix(rhs))
    wanted = [float(value) for value in theirs]
    assert [float(ours[i, 0]) for i in range(4)] == pytest.approx(wanted)

    assert sp.Matrix(entries).rank() == 4
    assert sp.Matrix([[1, 2], [2, 4]]).rank() == 1
    assert sp.Matrix([[1, 2], [2, 4]]).row_join(sp.Matrix([[3], [6]])).rank() == 1


def test_sampled_data_block_construction():
    # State separation A = [[1, 0], [0, 2]] built by slice assignment.
    matrix = sp.zeros(2, 2)
    matrix[:1, :] = sp.Matrix([[1, 0]])
    matrix[1:, :] = sp.Matrix([[0, 2]])
    assert matrix.tolist() == [[1, 0], [0, 2]]

    # `row_join` + `rank` on the augmented initial-state check.
    incidence = sp.Matrix([[1, 0], [0, 1], [1, 1]])
    consistent = incidence.row_join(sp.Matrix([1, 2, 3]))
    assert consistent.rank() == incidence.rank() == 2
    contradictory = incidence.row_join(sp.Matrix([1, 2, 4]))
    assert contradictory.rank() > incidence.rank()


# ----------------------------------------------------------------------
# 5. Poly / factor_list / roots
# ----------------------------------------------------------------------


def test_poly_surface():
    import sympy as real

    s = sp.Symbol("poly_s")
    expression = s**3 + 3 * s**2 + 3 * s + 1
    coeffs, gens, degree = zym._zym._poly_extract(expression, (s,))
    assert coeffs == [1, 3, 3, 1]
    assert gens == (s,)
    assert degree == 3
    poly = Poly(expression, s)
    assert poly.all_coeffs() == [1, 3, 3, 1]
    assert poly.degree() == 3
    assert poly.gens == (s,)
    assert not poly.is_zero
    assert poly.as_expr() == expression.expand()
    assert poly.has(sp.Integer(1))

    roots = poly.nroots(n=15, maxsteps=100)
    assert len(roots) == 3
    for root in roots:
        assert complex(root) == pytest.approx(-1 + 0j, abs=1e-3)

    zero = Poly(sp.Integer(0), s)
    assert zero.is_zero and zero.all_coeffs() == [0]
    assert zero.degree() == -sp.oo
    assert Poly(sp.Integer(5), s).degree() == 0
    with pytest.raises(PolynomialError):
        Poly(sp.sin(s), s)

    # Symbolic coefficients are extracted through multivariate promotion.
    coefficient = sp.Symbol("poly_coeff")
    symbolic = Poly(coefficient * s**2 + 2 * s + 1, s)
    assert symbolic.all_coeffs() == [coefficient, 2, 1]
    assert symbolic.degree() == 2

    # Numeric cubic with well-separated roots cross-checked against SymPy.
    rs = real.Symbol("poly_s")
    numeric = Poly(s**3 - 6 * s**2 + 11 * s - 6, s).nroots()
    expected = real.Poly(rs**3 - 6 * rs**2 + 11 * rs - 6, rs).nroots(n=15)
    key = lambda value: (value.real, value.imag)
    assert sorted((complex(root) for root in numeric), key=key) == pytest.approx(
        sorted((complex(root) for root in expected), key=key), rel=1e-9, abs=1e-9
    )


def test_factor_list_and_roots_match_sympy():
    import sympy as real

    x = sp.Symbol("fac_x")
    expression = (x - 1) ** 2 * (2 * x + 3)
    unit, factors = sp.factor_list(expression)
    assert unit == 1
    assert sorted(multiplicity for _, multiplicity in factors) == [1, 2]
    rebuilt = unit
    for factor, multiplicity in factors:
        rebuilt = rebuilt * factor**multiplicity
    assert rebuilt.expand() == expression.expand()

    found = sp.roots((x - 1) ** 2 * (x - 2), x)
    # Numeric hashes follow Python/SymPy, so plain-int keys compare equal.
    assert hash(sp.Integer(2)) == hash(2)
    assert hash(sp.Float(0.5)) == hash(0.5)
    assert found == {1: 2, 2: 1}
    assert found == {sp.Integer(1): 2, sp.Integer(2): 1}
    repeated = sp.roots((x - 1) ** 2 * (x - 2), x, multiple=True)
    assert sorted(int(root) for root in repeated) == [1, 1, 2]

    rx = real.Symbol("fac_x")
    expected = real.roots((rx - 1) ** 2 * (rx - 2), rx)
    assert {int(root): multiplicity for root, multiplicity in expected.items()} == {
        1: 2,
        2: 1,
    }

    quartic = sp.roots(x**4 - 1, x)
    assert len(quartic) == 4
    assert quartic[sp.Integer(1)] == 1 and quartic[sp.Integer(-1)] == 1
    assert quartic[sp.I] == 1 and quartic[-sp.I] == 1


# ----------------------------------------------------------------------
# 6. Lazy import + bridge round-trip
# ----------------------------------------------------------------------


def test_import_is_still_sympy_free():
    code = (
        "import sys\n"
        "import zym, zym.sympy_compat as sp\n"
        "from zym.sympy_compat.matrices.exceptions import NonInvertibleMatrixError\n"
        "assert 'sympy' not in sys.modules, sorted(\n"
        "    name for name in sys.modules if 'sympy' in name\n"
        ")\n"
    )
    env = os.environ.copy()
    env["PYTHONPATH"] = os.pathsep.join(sys.path)
    subprocess.run([sys.executable, "-c", code], check=True, env=env)


def test_bridge_roundtrip_for_new_surface():
    import sympy as real

    x = sp.Symbol("bridge2_x")
    value = sp.re(x) + sp.im(x) + sp.conjugate(x) + sp.arg(x) + sp.Max(x, 1)
    back = zym.from_sympy(zym.to_sympy(value))
    assert back == value

    assert zym.to_sympy(sp.zoo) == real.zoo
    assert zym.from_sympy(real.zoo) == sp.zoo
    assert zym.to_sympy(sp.re(sp.Symbol("bridge2_y"))) == real.re(
        real.Symbol("bridge2_y")
    )
