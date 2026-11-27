"""SymPy-compatible facade over Zym — ``import zym.sympy_compat as sp``.

Drop-in names for the common SymPy workflow, so existing scripts migrate
without edits and can be cross-checked side by side. This module **never imports
SymPy**: every name is either a native ``zym._zym`` object or a thin Python
wrapper over the engine, so importing it costs nothing.

Example::

    import zym.sympy_compat as sp

    x, y = sp.symbols("x y")
    f = sp.expand((x + y) ** 2)
    g = sp.diff(sp.sin(x) ** 2, x)
    roots = sp.solve(x ** 2 - 4, x)
    H = sp.lambdify([x], x ** 2 + 1)
"""

from __future__ import annotations

from fractions import Fraction as _Fraction
from typing import Any as _Any

from . import _zym as _core
from ._zym import (
    Abs,
    Add,
    Context,
    Eq,
    Expr,
    Float,
    I,
    IntMatrix,
    Integer,
    Matrix,
    Mul,
    Pow,
    Rational,
    Symbol,
    _const_from_id,
    abs_,
    asin,
    atan,
    cos,
    cosh,
    cot,
    csc,
    custom_fun,
    exp,
    log,
    ln,
    nan,
    neg_oo,
    oo,
    parallel,
    pi,
    E,
    sec,
    sin,
    sinh,
    sqrt,
    tan,
    tanh,
)
from ._zym import symbols as _symbols

__version__ = _core.__version__

true = True
false = False

#: SymPy spelling of the circuit parallel constructor.
Parallel = parallel


def init_printing(*args: _Any, **kwargs: _Any) -> None:
    """No-op accepted for SymPy script compatibility (Jupyter uses ``_repr_latex_``)."""


# ----------------------------------------------------------------------
# Symbols and assumptions
# ----------------------------------------------------------------------


def _split_tokens(names: str) -> list[str]:
    return [token for token in names.replace(",", " ").split() if token]


def _expand_range(token: str) -> list[str]:
    """Expands SymPy's ``name:stop`` / ``name:stop:step`` range syntax."""
    if ":" not in token:
        return [token]
    parts = token.split(":")
    if len(parts) not in (2, 3):
        return [token]
    start, stop = parts[0], parts[1]
    step = int(parts[2]) if len(parts) == 3 else 1
    if step == 0:
        raise ValueError("symbols() range step must be non-zero")
    if len(start) == 1 and start.isalpha() and len(stop) == 1 and stop.isalpha():
        first, last = ord(start), ord(stop)
        if first <= last:
            return [chr(code) for code in range(first, last, step)]
        return [chr(code) for code in range(first, last, -abs(step))]
    split = len(start)
    while split > 0 and start[split - 1].isdigit():
        split -= 1
    prefix, digits = start[:split], start[split:]
    start_number = int(digits) if digits else 0
    stop_number = int(stop) if stop else start_number
    return [f"{prefix}{index}" for index in range(start_number, stop_number, step)]


def symbols(names: str, *, cls: _Any = None, seq: bool = False, **assumptions: bool):
    """``sp.symbols("x y")``, ``sp.symbols("R1:5")``, ``sp.symbols("a:d")``."""
    trailing_comma = names.strip().endswith(",")
    tokens = _split_tokens(names)
    if not tokens:
        raise ValueError("symbols() needs at least one name")
    expanded: list[str] = []
    for token in tokens:
        expanded.extend(_expand_range(token))
    creator = Symbol if cls is None else cls
    created = tuple(creator(name, **assumptions) for name in expanded)
    if len(created) == 1 and not seq and not trailing_comma:
        return created[0]
    return created


class _S:
    """The common attributes of SymPy's ``S`` singleton; ``S(x)`` sympifies."""

    Zero = Integer(0)
    One = Integer(1)
    NegativeOne = Integer(-1)
    Half = Rational(1, 2)
    Pi = pi
    Exp1 = E
    ImaginaryUnit = I
    Infinity = oo
    NegativeInfinity = neg_oo
    NaN = nan
    true = True
    false = False

    def __call__(self, value: _Any) -> Expr:
        return sympify(value)


