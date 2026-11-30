"""Exception hierarchy shared by the SymPy-compatible facade."""

from __future__ import annotations

# The native class is already a ``ValueError`` subclass, so re-export the same
# object: ``except NonInvertibleMatrixError`` must catch what the extension
# raises from ``Matrix.solve`` / ``LUsolve``.
from ..._zym import NonInvertibleMatrixError


class PolynomialError(ValueError):
    """Raised when an expression is not a polynomial in the requested gens."""


class PoleError(ValueError):
    """Raised when a limit or substitution hits a pole."""


__all__ = ["NonInvertibleMatrixError", "PoleError", "PolynomialError"]
