"""Batch C5: compiled nonlinear DC / PVT Newton and DC -> AC linearization."""

import numpy as np
import pytest

import zym

VT = 0.025852
IS = 1e-12


def diode_plan():
    net = zym.NonlinearNetlist()
    vdd = net.node("vdd")
    a = net.node("a")
    net.add_param("vdd")
    net.add_param("r")
    net.add_param("is")
    net.add_param("nvt")
    net.add_vsrc(vdd, 0, "vdd")
    net.add_resistor(vdd, a, "r")
    net.add_diode(a, 0, "is", "nvt")
    return net, net.compile_dc_plan(), a


def test_diode_batch_zero_copy_and_parity():
    net, plan, a = diode_plan()
    n = plan.unknowns
    corners = np.array(
        [
            [-5.0, 1000.0, IS, VT],
            [0.6, 1000.0, IS, VT],
            [5.0, 2000.0, 1e-13, VT],
            [10.0, 500.0, 1e-8, 0.7 * VT],
        ],
        dtype=np.float64,
    )
    flat = np.ascontiguousarray(corners).reshape(-1)
    out = np.zeros(corners.shape[0] * n, dtype=np.float64)
    fallbacks = plan.solve_batch_into(flat, corners.shape[0], out, "auto")
    assert fallbacks >= 0
    for i in range(corners.shape[0]):
        vdd, r, isat, nvt = corners[i]
        vout = out[i * n + (a - 1)]
        kcl = (vdd - vout) / r - isat * (np.exp(vout / nvt) - 1.0)
        assert abs(kcl) < 1e-10, (i, kcl)
        single = plan.solve_single(np.ascontiguousarray(corners[i]), "auto")
        assert np.allclose(single, out[i * n : (i + 1) * n], atol=1e-11)


def test_diode_warm_sweep():
    net, plan, a = diode_plan()
    n = plan.unknowns
    sweep = np.linspace(-2.0, 5.0, 64)
    base = np.array([0.0, 1000.0, IS, VT], dtype=np.float64)
    out = np.zeros(sweep.size * n, dtype=np.float64)
    plan.solve_dc_sweep_into(0, sweep, base, out, "auto")
    for i, vdd in enumerate(sweep):
        vout = out[i * n + (a - 1)]
        kcl = (vdd - vout) / 1000.0 - IS * (np.exp(vout / VT) - 1.0)
        assert abs(kcl) < 1e-10


def test_bjt_linearization_matches_finite_difference():
    net = zym.NonlinearNetlist()
    vcc = net.node("vcc")
    vin = net.node("vin")
    vout = net.node("vout")
    net.add_param("vb")
    net.add_vsrc(vcc, 0, 5.0)
    source = net.add_vsrc(vin, 0, "vb")
    net.add_resistor(vcc, vout, 2000.0)
    net.add_bjt_ebers_moll(vout, vin, 0, 1e-15, 100.0, 1.0, VT)
    plan = net.compile_dc_plan()

    vb = 0.65
    dc = plan.solve_single(np.array([vb]))
    h = 1e-5
    def sample(shift):
        return plan.solve_single(np.array([vb + shift]))[vout - 1]

    fd = (sample(-2 * h) - 8 * sample(-h) + 8 * sample(h) - sample(2 * h)) / (12 * h)
    ac = plan.linearize_ac_plan(dc, np.array([vb]), vout, 0, source)
    gain = ac.solve_omega(1e-3)
    assert abs(gain[0] - fd) < 1e-7, (gain, fd)
    assert abs(gain[1]) < 1e-10


def test_cmos_inverter_sweep():
    net = zym.NonlinearNetlist()
    vdd = net.node("vdd")
    vin = net.node("vin")
    out = net.node("out")
    net.add_param("vin0")
    net.add_vsrc(vdd, 0, 1.8)
    net.add_vsrc(vin, 0, "vin0")
    net.add_mosfet_smooth(out, vin, 0, 1e-3, 0.45, 0.02, 0.05)
    net.add_pmos_smooth(out, vin, vdd, 4e-4, 0.45, 0.02, 0.05)
    plan = net.compile_dc_plan()
    sweep = np.linspace(0.0, 1.8, 64)
    base = np.array([0.0])
    outbuf = np.zeros(sweep.size * plan.unknowns)
    plan.solve_dc_sweep_into(0, sweep, base, outbuf, "auto")
    vout = outbuf.reshape(sweep.size, plan.unknowns)[:, out - 1]
    assert vout[0] > 1.7
    assert vout[-1] < 0.1
    assert np.all(np.diff(vout) <= 1e-9)


def test_nonlinear_current_expr():
    net = zym.NonlinearNetlist()
    vdd = net.node("vdd")
    a = net.node("a")
    net.add_param("g")
    net.add_vsrc(vdd, 0, 1.0)
    net.add_resistor(vdd, a, 1000.0)
    ctx = zym.Context()
    with ctx:
        port = ctx.symbol(zym.NonlinearNetlist.port_symbol_name(0))
        gain = ctx.symbol("g")
        net.add_nonlinear_current(a, 0, [(a, 0)], gain * port * port)
    plan = net.compile_dc_plan()
    sol = plan.solve_single(np.array([0.01]))
    vout = sol[a - 1]
    # vout/1000 + g*vout^2 = 1/1000.
    assert abs(vout / 1000.0 + 0.01 * vout * vout - 1e-3) < 1e-11


def test_symbol_expressions_are_per_corner_parameters():
    ctx = zym.Context()
    net = zym.NonlinearNetlist()
    vdd = net.node("vdd")
    a = net.node("a")
    with ctx:
        vsym = ctx.symbol("V")
        rsym = ctx.symbol("R")
    net.add_vsrc(vdd, 0, vsym)
    net.add_resistor(vdd, a, rsym)
    net.add_diode(a, 0, IS, VT)
    plan = net.compile_dc_plan()
    assert plan.param_names == ["V", "R"]
    sol = plan.solve_single(np.array([5.0, 1000.0]))
    va = sol[a - 1]
    kcl = (5.0 - va) / 1000.0 - IS * (np.exp(va / VT) - 1.0)
    assert abs(kcl) < 1e-10
