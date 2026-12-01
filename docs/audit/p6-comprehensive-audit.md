# P6 Comprehensive Security, Soundness & Invariant Audit

- **Repository:** `zym` (13-crate workspace)
- **Baseline:** `ef98a2c` (`chore(gpu): drop unused wide dependency`), working tree at audit start
- **Mode:** report-only. No engine source file was changed; every probe listed below
  lived in an untracked `zz_*` test or in `/tmp` and was deleted afterwards. The
  only new tracked file is this report.
- **Scope:** all 13 crates (`zym-core`, `zym-poly`, `zym-gpu`, `zym-factor`,
  `zym-linalg`, `zym-jit`, `zym-rules`, `zym-calculus`, `zym-groebner`,
  `zym-syntax`, `zym`, `zym-py`, `zym-wasm`), 107,092 lines of `src/` Rust and
  176 `unsafe` tokens in 21 files.

---

## 1. Executive Summary

### 1.1 What was executed

| Track | Harness | Volume | Result |
|---|---|---:|---|
| Static `unsafe` inventory | every `unsafe` token in `crates/` | 176 sites / 21 files | 2 static-UB sites (P0-14, P0-15) + P1-15 runtime SIGSEGV + 6 RISKY entries; runtime probes additionally found P0-1/P0-10 |
| Representation probes | `zym-core`, `zym-jit`, `zym-poly`, `zym-rules`, `zym-calculus` tests | >120 directed probes | wide/custom/Ext paths sound **except** the cross-region `MPoly` coefficient bug |
| Simplifier soundness (Rust) | `crates/zym-rules/tests/zz_audit_sound.rs` | 1,400 expressions × 20 rewrites = **28,000** cases | 67 panic instances, 1 non-canonical output, 0 cost violations, 0 scratch leaks |
| Simplifier soundness (SymPy) | `/tmp/zym_audit_oracle.py` (current-extension build) | 2,000 expressions × 16 rewrites = **31,680** cases | 63 documented `force=True` branch changes, **7 real defects** |
| Differentiation | SymPy differential oracle | **500** random expressions × 3 domains | 500/500 pass for built-in functions |
| Integration | `diff(∫f) − f` oracle | 106 integrands (83 integrated, 23 inert) | 83/83 pass |
| Limits / series / sums | curated trap table | 15 limits + 5 series + 6 sums | 1 resource-exhaustion panic, 4 spec gaps |
| Solvers | root re-substitution + SymPy set comparison | 18 equations | 2 extraneous-root families, 3 missing-root families |
| Eigenvalues | `Matrix.eigenvals` vs SymPy | 30 matrices | 30/30 pass |
| Polynomial algebra | `zz_audit_poly.rs` | 399 router/div/distrib + 200 Nmod + high-degree 100/200/1000 | pass (except `mul_naive` overflow) |
| Factorization / GCD | `zz_audit_factor.rs` | 300 gcd + 120 factor reconstruction | gcd 300/300; **12/120 squarefree and 10/120 multivariate reconstruction failures** |
| Linear algebra | `zz_audit_linalg.rs` | 120 det + 114 solve + 39 inverse + 80 integer forms | all pass |
| Gröbner | Python + SymPy `reduced`/bidirectional ideal test | 7 curated + 30 random ideals | all pass |
| JIT multi-backend | `zz_audit_parity.rs` + `zz_audit_500.rs` | 500 DAGs × 2 input sets = 1,000 pairs | 981 pass; 19 fail, all one Hypot2-infinity family |
| Skeleton cache | adversarial constant swaps | 14 variants | 1 **wrong cached result** |
| Syntax bridges | `/tmp/zym_audit_syntax.py` | 1,000 expressions × 4 routes | 3 routes ≈99.7 %; SymPy route 10 failures |
| Python FFI | subprocess reproducers | 7 defects | 1 SIGSEGV, 1 deadlock, 1 process abort, 4 wrong/DoS |
| Wasm | Node 24 + current `wasm32` build | self-alias + overflow probes | 5/5 self-alias safe; 2/2 overflow bugs |
| Baseline suites | `cargo test --workspace` (probes removed) | 91 suites | **742 passed, 0 failed** |

### 1.2 Finding counts

| Severity | Count | Meaning |
|---|---:|---|
| **P0** | **15** | silent wrong mathematics or memory/representation UB |
| **P1** | **15** | panic, permanent resource exhaustion, missing roots, API-contract corruption |
| **P2** | **13** | minor contract/spec/round-trip/robustness gaps |
| Static-only GPU | 4 | by inspection; not runtime-verified on this host (no hardware Vulkan adapter) |

The P0 count includes two static-UB analyses (P0-14 work-pool panic path,
P0-15 NTT length contract); the P1 count includes the static GPU entry P1-13.
Every other P0/P1 finding has an executed reproducer.

**Verdict:** the *kernel* layer (arena interning, wide-node encoding, big-coefficient
boundaries, dense linear algebra, Gröbner bases, polynomial multiplication on
base-region data, and `diff` of built-in functions) is in good shape. The failures
cluster in three places:

1. **The rewrite/rule layer is not domain-safe.** Several rules encoded for real
   arguments fire on explicit complex values or on arbitrary constants.
2. **The Base/Scratch representation boundary is not consistently enforced** in
   `zym-poly` coefficient arithmetic, producing both wrong answers and panics.
3. **The FFI/skeleton layers trust invariants that are not revalidated**, giving a
   reachable numpy UAF segfault, a foreign-arena read, and a constant-patching bug
   in the skeleton cache.

The workspace should not be considered production-ready for complex-valued or
untrusted-input workloads until the P0 list is fixed.

---

## 2. Confirmed Bugs (ranked)

### P0-1 — `MPoly` mixes Base and Scratch `BigArena` for coefficients: wrong values and OOB panics

**Where**
- `crates/zym-poly/src/mpoly.rs:313-318` (`from_dag` stores `Coeff8` verbatim)
- `crates/zym-poly/src/mpoly.rs:123,133,149-150` (`normalize` uses `arena.base_big`)
- `crates/zym-poly/src/mul/johnson.rs:210-235` (`accumulate` uses `&arena.base_big`)
- `crates/zym-poly/src/mpoly.rs:907-908,987-995` (`add_polys`, `pow_poly`)
- trigger: `crates/zym-rules/src/algebra.rs:504-560` (`cancel` runs `from_dag`
  on Scratch `num`/`den`), reached from `simplify`, `trigsimp`, `fu`, `expand`.

**Root cause.** A `Coeff8` big reference carries its region in bit 59. `from_dag`
copies the coefficient without retagging it, but every MPoly coefficient operation
hard-codes `arena.base_big`. When the polynomial was converted from a Scratch
expression, its big coefficients are looked up in the Base table.

**Verified reproducer A (silent wrong answer).**

```rust
// Populate base_big with decoys, then build a Scratch polynomial with big coefficients.
for k in 0..12i128 { arena.intern_int(Base, Coeff8::from_i128((1i128<<70)+k, &arena.base_big)); }
let x  = arena.intern_sym(Scratch, arena.symbol("x"));
let c1 = arena.intern_int(Scratch, Coeff8::from_i128(1i128<<62, &arena.scratch_big));
let c2 = arena.intern_int(Scratch, Coeff8::from_i128((1i128<<62)+12345, &arena.scratch_big));
let expr = arena.mul(Scratch, &[arena.mul(Scratch, &[c1, c2]), x]);
let p   = MPoly::from_dag(&arena, expr, &[x], Ordering::Lex).unwrap();
let out = p.to_dag(&arena, Scratch, &[x]);
```

Actual:

```
expected coeff = 21267647932558710897724810450589188096 (big=true scratch=true)
got coeff      = 1180591620717411303427
structural equal = false
```

Expected `got == expected`. `1180591620717411303427` is the decoy base value at
the same index.

**Verified reproducer B (panic).** With an empty `base_big`:

```
thread panicked at crates/zym-core/src/coeff/bigint.rs:396:16:
index out of bounds: the len is 0 but the index is 3
```

**Reachable from `simplify`/`fu`** with ordinary algebra:

```rust
let expr = ((1 + y + x) * (1/3)^-2 * (-1/2)^3)^3 + sin((1/3 + x)^-2);
simplify(&arena, expr);
```

```
thread panicked at crates/zym-core/src/coeff/bigint.rs:396:16:
index out of bounds: the len is 0 but the index is 9
   0: <zym_core::coeff::Coeff8>::mul
   1: zym_poly::mul::johnson::johnson_rows
   2: zym_poly::mul::johnson::mul_johnson
   3: <zym_poly::mpoly::MPoly>::from_dag
   4: zym_rules::algebra::cancel
   5: zym_rules::engine::Rewriter::run
   6: zym_rules::trig::fu::fu_with
   7: zym_rules::trig::trigsimp::trigsimp
   8: zym_rules::trig::trigsimp::simplify
```

The randomized run hit 67 such panics in 28,000 cases from `simplify`,
`trigsimp`, and `fu`.

**Fix direction:** make the owning region part of the polynomial context and pass
the matching `BigArena` everywhere, or normalize every coefficient through
`arena.coeff_for(kind, c)` when converting and keep MPoly strictly Base-only.

