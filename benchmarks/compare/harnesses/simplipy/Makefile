# SimpliPy leg of the full-landscape cross-library benchmark.
#
# Standalone: this directory is its own cargo workspace root (see Cargo.toml) and is
# never a member of the zym workspace. Parallelism is capped at -j2 per HARD RULE 5.
CARGO ?= cargo
JOBS ?= 2

.PHONY: all build run clean

all: build

build:
	$(CARGO) build --release -j$(JOBS)

run: build
	./run --tag simplipy

clean:
	$(CARGO) clean
