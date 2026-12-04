"""Batch N1: canonical cross-language names and non-breaking Python aliases."""

import numpy as np

import zym


def test_compiled_program_eval_real_and_session_aliases():
    ctx = zym.Context()
    s = ctx.symbol("s")
    p = ctx.symbol("p")
    h = ctx.parse("p / (1 + s*p)")
    prog = zym.compile([h], vars=[s], params=[p])

    xs = np.array([0.5, 1.0, 2.0], dtype=np.float64)
    canonical = prog.eval_real([xs], [2.0])
    legacy = prog.eval([xs], [2.0])
    assert np.allclose(canonical, legacy)

    out = np.zeros(3)
    session = prog.create_real_session([xs], out)
    session.run_params([2.0])
    assert np.allclose(out, canonical)
    session.close()


def test_complex_session_aliases():
    ctx = zym.Context()
    s = ctx.symbol("s")
    p = ctx.symbol("p")
    h = ctx.parse("1 / (1 + s*p)")
    prog = zym.compile([h], vars=[s], params=[p])

    n = 4
    s_re = np.zeros(n)
    s_im = np.linspace(1.0, 10.0, n)
    out_re = np.zeros(n)
    out_im = np.zeros(n)
    session = prog.create_complex_soa_session([s_re], [s_im], out_re, out_im)
    session.run_params([1e-3])
    expected = 1.0 / (1.0 + 1j * s_im * 1e-3)
    assert np.allclose(out_re, expected.real)
    assert np.allclose(out_im, expected.imag)
    session.close()

    s_vals = np.zeros(n, dtype=np.complex128)
    s_vals.imag = s_im
    out = np.zeros(n, dtype=np.complex128)
    session = prog.create_complex_session([s_vals], out)
    session.run_params([1e-3])
    assert np.allclose(out.real, expected.real)
    assert np.allclose(out.imag, expected.imag)
    session.close()


def test_plan_and_assumption_aliases_are_the_same_classes():
    assert zym.NonlinearDcPlan is zym.DcPlan
    assert zym.NonlinearTransientPlan is zym.TransientPlan
    assert zym.AssumptionGuard is zym.Assuming


def test_sparse_ac_plan_sweep_sensitivities_methods():
    ctx = zym.Context()
    net = zym.Netlist(ctx)
    vin = net.node("vin")
    out = net.node("out")
    net.add_vsrc(vin, 0, 1)
    net.add_resistor(vin, out, 1000.0)
    net.add_capacitor(out, 0, 1e-9)
    plan = net.compile_ac_plan(out, 0)

    omegas = np.array([1.0, 1e3, 1e6])
    values, sens = plan.sweep_sensitivities(omegas)
    assert len(values) == len(omegas)
    assert len(sens) == plan.value_count * len(omegas)

    out_re = np.zeros(len(omegas))
    out_im = np.zeros(len(omegas))
    sens_re = np.zeros(len(sens))
    sens_im = np.zeros(len(sens))
    plan.sweep_sensitivities_into(omegas, out_re, out_im, sens_re, sens_im)
    assert np.array_equal(out_re, np.real(values))
    assert np.array_equal(out_im, np.imag(values))
    assert np.array_equal(sens_re, np.real(sens))
    assert np.array_equal(sens_im, np.imag(sens))
