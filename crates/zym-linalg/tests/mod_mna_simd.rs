//! lockstep Montgomery modular MNA parity against the scalar path.

use std::sync::Mutex;

use zym_core::Arena;
use zym_linalg::{
    set_mod_mna_simd_mode, solve_transfer_function_with_report, MnaSystem, SPoly, SimdMode,
};
use zym_poly::mpoly::MPoly;

fn poly_terms(p: &MPoly, big: &zym_core::BigArena) -> Vec<(u64, String)> {
    let mut vars = vec![0u64; 1];
    let mut out = Vec::with_capacity(p.len());
    for i in 0..p.len() {
        p.ctx.unpack(p.exps_of(i), &mut vars);
        out.push((vars[0], p.coeff_of(i).to_string_value(big)));
    }
    out.sort_unstable();
    out
}

static LOCK: Mutex<()> = Mutex::new(());

fn ladder(n: usize, big: &zym_core::BigArena) -> MnaSystem {
    let s = SPoly::s();
    let mut entries = Vec::new();
    for i in 0..n {
        let diag = s.add(
            &SPoly::constant(if i == 0 || i + 1 == n { 2 } else { 3 }),
            big,
        );
        entries.push((i, i, diag));
        if i > 0 {
            entries.push((i, i - 1, SPoly::constant(-1)));
        }
        if i + 1 < n {
            entries.push((i, i + 1, SPoly::constant(-1)));
        }
    }
    let mut j = vec![SPoly::zero(); n];
    j[0] = SPoly::constant(1);
    MnaSystem::from_entries(n, entries, j, big)
}

fn solve_pair(
    sys: &MnaSystem,
    mode: Option<SimdMode>,
    arena: &Arena,
) -> Result<(Vec<(u64, String)>, Vec<(u64, String)>), zym_linalg::MnaError> {
    set_mod_mna_simd_mode(mode);
    let report = solve_transfer_function_with_report(sys, sys.n() - 1, arena)?;
    let big = &arena.base_big;
    Ok((
        poly_terms(&report.transfer.num, big),
        poly_terms(&report.transfer.den, big),
    ))
}

#[test]
fn modular_mna_matches_scalar_bit_for_bit() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let arena = Arena::new(3);
    let big = &arena.base_big;
    for n in [10usize, 50, 100, 200] {
        let sys = ladder(n, big);
        let reference = solve_pair(&sys, Some(SimdMode::Off), &arena).expect("scalar");
        for mode in [SimdMode::Avx2, SimdMode::Avx512, SimdMode::Auto] {
            let got = solve_pair(&sys, Some(mode), &arena)
                .unwrap_or_else(|e| panic!("{n}-stage {mode:?}: {e:?}"));
            assert_eq!(got, reference, "{n}-stage {mode:?} differs from scalar");
        }
    }
    set_mod_mna_simd_mode(None);
}

#[test]
fn modular_mna_adversarial_pivots_match_scalar() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let arena = Arena::new(2);
    let big = &arena.base_big;
    let s = SPoly::s();
    let systems = [
        s.sub(&SPoly::constant(1), big),
        s.mul(&s, big).sub(&SPoly::constant(1), big),
    ];
    for (case, y) in systems.into_iter().enumerate() {
        let sys = MnaSystem::from_entries(1, vec![(0, 0, y)], vec![SPoly::constant(1)], big);
        let reference = solve_pair(&sys, Some(SimdMode::Off), &arena).expect("scalar");
        for mode in [SimdMode::Avx2, SimdMode::Avx512] {
            let got = solve_pair(&sys, Some(mode), &arena)
                .unwrap_or_else(|e| panic!("case {case} {mode:?}: {e:?}"));
            assert_eq!(got, reference, "case {case} {mode:?}");
        }
    }
    set_mod_mna_simd_mode(None);
}

#[test]
fn modular_mna_preserves_additive_shift_recovery() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let arena = Arena::new(2);
    let big = &arena.base_big;
    let mut q = SPoly::constant(1);
    for a in 2..=14 {
        q = q.mul(&SPoly::s().sub(&SPoly::constant(a), big), big);
    }
    let sys = MnaSystem::from_entries(1, vec![(0, 0, q)], vec![SPoly::constant(1)], big);
    let reference = solve_pair(&sys, Some(SimdMode::Off), &arena).expect("scalar");
    for mode in [SimdMode::Avx2, SimdMode::Avx512] {
        let got = solve_pair(&sys, Some(mode), &arena)
            .unwrap_or_else(|e| panic!("{mode:?} failed: {e:?}"));
        assert_eq!(got, reference, "{mode:?} shift recovery differs");
    }
    set_mod_mna_simd_mode(None);
}

