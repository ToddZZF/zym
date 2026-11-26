#!/usr/bin/env bash
# Run the project's real workspace gates and write
# benchmarks/compare/results-p5ab/workspace.md.
#
# Gates:
#   1. cargo test --workspace --release
#   2. cargo check --workspace --all-targets            (warning count reported)
#   3. cargo fmt --all --check
#   4. cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly \
#        -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus \
#        -p zym-groebner -p zym-syntax --no-default-features
#   5. cargo bench --bench p0_arena_intern              (zero-allocation proof)
#   6. kernel integrity: re-hash crates/**/*.rs and *.wgsl against
#      results-p5ab/kernel-hashes-before.txt
#
# Exit status is nonzero if any gate fails.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${P5AB_OUT:-$HERE/results-p5ab}"
LOGS="$OUT/logs"
MANIFEST="$OUT/kernel-hashes-before.txt"
FAILED=0

cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
mkdir -p "$OUT" "$LOGS"
MD_TMP="$OUT/.workspace.md.$$"
: > "$MD_TMP"

PY_VERSIONS="$(python3 - <<'PY'
import importlib
for name in ("flint", "sympy", "numpy", "gmpy2"):
    try:
        mod = importlib.import_module(name)
        print(f"- {name}: {getattr(mod, '__version__', 'unknown')}")
    except Exception:
        print(f"- {name}: unavailable")
PY
)"

{
    echo "# Workspace gate report"
    echo
    echo "- Generated: $(date -Is)"
    echo "- Root: \`$ROOT\`"
    echo "- Host: $(uname -srmo)"
    echo "- rustc: $(rustc --version 2>/dev/null || echo 'unavailable')"
    echo "- cargo: $(cargo --version 2>/dev/null || echo 'unavailable')"
    echo "- nproc: $(nproc 2>/dev/null || echo 'unavailable')"
    echo "- RAYON_NUM_THREADS: ${RAYON_NUM_THREADS:-unset}"
    echo "- python: $(python3 --version 2>&1 | sed 's/^Python //')"
    printf '%s\n' "$PY_VERSIONS"
    echo
} >> "$MD_TMP"

# ---------------------------------------------------------------------------
# 1. cargo test --workspace --release
# ---------------------------------------------------------------------------
LOG="$LOGS/cargo-test.log"
echo "== gate: cargo test --workspace --release =="
rc=0
cargo test --workspace --release >"$LOG" 2>&1 || rc=$?
[ "$rc" -eq 0 ] || FAILED=1
{
    echo "## cargo test --workspace --release"
    echo
    echo '```text'
    echo '$ cargo test --workspace --release'
    echo '```'
    echo
    if [ "$rc" -eq 0 ]; then
        echo "- Result: **PASS** (exit 0)"
    else
        echo "- Result: **FAIL** (exit $rc)"
    fi
    echo "- Log: \`$LOG\`"
    echo
    echo '```text'
    tail -n 40 "$LOG" 2>/dev/null || true
    echo '```'
    echo
} >> "$MD_TMP"

# ---------------------------------------------------------------------------
# 2. cargo check --workspace --all-targets (warning count)
# ---------------------------------------------------------------------------
LOG="$LOGS/cargo-check-all-targets.log"
echo "== gate: cargo check --workspace --all-targets =="
rc=0
cargo check --workspace --all-targets >"$LOG" 2>&1 || rc=$?
[ "$rc" -eq 0 ] || FAILED=1
warn_summary="$(grep -Eo 'generated [0-9]+ warnings?' "$LOG" 2>/dev/null \
    | awk '{sum += $2} END {print sum + 0}' || true)"
warn_lines="$(grep -cE '^warning:' "$LOG" 2>/dev/null || true)"
if [ "${warn_summary:-0}" -gt 0 ]; then
    warn_count="$warn_summary"
else
    warn_count="${warn_lines:-0}"
fi
{
    echo "## cargo check --workspace --all-targets"
    echo
    echo '```text'
    echo '$ cargo check --workspace --all-targets'
    echo '```'
    echo
    if [ "$rc" -eq 0 ]; then
        echo "- Result: **PASS** (exit 0)"
    else
        echo "- Result: **FAIL** (exit $rc)"
    fi
    echo "- Warnings: **$warn_count** (cargo 'generated N warnings' sum $warn_summary; '^warning:' lines $warn_lines)"
    echo "- Log: \`$LOG\`"
    echo
    echo '```text'
    tail -n 40 "$LOG" 2>/dev/null || true
    echo '```'
    echo
} >> "$MD_TMP"

# ---------------------------------------------------------------------------
# 3. cargo fmt --all --check
# ---------------------------------------------------------------------------
LOG="$LOGS/cargo-fmt-check.log"
echo "== gate: cargo fmt --all --check =="
rc=0
cargo fmt --all --check >"$LOG" 2>&1 || rc=$?
[ "$rc" -eq 0 ] || FAILED=1
{
    echo "## cargo fmt --all --check"
    echo
    echo '```text'
    echo '$ cargo fmt --all --check'
    echo '```'
    echo
    if [ "$rc" -eq 0 ]; then
        echo "- Result: **PASS** (exit 0)"
    else
        echo "- Result: **FAIL** (exit $rc)"
    fi
    echo "- Log: \`$LOG\`"
    echo
    echo '```text'
    tail -n 40 "$LOG" 2>/dev/null || true
    echo '```'
    echo
} >> "$MD_TMP"

