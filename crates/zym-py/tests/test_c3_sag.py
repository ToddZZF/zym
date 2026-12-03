"""Batch C3: error-bounded SAG and asymptotic dominant-term truncation."""

import cmath

import numpy as np
import pytest

import zym


def log_grid(lo, hi, n):
    return lo * (hi / lo) ** np.linspace(0.0, 1.0, n)


def bode_pair(ctx, h, simplified, s, params, values, omegas):
    program = zym.compile([h, simplified], vars=[s], params=params)
    out = program.eval_complex([1j * omegas], params=values)
    return out[0], out[1]


def worst_bode_error(original, simplified, values):
    mag_o = np.abs(original)
    mag_s = np.abs(simplified)
    db = 20.0 * np.log10(np.maximum(mag_s, 1e-300) / np.maximum(mag_o, 1e-300))
    floor = 1e-6 * mag_o.max()
    phase = np.angle(simplified * np.conj(original))
    deg = np.degrees(np.abs(phase))[mag_o >= floor]
    return float(np.abs(db).max()), float(deg.max() if deg.size else 0.0)


def test_sag_rc_parasitic():
    ctx = zym.Context()
    s, r, c, cp = ctx.symbols("s R C Cp")
    h = 1 / (1 + s * r * c + s**2 * r * r * c * cp)
    omegas = log_grid(2 * np.pi * 10.0, 2 * np.pi * 1e8, 128)
    expr, report = zym.sag_simplify(
        h, s, [r, c, cp], [1e3, 1e-9, 1e-18], omegas
    )
    assert report["dropped_terms"] >= 1
    assert report["kept_terms"] < report["original_terms"]
    assert report["original_ops"] >= report["simplified_ops"]
    assert report["max_mag_err_db"] <= 0.5
    assert report["max_phase_err_deg"] <= 2.0
    assert report["verified_corners"] == 1
    assert report["worst_omega"] >= 0.0

    h0, h1 = bode_pair(ctx, h, expr, s, [r, c, cp], [1e3, 1e-9, 1e-18], omegas)
    db, deg = worst_bode_error(h0, h1, None)
    assert db <= 0.5
    assert deg <= 2.0


def test_sag_multi_corner_and_fold():
    ctx = zym.Context()
    s, r1, r2, cp = ctx.symbols("s R1 R2 Cp")
    h = (r1 * r2) / (r1 + r2 + s * cp * r1 * r2)
    omegas = log_grid(1e2, 1e6, 64)
    nominal = [1e3, 1e3, 1e-15]
    corners = [
        [1.1e3, 0.9e3, 1.1e-15],
        [0.9e3, 1.1e3, 0.9e-15],
    ]
    expr, report = zym.sag_simplify(
        h,
        s,
        [r1, r2, cp],
        nominal,
        omegas,
        extra_corners=corners,
        fold_parallel=True,
    )
    assert report["verified_corners"] == 3
    assert report["dropped_terms"] >= 1
    assert report["max_mag_err_db"] <= 0.5
    assert report["max_phase_err_deg"] <= 2.0
    assert expr.is_Parallel, "fold_parallel must recover R1 || R2"

    plain, _ = zym.sag_simplify(
        h,
        s,
        [r1, r2, cp],
        nominal,
        omegas,
        extra_corners=corners,
        fold_parallel=False,
    )
    assert not plain.is_Parallel

    # Folded and unfolded forms have identical Bode responses.
    h0, h1 = bode_pair(ctx, plain, expr, s, [r1, r2, cp], nominal, omegas)
    db, deg = worst_bode_error(h0, h1, None)
    assert db < 1e-9
    assert deg < 1e-9


def common_source(ctx):
    names = ["R_s", "g_m", "r_o", "R_L", "C_gd", "C_gs", "C_L"]
    values = [1e2, 2e-3, 5e4, 2e3, 1e-14, 1e-13, 1e-12]
    syms = ctx.symbols(" ".join(names))
    rs, gm, ro, rl, cgd, cgs, cl = syms
    s = ctx.symbol("s")
    net = zym.Netlist(ctx)
    vin = net.node("vin")
    g = net.node("g")
    d = net.node("d")
    net.add_vsrc(vin, 0, 1)
    net.add_resistor(vin, g, rs)
    net.add_resistor(d, 0, ro)
    net.add_resistor(d, 0, rl)
    net.add_vccs(d, 0, g, 0, gm)
    net.add_capacitor(g, d, cgd)
    net.add_capacitor(g, 0, cgs)
    net.add_capacitor(d, 0, cl)
    guarded = net.solve_symbolic_guarded(d, 0, s)
    assert guarded is not None
    return s, guarded[0], syms, values


