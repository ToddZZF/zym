"""Direct sparse netlists, AC plans and batch primitives."""

import cmath
import math
import subprocess
import sys

import numpy as np
import pytest

import zym


def rc_netlist(ctx):
    net = zym.Netlist(ctx)
    vin = net.node("vin")
    out = net.node("out")
    net.add_vsrc(vin, 0, 1)
    net.add_resistor(vin, out, 1000)
    net.add_capacitor(out, 0, 1e-9)
    return net, out


def test_netlist_symbolic_guarded():
    ctx = zym.Context()
    net, out = rc_netlist(ctx)
    s = ctx.symbol("s")
    result = net.solve_symbolic_guarded(out, 0, s)
    assert result is not None
    expr, guards = result
    assert len(guards) >= 1
    # H = 1/(1 + s*R*C), R=1000, C=1e-9 -> 1/(1 + s*1e-6)
    value = complex(expr.subs([(s, ctx.parse("1000*I"))]))
    expected = 1 / (1 + 1000j * 1e-6)
    assert abs(value - expected) / abs(expected) < 1e-13


def test_semi_symbolic_and_ac_plan():
    ctx = zym.Context()
    net, out = rc_netlist(ctx)
    numer, denom, report = net.solve_semi_symbolic(out, 0)
    assert len(denom) >= 2
    assert report["primes_used"] >= 2

    def evaluate(omega):
        s = 1j * omega
        num = sum(c * s**k for k, c in enumerate(numer))
        den = sum(c * s**k for k, c in enumerate(denom))
        return num / den

    plan = net.compile_ac_plan(out, 0)
    omegas = np.array([0.0, 10.0, 1000.0], dtype=np.float64)
    swept = plan.sweep(omegas)
    for omega, value in zip(omegas, swept):
        expected = 1 / (1 + 1j * omega * 1e-6)
        assert abs(value - expected) / max(abs(expected), 1e-300) < 1e-13
        assert abs(evaluate(float(omega)) - expected) < 1e-13

    re = np.zeros(len(omegas))
    im = np.zeros(len(omegas))
    plan.sweep_into(omegas, re, im)
    for k in range(len(omegas)):
        assert re[k] == pytest.approx(swept[k].real, abs=1e-15)
        assert im[k] == pytest.approx(swept[k].imag, abs=1e-15)


def test_ac_plan_corners():
    ctx = zym.Context()
    net, out = rc_netlist(ctx)
    plan = net.compile_ac_plan(out, 0)
    values = np.array([1.0, 1000.0, 1e-9], dtype=np.float64)
    corners = np.concatenate([values, values * 1.01])
    omegas = np.array([0.0, 100.0, 10000.0], dtype=np.float64)
    swept = plan.sweep_corners(corners, 2, omegas)
    assert len(swept) == 2 * len(omegas)
    re = np.zeros(len(swept))
    im = np.zeros(len(swept))
    plan.sweep_corners_into(corners, 2, omegas, re, im)
    for k in range(len(swept)):
        assert re[k] == pytest.approx(swept[k].real, abs=1e-15)
        assert im[k] == pytest.approx(swept[k].imag, abs=1e-15)


def test_compile_batch_and_param_grid():
    ctx = zym.Context()
    s = ctx.symbol("s")
    p0 = ctx.symbol("p0")
    p1 = ctx.symbol("p1")
    exprs = []
    for i in range(64):
        h = 1 / (1 + s * p0 * (i + 1))
        exprs.append(h)
    programs = ctx.compile_batch(exprs, [s], [p0])
    assert len(programs) == 64

    h0 = 1 / (1 + s * p0)
    h1 = p1 / (1 + s * p0)
    prog = zym.compile([h0, h1], vars=[s], params=[p0, p1])
    n_freq = 32
    n_corners = 16
    omegas = np.linspace(1.0, 1000.0, n_freq)
    s_re = np.zeros(n_freq)
    s_im = omegas.copy()
    grid = np.array([[1e-3 * (c + 1), 2.0 + c] for c in range(n_corners)]).ravel()
    outs_re = [np.zeros(n_corners * n_freq) for _ in range(2)]
    outs_im = [np.zeros(n_corners * n_freq) for _ in range(2)]
    prog.sweep_param_grid_into(
        [s_re], [s_im], outs_re, outs_im, grid, n_corners
    )
    for corner in range(n_corners):
        p0v, p1v = grid[corner * 2 : corner * 2 + 2]
        for f, omega in enumerate(omegas):
            s = 1j * omega
            expected0 = 1 / (1 + s * p0v)
            expected1 = p1v / (1 + s * p0v)
            k = corner * n_freq + f
            assert abs(outs_re[0][k] - expected0.real) < 1e-13
            assert abs(outs_im[0][k] - expected0.imag) < 1e-13
            assert abs(outs_re[1][k] - expected1.real) < 1e-13
            assert abs(outs_im[1][k] - expected1.imag) < 1e-13


