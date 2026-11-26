# Standalone build of the giac benchmark driver.
#
# Links against the libgiac built in GIAC_ROOT (default
# /home/todd/Code/giac-2.1.0).  Nothing here enters the zym workspace.
#
# The compile flags must match how libgiac itself was built:
#   * -DSIZEOF_VOID_P=8 before giac.h is included, so gen uses the
#     SMARTPTR64 layout libgiac was compiled with (first.h decides this
#     from SIZEOF_VOID_P, which normally arrives through config.h; our
#     translation unit includes giac.h directly, before config.h).
#   * -DTIMEOUT -DUSE_OBJET_BIDON -DGIAC_GENERIC_CONSTANTS as configured.
#   * -fPIC + hidden visibility: without it the linker emits copy
#     relocations for giac's global gen constants (zero/plus_one/...),
#     which interposes them with zero-initialised copies in the
#     executable and breaks every polynomial operation.

GIAC ?= /home/todd/Code/giac-2.1.0
SYSROOT ?= /tmp/full_landscape/sysroot

CXX ?= g++
CXXFLAGS := -std=c++17 -O2 -g -DTIMEOUT -DUSE_OBJET_BIDON \
            -DGIAC_GENERIC_CONSTANTS -DIN_GIAC -U_GLIBCXX_ASSERTIONS \
            -fno-strict-aliasing -fPIC -fvisibility=hidden \
            -fvisibility-inlines-hidden -DSIZEOF_VOID_P=8 \
            -I$(GIAC)/src -I$(SYSROOT)/usr/include \
            -I$(SYSROOT)/usr/include/x86_64-linux-gnu

LDFLAGS := -Wl,--no-as-needed -L$(GIAC)/src/.libs \
           -Wl,-rpath,$(GIAC)/src/.libs \
           -Wl,-rpath,$(SYSROOT)/usr/lib/x86_64-linux-gnu \
           -L$(SYSROOT)/usr/lib/x86_64-linux-gnu
LDLIBS := -lgiac -lmpfr -lgmp -lpthread -ldl -lrt -lm

BUILD := build
BIN := $(BUILD)/giac-bench

all: $(BIN)

$(BIN): driver.cc
	@mkdir -p $(BUILD)
	$(CXX) $(CXXFLAGS) driver.cc -o $@ $(LDFLAGS) $(LDLIBS)

clean:
	rm -rf $(BUILD)

.PHONY: all clean
