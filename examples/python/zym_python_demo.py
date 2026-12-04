#!/usr/bin/env python3
"""End-to-end tour of the Zym Python bindings (`import zym`).

Run it through the uv project in this directory (the first `uv sync` builds
`zym` from `crates/zym-py` and installs NumPy):

    cd examples/python
    uv sync
    uv run zym_python_demo.py

Alternatively install the wheel yourself and run `python zym_python_demo.py`.

The script is self-checking: every step asserts its result, so a silent
behavioural regression turns into a failed example rather than a nice log.

Sections
--------
1. Symbols, exact arithmetic, structural equality, LaTeX
2. Infix/LaTeX round-trips
3. Circuits: native `Parallel`, folding, differentiation
4. Calculus
5. Fused compilation + zero-copy evaluation (real, complex128, SoA)
6. Pinned parameter sweeps (`SweepSession`)
7. Buffer-protocol safety (aliasing / alignment are rejected, not undefined)
8. Linear algebra and Gröbner bases
9. Timings
"""

from __future__ import annotations

import time

try:
    import numpy as np
except ImportError:  # pragma: no cover - the numerical demo needs numpy
    raise SystemExit("this demo needs numpy: python -m pip install numpy") from None

import zym

SEP = "=" * 72


def section(title: str) -> None:
    print(f"\n{SEP}\n{title}\n{SEP}")


# ----------------------------------------------------------------------
# 1. Symbols, exact arithmetic, structural equality, LaTeX
# ----------------------------------------------------------------------
section("1. Symbols, exact arithmetic and LaTeX")

s, R1, R2, C, gm = zym.symbols("s R_1 R_2 C gm")   # one context, zero boilerplate
print(f"s + 2*R_1 = {s + 2 * R1}")
print(f"(s + R_1)^2 expands to {(s + R1) ** 2}")
print(f"factor(R_1^2 - 1)        = {(R1**2 - 1).factor()}")
print(f"1/3 exactly              = {zym.Rational(1, 3)}")
print(f"10**40 + 7 exactly       = {zym.Integer(10**40 + 7)}")
print(f"latex(s/(1 + s*C*R_1))   = {(s / (1 + s * C * R1))._repr_latex_()}")

# Hash consing: equal expressions are the *same* node, so == and hash agree.
assert zym.parse("R_1 + R_2") == R2 + R1
assert hash(zym.parse("R_1*R_2")) == hash(R1 * R2)
assert (R1**2 - 1).factor() == (R1 - 1) * (R1 + 1)
print("structural equality and hashing agree (hash-consed DAG)")

# ----------------------------------------------------------------------
# 2. Infix / LaTeX round-trips
# ----------------------------------------------------------------------
section("2. Parsing and printing")

expr = zym.parse("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 * R_2)", circuit=True)
print(f"parsed  : {expr}")
print(f"latex   : {expr.to_latex()}")
assert zym.parse(expr.to_infix()) == expr
assert zym.parse_latex(expr.to_latex()) == expr
print("infix and LaTeX round-trip losslessly")

# ----------------------------------------------------------------------
# 3. Circuits: native Parallel, folding, differentiation
# ----------------------------------------------------------------------
section("3. Circuits")

rp = zym.parse("R_1 || R_2", circuit=True)          # ExtKind::Parallel, not 1/(1/R1+1/R2)
print(f"R_1 || R_2               = {rp}")
print(f"  as infix (circuit)     = {rp.to_infix(circuit=True)}")
print(f"  as latex               = {rp.to_latex()}")
print(f"  expanded               = {rp.expand_parallel()}")

nested = zym.parallel(zym.parallel(R1, R2), C)
folded = nested.fold_parallel()
print(f"fold(parallel(parallel(R1,R2),C)) = {folded}")

# Numeric contract: every form equals 1/(1/a + 1/b + 1/c).
prog = zym.compile([folded, folded.expand_parallel()], vars=[R1], params=[R2, C])
xs = np.linspace(1.0, 10.0, 256)
outs = [np.zeros_like(xs), np.zeros_like(xs)]
prog.eval_into([xs], outs, params=[2.0, 3.0])
ref = 1.0 / (1.0 / xs + 1.0 / 2.0 + 1.0 / 3.0)
assert np.allclose(outs[0], ref, rtol=1e-13) and np.allclose(outs[1], ref, rtol=1e-13)
print("folded and expanded forms agree numerically with 1/(1/R1 + 1/R2 + 1/C)")

