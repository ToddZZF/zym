"""Python zero-copy nonlinear DC batch vs a per-corner loop.

    python benchmarks/python/bench_nonlinear_dc.py
"""

import time
import numpy as np
import zym

net = zym.NonlinearNetlist()
vdd = net.node("vdd"); vin = net.node("vin")
net.add_param("vdd"); net.add_param("vin0"); net.add_param("beta"); net.add_param("vth"); net.add_param("rl")
net.add_vsrc(vdd, 0, "vdd"); net.add_vsrc(vin, 0, "vin0")
prev = vin
for _ in range(10):
    out = net.add_node()
    net.add_resistor(vdd, out, "rl")
    net.add_mosfet_smooth(out, prev, 0, "beta", "vth", 0.02, 0.05)
    prev = out
plan = net.compile_dc_plan()
n = 1000
t = np.linspace(0.0, 1.0, n)
corners = np.empty((n, 5))
corners[:, 0] = 1.6 + 0.4 * t
corners[:, 1] = 0.55 + 0.55 * t
corners[:, 2] = 8e-4 * 4.0 ** t
corners[:, 3] = 0.40 + 0.10 * t
corners[:, 4] = 2200.0 * 4.0 ** t
flat = np.ascontiguousarray(corners).reshape(-1)
buf = np.zeros(n * plan.unknowns)

def bench(f, iters=5):
    best = 1e9
    for _ in range(iters):
        s = time.perf_counter(); f(); best = min(best, time.perf_counter() - s)
    return best * 1e3

def batch():
    plan.solve_batch_into(flat, n, buf, "auto")

def loop():
    for i in range(n):
        plan.solve_single(np.ascontiguousarray(corners[i]), "auto")

# correctness: batch and loop agree
batch(); b1 = buf.copy(); loop(); b2 = buf.copy()
print("max batch-vs-single diff", np.max(np.abs(b1 - b2)))
tb = bench(batch)
tl = bench(loop, 3)
print(f"python zero-copy solve_batch_into: {tb:.3f} ms total, {tb*1e3/n:.3f} us/corner")
print(f"python single-corner loop:        {tl:.3f} ms total, {tl*1e3/n:.3f} us/corner, speedup {tl/tb:.2f}x")
