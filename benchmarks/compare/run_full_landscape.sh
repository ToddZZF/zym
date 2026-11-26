#!/usr/bin/env bash
# Full-landscape campaign driver.
#
# For every selected family, every repetition, and every selected tag, launch a
# fresh process with the exact `--only-case <family>` filter.  The tag loop is
# innermost so all legs for one family are measured back to back inside a
# single measurement window (the same drift control run_p5ab_isolated.sh uses).
#
# Outputs (FL_OUT is the output directory):
#   $FL_OUT/<tag>.<family>.run<i>.jsonl       raw per-process JSONL
#   $FL_OUT/failures.tsv                      one row per failed/missing leg
#   $FL_OUT/logs/<label>.stderr               captured stderr (non-empty only)
#   $FL_OUT/logs/<label>.stdout               raw stdout of a failed leg
#   $FL_OUT/logs/skips.log                    make_skips.py diagnostics
#
# Environment:
#   FL_OUT       output directory (default: benchmarks/compare/results-full-landscape);
#                a relative path is resolved from the repository root
#   FL_RUNS      fresh processes per (tag, family); default 5
#   FL_TAGS      space- or comma-separated tags; default: all tags below
#   FL_FAMILIES  space- or comma-separated `--only-case` filter tokens;
#                default: the timed comparison cases in the current tree (the
#                58-case p5d1/p5d2 catalog plus solve_poly_system and
#                simplify_fast_10k; the audit_* leak cases are opt-in).  A
#                token normally equals the emitted case name; the grouped
#                expression block uses the token `expr_`, which emits
#                expr_build_sum and expr_count_ops.
#   FL_PLAN      optional path to a JSON object mapping tag -> [families].
#                A "*" key supplies the family list for tags not listed
#                explicitly.  When FL_PLAN is set, a tag runs only the families
#                it lists; explicitly listed tags win over "*".  FL_FAMILIES,
#                when also set, further restricts the plan.
#   FL_TIMEOUT   optional per-leg wall-clock limit in seconds (default 0 = none)
#
# Tags and dispatch:
#   zym, zym-1t     target/release/examples/cross_bench
#                   (zym-1t additionally gets RAYON_NUM_THREADS=1)
#   symbolica       benchmarks/symbolica_bench/target/release/symbolica-bench
#   flint gmpy2 sympy symengine ginacsym numpy
#                   python3 benchmarks/compare/run_python.py --lib <tag>
#   giac msolve alkahest simplipy
#                   benchmarks/compare/harnesses/<tag>/run
#                   Harness contract: accept `--only-case <family>` and
#                   `--tag <tag>`, write JSONL to stdout, exit 0 on success.
#
# Every leg's stdout is filtered to lines beginning with '{'.  A failing leg
# never aborts the campaign: the failure is recorded in failures.tsv, the
# output file is kept (partial measurements survive), and make_skips.py fills
# one explicit skipped record for every (case, params) pair zym emitted for
# that family and repetition that the leg did not emit.  For a missing binary
# or missing harness the reason is binary_missing / harness_missing; for a
# failed process it is leg_failed: exit <code>; for an empty successful run it
# is no_records.
#
# The driver is deliberately serial: at most one timing process is alive.
# Use a fresh FL_OUT for each independent campaign: existing run files are not
# deleted, so a merger over a reused directory would also read stale runs.
#
# Usage:
#   benchmarks/compare/run_full_landscape.sh
#   FL_RUNS=1 FL_TAGS="zym zym-1t flint" FL_FAMILIES="bigint_mul" \
#       FL_OUT=/tmp/fl ./benchmarks/compare/run_full_landscape.sh
#
# Exit status is 0 when the campaign completed, even if individual legs failed
# (inspect failures.tsv).  Configuration errors exit 2 before any timing.
set -uo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${FL_OUT:-$HERE/results-full-landscape}"
RUNS="${FL_RUNS:-5}"
TIMEOUT="${FL_TIMEOUT:-0}"
ZYM_BIN="$ROOT/target/release/examples/cross_bench"
SYMBOLICA_BIN="$HERE/../symbolica_bench/target/release/symbolica-bench"
PYTHON_RUNNER="$HERE/run_python.py"
MAKE_SKIPS="$HERE/make_skips.py"
HARNESS_ROOT="$HERE/harnesses"

ALL_TAGS=(zym zym-1t symbolica flint gmpy2 sympy symengine ginacsym numpy
          giac msolve alkahest simplipy)
