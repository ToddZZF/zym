//! Phase 6A.1: native `ExtKind::Parallel` lowering across every JIT backend.

use zym_core::coeff::fp30::PRIME_469762049;
use zym_core::{Arena, ExprId, RegionKind};
use zym_jit::*;

const B: RegionKind = RegionKind::Base;

fn sym(arena: &Arena, name: &str) -> ExprId {
    arena.intern_sym(B, arena.symbol(name))
}

fn powi(arena: &Arena, base: ExprId, k: i64) -> ExprId {
    let e = arena.int(B, k);
    arena.pow(B, base, e)
}

fn validate_wgsl(src: &str) {
    let module = naga::front::wgsl::parse_str(src)
        .unwrap_or_else(|e| panic!("WGSL parse failed: {e:?}\n---\n{src}"));
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .unwrap_or_else(|e| panic!("WGSL validation failed: {e:?}\n---\n{src}"));
}

/// Six-branch RLC ladder in `Parallel` form plus its `N / D` rational twin.
fn rlc_network(arena: &Arena) -> (Vec<ExprId>, ExprId, ExprId) {
    let r1 = sym(arena, "R1");
    let r2 = sym(arena, "R2");
    let r3 = sym(arena, "R3");
    let r4 = sym(arena, "R4");
    let l = sym(arena, "L");
    let c = sym(arena, "C");
    let s = sym(arena, "s");

    let z4 = arena.mul(B, &[s, l]);
    let sc = arena.mul(B, &[s, c]);
    let z5 = powi(arena, sc, -1);
    let branches = vec![r1, r2, r3, z4, z5, r4];
    let parallel = arena.parallel(B, &branches);

    // 1 / (sum_i 1/z_i) written as the symbolic rational N / D:
    // N = prod z_i, D = sum_i prod_{j != i} z_j.
    let n = branches.len();
    let mut den_terms = Vec::with_capacity(n);
    for skip in 0..n {
        let factors: Vec<ExprId> = branches
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != skip)
            .map(|(_, &id)| id)
            .collect();
        den_terms.push(arena.mul(B, &factors));
    }
    let num = arena.mul(B, &branches);
    let den = arena.add(B, &den_terms);
    let inv_den = powi(arena, den, -1);
    let rational = arena.mul(B, &[num, inv_den]);

    (vec![r1, r2, r3, r4, l, c, s], parallel, rational)
}

fn assert_rel(a: f64, b: f64, what: &str) {
    let scale = a.abs().max(b.abs()).max(1e-300);
    assert!(
        (a - b).abs() / scale < 1e-12,
        "{what}: {a} vs {b} (rel {})",
        (a - b).abs() / scale
    );
}

#[test]
fn parallel_lower_is_compact_and_numerically_identical_on_real_batch() {
    let arena = Arena::new(4);
    let (inputs, parallel, rational) = rlc_network(&arena);
    let opts = CompileOptions::default();
    let p_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[parallel])
        .unwrap();
    let r_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[rational])
        .unwrap();
    assert!(
        p_prog.ssa_count() < r_prog.ssa_count(),
        "Parallel must lower to fewer instructions ({} vs {})",
        p_prog.ssa_count(),
        r_prog.ssa_count()
    );

    let n_pts = 64usize;
    let r1 = vec![10.0f64; n_pts];
    let r2 = vec![22.0f64; n_pts];
    let r3 = vec![33.0f64; n_pts];
    let r4 = vec![47.0f64; n_pts];
    let l = vec![1e-3f64; n_pts];
    let c = vec![1e-6f64; n_pts];
    let s: Vec<f64> = (0..n_pts)
        .map(|i| 0.5 + 7.0 * i as f64 / n_pts as f64)
        .collect();
    let in_refs: Vec<&[f64]> = vec![&r1, &r2, &r3, &r4, &l, &c, &s];
    let mut out_p = vec![0.0f64; n_pts];
    let mut out_r = vec![0.0f64; n_pts];
    p_prog.eval_batch(&in_refs, &mut [&mut out_p]).unwrap();
    r_prog.eval_batch(&in_refs, &mut [&mut out_r]).unwrap();
    for i in 0..n_pts {
        assert_rel(out_p[i], out_r[i], &format!("real batch point {i}"));
    }
}

