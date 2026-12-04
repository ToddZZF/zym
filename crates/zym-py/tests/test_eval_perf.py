"""Numerical accuracy against NumPy plus the end-to-end performance report.

Run with ``pytest -s`` to see the timings.
"""

import time

import numpy as np
import pytest

import zym


def rlc_program():
    s, R1, R2, C, gm = zym.symbols("s R_1 R_2 C gm")
    H = zym.parse("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 * R_2)", circuit=True)
    prog = zym.compile([H, H.diff(R1), H.diff(C)], vars=[s], params=[R1, R2, C, gm])
    return prog, (s, R1, R2, C, gm)


def numpy_bode(w, r1, r2, c, gm):
    s = 1j * w
    return gm * r1 * r2 / (r1 + r2 + s * c * r1 * r2)


def test_real_batch_matches_numpy():
    prog = rlc_program()[0]
    n = 4096
    xs = np.linspace(0.5, 20.0, n)
    outs = [np.zeros(n) for _ in range(3)]
    params = [22.0, 470.0, 2.2e-6, 3.0]
    prog.eval_into([xs], outs, params=params)
    r1, r2, c, gm = params
    ref0 = gm * r1 * r2 / (r1 + r2 + xs * c * r1 * r2)
    ref1 = gm * r2 * r2 / (r1 + r2 + xs * c * r1 * r2) ** 2
    assert np.max(np.abs(outs[0] - ref0) / np.maximum(np.abs(ref0), 1e-300)) < 1e-13
    assert np.max(np.abs(outs[1] - ref1) / np.maximum(np.abs(ref1), 1e-300)) < 1e-13
    # Allocating wrapper agrees with the zero-copy path.
    alloc = prog.eval_real([xs], params=params)
    for k in range(3):
        assert np.array_equal(alloc[k], outs[k])


def test_complex128_matches_numpy():
    prog = rlc_program()[0]
    n = 100_000
    w = 2 * np.pi * np.logspace(0, 6, n)
    s = np.zeros(n, dtype=np.complex128)
    s.imag = w
    out = np.zeros((3, n), dtype=np.complex128)
    params = [1e-3, 1e3, 1e-9, 2e-3]
    prog.eval_complex_into([s], out, params=params)
    ref = numpy_bode(w, *params)
    rel = np.max(np.abs(out[0] - ref) / np.maximum(np.abs(ref), 1e-300))
    assert rel < 1e-13, rel
    # dH/dC matches the analytic derivative.
    r1, r2, c, gm = params
    den = r1 + r2 + 1j * w * c * r1 * r2
    dref = -(gm * r1 * r2) * (1j * w * r1 * r2) / den**2
    rel_c = np.max(np.abs(out[2] - dref) / np.maximum(np.abs(dref), 1e-300))
    assert rel_c < 1e-13, rel_c


def test_complex_soa_matches_aos_bit_for_bit():
    prog = rlc_program()[0]
    n = 20_001
    w = 2 * np.pi * np.logspace(0, 5, n)
    s = np.zeros(n, dtype=np.complex128)
    s.imag = w
    params = [4.7, 91.0, 3.3e-7, 1.5]

    aos = np.zeros((3, n), dtype=np.complex128)
    prog.eval_complex_into([s], aos, params=params)

    re = np.zeros(n)
    im = w.copy()
    out_re = np.zeros((3, n))
    out_im = np.zeros((3, n))
    prog.eval_complex_soa_into([re], [im], out_re, out_im, params=params)
    assert np.array_equal(aos.real, out_re)
    assert np.array_equal(aos.imag, out_im)


def test_reports_bode_and_batch_timings(capsys):
    prog, _syms = rlc_program()
    n = 100_000
    w = 2 * np.pi * np.logspace(0, 6, n)
    s = np.zeros(n, dtype=np.complex128)
    s.imag = w
    params = [1e-3, 1e3, 1e-9, 2e-3]
    out = np.zeros((3, n), dtype=np.complex128)

    def best(f, iters=5):
        best_s = float("inf")
        for _ in range(iters):
            t0 = time.perf_counter()
            f()
            best_s = min(best_s, time.perf_counter() - t0)
        return best_s

    t_fresh = best(lambda: prog.eval_complex_into([s], out, params=params))
    t_alloc = best(lambda: prog.eval_complex([s], params=params), iters=3)
    with prog.create_complex_session([s], out) as sess:
        t_bind = best(lambda: sess.run_params(params))

    # NumPy baseline: the same closed-form sweep.
    def numpy_impl():
        r1, r2, c, gm = params
        return numpy_bode(w, r1, r2, c, gm)

    t_numpy = best(numpy_impl)
    ref = numpy_impl()
    assert np.max(np.abs(out[0] - ref) / np.maximum(np.abs(ref), 1e-300)) < 1e-13

    # Batch simplification throughput.
    x, y = zym.symbols("x y")
    exprs = [zym.parse(f"({i}*x + y)^2 - ({i}*x - y)^2") for i in range(10_000)]
    t0 = time.perf_counter()
    zym.simplify_batch(exprs)
    t_batch = time.perf_counter() - t0

    print(
        "\n100k-point fused 3-output complex Bode sweep\n"
        f"  eval_complex_into        {t_fresh * 1e3:8.3f} ms\n"
        f"  eval_complex (alloc)     {t_alloc * 1e3:8.3f} ms\n"
        f"  SweepSession.run_params  {t_bind * 1e3:8.3f} ms\n"
        f"  NumPy closed form        {t_numpy * 1e3:8.3f} ms"
    )
    print(
        f"\nsimplify_batch 10k exprs   {t_batch * 1e3:8.3f} ms"
        f"  ({10_000 / t_batch:,.0f} expr/s)"
    )
    # Loose sanity bounds: the vectorised path must stay in the same order of
    # magnitude as NumPy and the batch API must not be pathological.
    assert t_fresh < t_numpy * 50
    assert t_batch < 60.0