S = _S()


class Function:
    """``f = sp.Function("f"); f(x)`` — an uninterpreted symbolic function."""

    def __init__(self, name: _Any):
        if type(self) is not Function:
            raise NotImplementedError(
                "subclassing zym.sympy_compat.Function with a custom eval is "
                "not supported; use custom_fun(name, args)"
            )
        self.name = str(name)

    def __call__(self, *args: _Any) -> Expr:
        if type(self) is not Function:
            raise NotImplementedError(
                "custom Function subclasses are not supported by zym"
            )
        return custom_fun(self.name, list(args))

    def __repr__(self) -> str:
        return f"Function({self.name!r})"


class SympifyError(TypeError):
    """Raised when :func:`sympify` cannot interpret an object."""


def sympify(obj: _Any) -> Expr:
    """Converts Python numbers/strings/expressions into a Zym expression."""
    if isinstance(obj, Expr):
        return obj
    if isinstance(obj, str):
        return _core.parse(obj)
    if isinstance(obj, bool):
        return Integer(int(obj))
    if isinstance(obj, int):
        return Integer(obj)
    if isinstance(obj, _Fraction):
        return Rational(obj.numerator, obj.denominator)
    if isinstance(obj, float):
        return Float(obj)
    if isinstance(obj, complex):
        return Float(obj.real) + I * Float(obj.imag)
    raise SympifyError(f"cannot sympify {type(obj).__name__}")


def _apply(expr: _Any, method: str, *args: _Any, **kwargs: _Any) -> _Any:
    """Applies an ``Expr`` method, mapping over lists/tuples like SymPy."""
    if isinstance(expr, Expr):
        return getattr(expr, method)(*args, **kwargs)
    if isinstance(expr, (list, tuple)):
        return type(expr)(_apply(item, method, *args, **kwargs) for item in expr)
    raise TypeError(f"expected a zym.Expr, got {type(expr).__name__}")


# ----------------------------------------------------------------------
# Simplification
# ----------------------------------------------------------------------


def simplify(expr: _Any, **kwargs: _Any) -> _Any:
    return _apply(expr, "simplify")


def simplify_fast(expr: _Any) -> _Any:
    return _apply(expr, "simplify_fast")


def expand(expr: _Any, **kwargs: _Any) -> _Any:
    return _apply(expr, "expand")


def factor(expr: _Any, **kwargs: _Any) -> _Any:
    return _apply(expr, "factor")


def cancel(expr: _Any) -> _Any:
    return _apply(expr, "cancel")


def together(expr: _Any) -> _Any:
    return _apply(expr, "together")


def apart(expr: _Any, var: _Any) -> _Any:
    return _apply(expr, "apart", var)


def collect(expr: _Any, var: _Any) -> _Any:
    return _apply(expr, "collect", var)


def trigsimp(expr: _Any) -> _Any:
    return _apply(expr, "trigsimp")


def fu(expr: _Any) -> _Any:
    return _apply(expr, "fu")


def radsimp(expr: _Any) -> _Any:
    return _apply(expr, "radsimp")


def sqrtdenest(expr: _Any) -> _Any:
    return _apply(expr, "sqrtdenest")


def refine(expr: _Any, **kwargs: _Any) -> _Any:
    return _apply(expr, "refine")


def powsimp(expr: _Any, force: bool = False) -> _Any:
    return _apply(expr, "powsimp", force)


def powdenest(expr: _Any, force: bool = False) -> _Any:
    return _apply(expr, "powdenest", force)


def logcombine(expr: _Any, force: bool = False) -> _Any:
    return _apply(expr, "logcombine", force)


def expand_log(expr: _Any, force: bool = False) -> _Any:
    return _apply(expr, "expand_log", force)


def nsimplify(expr: _Any, tol: float = 1e-10) -> _Any:
    return _apply(expr, "nsimplify", tol)


