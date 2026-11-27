#!/usr/bin/env python3
"""Side-by-side demo: `zym.sympy_compat` vs real SymPy, in one process.

Both libraries are loaded at the same time and every task is written **once** as
a function of the module:

    def task(module):
        x, y = module.symbols("x y")
        return module.expand((x + y) ** 3)

    task(zym.sympy_compat)   # Zym engine
    task(sympy)              # SymPy

The demo prints both outputs next to each other, checks them for equivalence
(exactly where possible, numerically for transcendental results), and finally
times the same workloads with `zym.bench_vs_sympy`.

Run it through the uv project in this directory:

    cd examples/python
    uv sync
    uv run zym_vs_sympy_demo.py

(`uv sync` builds `zym` from `crates/zym-py` and installs NumPy and SymPy.)

Requires numpy and sympy. Every comparison is asserted, so a behavioural
regression fails the example instead of silently printing different results.
"""

from __future__ import annotations

import time

try:
    import numpy as np
except ImportError:  # pragma: no cover - the numerical section needs numpy
    raise SystemExit("this demo needs numpy: python -m pip install numpy") from None

try:
    import sympy
except ImportError:  # pragma: no cover - it is a side-by-side demo
    raise SystemExit("this demo needs sympy: python -m pip install sympy") from None

import zym
import zym.sympy_compat as zsp

SEP = "=" * 78


def section(title: str) -> None:
    print(f"\n{SEP}\n{title}\n{SEP}")


def show(label: str, zym_value, sympy_value, check: str) -> None:
    print(f"- {label}")
    print(f"    zym  : {zym_value}")
    print(f"    sympy: {sympy_value}")
    print(f"    check: {check}")


def verify(label: str, zym_expr, sympy_expr) -> None:
    result = zym.verify_with_sympy(zym_expr, sympy_expr)
    assert result.equivalent, (label, zym_expr, sympy_expr, result)
    show(label, zym_expr, sympy_expr, str(result))


def complex_key(value) -> tuple:
    value = complex(value)
    return (value.real, value.imag)


# ----------------------------------------------------------------------
# 1. Symbolic algebra
# ----------------------------------------------------------------------


def symbolic_task(module):
    x, y = module.symbols("x y")
    return {
        "expand((x + y)^3)": module.expand((x + y) ** 3),
        "factor(x^4 - 1)": module.factor(x**4 - 1),
        "cancel((x^2 - 1)/(x - 1))": module.cancel((x**2 - 1) / (x - 1)),
        "simplify(sin^2 + cos^2)": module.simplify(
            module.sin(x) ** 2 + module.cos(x) ** 2
        ),
        "together(1/x + 1/y)": module.together(1 / x + 1 / y),
        "diff(sin(x)*exp(x))": module.diff(module.sin(x) * module.exp(x), x),
    }


section("1. Symbolic algebra: same call, both libraries")
zym_symbolic = symbolic_task(zsp)
sympy_symbolic = symbolic_task(sympy)
for label in zym_symbolic:
    verify(label, zym_symbolic[label], sympy_symbolic[label])

# ----------------------------------------------------------------------
# 2. Simplification functions
# ----------------------------------------------------------------------


