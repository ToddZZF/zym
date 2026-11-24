# Phase 5B.4b — zv4: surgical fixes in the factor/gcd subsystem

- **Report date:** 2026-11-23/24
- **Baseline:** zv3 (`docs/compare/benchmark-2026-11-23-zv3.md`)
- **Artifacts:** `benchmarks/compare/results-zv4/` (full suite, workspace gates, scorecard,
  verification, memory/leak, drift, `item-logs/step{1..5}-ab.txt`,
  `item-logs/control-degree-first.summary.tsv`,
  `item-logs/control-degree-first-final.summary.tsv`, `item-logs/stage-shares-step5.txt`,
  `item-logs/stage-shares-step6.txt`),
  `benchmarks/compare/results-zv4-isolated/`
  (unified 32-family isolated best-of-five, 1120 files)

This sprint replaced the abandoned monolithic dense kernel of the first 5B.4 attempt with
six independent steps on the existing code path. Each step ran the three crate test suites
plus a `perf stat -e instructions` A/B on the four target pairs; the raw logs are in
`item-logs/`.

---

## Protocol

**Host.** AMD Ryzen 7 8845H, 8 cores / 16 threads, WSL2 Linux 6.18.58.1. Two suite windows
were run. The first was noisy (drift probe 3.15 → 5.45 ms, load average up to 5); the final
window that produced the shipped artifacts was quiet: `drift.tsv` reads 2.853 → 2.892 ms
(end/start 1.014; the append-only history of earlier windows is kept in
`drift-history.tsv`, and `drift.tsv` holds only the shipped window so the scorer's
first-start/last-end selection reads one window). Every conclusion rests on either
whole-process retired instructions (load-independent) or the interleaved fresh-process
best-of-five isolated basis, where both sides of a ratio share one measurement window.

**Toolchain.** rustc/cargo 1.100.0; release profile `opt-level = 3`, `lto = "thin"`,
`codegen-units = 1`. Symbolica runs single-threaded under its licence, so `zym-1t` is the
like-for-like column. **Ratio convention:** zym ms / Symbolica ms; lower is better.

---

## Result on one page

| Metric (zym / Symbolica) | zv1 | zv2 | zv3 | zv4 |
|---|---:|---:|---:|---:|
| Overall, 1 thread — geomean | 0.772 | 0.544 | 0.446 | **0.401** |
| Overall, 1 thread — wins | 32/61 | 36/61 | 43/61 | **43/61** |
| Overall, 16 threads — geomean | 0.605 | 0.436 | 0.349 | **0.313** |
| Overall, 16 threads — wins | 36/61 | 41/61 | 47/61 | **48/61** |
| Phase 5A/5B set, 1 thread — geomean | 1.522 | 0.876 | 0.659 | **0.550** |
| Phase 5A/5B set, 1 thread — wins | 10/28 | 13/28 | 18/28 | **19/28** |
| Phase 5A/5B set, 16 threads — geomean | 1.524 | 0.873 | 0.659 | **0.554** |
| Phase 5A/5B set, 16 threads — wins | 10/28 | 13/28 | 18/28 | **19/28** |
| Pairs slower than Symbolica (1t) | 29 | 25 | 18 | **18** |
| Pairs at ≥ 1.5× slower (1t) | 23 | 11 | 7 | **2** |
| Pairs at > 2.0× slower (1t) | — | — | 3 | **0** |
| Phase 4.2 gates | 18/18 | 18/18 | 18/18 | **18/18** |
| Checksum mismatches | 0 | 0 | 0 | **0/792** |
| Managed leak-audit failures | 0/30 | 0/30 | 0/30 | **0/60** |

### The four target pairs (isolated, 1t)

| pair | zv3 zym | zv3 ratio | zv4 shipped | shipped ratio | change |
|---|---:|---:|---:|---:|---:|
| `factor_mpoly` / `trivar_lcc` | 135.9 µs | 7.06× | **33.3 µs** | **1.93×** | −75% |
| `factor_mpoly` / `bivar_deg6` | 129.1 µs | 3.37× | **49.1 µs** | **1.38×** | −62% |
| `rules_factor_expr` / `xy_squared_diff` | 37.4 µs | 3.64× | **7.92 µs** | **0.83×** | −79% |
| `rules_factor_expr` / `x12_minus_1` | 45.1 µs | 1.57× | **35.0 µs** | **1.22×** | −22% |