def fold_parallel(expr: _Any) -> _Any:
    return _apply(expr, "fold_parallel")


def expand_parallel(expr: _Any, cancel: bool = False) -> _Any:
    return _apply(expr, "expand_parallel", cancel)


# ----------------------------------------------------------------------
# Calculus
# ----------------------------------------------------------------------


def diff(expr: _Any, *args: _Any) -> _Any:
    """``diff(f, x)``, ``diff(f, x, 2)``, ``diff(f, x, 2, y)`` or ``diff(f, (x, 2))``."""
    out = expr
    i = 0
    while i < len(args):
        target = args[i]
        if isinstance(target, tuple):
            if len(target) != 2:
                raise ValueError("diff() tuples must be (variable, order)")
            out = out.diff(target[0], target[1])
            i += 1
            continue
        order = 1
        if i + 1 < len(args) and isinstance(args[i + 1], int):
            order = args[i + 1]
            i += 1
        out = out.diff(target, order)
        i += 1
    return out


def integrate(expr: _Any, *limits: _Any) -> _Any:
    """``integrate(f, x)``, ``integrate(f, (x, a, b))`` and iterated limits."""
    if not limits:
        raise TypeError("integrate() needs an integration variable")
    out = expr
    for limit in limits:
        if isinstance(limit, tuple):
            if not limit:
                raise ValueError("integrate() needs an integration variable")
            var, bounds = limit[0], limit[1:]
            if not bounds:
                out = out.integrate(var)
            elif len(bounds) == 2:
                out = out.integrate(var, bounds[0], bounds[1])
            else:
                raise ValueError("integrate() bounds must be (var, lo, hi)")
        else:
            out = out.integrate(limit)
    return out


def limit(expr: _Any, var: _Any, point: _Any, dir: str = "+") -> _Any:
    return expr.limit(var, point, dir)


def series(
    expr: _Any,
    x: _Any = None,
    x0: _Any = 0,
    n: int = 6,
    dir: str = "+",
) -> _Any:
    del dir
    if x is None:
        free = expr.free_symbols()
        if not free:
            return expr
        x = free[0]
    return expr.series(x, x0, n)


def summation(expr: _Any, *limits: _Any) -> _Any:
    """``summation(f, (k, a, b))`` (and iterated limits)."""
    out = expr
    for limit in limits:
        if len(limit) != 3:
            raise ValueError("summation() limits must be (var, lower, upper)")
        var, lower, upper = limit
        out = out.summation(var, lower, upper)
    return out


def _flatten_symbols(items: _Any) -> list:
    """Accepts both ``solve(eqs, x, y)`` and ``solve(eqs, [x, y])``."""
    out: list = []
    for item in items:
        if isinstance(item, (list, tuple)):
            out.extend(item)
        else:
            out.append(item)
    return out


def _equation_expr(obj: _Any) -> _Any:
    if isinstance(obj, Expr) and obj.is_Equality:
        lhs, rhs = obj.args
        return lhs - rhs
    return obj


def solve(f: _Any, *symbols: _Any, **flags: _Any) -> _Any:
    """``solve(eq, x)`` / ``solve([eq1, eq2], [x, y])`` (list of dicts)."""
    del flags
    core = _core
    if isinstance(f, (list, tuple)):
        equations = [_equation_expr(item) for item in f]
        vars_ = _flatten_symbols(symbols) or list(equations[0].free_symbols())
        solutions = core.solve_system(equations, vars_)
        return [dict(zip(vars_, solution)) for solution in solutions]
    equation = _equation_expr(f)
    vars_ = _flatten_symbols(symbols) or list(equation.free_symbols())
    if not vars_:
        return []
    if len(vars_) != 1:
        raise NotImplementedError(
            "solve() with several free symbols needs an explicit equation system"
        )
    return list(equation.solve(vars_[0]))


