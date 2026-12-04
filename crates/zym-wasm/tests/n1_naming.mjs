//! Batch N1: canonical `camelCase` integer-matrix exports, legacy `snake_case`
//! shims, and the lightweight `addCccs` / `addCcvs` netlist parity additions.
//!
//! ```bash
//! ZYM_PKG=crates/zym-wasm/pkg node crates/zym-wasm/tests/n1_naming.mjs
//! ZYM_PKG=crates/zym-wasm/pkg-lite node crates/zym-wasm/tests/n1_naming.mjs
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

const ctx = new zym.ZymContext();
const im = new zym.ZymIntMatrix([
  [3, 1],
  [1, 2],
]);

// Canonical camelCase exports.
check(im.getText(0, 0) === "3", "getText(0,0)");
check(im.detText() === "5", `detText (${im.detText()})`);
const hnf = im.hnfParts();
check(hnf.length === 2 && hnf[0] instanceof zym.ZymIntMatrix, "hnfParts");
const snf = im.snfParts();
check(snf.length === 3, "snfParts");
const lll = im.lllParts();
check(lll.length === 2, "lllParts");

// Legacy snake_case shims still work.
check(im.get_text(0, 0) === "3", "legacy get_text");
check(im.det_text() === "5", "legacy det_text");
check(im.hnf_parts().length === 2, "legacy hnf_parts");
check(im.snf_parts().length === 3, "legacy snf_parts");
check(im.lll_parts().length === 2, "legacy lll_parts");

// Netlist parity additions: sense an existing voltage-source branch.
const net = new zym.ZymNetlist(ctx);
const a = net.node("a");
const b = net.node("b");
const source = net.addVsrc(a, 0, ctx.integer(1));
const cccs = net.addCccs(b, 0, source, ctx.integer(2));
const ccvs = net.addCcvs(b, 0, source, ctx.integer(3));
check(Number.isInteger(cccs) && cccs > source, "addCccs");
check(Number.isInteger(ccvs) && ccvs > cccs, "addCcvs");

if (failures > 0) {
  console.error(`\n${failures}/${checks} checks failed`);
  process.exit(1);
}
console.log(`n1_naming: ${checks}/${checks} checks passed`);
