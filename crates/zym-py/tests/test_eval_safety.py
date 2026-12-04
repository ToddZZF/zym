"""Anti-aliasing, alignment, shape and SweepSession lifecycle torture tests.

Every failure mode here must raise ``ValueError`` *before* the engine touches
the memory: the kernels receive raw pointers, so a missed check would be
undefined behaviour rather than a wrong answer.
"""

import numpy as np
import pytest

import zym


def real_program():
    """One output, one variable, two parameters."""
    s, a, b = zym.symbols("s a b")
    return zym.compile([s * a + b], vars=[s], params=[a, b])


def two_output_program():
    s, a, b = zym.symbols("s a b")
    return zym.compile([s * a + b, s - a], vars=[s], params=[a, b])


def two_var_program():
    x, y = zym.symbols("x y")
    return zym.compile([x * y], vars=[x, y])


def complex_program():
    s, r, c = zym.symbols("s r c")
    return zym.compile([1 / (1 + s * c * r)], vars=[s], params=[r, c])


# ----------------------------------------------------------------------
# Byte-range disjointness
# ----------------------------------------------------------------------

def test_output_partially_overlapping_input_is_rejected():
    prog = real_program()
    buf = np.zeros(16)
    params = [2.0, 3.0]
    # out = buf[:-1], in = buf[1:]  (the classic off-by-one overlap)
    with pytest.raises(ValueError, match="overlaps"):
        prog.eval_into([buf[1:]], buf[:-1], params=params)
    # ... and the mirror image.
    with pytest.raises(ValueError, match="overlaps"):
        prog.eval_into([buf[:-1]], buf[1:], params=params)
    # Identical ranges are also rejected.
    with pytest.raises(ValueError, match="overlaps"):
        prog.eval_into([buf], buf, params=params)
    # A one-element overlap between a 2-D output row and an input is caught.
    big = np.zeros(64)
    two = two_output_program()
    with pytest.raises(ValueError, match="overlaps"):
        two.eval_into([big[:16]], big[:32].reshape(2, 16), params=params)


def test_adjacent_buffers_are_allowed():
    prog = real_program()
    buf = np.zeros(32)
    ins = buf[:16]
    ins[:] = np.arange(16)
    out = buf[16:]  # exactly adjacent, no overlap
    prog.eval_into([ins], out, params=[2.0, 3.0])
    assert np.allclose(out, ins * 2.0 + 3.0)


def test_overlapping_outputs_are_rejected_in_soa():
    prog = complex_program()
    n = 8
    buf = np.zeros(2 * n)
    vars_re = np.zeros(n)
    vars_im = np.linspace(1, 10, n)
    out_re = buf[:n]
    out_im = buf[n - 1 : 2 * n - 1]  # overlaps out_re by one element
    with pytest.raises(ValueError, match="overlaps"):
        prog.eval_complex_soa_into([vars_re], [vars_im], out_re, out_im, params=[1.0, 1.0])


def test_overlapping_2d_rows_are_rejected():
    prog = two_output_program()
    n = 8
    out = np.zeros((3, n))
    vars_re = np.zeros(n)
    # Two (2, n) output views that share row 1.
    with pytest.raises(ValueError, match="overlaps"):
        prog.eval_complex_soa_into(
            [vars_re], [vars_re], out[:2], out[1:], params=[1.0, 1.0]
        )


def test_identical_readonly_inputs_are_allowed():
    prog = two_var_program()
    x = np.linspace(1.0, 4.0, 8)
    out = np.zeros(8)
    prog.eval_into([x, x], out)
    assert np.allclose(out, x * x)
    # A read-only input is fine too.
    x.flags.writeable = False
    prog.eval_into([x, x], out)
    assert np.allclose(out, x * x)


# ----------------------------------------------------------------------
# Alignment, format, contiguity, shape
# ----------------------------------------------------------------------

def test_unaligned_memoryview_is_rejected():
    prog = real_program()
    raw = bytearray(100)
    # Byte offset 1 is not 8-byte aligned.
    unaligned = memoryview(raw)[1:81].cast("d")
    assert len(unaligned) == 10
    out = np.zeros(10)
    with pytest.raises(ValueError, match="aligned"):
        prog.eval_into([unaligned], out, params=[1.0, 1.0])
    # An 8-byte aligned byte view of the same length is accepted.
    aligned = memoryview(raw)[8:88].cast("d")
    prog.eval_into([aligned], out, params=[2.0, 3.0])
    assert np.allclose(out, 3.0)


def test_readonly_output_is_rejected():
    prog = real_program()
    out = np.zeros(8)
    out.flags.writeable = False
    with pytest.raises(ValueError, match="read-only"):
        prog.eval_into([np.zeros(8)], out, params=[1.0, 1.0])


def test_strided_views_are_rejected():
    prog = real_program()
    src = np.zeros(16)
    out = np.zeros(8)
    with pytest.raises(ValueError, match="contiguous"):
        prog.eval_into([src[::2]], out, params=[1.0, 1.0])
    with pytest.raises(ValueError, match="contiguous"):
        prog.eval_into([src[:8]], out[::2], params=[1.0, 1.0])


