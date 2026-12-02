//! Batch E1 `zym-wasm` API suite.
//!
//! Runs against either bundle:
//!
//! ```bash
//! ZYM_PKG=crates/zym-wasm/pkg           node crates/zym-wasm/tests/e1_wasm_api.mjs
//! ZYM_PKG=crates/zym-wasm/pkg-lite      node crates/zym-wasm/tests/e1_wasm_api.mjs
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
const [x, a, b, c, eps] = ctx.symbols("x a b c eps");

// ---------------------------------------------------------------------------
// Rational normal form / cancellation status
// ---------------------------------------------------------------------------
section("rational normal form");
const nested = a.div(eps).div(b.div(eps).add(c));
check(
  nested.ratNormal().equals(a.div(b.add(c.mul(eps)))),
  "(a/eps)/(b/eps + c) -> a/(b + c*eps)"
);
check(
  ctx.parse("1/(-1/(-a-1))").ratNormal().equals(ctx.parse("a+1")),
  "nested reciprocal -> a + 1"
);
const frac = ctx.parse("(x^2 - 1)/(x - 1)");
const cancelled = frac.cancelWithStatus();
check(cancelled.status === "Exact", "cancelWithStatus status Exact");
check(cancelled.expr.equals(ctx.parse("x + 1")), "cancelWithStatus expression");
check(
  ctx.parse("(x+1)^2 - x^2 - 2*x - 1").isZeroSymbolic(),
  "isZeroSymbolic recognises hidden zero"
);
const rational = ctx.parse("3/4").asRational();
check(
  rational !== undefined && rational[0] === "3" && rational[1] === "4",
  "asRational exact strings"
);

// ---------------------------------------------------------------------------
// RootOf
// ---------------------------------------------------------------------------
section("RootOf");
const poly = ctx.parse("x^5 - x - 1");
const root = zym.ZymExpr.rootOf(poly, x, 0);
const parts = root.rootOfParts();
check(parts !== undefined && parts.index === 0, "rootOfParts index");
check(parts.poly.equals(poly) && parts.var.equals(x), "rootOfParts children");
const approx = root.rootApprox(40);
const residual = approx.pow(ctx.integer(5)).sub(approx).sub(ctx.integer(1)).evalfMp(50);
check(!residual.toString().includes("RootOf"), "evalfMp consumes RootOf");
const residualValue = Number(residual.toString());
check(Math.abs(residualValue) < 1e-30, `residual ${residualValue}`);
check(root.toInfix().includes("RootOf("), "RootOf infix round-trip text");
check(ctx.parse(root.toInfix()).equals(root), "RootOf infix round-trip");
const coeffs = ctx.parse("a*x^2 + b*x + 3").polyCoeffs(x);
check(coeffs.length === 3, "polyCoeffs length");
check(coeffs[0].equals(a) && coeffs[2].equals(ctx.integer(3)), "polyCoeffs values");
check(
  ctx.parse("(x + a)*x").xreplace(x, b).equals(ctx.parse("(b + a)*b")),
  "xreplace is simultaneous"
);

// ---------------------------------------------------------------------------
// Roots/factors
// ---------------------------------------------------------------------------
section("roots and factors");
const factored = ctx.parse("(x - 1)^2*(x + 2)");
const roots = factored.rootsWithMultiplicity(x);
check(roots.length === 2, "rootsWithMultiplicity length");
const one = roots.find((r) => r.factor.equals(ctx.integer(1)));
const minusTwo = roots.find((r) => r.factor.equals(ctx.integer(-2)));
check(one && one.multiplicity === 2, "root 1 multiplicity 2");
check(minusTwo && minusTwo.multiplicity === 1, "root -2 multiplicity 1");
const factors = factored.factorList();
check(factors.length === 3, "factorList unit + two factors");

// ---------------------------------------------------------------------------
// Fresh symbols / formatting
// ---------------------------------------------------------------------------
section("fresh symbols and formatting");
const _t = ctx.symbol("t");
const _t0 = ctx.symbol("t0");
const fresh = ctx.freshSymbol("t");
check(!fresh.equals(_t) && !fresh.equals(_t0), "freshSymbol avoids t/t0");
check(!fresh.equals(ctx.freshSymbol("t")), "freshSymbol increments");
check(ctx.parse("a + b - c").toInfixCompact() === "a+b-c", "toInfixCompact");
check(ctx.parse("f(a, b)").toInfixCompact() === "f(a,b)", "toInfixCompact call");

// ---------------------------------------------------------------------------
// Calculus gating
// ---------------------------------------------------------------------------
section("feature gating");
if (typeof root.seriesTerms === "function") {
  check(
    ctx.parse("exp(x)").seriesTerms(x, ctx.integer(0), 0).equals(ctx.integer(1)),
    "seriesTerms constant term"
  );
  check(
    ctx
      .parse("sin(x)")
      .seriesTerms(x, ctx.integer(0), 3)
      .equals(ctx.parse("x - x^3/6")),
    "seriesTerms cubic term"
  );
} else {
  check(
    typeof root.seriesTerms === "undefined",
    "seriesTerms absent in circuit-lite"
  );
}

console.log(`\n${checks - failures}/${checks} checks passed`);
if (failures > 0) {
  process.exit(1);
}
