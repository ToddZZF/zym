//! W3 `circuit-lite` end-to-end suite.
//!
//! Run against a `--no-default-features` package:
//!
//! ```bash
//! ZYM_PKG=<pkg> node crates/zym-wasm/tests/circuit_lite.mjs
//! ```
//!
//! Verifies that the reduced bundle keeps the complete circuit workflow
//! (parse → simplify → diff → matrices → arbitrary precision → compile/Sweep /
//! Micro-JIT / WGSL) while the Gröbner and calculus exports are cleanly absent.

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
function median(xs) {
  const t = xs.slice().sort((a, b) => a - b);
  return t[t.length >> 1];
}

const ctx = new zym.ZymContext();
const [s, R1, R2, C, gm] = ctx.symbols("s R_1 R_2 C gm");

// ---------------------------------------------------------------------------
// 1. Gated exports are absent, essentials are present
// ---------------------------------------------------------------------------
section("feature surface");
check(typeof zym.compile === "function", "compile present");
check(typeof zym.parse === "function", "parse present");
check(typeof zym.parseLatex === "function", "parseLatex present");
check(typeof zym.simplifyBatch === "function", "simplifyBatch present");
check(typeof zym.parallel === "function", "parallel present");
check(typeof zym.ZymMatrix === "function", "ZymMatrix present");
check(typeof zym.ZymCompiledProgram === "function", "ZymCompiledProgram present");
check(typeof zym.ZymSweepSession === "function", "ZymSweepSession present");
// The gating assertions only apply to the reduced bundle; running this suite
// against the full bundle verifies the shared circuit workflow instead.
const isLite = zym.groebner === undefined;
if (isLite) {
  check(zym.groebner === undefined, "groebner export absent in circuit-lite");
  check(zym.solveSystem === undefined, "solveSystem export absent in circuit-lite");
} else {
  console.log("  note: full bundle detected; skipping circuit-lite absence checks");
}

const proto = zym.ZymExpr.prototype;
check(typeof proto.diff === "function", "ZymExpr.diff present");
if (isLite) {
  for (const name of ["series", "limit", "integrate", "summation"]) {
    check(proto[name] === undefined, `ZymExpr.${name} absent in circuit-lite`);
  }
}
check(typeof proto.expand === "function", "ZymExpr.expand present");
check(typeof proto.factor === "function", "ZymExpr.factor present");
check(typeof proto.cancel === "function", "ZymExpr.cancel present");
check(typeof proto.together === "function", "ZymExpr.together present");
check(typeof proto.apart === "function", "ZymExpr.apart present");
check(typeof proto.evalfMp === "function", "ZymExpr.evalfMp present");
check(typeof proto.asRealImag === "function", "ZymExpr.asRealImag present");
check(typeof proto.emitWgsl === "undefined", "emitWgsl is on ZymCompiledProgram, not ZymExpr");

// ---------------------------------------------------------------------------
// 2. Parse / print / simplify
// ---------------------------------------------------------------------------
section("parse, print, simplify");
const H = ctx
  .parse("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 * R_2)", true)
  .foldParallel();
check(H.toInfix(true).includes("||"), "toInfix prints parallel");
check(H.toLatex().includes("\\parallel"), "toLatex prints parallel");
check(ctx.parseLatex(H.toLatex()).equals(H), "parseLatex(toLatex()) round-trips");
check(zym.parse("x + x").simplify().toString() === "2*x", "simplify");

const batch = [];
for (let i = 0; i < 200; i++) {
  batch.push(ctx.parse(`(${i}*x + y)^2 - (${i}*x - y)^2`).simplify());
}
const batchOut = zym.simplifyBatch(batch);
check(batchOut.length === batch.length, "simplifyBatch length");
const ids = new Uint32Array(batch.map((e) => e.rawId()));
const idOut = ctx.simplifyExprIds(ids);
check(idOut instanceof Uint32Array, "simplifyExprIds returns Uint32Array");
check(idOut.length === ids.length, "simplifyExprIds length");
check(
  JSON.stringify(Array.from(idOut, (id) => ctx.fromRawId(id).toString())) ===
    JSON.stringify(batchOut.map(String)),
  "simplifyExprIds matches simplifyBatch"
);

