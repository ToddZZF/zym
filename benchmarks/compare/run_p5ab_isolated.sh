#!/usr/bin/env bash
# Isolated-process repetitions for the Phase 5A/5B families.
#
# For every requested tag and every fixed family, launch a fresh process five
# times with the exact `--only-case <family>` filter.  Outputs:
#   benchmarks/compare/results-p5ab-isolated/<tag>.<family>.run<i>.jsonl
#
# Usage:
#   benchmarks/compare/run_p5ab_isolated.sh [tag...]
#
# Tags: zym zym-1t flint sympy symengine numpy symbolica (default: all).
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${P5AB_OUT:-$HERE/results-p5ab-isolated}"
ZYM_BIN="$ROOT/target/release/examples/cross_bench"
SYMBOLICA_BIN="$HERE/../symbolica_bench/target/release/symbolica-bench"
PYTHON_RUNNER="$HERE/run_python.py"

ALL_TAGS=(zym zym-1t flint sympy symengine numpy symbolica)
# Every timed family that carries a Symbolica leg.  The last nine were
# previously left to the full-suite fallback; they now get the same
# interleaved isolated best-of-five basis as the Phase 5A/5B families so all
# 61 timed pairs share one measurement basis.
FAMILIES=(
    det_z
    solve_q
    fateman_z
    rules_expand
    diff_nested
    jit_eval_medium
    jit_eval_large_dag
    univar_mul_z
    bigint_mul
    factor_fp
    factor_z
    factor_mpoly
    resultant_z
    discriminant_z
    isolate_real_roots
    numerical_roots
    solve_poly_higher
    solve_inequality
    rules_factor_expr
    rules_apart
    rules_collect
    rules_together
    rules_refine
    rules_cancel
    fateman_zp
    gcd_z
    gcd_zp
    jacobian_5var
    solve_lin_sys_16
    solve_univar
    sparse_mul_zp
    ac_replace_sum
    calc_series
    calc_limit
    calc_integrate
    calc_sum
    groebner_fp
    groebner_q
    sym_matrix
    int_forms
)

if [ -n "${P5AB_FAMILIES:-}" ]; then
    read -r -a FAMILIES <<< "$P5AB_FAMILIES"
fi

cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
mkdir -p "$OUT"

if [ "$#" -gt 0 ]; then
    TAGS=("$@")
else
    TAGS=("${ALL_TAGS[@]}")
fi

for tag in "${TAGS[@]}"; do
    case "$tag" in
        zym|zym-1t|flint|sympy|symengine|numpy|symbolica) ;;
        *)
            echo "ERROR: unknown tag '$tag' (expected one of: ${ALL_TAGS[*]})" >&2
            exit 2
            ;;
    esac
done

if [ ! -f "$PYTHON_RUNNER" ]; then
    echo "ERROR: missing Python runner $PYTHON_RUNNER" >&2
    exit 1
fi
for tag in "${TAGS[@]}"; do
    if { [ "$tag" = "zym" ] || [ "$tag" = "zym-1t" ]; } && [ ! -x "$ZYM_BIN" ]; then
        echo "ERROR: missing $ZYM_BIN; run '$HERE/run_p5ab.sh' build-zym" >&2
        exit 1
    fi
    if [ "$tag" = "symbolica" ] && [ ! -x "$SYMBOLICA_BIN" ]; then
        echo "ERROR: missing $SYMBOLICA_BIN; run '$HERE/run_p5ab.sh' build-symbolica" >&2
        exit 1
    fi
done

# run_case <label> <destination> <plain|json> <command...>
run_case() {
    local label="$1" dest="$2" filter="$3"
    shift 3
    local tmp err rc=0
    tmp="$(mktemp "$OUT/.${label}.stdout.XXXXXX")"
    err="$(mktemp "$OUT/.${label}.stderr.XXXXXX")"
    "$@" >"$tmp" 2>"$err" || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "ERROR: $label failed with exit $rc" >&2
        sed -n '1,40p' "$err" >&2 || true
        rm -f "$tmp" "$err"
        return "$rc"
    fi
    if [ "$filter" = "json" ]; then
        grep '^{' "$tmp" > "$tmp.filtered" || true
        mv "$tmp.filtered" "$dest"
        rm -f "$tmp"
    else
        mv "$tmp" "$dest"
    fi
    rm -f "$err"
    chmod 0644 "$dest"
}

# The tag loop is innermost so `zym` and every reference leg for one family
# are launched back-to-back inside a single measurement window.  This keeps
# host/thermal drift from biasing one library's repetitions (raised as P2-1).
for family in "${FAMILIES[@]}"; do
    for i in 1 2 3 4 5; do
        for tag in "${TAGS[@]}"; do
            label="$tag.$family.run$i"
            dest="$OUT/$label.jsonl"
            if [ "$tag" = "zym" ]; then
                cmd=("$ZYM_BIN" --only-case "$family" --tag zym)
                filter=plain
            elif [ "$tag" = "zym-1t" ]; then
                cmd=(env RAYON_NUM_THREADS=1 "$ZYM_BIN" \
                     --only-case "$family" --tag zym-1t)
                filter=plain
            elif [ "$tag" = "symbolica" ]; then
                cmd=("$SYMBOLICA_BIN" --only-case "$family" --tag symbolica)
                filter=json
            else
                # The reference CAS legs are unhurried but very slow on the
                # large expansion fixtures; use the same per-library effort
                # scaling run_all.sh uses so one sympy family cannot dominate
                # the window. The zym/zym-1t/symbolica legs stay unscaled, so
                # the pair basis is unaffected.
                case "$tag" in
                    sympy) scale=(--reps-scale 0.2) ;;
                    symengine) scale=(--reps-scale 0.5) ;;
                    *) scale=() ;;
                esac
                cmd=(python3 "$PYTHON_RUNNER" --lib "$tag" \
                     --only-case "$family" "${scale[@]}")
                filter=plain
            fi
            run_case "$label" "$dest" "$filter" "${cmd[@]}"
        done
    done
    echo "wrote $family run{1..5} for tags: ${TAGS[*]}"
done
