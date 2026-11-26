#!/usr/bin/env bash
# Build the FLINT/GMP/MPFR prefix alkahest-cas links against.
#
# This host ships only the FLINT *runtime* (libflint.so.22, no headers), and
# `alkahest-cas` refuses to build without a FLINT >= 3.3 development install.
# This script builds GMP 6.3.0 and MPFR 4.2.2 (sources bundled in the
# gmp-mpfr-sys crate already in the cargo registry) and the FLINT checkout at
# /home/todd/Code/flint into a user-local prefix; no root required.
#
# The `run` wrapper uses $ALKAHEST_PREFIX (default below) for FLINT_LIB_DIR /
# FLINT_INCLUDE_DIR at build time and LD_LIBRARY_PATH at run time.
#
# Usage: benchmarks/compare/harnesses/alkahest/build_flint_prefix.sh
set -euo pipefail

PREFIX="${ALKAHEST_PREFIX:-/home/todd/.cache/alkahest-deps/prefix}"
DEPS="$(dirname "$PREFIX")"
SRC="$DEPS/src"
GMP_SRC="$(echo "$HOME"/.cargo/registry/src/*/gmp-mpfr-sys-1.7.1 | awk '{print $1}')"
mkdir -p "$SRC" "$PREFIX"

log() { echo "[alkahest-deps] $*"; }

build_gmp() {
    [ -f "$PREFIX/lib/libgmp.so" ] && return 0
    log "building GMP 6.3.0"
    rm -rf "$SRC/gmp-6.3.0"
    cp -a "$GMP_SRC/gmp-6.3.0-c" "$SRC/gmp-6.3.0"
    ( cd "$SRC/gmp-6.3.0" \
      && ./configure --prefix="$PREFIX" --enable-shared --with-pic --disable-fat >"$DEPS/gmp-configure.log" 2>&1 \
      && make -j4 >"$DEPS/gmp-make.log" 2>&1 \
      && make install >"$DEPS/gmp-install.log" 2>&1 )
}

build_mpfr() {
    [ -f "$PREFIX/lib/libmpfr.so" ] && return 0
    log "building MPFR 4.2.2"
    rm -rf "$SRC/mpfr-4.2.2"
    cp -a "$GMP_SRC/mpfr-4.2.2-c" "$SRC/mpfr-4.2.2"
    ( cd "$SRC/mpfr-4.2.2" \
      && ./configure --prefix="$PREFIX" --with-gmp="$PREFIX" --enable-shared --with-pic >"$DEPS/mpfr-configure.log" 2>&1 \
      && make -j4 >"$DEPS/mpfr-make.log" 2>&1 \
      && make install >"$DEPS/mpfr-install.log" 2>&1 )
}

build_flint() {
    [ -f "$PREFIX/lib/libflint.so" ] && return 0
    log "building FLINT from /home/todd/Code/flint"
    rm -rf "$SRC/flint"
    cp -a /home/todd/Code/flint "$SRC/flint"
    ( cd "$SRC/flint" \
      && ./bootstrap.sh >"$DEPS/flint-bootstrap.log" 2>&1 \
      && ./configure --prefix="$PREFIX" --with-gmp="$PREFIX" --with-mpfr="$PREFIX" \
             --enable-shared --disable-static >"$DEPS/flint-configure.log" 2>&1 \
      && make -j4 >"$DEPS/flint-make.log" 2>&1 \
      && make install >"$DEPS/flint-install.log" 2>&1 )
}

build_gmp
build_mpfr
build_flint
log "prefix ready: $PREFIX"