PYTHON_TAGS=(flint gmpy2 sympy symengine ginacsym numpy)
HARNESS_TAGS=(giac msolve alkahest simplipy)

# The timed comparison cases, grouped by the domains landscape_report.py uses
# (A-G); keep the two lists in sync.  The audit_* leak cases are not timing
# comparisons and are opt-in through FL_FAMILIES.
#
# These are `--only-case` filter tokens, not necessarily emitted case names:
# cross_bench groups both expression cases behind the exact filter `expr_`
# (it emits expr_build_sum and expr_count_ops), so the driver runs `expr_`
# while the reporter maps the two emitted case names into domain F.
DEFAULT_FAMILIES=(
    # A - big integers and convolution
    bigint_mul bigint_gcd ntt_conv
    # B - polynomial arithmetic and factorisation
    univar_mul_z univar_mul_zp sparse_mul_zp fateman_z fateman_zp
    gcd_z gcd_zp factor_fp factor_z factor_mpoly squarefree_z
    # C - linear algebra and symbolic matrices
    det_z det_zp inv_z rank_z rref_z nullspace_z solve_lin_sys_16
    sym_matrix int_forms mna_ladder
    # D - resultants, roots and polynomial systems
    resultant_z discriminant_z isolate_real_roots numerical_roots
    solve_poly_higher solve_inequality solve_q solve_q_multi solve_univar
    # E - Groebner bases, polynomial systems and nonlinear algebra
    groebner_fp groebner_q solve_poly_system jacobian_5var
    # F - rewriting, simplification and JIT evaluation
    rules_expand rules_factor_expr rules_apart rules_collect rules_together
    rules_refine rules_cancel ac_replace_sum simplify_nontrig_fastskip
    simplify_fast_10k trig_morrie trig_nested trig_identities_batch expr_
    diff_nested jit_eval_medium jit_eval_large_dag
    jit_bode_50stage
    # G - symbolic calculus
    calc_series calc_limit calc_integrate calc_sum
)

usage() {
    sed -n '2,/^set -uo pipefail$/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'
}

if [ "${1:-}" = "-h" ] || [ "${1:-}" = "--help" ]; then
    usage
    exit 0
fi

fail() {
    echo "ERROR: $*" >&2
    exit 2
}

# --- configuration validation -------------------------------------------

case "$RUNS" in
    ''|*[!0-9]*) fail "FL_RUNS must be a positive integer, got '$RUNS'" ;;
esac
[ "$RUNS" -ge 1 ] || fail "FL_RUNS must be >= 1"

case "$TIMEOUT" in
    ''|*[!0-9]*) fail "FL_TIMEOUT must be a non-negative integer, got '$TIMEOUT'" ;;
esac

[ -n "$OUT" ] || fail "FL_OUT must not be empty"

command -v python3 >/dev/null 2>&1 || fail "python3 not found on PATH"
[ -f "$PYTHON_RUNNER" ] || fail "missing Python runner $PYTHON_RUNNER"
[ -f "$MAKE_SKIPS" ] || fail "missing skip generator $MAKE_SKIPS"

in_list() {
    local needle="$1"; shift
    local item
    for item in "$@"; do
        [ "$item" = "$needle" ] && return 0
    done
    return 1
}

# dedupe <array-name>: rewrite the named array with first occurrences only.
dedupe() {
    local -n src="$1"
    local -a out=()
    local item
    for item in "${src[@]}"; do
        if ! in_list "$item" "${out[@]}"; then
            out+=("$item")
        fi
    done
    src=("${out[@]}")
}

FAMILY_RE='^[A-Za-z0-9_+-]+$'

if [ -n "${FL_TAGS:-}" ]; then
    read -r -a TAGS <<< "${FL_TAGS//,/ }"
else
    TAGS=("${ALL_TAGS[@]}")
fi
dedupe TAGS
[ "${#TAGS[@]}" -gt 0 ] || fail "FL_TAGS selected no tags"
for tag in "${TAGS[@]}"; do
    in_list "$tag" "${ALL_TAGS[@]}" \
        || fail "unknown tag '$tag' (expected one of: ${ALL_TAGS[*]})"
done

if [ -n "${FL_FAMILIES:-}" ]; then
    read -r -a REQ_FAMILIES <<< "${FL_FAMILIES//,/ }"
