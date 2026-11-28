//! Structure-keyed [`FlatProgram`] reuse ("skeleton cache").
//!
//! SimpliPy's `to_skeleton` separates a DAG's topology from its numeric
//! literals. This module adapts the same idea to the JIT pipeline: expressions
//! that differ only in coefficient values or input names share one lowered
//! `FlatProgram` (CPE plan and physical slot allocation included). A cache hit
//! clones the stored template and patches its `consts` pool — no re-lowering
//! and no shader recompilation are performed.
//!
//! ## What is cacheable
//!
//! The cache is restricted to expressions where the lowering *shape* cannot
//! depend on a numeric value:
//!
//! * no fully constant composite subtree (those are folded by `try_fold`, and
//!   the folded value would have to be recomputed);
//! * a constant `Mul` coefficient `-1` is shape-sensitive (lowered to `Neg`)
//!   and is part of the cache key; other coefficients are patchable;
//! * a constant `Pow` exponent is shape-sensitive (`Powi`/`Recip`/`Square`/
//!   `Powf` selection) and is part of the cache key;
//! * `Fp30` programs are not cached (their constants live in Montgomery form).
//!
//! Expressions outside this class fall back to a normal fresh compile.
//!
//! The cache is deliberately bounded (`max_entries`, 256 by default). It only
//! reuses instruction templates: `output_slots`, `num_slots`, `instrs`, and
//! `output_ssa` are identical for a hit, so accumulated `cache_hits` and the
//! cache-stats API make reuse observable.

use hashbrown::{HashMap, HashSet};
use zym_core::{Arena, ExprId, Op, RegionKind};

use crate::ir::{coeff_to_f64, compile, CompileOptions, FlatProgram};
use crate::{CompiledExpr, JitError};

/// Denominator of the rational sentinel family used for patchable constants.
/// Primes keep every sentinel in lowest terms and distinct in `f64`.
const SENTINEL_DEN: i64 = 104_729;
/// Numerator offset of the first sentinel.
const SENTINEL_OFFSET: i64 = 1_000;

/// Default bounded cache size.
pub const DEFAULT_SKELETON_CACHE_ENTRIES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    structure: u64,
    shape: u64,
    n_inputs: u16,
    n_outputs: u16,
    flags: u8,
}

struct Entry {
    template: FlatProgram,
    /// `consts` index for each patchable occurrence.
    patch_slots: Vec<u16>,
}

/// A bounded cache of skeleton-keyed lowered programs.
pub struct SkeletonCache {
    entries: HashMap<Key, Entry>,
    hits: u64,
    misses: u64,
    fallbacks: u64,
    max_entries: usize,
}

impl Default for SkeletonCache {
    fn default() -> Self {
        Self::new()
    }
}