def groebner(
    polys: _Any,
    *gens: _Any,
    order: str = "grevlex",
    modulus: _Any = None,
) -> _Any:
    """``groebner(polys, x, y, order=...)`` or ``groebner(polys, [x, y])``."""
    if len(gens) == 1 and isinstance(gens[0], (list, tuple)):
        gens = tuple(gens[0])
    return _core.groebner(list(polys), list(gens), order=order, mod_p=modulus)


# ----------------------------------------------------------------------
# Inert calculus objects (evaluated by ``.doit()``)
# ----------------------------------------------------------------------


class Sum:
    """``sp.Sum(expr, (k, lo, hi)).doit()``."""

    def __init__(self, expr: _Any, *limits: _Any):
        if len(limits) != 1 or len(limits[0]) != 3:
            raise ValueError("Sum expects a single (variable, lower, upper) limit")
        self.expr = expr
        self.var, self.lower, self.upper = limits[0]

    def doit(self, **hints: _Any) -> Expr:
        del hints
        return self.expr.summation(self.var, self.lower, self.upper)

    def __repr__(self) -> str:
        return f"Sum({self.expr}, ({self.var}, {self.lower}, {self.upper}))"


class Integral:
    """``sp.Integral(expr, (x, lo, hi)).doit()``."""

    def __init__(self, expr: _Any, *limits: _Any):
        if not limits or not limits[0]:
            raise ValueError("Integral expects an integration variable")
        limit = limits[0]
        self.expr = expr
        self.var = limit[0]
        self.bounds = tuple(limit[1:])

    def doit(self, **hints: _Any) -> Expr:
        del hints
        if len(self.bounds) == 2:
            return self.expr.integrate(self.var, self.bounds[0], self.bounds[1])
        return self.expr.integrate(self.var)

    def __repr__(self) -> str:
        return f"Integral({self.expr}, ({self.var}, {self.bounds}))"


class Derivative:
    """``sp.Derivative(expr, x).doit()``."""

    def __init__(self, expr: _Any, *variables: _Any):
        if not variables:
            raise ValueError("Derivative expects at least one variable")
        self.expr = expr
        self.variables = variables

    def doit(self, **hints: _Any) -> Expr:
        del hints
        out = self.expr
        for var in self.variables:
            if isinstance(var, tuple):
                out = out.diff(var[0], var[1])
            else:
                out = out.diff(var)
        return out

    def __repr__(self) -> str:
        return f"Derivative({self.expr}, {self.variables})"


class Limit:
    """``sp.Limit(expr, x, point).doit()``."""

    def __init__(self, expr: _Any, var: _Any, point: _Any, dir: str = "+-"):
        self.expr = expr
        self.var = var
        self.point = point
        self.dir = dir

    def doit(self, **hints: _Any) -> Expr:
        del hints
        return self.expr.limit(self.var, self.point, self.dir)

    def __repr__(self) -> str:
        return f"Limit({self.expr}, {self.var}, {self.point})"


# ----------------------------------------------------------------------
# Matrix helpers
# ----------------------------------------------------------------------


def eye(n: int) -> Matrix:
    """``sp.eye(n)`` — ``n x n`` identity matrix."""
    values = [
        Integer(1) if row == col else Integer(0)
        for row in range(n)
        for col in range(n)
    ]
    return Matrix(n, n, values)


def zeros(rows: int, cols: _Any = None) -> Matrix:
    """``sp.zeros(r, c)`` — zero matrix (``c`` defaults to ``r``)."""
    cols = rows if cols is None else cols
    return Matrix(rows, cols, [Integer(0)] * (rows * cols))


def ones(rows: int, cols: _Any = None) -> Matrix:
    """``sp.ones(r, c)`` — all-ones matrix (``c`` defaults to ``r``)."""
    cols = rows if cols is None else cols
    return Matrix(rows, cols, [Integer(1)] * (rows * cols))


def diag(*values: _Any) -> Matrix:
    """``sp.diag(a, b, ...)`` — diagonal matrix."""
    n = len(values)
    return Matrix(
        n,
        n,
        [
            values[row] if row == col else Integer(0)
            for row in range(n)
            for col in range(n)
        ],
    )


