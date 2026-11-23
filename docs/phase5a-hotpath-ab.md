# Phase 5A — p0 hot-path A/B check

Goal: confirm that `Op::Ext` adds no measurable work to the `Add`/`Mul`
cache-hit paths used by `benches/p0_arena_intern.rs`.

## Method

The repository is not under git, so the pre-change baseline was reconstructed
by copying the workspace and reverting **only the hot-path-executed deltas**
added by Phase 5A:

- `Op::from_u8` restored to the original `match v & 7` form;
- the `has_float`-gated `fold_numeric` calls removed from `add_impl` and
  `mul_impl`;
- the `intern_node` Ext guards removed.

Everything else (the `Op::Ext` enum/flag, the `ext` side-table field, the
assumption module, the solver, ...) stayed in place, so the baseline includes
the struct-layout changes the feature requires. Both trees were built in
release mode and ran the same `examples/ab_hotpath.rs` workload:

- 100,000 warmup calls per case;
- 9 timed trials of 1,000,000 cache-hit calls for
  `add([x, y])`, `mul([sum, x])` and `add([2x, 2x])`;
- the minimum of the 9 trials reported per process;
- ABBA interleaving (`BASE, CUR, CUR, BASE`) pinned with `taskset -c 3`.

Two measurements were taken:

1. `perf stat -e instructions` over the fixed workload (deterministic and
   immune to frequency scaling).
2. Wall-clock minima over 4 ABBA rounds (40 samples per variant).

## Results

Instruction counts (min of 3 independent runs over 27.3M calls):

| Variant | Instructions | Per call |
|---|---:|---:|
| baseline | 98,008,530,938 | — |
| current | 98,172,955,028 | +6.0 |

The delta is ~0.17% of the ~3,600 instructions per call. Of those six
instructions, ~5 are the single relaxed `has_float` load/test/branch and ~1 is
the new `from_u8` bounds check.

Wall-clock ABBA minima (ns/call):

| Case | Baseline | Current |
|---|---:|---:|
| `add` | 202.5 ns | 194.6 ns |
| `mul` | 221.7 ns | 211.0 ns |
| `add_like` | 574.2 ns | 570.3 ns |

Paired current/baseline ratios were 0.962 (`add`), 0.967 (`mul`) and 0.997
(`add_like`). Across earlier ABBA rounds the same ratios ranged from 0.962 to
1.043 with no consistent direction (the 1.04 outlier appeared only for `mul`
and reversed in the next run). The host drifts by ±10% between processes, so
the wall-clock differences are noise; the instruction counts and the
`p0_arena_intern` zero-allocation assertions are the stable signals.

## Conclusion

The fast path contains no `Op::Ext` branch. The only added per-call work is one
relaxed atomic load plus a predicted branch, and the zero-allocation red line
still passes. No hot-path regression was found.
