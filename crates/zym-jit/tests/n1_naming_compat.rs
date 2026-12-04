//! N1 compatibility: the historical `CompiledExpr` name still aliases the
//! canonical `CompiledProgram`.

#![allow(deprecated)]

use zym_core::{Arena, RegionKind};
use zym_jit::{CompileOptions, CompiledExpr, CompiledProgram};

#[test]
fn compiled_expr_alias_compiles_and_evaluates() {
    let arena = Arena::new(1);
    let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
    let one = arena.int(RegionKind::Base, 1);
    let expr = arena.add(RegionKind::Base, &[x, one]);

    let legacy: CompiledExpr =
        CompiledExpr::compile(&arena, &[x], &[expr], CompileOptions::default())
            .expect("legacy compile");
    let canonical: CompiledProgram =
        CompiledProgram::compile(&arena, &[x], &[expr], CompileOptions::default())
            .expect("canonical compile");

    let mut legacy_out = [0.0f64; 1];
    let mut canonical_out = [0.0f64; 1];
    legacy
        .eval_point(&[41.0], &mut legacy_out)
        .expect("legacy eval");
    canonical
        .eval_point(&[41.0], &mut canonical_out)
        .expect("canonical eval");
    assert_eq!(legacy_out, canonical_out);
    assert_eq!(legacy_out[0], 42.0);
}
