"""Correctness cross-checking and benchmarking against SymPy.

Both helpers import ``sympy`` lazily, so importing :mod:`zym` stays free of it.

* :func:`verify_with_sympy` first tries an exact algebraic comparison (importing
  the SymPy expression into an isolated context and cancelling the residual with
  Zym's GCD) and only falls back to deterministic complex-point sampling for
  transcendental identities.
* :func:`bench_vs_sympy` times a workload written once against both libraries.

Results are dataclasses with a readable ``__str__``.
"""

from __future__ import annotations

import cmath
import math
import random
import time
from dataclasses import dataclass
from typing import Any, Callable, Optional


def _core():
    from . import _zym

    return _zym


def _sympy():
    import sympy

    return sympy


@dataclass
class VerifyResult:
    """Outcome of :func:`verify_with_sympy`."""

    equivalent: bool
    method: str
    max_rel_err: float

    def __bool__(self) -> bool:
        return self.equivalent

    def __str__(self) -> str:
        state = "equivalent" if self.equivalent else "NOT equivalent"
        return (
            f"{state} (method={self.method}, "
            f"max_rel_err={self.max_rel_err:.3e})"
        )


@dataclass
class BenchResult:
    """Outcome of :func:`bench_vs_sympy`."""

    name: str
    zym_ms: float
    sympy_ms: float
    speedup: float
    verified: bool
    verify_method: str

    def __str__(self) -> str:
        mark = "verified" if self.verified else "unverified"
        return (
            f"{self.name}: zym {self.zym_ms:.3f} ms vs "
            f"sympy {self.sympy_ms:.3f} ms "
            f"({self.speedup:.2f}x, {mark}"
            f"{'' if not self.verified else ' via ' + self.verify_method})"
        )


def _contains_parallel(expr) -> bool:
    stack = [expr]
    while stack:
        node = stack.pop()
        if node.op_kind == "Parallel":
            return True
        stack.extend(node.args)
    return False


def _exact_matches(zym_expr) -> bool:
    """True when the residual has been cancelled to the canonical zero node."""
    return zym_expr.is_Zero


def _verify_numeric(
    zym_expr,
    sympy_expr,
    *,
    n_samples: int,
    rtol: float,
    atol: float,
) -> tuple[bool, float]:
    core = _core()
    free = list(zym_expr.free_symbols())
    if not free:
        zym_value = complex(zym_expr)
        sympy_value = complex(sympy_expr.evalf())
        if cmath.isnan(sympy_value) or cmath.isnan(zym_value):
            ok = cmath.isnan(zym_value) and cmath.isnan(sympy_value)
            return ok, (0.0 if ok else math.inf)
        if cmath.isinf(sympy_value) or cmath.isinf(zym_value):
            return zym_value == sympy_value, 0.0
        err = abs(zym_value - sympy_value) / max(abs(sympy_value), atol)
        return abs(zym_value - sympy_value) <= atol + rtol * abs(sympy_value), err

    try:
        import numpy as np
    except ImportError as exc:  # pragma: no cover - environment specific
        raise ImportError("verify_with_sympy() needs NumPy") from exc

    rng = random.Random(0)
    points = []
    for _ in range(max(1, n_samples)):
        radius = 0.5 + 0.9 * rng.random()
        # Off the real axis keeps us away from poles and branch cuts.
        theta = 0.2 + 2.7 * rng.random()
        points.append(
            complex(radius * math.cos(theta), radius * math.sin(theta))
        )
    samples = np.asarray(points, dtype=np.complex128)

    from .sympy_bridge import to_sympy

    try:
        program = core.compile([zym_expr], vars=free, params=[])
        values = program.eval_complex([samples])
        if isinstance(values, tuple):
            values = values[0]
        values = np.asarray(values, dtype=np.complex128)
    except Exception:
        return False, math.inf

    sym_vars = [to_sympy(v) for v in free]
    try:
        func = _sympy().lambdify(sym_vars, sympy_expr, "numpy")
        reference = func(*[samples for _ in sym_vars])
        reference = np.asarray(reference, dtype=np.complex128)
        if reference.shape != values.shape:
            reference = np.broadcast_to(reference, values.shape)
    except Exception:
        # Fall back to per-point symbolic substitution.
        try:
            reference = np.asarray(
                [
                    complex(
                        sympy_expr.subs(
                            {
                                var: complex(point)
                                for var in sym_vars
                            }
                        ).evalf()
                    )
                    for point in points
                ],
                dtype=np.complex128,
            )
        except Exception:
            return False, math.inf

    ok = True
    worst = 0.0
    for zym_value, sympy_value in zip(values, reference):
        zym_value = complex(zym_value)
        sympy_value = complex(sympy_value)
        if not (cmath.isfinite(zym_value) and cmath.isfinite(sympy_value)):
            if cmath.isnan(zym_value) and cmath.isnan(sympy_value):
                continue
            if zym_value == sympy_value:
                continue
            ok = False
            worst = math.inf
            continue
        err = abs(zym_value - sympy_value) / max(abs(sympy_value), atol)
        worst = max(worst, err)
        if abs(zym_value - sympy_value) > atol + rtol * abs(sympy_value):
            ok = False
    return ok, worst