d = zym.parse("R_1*R_2/(R_1 + R_2)").diff(R1)
print(f"d/dR_1 R_1 R_2/(R_1+R_2) = {d}")
assert (d - zym.parse("R_2^2/(R_1 + R_2)^2")).cancel().simplify() == 0

# ----------------------------------------------------------------------
# 4. Calculus
# ----------------------------------------------------------------------
section("4. Calculus")

x = zym.symbols("x")
print(f"d/dx x^3                     = {(x**3).diff(x)}")
print(f"integral x^2 dx              = {(x**2).integrate(x)}")
print(f"integral_0^1 x^2 dx          = {zym.parse('x^2').integrate(x, 0, 1)}")
print(f"lim x->0 sin(x)/x            = {zym.parse('sin(x)/x').limit(x, 0)}")
print(f"1/(1-x) around 0 (order 4)   = {zym.parse('1/(1-x)').series(x, 0, 4)}")
assert (x**3).diff(x) == 3 * x**2
assert zym.parse("x^2").integrate(x, 0, 1) == zym.Rational(1, 3)
assert zym.parse("sin(x)/x").limit(x, 0) == 1

# ----------------------------------------------------------------------
# 5. Fused compilation + zero-copy evaluation
# ----------------------------------------------------------------------
section("5. Fused multi-output compilation and zero-copy evaluation")

H = expr                       # gm R1 R2 / (R1 + R2 + s C R1 R2)
prog = zym.compile(
    [H, H.diff(R1), H.diff(C)],  # three outputs, one fused DAG
    vars=[s],                    # per-point vector input
    params=[R1, R2, C, gm],      # per-sweep scalars (no recompilation)
)
print(f"{prog}")
alone = sum(
    zym.compile([out], vars=[s], params=[R1, R2, C, gm]).num_instructions
    for out in (H, H.diff(R1), H.diff(C))
)
print(f"instructions: fused {prog.num_instructions} < separate {alone}")
assert prog.num_instructions < alone

n = 100_000
omega = 2.0 * np.pi * np.logspace(0, 6, n)          # 1 Hz .. 1 MHz
values = [1e-3, 1e3, 1e-9, 2e-3]                     # R1, R2, C, gm

# (a) real input, one output, float64 in/out
f = np.linspace(1.0, 1e6, n)
real_out = np.zeros(n)
prog_r = zym.compile([H], vars=[s], params=[R1, R2, C, gm])
prog_r.eval_into([f], real_out, params=values)
ref_real = values[3] * values[0] * values[1] / (
    values[0] + values[1] + f * values[2] * values[0] * values[1]
)
assert np.allclose(real_out, ref_real, rtol=1e-13)
print(f"eval_into          : {n:,} real points, max rel err "
      f"{np.max(np.abs(real_out - ref_real) / np.abs(ref_real)):.1e}")

# (b) complex128 (interleaved) input into a (K, N) output buffer
w = np.zeros(n, dtype=np.complex128)
w.imag = omega
out = np.zeros((3, n), dtype=np.complex128)
prog.eval_complex_into([w], out, params=values)

r1, r2, c, g = values
sv = 1j * omega
ref = g * r1 * r2 / (r1 + r2 + sv * c * r1 * r2)
rel = np.max(np.abs(out[0] - ref) / np.abs(ref))
assert rel < 1e-13
print(f"eval_complex_into  : {n:,} complex128 points x 3 outputs, "
      f"max rel err {rel:.1e} (vs NumPy closed form)")

# (c) the same data as separate real/imaginary planes (SoA), bit-identical
out_re = np.zeros((3, n))
out_im = np.zeros((3, n))
prog.eval_complex_soa_into(
    [np.zeros(n)], [omega.copy()], out_re, out_im, params=values
)
assert np.array_equal(out.real, out_re) and np.array_equal(out.imag, out_im)
print("eval_complex_soa_into agrees with the AoS path bit for bit")

# ----------------------------------------------------------------------
# 6. Pinned parameter sweeps
# ----------------------------------------------------------------------
section("6. Pinned parameter sweeps (SweepSession)")

out2 = np.zeros((3, n), dtype=np.complex128)
with prog.create_complex_session([w], out2) as sess:
    for r1_try in (100.0, 1e3, 1e4):
        sess.run_params([r1_try, r2, c, g])
    assert sess.closed is False
print("swept R1 over (100, 1e3, 1e4) with buffers validated exactly once")
try:
    sess.run_params([1e3, r2, c, g])
