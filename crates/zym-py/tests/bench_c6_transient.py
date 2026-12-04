"""Batch C6 benchmark: Python zero-copy transient batch vs a per-corner loop.

Ring oscillator, 256 PVT corners x 1,000 fixed steps.

    python crates/zym-py/tests/bench_c6_transient.py
"""

import time

import numpy as np

import zym


def ring_plan():
    stages = 5
    net = zym.NonlinearNetlist()
    vdd = net.node("vdd")
    net.add_param("vdd")
    net.add_param("beta_n")
    net.add_param("beta_p")
    net.add_vsrc(vdd, 0, "vdd")
    outs = [net.add_node() for _ in range(stages)]
    for stage in range(stages):
        gate = outs[-1] if stage == 0 else outs[stage - 1]
        net.add_mosfet_smooth(outs[stage], gate, 0, "beta_n", 0.45, 0.02, 0.05)
        net.add_pmos_smooth(outs[stage], gate, vdd, "beta_p", 0.45, 0.02, 0.05)
        net.add_capacitor(outs[stage], 0, 1e-13)
    ic = np.zeros(net.num_unknowns, dtype=np.float64)
    ic[outs[0] - 1] = 0.4
    plan = net.compile_transient_plan(method="bdf2", ic="explicit", ic_values=ic)
    return plan, outs[0] - 1


def main() -> None:
    plan, probe = ring_plan()
    n_corners = 256
    n_steps = 1000
    t_stop = 30e-9
    stride = n_steps + 1
    corners = np.empty((n_corners, 3), dtype=np.float64)
    for i in range(n_corners):
        t = i / (n_corners - 1)
        corners[i] = [
            1.6 + 0.4 * t,
            0.5e-3 * (4.0**t),
            0.2e-3 * (4.0**t),
        ]
    flat = np.ascontiguousarray(corners.reshape(-1))
    out = np.zeros(n_corners * stride, dtype=np.float64)

    def batch() -> None:
        plan.solve_fixed_step_into(
            flat, t_stop, n_steps, [probe], out, n_corners=n_corners
        )

    def per_corner() -> None:
        for corner in range(n_corners):
            plan.solve_fixed_step_into(
                np.ascontiguousarray(corners[corner]),
                t_stop,
                n_steps,
                [probe],
                out[corner * stride : (corner + 1) * stride],
                n_corners=1,
            )

    for _ in range(2):
        batch()
        per_corner()

    def timeit(run, iters=5):
        best = float("inf")
        for _ in range(iters):
            start = time.perf_counter()
            run()
            best = min(best, time.perf_counter() - start)
        return best

    best_batch = timeit(batch)
    best_loop = timeit(per_corner)

    solved = n_corners * n_steps
    print(
        f"ring oscillator: {n_corners} corners x {n_steps} steps "
        f"({solved} nonlinear solves)"
    )
    print(
        f"  zero-copy batch  {best_batch * 1e3:8.3f} ms  "
        f"{best_batch * 1e9 / solved:7.2f} ns/corner-step"
    )
    print(
        f"  per-corner loop  {best_loop * 1e3:8.3f} ms  "
        f"{best_loop * 1e9 / solved:7.2f} ns/corner-step"
    )
    print(f"  speedup {best_loop / best_batch:5.2f}x")


if __name__ == "__main__":
    main()