impl SkeletonCache {
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_SKELETON_CACHE_ENTRIES)
    }

    pub fn with_capacity(max_entries: usize) -> Self {
        Self {
            entries: HashMap::new(),
            hits: 0,
            misses: 0,
            fallbacks: 0,
            max_entries: max_entries.max(1),
        }
    }

    /// Successful skeleton hits (a lowered template was reused).
    pub fn cache_hits(&self) -> u64 {
        self.hits
    }

    /// Misses that produced a new cache entry.
    pub fn cache_misses(&self) -> u64 {
        self.misses
    }

    /// Expressions that were not skeleton-cacheable and used a fresh compile.
    pub fn fallbacks(&self) -> u64 {
        self.fallbacks
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Compiles `outputs` over `inputs`, reusing a lowered template when the
    /// skeleton (topology + shape-sensitive literals) matches.
    pub fn compile(
        &mut self,
        arena: &Arena,
        inputs: &[ExprId],
        outputs: &[ExprId],
        opts: CompileOptions,
    ) -> Result<CompiledExpr, JitError> {
        if opts.fp30_prime.is_some() || outputs.is_empty() {
            self.fallbacks += 1;
            return CompiledExpr::compile(arena, inputs, outputs, opts);
        }
        let Some(quick) = quick_plan(arena, inputs, outputs) else {
            self.fallbacks += 1;
            return CompiledExpr::compile(arena, inputs, outputs, opts);
        };
        let key = Key {
            structure: quick.structure,
            shape: quick.shape,
            n_inputs: inputs.len().min(u16::MAX as usize) as u16,
            n_outputs: outputs.len().min(u16::MAX as usize) as u16,
            flags: option_flags(opts),
        };

        if let Some(entry) = self.entries.get(&key) {
            self.hits += 1;
            let mut program = entry.template.clone();
            for (slot, value) in entry.patch_slots.iter().zip(quick.values.iter()) {
                program.consts[*slot as usize] = *value;
            }
            return Ok(CompiledExpr::from_program_with_options(program, opts)
                .with_skeleton_key(Some(key_id(&key))));
        }

        let Some(plan) = build_plan(arena, inputs, outputs) else {
            self.fallbacks += 1;
            return CompiledExpr::compile(arena, inputs, outputs, opts);
        };
        debug_assert_eq!(quick.values.len(), plan.values.len());
        debug_assert!(quick
            .values
            .iter()
            .zip(plan.values.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));

        // Fresh skeleton lowering.
        let flat = compile(
            arena,
            &plan.input_placeholders,
            &plan.output_placeholders,
            opts,
        )?;
        let Some(patch_slots) = locate_sentinels(&flat, &plan.sentinels) else {
            // Sentinel collision or unexpected lowering shape: return the
            // fresh compile without caching.
            self.fallbacks += 1;
            return Ok(CompiledExpr::from_program_with_options(flat, opts));
        };

        let mut program = flat.clone();
        for (slot, value) in patch_slots.iter().zip(plan.values.iter()) {
            program.consts[*slot as usize] = *value;
        }

        if self.entries.len() >= self.max_entries {
            // Bounded memory: a simple reset is predictable and keeps the
            // cache lock-free of an LRU clock.
            self.entries.clear();
        }
        self.misses += 1;
        self.entries.insert(
            key,
            Entry {
                template: flat,
                patch_slots,
            },
        );
        Ok(CompiledExpr::from_program_with_options(program, opts)
            .with_skeleton_key(Some(key_id(&key))))
    }
}

fn key_id(key: &Key) -> u64 {
    key.structure ^ key.shape.rotate_left(23)
}

const fn option_flags(opts: CompileOptions) -> u8 {
    (opts.enable_cpe as u8) | ((opts.enable_fma as u8) << 1) | ((opts.enable_slot_reuse as u8) << 2)
}

fn locate_sentinels(flat: &FlatProgram, sentinels: &[f64]) -> Option<Vec<u16>> {
    let mut slots = Vec::with_capacity(sentinels.len());
    for &s in sentinels {
        let bits = s.to_bits();
        let mut found = None;
        for (i, &c) in flat.consts.iter().enumerate() {
            if c.to_bits() == bits {
                if found.is_some() {
                    // A sentinel must map to exactly one pool entry.
                    return None;
                }
                found = Some(i as u16);
            }
        }
        slots.push(found?);
    }
    Some(slots)
}

struct Plan {
    input_placeholders: Vec<ExprId>,
    output_placeholders: Vec<ExprId>,
    /// Patchable constants in occurrence order (actual f64 values).
    values: Vec<f64>,
    /// Distinct sentinel values used while lowering the template.
    sentinels: Vec<f64>,
}

fn mix(a: u64, b: u64) -> u64 {
    (a ^ b).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17)
}