def test_param_grid_100x1024_matches_run_params_loop():
    ctx = zym.Context()
    s = ctx.symbol("s")
    p0, p1 = ctx.symbols("p0 p1")
    h0 = 1 / (1 + s * p0)
    h1 = p1 * h0
    h2 = p0 * h0
    prog = zym.compile([h0, h1, h2], vars=[s], params=[p0, p1])
    n_freq = 1024
    n_corners = 100
    s_re = np.zeros(n_freq)
    s_im = np.linspace(1.0, 1.0e5, n_freq)

    def params(corner):
        return np.array([1.0e-4 * (corner + 1), 1.0 + corner], dtype=np.float64)

    ref_re = np.zeros((3, n_corners * n_freq))
    ref_im = np.zeros((3, n_corners * n_freq))
    buf_re = np.zeros((3, n_freq))
    buf_im = np.zeros((3, n_freq))
    session = prog.create_complex_soa_session([s_re], [s_im], buf_re, buf_im)
    for corner in range(n_corners):
        session.run_params(params(corner))
        ref_re[:, corner * n_freq : (corner + 1) * n_freq] = buf_re
        ref_im[:, corner * n_freq : (corner + 1) * n_freq] = buf_im
    session.close()

    grid = np.array([params(c) for c in range(n_corners)]).ravel()
    out_re = [np.zeros(n_corners * n_freq) for _ in range(3)]
    out_im = [np.zeros(n_corners * n_freq) for _ in range(3)]
    prog.sweep_param_grid_into([s_re], [s_im], out_re, out_im, grid, n_corners)
    for k in range(3):
        assert np.array_equal(out_re[k], ref_re[k])
        assert np.array_equal(out_im[k], ref_im[k])


def test_sweep_session_run_param_grid():
    ctx = zym.Context()
    s = ctx.symbol("s")
    p = ctx.symbol("p")
    h = 1 / (1 + s * p)
    prog = zym.compile([h], vars=[s], params=[p])
    n_freq = 16
    n_corners = 8
    s_re = np.zeros(n_corners * n_freq)
    s_im = np.tile(np.linspace(1.0, 100.0, n_freq), n_corners)
    out_re = np.zeros(n_corners * n_freq)
    out_im = np.zeros(n_corners * n_freq)
    grid = np.linspace(0.001, 0.008, n_corners)
    with prog.create_complex_soa_session([s_re], [s_im], out_re, out_im) as session:
        session.run_param_grid(grid, n_corners, n_freq)
        for corner in range(n_corners):
            for f in range(n_freq):
                omega = s_im[corner * n_freq + f]
                expected = 1 / (1 + 1j * omega * grid[corner])
                k = corner * n_freq + f
                assert abs(out_re[k] - expected.real) < 1e-13
                assert abs(out_im[k] - expected.imag) < 1e-13


def test_no_sympy_or_mpmath_import():
    code = (
        "import sys, zym\n"
        "ctx = zym.Context()\n"
        "net = zym.Netlist(ctx)\n"
        "v = net.node('v'); o = net.node('o')\n"
        "net.add_vsrc(v, 0, 1); net.add_resistor(v, o, 1); net.add_capacitor(o, 0, 1.0)\n"
        "p = net.compile_ac_plan(o, 0)\n"
        "p.sweep([1.0, 2.0])\n"
        "assert 'sympy' not in sys.modules, 'sympy imported'\n"
        "assert 'mpmath' not in sys.modules, 'mpmath imported'\n"
    )
    subprocess.run([sys.executable, "-c", code], check=True)
