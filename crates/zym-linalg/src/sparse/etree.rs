//! Static elimination-slot compiler.
//!
//! The sparsity pattern of a circuit MNA matrix is invariant across almost all
//! frequency/prime evaluation points. [`compile_sparse_lu`] performs symbolic
//! LU once, assigns a fixed slot to every nonzero of `L` and `U` (including
//! fill), and emits a flat, branch-free [`SparseElimOp`] schedule. The same
//! plan is then replayed for every `(prime, frequency)` instance without any
//! dynamic indexing or pivot search.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

/// One symbolic elimination step for a single lower-triangular factor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SparseElimOp {
    /// Slot of `U[k][k]`, the pivot.
    pub piv_diag_slot: usize,
    /// Slot of `L[i][k]`, which stores the multiplicative factor.
    pub factor_slot: usize,
    /// Range in `SparseLuPlan::src_slots` of `U[k][c]` for `c > k`.
    pub src_row_slots: Range<usize>,
    /// Range in `SparseLuPlan::dst_slots` of the matching `U[i][c]`.
    pub dst_row_slots: Range<usize>,
    /// Pivot row index `k`.
    pub pivot_row: usize,
    /// Target row index `i`.
    pub dst_row: usize,
}

/// A compiled straight-line sparse LU schedule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SparseLuPlan {
    pub n: usize,
    pub n_slots: usize,
    pub ops: Vec<SparseElimOp>,
    pub src_slots: Vec<usize>,
    pub dst_slots: Vec<usize>,
    /// `ops[range]` belong to one pivot.
    pub pivot_ops: Vec<Range<usize>>,
    /// Diagonals `U[k][k]` in pivot order.
    pub pivot_slots: Vec<usize>,
    /// Back-substitution pattern: `(column, slot)` for `c > row`.
    pub u_rows: Vec<Vec<(usize, usize)>>,
    /// `(original_row, original_col, slot)` for every input nonzero.
    pub input_map: Vec<(usize, usize, usize)>,
    pub row_perm: Vec<usize>,
    pub col_perm: Vec<usize>,
    /// Whether `row_perm * col_perm` is an odd permutation.
    pub odd_permutation: bool,
    pub fill: usize,
}

/// Result of replaying a plan modulo a prime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SparseSolveMod {
    /// Solution in the original (unpermuted) column order.
    pub x: Vec<u64>,
    pub det: u64,
}

/// Reusable work buffers for replaying a plan without per-point allocation.
#[derive(Clone, Debug)]
pub struct SparseSolveScratch {
    vals: Vec<u64>,
    rhs: Vec<u64>,
    x_perm: Vec<u64>,
    /// Solution in the original column order.
    pub x: Vec<u64>,
    /// Determinant of the (unpermuted) matrix modulo `p`.
    pub det: u64,
}

impl SparseSolveScratch {
    pub fn new(n: usize) -> Self {
        Self {
            vals: Vec::with_capacity(n * 4),
            rhs: Vec::with_capacity(n),
            x_perm: vec![0; n],
            x: vec![0; n],
            det: 0,
        }
    }
}

impl SparseLuPlan {
    /// Replays the compiled schedule modulo `p`.
    ///
    /// `entries(r, c)` must return the evaluated matrix entry for every
    /// structurally nonzero position `(r, c)` in the original matrix. Returns
    /// `None` when a numerical pivot vanishes (the caller must retry with a
    /// shifted evaluation base or a different prime).
    pub fn solve_mod(
        &self,
        entries: impl Fn(usize, usize) -> u64,
        rhs_orig: &[u64],
        p: u64,
    ) -> Option<SparseSolveMod> {
        let mut scratch = SparseSolveScratch::new(self.n);
        self.solve_mod_into(entries, rhs_orig, p, &mut scratch)?;
        Some(SparseSolveMod {
            x: std::mem::take(&mut scratch.x),
            det: scratch.det,
        })
    }

    /// Allocation-free variant of [`SparseLuPlan::solve_mod`].
    ///
    /// On success the solution is in `scratch.x` and the determinant in
    /// `scratch.det`; on a vanishing pivot the scratch contents are
    /// unspecified and `None` is returned.
    pub fn solve_mod_into(
        &self,
        entries: impl Fn(usize, usize) -> u64,
        rhs_orig: &[u64],
        p: u64,
        scratch: &mut SparseSolveScratch,
    ) -> Option<()> {
        let n = self.n;
        assert_eq!(rhs_orig.len(), n, "rhs length mismatch");
        scratch.vals.clear();
        scratch.vals.resize(self.n_slots, 0);
        for &(r, c, slot) in &self.input_map {
            scratch.vals[slot] = entries(r, c) % p;
        }
        scratch.rhs.clear();
        scratch.rhs.resize(n, 0);
        for k in 0..n {
            scratch.rhs[k] = rhs_orig[self.row_perm[k]] % p;
        }

        let vals = &mut scratch.vals;
        let rhs = &mut scratch.rhs;
        // Division-free Möller–Granlund arithmetic in the O(nnz * fill) hot
        // loop; `p` is prime in every call site, so non-zero pivots are
        // invertible.
        let m = zym_core::Nmod::new(p);
        let mut det = 1u64;
        for (group_idx, group) in self.pivot_ops.iter().enumerate() {
            let piv_slot = self.pivot_slots[group_idx];
            let piv = vals[piv_slot];
            if piv == 0 {
                return None;
            }
            det = m.mul(det, piv);
            let inv = m.pow(piv, p - 2);
            for op in &self.ops[group.clone()] {
                let factor = m.mul(vals[op.factor_slot], inv);
                vals[op.factor_slot] = factor;
                for (s, d) in op.src_row_slots.clone().zip(op.dst_row_slots.clone()) {
                    let src = self.src_slots[s];
                    let dst = self.dst_slots[d];
                    vals[dst] = m.sub(vals[dst], m.mul(factor, vals[src]));
                }
                rhs[op.dst_row] = m.sub(rhs[op.dst_row], m.mul(factor, rhs[op.pivot_row]));
            }
        }
        if self.odd_permutation {
            det = m.neg(det);
        }

        scratch.x_perm.clear();
        scratch.x_perm.resize(n, 0);
        let x_perm = &mut scratch.x_perm;
        for i in (0..n).rev() {
            let mut acc = rhs[i];
            for &(c, slot) in &self.u_rows[i] {
                acc = m.sub(acc, m.mul(vals[slot], x_perm[c]));
            }
            let diag = vals[self.pivot_slots[i]];
            if diag == 0 {
                return None;
            }
            x_perm[i] = m.mul(acc, m.pow(diag, p - 2));
        }
        scratch.x.clear();
        scratch.x.resize(n, 0);
        for (k, &c) in self.col_perm.iter().enumerate() {
            scratch.x[c] = x_perm[k];
        }
        scratch.det = det;
        Some(())
    }
}

