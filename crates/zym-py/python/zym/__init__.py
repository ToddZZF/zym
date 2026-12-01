"""Zym — SymPy-ergonomic symbolic algebra, circuit analysis and zero-copy evaluation.

The compiled engine lives in the private :mod:`zym._zym` extension module.
Everything it exports is re-exported here **unchanged** (no Python subclasses),
so operator dispatch and the zero-copy ``SweepSession`` path keep their native
speed.

The SymPy helpers (:func:`from_sympy`, :func:`to_sympy`,
:func:`verify_with_sympy`, :func:`bench_vs_sympy`) import ``sympy`` lazily on
first use; ``import zym`` never imports it.
"""

from ._zym import *  # noqa: F401,F403
from ._zym import __version__  # noqa: F401
from ._zym import _const_from_id  # noqa: F401  (used by Expr.func for constants)


def _rebuild_expr(text: str):
    """Unpickle hook: rebuild an expression from its lossless infix form."""
    from ._zym import parse

    return parse(text)


def _rebuild_matrix(rows):
    """Unpickle hook: rebuild a matrix from its row-major entry lists."""
    from ._zym import Matrix

    return Matrix(rows)

from .sympy_bridge import from_sympy, to_sympy  # noqa: F401
from .compare import (  # noqa: F401
    BenchResult,
    VerifyResult,
    bench_vs_sympy,
    verify_with_sympy,
)
