//! Structural tests for the pure-Rust Wasm emitter.
//!
//! Numeric parity is exercised end-to-end by the Node micro-JIT suite; these
//! tests validate the emitted binaries with `wasm-tools` when it is available
//! and cover the mode/opcode gate matrix.

use std::path::PathBuf;
use std::process::Command;

use zym_core::{Arena, ExprId, RegionKind};
use zym_jit::compile_multi;
use zym_jit::wasm_codegen::{emit_wasm_module, WasmEmitConfig, WasmKernelMode};

const B: RegionKind = RegionKind::Base;

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(B, v)
}

fn mul(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.mul(B, xs)
}

fn add(arena: &Arena, xs: &[ExprId]) -> ExprId {
    arena.add(B, xs)
}

fn recip(arena: &Arena, x: ExprId) -> ExprId {
    arena.pow(B, x, int(arena, -1))
}

struct Rlc {
    s_sym: zym_core::SymbolId,
    r1_sym: zym_core::SymbolId,
    r2_sym: zym_core::SymbolId,
    c_sym: zym_core::SymbolId,
    h: ExprId,
    dh_r1: ExprId,
    dh_c: ExprId,
}

fn rlc(arena: &Arena) -> Rlc {
    let s_sym = arena.symbol("s");
    let r1_sym = arena.symbol("R1");
    let r2_sym = arena.symbol("R2");
    let c_sym = arena.symbol("C");
    let s = arena.intern_sym(B, s_sym);
    let r1 = arena.intern_sym(B, r1_sym);
    let r2 = arena.intern_sym(B, r2_sym);
    let c = arena.intern_sym(B, c_sym);
    // H = R1*R2/(R1 + R2 + s*C*R1*R2)
    let den = add(arena, &[r1, r2, mul(arena, &[s, c, r1, r2])]);
    let num = mul(arena, &[r1, r2]);
    let h = mul(arena, &[num, recip(arena, den)]);
    let dh_r1 = mul(arena, &[r2, recip(arena, den)]);
    let dh_c = arena.neg(B, mul(arena, &[s, num, recip(arena, powi(arena, den, 2))]));
    Rlc {
        h,
        dh_r1,
        dh_c,
        s_sym,
        r1_sym,
        r2_sym,
        c_sym,
    }
}

fn powi(arena: &Arena, x: ExprId, k: i64) -> ExprId {
    arena.pow(B, x, int(arena, k))
}

fn validate(bytes: &[u8], tag: &str) {
    assert!(bytes.starts_with(b"\0asm\x01\0\0\0"), "{tag}: bad magic");
    let Some(tool) = wasm_tools() else {
        return;
    };
    let path: PathBuf =
        std::env::temp_dir().join(format!("zym_w2_{}_{}.wasm", std::process::id(), tag));
    std::fs::write(&path, bytes).expect("write emitted wasm");
    let output = Command::new(tool)
        .args(["validate", "--features", "all"])
        .arg(&path)
        .output()
        .expect("run wasm-tools validate");
    let _ = std::fs::remove_file(&path);
    assert!(
        output.status.success(),
        "{tag}: wasm-tools validate failed (len {}):\n{}\nhex={}",
        bytes.len(),
        String::from_utf8_lossy(&output.stderr),
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    );
}

fn wasm_tools() -> Option<&'static str> {
    static PATH: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    *PATH.get_or_init(|| {
        let candidates = ["wasm-tools", "/home/todd/.cargo/bin/wasm-tools"];
        for candidate in candidates {
            if Command::new(candidate)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
            {
                return Some(candidate);
            }
        }
        None
    })
}

#[test]
fn emits_real_program_scalar_and_simd() {
    let arena = Arena::new(8);
    let r = rlc(&arena);
    let prog = compile_multi(
        &arena,
        &[r.h, r.dh_r1, r.dh_c],
        &[r.s_sym],
        &[r.r1_sym, r.r2_sym, r.c_sym],
    )
    .expect("compile");
    for simd in [false, true] {
        let emitted = emit_wasm_module(
            &prog,
            WasmEmitConfig {
                mode: WasmKernelMode::Real,
                simd128: simd,
            },
        )
        .expect("emit")
        .expect("supported");
        assert!(
            emitted.math_imports.is_empty(),
            "rational program must not import Math helpers"
        );
        validate(&emitted.bytes, &format!("real_simd_{simd}"));
    }
}

#[test]
fn emits_complex_soa_and_aos() {
    let arena = Arena::new(8);
    let r = rlc(&arena);
    let prog = compile_multi(
        &arena,
        &[r.h, r.dh_r1, r.dh_c],
        &[r.s_sym],
        &[r.r1_sym, r.r2_sym, r.c_sym],
    )
    .expect("compile");
    for mode in [WasmKernelMode::ComplexSoa, WasmKernelMode::ComplexAos] {
        for simd in [false, true] {
            let emitted = emit_wasm_module(
                &prog,
                WasmEmitConfig {
                    mode,
                    simd128: simd,
                },
            )
            .expect("emit")
            .expect("complex algebraic program is supported");
            assert!(emitted.math_imports.is_empty());
            validate(&emitted.bytes, &format!("{mode:?}_simd_{simd}"));
        }
    }
}

