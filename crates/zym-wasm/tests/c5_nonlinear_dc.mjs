//! Batch C5: compiled nonlinear DC / PVT Newton + DC -> AC linearization.
//!
//! Works in both `full` and `circuit-lite` bundles:
//! `ZYM_PKG=<pkg> node crates/zym-wasm/tests/c5_nonlinear_dc.mjs`

import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const PKG = process.argv[2]
  ? resolve(process.argv[2])
  : process.env.ZYM_PKG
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

const VT = 0.025852;
const IS = 1e-12;

const ctx = new zym.ZymContext();
const net = new zym.ZymNonlinearNetlist(ctx);
const vin = net.node("vin");
const out = net.node("out");
net.addParam("vin0");
net.addParam("r");
net.addParam("c");
net.addParam("is");
net.addParam("nvt");
const source = net.addVsrc(vin, 0, "vin0");
net.addResistor(vin, out, "r");
net.addDiode(out, 0, "is", "nvt");
net.addCapacitor(out, 0, "c");
const plan = net.compileDcPlan();

section("compile");
check(plan.unknowns === 3, `unknowns ${plan.unknowns}`);
check(plan.numParams === 5, `params ${plan.numParams}`);
check(plan.numDevices === 1, `devices ${plan.numDevices}`);

section("solveSingle / solveBatchInto");
const single = plan.solveSingle(new Float64Array([5, 1000, 1e-9, IS, VT]), "auto");
check(single.length === plan.unknowns, "single length");
const voutSingle = single[out - 1];
const kcl =
  (5 - voutSingle) / 1000 -
  IS * (Math.exp(voutSingle / VT) - 1);
check(Math.abs(kcl) < 1e-11, `single KCL ${kcl}`);

const nCases = 5;
const corners = new Float64Array(nCases * 5);
for (let i = 0; i < nCases; i++) {
  corners[i * 5 + 0] = -2 + 3 * i;
  corners[i * 5 + 1] = 500 + 250 * i;
  corners[i * 5 + 2] = 1e-9;
  corners[i * 5 + 3] = IS;
  corners[i * 5 + 4] = VT;
}
const outBuf = new Float64Array(nCases * plan.unknowns);
const fallbacks = plan.solveBatchInto(corners, nCases, outBuf, "auto");
check(fallbacks >= 0, "fallback count");
for (let i = 0; i < nCases; i++) {
  const vdd = corners[i * 5];
  const r = corners[i * 5 + 1];
  const vo = outBuf[i * plan.unknowns + (out - 1)];
  const residual = (vdd - vo) / r - IS * (Math.exp(vo / VT) - 1);
  check(Math.abs(residual) < 1e-10, `corner ${i} KCL ${residual}`);
}

const batch = plan.solveBatch(corners, nCases, "auto");
check(batch.length === 5, "solveBatch result tuple");
check(batch[3] === 0, "no failed corners");
check(batch[0].length === nCases * plan.unknowns, "batch solutions length");

section("solveDcSweepInto");
const sweep = new Float64Array(64);
for (let i = 0; i < sweep.length; i++) sweep[i] = -2 + (7 * i) / 63;
const base = new Float64Array([0, 1000, 1e-9, IS, VT]);
const sweepOut = new Float64Array(sweep.length * plan.unknowns);
plan.solveDcSweepInto(0, sweep, base, sweepOut, "auto");
for (let i = 0; i < sweep.length; i += 7) {
  const vo = sweepOut[i * plan.unknowns + (out - 1)];
  const residual = (sweep[i] - vo) / 1000 - IS * (Math.exp(vo / VT) - 1);
  check(Math.abs(residual) < 1e-10, `sweep ${i} KCL ${residual}`);
}

section("linearizeAcPlan");
const dc = plan.solveSingle(new Float64Array([3, 1000, 1e-9, IS, VT]), "auto");
const ac = plan.linearizeAcPlan(
  dc,
  new Float64Array([3, 1000, 1e-9, IS, VT]),
  out,
  0,
  source,
  0,
);
const omegas = new Float64Array([1e-3, 1e2, 1e5]);
const [re, im] = ac.sweep(omegas);
const vd = dc[out - 1];
const gd = IS / VT * Math.exp(vd / VT);
for (let i = 0; i < omegas.length; i++) {
  const wr = 1 + 1000 * gd;
  const wi = omegas[i] * 1000 * 1e-9;
  const den = wr * wr + wi * wi;
  const expectedRe = wr / den;
  const expectedIm = -wi / den;
  check(
    Math.hypot(re[i] - expectedRe, im[i] - expectedIm) < 1e-12,
    `ac gain omega=${omegas[i]}`,
  );
}

section("simd modes");
for (const mode of ["off", "avx2", "avx512", "auto"]) {
  const sol = plan.solveSingle(new Float64Array([5, 1000, 1e-9, IS, VT]), mode);
  check(Math.abs(sol[out - 1] - voutSingle) < 1e-11, `mode ${mode}`);
}

console.log(`\n${checks - failures}/${checks} checks passed`);
if (failures > 0) process.exit(1);
