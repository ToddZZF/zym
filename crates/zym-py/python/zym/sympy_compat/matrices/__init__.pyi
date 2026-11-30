from __future__ import annotations

from typing import Any

from ..._zym import IntMatrix, Matrix
from .exceptions import NonInvertibleMatrixError, PoleError, PolynomialError

MatrixBase = Matrix
MutableDenseMatrix = Matrix

def eye(n: int) -> Matrix: ...
def zeros(rows: int, cols: Any = ...) -> Matrix: ...
def ones(rows: int, cols: Any = ...) -> Matrix: ...
def diag(*values: Any) -> Matrix: ...
