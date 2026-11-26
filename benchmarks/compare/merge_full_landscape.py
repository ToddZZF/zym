#!/usr/bin/env python3
"""Reduce the five fresh-process campaign runs to one record per pair.

Input: the ``<tag>.<family>.run<i>.jsonl`` files written by
``run_full_landscape.sh`` under an output directory (``FL_OUT`` by default).

Output:
    <out>/merged/<lib>.jsonl   one record per (lib, case, params)
    <out>/pairs.tsv            cache, params, lib, min_ms, median_ms, reps,
                               checksum, skipped

Reduction rule (MEASUREMENT PROTOCOL): among the timed records for a pair,
take the smallest ``min_ms`` and the ``median_ms`` (plus ``reps``, ``max_ms``,
``checksum`` and ``note``) of that same winning record.  This is the "minimum
over all five" number; the campaign reports the minimum, not an average of
minima.

Skips are never discarded and never imputed:

* A pair with no timed record becomes one skipped record, carrying the most
  frequent skip reason observed for it.
* A pair that was timed in some runs and skipped in others keeps the timed
  record; the number of skipped runs is the ``skipped`` column in pairs.tsv.
* A pair absent from a run file entirely is not counted as skipped (the leg
  simply did not emit it); the reporter reports intersection sizes, so it is
  visibly missing rather than silently filled in.

Checksum disagreements between timed runs are not averaged away: the winning
checksum is kept and the conflict is appended to ``note`` and reported on
stderr.

Usage:
    python3 benchmarks/compare/merge_full_landscape.py [CAMPAIGN_DIR]
    python3 benchmarks/compare/merge_full_landscape.py --out /tmp/fl_dryrun
    FL_OUT=/tmp/fl_dryrun python3 benchmarks/compare/merge_full_landscape.py
    # merge a results directory written elsewhere into a new output directory:
    python3 benchmarks/compare/merge_full_landscape.py \
        --src benchmarks/compare/results-p5d1-isolated --out /tmp/merged
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
DEFAULT_OUT = HERE / "results-full-landscape"
RUN_RE = re.compile(r"^(?P<tag>.+)\.(?P<family>[^.]+)\.run(?P<i>\d+)\.jsonl$")

TAG_ORDER = [
    "zym", "zym-1t", "flint", "symbolica", "gmpy2", "sympy", "symengine",
    "ginacsym", "numpy", "giac", "msolve", "alkahest", "simplipy",
]

TIMED_KEYS = ("lib", "case", "params", "reps", "min_ms", "median_ms",
              "max_ms", "checksum", "note")


def canon_params(params):
    """Canonical, order-insensitive key for a params object."""
    return json.dumps(params, sort_keys=True, separators=(",", ":"),
                      ensure_ascii=False)


def finite_number(value):
    if isinstance(value, bool):
        return None
    if not isinstance(value, (int, float)):
        return None
    number = float(value)
    return number if math.isfinite(number) else None


def read_records(path):
    """Yield (line_number, record) for JSONL lines; malformed lines warn."""
    records = []
    with path.open(encoding="utf-8") as fh:
        for lineno, line in enumerate(fh, 1):
            stripped = line.strip()
            if not stripped.startswith("{"):
                continue
            try:
                record = json.loads(stripped)
            except json.JSONDecodeError as exc:
                print(f"WARN: {path}:{lineno}: invalid JSON ({exc}); line ignored",
                      file=sys.stderr)
                continue
            if not isinstance(record, dict):
                print(f"WARN: {path}:{lineno}: record is not an object; ignored",
                      file=sys.stderr)
                continue
            records.append(record)
    return records


def validate_timed(record, path, lineno_hint=""):
    """Return a normalized timed record or None when it violates the schema."""
    for key in ("lib", "case", "params"):
        if key not in record:
            print(f"WARN: {path}{lineno_hint}: timed record lacks {key!r}; ignored",
                  file=sys.stderr)
            return None
    if not isinstance(record["params"], dict):
        print(f"WARN: {path}{lineno_hint}: params is not an object; ignored",
              file=sys.stderr)
        return None
    values = {}
    for key in ("min_ms", "median_ms", "max_ms"):
        number = finite_number(record.get(key))
        if number is None:
            print(f"WARN: {path}{lineno_hint}: missing/invalid {key}; ignored",
                  file=sys.stderr)
            return None
        values[key] = number
    reps = record.get("reps")
    if isinstance(reps, bool) or not isinstance(reps, int) or reps < 1:
        print(f"WARN: {path}{lineno_hint}: missing/invalid reps; ignored",
              file=sys.stderr)
        return None
    checksum = record.get("checksum")
    if not isinstance(checksum, str):
        print(f"WARN: {path}{lineno_hint}: missing/invalid checksum; ignored",
              file=sys.stderr)
        return None
    note = record.get("note")
    if not isinstance(note, str):
        print(f"WARN: {path}{lineno_hint}: missing/invalid note; ignored",
              file=sys.stderr)
        return None
    normalized = {
        "lib": record["lib"],
        "case": record["case"],
        "params": record["params"],
        "reps": reps,
        "min_ms": values["min_ms"],
        "median_ms": values["median_ms"],
        "max_ms": values["max_ms"],
        "checksum": checksum,
        "note": note,
    }
    return normalized


def validate_skip(record, path, lineno_hint=""):
    for key in ("lib", "case", "params", "skipped"):
        if key not in record:
            print(f"WARN: {path}{lineno_hint}: skipped record lacks {key!r}; ignored",
                  file=sys.stderr)
            return None
    if not isinstance(record["params"], dict) or not isinstance(record["skipped"], str):
        print(f"WARN: {path}{lineno_hint}: malformed skipped record; ignored",
              file=sys.stderr)
        return None
    return {
        "lib": record["lib"],
        "case": record["case"],
        "params": record["params"],
        "skipped": record["skipped"],
    }


def discover_runs(out_dir):
    runs = []
    for path in sorted(out_dir.glob("*.run*.jsonl")):
        if path.name.startswith("."):
            continue
        match = RUN_RE.match(path.name)
        if not match:
            print(f"WARN: {path.name}: not a campaign run file; ignored",
                  file=sys.stderr)
            continue
        runs.append((int(match.group("i")), match.group("tag"),
                     match.group("family"), path))
    runs.sort(key=lambda item: (item[0], item[1], item[2]))
    return runs


def fmt_number(value):
    """Shortest round-tripping representation of a finite float."""
    if value is None:
        return ""
    return repr(float(value))


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Merge fresh-process landscape runs into one record per pair.")
    parser.add_argument("campaign_dir", nargs="?", default=None,
                        help="campaign directory, used for both input and output "
                             "(default: FL_OUT or "
                             "benchmarks/compare/results-full-landscape)")
    parser.add_argument("--out", dest="out_opt", default=None,
                        help="campaign output directory (defaults to the "
                             "positional directory)")
    parser.add_argument("--src", default=None,
                        help="input directory holding the run files (defaults to "
                             "the campaign directory)")
    args = parser.parse_args()

    campaign_dir = Path(args.out_opt or args.campaign_dir
                        or os.environ.get("FL_OUT") or DEFAULT_OUT)
    src_dir = Path(args.src) if args.src else campaign_dir
    if not src_dir.is_dir():
        print(f"ERROR: input directory not found: {src_dir}", file=sys.stderr)
        return 1
    if src_dir == campaign_dir and not campaign_dir.is_dir():
        print(f"ERROR: output directory not found: {campaign_dir}",
              file=sys.stderr)
        return 1
    campaign_dir.mkdir(parents=True, exist_ok=True)

    runs = discover_runs(src_dir)
    if not runs:
        print(f"ERROR: no <tag>.<family>.run<i>.jsonl files under {src_dir}",
              file=sys.stderr)
        return 1

    # (lib, case, params_key) -> {"params": obj, "timed": [...], "skips": [...]}
    pairs = {}
    libs = []
    malformed = 0

    for run_index, tag, family, path in runs:
        records = read_records(path)
        if not records:
            print(f"WARN: {path.name}: no JSON records", file=sys.stderr)
        for record in records:
            lib = record.get("lib")
            case = record.get("case")
            params = record.get("params")
            if not isinstance(lib, str) or not isinstance(case, str) \
                    or not isinstance(params, dict):
                print(f"WARN: {path.name}: record lacks lib/case/params; ignored",
                      file=sys.stderr)
                malformed += 1
                continue
            if lib != tag:
                print(f"WARN: {path.name}: record lib {lib!r} != filename tag "
                      f"{tag!r}", file=sys.stderr)
            key = (lib, case, canon_params(params))
            entry = pairs.setdefault(key, {
                "lib": lib, "case": case, "params": params,
                "timed": [], "skips": [],
            })
            if "skipped" in record:
                skip = validate_skip(record, path.name)
                if skip is None:
                    malformed += 1
                    continue
                entry["skips"].append((run_index, skip["skipped"]))
            else:
                timed = validate_timed(record, path.name)
                if timed is None:
                    malformed += 1
                    continue
                entry["timed"].append((run_index, timed))
            if lib not in libs:
                libs.append(lib)

    if not pairs:
        print(f"ERROR: no usable records in {len(runs)} run file(s)",
              file=sys.stderr)
        return 1

    libs.sort(key=lambda lib: (TAG_ORDER.index(lib) if lib in TAG_ORDER
                               else len(TAG_ORDER), lib))

    merged_dir = campaign_dir / "merged"
    merged_dir.mkdir(parents=True, exist_ok=True)

    by_lib = defaultdict(list)
    tsv_rows = []

    for key in sorted(pairs, key=lambda k: (k[1], k[2], k[0])):
        entry = pairs[key]
        lib, case, params = entry["lib"], entry["case"], entry["params"]
        timed = entry["timed"]
        skips = entry["skips"]
        skip_count = len(skips)

        if timed:
            # Winner: smallest min_ms; ties broken by earlier run, then median.
            run_index, winner = min(
                timed, key=lambda item: (item[1]["min_ms"], item[0],
                                         item[1]["median_ms"]))
            checksums = {item[1]["checksum"] for item in timed}
            note = winner["note"]
            if len(checksums) > 1:
                conflict = "|".join(sorted(checksums))
                note = f"{note}; checksum_conflict={conflict}"
                print(f"WARN: checksum conflict for {lib}/{case} "
                      f"{canon_params(params)}: {conflict}", file=sys.stderr)
            out = {
                "lib": lib,
                "case": case,
                "params": params,
                "reps": winner["reps"],
                "min_ms": winner["min_ms"],
                "median_ms": winner["median_ms"],
                "max_ms": winner["max_ms"],
                "checksum": winner["checksum"],
                "note": note,
            }
            by_lib[lib].append((case, canon_params(params), out))
            tsv_rows.append({
                "case": case,
                "params": canon_params(params),
                "lib": lib,
                "min_ms": fmt_number(winner["min_ms"]),
                "median_ms": fmt_number(winner["median_ms"]),
                "reps": str(winner["reps"]),
                "checksum": winner["checksum"],
                "skipped": str(skip_count),
            })
        else:
            if skips:
                # Most frequent reason; ties go to the earliest run.
                counts = Counter(reason for _, reason in skips)
                first_seen = {}
                for run_index, reason in skips:
                    first_seen.setdefault(reason, run_index)
                reason = min(counts,
                             key=lambda r: (-counts[r], first_seen[r]))
                if len(counts) > 1:
                    print(f"WARN: {lib}/{case} {canon_params(params)} has "
                          f"{len(counts)} distinct skip reasons; using "
                          f"{reason!r}", file=sys.stderr)
            else:
                reason = "no timed record and no skip reason"
                print(f"WARN: {lib}/{case} {canon_params(params)} has neither "
                      f"a timed record nor a skip; emitting a skip with reason "
                      f"{reason!r}", file=sys.stderr)
            out = {
                "lib": lib,
                "case": case,
                "params": params,
                "skipped": reason,
            }
            by_lib[lib].append((case, canon_params(params), out))
            tsv_rows.append({
                "case": case,
                "params": canon_params(params),
                "lib": lib,
                "min_ms": "",
                "median_ms": "",
                "reps": "",
                "checksum": "",
                "skipped": str(skip_count),
            })

    for lib in libs:
        rows = sorted(by_lib[lib], key=lambda item: (item[0], item[1]))
        path = merged_dir / f"{lib}.jsonl"
        with path.open("w", encoding="utf-8") as fh:
            for _, _, record in rows:
                if "skipped" in record:
                    ordered = {"lib": record["lib"], "case": record["case"],
                               "params": record["params"],
                               "skipped": record["skipped"]}
                else:
                    ordered = {k: record[k] for k in TIMED_KEYS}
                fh.write(json.dumps(ordered, separators=(",", ":"),
                                    ensure_ascii=False) + "\n")

    tsv_path = campaign_dir / "pairs.tsv"
    with tsv_path.open("w", encoding="utf-8", newline="") as fh:
        fh.write("case\tparams\tlib\tmin_ms\tmedian_ms\treps\tchecksum\tskipped\n")
        for row in tsv_rows:
            fh.write("\t".join([
                row["case"], row["params"], row["lib"], row["min_ms"],
                row["median_ms"], row["reps"], row["checksum"], row["skipped"],
            ]) + "\n")

    timed_pairs = sum(1 for row in tsv_rows if row["min_ms"] != "")
    skipped_pairs = len(tsv_rows) - timed_pairs
    print(f"read {len(runs)} run files, {len(pairs)} pairs "
          f"({timed_pairs} timed, {skipped_pairs} skip-only)")
    if malformed:
        print(f"ignored {malformed} malformed records", file=sys.stderr)
    for lib in libs:
        print(f"  merged/{lib}.jsonl: {len(by_lib[lib])} records")
    print(f"wrote {tsv_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