# ----------------------------------------------------------------------
# Numeric helpers
# ----------------------------------------------------------------------


def lambdify(
    args: _Any,
    expr: _Any,
    modules: _Any = "numpy",
    cse: bool = True,
) -> _Any:
    """Compiles ``expr`` into a fast numeric callable.

    ``args`` is a symbol or a sequence of symbols; ``expr`` may be one
    expression, a list/tuple (fused multi-output) or a :class:`Matrix`.
    Calling the result inspects its arguments: NumPy arrays become per-point
    ``vars`` and Python scalars become per-sweep ``params``, so
    ``f(s_array, R1, R2, C)`` compiles one fused programme per argument-shape
    signature and runs it on the Phase 6C.1 kernel.

    Supported ``modules`` values are ``"numpy"`` (default) and ``None``;
    custom module dicts raise ``NotImplementedError``.
    """
    del cse  # the engine always shares common subexpressions
    if modules not in (None, "numpy", "numpy,"):
        raise NotImplementedError(
            "zym.sympy_compat.lambdify supports modules='numpy' (or None); "
            f"got {modules!r}"
        )
    if isinstance(args, (str, Expr)):
        args = (args,)
    syms = [arg if isinstance(arg, Expr) else symbols(arg) for arg in args]

    core = _core
    kind = "expr"
    matrix_shape = None
    if isinstance(expr, Matrix):
        kind = "matrix"
        matrix_shape = expr.shape
        outputs = [
            expr[row, col]
            for row in range(matrix_shape[0])
            for col in range(matrix_shape[1])
        ]
    elif isinstance(expr, (list, tuple)):
        kind = "list"
        outputs = [sympify(item) for item in expr]
    else:
        outputs = [sympify(expr)]

    cache: dict = {}

    def _program(mask):
        key = tuple(mask)
        if key not in cache:
            variables = [sym for sym, flag in zip(syms, mask) if flag]
            params = [sym for sym, flag in zip(syms, mask) if not flag]
            cache[key] = core.compile(outputs, vars=variables, params=params)
        return cache[key]

    def _lambdified(*values: _Any, out: _Any = None) -> _Any:
        if len(values) != len(syms):
            raise TypeError(
                f"expected {len(syms)} argument(s), got {len(values)}"
            )
        try:
            import numpy as np
        except ImportError as exc:  # pragma: no cover
            raise ImportError("lambdify() needs NumPy") from exc

        mask = [isinstance(value, np.ndarray) and value.ndim >= 1 for value in values]
        array_values = [value for value, flag in zip(values, mask) if flag]
        n_points = 1
        if array_values:
            n_points = int(array_values[0].shape[0])
            if any(int(value.shape[0]) != n_points for value in array_values):
                raise ValueError(
                    "all array arguments must have the same length"
                )
        complex_input = any(
            np.iscomplexobj(value)
            for value, flag in zip(values, mask)
            if flag
        ) or any(
            isinstance(value, complex)
            for value, flag in zip(values, mask)
            if not flag
        )

        program = _program(mask)
        var_planes = [
            np.ascontiguousarray(value)
            for value, flag in zip(values, mask)
            if flag
        ]
        param_values = [value for value, flag in zip(values, mask) if not flag]

        results = None
        if not complex_input:
            try:
                real_out = [np.zeros(n_points) for _ in outputs]
                program.eval_into(
                    [
                        np.ascontiguousarray(value, dtype=np.float64)
                        for value in var_planes
                    ],
                    real_out,
                    params=[float(value) for value in param_values],
                )
                results = real_out
            except Exception:
                results = None
        if results is None:
            params_re = [float(np.real(value)) for value in param_values]
            params_im = [float(np.imag(value)) for value in param_values]
            if not any(params_im):
                # Interleaved `complex128` inputs with real parameters: one
                # fused AoS kernel call, no deinterleave scratch.
                block = np.zeros((len(outputs), n_points), dtype=np.complex128)
                program.eval_complex_into(
                    [
                        np.ascontiguousarray(value, dtype=np.complex128)
                        for value in var_planes
                    ],
                    block,
                    params=params_re,
                )
                results = [block[index] for index in range(len(outputs))]
            else:
                # Complex scalar parameters need the SoA entry point.
                re_planes = [
                    np.ascontiguousarray(np.real(value), dtype=np.float64)
                    for value in var_planes
                ]
                im_planes = [
                    np.ascontiguousarray(np.imag(value), dtype=np.float64)
                    for value in var_planes
                ]
                out_re = [np.zeros(n_points) for _ in outputs]
                out_im = [np.zeros(n_points) for _ in outputs]
                program.eval_complex_soa_into(
                    re_planes,
                    im_planes,
                    out_re,
                    out_im,
                    params=params_re,
                    params_im=params_im,
                )
                results = [
                    re + 1j * im for re, im in zip(out_re, out_im)
                ]

        scalar_call = not array_values
        if scalar_call:
            wrapped: list = []
            for array in results:
                value = complex(array[0])
                if not complex_input and value.imag == 0.0:
                    wrapped.append(value.real)
                else:
                    wrapped.append(value)
        else:
            wrapped = [np.asarray(array) for array in results]

        if kind == "matrix":
            rows, cols = matrix_shape
            if scalar_call:
                payload = [
                    [wrapped[row * cols + col] for col in range(cols)]
                    for row in range(rows)
                ]
                final: _Any = payload
            else:
                flat = [array.reshape(n_points) for array in wrapped]
                final = [
                    flat[row * cols:(row + 1) * cols] for row in range(rows)
                ]
        elif kind == "list":
            final = wrapped
        else:
            final = wrapped[0]

        if out is not None:
            targets = out if isinstance(out, (list, tuple)) else [out]
            sources = wrapped if isinstance(final, list) else [final]
            for target, source in zip(targets, sources):
                np.copyto(np.asarray(target), np.asarray(source))
            return out
        return final

    return _lambdified


