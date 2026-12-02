"""Lazy, exact bidirectional conversion between Zym and SymPy.

``import zym`` never imports ``sympy``: every public function here imports it on
first use. Conversions walk the shared AST with an **explicit stack** (no Python
recursion) and use the engine's O(1) leaf getters, so deep expressions cannot hit
the recursion limit and leaves are never re-parsed from text.

* numbers, symbols, ``Add``/``Mul``/``Pow``, the 15 builtin functions, constants,
  relations and inert ``Integral``/``Limit``/``Sum``/``Product``/``Order`` nodes
  round-trip structurally;
* a circuit ``Parallel`` converts to the exact rational form
  ``1 / (1/a + 1/b + ...)`` by default, or to
  ``sympy.Function("Parallel")(...)`` with ``expand_parallel=False``;
* matrices convert element-wise.
"""

from __future__ import annotations

from fractions import Fraction
from typing import Any

__all__ = ["to_sympy", "from_sympy"]


def _core():
    """The compiled extension module (imported lazily to avoid cycles)."""
    from . import _zym

    return _zym


def _sympy():
    """Imports SymPy on demand (never at module import time)."""
    import sympy

    return sympy


def _builtin_sympy(sympy):
    return {
        "sin": sympy.sin,
        "cos": sympy.cos,
        "tan": sympy.tan,
        "cot": sympy.cot,
        "sec": sympy.sec,
        "csc": sympy.csc,
        "exp": sympy.exp,
        "log": sympy.log,
        "sqrt": sympy.sqrt,
        "Abs": sympy.Abs,
        "sinh": sympy.sinh,
        "cosh": sympy.cosh,
        "tanh": sympy.tanh,
        "asin": sympy.asin,
        "atan": sympy.atan,
        "re": sympy.re,
        "im": sympy.im,
        "conjugate": sympy.conjugate,
        "arg": sympy.arg,
        "Max": sympy.Max,
    }


def _builtin_core(core):
    return {
        "sin": core.sin,
        "cos": core.cos,
        "tan": core.tan,
        "cot": core.cot,
        "sec": core.sec,
        "csc": core.csc,
        "exp": core.exp,
        "log": core.log,
        "sqrt": core.sqrt,
        "Abs": core.Abs,
        "sinh": core.sinh,
        "cosh": core.cosh,
        "tanh": core.tanh,
        "asin": core.asin,
        "atan": core.atan,
        "re": lambda *args: core.custom_fun("re", args),
        "im": lambda *args: core.custom_fun("im", args),
        "conjugate": lambda *args: core.custom_fun("conjugate", args),
        "arg": lambda *args: core.custom_fun("arg", args),
        "Max": lambda *args: core.custom_fun("Max", args),
    }


_CONST_NAMES = {
    "pi": "pi",
    "E": "E",
    "I": "I",
    "oo": "oo",
    "-oo": "neg_oo",
    "nan": "nan",
    "zoo": "zoo",
}


def _const_to_sympy(sympy, name):
    table = {
        "pi": sympy.pi,
        "E": sympy.E,
        "I": sympy.I,
        "oo": sympy.oo,
        "-oo": sympy.S.NegativeInfinity,
        "nan": sympy.nan,
        "zoo": sympy.zoo,
        "EulerGamma": sympy.EulerGamma,
        "Catalan": sympy.Catalan,
        "GoldenRatio": sympy.GoldenRatio,
    }
    return table[name]


def _has_parallel(node) -> bool:
    stack = [node]
    while stack:
        current = stack.pop()
        if current.op_kind == "Parallel":
            return True
        stack.extend(current.args)
    return False


_ASSUMPTION_NAMES = (
    "real",
    "positive",
    "negative",
    "nonnegative",
    "nonpositive",
    "integer",
    "zero",
    "nonzero",
    "finite",
)


def _symbol_assumptions(node) -> dict:
    """SymPy constructor keywords for a Zym symbol's assumption bits."""
    bits = getattr(node, "assumption_bits", None)
    if not bits:
        return {}
    mapping = (
        (1 << 0, "real"),
        (1 << 2, "integer"),
        (1 << 4, "positive"),
        (1 << 5, "nonnegative"),
        (1 << 6, "negative"),
        (1 << 7, "nonpositive"),
        (1 << 8, "nonzero"),
        (1 << 9, "finite"),
        (1 << 12, "zero"),
    )
    kwargs = {name: True for bit, name in mapping if bits & bit}
    if kwargs.get("zero"):
        kwargs.pop("nonzero", None)
    return kwargs


