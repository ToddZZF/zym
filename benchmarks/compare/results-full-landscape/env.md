# Full-landscape environment survey

Survey of the benchmark host and of all twelve reference legs. Everything below was
run in this session; nothing is inferred from documentation alone. No timings were
measured here — this file only establishes what exists, what was built, and what is
out of reach.

Date: 2026-11-25. Working tree: `/home/todd/Code/zym`, branch `p5d1-p5d2`.

---

## 1. Host

| Item | Value | Evidence |
|---|---|---|
| CPU | AMD Ryzen 7 8845H w/ Radeon 780M Graphics (AuthenticAMD, family 25 model 117) | `lscpu` |
| Cores | 8 physical / 16 logical (2 threads per core, 1 socket), L3 16 MiB | `lscpu`, `nproc` = 16 |
| ISA | avx2, fma, bmi2, avx512f/bw/dq/vl/vbmi/vnni, sha_ni (no AVX-512 FP16 flag listed) | `lscpu` Flags |
| RAM | 13 GiB total, 9.4 GiB available, 4.0 GiB swap | `free -h` |
| Kernel | Linux 6.18.58.1-microsoft-standard-WSL2 #1 SMP PREEMPT_DYNAMIC x86_64 | `uname -a` |
| Virtualisation | Microsoft WSL2 (full), NUMA 1 node | `lscpu` |

### Toolchain

| Tool | Version | Command |
|---|---|---|
| rustc | 1.100.0 (0ef1bc386 2026-11-09) | `rustc --version` |
| cargo | 1.100.0 (3acc79c0c 2026-11-05) | `cargo --version` |
| python3 | 3.14.4 (`/usr/bin/python3`) | `python3 --version` |
| gcc | 15.2.0 (Ubuntu 15.2.0-16ubuntu1) | `gcc --version` |
| g++ | 15.2.0 (Ubuntu 15.2.0-16ubuntu1) | `g++ --version` |
| ld | GNU ld 2.46 | `ld --version` |
| make | GNU Make 4.4.1 | `make --version` |
| pkg-config | 2.5.1 | `pkg-config --version` |
| pip | 26.3, at `~/.local/lib/python3.14/site-packages`, console script `~/.local/bin/pip3` | `python3 -c "import pip; print(pip.__version__)"` |

Absent from `PATH`: `cmake`, `gfortran`, `libtool`, `autoreconf`, `maturin`, `virtualenv`,
`wine` — none are needed by the routes below. `pip install --prefix` works despite the
absence of `ensurepip`: `python3 -m ensurepip` fails with *"No module named ensurepip"*,
but `python3 -m pip` resolves to the user-site pip 26.3, which installed maturin 1.16.0
into `/tmp/full_landscape/prefix/`.

### Git state

```
$ git rev-parse HEAD
1301eb1ffd6ca969bb6dc307664009372846b45c
$ git rev-parse --abbrev-ref HEAD
p5d1-p5d2
$ git status --porcelain
 M Cargo.lock
 M crates/zym-groebner/Cargo.toml
 M crates/zym-groebner/src/buchberger.rs
 M crates/zym-groebner/src/f4_fast.rs
 M crates/zym-groebner/src/lib.rs
?? benchmarks/compare/results-p5d2/
?? crates/zym-groebner/src/f4_q_fast.rs
$ git diff --stat
 Cargo.lock                            |   2 +
 crates/zym-groebner/Cargo.toml        |   2 +
 crates/zym-groebner/src/buchberger.rs |   5 +
 crates/zym-groebner/src/f4_fast.rs    | 704 ++++++++++++++++++++++++++--------
 crates/zym-groebner/src/lib.rs        |   1 +
 5 files changed, 548 insertions(+), 166 deletions(-)
```

The uncommitted work is somebody else's p5d2 change set: it adds `foldhash` and
`hashbrown 0.15.5` to `zym-groebner` (visible in both the `Cargo.toml` and `Cargo.lock`
diffs) plus 1274 lines of a new, untracked `crates/zym-groebner/src/f4_q_fast.rs` and an
untracked `benchmarks/compare/results-p5d2/`. Nothing in this survey touched it.