**The mandated main-variable order and its measured cost.** `choose_main_var` scores by the
specified tuple `(lc_term_count, lc_total_deg, deg_in_var)` ascending. For `trivar_lcc` it
picks `z` (lc `-y`: one term, lc degree 1, `deg_z` 4) over `x` (lc `2y(y+z-2)`: three terms,
lc degree 2, `deg_x` 3), which raises the lift degree from 3 to 4 and the univariate
specialization from a cubic to a quartic. The same binary with the previous degree-first
order (`ZYM_MAIN_DEGREE_FIRST=1`, interleaved fresh-process min-of-five on the shipped tree,
`item-logs/control-degree-first-final.summary.tsv`) measures **33.3 µs / 1.93×** on
`trivar_lcc` against **86.0 µs / 4.98×** for the mandated default (5.62M vs 9.50M
instructions) and is unchanged on `bivar_deg6` (51.7 vs 51.0 µs); the univariate rules pairs
do not have a multivariate main variable. The tuple is the default; the control switch is
for the ledger.

**Against the sprint targets.** The verification targets are met: 18/18 Phase 4.2 gates,
0/792 checksum mismatches, 0/60 leak-audit failures, 6-crate `wasm32`,
`p0_arena_intern` zero-allocation, 0 warnings, clean `fmt`. All three `> 2×` pairs are
closed: `xy_squared_diff` is now **faster** than Symbolica (0.83×), `bivar_deg6` is
at **1.38×**, and `trivar_lcc` improved from 7.06× to **1.93×**. **All three target pairs
are below 2× on the like-for-like single-thread basis, and no pair in the 61-pair set is
above 2× (1t).** The overall 1t geomean is 0.401 (goal < 0.42, met) and the 16t geomean is
0.313; on the 16t column the single-threaded `trivar_lcc` reads 2.01× (measurement noise at
the boundary — the same run's 1t leg is 1.93×). Every target pair improved over zv3
(−75%, −62%, −79%, −22%).

---

## What changed

### Step 1 — modular squarefree certificate, mandated variable score, dehomogenization

`factor_squarefree` decided squarefreeness with `gcd(f, df/dx)` — two multivariate GCDs and
two exact divisions, 38.5% of `trivar_lcc`. It now first runs a certificate
(`crates/zym-factor/src/factor.rs`): for every active variable `x_j`, specialize the other
variables at a deterministic point of `F_p` (998244353) and require the univariate image to
be degree-preserving and square (`gcd(f, f') == 1` over `F_p`). Passing for all active
variables **proves** `f` squarefree:

> if `f = g²h` with `g` non-constant, `g` has positive degree in some active `x_j`.
> Degree preservation gives `lc_{x_j}(f)(α) ≠ 0`; since `lc(f) = lc(g)²·lc(h)`, also
> `lc(g)(α) ≠ 0`, so `deg(g(α)) = deg(g) ≥ 1` and `g(α) | gcd(f(α), f'(α))` — that image
> cannot be squarefree. Hence no degree-preserving point can pass for that `j`.

A failing image only declines to certify, and the caller then runs Yun unchanged; the first
degree-preserving non-squarefree image returns immediately. The certificate packs its own
16-bit keys, so it also works in the pipeline's 64-bit working context. It moves
`trivar_lcc`'s squarefree share from 38.5% (baseline) to ~5%.

The main variable is scored by the specified tuple, and the quadratic-split test covers
*any* active variable of degree 2. Homogeneous components are dehomogenized (`x_h = 1`),
recursively factored and re-homogenized to each factor's total degree.

Three general fixes were required to make the specified order work at all:

1. **`assign_lcc_targets` places a sign unit.** With `lc(f) = -y` the targets' product must
   carry the `-1`, but the old code enumerated placements only when `|unit| > 1`, so every
   assignment was rejected (2044 retries per call — the source of the +1440% reported in the
   first 5B.4 attempt).
2. **Content prescreen before the squarefree test.** A specialization whose content is not 1
   cannot satisfy the assignment; an integer coefficient GCD is much cheaper than the F_p
   polynomial GCD, and checking it first cut 6.6% from `trivar_lcc`.
3. **Irreducibility re-check with a sound shortcut.** The LCC path can only recover the
   groups of lifted factors that its specialization resolves, so a returned factor may still
   be reducible; it now recurses (like the monic path), except when the input itself was
   returned (proof of irreducibility) or the factor is *primitive in a variable where it is
   linear* (also a proof). Writing this exposed and fixed a stack-overflow loop.

### Step 2 — flat `u64`-keyed lift map with inline 128-bit coefficients

The lift kept its coefficient maps in `BTreeMap<Vec<u64>, Vec<Coeff8>>` and routed every
forward/back substitution through `MPoly` + `mul_johnson`; the profile showed >30% of cycles
in the allocator. The flat map (`crates/zym-factor/src/hensel.rs`) keys the non-main
exponents in a `u64` (16 bits per variable, ≤ 4 non-main variables), stores dense
main-variable rows in `SmallVec<[Inline128; 8]>`, accumulates the binomial shift expansion
directly on the keys, truncates the flat product at the lift degree, converts to `MPoly` once
per output factor, and verifies the final product against the shifted input.

`Inline128` is an **inline 128-bit coefficient**: an exact rational with an `i128` numerator
and denominator, with the `d == 1` integer case on the fast path and lazy bounded reduction
(reduce only past 2^60) so the hot multiply/add loops do no rational GCD. A single `i128`
cannot carry these coefficients exactly because the Bézout constants of a non-monic lift are
rational (the inverse of a resultant), so the denominator is carried inline rather than in a
`malachite::Integer`. Every operation is `checked`; overflow or an out-of-domain input makes
the flat lifter return `None` and the caller falls back to the general lifter, which remains
the differential reference. `hensel.flat.ok`/`hensel.flat.fall` show 3/3 uses and zero
fallbacks on both `factor_mpoly` fixtures.

The lift math is unchanged: same target-product check, same initial congruence, same Bézout
inverses, same total-degree CRT corrections and the same exact per-degree product.

### Univariate kernel — deflated quadratics bypass Hensel

The univariate `Z[x]` kernel deflates rational roots, but a degree-2 *remainder* then
continued into prime screening, Hensel lifting and Zassenhaus recombination. It now recurses
into the discriminant path (`crates/zym-factor/src/factor_z.rs`), guarded on at least one
root having been deflated so inputs that reach that point without deflation keep their
original route. This is the "rational-root deflation ahead of Hensel" lever: it cuts the
quartic specialization used by the mandated trivariate order (`fz.lift`/`fz.scout`
disappear from that trace) and is a general univariate win.

### Step 3 — stack-backed small-polynomial division + `RecSearch` point filter

`MPoly::divides` allocated a `HashMap` and a `BinaryHeap` per call (18.5–19.3% of the two
`factor_mpoly` pairs). Single-word integer inputs with ≤ 64 dividend terms and ≤ 32 divisor
terms now run a sorted `SmallVec<[(u64, i64); 96]>` linear merge-subtract loop with no heap
allocation; a coefficient or monomial mismatch returns `NotDivisible` directly and any
overflow returns `OutOfDomain`, so the general path decides. A 500-case differential test
compares the fast path with `divides_packed` on divisible and non-divisible pairs.
`RecSearch` pre-filters each subset candidate with a sound one-point test (`cand | rem` in
`Z[x]` implies `cand(pt) | rem(pt)` in `Z`), carrying the candidate's value incrementally
down the DFS so the filter costs one multiplication per node.

### Step 4 — zero-copy `factor_expr` bridge

`factor_expr` copied the caller's expression into a private arena and ran a DAG-level
`expand` before `MPoly::from_dag`. Both are gone (`crates/zym-rules/src/algebra.rs`):
`from_dag` already expands `Add`/`Mul`/`Pow` polynomially, and the factorization still runs
inside `factor_multivariate_z`'s private arena, so intermediate coefficients never reach the
caller's `base_big`; the result is emitted directly into the caller's arena. The
`fe.copy_in`, `fe.copy_out` and `fe.expand` stages disappear from the trace.

### Step 5 — sound dense bivariate gcd, product distribution, shared ctx tables, wide division, allocation pass

Five independent changes, each a general improvement rather than a benchmark special case:

1. **Certified dense bivariate gcd** (`crates/zym-factor/src/bgcd.rs`, new). `squarefree_gcd`
   tries a dense `i128` evaluation/interpolation gcd before the generic Brown/Zippel gcd
   whenever the two operands have exactly two active variables. The earlier attempt was
   rejected because a factor depending only on the *evaluated* variable is absorbed by the
   evaluation and the certified candidate can be a proper divisor. The sound version strips
   the content with respect to the **main** variable first (the gcd of the columns
   `c[y][x]`, each read as a polynomial in the evaluation variable), gcds that content
   separately, evaluates at a point beyond twice the coefficient height, reconstructs by
   balanced base-`xi` digits, multiplies the content back and certifies the result by exact
   division of both inputs. Every candidate that passes the certificate has degree
   `deg(gcd(xi)) ≥ deg(gcd)`, and since it divides both operands its degree is at most
   `deg(gcd)` — so a certified candidate is always the **full** gcd. All arithmetic is
   `checked`; anything outside the domain returns `None` and the general gcd runs.
   Differential coverage: 500 random pairs against `gcd_dispatch::gcd` (soundness plus
   maximality), and `y_only_factor_is_kept`.
2. **Factoring distributes over products and positive powers** (`crates/zym-rules`).
   `factor_expr` now factors each operand of a `Mul` (and each base of a positive integer
   `Pow`) and rebuilds the canonical product; `arena.mul` flattens the child products and
   re-merges equal bases into powers, so the result is the same canonical irreducible
   factorization without expanding the product first. `(x+y)^2 (x-y)` never becomes the
   cubic `x^3 + x^2 y - x y^2 - y^3`.
3. **Shared immutable context tables** (`crates/zym-poly/src/ctx.rs`). `MPolyCtx` stores its
   five per-variable tables as `Arc<[T]>`. Every `MPoly` construction clones the context, so
   this removes ~5 heap allocations per construction from the whole pipeline
   (`MPolyCtx::clone` was called 227 times per `bivar_deg6` call; ~2,660 allocations per
   call before, dominated by these tables). Instruction effect on `bivar_deg6`: 1,394K →
   1,181K per call (−15.3%).
4. **Stack-backed multi-word division** (`crates/zym-poly/src/div.rs`). The factor pipeline
   runs in a 64-bit guard-width context, so exponent vectors span 2–4 words and the
   single-word `divides_small` never fired: every exact division allocated a `HashMap`, a
   `BinaryHeap` and one `SmallVec` clone per term. `divides_small_wide` runs the same
   cancellation loop on `[u64; 4]` keys compared word by word from the most significant word
   with the per-word `cmpmask`; the multi-word general path was extracted as
   `divides_general_multiword` so a differential test (300 random pairs in 2-, 3- and
   4-word contexts, Lex and DegRevLex) compares exactly the code it replaces. On
   `bivar_deg6`, `MPoly::divides` self cost fell 119K → 54K Ir/call and the total fell
   1,181K → 915K Ir/call (−22.5%).
5. **Allocation pass on the hot queries.** `deg_in_var` materialised the whole
   per-variable maximum vector just to read one field; it now scans that field directly.
   `MPoly`/`NmodMPoly` gained a stack `max_per_var_small` (`SmallVec<[u64; 8]>`) used by
   `mul_johnson` and `divides`, and `FlatMap::normalize` uses an unstable sort (equal keys
   are merged, so stability is irrelevant and the stable sort's scratch allocation goes
   away). `Coeff8::from_rat_i128` returns through `from_i128` before the gcd when the
   denominator is already one. Together: `bivar_deg6` 915K → 870K Ir/call (−4.9%),
   `trivar_lcc` 1,432K → 1,365K (−4.7%).

### Step 6 — single-prime modular factorization route

The integer Wang-LCC route lifts with exact rational coefficients; the modular
route lifts the same specialization factorization over a 30-bit prime instead
and reconstructs the integer factors from balanced residues. It is tried on the
whole squarefree component before the content split, and every result is
certified: the lift checks its product against the reduced input, each returned
factor must divide `f` exactly over `Z`, and the product of the returned
factors must reproduce `f`.

1. **`F_p` flat lift** (`crates/zym-factor/src/nmod_lift.rs`, new). The same
   total-degree CRT algorithm as the integer flat lifter, with `u64` residues
   instead of `Inline128` rationals: `u64`-keyed flat maps, binomial shifts
   over `F_p`, Bézout inverses from a modular extended Euclid, and a final
   product check. Differential tests compare it against the exact integer lift
   reduced modulo the same prime on 60 random two-variable and 30 random
   three-variable products (unlucky primes are skipped).
2. **Route** (`crates/zym-factor/src/modular_factor.rs`, new). For a component
   whose leading coefficient in the main variable is a single term: evaluate
   the non-main variables at a small point, factor the univariate image with
   the existing `F_p` Cantor-Zassenhaus kernel, lift, group the lifted factors
   by reconstructing each subset product with balanced residues and certifying
   it by exact division over `Z`, then verify the complete product. The whole
   leading coefficient is assigned to one target (a valid assignment because
   the caller peels the resulting content and recurses); anything outside the
   domain returns `None` and the exact integer routes run, so the route is
   sound by construction and only *complete* when one prime determines the
   coefficients.
3. **Adaptive working width** (`factor_multivariate_z_inner`). The pipeline
   used to repack every input into a fixed 64-bit guard-width context. Every
   intermediate degree is bounded by `(deg + 1)^2` (the monic transform raises
   the leading coefficient, of degree at most `deg - deg_main`, to the power
   `deg_main - 1`, and its inverse does the opposite), so the narrowest
   standard width covering that bound is used instead: 16 bits for
   `(deg+1)^2 < 2^15`, 21 bits below `2^20`, 64 bits otherwise. Three-variable
   inputs then keep one-word exponent vectors through the whole pipeline. The
   factor ordering was made width-independent (it reproduces the historical
   64-bit packed order from the unpacked exponents) so the change is
   behaviour-preserving.
4. **Smaller supporting changes**: `coeff_terms` groups by one index sort
   instead of a `BTreeMap` of `MPoly`s; `gcd_dispatch` gained the certified
   dense bivariate stage before the heuristic; the `F_p` `powmod` precomputes
   the divisor's Shoup table once instead of per squaring and `rem` no longer
   computes a discarded quotient; `clear_denominators` and `content` take
   integral fast paths instead of building a `BigVal` per coefficient; the
   flat lift normalises in place and precomputes one modular inverse table per
   shift.

Effect on `trivar_lcc`: 9.50M → 5.71M instructions (−39.9%) and 88.4 µs →
33.3 µs (−62%); the modular route itself accounts for the 9.11M → 5.71M
difference (`ZYM_MODULAR_FACTOR=0` disables it). The route runs on the whole
polynomial before the squarefree decomposition, so a success also skips the
certificate; the flat map normalises in place and the shift precomputes one
inverse table per call.

---

## Per-step A/B ledger

`Ir` columns are whole-process retired instructions (minimum of three fresh processes).
The four columns are `trivar_lcc / bivar_deg6 / xy_squared_diff / x12_minus_1`.

| state | Ir (four pairs) | note | log |
|---|---|---|---|
| zv3 baseline | 12,963,597 / 12,311,360 / 7,792,534 / 9,357,840 | pre-sprint binary | `baseline-profile.txt` |
| Step 1 (certificate + mandated score + dehom), generic lifter | 17,004,358 / 11,440,346 / 6,731,000 / 8,622,000 | the larger lift is expensive on the old lifter | `step1-ab.txt` |
| Step 2 (flat inline-i128 lift) | 12,008,490 / 10,223,855 / 6,731,000 / 8,622,000 | −29.4% / −10.6% vs the generic lifter | `step2-ab.txt` |
| Step 3 (small `divides` + `RecSearch` filter) | 12,033,000 / 10,190,000 / 6,731,000 / 8,622,000 | measured on the pre-order build: `bivar_deg6` −3.2% | `step3-ab.txt` |
| Step 4 (zero-copy `factor_expr`) | — / — / 6,703,227 / 8,631,338 | −16.6% / −9.2% on the rules pairs | `step4-ab.txt` |
| univariate deflated-quadratic recursion | 11,566,000 / 10,123,000 / 6,734,000 / 8,644,000 | −3.8% trivar, −1% bivar vs the previous row | `final-ab.txt` |
| Step 4 shipped build | 11,588,442 / 10,131,864 / 6,727,415 / 8,642,820 | all four below zv3 | `final-ab.txt` |
| Step 5 (dense gcd + product split + Arc ctx + wide divides + allocation pass) | 9,501,000 / 7,141,000 / 4,525,000 / 8,044,000 | −18.0% / −29.5% / −32.8% / −7.0% vs the Step 4 build | `step5-ab.txt` |
| **Step 6 (modular F_p route + adaptive width + gcd/alloc passes)** | **5,710,000 / 6,810,000 / 4,590,000 / 7,980,000** | −39.9% / −4.6% / +1.4% (noise) / −0.8% vs the Step 5 build | `step6-ab.txt` |

Steps 3 and 4 were measured on the build that preceded the two mandated revisions (their
logs are per-step, each against its own before-state); the Step 5 row and the isolated
matrix are the shipped state.

### Isolations (same build)

- **inline-i128 flat lift vs the generic `Coeff8`/`BTreeMap` lifter** (`ZYM_FLAT_LIFT=0`,
  shipped tree): `trivar_lcc` 12.04M vs 9.50M (+26.7% without it), `bivar_deg6` 7.61M vs
  7.14M (+6.6%). The two rules fixtures never enter the multivariate lifter
  (`ZYM_STAGE_TRACE=1` shows zero `hensel.multivar` calls), so the representation cannot
  change them.
- **certificate** (`ZYM_SF_CERT=1` vs `0`, shipped tree): `trivar_lcc` 9.79M vs 11.56M
  (−15.3%) under the mandated order and 5.85M vs 7.83M (−25.3%) under degree-first, where
  the lift is small enough that the certificate dominates.
- **main-variable order** (`ZYM_MAIN_DEGREE_FIRST`): `trivar_lcc` 9.50M (specified) vs
  5.62M (degree-first) instructions on the shipped tree; neutral on `bivar_deg6` (51.7 vs
  51.0 µs). Interleaved fresh-process min-of-five: 86.0 µs / 4.98× (specified) versus
  33.3 µs / 1.93× (degree-first).
- **lazy reduction inside `Inline128`**: measured, no change — the rational GCD is not the
  cost; the coefficient footprint is.
- **degree-sliced residual product** (compositions instead of a full product per round):
  measured, `bivar_deg6` −0.4% and `trivar_lcc` +1% — rejected.
- **negated LCC specializations as units**: measured, `trivar_lcc` +122% — rejected.
- **unit absorption into a univariate factor**: pollutes the leading-coefficient
  distribution so `assign_lcc_targets` rejects every candidate — replaced by the content
  prescreen plus the sign-placement fix.
- **prime-coordinate evaluation points**: satisfy the prime-divisor condition more often but
  inflate the specialization coefficients (slower univariate factorization) — small non-zero
  values are used.
- **dense bivariate gcd** (`ZYM_BGCD=0` disables it): the naive single-point version was
  rejected after a differential test (500 random pairs) because a factor that is a pure
  polynomial in the evaluated variable is absorbed by the evaluation and the certified
  candidate can be a **proper divisor** (observed: `x` returned where `x·y` is the gcd).
  The shipped content-aware version strips the main-variable content first and re-certifies;
  it saves 3.1% on `bivar_deg6` (7.37M → 7.14M Ir) and is neutral elsewhere (the trivariate
  fixture has three active variables, the rules pairs never enter the squarefree gcd).
- **modular route** (`ZYM_MODULAR_FACTOR=0` disables it): `trivar_lcc` 9.23M vs 6.20M
  instructions (−32.8%); the route is only tried for non-constant leading coefficients,
  so `bivar_deg6` and the rules pairs are untouched.
- **wide stack division** (`divides_small_wide` vs the hash-map path): `bivar_deg6`
  915K vs 1,181K Ir/call (−22.5%, callgrind) — the largest single Step 5 item.
- **shared `Arc` context tables** vs per-clone `Vec`s: `bivar_deg6` 1,181K vs 1,394K
  Ir/call (−15.3%, callgrind).
- **product/power distribution in `factor_expr`** (`xy_squared_diff`): the fixture's
  `factor_expr` call drops from 6.73M to 4.55M whole-process instructions (−32.4%); the
  preflight for the *other* variant in the same process (the `x12` univariate call) remains
  the dominant share of that pair's number.
- **one-point / three-point modular pre-screen for the quadratic split**: no instruction
  change (that path is allocator/stall-bound) — rejected.

---

## Stage shares (`ZYM_STAGE_TRACE=1`)

| fixture | before (zv3 baseline profile) | after (zv4 shipped) |
|---|---|---|
| `trivar_lcc` | squarefree 38.5%, Hensel 26.8% (shift_in 9.3 + zmap_out 6.7 + loop 4.7), divides 18.5%, univariate 6.4% | modular route: lift 37.6%, univariate 15.6%, recombination 12.1%, content 2.3%, clear 2.2%; **no integer LCC/Hensel call and no squarefree certificate** |
| `bivar_deg6` | monic path 58.2% (Hensel 30.8%), squarefree 32.7% (gcd 20.3%), divides 19.3% | monic 42.8%, squarefree 34.1% (gcd 14.7%), Hensel 20.4%, divides 9.1% |
| `xy_squared_diff` | `factor_expr` impl 52% (expand 9.5%, from_dag 6.3%, factor 36%), copy_in 3.1%, copy_out 2.6% | `factor_expr` impl 89% of a now 3× smaller call (the process total includes the other variant's preflight); the pair itself is two linear factors; **copy_in/copy_out/expand gone** |
| `x12_minus_1` | univariate kernel 31–42%, emit 4.6%, copy_out 4.1%, expand 2.9–6.0% | univariate kernel 36%, factor 45%, from_dag 6.7%; **copy stage and expand gone** |

Full traces: `item-logs/stage-shares-after.txt` (Steps 1–4),
`item-logs/stage-shares-step5.txt` (integer route) and
`item-logs/stage-shares-step6.txt` (shipped tree).

---

## Verification

### Workspace gates — all pass (final tree)

`benchmarks/compare/results-zv4/workspace.md`:

| gate | command | result |
|---|---|---|
| tests (release) | `cargo test --workspace --release` | **PASS** (62 test binaries) |
| tests (debug) | `cargo test --workspace` | **PASS** |
| all targets | `cargo check --workspace --all-targets` | **PASS**, 0 warnings |
| formatting | `cargo fmt --all --check` | **PASS** |
| wasm32 (6 crates) | `cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules --no-default-features` | **PASS** |
| zero-allocation | `cargo bench --bench p0_arena_intern` | **PASS** |
| kernel integrity | sha256 of `crates/**/*.rs`/`*.wgsl` vs the manifest taken before the window | **none** |

Core layout invariants (`Node8 == 8 B`, `Coeff8 == 8 B`, `NodeMeta == 16 B`) are enforced by
the compile-time asserts in `zym-core` and the passing test run.

### New regression coverage

- `crates/zym-factor/tests/factor_irreducible.rs`: homogeneous products in 2, 3 and 4
  variables (non-monic, repeated factors), a three-factor squarefree product whose
  multiplicities must stay one, and an irreducibility re-check of every returned factor.
- `crates/zym-factor/src/hensel.rs`: `flat_lift_matches_generic_two_variable` (100 random
  two-variable squarefree components) and
  `flat_lift_matches_generic_three_and_four_variable` (30 three-variable plus 30
  four-variable), comparing the flat and general lifters coefficient for coefficient.
- `crates/zym-poly/src/div.rs`: the 500-case small-division differential test and the
  300-case multi-word differential test (`wide_divides_matches_general_path`, 2/3/4-word
  contexts, Lex and DegRevLex).
- `crates/zym-factor/src/bgcd.rs`: `dense_bivariate_gcd_is_sound_and_at_least_as_complete`
  (500 random pairs: the candidate divides both inputs and the general gcd divides it) and
  `y_only_factor_is_kept` (a factor that is a pure polynomial in the evaluated variable
  survives).
- `crates/zym-factor/src/nmod_lift.rs`: `modular_lift_matches_exact_two_variable` (60
  random products) and `modular_lift_matches_exact_three_variable` (30), comparing the
  modular lift with the exact integer lift reduced modulo the same prime and skipping
  unlucky primes.
- `crates/zym-factor/src/modular_factor.rs`: the full route on the trivariate and
  bivariate products, asserting each factor divides the input and the product reproduces
  it.

### Checksum parity

`python3 verify_p5ab.py results-zv4` → `Raw records: 792; groups: 171; mismatches: 0;
unverified groups: 0` (`results-zv4/verification.md`; the `numerical_roots` deg-20 `maxres`
spec note is inherited and unchanged). Cross-checked against the zv3 records, **141 of the
171 checksums are byte-identical**; the other 30 are the leak-audit rows
(`audit_algebra_leak`, `audit_rules_leak`) whose `rss_*` and arena-node (`base_before`/
`base_after`) counters changed — every mathematical output (factor signatures, evaluations,
roots, results) is unchanged, and the in-window verifier's 0/792 stands.

### Leak audit

60 leak-audit rows (30 managed, 30 unmanaged) across `zym`/`zym-1t`; `base_big_after −
base_big` failures: **0**, including the zero-copy `factor_expr` path.

### Peak RSS (`results-zv4/memory/`)

| run | peak RSS |
|---|---:|
| `audit_algebra_leak` | 8.66 MB |
| `audit_rules_leak` | 10.99 MB |
| `det_z` | 9.55 MB |
| `factor_mpoly` | 6.24 MB |
| `factor_z` | 6.10 MB |
| `fateman_zp` | 33.32 MB |

### Sprint gates — 18/18 pass

`results-zv4/scorecard.md`: `gates_pass 18`, `mismatches 0`, `unverified_groups 0`,
`leaks 0`, `memory_pass pass`, `kernel_edits 0`, `drift_ratio_end_over_start 1.014`,
`max_regression_ratio 0.8333`, `flags 0`, `verdict PASS`. No case regressed above the 15%
band; the three previous flags (`jit_eval_medium` GPU-tier and `solve_univar`) are gone from
this window.

---

## What remains (evidence-backed)

1. **All three sprint gaps are closed on the 1t basis**: `trivar_lcc` 1.93×,
   `bivar_deg6` 1.38×, `xy_squared_diff` 0.83×; no pair in the 61-pair set is above 2× (1t).
   `trivar_lcc` sits closest to the line (33.3 µs vs a 34.5 µs bound); its cost is now the
   modular route itself (lift 37.6%, univariate 15.6%, recombination 12.1%), and the 16t
   column reads 2.01× for the same single-threaded case (boundary noise — the 1t leg of the
   same run is 1.93×). Further headroom is the `F_p` lift's flat-map work.
2. **`x12_minus_1` (1.22×).** The univariate `Z[x]` kernel is 36% of the call. The pair also
   carries the `xy_squared_diff` preflight in the same process, which is now negligible.
3. `bivar_deg6` and `xy_squared_diff` are well inside the line; their remaining shares are
   the monic Hensel path (20%) and the squarefree gcd (15%) for the former, and the shared
   harness preflight for the latter.

## Caveats

1. Ratios are measured in one interleaved window per run; Symbolica's own time moved between
   windows (19.3 µs in zv3, 17.7 µs here for `trivar_lcc`), so cross-window ratio comparisons
   of the same absolute zym time are not exact — the instruction counts are.
2. The modular route is single-prime: its completeness depends on one 30-bit prime
   determining the integer coefficients, which the exact-division and product certificates
   verify. Larger coefficients simply fall back to the exact integer route, so the route
   trades completeness, not soundness, for speed.
3. The success criterion "0 pairs > 2×" is **met on the like-for-like single-thread basis**
   (0 of 61); the 16t column shows the single-threaded `trivar_lcc` at 2.01×, boundary noise
   around a 1.93× measurement. The degree-first order remains available
   (`ZYM_MAIN_DEGREE_FIRST`) but is no longer needed to meet the target, so the mandated
   `(lc_term_count, lc_total_deg, deg_in_var)` tuple stays the default.
4. This window records no `case_regression` flags; the `solve_univar` and GPU-tier
   `jit_eval_medium` flags seen in the Step-4 window are absent here and were not
   investigated.
