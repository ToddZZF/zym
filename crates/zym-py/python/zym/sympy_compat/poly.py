"""The :class:`Poly` facade over Zym's exact polynomial engine.

``Poly`` stores the exact coefficient vector extracted by the Rust
``_poly_all_coeffs`` helper, so ``all_coeffs()``/``degree()`` never re-expand
the expression and ``nroots()`` runs Zym's f64 Aberth–Ehrlich solver.
"""

from __future__ import annotations

from typing import Any

from .. import _zym as _core
from .matrices.exceptions import PolynomialError

#: Degrees above this use the arbitrary-precision Aberth–Ehrlich engine.
_NROOTS_F64_MAX_DEGREE = 15
_NROOTS_F64_MAX_DIGITS = 15


def _coeffs(expression: Any, gens: tuple) -> tuple[list, int]:
    try:
        if len(gens) != 1:
            raise ValueError("Poly currently requires exactly one generator")
        coeffs, degree = _core._poly_all_coeffs(expression, gens[0])
    except ValueError as exc:
        raise PolynomialError(str(exc)) from exc
    return list(coeffs), int(degree)


def _as_float_expr(real: float, imag: float):
    from . import Float, I

    if imag == 0.0:
        return Float(real)
    return Float(real) + I * Float(imag)


class Poly:
    """An exact polynomial in one generator.

    SymPy constructs `Poly` from an expression and generators
    (``Poly(s**3 + 3*s**2 + 3*s + 1, s)``). The coefficient vector is stored in
    descending degree order, matching ``all_coeffs()``.
    """

    __slots__ = ("_expression", "_coeffs_vec", "_degree", "gens", "_zero")

    def __init__(self, expression: Any, *gens: Any, **kwargs: Any):
        del kwargs
        from . import Integer, sympify

        expression = sympify(expression) if not isinstance(expression, _core.Expr) else expression
        if gens:
            gens = tuple(sympify(gen) if not isinstance(gen, _core.Expr) else gen for gen in gens)
        if not gens:
            free = sorted(expression.free_symbols, key=lambda symbol: str(symbol))
            if len(free) != 1:
                raise PolynomialError(
                    "Poly needs an explicit generator for zero or several free symbols"
                )
            gens = (free[0],)
        self._expression = expression
        self.gens = tuple(gens)
        self._coeffs_vec, self._degree = _coeffs(expression, self.gens)
        self._zero = not self._coeffs_vec
        if self._zero:
            # SymPy's zero polynomial still reports the coefficient `0`.
            self._coeffs_vec = [Integer(0)]
            self._degree = -1

    # -- structure -----------------------------------------------------
    def eval(self, x: Any):
        """Evaluate the polynomial at ``x`` (SymPy ``Poly.eval``)."""
        from . import sympify

        return self._expression.subs(self.gens[0], sympify(x))

    def all_coeffs(self) -> list:
        """Coefficients from the highest degree down (zeros included)."""
        return list(self._coeffs_vec)

    def degree(self):
        """Polynomial degree; ``-oo`` for the zero polynomial (SymPy)."""
        if self._degree < 0:
            return -_core.oo
        return self._degree

    def as_expr(self, *gens: Any):
        """The polynomial as an expanded expression."""
        del gens
        return self._expression.expand()

    @property
    def is_zero(self) -> bool:
        return self._zero

    @property
    def free_symbols(self):
        return self._expression.free_symbols

    def has(self, *patterns: Any) -> bool:
        if self._expression.has(*patterns):
            return True
        return any(coeff.has(*patterns) for coeff in self._coeffs_vec)

    # -- solving -------------------------------------------------------
    def nroots(self, n: int = 15, maxsteps: int = 50, cleanup: bool = True) -> list:
        """Numerical roots via Zym's native Aberth–Ehrlich kernel.

        ``n <= 15`` and degree ``<= 15`` keep the fast binary64 path; larger
        precision, degree, or complex coefficients use the pure-Rust
        arbitrary-precision solver.
        """
        if self._zero:
            return []
        if self._degree <= _NROOTS_F64_MAX_DEGREE and n <= _NROOTS_F64_MAX_DIGITS:
            roots = _core._poly_nroots(self._expression, self.gens[0])
            return [_as_float_expr(real, imag) for real, imag in roots]
        return list(
            _core._poly_nroots_mp(
                self._expression,
                self.gens[0],
                int(n),
                int(maxsteps),
                bool(cleanup),
            )
        )

    def roots(self, multiple: bool = False):
        from . import roots as _roots

        return _roots(self._expression, self.gens[0], multiple=multiple)

    def factor_list(self):
        from . import factor_list

        return factor_list(self._expression)

    # -- dunder --------------------------------------------------------
    def __repr__(self) -> str:
        gens = ", ".join(str(g) for g in self.gens)
        return f"Poly({self._expression.expand()}, {gens})"

    def __eq__(self, other: Any) -> bool:
        if isinstance(other, Poly):
            return (
                self.gens == other.gens
                and self._coeffs_vec == other._coeffs_vec
            )
        return NotImplemented

    def __hash__(self) -> int:
        return hash((self.gens, tuple(self._coeffs_vec)))

    def __getitem__(self, index):
        if isinstance(index, tuple):
            (power,) = index
            index = power
        if not isinstance(index, int):
            raise TypeError("Poly indices must be integers")
        if index < 0:
            return self._coeffs_vec[index]
        position = len(self._coeffs_vec) - 1 - index
        if position < 0:
            from . import Integer

            return Integer(0)
        return self._coeffs_vec[position]

    def coeff_monomial(self, *monom: Any):
        """Coefficient of a monomial; one integer exponent is supported."""
        if len(monom) != 1 or not isinstance(monom[0], (int,)):
            raise NotImplementedError("coeff_monomial() supports a single integer exponent")
        return self[monom[0]]


__all__ = ["Poly", "PolynomialError"]
