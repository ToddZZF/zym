"""Circuit API: native parallel nodes, folding, expansion, differentiation and
circuit-aware parsing/formatting.

The algebraic identities are verified numerically through the compiled
spin-pool kernels, so they do not depend on how far the simplifier normalises.
"""

import numpy as np
import pytest

import zym


def test_parallel_constructor_and_operator():
    r1, r2, r3 = zym.symbols("R_1 R_2 R_3")
    p = zym.parallel(r1, r2)
    assert p == r1.parallel(r2)
    assert zym.parallel(r1, r2, r3) == r1.parallel(r2, r3)
    assert zym.parse("parallel(R_1, R_2)") == p
    # The expanded form is 1/(1/R1 + 1/R2).
    assert p.expand_parallel() == zym.parse("1/(1/R_1 + 1/R_2)")
    with pytest.raises(ValueError):
        zym.parallel()


def test_circuit_parse_and_format():
    r1, r2 = zym.symbols("R_1 R_2")
    p = zym.parse("R_1 || R_2", circuit=True)
    assert p == zym.parallel(r1, r2)
    text = p.to_infix(circuit=True)
    assert " || " in text
    assert zym.parse(text, circuit=True) == p
    assert "parallel" in p.to_infix()
    assert "\\parallel" in p.to_latex()


def test_fold_and_expand_parallel_numeric():
    r1, r2, r3 = zym.symbols("R_1 R_2 R_3")
    nested = zym.parallel(zym.parallel(r1, r2), r3)
    folded = nested.fold_parallel()
    assert folded == zym.parallel(r1, r2, r3)
    expanded = folded.expand_parallel()
    assert expanded == zym.parse("1/(1/R_1 + 1/R_2 + 1/R_3)")
    assert folded.expand_parallel(cancel=True) is not None

    # Numeric contract: all three forms agree with 1/(1/a + 1/b + 1/c).
    prog = zym.compile([nested, folded, expanded], vars=[r1], params=[r2, r3])
    xs = np.linspace(1.0, 10.0, 32)
    outs = [np.zeros(32) for _ in range(3)]
    prog.eval_into([xs], outs, params=[2.0, 3.0])
    ref = 1.0 / (1.0 / xs + 1.0 / 2.0 + 1.0 / 3.0)
    for out in outs:
        assert np.allclose(out, ref, rtol=1e-13)


def test_diff_through_parallel_numeric():
    r1, r2 = zym.symbols("R_1 R_2")
    p = zym.parallel(r1, r2)
    d = p.diff(r1)
    assert d is not None
    # d/dR1 (R1 R2 / (R1 + R2)) = R2^2 / (R1 + R2)^2, checked numerically.
    prog = zym.compile([p, d], vars=[r1], params=[r2])
    xs = np.linspace(0.5, 8.0, 64)
    val = np.zeros(64)
    der = np.zeros(64)
    prog.eval_into([xs], [val, der], params=[2.5])
    assert np.allclose(val, xs * 2.5 / (xs + 2.5), rtol=1e-13)
    assert np.allclose(der, 2.5**2 / (xs + 2.5) ** 2, rtol=1e-12)


def test_circuit_workflow_to_compiled_program():
    s, R1, R2, C, gm = zym.symbols("s R_1 R_2 C gm")
    H = zym.parse("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 * R_2)", circuit=True)
    H = H.fold_parallel()
    latex = H._repr_latex_()
    assert latex.startswith("$") and latex.endswith("$")
    prog = zym.compile([H, H.diff(R1), H.diff(C)], vars=[s], params=[R1, R2, C, gm])
    assert prog.num_outputs == 3
    assert prog.num_vars == 1
    assert prog.num_params == 4
    assert prog.has_params
    # The fused programme is smaller than three separate compilations.
    alone = sum(
        zym.compile([out], vars=[s], params=[R1, R2, C, gm]).num_instructions
        for out in (H, H.diff(R1), H.diff(C))
    )
    assert prog.num_instructions < alone

    n = 100_000
    w = np.zeros(n, dtype=np.complex128)
    w.imag = 2 * np.pi * np.logspace(0, 6, n)
    out = np.zeros((3, n), dtype=np.complex128)
    p = [1e-3, 1e3, 1e-9, 2e-3]
    prog.eval_complex_into([w], out, params=p)

    r1, r2, c, gm_v = p
    sv = 1j * w.imag
    ref = gm_v * r1 * r2 / (r1 + r2 + sv * c * r1 * r2)
    rel = np.max(np.abs(out[0] - ref) / np.maximum(np.abs(ref), 1e-300))
    assert rel < 1e-13, rel
    # Finite-difference check of dH/dR1.
    h = 1e-6 * r1
    ref_plus = gm_v * (r1 + h) * r2 / ((r1 + h) + r2 + sv * c * (r1 + h) * r2)
    ref_minus = gm_v * (r1 - h) * r2 / ((r1 - h) + r2 + sv * c * (r1 - h) * r2)
    numeric = (ref_plus - ref_minus) / (2 * h)
    scale = np.maximum(np.abs(numeric), 1e-30)
    assert np.max(np.abs(out[1] - numeric) / scale) < 1e-5


def test_wgsl_emission():
    s, R1, C = zym.symbols("s R_1 C")
    H = zym.parse("1/(1 + s*C*R_1)")
    prog = zym.compile([H, H.diff(C)], vars=[s], params=[R1, C])
    src = prog.emit_wgsl("f32")
    assert "workgroup_size" in src
    assert "@binding(3)" in src and "param_vals" in src
    assert "outputs[1u * n + p]" in src
    assert "array<f32>" in prog.emit_wgsl("f32")
    assert "array<f64>" in prog.emit_wgsl("f64")
    with pytest.raises(ValueError):
        prog.emit_wgsl("f128")
