"""Batch C6: compiled nonlinear transient simulation (BDF-1 / TR / BDF-2)."""

import numpy as np
import pytest

import zym

VT = 0.025852


def rc_plan(method="bdf2", ic="zero"):
    net = zym.NonlinearNetlist()
    src = net.node("src")
    out = net.node("out")
    net.add_vsrc_pulse(src, 0, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0)
    net.add_resistor(src, out, 1000.0)
    net.add_capacitor(out, 0, 1e-9)
    plan = net.compile_transient_plan(method=method, ic=ic)
    return net, plan, out


def test_rc_zero_copy_and_analytical():
    net, plan, out = rc_plan()
    assert plan.unknowns == 3
    assert plan.num_capacitors == 1
    assert plan.num_waveforms == 1
    n_steps = 2000
    t_stop = 5e-6
    out_buf = np.zeros(n_steps + 1, dtype=np.float64)
    stats = plan.solve_fixed_step_into(
        np.zeros(0), t_stop, n_steps, [out - 1], out_buf, n_corners=1
    )
    assert stats["failed"] == 0
    assert stats["nan_count"] == 0
    tau = 1e-6
    times = np.linspace(0.0, t_stop, n_steps + 1)
    exact = 1.0 - np.exp(-times / tau)
    assert np.max(np.abs(out_buf - exact)) < 2e-3

    single = plan.solve_fixed_step(np.zeros(0), t_stop, n_steps, [out - 1])
    assert np.allclose(single["values"], out_buf, atol=1e-15)


def test_methods_convergence_orders():
    tau = 1e-6
    t_stop = 4e-6
    results = {}
    for method in ("be", "trap", "bdf2"):
        _, plan, out = rc_plan(method=method)
        errs = []
        for n_steps in (40, 80):
            values = plan.solve_fixed_step(np.zeros(0), t_stop, n_steps, [out - 1])["values"]
            times = np.linspace(0.0, t_stop, n_steps + 1)
            exact = 1.0 - np.exp(-times / tau)
            errs.append(np.max(np.abs(values - exact)))
        results[method] = errs[1]
        ratio = errs[0] / errs[1]
        if method == "be":
            assert 1.6 < ratio < 2.6, (method, ratio)
        else:
            assert 3.0 < ratio < 5.0, (method, ratio)
    # Sampling the first step's O(h^2) bootstrap error, then tightening h.
    assert results["trap"] < 3e-3
    assert results["bdf2"] < 3e-3
    for method in ("trap", "bdf2"):
        _, plan, out = rc_plan(method=method)
        values = plan.solve_fixed_step(np.zeros(0), t_stop, 1600, [out - 1])["values"]
        times = np.linspace(0.0, t_stop, 1601)
        exact = 1.0 - np.exp(-times / tau)
        assert np.max(np.abs(values - exact)) < 1e-4, method


def test_diode_rectifier_sine_adaptive_and_batch():
    net = zym.NonlinearNetlist()
    src = net.node("src")
    out = net.node("out")
    net.add_vsrc_sine(src, 0, 0.0, 5.0, 1e3, 0.0, 0.0, 0.0)
    net.add_diode(src, out, 1e-12, VT)
    net.add_resistor(out, 0, 10_000.0)
    net.add_capacitor(out, 0, 10e-6)
    plan = net.compile_transient_plan(method="bdf2", ic="dc", lte_rel_tol=1e-6, lte_abs_tol=1e-9)

    t_stop = 5e-3
    n_steps = 5000
    values = plan.solve_fixed_step(np.zeros(0), t_stop, n_steps, [out - 1])["values"]
    tail = values[-1000:]
    ripple = np.max(tail) - np.min(tail)
    assert 4.2 < np.max(tail) < 4.7
    assert 0.005 < ripple < 0.15

    adaptive = plan.solve_adaptive(np.zeros(0), t_stop, [out - 1])
    assert adaptive["accepted_steps"] < n_steps // 4
    fixed_times = np.linspace(0.0, t_stop, n_steps + 1)
    out_buf = np.zeros(n_steps + 1, dtype=np.float64)
    stats = plan.solve_adaptive_corners_into(
        np.zeros(0), fixed_times, [out - 1], out_buf, n_corners=1
    )
    assert stats["accepted_steps"] < n_steps // 4
    assert np.max(np.abs(out_buf - values)) < 2e-3


