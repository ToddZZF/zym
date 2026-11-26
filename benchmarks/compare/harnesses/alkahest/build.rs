//! Link the FLINT/GMP/MPFR built into the user-local alkahest dependency
//! prefix (see `run`). alkahest-cas emits `-lflint` unconditionally; the
//! search path and an rpath keep the binary runnable from the wrapper.

fn main() {
    println!("cargo:rerun-if-env-changed=ALKAHEST_PREFIX");
    let prefix = std::env::var("ALKAHEST_PREFIX")
        .unwrap_or_else(|_| "/home/todd/.cache/alkahest-deps/prefix".to_string());
    println!("cargo:rustc-link-search=native={prefix}/lib");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{prefix}/lib");
}