def verify_with_sympy(
    zym_expr,
    sympy_expr,
    *,
    n_samples: int = 16,
    rtol: float = 1e-11,
    atol: float = 1e-12,
) -> VerifyResult:
    """Checks that a Zym expression equals a SymPy expression.

    Tier 1 imports ``sympy_expr`` into an isolated :class:`zym.Context` and
    compares the AST exactly, then cancels ``expand_parallel(a - b)`` with Zym's
    exact GCD. Tier 2 samples deterministic complex points off the real axis and
    compares numerical values with ``rtol`` / ``atol``.
    """
    core = _core()
    sympy = _sympy()
    from .sympy_bridge import from_sympy

    if isinstance(zym_expr, core.Matrix):
        if not isinstance(sympy_expr, sympy.MatrixBase):
            return VerifyResult(False, "exact", math.inf)
        if zym_expr.shape != sympy_expr.shape:
            return VerifyResult(False, "exact", math.inf)
        worst = 0.0
        ok = True
        methods = set()
        rows, cols = zym_expr.shape
        for row in range(rows):
            for col in range(cols):
                result = verify_with_sympy(
                    zym_expr[row, col],
                    sympy_expr[row, col],
                    n_samples=n_samples,
                    rtol=rtol,
                    atol=atol,
                )
                ok = ok and result.equivalent
                worst = max(worst, result.max_rel_err)
                methods.add(result.method)
        return VerifyResult(ok, "exact" if methods == {"exact"} else "numeric", worst)

    if not isinstance(zym_expr, core.Expr) or not isinstance(sympy_expr, sympy.Basic):
        raise TypeError(
            "verify_with_sympy() expects (zym.Expr, sympy expression)"
        )

    context = core.Context()
    imported_zym = context.import_expr(zym_expr)
    imported_sympy = from_sympy(sympy_expr, ctx=context)

    if imported_zym == imported_sympy:
        return VerifyResult(True, "exact", 0.0)
    residual = imported_zym - imported_sympy
    if _contains_parallel(residual):
        residual = residual.expand_parallel()
    residual = residual.expand().cancel()
    if _exact_matches(residual):
        return VerifyResult(True, "exact", 0.0)

    ok, worst = _verify_numeric(
        imported_zym,
        sympy_expr,
        n_samples=n_samples,
        rtol=rtol,
        atol=atol,
    )
    return VerifyResult(ok, "numeric", worst)


def _verify_results(zym_result: Any, sympy_result: Any) -> tuple[bool, str]:
    """Compares the objects returned by a :func:`bench_vs_sympy` workload."""
    core = _core()
    sympy = _sympy()
    if isinstance(zym_result, core.Expr) and isinstance(sympy_result, sympy.Basic):
        result = verify_with_sympy(zym_result, sympy_result)
        return result.equivalent, result.method
    if isinstance(zym_result, core.Matrix) and isinstance(
        sympy_result, sympy.MatrixBase
    ):
        result = verify_with_sympy(zym_result, sympy_result)
        return result.equivalent, result.method
    try:
        import numpy as np
    except ImportError:  # pragma: no cover
        np = None
    if np is not None:
        if isinstance(zym_result, np.ndarray) or isinstance(sympy_result, np.ndarray):
            left = np.asarray(zym_result, dtype=np.complex128)
            right = np.asarray(sympy_result, dtype=np.complex128)
            if left.shape != right.shape:
                return False, "numeric"
            return bool(
                np.allclose(left, right, rtol=1e-11, atol=1e-12, equal_nan=True)
            ), "numeric"
        if isinstance(zym_result, (list, tuple)) and isinstance(
            sympy_result, (list, tuple)
        ):
            if len(zym_result) != len(sympy_result):
                return False, "numeric"
            checked = [
                _verify_results(a, b)
                for a, b in zip(zym_result, sympy_result)
            ]
            return all(ok for ok, _ in checked), "numeric"
    if isinstance(zym_result, (int, float, complex)) and isinstance(
        sympy_result, (int, float, complex)
    ):
        return abs(complex(zym_result) - complex(sympy_result)) <= 1e-11 * max(
            1.0, abs(complex(sympy_result))
        ), "numeric"
    return False, "unsupported"


def bench_vs_sympy(
    fn: Callable[[Any], Any],
    *,
    name: Optional[str] = None,
    repeats: int = 3,
    verify: bool = True,
) -> BenchResult:
    """Times ``fn`` once against ``zym.sympy_compat`` and once against ``sympy``.

    ``fn`` receives the module to use and returns its workload result (an
    expression, matrix, array, number or a tuple/list of them). Timings are the
    median of ``repeats`` runs after one warm-up; with ``verify=True`` the two
    results are compared through :func:`verify_with_sympy` (or NumPy for raw
    arrays).
    """
    import importlib

    compat = importlib.import_module("zym.sympy_compat")
    sympy = _sympy()

    # Warm-up (imports, JIT compilation, SymPy caching) outside the timing loop.
    fn(compat)
    fn(sympy)

    def _timed(module):
        times = []
        result = None
        for _ in range(max(1, repeats)):
            start = time.perf_counter()
            result = fn(module)
            times.append(time.perf_counter() - start)
        times.sort()
        return times[len(times) // 2], result

    zym_seconds, zym_result = _timed(compat)
    sympy_seconds, sympy_result = _timed(sympy)

    verified = False
    method = "disabled"
    if verify:
        verified, method = _verify_results(zym_result, sympy_result)

    speedup = (sympy_seconds / zym_seconds) if zym_seconds > 0 else math.inf
    return BenchResult(
        name=name or getattr(fn, "__name__", "benchmark"),
        zym_ms=1e3 * zym_seconds,
        sympy_ms=1e3 * sympy_seconds,
        speedup=speedup,
        verified=verified,
        verify_method=method,
    )
