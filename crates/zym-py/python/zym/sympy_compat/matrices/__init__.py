"""Matrix names for :mod:`zym.sympy_compat`.

The native :class:`zym.Matrix` is re-exported unchanged so identity checks
(``sp.Matrix is zym.Matrix``) and ``isinstance`` keep working. This module also
provides the SymPy matrix constructors ``eye``/``zeros``/``ones``/``diag`` and
the ``exceptions`` submodule, so both spellings resolve::

    from zym.sympy_compat.matrices import eye, zeros, ones, diag
    from zym.sympy_compat.matrices.exceptions import NonInvertibleMatrixError
"""

from __future__ import annotations

from typing import Any

from ..._zym import IntMatrix, Integer, Matrix
from .exceptions import NonInvertibleMatrixError, PoleError, PolynomialError

#: SymPy's abstract matrix base class; Zym has a single concrete matrix type.
MatrixBase = Matrix
#: SymPy's mutable dense matrix spelling.
MutableDenseMatrix = Matrix


def eye(n: int) -> Matrix:
    """``eye(n)`` — ``n x n`` identity matrix."""
    values = [Integer(1) if row == col else Integer(0) for row in range(n) for col in range(n)]
    return Matrix(n, n, values)


def zeros(rows: int, cols: Any = None) -> Matrix:
    """``zeros(r, c)`` — zero matrix (``c`` defaults to ``r``)."""
    cols = rows if cols is None else cols
    return Matrix(rows, cols, [Integer(0)] * (rows * cols))


def ones(rows: int, cols: Any = None) -> Matrix:
    """``ones(r, c)`` — all-ones matrix (``c`` defaults to ``r``)."""
    cols = rows if cols is None else cols
    return Matrix(rows, cols, [Integer(1)] * (rows * cols))


def diag(*values: Any) -> Matrix:
    """``diag(a, b, ...)`` — diagonal matrix."""
    n = len(values)
    return Matrix(
        n,
        n,
        [values[row] if row == col else Integer(0) for row in range(n) for col in range(n)],
    )


__all__ = [
    "IntMatrix",
    "Matrix",
    "MatrixBase",
    "MutableDenseMatrix",
    "NonInvertibleMatrixError",
    "PoleError",
    "PolynomialError",
    "diag",
    "eye",
    "ones",
    "zeros",
]
