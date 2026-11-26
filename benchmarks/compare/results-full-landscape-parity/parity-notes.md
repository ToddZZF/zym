# Full-landscape parity pass — notes

One-repetition correctness campaign over the ask's plan (13 tags, 284
`(tag, family)` legs), run as

```sh
FL_OUT=benchmarks/compare/results-full-landscape-parity FL_RUNS=1 \
  FL_PLAN=benchmarks/compare/results-full-landscape-parity/plan.json \
  benchmarks/compare/run_full_landscape.sh
```

and reduced with `merge_full_landscape.py` (one run per pair) plus
`make_skips.py` for the pairs a leg cannot do.  No timing number from this
directory should be used for scoring: it is a correctness pass
(`FL_RUNS=1`, no warm-up isolation between legs).

Gate:

```sh
python3 benchmarks/compare/verify_p5ab.py \
  benchmarks/compare/results-full-landscape-parity/merged
# SUMMARY records=820 groups=111 mismatches=0 unverified_groups=0   (exit 0)
```

The first pass (before the fixes below) reported
`SUMMARY records=814 groups=111 mismatches=9 unverified_groups=0`; its
failure list is preserved in `failures-first-pass.tsv`.

## Harness bugs found and fixed

1. **giac `gbasis` order argument was silently ignored** (4 of the 9
   mismatches).  The driver passed `gen("tdeg", ctx)` as the order.  giac's
   `read_gbargs` only recognises an order given as a `gen` with subtype
   `_INT_GROEBNER`; a bare symbol is ignored and the call runs in a different
   order.  The returned 16-row (katsura4) / 32-row (katsura5) set was not even
   a Gröbner basis in GRevLex: an independent S-polynomial check gave 117 of
   120 nonzero remainders, and SymPy's reduced GRevLex basis of those same
   rows is exactly zym's 13-row basis (verified with
   `sympy.groebner(..., order='grevlex')`).  Fix: pass
   `change_subtype(gen(_REVLEX_ORDER), _INT_GROEBNER)`; giac's
   `_REVLEX_ORDER` is the graded reverse lexicographic order
   (`src/giac/index.h: total_revlex_is_greater`: total degree, then compare
   from the last variable with the smaller entry greater — the same order as
   cross_bench's GRevLex).  With the explicit order, giac's basis is already
   the reduced monic basis (7/13/22 rows) and matches zym byte-for-byte for
   all six variants.  The harness still interreduces and reports whether the
   raw basis was already reduced (it is, for every fixture).

2. **giac used the wrong katsura fixture for `groebner_*`.**  The driver's
   `katsura_system(n)` builds the square/standard katsura (`g_katsura_std_q`,
   quadratic equations indexed `1..n`), which belongs to `solve_poly_system`.
   cross_bench's `groebner_fp`/`groebner_q` use `g_katsura_q` (quadratic
   equations indexed `0..n-1`), as msolve/symbolica do.  Adding
   `katsura_gb_system` and switching the groebner cases to it was necessary
   for the signature to match at all.