def test_sag_common_source_mosfet():
    ctx = zym.Context()
    s, h, syms, values = common_source(ctx)
    omegas = log_grid(2 * np.pi * 10.0, 2 * np.pi * 1e8, 256)
    expr, report = zym.sag_simplify(h, s, syms, values, omegas)
    assert report["kept_terms"] < report["original_terms"]
    assert report["max_mag_err_db"] <= 0.5
    assert report["max_phase_err_deg"] <= 2.0
    assert report["verified_corners"] == 1

    h0, h1 = bode_pair(ctx, h, expr, s, syms, values, omegas)
    db, deg = worst_bode_error(h0, h1, None)
    assert db <= 0.5
    assert deg <= 2.0

    # Eight PVT corners are certified simultaneously.
    corners = []
    for k in range(8):
        factor = 0.8 + 0.4 * ((k * 37) % 17) / 16.0
        corners.append([v * factor for v in values])
    _, report = zym.sag_simplify(
        h, s, syms, values, omegas, extra_corners=corners
    )
    assert report["verified_corners"] == 9
    assert report["max_mag_err_db"] <= 0.5
    assert report["max_phase_err_deg"] <= 2.0


def test_asymptotic_finite_gain_opamp():
    ctx = zym.Context()
    a0, rf, rin = ctx.symbols("A_0 R_f R_in")
    h = (-rf / rin) * a0 / (a0 + 1 + rf / rin)

    leading = zym.asymptotic_dominant(h, {a0: -1})
    value = complex(leading.subs([(rf, 1000), (rin, 1000)]))
    assert abs(value - (-1.0)) < 1e-12

    first = zym.asymptotic_dominant(h, [(a0, -1)], order_keep=1)
    got = complex(first.subs([(a0, 1e6), (rf, 1e3), (rin, 1e3)]))
    want = -1e6 / (1e6 + 1.0 + 1.0)
    assert abs(got - want) < 1e-12

    # order_keep=0 folds back into the intuitive closed form.
    plain = zym.asymptotic_dominant(h, {a0: -1}, fold_parallel=False)
    assert complex(plain.subs([(rf, 2000), (rin, 1000)])) == pytest.approx(
        -2.0, abs=1e-12
    )


def test_asymptotic_rlc_parasitic():
    ctx = zym.Context()
    s, r, l, c, lp, cp = ctx.symbols("s R L C Lp Cp")
    ideal = 1 + s * r * c + s**2 * l * c
    h = 1 / (ideal + s**3 * lp * l * cp * c)
    leading = zym.asymptotic_dominant(h, {lp: 1, cp: 1})
    expected = 1 / ideal
    h0, h1 = bode_pair(
        ctx,
        expected,
        leading,
        s,
        [r, l, c],
        [10.0, 1e-3, 1e-6],
        log_grid(1e2, 1e7, 32),
    )
    assert np.allclose(h0, h1, rtol=1e-12, atol=1e-15)

    corrected = zym.asymptotic_dominant(h, {lp: 1, cp: 1}, order_keep=3)
    h0, h1 = bode_pair(
        ctx,
        h,
        corrected,
        s,
        [r, l, c, lp, cp],
        [10.0, 1e-3, 1e-6, 1e-9, 1e-12],
        log_grid(1e2, 1e7, 32),
    )
    assert np.allclose(h0, h1, rtol=1e-12, atol=1e-15)


def test_sag_rejects_foreign_context():
    ctx = zym.Context()
    other = zym.Context()
    s, r = ctx.symbols("s R")
    s2 = other.symbol("s")
    h = 1 / (1 + s * r)
    with pytest.raises(ValueError):
        zym.sag_simplify(h, s2, [r], [1.0], np.array([1.0, 2.0]))
