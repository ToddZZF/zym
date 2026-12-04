//! Batch C6: compiled nonlinear transient simulation.
//!
//! Works in both `full` and `circuit-lite` bundles:
//! `ZYM_PKG=<pkg> node crates/zym-wasm/tests/c6_transient.mjs`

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
function maxAbs(a, b) {
  let worst = 0;
  for (let i = 0; i < a.length; i++) worst = Math.max(worst, Math.abs(a[i] - b[i]));
  return worst;
}

const VT = 0.025852;
const ctx = new zym.ZymContext();

// ----------------------------------------------------------------------
// RC step response
// ----------------------------------------------------------------------
section("RC step: pulse source, fixed-step BDF-2");
{
  const net = new zym.ZymNonlinearNetlist(ctx);
  const src = net.node("src");
  const out = net.node("out");
  net.addVsrcPulse(src, 0, 0.0, 1.0, 0.0, 1e-12, 1e-12, 1e9, 0.0);
  net.addResistor(src, out, 1000.0);
  net.addCapacitor(out, 0, 1e-9);
  const plan = net.compileTransientPlan("bdf2", "zero");
  check(plan.unknowns === 3, `RC unknowns ${plan.unknowns}`);
  check(plan.numCapacitors === 1, `RC capacitors ${plan.numCapacitors}`);
  check(plan.numWaveforms === 1, `RC waveforms ${plan.numWaveforms}`);
  const nSteps = 4000;
  const tStop = 5e-6;
  const buf = new Float64Array(nSteps + 1);
  const stats = plan.solveFixedStep(
    new Float64Array(0),
    tStop,
    nSteps,
    new Uint32Array([out - 1]),
    buf,
    "auto",
  );
  check(stats[1] === 0, `RC failed ${stats[1]}`);
  check(stats[3] === 0, `RC NaNs ${stats[3]}`);
  let worst = 0;
  for (let k = 0; k <= nSteps; k++) {
    const t = (tStop * k) / nSteps;
    const exact = 1 - Math.exp(-t / 1e-6);
    worst = Math.max(worst, Math.abs(buf[k] - exact));
  }
  check(worst < 2e-6, `RC error ${worst}`);

  const single = plan.solveAdaptive(new Float64Array(0), tStop, new Uint32Array([out - 1]));
  check(single[2] > 5, `adaptive accepted ${single[2]}`);
  check(single[2] < nSteps / 4, `adaptive steps ${single[2]}`);
  const times = single[0];
  const probe = single[1][0];
  let adaptiveWorst = 0;
  for (let k = 0; k < times.length; k++) {
    adaptiveWorst = Math.max(adaptiveWorst, Math.abs(probe[k] - (1 - Math.exp(-times[k] / 1e-6))));
  }
  check(adaptiveWorst < 3e-3, `adaptive error ${adaptiveWorst}`);
}

// ----------------------------------------------------------------------
// Diode half-wave rectifier + RC filter
// ----------------------------------------------------------------------
section("diode rectifier: sine source, DcOp start");
{
  const net = new zym.ZymNonlinearNetlist(ctx);
  const src = net.node("src");
  const out = net.node("out");
  net.addVsrcSine(src, 0, 0.0, 5.0, 1e3, 0.0, 0.0, 0.0);
  net.addDiode(src, out, 1e-12, VT);
  net.addResistor(out, 0, 10000.0);
  net.addCapacitor(out, 0, 10e-6);
  const plan = net.compileTransientPlan("bdf2", "dc");
  const nSteps = 4000;
  const tStop = 4e-3;
  const buf = new Float64Array(nSteps + 1);
  const stats = plan.solveFixedStep(
    new Float64Array(0),
    tStop,
    nSteps,
    new Uint32Array([out - 1]),
    buf,
    "auto",
  );
  check(stats[1] === 0, `rectifier failed ${stats[1]}`);
  let vmax = -Infinity;
  let vmin = Infinity;
  for (let k = (3 * nSteps) / 4; k <= nSteps; k++) {
    vmax = Math.max(vmax, buf[k]);
    vmin = Math.min(vmin, buf[k]);
  }
  check(vmax > 4.2 && vmax < 4.7, `rectifier peak ${vmax}`);
  check(vmax - vmin > 0.005 && vmax - vmin < 0.15, `rectifier ripple ${vmax - vmin}`);
}

// ----------------------------------------------------------------------
// Five-stage ring oscillator (explicit kick)
// ----------------------------------------------------------------------
section("5-stage CMOS ring oscillator");
{
  const net = new zym.ZymNonlinearNetlist(ctx);
  const vdd = net.node("vdd");
  net.addParam("vdd");
  net.addParam("beta");
  net.addVsrc(vdd, 0, "vdd");
  const outs = [];
  for (let i = 0; i < 5; i++) outs.push(net.addNode());
  for (let stage = 0; stage < 5; stage++) {
    const gate = stage === 0 ? outs[4] : outs[stage - 1];
    net.addMosfetSmooth(outs[stage], gate, 0, "beta", 0.45, 0.02, 0.05);
    net.addPmosSmooth(outs[stage], gate, vdd, "beta", 0.45, 0.02, 0.05);
    net.addCapacitor(outs[stage], 0, 1e-13);
  }
  check(net.numUnknowns === 7, `ring unknowns ${net.numUnknowns}`);
  const ic = new Float64Array(net.numUnknowns);
  ic[outs[0] - 1] = 0.4;
  const plan = net.compileTransientPlan("bdf2", "explicit", ic);
  check(plan.numParams === 2, `ring params ${plan.numParams}`);
  const nSteps = 4000;
  const tStop = 40e-9;
  const buf = new Float64Array(nSteps + 1);
  const stats = plan.solveFixedStep(
    new Float64Array([1.8, 1e-3]),
    tStop,
    nSteps,
    new Uint32Array([outs[0] - 1]),
    buf,
    "auto",
  );
  check(stats[1] === 0, `ring failed ${stats[1]}`);
  check(stats[3] === 0, `ring NaNs ${stats[3]}`);
  const crossings = [];
  for (let k = Math.floor(nSteps / 2) + 1; k <= nSteps; k++) {
    if (buf[k - 1] < 0.9 && buf[k] >= 0.9) crossings.push((k * tStop) / nSteps);
  }
  check(crossings.length >= 2, `ring crossings ${crossings.length}`);
  if (crossings.length >= 2) {
    const period = (crossings[crossings.length - 1] - crossings[0]) / (crossings.length - 1);
    const frequency = 1 / period;
    check(frequency > 1e7 && frequency < 5e9, `ring frequency ${frequency}`);
  }
}

console.log(`\n${checks - failures}/${checks} checks passed`);
if (failures > 0) {
  process.exit(1);
}