def simplification_task(module):
    x, y, z = module.symbols("simp_x simp_y simp_z")
    a, b = module.symbols("simp_a simp_b")
    positive = module.Symbol("simp_positive", positive=True)
    return {
        "simplify((x^2 + 2*x + 1)/(x + 1))": module.simplify(
            (x**2 + 2 * x + 1) / (x + 1)
        ),
        "simplify(sin^2 + cos^2 - 1)": module.simplify(
            module.sin(x) ** 2 + module.cos(x) ** 2 - 1
        ),
        "expand((x + y + 1)^3)": module.expand((x + y + 1) ** 3),
        "factor(x^4 - 1)": module.factor(x**4 - 1),
        "cancel((x^3 - 1)/(x - 1))": module.cancel((x**3 - 1) / (x - 1)),
        "together(1/x + 1/y + 1/z)": module.together(1 / x + 1 / y + 1 / z),
        "apart(1/(x*(x + 1)), x)": module.apart(1 / (x * (x + 1)), x),
        "collect(x*y + x*z + x, x)": module.collect(x * y + x * z + x, x),
        "trigsimp(sin^2 + cos^2)": module.trigsimp(
            module.sin(x) ** 2 + module.cos(x) ** 2
        ),
        "fu(sin(x)*cos(x))": module.fu(module.sin(x) * module.cos(x)),
        "powsimp(x^a*x^b, force=True)": module.powsimp(x**a * x**b, force=True),
        "powdenest((x^2)^(1/2), force=True)": module.powdenest(
            (x**2) ** module.Rational(1, 2), force=True
        ),
        "logcombine(log(x) + log(y), force=True)": module.logcombine(
            module.log(x) + module.log(y), force=True
        ),
        "expand_log(log(x*y), force=True)": module.expand_log(
            module.log(x * y), force=True
        ),
        "radsimp(1/sqrt(2))": module.radsimp(1 / module.sqrt(2)),
        "sqrtdenest(sqrt(3 + 2*sqrt(2)))": module.sqrtdenest(
            module.sqrt(3 + 2 * module.sqrt(2))
        ),
        "nsimplify(Float(0.3333333333))": module.nsimplify(
            module.Float(0.3333333333)
        ),
        "refine(sqrt(simp_positive^2))": module.refine(
            module.sqrt(positive**2)
        ),
    }


section("2. Simplification functions: same input, both libraries")
zym_simplified = simplification_task(zsp)
sympy_simplified = simplification_task(sympy)
for label in zym_simplified:
    zym_output = zym_simplified[label]
    sympy_output = sympy_simplified[label]
    check = zym.verify_with_sympy(zym_output, sympy_output)
    assert check.equivalent, (label, zym_output, sympy_output, check)
    print(f"  {label}")
    print(f"      zym  : {zym_output}")
    print(f"      sympy: {sympy_output}")
    print(f"      check: {check}")

# ----------------------------------------------------------------------
# 2. Calculus
# ----------------------------------------------------------------------


def calculus_task(module):
    x, n = module.symbols("calc_x calc_n")
    return {
        "integrate(x^2)": module.integrate(x**2, x),
        "integral_0^1 x^2": module.integrate(x**2, (x, 0, 1)),
        "limit(sin(x)/x, 0)": module.limit(module.sin(x) / x, x, 0),
        "summation(k, (k, 1, 10))": module.summation(n, (n, 1, 10)),
        "solve(x^2 - 4)": module.solve(x**2 - 4, x),
        "solve(Eq(x^2, 4))": module.solve(module.Eq(x**2, 4), x),
        "series(1/(1-x), 0, 4)": module.series(1 / (1 - x), x, 0, 4),
    }


section("3. Calculus: same call, both libraries")
zym_calculus = calculus_task(zsp)
sympy_calculus = calculus_task(sympy)
for label in ("integrate(x^2)", "integral_0^1 x^2", "limit(sin(x)/x, 0)", "summation(k, (k, 1, 10))"):
    verify(label, zym_calculus[label], sympy_calculus[label])
for label in ("solve(x^2 - 4)", "solve(Eq(x^2, 4))"):
    zym_roots = sorted((complex(r) for r in zym_calculus[label]), key=complex_key)
    sympy_roots = sorted((complex(r) for r in sympy_calculus[label]), key=complex_key)
    assert zym_roots == sympy_roots, (label, zym_roots, sympy_roots)
    show(label, zym_roots, sympy_roots, "identical roots")