---

### P0-2 — `trigsimp` drops the magnitude in `1 − cos² → sin²` (and siblings)

**Where:** `crates/zym-rules/src/trig/trigsimp.rs:286-300` (indices 16/17),
`crates/zym-rules/src/trig/trigsimp.rs:303-316` (18/19).

**Root cause.** `signed_const` returns `(sign, magnitude)`, but the code binds
`let (sc, _) = signed_const(...)` and only compares signs at line 297
(`st == -sc`). The identity `1 − cos² = sin²` therefore fires for **any**
positive constant `c`, yielding `c − cos² → ±sin²`.

**Verified reproducer.**

```python
zym.parse("4 - cos(ax)^2").trigsimp()   # -> sin(ax)^2        (expected 4 - cos^2)
zym.parse("2 - cos(ax)^2").trigsimp()   # -> sin(ax)^2        (expected 2 - cos^2)
zym.parse("9 - sin(ax)^2").trigsimp()   # -> cos(ax)^2        (expected 9 - sin^2)
```

`simplify` inherits the wrong result because the rewritten form has a lower op
count. `4 − cos²` evaluates to 3.235 at x=0.7; the returned `sin²` is 0.415.

**Fix:** require `magnitude == 1` before applying the rule.

---

### P0-3 — `trigsimp` sign of `sec² − tan²` depends on canonical term order

**Where:** `crates/zym-rules/src/trig/trigsimp.rs:333-347` (indices 22/23).

**Root cause.** For `±sec² ∓ tan²` the result is `+1` when the `sec²` term is
positive and `−1` when it is negative. The code instead negates based on `s1`,
the sign of whichever term happens to be first in canonical Add order:
`return Some(if s1 < 0 { neg(ctx, one) } else { one })`.

**Verified reproducer.**

```python
zym.parse("sec(ax + pi)^2 - tan(ax + pi)^2").trigsimp()   # -> -1
zym.parse("sec(pi/3)^2 - tan(pi/3)^2").trigsimp()         # -> -1
zym.parse("csc(pi/3)^2 - cot(pi/3)^2").trigsimp()         # -> -1
```

All should be `1`. `simplify` gives the right answer for the symbolic `x+pi` case
only because a competing `fu` candidate (cost 0) wins; for special-angle
arguments `fu` produces a more expensive form and the `−1` is selected.

**Fix:** use the sign of the matching `Sec`/`Csc` term, not `s1`.

---

### P0-4 — `radsimp` omits the scalar factor when rationalizing `1/(c·√r)`

**Where:** `crates/zym-rules/src/simp_extra.rs:663-674`.

**Root cause.** The comment derives `1/(c√r) = c√r/(c²r) = √r/(c r)`, but the
code multiplies the numerator by `sqrt(rad)` only (line 667) while building the
denominator from `rad · rest²` (line 673). The `c` factor is missing.

**Verified reproducer.**

```python
zym.parse("1/(2*sqrt(2))").radsimp()
# in  = 0.35355339059327373   (sqrt(2)/4)
# out = 0.1767766952966369    (sqrt(2)/8)
```

The fuzzer found the same defect on a symbolic factor:
`radsimp(1/((3+y)(2+z)^3·sqrt(3/2)·(1/2)))` was off by a factor of 91.6 at
`(y,z)=(2.1,1.3)`.

---

### P0-5 — `together` produces a 9× wrong rational function for non-unit factor contents

**Where:** `crates/zym-rules/src/algebra.rs:1031-1047` (LCM built from
`Factorization.factors` only), `:1071-1079` (unit folded only into the numerator).

**Verified reproducer.**

```python
e = zym.parse("(ax + 1/3)^-2 * (ay + 2)^-2")
e.together()
# -> 9/((ax + 1/3)^2*(ay + 2)^2)
# input value at (0.7, 0.3) = 0.17703675873233818
# output value              = 1.5933308285910437
```

The mathematically correct form is `9/((3ax+1)^2(ay+2)^2)` (same value as the
input). The `Factorization` used here returns `unit = 1/9` with monic factors
`(x+1/3)^2(y+2)^2`; `together` builds the denominator from the factors and adds
`1/unit` to the numerator, but the denominator expression never applies the unit,
so the result is scaled by 9.

This is the same underlying family as P0-6 and is not fixed by only changing
`together`: the factorization unit must be validated (`reconstruct()` == input)
before it can be used.

---

### P0-6 — `factor_squarefree` loses the content of non-monic components

**Where:** `crates/zym-factor/src/factor.rs:394-416` (Yun loop), with the
`primitive_positive` calls at `:395`, `:402`, `:407`.