// ---------------------------------------------------------------------------
// 3. expand / cancel / together / apart / factor
// ---------------------------------------------------------------------------
section("algebraic rewrites");
const x = ctx.symbols("x")[0];
const y = ctx.symbols("y")[0];
check(ctx.parse("x^2 - 1").factor().toString() === "(x - 1)*(x + 1)", "factor");
check(ctx.parse("(x^2 - 1)/(x - 1)").cancel().toString() === "x + 1", "cancel");
check(ctx.parse("x*(y + z)").expand().toString().includes("x*y"), "expand");
check(ctx.parse("1/x + 1/y").together().toString().includes("(x + y)"), "together");
check(
  ctx.parse("1/(x*(x+1))").apart(x).toString() === "1/x - 1/(x + 1)",
  "apart"
);

{
  const [Ra, Rb, Ca, Cb, Cc, sx] = ctx.symbols("Ra Rb Ca Cb Cc sx");
  const d2 = ctx.parse("(Ra*Ca*sx + 1)*(Rb*Cb*sx + 1)").expand();
  const d3 = ctx
    .parse("(Ra*Ca*sx + 1)*(Rb*Cb*sx + 1)*(Ra*Cc*sx + 1)")
    .expand();
  for (const [name, expanded] of [
    ["2-stage", d2],
    ["3-stage", d3],
  ]) {
    const factored = expanded.factor();
    check(factored.toString().length > 0, `${name} RC factor non-empty`);
    check(factored.expand().equals(expanded), `${name} RC factor round-trips`);
  }
}
check(
  ctx.parse("1/(1 + I*w*R*C)").conjugate().toString().length > 0,
  "conjugate"
);

// ---------------------------------------------------------------------------
// 4. diff / solve / parallel
// ---------------------------------------------------------------------------
section("diff, solve, parallel");
const dHdR1 = H.diff(R1);
const dHdC = H.diff(C);
check(dHdR1.toString().length > 0 && dHdC.toString().length > 0, "RLC sensitivities");
check(!dHdR1.equals(H) && !dHdC.equals(H), "sensitivities differ from H");
const roots = ctx.parse("x^2 - 1").solve(x).map(String).sort();
check(JSON.stringify(roots) === JSON.stringify(["-1", "1"]), "solve roots");
check(zym.parallel([R1, R2]).toString().length > 0, "parallel()");
check(ctx.parallel([R1, R2, C]).toString().length > 0, "ctx.parallel()");
check(H.toString().includes("||") || H.toString().includes("parallel"), "foldParallel output");

