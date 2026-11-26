# `results-p5d4/item-logs`

Interleaved and standalone evidence for the Phase 5D.4 items. Every timing file is
a minimum over fresh processes; the tag loop is innermost in the interleaved
runs so host drift affects both trees alike.

| file | contents |
|---|---|
| `ab-p5d3-vs-p5d4.raw.jsonl` | one JSON record per run: `p5d3-1t`, `p5d3-16t`, `p5d4-1t`, `p5d4-16t`, five interleaved rounds over `simplify_fast_10k`, `det_z`, `groebner_fp` |
| `ab-p5d3-vs-p5d4.summary.tsv` | per `(case, params)` minimum of each leg, `p5d4/1t` regression ratio and the p5d4 16-thread speedup |
| `bench-p5d3-groebner-linalg-{1,16}.txt` | p5d3 checkout (`842110d`) `cargo bench --bench p5d_groebner_linalg` at one and sixteen Rayon threads |
| `bench-p5d-groebner-linalg-{1,16}.txt` | p5d4 tree, same bench, including the new `katsura5_fp`/`katsura6_fp` fixtures and the basis FNV digests |
| `det128-profile.txt` | temporary-instrumented `det_z` n=128 profile: prime count, wave count, reduction/LU/CRT split, 1t vs 16t |
| `f4-katsura-profile.txt` | `ZYM_F4F_DEBUG` stage totals and per-batch `s_rows/reducers/cols/pivots/cops/c_par/c_us` traces for katsura-5 and katsura-6 at 1t and 16t |
| `simplify-batch-profile.txt` | `simplify_fast_batch` design note plus the temporary-instrumented parallel/promote split and the clean 1t/16t series |

The `ZYM_*_PROFILE` instrumentation used for the profile logs was removed before
the final workspace-gate run; the kernel-hash manifest
(`results-p5d4/kernel-hashes-before.txt`) matches the measured tree.
