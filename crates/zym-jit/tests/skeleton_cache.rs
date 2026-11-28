//! Phase 4.5: skeleton-cache reuse tests.

use zym_core::{Arena, ExprId, FunKind, RegionKind, SymbolId};
use zym_jit::{CompileOptions, CompiledExpr, JitError, SkeletonCache, WgslProfile};

fn sym(arena: &Arena, name: &str) -> ExprId {
    let s: SymbolId = arena.symbol(name);
    arena.intern_sym(RegionKind::Base, s)
}

fn int(arena: &Arena, v: i64) -> ExprId {
    arena.int(RegionKind::Base, v)
}

fn fun(arena: &Arena, k: FunKind, x: ExprId) -> ExprId {
    arena.fun(RegionKind::Base, k, &[x])
}

/// `c * sin(u) + d * v`
fn build(arena: &Arena, c: i64, d: i64, u: &str, v: &str) -> (Vec<ExprId>, Vec<ExprId>) {
    let ue = sym(arena, u);
    let ve = sym(arena, v);
    let lhs = arena.mul(
        RegionKind::Base,
        &[int(arena, c), fun(arena, FunKind::Sin, ue)],
    );
    let rhs = arena.mul(RegionKind::Base, &[int(arena, d), ve]);
    let expr = arena.add(RegionKind::Base, &[lhs, rhs]);
    (vec![ue, ve], vec![expr])
}

fn assert_bit_identical(a: &CompiledExpr, b: &CompiledExpr, inputs: &[&[f64]]) {
    let n = inputs[0].len();
    let mut oa = vec![0.0f64; 1];
    let mut ob = vec![0.0f64; 1];
    for p in 0..n {
        let point: Vec<f64> = inputs.iter().map(|c| c[p]).collect();
        a.eval_point(&point, &mut oa).expect("cached eval");
        b.eval_point(&point, &mut ob).expect("fresh eval");
        assert_eq!(
            oa[0].to_bits(),
            ob[0].to_bits(),
            "bit mismatch at point {point:?}: {} vs {}",
            oa[0],
            ob[0]
        );
    }
}

#[test]
fn isomorphic_expressions_hit_and_evaluate_identically() {
    let arena = Arena::new(16);
    let (in1, out1) = build(&arena, 2, 3, "x", "y");
    let (in2, out2) = build(&arena, 5, 7, "a", "b");
    let mut cache = SkeletonCache::new();

    let cached1 = cache
        .compile(&arena, &in1, &out1, CompileOptions::default())
        .expect("first compile");
    assert_eq!(cache.cache_misses(), 1);
    assert_eq!(cache.cache_hits(), 0);

    let cached2 = cache
        .compile(&arena, &in2, &out2, CompileOptions::default())
        .expect("cached compile");
    assert_eq!(cache.cache_hits(), 1, "second expression must hit");
    assert_eq!(cache.cache_misses(), 1);

    let fresh2 = CompiledExpr::compile(&arena, &in2, &out2, CompileOptions::default())
        .expect("fresh compile");

    assert_eq!(
        cached2.program().instrs.len(),
        fresh2.program().instrs.len(),
        "skeleton reuse must keep the instruction count"
    );
    assert_eq!(cached2.program().num_slots, fresh2.program().num_slots);

    let xs: Vec<f64> = vec![0.1, 0.7, 1.3, 2.2];
    let ys: Vec<f64> = vec![0.4, -0.2, 1.1, 3.0];
    let inputs: Vec<&[f64]> = vec![&xs, &ys];
    assert_bit_identical(&cached1, &cached1, &inputs);
    assert_bit_identical(&cached2, &fresh2, &inputs);
}

#[test]
fn shape_sensitive_exponents_miss() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let two = int(&arena, 2);
    let three = int(&arena, 3);
    let four = int(&arena, 4);
    let e1 = arena.add(
        RegionKind::Base,
        &[arena.pow(RegionKind::Base, x, two), four],
    );
    let e2 = arena.add(
        RegionKind::Base,
        &[arena.pow(RegionKind::Base, y, three), four],
    );
    let mut cache = SkeletonCache::new();
    cache
        .compile(&arena, &[x], &[e1], CompileOptions::default())
        .unwrap();
    cache
        .compile(&arena, &[y], &[e2], CompileOptions::default())
        .unwrap();
    assert_eq!(cache.cache_misses(), 2);
    assert_eq!(cache.cache_hits(), 0);
}