def _relation_to_sympy(sympy, op, lhs, rhs):
    return {
        "==": sympy.Eq,
        "!=": sympy.Ne,
        "<": sympy.StrictLessThan,
        "<=": sympy.LessThan,
        ">": sympy.StrictGreaterThan,
        ">=": sympy.GreaterThan,
    }.get(op, sympy.Eq)(lhs, rhs)


def _build_sympy(sympy, node, children, expand_parallel):
    kind = node.op_kind
    if kind == "Zero":
        return sympy.Integer(0)
    if kind == "Int":
        return sympy.Integer(int(node.as_int_str()))
    if kind == "Rat":
        numerator, denominator = node.as_rat_strs()
        return sympy.Rational(int(numerator), int(denominator))
    if kind == "BigFloat":
        return sympy.Float(node.as_bigfloat_str(), int(node._dps))
    if kind == "Float":
        return sympy.Float(node.as_float())
    if kind == "Sym":
        return sympy.Symbol(node.sym_name(), **_symbol_assumptions(node))
    if kind == "Add":
        return sympy.Add(*children)
    if kind == "Mul":
        return sympy.Mul(*children)
    if kind == "Pow":
        return sympy.Pow(children[0], children[1])
    if kind == "Fun":
        name = node.fun_name()
        builtin = _builtin_sympy(sympy).get(name)
        if builtin is not None:
            return builtin(*children)
        return sympy.Function(name)(*children)
    if kind == "Const":
        return _const_to_sympy(sympy, node.const_name())
    if kind == "Parallel":
        if not expand_parallel:
            return sympy.Function("Parallel")(*children)
        terms = children
        if len(terms) == 1:
            return terms[0]
        return sympy.Pow(sympy.Add(*[sympy.Pow(t, -1) for t in terms]), -1)
    if kind == "Relation":
        return _relation_to_sympy(sympy, node.rel_op, children[0], children[1])
    if kind == "Complex":
        return children[0] + sympy.I * children[1]
    if kind == "Integral":
        body, var = children[0], children[1]
        if len(children) == 4:
            return sympy.Integral(body, (var, children[2], children[3]))
        return sympy.Integral(body, var)
    if kind in ("Sum", "Product"):
        body, var, lower, upper = children
        cls = sympy.Sum if kind == "Sum" else sympy.Product
        return cls(body, (var, lower, upper))
    if kind == "Limit":
        direction = node.limit_dir or "+-"
        return sympy.Limit(children[0], children[1], children[2], direction)
    if kind == "Order":
        return sympy.Order(children[0])
    raise TypeError(f"to_sympy() cannot convert a {kind!r} node")


def _expr_to_sympy(sympy, root, expand_parallel=True):
    # Memoise on expression values, not ``id(node)``: every ``.args`` access
    # materialises new Python wrappers for the same arena node, so id-keyed
    # memoisation misses shared DAG children and can expand exponentially.
    results: dict[Any, Any] = {}
    stack: list[tuple[Any, bool, list[Any]]] = [(root, False, [])]
    while stack:
        node, expanded, children = stack.pop()
        if not expanded and node in results:
            continue
        if expanded:
            results[node] = _build_sympy(
                sympy, node, [results[child] for child in children], expand_parallel
            )
            continue
        children = list(node.args)
        stack.append((node, True, children))
        for child in children:
            if child not in results:
                stack.append((child, False, []))
    return results[root]


def to_sympy(obj: Any, expand_parallel: bool = True) -> Any:
    """Converts a Zym expression, matrix or Python number to SymPy.

    ``sympy`` is imported lazily. With ``expand_parallel=True`` (default) a
    circuit ``Parallel`` becomes its exact rational impedance; with ``False``
    it becomes ``sympy.Function("Parallel")(...)`` so it can be converted back.
    """
    sympy = _sympy()
    core = _core()
    if isinstance(obj, core.Expr):
        root = obj
        if expand_parallel and _has_parallel(obj):
            root = obj.expand_parallel()
        return _expr_to_sympy(sympy, root, expand_parallel)
    if isinstance(obj, core.Matrix):
        return sympy.Matrix(
            [
                [to_sympy(entry, expand_parallel) for entry in row]
                for row in obj.tolist()
            ]
        )
    if isinstance(obj, core.IntMatrix):
        return sympy.Matrix(
            [[sympy.Integer(int(entry)) for entry in row] for row in obj.tolist()]
        )
    if isinstance(obj, bool):
        return sympy.true if obj else sympy.false
    if isinstance(obj, int):
        return sympy.Integer(obj)
    if isinstance(obj, Fraction):
        return sympy.Rational(obj.numerator, obj.denominator)
    if isinstance(obj, float):
        return sympy.Float(obj)
    if isinstance(obj, complex):
        return sympy.Float(obj.real) + sympy.I * sympy.Float(obj.imag)
    if isinstance(obj, str):
        return sympy.sympify(obj)
    if isinstance(obj, (list, tuple)):
        return type(obj)(to_sympy(item, expand_parallel) for item in obj)
    raise TypeError(f"to_sympy() cannot convert {type(obj).__name__}")