def test_fortran_order_output_is_rejected():
    prog = two_output_program()
    n = 8
    # A (2, n) Fortran-order array is not C-contiguous.
    out = np.zeros((2, n), order="F")
    assert not out.flags["C_CONTIGUOUS"]
    with pytest.raises(ValueError, match="contiguous"):
        prog.eval_complex_soa_into(
            [np.zeros(n)], [np.ones(n)], out, np.zeros((2, n)), params=[1.0, 1.0]
        )


def test_wrong_dtype_is_rejected():
    prog = real_program()
    out = np.zeros(8)
    with pytest.raises(ValueError, match="format"):
        prog.eval_into([np.zeros(8, dtype=np.float32)], out, params=[1.0, 1.0])
    with pytest.raises(ValueError, match="format"):
        prog.eval_into([np.zeros(8, dtype=np.int64)], out, params=[1.0, 1.0])
    with pytest.raises(ValueError, match="float64"):
        prog.eval_into([np.zeros(8)], np.zeros(8, dtype=np.complex128), params=[1.0, 1.0])
    cx = complex_program()
    with pytest.raises(ValueError, match="complex128"):
        cx.eval_complex_into([np.zeros(8)], np.zeros(8, dtype=np.float64), params=[1.0, 1.0])


def test_shape_and_length_mismatches():
    prog = real_program()
    with pytest.raises(ValueError, match="expected 1 input"):
        prog.eval_into([np.zeros(8), np.zeros(8)], np.zeros(8), params=[1.0, 1.0])
    with pytest.raises(ValueError, match="points"):
        prog.eval_into([np.zeros(8)], np.zeros(9), params=[1.0, 1.0])
    with pytest.raises(ValueError, match="params"):
        prog.eval_into([np.zeros(8)], np.zeros(8), params=[1.0])
    # A 1-D output is only valid for a single-output programme.
    two = two_output_program()
    with pytest.raises(ValueError, match="1-D output"):
        two.eval_into([np.zeros(8)], np.zeros(8), params=[1.0, 1.0])
    with pytest.raises(ValueError, match="row"):
        two.eval_into([np.zeros(8)], np.zeros((3, 8)), params=[1.0, 1.0])


def test_empty_batches_are_noops():
    prog = real_program()
    empty = np.zeros(0)
    prog.eval_into([empty], empty, params=[1.0, 2.0])
    two = two_output_program()
    out2 = np.zeros((2, 0))
    two.eval_into([empty], out2, params=[1.0, 2.0])
    cx = complex_program()
    cx.eval_complex_into(
        [np.zeros(0, dtype=np.complex128)], np.zeros(0, dtype=np.complex128), params=[1.0, 2.0]
    )
    assert prog.eval_real([empty], params=[1.0, 2.0]).shape == (0,)


# ----------------------------------------------------------------------
# SweepSession lifecycle
# ----------------------------------------------------------------------

def test_session_rejects_overlap_at_bind_time():
    prog = real_program()
    buf = np.zeros(16)
    with pytest.raises(ValueError, match="overlaps"):
        prog.create_real_session([buf[1:]], buf[:-1])
    with pytest.raises(ValueError, match="overlaps"):
        prog.create_real_session([buf], buf)


def test_session_closed_state():
    prog = real_program()
    n = 8
    ins = np.linspace(0, 1, n)
    out = np.zeros(n)
    sess = prog.create_real_session([ins], out)
    sess.run_params([2.0, 3.0])
    assert not sess.closed
    assert sess.num_points == n
    sess.close()
    assert sess.closed
    with pytest.raises(ValueError, match="closed"):
        sess.run_params([2.0, 3.0])
    sess.close()  # idempotent
    # Context-manager form closes on exit.
    with prog.create_real_session([ins], out) as ctx_sess:
        ctx_sess.run_params([1.0, 1.0])
    assert ctx_sess.closed


def test_params_may_alias_the_output_buffer():
    """`run_params(out[:2])`: the copy happens before the kernel writes."""
    prog = real_program()
    n = 8
    ins = np.linspace(1.0, 2.0, n)
    out = np.zeros(n)
    with prog.create_real_session([ins], out) as sess:
        params = out[:2]  # view into the output buffer itself
        params[0] = 2.0
        params[1] = 5.0
        sess.run_params(params)
    assert np.allclose(out, ins * 2.0 + 5.0)


def test_thousand_parameter_updates_match_fresh_calls():
    prog = complex_program()
    n = 512
    s = np.zeros(n, dtype=np.complex128)
    s.imag = np.linspace(1.0, 1e4, n)
    out = np.zeros((1, n), dtype=np.complex128)
    with prog.create_complex_session([s], out) as sess:
        for i in range(1000):
            sess.run_params([10.0 + i, 1e-9 * (1 + (i % 7))])
        last = [10.0 + 999, 1e-9 * (1 + (999 % 7))]
    # A fresh `eval_complex_into` with the last parameter vector must agree
    # bit for bit with the 1000th in-place update.
    fresh = np.zeros(n, dtype=np.complex128)
    prog.eval_complex_into([s], fresh, params=last)
    assert np.array_equal(out[0], fresh)


