# zym (Python bindings)

SymPy-ergonomic symbolic, circuit and Gröbner APIs on top of the Zym engine,
plus lock-free zero-copy numerical evaluation through the CPython Buffer
Protocol.

```python
import numpy as np, zym

s, R1, R2, C, gm = zym.symbols("s R_1 R_2 C gm")
H = zym.parse("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 * R_2)", circuit=True)

prog = zym.compile([H, H.diff(R1), H.diff(C)], vars=[s], params=[R1, R2, C, gm])
w = 2j * np.pi * np.logspace(0, 6, 100_000)
out = np.zeros((3, w.size), dtype=np.complex128)
prog.eval_complex_into([w], out, params=[1e-3, 1e3, 1e-9, 2e-3])
```

## Examples

[`examples/zym_python_demo.py`](../../examples/zym_python_demo.py) is a
self-checking end-to-end tour: symbols and LaTeX, circuit `parallel` folding,
calculus, fused multi-output compilation, zero-copy `eval_into` /
`eval_complex_into` / `eval_complex_soa_into`, pinned `SweepSession` sweeps,
the buffer-aliasing guards and timings.

```text
python examples/zym_python_demo.py
```

Build and install the extension in-place with:

```text
maturin build --release -m crates/zym-py/Cargo.toml -o target/wheels
pip install --force-reinstall target/wheels/zym-0.1.0-*.whl
```
