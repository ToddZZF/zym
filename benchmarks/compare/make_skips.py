#!/usr/bin/env python3
"""Emit explicit skipped records for pairs a leg did not measure.

Given a zym JSONL file for one family, a leg's JSONL file, a library tag and
a family, append one record:

    {"lib":"<lib>","case":"<case>","params":{...},"skipped":"<reason>"}

for every (case, params) pair zym emitted for that family that the leg did
not emit.  This is how a leg with no implementation for a family still
produces honest skips instead of being silently absent from the campaign.

Nothing is invented: the pair list comes from zym's own records for the
family, and the reason is the caller's exact text.  Existing leg records are
preserved byte for byte; only new lines are appended.  Running the tool twice
is a no-op, because a pair the leg already emitted (timed or skipped) counts
as emitted.

Usage:
    python3 benchmarks/compare/make_skips.py \
        --zym /tmp/fl/zym.bigint_mul.run1.jsonl \
        --leg /tmp/fl/flint.bigint_mul.run1.jsonl \
        --lib flint --family bigint_mul \
        --reason "no FLINT implementation for this family"

Options:
    --out PATH      write the combined file to PATH instead of appending to
                    --leg.  When PATH is the leg itself the file is rewritten
                    in place (existing lines preserved).
    --reason TEXT   exact skip reason (default: "not emitted by leg").
    --family NAME   exact case name; "*" means every case in the zym file.
                    A campaign family is an `--only-case` filter token and a
                    grouped block may emit differently named cases (cross_bench
                    runs `expr_` to emit expr_build_sum and expr_count_ops).
                    When no zym record has case == NAME, the zym file is
                    assumed family-scoped and all of its records are used.

Exit status: 0 on success (including "nothing to add"), 2 on a missing zym
file or bad arguments.  A missing leg file is treated as an empty leg.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def canon_params(params):
    return json.dumps(params, sort_keys=True, separators=(",", ":"),
                      ensure_ascii=False)


def read_jsonl(path, label, required=True):
    """Return (raw_lines, records). Missing files yield empty lists."""
    raw_lines = []
    records = []
    if not path.exists():
        if required:
            print(f"ERROR: {label} file not found: {path}", file=sys.stderr)
            return None, None
        print(f"WARN: {label} file not found: {path}; treating it as empty",
              file=sys.stderr)
        return raw_lines, records
    with path.open(encoding="utf-8") as fh:
        for lineno, line in enumerate(fh, 1):
            raw_lines.append(line.rstrip("\n"))
            stripped = line.strip()
            if not stripped.startswith("{"):
                if stripped:
                    print(f"WARN: {path}:{lineno}: non-JSON line preserved "
                          f"verbatim", file=sys.stderr)
                continue
            try:
                record = json.loads(stripped)
            except json.JSONDecodeError as exc:
                print(f"WARN: {path}:{lineno}: invalid JSON ({exc}); line "
                      f"preserved verbatim", file=sys.stderr)
                continue
            if not isinstance(record, dict):
                print(f"WARN: {path}:{lineno}: record is not an object; line "
                      f"preserved verbatim", file=sys.stderr)
                continue
            records.append(record)
    return raw_lines, records


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Append skipped records for pairs the leg did not emit.")
    parser.add_argument("--zym", required=True,
                        help="zym JSONL file for the family")
    parser.add_argument("--leg", required=True,
                        help="leg JSONL file to read (and append to by default)")
    parser.add_argument("--lib", required=True, help="library tag for new records")
    parser.add_argument("--family", required=True,
                        help="exact case name; '*' for every case")
    parser.add_argument("--out", default=None,
                        help="write the combined file here instead of appending "
                             "to --leg")
    parser.add_argument("--reason", default="not emitted by leg",
                        help="exact skip reason (default: %(default)s)")
    args = parser.parse_args()

    zym_path = Path(args.zym)
    leg_path = Path(args.leg)

    zym_raw, zym_records = read_jsonl(zym_path, "zym", required=True)
    if zym_records is None:
        return 2
    del zym_raw

    leg_raw, leg_records = read_jsonl(leg_path, "leg", required=False)
    if leg_records is None:
        return 2

    if args.family == "*":
        zym_family = [record for record in zym_records
                      if isinstance(record.get("case"), str)
                      and isinstance(record.get("params"), dict)]
    else:
        zym_family = [record for record in zym_records
                      if record.get("case") == args.family
                      and isinstance(record.get("params"), dict)]
        if zym_records and not zym_family:
            # A campaign family is an `--only-case` filter token, and a grouped
            # block can emit case names that differ from the token (cross_bench
            # runs `expr_` to emit expr_build_sum and expr_count_ops).  The zym
            # file is assumed to be scoped to the requested family, so fall
            # back to all of its records rather than silently emitting no
            # skips.  Each skip still carries its own real `case`.
            zym_family = [record for record in zym_records
                          if isinstance(record.get("case"), str)
                          and isinstance(record.get("params"), dict)]
            print(f"WARN: no zym record has case == {args.family!r}; the "
                  f"family is a filter token, so all {len(zym_family)} records "
                  f"in {zym_path} are treated as family-scoped", file=sys.stderr)

    emitted = set()
    for record in leg_records:
        case = record.get("case")
        params = record.get("params")
        if isinstance(case, str) and isinstance(params, dict):
            emitted.add((case, canon_params(params)))

    family_cases = {record["case"] for record in zym_family}
    leg_family_pairs = len({
        key for key in emitted if key[0] in family_cases})

    seen = set()
    new_records = []
    for record in zym_family:
        case = record["case"]
        params = record["params"]
        key = (case, canon_params(params))
        if key in seen:
            continue
        seen.add(key)
        if key in emitted:
            continue
        new_records.append({
            "lib": args.lib,
            "case": case,
            "params": params,
            "skipped": args.reason,
        })

    new_lines = [json.dumps(record, separators=(",", ":"),
                            ensure_ascii=False) for record in new_records]

    out_path = Path(args.out) if args.out else leg_path
    if new_lines or args.out:
        combined = list(leg_raw)
        if combined and combined[-1] == "":
            combined = combined[:-1]
        combined.extend(new_lines)
        text = "\n".join(combined)
        if text:
            text += "\n"
        try:
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(text, encoding="utf-8")
        except OSError as exc:
            print(f"ERROR: cannot write {out_path}: {exc}", file=sys.stderr)
            return 2

    family_label = args.family if args.family != "*" else "*"
    print(f"make_skips: lib={args.lib} family={family_label} "
          f"zym_pairs={len(seen)} leg_pairs_in_family={leg_family_pairs} "
          f"added={len(new_records)} out={out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