def _is_leaf(sympy, node) -> bool:
    constant_types = (
        type(sympy.pi),
        type(sympy.E),
        type(sympy.I),
        type(sympy.oo),
        type(sympy.S.NegativeInfinity),
        type(sympy.nan),
        type(sympy.zoo),
        type(sympy.EulerGamma),
        type(sympy.Catalan),
        type(sympy.GoldenRatio),
    )
    return isinstance(
        node,
        (
            sympy.Integer,
            sympy.Rational,
            sympy.Float,
            sympy.Symbol,
            sympy.NumberSymbol,
        )
        + constant_types,
    )


def _leaf_from_sympy(sympy, core, node, ctx):
    const_table = {
        id(sympy.pi): "pi",
        id(sympy.E): "E",
        id(sympy.I): "I",
        id(sympy.oo): "oo",
        id(sympy.S.NegativeInfinity): "neg_oo",
        id(sympy.nan): "nan",
        id(sympy.zoo): "zoo",
    }
    name = const_table.get(id(node))
    if name is not None:
        return ctx.import_expr(getattr(core, name))
    if isinstance(node, sympy.Integer):
        return ctx.import_expr(core.Integer(int(node)))
    if isinstance(node, sympy.Rational):
        return ctx.import_expr(core.Rational(int(node.p), int(node.q)))
    if isinstance(node, sympy.Float):
        bits = int(getattr(node, "_prec", 53) or 53)
        if bits > 53:
            sign, man, exponent, bc = node._mpf_
            # `sympy` may hand back a `gmpy2.mpz` mantissa. Convert to a Python
            # int first: `Fraction` would otherwise carry the mpz through as
            # its numerator, and the zym `Float` constructor only takes the
            # exact rational path for Python ints (it falls back to binary64).
            numerator = -int(man) if sign else int(man)
            value = Fraction(numerator) * (Fraction(2) ** int(exponent))
            dps = max(15, int(round(int(bc) * 0.3010299956639812)))
            return ctx.import_expr(core.Float(value, dps))
        return ctx.import_expr(core.Float(float(node)))
    if isinstance(node, sympy.Symbol):
        kwargs = {
            name: True
            for name in _ASSUMPTION_NAMES
            if getattr(node, f"is_{name}", None) is True
        }
        if kwargs.get("zero"):
            kwargs.pop("nonzero", None)
        try:
            return ctx.symbol(node.name, **kwargs)
        except ValueError:
            # The default context may already hold this name with different
            # (immutable) assumptions. Conversion must never fail because of
            # that; keep the existing symbol rather than refusing the bridge.
            return ctx.symbol(node.name)
    raise TypeError(f"from_sympy() cannot convert {type(node).__name__}")


def _inert_from_sympy(sympy, node):
    """Returns ``(kind, child_nodes, extra)`` for inert SymPy calculus nodes."""
    if isinstance(node, (sympy.Integral, sympy.Sum, sympy.Product)):
        kind = (
            "Integral"
            if isinstance(node, sympy.Integral)
            else "Sum"
            if isinstance(node, sympy.Sum)
            else "Product"
        )
        pieces = [node.function]
        sizes = []
        for limit in node.limits:
            pieces.extend(limit)
            sizes.append(len(limit))
        return kind, tuple(pieces), tuple(sizes)
    if isinstance(node, sympy.Limit):
        args = node.args
        direction = str(args[3]) if len(args) > 3 else "+-"
        return "Limit", (args[0], args[1], args[2]), direction
    if isinstance(node, sympy.Order):
        return "Order", (node.expr,), None
    return None, (), None