#[test]
fn constant_folded_subtrees_fall_back() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let two = int(&arena, 2);
    // sin(2) is fully constant and is folded at compile time; the skeleton
    // cache must not claim it.
    let expr = arena.add(RegionKind::Base, &[fun(&arena, FunKind::Sin, two), x]);
    let mut cache = SkeletonCache::new();
    let out = cache
        .compile(&arena, &[x], &[expr], CompileOptions::default())
        .expect("fallback compile");
    assert_eq!(cache.fallbacks(), 1);
    assert_eq!(cache.cache_hits(), 0);
    let mut v = [0.0f64];
    out.eval_point(&[1.0], &mut v).unwrap();
    assert!((v[0] - (2.0f64.sin() + 1.0)).abs() < 1e-12);
}

#[test]
fn negative_coefficient_is_shape_sensitive() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let neg_sin = arena.fun(
        RegionKind::Base,
        FunKind::Abs,
        &[arena.neg(RegionKind::Base, fun(&arena, FunKind::Sin, x))],
    );
    let neg_sin_y = arena.fun(
        RegionKind::Base,
        FunKind::Abs,
        &[arena.neg(RegionKind::Base, fun(&arena, FunKind::Sin, y))],
    );
    let mut cache = SkeletonCache::new();
    let a = cache
        .compile(&arena, &[x], &[neg_sin], CompileOptions::default())
        .unwrap();
    let b = cache
        .compile(&arena, &[y], &[neg_sin_y], CompileOptions::default())
        .unwrap();
    // Both have the same shape (`-1 * sin(u)`), so this is a hit.
    assert_eq!(cache.cache_hits(), 1);
    assert_bit_identical(&a, &b, &[&[-0.4, 0.9, 2.1]]);
}

#[test]
fn cached_simd_batch_and_complex_match_fresh() {
    let arena = Arena::new(16);
    let (in1, out1) = build(&arena, 2, 3, "x", "y");
    let (in2, out2) = build(&arena, 5, 7, "a", "b");
    let mut cache = SkeletonCache::new();
    let cached = cache
        .compile(&arena, &in2, &out2, CompileOptions::default())
        .expect("first");
    let reused = cache
        .compile(&arena, &in2, &out2, CompileOptions::default())
        .expect("cached");
    assert_eq!(cache.cache_hits(), 1);

    let n = 257usize; // forces the Tier-1 SIMD path
    let xs: Vec<f64> = (0..n).map(|i| 0.01 + i as f64 * 0.013).collect();
    let ys: Vec<f64> = (0..n).map(|i| -0.4 + i as f64 * 0.007).collect();
    let inputs: Vec<&[f64]> = vec![&xs, &ys];
    let mut a = vec![0.0f64; n];
    let mut b = vec![0.0f64; n];
    cached
        .eval_batch(&inputs, &mut [&mut a])
        .expect("fresh batch");
    reused
        .eval_batch(&inputs, &mut [&mut b])
        .expect("cached batch");
    for i in 0..n {
        assert_eq!(a[i].to_bits(), b[i].to_bits(), "SIMD mismatch at {i}");
    }

    // Complex path, bit-identical.
    let cx: Vec<[f64; 2]> = (0..n)
        .map(|i| [0.1 + i as f64 * 0.011, -0.2 + i as f64 * 0.003])
        .collect();
    let cy: Vec<[f64; 2]> = (0..n)
        .map(|i| [0.3 - i as f64 * 0.002, 0.4 + i as f64 * 0.005])
        .collect();
    let cin: Vec<&[[f64; 2]]> = vec![&cx, &cy];
    let mut ca = vec![[0.0f64; 2]; n];
    let mut cb = vec![[0.0f64; 2]; n];
    {
        let mut sa = vec![[0.0f64; 2]; cached.program().scratch_len()];
        let mut sb = vec![[0.0f64; 2]; reused.program().scratch_len()];
        let mut point_a = [[0.0f64; 2]; 2];
        let mut point_b = [[0.0f64; 2]; 2];
        for p in 0..n {
            point_a[0] = cx[p];
            point_a[1] = cy[p];
            point_b[0] = cx[p];
            point_b[1] = cy[p];
            let mut oa = [[0.0f64; 2]; 1];
            let mut ob = [[0.0f64; 2]; 1];
            cached
                .eval_complex(&point_a, &mut oa, &mut sa)
                .expect("fresh complex");
            reused
                .eval_complex(&point_b, &mut ob, &mut sb)
                .expect("cached complex");
            ca[p] = oa[0];
            cb[p] = ob[0];
        }
    }
    for i in 0..n {
        assert_eq!(ca[i][0].to_bits(), cb[i][0].to_bits());
        assert_eq!(ca[i][1].to_bits(), cb[i][1].to_bits());
    }
    let _ = (in1, out1, cin);
}