series_label = "series(1/(1-x), 0, 4)"
print(f"- {series_label}")
print(f"    zym  : {zym_calculus[series_label]}")
print(f"    sympy: {sympy_calculus[series_label]}")
assert "O(" in str(zym_calculus[series_label]) and "O(" in str(sympy_calculus[series_label])
print("    check: both expand to order 4 (big-O term present)")

# ----------------------------------------------------------------------
# 3. Circuit transfer function
# ----------------------------------------------------------------------


def circuit_task(module):
    s, r1, r2, c, gm = module.symbols("s R_1 R_2 C gm")
    h = gm * r1 * r2 / (r1 + r2 + s * c * r1 * r2)
    return {
        "H(s)": module.cancel(h),
        "dH/dR_1": module.cancel(module.diff(h, r1)),
        "dH/dC": module.cancel(module.diff(h, c)),
        "expand(H)": module.expand(h),
    }


section("4. Circuit transfer function: same call, both libraries")
zym_circuit = circuit_task(zsp)
sympy_circuit = circuit_task(sympy)
for label in zym_circuit:
    verify(label, zym_circuit[label], sympy_circuit[label])

# ----------------------------------------------------------------------
# 4. Linear algebra (det, inverse, eigenvalues)
# ----------------------------------------------------------------------


def linear_task(module):
    a, b, c, d = module.symbols("la_a la_b la_c la_d")
    matrix = module.Matrix([[a, b], [c, d]])
    return {
        "symbols": {
            "a": a,
            "b": b,
            "c": c,
            "d": d,
        },
        "det": matrix.det(),
        "inv[0, 0]": matrix.inv()[0, 0],
        "eigenvals": matrix.eigenvals(),
        "integer_eigenvals": module.Matrix(
            [[2, 1, 0], [1, 2, 0], [0, 0, 3]]
        ).eigenvals(),
    }


section("5. Linear algebra: det / inverse / eigenvals")
zym_linear = linear_task(zsp)
sympy_linear = linear_task(sympy)
for label in ("det", "inv[0, 0]"):
    verify(label, zym_linear[label], sympy_linear[label])

print("- 2x2 symbolic eigenvals")
print(f"    zym  : {zym_linear['eigenvals']}")
print(f"    sympy: {sympy_linear['eigenvals']}")
# Compare the two root sets numerically at a concrete matrix.
zym_point = {
    zym_linear["symbols"]["a"]: 2,
    zym_linear["symbols"]["b"]: 1,
    zym_linear["symbols"]["c"]: 3,
    zym_linear["symbols"]["d"]: 4,
}
sympy_point = {
    sympy_linear["symbols"]["a"]: 2,
    sympy_linear["symbols"]["b"]: 1,
    sympy_linear["symbols"]["c"]: 3,
    sympy_linear["symbols"]["d"]: 4,
}
zym_roots = sorted(
    (complex(root.evalf(zym_point)) for root in zym_linear["eigenvals"]),
    key=complex_key,
)
sympy_roots = sorted(
    (
        complex(root.subs(sympy_point).evalf())
        for root in sympy_linear["eigenvals"]
    ),
    key=complex_key,
)
assert all(abs(a - b) < 1e-12 for a, b in zip(zym_roots, sympy_roots))
print(f"    at a=2, b=1, c=3, d=4: zym {zym_roots}")
print(f"                            sympy {sympy_roots}")
print("    check: identical eigenvalue multisets")

print("- 3x3 integer eigenvals")
zym_integer = {
    int(key): int(mult) for key, mult in zym_linear["integer_eigenvals"].items()
}
sympy_integer = {
    int(key): int(mult)
    for key, mult in sympy_linear["integer_eigenvals"].items()
}
assert zym_integer == sympy_integer, (zym_integer, sympy_integer)
show("integer_eigenvals", zym_integer, sympy_integer, "identical dicts")

# ----------------------------------------------------------------------
# 5. Numeric compilation: 100k-point fused Bode sweep
# ----------------------------------------------------------------------