/// Returns `true` when the lowering shape cannot depend on a numeric value
/// beyond the handled roles.
fn cacheable(arena: &Arena, inputs: &[ExprId], outputs: &[ExprId]) -> bool {
    let mut input_set: HashMap<ExprId, ()> = HashMap::with_capacity(inputs.len());
    for &i in inputs {
        input_set.insert(i, ());
    }
    // `const_node[id]`: subtree contains no symbols, no inputs, and no
    // non-constant leaves.
    let mut const_node: HashMap<ExprId, bool> = HashMap::new();
    let mut stack: Vec<(ExprId, bool)> = Vec::new();
    for &out in outputs {
        stack.push((out, false));
    }
    while let Some((id, ready)) = stack.pop() {
        if input_set.contains_key(&id) {
            const_node.insert(id, false);
            continue;
        }
        if !ready {
            if const_node.contains_key(&id) {
                continue;
            }
            let children = arena.children_of(id);
            if children.is_empty() {
                const_node.insert(id, matches!(arena.op(id), Op::Zero | Op::Int | Op::Rat));
                continue;
            }
            stack.push((id, true));
            for &c in children.iter().rev() {
                if !const_node.contains_key(&c) {
                    stack.push((c, false));
                }
            }
            continue;
        }
        let all_const = arena
            .children_of(id)
            .iter()
            .all(|&c| const_node.get(&c).copied().unwrap_or(false));
        if all_const {
            // A fully constant composite is compile-time folded.
            return false;
        }
        const_node.insert(id, false);
    }
    true
}

struct QuickPlan {
    structure: u64,
    shape: u64,
    values: Vec<f64>,
}

/// Cheap structural fingerprint used on every call. Unlike [`build_plan`] it
/// interns nothing: hits are decided and patched from a plain hash walk.
fn quick_plan(arena: &Arena, inputs: &[ExprId], outputs: &[ExprId]) -> Option<QuickPlan> {
    if outputs.is_empty() || inputs.len() > u16::MAX as usize {
        return None;
    }
    let mut input_index: HashMap<ExprId, usize> = HashMap::with_capacity(inputs.len());
    for (i, &id) in inputs.iter().enumerate() {
        if input_index.insert(id, i).is_some() {
            return None;
        }
    }
    let mut hashes: HashMap<ExprId, u64> = HashMap::new();
    let mut values: Vec<f64> = Vec::new();
    let mut shape: u64 = 0x51;
    let mut stack: Vec<(ExprId, bool)> = Vec::new();
    let mut scheduled: HashSet<ExprId> = HashSet::new();
    for &out in outputs.iter().rev() {
        if scheduled.insert(out) {
            stack.push((out, false));
        }
    }
    while let Some((id, ready)) = stack.pop() {
        if let Some(&slot) = input_index.get(&id) {
            hashes.insert(id, mix(0x11, slot as u64));
            continue;
        }
        if hashes.contains_key(&id) {
            continue;
        }
        let op = arena.op(id);
        let children = arena.children_of(id);
        if children.is_empty() {
            // Output-root leaves are handled when assembling outputs.
            continue;
        }
        if !ready {
            if arena.fun_custom_symbol(id).is_some() {
                return None;
            }
            if children.iter().all(|&c| arena.coeff_of(c).is_some()) {
                // Fully constant composite: lowering would `try_fold` it.
                return None;
            }
            for &c in children {
                if input_index.contains_key(&c) || arena.coeff_of(c).is_some() {
                    continue;
                }
                if arena.children_of(c).is_empty() {
                    // Bare symbol that is not a declared input.
                    return None;
                }
            }
            stack.push((id, true));
            for &c in children.iter().rev() {
                if !input_index.contains_key(&c)
                    && arena.coeff_of(c).is_none()
                    && !hashes.contains_key(&c)
                    && scheduled.insert(c)
                {
                    stack.push((c, false));
                }
            }
            continue;
        }

        let mut keys: Vec<u64> = Vec::with_capacity(children.len());
        for (index, &child) in children.iter().enumerate() {
            let key = if let Some(&slot) = input_index.get(&child) {
                mix(0x11, slot as u64)
            } else if arena.coeff_of(child).is_some() {
                const_child_key(arena, child, op, index, &mut values, &mut shape)?
            } else {
                *hashes.get(&child)?
            };
            keys.push(key);
        }
        if matches!(op, Op::Add | Op::Mul) {
            keys.sort_unstable();
        }
        let mut h = mix(op as u64, children.len() as u64);
        if op == Op::Fun {
            h = mix(h, arena.fun_kind(id)? as u64 + 1);
        }
        for k in keys {
            h = mix(h, k);
        }
        hashes.insert(id, h);
    }

    let mut structure = mix(0x9D, outputs.len() as u64);
    for &out in outputs {
        let key = if let Some(&slot) = input_index.get(&out) {
            mix(0x11, slot as u64)
        } else if arena.coeff_of(out).is_some() {
            const_child_key(arena, out, Op::Zero, 0, &mut values, &mut shape)?
        } else {
            *hashes.get(&out)?
        };
        structure = mix(structure, key);
    }
    Some(QuickPlan {
        structure,
        shape,
        values,
    })
}