def test_cmos_inverter_and_batch_parity():
    net = zym.NonlinearNetlist()
    vdd = net.node("vdd")
    vin = net.node("vin")
    out = net.node("out")
    net.add_param("vdd")
    net.add_param("vin0")
    net.add_param("beta_n")
    net.add_param("beta_p")
    net.add_vsrc(vdd, 0, "vdd")
    net.add_vsrc_pulse(vin, 0, 0.0, 1.8, 1e-9, 1e-10, 1e-10, 5e-9, 20e-9)
    net.add_mosfet_smooth(out, vin, 0, "beta_n", 0.45, 0.02, 0.05)
    net.add_pmos_smooth(out, vin, vdd, "beta_p", 0.45, 0.02, 0.05)
    net.add_capacitor(out, 0, 10e-15)
    plan = net.compile_transient_plan(method="bdf2", ic="dc")
    assert plan.num_params == 4

    params = np.array([1.8, 1.8, 1e-3, 4e-4], dtype=np.float64)
    values = plan.solve_fixed_step(params, 8e-9, 800, [out - 1])["values"]
    assert values[0] > 1.7
    assert np.min(values) < 0.15
    assert np.max(values) > 1.7

    n_corners = 9
    corners = np.empty((n_corners, 4), dtype=np.float64)
    for i in range(n_corners):
        t = i / (n_corners - 1)
        corners[i] = [1.6 + 0.4 * t, 1.6 + 0.4 * t, 1e-3 * 2**t, 4e-4 * 2**t]
    flat = np.ascontiguousarray(corners.reshape(-1))
    out_buf = np.zeros(n_corners * 801, dtype=np.float64)
    stats = plan.solve_fixed_step_into(flat, 8e-9, 800, [out - 1], out_buf, n_corners=n_corners)
    assert stats["failed"] == 0
    scalar = plan.solve_fixed_step(flat, 8e-9, 800, [out - 1], n_corners=n_corners)["values"]
    assert np.max(np.abs(scalar - out_buf)) < 1e-12


def test_ring_oscillator_and_adaptive_corners():
    stages = 5
    net = zym.NonlinearNetlist()
    vdd = net.node("vdd")
    net.add_param("vdd")
    net.add_param("beta")
    net.add_vsrc(vdd, 0, "vdd")
    outs = [net.add_node() for _ in range(stages)]
    for stage in range(stages):
        gate = outs[-1] if stage == 0 else outs[stage - 1]
        net.add_mosfet_smooth(outs[stage], gate, 0, "beta", 0.45, 0.02, 0.05)
        net.add_pmos_smooth(outs[stage], gate, vdd, "beta", 0.45, 0.02, 0.05)
        net.add_capacitor(outs[stage], 0, 1e-13)

    n = net.num_unknowns
    initial = np.zeros(n, dtype=np.float64)
    initial[outs[0] - 1] = 0.4
    plan = net.compile_transient_plan(method="bdf2", ic="explicit", ic_values=initial)
    t_stop = 50e-9
    n_steps = 5000
    values = plan.solve_fixed_step(np.array([1.8, 1e-3]), t_stop, n_steps, [outs[0] - 1])["values"]
    times = np.linspace(0.0, t_stop, n_steps + 1)
    crossings = times[1:][(values[:-1] < 0.9) & (values[1:] >= 0.9)]
    crossings = crossings[crossings > t_stop / 2]
    assert crossings.size >= 2
    frequency = 1.0 / np.mean(np.diff(crossings))
    assert 1e7 < frequency < 5e9

    # Adaptive multi-corner sweep onto a uniform grid.
    out_times = np.linspace(0.0, 20e-9, 41)
    corners = np.array([[1.6, 0.5e-3], [1.8, 1e-3], [2.0, 2e-3]], dtype=np.float64)
    out_buf = np.zeros(corners.shape[0] * out_times.size, dtype=np.float64)
    stats = plan.solve_adaptive_corners_into(
        np.ascontiguousarray(corners.reshape(-1)),
        out_times,
        [outs[0] - 1],
        out_buf,
        n_corners=corners.shape[0],
    )
    assert stats["corners"] == corners.shape[0]
    assert stats["accepted_steps"] > 0
    assert np.all(np.isfinite(out_buf))
    for corner in range(corners.shape[0]):
        single = plan.solve_adaptive(corners[corner], 20e-9, [outs[0] - 1])
        reference = np.interp(out_times, np.asarray(single["times"]), np.asarray(single["probes"][0]))
        assert np.allclose(
            out_buf[corner * out_times.size : (corner + 1) * out_times.size],
            reference,
            atol=1e-12,
        )


