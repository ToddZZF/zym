//! Sparse modular row-echelon kernel used by F4.

use zym_linalg::modular_sparse::sparse_echelon_mod;

#[test]
fn sparse_echelon_shapes_and_unit_pivots() {
    let p = 101u64;
    let rows = vec![
        vec![(0, 1), (1, 2), (3, 5)],
        vec![(0, 2), (1, 1), (2, 7), (4, 9)],
        vec![(0, 1), (1, 2), (3, 5)], // duplicate of row 0
        vec![(2, 0)],                 // zero row
    ];
    let ech = sparse_echelon_mod(rows.clone(), 6, p);
    let mut pivots = Vec::new();
    for row in &ech {
        assert_eq!(row.entries[0].0, row.pivot, "pivot is not the first entry");
        assert_eq!(row.entries[0].1, 1, "pivot coefficient is not one");
        assert!(row.entries.windows(2).all(|w| w[0].0 < w[1].0));
        pivots.push(row.pivot);
    }
    let mut sorted = pivots.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), pivots.len(), "duplicate pivot columns");
    assert!(ech.len() >= 2);
    // Rank is at most the number of independent input rows.
    assert!(ech.len() <= 3);
}

#[test]
fn sparse_echelon_zero_matrix() {
    let ech = sparse_echelon_mod(vec![vec![], vec![(1, 0)]], 4, 7);
    assert!(ech.is_empty());
}
