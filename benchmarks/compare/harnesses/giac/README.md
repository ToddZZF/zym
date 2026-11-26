# giac leg — build and coverage notes

Wrapper: `./run --only-case <family> --tag giac` (JSONL on stdout, build
progress on stderr).  Each `(family, params)` spec runs in a fresh process
under `timeout` (`GIAC_CASE_TIMEOUT`, default 120 s); a timeout is emitted as
an explicit `{"skipped": "timeout after Ns (giac case limit)"}` record.
Inside the process the driver does one untimed warm-up and then the timed
reps; the campaign's five fresh processes give the minimum over processes.

## Building libgiac from /home/todd/Code/giac-2.1.0

The build uses the private sysroot assembled in
`/tmp/full_landscape/sysroot` (GMP 6.3.0, MPFR 4.2.2) and installs nothing
system-wide:

```sh
source /tmp/full_landscape/sysroot/env.sh
cd /home/todd/Code/giac-2.1.0
export CXXFLAGS="-g -O2 -U_GLIBCXX_ASSERTIONS -include libintl.h"
./configure --prefix=/tmp/full_landscape/giac-install \
  --disable-pari --disable-ntl --disable-gc --disable-ao --disable-lapack \
  --disable-ecm --disable-bernmm --disable-cocoa --disable-glpk \
  --disable-samplerate --disable-curl --disable-fltk --disable-gettext \
  --disable-nls --disable-micropy --disable-quickjs --disable-debug
make clean && make -j4
```

`libgiac.so.0.0.0` (189 MB) lands in `src/.libs/`.  The GUI/readline binaries
(`icas`, `aide`) fail to link at the end of `make` because libgiac leaves
`giac::control_c()` undefined by design; the library and `xcas`/`hevea2mml`
build successfully, which is what this harness needs.  The driver supplies
its own exported `control_c()`.

Three build traps were hit and are worth recording:

* `-include libintl.h` is required with GCC 15: `mathml.cc` includes
  `<iomanip>` before anything declares `bindtextdomain`/`textdomain`, and
  libstdc++'s `messages_members.h` references them unconditionally.
* `CXXFLAGS=` must not be passed on the `make` command line: `configure.ac`
  appends `-U_GLIBCXX_ASSERTIONS -DUSE_OBJET_BIDON -fno-strict-aliasing
  -DGIAC_GENERIC_CONSTANTS -DTIMEOUT` to `CXXFLAGS`, and overriding it
  silently builds a library without the `gen` constant initialisers.  The
  result is a library where `x+x` prints `x+x` and `simplify(x+x)` returns 0.
* `gen`'s layout is chosen by `first.h` from `SIZEOF_VOID_P`, which normally
  arrives through `config.h` (included first by `giacPCH.h`).  A translation
  unit that includes `<giac/giac.h>` directly must therefore pass
  `-DSIZEOF_VOID_P=8` before the header, or it gets the non-`SMARTPTR64`
  layout; and the executable must be built `-fPIC` with hidden visibility,
  otherwise the linker emits `R_X86_64_COPY` relocations for `giac::zero`,
  `plus_one`, `minus_one`, which interpose the library's dynamic
  initialisers with zero-filled copies and corrupt every polynomial
  operation.

## Driver

`driver.cc` links `src/.libs/libgiac.so` and calls the public C++ API
(`factor`, `gcd`, `mdet`, `linsolve`, `resultant`, `discriminant`, `realroot`,
`proot`, `gbasis`, `integrate`, `limit`, `sum`, `series`, `derive`,
`solve`, ...).  Checksums are recomputed with the exact formats of
`examples/cross_bench.rs` (term counts, degree/multiplicity signatures,
decimal lengths, bit lengths, `%.12g`/`%.12e` fingerprints, and the 15-digit
`r*` encoding for `solve_poly_system`).

`make -j4` builds `build/giac-bench`; `make clean` removes it.

## Coverage

Measured (75 records across 27 families): `bigint_mul`, `univar_mul_z`,
`fateman_z`, `fateman_zp`, `gcd_z`, `gcd_zp`, `det_z`, `solve_q`,
`factor_z`, `factor_mpoly`, `resultant_z`, `discriminant_z`,
`isolate_real_roots`, `numerical_roots`, `groebner_fp`, `groebner_q`,
`solve_poly_system`, `rules_expand`, `rules_cancel`, `rules_apart`,
`rules_together`, `rules_factor_expr`, `diff_nested`, `jacobian_5var`,
`calc_series`, `calc_limit`, `calc_integrate`, `calc_sum`.

Everything else in the 61-family matrix — plus `factor_fp`, `sym_matrix`,
`int_forms`, `solve_poly_higher`, `simplify_fast_10k` and the JIT families —
is emitted as an explicit skip with the API-level reason (74 records).

Parity against the recorded zym checksums (the oracle in
`benchmarks/compare/results-*` and a local
`target/release/examples/cross_bench` run):

* 52 records are byte-identical.
* `isolate_real_roots`, `numerical_roots`, `rules_expand`, `rules_cancel`,
  `rules_apart`, `rules_together`, `rules_factor_expr`, `diff_nested`,
  `jacobian_5var`, `solve_poly_system` match under the documented tolerances
  (`m*` 1e-6, `s*` 1e-9, `v*`/`r*` 1e-12/1e-9); their `ops`/`terms` and
  `maxres` keys are informational and differ.  `factor_z` was compared
  directly against `cross_bench` and matches on all four variants.
* `groebner_fp` katsura4/katsura5 and `groebner_q` katsura3/katsura4 differ:
  giac's `gbasis(...,tdeg)` returns a valid Groebner basis with more rows
  than the reduced basis (16 vs 13 for katsura4_fp, 32 vs 22 for
  katsura5_fp) and does not interreduce it.  The harness reports the
  signature of the basis giac actually returned and says so in the record's
  `note`; `cyclic4_fp` (7 rows, reduced) matches byte-for-byte.
* `factor_fp` is skipped: `factor(poly % p)` does not terminate in this
  build.  Measured twice — a 120 s per-case timeout on the deg-20 fixture
  and an interactive hang on `factor((x^20+x+1) % 998244353)` — and giac
  2.1.0 without NTL/PARI exposes no public modular-factorization entry
  point.  The skip record carries this reason.