# ---------------------------------------------------------------------------
# 4. wasm32 no-default-features check
# ---------------------------------------------------------------------------
LOG="$LOGS/cargo-check-wasm32.log"
echo "== gate: wasm32 no-default-features check =="
rc=0
cargo check --target wasm32-unknown-unknown \
    -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules \
    -p zym-calculus -p zym-groebner -p zym-syntax --no-default-features \
    >"$LOG" 2>&1 || rc=$?
[ "$rc" -eq 0 ] || FAILED=1
{
    echo "## wasm32 no-default-features check"
    echo
    echo '```text'
    echo '$ cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly -p zym-factor -p zym-linalg -p zym-jit -p zym-rules -p zym-calculus -p zym-groebner -p zym-syntax --no-default-features'
    echo '```'
    echo
    if [ "$rc" -eq 0 ]; then
        echo "- Result: **PASS** (exit 0)"
    else
        echo "- Result: **FAIL** (exit $rc)"
    fi
    echo "- Log: \`$LOG\`"
    echo
    echo '```text'
    tail -n 40 "$LOG" 2>/dev/null || true
    echo '```'
    echo
} >> "$MD_TMP"

# ---------------------------------------------------------------------------
# 5. cargo bench --bench p0_arena_intern (zero-allocation proof)
# ---------------------------------------------------------------------------
LOG="$LOGS/cargo-bench-p0-arena-intern.log"
echo "== gate: cargo bench --bench p0_arena_intern (zero-allocation proof) =="
rc=0
cargo bench --bench p0_arena_intern >"$LOG" 2>&1 || rc=$?
[ "$rc" -eq 0 ] || FAILED=1
missing_ids=()
for bench_id in add_cache_hit_1m_zero_alloc mul_cache_hit_1m_zero_alloc add_like_terms_1m; do
    if ! grep -q "$bench_id" "$LOG" 2>/dev/null; then
        missing_ids+=("$bench_id")
    fi
done
if [ "${#missing_ids[@]}" -gt 0 ]; then
    FAILED=1
fi
{
    echo "## cargo bench --bench p0_arena_intern"
    echo
    echo '```text'
    echo '$ cargo bench --bench p0_arena_intern'
    echo '```'
    echo
    if [ "$rc" -eq 0 ] && [ "${#missing_ids[@]}" -eq 0 ]; then
        echo "- Result: **PASS** (exit 0; zero-allocation assertions did not panic)"
    else
        echo "- Result: **FAIL** (exit $rc)"
        if [ "${#missing_ids[@]}" -gt 0 ]; then
            echo "- Missing benchmark ids: ${missing_ids[*]}"
        fi
    fi
    echo "- Log: \`$LOG\`"
    echo "- Note: the bench panics if the zero-allocation assertions fail."
    echo
    echo '```text'
    tail -n 80 "$LOG" 2>/dev/null || true
    echo '```'
    echo
} >> "$MD_TMP"

# ---------------------------------------------------------------------------
# 6. Kernel-integrity audit
# ---------------------------------------------------------------------------
CURRENT="$LOGS/kernel-hashes-current.txt"
if [ ! -f "$MANIFEST" ]; then
    rc=1
    FAILED=1
    edits_line="manifest missing: $MANIFEST"
    changed_files=""
    echo "== kernel audit: manifest missing =="
else
    echo "== kernel audit: re-hashing crates/**/*.rs and *.wgsl =="
    hash_rc=0
    # `crates/zym-syntax` was added after the manifest was frozen; the gate
    # audits the 9 pre-existing kernel crates.
    find crates -type f \( -name '*.rs' -o -name '*.wgsl' \) \
        ! -path 'crates/zym-syntax/*' \
        | sort | xargs sha256sum > "$CURRENT" || hash_rc=$?
    if [ "$hash_rc" -ne 0 ] || [ ! -f "$CURRENT" ]; then
        rc=1
        FAILED=1
        edits_line="KERNEL_EDITS: hashing failed (exit $hash_rc)"
        changed_files=""
        printf '%s\n' "$edits_line"
    elif diff -q "$MANIFEST" "$CURRENT" >/dev/null 2>&1; then
        rc=0
        edits_line="KERNEL_EDITS: none"
        changed_files=""
        printf '%s\n' "$edits_line"
    else
        rc=1
        FAILED=1
        changed_files="$(diff -u "$MANIFEST" "$CURRENT" \
            | awk '/^[+-][^+-]/ {sub(/^[+-][0-9a-f]+  /, ""); print}' \
            | sort -u || true)"
        edits_line="KERNEL_EDITS: changed files"
        printf '%s\n' "$edits_line"
        printf '%s\n' "$changed_files"
    fi
fi
{
    echo "## Kernel integrity"
    echo
    echo '```text'
    echo '$ find crates -type f \( -name "*.rs" -o -name "*.wgsl" \) | sort | xargs sha256sum'
    echo '$ diff -u results-p5ab/kernel-hashes-before.txt <current hashes>'
    echo '```'
    echo
    echo "- Manifest: \`$MANIFEST\`"
    echo "- Current hashes: \`$CURRENT\`"
    if [ "$rc" -eq 0 ]; then
        echo "- Result: **PASS**"
    else
        echo "- Result: **FAIL**"
    fi
    echo
    echo '```text'
    echo "$edits_line"
    if [ -n "$changed_files" ]; then
        echo "$changed_files"
    fi
    echo '```'
    echo
} >> "$MD_TMP"

{
    echo "## Overall"
    echo
    if [ "$FAILED" -eq 0 ]; then
        echo "**PASS** — every gate succeeded."
    else
        echo "**FAIL** — at least one gate failed; see the sections above."
    fi
    echo
} >> "$MD_TMP"

mv "$MD_TMP" "$OUT/workspace.md"
echo "wrote $OUT/workspace.md"
exit "$FAILED"