**Root cause.** Each Yun component is normalized with `primitive_positive`, which
divides out its scalar content but the removed scalar is never multiplied back
into `content` (raised to the component's multiplicity).

**Verified reproducer.**

```rust
let f = (2x + 1)^2;                 // 4x^2 + 4x + 1
let sq = factor_squarefree(&f, &arena);
// content = 1
// factors = [((x + 1/2), 2)]
// content * prod f_i^m = x^2 + x + 1/4      != f
```

Expected `content = 4, factor = (2x+1), m = 2` (or an equivalent exact pair).
The same defect appears in `factor_multivariate_z` products such as
`(y+1)^2·(2x+1)^2`: 12/120 random squarefree reconstructions and 10/120
multivariate reconstructions were off by a non-unit scalar. `together` (P0-5)
consumes these factorizations.

**Fix:** fold each removed content into `content` with exponent `m_i`, and add a
debug `reconstruct == input` assertion inside the factorizer.

---

### P0-7 — `diff` returns 0 for every custom function

**Where:** `crates/zym-rules/src/diff.rs:218-221`.

```rust
Op::Fun => {
    let Some(kind) = arena.fun_kind(id) else {
        return d_zero();          // custom function => derivative 0
    };
```

**Verified reproducer.**

```rust
let e = arena.intern_custom_fun(Base, arena.symbol("f"), &[x]);
zym_rules::diff(&arena, e, arena.symbol("x"))
// prints: d/dx f(x) = ExprId(0) op=Zero
```

The sibling `Op::Ext` branch (`diff.rs:333-343`) correctly emits an inert
`Derivative(expr, var)` marker. Custom functions are user-visible through Python
`Function('f')`, Rust, and Wasm. The result is silently wrong (e.g. a product
`x·f(x)` differentiates to `f(x)`).

**Fix:** mirror the Ext wildcard branch and return `Derivative(f(x), x)`.

---

### P0-8 — Real-only rules fire on explicit complex constants

**Where:** `crates/zym-rules/src/rules_table.rs:754-767` (`log-exp`),
`:866-871` (`abs-square`), `:874-879` (`sqrt-square`); gating at
`rules_table.rs:654-662` only consults the caller's `assume_real` flag, which
defaults to `true` (`engine.rs:256-304`, `268/283`).

**Verified reproducer.**

```python
zym.parse("abs(i)^2").simplify()             # -> -1        (expected 1)
zym.parse("abs(3+4*i)^2").simplify()         # -> (4*i+3)^2 (expected 25)
zym.parse("sqrt((3+4*i)^2)").simplify()      # -> abs(4*i+3) = 5 (expected 3+4i)
zym.parse("log(exp(3*i))").simplify()        # -> 3*i       (expected 3*i - 2*pi*i)
zym.parse("sqrt(ax^2)").simplify()           # -> abs(ax)   (SymPy leaves sqrt(ax^2))
```

`assume_real = true` is a defensible default for *symbols*, but an explicit
`I`/`3+4I`/`asin(3)` literal is provably non-real (or outside the real domain).
The rules should refuse when the bound wildcard is not provably real, not only
when the global flag is off.

---

### P0-9 — `SkeletonCache` hit patches constants in the wrong order

**Where:** `crates/zym-jit/src/skeleton.rs:142-147`:
`entry.patch_slots.iter().zip(quick.values.iter())`.

**Root cause.** `patch_slots` comes from the template's lowering order, while
`quick.values` is collected in a canonical traversal whose order depends on the
constant *values* (hash-ordered `Add`/`Mul` children). Zipping the two orders
swaps constants on a hit.

**Verified reproducer.**

```rust
for (c, d) in [(2,3), (5,7)] {
    let expr = c*sin(x) + d*y;           // same topology, same inputs
    let fresh  = CompiledExpr::compile(...);
    let cached = cache.compile(...);     // second call is a hit
    // eval at (0.2, 0.3)
}
```

Actual:

```
c=5 d=7: fresh=3.0933466539753063 cached=2.8906853155654284
         consts_fresh=[7.0, 5.0] consts_cached=[5.0, 7.0]
         hits=1 misses=1
```

Expected bit-identical results. The existing regression test passes only because
its two expressions use different symbol names, which stabilizes the traversal
order by accident.

**Fix:** derive the patch values in patch-slot order (or sort `(slot, value)`
pairs by slot) and add a mixed-symbol regression.

---

### P0-10 — Python zero-copy sweep: numpy resize after `bind_*` is a use-after-free (SIGSEGV)

**Where:** `crates/zym-py/src/compiled.rs:14-17` (pinning claim), `:46-60`
(`Span` + `Send/Sync`), `:141-217` (`Binding::eval` builds slices), `:540-551`
(`py.detach` releases the GIL).

**Root cause.** The module docs claim the `Py_buffer` view pins the exporter's
memory. NumPy permits `ndarray.resize(..., refcheck=False)` (and
`__setstate__`) with a live buffer: the data pointer is moved/freed. Spans are
raw `ptr + len` and are dereferenced again inside the GIL-released kernel.

**Verified reproducer.**

```python
prog = zym.compile([s*a+b], vars=[s], params=[a,b])
ins, out = np.ones(4_000_000), np.zeros(4_000_000)
sess = prog.bind_real([ins], out)
out.resize((8_000_000,), refcheck=False)     # frees/moves out's data
sess.run_params([2.0, 3.0])                  # writes stale spans
```

Actual: `Segmentation fault (exit 139)`. Object lifetime and `Py_buffer`
release are otherwise correct; only the *data pointer* invariant is false.

**Fix:** re-acquire/compare `(buf, len, shape, strides)` before each run, or hold
an owning reference/keep-alive that prevents the data pointer from moving; at
minimum remove the false pinning claim and document the restriction.

---

### P0-11 — `simplify_batch(iterator)` binds foreign `ExprId`s to the global arena

**Where:** `crates/zym-py/src/lib.rs:106-115` (second `collect_shared` after
`detach`), `:80-102` (the helper), same pattern in `groebner` (`:138-184`) and
`solve_system` (`:186-237`).

**Verified reproducer.**

```python
ctx = zym.Context()
syms = ctx.symbols(" ".join("v%d" % i for i in range(5000)))
e = syms[-1]
g = zym.simplify_batch(iter([e]))[0]
print(g, g.context.stats())
```

Actual:

```
input: v4999 | output: 0 | stats: {'base_nodes': 8, 'scratch_nodes': 0, ...}
```

Expected `v4999` in the original context. The generator is exhausted by pass 1;
pass 2 returns the global context and the old id is read there through
`ChunkedVec::get_ref` (`arena.rs:285-300`), which requires a published index.
Inside a preallocated chunk this reads never-written `MaybeUninit` slots (observed
as `Op::Zero`); beyond a chunk it panics.

**Fix:** return `ctx` from the first pass (or clone the `Arc`) and never iterate
`exprs` again after `detach`.

---

### P0-12 — `solve` returns extraneous roots (squaring / clearing denominators)

**Where:** `crates/zym-rules/src/solve.rs:394-413` (Pow inversion, accepts any
`k`, including even/negative, without a residual check).

**Verified reproducer** (residual = `f(root)`):

```
solve(sqrt(ax)+1)   -> ['pow(-1, 2)']     residual = 2.0       (SymPy: [])
solve(1/(ax-1))     -> ['pow(0, -1)']     residual = NaN       (SymPy: [])
solve(1/ax)         -> ['pow(0, -1)']     residual = 0.0*      (SymPy: [])
```

\* The third residual is an artifact of substituting `x = 0^-1`; the “root” is
`∞`, not a finite solution, and it is also a non-canonical node (P2-1).

**Fix:** validate every candidate by substituting into the original numerator
(and requiring a finite residual), and route Pow construction through
`engine::try_pow`/`util::build_pow`.

Related missing roots (P1-9): `solve((x^2-1)/(x-1)) = []` (SymPy `[-1]`),
`solve((x^2-4)/(x-2)) = []` (SymPy `[-2]`), `solve(abs(x)-1) = []` (SymPy
`[-1, 1]`), `solve(sin(x))` returns only `asin(0)=0` (SymPy `[0, π]`).

---

### P0-13 — `limit(abs(x)/x, x, 0)` exhausts the symbol table and permanently poisons the arena

**Where:** `crates/zym-calculus/src/limit.rs:1099-1130` (L'Hôpital recurses into
`limit_finite` for numerator and denominator each iteration), combined with
`series.rs:1269,1278,1307,1319` (`fresh_symbol`) and
`crates/zym-calculus/src/util.rs:107-120`.

**Root cause.** `limit_finite` → `series_local` → … → `lhopital` →
`limit_finite(depth+1)` branches ~18 ways per level with `MAX_DEPTH = 10`; each
`series_local` allocates `__zym_t`/`__zym_log` symbols. The process-wide symbol
table is a `ChunkedVec<SymbolData, 10>` (`symbol.rs:92`) with capacity
`1024 × 1024 = 1,048,576`; `Arena::symbol` panics when full
(`arena.rs:235-239`). Symbols are never reclaimable, so the shared Python context
is unusable afterwards.

**Verified reproducer.**

```python
x = zym.symbols("ax")
zym.parse("abs(ax)/ax").limit(x, zym.Integer(0), dir="+")
```

Actual after 8.8–11.2 s and 214–342 MB RSS:

```
PanicException: chunked arena exhausted (1048576 entries per chunk width)
```

Expected `1` (`+`), `-1` (`-`), or an inert/undefined result for `+-`; no state
growth. This is a P0-level operational failure even though the immediate symptom
is a panic: the panic is raised from a shared long-lived context and every later
arena operation fails.

---

### P0-14 — Work-pool dispatcher runs its claimed tasks without `catch_unwind` (static UB)

**Where:** `crates/zym-core/src/parallel.rs:242-268` (calls at **250** and **262**);
workers wrap their calls in `catch_unwind` (`:176-179`), the dispatcher does not.

**Root cause.** `for_each` passes the stack closure `F` as `f as *const F`. If a
task claimed by the *calling* thread panics, the unwind leaves `for_each` and
drops `F` while pool workers are still dereferencing `data` in their loop. The
pool's `crashed` flag is never set for this path. This is a use-after-free of a
stack closure (and a lost `finished` count).

**Concrete trigger (static analysis, not executed):** a pool with at least two
workers and `for_each(1000, |i| if i == 0 { panic!() } else { sleep(1ms) })`;
`quota >= 1` makes the caller claim `i == 0`. Internal callers exist:
`zym-groebner/src/f4_fast.rs:1435` (`zym_core::map` with `.expect(...)`) and
`zym-linalg/src/dense/det.rs:487,609,640,767`.

**Observed run** (`cargo test --release -p zym-core --test zz_audit_ub`):
`for_each(1000, ...)` panicked on both a worker (`zym-pool-9`) and the
dispatcher, and `for_each` returned `Err`; no crash manifested in this run, but
the panic escaped the pool's ownership discipline instead of being contained.

**Fix:** wrap both dispatcher calls in `catch_unwind`, set `slot.crashed`, and
recompute serially before unwinding (or never let the dispatcher run `F` past
the point where `F`'s lifetime is guaranteed).

---

### P0-15 — `ntt_forward`/`ntt_inverse` have only a `debug_assert!` for the power-of-two contract (static UB)

**Where:** `crates/zym-core/src/coeff/sd_ntt.rs:500-529` (checks at **502** and
**518**); transform core `:335-420`; twiddle cache key `:228` uses `log_n`, not
`n`.

**Root cause.** Both are public safe functions. Their length contract is a
release-disabled `debug_assert!`; `avx2::transform` advances `len`, `b` and
`j` by power-of-two block sizes and `fused4` computes raw
`ptr.add(b + len + j + h)` addresses.

**Concrete trigger (static analysis):** `ntt_forward(&mut [0.0f64; 6], &prime)`
in release: two stages, `len = 2`, `l2 = 4`, second block `b = 4` accesses
indices 6 and 7 of a length-6 slice (`ptr.add(4+2+0)` and `+1`) — a raw
read/write past the allocation. Non-power-of-two lengths also collide in
`cached_twiddles` with valid lengths sharing `log2` (e.g. 6 vs 4), so a later
valid call can read a mismatched stage table.

**Observed run** (`n = 6`, release): `ntt_forward` returned normally with a
corrupted value in the input buffer — `[0.0, 0.0, 0.0, 0.0, 6.89607704872165e-310, 0.0]`
— proving the invalid length was accepted and the out-of-slice stores executed.

**Fix:** `assert!(n.is_power_of_two() && ...)`, and key the twiddle cache by
`(p, n)` or validate the cached table length.

---

### P1-1 — `replace_all` silently ignores rewrites inside `Op::Ext` nodes

**Where:** `crates/zym-rules/src/ac_matcher.rs:802-822` (no `Op::Ext` arm,
`_ => id` at 821). The traversal memoizes Ext children but the parent rebuild
drops the memo.

**Verified reproducer.**

```rust
let rel = arena.intern_ext(Base, ExtNode::new(ExtKind::Relation, 0,0,0), &[x, one]);
let out = replace_all(&arena, Base, rel, &Pattern::lit(x), |a,r,_| a.int(r,2), 1);
// out children = [ExprId(2), ExprId(1)]  (x, 1) -- x was not replaced
```

Expected `[2, 1]`. `engine::rebuild_node` already handles Ext correctly
(`engine.rs:1178-1190`), so this private rebuild is an omission.

---

### P1-2 — `remove_o` can build a zero-arity `Sin()` and later panic

**Where:** `crates/zym-calculus/src/series.rs:1415-1444` (filters `Order`
children), `crates/zym-rules/src/engine.rs:1169-1176` (`rebuild_node` builtin
`Fun` branch has no arity guard).

**Verified reproducer.**

```rust
let s = arena.intern_fun(Base, FunKind::Sin, &[order_node]);
let out = zym_calculus::remove_o(&arena, s);   // Sin() -- arity 0
zym_rules::fu(&arena, out);
// thread panicked at crates/zym-rules/src/trig/fu.rs:546:15:
// index out of bounds: the len is 0 but the index is 0
```

`remove_o(f(x, O(x)))` returns `f(x)`, silently changing a custom function's
arity. The `Ext` branch is safe (it refuses to change child count); only the
builtin/custom `Fun` path is affected.

---

### P1-3 — `limit` at infinity can return an expression still containing the variable

**Where:** `crates/zym-calculus/src/limit.rs:976-979` (custom `Fun` → `Val::Fin(id)`),
`:1070-1075` (any non-Order `Ext` → `Val::Fin(id)`), accepted at `:232-245`.

**Verified reproducer.**

```rust
limit(&arena, intern_custom_fun(Base, f, &[x]), symbol("x"), infinity(), Both)
// -> f(x), depends_on(x) == true
limit(&arena, Gamma(x), symbol("x"), infinity(), Both)
// -> Gamma(x), depends_on(x) == true
```

Expected an inert `Limit` node or undefined. `limit(..., 0)` is correct because
`subs_symbol` substitutes inside the logical children; only the infinity fold is
affected.

---

### P1-4 — Zero-input `eval_batch` returns `Ok(())` without writing outputs

**Where:** `crates/zym-jit/src/lib.rs:560` (`n_pts = inputs.first()...unwrap_or(0)`)
and the same pattern in `eval_batch_with_tier` (`:600-630`) and
`eval_batch_f32_reference`.

**Verified reproducer.**

```rust
let prog = CompiledExpr::compile(&arena, &[], &[int(7)], opts)?;
let mut out = vec![-999.0; 4];
prog.eval_batch(&[], &mut [out.as_mut_slice()])?;
// -> Ok(()), out = [-999.0, -999.0, -999.0, -999.0]
```

Expected `[7.0; 4]`. Constant-output programs are valid (the compiler accepts
`vars = []`); only the SIMD tier (`simd_eval::eval_batch`) handles this correctly
by taking the maximum over inputs and outputs.

---

### P1-5 — `SkeletonCache::compile` leaves a corrupt `Op::Ext` node in the caller's arena

**Where:** `crates/zym-jit/src/skeleton.rs:537-564`; `build_composite` re-interns
`Op::Ext` with `intern_node(..., op, flags, ...)` (line 564), not `intern_ext`.
A custom fun is special-cased, Ext is not.

**Verified reproducer.**

```rust
let rel = arena.intern_ext(Base, ExtNode::new(ExtKind::Relation, 0,0,0), &[x, one]);
SkeletonCache::new().compile(&arena, &[x], &[rel], opts);
// compile err = Internal("missing extension record")
// base node count grew 4 -> 7; scanning found ExprId(6): ext_of=None
```

The failed compile leaves an Ext-flagged node with no side-table record. Later
`children_of` returns `[]` (silent) or an unrelated record if the payload index
collides. The correct pattern is `zym-rules/src/skeleton.rs:201-209`.

---

### P1-6 — Hypot2 vector kernels return NaN for infinite inputs where the scalar kernel returns +inf

**Where:** `crates/zym-jit/src/simd_eval.rs:600-636` (AVX2) and `:283-294`
(portable wide4).

**Verified reproducer** (`sqrt(x^2+y^2)` compiled once):

```
hypot inf,inf:  scalar=inf  wide4=NaN  avx2=NaN
hypot -inf,-inf: scalar=inf wide4=NaN  avx2=NaN
```

`hi = inf`, `r = inf/inf = NaN`, and the NaN mask is false because `inf` is not
NaN. The scalar `hypot2_f64` returns `+inf`. In the 500-DAG parity run this produced
19/500 failing special-input DAGs: 17 directly returned `NaN` where scalar was
`inf`, and 2 propagated `NaN` through an outer `^-2`/`parallel` (scalar `inf`
became `0`/`tanh(1)`). Fix: add the `!hi.is_finite()` branch already used by
`LogSumExp2`.

---

### P1-7 — Python `compile()` consumes one output from an iterator

**Where:** `crates/zym-py/src/compiled.rs:926-939` (context probe uses
`.next()`), then `collect_exprs` iterates the remainder (`:877-891`).

**Verified reproducer.**

```python
zym.compile([s*2, s*3], vars=[s]).num_outputs   # 2
zym.compile(iter([s*2, s*3]), vars=[s]).num_outputs  # 1  <-- silently dropped
zym.compile(iter([s*2]), vars=[s])              # ValueError: needs at least one output
```

Expected 2, 2, 1. `eval(iter([x]))` has the same double-`collect_buffers`
problem (`compiled.rs:614,676-686`), raising “expected 1 input buffer(s), got 0”.

---

### P1-8 — `Matrix(rows, cols, values)` has unchecked dimension products

**Where:** `crates/zym-py/src/matrix.rs:306,310-315`,
`crates/zym-linalg/src/symbolic.rs:31-38`.

**Verified reproducer.**

```python
m = zym.Matrix(2**63, 2, [])   # 2^63 * 2 wraps to 0
m.tolist()
# PanicException: capacity overflow
```

`Matrix(2**40, 1, [1])` instead aborts the interpreter with
`memory allocation of 4398046511104 bytes failed` (Rust allocation failure is
not catchable from Python). Expected `ValueError`/`OverflowError`; use
`checked_mul` and a sane dimension cap before `Vec::with_capacity`.

---

### P1-9 — Python operator callbacks can deadlock under the arena read lock

**Where:** `crates/zym-py/src/expr.rs:173-174` (acquires `ctx.read()` then calls
`coerce`, which invokes `__float__`/`__getattr__`), also `parallel`, `subs`,
and `matrix.rs` constructor/`subs`.

**Verified reproducer.**

```python
ctx = zym.Context(); x = ctx.symbols("x"); y = zym.symbols("y")
class Evil:
    def __float__(self):
        ctx.import_expr(y)      # takes ctx.write()
        return 1.0
x + Evil()
```

Actual: hangs (subprocess killed at 5 s, exit 124). `std::sync::RwLock` is not
reentrant; a user callback that needs the write lock deadlocks deterministically.

---

### P1-10 — Wasm `n_pts` arithmetic overflows on wasm32

**Where:** `crates/zym-wasm/src/compiled.rs:55-59` (`2 * n_pts`), `:356-431`
(`vec![...; n_out * n_pts]`, `chunks_exact(plane)`), `:434-477` (session size
check uses unchecked `total_elems * 8`).

**Verified reproducer** (Node 24, current build):

```js
prog.evalComplex(new Float64Array(0), 2**31)          // RuntimeError: unreachable
prog.createComplexSession(2**31).run()                // RuntimeError: unreachable
prog.createComplexSession(2**31 + 1).run()            // OK, numPoints=2147483649,
                                                      // but evaluates a wrapped 1-point plane
```

Expected a clean error for an impossible point count; not a trap and not silent
truncation. `createRealSession(2**29)` on a 0-var program likewise bypasses the
1 GiB cap because `total_elems * 8` wraps to 0.

---

### P1-11 — `solve` misses roots through removable denominators and Abs

Covered with P0-12; listed separately for the fix plan: `(x^2-1)/(x-1)`,
`(x^2-4)/(x-2)`, `abs(x)-1`, `sin(x)` principal period. These are not wrong
answers, but an incomplete public solver.

---

### P1-12 — `mul_naive` overflows the 8-bit guard field (reference helper)

**Where:** `crates/zym-poly/src/mul/array.rs:1745-1760` uses
`monomial_add_into` (`monomial.rs:13-19`) without repacking.

**Verified reproducer.** Two 101-term univariate polynomials in an 8-bit context
(inputs fit, product degree 200): `mul` repacks to 16 bits and is correct;
`mul_naive` returns a polynomial still tagged `bits = 8` whose exponents have
the guard bit set (200 decodes correctly through the field mask but is an
invalid encoding for `monomial_overflows`/`fits_in_ctx`, and a DegLex degree
field can mis-compare). Sums above the 8-bit field range wrap and collide.
The panic associated with this family is on the *construction* side:
`ctx.pack` rejects an exponent ≥ 128 with "exponent 128 does not fit the 8-bit
guarded field" (`ctx.rs:213`), which callers hit before they can even build the
larger operand. The production router `mul` correctly repacks to 16 bits; only
the “tests and differential verification” helper is unsafe.

---

### P1-13 — GPU (static review): Fp30 division/reciprocal by zero returns 0 where the CPU errors

**Where:** `crates/zym-jit/src/wgsl_codegen.rs:318-346,451-455` vs
`crates/zym-jit/src/interp.rs:603-628`.

`zym_inv_mont(0) = 0^(p-2) = 0`, so the shader emits `0` for `Div`, `Recip` and
negative `Powi` with a zero divisor, while `interp::eval_fp30` returns
`Err(JitError::DivisionByZero)`. `eval_fp30` only dispatches to the GPU when
`ctx.is_hardware() && n_pts >= GPU_EVAL_MIN_PTS`
(`gpu_eval.rs:348-352`); on this host llvmpipe is a software adapter, so the
path fell back to the CPU and the divergence could not be exercised. Static
verdict: **P1, silent backend divergence**.

**Tested and removed from the findings:**
- `wgsl_codegen.rs:260` omits `% p` before `frep`. `frep(a) = mul_mod(a, r)` is
  `(a as u64 * r as u64) % p` (`fp30.rs:125-133`); for every `u32` and
  `r < 2^30` the product fits in `u64`, so `frep(v) == frep(v % p)`. Not a bug.
- `context.rs:107` does not request `SHADER_F64`, and the claim that F64
  profile creation always panics was not reproducible: on llvmpipe the call
  took the software fallback and matched the CPU. It remains a hardening item
  for adapters that genuinely lack `SHADER_F64`, but it is not counted.

Two further GPU defects are static-only (§2.4) because they require ≥16.7 M
points or a hardware adapter to exercise.

---

### P1-14 — Python `params`/buffer iterators are not bounded by the expected count

**Where:** `crates/zym-py/src/compiled.rs:249-257` (`let _ = expected;`),
`:409-429` (`collect_params`).

A generator passed as `params` is consumed until it stops, not until
`expected` items; an infinite iterable hangs/OOMs. Low-impact but trivial to
fix: error immediately when `out.len() > expected`.

---

### P1-15 — `det_mod_prime_simd` is a safe public API with an unchecked slice length (SIGSEGV)

**Where:** `crates/zym-gpu/src/simd_lu.rs:492-495` (public entry),
`det_one_prime` `:523-532`, `gemm_row` `:185-259`, `panel_row` `:263-289`.

**Root cause.** The kernels index by `n`/`width` and use raw `loadu`/`storeu`
on `cells`/`row`, but `det_mod_prime_simd` never asserts
`data.len() == n * n`. Internal callers always pass `n*n`; a public caller can
pass a short slice.

**Verified reproducer.** `n = 192`, `data.len() = 191*192 + 32`, identity-like
panel entries `data[c*192+c] = 1` for `c < 32`, all other bytes zero:

```rust
zym_gpu::simd_lu::det_mod_prime_simd(998_244_353, &mut data, n);
```

Actual: `SIGSEGV` (signal 11) inside the test process. The final
`chunks_mut(192)` row has length 32 while `width = 160`, so the 16/8-lane GEMM
stores up to 32 bytes past the allocation (and the unblocked path can overrun
via `panel_row`). All arithmetic/reduction invariants are sound for
`0 <= values < p < 2^31`; the defect is only the missing length contract.

**Fix:** `assert_eq!(data.len(), n*n)` (or return a `Result`) and drive the
loops by `cells.len()`/`row.len()`.

---

### P2 findings

| ID | Site | Verified evidence |
|---|---|---|
| P2-1 | `crates/zym-core/src/canonical.rs:1324-1329`; `:706-800` (`is_canonical`) | `arena.pow(0, -2)` returns an `Op::Pow` node with `is_canonical == false`; `together` emits `0^-1`; `to_infix` prints `pow(0,-1)` which `parse` then rejects (`infix_parse.rs:1029`). Undefined values need a dedicated constant/`NaN` policy. |
| P2-2 | `crates/zym-rules/src/skeleton.rs:143-150,201-209` | `extract_skeleton(sin(1.5)).skeleton_hash != extract_skeleton(sin(2.5))...`; Float/Const Ext leaves are never replaced by `$sk_c`, contradicting the “mask every numeric literal” contract. |
| P2-3 | `crates/zym-syntax/src/build.rs:116-131` | `parse(to_infix(0^(8 - y/2)))` becomes `0`, but the original node is `0^(...)`; the parser assumes `0^x = 0` for symbolic `x`. Round-trip changes meaning. |
| P2-4 | `crates/zym-calculus/src/series.rs` (Order emission) | `series(sqrt(x),0,5)` → `sqrt(x) + O(x^5)`, and `series(1/(x-1),1,4)` → `1/(x-1) + O((x-1)^4)`. SymPy refuses to attach these order terms; the stated remainder is false. |
| P2-5 | `crates/zym-calculus/src/limit.rs` | `limit(1/x,0,+-)` returns inert `limit(1/x,x,0)` (SymPy `zoo`); `limit(x^x,0,"+")` inert (SymPy `1`). Spec gaps, not wrong values. |
| P2-6 | `crates/zym-py/src/compiled.rs:14-17,435-441` | The docs overstate pinning/concurrency guarantees even after P0-10; cross-call aliasing is not checked (per-call disjointness only). |
| P2-7 | `crates/zym-py/src/buffer_check.rs:109-121,213,249` | `row * stride`, `n * itemsize`, `rows*n*itemsize` are unchecked in release; a malformed PEP-688/`__array_interface__` exporter with `len == 0` and a huge shape passes contiguity and wraps the size check. Not reachable from stock numpy/array/memoryview, but the validator’s own invariant is not arithmetic-proof. |
| P2-8 | `crates/zym-wasm/src/expr.rs:88-141` | `borrow()` drops the `RcRef` guard and `live_ptr` only checks `constructor.name`/`__wbg_ptr`; a second module instance or a forged object gives pointer confusion. Trusted-JS-only today. |
| P2-9 | `crates/zym-jit/src/simd_eval.rs:675-676` | `a_ptr`/`b_ptr` are formed from `src0`/`src1` for every non-special opcode, including `LoadInput`/`LoadConst`/`LoadParam`/unary where `validate()` does not bound those fields by `num_slots`. The pointers are dead, but the `add` is outside the allocation → formal UB (Miri/LLVM `inbounds`), reachable from ordinary programs with 40 inputs and ~3 slots. |
| P2-10 | `crates/zym-jit/src/simd_eval.rs:1475-1494,1497-1553` | `cmul8`/`cdiv8` call AVX2+FMA intrinsics without `#[target_feature]`; sound only because all callers are gated. Add the attribute to localize the precondition. |
| P2-11 | `crates/zym-jit/src/simd_eval.rs:1701-1710,1512-1523,1595-1596` | Cross-kernel numeric divergences: `Recip`/negative `Powi` lose the sign of `-0.0` (AVX2 vs scalar), `cdiv8` switches all 8 lanes to Smith if any lane is extreme (batch-length-dependent last bits), `Powi` association differs from the CPU (`:1913-1936`), `Cot` is `1/tan` on GPU vs `cos/sin` on CPU. |
| P2-12 | `crates/zym-factor/src/factor.rs` / `factor_multivariate_z` | Beyond P0-6, 10/120 random multivariate reconstruction tests differ by a non-unit scalar for repeated non-monic factors; `together` exposes the first cases. |
| P2-13 | `crates/zym-rules/src/skeleton.rs:177-198` | Skeleton mode clears `HAS_COEFF` but copies `SMALL_INT_EXP`; a masked `Pow` therefore has a stale flag that participates in `hash_compound`, so the skeleton does not hash like the structurally equal node. Cosmetic today (only `canonical.rs:1350-1351` reads the bit) but breaks the “canonical skeleton” claim. |

### 2.4 Static-only GPU findings (not runtime-verified on this host)

Fp30 division-by-zero is P1-13 (also static; the software-adapter path falls
back to the CPU). The `LoadInput % p` and F64-feature claims were checked and
removed from the findings; see P1-13.

| Severity | Site | Finding |
|---|---|---|
| **P0 (static)** | `crates/zym-jit/src/gpu_eval.rs:484-491` vs `wgsl_codegen.rs:226-229` | 2-D y-spill dispatch for `n_pts > 16,776,960` never computes the tail (shader reads `gid.x` only); the output staging buffer keeps stale contents. Duplicate same-value writes from rows `y ≥ 1`. |
| **P0 (static)** | `crates/zym-jit/src/gpu_eval.rs:168-176`, `skeleton.rs:668-671`, `wgsl_codegen.rs:273-294` | `CompiledGpuEval::with_program` reuses the cached shader/pipeline, but constants are emitted inline. `GpuPipelineCache::prepare` therefore evaluates isomorphic expressions with the *previous* constants. |
| **P1 (static)** | `crates/zym-gpu/src/buffer_pool.rs:107-113,132-138` | Pooled buffers are recycled immediately on drop; if `readback` fails after `queue.submit`, the next `write_buffer` can race an in-flight submission. |
| **P2 (static)** | `crates/zym-gpu/shaders/nmod_gemm.wgsl:160-173`; `batch_ntt.rs:599`; `poly_mul_radix.wgsl` | The only barrier inside an `if` relies on workgroup-uniform `pivot`; several grids lack the 65535 spill and rely on `catch_unwind`+CPU fallback. |

### 2.5 WGSL shader audit (static, all shaders)

Files: `fp30_arith.wgsl`, `stockham_ntt.wgsl`, `poly_mul_radix.wgsl`,
`nmod_gemm.wgsl`, the emitted `wgsl_codegen` shaders, and the vendored copies
under `zym-jit/shaders`.

- **Barriers:** every `workgroupBarrier()` is in workgroup-uniform control flow
  (parameters/workgroup id only). One fragile site: `nmod_gemm.wgsl:160-173`
  places a barrier inside `if (piv_row != pivot)`; it is uniform today because
  both values are workgroup/uniform values, but is not type-enforced.
- **Bounds guards:** all kernels that use `gid.x` guard with
  `if (gid.x >= n) { return; }`; the four-step kernels index only by
  `workgroup_id` and match their grids. No missing guard was found. The
  exceptions are the host-dispatch spill bugs in §2.4 (y-spill tail) and the
  zero-size matrix staging edge in `gpu_eval`.
- **Multi-prime buffers:** each prime owns a disjoint
  `prime*m*k`/`prime*k*n`/`prime*m*n` slice, dispatches are sequential in one
  compute pass, and pooled buffers are held alive by RAII. No multi-prime race
  found; the only pool hazard is recycling on the `readback` error path
  (`buffer_pool.rs:107-113`, P1 static).
- **Arithmetic:** shared-memory sizes (≤ 8 KiB + 1 KiB tile), `flat_id` spill
  formulas, `u32` index bounds, and Montgomery reduction preconditions were
  checked; all are consistent with the grids. The runtime-confirmed Fp30
  division-by-zero divergence and the static `Powi`/`Cot`/`LogSumExp2` ULP
  concerns are listed in P1-13/P2-11.
- **naga validation:** `cargo test -p zym-gpu --test shaders_validate` passes
  (all shaders parse and validate under naga 0.20).

---

## 3. Full `unsafe` Audit Table

All 176 `unsafe` tokens in `crates/` were inspected. Verdicts:

- **SOUND** — invariant documented and upheld at all call sites.
- **SOUND/fragile** — correct today, but relies on a non-local invariant or a
  size/align relation not enforced by the type.
- **RISKY** — no failing path found, but the precondition is not local and a
  future caller/input can violate it.
- **BUG/UB** — a reachable (or formally reachable) contract violation.

The table contains two **static-UB** verdicts -- P0-14 (work-pool panic path)
and P0-15 (public NTT length contract) -- found by pointer/lifetime analysis
with concrete triggers and a partial runtime check (the NTT call returns with
corrupted data; the pool panic escapes containment). P1-15 (public LU slice
length) is runtime-confirmed: the short-slice trigger exits with SIGSEGV.

### 3.1 `zym-core` — 48 sites

| Site(s) | What | Verdict |
|---|---|---|
| `arena.rs:92,93` | `unsafe impl Send/Sync for ChunkedVec` | **SOUND**: unique reserve + release/acquire publication; `Sync` requires `T: Sync` |
| `arena.rs:132,165,275,293,311,338,378` | chunk directory load, chunk slice, `write`, `get_ref`, `get_slice`, growth/drop | **SOUND**: directory generations are leaked until drop; writes go to uniquely reserved slots; slices assert `off+len <= SIZE`; `get_ref` caller contract is “published index” (violated only by the Python foreign-id bug, which is a *caller* violation) |
| `node.rs:98` | `transmute::<u8, Op>` for `v < 8` | **SOUND**: `repr(u8)`, contiguous 0..=7 |
| `parallel.rs:79,80,169,170,176,219,222,225,250,262,341,351,357` | `WorkPool`/`Slot` `Send+Sync`, `transmute` of `unsafe fn`, `call_fn`, task claim loop, panic path | **BUG (P0-14)**: worker calls are caught (`:176`), the dispatcher's two calls at `:250/:262` are not; a caller-claimed panic unwinds while workers still use the stack closure. The rest of the pool (claim/reuse/ack ordering, `Slot<T>` `Sync`, `map`) is sound |
| `coeff/sd_ntt.rs:261,278,286,296,336,423,428,449,507,523,550` | AVX2/FMA f64 NTT helpers, `transform`, `forward/inverse/pointwise` | **BUG (P0-15)**: `ntt_forward`/`ntt_inverse` are public safe APIs with only `debug_assert!(is_power_of_two)` (`:502,:518`); release OOB for `n = 6` and twiddle-cache aliasing. All intrinsic calls are correctly gated by `fma_enabled()` (avx2+fma), and the transform/tail arithmetic is otherwise sound for power-of-two lengths. The three `unsafe` dispatch blocks at `:507/:523/:550` are sound |


The sharded intern table (`intern.rs`) contains no `unsafe`: `Shard { RwLock<HashTable<Slot8>> }`
and 8-byte `Slot8` copies; the arena's `slot_matches` walk is safe Rust. The
`BigArena` `clear()` contract (outstanding `Coeff8` references must be dropped)
is upheld by `ScratchScope`/`reset_scratch`; the repeated-simplify probe
(§4.1) confirmed `Δbase_big = 0` after the first call.

### 3.2 `zym-jit` — 34 sites

| Site(s) | What | Verdict |
|---|---|---|
| `simd_eval.rs:81` | `from_raw_parts_mut` over `ScratchLine` (`align(64)`, `[f64;8]`) | **SOUND/fragile**: size == align == 64, fully initialised; a future field/array change would break it. Add a const assert |
| `simd_eval.rs:148,149,916,917,2197,2198` | `Send/Sync` for `OutCols`, `OutComplexCols`, `AosCols` | **SOUND**: disjoint point ranges; only `*const` inputs shared. `Sync` is not needed for `detach` but harmless |
| `simd_eval.rs:324,461,1206,1462,2769` | `copy_nonoverlapping` / scalar output stores | **SOUND**: guarded by `p+lanes <= end <= n_pts`; columns uniformly validated |
| `simd_eval.rs:479,486` | `ld4`/`st4` unaligned 32-byte accesses | **SOUND**: `loadu`/`storeu`; 8 valid `f64` per call at every site |
| `simd_eval.rs:534-736,787-819` | `exec_avx2!` slot addressing, second pass, tail | **SOUND**: group offset `g*8`; scratch stride 32; tail `p..end` covers the remainder exactly; no partial stores |
| `simd_eval.rs:675-676` | unconditional `a_ptr`/`b_ptr` formation | **RISKY (formal UB)**: see P2-9; fix by moving into the arms or tightening `validate()` |
| `simd_eval.rs:824` | `powi_avx2` | **SOUND** (pure registers) |
| `simd_eval.rs:1475,1497,1557,1608` | `cmul8`, `cdiv8`, `cpowi8`, `eval_complex_range_avx2` | **SOUND as used / RISKY**: missing `#[target_feature]` on the first two (P2-10); numeric divergences P2-11. All `get_unchecked` sites gated by `validate()` + length checks |
| `simd_eval.rs:2224,2243,2244,2257` | AoS column raw pointers | **SOUND**: lengths `n`, tile buffers exactly `n_outs*64` |
| `simd_eval.rs:2557,2569` | wasm `load2`/`store2` | **SOUND as used / RISKY**: safe `fn` with unvalidated `slot`; all callers pass validated slots |
| `ir.rs:171` | `transmute::<u8, Opcode>` | **SOUND**: contiguous `repr(u8)` 0..=30 |

### 3.3 `zym-py` — 18 sites

| Site(s) | What | Verdict |
|---|---|---|
| `compiled.rs:59,60` | `Send/Sync for Span` | **BUG**: justified by a false pinning guarantee (P0-10) |
| `compiled.rs:63,75,87,98` | `slice_f64*`, `slice_c128*` | **RISKY**: only `debug_assert` size checks; `Span.byte_len` is the release check and is not revalidated against later resizes (P0-10) |
| `compiled.rs:155-196` | SoA/AoS slice construction | Same as above; no in-call aliasing escapes when the buffers are valid |
| `buffer_check.rs` | no `unsafe` | Validation is safe Rust; arithmetic gaps are P2-7 |

### 3.4 `zym-wasm` — 10 sites

| Site(s) | What | Verdict |
|---|---|---|
| `expr.rs:134,140` | `RefFromWasmAbi::ref_from_abi` + `&*raw` after dropping the anchor | **RISKY**: no guard; `live_ptr` heuristic (P2-8). Self-reentrancy is safe because `WasmRefCell` takes shared borrows (`e.add(e)`, `e.mul(e)`, `parallel([e,e])`, `subs([x],[x])`, `compile([e,e],[x])` all verified OK in Node) |
| `compiled.rs:76,80,90,93,419,424,543,549` | `as_c128`/`as_c128_mut` casts | **SOUND**: alignment of `[f64;2]` == 8; length `flat.len()/2` never exceeds the allocation; odd length drops one `f64`, never UB |
| `compiled.rs` (other `from_raw_parts`) | session views | **SOUND** under the 1 GiB cap; no user-supplied length raw |

### 3.5 `zym-gpu`, `zym-poly`, `zym-factor`, `zym-groebner` — 56 sites

| Site(s) | What | Verdict |
|---|---|---|
| `gpu/simd_lu.rs:150,164,174,186,264,293` | AVX2 Montgomery LU kernels and callers | **BUG (P1-15)** on the public entry `det_mod_prime_simd`: it does not assert `data.len() == n*n`, and `gemm_row`/`panel_row` raw stores then overrun a short slice. Inside the crate all callers pass `n*n`; the kernels themselves (4-lane/8-lane loops, scalar tails, Montgomery ranges `0 <= x < p < 2^31`, AVX2 gate) are sound |
| `gpu/simd_lu.rs:367,378,588,677,702,736` | `Fp::new`/intrinsic blocks | **SOUND**: same AVX2 gate, in-bounds slice indexing before vector loops |
| `groebner/f4_fast.rs:169,235` | `mont_axpy_avx2` | **SOUND as used**: `#[target_feature(enable="avx2")]`, called only after `is_x86_feature_detected!`; `dst.len() == src.len()` and the scalar tail covers `len % 8` |
| `poly/mul/hash.rs:113,114,367` | `SendPtr<T>` `Send/Sync`, scatter | **SOUND**: hash partitions have disjoint key ranges; each shard is owned by one worker; pointer payload is not aliased mutably |
| `poly/fft/ntt30.rs:225-347,420-585` | AVX2 Montgomery NTT | **SOUND as used**: runtime gate; slice lengths are powers of two; tail loop scalar; twiddle tables sized by `len/2` |
| `poly/mul/array.rs:808-899,1091-1122` | tile scatter / `get_unchecked` | **SOUND**: loop indices are `< a.len()`/`< b.len()`; tiles clamp to the accumulator bounds. A debug build would use safe indexing; release relies on the local index invariants |
| `factor/dense_mod.rs:1078-1090`, `poly/resultant.rs:2461-2476` | test-only `GlobalAlloc` counters | **SOUND**: pure forwarding to `System` |
| `zym/tests/facade_suite.rs:26-43` | test-only `GlobalAlloc` counter | **SOUND**: forwards to `System` |

### 3.6 Crates with `#![forbid(unsafe_code)]` or no unsafe

`zym-linalg`, `zym-rules`, `zym-calculus`, `zym-syntax`, `zym` (library), and
`zym-groebner` outside the one AVX2 helper contain **zero** unsafe code.

---

## 4. Verified-Safe Matrix

### 4.1 Representation & boundary invariants

| Oracle | Iterations | Result |
|---|---:|---|
| Custom-fun `promote_to_base`/`copy_expr_from`, arity 0–3 + nested | 5 shapes × 2 ops | PASS (arity and symbol preserved) |
| Wide `Add`/`Mul` arity 0,1,3,255,256,300,1000,65534,65535,65536,70000 through scratch + promote + `structural_cmp` | 11 sizes × 2 ops | PASS |
| `Parallel` Ext arity 2,300,1000,65533 through scratch/promote | 4 sizes | PASS |
| All 15 `ExtKind` variants base/scratch hash, structural cmp, promote, copy (Relation, Logic, Set, Piecewise, Integral, Limit, Sum, Product, RootOf, Complex, Float, Const, Special, Order, Parallel) | 15 kinds | PASS |
| Base/scratch identical content: meta hash, `structural_cmp`, mixed-region `add` → promote to same id | 6 checks | PASS |
| `Coeff8` boundaries: `i64::MIN/MAX`, `±2^61±1`, `±2^62±1`, rational `±2^29`, den `u32::MAX`, 0/1, 1/0, gcd edges | 20+ checks | PASS |
| `BigArena` promotion + `reset_scratch` (nodes, ext, children, big) | 2 checks | PASS |
| Big-arena leak: `simplify((x + 2^70)^3)` repeated | 200 calls | PASS: `Δbase_big = 0`, `Δbase_nodes = 0`, `scratch_nodes = 0` after the first call |
| `ScratchScope` reclamation after each rewrite | 28,000 op-cases | PASS: `scratch_nodes == 0`, `scratch_big == 0` |
| `Arena::new` interning of 0/1 ids, deterministic hash | 1 | PASS |

### 4.1.1 Base/Scratch identity search

Every `HashMap<ExprId, _>`, `HashSet<ExprId>`, dense `Vec<u32>` memo, and raw
`ExprId ==` comparison in `zym-core`, `zym-rules`, `zym-calculus`, `zym-jit`, and
`zym-poly` was inspected. `ExprId` hashing/equality includes the region bit, so
keys never collide across regions; `DiffMemo` explicitly offsets scratch ids by
`base_nodes` (`zym-rules/src/diff.rs:66-103`). The only value-level cross-region
defect is the `MPoly` coefficient arena (P0-1); the `ExprId` memos themselves are
sound. `PromoteScratch` uses a region-local dense map and `promote_to_base`
returns the existing base id for base input, so promotions are stable.

### 4.2 Wide nodes through every layer

```
parse("x0 + ... + x299") -> 300 logical children; to_infix/parse and
to_latex/parse_latex exact; simplify and simplify_fast unchanged;
diff wrt x0 = 1; subs -> 299 children; compile([sum], 300 vars) -> 45150
parse("x0 * ... * x299") -> 300 children; both round trips exact; simplify unchanged
arity 1,000: add/mul parse, to_infix and to_latex exact; simplify/simplify_fast
unchanged; diff wrt x0 = 1; compile([sum], 1000 vars) evaluates to 1000 at all-ones
```

### 4.3 Rewrite engine (Rust fuzz, 28,000 op-cases)

- `cost(out) <= cost(in)` for `simplify_fast`: **0 violations**.
- Scratch leaks after every rewrite: **0** (`scratch_nodes == 0`,
  `scratch_big == 0`).
- Output `is_canonical`: **1** failure (P2-1, `together` `0^-1`).
- Panics: 67, all the P0-1 family (no other panic class).
- `powdenest`/`logcombine`/`expand_log` without `force`: no numeric changes on
  ±real and complex points in this corpus; the `force=True` variants changed
  branch values on 63/31,680 cases, which is their documented semantics.

### 4.4 Differential calculus

| Oracle | Cases | Result |
|---|---:|---|
| `diff` vs SymPy, built-ins, ±real + complex | 500 | 500/500 within 1e-9 |
| `diff(integrate(f))` vs `f` | 83 integrated (+23 inert) | 83/83 within 1e-12 |
| `eigenvals` vs SymPy multiset | 30 (2×2/3×3) | 30/30 |
| `solve` residual for ordinary polynomial/rational/exp/log cases | 13 of 18 | correct (5 families fail, P0-12/P1-11) |

### 4.5 Algebra engines

| Oracle | Cases | Result |
|---|---:|---|
| `mul` router vs `mul_naive`, distributivity, exact division (bivariate, mixed orders, huge coefficients) | 399 | 399/399 |
| `mul_nmod` vs naive with `p | lc(A)` (unlucky prime) | 200 | 200/200 |
| High-degree repacking (8→16 bits), degrees 200/400/2000 | 3 | 3/3 |
| `gcd` divides both and cofactors coprime | 300 | 300/300 |
| `DenseMatrix` det vs permutation formula (all four kernels) | 120 | 120/120 |
| `solve` contract `A X == den B` | 114 nonsingular | 114/114 |
| `SymMatrix` det and `M M^-1 == I` | 39 | 39/39 |
| `hnf`/`snf`/`lll` factorizations + unimodularity (`|det U| == 1`) | 80 | 80/80 |
| Gröbner: generators reduce to 0, bidirectional ideal equality vs SymPy | 7 curated + 30 random | 37/37 |

### 4.6 JIT and bindings

| Oracle | Cases | Result |
|---|---:|---|
| scalar vs wide4 vs AVX2, regular inputs, lengths 33 | 500 DAGs | 500/500 |
| same with special inputs (`0, -0, ±inf, NaN, 1e200, 1e-200`) | 500 DAGs | 481/500 (19 failures, all Hypot2 ∞→NaN propagated) |
| Existing `jit_correctness` suite | 18 tests | green |
| Exact tail lengths `0,1,3,4,7,8,31,32,33,63,64,65` (scalar vs wide4 vs AVX2) | 12 lengths | 12/12 |
| Existing `skeleton_cache` suite | 7 tests | green (but misses P0-9) |
| Skeleton cache constant swaps | 14 variants | 13/14 (P0-9) |
| Wasm self-aliasing `add/mul/parallel/subs/compile` | 5 | 5/5 no double-borrow |
| Wasm native suite | 8 tests | green |
| Python buffer validation: 0-D, negative strides, overlap, alignment | suite + directed probes | correct rejections |
| Python object lifetime/drop order of `SweepSession` | probes | no leak/double-release (data-pointer pinning is the P0-10 failure) |
| `expr -> to_infix -> parse` exact | 1,000 | 997 pass; 2 fail (P2-3 / P2-1), 1 printer exception (P2-1) |
| `expr -> to_infix(circuit) -> parse(circuit)` exact | 1,000 | 997 pass; same 2 failures |
| `expr -> to_latex -> parse_latex` exact | 1,000 | 997 pass; same 2 failures |
| `expr -> to_sympy -> from_sympy` structural/numeric | 992 converted of 1,000 | 982 pass; 8 `ComplexInfinity`/SymPy auto-evaluation gaps (P2-1 family) |

---

## 5. Recommended Fix Plan

Grouped into independently reviewable commits, highest severity first.

### Commit 1 — `fix(poly): make MPoly coefficient region explicit` (P0-1)
- Add the owning region/`&BigArena` to the MPoly context or force `from_dag` to
  `arena.coeff_for(Base, c)` and reject non-Base inputs.
- Replace every `&arena.base_big` in `mpoly.rs`, `mul/*`, `div.rs`,
  `resultant.rs`, `roots.rs` with the context’s arena.
- Regression: scratch big coefficients with and without base decoys; `simplify`/
  `fu` reproducer from §P0-1.

### Commit 2 — `fix(trig): guard constants and sign in add identities` (P0-2, P0-3)
- Rules 16/17: require `magnitude == 1`.
- Rules 22/23: use the sign of the `Sec`/`Csc` term.
- Property test: all special angles ±π/6, ±π/4, ±π/3, ±π/2 and symbolic
  arguments, both term orders, `trigsimp`/`fu`/`simplify`.

### Commit 3 — `fix(rules): rationalization, together, factorization units` (P0-4, P0-5, P0-6)
- `radsimp`: multiply the numerator by `rest_prod`.
- `factor.rs`: fold each removed component content into `content` with exponent
  `m_i`; add `debug_assert!(reconstruct == input)`.
- `together`: verify `Factorization::reconstruct == denominator` before using it;
  otherwise fall back to the product denominator.
- Regression set: `1/(2√2)`, `(x+1/3)^-2(y+2)^-2`, `(2x+1)^2`,
  `(y+1)^2(2x+1)^2`.

### Commit 4 — `fix(rules): apply real-only rules only to provably real operands` (P0-8)
- At `apply_table_rule`, when `requires_real` and `assume_real`, also reject
  bindings containing explicit non-real constants (`I`, complex `Complex`/
  `Float` pairs) and functions whose real domain excludes the argument
  (`asin`, `acos`, `log`, `sqrt`) unless `ask(Real)` is true.
- Regression: `abs(i)^2`, `sqrt((3+4i)^2)`, `log(exp(3i))`, `abs(asin(3))^2`.

### Commit 5 — `fix(rules,calculus): custom functions and Ext` (P0-7, P1-1..P1-3)
- `diff`: emit `Derivative(f(args), x)` for custom functions.
- `ac_matcher::rebuild_with_memo`: add `Op::Ext => intern_ext(...)` and route
  `Pow` through `try_pow`.
- `remove_o`: refuse to drop children from `Fun`/custom fun (or rebuild with the
  remaining logical args only when arity is preserved); make `rebuild_node`
  validate builtin arity.
- `limit` at infinity: reject `Val::Fin(e)` when `free_of(e, var)` is false.
- Regression: all four reproducers + `fu(Sin())` panic.

### Commit 6 — `fix(solve): validate roots and keep removables` (P0-12, P1-11)
- Substitute each candidate into the original numerator; drop non-finite or
  non-zero residuals (with a numerical fallback for algebraic roots).
- Keep `(x^2-a^2)/(x-a)` removable roots by canceling before the polynomial
  solve; add `Abs` and one-period trigonometric solution branches.
- Reject `rhs == 0` with negative/even inversion exponents; never build
  `0^negative` (route through `util::build_pow`).

### Commit 7 — `fix(jit): skeleton patching, Ext lowering, zero-input batches` (P0-9, P1-4, P1-5)
- Sort patch values by slot (or collect them in `patch_slots` order); add a
  mixed-symbol, multi-constant regression.
- `build_composite`: use `intern_ext` for `Op::Ext`.
- `eval_batch`/`eval_batch_with_tier`: derive `n_pts` from outputs when inputs
  are empty; use `simd_eval`’s max-of-columns logic; validate uniform lengths.
- Hypot2: add the `!hi.is_finite()` branch to `hypot2_wide4` and the AVX2 macro.

### Commit 8 — `fix(py): FFI lifetime, iterators, matrices, lock reentrancy` (P0-10, P0-11, P1-7, P1-8, P1-9, P1-14)
- Revalidate spans’ `(ptr, len, shape)` before each run; document the remaining
  restriction and stop claiming numpy pinning.
- `collect_shared`: return the context from the first pass; materialize iterators
  once in `compile()`.
- `Matrix`: `checked_mul`, cap dimensions, validate `values.len()` before alloc.
- Coerce user objects before taking `ctx.read()` (or use `try_read`/release and
  reacquire), and bound iterator collection by the expected count.

### Commit 9 — `fix(wasm): checked point counts` (P1-10)
- Reject `n_pts > MAX_SESSION_BYTES / 8`; use `checked_mul`/`plane_len` returning
  `Result`; cap `n_vars`/`n_out` products.
- Add Node regression for `2^31`, `2^31+1`, `2^29`.

### Commit 10 — `fix(gpu): division errors, dispatch tail, pipeline constants` (P1-13 + §2.4)
- Mirror the CPU division-by-zero errors for Fp30 `Div`/`Recip`/negative
  `Powi` (P1-13, static).
- Use a 1-D or offset-aware y-spill shader, or cap `n_pts`; never dispatch a
  duplicated tail.
- Emit constants through a uniform/storage buffer or invalidate the cached
  pipeline when `CompiledGpuEval::with_program` swaps constants.
- Hardening: request `SHADER_F64` when available and return `JitError` (not a
  panic) if the adapter cannot create the F64 profile; the “cannot be created”
  claim did not reproduce on llvmpipe.

### Commit 11 — `chore: P2 correctness and hardening`
- `pow(0, negative)` policy + `is_canonical` consistency.
- skeleton float/const masking; `mul_naive` repacking.
- series `O(...)` validity checks.
- `simd_eval` pointer formation/`target_feature`/`-0.0` and `ln_1p` parity.
- `buffer_check` checked arithmetic; `Span` documentation; wasm `borrow()` guard.
- GPU pool in-flight tracking and grid caps.

### Commit 12 — `fix(core,gpu): unsafe panic/length contracts` (P0-14, P0-15, P1-15)
- Work pool: catch panics on the dispatcher path, set `crashed`, recompute
  serially, and add a panic-path test.
- `ntt_forward`/`ntt_inverse`: `assert!` power-of-two and key the twiddle cache
  by `n`; add a release-mode test for `n = 6, 10, 12, 20`.
- `det_mod_prime_simd`: assert `data.len() == n*n` (or return `Result`); add a
  short-slice test under a guard-page allocation.

### Suggested verification gate
- Add the reproducers from §2 as permanent tests (they are small).
- Add `debug_assert!(reconstruct == input)` to both factorizers and
  `debug_assert!(out == input || numeric_eq(...))` to every real-only rule.
- Run the oracle harnesses from this audit in CI with fixed seeds; the Rust
  harnesses need no SymPy and run in seconds.

---

## 6. Reproduction & Cleanup

All probe files created for this audit were deleted after the report was written:

```
crates/zym-core/tests/zz_audit_core.rs
crates/zym-core/tests/zz_audit_ext.rs
crates/zym-core/tests/zz_audit_ext_all.rs
crates/zym-core/tests/zz_audit_ub.rs
crates/zym-poly/tests/zz_audit_poly.rs
crates/zym-poly/tests/zz_audit_region.rs
crates/zym-rules/tests/zz_audit_focus.rs
crates/zym-rules/tests/zz_audit_sound.rs
crates/zym-calculus/tests/zz_audit_calc.rs
crates/zym-jit/tests/zz_audit_jit.rs
crates/zym-jit/tests/zz_audit_parity.rs
crates/zym-linalg/tests/zz_audit_linalg.rs
crates/zym-factor/tests/zz_audit_factor.rs
crates/zym-jit/tests/zz_audit_500.rs
crates/zym-jit/tests/zz_audit_tails.rs
crates/zym-gpu/tests/zz_audit_ub.rs
/tmp/zym_audit_oracle.py, /tmp/zym_audit_calc.py, /tmp/zym_audit_syntax.py
/tmp/zym-current, /tmp/zym-wasm-pkg, /tmp/ffi_*.py, /tmp/wasm_probe*.mjs
```

`git status` after cleanup contains only `docs/audit/p6-comprehensive-audit.md`
(plus any pre-existing untracked files, untouched).

`crates/zym-poly/tests/zz_triage_bits.rs` is a pre-existing untracked triage
file (not created by this audit). It does not compile against the current API
(`MonoOrder` is no longer exported; `MPoly::divides` takes `&BigArena`), so it
was moved aside for the workspace run and restored byte-for-byte afterwards.
It remains untracked and untouched, exactly as found.

The Python extension used for the oracles was built from the current tree with
`cargo build -p zym-py --release --features extension-module` and loaded via
`PYTHONPATH`; SymPy 1.14.0, NumPy 2.3.5, Python 3.14.4. The wasm probes used
`wasm32-unknown-unknown` + `wasm-bindgen 0.2.130` + Node 24.18.0.

**Environment limitation:** this WSL2 host exposes only llvmpipe (software
Vulkan). The §2.4 and P1-13 findings are static-review findings verified at the
IR/shader-source level: llvmpipe is a software adapter, so `eval_fp30`/
`eval_f64` took the CPU fallback and could not execute the shader path. The CPU
mirrors of F32/Fp30 and the naga shader-validation tests pass.
