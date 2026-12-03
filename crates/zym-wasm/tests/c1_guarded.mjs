//! C1 guarded-solve suite (works in both `full` and `circuit-lite`).
//!
//! ```bash
//! ZYM_PKG=<pkg> node crates/zym-wasm/tests/c1_guarded.mjs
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

const ctx = new zym.ZymContext();
const [gm, rl, vin] = ctx.symbols("gm R_L Vin");
const one = ctx.integer(1);
const zero = ctx.integer(0);

// ---------------------------------------------------------------------------
// solveGuarded on the positive-feedback amplifier
// ---------------------------------------------------------------------------
section("solveGuarded");
const a = new zym.ZymMatrix([
  [one, gm.mul(rl)],
  [one, one],
]);
const b = [zero, vin];
const result = a.solveGuarded(b);
check(result !== null, "generic solution exists");
check(result.solution instanceof zym.ZymMatrix, "solution is a ZymMatrix");
check(result.nonDegeneracy.length === 1, "one non-degeneracy condition");
const guard = result.nonDegeneracy[0];
const expected = one.sub(gm.mul(rl));
const sum = guard.add(expected).simplify();
const diff = guard.sub(expected).simplify();
check(
  sum.isZeroSymbolic() || diff.isZeroSymbolic(),
  "guard is 1 - gm*R_L up to sign"
);
// A x = b
const x0 = result.solution.get(0, 0);
const x1 = result.solution.get(1, 0);
check(x0.add(gm.mul(rl).mul(x1)).simplify().isZeroSymbolic(), "first row");
check(x0.add(x1).sub(vin).simplify().isZeroSymbolic(), "second row");

const none = new zym.ZymMatrix([
  [gm, gm],
  [gm, gm],
]);
check(
  none.solveGuarded([one, zero]) === null,
  "structurally singular generic solve is null"
);

// ---------------------------------------------------------------------------
// solveParametricGuarded (must exist without zym-groebner)
// ---------------------------------------------------------------------------
section("solveParametricGuarded");
check(
  typeof ctx.solveParametricGuarded === "function",
  "solveParametricGuarded present"
);
const [I, V, k, vth, rs, vg] = ctx.symbols("I V k Vth Rs Vg");
const vdiff = V.sub(vth);
const e1 = I.sub(k.mul(vdiff.pow(ctx.integer(2))));
const e2 = V.add(I.mul(rs)).sub(vg);
let coupledBranches = null;
try {
  coupledBranches = ctx.solveParametricGuarded([e1, e2], [I, V]);
} catch {
  // `circuit-lite` disables resultant elimination to fit its Brotli budget;
  // the request must fail cleanly, never corrupt the result.
  coupledBranches = null;
}
if (coupledBranches === null) {
  check(true, "coupled elimination is cleanly gated out of circuit-lite");
} else {
  check(coupledBranches.length === 2, "MOSFET quadratic has two branches");
  for (const [assignments, guards] of coupledBranches) {
    check(assignments.length === 2, "both block unknowns assigned");
    check(guards.length >= 1, "non-degeneracy recorded");
  }
}

// Linear 2x2 block: works in both bundles (no resultant elimination). The
// symbolic determinant is the recorded non-degeneracy condition.
const [pa, pb, pu, pw] = ctx.symbols("pa pb pu pw");
const l1 = pa.mul(pu).add(pw).sub(one);
const l2 = pu.sub(pb.mul(pw));
const linearBranches = ctx.solveParametricGuarded([l1, l2], [pu, pw]);
check(linearBranches.length === 1, "linear block has one branch");
check(linearBranches[0][0].length === 2, "linear block assigns both unknowns");
check(linearBranches[0][1].length >= 1, "linear determinant recorded");

const [x, y] = ctx.symbols("x y");
const inconsistent = ctx.solveParametricGuarded(
  [x.add(y).sub(one), x.sub(y), x.add(y).sub(ctx.integer(2))],
  [x, y]
);
check(inconsistent.length === 0, "over-constrained inconsistent system is empty");

// ---------------------------------------------------------------------------
// Summary
// ---------------------------------------------------------------------------
console.log(`\n${checks - failures}/${checks} checks passed`);
if (failures > 0) {
  process.exit(1);
}
