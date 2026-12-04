"""Batch C4: exact AC adjoint sensitivities through the Python bindings."""

import cmath

import numpy as np
import pytest

import zym


def make_rc(ctx, stages):
    net = zym.Netlist(ctx)
    vin = net.node("vin")
    net.add_vsrc(vin, 0, 1)
    prev = vin
    for i in range(stages):
        node = net.node(f"n{i}")
        net.add_resistor(prev, node, 1000)
        net.add_capacitor(node, 0, 1e-9)
        prev = node
    return net, prev


def test_adjoint_matches_symbolic_diff():
    ctx = zym.Context()
    R = ctx.symbol("R")
    C = ctx.symbol("C")
    L = ctx.symbol("L")
    gm = ctx.symbol("gm")
    s = ctx.symbol("s")

    symbolic = zym.Netlist(ctx)
    vin = symbolic.node("vin")
    n1 = symbolic.node("n1")
    n2 = symbolic.node("n2")
    symbolic.add_vsrc(vin, 0, 1)
    symbolic.add_resistor(vin, n1, R)
    symbolic.add_capacitor(n1, 0, C)
    symbolic.add_inductor(n1, n2, L)
    symbolic.add_vccs(n2, 0, n1, 0, gm)
    symbolic.add_resistor(n2, 0, 100)
    guarded = symbolic.solve_symbolic_guarded(n2, 0, s)
    assert guarded is not None
    H = guarded[0]

    numeric = zym.Netlist(ctx)
    vin = numeric.node("vin")
    n1 = numeric.node("n1")
    n2 = numeric.node("n2")
    numeric.add_vsrc(vin, 0, 1)
    numeric.add_resistor(vin, n1, 1000.0)
    numeric.add_capacitor(n1, 0, 1e-9)
    numeric.add_inductor(n1, n2, 1e-3)
    numeric.add_vccs(n2, 0, n1, 0, 0.01)
    numeric.add_resistor(n2, 0, 100.0)
    plan = numeric.compile_ac_plan(n2, 0)

    omegas = np.array([1.0, 1e3, 1e6])
    elements = np.arange(plan.value_count)
    values, sens = plan.sweep_sensitivities(omegas, elements)
    sens = np.array(sens).reshape(plan.value_count, len(omegas))

    params = {R: 1000.0, C: 1e-9, L: 1e-3, gm: 0.01}
    # Element indices: 0=Vsrc, 1=R, 2=C, 3=L, 4=Vccs, 5=load R.
    for elem, sym in [(1, R), (2, C), (3, L), (4, gm), (5, None)]:
        for i, omega in enumerate(omegas):
            at = [(s, complex(0.0, omega)), *params.items()]
            expected_h = complex(H.subs(at))
            assert abs(values[i] - expected_h) < 1e-11 * max(1.0, abs(expected_h))
            if sym is None:
                continue
            derivative = H.diff(sym)
            expected = complex(derivative.subs(at))
            got = sens[elem, i]
            assert abs(got - expected) < 1e-10 * max(1.0, abs(expected)), (
                elem,
                omega,
                got,
                expected,
            )


def test_thousand_element_adjoint_and_zero_copy():
    ctx = zym.Context()
    net, out = make_rc(ctx, 500)
    plan = net.compile_ac_plan(out, 0)
    assert plan.value_count == 1001
    omegas = np.array([1.0, 10.0, 100.0, 1e3, 1e4, 1e5, 1e6, 1e7])
    elements = np.arange(plan.value_count)

    values, sens = plan.sweep_sensitivities(omegas, elements)
    sens = np.array(sens).reshape(plan.value_count, len(omegas))
    assert len(values) == len(omegas)
    assert np.isfinite(sens).all()

    primal = np.array(plan.sweep(omegas))
    assert np.allclose(values, primal, rtol=0, atol=1e-13)

    # The Vsrc amplitude derivative of Vout is the transfer itself.
    assert np.allclose(sens[0], primal, rtol=0, atol=1e-12)

    out_re = np.zeros(len(omegas))
    out_im = np.zeros(len(omegas))
    sens_re = np.zeros(plan.value_count * len(omegas))
    sens_im = np.zeros(plan.value_count * len(omegas))
    plan.sweep_sensitivities_into(
        omegas, out_re, out_im, sens_re, sens_im, elements
    )
    assert np.array_equal(out_re, np.array(values).real)
    assert np.array_equal(out_im, np.array(values).imag)
    assert np.array_equal(sens_re, sens.real.reshape(-1))
    assert np.array_equal(sens_im, sens.imag.reshape(-1))