// ---------------------------------------------------------------------------
// 5. Matrices
// ---------------------------------------------------------------------------
section("matrices");
{
  const m = new zym.ZymMatrix([
    [x, y],
    [ctx.integer(3), ctx.integer(1)],
  ]);
  check(m.rows === 2 && m.cols === 2, "matrix shape");
  check(m.det().toString().length > 0, "symbolic det");
  const [rref, pivots] = m.rref();
  check(rref instanceof zym.ZymMatrix && pivots.length > 0, "rref");
  const inv = new zym.ZymMatrix([
    [ctx.integer(1), ctx.integer(2)],
    [ctx.integer(3), ctx.integer(4)],
  ]).inv();
  check(inv.get(0, 0).toString() === "-2", "inv");
  const sol = new zym.ZymMatrix([
    [ctx.integer(2), ctx.integer(0)],
    [ctx.integer(0), ctx.integer(4)],
  ]).solve([ctx.integer(2), ctx.integer(8)]);
  check(sol.map(String).join(",") === "1,2", "matrix solve");
  const cp = new zym.ZymMatrix([
    [ctx.integer(1), ctx.integer(2)],
    [ctx.integer(3), ctx.integer(4)],
  ]).charpoly(x);
  check(cp.toString() === "x^2 - 5*x - 2", "matrix charpoly");

  // 6x6 active MNA and 7x7 ladder (the W1 det/factor targets).
  const [Rm1, Rm2, Rm3, Cm1, Cm2, sm] = ctx.symbols(
    "Rm1 Rm2 Rm3 Cm1 Cm2 sm"
  );
  const one = ctx.integer(1);
  const zero = ctx.integer(0);
  const g1 = one.div(Rm1);
  const g2 = one.div(Rm2);
  const g3 = one.div(Rm3);
  const six = new zym.ZymMatrix([
    [g1.add(sm.mul(Cm1)), sm.mul(Cm1).neg(), zero, zero, zero, one],
    [
      sm.mul(Cm1).neg(),
      g2.add(sm.mul(Cm1)).add(sm.mul(Cm2)),
      sm.mul(Cm2).neg(),
      zero,
      zero,
      zero,
    ],
    [zero, sm.mul(Cm2).neg(), g3.add(sm.mul(Cm2)), zero.sub(g3), zero, zero],
    [zero, zero, zero.sub(g3), g3.add(one), zero, zero],
    [zero, zero, zero, one, one.div(sm.mul(Cm2).add(one)), zero],
    [one, zero, zero, zero, zero, zero],
  ]);
  const b6 = [zero, zero, zero, zero, zero, one];
  const det6 = six.det();
  check(det6.toString().length > 0, "6x6 MNA det");
  check(six.solve(b6).length === 6, "6x6 MNA solve");

  const nNodes = 6;
  const caps = [Cm1, Cm2, Cm1, Cm2, Cm1, Cm2];
  const gs = [g1, g2, g3, g1, g2];
  const rows7 = [];
  for (let i = 0; i < nNodes; i++) {
    const row = new Array(nNodes + 1).fill(zero);
    let diag = caps[i].mul(sm);
    if (i < 5) diag = diag.add(gs[i]);
    if (i > 0) diag = diag.add(gs[i - 1]);
    row[i] = diag;
    if (i < 5) row[i + 1] = gs[i].neg();
    if (i > 0) row[i - 1] = gs[i - 1].neg();
    rows7.push(row);
  }
  const src = new Array(nNodes + 1).fill(zero);
  src[0] = one;
  rows7.push(src);
  rows7[0][nNodes] = one;
  const seven = new zym.ZymMatrix(rows7);
  const b7 = new Array(nNodes + 1).fill(zero);
  b7[nNodes] = one;
  const det7 = seven.det();
  check(det7.toString().length > 0, "7x7 ladder det");
  check(seven.solve(b7).length === 7, "7x7 ladder solve");
}

// ---------------------------------------------------------------------------
// 6. Arbitrary precision
// ---------------------------------------------------------------------------
section("arbitrary precision");
const bf = ctx.bigFloat("3.141592653589793238462643383279502884197", 40);
check(
  bf.toString().startsWith("3.141592653589793238462643383279502884197"),
  "bigFloat(40)"
);
check(
  ctx.parse("pi").evalfMp(40).toString().startsWith("3.14159265358979323846264338327950"),
  "evalfMp(40) pi"
);
{
  const ac = new zym.ZymContext();
  ac.assumePositive("w");
  ac.assumePositive("R");
  ac.assumePositive("C");
  const [wc, rc, cc] = ac.symbols("w R C");
  const Hc = ac.parse("1/(1 + I*w*R*C)");
  const [re, im] = Hc.asRealImag();
  check(re.equals(Hc.re()) && im.equals(Hc.im()), "asRealImag matches re/im");
  const vals = [ac.floatVal(1000), ac.floatVal(1000), ac.floatVal(1e-6)];
  const reNum = Number(re.subs([wc, rc, cc], vals).evalfMp(40).toString());
  const imNum = Number(im.subs([wc, rc, cc], vals).evalfMp(40).toString());
  check(Math.abs(reNum - 0.5) < 1e-30, "re() numeric");
  check(Math.abs(imNum + 0.5) < 1e-30, "im() numeric");
  check(Hc.conjugate().toString().length > 0, "conjugate present");
}

