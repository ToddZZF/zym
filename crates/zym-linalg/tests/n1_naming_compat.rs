//! N1 compatibility: unified SIMD aliases and the linalg `GuardedSolution`
//! spelling.

#![allow(deprecated)]

#[test]
fn simd_mode_aliases_and_mod_mna_width() {
    let _: zym_linalg::ModMnaSimdMode = zym_core::SimdMode::Auto;
    assert_eq!(zym_linalg::mod_mna_width(zym_core::SimdMode::Off), 1);
    assert_eq!(zym_linalg::mod_mna_width(zym_core::SimdMode::Avx2), 8);
    assert_eq!(zym_linalg::mod_mna_width(zym_core::SimdMode::Avx512), 16);
}

#[test]
fn guarded_solution_alias_is_the_guarded_solve_result() {
    let result = zym_linalg::GuardedSolution {
        solution: Vec::new(),
        non_degeneracy: Vec::new(),
    };
    let canonical: zym_linalg::GuardedSolveResult = result;
    assert!(canonical.solution.is_empty());
}