else
    REQ_FAMILIES=("${DEFAULT_FAMILIES[@]}")
fi
dedupe REQ_FAMILIES
[ "${#REQ_FAMILIES[@]}" -gt 0 ] || fail "FL_FAMILIES selected no families"
for family in "${REQ_FAMILIES[@]}"; do
    [[ "$family" =~ $FAMILY_RE ]] \
        || fail "invalid family name '$family' (allowed: letters, digits, _ + -)"
done

# zym and zym-1t run first within each repetition so a reference JSONL exists
# before any failing reference leg needs skip records derived from it.
ORDERED_TAGS=()
for preferred in zym zym-1t; do
    if in_list "$preferred" "${TAGS[@]}"; then
        ORDERED_TAGS+=("$preferred")
    fi
done
for tag in "${TAGS[@]}"; do
    if [ "$tag" != "zym" ] && [ "$tag" != "zym-1t" ]; then
        ORDERED_TAGS+=("$tag")
    fi
done

# --- optional plan -------------------------------------------------------

FL_PLAN="${FL_PLAN:-}"
declare -A PLAN_MAP=()
PLAN_FAMILY_ORDER=()

if [ -n "$FL_PLAN" ]; then
    [ -f "$FL_PLAN" ] || fail "FL_PLAN file not found: $FL_PLAN"
    plan_file="$(mktemp)" || fail "cannot create temporary file"
    if ! python3 - "$FL_PLAN" "${TAGS[@]}" >"$plan_file" <<'PY'
import json
import re
import sys

path = sys.argv[1]
tags = sys.argv[2:]
family_re = re.compile(r"[A-Za-z0-9_+-]+")
try:
    with open(path, encoding="utf-8") as fh:
        plan = json.load(fh)
except (OSError, json.JSONDecodeError) as exc:
    sys.exit(f"FL_PLAN: cannot read {path}: {exc}")
if not isinstance(plan, dict):
    sys.exit("FL_PLAN: top level must be a JSON object mapping tag -> [families]")

star = plan.get("*")
if star is not None:
    if not isinstance(star, list):
        sys.exit("FL_PLAN['*'] must be a list of family names")
    star = list(dict.fromkeys(star))

for key in plan:
    if key != "*" and key not in tags:
        sys.exit(f"FL_PLAN: tag {key!r} is not in FL_TAGS")

for tag in tags:
    if tag in plan:
        families = plan[tag]
        if not isinstance(families, list):
            sys.exit(f"FL_PLAN[{tag!r}] must be a list of family names")
        families = list(dict.fromkeys(families))
    elif star is not None:
        families = star
    else:
        continue
    for family in families:
        if not isinstance(family, str) or not family:
            sys.exit(f"FL_PLAN[{tag!r}] contains a non-string family")
        if not family_re.fullmatch(family):
            sys.exit(f"FL_PLAN[{tag!r}] has an unusable family name {family!r}")
        print(f"{tag}\t{family}")
PY
    then
        rm -f "$plan_file"
        fail "FL_PLAN parsing failed (see message above)"
    fi
    while IFS=$'\t' read -r plan_tag plan_family; do
        [ -n "$plan_tag" ] || continue
        PLAN_MAP["$plan_tag"]+="$plan_family"$'\n'
        if ! in_list "$plan_family" "${PLAN_FAMILY_ORDER[@]}"; then
            PLAN_FAMILY_ORDER+=("$plan_family")
        fi
    done < "$plan_file"
    rm -f "$plan_file"
fi

tag_has_family() {
    local tag="$1" family="$2"
    if [ -z "$FL_PLAN" ]; then
        return 0
    fi
    case $'\n'"${PLAN_MAP[$tag]:-}" in
        *$'\n'"$family"$'\n'*) return 0 ;;
    esac
    return 1
}

# Candidate order: an explicit FL_FAMILIES wins; otherwise plan first-seen
# order (which is FL_FAMILIES order when no plan is set).
if [ -n "${FL_FAMILIES:-}" ] || [ -z "$FL_PLAN" ]; then
    CANDIDATE_FAMILIES=("${REQ_FAMILIES[@]}")
else
    CANDIDATE_FAMILIES=("${PLAN_FAMILY_ORDER[@]}")
fi

FAMILIES_RUN=()
for family in "${CANDIDATE_FAMILIES[@]}"; do
    for tag in "${ORDERED_TAGS[@]}"; do
        if tag_has_family "$tag" "$family"; then
            FAMILIES_RUN+=("$family")
            break
        fi
    done