def test_session_soa_params_im():
    prog = complex_program()
    n = 64
    re = np.zeros(n)
    im = np.linspace(1, 100, n)
    out_re = np.zeros(n)
    out_im = np.zeros(n)
    with prog.create_complex_soa_session([re], [im], out_re, out_im) as sess:
        sess.run_params([2.0, 3.0], params_im=[0.0, 0.0])
        ref_re = np.zeros(n)
        ref_im = np.zeros(n)
        prog.eval_complex_soa_into(
            [re], [im], ref_re, ref_im, params=[2.0, 3.0], params_im=[0.0, 0.0]
        )
        assert np.array_equal(out_re, ref_re)
        assert np.array_equal(out_im, ref_im)
        with pytest.raises(ValueError, match="params"):
            sess.run_params([2.0, 3.0], params_im=[0.0])


def test_session_requires_matching_params_count():
    prog = real_program()
    out = np.zeros(4)
    with prog.create_real_session([np.zeros(4)], out) as sess:
        with pytest.raises(ValueError, match="params"):
            sess.run_params([1.0])
        with pytest.raises(ValueError, match="params"):
            sess.run_params(None)


# ----------------------------------------------------------------------
# P0-10: exported memory may be moved by the exporter between runs
# ----------------------------------------------------------------------

def test_session_rejects_resized_output_instead_of_using_stale_pointer():
    """Exact audit reproducer: resize after bind must not write stale memory."""
    prog = real_program()
    n = 32
    ins = np.linspace(0.0, 1.0, n)
    out = np.zeros(n)
    with prog.create_real_session([ins], out) as sess:
        sess.run_params([2.0, 3.0])
        assert np.allclose(out, ins * 2.0 + 3.0)

        # `refcheck=False` frees/moves the old data even though the array was
        # previously exported. No `Py_buffer` is held between runs, so this
        # succeeds; the next run must re-acquire the new pointer or reject.
        out.resize((2 * n,), refcheck=False)
        with pytest.raises(ValueError, match="points"):
            sess.run_params([2.0, 3.0])

        # A consistent shape again is evaluated through the (possibly new)
        # pointer without any stale-span write.
        out.resize((n,), refcheck=False)
        out[:] = 0.0
        sess.run_params([2.0, 3.0])
        assert np.allclose(out, ins * 2.0 + 3.0)


def test_session_rejects_resized_input():
    prog = real_program()
    n = 16
    # `np.linspace` may return a non-owning array in newer NumPy versions.
    ins = np.array(np.linspace(0.0, 1.0, n))
    assert ins.flags.owndata
    out = np.zeros(n)
    with prog.create_real_session([ins], out) as sess:
        sess.run_params([2.0, 3.0])
        ins.resize((2 * n,), refcheck=False)
        with pytest.raises(ValueError, match="points"):
            sess.run_params([2.0, 3.0])
        # Restoring the shape makes the session usable again.
        ins.resize((n,), refcheck=False)
        sess.run_params([2.0, 3.0])
        assert np.allclose(out, ins * 2.0 + 3.0)


def test_session_rejects_moved_output_shape_in_complex_sweep():
    prog = complex_program()
    n = 8
    s = np.zeros(n, dtype=np.complex128)
    s.imag = np.linspace(1.0, 10.0, n)
    out = np.zeros((1, n), dtype=np.complex128)
    with prog.create_complex_session([s], out) as sess:
        sess.run_params([2.0, 3.0])
        out.resize((2 * n,), refcheck=False)
        with pytest.raises(ValueError, match="points"):
            sess.run_params([2.0, 3.0])


# ----------------------------------------------------------------------
# P1-7 / P1-14: generators are consumed once and bounded
# ----------------------------------------------------------------------

import itertools


def test_eval_accepts_generator_inputs():
    prog = real_program()
    ins = np.arange(8.0) + 1.0
    out = prog.eval_real(iter([ins]), params=[2.0, 3.0])
    assert np.allclose(out, ins * 2.0 + 3.0)

    cx = complex_program()
    s = np.zeros(8, dtype=np.complex128)
    s.imag = np.linspace(1.0, 10.0, 8)
    got = cx.eval_complex(iter([s]), params=[2.0, 3.0])
    assert np.all(np.isfinite(got.view(np.float64)))


def test_unbounded_params_iterator_is_rejected():
    prog = real_program()
    with pytest.raises(ValueError, match="params"):
        prog.eval_into([np.zeros(4)], np.zeros(4), params=itertools.repeat(1.0))
    with prog.create_real_session([np.zeros(4)], np.zeros(4)) as sess:
        with pytest.raises(ValueError, match="params"):
            sess.run_params(itertools.repeat(1.0))


def test_unbounded_buffer_iterator_is_rejected():
    prog = real_program()
    with pytest.raises(ValueError, match="buffer"):
        prog.eval_into(itertools.repeat(np.zeros(4)), np.zeros(4), params=[1.0, 2.0])
