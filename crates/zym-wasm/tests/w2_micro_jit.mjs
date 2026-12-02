//! W2 regression suite for the zero-dependency Wasm micro-JIT.
//!
//! Run against a wasm-bindgen nodejs package:
//!
//! ```bash
//! ZYM_PKG=crates/zym-wasm/pkg node crates/zym-wasm/tests/w2_micro_jit.mjs
//! ```
//!
//! Covers every mode (`Real`, `ComplexSoa`, `ComplexAos`), the SIMD tail and
//! odd point counts, differential parity against the interpreter, complex
//! parameters, extreme complex division, `Hypot2`/`Powi`/transcendentals,
//! memory growth and pointer freshness, the zero-allocation hot loop, close
//! safety, and the `emitWasm` / `setJitEnabled` surface.

import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const PKG = process.env.ZYM_PKG
  ? resolve(process.env.ZYM_PKG)
  : resolve(HERE, "..", "pkg");

const require = createRequire(import.meta.url);
const zym = require(resolve(PKG, "zym_wasm.js"));

let checks = 0;
let failures = 0;
function check(cond, msg) {
  checks += 1;
  if (!cond) {
    failures += 1;
    console.error(`  FAIL  ${msg}`);
  }
}
function throws(fn, msg) {
  let threw = false;
  try {
    fn();
  } catch {
    threw = true;
  }
  check(threw, msg);
}
function section(name) {
  console.log(`\n== ${name} ==`);
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const ctx = new zym.ZymContext();
const [s, R1, R2, C, gm] = ctx.symbols("s R_1 R_2 C gm");
const H = ctx
  .parse("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 * R_2)", true)
  .foldParallel();
const RLC = zym.compile([H, H.diff(R1), H.diff(C)], [s], [R1, R2, C, gm]);
const PARAMS = [1e3, 1e3, 1e-9, 2e-3];

function omega(i, n = 1000) {
  return 2 * Math.PI * 10 ** ((6 * i) / Math.max(n - 1, 1));
}

function fillComplex(sess, n, mode) {
  for (let i = 0; i < n; i++) {
    const re = 0.25 * Math.sin(i * 0.37);
    const im = omega(i);
    if (mode === "soa") {
      sess.varReView(0)[i] = re;
      sess.varImView(0)[i] = im;
    } else {
      const v = sess.varView(0);
      v[2 * i] = re;
      v[2 * i + 1] = im;
    }
  }
}

function fillReal(sess, n) {
  const v = sess.varView(0);
  for (let i = 0; i < n; i++) v[i] = 0.1 + omega(i);
}

function create(mode, n) {
  return mode === "soa"
    ? RLC.createComplexSoaSession(n)
    : mode === "aos"
      ? RLC.createComplexSession(n)
      : RLC.createRealSession(n);
}

function capture(sess, mode) {
  if (mode === "soa") {
    return [sess.outReView().slice(), sess.outImView().slice()];
  }
  return [sess.outView().slice()];
}

function fill(sess, mode, n) {
  if (mode === "real") fillReal(sess, n);
  else fillComplex(sess, n, mode);
}

function runMode(sess, mode, complexParams = false) {
  if (complexParams) sess.runComplex();
  else sess.runParams(PARAMS);
}

// Mixed absolute/relative error; well-defined for tiny and large values.
function relDiff(a, b) {
  let worst = 0;
  for (let k = 0; k < a.length; k++) {
    for (let i = 0; i < a[k].length; i++) {
      const x = a[k][i];
      const y = b[k][i];
      if (Number.isNaN(x) !== Number.isNaN(y)) return Infinity;
      if (Number.isNaN(x)) continue;
      if (!Number.isFinite(x) || !Number.isFinite(y)) {
        if (x !== y) return Infinity;
        continue;
      }
      const d = Math.abs(x - y) / (1 + Math.abs(y));
      if (d > worst) worst = d;
    }
  }
  return worst;
}

function allFinite(parts) {
  for (const arr of parts) for (const v of arr) if (!Number.isFinite(v)) return false;
  return true;
}

function moduleImports(bytes) {
  const m = new WebAssembly.Module(bytes);
  return WebAssembly.Module.imports(m);
}

// ---------------------------------------------------------------------------
// 1. Differential parity in all three modes, including SIMD tail boundaries
// ---------------------------------------------------------------------------
section("differential parity (JIT vs interpreter)");
for (const mode of ["soa", "aos", "real"]) {
  for (const n of [1, 2, 3, 31, 63, 64, 65, 127, 128, 129, 255, 1000]) {
    const sess = create(mode, n);
    fill(sess, mode, n);
    check(
      sess.jitActive === n >= 64,
      `${mode} n=${n}: jitActive=${sess.jitActive}, expected ${n >= 64}`
    );
    runMode(sess, mode);
    const on = capture(sess, mode);
    sess.setJitEnabled(false);
    runMode(sess, mode);
    const off = capture(sess, mode);
    const d = relDiff(on, off);
    check(d < 5e-14, `${mode} n=${n}: JIT/interp max err ${d.toExponential(3)}`);
    // Re-enabling must not rebuild or change results.
    sess.setJitEnabled(true);
    check(sess.jitActive === n >= 64, `${mode} n=${n}: re-enable state`);
    if (n >= 64) {
      runMode(sess, mode);
      const again = capture(sess, mode);
      check(relDiff(on, again) === 0, `${mode} n=${n}: cached kernel is deterministic`);
    }
    sess.close();
  }
}

// ---------------------------------------------------------------------------
// 2. Complex parameters (SoA only) and runRealParams on complex sessions
// ---------------------------------------------------------------------------
section("complex parameters");
{
  const n = 1000;
  const sess = RLC.createComplexSoaSession(n);
  fillComplex(sess, n, "soa");
  check(sess.jitActive, "soa complex params: JIT active");
  sess.runComplexParams([100, 1e3, 1e-9, 2e-3], [5, -2, 1e-12, 3e-4]);
  const on = capture(sess, "soa");
  sess.setJitEnabled(false);
  sess.runComplexParams([100, 1e3, 1e-9, 2e-3], [5, -2, 1e-12, 3e-4]);
  const off = capture(sess, "soa");
  const d = relDiff(on, off);
  check(d < 5e-14, `soa complex params: max err ${d.toExponential(3)}`);
  check(allFinite(on), "soa complex params: finite outputs");
  sess.close();
}
{
  // runParams() on complex layouts must use real parameters, not stale imag.
  for (const mode of ["soa", "aos"]) {
    const n = 200;
    const sess = create(mode, n);
    fillComplex(sess, n, mode);
    sess.runParams(PARAMS);
    const on = capture(sess, mode);
    sess.setJitEnabled(false);
    sess.runParams(PARAMS);
    const off = capture(sess, mode);
    const d = relDiff(on, off);
    check(d < 5e-14, `${mode} runParams: max err ${d.toExponential(3)}`);
    sess.close();
  }
}

// ---------------------------------------------------------------------------
// 3. Extreme complex division and lane independence
// ---------------------------------------------------------------------------
section("extreme complex division");
{
  const prog = zym.compile([ctx.parse("1/s")], [s], []);
  const points = [
    [1e-300, 1e-300],
    [1e300, 1e300],
    [1e-160, 0],
    [0, 1e-160],
    [1e160, 1e160],
    [1e-200, 1e200],
    [1e200, 1e-200],
    [3, 4],
    [1e150, 1e150],
    [0, 0],
    [0, 1e-300],
    [1e-300, 0],
    [1e308, 1e308],
    [-1e-300, 1e-300],
    [-1e300, -1e300],
    [1, -1],
  ];
  const stableRecip = ([a, b]) => {
    const m = Math.max(Math.abs(a), Math.abs(b));
    if (m === 0) return [NaN, NaN];
    if (m > 1e150 || m < 1e-150) {
      const inv = 1 / m;
      const ar = a * inv,
        bi = b * inv;
      const den = ar * ar + bi * bi;
      return [ar / den / m, -bi / den / m];
    }
    const den = a * a + b * b;
    return [a / den, -b / den];
  };
  const n = 130; // >= 64 (JIT) and even/odd split across the SIMD pair loop
  const sess = prog.createComplexSoaSession(n);
  check(sess.jitActive, "extreme div: JIT active");
  for (let i = 0; i < n; i++) {
    const p = points[i % points.length];
    sess.varReView(0)[i] = p[0];
    sess.varImView(0)[i] = p[1];
  }
  sess.runParams([]);
  const re = sess.outReView().slice();
  const im = sess.outImView().slice();
  let worst = 0;
  let finiteOk = true;
  for (let i = 0; i < n; i++) {
    const [er, ei] = stableRecip(points[i % points.length]);
    for (const [got, want] of [
      [re[i], er],
      [im[i], ei],
    ]) {
      if (Number.isNaN(want)) {
        if (!Number.isNaN(got)) finiteOk = false;
        continue;
      }
      if (!Number.isFinite(got)) finiteOk = false;
      const d = Math.abs(got - want) / (1 + Math.abs(want));
      if (!(d <= worst)) worst = d;
    }
  }
  check(finiteOk, "extreme div: finite where finite expected / NaN where expected");
  check(worst < 1e-12, `extreme div: max err ${worst.toExponential(3)}`);

  // Ordinary values must still match the interpreter.
  sess.setJitEnabled(false);
  sess.runParams([]);
  const ire = sess.outReView();
  const iim = sess.outImView();
  for (const i of [7, 23, 39, 111]) {
    check(
      Math.abs(ire[i] - re[i]) <= 1e-15 * (1 + Math.abs(ire[i])) &&
        Math.abs(iim[i] - im[i]) <= 1e-15 * (1 + Math.abs(iim[i])),
      `extreme div: normal point ${i} matches interpreter`
    );
  }
  sess.close();

  // Lane independence: the same tiny reciprocal at the head, an even index
  // and the odd tail index must be bit-identical.
  const tail = prog.createComplexSoaSession(65);
  tail.varReView(0).set([1e-300, 7, 1e-300, ...Array(61).fill(1), 1e-300]);
  tail.varImView(0).set([1e-300, -3, 1e-300, ...Array(61).fill(2), 1e-300]);
  tail.runParams([]);
  const tr = tail.outReView();
  const ti = tail.outImView();
  check(
    tr[0] === tr[2] && ti[0] === ti[2] && tr[0] === tr[64] && ti[0] === ti[64],
    "extreme div: lane-independent results"
  );
  check(Number.isFinite(tr[0]) && Number.isFinite(ti[0]), "extreme div: tiny reciprocal finite");
  tail.close();
}

// ---------------------------------------------------------------------------
// 4. Hypot2, LogSumExp2, Powi, Powf
// ---------------------------------------------------------------------------
section("stable primitives and integer powers");
{
  const [a, b] = ctx.symbols("a b");
  const hypot = ctx.parse("sqrt(a*a + b*b)");
  const prog = zym.compile([hypot], [a, b], []);
  const n = 257;
  const sess = prog.createRealSession(n);
  const va = sess.varView(0);
  const vb = sess.varView(1);
  const xs = new Float64Array(n);
  const ys = new Float64Array(n);
  const extremes = [1e200, 1e-200, 1e308, 1e-308, 3, 4, 0, -1e200];
  for (let i = 0; i < n; i++) {
    const x = i < extremes.length ? extremes[i] : 0.5 + i * 0.25;
    const y = i < extremes.length ? extremes[extremes.length - 1 - i] : -0.75 + i * 0.125;
    xs[i] = x;
    ys[i] = y;
    va[i] = x;
    vb[i] = y;
  }
  check(sess.jitActive, "hypot: JIT active");
  sess.run();
  const got = sess.outView().slice();
  let worst = 0;
  for (let i = 0; i < n; i++) {
    const want = Math.hypot(xs[i], ys[i]);
    if (Number.isNaN(want) || want === 0) {
      if (got[i] !== want) worst = Infinity;
      continue;
    }
    worst = Math.max(worst, Math.abs(got[i] - want) / want);
  }
  check(worst < 1e-14, `hypot: max rel err ${worst.toExponential(3)}`);
  check(Number.isFinite(got[0]) && Number.isFinite(got[2]), "hypot: no overflow at 1e200/1e308");
  sess.close();

  const lse = ctx.parse("log(exp(a) + exp(b))");
  const lprog = zym.compile([lse], [a, b], []);
  const lsess = lprog.createRealSession(n);
  const la = lsess.varView(0);
  const lb = lsess.varView(1);
  for (let i = 0; i < n; i++) {
    la[i] = i < 8 ? [1000, -1000, 0, 700, -700, 1, -1, 0][i] : 0.5 * i;
    lb[i] = i < 8 ? [-1000, 1000, 0, 700, -700, -1, 1, 0][i] : -0.25 * i;
  }
  lsess.run();
  const lgot = lsess.outView().slice();
  let lworst = 0;
  for (let i = 0; i < n; i++) {
    const x = la[i],
      y = lb[i];
    const m = Math.max(x, y);
    const want = m + Math.log(Math.exp(x - m) + Math.exp(y - m));
    lworst = Math.max(lworst, Math.abs(lgot[i] - want) / (1 + Math.abs(want)));
  }
  check(lworst < 1e-14, `logsumexp: max err ${lworst.toExponential(3)}`);
  check(Number.isFinite(lgot[0]) && Number.isFinite(lgot[1]), "logsumexp: no overflow at ±1000");
  lsess.close();
}
{
  const x = ctx.symbols("x")[0];
  const prog = zym.compile(
    [ctx.parse("x^5 + x^(-3) + x^0 + x^1 + x^10")],
    [x],
    []
  );
  const n = 513;
  const sess = prog.createRealSession(n);
  const v = sess.varView(0);
  for (let i = 0; i < n; i++) v[i] = 1 + i * 1e-3;
  check(sess.jitActive, "powi: JIT active");
  sess.run();
  const on = sess.outView().slice();
  sess.setJitEnabled(false);
  sess.run();
  const off = sess.outView().slice();
  const d = relDiff([on], [off]);
  check(d < 1e-13, `powi: max err ${d.toExponential(3)}`);
  sess.close();

  const pf = zym.compile([ctx.parse("x^1.5 + x^2.5 + x^0.5")], [x], []);
  const psess = pf.createRealSession(n);
  const pv = psess.varView(0);
  for (let i = 0; i < n; i++) pv[i] = 1 + i * 1e-3;
  psess.run();
  const pon = psess.outView().slice();
  psess.setJitEnabled(false);
  psess.run();
  const poff = psess.outView().slice();
  const pd = relDiff([pon], [poff]);
  check(pd < 1e-12, `powf: max err ${pd.toExponential(3)}`);
  psess.close();
}

// ---------------------------------------------------------------------------
// 5. Transcendentals (Math imports) and complex fallback
// ---------------------------------------------------------------------------
section("transcendentals");
{
  const x = ctx.symbols("x")[0];
  const expr = ctx.parse(
    "sin(x) + cos(x) + tan(x) + exp(x) + log(x + 2) + sqrt(x + 3) + " +
      "sinh(x) + cosh(x) + tanh(x) + asin(x/20) + atan(x) + abs(x) + " +
      "sec(x) + csc(x) + cot(x)"
  );
  const prog = zym.compile([expr], [x], []);
  const n = 1000;
  const sess = prog.createRealSession(n);
  const v = sess.varView(0);
  for (let i = 0; i < n; i++) v[i] = 0.1 + (1.1 * i) / n;
  check(sess.jitActive, "transcendental real: JIT active");
  sess.run();
  const on = sess.outView().slice();
  sess.setJitEnabled(false);
  sess.run();
  const off = sess.outView().slice();
  const d = relDiff([on], [off]);
  check(d < 1e-12, `transcendental real: max err ${d.toExponential(3)}`);
  check(allFinite([on]), "transcendental real: finite outputs");
  sess.close();

  const bytes = prog.emitWasm("real", false);
  const imports = moduleImports(bytes);
  const names = imports.map((i) => i.name).sort();
  for (const fn of ["sin", "cos", "tan", "exp", "log", "sinh", "asin", "atan"]) {
    check(names.includes(fn), `transcendental emitWasm imports Math.${fn}`);
  }
  check(
    imports.every((i) => i.module === "m" || i.module === "e"),
    "transcendental emitWasm only imports e/m"
  );
}
{
  // Complex transcendentals are unsupported by the emitter: emitWasm throws and
  // a session falls back to the interpreter instead of failing.
  const z = ctx.symbols("z")[0];
  const prog = zym.compile([ctx.parse("sin(z)")], [z], []);
  throws(() => prog.emitWasm("complex_soa", true), "complex sin emitWasm throws");
  const sess = prog.createComplexSoaSession(128);
  check(!sess.jitActive, "complex sin session falls back to interpreter");
  sess.setJitEnabled(true);
  check(!sess.jitActive, "complex sin stays disabled after setJitEnabled(true)");
  sess.varReView(0)[0] = 1;
  sess.varImView(0)[0] = 2;
  sess.runParams([]);
  check(Number.isFinite(sess.outReView()[0]), "complex sin interpreter still works");
  sess.close();
}

// ---------------------------------------------------------------------------
// 6. emitWasm surface
// ---------------------------------------------------------------------------
section("emitWasm surface");
{
  for (const mode of ["real", "complex_soa", "complex_aos"]) {
    for (const simd of [false, true]) {
      const bytes = RLC.emitWasm(mode, simd);
      check(bytes instanceof Uint8Array, `${mode} simd=${simd}: returns Uint8Array`);
      check(
        bytes.length > 8 &&
          bytes[0] === 0 &&
          bytes[1] === 0x61 &&
          bytes[2] === 0x73 &&
          bytes[3] === 0x6d,
        `${mode} simd=${simd}: wasm magic`
      );
      check(WebAssembly.validate(bytes), `${mode} simd=${simd}: WebAssembly.validate`);
      const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
      check(
        imports.some((i) => i.module === "e" && i.name === "m"),
        `${mode} simd=${simd}: imports memory e.m`
      );
      check(
        imports.some((i) => i.module === "e" || i.module === "m") &&
          !imports.some((i) => i.module !== "e" && i.module !== "m"),
        `${mode} simd=${simd}: only e/m imports`
      );
    }
  }
  throws(() => RLC.emitWasm("bogus", true), "emitWasm rejects an unknown mode");
}

// ---------------------------------------------------------------------------
// 7. Memory growth, fresh pointers, and the zero-allocation loop
// ---------------------------------------------------------------------------
section("memory growth and allocation behaviour");
{
  const n = 1000;
  const sess = RLC.createComplexSoaSession(n);
  fillComplex(sess, n, "soa");
  sess.runParams(PARAMS);
  const before = capture(sess, "soa");
  const bufBefore = sess.outReView().buffer.byteLength;

  // Force linear-memory growth with large transient sessions.
  const big = [];
  for (let i = 0; i < 4; i++) {
    big.push(RLC.createComplexSoaSession((i + 1) * 250_000));
  }
  for (const x of big) x.close();
  const bufAfter = sess.outReView().buffer.byteLength;
  const grew = bufAfter > bufBefore;
  console.log(`  info  memory ${bufBefore} -> ${bufAfter} bytes (grew=${grew})`);

  // The session's Vecs were reallocated out of the way, so its cached data
  // offsets no longer describe the same bytes. Re-fetch every view, then run:
  // run_jit() must read fresh Vec pointers instead of a cached address.
  fillComplex(sess, n, "soa");
  sess.runParams(PARAMS);
  const after = capture(sess, "soa");
  check(relDiff(before, after) === 0, "memory growth: JIT results survive growth");

  // Zero-allocation hot loop: stable wasm memory and stable outputs.
  const loopBuf = sess.outReView().buffer;
  const loopBytes = loopBuf.byteLength;
  const ref = capture(sess, "soa");
  for (let i = 0; i < 5000; i++) {
    sess.runParams([100 + (i % 7), 1e3, 1e-9, 2e-3]);
  }
  sess.runParams(PARAMS);
  const end = capture(sess, "soa");
  check(relDiff(ref, end) === 0, "hot loop: outputs deterministic");
  check(
    sess.outReView().buffer === loopBuf && sess.outReView().buffer.byteLength === loopBytes,
    "hot loop: wasm memory did not grow"
  );
  sess.close();
}

// ---------------------------------------------------------------------------
// 8. Close safety and toggling
// ---------------------------------------------------------------------------
section("close safety");
{
  const n = 100;
  const sess = RLC.createComplexSoaSession(n);
  fillComplex(sess, n, "soa");
  check(sess.jitActive, "close: JIT active before close");
  sess.runParams(PARAMS);
  sess.close();
  check(sess.closed, "close: closed flag");
  check(!sess.jitActive, "close: JIT inactive after close");
  throws(() => sess.runParams(PARAMS), "close: runParams after close throws");
  throws(() => sess.run(), "close: run after close throws");
  sess.setJitEnabled(true);
  check(!sess.jitActive, "close: cannot revive the JIT");
  sess.close();
  check(sess.closed, "close: idempotent");
}
{
  const sess = RLC.createRealSession(65);
  check(sess.jitActive, "toggle: initially active");
  sess.setJitEnabled(false);
  check(!sess.jitActive, "toggle: disabled");
  sess.setJitEnabled(false);
  check(!sess.jitActive, "toggle: idempotent disable");
  sess.setJitEnabled(true);
  check(sess.jitActive, "toggle: re-enabled");
  sess.close();
}

// ---------------------------------------------------------------------------
// Summary
// ---------------------------------------------------------------------------
console.log(`\n${checks - failures}/${checks} checks passed`);
if (failures > 0) {
  console.error(`${failures} failure(s)`);
  process.exit(1);
}
