"""Step 2: pure-Rust BigFloat, evalf_mp, nroots_mp, assumptions and complex split."""

from __future__ import annotations

import subprocess
import sys
import textwrap
import time
from decimal import Decimal, getcontext
from fractions import Fraction

getcontext().prec = 100

import pytest

import zym
import zym.sympy_compat as sp
from zym.sympy_bridge import from_sympy, to_sympy


def _dec(value, digits=50) -> Decimal:
    """Decimal value of a Zym or SymPy numeric expression."""
    if isinstance(value, Decimal):
        return value
    if isinstance(value, (int, float)):
        return Decimal(str(value))
    if hasattr(value, "evalf") and not hasattr(value, "op_kind"):
        value = value.evalf(digits)
        return Decimal(sympy_sstr(value))
    return Decimal(str(sp.N(value, digits)))


def sympy_sstr(value) -> str:
    return str(value)


def _complex_parts(expr, digits=50):
    re_expr, im_expr = sp.re(expr), sp.im(expr)
    return _dec(re_expr, digits), _dec(im_expr, digits)


def _sorted_roots(roots):
    def key(expr):
        value = complex(sp.N(expr, 30))
        return (value.imag == 0.0, value.real, value.imag)

    return sorted(roots, key=key)


def test_zero_dependency_subprocess():
    code = textwrap.dedent(
        """
        import sys
        import zym
        import zym.sympy_compat as sp

        s = sp.Symbol("s")
        value = sp.N(sp.pi, 50)
        tiny = sp.Float("1.380649e-23", 40)
        roots = sp.Poly((s + 100) * (s + 10**6) * (s + 10**10), s).nroots(n=40)
        assert len(roots) == 3
        assert "1.380649e-23" in str(tiny)
        assert "3.141592653589793238462643383279502884197" in str(value)
        assert "sympy" not in sys.modules, sorted(k for k in sys.modules if "sympy" in k)
        assert "mpmath" not in sys.modules, sorted(k for k in sys.modules if "mpmath" in k)
        print("ZERO_DEP_OK")
        """
    )
    done = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        timeout=180,
    )
    assert done.returncode == 0, done.stderr
    assert "ZERO_DEP_OK" in done.stdout


def test_high_precision_accuracy_vs_sympy():
    sympy = pytest.importorskip("sympy")

    third = sp.N(sp.Rational(1, 3), 40)
    sym_third = sympy.N(sympy.Rational(1, 3), 40)
    assert abs(_dec(third, 45) - Decimal(str(sym_third))) < Decimal("1e-39")

    pi50 = sp.N(sp.pi, 50)
    sym_pi = sympy.N(sympy.pi, 50)
    assert abs(_dec(pi50, 55) - Decimal(str(sym_pi))) < Decimal("1e-49")

    a = sp.Float("1.0000000000000000000000001", 40)
    b = sp.Float("1.0000000000000000000000002", 40)
    assert a != b
    diff = sp.N(b - a, 40)
    assert abs(_dec(diff, 45) - Decimal("1e-25")) < Decimal("1e-38")

    one50 = sp.Float(1, 50)
    assert one50._prec >= 166
    assert one50._dps >= 50
    zero50 = sp.Float(0, 50)
    assert zero50._prec >= 166
    assert zero50._dps >= 50


def test_partial_evaluation_and_matrix():
    x = sp.Symbol("x")
    expr = sp.N(sp.pi * x + sp.Rational(1, 3), 40)
    assert x in expr.free_symbols
    assert "3.141592653589793238462643383279502884197" in str(expr)
    at_one = sp.N(expr.subs({x: 1}), 40)
    expected = _dec(sp.N(sp.pi + sp.Rational(1, 3), 45), 45)
    assert abs(_dec(at_one, 45) - expected) < Decimal("1e-37")

    matrix = sp.Matrix([[sp.pi, sp.Rational(1, 3)], [sp.Integer(2), sp.I]])
    evaluated = sp.N(matrix, 40)
    assert "3.141592653589793238462643383279502884197" in str(evaluated[0, 0])
    assert "0.3333333333333333333333333333333333333333" in str(evaluated[0, 1])


def test_pretty_display_has_no_escape_leak():
    value = sp.Float("1.380649e-23", 40)
    for text in (str(value), sp.sstr(value)):
        assert "bigfloat(" not in text
        assert "1.380649e-23" in text
    latex = sp.latex(value)
    assert "bigfloat(" not in latex
    assert "10^{-23}" in latex
    pi = sp.N(sp.pi, 50)
    assert "bigfloat(" not in sp.sstr(pi)
    assert "3.1415926535897932384626433832795028841971693993751" in str(pi)