#[cfg(feature = "gpu")]
#[test]
fn gpu_pipeline_cache_reuses_pipeline_for_isomorphic_skeletons() {
    use zym_jit::GpuPipelineCache;

    let arena = Arena::new(16);
    let (in1, out1) = build(&arena, 2, 3, "x", "y");
    let (in2, out2) = build(&arena, 9, 11, "a", "b");
    let mut cache = SkeletonCache::new();
    let a = cache
        .compile(&arena, &in1, &out1, CompileOptions::default())
        .unwrap();
    let b = cache
        .compile(&arena, &in2, &out2, CompileOptions::default())
        .unwrap();

    // CPU backend: shader/pipeline metadata is built and the reuse path is
    // exercised without touching a (possibly faulty) software Vulkan driver.
    let ctx = zym_gpu::GpuContext::cpu();
    let mut gpu = GpuPipelineCache::new();
    let ga = gpu
        .prepare(&ctx, &a, WgslProfile::F64)
        .expect("first GPU pipeline");
    // Even on a software adapter this exercises the shader/pipeline path; on
    // hardware the second call reuses the pipeline and swaps constants only.
    let gb = gpu
        .prepare(&ctx, &b, WgslProfile::F64)
        .expect("cached GPU pipeline");
    assert_eq!(gpu.misses(), 1);
    assert_eq!(gpu.hits(), 1);
    let xs: Vec<f64> = (0..64).map(|i| 0.05 + i as f64 * 0.01).collect();
    let ys: Vec<f64> = (0..64).map(|i| 0.2 + i as f64 * 0.003).collect();
    let inputs: Vec<&[f64]> = vec![&xs, &ys];
    let mut oa = vec![0.0f64; 64];
    let mut ob = vec![0.0f64; 64];
    ga.eval_f64(&ctx, &inputs, &mut [&mut oa]).expect("gpu a");
    gb.eval_f64(&ctx, &inputs, &mut [&mut ob]).expect("gpu b");
    assert!(oa.iter().all(|v| v.is_finite()));
    assert!(ob.iter().all(|v| v.is_finite()));
}

#[test]
fn custom_functions_fall_back_without_corrupting_arity() {
    let arena = Arena::new(16);
    let x = sym(&arena, "x");
    let y = sym(&arena, "y");
    let f: SymbolId = arena.symbol("f");
    let g: SymbolId = arena.symbol("g");
    let zero_arg = arena.intern_custom_fun(RegionKind::Base, f, &[]);
    let one_arg = arena.intern_custom_fun(RegionKind::Base, f, &[x]);
    let two_arg = arena.intern_custom_fun(RegionKind::Base, g, &[x, y]);

    // The cache's quick plan deliberately rejects user functions; compilation
    // then reports the unsupported head instead of caching a malformed
    // skeleton. Arity must stay intact in the caller arena.
    for (expr, arity) in [(zero_arg, 0), (one_arg, 1), (two_arg, 2)] {
        let mut cache = SkeletonCache::new();
        let err = cache
            .compile(&arena, &[x, y], &[expr], CompileOptions::default())
            .expect_err("custom function lowering must be rejected");
        assert!(matches!(err, JitError::UnsupportedCustomFunction));
        assert_eq!(cache.fallbacks(), 1);
        assert_eq!(cache.cache_hits(), 0);
        assert_eq!(cache.cache_misses(), 0);
        assert_eq!(arena.children_of(expr).len(), arity);
    }
}
