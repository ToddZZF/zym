#!/usr/bin/env bash
# Build the native C++ control drivers for FLINT and GinacSym without root.
#
# Strategy: download the distro dev/runtime .debs into a local sysroot, build
# the GinacSym checkout at ~/Code/ginacsym against it, then compile both
# drivers. Nothing is installed system-wide.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK="${NATIVE_WORK:-/tmp/ginac_native}"
SRC="${GINACSYM_SRC:-$HOME/Code/ginacsym}"
DEBS="$WORK/debs"
SYS="$WORK/sysroot"
BUILD="$WORK/build"
INST="$WORK/install"

mkdir -p "$DEBS" "$SYS" "$BUILD"

echo "== downloading dev/runtime packages into $DEBS =="
cd "$DEBS"
rm -f ./*.deb
apt-get download libgmp-dev libmpfr-dev libcln-dev libflint-dev \
  libgmpxx4ldbl libcln6 libflint22 libmpfr6 libgmp10
for deb in ./*.deb; do dpkg-deb -x "$deb" "$SYS"; done

echo "== configuring GinacSym =="
cd "$BUILD"
export PKG_CONFIG_PATH="$SYS/usr/lib/x86_64-linux-gnu/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$SYS"
sh "$SRC/configure" \
  --prefix="$INST" --disable-static \
  CPPFLAGS="-I$SYS/usr/include -I$SYS/usr/include/x86_64-linux-gnu" \
  LDFLAGS="-L$SYS/usr/lib/x86_64-linux-gnu -Wl,-rpath,$SYS/usr/lib/x86_64-linux-gnu"

echo "== building GinacSym =="
# The checkout's autotools timestamps can trigger aclocal/automake, which are
# not installed; neutralize those rules and use the generated Makefiles.
make -j"$(nproc)" ACLOCAL=: AUTOMAKE=: AUTOCONF=: AUTOHEADER=:
make install ACLOCAL=: AUTOMAKE=: AUTOCONF=: AUTOHEADER=:

echo "== compiling native drivers =="
CXXFLAGS="-O2 -std=c++17 -I$HERE"
g++ $CXXFLAGS "$HERE/flint_bench.cpp" \
  -I"$SYS/usr/include" -I"$SYS/usr/include/x86_64-linux-gnu" \
  -L"$SYS/usr/lib/x86_64-linux-gnu" -lflint -lmpfr -lgmp \
  -Wl,-rpath,"$SYS/usr/lib/x86_64-linux-gnu" -o "$WORK/flint_bench"
g++ $CXXFLAGS "$HERE/ginacsym_bench.cpp" \
  -I"$INST/include" -I"$SYS/usr/include" -I"$SYS/usr/include/x86_64-linux-gnu" \
  -L"$INST/lib" -L"$SYS/usr/lib/x86_64-linux-gnu" \
  -lginacsym -lflint -lcln -lmpfr -lgmp \
  -Wl,-rpath,"$INST/lib" -Wl,-rpath,"$SYS/usr/lib/x86_64-linux-gnu" \
  -o "$WORK/ginacsym_bench"

echo "built: $WORK/flint_bench, $WORK/ginacsym_bench"