def test_to_from_sympy_preserves_precision():
    sympy = pytest.importorskip("sympy")
    text = "1.234567890123456789012345678901234567890"
    value = sp.Float(text, 40)
    converted = to_sympy(value)
    assert isinstance(converted, sympy.Float)
    assert getattr(converted, "_prec", 0) >= 130
    back = from_sympy(converted)
    assert back.op_kind == "BigFloat"
    assert back._prec >= 130
    assert abs(Decimal(str(back)) - Decimal(text)) < Decimal("1e-38")


def _root_errors(ours, theirs, relative: bool):
    import sympy

    assert len(ours) == len(theirs)
    got_values = [(complex(sp.N(r, 30)),) for r in ours]
    got_values = [g[0] for g in got_values]
    want_exprs = list(theirs)
    want_values = [complex(sympy.N(r, 30)) for r in want_exprs]
    errors = []
    for got, got_value in zip(ours, got_values):
        index = min(
            range(len(want_values)),
            key=lambda i: abs(want_values[i] - got_value),
        )
        want = want_exprs.pop(index)
        want_value = want_values.pop(index)
        got_re, got_im = _complex_parts(got, 45)
        want_re = Decimal(str(sympy.N(sympy.re(want), 45)))
        want_im = Decimal(str(sympy.N(sympy.im(want), 45)))
        # SymPy's multiple real roots carry ~1e-30 imaginary noise at n=40;
        # snap simultaneously-tiny imaginary parts before comparing.
        if abs(got_im) < Decimal("1e-25") and abs(want_im) < Decimal("1e-25"):
            got_im = want_im = Decimal(0)
        err_re, err_im = abs(got_re - want_re), abs(got_im - want_im)
        if relative:
            scale = max(abs(want_re), abs(want_im), Decimal(1))
            err_re /= scale
            err_im /= scale
        errors.append(max(err_re, err_im))
        assert abs(complex(want_value) - got_value) < max(1e-20, abs(got_value) * 1e-20)
    return max(errors)


def test_stiff_and_multiple_nroots_vs_sympy():
    sympy = pytest.importorskip("sympy")
    s = sp.Symbol("s")
    rs = sympy.Symbol("s")

    stiff = (s + 100) * (s + 10**6) * (s + 10**10)
    ours = sp.Poly(stiff, s).nroots(n=40)
    theirs = sympy.Poly(sympy.expand((rs + 100) * (rs + 10**6) * (rs + 10**10)), rs).nroots(n=40)
    assert _root_errors(ours, theirs, relative=True) < Decimal("1e-35")

    multi = s**2 * (s + 3) ** 2 * (s**2 + 2 * s + 5)
    ours = sp.Poly(multi, s).nroots(n=40)
    theirs = sympy.Poly(
        sympy.expand(rs**2 * (rs + 3) ** 2 * (rs**2 + 2 * rs + 5)), rs
    ).nroots(n=40, maxsteps=800)
    assert _root_errors(ours, theirs, relative=True) < Decimal("1e-33")

    wilkinson = sp.Integer(1)
    sym_wilkinson = sympy.Integer(1)
    for k in range(1, 13):
        wilkinson *= s - k
        sym_wilkinson *= rs - k
    ours = sp.Poly(wilkinson, s).nroots(n=50)
    theirs = sympy.Poly(sympy.expand(sym_wilkinson), rs).nroots(n=50)
    assert _root_errors(ours, theirs, relative=False) < Decimal("1e-38")

    complex_poly = (s - (1 + 2 * sp.I)) * (s - (-3 + sp.Rational(1, 2) * sp.I))
    ours = sp.Poly(complex_poly, s).nroots(n=40)
    expected_re_im = [(1, 2), (-3, Fraction(1, 2))]
    got = sorted((complex(sp.N(r, 30)) for r in ours), key=lambda z: (z.real, z.imag))
    want = sorted(
        (complex(1, 2), complex(-3, 0.5)), key=lambda z: (z.real, z.imag)
    )
    for g, w in zip(got, want):
        assert abs(g - w) < 1e-35