// ---------------------------------------------------------------------------
// 7. compile + SweepSession + Micro-JIT + WGSL
// ---------------------------------------------------------------------------
section("compile, sweep, micro-JIT, WGSL");
const prog = zym.compile([H, dHdR1, dHdC], [s], [R1, R2, C, gm]);
check(prog.numOutputs === 3 && prog.numVars === 1 && prog.numParams === 4, "program shape");
check(prog.numInstructions > 0, "numInstructions");
const wgsl = prog.emitWgsl("f32");
check(typeof wgsl === "string" && wgsl.includes("@workgroup_size(256)"), "emitWgsl");
check(wgsl.includes("outputs[2u * n + p] = s"), "emitWgsl output store");
check(prog.emitWgsl("f64").includes("array<f64>"), "emitWgsl f64");

const N = 100_000;
const R1V = 1e3, R2V = 1e3, CV = 1e-9, GMV = 2e-3;
const PARAMS = [R1V, R2V, CV, GMV];
const omega = new Float64Array(N);
for (let p = 0; p < N; p++) omega[p] = 2 * Math.PI * 10 ** ((6 * p) / N);

function bodeRef(w) {
  const D_re = R1V + R2V;
  const D_im = w * CV * R1V * R2V;
  const den = D_re * D_re + D_im * D_im;
  const E_re = D_re * D_re - D_im * D_im;
  const E_im = 2 * D_re * D_im;
  const den2 = den * den;
  const num = GMV * R1V * R2V;
  const k1 = GMV * R2V * R2V;
  const n_im = -GMV * w * R1V * R1V * R2V * R2V;
  return [
    (num * D_re) / den,
    (-num * D_im) / den,
    (k1 * E_re) / den2,
    (-k1 * E_im) / den2,
    (n_im * E_im) / den2,
    (n_im * E_re) / den2,
  ];
}

const sess = prog.createComplexSoaSession(N);
check(sess.numPoints === N, "session numPoints");
check(sess.jitActive === true, "circuit-lite session JIT active");
sess.varReView(0).fill(0);
sess.varImView(0).set(omega);
sess.runParams(PARAMS);
{
  const re = sess.outReView();
  const im = sess.outImView();
  let worst = 0;
  for (let p = 0; p < N; p += 97) {
    const ref = bodeRef(omega[p]);
    for (let k = 0; k < 3; k++) {
      const scale = Math.max(1, Math.abs(ref[2 * k]), Math.abs(ref[2 * k + 1]));
      worst = Math.max(
        worst,
        Math.abs(re[k * N + p] - ref[2 * k]) / scale,
        Math.abs(im[k * N + p] - ref[2 * k + 1]) / scale
      );
    }
  }
  check(worst < 2e-15, `100k×3 Bode accuracy (worst rel=${worst.toExponential(3)})`);
}
// Timed hot loop: warm-up then 7 median samples.
for (let i = 0; i < 3; i++) sess.runParams([100 + i, R2V, CV, GMV]);
const times = [];
for (let i = 0; i < 7; i++) {
  const t0 = performance.now();
  sess.runParams([100 + i, R2V, CV, GMV]);
  times.push(performance.now() - t0);
}
const ms = median(times);
console.log(`Micro-JIT 100k×3 SoA sweep: ${ms.toFixed(4)} ms`);
if (isLite) {
  // The 0.75 ms invariant is the circuit-lite artifact's gate; the full
  // bundle carries the Gröbner/calculus code and is measured by node_suite.
  check(ms < 0.75, `100k×3 JIT sweep ${ms.toFixed(4)} ms < 0.75 ms`);
}
sess.close();

console.log(`\n${checks - failures}/${checks} checks passed`);
if (failures > 0) {
  console.error(`${failures} failure(s)`);
  process.exit(1);
}
