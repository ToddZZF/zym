//! Batch C3 suite: SAG + asymptotic dominant-term truncation.
//!
//! Works in both `full` and `circuit-lite`:
//!
//! ```bash
//! ZYM_PKG=<pkg> node crates/zym-wasm/tests/c3_sag.mjs
//! ```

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
function section(name) {
  console.log(`\n== ${name} ==`);
}
function logGrid(lo, hi, n) {
  const out = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    out[i] = lo * Math.pow(hi / lo, i / (n - 1));
  }
  return out;
}

const ctx = new zym.ZymContext();
const one = ctx.integer(1);

// ---------------------------------------------------------------------------
// 1. SAG on an RC low-pass with a tiny s^2 parasitic
// ---------------------------------------------------------------------------
section("SAG pruning + report");
const [s, R, C, Cp] = ctx.symbols("s R C Cp");
const den = one
  .add(s.mul(R).mul(C))
  .add(s.mul(s).mul(R).mul(R).mul(C).mul(Cp));
const h = one.div(den);
const omegas = logGrid(2 * Math.PI * 10, 2 * Math.PI * 1e8, 128);
const nominal = new Float64Array([1e3, 1e-9, 1e-18]);
const res = ctx.sagSimplify(h, s, [R, C, Cp], nominal, omegas);
check(res.expr !== undefined, "sagSimplify returns expr");
check(res.report.keptTerms < res.report.originalTerms, "term reduction");
check(res.report.droppedTerms >= 1, "parasitic term dropped");
check(res.report.originalTerms === 4, "four original terms");
check(res.report.maxMagErrDb <= 0.5, "certified magnitude bound");
check(res.report.maxPhaseErrDeg <= 2.0, "certified phase bound");
check(res.report.verifiedCorners === 1, "one certified corner");
check(typeof res.report.simplifiedOps === "number", "ops reported");

// Independent Bode comparison through the compiled Micro-JIT.
const prog = zym.compile([h, res.expr], [s], [R, C, Cp]);
const pts = omegas.length;
const interleaved = new Float64Array(2 * pts);
for (let p = 0; p < pts; p++) {
  interleaved[2 * p] = 0;
  interleaved[2 * p + 1] = omegas[p];
}
const bode = prog.evalComplex(interleaved, pts, [1e3, 1e-9, 1e-18]);
let worstDb = 0;
for (let p = 0; p < pts; p++) {
  const o = Math.hypot(bode[2 * p], bode[2 * p + 1]);
  const q = Math.hypot(bode[2 * pts + 2 * p], bode[2 * pts + 2 * p + 1]);
  worstDb = Math.max(worstDb, Math.abs(20 * Math.log10(Math.max(q, 1e-300) / Math.max(o, 1e-300))));
}
check(worstDb <= 0.5, `independent Bode error ${worstDb}`);

// ---------------------------------------------------------------------------
// 2. Multi-corner certification and fold_parallel
// ---------------------------------------------------------------------------
section("multi-corner + fold_parallel");
const [s2, R1, R2, C2] = ctx.symbols("s2 R1 R2 Cp2");
const div = R1.mul(R2).div(
  R1.add(R2).add(s2.mul(C2).mul(R1).mul(R2))
);
const corners = [
  [1.1e3, 0.9e3, 1.1e-15],
  [0.9e3, 1.1e3, 0.9e-15],
];
const folded = ctx.sagSimplify(
  div,
  s2,
  [R1, R2, C2],
  new Float64Array([1e3, 1e3, 1e-15]),
  logGrid(1e2, 1e6, 64),
  undefined,
  undefined,
  corners,
  true,
  true
);
check(folded.report.verifiedCorners === 3, "three corners verified");
check(folded.report.droppedTerms >= 1, "fold case pruned");
check(folded.report.maxMagErrDb <= 0.5, "fold magnitude bound");
check(folded.expr.toInfix(true).includes("||"), "R1 || R2 recovered");

const unfolded = ctx.sagSimplify(
  div,
  s2,
  [R1, R2, C2],
  new Float64Array([1e3, 1e3, 1e-15]),
  logGrid(1e2, 1e6, 64),
  undefined,
  undefined,
  corners,
  false,
  true
);
check(!unfolded.expr.toInfix(true).includes("||"), "no parallel node when disabled");

// ---------------------------------------------------------------------------
// 3. Asymptotic dominant-term truncation
// ---------------------------------------------------------------------------
section("asymptotic dominant terms");
const [A0, Rf, Rin] = ctx.symbols("A_0 R_f R_in");
// H = (-Rf/Rin) * A0 / (A0 + 1 + Rf/Rin)
const amp = A0.add(one).add(Rf.div(Rin));
const gain = Rf.div(Rin).neg().mul(A0).div(amp);
const leading = ctx.asymptoticDominant(gain, [[A0, -1]]);
const leadProg = zym.compile([leading], [], [Rf, Rin]);
const leadVals = leadProg.evalReal(new Float64Array(0), 1, [1e3, 1e3]);
check(Math.abs(leadVals[0] + 1) < 1e-12, `A0 -> oo gives -Rf/Rin (${leadVals[0]})`);

const first = ctx.asymptoticDominant(gain, [[A0, -1]], 1);
const firstProg = zym.compile([first], [], [A0, Rf, Rin]);
const firstVals = firstProg.evalReal(new Float64Array(0), 1, [1e6, 1e3, 1e3]);
const exact = -1e6 / (1e6 + 1 + 1);
check(Math.abs(firstVals[0] - exact) < 1e-12, "first-order correction kept");
check(leading !== undefined, "asymptoticDominant returns an expression");

// ---------------------------------------------------------------------------
// 4. Reject foreign contexts / bad arguments cleanly
// ---------------------------------------------------------------------------
section("argument validation");
let threw = false;
try {
  ctx.sagSimplify(h, s, [R], nominal, omegas);
} catch (e) {
  threw = true;
}
check(threw, "missing nominal values rejected");
threw = false;
try {
  ctx.sagSimplify(h, s, [R, C, Cp], new Float64Array([1e3, 1e-9]), omegas);
} catch (e) {
  threw = true;
}
check(threw, "nominal length mismatch rejected");

console.log(`\n${checks - failures}/${checks} checks passed`);
if (failures > 0) {
  process.exit(1);
}
