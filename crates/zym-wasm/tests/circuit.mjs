//! C2 circuit-engine suite (works in both `full` and `circuit-lite`).
//!
//! ```bash
//! ZYM_PKG=<pkg> node crates/zym-wasm/tests/circuit.mjs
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
function close(a, b, tol = 1e-13) {
  const scale = Math.max(1, Math.hypot(a[0], a[1]));
  return Math.hypot(a[0] - b[0], a[1] - b[1]) <= tol * scale;
}
function section(name) {
  console.log(`\n== ${name} ==`);
}

const ctx = new zym.ZymContext();

section("netlist + guarded symbolic");
const net = new zym.ZymNetlist(ctx);
const vin = net.node("vin");
const out = net.node("out");
net.addVsrc(vin, 0, 1);
net.addResistor(vin, out, 1000);
net.addCapacitor(out, 0, 1e-9);
check(net.numNodes === 3, "three nodes");
check(net.numUnknowns === 3, "three MNA unknowns");
const s = ctx.symbol("s");
const guarded = net.solveSymbolicGuarded(out, 0, s);
check(guarded !== null, "guarded transfer exists");
check(guarded.nonDegeneracy.length >= 1, "guards recorded");
check(typeof guarded.expr.toString() === "string", "expression prints");

section("compiled AC plan");
const plan = net.compileAcPlan(out, 0);
check(plan.unknowns === 3, "plan unknowns");
const omegas = new Float64Array([0, 10, 1000, 1e6]);
const swept = plan.sweep(omegas);
check(swept.length === 2, "sweep returns [re, im]");
for (let i = 0; i < omegas.length; i++) {
  const w = omegas[i];
  const den = [1, w * 1e-6];
  const d = den[0] * den[0] + den[1] * den[1];
  const expected = [den[0] / d, -den[1] / d];
  check(close([swept[0][i], swept[1][i]], expected), `sweep omega=${w}`);
}
const re = new Float64Array(omegas.length);
const im = new Float64Array(omegas.length);
plan.sweepInto(omegas, re, im);
for (let i = 0; i < omegas.length; i++) {
  check(re[i] === swept[0][i] && im[i] === swept[1][i], `sweepInto ${i}`);
}

section("corner sweep");
const values = new Float64Array([1, 1000, 1e-9]);
const corners = new Float64Array([...values, ...[...values].map((v) => v * 1.01)]);
const cornerSweep = plan.sweepCorners(corners, 2, omegas);
check(cornerSweep[0].length === 2 * omegas.length, "corner length");
check(close([cornerSweep[0][0], cornerSweep[1][0]], [1, 0]), "nominal DC gain");

section("ZymCompiledProgram.sweepParamGrid");
const p = ctx.symbol("p");
const h = ctx.integer(1).div(ctx.integer(1).add(s.mul(p)));
const program = zym.compile([h], [s], [p]);
const nFreq = 8;
const nCorners = 16;
const sRe = new Float64Array(nFreq);
const sIm = new Float64Array(nFreq);
for (let i = 0; i < nFreq; i++) sIm[i] = 1 + i * 10;
const grid = new Float64Array(nCorners);
for (let c = 0; c < nCorners; c++) grid[c] = 0.001 * (c + 1);
const gridOut = program.sweepParamGrid(sRe, sIm, grid, nCorners);
check(gridOut.length === 2, "grid returns [re, im]");
for (let c = 0; c < nCorners; c++) {
  for (let f = 0; f < nFreq; f++) {
    const w = sIm[f];
    const den = [1, w * grid[c]];
    const d = den[0] * den[0] + den[1] * den[1];
    const expected = [den[0] / d, -den[1] / d];
    const k = c * nFreq + f;
    check(
      close([gridOut[0][k], gridOut[1][k]], expected),
      `grid corner ${c} freq ${f}`
    );
  }
}

console.log(`\n${checks - failures}/${checks} checks passed`);
if (failures > 0) {
  process.exit(1);
}