The tree is being edited concurrently by another agent. The block above is the snapshot
taken at the start of this survey; a re-check at the end showed the same HEAD and the same
five modified files but `549` insertions instead of `548`, plus a new untracked
`session.tex` at the repo root that this survey did not create. The only path this survey
added to the repo is `benchmarks/compare/results-full-landscape/`.

---

## 2. Reference libraries

Status vocabulary: **ready** = usable exactly as installed; **built** = compiled from the
local checkout during this survey and verified to compute; **skipped** = not measurable
on this host.

| Lib | Version it reports | Local checkout | Status | Evidence |
|---|---|---|---|---|
| gmpy2 | 2.3.2, GMP 6.3.0, MPFR 4.2.2, MPC 1.4.1 | PyPI wheel in `~/.local`; `/home/todd/Code/gmpy2` is `v2.4.0a1-30-g48d73e8`, **not** what is installed | ready | `gmpy2.version()` → `2.3.2`; `fac(20000)` = 77338 digits in 2.09 ms; `is_prime(2**127-1)` → True |
| flint | python-flint 0.9.0 over FLINT 3.6.0 (`flint.__FLINT_VERSION__`) | PyPI wheel; `/home/todd/Code/flint` is FLINT **3.7.0-dev** at `0fc4cb181`, unused by the wheel | ready | `fmpz_poly` mul → `x^3+x^2+x+1`; `fmpz_mat([[1,2],[3,4]]).det()` → `-2`; `arb.pi()` → `[3.14159265358979 +/- 3.34e-15]` |
| sympy | 1.14.0 | `/home/todd/Code/sympy` at `89ca05a` (clone has no tags; `git describe` gives a bare hash) | ready | `groebner([x²+y²-1, x-y], lex)` → `GroebnerBasis([x - y, 2*y**2 - 1], ...)` in 30.27 ms; `isprime(2**61-1)` → True |
| symbolica | 3.0.2 | `/home/todd/Code/symbolica` `238dc6136f8d8bce9e638c16ac63189ddc600911` | built | Probe binary from that checkout: `(1+x)^3*(x-1)^2` expand → `1+x-2*x^2-2*x^3+x^4+x^5`; `x^4-1` factor → `(-1+x)*(1+x)*(1+x^2)` |
| alkahest | 3.14.0 (`workspace.package.version`) | `/home/todd/Code/alkahest` `343b98600b7aae3c8e7b65178cb6bf17c67ace66` | built | Probe built in 2 m 13 s against sysroot FLINT; `parse("(x+1)^5")` → `(x + 1)⁵`; `ldd` shows `libflint.so.22` from the sysroot |
| symengine | 0.15.0 | PyPI wheel; `/home/todd/Code/symengine` at `b0921c4` | ready | `expand((a+b)^20)` → 21 terms; `diff(sin(a)*exp(b), a)` → `exp(b)*cos(a)` |
| ginacsym | ginacsympy 1.0.7 | PyPI wheel; `/home/todd/Code/ginacsym` at `44a79cb` | ready | `(x+1)**5` expand → `1+x**5+5*x**4+5*x+10*x**3+10*x**2`; `diff(sin(x)*exp(x), x)` → `sin(x)*exp(x)+exp(x)*cos(x)` |
| simplipy | 0.15.0.dev2 | `/home/todd/Code/simplipy` `441125dba2d774d1b716ef4313ffbf3b97d17afd` | built | `maturin build --release` → `simplipy-0.15.0.dev2-cp312-abi3-manylinux_2_38_x86_64.whl` (52.89 s); Rust probe `ac_simplify_proj(["*","x3","/","x3","x3"])` → `["x3"]` |
| cumodp | — | `/home/todd/Code/cumodp-2.0` (2.0, tarball, no `.git`) | **skipped: no_cuda** | No `nvcc`, no `nvidia-smi`, no `/dev/nvidia*`, no `/usr/local/cuda*`; only `/dev/dri/card0` + `renderD128` (Radeon 780M iGPU). `INSTALL` step 0 requires the CUDA toolkit and `nvcc -V` |
| msolve | 0.11.0 | `/home/todd/Code/msolve-0.11.0` (tarball, no `.git`) | built | `./configure --disable-openmp && make -j4` in 32.02 s; banner prints *"version 0.11.0"*; solved `input_files/bug-2nd-prime-bad.ms` (8 vars, 55 eqs) |
| giac | 2.1.0 | `/home/todd/Code/giac-2.1.0` (tarball, no `.git`) | built | `./configure --disable-fltk --disable-ao && make -j4` in 494.38 s; `icas --version` → `2.1.0`; `factor(x^4-1)` → `(x-1)*(x+1)*(x^2+1)` |
| numpy | 2.3.5 (Debian `1:2.3.5+ds-3ubuntu1`) | none | ready | `numpy.linalg.det([[1.,2.],[3.,4.]])` → `-2.0000000000000004` |