def build_lambdified_bode(module):
    s, r1, r2, c, gm = module.symbols("bode_s bode_R1 bode_R2 bode_C bode_gm")
    h = gm * r1 * r2 / (r1 + r2 + s * c * r1 * r2)
    return module.lambdify(
        (s, r1, r2, c, gm),
        [h, module.diff(h, r1), module.diff(h, c)],
    )


section("6. Numeric lambdify (built once): fused 3-output 100k Bode sweep")
n = 100_000
omega = 2 * np.pi * np.logspace(0, 6, n)
s_array = np.zeros(n, dtype=np.complex128)
s_array.imag = omega
params = (1e-3, 1e3, 1e-9, 2e-3)

zym_bode = build_lambdified_bode(zsp)
sympy_bode = build_lambdified_bode(sympy)
zym_values = zym_bode(s_array, *params)
sympy_values = sympy_bode(s_array, *params)
worst = 0.0
for zym_plane, sympy_plane in zip(zym_values, sympy_values):
    zym_plane = np.asarray(zym_plane)
    sympy_plane = np.asarray(sympy_plane)
    worst = max(
        worst,
        float(
            np.max(
                np.abs(zym_plane - sympy_plane)
                / np.maximum(np.abs(sympy_plane), 1e-300)
            )
        ),
    )
assert worst < 1e-13, worst
for index in (0, n // 2, n - 1):
    zym_sample = complex(zym_values[0][index])
    sympy_sample = complex(sympy_values[0][index])
    print(
        f"    w={omega[index]:12.4e}  "
        f"zym ({zym_sample.real:.9g}{zym_sample.imag:+.9g}j)  "
        f"sympy ({sympy_sample.real:.9g}{sympy_sample.imag:+.9g}j)"
    )
print(f"    check: max relative error {worst:.3e} (< 1e-13)")


def best_time(fn, repeats=5):
    best = float("inf")
    for _ in range(repeats):
        start = time.perf_counter()
        fn()
        best = min(best, time.perf_counter() - start)
    return best


t_zym = best_time(lambda: zym_bode(s_array, *params))
t_sympy = best_time(lambda: sympy_bode(s_array, *params))
print(f"    zym   lambdify sweep: {t_zym * 1e3:7.3f} ms")
print(f"    sympy lambdify sweep: {t_sympy * 1e3:7.3f} ms")
print(f"    speedup: {t_sympy / t_zym:.2f}x")

# ----------------------------------------------------------------------
# 6. `zym.bench_vs_sympy`: same workload, timed and verified
# ----------------------------------------------------------------------


def bode_workload(module):
    func = build_lambdified_bode(module)
    return np.asarray(func(s_array, *params)[0])


def transfer_workload(module):
    s, r1, r2, c, gm = module.symbols("bench_s bench_R1 bench_R2 bench_C bench_gm")
    h = gm * r1 * r2 / (r1 + r2 + s * c * r1 * r2)
    h = module.cancel(module.expand(h))
    return module.cancel(module.together(module.diff(h, r1) + module.diff(h, c)))


def linear_workload(module):
    a, b, c, d, e, f = module.symbols(
        "bench_a bench_b bench_c bench_d bench_e bench_f"
    )
    matrix = module.Matrix([[a, b, c], [0, d, e], [0, 0, f]])
    inverse = matrix.inv()
    return (inverse[0, 0], inverse[1, 1], matrix.det(), len(matrix.eigenvals()))


section("7. bench_vs_sympy: end-to-end workload (build + run), verified and timed")
for workload, name in (
    (bode_workload, "bode-lambdify-100k"),
    (transfer_workload, "transfer-diff-cancel"),
    (linear_workload, "eigenvals-inv-3x3"),
):
    result = zym.bench_vs_sympy(workload, name=name, repeats=3)
    assert result.verified, result
    print(f"  {result}")

print(f"\n{SEP}")
print("all side-by-side checks passed")
print(SEP)