def test_fourth_order_filter_timing_vs_sympy():
    sympy = pytest.importorskip("sympy")
    s = sp.Symbol("s")
    rs = sympy.Symbol("s")
    poles = [-10_000_000, -1_000_000, -100_000, -10_000]
    poly = sp.Integer(1)
    sym_poly = sympy.Integer(1)
    for pole in poles:
        poly *= s - pole
        sym_poly *= rs - pole
    expr = sp.expand(poly)
    sym_expr = sympy.expand(sym_poly)

    start = time.perf_counter()
    ours = sp.Poly(expr, s).nroots(n=40)
    zym_time = time.perf_counter() - start

    start = time.perf_counter()
    theirs = sympy.Poly(sym_expr, rs).nroots(n=40, maxsteps=200)
    sympy_time = time.perf_counter() - start

    assert _root_errors(ours, theirs, relative=True) < Decimal("1e-35")
    print(f"nroots(4th-order, n=40): zym={zym_time*1e3:.3f} ms sympy={sympy_time*1e3:.3f} ms")


def test_recursive_assumptions_vs_sympy():
    sympy = pytest.importorskip("sympy")
    R1, R2, C = sp.symbols("R1_s2 R2_s2 C_s2", positive=True)
    w = sp.Symbol("w_s2", real=True, positive=True)
    sr1, sr2, sc = sympy.symbols("R1_s2 R2_s2 C_s2", positive=True)
    sw = sympy.Symbol("w_s2", real=True, positive=True)

    assert (R1 + R2).is_positive is True
    assert (R1 * R2).is_positive is True
    assert sp.Parallel(R1, R2).is_positive is True
    assert sp.sqrt(R1).is_positive is True
    assert (1 / (R1 + sp.I * w * R1 * R2 * C)).is_finite is True
    assert (R1 + sp.I * w).is_real is False
    assert sp.Abs(R1 + sp.I * w).is_positive is True
    x = sp.Symbol("x")
    assert sp.re(x).is_real is True
    assert sp.zoo.is_finite is False
    assert (R1 + 1).is_number is False
    assert (sp.pi + 1).is_number is True

    # SymPy agrees on the core predicates.
    assert (sr1 + sr2).is_positive is True
    assert (sr1 * sr2).is_positive is True
    assert sympy.sqrt(sr1).is_positive is True
    assert (sr1 + sympy.I * sw).is_real is False
    assert sympy.Abs(sr1 + sympy.I * sw).is_positive is True
    assert sympy.zoo.is_finite is False


def test_symbolic_complex_decomposition_and_noise():
    sympy = pytest.importorskip("sympy")
    R1, C = sp.symbols("R1_s2b C_s2b", positive=True)
    w = sp.Symbol("w_s2b", real=True, positive=True)
    H = 1 / (1 + sp.I * w * R1 * C)

    re_h, im_h = sp.re(H), sp.im(H)
    assert re_h.is_real is True and im_h.is_real is True
    assert sp.conjugate(H) != H
    assert H.as_real_imag() == (re_h, im_h)

    substitutions = {w: 1000, R1: 1000, C: sp.Rational(1, 10**6)}
    sym_subs = {
        sympy.Symbol("w_s2b"): 1000,
        sympy.Symbol("R1_s2b"): 1000,
        sympy.Symbol("C_s2b"): sympy.Rational(1, 10**6),
    }
    sym_h = 1 / (
        1
        + sympy.I
        * sympy.Symbol("w_s2b")
        * sympy.Symbol("R1_s2b")
        * sympy.Symbol("C_s2b")
    )

    # H(w=1000, R=1000, C=1e-6) = 1/(1+I) = 1/2 - I/2.
    for expr, expected in [(sp.re(H), 0.5), (sp.im(H), -0.5)]:
        value = sp.N(expr.subs(substitutions), 40)
        got = Decimal(str(value))
        assert abs(got - Decimal(str(expected))) < Decimal("1e-35")

    sym_value = sympy.N(sym_h.subs(sym_subs), 40)
    ours_value = sp.N(H.subs(substitutions), 40)
    assert abs(_complex_parts(ours_value)[0] - Decimal(str(sympy.re(sym_value)))) < Decimal("1e-35")
    assert abs(_complex_parts(ours_value)[1] - Decimal(str(sympy.im(sym_value)))) < Decimal("1e-35")

    gain = sp.N(
        20 * sp.log(sp.Abs(H.subs(substitutions)), 10),
        40,
    )
    sym_gain = sympy.N(
        20 * sympy.log(sympy.Abs(sym_h.subs(sym_subs)), 10), 40
    )
    assert abs(_dec(gain, 45) - Decimal(str(sym_gain))) < Decimal("1e-35")