done
[ "${#FAMILIES_RUN[@]}" -gt 0 ] || fail "no (tag, family) pairs selected"

# --- preflight -----------------------------------------------------------

cd "$ROOT" || fail "cannot cd to $ROOT"
mkdir -p "$OUT" "$OUT/logs" || fail "cannot create $OUT"
rm -f "$OUT/failures.tsv"

declare -A UNAVAILABLE=()

preflight_tag() {
    local tag="$1"
    case "$tag" in
        zym|zym-1t)
            if [ ! -x "$ZYM_BIN" ]; then
                UNAVAILABLE[$tag]="binary_missing: $ZYM_BIN"
            fi
            ;;
        symbolica)
            if [ ! -x "$SYMBOLICA_BIN" ]; then
                UNAVAILABLE[$tag]="binary_missing: $SYMBOLICA_BIN"
            fi
            ;;
        giac|msolve|alkahest|simplipy)
            if [ ! -x "$HARNESS_ROOT/$tag/run" ]; then
                UNAVAILABLE[$tag]="harness_missing: $HARNESS_ROOT/$tag/run"
            fi
            ;;
    esac
    if [ -n "${UNAVAILABLE[$tag]:-}" ]; then
        echo "WARN: $tag unavailable — ${UNAVAILABLE[$tag]}" >&2
    fi
}

for tag in "${ORDERED_TAGS[@]}"; do
    preflight_tag "$tag"
done

echo "full-landscape campaign"
echo "  root:      $ROOT"
echo "  out:       $OUT"
echo "  runs:      $RUNS"
echo "  timeout:   $TIMEOUT s (0 = unlimited)"
echo "  tags:      ${ORDERED_TAGS[*]}"
echo "  families:  ${#FAMILIES_RUN[@]} (${FAMILIES_RUN[*]})"
if [ -n "$FL_PLAN" ]; then
    echo "  plan:      $FL_PLAN"
fi

# --- execution -----------------------------------------------------------

FAILURES=0

record_failure() {
    local label="$1" rc="$2" reason="$3"
    reason="$(printf '%s' "$reason" | tr '\t\n' '  ')"
    if [ ! -f "$OUT/failures.tsv" ]; then
        printf 'label\trc\treason\n' > "$OUT/failures.tsv"
    fi
    printf '%s\t%s\t%s\n' "$label" "$rc" "$reason" >> "$OUT/failures.tsv"
    echo "FAIL: $label — $reason" >&2
    FAILURES=$((FAILURES + 1))
}

# Fill explicit skipped records for every zym (case, params) pair this leg did
# not emit.  The zym run for the same family/repetition is the reference set;
# if zym itself failed, fall back to the zym-1t run (same pair set) and then
# give up rather than invent skips.
fill_skips() {
    local tag="$1" family="$2" i="$3" dest="$4" reason="$5"
    local zym_src="$OUT/zym.$family.run$i.jsonl"
    local alt_src="$OUT/zym-1t.$family.run$i.jsonl"
    if [ "$tag" = "zym" ] || [ "$dest" = "$zym_src" ]; then
        return 0
    fi
    if [ ! -s "$zym_src" ] && [ "$tag" != "zym-1t" ] && [ -s "$alt_src" ]; then
        zym_src="$alt_src"
    fi
    if [ ! -s "$zym_src" ]; then
        echo "WARN: no zym output for $family.run$i; cannot derive skips for $tag" >&2
        return 0
    fi
    if [ "$dest" = "$zym_src" ]; then
        return 0
    fi
    if ! python3 "$MAKE_SKIPS" \
            --zym "$zym_src" \
            --leg "$dest" \
            --lib "$tag" \
            --family "$family" \
            --out "$dest" \
            --reason "$reason" >>"$OUT/logs/skips.log" 2>&1; then
        echo "WARN: make_skips.py failed for $dest (see $OUT/logs/skips.log)" >&2
    fi
}

