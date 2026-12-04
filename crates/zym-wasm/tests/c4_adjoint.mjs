//! Batch C4: exact adjoint sensitivities through the Wasm bindings.
//!
//! Works in both `full` and `circuit-lite` bundles:
//! `ZYM_PKG=<pkg> node crates/zym-wasm/tests/c4_adjoint.mjs`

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

const ctx = new zym.ZymContext();
const net = new zym.ZymNetlist(ctx);
const vin = net.node("vin");
const out = net.node("out");
net.addVsrc(vin, 0, 1);
net.addResistor(vin, out, 1000);
net.addCapacitor(out, 0, 1e-9);
const plan = net.compileAcPlan(out, 0);
const omegas = new Float64Array([0, 1, 10, 1e3, 1e6, 1e8]);
const all = new Float64Array(0);

section("sweepSensitivities (all elements)");
const result = plan.sweepSensitivities(omegas, all);
check(result.length === 4, "four SoA arrays");
const [re, im, sre, sim] = result;
check(re.length === omegas.length, "primal length");
check(sre.length === plan.valueCount * omegas.length, "all-element sensitivity length");
for (let i = 0; i < omegas.length; i++) {
  const w = omegas[i];
  const den = [1, w * 1e-6];
  const d = den[0] * den[0] + den[1] * den[1];
  const expected = [den[0] / d, -den[1] / d];
  check(
    Math.hypot(re[i] - expected[0], im[i] - expected[1]) < 1e-12,
    `primal omega=${w}`,
  );
  // Element 0 is the Vsrc amplitude: dVout/dVsrc = H.
  check(
    Math.hypot(sre[i] - expected[0], sim[i] - expected[1]) < 1e-12,
    `Vsrc adjoint omega=${w}`,
  );
}

section("sweepSensitivities (selected elements)");
const selected = new Float64Array([1, 2]);
const sel = plan.sweepSensitivities(omegas, selected);
check(sel[2].length === 2 * omegas.length, "selected sensitivity length");
for (let i = 0; i < omegas.length; i++) {
  check(
    sel[2][i] === sre[omegas.length + i] && sel[3][i] === sim[omegas.length + i],
    `selected element 1 matches full sweep ${i}`,
  );
  check(
    sel[2][omegas.length + i] === sre[2 * omegas.length + i] &&
      sel[3][omegas.length + i] === sim[2 * omegas.length + i],
    `selected element 2 matches full sweep ${i}`,
  );
}

// Empty list preserves the ordinary sweep contract.
const plain = plan.sweep(omegas);
check(plain.length === 2, "ordinary sweep still works");
for (let i = 0; i < omegas.length; i++) {
  check(plain[0][i] === re[i] && plain[1][i] === im[i], `sweep parity ${i}`);
}

if (failures > 0) {
  console.error(`\n${failures}/${checks} checks failed`);
  process.exit(1);
}
console.log(`\n${checks} checks passed`);