def test_pwl_and_expr_waveforms():
    net = zym.NonlinearNetlist()
    src = net.node("src")
    out = net.node("out")
    net.add_param("v0")
    net.add_param("tau")
    net.add_param("w")
    # A symbolic time waveform uses the canonical `t` symbol, which the netlist
    # remaps by name when the expression is copied into its arena.
    ctx = zym.Context()
    t_sym = ctx.symbol("t")
    v0 = ctx.symbol("v0")
    tau = ctx.symbol("tau")
    w = ctx.symbol("w")
    expr = v0 * zym.exp(-t_sym / tau) * zym.sin(w * t_sym)
    net.add_vsrc_waveform(src, 0, {"type": "expr", "expr": expr})
    net.add_resistor(src, out, 1.0)
    net.add_capacitor(out, 0, 1e-15)
    plan = net.compile_transient_plan(method="bdf2", ic="dc")
    assert plan.num_waveforms == 1
    assert plan.num_params == 3
    params = np.array([2.0, 1e-6, 2 * np.pi * 1e5])
    values = plan.solve_fixed_step(params, 5e-6, 5000, [out - 1])["values"]
    times = np.linspace(0.0, 5e-6, 5001)
    exact = params[0] * np.exp(-times / params[1]) * np.sin(params[2] * times)
    assert np.max(np.abs(values - exact)) < 1e-4

    # PWL source driven directly.
    net2 = zym.NonlinearNetlist()
    s2 = net2.node("s")
    o2 = net2.node("o")
    net2.add_vsrc_waveform(s2, 0, {"type": "pwl", "points": [(0.0, 0.0), (1e-6, 1.0), (2e-6, 0.0)]})
    net2.add_resistor(s2, o2, 1.0)
    net2.add_capacitor(o2, 0, 1e-15)
    plan2 = net2.compile_transient_plan(method="trap", ic="zero")
    values2 = plan2.solve_fixed_step(np.zeros(0), 2e-6, 200, [o2 - 1])["values"]
    times2 = np.linspace(0.0, 2e-6, 201)
    expected = np.where(times2 <= 1e-6, times2 / 1e-6, 2.0 - times2 / 1e-6)
    assert np.max(np.abs(values2 - expected)) < 1e-6


def test_inductor_branch_and_initial_condition():
    r, l, c = 1000.0, 1e-3, 1e-9
    net = zym.NonlinearNetlist()
    src = net.node("src")
    out = net.node("out")
    net.add_vsrc_pulse(src, 0, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0)
    net.add_inductor(src, out, l)
    net.add_resistor(out, 0, r)
    net.add_capacitor(out, 0, c)
    plan = net.compile_transient_plan(method="bdf2", ic="zero")
    assert plan.num_inductors == 1
    branch = plan.unknowns - 1
    t_stop = 4 * 2 * np.pi / np.sqrt(1.0 / (l * c) - (1.0 / (2.0 * r * c)) ** 2)
    n_steps = 5000
    out_buf = np.zeros(2 * (n_steps + 1), dtype=np.float64)
    plan.solve_fixed_step_into(np.zeros(0), t_stop, n_steps, [out - 1, branch], out_buf, n_corners=1)
    times = np.linspace(0.0, t_stop, n_steps + 1)
    alpha = 1.0 / (2.0 * r * c)
    omega0 = 1.0 / np.sqrt(l * c)
    omega_d = np.sqrt(omega0**2 - alpha**2)
    exact_v = 1.0 - np.exp(-alpha * times) * (
        np.cos(omega_d * times) + alpha / omega_d * np.sin(omega_d * times)
    )
    exact_i = c * np.exp(-alpha * times) * (omega0**2 / omega_d) * np.sin(omega_d * times) + exact_v / r
    stride = n_steps + 1
    assert np.max(np.abs(out_buf[:stride] - exact_v)) < 5e-5
    assert np.max(np.abs(out_buf[stride:] - exact_i)) < 5e-5
