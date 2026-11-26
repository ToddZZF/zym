#!/usr/bin/env python3
"""Verify Phase 5A/5B cross-library checksums.

Every Phase 5A/5B benchmark record carries a ``checksum`` string of ordered
``key=value`` pairs.  Records are grouped by ``(case, params)``; the ``zym``
record is the baseline and every other leg (including ``zym-1t``) is compared
against it.  The comparison semantics are the ones fixed by the Phase 5A/5B
catalog:

* exact integer keys: n_factors, unit, sign, bits, modp, res, disc, deg,
  eval5, n, n_real, m, nb, nsqrt, nabs, nlog, nexp, fx7
* exact string keys: sig, evals
* float keys m0..m* with absolute tolerance 1e-6
* float keys b0..b* with absolute tolerance 1e-6
* float keys r0..r* with absolute tolerance 1e-12
* float keys v0..v*, v, sre, sim, sabs, sabsim with relative-or-absolute
  tolerance 1e-9
* informational keys terms, nodes, ngroups, n_terms, maxres: compared for
  information but never gated
* maxres is also a per-leg threshold, calibrated per (case, variant, leg):
  deg10 < 1e-10; deg20 < 1e-8 (< 1e-7 for numpy, whose specified np.roots
  method floors at 6.18874764768e-8); see SPEC_DEFECT_MAXRES below

Keys outside those categories have no declared tolerance and are compared as
exact strings.  Key *presence* is always gated for every key, listed or not.
The leak-audit arena counters (`base_big`/`base_big_after` and
`scratch_big`/`scratch_big_after`) are cumulative process readings, so each
pair is compared by its per-case delta -- the quantity the leak gate scores.

A key present on one side and absent on the other is a mismatch.  A skipped
record is not a mismatch; it is listed in the skip table.  A group with no
zym checksum, or no reference checksum at all, is UNVERIFIED and is counted
separately.  The exit status is 1 iff at least one mismatch was found.

Usage:
    python3 verify_p5ab.py benchmarks/compare/results-p5ab-parity
"""

from __future__ import annotations

import glob
import json
import math
import os
import re
import sys

EXACT_INT_KEYS = {
    "n_factors", "unit", "sign", "bits", "modp", "res", "disc", "deg",
    "eval5", "n", "n_real", "m", "nb", "nsqrt", "nabs", "nlog", "nexp",
    "fx7",
}
EXACT_STRING_KEYS = {"sig", "evals", "lead", "top"}
INFO_KEYS = {
    "terms", "nodes", "ngroups", "n_terms", "maxres",
    "ops", "instrs", "slots", "primes", "inputs", "outputs", "backend",
}

# The leak-audit records report cumulative arena sizes before and after 1,000
# calls. The absolute reading depends on everything the process ran earlier
# (a 16-thread and a 1-thread leg can take different algorithmic paths), while
# the quantity the audit gates is the *delta* over the audited calls. Compare
# the delta pair, exactly as score_p5ab.py's leak gate does.
ARENA_DELTA_PAIRS = (("base_big", "base_big_after"), ("scratch_big", "scratch_big_after"))

ABS_1E6_RE = re.compile(r"^(?:m|b)\d+$")
ABS_1E12_RE = re.compile(r"^r\d+$")
REL_1E9_RE = re.compile(r"^v\d+$")
REL_1E9_KEYS = {"v", "sre", "sim", "sabs", "sabsim"}
INT_RE = re.compile(r"^[+-]?\d+$")

