"""`zym.sympy_bridge` and the SymPy comparators: lazy imports, round-trips,
verification tiers and benchmark workloads.
"""

import math
import os
import subprocess
import sys

import pytest

import zym
import zym.sympy_compat as sp


def test_import_does_not_load_sympy():
    code = (
        "import sys\n"
        "import zym\n"
        "assert 'sympy' not in sys.modules, sorted(\n"
        "    name for name in sys.modules if 'sympy' in name\n"
        ")\n"
        "import zym.sympy_compat as sp\n"
        "assert 'sympy' not in sys.modules, sorted(\n"
        "    name for name in sys.modules if 'sympy' in name\n"
        ")\n"
    )
    env = os.environ.copy()
    env["PYTHONPATH"] = os.pathsep.join(sys.path)
    subprocess.run([sys.executable, "-c", code], check=True, env=env)


def test_bidirectional_round_trip():
    x, y = zym.symbols("rt_x rt_y")
    k = zym.symbols("rt_k")
    cases = [
        sp.Integer(10**50 + 7),
        sp.Rational(22, 7),
        sp.Float(0.125),
        x,
        sp.sin(x),
        sp.exp(x) * sp.log(y),
        sp.sqrt(x + 1),
        sp.Abs(x),
        sp.sinh(x) + sp.cosh(x) - sp.tanh(x),
        sp.pi,
        sp.E,
        sp.I,
        sp.oo,
        sp.neg_oo,
        sp.nan,
        sp.Eq(x, y + 1),
        x**3 + 2 * x * y + 1,
        sp.Function("rt_f")(x, y),
        zym.Integral(x**2, x),
        zym.Integral(x**2, x, 0, 1),
        zym.Limit(sp.sin(x) / x, x, 0, "+"),
        zym.Limit(sp.sin(x) / x, x, 0, "-"),
        zym.Sum(k, k, 1, 10),
        zym.Product(k, k, 1, 4),
        zym.Order(x**4),
    ]
    for expression in cases:
        converted = zym.to_sympy(expression)
        restored = zym.from_sympy(converted)
        assert restored == expression, (expression, converted, restored)
        if expression.op_kind == "Limit":
            assert restored.limit_dir == expression.limit_dir

    # Matrices convert element-wise in both directions.
    matrix = zym.Matrix([[x, 1], [sp.sin(y), 0]])
    assert zym.from_sympy(zym.to_sympy(matrix)) == matrix


def test_parallel_round_trip_both_modes():
    x, y = zym.symbols("par_rt_x par_rt_y")
    parallel = zym.parallel(x, y)

    expanded = zym.to_sympy(parallel)  # expand_parallel=True (default)
    assert zym.from_sympy(expanded) == parallel.expand_parallel(cancel=True)

    raw = zym.to_sympy(parallel, expand_parallel=False)
    assert not raw.has(sp.parallel)
    assert zym.from_sympy(raw) == parallel
    assert zym.from_sympy(raw).is_Parallel


def test_from_sympy_into_isolated_context():
    import sympy as real

    context = zym.Context()
    sx = real.Symbol("ctx_x")
    converted = zym.from_sympy(sx**2 + 1, ctx=context)
    # Same context: combining with a context symbol works ...
    assert (converted + context.symbol("ctx_y")) is not None
    # ... while a default-context symbol is rejected.
    with pytest.raises(ValueError):
        _ = converted + zym.symbols("other_ctx_z")


def test_verify_exact_numeric_and_negative():
    import sympy as real

    x = zym.symbols("verify_x")
    sx = real.Symbol("verify_x")

    exact = zym.verify_with_sympy((x + 1) ** 2, real.expand((sx + 1) ** 2))
    assert exact.equivalent and exact.method == "exact"
    assert exact.max_rel_err == 0.0
    assert bool(exact) is True
    assert "equivalent" in str(exact)

    algebraic = zym.verify_with_sympy((x**2 - 1) / (x - 1), real.cancel((sx**2 - 1) / (sx - 1)))
    assert algebraic.equivalent

    # A transcendental identity that is not structurally equal needs Tier 2.
    numeric = zym.verify_with_sympy(
        zym.sin(2 * x), 2 * real.sin(sx) * real.cos(sx), n_samples=8
    )
    assert numeric.equivalent
    assert numeric.method in ("exact", "numeric")
    assert numeric.max_rel_err < 1e-11

    negative = zym.verify_with_sympy(x + 1, sx + 2)
    assert not negative.equivalent
    assert bool(negative) is False
    assert "NOT equivalent" in str(negative)

    # Matrix comparison.
    matrix_result = zym.verify_with_sympy(
        zym.Matrix([[x, 1], [1, x]]),
        real.Matrix([[sx, 1], [1, sx]]),
    )
    assert matrix_result.equivalent


def test_bench_vs_sympy_bode_workload():
    import numpy as np

    def bode_workload(module):
        s, r1, r2, c, gm = module.symbols("bench_s bench_r1 bench_r2 bench_c bench_gm")
        transfer = gm * r1 * r2 / (r1 + r2 + s * c * r1 * r2)
        func = module.lambdify(
            (s, r1, r2, c, gm),
            [transfer, module.diff(transfer, r1), module.diff(transfer, c)],
        )
        omega = 2 * np.pi * np.logspace(0, 6, 100_000)
        points = np.zeros(omega.size, dtype=np.complex128)
        points.imag = omega
        return np.asarray(func(points, 1e-3, 1e3, 1e-9, 2e-3)[0])

    result = zym.bench_vs_sympy(bode_workload, name="bode-lambdify-100k", repeats=2)
    assert result.name == "bode-lambdify-100k"
    assert result.zym_ms > 0.0 and result.sympy_ms > 0.0
    assert result.speedup > 0.0
    assert result.verified
    assert result.verify_method == "numeric"
    assert "bode-lambdify-100k" in str(result)


def test_bench_vs_sympy_symbolic_eigenvals_workload():
    def linear_workload(module):
        a, b, c, d, e, f = module.symbols(
            "bench_a bench_b bench_c bench_d bench_e bench_f"
        )
        matrix = module.Matrix([[a, b, c], [0, d, e], [0, 0, f]])
        eigenvalues = matrix.eigenvals()
        inverse = matrix.inv()
        return (inverse[0, 0], inverse[1, 1], matrix.det(), len(eigenvalues))

    result = zym.bench_vs_sympy(
        linear_workload, name="eigenvals-inv-3x3", repeats=2
    )
    assert result.verified
    assert result.verify_method in ("exact", "numeric")
    assert result.sympy_ms > 0.0
    assert not math.isnan(result.speedup)