Provenance caveat, stated rather than guessed: the installed `gmpy2` (2.3.2),
`sympy` (1.14.0), `symengine` (0.15.0), `ginacsympy` (1.0.7) and `python-flint` (0.9.0)
are site-package installs. Their versions are read from the distributions themselves,
but they are **not** proven to be built from the sibling checkouts, and for gmpy2 they
provably are not (checkout is 2.4.0a1-dev). `git describe` inside the sympy clone yields
a bare hash because the clone carries no tags, so sympy's checkout version is not
determinable from git.

Two different FLINTs are in play and must not be conflated: **FLINT 3.6.0** inside the
python-flint wheel (statically bundled), and **FLINT 3.4.0** in the C sysroot used to
build msolve, giac and alkahest.

---

## 3. CUDA

```
$ which nvcc            → (nothing; "nvcc: command not found")
$ which nvidia-smi      → (nothing; "nvidia-smi: command not found")
$ ls /dev/nvidia*       → No such file or directory
$ ls -d /usr/local/cuda* /opt/cuda* → No such file or directory
$ ls -l /dev/dri        → card0, renderD128   (Radeon 780M iGPU, not NVIDIA)
$ lsmod | grep -i nvidia → (none)
```

cumodp is therefore skipped with reason **`no_cuda`**. This is a host limitation, not a
missing build recipe: `cumodp-2.0/INSTALL` step 0 requires the NVIDIA CUDA toolkit and
`nvcc -V`, and `check_nvidia_gpu.sh` in that tree is an empty (0-byte) file, so there is
no alternate path to a CPU build.

---

## 4. Build prerequisites and the local sysroot

### 4.1 Installed dev packages: none of the ones that matter

`dpkg -s` prints no `Status:` line for any of these, i.e. none is installed:

```
libgmp-dev, libmpfr-dev, libcln-dev, libreadline-dev, libflint-dev, libntl-dev, libmpc-dev
```

Only `zlib1g-dev` (`1:1.3.dfsg+really1.3.1-1ubuntu3.2`) is present. Header probe:

```
/usr/include/gmp.h                        MISSING
/usr/include/x86_64-linux-gnu/gmp.h       MISSING
/usr/include/mpfr.h                       MISSING
/usr/include/cln/*.h                      MISSING
/usr/include/readline/readline.h          MISSING
/usr/include/flint/flint.h                MISSING
```

Runtime shared objects *are* installed (`/usr/lib/x86_64-linux-gnu`): `libflint.so.22.0.0`,
`libgmp.so.10.5.0`, `libmpfr.so.6.2.2`, `libcln.so.6.0.7`, `libreadline.so.8.3`.

### 4.2 `apt-get download` works without root

```
$ cd /tmp/full_landscape/apttest && apt-get download libgmp-dev
Get:1 http://archive.ubuntu.com/ubuntu resolute/main amd64 libgmp-dev amd64 2:6.3.0+dfsg-5ubuntu2 [342 kB]
Fetched 342 kB in 5s (66.9 kB/s)
```
→ `libgmp-dev_2%3a6.3.0+dfsg-5ubuntu2_amd64.deb` (341530 bytes)

The same command succeeded for `libmpfr-dev` 4.2.2-3, `libcln-dev` 1.3.7-1build1,
`libreadline-dev` 8.3-4, `libflint-dev` 3.4.0-1, `libntl-dev` 11.5.1-1build1,
`libmpc-dev` 1.3.1-3, and the runtime packages `libflint22`, `libgmp10`, `libmpfr6`,
`libcln6`, `libreadline8t64` (note: `libreadline8` has **no candidate** on this distro),
`libmpc3`, `libntl44`, `libecm1`, `libgf2x3`. `apt-get install` was neither needed nor
attempted (no root); every package was fetched and unpacked with `dpkg-deb -x`.