#[test]
fn emits_transcendental_real_with_math_imports() {
    let arena = Arena::new(8);
    let x = arena.intern_sym(B, arena.symbol("x"));
    let one = int(&arena, 1);
    let sin = arena.fun(B, zym_core::FunKind::Sin, &[x]);
    let cos = arena.fun(B, zym_core::FunKind::Cos, &[x]);
    let exp = arena.fun(B, zym_core::FunKind::Exp, &[x]);
    let log = arena.fun(B, zym_core::FunKind::Log, &[add(&arena, &[x, one])]);
    let sqrt = arena.fun(
        B,
        zym_core::FunKind::Sqrt,
        &[add(&arena, &[mul(&arena, &[x, x]), one])],
    );
    let expr = add(&arena, &[sin, cos, exp, log, sqrt]);
    let x_sym = arena.symbol("x");
    let prog = compile_multi(&arena, &[expr], &[x_sym], &[]).expect("compile");
    // simd128 is requested but transcendental-heavy programs are emitted as
    // scalar kernels; the module must still validate and list its imports.
    let emitted = emit_wasm_module(
        &prog,
        WasmEmitConfig {
            mode: WasmKernelMode::Real,
            simd128: true,
        },
    )
    .expect("emit")
    .expect("supported");
    assert!(emitted.math_imports.contains(&"sin"));
    assert!(emitted.math_imports.contains(&"cos"));
    assert!(emitted.math_imports.contains(&"exp"));
    assert!(emitted.math_imports.contains(&"log"));
    validate(&emitted.bytes, "transcendental");
}

#[test]
fn emits_powi_program() {
    let arena = Arena::new(8);
    let x = arena.intern_sym(B, arena.symbol("x"));
    let expr = add(
        &arena,
        &[powi(&arena, x, 5), powi(&arena, x, -3), powi(&arena, x, 0)],
    );
    let x_sym = arena.symbol("x");
    let prog = compile_multi(&arena, &[expr], &[x_sym], &[]).expect("compile");
    for simd in [false, true] {
        let emitted = emit_wasm_module(
            &prog,
            WasmEmitConfig {
                mode: WasmKernelMode::Real,
                simd128: simd,
            },
        )
        .expect("emit")
        .expect("powi supported");
        validate(&emitted.bytes, &format!("powi_simd_{simd}"));
    }
}

#[test]
fn emits_zero_var_constant() {
    let arena = Arena::new(2);
    let seven = int(&arena, 7);
    let prog = compile_multi(&arena, &[seven], &[], &[]).expect("compile");
    let emitted = emit_wasm_module(
        &prog,
        WasmEmitConfig {
            mode: WasmKernelMode::Real,
            simd128: true,
        },
    )
    .expect("emit")
    .expect("constant program");
    validate(&emitted.bytes, "constant");
}

#[test]
fn complex_transcendental_falls_back_cleanly() {
    let arena = Arena::new(4);
    let x = arena.intern_sym(B, arena.symbol("x"));
    let sin = arena.fun(B, zym_core::FunKind::Sin, &[x]);
    let x_sym = arena.symbol("x");
    let prog = compile_multi(&arena, &[sin], &[x_sym], &[]).expect("compile");
    let emitted = emit_wasm_module(
        &prog,
        WasmEmitConfig {
            mode: WasmKernelMode::ComplexSoa,
            simd128: true,
        },
    )
    .expect("emit");
    assert!(emitted.is_none(), "complex sin must fall back");
}

#[test]
fn emits_hypot2_and_logsumexp2() {
    let arena = Arena::new(8);
    let a_sym = arena.symbol("a");
    let b_sym = arena.symbol("b");
    let a = arena.intern_sym(B, a_sym);
    let b = arena.intern_sym(B, b_sym);
    let a2 = powi(&arena, a, 2);
    let b2 = powi(&arena, b, 2);
    let sum = add(&arena, &[a2, b2]);
    let hypot = arena.fun(B, zym_core::FunKind::Sqrt, &[sum]);
    let prog = compile_multi(&arena, &[hypot], &[a_sym, b_sym], &[]).expect("compile");
    for simd in [false, true] {
        let emitted = emit_wasm_module(
            &prog,
            WasmEmitConfig {
                mode: WasmKernelMode::Real,
                simd128: simd,
            },
        )
        .expect("emit")
        .expect("hypot supported");
        if let Err(e) = validate_bytes(&emitted.bytes) {
            std::fs::write("/tmp/zym_hypot.wasm", &emitted.bytes).ok();
            panic!("hypot simd={simd}: {e}");
        }
    }

    let ea = arena.fun(B, zym_core::FunKind::Exp, &[a]);
    let eb = arena.fun(B, zym_core::FunKind::Exp, &[b]);
    let lse = arena.fun(B, zym_core::FunKind::Log, &[add(&arena, &[ea, eb])]);
    let prog = compile_multi(&arena, &[lse], &[a_sym, b_sym], &[]).expect("compile");
    for simd in [false, true] {
        let emitted = emit_wasm_module(
            &prog,
            WasmEmitConfig {
                mode: WasmKernelMode::Real,
                simd128: simd,
            },
        )
        .expect("emit")
        .expect("logsumexp supported");
        if let Err(e) = validate_bytes(&emitted.bytes) {
            std::fs::write("/tmp/zym_lse.wasm", &emitted.bytes).ok();
            panic!("logsumexp simd={simd}: {e}");
        }
    }
}

fn validate_bytes(bytes: &[u8]) -> Result<(), String> {
    let Some(tool) = wasm_tools() else {
        return Ok(());
    };
    let path = std::env::temp_dir().join(format!("zym_w2_h_{}.wasm", std::process::id()));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let output = Command::new(tool)
        .args(["validate", "--features", "all"])
        .arg(&path)
        .output()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&path);
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}