fn const_child_key(
    arena: &Arena,
    child: ExprId,
    parent_op: Op,
    index: usize,
    values: &mut Vec<f64>,
    shape: &mut u64,
) -> Option<u64> {
    let coeff = arena.coeff_of(child)?;
    let actual = coeff_to_f64(arena, coeff);
    let shape_sensitive = match (parent_op, index) {
        (Op::Pow, 1) => true,
        (Op::Mul, 0) => actual == -1.0 || actual == 1.0,
        _ => false,
    };
    if shape_sensitive {
        *shape = mix(*shape, actual.to_bits());
        Some(mix(0x1E, actual.to_bits()))
    } else {
        values.push(actual);
        *shape = mix(*shape, 0x7F);
        Some(0x7F)
    }
}

fn build_plan(arena: &Arena, inputs: &[ExprId], outputs: &[ExprId]) -> Option<Plan> {
    if inputs.len() > u16::MAX as usize || outputs.len() > u16::MAX as usize {
        return None;
    }
    let mut input_index: HashMap<ExprId, usize> = HashMap::with_capacity(inputs.len());
    for (i, &id) in inputs.iter().enumerate() {
        if input_index.insert(id, i).is_some() {
            return None; // duplicate input: let the compiler report it
        }
    }
    if !cacheable(arena, inputs, outputs) {
        return None;
    }

    // Placeholder input symbols, in caller order.
    let input_placeholders: Vec<ExprId> = (0..inputs.len())
        .map(|i| {
            let sym = arena.symbol(&format!("$sk_u{i}"));
            arena.intern_sym(RegionKind::Base, sym)
        })
        .collect();

    let mut memo: HashMap<ExprId, ExprId> = HashMap::new();
    let mut values: Vec<f64> = Vec::new();
    let mut sentinels: Vec<f64> = Vec::new();
    let mut shape: u64 = 0x51;
    let mut order: Vec<(ExprId, bool)> = Vec::new();
    for &out in outputs.iter().rev() {
        order.push((out, false));
    }

    while let Some((id, ready)) = order.pop() {
        if input_index.contains_key(&id) {
            memo.entry(id)
                .or_insert(input_placeholders[input_index[&id]]);
            continue;
        }
        if !ready {
            if memo.contains_key(&id) {
                continue;
            }
            let children = arena.children_of(id);
            if children.is_empty() {
                continue; // numeric/Sym leaf handled by the parent or output
            }
            order.push((id, true));
            for &c in children.iter().rev() {
                if !input_index.contains_key(&c) && !memo.contains_key(&c) {
                    order.push((c, false));
                }
            }
            continue;
        }
        memo.insert(id, {
            let sk = build_composite(
                arena,
                id,
                &input_index,
                &input_placeholders,
                &memo,
                &mut values,
                &mut sentinels,
                &mut shape,
            )?;
            sk
        });
    }

    let mut output_placeholders = Vec::with_capacity(outputs.len());
    for &out in outputs {
        let sk = if input_index.contains_key(&out) {
            input_placeholders[input_index[&out]]
        } else if let Some(&sk) = memo.get(&out) {
            sk
        } else {
            // A bare numeric leaf output.
            let leaf = build_const_leaf(
                arena,
                out,
                Op::Zero,
                0,
                &mut values,
                &mut sentinels,
                &mut shape,
            )?;
            leaf
        };
        output_placeholders.push(sk);
    }
    let _ = shape;
    Some(Plan {
        input_placeholders,
        output_placeholders,
        values,
        sentinels,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_composite(
    arena: &Arena,
    id: ExprId,
    input_index: &HashMap<ExprId, usize>,
    input_placeholders: &[ExprId],
    memo: &HashMap<ExprId, ExprId>,
    values: &mut Vec<f64>,
    sentinels: &mut Vec<f64>,
    shape: &mut u64,
) -> Option<ExprId> {
    let op = arena.op(id);
    let children = arena.children_of(id);
    let mut sk_children: Vec<ExprId> = Vec::with_capacity(children.len());
    for (index, &child) in children.iter().enumerate() {
        let sk = if let Some(&slot) = input_index.get(&child) {
            input_placeholders[slot]
        } else if !arena.children_of(child).is_empty() {
            *memo.get(&child)?
        } else if matches!(arena.op(child), Op::Zero | Op::Int | Op::Rat) {
            build_const_leaf(arena, child, op, index, values, sentinels, shape)?
        } else {
            // Bare symbol that is not a declared input: let the compiler
            // report MissingInput rather than caching a malformed skeleton.
            return None;
        };
        sk_children.push(sk);
    }
    if matches!(op, Op::Add | Op::Mul) {
        sk_children.sort_by(|&a, &b| arena.cmp_canonical(a, b));
    }
    if op == Op::Fun {
        if let Some(func) = arena.fun_custom_symbol(id) {
            // `sk_children` is the logical `[args...]` view; the physical
            // layout `[fun_sym_id, args...]` is rebuilt by the constructor.
            return Some(arena.intern_custom_fun(RegionKind::Base, func, &sk_children));
        }
    }
    Some(arena.intern_node(RegionKind::Base, op, arena.node(id).flags, &sk_children))
}

/// Creates the skeleton leaf for one numeric occurrence, choosing between a
/// patchable sentinel and a shape-sensitive actual value.
fn build_const_leaf(
    arena: &Arena,
    child: ExprId,
    parent_op: Op,
    index: usize,
    values: &mut Vec<f64>,
    sentinels: &mut Vec<f64>,
    shape: &mut u64,
) -> Option<ExprId> {
    let coeff = arena.coeff_of(child)?;
    let actual = coeff_to_f64(arena, coeff);
    let shape_sensitive = match (parent_op, index) {
        // Pow exponent: lowering selects Recip/Square/Powi/Powf by value.
        (Op::Pow, 1) => true,
        // A -1 (or 1) Mul coefficient selects Neg (or omission).
        (Op::Mul, 0) => actual == -1.0 || actual == 1.0,
        _ => false,
    };
    if shape_sensitive {
        *shape = mix(*shape, actual.to_bits());
        return Some(arena.intern_int(RegionKind::Base, coeff));
    }
    values.push(actual);
    // Distinct exact rational sentinels; never 1, -1 or 0.
    let mut numerator = SENTINEL_OFFSET + values.len() as i64;
    let mut sentinel_expr = arena.rat(RegionKind::Base, numerator, SENTINEL_DEN);
    let mut sentinel = coeff_to_f64(arena, arena.coeff_of(sentinel_expr)?);
    while sentinels.iter().any(|s| s.to_bits() == sentinel.to_bits())
        || sentinel == -1.0
        || sentinel == 1.0
    {
        numerator += 1;
        sentinel_expr = arena.rat(RegionKind::Base, numerator, SENTINEL_DEN);
        sentinel = coeff_to_f64(arena, arena.coeff_of(sentinel_expr)?);
    }
    sentinels.push(sentinel);
    *shape = mix(*shape, 0x7F);
    Some(sentinel_expr)
}

/// GPU pipeline reuse keyed by the same skeleton identity as
/// [`SkeletonCache`]. A hit clones the existing `wgpu` pipeline handles and
/// swaps only the `FlatProgram` (constant pool); no WGSL recompilation
/// happens.
#[cfg(feature = "gpu")]
pub struct GpuPipelineCache {
    entries: hashbrown::HashMap<(u64, u8, u32), crate::gpu_eval::CompiledGpuEval>,
    hits: u64,
    misses: u64,
    max_entries: usize,
}

#[cfg(feature = "gpu")]
impl Default for GpuPipelineCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "gpu")]
impl GpuPipelineCache {
    pub fn new() -> Self {
        Self {
            entries: hashbrown::HashMap::new(),
            hits: 0,
            misses: 0,
            max_entries: 64,
        }
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }

    fn profile_key(profile: crate::wgsl_codegen::WgslProfile) -> (u8, u32) {
        match profile {
            crate::wgsl_codegen::WgslProfile::F32 => (0, 0),
            crate::wgsl_codegen::WgslProfile::F64 => (1, 0),
            crate::wgsl_codegen::WgslProfile::Fp30(fp) => (2, fp.p),
        }
    }

    /// Returns a GPU evaluator for `expr`, reusing the pipeline of an
    /// isomorphic skeleton when possible.
    pub fn prepare(
        &mut self,
        ctx: &zym_gpu::GpuContext,
        expr: &CompiledExpr,
        profile: crate::wgsl_codegen::WgslProfile,
    ) -> Result<crate::gpu_eval::CompiledGpuEval, JitError> {
        let Some(key) = expr.skeleton_key() else {
            self.misses += 1;
            return crate::gpu_eval::CompiledGpuEval::new(ctx, expr.program(), profile);
        };
        let (tag, prime) = Self::profile_key(profile);
        let map_key = (key, tag, prime);
        if let Some(gpu) = self.entries.get(&map_key) {
            self.hits += 1;
            return Ok(gpu.with_program(expr.program().clone()));
        }
        let gpu = crate::gpu_eval::CompiledGpuEval::new(ctx, expr.program(), profile)?;
        if self.entries.len() >= self.max_entries {
            self.entries.clear();
        }
        self.entries
            .insert(map_key, gpu.with_program(expr.program().clone()));
        self.misses += 1;
        Ok(gpu)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod custom_fun_tests {
    use super::*;

    fn custom_fun_fixture() -> (Arena, ExprId, ExprId, ExprId, zym_core::SymbolId) {
        let arena = Arena::new(8);
        let x = arena.intern_sym(RegionKind::Base, arena.symbol("x"));
        let y = arena.intern_sym(RegionKind::Base, arena.symbol("y"));
        let g = arena.symbol("g");
        let expr = arena.intern_custom_fun(RegionKind::Base, g, &[x, y]);
        (arena, x, y, expr, g)
    }

    #[test]
    fn build_plan_keeps_custom_function_arity() {
        let (arena, x, y, expr, g) = custom_fun_fixture();
        let plan = build_plan(&arena, &[x, y], &[expr]).expect("skeleton plan");
        let skeleton = plan.output_placeholders[0];
        assert_eq!(arena.op(skeleton), Op::Fun);
        assert_eq!(arena.fun_custom_symbol(skeleton), Some(g));
        assert_eq!(
            arena.children_of(skeleton).len(),
            2,
            "skeleton build dropped or shifted a custom argument"
        );
        assert!(plan.values.is_empty());
        assert!(plan.sentinels.is_empty());
    }

    #[test]
    fn build_plan_keeps_unary_custom_function_argument() {
        let (arena, x, _, _, g) = custom_fun_fixture();
        let expr = arena.intern_custom_fun(RegionKind::Base, g, &[x]);
        let plan = build_plan(&arena, &[x], &[expr]).expect("unary skeleton plan");
        let skeleton = plan.output_placeholders[0];
        assert_eq!(arena.op(skeleton), Op::Fun);
        assert_eq!(arena.fun_custom_symbol(skeleton), Some(g));
        assert_eq!(
            arena.children_of(skeleton).len(),
            1,
            "unary skeleton build dropped the custom argument"
        );
    }

    #[test]
    fn quick_plan_rejects_custom_functions() {
        let (arena, x, y, expr, _) = custom_fun_fixture();
        assert!(quick_plan(&arena, &[x, y], &[expr]).is_none());
    }
}