/// Repeated roots in the numerator and denominator: the exact register step
/// must cancel the shared factor and still return the certified rational
/// function.
#[test]
fn modular_mna_cancels_common_factors() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let arena = Arena::new(2);
    let big = &arena.base_big;
    let s = SPoly::s();
    let one = SPoly::constant(1);
    let two = SPoly::constant(2);
    let s_plus_1 = s.add(&one, big);
    let s_plus_2 = s.add(&two, big);
    // y00 = (s+1)(s+2), y11 = (s+1); det = (s+1)^2 (s+2); x0 = 1/((s+1)(s+2))
    // so N0 = det*x0 = (s+1), D = (s+1)^2 (s+2): gcd (s+1) must cancel.
    let sys = MnaSystem::from_entries(
        2,
        vec![
            (0, 0, s_plus_1.mul(&s_plus_2, big)),
            (1, 1, s_plus_1.clone()),
        ],
        vec![one.clone(), one.clone()],
        big,
    );
    let reference = solve_pair(&sys, Some(SimdMode::Off), &arena).expect("scalar");
    let (num, den) = reference.clone();
    // Output node 1: N1 = det*x1 = (s+1)(s+2), D = (s+1)^2 (s+2), so the
    // exact positive-degree gcd (s+1)(s+2) must cancel down to 1/(s+1).
    assert_eq!(
        den,
        vec![(0u64, "1".to_string()), (1, "1".to_string())],
        "denominator after cancellation"
    );
    assert_eq!(num, vec![(0u64, "1".to_string())], "constant numerator");
    for mode in [SimdMode::Avx2, SimdMode::Avx512, SimdMode::Auto] {
        let got = solve_pair(&sys, Some(mode), &arena)
            .unwrap_or_else(|e| panic!("{mode:?} failed: {e:?}"));
        assert_eq!(got, reference, "{mode:?} differs from scalar");
    }
    set_mod_mna_simd_mode(None);
}

/// Co-prime numerator and denominator of positive degree (a bridged-T style
/// two-port): exercises the constant-free cancellation path.
#[test]
fn modular_mna_nonconstant_numerator_is_coprime() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let arena = Arena::new(2);
    let big = &arena.base_big;
    let s = SPoly::s();
    let one = SPoly::constant(1);
    // Y = [[s+2, 1], [1, s+3]], j = [1, 0] gives N = s+3, D = s^2+5s+5.
    let sys = MnaSystem::from_entries(
        2,
        vec![
            (0, 0, s.add(&SPoly::constant(2), big)),
            (0, 1, one.clone()),
            (1, 0, one.clone()),
            (1, 1, s.add(&SPoly::constant(3), big)),
        ],
        vec![one.clone(), SPoly::zero()],
        big,
    );
    let reference = solve_pair(&sys, Some(SimdMode::Off), &arena).expect("scalar");
    let (num, den) = reference.clone();
    // Output node 1 of Y = [[s+2, 1], [1, s+3]] with j = [1, 0]:
    // H(s) = -1 / (s^2 + 5s + 5), coprime numerator and denominator.
    assert_eq!(num, vec![(0u64, "-1".to_string())]);
    assert_eq!(
        den,
        vec![
            (0u64, "5".to_string()),
            (1, "5".to_string()),
            (2, "1".to_string())
        ]
    );
    for mode in [SimdMode::Avx2, SimdMode::Avx512] {
        let got = solve_pair(&sys, Some(mode), &arena)
            .unwrap_or_else(|e| panic!("{mode:?} failed: {e:?}"));
        assert_eq!(got, reference, "{mode:?} differs from scalar");
    }
    set_mod_mna_simd_mode(None);
}

#[test]
fn mod_mna_width_matches_the_replay_lane_count() {
    assert_eq!(zym_linalg::mod_mna_width(SimdMode::Off), 1);
    assert_eq!(zym_linalg::mod_mna_width(SimdMode::Auto), 1);
    assert_eq!(zym_linalg::mod_mna_width(SimdMode::Avx2), 8);
    assert_eq!(zym_linalg::mod_mna_width(SimdMode::Avx512), 16);
}