3. **giac `sparse_mul_zp` was not implemented** (first pass: `no_records`).
   It now builds the two `sparse_terms` operands (duplicate exponents summed,
   as cross_bench's `normalize()` does), converts them with `e2r` and
   multiplies giac `polynome`s; the checksum is the nonzero coefficient count
   mod p.  Result: `982338` and `12341353`, byte-identical to zym.

4. **giac `numerical_roots` deg20 failed the maxres gate** (1 of the 9
   mismatches, `maxres=5.76637830818e-08` vs the plain `proot` output).  The
   fixture `x^20-55x^16+... = (u-1)(u-4)(u-9)(u-16)(u-25)` with `u=x^4`
   takes giac's `proot` composition shortcut: the quintic roots are exact and
   the 4th roots are extracted with double-precision `pow()`, leaving the
   roots ~160 ulp from the nearest doubles.  The leg now calls
   `proot(p, 30)` (giac's `rprec>50` path), converts the roots with giac's
   `evalf_double`, and applies up to 8 double-precision Newton steps
   (untimed harness code) so the reported residual is the f64 floor:
   `maxres=4.58385329694e-10` (deg10: `1.9860273226e-14`).  The `r*`/`s*`
   parity keys are within their existing tolerances; no tolerance was
   changed.

5. **ginacsym `--only-case gcd_zp` emitted nothing** (first pass:
   `no_records`).  The block was gated on `gcd_z` only.  Fixed to
   `gcd_z or gcd_zp`, with each emission guarded by its own case, so a
   `gcd_zp` run no longer leaks `gcd_z` records and vice versa.

6. **ginacsym `calc_limit` recorded wrong values** (4 of the 9 mismatches).
   GinacSym's `limit()` is a substitution front end; probed directly for
   `dir="+-"`, `"+"`, `"-"`:
   * `sin(x)/x` at 0 -> `0` (true value 1),
   * `(tan(x)-sin(x))/x^3` at 0 -> `0` (true value 1/2),
   * `exp(x+exp(-x))-exp(x)` at oo -> unevaluated `Limit(...)` (true value 0),
   * `x*log(x)` at 0 -> `-Infinity*x` (true value 0).
   Only `(1+1/x)^x` at oo is computed (`exp(1)`) and is still measured.  The
   other four variants now carry explicit skip records with that verified
   reason instead of wrong measurements.

7. **gmpy2 had no implementation for the D-A additions** (first pass:
   `no_records` for `univar_mul_z`, `fateman_z`, `fateman_zp`,
   `sparse_mul_zp`).  gmpy2 exposes no polynomial type; the harness performs
   the convolution with `gmpy2.mpz` coefficient arithmetic over the exact
   cross_bench fixtures (LCG coefficient stream, `(1+x+y+z)^d` times `f+1`,
   `sparse_terms`).  The reported checksums are identical to zym:
   `199/999/3999`, `4845/10626/20475/35960`, `10626/46376/135751`,
   `982338/12341353`.  Per-leg repetition counts were set so the slowest
   case (fateman_zp d=20, 57.8 s per multiply) stays inside the parity-pass
   budget; the timed number is recorded, not tuned.

8. **numpy had no records for the gpu-f32 / compile-variant pairs.**  Six
   pairs now carry explicit skip records (added with `make_skips.py`):
   the harness measures the cpu tier only, and NumPy has no compile phase
   (lambdify returns a closure, so zym's `nocpe`/`noreuse`/`scalar`
   instruction-selection variants have nothing to select).

## Reference-library conventions checked (no unresolved difference)

* `giac` order names: giac `revlex` == GRevLex (see item 1).  giac
  `gbasis(..., irem=p)` returns integer representatives of the modular
  basis rather than residues in `[0,p)`; `gb_signature` reduces them mod p
  before comparing, which is a representation detail, not a different value.
* `ginacsym` `limit()` limitation: documented per variant above; the
  library simply does not implement the series/l'Hôpital cases.
* `msolve` gbasis output: already the reduced monic basis; matches zym
  byte-for-byte for all six fp/q variants including katsura5_fp.
* `symbolica`, `sympy`, `msolve` reproduce zym's `solve_poly_system`
  checksums exactly (giac differs only in the last printed digits of the
  `r*` coordinates, inside the fixed 1e-12 absolute tolerance).

## Fixture notes

* Two distinct katsura fixtures exist in the catalog: `g_katsura_q`
  (`groebner_*`, quadratic equations `0..n-1`) and `g_katsura_std_q`
  (`solve_poly_system`, equations `1..n`).  They are different ideals; using
  the wrong one is exactly the kind of "byte-identical params, wrong
  fixture" mismatch this pass is for.
* The 4000-term `sparse_terms` operands each contain one repeated exponent
  (3999 unique after summing).  cross_bench's `normalize()` sums duplicates,
  so a harness that builds `dict(sparse_terms(...))` would silently use a
  different polynomial.  The gmpy2 and giac implementations sum duplicates;
  with that fixture an independent Python computation reproduces zym's
  `12341353` term count.
* Bare-integer checksums (`univar_mul_z`, `fateman_z`, `det_z`, ...) parse to
  no `key=value` pair, so the verifier compares them vacuously.  They were
  checked by hand against the zym records for every pair in this pass and
  are exact.

## Scope of changes

* `benchmarks/compare/run_python.py`: gmpy2 D-A implementations, ginacsym
  gcd filter, ginacsym calc_limit skips.
* `benchmarks/compare/harnesses/giac/driver.cc`: explicit `_REVLEX_ORDER`,
  `katsura_gb_system`, canonical reduced-basis computation and signature,
  `proot(p, 30)` + `evalf_double` + Newton polish, `sparse_mul_zp`.
* `benchmarks/compare/verify_p5ab.py`: **unchanged** (no tolerance was
  added, removed or loosened).
* Skips: 167 skip-only pairs, every one with an explicit harness reason
  (see `merged/verification.md`, section "Skips").