CMD=()
build_cmd() {
    local tag="$1" family="$2"
    case "$tag" in
        zym)
            CMD=("$ZYM_BIN" --only-case "$family" --tag zym)
            ;;
        zym-1t)
            CMD=(env RAYON_NUM_THREADS=1 "$ZYM_BIN" \
                 --only-case "$family" --tag zym-1t)
            ;;
        symbolica)
            CMD=("$SYMBOLICA_BIN" --only-case "$family" --tag symbolica)
            ;;
        flint|gmpy2|sympy|symengine|ginacsym|numpy)
            CMD=(python3 "$PYTHON_RUNNER" --lib "$tag" --only-case "$family")
            ;;
        giac|msolve|alkahest|simplipy)
            CMD=("$HARNESS_ROOT/$tag/run" --only-case "$family" --tag "$tag")
            ;;
        *)
            CMD=()
            ;;
    esac
}

run_leg() {
    local tag="$1" family="$2" i="$3"
    local label="$tag.$family.run$i"
    local dest="$OUT/$label.jsonl"
    local tmp_out tmp_filt tmp_err rc=0 reason="" timed_out=0

    tmp_out="$(mktemp "$OUT/.stdout.XXXXXX")" || return 1
    tmp_filt="$(mktemp "$OUT/.filtered.XXXXXX")" || { rm -f "$tmp_out"; return 1; }
    tmp_err="$(mktemp "$OUT/.stderr.XXXXXX")" || { rm -f "$tmp_out" "$tmp_filt"; return 1; }

    if [ -n "${UNAVAILABLE[$tag]:-}" ]; then
        : > "$dest"
        chmod 0644 "$dest"
        rm -f "$tmp_out" "$tmp_filt" "$tmp_err"
        reason="${UNAVAILABLE[$tag]}"
        record_failure "$label" "" "$reason"
        fill_skips "$tag" "$family" "$i" "$dest" "$reason"
        return 0
    fi

    build_cmd "$tag" "$family"
    if [ "${#CMD[@]}" -eq 0 ]; then
        : > "$dest"
        chmod 0644 "$dest"
        rm -f "$tmp_out" "$tmp_filt" "$tmp_err"
        reason="unknown_tag: $tag"
        record_failure "$label" "" "$reason"
        fill_skips "$tag" "$family" "$i" "$dest" "$reason"
        return 0
    fi

    if [ "$TIMEOUT" -gt 0 ]; then
        timeout "$TIMEOUT" "${CMD[@]}" >"$tmp_out" 2>"$tmp_err"
        rc=$?
        if [ "$rc" -eq 124 ]; then
            timed_out=1
        fi
    else
        "${CMD[@]}" >"$tmp_out" 2>"$tmp_err"
        rc=$?
    fi

    # Every leg is filtered to JSONL records, whether it succeeded or not:
    # records emitted before a crash are real measurements and are kept.
    LC_ALL=C grep '^{' "$tmp_out" > "$tmp_filt" || true
    mv "$tmp_filt" "$dest"
    chmod 0644 "$dest"

    if [ -s "$tmp_err" ]; then
        mv "$tmp_err" "$OUT/logs/$label.stderr"
    else
        rm -f "$tmp_err"
    fi

    if [ "$rc" -ne 0 ]; then
        if [ -s "$tmp_out" ]; then
            cp "$tmp_out" "$OUT/logs/$label.stdout"
        fi
        if [ "$timed_out" -eq 1 ]; then
            reason="timeout_after_${TIMEOUT}s"
        else
            reason="leg_failed: exit $rc"
        fi
        record_failure "$label" "$rc" "$reason"
        fill_skips "$tag" "$family" "$i" "$dest" "$reason"
    elif [ ! -s "$dest" ]; then
        reason="no_records"
        record_failure "$label" "0" "$reason"
        fill_skips "$tag" "$family" "$i" "$dest" "$reason"
    fi

    rm -f "$tmp_out"
    echo "  $label: $(wc -l < "$dest") records"
    return 0
}

for family in "${FAMILIES_RUN[@]}"; do
    family_tags=()
    for tag in "${ORDERED_TAGS[@]}"; do
        if tag_has_family "$tag" "$family"; then
            family_tags+=("$tag")
        fi
    done
    for ((i = 1; i <= RUNS; i++)); do
        for tag in "${family_tags[@]}"; do
            run_leg "$tag" "$family" "$i"
        done
    done
    echo "family $family: run{1..$RUNS} for ${family_tags[*]}"
done

echo "campaign complete: $OUT"
if [ "$FAILURES" -gt 0 ]; then
    echo "  $FAILURES failed/missing legs recorded in $OUT/failures.tsv"
else
    echo "  0 failed/missing legs"
fi
exit 0
