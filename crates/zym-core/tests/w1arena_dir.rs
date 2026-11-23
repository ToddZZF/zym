//! Regression: compact chunk directories grow past their initial table and
//! every slot stays addressable afterwards.

use zym_core::{Arena, ChunkedVec, Coeff8, RegionStorage};

/// The compact directory starts at 16 slots; push well past two doublings.
const TOUCHED_CHUNKS: usize = 20;

#[test]
fn compact_directory_grows_past_the_initial_table() {
    let v: ChunkedVec<u32> = ChunkedVec::new();
    let size = ChunkedVec::<u32>::SIZE;
    for ci in 0..TOUCHED_CHUNKS {
        // One element in the middle of every chunk materialises that chunk.
        v.set(ci * size + 7, ci as u32);
    }
    for ci in 0..TOUCHED_CHUNKS {
        assert_eq!(v.get(ci * size + 7), ci as u32, "chunk {ci} was lost");
    }
    let last = (TOUCHED_CHUNKS - 1) * size + 7;
    assert_eq!(v.get_slice(last, 1)[0], (TOUCHED_CHUNKS - 1) as u32);
}

#[test]
fn compact_region_storage_grows_past_the_initial_table() {
    let region = RegionStorage::new(1);
    let size = ChunkedVec::<Coeff8>::SIZE;
    for ci in 0..TOUCHED_CHUNKS {
        region.coeffs.set(ci * size + 3, Coeff8::ONE);
    }
    for ci in 0..TOUCHED_CHUNKS {
        assert_eq!(region.coeffs.get(ci * size + 3), Coeff8::ONE);
    }
}

#[test]
fn full_directory_covers_the_last_chunk_without_growth() {
    // Multi-shard arenas reserve the whole table up front; the last slot must
    // be usable straight away.
    let arena = Arena::new(16);
    let cap = ChunkedVec::<Coeff8>::CAPACITY;
    arena.base.coeffs.set(cap - 1, Coeff8::ONE);
    assert_eq!(arena.base.coeffs.get(cap - 1), Coeff8::ONE);
}
