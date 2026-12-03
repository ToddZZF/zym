"""Batch C1: guarded matrix solves, singular branching and the DM parametric
solver exposed through the Python facade."""

import subprocess
import sys

import zym


def _is_zero(expr):
    return expr.cancel().simplify() == 0


def test_matrix_solve_guarded_amplifier():
    ctx = zym.Context()
    gm, rl, vin = ctx.symbols("gm R_L Vin")
    one = ctx.parse("1")
    a = zym.Matrix([[one, gm * rl], [one, one]])
    b = zym.Matrix([[ctx.parse("0")], [vin]])
    result = a.solve_guarded(b)
    assert result is not None
    solution, guards = result
    assert isinstance(solution, zym.Matrix)
    assert len(solution.tolist()) == 2
    assert len(guards) == 1
    expected = 1 - gm * rl
    assert _is_zero(guards[0] + expected) or _is_zero(guards[0] - expected)
    # Substitute the solution back into A x = b.
    values = [row[0] for row in solution.tolist()]
    lhs0 = values[0] + gm * rl * values[1]
    lhs1 = values[0] + values[1]
    assert _is_zero(lhs0)
    assert _is_zero(lhs1 - vin)


def test_matrix_solve_guarded_none_on_singular():
    ctx = zym.Context()
    s = ctx.symbol("s")
    a = zym.Matrix([[s, s], [s, s]])
    b = zym.Matrix([[ctx.parse("1")], [ctx.parse("0")]])
    assert a.solve_guarded(b) is None


def test_matrix_solve_branched_amplifier():
    ctx = zym.Context()
    gm, rl, vin = ctx.symbols("gm R_L Vin")
    one = ctx.parse("1")
    a = zym.Matrix([[one, gm * rl], [one, one]])
    b = zym.Matrix([[ctx.parse("0")], [vin]])
    branches = a.solve_branched(b)
    assert branches
    assert branches[0]["outcome"] == "unique"
    assert branches[0]["equal_zero"] == []
    assert any(br["outcome"] == "inconsistent" for br in branches[1:])
    for br in branches:
        assert set(br) >= {"equal_zero", "nonzero", "outcome", "solution", "rref", "rank"}


def test_context_solve_parametric_guarded_mosfet():
    ctx = zym.Context()
    i, v, k, vth, rs, vg = ctx.symbols("I V k Vth Rs Vg")
    e1 = i - k * (v - vth) ** 2
    e2 = v + i * rs - vg
    branches = ctx.solve_parametric_guarded([e1, e2], [i, v])
    assert len(branches) == 2
    for assignments, guards in branches:
        assert len(assignments) == 2
        assert guards
        assert set(assignments) == {i, v}


def test_context_solve_parametric_guarded_inconsistent():
    ctx = zym.Context()
    x, y = ctx.symbols("x y")
    branches = ctx.solve_parametric_guarded(
        [x + y - 1, x - y, x + y - 2], [x, y]
    )
    assert branches == []


def test_guarded_solve_does_not_import_sympy_or_mpmath():
    code = (
        "import sys, zym\n"
        "ctx = zym.Context()\n"
        "gm, rl, vin = ctx.symbols('gm R_L Vin')\n"
        "a = zym.Matrix([[ctx.parse('1'), gm*rl], [ctx.parse('1'), ctx.parse('1')]])\n"
        "a.solve_guarded(zym.Matrix([[ctx.parse('0')], [vin]]))\n"
        "assert 'sympy' not in sys.modules, 'sympy imported'\n"
        "assert 'mpmath' not in sys.modules, 'mpmath imported'\n"
    )
    subprocess.run([sys.executable, "-c", code], check=True)
