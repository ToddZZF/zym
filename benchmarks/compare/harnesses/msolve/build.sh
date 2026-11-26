#!/usr/bin/env bash
# Build msolve 0.11.0 against the local rootless sysroot.
#
#   SYSROOT    /tmp/full_landscape/sysroot          GMP 6.3.0 + MPFR 4.2.2 + FLINT 3.4.0
#   PREFIX     /tmp/full_landscape/msolve-install   (binary lands in $PREFIX/bin/msolve)
#   BUILD      /tmp/full_landscape/msolve-build     out-of-tree build directory
#   SRC        /home/todd/Code/msolve-0.11.0
#
# Usage: ./build.sh            (idempotent; re-runs configure/make/install)
set -euo pipefail

SRC="${MSOLVE_SRC:-/home/todd/Code/msolve-0.11.0}"
PREFIX="${MSOLVE_PREFIX:-/tmp/full_landscape/msolve-install}"
BUILD="${MSOLVE_BUILD:-/tmp/full_landscape/msolve-build}"
ENV_SH="${SYSROOT_ENV:-/tmp/full_landscape/sysroot/env.sh}"

if [ ! -f "$ENV_SH" ]; then
    echo "msolve build: missing sysroot env $ENV_SH" >&2
    exit 1
fi

# shellcheck disable=SC1090
source "$ENV_SH"

mkdir -p "$BUILD"
cd "$BUILD"
"$SRC/configure" --prefix="$PREFIX"
make -j4
make install