def N(expr: _Any, n: int = 15, **kwargs: _Any) -> _Any:
    """``sp.N(expr)`` — numeric evaluation (alias of ``Expr.evalf``)."""
    del n, kwargs
    return expr.evalf()


def latex(expr: _Any) -> str:
    if isinstance(expr, (Expr, Matrix)):
        return expr.to_latex()
    return str(expr)


def sstr(expr: _Any) -> str:
    return str(expr)


def pprint(expr: _Any, **kwargs: _Any) -> None:
    del kwargs
    print(sstr(expr))


__all__ = [
    "Abs",
    "Add",
    "Context",
    "Derivative",
    "E",
    "Eq",
    "Expr",
    "Float",
    "Function",
    "I",
    "IntMatrix",
    "Integer",
    "Integral",
    "Limit",
    "Matrix",
    "Mul",
    "N",
    "Parallel",
    "Pow",
    "Rational",
    "S",
    "Sum",
    "Symbol",
    "SympifyError",
    "abs_",
    "apart",
    "asin",
    "atan",
    "cancel",
    "collect",
    "cos",
    "cosh",
    "cot",
    "csc",
    "custom_fun",
    "diag",
    "diff",
    "exp",
    "expand",
    "expand_log",
    "expand_parallel",
    "eye",
    "factor",
    "false",
    "fold_parallel",
    "fu",
    "groebner",
    "init_printing",
    "integrate",
    "lambdify",
    "latex",
    "limit",
    "ln",
    "log",
    "logcombine",
    "nan",
    "neg_oo",
    "nsimplify",
    "ones",
    "oo",
    "parallel",
    "pi",
    "powdenest",
    "powsimp",
    "pprint",
    "radsimp",
    "refine",
    "sec",
    "series",
    "simplify",
    "simplify_fast",
    "sin",
    "sinh",
    "solve",
    "sqrt",
    "sqrtdenest",
    "sstr",
    "summation",
    "sympify",
    "symbols",
    "tan",
    "tanh",
    "together",
    "trigsimp",
    "true",
    "zeros",
]
