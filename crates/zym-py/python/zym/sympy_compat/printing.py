"""Opt-in SymPy-compatible printers.

``sympy_str`` and ``sympy_latex`` mirror ``sympy.sstr`` / ``sympy.latex`` for
the common circuit-algebra surface without importing SymPy. The default
``zym.sympy_compat.sstr`` / ``latex`` keep their historical output; these
functions (and ``sympy_style=True`` on those functions) opt into the SymPy
conventions.
"""

from __future__ import annotations

from typing import Any

from . import latex as _latex
from . import sstr as _sstr

__all__ = ["sympy_str", "sympy_latex", "sstr", "latex", "pprint"]


def sympy_str(expr: Any) -> str:
    """Plain text matching ``sympy.sstr(expr)`` (``**``, SymPy term order)."""
    return _sstr(expr, sympy_style=True)


def sympy_latex(expr: Any) -> str:
    """LaTeX matching ``sympy.latex(expr)`` for circuit identifiers."""
    return _latex(expr, sympy_style=True)


def sstr(expr: Any) -> str:
    return sympy_str(expr)


def latex(expr: Any) -> str:
    return sympy_latex(expr)


def pprint(expr: Any) -> None:
    print(sympy_str(expr))