#[test]
fn parallel_complex_bode_matches_rational_form() {
    let arena = Arena::new(4);
    let (inputs, parallel, rational) = rlc_network(&arena);
    let opts = CompileOptions::default();
    let p_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[parallel])
        .unwrap();
    let r_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[rational])
        .unwrap();

    let n_pts = 128usize;
    let real_col = |v: f64| vec![v; n_pts];
    let r1 = real_col(10.0);
    let r2 = real_col(22.0);
    let r3 = real_col(33.0);
    let r4 = real_col(47.0);
    let l = real_col(1e-3);
    let c = real_col(1e-6);
    let s_re = vec![0.0f64; n_pts];
    let s_im: Vec<f64> = (0..n_pts)
        .map(|i| {
            let f = 10.0f64 * 1.07f64.powi(i as i32 / 8);
            std::f64::consts::TAU * f
        })
        .collect();
    let zero = vec![0.0f64; n_pts];
    let in_re: Vec<&[f64]> = vec![&r1, &r2, &r3, &r4, &l, &c, &s_re];
    let in_im: Vec<&[f64]> = vec![&zero, &zero, &zero, &zero, &zero, &zero, &s_im];

    let mut p_re = vec![0.0f64; n_pts];
    let mut p_im = vec![0.0f64; n_pts];
    let mut r_re = vec![0.0f64; n_pts];
    let mut r_im = vec![0.0f64; n_pts];
    p_prog
        .eval_complex_batch_soa(&in_re, &in_im, &mut [&mut p_re], &mut [&mut p_im])
        .unwrap();
    r_prog
        .eval_complex_batch_soa(&in_re, &in_im, &mut [&mut r_re], &mut [&mut r_im])
        .unwrap();
    for i in 0..n_pts {
        assert_rel(p_re[i], r_re[i], &format!("Bode re point {i}"));
        assert_rel(p_im[i], r_im[i], &format!("Bode im point {i}"));
    }
}

#[test]
fn parallel_scalar_and_complex_interpreter_paths_agree() {
    let arena = Arena::new(4);
    let (inputs, parallel, rational) = rlc_network(&arena);
    let opts = CompileOptions::default();
    let p_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[parallel])
        .unwrap();
    let r_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[rational])
        .unwrap();

    let vals = [10.0, 22.0, 33.0, 47.0, 1e-3, 1e-6, 3.0];
    let mut out_p = [0.0f64];
    let mut out_r = [0.0f64];
    let mut p_scratch = vec![0.0f64; p_prog.scratch_len()];
    let mut r_scratch = vec![0.0f64; r_prog.scratch_len()];
    p_prog
        .eval_scalar(&vals, &mut out_p, &mut p_scratch)
        .unwrap();
    r_prog
        .eval_scalar(&vals, &mut out_r, &mut r_scratch)
        .unwrap();
    assert_rel(out_p[0], out_r[0], "scalar");

    let z = [0.0, 4.0];
    let mut cin = [[10.0, 0.0]; 7];
    cin[1] = [22.0, 0.0];
    cin[2] = [33.0, 0.0];
    cin[3] = [47.0, 0.0];
    cin[4] = [1e-3, 0.0];
    cin[5] = [1e-6, 0.0];
    cin[6] = z;
    let mut cp = [[0.0, 0.0]];
    let mut cr = [[0.0, 0.0]];
    let mut cps = vec![[0.0, 0.0]; p_prog.scratch_len()];
    let mut crs = vec![[0.0, 0.0]; r_prog.scratch_len()];
    p_prog.eval_complex(&cin, &mut cp, &mut cps).unwrap();
    r_prog.eval_complex(&cin, &mut cr, &mut crs).unwrap();
    assert_rel(cp[0][0], cr[0][0], "complex re");
    assert_rel(cp[0][1], cr[0][1], "complex im");
}

#[test]
fn parallel_lowers_identically_under_fp30() {
    let arena = Arena::new(4);
    let (inputs, parallel, rational) = rlc_network(&arena);
    let opts = CompileOptions::default().with_fp30(PRIME_469762049);
    let p_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[parallel])
        .unwrap();
    let r_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[rational])
        .unwrap();
    assert!(p_prog.is_modular() && r_prog.is_modular());

    let p = PRIME_469762049.p as u32;
    let mut vals = [7u32, 11, 13, 17, 19, 23, 29];
    for _ in 0..32 {
        for v in &mut vals {
            *v = (*v as u64 * 31 % p as u64) as u32;
        }
        let mut po = [0u32];
        let mut ro = [0u32];
        let mut ps = vec![0u32; p_prog.scratch_len()];
        let mut rs = vec![0u32; r_prog.scratch_len()];
        p_prog
            .eval_fp30(&vals, &mut po, &mut ps, &PRIME_469762049)
            .unwrap();
        r_prog
            .eval_fp30(&vals, &mut ro, &mut rs, &PRIME_469762049)
            .unwrap();
        assert_eq!(po[0], ro[0], "Fp30 parallel vs rational");
    }
}

#[test]
fn parallel_wgsl_emits_and_validates() {
    let arena = Arena::new(4);
    let (inputs, parallel, rational) = rlc_network(&arena);
    let opts = CompileOptions::default();
    let p_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[parallel])
        .unwrap();
    let r_prog = Compiler::new(opts)
        .compile(&arena, &inputs, &[rational])
        .unwrap();

    let p_src = emit_wgsl(&p_prog, WgslProfile::F64).unwrap();
    let r_src = emit_wgsl(&r_prog, WgslProfile::F64).unwrap();
    assert!(p_src.contains("1.0 / "));
    assert!(
        p_prog.ssa_count() < r_prog.ssa_count(),
        "WGSL parallel must stay compact"
    );
    validate_wgsl(&p_src);
    validate_wgsl(&r_src);
}