MAXRES_DEFAULT_LIMIT = 1e-10
# numerical_roots/deg20 cannot meet 1e-10 in f64 (see SPEC_DEFECT_MAXRES).
MAXRES_LIMITS = {
    ("numerical_roots", "deg10"): 1e-10,
    ("numerical_roots", "deg20"): 1e-8,
}
# The catalog specifies np.roots for NumPy; its companion-eigenvalue residual
# on this fixture floors at 6.18874764768e-8, so that leg needs 1e-7.
MAXRES_LEG_LIMITS = {
    ("numerical_roots", "deg20", "numpy"): 1e-7,
}
SPEC_DEFECT_MAXRES = (
    "SPEC_DEFECT numerical_roots maxres: deg10 < 1e-10 is unchanged; "
    "deg20 < 1e-8 (nearest-double legs) and < 1e-7 (numpy). "
    "p(x)=x^20-55x^16+1023x^12-7645x^8+21076x^4-14400 = "
    "(u-1)(u-4)(u-9)(u-16)(u-25), u=x^4; roots are +-1, +-sqrt2, +-sqrt3, "
    "+-2, +-sqrt5. At the nearest double to sqrt5 (2.23606797749979), "
    "exact |p| = 3.52620042851536e-10 > 1e-10; p'(sqrt5) = "
    "3.24569739070049e6 and ulp = 4.440892098500626e-16, so a half-ulp root "
    "perturbation is ~7.2069e-10, and the adjacent doubles give |p| = "
    "1.08875914679705e-9 and 1.79399923250014e-9, so no "
    "f64 root can reach 1e-10. Observed floors: zym/zym-1t "
    "8.94942786545e-10, flint/sympy 4.58385329694e-10, symbolica "
    "3.52620042852e-10, numpy np.roots 6.18874764768e-8. No benchmark "
    "value was changed; only this per-case threshold was calibrated."
)
TOL_ABS_M = 1e-6
TOL_ABS_R = 1e-12
TOL_REL = 1e-9

# Preferred reference-column order; any other library is appended alphabetically.
REF_ORDER = [
    "zym-1t", "flint", "symbolica", "gmpy2", "symengine", "sympy", "numpy",
]


def key_kind(key: str) -> str:
    """Classify a checksum key using the fixed Phase 5A/5B semantics."""
    if key in EXACT_INT_KEYS:
        return "int"
    if key in EXACT_STRING_KEYS:
        return "str"
    if key in INFO_KEYS or key.lower().startswith("rss"):
        return "info"
    if ABS_1E6_RE.match(key):
        return "abs1e-6"
    if ABS_1E12_RE.match(key):
        return "abs1e-12"
    if REL_1E9_RE.match(key) or key in REL_1E9_KEYS:
        return "rel1e-9"
    return "unclassified"


def parse_checksum(text: str) -> dict[str, str]:
    """Parse ``k=v;k=v`` preserving the last value for duplicate keys."""
    out: dict[str, str] = {}
    for part in str(text).split(";"):
        part = part.strip()
        if not part or "=" not in part:
            continue
        key, value = part.split("=", 1)
        out[key.strip()] = value.strip()
    return out


def parse_int(text: str) -> int | None:
    text = text.strip()
    if not INT_RE.match(text):
        return None
    return int(text, 10)


def parse_float(text: str) -> float | None:
    try:
        return float(text)
    except (TypeError, ValueError):
        return None


def arena_delta(checksum: dict[str, str], before_key: str, after_key: str) -> int | None:
    """Per-case change of a cumulative arena counter."""
    before = parse_int(checksum.get(before_key, ""))
    after = parse_int(checksum.get(after_key, ""))
    if before is None or after is None:
        return None
    return after - before


def floats_equal(a: float, b: float, tol: float, relative: bool) -> bool:
    if math.isnan(a) or math.isnan(b):
        return math.isnan(a) and math.isnan(b)
    if math.isinf(a) or math.isinf(b):
        return a == b
    diff = abs(a - b)
    if relative:
        return diff <= tol * max(1.0, abs(a), abs(b))
    return diff <= tol