/// Compiles a sparse LU plan for a fixed pivot sequence.
pub fn compile_sparse_lu(
    pattern: &[BTreeSet<usize>],
    row_perm: &[usize],
    col_perm: &[usize],
) -> Option<SparseLuPlan> {
    let n = pattern.len();
    if row_perm.len() != n || col_perm.len() != n {
        return None;
    }
    let mut inv_row = vec![0usize; n];
    let mut inv_col = vec![0usize; n];
    for (k, &r) in row_perm.iter().enumerate() {
        inv_row[r] = k;
    }
    for (k, &c) in col_perm.iter().enumerate() {
        inv_col[c] = k;
    }
    let mut pats: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    for r in 0..n {
        for &c in &pattern[r] {
            pats[inv_row[r]].insert(inv_col[c]);
        }
    }

    let mut slots: HashMap<(usize, usize), usize> = HashMap::new();
    let slot_of = |slots: &mut HashMap<(usize, usize), usize>, r: usize, c: usize| -> usize {
        if let Some(&s) = slots.get(&(r, c)) {
            return s;
        }
        let s = slots.len();
        slots.insert((r, c), s);
        s
    };

    // Materialise slots for all structural entries.
    for r in 0..n {
        for &c in &pats[r] {
            slot_of(&mut slots, r, c);
        }
    }

    let mut ops: Vec<SparseElimOp> = Vec::new();
    let mut src_slots: Vec<usize> = Vec::new();
    let mut dst_slots: Vec<usize> = Vec::new();
    let mut pivot_ops: Vec<Range<usize>> = Vec::new();
    let mut pivot_slots: Vec<usize> = Vec::new();
    let mut fill = 0usize;

    for k in 0..n {
        if !pats[k].contains(&k) {
            return None;
        }
        let piv_slot = slot_of(&mut slots, k, k);
        pivot_slots.push(piv_slot);
        let pivot_cols: Vec<usize> = pats[k].iter().copied().filter(|&c| c > k).collect();
        let affected: Vec<usize> = (k + 1..n).filter(|&i| pats[i].contains(&k)).collect();
        let start = ops.len();
        for i in affected {
            let factor_slot = slot_of(&mut slots, i, k);
            let src_start = src_slots.len();
            for &c in &pivot_cols {
                src_slots.push(slot_of(&mut slots, k, c));
            }
            let src_end = src_slots.len();
            let dst_start = dst_slots.len();
            for &c in &pivot_cols {
                if !pats[i].contains(&c) {
                    pats[i].insert(c);
                    fill += 1;
                }
                dst_slots.push(slot_of(&mut slots, i, c));
            }
            let dst_end = dst_slots.len();
            ops.push(SparseElimOp {
                piv_diag_slot: piv_slot,
                factor_slot,
                src_row_slots: src_start..src_end,
                dst_row_slots: dst_start..dst_end,
                pivot_row: k,
                dst_row: i,
            });
        }
        pivot_ops.push(start..ops.len());
    }

    let mut u_rows: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for r in 0..n {
        for &c in pats[r].iter().filter(|&&c| c > r) {
            u_rows[r].push((c, slot_of(&mut slots, r, c)));
        }
    }

    let mut input_map = Vec::with_capacity(pattern.iter().map(|s| s.len()).sum());
    for r in 0..n {
        for &c in &pattern[r] {
            let pr = inv_row[r];
            let pc = inv_col[c];
            input_map.push((r, c, slot_of(&mut slots, pr, pc)));
        }
    }
    input_map.zym_stable_by_key(|&(r, c, _)| (r, c));

    let odd_permutation = crate::sparse::ordering::permutation_odd(row_perm)
        ^ crate::sparse::ordering::permutation_odd(col_perm);
    Some(SparseLuPlan {
        n,
        n_slots: slots.len(),
        ops,
        src_slots,
        dst_slots,
        pivot_ops,
        pivot_slots,
        u_rows,
        input_map,
        row_perm: row_perm.to_vec(),
        col_perm: col_perm.to_vec(),
        odd_permutation,
        fill,
    })
}

/// Compiles a plan using a complete [`crate::sparse::ordering::Ordering`].
pub fn compile_with_ordering(
    pattern: &[BTreeSet<usize>],
    ordering: &crate::sparse::ordering::Ordering,
) -> Option<SparseLuPlan> {
    compile_sparse_lu(pattern, &ordering.row_perm, &ordering.col_perm)
}

use zym_core::sort::ZymSort;
