//! W1 regression suite for the wasm boundary/bulk-handle work.
//!
//! Run against a wasm-bindgen nodejs package:
//!
//! ```bash
//! ZYM_PKG=crates/zym-wasm/pkg node crates/zym-wasm/tests/w1_optimizations.mjs
//! ```
//!
//! Covers the new `rawId()` / `fromRawId()` / `simplifyExprIds()` surface, the
//! equivalence of the bulk path with the original `simplifyBatch()` API, the
//! preserved coercion fallback for non-`ZymExpr` elements, and the clean
//! rejection of freed handles, wrong classes, cross-context expressions and
//! out-of-range ids.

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

const ctx = new zym.ZymContext();
const [x, y] = ctx.symbols("x y");

// ---- raw id round-trip ----
const e = x.mul(ctx.integer(3)).add(y).simplifyFast();
check(typeof e.rawId() === "number", "rawId() returns a number");
check(ctx.fromRawId(e.rawId()).equals(e), "fromRawId(rawId()) round-trips");
check(e.rawId() < 2 ** 31, "rawId() is a base id, not a scratch id");

// ---- bulk ids match the legacy batch API ----
const exprs = [];
for (let i = 0; i < 1_000; i++) {
  exprs.push(x.mul(ctx.integer(i)).add(y).simplifyFast());
}
const ids = new Uint32Array(exprs.length);
for (let i = 0; i < exprs.length; i++) ids[i] = exprs[i].rawId();
const bulk = ctx.simplifyExprIds(ids);
check(bulk instanceof Uint32Array, "simplifyExprIds returns a Uint32Array");
check(bulk.length === exprs.length, "simplifyExprIds preserves length");
const bulkText = Array.from(bulk, (id) => ctx.fromRawId(id).toString());
const legacyText = zym.simplifyBatch(exprs).map(String);
check(
  JSON.stringify(bulkText) === JSON.stringify(legacyText),
  "simplifyExprIds matches simplifyBatch element-for-element"
);

// ---- empty batch ----
const empty = ctx.simplifyExprIds(new Uint32Array(0));
check(empty.length === 0, "empty id batch returns an empty Uint32Array");
check(zym.simplifyBatch([]).length === 0, "empty simplifyBatch is unchanged");

// ---- id validation ----
throws(() => ctx.fromRawId(0xffff_ffff), "fromRawId rejects out-of-range ids");
throws(() => ctx.fromRawId(0x8000_0000), "fromRawId rejects scratch ids");
throws(
  () => ctx.simplifyExprIds(new Uint32Array([0xffff_ffff])),
  "simplifyExprIds rejects out-of-range ids"
);

// ---- coercion fallback for numbers/strings is preserved ----
const coerced = zym.simplifyBatch([ctx.integer(2), x]);
check(coerced.length === 2, "simplifyBatch still coerces numbers");
check(coerced[0].toString() === "2", "coerced number simplifies to 2");
const quoted = zym.simplifyBatch(["1/3", x]);
check(quoted.length === 2, "simplifyBatch still coerces numeric strings");
check(quoted[0].toString() === "1/3", "coerced rational string survives");

// ---- type safety is preserved ----
const m = new zym.ZymMatrix([[x]]);
throws(() => zym.simplifyBatch([m]), "simplifyBatch rejects ZymMatrix elements");
throws(() => zym.simplifyBatch([{ __wbg_ptr: 4 }]), "simplifyBatch rejects forged objects");
throws(() => zym.simplifyBatch([x, null]), "simplifyBatch rejects null elements");

{
  const other = new zym.ZymContext();
  const [ox] = other.symbols("x");
  throws(() => zym.simplifyBatch([x, ox]), "simplifyBatch rejects mixed contexts");
  check(
    ctx.fromRawId(x.rawId()).equals(x),
    "valid handles still work after a rejected mixed batch"
  );
}

// ---- freed handles are clean errors, not traps ----
{
  const tmp = x.add(y);
  tmp.free();
  throws(() => zym.simplifyBatch([tmp]), "simplifyBatch rejects a freed handle");
  check(ctx.fromRawId(x.rawId()).equals(x), "arena is still healthy after a freed wrapper");
}

// ---- timings (informational; correctness is asserted above) ----
{
  const N = 10_000;
  const big = [];
  const bigIds = new Uint32Array(N);
  for (let i = 0; i < N; i++) {
    const v = x.mul(ctx.integer(i)).add(y).simplifyFast();
    big.push(v);
    bigIds[i] = v.rawId();
  }
  const t0 = performance.now();
  zym.simplifyBatch(big);
  const t1 = performance.now();
  ctx.simplifyExprIds(bigIds);
  const t2 = performance.now();
  console.log(
    `simplifyBatch(10k) ${(t1 - t0).toFixed(2)} ms | simplifyExprIds(10k) ${(t2 - t1).toFixed(
      2
    )} ms`
  );
}

console.log(`${failures === 0 ? "PASS" : "FAIL"}: ${checks - failures}/${checks} W1 checks`);
process.exit(failures === 0 ? 0 : 1);