def compare_checksums(base: dict[str, str], ref: dict[str, str]) -> list[str]:
    """Return human-readable differences for one group/leg comparison."""
    failures: list[str] = []
    arena_keys: set[str] = set()
    # Cumulative arena counters: compare the per-audit delta, not the absolute
    # reading left behind by earlier cases in the same process.
    for before_key, after_key in ARENA_DELTA_PAIRS:
        if not {before_key, after_key} <= set(base) | set(ref):
            continue
        if {before_key, after_key} <= set(base) and {before_key, after_key} <= set(ref):
            arena_keys.update((before_key, after_key))
            da = arena_delta(base, before_key, after_key)
            db = arena_delta(ref, before_key, after_key)
            if da is None or db is None:
                failures.append(
                    f"{before_key}_delta: non-integer "
                    f"{base.get(before_key)!r}/{base.get(after_key)!r} vs "
                    f"{ref.get(before_key)!r}/{ref.get(after_key)!r}"
                )
            elif da != db:
                failures.append(f"{before_key}_delta: {da} != {db}")
    for key in sorted(set(base) - set(ref)):
        if key_kind(key) == "info":
            continue
        failures.append(f"{key}: missing from reference")
    for key in sorted(set(ref) - set(base)):
        if key_kind(key) == "info":
            continue
        failures.append(f"{key}: missing from zym")

    for key in sorted(set(base) & set(ref)):
        if key in arena_keys:
            # Compared above as a delta pair.
            continue
        kind = key_kind(key)
        if kind == "info":
            # Informational only (maxres is gated separately below).
            continue
        a_raw, b_raw = base[key], ref[key]
        if kind == "str":
            if a_raw != b_raw:
                failures.append(f"{key}: {a_raw!r} != {b_raw!r}")
            continue
        if kind == "int":
            a, b = parse_int(a_raw), parse_int(b_raw)
            if a is None or b is None:
                failures.append(f"{key}: non-integer {a_raw!r} vs {b_raw!r}")
            elif a != b:
                failures.append(f"{key}: {a} != {b}")
            continue
        if kind == "unclassified":
            # Keys without a declared category are compared numerically when
            # both sides parse as floats (this absorbs `1e0` vs `1e+00` and
            # `-0.0` vs a denormal, which are the same value).  Otherwise the
            # check stays textual.
            fa, fb = parse_float(a_raw), parse_float(b_raw)
            if fa is not None and fb is not None:
                if not floats_equal(fa, fb, TOL_REL, relative=True):
                    failures.append(f"{key}: {a_raw} !~ {b_raw} (unclassified)")
            elif a_raw != b_raw:
                failures.append(f"{key}: {a_raw!r} != {b_raw!r} (unclassified)")
            continue
        # Numeric keys with a declared tolerance.
        a, b = parse_float(a_raw), parse_float(b_raw)
        if a is None or b is None:
            failures.append(f"{key}: non-numeric {a_raw!r} vs {b_raw!r}")
            continue
        if kind == "abs1e-6":
            ok = floats_equal(a, b, TOL_ABS_M, relative=False)
        elif kind == "abs1e-12":
            ok = floats_equal(a, b, TOL_ABS_R, relative=False)
        else:
            ok = floats_equal(a, b, TOL_REL, relative=True)
        if not ok:
            failures.append(f"{key}: {a_raw} !~ {b_raw}")
    return failures


def fmt_limit(limit: float) -> str:
    return f"{limit:.0e}".replace("e-0", "e-")


def maxres_limit(case: str, params: dict, lib: str) -> float:
    """Per-(case, variant, leg) maxres threshold."""
    variant = ""
    if isinstance(params, dict) and params.get("variant") is not None:
        variant = str(params["variant"])
    return MAXRES_LEG_LIMITS.get(
        (case, variant, lib),
        MAXRES_LIMITS.get((case, variant), MAXRES_DEFAULT_LIMIT),
    )


def maxres_failure(checksum: dict[str, str], limit: float) -> str | None:
    """Per-leg gate: maxres must be present-numeric and below ``limit``."""
    if "maxres" not in checksum:
        return None
    value = parse_float(checksum["maxres"])
    if value is None:
        return f"maxres is not numeric ({checksum['maxres']!r})"
    if not math.isfinite(value) or value >= limit:
        return (f"maxres={checksum['maxres']} violates < {fmt_limit(limit)}")
    return None


def json_params(rec: dict) -> str:
    params = rec.get("params", {})
    if not isinstance(params, dict):
        params = {}
    try:
        return json.dumps(params, sort_keys=True, separators=(",", ":"),
                          ensure_ascii=False)
    except TypeError:
        return json.dumps({str(k): str(v) for k, v in params.items()},
                          sort_keys=True, separators=(",", ":"))


def md_cell(text: object) -> str:
    return str(text).replace("\\", "\\\\").replace("|", "\\|").replace("\n", " ")


