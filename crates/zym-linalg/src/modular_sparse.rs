//! Sparse row-echelon reduction over a prime field.
//!
//! This is the modular linear-algebra kernel used by the F4 engine in
//! `zym-groebner`. Rows are sparse `(column, coefficient)` lists over `F_p`;
//! columns are ordered by the caller (descending monomial order), so the first
//! non-zero column of an echelon row is its leading term.

use std::collections::BTreeMap;

/// One non-zero row of the reduced echelon form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SparseEchelonRow {
    /// Leading (first non-zero) column; the entry there is always one.
    pub pivot: usize,
    /// Sorted `(column, coefficient)` entries including the pivot.
    pub entries: Vec<(usize, u64)>,
}

fn normalize_row(mut entries: Vec<(usize, u64)>, p: u64) -> BTreeMap<usize, u64> {
    entries.zym_unstable_by_key(|&(c, _)| c);
    let mut out: BTreeMap<usize, u64> = BTreeMap::new();
    for (c, v) in entries {
        let v = v % p;
        if v == 0 {
            continue;
        }
        let slot = out.entry(c).or_insert(0);
        *slot = (*slot + v) % p;
        if *slot == 0 {
            out.remove(&c);
        }
    }
    out
}

/// Reduces sparse rows to echelon form over `F_p`.
///
/// Every output row has a distinct leading column and a unit pivot. Rows whose
/// reduction is zero are omitted. The input rows may be unsorted and may
/// contain duplicate columns.
pub fn sparse_echelon_mod(
    rows: Vec<Vec<(usize, u64)>>,
    ncols: usize,
    p: u64,
) -> Vec<SparseEchelonRow> {
    assert!(p > 1, "modulus must be greater than one");
    let mut pivots: Vec<Option<Vec<(usize, u64)>>> = vec![None; ncols];
    let mut out = Vec::new();
    for raw in rows {
        let mut row = normalize_row(raw, p);
        if row.is_empty() {
            continue;
        }
        for c in 0..ncols {
            let Some(prow) = pivots[c].as_ref() else {
                continue;
            };
            let Some(&f) = row.get(&c) else {
                continue;
            };
            if f == 0 {
                continue;
            }
            for &(j, v) in prow.iter() {
                let sub = ((f as u128 * v as u128) % p as u128) as u64;
                let cur = row.get(&j).copied().unwrap_or(0);
                let next = {
                    let p128 = p as u128;
                    ((cur as u128 + p128 - sub as u128) % p128) as u64
                };
                if next == 0 {
                    row.remove(&j);
                } else {
                    row.insert(j, next);
                }
            }
        }
        let Some((&pivot, &lead)) = row.iter().next() else {
            continue;
        };
        if lead == 0 {
            continue;
        }
        let inv = zym_core::primes::pow_mod_u64(lead, p - 2, p);
        let entries: Vec<(usize, u64)> = row
            .into_iter()
            .map(|(c, v)| {
                let nv = ((v as u128 * inv as u128) % p as u128) as u64;
                (c, nv)
            })
            .collect();
        pivots[pivot] = Some(entries.clone());
        out.push(SparseEchelonRow { pivot, entries });
    }
    out
}

use zym_core::sort::ZymSort;
