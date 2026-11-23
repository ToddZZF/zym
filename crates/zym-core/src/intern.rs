//! Sharded, cache-line aligned interning index.
//!
//! Each slot stores only `{ id, hash32 }`; on a 32-bit hash collision the
//! comparison is resolved by walking back into the arena. Shards are 128-byte
//! aligned so concurrent interning does not suffer from false sharing.

use hashbrown::HashTable;
use parking_lot::RwLock;

/// 8-byte interning slot. The node itself lives in the arena.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot8 {
    pub id: u32,
    pub hash32: u32,
}

const _: () = assert!(std::mem::size_of::<Slot8>() == 8);
const _: () = assert!(std::mem::align_of::<Slot8>() == 4);

/// One index shard, aligned to two cache lines to eliminate false sharing
/// between adjacent shards under concurrent interning.
#[repr(align(128))]
pub struct Shard {
    pub table: RwLock<HashTable<Slot8>>,
}

impl Default for Shard {
    fn default() -> Self {
        Self {
            table: RwLock::new(HashTable::new()),
        }
    }
}

const _: () = assert!(std::mem::align_of::<Shard>() == 128);

pub struct ShardedIndex {
    shards: Box<[Shard]>,
    shard_shift: u32,
    mask: usize,
}

impl ShardedIndex {
    /// Creates `num_shards.next_power_of_two().clamp(4, 64)` shards.
    pub fn new(num_shards: usize) -> Self {
        let n = num_shards.next_power_of_two().clamp(4, 64);
        let log = n.trailing_zeros();
        let shard_shift = 64 - log;
        let shards = (0..n)
            .map(|_| Shard::default())
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Self {
            shards,
            shard_shift,
            mask: n - 1,
        }
    }

    pub fn for_cores() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        Self::new((cores * 4).clamp(4, 64))
    }

    #[inline(always)]
    pub const fn slot_hash(h32: u32) -> u64 {
        (h32 as u64) | ((h32 as u64) << 32)
    }

    #[inline(always)]
    pub fn shard_for(&self, hash64: u64) -> &Shard {
        let idx = ((hash64 >> self.shard_shift) as usize) & self.mask;
        &self.shards[idx]
    }

    #[inline(always)]
    pub fn num_shards(&self) -> usize {
        self.shards.len()
    }

    /// Drops the per-shard tables instead of walking their slots, giving an
    /// O(shards) region reset (the constant 4..64 shard count) regardless of
    /// how many nodes were interned.
    pub fn reset(&mut self) {
        for s in self.shards.iter_mut() {
            *s.table.get_mut() = HashTable::new();
        }
    }

    pub fn clear(&self) {
        for s in self.shards.iter() {
            s.table.write().clear();
        }
    }

    /// Shared-reference variant of [`Self::reset`]. Callers must guarantee
    /// exclusive access to the index (the scratch reset guard does).
    pub fn reset_shared(&self) {
        for s in self.shards.iter() {
            *s.table.write() = HashTable::new();
        }
    }

    /// Total number of interned slots (for tests/diagnostics).
    pub fn len(&self) -> usize {
        self.shards.iter().map(|s| s.table.read().len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for ShardedIndex {
    fn default() -> Self {
        Self::for_cores()
    }
}