### 4.3 Sysroot

Rebuild recipe (52 MB, reproducible, no root):

```
mkdir -p /tmp/full_landscape/sysroot/debs
cd /tmp/full_landscape/sysroot/debs
apt-get download libgmp-dev libmpfr-dev libcln-dev libreadline-dev libflint-dev \
                 libntl-dev libmpc-dev libflint22 libgmp10 libmpfr6 libcln6 \
                 libreadline8t64 libmpc3 libntl44 libecm1 libgf2x3
for d in *.deb; do dpkg-deb -x "$d" /tmp/full_landscape/sysroot; done
```

Contents (versions taken from the `.deb` filenames): FLINT **3.4.0**, GMP **6.3.0**,
MPFR **4.2.2**, CLN **1.3.7**, readline **8.3**, NTL **11.5.1**, MPC **1.3.1**,
ECM **7.0.6**, gf2x **1.3.0**. Linking against it works:

```
$ PKG_CONFIG_PATH=/tmp/full_landscape/sysroot/usr/lib/x86_64-linux-gnu/pkgconfig \
  pkg-config --modversion flint
3.4.0
$ gcc -I$S/usr/include probe_flint_ver.c -L$S/usr/lib/x86_64-linux-gnu \
      -Wl,-rpath,$S/usr/lib/x86_64-linux-gnu -lflint -lgmp -o probe && ./probe
FLINT_VERSION=3.4.0
flint_version=3.4.0
```

Two gotchas that cost a configure failure each and are worth keeping:

1. The runtime `.so` files must be inside the sysroot, not merely referenced by a
   symlink: `libflint.so → libflint.so.22.0.0` with the target still in `/usr/lib` makes
   `AC_SEARCH_LIBS(fmpz_add_ui, flint)` fail with *"FLINT library was not found"*.
2. `gmp.h` is in the multiarch dir, so both must be on the include path:
   `-I$S/usr/include -I$S/usr/include/x86_64-linux-gnu`.

---

## 5. Builds performed

All builds are out-of-tree copies under `/tmp/full_landscape/build`; no reference
checkout and no repo file outside this directory was modified. Parallelism was capped at
`make -j4` / `cargo -j2`.

| Build | Command | Time | Artifact | Verified by |
|---|---|---|---|---|
| msolve 0.11.0 | `./configure --disable-openmp && make -j4` | 32.02 s | `/tmp/full_landscape/build/msolve/.libs/msolve` (1.3 MB, rpath to sysroot) | `./msolve` banner + a real 8-var/55-eq input |
| giac 2.1.0 | `./configure --disable-fltk --disable-ao && make -j4` | 494.38 s (+0.67 s relink) | `/tmp/full_landscape/build/giac/src/.libs/icas`, `libgiac.so.0.0.0` (193 MB) | `icas --version` → 2.1.0; `factor(x^4-1)` |
| alkahest 3.14.0 | `cargo build --release -j2`, `ALKAHEST` probe with `features=["system-gmp"]` | 2 m 13 s | `/tmp/full_landscape/probe/akprobe/target/release/akprobe` | `parse("(x+1)^5")` → `(x + 1)⁵` |
| symbolica 3.0.2 | `cargo build --release -j2` with `[patch.crates-io]` | dependency tree built; incremental relink 1.05 s | `/tmp/full_landscape/probe/symprobe/target/release/symprobe` | expand and factor outputs above |
| simplipy 0.15.0.dev2 | `maturin build --release` (maturin 1.16.0) | 52.89 s | `…/target/wheels/simplipy-0.15.0.dev2-cp312-abi3-manylinux_2_38_x86_64.whl` | Rust probe `ac_simplify_proj` → `["x3"]` |

Build-time discoveries that the harnesses depend on:

* **giac** `./configure` aborts with *"Configure could not find required X11 libraries"*
  unless `--disable-fltk` is passed; `--disable-gui` alone is not enough. The final link
  of `aide`/`icas` fails with `libntl.so: undefined reference to gf2x_mul` until
  `libgf2x3` is added to the sysroot. At run time `icas` needs
  `LD_LIBRARY_PATH=/tmp/full_landscape/build/giac/src/.libs:/tmp/full_landscape/sysroot/usr/lib/x86_64-linux-gnu`
  (the libtool wrapper does not cover the sysroot, and `libgf2x` is a transitive
  dependency of `libntl`, so the executable's rpath is what resolves it).
  `icas` has no working `-q` / `-c` / `--help`: unknown flags are evaluated as
  expressions. The usable non-interactive form is stdin, e.g.
  `printf 'factor(x^4-1);\nquit;\n' | icas`, which emits prompts (`0>>`) alongside results.
  `--version` does work and prints `2.1.0`.
* **msolve** runs with no environment at all (rpath is baked in): `msolve -f input.ms`.
* **symbolica** cannot be built from a crate that merely depends on
  `path = "/home/todd/Code/symbolica"`: it requires `numerica ^3.1.0`, which is **not
  published on crates.io** (max published is 3.0.2). The checkout only resolves through
  its own `[patch.crates-io]` (`numerica = { path = "lib/numerica" }`, version 3.1.0).
  A standalone harness must repeat those two patches; `benchmarks/symbolica_bench/Cargo.toml`
  already does, so `cargo build --release --manifest-path benchmarks/symbolica_bench/Cargo.toml`
  is the working route. Symbolica also runs *restricted* without a key (prints a banner,
  clamps itself to one thread); `SYMBOLICA_HIDE_BANNER=1` suppresses the banner.
* **alkahest** finds FLINT through `FLINT_LIB_DIR` / `FLINT_INCLUDE_DIR` and pkg-config.
  The `system-gmp` feature links the sysroot GMP/MPFR instead of compiling GMP from
  source (GMP 6.3.0 / MPFR 4.2.2 satisfy its floors), which keeps the build at ~2 min.
* **simplipy**'s wheel compiles `_core` fine, but importing the Python package fails with
  `ModuleNotFoundError: No module named 'tqdm'` — `tqdm`, `platformdirs` and
  `huggingface_hub` are runtime-only deps that were not installed and were not pulled in
  by `pip install --no-deps`. The Rust API avoids that entirely: `Engine::from_paths` with
  the checked-in assets at `/home/todd/Code/simplipy/assets/engines/acj-4/{config.yaml,rules.json}`
  (4.1 MB, no network needed).

The Cargo registry on this host is the `rsproxy-sparse` mirror (declared in
`~/.cargo/config.toml` as a `[source.crates-io]` replacement). It is reachable and served
every other dependency; only the unpublished `numerica 3.1.0` failed, as described above.

---

## 6. Blockers

1. **cumodp is out of reach: `no_cuda`.** No `nvcc`, no `nvidia-smi`, no NVIDIA device
   node, no CUDA toolkit, no NVIDIA kernel module; the only GPU is the Radeon 780M iGPU
   behind `/dev/dri`. This cannot be worked around.
2. **No C/C++ dev packages are installed**, so msolve, giac and alkahest can only be
   built against the hand-assembled sysroot at `/tmp/full_landscape/sysroot`. That sysroot
   lives in `/tmp`; if it is cleared, every C-side build must be redone from the recipe in
   §4.3. Anything needing headers outside it (X11/FLTK for giac's GUI) stays out of reach,
   which is why giac is built `--disable-fltk` (CLI only).
3. **`numerica 3.1.0` is not on crates.io.** Symbolica builds only via the
   `[patch.crates-io]` paths into `/home/todd/Code/symbolica/lib/{numerica,graphica}`.
4. **Two FLINT versions**: python-flint carries FLINT 3.6.0 internally, while msolve,
   giac and alkahest link FLINT 3.4.0 from the sysroot. Cross-library flint comparisons
   are comparisons of different FLINT builds and should be labelled as such.
5. **simplipy needs its ruleset assets** (checked-in under
   `/home/todd/Code/simplipy/assets/engines/acj-4/`), and the Python packaging route also
   needs `tqdm`; the Rust route is self-contained.
6. **Resource pressure**: 13 GiB RAM with other agents active, giac occupies 1.9 GB on
   disk and takes ~8 min at `-j4`. Builds must stay serialised as the campaign rules
   require (`make -j4`, `cargo -j2`, one timing process at a time).
7. giac and msolve are **not installed system-wide**; the binaries live only under
   `/tmp/full_landscape/build/{giac,msolve}` and must be referenced by absolute path.