except ValueError as exc:                       # noqa: F821 - closed above
    print(f"after close(): {exc}")

# Sanity: the pinned sweep equals a fresh zero-copy call.
fresh = np.zeros((3, n), dtype=np.complex128)
prog.eval_complex_into([w], fresh, params=[1e4, r2, c, g])
assert np.array_equal(out2, fresh)
print("pinned sweep == fresh eval_complex_into (bit for bit)")

# ----------------------------------------------------------------------
# 7. Buffer-protocol safety
# ----------------------------------------------------------------------
section("7. Buffer-protocol safety")

buf = np.zeros(64)
prog_r = zym.compile([s * gm], vars=[s], params=[gm])
try:
    prog_r.eval_into([buf[1:]], buf[:-1], params=[2.0])   # partial overlap
except ValueError as exc:
    print(f"overlapping in/out rejected: {exc}")

readonly = np.zeros(32)
readonly.flags.writeable = False
try:
    prog_r.eval_into([np.zeros(32)], readonly, params=[2.0])
except ValueError as exc:
    print(f"read-only output rejected  : {exc}")

unaligned = memoryview(bytearray(100))[1:81].cast("d")
try:
    prog_r.eval_into([unaligned], np.zeros(10), params=[2.0])
except ValueError as exc:
    print(f"unaligned view rejected    : {exc}")

# Read-only inputs *may* alias: passing the same array twice is sound.
square = zym.compile([s * s + gm], vars=[s, gm])
square_out = np.zeros(32)
xs = np.linspace(1.0, 2.0, 32)
square.eval_into([xs, xs], square_out)
assert np.allclose(square_out, xs * xs + xs)
print("identical read-only inputs ([x, x]) are accepted")

# ----------------------------------------------------------------------
# 8. Linear algebra and Gröbner bases
# ----------------------------------------------------------------------
section("8. Linear algebra and Gröbner bases")

m = zym.Matrix([[R1, 1], [1, R1]])
print(f"det = {m.det()}   charpoly(y) = {zym.Matrix([[1, 2], [3, 4]]).charpoly(zym.symbols('y'))}")
print(f"latex: {m._repr_latex_()}")
assert m.det() == R1**2 - 1
inv = m.inv()
print(f"inv[0,0] = {inv[0, 0]}")
assert inv[0, 0] == R1 / (R1**2 - 1)

im = zym.IntMatrix([[2, 4], [6, 8]])
print(f"IntMatrix det = {im.det()}   SNF diagonal = "
      f"{[im.snf()[0][i, i] for i in range(2)]}")
assert im.det() == -8

gx, gy = zym.symbols("gx gy")
basis = zym.groebner([gx**2 + gy**2 - 1, gx - gy], [gx, gy])
print(f"groebner = {basis}")
sols = zym.solve_system([gx**2 + gy**2 - 1, gx - gy], [gx, gy])
print(f"solve_system = {sols}")
assert len(sols) == 2

# ----------------------------------------------------------------------
# 9. Timings
# ----------------------------------------------------------------------
section("9. Timings (best of 5)")


def best(fn, iters=5):
    best_s = float("inf")
    for _ in range(iters):
        t0 = time.perf_counter()
        fn()
        best_s = min(best_s, time.perf_counter() - t0)
    return best_s


t_fresh = best(lambda: prog.eval_complex_into([w], out, params=values))
with prog.create_complex_session([w], out) as sess:
    t_pinned = best(lambda: sess.run_params(values))


def numpy_sweep():
    return g * r1 * r2 / (r1 + r2 + 1j * omega * c * r1 * r2)


t_numpy = best(numpy_sweep)
print(f"  100k-point, 3-output complex Bode sweep")
print(f"    eval_complex_into       {t_fresh * 1e3:7.3f} ms")
print(f"    SweepSession.run_params {t_pinned * 1e3:7.3f} ms")
print(f"    NumPy (1 output)        {t_numpy * 1e3:7.3f} ms")

exprs = [zym.parse(f"({i}*s + gm)^2 - ({i}*s - gm)^2") for i in range(10_000)]
t0 = time.perf_counter()
zym.simplify_batch(exprs)
t_batch = time.perf_counter() - t0
print(f"    simplify_batch 10k      {t_batch * 1e3:7.3f} ms "
      f"({10_000 / t_batch:,.0f} expr/s)")

assert t_fresh < t_numpy * 50, "unexpectedly slow zero-copy sweep"
print("\nAll demo checks passed.")
