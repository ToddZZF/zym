#!/usr/bin/env python3
"""Score Phase 5A/5B benchmark evidence against the 18 sprint gates.

Reads the raw evidence under ``benchmarks/compare/results-p5ab``,
``results-p5ab-isolated`` and the Phase 4.2 baselines, then writes:

    benchmarks/compare/results-p5ab/scorecard.tsv
    benchmarks/compare/results-p5ab/scorecard.md
    benchmarks/compare/results-p5ab/flags.tsv

The scorer never imputes a measurement.  A missing file, a missing
(case, params) record, a skipped record, or an isolated family with fewer
than the specified five fresh-process runs is reported as ``missing`` /
``n/a`` and is called out in ``scorecard.md``.  A gate whose reference
record is absent is ``missing`` -- never ``pass``.

Checksum semantics (identical to verify_p5ab.py):

* exact integer keys: n_factors, unit, sign, bits, modp, res, disc, deg,
  eval5, n, n_real, m, nb, nsqrt, nabs, nlog, nexp, fx7
* exact string keys: sig, evals
* m0..m*, b0..b*   -- absolute tolerance 1e-6
* r0..r*           -- absolute tolerance 1e-12
* v0..v*, v, sre, sim, sabs, sabsim -- relative-or-absolute tolerance 1e-9
* unclassified keys -- exact text (the verifier's fallback)
* terms, nodes, ngroups, n_terms, maxres -- informational values, never
  gated (except the separate per-leg maxres threshold)
* maxres is calibrated per (case, variant, leg): deg10 < 1e-10; deg20
  < 1e-8 (< 1e-7 for numpy, whose specified np.roots method floors at
  6.18874764768e-8); see SPEC_DEFECT_MAXRES and verification.md
* a skipped record is not a mismatch; it is listed with its reason
* a group with no zym reference leg, or with no reference checksum, is
  UNVERIFIED, counted separately and listed in scorecard.md
* a key present in one leg and absent in the other is a mismatch; an
  informational key's *value* is never gated

Usage:
    python3 benchmarks/compare/score_p5ab.py
    python3 benchmarks/compare/score_p5ab.py RESULTS_DIR ISOLATED_DIR
    python3 benchmarks/compare/score_p5ab.py --root /path/to/repo --out /tmp/out

Exit status is non-zero only when the scorecard could not be written.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import sys
import traceback
from collections import Counter
from pathlib import Path
from typing import Any, Iterable

REPO_ROOT = Path(__file__).resolve().parents[2]

TAG_ORDER = [
    "zym",
    "zym-1t",
    "flint",
    "sympy",
    "symengine",
    "numpy",
    "gmpy2",
    "symbolica",
]

# Phase 4.2 baseline files named by the scoring contract (gmpy2 is an
# optional extra leg in results-p42, not a required baseline).
P42_TAGS = ["zym", "zym-1t", "flint", "sympy", "symengine", "numpy",
            "symbolica"]

# Thresholds from docs/compare/benchmark-2026-11-21-p42.md, section 1.
REG_RATIO = 1.15          # a CASE/MCASE row is flagged above this
DRIFT_FLAG_RATIO = 1.5    # end/start host-drift ratio worth flagging
MIN_ISOLATED_RUNS = 5     # "best of the five isolated fresh-process runs"
FATEMAN_ZP_MEM_LIMIT_MB = 45.0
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
MAXRES_POLICY = "deg10 < 1e-10; deg20 < 1e-8 (numpy < 1e-7)"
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

EXACT_INT_KEYS = {
    "n_factors", "unit", "sign", "bits", "modp", "res", "disc", "deg",
    "eval5", "n", "n_real", "m", "nb", "nsqrt", "nabs", "nlog", "nexp",
    "fx7",
}
EXACT_STR_KEYS = {"sig", "evals", "lead", "top"}
INFO_KEYS = {
    "terms", "nodes", "ngroups", "n_terms", "maxres",
    "ops", "instrs", "slots", "primes", "inputs", "outputs", "backend",
}

# Leak-audit arena counters are cumulative process readings; compare each
# before/after pair by its per-case delta (the leak gate's metric), exactly as
# verify_p5ab.py does.
ARENA_DELTA_PAIRS = (("base_big", "base_big_after"), ("scratch_big", "scratch_big_after"))

# id, case, params selector, reference tag ("none" for absolute-only),
# zym-side tag, mode ("ratio" or "absolute"), target.
GATES: list[dict[str, Any]] = [
    {"id": "G01", "case": "det_z", "params": {"n": 8}, "ref": "flint",
     "zym_tag": "zym", "mode": "ratio", "target": 2.0},
    {"id": "G02", "case": "det_z", "params": {"n": 16}, "ref": "flint",
     "zym_tag": "zym", "mode": "ratio", "target": 2.0},
    {"id": "G03", "case": "det_z", "params": {"n": 32}, "ref": "flint",
     "zym_tag": "zym", "mode": "ratio", "target": 1.5},
    {"id": "G04", "case": "det_z", "params": {"n": 48}, "ref": "flint",
     "zym_tag": "zym", "mode": "ratio", "target": 1.5},
    {"id": "G05", "case": "solve_q", "params": {"n": 8, "rhs_cols": 1},
     "ref": "flint", "zym_tag": "zym", "mode": "ratio", "target": 1.2},
    {"id": "G06", "case": "fateman_z", "params": {"d": 8, "in_terms": 495},
     "ref": "flint", "zym_tag": "zym", "mode": "ratio", "target": 1.5},
    {"id": "G07", "case": "fateman_z", "params": {"d": 10, "in_terms": 1001},
     "ref": "flint", "zym_tag": "zym", "mode": "ratio", "target": 1.5},
    {"id": "G08", "case": "rules_expand", "params": {"d": 8, "vars": 4},
     "ref": "symengine", "zym_tag": "zym", "mode": "ratio", "target": 1.3},
    {"id": "G09", "case": "rules_expand", "params": {"d": 12, "vars": 4},
     "ref": "symengine", "zym_tag": "zym", "mode": "ratio", "target": 1.3},
    {"id": "G10", "case": "diff_nested", "params": {"order": 2, "var": "x"},
     "ref": "symbolica", "zym_tag": "zym", "mode": "ratio", "target": 1.5},
    {"id": "G11", "case": "diff_nested", "params": {"order": 1, "var": "x"},
     "ref": "none", "zym_tag": "zym-1t", "mode": "absolute", "target": 0.0045},
    {"id": "G12", "case": "jit_eval_medium",
     "params": {"phase": "eval", "n_pts": 65536, "tier": "cpu"},
     "ref": "numpy", "zym_tag": "zym", "mode": "absolute", "target": 1.0},
    {"id": "G13", "case": "jit_eval_medium",
     "params": {"phase": "eval", "n_pts": 1000000, "tier": "cpu"},
     "ref": "numpy", "zym_tag": "zym", "mode": "absolute", "target": 6.5},
    {"id": "G14", "case": "jit_eval_medium",
     "params": {"phase": "eval", "n_pts": 65536, "tier": "cpu"},
     "ref": "numpy", "zym_tag": "zym-1t", "mode": "absolute", "target": 3.8},
    {"id": "G15", "case": "jit_eval_large_dag",
     "params": {"phase": "eval", "n_pts": 65536, "tier": "cpu"},
     "ref": "symbolica", "zym_tag": "zym-1t", "mode": "absolute",
     "target": 8.0},
    {"id": "G16", "case": "univar_mul_z", "params": {"len": 500},
     "ref": "flint", "zym_tag": "zym", "mode": "ratio", "target": 1.3},
    {"id": "G17", "case": "univar_mul_z", "params": {"len": 2000},
     "ref": "flint", "zym_tag": "zym", "mode": "ratio", "target": 1.3},
    {"id": "G18", "case": "bigint_mul", "params": {"bits": 131072},
     "ref": "flint", "zym_tag": "zym", "mode": "ratio", "target": 1.5},
]

SOURCE_PRIORITY = {"full": 0, "isolated": 1, "memory": 2}
FLAG_KIND_ORDER = [
    "gate_miss", "gate_regression", "case_regression", "memory", "leak",
    "health", "checksum_mismatch", "drift",
]

INT_RE = re.compile(r"^[+-]?\d+$")
FLOAT_RE = re.compile(
    r"^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$"
)
VERSION_RE = re.compile(r"v?(\d+\.\d+(?:\.\d+)?(?:[-+][0-9A-Za-z.]+)?)")

VERSION_NAMES: list[tuple[str, re.Pattern[str]]] = [
    ("rustc", re.compile(r"\brustc\b", re.I)),
    ("cargo", re.compile(r"\bcargo\b", re.I)),
    ("python", re.compile(r"\bpython(?:3)?\b", re.I)),
    ("sympy", re.compile(r"\bsympy\b", re.I)),
    ("symengine", re.compile(r"\bsymengine\b", re.I)),
    ("flint", re.compile(r"\b(?:python-)?flint\b", re.I)),
    ("symbolica", re.compile(r"\bsymbolica\b", re.I)),
    ("numpy", re.compile(r"\bnumpy\b", re.I)),
    ("gmpy2", re.compile(r"\bgmpy2\b", re.I)),
    ("malachite", re.compile(r"\bmalachite(?:-nz)?\b", re.I)),
    ("wgpu", re.compile(r"\bwgpu\b", re.I)),
]


# ----------------------------------------------------------------------
# small formatting helpers
# ----------------------------------------------------------------------

def rel(path: str | Path, root: Path) -> str:
    try:
        return Path(path).resolve().relative_to(root).as_posix()
    except (ValueError, OSError):
        return str(path)


def safe_cell(value: Any) -> str:
    if value is None:
        return "n/a"
    text = str(value)
    return text.replace("\t", " ").replace("\r", " ").replace("\n", " ")


def md_cell(value: Any) -> str:
    return safe_cell(value).replace("|", "\\|")


def slug(text: Any, limit: int = 72) -> str:
    out = re.sub(r"[^A-Za-z0-9]+", "-", str(text).strip().lower())
    out = out.strip("-")
    return (out or "x")[:limit]


def params_json(params: Any) -> str:
    if not isinstance(params, dict):
        params = {}
    try:
        return json.dumps(params, sort_keys=True, separators=(",", ":"),
                          ensure_ascii=False)
    except TypeError:
        return json.dumps({str(k): str(v) for k, v in params.items()},
                          sort_keys=True, separators=(",", ":"))


def params_slug(params: Any) -> str:
    if not isinstance(params, dict) or not params:
        return "default"
    parts: list[str] = []
    for key in sorted(params):
        value = params[key]
        if isinstance(value, bool):
            value = "true" if value else "false"
        elif isinstance(value, float):
            value = f"{value:g}"
        parts.append(f"{slug(key, 24)}-{slug(value, 32)}")
    return "-".join(parts)


def fmt_ms(value: float | None) -> str:
    if value is None:
        return "n/a"
    return f"{value:.6f}"


def fmt_ratio(value: float | None) -> str:
    if value is None:
        return "n/a"
    if math.isinf(value):
        return "inf"
    if math.isnan(value):
        return "n/a"
    return f"{value:.4f}"


def fmt_delta(value: Any) -> str:
    if value is None:
        return "n/a"
    return str(value)


def md_table(headers: list[str], rows: Iterable[Iterable[Any]]) -> str:
    out = ["| " + " | ".join(md_cell(h) for h in headers) + " |"]
    out.append("|" + "|".join("---" for _ in headers) + "|")
    for row in rows:
        out.append("| " + " | ".join(md_cell(c) for c in row) + " |")
    return "\n".join(out)


def write_atomic(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(text, encoding="utf-8")
    os.replace(tmp, path)


# ----------------------------------------------------------------------
# record loading
# ----------------------------------------------------------------------

def normalize_record(record: dict[str, Any], path: Path, source: str,
                     line: int) -> dict[str, Any]:
    rec = dict(record)
    rec["_source"] = source
    rec["_path"] = str(path)
    rec["_line"] = line
    if not isinstance(rec.get("params"), dict):
        rec["params"] = {}
    lib = rec.get("lib")
    if not isinstance(lib, str) or not lib:
        rec["lib"] = path.stem
    case = rec.get("case")
    if not isinstance(case, str) or not case:
        rec["case"] = str(case) if case is not None else "?"
    return rec


def load_jsonl(paths: Iterable[Path], source: str) -> tuple[list[dict[str, Any]],
                                                            list[str]]:
    records: list[dict[str, Any]] = []
    errors: list[str] = []
    for path in paths:
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError as exc:
            errors.append(f"{path}: {exc}")
            continue
        for lineno, raw in enumerate(text.splitlines(), 1):
            line = raw.strip()
            if not line.startswith("{"):
                continue
            try:
                obj = json.loads(line)
            except json.JSONDecodeError as exc:
                errors.append(f"{path}:{lineno}: {exc}")
                continue
            if not isinstance(obj, dict):
                errors.append(f"{path}:{lineno}: record is not an object")
                continue
            if "case" not in obj or "lib" not in obj:
                errors.append(f"{path}:{lineno}: record lacks case/lib")
                continue
            records.append(normalize_record(obj, path, source, lineno))
    return records, errors


def skipped_reason(rec: dict[str, Any]) -> str | None:
    if "skipped" in rec:
        reason = rec.get("skipped")
        return str(reason) if reason not in (None, "") else "skipped"
    return None


def as_ms(value: Any) -> float | None:
    try:
        number = float(value)
    except (TypeError, ValueError):
        return None
    if not math.isfinite(number) or number < 0.0:
        return None
    return number


def build_best(records: Iterable[dict[str, Any]]) -> tuple[
        dict[tuple[str, str, str], dict[str, Any]],
        dict[tuple[str, str, str], dict[str, Any]]]:
    """Best min_ms per (lib, case, params), plus skipped-only bookkeeping."""
    best: dict[tuple[str, str, str], dict[str, Any]] = {}
    skipped: dict[tuple[str, str, str], dict[str, Any]] = {}
    for rec in records:
        lib = rec["lib"]
        case = rec["case"]
        pj = params_json(rec["params"])
        key = (lib, case, pj)
        reason = skipped_reason(rec)
        if reason is not None:
            entry = skipped.setdefault(
                key, {"lib": lib, "case": case, "params": rec["params"],
                      "params_json": pj, "reasons": []})
            entry["reasons"].append(reason)
            continue
        ms = as_ms(rec.get("min_ms"))
        if ms is None:
            entry = skipped.setdefault(
                key, {"lib": lib, "case": case, "params": rec["params"],
                      "params_json": pj, "reasons": []})
            entry["reasons"].append("no valid min_ms")
            continue
        entry = best.get(key)
        if entry is None:
            entry = {"lib": lib, "case": case, "params": rec["params"],
                     "params_json": pj, "best": ms, "runs": 0,
                     "paths": [], "sources": set(), "best_record": rec}
            best[key] = entry
        entry["runs"] += 1
        entry["paths"].append(rec["_path"])
        entry["sources"].add(rec["_source"])
        if ms < entry["best"]:
            entry["best"] = ms
            entry["best_record"] = rec
    return best, skipped


def selector_matches(params: dict[str, Any],
                     selector: dict[str, Any]) -> bool:
    return all(key in params and params[key] == value
               for key, value in selector.items())


def find_best(best: dict[tuple[str, str, str], dict[str, Any]],
              tag: str, case: str,
              selector: dict[str, Any]) -> tuple[dict[str, Any] | None,
                                                 list[dict[str, Any]]]:
    matches = [entry for (lib, entry_case, _pj), entry in best.items()
               if lib == tag and entry_case == case
               and selector_matches(entry["params"], selector)]
    if not matches:
        return None, []
    matches.sort(key=lambda e: (e["best"], e["params_json"]))
    return matches[0], matches


def selector_skips(skipped: dict[tuple[str, str, str], dict[str, Any]],
                   tag: str, case: str,
                   selector: dict[str, Any]) -> list[str]:
    reasons: list[str] = []
    for (lib, entry_case, _pj), entry in skipped.items():
        if lib == tag and entry_case == case and \
                selector_matches(entry["params"], selector):
            reasons.extend(entry["reasons"])
    return reasons


# ----------------------------------------------------------------------
# checksum parsing / comparison (matches verify_p5ab.py)
# ----------------------------------------------------------------------

def classify_key(key: str) -> str:
    if key in EXACT_INT_KEYS:
        return "int"
    if key in EXACT_STR_KEYS:
        return "str"
    if key in INFO_KEYS or key.lower().startswith("rss"):
        return "info"
    if re.fullmatch(r"(?:m|b)\d+", key):
        return "abs1e-6"
    if re.fullmatch(r"r\d+", key):
        return "abs1e-12"
    if re.fullmatch(r"v\d+", key) or key in {"v", "sre", "sim", "sabs",
                                             "sabsim"}:
        return "rel1e-9"
    return "unclassified"


def parse_checksum(payload: Any) -> dict[str, str]:
    # verify_p5ab.py semantics: parts without "=" are ignored, so a bare
    # token parses as an empty key set.
    out: dict[str, str] = {}
    if payload is None:
        return out
    if isinstance(payload, dict):
        return {str(k): str(v) for k, v in payload.items()}
    for part in str(payload).split(";"):
        part = part.strip()
        if not part or "=" not in part:
            continue
        key, value = part.split("=", 1)
        out[key.strip()] = value.strip()
    return out


def parse_int(text: str) -> int | None:
    text = str(text).strip()
    if not INT_RE.fullmatch(text):
        return None
    return int(text, 10)


def parse_number(text: Any) -> float | None:
    try:
        return float(str(text))
    except (TypeError, ValueError):
        return None


def floats_equal(a: float, b: float, tolerance: float,
                 relative: bool) -> bool:
    if math.isnan(a) or math.isnan(b):
        return math.isnan(a) and math.isnan(b)
    if math.isinf(a) or math.isinf(b):
        return a == b
    diff = abs(a - b)
    if relative:
        return diff <= tolerance * max(1.0, abs(a), abs(b))
    return diff <= tolerance


def compare_checksums(base: dict[str, str],
                      ref: dict[str, str]) -> list[str]:
    failures: list[str] = []
    arena_keys: set[str] = set()
    for before_key, after_key in ARENA_DELTA_PAIRS:
        if {before_key, after_key} <= set(base) and {before_key, after_key} <= set(ref):
            arena_keys.update((before_key, after_key))
            da = parse_int(base[after_key])
            db = parse_int(base[before_key])
            ra = parse_int(ref[after_key])
            rb = parse_int(ref[before_key])
            if None in (da, db, ra, rb):
                failures.append(f"{before_key}_delta: non-integer pair")
            elif da - db != ra - rb:
                failures.append(f"{before_key}_delta: {da - db} != {ra - rb}")
    for key in sorted(set(base) - set(ref)):
        if classify_key(key) == "info":
            continue
        failures.append(f"{key}: missing from reference")
    for key in sorted(set(ref) - set(base)):
        if classify_key(key) == "info":
            continue
        failures.append(f"{key}: missing from zym")
    for key in sorted(set(base) & set(ref)):
        if key in arena_keys:
            continue
        kind = classify_key(key)
        if kind == "info":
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
            # Numeric fallback for uncategorised keys: compares values, not
            # spellings (`1e0` vs `1e+00`, `-0.0` vs a denormal).
            fa, fb = parse_number(a_raw), parse_number(b_raw)
            if fa is not None and fb is not None:
                if not floats_equal(fa, fb, 1e-9, relative=True):
                    failures.append(
                        f"{key}: {a_raw} !~ {b_raw} (unclassified)")
            elif a_raw != b_raw:
                failures.append(f"{key}: {a_raw!r} != {b_raw!r} (unclassified)")
            continue
        a, b = parse_number(a_raw), parse_number(b_raw)
        if a is None or b is None:
            failures.append(f"{key}: non-numeric {a_raw!r} vs {b_raw!r}")
            continue
        if kind == "abs1e-6":
            ok = floats_equal(a, b, 1e-6, relative=False)
        elif kind == "abs1e-12":
            ok = floats_equal(a, b, 1e-12, relative=False)
        else:
            ok = floats_equal(a, b, 1e-9, relative=True)
        if not ok:
            failures.append(f"{key}: {a_raw} !~ {b_raw}")
    return failures


def fmt_limit(limit: float) -> str:
    return f"{limit:.0e}".replace("e-0", "e-")


def maxres_limit(case: str, params: dict[str, Any], lib: str) -> float:
    variant = str(params["variant"]) if params.get("variant") is not None else ""
    return MAXRES_LEG_LIMITS.get(
        (case, variant, lib),
        MAXRES_LIMITS.get((case, variant), MAXRES_DEFAULT_LIMIT),
    )


def maxres_failure(payload: dict[str, str], case: str,
                   params: dict[str, Any],
                   lib: str) -> tuple[str | None, float | None, float]:
    limit = maxres_limit(case, params, lib)
    if "maxres" not in payload:
        return None, None, limit
    value = parse_number(payload["maxres"])
    if value is None:
        return f"maxres is not numeric ({payload['maxres']!r})", None, limit
    if not math.isfinite(value) or value >= limit:
        return (f"maxres={payload['maxres']} violates < {fmt_limit(limit)}",
                value, limit)
    return None, value, limit


def info_value_diffs(base: dict[str, str],
                     ref: dict[str, str]) -> list[str]:
    out: list[str] = []
    for key in sorted(set(base) & set(ref)):
        if key not in INFO_KEYS:
            continue
        a, b = parse_number(base[key]), parse_number(ref[key])
        if a is not None and b is not None:
            if not floats_equal(a, b, 1e-9, relative=True):
                out.append(f"{key}: {base[key]} !~ {ref[key]}")
        elif base[key] != ref[key]:
            out.append(f"{key}: {base[key]!r} != {ref[key]!r}")
    return out


def checksum_int(payload: dict[str, str], key: str) -> int | None:
    value = payload.get(key)
    if value is None:
        return None
    return parse_int(value)


def verify_records(records: Iterable[dict[str, Any]]) -> dict[str, Any]:
    # Same grouping as verify_p5ab.py: the last record for a library wins.
    records = list(records)
    groups: dict[tuple[str, str],
                 dict[str, dict[str, Any]]] = {}
    for rec in records:
        groups.setdefault((rec["case"], params_json(rec["params"])),
                          {})[rec["lib"]] = rec

    mismatch_rows: list[dict[str, Any]] = []
    skip_rows: list[dict[str, Any]] = []
    unverified: list[dict[str, Any]] = []
    maxres_checked = 0
    maxres_failures: list[dict[str, Any]] = []
    info_diffs: list[dict[str, Any]] = []
    payload_records = 0
    unclassified: set[str] = set()
    ref_libs: set[str] = set()

    for (case, pj), by_lib in sorted(groups.items()):
        params = json.loads(pj)
        base = by_lib.get("zym")
        base_payload: dict[str, str] | None = None
        base_reason: str | None = None
        if base is None:
            base_reason = "no zym record"
        elif "checksum" not in base:
            base_reason = f"zym skipped: {base.get('skipped', 'missing checksum')}"
        else:
            base_payload = parse_checksum(base["checksum"])
            payload_records += 1
            for key in base_payload:
                if classify_key(key) == "unclassified":
                    unclassified.add(key)

        for lib, rec in sorted(by_lib.items()):
            if "checksum" not in rec:
                skip_rows.append({
                    "case": case, "params_json": pj, "lib": lib,
                    "reason": str(rec.get("skipped", "missing checksum")),
                })
            elif lib != "zym":
                ref_libs.add(lib)

        if base_payload is not None:
            fail, value, limit = maxres_failure(
                base_payload, case, params, "zym")
            if "maxres" in base_payload:
                maxres_checked += 1
            if fail:
                mismatch_rows.append({
                    "case": case, "params_json": pj, "lib": "zym",
                    "detail": fail, "keys": [fail],
                })
                maxres_failures.append({
                    "case": case, "params_json": pj, "lib": "zym",
                    "maxres": value, "limit": limit, "detail": fail,
                })

        refs_with_checksum = 0
        for lib in sorted(lib for lib in by_lib if lib != "zym"):
            rec = by_lib[lib]
            if "checksum" not in rec:
                if "skipped" in rec:
                    continue
                mismatch_rows.append({
                    "case": case, "params_json": pj, "lib": lib,
                    "detail": "record has neither checksum nor skipped",
                    "keys": ["record has neither checksum nor skipped"],
                })
                continue
            payload = parse_checksum(rec["checksum"])
            payload_records += 1
            for key in payload:
                if classify_key(key) == "unclassified":
                    unclassified.add(key)
            if base_payload is None:
                continue
            refs_with_checksum += 1
            failures = compare_checksums(base_payload, payload)
            fail, value, limit = maxres_failure(payload, case, params, lib)
            if "maxres" in payload:
                maxres_checked += 1
            if fail:
                failures.append(fail)
                maxres_failures.append({
                    "case": case, "params_json": pj, "lib": lib,
                    "maxres": value, "limit": limit, "detail": fail,
                })
            if failures:
                mismatch_rows.append({
                    "case": case, "params_json": pj, "lib": lib,
                    "detail": "; ".join(failures), "keys": failures,
                })
            for diff in info_value_diffs(base_payload, payload):
                info_diffs.append({
                    "case": case, "params_json": pj, "lib": lib,
                    "diff": diff,
                })

        if base_payload is None:
            unverified.append({
                "case": case, "params_json": pj,
                "reason": base_reason or "no zym checksum",
                "legs": sorted(by_lib),
            })
        elif refs_with_checksum == 0:
            unverified.append({
                "case": case, "params_json": pj,
                "reason": "no reference checksum",
                "legs": sorted(by_lib),
            })

    return {
        "records": len(records),
        "groups": len(groups),
        "payload_records": payload_records,
        "mismatches": mismatch_rows,
        "mismatch_count": len(mismatch_rows),
        "mismatch_keys": sum(len(row["keys"]) for row in mismatch_rows),
        "skipped": skip_rows,
        "unverified": unverified,
        "unverified_count": len(unverified),
        "maxres_checked": maxres_checked,
        "maxres_failures": maxres_failures,
        "info_diffs": info_diffs,
        "unclassified_keys": sorted(unclassified),
        "ref_libs": sorted(ref_libs),
    }


def scan_maxres(records: Iterable[dict[str, Any]],
                source: str) -> dict[str, Any]:
    checked: set[tuple[str, str, str, str]] = set()
    violations: dict[tuple[str, str, str, str], dict[str, Any]] = {}
    payloads = 0
    for rec in records:
        if "checksum" not in rec:
            continue
        payload = parse_checksum(rec["checksum"])
        payloads += 1
        if "maxres" not in payload:
            continue
        key = (rec["case"], params_json(rec["params"]), rec["lib"], source)
        checked.add(key)
        fail, value, limit = maxres_failure(
            payload, rec["case"], rec["params"], rec["lib"])
        if fail:
            entry = violations.setdefault(key, {
                "case": rec["case"],
                "params_json": params_json(rec["params"]),
                "lib": rec["lib"], "source": source,
                "max": value, "raw": payload["maxres"], "runs": 0,
                "limit": limit, "detail": fail,
            })
            entry["runs"] += 1
            if value is not None and (entry["max"] is None
                                      or value > entry["max"]):
                entry["max"] = value
                entry["raw"] = payload["maxres"]
                entry["limit"] = limit
                entry["detail"] = fail
    return {
        "payloads": payloads,
        "checked_legs": len(checked),
        "violations": sorted(
            violations.values(),
            key=lambda e: (e["case"], e["params_json"], e["lib"])),
    }


# ----------------------------------------------------------------------
# markdown / environment parsing
# ----------------------------------------------------------------------

def map_status(text: str) -> str | None:
    low = text.lower().strip()
    if not low:
        return None
    if "❌" in low or re.search(r"\b(fail|failed|failing|red|error)\b", low):
        return "fail"
    match = re.search(r"(\d+)\s+mismatches?", low)
    if match:
        return "pass" if int(match.group(1)) == 0 else "fail"
    match = re.search(r"(\d+)\s+failures?", low)
    if match:
        return "pass" if int(match.group(1)) == 0 else "fail"
    if "✅" in low or re.search(
            r"\b(green|pass|passed|ok|clean|success|successful)\b", low):
        return "pass"
    if "0 warnings" in low or "no warnings" in low:
        return "pass"
    if re.search(r"\b(missing|skipped|not run|n/a|todo|blocked)\b", low):
        return "missing"
    return None


CHECK_HINT = re.compile(
    r"(cargo|test|fmt|check|wasm|verify|bench|clippy|build|workspace|"
    r"score|hash|leak|memory|gate)", re.I)


def parse_md_checks(text: str) -> list[dict[str, str]]:
    rows: list[dict[str, str]] = []
    section: str | None = None
    current: dict[str, str] | None = None
    overall_added = False
    in_fence = False
    for raw in text.splitlines():
        line = raw.strip()
        if line.startswith("```"):
            in_fence = not in_fence
            continue
        if not in_fence and line.startswith("## "):
            section = line[3:].strip()
            current = None
            continue
        # check_workspace.sh prints "KERNEL_EDITS: ..." inside a fenced
        # block, so handle it before skipping fenced content.
        match = re.match(r"^-?\s*KERNEL_EDITS:\s*(.+)$", line)
        if match and section:
            if section.lower() == "kernel integrity":
                # check_kernel() re-hashes every file independently below;
                # do not duplicate it as a workspace-table health row.
                continue
            text_value = match.group(1).strip()
            target = None
            for row in reversed(rows):
                if row["name"] == section:
                    target = row
                    break
            if target is not None:
                target["detail"] += "; KERNEL_EDITS: " + text_value
            else:
                rows.append({
                    "name": section + " kernel edits",
                    "status": "pass" if text_value.lower() == "none" else "fail",
                    "detail": "KERNEL_EDITS: " + text_value,
                })
            continue
        if in_fence:
            continue
        # check_workspace.sh format: "- Result: **PASS** (exit 0)" under
        # a "## <gate>" heading, with optional warnings lines.
        match = re.match(r"^-\s+Result:\s*(.+)$", line)
        if match and section:
            if section.lower() == "kernel integrity":
                continue
            status = map_status(match.group(1)) or "missing"
            current = {"name": section, "status": status,
                       "detail": match.group(1)}
            rows.append(current)
            continue
        match = re.match(r"^-\s+Warnings:\s*(.+)$", line)
        if match and current is not None:
            current["detail"] += "; warnings=" + match.group(1)
            continue
        if section and section.lower() == "overall" and not overall_added:
            status = map_status(line)
            if status is not None:
                rows.append({"name": "overall", "status": status,
                             "detail": line})
                overall_added = True
                continue
        if line.startswith("|") and line.endswith("|"):
            cells = [c.strip() for c in line.strip("|").split("|")]
            if len(cells) < 2:
                continue
            name, result = cells[0], cells[1]
            if not name or set(name) <= set("-: "):
                continue
            if name.lower() in {"gate", "check", "check name", "item",
                                "checks", "gate/check"}:
                continue
            status = map_status(result)
            if status is None and not CHECK_HINT.search(name):
                continue
            detail = " | ".join(cells[2:]) if len(cells) > 2 else result
            rows.append({"name": name, "status": status or "missing",
                         "detail": detail})
        elif re.match(r"^[-*]\s+", line):
            match = re.match(r"^[-*]\s+(.*?)\s*[:=]\s*(.+)$", line)
            if not match:
                continue
            name, result = match.group(1).strip(), match.group(2).strip()
            status = map_status(result)
            if status is None or not CHECK_HINT.search(name):
                continue
            rows.append({"name": name, "status": status,
                         "detail": result})
    return rows


def parse_versions(text: str, found: dict[str, str]) -> None:
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("|"):
            cells = [c.strip() for c in line.strip("|").split("|")]
            if len(cells) < 2:
                continue
            for name, pattern in VERSION_NAMES:
                if name in found:
                    continue
                if pattern.search(cells[0]):
                    match = VERSION_RE.search(cells[1])
                    if match:
                        found[name] = match.group(1)
            continue
        for name, _pattern in VERSION_NAMES:
            if name in found:
                continue
            match = re.match(
                rf"^(?:[-*]\s*)?(?:python-)?{name}\s*[:=]\s*(.*)$",
                line, re.I)
            if not match:
                match = re.match(rf"^(?:[-*]\s*)?{name}\b(.*)$", line, re.I)
            if not match:
                continue
            version = VERSION_RE.search(match.group(1))
            if version:
                found[name] = version.group(1)


def parse_prose_versions(text: str, found: dict[str, str]) -> None:
    # Skip reasons such as "SymEngine 0.15.0 Python bindings ..." are real
    # evidence for the reference version; require a space, never "=".
    for name, _pattern in VERSION_NAMES:
        if name in found:
            continue
        match = re.search(
            rf"\b(?:python-)?{name}\s+v?(\d+\.\d+(?:\.\d+)?)\b",
            text, re.I)
        if match:
            found[name] = match.group(1)


def parse_threads(text: str, found: dict[str, str]) -> None:
    for match in re.finditer(
            r"(?i)\b(logical[_ ]cores|nproc|threads|rayon_num_threads)"
            r"\s*[:=]\s*(\d+)", text):
        key = match.group(1).lower().replace(" ", "_")
        if key == "rayon_num_threads":
            key = "threads"
        found.setdefault(key, match.group(2))


# ----------------------------------------------------------------------
# memory / leak / kernel / drift
# ----------------------------------------------------------------------

def infer_tag(text: str) -> str | None:
    for tag in sorted(TAG_ORDER, key=len, reverse=True):
        if tag in text:
            return tag
    return None


def infer_case(text: str, known_cases: set[str]) -> str | None:
    for case in sorted(known_cases, key=len, reverse=True):
        if case and case in text:
            return case
    return None


def parse_time_file(path: Path) -> dict[str, Any]:
    info: dict[str, Any] = {"path": path, "peak_mb": None, "command": None,
                            "error": None}
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError as exc:
        info["error"] = str(exc)
        return info
    match = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", text)
    if match:
        info["peak_mb"] = int(match.group(1)) / 1024.0
    match = re.search(r'Command being timed:\s*"([^"]*)"', text)
    if match:
        info["command"] = match.group(1)
    return info


AUDIT_MEM_LIMITS_MB = {
    "audit_algebra_leak": 128.0,
    "audit_rules_leak": 64.0,
    "audit_calculus_leak": 64.0,
    "audit_groebner_linalg_leak": 64.0,
}


def audit_mem_limit(case: str | None) -> float | None:
    if not case:
        return None
    for name, limit in AUDIT_MEM_LIMITS_MB.items():
        if case == name or case.startswith(name):
            return limit
    return None


def scan_memory(root: Path, mem_dir: Path,
                memory_records: list[dict[str, Any]]) -> dict[str, Any]:
    time_files = sorted(mem_dir.rglob("*.time")) if mem_dir.is_dir() else []
    jsonl_files = sorted(mem_dir.rglob("*.jsonl")) if mem_dir.is_dir() else []
    known_cases: set[str] = {r["case"] for r in memory_records}
    known_cases |= {g["case"] for g in GATES}
    known_cases |= {"fateman_zp", "audit_rules_leak", "audit_algebra_leak",
                    "audit_calculus_leak", "audit_groebner_linalg_leak"}

    mem_cases: dict[str, dict[str, Any]] = {}
    for rec in memory_records:
        entry = mem_cases.setdefault(
            rec["case"], {"records": 0, "files": set(), "paths": []})
        entry["records"] += 1
        entry["files"].add(rec["_path"])
        entry["paths"].append(rec["_path"])

    rows: list[dict[str, Any]] = []
    time_cases: set[str] = set()
    for path in time_files:
        stem = path.stem
        case = infer_case(stem, known_cases)
        if case is None:
            # A sibling/paired JSONL from the same memory run is also a hint.
            case = infer_case(path.as_posix(), known_cases)
        rec_tags = sorted({r["lib"] for r in memory_records
                           if r["case"] == case})
        tag = ", ".join(rec_tags) if rec_tags else infer_tag(stem)
        info = parse_time_file(path)
        peak = info["peak_mb"]
        peak_text = f"{peak:.2f}" if peak is not None else "n/a"
        effective_case = case or stem
        limit = (FATEMAN_ZP_MEM_LIMIT_MB
                 if effective_case == "fateman_zp"
                 or effective_case.startswith("fateman_zp")
                 else audit_mem_limit(effective_case))
        if peak is None:
            status = "info"
        elif limit is not None:
            status = "pass" if peak <= limit + 1e-9 else "fail"
        else:
            status = "info"
        if case:
            time_cases.add(case)
        detail_parts = [
            f"path={rel(path, root)}",
            f"tag={tag or 'n/a'}",
            f"peak_source=/usr/bin/time -v",
        ]
        if case and case in mem_cases:
            detail_parts.append(
                f"jsonl_records={mem_cases[case]['records']}")
        if info["command"]:
            detail_parts.append(
                "command=" + info["command"].replace("\t", " ")[:160])
        if peak is None:
            detail_parts.append("peak_line=missing")
        if info["error"]:
            detail_parts.append("error=" + info["error"][:120])
        rows.append({
            "case": effective_case,
            "peak_mb": peak_text,
            "limit_mb": f"{limit:g}" if limit is not None else "none",
            "status": status,
            "detail": "; ".join(detail_parts),
            "_peak": peak,
            "_limit": limit,
            "_path": rel(path, root),
        })

    for case, info in sorted(mem_cases.items()):
        if case in time_cases:
            continue
        limit = (FATEMAN_ZP_MEM_LIMIT_MB
                 if case == "fateman_zp" else audit_mem_limit(case))
        rows.append({
            "case": case,
            "peak_mb": "n/a",
            "limit_mb": f"{limit:g}" if limit is not None else "none",
            "status": "info",
            "detail": (f"jsonl={', '.join(sorted(rel(p, root) for p in info['files']))}; "
                       f"jsonl_records={info['records']}; no .time file"),
            "_peak": None,
            "_limit": limit,
            "_path": ", ".join(sorted(rel(p, root) for p in info["files"])),
        })

    rows.sort(key=lambda r: (r["case"], r["_path"]))

    limited = [r for r in rows if r["_limit"] is not None]
    limited_fail = [r for r in limited if r["status"] == "fail"]
    limited_unknown = [r for r in limited if r["peak_mb"] == "n/a"]
    if not limited:
        memory_pass = "missing"
    elif limited_fail:
        memory_pass = "fail"
    elif limited_unknown:
        memory_pass = "missing"
    else:
        memory_pass = "pass"
    return {
        "time_files": [rel(p, root) for p in time_files],
        "jsonl_files": [rel(p, root) for p in jsonl_files],
        "rows": rows,
        "limited": limited,
        "limited_fail": limited_fail,
        "limited_unknown": limited_unknown,
        "memory_pass": memory_pass,
    }


def build_leak_rows(records: list[dict[str, Any]], root: Path) -> list[dict[str, Any]]:
    leak_cases = {"audit_rules_leak", "audit_algebra_leak",
                  "audit_calculus_leak", "audit_groebner_linalg_leak"}
    selected = [r for r in records
                if r["case"] in leak_cases and skipped_reason(r) is None
                and "checksum" in r]
    if not selected:
        iso = [r for r in records if r["case"] in leak_cases
               and skipped_reason(r) is None and "checksum" in r]
        selected = iso

    rows: list[dict[str, Any]] = []
    for rec in sorted(selected, key=lambda r: (r["case"], r["lib"],
                                               str(r["params"].get("op")),
                                               str(r["params"].get("managed")),
                                               rel(r["_path"], root))):
        payload = parse_checksum(rec.get("checksum"))
        params = rec["params"]
        op = str(params.get("op", "?"))
        managed_raw = params.get("managed")
        managed = bool(managed_raw) if isinstance(managed_raw, bool) else None
        base_before = checksum_int(payload, "base_before")
        base_after = checksum_int(payload, "base_after")
        scratch_before = checksum_int(payload, "scratch_before")
        scratch_after = checksum_int(payload, "scratch_after")
        big_before = checksum_int(payload, "base_big")
        big_after = checksum_int(payload, "base_big_after")
        ext_before = checksum_int(payload, "scratch_ext_before")
        ext_after = checksum_int(payload, "scratch_ext_after")
        rss_before = checksum_int(payload, "rss_before_kb")
        rss_after = checksum_int(payload, "rss_after_kb")

        base_node_delta = (base_after - base_before
                           if base_after is not None and base_before is not None
                           else None)
        scratch_node_delta = (scratch_after - scratch_before
                              if scratch_after is not None
                              and scratch_before is not None else None)
        base_big_delta = (big_after - big_before
                          if big_after is not None and big_before is not None
                          else None)
        scratch_ext_delta = (ext_after - ext_before
                             if ext_after is not None
                             and ext_before is not None else None)
        rss_delta = (rss_after - rss_before
                     if rss_after is not None and rss_before is not None
                     else None)

        fail_reason = None
        if managed is None:
            status = "fail"
            fail_reason = "managed flag missing from params"
        elif managed:
            if base_big_delta is None:
                status = "fail"
                fail_reason = "base_big/base_big_after missing"
            elif base_big_delta != 0:
                status = "fail"
                fail_reason = f"base_big_delta={base_big_delta} != 0"
            else:
                status = "pass"
        else:
            status = "pass"

        detail = (f"lib={rec['lib']}; case={rec['case']}; source={rec['_source']}; "
                  f"managed={str(managed).lower() if managed is not None else 'n/a'}; "
                  f"vary={params.get('vary', 'n/a')}; calls={params.get('calls', 'n/a')}")
        if fail_reason:
            detail += "; " + fail_reason
        elif managed:
            detail += "; base_big_delta=0"
        else:
            detail += "; unmanaged (reported only)"
        rows.append({
            "op": op,
            "managed": "true" if managed is True else
                       ("false" if managed is False else "n/a"),
            "base_big_delta": fmt_delta(base_big_delta),
            "base_node_delta": fmt_delta(base_node_delta),
            "scratch_node_delta": fmt_delta(scratch_node_delta),
            "scratch_ext_delta": fmt_delta(scratch_ext_delta),
            "rss_delta_kb": fmt_delta(rss_delta),
            "status": status,
            "detail": detail,
            "_lib": rec["lib"],
            "_case": rec["case"],
            "_params_json": params_json(params),
            "_path": rel(rec["_path"], root),
        })
    return rows


def check_kernel(root: Path, results_dir: Path | None = None) -> dict[str, Any]:
    """Re-hash crates/** against the manifest of the run being scored.

    The manifest lives in the results directory of that run; the Phase 5A/5B
    directory is the fallback so older evidence still scores.
    """
    before = (results_dir / "kernel-hashes-before.txt") if results_dir else None
    if before is None or not before.is_file():
        before = root / "benchmarks/compare/results-p5ab/kernel-hashes-before.txt"
    if not before.is_file():
        return {"status": "missing", "edits": "missing",
                "detail": "kernel-hashes-before.txt absent"}
    expected: dict[str, str] = {}
    for raw in before.read_text(encoding="utf-8", errors="replace").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        match = re.match(r"^([0-9a-fA-F]{64})\s+(.+)$", line)
        if match:
            expected[match.group(2).strip()] = match.group(1).lower()
    if not expected:
        return {"status": "missing", "edits": "missing",
                "detail": "kernel-hashes-before.txt has no hash entries"}
    crates = root / "crates"
    if not crates.is_dir():
        return {"status": "missing", "edits": "missing",
                "detail": "crates/ directory absent"}
    actual: dict[str, str] = {}
    for path in sorted(crates.rglob("*")):
        if not path.is_file() or path.suffix not in {".rs", ".wgsl"}:
            continue
        relpath = path.relative_to(root).as_posix()
        try:
            actual[relpath] = hashlib.sha256(path.read_bytes()).hexdigest()
        except OSError:
            actual[relpath] = "<unreadable>"
    changed = sorted(p for p in expected.keys() & actual.keys()
                     if expected[p] != actual[p])
    removed = sorted(expected.keys() - actual.keys())
    added = sorted(actual.keys() - expected.keys())
    edits = len(changed) + len(removed) + len(added)
    detail = (f"checked={len(expected)} changed={len(changed)} "
              f"added={len(added)} removed={len(removed)}")
    if changed:
        detail += "; changed=" + ", ".join(changed[:5])
    if added:
        detail += "; added=" + ", ".join(added[:5])
    if removed:
        detail += "; removed=" + ", ".join(removed[:5])
    return {"status": "pass" if edits == 0 else "fail",
            "edits": edits, "checked": len(expected), "detail": detail,
            "changed": changed, "added": added, "removed": removed}


def load_drift(path: Path, root: Path) -> tuple[list[dict[str, Any]], list[str]]:
    rows: list[dict[str, Any]] = []
    errors: list[str] = []
    if not path.is_file():
        return rows, errors
    for lineno, raw in enumerate(
            path.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if "\t" in line:
            parts = line.split("\t")
        elif "," in line:
            parts = line.split(",")
        else:
            parts = re.split(r"\s+", line, maxsplit=2)
        label = parts[0].strip()
        ms = as_ms(parts[1].strip()) if len(parts) > 1 else None
        timestamp = parts[2].strip() if len(parts) > 2 else ""
        if ms is None:
            if rows == [] and label.lower() in {"label", "probe", "name"}:
                continue
            errors.append(f"{rel(path, root)}:{lineno}: no numeric ms")
            continue
        rows.append({"label": label, "ms": ms, "timestamp": timestamp,
                     "path": rel(path, root), "line": lineno})
    return rows, errors


def drift_summary(rows: list[dict[str, Any]]) -> dict[str, Any]:
    if not rows:
        return {"start": None, "mid": None, "end": None, "ratio": None,
                "start_label": None, "end_label": None}
    start_row = None
    end_row = None
    mid_row = None
    for row in rows:
        low = row["label"].lower()
        if start_row is None and re.search(r"(start|base|begin|early)", low):
            start_row = row
        if re.search(r"(end|final|late)", low):
            end_row = row
        if mid_row is None and re.search(r"(mid|middle)", low):
            mid_row = row
    if start_row is None:
        start_row = rows[0]
    if end_row is None:
        end_row = rows[-1]
    if mid_row is None and len(rows) >= 3:
        candidate = rows[len(rows) // 2]
        if candidate is not start_row and candidate is not end_row:
            mid_row = candidate
    ratio = None
    if len(rows) >= 2 and start_row is not None and end_row is not None \
            and start_row is not end_row and start_row["ms"] > 0:
        ratio = end_row["ms"] / start_row["ms"]
    return {"start": start_row, "mid": mid_row, "end": end_row,
            "ratio": ratio,
            "start_label": start_row["label"] if start_row else None,
            "end_label": end_row["label"] if end_row else None}


# ----------------------------------------------------------------------
# feature inventory
# ----------------------------------------------------------------------

def inventory_rows(root: Path, full_dir: Path, iso_dir: Path, mem_dir: Path,
                   p42_dir: Path, p42_iso_dir: Path,
                   counts: dict[str, int]) -> list[dict[str, str]]:
    def status_for_dir(path: Path, pattern: str,
                       recursive: bool = True) -> tuple[str, str]:
        if path.is_dir():
            files = sorted(path.rglob(pattern) if recursive
                           else path.glob(pattern))
        else:
            files = []
        if files:
            return ("found",
                    f"{len(files)} file(s): " +
                    ", ".join(rel(p, root) for p in files[:8]) +
                    (" ..." if len(files) > 8 else ""))
        return ("missing", f"no {pattern} files under {rel(path, root)}")

    rows: list[dict[str, str]] = []
    full_status, full_detail = status_for_dir(full_dir, "*.jsonl",
                                              recursive=False)
    rows.append({"path": rel(full_dir, root) + "/*.jsonl",
                 "status": full_status,
                 "detail": full_detail +
                           f"; records={counts.get('full_records', 0)}"})
    iso_status, iso_detail = status_for_dir(iso_dir, "*.jsonl")
    rows.append({"path": rel(iso_dir, root) + "/*.jsonl",
                 "status": iso_status,
                 "detail": iso_detail +
                           f"; records={counts.get('iso_records', 0)}"})
    mem_status, mem_detail = status_for_dir(mem_dir, "*.jsonl")
    time_files = sorted(mem_dir.rglob("*.time")) if mem_dir.is_dir() else []
    rows.append({"path": rel(mem_dir, root) + "/*.jsonl",
                 "status": mem_status,
                 "detail": mem_detail +
                           f"; records={counts.get('mem_records', 0)}"})
    rows.append({"path": rel(mem_dir, root) + "/*.time",
                 "status": "found" if time_files else "missing",
                 "detail": (f"{len(time_files)} file(s): " +
                            ", ".join(rel(p, root) for p in time_files[:8]))
                           if time_files else "no .time files"})
    for name in ("drift.tsv", "workspace.md", "verification.md"):
        path = full_dir / name
        rows.append({"path": rel(path, root),
                     "status": "found" if path.is_file() else "missing",
                     "detail": ("file present" if path.is_file()
                                else "file absent")})
    kernel_before = full_dir / "kernel-hashes-before.txt"
    rows.append({"path": rel(kernel_before, root),
                 "status": "found" if kernel_before.is_file() else "missing",
                 "detail": ("file present" if kernel_before.is_file()
                            else "file absent")})
    for tag in P42_TAGS:
        path = p42_dir / f"{tag}.jsonl"
        rows.append({"path": rel(path, root),
                     "status": "found" if path.is_file() else "missing",
                     "detail": ("file present" if path.is_file()
                                else "phase 4.2 baseline file absent")})
    for tag in ("zym", "zym-1t"):
        path = p42_iso_dir / f"{tag}.jsonl"
        rows.append({"path": rel(path, root),
                     "status": "found" if path.is_file() else "missing",
                     "detail": ("file present" if path.is_file()
                                else "phase 4.2 isolated baseline absent")})
    return rows


# ----------------------------------------------------------------------
# the scorecard
# ----------------------------------------------------------------------

def score(root: Path, full_dir: Path, iso_dir: Path) -> dict[str, Any]:
    mem_dir = full_dir / "memory"
    p42_dir = root / "benchmarks/compare/results-p42"
    p42_iso_dir = root / "benchmarks/compare/results-p42-isolated"

    full_paths = sorted(full_dir.glob("*.jsonl")) if full_dir.is_dir() else []
    iso_paths = sorted(iso_dir.rglob("*.jsonl")) if iso_dir.is_dir() else []
    mem_paths = sorted(mem_dir.rglob("*.jsonl")) if mem_dir.is_dir() else []
    p42_paths = sorted(p42_dir.glob("*.jsonl")) if p42_dir.is_dir() else []
    p42_iso_paths = (sorted(p42_iso_dir.glob("*.jsonl"))
                     if p42_iso_dir.is_dir() else [])

    full_records, full_errors = load_jsonl(full_paths, "full")
    iso_records, iso_errors = load_jsonl(iso_paths, "isolated")
    mem_records, mem_errors = load_jsonl(mem_paths, "memory")
    p42_records, p42_errors = load_jsonl(p42_paths, "p42-full")
    p42_iso_records, p42_iso_errors = load_jsonl(p42_iso_paths, "p42-isolated")
    load_errors = (full_errors + iso_errors + mem_errors + p42_errors
                   + p42_iso_errors)

    full_best, full_skipped = build_best(full_records)
    iso_best, iso_skipped = build_best(iso_records)
    iso_attempts = Counter(
        (rec["lib"], rec["case"], params_json(rec["params"]))
        for rec in iso_records)
    p42_full_best, _ = build_best(p42_records)
    p42_iso_best, _ = build_best(p42_iso_records)

    flags: dict[str, dict[str, str]] = {}

    def add_flag(flag_id: str, kind: str, detail: str) -> None:
        flag_id = safe_cell(flag_id).replace(" ", "-")
        if flag_id in flags:
            return
        flags[flag_id] = {"id": flag_id, "kind": kind,
                          "detail": safe_cell(detail)}

    # ---------- gates ----------
    gate_rows: list[list[str]] = []
    gate_statuses: list[str] = []
    for gate in GATES:
        gid = gate["id"]
        case = gate["case"]
        selector = gate["params"]
        zym_tag = gate["zym_tag"]
        ref_tag = gate["ref"]
        zym_entry, zym_matches = find_best(iso_best, zym_tag, case, selector)
        ref_entry = None
        ref_matches: list[dict[str, Any]] = []
        if ref_tag != "none":
            ref_entry, ref_matches = find_best(iso_best, ref_tag, case,
                                               selector)

        zym_ms = zym_entry["best"] if zym_entry else None
        ref_ms = ref_entry["best"] if ref_entry else None
        ratio = None
        if zym_ms is not None and ref_ms is not None and ref_ms > 0:
            ratio = zym_ms / ref_ms
        elif zym_ms is not None and ref_ms is not None and ref_ms <= 0:
            ratio = float("inf")

        notes: list[str] = []
        complete = zym_entry is not None
        if zym_entry is None:
            skip_reasons = selector_skips(iso_skipped, zym_tag, case, selector)
            notes.append(f"no isolated {zym_tag} record" +
                         (f" (skipped: {'; '.join(skip_reasons)})"
                          if skip_reasons else ""))
        elif zym_entry["runs"] < MIN_ISOLATED_RUNS:
            complete = False
            notes.append(f"{zym_tag} runs {zym_entry['runs']}/"
                         f"{MIN_ISOLATED_RUNS}")
        if ref_tag != "none":
            if ref_entry is None:
                complete = False
                skip_reasons = selector_skips(iso_skipped, ref_tag, case,
                                               selector)
                notes.append(f"no isolated {ref_tag} record" +
                             (f" (skipped: {'; '.join(skip_reasons)})"
                              if skip_reasons else ""))
            elif ref_entry["runs"] < MIN_ISOLATED_RUNS:
                complete = False
                notes.append(f"{ref_tag} runs {ref_entry['runs']}/"
                             f"{MIN_ISOLATED_RUNS}")
        if len(zym_matches) > 1:
            notes.append(f"selector matched {len(zym_matches)} {zym_tag} groups; "
                         "used the fastest")
        if len(ref_matches) > 1:
            notes.append(f"selector matched {len(ref_matches)} {ref_tag} groups; "
                         "used the fastest")

        status: str
        if not complete or zym_ms is None:
            status = "missing"
        elif gate["mode"] == "ratio":
            if ref_ms is None:
                status = "missing"
            elif ref_ms <= 0:
                status = "fail"
                notes.append("reference min_ms <= 0")
            else:
                status = "pass" if ratio is not None and \
                    ratio <= gate["target"] else "fail"
        else:
            status = "pass" if zym_ms <= gate["target"] else "fail"

        if status in {"pass", "fail"}:
            notes.insert(0, f"best-of-{zym_entry['runs']} isolated {zym_tag}"
                            if zym_entry else "missing zym")
            if ref_tag != "none" and ref_entry is not None:
                notes.insert(1, f"best-of-{ref_entry['runs']} {ref_tag}")
            if gate["mode"] == "absolute":
                if ref_tag == "none":
                    notes.append("absolute target; no reference")
                else:
                    notes.append("absolute target; ratio shown for context")

        target_text = (f"<={gate['target']:g}x" if gate["mode"] == "ratio"
                       else f"<={gate['target']:g}ms")
        gate_rows.append([
            "GATE", gid, case, params_json(selector), fmt_ms(zym_ms),
            ref_tag, fmt_ms(ref_ms), fmt_ratio(ratio), target_text, status,
            "; ".join(notes),
        ])
        gate_statuses.append(status)
        if status == "missing":
            add_flag(
                f"gate-evidence-{gid.lower()}", "health",
                f"{gid} {case} {params_json(selector)}: gate evidence missing; "
                + ("; ".join(notes) or "no measurement"))
        elif status == "fail":
            measured = (f"ratio={fmt_ratio(ratio)}" if gate["mode"] == "ratio"
                        else f"{fmt_ms(zym_ms)} ms")
            add_flag(
                f"gate-miss-{gid.lower()}", "gate_miss",
                f"{gid} {case} {params_json(selector)}: {measured} vs target "
                f"{gate['target']:g}"
                + (f" (ref {ref_tag}={fmt_ms(ref_ms)} ms)" if ref_ms is not None
                   else ""))

        # gate_regression: still passing, but worse than the Phase 4.2
        # isolated measurement (same tag), beyond the 15% noise band.
        if status == "pass":
            p42_zym_entry, _ = find_best(p42_iso_best, zym_tag, case, selector)
            baseline_metric = None
            baseline_source = ""
            if gate["mode"] == "ratio":
                p42_ref_entry = None
                if ref_tag != "none":
                    p42_ref_entry, _ = find_best(p42_iso_best, ref_tag, case,
                                                 selector)
                    if p42_ref_entry is None:
                        p42_ref_entry, _ = find_best(p42_full_best, ref_tag,
                                                     case, selector)
                        if p42_ref_entry is not None:
                            baseline_source = "p42 isolated zym + p42 full ref"
                if p42_zym_entry and p42_ref_entry and \
                        p42_ref_entry["best"] > 0:
                    baseline_metric = (p42_zym_entry["best"] /
                                       p42_ref_entry["best"])
                    baseline_source = baseline_source or \
                        "p42 isolated zym + p42 isolated ref"
            else:
                if p42_zym_entry:
                    baseline_metric = p42_zym_entry["best"]
                    baseline_source = "p42 isolated zym"
            current_metric = ratio if gate["mode"] == "ratio" else zym_ms
            if baseline_metric is not None and baseline_metric > 0 and \
                    current_metric is not None and \
                    current_metric > baseline_metric * REG_RATIO:
                add_flag(
                    f"gate-regression-{gid.lower()}", "gate_regression",
                    f"{gid} {case} {params_json(selector)}: current "
                    f"{'ratio ' + fmt_ratio(current_metric) if gate['mode'] == 'ratio' else fmt_ms(current_metric) + ' ms'}"
                    f" vs p42 {fmt_ratio(baseline_metric) if gate['mode'] == 'ratio' else fmt_ms(baseline_metric) + ' ms'}"
                    f" ({baseline_source}); >15% slower but still passing")

    gates_pass = sum(1 for s in gate_statuses if s == "pass")
    gates_fail = sum(1 for s in gate_statuses if s == "fail")
    gates_missing = sum(1 for s in gate_statuses if s == "missing")

    # ---------- full-suite CASE rows ----------
    case_rows: list[list[str]] = []
    case_flagged_keys: set[tuple[str, str, str]] = set()
    case_ratios: list[float] = []
    cases_new = 0
    cases_without_current = 0
    case_missing_current: list[tuple[str, str, str]] = []

    for tag in ("zym", "zym-1t"):
        cur = {key: entry for key, entry in full_best.items()
               if key[0] == tag}
        base = {key: entry for key, entry in p42_full_best.items()
                if key[0] == tag}
        for key in sorted(cur, key=lambda k: (k[1], k[2])):
            entry = cur[key]
            baseline = base.get(key)
            ratio = None
            if baseline is not None and baseline["best"] > 0:
                ratio = entry["best"] / baseline["best"]
                case_ratios.append(ratio)
            flagged = ratio is not None and ratio > REG_RATIO
            if baseline is None:
                cases_new += 1
            if flagged:
                case_flagged_keys.add((key[1], key[2], tag))
                add_flag(
                    f"case-regression-{slug(key[1])}-"
                    f"{params_slug(entry['params'])}-{slug(tag)}",
                    "case_regression",
                    f"full-suite {tag} {key[1]} {key[2]}: current="
                    f"{fmt_ms(entry['best'])} ms baseline="
                    f"{fmt_ms(baseline['best'])} ms ratio={fmt_ratio(ratio)} "
                    f"> {REG_RATIO:g}")
            case_rows.append([
                "CASE", key[1], key[2], fmt_ms(entry["best"]),
                fmt_ms(baseline["best"]) if baseline is not None else "n/a",
                fmt_ratio(ratio), "flag" if flagged else "ok", tag,
            ])
        for key in sorted(base):
            if key not in cur:
                cases_without_current += 1
                case_missing_current.append((tag, key[1], key[2]))
                case_rows.append([
                    "CASE", key[1], key[2], "missing",
                    fmt_ms(base[key]["best"]), "n/a", "ok", tag,
                ])

    # ---------- isolated MCASE rows ----------
    mcase_rows: list[list[str]] = []
    mcase_new = 0
    for tag in ("zym", "zym-1t"):
        cur = {key: entry for key, entry in iso_best.items()
               if key[0] == tag}
        base = {key: entry for key, entry in p42_iso_best.items()
                if key[0] == tag}
        for key in sorted(cur, key=lambda k: (k[1], k[2])):
            entry = cur[key]
            baseline = base.get(key)
            if baseline is None:
                mcase_new += 1
                continue
            ratio = None
            if baseline["best"] > 0:
                ratio = entry["best"] / baseline["best"]
                case_ratios.append(ratio)
            flagged = ratio is not None and ratio > REG_RATIO
            if flagged:
                case_flagged_keys.add((key[1], key[2], tag))
                add_flag(
                    f"mcase-regression-{slug(key[1])}-"
                    f"{params_slug(entry['params'])}-{slug(tag)}",
                    "case_regression",
                    f"isolated {tag} {key[1]} {key[2]}: current="
                    f"{fmt_ms(entry['best'])} ms (best of {entry['runs']}) "
                    f"baseline={fmt_ms(baseline['best'])} ms ratio="
                    f"{fmt_ratio(ratio)} > {REG_RATIO:g}")
            mcase_rows.append([
                "MCASE", key[1], key[2], fmt_ms(entry["best"]),
                fmt_ms(baseline["best"]), fmt_ratio(ratio),
                "flag" if flagged else "ok", tag,
            ])

    # ---------- memory ----------
    memory = scan_memory(root, mem_dir, mem_records)
    mem_rows = memory["rows"]

    # ---------- leak ----------
    leak_rows_raw = build_leak_rows(full_records, root)
    if not leak_rows_raw:
        leak_rows_raw = build_leak_rows(iso_records, root)
    leak_rows: list[list[str]] = []
    leak_fail_ids: dict[str, list[str]] = {}
    for row in leak_rows_raw:
        leak_rows.append([
            "LEAK", row["op"], row["managed"], row["base_big_delta"],
            row["base_node_delta"], row["scratch_node_delta"],
            row["scratch_ext_delta"], row["rss_delta_kb"], row["status"],
            row["detail"],
        ])
        if row["status"] == "fail":
            flag_id = (f"leak-{slug(row['_lib'])}-{slug(row['op'])}-"
                       f"{slug(row['managed'])}")
            leak_fail_ids.setdefault(flag_id, []).append(
                f"{row['_case']} {row['_params_json']} "
                f"(base_big_delta={row['base_big_delta']}, "
                f"rss_delta={row['rss_delta_kb']} kB)")
    for flag_id, details in leak_fail_ids.items():
        add_flag(flag_id, "leak", "; ".join(details))

    leak_fail = sum(1 for row in leak_rows_raw if row["status"] == "fail")
    leak_available = bool(leak_rows_raw)

    # ---------- checksums ----------
    # Primary pass: exactly verify_p5ab.py's grouping and semantics on the
    # full-suite directory, so the summary matches verification.md.
    checksum = verify_records(full_records)
    for error in full_errors:
        checksum["mismatches"].append({
            "case": "-", "params_json": "{}", "lib": "input",
            "detail": error, "keys": [error],
        })
        checksum["mismatch_count"] += 1
        checksum["mismatch_keys"] += 1

    # Secondary pass: same semantics over the isolated directory.  This is
    # not the report's verification.md scope, so it is reported separately
    # rather than mixed into the full-suite mismatch count.
    iso_checksum = verify_records(iso_records)
    for error in iso_errors:
        iso_checksum["mismatches"].append({
            "case": "-", "params_json": "{}", "lib": "input",
            "detail": error, "keys": [error],
        })
        iso_checksum["mismatch_count"] += 1
        iso_checksum["mismatch_keys"] += 1

    # maxres is a per-leg threshold over every leg in both directories.
    maxres_full = scan_maxres(full_records, "full")
    maxres_iso = scan_maxres(iso_records, "isolated")
    maxres_scan = {
        "payloads": maxres_full["payloads"] + maxres_iso["payloads"],
        "checked_legs": (maxres_full["checked_legs"]
                         + maxres_iso["checked_legs"]),
        "violations": (maxres_full["violations"]
                       + maxres_iso["violations"]),
    }

    for mismatch in checksum["mismatches"]:
        keys = mismatch["keys"]
        shown = "; ".join(keys[:3])
        if len(keys) > 3:
            shown += f"; ... (+{len(keys) - 3} keys)"
        add_flag(
            f"checksum-{slug(mismatch['case'])}-"
            f"{params_slug(json.loads(mismatch['params_json']))}-"
            f"{slug(mismatch['lib'])}",
            "checksum_mismatch",
            f"{mismatch['case']} {mismatch['params_json']} "
            f"leg={mismatch['lib']}@full: {shown}")
    for group in checksum["unverified"]:
        add_flag(
            f"checksum-unverified-{slug(group['case'])}-"
            f"{params_slug(json.loads(group['params_json']))}",
            "health",
            f"{group['case']} {group['params_json']}: UNVERIFIED - "
            f"{group['reason']} (legs: {', '.join(group['legs']) or 'none'})")
    if iso_checksum["mismatch_count"]:
        shown = "; ".join(
            f"{row['case']} {row['params_json']} [{row['lib']}]"
            for row in iso_checksum["mismatches"][:5])
        add_flag(
            "isolated-checksum-mismatches", "checksum_mismatch",
            f"isolated legs: {iso_checksum['mismatch_count']} mismatch(es) "
            f"over {iso_checksum['groups']} groups; {shown}")
    full_mismatch_legs = {(row["case"], row["params_json"], row["lib"])
                          for row in checksum["mismatches"]}
    for violation in maxres_scan["violations"]:
        if violation["source"] == "full" and (
                violation["case"], violation["params_json"],
                violation["lib"]) in full_mismatch_legs:
            # Already reported as a checksum_mismatch flag for the full leg.
            continue
        max_value = (f"{violation['max']:.6e}"
                     if violation["max"] is not None
                     else violation["raw"])
        add_flag(
            f"maxres-{slug(violation['case'])}-"
            f"{params_slug(json.loads(violation['params_json']))}-"
            f"{slug(violation['lib'])}-{slug(violation['source'])}",
            "checksum_mismatch",
            f"{violation['case']} {violation['params_json']} "
            f"leg={violation['lib']}@{violation['source']}: "
            f"maxres={max_value} >= "
            f"{fmt_limit(violation.get('limit', MAXRES_DEFAULT_LIMIT))} "
            f"({violation['runs']} run(s))")

    # ---------- health ----------
    health_rows: list[list[str]] = []

    def add_health(check: str, status: str, detail: str,
                   emit_flag: bool = True) -> None:
        health_rows.append(["HEALTH", check, status, detail])
        # A fail that already has a dedicated FLAG kind (leak, memory,
        # checksum_mismatch) is not duplicated as a health flag; a missing
        # check always gets one because nothing else records the gap.
        if status == "missing" or (status == "fail" and emit_flag):
            add_flag(f"health-{check}", "health", f"{check}: {status} - {detail}")

    # 1. Phase 4.2 baselines.
    required_p42 = [p42_dir / f"{tag}.jsonl" for tag in P42_TAGS]
    required_p42 += [p42_iso_dir / "zym.jsonl", p42_iso_dir / "zym-1t.jsonl"]
    p42_missing = [rel(p, root) for p in required_p42 if not p.is_file()]
    p42_empty = [rel(p, root) for p in required_p42
                 if p.is_file() and not any(
                     line.strip().startswith("{")
                     for line in p.read_text(encoding="utf-8",
                                             errors="replace").splitlines())]
    if p42_missing or p42_empty:
        detail = "missing=" + (", ".join(p42_missing) or "none")
        if p42_empty:
            detail += "; empty=" + ", ".join(p42_empty)
        add_health("baseline_p42", "missing", detail)
    else:
        add_health("baseline_p42", "pass",
                   f"{len(required_p42)} baseline files present")

    # 1b. Every Phase 4.2 full-suite case for the measured tags should still
    # be present; a removed case is a coverage gap, not a silent omission.
    if not full_best:
        add_health("case_coverage", "missing",
                   "no full-suite timing records")
    elif case_missing_current:
        examples = ", ".join(
            f"{tag}/{case}/{pj}"
            for tag, case, pj in sorted(case_missing_current)[:8])
        add_health(
            "case_coverage", "missing",
            f"{len(case_missing_current)} Phase 4.2 "
            f"(tag,case,params) group(s) absent from the current full suite; "
            f"{examples}")
    else:
        add_health(
            "case_coverage", "pass",
            "every Phase 4.2 full-suite case for zym/zym-1t is present")

    # 2. Checksum verification (full suite is the verification.md scope).
    if checksum["payload_records"] == 0:
        add_health("checksum_verification", "missing",
                   "no checksum-bearing records in the full-suite evidence")
    else:
        status = "fail" if checksum["mismatch_count"] else (
            "missing" if checksum["unverified_count"] else "pass")
        detail = (f"records={checksum['records']} groups={checksum['groups']} "
                  f"mismatches={checksum['mismatch_count']} "
                  f"mismatch_keys={checksum['mismatch_keys']} "
                  f"unverified={checksum['unverified_count']} "
                  f"skipped={len(checksum['skipped'])} "
                  + (f"isolated_mismatches={iso_checksum['mismatch_count']}"
                     if iso_checksum["payload_records"]
                     else "isolated=missing"))
        add_health("checksum_verification", status, detail,
                   emit_flag=False)

    # 2b. Isolated-directory checksums (same semantics, last run wins).
    if iso_checksum["payload_records"] == 0:
        add_health("isolated_checksum_verification", "missing",
                   "no checksum-bearing isolated records")
    else:
        iso_status = "fail" if iso_checksum["mismatch_count"] else (
            "missing" if iso_checksum["unverified_count"] else "pass")
        add_health(
            "isolated_checksum_verification", iso_status,
            f"records={iso_checksum['records']} "
            f"groups={iso_checksum['groups']} "
            f"mismatches={iso_checksum['mismatch_count']} "
            f"unverified={iso_checksum['unverified_count']} "
            f"skipped={len(iso_checksum['skipped'])}; last run per tag wins",
            emit_flag=False)

    # 3. Drift evidence.
    drift_rows_raw, drift_errors = load_drift(full_dir / "drift.tsv", root)
    drift = drift_summary(drift_rows_raw)
    if drift_rows_raw:
        detail = (f"rows={len(drift_rows_raw)} start="
                  f"{fmt_ms(drift['start']['ms']) if drift['start'] else 'n/a'} "
                  f"end="
                  f"{fmt_ms(drift['end']['ms']) if drift['end'] else 'n/a'}")
        if len(drift_rows_raw) < 2:
            detail += "; single probe (start=end; mid/end not measured)"
        add_health("drift_evidence", "pass", detail)
    else:
        add_health("drift_evidence", "missing",
                   "results-p5ab/drift.tsv absent or empty"
                   + (f"; errors={len(drift_errors)}" if drift_errors else ""))

    # 4. Parse errors.
    if load_errors or drift_errors:
        sample = "; ".join((load_errors + drift_errors)[:3])
        add_health("evidence_parse", "fail",
                   f"errors={len(load_errors) + len(drift_errors)}; {sample}")
    else:
        add_health("evidence_parse", "pass", "no malformed JSONL/TSV rows")

    # 5. Isolated run coverage. Count every fresh-process attempt (including
    # a record the library legitimately skipped) separately from the number
    # of successful measurements used by a gate.
    attempt_runs = list(iso_attempts.values())
    measured_runs = [entry["runs"] for entry in iso_best.values()]
    short = [(key, count) for key, count in iso_attempts.items()
             if count < MIN_ISOLATED_RUNS]
    gate_sides: dict[tuple[str, str, str], int] = {}
    for gate in GATES:
        sides = [(gate["zym_tag"], gate["case"], gate["params"])]
        if gate["ref"] != "none":
            sides.append((gate["ref"], gate["case"], gate["params"]))
        for tag, case, selector in sides:
            side_key = (tag, case, params_json(selector))
            if side_key in gate_sides:
                continue
            entry, _ = find_best(iso_best, tag, case, selector)
            gate_sides[side_key] = entry["runs"] if entry else 0
    gate_covered = sum(1 for runs in gate_sides.values()
                       if runs >= MIN_ISOLATED_RUNS)
    coverage_text = (f"attempt_groups={len(iso_attempts)} "
                     f"measured_groups={len(iso_best)} "
                     f"gate_sides={gate_covered}/{len(gate_sides)} "
                     f"with >= {MIN_ISOLATED_RUNS} measured runs")
    if not iso_attempts:
        add_health("isolated_run_coverage", "missing",
                   "no isolated timing records; " + coverage_text)
    elif short:
        examples = ", ".join(
            f"{lib}/{case}/{pj} ({count})"
            for (lib, case, pj), count in sorted(short)[:5])
        add_health(
            "isolated_run_coverage", "missing",
            f"min_attempts={min(attempt_runs)} "
            f"max_attempts={max(attempt_runs)} "
            f"below_{MIN_ISOLATED_RUNS}={len(short)}; "
            f"{coverage_text}; {examples}")
    elif gate_covered < len(gate_sides):
        missing_sides = ", ".join(
            f"{tag}/{case}/{pj}" for (tag, case, pj), runs
            in sorted(gate_sides.items()) if runs < MIN_ISOLATED_RUNS)[:400]
        add_health("isolated_run_coverage", "missing",
                   f"{coverage_text}; missing successful gate side(s): "
                   f"{missing_sides}")
    else:
        add_health(
            "isolated_run_coverage", "pass",
            f"min_attempts={min(attempt_runs)} "
            f"max_attempts={max(attempt_runs)}; {coverage_text}")

    # 6. Kernel integrity.
    kernel = check_kernel(root, full_dir)
    add_health("kernel_integrity", kernel["status"], kernel["detail"])

    # 7. Leak audit.
    if not leak_available:
        add_health("leak_audit", "missing",
                   "no audit_rules_leak/audit_algebra_leak records")
    elif leak_fail:
        add_health(
            "leak_audit", "fail",
            f"rows={len(leak_rows_raw)} fails={leak_fail} "
            "(managed base_big_delta must be 0)", emit_flag=False)
    else:
        add_health(
            "leak_audit", "pass",
            f"rows={len(leak_rows_raw)} managed="
            f"{sum(1 for r in leak_rows_raw if r['managed'] == 'true')} "
            "all managed base_big_delta=0")

    # 8. maxres threshold (every leg in both evidence directories).
    if maxres_scan["checked_legs"] == 0:
        add_health("maxres_threshold", "missing",
                   "no maxres keys in the checksum evidence")
    elif maxres_scan["violations"]:
        add_health(
            "maxres_threshold", "fail",
            f"checked_legs={maxres_scan['checked_legs']} "
            f"violations={len(maxres_scan['violations'])} "
            f"limits={MAXRES_POLICY}", emit_flag=False)
    else:
        add_health(
            "maxres_threshold", "pass",
            f"checked_legs={maxres_scan['checked_legs']} "
            f"all within per-case limits ({MAXRES_POLICY})")

    # 9/10. Memory.
    if mem_rows:
        add_health(
            "memory_evidence", "pass",
            f"time_files={len(memory['time_files'])} "
            f"jsonl_files={len(memory['jsonl_files'])} rows={len(mem_rows)}")
    else:
        add_health("memory_evidence", "missing",
                   "no memory/*.jsonl or memory/*.time files")
    if not memory["limited"]:
        add_health(
            "memory_fateman_zp", "missing",
            "no /usr/bin/time -v evidence for fateman_zp "
            f"(limit {FATEMAN_ZP_MEM_LIMIT_MB:g} MB)")
    elif memory["limited_fail"]:
        detail = "; ".join(
            f"{row['_path']}: peak={row['peak_mb']} MB > "
            f"{FATEMAN_ZP_MEM_LIMIT_MB:g} MB"
            for row in memory["limited_fail"])
        add_health("memory_fateman_zp", "fail", detail, emit_flag=False)
    elif memory["limited_unknown"]:
        add_health(
            "memory_fateman_zp", "missing",
            "fateman_zp .time evidence has no Maximum resident set size line")
    else:
        peaks = ", ".join(f"{row['peak_mb']} MB" for row in memory["limited"])
        add_health(
            "memory_fateman_zp", "pass",
            f"peaks={peaks} limit={FATEMAN_ZP_MEM_LIMIT_MB:g} MB")

    for case_rows_fail in [memory["limited_fail"]]:
        if case_rows_fail:
            details = "; ".join(
                f"{row['_path']}: peak={row['peak_mb']} MB > limit "
                f"{FATEMAN_ZP_MEM_LIMIT_MB:g} MB" for row in case_rows_fail)
            add_flag("memory-fateman-zp", "memory", details)

    # 11. verify_p5ab.py report cross-check.
    verification_path = full_dir / "verification.md"
    if not verification_path.is_file():
        add_health("verification_md", "missing",
                   "results-p5ab/verification.md absent")
    else:
        text = verification_path.read_text(encoding="utf-8",
                                           errors="replace")
        summary_match = re.search(
            r"SUMMARY\s+records=(\d+)\s+groups=(\d+)\s+"
            r"mismatches=(\d+)\s+unverified_groups=(\d+)", text)
        if summary_match:
            rep_records, rep_groups, rep_mismatches, rep_unverified = (
                int(value) for value in summary_match.groups())
        else:
            rep_mismatches_match = re.search(r"mismatches\s*:\s*(\d+)",
                                             text, re.I)
            rep_records_match = re.search(r"Raw records\s*:\s*(\d+)",
                                          text, re.I)
            rep_groups_match = re.search(r"groups\s*:\s*(\d+)", text, re.I)
            rep_unverified_match = re.search(
                r"unverified groups\s*:\s*(\d+)", text, re.I)
            if rep_mismatches_match is None:
                rep_records = rep_groups = rep_mismatches = rep_unverified = None
            else:
                rep_records = (int(rep_records_match.group(1))
                               if rep_records_match else None)
                rep_groups = (int(rep_groups_match.group(1))
                              if rep_groups_match else None)
                rep_mismatches = int(rep_mismatches_match.group(1))
                rep_unverified = (int(rep_unverified_match.group(1))
                                  if rep_unverified_match else None)
        if rep_mismatches is None:
            add_health("verification_md", "missing",
                       "no SUMMARY line or 'mismatches: N' header in "
                       "verification.md")
        else:
            detail = (f"reported_records={rep_records} "
                      f"reported_groups={rep_groups} "
                      f"reported_mismatches={rep_mismatches} "
                      f"reported_unverified={rep_unverified} "
                      f"computed_records={checksum['records']} "
                      f"computed_groups={checksum['groups']} "
                      f"computed_mismatches={checksum['mismatch_count']} "
                      f"computed_unverified={checksum['unverified_count']}")
            if checksum["records"] == 0:
                add_health("verification_md", "missing",
                           detail + "; no full-suite checksum evidence to "
                           "confirm the report")
            elif (rep_records, rep_groups, rep_mismatches,
                  rep_unverified) == (
                      checksum["records"], checksum["groups"],
                      checksum["mismatch_count"],
                      checksum["unverified_count"]):
                add_health("verification_md", "pass", detail)
            else:
                add_health("verification_md", "fail", detail)

    # 12. Workspace checks (and version/thread extraction).
    workspace_path = full_dir / "workspace.md"
    versions: dict[str, str] = {}
    threads: dict[str, str] = {}
    version_sources: list[str] = []
    workspace_text = ""
    if workspace_path.is_file():
        workspace_text = workspace_path.read_text(encoding="utf-8",
                                                  errors="replace")
        before = (len(versions), len(threads))
        parse_versions(workspace_text, versions)
        parse_prose_versions(workspace_text, versions)
        parse_threads(workspace_text, threads)
        if (len(versions), len(threads)) != before:
            version_sources.append(rel(workspace_path, root))
    if verification_path.is_file():
        verification_text = verification_path.read_text(encoding="utf-8",
                                                        errors="replace")
        before = (len(versions), len(threads))
        parse_prose_versions(verification_text, versions)
        parse_threads(verification_text, threads)
        if (len(versions), len(threads)) != before:
            version_sources.append(rel(verification_path, root))
    env_path = full_dir / "env.txt"
    if env_path.is_file():
        env_text = env_path.read_text(encoding="utf-8", errors="replace")
        before = (len(versions), len(threads))
        parse_versions(env_text, versions)
        parse_prose_versions(env_text, versions)
        parse_threads(env_text, threads)
        if (len(versions), len(threads)) != before:
            version_sources.append(rel(env_path, root))

    if workspace_path.is_file():
        parsed_checks = parse_md_checks(workspace_text)
        if parsed_checks:
            add_health("workspace_md", "pass",
                       f"{rel(workspace_path, root)}: "
                       f"{len(parsed_checks)} status row(s)")
            used: Counter[str] = Counter()
            for check in parsed_checks:
                base = slug(check["name"])
                used[base] += 1
                name = base if used[base] == 1 else f"{base}-{used[base]}"
                add_health(name, check["status"],
                           f"{check['name']}: {check['detail']}")
        else:
            add_health(
                "workspace_md", "missing",
                f"{rel(workspace_path, root)} present but no status rows "
                "recognised")
    else:
        add_health("workspace_md", "missing",
                   "results-p5ab/workspace.md absent")

    # Record-level thread counts, if the harness emits them.
    for rec in full_records + iso_records:
        for key in ("threads", "rayon_threads"):
            value = rec.get(key)
            if isinstance(value, int):
                threads.setdefault(f"threads_{rec['lib']}", str(value))

    # ---------- drift rows ----------
    drift_table: list[list[str]] = []
    for row in drift_rows_raw:
        drift_table.append(["DRIFT", row["label"], fmt_ms(row["ms"])])
    if drift["ratio"] is not None and drift["ratio"] >= DRIFT_FLAG_RATIO:
        add_flag(
            "drift-end-over-start", "drift",
            f"end/start={fmt_ratio(drift['ratio'])} "
            f"(start={drift['start_label']} "
            f"{fmt_ms(drift['start']['ms'])} ms, end={drift['end_label']} "
            f"{fmt_ms(drift['end']['ms'])} ms) >= {DRIFT_FLAG_RATIO:g}; "
            "absolute-gate timings may be throttled")

    # ---------- meta ----------
    tag_counts = Counter(rec["lib"] for rec in full_records)
    iso_tag_counts = Counter(rec["lib"] for rec in iso_records)
    meta: list[tuple[str, str]] = []

    def add_meta(key: str, value: Any) -> None:
        meta.append((key, safe_cell(value)))

    found_versions = sorted(versions.items())
    if found_versions:
        add_meta("versions", "present")
        for name, value in found_versions:
            add_meta(f"version_{name}", value)
    else:
        add_meta("versions", "missing")
    ref_names = ["flint", "sympy", "symengine", "numpy", "gmpy2",
                 "symbolica"]
    recorded_refs = [f"{name}={versions[name]}" for name in ref_names
                     if name in versions]
    add_meta("reference_versions",
             ", ".join(recorded_refs) if recorded_refs
             else "missing (not recorded in workspace.md)")
    missing_refs = [name for name in ref_names if name not in versions]
    add_meta("reference_versions_missing",
             ", ".join(missing_refs) if missing_refs else "none")
    add_meta("version_source",
             ", ".join(sorted(set(version_sources))) if found_versions
             else "missing")

    add_meta("full_suite_records", len(full_records))
    for tag in TAG_ORDER:
        add_meta(f"full_suite_records_{tag}", tag_counts.get(tag, 0))
    for tag in sorted(set(tag_counts) - set(TAG_ORDER)):
        add_meta(f"full_suite_records_{tag}", tag_counts[tag])
    add_meta("full_suite_skipped_records",
             sum(1 for rec in full_records if skipped_reason(rec) is not None))
    add_meta("isolated_records", len(iso_records))
    for tag in TAG_ORDER:
        add_meta(f"isolated_records_{tag}", iso_tag_counts.get(tag, 0))
    for tag in sorted(set(iso_tag_counts) - set(TAG_ORDER)):
        add_meta(f"isolated_records_{tag}", iso_tag_counts[tag])
    add_meta("isolated_skipped_records",
             sum(1 for rec in iso_records if skipped_reason(rec) is not None))
    add_meta("memory_jsonl_records", len(mem_records))
    add_meta("memory_time_files", len(memory["time_files"]))
    add_meta("drift_rows", len(drift_rows_raw))
    add_meta("p42_full_suite_records", len(p42_records))
    add_meta("p42_isolated_records", len(p42_iso_records))
    add_meta("p42_baseline_files_present",
             len(required_p42) - len(p42_missing))

    add_meta("checksum_records", checksum["records"])
    add_meta("checksum_payload_records", checksum["payload_records"])
    add_meta("checksum_groups", checksum["groups"])
    add_meta("checksum_mismatch_legs", checksum["mismatch_count"])
    add_meta("checksum_mismatch_keys", checksum["mismatch_keys"])
    add_meta("checksum_unverified_groups", checksum["unverified_count"])
    add_meta("checksum_skipped_records", len(checksum["skipped"]))
    add_meta("checksum_informational_diffs", len(checksum["info_diffs"]))
    add_meta("checksum_unclassified_keys",
             ", ".join(checksum["unclassified_keys"])
             if checksum["unclassified_keys"] else "none")
    add_meta("isolated_checksum_records", iso_checksum["records"])
    add_meta("isolated_checksum_groups", iso_checksum["groups"])
    add_meta("isolated_checksum_mismatches", iso_checksum["mismatch_count"])
    add_meta("isolated_checksum_unverified_groups",
             iso_checksum["unverified_count"])
    add_meta("memory_checksums_not_cross_verified", len(mem_records))
    add_meta("maxres_checked_legs", maxres_scan["checked_legs"])
    add_meta("maxres_violations", len(maxres_scan["violations"]))
    add_meta("maxres_limits", MAXRES_POLICY)
    add_meta("spec_defect_maxres", SPEC_DEFECT_MAXRES)
    add_meta("isolated_groups", len(iso_attempts))
    add_meta("isolated_measured_groups", len(iso_best))
    add_meta("isolated_groups_below_5", len(short))
    add_meta("case_rows", len(case_rows))
    add_meta("cases_new_without_baseline", cases_new)
    add_meta("cases_without_current", cases_without_current)
    add_meta("mcase_rows", len(mcase_rows))
    add_meta("mcase_new_without_baseline", mcase_new)
    add_meta("leak_rows", len(leak_rows_raw))
    add_meta("kernel_files_checked", kernel.get("checked", "missing"))
    add_meta("kernel_edits", kernel["edits"])

    add_meta("logical_cores", threads.get("logical_cores",
                                          threads.get("nproc", "missing")))
    add_meta("threads_zym",
             threads.get("threads_zym", "host default (count not recorded)"))
    add_meta("threads_zym-1t",
             threads.get("threads_zym-1t",
                         "1 (tag contract: RAYON_NUM_THREADS=1)"))
    add_meta("threads_source",
             "records" if any(k.startswith("threads_") and k != "threads_source"
                              for k in threads)
             else "tag contract only")

    add_meta("drift_start_ms",
             fmt_ms(drift["start"]["ms"]) if drift["start"] else "missing")
    add_meta("drift_mid_ms",
             fmt_ms(drift["mid"]["ms"]) if drift["mid"] else "missing")
    add_meta("drift_end_ms",
             fmt_ms(drift["end"]["ms"]) if drift["end"] else "missing")
    add_meta("drift_ratio_end_over_start", fmt_ratio(drift["ratio"]))

    # ---------- summary ----------
    max_regression = max(case_ratios) if case_ratios else None
    leaks_summary = leak_fail if leak_available else "missing"
    summary_pairs = [
        ("gates_pass", gates_pass),
        ("gates_total", len(GATES)),
        ("gates_fail", gates_fail),
        ("gates_missing", gates_missing),
        ("mismatches", checksum["mismatch_count"]),
        ("unverified_groups", checksum["unverified_count"]),
        ("cases_flagged", len(case_flagged_keys)),
        ("max_regression_ratio", fmt_ratio(max_regression)),
        ("drift_ratio_end_over_start", fmt_ratio(drift["ratio"])),
        ("leaks", leaks_summary),
        ("kernel_edits", kernel["edits"]),
        ("memory_pass", memory["memory_pass"]),
    ]

    health_fail = any(row[2] == "fail" for row in health_rows)
    health_missing = any(row[2] == "missing" for row in health_rows)
    unverified = checksum["unverified_count"]
    if gates_fail or health_fail:
        verdict = "FAIL"
    elif gates_missing or health_missing or unverified:
        verdict = "INCOMPLETE"
    else:
        verdict = "PASS"
    summary_pairs.append(("verdict", verdict))

    # ---------- evidence inventory ----------
    inventory = inventory_rows(
        root, full_dir, iso_dir, mem_dir, p42_dir, p42_iso_dir,
        {"full_records": len(full_records), "iso_records": len(iso_records),
         "mem_records": len(mem_records)})
    inventory_present = sum(1 for row in inventory
                            if row["status"] == "found")
    inventory_missing = sum(1 for row in inventory
                            if row["status"] == "missing")

    # ---------- assemble TSV ----------
    tsv_rows: list[list[Any]] = []
    for key, value in meta:
        tsv_rows.append(["META", key, value])
    tsv_rows.extend(gate_rows)
    tsv_rows.extend(case_rows)
    tsv_rows.extend(mcase_rows)
    tsv_rows.extend(mem_rows_to_tsv(mem_rows))
    tsv_rows.extend(leak_rows)
    tsv_rows.extend(health_rows)
    tsv_rows.extend(drift_table)
    for flag in sorted(flags.values(),
                       key=lambda f: (FLAG_KIND_ORDER.index(f["kind"])
                                      if f["kind"] in FLAG_KIND_ORDER else 99,
                                      f["id"])):
        tsv_rows.append(["FLAG", flag["id"], flag["kind"], flag["detail"]])
    for key, value in summary_pairs:
        tsv_rows.append(["SUMMARY", key, value])

    return {
        "meta": meta,
        "gate_rows": gate_rows,
        "case_rows": case_rows,
        "mcase_rows": mcase_rows,
        "mem_rows": mem_rows,
        "leak_rows": leak_rows,
        "health_rows": health_rows,
        "drift_rows": drift_table,
        "flags": sorted(flags.values(),
                        key=lambda f: (FLAG_KIND_ORDER.index(f["kind"])
                                       if f["kind"] in FLAG_KIND_ORDER else 99,
                                       f["id"])),
        "summary": summary_pairs,
        "tsv_rows": tsv_rows,
        "verdict": verdict,
        "checksum": checksum,
        "iso_checksum": iso_checksum,
        "maxres_scan": maxres_scan,
        "drift": drift,
        "kernel": kernel,
        "memory": memory,
        "inventory": inventory,
        "inventory_present": inventory_present,
        "inventory_missing": inventory_missing,
        "gates_pass": gates_pass,
        "gates_fail": gates_fail,
        "gates_missing": gates_missing,
        "max_regression": max_regression,
        "versions": versions,
        "threads": threads,
        "root": root,
        "out_dir": full_dir,
    }


def mem_rows_to_tsv(mem_rows: list[dict[str, Any]]) -> list[list[str]]:
    rows: list[list[str]] = []
    for row in mem_rows:
        rows.append(["MEM", row["case"], row["peak_mb"], row["limit_mb"],
                     row["status"], row["detail"]])
    return rows


# ----------------------------------------------------------------------
# renderers
# ----------------------------------------------------------------------

def render_tsv(rows: Iterable[Iterable[Any]]) -> str:
    return "".join("\t".join(safe_cell(cell) for cell in row) + "\n"
                   for row in rows)


def render_markdown(result: dict[str, Any]) -> str:
    verdict = result["verdict"]
    out: list[str] = []
    out.append(f"# Verdict: {verdict}")
    out.append("")
    if verdict == "PASS":
        out.append("All 18 gates pass, checksums verify, and no health check "
                   "fails. Case regressions above the 15% band are listed as "
                   "flags but do not change the verdict.")
    elif verdict == "FAIL":
        out.append("At least one gate or hard health check failed. See the "
                   "Flags table and the gate rows for the measured values. "
                   f"Gates: {result['gates_pass']}/{len(GATES)} pass, "
                   f"{result['gates_fail']} fail, "
                   f"{result['gates_missing']} missing.")
    else:
        out.append("The scorecard is incomplete: required evidence is absent, "
                   "fewer than five isolated runs were available, or a "
                   "checksum group has no reference leg. Missing values are "
                   "never treated as passing.")
    out.append("")
    out.append(f"Produced by `benchmarks/compare/score_p5ab.py` from "
               f"`{result['root'].as_posix()}`. Gate isolation: best of the "
               f"five fresh-process isolated runs per tag; regression rows "
               f"compare like with like (full suite vs Phase 4.2 full suite, "
               f"isolated vs Phase 4.2 isolated).")
    out.append("")

    out.append("## Summary")
    out.append("")
    out.append(md_table(["key", "value"], result["summary"]))
    out.append("")

    out.append("## Metadata")
    out.append("")
    out.append(md_table(["key", "value"], result["meta"]))
    out.append("")

    out.append("## Gates")
    out.append("")
    out.append(md_table(
        ["gate", "case", "params", "zym_ms", "ref", "ref_ms", "ratio",
         "target", "status", "note"],
        [[row[1], row[2], f"`{row[3]}`", row[4], row[5], row[6], row[7],
          row[8], row[9], row[10]] for row in result["gate_rows"]]))
    out.append("")

    out.append("## Case timing: full suite vs Phase 4.2")
    out.append("")
    if result["case_rows"]:
        out.append(md_table(
            ["case", "params", "current_ms", "baseline_ms", "ratio", "flag",
             "tag"],
            [[row[1], f"`{row[2]}`", row[3], row[4], row[5], row[6],
              row[7]] for row in result["case_rows"]]))
    else:
        out.append("No current full-suite records were available.")
    out.append("")

    out.append("## Case timing: isolated vs Phase 4.2 isolated")
    out.append("")
    if result["mcase_rows"]:
        out.append(md_table(
            ["case", "params", "current_best_ms", "baseline_best_ms", "ratio",
             "flag", "tag"],
            [[row[1], f"`{row[2]}`", row[3], row[4], row[5], row[6],
              row[7]] for row in result["mcase_rows"]]))
    else:
        out.append("No isolated records matched a Phase 4.2 isolated record.")
    out.append("")

    out.append("## Memory (/usr/bin/time -v peak RSS)")
    out.append("")
    if result["mem_rows"]:
        out.append(md_table(
            ["case", "peak_rss_mb", "limit_mb", "status", "detail"],
            [[row["case"], row["peak_mb"], row["limit_mb"], row["status"],
              row["detail"]] for row in result["mem_rows"]]))
    else:
        out.append("No memory evidence was available.")
    out.append("")

    out.append("## Leak audit")
    out.append("")
    if result["leak_rows"]:
        out.append(md_table(
            ["op", "managed", "base_big_delta", "base_node_delta",
             "scratch_node_delta", "scratch_ext_delta", "rss_delta_kb",
             "status", "detail"],
            [[row[1], row[2], row[3], row[4], row[5], row[6], row[7],
              row[8], row[9]] for row in result["leak_rows"]]))
    else:
        out.append("No audit_rules_leak/audit_algebra_leak/"
                   "audit_calculus_leak/audit_groebner_linalg_leak records were available.")
    out.append("")

    out.append("## Health")
    out.append("")
    out.append(md_table(
        ["check", "status", "detail"],
        [[row[1], row[2], row[3]] for row in result["health_rows"]]))
    out.append("")

    out.append("## Drift")
    out.append("")
    if result["drift_rows"]:
        out.append(md_table(["label", "ms"],
                            [[row[1], row[2]] for row in result["drift_rows"]]))
        drift = result["drift"]
        out.append("")
        out.append(f"end/start = {fmt_ratio(drift['ratio'])} "
                   f"(start={drift['start_label'] or 'n/a'}, "
                   f"end={drift['end_label'] or 'n/a'})")
    else:
        out.append("No drift.tsv evidence was available.")
    out.append("")

    out.append("## Flags")
    out.append("")
    if result["flags"]:
        out.append(md_table(["id", "kind", "detail"],
                            [[f["id"], f["kind"], f["detail"]]
                             for f in result["flags"]]))
    else:
        out.append("No flags.")
    out.append("")

    checksum = result["checksum"]
    out.append("## Skipped checksum records")
    out.append("")
    if checksum["skipped"]:
        out.append(md_table(
            ["case", "params", "lib", "reason"],
            [[row["case"], f"`{row['params_json']}`", row["lib"],
              row["reason"]] for row in checksum["skipped"]]))
    else:
        out.append("None.")
    out.append("")

    out.append("## Unverified checksum groups")
    out.append("")
    if checksum["unverified"]:
        out.append(md_table(
            ["case", "params", "reason", "legs"],
            [[row["case"], f"`{row['params_json']}`", row["reason"],
              ", ".join(row["legs"])] for row in checksum["unverified"]]))
    else:
        out.append("None.")
    out.append("")

    iso_checksum = result["iso_checksum"]
    out.append("## Isolated-directory checksum verification")
    out.append("")
    out.append("The full-suite pass above is the `verification.md` scope. "
               "The same semantics are applied independently to the isolated "
               "directory, where the last run for each tag wins.")
    out.append("")
    if iso_checksum["records"] == 0:
        out.append("No isolated checksum evidence was available.")
    else:
        out.append(md_table(
            ["records", "groups", "mismatches", "unverified", "skipped"],
            [[iso_checksum["records"], iso_checksum["groups"],
              iso_checksum["mismatch_count"],
              iso_checksum["unverified_count"],
              len(iso_checksum["skipped"])]]))
    if iso_checksum["unverified"]:
        out.append("")
        out.append("Unverified isolated groups:")
        out.append("")
        out.append(md_table(
            ["case", "params", "reason", "legs"],
            [[row["case"], f"`{row['params_json']}`", row["reason"],
              ", ".join(row["legs"])] for row in iso_checksum["unverified"]]))
    if iso_checksum["mismatches"]:
        shown = iso_checksum["mismatches"][:50]
        out.append("")
        out.append(md_table(
            ["case", "params", "leg", "detail"],
            [[row["case"], f"`{row['params_json']}`", row["lib"],
              row["detail"]] for row in shown]))
        if len(iso_checksum["mismatches"]) > len(shown):
            out.append("")
            out.append(f"Showing {len(shown)} of "
                       f"{len(iso_checksum['mismatches'])} isolated "
                       f"mismatches.")
    out.append("")

    out.append("## Informational checksum differences")
    out.append("")
    out.append("Keys `terms`, `nodes`, `ngroups`, `n_terms` and `maxres` are "
               "compared but never gated; `maxres` has a separate per-leg "
               "threshold in Health.")
    out.append("")
    if checksum["info_diffs"]:
        shown = checksum["info_diffs"][:200]
        out.append(md_table(
            ["case", "params", "leg", "difference"],
            [[row["case"], f"`{row['params_json']}`", row["lib"],
              row["diff"]] for row in shown]))
        if len(checksum["info_diffs"]) > len(shown):
            out.append("")
            out.append(f"Showing {len(shown)} of "
                       f"{len(checksum['info_diffs'])} informational "
                       f"differences.")
    else:
        out.append("None.")
    out.append("")

    out.append("## Evidence inventory")
    out.append("")
    out.append(md_table(
        ["path", "status", "detail"],
        [[f"`{row['path']}`", row["status"], row["detail"]]
         for row in result["inventory"]]))
    out.append("")
    out.append(f"Evidence rows present: {result['inventory_present']}; "
               f"missing: {result['inventory_missing']}.")
    out.append("")

    out.append("## Method notes")
    out.append("")
    out.append("- Gate times are the minimum `min_ms` among the five isolated "
               "fresh-process records for the tag and family. A gate is "
               "`missing` when either side has no record or fewer than five "
               "non-skipped runs; a ratio gate never passes without its "
               "reference record.")
    out.append("- `CASE` compares full-suite `min_ms` against "
               "`results-p42/*.jsonl`; `MCASE` compares the current isolated "
               "best against `results-p42-isolated/*.jsonl` (those Phase 4.2 "
               "files hold one record per case, not a five-run best). Both "
               f"flag above {REG_RATIO:g}x.")
    out.append("- `LEAK` passes a managed run only when "
               "`base_big_after - base_big == 0`; unmanaged deltas are "
               "reported but not gated. All deltas are printed.")
    out.append("- Checksums: the full-suite pass uses exactly the "
               "`verify_p5ab.py` grouping and semantics (zym baseline, last "
               "record per leg, exact integer/string keys, declared float "
               "tolerances, unclassified keys exact-text, `maxres` < 1e-10 "
               "per leg). The isolated pass applies the same rules separately.")
    out.append("- Memory JSONL is used for peak-RSS context only; its "
               "process-local arena/RSS counters are not cross-leg verified "
               "(each memory run is a separate single-process invocation).")
    out.append("- Kernel integrity recomputes SHA-256 over every "
               "`crates/**/*.rs` and `crates/**/*.wgsl` and compares with "
               "`kernel-hashes-before.txt`.")
    out.append("- Informational keys are never gated: value differences are "
               "listed for information only; a one-sided informational key is "
               "still a key-presence mismatch under the verifier rules.")
    out.append(f"- Host drift is reported as end/start; a ratio of "
               f"{DRIFT_FLAG_RATIO:g}x or more raises a `drift` flag because "
               "absolute-gate timings may then be throttled.")
    out.append("- Thread counts: `zym-1t` is the tag contract "
               "(`RAYON_NUM_THREADS=1` in `benchmarks/compare/run_p5ab.sh`); "
               "`zym` uses the host default, which is reported only when the "
               "evidence records it.")
    out.append("")
    return "\n".join(out)


def render_flags_tsv(flags: list[dict[str, str]]) -> str:
    return "".join(
        "\t".join(["FLAG", safe_cell(f["id"]), safe_cell(f["kind"]),
                   safe_cell(f["detail"])]) + "\n"
        for f in flags)


# ----------------------------------------------------------------------
# entry point
# ----------------------------------------------------------------------

def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Score Phase 5A/5B benchmark evidence")
    parser.add_argument("paths", nargs="*", metavar="DIR",
                        help="optional [results-dir] [isolated-dir]; "
                             "defaults to benchmarks/compare/results-p5ab "
                             "and results-p5ab-isolated")
    parser.add_argument("--root", default=str(REPO_ROOT),
                        help="repository root (default: two levels above "
                             "this script)")
    parser.add_argument("--out", default=None,
                        help="output directory (default: the results dir)")
    args = parser.parse_args(argv)
    if len(args.paths) > 2:
        parser.error("at most two directory arguments are accepted")
    root = Path(args.root).resolve()
    default_full = root / "benchmarks/compare/results-p5ab"
    default_iso = root / "benchmarks/compare/results-p5ab-isolated"
    full_dir = (Path(args.paths[0]).resolve() if args.paths
                else default_full)
    iso_dir = (Path(args.paths[1]).resolve() if len(args.paths) > 1
               else default_iso)
    out_dir = Path(args.out).resolve() if args.out else full_dir

    try:
        result = score(root, full_dir, iso_dir)
        tsv = render_tsv(result["tsv_rows"])
        markdown = render_markdown(result)
        flags_tsv = render_flags_tsv(result["flags"])
        write_atomic(out_dir / "scorecard.tsv", tsv)
        write_atomic(out_dir / "scorecard.md", markdown)
        write_atomic(out_dir / "flags.tsv", flags_tsv)
    except Exception:  # noqa: BLE001 - exit non-zero only here
        traceback.print_exc()
        print("score_p5ab: could not produce the scorecard", file=sys.stderr)
        return 2

    print(f"wrote {out_dir / 'scorecard.tsv'}")
    print(f"wrote {out_dir / 'scorecard.md'}")
    print(f"wrote {out_dir / 'flags.tsv'}")
    print(f"verdict: {result['verdict']} "
          f"(gates {result['gates_pass']}/{len(GATES)}, "
          f"mismatches {result['checksum']['mismatch_count']}, "
          f"unverified {result['checksum']['unverified_count']}, "
          f"flags {len(result['flags'])})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