def _build_core(sympy, core, node, plan, children, ctx):
    kind = plan[0]
    if kind in ("Integral", "Sum", "Product"):
        ctor = {
            "Integral": core.Integral,
            "Sum": core.Sum,
            "Product": core.Product,
        }[kind]
        out = children[0]
        index = 1
        for size in plan[1] or ():
            if size == 1:
                out = ctor(out, children[index])
                index += 1
            else:
                out = ctor(out, children[index], children[index + 1], children[index + 2])
                index += 3
        return out
    if kind == "Limit":
        body, var, point = children
        return core.Limit(body, var, point, plan[1] or "+-")
    if kind == "Order":
        return core.Order(children[0])
    if kind == "Max":
        return core.custom_fun("Max", children)
    if plan[0] == "Relation":
        return core._rel(children[0], children[1], plan[1])
    if isinstance(node, sympy.Eq):
        return core.Eq(children[0], children[1])
    if isinstance(node, sympy.Add):
        return core.Add(*children)
    if isinstance(node, sympy.Mul):
        return core.Mul(*children)
    if isinstance(node, sympy.Pow):
        exponent = node.args[1]
        if isinstance(exponent, sympy.Rational) and exponent == sympy.Rational(1, 2):
            return core.sqrt(children[0])
        return core.Pow(*children)
    if isinstance(node, sympy.Function):
        name = node.func.__name__
        if name == "Parallel":
            return core.parallel(*children)
        target = _builtin_core(core).get(name)
        if target is not None:
            return target(*children)
        return core.custom_fun(name, children)
    raise TypeError(f"from_sympy() cannot convert {type(node).__name__}")


def _from_sympy_expr(sympy, core, root, ctx):
    results: dict[int, Any] = {}
    plans: dict[int, Any] = {}
    stack: list[tuple[Any, bool, list[Any]]] = [(root, False, [])]
    while stack:
        node, expanded, children = stack.pop()
        key = id(node)
        if key in results:
            continue
        if expanded:
            converted = [results[id(child)] for child in children]
            results[key] = _build_core(sympy, core, node, plans[key], converted, ctx)
            continue
        if _is_leaf(sympy, node) or not isinstance(node, sympy.Basic):
            results[key] = _leaf_from_sympy(sympy, core, node, ctx)
            continue
        plan_kind, pieces, extra = _inert_from_sympy(sympy, node)
        if plan_kind is not None:
            plans[key] = (plan_kind, extra)
            children = list(pieces)
        elif isinstance(
            node,
            (
                sympy.Eq,
                sympy.Ne,
                sympy.StrictLessThan,
                sympy.LessThan,
                sympy.StrictGreaterThan,
                sympy.GreaterThan,
            ),
        ):
            op = (
                "eq"
                if isinstance(node, sympy.Eq)
                else "ne"
                if isinstance(node, sympy.Ne)
                else "lt"
                if isinstance(node, sympy.StrictLessThan)
                else "le"
                if isinstance(node, sympy.LessThan)
                else "gt"
                if isinstance(node, sympy.StrictGreaterThan)
                else "ge"
            )
            plans[key] = ("Relation", op)
            children = [node.lhs, node.rhs]
        elif isinstance(node, (sympy.Add, sympy.Mul, sympy.Pow)):
            plans[key] = (type(node).__name__, ())
            children = list(node.args)
        elif isinstance(node, sympy.Max):
            # SymPy's Max is an Expr/BooleanFunction, not a sympy.Function.
            plans[key] = ("Max", ())
            children = list(node.args)
        elif isinstance(node, sympy.Function):
            plans[key] = ("Function", ())
            children = list(node.args)
        else:
            raise TypeError(f"from_sympy() cannot convert {type(node).__name__}")
        stack.append((node, True, children))
        for child in children:
            if isinstance(child, sympy.Basic) and id(child) not in results:
                stack.append((child, False, []))
    return results[id(root)]


def from_sympy(obj: Any, ctx: Any = None) -> Any:
    """Converts a SymPy object into the equivalent Zym expression/matrix.

    ``ctx`` selects the target :class:`zym.Context` (default: the process-wide
    one). ``sympy`` is imported lazily; the walk is iterative, so arbitrarily
    deep expressions are safe.
    """
    sympy = _sympy()
    core = _core()
    context = core.default_context() if ctx is None else ctx
    if isinstance(obj, sympy.MatrixBase):
        return core.Matrix(
            [
                [from_sympy(entry, ctx=context) for entry in row]
                for row in obj.tolist()
            ]
        )
    if isinstance(obj, bool):
        return context.import_expr(core.Integer(int(obj)))
    if isinstance(obj, int):
        return context.import_expr(core.Integer(obj))
    if isinstance(obj, Fraction):
        return context.import_expr(core.Rational(obj.numerator, obj.denominator))
    if isinstance(obj, float):
        return context.import_expr(core.Float(obj))
    if isinstance(obj, complex):
        value = core.Float(obj.real) + core.I * core.Float(obj.imag)
        return context.import_expr(value)
    if isinstance(obj, sympy.logic.boolalg.BooleanAtom):
        return bool(obj)
    if not isinstance(obj, sympy.Basic):
        raise TypeError(f"from_sympy() cannot convert {type(obj).__name__}")
    return _from_sympy_expr(sympy, core, obj, context)