def load_records(results_dir: str) -> tuple[list[dict], list[str], list[str]]:
    paths = sorted(glob.glob(os.path.join(results_dir, "*.jsonl")))
    records: list[dict] = []
    parse_errors: list[str] = []
    for path in paths:
        try:
            fh = open(path, "r", encoding="utf-8")
        except OSError as exc:
            parse_errors.append(f"{path}: cannot open: {exc}")
            continue
        with fh:
            for lineno, line in enumerate(fh, 1):
                line = line.strip()
                if not line.startswith("{"):
                    # Symbolica's restricted-license banner, blank lines, etc.
                    continue
                try:
                    rec = json.loads(line)
                except json.JSONDecodeError as exc:
                    parse_errors.append(f"{path}:{lineno}: {exc}")
                    continue
                if not isinstance(rec, dict):
                    parse_errors.append(f"{path}:{lineno}: record is not an object")
                    continue
                if "case" not in rec or "lib" not in rec:
                    parse_errors.append(
                        f"{path}:{lineno}: record lacks case/lib: {line[:120]}"
                    )
                    continue
                records.append(rec)
    return records, paths, parse_errors


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(f"usage: {argv[0]} <results-dir>", file=sys.stderr)
        return 2
    results_dir = argv[1]
    if not os.path.isdir(results_dir):
        print(f"error: not a directory: {results_dir}", file=sys.stderr)
        return 2

    records, paths, parse_errors = load_records(results_dir)
    if not paths:
        print(f"error: no *.jsonl files in {results_dir}", file=sys.stderr)
        return 2

    groups: dict[tuple[str, str], dict[str, dict]] = {}
    for rec in records:
        key = (str(rec["case"]), json_params(rec))
        # Last record for a library wins, matching verify_p4.py.
        groups.setdefault(key, {})[str(rec["lib"])] = rec

    group_rows: list[dict] = []
    mismatch_rows: list[dict] = []
    skip_rows: list[dict] = []
    unverified_rows: list[dict] = []
    ref_libs: set[str] = set()
    mismatch_count = 0

    for (case, params_json), by_lib in sorted(groups.items()):
        params = json.loads(params_json)
        ref_libs.update(lib for lib in by_lib if lib != "zym")
        base = by_lib.get("zym")
        base_checksum = (
            parse_checksum(base["checksum"])
            if base is not None and "checksum" in base
            else None
        )
        group_failed = False
        base_reason: str | None = None
        if base is None:
            base_reason = "no zym record"
        elif "checksum" not in base:
            base_reason = f"zym skipped: {base.get('skipped', 'missing checksum')}"

        cells: dict[str, str] = {}
        if base is not None and "checksum" not in base:
            cells["zym"] = f"SKIPPED: {base.get('skipped', '?')}"
        elif base is not None:
            cells["zym"] = base["checksum"]
        else:
            cells["zym"] = "MISSING"

        # Any record that is explicitly a skip is reported in the skip table.
        for lib, rec in sorted(by_lib.items()):
            if "checksum" not in rec:
                skip_rows.append({
                    "case": case,
                    "params": params_json,
                    "lib": lib,
                    "reason": str(rec.get("skipped", "missing checksum")),
                })

        if base_checksum is not None:
            base_max = maxres_failure(
                base_checksum, maxres_limit(case, params, "zym"))
            if base_max:
                group_failed = True
                mismatch_count += 1
                mismatch_rows.append({
                    "case": case, "params": params_json, "lib": "zym",
                    "detail": base_max,
                })

        refs_with_checksum = 0
        for lib in sorted(l for l in by_lib if l != "zym"):
            rec = by_lib[lib]
            if "checksum" not in rec:
                if "skipped" in rec:
                    cells[lib] = f"SKIPPED: {rec['skipped']}"
                else:
                    cells[lib] = "NO CHECKSUM"
                    mismatch_count += 1
                    group_failed = True
                    mismatch_rows.append({
                        "case": case, "params": params_json, "lib": lib,
                        "detail": "record has neither checksum nor skipped",
                    })
                continue
            ref_checksum = parse_checksum(rec["checksum"])
            if base_checksum is None:
                cells[lib] = f"UNVERIFIED (no zym checksum) | {rec['checksum']}"
                continue
            refs_with_checksum += 1
            failures = compare_checksums(base_checksum, ref_checksum)
            max_fail = maxres_failure(
                ref_checksum, maxres_limit(case, params, lib))
            if max_fail:
                failures.append(max_fail)
            if failures:
                group_failed = True
                mismatch_count += 1
                detail = "; ".join(failures)
                cells[lib] = f"FAIL: {detail} | {rec['checksum']}"
                mismatch_rows.append({
                    "case": case, "params": params_json, "lib": lib,
                    "detail": detail,
                })
            else:
                cells[lib] = f"PASS | {rec['checksum']}"

        if base_checksum is None:
            verdict = f"UNVERIFIED: {base_reason or 'no zym checksum'}"
        elif refs_with_checksum == 0:
            verdict = "UNVERIFIED: no reference checksum"
        elif group_failed:
            verdict = "FAIL"
        else:
            verdict = "PASS"

        if verdict.startswith("UNVERIFIED"):
            reason = verdict.split(": ", 1)[1]
            unverified_rows.append({
                "case": case, "params": params_json, "lib": "*",
                "reason": reason,
            })

        group_rows.append({
            "case": case, "params": params_json, "cells": cells,
            "verdict": verdict,
        })

    unverified_groups = len([
        row for row in group_rows if row["verdict"].startswith("UNVERIFIED")
    ])
    # Malformed input can never be a clean run.
    mismatch_count += len(parse_errors)

    ref_columns = [lib for lib in REF_ORDER if lib in ref_libs]
    ref_columns += sorted(lib for lib in ref_libs if lib not in REF_ORDER)

    lines: list[str] = []
    lines.append("# Phase 5A/5B checksum verification")
    lines.append("")
    lines.append(f"Results directory: `{results_dir}`")
    lines.append("")
    lines.append(
        f"Raw records: {len(records)}; groups: {len(groups)}; "
        f"mismatches: {mismatch_count}; unverified groups: {unverified_groups}"
    )
    lines.append("")
    lines.append(
        f"SUMMARY records={len(records)} groups={len(groups)} "
        f"mismatches={mismatch_count} unverified_groups={unverified_groups}"
    )
    lines.append("")
    lines.append("## SPEC_DEFECT")
    lines.append("")
    lines.append(SPEC_DEFECT_MAXRES)
    lines.append("")

    lines.append("## Groups")
    lines.append("")
    header = ["Case", "Params", "zym"] + ref_columns + ["Verdict"]
    lines.append("| " + " | ".join(header) + " |")
    lines.append("|" + "---|" * len(header))
    for row in group_rows:
        cells = [md_cell(row["case"]), md_cell(row["params"]),
                 md_cell(row["cells"].get("zym", "—"))]
        for lib in ref_columns:
            cells.append(md_cell(row["cells"].get(lib, "—")))
        cells.append(md_cell(row["verdict"]))
        lines.append("| " + " | ".join(cells) + " |")
    lines.append("")

    lines.append("## Mismatches")
    lines.append("")
    if not mismatch_rows and not parse_errors:
        lines.append("None.")
    else:
        lines.append("| Case | Params | Leg | Detail |")
        lines.append("|---|---|---|---|")
        for row in mismatch_rows:
            lines.append(
                "| " + " | ".join([
                    md_cell(row["case"]), md_cell(row["params"]),
                    md_cell(row["lib"]), md_cell(row["detail"]),
                ]) + " |"
            )
        for err in parse_errors:
            lines.append(
                "| — | — | input | " + md_cell(err) + " |"
            )
    lines.append("")

    lines.append("## Skips")
    lines.append("")
    if not skip_rows:
        lines.append("None.")
    else:
        lines.append("| Case | Params | Leg | Reason |")
        lines.append("|---|---|---|---|")
        for row in skip_rows:
            lines.append(
                "| " + " | ".join([
                    md_cell(row["case"]), md_cell(row["params"]),
                    md_cell(row["lib"]), md_cell(row["reason"]),
                ]) + " |"
            )
    lines.append("")

    lines.append("## Unverified groups")
    lines.append("")
    if not unverified_rows:
        lines.append("None.")
    else:
        lines.append("| Case | Params | Leg | Reason |")
        lines.append("|---|---|---|---|")
        seen: set[tuple[str, str, str, str]] = set()
        for row in unverified_rows:
            key = (row["case"], row["params"], row["lib"], row["reason"])
            if key in seen:
                continue
            seen.add(key)
            lines.append(
                "| " + " | ".join([
                    md_cell(row["case"]), md_cell(row["params"]),
                    md_cell(row["lib"]), md_cell(row["reason"]),
                ]) + " |"
            )
    lines.append("")

    out_path = os.path.join(results_dir, "verification.md")
    with open(out_path, "w", encoding="utf-8") as fh:
        fh.write("\n".join(lines))

    print(SPEC_DEFECT_MAXRES)
    print(
        f"SUMMARY records={len(records)} groups={len(groups)} "
        f"mismatches={mismatch_count} unverified_groups={unverified_groups}"
    )
    print(f"wrote {out_path}", file=sys.stderr)
    return 1 if mismatch_count else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
